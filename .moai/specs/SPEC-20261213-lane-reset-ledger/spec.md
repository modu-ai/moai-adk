---
id: SPEC-20261213-lane-reset-ledger
title: "NeXT-Flow에서 lane-safe-to-reset이 장부로 판정하게 하기"
status: approved
revision: 2
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "카드 결정 노트 14985와 결정 기록 309행(리더 기록): 2026-12-13 19:11 KST에 사용자가 리더 채팅 질문에서 '승인 (Recommended)' 를 골랐어요. 레인은 옮기기 전에 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:a5a9b02da46da90bf53c8b57e2c52d2e9b55105191cbc8a461f734d78363a41b"
---

# NeXT-Flow에서 lane-safe-to-reset이 장부로 판정하게 하기

## Intent

GitHub 이슈 #3247이에요. `moai lane-safe-to-reset`은 레인을 `/clear` 하거나 일을 다른 레인에 넘기기 전의 안전 확인인데, `NeXT-Flow` 프로젝트에서는 판정을 못 해요. 코드 읽기(`b794f838ba`)로 확인한 원인은 셋이에요. 열린 claim을 GitHub 검색으로만 읽어요(`src/lane_reset.rs:203`). 레인 워크트리를 폴더·브랜치 이름과 `--session-cwd`로만 찾고 장부와 세션 레지스트리를 보지 않아요. 원격 추적 ref에 없는 커밋을 미저장으로 세는데(`:427-432`) `NeXT-Flow`는 카드 브랜치를 push하지 않아요. 이 SPEC은 `NeXT-Flow`에서 장부로 판정하게 하고, GitHub 방식 프로젝트의 검색어를 고쳐요.

## Docs

`NeXT-Flow`(`next-flow`, `m-flow`) 프로젝트에서 `moai lane-safe-to-reset <project> --lane <이름> --screen-jobs <n>`은 GitHub을 부르지 않아요.

- 레인의 세션은 세션 레지스트리에서 그 이름의 항목(`session`, `previous_sessions`)으로 찾아요. 항목이 없으면 `unknown`이에요.
- 레인의 카드는 그 세션이 잡은 예약이에요. 워크트리는 예약과 레지스트리 기록으로도 찾아서 `--session-cwd`가 없어도 돼요.
- 커밋은 통합 브랜치 팁에 없는 것만 `unlanded`로 세요. 랜딩 전에 제출한 카드의 커밋도 세요.
- 리뷰에 있지 않은 열린 카드는 재개 노트가 있어야 해요. 카드 노트의 첫 줄이 `moai-resume:` 또는 `LANE-BLOCKED`로 시작하고 그 레인의 세션이 쓴 것이에요.
- 읽지 못한 사실이 있으면 `safe`가 아니라 `unknown`이에요.

GitHub 방식 프로젝트의 답은 그대로이고 검색어에 `is:issue`가 붙어요.

## Non-goals

- 다른 GitHub 검색(`src/claim_expired.rs`, `src/lane_next.rs`)의 검색어.
- 레인 지침에 `moai-resume:` 작성 절차를 더하는 것(후속).
- 장부·레지스트리에 쓰는 것. 이 명령은 읽기만 해요.
- squash 머지 판정. `NeXT-Flow`의 랜딩은 head를 부모로 남겨요.

## Interview

- Q1: `SPEC-20261213-lane-reset-ledger` revision 1을 승인할까요? 리더 채팅의 질문이에요. Decisions 표의 D-1부터 D-5까지는 따로 묻지 않았고 승인 대상에 든 추천안 그대로예요. -> A: '승인 (Recommended)' (2026-12-13 17:22 KST, 결정 기록 305행, 노트 14961)
- Q2: 리뷰 지적 B1~B3을 고치는 revision 2를 승인할까요? 리더 채팅의 질문이에요. REQ-3, REQ-5, REQ-7과 D-3이 바뀌어요. -> A: '승인 (Recommended)' (2026-12-13 19:11 KST, 결정 기록 309행, 노트 14985)

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: Where the work flow is NeXT-Flow, the lane reset check shall judge the lane's cards from the card ledger and the session registry without a GitHub request.
- REQ-2 (REQ-1): IF the profile, the ledger, the registry or a reservation's worktree cannot be read, THEN the lane reset check shall answer `unknown` naming it.
- REQ-3: Where the work flow is NeXT-Flow, the lane reset check shall find the worktrees of every reservation its sessions ever held and of its registry entries without a session folder.
- REQ-4: Where the work flow is NeXT-Flow, the lane reset check shall report each open card outside review that has no resume note of the lane.
- REQ-5: Where the work flow is NeXT-Flow, the lane reset check shall count as unsaved each commit of the lane's worktrees and reserved branches that the integration tip does not hold.
- REQ-6 (REQ-5): IF the integration tip or a commit count cannot be read, THEN the lane reset check shall answer `unknown` without falling back to remote-tracking refs.
- REQ-7: IF a card that is not done, held by a session that no registry entry names, has unsaved work at its worktree or branch, or is active with a running lease, THEN the lane reset check shall answer `unknown`.
- REQ-8: Where the work flow is not NeXT-Flow, the lane reset check shall keep its GitHub reading and its remote-tracking basis.
- REQ-9: The claim search of the GitHub path shall qualify its query with `is:issue`.

