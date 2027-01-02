---
title: カード
description: カード 1 枚、セッション 1 つ — ローカル台帳から受け取り、スコープの中で書き、レビューへ返します。
sidebar:
  order: 3
source_blob: "e1abae0c8e04f46b25464b66073b719a815a9b10"
---

作業は、プロジェクトの**台帳**（`moai card` コマンドが読み書きするローカル記録）の**カード**として追跡されます。カードの本文・受け入れ基準・ノート・予約がその状態であり、カードが指す SPEC が設計です。GitHub はリリース・CI・リリースゲートを担うだけで、台帳ではありません。カード 1 枚は、一度に 1 セッションが作業します。

## カード 1 枚の旅

`moai card next` が、今作業すべきカードを名前で呼びます: このセッションがすでに持っているものが先、なければ台帳の最初の ready カード。`moai card take <card> --scope <p> --worktree <w> --branch <b>` で予約し、そのワークツリーで作業します。作業が終わったら `moai card submit <card> --generation <g>` がカードをレビュー(`review`)状態にし、カードはそこでランディングを待ちます。カードを閉じるのはランディング(`moai card land <card> --head <40hex> --by leader`、バッチなら `moai card land-batch` と `moai card land-queue`)で、ランディングが証明されたカードは `moai card finish` でも閉じられます。`moai card done` は、未達の基準がないレビュー中のカードを閉じます。NeXT-Flow ではランディングされた head が統合ブランチに含まれていること、それ以外のフローではマージ済みプルリクエストが紐づいていることが条件です。提出はカードを返すことではあって、閉じることではありません。

## 予約と書き込みの権利

**予約**（台帳に記録される、持っている所有権）が所有です: 予約は **generation**（その予約のバージョン番号）を返し、**write scope**（持っている人が変えられるパス）を握り、終わるかもしれない**リース**の下で動きます。すべての書き込みは、まず権利検査を通ります: `moai card check <card> --generation <g> --path <p>` がそのパスを許可（`allowed: true`）してはじめて書けます。長い待ちの前にはリースを更新します: `moai card renew <card> --generation <g> --lease-secs <秒>`（60–86400）。`moai card reopen` はレビュー中のカードを active に戻し、`moai card give-back <card> --generation <g> --path <p>` はスコープのパスを返し、共有ファイル（複数のカードが欲しがるかもしれないファイル）は丸ごと予約しません — `moai card line-lease <card> --generation <g> --path <p> -- <コマンド>` が 1 コマンドの間だけ貸して、すぐ返します。

## ノート、プロトコル行、基準

`moai card note <card> --kind <kind>` がノートを付け加えます（テキストは標準入力）; kind は `decision`・`report`・`observation`・`comment` です。ノートは追記のみで、変更も削除もできません。どのセッションでも追加できますが、次の 2 種類は登録されたリーダーのセッションだけが書きます: `REJOIN ` で始まるノートと、`withdraw-criteria:` の行を含むノートです。決定への回答は、カードを握っていないセッションが書きます。`moai card inbox` がリーダーを待っているレーンのノートを一覧します。プロトコル行の 3 つは形が決まっています:

- `LANE-BLOCKED kind=decision` — レーンが必要な決定と選択肢、既定値を記録して待ちます。
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 提出です。レビューが必要な場合はここから始まります。ノートは通知であり、台帳が決めます。
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — レーンの完了行、ノートの後に一度だけ送ります。

最初の行がヘッドを返すノート（`LANE-READY-INTEGRATION <card> head=<40hex>`、`REPAIRED`、`READY `）は、そのヘッドのワークツリーがチェック結果を握っているときだけ保存されます — `target/check-affected-<head12>/summary.txt` が `result=PASS` で終わり — 本文が、レーンが片付けられなかったものを書いた `leftovers:` の 1 行（なければ `leftovers: none`）を載せているときです。ヘッドの長さが違うのは意図です: ノートは 40 字の完全なヘッドを、`LANE-DONE` 行はその 10 字の短い形を載せます。基準は、コマンドと証拠でのみ met と付けられます: `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`、取り下げる場合は `--withdraw --reason <text>`; 文書や別セッションの言葉で何も付けられることはありません。

## カードの返却

`moai card submit <card> --generation <g>` が返却です。予約されたワークツリーがきれいでブランチの先端にあり、開いた基準がないことを検査し、高速ゲート（`diff_check`・`fmt`・`ops_rustfmt`・`tables`・`trailers`）を回してから、同じ head・base の通ったチェック結果を引用するか、`moai check affected --card` を一度回します。READY ノートを書き、カードをレビューへ送り、パスを返します; 1 ステップでも失敗すれば台帳は元のままです。`moai card review <card> --generation <g>` はその仕組みなしに持っているカードをレビューへ送り、`--keep` で名指したパスはレビューのために残します。終わったセッションの予約の片付けはリーダーの役目です — `moai card release <card> --generation <g> --by leader --reason <r>` — ただし通った判定の付いたレビュー中カードはこれを拒みます。ランディングされるべきだからです。判定そのものは、変更を書いていないセッションが `moai card verdict` で記録します; [Review and merge](/ja/workflow/review-and-merge/) がその両方を扱います。

