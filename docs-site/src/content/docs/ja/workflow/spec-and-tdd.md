---
title: SPEC と TDD
description: SPEC を書き、ダイジェストで承認を受け、作業中は RED テストをロックし続けます。
sidebar:
  order: 2
source_blob: "85aa1a0303004e23bf73d9982b05800a08385424"
---

**SPEC**(ひとつのカードが実装する設計で、`.moai/specs/<SPEC-ID>/spec.md` に書きます)は、MoAI がリスクのある場所に設計を置く方法です。SPEC を書くのは **tier 2** の変更、つまりレビューのフロアリスト(floor list)に入るパスを変える変更、または削除、権限、ゲート、HOME を変える変更です。それ以外の変更は、カードの本文と受け入れ基準が設計なので、SPEC は書きません。ひとつの SPEC にはひとつのブランチ `spec/<slug>-<yyyymmdd>` が付き、一度だけランディングします。**ランディング**とは、完成しレビューまで済んだ変更ひとつを統合ブランチへコマンドで結合することです。大きな仕事は、`parent` でつないだ複数の SPEC に分けます。

## SPEC の形式

`moai spec new <slug> --title <title> --minimal` が骨組み(Intent、Requirements、Acceptance、Scope、Plan)を書きます。`--minimal` を付けなければ Non-goals、Risks、Decisions も加わります(Non-goals か Risks のどちらかがあれば、両方が必要です)。見出しは英語のままで、本文は会話の言語に従います。`moai spec check <id>` は形式の壊れた SPEC を拒み、要件が 12 を超えるか 400 行を超えると警告します。対処は SPEC を分割することで、無理に詰め込むことではありません。

- **Requirements** は 1 行にひとつずつ書きます。`- REQ-<n>: <sentence>`。**GEARS** の形、つまり `[Where …] [While …] [When …] <subject> shall <behavior>` です。`moai spec check` が強制する規則は 2 つあります。要件ごとに `shall` はちょうどひとつ(2 つ目の振る舞いは別の REQ 行へ)、そして `When` の要件にはすべて失敗パスが必要です。失敗パスは、その要件に結びつけた `IF <condition>, THEN <subject> shall …` の行か、明示的な `· failure: none — <reason>` です。

![GEARS要件1行の解剖：3つのタグ、主語、1つのshall、失敗パスの2つの形](../../../../assets/b-gears-anatomy.png)

*要件の1行を部分ごとに分解した図。*
- **Acceptance** は受け入れ基準(作業を判断する、検証可能な文)です。`- AC-<n> (REQ-…): <result>` の形で、基準ごとに `verify:` コマンドをひとつ付けます。誰にも確認できない基準は、達成とは書きません。
- **Scope** は `write:`(カードが変更してよいパス)、`read-only:`(読んでよいが触れないもの)、`forbidden:`(絶対に触れてはいけないもの)です。プロジェクトプロファイルの共有ファイルを forbidden として挙げることはありません。カードは行リース(ファイルの特定の行に対する短いリース)を通してだけそのファイルを書きます。

## 承認のダイジェスト

ドラフトには承認がなく、SPEC を承認できるのは、ユーザー自身がセッション内で行った選択だけです。Interview セクションに、尋ねて答えた選択肢が入ります。承認はフロントマター(ファイルの先頭にある `---` のメタデータブロック)に `approval: {by: user, at: <date>, basis: "<the selection>", digest: "<the digest moai spec show prints>"}` として記録され、ステータスは `approved` になります。ダイジェストがカバーするのは、要件、受け入れ基準、`forbidden:` の項目、`## Decisions` の行です。あとの編集が黙って変えてはいけないのが、これらです。ダイジェストがカバーする内容を変えると `revision` が上がり、新しい承認が必要になります。plan、risks、result、interview のテキストは、承認なしで変えられます。

```mermaid
flowchart TD
    draft["moai spec new<br/>骨組みのセクション"] --> check["moai spec check<br/>形式の誤りを指摘"]
    check --> intv["Interview<br/>尋ねた選択肢と答え"]
    intv --> appr["ダイジェストで承認<br/>セッション内でユーザーが選ぶ"]
    appr --> impl["spec/slug-date の上で実装<br/>tdd red が RED テストをロック"]
    impl --> res["Result<br/>基準ごとに AC-n met の行"]
```

## 作業を進める

`moai spec take <SPEC-ID> [--card <card>]` が作業を始めます。SPEC のブランチを作るか、そのブランチへ切り替え、次に実行するコマンド(コミットトレーラー(コミットメッセージの中の身元を示す行)、プッシュ、ドラフトのプルリクエスト)を表示します。`--push` か `--draft-pr` を付けない限り、どれも実行しません。カードのフローでは、レーンはコミットするだけです。プッシュもプルリクエストの作成もしないので、この 2 つのオプションは使いません。v4 のプルリクエストは、リリースのプルリクエスト 1 本だけです([レビューとマージ](/ja/workflow/review-and-merge/) 参照)。`moai spec list` と `moai spec show <id>` は読み取り専用で、`verify:` コマンドを読むだけで実行はしません。ランディングのあと、`moai spec close <SPEC-ID> [--card <card> --generation <n>]` が SPEC を完了させます。ステータスが `completed` になるのは、承認済みで、作業がベースから到達でき、Result が `--closure` を通る SPEC だけです。Result には基準ごとに `- AC-<n>: met — <evidence>` の形で 1 行ずつ書き、verify コマンドが実行されなかった基準は met ではなく `not_run` です。

## TDD のロック

`moai tdd` は、GREEN の間 RED テストをロックする TDD サイクルを記録します。`moai tdd red --check <command> …` は head コミットを新しいサイクルの RED として記録します。そのコミットはトレーラー `Moai-Phase: red` を持ち、テストのパスを変更していなければならず、`--check` の各行がその head で実行されて、アサーション失敗だけで失敗しなければなりません(ビルド失敗、ネットワーク失敗、空の選択は RED ではありません)。その時点から、サイクルが GREEN か REFACTOR の間は、tool-preflight フックが、RED コミットが変更したテストと新しいテストファイルへの書き込みを拒みます。`moai tdd green` は、記録されたすべての RED チェックを現在の head で再実行し、すべて通るとサイクルが先へ進みます。ロックされたテストを本当に変更する必要があるときは `moai tdd reopen --reason <why>` がロックを終わらせ、`moai tdd done` がサイクルを終え、`moai tdd status` がフェーズ、記録、ログを表示します。

## plan を受け入れる

`moai plan-admit <project>` は、承認済みの plan を実行に受け入れます。標準入力の型付きリクエストとプロジェクトの `HEAD` コミットを読み、作業を始めてよいかを再計算します。結果は `ready`、`stale`(承認や固定の対象が変わった)、`blocked`(必要なものが欠けている)のいずれかです。何も書かず、判断は毎回、入力から再計算されます。

## 次に読むところ

[カード](/ja/workflow/cards/) が SPEC の受け入れ基準を台帳へ運び、[レビューとマージ](/ja/workflow/review-and-merge/) が、承認され実装された SPEC をその基準に照らして判断します。
