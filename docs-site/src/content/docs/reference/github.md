---
title: GitHub
description: "What the moai commands do on GitHub: templates, CI workflow files, labels, the release pull request and its audit status, Issue claims. GitHub carries releases, CI and the release gate; the work ledger is local."
sidebar:
  order: 1
---

GitHub's job in MoAI is narrow: it carries releases, CI and the release gate. It is not the work ledger. The work ledger is the project's local card ledger (see [Cards](/workflow/cards/)). A card's body, criteria, notes and reservation are its state, and a lane takes a card with `moai card take`.

In this repository GitHub Actions runs checks for a release, a release rehearsal (`candidate/release-dry-**`), the land gate (`candidate/land-**`) and, with `work_flow.card_check: actions`, a lane's card check (`candidate/**`, with `candidate/os-**` for its extra Windows and macOS run); the card check and land gate branches are deleted when their run ends. For a release, a person pushes one branch, `release/v{head}.{yearweek}.{n}`, made from the verified local tip. One release pull request goes to `main`. It starts two checks, `audit-gate` and `check-guard`, and an independent review by a session that wrote none of its commits ([Review and merge](/workflow/review-and-merge/)). No pull request goes per card or per lane, and a push to the integration branch runs nothing on GitHub. The pull request that the commands on this page work on is that release pull request.

Almost every command on this page is read-only or write-with-a-preview. Reads use GET only. A write either goes out as a plan → apply pair (a **plan** prints the preview and writes nothing; the **apply** writes exactly the previewed set, only with the preview's digest) or is recorded as an intent before it is sent.

## Templates, CI files and labels

These commands write files and labels for a project.

- `moai github-plan <PROJECT>` previews the project's GitHub templates from a typed request on standard input (`github_issues` opts in). `moai github-apply` writes the previewed templates with the plan digest.
- `moai project-ci-plan <PROJECT>` previews the CI workflow files MoAI generates for the project. From the answers and the declared checks saved in the project profile, it plans each file and compares it with the file on disk and its recorded baseline: created, merged, unchanged, or a conflict that is kept. It prints the monthly cost estimate and the plan digest. A file an earlier apply wrote that the answers no longer produce is shown as stale, and removed only when its path is in `remove` and it has not changed since. `moai project-ci-apply` writes the preview.
- `moai labels-plan <PROJECT>` previews syncing the project's GitHub labels from `.github/moai/labels.yml`. It reads with GET only and never deletes a label. `moai labels-apply` applies the preview. `moai labels-check --repo <OWNER/REPO> <PROJECT>` reports the open Issues whose labels break the axis rule the file declares: exactly one `type:*`, exactly one `priority:*`, one or two `area:*`, and nothing unlisted or retired.

## The release pull request and its audit status

- `moai audit-gate` is the decision of the CI job of the same name. It reads the pull request's verdict comments and prints `pass`, `fail` or `missing`. A posted FAIL with no later PASS by the same auditor is `fail` at every tier. At tier 1 and 2, `missing` means there is no PASS on exactly this head by an auditor lane that is not a `Moai-Session:` author. Only members' comments count. With `--pr` it reads the pull request from GitHub (GET only). It posts nothing.
- `moai release-audit-summary <PROJECT>` reads the local git history and the ledger and prints the one comment `audit-gate` reads: one line for each first-parent commit of `base..head`, oldest first, with the verdicts of the cards it closed (`PASS`), the commits a later landing absorbed (`ABS`), and every commit with no passing verdict (`NONE`, `FAIL`). The default run only prints. `--post` sends the comment once, and only with `--pr`, `--repo`, the `plan_digest` of the same run and a `--permission-reference`.
- `moai forge-audit-status` posts the `moai/audit` commit status on an exact SHA. In this repository the `audit-gate` job posts that status itself from the gate's decision: success on pass, failure otherwise.

## Cards and Issues

- `moai card-import-plan --from <FROM> --repo <REPO> <PROJECT>` previews turning the open issues of one host project into cards of the local ledger. It sends only GET requests and writes nothing. `moai card-import-apply` writes them as draft cards, only when the issues the host gives now still have the preview's `plan_digest`. Nothing is reserved, and no issue is closed or changed on the host.
- `moai card-summary-plan --card <CARD> --to <TO> <PROJECT>` shows the exact text a card would post to its issue or pull request, with a `plan_digest`. It reads the local ledger only. `moai card-summary-apply` posts that text once: when a member's comment already carries the card's marker, it posts nothing and answers `already_posted`. It is the only one of these commands that writes to the host.

## Issue claims and the Issue queue

These commands work on GitHub Issues and their comments. They do not reserve work in MoAI's own flow: a card is reserved with `moai card take`.

- `moai claim-acquire <PROJECT>` claims a task with one claim comment on an Issue, and records it. `moai claim-verify <PROJECT>` re-verifies the claim before a commit or push, as flags (`--issue N --comment ID --lane NAME`) or with `--hook` as the host's PreToolUse check, whose refusal exits 2.
- `moai claim-show --task <TASK>` shows the current claim record. `moai claim-release` closes the active claim as cancelled. `moai claim-handoff` is the explicit leader handoff. `moai claim-link` points your claim record at the worktree and branch you work in; path and branch are read from git.
- `moai claim-expired <PROJECT>` lists the open claims whose lease has ended. `moai claim-timeout-check` checks the three conditions that must hold before another lane takes a claim over by timeout, and posts nothing. `moai audit-claim-stale <PROJECT>` lists audit reservations left on closed pull requests.
- `moai queue-free <PROJECT>` lists the open cards a lane may take, read from GitHub with GET only. Every open Issue lands in one bucket: `free`, `expired`, `unjudged`, `reserved`, `claimed`, `held`, `epics` or `blocked`. `moai queue-query <PROJECT>` reads the merge train from the leader's pinned Issue comment.
- `moai close-check --repo <OWNER/REPO> <ISSUE>` answers whether an Issue may close, from the newest `CLOSE-TABLE #<n>` comment: `close`, `keep_open`, `no_table`, `already_closed` or `uncertain`. It writes nothing.

## Times, waits and pull request text

`moai card-times` reads the server times of 1 to 50 cards and their pull requests from the request on standard input. Each stage is `observed` (a server time), `absent` or `unknown`, and a span has a length only when both ends are observed. `moai wait --repo <OWNER/REPO> <KIND>` waits until a condition holds on GitHub: `ci` (every workflow run of a head completed), `comment` (a new comment, optionally with a prefix line) or `pr` (the pull request left the head or closed). It answers `matched: false` on a timeout. `moai pr-body-render <PROJECT>` renders the pull request body of a claim: the refs, the exact SHAs, the check receipts and the operation marker. `moai pr-confirm <PROJECT>` records the pull request's acknowledgement: it confirms the `pr_create` intent and moves the claim record to `pr_ready`.

## External writes

A write to GitHub that must not be guessed about is recorded around the send. `moai effect-intend` records the intent before it is sent. `moai effect-confirm` confirms it once the write returned, or marks it uncertain. `moai effects-reconcile` reconciles the uncertain ones against the remote by their stable marker; it uses GET only and never re-creates a write.

## The forge helpers

The **forge** is MoAI's name for the hosted repository side, GitHub here. `moai forge-read <PROJECT>` reads Issues and comments as tasks (GET only). `moai forge-links-probe <PROJECT>` probes whether the sub-issue and dependency APIs answer for one Issue and plans the links: API write intents, or `Parent:` and `Blocked-By:` body lines. `moai forge-report` creates or updates the one report comment of a run on its Issue; large output goes to artifact references, not the body.
