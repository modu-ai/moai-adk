---
title: Claude Code 与 git 设置
description: MoAI 写入 Claude Code 设置、git 钩子和 HOME 的受管部件。每个部件都先以 plan 预览，再按 plan 应用，并且可以撤销。
sidebar:
  order: 3
source_blob: "5dc64ce219e19c09ce7798057736e5d3e0546522"
---

MoAI 不会悄悄修改你的宿主配置。它安装到项目或 HOME 的所有东西 — 设置键、**钩子**（宿主在固定时机运行的小命令）、git 钩子、`~/.claude` 中的路由规则和输出样式 — 都是受管部件，每个受管部件都遵循同一种形式：**plan** 预览写入，不写任何东西；**apply** 只带着预览的 digest 或令牌，原样写入预览过的集合；**revert** 依据 **receipt**（apply 写下的、记录它发布了什么的记录）撤销一次 apply。项目部件进入项目的 `.claude/settings.json` 和 `.git/hooks/`，HOME 部件进入 `~/.claude/`。大多数 apply 接受 `--permission-reference` — 你提供的一个引用，用来记录这次写入背后的用户批准；它只被记录，不被验证。

```mermaid
flowchart TD
    plan["plan 命令<br/>预览每一次写入<br/>不写任何东西"] --> apply["apply 命令<br/>只写预览过的集合<br/>带 plan 的 digest 或 token"]
    apply --> revert["revert 命令<br/>撤销一次 apply<br/>依据它的 receipt"]
```

## 项目设置

### Claude Code 设置键与拒绝规则

`moai claude-settings-plan <project>` 预览把受管键 — `outputStyle`、`statusLine`、`permissions`、`env`、`model` — 以三方合并方式写入项目 `.claude/settings.json` 的结果；请求点名任何其他键都会被拒绝。`--scope local` 改为把同样的键规划进 `.claude/settings.local.json`（Claude Code 在关联工作树里的会话也会读取这个文件）。`--keep-owned` 让请求没有点名的 MoAI 自有键保持其自有的值，所以设置一个键绝不会丢掉另一个。`moai claude-settings-apply` 写入预览；冲突的 plan 会给出一个确认令牌，凭它把现有文件保存到设置备份文件夹，并在你确认后替换冲突的键。

`moai secret-deny-plan <project>` 列出让 Claude Code 读不到项目密钥文件的 `Read` 拒绝规则，外加把 `.claudeignore` 的条目列为规则 — 每条都附有它匹配的文件和将写入的设置文件；文件只按名称匹配，绝不被打开。用 `--pick <rule>` 选择规则（可重复）；`--retire-claudeignore` 还会在 apply 的最后一步把 `.claudeignore` 移入设置备份文件夹 — 它绝不被删除。`moai secret-deny-apply` 只把选中的规则加入 `permissions.deny`：其他每个键和权限条目保持不变，原文件保留在备份文件夹里。

### MoAI 钩子集

`moai hooks-plan --host claude <project>` 预览面向 Claude Code 的 MoAI 钩子集，`moai hooks-apply` 带着预览的 digest 写入它。这个钩子集把宿主的钩子事件接到 MoAI 的运行器上：在工具调用运行前检查它的 **PreToolUse** 守卫（禁止路径检查是其中的一部分 — 见 [项目设置](/zh/workflow/project-setup/)）、会话开始时的检查，以及 observe 和验证事件。已安装的设置所调用的工作由两个内部命令完成 — `moai hook-receipt` 记录一行 receipt，`moai hook-dispatch` 执行一项钩子职责 — 你很少手动运行它们。

一条更新规则：`moai update` 重写已安装的钩子集，但绝不在这类钩子原本不存在的地方安装钩子，所以早先装过钩子集的项目要重跑 `hooks-plan` 和 `hooks-apply`（或 `moai update`）来获得更新的集合。点名某个设置的钩子拒绝，会指向 `~/.moai/hook-config.toml`，HOME 状态文件夹里的钩子配置文件（或更旧的 `~/.moai/config` 文件，当机器上只有它时）；这个文件开启的规则列在 [项目设置](/zh/workflow/project-setup/) 中。

