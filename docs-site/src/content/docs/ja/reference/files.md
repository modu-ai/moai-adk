---
title: ファイルとフォルダー
description: MoAI が状態を置く場所。プロジェクトと HOME の状態フォルダー、生成するファイル、同梱するスキルパッケージ。
sidebar:
  order: 3
source_blob: "66b9455cbcd43e67a8883a7a8edbcbe114778e8a"
---

MoAI の書き込み先は 3 種類に分かれていて、どれがどれかを知れば残りの大半は見当が付きます。**状態フォルダー**（MoAI が記録と設定を置く場所）、**生成ファイル**（MoAI の apply の手順がプロジェクトに書き込むファイルで、それぞれ専用の plan → apply のペアから生まれます）、**スキルパッケージ**（すべてのセッションが読み込む指示パッケージで、このリポジトリの `skills/moai/` で開発され、`moai update` がホストにコピーします）です。

## 状態フォルダー

通常の `moai` コマンドは、プロジェクトの状態をプロジェクトの `.moai/` フォルダーに、ユーザーの状態をホームの `.moai/` フォルダー（`~/.moai/`）に置きます。レイアウトは次のとおりです。

```mermaid
flowchart TB
    proj["あなたのプロジェクトのチェックアウト"] --> pm["<project>/.moai/<br/>project.yaml, specs/, プロジェクトごとのストア"]
    home["あなたのホームフォルダー"] --> hm["~/.moai/<br/>vault, projects/, reports/, versions"]
```

プロジェクトの `.moai/` の中身は次のとおりです。

- `project.yaml`: プロジェクトのプロファイル（[プロジェクトのセットアップ](/ja/workflow/project-setup/) を参照）。
- `specs/<SPEC-ID>/spec.md`: SPEC（[SPEC と TDD](/ja/workflow/spec-and-tdd/) を参照）。
- プロジェクトごとのストア: プロジェクトが作業しながら蓄えていく記録。receipt、フォージへ送る永続メッセージのアウトボックス、claim のジャーナルなどです（[v3.x から v4.x へのマイグレーション](/ja/start/migrate-from-go/) を参照。`layout-plan` と `layout-apply` でこれらをホームのレイアウトへ移せます）。
- `backups/`: `go-residue-apply` が選んだ残りものを移す場所。

`~/.moai/` の中身は次のとおりです。

- `projects/<project>/ledger.db`: カード台帳のデータベースで、`moai card` が読み書きします。`moai ledger-status` は、台帳があるか、スキーマのバージョン、状態別のカード数を報告します。
- `reports/<project>/`: レポート。常にリポジトリの外に置きます。プロジェクトの中にたまったレポートは `reports-move-plan` と `reports-move-apply` でここへ移します（[クリーンアップ](/ja/help/cleanup/) を参照）。
- `vault/`: 暗号化されたプロバイダーキーのストア（[キーとモデル](/ja/setup/keys-and-models/) を参照）。
- `versions/<version>/bin/moai` と `path/`: インストールはすべてのバージョンを並べて保持し、`path/` から `moai` コマンドをリンクします（[インストール](/ja/start/install/) を参照）。
- `archive/`: `tidy-apply` がアーカイブした項目をまとめる場所で、`tidy-restore` がここから読み戻します。
- `holding/<UTC date>/`: `hygiene-apply` がレーン作業の残りものを、削除する代わりに移す場所（[クリーンアップ](/ja/help/cleanup/) を参照）。
- `hook-config.toml`: 既定でオフになっているルールをオンにする必要があるとき、拒否メッセージが名指しするフック設定ファイル（[Claude Code と git の設定](/ja/setup/host-settings/) を参照）。

## 生成ファイル

MoAI がプロジェクトに生成するファイルは、それぞれ **plan → apply** のペアから生まれます。plan はプレビューを表示するだけで何も書きません。apply はプレビューされた集合そのものを、プレビューのダイジェストがあるときにだけ書き込みます。ペアに 3 つ目のコマンドがある場合は、revert が apply 1 回分を元に戻します。生成されるものは次のとおりです。

- プロジェクトの `CLAUDE.md` 末尾の管理セクション: `moai agents-plan` がプレビューし、`moai agents-apply` が書き込みます。プロファイルから再生成されます（[プロジェクトのセットアップ](/ja/workflow/project-setup/)）。
- プロジェクトの生成エージェントとスキルのファイル: `moai generation-plan` がプレビューし、`moai generation-apply` が書き込みます。これらの apply の手順が所有するファイルの記録が**生成マニフェスト**（MoAI の apply の手順が所有するファイルと、それを最後に適用したビルドを記したプロジェクトの記録）です。プロジェクトの更新がこれを読んで整理します。
- プロジェクトの `.claude/settings.json` に入るフックのセット: `moai hooks-plan --host claude` がプレビューし、`moai hooks-apply` が書き込み、`moai hooks-revert` が適用済みのセット 1 回分を元に戻します（[Claude Code と git の設定](/ja/setup/host-settings/)）。

## スキルパッケージ

**スキルパッケージ**は `moai` スキルです。このリポジトリの `skills/moai/` フォルダー（`SKILL.md` とその references、templates、scripts）で、`moai update` が見つけたホストにコピーします。方針としてコピーは 3 つあり、同一に保たれます。リポジトリ内のソース、ホストのスキルフォルダー下のユーザーコピー（Claude Code なら `~/.claude/skills/moai/`）、プロジェクトが opt in したときのプロジェクトローカルのコピーです。

- `moai package-inspect <PACKAGE>` は、スキルパッケージのダイジェストを調べます。パッケージの中身をバイト単位で示す、ファイルごとのハッシュです。
- `moai package-resolve <PROJECT>` は、プロジェクトがどのスキルパッケージを使うかを解決します。プロファイルでリポジトリのパッケージを固定できるほかはユーザーのパッケージに戻り、答えはどちらが適用されるかを示します。
- `moai project-skill-plan <PROJECT>` は、moai スキルのプロジェクトコピーをプレビューします（標準入力の型付きリクエストで、何も書き込みません）。`moai project-skill-apply` は、ステージされたスキルをプロジェクトのホストフォルダーへコピーします。リクエストに `opt_in` があるときだけです。`--plan-digest` と `--permission-reference` を付けると、このプロジェクトとパッケージに対して出力された plan だけを適用します。`moai project-skill-revert` は、ロールバックの receipt から、適用済みのコピー 1 つを元に戻します。
- `moai skill-manifest check` は、`skills/moai/references/source-manifest.json` — `skills/moai/` の下のすべてのファイルを手書きの `origin` とともに並べた**ソースマニフェスト** — が、まだ `write` が作るテキストと同じかどうかに答えます。ハッシュは持たないので、ファイルの中身を直してもマニフェストは変わらず、ファイルの追加、削除、名前の変更のときだけ変わります。`moai skill-manifest write` は `origin` の項目を保ち、項目をキーの整列順に並べ、なくなったファイルの項目だけを落とします。人が行う選択をコマンドは行いません。マージの両側で食い違う `origin`、項目のないファイル、2 回書かれたキーは、それぞれを名指しするエラーになり、何も書き込まれません。
- `moai manifest-merge-driver` は、このマニフェストの git マージドライバーです。マージの最中に git が実行するもので、人が手で実行するものではありません。マニフェストの両側の項目と `origin` を 3 方向でマージします。スキルファイルの中身は git 自身がマージします。決められないときは git のテキストマージをそのまま残し、理由を示して 1 で終了します。クローンごとに 1 回登録します。
