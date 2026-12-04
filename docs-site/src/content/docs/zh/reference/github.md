---
title: GitHub
description: GitHub 模板、CI 工作流文件、标签、claim、合并列车和审计状态 — GitHub 承载发布、CI 和门禁；工作台账留在本地。
sidebar:
  order: 1
source_blob: "53d96fb2b70f99532faf3517eb721bee480dd98e"
---

GitHub 在 MoAI 中的职责很窄：承载发布、CI 和发布门禁。工作本身不在那里跟踪 — 工作台账是项目的本地卡片（见[卡片](/zh/workflow/cards/)）。本仓库自己的安排显示了这种分工：一条受保护分支规则集要求先有带状态检查的 pull request，任何东西才能合并；而 `moai/audit` 状态 — 由 `forge-audit-status` 发布在一个确切的提交上 — 记录一个已审计的 head 通过了它的门禁。通道从台账里处理卡片；GitHub 只通过 pull request 看到变更。

本页几乎每个命令都是只读或带预览的写入：读取只用 GET；写入要么以 plan → apply 对发出（**plan** 打印预览且不写入任何东西；**apply** 只写入预览的集合，且必须带预览的 digest），要么在发送之前作为 intent 记录下来。

## 模板、CI 文件与标签

- `moai github-plan <PROJECT>` 从标准输入上的一个有类型请求预览项目的 GitHub 模板（`github_issues` 为选择加入）；`moai github-apply` 带着 plan digest 写入预览的模板。
- `moai project-ci-plan <PROJECT>` 预览 MoAI 生成的 CI 工作流文件：它从项目 profile 中保存的答案和声明检查出发，规划每个文件，并与磁盘上的文件及其记录的基线比较 — created、merged、unchanged，或保留原样的 conflict — 并打印月度成本估算和 plan digest。早先 apply 写过、而现在的答案不再产出的文件显示为 stale，只有当其路径在 `remove` 中且此后未变时才会移除。`moai project-ci-apply` 写入预览。
- `moai labels-plan <PROJECT>` 预览从 `.github/moai/labels.yml` 同步项目的 GitHub 标签；它只用 GET 读取，从不删除标签。`moai labels-apply` 应用预览；`moai labels-check --repo <OWNER/REPO> <PROJECT>` 报告标签违反该文件所声明的轴规则的开放 Issue — 恰好一个 `type:*`、恰好一个 `priority:*`、一到两个 `area:*`，且没有未列出或已退役的。

## claim：一个 Issue，一个持有人

**claim** 是会话预留的任务 — 卡片预留的 GitHub 侧孪生，因此两条通道绝不会同时处理一个 Issue。持有人恰好发一条 claim 评论，此后的每一步都对照它验证：

- `moai claim-acquire <PROJECT>` 认领任务：它恰好发一条 claim 评论，背后是同宿主的日志串行化，重试不可能发两次，并以任务键为这条记录的键。
- `moai claim-verify <PROJECT>` 在提交或推送之前重新验证 claim 所有权 — 以参数形式（`--issue N --comment ID --lane NAME`），或在 `--hook` 下作为宿主的 PreToolUse 检查，其拒绝以 2 退出。无法验证 claim 的提交不会发生。
- `moai claim-timeout-check` 在另一条通道可以按超时接管 claim 之前检查三个接管条件：持有人的租约已过期，点名该 claim 的请求者评论已 1800 秒没有得到答复，持有人已 7200 秒没有任何活动。三个条件都成立时，它打印 `met`、每个条件的证据和移交行；读取失败是 `uncertain`；它不发布任何东西。
- `moai claim-expired <PROJECT>` 列出租约已结束的开放 claim，过期最久的在前 — 只是列表：接管仍需要超时检查和移交行。
- `moai claim-show --task <TASK>` 显示当前 claim 记录；`moai claim-release --task <TASK> --epoch <EPOCH>` 把活跃 claim 以 cancelled 关闭；`moai claim-handoff` 是显式的 leader 移交，在以 `handed_off` 关闭 claim 之前做存活探测和工作树证据；`moai claim-link` 把你的活跃 claim 指向你实际工作所在的工作树和分支 — 路径和分支从 git 读取，从不手工输入 — 让钩子检查守护你在那里的提交。
- `moai audit-claim-stale <PROJECT>` 列出留在已关闭 pull request 上的审计预留 — 一个 final head 仍带着 `moai-audit-claim:` 行、却没有该 head 的判定行 — 让过期的预留可见，而不是被悄悄忘掉。

