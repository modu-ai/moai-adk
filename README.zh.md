<p align="center"><img src="assets/images/moai-adk-og.jpg" alt="MoAI-ADK（Agentic Development Kit）：日落时分海岸边摩艾石像的像素画" width="720" /></p>

# MoAI ADK

<div align="center">

[![GitHub stars](https://img.shields.io/github/stars/modu-ai/moai-adk?style=flat&label=%E2%98%85&color=08C)](https://github.com/modu-ai/moai-adk) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-08C?style=flat)](LICENSE) [![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](Cargo.toml) [![Host: Claude Code](https://img.shields.io/badge/Claude%20Code-D97757?style=flat)](https://claude.com/claude-code) [![Platforms: macOS arm64, Linux x86_64, Windows x86_64](https://img.shields.io/badge/macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Windows%20x86__64-4493F8?style=flat)](#状态与兼容性) [![Documentation](https://img.shields.io/badge/docs-adk.mo.ai.kr-08C?style=flat)](https://adk.mo.ai.kr)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · **中文**

[安装](#安装) · [首次运行](#首次运行) · [文档](https://adk.mo.ai.kr) · [发行版](https://github.com/modu-ai/moai-adk/releases)

</div>

> **状态：** 本仓库包含的是 Rust 世代（v4，命令为 `moai`）。默认分支 [`main`](https://github.com/modu-ai/moai-adk/tree/main) 即为 v4，首个 v4 发行版是 `4.2650.0`，当前发行版是 [`4.2652.0`](https://github.com/modu-ai/moai-adk/releases/tag/moai-adk-v4.2652.0)。Go 世代（3.x）仍可通过 [`v3.*` 发行标签](https://github.com/modu-ai/moai-adk/tags)获取（最新发行版 `v3.1.2`）。v4 的版本号形式为 `4.<yearweek>.<n>`（HeadVer）。

> **从 v3 升级？** v3 的 `moai update` 不会带来 v4：请用[安装](#安装)下的一行命令（`curl -fsSL https://adk.mo.ai.kr/install.sh | sh`，Windows 用 `irm https://adk.mo.ai.kr/install.ps1 | iex`）全新安装 v4 来迁移。如果 PATH 上第一个 `moai` 是 v3，安装脚本会先显示它，并在用 SIGTERM 停止正在运行的 v3、把它重命名为 `moai.v3-backup-<UTC>` 之前征求你的同意；把 Go 世代的 `~/.moai` 移入备份之前也会再问一次。它不删除任何东西，并打印撤销每一步的命令；没有可询问的终端且没有 `--yes` 时，它什么都不会移动。之后 `moai update` 会安装 MoAI 的技能和代理，安装脚本也会问你是否代为运行。详情：[从 v3.x 迁移到 v4.x](https://adk.mo.ai.kr/zh/start/migrate-from-go/)。

## 它能为你做什么

MoAI 把计划 → 实现 → 真实验证 → 高风险改动由另一个会话独立评审 → 落地串成 Claude Code 里的一条流程，并让并行会话的成果安全地合并一次——这就是 NeXT-Flow：并行工作，落地一次。要解决的问题并不陌生：验证无法核对，作者评审自己写的改动，并行会话相互冲突。

一项改动的旅程：你的会话领取一张卡片，在自己的工作树里实现它——每次写入前都会检查写入范围——然后运行 `moai check affected`，即这项改动可能破坏的那些检查。触及删除、权限、门禁或 HOME 的高风险改动，要由没有参与编写的会话在确切的 head 提交上记录 PASS 才能落地；低风险改动通过卡片检查即可落地。两者在集成分支上都只落一次（[评审方式](https://adk.mo.ai.kr/zh/workflow/review-and-merge/)）。

## 安装

### 从发行版安装

安装脚本有两个：`install/install.sh`（macOS 和 Linux）与 `install/install.ps1`（Windows），从下面的地址获取：

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

安装脚本会挑选最新的发行版（或用 `--version` 指定的版本），下载适合你平台的归档（`moai-<target>.tar.xz`，Windows 为 `.zip`）及其 `.sha256`；校验和缺失或不一致时，它会在写入任何内容之前停止。它从不改动你的 PATH 或 shell 配置文件，只打印需要添加的那一行。脚本做什么、接受哪些选项，见 [install/README.md](install/README.md)。

站点提供的是 Rust 版安装脚本，所以这条命令安装的是 v4；想从源码自行构建二进制，请见 [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source)。

### 当这台机器上已有 v3 时

如果 PATH 上第一个 `moai` 是 v3，安装脚本会问两个问题，每个问题都先展示回答“是”之后要做的事：用 SIGTERM（从不用 SIGKILL）停止正在运行的 v3 进程，并把 v3 文件重命名为 `moai.v3-backup-<UTC>`；再把 Go 世代的 `~/.moai` 移入备份。它不删除任何东西，并打印撤销每一步的命令。细节，以及 v3 的 `moai update` 不会带来 v4、v4 只能通过全新安装得到的说明，见[从 v3.x 迁移到 v4.x](docs-site/src/content/docs/zh/start/migrate-from-go.md)。

### 用 z.ai GLM 降低成本

> 💡 **推荐 z.ai GLM**：通过[这个推荐链接](https://z.ai/subscribe?ic=1NDV03BGWU)注册 z.ai 可获得赠送的额度（token）。这个推荐链接以及由它获得的推荐奖励额度，都用于 moai-adk 的开源开发。也有免费模型（GLM-4.7-Flash、GLM-4.5-Flash），请参阅 [z.ai 定价](https://docs.z.ai/guides/overview/pricing)。

MoAI ADK 运行的是你自己安装的 Claude Code，Claude Code 连接你的 Claude 账号或 GLM 这样的其他提供方；登录由 Claude Code 负责。你选择使用的提供方密钥（例如 GLM 密钥）保存在 moai 自己的密钥库里（`moai key-set glm`）。`key-use` 把项目绑定到一个密钥或一个轮换列表（`moai key-use glm a,b` — 每次新启动都会挑选列表里的下一个名称），`moai glm --key <name>` 让单次启动恰好使用那个密钥，`key-which` 显示某次启动会取用哪个密钥，`key-list` 列出已保存的密钥及其绑定的项目。GLM 以 429 应答时，由内部代码决定对策：`[1302]` 是并发数上限 — 稍等片刻后重新启动，并把并行运行的会话分散到多个密钥上；`[1308]` 是该密钥的 5 小时用量上限 — 在另一个密钥上恢复会话，或等待重置（z.ai 的高峰时段按 UTC+8 计算；参见[文档](https://adk.mo.ai.kr/zh/setup/keys-and-models/)）。

## 快速开始

装好二进制后，三步就能走到第一项改动的落地：

1. 在项目目录中启动会话：`moai cc`（z.ai GLM 会话用 `moai glm`）。
2. 在会话中完成项目设置：`/moai project`。
3. 让一项改动用卡片跑一圈：`moai card add --title "Add a greeting module"`、`moai card ready C-1`、`moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change`。

这些步骤遵循卡片工作流 NeXT-Flow：`moai card submit` 在 profile 的 `work_flow` 指向其他工作流时会拒绝交接卡片，因此当 `/moai project` 询问 git 工作流时请选择 NeXT-Flow（已设置的 profile 在 `.moai/project.yaml` 中把 `work_flow.flow` 改为 `next-flow`）。

启动器选项、卡片一圈的完整流程、每条更新命令分别改什么，见文档站点的[快速开始](https://adk.mo.ai.kr/start/quickstart/)。

## 首次运行

安装脚本结束时会按以下顺序打印后续步骤：

1. `moai update` 安装 MoAI 的 skill 和 agent（先显示要写入的内容，再征求确认）。
2. 在项目目录中用 `moai cc`（或 `moai glm`）启动会话。
3. 在会话中运行 `/moai project` 完成项目设置。

之后，在项目根目录打开的 Claude Code 会话里，用自然语言发出第一个请求，例如 `/moai read this project and set it up`。

也可以选用 Claude Opus 5.6 和 Sonnet 5.6（需要 Claude Code 2.1.354 或更高版本），默认模型不变。

`moai --help` 列出可以直接使用的命令；要列出全部命令（包括供 skill 调用的基础组件），给 `help` 命令加上 `--all` 选项。

安装脚本针对临时主目录和本地测试发行版做过测试（`tests/install_script_cli.rs`、`tests/install_archive_cli.rs`）。宿主加载 skill 的端到端运行还没有记录（`not_run`），有什么发现请告诉我们。

## 工作原理

- **一张卡片，一个会话。** SPEC 是设计，卡片及其备注记录状态。
- **没有亲眼看到，就不下结论。** 只有命令实际运行过、输出也读过，检查才算通过。
- **独立评审。** 高风险改动要由作者以外的会话对确切的 head 提交给出 PASS 才能落地；低风险改动通过卡片检查即可落地（[详情](https://adk.mo.ai.kr/zh/workflow/review-and-merge/)）。
- **就 NeXT-Flow 本身而言，GitHub 用于检查和发布。** 只在发布时开拉取请求：一个发布分支 `release/v{head}.{yearweek}.{n}`，一次在 Linux、macOS 和 Windows 上测试并构建的发布运行，以及一个指向 `main` 的发布拉取请求。除此之外，如果项目里有落地门禁工作流，落地检查可以放到 GitHub 上跑；开启后，卡片检查也可以在那里跑。

宿主加载的工作流正文位于 [skills/moai/](skills/moai/SKILL.md)。

## 单人与团队

NeXT-Flow 是一名开发者的流程：多个代理会话彼此隔离、并行工作，落地到本地集成分支。团队在它之上使用 GitHub Flow，或团队自己的 git-flow。

| 层 | 工作 | 共享内容 |
| --- | --- | --- |
| 个人：NeXT-Flow | 卡片、工作树、落地到本地集成分支 | 不共享卡片台账 |
| 团队：GitHub Flow 或 git-flow | 从该分支向 `main` 发起拉取请求、人工评审、合并 | SPEC、代码、拉取请求评审 |

卡片台账是个人的本地工具，不共享；团队共享的是 SPEC（`.moai/specs`）、代码和拉取请求评审。使用 git-flow 的团队向自己的集成分支而不是 `main` 发起拉取请求。发起拉取请求需要分支在远程上，因此要打开默认关闭的 `remote_copy` 设置。

## 为什么选择 MoAI ADK

下面每一条，都是 `moai` 命令或 skill 现在实际在做的事；`moai --help` 会列出它们。

- **一个 skill，一套工作流。** 一个 `moai` skill 涵盖 Claude Code 内的读取、计划、执行、验证、评审和同步；宿主只加载请求所需的那一部分。`moai index-build` 为 skill 建立查找代码所用的代码地图索引。
- **可以核对的验证。** `moai check affected` 会挑出一项改动可能破坏的测试、扫描、格式化和 lint，并在一个资源名额内运行。卡片记录每条命令及其退出码，没有运行的检查报告为 `not_run`，绝不算作通过。
- **由别人来评审。** 写这项改动的会话不会评审它。高风险改动要有另一个会话的 PASS 才能落地，低风险改动通过卡片检查即可；两者都只在本地集成分支上落地一次。
- **本地优先。** 卡片、备注和结论都在本地账本（`moai card`）里，工作不必等服务器。GitHub 没有回应时，检查会在本机运行；`moai card-import-plan` 可以预览把仓库中未关闭的 Issue 导入为卡片。
- **先预览，再应用，并且有回退的路。** 写文件的命令成对出现：`-plan` 命令什么也不写，只打印摘要；`-apply` 命令没有摘要就拒绝运行。钩子集合、状态目录迁移、指令文件替换和更新，各自都有 `-revert` 或恢复命令。
- **并行工作不冲突。** 一张卡片由一个会话在自己的工作树里持有，每次写入前都检查写入范围。
- **用你的语言。** 对话语言在 English、한국어、日本語、中文 之中选择，安装时选（菜单或 `--language`），设置项目配置时会再问一次；命令打印的内容始终是英文。

## 状态与兼容性

| 项目 | v4（Rust，`main` 分支） | Go 3.x（`v3.*` 发行标签） |
| --- | --- | --- |
| 语言 | Rust | Go |
| 命令 | `moai` | `moai` |
| 版本 | `4.<yearweek>.<n>` | 最新发行版 `v3.1.2` |
| 状态目录 | `.moai/`（新项目；用更早构建初始化的项目继续使用 `.moai-cli/`），`~/.moai/`（用户级；当其中带有 Go 世代的文件、迁移中途停止或无法使用时，拒绝写入） | `.moai/`、`~/.moai/` |
| 宿主入口 | 在 Claude Code 中使用 `/moai <request>`；`moai glm` 在 z.ai GLM 上启动同样的会话 | Claude Code 中的 `/moai` 命令 |

两个世代不会互相更新。它们都可能使用名为 `.moai` 的目录，因此 v4 在改动其中任何内容之前，会先读取里面的标记文件来判断该目录属于哪一方。两个命令都叫 `moai`，用 `moai --version` 区分：v4 的第一行以 `(rust)` 结尾，并带有 HeadVer 构建版本，例如开发构建会显示 `moai 4.2650.0-dev+110 (rust)`。

版本号遵循 [HeadVer](https://github.com/line/headver)。`4` 是世代，`<yearweek>` 是构建当天的 ISO 周（`2650` 即 2026 年第 50 周）。开发构建为 `4.<yearweek>.<serial>-dev+<构建号>`，其中 `<serial>` 是该周的下一个发行版编号（尚无则为 0），同一周的发行版从 `.0` 开始编号，分别从 `release/v4.<yearweek>.<n>` 分支产生。Cargo 包版本为 `4.0.0`，显示在 `moai --version` 的第二行。

**支持的平台：** Apple silicon 上的 macOS（`aarch64-apple-darwin`）、Linux x86_64（`x86_64-unknown-linux-gnu`）和 Windows x86_64（`x86_64-pc-windows-msvc`）。不支持 Intel macOS 和 Linux arm64，安装脚本会输出 "Unsupported platform" 并停止。Linux 二进制文件可在 glibc 2.17 或更高版本上运行，Windows 安装脚本需要 Windows PowerShell 5.1 或更高版本。发布时会在这三个平台上测试并构建。目标宿主是 Claude Code；这只是目标，不是支持承诺。

本项目的文档是站点 https://adk.mo.ai.kr 及其源码，即本仓库 `docs-site/` 中的 Astro 站点，用 `npm --prefix docs-site run build` 构建。

## 事实

- 名称：MoAI ADK（Agentic Development Kit）
- 仓库：https://github.com/modu-ai/moai-adk
- 许可证：Apache-2.0（[LICENSE](LICENSE)）
- 实现语言：Rust，可执行文件名为 `moai`
- 版本号形式：`4.<yearweek>.<n>`（HeadVer）；同一周的发行版从 `.0` 开始编号
- 宿主：Claude Code，以及通过同一个启动器使用的 z.ai GLM
- 平台：macOS arm64、Linux x86_64、Windows x86_64
- 工作账本：本地卡片（`moai card`）
- 发布：一个分支 `release/v{head}.{yearweek}.{n}` 和一个指向 `main` 的拉取请求，合并门禁是 `moai/audit` 提交状态
- 上一世代：Go 版 `moai` 3.x，以 `v3.*` 发行标签提供
- 网站：https://adk.mo.ai.kr

## 常见问题

**现在就能用吗？** 可以：用“安装”一节的一行命令安装 v4，或从源码构建二进制。Go 3.x 仍可通过 `v3.*` 发行标签获取（见顶部“状态”）。难免有粗糙之处，发现请反馈。

**需要什么宿主？** 需要你自己安装的 Claude Code；z.ai GLM 通过同一个启动器用 `moai glm` 运行（见“安装”）。

**会更改我主目录中的文件吗？** v4 把用户状态保存在 `~/.moai/`；什么情况下会拒绝写入，见“状态与兼容性”里状态目录那一行。受管文件只通过明确的 plan → apply 步骤写入（见“为什么选择 MoAI ADK”）。

## 贡献、支持与安全

- 贡献：[CONTRIBUTING.md](CONTRIBUTING.md)
- 提问与获取帮助：[SUPPORT.md](SUPPORT.md)
- 私下报告漏洞：[SECURITY.md](SECURITY.md)
- 行为准则：[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

---

## Star 历史

<a href="https://www.star-history.com/?type=date&repos=modu-ai%2Fmoai-adk">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&theme=dark&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
 </picture>
</a>
