//! Antigravity quota polling via the official `agy usage --json` CLI.
//!
//! Uses only the unmodified `agy` CLI (permitted under Google Antigravity's
//! Terms of Service). Captures both the `Gemini Models` and third-party
//! (`Claude and GPT models`) 5-hour and weekly quota windows. Refresh timing
//! uses activity detection, reset-boundary detection, manual cooldown, and
//! failure backoff so no network polling occurs while idle.

use crate::antigravity_usage::{ActivitySnapshot, has_new_activity};
use crate::codex_usage::{CodexUsageStatus, QuotaBucket, QuotaWindow, format_reset_countdown};
use crate::token_usage::timestamp_secs;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const MANUAL_COOLDOWN_SECS: i64 = 10;
pub const AUTO_MIN_INTERVAL_SECS: i64 = 120;
pub const RESET_GRACE_SECS: i64 = 15;
pub const RESET_MIN_GAP_SECS: i64 = 30;
pub const AUTO_FAILURE_BACKOFF_SECS: [i64; 4] = [60, 120, 300, 600];

const AGY_TIMEOUT: Duration = Duration::from_secs(20);
const AGY_POLL_INTERVAL: Duration = Duration::from_millis(50);
const FIVE_HOURS_MINS: i64 = 300;
const WEEKLY_MINS: i64 = 10_080;
const CACHE_DIR_NAME: &str = "mini-system-monitor-rs";
const CACHE_FILE_NAME: &str = "antigravity-quota-cache.json";

