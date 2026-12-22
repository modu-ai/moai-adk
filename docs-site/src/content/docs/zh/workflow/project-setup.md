---
title: 项目设置
description: 从 moai cc 和 /moai project 开始 — MoAI 把每一次写入先展示给你，只应用你看过的那份预览。
sidebar:
  order: 1
source_blob: "90967d74724b93e561cc9c4fbc50b7c9a0e44e9c"
---

MoAI 把 计划 → 实现 → 真实验证 → 独立评审（高风险改动） → 落地 这条流程，捆进 Claude Code 里的一个工作流。把项目设置好，就是在记录这条流程在你的项目里怎么跑：写下一个**项目档案**（`.moai/project.yaml`，项目根目录的文件），加上由它生成的文件 — `CLAUDE.md` 的托管小节、项目的 agent 和技能文件。你用平时的话描述项目，MoAI 提出档案，在你准确看过会写入什么之前，一个字节都不会落盘。开始方式：在项目文件夹里运行 `moai cc`（或 `moai glm`），输入 `/moai project`。

## plan → apply：先读后写

所有写命令都成对出现：plan/apply。**plan** 读取项目、打印预览，什么都不写。**apply** 只写入那份预览，没有 `--plan-digest`（允许应用的那份预览的 digest）就拒绝执行 — 落盘的就是你看到的。成对命令若有第三个，**revert** 会撤销一次 apply。对档案来说就是：`moai project-detect <project>` 读取事实、不写任何东西；`moai project-plan <project>` 预览它要提出的档案；你在中间回答访谈问题；然后 `moai project-apply` 只凭那份 plan 的 digest 写入。

## 档案记录什么

档案是一个 YAML 文件，记录检测和访谈确认过的事：

- `tools` — 访谈确认的语言和工具事实。
- `work_flow` — 项目跑的工作流，包括**集成分支**（所有完成的变更汇入的本地分支，默认 `NeXT`）。
- `shared_files` — 多张卡片可能都要写的文件。绝不进卡片的 write scope，只通过**行租约**（对文件特定几行的短期租用，`moai card line-lease`）写入（见 [Cards](/zh/workflow/cards/)）。
- `forbidden_paths` — 会话工具不许触碰的路径模式（下一节）。

## forbidden_paths

`forbidden_paths` 是可选的顶层键，带 `patterns` 和 `mode`：

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

模式是路径段 glob：不带 `/` 的模式匹配任意深度的单个段，带 `/` 的匹配那段连续的段，`*` 和 `?` 只在单段之内活动。Claude Code 的 PreToolUse 钩子在工具运行前读取这份列表。它按路径字段捕捉 `Read`、`Grep`、`Glob` 调用，按拆分后每条命令的每个单词和重定向目标捕捉 shell 命令 — `sh -c`、`eval`、命令替换后面的也算 — 而遍历命令 `find`、`du` 和递归 `ls` 则按其起始路径判断。读到带此键的旧版 moai 会忽略它。

![forbidden_paths 的 glob 模式如何匹配路径段，以及 observe 和 enforce 两个分支](../../../../assets/c-forbidden-paths.png)

*模式在哪里匹配，以及两种模式。*

`mode` 决定被抓到的调用得到什么。**observe**（也是没写 mode 时的取值）放行调用，并在钩子的 observe 日志里追加一行 `would_block`，让你在拦截之前先量一量噪音。**enforce** 用一条固定的理由拒绝调用，理由只点出发现类别，不带你的命令、路径或模式的任何一个字节。

- 钩子集的第一次安装是 `hooks-plan` → `hooks-apply` 这一对 — plan 预览集合，apply 写入。`moai update` 只刷新已安装的集合，不在没有钩子的地方安装。安装早于这个键的项目，要让钩子连 `Read`、`Grep`、`Glob` 也看住，得用同样的办法重写设置。

## 更新项目

MoAI 在前进，项目里已应用的文件只有在更新被应用后才跟着前进。`moai project-update-plan` 把整个更新在一屏里预览 — 每个文件、每个选择。现在不想答的选择用 `moai project-update-decline` 推迟，之后可以再问；`moai project-update-keep` 保留被搁置步骤的文件并清掉标记。`moai project-update-leftovers-apply` 把上一代留下的残余归档进备份，`moai project-update-leftovers-revert` 放回去。apply 还会整理 **generation manifest**（MoAI 的 apply 步骤拥有哪些文件的记录）：文件已不存在且没有 plan 再碰的托管条目从 manifest 里移除，文件本身既不创建也不删除。

manifest 还记录上次应用项目的是哪个构建。那个记录比现在安装的 moai 旧时，有两处会提醒你：会话开始文字里有一句话，请用户运行 `/moai update`；状态栏的 MoAI 项会在运行中的构建后面显示 `(🙏 /moai update)`。重新应用更新会记录当前构建，两处提醒随之消失。

## 语言与生成文件

- `moai language-setup` 逐项挑选书写语言；`moai language-set` 把会话语言记进 HOME。之后卡片、笔记和聊天都跟着选的语言走，命令、路径、代码保持原样。
- `moai agents-plan` 预览 CLAUDE.md 托管小节，`moai agents-apply` 写入它 — 由档案重新生成的、项目 `CLAUDE.md` 末尾的团队规则小节。
- `moai generation-plan` 预览项目要生成的 agent 和技能文件；`moai generation-apply` 写入预览过的那些。
- `moai work-flow-plan` 只读：打印集成分支问题的依据，让答案来自仓库而不是猜测。

## 接下来

日常工作在其他 workflow 页面上：本地卡片台账在 [Cards](/zh/workflow/cards/)，变更验证在 [Checks](/zh/workflow/verify/)，SPEC 欠项目文档的东西在 [Documentation](/zh/workflow/docs/)。
