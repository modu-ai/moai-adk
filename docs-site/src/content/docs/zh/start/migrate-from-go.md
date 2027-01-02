---
title: 从 v3.x 迁移到 v4.x
description: 把你的项目状态和 home 状态从 MoAI v3.x（Go 世代）迁到 v4.x（Rust 世代）。
sidebar:
  order: 3
source_blob: "6063e6fd2d5fee0e8a4759af307abeb026bee7bb"
---

MoAI 有两个世代安装同名的命令 `moai`：**Go 世代**（v3.x；它最新发布的发行版是 `v3.1.2`）和 **Rust 世代**（v4.x，首个发行版是 v4.2650.0；见[安装](/zh/start/install/)）。`moai --version` 可以区分两者 — v4 的版本行以 `(rust)` 结尾 — 两个世代不会互相更新，所以一台从一个世代迁到另一个的机器，要用本页的迁移器命令把状态一起搬走。

## 在已有 v3 的机器上安装 v4

如果 PATH 上的 `moai` 仍是 v3，全新安装会避免它遮住 v4。安装脚本（`install.sh`；Windows 上是 `install.ps1`）先安装并链接 v4，然后检查 shell 最先找到的是哪个 `moai`。如果那是 v3，它会问两个问题，每个问题都展示回答"是"会做什么，在 macOS 和 Linux 上按以下顺序工作：

1. **安装并链接 v4。** 此时 v3 不会发生任何变化。
2. **先询问 v3，再停止它。** 第一个问题展示 v3 文件（如果是链接，还有它背后的真实文件）、仍在用该文件运行的每个 v3 进程的 pid，以及文件将得到的新名字。回答"是"后，每个这样的进程收到一次终止信号（SIGTERM），安装脚本最多等待 10 秒。它从不发送 SIGKILL：此后仍存活的进程只会被点名。其他 `moai` 程序和安装脚本自身绝不会被触碰。
3. **询问技能和代理，并备份 `~/.moai`。** 第二个问题展示技能和代理的安装位置，以及 — 当你的 home 状态文件夹里还有 Go 世代的文件时 — 它们将移入的带日期的备份文件夹；不删除任何东西。回答"是"后，安装脚本运行 `moai update --confirm-home <token>` 移动这些文件，再运行 `moai update --confirm <digest>` 安装技能和代理。`--yes` 会回答这两个问题。
4. **最后重命名 v3 文件。** 对第一个问题回答"是"后，v3 文件在它自己的文件夹内改名为 `moai.v3-backup-<UTC>`；链接被改名，它指向的文件保持在原位。安装脚本打印撤销这次改名的一行命令，并说明 v4 的 `moai` 现在是否是 PATH 上最先找到的。

每个问题单独回答。第一个问题回答"否"，v3 文件和它的进程保持原样，并打印确切的 `mv` 命令；第二个问题回答"否"，不向你的 home 文件夹写入任何东西，并打印供你自己运行的 `moai update --confirm-home <token>` 和 `moai update`。没有终端可问也没有 `--yes` 时，两个问题都按"否"处理。安装脚本从不使用 `sudo`，也从不覆盖已有的备份名。

Windows 上的 `install.ps1` 没有可发送的温和停止信号，所以它不结束任何进程：正在运行的文件可以被改名，进程继续从移动后的文件运行。它的顺序也不同 — 它先安装技能和代理（带有同样的 home 备份步骤），然后就 v3 问一个问题，问题展示仍在运行的 pid；回答"是"后把文件改名为 `moai.v3-backup-<UTC>.exe`，并打印 `Stop-Process` 命令供你自己运行。Windows 脚本还没有在 Windows 上运行过（`not_verified`）。

## 从 v4 运行 `moai update`

在 v4 中，`moai update` 对 PATH 上最先找到的 v3 也提供同样的处理，但停止步骤只有带 `moai update --confirm-go-aside <token>` 才会应用：token 是预览所展示内容的摘要，所以预览之后启动的进程会让它过期，你需要重新预览。确认后的运行向每个这样的进程发送一次 SIGTERM，最多等待 10 秒，不发送其他信号，点名仍在运行的进程，然后把文件在它自己的文件夹内改名为 `moai.v3-backup-<UTC>`。它单独运行，终端问题里普通的"是"绝不会应用它。在 Windows 上它不向任何进程发送信号。项目文件夹不会被触碰，因为安装脚本并不知道它们：在每个项目里运行 `moai update` 来移走它的 v3 `.moai/`（先出计划，不写入任何东西）。

## 在 v3 内部更新不会得到 v4

v3 的 `moai update` 不会取来 v4。v4 的发行版在 GitHub 上标为 latest，但不带 v3 归档，所以 v3 的 `moai update` 会以错误停止而不是更新，在 v3 内部更新不会带来 v4。v4 只能通过全新安装得到：

1. 运行安装脚本（`install.sh`；Windows 上是 `install.ps1`）。它安装并链接 v4。
2. 回答安装脚本关于 PATH 上 v3 文件的问题。回答"是"后，用该文件运行的 v3 进程会被停止（SIGTERM），文件被改名为 `moai.v3-backup-<UTC>`；这两个步骤在上文有说明。
3. 在每个项目里运行 `moai update`（或在宿主会话里运行 `/moai update`），移走该项目的 v3 `.moai/`（先出计划，不写入任何东西）。

## 状态文件夹规则

