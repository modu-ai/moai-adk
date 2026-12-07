---
title: Agentic Git Flow
description: 并行工作。落地一次。原则、角色、分支、一张卡片的流程，以及发布如何离开本机。
sidebar:
  order: 2
source_blob: "7528e53904a2c82964323d8e4d102f825f4976bd"
---

MoAI 的开发流程是 **Agentic Git Flow**，在产品自己的文件里叫 *NeXT-Flow*（`skills/moai/references/flows/next-flow.md`）。**NeXT**（New · engineering · eXperience · Together — 人和代理各司其职，并肩构建同一个产品）同时也是**集成分支**（所有完成的变更加入的唯一本地分支，名字由项目在 `.moai/project.yaml` 中设定）的默认名字。整个理念就一句话：**并行工作。落地一次。**多个变更同时准备，互不干扰，集成分支一次接收一个**落地**（landing，用命令把一个完成且已通过评审的 head 合并进来）。

## 原则

**并行工作。** 每个变更都是一张**卡片**（项目本地台账中的一个工作单元），由一个代理会话 — 即一条**通道**（lane）— 在项目 `.claude/worktrees/` 下自己的**工作树**（git 保存在主检出旁边的一份独立检出）里处理，分支从集成 tip 切出。主检出里从不实现任何东西。

**落地一次。** 集成分支只通过落地命令的 compare-and-swap 移动 — **CAS**（compare-and-swap：只有当分支仍指向该命令上次看到的位置时才移动）— 重跑会发现 head 已经在 tip 里，绝不会移动它两次。一次落地会在同一次调用中关闭对应卡片。

**不追 tip。** **tip**（分支当前指向的那个提交）会随着其他卡片落地而移动。通道不追随它：不合并新 tip，不 rebase，不重跑检查。通道从自己出发时的 base 开始工作，而负责落地的会话在落地时恰好处理一次移动过的 tip。

**先证据，后落地。** 一个修订版只有在带着自己的检查结果 — 在该确切修订版上运行过的命令及其退出码 — 以及未写过该变更的会话给出的通过**判定**（评审者记录下的判断）时才能落地。落地命令本身会拒绝 SPEC 检查或卡片标准在其上不通过的 head。

**受保护的 tip。** git 的 `reference-transaction` 钩子会运行 `moai card guard`，拒绝集成分支的一切其他变更 — 包括创建、移动或删除，以及重命名或复制到它的名字上。分支要么由落地命令移动，要么不动；没有什么绕过钩子的办法可找。

**GitHub 不是台账。** 卡片、卡片的备注和预留都在项目的本地台账里。GitHub 只承载发布、CI 和发布关卡，不承载这条流程的其他任何东西。

## 角色

四个角色分工完成一次落地。

**leader**（项目登记在案的协调窗口）监督各通道、传达决策、落地已通过评审的 head。落地命令接受的就是 leader 的会话（`--by leader`）。

**agent**，也称通道，在自己的工作树里一次处理一张卡片，是其变更的作者。通道提交变更并递交（submit）；它从不推送（push）、从不打开 pull request、从不合并移动过的集成 tip。

**评审者**是没有写过该变更的会话。它以只读方式读取递交的确切修订版，对照卡片的标准评判，并亲自记录判定。作者从不评审自己的变更。

**落地引擎**就是 `moai card land` 命令本身：对集成分支做一次 compare-and-swap，并在同一次调用中关闭卡片。作者、评审者和负责落地的会话是三个不同的会话。

会话用 `moai cc` 或 `moai glm` 启动。`-l` 启动名为 `leader-<project name>` 的 leader 窗口，`-a` 启动名为 `agent-<english name>` 的通道。没有角色的普通会话通过输入 `/moai leader` 或 `/moai agent` 进入角色；这两条只设定模式，不接收指令文本，因为指令是以其他会话的消息送达的。

## 分支与 ref

| ref 或文件夹 | 角色 | 由谁移动 |
| --- | --- | --- |
| `NeXT`（本地，默认名） | 集成分支 | 只有 `moai card land` — 受守护 |
| `spec/<slug>-<yyyymmdd>` | 变更带有 SPEC 的卡片的工作分支，从集成 tip 切出（没有 SPEC 的卡片使用其他名字的分支） | 持有该卡片预留的通道 |
| `.claude/worktrees/<name>` | 该卡片对应的通道工作树 | 为预留而创建，从不手动删除 |
| `release/v{head}.{yearweek}.{n}` | 唯一的发布分支形式，从验证过的本地 tip 推送 | 人，用于一次真正的发布 |
| `v4`（远程） | 发布 pull request 的 base | 集成负责人，通过合并该 pull request |

