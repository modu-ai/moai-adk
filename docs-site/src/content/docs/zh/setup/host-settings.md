---
title: Claude Code 与 git 设置
description: MoAI 写入 Claude Code 设置、git 钩子和 HOME 的受管部件 — 每个都以 plan 预览、按 plan 应用、并且可回退。
sidebar:
  order: 3
source_blob: "6a9841f8d920d69ae54a4253021d094ca7e9d55e"
---

MoAI 不会悄悄修改你的宿主配置。它装入项目或 HOME 的一切 — 设置键、**钩子**（宿主在固定时机运行的小命令）、git 钩子、`~/.claude` 中的路由规则和输出样式 — 都是受管部件，而每个受管部件都遵循同一模式：**plan** 预览写入并不写入任何东西；**apply** 只写入预览过的集合，且必须带着预览的 digest 或 token；**revert** 依据**回执**（apply 写下的写入内容记录）撤销一次 apply。

```mermaid
flowchart TD
    plan["plan 命令<br/>预览每次写入，<br/>不写入任何东西"] --> apply["apply 命令<br/>只写预览过的集合，<br/>带 plan digest 或 token"]
    apply --> revert["revert 命令<br/>撤销一次 apply，<br/>依据其回执"]
```

这些部件按写入位置划分：项目部件进入项目的 `.claude/settings.json` 和 `.git/hooks/`，HOME 部件进入 `~/.claude/`。大多数 apply 接受一个 `--permission-reference` — 你提供的一个引用，记录这次写入背后的用户批准；它只被记录，不被验证。

## 项目设置

### Claude Code 设置键

`moai claude-settings-plan <project>` 预览把受管键 — `outputStyle`、`statusLine`、`permissions`、`env`、`model` — 三方合并进项目的 `.claude/settings.json`；点名单独任何其他键的请求都会被拒绝。`--scope local` 把同样的键规划进 `.claude/settings.local.json`（Claude Code 对链接工作树中的会话也会读这个文件）。`--keep-owned` 让未点名的 MoAI 自有键保持原值，因此设置一个键绝不会丢掉另一个。`moai claude-settings-apply` 写入预览；plan 冲突时会提供一个确认 token，把现有文件保留在设置备份文件夹里，并在你确认后替换冲突的键。

### 关键文件的读取拒绝规则

`moai secret-deny-plan <project>` 列出让 Claude Code 读不到项目关键文件的 `Read` 拒绝规则（对匹配文件拒绝 Read 工具的权限规则），并把 `.claudeignore` 的条目也列为规则 — 每条都带它匹配的文件和它将进入的设置文件。文件按名字匹配，从不打开。用 `--pick <rule>` 挑选规则（可重复）；`--retire-claudeignore` 还会在 apply 的最后一步把 `.claudeignore` 移进设置备份文件夹 — 它绝不被删除。`moai secret-deny-apply` 只把挑中的规则加进 `permissions.deny`：其他所有键和权限条目保持原样，原文件保留在备份文件夹中。

### MoAI 钩子集

`moai hooks-plan --host claude <project>` 预览面向 Claude Code 的 MoAI 钩子集，`moai hooks-apply` 带着预览的 digest 写入它。这套钩子把宿主的钩子事件接到 MoAI 的运行器上：在工具调用运行前用 **PreToolUse** 守卫检查它们（禁止路径检查是它的一部分 — 见[项目设置](/zh/workflow/project-setup/)）、会话开始检查，以及 observe 和 validation 事件。两个内部命令完成已安装设置所分派的工作：`moai hook-receipt` 从宿主的钩子输入记录一行回执，`moai hook-dispatch` 执行一项 MoAI 钩子职责并打印宿主的原生应答 — 你很少手工运行它们。`moai hooks-revert --receipt <id>` 依据回执撤销一次已确认更新所应用的钩子层。

一条需要知道的更新规则：`moai update` 会重写已安装的钩子集，但绝不在没有钩子的地方安装钩子。早先装过这套钩子的项目要重跑 `hooks-plan` 和 `hooks-apply`（或 `moai update`）才能装上更新后的钩子集 — 没有这次重写，钩子不会监视 `Read`、`Grep` 和 `Glob` 调用。

### git 钩子

`moai git-hooks-plan <project>` 预览 MoAI 在 `.git/hooks/` 中管理的 git 钩子：Go 世代的钩子（凭其 hash 文件和文件头识别）退役，随产品发行的 Rust 钩子文本安装到空闲的名字上，而每个没有 MoAI 标记的钩子逐字节保持原样。`moai git-hooks-apply --confirm-git-hooks <token>` 精确执行那份预览 — 退役的钩子移到 `.git/hooks/moai-retired-<stamp>/`，绝不删除 — `moai git-hooks-revert <stamp>` 把它们放回来（只针对本功能安装过的或原本缺失的钩子）。

