---
title: Agentic Git Flow
description: 并行工作。落地一次。原则、角色、分支和一张卡片的流程。
sidebar:
  order: 2
source_blob: "f8cb6b40ca9615a9ffec4ab298d3fc44932de47f"
---

MoAI 的开发流程是 **Agentic Git Flow**，在产品自己的文件里叫 *NeXT-Flow*（`skills/moai/references/flows/next-flow.md`）。**NeXT**（New · engineering · eXperience · Together — 人和代理各自待在自己的位置上，并肩构建同一个产品）同时也是**集成分支**（所有完成的变更加入的唯一分支）的名字。整个理念就一句话：**并行工作。落地一次。**多个变更同时准备，各自待在自己的位置，集成分支一次接收一个**落地**（landing，用命令把一个完成且已审计的 head 合并进来）。

## 原则

**并行工作。** 每个变更都是一张**卡片**（项目台账中的一个工作单元），由一个代理会话 — 即一条**通道**（lane）— 在项目 `.claude/worktrees/` 下自己的**工作树**（git 保存在主检出旁边的一份独立检出）里处理，分支从集成 tip 切出。主检出里从不实现任何东西。

**落地一次。** 集成分支只通过落地命令的 compare-and-swap 移动 — **CAS**（compare-and-swap：只有当分支仍指向该命令上次看到的位置时才移动）— 重跑会发现 head 已经在 tip 里，绝不会移动它两次。一次落地会在同一次调用中关闭对应卡片。

**不追 tip。** **tip**（分支当前指向的那个提交）会随着其他卡片落地而移动。通道不追随它：不合并新 tip，不 rebase，不重跑检查。通道从自己出发时的 base 开始工作，而落地者在落地时恰好处理一次移动过的 tip。

**先证据，后落地。** 一个修订版只有在带着自己的检查回执 — 在该确切修订版上运行过的命令及其退出码 — 以及一个来自未写过该变更的会话的通过**判定**（审计者记录下的判断）时才能落地。落地命令本身会拒绝 SPEC 检查或卡片标准在其上不通过的 head。

**受保护的 tip。** git 的 `reference-transaction` 钩子会运行 `moai card guard`，拒绝集成分支的一切其他变更 — 包括创建、移动或删除，以及重命名或复制到它的名字上。分支要么由落地命令移动，要么不动；不存在需要寻找的绕过钩子的办法。

## 角色

四个角色分工完成一次落地。

**leader**（项目登记在案的协调窗口）监督各通道、传达决策、落地已审计的 head。它是落地命令唯一接受的会话。

**agent**，也称通道，在自己的工作树里一次处理一张卡片，是其变更的作者。通道提交变更并递交（submit）；它从不推送（push）、从不打开 pull request、从不合并移动过的集成 tip。

**审计者**是没有写过该变更的会话。它只读地读取递交的确切修订版，对照卡片的标准评判，并亲自记录判定。作者从不审计自己的变更。

**落地引擎**就是 `moai card land` 命令本身：对集成分支做一次 compare-and-swap，并在同一次调用中关闭卡片。作者、审计者和落地者是三个不同的会话。

## 分支与 ref

| ref 或文件夹 | 角色 | 由谁移动 |
| --- | --- | --- |
| `NeXT`（本地） | 集成分支 | 只有 `moai card land` — 受守护 |
| `spec/<slug>-<yyyymmdd>` | 一张卡片的工作分支，从 `NeXT` tip 切出 | 持有该卡片预留的通道 |
| `.claude/worktrees/<name>` | 该通道为这张卡片使用的工作树 | 为预留而创建，从不手工删除 |
| `release/<40hex>`、`release/rc/<40hex>` | 从已验证 tip 推送的发布快照 | 由人操作，用于发布 pull request |
| `main`（远端） | 公开线路 | 只经 pull request 合并 — 从不手工推送 |
| 更早世代的 ref（`v2026.11.0`、`2026.11.0-rc.1`、`archive/…`） | 保留的历史 | 没有人 — 只读 |

集成分支的远端副本默认是关闭的。项目开启它之后，落地命令会在每次落地后推送 `NeXT`，且只允许 fast-forward；已分叉的远端保持原样，远端检查从不阻塞落地。发布走另一扇门：由人推送从已验证本地 tip 制出的 `release/<40hex>` 分支，发布工作流负责构建它。

## 受守护的 tip

