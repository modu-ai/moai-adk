---
title: インストール
description: "`moai` バイナリを手に入れます — 今日はソースからのビルド、最初の v4 リリースの後はインストーラースクリプト — 続いて、インストールの確認と状態の置き場所。"
sidebar:
  order: 1
source_blob: "1920713609b65cfcf4349effd6ad446bc3d3c569"
---

MoAI がインストールするコマンドはひとつ、名前は `moai` です。Claude Code のインストールも必要です。MoAI はセッションを Claude Code の中で始めます。Claude Code は自分でインストールし、サインインします。z.ai GLM は同じランチャー(`moai glm`)で動きます。

## 今日のインストール:ソースからビルド

公開された v4 リリースはまだありません。公開済みの最新リリースは依然として Go 版の `v3.1.2` です(`gh release list` で 2026-12-09 に読み取り。`v3.1.3` は Draft リリースとしてだけ存在します)。最初の v4 リリースまでの間は、Git と [rustup](https://rustup.rs/) でソースからビルドします。手順は、v4 ブランチの `CONTRIBUTING.md` の "Build and install the binary from source" の節にあります — リポジトリ([github.com/modu-ai/moai-adk](https://github.com/modu-ai/moai-adk))をクローンし、`v4` をチェックアウトし、`cargo build --release --locked` を実行します。

ビルドが生み出すのは `moai` という名前のバイナリひとつです。PATH に置くか、パスを指定して実行します。

ターゲット:Apple シリコンの macOS、Linux x86_64、Windows x86_64。Intel macOS と Linux arm64 は対応していません — インストーラースクリプトはこの 2 つのプラットフォームでは、何かをダウンロードしたり書き込んだりする前に "Unsupported platform" のメッセージで止まります。リリース上で Claude Code がスキルを読み込むエンドツーエンドのテストは、まだ一度も実行されていません(`not_run`)。ですからこの一覧は保証ではなく、ターゲットの一覧として読んでください。

## リリースからインストール(最初の v4 リリース以降)

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

Windows(PowerShell)では:

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

今日の時点で、この 2 つのアドレスは依然として Go 版のインストーラーを配信しています(最初のアドレスの背後のファイルは "MoAI-ADK Go Edition Installer" として開きます。2026-12-09 に読み取り)。ですから v4 を手に入れる目的でこれらを実行しないでください。アドレスの背後のファイルが差し替えられた後は、スクリプトは次のように動きます:

- リリースアーカイブとそのチェックサムをダウンロードし、ダイジェストを検査します。ダイジェストが無いか違っているときは、一時フォルダーの外に何かを書き込む前にインストールが止まります。
- バイナリを `~/.moai/versions/<version>/bin/moai` に置き、`moai` コマンドを `~/.moai/path` からリンクします。バージョンは並んで置かれ、アップグレードが差し替えるのはリンクひとつだけです。
- PATH やシェルのプロファイルは決して編集しません:その後 `moai` が PATH 上に無いときは、追加すべき行を出力するので、追加は自分で行います。
- 見つけた Claude Code に `moai` スキルとベースエージェントをインストールするか提案します。何を書き込むかを見せて、先に尋ねます。

オプション:`--version <V>` はバージョンを固定し、`--install-dir <D>` はリンクのフォルダーを設定し、`--language <code>` は会話の言語を設定し、`--yes` は質問に答えます。全一覧は `install/README.md` にあります。

## インストールを確認する

```sh
moai --version
```

最初の行は `moai <version> (rust)` の形です — 例:`moai 4.2650.0-dev+110 (rust)`。バージョンは HeadVer に従います。`4` が世代、`{yearweek}` はビルドの UTC 日付の ISO 週を 4 桁で表したものです。開発ビルドは `4.<yearweek>.<serial>-dev+<build>`（`<serial>` はその週の次のリリース番号で、まだなければ 0）、リリースは `4.<yearweek>.<n>` で、`n` はヘッドと週ごとに `.0` から始まります。末尾の `(rust)` が、この世代を Go 版と区別します。Go 版は同じ名前のコマンドをインストールします。

`moai install-inspect` はインストール済みの MoAI バイナリを一覧表示します。このマシンのどこにどのバージョンがあるかを。

## `moai update`

`moai update` は、見つけた Claude Code に `moai` スキルとベースエージェントをインストールします。書き込もうとしているものを見せてから尋ねます。はいと答えたときだけ書き込みます。ターミナルでは、MoAI の改善に参加するかも一度尋ねます。完了したインストールや更新は、ドキュメントのアドレス(https://adk.mo.ai.kr)と GitHub star のお願いで閉じます。詳細と復元コマンド:[アップデート](/ja/setup/update/)。

## 状態が置かれる場所

プロジェクトの状態はプロジェクトの `.moai/` フォルダーに、ユーザーの状態は `~/.moai/` に置かれます。管理対象のファイル(ホスト設定、フック、スキルのコピー)を書き込むコマンドは、まず書き込みの計画を見せます。素の v4 コマンドは、Go 世代のマーカーファイルが入った `.moai/` フォルダーへの書き込みを拒否します。そういうフォルダーを移す方法は [v3.x から v4.x へのマイグレーション](/ja/start/migrate-from-go/) が扱います。

## セッションを始める

`moai cc` は Claude Code のセッションを始め、`moai glm` は z.ai GLM 上のセッションを始めます。起動オプションは [セッション](/ja/setup/sessions/) に、最初のセッションの順番は [初回実行](/ja/start/first-run/) にあります。
