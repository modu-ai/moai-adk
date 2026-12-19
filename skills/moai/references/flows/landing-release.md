# Landing and release

When to read: when you, as the lander, land an audited head, open or merge a release pull request, record an external effect or write the integration check result. A lane's part is in the SYNC workflow, not here.

## Base and `needs_rebase`

The base depends on the flow. In NeXT-Flow the integration branch is the local branch of `work_flow.integration_branch`: a lane fetches nothing, never chases its tip and never merges a moved tip (`flows/next-flow`). The lander deals with a moved tip once, at landing. The fetch below is for a release pull request, whose base is the remote integration branch.

Fetch the integration branch (`<integration>`: the target saved at first setup) and test whether the candidate contains its tip: `git fetch origin <integration>` then `git merge-base --is-ancestor "$(git rev-parse origin/<integration>)" <candidate_sha>`. Exit 0: up to date. Exit 1: `needs_rebase`; merge the base into the candidate branch (never rebase a published branch), resolve conflicts keeping both sides' intent, and treat the result as a new candidate. Any other exit is an error, not a result. A PASS measured on an earlier tree is never copied to the new one.

## States

`ready → reconciling → document_proposed → authorized → publishing → confirmed → closed`. A run stops in `needs_rebase` (the candidate does not contain the latest base), `needs_amendment` (the SPEC itself must change), `conflict`, `blocked` (a gate, permission or independent verdict is missing) or `publish_unknown` (an external write ended without a confirmed result). A stop state is reported as it is; it is never rounded up to a pass.

## Effects, one permission each

Push, the release pull request's creation, Issue comment, merge and release are separate effects. Each has its own permission check and operation ID, and approving one never approves another. Repository settings, branch protection and rulesets are admin effects and stay with the user; the lander never changes them or approves a deployment by itself.

When a release or release candidate is prepared, run `internal/versioning` `## At every release` before asking for the release effect.

Record each external effect with a stable operation marker and an outbox. Before the send run `moai effect-intend --task <task> --epoch <epoch> --operation <operation> --project-id <repository id> --local-id <local id> --attempt <n> --kind <kind> <project>` with the payload JSON on stdin; after the response run `moai effect-confirm --task <task> --operation-id <operation id> --observed-state <state> <project>` (`uncertain` marks an interrupted write). The marker's project slot is the repository id (`gh api repos/<owner>/<repo> --jq .id`), never the repository name, which a rename or transfer changes.

The effects stay with the lander's own session: a base agent writes files and reports, and never sends anything. The work ledger is the project's card ledger, read and written with `moai card` as the AGENT workflow does; Issues are not the work ledger. Without the `moai` command there is no card ledger: the ledger is reported as unavailable (`blocked`) instead of falling back to another store.

## Landing

A card lands as the flow reference says (`flows/next-flow`). A lane only commits, on its own branch in its own worktree, and adds its ready note with its head and the base its checks ran on; it pushes nothing, opens no release pull request and merges no moved tip. A background session never pushes and never opens a release pull request either. Only after a passing verdict is recorded on the card (the audit contract, its section "Who records the verdict") does the lander land the head, once, with `moai card land <card> --head <40 hex> --by leader`, which moves the integration branch and closes the card in the same call. When the tip moved after the lane's base, the lander merges the head onto the tip once in a worktree of its own and lands that merge. Builds for local testing and installation are made from the integration branch tip; a broken tip is repaired with a revert commit, landed the same way.

