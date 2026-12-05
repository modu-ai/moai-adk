---
title: GitHub
description: GitHub templates, CI workflow files, labels, claims, the merge train and the audit status — GitHub carries releases, CI and the gate; the work ledger stays local.
sidebar:
  order: 1
---

GitHub's job in MoAI is narrow: it carries releases, CI and the release gate. The work itself is not tracked there — the work ledger is the project's local cards (see [Cards](/workflow/cards/)). This repository's own arrangement shows the split: a protected-branch ruleset requires a pull request with status checks before anything merges, and the `moai/audit` status — posted by `forge-audit-status` on an exact commit — records that an audited head passed its gate. A lane works a card from the ledger; GitHub sees the change only at the pull request.

Almost every command on this page is read-only or write-with-a-preview: reads use GET only, and a write either goes out as a plan → apply pair (a **plan** prints the preview and writes nothing; the **apply** writes exactly the previewed set, only with the preview's digest) or is recorded as an intent before it is sent.

## Templates, CI files and labels

- `moai github-plan <PROJECT>` previews the project's GitHub templates from a typed request on standard input (`github_issues` opts in); `moai github-apply` writes the previewed templates with the plan digest.
- `moai project-ci-plan <PROJECT>` previews the CI workflow files MoAI generates: from the answers and the declared checks saved in the project profile, it plans each file and compares it with the file on disk and its recorded baseline — created, merged, unchanged, or a conflict that is kept — and prints the monthly cost estimate and the plan digest. A file an earlier apply wrote that the answers no longer produce is shown as stale, and removed only when its path is in `remove` and it has not changed since. `moai project-ci-apply` writes the preview.
- `moai labels-plan <PROJECT>` previews syncing the project's GitHub labels from `.github/moai/labels.yml`; it reads with GET only and never deletes a label. `moai labels-apply` applies the preview, and `moai labels-check --repo <OWNER/REPO> <PROJECT>` reports the open Issues whose labels break the axis rule the file declares — exactly one `type:*`, exactly one `priority:*`, one or two `area:*`, and nothing unlisted or retired.

## Claims: one Issue, one worker

A **claim** is a task reserved by a session — the GitHub-side twin of a card reservation, so two lanes never work one Issue at a time. The holder posts exactly one claim comment, and every later step verifies against it:

- `moai claim-acquire <PROJECT>` claims a task: it posts exactly one claim comment, behind a same-host journal serialization so a retry cannot post twice, and records the record with a task key.
- `moai claim-verify <PROJECT>` re-verifies claim ownership before a commit or push — as flags (`--issue N --comment ID --lane NAME`) or, with `--hook`, as the host's PreToolUse check, whose refusal exits 2. A commit whose claim cannot be verified does not happen.
- `moai claim-timeout-check` checks the three takeover conditions before another lane may take a claim over by timeout: the holder's lease has expired, the requester's comment naming the claim has gone 1800 s without an answer, and the holder has shown no activity for 7200 s. It prints `met` with each condition's evidence and the handoff line when all three hold; a failed read is `uncertain`; it posts nothing.
- `moai claim-expired <PROJECT>` lists the open claims whose lease has ended, longest-expired first — a listing only: a takeover still needs the timeout check and a handoff line.
- `moai claim-show --task <TASK>` shows the current claim record; `moai claim-release --task <TASK> --epoch <EPOCH>` closes the active claim as cancelled; `moai claim-handoff` is the explicit leader handoff, with a liveness probe and worktree evidence before it closes the claim as `handed_off`; `moai claim-link` points your active claim at the worktree and branch you really work in — path and branch are read from git, never typed — so the hook check guards your commits there.
- `moai audit-claim-stale <PROJECT>` lists audit reservations left on closed pull requests — a final head still carrying a `moai-audit-claim:` line with no verdict line for that head — so a stale reservation is visible instead of silently forgotten.

## The queue and the merge train

`moai queue-free <PROJECT>` lists the open cards a lane may take, read from GitHub with GET only. Every open Issue lands in one bucket — `free`, `expired`, `unjudged`, `reserved`, `claimed`, `held`, `epics`, `blocked` — and `startable_count` counts only the work a lane can start right now, so expired claims and cards whose text says HOLD are listed apart. `moai queue-query <PROJECT>` reads the merge train — the ordered line of heads waiting to land — from the leader's pinned Issue comment.

`moai close-check --repo <OWNER/REPO> <ISSUE>` answers whether an Issue may close: the newest comment whose first line is `CLOSE-TABLE #<n>` must hold a criteria table whose every row is met and followed by evidence, and no open pull request may claim the Issue. The verdicts are `close`, `keep_open`, `no_table`, `already_closed` and `uncertain`; one GraphQL request, nothing written.

## Times and waits

`moai card-times` reads the server times of 1 to 50 cards and their pull requests from the request on standard input: per card the dispatch times, the first claim and the `pr-wait:` lines; per pull request when it opened, became ready, queued and ran CI, was reserved and judged for audit, was repaired and merged. Each stage is `observed` (a server time), `absent` or `unknown` — a span has a length only when both ends are observed, so flow timings stay honest. `moai wait --repo <OWNER/REPO> <KIND>` waits until a condition holds on GitHub — `ci` (every workflow run of a head completed), `comment` (a new comment, optionally with a prefix line) or `pr` (the pull request left the head or closed) — polling with conditional requests, one at a time, and answering `matched: false` on a timeout.

## Pull requests

`moai pr-body-render <PROJECT>` renders the pull request body of a claim: the refs, the exact SHAs, the check receipts and the operation marker, so a PR body is assembled from records instead of retyped. `moai pr-confirm <PROJECT>` records the pull request's acknowledgement — it confirms the `pr_create` intent and moves the claim record to `pr_ready`.

## External writes

A write to GitHub that must not be guessed about is recorded around the send: `moai effect-intend` records the intent — payload digest included — before it is sent; `moai effect-confirm` confirms it once the write returned, or marks it uncertain; `moai effects-reconcile` reconciles the uncertain ones against the remote by their stable marker, reading only, never re-creating. Nothing external goes out unrecorded, and nothing is sent twice to be sure.

## The forge helpers

The **forge** is MoAI's name for the hosted repository side — GitHub here. Four commands work it directly: `moai forge-read <PROJECT>` reads Issues and comments as tasks (GET only; its poll state lives at `<PROJECT>/.moai-cli/forge/poll-state.json`, the earlier generation's folder — see [Files and folders](/reference/files/)); `moai forge-links-probe <PROJECT>` probes whether the sub-issue and dependency APIs answer for one Issue and plans the links — API write intents, or `Parent:`/`Blocked-By:` body lines; `moai forge-report` creates or updates the one report comment of a run on its Issue, with large output going to artifact references instead of the body; and `moai forge-audit-status` posts the `moai/audit` commit status on an exact SHA — the status the release gate requires.

## Where to go next

[Cards](/workflow/cards/) is the local ledger these commands mirror onto Issues, and [Review and merge](/workflow/review-and-merge/) is the audit round whose verdict `forge-audit-status` posts.
