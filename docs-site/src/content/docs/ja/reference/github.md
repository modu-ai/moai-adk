---
title: GitHub
description: GitHub のテンプレート、CI ワークフローファイル、ラベル、クレーム、マージ列車、監査ステータス — GitHub が運ぶのはリリース、CI、ゲート。作業台帳はローカルに留まります。
sidebar:
  order: 1
source_blob: "53d96fb2b70f99532faf3517eb721bee480dd98e"
---

MoAI の中での GitHub の役割は狭いものです。リリース、CI、リリースゲートを運びます。作業そのものはそこで追跡されません — 作業台帳はプロジェクトのローカルなカードです([カード](/ja/workflow/cards/) 参照)。このリポジトリ自身の構成がその分担を見せます。保護ブランチのルールセットは、何かがマージされる前にステータスチェック付きのプルリクエストを要求し、`moai/audit` ステータス — 正確なコミットの上に `forge-audit-status` が投稿するもの — が、監査済みの head が自分のゲートを通ったことを記録します。レーンは台帳からカードを担当します。GitHub がその変更を見るのは、プルリクエストのときだけです。

このページのコマンドはほとんどすべて、読み取り専用か、プレビュー付きの書き込みです。読み取りは GET だけを使い、書き込みは plan → apply の組として出るか(**plan** がプレビューを表示して何も書かず、**apply** がプレビューされた集合そのものを、プレビューのダイジェストがあるときにだけ書きます)、送られる前に意図として記録されます。

## テンプレート、CI ファイル、ラベル

- `moai github-plan <PROJECT>` がプロジェクトの GitHub テンプレートを、標準入力の型のついたリクエストから(`github_issues` が選択式です)プレビューします。`moai github-apply` がプレビューされたテンプレートを plan ダイジェストで書きます。
- `moai project-ci-plan <PROJECT>` が MoAI が生成する CI ワークフローファイルをプレビューします。プロジェクトプロファイルに保存された答えと宣言されたチェックから各ファイルを計画し、ディスク上のファイルと記録された基線と比べます — created、merged、unchanged、または保持される conflict — 月次のコスト見積りと plan ダイジェストを表示します。以前の apply が書いたのに、答えがもう作らないファイルは stale として示され、そのパスが `remove` にあり、それ以降変わっていないときにだけ取り除かれます。`moai project-ci-apply` がプレビューを書きます。
- `moai labels-plan <PROJECT>` が、`.github/moai/labels.yml` からのプロジェクトの GitHub ラベルの同期をプレビューします。GET だけで読み、ラベルを決して削除しません。`moai labels-apply` がプレビューを適用し、`moai labels-check --repo <OWNER/REPO> <PROJECT>` が、開いている Issue のうちラベルがそのファイルが宣言する軸の規則に違うものを報告します。`type:*` は正確にひとつ、`priority:*` は正確にひとつ、`area:*` はひとつかふたつ、そして一覧にないものや退職したものは何もなし。

## クレーム:ひとつの Issue に、ひとりの担当者

**クレーム**はセッションが予約したタスクです。カードの予約の GitHub 側の対応物なので、ふたつのレーンがひとつの Issue を同時に担当することはありません。保持者はクレームのコメントを正確にひとつだけ投稿し、以降のすべてのステップがそれに対して検証します:

- `moai claim-acquire <PROJECT>` がタスクをクレームします。同じホストのジャーナルの直列化の後ろでクレームのコメントを正確にひとつだけ投稿するので、リトライが二度投稿することはなく、タスクキー付きで記録を保存します。
- `moai claim-verify <PROJECT>` がコミットやプッシュの前にクレームの所有を再検証します。フラグで(`--issue N --comment ID --lane NAME`)、または `--hook` 付きではホストの PreToolUse チェックとして。拒否は終了コード 2 で終わります。クレームが検証できないコミットは起こりません。
- `moai claim-timeout-check` が、別のレーンがタイムアウトでクレームを引き取る前に、3 つの引き取り条件を確かめます。保持者のリースが切れている、クレームを名指す要求者のコメントが 1800 秒答えなしで過ぎた、保持者が 7200 秒活動を見せていない。3 つすべてが揃うと、各条件の証跡と引き継ぎ行付きで `met` を表示します。読み取りに失敗したら `uncertain`。何も投稿しません。
- `moai claim-expired <PROJECT>` がリースの終わった開いているクレームを、最も古く切れたものから一覧します — 一覧だけです。引き取りには、まだタイムアウトチェックと引き継ぎ行が要ります。
- `moai claim-show --task <TASK>` が現在のクレーム記録を表示し、`moai claim-release --task <TASK> --epoch <EPOCH>` が生きているクレームを cancelled として閉じます。`moai claim-handoff` はリーダーによる明示的な引き継ぎで、クレームを `handed_off` として閉じる前に生存プローブとワークツリーの証跡を付けます。`moai claim-link` があなたの生きているクレームを、あなたが本当に作業しているワークツリーとブランチに向けます — パスとブランチは git から読まれ、打たれることは決してありません — そこでフックのチェックがあなたのコミットを守ります。
- `moai audit-claim-stale <PROJECT>` が閉じたプルリクエストに残った監査の予約を一覧します — その head のための判定行なしに `moai-audit-claim:` 行をまだ運ぶ最終 head — 古くなった予約が黙って忘れられるのではなく、見えるように。

