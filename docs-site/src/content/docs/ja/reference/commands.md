---
title: コマンド
description: ヘルプのグループ別の全 moai コマンドを、ヘルプ一覧から写して載せます。どのページが何を説明するかの索引も付きます。
sidebar:
  order: 2
source_blob: "214585b9c55d1106abe75a337cae46332af051fb"
---

このページはコマンドの完全な一覧です。`moai help --all` が表示するのと正確に同じグループ分けで載っています。ヘルプの出力そのものはテストが `tests/fixtures/help/all.txt` と照合して固定しており、このページはその一覧を書き写したものです。各コマンドのオプションと例は `moai <command> --help` で見てください。`moai cc` と `moai glm` はセッションを始めます。その起動オプションは [セッション](/ja/setup/sessions/) と `moai --help` にあります。

プロジェクト、レーンとリーダー、内部の各グループのコマンドには、GitHub を読み書きするものがあります（`claim-*`、`queue-*`、`gate-*`、`pr-*`、`audit-gate`、`forge-*`、`labels-*`、`card-import-*`、`card-summary-*`）。GitHub は作業台帳ではありません。台帳はローカルのカード台帳（`moai card`）で、GitHub が運ぶのはリリース、CI、リリースゲートです。これらのコマンドが扱うプルリクエストは、リリースのプルリクエストです。[GitHub](/ja/reference/github/) を参照してください。

## 開始

| コマンド | 1 行ヘルプ |
| --- | --- |
| `cc` | Claude Code のセッションを始めます |
| `glm` | z.ai GLM で Claude Code のセッションを始めます |

## プロジェクト

