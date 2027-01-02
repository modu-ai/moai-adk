---
title: Agentic Git Flow
description: 并行工作。落地一次。原则、角色、分支、一张卡片的流程，以及一次发行版如何离开这台机器。
sidebar:
  order: 2
source_blob: "222d6fc17d3b6177556a29e36778c97795debb8e"
---

并行工作。落地一次。MoAI 的流程是 **Agentic Git Flow**，在产品自己的文件里叫 *NeXT-Flow*（`skills/moai/references/flows/next-flow.md`）；**NeXT**（New · engineering · eXperience · Together）同时也是**集成分支**的默认名字 — 每个完成的变更都汇入的唯一本地分支，名字由项目在 `.moai/project.yaml` 中设定。

## 单人与团队

NeXT-Flow 是一名开发者的流程：多个代理会话彼此隔离、并行工作。团队在它之上协作。

| 层 | 工作 | 共享内容 |
| --- | --- | --- |
| 个人：NeXT-Flow | 卡片、工作树、落地到本地集成分支 | 不共享卡片台账 |
| 团队：GitHub Flow 或 git-flow | 从该分支向 `main` 发起 pull request、人工审查、合并 | SPEC、代码、pull request 审查 |

### 单人

本页讲的就是单人工作时的流程：卡片、工作树、落地到本地集成分支。发布时会用到 GitHub；项目里有对应工作流时，落地检查也会用到它；开启后，卡片检查也会用到它。

### 团队

从你的集成分支向 `main` 发起 pull request（使用 git-flow 的团队向自己的集成分支发起），由人审查后合并。分支需要先在远程上，因此要打开默认关闭的 `remote_copy` 设置。团队共享 SPEC（`.moai/specs`）、代码和 pull request 审查；卡片台账是个人的本地工具，不共享。

## 原则

- **并行工作。** 每个变更都是一张**卡片**（项目本地台账中的一个工作单元），由一个代理会话 — 即一条**通道**（lane）— 在自己的**工作树**（git 保存在主检出旁边的独立检出）里处理，工作树位于项目的 `.claude/worktrees/` 下，分支从集成 tip 切出。主检出里不实现任何东西。
- **落地一次。** MoAI 只通过落地命令的 compare-and-swap 移动集成分支 — **CAS**：只有当分支仍指向该命令上次看到的位置时才移动 — 重跑会发现 head 已经在 tip 里，绝不会移动它两次。一次落地在同一次调用中关闭自己的卡片。
- **不追 tip。** **tip**（分支当前指向的那个提交）会随着其他卡片落地而移动。通道不追随它：不合并新 tip，不 rebase，不重跑检查。落地者在落地时恰好处理一次移动过的 tip。
- **先证据，后落地。** 一个修订版只在带着自己的检查结果 — 在该确切修订版上运行过的命令及其退出码 — 时才落地。tier 2 变更（删除、权限、门禁、HOME）还需要没有写过它的会话给出通过**判定**（审查者记录下的判断）；tier 0 或 1 变更凭通过的卡片检查和未发现测试被弱化的扫描落地，没有这样的检查或弱化了测试时则等待评审。落地命令自身会拒绝 SPEC 检查或卡片标准在其上不通过的 head。
- **受保护的 tip。** git 的 `reference-transaction` 钩子运行 `moai card guard`，在默认的 `enforce` 下拒绝集成分支的其他一切变更 — 包括创建、移动、删除，以及重命名到它的名字上（`git branch -C` 不运行钩子，下一次落地会把它报告为 drift）。此时这个分支要么由落地命令移动，要么不动。还有别的工具或人也在这个分支上提交的项目，可以用 `moai card guard-mode` 启用 `warn` 或 `allow`（[守卫模式](/zh/setup/host-settings/)）。
- **GitHub 不是台账。** 卡片、卡片的备注和预留都放在项目的本地台账里。GitHub 承载发行版、CI 和发布门禁，NeXT-Flow 本身的其他任何东西都不承载。团队的 pull request 是它之上的一层。

## 角色

