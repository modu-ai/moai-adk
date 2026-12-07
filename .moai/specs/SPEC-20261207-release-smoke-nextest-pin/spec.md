---
id: SPEC-20261207-release-smoke-nextest-pin
title: "The release check runs the smoke harness on all three platforms and fails when the installed nextest is not the pinned version"
status: approved
revision: 1
created: 2026-12-07
branch: card/release-smoke-nextest-pin-20261207
approval: {by: user, at: 2026-12-07, basis: "리더의 USER-DECISION 노트 note:835:13444와 결정 로그 ㊺(2026-12-07 17:51 KST): 사용자가 승인을 골랐어요. 승인 digest는 리더가 head d6f1e76abf의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:64bdb0d2728bf7cd18e64b1563118de4753af44647a5131e47bc9093b8a85882"}
---

# The release check runs the smoke harness on all three platforms and fails when the installed nextest is not the pinned version

## Intent

릴리스 체크(`release.yml`의 세 OS check job)는 `.github/workflows/candidate-target.yml`을 불러 저장소 체크 세트(`tools/local_check.sh`)를 돌려요. 옛 `ci.yml`은 체크 세트 뒤에 설치와 업데이트 smoke 점검(`tools/smoke/run.sh`)을 돌렸고 nextest 버전도 따져 봤는데, SPEC-20261207-release-ci-v4가 `ci.yml`을 지우면서 둘 다 릴리스 경로에서 빠졌어요. 지금은 바이너리가 설치와 업데이트 길을 실제로 지나는지 아무도 릴리스 전에 보지 않고, 설치한 nextest가 고정 버전인지는 내려받은 파일의 sha256만 믿어요.

사용자는 2026-12-07에 "세 OS 모두 smoke"를 골랐고 Windows 실패 위험은 받아들였어요(결정 로그 ㊹, ㊳). 이 SPEC은 같은 job 한 곳에 단계 둘을 더해요: 체크 세트 뒤의 smoke 단계와 nextest 설치 직후의 버전 단언. 집계 job `ci`가 smoke 실패에도 실패한다는 것은 기존 `needs`와 집계 단계를 테스트로 고정해서 보여요.

## Docs

- 릴리스 체크 job마다 단계 `Smoke`가 `Check set` 바로 뒤, `Record result` 앞에서 돌아요. 먼저 `cargo build --locked --bin moai`로 디버그 바이너리를 확인하고, `bash tools/smoke/run.sh install`과 `bash tools/smoke/run.sh update`를 차례로 돌려요. 하나가 실패해도 다른 하나는 돌고, 둘 중 하나라도 실패하면 단계가, 따라서 job이, 따라서 집계 `ci`가 실패해요. 영역마다 한 줄(영역, 종료 코드, harness의 마지막 줄)이 job 요약에 남아요.
- `cargo-nextest (pinned, sha256-checked)` 단계는 압축을 푼 뒤 `cargo nextest --version`의 첫 줄이 고정 버전 `cargo-nextest 0.9.151`로 시작하지 않으면 두 값을 적고 실패해요.
- Windows 러너에서는 job 기본값인 Git Bash(`shell: bash`)로 smoke가 돌아요. 그 harness가 Windows에서 실제로 돌아가는지는 이 SPEC을 쓰는 시점에 확인하지 못했고(`not_verified`), 첫 증거는 실제 릴리스 실행 한 번이에요. 사용자는 이 위험을 받아들였어요.
- 읽은 자료: `.github/workflows/candidate-target.yml`, `.github/workflows/release.yml`, `tools/smoke/run.sh`, `tests/card/github_workflow_rules.rs`(이 파일이 단계를 고정해요), 옛 `.moai/specs/SPEC-20261119-ci-smoke-step/spec.md`. GitHub Actions 문서는 이 SPEC을 쓰면서 다시 읽지 않았어요.

## Non-goals

