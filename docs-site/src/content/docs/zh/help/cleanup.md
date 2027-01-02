---
title: 清理
description: 释放空间并归档遗留文件。每一步都先预览，只按预览来应用，并尽可能保留字节。
sidebar:
  order: 2
source_blob: "762f0f1ea314288555113a71d39d5a74abdc74e6"
---

清理命令遵循同一条规则：**先运行 plan，读完它列出的每个路径，再 apply。** plan 预览每一项，不写任何东西；你逐项阅读。apply 只作用于预览过的集合，绑定到它的摘要或令牌，一旦不再匹配就会拒绝执行。大多数 apply 不删除文件，而是把文件移到归档文件夹或 holding 文件夹；有撤销命令的家族可以用它把字节放回去。

## HOME 中的遗留文件

`moai cleanup-plan <HOME> <STAGE>` 预览归档 HOME 中遗留的 MoAI 文件：宿主 `moai` 技能文件夹里暂存包已不再携带的文件、Go 时代的 `moai-*` 技能和代理，以及 Go 的 `~/.moai` 遗留文件。只有经宿主 receipt 或 Go 用户资产清单证明未被改动的项才是 `archive`，其余是带原因的 `keep`。它从不读取密钥，也从不跟随链接。`<STAGE>` 参数是暂存包：带有 `SKILL.md` 的包文件夹，与 `update-plan` 读取的是同一个文件夹（参见[更新与恢复](/zh/setup/update/)）。

`moai cleanup-apply` 会重新计算该 plan。只有它的 `confirm_token` 与你传入的一致，才会把每个 `archive` 项移入新文件夹 `<state>/cleanup/<UTC>`，旁边放着 `manifest.tsv` 和 `receipt.json`。只要有一项位于另一个文件系统上，它就会在移动任何东西之前拒绝执行。它不删除任何东西。

两个命令撤销一次清理。`moai cleanup-revert-plan --stamp <STAMP> <HOME>` 读取以归档文件夹名指定的那次清理的 receipt，把每一项列为 `restore`、`done`（已经放回）、`conflict`（原路径上有东西）或 `missing`（归档的副本已不见或已改变）。`moai cleanup-revert --stamp <STAMP> <HOME>` 把所有归档项移回去；只要有一项是 `conflict` 或 `missing`，它就在移动任何东西之前拒绝整个 revert。已经放回的项会被跳过，所以重新运行是安全的。

## 逐项查看主目录

**tidy** 家族逐项查看 `~/.moai/` 里的内容：

- `moai tidy-inventory <HOME>` 列出每个顶层条目，附带它的类别（`owned_live`、`owned_stale`、`retired_tool`、`other_product`、`unknown` 或 `protected`）、HOME 名称表说明的该名称用途、大小、最近一次变更和原因 — 对每一种会增长的文件夹类型（报告、日志、证据、工作树、构建、receipt），它再加一行，写明数量、大小和越过的阈值。不带 `--measure` 时，报告、日志、证据和 receipt 会读到最深处，包括工作树和构建在内的其他文件夹只读最上面一层。没有读完整的文件夹（例如里面还有文件夹的条目）没有大小（`measured` 为 `false`，`bytes` 为空，已读到的部分在 `seen_bytes`），最近一次变更也只是已读部分的值（`newest_seen_only`）。没有任何文件夹被读完整的类型没有大小、数量和日期，已读到的部分在 `seen_bytes`、`seen_count`、`seen_oldest`、`seen_newest`。`--measure` 会把每个文件夹走到最深处来测量，并让各条目分摊时间上限；被时间截断的文件夹仍为未测量。密钥、凭据、机密文件夹（包括密钥库）、链接和特殊文件只按其自身目录数据列出，从不进入、打开或跟随；下面有机密文件夹的文件夹，无论调整上限还是选项都保持未测量。答复还会统计 `reports` 下不该放在那里的文件（代码、看起来像密钥的名称、大的运行日志、项目文件夹之外的文件），每类给出数量和最多 5 个示例路径，并给出下一步。它不写入任何内容。
- `moai tidy-plan <HOME>` 预览整理。每个候选项都有动作（`archive`、`delete` 或 `keep`）、使它成为候选的规则，以及保留它的原因。需要 git 证明的内容保留为 `proof_pending`；其他产品的条目、未知条目和受保护条目从不被提议。它提议的唯一的 `delete` 是已退役工具的空文件夹。答复中带有候选列表的 `digest`。
- `moai tidy-apply <HOME> --confirm <DIGEST> --pick <PATH> …` 只作用于选中的项，并且只有 plan 的摘要仍与 `--confirm` 相同时才执行。`archive` 项被打包成压缩归档，连同 `list.json` 放入 `~/.moai/archive/<UTC>`；先读回来，与列表和源文件比对，之后才逐个删除文件。文件夹只在为空时删除，从不递归删除。名字像密钥、是链接、或含有特殊或不可读部分的项会被整体跳过；Go 会话可能仍在运行时，已退役工具的项也会被跳过。`~/.moai/` 之外的任何东西都不会改变。
- `moai tidy-restore <HOME> --archive <NAME> --pick <PATH> …` 把 tidy 归档中的文件放回去。每一项在写入它的任何文件之前，先整体对照 `list.json` 检查；每个文件只在原处什么都不存在时才创建，并使用列表中记录的权限和时间。它从不覆盖或删除已存在的东西，并且保留归档。

