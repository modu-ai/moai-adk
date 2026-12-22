---
title: 面向 Claude Code 的智能体开发套件 (Agentic Development Kit)
description: "用 Rust 编写的开源智能体开发套件(Agentic Development Kit)。在 Claude Code 内以一条 SPEC 驱动的工作流从计划走到落地，由另一个会话独立做代码审查，每个变更使用独立的 git worktree。"
sidebar:
  order: 1
hero:
  tagline: 从计划到落地的一条工作流，每一步都带有记录在案的证据。
  actions:
    - text: 安装
      link: /zh/start/install/
    - text: 工作原理
      link: /zh/concepts/how-it-works/
      variant: secondary
source_blob: "10e322f47a9628bb1ab54c49ba3ac2b8c7d6db86"
---

![MoAI-ADK（Agentic Development Kit）：日落时分海岸边摩艾石像的像素画](../../../assets/moai-adk-og.jpg)

MoAI-ADK 通过一个共享的 `moai` 技能，在 Claude Code 内部把 **计划 → 实现 → 真实验证 → 独立审查（高风险变更） → 落地** 作为一条工作流来运行 — 名字来自 모두의AI，"所有人的 AI"。多个会话并行工作，每个变更仍然只落地一次（NeXT-Flow：**Work in parallel. Land once.**）。每一步都留下记录在案的证据：运行过的命令、它的输出、它的退出码。

## 你能得到什么

- **每个请求一条工作流。** 用自己的话输入 `/moai <request>`；MoAI 挑出匹配的路由并运行它。
- **一份本地工作台账。** 每个变更都是一张带验收标准的卡片，卡片的状态在会话之间不会丢失。
- **每个变更一个工作树。** 变更之间绝不互相覆盖，高风险变更要由没有写过它的会话审查通过才能落地。

## 试一试

1. 拿到二进制文件：运行安装脚本 — 在 macOS/Linux 上用 `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`，在 Windows PowerShell 中用 `irm https://adk.mo.ai.kr/install.ps1 | iex`。详情和选项见[安装](/zh/start/install/)页面。
2. 运行 `moai update` — 它把 `moai` 技能和基础代理安装进你的 Claude Code。
3. 在项目文件夹里运行 `moai cc` 来启动一个会话。
4. 输入 `/moai project` 来设置项目。
5. 输入 `/moai <request>` — 你的第一个请求，用自己的话写。

## 它靠什么守住底线

每个变更都会得到一张由验收标准评判它的卡片，每个阶段都以记录在案的证据收尾，高风险变更在落地之前由没有写过它的会话审查确切的那个修订版，一次落地把它并入集成分支 — 仅凭一句话，什么都不会合并。

## 适合谁

用 Claude Code — 或通过同一个启动器用 z.ai GLM — 构建软件、并希望每个变更都带有记录在案的验证、高风险变更再经过独立审查的开发者和团队。如果你使用 z.ai GLM，设置在[密钥与模型](/zh/setup/keys-and-models/)。

## 单人与团队

NeXT-Flow 是一名开发者用于隔离的并行代理会话的流程，团队在它之上协作。

| 层 | 工作 | 共享内容 |
| --- | --- | --- |
| 个人：NeXT-Flow | 卡片、工作树、落地到本地集成分支 | 不共享卡片台账 |
| 团队：GitHub Flow 或 git-flow | 从该分支向 `main` 发起 pull request、人工审查、合并 | SPEC、代码、pull request 审查 |

卡片台账不共享。使用 git-flow 的团队向自己的集成分支发起 pull request，发起它需要默认关闭的 `remote_copy` 设置。见 [Agentic Git Flow](/zh/concepts/agentic-git-flow/)。

## 接下来去哪

- [安装](/zh/start/install/) — 把 `moai` 二进制文件装到这台机器上并确认安装。
- [工作原理](/zh/concepts/how-it-works/) — `/moai` 的路由、基础代理，以及卡片、SPEC 和证据如何衔接。
- [Agentic Git Flow](/zh/concepts/agentic-git-flow/) — "Work in parallel. Land once." 背后的分支、工作树、落地与发行版。