- smoke의 `project`와 `launcher` 영역 돌리기(`launcher`는 pty가 필요해요).
- `tools/smoke/**`와 `tools/local_check.sh` 바꾸기.
- nextest 버전을 올리거나 asset 해시를 바꾸기.
- Windows에서 smoke가 돌아가는지 이 SPEC 안에서 확인하기.
- 릴리스 build job과 `plan` job, 집계 스크립트 바꾸기.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a release check job has run the `Check set` step, the job shall run a step named `Smoke` that runs `bash tools/smoke/run.sh` for the areas `install` and `update`, placed before `Record result`, with `shell: bash` named on the step.
- REQ-2 (REQ-1): IF an area of the `Smoke` step ends with a non-zero exit, THEN the step shall still run the other area and then exit non-zero.
- REQ-3: When the `Smoke` step starts, the step shall build the debug binary with `cargo build --locked --bin moai` before it runs an area · failure: none — a failed build ends the step non-zero.
- REQ-4: When an area of the `Smoke` step ends, the step shall append one line with the area, its exit code and the last line of the harness output to the job summary · failure: none — a summary that cannot be written does not change the exit.
- REQ-5: When the `cargo-nextest (pinned, sha256-checked)` step has unpacked the binary, the step shall compare the first line of `cargo nextest --version` with `cargo-nextest 0.9.151`.
- REQ-6 (REQ-5): IF the first line does not start with `cargo-nextest 0.9.151`, THEN the step shall print the expected and the found version and exit non-zero.
- REQ-7: While the `Smoke` step is part of a release check job, the step shall carry no `if`, no `continue-on-error` and no other condition that lets a failure pass · failure: none — a conditionless step fails its job, and the aggregate job `ci` needs every check job.
- REQ-8: The `Tests ran` step shall stay the last step of the job · failure: none — an existing rule, kept by the same test file.
- REQ-9: The rules test shall refuse a workflow text that lacks the `Smoke` step, its place, its two areas, `shell: bash`, the build, the failing exit, the summary line, the version comparison or the failure message, or that makes the step conditional.
- REQ-10 (REQ-9): IF the rules test finds the workflow text complete, THEN it shall pass and report no other claim.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4): `candidate-target.yml` holds the `Smoke` step between `Check set` and `Record result` with the build, both areas, `shell: bash` and the summary line, and the rules test reads that shape · verify: `cargo nextest run --locked --offline --test card candidate_target_runs_the_smoke_step_after_the_check_set`
- AC-2 (REQ-2): The `run` body of the step runs the second area after a failing first one and exits 1, under `bash --noprofile --norc -eo pipefail` with a fake `cargo` and a fake `tools/smoke/run.sh` · verify: `cargo nextest run --locked --offline --test card the_smoke_step_runs_both_areas_and_fails_when_one_fails`
- AC-3 (REQ-5, REQ-6): The nextest step holds the version comparison and the failure message, and its comparison exits non-zero for another version when run with a fake `cargo` · verify: `cargo nextest run --locked --offline --test card candidate_target_refuses_a_nextest_that_is_not_the_pinned_version`
- AC-4 (REQ-7, REQ-8): The step has no `if` and no `continue-on-error`, `Tests ran` is still the last step, and `ci` still needs the three check jobs · verify: `cargo nextest run --locked --offline --test card candidate_target_smoke_cannot_be_skipped_or_ignored release_run_aggregate_is_named_ci_waits_for_every_job_and_is_never_skipped`
- AC-5 (REQ-9, REQ-10): For each part named in REQ-9 a text with that part removed makes the rules test fail with the part's name, and the real file passes · verify: `cargo nextest run --locked --offline --test card candidate_target_runs_the_smoke_step_after_the_check_set candidate_target_smoke_cannot_be_skipped_or_ignored`
- AC-6 (REQ-1): Windows runs the step under Git Bash. This is not verified here; the first evidence is one real release run · manual: after a release push, the reviewer reads the `Smoke` step of `release / check / windows-x86_64` in the run

## Scope

