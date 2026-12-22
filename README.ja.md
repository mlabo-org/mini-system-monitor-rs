# mini-system-monitor-rs

[English](README.md) | [日本語](README.ja.md)

`eframe/egui` と Rust で実装したmacOSネイティブのシステムモニターです。コンパクトなデスクトップウインドウに、ローカルのCPU・メモリ情報、Codex・Claude Code・Google Antigravityの利用状況、Codexのサービスティア操作とRESETクレジット管理、Antigravityの詳細ビューをまとめて表示します。利用状況のカードは、前面にあるChatGPT/Codex・Claude・Antigravityアプリに合わせて自動で切り替わり、いずれかに固定することもできます。

## プロジェクトの位置づけ

本プロジェクトは独立した非公式ユーティリティであり、OpenAI・Anthropic・Googleとの提携や承認を受けた製品ではありません。Codex連携はローカルの `codex app-server` インターフェースに、Claude連携はローカルのClaude Code会話記録ファイルとAnthropicの非公開の利用状況APIに、Antigravity連携は公式の `agy` CLI（`agy usage --json`）とローカルの会話記録ファイルに依存するため、各ツール側の変更に応じて更新が必要になる場合があります。

## 機能

### システムモニター

- CPU使用率
- メモリ使用率と使用量・総容量（GiB）
- 検出元を併記するApple Silicon SoC/PMU温度のベストエフォート取得
- 常に最前面へ表示する通常表示とコンパクト表示
- 日本語、英語、システム言語
- ライト、ダーク、システムテーマ
- 10〜32 ptで調整できるUI文字サイズ

言語、テーマ、文字サイズ、表示切り替え、RESET自動使用の設定は保存されます。表示モードはモニター画面から切り替えられ、起動時は通常表示になります。

### Codex・Claude・Antigravityの表示切り替え

- 利用状況カードの下に `表示: 自動 / Codex / Claude / AGY` のスイッチ
- 自動では前面のアプリに追従します。ChatGPT/CodexならCodex、ClaudeならClaude、Antigravity（`com.google.antigravity`）ならAGYを表示します
- ターミナルなど他のアプリや、モニター自身が前面のときは直前の表示を保ちます
- スイッチの横に、今の表示と「自動」か「固定」かを表示します
- コンパクト表示の3列目も同じ表示に切り替わります
- 表示対象が別ハーネスへ切り替わったとき（前面アプリ自動検知・手動切替のどちらも）、非選択になった側の外部ウィンドウ（Codex管理／Antigravity詳細）は自動で閉じます

判定は0.5秒ごとに前面アプリのバンドルIDを読むだけで、アクセシビリティ権限は不要です。ターミナルで `claude`・`codex`・`agy` を使うときは前面がターミナルになるため、見たい方に固定してください。

### Antigravityの利用状況

- Gemini枠の5時間枠・週間枠残量とリセット時刻をメインカードに表示（コンパクト表示も同枠を表示）
- Antigravity詳細ウィンドウでは、Gemini枠とAGY内3P枠（`Claude / GPT`）の両方の5時間枠・週間枠残量とリセット日時を表示
- このMacのAntigravity App / CLIローカルログから集計した直近60分・最新セッションのトークン合計、キャッシュ率と読込／新規入力内訳
- 最新セッションのコンテキスト使用率（1M上限基準）とモデル名、上位4モデルの利用内訳
- 最新セッション作業ディレクトリのGitブランチ・変更件数・ahead/behind
- 独立したサイズ変更可能なAntigravity詳細ウィンドウ（手動クォータ更新、GEMINI APIの残高・課金／使用量／上限へのリンク付き）

### Claude Codeの利用状況

- Claudeの5時間枠・週間枠の残量（Codex表示と同じ並び）
- このMacの直近1時間のトークン合計、入力・出力、キャッシュ読込と入力に占める割合、キャッシュ書込
- トークン集計はターミナルの `claude` とClaudeデスクトップアプリのCodeタブの両方が対象

### Codex利用状況と操作

- Codexの5時間枠・週間枠の残量
- このMacの直近1時間のトークン合計、入力・出力、キャッシュ入力数と割合
- Standard/Fastサービスティアの表示と切り替え
- RESETクレジット数、並び順、説明、最短有効期限
- macOSのシステムタイムゾーンによるRESETクレジットの正確な期限と相対時間
- 週間残量が0%になった場合の任意のRESET自動使用
- 独立したサイズ変更可能なCodex管理ウィンドウ
- 手動更新、Codex利用状況ページ、OpenAIステータスへのリンク

