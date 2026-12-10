---
id: SPEC-20261210-lane-start-primary-checkout
title: "A lane start in the primary checkout is never refused as a done card's worktree"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "사용자 선택(리더 채팅, 위임 결정 131), 결정 로그 166행, 카드 노트 14136: 기본값대로 승인, head 07e439480c795a69ae82891efe539b8af8164760"
  digest: sha256:2d29d3de78a4646e1e3bb52a96eaec6141177625154cc010eaf9aafae5107b34
---

# A lane start in the primary checkout is never refused as a done card's worktree

## Intent

SPEC-20261209-lane-name-resume의 REQ-5가 끝난 카드가 예약 기록한 작업트리에서의 `-a` 시작을 거절하는데, 그 예약 작업트리가 **기본 체크아웃**(클론의 주 작업트리)으로 기록된 프로젝트(mo.ai.kr)에서는 기본 체크아웃에서의 모든 레인 시작이 `cannot start a lane here: C-106 (done)`로 거절돼요(릴리스 빌드 112·113에서 실측). 기본 체크아웃은 레인 시작의 기본 자리이므로 이 거절이 예약 기록과 겹쳐도 막지 않아야 해요.

## Docs

`moai glm -a`를 기본 체크아웃에서 돌리는 사람에게: 끝난 카드의 예약 기록이 기본 체크아웃을 가리켜도 레인은 그대로 시작돼요. 카드 전용 연결 작업트리에서의 시작 거절은 그대로예요. 개념: 주 작업트리는 git이 알려주는 대로 — git-dir이 git-common-dir와 같은 작업트리예요.

## Non-goals

- 연결 작업트리에서의 시작 거절은 그대로예요(카드 전용 작업트리의 오래된 기록은 여전히 막아요).
- `resume_pick::scan`(이어받기 후보 훑기)은 바뀌지 않아요 — 이 SPEC은 시작 거절 판정(`finished_worktree_conflict`)만 다뤄요.
- 제품 동작의 다른 부분(이어받기, 질문, 기록)은 바뀌지 않아요.

## Requirements

- REQ-1: When a launch judges the finished-card worktree conflict and the running folder's git worktree top is the repository's primary checkout — the worktree whose git dir is the git common dir, judged with the repository's own helpers — the judgment shall answer no conflict, so the `-a` start is not refused there.
- REQ-2 (REQ-1): IF the primary-checkout judgment cannot be made, THEN the judgment shall keep today's refusal, which is the safe side.
- REQ-3: When the running folder is a linked worktree that a finished card recorded as its reservation worktree, the launch shall keep today's refusal with the card and its state named · failure: none — the refusal is today's behavior, pinned by the existing tests.

## Acceptance

- AC-1 (REQ-1): RED→GREEN — 오늘은 끝난 카드가 픽스처의 기본 체크아웃을 예약 기록으로 남긴 채 `-a` 드라이런이 거절되고, 수정 뒤에는 거러지지 않고 이름을 계획해요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli resume_pick::`
- AC-2 (REQ-3): 연결 작업트리(done·withdrawn·folded)에서의 시작 거절 테스트가 그대로 통과해요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli resume_pick::`
- AC-3 (REQ-2): 판정에 쓰는 git 호출이 실패하면 오늘의 거절이 그대로예요(코드 경로 무변경) · verify: 코드 판독 — 거절 갈래가 유지되는지

## Scope

- write: `.moai/specs/SPEC-20261210-lane-start-primary-checkout/spec.md`, `src/card/resume_pick.rs`, `tests/launcher_resume_cli.rs`
- read_only: `src/worktree_slot.rs`, `src/lane_registry.rs`, `src/main.rs`
- forbidden: `src/hook*`, `src/audit_clone.rs`, `src/card/cleanup.rs`, `src/program.rs`

## Plan

