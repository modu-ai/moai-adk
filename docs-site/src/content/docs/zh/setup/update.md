---
title: 更新与恢复
description: 从已安装的包更新 MoAI，逐宿主应用写入，并在更新把宿主留在 pending 时恢复。
sidebar:
  order: 4
source_blob: "927b63e49dd943e240bde83dac4bb048286d3489"
---

`moai update` 从已安装的包更新 MoAI：它先预览将要写入的内容，询问一次，只有回答“是”才写入。当一次更新把某个**宿主**（这台机器上的 Claude Code 安装）留在做了一半的状态（已经开始但没有完成）时，恢复命令会把它显示出来并撤销。本页介绍更新命令、它之下的低层 plan/apply 组合、恢复，以及修复一次 apply 所发布的文件。

```mermaid
flowchart TD
    upd["moai update<br/>预览、询问一次、写入"] --> done["各宿主已提交"]
    upd -->|"某个宿主停在 pending"| rp["recovery-plan<br/>预览恢复"]
    rp --> ra["recovery-apply<br/>撤销该宿主上的更新"]
```

## moai update

`moai update` 从随这个二进制文件一起提供的包中，安装宿主需要的副本：`moai` 技能（Claude Code 加载以运行工作流的指令包）和基础代理，以及宿主设置文件里 MoAI 的受管小节。它先显示检查了什么、会改变什么、接下来该做什么，然后询问一次；只有回答“是”才写入。无法询问的运行，改为传入预览的摘要：`moai update --confirm <plan-digest>`。在终端里输出的是易读的摘要；管道得到的是 JSON 信封，`--json` 可以让终端里也输出信封。如果一切都已安装且是最新的，它会这样说明。

更新还把 Go 时代的清理工作放在各自的确认选项后面一并携带：归档 Go 遗留文件（`--confirm-cleanup`）、让 Go 的 `~/.moai` 项目退役（`--confirm-home`）、整理步骤（`--confirm-tidy`）、把 `moai` 名称脚本切换到当前构建（`--confirm-switch`），以及替换 Go 世代的 git 钩子（`--confirm-git-hooks`）。处于冲突的文件有自己的选项 `--confirm-conflict-replace`（见下文），PATH 上第一个 `moai` 是 v3 的情况也有自己的选项 `--confirm-go-aside <token>`，它单独运行（见[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)）。没有 `--confirm` 时，它们各自仍只是预览。这些属于[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)。

有两条边界需要记住：

- `moai update` 刷新的是宿主副本，不是项目已应用的文件。项目已应用的文件比已安装的构建旧时意味着什么，见下一节。
- `moai update` 不会在没有钩子的地方安装钩子。已经安装过 MoAI 钩子集合的项目，更新会重写这个集合；想要钩子的项目要先运行 `hooks-plan` 和 `hooks-apply`（见[宿主设置](/zh/setup/host-settings/)）。

## 安装或更新结束时

**结束提示。** 在终端中，当安装结束且技能与代理已就位，或 `moai update` 以“已是最新”或“全部应用完成”结束时，最后会显示四行：官方文档的位置（https://adk.mo.ai.kr）和 GitHub Star 的请求（https://github.com/modu-ai/moai-adk）。如果你的语言是韩语、日语或中文，这两句话用该语言显示，否则用英语。失败、被拒绝或还有未完成内容的运行不显示它们，管道输出和 `--json` 输出里也没有。显示这些内容不访问网络，也不写任何文件。

**参与改进 MoAI。** 在终端中，安装脚本和 `moai update` 会在上述提示之前询问一次是否参与（直接回车表示“是”）。此时不会发送任何内容。参与之后，如果 `moai` 自身在你的终端里异常退出，它会显示一份隐去敏感内容的 Issue 草稿：版本、操作系统、命令名、源码位置，以及一行隐去了值、路径和名称的错误信息。随后询问是否发送，默认是“否”。回答“是”后，草稿会用你自己的 `gh` 账号发布到公开仓库 github.com/modu-ai/moai-adk；如果没有已登录的 `gh`，只显示草稿和新建 Issue 的地址。同一个错误不会询问两次。CI、管道和 Claude Code 会话中不会询问，带 `--yes` 的安装也不询问。

