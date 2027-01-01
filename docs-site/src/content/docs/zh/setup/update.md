---
title: 更新与恢复
description: 从已安装的包更新 MoAI，替换冲突的文件，恢复停在 pending 的宿主，并让落后的项目赶上进度。
sidebar:
  order: 4
source_blob: "cf8e030828693edbcc040b9fe912ca03e229dab5"
---

`moai update` 用随这个二进制文件一起安装的包更新 MoAI：它预览将要写入的内容，询问一次，只有回答"是"才写入。当有事情只做了一半 — **宿主**（这台机器上的 Claude Code 安装）停在 pending、文件处于冲突、项目的已应用文件落后于已安装的构建 — 本页对每种情况都有修法，并附上命令。

```mermaid
flowchart TD
    upd["moai update<br/>预览、询问一次、写入"] --> done["各宿主已提交"]
    upd -->|"某个宿主停在 pending"| rp["recovery-plan<br/>预览恢复"]
    rp --> ra["recovery-apply<br/>撤销该宿主上的更新"]
```

## 更新

`moai update` 从随这个二进制文件一起提供的包中，安装宿主需要的副本：`moai` 技能（Claude Code 加载以运行工作流的指令包）、基础代理，以及宿主设置文件里 MoAI 的受管小节。它显示检查了什么、会改变什么、接下来做什么，然后询问一次；只有回答"是"才写入。无法询问的运行改为传入预览的 digest：`moai update --confirm <plan-digest>`。在终端里输出的是用[界面语言](#界面语言)写的易读摘要；管道得到的是 JSON 信封，`--json` 让终端里也输出信封。当一切都已安装且是最新时，它会这样说明。

`moai update` 不会下载 `moai` 二进制文件。要升级到新发行版，请再运行一次[安装脚本](/zh/start/install/)，然后运行 `moai update`。

两条边界：`moai update` 刷新的是宿主副本，不是项目的已应用文件（落后的项目在下文有自己的一节）；它重写已安装的钩子集，但绝不在这类钩子原本不存在的地方安装钩子 — 想要钩子的项目先运行 `hooks-plan` 和 `hooks-apply`（见 [宿主设置](/zh/setup/host-settings/)）。

Go 时代的清理项跟在各自的确认选项后面：归档 Go 遗留文件（`--confirm-cleanup`）、让 Go 的 `~/.moai` 条目退役（`--confirm-home`）、整理步骤（`--confirm-tidy`）、把 `moai` 名称脚本切换到这个构建（`--confirm-switch`）、替换 Go 世代的 git 钩子（`--confirm-git-hooks`），以及把 PATH 上第一个的 v3 `moai` 挪到一边（`--confirm-go-aside <token>`，它单独运行）。没有 `--confirm` 时，每一项都仍只是预览。它们属于[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)。

## 界面语言

`moai update` 的界面和 `moai config models --ask` 的提问，每次运行只用一种界面语言显示。支持韩语（`ko`）、英语（`en`）、日语（`ja`）和中文（`zh`）。按下面的顺序，第一个有值的来源决定语言：

1. `MOAI_LANG`
2. 项目 `.moai/project.yaml` 中的 `language.user_chat`
3. 主目录中记录的对话语言
4. 区域设置变量 `LC_ALL`、`LC_MESSAGES`、`LANG`（按此顺序）

任何地方都没有值时使用英语。指向其他语言的值同样使用英语，并且不再查看后面的来源：`MOAI_LANG=fr` 时，即使项目设置为 `ko` 也是英语。只为某一次运行指定语言时，这样写：

```sh
MOAI_LANG=zh moai update
```

错误消息和失败原因保持英语，`--help` 和 `--json` 的输出也是英语。输出到管道（非终端）的内容和静默输出（`MOAI_OUTPUT=quiet`）不随语言变化。

## 当文件处于冲突

当文件的字节与 MoAI 要写入的不同，且 MoAI 没有写过它的记录时，预览把该文件标为 `conflict`：可能是你编辑过它，也可能是更早的安装没有留下记录。更新绝不自己覆盖冲突。对于技能、代理和规则文件（`~/.claude/rules/moai.md`、`~/.claude/rules/moai-flow.md`），预览会提供替换方案：它列出文件、备份文件夹和一个**确认令牌**，令牌绑定层、宿主和每个文件的确切字节。把它加进确认的那次运行：

```sh
moai update --confirm <plan-digest> --confirm-conflict-replace <token>
```

带上令牌后，更新先把该层的每个冲突文件复制到 `~/.moai/backups/`，读回每份副本，然后才写入包中的字节。如果复制失败，或预览之后文件又变了，该层的冲突文件一个都不会写。没有令牌时每个文件保持原样；与计划中任何内容都不匹配的令牌，会在写入任何东西之前让更新停止；一个令牌只覆盖一层 — 代理和规则各需要自己的令牌。

## 低层的 plan/apply 组合

`moai update-plan <home> <stage>` 逐宿主预览 update 会向宿主副本写入什么，`moai update-apply` 应用该预览。它们是 `update` 之下的低层步骤：要更新 MoAI，运行 `update`；要预览项目自己的文件，运行 `project-update-plan`（见 [项目设置](/zh/workflow/project-setup/)）。只有当你同时持有主目录文件夹和一个暂存的包（带有 `SKILL.md` 的包目录）时，才使用这一对。plan 通过标准输入传入，并且必须与对相同输入重新计算的结果一致。

## 恢复

`moai recovery-plan <home>` 预览如何恢复更新留在 pending 的宿主 — 只读地显示哪些宿主副本停在了"已开始"和"已提交"之间。`moai recovery-apply` 只撤销该次更新在这些宿主上的改动；plan 通过标准输入传入，并且必须与重新计算的结果一致。想撤销的一次 apply：`moai apply-recover --receipt <id> <project>` 精确撤销该次 apply 发布的文件；之后被改动过的文件会被跳过，绝不覆盖。

## 当项目落后时

MoAI 在项目的 generation manifest 里记录最后一次应用项目文件的构建。当这条记录比现在安装的 moai 旧时，会话开始文本里会带上一句话，让会话请你运行 `/moai update`，状态栏的 MoAI 项会在构建号后面显示 `(🙏 /moai update)`。应用更新会重新记录当前构建，两个提示都会消失。这一世代从未应用过的项目两个提示都没有；两处显示见 [项目设置](/zh/workflow/project-setup/) 和 [宿主设置](/zh/setup/host-settings/)。

## 结束提示

在终端里，技能和代理就位后结束的安装，以及以"已是最新"或"全部应用完成"结束的 `moai update`，都会以四行收尾：官方文档在哪里（https://adk.mo.ai.kr），以及请求 GitHub star（https://github.com/modu-ai/moai-adk）。这两句话用韩语、日语、中文或英语显示，语言按与[界面语言](#界面语言)相同的顺序决定。失败、被拒绝或还有事情没做完的运行不显示它们，管道输出和 `--json` 输出也不显示。显示它们不发网络请求，也不写文件。

## MoAI 安装在哪里

安装脚本（见 [安装](/zh/start/install/)）把每个版本放在 `~/.moai/versions/<version>/bin/moai`，并从 `~/.moai/path` 链接 `moai` 命令，所以各版本并存，升级只替换一个链接。脚本安装的是 v4 发行版；从源码构建是另一种方式（[安装](/zh/start/install/)）。

## 接下来去哪里

[宿主设置](/zh/setup/host-settings/)是更新所刷新的内容，[安装](/zh/start/install/)是这些命令保持最新的首次安装。
