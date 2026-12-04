---
title: SPEC 与 TDD
description: 写一份 SPEC，让它在 digest 上获得批准，并在工作期间保持 RED 测试锁定。
sidebar:
  order: 2
source_blob: "c2f3ac1f5b1afb1a19016b156c2c9bf74d79db90"
---

一份 **SPEC**（一张卡片所实现的设计，写在 `.moai/specs/<SPEC-ID>/spec.md`）是 MoAI 把设计放在风险所在之处的方式：只有 **tier 2** 变更才写 SPEC — 即变更路径属于审计的下限清单，或变更会删除、改变权限、改变门禁或 HOME。其他所有变更以卡片的正文和验收标准为设计，不写 SPEC。一份 SPEC 配一个分支 `spec/<slug>-<yyyymmdd>`，只落地一次 — 一次**落地**（landing，把一个完成且已审计的变更用命令并入集成分支）；更大的工作拆成多份用 `parent` 链接的 SPEC。

## SPEC 的格式

`moai spec new <slug> --title <title> --minimal` 写出骨架 — Intent、Requirements、Acceptance、Scope 和 Plan。不带 `--minimal` 时还会加上 Non-goals、Risks 和 Decisions（Non-goals 或 Risks 一旦出现，两者都必须有）。标题保持英文；正文跟随对话语言。`moai spec check <id>` 拒绝格式损坏的 SPEC，并在超过 12 条需求或 400 行时发出警告 — 解决办法是拆分 SPEC，而不是硬塞。

- **Requirements**，每行一条：`- REQ-<n>: <sentence>`。采用 **GEARS** 形式 — `[Where …] [While …] [When …] <subject> shall <behavior>`。`moai spec check` 强制两条规则：每条需求恰好一个 `shall`（第二个行为放到单独的 REQ 行），且每条 `When` 需求都带失败路径 — 一条链接到它所覆盖需求的 `IF <condition>, THEN <subject> shall …` 行，或一条明确的 `· failure: none — <reason>`。

![GEARS 需求一行的解剖：三个标签、主语、一个 shall、失败路径的两种形式](../../../../assets/b-gears-anatomy.png)

*把一行需求按部分拆开的图。*
- **Acceptance** — 验收标准（评判工作的可检验句子）：`- AC-<n> (REQ-…): <result>`，每条标准配一条 `verify:` 命令。没有人能检查的标准不会写成已满足。
- **Scope**：`write:`（卡片可以修改的路径）、`read-only:`（可以读但不许碰的）、`forbidden:`（完全不许碰的）。项目 profile 的共享文件绝不列为 forbidden — 卡片只通过行租约（对文件具体行的短期租约）写它。

## 批准 digest

草稿没有批准，除了用户自己在会话中的选择，没有任何东西能批准一份 SPEC。Interview 段落载有这些选择：问了什么、答了什么。批准记录在 frontmatter（文件顶部的 `---` 元数据块）中 — `approval: {by: user, at: <date>, basis: "<the selection>", digest: "<the digest moai spec show prints>"}` — 状态随之变为 `approved`。digest 覆盖需求、验收标准、`forbidden:` 条目和 `## Decisions` 的内容：这些是后续编辑不得悄悄改动的东西。改动 digest 覆盖的任何内容都会提升 `revision` 并需要一次新的批准；plan、risks、result 和 interview 文本无需批准即可修改。

```mermaid
flowchart TD
    draft["moai spec new<br/>骨架段落"] --> check["moai spec check<br/>点名格式错误"]
    check --> intv["Interview<br/>选择，有问有答"]
    intv --> appr["在 digest 上批准<br/>用户在会话中选择"]
    appr --> impl["在 spec/slug-date 上实现<br/>tdd red 锁定 RED 测试"]
    impl --> res["Result<br/>每条标准一行 AC-n met"]
```

## 在 SPEC 上工作

`moai spec take <SPEC-ID> [--card <card>]` 开始这项工作：它创建或切换到 SPEC 的分支，并打印提交 trailer（提交消息中的身份行）、推送和草稿 pull request 命令（只有 `--push` 和 `--draft-pr` 会真的执行其中任何一个）。`moai spec list` 和 `moai spec show <id>` 只读 — 它们只会读 `verify:` 命令，从不运行。合并之后，`moai spec close <SPEC-ID> [--card <card> --generation <n>]` 完成 SPEC：只有已批准、其工作可从 base 到达、且 Result 通过 `--closure` 的 SPEC 才会得到 `completed` 状态。Result 为每条标准载有一行 — `- AC-<n>: met — <evidence>` — 而 verify 命令没有运行过的标准是 `not_run`，绝不是 met。

## TDD 锁

`moai tdd` 记录在 GREEN 期间锁定 RED 测试的 TDD 循环。`moai tdd red --check <command> …` 把 head 提交记录为一个新循环的 RED：该提交带着 `Moai-Phase: red` trailer，改动测试路径，且每行 `--check` 都在那个 head 上运行，只能以断言失败的方式失败（构建失败、网络失败或空选择都不是 RED）。从那一刻起 — 循环处于 GREEN 或 REFACTOR 期间 — tool-preflight 钩子拒绝写入 RED 提交改过的测试和新的测试文件。`moai tdd green` 在当前 head 重放每条记录过的 RED 检查；全部通过后循环才能继续。`moai tdd reopen --reason <why>` 在被锁测试确实必须改动时结束锁定，`moai tdd done` 结束循环，`moai tdd status` 显示阶段、记录和日志。

## 准入 plan，归档其余

`moai plan-admit` 把一份 plan 准入一次运行：它从 SPEC、任务和批准出发重新计算这项工作是否可以开始 — `ready`、`stale`（它获批或锁定时所依据的东西变了）或 `blocked`（它需要的东西缺失）。什么都不存储；这个决策每次都从输入重新计算。

旧 SPEC 离开工作树但仍可检索，走同样的 plan → apply 路子：`moai archive-plan` 预览哪些 SPEC 可以归档，`moai archive-apply` 归档预览的那些，`moai archive-restore` 恢复一份已归档的 SPEC，`moai archive-search` 检索归档。

## 接下来该看哪里

[卡片](/zh/workflow/cards/)把 SPEC 的验收标准带进台账，[评审与合并](/zh/workflow/review-and-merge/)则是已批准、已实现的 SPEC 对照这些标准接受评判的地方。
