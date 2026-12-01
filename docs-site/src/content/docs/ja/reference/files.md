---
title: ファイルとフォルダー
description: MoAI が状態を置く場所 — プロジェクトと HOME の状態フォルダー、生成されるファイル、そして出荷されるスキルパッケージ。
sidebar:
  order: 3
source_blob: "e4dcf50c0dc6b0243f1b0f30282846970d6610c4"
---

MoAI の書き込みは 3 種類の場所に着地します。どれがどれかを知っていれば、残りのほとんどが説明できます。**状態フォルダー**(MoAI が記録と設定を置いておくフォルダ)、**生成ファイル**(MoAI の apply ステップがプロジェクトの中に書くファイルで、それぞれに自分の plan → apply の組が付く)、そして**スキルパッケージ**(すべてのセッションが読み込む指示パッケージ。このリポジトリの `skills/moai/` で開発され、`moai update` がホストの上にコピーします)。

## 状態フォルダー

ふつうの `moai` コマンドは、プロジェクトの状態をプロジェクトの `.moai/` フォルダに、ユーザーの状態をホームの `.moai/` フォルダ(`~/.moai/`)に置きます。構成はこうです:

```mermaid
flowchart TB
    proj["あなたのプロジェクトのチェックアウト"] --> pm["<project>/.moai/<br/>project.yaml、specs/、プロジェクトごとの保存場所"]
    proj --> legacy["<project>/.moai-cli/<br/>以前の世代のフォルダ。<br/>存在すれば読み、<br/>作成も削除も決してしない"]
    home["あなたのホームフォルダ"] --> hm["~/.moai/<br/>vault、projects/、reports/、versions"]
```

プロジェクトの `.moai/` の中身:

- `project.yaml` — プロジェクトプロファイル([プロジェクトのセットアップ](/ja/workflow/project-setup/) 参照)。
- `specs/<SPEC-ID>/spec.md` — SPEC([SPEC と TDD](/ja/workflow/spec-and-tdd/) 参照)。
- プロジェクトごとの保存場所 — プロジェクトが作業の中で溜める記録。レシート、forge へ送る永続メッセージのアウトボックス、クレームのジャーナル([Go 世代からの移行](/ja/start/migrate-from-go/) 参照。`layout-plan` と `layout-apply` はこれらをホームのレイアウトへ移せます)。
- `backups/` — `go-residue-apply` が選んだ残り物を動かしていく場所。

`~/.moai/` の中身:

- `projects/<project>/ledger.db` — カード台帳のデータベース(`moai card` が読み書きするもの。正確なパスは `moai ledger-status` が表示します)。
- `reports/<project>/` — レポート。常にリポジトリの外です。プロジェクトの中に溜まったレポートは `reports-move-plan` と `reports-move-apply` でここへ移ります([クリーンアップ](/ja/help/cleanup/) 参照)。
- `vault/` — 暗号化されたプロバイダキーのストア([キーとモデル](/ja/setup/keys-and-models/) 参照)。
- `versions/<version>/bin/moai` と `path/` — リリースのインストールはすべてのバージョンを並べて置き、`moai` コマンドを `path/` からリンクします([インストール](/ja/start/install/) 参照)。
- `archive/` — home-archive が移したものと、`tidy-apply` がアーカイブしたものを詰める場所。`cleanup-revert` と `tidy-restore` が読み返します。
- `holding/<UTC date>/` — `hygiene-apply` がレーン作業の残り物を削除する代わりに動かす場所([クリーンアップ](/ja/help/cleanup/) 参照)。
- `hook-config.toml` — 既定で切れている規則を有効にする必要があるとき、拒否が名指すフック設定ファイル([Claude Code と git の設定](/ja/setup/host-settings/) 参照)。

これらのそばに座りうる古いフォルダがひとつあります。以前の RC 世代から始まったプロジェクトは `.moai-cli/` フォルダを保持します。ふつうのコマンドは存在すればそれを読みます — `check-tree` はその追跡された中身について警告し、`reports-move-plan` はその追跡されていないレポートを動かします — しかし作成も削除も決してしません。

## 生成ファイル