| コマンド | 1 行ヘルプ |
| --- | --- |
| `project-detect` | プロジェクトの実情を検出します |
| `project-plan` | プロジェクトプロファイルのプレビューを表示します |
| `project-apply` | プレビューしたプロジェクトプロファイルを書き込みます |
| `project-update-plan` | プロジェクト更新全体を 1 画面でプレビューします |
| `project-update-decline` | プロジェクト更新の選択ステップを断るか、もう一度尋ねます |
| `project-update-keep` | 保持中のステップのプロジェクトファイルを残し、印を外します |
| `project-update-leftovers-apply` | 前の世代の残りものをバックアップにアーカイブします |
| `project-update-leftovers-revert` | アーカイブした残りものを元に戻します |
| `work-flow-plan` | 読み取り専用。統合ブランチの質問の根拠を表示します |
| `language-setup` | 執筆言語を項目ごとに選びます |
| `language-set` | 会話の言語を HOME に記録します |
| `index-build` | コードマップのインデックスを構築します |
| `check-tree` | 追跡中の MoAI フォルダーの中身について警告します |
| `check` | 変更が壊しかねないテストを選んで実行します |
| `ledger-status` | プロジェクトの台帳の状態を表示します |
| `card` | プロジェクトのローカルカードを操作します |
| `spec` | プロジェクトの SPEC の作成・検査・一覧・表示・取得・クローズ |
| `docs-inbox` | SPEC の Docs セクションをガイドの受信箱に書き込みます |
| `docs-status` | 受信箱の項目と、まだガイドにない SPEC ドキュメントを一覧します |
| `docs-collect` | ガイドの書き手向けに、各 SPEC のユーザードキュメントを表示します |
| `docs-sync` | 欠けている翻訳と古くなった翻訳を報告します |
| `docs-stamp` | 翻訳の元になった英語のソースを記録します |
| `tdd` | GREEN の間 RED テストを固定する TDD サイクルを記録します |
| `ledger-export` | 台帳イベントをリポジトリの台帳 ref へコミットします |
| `ledger-register-plan` | プロジェクト台帳の登録をプレビューします |
| `ledger-register-apply` | プレビューしたプロジェクト台帳を作成します |
| `card-import-plan` | ホストの開いている Issue のカードへの取り込みをプレビューします |
| `card-import-apply` | ホストの開いている Issue のうちプレビューされた集合だけをカードとして取り込みます |
| `card-summary-plan` | カードが自分の Issue に投稿する要約をプレビューします |
| `card-summary-apply` | カードの要約をその Issue に 1 回だけ投稿します |
| `ledger-recover-plan` | 壊れたプロジェクト台帳の復旧をプレビューします |
| `ledger-recover-apply` | プレビューしたプロジェクト台帳を復旧します |
| `agents-plan` | CLAUDE.md の管理セクションをプレビューします |
| `agents-apply` | プレビューした CLAUDE.md 管理セクションを書き込みます |
| `generation-plan` | プロジェクトの生成エージェントとスキルファイルをプレビューします |
| `generation-apply` | プレビューした生成エージェントとスキルファイルを書き込みます |
| `github-plan` | プロジェクトの GitHub テンプレートをプレビューします |
| `github-apply` | プレビューした GitHub テンプレートを書き込みます |
| `project-ci-plan` | プロジェクトの CI ワークフローファイルをプレビューします |
| `project-ci-apply` | プレビューした CI ワークフローファイルを書き込みます |
| `project-check` | プロジェクトが宣言するコマンドを実行します |
| `labels-plan` | プロジェクトの GitHub ラベルの同期をプレビューします |
| `labels-apply` | プレビューした GitHub ラベルを同期します |
| `claude-settings-plan` | 管理対象の Claude Code 設定キーをプレビューします |
| `claude-settings-apply` | プレビューした Claude Code 設定キーを書き込みます |
| `secret-deny-plan` | プロジェクトの重要ファイルの Read 拒否ルールをプレビューします |
| `secret-deny-apply` | 選んだ Read 拒否ルールをプロジェクト設定に追加します |
| `hooks-plan` | ホスト 1 つ分の MoAI フックセットをプレビューします |
| `hooks-apply` | プレビューしたフックセットを書き込みます |
| `hooks-revert` | ある更新が適用したフックセットを元に戻します |
| `git-hooks-plan` | git フックの引退とインストールをプレビューします |
| `git-hooks-apply` | プレビューした git フックの変更を適用します |
| `git-hooks-revert` | git フックの適用を取り消します |
| `go-hooks-plan` | Go 世代のプロジェクトフックの置き換えをプレビューします |
| `go-hooks-apply` | Go 世代のプロジェクトフックを置き換えます |
| `go-hooks-revert` | Go 世代のフック置き換えを元に戻します |
| `go-settings-plan` | Go 世代の設定キーの掃除をプレビューします |
| `go-settings-apply` | Go 世代の設定キーを掃除します |
| `go-settings-revert` | Go 世代の設定掃除を元に戻します |
| `go-mcp-plan` | v3 の moai mcp-server エントリの廃止をプレビューします |
| `go-mcp-apply` | v3 の moai mcp-server エントリを廃止します |
| `go-mcp-revert` | v3 の MCP エントリの廃止を元に戻します |
| `agents-merge-plan` | AGENTS.local.md の CLAUDE.local.md へのマージをプレビューします |
| `agents-merge-apply` | AGENTS.local.md を CLAUDE.local.md にマージします |
| `agents-merge-revert` | AGENTS.local.md のマージを元に戻します |
| `claude-md-plan` | 古い指示ファイルとそのプロジェクト行をプレビューします |
| `claude-md-apply` | 古い指示ファイルを新しいものに置き換えます |
| `claude-md-revert` | 指示ファイルの置き換えを元に戻します |

`card` の `moai card pr` は、Azure DevOps を含むどのホストのマージ済みプルリクエストも記録し(`--merged-url` と `--merge-commit`、ホストの呼び出しなし)、続けて `moai card done` がカードを閉じます([カード](/ja/workflow/cards/))。

## 更新と移動

