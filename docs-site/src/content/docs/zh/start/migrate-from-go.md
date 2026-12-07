---
title: 从 v3.x 迁移到 v4.x
description: 把你的项目状态和 home 状态从 MoAI 的 v3.x（Go 世代）迁移到 v4.x（Rust 世代）。
sidebar:
  order: 3
source_blob: "a52d9341b0a5f2c12e657df91dd21e3001d4f47f"
---

MoAI 有两个世代。**Go 世代**（用 Go 编写的 v3.x，最新发布的发行版是 `v3.1.2`）和 **Rust 世代**（用 Rust 编写的 v4.x，在首个 v4 发行版之前从源码构建，见[安装](/zh/start/install/)）都会安装一个名为 `moai` 的命令。`moai --version` 可以区分两者：v4.x 世代的版本行以 `(rust)` 结尾。两个世代不会互相更新，所以从一个世代迁到另一个世代的机器，要用本页的迁移器（mover）命令来迁移状态。

## 在已有 v3 的机器上安装 v4

如果 PATH 上的 `moai` 命令仍是 v3，全新安装 v4 时会避免 v3 遮住 v4。安装脚本（`install.sh`，Windows 是 `install.ps1`）安装并链接 v4 后，会检查 shell 最先找到的 `moai`。如果那是 v3，它会问两个问题，每个问题都展示回答“是”会做的事，并按下面的顺序工作（macOS 和 Linux）：

1. **安装并链接 v4。** 这一步 v3 不会有任何变化。
2. **先询问 v3，再停止它。** 第一个问题展示 v3 文件（如果是链接，还有它背后的真实文件）、仍在用该文件运行的每个 v3 进程的 pid，以及文件将得到的新名称。回答“是”（在终端里回答 `y` 或 `yes`，或使用 `--yes` 选项）后，每个进程会收到一次终止信号（SIGTERM），安装脚本最多等待 10 秒。它从不发送 SIGKILL：之后仍存活的进程只会被点名。其他 `moai` 程序（v4、别的文件夹里的 v3、同名的无关工具）和安装脚本自身都不会被触碰。
3. **询问技能和代理，并备份 `~/.moai`。** 第二个问题展示技能和代理的安装位置。如果主目录的状态文件夹里仍有 Go 世代的文件，还会展示这些文件移到哪里：一个带日期的备份文件夹，不会删除任何东西。回答“是”后，安装脚本运行 `moai update --confirm-home <token>` 移动这些文件，再运行 `moai update --confirm <digest>` 安装技能和代理。`--yes` 会回答这两个问题。
4. **最后重命名 v3 文件。** 如果你对第一个问题回答了“是”，v3 文件会在它所在的文件夹内改名为 `moai.v3-backup-<UTC>`。如果是链接，只移动链接，它指向的文件保持原位。安装脚本会打印一行撤销重命名的命令；如果 v3 文件位于链接文件夹里，会重新链接 `moai`；并说明 v4 的 `moai` 现在是否是 PATH 上最先找到的。

两个问题各自单独回答。对第一个问题回答“否”，v3 文件及其进程保持不变，并打印确切的 `mv` 命令。对第二个问题回答“否”，不会向主目录写入任何内容，并打印供你自己运行的 `moai update --confirm-home <token>` 和 `moai update`。没有终端可问也没有 `--yes` 时，两个问题都按“否”处理。如果 v3 文件所在的文件夹不可写，或备份名称已存在，v3 文件保持不变，并打印确切的命令。安装脚本从不使用 `sudo`，也从不覆盖已有的备份名称。

Windows 上的 `install.ps1` 没有可发送的温和终止信号，所以不会终止任何进程，顺序也与上面的列表不同：它先安装技能和代理（包括同样的主目录备份步骤），然后就 v3 问一个问题，这个问题会展示仍在运行的 pid。回答“是”后把文件改名为 `moai.v3-backup-<UTC>.exe`（正在运行的文件也可以改名，进程会继续从改名后的文件运行），并打印供你自己运行的 `Stop-Process` 命令。Windows 脚本还没有在 Windows 上运行过（`not_verified`）。

