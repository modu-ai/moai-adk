---
title: Commands
description: Every moai command by help group, transcribed from the help listing, plus the index of which page explains what.
sidebar:
  order: 2
---

This page is the complete command listing, grouped exactly as `moai help --all` prints it. The help output itself is pinned by tests against `tests/fixtures/help/all.txt`; this page is transcribed from it. Run `moai <command> --help` for any command's options and examples. `moai cc` and `moai glm` start sessions — their launch options are on [Sessions](/setup/sessions/) and with `moai --help`.

Some commands in the Project, Lane and leader and Internal groups read or write GitHub (`claim-*`, `queue-*`, `gate-*`, `pr-*`, `audit-gate`, `forge-*`, `labels-*`, `card-import-*`, `card-summary-*`). GitHub is not the work ledger: the ledger is the local card ledger (`moai card`), and GitHub carries releases, CI and the release gate. The pull request those commands work on is the release pull request. See [GitHub](/reference/github/).

## Start

| Command | One-line help |
| --- | --- |
| `cc` | Start a Claude Code session |
| `glm` | Start a Claude Code session on z.ai GLM |

## Project

| Command | One-line help |
| --- | --- |
| `project-detect` | Detect the project's facts |
| `project-plan` | Preview the project profile |
| `project-apply` | Write a previewed project profile |
| `project-update-plan` | Preview the whole project update in one view |
| `project-update-decline` | Decline a choice step of the project update, or ask again |
| `project-update-keep` | Keep the held step's project files, clearing the mark |
| `project-update-leftovers-apply` | Archive leftovers of an earlier generation into a backup |
| `project-update-leftovers-revert` | Put archived leftovers back |
| `work-flow-plan` | Reads only. Print the integration-branch question evidence |
| `language-setup` | Choose the writing language item by item |
| `language-set` | Record the conversation language in HOME |
| `index-build` | Build the code map index |
| `check-tree` | Warn about what the tracked MoAI folders hold |
| `check` | Pick the tests a change can break and check them |
| `ledger-status` | Show the project's ledger state |
| `card` | Work with the project's local cards |
| `spec` | Write, check, list, show, take and close the project's SPECs |
| `docs-inbox` | Write a SPEC's Docs section to the guide inbox |
| `docs-status` | List inbox items and SPEC docs not yet in the guide |
| `docs-collect` | Print each SPEC's user docs for the guide writer |
| `docs-sync` | Report missing and stale translations |
| `docs-stamp` | Record the English source a translation was made from |
| `tdd` | Record the TDD cycle that locks the RED tests during GREEN |
| `ledger-export` | Commit the ledger events to the repository's ledger ref |
| `ledger-register-plan` | Preview registering the project's ledger |
| `ledger-register-apply` | Create the previewed project ledger |
| `card-import-plan` | Preview importing a host's open issues as cards |
| `card-import-apply` | Import a host's open issues as cards, only the previewed set |
| `card-summary-plan` | Preview the summary a card would post to its issue |
| `card-summary-apply` | Post a card's summary to its issue, once |
| `ledger-recover-plan` | Preview recovering a damaged project ledger |
| `ledger-recover-apply` | Recover the previewed project ledger |
| `agents-plan` | Preview the CLAUDE.md managed section |
| `agents-apply` | Write a previewed CLAUDE.md managed section |
| `generation-plan` | Preview the project's generated agent and skill files |
| `generation-apply` | Write previewed generated agent and skill files |
| `github-plan` | Preview the project's GitHub templates |
| `github-apply` | Write previewed GitHub templates |
| `project-ci-plan` | Preview the project's CI workflow files |
| `project-ci-apply` | Write previewed CI workflow files |
| `project-check` | Run the commands the project declares |
| `labels-plan` | Preview syncing the project's GitHub labels |
| `labels-apply` | Sync previewed GitHub labels |
| `claude-settings-plan` | Preview the managed Claude Code settings keys |
| `claude-settings-apply` | Write previewed Claude Code settings keys |
| `secret-deny-plan` | Preview Read deny rules for the project's key files |
| `secret-deny-apply` | Add the picked Read deny rules to the project settings |
| `hooks-plan` | Preview the MoAI hook set for one host |
| `hooks-apply` | Write a previewed hook set |
| `hooks-revert` | Undo the hook set one update applied |
| `git-hooks-plan` | Preview the git-hook retire and install |
| `git-hooks-apply` | Apply the previewed git-hook change |
| `git-hooks-revert` | Revert a git-hook apply |
| `go-hooks-plan` | Preview replacing Go-era project hooks |
| `go-hooks-apply` | Replace Go-era project hooks |
| `go-hooks-revert` | Undo a Go-era hook replacement |
| `go-settings-plan` | Preview cleaning Go-era settings keys |
| `go-settings-apply` | Clean Go-era settings keys |
| `go-settings-revert` | Undo a Go-era settings clean-up |
| `go-mcp-plan` | Preview retiring the v3 moai mcp-server entry |
| `go-mcp-apply` | Retire the v3 moai mcp-server entry |
| `go-mcp-revert` | Undo a v3 MCP entry retire |
| `agents-merge-plan` | Preview merging AGENTS.local.md into CLAUDE.local.md |
| `agents-merge-apply` | Merge AGENTS.local.md into CLAUDE.local.md |
| `agents-merge-revert` | Undo an AGENTS.local.md merge |
| `claude-md-plan` | Preview the old instruction files and their project lines |
| `claude-md-apply` | Replace the old instruction files with new ones |
| `claude-md-revert` | Undo a replacement of the instruction files |

