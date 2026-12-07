---
title: 评审与合并
description: 对确切 head 的独立评审、判定、落地，以及发布拉取请求。
sidebar:
  order: 6
source_blob: "e55d3788c346cb8eb40db295419a8c0288b2e229"
---

仅凭口头说法，什么都不会落地。一个变更只有经过对其确切 head 的独立评审才能落地，而作者从不评审：评审者是没有写过该变更的会话。一个变更的作者、评审者和落地者是三个不同的会话。不会按卡片或按通道发出拉取请求。唯一的拉取请求属于发布，在本页末尾。

## 评审契约

评审者对照卡片的验收标准、diff 和通道的检查结果，读取递交的确切 head 与通道检查所基于的 base，并保持只读。`moai review-package` 构建这个评审包：diff、变更的文件，以及评审指令（`REVIEW.md` 及其 include）；指令只从 base 读取，所以变更无法削弱用来评判它的规则。`moai review-check` 在发现项发布之前检查它们：每条发现都需要严重程度、head 中的 `file:line`、标题、引用的证据，以及已确认的验证。

**判定**（评审者对某个确切 head 记录下的判断）由评审者自己在自己的会话里记录：`moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`。tier 0 以上的 pass 还要给出检查结果（`--receipt-head`，以及每一步一个 `--receipt-step NAME=EXIT`）。记录为评审者的是宿主设定的会话 id；没有任何选项可以指定另一个会话，leader 也从不替评审者记录判定。评审者随后追加一条备注，首行为 `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL`。

FAIL 只用于四种情况：行为不符合标准、数据丢失、安全问题、被削弱的门禁。其他任何发现 — 过时的文档、缺失的术语解释、风格瑕疵 — 都是非阻塞行，判定为 PASS。同一张卡片的第二次 FAIL 交给 leader，而不是再评审一次。

一个 PASS 要算作独立的，它的会话不能写过该 head 的任何提交，也不能持有过该卡片的预留。tier 0 以上，它还必须来自落地者之外的会话，并引用该 head 的、每一步退出码都为 0 的检查结果。leader 可以用 `moai card assign` 为评审中的卡片指定评审者。

## 评审 tier

tier 是变更路径所要求的评审深度：

- tier 0，仅文档：评审者不带检查结果记录 PASS，不构建任何东西。只改测试的变更也是 tier 0，改了测试工具则是 tier 1；它的评审只读变更和检查结果，不运行任何东西。
- tier 1，代码：没有写过其中任何部分的会话做轻量评审。它引用通道的检查结果，而不是再运行一遍 head。
- tier 2，高风险：变更路径落在下限清单里，例如门禁、钩子、安装与更新代码、HOME 与状态处理、密钥与密钥库、`.github/`、`.claude/`、`REVIEW.md` 和 `CLAUDE.md`。没有写过其中任何部分的会话做完整评审，最多运行两个指定名称的测试模块。

READY 备注所声明的 tier 不会低于其变更路径的下限。`moai bundle check` 在落地之前判断 READY 的 head，并报告其中没有 PASS 判定恰好指向该 head 的情况（`audit_missing`）。有两个命令用来占用和释放评审槽位（某张卡片在某个 head 上使用的、位于 `.claude/worktrees/` 下的工作树）：`moai audit-prep` 把槽位切换到该 head 并构建一次，`moai audit-done` 释放干净的槽位。

## READY → 判定 → 落地

```mermaid
flowchart TD
    ready["READY 备注<br/>递交 head 与 base"] --> review["独立评审<br/>由没有写过它的会话进行"]
    review --> verdict["记录判定<br/>moai card verdict，仅四种原因可判 fail"]
    verdict --> land["落地<br/>moai card land，一次 compare-and-swap"]
    land --> tip["集成分支<br/>只移动一次，卡片关闭"]
```

## 落地

leader 对已评审的 head 只落地一次：`moai card land <card> --head <40hex> --by leader`。它用一次 compare-and-swap 移动项目的本地集成分支（在 `.moai/project.yaml` 中设定，默认 `NeXT`）：只有当分支仍指向命令上次读到的位置时才会移动；同一次调用里卡片也被关闭。对于没有针对该确切 head 的独立 PASS 的 head，它会拒绝（`no_pass`）。`--preflight` 运行到第一次写入之前的所有拒绝条件然后停下，因此不移动任何东西。

