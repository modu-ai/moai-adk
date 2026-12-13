---
title: 首次运行
description: 第一次会话的顺序 — 安装技能和代理、启动会话、设置项目、提出第一个请求。
sidebar:
  order: 2
source_blob: "02815ca7be97820e7809981af99b808b431f355f"
---

二进制文件就位之后（见[安装](/zh/start/install/)），第一次会话按 `moai --help` 打印的顺序进行：更新 → 启动会话 → 设置项目 → 第一个请求。

## 1. `moai update`

`moai update` 把 `moai` 技能和基础代理安装进它找到的 Claude Code。它先展示将要写入的内容，然后询问；只有回答"是"才会写入。你自己写的内容和项目自己的数据保持原样，恢复命令在[更新与恢复](/zh/setup/update/)。从源码构建时，这一步由你自己运行 — 安装脚本会主动提出这一步。

在真人的终端里，`moai update` 随后会询问每个工具以哪个模型和 effort 启动；如果已安装 Claude Code 且你还没选过，还会询问普通的 `moai cc` 以哪种权限模式启动：auto 模式（默认 — 大多数操作无需询问即可运行，分类模型会拦下危险操作）或权限绕过（每次工具调用都无需询问；Claude Code 文档说只应在隔离的容器和虚拟机里使用）。`moai cc` 使用你的 Claude Code 登录账号，`moai glm` 使用 moai 保管的 GLM 密钥，并和带角色的启动（`-l`、`-a`）一样始终以绕过模式启动。你的回答保存为启动器设置里的 `launcher.role_access`，写入前会先展示，并且只问一次；这次保存的回执可以把文件还原。

## 2. 在项目文件夹里运行 `moai cc`

创建或进入一个项目文件夹，然后运行：

```sh
moai cc
```

这会启动一个没有角色的 Claude Code 会话。`moai glm` 在 z.ai GLM 上启动同样的会话，启动选项列在[会话](/zh/setup/sessions/)。

## 3. `/moai project`

把 `/moai project` 作为第一条消息输入。MoAI 检测项目的事实，逐项访谈你，记录你确认的工具和方法，并提供代码地图。答案成为项目的 profile，写在 `.moai/project.yaml`；访谈背后的命令见[项目设置](/zh/workflow/project-setup/)。

## 4. 第一个请求

输入 `/moai <request>`，请求用自己的话写 — 例如 `/moai read this project and summarize how the retry logic works`。MoAI 挑出匹配的路由并运行它；你拿回的是证据：运行过的命令和它们的结果。

[工作原理](/zh/concepts/how-it-works/)解释其余文档使用的词汇。
