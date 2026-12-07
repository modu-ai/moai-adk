---
title: 卡片
description: 本地卡片台账 — 一张卡片、一个会话，从认领到落地。
sidebar:
  order: 3
source_blob: "92486cb0778020f43c64bd4f1729c7be8aad3ecc"
---

工作以**卡片**为单位记录在项目的**台账**（由 `moai card` 命令读写的本地记录）中。卡片的正文、验收标准、备注和预留就是它的状态。卡片所指的 SPEC 是设计。GitHub 承载发布、CI 和发布门禁；它不是台账。一张卡片同一时间只由一个会话处理：同一会话的另一张卡片还开着时，后续切片不会开始。

## 生命周期

```mermaid
flowchart TD
    draft["draft<br/>卡片已添加"] --> ready["ready<br/>可以认领"]
    ready --> active["active<br/>已认领，持有预留"]
    active --> review["review<br/>已提交，等待独立评审"]
    review --> done["done<br/>已落地并关闭"]
    review -->|"card reopen"| active
    active -->|"card release"| ready
```

只有落地才会关闭卡片。提交备注，或会话交还卡片，只是结束该会话对它的工作，并不结束卡片本身。

## 认领卡片并持有

`moai card next` 指出现在要处理的卡片：先是本会话已持有的，否则是第一张 ready 的卡片。`moai card take <card> --scope <p> --worktree <w> --branch <b>` 预留这张卡片。**预留**（记录在台账里、对卡片持有的占有声明）会返回一个**代数**（该预留的版本号），持有卡片的**写入范围**（会话可以修改的路径），并处于一个可能到期的**租约**之下。所有权就是预留，绝不是本地文件、一条消息或屏幕上一个空闲的窗口。

每次写入都要先过门禁：会话写某个路径之前，`moai card check <card> --generation <g> --path <p>` 必须允许该路径。长时间等待之前，用 `moai card renew <card> --generation <g> --lease-secs 86400` 续租（60 到 86400 秒）。还有三个命令用来调整一个有效的预留。`moai card reopen <card> --generation <g>` 把处于评审中的卡片退回 active，`moai card give-back <card> --generation <g> --path <p>` 在卡片不再需要时交还范围内的路径，而共享文件（可能有多张卡片想要、列在项目配置里的文件）从不整个预留：`moai card line-lease` 把它借出，只供一条命令使用，用完立刻归还。

## 备注、协议行和标准

`moai card note <card> --kind <kind>` 把标准输入的文本追加为一条备注。kind 是 `decision`、`report`、`observation` 或 `comment`。备注只增不改不删，任何人都可以追加，所以决策可以由不持有该卡片的会话来回答。`moai card inbox` 列出仍在等待 leader 的通道备注。三条协议行有固定的形式：

- `LANE-BLOCKED kind=decision` — 通道记录它需要的决策、选项和默认值，然后等待；它从不通过对等会话去问。
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 启动独立评审的提交。备注只是通知，由台账裁定。
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — 通道的完成行，在备注之后只发一次。

交还 head 的备注（`LANE-READY-INTEGRATION`、`REPAIRED` 或 `READY `）只有在该 head 的工作树里存在检查结果 `target/check-affected-<head12>/summary.txt`（含 `result=PASS`），且正文有一行 `leftovers:` 时才会保留。否则 `moai card note` 会拒绝它，什么也不写。

标准只有在有证据时才用命令标记为满足：`moai card criterion <card> <n> --generation <g> --met --evidence <ref>`；也可以用 `--withdraw --reason <text>` 撤回。一份文档、一条消息或另一个代理的说法，都不会标记任何东西。

## 交还卡片

`moai card submit <card> --generation <g>` 是通道的交还动作。它检查预留的工作树是干净的、位于其分支末端，且没有遗留的未满足标准。它运行快速门禁（`diff_check`、`fmt`、`ops_rustfmt`、`tables` 和 `trailers`），然后引用同一 head 与 base 上已通过的检查摘要，或运行一次 `moai check affected --card`。它据此写出 READY 备注（首行 `LANE-READY-INTEGRATION <card> head=<40hex>`），把卡片送去评审并交还路径。任何一步失败，台账都保持原样。`moai card review <card> --generation <g>` 不走这套流程，直接把已认领的卡片送去评审，`--keep` 指定的路径会留下。

持有者已不在的预留由 leader 来清理：`moai card release <card> --generation <g> --by leader --reason <what was found>` 把已过期的预留结束为 `released`，并让卡片回到 ready。带有通过判定的评审中卡片会拒绝这个操作，因为它应当被落地。

评审者是没有写过该变更的会话。评审者自己用 `moai card verdict` 记录判定，leader 用 `moai card land <card> --head <40hex> --by leader` 落地已评审的 head。两者都在[评审与合并](/zh/workflow/review-and-merge/)里。

## 台账周边

- `moai ledger-status` 显示项目的台账是否存在、模式版本，以及各状态下的卡片数量。它只读。
- `moai ledger-register-plan` 预览创建项目的台账，`moai ledger-register-apply` 创建预览过的那一个。预览不写任何东西，apply 只写预览过的内容。
- `moai ledger-recover-plan` 预览用已损坏台账中最好的可读副本构建新台账，`moai ledger-recover-apply` 只执行预览过的修复，并把损坏的文件以新名字保留下来。
- 对于把未完成工作放在 GitHub issue 里的项目，`moai card-import-plan` 预览把它们变成草稿卡片，`moai card-import-apply` 只导入预览过的那一组。导入之后，本地台账才是台账，不会关闭或修改任何 issue。`moai card-summary-plan` 预览卡片要发到其来源 issue 的摘要，`moai card-summary-apply` 把它只发一次。

## 接下来

[Leader 与通道会话](/zh/workflow/team/)讲会话如何分担卡片，[评审与合并](/zh/workflow/review-and-merge/)是提交之后的独立评审。
