---
title: SPEC 与 TDD
description: 这次变更要不要写 SPEC、SPEC 的 GEARS 形式、批准用的 digest，以及锁住 RED 测试的 TDD 锁。
sidebar:
  order: 2
source_blob: "a70fe83569246dbf3f33e20736707115bc40ef96"
---

## 这份变更要写 SPEC 吗？

**SPEC**（一份变更所实现的设计，写在 `.moai/specs/<SPEC-ID>/spec.md`）只给 **tier 2** 变更写：动了审计下限清单上的路径，或者删除、改权限、改门（变更必须通过的检查）、改 HOME 的变更。其余一切都以卡片正文和验收标准为设计，不写 SPEC。tier 2 就从 `moai spec new <slug> --title <title> --minimal` 开始。一份 SPEC 乘一条分支，`spec/<slug>-<yyyymmdd>`，只落地一次；更大的工作拆成用 `parent` 连起来的几份 SPEC。

## SPEC 的形式

`--minimal` 写出 Intent、Requirements、Acceptance、Scope、Plan 骨架；不写它，还会带上 Non-goals、Risks、Decisions。标题保持英文，正文跟随会话语言。`moai spec check <id>` 拒绝坏掉的形式，并在超过 12 条要求或 400 行时警告 — 别硬塞，把 SPEC 拆开。

- **Requirements**：`- REQ-<n>: [Where …] [While …] [When …] <主语> shall <行为>` 的 **GEARS** 形式。`moai spec check` 强制两条规则：一条 REQ 里恰好一个 `shall`；每条 `When` REQ 都带失败路径 — 一行覆盖它的 `IF <条件>, THEN <主语> shall …`，或者明写 `· failure: none — <理由>`。

![一条 GEARS 要求行的解剖：三个括号标签、主语、恰好一个 shall、两种失败路径的形状](../../../../assets/b-gears-anatomy.png)

*一条要求行，逐部分看。*

- **Acceptance**（用来判定工作的、可测试的句子）：`- AC-<n> (REQ-…): <结果>`，每条标准一个 `verify:` 命令。没人能检验的标准不会写成 met。
- **Scope**：`write:`（变更可以动的路径）、`read-only:`（可读不可动）、`forbidden:`（绝不触碰）。

## 批准 digest

能批准 SPEC 的，只有用户本人在会话里做的选择。批准记录在 front matter 里 — `approval: {by: user, at: <日期>, basis: "<那次选择>", digest: "<moai spec show 打印的 digest>"}` — 状态随之变成 `approved`。digest 覆盖要求、验收标准、`forbidden:` 条目和 `## Decisions` 的行：动了其中任何一处，`revision` 就上涨，需要新的批准。plan、risks、result 的文字不需要批准就能改。

## 从 take 到 close

`moai spec take <SPEC-ID> [--card <card>]` 创建或切换到 SPEC 分支，打印接下来的命令 — 提交 trailer、推送、draft pull request — 但在给出 `--push` 或 `--draft-pr` 之前一条也不执行。卡片流程里，通道只提交：不推送，也不开 pull request（v4 唯一的 pull request 是发布的那条，见 [Review and merge](/zh/workflow/review-and-merge/)）。`moai spec list` 和 `moai spec show <id>` 只读。落地之后，`moai spec close <SPEC-ID>` 完成 SPEC：状态 approved、工作可从 base 到达、Result 通过 `moai spec check --closure` — 每条 AC 都是 `met` 或 `withdrawn`；连同 `--card <card> --generation <n>` 一起给，还会经 `card done` 把卡片也关掉。Result 每条标准一行 — `- AC-<n>: met — <证据>` — verify 命令没跑过的标准是 `not_run`，绝不是 met。

## TDD 锁

`moai tdd red --check <命令> …`（最多 8 个）把这个头提交记录为周期的新 RED：提交带 trailer `Moai-Phase: red`，改动测试路径，且每条检查都只因 assertion 失败而失败 — 构建失败、网络失败、空选择都不算 RED。周期处于 GREEN 或 REFACTOR 时，tool-preflight 钩子拒绝对 RED 提交改过的测试和新测试文件的写入。`moai tdd green` 在当前头重放每一条记录在案的检查，全过才进入下一步。锁住的测试真必须改时，`moai tdd reopen --reason <原因>` 解锁；`moai tdd done` 结束周期；`moai tdd status` 显示阶段、记录和日志。

## plan 的准入

`moai plan-admit <project>` 把一份批准过的 plan 准入执行：读取标准输入的 typed request（`moai plan-admit . < request.json` 示例里的 request.json）和项目的 `HEAD` 提交，重新计算工作能否开始 — `ready`、`stale`（它批准或钉住的东西变了）或 `blocked`（缺它需要的东西）。什么都不写，判断每次都从输入重新算出。

## 接下来

[Cards](/zh/workflow/cards/) 把 SPEC 的验收标准带进台账，[Review and merge](/zh/workflow/review-and-merge/) 用这些标准评判一份批准且实现过的 SPEC。
