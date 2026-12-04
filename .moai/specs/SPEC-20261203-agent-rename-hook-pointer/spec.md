---
id: SPEC-20261203-agent-rename-hook-pointer
title: "hook_engine의 재개 문장 주석이 AGENT 라우트 파일을 이름 부르게요"
status: approved
revision: 1
created: 2026-12-03
approval:
  by: user
  at: 2026-12-03
  basis: "리더 결정 노트 12493(2026-12-03): 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 src/hook_engine.rs의 주석 한 줄이 예전 workflows/work.md를 가리키니 agent.md와 AGENT로 고친다는 내용이었고, 승인 대상 digest sha256:ee67bfc7845d3b38f958d4588570b25ecb640cd68dd5fb57c18be440a0d2ecfb는 레인이 노트 12492에 기록한 값이에요."
  digest: "sha256:ee67bfc7845d3b38f958d4588570b25ecb640cd68dd5fb57c18be440a0d2ecfb"
---

# hook_engine의 재개 문장 주석이 AGENT 라우트 파일을 이름 부르게요

## Interview

- Q1: 무엇을 고치나요? → A: C-700(카드 700)이 스킬의 WORK 라우트를 AGENT로 바꾸고 워크플로 파일을 `workflows/work.md`에서 `workflows/agent.md`로 이름을 바꿨어요(사용자 결정, 리더 노트 12438). 그런데 `src/hook_engine.rs`의 재개 문장 상수 위 주석(418행 근처)이 아직 옛 경로 `skills/moai/workflows/work.md`를 이름 부르고, 이 의존은 C-700의 참조 스캔(`skill_references_scan`)이 발견했어요.
- Q2: 왜 이 카드에서 고치나요? → A: 리더 결정(2026-12-03, C-700 노트 12488에 대한 답): 파일 이름이 바뀌면 같이 바뀌어야 하는 포인터라서 따로 떼면 깨진 참조가 남는다고 보고, 이 카드 범위에 넣어 수리하기로 했어요. tier 2라 이 짧은 SPEC의 승인이 먼저예요.
- Q3: 왜 문서(docs/) 쪽 깨진 참조는 안 고치나요? → A: docs/ 다섯 곳은 C-676이 지금 추적 해제 중이라 같이 고치면 착지 때 modify/delete 충돌이 나요. C-676이 랜딩하면 docs/는 추적에서 빠지고 참조 스캔은 추적 파일만 읽어서 그 다섯 곳은 사라져요(리더 결정).
- Q4: 승인 뒤 순서는요? → A: src/hook_engine.rs 주석 한 줄 수리 → C-676 랜딩 뒤 새 tip을 line-lease 아래에서 머지 → 참조 스캔이 깨진 참조 0건을 확인 → 영수증과 제출.

## Intent

`src/hook_engine.rs`의 `COMPACTED` 상수 위 주석은 압축(compaction) 뒤 재개된 세션에 상태를 새로 읽으라고 안내하면서 그 원칙의 예로 WORK 라우트의 파일 경로를 인용해요: "`skills/moai/workflows/work.md`". C-700의 이름 변경으로 그 경로는 이제 `skills/moai/workflows/agent.md`이고 주석은 없는 파일을 가리켜요. 이 SPEC은 그 주석 한 줄이 새 경로와 AGENT 라우트를 이름 부르게 고쳐요. 주석은 코드 동작이 아니라 문서예요 — 상수 문자열과 어떤 검사도 바뀌지 않아요.

## Docs

스킬의 세션 재개 안내(hook이 넣어 주는 문단)는 압축 뒤 상태를 새로 읽으라고 말하고, 그 원칙의 예로 라우트 파일의 위치를 인용해요. 라우트 파일의 이름이 바뀌면 주석의 인용도 같이 바뀌어야 사용자 화면의 안내가 실제 파일을 가리켜요.

## Non-goals