| コマンド | 1 行ヘルプ |
| --- | --- |
| `update` | MoAI のスキルとエージェントをインストールまたは更新します |
| `config` | ランチャーの設定を表示または変更します |
| `go-state-plan` | Go 世代の .moai フォルダーの移動をプレビューします |
| `go-state-apply` | プレビューした Go 世代の .moai フォルダーを移動します |
| `go-state-revert-plan` | Go 世代のフォルダー移動の取り消しをプレビューします |
| `go-state-revert` | Go 世代のフォルダー移動を元に戻します |
| `go-residue-apply` | 選んだ Go 世代の残りものをバックアップへ移します |
| `go-residue-revert` | go-residue の移動を元に戻します |
| `home-state-plan` | Go 世代の ~/.moai フォルダーの移動をプレビューします |
| `home-state-apply` | プレビューした Go 世代の ~/.moai フォルダーを移動します |
| `home-state-revert` | ~/.moai フォルダーの移動を元に戻します |
| `home-retire-plan` | ~/.moai の Go 項目の引退をプレビューします |
| `home-retire-apply` | ~/.moai の Go 項目を引退させます |
| `home-retire-revert` | Go 項目の引退を元に戻します |
| `home-archive-plan` | 前の HOME 状態フォルダーのアーカイブをプレビューします |
| `home-archive-apply` | 前の HOME 状態フォルダーを ~/.moai/archive の下にアーカイブします |
| `home-archive-revert` | 前の HOME 状態フォルダーのアーカイブを元に戻します |
| `host-wake` | ホストアダプター経由で 1 回ウェイクします |
| `star-ask` | 控えめなスターのお願い |
| `participation` | 改善への参加の回答を表示または変更します |
| `worktree-move-plan` | このクローンのワークツリーの移動をプレビューします |
| `worktree-move-apply` | プレビューしたワークツリーを移動します |
| `update-plan` | update がホストのコピーに書き込む内容をプレビューします |
| `update-apply` | プレビューした更新をホストごとに適用します |
| `reports-move-plan` | 前のレポートのリポジトリ外への移動をプレビューします |
| `reports-move-apply` | 前のレポートをリポジトリの外へ移します |
| `cleanup-plan` | HOME に残った MoAI ファイルのアーカイブをプレビューします |
| `cleanup-apply` | プレビューした残った MoAI ファイルをアーカイブします |
| `cleanup-revert-plan` | HOME クリーンアップ 1 回分の取り消しをプレビューします |
| `cleanup-revert` | HOME クリーンアップ 1 回分を元に戻します |
| `tidy-inventory` | ホームの moai フォルダーの全項目を分類とともに一覧します |
| `tidy-plan` | ホームの moai フォルダーの整理をプレビューします |
| `tidy-apply` | 整理プランで選んだ項目をアーカイブまたは削除します |
| `tidy-restore` | 整理アーカイブのファイルを元に戻します |
| `recovery-plan` | 更新が保留のままにしたホストの復旧をプレビューします |
| `recovery-apply` | 保留状態のホストで、ある更新 1 回分の変更を元に戻します |
| `apply-recover` | ある apply が公開したファイルを元に戻します |
| `layout-plan` | MoAI 状態のホームレイアウトへの移行をプレビューします |
| `layout-apply` | MoAI 状態をプレビュー済みのホームレイアウトへコピーします |
| `migrate-plan` | テスト HOME での Go 世代 MoAI データの移行をプレビューします |
| `migrate-apply` | プレビューした Go 世代 MoAI の移行を適用します |
| `migrate-recovery-plan` | 移行適用 1 回分の取り消しをプレビューします |
| `migrate-recover` | ある移行適用が作成した取り込みを削除します |
| `skills-legacy` | 旧形式の moai-* スキルフォルダーを一覧します |
| `bin-names-plan` | このビルドのバージョンフォルダーに置く moai ファイルをプレビューします |
| `bin-names-apply` | プレビューした moai リンクを作成します |
| `agents-home-plan` | ベースエージェントの HOME へのインストールをプレビューします |
| `agents-home-apply` | プレビューしたベースエージェントを HOME にインストールします |
| `agents-home-revert` | ベースエージェントのインストール 1 回分を元に戻します |
| `home-routing-plan` | HOME の指示ファイルのルーティングセクションをプレビューします |
| `home-routing-apply` | プレビューしたルーティングセクションを HOME に書き込みます |
| `home-routing-revert` | ルーティングセクションの適用 1 回分を元に戻します |
| `home-style-plan` | HOME の MoAI-Style 出力スタイルをプレビューします |
| `home-style-apply` | プレビューした出力スタイルを HOME に書き込みます |
| `home-style-revert` | 出力スタイルの適用 1 回分を元に戻します |

