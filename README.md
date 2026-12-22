# mini-system-monitor-rs

[English](README.md) | [日本語](README.ja.md)

Native macOS system monitor written in Rust with `eframe/egui`. It combines
local CPU and memory metrics with Codex, Claude Code, and Google Antigravity
usage in a compact desktop window, plus Codex service-tier controls, RESET
credit management, and an Antigravity details window.
The usage card follows whichever of the ChatGPT/Codex, Claude, or Antigravity
apps is in front, or can be pinned to any one of them.

## Project status

This is an independent, unofficial utility and is not affiliated with or
endorsed by OpenAI, Anthropic, or Google. Its Codex integration depends on the
local `codex app-server` interface, its Claude integration reads local Claude
Code transcript files and an undocumented Anthropic usage endpoint, and its
Antigravity integration reads local transcript logs and invokes the official
`agy` CLI (`agy usage --json`); any of these may need updates when those tools
change.

## Features

### System monitor

- CPU usage
- Memory usage and used/total GiB
- Best-effort Apple Silicon SoC/PMU temperature with the detected source
- Always-on-top full and compact display modes
- Japanese, English, or system language
- Light, dark, or system theme
- Adjustable UI text size from 10 to 32 pt

The language, theme, text-size, view, and automatic RESET preferences are
persisted.
The display mode can be toggled from the monitor surface and starts in full mode
on each launch.

### Codex, Claude, and Antigravity views

- `View: Auto / Codex / Claude / AGY` switch below the usage card
- Auto follows the frontmost app: ChatGPT/Codex shows Codex, Claude shows
  Claude, and Antigravity (`com.google.antigravity`) shows AGY
- Other apps (such as a terminal) and the monitor itself keep the previous view
- The current view is shown next to the switch as auto or pinned
- The compact mode's third column follows the same view
- Whenever the active assistant changes (via frontmost auto-detection or manual
  selection), any open companion window belonging to another assistant (Codex
  controls or Antigravity details) closes automatically

Detection reads only the frontmost app's bundle identifier every 0.5 seconds and
needs no Accessibility permission. When you use `claude`, `codex`, or `agy` in a
terminal, the terminal is in front, so pin the view you want instead.

### Antigravity usage

