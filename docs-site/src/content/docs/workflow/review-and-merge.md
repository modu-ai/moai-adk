---
title: Review and merge
description: The independent review of the exact head, the verdict, the landing, and the release pull request.
sidebar:
  order: 6
---

Nothing lands on a say-so. A change lands only after an independent review of its exact head, and the author never reviews: the reviewer is a session that did not write the change. Author, reviewer and lander of one change are three different sessions. No pull request goes per card or per lane. The only pull request is a release's, at the end of this page.

## The review contract

The reviewer reads the exact submitted head against the base the lane's checks ran on, the card's acceptance criteria, the diff and the lane's check receipt, and stays read-only. `moai review-package` builds that package: the diff, the changed files, and the review instructions (`REVIEW.md` and its includes), read from the base only, so a change cannot weaken the rules it is judged by. `moai review-check` checks a set of findings before they are posted: each needs a severity, a `file:line` in the head, a title, quoted evidence and a confirmed verification.

The **verdict** (the reviewer's recorded judgement on one exact head) is recorded by the reviewer itself, from its own session: `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`. For a pass above tier 0 it also gives the receipt (`--receipt-head` and one `--receipt-step NAME=EXIT` per step). The reviewer is the session id the host sets; no option names another, and the leader never records a verdict for a reviewer. The reviewer then adds one note whose first line is `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL`.

FAIL is for four things only: behaviour that differs from the criteria, data loss, a security problem, or a weakened gate. Every other finding (a stale document, a missing gloss, a style slip) is a non-blocking line, and the verdict is PASS. A second FAIL of one card goes to the leader, not to another review.

A PASS counts as independent when its session wrote no commit of the head and never held a reservation of the card. Above tier 0 it must also come from a session other than the lander and cite a receipt of that head whose every step exited 0. `moai card assign` lets the leader name the reviewer of a card in review.

## Review tiers

The tier is the depth of review the changed paths demand:

- Tier 0, documents only: the reviewer records a PASS without a receipt, and nothing is built. A change to tests only is also tier 0, and tier 1 when a test tool changes; its review reads the change and the receipt and runs nothing.
- Tier 1, code: a session that wrote none of it gives a light review. It cites the lane's receipt instead of running the head again.
- Tier 2, high risk: a changed path under the floor list, such as the gates, hooks, install and update code, HOME and state handling, secrets and keys, `.github/`, `.claude/`, `REVIEW.md` and `CLAUDE.md`. A session that wrote none of it gives the full review, with at most two named test modules run.

The tier a READY note states never goes below the floor of its changed paths. `moai bundle check` judges READY heads before landing and reports, among other things, a head with no PASS verdict that names exactly that head (`audit_missing`). Two commands take and release a review slot, a worktree under `.claude/worktrees/` for a card at a head: `moai audit-prep` switches it to the head and builds once, and `moai audit-done` releases a clean slot.

## READY → verdict → landing

```mermaid
flowchart TD
    ready["READY note<br/>head and base submitted"] --> review["Independent review<br/>by a session that did not write it"]
    review --> verdict["Verdict recorded<br/>moai card verdict, fail for four causes only"]
    verdict --> land["Landing<br/>moai card land, one compare-and-swap"]
    land --> tip["Integration branch<br/>moved once, card closed"]
```

## Landing

The leader lands an audited head once: `moai card land <card> --head <40hex> --by leader`. It moves the project's local integration branch (set in `.moai/project.yaml`, `NeXT` by default) by one compare-and-swap, which means the branch moves only while it still points where the command last read it, and it closes the card in the same call. It refuses a head with no independent PASS of that exact head (`no_pass`). `--preflight` runs every refusal up to the first write and stops, so it moves nothing.

A moved tip is answered once, at landing. The command answers `stale_base` and changes nothing; the lander merges the head onto the tip in a worktree of its own, with the tip as the first parent, and lands that merge. `moai card land-batch C-n=<head> … --by leader` lands two to four audited heads on one wide check run on their join. A head that cannot be joined or fails alone is dropped, and the others still land.

A protection hook (git's `reference-transaction` hook, run as `moai card guard`) refuses every other change of the integration branch, so nobody moves it by hand, by a reset or by a push. Remote checks never block a landing.

## Identity trailers

Every commit carries identity trailers: `Moai-Spec: <SPEC-ID>` when the change has a SPEC, and `Moai-Session: <session>:<worktree key>`. They are never typed by hand: `moai trailers --spec <SPEC-ID>` prints them for the commit being written (`--no-spec` prints the `Moai-Session` line only, for a card with no SPEC), and `moai trailer-check <base>..HEAD` reports commits with missing or malformed trailers before a review is asked for.

## The release pull request

Only a real release reaches GitHub. A person pushes one branch, `release/v{head}.{yearweek}.{n}`, made from the verified local tip; that is the only form of a release branch, and the tag is `moai-adk-v{head}.{yearweek}.{n}`. That one push is the only CI run: the plan, the check set on Linux, macOS and Windows, the release build on the same three, and one aggregate check named `ci`. The release workflow publishes nothing and uploads no release asset; it only keeps the v3-format archives and their `checksums.txt` as workflow artifacts. Pushing the tag and publishing the release are a person's steps. A push to the integration branch runs nothing on GitHub.

One release pull request goes to `v4`. It starts only two checks and no test run:

- `audit-gate` runs `moai audit-gate`, which prints `pass`, `fail` or `missing` from the verdict comments on the pull request. For tier 1 and 2 it needs a PASS on exactly the head, by a reviewer that is not a `Moai-Session:` author of its commits. The `moai/audit` commit status is posted only when `audit-gate` succeeded on the same head and the verdict names a session that wrote none of the pull request's commits. A verdict posted after the run starts no new run: re-run the job.
- `check-guard` keeps a pull request from weakening the checks that judge it: a change to a protected check path passes only when the body declares exactly `audit-tier: 2`.

The `ci` check comes from the push run and sits on the head of the release pull request. When no `ci` check exists on that head, CI is `not_run`, not a pass.

The independent review of the release pull request is by a session that wrote none of its commits; without a verdict from a separate context the state is `blocked`. These commands help it along:

- `moai audit-claim` reserves the review of one pull request head (typed JSON on standard input); it refuses a stale head or an author session.
- `moai audit-verdict-line` prints the verdict first line for the reviewed head, and reads the pull request's head right before printing it.
- `moai release-audit-summary` gathers the verdicts of the cards a release range landed into the one comment `audit-gate` reads. By default it prints and writes nothing; `--post` sends it once, with a permission reference.

The integration owner, not the author, merges the release pull request, only when its current head has a successful `ci` and a PASS from a non-author that cites that run, with no conflict. A newer push needs its own CI and a delta review. Publishing a release needs the user's pick.

## Where to go next

[Cards](/workflow/cards/) holds the ledger side of a submission and a landing, and [Checks](/workflow/verify/) is the receipt a reviewer reads. The GitHub commands are listed on [GitHub](/reference/github/).
