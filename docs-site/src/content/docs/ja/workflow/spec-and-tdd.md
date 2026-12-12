---
title: SPEC と TDD
description: この変更に SPEC が要るか、SPEC の GEARS 形式、承認 digest、そして RED テストをロックする TDD ロック。
sidebar:
  order: 2
source_blob: "a70fe83569246dbf3f33e20736707115bc40ef96"
---

## この変更に SPEC が要るか？

**SPEC**（1 つの変更が実装する設計、`.moai/specs/<SPEC-ID>/spec.md` に書く文書）は **tier 2** の変更にだけ書きます: 監査フロアリストに載るパスを触るか、削除・権限変更・ゲート（変更が通らなければならないチェック）・HOME を変える変更です。それ以外のすべては、カードの本文と受け入れ基準がそのまま設計で、SPEC は書きません。tier 2 なら `moai spec new <slug> --title <title> --minimal` から始めます。SPEC 1 つはブランチ 1 本、`spec/<slug>-<yyyymmdd>` に乗って 1 回だけランディングします; 大きな作業は `parent` でつないだ複数の SPEC に分けます。

## SPEC の形式

`--minimal` は Intent・Requirements・Acceptance・Scope・Plan の骨組みを書き、付けないと Non-goals・Risks・Decisions も付いてきます。見出しは英語のまま、本文は会話言語に従います。`moai spec check <id>` は壊れた形式を拒み、要件 12 個・400 行を超えると警告します — 無理に詰め込まず、SPEC を分けてください。

- **Requirements**: `- REQ-<n>: [Where …] [While …] [When …] <主語> shall <振る舞い>` の **GEARS** 形式。`moai spec check` が 2 つの規則を強制します: REQ 1 つに `shall` ちょうど 1 つ、そして `When` REQ ごとに失敗パス — その REQ を覆う `IF <条件>, THEN <主語> shall …` の 1 行か、明示的な `· failure: none — <理由>`。

![GEARS 要件 1 行の解剖: 3 つの括弧タグ、主語、ちょうど 1 つの shall、2 つの失敗パスの形](../../../../assets/b-gears-anatomy.png)

*要件 1 行を、部分ごとに。*

- **Acceptance**（作業を判定するテスト可能な文たち）: `- AC-<n> (REQ-…): <結果>`、基準ごとに `verify:` コマンド 1 つ。誰も確認できない基準は met と書きません。
- **Scope**: `write:`（変更が触れるパス）、`read-only:`（読むが触れない）、`forbidden:`（絶対に触れない）。

## 承認 digest

SPEC を承認するのは、ユーザー自身のセッション内での選択だけです。承認はフロントマターに記録されます — `approval: {by: user, at: <日付>, basis: "<その選択>", digest: "<moai spec show が出力する digest>"}` — そして状態が `approved` になります。digest は要件・受け入れ基準・`forbidden:` エントリ・`## Decisions` の行を覆います: このどれかを変えると `revision` が上がり、新しい承認が要ります。plan・risks・result の文章は承認なしで変われます。

## take から close まで

`moai spec take <SPEC-ID> [--card <card>]` が SPEC ブランチを作るか移って、次のコマンドたち — コミットトレーラー、プッシュ、draft プルリクエスト — を表示しますが、`--push` や `--draft-pr` を渡すまで何も実行しません。カードフローではレーンはコミットだけです: プッシュせず、プルリクエストも開きません（v4 のプルリクエストはリリースの 1 つだけ、[Review and merge](/ja/workflow/review-and-merge/) 参照）。`moai spec list` と `moai spec show <id>` は読み取り専用です。ランディングの後、`moai spec close <SPEC-ID>` が SPEC を完成させます: approved 状態、作業が base から到達可能、Result が `moai spec check --closure` を通る — すべての AC が `met` か `withdrawn`。`--card <card> --generation <n>` を一緒に渡すと、`card done` でカードまで閉じます。Result は基準ごとに 1 行 — `- AC-<n>: met — <証拠>` — を載せ、verify コマンドが走らなかった基準は `not_run` であって met ではありません。

## TDD ロック

`moai tdd red --check <コマンド> …`（最大 8 個）が、そのヘッドコミットをサイクルの RED として記録します: コミットはトレーラー `Moai-Phase: red` を付け、テストのパスを変え、すべてのチェックは assertion 失敗だけで失敗しなければなりません — ビルド失敗・ネットワーク失敗・空の選択は RED ではありません。サイクルが GREEN や REFACTOR の間、tool-preflight フックが、RED コミットが変えたテストと新しいテストファイルへの書き込みを拒みます。`moai tdd green` が記録されたすべてのチェックを現在のヘッドで再生し、すべて通ってはじめてサイクルは進みます。ロックされたテストが本当に変わらなければならないときは `moai tdd reopen --reason <理由>` がロックを解き、`moai tdd done` がサイクルを終え、`moai tdd status` がフェーズ・記録・ログを示します。

## plan の受け入れ

`moai plan-admit <project>` は、承認された plan を実行に受け入れます: 標準入力の typed request（`moai plan-admit . < request.json` の例にある request.json）とプロジェクトの `HEAD` コミットを読み、作業が始められるかを再計算します — `ready`、`stale`（承認や固定のよりどろが変わった）または `blocked`（必要なものが欠けている）。何も書かず、判断は入力から毎回再計算されます。

## 次は

[Cards](/ja/workflow/cards/) が SPEC の受け入れ基準を台帳へ運び、[Review and merge](/ja/workflow/review-and-merge/) が、承認されて実装された SPEC をその基準で判定します。
