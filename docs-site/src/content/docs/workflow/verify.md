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

`moai check affected <base>..<head>` picks what the range can break — in a Rust repository the tests, the scans, `cargo fmt`, `git diff --check` and `cargo clippy` — adds the checks your project declares, and runs them under one heavy slot. The answer is the receipt: one summary line with the exit code of every step, ending in `result=PASS` or `result=FAIL`, and it travels with the change. `--list` shows the selection without running anything. The checkout must sit at the head with no modified tracked file, and after a failed step no later step starts unless `--keep-going`.

### Which checks run

Two things at the top folder of the repository decide it: a `Cargo.toml`, and `checks`, the list of check commands in `.moai/project.yaml`. A profile that is missing or cannot be read, or an empty list, counts as no `checks`.

| At the top folder | What `check affected` runs |
| --- | --- |
| `Cargo.toml` and `checks` | the cargo steps, then your declared checks |
| `Cargo.toml`, no `checks` | the cargo steps |
| `checks`, no `Cargo.toml` | your declared checks and no cargo step, even when `.rs` files are tracked |
| neither, with tracked `.rs` files | the cargo steps |
| none of the above | no code check: `result=not_run`, never `PASS`, exit 1 |

Each declared check is one step, `check:<id>`, in the declared order, and runs on every range, whatever it changes. `git diff --check` and `bash -n` of the changed scripts run in every row. A range that deletes the top `Cargo.toml` still gets the cargo steps. When declared checks run without cargo although the repository holds Rust code (a `.rs` file or a `Cargo.toml` in a subfolder), the summary line says `rust=not_run`; when a top `Cargo.toml` stands beside a profile that cannot be read, it says `declared=unreadable`.

## The --card variant

`moai check affected --card <base>..<head>` narrows the set to the targets the range changes or names, plus the tests the repository's scan list links to the change — to a changed file or to a word an added line carries (`card_links` in `tools/repo_scans.json`, where the repository has one) — its summary line says `selection=card` — and a submission carries this run's receipt. Declared checks are never narrowed: they all run. The bare command runs the full set, once for a batch of landings, not once per card. A `--lane` run is a narrower subset and is no receipt for a READY note. The summary is written to `summary.txt` under `check-affected-<head12>` in the build folder.

A documents-only follow-up in a Rust repository with no declared checks needs no second run. When everything since a head that already passed the card check is a root `README*` or a file under `docs/`, and no test or scan reads it, `moai check affected --card <checked head>..<head>` runs no step and writes a `PASS` line carrying `docs_receipt_of=<checked head>`. Links and protected paths do not count, and anything else runs the check as usual.

## The heavy slot

Heavy runs take one of a few machine-wide slots so parallel sessions do not stampede the box. The limits come from `limits.json` in the slot folder: by default 3 slots, 50 GB minimum free disk, and a 3600 s time limit — a run past its time limit is ended with its process group and the wrapper exits 124. With `"max": "auto"` in that file the slot count follows the machine (the smaller of one slot per 4 logical CPUs and one per 8 GB of memory, from 1 to 8), and unless the file sets `max_load_pct`, new runs are held back while the 1-minute load is above 150% of the CPUs. Windows has one slot and no load rule. A flag can only tighten a limit, never raise it. `moai heavy-slot-acquire --name <lane> -- <command>` waits for a slot and runs the command inside it; `moai heavy-slot-status` lists the slots held now with load and free disk. On macOS the free space is shown twice: what is free now, and that plus what macOS can reclaim. Only the first counts against the limit.

## Project-declared checks

`moai project-check` runs the check commands saved in the project's profile, in the declared order. Every step runs even when an earlier one failed, and the answer ends in one summary line, `result=PASS` or `result=FAIL`. A project with no declared checks is refused with an explanation. `moai check affected` runs the same list as steps of its own (see Which checks run above).

## Re-check, repo scans, flaky tests

`moai run-verify` re-runs a run's pinned verification commands and returns a receipt, instead of trusting the earlier record. `moai repo-scans --refs <tip> <head>` lists the repo-wide scan tests a merge must run first — the scans that read the whole tree, which no card's range picks up. `moai flake-classify` classifies flaky tests from two CI logs: failed first and passed later means flaky, failed in both means still failing, absent from the later log is listed too. A rerun that turns green is not a fix. `moai flake-record` comments on the issue that tracks each flaky test or creates `[flake] <test>` when none is open, and takes the operator's permission reference for these writes.

## Templates and cost

`moai parity-check` names the drift between a template and its generated files. `moai cost-report` sums the cost items of run receipts.

## Where to go next

[Cards](/workflow/cards/) is where the receipt is quoted, and [Review and merge](/workflow/review-and-merge/) is the review that reads it.
