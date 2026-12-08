---
title: 文件与文件夹
description: MoAI 把状态放在哪里：项目和 HOME 状态文件夹、它生成的文件，以及随附的技能包。
sidebar:
  order: 3
source_blob: "86afe9a0100f916f85ef0f74f8ea372310399d8c"
---

MoAI 的写入落在三类地方，分清它们就能解释其余大部分内容：**状态文件夹**（MoAI 存放记录和设置的文件夹）、**生成文件**（MoAI 的 apply 步骤写入项目的文件，每种都有自己的 plan → apply 配对），以及**技能包**（每个会话都会加载的指令包，在本仓库的 `skills/moai/` 中开发，由 `moai update` 复制到宿主上）。

## 状态文件夹

普通的 `moai` 命令把项目状态放在项目的 `.moai/` 文件夹里，把用户状态放在你主目录的 `.moai/` 文件夹（`~/.moai/`）里。布局如下：

```mermaid
flowchart TB
    proj["你的项目检出"] --> pm["<project>/.moai/<br/>project.yaml, specs/, 各项目的存储"]
    home["你的主目录"] --> hm["~/.moai/<br/>vault, projects/, reports/, versions"]
```

项目的 `.moai/` 里有：

- `project.yaml`：项目配置（参见[项目设置](/zh/workflow/project-setup/)）。
- `specs/<SPEC-ID>/spec.md`：SPEC（参见 [SPEC 与 TDD](/zh/workflow/spec-and-tdd/)）。
- 各项目的存储：项目在工作过程中积累的记录，例如 receipt、发往 forge 的持久消息发件箱，以及 claim 日志（参见[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)；`layout-plan` 和 `layout-apply` 可以把这些移入主目录布局）。
- `backups/`：`go-residue-apply` 把它所选的遗留文件移到的地方。

`~/.moai/` 里有：

- `projects/<project>/ledger.db`：卡片账本数据库，`moai card` 读写它。`moai ledger-status` 报告账本是否存在、它的 schema 版本，以及按状态统计的卡片数量。
- `reports/<project>/`：报告，始终在仓库之外。在项目里积攒的报告用 `reports-move-plan` 和 `reports-move-apply` 移到这里（参见[清理](/zh/help/cleanup/)）。
- `vault/`：加密的提供商密钥存储（参见[密钥与模型](/zh/setup/keys-and-models/)）。
- `config/participation.yaml`：对参与询问的回答，用 `moai participation` 查看和修改（参见[更新与恢复](/zh/setup/update/#安装或更新结束时)）。
- `versions/<version>/bin/moai` 和 `path/`：安装会把所有版本并排保留，并从 `path/` 链接 `moai` 命令（参见[安装](/zh/start/install/)）。
- `archive/`：`tidy-apply` 打包它所归档内容的地方，`tidy-restore` 从这里读回。
- `holding/<UTC date>/`：`hygiene-apply` 把车道工作的遗留物移到的地方，而不是删除（参见[清理](/zh/help/cleanup/)）。
- `hook-config.toml`：当需要开启某条默认关闭的规则时，拒绝信息所指明的钩子配置文件（参见 [Claude Code 与 git 设置](/zh/setup/host-settings/)）。

始于更早构建的项目可能仍有一个 `<project>/.moai-cli/` 文件夹；MoAI 只在它存在的地方读取它，因此 `check-tree` 会对其中被跟踪的内容发出警告，`reports-move-plan` 会移动其中未被跟踪的报告，而 MoAI 从不创建或删除它。

## 生成文件

MoAI 生成到项目中的文件，每种都来自一个 **plan → apply** 配对。plan 打印预览，不写任何东西。apply 只写入预览过的集合，并且只有带着预览的摘要才会写。如果配对还有第三个命令，revert 会撤销一次 apply。生成的内容有：

- 项目 `CLAUDE.md` 末尾的托管段落：`moai agents-plan` 预览它，`moai agents-apply` 写入它，由配置重新生成（[项目设置](/zh/workflow/project-setup/)）。
- 项目生成的代理和技能文件：`moai generation-plan` 预览它们，`moai generation-apply` 写入它们。记录这些 apply 步骤所拥有文件的是**生成清单**（项目的记录，写明 MoAI 的 apply 步骤拥有哪些文件，以及最后一次应用它们的构建）。项目更新会读取并整理它。
- 项目 `.claude/settings.json` 中的钩子集合：`moai hooks-plan --host claude` 预览它，`moai hooks-apply` 写入它，`moai hooks-revert` 撤销一次已应用的集合（[Claude Code 与 git 设置](/zh/setup/host-settings/)）。

## 技能包

**技能包**就是 `moai` 技能：本仓库中的 `skills/moai/` 文件夹，包含 `SKILL.md`、它的 references、templates 和 scripts，由 `moai update` 复制到它找到的宿主中。按策略存在三份副本并保持一致：仓库中的源文件、宿主技能文件夹下的用户副本（Claude Code 是 `~/.claude/skills/moai/`），以及项目选择启用时的项目本地副本。

围绕它的命令：

- `moai package-inspect <PACKAGE>` 检查技能包的摘要：逐文件的哈希，按字节说明这个包里有什么。
- `moai package-resolve <PROJECT>` 解析项目使用哪个技能包。配置可以固定仓库中的包，否则回落到用户包，答复会说明采用的是哪一个。
- `moai project-skill-plan <PROJECT>` 预览 moai 技能的项目副本（标准输入上的类型化请求；不写任何东西）。`moai project-skill-apply` 把暂存的技能复制到项目的宿主文件夹中，只有请求里带 `opt_in` 才会这样做。带上 `--plan-digest` 和 `--permission-reference` 时，只应用为这个项目和包打印出的 plan。`moai project-skill-revert` 根据回滚 receipt 撤销一次已应用的副本。
- `moai skill-manifest check` 回答 `skills/moai/references/source-manifest.json` 是否仍是 `write` 会生成的文本。这个**源清单**把 `skills/moai/` 下的每个文件与它的 sha256 和手写的 `origin` 配成一张表。`moai skill-manifest write` 重新计算每个哈希，保留 `origin` 条目，按排序后的键顺序排列，只丢弃已不存在文件的条目。需要人来做的选择，命令从不替人做：合并两侧不一致的 `origin`、没有条目的文件、写了两次的键，都会产生点名它的错误，并且不写任何东西。
- `moai manifest-merge-driver` 是该清单的 git 合并驱动。它在合并时由 git 运行，不由人手动运行。它对清单的两侧做三方合并，并从 git 对该文件自己的合并中取得两侧都改过的文件的哈希。无法决定时，它保留 git 的文本合并结果，说明原因，并以 1 退出。每个 clone 注册一次。

## 接下来看哪里

[项目设置](/zh/workflow/project-setup/)是状态文件夹所保存的配置，[更新与恢复](/zh/setup/update/)让宿主副本保持最新，[文档](/zh/workflow/docs/)让本站的翻译保持同步，[命令](/zh/reference/commands/)列出本页提到的所有命令。