#[derive(Clone, Debug)]
pub enum AntigravityControl {
    RefreshManual,
    ActivityObserved(ActivitySnapshot),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutoRefreshReason {
    Initial,
    Reset,
    Activity,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct AntigravityQuotaGroup {
    pub five_hour_remaining: Option<u8>,
    pub five_hour_resets_at: Option<i64>,
    pub weekly_remaining: Option<u8>,
    pub weekly_resets_at: Option<i64>,
}

impl AntigravityQuotaGroup {
    pub fn bucket_at(&self, title: &str, now_secs: i64) -> QuotaBucket {
        QuotaBucket {
            title: title.to_owned(),
            five_hour: QuotaWindow {
                label: "5h",
                remaining_percent: self.five_hour_remaining,
                reset_text: format_reset_countdown(self.five_hour_resets_at, now_secs),
                resets_at: self.five_hour_resets_at,
                window_duration_mins: Some(FIVE_HOURS_MINS),
            },
            weekly: QuotaWindow {
                label: "週",
                remaining_percent: self.weekly_remaining,
                reset_text: format_reset_countdown(self.weekly_resets_at, now_secs),
                resets_at: self.weekly_resets_at,
                window_duration_mins: Some(WEEKLY_MINS),
            },
        }
    }

    fn reset_timestamps(&self) -> [Option<i64>; 2] {
        [self.five_hour_resets_at, self.weekly_resets_at]
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AntigravityQuota {
    #[serde(default)]
    pub gemini: Option<AntigravityQuotaGroup>,
    #[serde(default)]
    pub third_party: Option<AntigravityQuotaGroup>,
    pub fetched_at: i64,
}

impl AntigravityQuota {
    /// Primary bucket shown in the compact main card: Gemini first, falling
    /// back to Claude / GPT if Gemini is absent.
    pub fn primary_bucket_at(&self, now_secs: i64) -> Option<QuotaBucket> {
        if let Some(gemini) = &self.gemini {
            Some(gemini.bucket_at("Gemini", now_secs))
        } else {
            self.third_party
                .as_ref()
                .map(|tp| tp.bucket_at("Claude / GPT", now_secs))
        }
    }

    pub fn is_stale(&self, now_secs: i64) -> bool {
        now_secs.saturating_sub(self.fetched_at) >= AUTO_MIN_INTERVAL_SECS
    }

    pub fn has_crossed_reset_boundary(&self, now_secs: i64) -> bool {
        self.gemini
            .iter()
            .chain(self.third_party.iter())
            .flat_map(AntigravityQuotaGroup::reset_timestamps)
            .flatten()
            .any(|reset_at| {
                self.fetched_at < reset_at && now_secs >= reset_at.saturating_add(RESET_GRACE_SECS)
            })
    }
}

#[derive(Clone, Debug)]
pub struct AntigravityQuotaState {
    pub status: CodexUsageStatus,
    pub content: Option<AntigravityQuota>,
    pub refreshing: bool,
    pub error: Option<String>,
    pub cooldown_seconds: Option<u64>,
}

impl AntigravityQuotaState {
    pub fn loading() -> Self {
        Self {
            status: CodexUsageStatus::Loading,
            content: None,
            refreshing: false,
            error: None,
            cooldown_seconds: None,
        }
    }
}

#[derive(Debug)]
pub struct AntigravityQuotaPoller {
    cache_path: Option<PathBuf>,
    cached: Option<AntigravityQuota>,
    did_initial_check: bool,
    last_activity: Option<ActivitySnapshot>,
    has_pending_activity: bool,
    last_attempt_secs: i64,
    last_auto_attempt_secs: i64,
    consecutive_auto_failures: usize,
    next_auto_allowed_secs: i64,
    last_error: Option<String>,
}

impl Default for AntigravityQuotaPoller {
    fn default() -> Self {
        Self::new(default_cache_path())
    }
}

impl AntigravityQuotaPoller {
    pub fn new(cache_path: Option<PathBuf>) -> Self {
        let cached = cache_path
            .as_deref()
            .and_then(load_cache)
            .filter(|quota| quota.gemini.is_some() || quota.third_party.is_some());
        Self {
            cache_path,
            cached,
            did_initial_check: false,
            last_activity: None,
            has_pending_activity: false,
            last_attempt_secs: 0,
            last_auto_attempt_secs: 0,
            consecutive_auto_failures: 0,
            next_auto_allowed_secs: 0,
            last_error: None,
        }
    }

    pub fn initial_state(&self) -> AntigravityQuotaState {
        match &self.cached {
            Some(quota) => AntigravityQuotaState {
                status: CodexUsageStatus::Ready,
                content: Some(quota.clone()),
                refreshing: false,
                error: None,
                cooldown_seconds: None,
            },
            None => AntigravityQuotaState::loading(),
        }
    }

    pub fn refreshing_state(&self) -> AntigravityQuotaState {
        let status = match &self.cached {
            Some(_) => CodexUsageStatus::Ready,
            None => CodexUsageStatus::Loading,
        };
        AntigravityQuotaState {
            status,
            content: self.cached.clone(),
            refreshing: true,
            error: None,
            cooldown_seconds: None,
        }
    }

    pub fn observe_activity(&mut self, snapshot: ActivitySnapshot) {
        if has_new_activity(self.last_activity.as_ref(), Some(&snapshot)) {
            self.has_pending_activity = true;
        }
        self.last_activity = Some(snapshot);
    }

    pub fn decide_auto_refresh(&mut self, now_secs: i64) -> Option<AutoRefreshReason> {
        if !self.did_initial_check {
            self.did_initial_check = true;
            let needs_initial = self.cached.as_ref().is_none_or(|quota| {
                quota.is_stale(now_secs) || quota.has_crossed_reset_boundary(now_secs)
            });
            if needs_initial {
                return Some(AutoRefreshReason::Initial);
            }
        }

        if now_secs < self.next_auto_allowed_secs {
            return None;
        }

        if let Some(quota) = &self.cached
            && quota.has_crossed_reset_boundary(now_secs)
            && now_secs.saturating_sub(self.last_auto_attempt_secs) >= RESET_MIN_GAP_SECS
        {
            return Some(AutoRefreshReason::Reset);
        }

        if !self.has_pending_activity {
            return None;
        }

        if now_secs.saturating_sub(self.last_auto_attempt_secs) < AUTO_MIN_INTERVAL_SECS {
            return None;
        }

        if let Some(quota) = &self.cached
            && now_secs.saturating_sub(quota.fetched_at) < AUTO_MIN_INTERVAL_SECS
        {
            return None;
        }

        Some(AutoRefreshReason::Activity)
    }

    pub fn manual_cooldown_remaining(&self, now_secs: i64) -> Option<u64> {
        if self.cached.is_none() || self.last_attempt_secs == 0 {
            return None;
        }
        let elapsed = now_secs.saturating_sub(self.last_attempt_secs);
        if elapsed < MANUAL_COOLDOWN_SECS {
            Some((MANUAL_COOLDOWN_SECS - elapsed) as u64)
        } else {
            None
        }
    }

    pub fn cooldown_state(&self, seconds: u64) -> AntigravityQuotaState {
        AntigravityQuotaState {
            status: if self.cached.is_some() {
                CodexUsageStatus::Ready
            } else {
                CodexUsageStatus::Unavailable
            },
            content: self.cached.clone(),
            refreshing: false,
            error: self.last_error.clone(),
            cooldown_seconds: Some(seconds),
        }
    }

    pub fn execute_refresh(&mut self, force: bool, now_secs: i64) -> AntigravityQuotaState {
        if force && let Some(wait_secs) = self.manual_cooldown_remaining(now_secs) {
            return self.cooldown_state(wait_secs);
        }

        let activity_at_start = self.last_activity.clone();
        self.last_attempt_secs = now_secs;
        if !force {
            self.last_auto_attempt_secs = now_secs;
        }

        match fetch_quota_from_cli(now_secs) {
            Ok(quota) => {
                self.cached = Some(quota.clone());
                self.consecutive_auto_failures = 0;
                self.next_auto_allowed_secs = 0;
                self.last_error = None;
                if !has_new_activity(activity_at_start.as_ref(), self.last_activity.as_ref()) {
                    self.has_pending_activity = false;
                }
                if let Some(path) = &self.cache_path {
                    let _ = save_cache(path, &quota);
                }
                AntigravityQuotaState {
                    status: CodexUsageStatus::Ready,
                    content: Some(quota),
                    refreshing: false,
                    error: None,
                    cooldown_seconds: None,
                }
            }
            Err(err) => {
                self.last_error = Some(err.clone());
                if !force {
                    self.consecutive_auto_failures =
                        self.consecutive_auto_failures.saturating_add(1);
                    let backoff = compute_auto_failure_backoff_secs(self.consecutive_auto_failures);
                    self.next_auto_allowed_secs = now_secs.saturating_add(backoff);
                }
                let status = if self.cached.is_some() {
                    CodexUsageStatus::Stale
                } else {
                    CodexUsageStatus::Unavailable
                };
                AntigravityQuotaState {
                    status,
                    content: self.cached.clone(),
                    refreshing: false,
                    error: Some(err),
                    cooldown_seconds: None,
                }
            }
        }
    }
}

pub fn compute_auto_failure_backoff_secs(consecutive_failures: usize) -> i64 {
    let idx = consecutive_failures
        .saturating_sub(1)
        .min(AUTO_FAILURE_BACKOFF_SECS.len() - 1);
    AUTO_FAILURE_BACKOFF_SECS[idx]
}

fn default_cache_path() -> Option<PathBuf> {
    let home = env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(CACHE_DIR_NAME)
            .join(CACHE_FILE_NAME),
    )
}

fn load_cache(path: &Path) -> Option<AntigravityQuota> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_cache(path: &Path, quota: &AntigravityQuota) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
    let body = serde_json::to_string_pretty(quota)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)
}

fn resolve_agy_binary() -> PathBuf {
    let mut candidates = Vec::new();
    if let Some(explicit) = env::var_os("ANTIGRAVITY_CLI_PATH").filter(|v| !v.is_empty()) {
        candidates.push(PathBuf::from(explicit));
    }
    if let Some(home) = env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join(".local").join("bin").join("agy"));
    }
    candidates.push(PathBuf::from("/opt/homebrew/bin/agy"));
    candidates.push(PathBuf::from("/usr/local/bin/agy"));

    for candidate in candidates {
        if is_executable(&candidate) {
            return candidate;
        }
    }
    PathBuf::from("agy")
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

