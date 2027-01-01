---
title: 命令
description: 按帮助分组列出全部 moai 命令，从帮助列表誊录，并附上哪个页面讲解什么的索引。
sidebar:
  order: 2
source_blob: "214585b9c55d1106abe75a337cae46332af051fb"
---

本页是完整的命令列表，分组方式与 `moai help --all` 的输出完全一致。帮助输出本身由测试对照 `tests/fixtures/help/all.txt` 固定，本页是从该列表抄录的。要查看任何命令的选项和示例，请运行 `moai <command> --help`。`moai cc` 和 `moai glm` 用于启动会话 — 它们的启动选项见[会话](/zh/setup/sessions/)和 `moai --help`。

项目、通道与 leader 和内部这几组中有一些命令会读写 GitHub（`claim-*`、`queue-*`、`gate-*`、`pr-*`、`audit-gate`、`forge-*`、`labels-*`、`card-import-*`、`card-summary-*`）。GitHub 不是工作台账：台账是本地卡片台账（`moai card`），GitHub 承载发布、CI 和发布门禁。这些命令处理的 pull request 是发布 pull request。见 [GitHub](/zh/reference/github/)。

## 开始

| 命令 | 一行帮助 |
| --- | --- |
| `cc` | 启动一个 Claude Code 会话 |
| `glm` | 在 z.ai GLM 上启动一个 Claude Code 会话 |

## 项目

| 命令 | 一行帮助 |
| --- | --- |
| `project-detect` | 探测项目的事实 |
| `project-plan` | 预览项目 profile |
| `project-apply` | 写入预览过的项目 profile |
| `project-update-plan` | 在一个视图里预览整个项目更新 |
| `project-update-decline` | 拒绝项目更新的一个选择步骤，或再次询问 |
| `project-update-keep` | 保留被搁置步骤的项目文件，并清除标记 |
| `project-update-leftovers-apply` | 把较早世代的遗留物归档到备份 |
| `project-update-leftovers-revert` | 把已归档的遗留物放回 |
| `work-flow-plan` | 只读。打印集成分支问题的证据 |
| `language-setup` | 逐项选择书写语言 |
| `language-set` | 把对话语言记录到 HOME |
| `index-build` | 构建代码地图索引 |
| `check-tree` | 就被跟踪的 MoAI 文件夹里的内容发出警告 |
| `check` | 挑选一个变更可能破坏的测试并检查它们 |
| `ledger-status` | 显示项目的台账状态 |
| `card` | 操作项目的本地卡片 |
| `spec` | 写、检查、列出、查看、领取和关闭项目的 SPEC |
| `docs-inbox` | 把 SPEC 的 Docs 段写入指南收件箱 |
| `docs-status` | 列出收件箱条目和尚未进入指南的 SPEC 文档 |
| `docs-collect` | 为指南作者打印每个 SPEC 的用户文档 |
| `docs-sync` | 报告缺失和过期的翻译 |
| `docs-stamp` | 记录一份翻译所依据的英文源 |
| `tdd` | 记录在 GREEN 期间锁定 RED 测试的 TDD 循环 |
| `ledger-export` | 把台账事件提交到仓库的台账 ref |
| `ledger-register-plan` | 预览登记项目的台账 |
| `ledger-register-apply` | 创建预览过的项目台账 |
| `card-import-plan` | 预览把一个宿主的打开 issue 导入为卡片 |
| `card-import-apply` | 把一个宿主的打开 issue 导入为卡片，只导入预览过的集合 |
| `card-summary-plan` | 预览卡片要发到其 issue 的摘要 |
| `card-summary-apply` | 把卡片的摘要发到其 issue，仅一次 |
| `ledger-recover-plan` | 预览恢复受损的项目台账 |
| `ledger-recover-apply` | 恢复预览过的项目台账 |
| `agents-plan` | 预览 CLAUDE.md 托管段落 |
| `agents-apply` | 写入预览过的 CLAUDE.md 托管段落 |
| `generation-plan` | 预览项目生成的代理和技能文件 |
| `generation-apply` | 写入预览过的生成代理和技能文件 |
| `github-plan` | 预览项目的 GitHub 模板 |
| `github-apply` | 写入预览过的 GitHub 模板 |
| `project-ci-plan` | 预览项目的 CI 工作流文件 |
| `project-ci-apply` | 写入预览过的 CI 工作流文件 |
| `project-check` | 运行项目声明的命令 |
| `labels-plan` | 预览同步项目的 GitHub 标签 |
| `labels-apply` | 同步预览过的 GitHub 标签 |
| `claude-settings-plan` | 预览托管的 Claude Code 设置键 |
| `claude-settings-apply` | 写入预览过的 Claude Code 设置键 |
| `secret-deny-plan` | 预览项目密钥文件的 Read deny 规则 |
| `secret-deny-apply` | 把选定的 Read deny 规则加入项目设置 |
| `hooks-plan` | 预览一个宿主的 MoAI 钩子集合 |
| `hooks-apply` | 写入预览过的钩子集合 |
| `hooks-revert` | 撤销一次更新应用的钩子集合 |
| `git-hooks-plan` | 预览 git 钩子的退役与安装 |
| `git-hooks-apply` | 应用预览过的 git 钩子变更 |
| `git-hooks-revert` | 还原一次 git 钩子应用 |
| `go-hooks-plan` | 预览替换 Go 时代的项目钩子 |
| `go-hooks-apply` | 替换 Go 时代的项目钩子 |
| `go-hooks-revert` | 撤销一次 Go 时代钩子替换 |
| `go-settings-plan` | 预览清理 Go 时代的设置键 |
| `go-settings-apply` | 清理 Go 时代的设置键 |
| `go-settings-revert` | 撤销一次 Go 时代设置清理 |
| `go-mcp-plan` | 预览停用 v3 的 moai mcp-server 条目 |
| `go-mcp-apply` | 停用 v3 的 moai mcp-server 条目 |
| `go-mcp-revert` | 撤销 v3 MCP 条目的停用 |
| `agents-merge-plan` | 预览把 AGENTS.local.md 合并进 CLAUDE.local.md |
| `agents-merge-apply` | 把 AGENTS.local.md 合并进 CLAUDE.local.md |
| `agents-merge-revert` | 撤销一次 AGENTS.local.md 合并 |
| `claude-md-plan` | 预览旧的指令文件及其项目行 |
| `claude-md-apply` | 用新文件替换旧的指令文件 |
| `claude-md-revert` | 撤销一次指令文件替换 |

