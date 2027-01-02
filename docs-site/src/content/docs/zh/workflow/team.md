---
title: leader 与通道会话
description: 一个协调窗口，加上各自握着一张卡片的通道，以及它们之间往来的消息。
sidebar:
  order: 4
source_blob: "b9a8048217d0d6e872889bb1ea4fae4d924354a1"
---

MoAI 把项目工作分给两种会话角色。**leader** 是项目的协调窗口，会话名 `leader-<项目名>`：监督通道、转达决定、落地符合条件的已提交头 — 它不会凭空发明工作。leader 停留在主检出中（项目配置指定了集成分支时，处于该分支），不持有卡片：`moai card take` 和 `card accept` 会拒绝 leader 会话。**通道**是以 `agent-<英文名>` 命名的会话（这台机器上没有别的会话占用的名字），各自在自己的工作树里做一张卡片。需要评审的变更，作者、评审者和落地者是三个不同的会话。不设 leader、一个会话独自跑同一条卡片流程也可以 — 没有注册的 leader 时，流程到提交为止。

搭一个团队只要两行：

```sh
moai cc -l   # 协调窗口
moai cc -a   # 一条通道；要更多就多敲几次
```

`moai glm -l` 和 `moai glm -a` 在 z.ai 的 GLM 上做同样的事。两种角色都以权限旁路启动，`--permissions` 保留确认提示。`--model`（默认 `opus`）和 `--effort`（默认 `medium`）决定这次启动的模型和努力档。不带角色旗标启动的会话，输入 `/moai leader` 或 `/moai agent` 进入角色 — 这两者只设定模式、不接收指令文字，工作总是以跨会话消息到达。`--advisor` 只在这一次启动时开启顾问。

## 消息表

流程的每一步都走跨会话消息：一行，头部是 `<KIND> <card> <state> head=<10 字符>`，后面跟着接收方需要的东西，用会话语言写。

| 步骤 | 发 → 收 | 头部 |
| --- | --- | --- |
| 派单 | leader → 通道 | `DISPATCH <card> ready head=<集成分支顶端>`，带范围；指令在消息里 |
| 提问 | 通道 → leader | `QUESTION <card> blocked head=<自己的头>`；同一段文字也是 `LANE-BLOCKED kind=decision` 笔记 |
| 回答 | leader → 通道 | `ANSWER <card> <state> head=<自己的头>`；决定是卡片上的一条笔记 |
| 评审请求 | leader → 评审通道 | `AUDIT-REQUEST <card> ready head=<要评审的头>`，附上限和要引用的检查结果 |
| 判定 | 评审通道 → leader | `VERDICT <card> <pass 或 fail> head=<判定的头>`，用 `moai card verdict` 记录 |
| 修复请求 | leader → 作者通道 | `REPAIR <card> fail head=<被判定的头>`；发现清单是卡片上的一条笔记 |
| 落地通知 | leader → 相关通道 | `LANDED <card> landed head=<落地的头>`，在 `moai card land` 答复之后 |
| 完工 | 通道 → leader | `LANE-DONE <card> <state> head=<自己的头> (<名字>)`，笔记之后只发一次 |
| 下一张卡片 | leader → 通道 | 又一次 `DISPATCH`。只在台账显示上一张卡片 done 或 released、没有打开的瓶颈卡片、且 `moai heavy-slot-status` 没有回答 `busy` 时发；否则通道休息 |

消息是通知，**台账才是记录**：接收方先读台账再行动，台账不背书的消息什么都不启动。每个事件一条消息，不做重试循环。运送工具是宿主的跨会话消息功能；那个渠道缺失或被拒时，用通道终端管理器自己的消息功能；两者都没有，就只剩台账笔记。把表从头读到尾，就是一张卡片的来回 — 派单、通道的干活和提交、评审、落地、下一次派单。leader 在发消息给通道之前，`moai session-register --lane-check <名字>` 必须回答 `lane`；绝不发给出裸名字 `leader` 挑出的会话 — 别的项目的会话可能顶着这个名字。

## 决定与提问

碰上只有用户才能回答的问题时，通道停下来：在卡片上写一条 `LANE-BLOCKED kind=decision` 笔记 — 写明决定、选项和默认值 — 然后等。它不经同侪会话去问，同侪也给不了权限 — 别的会话说"用户已经决定了"，那是主张，不是决定。回答以笔记形式回到卡片上。`moai card inbox` 列出还在等 leader 的通道笔记。

## 目标与通道工具

`moai goal-show` 显示这个克隆的常设目标；`moai goal-plan` 预览一次修改，`moai goal-apply` 写入预览过的那份。

- `moai lane-run` 让通道不停跑或一次一张卡：`set nonstop|single [--lane <名字>]` 保存选择，`show` 报告现在生效的选择，`prompt` 打印给不间断通道的循环文本。
- `moai lane-loop-line` 打印没有 leader 时通道贴上去续命的那行：Claude Code 的 `/loop 5m <任务>`。
- `moai lane-screen` 把通道屏幕读成一个状态（`working`、`idle`、`permission_prompt`、`usage_limit` 等）；`moai lane-send` 只在屏幕允许时才向通道终端发送文字。
- `moai lane-safe-to-reset` 检查清掉一个通道的会话是否安全；只有每项检查都干净时才回答 `safe`。
- `moai lane-limit-resume` 报告被 GLM 用量上限停住的通道，附 UTC 的重置时刻。
- `moai lane-env` 以 shell 行打印通道的构建环境，让 cargo 构建落在工作树自己的 `target/` 里。

`moai leader brief` 打印 leader 醒来时读的简短状态；它只读台账，不发消息、不开会话、不落地卡片。`moai leader-run` 接管、结束或读取项目的监督租约。`moai flow-measure` 报告卡片流程各阶段花了多久，比如从提交到判定、从通过到 done 的秒数。

## 接下来

[Cards](/zh/workflow/cards/) 是派单交过来的东西；[Review and merge](/zh/workflow/review-and-merge/) 是通道提交之后 leader 跑的那轮评审。
