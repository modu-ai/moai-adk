---
title: 文档
description: 收集每份 SPEC 的用户文档，合并进指南，并让译文与原文保持同步。
sidebar:
  order: 7
source_blob: "1348c70bfad1e87696f13dcfd761e38a3d9463f9"
---

每份新 SPEC 都带一个面向用户的 `## Docs` 段落 — 为项目读者而写的文字，说明这个变更对他们意味着什么。docs 命令把这段文字从 SPEC 移入指南，并让译文忠实于英文原文。

## 从 SPEC 到指南

```mermaid
flowchart TD
    spec["每份 SPEC 都带有<br/>用户 Docs 段落"] --> inbox["docs-inbox 把它写入<br/>docs/guide/_inbox"]
    inbox --> status["docs-status 列出 inbox 条目<br/>和尚未合并的 SPEC 文档"]
    status --> guide["指南页面带有 sources<br/>列明它们并入的 SPEC id"]
    collect["docs-collect 打印<br/>每份 SPEC 的用户文档"] --> guide
```

- `moai docs-inbox` 把一份 SPEC 的 Docs 段落写入 `docs/guide/_inbox/<SPEC id>.md` — 还没有被任何指南页面并入的用户文字先放在这里。
- `moai docs-status` 列出 inbox 条目和尚未进入指南的 SPEC 文档。已合并的页面在 `sources:` 中携带它并入的 SPEC id — 这是它 frontmatter（文件顶部的元数据块）里的一个列表 — 因此“已合并”是页面自己陈述的事实，而不是靠人记住的事。
- `moai docs-collect` 为写指南的人打印每份 SPEC 的用户文档：每个块都带 SPEC id、标题、状态及其所处位置 — `folded`（某个页面在 `sources:` 里点名了它）、`inbox`，或仍只在 `spec` 里。`moai docs-collect --spec <id>` 把输出收窄到一份 SPEC。它只读，不写任何东西。

## 让译文保持同步

`moai docs-sync` 只读，并对照英文原文报告四类问题 — **缺失**（missing）、**过时**（stale）、**未盖章**（unstamped）和**孤儿**（orphaned）译文。它还检查四个项目 README（`README.md`、`README.ko.md`、`README.ja.md`、`README.zh.md`）保持相同的段落框架。任何问题都会让命令以退出码 1 失败。

新鲜度规则基于内容而非时间：只有当译文所依据的正是英文页面当前的 git blob id — 内容的 id，在把行尾统一为 LF 之后比较 — 时，它才算最新。因此不改变内容的触碰不会让任何译文过时，而一次内容变更会立刻让所有译文过时。

`moai docs-stamp` 记录这个 id：它把 `source_blob` — 译文制作时所依据英文页面的 git blob id — 写入译文的 frontmatter。它每次调用只给一个页面盖章，而且是这对命令中唯一会写入的 — `docs-sync` 报告问题，`docs-stamp` 修正记录。

## 文档站点

文档站点位于 `docs-site/` — 一个 Starlight 站点（一个文档站点框架），英文页面在根路径，`ko`、`ja` 和 `zh` 在各自的语言路径下。你正在读的这个页面是它的一篇译文；译文由上面的循环与英文源页面保持同步。

## 接下来该看哪里

[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)说明 `## Docs` 段落在 SPEC 中的位置，[项目设置](/zh/workflow/project-setup/)则记录这项工作周边的卡片和备注所使用的语言。