## Acceptance

- AC-1 (REQ-1): 재개 노트가 있는 깨끗한 레인이 `safe`이고 가짜 `gh`의 호출 기록이 비어 있어요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_a_clean_lane_is_safe_from_the_ledger_without_github`
- AC-2 (REQ-1, REQ-4): 재개 노트가 없거나(`take:` 노트만 있거나), 커밋 안 된 변경이나 stash가 있으면 `not_safe`예요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_a_missing_note_or_left_work_is_not_safe`
- AC-3 (REQ-3): 이름에 레인이 없는 워크트리를 `--session-cwd` 없이 찾고, 예약을 놓은 뒤에도 찾아요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_the_ledger_and_registry_find_the_lanes_worktrees`
- AC-4 (REQ-5): push하지 않았지만 랜딩된 커밋은 0이고, 랜딩 안 된 커밋 하나는 finding이에요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_landed_commits_are_saved_and_unlanded_ones_are_not`
- AC-5 (REQ-2, REQ-6): 장부 없음, 레인 항목 없음, 깨진 레지스트리 항목, 깨진 profile, 없는 브랜치, 없는 워크트리, 없는 통합 팁은 각각 `unknown`이에요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_a_fact_that_cannot_be_read_is_unknown`
- AC-6 (REQ-7): 레지스트리에 없는 세션이 임대가 남은 카드를 잡았거나, 임대는 지났지만 워크트리가 dirty면 `unknown`이에요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_a_card_held_by_an_unregistered_session_is_unknown`
- AC-7 (REQ-4): 랜딩된 리뷰 카드는 노트가 필요 없고 레인 상태는 `waiting`이에요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_a_submitted_card_waits_and_needs_no_note`
- AC-8 (REQ-8): 기존 GitHub 경로 테스트가 고치지 않은 채 통과해요 · verify: `cargo test --locked --offline --test lane_safe_to_reset --test leader_round_cli`
- AC-9 (REQ-9): 검색 URL에 `is%3Aissue`가 있어요 · verify: `cargo test --locked --offline --lib claims_are_read_by_one_search_and_one_comment_read_per_thread_with_gets_only`
- AC-10 (REQ-1): 상태 문장이 카드를 말하고 기존 상태 단위 테스트는 그대로예요 · verify: `cargo test --locked --offline --lib lane_state::`
- AC-11 (REQ-8): HOME 호출 스캔과 orca 선택 테스트가 통과해요 · verify: `cargo test --locked --offline --test home_write_scan --test orca_optional_3005`
- AC-12 (REQ-7): 레지스트리에 없는 세션의 리뷰 카드에 랜딩 안 된 커밋이 있으면 `unknown`, 랜딩됐으면 `unknown`이 아니에요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_a_submitted_card_of_an_unregistered_session_with_unlanded_work_is_unknown`
- AC-13 (REQ-5): 예약 워크트리가 다른 브랜치를 체크아웃해도 예약 브랜치의 랜딩 안 된 커밋과 stash가 `not_safe`예요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_the_reserved_branch_is_counted_when_the_worktree_shows_another`
- AC-14 (REQ-3): 레인이 dirty 워크트리를 두고 놓은 카드를 다른 레인이 다른 워크트리로 잡아도 그 옛 워크트리가 `not_safe`예요 · verify: `cargo test --locked --offline --test lane_safe_to_reset next_flow_every_past_reservation_of_the_lane_is_checked`

## Scope

- write: `src/lane_reset.rs`
- write: `src/lane_state.rs`
- write: `src/ops/lane_safe_to_reset.rs`
- write: `tests/lane_safe_to_reset.rs`
- write: `.moai/specs/SPEC-20261213-lane-reset-ledger/spec.md`
- read-only: `src/lane_registry.rs`, `src/ledger/reservation.rs`, `src/card/landed.rs`, `src/profile.rs`, `src/ops/leader_round.rs`
- forbidden: `tests/areas.toml`, `src/lib.rs`

테스트는 임시 저장소와 임시 HOME만 써요. 실제 장부와 상태 폴더는 읽지도 쓰지도 않아요.

## Plan

1. 실패 테스트(`next_flow_*`)를 `tests/lane_safe_to_reset.rs`에 먼저 써요.
2. `src/lane_reset.rs`: 검색어에 `is:issue`를 붙여요. 흐름 판정(worktree의 profile, 없으면 주 체크아웃의 것)을 더해요.
3. `src/lane_reset.rs`: 장부·레지스트리로 레인의 세션·카드·워크트리를 찾고, `unlanded`를 세고, 재개 노트와 고아 예약 규칙을 적용해요.
4. `src/lane_state.rs`: 카드 말로 상태를 내는 함수를 더해요. 기존 `classify`는 그대로예요.
5. `src/ops/lane_safe_to_reset.rs`: `NeXT-Flow`면 GitHub 읽기를 건너뛰고 도움말을 고쳐요.
6. 카드 체크를 돌려요.

## Risks

- 처음에는 `NeXT-Flow` 레인이 `not_safe`로 읽히는 일이 많아요. `moai-resume:`를 쓰라는 지침이 아직 없어서, finding 문장이 그 형식을 알려 줘요.
- GitHub 422의 원인은 확인하지 못했어요. 지금 토큰으로는 `is:issue` 없는 검색이 200이었어요(2026-12-13). `is:issue`는 claim이 이슈에만 달리므로 결과를 줄이지 않아요.
- `leader-round`도 이 확인을 부르므로 `NeXT-Flow`에서는 장부를 읽어요.
- 레인 이름이 든 분리된 리뷰 워크트리가 다른 레인의 랜딩 안 된 head에 있으면 `not_safe`예요. 안전한 쪽이에요.
- 설치된 `moai`는 랜딩 뒤 녹색 팁에서 다시 설치해야 바뀌어요.
- revision 2부터는 레지스트리에 없는 세션이 잡은 리뷰 카드에 랜딩 안 된 커밋이 있으면, 그 head가 랜딩되거나 레지스트리 항목이 고쳐질 때까지 모든 레인이 `unknown`이에요. 2026-12-13 리뷰에서 그런 카드가 실제로 있다고 확인됐어요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 재개 노트는 첫 줄이 `moai-resume:` 또는 `LANE-BLOCKED`인 카드 노트예요 | 레인 추천. 아무 report 노트나 인정하면 `take:` 노트가 통과시켜요 | 조건 완화 |
| D-2 | 제출했지만 랜딩 전인 head의 커밋도 `unlanded`로 세요 | 카드 기준 3("랜딩 안 된 커밋은 세요") | READY head까지 건너뛰게 고침 |
| D-3 | 레지스트리에 없는 보유자의 done이 아닌 카드는 미저장이 있으면 `unknown`(active는 임대가 남아도 `unknown`), 아니면 `unattributed`에 적어요 | revision 1의 리뷰 지적. active만 보면 그 세션의 리뷰 카드에 남은 랜딩 안 된 커밋이 `safe`로 읽혀요 | active만 보도록 되돌림 |
| D-4 | 카드 말의 상태 문장을 위해 `src/lane_state.rs`를 범위에 더해요 | 그대로 쓰면 카드에 "#번호"와 "pull request"를 말해요 | 함수 제거 |
| D-5 | 흐름이 읽히지 않으면 `unknown`, profile이 어디에도 없으면 GitHub 경로예요 | 레인 추천. 기존 픽스처와 GitHub 프로젝트의 동작을 지켜요 | 판정 함수 수정 |

## Result

구현 커밋은 `150d93df6e`(브랜치 `spec/lane-reset-ledger-20261213`, 베이스 `b794f838ba644a68a7fc1ad2038cf9be40c245ac`)예요. 이 커밋은 `src/lane_reset.rs`, `src/lane_state.rs`, `src/ops/lane_safe_to_reset.rs`, `tests/lane_safe_to_reset.rs`를 바꿨어요.

그 커밋의 트리에서 heavy 슬롯을 잡고 아래 명령을 돌렸어요. 종료 코드 0, 107개 실행에 107개 통과였고 `next_flow_*` 테스트 일곱 개가 모두 들어 있어요. Acceptance의 verify 명령은 `cargo test` 형태이고, 실제 실행은 `cargo nextest run`이었어요. `cargo fmt --all`과 `git diff --check`는 깨끗했어요.

`cargo nextest run --locked --offline --no-fail-fast --test lane_safe_to_reset --test leader_round_cli --test home_write_scan --test orca_optional_3005 --test state_folder_literal_scan`

- AC-1: met — 위 실행에서 `next_flow_a_clean_lane_is_safe_from_the_ledger_without_github` 통과.
- AC-2: met — 위 실행에서 `next_flow_a_missing_note_or_left_work_is_not_safe` 통과.
- AC-3: met — 위 실행에서 `next_flow_the_ledger_and_registry_find_the_lanes_worktrees` 통과.
- AC-4: met — 위 실행에서 `next_flow_landed_commits_are_saved_and_unlanded_ones_are_not` 통과.
- AC-5: met — 위 실행에서 `next_flow_a_fact_that_cannot_be_read_is_unknown` 통과.
- AC-6: met — 위 실행에서 `next_flow_a_card_held_by_an_unregistered_session_is_unknown` 통과.
- AC-7: met — 위 실행에서 `next_flow_a_submitted_card_waits_and_needs_no_note` 통과.
- AC-8: met — 위 실행에서 `lane_safe_to_reset`와 `leader_round_cli` 통과. 구현 커밋은 `tests/lane_safe_to_reset.rs`에 줄을 더하기만 했고 `leader_round_cli`는 바꾸지 않았어요.
- AC-9: not_run — `src/lane_reset.rs`의 검색 URL 핀에 `is%3Aissue`를 넣었지만 lib 테스트를 아직 안 돌렸어요.
- AC-10: not_run — lib 테스트를 아직 안 돌렸어요. `src/lane_state.rs`에는 `cards_are_read_by_the_same_table_in_card_words`를 더했고 기존 테스트 줄은 바꾸지 않았어요.
- AC-11: met — 위 실행에서 `home_write_scan`와 `orca_optional_3005` 통과.

이 절을 쓰는 시점에 lib 테스트, clippy, guard mutant, 카드 체크는 `not_run`이에요. 카드 체크와 guard mutant 결과는 카드의 READY 노트에 기록해요.

계획과 다르거나 더해진 점이에요.

- 코드를 쓰기 전에 실패(red) 실행을 관찰하지 않았어요. 부하 때문에 heavy 슬롯이 가득 차 있었어요.
- 카드 노트는 추가만 할 수 있어서, `next_flow_a_missing_note_or_left_work_is_not_safe`는 노트를 고치지 않고 예약의 `acquired_at`을 옮겨요. 단언은 그대로예요.
- 검토에서 찾은 빈틈을 고쳤어요. 레지스트리에 없는 보유자의 `expired_candidate` 예약도 active 카드를 아직 잡은 것으로 봐요(단언 하나 추가). `unknown`이 되는 조건은 REQ-7 그대로예요.
- 재개 노트는 레인이 카드를 지금까지 끊김 없이 잡기 시작한 뒤에 쓴 것만 인정해요(`src/lane_reset.rs`의 `resume_note`). Docs와 Requirements에는 이 조건이 적혀 있지 않아요.

확인하지 못한 것이에요.

- GitHub 이슈 #3247의 HTTP 422 원인. `is:issue`를 뺀 같은 검색어는 지금 토큰으로 200(total_count 0)이었고, 읽은 공식 문서에서 `is:issue`가 필수라는 설명은 찾지 못했어요. `is:issue`는 SPEC이 요구한 예방 조치예요.
- `next_flow_*` 테스트는 `#[cfg(unix)]`라서 Windows 동작은 확인하지 않았어요.

