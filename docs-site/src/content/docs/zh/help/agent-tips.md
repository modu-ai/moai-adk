---
title: 代理编码技巧
description: 多会话并行开发并在浏览器中检查的示例 — 一个 Leader 窗口，多个代理窗口。
sidebar:
  order: 3
source_blob: "30dcd932d636166a924d3e1aadbd386a53798dc1"
---

## 多会话并行开发，并在浏览器中检查

这是环境与权限都准备好之后的流程示例。MoAI 不会替你搭建这些环境，本页的任何内容也不会自行运行。

其中一个窗口是 leader（`moai cc -l`，会话 `leader-<project name>`），其余每个窗口是一条 lane（`moai cc -a`，会话 `agent-<english name>`）。之后的流程并行进行：

1. leader 用跨会话消息把每张卡片交给一条 lane；卡片带有评判它所用的验收标准。
2. 各条 lane 在不重叠的写范围内，在自己的工作树中并行实现，并且只提交 — lane 从不推送，也不开 pull request。
3. 每条 lane 用 READY 备注提交它的 head 提交，由作者之外的另一个会话评审这个确切的 head；完成的页面与改动可以在浏览器中查看。
4. leader 把通过评审的 head 落地到本地集成分支，一次一个，或一次 2 到 4 个。

![Orca 画面中一个 Leader 窗口与四个代理窗口并排的布局](../../../../assets/orca-parallel-sessions.png)

*标签是后加的，窗口内容已打码。*