## 队列与合并列车

`moai queue-free <PROJECT>` 列出通道可以认领的开放卡片，只用 GET 从 GitHub 读取。每个开放 Issue 归入一个桶 — `free`、`expired`、`unjudged`、`reserved`、`claimed`、`held`、`epics`、`blocked` — 而 `startable_count` 只数通道现在就能开始的工作，因此过期 claim 和正文写着 HOLD 的卡片被单独列出。`moai queue-query <PROJECT>` 从 leader 的置顶 Issue 评论读取合并列车 — 等待落地的 head 的有序队列。

`moai close-check --repo <OWNER/REPO> <ISSUE>` 回答一个 Issue 是否可以关闭：首行为 `CLOSE-TABLE #<n>` 的最新评论必须载有一张标准表，每行都已满足且后面跟着证据，且没有开放的 pull request 认领该 Issue。判定为 `close`、`keep_open`、`no_table`、`already_closed` 和 `uncertain`；一次 GraphQL 请求，不写入任何东西。

## 时间与等待

`moai card-times` 从标准输入的请求读取 1 到 50 张卡片及其 pull request 的服务器时间：每张卡片的派工时间、首次认领和 `pr-wait:` 行；每个 pull request 何时打开、变为 ready、排队并运行 CI、被预留并做审计判定、被修复并合并。每个阶段是 `observed`（一个服务器时间）、`absent` 或 `unknown` — 只有当两端都被观察到时，一段区间才有长度，因此流程计时保持诚实。`moai wait --repo <OWNER/REPO> <KIND>` 等待某个条件在 GitHub 上成立 — `ci`（一个 head 的每个工作流运行已完成）、`comment`（新评论，可选带前缀行）或 `pr`（pull request 离开该 head 或已关闭）— 用条件请求轮询，一次一个，超时则应答 `matched: false`。

## Pull request

`moai pr-body-render <PROJECT>` 渲染一个 claim 的 pull request 正文：ref、确切 SHA、检查回执和操作标记，让 PR 正文从记录组装而不是重打一遍。`moai pr-confirm <PROJECT>` 记录 pull request 的确认 — 它确认 `pr_create` intent，并把 claim 记录移到 `pr_ready`。

## 外部写入

对 GitHub 的写入不容许猜测，发送前后都会留下记录：`moai effect-intend` 在发送之前记录 intent — 包括 payload digest；`moai effect-confirm` 在写入返回后确认它，或把它标记为 uncertain；`moai effects-reconcile` 凭稳定标记把 uncertain 的那些与远端对账，只读取，从不重建。没有外部动作在无记录的情况下发出，也没有东西为了确认而被发送两次。

## forge 辅助命令

**forge** 是 MoAI 对托管仓库一侧的称呼 — 这里是 GitHub。四个命令直接操作它：`moai forge-read <PROJECT>` 把 Issue 和评论读取为任务（只用 GET；它的轮询状态在 `<PROJECT>/.moai-cli/forge/poll-state.json`，上一世代的文件夹 — 见[文件与文件夹](/zh/reference/files/)）；`moai forge-links-probe <PROJECT>` 探测子 Issue 和依赖 API 对一个 Issue 是否可用，并规划链接 — API 写入 intent，或 `Parent:`/`Blocked-By:` 正文行；`moai forge-report` 在其 Issue 上创建或更新一次运行的那一条报告评论，大输出改为工件引用而不是正文；`moai forge-audit-status` 把 `moai/audit` 提交状态发布在一个确切的 SHA 上 — 发布门禁要求的状态。

## 接下来该看哪里

[卡片](/zh/workflow/cards/)是这些命令镜像到 Issue 上的本地台账，[评审与合并](/zh/workflow/review-and-merge/)是 `forge-audit-status` 发布其判定的审计轮。