1. 테스트 먼저: `tests/launcher_resume_cli.rs`의 `resume_pick` 모듈에 기본 체크아웃 비거절 테스트를 더하고(RED), 연결 작업트리 거절 테스트가 유지되는지 확인해요.
2. 수정: `finished_worktree_conflict`가 `worktree_slot::common_dir` → `primary_of` → `same`(기존 헬퍼)으로 주 작업트리를 판정하고, 주 작업트리면 conflict 없음을 답해요. 판정 실패는 오늘의 거절 유지(REQ-2).
3. `cargo fmt --all` 뒤 `check affected --card` 수신증, SPEC Result, submit.

## Risks

- 주 작업트리 판정은 git 호출을 하나 더 해요(빠른 로컬 호출 — 실패 시 안전 쪽 유지).
- 기본 체크아웃을 예약 작업트리로 기록한 오래된 done 카드는 이제 아무것도 거절하지 않아요 — 그것이 이 SPEC의 목적이에요.

## Interview

- none: 모든 기본값은 리더 디스패치(2026-12-10 06:39 KST)가 정했어요 — 기본 체크아웃 비거절, 판정 불가 시 안전 쪽, 연결 작업트리 거절 유지.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 기본 체크아웃(실행 폴더 = primary_of(common_dir))에서는 끝난 카드 예약 기록이 있어도 거절하지 않아요 | 리더 디스패치 기본값(2026-12-10 06:39 KST); 기본 체크아웃은 레인 시작의 기본 자리예요(mo.ai.kr 사건) | 검사를 다시 거절로 되돌려요 |
| D-2 | 주 작업트리 판정은 기존 헬퍼(common_dir·primary_of·same)로 하고, 판정 실패 시에는 안전 쪽(오늘의 거절)을 유지해요 | 리더 디스패치 기본값; "git이 알려주는 대로", "판정을 못 하면 안전 쪽" | 자체 판정으로 바꿔요 |
| D-3 | 연결 작업트리의 거절은 그대로 유지해요 | 리더 디스패치 기본값; 카드 전용 작업트리의 오래된 기록은 여전히 막을 가치가 있어요 | 기본 체크아웃과 함께 거절을 풀어요 |

## Result

- 수정 head: `3ffc824bb8d052973956ad6473f04c2d5984f6bc` (브랜치 `spec/lane-start-primary-checkout-20261210`, base `341e4a3e1fb3`). 변경은 `src/card/resume_pick.rs`(주 작업트리 스킵)와 `tests/launcher_resume_cli.rs`(새 테스트 1개)뿐이에요.
- AC-1: met — RED 먼저 확인: 수정 전 나무에서 `cargo nextest run --locked --offline --test launcher_resume_cli resume_pick::a_start_in_the_primary_checkout_is_not_refused`가 1 failed(오늘의 거절). 수정 뒤 같은 대상이 PASS로.
- AC-2: met — 연결 작업트리 거절 테스트 3개(`a_start_in_a_done_cards_worktree_is_refused_and_another_folder_starts`, `a_start_in_a_withdrawn_cards_worktree_is_refused`, `a_start_in_a_folded_cards_worktree_is_refused`)가 GREEN에서 그대로 통과. `resume_pick::` 전체 11 passed.
- AC-3: met — 코드 판독(커밋 `3ffc824bb8d0`): 판정은 `common_dir(...).ok()` → `primary_of(...).ok()` 체인이라 git 호출이 실패하면 `primary`가 `None`이고 `is_some_and`가 거짓 — 기존 거절 갈래가 그대로 남아요.
- 검증: `env -u CLAUDE_CODE_SESSION_ID moai check affected --card 341e4a3e1fb35a204428fee4a1f0c5d96c2affcf..3ffc824bb8d052973956ad6473f04c2d5984f6bc` → `check-affected base=341e4a3e1fb3 head=3ffc824bb8d0 targets=25 scans=listed:16 selection=card card_by=module:card_resume_pick,units:card::resume_pick test-threads=5 diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0 test=0 scan_s=12s fast_s=98s slow_s=55s result=PASS`, 수신증 `target/check-affected-3ffc824bb8d0`, 재사용 줄 없음.
- 남은 것: 카드 기준 4(설치본에서 mo.ai.kr 기본 체크아웃 `--dry-run` 비거절)는 리더가 새 빌드 설치 뒤 확인하는 몫이라 레인 증거 밖이에요.