Under `card`, `moai card pr` records a merged pull request of any code host, Azure DevOps included (`--merged-url` with `--merge-commit`, no host call), and `moai card done` then closes the card ([Cards](/workflow/cards/)).

## Update and move

| Command | One-line help |
| --- | --- |
| `update` | Install or update the MoAI skill and agents |
| `config` | Show or set the launcher settings |
| `go-state-plan` | Preview moving the Go-era .moai folder |
| `go-state-apply` | Move a previewed Go-era .moai folder |
| `go-state-revert-plan` | Preview undoing a Go-era folder move |
| `go-state-revert` | Undo a Go-era folder move |
| `go-residue-apply` | Move the chosen Go-generation leftovers to a backup |
| `go-residue-revert` | Put a go-residue move back |
| `home-state-plan` | Preview moving the Go-era ~/.moai folder |
| `home-state-apply` | Move a previewed Go-era ~/.moai folder |
| `home-state-revert` | Undo a ~/.moai folder move |
| `home-retire-plan` | Preview retiring the Go items in ~/.moai |
| `home-retire-apply` | Retire the Go items in ~/.moai |
| `home-retire-revert` | Undo a Go-item retire |
| `home-archive-plan` | Preview archiving the earlier HOME state folder |
| `home-archive-apply` | Archive the earlier HOME state folder under ~/.moai/archive |
| `home-archive-revert` | Undo the archiving of the earlier HOME state folder |
| `host-wake` | One wake through the host adapter |
| `star-ask` | The polite star ask |
| `participation` | Show or change your improvement participation answer |
| `worktree-move-plan` | Preview moving this clone's worktrees |
| `worktree-move-apply` | Move the previewed worktrees |
| `update-plan` | Preview what update writes to host copies |
| `update-apply` | Apply a previewed update host by host |
| `reports-move-plan` | Preview moving the earlier reports out of the repository |
| `reports-move-apply` | Move the earlier reports out of the repository |
| `cleanup-plan` | Preview archiving leftover MoAI files in HOME |
| `cleanup-apply` | Archive the previewed leftover MoAI files |
| `cleanup-revert-plan` | Preview undoing one HOME cleanup |
| `cleanup-revert` | Undo one HOME cleanup |
| `tidy-inventory` | List every entry of the home moai folder with its class |
| `tidy-plan` | Preview the tidy of the home moai folder |
| `tidy-apply` | Archive or delete the picked items of the tidy plan |
| `tidy-restore` | Put the files of a tidy archive back |
| `recovery-plan` | Preview recovering hosts an update left pending |
| `recovery-apply` | Revert one update's changes on pending hosts |
| `apply-recover` | Revert the files one apply published |
| `layout-plan` | Preview moving MoAI state into the home layout |
| `layout-apply` | Copy MoAI state into a previewed home layout |
| `migrate-plan` | Preview migrating Go MoAI data on a test HOME |
| `migrate-apply` | Apply a previewed Go MoAI migration |
| `migrate-recovery-plan` | Preview undoing one migration apply |
| `migrate-recover` | Remove the imports one migration apply made |
| `skills-legacy` | List legacy moai-* skill folders |
| `bin-names-plan` | Preview the moai file in this build's version folder |
| `bin-names-apply` | Make the previewed moai link |
| `agents-home-plan` | Preview installing the base agents into HOME |
| `agents-home-apply` | Install previewed base agents into HOME |
| `agents-home-revert` | Undo one base agent install |
| `home-routing-plan` | Preview the routing section in HOME instructions |
| `home-routing-apply` | Write a previewed routing section into HOME |
| `home-routing-revert` | Undo one routing section apply |
| `home-style-plan` | Preview the MoAI-Style output style in HOME |
| `home-style-apply` | Write a previewed output style into HOME |
| `home-style-revert` | Undo one output style apply |

