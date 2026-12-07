---
title: 密钥与模型
description: 把 GLM 密钥存入保险库，选择一次启动使用哪个密钥，并撤销更新所做的改动。
sidebar:
  order: 2
source_blob: "2b0eb7c57a9f6fb4ba736848b08840d817e48141"
---

MoAI 可以通过同一个 Claude Code 启动器运行 GLM（z.ai）会话，命令是 `moai glm`。如果你要注册 z.ai，可以使用[推荐链接](https://z.ai/subscribe?ic=1NDV03BGWU)。这个推荐链接及其带来的推荐额度，都用于 moai-adk 的开源开发。z.ai 也有免费模型（GLM-4.7-Flash、GLM-4.5-Flash），参见 [z.ai 定价](https://docs.z.ai/guides/overview/pricing)。

GLM 密钥保存在本机 moai 自己的密钥保险库（`~/.moai/vault`）中。密钥名称和项目绑定只存放在保险库里，不会提交到任何仓库。没有任何命令会打印密钥的值、长度或指纹，唯一的例外是 `key-helper`：它只向非终端的标准输出，把密钥交给 Claude Code 的 `apiKeyHelper`。

密钥命令有 `key-set`、`key-use`、`key-which` 和 `key-list`，另有 `key-status` 和 `key-helper`；都以 `moai <命令>` 的形式运行。

## 本页内容

- 保存 GLM 密钥并给它命名
- 把项目绑定到具名密钥
- 查看一次启动使用哪个密钥
- 在不显示密钥的前提下检查、列出和删除密钥
- 移动或重命名项目文件夹会发生什么
- 导入旧的密钥文件，以及撤销更新所做的密钥操作和模型保存

## 保存密钥

`moai key-set glm` 把 GLM 密钥存入保险库。值可以在隐藏提示符处输入（`moai key-set glm --prompt`），也可以从标准输入读取（`moai key-set glm < key.txt`）；提示符会隐藏输入，所以你键入的内容不会回显。`moai key-set glm --shared` 保存所有项目共用的密钥，也就是启动自己没有密钥时回退使用的共享条目。

## 给密钥命名

`moai key-set glm --name work --prompt` 以名称 `work` 保存密钥。有了具名密钥，同一台机器上的不同项目可以使用不同的密钥。

## 绑定项目

在项目文件夹中运行 `moai key-use glm work`，该项目之后就使用以 `work` 保存的密钥。`moai key-use glm --clear` 移除绑定，但不会删除已保存的密钥。

## 一次启动使用哪个密钥

`moai key-which glm` 会说明在当前文件夹启动 `moai glm` 时使用哪个密钥，以及它的来源。环境变量 `ANTHROPIC_AUTH_TOKEN` 优先：设置了它，启动就使用它，不读取保险库；这时 `key-which glm` 还会给出被该变量绕过的保险库选择，也就是在没有该变量时保险库会选的来源和绑定的名称。

## 选择顺序

1. 环境变量 `ANTHROPIC_AUTH_TOKEN`
2. 项目绑定的名称（`moai key-use glm`）
3. 项目自己的保险库条目
4. 共享条目（`moai key-set glm --shared`）

如果启动选中了项目绑定的名称，而该密钥不存在或无法读取，启动就会停止。它不会回退到别的密钥；请先重新记录该密钥，或设置共享密钥，再启动。

## 检查、列出和删除密钥

`moai key-status glm` 报告选择顺序所选条目的状态，不显示密钥。`key-status glm --shared` 检查共享条目，`key-status glm --name <name>` 检查某个具名条目。在有绑定的项目里，答复会给出绑定的密钥名称，并指向 `moai key-which glm`，由它说明一次启动用哪个密钥。`moai key-list glm` 列出所有已保存的具名 glm 密钥，附带条目状态和绑定到它的项目文件夹；读不出的记录会被报告，不会被悄悄跳过。两个命令都不显示密钥的值、长度或指纹。

`moai key-remove glm` 只报告将要删除什么；`moai key-remove glm --yes` 才会删除。`--shared` 和 `--name <name>` 用来选择共享条目或某个具名密钥。删除具名密钥时，答复还会列出绑定到该名称的项目，它们的绑定保持不变：绑定了已删除密钥的项目，在拿到别的密钥之前，下次启动都会停止。保险库的机器密钥和任何旧的密钥文件都不会被触碰。

## 文件夹被移动的警告

保险库把项目密钥和绑定放在一个以项目名称生成的文件夹之下。重命名或移动主项目文件夹，会改变解析到的保险库文件夹，于是启动会回退到共享密钥，或者找不到密钥。如果名称前缀相同、十六进制部分不同的同级保险库文件夹里存有密钥或绑定，`moai key-which glm` 和启动器就会发出警告：可能是该文件夹以前的名称，也可能这个文件夹是同一项目的另一份克隆。可能性就这两种。警告会给出重新记录密钥的命令：`moai key-use glm <name>`，共享密钥则用 `moai key-set glm --shared`。

## 导入旧的密钥文件

存放在普通文件里的密钥，分两步进入保险库。`moai key-import-plan glm` 预览导入（哪个文件，导入到哪个目标文件夹），从不打印值，也不写入任何东西。`moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm` 把预览过的文件里的密钥复制进保险库；回读必须一致，旧文件保留不动。两个命令都可以加 `--shared`，改为导入共享条目而不是项目条目。

## 撤销更新所做的改动

两个命令可以撤销一次已确认的 `moai update`，各自从该次更新打印的 receipt id 开始。

- `moai keys-revert --receipt <keys-id> --permission-reference <ref> ~` 删除更新导入的保险库条目，前提是该条目仍是更新写入的内容；之后被改动过的条目会被跳过并点名。原始密钥文件绝不会被触碰。
- `moai models-revert --receipt <models-id> --permission-reference <ref> ~` 把启动器设置文件恢复成更新的模型保存所记下的样子：保存前的文本逐字节还原，原本没有文件就恢复为没有文件。之后被改动过的文件原样保留并点名。

## GLM 路径上不能用的功能

`moai glm` 会话通过 z.ai 网关连到 Claude Code。Claude Code 的一些功能需要网关没有提供的东西。其中一部分功能，Claude Code 仍然把工具列在清单里，所以看得到的工具不一定能用。GLM 路径上不能用的有：

- 发布 Artifact
- claude.ai 连接器
- Code Mode
- advisor
- 网页抓取（web-fetch）子代理
- 网关的 WebSearch
- Remote Control
- 频道
- Chrome
- 语音听写

Remote Control 和语音听写需要 claude.ai 身份，而 GLM 会话没有。这份清单只作为本页的文字维护，没有命令在运行时检查它。

## beta 开关

启动器会为 GLM 会话设置 `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`。它去掉网关会拒绝的 Anthropic beta 请求头。同一个开关还会一并关掉四样东西：

- 上下文管理
- 工具 schema 里的 beta 字段
- 结构化输出的格式字段
- MCP 工具搜索

Claude Code 2.1.304 及以上版本在网关拒绝上下文管理字段时，会自己去掉这些字段重试。

## 模型与 effort

一个会话以什么模型和 effort 启动，是启动器的选择，不是密钥设置。默认值以及覆盖它们的参数见[会话](/zh/setup/sessions/)。
