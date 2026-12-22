//! Read-only accounting of local Antigravity transcript token usage, context
//! size, model breakdown, and active workspace Git status.
//!
//! Scans local transcript logs without any network calls:
//! `~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl` and
//! `~/.gemini/antigravity-cli/brain/*/.system_generated/logs/transcript.jsonl`.

use crate::token_usage::timestamp_secs;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const CONTEXT_LIMIT_ASSUMED: u64 = 1_000_000;
const WINDOW_SECS: i64 = 60 * 60;
const GIT_TIMEOUT: Duration = Duration::from_secs(2);
const GIT_POLL_INTERVAL: Duration = Duration::from_millis(20);
const MAX_TOP_MODELS: usize = 4;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AntigravityTokenTotals {
    pub fresh_input_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub turns: u64,
}

impl AntigravityTokenTotals {
    pub fn add_turn(&mut self, fresh_input: u64, cache_read: u64, output: u64) {
        self.fresh_input_tokens = self.fresh_input_tokens.saturating_add(fresh_input);
        self.cache_read_tokens = self.cache_read_tokens.saturating_add(cache_read);
        let input = fresh_input.saturating_add(cache_read);
        self.total_input_tokens = self.total_input_tokens.saturating_add(input);
        self.output_tokens = self.output_tokens.saturating_add(output);
        self.total_tokens = self
            .total_tokens
            .saturating_add(input)
            .saturating_add(output);
        self.turns = self.turns.saturating_add(1);
    }

