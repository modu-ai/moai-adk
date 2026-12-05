---
title: Checks
description: Pick the checks a change can break, run them, and record what passed.
sidebar:
  order: 5
---

After a change, the question is not "did the full suite pass" but "what can this range break". `moai check affected <base>..<head>` answers it: it picks the tests, the scans, `cargo fmt`, `git diff --check` and `cargo clippy` that the range can break, and runs them under one heavy slot. The result is a receipt — every command with its exit code — that travels with the change.

## check affected

```mermaid
flowchart TD
    range["A change range<br/>base..head"] --> pick["check affected picks<br/>tests, scans, fmt, diff check, clippy"]
    pick --> slot["Run under one<br/>machine-wide slot"]
    slot --> receipt["Receipt<br/>every command and its exit code"]
```

`moai check affected --list <range>` shows the selection without running anything. The `--card` variant, `moai check affected --card <base>..<head>`, is the one a submission carries: its receipt is the check receipt quoted in a card's READY note, each command with its exit code. A run that selected no test is `not_run`, never a pass — `0 passed` proves nothing ran.

## The heavy slot

Heavy commands run in a **machine-wide slot** (a lock that lets at most three heavy jobs run at a time across every session on the machine; a caller's `--max` can lower the count for its own runs), so parallel sessions do not stampede the box: `moai heavy-slot-acquire --name <lane> --max <n> -- <command>` acquires a slot and runs the command inside it, and `moai heavy-slot-status` lists the slots held now.

## Project-declared checks

`moai project-check` runs the commands the project declares — the check list of the project's own profile, not a guess about the project. The checks come from the project's own declarations first (a CI step, a manifest script, a Makefile target, its `CLAUDE.md`), and a configured tool that is missing on the machine is reported `blocked`, never silently skipped.

## Re-checking a run, repo-wide scans

`moai run-verify` re-checks a run's pinned verification: the exact checks a run recorded, run again, instead of trusting the earlier record. `moai repo-scans --refs <tip> HEAD` lists the repo-wide scan tests a merge must run — the scans that read the whole tree, which no single card's range selection would pick up, so the landing side asks for them by name.

## Flaky tests

`moai flake-classify` classifies flaky tests from two CI logs — two runs of the same head. A rerun that turns green is not a fix; it is evidence for the classification. `moai flake-record` records the classified flaky tests on their issues, so the flake is tracked where the test lives.

## Templates and cost

`moai parity-check` compares a template and its generated files: when a generator's output drifts from its template, this names the gap instead of letting it hide. `moai cost-report` sums the cost items of run receipts, so a batch's verification cost is a number read from receipts, not a feeling.

## Where to go next

The receipt this page produces is what a submission carries — [Cards](/workflow/cards/) shows where it is quoted, and [Review and merge](/workflow/review-and-merge/) is the audit that reads it.
