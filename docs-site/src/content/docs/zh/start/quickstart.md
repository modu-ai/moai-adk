---
title: 快速开始
description: 从全新安装到第一个修改落地 — 启动一个会话，把一张卡片跑完一圈，并弄清每条更新命令各自改动什么。
sidebar:
  order: 0
source_blob: "48de99c6d6cf1b8499f91da15a489e51c4026d18"
---

从全新安装到第一个修改落地：启动一个会话，让一个修改跟着一张卡片跑一圈，并弄清每条更新命令各自改动什么。

阅读本页之前需要两样东西：

- 二进制文件已安装 — 见[安装](/zh/start/install/)。
- 项目已设置 — 运行 `/moai project`；步骤见[首次运行](/zh/start/first-run/)。

<!-- @cc:later: 启动器选项表对应已安装的构建 4.2650.0-dev+116；更新的构建改动某个选项或加入会话名的短选项时，从那个构建的 `moai cc --help` 更新本表 -->

## 启动器选项

在项目文件夹里运行 `moai cc`（z.ai GLM 会话则用 `moai glm`）：启动一个没有角色的会话。启动器接受的选项：

| 选项 | 作用 |
| --- | --- |
| `-l, --leader` | 启动协调窗口：会话 `leader-<project name>`、权限绕过、第一条输入 `/moai leader` |
| `-a, --agent` | 启动一条通道：从空闲的 `agent-<english name>` 中随机取一个会话（仅当启动器名单里的名字在本机一个都不空闲时，才取带 2 到 9 编号的名字，例如 `agent-<english name>-2`；连这些名字也全都不可用时才拒绝）、权限绕过、第一条输入 `/moai agent` |
| `--name <NAME>` | 会话名（带角色标志时，这个名字替换自动生成的名字） |
| `--model <MODEL>` | 主模型（默认 `opus`；Claude Code 2.1.354 及以上还可选 `claude-opus-5-6`、`claude-sonnet-5-6`） |
| `--effort <EFFORT>` | Effort（`cc` 和 `glm` 的默认都是 `medium`） |
| `--key <NAME>` | 本次启动只使用指定的那个 glm 密钥（从保险库读取，绝不打印） |
| `--advisor [<MODEL>]` | Claude 宿主上的顾问模型（省略值时默认 `opus`）；可能计入用量额度 |
| `--permissions` | 保留权限提示（没有它时 `cc` 以 auto 模式启动，`glm` 以绕过模式启动） |
| `-r, --resume [<ID>]` | 按 id 或名称继续一段会话；不带值的 `-r` 打开宿主的会话选择界面；与 `-a` 一起用的时候，除非值就是那条通道的 `agent-` 名称，否则要给出 `--name` |
| `-c, --continue` | 继续当前文件夹里最近的一次对话 |
| `--dry-run` | 不启动宿主，把这次启动会运行的命令以 JSON 打印出来 |

## 卡片跑一圈

一个修改从 add 到落地的提交，穿过一张卡片。先运行 `/moai project` — 它创建项目的 profile 并登记台账。然后，在你的项目里：

这一圈以卡片工作流 NeXT-Flow 为前提：`moai card submit` 从 profile 的 `work_flow` 读取集成分支，设置了其他工作流时会拒绝交接卡片。当 `/moai project` 询问项目采用哪种 git 工作流时，请选择 NeXT-Flow（即“多个 AI 代理同时工作”的流程）；已设置好的 profile 则在 `.moai/project.yaml` 中把 `work_flow.flow` 改为 `next-flow`。

```sh
moai card add --title "Add a greeting module" --ac "The module prints a greeting" --scope src/
moai card ready C-1
moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change
moai card check C-1 --generation 1 --path src/greeting.rs
# 编辑文件，在分支上提交
moai card criterion C-1 1 --generation 1 --met --evidence "test run"
moai card submit C-1 --generation 1
# 高风险改动由独立评审判定，leader 负责落地
```

[卡片](/zh/workflow/cards/)解释这些命令之间的卡片状态。

## 单人与团队

上面这一圈就是 NeXT-Flow：一名开发者用于隔离的并行代理会话的流程。团队在它之上协作。

| 层 | 工作 | 共享内容 |
| --- | --- | --- |
| 个人：NeXT-Flow | 卡片、工作树、落地到本地集成分支 | 不共享卡片台账 |
| 团队：GitHub Flow 或 git-flow | 从该分支向 `main` 发起 pull request、人工审查、合并 | SPEC、代码、pull request 审查 |

卡片台账不共享。使用 git-flow 的团队向自己的集成分支发起 pull request，发起它需要默认关闭的 `remote_copy` 设置。见 [Agentic Git Flow](/zh/concepts/agentic-git-flow/)。

## 更新与项目

让 MoAI 保持最新的命令有三条，它们改动的层各不相同：

| 命令 | 运行在哪里 | 改动什么 | 什么时候运行 |
| --- | --- | --- | --- |
| `moai update` | 终端里 | 用户层：已安装的技能和代理、HOME 下的全局指令文件，内容来自当前 `moai` 二进制文件自带的包 | 新机器上，或者安装了新发行版之后 |
| `/moai project` | 会话里 | 这个项目的事实：访谈把它们记录在 `.moai/project.yaml` 和 `CLAUDE.md` 的受管部分里 | 每个项目一次，项目的工具变化时再来一次 |
| `/moai update` | 会话里 | 这个项目的 MoAI 受管文件与设置，以及任何先前世代的状态 | 新版本之后，在已经运行过 `/moai project` 的项目里 |

`moai update` 不会下载 `moai` 二进制文件。要升级到新发行版，请再运行一次[安装脚本](/zh/start/install/)，然后运行 `moai update`。

什么会变、什么保持不变：你自己写的文件和项目自己的数据保持原样。每次写入都先展示预览，经你确认后才应用，并且有恢复手段。

## 接下来去哪里

- [安装](/zh/start/install/) — 二进制文件与 Claude Code 如何在机器上就位
- [工作原理](/zh/concepts/how-it-works/) — 其余文档使用的词汇
- [卡片](/zh/workflow/cards/) — 卡片状态与完整流程
