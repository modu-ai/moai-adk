---
title: 安装
description: 当前如何从源码构建 MoAI ADK v4、首个 v4 发行版之后安装脚本做什么、如何确认安装结果，以及状态存放在哪里。
sidebar:
  order: 1
source_blob: "db89dba1e86cc05add23de3079b2e2d5e99d6893"
---

MoAI 只安装一个命令，名为 `moai`。本页介绍如何获得这个命令、如何检查安装，以及 MoAI 把状态保存在哪里。

你需要 Claude Code。MoAI 的会话在 Claude Code 中启动，Claude Code 需要你自己安装并登录；z.ai GLM 经由同一个启动器运行（`moai glm`）。

支持的平台：Apple 芯片的 macOS、Linux x86_64 和 Windows x86_64。不支持 Intel macOS 和 Linux arm64，安装脚本在这两种平台上会在下载或写入任何东西之前给出 “Unsupported platform” 消息并停止。发行版上 Claude Code 加载技能的端到端测试尚未运行（`not_run`），所以请把这份平台列表当作目标，而不是保证。

## 当前的安装方式：从源码构建

目前还没有发布 v4 发行版。最新发布的发行版仍然是 Go 版的 `v3.1.2`（2026-12-07 查看）。在首个 v4 发行版之前，MoAI v4 用 Git、[rustup](https://rustup.rs/) 和 `cargo build --release --locked` 从源码构建。步骤在仓库 v4 分支的 `CONTRIBUTING.md` 中，“Build and install the binary from source” 一节。构建会生成一个名为 `moai` 的二进制文件，把它放到 PATH 上，或者直接按路径运行。

## 从发行版安装（首个 v4 发行版之后）

仓库的 `install/` 文件夹里有两个安装脚本：

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

在 Windows（PowerShell）上：

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

在首个 v4 发行版之前，这两个地址仍然提供 Go 版的脚本，所以不要为了获得 v4 而运行它们。等地址背后的文件被替换之后，脚本会做这些事：

- 从名为 `moai-adk-v<version>` 的发行版下载 `moai-<target>.tar.xz`（Windows 为 `.zip`）和 `.sha256` 文件，并校验摘要。摘要缺失或不一致时，会在向临时文件夹之外写入任何东西之前停止安装。
- 把二进制文件放到 `~/.moai/versions/<version>/bin/moai`，并从 `~/.moai/path` 链接 `moai` 命令，所以多个版本可以并存，升级只替换一个链接。
- 绝不修改你的 PATH 或 shell 配置文件。安装后如果 `moai` 命令不在 PATH 上，它们会打印要添加的那一行，由你自己添加。
- 询问是否把 `moai` 技能和基础代理安装到它们找到的 Claude Code 中。它们会先显示要写入的内容，再询问。

选项：`--version <V>` 固定版本，`--install-dir <D>` 指定 `moai` 链接所在的文件夹，`--language <code>` 设置对话语言，`--yes` 不再提问，直接接受技能和代理的安装。完整列表在 `install/README.md` 中。

## 检查安装

```sh
moai --version
```

第一行形如 `moai <version> (rust)`。开发构建会打印，例如 `moai 4.2650.0-dev+105 (rust)`。版本遵循 HeadVer：`4` 是代际，`{yearweek}` 是构建当天的 ISO 周年和周数的四位数字（2026 年第 50 周是 `2650`）。开发构建为 `4.<yearweek>.0-dev+<构建号>`。发行版为 `4.<yearweek>.<n>`，同一周的发行版从 `.0` 开始编号。Cargo 包版本为 `4.0.0`，显示在 `moai --version` 的第二行。以 `(rust)` 结尾，就是用来区分这一代与 MoAI 的 Go 版的标志，Go 版安装的命令同名。如果别的 `moai` 排在 PATH 前面，或者根本没有安装，技能会停下来并说明，而不是用错误的二进制文件运行。

`moai install-inspect` 显示已安装的 MoAI 二进制文件：这台机器上哪个版本在哪里，以及它们使用哪个用户状态文件夹。

## moai update 安装什么

`moai update` 把 `moai` 技能（Claude Code 加载以运行工作流的指令包）和基础代理（工作流把各步骤交给的辅助会话）安装到它找到的 Claude Code 中。它先显示将要写入的内容，然后询问；只有回答“是”才会写入。宿主设置文件中的 MoAI 小节也属于这次写入。如果一切都已安装且是最新的，它会这样告诉你。更新命令和修复工具见[更新与恢复](/zh/setup/update/)。

在终端中，安装脚本和 `moai update` 会询问一次是否参与改进 MoAI；安装或更新完整结束时，最后会显示官方文档地址（https://adk.mo.ai.kr）和 GitHub Star 的请求。两者都在[更新与恢复](/zh/setup/update/#安装或更新结束时)中说明。

## 状态存放在哪里

**状态**是 MoAI 保存记录和设置的文件夹。普通的 `moai` 命令把项目状态保存在项目的 `.moai/` 文件夹，把用户状态保存在你主目录的 `.moai/` 文件夹（`~/.moai/`）。会写入受管文件（宿主设置、钩子、技能副本；钩子是宿主在固定时刻运行的小脚本）的命令，会先显示写入计划，并且只应用你确认过的计划。

Go 版也可能使用同名文件夹。v4 会读取 `.moai/` 文件夹里的标记文件来判断它属于谁；如果普通 v4 命令要写入的文件夹里有 Go 版的文件，它会拒绝并且什么都不写。如何迁移这样的文件夹，见[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)。

## 安装辅助命令

- `moai install-inspect`：显示已安装的 MoAI 二进制文件。
- `moai build-number`：分配下一个安装构建号。开发构建的版本是 `{head}.{yearweek}.0-dev+{build}`；`moai build-number next` 会记录一个比之前记录的所有编号都大的新编号，所以两次构建不会拿到同一个编号，`moai build-number show` 则只读取而不写入。

## 启动会话

`moai cc` 启动一个 Claude Code 会话，`moai glm` 启动一个运行在 z.ai GLM 上的会话。启动器接受 `--model`、`--effort`、`--name`、`--permissions` 等选项；`--dry-run` 不启动任何东西，只把它将要启动的命令以 JSON 打印出来。完整的选项列表和会话角色见[会话](/zh/setup/sessions/)，第一个会话的顺序见[首次运行](/zh/start/first-run/)。