## キー

| コマンド | 1 行ヘルプ |
| --- | --- |
| `key-set` | プロバイダーキーを保管します |
| `key-status` | キーを表示せずに確認します |
| `key-remove` | 保管したキーを削除します |
| `key-use` | このプロジェクトの GLM キー、または分け合う名前の束を紐付けます |
| `key-which` | 起動がどのキーを取るかと、紐付けた束が何を分け合うかを答えます |
| `key-list` | 保管済みの名前付き glm キーと、そのバインド先プロジェクトを一覧します |
| `key-helper` | Claude Code 用に保管したプロバイダーキーを表示します |
| `key-import-plan` | 古いキーファイルの取り込みをプレビューします |
| `key-import-apply` | プレビューした古いキーファイルを取り込みます |
| `keys-revert` | ある更新が取り込んだキーを元に戻します |
| `models-revert` | ある更新が保存したモデル設定を元に戻します |

束が紐付いたプロジェクトでは、新しい `moai glm` 起動のたびに、このマシンで起動中のセッションが最も少ないキーの中から無作為に 1 つを選びます。

## 診断

| コマンド | 1 行ヘルプ |
| --- | --- |
| `claude-doctor` | Claude Code があなた自身の AGENTS.md を読んでいるかを確認します |
| `doctor` | Claude Code セットアップの MoAI 部分を確認します |
| `install-inspect` | インストール済みの MoAI を表示します |
| `identity` | パスがクローン内のどこに位置するかを示します |
| `worktree-report` | ワークツリーが使う容量を報告します |
| `optimize-plan` | 解放できる容量をプレビューします |
| `baseline-inventory` | チェックアウトの基線の事実を一覧します |
| `improve-signals` | プロジェクトで観測された問題を、数え上げた分類として読みます |
| `improve-plan` | プロジェクトのスキルやエージェントファイルへの教訓を計画します |
| `improve-note` | 観測した問題を 1 つ、プロジェクトのノートファイルに追記します |
| `improve-eval` | 記録された実行を評価ケースに照らして判定します |
| `improve-apply` | 保存した improve プランを対象に適用します |
| `improve-revert` | 適用済みの improve ラウンド 1 回分を receipt で元に戻します |

## レーンとリーダー

