---
title: 术语表
description: MoAI 的词汇表，每个一至两行 — 台账词汇、流程词汇，以及文档站点自身构建所用的工具。
sidebar:
  order: 3
source_blob: "81f3c291b20f281c72aa8e27d6dd690d92dd7694"
---

下面每个术语都按本指南各页面的用法给出解释，每条都链接到深入讲解它的页面。工作流词汇连同解释首次出现在[工作原理](/zh/concepts/how-it-works/)和[Agentic Git Flow](/zh/concepts/agentic-git-flow/)中。

- **auditor** — 没有写过某个变更的会话；它读取递交的确切修订版，对照卡片的验收标准评判，并亲自记录判定。作者从不审计。（[评审与合并](/zh/workflow/review-and-merge/)）
- **bundle** — `moai bundle` 命令从 READY head 组装的 NeXT-Flow bundle：一轮落地考虑的已递交 head 集合。代码一侧是另一个词：**context bundle**，带 digest 的文件范围，证明读者看过什么。（[评审与合并](/zh/workflow/review-and-merge/)、[代码索引与搜索](/zh/setup/code-map/)）
- **card** — 项目台账中的一个工作单元；它的正文、验收标准、备注和预留就是它的状态，只有落地会关闭它。（[卡片](/zh/workflow/cards/)）
- **compare-and-swap (CAS)** — 只有当分支仍指向命令上次看到的位置时才移动分支；这是落地移动集成分支的唯一方式，因此移动过的 tip 绝不会被覆盖。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)）
- **criterion** — 评判一条验收的可检验句子；只有带着证据、通过命令才能标记为已满足，绝不由文档或另一个代理的口头说法。（[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)）
- **evidence** — 运行过的命令及其输出和退出码，记录在下一位读者能找到的地方；只有当检查的命令运行过、输出被看到时，检查才算通过。（[工作原理](/zh/concepts/how-it-works/)）
- **Expressive Code** — 本文档站点的代码块渲染器；它的一个插件把每个代码栅栏变成 macOS 终端窗口。（[文档](/zh/workflow/docs/)）
- **generation** — 卡片预留所回答的版本号；卡片上的每次写入都带它过门禁。同一个词在代码一侧是另一个意思：索引 generation，代码地图的一份不可变快照。（[卡片](/zh/workflow/cards/)、[代码索引与搜索](/zh/setup/code-map/)）
- **guard** — 拒绝集成分支未宣告变更的检查：git 钩子在每次分支写入时运行 `moai card guard`。削弱 guard 是判定可能 FAIL 的四种原因之一。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)、[评审与合并](/zh/workflow/review-and-merge/)）
- **HeadVer build** — 开发版本 `{head}.{yearweek}.{build}`：一个手工数字、构建的 ISO 周，和一个只增不减的构建计数器。`moai build-number` 分配下一个号码。（[安装](/zh/start/install/)）
- **heavy slot** — 一把全机范围的锁，让机器上所有会话同一时间只跑一个重型作业；重型命令在其中运行。（[检查](/zh/workflow/verify/)）
- **HOLD** — 等待只有用户才能做的决策的停止状态；作为 `LANE-BLOCKED kind=decision` 备注记录在卡片上，写明决策、候选项和默认项。（[Leader 与通道会话](/zh/workflow/team/)）
- **integration branch (NeXT)** — 所有完成的变更加入的唯一分支。名为 **NeXT**：New · engineering · eXperience · Together — 人和代理并肩构建同一个产品。只由落地命令移动。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)）
- **landing** — 用命令把一个完成且已审计的变更加入集成分支：一次 compare-and-swap，卡片在同一次调用中关闭。“并行工作。落地一次。”（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)）
- **landing engine** — `moai card land` 命令本身，计为一个角色：一个变更的作者、审计者和落地者是三个不同的会话。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)）
- **lane** — 在自己的工作树里一次处理一张卡片的会话，名为 `agent-<english name>`。（[Leader 与通道会话](/zh/workflow/team/)）
- **leader** — 项目登记在案的协调窗口，会话 `leader-<project name>`；它监督各条通道、传达决策、落地已审计的 head。（[Leader 与通道会话](/zh/workflow/team/)）
- **lease** — 卡片预留运行其上的限时持有；它可能过期，并在长时间等待前续期。（[卡片](/zh/workflow/cards/)）
- **ledger** — 项目本地的卡片记录，由 `moai card` 命令读写 — 即工作台账。GitHub 承载发布、CI 和发布门禁；它不是工作台账。（[卡片](/zh/workflow/cards/)）
- **line lease** — 共享文件具体行的短期租约，`moai card line-lease`；卡片写一个范围可能不持有的文件就靠它，租约用完立即归还。（[项目设置](/zh/workflow/project-setup/)）
- **Pele** — 本文档站点绘制 Mermaid 栅栏所用的图表工具：一个在页面加载时于浏览器中运行的 Mermaid 到 SVG 渲染器，因此图表跟随明暗主题，无需构建期文件。（[文档](/zh/workflow/docs/)）
- **READY note** — 通道的递交信号，首行 `LANE-READY-INTEGRATION <card> head=<40hex>`；它启动独立评审，是通知而不是台账状态 `ready`。（[卡片](/zh/workflow/cards/)）
- **receipt** — 一个步骤写下的实际所做记录：检查运行是每条命令连同退出码，apply 是每个移动或写入的文件。revert 和审计读回执，从不凭记忆。（[检查](/zh/workflow/verify/)、[Claude Code 与 git 设置](/zh/setup/host-settings/)）
- **shared file** — 不止一张卡片可能需要写的文件，在项目 profile 中点名；卡片从不把它放进自己的范围，只通过行租约写它。（[项目设置](/zh/workflow/project-setup/)）
- **SPEC** — 一张卡片所实现的设计，写在 `.moai/specs/<SPEC-ID>/spec.md`，每条验收标准配一条验证命令；为高风险变更（tier 2）而写，不是每张卡片都写。（[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)）
- **staleness (blob-based)** — 译文对照英文原文如何判定最新或过时：按内容的 git blob id，不按时间。一次内容变更立刻让所有译文过时；不改变内容的触碰什么也不过时。（[文档](/zh/workflow/docs/)）
- **trailer** — 提交消息中的身份行（`Moai-Spec`、`Moai-Session`），由 `moai trailers` 打印、由 `moai trailer-check` 检查，从不用手工输入。（[评审与合并](/zh/workflow/review-and-merge/)）
- **verdict** — 审计者对修订版记录的判断：pass，或 fail — fail 仅限四种原因：行为不符合标准、数据丢失、安全问题、被削弱的 guard。（[评审与合并](/zh/workflow/review-and-merge/)）
- **worktree** — git 保存在主检出旁边的一份独立检出；每个变更都在项目 `.claude/worktrees/` 下自己的工作树中准备。（[Agentic Git Flow](/zh/concepts/agentic-git-flow/)、[工作树](/zh/setup/worktrees/)）
- **write scope** — 卡片预留允许其会话修改的路径；会话写入之前，`moai card check` 对照它把每次写入过一遍门禁。（[卡片](/zh/workflow/cards/)）
