---
title: 文件与文件夹
description: MoAI 把状态保存在哪里 — 项目与 HOME 状态文件夹、它生成的文件，以及它发行的技能包。
sidebar:
  order: 3
source_blob: "e4dcf50c0dc6b0243f1b0f30282846970d6610c4"
---

MoAI 的写入只去三类地方，分清它们就能解释其余的大部分：**状态文件夹**（MoAI 存放记录和设置的文件夹）、**生成文件**（MoAI 的 apply 步骤写入项目的文件，各自带一对 plan → apply），以及**技能包**（每个会话加载的指令包，在本仓库的 `skills/moai/` 开发，由 `moai update` 复制到宿主上）。

## 状态文件夹

普通的 `moai` 命令把项目状态放在项目的 `.moai/` 文件夹里，把用户状态放在 home 目录的 `.moai/` 文件夹（`~/.moai/`）里。布局如下：

```mermaid
flowchart TB
    proj["你的项目检出"] --> pm["<project>/.moai/<br/>project.yaml、specs/、每项目存储"]
    proj --> legacy["<project>/.moai-cli/<br/>上一世代的文件夹；<br/>存在处只读，<br/>从不创建或删除"]
    home["你的 home 文件夹"] --> hm["~/.moai/<br/>vault、projects/、reports/、versions"]
```

项目 `.moai/` 之内：

- `project.yaml` — 项目 profile（见[项目设置](/zh/workflow/project-setup/)）。
- `specs/<SPEC-ID>/spec.md` — 各 SPEC（见[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)）。
- 每项目存储 — 项目工作时日积月累的记录：回执、发往 forge 的持久消息 outbox、claims 日志（见[从 Go 世代迁移](/zh/start/migrate-from-go/)；`layout-plan` 和 `layout-apply` 可以把这些移进 home 布局）。
- `backups/` — `go-residue-apply` 把挑中的遗留物移到这里。

`~/.moai/` 之内：

- `projects/<project>/ledger.db` — 卡片台账数据库（`moai card` 读写的对象；`moai ledger-status` 打印确切路径）。
- `reports/<project>/` — 报告，总是在仓库之外。积攒在项目内部的报告经 `reports-move-plan` 和 `reports-move-apply` 移到那里（见[清理](/zh/help/cleanup/)）。
- `vault/` — 加密的提供方密钥存储（见[密钥与模型](/zh/setup/keys-and-models/)）。
- `versions/<version>/bin/moai` 和 `path/` — 发行版安装让每个版本并排共存，并从 `path/` 链接出 `moai` 命令（见[安装](/zh/start/install/)）。
- `archive/` — `home-archive` 移入内容、`tidy-apply` 打包归档物的地方；`cleanup-revert` 和 `tidy-restore` 从这里读回。
- `holding/<UTC date>/` — `hygiene-apply` 把通道工作遗留物移到这里而不是删除（见[清理](/zh/help/cleanup/)）。
- `hook-config.toml` — 当一条默认关闭的规则需要开启时，拒绝所点名的钩子配置文件（见[Claude Code 与 git 设置](/zh/setup/host-settings/)）。

一个更老的文件夹可能仍在它们旁边：从更早 RC 世代开始的项目保留它的 `.moai-cli/` 文件夹，普通命令在它存在的地方读取它 — `check-tree` 对它被跟踪的内容发出警告，`reports-move-plan` 移走它未被跟踪的报告 — 但从不创建它，也从不删除它。

## 生成文件

MoAI 生成到项目里的文件各来自一对 **plan → apply**：plan 打印预览且不写入；apply 只写入预览的集合，且必须带预览的 digest；一对命令若有第三个命令，revert 撤销一次 apply。生成的部件：

- 项目 `CLAUDE.md` 末尾的受管段落 — `moai agents-plan` 预览它，`moai agents-apply` 写入它，从 profile 重新生成（[项目设置](/zh/workflow/project-setup/)）。
- 项目生成的代理文件和技能文件 — `moai generation-plan` 预览它们，`moai generation-apply` 写入它们。这些 apply 步骤拥有哪些文件的记录就是 **generation manifest**（项目对 MoAI apply 步骤所拥有文件的记录，连同上次应用它们的构建）；项目更新读取并整理它。
- 项目 `.claude/settings.json` 中的钩子集 — `moai hooks-plan` 预览它，`moai hooks-apply` 写入它，`moai hooks-revert` 撤销一次已应用的集合（[Claude Code 与 git 设置](/zh/setup/host-settings/)）。

## 技能包

**技能包**就是 `moai` 技能：本仓库中的 `skills/moai/` 文件夹 — `SKILL.md`、它的 references、模板和脚本 — 由 `moai update` 复制到它找到的宿主上。按政策，这里保存三份互相一致的副本：仓库中的源、宿主技能文件夹下的用户副本（对 Claude Code 是 `~/.claude/skills/moai/`），以及项目选择加入时的项目本地副本。

围绕它的命令：

- `moai package-inspect <PACKAGE>` 检查技能包的 digest — 逐文件哈希，逐字节说明包里有什么。
- `moai package-resolve <PROJECT>` 解析一个项目使用哪个技能包：profile 可以固定一个仓库包，或回退到用户包 — 答案说明哪一个生效。
- `moai project-skill-plan <PROJECT>` 预览 moai 技能的项目副本（标准输入上的一个有类型请求；它不写入任何东西）。`moai project-skill-apply` 把暂存的技能复制进项目的宿主文件夹 — 只有请求带 `opt_in` 才会做，且带 `--plan-digest` 和 `--permission-reference` 时，只应用为这个项目和包打印的那份 plan。`moai project-skill-revert` 依据回滚回执撤销一次已应用的复制。
- `moai skill-manifest check` 回答 `skills/moai/references/source-manifest.json` — **source manifest**，把 `skills/moai/` 下每个文件与其 sha256 及手写 origin 配对的表 — 是否仍与包文件一致；`moai skill-manifest write` 重新计算每个哈希，保留 `origin` 条目和键顺序，只删除已消失文件的条目。命令绝不替人选定 `origin`：合并两侧不一致的 origin、没有条目的文件或重复的键都是会被点名的错误，且不写入任何东西。
- `moai manifest-merge-driver` 是该 manifest 的 git 合并驱动 — 在合并期间由 git 运行，不是手工运行。它把 manifest 的两侧三方拼接，两侧都改过的文件的哈希取自 git 自己对该文件的合并，只有无法决定时才退出 git 的文本合并，并以非零退出码结束。它在每个 clone 里登记一次，用的是仓库 `docs/agents-md-maintenance.md` 携带的 merge-driver 行。

## 接下来该看哪里

[项目设置](/zh/workflow/project-setup/)是状态文件夹所持有的 profile，[更新与恢复](/zh/setup/update/)让宿主副本保持最新，[文档](/zh/workflow/docs/)让本站点的译文保持同步，[命令](/zh/reference/commands/)列出本页点名的每个命令。
