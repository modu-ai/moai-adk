---
title: 会话
description: 用 `moai cc` 和 `moai glm` 启动会话并命名，启动器默认值，以及用量限制。
sidebar:
  order: 1
source_blob: "7b4f86bde20fa8363bfb8d84abb9961e4a1247ca"
---

MoAI 在**会话**（在你的项目文件夹里工作的一段 Claude Code 对话）内运行它的工作流。两个启动器命令启动会话：`moai cc` 在 Claude Code 中启动一个，`moai glm` 在 z.ai GLM 上启动一个 — 同一个 Claude Code，指向 GLM，运行时需要环境里的提供方密钥或密钥文件（见[密钥与模型](/zh/setup/keys-and-models/)）。本页介绍启动选项、会话进入角色的两种方式、会话命名，以及如何查看用量限制。

## 进入角色的两种方式

```mermaid
flowchart TB
    plain["moai cc 或 moai glm<br/>普通会话，无角色"] --> inside["在其中输入 /moai leader<br/>或 /moai agent"]
    inside --> role["角色已设置；<br/>工作以消息形式到达"]
    launch["启动时带角色：<br/>moai cc -l, moai cc -a,<br/>moai glm -l, moai glm -a"] --> role
```

会话启动时**没有角色**。**角色** — **leader**（负责监督和落地的协调窗口）或**通道**（lane，处理一张卡片的会话）— 通过两种方式之一进入：

- **在普通会话内部。** 把 `/moai leader` 或 `/moai agent` 作为消息输入。这些命令只设置模式，不接受指令文本；工作本身随后以跨会话消息的形式到达（见[Leader 与通道会话](/zh/workflow/team/)）。
- **启动时。** `moai cc -l`（或 `moai glm -l`）启动协调窗口；`moai cc -a`（或 `moai glm -a`）启动一条通道。角色启动会给会话命名，让它以权限旁路启动（`--dangerously-skip-permissions`），除非给了 `--permissions`，并向宿主递交第一个输入：`-l` 对应 `/moai leader`，`-a` 对应 `/moai agent`。

普通启动接受一个额外的首条提示参数，不过目前还没有宿主接受它（Claude 宿主会收到该参数未传入的通知）；角色启动由自己向宿主递交第一个输入，因此两者不能同时使用。

## 启动器默认值

当什么都没保存，且既没给 `--model` 也没给 `--effort` 时：

| 启动 | 模型 | Effort |
| --- | --- | --- |
| `cc` 或 `glm`，普通或带 `-l` | `opus` | `medium` |
| `cc` 带 `-a` | `claude-sonnet-5-5` | `high` |
| `glm` 带 `-a` | `glm-5.3-flash` | `max` |

在 GLM 上，别名 `opus` 代表 `glm-5.4[1m]`，因此 `moai glm -l` 传入 `--model opus --effort medium`，以 effort `medium` 运行那个 GLM 模型 — z.ai 处理时会把它转换成 `high`（依据 z.ai 自己的文档，读取于 2026-11-30），所以想要真正更轻量的一次运行，请传 `--effort low`。显式的 `--model` 或 `--effort` 优先于默认值，`moai update` 保存的选择同样优先：参数或保存的选择总是胜过默认值。

默认值就在启动器里；你无需配置任何东西。想看一次启动将运行的命令而不真正启动：

```sh
moai cc -a --dry-run
```

`--dry-run`（别名 `--print-command`）以 JSON 打印组合出的命令，而不启动宿主。

## 其他启动选项

- `--name <NAME>` — 会话名。默认没有；`-l` 把会话命名为 `leader-<project name>`，`-a` 从空闲的 `agent-<english name>` 名字中随机取一个。带角色参数时，显式的 `--name` 会替换这些名字，并以同样的方式在本机上持有。
- `--permissions` — 保留权限提示：完全不传权限参数，让宿主以它自己设置中选定的模式启动。不给它时，启动以宿主的模式开始：`cc` 进入 auto 模式（`--permission-mode auto`），`glm` 进入旁路。用户设置 `launcher.role_access` 为每次启动设定 `auto`、`full` 或 `prompt`。
- `--advisor [<MODEL>]` — Claude 宿主上的**顾问**（advisor，会话在推理困难时可调用的第二个模型）：`fable`、`opus`、`sonnet` 或完整的 `claude-*` id，省略模型时用 `opus`。默认没有 — 带 `-a` 时也没有；用户设置 `launcher.advisor` 可以打开它。它可能计入用量额度。`--no-advisor` 即使设置打开了也不传顾问。

## 会话名与注册表

名字在整台机器上持有：HOME 级锁意味着一个名字不被这台机器上的任何其他会话占用，这一点在所有项目上都成立。启动 `-l` 或 `-a` 会话会取走名字；普通的 `--name` 会话以同样方式持有名字。锁背后的命令：

- `moai session-register --names` — 只读：打印启动器使用的项目名、leader 会话名和本项目的代理名字前缀（例如 `myproject-leader`、`myproject-agent-`）。
- `moai session-register --name agent-8 .` — 把本会话以通道名登记进这个 clone 的注册表（每个 clone 一份的记录：哪个会话持有哪些名字）。另一个存活会话持有的名字会被拒绝。条目默认带四小时租约：每次认领和唤醒时续租（`--instance` 取自第一次应答），通道结束时用 `--release` 释放名字。`--mode leader|agent` 为状态栏标签记录会话的模式 — 每次续租都要再传一次。
- `moai session-register --show --name agent-1 .` — 打印当前持有人、租约截止和宿主会话，或 `free`；`--list` 列出注册表的每个条目。
- `moai session-current` — 打印本会话自己的 id（来自环境的宿主会话 id），没有设置时打印 `null`。它不读写任何文件。

`moai session` 是为兼容保留的旧式启动器 — 请优先使用 `cc` 和 `glm`。它只运行 Claude，要求 `--name`，并接受 `--role leader|agent`（默认 `agent`）以及同样的模型、effort 和顾问参数。

## 用量限制

`moai usage-limit <HOME>` 报告用量限制的接近程度。它读取 Claude Code 状态栏缓存的用量记录（只有当命令的 `TMPDIR` 与状态栏的一致时才有效），并回答 `ok`、`near`（某个用量窗口达到 90% 或更多）、`reached` 或 `unknown` 之一，对 `near` 和 `reached` 附带 `renew_until`（重置时间加 15 分钟）。它不写入任何东西。

```sh
moai usage-limit ~
```

`moai lane-limit-resume` 报告被 GLM 用量限制停住的通道 — 见[Leader 与通道会话](/zh/workflow/team/)。

## 接下来该看哪里

[首次运行](/zh/start/first-run/)是首次会话的顺序；[Leader 与通道会话](/zh/workflow/team/)是两个角色日常做的事；[密钥与模型](/zh/setup/keys-and-models/)是 GLM 密钥的来源。