普通的 v4 命令把项目状态保存在项目的 `.moai/` 文件夹，把用户状态保存在 `~/.moai/`。在向一个 `.moai/` 写入之前，它读取**标记文件**（文件夹里记录它归哪个世代所有的小文件），只有标记写着 Rust 才写入。普通命令要写入的文件夹如果装着 Go 世代的文件、是一次中断的移动留下的半成品，或者无法使用，就会拒绝并且什么也不写。**迁移器**（下文的迁移命令）会刻意越过这条线，而且只在它的检查通过之后。

## Plan、apply、receipt、revert

每个迁移器都遵循同一个模式。**plan** 步骤打印预览 — 它要读取、移动或重写的每个文件，以及每个文件的去向 — 外加一个**摘要**（对这份预览算出的校验和），并且什么也不写。**apply** 步骤拿着这份摘要移动字节；没有摘要它就拒绝，所以被应用的永远与被预览的完全一致。apply 会写下一份**迁移记录**（receipt，实际移动了什么的记录，保存在备份旁边），**revert** 步骤读取这份记录，把每个字节放回去。迁移器不删除任何东西：被移走的原件进入备份文件夹并留在那里。

## 迁移器

### 项目状态

- `moai go-state-plan`、`moai go-state-apply`：先预览，再把项目的 Go 时代 `.moai/` 移到它旁边的备份（`.moai-backup`，该名字已被占用时为 `.moai-backup-<UTC>`）。`moai go-state-revert-plan` 和 `moai go-state-revert` 预览并撤销一次文件夹移动。
- `moai go-residue-apply`、`moai go-residue-revert`：把 Go 世代留下的文件（`moai project-update-plan` 的 `go-residue` 步骤根据 v3 manifest 列出的文件）移到 `.moai/backups/` 下的备份，并把它们放回去。与 v3 写入时逐字节相同的文件可以整批移动；改过的文件只有在你选中时才移动。git 跟踪的文件、宿主设置、根目录的指令文件、`.mcp.json` 和 `.gitignore` 都留在原处，调查中找到读取方的文件也会保留。调查只查看指令文件及其 `@` 导入、`.claude/rules`、两个设置文件及其中写到的脚本，以及 status line 的配置。只被其他地方（例如你自己写的 command 或 Makefile）读取的文件会一起移走，revert 会把它放回原处。
- `moai go-hooks-plan`、`moai go-hooks-apply`、`moai go-hooks-revert`：把 Go 时代的项目**钩子**（较早的设置写进宿主设置里的小脚本）替换为这一世代的集合，并撤销替换。
- `moai go-settings-plan`、`moai go-settings-apply`、`moai go-settings-revert`：从项目设置中清理 Go 时代的设置键，并撤销清理。

### home 状态

- `moai home-state-plan`、`moai home-state-apply`、`moai home-state-revert`：预览、移动并撤销对你 home 的 Go 时代 `~/.moai/` 的移动。
- `moai home-retire-plan`、`moai home-retire-apply`、`moai home-retire-revert`：退役 `~/.moai` 里的 Go 项目（把 Go 世代留在那里的东西另行放置），并撤销退役。
- `moai home-archive-plan`、`moai home-archive-apply`、`moai home-archive-revert`：把你 home 里较早的状态文件夹归档到 `~/.moai/archive` 下，并撤销归档。
- `moai layout-plan`、`moai layout-apply`：把按项目的存储（项目积累的记录：receipt、outbox、claim 日志）移入 home 布局：复制、校验副本，然后切换。原件不被删除，所以在这个选择加入的步骤运行之前，项目一侧一直是默认。

### 数据

- `moai migrate-plan`、`moai migrate-apply`：在一个**测试 HOME**（你提供的临时 home 目录，标记为演练夹具）上迁移 Go 版 MoAI 的数据。这些命令会直接拒绝你的真实 home。
- `moai migrate-recovery-plan`、`moai migrate-recover`：预览并移除一次迁移 apply 做出的导入。
- `moai skills-legacy`：列出机器上找到的旧 `moai-*` 技能文件夹，便于手工清理旧的技能副本。

### 指令文件

**指令文件**是宿主在会话开始时加载的文件：`CLAUDE.md`、`AGENTS.md` 以及它们的本地配套文件。

- `moai agents-merge-plan`、`moai agents-merge-apply`、`moai agents-merge-revert`：把 `AGENTS.local.md` 合并进 `CLAUDE.local.md`，并撤销合并。
- `moai claude-md-plan`、`moai claude-md-apply`、`moai claude-md-revert`：预览旧的指令文件和它们承载的项目行，用新的替换它们，并撤销替换。

## 安全说明

- 先运行 plan，阅读它点名的每个路径；apply 绑定在 plan 的摘要上，所以一份被粗心读过的预览，仍然就是会被应用的那份预览。
- 当状态是 Go 世代的文件夹、上一次移动被中断而留下、文件夹无法写入，或它要触碰的路径是链接时，迁移器拒绝写入；它在第一次写入失败处停下。
- 每个字节都被保留：移动进入备份，apply 记录迁移记录，revert 从迁移记录恢复，没有任何迁移器自己删除东西。
- 数据迁移拒绝你的真实 home；它在你提供的测试 HOME 上演练。

**下一步：** 对你要移动的状态运行 plan 命令，阅读每个被点名的路径，然后 apply。
