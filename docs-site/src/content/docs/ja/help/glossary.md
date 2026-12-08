---
title: 用語集
description: MoAI の語彙を、それぞれ 1〜2 行で — 台帳の言葉、フローの言葉、そしてドキュメントサイト自身のビルドに使う道具。
sidebar:
  order: 3
source_blob: "a5a8cf57dc6d29e2531bfeb14ca779cc326f6d5c"
---

以下の用語は、どれもこのガイドのページでの使われ方に合わせて説明しており、各項目は詳しく説明するページにリンクしています。ワークフローの言葉は、説明とともに [仕組み](/ja/concepts/how-it-works/) と [Agentic Git Flow](/ja/concepts/agentic-git-flow/) で最初に登場します。

- **auditor(レビュー担当)** — 変更を書いていないセッション。提出されたそのリビジョンそのものを読み、カードの受け入れ基準に照らして判断し、判定を自分で記録します。作成者が自分の変更をレビューすることはありません。([レビューとマージ](/ja/workflow/review-and-merge/))
- **bundle(バンドル)** — `moai bundle` コマンドが READY head から組み立てる NeXT-Flow バンドル。head を一覧にして判断し、ひとつのブランチにマージします。どの動作もプッシュやプルリクエストの作成はしません。コード側には別の意味の言葉があります。**コンテキストバンドル**は、読み手が何を見たかを証明する、ダイジェスト付きのファイル範囲です。([レビューとマージ](/ja/workflow/review-and-merge/)、[コードのインデックスと検索](/ja/setup/code-map/))
- **card(カード)** — プロジェクトの台帳にある作業単位ひとつ。本文、受け入れ基準、ノート、予約がその状態で、閉じるのはランディングだけです。([カード](/ja/workflow/cards/))
- **compare-and-swap(CAS)** — コマンドが最後に見た位置をブランチがまだ指しているときにだけ、ブランチを動かします。ランディングが統合ブランチを動かす唯一の方法なので、動いたチップが上書きされることはありません。([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **criterion(基準)** — 受け入れを判断する、検証可能な文ひとつ。証跡とコマンドがあるときだけ「達成」と記録し、文書や別のエージェントの言葉だけでは記録しません。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **evidence(証跡)** — 実行したコマンドと、その出力と終了コードを、次に読む人が見つけられる場所に記録したもの。チェックが通過と数えられるのは、そのコマンドが実行され、出力を確認できたときだけです。([仕組み](/ja/concepts/how-it-works/))
- **Expressive Code** — このドキュメントサイトのコードブロックレンダラー。そのプラグインのひとつが、すべてのコードフェンスを macOS のターミナルウィンドウに変えます。([ドキュメント](/ja/workflow/docs/))
- **generation(世代)** — カードの予約が返すバージョン番号。カードへのすべての書き込みは、この番号でゲートされます。コード側では同じ言葉が別の意味で使われます。インデックスの世代は、コードマップの不変なスナップショットひとつです。([カード](/ja/workflow/cards/)、[コードのインデックスと検索](/ja/setup/code-map/))
- **guard(ガード)** — 統合ブランチへの予告のない変更を拒むチェック。git フックがブランチへの書き込みのたびに `moai card guard` を実行します。ゲートを弱めることは、判定が fail になりうる 4 つの理由のひとつです。([Agentic Git Flow](/ja/concepts/agentic-git-flow/)、[レビューとマージ](/ja/workflow/review-and-merge/))
- **HeadVer build** — 開発バージョン `{head}.{yearweek}.0-dev+{build}`。同じ週のリリースは `{head}.{yearweek}.{n}` で、`{n}` は `.0` から始まります。手で決める番号ひとつ(この世代は `4`)、ビルドの ISO 週、そして上がり続けるだけのビルドカウンターからなります。次の番号を渡すのは `moai build-number` です。([インストール](/ja/start/install/))
- **heavy slot(ヘビースロット)** — マシン上のすべてのセッションを通じて、重いジョブを一度にひとつしか実行させない、マシン全体のロック。重いコマンドはこの中で実行します。([チェック](/ja/workflow/verify/))
- **HOLD** — ユーザーにしか下せない決定を待って止まっている状態。カードには、決定とその選択肢と既定案を示す `LANE-BLOCKED kind=decision` ノートとして記録します。([リーダーとレーンのセッション](/ja/workflow/team/))
- **integration branch(統合ブランチ、NeXT)** — 完成したすべての変更が合流する唯一のローカルブランチ。名前はプロジェクトが `.moai/project.yaml` で決め、既定は **NeXT**(New · engineering · eXperience · Together — 人とエージェントが並んでひとつの製品を作る、という意味)です。動かすのはランディングコマンドだけです。([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **landing(ランディング)** — 完成しレビューまで済んだ変更ひとつを、統合ブランチにコマンドで結合すること。compare-and-swap ひと回で行い、同じ呼び出しの中でカードを閉じます。「作業は並行で。ランディングは一度。」([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **landing batch(ランディングバッチ)** — `moai card land-batch` がまとめてランディングする、レビュー済みの head 2〜4 個。それらを結合した結果に広いチェックを 1 回実行し、head ごとに compare-and-swap を 1 回行い、単独で失敗した head は外して残りをランディングします。([レビューとマージ](/ja/workflow/review-and-merge/))
- **lane(レーン)** — 自分のワークツリーの中で、カードをひとつずつ担当するセッション。名前は `agent-<english name>` です。([リーダーとレーンのセッション](/ja/workflow/team/))
- **leader(リーダー)** — プロジェクトに登録された調整ウィンドウ。セッション名は `leader-<project name>`。レーンを監督し、決定を中継し、レビュー済みの head をランディングします。([リーダーとレーンのセッション](/ja/workflow/team/))
- **lease(リース)** — カードの予約が続いている間の、期限付きの保持。失効することがあるので、長い待ちの前に更新します。([カード](/ja/workflow/cards/))
- **ledger(台帳)** — プロジェクトが自分のカードを記録するローカルの記録で、`moai card` コマンドが読み書きします。つまり作業台帳です。GitHub が担うのはリリース、CI、リリースゲートであって、台帳ではありません。([カード](/ja/workflow/cards/))
- **line lease(行リース)** — 共有ファイルの特定の行に対する短いリース。`moai card line-lease`。カードが、自分のスコープに入れられないファイルを書くための方法で、書いたらすぐ返します。([プロジェクトのセットアップ](/ja/workflow/project-setup/))
- **Pele** — このドキュメントサイトが Mermaid フェンスを描くのに使う図の道具。ページを読み込むたびにブラウザーの中で動く Mermaid から SVG へのレンダラーで、ビルド時のファイルなしに、図がライトとダークのテーマに従います。([ドキュメント](/ja/workflow/docs/))
- **READY note(READY ノート)** — レーンの提出シグナル。最初の行は `LANE-READY-INTEGRATION <card> head=<40hex>`。独立したレビューを始める通知であって、台帳の状態 `ready` ではありません。([カード](/ja/workflow/cards/))
- **receipt(チェック結果の記録)** — ステップが実際に行ったことの記録。チェックの実行ではすべてのコマンドとその終了コード、apply では移動または書き込んだすべてのファイルです。revert とレビューが読むのは、記憶ではなくこの記録です。([チェック](/ja/workflow/verify/)、[Claude Code と git の設定](/ja/setup/host-settings/))
- **release branch(リリースブランチ)** — リリースに使う唯一のブランチ形式 `release/v{head}.{yearweek}.{n}`。人が、検証済みのローカルチップから作ります。このブランチのプッシュが CI を実行する唯一の機会で、プルリクエストは `v4` へのリリースのプルリクエスト 1 本だけです。カードごとには作りません。([GitHub](/ja/reference/github/))
- **shared file(共有ファイル)** — 複数のカードが書く必要のあるファイルで、プロジェクトプロファイルに名前が載っています。カードはこれを自分のスコープに入れず、行リースを通してだけ書きます。([プロジェクトのセットアップ](/ja/workflow/project-setup/))
- **SPEC** — ひとつのカードが実装する設計で、`.moai/specs/<SPEC-ID>/spec.md` に書き、受け入れ基準ごとに verify コマンドをひとつ付けます。すべてのカードではなく、リスクのある変更(tier 2)のために書きます。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **staleness(blob ベース)** — 翻訳が英語の原文に対して最新か古いかを判断する方法。時間ではなく、内容の git blob id で判断します。内容が変わるとすべての翻訳が一斉に古くなり、内容を変えない touch では何も古くなりません。([ドキュメント](/ja/workflow/docs/))
- **tier 2** — レビューのフロアリスト(floor list)に入るパスを変える、または削除や、権限・ゲート・HOME の変更を行う変更のリスク区分。ユーザーが承認した SPEC と、フルレビューが必要です。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **trailer(トレーラー)** — コミットメッセージの中の身元の行(`Moai-Spec`、`Moai-Session`)。`moai trailers` が表示し、`moai trailer-check` が検査します。手で入力することはありません。([レビューとマージ](/ja/workflow/review-and-merge/))
- **verdict(判定)** — レビューする側がリビジョンについて記録した判断。pass か fail で、fail にするのは 4 つの理由だけです。基準と異なる振る舞い、データ損失、セキュリティ問題、弱められたゲートです。([レビューとマージ](/ja/workflow/review-and-merge/))
- **worktree(ワークツリー)** — git がメインのチェックアウトとは別に持つ、もうひとつのチェックアウト。すべての変更は、プロジェクトの `.claude/worktrees/` の下にある自分専用のワークツリーで準備します。([Agentic Git Flow](/ja/concepts/agentic-git-flow/)、[ワークツリー](/ja/setup/worktrees/))
- **write scope(書き込み範囲)** — カードの予約が、そのセッションに変更を許可するパス。セッションが書く前に、すべての書き込みが `moai card check` によってこの範囲と照合され、ゲートされます。([カード](/ja/workflow/cards/))
