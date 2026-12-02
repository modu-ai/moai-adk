---
title: 首次运行
description: 首次会话的操作顺序 — 安装技能和代理、启动会话、设置项目、提出第一个请求。
sidebar:
  order: 2
source_blob: "56a4fa50cad120201b8344290a34d713cb087858"
---

二进制装到机器上之后（见[安装](/zh/start/install/)），首次会话遵循一个固定顺序：更新宿主副本，在项目文件夹里启动会话，设置项目，然后提出第一个请求。

```mermaid
flowchart TB
    install["安装 moai 二进制<br/>一行脚本（源码构建见 CONTRIBUTING）"] --> update["moai update<br/>安装技能和代理"]
    update --> cc["在项目文件夹里运行 moai cc<br/>启动一个 Claude Code 会话"]
    cc --> project["/moai project<br/>检测、访谈、写入 profile"]
    project --> request["第一个请求<br/>在 Claude Code 对话框输入 /moai <请求>"]
```

## 1. `moai update`

`moai update` 把 `moai` 技能（Claude Code 为运行工作流而加载的指令包）和基础代理（工作流把各个步骤交给它们处理的辅助会话）安装到它找到的 Claude Code 中。MoAI 管理的文件（技能、基础代理、主机设置中的 MoAI 管理段）会替换为新版本，你自己写的内容和项目数据保持不变。它会先展示要写入的内容，然后询问；只有你确认后才会写入。更新写入的内容之后也可以用 [更新](/zh/setup/update/) 中的恢复命令撤销。整理上一世代遗留文件的步骤会在预览中列出清单，只有在单独确认后才会移动到保管文件夹，不会删除。只有当技能尚未安装时，安装器才会把这一步打印为你的下一步 — 已经装好的机器会直接跳到启动会话。装好之后，你启动的每个会话背后都是同一套工作流文本。

## 2. 在项目文件夹里运行 `moai cc`

新建或进入一个项目文件夹，在那里启动会话：

```sh
moai cc
```

这会以启动器的默认设置启动一个**会话**（在你的项目文件夹里工作的一段 Claude Code 对话）。`moai glm` 在 z.ai GLM 上启动同样的会话。启动选项 — `--model`、`--effort`、`--name`、`--permissions`、`--dry-run` — 列在[会话](/zh/setup/sessions/)中。会话启动时没有任何角色；设置项目不需要角色。

## 3. 在会话中输入 `/moai project`

把 `/moai project` 作为第一条消息输入。MoAI 会检测项目的事实 — 它的语言、清单文件和已有的 MoAI 文件夹 — 逐项向你提问，记录你确认的工具和方法，并给出代码地图（对项目文件和符号构建的索引）。这些回答成为项目的 **profile**（记录下来的项目事实：语言、工具、方法、宿主和工作流设置），写入项目中的 `.moai/project.yaml`。访谈背后的命令，以及更新或重跑它的方式，见[项目设置](/zh/workflow/project-setup/)。

## 第一个请求

设置完成后，提出第一个请求：在 Claude Code 对话框中输入 `/moai <请求>` — 请求用自己的话写即可。例如 `/moai read this project and summarize how the retry logic works`。MoAI 会选出与请求匹配的**路由**（MoAI 对每一类请求所遵循的命名模式）— READ、PLAN、RUN、AUDIT、SYNC、PROJECT、UPDATE、AGENT 或 LEADER — 并运行它；路由名永远不需要你自己输入。路由的辅助代理逐个阶段完成工作，会话带着证据汇报：运行过哪些命令、结果如何。

## 接下来读什么

[工作原理](/zh/concepts/how-it-works/)解释路由、基础代理，以及卡片、SPEC 和证据如何衔接 — 这也是其余工作流页面使用的词汇。
