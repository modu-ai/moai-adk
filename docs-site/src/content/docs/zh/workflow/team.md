---
title: Leader 与通道会话
description: 协调窗口、处理其卡片的各条通道，以及它们之间的消息。
sidebar:
  order: 4
source_blob: "fc28d240025557ace158caec6fb6397beefdcc38"
---

MoAI 把项目的工作分给两种会话角色。**leader** — 项目登记在案的协调窗口，会话名为 `leader-<project name>` — 监督各条通道、传达决策、落地已评审的 head；它从不自己发明工作。各条**通道**（lane）— 会话名为 `agent-<english name>` — 各自处理一张卡片，在自己的工作树（git 保存在主检出旁边的一份独立检出）里工作。一个变更的作者、评审者和落地者永远是三个不同的会话。

## 启动会话

`moai cc -l` 启动协调窗口，`moai cc -a` 启动一条通道；通道取一个机器上没有其他会话占用的名字（`moai session-register --names` 打印 leader 会话名字所用的项目名）。`moai glm -l` 和 `moai glm -a` 在 GLM 上做同样的事。两者都以权限绕过模式启动；加上 `--permissions` 则保留提示。单独的 `moai cc` 或 `moai glm` 启动一个没有角色的会话，它通过输入 `/moai leader` 或 `/moai agent` 进入角色。这些命令只设置模式，不接受指令文本；工作总是以跨会话消息的形式到达，从不在同一行输入。`--advisor` 为一次启动打开顾问。

在什么都没保存，也没给参数时的默认值：普通启动或 `-l` 启动使用模型 `opus`、effort `medium`。`-a` 通道取自己的默认值，`cc` 上是 effort `high` 的 `claude-sonnet-5-5`，`glm` 上是 effort `max` 的 `glm-5.3-flash`。`--model` 和 `--effort`，以及 `moai update` 保存的选择，优先于以上所有。

## 消息表

流程的每一步都以跨会话消息进行。一条消息是一行，头部为 `<KIND> <card> <state> head=<10 characters>`，后面是接收方需要的内容，用对话语言书写。命令、路径、卡片 id 和协议行保持原样。

| 消息 | 发送方 → 接收方 | 头部 |
| --- | --- | --- |
| 派发 | leader → 通道 | `DISPATCH <card> ready head=<integration tip>`，附范围；指令在消息里 |
| 提问 | 通道 → leader | `QUESTION <card> blocked head=<its head>`；同样的文字是一条 `LANE-BLOCKED kind=decision` 备注 |
| 回答 | leader → 通道 | `ANSWER <card> <state> head=<its head>`；决策是卡片上的一条备注 |
| 评审请求 | leader → 评审者通道 | `AUDIT-REQUEST <card> ready head=<head to review>`，附限制和要引用的检查结果 |
| 判定 | 评审者通道 → leader | `VERDICT <card> <pass or fail> head=<reviewed head>`；用 `moai card verdict` 记录 |
| 修复请求 | leader → 作者 | `REPAIR <card> fail head=<reviewed head>`；发现项是卡片上的一条备注 |
| 落地通知 | leader → 相关通道 | `LANDED <card> landed head=<landed head>`，在 `moai card land` 回答之后 |
| 完成 | 通道 → leader | `LANE-DONE <card> <state> head=<its head> (<name>)`，在备注之后只发一次 |
| 下一张卡片 | leader → 通道 | 再次 `DISPATCH`：台账显示上一张卡片已 done 或 released，没有打开的瓶颈卡片，且 `moai heavy-slot-status` 没有回答 `busy` 时才发；否则通道休息 |

消息只是通知，**台账才是记录**：接收方行动之前先读台账，台账不支持的消息不会启动任何事情。每个事件一条消息，没有重试循环。leader 向通道发送之前，`moai session-register --lane-check <listed name>` 必须回答 `lane`；leader 从不向按裸名 `leader` 选中的会话发送，因为别的项目的会话也可能用这个名字。

## 一张卡片，逐条消息

```mermaid
flowchart TD
    s1["1 · leader → 通道<br/>DISPATCH card ready head=tip，附范围"]
    s2["2 · 通道<br/>在自己的工作树里实现并验证"]
    s3["3 · 通道 → leader<br/>LANE-READY-INTEGRATION 备注，随后 LANE-DONE"]
    s4["4 · leader → 评审者通道<br/>AUDIT-REQUEST card ready head=已提交的 head"]
    s5["5 · 评审者通道 → leader<br/>VERDICT card pass head=已评审的 head"]
    s6["6 · leader<br/>moai card land 移动集成分支"]
    s7["7 · leader → 通道<br/>LANDED card landed head=已落地的 head"]
    s8["8 · leader → 通道<br/>同一轮里派发下一张卡片 DISPATCH"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## 决策

遇到只有用户才能回答的问题时，通道会在它的卡片上写一条 `LANE-BLOCKED kind=decision` 备注（决策、选项和默认值），然后等待。它从不通过对等会话去问，对等会话也无权授予许可：另一个会话发来的"用户已经这样决定了"只是一个声称，不是决策。回答以备注的形式回到卡片上。`moai card inbox` 列出仍在等待 leader 的通道备注。

## 目标

`moai goal-show` 显示这个克隆的常设目标；`moai goal-plan` 预览对它的修改，`moai goal-apply` 写入预览过的修改。

## 通道辅助命令

- `moai lane-run` 让通道不间断运行，或一次处理一张卡片。`moai lane-run set nonstop|single [--lane <name>]` 为项目或某一条通道保存选择；`moai lane-run show [--lane <name>]` 报告已保存的选择、当前生效的选择以及背后的宿主事实；`moai lane-run prompt --lane <name>` 为生效选择是 `nonstop` 的通道打印循环文本。`moai lane-run goal --card <name>` 打印某张卡片的 `/goal` 条件；`/goal` 由用户自己输入。这里的任何命令都不会启动循环或目标。
- `moai lane-loop-line` 打印通道为了在没有 leader 时继续运行而粘贴的那一行：一条 Claude Code 的 `/loop 5m <duty>`。
- `moai lane-screen` 把通道的屏幕读成一个状态（`working`、`idle`、`permission_prompt`、`usage_limit` 等）；`moai lane-send` 只有在屏幕显示 `working` 或 `idle` 时才向通道终端发送文本。
- `moai lane-safe-to-reset` 检查通道的会话是否可以安全清除：它统计通道工作树里未提交、未推送和已暂存（stash）的工作，并读取屏幕。只有每项检查都干净通过，才回答 `safe`。
- `moai lane-limit-resume` 报告被 GLM 用量上限拦停的通道，并给出 UTC 的重置时刻。
- `moai lane-env` 把通道的构建环境打印成 shell 行，让 cargo 在工作树自己的 `target/` 里构建。

## Leader 辅助命令与流程健康

`moai leader brief` 打印 leader 醒来时读取的简短状态；它只读台账，从不发送消息、启动会话或落地卡片。`moai leader-run` 获取、结束或读取项目的监督租约，所以同一时间只存在一个监督运行。流程自身的健康是测出来的，不是猜出来的：`moai flow-measure` 报告卡片流程各阶段花了多久，例如从提交到判定、从通过到 done 的秒数。

[命令参考](/zh/reference/commands/)里的其他命令，如 `lane-next`、`lane-status` 和 `leader-tick`，会读取 GitHub 的 issue 或拉取请求。GitHub 不是台账，所以本页不介绍它们。

## 接下来

[卡片](/zh/workflow/cards/)是一次派发所交出的内容，[评审与合并](/zh/workflow/review-and-merge/)是通道提交之后 leader 运行的评审轮次。