四个角色分担一次落地。**leader** — 项目登记在案的协调窗口 — 监督各条通道、传达决策、落地符合条件的已提交 head；落地命令接受的会话就是它（`--by leader`）。**代理**，也称通道，在自己的工作树里一次处理一张卡片，是其变更的作者：它提交并递交变更，从不推送、从不打开 pull request、从不合并移动过的 tip。**审查者**是没有写过该变更的会话；它以只读方式读取递交的确切修订版，对照卡片的标准评判，并亲自记录判定。**落地引擎**是 `moai card land` 命令：对集成分支做一次 compare-and-swap，在同一次调用中关闭卡片。需要审查的变更，作者、审查者和落地者是三个不同的会话。

会话用 `moai cc` 或 `moai glm` 启动。`-l` 启动名为 `leader-<project name>` 的 leader 窗口；`-a` 启动一条通道，名为 `agent-<english name>`。没有角色的普通会话输入 `/moai leader` 或 `/moai agent` 进入角色；这两条只设定模式，不接收指令文本 — 指令以另一个会话的消息形式到达。

## 分支与 ref

| ref 或文件夹 | 角色 | 由谁移动 |
| --- | --- | --- |
| `NeXT`（本地，默认名） | 集成分支 | `moai card land`、`land-batch`、`land-queue` — 在 `enforce` 下受守护 |
| `spec/<slug>-<yyyymmdd>` | 从集成 tip 切出的工作分支，供带有 SPEC 的卡片使用（没有 SPEC 的卡片用通道自行命名的分支） | 持有该卡片预留的通道 |
| `.claude/worktrees/<name>` | 该卡片的通道工作树 | 为预留而创建，绝不被手工删除 |
| `release/v{head}.{yearweek}.{n}` | 唯一的发布分支形式，从验证过的本地 tip 推送 | 人，为了真实的发行版 |
| `main`（远程） | 发布 pull request 的 base | 集成所有者，通过合并那个 pull request |

集成分支的远程副本默认关闭。项目打开它之后，落地命令在每次落地之后推送集成分支，只做 fast-forward；分叉的远程保持原样，也不会因此阻止落地。能让落地停下的远程检查只有移动分支之前运行的落地门禁（[评审与合并](/zh/workflow/review-and-merge/)）。

## 一张卡片的路径

```mermaid
flowchart TD
    ready["Card ready<br/>criteria written in the ledger"] --> take["Take<br/>reservation, generation, lease"]
    take --> tree["Worktree<br/>own branch, own checkout"]
    tree --> impl["Implement<br/>smallest change inside the write scope"]
    impl --> verify["Verify<br/>the checks the change can break"]
    verify --> submit["Submit<br/>head and base, READY note"]
    submit -->|tier 2| audit["Independent audit<br/>verdict PASS or FAIL"]
    submit -->|tier 0 or 1| land
    audit --> land["Land<br/>NeXT moves once, card closes"]
    land --> next["Next card"]
```

1. **卡片就绪。** `moai card next` 指出一张正文和标准都已写好的卡片。
2. **领取。** `moai card take` 预留卡片 — 即**预留**（通道对卡片持有的占用，记录在台账里）— 并返回一个**世代**（该预留的版本号）。所有权是预留，由一份租约维持，绝不是本地文件或一条消息。每次写入都先过关：`moai card check <card> --generation <g> --path <path>` 必须允许该路径。
3. **工作树。** 通道在 `.claude/worktrees/<name>` 里工作，位于从集成 tip 切出的自己的分支上。
4. **实现。** 在卡片的写范围（预留允许通道修改的路径）内，做完成任务的最小改动。缺陷修复从一个因所报告原因而失败的测试开始。
5. **验证。** `moai check affected` 挑出并运行该变更可能破坏的检查；递交带着 `moai check affected --card` 的摘要，每一步都带退出码。
6. **递交。** `moai card submit` 交出两样东西：head 提交，以及它的检查所运行的 base；通道的备注以 `LANE-READY-INTEGRATION` 开头。**READY 备注**是通道的递交，需要审查时由它启动 — 不是台账状态 `ready`；备注只是通知，做决定的是台账。
7. **审查。** 对 tier 2 变更，以及弱化了测试或没有通过的卡片检查的 head，由没有写过该变更的会话读取这个确切的 head，并用 `moai card verdict` 亲自记录判定 — PASS；若行为与标准不符、数据丢失、安全问题或门禁被削弱，则为 FAIL。
8. **落地。** leader 运行 `moai card land <card> --head <40hex> --by leader`；对 2 到 8 个符合条件的 head，`moai card land-batch` 对它们的合并结果做一次检查，再让每个 head 用各自的 compare-and-swap 落地；`moai card land-queue --by leader` 从评审中的卡片里挑出符合条件的，按这种批量方式落地。其间移动过的 tip 在落地时化为一次合并（见常见问题）。
9. **下一张卡片。** 通道交回卡片，领取下一张；完成的卡片绝不被复用。