## 把报告移出仓库

报告应放在仓库之外的 `~/.moai/reports/<project>/` 下（参见[文件与文件夹](/zh/reference/files/)）。把报告积攒在自己里面的项目，分两步把它们移出去。`moai reports-move-plan <PROJECT>` 预览把 git 未跟踪的文件，从项目的 `.moai/reports` 文件夹下（如果存在更早的状态文件夹，也包括它的报告文件夹下）按相同的相对路径移到 `~/.moai/reports/<project>`。git 已跟踪的文件留在原处，只计数；目标位置已存在的名字保持不动，计为跳过；不是 git 仓库的项目答复 `blocked`，不计划任何移动。`moai reports-move-apply` 在你确认之后移动 plan 列出的内容 — 它会先重新生成 plan，所以预览之后有文件被添加、移动或被跟踪，plan 就会过期，什么都不会移动。它创建的文件夹仅限所有者访问，被移动的文件会失去组和其他用户的权限位，再次运行不会移动任何东西。

## 可以释放的空间

`moai optimize-plan <PROJECT> --integration-ref <REF>` 是只读的第一步：它预览可以释放的空间 — 合并之后的链接工作树（包括 squash 合并）、你用 `--build-root` 指定的根目录下的 cargo 构建文件夹，以及报告。每一行都有大小、最近变更、保留期、被保留的原因以及恢复方法。只有在其确切 head 上有独立评审 PASS，工作树才是 `remove` 候选；存在有效的 claim、HOLD，或 plan 无法观察的部分，就会保留它。该命令不删除任何东西；真正的移除是你确认之后的 `moai worktree-gc-apply`（参见[工作树](/zh/setup/worktrees/)）。

**hygiene** 这一对命令把通道工作的遗留物移到 holding 文件夹，而不是删除。`moai hygiene-plan <PROJECT> --integration-ref <REF>` 列出可以移到 `~/.moai/holding/<UTC date>/` 的内容：`worktree-gc-plan` 会移除的链接工作树（已合并、干净、未被使用、空闲），以及直接位于临时文件夹下的 cargo 构建产物（顶层有 `CACHEDIR.TAG`、2 天未被动过、没有进程在其中工作或引用它）。每一项都是带原因的 `hold` 或 `keep`，读不到的事实会让该项保留，答复中带有 `plan_digest`。`moai hygiene-apply` 会重新计算 plan，摘要不符就拒绝；它在移动前一刻重新检查每个 `hold` 项是否在使用（工作文件夹、命令行、打开的文件），先写入该项的 manifest 行，再用同一文件系统上的一次 rename 移动，绝不复制。正在使用或无法 rename 的项会被跳过并报告。被移走的工作树会从 git 的列表中 prune 掉。

## 接下来看哪里

[文件与文件夹](/zh/reference/files/)是这些命令所整理的布局，[更新与恢复](/zh/setup/update/)提供更新做了一半之后的恢复与修复这一对命令，[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)说明如何迁移 Go 世代的项目。
