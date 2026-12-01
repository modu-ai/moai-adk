---
title: 工作树
description: 创建、移动和清理工作树 — 每个变更一份检出，位于共享主检出旁边。
sidebar:
  order: 5
source_blob: "8c1fc8f5c7fb53ff6440ee6a012d2d7314705961"
---

MoAI 的流程给每个变更一棵自己的**工作树**（git 保存在主检出旁边的一份独立检出）：通道在自己的工作树里处理卡片，而**主检出**（你克隆的文件夹，机器上所有会话共享）从不被工作会话写入。新工作树放在 `<project>/.claude/worktrees/<name>`，每个变更一个文件夹。

```mermaid
flowchart LR
    primary["主检出<br/>共享；没有通道在这里写入"] --> integ["集成分支<br/>只通过 compare-and-swap 移动"]
    primary --> wt["旁边的卡片工作树<br/>.claude/worktrees/lane-a, lane-b"]
```

## 创建一个

```sh
moai worktree-new lane-a --branch spec/my-feature-20261201
```

`moai worktree-new <name> --branch <branch>` 在主检出里、在新分支上创建文件夹，分支从集成分支（或从 `--base <commit>`）切出，然后读回 `git worktree list`，只有当文件夹在该 base 的该分支上存在时才打印绝对路径。名字是一个普通的文件夹名 — 小写字母、数字和 `-`，最多 64 个字符，绝不是路径。被占用的文件夹或分支、未知的 base、挡在路上的链接：全部拒绝，什么都不创建。这个命令只创建并读回；它没有强制、删除、修剪或移动工作树的选项。

## 认领工作树

`moai worktree-plan` 预览一个**认领**（claim，会话预留的任务）的分支和工作树，`moai worktree-apply` 以加锁的 `git worktree add` 创建规划好的工作树。当分支、路径或任务已有工作树时，它回答 `conflict` 且什么都不创建；它从不强制 — 要收编一个已存在的工作树，用 `moai claim-link` 把认领链接到它上面。

## 固定槽位

`moai worktree-slot` 管理固定槽位（slot），而不是每张卡片一个文件夹。`worktree-slot plan` 列出槽位 — `lane-01` 到 `lane-10`、`audit-1` 到 `audit-3`，以及 `seed` — 连同它们的状态和上限。`worktree-slot ensure` 以 detached 方式在某个提交上补齐缺失的槽位，并且当槽位没有 `target/` 而 seed 有时，把 seed 的构建产物复制进去（macOS 上是一次 APFS clone），让槽位的首次构建热启动。超过工作树上限（`--max-worktrees`，默认 25）或低于磁盘空闲下限（`--min-free-percent`，默认 15）时，槽位会被拒绝。

## 移动它们

`moai worktree-move-plan` 预览把这个 clone 的链接工作树移进一个根文件夹 — 不带 `--root` 时是主检出的 `.claude/worktrees`。预览把每个工作树列为 `move`、`keep` 或 `blocked`，并给出理由：被锁定、有未提交或未跟踪的文件、有未推送的提交、分支有 stash、里面有进程、分支被持有。`moai worktree-move-apply` 只移动 plan 列出的东西：它重新检查进程和打开的文件，运行 `git worktree move`（从不用 force），读回移动后的工作树，并打印把每一个移回去的命令。

## 清理它们

`moai worktree-gc-plan --integration-ref <ref>` 是只读的删除计划：对每个链接工作树回答 `remove`、`trim`（只清 cargo 构建文件夹）或 `skip`，并给出理由 — head 包含在集成 ref 里的工作树视为已合并。直接位于 `.claude/worktrees/` 的工作树只会被 trim 或 skip，绝不 remove。行动之前先读计划，并检查两件计划看不到的事：没有打开的卡片租约点名这棵工作树，里面没有文件被另一个会话持有打开。然后 `moai worktree-gc-apply` 删除或修剪预览的集合。

`moai branch-gc-plan --integration-ref <ref>` 预览删除已合并、无人使用的本地分支 — 已并入集成 ref、没有工作树持有它、没有活跃卡片预留点名它，且它不是保留 ref。`moai branch-gc-apply` 对预览的集合运行 `git branch -d`（从不用强制形式），不触碰任何远端分支。删除分支由用户决定：只有他们确认之后才运行 apply。

## 查看空间

`moai worktree-report <project>` 报告工作树占用的空间 — 它们的构建文件夹和临时的 `moai-*` 文件夹 — 只给事实，不给删除候选（它位于命令列表的 Diagnose 之下，见[命令](/zh/reference/commands/)）。`moai worktree-install-plan --scope <scope>` 预览项目 profile 某个范围的安装命令；命令只展示，从不运行。

## 经验法则

- 每棵工作树一个构建文件夹：`<worktree>/target/`。绝不让两棵工作树指向同一个构建文件夹。
- 绝不删除不是你创建的工作树，也绝不手工清理 — 删除要走 plan/apply 对，它会读回自己做过的事。

## 接下来该看哪里

[卡片](/zh/workflow/cards/)是预留点名这些工作树的台账，[Leader 与通道会话](/zh/workflow/team/)是推着卡片穿过它们的那一轮。
