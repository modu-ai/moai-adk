# MoAI ADK

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · **中文**

MoAI ADK 是一个开源开发套件，通过一个 `moai` skill，在 Claude Code 中运行同一套工作流（读取 → 计划 → 执行 → 验证 → 审计 → 同步）。

> **状态：候选版本，尚未发布。** 本分支（`v2026.11.0`）包含的是 Rust 世代的 `2026.11.0-rc.1` 版本（命令为 `moai`），目前还没有发布任何发行资产。现在的稳定版是 [`main`](https://github.com/modu-ai/moai-adk/tree/main) 分支上的 Go 3.x 世代（[发行列表](https://github.com/modu-ai/moai-adk/releases)）。

## 适用人群

适合使用 Claude Code 开发软件，并希望每项改动在合并前都带有验证记录和独立评审的开发者与团队。

## 工作原理

```mermaid
flowchart LR
    I["SPEC and card<br/>design and scope"] --> C["Take the card"]
    C --> W["Isolated worktree"]
    W --> R["Implement"]
    R --> V["Verify: run the checks,<br/>record exit codes"]
    V --> P["Pull request<br/>Moai-Spec trailer"]
    P --> A["Independent audit<br/>by another session"]
    A --> S["moai/audit status<br/>on the exact head"]
    S --> M["Merge"]
```

- **一张卡片，一个会话。** SPEC 是设计，卡片及其备注记录状态。
- **没有亲眼看到，就不下结论。** 只有命令实际运行过、输出也读过，检查才算通过。没有运行的检查一律报告为 `not_run`，绝不算作通过。
- **独立审计。** 由作者以外的会话评审确切的 head 提交。分支 ruleset 要求拉取请求在合并前带有 `moai/audit` 提交状态。

宿主加载的工作流正文位于 [skills/moai/](skills/moai/SKILL.md)。

## 状态与兼容性

| 项目 | RC1（`v2026.11.0` 分支） | Go 3.x（`main` 分支） |
| --- | --- | --- |
| 语言 | Rust | Go |
| 命令 | `moai` | `moai` |
| 版本 | `2026.11.0-rc.1`（预发布，尚未发布） | 最新发行版 `v3.1.2` |
| 状态目录 | `.moai/`（新项目；用早期 RC 初始化的项目继续使用 `.moai-cli/`），`~/.moai/`（用户级；当 HOME 中带有本世代的标记或没有任何状态文件时使用，否则沿用早期的 `~/.moai-cli/`） | `.moai/`、`~/.moai/` |
| 宿主入口 | 在 Claude Code 中使用 `/moai <request>` | Claude Code 中的 `/moai` 命令 |

两个世代不会互相更新。它们都可能使用名为 `.moai` 的目录，因此 RC1 在改动其中任何内容之前，会先读取里面的标记文件来判断该目录属于哪一方。两者的命令都叫 `moai`，用 `moai --version` 区分（候选版本的输出行以 `(rust)` 结尾）。

**支持的平台**：Apple silicon 上的 macOS（`aarch64-apple-darwin`）、Linux x86_64（`x86_64-unknown-linux-gnu`）和 Windows x86_64（`x86_64-pc-windows-msvc`）。不支持 Intel macOS 和 Linux arm64：CI 不运行这些平台，安装脚本会输出 "Unsupported platform" 并停止。CI 在 Linux x86_64 和 macOS arm64 上运行测试，并构建 Windows x86_64；发行压缩包目前仍然只发布 macOS arm64 版本。

**RC1 的目标范围**是 Apple silicon 上的 macOS（`aarch64-apple-darwin`）配合 Claude Code。这只是目标，不是支持承诺：宿主加载 skill 的端到端测试还没有运行过。各组合的实测状态见 [docs/support-matrix.md](docs/support-matrix.md) 和 [docs/host-support-matrix.md](docs/host-support-matrix.md)。

## 安装

下面分两部分说明：通过发行版安装（目前还没有 Rust 发行版）和从源码构建。

### 通过发行版安装（目前还没有 Rust 发行版）

仓库里有两个安装脚本：`install/install.sh`（macOS 和 Linux）和 `install/install.ps1`（Windows）。它们的地址是 `https://adk.mo.ai.kr/install.sh` 和 `https://adk.mo.ai.kr/install.ps1`，一行安装命令如下：

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

目前还没有 Rust 发行版（2026-11-26 执行 `gh release list` 时只看到 Go 3.x 的发行版），所以在 Rust 版发布之前，这些地址提供的是 Go 版脚本。现在想运行 RC1，请按下面的步骤从源码构建。脚本的行为和可用选项见 [install/README.md](install/README.md)。发行文件将支持用 GitHub artifact attestations 校验（[docs/release-attestation.md](docs/release-attestation.md)）。

### 从源码构建

需要 Git 和 [rustup](https://rustup.rs/)。工具链版本固定在 [`rust-toolchain.toml`](rust-toolchain.toml) 中（Rust 1.94.1）。

```sh
git clone https://github.com/modu-ai/moai-adk.git
cd moai-adk
git checkout v2026.11.0
cargo build --release --locked
./target/release/moai --version
```

最后一条命令会输出 `moai 2026.11.0-rc.1 (rust)`。这些命令于 2026-11-14 在 macOS 27.0.1（arm64）上、使用空的 Cargo home、在分支提交 `0e9ad36fc4` 处运行过。其他平台没有按这套步骤原样试过。

## 首次运行

安装脚本结束时会按以下顺序打印后续步骤：

1. `moai update` 安装 MoAI 的 skill 和 agent（先显示要写入的内容，再征求确认）。只有在 skill 尚未安装时，安装脚本才会打印这一步。
2. 在项目目录中执行 `moai cc`（或 `moai glm`）启动会话。
3. 在会话中运行 `/moai project` 完成项目设置。

用户流程草案还给出了另一种写法：在项目根目录打开的宿主会话里，用自然语言发出第一个请求。

- Claude Code: `/moai read this project and set it up`

向项目添加 `moai` skill，以及上述首次运行步骤和请求，**都还没有做过端到端测试**（`not_run`，等待 RC1 发布）。用户流程草案见 [docs/user-entry-draft.md](docs/user-entry-draft.md)。

`moai --help` 会列出工作流调用的内部命令。它们是供 skill 使用的基础组件，不是日常直接操作的界面。

## 基本信息

- 名称：MoAI ADK（Agentic Development Kit）
- 仓库：https://github.com/modu-ai/moai-adk
- 许可证：Apache-2.0（[LICENSE](LICENSE)）
- RC1 实现语言：Rust；可执行文件名为 `moai`
- RC1 版本：`2026.11.0-rc.1`（预发布，尚未发布）
- RC1 目标宿主：macOS arm64 上的 Claude Code（宿主端到端测试为 `not_run`）
- 工作账本：本地卡片（`moai card`）；合并门禁：`moai/audit` 提交状态
- 上一世代：`main` 分支上的 Go 版 `moai` 3.x
- 网站：https://adk.mo.ai.kr （目前提供的是 Go 3.x 世代的文档）

## 常见问题

**RC1 和 Go 3.x 有什么区别？**
RC1 是用 Rust 重写的版本，带有一个通用的 `moai` skill。新项目从 `.moai/` 目录开始，用早期 RC 初始化的项目保留原来的 `.moai-cli/` 目录。用户状态方面：当 HOME 下的 `.moai/` 目录带有本世代的标记，或者没有任何状态文件时，就使用这个目录；否则使用早期的 `~/.moai-cli/` 目录。普通的 RC1 命令从不写入 Go 3.x 的 `~/.moai/`，因此不会影响 Go 3.x 的环境。详见 [docs/rust-product-path.md](docs/rust-product-path.md)。

**现在能用吗？**
可以从源码构建，并阅读代码和文档。但它尚未发布，宿主端到端测试也还没有运行。日常使用的话，稳定的选择仍然是 `main` 分支上的 Go 3.x。

**它会修改我主目录里的文件吗？**
当主目录下的 `.moai` 目录带有本世代的标记，或者主目录里没有状态文件时，RC1 把用户状态保存在该目录；否则保存在早期的 `~/.moai-cli/` 目录。普通的 RC1 命令从不写入 Go 世代的 `~/.moai/`。生成或应用托管文件的命令（例如项目设置、宿主设置、hook 和 skill 复制）都分为 plan → apply 两步：plan 步骤不写入任何内容，apply 步骤没有 plan 的 digest 就拒绝执行。把 skill 安装到宿主的 skill 目录，也属于这类需要显式执行的 apply 步骤。

**如何参与贡献？**
请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。你不需要遵循内部的 claim 和审计流程；外部拉取请求的这部分由维护者处理。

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
- 它不索要、不保存、也不转发你的 Claude 账户凭据或会话令牌；登录仍由 Claude Code 负责。你选择使用的提供方密钥（例如 GLM 密钥）保存在 moai 自带的密钥库中（`moai key-set glm`）。

## 许可证

Apache License 2.0。参见 [LICENSE](LICENSE)。