fn fetch_quota_from_cli(now_secs: i64) -> Result<AntigravityQuota, String> {
    let agy = resolve_agy_binary();
    let mut child = Command::new(&agy)
        .args(["usage", "--json"])
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("agy CLI unavailable: {err}"))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "agy stdout unavailable".to_owned())?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| "agy stderr unavailable".to_owned())?;

    let out_reader = thread::spawn(move || {
        let mut buf = String::new();
        let _ = stdout.read_to_string(&mut buf);
        buf
    });
    let err_reader = thread::spawn(move || {
        let mut buf = String::new();
        let _ = stderr.read_to_string(&mut buf);
        buf
    });

    let deadline = Instant::now() + AGY_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_reader.join();
                    let _ = err_reader.join();
                    return Err("agy usage timed out".to_owned());
                }
                thread::sleep(AGY_POLL_INTERVAL);
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_reader.join();
                let _ = err_reader.join();
                return Err(format!("agy wait failed: {err}"));
            }
        }
    };

    let stdout_text = out_reader.join().unwrap_or_default();
    let stderr_text = err_reader.join().unwrap_or_default();

    if !status.success() {
        let detail = stderr_text
            .lines()
            .find(|line| !line.trim().is_empty())
            .or_else(|| stdout_text.lines().find(|line| !line.trim().is_empty()))
            .unwrap_or("agy usage failed");
        return Err(detail.trim().to_owned());
    }

    parse_agy_usage_json(&stdout_text, now_secs)
}

