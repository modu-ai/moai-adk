---
title: リーダーとレーンのセッション
description: 調整ウィンドウ、そのカードを担当するレーン、そしてその間で交わされるメッセージ。
sidebar:
  order: 4
source_blob: "b34d54d39426eaf592d262994ff615191375f326"
---

MoAI はプロジェクトの作業を 2 つのセッション役割に分けます。**リーダー** — プロジェクトに登録された調整ウィンドウで、セッション名は `leader-<project name>` — はレーンを監督し、決定を中継し、監査済みの head をランディングします。自分の判断で新しい仕事を生み出すことはありません。**レーン** — `agent-<english name>` という名前のセッション — はカードをそれぞれひとつずつ担当し、自分専用のワークツリー(git がメインのチェックアウトのそばに置いてくれる別のチェックアウト)の中で作業します。ひとつの変更の作成者、監査者、ランダーは常に 3 つの別々のセッションです。

## セッションを始める

`moai cc -l` が調整ウィンドウを始めます。`moai cc -a` がレーンを始めます。名前は、このマシンの他のセッションがまだ持っていないものから選ばれます(`moai session-register --names` がリーダーセッションの名前のもとになったプロジェクト名を表示します)。`moai glm -l` と `moai glm -a` は GLM 上で同じことをします。ふつうのセッションは `/moai leader` か `/moai agent` と打って役割に入ります — これらはモードを設定するものであり、指示のテキストは取りません。作業は常にクロスセッションのメッセージとして届き、同じ行には来ません。

何も保存されておらず、フラグもないときの既定値:ふつうの起動と `-l` はモデル `opus` で effort `medium` です。`-a` のレーンは自分の既定値を保ちます — `cc` では `claude-sonnet-5-5` で `high`、`glm` では `glm-5.3-flash` で `max`。`--model` と `--effort`、そして `moai update` が保存した選択は、これらすべてより優先されます。

## メッセージの表

フローのすべてのステップはクロスセッションのメッセージで運ばれます。メッセージは 1 行で、頭は `<KIND> <card> <state> head=<10 characters>`。それに続けて、受け手が必要とするものを会話の言語で書きます。コマンド、パス、カードの id、プロトコル行はそのままです。

| メッセージ | From → To | Head |
| --- | --- | --- |
| ディスパッチ | leader → lane | `DISPATCH <card> ready head=<integration tip>`、スコープを添えて。指示はメッセージの中に |
| 質問 | lane → leader | `QUESTION <card> blocked head=<its head>`。同じテキストが `LANE-BLOCKED kind=decision` ノートになる |
| 答え | leader → lane | `ANSWER <card> <state> head=<its head>`。決定はカード上のノートに |
| 監査依頼 | leader → auditor | `AUDIT-REQUEST <card> ready head=<head to audit>`。上限と引用すべきレシートを添えて |
| 判定 | auditor → leader | `VERDICT <card> <pass or fail> head=<audited head>`。`moai card verdict` で記録する |
| 修正依頼 | leader → author | `REPAIR <card> fail head=<audited head>`。発見はカード上のノートに |
| ランディングの通知 | leader → lanes concerned | `LANDED <card> landed head=<landed head>`。`moai card land` の答えのあとで |
| 完了 | lane → leader | `LANE-DONE <card> <state> head=<its head> (<name>)`。ノートのあとに、一度だけ |
| 次のカード | leader → lane | ふたたび `DISPATCH`。台帳が前のカードを done か released と示した同じラウンドで |

メッセージは通知であり、**台帳が記録**です。受け手は動く前に台帳を読み、台帳が裏付けないメッセージは何も始めません。ひとつのイベントにメッセージひとつ。リトライのループはありません。

## ひとつのカードを、メッセージごとに

