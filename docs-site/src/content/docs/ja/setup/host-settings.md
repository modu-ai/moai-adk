---
title: Claude Code と git の設定
description: MoAI が Claude Code の設定、git フック、HOME に書き込む管理対象の部品です。どの部品も plan でプレビューし、plan から適用し、元に戻せます。
sidebar:
  order: 3
source_blob: "a162fb6519188a6e96e6130cf2ea91122ce1a76c"
---

MoAI はホストの設定を黙って書き換えません。プロジェクトや HOME にインストールするものすべて(設定キー、**フック**(ホストが決まったタイミングで実行する小さなコマンド)、git フック、`~/.claude` のルーティング規則と出力スタイル)は管理対象の部品で、どの部品も同じ形に従います。**plan** は書き込みをプレビューし、何も書きません。**apply** はプレビューした集合をそのまま、プレビューのダイジェストかトークンがあるときだけ書きます。**revert** は apply をひとつ、その **receipt**(apply が何を公開したかを残す記録)から元に戻します。

```mermaid
flowchart TD
    plan["plan コマンド<br/>すべての書き込みをプレビューし<br/>何も書かない"] --> apply["apply コマンド<br/>プレビューした集合だけを書く<br/>plan のダイジェストかトークンつき"]
    apply --> revert["revert コマンド<br/>apply をひとつ元に戻す<br/>receipt から"]
```

部品は書き込む場所で分かれます。プロジェクトの部品はプロジェクトの `.claude/settings.json` と `.git/hooks/` に、HOME の部品は `~/.claude/` に入ります。ほとんどの apply は `--permission-reference` を取ります。書き込みの根拠になったユーザーの承認を記録するために自分で渡す参照で、記録されるだけで検証はされません。

## プロジェクトの設定

### Claude Code の設定キー

`moai claude-settings-plan <project>` は、管理対象のキー(`outputStyle`、`statusLine`、`permissions`、`env`、`model`)をプロジェクトの `.claude/settings.json` に 3-way マージする内容をプレビューします。他のキーを指定したリクエストは拒否されます。`--scope local` は同じキーを代わりに `.claude/settings.local.json` に計画します(Claude Code がリンクされたワークツリーのセッションのために合わせて読むファイル)。`--keep-owned` は、リクエストに名前のない MoAI 所有のキーを所有している値のまま保つので、キーをひとつ設定しても別のキーが消えません。`moai claude-settings-apply` がプレビューした内容を書きます。競合した plan は確認トークンを提示し、そのトークンで既存のファイルを設定のバックアップフォルダに残したうえで、確認後に競合したキーを置き換えます。

### キーファイルの Read 拒否規則

`moai secret-deny-plan <project>` は、Claude Code をプロジェクトのキーファイルに近づけない `Read` 拒否規則(一致するファイルへの Read ツールを拒否する権限規則)を一覧し、`.claudeignore` の項目も規則として示します。各規則には、一致するファイルと、入る設定ファイルが付きます。ファイルは名前だけで照合し、開きません。規則は `--pick <rule>` で選び(繰り返し指定できます)、`--retire-claudeignore` を付けると apply の最後の手順として `.claudeignore` も設定のバックアップフォルダへ移します。削除はしません。`moai secret-deny-apply` は選んだ規則だけを `permissions.deny` に追加します。ほかのキーと権限の項目はそのままで、元のファイルはバックアップフォルダに残ります。

### MoAI フックセット

`moai hooks-plan --host claude <project>` は Claude Code 向けの MoAI フックセットをプレビューし、`moai hooks-apply` はプレビューのダイジェストを添えてそれを書きます。このセットは、ホストのフックイベントを MoAI のランナーにつなぎます。ツール呼び出しを実行前に検査する **PreToolUse** ガード(禁止パスの検査はその一部です。[プロジェクトのセットアップ](/ja/workflow/project-setup/)を参照)、セッション開始時の検査、そして observe と検証のイベントです。インストールされた設定が呼び出す処理は、2 つの内部コマンドが行います。`moai hook-receipt` はホストのフック入力から receipt の行をひとつ記録し、`moai hook-dispatch` は MoAI のフックの役目をひとつ実行してホストのネイティブな応答を出力します。手で実行することはほとんどありません。`moai hooks-revert --receipt <id>` は、確認済みのアップデートがひとつ適用したフック層を、その receipt から元に戻します。

知っておくべきアップデートの規則がひとつあります。`moai update` はインストール済みのフックセットを書き直しますが、フックのない場所には新しくインストールしません。以前にフックセットをインストールしたプロジェクトは、`hooks-plan` と `hooks-apply`(または `moai update`)を再実行して新しいフックセットを受け取ります。

### Git フック

`moai git-hooks-plan <project>` は、MoAI が `.git/hooks/` で管理する git フックをプレビューします。ハッシュファイルとヘッダーで見分ける Go 世代のフックは退役させ、同梱の Rust のフックテキストは空いている名前にインストールし、MoAI の印がないフックはバイト単位でそのまま残します。`moai git-hooks-apply --confirm-git-hooks <token>` は、そのプレビューを正確に実行します。退役したフックは `.git/hooks/moai-retired-<stamp>/` に移し、削除はしません。`moai git-hooks-revert <stamp>` は、それらを元に戻します(この機能がインストールしたフックの上か、もともとなかった場所にだけ)。

