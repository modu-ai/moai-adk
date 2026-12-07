---
title: Claude Code 与 git 设置
description: MoAI 写入 Claude Code 设置、git 钩子和 HOME 的受管部件。每个部件都先用 plan 预览，再按 plan 应用，并且可以撤销。
sidebar:
  order: 3
source_blob: "a162fb6519188a6e96e6130cf2ea91122ce1a76c"
---

MoAI 不会悄悄修改你的宿主配置。它安装到项目或 HOME 的所有东西（设置键、**钩子**（宿主在固定时机运行的小命令）、git 钩子、`~/.claude` 中的路由规则和输出样式）都是受管部件，每个受管部件都遵循同一种形式：**plan** 预览写入，不写任何东西；**apply** 原样写入预览过的集合，且只在带有预览的 digest 或 token 时才写；**revert** 依据 **receipt**（apply 留下的、记录它发布了什么的文件）撤销一次 apply。

```mermaid
flowchart TD
    plan["plan 命令<br/>预览每一次写入<br/>不写任何东西"] --> apply["apply 命令<br/>只写预览过的集合<br/>带 plan 的 digest 或 token"]
    apply --> revert["revert 命令<br/>撤销一次 apply<br/>依据它的 receipt"]
```

部件按写入位置划分：项目部件写入项目的 `.claude/settings.json` 和 `.git/hooks/`，HOME 部件写入 `~/.claude/`。大多数 apply 接受 `--permission-reference`，这是你提供的一个引用，用来记录这次写入背后的用户批准；它只会被记录，不会被验证。

## 项目设置

### Claude Code 设置键

`moai claude-settings-plan <project>` 预览把受管的键（`outputStyle`、`statusLine`、`permissions`、`env`、`model`）以三方合并的方式写入项目 `.claude/settings.json` 的结果；请求中出现其他键会被拒绝。`--scope local` 改为把同样的键规划到 `.claude/settings.local.json`（Claude Code 在关联工作树的会话中也会读取这个文件）。`--keep-owned` 让请求中没有点名的 MoAI 自有键保持其自有的值，因此设置一个键不会丢掉另一个。`moai claude-settings-apply` 写入预览过的内容；遇到冲突时，plan 会给出一个确认 token，凭它把现有文件保存到设置备份文件夹，并在你确认后替换冲突的键。

### 密钥文件的 Read 拒绝规则

`moai secret-deny-plan <project>` 列出能让 Claude Code 读不到项目密钥文件的 `Read` 拒绝规则（对匹配的文件拒绝 Read 工具的权限规则），也把 `.claudeignore` 的条目列为规则，每条都附有它匹配的文件和将写入的设置文件。文件只按名称匹配，不会被打开。用 `--pick <rule>` 选择规则（可重复）；加上 `--retire-claudeignore`，apply 的最后一步还会把 `.claudeignore` 移入设置备份文件夹，不会删除它。`moai secret-deny-apply` 只把选中的规则加入 `permissions.deny`：其他键和权限条目保持不变，原文件保存在备份文件夹里。

### MoAI 钩子集

`moai hooks-plan --host claude <project>` 预览面向 Claude Code 的 MoAI 钩子集，`moai hooks-apply` 带着预览的 digest 把它写入。这个钩子集把宿主的钩子事件接到 MoAI 的运行器上：在工具调用执行前检查它的 **PreToolUse** 守卫（禁止路径检查是其中的一部分，见[项目设置](/zh/workflow/project-setup/)）、会话开始时的检查，以及 observe 和验证事件。已安装的设置所调用的工作由两个内部命令完成：`moai hook-receipt` 根据宿主的钩子输入记录一行 receipt，`moai hook-dispatch` 执行一项 MoAI 钩子职责并输出宿主的原生应答。你几乎不需要手动运行它们。`moai hooks-revert --receipt <id>` 依据 receipt 撤销一次已确认的更新所应用的钩子层。

有一条更新规则需要知道：`moai update` 会重写已安装的钩子集，但不会在没有钩子的地方新装钩子。早先装过钩子集的项目，要重新运行 `hooks-plan` 和 `hooks-apply`（或 `moai update`）来获得新的钩子集。

### Git 钩子

`moai git-hooks-plan <project>` 预览 MoAI 在 `.git/hooks/` 中管理的 git 钩子：凭哈希文件和文件头识别出的 Go 世代钩子会退役，随产品发布的 Rust 钩子文本安装到空闲的名称下，没有 MoAI 标记的钩子则逐字节保持不变。`moai git-hooks-apply --confirm-git-hooks <token>` 精确执行这份预览：退役的钩子移到 `.git/hooks/moai-retired-<stamp>/`，不会被删除。`moai git-hooks-revert <stamp>` 把它们放回去（只作用于这个功能装过的钩子，或原本不存在的钩子）。

