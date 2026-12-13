---
title: 排查问题
description: 用设置检查、被跟踪文件夹的警告、clone 身份，以及问题教出的经验，找出 MoAI 设置中的问题。
sidebar:
  order: 1
source_blob: "1aca7b5d43a790615e6d436d69eb06496c160bb6"
---

工作流的某一步出了问题时，第一个问题是它出在哪一层。MoAI 会读取一份并非它自己安装的 Claude Code 设置。本页的命令按层划分：设置检查（`doctor`、`claude-doctor`）查看宿主，`check-tree` 查看项目跟踪的文件夹，`identity`、`baseline-inventory` 和 `snapshot-describe` 告诉你身在何处、改了什么，`improve-*` 家族则把项目已经观察到的问题变成经验。这些命令大多只检查并报告，所以排查不会让情况变得更糟；有三个会写入，而且只在关卡之下写 — `improve-note` 往笔记文件追加一行，`improve-apply` 和 `improve-revert` 修改或恢复项目的技能或代理文件。

![问题可能所在的四层、读取每层的命令，以及从一到四逐步缩小的顺序](../../../../assets/a-diagnose-layers.png)

## 出问题时

按这个顺序运行。每一步都会缩小问题所在的层：

1. `moai doctor`：设置里的 MoAI 层是否健全？
2. `moai claude-doctor`：Claude Code 是否真的读取了你的指令文件？
3. `moai check-tree`：被跟踪的 MoAI 文件夹本身有没有问题？
4. `moai identity`：这个文件夹到底是哪个 clone、哪个工作树？

| 命令 | 运行它来回答 |
| --- | --- |
| `doctor` | 这份 Claude Code 设置的 MoAI 层是否健全？ |
| `claude-doctor` | 在这里启动的会话是否会读取你自己的 AGENTS.md？ |
| `check-tree` | 被跟踪的 MoAI 文件夹里有没有不该有的东西？ |
| `identity` | 这个路径位于哪里：哪个 clone、哪个工作树、哪些状态根目录？ |
| `baseline-inventory` | 这个检出的基线事实是什么（类型化的 JSON）？ |
| `snapshot-describe` | 这个项目的 HEAD 和已跟踪的变更现在是什么？ |
| `improve-signals` | 这个项目实际观察到了哪些问题（按计数的类别）？ |
| `improve-note` | 如何再记录一个观察到的问题？ |
| `improve-plan` | 一条经验项会改动项目技能或代理文件的什么内容？ |
| `improve-eval` | 记录的运行能否通过项目的评估用例？ |
| `improve-apply` | 已保存的经验 plan 如何在关卡和限额之下应用？ |
| `improve-revert` | 如何根据 receipt 把已应用的一轮经验放回去？ |

## 设置检查

`moai doctor` 诊断 Claude Code 设置的 **moai 层**：即 MoAI 安装和管理的部分，与 Claude Code 本身相对。它检查 Claude 配置文件夹、Claude Code 版本与 MoAI 所用功能的对应、登录来源以及会覆盖它的 API 密钥、设置文件中的托管锁和入站消息值，以及宿主的能力。对于它自己无法检查的内容，它会指出应当改为运行的 Claude Code 检查。它只打印变量名和状态，从不打印密钥的值。有两个选项可以扩大范围：`--auth-status` 会额外运行一次 `claude auth status`，`--table` 打印完整的能力表。`moai claude-doctor <PROJECT>` 回答一个更窄的问题：在该项目中启动的会话是否读取你自己的 `AGENTS.md`，也就是宿主可能悄悄从别处选用的指令文件 — 用来检查"我改了 AGENTS.md 却毫无变化"。它与 `CLAUDE.md` 互补，后者是 MoAI 自己写入并读取的指令文件。

报告缺陷时，运行 `moai doctor --issue-info` 会输出可粘贴到缺陷表单"环境"一栏的 13 行内容：moai 版本、操作系统、安装方式、Shell、`git` 与 Claude Code 版本，以及残留的 3.x 痕迹。其中不含路径、用户名、项目名或密钥，读不到的值显示为 `unknown`。3.x 没有这个命令。

## 被跟踪的文件夹

`moai check-tree <PROJECT>` 对被跟踪的 MoAI 文件夹里的内容发出警告 — 即 git 在项目的 `.moai/` 文件夹下跟踪的文件。它对五件事发出警告：超过 1 MiB 的文件、含有 `/Users/<name>` 或 `/home/<name>` 之类个人路径的文本、会话 UUID、名字像凭据的文件，以及由人选定而不是随机生成的项目 id。它给出路径以及数量或大小，从不给出匹配到的文本，并且总会给出答复。它是警告阶段，不是关卡。导入卡片或到处复制状态之后、提交这些文件夹中的任何内容之前运行它。

