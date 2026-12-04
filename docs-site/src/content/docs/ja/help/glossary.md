---
title: 用語集
description: MoAI の語彙を、それぞれ 1〜2 行で — 台帳の言葉、フローの言葉、そしてドキュメントサイト自身がビルドに使う道具。
sidebar:
  order: 3
source_blob: "81f3c291b20f281c72aa8e27d6dd690d92dd7694"
---

以下のどの用語も、このガイドのページで使われているのと同じやり方で注釈が付いており、各項目は詳しく説明するページにリンクします。ワークフローの言葉は、注釈とともに [仕組み](/ja/concepts/how-it-works/) と [Agentic Git Flow](/ja/concepts/agentic-git-flow/) で最初に現れます。

- **auditor(監査者)** — 変更を書いていないセッション。提出されたそのリビジョンそのものを読み、カードの受け入れ基準に照らして判断し、判定を自分で記録します。作成者が監査することは決してありません。([レビューとマージ](/ja/workflow/review-and-merge/))
- **bundle(バンドル)** — `moai bundle` コマンドが READY head から組み立てる NeXT-Flow バンドル。ひとつのランディングラウンドが対象とする、提出済み head の集合です。コード側ではまた別の言葉になります。**コンテキストバンドル**。読み手が何を見たかを証明する、ダイジェスト付きのファイル範囲です。([レビューとマージ](/ja/workflow/review-and-merge/)、[コードのインデックスと検索](/ja/setup/code-map/))
- **card(カード)** — プロジェクトの台帳の中の作業単位ひとつ。本文、受け入れ基準、ノート、予約がその状態で、閉じるのはランディングだけです。([カード](/ja/workflow/cards/))
- **compare-and-swap(CAS)** — コマンドが最後に見た位置をブランチがまだ指しているときにだけ動く。ランディングが統合ブランチを動かす唯一の方法なので、動いたチップが上書きされることは決してありません。([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **criterion(基準)** — 受け入れを判断される、検証可能な文ひとつ。証跡があって、コマンドによってだけ「達成」と記録され、文書や別のエージェントの口約束では決して記録されません。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **evidence(証跡)** — 実行されたコマンドと、その出力と終了コードを、次に読む人が見つけられる場所に記録したもの。チェックが通過と数えられるのは、そのコマンドが実行され、その出力が見えたときだけです。([仕組み](/ja/concepts/how-it-works/))
- **Expressive Code** — このドキュメントサイトのコードブロックレンダラー。そのプラグインが、すべてのコードフェンスを macOS のターミナル窓に変えます。([ドキュメント](/ja/workflow/docs/))
- **generation(世代)** — カードの予約が答えるバージョン番号。カード上のすべての書き込みはこれでゲートされます。同じ言葉がコード側では別の意味になります。インデックスの世代。コードマップの不変なスナップショットひとつです。([カード](/ja/workflow/cards/)、[コードのインデックスと検索](/ja/setup/code-map/))
- **guard(ガード)** — 統合ブランチへの宣言されていない変更を拒むチェック。git フックがブランチのすべての書き込みに `moai card guard` を実行します。ガードを弱めることは、判定が fail になりうる 4 つの理由のひとつです。([Agentic Git Flow](/ja/concepts/agentic-git-flow/)、[レビューとマージ](/ja/workflow/review-and-merge/))
- **HeadVer build** — 開発バージョン `{head}.{yearweek}.{build}`。手で打つ番号ひとつ、ビルドの ISO 週、そして上がり続けるだけのビルドカウンター。次の番号を配るのは `moai build-number` です。([インストール](/ja/start/install/))
- **heavy slot(ヘビースロット)** — マシン上のすべてのセッションを通じて、重いジョブを一度にひとつしか走らせないマシン全体のロック。重いコマンドはその中で走ります。([チェック](/ja/workflow/verify/))
- **HOLD** — ユーザーしか下せない決定を待つ止まった状態。カード上には、決定とその選択肢と既定案を名指す `LANE-BLOCKED kind=decision` ノートとして記録されます。([リーダーとレーンのセッション](/ja/workflow/team/))
- **integration branch(統合ブランチ、NeXT)** — 完成したすべての変更が合流する唯一のブランチ。名前は **NeXT**。New · engineering · eXperience · Together — 人とエージェントが並んでひとつの製品を作る。動かすのはランディングコマンドだけです。([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **landing(ランディング)** — 完成し監査まで済んだ変更ひとつを、統合ブランチにコマンドで結合すること。compare-and-swap ひと回で、同じ呼び出しの中でカードが閉じます。「作業は並行で。ランディングは一度。」([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **landing engine(ランディングエンジン)** — `moai card land` コマンドそのものを、ひとつの役割として数えたもの。ひとつの変更の作成者、監査者、ランダーは 3 つの別々のセッションです。([Agentic Git Flow](/ja/concepts/agentic-git-flow/))
- **lane(レーン)** — 自分のワークツリーの中でカードをひとつずつ担当するセッションで、`agent-<english name>` と名付けられます。([リーダーとレーンのセッション](/ja/workflow/team/))
- **leader(リーダー)** — プロジェクトに登録された調整ウィンドウ。セッション名は `leader-<project name>`。レーンを監督し、決定を中継し、監査済みの head をランディングします。([リーダーとレーンのセッション](/ja/workflow/team/))
- **lease(リース)** — カードの予約が走る、時間で区切られた保持。失効しうるので、長い待ちの前に更新します。([カード](/ja/workflow/cards/))
- **ledger(台帳)** — プロジェクトのカードのローカル記録で、`moai card` コマンドが読み書きします — 作業台帳です。GitHub が運ぶのはリリース、CI、リリースゲートであって、これではありません。([カード](/ja/workflow/cards/))
- **line lease(行リース)** — 共有ファイルの特定の行に対する短いリース。`moai card line-lease`。カードが、自分のスコープに含まれていないかもしれないファイルを書くための方法で、借りたらすぐ返します。([プロジェクトのセットアップ](/ja/workflow/project-setup/))
- **Pele** — このドキュメントサイトが Mermaid フェンスを描くのに使う図の道具。ページが読み込まれるたびにブラウザの中で走る Mermaid から SVG へのレンダラーで、図はビルド時のファイルなしでライトとダークのテーマに従います。([ドキュメント](/ja/workflow/docs/))
- **READY note(READY ノート)** — レーンの提出シグナル。最初の行は `LANE-READY-INTEGRATION <card> head=<40hex>`。独立したレビューを始める通知であって、台帳の状態 `ready` ではありません。([カード](/ja/workflow/cards/))
- **receipt(レシート)** — ステップが実際にしたことを記録したもの。チェックの実行ではすべてのコマンドに終了コード、apply では動かされた、または公開されたすべてのファイル。revert と監査が読むのはレシートであって、記憶ではありません。([チェック](/ja/workflow/verify/)、[Claude Code と git の設定](/ja/setup/host-settings/))
- **shared file(共有ファイル)** — 複数のカードが書きたがるかもしれないファイルで、プロジェクトプロファイルに名指されます。カードはこれを自分のスコープに入れず、行リースを通してだけ書きます。([プロジェクトのセットアップ](/ja/workflow/project-setup/))
- **SPEC** — ひとつのカードが実装する設計で、`.moai/specs/<SPEC-ID>/spec.md` に書かれます。受け入れ基準ひとつごとに verify コマンドが付きます。書かれるのはリスクのある変更(tier 2)のためで、すべてのカードのためではありません。([SPEC と TDD](/ja/workflow/spec-and-tdd/))
- **staleness(blob ベース)** — 翻訳が英語の原文に対して現行か古いかを判断するやり方。時間ではなく、内容の git blob id によって。内容の変更はすべての翻訳を一斉に古くし、内容を変えない単なる touch は何も古くしません。([ドキュメント](/ja/workflow/docs/))
- **trailer(トレーラー)** — コミットメッセージの中の身元の行(`Moai-Spec`、`Moai-Session`)。`moai trailers` が表示し、`moai trailer-check` が確かめます。手で打つことは決してありません。([レビューとマージ](/ja/workflow/review-and-merge/))
- **verdict(判定)** — 監査者がリビジョンについて記録した判断。pass、または fail。fail の理由は 4 つだけです — 基準と異なる振る舞い、データ損失、セキュリティ問題、弱められたガード。([レビューとマージ](/ja/workflow/review-and-merge/))
- **worktree(ワークツリー)** — git がメインのチェックアウトのそばに置いてくれる別のチェックアウト。すべての変更はプロジェクトの `.claude/worktrees/` の下の、自分専用のものの中で準備されます。([Agentic Git Flow](/ja/concepts/agentic-git-flow/)、[ワークツリー](/ja/setup/worktrees/))
- **write scope(書き込み範囲)** — カードの予約がそのセッションに変更を許すパス。セッションが書く前に、すべての書き込みが `moai card check` によってこの範囲に対してゲートされます。([カード](/ja/workflow/cards/))