分支末端被别人移动的情况在落地时处理一次。命令回答 `stale_base`，不改动任何东西；落地者在自己的工作树里，以末端作为第一个父提交，把 head 合并到末端上，再落地这次合并。`moai card land-batch C-n=<head> … --by leader` 把两到四个已评审的 head 放在它们的联合结果上跑一次宽范围检查后落地。无法联合或单独失败的 head 会被剔除，其余的照常落地。

保护钩子（git 的 `reference-transaction` 钩子，以 `moai card guard` 运行）会拒绝对集成分支的其他一切改动，所以没有人能手动、用重置或用推送去移动它。远程检查不会阻止落地。

## 身份 trailer

每个提交都带有身份 trailer：变更有 SPEC 时是 `Moai-Spec: <SPEC-ID>`，以及 `Moai-Session: <session>:<worktree key>`。它们从不手写：`moai trailers --spec <SPEC-ID>` 为正在写的提交打印它们（没有 SPEC 的卡片用 `--no-spec`，只打印 `Moai-Session` 一行），`moai trailer-check <base>..HEAD` 在请求评审之前报告 trailer 缺失或格式错误的提交。

## 发布拉取请求

只有真正的发布才会触达 GitHub。由人推送一个分支 `release/v{head}.{yearweek}.{n}`，它由经过验证的本地末端创建；这是发布分支唯一的形式，标签是 `moai-adk-v{head}.{yearweek}.{n}`。这一次推送就是唯一的一次 CI 运行：计划、Linux、macOS 和 Windows 上的检查集、同样三个平台上的发布构建，以及一个名为 `ci` 的汇总检查。发布工作流不发布任何东西，也不上传发布资产；它只把 v3 格式的归档和 `checksums.txt` 留作工作流产物。推送标签和发布版本是人的步骤。推送到集成分支不会在 GitHub 上运行任何东西。

一个发布拉取请求指向 `v4`。它只启动两个检查，不运行测试：

- `audit-gate` 运行 `moai audit-gate`，根据拉取请求上的判定评论输出 `pass`、`fail` 或 `missing`。对 tier 1 和 2，它需要针对确切 head 的 PASS，且该 PASS 来自不是其提交的 `Moai-Session:` 作者的评审者。只有当 `audit-gate` 在同一 head 上成功，且判定所指的会话没有写过该拉取请求的任何提交时，才会发布 `moai/audit` 提交状态。运行之后才发布的判定不会触发新的运行：重新运行该作业。
- `check-guard` 防止拉取请求削弱用来评判它的检查：改动受保护检查路径的变更，只有在正文恰好声明 `audit-tier: 2` 时才能通过。

`ci` 检查来自推送的那次运行，挂在发布拉取请求的 head 上。该 head 上没有 `ci` 检查时，CI 为 `not_run`，而不是通过。

发布拉取请求的独立评审由没有写过其任何提交的会话进行；没有来自独立上下文的判定，状态就是 `blocked`。以下命令对此有帮助：

- `moai audit-claim` 预留对某个拉取请求 head 的评审（标准输入的类型化 JSON）；它拒绝过期的 head 或作者会话。
- `moai audit-verdict-line` 为被评审的 head 打印判定的首行，并在打印前重新读取拉取请求的 head。
- `moai release-audit-summary` 把发布范围内已落地卡片的判定汇总成 `audit-gate` 读取的那一条评论。默认只打印、不写任何东西；`--post` 带着权限引用只发送一次。

发布拉取请求由集成负责人而不是作者合并，只有当其当前 head 有成功的 `ci`，并有引用该次运行的非作者 PASS，且无冲突时才合并。更新的推送需要自己的 CI 和增量评审。发布版本需要用户的选择。

## 接下来

[卡片](/zh/workflow/cards/)有提交与落地在台账一侧的内容，[检查](/zh/workflow/verify/)是评审者读取的检查结果。GitHub 命令列在 [GitHub](/zh/reference/github/) 页。