- write: `.moai/specs/SPEC-20261207-release-smoke-nextest-pin/spec.md`
- write: `.github/workflows/candidate-target.yml`, `tests/card/github_workflow_rules.rs`
- read-only: `.github/workflows/release.yml`, `tests/card/release_ci_v4.rs`, `tools/smoke/run.sh`, `tools/local_check.sh`, `.moai/specs/SPEC-20261207-release-ci-v4/spec.md`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

1. SPEC를 먼저 커밋하고 카드에 연결해요(`card spec`). `moai spec show`의 `approval_digest`를 리더에게 알리면 리더가 읽어 사용자에게 승인을 받고, 이 레인이 승인 줄을 옮겨 적어요(스스로 승인하지 않아요).
2. 테스트를 먼저 써요(RED): `tests/card/github_workflow_rules.rs`에 규칙 함수와 `holds` 뮤턴트 목록, `run` 본문을 가짜 `cargo`와 가짜 harness로 도는 테스트를 더하고, 지금 파일에서 실패하는 것을 확인해요.
3. `candidate-target.yml`에 `Smoke` 단계와 nextest 버전 단언을 더해요. `${{ }}`는 `run` 안에 넣지 않아요(파일의 규칙).
4. 이름 있는 모듈만 heavy 슬롯에서 돌려요. 카드 체크는 리더가 알려 주는 차례에 한 번만 돌려요. `.github`가 tier 2라서 READY에 `guard-mutant:` 줄을 실어요.

## Risks

- Windows 러너에서 smoke(`python3 -I smoke.py`, 유닉스 중심 harness)가 돌아가는지 확인하지 못했어요(`not_verified`). 돌아가지 않으면 첫 릴리스의 Windows check job이 실패하고 집계 `ci`가 실패해요. 사용자가 이 위험을 받아들였어요(㊹).
- smoke는 영역마다 몇 초지만 세 OS에서 빌드를 한 번 더 확인해요. 체크 세트가 이미 바이너리를 만들어서 보통 증분 빌드로 끝나요. 재 보지 않았어요.
- `Smoke`가 `Record result` 앞에 있어서, 체크 세트가 실패하면 기본 조건 때문에 건너뛰어요. 그때 job은 이미 실패해요.
- 가짜 `cargo`로 `run` 본문을 도는 테스트는 본문의 흐름만 보여요. 실제 Actions 러너에서의 동작은 실제 릴리스 실행 한 번이 증거예요.
- `tools/smoke/smoke.py`는 Python이에요. 이 레인은 그것을 돌리지 않고, 실제로 도는 곳은 CI 러너예요.

## Interview

- Q1: smoke를 어느 OS에서 돌릴지? → A: (사용자 선택, 2026-12-07, 결정 로그 ㊹) 세 OS 모두. Windows 실패 위험은 사용자가 받아들였어요.
- Q2: 이 일을 이번 배포에 넣을지? → A: (사용자 선택, 2026-12-07, 결정 로그 ㊳) 넣어요.
- Q3: 이 SPEC의 승인은? → A: (대기) 리더가 digest를 읽어 사용자에게 받아요. 승인 줄은 그 뒤에만 들어가요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | smoke는 `candidate-target.yml`의 한 단계로 두 영역(install, update)을 돌려요. 세 OS가 같은 job을 쓰니 한 곳만 바뀌어요. | 사용자 선택 ㊹와 옛 `SPEC-20261119-ci-smoke-step`의 영역 선택. 영역 선택은 구현 레인의 판단이에요. | 단계를 지워요. |
| D-2 | nextest 버전은 설치 직후 `cargo nextest --version` 첫 줄로 단언해요. sha256 대조와 함께 두 겹이에요. | 구현 레인의 판단(카드 기준 2). | 단언 줄을 지워요. |
| D-3 | smoke 실패는 단계, job, 집계 `ci` 순으로 번져요. 새 집계 코드는 없고 기존 `needs`를 테스트로 고정해요. | 카드 기준 3. | 해당 없음. |