## Keys

| Command | One-line help |
| --- | --- |
| `key-set` | Store a provider key |
| `key-status` | Check a key without showing it |
| `key-remove` | Remove a stored key |
| `key-use` | Bind this project's GLM key, or a shared bundle of names |
| `key-which` | Say which key a launch takes and what a bound bundle shares |
| `key-list` | List the stored named glm keys and their bound projects |
| `key-helper` | Print the stored provider key for Claude Code |
| `key-import-plan` | Preview importing an old key file |
| `key-import-apply` | Import a previewed old key file |
| `keys-revert` | Undo the keys one update imported |
| `models-revert` | Undo the model settings one update saved |

In a project bound to a bundle, each new `moai glm` launch picks one at random among the keys with the fewest live sessions on this machine.

## Diagnose

| Command | One-line help |
| --- | --- |
| `claude-doctor` | Check that Claude Code reads your own AGENTS.md |
| `doctor` | Check the MoAI part of your Claude Code setup |
| `install-inspect` | Show the installed MoAI |
| `identity` | Show where a path sits in its clone |
| `worktree-report` | Report the space worktrees use |
| `optimize-plan` | Preview space that can be freed |
| `baseline-inventory` | List a checkout's baseline facts |
| `improve-signals` | Read the observed problems of a project as counted classes |
| `improve-plan` | Plan lessons for a project skill or agent file |
| `improve-note` | Append one observed problem to the project's notes file |
| `improve-eval` | Judge recorded runs against the evaluation cases |
| `improve-apply` | Apply saved improve plans to their targets |
| `improve-revert` | Revert one applied improve round by its receipt |

## Lane and leader