MoAI がプロジェクトの中に生成するファイルは、それぞれ **plan → apply** の組から来ます。plan がプレビューを表示して何も書かず、apply がプレビューされた集合そのものを、プレビューのダイジェストがあるときにだけ書きます。3 つ目のコマンド revert がある組では、revert がひとつの apply を元に戻します。生成される部品:

- プロジェクトの `CLAUDE.md` の末尾の管理セクション — `moai agents-plan` がプレビューし、`moai agents-apply` が書きます。プロファイルから再生成されます([プロジェクトのセットアップ](/ja/workflow/project-setup/))。
- プロジェクトの生成エージェントとスキルのファイル — `moai generation-plan` がプレビューし、`moai generation-apply` が書きます。これらの apply ステップが所有するファイルの記録が**生成マニフェスト**(MoAI の apply ステップが所有するファイルの、最後に適用したビルド付きのプロジェクトの記録)です。プロジェクトの更新が読んで整えます。
- プロジェクトの `.claude/settings.json` の中のフックセット — `moai hooks-plan` がプレビューし、`moai hooks-apply` が書き、`moai hooks-revert` が適用されたひとつのセットを元に戻します([Claude Code と git の設定](/ja/setup/host-settings/))。

## スキルパッケージ

**スキルパッケージ**は `moai` スキルです。このリポジトリの `skills/moai/` フォルダ — `SKILL.md`、その参照、テンプレート、スクリプト — で、`moai update` が見つけたホストの上にコピーします。ポリシーにより 3 つのコピーがあり、同一に保たれます。リポジトリの中のソース、ホストのスキルフォルダの下のユーザーコピー(Claude Code では `~/.claude/skills/moai/`)、そしてプロジェクトが選択したときのプロジェクトローカルコピー。

それを囲むコマンド:

- `moai package-inspect <PACKAGE>` がスキルパッケージのダイジェストを点検します — パッケージが何を含むかをバイト単位で語る、ファイルごとのハッシュです。
- `moai package-resolve <PROJECT>` がプロジェクトがどのスキルパッケージを使うかを解決します。プロファイルはリポジトリのパッケージを固定できるか、ユーザーのパッケージへフォールバックできるか — 答えがどちらが当てはまるかを語ります。
- `moai project-skill-plan <PROJECT>` が moai スキルのプロジェクトコピーをプレビューします(標準入力に型のついたリクエスト。何も書きません)。`moai project-skill-apply` がステージされたスキルをプロジェクトのホストフォルダへコピーします — `opt_in` があるリクエストでのみ、そして `--plan-digest` と `--permission-reference` 付きでは、このプロジェクトとパッケージのために表示された plan でのみ。`moai project-skill-revert` が適用されたひとつのコピーを、そのロールバックレシートから元に戻します。
- `moai skill-manifest check` が `skills/moai/references/source-manifest.json` — **ソースマニフェスト**。`skills/moai/` の下のすべてのファイルに、その sha256 と手書きの origin を対にした表 — がまだパッケージのファイルと一致するかどうかを答えます。`moai skill-manifest write` がすべてのハッシュを再計算し、`origin` の項目とキーの順序を保ち、消えたファイルの項目だけを落とします。人の `origin` をコマンドが選ぶことは決してありません。マージの両側で origin が違う、エントリのないファイル、重複したキーは、それを名指すエラーであり、何も書かれません。
- `moai manifest-merge-driver` はそのマニフェストの git マージドライバです — マージの間に git が実行するもので、手では実行しません。マニフェストの両側を 3 方マージで結合し、両側が変えたファイルのハッシュは git 自身のそのファイルのマージから取り、決められないときにだけ git のテキストマージを残してゼロ以外で終わります。クローンごとに一度、リポジトリの `docs/agents-md-maintenance.md` が運ぶ merge-driver の行で登録されます。

## 次に読むところ

[プロジェクトのセットアップ](/ja/workflow/project-setup/) は状態フォルダーが保持するプロファイルです。[更新とリカバリー](/ja/setup/update/) がホストのコピーを現行に保ちます。[ドキュメント](/ja/workflow/docs/) がこのサイトの翻訳を同期させ続けます。[コマンド](/ja/reference/commands/) がこのページが名指すすべてのコマンドを一覧します。
