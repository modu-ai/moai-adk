---
title: 工作树
description: 创建、移动和清理工作树：每个改动一份检出，放在共享的主检出旁边。
sidebar:
  order: 5
source_blob: "41f54985f1588032489a3e97f8b0bae06b972b6a"
---

MoAI 的流程给每个改动一个专属的**工作树**（git 放在主检出旁边的另一份检出）：通道在自己的工作树里处理自己的卡片，而**主检出**（你克隆下来的文件夹，机器上所有会话共用）不会被正在工作的会话写入。新的工作树放在 `<project>/.claude/worktrees/<name>`，每个改动一个文件夹。

```mermaid
flowchart TD
    primary["主检出<br/>共享；没有通道在这里写入"] --> integ["集成分支<br/>只通过 compare-and-swap 移动"]
    primary --> wt["它旁边的卡片工作树<br/>.claude/worktrees/lane-a, lane-b"]
```

## 创建一个

```sh
moai worktree-new lane-a --branch spec/my-feature-20261201
```

`moai worktree-new <name> --branch <branch>` 在主检出里用新分支创建文件夹。分支从集成分支（或从 `--base <commit>`）切出，然后重新读取 `git worktree list`，只有当该文件夹确实在那个分支、那个基点上时，才打印绝对路径。名称是一个普通的文件夹名：只能用小写字母、数字和 `-`，最多 64 个字符，不能是路径。已被占用的文件夹或分支、未知的基点、挡路的链接，一律拒绝，什么也不创建。这个命令只创建并回读确认；它没有强制、删除、清理或移动工作树的选项。

## 固定槽位

`moai worktree-slot` 管理固定槽位，而不是按卡片分文件夹。`worktree-slot plan` 列出槽位（`lane-01` 到 `lane-10`、`audit-1` 到 `audit-3`，以及 `seed`），附带状态和上限。`worktree-slot ensure` 在某个提交上以 detached 方式添加缺失的槽位；如果槽位没有 `target/` 而 seed 有，就把 seed 的构建产物复制过去（macOS 上是 APFS 克隆），让槽位的第一次构建从热状态开始。超过工作树上限（`--max-worktrees`，默认 25）或低于剩余磁盘下限（`--min-free-percent`，默认 10）时，槽位会被拒绝。

## 移动

`moai worktree-move-plan` 预览把这份克隆的关联工作树移动到某个根文件夹的结果；不带 `--root` 时是主检出的 `.claude/worktrees`。预览把每个工作树列为 `move`、`keep` 或 `blocked`，并给出原因：被锁定、有未提交或未跟踪的文件、有未推送的提交、其分支有 stash、里面有进程在运行、分支被占用。`moai worktree-move-apply` 只移动 plan 列出的内容：它重新检查进程和打开的文件，运行 `git worktree move`（从不加 force），回读移动后的工作树，并打印把每个工作树移回去的命令。

## 清理

`moai worktree-remove-plan --integration-ref <ref>` 是针对 `.claude/worktrees/` 直接下一层工作树的只读删除预览：它列出已合并进集成 ref、且没有预留、没有改动、没有锁、没有进程、没有打开文件的工作树，并附上各自的原因。无法确认的事实会让该工作树被排除在外。`moai worktree-remove-apply` 用 `git worktree remove` 删除列出的工作树（从不加 force，分支保留），并在删除前一刻重新检查每一个。它需要 plan 的 digest 和 permission reference，而且只有在用户确认清单之后，Leader 才会运行它。

`moai worktree-gc-plan --integration-ref <ref>` 是针对整份克隆的只读 plan：对每个关联工作树，它回答 `remove`、`trim`（只清理 cargo 构建文件夹）或 `skip`，并给出原因；HEAD 被集成 ref 包含的工作树视为已合并。直接位于 `.claude/worktrees/` 下的工作树只会被 trim 或 skip，不会被 remove。请自己确认 plan 看不到的两件事：没有打开的卡片预留指向该工作树，以及其中没有任何文件被别的会话打开着。之后 `moai worktree-gc-apply` 才会删除或 trim 预览过的集合。

`moai branch-gc-plan --integration-ref <ref>` 预览删除已合并且未使用的本地分支：已合并进集成 ref，没有工作树在使用它，没有活动的卡片预留点名它，并且不是受保护的 ref。`moai branch-gc-apply` 对预览过的集合运行 `git branch -d`（从不使用强制形式），也不触碰远程分支。删除分支由用户决定：只有用户确认之后才运行 apply。

## 查看空间

`moai worktree-report <project>` 报告工作树占用的空间，包括它们的构建文件夹和临时的 `moai-*` 文件夹。它只给出事实，不给出删除候选（它在命令列表的 Diagnose 之下，见[命令](/zh/reference/commands/)）。`moai worktree-install-plan --scope <scope>` 预览项目配置中某个 scope 的安装命令；命令只显示，不运行。

## 经验法则

- 每个工作树一个构建文件夹：`<worktree>/target/`。不要让两个工作树指向同一个构建文件夹。
- 通道不会删除工作树，不论是手工还是别的方式。删除要走 plan 与 apply 这一对，它会重新计算 plan，digest 与预览不同就拒绝执行。

## 接下来

[卡片](/zh/workflow/cards/)是预留会点名这些工作树的账本，[Leader 与通道会话](/zh/workflow/team/)是把卡片依次送进这些工作树的一轮轮流程。