这条路径里不打开 pull request，按卡片或按通道都不。

## 发布

就 NeXT-Flow 本身而言，发行之前工作都留在本机；落地门禁和卡片检查的 `candidate/**` 分支只为检查而推送，运行结束后删除。发行时，一个人推送一个分支 — `release/v{head}.{yearweek}.{n}`，从验证过的本地 tip 做出 — 这是唯一的发布分支形式。`{head}` 是世代号 `4`（被跟踪的 `HEADVER` 文件），`{yearweek}` 是推送当天 UTC 日期的 ISO 周，四位数字，`n` 从 0 开始数那一周的发行版。

这一次推送运行发布检查：计划、Linux、macOS 和 Windows 上的检查集、同样三个平台上的发行版构建，以及一个名为 `ci` 的汇总检查。发布工作流不发布任何东西，也不上传发行版资产；它把 v3 格式的归档和它们的 `checksums.txt` 保留为工作流产物。推送标签 `moai-adk-v{head}.{yearweek}.{n}` 和发布发行版是人的步骤。

一个发布 pull request 指向 `main`。它只运行两个检查 — `audit-gate` 和 `check-guard` — 外加一个由没有写过其任何提交的会话所做的独立审查。任何指向 `main` 的 pull request 都会启动同样这两个检查，推送到集成分支在 GitHub 上不运行任何东西。除发布之外，本仓库的 GitHub Actions 还用于发布演练（`candidate/release-dry-**`）、落地门禁（`candidate/land-**`），以及 `work_flow.card_check: actions` 时通道的卡片检查（`candidate/**`，Windows、macOS 的附加运行用 `candidate/os-**`）；另外有一个在 `main` 上预热构建缓存的工作流和几个手动启动的工作流。首个 v4 发行版 v4.2650.0 已发布。

## 常见问题

**我工作时 tip 移动了。怎么办？**
工作期间，什么都不用做。从你的 base 继续推进；不要合并，也不要 rebase。到落地时，落地命令以 `stale_base` 拒绝，什么也不改；随后 `moai card land-queue` 把你的 head 合并到 tip 上 — tip 作为第一个父提交 — 并落地那次合并。如果合并冲突，负责集成的通道在自己的工作树里解决，结果经过评审后由 leader 落地。这个合并就是移动过的 tip 唯一需要的接合。

**谁可以移动集成分支？**
没有人能手工移动。只有 leader 会话调用的落地命令（`moai card land`、`land-batch`、`land-queue`）移动 `NeXT`；在默认的 `enforce` 下，守护钩子拒绝其他一切变更，包括针对它的推送或 reset。

**作者可以审查自己的变更吗？**
不可以。作者从不为自己的工作记录判定；需要审查的变更，作者、审查者和落地者是三个不同的会话。

**READY 备注和状态 `ready` 有什么区别？**
READY 备注（`LANE-READY-INTEGRATION <card> head=<40hex>`）是通道的递交信号，需要审查时由它启动。台账状态 `ready` 是表示卡片可以被领取的卡片状态。备注是通知；台账才是事实。

**下一步：** 设置一个 leader 和两条通道（`moai cc -l`，`moai cc -a` 两次），看一张卡片落地。
