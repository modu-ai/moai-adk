---
title: Leader 与通道会话
description: 协调窗口、处理其卡片的各条通道，以及它们之间的消息。
sidebar:
  order: 4
source_blob: "b34d54d39426eaf592d262994ff615191375f326"
---

MoAI 把项目的工作分给两种会话角色。**leader** — 项目登记在案的协调窗口，会话名为 `leader-<project name>` — 监督各条通道、传达决策、落地已审计的 head；它从不自己发明工作。各条**通道**（lane）— 会话名为 `agent-<english name>` — 各自处理一张卡片，在自己的工作树（git 保存在主检出旁边的一份独立检出）里工作。一个变更的作者、审计者和落地者永远是三个不同的会话。

## 启动会话

`moai cc -l` 启动协调窗口；`moai cc -a` 启动一条通道，取一个机器上没有其他会话占用的名字（`moai session-register --names` 打印 leader 会话名字所用的项目名）。`moai glm -l` 和 `moai glm -a` 在 GLM 上做同样的事。普通会话通过输入 `/moai leader` 或 `/moai agent` 进入角色 — 这些命令只设置模式，不接受指令文本；工作总是以跨会话消息的形式到达，从不在同一行输入。

在什么都没保存，也没给参数时的默认值：普通启动或 `-l` 启动使用模型 `opus`、effort `medium`。`-a` 通道保持自己的默认 — `cc` 上是 effort `high` 的 `claude-sonnet-5-5`，`glm` 上是 effort `max` 的 `glm-5.3-flash`。`--model` 和 `--effort`，以及 `moai update` 保存的选择，优先于以上所有。

## 消息表

流程的每一步都以跨会话消息进行。一条消息是一行，头部为 `<KIND> <card> <state> head=<10 characters>`，后面是接收方需要的内容，用对话语言书写。命令、路径、卡片 id 和协议行保持原样。

| 消息 | 发送方 → 接收方 | 头部 |
| --- | --- | --- |
| 派工（Dispatch） | leader → 通道 | `DISPATCH <card> ready head=<integration tip>`，附带范围；指令写在消息里 |
| 提问 | 通道 → leader | `QUESTION <card> blocked head=<its head>`；同样文本也是一条 `LANE-BLOCKED kind=decision` 备注 |
| 答复 | leader → 通道 | `ANSWER <card> <state> head=<its head>`；决策是卡片上的一条备注 |
| 审计请求 | leader → 审计者 | `AUDIT-REQUEST <card> ready head=<head to audit>`，附带审计上限和要引用的回执 |
| 判定 | 审计者 → leader | `VERDICT <card> <pass or fail> head=<audited head>`；用 `moai card verdict` 记录 |
| 修复请求 | leader → 作者 | `REPAIR <card> fail head=<audited head>`；发现写在卡片的一条备注里 |
| 落地通知 | leader → 相关通道 | `LANDED <card> landed head=<landed head>`，在 `moai card land` 给出答案之后 |
| 完工 | 通道 → leader | `LANE-DONE <card> <state> head=<its head> (<name>)`，一次，在备注之后 |
| 下一张卡片 | leader → 通道 | 再来一条 `DISPATCH`，一旦台账显示上一张卡片 done 或 released，就在同一轮进行 |

消息只是通知，**台账才是记录**：接收方行动之前先读台账，台账对不上的消息什么也启动不了。一个事件一条消息，没有重试循环。

## 一张卡片，逐条消息

