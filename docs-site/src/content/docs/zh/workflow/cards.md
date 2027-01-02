---
title: 卡片
description: 一张卡片，一个会话 — 从本地台账领卡，在范围之内写，交回评审。
sidebar:
  order: 3
source_blob: "e1abae0c8e04f46b25464b66073b719a815a9b10"
---

工作以项目**台账**（`moai card` 命令读写的本地记录）里的**卡片**来跟踪。卡片的正文、验收标准、笔记和预留就是它的状态；卡片指向的 SPEC 是设计。GitHub 承载发布、CI 和发布门禁，但不是台账。一张卡片，一次只由一个会话来做。

## 一张卡片的旅程

`moai card next` 按名字报出现在该做的卡片：本会话已经持有的排前面，没有就是台账里第一张 ready 卡片。`moai card take <card> --scope <p> --worktree <w> --branch <b>` 预留它，你在那个工作树里干活。做完后 `moai card submit <card> --generation <g>` 把卡片置为评审（`review`）状态，在那里等待落地。关闭卡片的是落地（`moai card land <card> --head <40hex> --by leader`，批量时用 `moai card land-batch` 和 `moai card land-queue`），已经证明落地的卡片也可以用 `moai card finish` 关闭。`moai card done` 关闭没有未完成标准的评审中卡片：在 NeXT-Flow 里要求已落地的 head 包含在集成分支中，其他流程里要求关联了已合并的 pull request。提交是把卡片交回去，不是关掉它。

## 预留与写权限

**预留**（台账里记录的、你握着的所有权）就是所有权：它报出一个 **generation**（这份预留的版本号），握着 **write scope**（持有者可以改的路径），并运行在会到期的**租约**之下。每次写入都先过资格检查：`moai card check <card> --generation <g> --path <p>` 必须对该路径回答 `allowed: true`，才能写。长时间等待前先续租：`moai card renew <card> --generation <g> --lease-secs <秒>`（60–86400）。`moai card reopen` 把评审中的卡片收回 active；`moai card give-back <card> --generation <g> --path <p>` 把范围里的路径交回；共享文件（多张卡片都可能想要的文件）从不整份预留 — `moai card line-lease <card> --generation <g> --path <p> -- <命令>` 只为一条命令租下，用完立刻还。

## 笔记、协议行、标准

`moai card note <card> --kind <kind>` 追加笔记（文本走标准输入）；kind 是 `decision`、`report`、`observation`、`comment`。笔记只增不改不删。任何会话都可以追加，但有两种只能由已登记的 leader 会话来写：以 `REJOIN ` 开头的笔记，以及带有 `withdraw-criteria:` 行的笔记。决定由不持有卡片的会话来回答。`moai card inbox` 列出还在等 leader 的通道笔记。三行协议有固定的形状：

- `LANE-BLOCKED kind=decision` — 通道把需要的决定、选项和默认值记下来，等着。
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 提交；需要评审时由它启动。笔记是通知，台账说了算。
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — 通道的完工行，笔记之后只发一次。

首行交回头部的笔记（`LANE-READY-INTEGRATION <card> head=<40hex>`、`REPAIRED`、`READY `）只有在该头部的工作树握着检查结果时才会被保存 — `target/check-affected-<head12>/summary.txt` 以 `result=PASS` 结尾 — 且正文带着一行 `leftovers:`，写明通道无法清走的东西（没有就写 `leftovers: none`）。头部长度不同是故意的：笔记带完整的 40 字符头，`LANE-DONE` 行带它的 10 字符短形。标准只有用命令和证据才能标 met：`moai card criterion <card> <n> --generation <g> --met --evidence <ref>`，撤销则用 `--withdraw --reason <text>`；文档或别的会话说了算不算数。

## 交回卡片

`moai card submit <card> --generation <g>` 就是交回。它检查预留的工作树是否干净、在分支顶端、没有开着的标准，跑快速门禁（`diff_check`、`fmt`、`ops_rustfmt`、`tables`、`trailers`），然后引用同一 head 和 base 的通过检查结果，或者跑一次 `moai check affected --card`。它写 READY 笔记，把卡片送进评审，把路径交回；任何一步失败，台账保持原样。`moai card review <card> --generation <g>` 不带那套机制地把持有的卡片送去评审，`--keep` 点名的路径为评审保留。收尾失效预留是 leader 的事 — `moai card release <card> --generation <g> --by leader --reason <r>` — 带着通过判定的评审中卡片会拒绝它：它应当被落地。判定本身由没写过这个变更的会话用 `moai card verdict` 记录；[Review and merge](/zh/workflow/review-and-merge/) 两者都讲。