| コマンド | 1 行ヘルプ |
| --- | --- |
| `claim-acquire` | Issue コメント 1 つでタスクをクレームします |
| `claim-verify` | コミットやプッシュの前にクレームの所有を確認します |
| `claim-timeout-check` | クレームの 3 つのタイムアウト引き継ぎ条件を確認します |
| `claim-expired` | リースが切れた開いているクレームを一覧します |
| `audit-claim-stale` | 閉じたプルリクエストに残ったレビュー予約を一覧します |
| `claim-show` | タスクの現在のクレーム記録を表示します |
| `claim-release` | アクティブなクレームを cancelled として閉じます |
| `claim-handoff` | クレームを別のセッションに引き渡します |
| `claim-link` | クレームを作業中のワークツリーに紐付けます |
| `queue-free` | レーンが取れる開いているカードを一覧します |
| `queue-query` | リーダーのコメントからマージ列車を読み取ります |
| `flow-measure` | カードの流れの各段階にかかった時間を表示します |
| `leader` | 調整ウィンドウが読み取る内容 |
| `leader-tick` | リーダーの監視ティックを 1 回実行します |
| `leader-pulse` | 定期ラウンドの指示とその orca コマンドを表示します |
| `leader-run` | プロジェクトの監視リースを取得・終了・参照します |
| `leader-round` | リーダーのレーン別の行動リストを作成します |
| `lane-next` | レーンの次のタスクを見つけます |
| `lane-loop-line` | レーンのウェイク行をそのホスト用に表示します |
| `lane-stop-hook` | 削除済みのレーン Stop フックに応答します |
| `lane-resume-note` | カードの再開ノートを書き出します |
| `lane-resume-check` | カードの再開ノートをコメントから読み取ります |
| `lane-duty-line` | リーダーがレーンに入力する行を表示します |
| `lane-run` | レーンを止めずに、または 1 カードずつ実行します |
| `lane-status` | 指定したレーンの状態表を表示します |
| `lane-screen` | レーンの画面を読んで状態にします |
| `lane-send` | 画面が許すときだけ、レーンのターミナルにテキストを送ります |
| `lane-limit-resume` | GLM 使用上限で止まったレーンを報告します |
| `lane-handoff-check` | ワークツリーを離れて問題ないかを確認します |
| `lane-safe-to-reset` | レーンのセッションをクリアして問題ないかを確認します |
| `close-check` | Issue を閉じてよいかを確認します |
| `card-times` | カードとそのプルリクエストのサーバー時刻を読み取ります |
| `lane-env` | レーンの cargo フォルダーを表示します |
| `session-register` | このセッションのレーン名を登録します |
| `session-current` | このセッション自身の id を表示します |
| `usage-limit` | 使用上限までの残りを報告します |
| `heavy-slot-acquire` | 重いコマンドをマシン全体で共有するスロットで実行します |
| `heavy-slot-status` | 現在保持されているヘビー実行スロットを一覧します |
| `resource-plan` | このマシンのリソース既定値をプレビューします |
| `resource-apply` | 選んだリソース既定値を保存します |
| `smoke` | 一時環境でスモークハーネスを実行します |
| `goal-show` | このクローンの常設ゴールを表示します |
| `goal-plan` | 常設ゴールの変更をプレビューします |
| `goal-apply` | プレビューした常設ゴールの変更を書き込みます |
| `goal-block` | 状態からゴール貼り付けブロックを組み立てます |
| `gate-check` | リーダーマージゲートの全ルールを確認します |
| `gate-merge` | ゲートが通ればプルリクエストを 1 つマージします |
| `gate-loop` | リーダーのマージループを 1 周実行します |
| `gate-schedule-plan` | gate-loop 用のスケジューラエントリをプレビューします |
| `gate-schedule-apply` | プレビューした gate-loop スケジューラエントリを書き込みます |
| `gate-ci-superseded` | 取り消された ci プッシュ実行が別の実行に置き換わったかどうかを答えます |
| `gate-candidate-summary` | needs 記録から候補の実行を判定します |
| `wait` | GitHub 上で条件が成り立つまで待ちます |
| `scope-check` | 書き込みスコープを確認します（--task が記録します） |
| `worktree-plan` | クレームのブランチとワークツリーをプレビューします |
| `worktree-apply` | プレビューしたクレームのワークツリーを作成します |
| `pr-body-render` | クレームのプルリクエスト本文を描画します |
| `pr-confirm` | プルリクエストの確認応答を記録します |
| `audit-claim` | プルリクエストの head 1 つのレビューを予約します |
| `audit-verdict-line` | レビュー対象 head の判定の最初の行を表示します |
| `audit-gate` | PR の head がそのティアに必要なレビューを持つかを判定します |
| `check-guard` | 保護されたチェック一覧でプルリクエストを判定します |
| `release-audit-summary` | リリース範囲の判定を 1 つの PR コメントにまとめます |
| `trailers` | コミットの identity トレーラーを表示します |
| `trailer-check` | トレーラーが欠けているか形が崩れているコミットを報告します |
| `bundle` | READY の head から NeXT-Flow バンドルを組み立てます |
| `build-number` | 次のインストールビルド番号を発行します |
| `audit-clone-plan` | 独立レビュー用のクローンをプレビューします |
| `audit-slot` | レーンのビルドを引き継ぐレビュースロット |
| `audit-prep` | カードのレビュースロットを head で準備し、1 回だけビルドします |
| `audit-done` | カードのレビュースロットを仕上げて解放します |
| `labels-check` | ルールに反するラベルの付いた Issue を報告します |
| `decision-due` | バンドルの未回答の決定を仕分けます |
| `decision-file-check` | 決定バンドルのファイル 1 つを確認します |
| `decision-append` | ユーザー決定ログに行を追加します |
| `flow-wip-check` | 開いているプルリクエストを WIP 上限と突き合わせます |
| `dispatch-record` | ディスパッチのリビジョンを記録します |
| `dispatch-ack` | ディスパッチの応答と決定を記録します |
| `dispatch-start` | 受け入れられたディスパッチの開始を記録します |
| `dispatch-check` | ディスパッチのリビジョンと遅れた応答を確認します |
| `message-record` | 永続メッセージを発行します |
| `message-ack` | 受け手の確認応答を発行します |
| `message-reconcile` | ローカルのメッセージをリモートと突き合わせます |
| `effect-intend` | 外部への書き込みを送信前に記録します |
| `effect-confirm` | 意図した書き込みを確定するか、uncertain と記します |
| `effects-reconcile` | uncertain な書き込みをリモートと突き合わせます |

