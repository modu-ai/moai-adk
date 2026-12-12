---
id: SPEC-20261210-spec-approve
title: "SPEC 승인을 명령 하나로: moai spec approve"
status: approved
revision: 1
created: 2026-12-10
branch: task/spec-approve-20261210
approval: {by: user, at: 2026-12-10, basis: "사용자 결정 202-3(SPEC 승인을 명령 하나로; 리더 USER-DECISION 노트 14271, 결정 로그 203행)", digest: "sha256:cc8fdfb73dea52a61bf312e97e571202eb4d7283fa1fc95992b9519e0c5c5cd5"}
---

# SPEC 승인을 명령 하나로: moai spec approve

## Intent

레인의 결정 요청 140건 중 74건(53%, 장부 7일)이 SPEC 승인 왕복이었어요. 지금 절차는 다섯 단계(초안 커밋 → 리더가 `moai spec show`로 digest 직접 읽기 → 결정 로그 한 줄 → USER-DECISION 노트 → 레인이 승인 블록을 손으로 옮겨 적고 커밋)이고, 옮겨 적는 단계에서 digest가 어긋나면 승인이 무효가 돼요. 명령 하나가 digest 재계산·노트·결정 로그·승인 블록을 한 번에 처리해 왕복과 손 복사를 없애요.

## Docs

none: 제품 명령 하나가 생기는 일이에요. 사용자 문서나 README의 동작은 바뀌지 않고, 결정 로그의 표 형식은 지금 명령(`decision append`)이 쓰는 것과 같아요.

## Non-goals

- 승인 기록 권한의 변경. 리더 세션만 쓸 수 있고 사용자 결정 근거가 필수라는 지금 게이트는 그대로예요(피어 메시지는 승인이 아님).
- 결정 로그 파일 경로의 변경. 이 저장소의 설정된 경로(`docs/decisions-2026-11-08.md`)를 그대로 쓰고, 명령은 지금의 `decision append` 해석을 재사용해요.
- 승인 블록 형식의 변경. frontmatter의 `approval:` 한 줄과 digest 도메인(`approval@2`)은 지금 `moai spec show`가 읽는 것과 같아요.

## Requirements

- REQ-1: `moai spec approve <SPEC-ID> --card <card> --head <40 hex> --digest <sha256:…> --decision <basis>` shall recompute the SPEC's `approval_digest` from the file as of `--head` and proceed only when it equals `--digest`. · failure: on a mismatch the command refuses, prints both values, and writes nothing — no note, no log row, no block.
- REQ-2 (REQ-1): IF the digests match, THEN one invocation shall write all three records — the `USER-DECISION` note on the card (naming the card, the digest and the decision basis), one row appended to the user-decisions log, and the approval block text in its answer for the lane to insert with `moai spec approve --apply <SPEC-ID>`, which writes the block into the SPEC file in the working tree. · failure: a failure of any one write aborts the rest with their states named, and `--apply` refuses when the working tree's digest no longer matches the recorded one.
- REQ-3 (REQ-1): IF the calling session is not the registered leader, or `--decision` is missing, THEN the command shall refuse before recomputing anything. · failure: none — the gate runs first, so a non-leader invocation writes nothing and learns nothing about the digest state.

## Acceptance

- AC-1 (REQ-1): 같은 head에서 계산한 digest와 같은 값이면 세 기록이 써지고, 다른 값이면 두 digest를 출력하며 카드·로그·SPEC 어디에도 써지지 않는다 · verify: `cargo nextest run --locked --offline --test spec_approve_cli`
- AC-2 (REQ-2): `--apply`가 승인 블록을 작업트리 SPEC에 넣고, 블록 삽입 후 `moai spec show`의 approval_digest가 승인 때의 값과 같다 · verify: `cargo nextest run --locked --offline --test spec_approve_cli`
- AC-3 (REQ-3): 리더가 아닌 세션과 `--decision` 없는 호출은 재계산 전에 거절된다(guard-mutant 대상) · verify: `cargo nextest run --locked --offline --test spec_approve_cli`

## Scope

- write: `src/spec.rs` (the `spec approve` and `spec approve --apply` subcommands)
- write: `src/spec_doc.rs` (the digest recomputation from a git object, if the in-tree reader is not enough)
- write: `src/main.rs` (subcommand wiring; a profile shared file, written through `moai card line-lease`) — not changed: the wiring went into `src/ops/spec.rs`
- write: `src/ops/spec.rs` (the `Action::Approve` registration that replaced the `src/main.rs` wiring)
- write: `tests/spec_approve_cli.rs`
- read-only: `src/ops/decision_append.rs` internals reused for the log row
- forbidden: any change to the approval gate's authority rules, `.github/**`, remote settings