## キューとマージ列車

`moai queue-free <PROJECT>` が、レーンが取れる開いているカードを一覧します。GET だけで GitHub から読みます。開いている Issue はどれもひとつのバケットに入ります — `free`、`expired`、`unjudged`、`reserved`、`claimed`、`held`、`epics`、`blocked` — そして `startable_count` は、レーンがいま始められる作業だけを数えます。だから期限切れのクレームと、テキストに HOLD と書いたカードは、別々に一覧されます。`moai queue-query <PROJECT>` がマージ列車 — ランディングを待つ head の整列した列 — を、リーダーが固定した Issue コメントから読みます。

`moai close-check --repo <OWNER/REPO> <ISSUE>` が Issue を閉じてよいかどうかに答えます。最初の行が `CLOSE-TABLE #<n>` である最新のコメントは、すべての行が met で証跡が続く基準表を運ばねばならず、この Issue をクレームしている開いているプルリクエストがあってはなりません。判定は `close`、`keep_open`、`no_table`、`already_closed`、`uncertain`。GraphQL のリクエストひとつで、何も書かれません。

## 時刻と待ち

`moai card-times` が 1 から 50 枚のカードとそのプルリクエストのサーバー時刻を、標準入力のリクエストから読みます。カードごとにディスパッチの時刻、最初のクレーム、そして `pr-wait:` の行。プルリクエストごとに、開いたとき、ready になったとき、キューに入り CI を走らせたとき、監査のために予約され判断されたとき、修復されてマージされたとき。各ステージは `observed`(サーバー時刻)、`absent`、`unknown` のどれかです — 両端が観察されたときにだけ、スパンに長さが生まれます。だからフローの時間は正確に保たれます。`moai wait --repo <OWNER/REPO> <KIND>` が GitHub で条件が揃うまで待ちます — `ci`(ある head のすべてのワークフロー実行が完了)、`comment`(新しいコメント。プレフィックス行を付けてもよい)、または `pr`(プルリクエストが head から離れたか閉じた)— 条件付きリクエストで、一度にひとつずつ問い合わせ、タイムアウトでは `matched: false` と答えます。

## プルリクエスト

`moai pr-body-render <PROJECT>` がクレームのプルリクエスト本文を描画します。ref、正確な SHA、チェックレシート、操作マーカーです。PR の本文は、打ち直されるのではなく記録から組み立てられます。`moai pr-confirm <PROJECT>` がプルリクエストの確認を記録します — `pr_create` の意図を確認し、クレームの記録を `pr_ready` へ動かします。

## 外部への書き込み

推測されてはいけない GitHub への書き込みは、送信の前後で記録されます。`moai effect-intend` が意図を記録します(ペイロードのダイジェスト込み)— 送られる前に。`moai effect-confirm` が書き込みが返ったあとにそれを確認するか、不確実の印を付けます。`moai effects-reconcile` が不確実なものを、安定したマーカーでリモートと突き合わせます。読むだけで、作り直しは決してしません。記録されずに外へ出るものは何もなく、確かめるための二度送信もありません。

## forge の補助コマンド

**forge** は、ホストされたリポジトリ側 — ここでは GitHub — の MoAI 流の呼び名です。4 つのコマンドがそれを直接扱います。`moai forge-read <PROJECT>` が Issue とコメントをタスクとして読み(GET だけ。そのポーリング状態は `<PROJECT>/.moai-cli/forge/poll-state.json` に置かれます。以前の世代のフォルダです — [ファイルとフォルダー](/ja/reference/files/) 参照)。`moai forge-links-probe <PROJECT>` がひとつの Issue に対してサブ Issue と依存の API が答えるかを調べ、リンクを計画します — API の書き込み意図、または `Parent:`/`Blocked-By:` の本文の行です。`moai forge-report` が実行のひとつのレポートコメントを自分の Issue 上に作るか更新し、大きな出力は本文の代わりに artifact の参照に入ります。そして `moai forge-audit-status` が正確な SHA の上に `moai/audit` コミットステータスを投稿します — リリースゲートが要求するステータスです。

## 次に読むところ

[カード](/ja/workflow/cards/) は、これらのコマンドが Issue の上に写すローカルの台帳です。[レビューとマージ](/ja/workflow/review-and-merge/) は、判定を `forge-audit-status` が投稿する監査のラウンドです。
