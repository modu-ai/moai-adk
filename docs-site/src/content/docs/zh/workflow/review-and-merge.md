---
title: 评审与合并
description: READY 笔记之后发生的事 — 对确切头部的独立评审、判定、落地，以及唯一的发布 pull request。
sidebar:
  order: 6
source_blob: "e282b0b9d03501e99236d62fdc170b7dfc230dab"
---

没有任何东西因为一句话就落地。通道提交 tier 2 变更之后，会发生三件事，每一件都出自和上一件不同的会话（tier 0 或 1 的变更可以直接进入第三步，见下面的“评审层级”）：

1. **对确切头部的独立评审** — 由没写过这份变更的会话做；作者绝不评审自己；需要评审的变更，作者、评审者和落地者是三个不同的会话。没有按卡片开的 pull request：唯一的 pull request 是发布的那个（见下）。
2. **判定** — 由评审者自己用 `moai card verdict` 记录。
3. **落地** — `moai card land <card> --head <40hex> --by leader`，把集成分支移动一次并关闭卡片。

## 评审契约与判定

评审者把提交的那个确切头部，对照检查运行时的 base、验收标准、diff 和通道的检查结果来读 — 只读。`moai review-package` 打包这些材料：diff、改动的文件、评审须知（`REVIEW.md` 及其 include），全部只从 base 读，让变更无法削弱评判自己的规则。`moai review-check` 在发现被贴出之前检查它们：每一条都要有严重度、头部内的 `file:line`、标题、引用的证据和已确认的验证。

判定由评审者从自己的会话记录：`moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<一行>"`，tier 0 以上的 pass 还要附 `--receipt-head` 和每步一条的 `--receipt-step NAME=EXIT`。评审者的会话 id 由宿主决定，没有任何选项能指定别的值，leader 也不能替评审者记录判定。评审者随后补一条笔记，首行是 `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL`。

FAIL 只有四种：行为不符合标准、数据丢失、安全问题、被削弱的门禁。其余发现（缺少测试证据、SPEC 或文档不一致、措辞、注释、语言）都是不阻塞的一行，判定是 PASS。同一张卡片的第二次 FAIL 去找 leader，不是再评审一遍。PASS 要算独立，其会话必须没写过该头部的任何提交、也从未持有过这张卡片的预留；tier 0 以上还必须出自落地者以外的会话，并引用该头部那份每一步都退出 0 的检查结果。`moai card assign` 让 leader 为评审中的卡片指定评审者。

## 评审层级

只有 tier 2 必须经过评审才能落地：tier 0 或 1 的头凭通过的卡片检查和未发现测试被弱化的扫描落地。这样的头如果仍然评审，或因此被留下待评审，评审深度如下。

- **Tier 0**：仅文档 — 只改测试的变更也是 tier 0 — 两者都不构建任何东西；评审者不引用检查结果，直接记录 PASS。
- **Tier 1，代码**：没写过它的会话做轻量评审，引用通道的检查结果，而不是把头部再跑一遍。
- **Tier 2，高风险**：动了下限清单路径的变更 — 门禁、钩子、install 和 update 代码、HOME 与状态处理、机密与密钥、`.github/`、`.claude/`、`REVIEW.md`、`CLAUDE.md` — 接受完整评审，最多运行两个点名的测试模块。

READY 笔记声明的层级，不会低于其变更路径的下限。`moai bundle check` 在落地前评判 READY 头，报告没有以那个确切头部命名的 PASS 判定的头（`audit_missing`）。`moai audit-prep` 为停在某个头上的卡片占用一个评审工作树并构建一次；`moai audit-done` 释放干净的 slot。

如果只有一个会话在工作、也没有登记 leader，这个会话可以把 tier 0 或 1 卡片的评审交给它的代理团队成员：`moai card review-brief <card>` 打印给成员的指令和启动它要用的值，成员以自己的会话记录判定。需要开启 Claude Code 的代理团队（`CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`，`moai` 不会替你设置）。tier 2 卡片会被拒绝：这时启动一个 leader 和一条评审通道。

## 落地

`moai card land <card> --head <40hex> --by leader` 以一次 compare-and-swap 移动项目的本地集成分支（在 `.moai/project.yaml` 里设定，默认 `NeXT`）— 只有分支仍指向命令上次读取的位置时它才会移动 — 并在同一次调用里关闭卡片。tier 2 的头需要针对这个确切头部的独立 PASS；还没有判定的 tier 0 或 1 的头，凭自己通过的卡片检查和未发现测试被弱化的扫描就能落地。其他情况一律拒绝（`no_pass`、`receipt_missing` 或 `weakened_test`）。`--preflight` 把所有拒绝跑到第一次写入为止，什么都不移动。