## Plan

1. `spec approve`(리더 게이트 → digest 재계산·비교 → 노트·로그·블록)와 `spec approve --apply`(작업트리 SPEC에 블록 삽입)을 순서로 구현해요.
2. AC-1~AC-3의 CLI 테스트를 먼저 써서 레드를 관측한 뒤 그린으로 만들어요(leader 게이트와 digest 불일치는 guard-mutant로 하나씩 검증).
3. Windows 실측은 다음 세 OS 측정에서; 그 전까지 not_run.

## Risks

- 승인 경로라 게이트를 약화하는 어떤 지름길도 FAIL이에요. 리더 게이트와 digest 불일치 거절 각각을 guard-mutant로 관측해요.
- decisions-log의 동시 쓰기: 지금 `decision append`의 파일 잠금을 재사용해요.

## Interview

- Q1: SPEC 승인의 digest 재계산·USER-DECISION 노트·결정 로그·승인 블록을 명령 하나로 묶는 이 SPEC을 승인하나요? → A: 승인(사용자 결정 202-3, 결정 로그 203행 — USER-DECISION 노트 14271의 digest가 이 head에서 같음).

## Result

- 구현(head `6e37da1107de0a498cb99248f821c5bace7125b8`, base `12a3d11f1748f94ace3acc767d4e235f054c8334`): `src/ops/spec.rs`에 `Action::Approve`(digest 불일치 시 `--decision` 없는 호출은 clap 사용법 거절로 먼저 걸림)를 더하고 `src/spec.rs`에 승인 모듈을 새로 썼어요 — 리더 게이트(등록된 리더 항목이 호출 세션을 이름하는지, 재계산 전에 실행) → `git show`로 head의 SPEC을 읽어 approval@2 digest 재계산 → 불일치 시 두 값을 출력하고 아무것도 쓰지 않음 → 일치 시 `decision_log::append` 행 + 카드 USER-DECISION 노트(작성자는 리더 항목 이름) + 답에 승인 블록. `--apply`는 카드 링크로 노트를 찾아 작업트리 SPEC의 frontmatter 닫는 울타리 앞에 블록을 넣고, 트리 digest가 움직였으면 거절하며, 두 번째 호출은 applied:false예요. `src/main.rs`·`src/spec_doc.rs` 변경 없음(연산 레지스트럴 해소, digest 코드 재사용).
- 검증: `cargo nextest run --locked --offline --no-fail-fast --test spec_approve_cli` 7/7 통과(AC-1 두 개, AC-2 셋, AC-3 두 개 + 카드 링크 조회), 기존 `spec_cli` 21/21 유지, `cargo clippy --locked --offline --lib --test spec_approve_cli -- -D warnings` 클린, `cargo fmt --all` 적용. 가드 뮤턴트 두 개 관측: 리더 게이트 반전 → `ac3_a_non_leader_is_refused_before_any_recompute` 실패 exit 100, digest 비교 반전 → `ac1_a_mismatch_prints_both_digests_and_writes_nothing` 실패 exit 100(뮤턴트 후 바이트 복원 확인). Windows 실측은 다음 세 OS 측정까지 not_run(테스트 파일은 #![cfg(unix)]).
- 후속 슬라이스(감사 PASS 뒤 리더 지시, 같은 브랜치 위): ① 결정 로그가 HEAD에서 추적되지 않으면(이 저장소는 `/docs/`를 git에서 빼요) `decision append` 경로 대신 작업 사본 파일의 표 끝에 행 한 줄을 임시 파일 교체로 덧붙이고 답의 `log.mode`가 `applied-untracked`예요 — 추적되는 로그는 지금 경로 그대로예요. ② 리더 게이트는 `card land-batch`와 같이 항목의 현재 세션만 받아요(`previous_sessions` 제거). `--decision` 한 줄 칸은 그대로예요. 검증: `spec_approve_cli`·`spec_cli`·`state_folder_literal_scan` 46/46 통과(새 테스트 `ac1_an_untracked_log_still_writes_the_row_to_the_working_copy`, `ac3_an_earlier_leader_session_is_refused_like_any_peer`), 가드 뮤턴트 관측: 게이트에 `previous_sessions`를 다시 받게 함 → `ac3_an_earlier_leader_session_is_refused_like_any_peer` 실패 exit 100(복원 확인). 새 untracked 테스트의 구현 전 레드는 이번 실행에서 관측하지 못했어요(not_run).
