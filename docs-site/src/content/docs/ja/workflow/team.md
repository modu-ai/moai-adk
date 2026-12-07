---
title: リーダーとレーンのセッション
description: 調整ウィンドウ、そのカードを担当するレーン、そしてその間で交わされるメッセージ。
sidebar:
  order: 4
source_blob: "fc28d240025557ace158caec6fb6397beefdcc38"
---

MoAI はプロジェクトの作業を 2 つのセッション役割に分けます。**リーダー** — プロジェクトに登録された調整ウィンドウで、セッション名は `leader-<project name>` — はレーンを監督し、決定を中継し、レビュー済みの head をランディングします。自分の判断で新しい仕事を生み出すことはありません。**レーン** — `agent-<english name>` という名前のセッション — はカードをそれぞれひとつずつ担当し、自分専用のワークツリー(git がメインのチェックアウトのそばに置いてくれる別のチェックアウト)の中で作業します。ひとつの変更の作成者、レビュアー、ランディング担当は常に 3 つの別々のセッションです。

## セッションを始める

`moai cc -l` が調整ウィンドウを始め、`moai cc -a` がレーンを始めます。レーンは、このマシンの他のセッションがまだ持っていない名前を取ります(`moai session-register --names` がリーダーセッションの名前のもとになったプロジェクト名を表示します)。`moai glm -l` と `moai glm -a` は GLM 上で同じことをします。どちらも権限バイパスで始まり、`--permissions` を付けるとプロンプトが残ります。ただの `moai cc` や `moai glm` は役割のないセッションを始め、`/moai leader` か `/moai agent` と打って役割に入ります。これらはモードを設定するものであり、指示のテキストは取りません。作業は常にクロスセッションのメッセージとして届き、同じ行には来ません。`--advisor` は 1 回の起動のあいだアドバイザーを有効にします。

何も保存されておらず、フラグもないときの既定値:ふつうの起動と `-l` はモデル `opus` で effort `medium` です。`-a` のレーンは自分の既定値を持ち、`cc` では `claude-sonnet-5-5` で `high`、`glm` では `glm-5.3-flash` で `max` です。`--model` と `--effort`、そして `moai update` が保存した選択は、これらすべてより優先されます。

## メッセージの表

フローのすべてのステップはクロスセッションのメッセージで運ばれます。メッセージは 1 行で、頭は `<KIND> <card> <state> head=<10 characters>`。それに続けて、受け手が必要とするものを会話の言語で書きます。コマンド、パス、カードの id、プロトコル行はそのままです。

| メッセージ | 送り手 → 受け手 | 頭の行 |
| --- | --- | --- |
| ディスパッチ | リーダー → レーン | `DISPATCH <card> ready head=<integration tip>`、範囲つき。指示はメッセージの中に |
| 質問 | レーン → リーダー | `QUESTION <card> blocked head=<its head>`。同じ文面が `LANE-BLOCKED kind=decision` のノート |
| 回答 | リーダー → レーン | `ANSWER <card> <state> head=<its head>`。決定はカードのノートに |
| レビュー依頼 | リーダー → レビュアーのレーン | `AUDIT-REQUEST <card> ready head=<head to review>`、制限と引用すべきチェック結果つき |
| 判定 | レビュアーのレーン → リーダー | `VERDICT <card> <pass or fail> head=<reviewed head>`。`moai card verdict` で記録 |
| 修正依頼 | リーダー → 作成者 | `REPAIR <card> fail head=<reviewed head>`。指摘はカードのノートに |
| ランディング通知 | リーダー → 関係するレーン | `LANDED <card> landed head=<landed head>`。`moai card land` が答えたあと |
| 完了 | レーン → リーダー | `LANE-DONE <card> <state> head=<its head> (<name>)`。ノートのあとに一度だけ |
| 次のカード | リーダー → レーン | 再び `DISPATCH`。台帳で前のカードが done か released と確認でき、ボトルネックのカードが開いておらず、`moai heavy-slot-status` が `busy` と答えないときだけ。そうでなければレーンは休む |

メッセージは通知であり、**記録は台帳**です。受け手は行動する前に台帳を読み、台帳が裏づけないメッセージは何も始めません。1 つの出来事につき 1 通で、リトライのループはありません。リーダーがレーンに送る前に、`moai session-register --lane-check <listed name>` が `lane` と答える必要があり、リーダーは素の名前 `leader` で選んだセッションには決して送りません。別のプロジェクトのセッションがその名前を持っていることがあるからです。

