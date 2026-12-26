---
title: セッション
description: moai cc と moai glm でセッションを始める方法、リーダーとレーンの役割、ランチャーの既定値、使用上限。
sidebar:
  order: 1
source_blob: "9f5649237068bf7fef646f83bdd2d2f3cfb10dc0"
---

MoAI は、計画 → 実装 → 実際の検証 → リスクの高い変更は別セッションによる独立レビュー → ランディングという流れを、Claude Code の中でひとつにまとめます。**セッション**とは、プロジェクトフォルダでの Claude Code の会話ひとつです。`moai cc` で始められ、`moai glm` は z.ai GLM 上で始めます(同じ Claude Code を GLM に向けたもの)。GLM には環境変数か moai のボールトにキーが必要です([キーとモデル](/ja/setup/keys-and-models/)参照)。セッションは 2 つの役割のどちらかを担います。**リーダー**は監督し、中継し、ランディングし、**レーン**は自分のワークツリーでカードを 1 枚担当します。レビューを経る変更では、作成者・レビュアー・ランディング担当が 3 つの別々のセッションです。

## 役割に入る 2 つの方法

```mermaid
flowchart TB
    plain["moai cc または moai glm<br/>役割のない通常のセッション"] --> inside["その中で /moai leader<br/>または /moai agent を入力"]
    inside --> role["役割が決まる。<br/>仕事はメッセージとして届く"]
    launch["起動時に役割を指定:<br/>moai cc -l、moai cc -a、<br/>moai glm -l、moai glm -a"] --> role
```

セッションは役割なしで始まります。役割に入る方法は 2 つあります。

- **通常のセッションの中で。** `/moai leader` または `/moai agent` をメッセージとして入力します。モードを設定するだけで指示のテキストは受け取らず、仕事はそのあとセッション間メッセージとして届きます([リーダーとレーンのセッション](/ja/workflow/team/)参照)。
- **起動時に。** `moai cc -l` は調整ウィンドウを、`moai cc -a` はレーンを始めます(`moai glm` も同じ)。役割付きの起動はセッションに名前を付け、`--permissions` がなければ権限バイパス(`--dangerously-skip-permissions`)で始め、ホストに最初の入力を渡します。`-l` には `/moai leader`、`-a` には `/moai agent` です。

通常の起動は最初のプロンプトの引数を追加で受け付けますが、いま対応するホストはありません。役割付きの起動は最初の入力をホストへ自分で渡すので、両方は組み合わせられません。

## ランチャーの既定値

何も保存されておらず、`--model` も `--effort` も指定しないときの既定値です。

| 起動 | モデル | Effort |
| --- | --- | --- |
| `cc` または `glm`、通常または `-l` 付き | `opus` | `medium` |
| `cc` に `-a` | `claude-sonnet-5-5` | `high` |
| `glm` に `-a` | `glm-5.3-flash` | `max` |

GLM では別名 `opus` と `fable` は `glm-5.4[1m]` を、`sonnet` と `haiku` は `glm-5.3-flash` を指します。z.ai は `medium` の推論 effort を受け付けて `high` として実行します(z.ai のドキュメントによる「Auto-converted」)ので、本当に軽い実行にしたいときは `--effort low` を渡してください。明示的なフラグは表に勝ち、`moai update` が保存した選択も表に勝ち、フラグは保存された選択に勝ちます。`moai cc -a --dry-run` は、起動が実行するコマンドを JSON で表示します。ホストは始めません(`--dry-run`、別名 `--print-command`)。

`claude-opus-5-6` と `claude-sonnet-5-6` もモデルとして選べます。`--model` で渡すか、`moai update` で選びます。Claude Code 2.1.354 以降が必要で、上の既定値は変わりません。

## そのほかの起動オプション