`card` 下的 `moai card pr` 记录任何代码托管平台（包括 Azure DevOps）上已合并的 pull request（`--merged-url` 加 `--merge-commit`，不调用托管平台），之后用 `moai card done` 关闭卡片（[卡片](/zh/workflow/cards/)）。

## 更新与移动

| 命令 | 一行帮助 |
| --- | --- |
| `update` | 安装或更新 MoAI 技能和代理 |
| `config` | 查看或设置启动器设置 |
| `go-state-plan` | 预览移动 Go 时代的 .moai 文件夹 |
| `go-state-apply` | 移动预览过的 Go 时代 .moai 文件夹 |
| `go-state-revert-plan` | 预览撤销一次 Go 时代文件夹移动 |
| `go-state-revert` | 撤销一次 Go 时代文件夹移动 |
| `go-residue-apply` | 把选定的 Go 世代遗留物移到备份 |
| `go-residue-revert` | 还原一次 go-residue 移动 |
| `home-state-plan` | 预览移动 Go 时代的 ~/.moai 文件夹 |
| `home-state-apply` | 移动预览过的 Go 时代 ~/.moai 文件夹 |
| `home-state-revert` | 撤销一次 ~/.moai 文件夹移动 |
| `home-retire-plan` | 预览退役 ~/.moai 中的 Go 条目 |
| `home-retire-apply` | 退役 ~/.moai 中的 Go 条目 |
| `home-retire-revert` | 撤销一次 Go 条目退役 |
| `home-archive-plan` | 预览归档较早的 HOME 状态文件夹 |
| `home-archive-apply` | 把较早的 HOME 状态文件夹归档到 ~/.moai/archive 下 |
| `home-archive-revert` | 撤销较早 HOME 状态文件夹的归档 |
| `host-wake` | 通过宿主适配器执行一次唤醒 |
| `star-ask` | 礼貌的加星请求 |
| `participation` | 查看或更改参与改进的回答 |
| `worktree-move-plan` | 预览移动本 clone 的工作树 |
| `worktree-move-apply` | 移动预览过的工作树 |
| `update-plan` | 预览 update 会向宿主副本写入什么 |
| `update-apply` | 按宿主应用预览过的更新 |
| `reports-move-plan` | 预览把较早的报告移出仓库 |
| `reports-move-apply` | 把较早的报告移出仓库 |
| `cleanup-plan` | 预览归档 HOME 中遗留的 MoAI 文件 |
| `cleanup-apply` | 归档预览过的遗留 MoAI 文件 |
| `cleanup-revert-plan` | 预览撤销一次 HOME 清理 |
| `cleanup-revert` | 撤销一次 HOME 清理 |
| `tidy-inventory` | 列出主目录 moai 文件夹的每个条目及其类别 |
| `tidy-plan` | 预览主目录 moai 文件夹的整理 |
| `tidy-apply` | 归档或删除整理计划中选定的条目 |
| `tidy-restore` | 把 tidy 归档的文件放回 |
| `recovery-plan` | 预览恢复被更新留在 pending 的宿主 |
| `recovery-apply` | 在 pending 宿主上还原一次更新的变更 |
| `apply-recover` | 还原一次 apply 发布的文件 |
| `layout-plan` | 预览把 MoAI 状态移入主目录布局 |
| `layout-apply` | 把 MoAI 状态复制到预览过的主目录布局 |
| `migrate-plan` | 预览在测试 HOME 上迁移 Go 世代 MoAI 数据 |
| `migrate-apply` | 应用预览过的 Go MoAI 迁移 |
| `migrate-recovery-plan` | 预览撤销一次迁移应用 |
| `migrate-recover` | 移除一次迁移应用做出的导入 |
| `skills-legacy` | 列出旧式 moai-* 技能文件夹 |
| `bin-names-plan` | 预览本构建版本文件夹中的 moai 文件 |
| `bin-names-apply` | 创建预览过的 moai 链接 |
| `agents-home-plan` | 预览把基础代理安装到 HOME |
| `agents-home-apply` | 把预览过的基础代理安装到 HOME |
| `agents-home-revert` | 撤销一次基础代理安装 |
| `home-routing-plan` | 预览 HOME 指令中的 routing 段 |
| `home-routing-apply` | 把预览过的 routing 段写入 HOME |
| `home-routing-revert` | 撤销一次 routing 段应用 |
| `home-style-plan` | 预览 HOME 中的 MoAI-Style 输出样式 |
| `home-style-apply` | 把预览过的输出样式写入 HOME |
| `home-style-revert` | 撤销一次输出样式应用 |