| Command | One-line help |
| --- | --- |
| `claim-acquire` | Claim a task with one Issue comment |
| `claim-verify` | Check claim ownership before a commit or push |
| `claim-timeout-check` | Check the three timeout takeover conditions of a claim |
| `claim-expired` | List the open claims whose lease has ended |
| `audit-claim-stale` | List audit reservations left on closed pull requests |
| `claim-show` | Show the current claim record of a task |
| `claim-release` | Close the active claim as cancelled |
| `claim-handoff` | Hand a claim to another session |
| `claim-link` | Link a claim to the worktree you work in |
| `queue-free` | List the open cards a lane may take |
| `queue-query` | Read the merge train from the leader's comment |
| `flow-measure` | How long the stages of the card flow took |
| `leader` | What the coordination window reads |
| `leader-tick` | Run one leader supervision tick |
| `leader-pulse` | Print the periodic round instruction and its orca command |
| `leader-run` | Take, end or read the supervision lease of a project |
| `leader-round` | Build the leader's per-lane action list |
| `lane-next` | Find the lane's next task |
| `lane-loop-line` | Print a lane's wake line for its host |
| `lane-stop-hook` | Answer a removed lane Stop hook |
| `lane-resume-note` | Write a card's resume note |
| `lane-resume-check` | Read a card's resume note from a comment |
| `lane-duty-line` | Print the line a leader types into a lane |
| `lane-run` | Run a lane non-stop or one card at a time |
| `lane-status` | Show the status table of the named lanes |
| `lane-screen` | Read a lane's screen into a state |
| `lane-send` | Send a text to a lane terminal if its screen allows it |
| `lane-limit-resume` | Report lanes a GLM usage limit stopped |
| `lane-handoff-check` | Check that a worktree is safe to leave |
| `lane-safe-to-reset` | Check that a lane's session is safe to clear |
| `close-check` | Check whether an Issue may close |
| `card-times` | Read the server times of cards and their pull requests |
| `lane-env` | Print a lane's cargo folders |
| `session-register` | Register this session's lane name |
| `session-current` | Print this session's own id |
| `usage-limit` | Report how close the usage limits are |
| `heavy-slot-acquire` | Run a heavy command in a machine-wide slot |
| `heavy-slot-status` | List the heavy-run slots held now |
| `resource-plan` | Preview the resource defaults of this machine |
| `resource-apply` | Save the chosen resource defaults |
| `smoke` | Run the smoke harness in a temporary world |
| `goal-show` | Show the standing goal of this clone |
| `goal-plan` | Preview a change of the standing goal |
| `goal-apply` | Write a previewed change of the standing goal |
| `goal-block` | Build the goal paste block from the state |
| `gate-check` | Check every rule of the leader merge gate |
| `gate-merge` | Merge one pull request when the gate passes |
| `gate-loop` | Run one pass of the leader merge loop |
| `gate-schedule-plan` | Preview a scheduler entry for gate-loop |
| `gate-schedule-apply` | Write a previewed gate-loop scheduler entry |
| `gate-ci-superseded` | Say whether a cancelled ci push run was superseded |
| `gate-candidate-summary` | Judge the candidate run from the needs record |
| `wait` | Wait until a condition holds on GitHub |
| `scope-check` | Check a write scope (--task records it) |
| `worktree-plan` | Preview the branch and worktree of a claim |
| `worktree-apply` | Create the previewed worktree of a claim |
| `pr-body-render` | Render the pull request body of a claim |
| `pr-confirm` | Record a pull request's acknowledgement |
| `audit-claim` | Reserve the audit of one pull request head |
| `audit-verdict-line` | Print the verdict first line for the audited head |
| `audit-gate` | Decide whether a PR head has the audit its tier needs |
| `check-guard` | Judge a pull request against the protected check list |
| `release-audit-summary` | Gather a release range's verdicts into one PR comment |
| `trailers` | Print the identity trailers for a commit |
| `trailer-check` | Report commits with missing or malformed trailers |
| `bundle` | Assemble the NeXT-Flow bundle from READY heads |
| `build-number` | Hand out the next install build number |
| `audit-clone-plan` | Preview an independent audit clone |
| `audit-slot` | Audit slots that inherit the lane's build |
| `audit-prep` | Prepare the audit slot of a card at a head and build it once |
| `audit-done` | Finish the audit slot of a card and release it |
| `labels-check` | Report Issues whose labels break the rule |
| `decision-due` | Sort the unanswered decisions of a bundle |
| `decision-file-check` | Check one decision bundle file |
| `decision-append` | Add rows to the user decision log |
| `flow-wip-check` | Check the open pull requests against the WIP cap |
| `dispatch-record` | Record a dispatch revision |
| `dispatch-ack` | Record a dispatch acknowledgement and decision |
| `dispatch-start` | Record that an accepted dispatch has started |
| `dispatch-check` | Check dispatch revisions and late acknowledgements |
| `message-record` | Publish a durable message |
| `message-ack` | Publish a receiver acknowledgement |
| `message-reconcile` | Reconcile local messages with the remote |
| `effect-intend` | Record an external write before it is sent |
| `effect-confirm` | Confirm or mark uncertain an intended write |
| `effects-reconcile` | Reconcile uncertain writes with the remote |

## Checks

| Command | One-line help |
| --- | --- |
| `review-package` | Build the review package for an audit |
| `review-check` | Check review findings before they are posted |
| `repo-scans` | List the repo-wide scan tests a merge must run |
| `pr-self-audit-check` | Check a pull request body's Self-Audit section |
| `flake-classify` | Classify flaky tests from two CI logs |
| `flake-record` | Record classified flaky tests on their Issues |
| `audit-delta` | Compare a two-parent merge with a replay |
| `audit-reduce` | Run an independent audit of a candidate |
| `parity-check` | Compare a template and its generated files |
| `plan-admit` | Admit a plan to a run |
| `run-verify` | Re-check a run's pinned verification |
| `eval` | Run the tracked evaluation sets or score their findings |

## Internal