- Gemini 5-hour and weekly remaining quota and reset time on the main card (and
  compact mode's third column)
- Both Gemini and third-party (`Claude / GPT`) 5-hour and weekly quotas with
  reset countdowns and local timestamps in the Antigravity details window
- Offline 10-second aggregation of local Antigravity App and CLI logs for
  rolling 60-minute and latest-session token totals, cache hit rates, and
  read/new input breakdown
- Latest-session context utilization (against a 1M baseline), active model name,
  top-4 model usage breakdown, and active workspace Git status
- A separate, resizable Antigravity details window with manual quota refresh and
  quick links to Gemini API billing, usage, and spend limits

### Claude Code usage

- Claude 5-hour and weekly remaining quota, laid out like the Codex view
- Last-hour local token total, input/output, cache reads with their share of
  input, and cache writes
- Token totals count both terminal `claude` and the Claude desktop app's Code tab

### Codex usage and controls

- Codex 5-hour and weekly remaining quota
- Last-hour local token total, input/output, cached input count and share
- Standard/Fast service-tier display and selector
- RESET credit count, ordered inventory, descriptions, and nearest expiry
- Exact RESET-credit expiry in the macOS system time zone plus relative time
- Optional automatic RESET use when the weekly remaining quota reaches 0%
- A separate, resizable Codex controls window
- Manual refresh and links to Codex usage and OpenAI status

RESET expiry timestamps are absolute values from Codex. The app converts them
with the macOS system time-zone rules, independently of the selected UI
language. A Mac set to Japan therefore shows `JST`; zones with daylight saving
time use the abbreviation and offset that apply to the expiry date. UTC is used
only if local conversion is unavailable.

## Use it alone or with cache-band

The monitor is a complete app on its own. It also serves one optional
companion, [cache-band](https://github.com/mlabo-org/cache-band), a Claude Code
mod that shows the prompt-cache read rate above Claude Code's prompt.

| You want | Install | What runs |
| --- | --- | --- |
| The monitor window only | This app ([Install](#install-with-codex-or-the-terminal)) | The window. Nothing else; the JSON mode below stays unused. |
| The window and the band in Claude Code | This app first, then cache-band ([its install steps](https://github.com/mlabo-org/cache-band#install)) | The window when you open it, plus a short `--claude-cache-json` run of this app's executable, started by the mod at the end of each Claude Code turn and every 30 seconds |
| The band only | Both, as in the row above | The same short runs; the window can stay closed |

For band users:

- cache-band runs this app's executable itself, so the window does not need to
  be open. Each run prints one line of JSON and exits in well under a second;
  it does not open a window and does not touch the running app.
- The band's `session` and `all 60m` figures come from the same code as the
  Claude view's last-hour figures, so the band and the window agree.
- cache-band looks for the executable at
  `/Applications/Mini System Monitor.app/Contents/MacOS/mini-system-monitor-rs`.
  If you install the app elsewhere, set cache-band's `monitorPath` option to
  the executable inside your app.
- The flag exists from commit `30cde93` (2026-10-17). With an older build the
  band says `Mini System Monitor too old`; update the app with
  `Scripts/install-app.sh … --replace`. The mod never runs an older build,
  because it would open its window instead.
- The JSON format is described in
  [Reading the numbers from other tools](#reading-the-numbers-from-other-tools).

## UI preview

Quota, RESET, and token values depend on the signed-in account and local usage;
the screenshots below show example states.

### Codex view

<p>
  <img src="docs/images/system-monitor-dark-ja.png" alt="Codex view detected automatically, in Japanese with the dark theme" width="360">
  <img src="docs/images/system-monitor-light-en.png" alt="Codex view detected automatically, in English with the light theme" width="360">
</p>

### Claude view

<p>
  <img src="docs/images/claude-usage-dark-ja.png" alt="Claude view detected automatically, in Japanese with the dark theme" width="360">
  <img src="docs/images/claude-usage-light-en.png" alt="Claude view detected automatically, in English with the light theme" width="360">
</p>

### Codex controls

<img src="docs/images/codex-controls-dark-en.png" alt="Codex controls window in English with the dark theme" width="520">

### Antigravity view and details

<p>
  <img src="docs/images/antigravity-usage-dark-ja.png" alt="Antigravity view in Japanese with the dark theme" width="360">
  <img src="docs/images/antigravity-details-dark-ja.png" alt="Antigravity details window in Japanese with the dark theme" width="340">
</p>

## Codex connection

The app starts a local `codex app-server` process over stdio and initializes a
JSON-RPC connection. It looks for a viable Codex executable in the local
environment and supported Codex/ChatGPT app locations.

Normal refreshes read:

- `account/rateLimits/read`
- `config/read`

The Codex poller runs separately from the system-metrics sampler, normally every
60 seconds, and backs off after failures while retaining the last good result.

The app does not require an OpenAI API key and does not scrape web pages. It does
require a working, signed-in local Codex installation whose app-server supports
the methods above.

### Last-hour tokens

The token panel reads local session records under `CODEX_HOME` (default:
`~/.codex`) and aggregates usage recorded within the rolling last 60 minutes,
refreshing every 5 seconds. It works independently of account-quota polling and
includes records from before monitor startup and archived tasks.

- Total is input plus output. Cached input is part of input, and reasoning is part
  of output; neither is added twice.
- The cache percentage is cached input tokens divided by all input tokens, not
  the percentage of requests hitting the cache. Zero input displays `--`.
- Repeated notifications and historical usage copied into forks are not counted
  twice.
- Other-device, cloud and not-yet-recorded in-flight usage may be absent. These
  numbers are not quota consumption or billed cost.
- Incomplete readable data is marked “partial”; unavailable records display an
  unavailable state, distinct from a successfully measured zero.

Codex may change its local record format. The monitor does not modify the records
or retain or transmit conversation text.

### Operations that change Codex state

Selecting Standard or Fast writes the corresponding Codex user configuration
through `config/batchWrite`, reloads it, and verifies the effective value.

Automatic RESET is **off by default**. When enabled, it consumes a credit only
when all of the following are true:

- the Codex weekly window is the expected 10,080-minute window;
- weekly remaining quota is exactly 0%;
- a complete RESET-credit inventory is available;
- the same weekly reset boundary has not already been handled.

The nearest-expiring eligible credit is selected. An idempotency journal at
`~/Library/Application Support/mini-system-monitor-rs/codex-auto-reset.json`
prevents duplicate consumption across retries or restarts.

## Claude quota

The remaining quota comes from `https://api.anthropic.com/api/oauth/usage`, the
same undocumented endpoint other open-source Claude usage monitors use. It is not
part of Anthropic's public API, may change or stop working at any time, and it is
unconfirmed whether Anthropic's terms allow third-party tools to call it. Use it
at your own risk.

- The access token is the one Claude Code stores in the login keychain
  (`Claude Code-credentials`), read with `/usr/bin/security` right before each
  request.
- The token is passed to `/usr/bin/curl` on stdin, so it never appears in process
  arguments. It is kept only in memory and never logged or written, and the app
  never uses the refresh token itself.
- A token within a minute of expiry is not used. Claude Code inside the desktop
  app does not renew this keychain token, so the app hands the renewal to
  Claude Code, as CodexBar does: it starts `~/.local/bin/claude` in a
  pseudo-terminal inside its own folder
  (`~/Library/Application Support/mini-system-monitor-rs/claude-probe`), opens
  `/status`, and lets Claude Code renew and store the token. The run counts as a
  renewal only when the keychain item actually changes; otherwise it is retried
  after 20 seconds, doubling up to 5 minutes.
- That `claude` run has no tools, MCP servers, hooks, Remote Control, or
  auto-update, and its session transcript is deleted. On the first run it
  answers Claude Code's folder-trust question with yes for that folder only.
- The quota is fetched every 3 minutes, backing off up to 15 minutes after
  server-side failures. While the token is missing or expired, the keychain is
  rechecked every 30 seconds. Values kept from an earlier fetch are shown faded.
  Reset countdowns update locally.
- Only the 5-hour (`five_hour`) and weekly (`seven_day`) windows are shown.

## Claude Code usage records

The Claude view reads Claude Code transcripts under `CLAUDE_CONFIG_DIR` (default:
`~/.claude`) in `projects/**/*.jsonl`, including subagent transcripts, and
refreshes every 5 seconds. Only newly appended lines are read after the first
pass.

- Each API response records its own `usage`. A streamed response is written as
  several lines with the same message ID, so each message ID is counted once.
- Claude reports uncached input, cache reads, and cache writes separately. The
  displayed input is their sum, and total is input plus output.
- The cache percentage is cache-read tokens divided by all input tokens. `Write`
  is cache-creation input.
- The window is the rolling last 60 minutes by record time. It is not a Claude
  quota window; remaining quota comes from the endpoint above.
- claude.ai, regular chats in the Claude app, and other devices leave no local
  Claude Code transcript and are not counted.
- Unreadable or malformed records are marked “partial”; a missing directory
  displays an unavailable state.

The monitor does not modify the transcripts or retain or transmit conversation
text.

### Reading the numbers from other tools

The same totals can be printed as one line of JSON without opening the window,
for other local tools such as [cache-band](https://github.com/mlabo-org/cache-band),
a Claude Code mod that shows the cache rate above the prompt (see
[Use it alone or with cache-band](#use-it-alone-or-with-cache-band)).

```bash
"/Applications/Mini System Monitor.app/Contents/MacOS/mini-system-monitor-rs" --claude-cache-json --session <session-id>
```

- `window` is the same last-60-minutes total as the Claude view (`input` is all
  input including cache reads and writes; `cache_read` and `cache_write` are
  parts of it).
- With `--session`, `session` adds that session's transcript and its subagent
  transcripts, with no time window. `found` is `false` when no transcript has
  that ID.
- Invalid arguments print the usage to standard error and exit with code 2.

## Antigravity quota and usage records

### Quota (Gemini and third-party pools)

Remaining quota is fetched exclusively through the unmodified official `agy` CLI
(`agy usage --json`). The app never extracts OAuth tokens or calls undocumented
Antigravity endpoints. Both `Gemini Models` and `Claude and GPT models`
(third-party) 5-hour and weekly windows are fetched; the main card displays the
Gemini pool and the details window displays both.

- The latest fetched quota is cached atomically at
  `~/Library/Application Support/mini-system-monitor-rs/antigravity-quota-cache.json`
  for instant display on startup.
- No network polling occurs while idle. `agy usage --json` runs only when the
  initial cache is missing/stale, when local transcripts record new conversation
  activity (minimum 2-minute interval), after a reset boundary passes (`+15s`
  grace, minimum 30-second gap), or on manual refresh (`10s` cooldown).
- Consecutive automatic failures back off (`60s -> 120s -> 300s -> 600s`) while
  retaining the last good quota.

### Local usage records

The Antigravity view scans local transcripts at
`~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl` and
`~/.gemini/antigravity-cli/brain/*/.system_generated/logs/transcript.jsonl`
every 10 seconds with no network calls.

- `PLANNER_RESPONSE` rows are aggregated into rolling 60-minute totals, latest
  session totals, cache hit rates (`cache_read / total_input`), top-4 models,
  and latest-turn context utilization (vs. 1M).
- When the latest session records a workspace `cwd`, `git status --porcelain=v1 --branch`
  is read to display branch name, change count, and ahead/behind counts.
- The monitor never modifies transcripts or stores or transmits conversation
  text.

## Temperature behavior

On macOS, temperature collection first tries the private IOHID sensor route,
then `sysinfo` components, followed by bounded external-command fallbacks for
`osx-cpu-temp`, `istats`, and `powermetrics` when available. This is a
best-effort Apple Silicon SoC/PMU reading, not a guaranteed individual CPU-core
temperature. If no valid source is available, the UI shows `温度 --` / `Temp --`.

## Requirements

- macOS 14 or later for the packaged app
- The Rust toolchain pinned by `rust-toolchain.toml`
- Xcode Command Line Tools for native linking, bundle validation, and signing
- A working Codex CLI, Codex app, or ChatGPT app for Codex usage features
- An authenticated Codex session for account data
- Claude Code (terminal or the Claude desktop app's Code tab) for Claude usage,
  signed in with a Claude subscription for the remaining quota
- Google Antigravity (App or CLI) and a signed-in official `agy` CLI for
  Antigravity usage and quota

The system monitor continues to work when Codex, Claude, or Antigravity data is
unavailable.

Fetch the locked Rust dependencies once after cloning:

```bash
cargo fetch --locked
```

## Build and run the native app

```bash
Scripts/materialize-app.sh
Scripts/run-app.sh
```

The materializer performs a locked, offline release build, ad-hoc signs and
verifies the bundle, then atomically refreshes the stable local runtime at
`dist/Mini System Monitor.app`. The launcher verifies that the bundle executable
exists and is executable, then opens the native app directly. It does not invoke
Cargo or use a binary under `target/`.

If the bundle or `dist/Mini System Monitor.app/Contents/MacOS/mini-system-monitor-rs`
is missing or not executable, `Scripts/run-app.sh` stops with the exact
materialization action. Run `Scripts/materialize-app.sh` again; do not use
`cargo run` or a `target/` binary as a runtime fallback.

Because materialization builds offline, run `cargo fetch --locked` once first on
a fresh clone.

## Development-only source execution

When explicitly developing the Rust source, this command is available:

```bash
cargo run --locked
```

This is not the normal user runtime, installed route, or runnable handoff.

## Build a bundle at a custom packaging location

```bash
Scripts/build-app.sh --output /path/to/package-output
```

This performs a locked, offline release build and produces an ad-hoc signed and
verified `Mini System Monitor.app` below the requested packaging directory using
the source-owned icon and bundle metadata. The destination app must not already
exist. This command is a construction primitive; use `Scripts/materialize-app.sh`
for the stable local runtime.

To install it, quit any running older copy and use the source-owned installer
described below.

The ad-hoc signature is intended for local use. Distributing a downloadable app
to other users requires an Apple Developer ID signature and notarization.

## Install with Codex or the terminal

This repository includes `AGENTS.md`, so Codex can discover the locked setup,
build, validation, and installation commands directly from the repository.
After fetching dependencies, install to the system Applications folder with:

```bash
Scripts/install-app.sh --destination "/Applications/Mini System Monitor.app"
```

The installer refuses to overwrite an existing app. After quitting the running
app, an explicitly authorized replacement can be installed with:

```bash
Scripts/install-app.sh \
  --destination "/Applications/Mini System Monitor.app" \
  --replace
```

Replacement preserves the previous app beside the destination as a timestamped
`Mini System Monitor.previous-*.app` bundle and reports its exact path. The same
command can be given to Codex after opening the cloned repository. Installation
changes the selected Applications directory and may require macOS permission.

## Validate

```bash
Scripts/check.sh
```

The check script runs formatting, tests, Clippy, and the development build in a
dedicated temporary Cargo target directory. It removes that directory on
success, failure, or interruption, so validation does not leave `target/` in
the repository.

When validating the normal packaged runtime, materialize it and execute the app
or its bundle executable directly from `dist/Mini System Monitor.app`; do not
use Cargo as the runtime wrapper.

## Acknowledgements

The Claude quota feature follows the approach that these open-source projects
worked out and documented openly. Many thanks to their authors for sharing it:

- [claude-usage-bar](https://github.com/hamin-apple/claude-usage-bar) by
  [@hamin-apple](https://github.com/hamin-apple) — reading Claude Code's
  keychain token and calling the usage endpoint, and the careful policy of
  keeping the token in memory only and never refreshing it
- [claudecodeusage](https://github.com/cmenesese/claudecodeusage) by
  [@cmenesese](https://github.com/cmenesese) — the keychain and usage-endpoint
  route, and a polling interval gentle on the endpoint

- [CodexBar](https://github.com/steipete/CodexBar) by
  [@steipete](https://github.com/steipete) — handing an expired Claude Code
  sign-in back to the `claude` CLI through `/status` in a pseudo-terminal,
  verifying the renewal by the keychain change, and the probe's launch options
  and retry timing

No code was copied from claude-usage-bar or claudecodeusage; this repository
reimplements their approach in Rust. The sign-in renewal in
`src/claude_renew.rs` is a Rust port of CodexBar's delegated refresh
(Copyright (c) 2026 Peter Steinberger, MIT License); its license text is in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Their work made this
feature possible.

## License

Released under the [MIT License](LICENSE).