```mermaid
flowchart TB
    change["对 NeXT 分支的一次 git 变更<br/>创建、移动、删除、重命名或复制"] --> hook["Git reference-transaction 钩子<br/>运行 moai card guard"]
    hook --> q{"是否由 moai card land 宣告？"}
    q -->|"是"| move["NeXT 移动一次<br/>一次 compare-and-swap，卡片关闭"]
    q -->|"否"| refuse["拒绝<br/>什么都不变"]
```

对分支的每次写入都要经过钩子，因此 `NeXT` 的 first-parent 线读起来就是落地日志。当 tip 已经移出某个递交 head 的 first-parent 线时，落地命令以 `stale_base` 拒绝且不改动任何东西；随后落地者在自己的一棵工作树里把该 head 合并到 tip 上 — tip 作为第一父提交 — 并落地这个合并。对于移动过的 tip，这个合并就是唯一需要的拼接。

## 一张卡片的路径

```mermaid
flowchart TD
    ready["卡片就绪<br/>标准已写进台账"] --> take["认领<br/>预留、generation、租约"]
    take --> tree["工作树<br/>自己的分支、自己的检出"]
    tree --> impl["实现<br/>写入范围内的最小变更"]
    impl --> verify["验证<br/>变更可能破坏的检查"]
    verify --> submit["递交<br/>head 与 base，READY 备注"]
    submit --> audit["独立审计<br/>判定 PASS 或 FAIL"]
    audit --> land["落地<br/>NeXT 移动一次，卡片关闭"]
    land --> next["下一张卡片"]
```

1. **卡片就绪。** `moai card next` 点名一张正文和标准都已写好的卡片。
2. **认领。** `moai card take` 预留这张卡片 — 即**预留**（reservation，通道对卡片持有的认领，保存在台账中）— 并回答一个 **generation**（这次预留的版本号）。所有权就是这份预留，它以一份可能过期的租约持有，绝不是本地文件或消息。每次写入都先过门禁：`moai card check <card> --generation <g> --path <path>` 必须允许该路径。
3. **工作树。** 通道在 `.claude/worktrees/<name>` 中工作，使用从 `NeXT` tip 切出的自己的 `spec/…` 分支。
4. **实现。** 在卡片的写入范围（这次预留允许通道修改的路径）内，做完成这项任务的最小变更。缺陷修复以一个因所报原因而失败的测试开始。
5. **验证。** `moai check affected` 选出并运行变更可能破坏的检查；递交内容带着 `moai check affected --card` 的回执，每条命令连同其退出码。
6. **递交。** `moai card submit` 递交两样东西：head 提交和运行检查所用的 base；通道的备注以 `LANE-READY-INTEGRATION` 开头。**READY 备注**（启动独立评审的那次递交）不等于台账中的 `ready` 状态 — 备注只是通知，台账才是裁决。
7. **审计。** 没有写过该变更的会话读取那个确切的 head，并用 `moai card verdict` 亲自记录判定 — PASS；或 FAIL，用于行为不符合标准、数据丢失、安全问题或被削弱的门禁。
8. **落地。** leader 运行 `moai card land <card> --head <40hex> --by leader`。一次 compare-and-swap 移动 `NeXT` 并关闭卡片；移动过的 tip 按上文处理为一次合并。
9. **下一张卡片。** 通道交还卡片并认领下一张；完成的卡片绝不复用。

## 常见问题

**我在工作时 tip 移动了，怎么办？**
什么也不用做，继续工作。从自己的 base 继续；不要合并，也不要 rebase。到落地时，落地者会把你的 head 拼接到 tip 上恰好一次，tip 作为第一父提交，然后落地这个合并。

**谁可以移动集成分支？**
没有人可以手工移动。只有由 leader 会话调用的 `moai card land` 移动 `NeXT`；守护钩子拒绝其他一切变更，包括针对它的推送或重置。

**作者能审计这个变更吗？**
不能。作者、审计者和落地者是三个不同的会话，作者从不给自己的工作记录判定。

**READY 备注和 `ready` 状态有什么区别？**
READY 备注（`LANE-READY-INTEGRATION <card> head=<40hex>`）是通道启动独立评审的递交信号。台账状态 `ready` 是表示卡片可被认领的卡片状态。备注是通知；台账才是事实。

**结果记录在哪里？**
在台账里 — 由 `moai card` 命令读写的项目本地卡片状态。GitHub 承载发布、CI 和发布门禁；它不是工作台账。