The leader runs `moai card land-queue` every round; tier 0·1 heads land on the check result without a review and tier 2 heads on an independent PASS, and `card review` assigns a reviewer only to a head that cannot land on its check result (it states no tier 0·1, or its paths reach tier 2). `moai card land-queue` (the leader only) picks the cards in `review` that qualify, lands them 2 to 8 at a time through `moai card land-batch` and lists the rest with the reason; `--preflight` writes nothing, and a lone qualifying head waits for a partner. The wide check of a landing runs on GitHub (SPEC-20261212-land-gate-ci): `card land-batch` and `card land-queue` push the join to `candidate/land-<join12>-on-<tip12>`, the run of `land-gate.yml` checks it on Linux (`check affected <tip>..<join>`) and Windows, both green lands the heads and a red run feeds its failing tests to the triage that names the head. When the gate is the GitHub one and the red set holds two or more heads, `card land-batch` bisects the set on GitHub first — both half joins pushed at once as `candidate/land-<join12>-on-<tip12>` branches before either run is waited for, one red half narrows the set, and a single-head culprit is dropped while the rest re-joins in the same batch run — and the local suspect-and-triage path stays as the fallback when the bisect names no culprit, both halves end red, or a half gives no decided answer. When Actions cannot answer (no GitHub origin, no workflow file in the join, no run in 90 s, an unreachable run source, a timeout, a refused push) the command runs the local wide check and names the reason in its answer; the pushed branch is deleted when the run ends (`left` names one that could not be deleted). Rehearsal: for a card that changes a release-set path, `moai card ci-check <card> --generation <g> --rehearsal` runs the three-OS check and the release build jobs without publishing; its run id and per-job result go in the READY note, and `UNKNOWN` is no pass. P0 fast path (`work_flow.p0_fast_path: rehearsal`, default `off`): one p0 head only, the rehearsal on the join itself with the current tip, every job `success`, mode `full`; review, verdict, weakened-test scan, SPEC and criteria checks and the compare-and-swap are unchanged. The gate answer of a join comes from `land-gate.yml` or, for one p0 head under `work_flow.p0_fast_path: rehearsal`, from a rehearsal run of that join; both fall back to the local wide check when GitHub gives no answer. `work_flow.land_gate: local` keeps the local check, and a test seam check program never reaches GitHub. A head with no verdict on it lands without a second session's PASS (the answer says `via: receipt`) only when its newest ready note states `audit-tier: 0` or `1`, the tier by code (the higher of that and the floor of its changed paths) is below 2, a worktree at the head holds a passing card-set or full `check affected` summary of it, and the weakened-test scan of its diff reads and finds nothing; a verdict on the head, a FAIL included, is never overridden, and a tier 2 head always needs its PASS.

The tier 2 floor (`gate::TIER2_PREFIXES`, listed in the audit contract) holds only paths of five classes: deletion and move of user files, permissions and secrets, HOME and state writes, release and install, and the gates and review rules that decide the other tiers (`gate::FLOOR_CLASSES` names the class of each entry). A screen file that writes, deletes, moves and spawns nothing stands outside by its exact path (`gate::FLOOR_OUTSIDE`) and is judged by its change; every file added later under a prefix stays on the floor.

## The release pull request

A release pull request is the only pull request, and none goes per card or per lane: only for a real deployment, the lander creates `release/v{head}.{yearweek}.{n}` from the integration branch and opens one release pull request to the remote's default branch (`main`). The push of that branch is the one CI run (the plan, the check set on Linux, macOS and Windows, the release build on the same three, and the aggregate check `ci`); the release pull request itself starts only its two audit checks, no test run, and the independent audit is by a session with no commits in the range.

