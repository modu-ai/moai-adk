---
id: SPEC-20261218-target-output-clean
title: "card reclaim·submit·ended-holders·rescue가 untracked target/ 산출물을 작업으로 세지 않아요"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 11:36 KST): 'A 승인 (Recommended)' — SPEC 1판 그대로(루트 target/ 미추적만 도구 캐시, 관리 .gitignore 변경 없음)", digest: "sha256:5c08332f3333b6483d72c90f461f8c4196eb33dba3302acfa8ef03d44d5b994e"}
---

# card reclaim·submit·ended-holders·rescue가 untracked target/ 산출물을 작업으로 세지 않아요

## Intent

관리 .gitignore에 `target/`가 없는 프로젝트(Rust가 아닌 프로젝트)에서는 `moai check affected`와 랜딩 묶음이 만든 `target/check-affected-<head12>/summary.txt`, `target/land-batch/…` 로그가 미추적으로 남아요. 그러면 `card reclaim`·`card submit`·`card stats --ended-holders`가 "커밋하지 않은 변경"이라며 막고, `card rescue`는 그 산출물을 브랜치에 커밋해요. 깨끗함 판정이 이미 `.moai/state/`의 미추적 파일은 캐시로 보고 무시된 `target/`는 재생성 가능으로 보므로(`is_regenerable_ignored`), 미추적 `target/`도 같은 규칙으로 맞춰요. 관리 .gitignore는 바꾸지 않아요: 사용자 파일이 무시 목록에 끌려 들어가고 이미 만든 프로젝트에는 닿지 않기 때문이에요.

## Docs

none: 바뀌는 것은 막힘 판정뿐이에요. 사용 방법과 출력 형식은 그대로예요.

## Requirements

- REQ-1: When 워크트리의 `git status`가 미추적(`??`) 항목을 `target/` 아래에서만 보고하면, the 깨끗함 판정(`is_tool_cache_entry`) shall 그 항목을 도구 캐시로 보고 작업으로 세지 않아요.
- REQ-2 (REQ-1): IF 항목이 변경된 추적 파일이거나 `target/` 밖의 미추적 파일이거나 이름만 `target/`와 닮은 경로(`target-x/…`, `sub/target/…`)이면, THEN the 판정 shall 그것을 작업으로 세요.
- REQ-3: When `card submit`이 워크트리의 깨끗함을 읽으면, the 명령 shall REQ-1의 판정과 같은 함수로 도구 캐시 항목을 걸러내요.
- REQ-4 (REQ-3): IF 걸러내고도 항목이 남으면, THEN the 명령 shall 남은 항목만 이름으로 거절해요.
- REQ-5: When `card rescue`가 미커밋 변경을 커밋하면, the 명령 shall `target/` 아래 미추적 파일을 커밋에 넣지 않아요 · failure: none — REQ-1의 판정을 그대로 쓰는 읽기 경로예요.

## Acceptance

- AC-1 (REQ-1, REQ-2): 판정 함수가 `?? target/check-affected-abc/summary.txt`와 `?? target/land-batch/x.log`를 캐시로, ` M target/x`·`?? src/a.rs`·`?? target-x/a`·`?? sub/target/a`를 작업으로 봐요 · verify: `cargo test --lib early_reclaim::tests::an_untracked_target_file_is_a_cache`
- AC-2 (REQ-3, REQ-4): .gitignore에 `target/`가 없는 픽스처에서 `target/` 산출물만 남은 워크트리는 `card submit`을 통과하고, 그 옆에 다른 미추적 파일이 있으면 그 파일 이름만 거절돼요 · verify: `cargo test --test card card_submit_cli::a_target_output_does_not_dirty_the_tree`
- AC-3 (REQ-1, REQ-5): 같은 픽스처에서 `card reclaim`과 `card stats --ended-holders`가 깨끗하다고 보고, `card rescue`가 만든 커밋에 `target/` 파일이 없어요 · verify: `cargo test --test card card_reclaim_early_cli::a_target_output_is_not_uncommitted_work`
- AC-4 (REQ-2): 변경된 추적 파일과 `target/` 밖 미추적 파일의 거절은 그대로예요 · verify: `cargo test --test card card_reclaim_early_cli`

## Scope

- write: `src/card/early_reclaim.rs`
- write: `src/card/submit.rs`
- write: `src/card/rescue.rs`
- write: `tests/card/card_submit_cli.rs`
- write: `tests/card/card_reclaim_early_cli.rs`
- write: `tests/card/card_rescue_cli.rs`
- write: `.moai/specs/SPEC-20261218-target-output-clean/spec.md`

## Plan

1. `is_tool_cache_entry`에 미추적 `target/` 접두를 더하고 단위 테스트를 써요.
2. `card submit`의 깨끗함 검사가 같은 함수로 거른 뒤 남은 항목만 거절해요.
3. 비Rust 픽스처(.gitignore에 `target/` 없음)로 submit·reclaim·ended-holders·rescue 테스트를 써요.
4. 뮤턴트: 접두 한 줄을 지우면 AC-1이, submit의 필터를 지우면 AC-2가 실패해야 해요.

## Interview

- none: 리더의 카드 본문과 사용자의 승인 질문(A안)이 결정을 이미 담고 있어요.

## Result

- 바꾼 쪽은 깨끗함 판정이에요(`is_tool_cache_entry`): 루트 `target/` 아래 미추적 항목을 도구 캐시로 봐요. 관리 .gitignore는 바꾸지 않았어요. 사용자 파일이 무시 목록에 끌려 들어가지 않고 이미 만든 프로젝트에도 적용돼요.
- `card submit`은 같은 함수로 거른 뒤 남은 항목만 거절해요. reclaim과 ended-holders는 이미 그 함수를 쓰는 읽기 경로라서 코드 변경 없이 고쳐져요.
- 구현 중에 `card rescue`가 읽기 판정과 별도의 제외 목록(`git add -A -- . :(top,exclude)…`)으로 스테이징한다는 것이 새 테스트로 드러났어요. 그래서 `src/card/rescue.rs`에 `:(top,exclude)target/` 한 줄을 더했고 SPEC Scope에 두 파일(rescue.rs, card_rescue_cli.rs)을 보탰어요. 승인된 요구사항(REQ-5)의 범위 안이에요.
- 알려진 한계: 추적 중인 `target/` 파일의 변경은 읽기 판정에서는 작업이지만 rescue의 제외 목록에는 걸려 커밋되지 않아요(`.moai/state/`와 같은 기존 비대칭이에요).
- 테스트: `cargo test --lib an_untracked_target_file`, `cargo test --test card -- a_target_output`(세 개).
