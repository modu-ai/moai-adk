---
id: SPEC-20261210-rust-mutate-tool
title: "Port the mutation runner and its tests from Python to Rust"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "leader-moai-adk의 위임 승인 요청(결정 131)에 대한 사용자 결정 157 '옮긴 뒤 배포', 결정 로그 158행"
  digest: "sha256:3569dc8d29a18060c8553f6e05f2a5fc3532836b0943098cdac47c46b7c23329"
---

# Port the mutation runner and its tests from Python to Rust

## Intent

남은 Python을 Rust로 옮긴 뒤 배포하는 사용자 결정(리더 2026-12-10 06:48 KST경)에 따라, 변이 실행기 tools/mutate.py(1,040줄, stdlib 전용)와 그 테스트 7모듈(tests/mutate_test.py 22·mutate_compiler_test.py 20·mutate_source_safety_test.py 13·mutate_deadline_test.py 12·mutate_gitlink_test.py 10·mutate_timeout_pin_test.py 7·mutate_native_tool_test.py 7 = 메서드 91개, `def test_` grep 실측)을 Rust로 옮겨요. 저장소 전수 검색에서 tools/mutate.py의 호출자는 테스트뿐이므로(자식 프로세스 `[python, -I, tools/mutate.py, --spec …]` 계약과 라이브러리 직접 접근), Rust로는 테스트 헬퍼(스위트)가 되고 moai 서브커맨드는 만들지 않아요.

## Docs

`none:` 변이 실행기는 개발 도구이고 제품 바이너리의 동작은 바뀌지 않아요. 사용자에게 보이는 변화는 저장소에서 Python이 사라지는 것과 Windows CI에서 변이 검사가 같은 Rust 스위트로 도는 것뿐이에요.

## Requirements

- REQ-1: 변이 실행기의 관찰 가능한 동작(격리 HEAD 클론 스냅숏과 원본 안전 검증·복원, gitlink 하위 저장소 판정, deadline·진행 창·호출 예산 타임아웃, 컴파일러 요약 판정, 네이티브 도구 해상도, CLI 계약) shall Rust 테스트 헬퍼로 이식된다.
- REQ-2: 삭제되는 Python 테스트 메서드 91개 각각 shall 같은 동작을 단언하는 Rust 테스트로 옮겨지거나, 이식이 불가능·무의미한 경우 SPEC Result에 이름과 이유가 기록된다.
- REQ-3: 스폰한 자식의 정리 shall 실행기가 만든 프로세스 그룹만 대상으로 한다(유닉스 pgid, Windows Job Object 계약 유지).
- REQ-4: 테스트 skip·`#[ignore]`·게이트 완화는 없고, 측정 shall Rust 테스트와 CI로만 한다.
- REQ-5: tools/mutate.py와 tests/mutate*_test.py 7모듈 shall 삭제되고, check affected의 Python 픽스처 참조(tests/check_affected_cli.rs와 src/check_affected.rs 테스트 모듈의 경로 목록)는 새 이름으로 갱신된다.

## Acceptance

- AC-1 (REQ-1, REQ-2): 이식된 Rust 변이 스위트가 `cargo test --locked --offline --test <새 스위트>`에서 전부 통과하고, 삭제된 메서드 이름 목록과 Rust 테스트의 대응이 SPEC Result에 기록돼요 · verify: `cargo test --locked --offline --test mutate_runner`
- AC-2 (REQ-3): 자식 정리가 자기 프로세스 그룹만 죽이는 것을 단언하는 테스트가 스위트 안에서 통과해요 · verify: AC-1과 같은 실행
- AC-3 (REQ-4, REQ-5): `env -u CLAUDE_CODE_SESSION_ID moai check affected --card bee208867e29b0837c61d6b56717d80fa16c7252..<head>`가 전 단계 exit 0이고(Python 단계 소멸), `grep -rn 'mutate' tests/*.py tools/*.py`가 대상 부재를 보여요 · verify: 위 check affected 명령과 grep
- AC-4 (REQ-1): 다음 릴리스 실행의 Windows·Linux·macOS 검사에서 변이 스위트가 통과해요 · verify: 릴리스 실행 로그(실측은 CI — 그 전까지 열어 둠)

## Interview

- Q1: 남은 Python을 Rust로 옮긴 뒤 배포할까요? → A: "그렇다"(사용자 결정 157 "옮긴 뒤 배포"·"모든 레인 활용", 결정 로그 158행; 승인 digest는 요청 전 `moai spec show`가 출력한 `sha256:3569dc8d29a18060c8553f6e05f2a5fc3532836b0943098cdac47c46b7c23329`).
- Q2: mutate.py의 Rust 형태는요? → A: 호출자가 테스트뿐임이 검색으로 확인되어 테스트 헬퍼(스위트)로 만든다(리더 기본값).

## Scope

- write: `tests/*.rs`(새 변이 스위트·헬퍼, tests/check_affected_cli.rs 픽스처 갱신), `src/check_affected.rs`(테스트 모듈의 Python 픽스처 경로 갱신)
- delete: `tools/mutate.py`, `tests/mutate_test.py`, `tests/mutate_compiler_test.py`, `tests/mutate_source_safety_test.py`, `tests/mutate_deadline_test.py`, `tests/mutate_gitlink_test.py`, `tests/mutate_timeout_pin_test.py`, `tests/mutate_native_tool_test.py`
- read-only: `.github/workflows/`(변경 없음 확인), `src/identity.rs`(scrub 계약 참조), `src/claude.rs`(developer-dir 계약 참조)
- forbidden: `src/forge/transport.rs`와 변이 실행기 밖 제품 동작 변경, 테스트 skip·`#[ignore]`·게이트 완화, Python 코드 유지·추가

## Plan

1. Rust 변이 스위트(헬퍼 + 테스트)를 tests/ 아래에 이식한다.
2. Python 파일 8개를 삭제하고 check_affected 픽스처를 갱신한다.
3. `cargo fmt --all` 후 AC-1·AC-2·AC-3의 검증을 실행한다.
4. SPEC Result를 채우고 제출한다. AC-4는 다음 릴리스 실행으로 남긴다.

## Decisions

- 서브커맨드가 아니라 테스트 헬퍼: 저장소 전수 검색에서 tools/mutate.py의 호출자는 테스트뿐(리더 기본값).
- 메서드 수는 `def test_` grep 실측 91(리더 통지의 88과의 차이는 계수 방식).
- Windows 프로세스 그룹 정리는 기존 Python의 Job Object 계약을 Rust 테스트로 옮겨 단언하고, Windows 실측은 다음 릴리스 실행으로 남긴다.

## Result

(구현과 검증 뒤 채운다 — AC별 met/not_run과 증거)
