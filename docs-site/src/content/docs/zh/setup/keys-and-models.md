---
title: 密钥与模型
description: 把 GLM 密钥存入保险库，把项目绑定到一个密钥或一组密钥，查看一次启动会使用哪个密钥，处理 429，并在文件夹移动后重新记录。
sidebar:
  order: 2
source_blob: "bec0010ef1c18f453099d83ceb4a51c45b9970d9"
---

`moai glm` 在 z.ai GLM 上运行一个 Claude Code 会话，每个 GLM 会话都需要密钥。如果你被密钥卡住，本页用几条命令帮你解除：存入密钥（`key-set`）、把项目绑定到它（`key-use`）、查看一次启动会使用哪个密钥（`key-which`），以及检查或列出已存的内容（`key-status`、`key-list`）；文件夹被移动的修法见下文。如果你要注册 z.ai，可以使用[推荐链接](https://z.ai/subscribe?ic=1NDV03BGWU)；它带来的推荐额度用于资助 moai-adk 的开源开发。z.ai 也有免费模型（GLM-4.7-Flash、GLM-4.5-Flash）；参见 [z.ai 定价](https://docs.z.ai/guides/overview/pricing)。

GLM 密钥保存在本机 moai 自己的密钥保险库（`~/.moai/vault`）中。密钥名称和项目绑定只存放在保险库里，绝不提交到任何仓库。没有任何命令会打印密钥的值、长度或指纹；唯一的例外是 `key-helper`：它把密钥交给 Claude Code 的 `apiKeyHelper`，输出到非终端的标准输出。

## 存入密钥

`moai key-set glm` 把 GLM 密钥加密存入保险库。值可以在隐藏提示符处给出（`moai key-set glm --prompt`），也可以从标准输入给出（`moai key-set glm < key.txt`）；提示符关闭回显读取值，你键入的内容从不回显，脚本走的是标准输入这条路。`moai key-set glm --shared` 存入所有项目共用的密钥：启动在自己没有密钥时回退使用的共享条目。`moai key-set glm --name work --prompt` 以名称 `work` 存入密钥，同一台机器上的不同项目可以使用不同的密钥。

## 绑定项目

在项目文件夹里运行 `moai key-use glm work`：该项目之后使用以 `work` 存入的密钥。逗号分隔的列表绑定的就是一组密钥。`moai key-use glm a,b` 让每次新的 `moai glm` 启动在本机运行中的会话数最少的那些名称里随机挑选一个。计数是本机范围的：每次启动在宿主运行期间都持有一条按会话的记录，本机上的项目一起计数，这组密钥自己就把启动分散开了。运行中的会话绝不更换密钥 — 挑选发生在启动时。`moai key-status glm` 显示绑定的名称和运行中的数量、挑选方式，而不是单个的下一个挑选。在本次更新之前启动的会话在被重新启动之前按 0 计数 — 安装后请把保持打开的 GLM 会话重新启动一次。`moai key-use glm --clear` 移除绑定；它不删除已存入的密钥。

## 一次启动使用哪个密钥

`moai key-which glm` 会说明从当前文件夹启动 `moai glm` 时从哪里取密钥。这组密钥时，它会显示候选和运行中的数量、挑选方式。`moai glm --key <name>` 仅为这一次启动覆盖分摊：它恰好使用那个具名密钥，并像其他启动一样持有该密钥的 live 记录（带 `--key` 的 `moai cc` 启动会被拒绝 — 具名密钥是 GLM 的功能）。启动解析密钥的顺序（环境变量也优先于 `--key`）：

1. 环境变量 `ANTHROPIC_AUTH_TOKEN` — 设置了它，启动就使用它，不读取保险库；`key-which glm` 还会说明被该变量绕过的保险库选择
2. 绑定到项目的名称（`moai key-use glm`）
3. 项目自己的保险库条目
4. 共享条目（`moai key-set glm --shared`）

选中项目绑定名称的启动，在该密钥不存在或无法读取时会停止 — 它绝不回退到别的密钥。启动之前，先重新记录该密钥，或设置共享密钥。

## 启动被限流（429）时

GLM 以 HTTP 429 应答时带着一个内部代码，由这个代码决定对策。`[1302]` 是一时的请求拥挤：那一刻是另一个会话或请求占着同一个密钥，额度并不是问题 — 用 `moai glm` 启动的会话带有重试看门狗，等拥挤退去再重试（等待上限默认为 30 分钟）。`[1308]` 和 `[1310]` 表示该密钥的用量已用尽 — 它的 5 小时或每周、每月上限；重试无法解除，等待到达上限会结束请求，会话会显示指引。把用尽的密钥从绑定中去掉后重新绑定（`moai key-use glm a,c,d`）并重新启动；`moai glm -a -r <session id> --name agent-<name> --key <other name>` 在新密钥上继续同一段对话。z.ai 的高峰时段是周一至周五 14:00–18:00 UTC+8，重置时间也按这个时钟，见 [z.ai 开发者文档](https://docs.z.ai/devpack/overview)及其 [FAQ](https://docs.z.ai/devpack/faq)。

`moai glm` 会话把同时运行的子代理和工作流代理各限制为 4 个（`CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS`、`CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS`）。重试看门狗及其 30 分钟的等待上限同样是默认值（`CLAUDE_CODE_RETRY_WATCHDOG`、`CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS`）。这四个变量中，启动时的 shell 里已经设了非空值的沿用该值，启动时会指出变量名；空值视为未设置。设置文件 `env` 块里写的值优先于启动器注入的值。

## 文件夹被移动的警告

保险库把项目密钥和绑定放在一个以项目名称生成的文件夹之下。重命名或移动主项目文件夹，会改变解析到哪个保险库文件夹，于是启动回退到共享密钥，或者找不到密钥。当名称前缀相同、十六进制部分不同的同级保险库文件夹里存有密钥或绑定时，`moai key-which glm` 和启动器会发出警告：该文件夹可能用过别的名字，也可能这个文件夹是同一项目的另一份克隆。用 `moai key-use glm <name>` 重新记录密钥，共享密钥则用 `moai key-set glm --shared`。

## 检查、列出和删除

- `moai key-status glm` 报告选择顺序所选条目的状态 — 它存在、完好且可解密 — 而不显示密钥。`key-status glm --shared` 检查共享条目，`key-status glm --name <name>` 检查某个具名条目。
- `moai key-list glm` 列出每个已存入的具名 glm 密钥，附带条目状态和绑定到它的项目文件夹；读不出的记录会被报告，绝不悄悄跳过。
- `moai key-remove glm` 只报告将要删除什么；`moai key-remove glm --yes` 才会删除。`--shared` 和 `--name <name>` 选择共享条目或某个具名密钥。删除具名密钥时，它的项目绑定保持原位：绑定了已删除密钥的项目，在拿到另一个密钥之前，下次启动会停止。保险库的机器密钥和任何旧的密钥文件绝不会被触碰。

## 导入旧的密钥文件，撤销一次更新

存放在普通文件里的密钥，分两步进入保险库。`moai key-import-plan glm` 预览导入（哪个文件，导入到哪个目标文件夹），从不打印值，也不写入任何东西。`moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm` 把预览过的文件里的密钥复制进保险库；回读必须一致，旧文件保留。两个命令都可以加 `--shared`，改为导入共享条目而不是项目条目。

两个命令可以撤销一次已确认的 `moai update`，各自从该次更新打印的 receipt id 开始。`moai keys-revert --receipt <keys-id> --permission-reference <ref> ~` 删除该更新导入的保险库条目 — 只在该条目仍是更新写入的内容时；之后被改动过的条目会被跳过并点名，原始密钥文件绝不会被触碰。`moai models-revert --receipt <models-id> --permission-reference <ref> ~` 把启动器设置文件恢复成更新的模型保存所记下的样子 — 逐字节还原，原本没有文件就保持没有；之后被改动过的文件原样保留并点名。

## GLM 路径不能提供的功能

`moai glm` 会话通过 z.ai 网关连到 Claude Code，而 Claude Code 的一些功能需要网关没有提供的东西。其中一部分功能，Claude Code 仍然把工具列在清单里，所以列出来的工具不一定能用。GLM 路径上不能用的有：发布 Artifact、claude.ai 连接器、Code Mode、advisor、网页抓取（web-fetch）子代理、网关的 WebSearch、Remote Control、频道、Chrome，以及语音听写。Remote Control 和语音听写需要 claude.ai 身份，GLM 会话没有。这份清单只作为本页的文字维护，没有命令在运行时检查它。

启动器为 GLM 会话设置 `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`。它去掉网关会拒绝的 Anthropic beta 请求头，还一并关掉四样东西：上下文管理、工具 schema 里的 beta 字段、结构化输出的格式字段，以及 MCP 工具搜索。网关拒绝上下文管理字段时，Claude Code 2.1.304 及以上版本也会自己不带这些字段重试。

会话以哪个模型和 effort 启动，是启动器的选择，不是密钥设置。默认值和覆盖它们的标志见[会话](/zh/setup/sessions/)。