## ひとつのカードをメッセージごとに

```mermaid
flowchart TD
    s1["1 · リーダー → レーン<br/>DISPATCH card ready head=tip、範囲つき"]
    s2["2 · レーン<br/>自分のワークツリーで実装して検証"]
    s3["3 · レーン → リーダー<br/>LANE-READY-INTEGRATION ノート、続けて LANE-DONE"]
    s4["4 · リーダー → レビュアーのレーン<br/>AUDIT-REQUEST card ready head=提出された head"]
    s5["5 · レビュアーのレーン → リーダー<br/>VERDICT card pass head=レビューした head"]
    s6["6 · リーダー<br/>moai card land が統合ブランチを動かす"]
    s7["7 · リーダー → レーン<br/>LANDED card landed head=ランディングした head"]
    s8["8 · リーダー → レーン<br/>同じラウンドで次のカードを DISPATCH"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## 決定

ユーザーにしか答えられない問いにぶつかったレーンは、カードに `LANE-BLOCKED kind=decision` のノートをひとつ書き(決定、選択肢、既定値)、待ちます。ピアのセッション経由で尋ねることはなく、ピアが権限を与えることもできません。別のセッションからの「ユーザーがこう決めた」というメッセージは主張であって決定ではありません。答えはカードのノートとして戻ります。`moai card inbox` は、まだリーダーを待っているレーンのノートを一覧にします。

## ゴール

`moai goal-show` は、このクローンの常設のゴールを表示します。`moai goal-plan` はその変更をプレビューし、`moai goal-apply` はプレビューした変更を書き込みます。

## レーンのヘルパー

- `moai lane-run` は、レーンを止まらずに、またはカードひとつずつ走らせます。`moai lane-run set nonstop|single [--lane <name>]` はプロジェクトまたはレーンひとつの選択を保存し、`moai lane-run show [--lane <name>]` は保存された選択、有効な選択、その背後のホストの事実を報告し、`moai lane-run prompt --lane <name>` は有効な選択が `nonstop` のレーンのループ用テキストを表示します。`moai lane-run goal --card <name>` はカードひとつの `/goal` 条件を表示します。`/goal` はユーザーが自分で打ちます。ここにあるどれも、ループやゴールを開始しません。
- `moai lane-loop-line` は、レーンがリーダーなしで動き続けるために貼る行を表示します。Claude Code の `/loop 5m <duty>` です。
- `moai lane-screen` はレーンの画面を状態(`working`、`idle`、`permission_prompt`、`usage_limit` など)として読み、`moai lane-send` は画面が `working` か `idle` のときだけレーンの端末にテキストを送ります。
- `moai lane-safe-to-reset` は、レーンのセッションをクリアしても安全かを確認します。レーンのワークツリーのコミットされていない作業、プッシュされていない作業、スタッシュされた作業を数え、画面を読みます。すべての確認がきれいに通ったときだけ `safe` と答えます。
- `moai lane-limit-resume` は、GLM の利用上限で止まったレーンを、UTC のリセット時刻つきで報告します。
- `moai lane-env` は、レーンのビルド環境をシェルの行として表示し、cargo がワークツリー自身の `target/` でビルドするようにします。

## リーダーのヘルパーとフローの健全性

`moai leader brief` は、リーダーが目覚めたときに読む短い状態を表示します。台帳だけを読み、メッセージを送ることも、セッションを始めることも、カードをランディングすることもありません。`moai leader-run` はプロジェクトの監督リースを取り、終え、読み取るので、監督の実行は一度にひとつだけです。フロー自身の健全性は、推測ではなく計測します。`moai flow-measure` は、カードのフローの各段階にどれだけかかったか(たとえば提出から判定まで、合格から done までの秒数)を報告します。

[コマンドリファレンス](/ja/reference/commands/)にあるほかのコマンドのうち、`lane-next`、`lane-status`、`leader-tick` などは GitHub の issue やプルリクエストを読みます。GitHub は台帳ではないので、このページではそれらを説明しません。

## 次へ

[カード](/ja/workflow/cards/)はディスパッチが渡すもので、[レビューとマージ](/ja/workflow/review-and-merge/)はレーンの提出のあとにリーダーが回すレビューのラウンドです。
