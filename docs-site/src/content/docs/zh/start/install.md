---
title: 安装
description: 从发行版或源码安装 MoAI ADK，确认安装结果，并了解它的状态存放在哪里。
sidebar:
  order: 1
source_blob: "8b6c7bbad7a1edd4a06f1bfd93628ae2893ac07f"
---

MoAI 只安装一个命令，名为 `moai`。本页介绍你需要准备什么、两种安装方式、如何检查安装，以及 MoAI 把状态保存在哪里。

## 需要准备什么

- **Git** — MoAI 的工作流在 git 仓库中运行。
- **一份 Claude Code 安装** — MoAI 在 Claude Code 中启动它的会话；Claude Code 由你自己安装并登录。z.ai GLM 经由同一个启动器运行（`moai glm`）。
- **[rustup](https://rustup.rs/)** — 仅从源码构建时需要；工具链版本锁定在仓库的 `rust-toolchain.toml` 中。

支持的平台：Apple 芯片的 macOS、Linux x86_64 和 Windows x86_64。不支持 Intel macOS 和 Linux arm64 — 安装脚本在这两种平台上会在下载或写入任何东西之前停下，并给出 “Unsupported platform” 消息。

## 从发行版安装

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

在 Windows（PowerShell）上：

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

Rust 发行版尚未发布，因此在撰写本文时这些地址提供的仍是 Go 版的安装脚本。在 Rust 发行版发布之前，请从源码构建（见下一节）。脚本支持 `--version <V>` 来固定版本，`--channel rc` 来同时接受候选发布版（预发布版本）。两个脚本都不会改动你的 PATH 或 shell 配置文件：如果之后 `moai` 命令不在 PATH 上，脚本会打印需要添加的那一行，由你自己添加。

## 从源码构建

前提条件：Git 和 rustup。构建产物是一个二进制文件，名为 `moai`。

```sh
git clone https://github.com/modu-ai/moai-adk.git
cd moai-adk
git checkout v2026.11.0
cargo build --release --locked
./target/release/moai --version
```

最后一行应打印 `moai 2026.11.0-rc.1 (rust)`。把构建出的二进制放到 PATH 上的某个位置；在做到这一点之前，也可以按路径直接运行它。

## 检查安装

```sh
moai --version
```

第一行显示为 `moai <version> (rust)` — 例如 `moai 2026.11.0-rc.1 (rust)`。`(rust)` 结尾正是把这一代与安装同名命令的 MoAI Go 版区分开来的标志。当 PATH 上排在前面的是另一个 `moai` — 或者根本没有安装时 — 技能会停下来并说明情况，而不是对着错误的二进制运行。

`moai install-inspect` 显示已安装的 MoAI 二进制：这台机器上哪些版本装在哪里，以及它们使用哪个用户状态文件夹。

## `moai update` 安装什么

`moai update` 把 `moai` 技能（Claude Code 为运行工作流而加载的指令包）和基础代理（工作流把各个步骤交给它们处理的辅助会话）安装到它找到的 Claude Code 中。它会先展示将要写入的内容，然后询问；只有你确认后才会写入。宿主设置文件中 MoAI 的片段也是这次写入的一部分。当一切已经安装且是最新时，它会照实说明。更新命令及其修复工具见[更新](/zh/setup/update/)。

## 状态保存在哪里

**状态**是 MoAI 存放其记录和设置的文件夹。普通的 `moai` 命令把项目状态放在项目的 `.moai/` 文件夹里，把用户状态放在你 home 目录的 `.moai/` 文件夹（`~/.moai/`）里。发行版安装会把每个版本放在 `~/.moai/versions/<version>/bin/moai`，并从 `~/.moai/path` 链接出 `moai` 命令，因此多个版本可以并存，升级只替换一个链接。会写入受管文件的命令 — 宿主设置、钩子（宿主在固定时机运行的小脚本）、技能副本 — 都会先展示写入计划，并且只应用你确认过的计划。

## 安装辅助命令

- `moai install-inspect` — 显示已安装的 MoAI 二进制。
- `moai bin-names-plan` — 预览本次构建版本文件夹中的 `moai` 文件。更名之前安装的版本保留了 `moai-cli` 这个文件名；计划会说明本次构建的文件夹里是哪个名字，`moai bin-names-apply` 则把预览的 `moai` 链接建出来，让两个名字解析到同一个二进制。只会改动本次构建自己的版本文件夹 — PATH、shell 文件和机器上任何其他 `moai` 都不会被写入。
- `moai build-number` — 发放下一个安装构建号。开发构建的版本号格式为 `{head}.{yearweek}.{build}`；该命令在加锁的前提下把下一个号码追加到 `~/.moai/projects/` 下的日志中，因此两个构建永远不会拿到同一个号码。

## 启动会话

`moai cc` 启动一个 Claude Code 会话，`moai glm` 在 z.ai GLM 上启动一个。启动器接受 `--model`、`--effort`、`--name`、`--permissions` 等选项；`--dry-run` 以 JSON 打印它们将启动的命令，但不真正启动。完整选项列表和会话角色见[会话](/zh/setup/sessions/)，首次会话的操作顺序见[首次运行](/zh/start/first-run/)。
