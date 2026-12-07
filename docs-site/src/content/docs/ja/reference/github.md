---
title: GitHub
description: moai コマンドが GitHub 上で行うこと。テンプレート、CI ワークフローファイル、ラベル、リリースのプルリクエストとその audit ステータス、Issue のクレーム。GitHub が運ぶのはリリース、CI、リリースゲートで、作業台帳はローカルにあります。
sidebar:
  order: 1
source_blob: "4c6c9cfb48344622a740cfd041e8e79217d54526"
---

MoAI の中での GitHub の役割は狭いものです。リリース、CI、リリースゲートを運びます。GitHub は作業台帳ではありません。作業台帳はプロジェクトのローカルなカード台帳です([カード](/ja/workflow/cards/) 参照)。カードの本文、基準、ノート、予約がそのカードの状態で、レーンは `moai card take` でカードを取ります。

このリポジトリでは、実際のリリースだけが GitHub に届きます。人が、検証済みのローカルの先端から作ったブランチ `release/v{head}.{yearweek}.{n}` を 1 つプッシュします。そのプッシュが唯一の CI 実行です。リリースのプルリクエストが 1 つ `v4` に向かいます。それは `audit-gate` と `check-guard` の 2 つのチェックを開始し、コミットを 1 つも書いていないセッションによる独立したレビューを受けます。プルリクエストはカードごと、レーンごとには出さず、統合ブランチへのプッシュは GitHub で何も実行しません。

したがって、このページのコマンドが扱うプルリクエストは、リリースのプルリクエストです。

このページのコマンドはほとんどすべて、読み取り専用か、プレビュー付きの書き込みです。読み取りは GET だけを使います。書き込みは plan → apply の組として出るか(**plan** がプレビューを表示して何も書かず、**apply** がプレビューされた集合そのものを、プレビューのダイジェストがあるときにだけ書きます)、送られる前に意図として記録されます。

## テンプレート、CI ファイル、ラベル

これらのコマンドは、プロジェクトのファイルとラベルを書きます。

- `moai github-plan <PROJECT>` がプロジェクトの GitHub テンプレートを、標準入力の型のついたリクエストから(`github_issues` が選択式です)プレビューします。`moai github-apply` がプレビューされたテンプレートを plan ダイジェストで書きます。
- `moai project-ci-plan <PROJECT>` が MoAI がプロジェクトに生成する CI ワークフローファイルをプレビューします。プロジェクトプロファイルに保存された答えと宣言されたチェックから各ファイルを計画し、ディスク上のファイルと記録された基線と比べます。結果は created、merged、unchanged、または保持される conflict のどれかです。月次のコスト見積りと plan ダイジェストも表示します。以前の apply が書いたのに、答えがもう作らないファイルは stale として示され、そのパスが `remove` にあり、それ以降変わっていないときにだけ取り除かれます。`moai project-ci-apply` がプレビューを書きます。
- `moai labels-plan <PROJECT>` が `.github/moai/labels.yml` からプロジェクトの GitHub ラベルの同期をプレビューします。GET だけで読み、ラベルを削除することはありません。`moai labels-apply` がプレビューを適用します。`moai labels-check --repo <OWNER/REPO> <PROJECT>` は、そのファイルが宣言する軸のルール(`type:*` がちょうど 1 つ、`priority:*` がちょうど 1 つ、`area:*` が 1 つか 2 つ、リストにないものや廃止されたものがない)を破っている、開いている Issue を報告します。

## リリースのプルリクエストと audit ステータス

- `moai audit-gate` は、同じ名前の CI ジョブが下す判定です。プルリクエストの判定コメントを読み、`pass`、`fail`、`missing` を表示します。同じレビュアーによる後の PASS がない、投稿済みの FAIL は、どのティアでも `fail` です。ティア 1 と 2 での `missing` は、まさにこの head に対する PASS がないという意味です。PASS は `Moai-Session:` の作成者ではないレビュアーのレーンが投稿したものでなければなりません。メンバーのコメントだけが数えられます。`--pr` を付けると GitHub からプルリクエストを読みます(GET のみ)。何も投稿しません。
- `moai release-audit-summary <PROJECT>` は、ローカルの git 履歴と台帳を読み、`audit-gate` が読むコメントを 1 つ表示します。`base..head` の first-parent コミットごとに 1 行で、古いものから並びます。各行には、そのコミットが閉じたカードの判定(`PASS`)、後のランディングが取り込んだコミット(`ABS`)、通った判定がないすべてのコミット(`NONE`、`FAIL`)が載ります。既定の実行は表示するだけです。`--post` はコメントを 1 回だけ送り、`--pr`、`--repo`、同じ実行の `plan_digest`、`--permission-reference` がそろっているときだけ動きます。
- `moai forge-audit-status` は、正確な SHA に `moai/audit` コミットステータスを投稿します。このリポジトリでは、`audit-gate` ジョブがゲートの判定からそのステータスを自分で投稿します。通れば success、そうでなければ failure です。

## カードと Issue

