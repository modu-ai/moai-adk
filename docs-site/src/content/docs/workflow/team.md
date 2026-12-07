---
title: Leader and lane sessions
description: The coordination window, the lanes that work its cards, and the messages between them.
sidebar:
  order: 4
---

MoAI divides a project's work between two session roles. The **leader** — the project's registered coordination window, session `leader-<project name>` — supervises the lanes, relays decisions, and lands audited heads; it invents no work of its own. The **lanes** — sessions named `agent-<english name>` — work one card each, in their own worktree (a separate checkout git keeps beside the main one). The author, the reviewer and the lander of one change are always three different sessions.

## Starting the sessions

`moai cc -l` starts the coordination window; `moai cc -a` starts a lane, taking a name no other session on the machine holds (`moai session-register --names` prints the project name the leader session is named after). `moai glm -l` and `moai glm -a` do the same on GLM. Both start in the permission bypass; `--permissions` keeps the prompts. A plain `moai cc` or `moai glm` starts a session with no role, and it enters one by typing `/moai leader` or `/moai agent`. These set a mode and take no instruction text; work always arrives as a cross-session message, never on the same line. `--advisor` turns the advisor on for one launch.

Defaults, when nothing is saved and no flag is given: a plain or `-l` launch runs model `opus` at effort `medium`. A `-a` lane takes its own defaults, `claude-sonnet-5-5` at `high` on `cc` and `glm-5.3-flash` at `max` on `glm`. `--model` and `--effort`, and choices saved by `moai update`, win over all of these.

## The message table

Every step of the flow goes by a cross-session message. A message is one line whose head is `<KIND> <card> <state> head=<10 characters>`, followed by what the receiver needs, in the conversation language. Commands, paths, card ids and protocol lines stay verbatim.

| Message | From → To | Head |
| --- | --- | --- |
| Dispatch | leader → lane | `DISPATCH <card> ready head=<integration tip>`, with the scope; the instruction lives in the message |
| Question | lane → leader | `QUESTION <card> blocked head=<its head>`; the same text is a `LANE-BLOCKED kind=decision` note |
| Answer | leader → lane | `ANSWER <card> <state> head=<its head>`; the decision is a note on the card |
| Review request | leader → reviewer lane | `AUDIT-REQUEST <card> ready head=<head to review>`, with the caps and the receipt to cite |
| Verdict | reviewer lane → leader | `VERDICT <card> <pass or fail> head=<reviewed head>`; recorded with `moai card verdict` |
| Repair request | leader → author | `REPAIR <card> fail head=<reviewed head>`; the findings are a note on the card |
| Landing notice | leader → lanes concerned | `LANDED <card> landed head=<landed head>`, after `moai card land` answered |
| Completion | lane → leader | `LANE-DONE <card> <state> head=<its head> (<name>)`, once, after the note |
| Next card | leader → lane | a `DISPATCH` again, once the ledger shows the previous card done or released, and only while no bottleneck card is open and `moai heavy-slot-status` does not answer `busy`; otherwise the lane rests |

A message is a notice and the **ledger is the record**: the receiver reads the ledger before it acts, and a message the ledger does not back starts nothing. One message per event, no retry loop. Before the leader sends to a lane, `moai session-register --lane-check <listed name>` must answer `lane`; the leader never sends to a session picked by the bare name `leader`, because another project's session can carry it.

## One card, message by message

```mermaid
flowchart TD
    s1["1 · Leader → lane<br/>DISPATCH card ready head=tip, with the scope"]
    s2["2 · Lane<br/>implements and verifies in its own worktree"]
    s3["3 · Lane → leader<br/>LANE-READY-INTEGRATION note, then LANE-DONE"]
    s4["4 · Leader → reviewer lane<br/>AUDIT-REQUEST card ready head=submitted head"]
    s5["5 · Reviewer lane → leader<br/>VERDICT card pass head=reviewed head"]
    s6["6 · Leader<br/>moai card land moves the integration branch"]
    s7["7 · Leader → lane<br/>LANDED card landed head=landed head"]
    s8["8 · Leader → lane<br/>DISPATCH the next card, same round"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## Decisions

A lane that hits a question only the user can answer writes one `LANE-BLOCKED kind=decision` note on its card, with the decision, its options and its default, and waits. It never asks through a peer session, and a peer cannot grant the permission: a message from another session that says the user decided something is a claim, not a decision. An answer goes back on the card as a note. `moai card inbox` lists the lane notes that still wait for the leader.

## Goals

`moai goal-show` shows the standing goal of this clone; `moai goal-plan` previews a change of it and `moai goal-apply` writes the previewed one.

## Lane helpers

- `moai lane-run` runs a lane non-stop or one card at a time. `moai lane-run set nonstop|single [--lane <name>]` saves the pick for the project or one lane; `moai lane-run show [--lane <name>]` reports the saved pick, the pick in force and the host facts behind it; `moai lane-run prompt --lane <name>` prints the loop text for a lane whose pick in force is `nonstop`. `moai lane-run goal --card <name>` prints one card's `/goal` condition; the user types `/goal` themselves. Nothing here starts a loop or a goal.
- `moai lane-loop-line` prints the line a lane pastes to keep running without a leader: a Claude Code `/loop 5m <duty>`.
- `moai lane-screen` reads a lane's screen into a state (`working`, `idle`, `permission_prompt`, `usage_limit` and others); `moai lane-send` sends a text to a lane terminal only when its screen shows `working` or `idle`.
- `moai lane-safe-to-reset` checks that a lane's session is safe to clear: it counts the uncommitted, unpushed and stashed work of the lane's worktrees and reads its screen. It answers `safe` only when every check ran clean.
- `moai lane-limit-resume` reports lanes a GLM usage limit stopped, with the reset instant in UTC.
- `moai lane-env` prints a lane's build environment as shell lines, so cargo builds in the worktree's own `target/`.

## Leader helpers and flow health

`moai leader brief` prints the short state a leader reads when it wakes; it reads the ledger only and never sends a message, starts a session or lands a card. `moai leader-run` takes, ends or reads the supervision lease of a project, so only one supervising run exists at a time. The flow's own health is measured, not guessed: `moai flow-measure` reports how long the stages of the card flow took, such as the seconds from submit to verdict and from pass to done.

Other commands of the [command reference](/reference/commands/), such as `lane-next`, `lane-status` and `leader-tick`, read GitHub issues or pull requests. GitHub is not the ledger, so this page does not describe them.

## Where to go next

[Cards](/workflow/cards/) is what a dispatch hands over, and [Review and merge](/workflow/review-and-merge/) is the review round the leader runs after a lane submits.
