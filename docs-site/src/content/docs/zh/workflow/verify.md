---
title: 验证
description: 不跑整个测试套件，只跑这次变更可能弄坏的那些检查，并把检查结果留在手上。
sidebar:
  order: 5
source_blob: "03a1819d8f539374d9ba312fd90ed83096188204"
---

变更之后把整个套件跑一遍很慢，而且"全部通过"回答的是错误的问题。问题是：**这个范围会弄坏什么**。一条命令只挑出它来跑：

```sh
moai check affected <base>..<head>
```

## 检查结果

`moai check affected <base>..<head>` 挑出这个范围可能弄坏的内容（在 Rust 仓库里是测试、扫描、`cargo fmt`、`git diff --check` 和 `cargo clippy`），加上项目声明的检查，在一个 heavy slot 里跑完。答案就是检查结果：一行摘要，载着每一步的退出码，以 `result=PASS` 或 `result=FAIL` 结尾，跟着变更加一起走。`--list` 只显示选择，什么都不跑。检出必须停在 head 上、没有已修改的被跟踪文件；某一步失败后，除非给 `--keep-going`，后面的步骤不会开始。

### 跑哪些检查

由仓库顶层目录里的两样东西决定：`Cargo.toml`，以及 `.moai/project.yaml` 里的检查命令列表 `checks`。没有项目档案、档案读不出来或列表为空，都视为没有 `checks`。

| 顶层目录 | `check affected` 跑什么 |
| --- | --- |
| 有 `Cargo.toml` 和 `checks` | 先跑 cargo 步骤，再跑声明的检查 |
| 有 `Cargo.toml`，没有 `checks` | cargo 步骤 |
| 有 `checks`，没有 `Cargo.toml` | 只跑声明的检查，没有 cargo 步骤（即使跟踪了 `.rs` 文件也一样） |
| 两者都没有，但跟踪了 `.rs` 文件 | cargo 步骤 |
| 以上都不是 | 没有任何代码检查：`result=not_run`，绝不是 `PASS`，退出码 1 |

每个声明的检查是一个步骤 `check:<id>`，按声明顺序执行，不管范围改了什么，每次都跑。`git diff --check` 和对改动脚本的 `bash -n` 在每一行情况下都会跑。删除顶层 `Cargo.toml` 的范围仍然跑 cargo 步骤。仓库里有 Rust 代码（`.rs` 文件或子目录里的 `Cargo.toml`）却不带 cargo、只跑声明的检查时，摘要行会写 `rust=not_run`；顶层有 `Cargo.toml` 但项目档案读不出来时，会写 `declared=unreadable`。

## --card 变体

`moai check affected --card <base>..<head>` 把集合缩到这个范围会改动或点名的目标，再加上仓库扫描清单为这次改动关联的测试 — 关联到改动的文件或新增行中的某个词（`tools/repo_scans.json` 中的 `card_links`，仅限有该文件的仓库）— 摘要行会写 `selection=card`，提交带的就是这次运行的检查结果。声明的检查从不缩减，全部都跑。裸命令跑全量集合，不是每张卡片一次，而是每次落地批次一次。`--lane` 运行是更窄的子集，不能当作 READY 笔记的检查结果。摘要写在构建文件夹 `check-affected-<head12>` 之下的 `summary.txt`。

在没有声明检查的 Rust 仓库里，之后只改文档时不需要重跑。如果自某个已通过卡片检查的 head 以来，改动全部是根目录的 `README*` 或 `docs/` 下的文件，且没有测试或扫描读取它们，`moai check affected --card <已通过的 head>..<head>` 不跑任何步骤，直接写一行带 `docs_receipt_of=<已通过的 head>` 的 `PASS`。链接和受保护的路径不算在内，其他情况照常运行检查。

## heavy slot

重活从整台机器共有的几个 slot 里占一个，让并行会话不至于把这台机器踩烂。上限来自 slot 文件夹里的 `limits.json`：默认 3 个 slot、最少 50 GB 空闲磁盘、时限 3600 秒 — 超时的运行连同它的进程组被结束，wrapper 以 124 退出。在该文件里写 `"max": "auto"` 时，slot 数随机器而定（每 4 个逻辑 CPU 一个与每 8 GB 内存一个两者取小，范围 1 到 8）；文件没有设定 `max_load_pct` 时，1 分钟负载超过 CPU 数的 150% 期间会暂缓新的运行。Windows 只有一个 slot，也没有负载规则。旗标只能把上限调低，不能调高。`moai heavy-slot-acquire --name <lane> -- <命令>` 等到一个 slot 后在里面跑命令；`moai heavy-slot-status` 列出现在被占的 slot、负载和空闲磁盘。在 macOS 上，可用空间显示两个值：当前可用的空间，以及加上 macOS 可回收部分后的空间。限制判断只使用前者。

## 项目声明的检查

`moai project-check` 按声明顺序运行项目档案里保存的检查命令。前面一步失败了，每一步照样跑完，答案以一行摘要收尾，`result=PASS` 或 `result=FAIL`。没有声明检查的项目会被连解释一起拒绝。`moai check affected` 也会把同一份列表当作自己的步骤来运行（见上面的"跑哪些检查"）。

## 重验、全仓扫描、flaky

`moai run-verify` 把某次运行钉住的验证命令再跑一遍、返回检查结果，而不是相信早前的记录。`moai repo-scans --refs <tip> <head>` 列出合并前必须先跑的全仓扫描测试 — 读整棵树、任何一张卡片的范围选择都捞不到的那些扫描。`moai flake-classify` 从两份 CI 日志里分类 flaky 测试：先失败后通过的是 flaky，两次都失败是仍然失败，后一份日志里没有的也会列出。变绿的重新运行不是修复。`moai flake-record` 在追踪每个 flaky 测试的 issue 上留言，没有开着的就建一个 `[flake] <测试>`，这些写入要收取操作者的 permission reference。

## 模板与成本

`moai parity-check` 点名模板和生成文件之间的漂移。`moai cost-report` 把运行检查结果里的成本项加总。

## 接下来

[Cards](/zh/workflow/cards/) 是检查结果被引用的地方；[Review and merge](/zh/workflow/review-and-merge/) 是读它的那场评审。
