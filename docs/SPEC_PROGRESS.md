# Mini System Monitor — Antigravity Integration Spec & Progress

## 1. Spec

### Goal
Integrate Antigravity usage monitoring into `Mini System Monitor.app` matching the full Usage pane layout: both `Gemini` and third-party (`Claude / GPT`) 5h/weekly quota windows (Gemini as the primary quota on the main card, both groups in the companion `Antigravity details` window) plus local transcript usage details.

### Principles & Boundaries
- **Official CLI only**: Invoke the unmodified `agy` CLI (`agy usage --json`) for quota reads; never extract OAuth tokens or call undocumented endpoints.
- **No idle network polling**:
  - Refresh local transcript logs every 10 seconds offline.
  - Display cached quota immediately on startup; run `agy usage --json` only on initial stale/missing cache, new conversation activity (min 120s interval), after a reset boundary (`+15s` grace, min 30s gap), or manual refresh (`10s` cooldown). Exponential failure backoff: `60s -> 120s -> 300s -> 600s`.
- **No new crates**: Use existing dependencies in `Cargo.toml` and the Rust standard library.
- **Linked companion windows**: Automatically close non-active companion windows (Codex controls / Antigravity details) whenever the active assistant changes via frontmost app detection or manual view selection.

### Scope
1. `src/frontmost.rs`: Detect `com.google.antigravity` as `Assistant::Antigravity`.
2. `src/antigravity_usage.rs`: Offline 10s sampling of local Antigravity App/CLI `transcript.jsonl` logs (60m rolling totals, latest session totals, context utilization vs 1M, top-4 model breakdown, and active `cwd` Git status).
3. `src/antigravity_quota.rs`: `agy usage --json` parser for both `Gemini Models` and third-party (`Claude and GPT models`) 5h/weekly windows, atomic local cache persistence, activity/reset-driven auto-refresh, failure backoff, and manual cooldown.
4. `src/main.rs`:
   - Four-way view selector (`Auto / Codex / Claude / AGY`).
   - Antigravity standard card & compact card (Gemini primary 5h/weekly quota) and `Antigravity details` companion window (both Gemini & 3P 5h/weekly bars + reset timestamps, Gemini API links, context bar + model badge, Git status, 60m & session cache hit cards, token totals, top-4 model breakdown, EN/JA + Light/Dark).
   - Automatic closure of non-active external detail/control windows when the displayed assistant changes.

## 2. Progress Checklist

- [x] Phase 1: Antigravity backend (`src/frontmost.rs`, `src/antigravity_usage.rs`, `src/antigravity_quota.rs` + unit tests) (2026-12-22, `Scripts/check.sh` passed)
- [x] Phase 2: Main cards, `Antigravity details` window, and four-way selector (`src/main.rs`) (2026-12-22, `Scripts/check.sh` passed)
- [x] Phase 3: Build, signing, and live GUI verification (`Scripts/check.sh`, `Scripts/materialize-app.sh`) (2026-12-22, passed)
- [x] Phase 4: Local `.app` replacement installation (`Scripts/install-app.sh --replace`, `codesign --verify --deep --strict`) (2026-12-22, passed)
- [x] Phase 5: Auto-close external detail/control windows on assistant switch (`src/main.rs` + unit tests + live verification) (2026-12-22, passed)
