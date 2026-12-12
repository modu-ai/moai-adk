---
title: Status line
description: How to read the three lines of the Claude Code status line, item by item and symbol by symbol. What appears when, and where to turn it on and off.
sidebar:
  order: 4
---

`moai statusline` is the command that draws the Claude Code status line. Claude Code passes the session information on standard input, the command prints up to three lines of raw text, and Claude Code shows them as they are. The first line says who the session is and where it stands, the second says the two versions and the card flow, and the third says the usage limits. An empty line is dropped and the lines after it move up by one. This is what it looks like when the project ledger has open cards (on a narrow terminal each line shrinks to the widest form that fits):

```text
🧠 Opus high·t | 📡 anthropics/claude-code, 📮 46 🔀 0 | 🅱️ main | 🔗 #1234 pending
🤖 2.1.90 | 🗿 4.2650.0-dev+105 | 📋 25 → 🚀 3 → 👀 2 → ✅ 12 | 🙋 5
🔋 CW ░░░░░░░░░░ 8% | 🔋 7D ████░░░░░░ 41% (4d 23h)
```

Another example from the same build. When the repository's upstream is unknown, the marks before and after it drop out quietly, and the branch name and the change mark stay:

```text
🧠 Opus | 📡 modu-ai/moai-adk, 📮 n/a 🔀 n/a | 🅱️ main +2
```

The width of each line is `COLUMNS` minus 2 and the inner padding, and when there is no room, items drop out in a fixed order. The colors are Catppuccin by default; with `NO_COLOR` or `MOAI_NO_COLOR` set to a non-empty value the output is raw text. Color sits on top of the symbols and numbers, so every piece of information reads without it.

## Line 1: the session and its place

| Item | Meaning | When it appears |
| --- | --- | --- |
| `🧠 <model>` | The model name of this session | When the model is known. It stays at every width |
| effort text | Follows the model. The `·t` of `high·t` means thinking is on | When the effort is known or thinking is on. It is the first to go when the line narrows |
| `📡 <owner/repo>` | The repository. Only the repository name when narrow | When git yields the repository |
| `📮 <n>` / `🔀 <n>` | Open Issues / open pull requests | At the widest width only. `n/a` when the query failed or has not run yet; 0 is shown as a number |
| `🅱️ <name>` | The integration branch, following `work_flow.integration_branch` of the profile. In a main checkout whose profile names no integration branch, the checkout branch `HEAD` points to appears instead (no distance mark then) | When the name is set or the checkout branch can be read. It stays at every width |
| `(🏷️ <7 chars>)` | The first 7 characters of the commit the integration branch's local ref points to; `n/a` when the ref cannot be read | After the integration branch, when it is set |
| `↑<n>` / `↓<n>` | Commits ahead of / behind the upstream. 0 is not written | In a linked worktree, or when the upstream is known. At the widest width only |
| `🌳 <branch>` | The checkout branch the `HEAD` file points to. It appears in a linked worktree only; the main checkout's branch is shown by the `🅱️` item instead | In a linked worktree. It stays at every width |
| `+<n>` | The number of changed files, one per file `git status` sees | At the widest width only. In the main checkout it attaches to the `🅱️` item, in a linked worktree to the `🌳` item |
| `🔗 #<n>` / `🔗 !<n>` | The pull request of this session; a merge request uses `!`. The review state follows it and the item is a link | When the input carries a pull request |

An item with no input drops out whole, with its separator. As the width shrinks, the git numbers (`↑ ↓`, `+n`) go first, then the Issue and pull request counts, and the model keeps its first word and the repository its name. Narrower still, the repository item and the effort and thinking text go, and last the commit mark (`🏷️`) and the pull request.

## Line 2: versions and the card flow