リーダーは、待っているカードをまとめてランディングできます。`moai card land-queue --by leader` がレビュー中のカードを読み、条件を満たすヘッドを選んで 2〜8 個ずつまとめ、グループごとにランディングします。条件に届かないヘッドは理由とともに一覧に出て、カードはレビュー中のままです。

ランディング済みで未達の基準が残るカードは、`moai card split <card> --head <40hex> --by leader` で分割します。未達の基準は新しい draft カードに移り、元のカードはランディングを根拠に閉じます。met の基準が 1 つもないカードは、閉じる代わりに withdraw します。ただし、リースが有効な間は行いません。予約がすでに `released` になっているレビュー中のカードも分割できます。その場合はリーダーだけが実行でき、移した基準にかかっていたレビュアーの保留は新しいカードに引き継がれません。保留中の基準を移さずに取り下げるには、リーダーが `moai card finish <card> --head <40hex> --by leader --withdraw <N>=<reason>` を実行します。理由にはそのカードの `USER-DECISION` ノートの番号を書きます。保留が解除されるのは、そのノートに `withdraw-criteria: <N>` の行がある場合だけです。この呼び出しはカードを閉じるため、残りの `open` の基準すべてに同じ呼び出しで `--met <N>=<ref>` を指定する必要があり、ほかの保留が残っていれば拒否されます。`card import` で取り込んだノートでは保留は解除されません。

`card split` は、カードが `active` でも `review` でもない、未達の基準がない、判定が保留している `met` の基準がある、予約が `released` なのに `--by` が `leader` でない、`met` の基準がないのにリースが有効、のいずれかの場合は、何も移さずカードも作りません。分割が行うはずのクローズが拒否される場合(git が head を統合ブランチ内に確認できない、カードが HOLD、ランディングの判定チェックが head を拒否する)と、以前このカードから分割したカードが未達の基準をすべて持っていない場合も同じです。途中で止まった実行のあとにもう一度実行すると、残りの基準は 2 枚目ではなく、その実行が作ったカードに移ります。`card finish --withdraw` は、`--by` が `leader` でない、`--release-hold` や証拠オプションと一緒に使う、リポジトリを変更しないカードである、git がランディングを証明できない(マージ済み PR のリンクだけでは不足)、理由にそのカードの `USER-DECISION` ノートの番号がない、カードが HOLD、判定チェックが head を拒否する、レビュアーが保留した基準なのに指定したノートに `card note` のリーダー確認を通った `withdraw-criteria: <N>` 行がない、のいずれかの場合は何も書き込みません。その確認が記録される前に書いたノートや import したノートは保留を解除しないので、新しいノートを書いてください。

プルリクエストでマージするチームは、そのマージをカードに記録します。`moai card pr` がプルリクエストを紐づけ、`moai card done` がカードを閉じます。Azure DevOps を含むどのホストのマージ済みプルリクエストも、`moai card pr <card> --generation <g> --merged-url <url> --merge-commit <sha>` で記録できます。ホストは呼び出しません。マージコミットは、統合ブランチに含まれるこのリポジトリのコミットである必要があります。

## レーンの状態

`moai card status` は登録されたレーンと `active`・`review` のカードごとに 1 行を出力します。例: `agent-saul C-1103 running · 12m · last activity 1m ago · next: submit`。リモート実行を待つ行には実行リンクが付きます。段階は `done`、`blocked`、`ci`、`local_test`、`merge_wait`、`review_wait`、`running`、`ended`、`not_started`、`idle`、`unknown` です。`unknown` は証拠が読めないか存在しないという意味で、停止を意味しません。読めなかったソース名が行に出ます。リーダーの `DISPATCH <card>` ノートに予約が続いていない場合は行に表示されます。読み取り専用です。`--watch` は定期的に（`--every <秒>`）読み、レーンの段階・待ち理由・カードが変わったときだけ出力します。

## 台帳のまわり

- `moai ledger-status` — 台帳の状態、読み取り専用。台帳そのものはリポジトリではなく、ホームの MoAI 状態（`~/.moai`）にあります — GitHub が台帳でない理由のひとつです。
- `moai ledger-register-plan` / `moai ledger-register-apply` — 台帳の作成をプレビューし、プレビューした通りに作ります。
- `moai ledger-recover-plan` / `moai ledger-recover-apply` — 壊れた台帳の復旧をプレビューし、その復旧だけを適用します。
- `moai card-import-plan` / `moai card-import-apply` — ホストの開いた issue のカードへの取り込みをプレビューし、プレビューしたセットだけを取り込みます。
- `moai card-summary-plan` / `moai card-summary-apply` — カードが issue に投稿する要約をプレビューし、一度だけ投稿します。

## 次は

[Leader and lane sessions](/ja/workflow/team/) がカードをセッションたちに分け、[Review and merge](/ja/workflow/review-and-merge/) が提出を判定するレビューです。