### Go 世代の後片付け

Go 世代の部品がまだ残っているプロジェクトを片付けるコマンドの組が 2 つあります。`moai go-hooks-plan` と `go-hooks-apply` は、`.claude/hooks/moai/*` のスクリプトを実行するフックの項目を置き換えます(スクリプトはアーカイブして削除せず、他のツールの項目があると plan は止まります)。`moai go-settings-plan` と `go-settings-apply` は、`.claude/settings.json` から Go の `.moai/` への参照を片付けます。Go のスクリプトを正確に指しているステータスラインや plans ディレクトリは片付け、1 文字でも違う値は自分のものなので名前を示すだけです。どちらにも `revert` があります。これらは Go 世代から離れる作業に属します。[Go 世代からの移行](/ja/start/migrate-from-go/)を参照してください。

### AGENTS.local.md のマージ

`moai agents-merge-plan` は、プロジェクトの `AGENTS.local.md` のテキストを `CLAUDE.local.md` にマージする内容をプレビューします。`CLAUDE.local.md` は Claude Code が読む個人用のファイルで、git の外に置きます。plan は git がそのファイルを無視しているかを報告し、無視していなければ無視の行を提案します。テキストは `CLAUDE.local.md` の末尾に追加され、ファイルがなければ作られます。認証情報のような行があると plan は止まります。`moai agents-merge-apply` がマージを実行し、`moai agents-merge-revert` が元に戻します。`AGENTS.md` や `AGENTS.local.md` があるプロジェクトでは、`--pick move`、`--pick leave`、`--pick remove-originals` が代わりにその選択をプレビューします。書き込むすべてのファイル、コピーするテキスト、拒否される理由が出ます。CLAUDE ファイルがそのどちらかを import している場合、`move` のプレビューは削除するファイルと行も一覧します(`import-lines`)。Go 世代の `CLAUDE.md` がある場合は `remove-originals` か `move` だけが ready になり得て、ほかの選択はすべて `blocked` と出ます。

## HOME の設定

### ベースエージェント

`moai agents-home-plan <home> <package> <agents>` は、MoAI のベースエージェント 5 つ(plan、research、impl、audit、docs。ワークフローが各ステップを任せる補助セッション)を HOME のホストのエージェントフォルダ(`~/.claude/agents`)にインストールする内容をプレビューします。プレビューはファイルごとに、create、update、unchanged、preserved(自分で編集したファイル)、conflict、remove_blocked のどれかで答えます。`moai agents-home-apply` がプレビューした集合をインストールし、`moai agents-home-revert` がインストールをひとつ元に戻します。

### ルーティング規則

`moai home-routing-plan <home> <package>` は、`~/.claude` にある MoAI のルーティングファイルをプレビューします。`~/.claude` は、ランチャーがこれらのファイルを置く唯一の場所です。`rules/moai.md` とフロー規則 `rules/moai-flow.md`(すべてのセッションを moai スキルに向ける 2 つの規則)は一緒に計画され、結果は create、merge、unchanged、conflict のどれかです。`CLAUDE.md` に残った以前のルーティングブロックは、`--remove-old-block` を付けたときだけ削除の候補として示し、書き込まないホストのフォルダは理由つきで一覧します。`moai home-routing-apply` がプレビューした内容を書き、`moai home-routing-revert` が apply をひとつ元に戻します。

### 出力スタイル

`moai home-style-plan <home> <package>` は、MoAI-Style の**出力スタイル**(Claude Code が回答に適用する書式の規則)をプレビューします。対象は Claude Code のスタイルファイルと既定の `outputStyle` で、それぞれ create、merge、set、unchanged、conflict、skipped、blocked のどれかで示されます。`moai home-style-apply` が書き込み、`moai home-style-revert` が apply をひとつ元に戻します。

## ステータスライン

`moai statusline` は、標準入力のセッション JSON から Claude Code のステータスラインを描画します。Claude Code がこのコマンドの stdout をそのまま表示するため、JSON エンベロープではなく生のテキストを出力する唯一の MoAI コマンドです。終了コードは常に 0 です。ステータスラインには MoAI のバージョン項目があり、`moai_version` オプションで消せます。すべての項目は[ステータスライン](/ja/reference/statusline/)で説明しています。

## フックの拒否が設定を指すとき

設定を名指しするフックの拒否は、HOME の状態フォルダにあるフック設定ファイル `~/.moai/hook-config.toml` を指します。マシンに古い `~/.moai/config` ファイルしかない場合、拒否は代わりにそこへ設定を書くよう伝えます。このファイルで有効にする規則(プロジェクト外への書き込み、共有チェックアウトの保護など)は、[プロジェクトのセットアップ](/ja/workflow/project-setup/)に載っています。

## 次に読むもの

[更新とリカバリー](/ja/setup/update/)は、これらの部品を新しくするアップデートです。[プロジェクトのセットアップ](/ja/workflow/project-setup/)は、フックセットが読むプロジェクトプロファイルです。