## 検査

| コマンド | 1 行ヘルプ |
| --- | --- |
| `review-package` | レビューに使うレビューパッケージを組み立てます |
| `review-check` | レビューの指摘を投稿前に確認します |
| `repo-scans` | マージが実行すべきリポジトリ全体のスキャンテストを一覧します |
| `pr-self-audit-check` | プルリクエスト本文の Self-Audit セクションを確認します |
| `flake-classify` | 2 つの CI ログから flaky テストを分類します |
| `flake-record` | 分類済みの flaky テストをその Issue に記録します |
| `audit-delta` | 親を 2 つ持つマージをリプレイと比較します |
| `audit-reduce` | 候補の独立レビューを実行します |
| `parity-check` | テンプレートと生成ファイルを比較します |
| `plan-admit` | プランを実行に受け入れます |
| `run-verify` | 実行に固定された検証を再確認します |
| `eval` | 追跡中の評価セットを実行するか、指摘を採点します |

## 内部

| コマンド | 1 行ヘルプ |
| --- | --- |
| `statusline` | Claude Code のステータスラインを描画します |
| `hook-receipt` | フックの受領行を 1 行記録します |
| `hook-dispatch` | ホストのための MoAI フック職務を 1 つ実行します |
| `manifest-merge-driver` | スキルのソースマニフェストの git マージドライバー |
| `skill-manifest` | スキルパッケージのソースマニフェストを検査または書き直します |
| `forge-read` | GitHub の Issue とコメントをタスクとして読みます |
| `forge-links-probe` | GitHub のサブ Issue と依存関係 API への疎通を調べます |
| `forge-report` | 実行の報告コメントを作成または更新します |
| `forge-audit-status` | SHA に `moai/audit` コミットステータスを投稿します |
| `index-query` | コードマップのインデックスに問い合わせます |
| `atlas-map` | コードマップを表示します |
| `atlas-graph` | シンボルからコードグラフをたどります |
| `atlas-tag-scan` | MOAI と MX のタグマーカーを走査します |
| `search` | パス、シンボル、テキストを検索します |
| `context-bundle` | ファイル範囲をダイジェスト付きで束ねます |
| `context-verify` | バンドルの範囲をファイルに照らして再確認します |
| `decision-record` | 実行に決定記録を 1 件追記します |
| `cost-report` | 実行 receipt のコスト項目を合計します |
| `snapshot-describe` | プロジェクトの HEAD と追跡中の変更を記述します |
| `package-inspect` | スキルパッケージのダイジェストを調べます |
| `package-resolve` | プロジェクトが使うスキルパッケージを解決します |
| `project-skill-plan` | moai スキルのプロジェクトコピーをプレビューします |
| `project-skill-apply` | moai スキルをプロジェクトにコピーします |
| `project-skill-revert` | プロジェクトスキルのコピー 1 回分を元に戻します |
| `archive-plan` | アーカイブできる SPEC をプレビューします |
| `archive-apply` | プレビューした SPEC をアーカイブします |
| `archive-restore` | アーカイブ済みの SPEC を 1 つ復元します |
| `archive-search` | アーカイブ済みの SPEC を検索します |
| `worktree-gc-plan` | マージ済みワークツリーの削除と縮小をプレビューします |
| `worktree-gc-apply` | プレビューしたワークツリーを削除または縮小します |
| `worktree-remove-plan` | 削除してよいワークツリーをプレビューします |
| `worktree-remove-apply` | 確認されたワークツリーを削除します |
| `branch-gc-plan` | マージ済みで未使用のローカルブランチの削除をプレビューします |
| `branch-gc-apply` | プレビューしたローカルブランチを削除します |
| `worktree-slot` | シードから温めておく固定のワークツリースロット |
| `worktree-new` | プライマリチェックアウトにレーンのワークツリーを作成して検証します |
| `throwaway-repo` | 使い捨ての検証用リポジトリを作成します |
| `worktree-install-plan` | スコープを絞ったパッケージインストールをプレビューします |
| `hygiene-plan` | holding フォルダーへ移してよいものをプレビューします |
| `hygiene-apply` | プレビューした残りものを holding フォルダーへ移します |
| `session` | Claude Code のセッションを始めます（旧形式） |

