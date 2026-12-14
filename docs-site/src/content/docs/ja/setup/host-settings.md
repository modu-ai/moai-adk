---
title: Claude Code と git の設定
description: MoAI が Claude Code の設定、git フック、HOME に書き込む管理対象の部品。どれも plan でプレビューし、plan から適用し、元に戻せます。
sidebar:
  order: 3
source_blob: "5dc64ce219e19c09ce7798057736e5d3e0546522"
---

MoAI はホストの設定を黙って書き換えません。プロジェクトや HOME にインストールするものすべて — 設定キー、**フック**(ホストが決まったタイミングで実行する小さなコマンド)、git フック、`~/.claude` のルーティング規則と出力スタイル — は管理対象の部品で、どれも同じ形に従います。**plan** は書き込みをプレビューし、何も書きません。**apply** はプレビューした集合だけを、プレビューのダイジェストかトークン付きで書きます。**revert** は apply をひとつ、その **receipt**(apply が何を公開したかの記録)から元に戻します。プロジェクトの部品はプロジェクトの `.claude/settings.json` と `.git/hooks/` に、HOME の部品は `~/.claude/` に入ります。ほとんどの apply は `--permission-reference` を取ります。書き込みの背後にあるユーザー承認を記録するために自分で渡す参照で、記録されるだけで検証はされません。

```mermaid
flowchart TD
    plan["plan コマンド<br/>すべての書き込みをプレビューし<br/>何も書かない"] --> apply["apply コマンド<br/>プレビューした集合だけを書く<br/>plan のダイジェストかトークンつき"]
    apply --> revert["revert コマンド<br/>apply をひとつ元に戻す<br/>receipt から"]
```

## プロジェクトの設定

### Claude Code の設定キーと拒否規則

`moai claude-settings-plan <project>` は、管理対象のキー(`outputStyle`、`statusLine`、`permissions`、`env`、`model`)をプロジェクトの `.claude/settings.json` へ 3-way マージする内容をプレビューします。別のキーを名指しするリクエストは拒否されます。`--scope local` は同じキーを代わりに `.claude/settings.local.json` へ計画します(リンクされたワークツリーのセッションのために Claude Code が合わせて読むファイル)。`--keep-owned` は名前のない MoAI 所有キーを所有値のまま保つので、キーを 1 つ設定しても別のキーが消えません。`moai claude-settings-apply` がプレビューを書き込みます。競合した plan は確認トークンを提示し、既存のファイルを設定のバックアップフォルダに残したうえで、確認後に競合キーを置き換えます。

`moai secret-deny-plan <project>` は、Claude Code をプロジェクトのキーファイルから遠ざける `Read` 拒否規則の一覧と、`.claudeignore` の項目を規則として示します。各規則には、一致するファイルと、入る設定ファイルが付きます。ファイルは名前で照合するだけで、決して開きません。規則は `--pick <rule>` で選びます(繰り返し指定できます)。`--retire-claudeignore` を付けると、apply の最後の手順として `.claudeignore` も設定のバックアップフォルダへ移します。削除はしません。`moai secret-deny-apply` は選んだ規則だけを `permissions.deny` に追加します。ほかのキーと権限の項目はそのまま残り、元のファイルはバックアップフォルダに保存されます。

### MoAI フックセット

`moai hooks-plan --host claude <project>` は Claude Code 向けの MoAI フックセットをプレビューし、`moai hooks-apply` はプレビューのダイジェスト付きで書き込みます。このセットは、ホストのフックイベントを MoAI のランナーへつなぎます。ツール呼び出しを実行前に検査する **PreToolUse** ガード(禁止パスの検査はその一部です。[プロジェクトのセットアップ](/ja/workflow/project-setup/)参照)、セッション開始時の検査、observe と検証のイベントです。インストールされた設定が呼び出す処理は、2 つの内部コマンドが行います。`moai hook-receipt` が receipt 行をひとつ記録し、`moai hook-dispatch` がフックの役目をひとつ実行します。どちらも手で実行することはほとんどありません。

アップデートの規則がひとつあります。`moai update` はインストール済みのフックセットを書き直しますが、フックのない場所にインストールすることは決してありません。そのため、フックセットを入れたプロジェクトは、新しいセットを受け取るために `hooks-plan` と `hooks-apply`(`moai update` でも可)を再実行します。設定を名指しするフックの拒否は、HOME 状態フォルダのフック設定ファイル `~/.moai/hook-config.toml` を指します(マシンに古い `~/.moai/config` ファイルしかなければ、そちらです)。このファイルで有効になる規則は[プロジェクトのセットアップ](/ja/workflow/project-setup/)に載っています。