## 密钥

| 命令 | 一行帮助 |
| --- | --- |
| `key-set` | 保存一个提供商密钥 |
| `key-status` | 检查一个密钥而不显示它 |
| `key-remove` | 移除已保存的密钥 |
| `key-use` | 绑定这个项目的 GLM 密钥，或一组共享的名称 |
| `key-which` | 说明启动会取用哪个密钥，以及绑定的这组密钥如何分摊 |
| `key-list` | 列出已保存的命名 glm 密钥及其绑定的项目 |
| `key-helper` | 为 Claude Code 打印已保存的提供商密钥 |
| `key-import-plan` | 预览导入旧的密钥文件 |
| `key-import-apply` | 导入预览过的旧密钥文件 |
| `keys-revert` | 撤销一次更新导入的密钥 |
| `models-revert` | 撤销一次更新保存的模型设置 |

在绑定了一组密钥的项目里，每次新的 `moai glm` 启动会在本机运行中会话最少的密钥里随机挑一个。

## 诊断

| 命令 | 一行帮助 |
| --- | --- |
| `claude-doctor` | 检查 Claude Code 是否读取你自己的 AGENTS.md |
| `doctor` | 检查 Claude Code 设置中 MoAI 的部分 |
| `install-inspect` | 显示已安装的 MoAI |
| `identity` | 显示一个路径在其 clone 中的位置 |
| `worktree-report` | 报告工作树占用的空间 |
| `optimize-plan` | 预览可以释放的空间 |
| `baseline-inventory` | 列出一个检出的基线事实 |
| `improve-signals` | 按计数类别读取一个项目观察到的问题 |
| `improve-plan` | 为项目技能或代理文件规划经验教训 |
| `improve-note` | 把一个观察到的问题追加到项目的笔记文件 |
| `improve-eval` | 用评估用例评判已记录的运行 |
| `improve-apply` | 把已保存的 improve 计划应用到它们的目标 |
| `improve-revert` | 按回执撤销一次已应用的 improve 轮次 |