被移走的顶端只在落地时回答一次：命令答 `stale_base` 且什么都不改。能无冲突合并到顶端之上的头，由 `moai card land-queue` 自己合并（tip 作第一父）。如果合并冲突（`needs_resolution`），leader 不进入任何工作树：由它指定的负责集成的通道在自己的工作树里解决并回复 tree id，leader 运行 `moai card rejoin <card> --head <40hex> --by leader --resolve-tree <tree>`，该合并在评审者给出判定后落地。`moai card land-batch C-n=<head> … --by leader` 对 2 到 8 个符合条件的头的合并结果做一次检查后一起落地；无法并入或单独失败的头会被剔除，其余照常落地。`moai card land-queue --by leader` 连挑选也替你做：它从评审中的卡片里挑出符合条件的头，按 2 到 8 个一组，用上面的批量方式落地。只有一个符合条件的头时会等另一个凑对。`--preflight` 只做判断，不删除任何东西。不带 `--preflight` 且什么都没有落地的一次运行还会重试待处理的工作树清理；每个答复的 `cleanup` 块都列出清理后仍保留的工作树及原因。保护钩子 — git 的 `reference-transaction` 钩子，以 `moai card guard` 运行 — 在默认的 `enforce` 下拒绝对集成分支的一切其他改动，所以没人能用手、重置或推送去移动它。与别的工具共用这个分支的项目，可以用 `moai card guard-mode` 启用 `warn` 或 `allow`（[守卫模式](/zh/setup/host-settings/)）。

在移动分支之前，落地会先检查即将加进去的内容；批量落地只运行各个头的卡片检查还没覆盖到的部分，有时什么都不用跑。但[项目声明的检查](/zh/workflow/verify/)除外：不管卡片检查覆盖了什么，批量落地都会在任何头落地之前，在合并后的提交上运行这些检查。当项目的 `origin` 在 github.com 上且项目里有 `.github/workflows/land-gate.yml` 时，这项检查在 GitHub 上运行：`moai` 把要落地的提交推到 `candidate/land-<join12>-on-<tip12>`，工作流在 Linux 和 Windows 上检查，运行结束后删除该分支。结果为红则中止落地（批量落地会剔除失败的头，其余照常落地）。这个工作流文件不由 `moai` 生成：没有该文件、没有 github.com 的 `origin`，或者 GitHub 没有回应时，检查改在本机运行。设置 `work_flow.land_gate: local` 可以让它始终在本机运行。

## identity trailer

每个提交都带 identity trailer：有 SPEC 时是 `Moai-Spec: <SPEC-ID>`，还有 `Moai-Session: <会话>:<工作树键>`。它们从不手打：`moai trailers` 打印它们（没有 SPEC 的卡片用 `--no-spec` 只打印 `Moai-Session` 行），`moai trailer-check <base>..HEAD` 在请评审之前报告缺失或格式不对的 trailer 提交。

从别的分支同步时，会带进一些无法改写的提交。把那个分支列进 `.moai/project.yaml` 的 `work_flow.sync_sources`，从该分支顶端可达的提交就只报告，不会让检查失败。这只适用于 `Moai-Spec`、`Moai-Session`、`Moai-Verified` trailer 缺失或格式不对，以及没有被读到的 trailer 行；损坏的 trailer 段落和提交信息里的卡片编号照旧判定。报告会保留每一条这样的发现，并用 `synced_from` 标出分支名；`check affected` 有发现不计入失败时，摘要行会以 `from_sync=<branch>:<n>` 写出提交数。这个列表取自 `<base>..<head>` 范围左端提交里的项目配置文件，所以在范围内或工作区里修改配置文件不起任何作用。对列出的分支，`origin` 上的副本优先于本地分支，因此只要 `origin` 上有这个分支，还没推送上去的提交就照常判定，有这类发现时仍然会失败。CI runner 上只有推送过的分支，所以同步来源分支必须推送到 `origin`。

## 发布 pull request

发布之前工作都留在本机，例外是落地门禁和卡片检查的 `candidate/**` 分支：只为检查而推送，运行结束后删除。发布时，由人从验证过的本地顶端推出一个分支，`release/v{head}.{yearweek}.{n}` — 这是发布分支的唯一形式，标签是 `moai-adk-v{head}.{yearweek}.{n}`。`{head}` 是手动递增的世代号（现在是 `4`），`{yearweek}` 是构建日期的两位年加 ISO 周，所以例子是 `release/v4.2650.0`，标签 `moai-adk-v4.2650.0`。那一次推送运行发布检查：在 Linux、macOS、Windows 上的 plan、检查集合和发布构建，外加一个聚合检查 `ci`。它不发布任何东西，也不上传发布资产；归档和 checksums 以 workflow artifact 的形式保存。

一条发布 pull request 开向 `main`，只跑两个检查：

- `audit-gate` 读取 pull request 的判定评论并运行 `moai audit-gate`：tier 1 和 2 要求对确切头部的 PASS，且 PASS 出自不是其提交的 `Moai-Session:` 作者的评审者。`moai/audit` 提交状态只在 `audit-gate` 在同一头部成功、且判定指向的会话没写过该 pull request 的任何提交时才发布；运行开始之后才贴出的判定，需要重跑作业。
- `check-guard` 防止 pull request 削弱评判它的检查：受保护检查路径的改动，只有当正文精确声明 `audit-tier: 2` 时才通过。

pull request 头上没有 `ci` 检查时，CI 是 `not_run`，不是通过。发布 pull request 的独立评审也由没写过其任何提交的会话进行 — `moai audit-claim`、`moai audit-verdict-line`、`moai release-audit-summary --post` 会帮上忙。由集成所有者合并，且仅当其当前头部有成功的 `ci` 和一条引用该运行的非作者 PASS、没有冲突时；更新的推送需要它自己的 CI 和一次增量评审。发布需要用户的选择。

## 接下来

[Cards](/zh/workflow/cards/) 握着提交和落地的台账一侧；[Checks](/zh/workflow/verify/) 是评审者读的检查结果；GitHub 命令列在 [GitHub](/zh/reference/github/)。
