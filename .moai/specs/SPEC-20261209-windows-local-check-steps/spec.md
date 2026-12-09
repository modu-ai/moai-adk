---
id: SPEC-20261209-windows-local-check-steps
title: "Windows local_check step fixes: fmt batching and unittest bound"
status: approved
revision: 2
created: 2026-12-09
approval: {by: user, at: 2026-12-09, basis: "결정 131 위임 — 리더 USER-DECISION 노트(결정 로그 155행), D-1~D-4 기본값", digest: "sha256:a8188f70717594c2348d1088df822885b6b6d8a6c282f0a716bd7b890d34175e"}
---

# Windows local_check step fixes: fmt batching and unittest bound

## Intent

Windows 릴리스 체크(run 48272763164)에서 `tools/local_check.sh`의 fmt 단계가 Windows 명령줄 길이 한도(os error 206)로 실패했고, unittest 단계의 테스트 하나가 멈춰 약 51분을 소진한 뒤 작업 전체가 시간 한도로 취소됐다. fmt 검사를 배치 rustfmt로 바꾸고 unittest 단계에 시간 한도를 두어, 세 플랫폼에서 같은 단계 목록이 끝까지 도는 것이 이 SPEC의 목적이다. POSIX 동작은 바이트 동일을 유지한다. 이 SPEC은 카드 C-910의 마지막 단계(S7) 하나를 다룬다.

## Interview

- Q1: SPEC-20261209-windows-local-check-steps rev 2(approval_digest sha256:a8188f70717594c2348d1088df822885b6b6d8a6c282f0a716bd7b890d34175e)를 승인하나요 — 승인(D-1 배치 40·D-2 상한 3000초·D-3 timeout 부재 시 통지 후 무제한·D-4 release.yml 불변, 기본값) / 수정 후 재승인? → A: 승인(사용자 위임 결정 131, 2026-12-09, 결정 로그 155행; 리더 USER-DECISION note 13966이 digest를 직접 읽어 확인했고, 레인이 이 블록을 옮겨 적음).

## Docs

사용자에게 보이는 변화는 없다. CI·릴리스의 Windows 검사가 fmt 단계에서 더 이상 argv 길이로 실패하지 않고, 한 테스트의 멈춤이 단계 전체를 3000초 안에 끝내 작업 취소로 번지지 않는다. 개념 소속: 저장소의 로컬 체크 스크립트(CI와 같은 단계 목록을 로컬에서 도는 도구).

## Non-goals

- `.github/workflows/release.yml`은 바꾸지 않는다(멈춤 억제는 스크립트 단계 한도로 충분 — D-4).
- Windows 환경에서의 Rust 제품 테스트 실패(C-893류)와 unittest 실패의 나머지 원인(C-910의 다른 단계 S1–S6)은 다루지 않는다.
- 테스트를 skip으로 바꾸는 어떤 변경도 하지 않는다(게이트 약화 금지).

## Requirements

- REQ-1: When the fmt step runs on any platform, tools/local_check.sh shall check the formatting of every crate-tracked .rs file outside src/ops by batching files into rustfmt invocations that stay under the Windows command-line length limit.
- REQ-2 (REQ-1): IF any rustfmt batch exits non-zero, THEN the fmt step shall fail with a non-zero exit code.
- REQ-3: When the unittest step runs on a platform that has a timeout command, tools/local_check.sh shall run the Python unittest step under a 3000-second wall bound whose expiry the timeout command reports as exit 124.
- REQ-4 (REQ-3): IF the 3000-second bound expires or the unittest step itself fails, THEN the unittest step shall end non-zero, carrying the timeout's own 124 as the step exit on expiry with no masking retry.
- REQ-5 (REQ-3): IF no timeout command exists on the platform, THEN the script shall run the unittest step directly and print one notice line naming the absent bound.
- REQ-6: When the step list changes, tests/local_check_test.py shall pin the new fmt command form and the timeout bound so the script and its pins name the same steps on every platform. · failure: none — REQ-6의 검사가 곧 핀 테스트 자체이며, 스크립트와 핀이 어긋나면 핀 테스트가 실패한다.

