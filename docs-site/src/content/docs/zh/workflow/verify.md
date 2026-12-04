---
title: 检查
description: 挑出变更可能破坏的检查，运行它们，并记录通过的结果。
sidebar:
  order: 5
source_blob: "1cc6dd22ecf4fc4d07cf729367449d2f9519b26b"
---

变更之后，问题不是“整套测试过没过”，而是“这个范围会破坏什么”。`moai check affected <base>..<head>` 回答它：选出这个范围可能破坏的测试、扫描、`cargo fmt`、`git diff --check` 和 `cargo clippy`，在一个 heavy slot 下运行。结果是一份回执 — 每条命令连同其退出码 — 随变更一起走。

## check affected

```mermaid
flowchart TD
    range["一个变更范围<br/>base..head"] --> pick["check affected 选出<br/>测试、扫描、fmt、diff check、clippy"]
    pick --> slot["在一台机器范围<br/>的 slot 下运行"]
    slot --> receipt["回执<br/>每条命令及其退出码"]
```

`moai check affected --list <range>` 只显示选择，不运行任何东西。`--card` 变体 `moai check affected --card <base>..<head>` 是递交所带的那个：它的回执就是卡片 READY 备注中引用的检查回执，每条命令连同其退出码。没有选中任何测试的运行是 `not_run`，绝不是通过 — `0 passed` 证明的是什么都没运行。

## heavy slot

重型命令在一个**全机 slot**（一把锁，让机器上所有会话同一时间只跑一个重型作业）中运行，因此并行会话不会挤垮这台机器：`moai heavy-slot-acquire --name <lane> --max <n> -- <command>` 取得一个 slot 并在其中运行命令，`moai heavy-slot-status` 列出当前持有的 slot。

## 项目声明的检查

`moai project-check` 运行项目自己声明的命令 — 项目 profile 的检查清单，而不是对项目的猜测。检查首先来自项目自己的声明（一个 CI 步骤、一个清单脚本、一个 Makefile 目标、它的 `CLAUDE.md`）；机器上缺失的已配置工具报告为 `blocked`，绝不被悄悄跳过。

## 复查一次运行与全仓库扫描

`moai run-verify` 复查一次运行所固定的验证：把那次运行记录的确切检查再跑一遍，而不是轻信早先的记录。`moai repo-scans --refs <tip> HEAD` 列出一次合并必须运行的全仓库扫描测试 — 读取整棵树的扫描，任何单张卡片的范围选择都选不中它们，因此落地一侧点名要求它们。

## 不稳定测试

`moai flake-classify` 从两份 CI 日志 — 同一 head 的两次运行 — 归类不稳定（flaky）测试。重跑变绿不是修复；它是归类工作的证据。`moai flake-record` 把归类出的不稳定测试记录到它们的 issue 上，让 flake 在测试所在之处被跟踪。

## 模板与成本

`moai parity-check` 比较模板与它的生成文件：当生成器的输出偏离模板时，点名差距而不是把它藏起来。`moai cost-report` 汇总运行回执的成本条目，让一个批次的验证成本成为从回执里读出的数字，而不是一种感觉。

## 接下来该看哪里

本页产出的回执就是递交所带的东西 — [卡片](/zh/workflow/cards/)说明它在哪里被引用，[评审与合并](/zh/workflow/review-and-merge/)是读取它的审计。