### Git 钩子与 Go 时代的清理

`moai git-hooks-plan <project>` 预览 MoAI 在 `.git/hooks/` 中管理的 git 钩子：Go 世代的钩子（凭哈希文件和文件头识别）退役，随产品发布的 Rust 钩子文本安装到空闲的名称下，没有 MoAI 标记的钩子逐字节保持不变。`moai git-hooks-apply --confirm-git-hooks <token>` 精确执行这份预览 — 退役的钩子移到 `.git/hooks/moai-retired-<stamp>/`，绝不删除 — `moai git-hooks-revert <stamp>` 把它们放回去（只作用于这个功能安装过的钩子，或原本不存在的钩子）。

两对命令清理仍带着 Go 世代部件的项目：`moai go-hooks-plan` 和 `go-hooks-apply` 替换运行 `.claude/hooks/moai/*` 脚本的钩子条目（脚本被归档，绝不删除；其他工具的条目会让 plan 被阻止）；`moai go-settings-plan` 和 `go-settings-apply` 把 Go 的 `.moai/` 引用从 `.claude/settings.json` 中清理掉 — 精确指向 Go 脚本的状态栏或 plans 目录会被清理，而只差一个字符的值属于你，只会被点名。每一对都有各自的 `revert`。它们属于[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)。

### 守卫模式

`git-hooks-apply` 安装的 `reference-transaction` 钩子守护集成分支，即所有完成的变更加入的本地分支。如果还有别的工具或人也在这个分支上提交，项目可以放宽守卫。

| 模式 | 落地命令没有预告的集成分支变更 |
| --- | --- |
| `enforce`（默认） | 拒绝；从未设置过模式的项目保持这样 |
| `warn` | 放行，钩子在 stderr 上说明 `enforce` 原本拒绝它的原因 |
| `allow` | 只放行这样的 fast-forward：来自未设置 `CLAUDECODE` 的会话，且新提交的 committer 邮箱全部在名单上；其余一律拒绝 |

模式由项目配置 `.moai/project.yaml` 的 `work_flow.guard` 键声明。该文件的内容是 JSON：在已有的 `work_flow` 对象中加入 `guard` 对象，其他键保持不变。

```json
{
  "work_flow": {
    "flow": "next-flow",
    "integration_branch": "NeXT",
    "guard": {
      "mode": "allow",
      "committers": ["dev@example.com"]
    }
  }
}
```

`mode` 为 `enforce`、`warn` 或 `allow`，`allow` 至少需要一个 committer（最多 64 个）。名单与提交中记录的 committer 邮箱做精确匹配。这不是身份验证：任何人都可以把 committer 邮箱设成任意值，共用同一邮箱的工具都能通过。

只做声明不会改变任何东西。在守卫已安装的情况下，从主检出目录启用模式。

```sh
moai card guard-mode
moai card guard-mode --apply --plan-digest <plan_digest> --permission-reference <ref>
```

第一条命令是预览：它不写任何东西，显示当前生效的模式和声明的模式，当 apply 会带来改变时给出 `plan_digest`。第二条命令把生效模式写入仓库公共 git 目录中的 `moai/guard-mode`，钩子只从这一处读取模式。`<ref>` 是你自己给出的引用，指向这次变更背后的批准；它只被记录，不被验证。读不了的记录，或记录的分支与受守护分支不同，都按 `enforce` 处理。当声明的模式与生效模式不一致时，`moai update` 的预览会提示。

有些情况在任何模式下都拒绝：与集成分支只有大小写不同的分支名、指向它的别名或放在它位置上的符号引用，以及把别的分支改名到它上面。（`git branch -C` 和 `-c` 在任何模式下都不运行钩子。）其他检查（例如 MoAI 钩子集在 Claude Code 会话中拒绝的操作）不随模式改变。

