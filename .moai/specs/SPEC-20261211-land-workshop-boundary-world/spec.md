---
id: SPEC-20261211-land-workshop-boundary-world
title: "land-batch check children name a world folder outside the system temp"
status: approved
revision: 1
created: 2026-12-11
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(C-1003 SPEC 승인, 2026-12-12 06:56 KST; 리더 USER-DECISION 노트 14670, 결정 로그 240행)", digest: "sha256:d59fd598c04e9f0ae9b671c5a9fa1b4306568bc12085c61dd6fe2351fa9c3f0d"}
---

# land-batch check children name a world folder outside the system temp

## Intent

The private worktree of a landing check stands in a folder under the system temp (SPEC-20261210-land-join-private-worktree REQ-1), and `tests/hook_bash_boundary_cli.rs` refuses to build its fixture world when its checkout lies under a temporary root unless `MOAI_BOUNDARY_TEST_WORLD` names a folder outside every temporary root, so a wide landing check that selects it fails on every machine (the join check of 2026-12-11 failed for this). The checker names such a folder for its check, and the worktree stays where it is, so the reason for its place and the folder removal are not touched.

## Docs

none: a landing check no longer fails for the place of its private worktree; nothing the reader types changes.

## Non-goals

- The place of the private worktree, its placement, its move and its removal stay as they are.
- No test file of the boundary suite changes, and no other variable is set.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the checker runs a landing check, the checker shall give the check the variable `MOAI_BOUNDARY_TEST_WORLD` with the folder `<project>/target/land-boundary-world`, a folder of the primary checkout and not of the system temp.
- REQ-2 (REQ-1): IF the environment of the checker already names `MOAI_BOUNDARY_TEST_WORLD`, THEN the checker shall leave that value as it is.
- REQ-3: When the check has ended, the checker shall put the variable back as it was before the run · failure: none — a variable that cannot be put back is a variable of a process that is about to end.
- REQ-4: The checker shall keep the place of the private worktree, its dependency install and its removal as they are.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): a landing run whose check program prints the variable gets the folder under the primary checkout's `target/`, keeps a value the caller set, and the process the run left holds the variable as before · verify: `cargo test --locked --offline --test card boundary_world`
- AC-2 (REQ-4): the workshop tests of the landing keep passing, the worktree still stands under the system temp and nothing outside the workshop folder is removed · verify: `cargo test --locked --offline --test card card_land_batch_cli`

## Scope

- write: `src/card/land/batch.rs`, `tests/card/card_land_batch_cli.rs`, `.moai/specs/SPEC-20261211-land-workshop-boundary-world/spec.md`
- read-only: `tests/hook_bash_boundary_cli.rs`, `tests/hook_preflight_bypass_cli.rs`
- forbidden: `CLAUDE.md`, `.moai/project.yaml`, any change of where the private worktree stands or of what the release deletes

## Plan

1. Write the tests of AC-1 in `tests/card/card_land_batch_cli.rs` first and see them fail (RED).
2. In `Checker::run` of `src/card/land/batch.rs`, hold the variable for the run in a guard that sets it when the process has none and puts it back when the run ends (GREEN).
3. Run `card_land_batch_cli`, then `check affected --card`.

## Risks

- The variable is read by a test of the boundary suite only; a landing of a project that itself lies under a temporary root still fails there with that test's own message, as before.
- The path of the world folder is a convention between the checker and that test: the test names the variable and asks the caller for the folder.

## Interview

- none: 어느 쪽으로 고칠지는 카드 본문이 두 방향(작업 폴더를 임시 폴더 밖에 두기, 검사 자식 환경에 변수 넣기)을 열어 두었고, 작업 폴더의 자리를 정한 이전 SPEC의 이유를 지키는 쪽을 골랐어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The variable is set in the checker's process for the run of the check and not by moving the workshop | the workshop's place keeps the primary checkout's dependencies out of the check's module resolution; a folder under `target/` would undo that | remove the guard |
