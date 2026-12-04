---
title: 清理
description: 释放空间并归档遗留文件 — 每一步都先预览、按预览应用，并保留字节以便撤销。
sidebar:
  order: 2
source_blob: "3ab38b44c77a85c78a7ff6f22acfdb4ba2aae613"
---

MoAI 保留字节：搬移的东西进入备份，apply 写下回执，revert 读回这些回执。这就是本页的清理不是删除的原因。每个家族都遵循一条经验法则：**先运行 plan，读遍它点名的每一条路径，然后 apply** — 归档保留每个字节，revert 因此能把它们放回去。

```mermaid
flowchart TD
    plan["Plan<br/>预览每一项，<br/>不写入任何东西"] --> read["你逐项<br/>阅读预览"]
    read --> apply["Apply<br/>只对预览的集合行动，<br/>绑定其 digest 或 token"]
    apply --> revert["Revert<br/>依据回执或归档<br/>把字节放回去"]
```

## HOME 遗留物

`moai cleanup-plan <HOME> <STAGE>` 预览归档 HOME 中的 MoAI 遗留文件：宿主 `moai` 技能文件夹里暂存包不再携带的文件、Go 世代的 `moai-*` 技能和代理，以及 Go 的 `~/.moai` 遗留物。每一项只有被证明未变 — 凭宿主回执或 Go 用户资产清单 — 才是 `archive`，否则带着理由标为 `keep`。从不读取秘密，从不跟随链接；预览不写入任何东西。`<STAGE>` 参数是**暂存包**（带着 `SKILL.md` 的包目录，与 `update-plan` 读的是同一个文件夹 — 见[更新与恢复](/zh/setup/update/)）。

`moai cleanup-apply` 重新计算那份 plan，只有当它的 `confirm_token` 与你传入的一致时，才把每个归档项移进状态文件夹下的新文件夹 — `<state>/cleanup/<UTC>` — 旁边放着一份 `manifest.tsv` 和一份 `receipt.json`。当某一项位于另一个文件系统上时，它会在移动任何东西之前拒绝，且它不删除任何东西。

两个命令撤销一次清理。`moai cleanup-revert-plan --stamp <STAMP> <HOME>` 读取以其归档文件夹名点名的清理的回执，并把每一项列为 `restore`（已归档、未变、原位已空）、`done`（已在原位）、`conflict`（原路径上有东西）或 `missing`（归档副本没了或变了）。然后 `moai cleanup-revert --stamp <STAMP> <HOME>` 把每个归档项移回原处：任何 `conflict` 或 `missing` 项都会在任何东西移动之前拒绝整个 revert，已在原位的项被跳过，因此重跑是安全的。

## home 文件夹，逐项看

**tidy** 家族逐条目查看 `~/.moai/`（HOME 状态文件夹）内部：

- `moai tidy-inventory <HOME>` 列出每个顶层条目及其类别 — `owned_live`、`owned_stale`、`retired_tool`、`other_product`、`unknown` 或 `protected` — 连同大小、最新改动和理由；每个会增长的文件夹种类（reports、logs、evidence、worktrees、build、receipts）各占一行，带其数量、大小和越过的阈值。密钥、凭据或链接只按其自身目录数据列出，从不打开。
- `moai tidy-plan <HOME>` 预览整理：每个候选带一个动作（`archive`、`delete` 或 `keep`）、使它成为候选的规则，以及保留它的理由。需要 git 证明的以 `proof_pending` 保留；其他产品的条目、未知条目和受保护条目从不进入候选。它提出的唯一 `delete` 是一个退役工具的空文件夹。应答带着候选列表的 `digest`。
- `moai tidy-apply <HOME> --confirm <DIGEST> --pick <PATH> …` 只对挑中的项行动，且只在 plan 的 digest 仍然匹配时。归档项被压缩打包进 `~/.moai/archive/<UTC>`，带一份 `list.json`，读回，并在删除任何文件之前与列表和源比较 — 文件夹只在为空时删，绝不递归。名字形似秘密的项、链接、有特殊或不可读部分的项整个跳过；可能有 Go 会话存活时，退役工具的项同样跳过。`~/.moai/` 之外什么都不变。
- `moai tidy-restore <HOME> --archive <NAME> --pick <PATH> …` 把一次整理归档的文件放回去。在写入任何文件之前，每一项先整体对照它的 `list.json` 检查；每个文件只在什么都不存在的位置创建，使用列出的模式和时间。它从不覆盖或删除已存在的东西，并保留归档。

## 报告移出仓库

报告属于 `~/.moai/reports/<project>/` 之下，在仓库之外（见[文件与文件夹](/zh/reference/files/)）。把报告攒在仓库里的项目分两步把它们移出去：`moai reports-move-plan <PROJECT>` 预览把项目 `.moai-cli/reports` 和 `.moai/reports` 文件夹下 git 不跟踪的文件移到 home 文件夹，保持相同的相对路径 — git 跟踪的文件留在原地，只被计数；目标位置已有同名文件时保留原样，计为跳过。`moai reports-move-apply` 在你确认后移动 plan 列出的东西：先重新生成 plan，因此自预览以来新增、移动或被跟踪的文件会让它过期，什么都不移动。它创建的文件夹仅所有者可访问，重跑一次不会移动任何东西。

## 可以释放的空间

`moai optimize-plan <PROJECT> --integration-ref <REF>` 是只读的第一步：它预览可以释放的空间 — head 已并入集成 ref 的链接工作树（包括 squash 合并）、你点名的根之下的 cargo 构建文件夹，以及报告 — 每项带大小、最近改动、保留策略、留下它的理由和恢复方法。一个工作树只有带着对其确切 head 的独立审计 PASS 才是 `remove` 候选；活跃的认领、一个 HOLD 或 plan 观察不到的部分都会让它留下。这个命令不删除任何东西 — 删除本身留给你确认后的 `moai worktree-gc-apply`（见[工作树](/zh/setup/worktrees/)）。

**hygiene** 一对命令把通道工作的遗留物移进一个暂存文件夹，而不是删除它们。`moai hygiene-plan <PROJECT> --integration-ref <REF>` 列出可以移到 `~/.moai/holding/<UTC date>/` 的东西：`worktree-gc-plan` 会移除的链接工作树（已合并、干净、无人用、闲置），以及直接放在临时文件夹里的 cargo 构建产物 — 每一项标为 `hold` 或 `keep` 并带理由，一条读不到的事实会让该项留下。`moai hygiene-apply` 重新计算 plan，digest 不匹配就拒绝，在移动前一刻对每个 `hold` 项重新检查是否在用（工作文件夹、命令行、打开的文件），写下它的 manifest 行，然后用一次同文件系统的 rename 移动它 — 从不复制。在用或无法改名的项被跳过并报告；被移动的工作树从 git 的列表中修剪掉。

## 接下来该看哪里

[文件与文件夹](/zh/reference/files/)是这些命令整理的布局，[更新与恢复](/zh/setup/update/)是处理半途更新的恢复与修复对，[从 Go 世代迁移](/zh/start/migrate-from-go/)是这些清理背后的上一世代 mover。
