---
id: SPEC-20261208-release-check-macos-limit
title: "릴리스 macOS check의 시간 한도를 90분으로 올리고 각 check가 환경 측정을 한 번 찍어요"
status: approved
revision: 1
created: 2026-12-08
branch: card/ci-test-env-fixes-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 note:870:13589와 결정 로그 100(2026-12-08 10:5x KST): 사용자가 '승인, macOS만 90분'(Q1 기본값)을 골랐어요. 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 같은 head d5567632c9에서 `moai spec show`로 같은 값을 읽어 확인하고 옮겨 적었어요.", digest: "sha256:eae841b264817e3523a0c39b49d831189998422c6b57c3065730ec51426d1581"}
---

# 릴리스 macOS check의 시간 한도를 90분으로 올리고 각 check가 환경 측정을 한 번 찍어요

## Intent

`release/v4.2651.0` 릴리스 실행(run 47909905681)에서 macOS check가 45분 제한에 걸려 취소됐어요. nextest 11827개 중 58개가 실패했고 느린 테스트가 여럿 있었어요. 같은 테스트가 로컬 Mac에서는 지나서 원인이 러너 환경(git 경로와 버전, 디스크, 코어 수, 부하)에 있어 보이는데, 지금 로그에는 그 값이 없어서 원인을 가를 수 없어요. 이 SPEC은 두 가지만 해요: macOS check의 한도를 90분으로 올려 취소 없이 끝까지 돌게 하고, check마다 환경 값을 한 번 찍는 단계를 더해 다음 실행의 로그로 원인을 가를 수 있게 해요. 실패한 테스트 자체의 수정과 nextest 분할은 이 SPEC 밖이에요(사용자 결정 로그 87, 2026-12-08). 읽는 사람은 릴리스 브랜치를 푸시하고 그 실행을 읽는 사람이에요.

## Docs

- 릴리스 실행의 `release / check / macos-arm64` 작업은 최대 90분까지 돌 수 있어요(지금은 45분). 리눅스(30분), 윈도(60분), 빌드(45분)의 한도는 그대로예요.
- 세 check 작업 모두 체크아웃 직후 "Runner environment" 단계를 하나 더 가져요. 로그에 git의 경로와 버전, 작업 폴더의 디스크 여유, 논리 코어 수가 찍혀요. 이 단계는 읽기만 하고 실패하지 않아요.
- 예: macOS 실행이 실패하면 이 단계의 줄을 로컬 Mac의 값과 견주어 git 버전 차이나 디스크 부족인지부터 봐요.
- 읽은 자료: `.github/workflows/release.yml`(`check-macos-arm64`, `timeout: 45`), `.github/workflows/candidate-target.yml`(단계 목록과 위 규칙 주석), `tests/workflow_ci_steps.rs`, `SPEC-20261207-release-ci-v4`, 카드 노트의 실패 58개 원인표.

## Non-goals

- 실패한 58개 테스트를 고치는 일(원인별로 다른 카드가 해요)은 이 SPEC 밖이에요.
- nextest 분할이나 테스트 선택 변경은 하지 않아요(사용자 결정 로그 87).
- 리눅스, 윈도, 빌드 작업의 한도는 바꾸지 않아요.
- 측정 값으로 실행을 막거나 임계값을 두지 않아요. 찍기만 해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The `check-macos-arm64` job of `release.yml` shall pass `timeout: 90` to the reusable target workflow.
- REQ-2: The `check-linux-x86_64` and `check-windows-x86_64` jobs and the build job shall keep their timeouts of 30, 60 and 45 minutes.
- REQ-3: The reusable target workflow shall run one step named `Runner environment` right after the checkout of the pinned commit, in the job of every target.
- REQ-4: The `Runner environment` step shall print the path of `git`, the output of `git --version`, the free disk space of the workspace and the number of logical cores.
- REQ-5 (REQ-4): IF a value cannot be read on a platform, THEN the step shall print `unavailable` for it and succeed.
- REQ-6: The step shall keep the rules the workflow file already states: no `${{ }}` inside its `run:` script and no action that is not pinned to a full commit SHA.

## Acceptance

- AC-1 (REQ-1, REQ-2): `release.yml` gives `timeout: 90` to the macOS check and 30, 60 and 45 to the other three · verify: `grep -n 'timeout:' .github/workflows/release.yml`
- AC-2 (REQ-3, REQ-4, REQ-5): `candidate-target.yml` has a step `Runner environment` before every other step that runs the check set, and its script, run locally in bash, prints the four values and exits 0 · verify: `cargo test --locked --test workflow_ci_steps`
- AC-3 (REQ-6): the rules test over the workflow files passes with the new step · verify: `moai check affected --card` over the range from the base to the head, run bare, with the Python step `tests/github_assets_test.py` in its result
- AC-4 (REQ-1): the next release run's macOS check ends inside 90 minutes with a result, not cancelled by the limit · verify: not run before the next release run; recorded in the Result of the card that carries it

## Scope

- write: `.moai/specs/SPEC-20261208-release-check-macos-limit/spec.md`
- write: `.github/workflows/release.yml`, `.github/workflows/candidate-target.yml`
- write: `tests/workflow_ci_steps.rs`, `tests/card/release_ci_v4.rs` (only its pinned macOS timeout)
- read-only: `tests/github_assets_test.py`, `rust-toolchain.toml`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`, the other workflow files

## Plan

1. `release.yml`: `timeout: 45` → `timeout: 90` for `check-macos-arm64` only.
2. `candidate-target.yml`: one `Runner environment` step after "Checked out the pinned commit", with `RUNNER_OS` read from the environment. Linux uses `nproc`, macOS `sysctl -n hw.ncpu`, Windows `NUMBER_OF_PROCESSORS`; the disk comes from `df -h` of the workspace; every read ends in `|| echo unavailable`.
3. A test in `tests/workflow_ci_steps.rs` that reads the workflow, finds the step and its place, and runs the script with a temporary PATH.
4. Check: `check affected --card`, READY with the guard-mutant line (tier 2).

## Risks

- 90 minutes only keeps the run from being cut; if the cause is a test that never ends, the run takes the whole 90 minutes before it fails. The 58 failures stay until their own cards land.
- The step runs on every platform; a platform without one of the commands prints `unavailable` and the run goes on, so the step cannot turn a green run red.
- A longer limit costs more runner minutes on a failing run. The user picked 90 (decision 87).

## Interview

- Q1: Should the other two check limits (30 and 60 minutes) rise to 90 as well, or only the macOS one that was cut? → A: (open) default: only macOS, the observed one; a later run decides the others.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 90 minutes for the macOS check, no nextest split. | The user's pick, decision log 87 (2026-12-08), USER-DECISION note on the card. | Put `timeout: 45` back. |
| D-2 | One measurement step in the reusable workflow, so all three targets print the same values. | The cause is not known; the values of a green target are the comparison. | Remove the step. |
