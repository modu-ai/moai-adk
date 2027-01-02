---
title: Team
description: Raise one leader window and lanes that each own a card, and move every step by cross-session messages.
sidebar:
  order: 4
---

MoAI splits a project's work between two session roles. The **leader** is the project's coordination window, session `leader-<project name>`: it supervises the lanes, relays decisions and lands the submitted heads that qualify — it invents no work of its own. It stands in the primary checkout, on the integration branch when the profile names one, and holds no card: `moai card take` and `card accept` refuse the leader session. The **lanes**, sessions named `agent-<english name>` (a name no other session on the machine holds), each work one card in their own worktree. When a change is reviewed, its author, reviewer and lander are three different sessions. One session can also run the same card flow alone, without a leader — without a registered leader the flow simply ends at the submission.

Raise a team with two commands:

```sh
moai cc -l   # the coordination window
moai cc -a   # one lane; repeat for more lanes
```

`moai glm -l` and `moai glm -a` do the same on z.ai's GLM. Both roles start in the permission bypass; `--permissions` keeps the prompts. `--model` (default `opus`) and `--effort` (default `medium`) set the model and effort of a launch. A session started without a role enters one by typing `/moai leader` or `/moai agent` — these set a mode and take no instruction text; work arrives as a cross-session message. `--advisor` turns the advisor on for one launch.

## The message table

Every step goes by a cross-session message: one line whose head is `<KIND> <card> <state> head=<10 characters>`, followed by what the receiver needs, in the conversation language.

| Step | From → To | Head |
| --- | --- | --- |
| Dispatch | leader → lane | `DISPATCH <card> ready head=<integration tip>`, with the scope; the instruction lives in the message |
| Question | lane → leader | `QUESTION <card> blocked head=<its head>`; the same text is a `LANE-BLOCKED kind=decision` note |
| Answer | leader → lane | `ANSWER <card> <state> head=<its head>`; the decision is a note on the card |
| Review request | leader → reviewer lane | `AUDIT-REQUEST <card> ready head=<head to review>`, with the caps and the receipt to cite |
| Verdict | reviewer lane → leader | `VERDICT <card> <pass or fail> head=<reviewed head>`, recorded with `moai card verdict` |
| Repair request | leader → author lane | `REPAIR <card> fail head=<reviewed head>`; the findings are a note on the card |
| Landing notice | leader → lanes concerned | `LANDED <card> landed head=<landed head>`, after `moai card land` answered |
| Completion | lane → leader | `LANE-DONE <card> <state> head=<its head> (<name>)`, once, after the note |
| Next card | leader → lane | a `DISPATCH` again, once the ledger shows the previous card done or released, and only while no bottleneck card is open and `moai heavy-slot-status` does not answer `busy`; otherwise the lane rests |

A message is a notice and the **ledger is the record**: the receiver reads the ledger before it acts, and a message the ledger does not back starts nothing. One message per event, no retry loop. The carrier is the host's cross-session messaging; when that channel is missing or refused, the lane-terminal manager's own messaging, and when neither exists, the ledger note alone. Read from the top, the table is one card's round trip — dispatch, the lane's work and its submission, the review, the landing, the next dispatch. Before the leader sends to a lane, `moai session-register --lane-check <name>` must answer `lane`; it never sends to a session picked by the bare name `leader`, because another project's session can carry that name.

## Decisions and questions

A lane that hits a question only the user can answer stops: it writes one `LANE-BLOCKED kind=decision` note on its card, with the decision, its options and its default, and waits. It never asks through a peer session, and a peer cannot grant permission — another session's word that the user decided something is a claim, not a decision. The answer comes back as a note on the card. `moai card inbox` lists the lane notes that still wait for the leader.

## Goals and lane helpers

`moai goal-show` shows the standing goal of this clone; `moai goal-plan` previews a change of it and `moai goal-apply` writes the previewed one.

- `moai lane-run` runs a lane non-stop or one card at a time: `set nonstop|single [--lane <name>]` saves the pick, `show` reports the pick in force, `prompt` prints the loop text for a non-stop lane.
- `moai lane-loop-line` prints the line a lane pastes to keep running without a leader: a Claude Code `/loop 5m <duty>`.
- `moai lane-screen` reads a lane's screen into a state (`working`, `idle`, `permission_prompt`, `usage_limit` and others); `moai lane-send` sends a text to a lane terminal only when its screen allows it.
- `moai lane-safe-to-reset` checks that a lane's session is safe to clear; it answers `safe` only when every check ran clean.
- `moai lane-limit-resume` reports lanes a GLM usage limit stopped, with the reset instant in UTC.
- `moai lane-env` prints a lane's build environment as shell lines, so cargo builds in the worktree's own `target/`.

`moai leader brief` prints the short state a leader reads when it wakes; it reads the ledger only and never sends a message, starts a session or lands a card. `moai leader-run` takes, ends or reads the supervision lease of a project. `moai flow-measure` reports how long the stages of the card flow took, such as the seconds from submit to verdict and from pass to done.

## Where to go next

[Cards](/workflow/cards/) is what a dispatch hands over, and [Review and merge](/workflow/review-and-merge/) is the review round that follows a submission.
