---
title: 更新与恢复
description: 从已安装的包更新 MoAI，逐宿主应用写入，并在更新把宿主留在 pending 时恢复。
sidebar:
  order: 4
source_blob: "deeef3139d38069985c85449310cf3488edca3fa"
---

`moai update` 从已安装的包更新 MoAI：它预览将要写入的内容，只问一次，只在得到肯定时写入。当一次更新把一个**宿主**（这台机器上的 Claude Code 安装）留在一半 — 开始了但没完成 — 恢复命令会显示它并撤销它。本页介绍更新命令、它的底层 plan/apply 对、恢复，以及修复某次 apply 发布过的文件。

```mermaid
flowchart LR
    upd["moai update<br/>预览，只问一次，写入"] --> done["宿主已提交"]
    upd -->|"某个宿主留在 pending"| rp["recovery-plan<br/>预览恢复"]
    rp --> ra["recovery-apply<br/>在那里撤销更新"]
```

## moai update

`moai update` 从随这个二进制而来的包安装宿主需要的副本：`moai` 技能（Claude Code 为运行工作流而加载的指令包）和基础代理，外加宿主设置文件中 MoAI 的受管段落。它展示检查了什么、什么会变化、接下来做什么，然后只问一次；只有肯定才写入。无法提问的运行改为传入预览的 digest：`moai update --confirm <plan-digest>`。在终端上输出是可读的摘要；管道得到 JSON 信封。当一切已安装且是最新时，它会照实说明。

更新还带着各自确认 token 背后的 Go 时代清理（归档 Go 遗留物、退役 Go 的 `~/.moai` 条目、整理步骤、命令名切换）— 这些属于[从 Go 世代迁移](/zh/start/migrate-from-go/)。

要记住两条边界：

- `moai update` 刷新宿主副本，不刷新项目已应用的文件。项目已应用的文件比安装的构建更旧意味着什么，见下一节。
- `moai update` 绝不在没有钩子的地方安装钩子。已安装 MoAI 钩子集的项目，其钩子集由更新重写；想要钩子的项目先运行 `hooks-plan` 和 `hooks-apply`（见[Claude Code 与 git 设置](/zh/setup/host-settings/)）。

## plan/apply 对

`moai update-plan <home> <stage>` 逐宿主预览更新写入宿主副本的内容。它是 `update` 底下的一层：要更新 MoAI，运行 `update` — 它用已安装的包预览并只问一次；要预览项目自己的文件，运行 `project-update-plan`（见[项目设置](/zh/workflow/project-setup/)）。只有同时持有 home 文件夹和一个暂存包（带着 `SKILL.md` 的包目录，update-apply 从它应用）时才用 `update-plan`。`moai update-apply` 逐宿主应用那份预览：plan 走标准输入，且必须与同一输入的新一次重新计算匹配。

## 恢复

`moai recovery-plan <home>` 预览恢复被更新留在 pending 的宿主 — 哪些宿主副本停在了 started 与 committed 之间的只读视图。`moai recovery-apply` 只在那些 pending 宿主上撤销那次更新的改动，遵循同样的纪律：plan 走标准输入，且必须与同一输入的新一次重新计算匹配。

## 修复一次 apply

`moai apply-recover --receipt <id> <project>` 依据那次 apply 的回执，精确撤销该 apply 发布的文件。自 apply 之后被改动过的文件会被跳过，绝不覆盖。

## 当项目落后时

MoAI 在项目的 generation manifest 里记录上次应用项目文件的构建。当这条记录比现在安装的 moai 更旧时，会话开始文本里带一句话，让会话请你运行 `/moai update`；状态栏的 MoAI 项显示构建号，后面跟着 `(🔄 need update!)`。应用更新会重新记录当前构建，两个提示随之消失。本世代从未应用过的项目不带任何提示 — 两种显示见[项目设置](/zh/workflow/project-setup/)和[Claude Code 与 git 设置](/zh/setup/host-settings/)。

## MoAI 安装在哪里

发行版安装把每个版本放在 `~/.moai/versions/<version>/bin/moai`，并从 `~/.moai/path` 链接出 `moai` 命令，因此版本并排共存，升级只替换一个链接。`bin-names-plan` 和 `bin-names-apply` 辅助命令管理本次构建版本文件夹内的链接 — 见[安装](/zh/start/install/)。

## 接下来该看哪里

[Claude Code 与 git 设置](/zh/setup/host-settings/)是更新所刷新的内容，[安装](/zh/start/install/)是这些命令保持最新的首次安装。
