---
title: SPEC and TDD
description: Write a SPEC, get it approved at its digest, and keep the RED tests locked while you work.
sidebar:
  order: 2
---

A **SPEC** (the design one card implements, written at `.moai/specs/<SPEC-ID>/spec.md`) is where MoAI puts design where the risk is: a SPEC is written for a **tier 2** change — a changed path under the audit's floor list, or a change that deletes, changes permissions, gates or HOME. For every other change the card's body and acceptance criteria are the design, and no SPEC is written. One SPEC goes with one branch, `spec/<slug>-<yyyymmdd>`, and lands once — one **landing** (the commanded join of one finished, audited change into the integration branch); larger work splits into several SPECs linked by `parent`.

## The form of a SPEC

`moai spec new <slug> --title <title> --minimal` writes the skeleton — Intent, Requirements, Acceptance, Scope and Plan. Without `--minimal` it adds Non-goals, Risks and Decisions (once Non-goals or Risks is present, both are required). Headings stay English; the body follows the conversation language. `moai spec check <id>` refuses a broken form and warns above 12 requirements or 400 lines — the answer is to split the SPEC, not to squeeze it.

- **Requirements**, one per line: `- REQ-<n>: <sentence>`. In **GEARS** form — `[Where …] [While …] [When …] <subject> shall <behavior>`. Two rules `moai spec check` enforces: exactly one `shall` per requirement (a second behaviour goes on its own REQ line), and every `When` requirement carries a failure path — an `IF <condition>, THEN <subject> shall …` line linked to the requirement it covers, or an explicit `· failure: none — <reason>`.

![Anatomy of one GEARS requirement line: three bracket tags, the subject, exactly one shall, and the two failure-path shapes](../../../assets/b-gears-anatomy.png)

*One requirement line, part by part.*
- **Acceptance** — the acceptance criteria (the testable sentences the work is judged by): `- AC-<n> (REQ-…): <result>` with one `verify:` command per criterion. A criterion nobody can check is not written as met.
- **Scope**: `write:` (the paths the card may change), `read-only:` (what it may read but not touch), `forbidden:` (what it must not touch at all). A shared file of the project profile is never listed as forbidden — a card writes it only through a line lease (a short lease on specific lines of the file).

## The approval digest

A draft has no approval, and nothing approves a SPEC but the user's own in-session selection. The Interview section carries the choices, asked and answered. The approval is recorded in the frontmatter (the `---` metadata block at the top of the file) — `approval: {by: user, at: <date>, basis: "<the selection>", digest: "<the digest moai spec show prints>"}` — and the status becomes `approved`. The digest covers the requirements, the acceptance criteria, the `forbidden:` entries and the lines of `## Decisions`: those are what a later edit must not quietly change. Changing anything the digest covers raises `revision` and needs a new approval; the plan, risks, result and interview text can change without one.

```mermaid
flowchart TD
    draft["moai spec new<br/>the skeleton sections"] --> check["moai spec check<br/>form errors named"]
    check --> intv["Interview<br/>the choices, asked and answered"]
    intv --> appr["Approved at the digest<br/>the user picks, in session"]
    appr --> impl["Implement on spec/slug-date<br/>tdd red locks the RED tests"]
    impl --> res["Result<br/>one AC-n met line per criterion"]
```

## Working on it

`moai spec take <SPEC-ID> [--card <card>]` starts the work: it creates or switches to the SPEC's branch and prints the next commands — the commit trailer (an identity line in the commit message), a push and a draft pull request — and runs none of them unless `--push` or `--draft-pr` is given. In the card flow a lane only commits: it never pushes and never opens a pull request, so it leaves both options alone. The only pull request in v4 is the release pull request (see [Review and merge](/workflow/review-and-merge/)). `moai spec list` and `moai spec show <id>` read only — a `verify:` command is read, never run, by these. After the landing, `moai spec close <SPEC-ID> [--card <card> --generation <n>]` completes the SPEC: only an approved SPEC whose work is reachable from the base and whose Result passes `--closure` gets status `completed`. The Result carries one line per criterion — `- AC-<n>: met — <evidence>` — and a criterion whose verify command did not run is `not_run`, never met.

## The TDD lock

`moai tdd` records the TDD cycle that locks the RED tests during GREEN. `moai tdd red --check <command> …` records the head commit as the RED of a new cycle: the commit carries the trailer `Moai-Phase: red`, changes a test path, and every `--check` line runs at that head and must fail with assertion failures only (a build failure, a network failure or an empty selection is not RED). From that moment — while the cycle is in GREEN or REFACTOR — the tool-preflight hook refuses writes to the tests the RED commit changed and to new test files. `moai tdd green` replays every recorded RED check at the current head; all must pass before the cycle moves on. `moai tdd reopen --reason <why>` ends the lock when a locked test really has to change, `moai tdd done` ends the cycle, and `moai tdd status` shows phase, record and log.

## Admitting a plan

`moai plan-admit <project>` admits an approved plan to a run: it reads a typed request on standard input and the project's `HEAD` commit, and recomputes whether the work may start — `ready`, `stale` (something it was approved or pinned against changed) or `blocked` (something it needs is missing). It writes nothing; the decision is recomputed from its inputs every time.

## Where to go next

[Cards](/workflow/cards/) carries the SPEC's acceptance criteria into the ledger, and [Review and merge](/workflow/review-and-merge/) is where an approved, implemented SPEC is judged against them.
