---
title: 工作树
description: 创建、移动和清理工作树 — 每个改动一份检出，放在共享的主检出旁边。
sidebar:
  order: 5
source_blob: "38f4ac61bf7d332f78fc7b0d7345de8e1d1328eb"
---

MoAI 的流程给每个改动一个专属的**工作树**（git 保存在主检出旁边的另一份检出）：通道在自己的工作树里处理自己的卡片，而**主检出**（你克隆下来的文件夹，机器上所有会话共用）绝不会被正在工作的会话写入。新的工作树放在 `<project>/.claude/worktrees/<name>`，每个改动一个文件夹。

```mermaid
flowchart TD
    primary["主检出<br/>共享；没有通道在这里写入"] --> integ["集成分支<br/>只通过 compare-and-swap 移动"]
    primary --> wt["它旁边的卡片工作树<br/>.claude/worktrees/lane-a, lane-b"]
```

## 创建一个

`moai worktree-new lane-a --branch spec/my-feature-20261201` 在主检出里用新分支创建文件夹，分支从集成分支（或从 `--base <commit>`）切出，然后回读 `git worktree list`，只有当该文件夹确实在那个分支、那个基点上时才打印绝对路径。名称是一个普通的文件夹名 — 小写字母、数字和 `-`，最多 64 个字符，绝不是路径。已被占用的文件夹或分支、未知的基点、挡路的链接：一律拒绝，什么都不创建。这个命令只创建并回读；它没有强制、删除、清理（prune）或移动工作树的选项。当关联工作树的数量或剩余磁盘份额超出槽位上限时，`--enforce-limits` 拒绝创建（见下文"固定槽位"）；不带它时，同样的超限只发出警告。

## 固定槽位

`moai worktree-slot` 管理固定槽位，而不是按卡片分文件夹 — `worktree-new` 的按卡片分文件夹是流程的常规方式，槽位用于你想让文件夹在开工之前就存在的情况。`worktree-slot plan` 列出槽位 — `lane-01` 到 `lane-10`、`audit-1` 到 `audit-3`，以及 `seed` — 附带各自的状态和上限。`worktree-slot ensure` 在某个提交上以 detached 方式添加缺失的槽位；当槽位没有 `target/` 而 seed 有时，把 seed 的构建产物复制过去（macOS 上是 APFS 克隆），让槽位的第一次构建从热状态开始。超过工作树上限（`--max-worktrees`，默认 25）或低于剩余磁盘下限（`--min-free-percent`，默认 10）时，槽位会被拒绝。每个工作树一个构建文件夹（`<worktree>/target/`）；绝不让两个工作树指向同一个构建文件夹。

## 移动

`moai worktree-move-plan` 预览把这份克隆的关联工作树移动到某个根文件夹的结果 — 不带 `--root` 时，是主检出的 `.claude/worktrees`。预览把每个工作树列为 `move`、`keep` 或 `blocked`，并给出原因：被锁定、有未提交或未跟踪的文件、有未推送的提交、其分支有 stash、里面有进程在运行、分支被占用。`moai worktree-move-apply` 只移动 plan 列出的内容：它重新检查进程和打开的文件，运行 `git worktree move`（从不加 force），回读移动后的工作树，并打印把每一个移回去的命令。

## 清理

