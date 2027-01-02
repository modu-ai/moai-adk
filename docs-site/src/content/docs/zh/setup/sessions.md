---
title: 会话
description: 用 moai cc 和 moai glm 启动会话，了解 leader 与通道两种角色、启动器默认值和用量限制。
sidebar:
  order: 1
source_blob: "74bd43a71b6ce788544429f58d13459d7cb60aa4"
---

MoAI 在 Claude Code 内把 plan → 实现 → 真实验证 → 高风险改动由另一个会话独立评审 → 落地串成一条流程。**会话**就是项目文件夹里的一段 Claude Code 对话。`moai cc` 启动一个，`moai glm` 在 z.ai GLM 上启动一个（同一个 Claude Code，指向 GLM），它需要环境变量或 moai 保险库里的密钥（见 [密钥与模型](/zh/setup/keys-and-models/)）。会话担任两种角色之一：**leader** 负责监督、转达和落地，一条**通道**在自己的工作树里处理一张卡片 — 需要评审的改动，作者、评审者和落地者是三个不同的会话。

## 进入角色的两种方式

```mermaid
flowchart TB
    plain["moai cc 或 moai glm<br/>普通会话，无角色"] --> inside["在其中输入 /moai leader<br/>或 /moai agent"]
    inside --> role["角色已设置；<br/>工作以消息形式到达"]
    launch["启动时指定角色：<br/>moai cc -l、moai cc -a、<br/>moai glm -l、moai glm -a"] --> role
```

会话启动时没有角色；进入角色有两种方式：

- **在普通会话里。** 把 `/moai leader` 或 `/moai agent` 作为消息输入。它们只设置模式，不接受指令文本；工作随后以跨会话消息的形式到达（见 [Leader 与通道会话](/zh/workflow/team/)）。
- **在启动时。** `moai cc -l` 启动协调窗口，`moai cc -a` 启动一条通道（`moai glm` 同理）。带角色的启动会给会话命名，除非给出 `--permissions`，否则以权限绕过模式（`--dangerously-skip-permissions`）启动，并把第一条输入交给宿主：`-l` 对应 `/moai leader`，`-a` 对应 `/moai agent`。leader 必须位于主检出中；如果项目配置指定了集成分支，还必须处于该分支：在链接工作树或其他分支上运行 `-l`，会在占用名称、写入任何文件之前被拒绝，并给出恢复步骤。leader 的注册和续期也因同样原因被拒绝，会话持有卡片时同样被拒绝。

普通启动接受一个额外的首条提示参数，不过目前没有宿主会接收它；带角色的启动自己把第一条输入交给宿主，所以两者不能同时使用。

## 启动器默认值

没有保存任何值，也没有 `--model` 或 `--effort` 标志时：

| 启动方式 | 模型 | Effort |
| --- | --- | --- |
| `cc` 或 `glm`，普通启动或带 `-l` | `opus` | `medium` |
| `cc` 带 `-a` | `claude-sonnet-5-5` | `high` |
| `glm` 带 `-a` | `glm-5.3-flash` | `max` |

在 GLM 上，别名 `opus` 和 `fable` 代表 `glm-5.4[1m]`，`sonnet` 和 `haiku` 代表 `glm-5.3-flash`；z.ai 接受 `medium` 的推理 effort，并按 `high` 运行（z.ai 的文档称之为"Auto-converted"），所以想要真正更轻量的运行时，请传入 `--effort low`。显式给出的标志胜过这张表，`moai update` 保存的选择胜过这张表，而标志又胜过保存的选择。`moai cc -a --dry-run` 把一次启动会运行的命令以 JSON 打印出来，不实际启动（`--dry-run`，别名 `--print-command`）。

也可以选用 `claude-opus-5-6` 和 `claude-sonnet-5-6` 模型：用 `--model` 传入，或在 `moai update` 里选。需要 Claude Code 2.1.354 或更高版本，上面的默认值不变。

## 其他启动选项

