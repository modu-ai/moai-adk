---
title: 密钥与模型
description: 把提供方密钥存入 vault，验证并移除它们，在项目间共享密钥，以及撤销一次更新对密钥所做的操作。
sidebar:
  order: 2
source_blob: "6918fbf94dea124753d0ec9778795eaf5f6a1300"
---

一个**提供方密钥**（让会话向模型提供方认证的秘密，例如 z.ai GLM 密钥）只需在 **vault**（MoAI 位于 `~/.moai/vault` 的加密存储）里存一次，之后会话使用它，任何人都不必再看到值本身。本页介绍密钥的存储、检查和移除，密钥的挑选顺序，命名密钥，团队共享密钥，以及如何撤销一次更新对密钥所做的操作。

## 为什么需要 vault

vault 把每个密钥保存为一条加密条目。密钥命令从不回显值：存储或检查命令的应答从不包含它，状态应答从不显示值、其长度或指纹。第一次 `moai key-set` 会创建 vault 的机器密钥，之后存储的一切都由它加密。

## 存储密钥

值从标准输入读取，而不是从命令行。在终端里，除非你要求隐藏提示，否则命令会拒绝：

```sh
moai key-set glm --prompt
```

在隐藏提示中输入密钥（关闭回显）。否则，从文件或管道传入值：

```sh
moai key-set glm < key.txt
```

## 检查它

```sh
moai key-status glm
```

`moai key-status` 报告条目是否存在、是否完整、能否解密 — 不显示值本身。这是存储之后要运行的检查：`exists and decrypts` 意味着会话可以使用这个密钥。

## 移除它

```sh
moai key-remove glm
```

不带 `--yes` 时，命令只报告将会移除什么；`moai key-remove glm --yes` 才真正移除。vault 的机器密钥和磁盘上任何旧式密钥文件都原封不动。

## 挑选顺序

```mermaid
flowchart TD
    env["环境里的<br/>ANTHROPIC_AUTH_TOKEN"] -->|"已设置"| run["使用那个值"]
    env -->|"未设置"| bound["绑定的名称<br/>本项目的命名密钥"]
    bound -->|"找到"| run
    bound -->|"缺失"| stop["启动就此停止<br/>不回退到其他密钥"]
    bound -->|"未绑定"| proj["项目密钥<br/>本项目的 vault 条目"]
    proj -->|"找到"| run
    proj -->|"未找到"| shared["共享密钥<br/>vault 的共享条目"]
```

GLM 会话用哪个密钥运行，按下面的顺序决定，先匹配者胜：

1. **环境里的 `ANTHROPIC_AUTH_TOKEN`** — 提供方客户端读取的变量。若已设置，就用那个值，不查 vault。
2. **绑定到本项目的名称** — 本项目选择的命名密钥（`moai key-use glm <name>`）。密钥缺失或不可读时，启动就地停止 — 不回退到下一步。
3. **项目密钥** — 为当前项目存储的条目（不带 `--shared` 的 `moai key-set glm`）。
4. **共享密钥** — 每个项目都使用的条目（`--shared`）。

## 团队共享密钥

`--shared` 把每个项目都使用的密钥存储在 vault 的共享文件夹里 — 在一台为多个项目工作的机器上，设一次就够：

```sh
moai key-set glm --shared --prompt
moai key-status glm --shared
moai key-remove glm --shared --yes
```

## 命名密钥

一个项目可以保存多个带名字的密钥，并把自己绑定到其中一个。命名密钥的存储方式与普通密钥相同 — 隐藏提示、文件或管道：

```sh
moai key-set glm --name work --prompt
```

`moai key-use glm work` 把本项目绑定到命名密钥；`moai key-use glm --clear` 解除绑定。`moai key-which glm` 报告从这个文件夹启动会读取哪个来源。任何命令都不显示密钥值。

有绑定时，挑选顺序在环境与项目条目之间多出一步：环境里的 `ANTHROPIC_AUTH_TOKEN`，然后是绑定到本项目的名称，然后是项目条目，最后是 `_shared` 条目 — 先匹配者胜。当绑定名称的密钥缺失或不可读时，启动就此停止 — 不回退到其他密钥。

名称与绑定只保存在这台机器的 `~/.moai/vault` 里，从不提交到仓库。项目的各工作树共享绑定；重命名或移动主文件夹后需要重新绑定。

## `moai cc` 对密钥做什么

`moai cc` 不读 vault：它启动的是自己登录的 Claude Code。GLM 会话才需要存储的密钥 — 启动器需要环境里的 `ANTHROPIC_AUTH_TOKEN` 或一个密钥文件 — 而 vault 经宿主自己的辅助命令喂给它们：`moai key-helper glm` 把存储的密钥（绑定名称的密钥，否则本项目条目，再否则共享条目）作为标准输出的唯一内容打印出来，Claude Code 把它作为 `apiKeyHelper`（宿主需要密钥时调用的辅助命令）运行。它只在标准输出不是终端时打印；遇到终端、缺失的条目或被阻塞的条目时，它会在标准错误上打印一行纯文本并以 1 退出。

## 把旧密钥文件迁入

存放在普通文件里的密钥可以分两步迁入 vault。`moai key-import-plan glm` 预览导入 — 哪个文件、哪个目标文件夹 — 从不打印值，也不写入任何东西。`moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm` 把预览文件中的密钥复制进来；读回必须一致，旧文件保留。

## 撤销一次更新的密钥操作

两个 revert 命令撤销一次 `moai update` 所确认的操作，各自依据那次更新打印的回执 id：

- `moai keys-revert --receipt <keys-id> --permission-reference <ref> ~` 移除更新导入的 vault 条目 — 只在该条目仍持有更新写入的内容时；此后被改动过的条目会被跳过，并在输出中点名。原始密钥文件原封不动。
- `moai models-revert --receipt <models-id> --permission-reference <ref> ~` 把启动器设置文件恢复为更新保存模型时那份回执所记录的样子 — 保存之前的文本逐字节还原，原本没有文件就保持没有。此后被改动过的文件不动，并在输出中点名。

## 模型与 effort

会话以哪个模型和 effort 启动是启动器的选择，不是密钥设置 — 各宿主和角色的默认值以及覆盖它们的参数，见[会话](/zh/setup/sessions/)。

## 接下来该看哪里

[会话](/zh/setup/sessions/)讲启动参数，[首次运行](/zh/start/first-run/)讲存储密钥在首次会话顺序中的位置。
