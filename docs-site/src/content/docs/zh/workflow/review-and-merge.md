---
title: 评审与合并
description: 独立审计、判定，以及一个 head 在落地前要通过的门禁。
sidebar:
  order: 6
source_blob: "71f9b1b72848ef52d3a18d95991f4be7a27960bb"
---

仅凭口头说法，不会合并任何东西。一个变更只有经过独立审计才能落地 — 而作者从不审计：审计者是没有写过该变更的会话。一个变更的作者、审计者和落地者是三个不同的会话。

## 审计契约

审计者对照卡片的验收标准、diff 和通道的检查回执，读取递交的确切 head。**判定**（审计者对修订版记录下的判断）由审计者自己、从自己的会话记录：`moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`。FAIL 只用于四种情况：行为不符合标准、数据丢失、安全问题、被削弱的门禁。其他任何发现 — 过时的文档、缺失的术语解释、风格瑕疵 — 都是非阻塞行，判定为 PASS。`moai audit-verdict-line` 为被审计的 head 打印判定的首行，让卡片上的备注在每个地方都以同样的方式开头。

## 构建与预留评审

`moai review-package` 为一次审计构建评审包 — 审计者要读的那捆材料；`moai review-check` 在评审发现发布之前检查它们。在 pull request 一侧，`moai audit-claim` 预留一个 pull request head 的审计，`moai audit-clone-plan` 预览一个独立审计克隆（plan → apply 的形状：先预览，应用之前什么都不写），而 `moai audit-slot`、`moai audit-prep` 和 `moai audit-done` 在一个 head 上运行卡片的审计槽位 — 准备、只构建一次、完成后释放。

## 审计门禁

`moai audit-gate` 判定一个 PR head 是否具备其 **tier**（变更路径所要求的审计深度 — 小改动用轻量审计，权限或 HOME 文件这类路径用完整审计）所需的审计。`moai/audit` 提交状态只有当 `audit-gate` CI 运行在同一 head 上成功、且判定点名的通道没有写过该 pull request 的任何提交时，才会发布到该 head 上。两个命令用比较代替重跑：`moai audit-delta` 把双父合并与一次重放做比较，`moai audit-reduce` 对候选运行一次独立审计。

## 发布摘要与自审

`moai release-audit-summary` 把一个发布范围的判定汇总成一条 pull request 评论。发布 PR 的正文带一个 `## Self-Audit` 段落 — 每条命令连同其退出码，每个未运行的项目连同其理由 — 在 PR 发出之前，`moai pr-self-audit-check --file BODY.md` 检查这个段落。

## 身份 trailer

每个提交都带身份 trailer：`Moai-Spec: <SPEC-ID>` 和 `Moai-Session: <session>:<worktree key>`。它们从不手工输入：`moai trailers --spec <SPEC-ID>` 为正在写的提交打印它们，在请求审计之前，`moai trailer-check <base>..HEAD` 报告缺失或格式错误的 trailer 的提交。

## bundle 与 leader 合并门禁

`moai bundle` 从 READY head（卡片 READY 备注递交的那些 head）组装 NeXT-Flow bundle。leader 合并门禁是一个命令家族：`moai gate-check` 检查门禁的每条规则；`moai gate-merge` 在门禁通过时合并一个 pull request；`moai gate-loop` 运行一轮 leader 合并循环；`moai gate-schedule-plan` 预览 gate-loop 的调度器条目，`moai gate-schedule-apply` 写入预览的条目；`moai gate-ci-superseded` 判断一个被取消的 CI push 运行是否已被更晚的运行取代；`moai gate-candidate-summary` 依据 needs 记录评判候选运行。

## READY → 判定 → 落地

```mermaid
flowchart TD
    ready["READY 备注<br/>head 与 base 已递交"] --> audit["独立审计<br/>由没写过它的会话进行"]
    audit --> verdict["记录判定<br/>pass；fail 仅限四种原因"]
    verdict --> land["落地<br/>一次 compare-and-swap"]
    land --> tip["集成分支 NeXT<br/>移动一次，卡片关闭"]
```

落地本身是[卡片](/zh/workflow/cards/)页面的最后一步：`moai card land <card> --head <40hex> --by leader` 通过一次 compare-and-swap 移动集成分支（只有当分支仍指向该命令上次看到的位置时才移动），并在同一次调用中关闭卡片。移动过的 tip 在落地时应对一次 — 落地者在自己的一棵工作树里把 head 合并到 tip 上，并落地这个合并。
