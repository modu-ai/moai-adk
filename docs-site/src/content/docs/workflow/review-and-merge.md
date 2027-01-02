---
title: Review and merge
description: After a READY note — the independent review of the exact head, the verdict, the landing, and the one release pull request.
sidebar:
  order: 6
---

Nothing lands on a say-so. After a lane submits a tier 2 change, three things happen, each by a different session than the last (a tier 0 or 1 change can go straight to the third; see Review tiers below):

1. **An independent review of the exact head** — by a session that did not write the change; the author never reviews, and for a change that is reviewed, author, reviewer and lander are three different sessions. No pull request per card: the only pull request is a release's (below).
2. **The verdict**, recorded by the reviewer itself with `moai card verdict`.
3. **The landing** — `moai card land <card> --head <40hex> --by leader`, which moves the integration branch once and closes the card.

## The review contract and the verdict

The reviewer reads the exact submitted head against the base the checks ran on, the acceptance criteria, the diff and the lane's check receipt — read-only. `moai review-package` builds that package: the diff, the changed files and the review instructions (`REVIEW.md` and its includes), read from the base only, so a change cannot weaken the rules it is judged by. `moai review-check` checks findings before they are posted: each needs a severity, a `file:line` in the head, a title, quoted evidence and a confirmed verification.

The verdict is recorded from the reviewer's own session: `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`, with `--receipt-head` and one `--receipt-step NAME=EXIT` per step for a pass above tier 0. The reviewer session id is the host's; no option names another, and the leader never records a verdict for a reviewer. The reviewer then adds one note whose first line is `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL`.

FAIL is for four things only: behaviour that differs from the criteria, data loss, a security problem, or a weakened gate. Every other finding (missing test evidence, SPEC or document mismatch, wording, comments, language) is a non-blocking line, and the verdict is PASS. A second FAIL of one card goes to the leader, not to another review. A PASS is independent when its session wrote no commit of the head and never held a reservation of the card; above tier 0 it must also come from a session other than the lander and cite a receipt of that head whose every step exited 0. `moai card assign` lets the leader name the reviewer of a card in review.

## Review tiers

Only tier 2 has to be reviewed to land: a tier 0 or 1 head lands on its passing card check and a clean weakened-test scan. When such a head is reviewed anyway, or is held for a review, this is how deep it goes:

- **Tier 0**: documents only, and a tests-only change is tier 0 too — nothing is built for either; the reviewer records a PASS without a receipt.
- **Tier 1, code**: a session that wrote none of it gives a light review and cites the lane's receipt instead of running the head again.
- **Tier 2, high risk**: a changed path under the floor list — gates, hooks, install and update code, HOME and state handling, secrets and keys, `.github/`, `.claude/`, `REVIEW.md`, `CLAUDE.md` — gets the full review, with at most two named test modules run.

The tier a READY note states never goes below the floor of its changed paths. `moai bundle check` judges READY heads before landing and reports a head with no PASS verdict naming exactly that head (`audit_missing`). `moai audit-prep` takes a review worktree for a card at a head and builds once; `moai audit-done` releases a clean slot.

When only one session is working and no leader is registered, that session can hand the review of a tier 0 or 1 card to a member of its agent team: `moai card review-brief <card>` prints the member's instruction and the values to start it with, and the member records the verdict under its own session. It needs Claude Code's agent teams turned on (`CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`, which `moai` never sets for you). A tier 2 card is refused: start a leader and a reviewer lane for it.

## Landing

`moai card land <card> --head <40hex> --by leader` moves the project's local integration branch (set in `.moai/project.yaml`, `NeXT` by default) by one compare-and-swap — the branch moves only while it still points where the command last read it — and closes the card in the same call. A tier 2 head needs an independent PASS of that exact head; a tier 0 or 1 head that has no verdict lands on its own passing card check and a clean weakened-test scan. Otherwise the landing is refused (`no_pass`, `receipt_missing` or `weakened_test`). `--preflight` runs every refusal up to the first write and moves nothing.

