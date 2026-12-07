---
title: 会话
description: 用 `moai cc` 和 `moai glm` 启动会话并命名，启动器默认值，以及用量限制。
sidebar:
  order: 1
source_blob: "685f9ca36198027198e044752618c28e44f40b7b"
---

MoAI 在**会话**（在你的项目文件夹里工作的一段 Claude Code 对话）内运行它的工作流。两个启动器命令启动会话：`moai cc` 在 Claude Code 中启动一个，`moai glm` 在 z.ai GLM 上启动一个（同一个 Claude Code，指向 GLM），运行时需要环境变量里的提供方密钥或密钥文件（见[密钥与模型](/zh/setup/keys-and-models/)）。本页介绍启动选项、会话进入角色的两种方式、会话命名，以及如何查看用量限制。

## 进入角色的两种方式

```mermaid
flowchart TB
    plain["moai cc 或 moai glm<br/>普通会话，无角色"] --> inside["在其中输入 /moai leader<br/>或 /moai agent"]
    inside --> role["角色已设置；<br/>工作以消息形式到达"]
    launch["启动时指定角色：<br/>moai cc -l、moai cc -a、<br/>moai glm -l、moai glm -a"] --> role
```

会话启动时**没有角色**。**角色**是 **leader**（负责监督、转达和合并的协调窗口）或**通道**（lane，在自己的工作树里处理一张卡片的会话）。同一项变更的作者、评审者和合并者是三个不同的会话。进入角色有两种方式：

- **在普通会话里。** 把 `/moai leader` 或 `/moai agent` 作为消息输入。这两个命令只设置模式，不接受指令文本；具体工作随后以跨会话消息的形式到达（见 [Leader 与通道会话](/zh/workflow/team/)）。
- **在启动时。** `moai cc -l`（或 `moai glm -l`）启动协调窗口；`moai cc -a`（或 `moai glm -a`）启动一条通道。带角色的启动会给会话命名，除非给出 `--permissions`，否则以权限绕过模式（`--dangerously-skip-permissions`）启动，并把第一条输入交给宿主：`-l` 对应 `/moai leader`，`-a` 对应 `/moai agent`。

普通启动接受一个额外的首条提示参数，不过目前没有宿主会接收它（Claude 宿主会被告知它没有被传入）；带角色的启动自己把第一条输入交给宿主，所以两者不能同时使用。

## 启动器默认值

当没有保存任何值，且既没有给出 `--model` 也没有给出 `--effort` 时：

| 启动方式 | 模型 | Effort |
| --- | --- | --- |
| `cc` 或 `glm`，普通启动或带 `-l` | `opus` | `medium` |
| `cc` 带 `-a` | `claude-sonnet-5-5` | `high` |
| `glm` 带 `-a` | `glm-5.3-flash` | `max` |

在 GLM 上，别名 `opus` 代表 `glm-5.4[1m]`，所以 `moai glm -l` 会传入 `--model opus --effort medium`，以 effort `medium` 运行该 GLM 模型。z.ai 在处理时会把 `medium` 转换成 `high`（依据 z.ai 自己的文档，2026-11-30 查阅），所以想要真正更轻量的运行时，请传入 `--effort low`。显式给出的 `--model` 或 `--effort` 优先于默认值，`moai update` 保存的选择同样优先：标志或保存的选择永远胜过默认值。

默认值在启动器里，不需要你配置。想在不启动任何东西的情况下看一次启动会运行的命令：

```sh
moai cc -a --dry-run
```

`--dry-run`（别名 `--print-command`）不启动宿主，而是把组装好的命令以 JSON 打印出来。

## 其他启动选项