- `--name <NAME>`：会话名。默认没有；`-l` 把会话命名为 `leader-<project name>`，`-a` 从空闲的 `agent-<english name>` 中随机取一个，仅当启动器名单里的名字在本机一个都不空闲时才取 `agent-<english name>-2` 这样带编号（2 到 9）的名字，连这些名字也全都不可用时才拒绝。带角色标志时，显式给出的 `--name` 会替换这些名字，并以同样的方式在本机被持有。
- `--permissions`：保留权限提示 — 不传任何权限标志，宿主以它自己的设置所选的模式启动。没有它时，普通启动按宿主的模式开始：`cc` 为 auto 模式，`glm` 为绕过；带角色的启动（`-l`、`-a`）则以绕过模式启动。用户设置 `launcher.role_access` 为普通启动设定 `auto`、`full` 或 `prompt`（`moai update` 会在终端里把 `auto` 或 `full` 问一次）：`moai glm` 不使用 auto 模式，所以保存的 `auto` 在那里就是绕过，带角色的启动（`-l`、`-a`）则忽略该值。
- `--advisor [<MODEL>]`：在 Claude 宿主上为高难度推理准备的第二个模型：`fable`、`opus`、`sonnet` 或完整的 `claude-*` id，省略时为 `opus`。默认没有，带 `-a` 时也一样；设置 `launcher.advisor` 把它打开，`--no-advisor` 覆盖该设置。可能计入用量额度。
- `--alias-model`（仅 glm）：把全部四个模型别名（`opus`、`sonnet`、`haiku`、`fable`）都对准本次启动的模型，声明 `model: opus` 的子代理也以与通道相同的模型运行。模型是 `--model`，否则是已保存的 launcher 模型，再否则是角色默认模型；`moai cc` 会拒绝。用 `moai update` 保存为设置 `launcher.glm_alias_model` 后对每次启动都生效；没有该设置时沿用默认表。
- `--autocompact <SIZE>`：`-l` 或 `-a` 启动的自动压缩窗口，取 100000 到 1000000 的 token 数，或 `400k`、`1M` 这样的写法。不给时 `moai cc` 不传窗口、由宿主决定，`moai glm` 则每次启动都设为 1000000。没有角色的启动忽略该选项。
- `--color <WHEN>`：`auto`、`always` 或 `never`。写在命令之前，例如 `moai --color never cc`。
- `-r`、`--resume [<id>]`：按 id 或名称继续一个会话；不带值时打开宿主的会话选择界面。`-c`、`--continue` 继续当前文件夹里最近的一次对话；两个同时给出会被拒绝。通道用 `moai glm -a -r agent-ruth` 继续自己的对话；不是该通道名称的值，以及带 `-a` 时不带值的 `-r` 或 `-c`，都会被拒绝，并给出要重发的确切命令。leader 在主检出中用 `moai cc -l -r <id>` 继续。
- `--key <NAME>`：让本次启动恰好使用那个具名的 glm 密钥。绑定的列表仅在这一次启动中被忽略，该会话也和其他启动一样计入那个密钥的运行中会话。如果环境中设置了非空的 `ANTHROPIC_AUTH_TOKEN`，则以它为准：此时 `--key` 和绑定的列表都不会使用，该会话也不计入任何密钥的运行中会话。不带 `--key` 启动时，绑定了一组密钥的项目会在本机运行中会话最少的密钥里随机挑一个。这也是被 429 卡住的通道换到另一个密钥上恢复的方式：`moai glm -a -r agent-<name> --key <other key>` 在新密钥上继续同一段对话。这些代码的含义见[密钥与模型](/zh/setup/keys-and-models/)。
- 继续的会话不会再收到 `/moai agent` 或 `/moai leader` 这条输入 — 它的对话里已经有角色了。模式、effort、顾问和密钥 helper 的选择与新启动相同；`--dry-run` 也会显示继续用的命令。

## 会话名与注册表

名字在整台机器范围内被持有：HOME 级别的锁保证，一个名字在所有项目中都没有这台机器上的其他会话在使用。启动 `-l` 或 `-a` 会话会取得它的名字；普通的 `--name` 会话也以同样的方式持有自己的名字。锁背后的命令：

- `moai session-register --names`：只读。打印启动器使用的项目名、本项目的 leader 会话名和代理名前缀。
- `moai session-register --name agent-<name> .`：把本会话以通道名登记到这份克隆的注册表。另一个仍然存活的会话持有的名字会被拒绝。条目带四小时的租约：每次领取和唤醒时续约（`--instance` 用这条命令第一次回答给出的值），通道结束时用 `--release` 释放名字，并在每次续约时用 `--mode leader|agent` 记录模式。
- `moai session-register --show --name agent-<name> .`：打印当前持有者、租约结束时间和宿主会话，或者 `free`；`--list` 列出所有条目。
- `moai session-register --lane-check <name>`：只读。回答一个名字是否是这份克隆的通道；leader 在向通道发送消息之前会运行它。
- `moai session-register --await-rename .`：等到宿主的会话列表中本会话的名字以 `agent-` 开头，然后以 `agent` 模式登记。`/moai agent` 会启动这条命令，因此 `/rename` 之后无需再输入任何内容。等待时间（`--wait-secs`，默认 14400 秒）结束或会话消失时，回答 `no_rename`，并且不写入任何东西。
- `moai session-current`：打印本会话自己的宿主会话 id，没有设置时打印 `null`。

`moai session` 是为兼容而保留的旧版启动器：只运行 Claude，必须带 `--name`，接受 `--role leader|agent`（默认 `agent`）以及同样的模型、effort 和顾问标志。请优先使用 `cc` 和 `glm`。

## 用量限制

`moai usage-limit ~` 报告离用量限制有多近：回答 `ok`、`near`（某个用量窗口达到 90% 或更多）、`reached` 或 `unknown` 之一，对 `near` 和 `reached` 还给出 `renew_until`（重置时间加 15 分钟）。它读取 Claude Code 状态栏保存在缓存里的用量记录 — 只有命令的 `TMPDIR` 与状态栏的一致时才有效 — 并且不写入任何东西。被 GLM 用量限制停住的通道，由 `moai lane-limit-resume` 报告（见 [Leader 与通道会话](/zh/workflow/team/)）。

## 接下来去哪里

[首次运行](/zh/start/first-run/)是第一个会话的顺序；[Leader 与通道会话](/zh/workflow/team/)是这两个角色每天做的事；[密钥与模型](/zh/setup/keys-and-models/)是 GLM 密钥的来源。
