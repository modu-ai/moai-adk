---
title: 文档
description: 收集每个 SPEC 的用户文档，并入指南，并让译文保持同步。
sidebar:
  order: 7
source_blob: "11e0318edd5619b344227edcfa13ca8f88e700a1"
---

SPEC 可以带有面向用户的 `## Docs` 小节：写给项目读者的文字，说明这个变更对他们意味着什么。docs 命令把这段文字从 SPEC 搬进指南，并让译文与其英文原文保持一致。在工作流的 sync 步骤里，一个 `moai-docs` 代理负责写文档修正和 SPEC 的 `## Result`。

## 从 SPEC 到指南

```mermaid
flowchart TD
    spec["SPEC 带有<br/>面向用户的 Docs 小节"] --> inbox["docs-inbox 把它写入<br/>docs/guide/_inbox"]
    inbox --> status["docs-status 列出收件箱条目<br/>和尚未并入的 SPEC 文档"]
    status --> guide["指南页面的 sources 里<br/>写明已并入的 SPEC id"]
    collect["docs-collect 打印<br/>每个 SPEC 的用户文档"] --> guide
```

- `moai docs-inbox <SPEC id>` 把 SPEC 的 Docs 小节写入 `docs/guide/_inbox/<SPEC id>.md`：包括头部（SPEC id、标题、创建日期、文本的摘要）以及去掉模板提示后的文字。它是还没有任何指南页面并入的用户文字的存放处。该文件要与它所描述的变更一同提交。再次运行会写出同样的字节。对没有这段文字的 SPEC，它拒绝并且什么也不写。
- `moai docs-status` 列出所属 SPEC 没有被任何指南页面点名的收件箱条目（`unfolded`），以及有用户文字、却既不在收件箱里也没被任何页面点名的 SPEC（`missing`）。已并入的页面在其 front matter（文件顶部的元数据块）的列表 `sources:` 中记下它并入的 SPEC id，所以"已并入"是页面自己陈述的事实，而不是靠记忆。它不写任何东西。
- `moai docs-collect` 为写指南的人打印每个 SPEC 的用户文档：每个块带有 SPEC id、标题、状态、创建日期，以及它所处的位置，即 `folded`（某个页面在 `sources:` 里点了它的名）、`inbox`，或者仍然只在 `spec` 里。`moai docs-collect --spec <id>` 把输出收窄到一个 SPEC。它只读，不写任何东西。

## 让译文保持同步

`moai docs-sync` 只读。它对照英文原文，把每个页面报告为 fresh、stale、missing、unstamped 或 orphaned，或者附上原因跳过。它还检查四个项目 README（`README.md`、`README.ko.md`、`README.ja.md`、`README.zh.md`）具有 `README.md` 的标题层级，并且彼此链接。只要有任何问题，报告就以退出码 1 失败。

新鲜度规则基于内容，而不是时间：译文基于英文页面当前的 git blob id（把行尾按 LF 读取后比较的内容 id）生成时，才算是最新的，所以没有改变内容的 touch 不会让任何东西过期，而内容一变，所有译文会同时过期。

`moai docs-stamp <page>` 记录这个 id：它把 `source_blob`，即译文所依据的英文页面的 git blob id，写入译文的 front matter，不改动其他任何字节。它每次只盖一个页面，而且这一对命令里只有它会写东西：`docs-sync` 负责报告，`docs-stamp` 负责修正记录。译文与原文一致之后再运行它。

## 站点

文档站点位于 `docs-site/`，是一个 Starlight 站点（一种文档站点框架），英文页面在根目录，`ko`、`ja` 和 `zh` 在各自的语言路径下。你正在读的这一页是它的英文源页面之一；它的译文通过上面的循环保持同步。

## 接下来

[Spec 与 TDD](/zh/workflow/spec-and-tdd/)讲 SPEC 怎么写，[项目设置](/zh/workflow/project-setup/)记录围绕这项工作的卡片和备注使用的语言。
