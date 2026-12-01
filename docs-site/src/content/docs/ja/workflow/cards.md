---
title: カード
description: ローカルのカード台帳 — ひとつのカード、ひとつのセッション、取り方からランディングまで。
sidebar:
  order: 3
source_blob: "51a939979357fffb271743ab8142db783471aec1"
---

作業は**カード**として、プロジェクトの**台帳**(`moai card` コマンドが読み書きするローカルな記録)の中で追跡されます。カードの本文、受け入れ基準、ノート、予約がカードの状態です — それがカードのすべてです。GitHub が運ぶのはリリース、CI、リリースゲートであって、台帳ではありません。そして、ひとつのカードは一度にひとつのセッションが担当します。同じセッションの別のカードが開いている間、フォローアップの切り分けを始めることはありません。

## ライフサイクル

```mermaid
flowchart LR
    draft["draft<br/>本文あり"] --> ready["ready<br/>基準あり"]
    ready --> active["active<br/>取り上げられ、予約を保持"]
    active --> review["review<br/>監査のため提出"]
    review --> done["done<br/>ランディングされ、閉じた"]
```

カードを閉じるのはランディングだけです。提出ノートや、セッションがカードを返すことは、そのカードに対するそのセッションの作業を終わらせるだけです。カードそのものではありません。

## カードを取り、保持する

`moai card next` が、本文と基準の書かれたカードを指名します。`moai card take <card> --scope <p> --worktree <w> --branch <b>` がカードを予約します。**予約**(台帳に保持される、カードに対する確保した権利)は答えとして**世代**(その予約のバージョン番号)を返し、カードの**書き込み範囲**(セッションが変更してよいパス)を保持し、失効しうる**リース**の下で動きます。所有権は予約そのものです — ローカルのファイルでも、メッセージでも、画面上の待機中のウィンドウでもありません。

すべての書き込みの前にゲートがあります。セッションがパスを書く前に `moai card check <card> --generation <g> --path <p>` がそのパスを許さなければなりません。長い待ちの前には、リースを `moai card renew <card> --generation <g> --lease-secs 86400` で更新します。生きている予約を調整するコマンドが 3 つあります。`moai card reopen <card> --generation <g>` はフォローアップのためにカードを再開し、`moai card give-back <card> --path <p>` はカードがもう必要としなくなったスコープのパスを返し、そして共有ファイル — 複数のカードが欲しがるかもしれないもの — はそもそもスコープに入れません。`moai card line-lease` がその特定の行を短い書き込みのために借り、借りたものはすぐ返します。

## ノート、プロトコル行、基準

`moai card note` がカードにノートを追記します。ノートは報告、決定、拒否が住む場所です。3 つのプロトコル行は形が固定されています:

- `LANE-BLOCKED kind=decision` — レーンが必要な決定とその選択肢と既定案を記録して待ちます。ピアのセッションを通して聞くことは決してありません。
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 独立したレビューを開始させる提出です。ノートは通知であり、真実を決めるのは台帳です。
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — レーンの完了行。ノートのあとに一度だけ送られます。

基準が「達成」と記録されるのは証跡があって、コマンドによってだけです。`moai card criterion <card> <n> --generation <g> --met --evidence <ref>`。文書でも、メッセージでも、別のエージェントの口約束でも何も記録されません。

## カードを返す

`moai card submit <card> --generation <g>` がレーンの返却です。予約されたワークツリーがきれいで、ブランチの先端にあり、開いたままの基準がないことを確かめ、速いゲート — 空白、フォーマット、テーブル、トレーラー — を走らせ、`moai check affected --card` を一度実行し、そのレシートから READY ノートを書きます。最初の行は `LANE-READY-INTEGRATION <card> head=<40hex>`。それからカードを review へ送り、パスを返します。`moai card review <card> --generation <g>` は、その機構なしで、取り上げたカードを review へ送ります。`--keep` で名前を付けたパスは手元に残します。保持者がいなくなった予約を片付けるのはリーダーの仕事です。`moai card release <card> --generation <g> --by leader --reason <what was found>` が失効した予約を `released` として終わらせ、カードを ready に戻します — 合格の判定がついた review のカードはこれを拒みます。そのカードはランディングされるべきだからです。

監査者 — 変更を書いていないセッション — は判定を自分で記録します。`moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`(tier の 0 から 2 は、変更されたパスが要求する監査の深さです)。リーダーは監査済みの head を `moai card land <card> --head <40hex> --by leader` でランディングします。統合ブランチの compare-and-swap(コマンドが最後に見た位置をブランチがまだ指しているときにだけ動く)ひと回で、同じ呼び出しの中でカードが閉じます。`moai card land-batch C-n=<head> … --by leader` は、監査済みの head を 2 つから 4 つ、ひとつのバッチでランディングします。

## 台帳のまわり

- `moai ledger-status` がプロジェクトの台帳の状態を表示します。
- `moai ledger-register-plan` がプロジェクトの台帳の登録をプレビューし、`moai ledger-register-apply` がプレビューされたものを作ります — ここでも plan → apply の形です。プレビューは何も書かず、apply はプレビューされたものだけを書きます。
- `moai card-import-plan` がホストの開いている issue をカードとして取り込む様子をプレビューし、`moai card-import-apply` がプレビューされた集合だけを取り込みます。
- `moai card-summary-plan` がカードが自分の issue に投稿するまとめをプレビューし、`moai card-summary-apply` がそれを一度だけ投稿します。
- `moai ledger-recover-plan` が壊れたプロジェクト台帳の復元をプレビューし、`moai ledger-recover-apply` がプレビューされた修復そのものを実行します。
- `moai scope-check` が書き込み範囲をチェックします(`--task` が記録します)。

## 次に読むところ

[リーダーとレーンのセッション](/ja/workflow/team/) はセッションがカードをどう分担するかです。[レビューとマージ](/ja/workflow/review-and-merge/) は提出のあとに続く監査です。