- `--name <NAME>`: セッション名です。既定はなし。`-l` は `leader-<project name>` と名付け、`-a` は空いている `agent-<english name>` を無作為に 1 つ取り、ランチャーの一覧の名前がこのマシンで 1 つも空いていないときだけ `agent-<english name>-2` のような番号(2 から 9)付きの名前を取り、それもすべて使えないときにだけ拒否します。役割フラグと一緒に明示した `--name` はそれらの名前に代わり、同じ方法でこのマシンに保持されます。
- `--permissions`: 権限プロンプトを残します。権限フラグは渡さず、ホストは自分の設定が選ぶモードで始まります。付けないときは、通常の起動は各ホストのモードで始まります。`cc` は auto モード、`glm` はバイパスです。役割付きの起動(`-l`、`-a`)はバイパスで始まります。ユーザー設定 `launcher.role_access` が、通常の起動に `auto`、`full`、`prompt` のいずれかを設定します(`moai update` が端末で `auto` か `full` を一度だけ尋ねます)。`moai glm` は auto モードを使わないため、保存された `auto` はそこではバイパスになり、役割付きの起動(`-l`、`-a`)はこの値を無視します。
- `--advisor [<MODEL>]`: 難しい推論のための 2 つ目のモデル。Claude ホスト用で、`fable`、`opus`、`sonnet` または完全な `claude-*` の id を指定し、省略時は `opus` です。既定はなし(`-a` 付きも同じ)。設定 `launcher.advisor` で有効になり、`--no-advisor` がそれに勝ります。使用クレジットに課金されることがあります。
- `--alias-model`(glm のみ): 4 つのモデル別名(`opus`、`sonnet`、`haiku`、`fable`)をすべてこの起動のモデルに合わせます。`model: opus` を宣言するサブエージェントも、レーンと同じモデルで実行されます。モデルは `--model` で、なければ保存された launcher モデル、それもなければロール既定のモデルです。`moai cc` は拒否します。`moai update` が毎回尋ねて設定 `launcher.glm_alias_model` に保存し、設定がなければ既定の表がそのまま使われます。
- `-r`、`--resume [<id>]`: id または名前でセッションを続けます。値なしの `-r` はホストの選択画面を開きます。`-c`、`--continue` はこのフォルダで最も新しい会話を続けます。両方一緒は拒否されます。レーンは自分の会話を `moai glm -a -r agent-ruth` で再開します。レーンの名前でない値、および `-a` 付きの値なし `-r` や `-c` は、繰り返すべき正確なコマンドを示して拒否されます。リーダーは `moai cc -l -r <id>` で再開します。
- `--key <NAME>`: この起動を、名前付きのその glm キーだけで実行します。ローテーションの順番記録はそのまま残り、次の通常の起動は止まったところから選び続けます。429 で止まったレーンが別のキーで再開するときの方法です。`moai glm -a -r agent-<name> --key <other key>` は同じ会話を新しいキーで続けます。コードの意味は[キーとモデル](/ja/setup/keys-and-models/)で説明しています。
- 再開したセッションに `/moai agent` や `/moai leader` を送り直すことはありません。会話がすでに役割を持っているからです。モード、effort、アドバイザー、キーヘルパーは新しい起動と同じように選ばれ、`--dry-run` は再開のコマンドも表示します。

## セッション名とレジストリ

名前はマシン全体で保持されます。HOME レベルのロックにより、このマシンのどのセッションも持っていない名前が、全プロジェクトをまたいで保証されます。`-l` や `-a` のセッションを始めると名前を取り、通常の `--name` セッションも同じ方法で名前を保持します。ロックの裏にあるコマンドは次のとおりです。

- `moai session-register --names`: 読み取り専用。ランチャーが使うプロジェクト名、リーダーのセッション名、このプロジェクトのエージェント名の接頭辞を表示します。
- `moai session-register --name agent-<name> .`: このセッションをレーン名でクローンのレジストリに登録します。生きている別のセッションが持つ名前は拒否されます。エントリには 4 時間のリースが付きます。取るときと起こすときに毎回更新し(このコマンドの最初の応答の `--instance` を使う)、レーンが終わったら `--release` で名前を返し、更新のたびに `--mode leader|agent` でモードを記録します。
- `moai session-register --show --name agent-<name> .`: 現在の保持者、リースの終わり、ホストのセッションを表示します。空いていれば `free`。`--list` はすべてのエントリを一覧します。
- `moai session-register --lane-check <name>`: 読み取り専用。その名前がこのクローンのレーンかどうかを答えます。リーダーはレーンにメッセージを送る前に実行します。
- `moai session-register --await-rename .`: ホストのセッション一覧でこのセッションの名前が `agent-` で始まるまで待ち、`agent` モードで登録します。`/moai agent` がこのコマンドを起動するので、`/rename` のあとに追加で入力する必要はありません。待ち時間(`--wait-secs`、既定 14400 秒)が過ぎるかセッションがなくなると `no_rename` を返し、何も書き込みません。
- `moai session-current`: このセッション自身のホストセッション id を表示し、なければ `null` を表示します。

`moai session` は互換性のために残してある旧ランチャーです。Claude 専用で `--name` が必須、`--role leader|agent`(既定 `agent`)と同じモデル、effort、アドバイザーのフラグを受け付けます。`cc` と `glm` を使ってください。

## 使用上限

`moai usage-limit ~` は使用上限までの近さを報告します。`ok`、`near`(使用ウィンドウのひとつが 90% 以上)、`reached`、`unknown` のいずれかで、`near` と `reached` には `renew_until`(リセット時刻 + 15 分)が付きます。Claude Code のステータスラインがキャッシュに保つ記録を読みます。コマンドの `TMPDIR` がステータスラインのものと一致するときだけ動き、何も書き込みません。GLM の使用上限で止まったレーンは `moai lane-limit-resume` が報告します([リーダーとレーンのセッション](/ja/workflow/team/)参照)。

## 次に進む先

[初回実行](/ja/start/first-run/)は最初のセッションの順番、[リーダーとレーンのセッション](/ja/workflow/team/)は 2 つの役割が毎日行うこと、[キーとモデル](/ja/setup/keys-and-models/)は GLM のキーの入手先です。
