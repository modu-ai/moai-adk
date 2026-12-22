---
title: GitHub
description: moai 命令在 GitHub 上做什么：模板、CI 工作流文件、标签、发布 pull request 及其 audit 状态、Issue claim。GitHub 承载发布、CI 和发布门禁；工作台账在本地。
sidebar:
  order: 1
source_blob: "90e99eae8bd00758baae4de1eef22c842a861ee7"
---

GitHub 在 MoAI 中的职责很窄：承载发布、CI 和发布门禁。GitHub 不是工作台账。工作台账是项目的本地卡片台账（见[卡片](/zh/workflow/cards/)）。卡片的正文、标准、笔记和预留就是它的状态，通道用 `moai card take` 领取卡片。

本仓库的 GitHub Actions 在这些时候运行检查：发布、发布演练（`candidate/release-dry-**`）、落地门禁（`candidate/land-**`），以及 `work_flow.card_check: actions` 时通道的卡片检查（`candidate/**`，Windows、macOS 的附加运行用 `candidate/os-**`）；卡片检查和落地门禁的分支在运行结束后删除。发布时，由人推送一个从已验证的本地顶端做出的分支 `release/v{head}.{yearweek}.{n}`。一条发布 pull request 发往 `main`：它启动 `audit-gate` 和 `check-guard` 两个检查，并启动一次独立评审，评审者是没写过其中任何提交的会话（见[评审与合并](/zh/workflow/review-and-merge/)）。不会按卡片或按通道提 pull request，推送到集成分支也不会在 GitHub 上运行任何东西。本页命令所处理的 pull request 就是这条发布 pull request。

本页几乎每个命令都是只读或带预览的写入。读取只用 GET。写入要么以 plan → apply 对发出（**plan** 打印预览且不写入任何东西；**apply** 只写入预览的集合，且必须带预览的 digest），要么在发送之前作为 intent 记录下来。

## 模板、CI 文件与标签

这些命令为项目写入文件和标签。

- `moai github-plan <PROJECT>` 从标准输入上的一个有类型请求预览项目的 GitHub 模板（`github_issues` 为选择加入）。`moai github-apply` 带着 plan digest 写入预览的模板。
- `moai project-ci-plan <PROJECT>` 预览 MoAI 为项目生成的 CI 工作流文件。它从项目 profile 中保存的答案和声明的检查出发，规划每个文件，并与磁盘上的文件及其记录的基线比较，结果是 created、merged、unchanged，或保留原样的 conflict。它还会打印月度成本估算和 plan digest。早先 apply 写过、而现在的答案不再产出的文件显示为 stale，只有当其路径在 `remove` 中且此后未变时才会移除。`moai project-ci-apply` 写入预览。
- `moai labels-plan <PROJECT>` 从 `.github/moai/labels.yml` 预览项目 GitHub 标签的同步。它只用 GET 读取，从不删除标签。`moai labels-apply` 应用预览。`moai labels-check --repo <OWNER/REPO> <PROJECT>` 报告标签违反该文件所声明的轴规则的未关闭 Issue：恰好一个 `type:*`、恰好一个 `priority:*`、一个或两个 `area:*`，且没有未列出或已停用的标签。

## 发布 pull request 与 audit 状态

- `moai audit-gate` 是同名 CI 作业做出的判定。它读取 pull request 的判定评论，并打印 `pass`、`fail` 或 `missing`。同一评审者发布了 FAIL、之后没有再给出 PASS 的，在每个层级都是 `fail`。在层级 1 和 2，`missing` 表示在这个确切的 head 上，没有由非 `Moai-Session:` 作者的评审者通道给出的 PASS。只有成员的评论才算数。带 `--pr` 时，它从 GitHub 读取 pull request（仅 GET）。它不发布任何东西。
- `moai release-audit-summary <PROJECT>` 读取本地 git 历史和台账，并打印 `audit-gate` 所读取的那一条评论：`base..head` 中每个 first-parent 提交一行，从旧到新，记录它所关闭卡片的判定（`PASS`）、被之后合入吸收的提交（`ABS`），以及每个没有通过判定的提交（`NONE`、`FAIL`）。默认运行只打印。`--post` 只发送评论一次，并且仅当同时给出 `--pr`、`--repo`、同一次运行的 `plan_digest` 和 `--permission-reference` 时才可以。
- `moai forge-audit-status` 在一个确切的 SHA 上发布 `moai/audit` 提交状态。在本仓库里，`audit-gate` 作业根据门禁的判定自己发布该状态：通过则为 success，否则为 failure。