## Acceptance

- AC-1 (REQ-1): fmt 단계가 배치 rustfmt 형태를 담고 bare `cargo fmt --check` fmt 단계가 없다 · verify: `grep -c 'xargs -0 -n 40 rustfmt --check --edition 2021' tools/local_check.sh`
- AC-2 (REQ-3): unittest 단계가 timeout 가드를 담는다 · verify: `grep -c 'command -v timeout' tools/local_check.sh`
- AC-3 (REQ-4): timeout 분기가 실패 코드를 마스킹 없이 단계 종료로 넘긴다(`timeout 3000` 행에 `|| true` 같은 종료 코드 덧씌움이 없다) · verify: `grep -n 'timeout 3000' tools/local_check.sh`
- AC-4 (REQ-6): 단계 목록 핀 테스트가 손으로 돌린 Python이 아니라 카드 체크 영수증에서 통과한다 · verify: `moai check affected --card <base>..<head>`
- AC-5 (REQ-1): 스크립트 문법이 옳다 · verify: `bash -n tools/local_check.sh`

## Scope

- write: `tools/local_check.sh`, `tests/local_check_test.py`
- read-only: `Cargo.toml`, `src/ops/`
- forbidden: `.github/workflows/release.yml`

## Plan

1. tools/local_check.sh의 fmt 단계를 `git ls-files -z -- "*.rs" ":!src/ops/*" ":!experiments/*" | xargs -0 -n 40 rustfmt --check --edition 2021`로 교체하고, unittest 단계에 `command -v timeout` 가드의 3000초 한도를 둔다.
2. tests/local_check_test.py의 단계 목록 핀(CI_LINUX_STEPS, recorded, leg 핀, rustfmt 개수 핀)을 같은 커밋에서 갱신한다.
3. macOS에서 AC-1·AC-2·AC-3·AC-5를 검증하고, AC-4는 카드 체크 영수증(check affected --card의 unittest 단계)으로 검증한다. Windows 동작은 다음 Windows 릴리스 실행의 증거다.

## Risks

- 배치 파일 집합이 오늘 `cargo fmt --check`의 커버리지와 어긋나면 게이트가 소리 없이 넓어지거나 좁아진다 — 커밋 전 `git ls-files`로 pathspec을 검증하고(패리티 규칙) 핀 테스트가 이를 잡는다.
- xargs가 배치 하나를 실패로 끝내면 종료 코드 123이 되어 단계가 실패한다 — 의도된 동작이며 REQ-2가 이를 요구한다.
- Git Bash에 timeout 명령이 없으면 통지 후 무제한으로 돈다 — 다음 Windows 실행에서 확인하며, 부재는 통지일 뿐 실패가 아니다(D-3).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | rustfmt 배치 크기 40 | Windows 명령줄 한도(약 32k 문자)에 대한 여유를 두고 플랜(plan-c910)이 정한 값; 승인자가 이 선택으로 확정하면 기록 | 숫자를 바꿔 다시 승인 |
| D-2 | unittest 단계 상한 3000초 | 같은 스크립트가 문서화한 로드 시 discover 약 38분(local_check.sh:162)보다 넉넉한 상한; 승인자 선택 | 숫자를 바꿔 다시 승인 |
| D-3 | timeout 부재 플랫폼은 통지 후 무제한 실행 | macOS 기본엔 GNU timeout이 없어 가드가 이를 무시하게 함; 게이트 약화가 아닌 플랫폼 차이; Git Bash 존재는 다음 Windows 실행에서 확인 | 가드를 제거하고 필수화(실패하는 플랫폼 생김) |
| D-4 | release.yml 불변 | 멈춤 억제가 스크립트 단계 한도로 충분하고 릴리스 워크플로우의 job timeout(90분)이 최후 방어로 존재; tier 2 floor 파일 변경 회피 | 별도 SPEC으로 워크플로우 수정 |
