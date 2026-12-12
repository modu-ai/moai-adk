---
id: SPEC-20261212-land-gate-ci
title: "landing joins are gated by the full check on GitHub Linux and Windows"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(C-1011 SPEC 승인, 2026-12-12 10:26 KST; 리더 USER-DECISION 노트 14706, 결정 로그 247행)", digest: "sha256:7d5c9b9f16c1f551cb46a35175fdc18ec1ab50f86123f62c2daf0923c8b74e64"}
---

# landing joins are gated by the full check on GitHub Linux and Windows

## Intent

`card land-batch` and `card land-queue` run the wide check of a join one at a time in a private worktree on the leader's Mac: 30 to 60 minutes a batch, and 2 to 3 hours when it fails and the failing head has to be found (the batches 110, 111 and 115 of 2026-12-11 spent 478 minutes for 7 landings). The same checks run on GitHub in 21 minutes (Linux) and 26 minutes (Windows), and several joins can run at once. The landing pushes the join to a candidate branch, reads the Linux and Windows results of the full check set, and lands only on green; a red result names the failing tests and the existing triage turns them into the head to drop. When GitHub does not answer, the landing runs today's local wide check. macOS is no gate (72 minutes on CI): the lane's local check and the release measurement cover it.

## Docs

The leader's landing flow says one new order: submit, candidate run on Linux and Windows, land on green, local check only when the run cannot answer. `CLAUDE.md` Flow 7 and 8 and Verify, and the landing flow document (`skills/moai/references/flows/next-flow.md`), carry it. One setting is new: `work_flow.land_gate` in `.moai/project.yaml`, `actions` (default) or `local`.

## Non-goals

- macOS is not part of the gate; its check stays the lane's local check and the release measurement.
- The release workflow, its `ci` aggregate and the pull-request gates do not change.
- The triage rules of a failed check (the head from the failing tests' files, the probes, the halving) stay as they are; only where their input comes from changes.
- Running several gate runs of one batch at the same time (a halved set) is a later step; a halved set runs its next gate after the first ends.
- No branch protection, ruleset or required status changes.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a batch or a single landing has a join to check and `work_flow.land_gate` is `actions`, the landing shall push the join to the branch `candidate/land-<join12>-on-<tip12>` and wait for the workflow run of that head.
- REQ-2 (REQ-1): IF the push is refused, origin is no github.com remote, the join tree has no `land-gate.yml`, no run appears within 90 seconds, the run source cannot be reached, a run ends without a usable result, or the wait passes its timeout, THEN the landing shall run the local wide check on the join as before and name the reason in its answer and its log.
- REQ-3: When the run of a join ends with Linux and Windows both green, the landing shall take the join check as PASS and land the heads by the existing compare-and-swap. · failure: none — a red or missing result is REQ-5 and REQ-2
- REQ-4: When the Linux job of the run ends green, the landing shall read its summary line as the check receipt of the join, counting the scans of the merge tree as covered only when the line passes `receipt_covers`. · failure: none — a line that fails `receipt_covers` leaves the scans uncovered, as for any receipt
- REQ-5: When the run of a join ends with a red target, the landing shall read the failing tests from the run's `land-gate-failed-tests` artifact and give them to the existing triage in place of the failing tests of a local log.
- REQ-6 (REQ-5): IF the artifact is absent or names no test, THEN the landing shall use the rule that holds today for a log that names none (the one-head estimate, else halving) and run no local wide check for the failure.
- REQ-7: When a gate run ends, whether green, red or abandoned, the landing shall delete the branch it pushed.
- REQ-8 (REQ-7): IF the branch cannot be deleted, THEN the landing shall name the branch in the `left` field of its answer and in its log.
- REQ-9: When the landing's own full-selection PASS of a join exists, the landing shall record it as the ledger's next full-set record, from the downloaded Linux receipt. · failure: none — a row that cannot be written changes no result
- REQ-10: While a check program of the test seam (`MOAI_TEST_LAND_CHECK`, `MOAI_TEST_LAND_BATCH_CHECK`, `MOAI_TEST_LAND_SYNC_CHECK`) is set, the landing shall run that program and reach no remote.
- REQ-11: The workflow `.github/workflows/land-gate.yml` shall run on `push` to `candidate/land-**` only.
- REQ-12: The workflow shall keep `permissions: contents: read` at the top and on every job, read no secret, never publish, tag or push, set no `concurrency`, pin every `uses` to a full commit SHA and put no `${{ }}` inside a `run:` script.
- REQ-13: The workflow `.github/workflows/candidate.yml` shall not start for a branch under `candidate/land-`.
- REQ-17: The workflow shall run the check of the pushed head on Linux and Windows and no other platform.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4, REQ-9): with a stand-in run source that answers green for both targets, a batch of two heads pushes one `candidate/land-…` branch, lands both heads and records the full-set row, and a green run whose Linux line fails `receipt_covers` lands with the scans left uncovered · verify: `cargo test --locked --offline --test card land_gate`
- AC-2 (REQ-5, REQ-6): with a stand-in that answers red with a failing test of one head's file, the landing drops that head and lands the rest without running the local wide check; with no artifact it takes the halving rule · verify: `cargo test --locked --offline --test card land_gate_red`
- AC-3 (REQ-2): with each of the unanswered cases (no remote, workflow file absent, no run, unreachable, timeout) the landing runs the local wide check and names the reason · verify: `cargo test --locked --offline --test card land_gate_fallback`
- AC-4 (REQ-7, REQ-8): the pushed branch is deleted after a green run, a red run and a fallback, and a branch that cannot be deleted is named · verify: `cargo test --locked --offline --test card land_gate_branch`
- AC-5 (REQ-10): a set test seam reaches no remote and the local program runs · verify: `cargo test --locked --offline --test card land_gate_seam`
- AC-6 (REQ-11, REQ-12, REQ-13, REQ-17): the workflow files keep the pinned rules and the triggers above · verify: `cargo test --locked --offline --test card github_workflow_rules`
- AC-7 (REQ-1, REQ-3, REQ-7): one real gate run of a join on GitHub ends green on Linux and Windows and its branch is gone afterwards · verify: manual: after the landing of this SPEC, the leader's first batch pushes a `candidate/land-…` branch, reads both targets green and the branch list of origin holds none of them.

