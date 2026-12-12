---
title: コードインデックスと検索
description: コードマップのインデックスを作り、マップとグラフを読み、検索し、ファイルの範囲をダイジェスト付きでまとめます。
sidebar:
  order: 6
source_blob: "1df2ba7c2a408d6a7215732ff86e4cb12fdbc897"
---

**コードマップ**は、MoAI がプロジェクトのファイルとシンボルについて作ったインデックスです。`index-build` で一度作れば、ここの他のコマンドは読むだけです。マップのほかに、`context-bundle` と `context-verify` がファイルの範囲をダイジェスト付きでまとめ、セッションが読んだ内容の証拠を持ち運べるようにします。パスを受け取る `atlas-tag-scan` を除き、各コマンドはリクエストを標準入力で受け取ります(型付きの JSON リクエストで、形はコマンドごとに 1 つ)。

```mermaid
flowchart TD
    build["index-build<br/>世代をひとつ発行"] --> status["index-query<br/>fresh、stale、partial<br/>または unavailable"]
    build --> atlas["atlas-map、atlas-graph"]
    build --> search["search<br/>パス、シンボル、テキスト"]
    scan["atlas-tag-scan<br/>ファイルやフォルダの<br/>タグマーカーを読む"]
    bundle["context-bundle<br/>ダイジェスト付きの範囲"] --> verify["context-verify<br/>ファイルと照合し直す"]
```

## インデックスを作り、確認する

`moai index-build <project>` は、インデックスの**世代**(マップの不変スナップショットひとつ)を作ります。追跡ファイルをスキャンし、マニフェストディレクトリをステージし、アトミックなポインタ入れ替えで発行します。失敗したビルドは前の世代を残し、結果を partial と記録します。`moai index-query <project>` は読み取り専用の状態確認です。発行された世代を解決して、`fresh`、`stale`、`partial`、`unavailable` のどれかで答え、検出した変更(追加、削除、修正、未追跡の新規ファイル、ブランチの切り替え)を添えます。

## マップを読む

- `moai atlas-map <project>`: 要求したパスやディレクトリ接頭辞について、発行された世代のマップ記録を返します。ファイルノードとタグノード、その `annotated_by` エッジ、カバレッジが欠けている箇所です。読めるインデックス記録がないときは `unavailable` と答えます。
- `moai atlas-graph <project>`: 同じ記録の上を、指定したノード id から決まったホップ数で進む探索です。`unavailable` の答えは同じです。
- `moai atlas-tag-scan <path>`: ファイルやディレクトリの `@MOAI:` と `@MX:` タグマーカーを探すスキャンです。2 つのマーカー名前空間はひとつのノード形式に正規化され、重複は診断され、何も書きません。

## 検索とバンドル

`moai search <project>` は、パス、シンボル、テキストを検索します。まず正確なパスを試し、次に、発行されたインデックス世代への文字通りの一致を試します(発行された世代がなければ追跡ファイルへ)。結果ごとに出典の引用が付きます。この検索はベクトル優先ではありません。埋め込み検索はなく、型付きエッジの段階は unavailable と報告されます。

`moai context-bundle <project>` は、要求されたファイルの範囲を、予算の範囲内でダイジェスト付きにまとめます。バンドルは証拠です。読んだ側がどのファイルのどの範囲を見たかを記録します。`moai context-verify <project>` は、バンドルの範囲をいまのファイルと照合し直します。

## 次に進む先

コードが見つかったあとに変更を検証する方法は[チェック](/ja/workflow/verify/)に、すべてのコマンドはグループ別に[コマンド](/ja/reference/commands/)にあります。
