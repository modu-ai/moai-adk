---
title: 代码索引与搜索
description: 构建代码地图索引，读取地图与图，搜索它，并把文件范围连同 digest 打包。
sidebar:
  order: 6
source_blob: "080f4899191316e1100c15a832d29ba35581984f"
---

**代码地图**是 MoAI 为项目文件和符号构建的索引。你只需构建一次，之后对它的每次查询都是只读的；它旁边还有两个命令把文件范围连同 digest 打包，让会话能带着自己读过什么的证据。所有这些命令都从标准输入接收请求（一个有类型的 JSON 请求，每个命令一种 — 各自的 `--help` 展示形状），且不写入任何东西。

```mermaid
flowchart LR
    build["index-build<br/>发布一个 generation"] --> status["index-query<br/>fresh、stale、partial<br/>或 unavailable"]
    build --> atlas["atlas-map, atlas-graph,<br/>atlas-tag-scan"]
    build --> search["search<br/>路径、符号、文本"]
    bundle["context-bundle<br/>带 digest 的范围"] --> verify["context-verify<br/>对照文件复查"]
```

## 构建并检查索引

`moai index-build <project>` 构建一个索引 **generation**（地图的一份不可变快照）：它扫描被跟踪的文件，暂存一个 manifest 目录，然后以原子指针交换发布 — 读者要么看到旧的 generation，要么看到新的，绝不会看到写了一半的。失败的构建保留上一个 generation，并把结果标记为 partial。

`moai index-query <project>` 是只读的状态检查：它解析已发布的 generation，并回答 `fresh`、`stale`、`partial` 或 `unavailable` 之一，同时给出它检测到的变更 — 新增、删除、修改、未跟踪的新文件、分支切换。在一次大合并或分支切换之后，告诉你是否需要重建的就是这个命令。

## 读取地图

- `moai atlas-map <project>` — 已发布 generation 中所请求路径或目录前缀的地图记录：文件与标签节点、它们的 `annotated_by` 边，以及覆盖缺失的位置。
- `moai atlas-graph <project>` — 从你点名的节点 id 出发，在同一批记录上做限跳数的游走：一个符号连接到什么，向外走几步，而不遍历整张图。
- `moai atlas-tag-scan <path>` — 在文件或目录中扫描 `@MOAI:` 和 `@MX:` 标签标记。两个标记命名空间都归一化为同一种节点形状；重复会被诊断出来，且不写入任何东西。

## 搜索

`moai search <project>` 搜索路径、符号和文本。它先尝试精确路径，然后在已发布的索引 generation 上做字面匹配 — 没有已发布的 generation 时则在被跟踪的文件上做 — 每个结果都带一条来源引用，因此关于代码的主张能指向展示它的那一行。它是字面搜索，不是向量（embedding）搜索；带类型的边这一步报告为不可用。

## bundle

`moai context-bundle <project>` 在大小预算内把请求的文件范围连同 digest 打包。一个 bundle 就是证据：它精确记录读者看过哪些文件的哪些范围，每个范围都带一份字节 digest。`moai context-verify <project>` 按文件现状复查一个 bundle 的范围 — 自那之后文件变了的范围不再匹配，会话就是这样发现自己证据过时的。

## 接下来该看哪里

[检查](/zh/workflow/verify/)说明找到代码之后如何验证一个变更，[命令](/zh/reference/commands/)按组列出每个命令。