```mermaid
flowchart TD
    s1["1 · Leader → 通道<br/>DISPATCH card ready head=tip，附带范围"]
    s2["2 · 通道<br/>在自己的工作树里实现并验证"]
    s3["3 · 通道 → Leader<br/>LANE-READY-INTEGRATION 备注，然后 LANE-DONE"]
    s4["4 · Leader → 审计通道<br/>AUDIT-REQUEST card ready head=submitted head"]
    s5["5 · 审计通道 → Leader<br/>VERDICT card pass head=audited head"]
    s6["6 · Leader<br/>moai card land 移动集成分支"]
    s7["7 · Leader → 通道<br/>LANDED card landed head=landed head"]
    s8["8 · Leader → 通道<br/>DISPATCH 下一张卡片，同一轮"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## 决策

碰到只有用户才能回答的问题时，通道在自己的卡片上写一条 `LANE-BLOCKED kind=decision` 备注 — 决策内容、候选项和默认项 — 然后等待。它从不通过其他会话提问，其他会话也不能授予权限。在 leader 一侧，`moai decision-due` 把一个 bundle 中未答复的决策排序以免任何一条被晾着，`moai decision-file-check` 检查一个决策 bundle 文件，`moai decision-append` 向用户决策日志追加行，`moai decision-record` 向一次运行追加一条决策记录。答复作为备注回到卡片上。

## 派工与持久消息

派工有自己的生命周期：`moai dispatch-record` 记录一次派工的修订版，`moai dispatch-ack` 记录接收方的确认与决策，`moai dispatch-start` 记录一次被接受的派工已开始，`moai dispatch-check` 检查派工修订版和迟到的确认。必须经得起被错过的消息是持久的：`moai message-record` 发布一条，`moai message-ack` 发布接收方的确认，`moai message-reconcile` 把本地消息与远端对账。

## 目标

`moai goal-show` 显示这个 clone 的现行目标；`moai goal-plan` 预览一次修改，`moai goal-apply` 写入预览的内容；`moai goal-block` 从状态构建可粘贴的目标块。

## 通道辅助命令

- `moai lane-next` 找到通道的下一个任务。
- `moai lane-run` 让通道连续运行，或一次只跑一张卡片。这个选择只问一次 — 由 `/moai project` 询问，或在通道启动且有人守在窗口时询问 — 并保存在 profile 中。`moai lane-run set nonstop|single [--lane <name>]` 不再询问直接修改；`moai lane-run show [--lane <name>]` 报告生效的选择及其理由。在 non-stop 模式下，`moai lane-run prompt --lane <name>` 为宿主自定节奏的 `/loop` 打印提示词：一个 loop 在开始 30 天后过期，恢复会话时不会回来；`CLAUDE_CODE_DISABLE_CRON=1` 强制一次一张卡片，`show` 会说明这一点。`moai lane-run goal --card <name>` 打印一张卡片的 `/goal` 条件；`/goal` 由用户自己输入。
- `moai lane-loop-line` 为宿主打印通道的唤醒行。
- `moai lane-status` 显示点名通道的状态表；`moai lane-screen` 把通道的屏幕读进一个状态；`moai lane-send` 在通道终端的屏幕允许时向它发送文本。清空会话和读屏仍归通道终端管理器管。
- `moai lane-safe-to-reset` 检查通道的会话是否可以安全清空；`moai lane-handoff-check` 检查一个工作树是否可以安全离开。
- `moai lane-limit-resume` 报告被 GLM 用量上限停住的通道。
- `moai lane-resume-note` 为一张卡片写继续工作的备注，`moai lane-resume-check` 从评论读回一份；`moai lane-duty-line` 打印 leader 输入到通道的那一行；`moai lane-stop-hook` 应答被移除的通道 Stop 钩子；`moai lane-env` 打印通道的 cargo 文件夹；`moai host-wake` 经宿主适配器执行一次唤醒。

## leader 辅助命令与流程健康

`moai leader` 读取协调窗口所读的内容；`moai leader-tick` 运行一次监督 tick；`moai leader-round` 构建 leader 的逐通道行动清单；`moai leader-pulse` 打印周期性的轮次指令；`moai leader-run` 取得、结束或读取一个项目的监督租约。流程自身的健康靠测量而不是猜测：`moai flow-measure` 报告卡片流程各阶段耗时多久，`moai flow-wip-check` 对照 WIP 上限（同时允许多少项处于进行中的上限）检查开放的 pull request。

## 接下来该看哪里

[卡片](/zh/workflow/cards/)是派工移交的工作单位，[评审与合并](/zh/workflow/review-and-merge/)是通道递交之后 leader 运行的审计轮。
