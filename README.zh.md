<p align="center"><img src="assets/images/moai-adk-og.jpg" alt="MoAI-ADK（Agentic Development Kit）：日落时分海岸边摩艾石像的像素画" width="720" /></p>

# MoAI ADK

MoAI ADK 是一个开源开发套件，通过一个 `moai` skill，在 Claude Code 中运行同一套工作流（读取 → 计划 → 执行 → 验证 → 评审 → 同步），并以本地卡片（`moai card`）作为工作账本。第 4 版是用 Rust 重写的世代，第一个发行版是 4.2650.0。

<div align="center">

**用 Claude Code 计划、构建、验证和评审：一个共用的 `moai` skill、一份本地卡片账本，以及每项改动落地前的独立评审。**

[![GitHub stars](https://img.shields.io/github/stars/modu-ai/moai-adk?style=flat&label=%E2%98%85&color=08C)](https://github.com/modu-ai/moai-adk) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-08C?style=flat)](LICENSE) [![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](Cargo.toml) [![Host: Claude Code](https://img.shields.io/badge/Claude%20Code-D97757?style=flat)](https://claude.com/claude-code) [![Platforms: macOS arm64, Linux x86_64, Windows x86_64](https://img.shields.io/badge/macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Windows%20x86__64-4493F8?style=flat)](#状态与兼容性) [![Documentation](https://img.shields.io/badge/docs-adk.mo.ai.kr-08C?style=flat)](https://adk.mo.ai.kr)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · **中文**

[安装](#安装) · [首次运行](#首次运行) · [文档](https://adk.mo.ai.kr) · [发行版](https://github.com/modu-ai/moai-adk/releases)

</div>

> **状态：v4 已发布。** 本仓库包含的是 Rust 世代（v4，命令为 `moai`）。版本号形式为 `4.<yearweek>.<n>`，第一个发行版是 `4.2650.0`（[发行列表](https://github.com/modu-ai/moai-adk/releases)）。之前的 Go 3.x 世代仍保留在 [`main`](https://github.com/modu-ai/moai-adk/tree/main) 分支上（最新为 `v3.1.2`）。

## 适用人群

适合使用 Claude Code（或通过同一个启动器使用 z.ai GLM）开发软件，并希望每项改动在落地前都带有验证记录和独立评审的开发者与团队。

## 为什么选择 MoAI ADK

下面每一条，都是 `moai` 命令或 skill 现在实际在做的事。这些命令真实存在，`moai --help` 会列出它们。

- **一个 skill，一套工作流。** 一个 `moai` skill 涵盖读取、计划、执行、评审、同步、项目设置、更新、改进，以及两种团队角色（`agent` 和 `leader`）。宿主只加载请求所需的那一部分。
- **可以核对的验证。** `moai check affected` 会挑出一项改动可能破坏的测试、扫描、格式化和 lint，并在一个资源名额内运行。卡片会记录每条命令及其退出码，没有运行的检查报告为 `not_run`，绝不算作通过。
- **由别人来评审。** 写这项改动的会话不会评审它。另一个会话读取确切的提交并记录结论，改动只会落地到本地集成分支一次。
- **本地优先。** 卡片、备注和结论都在本地账本（`moai card`）里，不必等待服务器。GitHub 只用于发布，`moai card-import-plan` 可以把仓库中未关闭的 Issue 导入为卡片。
- **先预览，再应用，并且有回退的路。** 写文件的命令分成两步：`-plan` 命令什么也不写，只打印摘要；`-apply` 命令没有这份摘要就拒绝运行。钩子集合、状态目录迁移、指令文件替换和更新，各自都有 `-revert` 命令或恢复命令。
- **从 v3 安全迁移。** 安装脚本和 `moai update` 在动 Go 3.x 的环境之前会先询问，把旧状态移入备份，并打印撤销这次移动的命令。见[从 v3.x 迁移到 v4.x](docs-site/src/content/docs/zh/start/migrate-from-go.md)。
- **并行工作不冲突。** 一张卡片由一个会话在自己的工作树里持有，每次写入前都会检查写入范围。
- **成本与宿主可选。** `moai cc` 启动 Claude Code，`moai glm` 在 z.ai GLM 上启动同样的会话，密钥保存在 moai 自己的密钥库里。
- **代码地图。** `moai index-build` 会为仓库建立索引，供 skill 查找代码。
- **用你的语言。** 对话语言可在 English、한국어、日本語、中文 中选择，安装时选择（菜单或 `--language`），设置项目配置时会再问一次；命令输出的文字始终是英文。

## 工作原理

```mermaid
flowchart TD
    I["SPEC 与卡片<br/>设计与范围"] --> C["领取卡片"]
    C --> W["自己的工作树"]
    W --> R["实现"]
    R --> V["验证：运行检查，<br/>记录退出码"]
    V --> A["由另一个会话<br/>独立评审"]
    A --> L["只在本地集成分支上<br/>落地一次"]
    L --> P["仅发布时：一个发布分支，<br/>一个指向 v4 的拉取请求"]
```

- **一张卡片，一个会话。** SPEC 是设计，卡片及其备注记录状态。
- **没有亲眼看到，就不下结论。** 只有命令实际运行过、输出也读过，检查才算通过。
- **独立评审。** 由作者以外的会话评审确切的 head 提交并记录结论。一项改动只有带着检查结果和通过的结论，才会落地。
- **GitHub 只用于发布。** 拉取请求和 CI 只在发布时出现：一个发布分支 `release/v{head}.{yearweek}.{n}`，一次在 Linux、macOS 和 Windows 上测试并构建的 CI 运行，以及一个指向 `v4` 的发布拉取请求。

宿主加载的工作流正文位于 [skills/moai/](skills/moai/SKILL.md)。

## 安装

### 通过发行版安装

安装脚本是 `install/install.sh`（macOS 和 Linux）和 `install/install.ps1`（Windows），从下面的地址获取：

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

安装脚本会找到最新的 `moai-adk-v<version>` 发行版（或你用 `--version` 指定的版本），从发行版下载适合你平台的归档（`moai-<target>.tar.xz`，Windows 为 `.zip`）及其 `.sha256`；校验和缺失或不一致时，在写入任何东西之前就停止。它从不修改你的 PATH 或 shell 配置文件，只会打印需要添加的那一行。脚本的行为和可用选项见 [install/README.md](install/README.md)。

### 这台机器上已经有 v3 时

如果 PATH 上第一个 `moai` 是 v3，安装脚本会问两个问题，每个问题都展示回答“是”会做的事。对第一个问题回答“是”，它会停止用该文件运行的 v3 进程（只用 SIGTERM，从不用 SIGKILL）。对第二个问题回答“是”，它会把 Go 世代的 `~/.moai` 移入备份，并安装 skill 和 agent。最后，在 v3 文件所在的文件夹里把它重命名为 `moai.v3-backup-<UTC>`。不会删除任何东西，并会打印一行撤销重命名的命令。回答“否”、没有终端或文件夹不可写时，该步骤不改动任何东西，只打印确切的命令。具体步骤以及另一条路径（v3 的 `moai update`）见[从 v3.x 迁移到 v4.x](docs-site/src/content/docs/zh/start/migrate-from-go.md)。

### 通过源码安装

想自己构建，请按 [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source) 中的步骤操作。

### 用 z.ai GLM 降低成本

> 💡 **推荐 z.ai GLM**：通过[这个推荐链接](https://z.ai/subscribe?ic=1NDV03BGWU)注册 z.ai 可获得赠送的额度（token）。这个推荐链接以及由它获得的推荐奖励额度，都用于 moai-adk 的开源开发。也有免费模型（GLM-4.7-Flash、GLM-4.5-Flash），请参阅 [z.ai 定价](https://docs.z.ai/guides/overview/pricing)。

MoAI ADK 运行的是你自己安装的 Claude Code，Claude Code 连接你的 Claude 账号或 GLM 这样的其他提供方；登录由 Claude Code 负责。你选择使用的提供方密钥（例如 GLM 密钥）保存在 moai 自己的密钥库里（`moai key-set glm`）。`key-use` 把项目绑定到一个具名密钥，`key-which` 显示某次启动用的是哪个密钥，`key-list` 列出已保存的密钥及其绑定的项目。

## 首次运行

安装脚本结束时会按以下顺序打印后续步骤：

1. `moai update` 安装 MoAI 的 skill 和 agent（先显示要写入的内容，再征求确认）。只有在 skill 尚未安装时，安装脚本才会打印这一步。
2. 在项目目录中执行 `moai cc`（或 `moai glm`）启动会话。
3. 在会话中运行 `/moai project` 完成项目设置。

之后，你可以在项目根目录打开的 Claude Code 会话里，用自然语言发出第一个请求：`/moai read this project and set it up`。

安装脚本是针对临时的主目录和本地的测试发行版做过测试的（`tests/install_script_cli.rs`、`tests/install_archive_cli.rs`）。宿主加载 skill 的端到端运行目前还没有记录（`not_run`），请把你的发现告诉我们。

`moai --help` 列出可以直接使用的命令。要列出全部命令（包括供 skill 调用的基础组件），请给 `help` 命令加上 `--all` 选项。

在终端中，当安装结束且 skill 与 agent 已就位，或 `moai update` 以“已是最新”或“全部应用完成”结束时，最后会显示官方文档地址（[adk.mo.ai.kr](https://adk.mo.ai.kr)）和 GitHub Star 的请求。管道输出和 `--json` 输出不带这些内容。

## 参与改进 MoAI（可选）

在终端中，安装脚本和 `moai update` 会询问一次是否参与（直接回车表示“是”）。此时不会发送任何内容。参与之后，如果 `moai` 自身在你的终端里异常退出，它会显示一份隐去敏感内容的 Issue 草稿：版本、操作系统、命令名、源码位置，以及一行隐去了值、路径和名称的错误信息。随后询问是否发送，默认是“否”。回答“是”后，草稿会用你自己的 `gh` 账号发布到公开仓库 github.com/modu-ai/moai-adk；如果没有已登录的 `gh`，只显示草稿和新建 Issue 的地址。同一个错误不会询问两次。CI、管道和 Claude Code 会话中不会询问，带 `--yes` 的安装也不询问。

```sh
moai participation        # 显示你当前的回答
moai participation off    # 停止参与（`on` 重新参与）
```

## 状态与兼容性

| 项目 | v4（Rust） | Go 3.x（`main` 分支） |
| --- | --- | --- |
| 语言 | Rust | Go |
| 命令 | `moai` | `moai` |
| 版本 | `4.<yearweek>.<n>`，第一个发行版 `4.2650.0` | 最新发行版 `v3.1.2` |
| 状态目录 | `.moai/`（新项目；用早期构建初始化的项目继续使用 `.moai-cli/`），`~/.moai/`（用户级；当其中带有 Go 世代的文件、迁移中途停止或无法使用时，拒绝写入） | `.moai/`、`~/.moai/` |
| 宿主入口 | 在 Claude Code 中使用 `/moai <request>`；`moai glm` 在 z.ai GLM 上启动同样的会话 | Claude Code 中的 `/moai` 命令 |

两个世代不会互相更新。它们都可能使用名为 `.moai` 的目录，因此 v4 在改动其中任何内容之前，会先读取里面的标记文件来判断该目录属于哪一方。两者的命令都叫 `moai`，用 `moai --version` 区分：v4 的第一行以 `(rust)` 结尾，并带有 HeadVer 构建版本，例如开发构建会显示 `moai 4.2650.0-dev+110 (rust)`。

版本号遵循 [HeadVer](https://github.com/line/headver)。`4` 是世代，`<yearweek>` 是构建当天的 ISO 周（`2650` 即 2026 年第 50 周）。开发构建为 `4.<yearweek>.0-dev+<构建号>`。同一周的发行版从 `.0` 开始编号（`4.2650.0`，下一个是 `4.2650.1`），分别从 `release/v4.<yearweek>.<n>` 分支生成。Cargo 包版本为 `4.0.0`，显示在 `moai --version` 的第二行。

**支持的平台：** Apple silicon 上的 macOS（`aarch64-apple-darwin`）、Linux x86_64（`x86_64-unknown-linux-gnu`）和 Windows x86_64（`x86_64-pc-windows-msvc`）。不支持 Intel macOS 和 Linux arm64，安装脚本会输出 "Unsupported platform" 并停止。CI 只在发布时运行，届时会在这三个平台上测试并构建。

目标是在这些平台上使用 Claude Code。这只是目标，不是支持承诺。

本项目的文档是站点 https://adk.mo.ai.kr ，以及它的源码，即本仓库 `docs-site/` 中的 Astro 站点，用 `npm --prefix docs-site run build` 构建。

## 基本信息

- 名称：MoAI ADK（Agentic Development Kit）
- 仓库：https://github.com/modu-ai/moai-adk
- 许可证：Apache-2.0（[LICENSE](LICENSE)）
- 实现语言：Rust，可执行文件名为 `moai`
- 版本号形式：`4.<yearweek>.<n>`（HeadVer），第一个发行版 `4.2650.0`
- 宿主：Claude Code，以及通过同一个启动器使用的 z.ai GLM
- 平台：macOS arm64、Linux x86_64、Windows x86_64
- 工作账本：本地卡片（`moai card`）
- 发布：一个分支 `release/v{head}.{yearweek}.{n}` 和一个指向 `v4` 的拉取请求；合并门禁是 `moai/audit` 提交状态，由 `audit-gate` 根据对该拉取请求 head 的独立评审发布
- 上一世代：`main` 分支上的 Go 版 `moai` 3.x
- 网站：https://adk.mo.ai.kr

## 常见问题

**v4 和 Go 3.x 有什么不同？**
v4 是用 Rust 重写的世代，带有一个供 Claude Code 使用的共用 `moai` skill。工作账本是本地卡片，而不是 GitHub Issues，GitHub 只用于发布。状态保存在 `.moai/` 和 `~/.moai/` 中。当 `~/.moai/` 中带有 Go 3.x 的文件、迁移中途停止或无法使用时，任何要写入那里的普通 v4 命令都会拒绝执行且不写入任何内容，因此不会碰 Go 3.x 的环境。

**现在就能用吗？**
可以。用上面的命令安装 `4.2650.0`，然后用 `moai cc` 开始。这是 v4 的第一个发行版，宿主加载 skill 的端到端运行目前还没有记录，所以可能有不够平滑的地方，请告诉我们。`main` 上的 Go 3.x 也仍然可用。

**需要哪个宿主？**
需要你自己安装的 Claude Code。z.ai GLM 通过同一个启动器用 `moai glm` 运行。

**它会修改我主目录里的文件吗？**
v4 把用户状态保存在 `~/.moai/`。当该目录带有 Go 世代的文件、迁移中途停止或无法使用时，任何要写入那里的普通 v4 命令都会拒绝执行且不写入任何内容。生成或应用受管文件的命令（例如项目设置、宿主设置、钩子和 skill 复制）分成 plan → apply 两步：plan 什么也不写，apply 没有 plan 的摘要就拒绝运行。把 skill 安装到宿主的 skill 目录，也是这样一个明确的 apply 步骤。你的参与回答保存在 `~/.moai/config/participation.yaml`。

**如何参与贡献？**
请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。你不需要遵循维护者内部的卡片和评审流程；外部拉取请求由维护者代为处理。

## 贡献、支持与安全

- 贡献：[CONTRIBUTING.md](CONTRIBUTING.md)
- 提问与获取帮助：[SUPPORT.md](SUPPORT.md)
- 私下报告漏洞：[SECURITY.md](SECURITY.md)
- 行为准则：[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## 许可证

Apache License 2.0。见 [LICENSE](LICENSE)。

---

## Star 历史

<a href="https://www.star-history.com/?type=date&repos=modu-ai%2Fmoai-adk">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&theme=dark&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
 </picture>
</a>
