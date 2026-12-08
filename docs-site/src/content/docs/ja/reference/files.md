---
title: ファイルとフォルダー
description: MoAI が状態を置く場所。プロジェクトと HOME の状態フォルダー、生成するファイル、同梱するスキルパッケージ。
sidebar:
  order: 3
source_blob: "86afe9a0100f916f85ef0f74f8ea372310399d8c"
---

MoAI の書き込み先は3種類に分かれ、どれがどれかを知ると残りの大半が説明できます。**状態フォルダー**(MoAI が記録と設定を置くフォルダー)、**生成ファイル**(MoAI の apply の手順がプロジェクトに書くファイルで、それぞれ自分の plan → apply のペアを持ちます)、**スキルパッケージ**(すべてのセッションが読み込む指示のパッケージで、このリポジトリの `skills/moai/` で開発され、`moai update` がホストにコピーします)です。

## 状態フォルダー

通常の `moai` コマンドは、プロジェクトの状態をプロジェクトの `.moai/` フォルダーに、ユーザーの状態をホームの `.moai/` フォルダー(`~/.moai/`)に置きます。レイアウトは次のとおりです。

```mermaid
flowchart TB
    proj["あなたのプロジェクトのチェックアウト"] --> pm["<project>/.moai/<br/>project.yaml, specs/, プロジェクトごとのストア"]
    home["あなたのホームフォルダー"] --> hm["~/.moai/<br/>vault, projects/, reports/, versions"]
```

プロジェクトの `.moai/` の中には次があります。

- `project.yaml`: プロジェクトのプロファイル([プロジェクトのセットアップ](/ja/workflow/project-setup/)を参照)。
- `specs/<SPEC-ID>/spec.md`: SPEC([SPEC と TDD](/ja/workflow/spec-and-tdd/)を参照)。
- プロジェクトごとのストア: プロジェクトが作業しながらためる記録で、receipt、フォージへ送る永続メッセージのアウトボックス、claim のジャーナルなどです([v3.x から v4.x へのマイグレーション](/ja/start/migrate-from-go/)を参照。`layout-plan` と `layout-apply` でこれらをホストのレイアウトへ移せます)。
- `backups/`: `go-residue-apply` が選んだ残りものを移す場所。

`~/.moai/` の中には次があります。