- `COMPACTED` 상수 문자열과 그 어떤 검사도 바뀌지 않아요(주석 전용 변경).
- docs/ 아래의 깨진 참조 다섯 곳은 이 SPEC이 다루지 않아요(C-676이 추적 해제하면 스캔에서 사라져요 — 리더 결정).
- 스킬 내용(workflows/agent.md 본문)은 바뀌지 않아요.

## Requirements

- REQ-1: When the card-working route's workflow file is `skills/moai/workflows/agent.md`, the comment above the `COMPACTED` constant in `src/hook_engine.rs` shall name that file and the AGENT route and name no `skills/moai/workflows/work.md`. · failure: none
- REQ-2 (REQ-1): The change shall be comment-only: no constant, string literal of the hook text, test, or behavior may change. · failure: none

## Acceptance

- AC-1 (REQ-1): `skill_references_scan`의 두 검사(`every_current_skill_file_reference_resolves`, `shipped_files_name_only_existing_workflows`)가 C-700의 rename 커밋 위에서 통과해요. 현재는 이 주석이 깨진 참조로 두 검사를 실패시켜요. · verify: `cargo nextest run --locked --offline --test skill_references_scan`
- AC-2 (REQ-2): `src/hook_engine.rs`의 diff가 주석의 경로와 라우트 낱말만 바꿔요(COMPACTED 문자열과 그 검사들은 diff에 없어요). · manual: 감사자가 `git diff`의 해당 파일 변경을 읽어 확인해요.

## Scope

- write: `src/hook_engine.rs`
- write: `.moai/specs/SPEC-20261203-agent-rename-hook-pointer/spec.md`

## Plan

- The user approves this SPEC through the leader (tier 2: `src/hook_engine.rs` is a floor path).
- One comment line in `src/hook_engine.rs` is edited to name `skills/moai/workflows/agent.md` and the AGENT route; `COMPACTED` and its checks stay untouched.
- The proof: `skill_references_scan` green at the head; the audit reads the diff of that one file.

## Risks

- 주석 전용 변경이라 동작 위험이 없어요. 남는 위험은 문구 수준이에요: 새 문장이 AGENT 라우트 이름과 파일 경로를 정확히 반영하는지 감사자가 diff로 확인해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `src/hook_engine.rs`의 포인터 수리는 C-700(이 카드)에서 하고, docs/의 깨진 참조 다섯 곳은 이 카드에서 고치지 않는다 — C-676이 docs/ 추적을 해제하면 참조 스캔이 추적 파일만 읽어 사라진다. | 리더 결정 2026-12-03(C-700 노트 12488에 대한 답) | C-676이 랜딩되지 않으면 이 수리는 보류된다 |

## Result

- 작업: 워크플로 파일 이름 변경(`skills/moai/workflows/work.md` → `skills/moai/workflows/agent.md`)으로 깨진 `src/hook_engine.rs`의 `COMPACTED` 상수 위 주석 두 줄을 새 경로와 AGENT 라우트를 이름 부르게 고쳤어요(커밋 66fc5171141c9a4eb1d5ba75b1c46c1ac5d50504, diff 읽기로 주석 전용 확인).
- 검증: `cargo nextest run --locked --offline --test skill_references_scan`을 2026-12-04T13:38Z에 head 5620980586450a30614a97c6e201382ad80761ea에서 `moai heavy-slot-acquire --name agent-andrew --max 2` 안에서 실행해 `7 tests run: 7 passed, 0 skipped`, exit 0을 받았어요. 전에 이 주석의 깨진 참조로 실패하던 두 검사(`every_current_skill_file_reference_resolves`, `shipped_files_name_only_existing_workflows`)가 이제 통과해요.
- AC-1: met — 위 검증의 참조 스캔이 `7 tests run: 7 passed, 0 skipped`, exit 0으로 통과했어요.
- AC-2: met — `src/hook_engine.rs`의 diff가 주석의 경로와 라우트 낱말만 바꾸는 주석 전용 변경인지 diff 읽기로 확인했어요; 감사자가 다시 확인해요.
- 남은 것: 없어요.