## 通道与 leader

| 命令 | 一行帮助 |
| --- | --- |
| `claim-acquire` | 用一条 Issue 评论认领任务 |
| `claim-verify` | 在提交或推送之前检查 claim 所有权 |
| `claim-timeout-check` | 检查一个 claim 的三个超时接管条件 |
| `claim-expired` | 列出租约已结束的打开 claim |
| `audit-claim-stale` | 列出留在已关闭 pull request 上的评审预留 |
| `claim-show` | 显示一个任务当前的 claim 记录 |
| `claim-release` | 把活动 claim 关闭为 cancelled |
| `claim-handoff` | 把一个 claim 交给另一个会话 |
| `claim-link` | 把 claim 链接到你工作所在的工作树 |
| `queue-free` | 列出通道可以领取的打开卡片 |
| `queue-query` | 从 leader 的评论读取合并列车 |
| `flow-measure` | 卡片流各阶段花了多长时间 |
| `leader` | 协调窗口读到的内容 |
| `leader-tick` | 运行一次 leader 监督 tick |
| `leader-pulse` | 打印周期性轮次指令及其 orca 命令 |
| `leader-run` | 取得、结束或读取一个项目的监督租约 |
| `leader-round` | 构建 leader 的逐通道动作列表 |
| `lane-next` | 找到通道的下一个任务 |
| `lane-loop-line` | 打印通道发给自己宿主的唤醒行 |
| `lane-stop-hook` | 回应已被移除的通道 Stop 钩子 |
| `lane-resume-note` | 写一张卡片的恢复备注 |
| `lane-resume-check` | 从评论读一张卡片的恢复备注 |
| `lane-duty-line` | 打印 leader 输入到通道的那一行 |
| `lane-run` | 连续运行一条通道，或一次一张卡片 |
| `lane-status` | 显示指定通道的状态表 |
| `lane-screen` | 把通道屏幕读成状态 |
| `lane-send` | 在通道屏幕允许时向通道终端发送文本 |
| `lane-limit-resume` | 报告被 GLM 用量上限停住的通道 |
| `lane-handoff-check` | 检查一个工作树是否可以安全离开 |
| `lane-safe-to-reset` | 检查一个通道的会话是否可以安全清空 |
| `close-check` | 检查一个 Issue 是否可以关闭 |
| `card-times` | 读取卡片及其 pull request 的服务器时间 |
| `lane-env` | 打印通道的 cargo 文件夹 |
| `session-register` | 登记本会话的通道名 |
| `session-current` | 打印本会话自己的 id |
| `usage-limit` | 报告距离用量上限还有多远 |
| `heavy-slot-acquire` | 在全机槽位中运行一条重命令 |
| `heavy-slot-status` | 列出当前占用的重运行槽位 |
| `resource-plan` | 预览本机的资源默认值 |
| `resource-apply` | 保存选定的资源默认值 |
| `smoke` | 在临时环境中运行冒烟测试框架 |
| `goal-show` | 显示本 clone 的常设目标 |
| `goal-plan` | 预览对常设目标的修改 |
| `goal-apply` | 写入预览过的常设目标修改 |
| `goal-block` | 从状态构建可粘贴的目标块 |
| `gate-check` | 检查 leader 合并门禁的每一条规则 |
| `gate-merge` | 门禁通过时合并一个 pull request |
| `gate-loop` | 运行一轮 leader 合并循环 |
| `gate-schedule-plan` | 预览 gate-loop 的调度器条目 |
| `gate-schedule-apply` | 写入预览过的 gate-loop 调度器条目 |
| `gate-ci-superseded` | 判断已取消的 ci 推送运行是否已被取代 |
| `gate-candidate-summary` | 根据 needs 记录评判候选运行 |
| `wait` | 等待 GitHub 上某个条件成立 |
| `scope-check` | 检查写入范围（--task 会记录它） |
| `worktree-plan` | 预览一个 claim 的分支和工作树 |
| `worktree-apply` | 创建预览过的 claim 工作树 |
| `pr-body-render` | 渲染一个 claim 的 pull request 正文 |
| `pr-confirm` | 记录一个 pull request 的确认 |
| `audit-claim` | 预留一个 pull request head 的评审 |
| `audit-verdict-line` | 打印被评审 head 的判定首行 |
| `audit-gate` | 判断一个 PR head 是否具备其层级所需的评审 |
| `check-guard` | 按受保护的检查清单评判拉取请求 |
| `release-audit-summary` | 把一个发布区间的判定汇总成一条 PR 评论 |
| `trailers` | 打印一次提交的身份 trailer |
| `trailer-check` | 报告缺少或格式错误的 trailer 的提交 |
| `bundle` | 从 READY head 组装 NeXT-Flow bundle |
| `build-number` | 发放下一个安装构建号 |
| `audit-clone-plan` | 预览一个独立评审 clone |
| `audit-slot` | 继承通道构建的评审槽位 |
| `audit-prep` | 在某个 head 上准备卡片的评审槽位并只构建一次 |
| `audit-done` | 结束卡片的评审槽位并释放它 |
| `labels-check` | 报告标签违反规则的 Issue |
| `decision-due` | 整理一个 bundle 中未回答的决策 |
| `decision-file-check` | 检查一个决策 bundle 文件 |
| `decision-append` | 向用户决策日志追加行 |
| `flow-wip-check` | 按 WIP 上限检查打开的 pull request |
| `dispatch-record` | 记录一次派发修订 |
| `dispatch-ack` | 记录派发的确认与决策 |
| `dispatch-start` | 记录一次已接受的派发已开始 |
| `dispatch-check` | 检查派发修订和迟到的确认 |
| `message-record` | 发布一条持久消息 |
| `message-ack` | 发布接收方的确认 |
| `message-reconcile` | 把本地消息与远端核对 |
| `effect-intend` | 在外部写入发送之前记录它 |
| `effect-confirm` | 确认一个已记录意图的写入，或把它标为 uncertain |
| `effects-reconcile` | 把 uncertain 的写入与远端核对 |