RESETの期限はCodexから絶対時刻として取得します。表示言語とは独立してmacOSのシステムタイムゾーン規則で変換するため、日本に設定されたMacでは `JST`、夏時間のある地域では期限日時に適用される略称とオフセットを表示します。ローカル変換が利用できない場合のみUTCへフォールバックします。

## 単体で使う・cache-band と併用する

モニターはこれだけで完結したアプリです。加えて、任意の相棒として [cache-band](https://github.com/mlabo-org/cache-band) に数字を渡せます。cache-band は、Claude Code の入力欄の上にプロンプトキャッシュの読み込み率を出す mod です。

| やりたいこと | 入れるもの | 動くもの |
| --- | --- | --- |
| モニターの画面だけ使う | このアプリ（[インストール](#codexまたはターミナルからインストール)） | 画面だけ。下の JSON 出力は使われません |
| 画面と Claude Code の帯の両方 | 先にこのアプリ、次に cache-band（[cache-band の導入手順](https://github.com/mlabo-org/cache-band/blob/main/README.ja.md#導入)） | 開いたときの画面に加えて、mod が Claude Code のターンの終わりごとと30秒ごとに、このアプリの実行ファイルを `--claude-cache-json` で短時間だけ動かします |
| 帯だけ使う | 上と同じく両方 | 同じ短い実行だけ。画面は閉じたままで構いません |

帯を使う場合の注意：

- cache-band はこのアプリの実行ファイルを自分で動かすので、画面を開いておく必要はありません。1回の実行は JSON を1行出して1秒かからずに終わります。ウィンドウは開かず、動いているアプリにも触りません
- 帯の「セッション」と「全体60分」は、Claude表示の直近1時間の数字と同じコードで計算しています。帯と画面の数字は一致します
- cache-band は `/Applications/Mini System Monitor.app/Contents/MacOS/mini-system-monitor-rs` を探します。アプリを別の場所に入れたときは、cache-band の `monitorPath` 設定にアプリの中の実行ファイルを指定してください
- この機能はコミット `30cde93`（2026-10-17）からです。それより古い版だと帯に「Mini System Monitor が古い」と出るので、`Scripts/install-app.sh … --replace` で更新してください。古い版は引数を無視して画面を開いてしまうため、mod は古い版を実行しません
- JSON の形は[他のツールから数字を読む](#他のツールから数字を読む)にあります

## UIプレビュー

利用枠、RESET、トークンの値はサインイン中のアカウントと手元の使用状況によって異なります。次の画像は表示例です。

### Codex表示

<p>
  <img src="docs/images/system-monitor-dark-ja.png" alt="自動検知でCodexを表示中、ダークテーマ・日本語表示" width="360">
  <img src="docs/images/system-monitor-light-en.png" alt="自動検知でCodexを表示中、ライトテーマ・英語表示" width="360">
</p>

### Claude表示

<p>
  <img src="docs/images/claude-usage-dark-ja.png" alt="自動検知でClaudeを表示中、ダークテーマ・日本語表示" width="360">
  <img src="docs/images/claude-usage-light-en.png" alt="自動検知でClaudeを表示中、ライトテーマ・英語表示" width="360">
</p>

### Codex管理

<img src="docs/images/codex-controls-dark-en.png" alt="ダークテーマ・英語表示のCodex管理ウィンドウ" width="520">

### Antigravity表示・Antigravity詳細

<p>
  <img src="docs/images/antigravity-usage-dark-ja.png" alt="Antigravityを表示中、ダークテーマ・日本語表示" width="360">
  <img src="docs/images/antigravity-details-dark-ja.png" alt="ダークテーマ・日本語表示のAntigravity詳細ウィンドウ" width="340">
</p>

## Codex接続

アプリはローカルの `codex app-server` をstdio経由で起動し、JSON-RPC接続を初期化します。ローカル環境と対応するCodex/ChatGPTアプリの配置から、利用可能なCodex実行ファイルを探します。

通常の更新では次を読み取ります。

- `account/rateLimits/read`
- `config/read`

Codexのポーリングはシステム情報のサンプリングとは別に動作し、通常は60秒ごとに更新します。失敗時は直近の正常値を保持したまま更新間隔を延ばします。

OpenAI APIキーは不要で、Webページのスクレイピングも行いません。ただし、上記メソッドに対応するローカルCodexが正常に動作し、サインイン済みである必要があります。

### 直近1時間のトークン

トークン欄は、`CODEX_HOME`（未指定時は `~/.codex`）内のローカルセッション記録を読み取り、記録時刻が直近60分に入る使用量を5秒ごとに集計します。アカウント利用枠の取得とは独立して動作し、起動前の記録やアーカイブ済みタスクも対象です。

- 合計は入力＋出力です。キャッシュ入力は入力の内訳で、推論トークンは出力に含まれ、追加で加算しません。
- キャッシュの割合は「キャッシュ入力トークン数 ÷ 入力トークン数」です。リクエスト単位のキャッシュヒット率ではありません。入力が0のときは `--` と表示します。
- 重複通知と、会話の分岐でコピーされた過去の使用量は二重計上しません。
- 別端末・クラウドの使用量や、まだ記録されていない処理途中の使用量は含まれない場合があります。利用枠の消費率や請求額とは異なります。
- 読めない記録や集計できない部分がある場合は「一部集計」、記録を取得できない場合は未取得として表示します。正常に読めて使用がなかった場合の0とは区別します。

ローカル記録の形式はCodex側の変更で変わる可能性があります。モニターは記録を変更せず、会話本文を保存・送信しません。

### Codexの状態を変更する操作

StandardまたはFastを選択すると、`config/batchWrite` を通じてCodexのユーザー設定を書き込み、再読み込み後の実効値を確認します。

RESETの自動使用は既定で**オフ**です。有効にした場合でも、次の条件をすべて満たすときだけクレジットを使用します。

- Codexの週間枠が想定する10,080分の枠である
- 週間残量が正確に0%である
- RESETクレジットの完全な一覧を取得できている
- 同じ週間リセット境界をまだ処理していない

条件を満たすクレジットのうち、有効期限が最も近いものを選択します。`~/Library/Application Support/mini-system-monitor-rs/codex-auto-reset.json` の冪等性ジャーナルにより、再試行や再起動による重複使用を防ぎます。

## Claudeの残量

残量は、ほかのオープンソースのClaude利用状況モニターと同じ `https://api.anthropic.com/api/oauth/usage` から取得します。これはAnthropicの公開APIに含まれない非公開のエンドポイントで、いつ変わったり使えなくなったりしてもおかしくありません。第三者のツールから呼ぶことが利用規約で認められているかも確認できていません。自己責任で使ってください。

- アクセストークンは、Claude Codeがログインキーチェーンに保存しているもの（`Claude Code-credentials`）を、取得の直前に `/usr/bin/security` で読みます。
- トークンは標準入力で `/usr/bin/curl` に渡すため、プロセスの引数には現れません。メモリ上にだけ置き、ログやファイルへは書き出しません。リフレッシュトークンをこのアプリが使うこともありません。
- 期限まで1分を切ったトークンは使いません。デスクトップアプリ内のClaude Codeはこのキーチェーンのトークンを更新しないため、CodexBarと同じくClaude Codeに更新を任せます。専用フォルダ（`~/Library/Application Support/mini-system-monitor-rs/claude-probe`）で `~/.local/bin/claude` を仮想ターミナルの中で起動して `/status` を開き、Claude Codeにトークンを更新・保存させます。キーチェーンが実際に書き換わったときだけ成功とみなし、書き換わらなければ20秒後から最大5分まで間隔を倍にして再試行します。
- この `claude` はツール、MCPサーバー、フック、Remote Control、自動アップデートを使わずに起動し、会話記録は削除します。初回はそのフォルダに限って、Claude Codeのフォルダ信頼の確認に「はい」と答えます。
- 3分ごとに取得し、サーバー側で失敗したときは最大15分まで間隔を延ばします。トークンがない・期限切れの間は30秒ごとにキーチェーンを確認します。前回取得した値は薄く表示します。リセットまでの残り時間は手元で更新します。
- 表示するのは5時間枠（`five_hour`）と週間枠（`seven_day`）だけです。

## Claude Codeの利用記録

Claude表示は、`CLAUDE_CONFIG_DIR`（未指定時は `~/.claude`）の `projects/**/*.jsonl` にあるClaude Codeの会話記録（サブエージェントの記録を含む）を読み取り、5秒ごとに集計します。2回目以降は追記された行だけを読みます。

- APIの応答ごとに `usage` が記録されます。ストリーミングの応答は同じメッセージIDで複数行に書かれるため、メッセージIDごとに1回だけ数えます。
- Claudeはキャッシュなしの入力、キャッシュ読込、キャッシュ書込を別々に記録します。表示する入力はこの3つの合計で、合計は入力＋出力です。
- キャッシュの割合は「キャッシュ読込トークン数 ÷ 入力トークン数」です。「書込」はキャッシュ作成分の入力です。
- 集計範囲は記録時刻による直近60分です。Claudeの利用枠の区切りとは異なります。残量は上記のエンドポイントから取得します。
- claude.ai、Claudeアプリの通常チャット、別端末の使用はローカルにClaude Codeの記録が残らないため含まれません。
- 読めない記録や壊れた行がある場合は「一部集計」、記録フォルダがない場合は未取得として表示します。

モニターは会話記録を変更せず、会話本文を保存・送信しません。

### 他のツールから数字を読む

同じ集計を、画面を開かずにJSONで1行出せます。Claude Codeの入力欄の上にキャッシュ率を出すmod [cache-band](https://github.com/mlabo-org/cache-band) など、ローカルの他のツールが使う入口です（[単体で使う・cache-band と併用する](#単体で使うcache-band-と併用する)）。

```bash
"/Applications/Mini System Monitor.app/Contents/MacOS/mini-system-monitor-rs" --claude-cache-json --session <セッションID>
```

- `window` は上のClaude表示と同じ直近60分の集計です（`input` はキャッシュ読込・書込を含む入力の合計、`cache_read` と `cache_write` はその内訳）。
- `--session` を付けると、そのセッションの記録とその下のサブエージェントの記録を時間の区切りなしで合計した `session` も出します。該当する記録がなければ `found` が `false` です。
- 引数が正しくない場合は使い方を標準エラーに出し、終了コード2で終わります。

## Antigravityの残量と利用記録

### 残量（Gemini枠・AGY内 3P枠）

残量は改変なしの公式 `agy` CLI（`agy usage --json`）だけを使って取得します。OAuthトークンの抽出や非公開APIへの直接アクセスは行いません。`Gemini Models` と `Claude and GPT models`（AGY内3P枠）の両方の5時間枠・週間枠を取得し、メインカードにはGemini枠を、詳細ウィンドウには両方を表示します。

- 取得値は `~/Library/Application Support/mini-system-monitor-rs/antigravity-quota-cache.json` に保存し、起動直後から前回値を表示します。
- 放置中の定期ポーリングは行いません。初回キャッシュ未取得・失効時、ローカルログで会話の進捗を検知したとき（最短2分間隔）、リセット時刻＋15秒を通過したとき（最短30秒間隔）、または手動「更新」／「クォータ更新」を押したとき（10秒クールダウン）のみ `agy usage --json` を実行します。
- 自動取得が失敗したときは `60秒 → 120秒 → 300秒 → 600秒` でバックオフし、直近の正常値を保持します。

### ローカル利用記録

`~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl` および `~/.gemini/antigravity-cli/brain/*/.system_generated/logs/transcript.jsonl` を通信なしで10秒ごとに集計します。

- `PLANNER_RESPONSE` 行から直近60分と最新セッションのトークン合計・キャッシュ率（読込 ÷ 全入力）・モデル別上位4件・最新ターンのコンテキスト使用量（`1M` 基準）を算出します。
- 最新セッションに作業ディレクトリ（`cwd`）が記録されている場合は、`git status --porcelain=v1 --branch` でブランチと変更状態を表示します。
- モニターは会話記録を変更せず、会話本文を保存・送信しません。

## 温度取得

macOSでは、最初にprivate IOHIDセンサー経路を試し、次に `sysinfo` のコンポーネント、最後に利用可能な `osx-cpu-temp`、`istats`、`powermetrics` を時間制限付きで試します。これはApple SiliconのSoC/PMU系温度をベストエフォートで取得するもので、個別CPUコアの厳密な温度ではありません。有効な値を取得できない場合は `温度 --` / `Temp --` と表示します。

## 必要環境

- アプリバンドルはmacOS 14以降
- `rust-toolchain.toml` で固定されたRustツールチェーン
- ネイティブリンク、バンドル検証、署名に必要なXcode Command Line Tools
- Codex機能を使う場合はCodex CLI、Codexアプリ、またはChatGPTアプリ
- アカウント情報を取得する場合は認証済みCodexセッション
- Claude機能を使う場合はClaude Code（ターミナル、またはClaudeデスクトップアプリのCodeタブ）。残量の表示にはClaudeのサブスクリプションでのログインが必要
- Antigravity機能を使う場合はGoogle Antigravity（AppまたはCLI）と、サインイン済みの公式 `agy` CLI

Codex・Claude・Antigravityのデータを取得できない場合でも、システムモニター部分は動作します。

clone直後に、固定済みRust依存関係を一度取得します。

```bash
cargo fetch --locked
```

## ネイティブアプリをビルドして実行

```bash
Scripts/materialize-app.sh
Scripts/run-app.sh
```

materializerはロック済み依存関係を使ったオフラインrelease build、アドホック署名、bundle検証を行い、安定したローカルruntimeである `dist/Mini System Monitor.app` をatomicに更新します。launcherはbundle executableの存在と実行権限を確認してからnative appを直接開き、Cargoや `target/` 内のbinaryを経由しません。

bundle、または `dist/Mini System Monitor.app/Contents/MacOS/mini-system-monitor-rs` が存在しない、もしくは実行可能でない場合、`Scripts/run-app.sh` は正確なmaterialization手順を表示して停止します。`Scripts/materialize-app.sh` を再実行し、runtime fallbackとして `cargo run` や `target/` 内のbinaryを使わないでください。

materializationはオフラインでbuildするため、fresh cloneでは先に `cargo fetch --locked` を一度実行してください。

## 開発専用のソース実行

Rust sourceを明示的に開発するときだけ、次のコマンドを使用できます。

```bash
cargo run --locked
```

これは通常利用、インストール経路、または実行可能handoffの起動方法ではありません。

## 任意のpackaging先へmacOSアプリをビルド

```bash
Scripts/build-app.sh --output /path/to/package-output
```

ロック済み依存関係を使ったオフラインrelease buildを行い、ソース管理されたアイコンとbundle情報を使って、指定したpackaging directory配下にアドホック署名・検証済みの `Mini System Monitor.app` を生成します。出力先に同名アプリが存在していてはいけません。このコマンドはconstruction primitiveです。安定したローカルruntimeには `Scripts/materialize-app.sh` を使用してください。

インストールする場合は、実行中の旧バージョンを終了してから、後述のsource-owned installerを使用します。

アドホック署名はローカル利用向けです。他のユーザーへダウンロード可能なアプリとして配布する場合は、Apple Developer IDによる署名とnotarizationが必要です。

## Codexまたはターミナルからインストール

このリポジトリには `AGENTS.md` が含まれているため、Codexは固定済みのセットアップ、ビルド、検証、インストールコマンドをリポジトリから直接読み取れます。依存関係を取得した後、システムのアプリケーションフォルダへ次のコマンドでインストールします。

```bash
Scripts/install-app.sh --destination "/Applications/Mini System Monitor.app"
```

インストーラーは既存アプリを上書きしません。実行中のアプリを終了し、既存アプリの置換が明示的に承認されている場合は次を使います。

```bash
Scripts/install-app.sh \
  --destination "/Applications/Mini System Monitor.app" \
  --replace
```

置換時は、旧アプリを宛先と同じディレクトリの時刻付き `Mini System Monitor.previous-*.app` として保存し、その正確なパスを表示します。cloneしたリポジトリをCodexで開き、同じインストール指示を渡すこともできます。インストールは指定したアプリケーションフォルダを変更するため、macOSの権限確認が必要になる場合があります。

## 検証

```bash
Scripts/check.sh
```

検証スクリプトはformat、test、Clippy、development buildを専用の一時Cargo targetで実行します。成功、失敗、中断のいずれでも終了時に一時領域を削除するため、検証後にrepo直下の `target/` は残りません。

通常のpackaged runtimeを検証するときはmaterialize後の `dist/Mini System Monitor.app` にあるappまたはbundle executableを直接実行し、Cargoをruntime wrapperとして使いません。

## 謝辞

Claudeの残量表示は、次のオープンソースプロジェクトが見つけて公開してくれた方法にならっています。その知見を惜しみなく共有してくださった作者の方々に、敬意とともに深く感謝します。

- [@hamin-apple](https://github.com/hamin-apple) さんの [claude-usage-bar](https://github.com/hamin-apple/claude-usage-bar)：Claude Codeがキーチェーンに保存したトークンで利用状況APIを呼ぶ方法と、トークンをメモリにだけ置いて更新しないという慎重な扱い方
- [@cmenesese](https://github.com/cmenesese) さんの [claudecodeusage](https://github.com/cmenesese/claudecodeusage)：キーチェーンと利用状況APIを使う経路と、APIに負担をかけない取得間隔

- [@steipete](https://github.com/steipete) さんの [CodexBar](https://github.com/steipete/CodexBar)：期限切れになったClaude Codeのログインを、仮想ターミナル内の `claude` の `/status` を通してClaude Code自身に更新させる方法と、キーチェーンの書き換わりで成功を確かめるやり方、起動オプションと再試行の間隔

claude-usage-barとclaudecodeusageからコードはコピーしていません。このrepoでは同じ方法をRustで実装し直しています。`src/claude_renew.rs` のログイン更新は、CodexBarの委任リフレッシュをRustに移植したものです（Copyright (c) 2026 Peter Steinberger、MIT License）。ライセンス文は [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。皆さんの公開があったからこそ、この機能を作れました。

## ライセンス

[MIT License](LICENSE) で公開します。
