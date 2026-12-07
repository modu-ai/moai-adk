---
title: カード
description: ローカルのカード台帳 — ひとつのカード、ひとつのセッション、取り方からランディングまで。
sidebar:
  order: 3
source_blob: "92486cb0778020f43c64bd4f1729c7be8aad3ecc"
---

作業は**カード**として、プロジェクトの**台帳**(`moai card` コマンドが読み書きするローカルな記録)の中で追跡されます。カードの本文、受け入れ基準、ノート、予約がカードの状態です。カードが指す SPEC は設計です。GitHub が運ぶのはリリース、CI、リリースゲートであって、台帳ではありません。そして、ひとつのカードは一度にひとつのセッションが担当します。同じセッションの別のカードが開いている間、フォローアップのスライスを始めることはありません。

## ライフサイクル

```mermaid
flowchart TD
    draft["draft<br/>カードを追加"] --> ready["ready<br/>取れる状態"]
    ready --> active["active<br/>取得済み、予約を保持"]
    active --> review["review<br/>提出済み、独立レビューを待つ"]
    review --> done["done<br/>ランディングして閉じた"]
    review -->|"card reopen"| active
    active -->|"card release"| ready
```

カードを閉じるのはランディングだけです。提出ノートや、カードを返すセッションは、そのセッションの作業を終わらせるだけで、カード自体は終わりません。

## カードを取って保持する

`moai card next` は、いま作業するカードを指します。このセッションがすでに保持しているカードが先で、なければ最初の ready のカードです。`moai card take <card> --scope <p> --worktree <w> --branch <b>` がそれを予約します。**予約**(台帳に記録される、カードに対する保持中の主張)は**世代**(その予約のバージョン番号)を返し、カードの**書き込み範囲**(セッションが変更してよいパス)を保持し、期限が切れうる**リース**のもとで続きます。所有権は予約です。ローカルのファイルやメッセージ、画面に出ているアイドルのウィンドウは所有権ではありません。

すべての書き込みは先にゲートを通ります。セッションが書く前に、`moai card check <card> --generation <g> --path <p>` がそのパスを許可しなければなりません。長い待ちの前には `moai card renew <card> --generation <g> --lease-secs 86400` でリースを更新します(60 秒から 86400 秒)。生きている予約を調整するコマンドがあと 3 つあります。`moai card reopen <card> --generation <g>` はレビュー中のカードを active に戻し、`moai card give-back <card> --generation <g> --path <p>` はカードが不要になった範囲のパスを返し、共有ファイル(複数のカードが欲しがりうる、プロジェクトのプロファイルに載っているファイル)は丸ごとは予約されません。`moai card line-lease` がそのファイルをコマンド 1 回分だけ貸し出し、終わったらすぐに返します。

## ノート、プロトコル行、基準

`moai card note <card> --kind <kind>` は標準入力のテキストをノートとして追加します。kind は `decision`、`report`、`observation`、`comment` のいずれかです。ノートは追加のみで、変更も削除もできず、誰でも追加できるため、決定にはカードを保持していないセッションが答えます。`moai card inbox` は、まだリーダーを待っているレーンのノートを一覧にします。プロトコル行は 3 つあり、形が決まっています。

- `LANE-BLOCKED kind=decision` — レーンが必要とする決定、選択肢、既定値を記録して待ちます。ピアのセッション経由で尋ねることはありません。
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 独立レビューを始める提出です。ノートは通知で、判断するのは台帳です。
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — レーンの完了行で、ノートのあとに一度だけ送ります。

head を返すノート(`LANE-READY-INTEGRATION`、`REPAIRED`、`READY `)は、その head のワークツリーにチェック結果の `target/check-affected-<head12>/summary.txt`(`result=PASS` を含む)があり、本文に `leftovers:` の行がひとつあるときだけ残ります。そうでなければ `moai card note` は拒否し、何も書きません。

基準は、証拠があるときだけ、コマンドで満たしたものにします。`moai card criterion <card> <n> --generation <g> --met --evidence <ref>`。代わりに `--withdraw --reason <text>` で取り下げることもできます。文書やメッセージ、ほかのエージェントの言葉だけでは何も記録されません。

## カードを返す

`moai card submit <card> --generation <g>` がレーンの返却です。予約したワークツリーがきれいで、ブランチの先端にあり、開いた基準が残っていないことを確認します。高速なゲート(`diff_check`、`fmt`、`ops_rustfmt`、`tables`、`trailers`)を走らせ、そのあと同じ head と base で通ったチェックの要約を引用するか、`moai check affected --card` を一度走らせます。その結果から READY ノートを書き(1 行目は `LANE-READY-INTEGRATION <card> head=<40hex>`)、カードをレビューに送り、パスを返します。失敗したステップがあれば、台帳はそのままです。`moai card review <card> --generation <g>` は、その手順なしで取得済みのカードをレビューに送り、`--keep` で指定したパスは残します。

保持者がいなくなった予約はリーダーが片づけます。`moai card release <card> --generation <g> --by leader --reason <what was found>` は期限切れの予約を `released` として終わらせ、カードを ready に戻します。合格の判定があるレビュー中のカードはこれを拒否します。そのカードはランディングすべきだからです。

レビュアーは変更を書いていないセッションです。レビュアーが `moai card verdict` で自分で判定を記録し、リーダーが `moai card land <card> --head <40hex> --by leader` でレビュー済みの head をランディングします。どちらも[レビューとマージ](/ja/workflow/review-and-merge/)にあります。

## 台帳まわり

- `moai ledger-status` は、プロジェクトの台帳があるか、スキーマのバージョン、状態ごとのカード数を表示します。読むだけです。
- `moai ledger-register-plan` はプロジェクトの台帳の作成をプレビューし、`moai ledger-register-apply` はプレビューしたその台帳を作ります。プレビューは何も書かず、apply はプレビューした内容だけを書きます。
- `moai ledger-recover-plan` は、壊れた台帳から読める最良のコピーで新しい台帳を作ることをプレビューし、`moai ledger-recover-apply` はプレビューした修復だけをそのとおり行い、壊れたファイルは別の名前で残します。
- 開いている作業を GitHub の issue で持っていたプロジェクトでは、`moai card-import-plan` がそれを下書きカードにすることをプレビューし、`moai card-import-apply` はプレビューした分だけ取り込みます。取り込み後はローカルの台帳が台帳であり、issue は閉じも変更もされません。`moai card-summary-plan` はカードの元の issue に投稿する要約をプレビューし、`moai card-summary-apply` はそれを一度だけ投稿します。

## 次へ

[リーダーとレーンのセッション](/ja/workflow/team/)は、セッションがカードを分担する仕組みです。[レビューとマージ](/ja/workflow/review-and-merge/)は、提出のあとに続く独立レビューです。