## どのページが何を説明するか

| グループ | 説明しているページ |
| --- | --- |
| 開始 | [セッション](/ja/setup/sessions/) — 起動オプション、役割、セッション名 |
| プロジェクト | [プロジェクトのセットアップ](/ja/workflow/project-setup/)（project、agents、generation、language）、[SPEC と TDD](/ja/workflow/spec-and-tdd/)（spec、tdd）、[カード](/ja/workflow/cards/)（card、ledger、card-import、card-summary）、[ドキュメント](/ja/workflow/docs/)（docs）、[Claude Code と git の設定](/ja/setup/host-settings/)（claude-settings、secret-deny、hooks、git-hooks、go-hooks、go-settings、agents-merge）、[v3.x から v4.x へのマイグレーション](/ja/start/migrate-from-go/)（claude-md）、[GitHub](/ja/reference/github/)（github、project-ci、labels）、[チェック](/ja/workflow/verify/)（check、project-check）、[コードインデックスと検索](/ja/setup/code-map/)（index-build）、[問題の診断](/ja/help/diagnose/)（check-tree） |
| 更新と移動 | [更新とリカバリー](/ja/setup/update/)（update、update-plan、update-apply、recovery、apply-recover）、[v3.x から v4.x へのマイグレーション](/ja/start/migrate-from-go/)（go-state、go-residue、home-state、home-retire、home-archive、layout、migrate、skills-legacy）、[クリーンアップ](/ja/help/cleanup/)（cleanup、tidy、reports-move）、[ワークツリー](/ja/setup/worktrees/)（worktree-move） |
| キー | [キーとモデル](/ja/setup/keys-and-models/) |
| 診断 | [問題の診断](/ja/help/diagnose/)（doctor、claude-doctor、identity、baseline-inventory、improve）、[クリーンアップ](/ja/help/cleanup/)（optimize-plan）、[ワークツリー](/ja/setup/worktrees/)（worktree-report）、[インストール](/ja/start/install/)（install-inspect） |
| レーンとリーダー | [リーダーとレーンのセッション](/ja/workflow/team/)（leader、lane、goal、session、flow）、[セッション](/ja/setup/sessions/)（usage-limit）、[レビューとマージ](/ja/workflow/review-and-merge/)（audit-claim、audit-gate、release-audit-summary、trailers、bundle、gate）、[GitHub](/ja/reference/github/)（claim、queue、close-check、card-times、wait、pr、effect、labels-check）、[チェック](/ja/workflow/verify/)（heavy-slot）、[インストール](/ja/start/install/)（build-number） |
| 検査 | [チェック](/ja/workflow/verify/)（repo-scans、flake、parity-check、run-verify）、[SPEC と TDD](/ja/workflow/spec-and-tdd/)（plan-admit）、[レビューとマージ](/ja/workflow/review-and-merge/)（review-package、review-check） |
| 内部 | [コードインデックスと検索](/ja/setup/code-map/)（index-query、atlas、search、context）、[ファイルとフォルダー](/ja/reference/files/)（package、project-skill、skill-manifest、manifest-merge-driver）、[ワークツリー](/ja/setup/worktrees/)（worktree-gc、branch-gc、worktree-slot、worktree-new、worktree-install-plan）、[クリーンアップ](/ja/help/cleanup/)（hygiene）、[Claude Code と git の設定](/ja/setup/host-settings/)（statusline、hook-receipt、hook-dispatch）、[問題の診断](/ja/help/diagnose/)（snapshot-describe）、[チェック](/ja/workflow/verify/)（cost-report） |
