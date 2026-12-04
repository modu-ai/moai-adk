---
title: Claude Code と git の設定
description: MoAI が Claude Code の設定、git フック、HOME に書き込む管理対象の部品 — それぞれが plan としてプレビューされ、plan から適用され、元に戻せる。
sidebar:
  order: 3
source_blob: "6a9841f8d920d69ae54a4253021d094ca7e9d55e"
---

MoAI はホストの設定を黙って編集しません。プロジェクトや HOME にインストールするものすべて — 設定キー、**フック**(ホストが決まったタイミングで実行する小さなコマンド)、git フック、`~/.claude` のルーティング規則と出力スタイル — は管理対象の部品であり、どの部品も同じ形に従います。**plan** が書き込みをプレビューし、何も書きません。**apply** がプレビューされた集合そのものを、プレビューのダイジェストかトークンがあるときにだけ書きます。**revert** がひとつの apply を、その**レシート**(apply が自分が公開したものについて書く記録)から元に戻します。

```mermaid
flowchart TD
    plan["plan コマンド<br/>すべての書き込みをプレビューし<br/>何も書かない"] --> apply["apply コマンド<br/>プレビューされた集合だけを書く<br/>plan のダイジェストかトークンで"]
    apply --> revert["revert コマンド<br/>ひとつの apply を元に戻す<br/>レシートから"]
```

部品は書き込む場所で分かれます。プロジェクトの部品はプロジェクトの `.claude/settings.json` と `.git/hooks/` に行き、HOME の部品は `~/.claude/` に行きます。ほとんどの apply は `--permission-reference` を取ります。あなたが渡す参照で、書き込みの根拠となるユーザー承認を記録するものです。記録はされますが、検証はされません。

## プロジェクトの設定

### Claude Code の設定キー

`moai claude-settings-plan <project>` が管理キー — `outputStyle`、`statusLine`、`permissions`、`env`、`model` — の 3 方マージを、プロジェクトの `.claude/settings.json` に対してプレビューします。他のキーを名指すリクエストは拒まれます。`--scope local` は同じキーを代わりに `.claude/settings.local.json` に計画します(リンクされたワークツリーのセッションについて Claude Code がこちらも読むファイルです)。`--keep-owned` は名前のなかった MoAI 所有のキーを所有値のまま保つので、ひとつのキーを設定しても別のキーが消えることはありません。`moai claude-settings-apply` がプレビューを書きます。競合の plan は確認トークンを提示し、既存のファイルを設定のバックアップフォルダに残したうえで、あなたが確認したあとに競合するキーだけを置き換えます。

### キーファイルの Read 拒否規則

`moai secret-deny-plan <project>` が `Read` 拒否規則(一致するファイルへの Read ツールを拒む権限規則)を一覧します。Claude Code をプロジェクトのキーファイルから遠ざける規則に、`.claudeignore` の項目を規則として加えたもの — それぞれに一致するファイルと、行き先の設定ファイルが付きます。ファイルは名前で一致し、開かれることはありません。規則は `--pick <rule>` で選びます(繰り返せます)。`--retire-claudeignore` を付けると、apply の最後のステップとして `.claudeignore` も設定のバックアップフォルダへ移ります — 削除されることは決してありません。`moai secret-deny-apply` が選ばれた規則だけを `permissions.deny` に加えます。他のすべてのキーと権限の項目はそのまま、元のファイルはバックアップフォルダに残ります。

### MoAI フックセット

`moai hooks-plan --host claude <project>` が Claude Code 向けの MoAI フックセットをプレビューし、`moai hooks-apply` がそれをプレビューのダイジェストで書きます。このセットはホストのフックイベントを MoAI のランナーに結線します。ツール呼び出しを実行前にチェックする **PreToolUse** ガード(禁止パスのチェックはその一部です — [プロジェクトのセットアップ](/ja/workflow/project-setup/) 参照)、セッション開始のチェック、observe と検証のイベント。インストールされた設定が呼ぶ仕事は 2 つの内部コマンドがします。`moai hook-receipt` がホストのフック入力からレシートの行をひとつ記録し、`moai hook-dispatch` が MoAI フックの仕事をひとつ実行してホストのネイティブな答えを表示します。手で実行することはほとんどないでしょう。`moai hooks-revert --receipt <id>` が、確認済みのひとつの update が適用したフック層を、そのレシートから元に戻します。

知っておくべき update の規則がひとつあります。`moai update` はインストール済みのフックセットを書き直しますが、フックがないところにインストールは決してしません。先にセットをインストールしたプロジェクトは、新しいカバー範囲を拾うために `hooks-plan` と `hooks-apply` を(または `moai update` を)再実行します — その書き直しがないと、フックは `Read`、`Grep`、`Glob` の呼び出しを監視しません。

### Git フック

`moai git-hooks-plan <project>` が MoAI が `.git/hooks/` で管理する git フックをプレビューします。Go 世代のフック(ハッシュファイルとヘッダで認識します)が退職し、出荷される Rust のフックテキストが空いている名前にインストールされ、MoAI の印のないすべてのフックはバイト単位でそのまま残ります。`moai git-hooks-apply --confirm-git-hooks <token>` がそのプレビューを正確に実行します — 退職したフックは `.git/hooks/moai-retired-<stamp>/` に移り、決して削除されません — そして `moai git-hooks-revert <stamp>` がそれを戻します(戻すのは、この機能がインストールしたフックか、もともと存在しなかったものだけです)。