- `moai card-import-plan --from <FROM> --repo <REPO> <PROJECT>` は、ホストのプロジェクトの開いている issue をローカル台帳のカードにする操作をプレビューします。GET リクエストだけを送り、何も書きません。`moai card-import-apply` は、ホストが今返す issue がプレビューの `plan_digest` と同じままのときだけ、それらを draft のカードとして書きます。予約されるものも、ホスト上で閉じられたり変更されたりする issue もありません。
- `moai card-summary-plan --card <CARD> --to <TO> <PROJECT>` は、カードがその issue かプルリクエストに投稿する正確なテキストを、`plan_digest` と一緒に示します。ローカル台帳だけを読みます。`moai card-summary-apply` はそのテキストを 1 回だけ投稿します。メンバーのコメントがすでにそのカードのマーカーを持っていれば、何も投稿せず `already_posted` と答えます。これらのコマンドのうちホストに書き込むのは、これだけです。

## Issue のクレームと Issue のキュー

これらのコマンドは GitHub の Issue とそのコメントを扱います。MoAI 自身の流れでは、作業の予約には使いません。カードは `moai card take` で予約します。

- `moai claim-acquire <PROJECT>` は、Issue に 1 つのクレームコメントを付けて作業をクレームし、記録します。`moai claim-verify <PROJECT>` は、コミットやプッシュの前にクレームを再検証します。フラグ(`--issue N --comment ID --lane NAME`)で使うか、`--hook` でホストの PreToolUse チェックとして使います。拒否されると終了コード 2 で終わります。
- `moai claim-show --task <TASK>` は現在のクレーム記録を表示します。`moai claim-release` はアクティブなクレームを cancelled として閉じます。`moai claim-handoff` は明示的なリーダーの引き継ぎです。`moai claim-link` は、クレーム記録が今作業しているワークツリーとブランチを指すようにします。パスとブランチは git から読みます。
- `moai claim-expired <PROJECT>` はリースが切れた開いているクレームを一覧します。`moai claim-timeout-check` は、別のレーンがタイムアウトでクレームを引き継ぐ前に成り立つべき 3 つの条件を調べ、何も投稿しません。`moai audit-claim-stale <PROJECT>` は、閉じたプルリクエストに残ったレビューの予約を一覧します。
- `moai queue-free <PROJECT>` は、レーンが取れる開いているカードを、GitHub から GET だけで読んで一覧します。開いている Issue はすべて 1 つのバケットに入ります。`free`、`expired`、`unjudged`、`reserved`、`claimed`、`held`、`epics`、`blocked` です。`moai queue-query <PROJECT>` は、リーダーが固定した Issue コメントからマージ列車を読みます。
- `moai close-check --repo <OWNER/REPO> <ISSUE>` は、最新の `CLOSE-TABLE #<n>` コメントをもとに、Issue を閉じてよいかを答えます。答えは `close`、`keep_open`、`no_table`、`already_closed`、`uncertain` です。何も書きません。

## 時刻と待機

`moai card-times` は、標準入力のリクエストから 1〜50 枚のカードとそのプルリクエストのサーバー時刻を読みます。各段階は `observed`(サーバー時刻)、`absent`、`unknown` のどれかで、区間は両端が observed のときだけ長さを持ちます。`moai wait --repo <OWNER/REPO> <KIND>` は、GitHub 上で条件が成り立つまで待ちます。条件は `ci`(head のすべてのワークフロー実行が完了)、`comment`(新しいコメント、必要なら接頭辞の行つき)、`pr`(プルリクエストがその head を離れた、または閉じた)です。タイムアウトのときは `matched: false` と答えます。

## プルリクエストの本文

`moai pr-body-render <PROJECT>` は、クレームのプルリクエスト本文を描画します。refs、正確な SHA、チェック結果、操作マーカーが入ります。`moai pr-confirm <PROJECT>` は、プルリクエストの確認応答を記録します。`pr_create` の意図を確定し、クレーム記録を `pr_ready` に移します。

## 外部への書き込み

推測してはいけない GitHub への書き込みは、送信の前後で記録されます。`moai effect-intend` は送る前に意図を記録します。`moai effect-confirm` は書き込みが返ってきたあとでそれを確定するか、uncertain と記します。`moai effects-reconcile` は uncertain なものを、安定したマーカーでリモートと突き合わせます。GET だけを使い、書き込みを作り直すことはありません。

## forge ヘルパー

**forge** は、ホストされたリポジトリ側、ここでは GitHub を指す MoAI の呼び名です。`moai forge-read <PROJECT>` は Issue とコメントをタスクとして読みます(GET のみ)。`moai forge-links-probe <PROJECT>` は、サブ issue と依存関係の API が 1 つの Issue に答えるかを調べ、リンクを計画します。API への書き込みの意図か、`Parent:` と `Blocked-By:` の本文行です。`moai forge-report` は、ある実行の Issue に、その実行の報告コメントを 1 つ作成または更新します。大きな出力は本文ではなく成果物への参照になります。

## 次に読むもの

[カード](/ja/workflow/cards/) はローカル台帳で、[レビューとマージ](/ja/workflow/review-and-merge/) は、リリースのプルリクエストが読む判定を出す独立したレビューです。
