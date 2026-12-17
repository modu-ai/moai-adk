---
title: Review and merge
description: After a READY note — the independent review of the exact head, the verdict, the landing, and the one release pull request.
sidebar:
  order: 6
---

Nothing lands on a say-so. After a lane submits, three things happen, each by a different session than the last:

1. **An independent review of the exact head** — by a session that did not write the change; the author never reviews, and author, reviewer and lander are three different sessions. No pull request per card: the only pull request is a release's (below).
2. **The verdict**, recorded by the reviewer itself with `moai card verdict`.
3. **The landing** — `moai card land <card> --head <40hex> --by leader`, which moves the integration branch once and closes the card.

## The review contract and the verdict

The reviewer reads the exact submitted head against the base the checks ran on, the acceptance criteria, the diff and the lane's check receipt — read-only. `moai review-package` builds that package: the diff, the changed files and the review instructions (`REVIEW.md` and its includes), read from the base only, so a change cannot weaken the rules it is judged by. `moai review-check` checks findings before they are posted: each needs a severity, a `file:line` in the head, a title, quoted evidence and a confirmed verification.

The verdict is recorded from the reviewer's own session: `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`, with `--receipt-head` and one `--receipt-step NAME=EXIT` per step for a pass above tier 0. The reviewer session id is the host's; no option names another, and the leader never records a verdict for a reviewer. The reviewer then adds one note whose first line is `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL`.

FAIL is for four things only: behaviour that differs from the criteria, data loss, a security problem, or a weakened gate. Every other finding is a non-blocking line, and the verdict is PASS. A second FAIL of one card goes to the leader, not to another review. A PASS is independent when its session wrote no commit of the head and never held a reservation of the card; above tier 0 it must also come from a session other than the lander and cite a receipt of that head whose every step exited 0. `moai card assign` lets the leader name the reviewer of a card in review.

## Review tiers

- **Tier 0**: documents only, and a tests-only change is tier 0 too — nothing is built for either; the reviewer records a PASS without a receipt.
- **Tier 1, code**: a session that wrote none of it gives a light review and cites the lane's receipt instead of running the head again.
- **Tier 2, high risk**: a changed path under the floor list — gates, hooks, install and update code, HOME and state handling, secrets and keys, `.github/`, `.claude/`, `REVIEW.md`, `CLAUDE.md` — gets the full review, with at most two named test modules run.

The tier a READY note states never goes below the floor of its changed paths. `moai bundle check` judges READY heads before landing and reports a head with no PASS verdict naming exactly that head (`audit_missing`). `moai audit-prep` takes a review worktree for a card at a head and builds once; `moai audit-done` releases a clean slot.

## Landing

`moai card land <card> --head <40hex> --by leader` moves the project's local integration branch (set in `.moai/project.yaml`, `NeXT` by default) by one compare-and-swap — the branch moves only while it still points where the command last read it — and closes the card in the same call. It refuses a head with no independent PASS of that exact head (`no_pass`). `--preflight` runs every refusal up to the first write and moves nothing.

A moved tip is answered once, at landing: the command answers `stale_base` and changes nothing, and the lander merges the head onto the tip in a worktree of its own, tip as first parent, then lands that merge. `moai card land-batch C-n=<head> … --by leader` lands two to four audited heads on one wide check of their join; a head that cannot join or fails alone is dropped, and the others still land. A protection hook — git's `reference-transaction` hook, run as `moai card guard` — refuses, in `enforce`, the default, every other change of the integration branch, so nobody moves it by hand, by a reset or by a push; a project that shares the branch with other tools can switch on `warn` or `allow` with `moai card guard-mode` ([Guard modes](/setup/host-settings/)). Remote checks never block a landing.

## Identity trailers

Every commit carries identity trailers: `Moai-Spec: <SPEC-ID>` when the change has a SPEC, and `Moai-Session: <session>:<worktree key>`. They are never typed by hand: `moai trailers` prints them (`--no-spec` prints the `Moai-Session` line only), and `moai trailer-check <base>..HEAD` reports commits with missing or malformed trailers before a review is asked for.

## The release pull request

Only a real release reaches GitHub. A person pushes one branch, `release/v{head}.{yearweek}.{n}`, from the verified local tip — the only release branch form, tagged `moai-adk-v{head}.{yearweek}.{n}`. Here `{head}` is the manual generation number (`4` now) and `{yearweek}` the build's two-digit year and ISO week, so an example is `release/v4.2650.0` with tag `moai-adk-v4.2650.0`. That one push is the only CI run: the plan, the check set and the release build on Linux, macOS and Windows, one aggregate check `ci`. It publishes nothing and uploads no release assets; the archives and their checksums stay workflow artifacts.

One release pull request goes to `v4`, and runs only two checks:

- `audit-gate` runs `moai audit-gate` over the pull request's verdict comments: tier 1 and 2 need a PASS on exactly the head, by a reviewer that is no `Moai-Session:` author of its commits. The `moai/audit` commit status posts only when `audit-gate` succeeded on the same head and the verdict names a session that wrote none of the pull request's commits; a verdict posted after the run started needs the job re-run.
- `check-guard` keeps a pull request from weakening the checks that judge it: a change to a protected check path passes only when the body declares exactly `audit-tier: 2`.

When no `ci` check exists on the pull request's head, CI is `not_run`, not a pass. The independent review of the release pull request is by a session that wrote none of its commits — `moai audit-claim`, `moai audit-verdict-line` and `moai release-audit-summary --post` help it along. The integration owner merges it only when its current head has a successful `ci` and a non-author PASS citing that run, with no conflict; a newer push needs its own CI and a delta review. Publishing a release needs the user's pick.

## Where to go next

[Cards](/workflow/cards/) holds the ledger side of a submission and a landing, [Checks](/workflow/verify/) is the receipt a reviewer reads, and the GitHub commands are listed on [GitHub](/reference/github/).