```mermaid
flowchart TD
    s1["1 · リーダー → レーン<br/>DISPATCH card ready head=tip、スコープを添えて"]
    s2["2 · レーン<br/>自分のワークツリーで実装と検証"]
    s3["3 · レーン → リーダー<br/>LANE-READY-INTEGRATION ノート、そのあと LANE-DONE"]
    s4["4 · リーダー → 監査レーン<br/>AUDIT-REQUEST card ready head=submitted head"]
    s5["5 · 監査レーン → リーダー<br/>VERDICT card pass head=audited head"]
    s6["6 · リーダー<br/>moai card land が統合ブランチを動かす"]
    s7["7 · リーダー → レーン<br/>LANDED card landed head=landed head"]
    s8["8 · リーダー → レーン<br/>DISPATCH で次のカード、同じラウンド"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## 決定

ユーザーしか答えられない質問に当たったレーンは、自分のカードに `LANE-BLOCKED kind=decision` ノートをひとつ書きます — 決定と、その選択肢と、既定案 — そして待ちます。ピアのセッションを通して聞くことは決してなく、ピアは許可を与えられません。リーダー側では、`moai decision-due` がバンドルの未回答の決定を並べ替えてどれも無視されないようにし、`moai decision-file-check` がひとつの決定バンドルファイルをチェックし、`moai decision-append` がユーザーの決定ログに行を加え、`moai decision-record` がひとつの決定記録を実行に追記します。答えはカード上のノートとして返ります。

## ディスパッチと永続メッセージ

ディスパッチには自分のライフサイクルがあります。`moai dispatch-record` がディスパッチのリビジョンを記録し、`moai dispatch-ack` が受け手の確認と決定を記録し、`moai dispatch-start` が受け入れられたディスパッチが始まったことを記録し、`moai dispatch-check` がディスパッチのリビジョンと遅れた確認をチェックします。読み逃されても生き残らなければならないメッセージは永続です。`moai message-record` がひとつ公開し、`moai message-ack` が受け手の確認を公開し、`moai message-reconcile` がローカルのメッセージをリモートと突き合わせます。

## ゴール

`moai goal-show` がこのクローンの常設ゴールを表示します。`moai goal-plan` がその変更をプレビューし、`moai goal-apply` がプレビューされたものを書きます。`moai goal-block` が状態からゴールの貼り付けブロックを組み立てます。

## レーンの補助コマンド

- `moai lane-next` がレーンの次のタスクを見つけます。
- `moai lane-run` がレーンを連続で、またはカードひとつずつで走らせます。選択は一度だけ尋ねられます — `/moai project` によって、または人が窓にいるときにレーン開始時に — そしてプロファイルに保存されます。`moai lane-run set nonstop|single [--lane <name>]` がもう聞かずに変え、`moai lane-run show [--lane <name>]` が有効な選択とその理由を報告します。連続モードでは、`moai lane-run prompt --lane <name>` がホストの自分のペースで回る `/loop` 用のプロンプトを表示します。ループは開始から 30 日で期限を迎え、resume しても戻りません。`CLAUDE_CODE_DISABLE_CRON=1` がカードひとつずつに強制し、`show` がそのことを答えます。`moai lane-run goal --card <name>` がひとつのカードの `/goal` 条件を表示します。`/goal` を打つのはユーザー自身です。
- `moai lane-loop-line` がレーンをそのホストで起こすための行を表示します。
- `moai lane-status` が指定したレーンのステータス表を表示し、`moai lane-screen` がレーンの画面を状態として読み、`moai lane-send` は画面が許すときにレーンの端末へテキストを送ります。セッションのクリアと画面の読み取りは、レーン端末の管理者の領分のままです。
- `moai lane-safe-to-reset` がレーンのセッションをクリアして安全かをチェックし、`moai lane-handoff-check` がワークツリーを離れて安全かをチェックします。
- `moai lane-limit-resume` が GLM の使用上限で止まったレーンを報告します。
- `moai lane-resume-note` がカードの再開ノートを書き、`moai lane-resume-check` がそれをコメントから読み返します。`moai lane-duty-line` がリーダーがレーンに打つ行を表示し、`moai lane-stop-hook` が削除されたレーンの Stop フックに答え、`moai lane-env` がレーンの cargo フォルダを表示し、`moai host-wake` がホストアダプタを通して一度だけ起こします。

## リーダーの補助コマンドとフローの健康

`moai leader` が調整ウィンドウが読むものを読み、`moai leader-tick` が監督のひとティックを実行し、`moai leader-round` がリーダーのレーンごとの行動リストを組み立て、`moai leader-pulse` が周期的なラウンド指示を表示し、`moai leader-run` がプロジェクトの監督リースを取り、終え、読みます。フロー自身の健康は測られます。推測ではありません。`moai flow-measure` がカードフローの各ステージにかかった時間を報告し、`moai flow-wip-check` が開いているプルリクエストを WIP キャップ(同時に進めてよい数の上限)と比べます。

## 次に読むところ

[カード](/ja/workflow/cards/) はディスパッチが引き渡すものです。[レビューとマージ](/ja/workflow/review-and-merge/) は、レーンが提出したあとにリーダーが回す監査のラウンドです。