## Scope

- write: `src/card/land/ci_gate.rs` (new), `src/card/land/batch.rs`, `src/card/land.rs`, `src/card/ci_check.rs`, `src/profile.rs` (shared, through `card line-lease`), `tests/card/card_land_gate_cli.rs` (new), `tests/card/github_workflow_rules.rs`, `.github/workflows/land-gate.yml` (new), `.github/workflows/candidate.yml`, `CLAUDE.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/flows/landing-release.md`, `skills/moai/references/source-manifest.json` (shared, through `card line-lease`), `tests/card/main.rs`, `tests/card/card_land_batch_cli.rs`, `tests/card/release_ci_v4.rs`, `tests/workflow_ci_steps.rs`, `.moai/specs/SPEC-20261212-land-gate-ci/spec.md`
- read-only: `src/card/land/queue.rs`, `src/card/land/check.rs`, `src/card/land/batch/triage.rs`, `src/card/land/runner_row.rs`, `.github/workflows/release.yml`
- forbidden: branch protection and rulesets, the `ci` aggregate and release jobs of `release.yml`, any step that publishes or tags, any macOS gate

## Plan

1. Start after the landing of the sibling card that changes `queue.rs` and `CLAUDE.md` first; join its tip once. Until then only this SPEC and the design are written.
2. Write the tests of AC-1 to AC-5 first against a stand-in run source and see them fail (RED); the stand-in is a `Transport` like the one `ci_check.rs` is tested with.
3. Add `src/card/land/ci_gate.rs`: branch name, push, wait for the run (the polling of `ci_check.rs`, made shared), per-target conclusion, receipt and failed-test download, branch delete. Return one of `Green`, `Red`, `Unanswered` to `Checker::run` in `batch.rs`.
4. Wire `Checker::run`: gate first when `work_flow.land_gate` is `actions` and no test seam is set; on `Unanswered` run today's local wide check.
5. Add `.github/workflows/land-gate.yml` (Linux job: `moai check affected <tip>..<join>` bare; Windows job: `candidate-target.yml` with the failing-test artifact; an aggregate job); exclude `candidate/land-**` in `candidate.yml`; add the optional artifact input to `candidate-target.yml`.
6. Update `CLAUDE.md` Flow 7 and 8 and Verify and the landing flow document; run `check affected --card`.

## Risks

- A join is pushed to a public repository before it lands: the branch is deleted when the run ends and holds only audited heads, but it is visible for the length of the run. The push carries no secret that the audited heads do not already carry; the repository scans run before the audit.
- GitHub Actions can be slow or down: the 90-second startup window and the timeout (default 60 minutes) send the landing to the local check, so a landing never waits longer than today plus the timeout.
- A Windows-only failure of a head that passed on the lane's macOS check: the triage names the head from the failing test, as for a local failure.
- The artifact format of the failing tests is a contract between the workflow and `check::failed_tests`: a test pins the line shape on both sides.
- A runner image or toolchain change turns a green tip red on CI only: the log of the run is kept in the answer and the local check can be forced with `work_flow.land_gate: local`.

## Interview

- Q1: 게이트 검사를 어디서 돌릴까요? → A: 사용자 결정 243(2026-12-12, 리더 채팅): 게이트 검사를 GitHub CI로 옮기고, 로컬 묶음 검사는 오프라인 대체 수단으로 둬요. macOS는 게이트에 넣지 않아요. 결정 246: 이 개편은 v4 배포를 기다리지 않고 지금 구현·랜딩해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The gate is the Linux and Windows run of the full check on a candidate branch; the local wide check is the fallback | decision 243 | set `work_flow.land_gate: local` |
| D-2 | The branch name is `candidate/land-<join12>-on-<tip12>`, under the plain `candidate/**` push the push guard already allows, and `candidate.yml` ignores it | the lanes' card check already uses `candidate/**`; one more prefix needs no guard change | rename the prefix in `ci_gate.rs` and the two workflows |
| D-3 | The Linux job runs `moai check affected <tip>..<join>` bare, so its summary line is a full-selection receipt the landing reads unchanged; the Windows job runs the release's check set (`candidate-target.yml`) | `receipt_covers` accepts only a bare full-selection line, and the release already runs that check set on Windows | run the Linux job through `candidate-target.yml` and give up the scan coverage |
| D-4 | The gate run is a full run, never the delta of SPEC-20261210-land-delta; its PASS is the next full-set record | the runner is free and several runs can overlap, so the delta saves no waiting | read the delta rule again in `Checker::run` |
| D-5 | The failing tests travel as one artifact, `land-gate-failed-tests`, with the `FAIL [..] <binary> <test>` lines `check::failed_tests` reads | the triage reads nextest lines already | read the job log instead |
| D-6 | The default of `work_flow.land_gate` is `actions` | decision 243 and the fallback that keeps a missing run harmless | default `local` |
| D-7 | The gate adds no new check rule and so starts in enforce, with no observe period: it runs the check set that the local wide check and the release already run, and a red run is a red local run | the template asks an observe period only for a check that blocks something new | set `work_flow.land_gate: local` |
