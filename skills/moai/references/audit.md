# Audit contract

When to read: before you audit a change. The review steps are in `workflows/audit.md`, section "Review steps".

## What the auditor receives

- The exact head (40 hex) and base the lane's checks ran on, as its ready note names them.
- The card, the SPEC it names with its criteria, and the write scope.
- The lane's check result, if any.
- The review instructions from the base commit only (`REVIEW.md`, its `@` includes, its subdirectory files), with the instruction files as context: a change cannot weaken its own rules.
- An instruction to stay read-only.

## Review order

Read in this order — the card's acceptance criteria, the SPEC, the diff `<base>..<head>`, the check summary line — and write the findings (class, file, line) before you read the ready note's `met:` explanations and the author's narrative (the dispatch carries none). The verdict evidence states the findings came first and counts the defects found. A change on a security path also gets the five questions of `workflows/audit.md`, Security sweep.

## What the auditor returns

- The first line `RESULT audit <ok|blocked|not_run> <head 40 hex>`.
- Every command it ran with its exit code, every check it skipped with the reason.
- Its findings, blocking first, each with the file and line in the head, the evidence and whether it blocks; `moai review-check` refuses a set that lacks any.
- A clean `git status` in its worktree.

The auditor never writes the verdict, never fixes what it finds and never commits.

## Who records the verdict

The auditing session records the verdict itself with `moai card verdict <card> --head <40 hex> --base <40 hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`, plus, for a PASS above tier 0, the check result (`--receipt-head <head>`, one `--receipt-step NAME=EXIT` per step). `moai card land` refuses a head with no independent PASS (`no_pass`) in every mode, tier 0 included, save below tier 2 on its receipt. A PASS is independent when its session wrote no commit of the head and held no reservation (`self_verdict`); above tier 0 it also comes from another session than the lander (`lander_review`) and cites a check result whose every step exited 0 (`receipt_missing`).

Record every criterion left open with `--open <n>`; a held head lands as a slice until that reviewer's newer PASS of that head, or of one containing it (`card finish`, `done`), omits it.

The leader never records a verdict for an auditor.

The base is the base the lane's ready note names when the head is the lane's own head, and the tip the head will land on for a merge that joins the tip: `card verdict` accepts only a base that is an ancestor of the head, and an older base puts other cards' commits into the authors' range; a verdict never names a head nobody audited.

The auditing session then adds one `moai card note`. Its first line is the verdict line, `AUDIT <card> (<one-line scope>) head <40-hex> base <40-hex> — verdict: PASS|FAIL`: lowercase hex, the em dash `—` spaced, nothing after the verdict word; any other first line that starts with `AUDIT ` is an unreadable verdict, not a pass. A `tier <N>` in its scope is read. The next line names the auditing session as `Moai-Session: <value>`, the value `moai trailers --spec <SPEC id>` prints (`internal/commit-trailers`). For example:

```text
AUDIT C-12 (repo-scans 4/4, tier 1) head 997af563452bfb36f2ce722a66e9068dae191568 base 9c8a8c51c9c059be389deeaebb19a3e45709b273 — verdict: PASS
Moai-Session: <session id>:<worktree key>
```

The author of a change never audits it. Whoever wrote or repaired it hands it to a separate context (`chains/index.md`); a session that committed between base and head is its author.

## What blocks

A verdict is FAIL for four things only: behaviour that differs from the card's acceptance criteria, data loss, a security problem, and a weakened gate. Every other finding — missing test evidence, SPEC or document mismatch, wording, comments, language — is a non-blocking line, and the verdict is PASS. Each finding carries its class: `behaviour`, `data-loss`, `security`, `gate` or `non-blocking`. A second FAIL of one card goes to the leader, not to a re-audit.

## Audit tiers

Four lines say who audits what; the audit agent, the RUN workflow and the brief carry them word for word:

- docs-only (tier 0): only documents or SPEC text change; the auditor records a PASS without a check result, and nothing is built.
- test-only (tier 0, tier 1 when a tool changes): only tests or test tools change; the auditor gives it a light audit: it reads the change and the lane's check result and runs nothing.
- code (tier 1): product code or skill text changes; a session that wrote none of it gives a light audit: it cites the lane's check result instead of running the head again and runs no mutant.
- high-risk (tier 2): a changed path starts with a prefix of the floor list below; a session that wrote none of it gives the full audit: the code steps plus the boundary, security and data-loss checks of this contract, with the lane's guard-mutant lines read and at most two named test modules run.

The tier a ready note states never goes below the floor of its changed paths (`src/gate.rs` `tier_of`); the highest wins. A changed path that starts with one of these prefixes sets the floor to tier 2: `src/gate`, `src/test_weakening`, `src/ops/gate`, `src/flow.rs`, `src/card/land`, `src/card/guard`, `src/card/ready_receipt`, `src/card/submit`, `src/card/verdict`, `src/card/roles`, `src/card/auditor_candidates`, `src/card/work`, `src/card/dispatch`, `src/card/finish`, `src/card/drift`, `src/card/spec_link`, `src/card/ci_check`, `src/card/early_reclaim`, `src/card/adopt`, `src/card/repair`, `src/card/remote_copy`, `src/card/cleanup`, `src/card/follow`, `src/card/rescue`, `src/card/review_brief`, `src/ledger/`, `src/ops/card.rs`, `src/scope.rs`, `src/landcore`, `src/check_guard`, `src/hook`, `src/ops/hook`, `src/go_hooks`, `src/ops/go_hooks`, `.github/`, `install`, `scripts/install`, `src/install`, `src/agent_install`, `src/update`, `src/self_update`, `src/home`, `src/ops/home`, `src/ops/agents_home`, `src/migrat`, `src/go_state`, `src/go_settings`, `src/ops/go_settings`, `src/state_root`, `src/secret`, `src/vault`, `src/keys`, `src/key_vault`, `src/redact`, `src/forge/audit_status`, `src/forge/transport`, `src/worktree_include`, `src/audit_gate.rs`, `src/review_names`, `.worktreeinclude`, `.claude/`, the retired second host's dot folder, `REVIEW.md`, `agents/audit.md`, `skills/moai/workflows/audit.md`, `CLAUDE.md` and the older `AGENTS.md`; and the repository's own check tools. This is the list the tier code reads. Growing the scan registry (a rule file, test name, `--test` option or scan added; `gate::registry_only_grew`) does not set the floor; any other change of it, or an unreadable text, is tier 2. `moai check affected --card` reads the same rule.

## Rules for every audit

1. Review one exact head against one exact base.
2. Which checks the auditor runs, and when a remote run may be cited, follow `internal/check-rules`; the verdict names the run's id, head and conclusion.
3. A re-audit checks only the listed repairs and classifies anything new by the four kinds.
4. A Critical or High security finding blocks; only an exception the user approved — finding, severity, reason, scope, approver, expiry — lowers one; a missing or stale scan is unverified, never a pass.
5. Scratch: one folder per audit, named for it; never touch another audit's folder.
6. Read another head from your own worktree by object id (`git show`, `git diff`, `git merge-tree`); never `cd` or `git -C` into a worktree that is not your own.

## Side rules

- A local code review of `<base>..<head>` is allowed evidence, never with its `--fix` or `--comment` option, and never replaces the steps or the verdict.
- A re-audit goes to the first auditor unless the lander hands it on by a card note.
- A lane's tree-bound check result may be cited: the one its ready note quotes, made on the audited head's tree.
- No forked session and no advisor session audits.
- A finding that does not name both a file and a line in the head counts as no finding: it neither blocks nor passes.
