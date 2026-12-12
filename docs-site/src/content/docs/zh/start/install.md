---
title: 安装
description: 拿到 `moai` 二进制文件 — 今天从源码构建，首个 v4 发行版之后用安装脚本 — 然后确认安装，并了解状态存放在哪里。
sidebar:
  order: 1
source_blob: "1920713609b65cfcf4349effd6ad446bc3d3c569"
---

MoAI 只安装一个命令，名为 `moai`。你还需要一份 Claude Code 安装：MoAI 的会话在 Claude Code 中启动，Claude Code 由你自己安装并登录。z.ai GLM 通过同一个启动器运行（`moai glm`）。

## 今天的安装方式：从源码构建

目前还没有 v4 发行版发布：最新已发布的发行版仍是 Go 版的 `v3.1.2`（`gh release list`，读取于 2026-12-09；`v3.1.3` 只以 Draft 发行版的形式存在）。在首个 v4 发行版之前，用 Git 和 [rustup](https://rustup.rs/) 从源码构建：步骤在 v4 分支的 `CONTRIBUTING.md` 的 "Build and install the binary from source" 一节 — 克隆仓库（[github.com/modu-ai/moai-adk](https://github.com/modu-ai/moai-adk)），检出 `v4`，运行 `cargo build --release --locked`。

构建产物是一个名为 `moai` 的二进制文件；把它放到 PATH 上，或直接按路径运行。

目标平台：Apple 芯片的 macOS、Linux x86_64 和 Windows x86_64。Intel macOS 和 Linux arm64 不受支持 — 在这两种平台上，安装脚本会在下载或写入任何东西之前，以 "Unsupported platform" 消息停止。发行版上 Claude Code 加载技能的端到端测试尚未运行过（`not_run`），所以请把这份列表当作目标，而不是保证。

## 从发行版安装（首个 v4 发行版之后）

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

在 Windows（PowerShell）上：

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

今天这两个地址仍然提供 Go 版的安装脚本（第一个地址背后的文件打开时是 "MoAI-ADK Go Edition Installer"，读取于 2026-12-09），所以不要为了获得 v4 而运行它们。等地址背后的文件被替换之后，脚本会做这些事：

- 下载发行版归档和它的校验和，并核对摘要；摘要缺失或不一致时，在向临时文件夹之外的任何地方写入之前就停止安装。
- 把二进制文件放到 `~/.moai/versions/<version>/bin/moai`，并从 `~/.moai/path` 链接 `moai` 命令，这样多个版本并存，升级只替换一个链接。
- 绝不修改你的 PATH 或 shell 配置文件：之后如果 `moai` 不在 PATH 上，它们会打印需要添加的那一行，由你自己添加。
- 主动提出把 `moai` 技能和基础代理安装进它们找到的 Claude Code，先展示将要写入的内容，然后询问。

选项：`--version <V>` 固定版本，`--install-dir <D>` 设置链接所在的文件夹，`--language <code>` 设置对话语言，`--yes` 回答所有问题；完整列表在 `install/README.md`。

## 确认安装

```sh
moai --version
```

第一行形如 `moai <version> (rust)` — 例如 `moai 4.2650.0-dev+110 (rust)`。版本遵循 HeadVer：`4` 是代际，`{yearweek}` 是构建日期（UTC）的 ISO 周，四位数字；开发构建是 `4.<yearweek>.<serial>-dev+<build>`（`<serial>` 是该周的下一个发行版编号，尚无则为 0），发行版是 `4.<yearweek>.<n>`，`n` 对每个 head 和每一周从 `.0` 开始。末尾的 `(rust)` 用来把这一代与 Go 版区分开 — Go 版安装的是一个同名的命令。

`moai install-inspect` 列出已安装的 MoAI 二进制文件：这台机器上哪个版本在哪里。

## `moai update`

`moai update` 把 `moai` 技能和基础代理安装进它找到的 Claude Code。它先展示将要写入的内容，然后询问；只有回答"是"才会写入。在终端里，它还会问一次你是否参与改进 MoAI；一次完成的安装或更新会以文档地址（https://adk.mo.ai.kr）和一个 GitHub star 请求收尾。细节与恢复命令：[更新与恢复](/zh/setup/update/)。

## 状态存放在哪里

项目状态保存在项目的 `.moai/` 文件夹里，用户状态保存在 `~/.moai/`。会写入受管文件（宿主设置、钩子、技能副本）的命令会先展示一份写入计划。普通的 v4 命令拒绝向含有 Go 世代标记文件的 `.moai/` 文件夹写入；[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/) 讲如何移走这样的文件夹。

## 启动会话

`moai cc` 启动一个 Claude Code 会话，`moai glm` 在 z.ai GLM 上启动一个。启动选项见[会话](/zh/setup/sessions/)，第一个会话的顺序见[首次运行](/zh/start/first-run/)。
