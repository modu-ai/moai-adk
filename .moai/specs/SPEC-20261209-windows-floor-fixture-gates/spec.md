---
id: SPEC-20261209-windows-floor-fixture-gates
title: "Windows fixture gates and fail-closed pins on the tier 2 floor paths"
status: approved
revision: 1
created: 2026-12-09
approval:
  by: user
  at: 2026-12-09
  basis: "leader-moai-adk의 위임 승인 요청(결정 131)에 대한 사용자 선택, 결정 로그 154행"
  digest: "sha256:13c2ba0b3046ce0849f6eae12a5433982dfaed0669a92e1680fd537e6b88bf8d"
---

# Windows fixture gates and fail-closed pins on the tier 2 floor paths

## Intent

C-897의 슬라이스가 Windows에서 실패하는 다섯 픽스처(home_retire·home_write·hook_config·update_home·update_tidy)를 고쳤지만, 이 파일들은 리뷰 하한 목록(`src/home*`·`src/hook*`·`src/update*` 접두)에 들어 승인된 SPEC 없이는 랜딩할 수 없어 빼 두었어요. 이 SPEC은 그 편집들을 승인받아 후속 슬라이스로 랜딩하게 해요. 편집 내용은 이미 만들어져 이 브랜치의 되돌림 커밋 4a09602579·71334971c2에 보관되어 있고, 내용은 테스트 모듈 안의 게이트와 비교 방식 변경뿐이라 제품 동작은 바뀌지 않아요.

## Docs

`none:` 테스트 픽스처의 게이트와 Windows fail-closed 고정 테스트 추가는 사용자에게 보이는 동작을 바꾸지 않아요.

## Requirements

- REQ-1: src/home_retire.rs의 테스트 모듈은 프로세스 표 기반 in-use 검사 테스트 shall 유닉스 전용으로 게이트한다(결정 141).
- REQ-2: src/home_retire.rs shall Windows fail-closed 답("none")을 고정하는 `#[cfg(windows)]` 테스트를 같은 변경 안에 담는다(결정 141).
- REQ-3: src/home_write.rs의 테스트 모듈은 심볼릭 링크 모양을 만드는 거절 테스트 shall 유닉스 전용으로 게이트한다(결정 137 B).
- REQ-4: src/hook_config.rs의 테스트 모듈은 경로 기대값 비교 shall 구성요소 단위로 비교해 플랫폼 구분자 차이를 무시한다.
- REQ-5: src/update_home.rs의 테스트 모듈은 Go 홈 토큰 테스트 shall 유닉스 전용으로 게이트한다(결정 141).
- REQ-6: src/update_home.rs shall Windows fail-closed 답("none")을 고정하는 `#[cfg(windows)]` 테스트를 같은 변경 안에 담는다(결정 141).
- REQ-7: src/update_tidy.rs의 테스트 모듈은 `set_modified` 쓰기 shall 읽기 핸들이 아니라 쓰기 속성의 핸들로 한다.
- REQ-8: 위 다섯 파일의 모든 게이트 shall 결정 137 B와 141의 목록과 이유를 코드 주석으로 남긴다.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4, REQ-5, REQ-7, REQ-8): 다섯 파일의 편집이 적용된 트리에서 `cargo fmt --all`과 `cargo clippy --locked --offline --all-targets --target x86_64-pc-windows-msvc -- -D warnings`(CC/AR 스탠드인, check affected의 windows_clippy와 같은 형태)이 exit 0이고, `cargo test --locked --offline --lib -- home_retire:: home_write:: hook_config:: update_home:: update_tidy::`가 전부 통과한다 · verify: `cargo test --locked --offline --lib -- home_retire:: home_write:: hook_config:: update_home:: update_tidy::`
- AC-2 (REQ-2, REQ-6): Windows에서 `#[cfg(windows)]` fail-closed 테스트가 실행되어 "none" 답을 고정한다 · verify: Windows 실행의 로그에 `on_windows_the_go_home_plan_is_fail_closed_to_none` 통과 줄이 있다(다음 Windows 실측에서 확인)

## Interview

- Q1: 하한 목록 경로 다섯 파일의 픽스처 게이트를 이 SPEC으로 승인할까요? → A: "승인"(사용자 위임 결정 131, 결정 로그 154행; 승인 digest는 요청 전 `moai spec show`가 출력한 `sha256:13c2ba0b3046ce0849f6eae12a5433982dfaed0669a92e1680fd537e6b88bf8d`).

## Scope

- write: `src/home_retire.rs`, `src/home_write.rs`, `src/hook_config.rs`, `src/update_home.rs`, `src/update_tidy.rs`

## Plan

1. 되돌림 커밋에 보관된 편집을 다섯 파일에 다시 적용한다(4a09602579·71334971c2의 내용).
2. fmt와 AC-1의 검증을 돌린다.
3. 랜딩 후 다음 Windows 실행에서 AC-2를 확인한다.
