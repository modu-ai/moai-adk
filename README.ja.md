# MoAI ADK

[English](README.md) · [한국어](README.ko.md) · **日本語** · [中文](README.zh.md)

MoAI ADK はオープンソースの開発キットです。1 つの `moai` スキルを通じて、同じワークフロー（読む → 計画 → 実行 → 検証 → レビュー → 同期）を Claude Code の中で回し、ローカルカード（`moai card`）を作業台帳として使います。バージョン 4 は Rust で書き直した世代です。

> **ステータス: 開発中で、v4 のリリースはまだありません。** このリポジトリにあるのは Rust 世代（v4、コマンドは `moai`）です。バージョンの形式は `4.<yearweek>.<n>` で、この世代のリリースはまだ公開していません。現時点で公開されている最新リリースは、[`main`](https://github.com/modu-ai/moai-adk/tree/main) ブランチの Go 3.x 世代です（`v3.1.2`、[リリース一覧](https://github.com/modu-ai/moai-adk/releases)）。

## 対象ユーザー

Claude Code、または同じランチャーで使う z.ai GLM でソフトウェアを開発していて、どの変更もランディングする前に検証の記録と独立したレビューを残したい開発者とチーム向けです。

## 仕組み

```mermaid
flowchart TD
    I["SPEC とカード<br/>設計と範囲"] --> C["カードを取る"]
    C --> W["自分のワークツリー"]
    W --> R["実装"]
    R --> V["検証: チェックを実行し、<br/>終了コードを記録"]
    V --> A["別のセッションによる<br/>独立レビュー"]
    A --> L["ローカルの統合ブランチに<br/>一度だけランディング"]
    L --> P["リリースのときだけ: リリースブランチ 1 つ、<br/>v4 へのプルリクエスト 1 つ"]
```

- **1 カードにつき 1 セッション。** 設計は SPEC、状態はカードとそのノートが持ちます。
- **確認していないことは主張しない。** チェックが通ったと数えるのは、コマンドを実行して出力を読んだ場合だけです。実行していないチェックは `not_run` と報告し、通過扱いにはしません。
- **独立したレビュー。** 作成者ではないセッションが、対象の head コミットそのものをレビューして判定を記録します。変更は、チェック結果と合格の判定がそろったときだけローカルの統合ブランチにランディングされ、ランディングは一度だけです。
- **GitHub はリリースにだけ使います。** プルリクエストと CI があるのはリリースのときだけです。リリースブランチ `release/v{head}.{yearweek}.{n}` が 1 つ、Linux・macOS・Windows でテストとビルドを行う CI の実行が 1 回、そして `v4` へのリリースプルリクエストが 1 つです。

ホストが読み込むワークフローの本文は [skills/moai/](skills/moai/SKILL.md) にあります。

## ステータスと互換性

| 項目 | v4（Rust） | Go 3.x（`main` ブランチ） |
| --- | --- | --- |
| 言語 | Rust | Go |
| コマンド | `moai` | `moai` |
| バージョン | `4.<yearweek>.<n>`（リリースはまだなし） | 最新リリース `v3.1.2` |
| 状態フォルダー | `.moai/`（新規プロジェクト。以前のビルドで始めたプロジェクトは `.moai-cli/` のまま）、`~/.moai/`（ユーザー用。Go 世代のファイルがあるか、移動が途中で止まったか、使えない状態の場合は書き込みを拒否） | `.moai/`、`~/.moai/` |
| ホストからの呼び出し | Claude Code で `/moai <request>`。`moai glm` は同じセッションを z.ai GLM で開始 | Claude Code の `/moai` コマンド |

2 つの世代は互いを更新しません。どちらも `.moai` という名前のフォルダーを使うことがあるため、v4 はそこを変更する前に中のマーカーファイルを読んで、どちらのものかを判別します。コマンド名はどちらも `moai` で、`moai --version` で見分けます。v4 の 1 行目は `(rust)` で終わり、HeadVer のビルドバージョンが入ります。開発ビルドなら、たとえば `moai 4.2650.0-dev+105 (rust)` です。

バージョンは [HeadVer](https://github.com/line/headver) に従います。`4` は世代、`<yearweek>` はビルド日の ISO 週です（`2650` は 2026 年の第 50 週）。開発ビルドは `4.<yearweek>.0-dev+<ビルド番号>` です。同じ週のリリースは `.0` から番号を付け（`4.2650.0`、次は `4.2650.1`）、それぞれ `release/v4.<yearweek>.<n>` ブランチから作ります。Cargo パッケージのバージョンは `4.0.0` で、`moai --version` の 2 行目に表示されます。

**サポート対象プラットフォーム:** Apple silicon の macOS（`aarch64-apple-darwin`）、Linux x86_64（`x86_64-unknown-linux-gnu`）、Windows x86_64（`x86_64-pc-windows-msvc`）です。Intel macOS と Linux arm64 はサポートしておらず、インストールスクリプトは "Unsupported platform" のメッセージを出して停止します。CI が動くのはリリースのときだけで、そのときは 3 つすべてでテストとビルドを行います。

目標は、これらのプラットフォームで使う Claude Code です。これは目標であり、サポートの保証ではありません。ホストがスキルを読み込むエンドツーエンドテストは、まだ実行していません（`not_run`）。

このプロジェクトのドキュメントは、このリポジトリの `docs-site/` にある Astro サイトです。`npm --prefix docs-site run build` でビルドします。公式ドキュメントのアドレスは https://adk.mo.ai.kr です。最初の v4 リリースまでは Go 3.x のドキュメントが表示されます。

## インストール

### リリースから（v4 のリリースはまだありません）

リポジトリには `install/install.sh`（macOS と Linux）と `install/install.ps1`（Windows）の 2 つのインストールスクリプトがあります。アドレスは `https://adk.mo.ai.kr/install.sh` と `https://adk.mo.ai.kr/install.ps1` で、ワンライナーは次のとおりです。

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

v4 のリリースはまだないため（2026-12-07 時点の `gh release list` には Go 3.x のリリースしかありませんでした）、最初のリリースが公開されるまで、これらのアドレスは Go 版のスクリプトを配信します。スクリプトの動作とオプションは [install/README.md](install/README.md) にあります。

### このマシンにすでに v3 があるとき

PATH の最初の `moai` が v3 なら、インストーラーは質問を 2 回行い、どちらも「はい」でやることを見せます。最初の質問に「はい」と答えると、そのファイルから動いている v3 プロセスを終了します(SIGTERM のみで SIGKILL は使いません)。2 つ目の質問に「はい」と答えると、Go 世代の `~/.moai` をバックアップに移し、スキルとエージェントをインストールします。最後に、v3 のファイルをそのフォルダの中で `moai.v3-backup-<UTC>` に名前変更します。削除するものはなく、名前変更を元に戻す 1 行のコマンドを表示します。「いいえ」、ターミナルなし、書き込めないフォルダのときは、そのステップでは何も変えず正確なコマンドだけを表示します。Windows の `install.ps1` はプロセスを終了せず、ステップの順番も異なり、まだ Windows では実行していません。詳しくは下のページにあります。手順と、もう 1 つの道筋(v3 の `moai update`)は [v3.x から v4.x へのマイグレーション](https://adk.mo.ai.kr/ja/start/migrate-from-go/)にあります。

### ソースから

今 v4 を動かすには、ソースからビルドします。手順は [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source) にあります。

### z.ai GLM でコストを抑える

> 💡 **z.ai GLM がおすすめです**: [このリファラルリンク](https://z.ai/subscribe?ic=1NDV03BGWU)から z.ai に登録すると、ボーナストークンがもらえます。このリファラルリンクと、それで得られるリファラルクレジットは、moai-adk のオープンソース開発に使われます。無料のモデル（GLM-4.7-Flash、GLM-4.5-Flash）もあります。[z.ai の料金](https://docs.z.ai/guides/overview/pricing)を参照してください。

## 初回実行

インストーラーは最後に、次の手順をこの順番で表示します。

1. `moai update` で MoAI のスキルとエージェントをインストールします（何を書き込むかを表示してから確認します）。この手順は、スキルが未インストールの場合だけ表示されます。
2. プロジェクトフォルダーを作ってその中に入ります: `mkdir my-project && cd my-project`（Windows のスクリプトは `New-Item -ItemType Directory my-project; Set-Location my-project` を表示します）。
3. そのフォルダーで `moai cc`（または `moai glm`。`-l` はリーダー、`-a` はエージェントを起動します）を実行してセッションを開始し、セッション内で `/moai project` を実行してプロジェクトをセットアップします。

そのあとは、プロジェクトルートで開いた Claude Code のセッションに、最初のリクエストを自然言語で伝えられます: `/moai read this project and set it up`。

これらの初回手順とリクエストは、**まだエンドツーエンドでテストしていません**（`not_run`、テストできる v4 のリリースがまだありません）。

`moai --help` は直接使うコマンドを一覧表示します。スキルが呼び出す部品を含むすべてのコマンドを見るには、`help` コマンドに `--all` オプションを付けます。

ターミナルで、スキルとエージェントがそろった状態でインストールが終わるか、`moai update` が最新状態またはすべて適用で終わると、最後に公式ドキュメントのアドレス（https://adk.mo.ai.kr）と GitHub スターのお願いが表示されます。パイプ出力と `--json` 出力にはこの案内はありません。

## MoAI の改善への参加（任意）

ターミナルでは、インストーラーと `moai update` が参加するかどうかを一度だけたずねます（Enter は「はい」）。この時点では何も送信しません。参加したユーザーのターミナルで `moai` 自体が異常終了すると、伏せ字にした Issue の下書きを表示します。下書きに入るのは、バージョン、OS、コマンド名、ソース上の位置、そして値・パス・名前を伏せたエラー 1 行です。続いて送るかどうかをたずね、既定は「いいえ」です。「はい」と答えると、自分の `gh` アカウントで公開リポジトリ github.com/modu-ai/moai-adk に投稿します。ログイン済みの `gh` がなければ、下書きと新規 Issue のアドレスだけを表示します。同じエラーを二度たずねることはありません。CI、パイプ、Claude Code のセッションではたずねず、`--yes` を付けたインストールでもたずねません。

```sh
moai participation        # 現在の回答を表示
moai participation off    # 参加をやめる（`on` で再び参加）
```

## 基本情報

- 名称: MoAI ADK（Agentic Development Kit）
- リポジトリ: https://github.com/modu-ai/moai-adk
- ライセンス: Apache-2.0（[LICENSE](LICENSE)）
- 実装言語: Rust、バイナリ名は `moai`
- バージョンの形式: `4.<yearweek>.<n>`（HeadVer、v4 のリリースはまだなし）
- ホスト: Claude Code、および同じランチャーで使う z.ai GLM
- プラットフォーム: macOS arm64、Linux x86_64、Windows x86_64
- 作業台帳: ローカルカード（`moai card`）
- リリース: ブランチ `release/v{head}.{yearweek}.{n}` が 1 つと、`v4` へのプルリクエストが 1 つ。マージゲートは `moai/audit` コミットステータスで、`audit-gate` がプルリクエストの head への独立レビューを読んで投稿します
- 前の世代: `main` ブランチの Go 版 `moai` 3.x
- Web サイト: https://adk.mo.ai.kr （最初の v4 リリースまでは Go 3.x 世代のドキュメントです）

## よくある質問

**v4 は Go 3.x と何が違いますか？**
v4 は Rust で書き直した世代で、Claude Code 用の共通の `moai` スキルを 1 つ持ちます。作業台帳は GitHub Issues ではなくローカルカードで、GitHub はリリースにだけ使います。状態は `.moai/` と `~/.moai/` に置きます。`~/.moai/` に Go 3.x のファイルがあるか、移動が途中で止まったか、使えない状態の場合、そこに書き込もうとする通常の v4 コマンドは実行を拒否して何も書き込まないので、Go 3.x の環境には触れません。

**今すぐ使えますか？**
ソースからビルドして、コードとドキュメントを読むことはできます。ただし v4 のリリースはまだなく、ホストのエンドツーエンドテストも実行していません。日常的に使うなら、安定している選択肢は引き続き `main` の Go 3.x です。

**どのホストが必要ですか？**
自分でインストールする Claude Code が必要です。z.ai GLM は、同じランチャーで `moai glm` を使って動かします。

**ホームディレクトリのファイルは変更されますか？**
v4 はユーザー状態を `~/.moai/` に保持します。このフォルダーに Go 世代のファイルがあるか、移動が途中で止まったか、使えない状態の場合、そこに書き込もうとする通常の v4 コマンドは実行を拒否して何も書き込みません。管理ファイルを生成または適用するコマンド（プロジェクトのセットアップ、ホスト設定、フック、スキルのコピーなど）は plan → apply の 2 段階です。plan は何も書き込まず、apply は plan のダイジェストがないと実行を拒否します。ホストのスキルフォルダーへのスキルのインストールも、こうした明示的な apply 手順の 1 つです。参加の回答は `~/.moai/config/participation.yaml` に保存します。

**コントリビュートするには？**
[CONTRIBUTING.md](CONTRIBUTING.md) を読んでください。メンテナーの内部のカードとレビューの手順に従う必要はありません。外部からのプルリクエストについては、メンテナーが対応します。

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
- Claude アカウントの認証情報やセッショントークンを要求、保存、中継しません。サインインは Claude Code 側で行います。GLM キーのように、ユーザーが使うことを選んだプロバイダーのキーは、moai 独自のキー保管庫に保存します（`moai key-set glm`）。`key-use` はプロジェクトを名前付きのキーに結び付け、`key-which` は起動がどのキーを使うかを表示し、`key-list` は保存済みのキーと結び付いたプロジェクトを一覧表示します。

## ライセンス

Apache License 2.0 です。[LICENSE](LICENSE) を参照してください。
