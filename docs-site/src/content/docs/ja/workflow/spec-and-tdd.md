---
title: SPEC と TDD
description: SPEC を書き、ダイジェストで承認を受け、作業中は RED テストをロックし続けます。
sidebar:
  order: 2
source_blob: "c2f3ac1f5b1afb1a19016b156c2c9bf74d79db90"
---

**SPEC**(ひとつのカードが実装する設計で、`.moai/specs/<SPEC-ID>/spec.md` に書かれます)は、リスクのあるところにだけ設計を置くためのものです。SPEC を書くのは **tier 2** の変更 — 監査のフロアリストに入るパスの変更、あるいは削除、権限、ゲート、HOME を変える変更 — です。それ以外の変更には、カードの本文と受け入れ基準が設計であり、SPEC は書きません。ひとつの SPEC にはひとつのブランチ `spec/<slug>-<yyyymmdd>` が付き、一度だけランディングします(**ランディング**とは、完成し監査まで済んだ変更ひとつを統合ブランチにコマンドで結合すること)。大きな仕事は `parent` でつないだ複数の SPEC に分かれます。

## SPEC の形式

`moai spec new <slug> --title <title> --minimal` が骨組みを書きます — Intent、Requirements、Acceptance、Scope、Plan。`--minimal` を付けなければ Non-goals、Risks、Decisions も加わります(Non-goals か Risks のどちらかがあれば、両方が必要です)。見出しは英語のまま、本文は会話の言語に従います。`moai spec check <id>` は壊れた形式を拒み、要件が 12 を超えるか 400 行を超えると警告します — 答えは SPEC を分割することで、無理に詰め込むことではありません。

- **Requirements** は 1 行にひとつずつ。`- REQ-<n>: <sentence>`。**GEARS** 形 — `[Where …] [While …] [When …] <subject> shall <behavior>` — で書きます。`moai spec check` が 2 つの規則を強制します。要件ごとに `shall` は正確にひとつ(2 つ目の振る舞いは独立した REQ 行へ)、そして `When` の要件は必ず失敗パスを持つ — それがカバーする要件につながる `IF <condition>, THEN <subject> shall …` 行、または明示的な `· failure: none — <reason>` が要ります。

![GEARS要件1行の解剖：3つのタグ、主語、1つのshall、失敗パスの2つの形](../../../../assets/b-gears-anatomy.png)

*要件の1行を部分ごとに分解した図。*
- **Acceptance** — 受け入れ基準(作業を判断される材料となる検証可能な文)。`- AC-<n> (REQ-…): <result>` の形で、基準ごとに `verify:` コマンドをひとつ。誰にもチェックできない基準は、達成とは書かれません。
- **Scope**: `write:`(カードが変更してよいパス)、`read-only:`(読んでよいが触れないもの)、`forbidden:`(絶対に触れてはいけないもの)。プロジェクトプロファイルの共有ファイルを forbidden として挙げることは決してありません — カードは行リース(ファイルの特定の行に対する短いリース)を通してだけそれを書きます。

## 承認のダイジェスト

ドラフトには承認がなく、SPEC を承認するのはユーザー自身の、セッション内での選択だけです。Interview セクションが選択肢を運びます。何を尋ね、何に答えたか。承認はフロントマター(ファイルの先頭の `---` メタデータブロック)に記録されます — `approval: {by: user, at: <date>, basis: "<the selection>", digest: "<the digest moai spec show prints>"}` — そしてステータスが `approved` になります。ダイジェストがカバーするのは、要件、受け入れ基準、`forbidden:` の項目、`## Decisions` の行です。あとの編集が黙って変えてはいけないのがその部分です。ダイジェストがカバーするものを変えたら `revision` が上がり、新しい承認が要ります。plan、risks、result、interview のテキストは承認なしに変えられます。

```mermaid
flowchart TD
    draft["moai spec new<br/>骨組みのセクション"] --> check["moai spec check<br/>形式の誤りを指摘"]
    check --> intv["Interview<br/>尋ねた選択肢と答え"]
    intv --> appr["ダイジェストで承認<br/>セッション内でユーザーが選ぶ"]
    appr --> impl["spec/slug-date の上で実装<br/>tdd red が RED テストをロック"]
    impl --> res["Result<br/>基準ごとに AC-n met の行"]
```

## 作業を進める

`moai spec take <SPEC-ID> [--card <card>]` が作業を始めます。SPEC のブランチを作るか切り替え、コミットトレーラー(コミットメッセージの中の身元を示す行)、プッシュとドラフトプルリクエストのコマンドを表示します(`--push` と `--draft-pr` を付けたときだけ、そのどれかが実際に走ります)。`moai spec list` と `moai spec show <id>` は読み取り専用です — これらが `verify:` コマンドを読むことはあっても、実行することは決してありません。マージのあと、`moai spec close <SPEC-ID> [--card <card> --generation <n>]` が SPEC を完了させます。ステータスが `completed` になるのは、承認済みで、作業がベースから到達できて、Result が `--closure` を通る SPEC だけです。Result は基準ごとに 1 行を運びます — `- AC-<n>: met — <evidence>` — そして verify コマンドが実行されなかった基準は `not_run` であり、met になることは決してありません。

## TDD のロック

`moai tdd` は、GREEN の間 RED テストをロックし続ける TDD サイクルを記録します。`moai tdd red --check <command> …` がその head コミットを新しいサイクルの RED として記録します。コミットはトレーラー `Moai-Phase: red` を運び、テストのパスを変え、`--check` の各行がその head で走り、アサーション失敗だけで失敗しなければなりません(ビルド失敗、ネットワーク失敗、空の選択は RED ではありません)。この瞬間から — サイクルが GREEN か REFACTOR である間 — tool-preflight フックが、RED コミットが変えたテストと新しいテストファイルへの書き込みを拒みます。`moai tdd green` が記録されたすべての RED チェックを現在の head で再生します。すべてが通らないとサイクルは先へ進みません。`moai tdd reopen --reason <why>` は、ロックされたテストが本当に変えなければならないときにロックを終わらせ、`moai tdd done` がサイクルを終え、`moai tdd status` がフェーズと記録とログを表示します。

## plan の受け入れと、残りのアーカイブ

`moai plan-admit` が plan を実行に受け入れます。SPEC とそのタスクと承認から、作業を始めてよいかを再計算します — `ready`、`stale`(承認や固定の対象が変わった)、または `blocked`(必要なものが欠けている)。何も保存しません。判断は毎回、入力から再計算されます。

古い SPEC はツリーから外れますが、検索はできます。ここでも同じ plan → apply の形です。`moai archive-plan` がどの SPEC をアーカイブできるかプレビューし、`moai archive-apply` がプレビューされたものをアーカイブし、`moai archive-restore` がアーカイブされた SPEC をひとつ復元し、`moai archive-search` がアーカイブを検索します。

## 次に読むところ

[カード](/ja/workflow/cards/) が SPEC の受け入れ基準を台帳へ運び、[レビューとマージ](/ja/workflow/review-and-merge/) が承認され実装された SPEC をその基準に照らして判断する場所です。