### Git フックと Go 世代の片付け

`moai git-hooks-plan <project>` は、MoAI が `.git/hooks/` で管理する git フックをプレビューします。ハッシュファイルとヘッダーで見分ける Go 世代のフックは退役し、同梱の Rust フックテキストは空いている名前にインストールされ、MoAI の印のないフックはバイト単位でそのまま残ります。`moai git-hooks-apply --confirm-git-hooks <token>` がそのプレビューを正確に実行します。退役したフックは `.git/hooks/moai-retired-<stamp>/` へ移動し、決して削除されません。`moai git-hooks-revert <stamp>` が元に戻します(この機能がインストールしたフック、または元からなかった場所の上にだけ)。

Go 世代の部品がまだ残るプロジェクトを片付ける組が 2 つあります。`moai go-hooks-plan` と `go-hooks-apply` は、`.claude/hooks/moai/*` スクリプトを実行するフック項目を置き換えます(スクリプトはアーカイブされ、決して削除されません。他のツールの項目があると plan は止まります)。`moai go-settings-plan` と `go-settings-apply` は、`.claude/settings.json` から Go の `.moai/` 参照を片付けます。Go スクリプトを正確に指しているステータスラインや plans ディレクトリは片付けられ、1 文字でも違う値はあなたのものなので、名前を示すだけです。どちらの組にも `revert` があります。これらは [v3.x から v4.x へのマイグレーション](/ja/start/migrate-from-go/)に属します。

### ガードのモード

`git-hooks-apply` がインストールする `reference-transaction` フックは、統合ブランチ、つまり完成したすべての変更が合流するローカルブランチを守ります。別のツールや人もそのブランチにコミットするリポジトリでは、プロジェクトがガードを緩められます。

| モード | ランディングコマンドが予告していない統合ブランチへの変更 |
| --- | --- |
| `enforce`(既定) | 拒否します。モードを一度も設定していないプロジェクトはこのままです |
| `warn` | 通し、`enforce` なら拒否した理由をフックが stderr に書きます |
| `allow` | `CLAUDECODE` が設定されていないセッションから、新しいコミットすべてのコミッターのメールが一覧にある fast-forward だけを通し、ほかは拒否します |

モードは、プロジェクトプロファイル `.moai/project.yaml` の `work_flow.guard` キーが宣言します。このファイルの中身は JSON です。すでにある `work_flow` オブジェクトに `guard` オブジェクトを足し、ほかのキーはそのまま残してください。

```json
{
  "work_flow": {
    "flow": "next-flow",
    "integration_branch": "NeXT",
    "guard": {
      "mode": "allow",
      "committers": ["dev@example.com"]
    }
  }
}
```

`mode` は `enforce`、`warn`、`allow` のいずれかで、`allow` にはコミッターが 1 つ以上必要です(最大 64)。一覧は、コミットが持つコミッターのメールと完全一致で照合します。これは認証ではありません。コミッターのメールは誰でも好きな値にでき、同じメールを使うツールはすべて通ります。

宣言だけでは何も変わりません。ガードをインストールした状態で、主チェックアウトからモードを有効にします。

```sh
moai card guard-mode
moai card guard-mode --apply --plan-digest <plan_digest> --permission-reference <ref>
```

最初のコマンドはプレビューです。何も書かず、有効なモードと宣言したモードを示し、apply で変わるものがあれば `plan_digest` も示します。2 つ目のコマンドは、有効なモードをリポジトリの共有 git フォルダの `moai/guard-mode` に書きます。フックがモードを読むのはこの 1 か所だけです。`<ref>` はこの変更の背後にある承認を指す、あなた自身の参照で、記録されるだけで検証はされません。読めない記録や、守っているブランチとは別のブランチを指す記録は `enforce` として扱います。宣言したモードが有効なモードと違う間は、`moai update` のプレビューがそれを知らせます。

どのモードでも拒否するものがあります。統合ブランチと大文字小文字だけが違うブランチ名、そのブランチの別名やその場所に置くシンボリック ref、そして別のブランチをその名前にリネームすることです。(`git branch -C` と `-c` は、どのモードでもフックを呼びません。)Claude Code のセッションで MoAI フックセットが拒否するものなど、ほかの検査はモードに従いません。

