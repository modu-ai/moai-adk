---
title: Agentic Development Kit for Claude Code
description: "Open-source agentic development kit for Claude Code, written in Rust: one spec-driven workflow from plan to landing, with independent code review and a git worktree per change."
sidebar:
  order: 1
hero:
  tagline: One workflow from plan to landing, with recorded evidence at every step.
  actions:
    - text: Install
      link: /start/install/
    - text: How MoAI-ADK works
      link: /concepts/how-it-works/
      variant: secondary
---

![MoAI-ADK, the Agentic Development Kit: pixel-art moai statues on a coast at sunset](../../assets/moai-adk-og.jpg)

MoAI-ADK runs **plan → implement → real verification → independent review (for risky changes) → landing** as one flow inside Claude Code, through one shared `moai` skill — the name comes from 모두의AI, "everyone's AI". Parallel sessions work side by side and each change still lands exactly once (NeXT-Flow: **Work in parallel. Land once.**). Every step leaves recorded evidence: the command that ran, its output, its exit code.

## What you get

- **One workflow for every request.** Type `/moai <request>` in your own words; MoAI picks the route that matches and runs it.
- **A local work ledger.** Every change is a card with acceptance criteria, and the card's state survives between sessions.
- **A worktree per change.** Changes never overwrite each other, and a risky change lands only after a session that did not write it passes it.

## Try it

1. Get the binary: run the installer — `curl -fsSL https://adk.mo.ai.kr/install.sh | sh` on macOS/Linux, or `irm https://adk.mo.ai.kr/install.ps1 | iex` in Windows PowerShell. Details and options are on the [Install](/start/install/) page.
2. Run `moai update` — it installs the `moai` skill and the base agents into your Claude Code.
3. Run `moai cc` in a project folder to start a session.
4. Type `/moai project` to set the project up.
5. Type `/moai <request>` — your first request, in your own words.

## Why it holds the line

Every change gets a card whose acceptance criteria judge it, every stage ends in recorded evidence, a risky change is reviewed at its exact revision by a session that did not write it before it lands, and one landing joins it to the integration branch — nothing merges on a say-so.

## Who it is for

Developers and teams who build software with Claude Code — or with z.ai GLM through the same launcher — and want every change to carry recorded verification, and risky ones an independent review. If you use z.ai GLM, setup lives on [Keys and models](/setup/keys-and-models/).

## Alone or in a team

NeXT-Flow is one developer's flow for isolated parallel agent sessions; a team works on top of it.

| Layer | Work | Shared |
| --- | --- | --- |
| Personal: NeXT-Flow | cards, worktrees, landing on the local integration branch | nothing of the card ledger |
| Team: GitHub Flow or git-flow | a pull request from that branch to `main`, human review, merge | SPECs, code, pull request reviews |

The card ledger is not shared. A git-flow team opens the pull request to its own integration branch, and opening it needs the `remote_copy` setting, off by default. See [Agentic Git Flow](/concepts/agentic-git-flow/).

## Where to go next

- [Install](/start/install/) — get the `moai` binary on your machine and check the installation.
- [How MoAI works](/concepts/how-it-works/) — the routes of `/moai`, the base agents, and how cards, SPECs and evidence relate.
- [Agentic Git Flow](/concepts/agentic-git-flow/) — the branches, worktrees, landings and releases behind "Work in parallel. Land once."
