---
title: 排查问题
description: 查找 MoAI 设置中的问题 — 设置检查、被跟踪文件夹的警告、clone 身份，以及这些问题教出的经验。
sidebar:
  order: 1
source_blob: "7ea786406d00b50004aebba5c777ffc12ce6b834"
---

当工作流的某一步行为异常时，第一个问题是它出在哪一层：MoAI 读取一个并非由它自己安装的 Claude Code 设置，而本页每个命令都是**只读**的（只检查和报告，不写入任何东西），因此诊断永远不会把事情弄得更糟。命令按层划分：设置检查（`doctor`、`claude-doctor`）看宿主，`check-tree` 看项目跟踪的文件夹，`identity`、`baseline-inventory` 和 `snapshot-describe` 告诉你在哪里、什么变了，而 `improve-*` 家族把项目已经观察到的问题变成经验。

![问题可能所在的四层、读取每层的命令，以及从 1 到 4 的排查顺序](../../../../assets/a-diagnose-layers.png)

*四层结构，以及从 1 到 4 的排查顺序。*

## 出问题时

按这个顺序运行 — 每一步都把问题所在的层收窄一点：

1. `moai doctor` — 设置的 MoAI 层是否健全？
2. `moai claude-doctor` — Claude Code 真的在读你的指令文件吗？
3. `moai check-tree` — 被跟踪的 MoAI 文件夹本身有没有问题？
4. `moai identity` — 这个文件夹到底是哪个 clone 或工作树？

| 命令 | 运行它来回答 |
| --- | --- |
| `doctor` | 这套 Claude Code 设置的 MoAI 层是否健全？ |
| `claude-doctor` | 在这里启动的会话读的是你自己的 AGENTS.md 吗？ |
| `check-tree` | 被跟踪的 MoAI 文件夹里有没有不该有的东西？ |
| `identity` | 这条路径在哪里 — 哪个 clone、哪个工作树、哪些状态根？ |
| `baseline-inventory` | 这次检出的基线事实是什么，以有类型的 JSON 表示？ |
| `snapshot-describe` | 这个项目现在的 HEAD 和被跟踪变更是什么？ |
| `improve-signals` | 这个项目实际观察到过哪些问题，按计数类别？ |
| `improve-note` | 再观察到一个问题如何记录？ |
| `improve-plan` | 一条经验项会对项目技能或代理文件改动什么？ |
| `improve-eval` | 记录的运行是否通过项目的评测用例？ |

## 设置检查

`moai doctor` 诊断你 Claude Code 设置的 **moai 层** — MoAI 安装并管理的部分，与 Claude Code 本身相对。它检查 Claude 配置文件夹、对照 MoAI 所用特性检查 Claude Code 版本、登录来源以及覆盖它的 API 密钥、设置文件中的受管锁和入站消息值，以及宿主的能力。它自己无法检查的一切，都会点名为应当运行的 Claude Code 检查。它只打印变量名和状态，从不打印秘密值。两个选项扩大它：`--auth-status` 还会运行一次 `claude auth status`，`--table` 打印完整的能力表 — 每个宿主和特性带其文档行。

`moai claude-doctor <PROJECT>` 回答一个更窄的问题：在那个项目里启动的会话读的是不是你自己的 `AGENTS.md` — 宿主可能悄悄从别处取用的指令文件。这是“我改了 AGENTS.md 却什么都没变”时该跑的检查。

## 被跟踪的文件夹

`moai check-tree <PROJECT>` 对被跟踪的 MoAI 文件夹里装了什么发出警告：它读取 git 在项目 `.moai/` 和 `.moai-cli/` 文件夹（当前与上一世代的状态文件夹 — 见[文件与文件夹](/zh/reference/files/)）下跟踪的文件，并就五件事发出警告 — 超过 1 MiB 的文件、含有 `/Users/<name>` 这类个人路径的文本、会话 UUID、名字像凭据的文件，以及一个人自选而不是随机的项目 id。它点名路径和数量或大小，从不点名匹配的文本，且总是给出应答 — 它是警告阶段，不是门禁。导入卡片或在各处复制状态之后、从这些文件夹提交任何东西之前，运行它。

## 你在哪里

三个命令回答“这是哪次检出、里面变了什么”，每个都在标准输出打印有类型的 JSON 且不写入任何东西：

- `moai identity <PATH>` 显示一条路径在其 clone 中的位置：它属于哪个 clone 或工作树，以及由此确定的状态根。这是“这是主检出还是卡片工作树？”的答案。
- `moai baseline-inventory <PROJECT>` 列出一次检出的基线事实 — 比较由此出发的已记录状态。带 `--go-baseline-commit` 时，它还比较一个 Go 世代基线提交的 `.claude` 树（只用 `ls-tree` 读取）。
- `moai snapshot-describe <PROJECT>` 描述一个项目的 HEAD 提交和其被跟踪变更的 digest — “我这里有没有东西变了”的简短答案。

## 问题即经验

`improve-*` 家族读取项目已经观察到的问题，把它们变成项目自己的技能和代理文件的经验。它只读取观察到的事实 — 从来不是代理自己的主张，也从来不是另一个工具的记忆。

`moai improve-signals <PROJECT>` 把项目观察到的问题读取为计数的**类别**（同类问题合并计数）：卡片台账的审计 FAIL 备注和 `LANE-BLOCKED … kind=<kind>` 备注、标题为 `flaky: <test>` 的卡片及其复发备注，以及项目 `improve/notes.jsonl` 的行。每个事实是一个信号；同一问题的信号构成一个类别，带计数、首末时间和至多五个例子。见过一次的类别是 `observed_once`，见过两次或更多则是 `candidate`。它不写入任何东西，也不提出任何东西。

`moai improve-note --kind <KIND> --key <KEY> --text <TEXT>` 向该备注文件追加一个观察到的问题，缺失时创建它。kind 取 `correction`、`failure` 或 `false_claim` 之一；key 是备注针对的主题或命令；形似秘密的词写作 `[redacted]`。路径上是链接或非普通文件时都会拒绝，且从不跟随链接。

`moai improve-plan --target <TARGET> <PROJECT>` 为一个项目技能或代理文件规划经验（项目 generation manifest 拥有的文件 — 见[项目设置](/zh/workflow/project-setup/)）。它展示一到三条经验项会对该文件做什么：新旧 sha-256、条目行，以及 apply 步骤将绑定的 `plan_digest`。未过门禁的提议 — 本文件不允许、削弱测试、偏离其生成基线、形似秘密、超出预算 — 会被拒绝，并列出每条失败理由，且不写入任何东西。

`moai improve-eval` 用项目的评测用例评判记录的运行。不带 `--results` 时，它列出用例及其 sha-256 值和一个 `eval_digest`；带 `--results` 和该 digest 时，它检查每个用例记录的前后运行并打印一个判定：`accept`、`reject`、`needs_human` 或 `blocked`。什么都不运行，什么都不写入。

## 接下来该看哪里

[文件与文件夹](/zh/reference/files/)是这些命令读取的状态文件夹的布局，[检查](/zh/workflow/verify/)是找到问题之后如何验证一个变更，[命令](/zh/reference/commands/)按组列出每个命令，`worktree-report` 和 `install-inspect` 也在其中。