`moai participation` 显示当前的回答，`moai participation off` 和 `on` 修改回答。回答保存在 `~/.moai/config/participation.yaml`。

## 文件冲突时

当文件的字节与 MoAI 要写入的内容不同，而且 MoAI 没有写过它的记录时，预览会把该文件标为 `conflict`：可能是你改过它，也可能是更早的安装没有留下记录。更新不会自己覆盖冲突文件。对于技能、代理和规则文件（`~/.claude/rules/moai.md`、`~/.claude/rules/moai-flow.md`），预览会改为提供替换方案：列出文件、备份文件夹和一个**确认令牌**（一段短代码，绑定层、宿主和每个文件的确切字节）。把令牌加到确认的那次运行里：

```sh
moai update --confirm <plan-digest> --confirm-conflict-replace <token>
```

带上令牌后，更新会先把该层所有冲突文件复制到 `~/.moai/backups/`（技能用 `<UTC>-<host>-conflict`，代理用 `<UTC>-claude-agents-conflict`，规则用 `<UTC>-claude-routing-conflict`），读回每份副本核对，然后才写入包中的字节。如果复制失败，或预览之后文件又变了，该层的冲突文件一个也不会写。没有令牌时所有文件保持原样，与计划不匹配的令牌会在写入任何内容之前让更新停止。一个令牌只覆盖一层，所以代理和规则要各用各的令牌。链接、层文件夹之外的文件、旧的平铺代理文件（终端会逐个询问）以及无法创建备份的主目录状态文件夹，都不提供替换方案；预览会说明还剩什么没做。

## plan/apply 组合

`moai update-plan <home> <stage>` 逐宿主预览更新会向宿主副本写入什么。它是 `update` 之下的低层步骤：要更新 MoAI，请运行 `update`，它会用已安装的包预览并询问一次；要预览项目自己的文件，请运行 `project-update-plan`（见[项目设置](/zh/workflow/project-setup/)）。只有当你同时拥有主目录文件夹和一个暂存的包（带有 `SKILL.md` 的包目录，也就是 update-apply 所应用的状态）时，才使用 `update-plan`。`moai update-apply` 逐宿主应用该预览：plan 通过标准输入传入，并且必须与对相同输入重新计算的结果一致。

## 恢复

`moai recovery-plan <home>` 预览如何恢复更新留在 pending 的宿主：只读地显示哪些宿主副本停在了“已开始”和“已提交”之间。`moai recovery-apply` 只撤销该次更新在这些 pending 宿主上的改动，遵循同样的纪律：plan 通过标准输入传入，并且必须与重新计算的结果一致。

## 修复一次 apply

`moai apply-recover --receipt <id> <project>` 依据一次 apply 的 receipt（执行记录），精确撤销该次 apply 所发布的文件。apply 之后被改动过的文件会被跳过，绝不覆盖。

## 当项目落后时

MoAI 在项目的 generation manifest 中记录最后一次应用项目文件的构建。当这条记录比现在安装的 moai 旧时，会话开始文本里会带上一句话，让会话告诉你运行 `/moai update`，状态栏里的 MoAI 项会在构建号后面显示 `(🙏 /moai update)`。应用更新会重新记录当前构建，两个提示都会消失。这一世代从未应用过的项目两个提示都没有；两处显示见[项目设置](/zh/workflow/project-setup/)和[宿主设置](/zh/setup/host-settings/)。

## MoAI 安装在哪里

安装脚本（见[安装](/zh/start/install/)）把每个版本放在 `~/.moai/versions/<version>/bin/moai`，并从 `~/.moai/path` 链接 `moai` 命令，所以各版本并存，升级只替换一个链接。在首个 v4 发行版之前，脚本仍然提供 Go 版，v4 要从源码构建。

## 接下来去哪里

[宿主设置](/zh/setup/host-settings/)是更新所刷新的内容，[安装](/zh/start/install/)是这些命令所保持最新的首次安装。