- `projects/<project>/ledger.db`: カードレジャーのデータベースで、`moai card` が読み書きします。`moai ledger-status` は、レジャーがあるか、スキーマのバージョン、状態別のカード数を報告します。
- `reports/<project>/`: レポート。常にリポジトリの外に置きます。プロジェクトの中にたまったレポートは `reports-move-plan` と `reports-move-apply` でここへ移します([クリーンアップ](/ja/help/cleanup/)を参照)。
- `vault/`: 暗号化されたプロバイダーキーのストア([キーとモデル](/ja/setup/keys-and-models/)を参照)。
- `config/participation.yaml`: 参加の質問への回答。`moai participation` で確認・変更します([更新とリカバリー](/ja/setup/update/#インストールや更新が終わるとき)を参照)。
- `versions/<version>/bin/moai` と `path/`: インストールはすべてのバージョンを並べて保持し、`path/` から `moai` コマンドをリンクします([インストール](/ja/start/install/)を参照)。
- `archive/`: `tidy-apply` がアーカイブする項目をまとめる場所で、`tidy-restore` がここから読み戻します。
- `holding/<UTC date>/`: `hygiene-apply` がレーン作業の残りものを削除せずに移す場所([クリーンアップ](/ja/help/cleanup/)を参照)。
- `hook-config.toml`: デフォルトでオフのルールをオンにする必要があるとき、拒否メッセージが名指しするフック設定ファイル([Claude Code と git の設定](/ja/setup/host-settings/)を参照)。

以前のビルドで始めたプロジェクトには、`<project>/.moai-cli/` フォルダーが残っていることがあります。MoAI はそのフォルダーがある場所でだけ読むので、`check-tree` はその追跡中の内容を警告し、`reports-move-plan` は追跡されていないレポートを移しますが、フォルダーを作ったり削除したりはしません。

## 生成ファイル

MoAI がプロジェクトに生成するファイルは、それぞれ **plan → apply** のペアから生まれます。plan はプレビューを出力し、何も書きません。apply はプレビューした集合だけを、プレビューのダイジェストがあるときだけ書きます。ペアに3つ目のコマンドがあれば、revert が1回の apply を元に戻します。生成されるものは次のとおりです。

- プロジェクトの `CLAUDE.md` の末尾の管理セクション: `moai agents-plan` がプレビューし、`moai agents-apply` が書き、プロファイルから再生成されます([プロジェクトのセットアップ](/ja/workflow/project-setup/))。
- プロジェクトの生成エージェントとスキルのファイル: `moai generation-plan` がプレビューし、`moai generation-apply` が書きます。これらの apply の手順が所有するファイルの記録が**生成マニフェスト**(MoAI の apply の手順が所有するファイルと、最後に適用したビルドを記したプロジェクトの記録)です。プロジェクトの更新がこれを読んで整理します。
- プロジェクトの `.claude/settings.json` に入るフックのセット: `moai hooks-plan --host claude` がプレビューし、`moai hooks-apply` が書き、`moai hooks-revert` が適用済みのセット1回分を元に戻します([Claude Code と git の設定](/ja/setup/host-settings/))。

## スキルパッケージ

**スキルパッケージ**は `moai` スキルです。このリポジトリの `skills/moai/` フォルダー(`SKILL.md` とその references、templates、scripts)で、`moai update` が見つけたホストにコピーします。方針として3つのコピーがあり、同一に保たれます。リポジトリ内のソース、ホストのスキルフォルダーの下のユーザーコピー(Claude Code なら `~/.claude/skills/moai/`)、プロジェクトが選んだ場合のプロジェクトローカルのコピーです。

周辺のコマンドは次のとおりです。

- `moai package-inspect <PACKAGE>` は、スキルパッケージのダイジェストを調べます。パッケージの中身をバイト単位で示すファイルごとのハッシュです。
- `moai package-resolve <PROJECT>` は、プロジェクトがどのスキルパッケージを使うかを解決します。プロファイルがリポジトリのパッケージを固定でき、そうでなければユーザーのパッケージに戻り、答えがどちらが適用されるかを示します。
- `moai project-skill-plan <PROJECT>` は、moai スキルのプロジェクトコピーをプレビューします(標準入力の型付きリクエストで、何も書きません)。`moai project-skill-apply` は、ステージされたスキルをプロジェクトのホストフォルダーにコピーします。リクエストに `opt_in` があるときだけです。`--plan-digest` と `--permission-reference` を付けると、このプロジェクトとパッケージに対して出力された plan だけを適用します。`moai project-skill-revert` は、ロールバックの receipt から適用済みのコピー1つを元に戻します。
- `moai skill-manifest check` は、`skills/moai/references/source-manifest.json` がまだ `write` が作るテキストと同じかどうかに答えます。この**ソースマニフェスト**は、`skills/moai/` の下のすべてのファイルを sha256 と手書きの `origin` に対応付けた表です。`moai skill-manifest write` はすべてのハッシュを再計算し、`origin` の項目を保ち、項目をキーの整列順に並べ、なくなったファイルの項目だけを落とします。人が行う選択をコマンドは行いません。マージの両側で食い違う `origin`、項目のないファイル、2回書かれたキーは、それを名指しするエラーになり、何も書かれません。
- `moai manifest-merge-driver` は、そのマニフェストの git マージドライバーです。マージ中に git が実行するもので、人が手で実行するものではありません。マニフェストの両側を3方向でマージし、両側が変更したファイルのハッシュは、そのファイルに対する git 自身のマージから取ります。決められないときは git のテキストマージをそのまま残し、理由を示して 1 で終了します。クローンごとに1回登録します。

## 次に読むもの

[プロジェクトのセットアップ](/ja/workflow/project-setup/)は状態フォルダーが保持するプロファイルです。[更新とリカバリー](/ja/setup/update/)はホストのコピーを最新に保ちます。[ドキュメント](/ja/workflow/docs/)はこのサイトの翻訳を同期させます。[コマンド](/ja/reference/commands/)は、このページで挙げたすべてのコマンドを並べます。
