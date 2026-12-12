---
title: 文档
description: 用户文档从 SPEC 的 Docs 小节起步，折进指南，并让翻译忠实于英语原文。
sidebar:
  order: 7
source_blob: "c4933c4c92d69b4331d0c4df87d7cf0c2b9ac937"
---

文档债从变更的说明无处可住、只能挤在提交消息里开始。MoAI 让用户文档从 SPEC 内部起步，一步一步送到读者面前。这一页把那个循环走上一圈。

## 文档从 SPEC 开始

SPEC 可以带一段面向用户的 `## Docs` 小节：写给项目读者的文字，说明这次变更对他们意味着什么。在流程的 sync 步骤里，由一个 `moai-docs` agent 写出文档修正和 SPEC 的 `## Result` — 用户文字和诚实的结果乘同一条分支走。

## 从 SPEC 到指南

- `moai docs-inbox <SPEC id>` 把 SPEC 的 Docs 小节写到 `docs/guide/_inbox/<SPEC id>.md`：一个头（SPEC id、标题、创建日期、文字的 digest）加上剥掉模板指引的正文。它是还没有被任何指南页折入的用户文字的暂存处；文件随它描述的变更一起提交。没有那段文字的 SPEC 会被拒绝、什么都不写；再跑一次写出的字节相同。
- `moai docs-status` 列出没有任何指南页点名的收件箱条目（`unfolded`），以及不在收件箱、也没被任何页面点名的带用户文字的 SPEC（`missing`）。它什么都不写。
- `moai docs-collect` 为写指南的人打印每份 SPEC 的用户文档：每块文字都带着 SPEC id、标题、状态（`folded`、`inbox`、还只是 `spec`）、创建日期和它现在的位置；`--spec <id>` 收窄到一份。已合并的页面在 front matter 的 `sources:` 列表里点名它折入的 SPEC id — 所以"已合并"是页面自己陈述的事实，不是一段记忆。

## 翻译同步

`moai docs-sync` 只读。它把每一页对照英语原文报告为 fresh、stale、missing、unstamped 或 orphaned，或者附理由标为 skipped；还检查四个 README（`README.md`、`README.ko.md`、`README.ja.md`、`README.zh.md`）与 `README.md` 共享标题层级、并互相链接。任何问题都会让报告以 exit 1 结束。

新鲜度规则看内容，不看时间：翻译是用英语页面当前的 git blob id（把行尾当 LF 读之后再比较）做出来的，才算现势；不改内容的触碰不会让任何东西变旧，而内容一变，所有翻译同时变旧。`moai docs-stamp <page>` 记录那个 id — 它把 `source_blob` 写进翻译的 front matter，不改任何其他字节，一次调用只盖一页，也是这一对里唯一写东西的命令：`docs-sync` 报告，`docs-stamp` 修记录。翻译对上原文之后再跑它。

## 站点

文档站点在 `docs-site/`，是一个 Starlight 站点（文档站点框架）：英语页面在根目录，`ko`、`ja`、`zh` 在各自的语言路径之下。你正在读的这一页，就是它英语原页中的一页；翻译由上面的循环保持同步。

## 接下来

[Spec and TDD](/zh/workflow/spec-and-tdd/) 讲 SPEC 怎么写；[Project setup](/zh/workflow/project-setup/) 记录这项工作周围卡片和笔记使用的语言。