### Go 時代の清掃

Go 世代の部品をまだ抱えたプロジェクトを清掃するのが 2 つの組です。`moai go-hooks-plan` と `go-hooks-apply` が `.claude/hooks/moai/*` スクリプトを実行するフックエントリを置き換え(スクリプトはアーカイブされ、決して削除されません。他のツールのエントリは plan を止めます)、`moai go-settings-plan` と `go-settings-apply` が `.claude/settings.json` から Go の `.moai/` 参照を取り除きます。Go のスクリプトを正確に指しているステータス行や plans ディレクトリは清掃され、ひと文字でも違う値はあなたのものとして名指しされるだけです。どちらにも `revert` が付きます。これらは Go 世代から離れるためのものです — [Go 世代からの移行](/ja/start/migrate-from-go/) 参照。

### AGENTS.local.md のマージ

`moai agents-merge-plan` が、プロジェクトの `AGENTS.local.md` のテキストを `CLAUDE.local.md`(Claude Code が読む個人ファイル。git の外に保たれます — plan は git が無視しているかどうかを報告し、無視していないときは無視の行を提示します)にマージする様子をプレビューします。テキストは `CLAUDE.local.md` の末尾に置かれ、存在しなければ作られます。認証情報の形をした行があると plan が止まります。`moai agents-merge-apply` がマージを実行し、`moai agents-merge-revert` がそれを元に戻します。`AGENTS.md` や `AGENTS.local.md` を持つプロジェクトでは、`--pick move`、`--pick leave`、`--pick remove-originals` が代わりにその選択をプレビューします — 書くファイルすべて、コピーするテキスト、拒まれる理由まで。CLAUDE ファイルがそのどれかを取り込んでいるところでは、`move` のプレビューが取り除く各ファイルと行も一覧します(`import-lines`)。Go 世代の `CLAUDE.md` のそばでは `remove-originals` か `move` だけが ready になれ、他の選択はすべて `blocked` と読まれます。

## HOME の設定

### ベースエージェント

`moai agents-home-plan <home> <package> <agents>` が 5 つの MoAI ベースエージェント(plan、research、impl、audit、docs — ワークフローが各ステップを任せる補助セッション)を、HOME のホストエージェントフォルダ(`~/.claude/agents`)へインストールする様子をプレビューします。プレビューはファイルごとに答えます。create、update、unchanged、preserved(あなたの編集)、conflict、remove_blocked。`moai agents-home-apply` がプレビューされた集合をインストールし、`moai agents-home-revert` がひとつのインストールを元に戻します。

### ルーティングの規則

`moai home-routing-plan <home> <package>` が `~/.claude` の中の MoAI ルーティングファイルをプレビューします。ランチャーがそれらを保持する唯一の場所です。`rules/moai.md` とフローの規則 `rules/moai-flow.md`(すべてのセッションを moai スキルに向ける 2 つの規則)は一緒に計画されます — create、merge、unchanged、conflict。`CLAUDE.md` の中の以前のルーティングブロックは `--remove-old-block` を付けたときだけ削除の候補になり、書かれないホストフォルダはそれぞれ理由付きで一覧されます。`moai home-routing-apply` がプレビューを書き、`moai home-routing-revert` がひとつの apply を元に戻します。

### 出力スタイル

`moai home-style-plan <home> <package>` が MoAI-Style の**出力スタイル**(Claude Code が自分の答えに適用する整形の規則)をプレビューします。Claude Code のスタイルファイルとその既定の `outputStyle` で、それぞれ create、merge、set、unchanged、conflict、skipped、blocked のどれか。`moai home-style-apply` がそれを書き、`moai home-style-revert` がひとつの apply を元に戻します。

## ステータス行

`moai statusline` が、標準入力のセッション JSON から Claude Code のステータス行を描画します。JSON 形式ではなく生のテキストを表示する、唯一の MoAI コマンドです。Claude Code が標準出力をそのまま見せるためで、常に終了コード 0 で終わります。2 行目に MoAI 項目が出ます。プロジェクトの適用世代がインストール済みビルドより古いとき、その項目は `🗿 <build> (🙏 update)` と読めます。`moai update` を適用するとビルドが再記録され、印は消えます。幅が足りなくなると印は MoAI のバージョンとともに落ち、`statusline.yaml` の `moai_version` オプションが切れていると両方消えます。この世代が一度も適用していないプロジェクトと、Go 世代のプロジェクトは、以前の表示のままです。

## フックの拒否が設定を求めてくるとき

設定を名指すフックの拒否は、HOME 状態フォルダのフック設定ファイルを指します。`~/.moai/hook-config.toml`。マシンに古い `~/.moai/config` ファイルしか存在しないとき、拒否は代わりにそこへ書くように告げます。このファイルが有効にする規則 — プロジェクト外への書き込み、共有チェックアウトの保護など — は [プロジェクトのセットアップ](/ja/workflow/project-setup/) に一覧があります。

## 次に読むところ

[アップデートと復元](/ja/setup/update/) がこれらの部品を更新する update です。[プロジェクトのセットアップ](/ja/workflow/project-setup/) がフックセットが読むプロジェクトプロファイルです。
