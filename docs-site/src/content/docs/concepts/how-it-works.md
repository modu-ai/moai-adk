---
title: How MoAI works
description: The routes of /moai, the base agents, and how cards, SPECs and evidence relate.
sidebar:
  order: 1
---

You type `/moai` followed by a request in your own words — "plan the caching layer", "fix the flaky import test", "research which retry library to use". MoAI reads the request, picks one **route** (the named pattern MoAI follows for one kind of request), and the route decides which helper agents run, in which order. Every step leaves **evidence** (a command that was run, with its output and exit code, recorded where the next reader can find it), so the end of a request is a recorded result, not a claim. The sessions — yours and every agent's — run in Claude Code, or GLM through the same launcher (`moai cc`, `moai glm`).

## From request to route

The route table, `references/routes.json` inside the skill, pairs each route with its instruction file. MoAI picks a route from the words of your request; the route word never needs to be typed. Ten routes cover everything:

| Route | What it handles |
| --- | --- |
| `READ` | A question answered from documents or the code: research, comparison |
| `PLAN` | A card or SPEC read and turned into ordered steps |
| `RUN` | A planned change made and verified; also a one-off page or web task |
| `AUDIT` | An independent, read-only review of one exact revision |
| `SYNC` | Documents, the SPEC Result and comments updated after a change |
| `PROJECT` | A project set up: detected, interviewed, its profile recorded (`/moai project`) |
| `UPDATE` | MoAI itself updated from the installed package |
| `IMPROVE` | The project's self-improvement loop: proposals drawn from recorded signals, judged against the project's evaluation cases, applied only after a preview and your pick |
| `AGENT` | This session becomes a lane that takes the project's cards one at a time (`/moai agent`) |
| `LEADER` | This window becomes the project's coordination window (`/moai leader`) |

Five routes — `PROJECT`, `UPDATE`, `IMPROVE`, `AGENT`, `LEADER` — need the `moai` binary on the machine; the other five run on the skill's text alone, so they work wherever the skill is installed, even with no CLI. The words `agent` and `leader` after `/moai` set a mode rather than adding request text: instructions for those modes arrive as a message from another session, not on the same line.

The session then reads the chains table, the core rules, and only the chosen route's own text — nothing else is loaded until it is needed.

## The chain of agents

A **chain** (the order in which the session uses its helper agents for one request) comes from the chains table, `references/chains/index.md`. Building something new runs `PLAN`, `RUN`, `SYNC`, `AUDIT` in that order; fixing a bug runs the same stages with a research step in front. The session starts each agent in turn and hands the next one the previous result — the plan table, the test list, the verdict (the auditor's recorded judgement on a revision). An agent never starts another agent.

```mermaid
flowchart TD
    req["Your request<br/>/moai fix the flaky import test"] --> route["Route<br/>picked from the route table"]
    route --> chain["Chain<br/>the stages and agents for that route"]
    chain --> run["Base agents run one after another<br/>each hands its result to the next"]
    run --> record["Result and evidence<br/>recorded on the card in the ledger"]
```

The picture above is the whole of a routed request: the route narrows the request to one pattern, the chain fixes the order of work, and the ledger holds what was done.

## The five base agents

A **base agent** (a helper session with one narrow job, started by the parent session) does the work of one chain stage. Five are installed beside the skill.

**moai-plan** reads one card or SPEC and the code it touches, and returns ordered steps with an acceptance-criteria table (the testable sentences the work is judged by). It writes nothing — the plan goes back to the parent, which hands it to the next agent.

**moai-research** answers one question from official documents or the code, with exact quotes, sources and read times. It writes nothing, so a parent can start several at once, one question each, and merge the answers.

**moai-impl** makes one planned change — code or a test — inside a scope the parent fixed, in the parent's worktree (a separate checkout git keeps beside the main one), and runs the targeted checks. A bug fix starts with a test that fails for the reported reason, before the fix exists.

**moai-docs** updates the documents, the SPEC's Result (the section of the SPEC that records what was verified) and the `@cc:` comments (markers the project's tools link to code) a change made stale, so the written record matches what shipped. It runs before the audit and changes no code.

**moai-audit** reads one exact revision, read-only, and gathers the evidence for a verdict against the acceptance criteria. It never reviews a change it helped write: the implementer and the auditor are always different sessions.

## Card, SPEC, evidence

Work is tracked in three linked places.

A **card** (one unit of work in the project's ledger) carries its body, its acceptance criteria, its notes and its reservation; those are its state. The **ledger** (the project's local record of cards, read and written by the `moai card` commands) is the work ledger. GitHub carries releases, CI and the release gate — not the work itself.

A **SPEC** (the design a change implements, written at `.moai/specs/<SPEC-ID>/spec.md`) holds the requirements and one verify command per acceptance criterion. A SPEC is written for a risky change (one that deletes, changes permissions or gates, or touches HOME); for every other change, the card's body and criteria are the design. A **criterion** (one testable sentence an acceptance is judged by) is marked met only with evidence: the exact command that proved it, run in the session that marks it. `moai card criterion <card> <n> --generation <g> --met --evidence <ref>` is how a criterion gets marked; a document or another agent's say-so marks nothing.

Two core rules run under every route. *Research first*: for every feature, read the current official documentation and record what was verified before building. *No unobserved claim*: a check counts as passed only when its command ran in this session and the output was seen — a text match alone is a hypothesis, and a report's numbers come from commands, not from memory.

## Where to read more

The workflow pages carry the detail: [Cards](/workflow/cards/) for the ledger, [SPEC and TDD](/workflow/spec-and-tdd/) for designs and test locks, [Checks](/workflow/verify/) for choosing and running checks, [Leader and lane sessions](/workflow/team/) for how sessions divide the work, [Review and merge](/workflow/review-and-merge/) for the audit and the gate, and [Documentation](/workflow/docs/) for keeping translations in sync. [Agentic Git Flow](/concepts/agentic-git-flow/) explains how the branches, worktrees, landings and releases fit together.