v4 的 `moai update` 对 PATH 上第一个 `moai` 是 v3 的情况也提供同样的处理。预览会多出一个步骤，列出 v3 文件（如果是链接，还有它背后的真实文件）、仍在用它运行的 pid，以及文件将得到的名称。这个步骤只能用 `moai update --confirm-go-aside <token>` 应用，终端问题里普通的“是”不会应用它，因为终止进程无法撤销。令牌是预览所展示内容的摘要，所以预览之后启动的进程会让令牌过期，更新会要求你重新预览。确认后的运行会向这些进程各发送一次 SIGTERM，最多等待 10 秒，不发送其他信号，仍在运行的进程只会被点名，然后在文件所在的文件夹内把它改名为 `moai.v3-backup-<UTC>`。这个步骤单独运行，不能与其他确认选项组合。在 Windows 上它不向任何进程发送信号。

项目文件夹不会被触碰，因为安装脚本并不知道它们：请在每个项目里运行 `moai update` 来迁移它的 v3 `.moai/`（先出 plan，不写入任何内容）。

如果你是在 v3 内部更新，获取 v4 的 v3 `moai update` 会把 v4 二进制文件放在你最初使用的路径上。它的第一次运行会自己安顿下来：把自己连同携带的技能和代理复制到 `~/.moai/versions/<版本>/bin/moai`，让 `~/.moai/path/moai` 指向这份副本，并且在支持链接的平台上，把旧路径替换为指向 `~/.moai/path/moai` 的链接。之后的 `moai update` 就从那里运行。v3 做的备份（`moai.backup.<unix>`）不会被删除，输出会写出最新备份的路径以及把它放回去的命令。有四种情况会让它中途停下：

- 如果旧路径无法替换为链接，v4 二进制文件会留在旧路径上，安装仍会完成，输出会给出原因和手动建立链接的命令。
- 如果它要写入的路径（或其上层文件夹）是链接、不是普通文件或文件夹、不可写，或者该版本已安装的 `bin/moai` 与正在运行的二进制文件不同，它不会在自己的暂存文件夹之外写入任何内容，而是指出该路径或打印安装命令 `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`，更新以错误结束。
- 如果链接重命名失败，或读回的链接没有指向新版本，之前的 `~/.moai/path/moai` 保持原样，只删除这次运行创建的内容，打印安装命令，更新以错误结束。
- 如果 `~/.moai` 里仍有 v3 的文件，第一次运行不会安顿下来，也不会改动 `~/.moai` 里的任何内容。它会连同安装命令一起打印主目录清理命令 `moai update --confirm-home <token>`，更新以错误结束。请运行安装命令：如上所述，它的第二个问题会指出这项清理和备份文件夹。

## 状态文件夹规则

普通的 Rust 世代命令把项目状态保存在项目的 `.moai/` 文件夹，把用户状态保存在你主目录的 `.moai/` 文件夹（`~/.moai/`）。在改动 `.moai/` 里的任何内容之前，它会先读取**标记文件**（文件夹内记录该文件夹归哪个世代所有的小文件），只有标记写的是 Rust 才会写入。普通命令如果要写入的文件夹里有 Go 世代的文件、是被中断的迁移留下的半成品，或者无法使用，就会拒绝并且什么都不写，所以在仍有 Go 状态的机器上运行 Rust 世代的命令不会改变任何东西。**迁移器**（下面的迁移命令之一，会有意转换 Go 世代的状态）确实会越过这条线写入，而且只在全部检查通过之后才写。

## plan、apply、revert — 每个迁移器都遵循的模式

```mermaid
flowchart TD
    plan["Plan<br/>打印预览和摘要，<br/>不写入任何东西"] --> read["你逐个路径<br/>阅读预览"]
    read --> apply["Apply<br/>接收摘要，<br/>移动字节"]
    apply --> receipt["Receipt（迁移记录）<br/>记录实际移动了什么"]
    receipt --> revert["Revert<br/>依据记录<br/>把每个字节放回去"]
```

每个迁移器都是一对 **plan → apply**：plan 步骤打印预览（它将读取、移动或重写的每个文件，以及每个文件的去向），外加一个**摘要**（对该预览计算的校验和）。apply 步骤没有 plan 的摘要就拒绝运行，所以被应用的永远与预览的完全一致。apply 会写下一份**迁移记录**（receipt，实际移动了什么的记录，放在备份旁边），revert 步骤（大多数迁移器都有，有移动的地方会先有自己的 plan）读取这份记录，把每个字节放回去。迁移器不删除任何东西：被移走的原件进入备份文件夹并留在那里。

