---
title: How MoAI works
description: The routes of /moai, the base agents, and how cards, SPECs and evidence relate.
sidebar:
  order: 1
---

You type `/moai` followed by a request in your own words — "plan the caching layer", "fix the flaky import test". MoAI picks one **route** (the named pattern MoAI follows for one kind of request), and the route decides which helper agents run, in which order. Every step leaves **evidence** (a command that was run, with its output and exit code, recorded where the next reader can find it), so the end of a request is a recorded result, not a claim. The sessions — yours and every agent's — run in Claude Code, or GLM through the same launcher (`moai cc`, `moai glm`).

## From request to route

The route table, `references/routes.json` inside the skill, pairs each route with its instruction file. MoAI picks the route from the words of your request; the route word never needs to be typed. Ten routes cover everything:

| Route | What it handles |
| --- | --- |
| `READ` | A question answered from documents or the code: research, comparison |
| `PLAN` | A card or SPEC read and turned into ordered steps |
| `RUN` | A planned change made and verified; also a one-off page or web task |
| `AUDIT` | An independent, read-only review of one exact revision |
| `SYNC` | Documents, the SPEC Result and comments updated after a change |
| `PROJECT` | A project set up: detected, interviewed, its profile recorded (`/moai project`) |
| `UPDATE` | MoAI itself updated from the installed package |
| `IMPROVE` | The project's self-improvement loop: proposals drawn from recorded signals, applied after a preview and your pick |
| `AGENT` | This session becomes a lane that takes the project's cards one at a time (`/moai agent`) |
| `LEADER` | This window becomes the project's coordination window (`/moai leader`) |

Five routes — `PROJECT`, `UPDATE`, `IMPROVE`, `AGENT`, `LEADER` — need the `moai` binary on the machine; the other five run on the skill's text alone, so they work wherever the skill is installed, even with no CLI. The words `agent` and `leader` after `/moai` set a mode and take no instruction text: instructions for those modes arrive as a message from another session, not on the same line.

## The chain of agents

The **chains table** (`references/chains/index.md` inside the skill) fixes the order in which the session uses its helper agents for one request. Building something new runs `PLAN`, `RUN`, `SYNC`, `AUDIT` in that order; fixing a bug runs the same stages with a research step in front. The session starts each agent and hands the next one the previous result — the plan table, the test list, the **verdict** (the auditor's recorded judgement on a revision) — and an agent never starts another agent.

## The five base agents

A **base agent** is a helper session with one narrow job, started by the parent session; five are installed beside the skill.

- **moai-plan** reads one card or SPEC and the code it touches, and returns ordered steps with an acceptance-criteria table (the testable sentences the work is judged by). It writes nothing.
- **moai-research** answers one question from official documents or the code, with exact quotes, sources and read times. It writes nothing, so several can run at once, one question each.
- **moai-impl** makes one planned change — code or a test — inside a scope the parent fixed, in the parent's worktree, and runs the targeted checks. A bug fix starts with a test that fails for the reported reason, before the fix exists.
- **moai-docs** updates the documents, the SPEC's Result and the `@cc:` comments a change made stale, so the written record matches what shipped. It runs before the audit and changes no code.
- **moai-audit** reads one exact revision, read-only, and gathers the evidence for a verdict against the acceptance criteria. It never reviews a change it helped write.

## Card, SPEC, evidence

Work is tracked in three linked places.

A **card** is one unit of work in the project's ledger; its body, acceptance criteria, notes and reservation are its state. The **ledger** is the project's local record of cards, read and written by the `moai card` commands. GitHub carries releases, CI and the release gate — not the work itself.

A **SPEC** is the design a change implements, written at `.moai/specs/<SPEC-ID>/spec.md`; it is written for a risky change (one that deletes, changes permissions or gates, or touches HOME). For every other change, the card's body and criteria are the design. A **criterion** is marked met only with the command that proved it, run by the session that marks it: `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`. A document or another agent's say-so marks nothing.

Two core rules run under every route. *Research first*: for every feature, read the current official documentation and record what was verified before building. *No unobserved claim*: a check counts as passed only when its command ran in this session and the output was seen — a text match alone is a hypothesis.

## Where to read more

[Cards](/workflow/cards/) for the ledger, [SPEC and TDD](/workflow/spec-and-tdd/) for designs and test locks, [Checks](/workflow/verify/) for choosing and running checks, [Leader and lane sessions](/workflow/team/) for how sessions divide the work, [Review and merge](/workflow/review-and-merge/) for the audit and the gate, and [Documentation](/workflow/docs/) for keeping translations in sync. [Agentic Git Flow](/concepts/agentic-git-flow/) explains how the branches, worktrees, landings and releases fit together.

**Next:** start a leader and two lanes (`moai cc -l`, then `moai cc -a` twice) and watch one card go end to end.