集成分支的远程副本默认关闭。项目打开它之后，落地命令会在每次落地后推送集成分支，只做 fast-forward；分叉的远程保持原样，远程检查从不阻止落地。发布走另一扇门，见[发布](#发布)。

## 受守护的 tip

```mermaid
flowchart TB
    change["对 NeXT 分支的 git 变更<br/>create、move、delete、rename 或 copy"] --> hook["Git reference-transaction 钩子<br/>运行 moai card guard"]
    hook --> q{"是否由 moai card land 宣告？"}
    q -->|"是"| move["NeXT 移动一次<br/>一次 compare-and-swap，卡片关闭"]
    q -->|"否"| refuse["被拒绝<br/>什么都不变"]
```

对该分支的每一次写入都要经过钩子，所以 `NeXT` 的 first-parent 链读起来就是落地日志。当 tip 已经移出递交 head 的 first-parent 链时，落地命令以 `stale_base` 拒绝，并且什么都不改；随后负责落地的会话在自己的工作树里把该 head 合并到 tip 上（tip 作为第一个父提交），再落地这个合并。这个合并就是 tip 移动之后唯一需要的合入。

## 一张卡片的路径

```mermaid
flowchart TD
    ready["卡片就绪<br/>标准已写入台账"] --> take["领取<br/>预留、世代、租约"]
    take --> tree["工作树<br/>自己的分支，自己的检出"]
    tree --> impl["实现<br/>写范围内的最小改动"]
    impl --> verify["验证<br/>变更可能破坏的检查"]
    verify --> submit["递交<br/>head 和 base，READY 备注"]
    submit --> audit["独立评审<br/>判定为 PASS 或 FAIL"]
    audit --> land["落地<br/>NeXT 移动一次，卡片关闭"]
    land --> next["下一张卡片"]
```

1. **卡片就绪。** `moai card next` 指出一张正文和标准都已写好的卡片。
2. **领取。** `moai card take` 预留卡片 — 即**预留**（通道对卡片持有的占用，记录在台账中）— 并返回一个**世代**（generation，该预留的版本号）。所有权就是预留，由一份可能失效的租约维持，绝不是本地文件或某条消息。每次写入都要先过关：`moai card check <card> --generation <g> --path <path>` 必须允许该路径。
3. **工作树。** 通道在 `.claude/worktrees/<name>` 中工作，位于从集成 tip 切出的自己的分支上。
4. **实现。** 在卡片的写范围（预留允许通道修改的路径）内，做完成任务所需的最小改动。修复缺陷从一个因所报告原因而失败的测试开始。
5. **验证。** `moai check affected` 选出并运行变更可能破坏的检查；递交时附上 `moai check affected --card` 的摘要，每一步都带退出码。
6. **递交。** `moai card submit` 交出两样东西：head 提交，以及其检查所运行的 base；通道的备注以 `LANE-READY-INTEGRATION` 开头。**READY 备注**（启动独立评审的递交）不是台账状态 `ready` — 备注只是通知，决定一切的是台账。
7. **评审。** 没有写过该变更的会话读取这个确切的 head，并用 `moai card verdict` 亲自记录判定 — PASS；若行为与标准不符、数据丢失、安全问题或关卡被削弱，则为 FAIL。
8. **落地。** leader 运行 `moai card land <card> --head <40hex> --by leader`；对于两到四个已通过评审的 head，`moai card land-batch` 在它们的合并结果上运行一次宽范围检查，再让每个 head 用各自的 compare-and-swap 落地。一次 compare-and-swap 移动 `NeXT` 并关闭卡片；移动过的 tip 如上所述，化为一个合并。
9. **下一张卡片。** 通道交回卡片，领取下一张；已完成的卡片绝不复用。

这条路径中，不会按卡片或按通道打开 pull request。

## 发布

只有真正的发布才会到达 GitHub。人从验证过的本地 tip 做出一个分支 `release/v{head}.{yearweek}.{n}` 并推送。发布分支只有这一种形式。`{head}` 是世代号 `4`，`{yearweek}` 是 ISO 周年和周数的四位数字，`n` 是该周发布的计数，从 0 开始。

这一次推送是唯一的 CI 运行：计划、Linux、macOS 和 Windows 上的检查集、同样三个平台上的发布构建，以及一个名为 `ci` 的汇总检查。发布工作流不发布任何东西，也不上传发布资产；它只把 v3 格式的归档和 `checksums.txt` 留作工作流产物。推送标签 `moai-adk-v{head}.{yearweek}.{n}` 和发布 release 是人的步骤。

一个发布 pull request 指向 `v4`。它只启动两个检查，`audit-gate` 和 `check-guard`（没有测试运行），并由一个没有写过其中任何提交的会话做独立评审。推送到集成分支、普通 pull request、推送到 `candidate/**` 分支，都不会在 GitHub 上运行任何东西。

第一个 v4 发布尚未发布。

## 常见问题

**我工作时 tip 移动了，怎么办？**
工作期间什么都不用做。从你的 base 继续；不要合并也不要 rebase。落地时，负责落地的会话会把你的 head 合入 tip 一次（tip 作为第一个父提交），再落地那个合并。

**谁能移动集成分支？**
没有人能手动移动。只有 leader 会话调用的 `moai card land`（或 `moai card land-batch`）能移动 `NeXT`；守护钩子拒绝其他一切变更，包括针对它的 push 或 reset。

**作者可以评审自己的变更吗？**
不可以。作者、评审者和负责落地的会话是三个不同的会话，作者从不为自己的工作记录判定。

**READY 备注和状态 `ready` 有什么区别？**
READY 备注（`LANE-READY-INTEGRATION <card> head=<40hex>`）是通道启动独立评审的递交信号。台账状态 `ready` 是表示卡片可以被领取的卡片状态。备注是通知；台账才是事实。

**每张卡片都会有 pull request 吗？**
不会。卡片以落地到本地集成分支作结。唯一的 pull request 是指向 `v4` 的发布 pull request。

**结果记录在哪里？**
台账里 — 即 `moai card` 命令读写的项目本地卡片状态。GitHub 承载发布、CI 和发布关卡；它不是工作台账。