    pub fn cache_hit_rate(&self) -> Option<f64> {
        if self.total_input_tokens == 0 {
            None
        } else {
            Some(self.cache_read_tokens as f64 / self.total_input_tokens as f64)
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AntigravityModelUsage {
    pub model: String,
    pub totals: AntigravityTokenTotals,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AntigravitySessionSummary {
    pub conversation_id: String,
    pub source: String,
    pub model: Option<String>,
    pub cwd: Option<String>,
    pub latest_context_tokens: u64,
    pub updated_at_secs: Option<i64>,
    pub totals: AntigravityTokenTotals,
}

impl AntigravitySessionSummary {
    pub fn context_percent(&self) -> u8 {
        ((self.latest_context_tokens as f64 / CONTEXT_LIMIT_ASSUMED as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8
    }

    pub fn activity_snapshot(&self) -> ActivitySnapshot {
        ActivitySnapshot {
            conversation_id: self.conversation_id.clone(),
            updated_at_secs: self.updated_at_secs,
            turns: self.totals.turns,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActivitySnapshot {
    pub conversation_id: String,
    pub updated_at_secs: Option<i64>,
    pub turns: u64,
}

pub fn has_new_activity(prev: Option<&ActivitySnapshot>, next: Option<&ActivitySnapshot>) -> bool {
    let (Some(prev), Some(next)) = (prev, next) else {
        return false;
    };
    if let Some(next_at) = next.updated_at_secs
        && prev.updated_at_secs.is_none_or(|prev_at| next_at > prev_at)
    {
        return true;
    }
    if next.conversation_id == prev.conversation_id && next.turns > prev.turns {
        return true;
    }
    false
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AntigravityGitStatus {
    pub cwd: String,
    pub branch: String,
    pub clean: bool,
    pub changed_files: usize,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AntigravityLocalUsage {
    pub window: AntigravityTokenTotals,
    pub by_model: Vec<AntigravityModelUsage>,
    pub latest_session: Option<AntigravitySessionSummary>,
    pub git_status: Option<AntigravityGitStatus>,
    pub scanned_files: usize,
    pub failed_files: usize,
}

#[derive(Clone, Debug)]
struct PlannerEvent {
    created_at_secs: Option<i64>,
    fresh_input: u64,
    cache_read: u64,
    output: u64,
    model: String,
}

#[derive(Clone, Debug)]
struct ParsedTranscript {
    session_totals: AntigravityTokenTotals,
    events: Vec<PlannerEvent>,
    latest_context_tokens: u64,
    latest_model: Option<String>,
    latest_at_secs: Option<i64>,
    session_cwd: Option<String>,
}

struct CachedTranscript {
    length: u64,
    modified: (i64, i64),
    parsed: ParsedTranscript,
}

struct TranscriptCandidate {
    source: &'static str,
    conversation_id: String,
    path: PathBuf,
    file_id: (u64, u64),
    length: u64,
    modified: (i64, i64),
    mtime_secs: i64,
}

pub struct AntigravityUsageSampler {
    roots: Vec<(&'static str, PathBuf)>,
    cache: HashMap<(u64, u64), CachedTranscript>,
    read_git: bool,
}

impl AntigravityUsageSampler {
    pub fn from_env() -> Self {
        let mut roots = Vec::new();
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            roots.push((
                "app",
                home.join(".gemini").join("antigravity").join("brain"),
            ));
            roots.push((
                "cli",
                home.join(".gemini").join("antigravity-cli").join("brain"),
            ));
        }
        Self {
            roots,
            cache: HashMap::new(),
            read_git: true,
        }
    }

    #[cfg(test)]
    fn with_roots(roots: Vec<(&'static str, PathBuf)>, read_git: bool) -> Self {
        Self {
            roots,
            cache: HashMap::new(),
            read_git,
        }
    }

    pub fn sample(&mut self, now_secs: i64) -> AntigravityLocalUsage {
        let cutoff_secs = now_secs.saturating_sub(WINDOW_SECS);
        let mut candidates = list_transcript_files(&self.roots);
        candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.modified));

        let mut window_totals = AntigravityTokenTotals::default();
        let mut by_model_map: HashMap<String, AntigravityTokenTotals> = HashMap::new();
        let mut latest_session: Option<AntigravitySessionSummary> = None;
        let mut scanned_files = 0;
        let mut failed_files = 0;
        let mut live_ids = HashSet::new();

        for (index, candidate) in candidates.into_iter().enumerate() {
            if index > 0 && candidate.mtime_secs <= cutoff_secs {
                continue;
            }
            live_ids.insert(candidate.file_id);

            let parsed_ok = match self.cache.get(&candidate.file_id) {
                Some(cached)
                    if cached.length == candidate.length
                        && cached.modified == candidate.modified =>
                {
                    true
                }
                _ => match parse_transcript(&candidate.path) {
                    Ok(parsed) => {
                        self.cache.insert(
                            candidate.file_id,
                            CachedTranscript {
                                length: candidate.length,
                                modified: candidate.modified,
                                parsed,
                            },
                        );
                        true
                    }
                    Err(_) => false,
                },
            };

            if !parsed_ok {
                failed_files += 1;
                continue;
            }
            let Some(cached) = self.cache.get(&candidate.file_id) else {
                failed_files += 1;
                continue;
            };
            let parsed = &cached.parsed;
            scanned_files += 1;

            for event in &parsed.events {
                if let Some(created_at) = event.created_at_secs
                    && created_at > cutoff_secs
                {
                    window_totals.add_turn(event.fresh_input, event.cache_read, event.output);
                    by_model_map
                        .entry(event.model.clone())
                        .or_default()
                        .add_turn(event.fresh_input, event.cache_read, event.output);
                }
            }

            if parsed.session_totals.turns > 0 {
                let candidate_at = parsed.latest_at_secs.unwrap_or(0);
                let is_newer = latest_session
                    .as_ref()
                    .is_none_or(|current| candidate_at > current.updated_at_secs.unwrap_or(0));
                if is_newer {
                    latest_session = Some(AntigravitySessionSummary {
                        conversation_id: candidate.conversation_id,
                        source: candidate.source.to_owned(),
                        model: parsed.latest_model.clone(),
                        cwd: parsed.session_cwd.clone(),
                        latest_context_tokens: parsed.latest_context_tokens,
                        updated_at_secs: parsed.latest_at_secs,
                        totals: parsed.session_totals,
                    });
                }
            }
        }

        self.cache.retain(|id, _| live_ids.contains(id));

        let mut by_model: Vec<AntigravityModelUsage> = by_model_map
            .into_iter()
            .map(|(model, totals)| AntigravityModelUsage { model, totals })
            .collect();
        by_model.sort_by(|left, right| {
            right
                .totals
                .total_tokens
                .cmp(&left.totals.total_tokens)
                .then_with(|| left.model.cmp(&right.model))
        });
        by_model.truncate(MAX_TOP_MODELS);

        let git_status = if self.read_git {
            latest_session
                .as_ref()
                .and_then(|session| session.cwd.as_deref())
                .and_then(read_git_status)
        } else {
            None
        };

        AntigravityLocalUsage {
            window: window_totals,
            by_model,
            latest_session,
            git_status,
            scanned_files,
            failed_files,
        }
    }
}

fn list_transcript_files(roots: &[(&'static str, PathBuf)]) -> Vec<TranscriptCandidate> {
    let mut files = Vec::new();
    for (source, root) in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }
            let conversation_id = entry.file_name().to_string_lossy().into_owned();
            let path = entry
                .path()
                .join(".system_generated")
                .join("logs")
                .join("transcript.jsonl");
            let Ok(metadata) = fs::metadata(&path) else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            files.push(TranscriptCandidate {
                source,
                conversation_id,
                path,
                file_id: (metadata.dev(), metadata.ino()),
                length: metadata.len(),
                modified: (metadata.mtime(), metadata.mtime_nsec()),
                mtime_secs: metadata.mtime(),
            });
        }
    }
    files
}

#[derive(Deserialize)]
struct MetaRow {
    content: Option<String>,
}

#[derive(Deserialize)]
struct PlannerRow {
    #[serde(rename = "type")]
    row_type: Option<String>,
    #[serde(default)]
    input_tokens: Option<u64>,
    #[serde(default)]
    cache_read_tokens: Option<u64>,
    #[serde(default)]
    output_tokens: Option<u64>,
    model: Option<String>,
    created_at: Option<String>,
}

fn parse_transcript(path: &Path) -> std::io::Result<ParsedTranscript> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut session_totals = AntigravityTokenTotals::default();
    let mut events = Vec::new();
    let mut latest_context_tokens = 0_u64;
    let mut latest_model: Option<String> = None;
    let mut latest_at_secs: Option<i64> = None;
    let mut session_cwd: Option<String> = None;

    for line_result in reader.lines() {
        let line = line_result?;
        if line.is_empty() {
            continue;
        }
        if session_cwd.is_none()
            && line.contains("cwd=")
            && let Ok(meta) = serde_json::from_str::<MetaRow>(&line)
            && let Some(content) = meta.content
        {
            for text_line in content.lines() {
                if let Some(rest) = text_line.strip_prefix("cwd=") {
                    let trimmed = rest.trim();
                    if !trimmed.is_empty() {
                        session_cwd = Some(trimmed.to_owned());
                        break;
                    }
                }
            }
        }
        if !line.contains("\"PLANNER_RESPONSE\"") {
            continue;
        }
        let Ok(row) = serde_json::from_str::<PlannerRow>(&line) else {
            continue;
        };
        if row.row_type.as_deref() != Some("PLANNER_RESPONSE") {
            continue;
        }
        let fresh_input = row.input_tokens.unwrap_or(0);
        let cache_read = row.cache_read_tokens.unwrap_or(0);
        let output = row.output_tokens.unwrap_or(0);
        let model = row
            .model
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "unknown".to_owned());
        let created_at_secs = row.created_at.as_deref().and_then(timestamp_secs);

        session_totals.add_turn(fresh_input, cache_read, output);

        if let Some(ts) = created_at_secs
            && latest_at_secs.is_none_or(|prev| ts >= prev)
        {
            latest_at_secs = Some(ts);
            latest_context_tokens = fresh_input.saturating_add(cache_read);
            latest_model = Some(model.clone());
        }

        events.push(PlannerEvent {
            created_at_secs,
            fresh_input,
            cache_read,
            output,
            model,
        });
    }

    Ok(ParsedTranscript {
        session_totals,
        events,
        latest_context_tokens,
        latest_model,
        latest_at_secs,
        session_cwd,
    })
}

fn read_git_status(cwd: &str) -> Option<AntigravityGitStatus> {
    let output = run_git_status(cwd)?;
    parse_git_status(cwd, &output)
}

fn run_git_status(cwd: &str) -> Option<String> {
    let mut child = Command::new("/usr/bin/git")
        .args(["-C", cwd, "status", "--porcelain=v1", "--branch"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut buf = String::new();
        let _ = stdout.read_to_string(&mut buf);
        buf
    });

    let deadline = Instant::now() + GIT_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = reader.join().ok()?;
                return status.success().then_some(text);
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();
                    return None;
                }
                thread::sleep(GIT_POLL_INTERVAL);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return None;
            }
        }
    }
}

fn parse_git_status(cwd: &str, stdout: &str) -> Option<AntigravityGitStatus> {
    let lines: Vec<&str> = stdout.lines().filter(|line| !line.is_empty()).collect();
    let header = *lines.first()?;
    let mut branch = "HEAD".to_owned();
    let mut ahead = 0_u32;
    let mut behind = 0_u32;

    if let Some(rest) = header.strip_prefix("## ") {
        let branch_part = if let Some(bracket_start) = rest.rfind(" [")
            && rest.ends_with(']')
        {
            let meta = &rest[bracket_start + 2..rest.len() - 1];
            for token in meta.split(',') {
                let token = token.trim();
                if let Some(value) = token.strip_prefix("ahead ") {
                    ahead = value.trim().parse().unwrap_or(0);
                } else if let Some(value) = token.strip_prefix("behind ") {
                    behind = value.trim().parse().unwrap_or(0);
                }
            }
            &rest[..bracket_start]
        } else {
            rest
        };

        branch = if let Some(initial) = branch_part.strip_prefix("No commits yet on ") {
            initial.trim().to_owned()
        } else if let Some((local, _)) = branch_part.split_once("...") {
            local.trim().to_owned()
        } else {
            branch_part.trim().to_owned()
        };
    }

    let changed_files = lines.len().saturating_sub(1);
    Some(AntigravityGitStatus {
        cwd: cwd.to_owned(),
        branch,
        clean: changed_files == 0,
        changed_files,
        ahead,
        behind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("msm-agy-usage-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_git_porcelain_branch_and_counts() {
        let out = "## main...origin/main [ahead 2, behind 1]\n M src/main.rs\n?? docs/a.md\n";
        let status = parse_git_status("/tmp/repo", out).unwrap();
        assert_eq!(status.branch, "main");
        assert!(!status.clean);
        assert_eq!(status.changed_files, 2);
        assert_eq!(status.ahead, 2);
        assert_eq!(status.behind, 1);

        let clean = parse_git_status("/tmp/repo", "## No commits yet on feature\n").unwrap();
        assert_eq!(clean.branch, "feature");
        assert!(clean.clean);
        assert_eq!(clean.changed_files, 0);
    }

    #[test]
    fn aggregates_recent_window_session_context_and_top_models() {
        let root = unique_temp_dir("agg");
        let conv_dir = root.join("conv-1").join(".system_generated").join("logs");
        fs::create_dir_all(&conv_dir).unwrap();
        let transcript = conv_dir.join("transcript.jsonl");
        let mut f = File::create(&transcript).unwrap();
        writeln!(
            f,
            r#"{{"type":"SYSTEM","content":"zone=user\ncwd=/tmp/demo-repo\n"}}"#
        )
        .unwrap();
        // Old event outside 60m window (included in session total, excluded from 60m window).
        writeln!(
            f,
            r#"{{"type":"PLANNER_RESPONSE","model":"gemini-4-neon-high","input_tokens":1000,"cache_read_tokens":9000,"output_tokens":500,"created_at":"2026-12-22T06:00:00Z"}}"#
        )
        .unwrap();
        // Recent events inside 60m window.
        writeln!(
            f,
            r#"{{"type":"PLANNER_RESPONSE","model":"gemini-4-neon-high","input_tokens":2000,"cache_read_tokens":78000,"output_tokens":1000,"created_at":"2026-12-22T08:10:00Z"}}"#
        )
        .unwrap();
        writeln!(
            f,
            r#"{{"type":"PLANNER_RESPONSE","model":"claude-opus","input_tokens":500,"cache_read_tokens":4500,"output_tokens":300,"created_at":"2026-12-22T08:12:00Z"}}"#
        )
        .unwrap();
        drop(f);

        let now = timestamp_secs("2026-12-22T08:15:00Z").unwrap();
        let mut sampler = AntigravityUsageSampler::with_roots(vec![("app", root.clone())], false);
        let usage = sampler.sample(now);

        assert_eq!(usage.scanned_files, 1);
        assert_eq!(usage.failed_files, 0);
        // 60m window: (2000+78000+1000) + (500+4500+300) = 81000 + 5300 = 86300
        assert_eq!(usage.window.total_tokens, 86_300);
        assert_eq!(usage.window.turns, 2);
        assert_eq!(usage.by_model.len(), 2);
        assert_eq!(usage.by_model[0].model, "gemini-4-neon-high");
        assert_eq!(usage.by_model[1].model, "claude-opus");

        let session = usage.latest_session.expect("latest session");
        assert_eq!(session.conversation_id, "conv-1");
        assert_eq!(session.source, "app");
        assert_eq!(session.cwd.as_deref(), Some("/tmp/demo-repo"));
        assert_eq!(session.model.as_deref(), Some("claude-opus"));
        assert_eq!(session.latest_context_tokens, 5_000);
        assert_eq!(session.totals.turns, 3);
        assert_eq!(session.totals.total_tokens, 96_800);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn activity_detection_matches_usage_pane_rules() {
        let a = ActivitySnapshot {
            conversation_id: "c1".to_owned(),
            updated_at_secs: Some(100),
            turns: 2,
        };
        let same = a.clone();
        assert!(!has_new_activity(Some(&a), Some(&same)));

        let newer_time = ActivitySnapshot {
            conversation_id: "c2".to_owned(),
            updated_at_secs: Some(105),
            turns: 1,
        };
        assert!(has_new_activity(Some(&a), Some(&newer_time)));

        let more_turns = ActivitySnapshot {
            conversation_id: "c1".to_owned(),
            updated_at_secs: Some(100),
            turns: 3,
        };
        assert!(has_new_activity(Some(&a), Some(&more_turns)));
    }
}
