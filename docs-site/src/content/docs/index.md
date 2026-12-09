---
title: What is MoAI-ADK
description: What MoAI-ADK is, why it exists, the workflow it runs, and where to go next.
sidebar:
  order: 1
hero:
  tagline: What MoAI-ADK is, why it exists, and where to go next.
  actions:
    - text: Install
      link: /start/install/
    - text: How MoAI-ADK works
      link: /concepts/how-it-works/
      variant: secondary
---

![MoAI-ADK, the Agentic Development Kit: pixel-art moai statues on a coast at sunset](../../assets/moai-adk-og.jpg)

MoAI-ADK is an open-source **agentic development kit** by 모두의AI ("everyone's AI"): a kit that runs one workflow — **read → plan → run → verify → audit → sync** — inside Claude Code through a single shared `moai` **skill** (the instruction package Claude Code loads so it can run the workflow), with local cards as the work ledger. Every step leaves evidence — the command that ran, its output, its exit code, recorded where the next reader can find it — so the end of a request is a recorded result, not a claim. A check counts as passed only when its command ran and its output was seen.

## Why MoAI-ADK

- **The name.** MoAI comes from 모두의AI — "everyone's AI": one workflow that anyone working with a coding agent can pick up. **ADK** is the agentic development kit: the pieces an agent needs to build software reliably — shared instructions, a work ledger, recorded evidence and an independent review — packaged so every project gets them with one install.
- **Why a kit.** A coding agent writes good code, but a bare chat drifts. Long sessions fill the **context window** (what the model can see at once) and earlier decisions fall out of its memory, so the work slowly leaves the track — files change that were never part of the ask, checks get skipped, the result stops matching the request.
- **How the kit holds the line.** Every request gets one route. A change is written down before code moves, as a card with acceptance criteria (and an approved SPEC when the change is risky). Each stage ends in recorded evidence. A separate session reviews the finished change. And sync keeps the documentation matching what actually ships.

## Who it is for

Developers and teams who build software with Claude Code — or with z.ai GLM through the same launcher — and want every change to carry recorded verification and an independent review before it lands.

GLM runs through the same `moai` launcher (`moai glm`). If you subscribe to z.ai GLM, you can use the project's referral link, [https://z.ai/subscribe?ic=1NDV03BGWU](https://z.ai/subscribe?ic=1NDV03BGWU). The referral link and the referral credit it earns are used for moai-adk open-source development.

## What a project gets

- **One workflow for every request.** Type `/moai <request>` in the Claude Code chat: the request picks a **route** (the named pattern MoAI follows for one kind of request) — READ, PLAN, RUN, AUDIT, SYNC, PROJECT, UPDATE, IMPROVE, AGENT or LEADER — and the route decides which helper agents run, in which order. You describe the work in your own words; the route word never needs to be typed.
- **A local work ledger.** Work is tracked as **cards** (one card is the unit of work in the **ledger**, the project's local record of its work, read and written by the `moai card` commands). A card's body, acceptance criteria and notes are its state; nothing is lost between sessions.
- **A worktree per change.** Every change is prepared in its own **worktree** (a separate checkout git keeps beside the main one) on its own branch, so changes never overwrite each other and the main checkout stays clean.
- **An independent review before landing.** A session other than the author reviews the exact revision and records a **verdict** (the reviewer's recorded judgement on the revision) before the change joins the integration branch. Nothing merges on a say-so.

## One change, end to end

```mermaid
flowchart TD
    sc["Card, and a SPEC for a risky change<br/>design and scope"] --> take["Take the card"]
    take --> wt["Isolated worktree"]
    wt --> impl["Implement"]
    impl --> verify["Verify: run the checks,<br/>record exit codes"]
    verify --> review["Independent review<br/>by another session"]
    review --> land["Land once on the<br/>integration branch"]
```

A change starts as a card that carries its acceptance criteria — the testable sentences the work is judged by. A risky change, one that deletes, changes permissions or gates, or touches HOME, also has a **SPEC** (the design a change implements, kept at `.moai/specs/<SPEC-ID>/spec.md` in the project). A session takes the card, implements the smallest change that does the task inside the card's write scope (the paths the card allows its session to change), and runs the checks the change can break, recording each command with its exit code. A session that did not write the change then reviews the exact revision against the criteria. Only then does one **landing** (the commanded join of one finished, reviewed change) move the integration branch — the one local branch every finished change joins — which is named **NeXT** by default: New · engineering · eXperience · Together, people and agents building one product side by side, each in a place of their own. Work in parallel; land once.

## Where to go next

- [Install](/start/install/) — put the `moai` binary on your machine and check the installation.
- [How MoAI-ADK works](/concepts/how-it-works/) — the routes of `/moai`, the base agents, and how cards, SPECs and evidence relate.
- [Agentic Git Flow](/concepts/agentic-git-flow/) — the branches, worktrees, landings and releases behind "Work in parallel. Land once."
