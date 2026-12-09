# MoAI ADK

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · **中文**

MoAI ADK 是一个开源开发套件，通过一个 `moai` skill，在 Claude Code 中运行同一套工作流（读取 → 计划 → 执行 → 验证 → 评审 → 同步），并以本地卡片（`moai card`）作为工作账本。第 4 版是用 Rust 重写的世代。

> **状态：开发中，目前还没有 v4 发行版。** 本仓库包含的是 Rust 世代（v4，命令为 `moai`）。版本号形式为 `4.<yearweek>.<n>`，这一世代尚未发布任何发行版。目前已发布的最新发行版仍是 [`main`](https://github.com/modu-ai/moai-adk/tree/main) 分支上的 Go 3.x 世代（`v3.1.2`，[发行列表](https://github.com/modu-ai/moai-adk/releases)）。

## 适用人群

适合使用 Claude Code（或通过同一个启动器使用 z.ai GLM）开发软件，并希望每项改动在落地前都带有验证记录和独立评审的开发者与团队。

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
- **没有亲眼看到，就不下结论。** 只有命令实际运行过、输出也读过，检查才算通过。没有运行的检查一律报告为 `not_run`，绝不算作通过。
- **独立评审。** 由作者以外的会话评审确切的 head 提交并记录结论。一项改动只有带着检查结果和通过的结论，才会落地到本地集成分支，而且只落地一次。
- **GitHub 只用于发布。** 拉取请求和 CI 只在发布时出现：一个发布分支 `release/v{head}.{yearweek}.{n}`，一次在 Linux、macOS 和 Windows 上测试并构建的 CI 运行，以及一个指向 `v4` 的发布拉取请求。

宿主加载的工作流正文位于 [skills/moai/](skills/moai/SKILL.md)。

## 状态与兼容性

| 项目 | v4（Rust） | Go 3.x（`main` 分支） |
| --- | --- | --- |
| 语言 | Rust | Go |
| 命令 | `moai` | `moai` |
| 版本 | `4.<yearweek>.<n>`（尚无发行版） | 最新发行版 `v3.1.2` |
| 状态目录 | `.moai/`（新项目；用早期构建初始化的项目继续使用 `.moai-cli/`），`~/.moai/`（用户级；当其中带有 Go 世代的文件、迁移中途停止或无法使用时，拒绝写入） | `.moai/`、`~/.moai/` |
| 宿主入口 | 在 Claude Code 中使用 `/moai <request>`；`moai glm` 在 z.ai GLM 上启动同样的会话 | Claude Code 中的 `/moai` 命令 |

两个世代不会互相更新。它们都可能使用名为 `.moai` 的目录，因此 v4 在改动其中任何内容之前，会先读取里面的标记文件来判断该目录属于哪一方。两者的命令都叫 `moai`，用 `moai --version` 区分：v4 的第一行以 `(rust)` 结尾，并带有 HeadVer 构建版本，例如开发构建会显示 `moai 4.2650.0-dev+105 (rust)`。

版本号遵循 [HeadVer](https://github.com/line/headver)。`4` 是世代，`<yearweek>` 是构建当天的 ISO 周（`2650` 即 2026 年第 50 周）。开发构建为 `4.<yearweek>.0-dev+<构建号>`。同一周的发行版从 `.0` 开始编号（`4.2650.0`，下一个是 `4.2650.1`），分别从 `release/v4.<yearweek>.<n>` 分支生成。Cargo 包版本为 `4.0.0`，显示在 `moai --version` 的第二行。

**支持的平台：** Apple silicon 上的 macOS（`aarch64-apple-darwin`）、Linux x86_64（`x86_64-unknown-linux-gnu`）和 Windows x86_64（`x86_64-pc-windows-msvc`）。不支持 Intel macOS 和 Linux arm64，安装脚本会输出 "Unsupported platform" 并停止。CI 只在发布时运行，届时会在这三个平台上测试并构建。

目标是在这些平台上使用 Claude Code。这只是目标，不是支持承诺：宿主加载 skill 的端到端测试还没有运行过（`not_run`）。

本项目的文档是本仓库 `docs-site/` 中的 Astro 站点，用 `npm --prefix docs-site run build` 构建。官方文档地址是 https://adk.mo.ai.kr ；在第一个 v4 发行版之前，该地址显示的仍是 Go 3.x 的文档。

## 安装

### 通过发行版安装（目前还没有 v4 发行版）

仓库里有两个安装脚本：`install/install.sh`（macOS 和 Linux）和 `install/install.ps1`（Windows）。它们的地址是 `https://adk.mo.ai.kr/install.sh` 和 `https://adk.mo.ai.kr/install.ps1`，一行安装命令如下：

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

目前还没有 v4 发行版（2026-12-07 执行 `gh release list` 时只看到 Go 3.x 的发行版），所以在第一个发行版发布之前，这些地址提供的是 Go 版脚本。脚本的行为和可用选项见 [install/README.md](install/README.md)。

### 这台机器上已经有 v3 时

如果 PATH 上第一个 `moai` 是 v3，安装脚本会问两个问题，每个问题都展示回答“是”会做的事。对第一个问题回答“是”，它会停止用该文件运行的 v3 进程（只用 SIGTERM，从不用 SIGKILL）。对第二个问题回答“是”，它会把 Go 世代的 `~/.moai` 移入备份，并安装技能和代理。最后，在 v3 文件所在的文件夹里把它重命名为 `moai.v3-backup-<UTC>`。不会删除任何东西，并会打印一行撤销重命名的命令。回答“否”、没有终端或文件夹不可写时，该步骤不改动任何东西，只打印确切的命令。在 Windows 上，`install.ps1` 不会结束任何进程，步骤顺序也不同，而且尚未在 Windows 上运行过；详情见下面的页面。具体步骤以及另一条路径（v3 的 `moai update`）见[从 v3.x 迁移到 v4.x](https://adk.mo.ai.kr/zh/start/migrate-from-go/)。

### 通过源码安装

现在想运行 v4，需要从源码构建。步骤见 [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source)。

### 用 z.ai GLM 降低成本

> 💡 **推荐 z.ai GLM**：通过[这个推荐链接](https://z.ai/subscribe?ic=1NDV03BGWU)注册 z.ai 可获得赠送的额度（token）。这个推荐链接以及由它获得的推荐奖励额度，都用于 moai-adk 的开源开发。也有免费模型（GLM-4.7-Flash、GLM-4.5-Flash），请参阅 [z.ai 定价](https://docs.z.ai/guides/overview/pricing)。

## 首次运行

安装脚本结束时会按以下顺序打印后续步骤：

1. `moai update` 安装 MoAI 的 skill 和 agent（先显示要写入的内容，再征求确认）。只有在 skill 尚未安装时，安装脚本才会打印这一步。
2. 创建项目目录并进入：`mkdir my-project && cd my-project`（Windows 脚本会打印 `New-Item -ItemType Directory my-project; Set-Location my-project`）。
3. 在该目录中执行 `moai cc`（或 `moai glm`；`-l` 启动 leader，`-a` 启动 agent）启动会话，然后在会话中运行 `/moai project` 完成项目设置。

之后，你可以在项目根目录打开的 Claude Code 会话里，用自然语言发出第一个请求：`/moai read this project and set it up`。

这些首次运行步骤和请求**都还没有做过端到端测试**（`not_run`，目前没有可供测试的 v4 发行版）。

`moai --help` 列出可以直接使用的命令。要列出全部命令（包括供 skill 调用的基础组件），请给 `help` 命令加上 `--all` 选项。

在终端中，当安装结束且 skill 与 agent 已就位，或 `moai update` 以“已是最新”或“全部应用完成”结束时，最后会显示官方文档地址（https://adk.mo.ai.kr）和 GitHub Star 的请求。管道输出和 `--json` 输出不带这些内容。

## 参与改进 MoAI（可选）

在终端中，安装脚本和 `moai update` 会询问一次是否参与（直接回车表示“是”）。此时不会发送任何内容。参与之后，如果 `moai` 自身在你的终端里异常退出，它会显示一份隐去敏感内容的 Issue 草稿：版本、操作系统、命令名、源码位置，以及一行隐去了值、路径和名称的错误信息。随后询问是否发送，默认是“否”。回答“是”后，草稿会用你自己的 `gh` 账号发布到公开仓库 github.com/modu-ai/moai-adk；如果没有已登录的 `gh`，只显示草稿和新建 Issue 的地址。同一个错误不会询问两次。CI、管道和 Claude Code 会话中不会询问，带 `--yes` 的安装也不询问。

```sh
moai participation        # 查看当前的回答
moai participation off    # 停止参与（`on` 重新参与）
```

## 基本信息

- 名称：MoAI ADK（Agentic Development Kit）
- 仓库：https://github.com/modu-ai/moai-adk
- 许可证：Apache-2.0（[LICENSE](LICENSE)）
- 实现语言：Rust；可执行文件名为 `moai`
- 版本号形式：`4.<yearweek>.<n>`（HeadVer，尚无 v4 发行版）
- 宿主：Claude Code，以及通过同一个启动器使用的 z.ai GLM
- 平台：macOS arm64、Linux x86_64、Windows x86_64
- 工作账本：本地卡片（`moai card`）
- 发布：一个分支 `release/v{head}.{yearweek}.{n}` 和一个指向 `v4` 的拉取请求；合并关卡是 `moai/audit` 提交状态，由 `audit-gate` 读取对拉取请求 head 的独立评审后发布
- 上一世代：`main` 分支上的 Go 版 `moai` 3.x
- 网站：https://adk.mo.ai.kr （在第一个 v4 发行版之前提供的是 Go 3.x 世代的文档）

## 常见问题

**v4 和 Go 3.x 有什么区别？**
v4 是用 Rust 重写的世代，带有一个面向 Claude Code 的通用 `moai` skill。工作账本是本地卡片，而不是 GitHub Issues，GitHub 只用于发布。状态保存在 `.moai/` 和 `~/.moai/`。当 `~/.moai/` 带有 Go 3.x 的文件、迁移中途停止或无法使用时，需要写入该目录的普通 v4 命令会拒绝执行且不写入任何内容，因此不会影响 Go 3.x 的环境。

**现在能用吗？**
可以从源码构建，并阅读代码和文档。但目前还没有 v4 发行版，宿主端到端测试也还没有运行。日常使用的话，稳定的选择仍然是 `main` 分支上的 Go 3.x。

**需要哪个宿主？**
需要你自行安装的 Claude Code。z.ai GLM 通过同一个启动器，用 `moai glm` 运行。

**它会修改我主目录里的文件吗？**
v4 把用户状态保存在 `~/.moai/`。当该目录带有 Go 世代的文件、迁移中途停止或无法使用时，需要写入该目录的普通 v4 命令会拒绝执行且不写入任何内容。生成或应用托管文件的命令（例如项目设置、宿主设置、hook 和 skill 复制）都分为 plan → apply 两步：plan 步骤不写入任何内容，apply 步骤没有 plan 的 digest 就拒绝执行。把 skill 安装到宿主的 skill 目录，也属于这类需要显式执行的 apply 步骤。是否参与的回答保存在 `~/.moai/config/participation.yaml`。

**如何参与贡献？**
请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。你不需要遵循维护者内部的卡片和评审流程；外部拉取请求的这部分由维护者处理。

## 贡献、支持与安全

- 参与贡献：[CONTRIBUTING.md](CONTRIBUTING.md)
- 提问或寻求帮助：[SUPPORT.md](SUPPORT.md)
- 私下报告安全漏洞：[SECURITY.md](SECURITY.md)
- 行为准则：[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## 与 Anthropic 和 Claude Code 的关系

- MoAI ADK 运行的是 Claude Code。Claude Code 由你自行安装，并连接到你的 Claude 账户或 GLM 等其他提供方。
- MoAI ADK 不是 Anthropic 的产品：Anthropic 没有开发或认可它，也没有与之建立合作关系。
- 它不使用 Claude Code 或 Anthropic 的名称或标志作为自己的名称或标志。
- 它不修改 Claude Code 的可执行文件，而是按 Anthropic 发布的原样启动 Claude Code。
- 它不索要、不保存、也不转发你的 Claude 账户凭据或会话令牌；登录仍由 Claude Code 负责。你选择使用的提供方密钥（例如 GLM 密钥）保存在 moai 自带的密钥库中（`moai key-set glm`）。`key-use` 把项目绑定到一个命名的密钥，`key-which` 显示某次启动使用哪个密钥，`key-list` 列出已保存的密钥及其绑定的项目。

## 许可证

Apache License 2.0。参见 [LICENSE](LICENSE)。
