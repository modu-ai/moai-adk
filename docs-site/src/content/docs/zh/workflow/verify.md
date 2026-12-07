---
title: 检查
description: 选出变更可能破坏的检查，运行它们，并记录通过了什么。
sidebar:
  order: 5
source_blob: "d0721f16af327a338376fd79abd1963232e20364"
---

变更之后要问的不是"完整套件通过了吗"，而是"这个范围可能破坏什么"。`moai check affected <base>..<head>` 回答这个问题：它选出该范围可能破坏的测试、扫描、`cargo fmt`、`git diff --check` 和 `cargo clippy`，并在一个重型槽位下运行它们。结果是一份检查结果，即带有每一步退出码的一行摘要，随变更一起流转。

## check affected

```mermaid
flowchart TD
    range["变更范围<br/>base..head"] --> pick["check affected 选出<br/>测试、扫描、fmt、diff 检查、clippy"]
    pick --> slot["在全机唯一的<br/>槽位下运行"]
    slot --> receipt["检查结果<br/>摘要行、每一步的退出码、result=PASS 或 FAIL"]
```

`moai check affected --list <range>` 只显示选择结果，不运行任何东西。检出必须位于该 head 且没有被修改的受跟踪文件，否则什么都不会运行。某一步失败后，除非给了 `--keep-going`，后面的步骤不会开始。

用到的集合有两种。`--card` 变体 `moai check affected --card <base>..<head>` 是随提交携带的那个：它收窄到该范围改动或点名的目标，被收窄的运行其摘要行会写 `selection=card`。不带选项的命令选择完整集合，对一批落地只运行一次，而不是每张卡片一次（`moai card land-batch` 在各 head 的联合结果上运行它）。`--lane` 运行是更窄的子集，不能作为 READY 备注的检查结果。

摘要写入该 head 检查文件夹（构建文件夹中的 `check-affected-<head>`）下的 `summary.txt`。只有当该 head 的工作树里有这个文件，且其中是不带选项或 `--card` 运行得到的 `result=PASS` 时，`moai card note` 才会保留 READY 备注。既没有 `Cargo.toml`、配置里也没有声明检查的仓库得到的是 `result=not_run`，而不是 `PASS`，命令以退出码 1 结束。

## 重型槽位

重型命令在**全机槽位**（默认情况下，这把锁让机器上所有会话合计同一时间最多运行三个重型任务；调用者的 `--max` 只能为自己的运行调低这个数）中运行，这样并行的会话不会把机器踩垮。`moai heavy-slot-acquire --name <lane> --max <n> -- <command>` 等待并获得一个槽位，在其中运行命令，超过时间上限（默认 3600 秒）就结束它。`moai heavy-slot-status` 列出此刻被占用的槽位，以及机器的负载和剩余磁盘空间。

## 项目声明的检查

`moai project-check` 按声明的顺序运行项目配置中保存的检查命令。即使前面的步骤失败，每一步也都会运行，结果以一行 `summary` 和 `result=PASS` 或 `result=FAIL` 结束。没有声明检查的项目会被拒绝，并附上说明。

## 重新检查一次运行，全仓库扫描

`moai run-verify` 重新检查一次运行所固定的验证：它再次运行已批准的验证命令并返回检查结果，而不是相信先前的记录。`moai repo-scans --refs <tip> <head>` 列出合并必须先运行的全仓库扫描测试：读取整棵树的扫描无法被任何一张卡片的范围选择捡到，所以落地一侧按名字来要。

## 不稳定的测试

`moai flake-classify` 根据两份 CI 日志对不稳定（flaky）测试分类：一份是失败运行的日志，另一份是同一 head 之后一次运行的日志。它列出先失败后通过的测试（flaky）、两次都失败的测试，以及在后一份日志中没有出现的测试。重跑后变绿不是修复，而是分类的证据。`moai flake-record` 会在跟踪每个不稳定测试的未关闭 GitHub issue 下评论，没有未关闭的 issue 时创建 `[flake] <test>`，并且需要权限引用。

## 模板与成本

`moai parity-check` 比较模板与它生成的文件：当生成器的输出偏离了模板，它会指出这处差距，而不是让它藏起来。`moai cost-report` 汇总运行结果中的成本项，所以一批验证的成本是从结果里读出的数字，而不是凭感觉。

## 接下来

本页产生的检查结果，就是随提交携带的东西。[卡片](/zh/workflow/cards/)展示它在哪里被引用，[评审与合并](/zh/workflow/review-and-merge/)是读取它的评审。
