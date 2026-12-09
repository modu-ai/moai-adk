---
title: 代码索引与搜索
description: 构建代码地图索引，读取地图和图，搜索内容，并把文件范围连同 digest 一起打包。
sidebar:
  order: 6
source_blob: "1df2ba7c2a408d6a7215732ff86e4cb12fdbc897"
---

**代码地图**是 MoAI 为项目的文件和符号构建的索引。用 `index-build` 构建一次；这里的其余命令都只读取。地图旁边，`context-bundle` 和 `context-verify` 把文件范围连同 digest 一起打包，会话借此携带自己读过什么的证据。除了接受路径的 `atlas-tag-scan`，每个命令都从标准输入读取请求（一个带类型的 JSON 请求，每个命令对应一种形式）。

```mermaid
flowchart TD
    build["index-build<br/>发布一个 generation"] --> status["index-query<br/>fresh、stale、partial<br/>或 unavailable"]
    build --> atlas["atlas-map、atlas-graph"]
    build --> search["search<br/>路径、符号、文本"]
    scan["atlas-tag-scan<br/>读取文件或文件夹中的<br/>标记"]
    bundle["context-bundle<br/>带 digest 的范围"] --> verify["context-verify<br/>与文件重新核对"]
```

## 构建并检查索引

`moai index-build <project>` 构建一个索引 **generation**（地图的一份不可变快照）：它扫描被跟踪的文件，暂存一个 manifest 目录，再通过原子指针切换发布；构建失败时保留上一个 generation，并把结果标为 partial。`moai index-query <project>` 是只读的状态检查：它解析已发布的 generation，回答 `fresh`、`stale`、`partial` 或 `unavailable` 之一，并附上检测到的变化 — 新增、删除、修改、未跟踪的新文件、分支切换。

## 读取地图

- `moai atlas-map <project>`：针对请求的路径或目录前缀，返回已发布 generation 的地图记录 — 文件节点和标记节点、它们之间的 `annotated_by` 边，以及缺少覆盖的位置；读不到任何索引记录时回答 `unavailable`。
- `moai atlas-graph <project>`：在同一批记录上，从你点名的节点 id 出发做有跳数限制的遍历；同样回答 `unavailable`。
- `moai atlas-tag-scan <path>`：扫描文件或目录中的 `@MOAI:` 和 `@MX:` 标记。两种标记命名空间规范化为同一种节点形式；重复项只做诊断，不写入任何东西。

## 搜索与打包

`moai search <project>` 搜索路径、符号和文本。它先试精确路径，再在已发布的索引 generation 上做字面匹配（没有已发布的 generation 时，在被跟踪的文件上）；每条结果都带有来源引用。这个搜索不以向量为先：没有 embedding 搜索，带类型的边这一步会报告为 unavailable。

`moai context-bundle <project>` 在预算范围内，把请求的文件范围连同 digest 一起打包。bundle 是证据：它记录读取者看过哪些文件的哪些范围。`moai context-verify <project>` 把 bundle 的范围与文件现在的样子重新核对。

## 接下来去哪里

[检查](/zh/workflow/verify/)是找到代码之后验证改动的方式，[命令](/zh/reference/commands/)按分组列出每一个命令。
