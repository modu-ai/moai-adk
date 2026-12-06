---
title: 从 v3.x 迁移到 v4.x
description: 把你的项目状态和 home 状态从 MoAI 的 v3.x（Go 世代）迁移到 v4.x（本发行版）。
sidebar:
  order: 3
source_blob: "ceb517e2974a7751a41b2a0a0fcc9d745e3c78b3"
---

如今的 MoAI 有两个世代。**Go 世代**（用 Go 编写的 v3.x，仓库 `main` 分支上已发行的版本）和 **Rust 世代**（用 Rust 编写的 v4.x，本发行版）安装的都是名为 `moai` 的命令；`moai --version` 可以区分它们 — v4.x 世代的版本行以 `(rust)` 结尾。两个世代不会互相更新，因此一台机器从一个世代换到另一个世代时，要用本页的 mover 命令把自己的状态一并迁走。

## 状态文件夹规则

普通的 Rust 世代命令把项目状态放在项目的 `.moai/` 文件夹里，把用户状态放在 home 目录的 `.moai/` 文件夹（`~/.moai/`）里。在改动任何 `.moai/` 之前，它会先读取 **marker**（文件夹里记录归属哪个世代的小文件），只有 marker 说是 Rust 时才写入 — 普通命令从不写入 Go 世代的 `~/.moai/`，因此在还留有 Go 状态的机器上运行 Rust 世代命令不会改动任何东西。而 **mover**（下面的迁移命令之一，有意跨世代转换 Go 世代的状态）确实会跨过这条线写入，且只在检查全部通过之后。

## Plan、apply、revert — 每个 mover 都遵循的模式

```mermaid
flowchart TD
    plan["Plan<br/>打印预览和摘要，<br/>不写入任何东西"] --> read["你逐条路径<br/>阅读预览"]
    read --> apply["Apply<br/>接收摘要，<br/>搬移字节"]
    apply --> receipt["回执<br/>记录搬移了什么"]
    receipt --> revert["Revert<br/>依据回执<br/>把每个字节放回去"]
```

每个 mover 都是一对 **plan → apply**：plan 步骤打印预览 — 它将要读取、搬移或改写的每个文件，以及各自的去向 — 外加一个 **digest**（对这份预览算出的校验和）。apply 步骤在没有 plan 的 digest 时拒绝运行，因此实际应用的永远与预览的内容完全一致。apply 会写一份**回执**（实际搬移内容的记录，与备份放在一起），而 revert 步骤 — 大多数 mover 都有；涉及搬移的还会先有自己的 plan — 读取回执并把每个字节放回原处。mover 不删除任何东西：被搬移的原件进入备份文件夹并留在那里。

## mover 分类一览

### 项目状态

- `moai go-state-plan`、`moai go-state-apply` — 先预览、再把项目的 Go 世代 `.moai/` 文件夹搬移到它旁边的备份处（`.moai-backup`，若该名字已被占用则为 `.moai-backup-<UTC>`）。`moai go-state-revert-plan` 和 `moai go-state-revert` 预览并撤销一次文件夹搬移。
- `moai go-residue-apply`、`moai go-residue-revert` — 把选定的 Go 世代遗留物（`go-state-plan` 预览发现的两个世代都可能用到的文件）搬进 `.moai/backups/` 下的备份，并把它们放回原处。选定集合之外的东西一律不动。
- `moai go-hooks-plan`、`moai go-hooks-apply`、`moai go-hooks-revert` — 把 Go 世代的项目**钩子**（旧配置写入宿主设置的小脚本，宿主会在固定时机运行它们）替换为本世代的钩子集，并可撤销这次替换。
- `moai go-settings-plan`、`moai go-settings-apply`、`moai go-settings-revert` — 从项目设置中清掉 Go 世代的设置键（Go 世代写入、Rust 世代不再读取的设置项），并可撤销这次清理。

### home 状态

- `moai home-state-plan`、`moai home-state-apply`、`moai home-state-revert` — 预览、搬移并撤销搬移 home 目录下 Go 世代的 `~/.moai/` 文件夹。
- `moai home-retire-plan`、`moai home-retire-apply`、`moai home-retire-revert` — 退役 `~/.moai` 中的 Go 条目（把 Go 世代留在那里的东西单独搁置），并可撤销这次退役。
- `moai home-archive-plan`、`moai home-archive-apply`、`moai home-archive-revert` — 把更早的 HOME 状态文件夹归档到 `~/.moai/archive` 下，并可撤销归档。
- `moai layout-plan`、`moai layout-apply` — 把每个项目自己的存储（项目日积月累的记录：回执、发往 forge — 即 MoAI 的 GitHub 一侧 — 的持久消息 outbox，以及 claims 日志，即会话已认领的任务）搬进 home 布局：先复制，校验副本，然后切换。原件不删除，因此在这个可选项运行之前，默认仍读取项目一侧。

### 数据

- `moai migrate-plan`、`moai migrate-apply` — 在**测试 HOME**（显式提供的临时 home 目录，标记为演练夹具）上迁移 Go MoAI 数据。这些命令拒绝你的真实 home，因此迁移演练不会碰到真实数据；对真实 home 的运行是另一个独立且需确认的步骤。
- `moai migrate-recovery-plan`、`moai migrate-recover` — 预览并移除某次迁移 apply 造成的导入。
- `moai skills-legacy` — 列出机器上找到的旧式 `moai-*` 技能文件夹，便于手工清理旧技能副本。

### 指令文件

**指令文件**是宿主在会话开始时加载的文件 — `CLAUDE.md`、`AGENTS.md` 以及它们的 local 伴随文件。

- `moai agents-merge-plan`、`moai agents-merge-apply`、`moai agents-merge-revert` — 把 `AGENTS.local.md` 合并进 `CLAUDE.local.md`，并可撤销这次合并。
- `moai claude-md-plan`、`moai claude-md-apply`、`moai claude-md-revert` — 预览旧的指令文件及其包含的项目行，用新文件替换它们，并可撤销这次替换。

## 安全须知

- 先运行 plan，读遍它点名的每一条路径，然后再 apply。apply 与 plan 的 digest 绑定，因此即使粗略读过，被应用的仍是那份预览。
- 当状态是 Go 世代文件夹、上一次搬移中断未完、或文件夹不可写时，mover 会拒绝写入。当它要触碰的路径是链接时也会拒绝；第一次写入失败即停止，不会继续越过失败点。
- 每个字节都保留。搬移进入备份，apply 记录回执，revert 依据回执恢复，mover 自己不删除任何东西。
- 数据迁移直接拒绝你的真实 home — 它在你提供的测试 HOME 上演练。