## 卡片与 Issue

- `moai card-import-plan --from <FROM> --repo <REPO> <PROJECT>` 预览把宿主项目的未关闭 issue 变成本地台账卡片的操作。它只发送 GET 请求，不写入任何东西。`moai card-import-apply` 只有在宿主当前给出的 issue 仍带着预览的 `plan_digest` 时，才把它们写成 draft 卡片。不会预留任何东西，宿主上也没有 issue 被关闭或修改。
- `moai card-summary-plan --card <CARD> --to <TO> <PROJECT>` 显示卡片要发到它的 issue 或 pull request 上的确切文本，并附 `plan_digest`。它只读本地台账。`moai card-summary-apply` 把这段文本只发布一次：如果某位成员的评论已经带有该卡片的标记，它什么也不发布，并回答 `already_posted`。在这些命令中，只有它会向宿主写入。

## Issue claim 与 Issue 队列

这些命令处理 GitHub Issue 及其评论。在 MoAI 自己的流程里，它们不用于预留工作：卡片用 `moai card take` 预留。

- `moai claim-acquire <PROJECT>` 通过在 Issue 上发一条 claim 评论来认领任务，并记录下来。`moai claim-verify <PROJECT>` 在提交或推送之前重新验证 claim，可以用标志（`--issue N --comment ID --lane NAME`），也可以用 `--hook` 作为宿主的 PreToolUse 检查，拒绝时以退出码 2 结束。
- `moai claim-show --task <TASK>` 显示当前的 claim 记录。`moai claim-release` 把活动的 claim 关闭为 cancelled。`moai claim-handoff` 是显式的 leader 交接。`moai claim-link` 让 claim 记录指向你实际工作的工作树和分支，路径和分支从 git 读取。
- `moai claim-expired <PROJECT>` 列出租约已结束的未关闭 claim。`moai claim-timeout-check` 检查另一条通道按超时接管 claim 之前必须成立的三个条件，且不发布任何东西。`moai audit-claim-stale <PROJECT>` 列出留在已关闭 pull request 上的评审预留。
- `moai queue-free <PROJECT>` 列出通道可以领取的未关闭卡片，只用 GET 从 GitHub 读取。每个未关闭的 Issue 都落入一个桶：`free`、`expired`、`unjudged`、`reserved`、`claimed`、`held`、`epics` 或 `blocked`。`moai queue-query <PROJECT>` 从 leader 置顶的 Issue 评论中读取合并列车。
- `moai close-check --repo <OWNER/REPO> <ISSUE>` 依据最新的 `CLOSE-TABLE #<n>` 评论回答一个 Issue 是否可以关闭，答案是 `close`、`keep_open`、`no_table`、`already_closed` 或 `uncertain`。它不写入任何东西。

## 时间、等待与 pull request 文本

`moai card-times` 从标准输入的请求中读取 1 到 50 张卡片及其 pull request 的服务器时间。每个阶段是 `observed`（服务器时间）、`absent` 或 `unknown`，只有两端都是 observed 的区间才有长度。`moai wait --repo <OWNER/REPO> <KIND>` 等待 GitHub 上某个条件成立：`ci`（某个 head 的所有工作流运行都已完成）、`comment`（出现新评论，可带前缀行）或 `pr`（pull request 离开了该 head 或已关闭），超时则回答 `matched: false`。`moai pr-body-render <PROJECT>` 渲染一个 claim 的 pull request 正文：refs、确切的 SHA、检查回执和操作标记。`moai pr-confirm <PROJECT>` 记录 pull request 的确认：它确认 `pr_create` intent，并把 claim 记录移到 `pr_ready`。

## 外部写入

不能靠猜测的 GitHub 写入，会在发送前后被记录。`moai effect-intend` 在发送之前记录 intent。`moai effect-confirm` 在写入返回之后确认它，或把它标为 uncertain。`moai effects-reconcile` 按稳定的标记把 uncertain 的那些与远端核对；它只用 GET，从不重新创建写入。

## forge 辅助命令

**forge** 是 MoAI 对托管仓库一侧的称呼，这里指 GitHub。`moai forge-read <PROJECT>` 把 Issue 和评论当作任务读取（仅 GET）。`moai forge-links-probe <PROJECT>` 探测子 issue 和依赖 API 是否对某个 Issue 作答，并规划链接：API 写入 intent，或 `Parent:` 与 `Blocked-By:` 正文行。`moai forge-report` 在某次运行的 Issue 上创建或更新该次运行唯一的一条报告评论；大输出走 artifact 引用，而不是正文。