### Go 世代的清理

有两对命令用来清理仍带着 Go 世代部件的项目：`moai go-hooks-plan` 和 `go-hooks-apply` 替换运行 `.claude/hooks/moai/*` 脚本的钩子条目（脚本会归档而不会删除，其他工具的条目会让 plan 被阻止）；`moai go-settings-plan` 和 `go-settings-apply` 把 Go 的 `.moai/` 引用从 `.claude/settings.json` 中清理掉。精确指向 Go 脚本的状态栏或 plans 目录会被清理，而差一个字符的值属于你自己，只会被点名。每一对都有各自的 `revert`。这些清理属于离开 Go 世代的工作，见[从 Go 世代迁移](/zh/start/migrate-from-go/)。

### 合并 AGENTS.local.md

`moai agents-merge-plan` 预览把项目 `AGENTS.local.md` 的文本合并进 `CLAUDE.local.md` 的结果。`CLAUDE.local.md` 是 Claude Code 读取的个人文件，放在 git 之外；plan 会报告 git 是否忽略它，没有忽略时会给出要加的忽略行。文本追加到 `CLAUDE.local.md` 的末尾，文件不存在时会创建，看起来像凭据的行会让 plan 被阻止。`moai agents-merge-apply` 执行合并，`moai agents-merge-revert` 撤销合并。对于有 `AGENTS.md` 或 `AGENTS.local.md` 的项目，`--pick move`、`--pick leave` 或 `--pick remove-originals` 会改为预览相应的选择：它写入的每个文件、复制的文本，以及被拒绝的原因。如果某个 CLAUDE 文件 import 了其中之一，`move` 的预览还会列出它要删除的文件和行（`import-lines`）。当项目里是 Go 世代的 `CLAUDE.md` 时，只有 `remove-originals` 或 `move` 可能成为 ready，其他选择一律显示为 `blocked`。

## HOME 设置

### 基础代理

`moai agents-home-plan <home> <package> <agents>` 预览把五个 MoAI 基础代理（plan、research、impl、audit、docs，即工作流用来分担各步骤的辅助会话）安装到 HOME 的宿主代理文件夹（`~/.claude/agents`）的结果。预览逐个文件给出 create、update、unchanged、preserved（你自己修改过的文件）、conflict 或 remove_blocked。`moai agents-home-apply` 安装预览过的集合，`moai agents-home-revert` 撤销一次安装。

### 路由规则

`moai home-routing-plan <home> <package>` 预览 `~/.claude` 中的 MoAI 路由文件。`~/.claude` 是启动器存放这些文件的唯一位置。`rules/moai.md` 和流程规则 `rules/moai-flow.md`（让每个会话都指向 moai 技能的两条规则）一起规划，结果是 create、merge、unchanged 或 conflict。`CLAUDE.md` 里残留的旧路由块，只有加上 `--remove-old-block` 才会被提议删除，未写入的宿主文件夹会连同原因一起列出。`moai home-routing-apply` 写入预览过的内容，`moai home-routing-revert` 撤销一次 apply。

### 输出样式

`moai home-style-plan <home> <package>` 预览 MoAI-Style **输出样式**（Claude Code 用于其回答的格式规则）。预览对象是 Claude Code 的样式文件及其默认的 `outputStyle`，各自得到 create、merge、set、unchanged、conflict、skipped 或 blocked。`moai home-style-apply` 写入，`moai home-style-revert` 撤销一次 apply。

## 状态栏

`moai statusline` 根据标准输入中的会话 JSON 渲染 Claude Code 状态栏。Claude Code 会原样显示该命令的 stdout，所以它是唯一输出纯文本而不是 JSON 信封的 MoAI 命令，退出码始终为 0。状态栏有一个 MoAI 版本项，可以用 `moai_version` 选项关闭。每一项都在[状态栏](/zh/reference/statusline/)中说明。

## 当钩子拒绝指向某个设置时

点名某个设置的钩子拒绝，会指向 HOME 状态文件夹里的钩子配置文件 `~/.moai/hook-config.toml`。如果机器上只有旧的 `~/.moai/config` 文件，拒绝会改为让你把设置写到那里。靠这个文件开启的规则（项目外写入、共享检出保护等）列在[项目设置](/zh/workflow/project-setup/)中。

## 接下来

[更新与恢复](/zh/setup/update/)是刷新这些部件的更新，[项目设置](/zh/workflow/project-setup/)是钩子集读取的项目配置。