ランディングコマンドも有効なモードに従います。`warn` では、最後にランディングしたコミットを含むチップであれば `moai card land`、`land-batch`、`land-sync` が進みます。`allow` では、その後のコミットもすべて一覧のコミッターによるものである必要があります。最後にランディングしたコミットを落としたチップは、どのモードでも drift です。こうして入ったコミットは MoAI のレビューを通りません。

元に戻すには、`enforce` を宣言し(または `guard` キーを消し)、プレビューして apply します。プレビューはランディングが持ち込んでいないコミットを一覧し(新しい順に 20 件)、apply はそのチップ 1 つを受け入れて、次のランディングが進めるようにします。

ガードのモードを知らない `moai` は、`work_flow.guard` を含むプロファイルを拒否し、enforce のままです。そのため、キーを追加する前に、そのリポジトリを使うすべてのマシンの `moai` を更新してください。

### AGENTS.local.md のマージ

`moai agents-merge-plan` は、プロジェクトの `AGENTS.local.md` のテキストを `CLAUDE.local.md`(Claude Code が読む個人ファイル。git の外に置くもの)へマージする内容をプレビューします。plan は git がそのファイルを無視しているかを報告し、無視していなければ無視の行を提案します。テキストは `CLAUDE.local.md` の末尾に入り、ファイルがなければ作られます。認証情報のような行があると plan は止まります。`moai agents-merge-apply` がマージを実行し、`moai agents-merge-revert` が元に戻します。`AGENTS.md` や `AGENTS.local.md` を持つプロジェクトでは、`--pick move`、`--pick leave`、`--pick remove-originals` が代わりにその選択をプレビューします。書き込むすべてのファイル、コピーするテキスト、拒否される理由が出ます。CLAUDE ファイルがそのどれかを import している場合、`move` のプレビューは、削除する各ファイルと行も一覧します。

## HOME の設定

### ベースエージェント

`moai agents-home-plan <home> <package> <agents>` は、MoAI のベースエージェント 5 つ(plan、research、impl、audit、docs。ワークフローが各ステップを任せる補助セッション)を `~/.claude/agents` へインストールする内容をプレビューし、ファイルごとに create、update、unchanged、preserved(あなたの編集)、conflict、remove_blocked のどれかで答えます。`moai agents-home-apply` がプレビューした集合をインストールし、`moai agents-home-revert` がインストールをひとつ元に戻します。

### ルーティング規則

`moai home-routing-plan <home> <package>` は、`~/.claude` の MoAI ルーティングファイルをプレビューします。`~/.claude` は、ランチャーがこれらを置く唯一の場所です。`rules/moai.md` とフロー規則 `rules/moai-flow.md`(すべてのセッションを moai スキルに向ける 2 つの規則)は一緒に計画され、create、merge、unchanged、conflict のどれかになります。`CLAUDE.md` 内の以前のルーティングブロックは、`--remove-old-block` を付けたときだけ削除候補として示されます。`moai home-routing-apply` がプレビューを書き込み、`moai home-routing-revert` が apply をひとつ元に戻します。

### 出力スタイル

`moai home-style-plan <home> <package>` は、MoAI-Style の**出力スタイル**(Claude Code が回答に適用する書式の規則)をプレビューします。対象は Claude Code のスタイルファイルとその既定の `outputStyle` で、それぞれ create、merge、set、unchanged、conflict、skipped、blocked のどれかで示されます。`moai home-style-apply` が書き込み、`moai home-style-revert` が apply をひとつ元に戻します。

## ステータスライン

`moai statusline` は、標準入力のセッション JSON から Claude Code のステータスラインを描画します。JSON エンベロープの代わりに生のテキストを出力する唯一の MoAI コマンドです。Claude Code が stdout をそのまま表示するためで、終了コードは常に 0 です。ステータスラインには MoAI のバージョン項目があり、`moai_version` オプションで消せます。すべての項目は[ステータスライン](/ja/reference/statusline/)で説明しています。

## 次に進む先

[更新とリカバリー](/ja/setup/update/)はこれらの部品を新しくするアップデートで、[プロジェクトのセットアップ](/ja/workflow/project-setup/)はフックセットが読むプロジェクトプロファイルです。