| Item | Meaning | When it appears |
| --- | --- | --- |
| `🤖 <version>` | The Claude Code version (no `v`) | When the version is read. It is the first to go when narrow |
| `🗿 <version>` | The MoAI version (no `v`). `current -> latest` when a newer one exists | When the project's applied generation is read |
| `🗂️ C-<number>` | The card this session works on: the card whose reserved worktree is the folder the session runs in, otherwise the lowest-numbered card in progress or in review that the session holds. With more than one card it reads `C-<number> +<others>` | When the session has such a card and the ledger can be read. Without one, the item and its separator are left out. It drops right after the MoAI version when narrow, and the `cards` switch hides it |
| `(🙏 moai update)` | A mark that the background check has installed a newer release this build has not applied yet; the version item shows the arrow to it. Run `moai update` in a terminal. It disappears once the release is applied | When the check has installed such a release. It wins over the next mark when both hold. It appears and disappears together with the version item |
| `(🙏 /moai update)` | A mark that the project is behind: its apply record names an older build. Run `/moai update` in the session. It disappears once the project's files are applied | When the project's apply record is older than the running build and no installed release is waiting. It appears and disappears together with the version item |
| `📋 <n>` → `🚀 <n>` → `👀 <n>` → `⏳ <n>` → `✅ <n>` | The card flow; see the list below | When the project ledger is read. An item with 0 cards drops out with its arrow |
| `☑️ <n>(<m>)` | n landed cards that still have open criteria, and their m criteria | When there is at least one. It stays even when the flow narrows |
| `⛔ <n>` / `🙋 <n>` | Cards waiting for a decision / HOLD cards nobody has taken back yet. A card that was taken back or closed by merging is counted nowhere | When there is at least one of each. It stays at every width |
| `✋ <n>` | n cards that went past their reference time for their situation and need a hand. It counts the same cards as the suggestions of `moai card stats`, which also names the first of them | When there is at least one. It stays at every width |

- `📋`: cards that were made and wait their turn.
- `🚀`: cards a lane is working on. A card whose lease ended without being handed back is counted here too.
- `👀`: cards that were submitted and are in review.
- `⏳`: cards that passed review or were landed.
- `✅`: cards landed or closed today.

When the notes of the ledger cannot be read, the flow shows only as `📋 <n> 🚀 <n>` and guesses nothing. Draft cards are not on this line. The order when it narrows: the Claude Code version, then the MoAI version (with the update mark), then the card of the session (`🗂️`), then the left items of the flow (`📋` first, `✅` last). The `☑️ ⛔ 🙋 ✋` next to the flow stay at every width.

## Line 3: the limits

| Item | Meaning | When it appears |
| --- | --- | --- |
| `🔋 CW <n>%` | The share used of the auto-compact window, the point where Claude Code compacts the conversation (Claude Code 2.1.336 and later give it this way, and it is the host's number as it is; before that it was the share of the whole context window, what the model can see at once) | Always when the item is on. `CW n/a`, with no battery and no bar, when the share is unknown |
| `🔋 5H <n>%` | The share used of the 5-hour usage window | Only when the input carries the share. A window whose reset time has passed drops out |
| `🔋 7D <n>%` | The share used of the 7-day usage window | When the window exists. `n/a` when the share is unknown |
| `💰 <n>.nn` | The cost up to this session (dollars, two decimals) | Only when the input has neither 5H nor 7D, and only below one million dollars |

The numbers and bars say the share used. The battery icon turns to `🪫` above 70% used, and the bar fills as many of its 10 cells as the share used. The filled cells are green up to 30%, yellow up to 50%, peach up to 70% and red above. The number carries the same information, so it reads without the colors. 5H and 7D can carry a reset countdown after them: `(6d 21h)`, `(1h 30m)` or `(0m)`, where 1 to 59 seconds show as `(0m)`. A window past its reset drops out of the line, and a window with an abnormally long countdown gets none.

## Where to turn it on and off

It is set in the project's `.moai/config/sections/statusline.yaml`:

```yaml
statusline:
  theme: catppuccin-latte
  padding: 2
  segments:
    usage_5h: false
    pr: false
```

- `theme`: the color theme. The default is `catppuccin-mocha`, and the light theme is `catppuccin-latte`.
- `padding`: the same number as the inner padding of the `statusLine` setting of Claude Code ([Claude Code and git settings](/setup/host-settings/) shows how the `statusLine` key is merged into the project's settings). It is used in the width calculation.
- `segments`: one switch per item. The keys are `model`, `effort_thinking`, `github`, `git_branch`, `worktree`, `pr`, `context`, `usage_5h`, `usage_7d`, `cost`, `claude_version`, `moai_version` and `cards`. A key not in the list is read as on. `.moai/statusline.local.yaml` wins over this file.

## Where the data comes from

The card counts are counted from the project ledger, read only, and the Issue and pull request counts are read from a cached query (the refresh runs on its own after the render ends, so the line never waits). The git numbers are counted from local ref files alone and ask the remote nothing. When the input carries a subagent list (`tasks`), the command answers one JSONL line per agent instead of a status line.
