---
title: SPEC and TDD
description: Whether a change needs a SPEC, the GEARS form it takes, the digest that approves it, and the TDD lock on the RED tests.
sidebar:
  order: 2
---

## Does this change need a SPEC?

A **SPEC** — the design one change implements, written at `.moai/specs/<SPEC-ID>/spec.md` — is for a **tier 2** change only: a path under the audit floor list, or a change that deletes, changes permissions, gates (the checks a change must pass) or HOME. Everything else: the card's body and acceptance criteria are the design, and no SPEC is written. For a tier 2 change, start with `moai spec new <slug> --title <title> --minimal`. One SPEC rides one branch, `spec/<slug>-<yyyymmdd>`, and lands once; larger work splits into several SPECs linked by `parent`.

## The form of a SPEC

`--minimal` writes Intent, Requirements, Acceptance, Scope and Plan; without it the skeleton also carries Non-goals, Risks and Decisions. Headings stay English, the body follows the conversation language. `moai spec check <id>` refuses a broken form and warns above 12 requirements or 400 lines — split the SPEC, don't squeeze it.

- **Requirements**: `- REQ-<n>: [Where …] [While …] [When …] <subject> shall <behavior>` (**GEARS** form). `moai spec check` enforces two rules: exactly one `shall` per REQ, and every `When` REQ carries a failure path — `IF <condition>, THEN <subject> shall …`, or an explicit `· failure: none — <reason>`.

![Anatomy of one GEARS requirement line: three bracket tags, the subject, exactly one shall, and the two failure-path shapes](../../../assets/b-gears-anatomy.png)

*One requirement line, part by part.*

- **Acceptance** (the testable sentences the work is judged by): `- AC-<n> (REQ-…): <result>`, one `verify:` command per criterion. A criterion nobody can check is not written as met.
- **Scope**: `write:` (paths the change may touch), `read-only:` (read but not touch), `forbidden:` (never touch).

## The approval digest

Nothing approves a SPEC but the user's own in-session selection. The approval is recorded in the frontmatter — `approval: {by: user, at: <date>, basis: "<the selection>", digest: "<the digest moai spec show prints>"}` — and the status becomes `approved`. The digest covers the requirements, the acceptance criteria, the `forbidden:` entries and the lines of `## Decisions`: changing any of them raises `revision` and needs a new approval. The plan, risks and result text change without one.

## From take to close

`moai spec take <SPEC-ID> [--card <card>]` creates or switches to the SPEC branch and prints the next commands — commit trailer, push, draft pull request — and runs none of them unless `--push` or `--draft-pr` is given. In the card flow a lane only commits: it never pushes and never opens a pull request (the only pull request in v4 is the release's, see [Review and merge](/workflow/review-and-merge/)). `moai spec list` and `moai spec show <id>` are reads only. After the landing, `moai spec close <SPEC-ID>` completes the SPEC: approved, its work reachable from the base, and the Result passing `moai spec check --closure` — every AC `met` or `withdrawn`; with `--card <card> --generation <n>` it also closes the card through `card done`. The Result carries `- AC-<n>: met — <evidence>`; a criterion whose verify command did not run is `not_run`, never met.

## The TDD lock

`moai tdd red --check <command> …` (up to 8 checks) records the head commit as the RED of a cycle: the commit carries the trailer `Moai-Phase: red`, changes a test path, and every check must fail with assertion failures only — a build, network or empty-selection failure is not RED. While the cycle is in GREEN or REFACTOR, the tool-preflight hook refuses writes to the tests the RED commit changed and to new test files. `moai tdd green` replays every recorded check at the current head; all must pass. `moai tdd reopen --reason <why>` ends the lock when a locked test really has to change, `moai tdd done` ends the cycle, and `moai tdd status` shows phase, record and log.

## Admitting a plan

`moai plan-admit <project>` admits an approved plan to a run: it reads the typed request on standard input (a `request.json`, as in the example `moai plan-admit . < request.json`) and the project's `HEAD` commit, and recomputes whether the work may start — `ready`, `stale` (it was approved or pinned against something that changed) or `blocked` (something it needs is missing). It writes nothing; the decision is recomputed every time.

## Where to go next

[Cards](/workflow/cards/) carries the SPEC's acceptance criteria into the ledger, and [Review and merge](/workflow/review-and-merge/) is where an approved, implemented SPEC is judged against them.
