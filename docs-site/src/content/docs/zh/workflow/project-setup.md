---
title: 项目设置
description: 用 `/moai project` 设置项目，读取它写入的 profile，并让它保持最新。
sidebar:
  order: 1
source_blob: "61fe9458720bd1ff85bc491076e72f6fc10c11a0"
---

为 MoAI 设置项目，意味着写入一份**项目 profile**（`.moai/project.yaml`，项目根目录下的文件，记录这个项目是什么、MoAI 在其中如何工作），以及由它生成的文件 — `CLAUDE.md` 的受管段落、项目的代理文件和技能文件等等。你用自己的话描述项目，MoAI 提议一份 profile；在你确切看到将要写入的内容之前，什么都不会写入。

## plan → apply 的模式

本页每个会写入的命令都成对出现：一个 plan，一个 apply，所有成对命令遵循同一个模式。**plan** 命令读取项目并打印预览，不写入任何东西。**apply** 命令写入的恰好是那份预览，没有预览就拒绝运行：它以 `--plan-digest`（允许它应用的那份预览的 digest）为参数，所以写入的就是你看到的内容。一对命令若有第三个命令，**revert** 就撤销一次 apply。

```mermaid
flowchart TD
    det["project-detect<br/>读取事实，不写入"] --> plan["project-plan<br/>预览整份 profile"]
    plan --> apply["project-apply<br/>写入预览过的 profile，<br/>必须带它的 plan digest"]
    apply --> upd["project-update-plan<br/>在一个视图里预览整个更新"]
    upd --> run["/moai update<br/>从已安装的包<br/>应用更新"]
```

在项目文件夹里用 `moai cc`（或 `moai glm`）开启会话，输入 `/moai project`，即可走完上图的前一半。`moai project-detect <project>` 读取项目的事实，不写入任何东西。`moai project-plan <project>` 预览它提议的 profile。你在 plan 与 apply 之间回答访谈问题，`moai project-apply` 只有拿到你看过的那份 plan 的 digest，才会写入 profile。

## profile 记录什么

profile 是一个 YAML 文件，记录检测和访谈所确认的内容：

- `tools` — 访谈确认的语言和工具信息。
- `work_flow` — 项目遵循的工作流，包括它的**集成分支**（所有完成的变更加入的唯一本地分支；默认名称是 `NeXT`，每个项目在这个文件里设定自己的名称）。
- `shared_files` — 不止一张卡片可能需要写的文件。卡片从不把它们放进自己的范围，只通过**行租约**（line lease，对文件具体行的短期租约，`moai card line-lease`）来写；见[卡片](/zh/workflow/cards/)。
- `forbidden_paths` — 会话自己的工具不得触碰的路径模式（见下一节）。

## 禁止路径

`forbidden_paths` 是一个可选的顶层键，带一份 `patterns` 列表和一个 `mode`：

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

模式是路径段 glob：不带 `/` 的模式匹配任意深度的一个路径段，带 `/` 的模式匹配一段连续的路径段，`*` 和 `?` 只在一个路径段内生效。一个 Claude Code PreToolUse 钩子在工具运行前读取这份列表。它按调用携带的路径字段捕获 `Read`、`Grep` 和 `Glob` 调用，按拆分出的每条命令的每个词和重定向目标捕获 shell 命令 — 包括藏在 `sh -c`、`eval` 或命令替换后面的命令。遍历类命令 `find`、`du` 和递归 `ls` 也按起始路径判定：从会话检出之外开始的遍历，或从某个模式的上级文件夹开始的遍历，都会被捕获。读到带有这个键的 profile 的旧版 moai 会忽略它。

![forbidden_paths 通配模式匹配路径段的方式与 observe、enforce 两种分支](../../../../assets/c-forbidden-paths.png)

*模式匹配的位置与两种模式。*

`mode` 决定被捕获的调用会得到什么处理。**observe**（未写 mode 时也是这个值）放行该调用，并向钩子的 observe 日志追加一行 `would_block`，让项目在拦住任何人之前先量一量噪音。**enforce** 以一个固定的理由拒绝调用，理由点明发现的类别，且不携带你的命令、路径或模式的任何一个字节。

关于钩子的设置，还有两个事实：

- 当钩子拒绝时指向某项设置，它指的是 **HOME 状态文件夹**（`~/.moai`，MoAI 存放每个用户状态的文件夹）里的钩子配置文件 `~/.moai/hook-config.toml`（只有旧文件 `~/.moai/config` 存在时，还会附上一条关于它的说明）。默认关闭的规则 — 项目外写入、共享主检出保护、受保护分支提交、提交身份守卫 — 都在那里开启。
- 已经安装了 MoAI 钩子集的项目，要先重写其设置，钩子才会同时监视 `Read`、`Grep` 和 `Glob` — 方法是 `moai update`，或先 `hooks-plan` 再 `hooks-apply`。`moai update` 只刷新已安装的集合，不会在没有钩子的地方安装钩子。

## 更新项目

MoAI 在持续更新，而项目中已应用的文件，只有应用了更新才会跟着变。`moai project-update-plan` 在一个视图里预览整个更新 — 每个文件、每个选择，都在一份 plan 里。当预览里有你现在不想回答的选择时，`moai project-update-decline` 可以拒绝那个选择步骤（以后还能再问）。有两个命令处理更早世代留下的东西：`moai project-update-leftovers-apply` 把早期世代的遗留物归档进备份，`moai project-update-leftovers-revert` 把它们放回去。

更新还会整理 generation manifest — 即记录 MoAI 的 apply 步骤拥有哪些文件的那份清单。当一条受管条目指向的文件已不存在、且没有任何 plan 再触碰它时，预览会带上一条点明该文件的警告，apply 则从 manifest 中删除该条目。文件本身既不创建也不删除。文件仍然存在的条目、plan 仍会写入的条目（`CLAUDE.md`、`REVIEW.md`、`.gitignore`），以及记录了 plan 记得已删除的文件的条目，全都保留。

### 当项目落后时

MoAI 在项目的 generation manifest 里记录上次应用它的构建。当这条记录比现在安装的 moai 更旧时，有两个地方会告诉你：会话开始文本里带一句话，请会话让用户运行 `/moai update`；状态栏的 MoAI 项显示当前构建，后面跟着 `(🙏 /moai update)`。重新应用更新会记录当前构建，两个提示随之消失。本世代从未应用过的项目不会出现任何提示。

## 语言与生成文件

- `moai language-setup` 逐项选择书写语言，`moai language-set` 把对话语言记录进 HOME。之后，卡片、备注和聊天会跟随你选的语言；命令、路径和代码保持原样。
- `moai agents-plan` 预览 CLAUDE.md 的受管段落，`moai agents-apply` 写入它 — 即项目 `CLAUDE.md` 末尾生成的团队规则段落，由 profile 重新生成。
- `moai generation-plan` 预览项目生成的代理文件和技能文件，`moai generation-apply` 写入预览过的那些。
- `moai work-flow-plan` 只读：打印集成分支问题背后的证据，让答案来自仓库而不是猜测。

## 接下来该看哪里

生成的工作流的日常使用在其他工作流页面：本地卡片台账（即工作台账，GitHub 不是台账）见[卡片](/zh/workflow/cards/)，变更验证见[检查](/zh/workflow/verify/)，每份 SPEC 要留给项目文档的内容见[文档](/zh/workflow/docs/)。
