---
title: 用語集
description: MoAI の語彙を、それぞれ 1〜2 行で。台帳の言葉、フローの言葉、そしてドキュメントサイト自身を作っている道具。
sidebar:
  order: 3
source_blob: "95bff4c8775972ef264bac4a524cf0980d700574"
---

以下の用語は、このガイドのページでの使われ方に沿って説明してあり、各項目はその用語を詳しく説明するページへリンクしています。ワークフローの言葉は、説明とともに [仕組み](/ja/concepts/how-it-works/) と [Agentic Git Flow](/ja/concepts/agentic-git-flow/) で最初に登場します。

- **auditor** — 変更を書いていないセッション。提出されたそのリビジョンそのものを読み、カードの受け入れ基準に照らして判断し、判定を自分で記録します。書いた本人がレビューすることはありません。([レビューとマージ](/ja/workflow/review-and-merge/))
- **bundle** — `moai bundle` コマンドが READY head たちから組み立てる NeXT-Flow バンドル。head を並べて判断し、1 つのブランチへマージします。その動作のどれもプッシュせず、プルリクエストも開きません。コード側には、また別の意味の言葉があります。**context bundle** は、読み手が何を見たかを証明する、digest 付きのファイル範囲です。([レビューとマージ](/ja/workflow/review-and-merge/)、[コードインデックスと検索](/ja/setup/code-map/))
- **card** — プロジェクトの台帳にある作業単位の 1 つ。本文、受け入れ基準、ノート、予約がその状態で、閉じるのはランディングだけです。([カード](/ja/workflow/cards/))
- **compare-and-swap (CAS)** — コマンドが最後に見た位置をブランチがまだ指しているときにしか、ブランチは動きません。ランディングが統合ブランチを動かす唯一の方法なので、動いた先が上書きされることはありません。([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **criterion** — 受け入れを判断する、検証可能な文 1 つ。コマンドによる証拠があって初めて「達成」と記録され、文書や別のエージェントの言葉だけでは決して記録されません。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **evidence** — 実行されたコマンドと、その出力と終了コードを、次に読む人が見つけられる場所に記録したもの。チェックが通ったと数えられるのは、そのコマンドが実行され、その出力が見られたときだけです。([仕組み](/ja/concepts/how-it-works/))
- **Expressive Code** — このドキュメントサイトのコードブロックレンダラー。そのプラグインの 1 つが、すべてのコードフェンスを macOS のターミナルウィンドウに変えます。([ドキュメント](/ja/workflow/docs/))
- **generation** — カードの予約が返すバージョン番号。カードへのすべての書き込みは、この番号でゲートされます。コード側では、同じ言葉が別の意味でも使われます。インデックスの世代は、コードマップの不変なスナップショット 1 つです。([カード](/ja/workflow/cards/)、[コードインデックスと検索](/ja/setup/code-map/))
- **guard** — 統合ブランチへの予告のない変更を拒むチェック。git フックが、ブランチへの書き込みのたびに `moai card guard` を実行します。既定の `enforce` では拒否し、プロジェクトは `moai card guard-mode` で `warn` か `allow` を有効にできます。ゲートを弱めることは、判定が fail になりうる 4 つの原因のうちの 1 つです。([ガードのモード](/ja/setup/host-settings/)、[Agentic Git Flow](/ja/concepts/agentic-git-flow/)、[レビューとマージ](/ja/workflow/review-and-merge/))
- **HeadVer build** — 開発バージョン `{head}.{yearweek}.{serial}-dev+{build}`。手で決める番号 1 つ(この世代は `4`)、ビルドの ISO 週、その週の次のリリース番号(`{serial}`、まだなければ 0)、そして上がるだけのビルドカウンターからなります。同じ週のリリースは `{head}.{yearweek}.{n}` で、`{n}` は `.0` から始まります。次の番号を配るのは `moai build-number` です。([インストール](/ja/start/install/))
- **heavy slot** — 重いコマンドがその中で実行される、マシン全体のスロット。マシンの auto 上限が、全セッションを通じて同時にいくつ実行できるかを決め、いちばん上のスロットはランディングチェック用に取っておかれます。([チェック](/ja/workflow/verify/))
- **HOLD** — ユーザーにしか下せない決定を待って止まっている状態。決定と、その選択肢と既定を名指す `LANE-BLOCKED kind=decision` ノートとしてカードに記録します。([リーダーとレーンのセッション](/ja/workflow/team/))
- **integration branch (NeXT)** — 完成したすべての変更が合流する唯一のローカルブランチ。名前はプロジェクトが `.moai/project.yaml` で決め、既定は **NeXT**(New · engineering · eXperience · Together — 人とエージェントが並んで 1 つの製品を作る、という意味)です。既定の `enforce` では、動かすのはランディングコマンドだけです。([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **landing** — 完成してレビューまで済んだ変更 1 つを、コマンドで統合ブランチへ結合すること。compare-and-swap の 1 回で行われ、同じ呼び出しの中でカードが閉じます。「作業は並行で。ランディングは一度。」([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **landing batch** — `moai card land-batch` がまとめてランディングする、レビュー済みの head 2〜4 個。結合した結果に対する広いチェックが 1 回走り、head ごとに compare-and-swap が 1 回ずつ行われ、単独で失敗した head は外されて、残りがランディングされます。([レビューとマージ](/ja/workflow/review-and-merge/))
- **lane** — 自分のワークツリーで、一度に 1 枚のカードを担当するセッション。名前は `agent-<english name>` です。([リーダーとレーンのセッション](/ja/workflow/team/))
- **leader** — プロジェクトに登録された調整ウィンドウ。セッション名は `leader-<project name>` です。レーンを監督し、決定を中継し、レビュー済みの head をランディングします。([リーダーとレーンのセッション](/ja/workflow/team/))
- **lease** — カードの予約が走っている、時間で区切られた保持。失効することがあり、長い待ちの前に更新されます。([カード](/ja/workflow/cards/))
- **ledger** — プロジェクトが自分のカードを記録するローカルの台帳。`moai card` コマンドが読み書きします。作業台帳です。GitHub が運ぶのはリリースと CI とリリースゲートであって、これではありません。([カード](/ja/workflow/cards/))
- **line lease** — 共有ファイルの特定の行への短いリース。`moai card line-lease`。カードがスコープに持てないかもしれないファイルを書くための方法で、リースは書いたすぐあとに返します。([プロジェクトのセットアップ](/ja/workflow/project-setup/))
- **Pele** — このドキュメントサイトが Mermaid フェンスを描くのに使う図のツール。ページが読み込まれるたびにブラウザーの中で動く、Mermaid から SVG へのレンダラーです。ビルド時にファイルを作らないので、図はライトとダークのテーマに従います。([ドキュメント](/ja/workflow/docs/))
- **READY note** — レーンの提出シグナル。最初の行は `LANE-READY-INTEGRATION <card> head=<40hex>` です。独立したレビューを始める通知であって、台帳の状態 `ready` ではありません。([カード](/ja/workflow/cards/))
- **receipt** — あるステップが実際に何をしたかを書き残した記録。チェックの実行ならすべてのコマンドとその終了コード、apply なら移動または公開したすべてのファイルです。revert とレビューが読むのは記憶ではなく、この記録です。([チェック](/ja/workflow/verify/)、[Claude Code と git の設定](/ja/setup/host-settings/))
- **release branch** — リリースが使う唯一のブランチ形式 `release/v{head}.{yearweek}.{n}`。人が、検証済みのローカル tip から作ります。そのプッシュだけが CI の実行で、`v4` 向けのリリースプルリクエストが 1 本開かれます。カードごとのプルリクエストはありません。([GitHub](/ja/reference/github/))
- **shared file** — 複数のカードが書く必要のあるかもしれないファイル。プロジェクトプロファイルに名前が載るもの。カードはそれを自分のスコープに入れず、ラインリースを通してだけ書きます。([プロジェクトのセットアップ](/ja/workflow/project-setup/))
- **SPEC** — カード 1 枚が実装する設計。`.moai/specs/<SPEC-ID>/spec.md` に書かれ、受け入れ基準ごとに verify コマンドを 1 つ持ちます。すべてのカードではなく、リスクの高い変更(tier 2)のために書かれます。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **staleness (blob-based)** — 翻訳を英語の元と比べて最新と見るか古いと見るかを判断する仕組み。時間ではなく、内容の git blob id で判断します。内容が変わればすべての翻訳が一斉に古くなり、内容を変えない touch は何も古くしません。([ドキュメント](/ja/workflow/docs/))
- **tier 2** — レビューの floor list にあるパスに触れる変更、または削除や、権限・ゲート・HOME を変える変更のリスク区分。ユーザーが承認した SPEC とフルレビューを受けます。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **trailer** — コミットメッセージの中の身元を示す行(`Moai-Spec`、`Moai-Session`)。`moai trailers` が出力し、`moai trailer-check` が検査します。手で打つことはありません。([レビューとマージ](/ja/workflow/review-and-merge/))
- **verdict** — レビューする側がリビジョンについて記録した判断。pass または fail で、fail になるのは 4 つの原因だけです。基準と違う動作、データ損失、セキュリティ問題、弱められたゲート。([レビューとマージ](/ja/workflow/review-and-merge/))
- **worktree** — git がメインのチェックアウトのそばに持つ、別のチェックアウト。すべての変更はそれぞれのワークツリーで準備され、プロジェクトの `.claude/worktrees/` の下に置かれます。([Agentic Git Flow](/ja/concepts/agentic-git-flow/)、[ワークツリー](/ja/setup/worktrees/))
- **write scope** — カードの予約がそのセッションに変更を許すパス。セッションが書く前に、すべての書き込みが `moai card check` でこの範囲に対してゲートされます。([カード](/ja/workflow/cards/))
