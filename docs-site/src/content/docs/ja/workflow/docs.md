---
title: ドキュメント
description: SPEC ごとのユーザー向け文書を集めてガイドに統合し、翻訳を原文と同期させます。
sidebar:
  order: 7
source_blob: "1348c70bfad1e87696f13dcfd761e38a3d9463f9"
---

新しい SPEC はどれも、ユーザーに向いた `## Docs` セクションを運びます。プロジェクトの読者のために書かれた、この変更が自分にとって何を意味するかを語るテキストです。ドキュメントのコマンド群が、そのテキストを SPEC からガイドへ運び、翻訳が英語の原文に忠実であり続けることを保ちます。

## SPEC からガイドへ

```mermaid
flowchart TD
    spec["すべての SPEC が<br/>ユーザー向け Docs セクションを運ぶ"] --> inbox["docs-inbox がそれを<br/>docs/guide/_inbox に書く"]
    inbox --> status["docs-status が受信箱の項目と<br/>まだ統合されていない SPEC 文書を一覧"]
    status --> guide["ガイドのページは sources に<br/>取り込んだ SPEC id を書く"]
    collect["docs-collect が<br/>SPEC ごとのユーザー文書を表示"] --> guide
```

- `moai docs-inbox` が SPEC の Docs セクションを `docs/guide/_inbox/<SPEC id>.md` に書きます。まだどのガイドページにも取り込まれていないユーザーテキストの仮置き場です。
- `moai docs-status` が受信箱の項目と、まだガイドにない SPEC 文書を一覧表示します。統合されたページは `sources:` に取り込んだ SPEC id を運びます — フロントマター(ファイルの先頭のメタデータブロック)の中のリストです。だから「統合済み」は、ページ自身が主張する事実であり、記憶ではありません。
- `moai docs-collect` が、ガイドを書く人のために各 SPEC のユーザー文書を表示します。すべてのブロックに SPEC id、タイトル、ステータス、そして現在地が付きます — `folded`(ページが `sources:` で名指している)、`inbox`、またはまだ `spec` のまま。`moai docs-collect --spec <id>` は出力をひとつの SPEC に絞ります。読み取り専用で、何も書きません。

## 翻訳の同期

`moai docs-sync` は読み取り専用で、問題を 4 種類 — **missing**、**stale**、**unstamped**、**orphaned** の翻訳 — として、英語の原文に照らして報告します。4 つのプロジェクト README(`README.md`、`README.ko.md`、`README.ja.md`、`README.zh.md`)が同じセクション構成を保つことも確かめます。問題がひとつでもあれば、レポートは終了コード 1 で失敗します。

鮮度の規則は内容ベースであって、時間ベースではありません。翻訳が「現行」と数えられるのは、英語ページの現在の git blob id から作られたときです — 内容の id であり、行末を LF に正規化してから比べます。だから内容を変えない単なる touch は何も古くせず、内容の変更はすべての翻訳を一斉に古くします。

`moai docs-stamp` がその id を記録します。翻訳のもとになった英語ページの git blob id である `source_blob` を、翻訳のフロントマターに書き込みます。一度の呼び出しで 1 ページだけを記録します。そして、この組の中で何かを書く唯一のコマンドです — `docs-sync` が報告し、`docs-stamp` が記録を直します。

## サイト

ドキュメントサイトは `docs-site/` にあります。Starlight サイト(ドキュメントサイトのフレームワーク)で、英語のページがルートにあり、`ko`、`ja`、`zh` がそれぞれの言語パスの下にあります。いま読んでいるページも、その英語のソースページのひとつの翻訳です。翻訳は上のループで同期され続けます。

## 次に読むところ

[Spec と TDD](/ja/workflow/spec-and-tdd/) が `## Docs` セクションが SPEC のどこに置かれるかを示し、[プロジェクトのセットアップ](/ja/workflow/project-setup/) が、この作業のまわりで書かれるカードとノートの言語を記録します。