| Command | One-line help |
| --- | --- |
| `statusline` | Render the Claude Code status line |
| `hook-receipt` | Record one hook receipt line |
| `hook-dispatch` | Run one MoAI hook duty for a host |
| `manifest-merge-driver` | Git merge driver of the skill source manifest |
| `skill-manifest` | Check or rewrite the skill package's source manifest |
| `forge-read` | Read GitHub Issues and comments as tasks |
| `forge-links-probe` | Probe the GitHub sub-issue and dependency APIs |
| `forge-report` | Create or update a run's report comment |
| `forge-audit-status` | Post the audit commit status on a SHA |
| `index-query` | Query the code map index |
| `atlas-map` | Show the code map |
| `atlas-graph` | Walk the code graph from a symbol |
| `atlas-tag-scan` | Scan for MOAI and MX tag markers |
| `search` | Search paths, symbols and text |
| `context-bundle` | Bundle file ranges with digests |
| `context-verify` | Re-check a bundle's ranges against the files |
| `decision-record` | Append one decision record to a run |
| `cost-report` | Sum the cost items of run receipts |
| `snapshot-describe` | Describe a project's HEAD and tracked changes |
| `package-inspect` | Inspect a skill package's digests |
| `package-resolve` | Resolve which skill package a project uses |
| `project-skill-plan` | Preview project copies of the moai skill |
| `project-skill-apply` | Copy the moai skill into the project |
| `project-skill-revert` | Undo one project skill copy |
| `archive-plan` | Preview which SPECs can be archived |
| `archive-apply` | Archive the previewed SPECs |
| `archive-restore` | Restore one archived SPEC |
| `archive-search` | Search the archived SPECs |
| `worktree-gc-plan` | Preview removing or trimming merged worktrees |
| `worktree-gc-apply` | Remove or trim the previewed worktrees |
| `worktree-remove-plan` | Preview the worktrees that may be removed |
| `worktree-remove-apply` | Remove the confirmed worktrees |
| `branch-gc-plan` | Preview deleting the merged, unused local branches |
| `branch-gc-apply` | Delete the previewed local branches |
| `worktree-slot` | Fixed worktree slots, warmed from the seed |
| `worktree-new` | Make a lane worktree in the primary checkout and verify it |
| `throwaway-repo` | Make a throwaway staging repository |
| `worktree-install-plan` | Preview a scoped package install |
| `hygiene-plan` | Preview what may move to the holding folder |
| `hygiene-apply` | Move the previewed leftovers to the holding folder |
| `session` | Start a Claude Code session (legacy form) |

## Which page explains what

| Group | Explained on |
| --- | --- |
| Start | [Sessions](/setup/sessions/) — launch options, roles, session names |
| Project | [Project setup](/workflow/project-setup/) (project, agents, generation, language), [SPEC and TDD](/workflow/spec-and-tdd/) (spec, tdd), [Cards](/workflow/cards/) (card, ledger, card-import, card-summary), [Documentation](/workflow/docs/) (docs), [Claude Code and git settings](/setup/host-settings/) (claude-settings, secret-deny, hooks, git-hooks, go-hooks, go-settings, agents-merge), [Move from the Go generation](/start/migrate-from-go/) (claude-md), [GitHub](/reference/github/) (github, project-ci, labels), [Checks](/workflow/verify/) (check, project-check), [Code index and search](/setup/code-map/) (index-build), [Diagnose problems](/help/diagnose/) (check-tree) |
| Update and move | [Update and recovery](/setup/update/) (update, update-plan, update-apply, recovery, apply-recover), [Move from the Go generation](/start/migrate-from-go/) (go-state, go-residue, home-state, home-retire, home-archive, layout, migrate, skills-legacy), [Cleanup](/help/cleanup/) (cleanup, tidy, reports-move), [Worktrees](/setup/worktrees/) (worktree-move) |
| Keys | [Keys and models](/setup/keys-and-models/) |
| Diagnose | [Diagnose problems](/help/diagnose/) (doctor, claude-doctor, identity, baseline-inventory, improve), [Cleanup](/help/cleanup/) (optimize-plan), [Worktrees](/setup/worktrees/) (worktree-report), [Install](/start/install/) (install-inspect) |
| Lane and leader | [Leader and lane sessions](/workflow/team/) (leader, lane, goal, session, flow), [Sessions](/setup/sessions/) (usage-limit), [Review and merge](/workflow/review-and-merge/) (audit-claim, audit-gate, release-audit-summary, trailers, bundle, gate), [GitHub](/reference/github/) (claim, queue, close-check, card-times, wait, pr, effect, labels-check), [Checks](/workflow/verify/) (heavy-slot), [Install](/start/install/) (build-number) |
| Checks | [Checks](/workflow/verify/) (repo-scans, flake, parity-check, run-verify), [SPEC and TDD](/workflow/spec-and-tdd/) (plan-admit), [Review and merge](/workflow/review-and-merge/) (review-package, review-check) |
| Internal | [Code index and search](/setup/code-map/) (index-query, atlas, search, context), [Files and folders](/reference/files/) (package, project-skill, skill-manifest, manifest-merge-driver), [Worktrees](/setup/worktrees/) (worktree-gc, branch-gc, worktree-slot, worktree-new, worktree-install-plan), [Cleanup](/help/cleanup/) (hygiene), [Claude Code and git settings](/setup/host-settings/) (statusline, hook-receipt, hook-dispatch), [Diagnose problems](/help/diagnose/) (snapshot-describe), [Checks](/workflow/verify/) (cost-report) |
