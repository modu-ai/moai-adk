---
title: Review and merge
description: The independent audit, the verdict, and the gates a head passes before it lands.
sidebar:
  order: 6
---

Nothing merges on a say-so. A change lands only after an independent audit — and the author never audits: the auditor is a session that did not write the change. Author, auditor and lander of one change are three different sessions.

## The audit contract

The auditor reads the exact submitted head against the card's acceptance criteria, the diff, and the lane's check receipt. The **verdict** (the auditor's recorded judgement on the revision) is recorded by the auditor itself, from its own session: `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`. FAIL is for four things only: behaviour that differs from the criteria, data loss, a security problem, or a weakened gate. Every other finding — a stale document, a missing gloss, a style slip — is a non-blocking line, and the verdict is PASS. `moai audit-verdict-line` prints the verdict first line for the audited head, so the note on the card starts the same way everywhere.

## Building and reserving the review

`moai review-package` builds the review package for an audit — the bundle the auditor reads; `moai review-check` checks review findings before they are posted. On the pull-request side, `moai audit-claim` reserves the audit of one pull request head, `moai audit-clone-plan` previews an independent audit clone (the plan → apply shape: a preview first, nothing written until it is applied), and `moai audit-slot`, `moai audit-prep` and `moai audit-done` run the audit slot of a card at a head — prepared, built once, released when done.

## The audit gate

`moai audit-gate` decides whether a PR head has the audit its **tier** (the audit depth its changed paths demand — light for small changes, full for paths like permission or HOME files) needs. The `moai/audit` commit status is posted on a head only when the `audit-gate` CI run succeeded on that same head and the verdict names a lane that wrote none of the pull request's commits. Two commands compare instead of re-run: `moai audit-delta` compares a two-parent merge with a replay, and `moai audit-reduce` runs an independent audit of a candidate.

## Release summaries and the self-audit

`moai release-audit-summary` gathers a release range's verdicts into one pull request comment. A release PR's body carries a `## Self-Audit` section — every command with its exit code, every item not run with its reason — and `moai pr-self-audit-check --file BODY.md` checks that section before the PR goes out.

## Identity trailers

Every commit carries identity trailers: `Moai-Spec: <SPEC-ID>` and `Moai-Session: <session>:<worktree key>`. They are never typed by hand: `moai trailers --spec <SPEC-ID>` prints them for the commit being written, and `moai trailer-check <base>..HEAD` reports commits with missing or malformed trailers before an audit is asked for.

## Bundles and the leader merge gate

`moai bundle` assembles the NeXT-Flow bundle from READY heads (the heads a card's READY note submitted). The leader merge gate is a family: `moai gate-check` checks every rule of the gate; `moai gate-merge` merges one pull request when the gate passes; `moai gate-loop` runs one pass of the leader merge loop; `moai gate-schedule-plan` previews a scheduler entry for gate-loop and `moai gate-schedule-apply` writes the previewed entry; `moai gate-ci-superseded` says whether a cancelled CI push run was superseded by a later one; `moai gate-candidate-summary` judges the candidate run from the needs record.

## READY → verdict → landing

```mermaid
flowchart LR
    ready["READY note<br/>head and base submitted"] --> audit["Independent audit<br/>by a session that did not write it"]
    audit --> verdict["Verdict recorded<br/>pass, or fail for four causes only"]
    verdict --> land["Landing<br/>one compare-and-swap"]
    land --> tip["Integration branch NeXT<br/>moved once, card closed"]
```

The landing itself is the [cards](/workflow/cards/) page's last step: `moai card land <card> --head <40hex> --by leader` moves the integration branch by one compare-and-swap (the branch moves only if it still points where the command last saw it) and closes the card in the same call. A moved tip is answered once, at landing — the lander merges the head onto the tip in a worktree of its own and lands that merge.
