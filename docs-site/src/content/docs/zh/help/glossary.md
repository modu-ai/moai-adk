---
title: 术语表
description: MoAI 的词汇表，每个一至两行 — 台账词汇、流程词汇，以及文档站点自身构建所用的工具。
sidebar:
  order: 3
source_blob: "95bff4c8775972ef264bac4a524cf0980d700574"
---

下面每个术语都按本指南各页面的用法给出解释，每条都链接到深入讲解它的页面。工作流词汇连同解释首次出现在[工作原理](/zh/concepts/how-it-works/)和[Agentic Git Flow](/zh/concepts/agentic-git-flow/)中。

- **auditor** — 没有写过某个变更的会话；它读取递交的确切修订版，对照卡片的验收标准评判，并亲自记录判定。作者从不评审自己的变更。（[评审与合并](/zh/workflow/review-and-merge/)）
- **bundle** — `moai bundle` 命令从 READY head 组装的 NeXT-Flow bundle：它列出这些 head、评判它们，并把它们合并进一个分支；它的任何动作都不会推送或开 pull request。代码一侧另有一个同名的词：**context bundle**，带摘要的文件范围，证明读者看过什么。（[评审与合并](/zh/workflow/review-and-merge/)、[代码索引与搜索](/zh/setup/code-map/)）
- **card** — 项目台账中的一个工作单元；它的正文、验收标准、备注和预留就是它的状态，只有落地会关闭它。（[卡片](/zh/workflow/cards/)）
- **compare-and-swap (CAS)** — 只有当分支仍指向命令上次看到的位置时才移动分支；这是落地移动集成分支的唯一方式，因此移动过的 tip 绝不会被覆盖。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)）
- **criterion** — 评判一次验收的、可检验的句子；只有带着证据、通过命令才能标记为已满足，绝不凭文档或另一个代理的口头说法。（[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)）
- **evidence** — 运行过的命令及其输出和退出码，记录在下一位读者能找到的地方；只有当检查的命令运行过、输出被看到时，检查才算通过。（[工作原理](/zh/concepts/how-it-works/)）
- **Expressive Code** — 本文档站点的代码块渲染器；它的一个插件把每个代码栅栏变成 macOS 终端窗口。（[文档](/zh/workflow/docs/)）
- **generation** — 卡片预留所返回的版本号；卡片上的每次写入都要带着它通过门禁。同一个词在代码一侧是另一个意思：索引 generation，即代码地图的一份不可变快照。（[卡片](/zh/workflow/cards/)、[代码索引与搜索](/zh/setup/code-map/)）
- **guard** — 拒绝对集成分支做未经宣告的变更的检查：git 钩子在每次写分支时运行 `moai card guard`。默认的 `enforce` 下拒绝；项目可以用 `moai card guard-mode` 启用 `warn` 或 `allow`。削弱门禁是判定可能 FAIL 的四种原因之一。（[守卫模式](/zh/setup/host-settings/)、[Agentic Git Flow](/zh/concepts/agentic-git-flow/)、[评审与合并](/zh/workflow/review-and-merge/)）
- **HeadVer build** — 开发版本 `{head}.{yearweek}.{serial}-dev+{build}`：一个手工数字（本世代是 `4`）、构建所在的 ISO 周、该周的下一个发行版编号（`{serial}`，尚无则为 0），以及一个只增不减的构建计数器。同一周的发行版是 `{head}.{yearweek}.{n}`，`{n}` 从 `.0` 开始。`moai build-number` 分配下一个号码。（[安装](/zh/start/install/)）
- **heavy slot** — 重型命令在其中运行的全机范围槽位；所有会话合计同时能跑几个，由机器的自动上限决定，最上面的槽位保留给落地检查。（[检查](/zh/workflow/verify/)）
- **HOLD** — 等待只有用户才能做的决策而停下的状态；作为 `LANE-BLOCKED kind=decision` 备注记录在卡片上，写明决策、候选项和默认项。（[Leader 与通道会话](/zh/workflow/team/)）
- **integration branch (NeXT)** — 所有完成的变更加入的唯一本地分支；名称由项目在 `.moai/project.yaml` 中设定，默认是 **NeXT**：New · engineering · eXperience · Together — 人和代理并肩构建同一个产品。在默认的 `enforce` 下只由落地命令移动。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)）
- **landing** — 用命令把一个完成且已评审的变更并入集成分支：一次 compare-and-swap，卡片在同一次调用中关闭。“并行工作。落地一次。”（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)）
- **landing batch** — 由 `moai card land-batch` 一起落地的 2 到 4 个已评审的 head：对它们的合并结果跑一次宽范围检查，每个 head 各做一次 compare-and-swap，单独失败的 head 被剔除，其余照常落地。（[评审与合并](/zh/workflow/review-and-merge/)）
- **lane** — 在自己的工作树里一次处理一张卡片的会话，名为 `agent-<english name>`。（[Leader 与通道会话](/zh/workflow/team/)）
- **leader** — 项目登记在案的协调窗口，会话名 `leader-<project name>`；它监督各条通道、传达决策、落地已评审的 head。（[Leader 与通道会话](/zh/workflow/team/)）
- **lease** — 卡片预留持续期间的限时持有；它可能过期，所以在长时间等待之前要续期。（[卡片](/zh/workflow/cards/)）
- **ledger** — 项目本地的卡片记录，由 `moai card` 命令读写 — 即工作台账。GitHub 承载发布、CI 和发布门禁，它不是台账。（[卡片](/zh/workflow/cards/)）
- **line lease** — 共享文件具体行的短期租约，`moai card line-lease`；卡片写自己范围里放不进去的文件就靠它，写完立即归还。（[项目设置](/zh/workflow/project-setup/)）
- **Pele** — 本文档站点绘制 Mermaid 栅栏所用的图表工具：一个在页面加载时于浏览器中运行的 Mermaid 到 SVG 渲染器，因此图表跟随明暗主题，无需构建期文件。（[文档](/zh/workflow/docs/)）
- **READY note** — 通道的递交信号，首行 `LANE-READY-INTEGRATION <card> head=<40hex>`；它启动独立评审，是通知而不是台账状态 `ready`。（[卡片](/zh/workflow/cards/)）
- **receipt** — 一个步骤写下的、它实际所做之事的记录：检查运行是每条命令连同退出码，apply 是每个被移动或发布的文件。revert 和评审读的是这份记录，不凭记忆。（[检查](/zh/workflow/verify/)、[Claude Code 与 git 设置](/zh/setup/host-settings/)）
- **release branch** — 发布所用的唯一分支形式 `release/v{head}.{yearweek}.{n}`，由人从验证过的本地 tip 建出。它的推送是 CI 运行的唯一时机，pull request 只有一个发往 `v4` 的发布 pull request，不按卡片开。（[GitHub](/zh/reference/github/)）
- **shared file** — 不止一张卡片可能需要写的文件，在项目 profile 中点名；卡片从不把它放进自己的范围，只通过行租约写它。（[项目设置](/zh/workflow/project-setup/)）
- **SPEC** — 一张卡片所实现的设计，写在 `.moai/specs/<SPEC-ID>/spec.md`，每条验收标准配一条 verify 命令；为高风险变更（tier 2）而写，不是每张卡片都写。（[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)）
- **staleness (blob-based)** — 译文对照英文原文如何判定最新或过时：按内容的 git blob id，不按时间。一次内容变更会让所有译文同时过时；不改变内容的触碰不会让任何译文过时。（[文档](/zh/workflow/docs/)）
- **tier 2** — 变更触及评审下限清单（floor list）中的路径，或会删除、改变权限、门禁或 HOME 的变更所属的风险等级：需要用户批准的 SPEC 和完整评审。（[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)）
- **trailer** — 提交消息中的身份行（`Moai-Spec`、`Moai-Session`），由 `moai trailers` 打印、由 `moai trailer-check` 检查，从不用手工输入。（[评审与合并](/zh/workflow/review-and-merge/)）
- **verdict** — 评审方对某个修订版记录的判断：pass，或 fail — fail 仅限四种原因：行为不符合标准、数据丢失、安全问题、被削弱的门禁。（[评审与合并](/zh/workflow/review-and-merge/)）
- **worktree** — git 保存在主检出旁边的另一份检出；每个变更都在项目 `.claude/worktrees/` 下属于自己的工作树中准备。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)、[工作树](/zh/setup/worktrees/)）
- **write scope** — 卡片预留允许其会话修改的路径；会话写入之前，`moai card check` 会对照它给每次写入把关。（[卡片](/zh/workflow/cards/)）