leader 可以把等待中的卡片一次落地：`moai card land-queue --by leader` 读取评审中的卡片，挑出符合条件的头，按 2 到 8 个一组，逐组落地。不符合条件的头会连同原因列出来，卡片仍停在评审中。

已经落地但还有未完成标准的卡片，用 `moai card split <card> --head <40hex> --by leader` 拆分：未完成的标准移到一张新的 draft 卡片，旧卡片凭这次落地关闭。没有任何 met 标准的卡片不关闭，而是 withdraw；租约还在时不会执行。预留已经是 `released` 的评审中卡片也可以拆分；这时只有 leader 能做，移走的标准上的评审人暂缓不会带到新卡片。如果要撤销被暂缓的标准而不是移走它，由 leader 运行 `moai card finish <card> --head <40hex> --by leader --withdraw <N>=<reason>`：理由里写该卡片某条 `USER-DECISION` 笔记的编号，只有当那条笔记含有 `withdraw-criteria: <N>` 行时，暂缓才会解除。这次调用会关闭卡片，因此其余每个 `open` 标准都要在同一次调用中给出 `--met <N>=<ref>`；只要还有其他暂缓，调用仍会被拒绝。通过 `card import` 导入的笔记不能解除暂缓。

当卡片不是 `active` 或 `review`、没有未完成的标准、有被判定暂缓的 `met` 标准、预留为 `released` 而 `--by` 不是 `leader`，或没有任何 `met` 标准而租约仍在时，`card split` 不移动任何内容，也不新建卡片。当拆分要做的关闭会被拒绝（git 无法确认 head 已在集成分支内、卡片处于 HOLD、落地的判定检查拒绝该 head），或之前从这张卡片拆出的卡片没有包含全部未完成的标准时，同样如此。某次运行中途停止后再运行一次，剩下的标准移到那次运行建好的卡片，而不是第二张。当 `--by` 不是 `leader`、与 `--release-hold` 或证据选项同用、卡片不改动仓库、git 无法证明落地（仅有已合并的 PR 链接不够）、理由中没有该卡片任何 `USER-DECISION` 笔记的编号、卡片处于 HOLD 或判定检查拒绝该 head，或评审人暂缓了该标准而所指笔记中没有通过 `card note` leader 检查的 `withdraw-criteria: <N>` 行时，`card finish --withdraw` 不写入任何内容。在该检查记录出现之前写的笔记或导入的笔记不会解除暂缓，请写一条新的。

用 pull request 合并的团队，在卡片上记录这次合并：`moai card pr` 关联 pull request，`moai card done` 关闭卡片。任何代码托管平台（包括 Azure DevOps）上已合并的 pull request，都用 `moai card pr <card> --generation <g> --merged-url <url> --merge-commit <sha>` 记录。它不调用托管平台：合并提交必须是本仓库中、且集成分支已包含的提交。

## 车道状态

`moai card status` 为每条已登记的车道和每张处于 `active` 或 `review` 的卡片打印一行，例如 `agent-saul C-1103 running · 12m · last activity 1m ago · next: submit`；等待远程运行时附上运行链接。阶段有 `done`、`blocked`、`ci`、`local_test`、`merge_wait`、`review_wait`、`running`、`ended`、`not_started`、`idle`、`unknown`。`unknown` 表示证据读不到或不存在，不代表工作停了；行里会写出读不到的来源。leader 的 `DISPATCH <card>` 笔记没有对应预留时，行里会标出。该命令只读。`--watch` 定期读取（`--every <秒>`），只在车道的阶段、等待原因或卡片变化时打印。

## 台账周围

- `moai ledger-status` — 台账的状态，只读。台账本身不在仓库里，而在你 home 的 MoAI 状态（`~/.moai`）里 — 这也是 GitHub 不是台账的原因之一。
- `moai ledger-register-plan` / `moai ledger-register-apply` — 预览创建台账，然后按预览原样创建。
- `moai ledger-recover-plan` / `moai ledger-recover-apply` — 预览受损台账的恢复，然后只应用那份恢复。
- `moai card-import-plan` / `moai card-import-apply` — 预览把宿主的开放 issue 变成卡片，然后只导入预览过的那批。
- `moai card-summary-plan` / `moai card-summary-apply` — 预览卡片会贴到 issue 的摘要，然后贴一次。

## 接下来

[Leader and lane sessions](/zh/workflow/team/) 把卡片分给各会话；[Review and merge](/zh/workflow/review-and-merge/) 是评判提交的那场评审。
