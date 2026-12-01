# MoAI ADK

[English](README.md) · [한국어](README.ko.md) · **日本語** · [中文](README.zh.md)

MoAI ADK はオープンソースの開発キットです。1 つの `moai` スキルを通じて、同じワークフロー（読む → 計画 → 実行 → 検証 → 監査 → 同期）を Claude Code の中で回します。

> **ステータス: リリース候補で、まだリリースしていません。** このブランチ（`v2026.11.0`）にあるのは Rust 世代のバージョン `2026.11.0-rc.1`（コマンドは `moai`）です。リリースアセットはまだ公開していません。現時点の安定版は [`main`](https://github.com/modu-ai/moai-adk/tree/main) ブランチの Go 3.x 世代です（[リリース一覧](https://github.com/modu-ai/moai-adk/releases)）。

## 対象ユーザー

Claude Code でソフトウェアを開発していて、どの変更もマージ前に検証の記録と独立したレビューを残したい開発者とチーム向けです。

## 仕組み

```mermaid
flowchart LR
    I["SPEC and card<br/>design and scope"] --> C["Take the card"]
    C --> W["Isolated worktree"]
    W --> R["Implement"]
    R --> V["Verify: run the checks,<br/>record exit codes"]
    V --> P["Pull request<br/>Moai-Spec trailer"]
    P --> A["Independent audit<br/>by another session"]
    A --> S["moai/audit status<br/>on the exact head"]
    S --> M["Merge"]
```

- **1 カードにつき 1 セッション。** 設計は SPEC、状態はカードとそのノートが持ちます。
- **確認していないことは主張しない。** チェックが通ったと数えるのは、コマンドを実行して出力を読んだ場合だけです。実行していないチェックは `not_run` と報告し、通過扱いにはしません。
- **独立した監査。** 作成者ではないセッションが、対象の head コミットそのものをレビューします。ブランチの ruleset は、プルリクエストをマージする前に `moai/audit` コミットステータスを要求します。

ホストが読み込むワークフローの本文は [skills/moai/](skills/moai/SKILL.md) にあります。

## ステータスと互換性

| 項目 | RC1（`v2026.11.0` ブランチ） | Go 3.x（`main` ブランチ） |
| --- | --- | --- |
| 言語 | Rust | Go |
| コマンド | `moai` | `moai` |
| バージョン | `2026.11.0-rc.1`（プレリリース、未リリース） | 最新リリース `v3.1.2` |
| 状態フォルダー | `.moai/`（新規プロジェクト。以前の RC で始めたプロジェクトは `.moai-cli/` のまま）、`~/.moai/`（ユーザー用。HOME にこの世代のマーカーがあるか、状態ファイルがない場合。それ以外は以前の `~/.moai-cli/`） | `.moai/`、`~/.moai/` |
| ホストからの呼び出し | Claude Code で `/moai <request>` | Claude Code の `/moai` コマンド |

2 つの世代は互いを更新しません。どちらも `.moai` という名前のフォルダーを使うことがあるため、RC1 はそこを変更する前に中のマーカーファイルを読んで、どちらのものかを判別します。コマンド名はどちらも `moai` で、`moai --version` で見分けます（リリース候補は行末が `(rust)` です）。

**サポート対象プラットフォーム**は、Apple silicon の macOS（`aarch64-apple-darwin`）、Linux x86_64（`x86_64-unknown-linux-gnu`）、Windows x86_64（`x86_64-pc-windows-msvc`）です。Intel macOS と Linux arm64 はサポートしていません。CI では実行せず、インストールスクリプトは "Unsupported platform" のメッセージを出して停止します。CI は Linux x86_64 と macOS arm64 でテストし、Windows x86_64 はビルドします。リリースアーカイブの公開は、今も macOS arm64 向けだけです。

**RC1 の目標範囲**は、Apple silicon の macOS（`aarch64-apple-darwin`）と Claude Code の組み合わせです。これは目標であり、サポートの保証ではありません。ホストがスキルを読み込むエンドツーエンドテストは、まだ実行していません。組み合わせごとの実測状況は [docs/support-matrix.md](docs/support-matrix.md) と [docs/host-support-matrix.md](docs/host-support-matrix.md) にあります。

## インストール

リリースからのインストール（Rust 版のリリースはまだありません）と、ソースからのビルドに分けて説明します。

### リリースから（Rust 版のリリースはまだありません）

リポジトリには `install/install.sh`（macOS と Linux）と `install/install.ps1`（Windows）の 2 つのインストールスクリプトがあります。アドレスは `https://adk.mo.ai.kr/install.sh` と `https://adk.mo.ai.kr/install.ps1` で、ワンライナーは次のとおりです。

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

Rust 版のリリースはまだないため（2026-11-26 時点の `gh release list` には Go 3.x のリリースしかありませんでした）、リリースが作られるまで、これらのアドレスは Go 版のスクリプトを配信します。今 RC1 を動かすには、下の手順でソースからビルドしてください。スクリプトの動作とオプションは [install/README.md](install/README.md) にあります。リリースファイルは GitHub artifact attestations で検証できるようにする予定です（[docs/release-attestation.md](docs/release-attestation.md)）。

### ソースからビルド

必要なものは Git と [rustup](https://rustup.rs/) です。ツールチェーンは [`rust-toolchain.toml`](rust-toolchain.toml) で固定しています（Rust 1.94.1）。

```sh
git clone https://github.com/modu-ai/moai-adk.git
cd moai-adk
git checkout v2026.11.0
cargo build --release --locked
./target/release/moai --version
```

最後のコマンドは `moai 2026.11.0-rc.1 (rust)` と表示します。これらのコマンドは 2026-11-14 に macOS 27.0.1（arm64）で、空の Cargo home を使い、ブランチのコミット `0e9ad36fc4` で実行しました。ほかのプラットフォームでは、この手順そのままでは試していません。

## 初回実行

インストーラーは最後に、次の手順をこの順番で表示します。

1. `moai update` で MoAI のスキルとエージェントをインストールします（何を書き込むかを表示してから確認します）。この手順は、スキルが未インストールの場合だけ表示されます。
2. プロジェクトフォルダーで `moai cc`（または `moai glm`）を実行してセッションを開始します。
3. セッション内で `/moai project` を実行して、プロジェクトをセットアップします。

ユーザーフローの草案には、プロジェクトルートで開いたホストのセッションに、最初のリクエストを自然言語で伝える方法も書かれています。

- Claude Code: `/moai read this project and set it up`

プロジェクトへの `moai` スキルの追加と、これらの初回手順やリクエストは、**まだエンドツーエンドでテストしていません**（`not_run`、RC1 のリリース待ち）。草案は [docs/user-entry-draft.md](docs/user-entry-draft.md) にあります。

`moai --help` は、ワークフローが呼び出す内部コマンドを一覧表示します。これはスキルが使う部品で、日常的に直接操作するためのインターフェースではありません。

## 基本情報

- 名称: MoAI ADK（Agentic Development Kit）
- リポジトリ: https://github.com/modu-ai/moai-adk
- ライセンス: Apache-2.0（[LICENSE](LICENSE)）
- RC1 の実装言語: Rust、バイナリ名は `moai`
- RC1 のバージョン: `2026.11.0-rc.1`（プレリリース、未リリース）
- RC1 の対象ホスト: macOS arm64 の Claude Code（ホストのエンドツーエンドテストは `not_run`）
- 作業台帳: ローカルカード（`moai card`）、マージゲート: `moai/audit` コミットステータス
- 前の世代: `main` ブランチの Go 版 `moai` 3.x
- Web サイト: https://adk.mo.ai.kr （現在は Go 3.x 世代のドキュメントです）

## よくある質問

**RC1 は Go 3.x と何が違いますか？**
RC1 は Rust で書き直した版で、共通の `moai` スキルを 1 つ持ちます。新規プロジェクトは `.moai/` フォルダーで始まり、以前の RC で始めたプロジェクトは `.moai-cli/` フォルダーを使い続けます。ユーザー状態は、HOME の `.moai/` フォルダーにこの世代のマーカーがあるか状態ファイルがない場合はそのフォルダー、それ以外は以前の `~/.moai-cli/` フォルダーに置きます。通常の RC1 コマンドは Go 3.x の `~/.moai/` に書き込まないので、Go 3.x の環境には触れません。詳しくは [docs/rust-product-path.md](docs/rust-product-path.md) を参照してください。

**今すぐ使えますか？**
ソースからビルドして、コードとドキュメントを読むことはできます。ただし未リリースで、ホストのエンドツーエンドテストも実行していません。日常的に使うなら、安定している選択肢は引き続き `main` の Go 3.x です。

**ホームディレクトリのファイルは変更されますか？**
RC1 は、ホームの `.moai` フォルダーにこの世代のマーカーがあるか、ホームに状態ファイルがない場合はそのフォルダーに、それ以外は以前の `~/.moai-cli/` フォルダーにユーザー状態を保持します。通常の RC1 コマンドが Go 世代の `~/.moai/` に書き込むことはありません。管理ファイルを生成または適用するコマンド（プロジェクトのセットアップ、ホスト設定、フック、スキルのコピーなど）は plan → apply の 2 段階です。plan は何も書き込まず、apply は plan の digest がないと実行を拒否します。ホストのスキルフォルダーへのスキルのインストールも、こうした明示的な apply 手順の 1 つです。

**コントリビュートするには？**
[CONTRIBUTING.md](CONTRIBUTING.md) を読んでください。内部の claim と監査の手順に従う必要はありません。外部からのプルリクエストについては、メンテナーが対応します。

## コントリビュート、サポート、セキュリティ

- コントリビュート: [CONTRIBUTING.md](CONTRIBUTING.md)
- 質問とサポート: [SUPPORT.md](SUPPORT.md)
- 脆弱性の非公開報告: [SECURITY.md](SECURITY.md)
- 行動規範: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## Anthropic および Claude Code との関係

- MoAI ADK は Claude Code を実行します。Claude Code はユーザー自身がインストールし、自分の Claude アカウントか、GLM などの別のプロバイダーに接続します。
- MoAI ADK は Anthropic の製品ではありません。Anthropic が開発したものでも、推奨するものでも、提携しているものでもありません。
- Claude Code や Anthropic の名称やロゴを、MoAI ADK 自身の名称やロゴとして使いません。
- Claude Code の実行ファイルは改変せず、Anthropic が公開しているそのままの状態で起動します。
- Claude アカウントの認証情報やセッショントークンを要求、保存、中継しません。サインインは Claude Code 側で行います。GLM キーのように、ユーザーが使うことを選んだプロバイダーのキーは、moai 独自のキー保管庫に保存します（`moai key-set glm`）。

## ライセンス

Apache License 2.0 です。[LICENSE](LICENSE) を参照してください。