## 检查

| 命令 | 一行帮助 |
| --- | --- |
| `review-package` | 为一次评审构建评审包 |
| `review-check` | 在评审发现发布之前检查它们 |
| `repo-scans` | 列出一次合并必须运行的仓库级扫描测试 |
| `pr-self-audit-check` | 检查 pull request 正文的 Self-Audit 部分 |
| `flake-classify` | 从两份 CI 日志分类 flaky 测试 |
| `flake-record` | 把已分类的 flaky 测试记录到它们的 Issue 上 |
| `audit-delta` | 把双亲合并与重放比较 |
| `audit-reduce` | 对候选运行一次独立评审 |
| `parity-check` | 比较模板与其生成的文件 |
| `plan-admit` | 把一个计划准入一次运行 |
| `run-verify` | 复检一次运行锁定的验证 |
| `eval` | 运行受跟踪的评测集，或给其发现打分 |

## 内部

| 命令 | 一行帮助 |
| --- | --- |
| `statusline` | 渲染 Claude Code 状态栏 |
| `hook-receipt` | 记录一条 hook receipt 行 |
| `hook-dispatch` | 为宿主执行一次 MoAI 钩子任务 |
| `manifest-merge-driver` | 技能源清单的 git 合并驱动 |
| `skill-manifest` | 检查或重写技能包的源清单 |
| `forge-read` | 把 GitHub Issue 和评论当作任务读取 |
| `forge-links-probe` | 探测 GitHub 子 issue 和依赖 API |
| `forge-report` | 创建或更新一次运行的报告评论 |
| `forge-audit-status` | 在一个 SHA 上发布评审提交状态 |
| `index-query` | 查询代码地图索引 |
| `atlas-map` | 显示代码地图 |
| `atlas-graph` | 从某个符号遍历代码图 |
| `atlas-tag-scan` | 扫描 MOAI 和 MX 标记 |
| `search` | 搜索路径、符号和文本 |
| `context-bundle` | 把文件区间连同摘要打包 |
| `context-verify` | 对照文件复检一个包的区间 |
| `decision-record` | 向一次运行追加一条决策记录 |
| `cost-report` | 汇总运行回执的费用项 |
| `snapshot-describe` | 描述一个项目的 HEAD 和被跟踪的变更 |
| `package-inspect` | 检查技能包的摘要 |
| `package-resolve` | 解析项目使用哪个技能包 |
| `project-skill-plan` | 预览 moai 技能的项目副本 |
| `project-skill-apply` | 把 moai 技能复制进项目 |
| `project-skill-revert` | 撤销一次项目技能复制 |
| `archive-plan` | 预览哪些 SPEC 可以归档 |
| `archive-apply` | 归档预览过的 SPEC |
| `archive-restore` | 恢复一个已归档的 SPEC |
| `archive-search` | 搜索已归档的 SPEC |
| `worktree-gc-plan` | 预览移除或修剪已合并的工作树 |
| `worktree-gc-apply` | 移除或修剪预览过的工作树 |
| `worktree-remove-plan` | 预览可以移除的工作树 |
| `worktree-remove-apply` | 移除已确认的工作树 |
| `branch-gc-plan` | 预览删除已合并、不再使用的本地分支 |
| `branch-gc-apply` | 删除预览过的本地分支 |
| `worktree-slot` | 固定的工作树槽位，从种子预热 |
| `worktree-new` | 在主检出中创建通道工作树并验证它 |
| `throwaway-repo` | 创建一个用完即弃的试验仓库 |
| `worktree-install-plan` | 预览一次限定范围的包安装 |
| `hygiene-plan` | 预览哪些内容可以移入 holding 文件夹 |
| `hygiene-apply` | 把预览过的遗留物移入 holding 文件夹 |
| `session` | 启动 Claude Code 会话（旧式形式） |