### revision 2 수정

revision 1의 head는 독립 리뷰에서 FAIL이었어요. 랜딩 안 된 작업이 있는데 `safe`가 나오는 길이 셋이었고, `00cd384716`에서 고쳤어요.

- B1: 레지스트리에 없는 보유자의 카드를 `done`만 빼고 모두 봐요(REQ-7). 임대만으로 `unknown`이 되는 것은 active 카드예요.
- B2: 예약 워크트리가 다른 브랜치나 detached 상태면 예약 브랜치의 커밋과 stash를 세요(REQ-5). 예약 브랜치가 다른 워크트리에 체크아웃돼 있으면 그 워크트리를 검사해서 커밋 안 된 파일도 세요. 이 마지막 경우는 수정 중에 찾았어요.
- B3: 레인 세션이 가졌던 모든 예약 행의 워크트리와 브랜치를 봐요(REQ-3).

AC-12~14의 테스트는 수정 전 코드에서 실패하는 것을 확인한 뒤 고쳤어요. 다른 워크트리 단언(AC-13 테스트 끝)도 수정 전에 실패했어요. revision 2의 verify 명령, 카드 체크, guard mutant 결과는 카드의 READY 노트에 기록해요. 위 AC-9·10의 `not_run`은 revision 1을 쓴 시점 기준이에요.

더 보수적으로 바뀐 점이 있어요. 레인의 옛 워크트리를 다른 레인이 다시 쓰면 그 작업이 이 레인에도 세져요(`not_safe` 쪽).
