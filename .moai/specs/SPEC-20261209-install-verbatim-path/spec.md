---
id: SPEC-20261209-install-verbatim-path
title: "Windows 설치 기록의 verbatim 경로 접두 제거"
status: approved
revision: 1
created: 2026-12-09
approval: {by: user, at: 2026-12-09, basis: "사용자 위임 결정 131로 추천값 승인(리더 USER-DECISION, 결정 로그 153행)", digest: "sha256:2ddf680c99769d4ade784971e6225b796f6dae074f54356eedab0524e9a8564b"}
---

# Windows 설치 기록의 verbatim 경로 접두 제거

## Intent

Windows에서 `fs::canonicalize`가 돌려주는 verbatim `\\?\C:\...` 경로가 설치 기록의 `binary_path` 검증(`valid_binary_path`의 rooted 조건)에 맞지 않아, `plan_receipt`가 전부 거절되고 update·스킬 설치 흐름 전체가 막힌다(Windows release run 48272763164의 17개 실패와 제품 동작; 카드 노트 13920의 코드 사슬). 신원 경로에서 verbatim 접두를 한 번 벗겨 검증에 넘기면 이 흐름이 Windows에서 동작한다.

## Docs

Windows 사용자: `moai update`와 스킬 설치(프로젝트 복사 포함)가 더 이상 설치 기록 검증으로 거절되지 않는다. 개념: Windows의 verbatim 경로(`\\?\C:\...`, UNC는 `\\?\UNC\server\share\...`)는 같은 위치의 다른 표기이므로, 신원 기록 전에 일반 형태로 정규화한다. 검증 규칙 자체는 그대로고, 검증에 들어가는 문자열이 일반 형태가 된다.

## Requirements

- REQ-1: The install identity path shall strip, exactly once and only at the start, the Windows verbatim prefixes that `fs::canonicalize` returns on Windows — the device-form prefix (two backslashes, a question mark, a backslash) and its UNC variant (that prefix followed by `UNC` and a backslash): the device form is removed, and the UNC variant becomes a leading double backslash with the remainder kept — before the receipt fields are validated. · failure: none — a path that does not start with either prefix is returned unchanged, so nothing else about the path moves.
- REQ-2 (REQ-1): IF stripping is applied, THEN the receipt fields shall keep their validation strength — the same validator rules run on the stripped string, and two spellings of one location strip to one identical string so the install id stays one-per-location. · failure: none — the strip is a pure string normalisation on the canonical path before validation, and the id is derived from the stripped canonical path.

## Acceptance

- AC-1 (REQ-1, REQ-2): 맥에서 도는 순수 문자열 테스트가 접두 제거를 못박는다 — 기기형 접두가 붙은 경로는 드라이브 형태로, UNC 변형은 선행 이중 백슬래시 형태로 바뀌고, 접두가 없는 경로와 접두가 첫 위치가 아닌 경로는 바뀌지 않으며, 제거된 형태가 `valid_binary_path`를 통과한다 · verify: `cargo nextest run --locked --offline --lib install::` (strip 헬퍼의 단위 테스트; 레드로 시작해 그린으로 끝난다)
- AC-2 (REQ-1): Windows에서 verbatim 경로를 가진 `plan_receipt`가 검증을 통과한다(다음 Windows 실행에서 측정 — 이 SPEC 로컬 범위 밖) · verify: `Windows 수동 워크플로 또는 다음 release run의 update·project_skills 묶음 결과`

## Scope

- write: `src/install.rs`
- write: `src/audit_delta.rs` (the helper's second product site — the canonicalize outputs it hands to git; C-893 R-E)

## Plan

1. `src/install.rs`에 `plain_windows_path` 헬퍼를 추가한다: 시작의 기기형 접두(REQ-1의 문자 설명)를 인정형은 이중 백슬래시로, 드라이브형은 제거로 바꾸고, 그 외 무변경(순수 문자열 함수, 이후의 모든 `\`는 그대로).
2. `plan_receipt`의 `fs::canonicalize` 결과에 헬퍼를 적용해 `normalize_home`·`validate_receipt`·`install_id`가 일반 형태를 보게 한다.
3. AC-1의 단위 테스트를 먼저 써서 레드를 관측한 뒤 헬퍼를 채워 그린으로 만든다.
4. Windows 실측(AC-2)은 다음 Windows 실행에서; 그때까지 카드 기준과 마찬가지로 not_run으로 남긴다.
5. 이 SPEC의 승인은 카드 C-893에 연결하고, 수정 커밋은 승인 뒤에 온다(레드 테스트 작성은 승인 전에도 가능).

## Interview

- none: 배차의 두 확인 질문(다른 경로를 같은 것으로 보게 하는지, 검증 약화)에 REQ-1의 "한 번, 시작에서만"과 REQ-2의 "같은 위치는 하나의 문자열"로 답하며, 리더가 결정 131로 추천값 승인하기로 한 절차라 열린 질문이 없었다.

## Result

- `install.rs` 슬라이스: `plain_windows_path` 헬퍼와 `plan_receipt` 적용을 승인 digest `2ddf680c…`와 같은 head에서 구현했고, AC-1의 단위 테스트가 맥에서 통과했어요.
- `audit_delta.rs` 재사용 슬라이스(C-893 R-E, head `093e41b8ca945a5a3a4360c7ac5720b60a197c70`, base `cfbd493f36d431c0b5f3df465de3a169c199adbe`): Windows에서 canonicalize 출력이 verbatim인 채 git 인자로 들어가 `git init --bare --template`의 mkdir이 실패했어요(릴리스 run 48398445067, 8건). 이 파일의 canonicalize 출력 다섯 곳(project·objects_dir·temp_root·common·worktree)을 공유 헬퍼로 정규화하고 헬퍼를 `pub(crate)`으로 열었어요(REQ-1의 접두 규칙과 REQ-2의 한 문자열 규칙을 그대로 재사용). 검증: `cargo check --locked --offline --target x86_64-pc-windows-msvc`(check affected의 windows_clippy와 같은 CC·AR stand-ins) 통과, `cargo nextest run --locked --offline --test audit_delta_cli` 13/13 통과(맥). Windows 실측은 다음 세 OS 측정까지 not_run이에요.
