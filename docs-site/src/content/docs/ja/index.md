---
title: Claude Code 向けエージェンティック開発キット (Agentic Development Kit)
description: "Rust で書かれたオープンソースのエージェンティック開発キット(Agentic Development Kit)。Claude Code の中で、SPEC 駆動のワークフローひとつで計画からランディングまで進め、別セッションによる独立コードレビューと変更ごとの git worktree を備えます。"
sidebar:
  order: 1
hero:
  tagline: 計画からランディングまでひとつのワークフロー、すべてのステップに記録された証跡。
  actions:
    - text: インストール
      link: /ja/start/install/
    - text: MoAI-ADK の仕組み
      link: /ja/concepts/how-it-works/
      variant: secondary
source_blob: "10e322f47a9628bb1ab54c49ba3ac2b8c7d6db86"
---

![MoAI-ADK（Agentic Development Kit）: 夕暮れの海岸に立つモアイ像のピクセルアート](../../../assets/moai-adk-og.jpg)

MoAI-ADK は、共有の `moai` スキルひとつを通して、Claude Code の中で **計画 → 実装 → 実際の検証 → 独立レビュー(リスクの高い変更) → ランディング** をひとつのワークフローとして動かします。名前は 모두의AI(「すべての人の AI」)に由来します。セッションは並行して作業し、それでも各変更は正確に一度しかランディングしません(NeXT-Flow: **Work in parallel. Land once.**)。すべてのステップは記録された証跡を残します。実行されたコマンドと、その出力と、終了コードです。

## 得られるもの

- **リクエストごとにひとつのワークフロー。** `/moai <request>` を自分の言葉で入力します。MoAI が合うルートを選んで実行します。
- **ローカルの作業台帳。** すべての変更は、受け入れ基準の付いたカードひとつです。カードの状態はセッションをまたいで失われません。
- **変更ごとにひとつのワークツリー。** 変更が互いを上書きすることはありません。リスクの高い変更は、書いていないセッションが通してから初めてランディングします。

## 試してみる

1. バイナリを手に入れます。インストーラーを実行します — macOS/Linux では `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`、Windows PowerShell では `irm https://adk.mo.ai.kr/install.ps1 | iex`。詳細とオプションは[インストール](/ja/start/install/)のページにあります。
2. `moai update` を実行します — `moai` スキルとベースエージェントを自分の Claude Code にインストールします。
3. プロジェクトフォルダーで `moai cc` を実行して、セッションを始めます。
4. `/moai project` を入力して、プロジェクトをセットアップします。
5. `/moai <request>` を入力します — 最初のリクエストを、自分の言葉で。

## なぜ守りが崩れないのか

すべての変更は、それを判定する受け入れ基準の付いたカードを受け取ります。すべてのステップは記録された証跡で終わります。リスクの高い変更は、ランディングの前に、書いていないセッションが正確にそのリビジョンをレビューします。そしてランディングひとつが、その変更を統合ブランチに合流させます — 口約束だけでマージされるものはありません。

## 誰のためのもの

Claude Code で — または同じランチャーを通る z.ai GLM で — ソフトウェアをビルドし、すべての変更に検証の記録を残し、リスクの高い変更には独立レビューを付けたい開発者とチームのためのものです。z.ai GLM を使う場合、セットアップは [キーとモデル](/ja/setup/keys-and-models/) にあります。

## ひとりのときとチームのとき

NeXT-Flow は、分離された並行エージェントセッションのための開発者ひとりのフローで、チームはその上で作業します。

| 層 | 作業 | 共有するもの |
| --- | --- | --- |
| 個人: NeXT-Flow | カード、ワークツリー、ローカル統合ブランチへのランディング | カード台帳は共有しない |
| チーム: GitHub Flow または git-flow | そのブランチから `main` へのプルリクエスト、人によるレビュー、マージ | SPEC、コード、プルリクエストのレビュー |

カード台帳は共有しません。git-flow を使うチームはチームの統合ブランチへプルリクエストを開きます。開くには、既定でオフの `remote_copy` 設定が必要です。[Agentic Git Flow](/ja/concepts/agentic-git-flow/) を参照してください。

## 次に進む

- [インストール](/ja/start/install/) — `moai` バイナリをマシンに用意し、インストールを確認します。
- [MoAI の仕組み](/ja/concepts/how-it-works/) — `/moai` のルート、ベースエージェント、そしてカード・SPEC・証跡の関係。
- [Agentic Git Flow](/ja/concepts/agentic-git-flow/) — 「並行して作業し、ランディングは一度」の背後にあるブランチ、ワークツリー、ランディング、リリース。
