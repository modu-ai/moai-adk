<p align="center"><img src="assets/images/moai-adk-og.jpg" alt="MoAI-ADK（Agentic Development Kit）: 夕暮れの海岸に立つモアイ像のピクセルアート" width="720" /></p>

# MoAI ADK

<div align="center">

[![GitHub stars](https://img.shields.io/github/stars/modu-ai/moai-adk?style=flat&label=%E2%98%85&color=08C)](https://github.com/modu-ai/moai-adk) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-08C?style=flat)](LICENSE) [![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](Cargo.toml) [![Host: Claude Code](https://img.shields.io/badge/Claude%20Code-D97757?style=flat)](https://claude.com/claude-code) [![Platforms: macOS arm64, Linux x86_64, Windows x86_64](https://img.shields.io/badge/macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Windows%20x86__64-4493F8?style=flat)](#ステータスと互換性) [![Documentation](https://img.shields.io/badge/docs-adk.mo.ai.kr-08C?style=flat)](https://adk.mo.ai.kr)

[English](README.md) · [한국어](README.ko.md) · **日本語** · [中文](README.zh.md)

[インストール](#インストール) · [初回実行](#初回実行) · [ドキュメント](https://adk.mo.ai.kr) · [リリース](https://github.com/modu-ai/moai-adk/releases)

</div>

> **ステータス:** このリポジトリは Rust 世代（v4、コマンドは `moai`）です。既定ブランチ [`main`](https://github.com/modu-ai/moai-adk/tree/main) が v4 を保持しており、初回の v4 リリースは `4.2650.0`、現在のリリースは [`4.2652.0`](https://github.com/modu-ai/moai-adk/releases/tag/moai-adk-v4.2652.0) です。Go 世代（3.x）は [`v3.*` リリースタグ](https://github.com/modu-ai/moai-adk/tags)で引き続き入手できます（最新リリース `v3.1.2`）。v4 のバージョン形式は `4.<yearweek>.<n>`（HeadVer）です。

> **v3 から移行しますか？** v3 の `moai update` では v4 になりません。[インストール](#インストール)の 1 行コマンド（`curl -fsSL https://adk.mo.ai.kr/install.sh | sh`、Windows は `irm https://adk.mo.ai.kr/install.ps1 | iex`）で v4 を新規にインストールして移行します。PATH で最初の `moai` が v3 のとき、インストーラーはそのファイルを表示し、実行中の v3 を SIGTERM で止めて `moai.v3-backup-<UTC>` に名前を変えてよいか先に確認します。Go 世代の `~/.moai` をバックアップへ移す前にも、もう一度確認します。何も削除せず、各手順を元に戻すコマンドを表示します。確認できる端末がなく `--yes` もないときは、何も移動しません。そのあと `moai update` が MoAI のスキルとエージェントをインストールします。インストーラーが代わりに実行するかも尋ねます。詳細: [v3.x から v4.x への移行](https://adk.mo.ai.kr/ja/start/migrate-from-go/)。

## これができること

MoAI は、計画 → 実装 → 本物の検証 → リスクの高い変更は別セッションによる独立レビュー → ランディングという一連の流れを、Claude Code の中で 1 つのワークフローとしてつなぎます。並行して動くセッション同士の作業は、安全に一度だけマージします。これが NeXT-Flow という流れです。並行に作業し、ランディングは一度。背後にあるのは、どの開発現場でも見かける 3 つの問題です。検証が本当に検証になっていない、変更の書き手が自分のレビューをしてしまう、そして並行で動くセッションが互いを壊すこと。

1 つの変更がたどる道は次のとおりです。あなたのセッションがカードを 1 枚取り、書き込みのたびに範囲を確認される自分のワークツリーの中で実装します。続いて `moai check affected` を実行します。これは、その変更が壊しうるチェックを集めて実行するコマンドです。削除・権限・ゲート・HOME に触れるリスクの高い変更は、実装とは別のセッションが対象の head そのものに PASS を記録して初めてランディングされ、リスクの低い変更はカードチェックが通ればランディングされます。どちらも統合ブランチへの反映は一度だけです([レビューの仕組み](https://adk.mo.ai.kr/ja/workflow/review-and-merge/))。

## インストール

### リリースからインストール

インストーラーは `install/install.sh`（macOS と Linux）と `install/install.ps1`（Windows）で、次のアドレスから取得できます。

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

インストーラーは最新のリリース（`--version` で指定したリリース）を探し、プラットフォーム用のアーカイブ（`moai-<target>.tar.xz`、Windows は `.zip`）とその `.sha256` を取得します。チェックサムがない、または一致しないときは、何かを書き込む前に停止します。PATH やシェルのプロファイルを勝手に書き換えることはなく、追加すべき 1 行を表示して終わります。スクリプトの動作と受け付けるオプションの詳細は、[install/README.md](install/README.md) にあります。

サイトが配布しているのは Rust 版のインストーラーなので、この 1 行で v4 がインストールされます。バイナリをソースから自分でビルドする場合は [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source) を参照してください。

### このマシンにすでに v3 がある場合

PATH で最初に見つかる `moai` が v3 のとき、インストーラーは質問を 2 回行います。どの質問も、「はい」のときに何が起きるかを見せてからたずねます。1 つ目は、動いている v3 のプロセスを SIGTERM で止めること（SIGKILL は使いません）、そして v3 のファイルを `moai.v3-backup-<UTC>` に名前変更することです。2 つ目は、Go 世代の `~/.moai` をバックアップへ移すことです。インストーラーは何も削除せず、各ステップを元に戻すコマンドを表示します。詳細と、v3 の `moai update` は v4 を取得せず v4 は新規インストールからだけ入るという説明は、[v3.x から v4.x へのマイグレーション](docs-site/src/content/docs/ja/start/migrate-from-go.md)にあります。

### z.ai GLM でコストを下げる

> 💡 **z.ai GLM がおすすめです**: [このリファラルリンク](https://z.ai/subscribe?ic=1NDV03BGWU)から z.ai に登録すると、ボーナストークンがもらえます。このリファラルリンクと、それで得られるリファラルクレジットは、moai-adk のオープンソース開発に使われます。無料のモデル（GLM-4.7-Flash、GLM-4.5-Flash）もあります。[z.ai の料金](https://docs.z.ai/guides/overview/pricing)を参照してください。

MoAI ADK はユーザー自身がインストールした Claude Code を実行し、Claude Code は自分の Claude アカウントか、GLM などの別のプロバイダーに接続します。サインインは Claude Code 側で行います。GLM キーのように、ユーザーが使うことを選んだプロバイダーのキーは、moai 独自のキー保管庫に保存します（`moai key-set glm`）。`key-use` はプロジェクトを 1 つのキーまたはローテーションに結び付け（`moai key-use glm a,b` — 新しい起動のたびにリストの次の名前を選びます）、`moai glm --key <name>` は 1 回の起動をちょうどそのキーで実行し、`key-which` は起動がどのキーを使うかを表示し、`key-list` は保存済みのキーと結び付いたプロジェクトを一覧表示します。GLM が 429 で応答するときは、内部コードが対処を選びます。`[1302]` は同時実行の上限なので、少し待ってから再起動し、並行して走るセッションをキーに分散させます。`[1308]` はそのキーの 5 時間の使用量上限なので、セッションを別のキーで再開するか、リセットを待ちます（z.ai のピーク時間帯は UTC+8 基準です。[ドキュメント](https://adk.mo.ai.kr/ja/setup/keys-and-models/)を参照してください）。

## クイックスタート

バイナリをインストールしたら、最初の変更がランディングされるまで 3 ステップです。

1. プロジェクトのフォルダーでセッションを開始します：`moai cc`（z.ai GLM セッションなら `moai glm`）。
2. セッションの中でプロジェクトをセットアップします：`/moai project`。
3. ひとつの変更をカードで一周させます：`moai card add --title "Add a greeting module"`、`moai card ready C-1`、`moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change`。

これらのステップは、カードのフロー NeXT-Flow で進みます。`moai card submit` はプロファイルの `work_flow` が別のフローを指しているとカードの引き渡しを拒否するため、`/moai project` が git ワークフローを尋ねたら NeXT-Flow を選びます（設定済みのプロファイルは `.moai/project.yaml` の `work_flow.flow` を `next-flow` に変更します）。

ランチャーのオプション、カード一周の全手順、どのアップデートコマンドが何に触れるかは、ドキュメントサイトの[クイックスタート](https://adk.mo.ai.kr/start/quickstart/)にあります。

## 初回実行

インストーラーは最後に、次の手順をこの順番で表示します。

1. `moai update` が MoAI のスキルとエージェントをインストールします（書き込む内容を表示してから、確認を求めます）。
2. プロジェクトのフォルダーで `moai cc`（または `moai glm`）を実行し、セッションを開始します。
3. セッションの中で `/moai project` を実行し、プロジェクトをセットアップします。

そのあとは、プロジェクトルートで開いた Claude Code のセッションに、最初のリクエストを自然言語で伝えます。たとえば `/moai read this project and set it up` のようになります。

Claude Opus 5.6 と Sonnet 5.6 もモデルとして選べます(Claude Code 2.1.354 以降)。既定のモデルは変わりません。

`moai --help` で、直接使うコマンドの一覧を表示できます。スキルが呼び出す部品を含むすべてのコマンドを見るには、`help` コマンドに `--all` オプションを付けます。

インストーラーは、一時的なホームフォルダーとローカルのテスト用リリースを相手にテストされています（`tests/install_script_cli.rs`、`tests/install_archive_cli.rs`）。ホストがスキルを読み込むところまでのエンドツーエンドの実行は、まだ一度も記録されていません（`not_run`）。使ってみて気づいたことがあれば、ぜひ報告してください。

## 仕組み

- **1 カードにつき 1 セッション。** 設計は SPEC が持ち、状態はカードとそのノートが持ちます。
- **確認していないことは主張しない。** チェックを「通過」と数えるのは、そのコマンドを実行し、出力を読んだときだけです。
- **独立したレビュー。** リスクの高い変更は、書き手ではないセッションが対象の head コミットに PASS を出して初めてランディングされます。リスクの低い変更はカードチェックが通ればランディングされます([詳しく](https://adk.mo.ai.kr/ja/workflow/review-and-merge/))。
- **NeXT-Flow 自体では、GitHub はチェックとリリースに使います。** プルリクエストを開くのはリリースのときだけです。リリースブランチ `release/v{head}.{yearweek}.{n}` が 1 つ、Linux・macOS・Windows でテストとビルドを行うリリース実行、そして `main` へのリリースプルリクエストが 1 つです。このほか、プロジェクトにランディングゲートのワークフローがあればランディングのチェックを GitHub で実行でき、有効にすればカードチェックもそこで実行できます。

ホストが読み込むワークフローの本文は [skills/moai/](skills/moai/SKILL.md) にあります。

## ひとりのときとチームのとき

NeXT-Flow は開発者ひとりのためのフローです。それぞれ分離されたエージェントセッションが並行して作業し、ローカルの統合ブランチにランディングします。チームはその上で GitHub Flow、またはチームの git-flow を使います。

| 層 | 作業 | 共有するもの |
| --- | --- | --- |
| 個人: NeXT-Flow | カード、ワークツリー、ローカル統合ブランチへのランディング | カード台帳は共有しない |
| チーム: GitHub Flow または git-flow | そのブランチから `main` へのプルリクエスト、人によるレビュー、マージ | SPEC、コード、プルリクエストのレビュー |

カード台帳は個人のローカルツールなので共有しません。チームで共有するのは SPEC（`.moai/specs`）、コード、プルリクエストのレビューです。git-flow を使うチームは、`main` ではなくチームの統合ブランチに向けてプルリクエストを開きます。プルリクエストを開くにはブランチがリモートにある必要があるため、既定でオフの `remote_copy` 設定をオンにします。

## MoAI ADK を選ぶ理由

以下はどれも、`moai` コマンドとスキルが今実際に行っていることです。一覧は `moai --help` で見られます。

- **スキル 1 つ、ワークフロー 1 つ。** 1 つの `moai` スキルが、Claude Code の中での読み取り、計画、実行、検証、監査、同期を担います。ホストはリクエストに必要な部分だけを読み込みます。`moai index-build` は、スキルがコードを探すのに使うコードマップのインデックスを作ります。
- **確かめられる検証。** `moai check affected` は、変更が壊しうるテスト、スキャン、フォーマット、lint を選び、1 つのリソース枠の中で実行します。カードには各コマンドとその終了コードが記録されます。実行しなかったチェックは通過扱いにせず、`not_run` として報告します。
- **別のセッションによるレビュー。** 変更を書いたセッションは、その変更をレビューしません。リスクの高い変更は別のセッションの PASS があって初めて、リスクの低い変更はカードチェックが通れば、ローカルの統合ブランチに一度だけランディングします。
- **ローカル優先。** カード、ノート、判定はローカルの台帳（`moai card`）に置かれるため、作業がサーバーを待つことはありません。GitHub から応答がないときは、チェックは手元のマシンで実行されます。`moai card-import-plan` はリポジトリの未解決の Issue をカードとして取り込む前に、その内容を確認できます。
- **先に確認し、適用し、戻す道がある。** ファイルを書くコマンドは 2 つで 1 組です。`-plan` コマンドは何も書かずにダイジェストを表示し、`-apply` コマンドはそれがないと実行を拒否します。フックのセット、状態フォルダーの移動、指示ファイルの置き換え、更新には、それぞれ `-revert` か復旧のコマンドが用意されています。
- **衝突しない並行作業。** 1 つのカードは 1 つのセッションが自分のワークツリーで持ち、書き込み範囲は書き込みのたびに確認されます。
- **自分の言語で。** 会話の言語は English、한국어、日本語、中文 から選べます。インストール時（メニューか `--language`）に選び、プロジェクトのプロファイルを設定するときにもう一度たずねられます。コマンドが表示する文字はすべて英語のままです。

## ステータスと互換性

| 項目 | v4（Rust、`main` ブランチ） | Go 3.x（`v3.*` リリースタグ） |
| --- | --- | --- |
| 言語 | Rust | Go |
| コマンド | `moai` | `moai` |
| バージョン | `4.<yearweek>.<n>` | 最新リリース `v3.1.2` |
| 状態フォルダー | `.moai/`（新規プロジェクト。以前のビルドで始めたプロジェクトは `.moai-cli/` のまま）、`~/.moai/`（ユーザー用。Go 世代のファイルがあるか、移動が途中で止まったか、使えない状態のときは書き込みを拒否します） | `.moai/`、`~/.moai/` |
| ホストからの呼び出し | Claude Code で `/moai <request>`。`moai glm` は同じセッションを z.ai GLM で開始します | Claude Code の `/moai` コマンド |

2 つの世代は互いを更新しません。どちらも `.moai` という名前のフォルダーを使うことがあるため、v4 はそこを変更する前に中のマーカーファイルを読み、どちらのものかを判別します。コマンド名はどちらも `moai` で、`moai --version` で見分けられます。v4 の 1 行目は `(rust)` で終わり、HeadVer のビルド番号が入ります。開発ビルドなら、たとえば `moai 4.2650.0-dev+110 (rust)` のようになります。

バージョンは [HeadVer](https://github.com/line/headver) に従います。`4` は世代、`<yearweek>` はビルド日の ISO 週です（`2650` は 2026 年の第 50 週）。開発ビルドは `4.<yearweek>.<serial>-dev+<build>` で、`<serial>` はその週の次のリリース番号（まだなければ 0）です。同じ週のリリースは `.0` から番号を付け、それぞれ `release/v4.<yearweek>.<n>` ブランチから作られます。Cargo パッケージのバージョンは `4.0.0` で、`moai --version` の 2 行目に表示されます。

**対応プラットフォーム:** Apple silicon の macOS（`aarch64-apple-darwin`）、Linux x86_64（`x86_64-unknown-linux-gnu`）、Windows x86_64（`x86_64-pc-windows-msvc`）です。Intel macOS と Linux arm64 は対応しておらず、インストールスクリプトは "Unsupported platform" というメッセージを出して停止します。Linux バイナリは glibc 2.17 以降で動作し、Windows のインストーラーには Windows PowerShell 5.1 以降が必要です。リリースは 3 つのプラットフォームすべてでテストとビルドを行います。対象とするホストは Claude Code です。これは目標であって、サポートの保証ではありません。

このプロジェクトのドキュメントは、サイト https://adk.mo.ai.kr と、そのソースであるこのリポジトリの `docs-site/` にある Astro サイトです。`npm --prefix docs-site run build` でビルドします。

## 事実

- 名称: MoAI ADK（Agentic Development Kit）
- リポジトリ: https://github.com/modu-ai/moai-adk
- ライセンス: Apache-2.0（[LICENSE](LICENSE)）
- 実装言語: Rust、バイナリ名は `moai`
- バージョンの形式: `4.<yearweek>.<n>`（HeadVer）。同じ週のリリースは `.0` から番号を付けます
- ホスト: Claude Code、および同じランチャーで使う z.ai GLM
- プラットフォーム: macOS arm64、Linux x86_64、Windows x86_64
- 作業台帳: ローカルカード（`moai card`）
- リリース: ブランチ `release/v{head}.{yearweek}.{n}` が 1 つと、`main` へのプルリクエストが 1 つ。マージゲートは `moai/audit` のコミットステータスです
- 前の世代: Go 版 `moai` 3.x（`v3.*` リリースタグで提供）
- Web サイト: https://adk.mo.ai.kr

## よくある質問

**今日使えますか？** はい。*インストール* の 1 行で v4 をインストールするか、バイナリをソースからビルドします。Go 3.x は `v3.*` リリースタグで引き続き入手できます（冒頭の *ステータス* を参照）。粗い部分はまだあると考えて、見つけたらぜひ報告してください。

**どのホストが必要ですか？** 自分でインストールする Claude Code です。z.ai GLM は、同じランチャーで `moai glm` を使って動かします（*インストール* を参照）。

**ホームディレクトリのファイルを変更しますか？** v4 はユーザー状態を `~/.moai/` に置きます。そこへの書き込みを拒否する条件の正確な定義は、*ステータスと互換性* の状態フォルダーの行にあります。管理対象のファイルを書くのは、明示的な plan → apply のステップを通るときだけです（*MoAI ADK を選ぶ理由* を参照）。

## コントリビュート、サポート、セキュリティ

- コントリビュート: [CONTRIBUTING.md](CONTRIBUTING.md)
- 質問とサポート: [SUPPORT.md](SUPPORT.md)
- 脆弱性の非公開報告: [SECURITY.md](SECURITY.md)
- 行動規範: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

---

## スターヒストリー

<a href="https://www.star-history.com/?type=date&repos=modu-ai%2Fmoai-adk">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&theme=dark&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
 </picture>
</a>
