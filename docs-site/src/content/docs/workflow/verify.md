---
title: Checks
description: Run the checks your change can break, not the whole suite, and keep the receipt.
sidebar:
  order: 5
---

After a change, running the whole suite is slow, and "everything passed" answers the wrong question. The question is **what can this range break**. One command picks and runs just that:

```sh
moai check affected <base>..<head>
```

## The receipt

`moai check affected <base>..<head>` picks the tests, the scans, `cargo fmt`, `git diff --check` and `cargo clippy` that the range can break, and runs them under one heavy slot. The answer is the receipt: one summary line with the exit code of every step, ending in `result=PASS` or `result=FAIL`, and it travels with the change. `--list` shows the selection without running anything. The checkout must sit at the head with no modified tracked file, and after a failed step no later step starts unless `--keep-going`.

## The --card variant

`moai check affected --card <base>..<head>` narrows the set to the targets the range changes or names — its summary line says `selection=card` — and a submission carries this run's receipt. The bare command runs the full set, once for a batch of landings, not once per card. A `--lane` run is a narrower subset and is no receipt for a READY note. The summary is written to `summary.txt` under `check-affected-<head12>` in the build folder. A repository with no `Cargo.toml` and no declared checks gets `result=not_run`, never `PASS`, and exits 1.

## The heavy slot

Heavy runs take one of a few machine-wide slots so parallel sessions do not stampede the box. The limits come from `limits.json` in the slot folder: by default 3 slots, 50 GB minimum free disk, and a 3600 s time limit — a run past its time limit is ended with its process group and the wrapper exits 124. A flag can only tighten a limit, never raise it. `moai heavy-slot-acquire --name <lane> -- <command>` waits for a slot and runs the command inside it; `moai heavy-slot-status` lists the slots held now with load and free disk.

## Project-declared checks

`moai project-check` runs the check commands saved in the project's profile, in the declared order. Every step runs even when an earlier one failed, and the answer ends in one summary line, `result=PASS` or `result=FAIL`. A project with no declared checks is refused with an explanation.

## Re-check, repo scans, flaky tests

`moai run-verify` re-runs a run's pinned verification commands and returns a receipt, instead of trusting the earlier record. `moai repo-scans --refs <tip> <head>` lists the repo-wide scan tests a merge must run first — the scans that read the whole tree, which no card's range picks up. `moai flake-classify` classifies flaky tests from two CI logs: failed first and passed later means flaky, failed in both means still failing, absent from the later log is listed too. A rerun that turns green is not a fix. `moai flake-record` comments on the issue that tracks each flaky test or creates `[flake] <test>` when none is open, and takes the operator's permission reference for these writes.

## Templates and cost

`moai parity-check` names the drift between a template and its generated files. `moai cost-report` sums the cost items of run receipts.

## Where to go next

[Cards](/workflow/cards/) is where the receipt is quoted, and [Review and merge](/workflow/review-and-merge/) is the review that reads it.
