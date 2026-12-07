---
title: Checks
description: Pick the checks a change can break, run them, and record what passed.
sidebar:
  order: 5
---

After a change, the question is not "did the full suite pass" but "what can this range break". `moai check affected <base>..<head>` answers it: it picks the tests, the scans, `cargo fmt`, `git diff --check` and `cargo clippy` that the range can break, and runs them under one heavy slot. The result is a receipt, one summary line with the exit code of every step, that travels with the change.

## check affected

```mermaid
flowchart TD
    range["A change range<br/>base..head"] --> pick["check affected picks<br/>tests, scans, fmt, diff check, clippy"]
    pick --> slot["Run under one<br/>machine-wide slot"]
    slot --> receipt["Receipt<br/>summary line, exit code of each step, result=PASS or FAIL"]
```

`moai check affected --list <range>` shows the selection without running anything. The checkout must be at the head with no modified tracked file, or nothing runs. After a failed step no later step starts, unless `--keep-going` is given.

Two sets are in use. The `--card` variant, `moai check affected --card <base>..<head>`, is the one a submission carries: it narrows to the targets the range changes or names, and a narrowed run's summary line says `selection=card`. The bare command selects the full set and is run once for a batch of landings, not once per card (`moai card land-batch` runs it on the join of the heads). A `--lane` run is a narrower subset and is no receipt for a READY note.

The summary is written to `summary.txt` under the check folder of the head (`check-affected-<head>` in the build folder). `moai card note` keeps a READY note only when the worktree at that head holds that file with `result=PASS` from a bare or `--card` run. A repository with no `Cargo.toml` and no checks declared in its profile gets `result=not_run`, never `PASS`, and the command exits 1.

## The heavy slot

Heavy commands run in a **machine-wide slot** (a lock that lets at most three heavy jobs run at a time across every session on the machine by default; a caller's `--max` can only lower the count for its own runs), so parallel sessions do not stampede the box. `moai heavy-slot-acquire --name <lane> --max <n> -- <command>` waits for a slot and runs the command inside it, ending it after the time limit (3600 seconds by default), and `moai heavy-slot-status` lists the slots held now with the machine's load and free disk space.

## Project-declared checks

`moai project-check` runs the check commands saved in the project's profile, in the declared order. Every step runs even when an earlier one failed, and the answer ends in one `summary` line and `result=PASS` or `result=FAIL`. A project with no declared checks is refused with an explanation.

## Re-checking a run, repo-wide scans

`moai run-verify` re-checks a run's pinned verification: it runs the approved verification commands again and returns a receipt, instead of trusting the earlier record. `moai repo-scans --refs <tip> <head>` lists the repo-wide scan tests a merge must run first: the scans that read the whole tree, which no single card's range selection would pick up, so the landing side asks for them by name.

## Flaky tests

`moai flake-classify` classifies flaky tests from two CI logs: the log of a failed run and the log of a later run of the same head. It lists the tests that failed first and passed later (flaky), failed in both, or are absent from the later log. A rerun that turns green is not a fix; it is evidence for the classification. `moai flake-record` comments on the open GitHub issue that tracks each flaky test, or creates `[flake] <test>` when none is open, and needs a permission reference.

## Templates and cost

`moai parity-check` compares a template and its generated files: when a generator's output drifts from its template, this names the gap instead of letting it hide. `moai cost-report` sums the cost items of run receipts, so a batch's verification cost is a number read from receipts, not a feeling.

## Where to go next

The receipt this page produces is what a submission carries. [Cards](/workflow/cards/) shows where it is quoted, and [Review and merge](/workflow/review-and-merge/) is the review that reads it.