## 按组划分的迁移器

### 项目状态

- `moai go-state-plan`、`moai go-state-apply`：先预览，再把项目里 Go 世代的 `.moai/` 文件夹移到旁边的备份（`.moai-backup`，该名称已被占用时为 `.moai-backup-<UTC>`）。`moai go-state-revert-plan` 和 `moai go-state-revert` 预览并撤销一次文件夹移动。
- `moai go-residue-apply`、`moai go-residue-revert`：把选中的 Go 世代遗留文件（`go-state-plan` 预览中发现的、两个世代都可能使用的文件）移到 `.moai/backups/` 下的备份，并可以放回去。所选集合之外的东西一概不动。
- `moai go-hooks-plan`、`moai go-hooks-apply`、`moai go-hooks-revert`：把 Go 世代的项目**钩子**（旧的设置写进宿主设置里的小脚本，宿主在固定时刻运行）替换为这一世代的钩子集合，并可以撤销替换。
- `moai go-settings-plan`、`moai go-settings-apply`、`moai go-settings-revert`：从项目设置中清理 Go 世代的设置键（Go 世代写入、Rust 世代不读取的设置项），并可以撤销清理。

### home 状态

- `moai home-state-plan`、`moai home-state-apply`、`moai home-state-revert`：预览、执行并撤销对你主目录里 Go 世代 `~/.moai/` 文件夹的移动。
- `moai home-retire-plan`、`moai home-retire-apply`、`moai home-retire-revert`：让 `~/.moai` 里的 Go 项目退役（把 Go 世代留在那里的东西另行放置），并可以撤销退役。
- `moai home-archive-plan`、`moai home-archive-apply`、`moai home-archive-revert`：把你主目录里较早的状态文件夹归档到 `~/.moai/archive` 下，并可以撤销归档。
- `moai layout-plan`、`moai layout-apply`：把按项目划分的存储（项目积累的记录：receipt、outbox 和 claim 日志）移入 home 布局：复制、校验副本，然后切换。原件不会被删除，所以在运行这一选择加入的步骤之前，默认仍在项目一侧。

### 数据

- `moai migrate-plan`、`moai migrate-apply`：在一个**测试 HOME**（显式提供的、标记为演练夹具的临时主目录）上迁移 Go 版 MoAI 的数据。这些命令会拒绝你的真实主目录，所以迁移演练不会碰到真实数据；对真实主目录的运行是另一个需要确认的步骤。
- `moai migrate-recovery-plan`、`moai migrate-recover`：预览并移除一次迁移 apply 做出的导入。
- `moai skills-legacy`：列出机器上找到的旧版 `moai-*` 技能文件夹，方便你手动清理旧的技能副本。

### 指令文件

**指令文件**是宿主在会话开始时加载的文件：`CLAUDE.md`、`AGENTS.md` 以及它们的本地配套文件。

- `moai agents-merge-plan`、`moai agents-merge-apply`、`moai agents-merge-revert`：把 `AGENTS.local.md` 合并进 `CLAUDE.local.md`，并可以撤销合并。
- `moai claude-md-plan`、`moai claude-md-apply`、`moai claude-md-revert`：预览旧的指令文件和其中属于项目的行，用新的文件替换它们，并可以撤销替换。

## 安全说明

- 先运行 plan，阅读它列出的每个路径，再 apply。apply 绑定在 plan 的摘要上，所以即使预览读得马虎，被应用的仍是那份预览。
- 当状态是 Go 世代的文件夹、上一次迁移被中断而没有完成、或文件夹无法写入时，迁移器会拒绝写入。要触碰的路径是链接时它也会拒绝，并且在第一次写入失败时就停下，而不是继续往下做。
- 每个字节都会保留。移动进入备份，apply 记录 receipt，revert 依据 receipt 恢复，迁移器本身不删除任何东西。
- 数据迁移直接拒绝你的真实主目录；它在你提供的测试 HOME 上演练。