- `--name <NAME>`：会话名。默认没有；`-l` 把会话命名为 `leader-<project name>`，`-a` 从空闲的 `agent-<english name>` 名字中随机取一个。与角色标志一起显式给出的 `--name` 会替换这些名字，并以同样的方式在本机被持有。
- `--permissions`：保留权限提示。完全不传权限标志，所以宿主以它自己的设置所选的模式启动。没有它时，启动使用宿主的模式：`cc` 为 auto 模式（`--permission-mode auto`），`glm` 为绕过。用户设置 `launcher.role_access` 为每次启动设定 `auto`、`full` 或 `prompt`。
- `--advisor [<MODEL>]`：在 Claude 宿主上配置一个**顾问**（会话在遇到难题时可以调用的第二个模型）：`fable`、`opus`、`sonnet` 或完整的 `claude-*` id，省略模型时为 `opus`。默认没有，带 `-a` 时也一样；用户设置 `launcher.advisor` 可以把它打开。它可能计入用量额度。`--no-advisor` 即使设置把它打开，也不传顾问。
- `-r`、`--resume [<id>]`：按 id 或名称继续一个会话；不带值时 Claude Code 会打开会话选择界面。`-c`、`--continue`：继续当前文件夹里最近的一次对话。同时给出两个会被拒绝。`moai glm -a -r agent-ruth` 会继续通道 `agent-ruth` 的对话。继续通道需要通道名称，所以不是通道名称的值（会话 id）、不带值的 `-r` 和 `-c` 都会被拒绝，并提示按 `moai glm -a -r <值> --name agent-<名称>` 重新输入。领导者用 `moai cc -l -r <id>` 继续，名称仍是 `leader-<项目名>`。如果别的会话占着这个名称，启动会被拒绝并说明原因。
- 继续的会话不会再收到 `/moai agent` 或 `/moai leader` 这条首次输入，因为对话里已经有角色了。与 `-a` 或 `-l` 一起用时，权限模式、模型、effort、顾问和密钥 helper 的选择与新启动相同；不带角色参数的 `-r` 或 `-c` 以宿主自己的权限模式启动，不带 bypass。`--dry-run` 会把带继续参数的命令行以 JSON `argv` 显示出来。

## 会话名与注册表

名字在整台机器范围内被持有：HOME 级别的锁保证，一个名字在所有项目中都没有这台机器上的其他会话在使用。启动 `-l` 或 `-a` 会话会取得它的名字；普通的 `--name` 会话也以同样的方式持有自己的名字。leader 命名为 `leader-<project>`（例如 `leader-myproject`），通道命名为 `agent-<name>`。锁背后的命令：

- `moai session-register --names`：只读。打印启动器使用的项目名、本项目的 leader 会话名和代理名前缀（例如 `leader-myproject` 和 `agent-`）。
- `moai session-register --name agent-<name> .`：把本会话以通道名登记到克隆的注册表（记录每个克隆里哪个会话持有哪个名字）。另一个仍然存活的会话持有的名字会被拒绝。条目默认带四小时的租约：每次领取和唤醒时都要续约（使用第一次回答里的 `--instance`），通道结束时用 `--release` 释放名字。`--mode leader|agent` 为状态栏标签记录会话的模式，每次续约时都要再传一次。
- `moai session-register --show --name agent-<name> .`：打印当前持有者、租约结束时间和宿主会话，或者打印 `free`；`--list` 列出注册表里的所有条目。
- `moai session-register --lane-check <name>`：只读。回答列出的会话名是否是本克隆的通道；leader 在向通道发送消息之前会运行它。
- `moai session-current`：打印本会话自己的 id（环境中的宿主会话 id），没有则打印 `null`。它不读也不写任何文件。

`moai session` 是为兼容而保留的旧版启动器，请优先使用 `cc` 和 `glm`。它只运行 Claude，必须带 `--name`，并接受 `--role leader|agent`（默认 `agent`）以及同样的模型、effort 和顾问标志。

## 用量限制

`moai usage-limit <HOME>` 报告离用量限制有多近。它读取 Claude Code 状态栏保存在缓存里的用量记录（只有命令的 `TMPDIR` 与状态栏的一致时才有效），并回答 `ok`、`near`（某个用量窗口达到 90% 或更多）、`reached` 或 `unknown` 之一，对 `near` 和 `reached` 还会给出 `renew_until`（重置时间加 15 分钟）。它不写入任何东西。

```sh
moai usage-limit ~
```

被 GLM 用量限制停住的通道，由 `moai lane-limit-resume` 报告（见 [Leader 与通道会话](/zh/workflow/team/)）。

## 接下来去哪里

[首次运行](/zh/start/first-run/)是第一个会话的顺序；[Leader 与通道会话](/zh/workflow/team/)是这两个角色每天做的事；[密钥与模型](/zh/setup/keys-and-models/)是 GLM 密钥的来源。
