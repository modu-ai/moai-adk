---
title: What is MoAI
description: What MoAI ADK is, the workflow it runs, and where to go next.
sidebar:
  order: 1
hero:
  tagline: What MoAI is and where to go next.
  actions:
    - text: Install
      link: /start/install/
    - text: How MoAI works
      link: /concepts/how-it-works/
      variant: secondary
---

MoAI ADK is an open-source development kit that runs one workflow — **read → plan → run → verify → audit → sync** — inside Claude Code through a single shared `moai` **skill** (the instruction package Claude Code loads so it can run the workflow), with local cards as the work ledger. Every step leaves evidence — the command that ran, its output, its exit code, recorded where the next reader can find it — so the end of a request is a recorded result, not a claim. A check counts as passed only when its command ran and its output was seen.

## Who it is for

Developers and teams who build software with Claude Code — or with z.ai GLM through the same launcher — and want every change to carry recorded verification and an independent review before it lands.

## What a project gets

- **One workflow for every request.** A request typed as `/moai <request>` picks a **route** (the named pattern MoAI follows for one kind of request) — READ, PLAN, RUN, AUDIT, SYNC, PROJECT, UPDATE, WORK or LEADER — and the route decides which helper agents run, in which order. You describe the work in your own words; the route word never needs to be typed.
- **A local work ledger.** Work is tracked as **cards** (one card is the unit of work in the **ledger**, the project's local record of its work, read and written by the `moai card` commands). A card's body, acceptance criteria and notes are its state; nothing is lost between sessions.
- **A worktree per change.** Every change is prepared in its own **worktree** (a separate checkout git keeps beside the main one) on its own branch, so changes never overwrite each other and the main checkout stays clean.
- **An independent audit before landing.** A session other than the author reviews the exact revision and records a **verdict** (the auditor's recorded judgement on the revision) before the change joins the integration branch. Nothing merges on a say-so.

## One change, end to end

```mermaid
flowchart LR
    sc["SPEC and card<br/>design and scope"] --> take["Take the card"]
    take --> wt["Isolated worktree"]
    wt --> impl["Implement"]
    impl --> verify["Verify: run the checks,<br/>record exit codes"]
    verify --> audit["Independent audit<br/>by another session"]
    audit --> land["Land once on the<br/>integration branch"]
```

A change starts as a **SPEC** (the design a card implements, kept at `.moai/specs/<SPEC-ID>/spec.md` in the project) and a card that carries its acceptance criteria — the testable sentences the work is judged by. A session takes the card, implements the smallest change that does the task inside the card's write scope (the paths the card allows its session to change), and runs the checks the change can break, recording each command with its exit code. A session that did not write the change then audits the exact revision against the criteria. Only then does one **landing** (the commanded join of one finished, audited change) move the integration branch — the one branch every finished change joins — which is named **NeXT**: New · engineering · eXperience · Together, people and agents building one product side by side, each in a place of their own. Work in parallel; land once.

## Where to go next

- [Install](/start/install/) — put the `moai` binary on your machine and check the installation.
- [How MoAI works](/concepts/how-it-works/) — the routes of `/moai`, the base agents, and how cards, SPECs and evidence relate.
- [Agentic Git Flow](/concepts/agentic-git-flow/) — the branches, worktrees and landings behind "Work in parallel. Land once."