落地命令也跟随生效模式。在 `warn` 下，只要顶端包含最后一次落地的提交，`moai card land`、`land-batch` 和 `land-sync` 就继续；在 `allow` 下，还要求其后的每个提交都来自名单上的 committer。丢掉了最后一次落地提交的顶端，在任何模式下都是 drift。以这种方式进来的提交不经过 MoAI 的审查。

要改回去，声明 `enforce`（或删掉 `guard` 键），预览后 apply。预览会列出并非由落地带来的提交（最新的 20 个），apply 接受这一个顶端，让下一次落地可以继续。

不认识守卫模式的 `moai` 会拒绝带 `work_flow.guard` 的项目配置，并继续按 enforce 运行，所以在添加这个键之前，先把使用该仓库的每台机器上的 `moai` 更新好。

### 合并 AGENTS.local.md

`moai agents-merge-plan` 预览把项目 `AGENTS.local.md` 的文本合并进 `CLAUDE.local.md` 的结果（`CLAUDE.local.md` 是 Claude Code 读取的个人文件，放在 git 之外 — plan 会报告 git 是否忽略它，没有忽略时会给出要加的忽略行）；文本落在 `CLAUDE.local.md` 的末尾，文件缺失时创建，形似凭据的行会让 plan 被阻止。`moai agents-merge-apply` 执行合并，`moai agents-merge-revert` 撤销合并。对持有 `AGENTS.md` 或 `AGENTS.local.md` 的项目，`--pick move`、`--pick leave` 或 `--pick remove-originals` 改为预览相应的选择 — 它写入的每个文件、复制的文本，以及被拒绝的原因；当某个 CLAUDE 文件 import 其中之一时，`move` 的预览还会列出它移除的每个文件和每一行。

## HOME 设置

### 基础代理

`moai agents-home-plan <home> <package> <agents>` 预览把五个 MoAI 基础代理（plan、research、impl、audit、docs — 工作流交给它们各步骤的辅助会话）安装到 `~/.claude/agents` 的结果，逐个文件回答：create、update、unchanged、preserved（你的编辑）、conflict 或 remove_blocked。`moai agents-home-apply` 安装预览过的集合，`moai agents-home-revert` 撤销一次安装。

### 路由规则

`moai home-routing-plan <home> <package>` 预览 `~/.claude` 中的 MoAI 路由文件，`~/.claude` 是启动器存放它们的唯一位置：`rules/moai.md` 和流程规则 `rules/moai-flow.md`（把每个会话指向 moai 技能的两条规则）一起规划 — create、merge、unchanged 或 conflict。`CLAUDE.md` 里残留的旧路由块，只有加上 `--remove-old-block` 才会提议移除。`moai home-routing-apply` 写入预览；`moai home-routing-revert` 撤销一次 apply。

### 输出样式

`moai home-style-plan <home> <package>` 预览 MoAI-Style **输出样式**（Claude Code 应用到自己回答上的格式规则）：Claude Code 的样式文件及其默认 `outputStyle`，各自得到 create、merge、set、unchanged、conflict、skipped 或 blocked。`moai home-style-apply` 写入它，`moai home-style-revert` 撤销一次 apply。

## 状态栏

`moai statusline` 根据标准输入中的会话 JSON 渲染 Claude Code 状态栏 — 它是唯一输出纯文本而不是 JSON 信封的 MoAI 命令，因为 Claude Code 会原样显示它的 stdout；它的退出码始终是 0。状态栏有一个 MoAI 版本项，`moai_version` 选项把它关掉。每一项都在 [状态栏](/zh/reference/statusline/) 中说明。

## 接下来去哪里

[更新与恢复](/zh/setup/update/)是刷新这些部件的更新，[项目设置](/zh/workflow/project-setup/)是钩子集读取的项目配置。
