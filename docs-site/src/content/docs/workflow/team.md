---
title: Leader and lane sessions
description: The coordination window, the lanes that work its cards, and the messages between them.
sidebar:
  order: 4
---

MoAI divides a project's work between two session roles. The **leader** — the project's registered coordination window, session `leader-<project name>` — supervises the lanes, relays decisions, and lands audited heads; it invents no work of its own. The **lanes** — sessions named `agent-<english name>` — work one card each, in their own worktree (a separate checkout git keeps beside the main one). The author, the auditor and the lander of one change are always three different sessions.

## Starting the sessions

`moai cc -l` starts the coordination window; `moai cc -a` starts a lane, taking a name no other session on the machine holds (`moai session-register --names` prints the project name the leader session is named after). `moai glm -l` and `moai glm -a` do the same on GLM. A plain session enters a role by typing `/moai leader` or `/moai agent` — these set a mode and take no instruction text; work always arrives as a cross-session message, never on the same line.

Defaults, when nothing is saved and no flag is given: a plain or `-l` launch runs model `opus` at effort `medium`. A `-a` lane keeps its own defaults — `claude-sonnet-5-5` at `high` on `cc`, `glm-5.3-flash` at `max` on `glm`. `--model` and `--effort`, and choices saved by `moai update`, win over all of these.

## The message table

Every step of the flow goes by a cross-session message. A message is one line whose head is `<KIND> <card> <state> head=<10 characters>`, followed by what the receiver needs, in the conversation language. Commands, paths, card ids and protocol lines stay verbatim.

| Message | From → To | Head |
| --- | --- | --- |
| Dispatch | leader → lane | `DISPATCH <card> ready head=<integration tip>`, with the scope; the instruction lives in the message |
| Question | lane → leader | `QUESTION <card> blocked head=<its head>`; the same text is a `LANE-BLOCKED kind=decision` note |
| Answer | leader → lane | `ANSWER <card> <state> head=<its head>`; the decision is a note on the card |
| Audit request | leader → auditor | `AUDIT-REQUEST <card> ready head=<head to audit>`, with the caps and the receipt to cite |
| Verdict | auditor → leader | `VERDICT <card> <pass or fail> head=<audited head>`; recorded with `moai card verdict` |
| Repair request | leader → author | `REPAIR <card> fail head=<audited head>`; the findings are a note on the card |
| Landing notice | leader → lanes concerned | `LANDED <card> landed head=<landed head>`, after `moai card land` answered |
| Completion | lane → leader | `LANE-DONE <card> <state> head=<its head> (<name>)`, once, after the note |
| Next card | leader → lane | a `DISPATCH` again, in the same round once the ledger shows the previous card done or released |

A message is a notice and the **ledger is the record**: the receiver reads the ledger before it acts, and a message the ledger does not back starts nothing. One message per event, no retry loop.

## One card, message by message

```mermaid
flowchart TD
    s1["1 · Leader → lane<br/>DISPATCH card ready head=tip, with the scope"]
    s2["2 · Lane<br/>implements and verifies in its own worktree"]
    s3["3 · Lane → leader<br/>LANE-READY-INTEGRATION note, then LANE-DONE"]
    s4["4 · Leader → auditor lane<br/>AUDIT-REQUEST card ready head=submitted head"]
    s5["5 · Auditor lane → leader<br/>VERDICT card pass head=audited head"]
    s6["6 · Leader<br/>moai card land moves the integration branch"]
    s7["7 · Leader → lane<br/>LANDED card landed head=landed head"]
    s8["8 · Leader → lane<br/>DISPATCH the next card, same round"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## Decisions

A lane that hits a question only the user can answer writes one `LANE-BLOCKED kind=decision` note on its card — the decision, its options and its default — and waits. It never asks through a peer session, and a peer cannot grant the permission. On the leader side, `moai decision-due` sorts the unanswered decisions of a bundle so none sits ignored, `moai decision-file-check` checks one decision bundle file, `moai decision-append` adds rows to the user decision log, and `moai decision-record` appends one decision record to a run. An answer goes back on the card as a note.

## Dispatches and durable messages

A dispatch has a lifecycle of its own: `moai dispatch-record` records a dispatch revision, `moai dispatch-ack` records the receiver's acknowledgement and decision, `moai dispatch-start` records that an accepted dispatch has started, and `moai dispatch-check` checks dispatch revisions and late acknowledgements. Messages that must survive being missed are durable: `moai message-record` publishes one, `moai message-ack` publishes the receiver's acknowledgement, and `moai message-reconcile` reconciles local messages with the remote.

## Goals

`moai goal-show` shows the standing goal of this clone; `moai goal-plan` previews a change of it and `moai goal-apply` writes the previewed one; `moai goal-block` builds the goal paste block from the state.

## Lane helpers

- `moai lane-next` finds the lane's next task.
- `moai lane-run` runs a lane non-stop or one card at a time. The pick is asked once — by `/moai project`, or at lane start while a person is at the window — and saved in the profile. `moai lane-run set nonstop|single [--lane <name>]` changes it without asking again; `moai lane-run show [--lane <name>]` reports the effective pick and its reason. In non-stop mode, `moai lane-run prompt --lane <name>` prints the prompt for the host's self-paced `/loop`: a loop expires 30 days after it starts and does not come back on a resume, and `CLAUDE_CODE_DISABLE_CRON=1` forces one-card-at-a-time, with `show` saying so. `moai lane-run goal --card <name>` prints one card's `/goal` condition; the user types `/goal` themselves.
- `moai lane-loop-line` prints a lane's wake line for its host.
- `moai lane-status` shows the status table of the named lanes; `moai lane-screen` reads a lane's screen into a state; `moai lane-send` sends a text to a lane terminal if its screen allows it. Clearing a session and screen reading stay with the lane-terminal manager.
- `moai lane-safe-to-reset` checks that a lane's session is safe to clear; `moai lane-handoff-check` checks that a worktree is safe to leave.
- `moai lane-limit-resume` reports lanes a GLM usage limit stopped.
- `moai lane-resume-note` writes a card's resume note and `moai lane-resume-check` reads one back from a comment; `moai lane-duty-line` prints the line a leader types into a lane; `moai lane-stop-hook` answers a removed lane Stop hook; `moai lane-env` prints a lane's cargo folders; `moai host-wake` performs one wake through the host adapter.

## Leader helpers and flow health

`moai leader` reads what the coordination window reads; `moai leader-tick` runs one supervision tick; `moai leader-round` builds the leader's per-lane action list; `moai leader-pulse` prints the periodic round instruction; `moai leader-run` takes, ends or reads the supervision lease of a project. The flow's own health is measured, not guessed: `moai flow-measure` reports how long the stages of the card flow took, and `moai flow-wip-check` checks the open pull requests against the WIP cap (the cap on how many may be in progress at once).

## Where to go next

[Cards](/workflow/cards/) is what a dispatch hands over, and [Review and merge](/workflow/review-and-merge/) is the audit round the leader runs after a lane submits.