#[derive(Deserialize)]
struct AgyUsageEnvelope {
    status: Option<String>,
    command: Option<AgyUsageCommand>,
}

#[derive(Deserialize)]
struct AgyUsageCommand {
    data: Option<AgyUsageData>,
}

#[derive(Deserialize)]
struct AgyUsageData {
    #[serde(default)]
    groups: Vec<AgyQuotaGroup>,
}

#[derive(Deserialize)]
struct AgyQuotaGroup {
    #[serde(default)]
    name: String,
    #[serde(default)]
    buckets: Vec<AgyQuotaBucket>,
}

#[derive(Deserialize)]
struct AgyQuotaBucket {
    #[serde(default)]
    id: String,
    #[serde(default)]
    window: String,
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

fn parse_group_buckets(buckets: &[AgyQuotaBucket]) -> AntigravityQuotaGroup {
    let mut group = AntigravityQuotaGroup::default();
    for bucket in buckets {
        let percent = bucket
            .remaining_fraction
            .filter(|value| value.is_finite())
            .map(|value| (value.clamp(0.0, 1.0) * 100.0).round() as u8);
        let resets_at = bucket.reset_time.as_deref().and_then(timestamp_secs);
        match bucket.window.as_str() {
            "5h" => {
                group.five_hour_remaining = percent;
                group.five_hour_resets_at = resets_at;
            }
            "weekly" => {
                group.weekly_remaining = percent;
                group.weekly_resets_at = resets_at;
            }
            _ => {}
        }
    }
    group
}

pub fn parse_agy_usage_json(raw_stdout: &str, fetched_at: i64) -> Result<AntigravityQuota, String> {
    let trimmed = raw_stdout.trim();
    let start = trimmed
        .find('{')
        .ok_or_else(|| "agy usage output did not contain JSON".to_owned())?;
    let end = trimmed
        .rfind('}')
        .ok_or_else(|| "agy usage output did not contain JSON".to_owned())?;
    if end < start {
        return Err("agy usage output did not contain JSON".to_owned());
    }

    let envelope: AgyUsageEnvelope = serde_json::from_str(&trimmed[start..=end])
        .map_err(|err| format!("agy usage JSON parse error: {err}"))?;
    if envelope.status.as_deref() != Some("SUCCESS") {
        return Err(format!(
            "agy usage returned status={}",
            envelope.status.as_deref().unwrap_or("unknown")
        ));
    }
    let groups = envelope
        .command
        .and_then(|command| command.data)
        .map(|data| data.groups)
        .ok_or_else(|| "agy usage JSON missing command.data.groups".to_owned())?;

    let gemini = groups
        .iter()
        .find(|group| {
            group.name == "Gemini Models"
                || group
                    .buckets
                    .iter()
                    .any(|bucket| bucket.id.starts_with("gemini-"))
        })
        .map(|group| parse_group_buckets(&group.buckets));

    let third_party = groups
        .iter()
        .find(|group| {
            group.name == "Claude and GPT models"
                || group
                    .buckets
                    .iter()
                    .any(|bucket| bucket.id.starts_with("3p-"))
        })
        .map(|group| parse_group_buckets(&group.buckets));

    if gemini.is_none() && third_party.is_none() {
        return Err("Antigravity quota groups missing".to_owned());
    }

    Ok(AntigravityQuota {
        gemini,
        third_party,
        fetched_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_JSON: &str = r#"
Fetching usage...
{"conversation_id":"","status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","window":"weekly","remaining_fraction":0.59462,"reset_time":"2026-12-27T00:44:45Z"},{"id":"gemini-5h","window":"5h","remaining_fraction":0.8049,"reset_time":"2026-12-22T20:27:27Z"}]},{"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","window":"weekly","remaining_fraction":0.66213,"reset_time":"2026-12-29T00:30:36Z"},{"id":"3p-5h","window":"5h","remaining_fraction":1}]}]}}}
"#;

    #[test]
    fn extracts_both_gemini_and_third_party_quota_buckets() {
        let quota = parse_agy_usage_json(SAMPLE_JSON, 1_797_926_000).unwrap();
        let gemini = quota.gemini.as_ref().expect("gemini quota");
        assert_eq!(gemini.five_hour_remaining, Some(80));
        assert_eq!(
            gemini.five_hour_resets_at,
            timestamp_secs("2026-12-22T20:27:27Z")
        );
        assert_eq!(gemini.weekly_remaining, Some(59));
        assert_eq!(
            gemini.weekly_resets_at,
            timestamp_secs("2026-12-27T00:44:45Z")
        );

        let third_party = quota.third_party.as_ref().expect("third party quota");
        assert_eq!(third_party.five_hour_remaining, Some(100));
        assert_eq!(third_party.five_hour_resets_at, None);
        assert_eq!(third_party.weekly_remaining, Some(66));
        assert_eq!(
            third_party.weekly_resets_at,
            timestamp_secs("2026-12-29T00:30:36Z")
        );

        let primary = quota.primary_bucket_at(1_797_926_000).unwrap();
        assert_eq!(primary.title, "Gemini");
        assert_eq!(primary.five_hour.remaining_percent, Some(80));
        assert_eq!(primary.weekly.remaining_percent, Some(59));
    }

    #[test]
    fn auto_refresh_decision_matches_usage_pane_timing() {
        let mut poller = AntigravityQuotaPoller::new(None);
        poller.cached = Some(AntigravityQuota {
            gemini: Some(AntigravityQuotaGroup {
                five_hour_remaining: Some(80),
                five_hour_resets_at: Some(2_000),
                weekly_remaining: Some(59),
                weekly_resets_at: Some(10_000),
            }),
            third_party: Some(AntigravityQuotaGroup {
                five_hour_remaining: Some(100),
                five_hour_resets_at: None,
                weekly_remaining: Some(66),
                weekly_resets_at: Some(12_000),
            }),
            fetched_at: 1_000,
        });

        // Fresh cache at initial check -> no immediate CLI call.
        assert_eq!(poller.decide_auto_refresh(1_050), None);

        // Idle without activity even after 5 minutes -> no CLI call.
        assert_eq!(poller.decide_auto_refresh(1_300), None);

        // Observe first activity baseline, then new turn.
        poller.observe_activity(ActivitySnapshot {
            conversation_id: "c1".to_owned(),
            updated_at_secs: Some(1_100),
            turns: 1,
        });
        assert_eq!(poller.decide_auto_refresh(1_300), None);
        poller.observe_activity(ActivitySnapshot {
            conversation_id: "c1".to_owned(),
            updated_at_secs: Some(1_310),
            turns: 2,
        });
        assert_eq!(
            poller.decide_auto_refresh(1_310),
            Some(AutoRefreshReason::Activity)
        );

        // Simulate reset boundary passing (+15s grace).
        poller.has_pending_activity = false;
        assert_eq!(poller.decide_auto_refresh(2_014), None);
        assert_eq!(
            poller.decide_auto_refresh(2_015),
            Some(AutoRefreshReason::Reset)
        );
    }

    #[test]
    fn backoff_and_manual_cooldown_match_constants() {
        assert_eq!(compute_auto_failure_backoff_secs(1), 60);
        assert_eq!(compute_auto_failure_backoff_secs(2), 120);
        assert_eq!(compute_auto_failure_backoff_secs(3), 300);
        assert_eq!(compute_auto_failure_backoff_secs(4), 600);
        assert_eq!(compute_auto_failure_backoff_secs(9), 600);

        let mut poller = AntigravityQuotaPoller::new(None);
        poller.cached = Some(AntigravityQuota {
            gemini: Some(AntigravityQuotaGroup {
                five_hour_remaining: Some(80),
                five_hour_resets_at: None,
                weekly_remaining: Some(60),
                weekly_resets_at: None,
            }),
            third_party: None,
            fetched_at: 1_000,
        });
        poller.last_attempt_secs = 1_000;
        assert_eq!(poller.manual_cooldown_remaining(1_003), Some(7));
        assert_eq!(poller.manual_cooldown_remaining(1_010), None);
    }
}
