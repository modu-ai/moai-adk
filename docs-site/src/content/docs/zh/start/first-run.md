---
title: 首次运行
description: 首次会话的操作顺序：安装技能和代理、启动会话、设置项目、提出第一个请求。
sidebar:
  order: 2
source_blob: "6c0e8ba9e4b0e7db7da55fb1c352bb356641c4eb"
---

二进制文件准备好之后（见[安装](/zh/start/install/)），首次会话遵循一个固定顺序：更新宿主副本，在项目文件夹里启动会话，设置项目，然后提出第一个请求。

```mermaid
flowchart TB
    install["准备 moai 二进制文件<br/>当前从源码构建"] --> update["moai update<br/>安装技能和代理"]
    update --> cc["在项目文件夹里运行 moai cc<br/>启动 Claude Code 会话"]
    cc --> project["/moai project<br/>检测、访谈、写入 profile"]
    project --> request["第一个请求<br/>在 Claude Code 聊天里输入 /moai <request>"]
```

## 1. `moai update`

`moai update` 把 `moai` 技能（Claude Code 加载以运行工作流的指令包）和基础代理（工作流把各步骤交给的辅助会话）安装到它找到的 Claude Code 中。MoAI 管理的文件（技能、基础代理，以及宿主设置里 MoAI 的受管小节）会被替换为新版本；你自己写的内容和项目自己的数据保持原样。它会先显示要写入的内容，然后询问；只有回答“是”才会写入，之后可以用[更新与恢复](/zh/setup/update/)里的恢复命令撤销这次更新写入的内容。清理 Go 版遗留内容的步骤会在预览里列出清单，只有你单独确认后，才会把文件移到一个保管文件夹，而不是删除。安装脚本会自己提出这一步；如果你是从源码构建的，或者在脚本里拒绝了，请自己运行 `moai update`。技能装好之后，你启动的每个会话背后都是同一份工作流文本。在终端中，该命令还会询问一次是否参与改进 MoAI（参见[更新与恢复](/zh/setup/update/#安装或更新结束时)）。

## 2. 在项目文件夹里运行 `moai cc`

创建或进入一个项目文件夹，在其中启动会话：

```sh
moai cc
```

这会用启动器的默认值启动一个**会话**（在你的项目文件夹里工作的一段 Claude Code 对话）。`moai glm` 在 z.ai GLM 上启动同样的会话。启动选项（`--model`、`--effort`、`--name`、`--permissions`、`--dry-run`）列在[会话](/zh/setup/sessions/)中。会话启动时没有角色；设置项目不需要角色。

## 3. 在会话中运行 `/moai project`

把 `/moai project` 作为第一条消息输入。MoAI 会检测项目的事实（语言、清单文件和已有的 MoAI 文件夹），逐项访谈你，记录你确认的工具和方法，并提供代码地图（为项目的文件和符号建立的索引）。答案成为项目的 **profile**（记录下来的项目事实：语言、工具、方法、宿主和工作流设置），写入项目里的 `.moai/project.yaml`。访谈背后的命令，以及更新或重新运行它的方式，见[项目设置](/zh/workflow/project-setup/)。

## 第一个请求

设置完成后，提出你的第一个请求：在 Claude Code 聊天里输入 `/moai <request>`，请求用你自己的话来写，例如 `/moai read this project and summarize how the retry logic works`。MoAI 会选出与请求匹配的**路由**（MoAI 对每一类请求所遵循的命名模式）并运行它；你从不需要自己输入路由名。该路由的辅助代理一次一个阶段地完成工作，会话最后附上证据来汇报：运行过的命令及其结果。

## 接下来读什么

[工作原理](/zh/concepts/how-it-works/)解释路由、基础代理，以及卡片、SPEC 和证据之间的关系，也就是其余工作流页面使用的词汇。
