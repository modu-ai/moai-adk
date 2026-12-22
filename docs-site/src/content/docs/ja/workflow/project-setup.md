---
title: プロジェクト設定
description: moai cc と /moai project で始める — MoAI はすべての書き込みを見せてから、見たプレビューだけを適用します。
sidebar:
  order: 1
source_blob: "90967d74724b93e561cc9c4fbc50b7c9a0e44e9c"
---

MoAI は、計画 → 実装 → 本物の検証 → 独立レビュー(リスクの高い変更) → ランディングを、Claude Code の中のひとつの流れにまとめます。プロジェクトを設定すると、その流れが自分のプロジェクトでどう回るかが記録されます: **プロジェクトプロファイル**（`.moai/project.yaml`、プロジェクトルートのファイル）1 つと、そこから作られる生成ファイル群 — `CLAUDE.md` の管理セクション、プロジェクトのエージェントとスキルファイル — が書かれます。プロジェクトを普段の言葉で説明すると、MoAI がプロファイルを提案し、何が書かれるかを正確に確認するまで何も書きません。始め方は、プロジェクトフォルダーで `moai cc`（または `moai glm`）を実行して `/moai project` と入力することです。

## plan → apply：書く前に読む

書き込みコマンドはすべて plan/apply のペアで来ます。**plan** はプロジェクトを読んでプレビューを出力するだけで、何も書きません。**apply** はそのプレビューそのものだけを書き、`--plan-digest`（適用を許すプレビューの digest）がなければ実行を拒みます — 書かれるのは見たものそのままです。ペアに 3 つ目のコマンドがある場合、**revert** が apply を元に戻します。プロファイルならこうです: `moai project-detect <project>` が事実を読んで何も書かず、`moai project-plan <project>` が提案するプロファイルをプレビューし、その間のインタビューに答えると、`moai project-apply` が plan の digest とともにだけ書きます。

## プロファイルが記録するもの

プロファイルは YAML ファイル 1 つで、検出とインタビューが確認したことを記録します:

- `tools` — インタビューが確認した言語とツールの事実。
- `work_flow` — プロジェクトが回す作業フロー。**統合ブランチ**（終わった変更がすべて合流するローカルブランチ、既定値 `NeXT`）を含みます。
- `shared_files` — 複数のカードが書きたがるかもしれないファイル。カードの write scope には入れず、**ラインリース**（ファイルの特定行への短い貸借、`moai card line-lease`）でのみ書きます（[Cards](/ja/workflow/cards/) 参照）。
- `forbidden_paths` — セッションのツールが触れてはいけないパスのパターン（次の節）。

## forbidden_paths

`forbidden_paths` は `patterns` と `mode` を持つ任意のトップレベルキーです:

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

パターンはパスセグメントの glob です: `/` がなければどの深さでも 1 セグメントに、`/` があればその連続セグメント列に一致し、`*` と `?` は 1 セグメントの中だけを動きます。Claude Code の PreToolUse フックが、ツールが実行される前にこのリストを読みます。`Read`・`Grep`・`Glob` の呼び出しはパスフィールドで、シェルコマンドは split されたすべてのコマンドのすべての単語とリダイレクト先で — `sh -c`・`eval`・コマンド置換の後ろまで含めて — 捕らえ、`find`・`du`・再帰 `ls` といった探索コマンドは開始パスで判断します。このキーを持つプロファイルを読む古い moai は、それを無視します。

![forbidden_paths の glob パターンがパスセグメントに一致する仕組みと、observe・enforce の 2 分岐](../../../../assets/c-forbidden-paths.png)

*パターンが一致する場所と、2 つのモード。*

`mode` が、捕らえた呼び出しの行き先を決めます。**observe**（モードを書かなかったときの値でもあります）は呼び出しを通し、フックの observe ログに `would_block` の 1 行を残して、遮る前にノイズを測れるようにします。**enforce** は発見クラスの名前だけを述べ、コマンド・パス・パターンの 1 バイトも載せない固定理由で呼び出しを拒みます。

- フックセットの最初のインストールは `hooks-plan` → `hooks-apply` のペアです — plan がセットをプレビューし、apply が書きます。`moai update` はインストール済みのセットを更新するだけで、ないところにフックをインストールしません。このキーより前にインストールしたセットを持つプロジェクトは、フックが `Read`・`Grep`・`Glob` まで見るように、同じ方法で設定を書き直す必要があります。

## プロジェクトの更新

MoAI は動き、プロジェクトに適用されたファイルは、更新を適用してはじめて一緒に動きます。`moai project-update-plan` が更新全体を 1 画面でプレビューします — すべてのファイル、すべての選択。今答えたくない選択は `moai project-update-decline` で後回しにして後で聞き直せ、`moai project-update-keep` は保留したステップのファイルを保持して印を消します。`moai project-update-leftovers-apply` は前の世代が残した残り物をバックアップへ移し、`moai project-update-leftovers-revert` は戻します。apply は **generation manifest**（MoAI の apply ステップが所有するファイルの記録）も整えます: ファイルがもう存在せず、どの plan も触れない管理エントリは manifest から外れ、ファイル自体は作りも消しもしません。

manifest は、プロジェクトを最後に適用したビルドも記録します。そのビルドが今インストールされている moai より古いなら、2 か所が教えてくれます: セッション開始文がユーザーに `/moai update` の実行を頼み、ステータスラインの MoAI 項目が実行中のビルドの後ろに `(🙏 /moai update)` を付けます。更新を適用し直すと現在のビルドが記録され、2 つの通知は消えます。

## 言語と生成ファイル

- `moai language-setup` が項目ごとに書き込み言語を選び、`moai language-set` が会話言語を HOME に記録します。以後、カード・ノート・会話は選んだ言語に従い、コマンド・パス・コードはそのままです。
- `moai agents-plan` が CLAUDE.md 管理セクションをプレビューし、`moai agents-apply` が書きます — プロファイルから作り直される、プロジェクトの `CLAUDE.md` 末尾のチーム規則セクションです。
- `moai generation-plan` がプロジェクトの生成エージェント・スキルファイルをプレビューし、`moai generation-apply` がプレビューしたものを書きます。
- `moai work-flow-plan` は読み取り専用です: 統合ブランチの質問の根拠を出力し、答えが推測ではなくリポジトリから出るようにします。

## 次は

日々の使い方は、ほかの workflow ページにあります: ローカルカード台帳は [Cards](/ja/workflow/cards/)、変更の検証は [Checks](/ja/workflow/verify/)、SPEC がプロジェクト文書に果たすべきことは [Documentation](/ja/workflow/docs/) です。