A moved tip is answered once, at landing: the command answers `stale_base` and changes nothing. `moai card land-queue` joins a head that merges cleanly onto the tip itself, tip as first parent. When the join conflicts (`needs_resolution`), the leader enters no worktree: the integration lane, the lane it names for this, resolves it in a worktree of its own and answers the tree id, the leader runs `moai card rejoin <card> --head <40hex> --by leader --resolve-tree <tree>`, and the join lands after the reviewer's verdict on it. `moai card land-batch C-n=<head> … --by leader` lands 2 to 8 qualifying heads on one check of their join; a head that cannot join or fails alone is dropped, and the others still land. `moai card land-queue --by leader` does the picking for you: it takes the cards in review whose head qualifies, groups them 2 to 8 at a time and lands each group as such a batch. A single qualifying head waits for a partner. `--preflight` only judges and removes nothing. A run without `--preflight` that lands nothing also retries pending worktree clean-ups, and every answer's `cleanup` block lists the worktrees that are still there after a clean-up, with their reasons. A protection hook — git's `reference-transaction` hook, run as `moai card guard` — refuses, in `enforce`, the default, every other change of the integration branch, so nobody moves it by hand, by a reset or by a push; a project that shares the branch with other tools can switch on `warn` or `allow` with `moai card guard-mode` ([Guard modes](/setup/host-settings/)).

Before the branch moves, the landing checks what it is about to add; a batch runs only what the heads' own card checks do not already cover, which can be nothing — except the [checks a project declares](/workflow/verify/): a batch runs those on the joined commit before any head lands, whatever the card checks covered. When the project's `origin` is on github.com and it has `.github/workflows/land-gate.yml`, that check runs on GitHub: `moai` pushes the commit to be landed to `candidate/land-<join12>-on-<tip12>`, the workflow checks it on Linux and Windows, and the branch is deleted when the run ends. A red run stops the landing (a batch drops the failing head and lands the rest). `moai` does not generate that workflow file: without it, without a github.com `origin`, or when GitHub gives no answer, the check runs on your machine instead. `work_flow.land_gate: local` keeps it there.

## Identity trailers

Every commit carries identity trailers: `Moai-Spec: <SPEC-ID>` when the change has a SPEC, and `Moai-Session: <session>:<worktree key>`. They are never typed by hand: `moai trailers` prints them (`--no-spec` prints the `Moai-Session` line only), and `moai trailer-check <base>..HEAD` reports commits with missing or malformed trailers before a review is asked for.

A sync from another branch brings in commits you cannot rewrite. List that branch in `work_flow.sync_sources` in `.moai/project.yaml`, and the commits reachable from its tip are reported without failing the check. This covers only a missing or malformed `Moai-Spec`, `Moai-Session` or `Moai-Verified` trailer and an unread trailer line; a broken trailer paragraph and a card number in a commit message are judged as before. The report keeps each such finding and marks it with `synced_from` and the branch name, and when `check affected` leaves any out of its failures, its summary line says how many commits, as `from_sync=<branch>:<n>`. The list is read from the project profile as the left commit of the `<base>..<head>` range holds it, so editing the profile inside the range or in the working copy changes nothing. `origin`'s copy of a listed branch wins over the local branch, so while `origin` has that branch, commits you have not pushed there are judged as usual and still fail on such a finding. A CI runner has only pushed branches, so the source branch must be pushed to `origin`.

## The release pull request

Until a release, work stays on your machine apart from the `candidate/**` branches of the land gate and the card check, which are pushed only to be checked and are deleted when the run ends. For a release, a person pushes one branch, `release/v{head}.{yearweek}.{n}`, from the verified local tip — the only release branch form, tagged `moai-adk-v{head}.{yearweek}.{n}`. Here `{head}` is the manual generation number (`4` now) and `{yearweek}` the build's two-digit year and ISO week, so an example is `release/v4.2650.0` with tag `moai-adk-v4.2650.0`. That one push runs the release checks: the plan, the check set and the release build on Linux, macOS and Windows, and one aggregate check `ci`. It publishes nothing and uploads no release assets; the archives and their checksums stay workflow artifacts.

One release pull request goes to `main`, and runs only two checks:

- `audit-gate` runs `moai audit-gate` over the pull request's verdict comments: tier 1 and 2 need a PASS on exactly the head, by a reviewer that is no `Moai-Session:` author of its commits. The `moai/audit` commit status posts only when `audit-gate` succeeded on the same head and the verdict names a session that wrote none of the pull request's commits; a verdict posted after the run started needs the job re-run.
- `check-guard` keeps a pull request from weakening the checks that judge it: a change to a protected check path passes only when the body declares exactly `audit-tier: 2`.

When no `ci` check exists on the pull request's head, CI is `not_run`, not a pass. The independent review of the release pull request is by a session that wrote none of its commits — `moai audit-claim`, `moai audit-verdict-line` and `moai release-audit-summary --post` help it along. The integration owner merges it only when its current head has a successful `ci` and a non-author PASS citing that run, with no conflict; a newer push needs its own CI and a delta review. Publishing a release needs the user's pick.

## Where to go next

[Cards](/workflow/cards/) holds the ledger side of a submission and a landing, [Checks](/workflow/verify/) is the receipt a reviewer reads, and the GitHub commands are listed on [GitHub](/reference/github/).
