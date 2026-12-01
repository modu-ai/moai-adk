---
title: 卡片
description: 本地卡片台账 — 一张卡片、一个会话，从认领到落地。
sidebar:
  order: 3
source_blob: "51a939979357fffb271743ab8142db783471aec1"
---

工作以**卡片**为单位记录在项目的**台账**（由 `moai card` 命令读写的本地记录）中。卡片的正文、验收标准、备注和预留就是它的状态 — 这就是卡片的全部。GitHub 承载发布、CI 和发布门禁；它不是台账。一张卡片同一时间只由一个会话处理：同一会话的另一张卡片还开着时，后续切片不会开始。

## 生命周期

```mermaid
flowchart LR
    draft["draft<br/>正文已写"] --> ready["ready<br/>标准已写"]
    ready --> active["active<br/>已认领，预留持有中"]
    active --> review["review<br/>已递交待审计"]
    review --> done["done<br/>已落地并关闭"]
```

只有落地会关闭卡片。递交备注或会话交还卡片，结束的只是那个会话在这张卡片上的工作，而不是卡片本身。

## 认领并持有卡片

`moai card next` 点名一张正文和标准都已写好的卡片。`moai card take <card> --scope <p> --worktree <w> --branch <b>` 预留它：**预留**（reservation，对卡片持有的认领，保存在台账中）回答一个 **generation**（这次预留的版本号），持有卡片的**写入范围**（会话可以修改的路径），并在一份可能过期的**租约**（lease）下运行。所有权就是这份预留 — 绝不是本地文件、消息或屏幕上的一个空闲窗口。

每次写入都先过门禁：在会话写入路径之前，`moai card check <card> --generation <g> --path <p>` 必须允许该路径。长时间等待之前，用 `moai card renew <card> --generation <g> --lease-secs 86400` 续租。有三个命令可以调整一份存活中的预留：`moai card reopen <card> --generation <g>` 为后续工作重新打开卡片；`moai card give-back <card> --path <p>` 在卡片不再需要范围中的某些路径时把它们交还；而共享文件 — 不止一张卡片可能想要的文件 — 从不放进任何范围：`moai card line-lease` 为一次短写入租用它的具体行，用完立即把租约还回去。

## 备注、协议行与标准

`moai card note` 向卡片追加一条备注；备注是报告、决策和拒绝（refusal）存放的地方。三种协议行有固定形状：

- `LANE-BLOCKED kind=decision` — 通道记下它需要的决策、候选项和默认项，然后等待；它从不通过同侪会话提问。
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 启动独立评审的递交。备注只是通知；台账才是裁决。
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — 通道的完工行，在备注之后发送一次。

一条标准只有带着证据、通过命令才能标记为已满足：`moai card criterion <card> <n> --generation <g> --met --evidence <ref>`。一份文档、一条消息或另一个代理的口头说法标记不了任何东西。

## 交还卡片

`moai card submit <card> --generation <g>` 是通道的交还动作。它检查预留的工作树是否干净、是否在分支 tip 上、是否没有未决的标准；运行快速门禁 — 空白字符、格式化、表格、trailer；运行一次 `moai check affected --card`，并依据回执写 READY 备注，首行 `LANE-READY-INTEGRATION <card> head=<40hex>`；然后把卡片送入评审并交还它的路径。`moai card review <card> --generation <g>` 跳过这套机制，直接把已认领的卡片送入评审，并用 `--keep` 留住点名的路径。持有人已消失的预留由 leader 清理：`moai card release <card> --generation <g> --by leader --reason <what was found>` 把一份过期的预留结束为 `released` 状态，并把卡片退回 ready — 而一张已有通过判定的评审卡片会拒绝这种结束方式，因为它应该被落地。

审计者 — 没有写过该变更的会话 — 用 `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"` 亲自记录判定（tier 取 0 到 2，是变更路径所要求的审计深度）。leader 用 `moai card land <card> --head <40hex> --by leader` 落地一个已审计的 head：对集成分支做一次 compare-and-swap（只有当分支仍指向该命令上次看到的位置时才移动），并在同一次调用中关闭卡片。`moai card land-batch C-n=<head> … --by leader` 把两到四个已审计的 head 在一个批次里落地。

## 台账周边

- `moai ledger-status` 显示项目的台账状态。
- `moai ledger-register-plan` 预览登记项目台账，`moai ledger-register-apply` 创建预览的那个 — 又是 plan → apply 的形状：预览不写入任何东西，apply 只写预览过的内容。
- `moai card-import-plan` 预览把宿主的开放 issue 导入为卡片；`moai card-import-apply` 执行导入，且只导入预览过的集合。
- `moai card-summary-plan` 预览卡片将要发到其 issue 的摘要；`moai card-summary-apply` 发布它，只发一次。
- `moai ledger-recover-plan` 预览对损坏项目台账的恢复；`moai ledger-recover-apply` 精确执行预览过的修复。
- `moai scope-check` 检查一个写入范围（`--task` 会记录它）。

## 接下来该看哪里

[Leader 与通道会话](/zh/workflow/team/)讲会话之间如何分配卡片；[评审与合并](/zh/workflow/review-and-merge/)讲递交之后的审计。