## 哪个页面讲解什么

| 分组 | 讲解页面 |
| --- | --- |
| 开始 | [会话](/zh/setup/sessions/) — 启动选项、角色、会话名 |
| 项目 | [项目设置](/zh/workflow/project-setup/)（project、agents、generation、language）、[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)（spec、tdd）、[卡片](/zh/workflow/cards/)（card、ledger、card-import、card-summary）、[文档](/zh/workflow/docs/)（docs）、[Claude Code 与 git 设置](/zh/setup/host-settings/)（claude-settings、secret-deny、hooks、git-hooks、go-hooks、go-settings、agents-merge）、[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)（claude-md）、[GitHub](/zh/reference/github/)（github、project-ci、labels）、[检查](/zh/workflow/verify/)（check、project-check）、[代码索引与搜索](/zh/setup/code-map/)（index-build）、[排查问题](/zh/help/diagnose/)（check-tree） |
| 更新与移动 | [更新与恢复](/zh/setup/update/)（update、update-plan、update-apply、recovery、apply-recover）、[从 v3.x 迁移到 v4.x](/zh/start/migrate-from-go/)（go-state、go-residue、home-state、home-retire、home-archive、layout、migrate、skills-legacy）、[清理](/zh/help/cleanup/)（cleanup、tidy、reports-move）、[工作树](/zh/setup/worktrees/)（worktree-move） |
| 密钥 | [密钥与模型](/zh/setup/keys-and-models/) |
| 诊断 | [排查问题](/zh/help/diagnose/)（doctor、claude-doctor、identity、baseline-inventory、improve）、[清理](/zh/help/cleanup/)（optimize-plan）、[工作树](/zh/setup/worktrees/)（worktree-report）、[安装](/zh/start/install/)（install-inspect） |
| 通道与 leader | [Leader 与通道会话](/zh/workflow/team/)（leader、lane、goal、session、flow）、[会话](/zh/setup/sessions/)（usage-limit）、[评审与合并](/zh/workflow/review-and-merge/)（audit-claim、audit-gate、release-audit-summary、trailers、bundle、gate）、[GitHub](/zh/reference/github/)（claim、queue、close-check、card-times、wait、pr、effect、labels-check）、[检查](/zh/workflow/verify/)（heavy-slot）、[安装](/zh/start/install/)（build-number） |
| 检查 | [检查](/zh/workflow/verify/)（repo-scans、flake、parity-check、run-verify）、[SPEC 与 TDD](/zh/workflow/spec-and-tdd/)（plan-admit）、[评审与合并](/zh/workflow/review-and-merge/)（review-package、review-check） |
| 内部 | [代码索引与搜索](/zh/setup/code-map/)（index-query、atlas、search、context）、[文件与文件夹](/zh/reference/files/)（package、project-skill、skill-manifest、manifest-merge-driver）、[工作树](/zh/setup/worktrees/)（worktree-gc、branch-gc、worktree-slot、worktree-new、worktree-install-plan）、[清理](/zh/help/cleanup/)（hygiene）、[Claude Code 与 git 设置](/zh/setup/host-settings/)（statusline、hook-receipt、hook-dispatch）、[排查问题](/zh/help/diagnose/)（snapshot-describe）、[检查](/zh/workflow/verify/)（cost-report） |
