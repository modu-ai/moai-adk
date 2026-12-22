---
title: Agentic coding tips
description: A walkthrough of parallel work — one leader window, several lanes in their own worktrees, and an independent review of risky changes.
sidebar:
  order: 3
---

This is what the flow looks like once your environment and permissions are set up — MoAI sets none of it up for you, and nothing on this page runs by itself.

One window becomes the leader (`moai cc -l`, session `leader-<project name>`) and each of the others becomes a lane (`moai cc -a`, session `agent-<english name>`). The leader hands one card to one lane by a cross-session message; the card carries the acceptance criteria the change will be judged by. Each lane works in its own worktree, writes only inside its card's scope, and only commits — a lane never pushes and never opens a pull request.

When a lane finishes, it submits its head commit in a READY note. A tier 2 change (deletion, permissions, gates, HOME) is then read by a session that wrote none of it, which judges that exact head against the criteria and records the verdict; a tier 0 or 1 change lands on its passing card check and a clean weakened-test scan. The author never audits their own change. The leader lands the heads that qualify on the local integration branch, one at a time or 2 to 8 together in one batch, and a card closes when its head lands. Several lanes can work several cards in the same afternoon, and the branch moves once per landing.

Where to go next: [Leader and lane sessions](/workflow/team/) is the round that moves cards, and [Cards](/workflow/cards/) is the ledger the cards live in.