Whoever opens the release pull request renders the body with `moai pr-body-render` and opens it with `gh pr create --base main --body-file <file>`; the base is always named, so the target never depends on what gh defaults to. The body of the release pull request carries `Refs #<n>` (never `Closes`, `Fixes` or `Resolves`: the ledger is the local cards, not Issues, so closing an Issue is the integration report's job), the exact base and candidate SHAs, the checks with exit codes, the independent review slot, what was not run, and the operation marker `<!-- moai-op pr_create:<repository_id>:<task_key>:<epoch> -->` (for example `<!-- moai-op pr_create:123456789:08-A:1 -->`). Check the opened release pull request: `gh pr view <n> --json baseRefName,headRefOid,body` must show `main`, the candidate SHA, and no closing keyword before `#`.

## CI evidence of the release pull request

Query the checks recorded for the exact candidate of the release pull request: `gh api repos/<owner>/<repo>/commits/<candidate_sha>/check-runs --jq '.check_runs[] | {name,status,conclusion,head_sha}'`. The `ci` check of a release comes from the push run of the `release/…` branch and sits on the head SHA of the release pull request, so record that head SHA and the run id. The release pull request starts no test run of its own: when no `ci` check exists on the head (the push run did not start, or the branch was pushed again), the CI field is `not_run`, not a pass. A rehearsal run is evidence of its own commit only: it posts no `ci` check, so the release pull request still needs the `ci` of its `release/…` push. A lane's head has no CI run to cite; a merge-only delta of the release pull request may cite its exact-head CI run only under `internal/check-rules`, section `## Citing a remote run`.

## Independent review of the release pull request

Hand a separate session or subagent the approved SPEC digest, the exact candidate SHA and diff, the check results and the questions to answer. The review goes to `moai-audit` as the AUDIT workflow describes, never to the agent or session that wrote the change. Without a verdict from a separate context the state is `blocked`: no card lands and no release pull request is published. A verdict binds only the SHA it names.

## Release pull request merge

The integration owner, not the author, merges the release pull request. A card is integrated by its landing; this section is for the release pull request alone. Read the verdict's first line and confirm the head of the release pull request equals the audited SHA. The release pull request merges when its current head has a successful `ci`, read from the head's check runs, and a non-author PASS that cites that run, with no conflict; merge it with the audited head as the expected head, so that a newer push is refused. A new push needs its own CI and a delta re-audit. Never merge the tip into it just to follow it: that invalidates the audit and buys nothing.

The release edit passes `--latest` explicitly: every `gh release edit` names it (a title-only edit without the flag still flips which release `/releases/latest` names), and after the edit the procedure reads `/releases/latest` back. Before a merge whose diff reaches the operations site, read the Preview's `/` and `/install.sh` for real (a protected preview is read with a curl against the deployment); when the preview cannot be read, the merge waits instead of proceeding on a `success` badge.

## Record main in the integration branch after the release

When the release pull request has merged, `origin/main` holds a merge commit that the integration branch does not know, so the next release pull request would start from a main it never saw. The registered leader runs one command per release:

`moai card release-finish --head <40 hex of the release head> --by leader`

It fetches `main` from `origin`, requires that commit to be a two-parent merge whose second parent is the given head and whose tree equals the head's tree, records it in the integration branch as a merge that keeps the integration tree (one compare-and-swap), makes local `main` the same commit (created, or fast-forwarded), and copies the integration branch to the remote when the profile turns the remote copy on. The record merge changes no file, so it runs no check and takes no second review. The command never pushes `main`, and local `main` is never made or moved by hand: the protection hook refuses that.

A refusal leaves both local branches where they were. What to do:

- The caller is not the live registered leader, `--head` is not a full commit id, or the integration branch is missing or is `main`: call it from the leader session of a NeXT-Flow project with the full head.
- `origin` cannot be read or the fetch fails: restore the access and call again.
- `main` is not a two-parent merge of that head (a squash merge, or `main` moved past the release), or its tree differs from the head's tree: stop and report what the answer names. Content that only `main` holds comes in as a card's work; never record it by hand.
- The release head is not inside the integration tip: land the release branch's own commits first, then call again.
- The merge of the tip and `main` would change a file: stop and report the paths.
- The integration branch moved or is drifted, its worktree cannot follow, it has a case variant, or the protection record cannot be read: clear that cause and call again.
- Local `main` is a symbolic ref, has a case variant, holds a commit `origin/main` lacks, or is checked out in a worktree: report it, or switch that worktree to its own branch, then call again.

The same call finishes what an earlier one left: an interrupted run, a ledger row that was not written after the move, or a local `main` that changed while the command ran.

## Reconcile, then report

Read every external result back (the state and head of the release pull request, comment text, merge commit) before announcing it. After a timeout, do not repeat the write: run `moai effects-reconcile --task <task> <project>`, which looks the operation marker up and moves the uncertain effect to confirmed or not_performed without ever re-creating it; only a not_performed effect may be attempted again, as a new intent. An external write whose result was not read back is reconciled this way, never repeated. Report successes, failures, `not_run`, `blocked`, the remaining work and artifact retention.

## Integration check result fields

The check result is produced by this procedure with `git` and `moai card`, not by a dedicated command, and it is carried in a note on the card rather than in a file; every field that was not measured is written as `not_run`. Per-file apply receipts are a different record and stay under the project state directory's `receipts` folder.

One JSON object, `schema_version` 1: `task_id`, `attempt`, `base_sha`, `candidate_sha`, `merge_base`, `spec_digest` (or `null` with "unapproved draft"), `audit_verdict_ref`, `local_checks[]` (`argv`, `exit_code`, `started`, `ended`), `ci_checks[]` (`name`, `head_sha`, `merge_sha`, `status`, `conclusion`, or `not_run`), `effects[]` (`kind`, `operation_id`, `status`), `status` (one of the states above). Generating it twice from the same inputs gives the same bytes and repeats no effect.