## 你在哪里

有三个命令回答"这是哪个检出、里面改了什么"。它们都在标准输出上打印类型化的 JSON，并且不写任何东西：

- `moai identity <PATH>` 显示一个路径在其 clone 中的位置：它属于哪个 clone 或工作树，以及随之而来的状态根目录。它回答"这是主检出还是某个卡片工作树？"。
- `moai baseline-inventory <PROJECT>` 列出一个检出的基线事实，即比较的起点所依据的已记录状态。加上 `--go-baseline-commit` 时，它还会比较 Go 世代基线提交的 `.claude` 树（只用 `ls-tree` 读取）。
- `moai snapshot-describe <PROJECT>` 描述项目的 HEAD 提交以及已跟踪变更的摘要。它是"我脚下有没有变化"的简短答案。

## 把问题变成经验

`improve-*` 家族读取项目已经观察到的问题，把它们变成写入项目自己的技能和代理文件的经验。它只读取观察到的事实，从不读取代理自己的声明（READY、DONE、CANDIDATE 或 MERGE-READY 笔记），也从不读取其他工具的记忆。

`moai improve-signals <PROJECT>` 把项目观察到的问题读成计数的**类别**（同一种问题合并计数）。这些事实是卡片台账中的评审 FAIL 笔记和 `LANE-BLOCKED … kind=<kind>` 笔记、标题为 `flaky: <test>` 的卡片及其复发笔记，以及项目 `improve/notes.jsonl` 中的行。每个事实是一个信号；同一个问题的信号形成一个类别，带有计数、首次和最近一次的时间，以及最多五个示例。只见过一次的类别是 `observed_once`，见过两次或更多次则是 `candidate`。它不写任何东西，也不提议任何东西。没有台账或笔记文件的项目，各自报告为 `absent`。

`moai improve-note --kind <KIND> --key <KEY> --text <TEXT>` 把一个观察到的问题追加到该笔记文件，文件夹和文件不存在时会创建。kind 是 `correction`、`failure` 或 `false_claim` 之一；key 是笔记所涉及的主题或命令，最多 80 个字符；text 最多 200 个字符，像密钥的词会被写成 `[redacted]`。路径上若有链接或非普通文件，则拒绝并且从不跟随。

`moai improve-plan --target <TARGET> <PROJECT>` 为一个项目技能或代理文件（由项目的生成清单所拥有的文件；参见[项目设置](/zh/workflow/project-setup/)）规划经验。它展示一到三条经验项会对该文件做什么：旧的和新的 sha-256、各项的行、文件是否仍与其生成时的基线相同，以及 apply 步骤所绑定的 `plan_digest`。未通过关卡（`not_allowed`、`test_weakening`、`items`、`drift`、`secret`、`front_matter` 或 `budget`）的提议会连同所有失败原因一起被拒绝，并且不写任何东西。

`moai improve-eval` 把已记录的运行与项目的评估用例对照判定。不带 `--results` 时，它列出各用例及其 sha-256 值和一个 `eval_digest`；带上 `--results` 和该摘要时，它检查每个用例记录的变更前和变更后的运行，并打印一个判定：`accept`、`reject`、`needs_human` 或 `blocked`。它不运行任何东西，也不写任何东西。

`moai improve-apply` 从标准输入读取一到三个已保存的 `improve-plan` 答复，并应用你选定的那一轮。`--plan-digest` 必须与第一个 plan 一致，每个目标必须仍是 plan 读取时的字节（有变化则答复 `stale_plan` 或 `conflict`），plan 的关卡和限额也会再次检查：每个 UTC 日一轮、每轮三个提议、每个提议三项且新增二十行、同一目标七天内只改一次。成功后会保留一份带有变更前字节的 receipt，拒绝则不写任何东西。`moai improve-revert --receipt <ID>` 根据该 receipt 把已应用的一轮放回去；应用之后被人改动过的文件会被跳过并点名。

## 接下来看哪里

[文件与文件夹](/zh/reference/files/)说明这些命令所读取的状态文件夹的布局，[检查](/zh/workflow/verify/)说明找到问题之后如何验证变更，[命令](/zh/reference/commands/)按组列出所有命令，`worktree-report` 和 `install-inspect` 也在其中。