`moai worktree-remove-plan --integration-ref <ref>` 是针对 `.claude/worktrees/` 直接下一层工作树的只读删除预览：它列出已合并进集成 ref、且没有预留、没有改动、没有锁、没有进程、没有打开文件的工作树。它无法确认的事实会让该工作树被排除在外。可以重新生成的文件夹不再让工作树被排除在外：同级或上层有已跟踪且未改动的 lockfile 的 `node_modules`（顶层或工作区软件包内），以及同级有已跟踪 `package.json` 的 `.next`、`.turbo`、`.astro` 文件夹，且都须被 git 忽略、不含已跟踪文件。顶层 `node_modules` 连同字节数列在 `rebuildable_install`，其余列在 `workspace_installs`，apply 在 `git worktree remove` 之前一刻删除它们（从不跟随链接）。名字像凭据的被忽略文件（例如 `.env`），除非主检出在相同路径有逐字节相同的文件，否则会让工作树保留（`secret_name`）。`moai worktree-remove-apply` 用 `git worktree remove` 删除列出的工作树（从不加 force），并在删除前一刻重新检查每一个。随后，若被删除工作树的分支已合并、没有在任何地方检出、没有被有效的卡片预留点名、也不是保留名称，就用 `git branch -d` 删除它。git 仍可能拒绝这次删除（例如分支尚未合并进其 upstream，没有 upstream 时指当前检出的分支）；此时分支保留，答复的 `branch` 项显示为 `kept` 并附上 git 的信息。它需要 plan 的 digest 和一个 permission reference，而且只有用户确认清单之后，leader 才会运行它。通道绝不用手删除工作树：删除要走这一对命令，或在卡片的头落地时进行（见下文）。预览为列出的每个工作树输出一条 `--line <path>:<code>`，应用只处理这些行：只重新计算这些工作树，并在删除前一刻逐个重新检查，所以仓库其他地方的变化不会让它停下。预览之后发生变化或已消失的行会连同原因一起被跳过，其余继续；这些行与 plan 的 digest 不符时，它拒绝执行且不写入任何内容，也绝不删除这些行没有指向的工作树。

列出的工作树里，除构建产物外可能还留着被忽略的文件。预览会逐个说明这些文件如何处理：`evidence_moves` 是删除前要移到 `~/.moai/reports/<project>/worktree-evidence/<工作树>/` 的记录（检查结果及其先前运行的副本、审计发现、通道笔记、`docs/` 下被忽略的文件），`disposable_rules` 是随工作树一起删除的可丢弃文件种类。以 head 命名的检查结果文件夹（`check-affected-<head12>` 及其先前运行的副本）从不删除：要么移走，移不走就保留工作树。`evidence_reports` 字段给出这个报告文件夹，或说明为什么没有；记录无法移走的工作树会保留。应用时会重新读取这些文件，记录与列出内容不一致的工作树会被拒绝。

落地也会删除。卡片关闭时（`moai card land`、`land-batch`、`land-queue`、`card finish`、`card done`），其预留所指的工作树 — 直接位于 `.claude/worktrees/` 下、处于预留的分支、且已合并进集成分支 — 按同样的规则判断，并在同一条命令内删除，不再要求确认。记录移到同一个报告文件夹，已合并的分支用 `git branch -d` 删除；git 拒绝时分支保留。只要有任何疑点就保留工作树和分支，原因会记录下来。

`moai worktree-gc-plan --integration-ref <ref>` 是针对整份克隆的只读 plan：对每个关联工作树，它回答 `remove`、`trim`（针对 cargo 构建文件夹）或 `skip`。head 被集成 ref 包含的工作树视为已合并；直接位于 `.claude/worktrees/` 下的工作树只会被 trim 或 skip，绝不被 remove。trim 也涵盖可由已跟踪的 lockfile 重新安装的顶层 `node_modules`，前提是它旁边没有留下其他东西。请检查 plan 看不到的两件事：没有打开的卡片预留点名该工作树，以及其中没有任何文件被另一个会话打开着。`moai worktree-gc-apply` 删除或 trim 预览过的集合。

`moai branch-gc-plan --integration-ref <ref>` 预览删除已合并且不再使用的本地分支 — 已合并进集成 ref，没有工作树在使用它，没有活动的卡片预留点名它，并且它不是保留 ref。`moai branch-gc-apply` 对预览过的集合运行 `git branch -d`（从不使用强制形式），也不触碰任何远程分支。删除分支由用户决定：只有用户确认之后才运行 apply。

关于它们占用的空间，`moai worktree-report <project>` 只报告事实 — 构建文件夹和临时的 `moai-*` 文件夹，没有删除候选（见 [命令](/zh/reference/commands/)）。`moai worktree-install-plan --scope <scope>` 预览项目配置中某个 scope 的安装命令；命令只显示，绝不运行。

## 接下来去哪里

[卡片](/zh/workflow/cards/)是预留会点名这些工作树的台账，[Leader 与通道会话](/zh/workflow/team/)是把卡片依次送进这些工作树的一轮轮流程。
