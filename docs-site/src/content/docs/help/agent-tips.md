---
title: Agentic coding tips
description: A parallel-sessions example — one leader window, several agent windows, and a browser review in between.
sidebar:
  order: 3
---

## Parallel development across several sessions, reviewed in the browser

This is an example of what the flow looks like once your environment and permissions are set up — MoAI does not set any of it up for you, and nothing on this page runs by itself.

A request that arrives outside the terminal — typed into another tool's chat — can reach the leader window through a host adapter. From there the flow runs in parallel:

1. the leader hands each card to an agent, with the review criteria the card will be judged by;
2. the agents implement in parallel, each in its own worktree, with write scopes that do not overlap;
3. the finished pages and changes are reviewed in a browser;
4. the leader lands the audited changes one at a time.

![The Orca screen with one leader window and four agent windows side by side](../../../assets/orca-parallel-sessions.png)

*Labels added; contents hidden.*