### Go 世代的清理

两对命令清理仍带着 Go 世代部件的项目：`moai go-hooks-plan` 和 `go-hooks-apply` 替换运行 `.claude/hooks/moai/*` 脚本的钩子条目（脚本被归档，绝不删除；其他工具的条目会阻塞 plan）；`moai go-settings-plan` 和 `go-settings-apply` 把 Go 的 `.moai/` 引用从 `.claude/settings.json` 中清掉 — 精确指向 Go 脚本的状态行或 plans 目录会被清理，而仅差一个字符的值属于你自己的配置，只会被点名。每个都有它的 `revert`。这些属于迁离 Go 世代的工作 — 见[从 Go 世代迁移](/zh/start/migrate-from-go/)。

### 合并 AGENTS.local.md

`moai agents-merge-plan` 预览把项目的 `AGENTS.local.md` 文本合并进 `CLAUDE.local.md`（Claude Code 读取的个人文件，不进 git — plan 会报告 git 是否忽略它，若没有则提供忽略行）；文本追加到 `CLAUDE.local.md` 的末尾，缺失时创建，而形似凭据的行会阻塞 plan。`moai agents-merge-apply` 执行合并，`moai agents-merge-revert` 撤销它。对持有 `AGENTS.md` 或 `AGENTS.local.md` 的项目，`--pick move`、`--pick leave` 或 `--pick remove-originals` 预览的是那个选择 — 它写的每个文件、复制的文本以及被拒的理由。当某个 CLAUDE 文件 import 其中之一时，`move` 的预览还会列出它移除的每个文件和每一行（`import-lines`）；当项目里还是 Go 世代的 `CLAUDE.md` 时，只有 `remove-originals` 或 `move` 能成为 ready，其他任何选择都读作 `blocked`。

## HOME 设置

### 基础代理

`moai agents-home-plan <home> <package> <agents>` 预览把五个 MoAI 基础代理（plan、research、impl、audit、docs — 工作流把各步骤交给它们处理的辅助会话）安装进 HOME 的宿主代理文件夹（`~/.claude/agents`）。预览对每个文件给出答案：create、update、unchanged、preserved（你的编辑）、conflict 或 remove_blocked。`moai agents-home-apply` 安装预览的集合，`moai agents-home-revert` 撤销一次安装。

### 路由规则

`moai home-routing-plan <home> <package>` 预览 `~/.claude` 中的 MoAI 路由文件 — 启动器保存它们的唯一位置：`rules/moai.md` 和流程规则 `rules/moai-flow.md`（把每个会话指向 moai 技能的两条规则），各自得出 create、merge、unchanged 或 conflict。`CLAUDE.md` 里更早的路由块只有加 `--remove-old-block` 才会提议移除，而每个未写入的宿主文件夹都连同原因一起列出。`moai home-routing-apply` 写入预览；`moai home-routing-revert` 撤销一次 apply。

### 输出样式

`moai home-style-plan <home> <package>` 预览 MoAI-Style **输出样式**（Claude Code 应用于其回答的格式化规则）：Claude Code 的样式文件及其默认 `outputStyle`，各自为 create、merge、set、unchanged、conflict、skipped 或 blocked。`moai home-style-apply` 写入它，`moai home-style-revert` 撤销一次 apply。

## 状态栏

`moai statusline` 从标准输入的会话 JSON 渲染 Claude Code 状态栏 — 它是唯一打印纯文本而不是 JSON 信封的 MoAI 命令，因为 Claude Code 原样显示它的 stdout；它总是以 0 退出。它的第二行显示 MoAI 项，当项目已应用的 generation 比安装的构建更旧时，这一项显示 `🗿 <build> (🙏 update)`。应用 `moai update` 会重新记录构建，标记随之消失；当这一行宽度不够时，标记与 MoAI 版本一起被截去；当 `statusline.yaml` 的 `moai_version` 选项关闭时，两者都消失。本世代从未应用过的项目和 Go 世代项目保持它们较早的显示。

## 当钩子拒绝让你去找设置时

钩子拒绝并点名某个 setting 时，会把你指向 HOME 状态文件夹的钩子配置文件：`~/.moai/hook-config.toml`。如果机器上只有较旧的 `~/.moai/config` 文件，拒绝会改说把设置写到那里。这个文件开启的规则 — 项目外写入、共享检出保护等 — 列在[项目设置](/zh/workflow/project-setup/)中。

## 接下来该看哪里

[更新与恢复](/zh/setup/update/)是刷新这些部件的更新，[项目设置](/zh/workflow/project-setup/)是钩子集读取的项目 profile。
