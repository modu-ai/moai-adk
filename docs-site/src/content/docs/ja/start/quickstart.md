---
title: クイックスタート
description: 新規インストールから最初の変更のランディングまで — セッションを始め、カードを一周し、どのアップデートコマンドが何に触れるかを区別します。
sidebar:
  order: 0
source_blob: "80d1bd42fe40da4d5c3fba06dfb6e07dad85410e"
---

新規インストールから最初の変更がランディングされるまで:セッションを始め、ひとつの変更をカードで一周し、どのアップデートコマンドが何に触れるかを区別します。

このページの前に必要なものは 2 つです:

- バイナリのインストール — [インストール](/ja/start/install/) を参照。
- プロジェクトのセットアップ — `/moai project` を実行します。手順は [初回実行](/ja/start/first-run/) にあります。

<!-- @cc:later: ランチャーオプションの表はインストール済みビルド 4.2650.0-dev+116 と一致します。より新しいビルドがオプションを変えるか、セッション名の短いオプションを追加したら、そのビルドの `moai cc --help` から表を更新します -->

## ランチャーオプション

プロジェクトフォルダーで `moai cc` を実行します(z.ai GLM のセッションなら `moai glm`):役割のないセッションがひとつ始まります。ランチャーが受け付けるオプション:

| オプション | 説明 |
| --- | --- |
| `-l, --leader` | 調整ウィンドウを始めます:セッション `leader-<project name>`、権限バイパス、最初の入力 `/moai leader` |
| `-a, --agent` | レーンを始めます:空いている `agent-<english name>` から無作為に選んだセッション、権限バイパス、最初の入力 `/moai agent` |
| `--name <NAME>` | セッション名(役割フラグと一緒に付けると、この名前が自動で付く名前の代わりになります) |
| `--model <MODEL>` | メインモデル(既定は `opus`。Claude Code 2.1.354 以降では `claude-opus-5-6`、`claude-sonnet-5-6` も選べます) |
| `--effort <EFFORT>` | Effort(既定は `cc` と `glm` ともに `medium`) |
| `--key <NAME>` | この起動だけ、指定した名前の glm キーを使います(ボールトから読み込み、決して表示しません) |
| `--advisor [<MODEL>]` | Claude ホストのアドバイザーモデル(値を省略したときの既定は `opus`)。使用クレジットに課金されることがあります |
| `--permissions` | 権限プロンプトを残します(これがないと `cc` は auto モードで、`glm` はバイパスで始まります) |
| `-r, --resume [<ID>]` | id か名前でセッションを続けます。値なしの `-r` はホストの選択画面を開きます。`-a` と一緒のときは、値がそのレーンの `agent-` 名でない限り `--name` を付けます |
| `-c, --continue` | カレントフォルダーで最も新しい会話を続けます |
| `--dry-run` | ホストを始める代わりに、起動が実行するコマンドを JSON で表示します |

## カードを一周する

ひとつの変更は、add からランディングされたコミットまで、ひとつのカードを通って進みます。まず `/moai project` を実行します — プロファイルを作り、台帳を登録します。そのあと、プロジェクトで:

この一周は、カードのフロー NeXT-Flow を前提とします。`moai card submit` は統合ブランチをプロファイルの `work_flow` から読むため、別のフローが設定されているとカードの引き渡しを拒否します。`/moai project` が git ワークフローを尋ねたら NeXT-Flow（複数の AI エージェントが同時に作業するときの流れ）を選び、すでに設定済みのプロファイルは `.moai/project.yaml` の `work_flow.flow` を `next-flow` に変更します。

```sh
moai card add --title "Add a greeting module" --ac "The module prints a greeting" --scope src/
moai card ready C-1
moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change
moai card check C-1 --generation 1 --path src/greeting.rs
# ファイルを編集し、ブランチ上でコミットします
moai card criterion C-1 1 --generation 1 --met --evidence "test run"
moai card submit C-1 --generation 1
# リスクの高い変更は独立レビューが判定し、リーダーがランディングします
```

[カード](/ja/workflow/cards/) が、これらのコマンドの間にあるカードの状態を説明します。

## ひとりのときとチームのとき

上の一周が NeXT-Flow で、分離された並行エージェントセッションのための開発者ひとりのフローです。チームはその上で作業します。

| 層 | 作業 | 共有するもの |
| --- | --- | --- |
| 個人: NeXT-Flow | カード、ワークツリー、ローカル統合ブランチへのランディング | カード台帳は共有しない |
| チーム: GitHub Flow または git-flow | そのブランチから `main` へのプルリクエスト、人によるレビュー、マージ | SPEC、コード、プルリクエストのレビュー |

カード台帳は共有しません。git-flow を使うチームはチームの統合ブランチへプルリクエストを開きます。開くには、既定でオフの `remote_copy` 設定が必要です。[Agentic Git Flow](/ja/concepts/agentic-git-flow/) を参照してください。

## アップデートとプロジェクト

MoAI を最新に保つコマンドは 3 つあり、触れる層が違います:

| コマンド | 実行する場所 | 触れるもの | 実行するタイミング |
| --- | --- | --- | --- |
| `moai update` | ターミナル | ユーザー層:インストール済みのスキルとエージェント、HOME の下のグローバル指示ファイル。いまの `moai` バイナリに付いてきたパッケージから更新します | 新しいマシン、または新しいリリースをインストールした後 |
| `/moai project` | セッションの中 | このプロジェクトの事実:インタビューが `.moai/project.yaml` と `CLAUDE.md` の管理セクションに記録します | プロジェクトごとに 1 回、プロジェクトのツールが変わったらもう 1 回 |
| `/moai update` | セッションの中 | このプロジェクトの MoAI 管理ファイルと設定、前世代の状態があればそれも | 新しいバージョンの後、`/moai project` をすでに実行したプロジェクトで |

`moai update` は `moai` バイナリをダウンロードしません。新しいリリースに上げるには、[インストールスクリプト](/ja/start/install/)をもう一度実行してから `moai update` を実行します。

何が変わって何が残るか:自分で書いたファイルとプロジェクト自身のデータはそのままです。すべての書き込みはプレビューを見せ、あなたの確認を経てから適用され、復元もあります。

## 次に進む先

- [インストール](/ja/start/install/) — バイナリと Claude Code をマシンに用意する方法
- [MoAI の仕組み](/ja/concepts/how-it-works/) — この後のドキュメントが使う語彙
- [カード](/ja/workflow/cards/) — カードの状態と全体の流れ
