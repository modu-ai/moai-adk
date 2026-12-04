---
title: レビューとマージ
description: 独立した監査、判定、そして head がランディングの前に通るゲート。
sidebar:
  order: 6
source_blob: "71f9b1b72848ef52d3a18d95991f4be7a27960bb"
---

口約束でマージされるものはありません。変更がランディングするのは独立した監査のあとだけです — そして作成者は決して監査しません。監査者は変更を書いていないセッションです。ひとつの変更の作成者、監査者、ランダーは、3 つの別々のセッションです。

## 監査の契約

監査者は、提出された正確な head を、カードの受け入れ基準、diff、レーンのチェックレシートに照らして読みます。**判定**(監査者がそのリビジョンについて記録した判断)は、監査者自身が、自分のセッションから記録します。`moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`。FAIL の理由は 4 つだけです。基準と異なる振る舞い、データ損失、セキュリティ問題、弱められたゲート。それ以外の発見 — 古くなった文書、欠けている注釈、スタイルの細かい問題 — はすべて非ブロッキングの行であり、判定は PASS です。`moai audit-verdict-line` が監査対象 head の判定の最初の行を表示するので、カード上のノートはどこでも同じ形で始まります。

## レビューの組み立てと確保

`moai review-package` が監査のためのレビューパッケージ — 監査者が読む束 — を組み立てます。`moai review-check` はレビューの発見を投稿する前にチェックします。プルリクエスト側では、`moai audit-claim` がひとつのプルリクエスト head の監査を予約し、`moai audit-clone-plan` が独立した監査用クローンをプレビューします(plan → apply の形。まずプレビュー、適用されるまで何も書かれない)、そして `moai audit-slot`、`moai audit-prep`、`moai audit-done` がある head 上でのカードの監査スロットを回します — 準備され、一度だけビルドされ、終わったら解放される。

## 監査ゲート

`moai audit-gate` が、PR head が自分の **tier**(その変更パスが要求する監査の深さ。小さな変更は軽い監査で、権限や HOME ファイルのようなパスは全体の監査)に見合う監査を持つかどうかを決めます。`moai/audit` コミットステータスが head に投稿されるのは、`audit-gate` の CI 実行がその同じ head 上で成功し、判定がプルリクエストのどのコミットも書いていないレーンを名指しているときだけです。再実行の代わりに比較するコマンドが 2 つあります。`moai audit-delta` が 2 親のマージをリプレイと比較し、`moai audit-reduce` が候補の独立監査を実行します。

## リリースのまとめとセルフ監査

`moai release-audit-summary` がリリースレンジの判定をひとつのプルリクエストコメントにまとめます。リリース PR の本文は `## Self-Audit` セクションを運びます — すべてのコマンドに終了コード、実行されなかった項目にはその理由 — そして `moai pr-self-audit-check --file BODY.md` が PR の出発前にそのセクションをチェックします。

## 身元のトレーラー

すべてのコミットが身元のトレーラーを運びます。`Moai-Spec: <SPEC-ID>` と `Moai-Session: <session>:<worktree key>`。手で打つことは決してありません。`moai trailers --spec <SPEC-ID>` が書こうとしているコミットのそれらを表示し、`moai trailer-check <base>..HEAD` がトレーラーの欠けた、または形の壊れたコミットを、監査を頼む前に報告します。

## バンドルとリーダーのマージゲート

`moai bundle` が READY head(カードの READY ノートが提出した head)から NeXT-Flow バンドルを組み立てます。リーダーのマージゲートは、ひとつながりのコマンド群です。`moai gate-check` がゲートのすべての規則をチェックし、`moai gate-merge` がゲートを通ったときにプルリクエストをひとつマージし、`moai gate-loop` がリーダーのマージループをひと回走らせ、`moai gate-schedule-plan` が gate-loop のスケジューラエントリをプレビューし、`moai gate-schedule-apply` がプレビューされたエントリを書き、`moai gate-ci-superseded` がキャンセルされた CI プッシュ実行が後の実行に取って代わられたかを答え、`moai gate-candidate-summary` がニーズ記録から候補の実行を判断します。

## READY → 判定 → ランディング

```mermaid
flowchart TD
    ready["READY ノート<br/>head とベースを提出"] --> audit["独立した監査<br/>書いていないセッションが行う"]
    audit --> verdict["判定の記録<br/>pass、fail は 4 つの理由のときだけ"]
    verdict --> land["ランディング<br/>compare-and-swap ひと回"]
    land --> tip["統合ブランチ NeXT<br/>一度だけ動き、カードは閉じる"]
```

ランディングそのものは [カード](/ja/workflow/cards/) ページの最後のステップです。`moai card land <card> --head <40hex> --by leader` が統合ブランチを compare-and-swap ひと回で動かし(コマンドが最後に見た位置をブランチがまだ指しているときにだけ動きます)、同じ呼び出しの中でカードを閉じます。動いたチップへの答えは、ランディングのときに一度だけ返ります — ランダーが自分専用のワークツリーの中で head をチップの上にマージし、そのマージをランディングします。
