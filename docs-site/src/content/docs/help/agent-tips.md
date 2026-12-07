---
title: Agentic coding tips
description: A parallel-sessions example — one leader window, several agent windows, and a browser review in between.
sidebar:
  order: 3
---

## Parallel development across several sessions, reviewed in the browser

This is an example of what the flow looks like once your environment and permissions are set up — MoAI does not set any of it up for you, and nothing on this page runs by itself.

One window is the leader (`moai cc -l`, session `leader-<project name>`) and each of the others is a lane (`moai cc -a`, session `agent-<english name>`). From there the flow runs in parallel:

1. the leader hands each card to a lane by a cross-session message; the card carries the acceptance criteria it will be judged by;
2. the lanes implement in parallel, each in its own worktree, with write scopes that do not overlap, and only commit — a lane never pushes and never opens a pull request;
3. each lane submits its head commit in a READY note, and a session other than its author reviews that exact head — the finished pages and changes can be looked at in a browser;
4. the leader lands the audited heads on the local integration branch, one head at a time or 2 to 4 together.

![The Orca screen with one leader window and four agent windows side by side](../../../assets/orca-parallel-sessions.png)

*Labels added; contents hidden.*
