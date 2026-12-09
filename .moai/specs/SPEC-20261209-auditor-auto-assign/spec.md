---
id: SPEC-20261209-auditor-auto-assign
title: "리뷰어가 규칙대로 자동 배정돼요: 예약을 가진 적 없고 커밋을 쓰지 않은 쉬는 레인"
status: approved
revision: 1
created: 2026-12-09
branch: spec/auditor-auto-assign-20261209
approval: {by: user, at: 2026-12-09, basis: "리더의 USER-DECISION 노트와 결정 로그 130: 사용자가 기본값대로 승인했어요(Q1~Q3). 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 같은 head 414c3752e4에서 `moai spec show`로 같은 값을 읽어 확인하고 옮겨 적었어요.", digest: "sha256:6519ab621b3c52a115d9a52fbe53c5fdcd573f8701ca61bfd2272f87451fbdb3"}
---

# 리뷰어가 규칙대로 자동 배정돼요: 예약을 가진 적 없고 커밋을 쓰지 않은 쉬는 레인

## Intent

리뷰어 배정 규칙은 정해져 있는데 리더가 손으로 해요. 그래서 제출(READY)에서 배정까지 P90이 183.6분이었고(2026-11-25 뒤 랜딩된 279장, 조사 에이전트 측정), 2026-12-09에는 C-867 슬라이스 2의 리뷰를 슬라이스 1 보유자에게 배정해 `card verdict`가 보유 이력으로 거절했어요(결정 125, 사용자 지시: 근본 대책).

지금 `card assign`은 그 카드의 예약 보유 이력만 걸러요. 리뷰 대상 범위의 커밋 작성자(`Moai-Session` 트레일러)는 걸러지지 않고, 쉬는 레인이 누구인지 알려 주는 읽기 명령도 없어서, 리더는 장부를 눈으로 대조해 골라요. 이 SPEC은 후보를 정하는 규칙을 한 함수에 두고 세 곳이 같은 함수를 읽게 해요: 읽기 명령 `card auditor-candidates`, 수동 배정 `card assign`의 검사, READY가 기록될 때의 자동 배정. 읽는 사람은 리더와 레인이에요.

## Docs

- `moai card auditor-candidates <card>`는 읽기만 해요. 그 카드의 현재 READY 범위(`base..head`)에 대해 레인마다 `eligible` 또는 제외 이유를 보여 줘요. 제외 이유는 `author`(그 카드의 예약을 한 번이라도 가짐: 모든 generation, offer·reclaim 포함), `commit_author`(범위의 커밋에 `Moai-Session`으로 적힘), `busy`(다른 카드를 잡고 있음), `lease_ended`(레지스트리 임대가 끝남), `no_session_id`(항목에 호스트 세션 id가 없음)예요.
- 예: `moai card auditor-candidates <카드>` → `{"candidates":[{"lane":"agent-paul","session":"…"}],"excluded":[{"lane":"agent-john","reason":"author"}],"assigned":null,"writes":false}`.
- `moai card assign C-n --auditor <session> --by leader`는 같은 검사로 `author`와 `commit_author`를 거절하고 이유를 말해 줘요. 자동 배정과 수동 배정이 같은 규칙이에요.
- READY가 기록되면(`card review`, `card submit`) 후보 가운데 한 레인이 자동 배정돼요. 후보가 없으면 배정하지 않고 `card orchestrate plan`의 `attention`에 `audit_unassigned`로 보여요. 리더는 언제든 `card assign`으로 다른 세션으로 바꿀 수 있고, 가장 새 배정이 이겨요.
- 읽은 자료: `src/card/roles.rs`(`authors`, `assign`), `src/ledger/workflow.rs`(`verdict_writer_block`, `reservation_holders`), `src/card/orchestrate.rs`(레인 `free`/`busy`, 리뷰 요청), `src/lane_registry.rs`(`session_entries`), `src/trailers.rs`(`same_identity`, `list`).

## Non-goals

- 메시지 전달은 새로 만들지 않아요. 배정은 원장에 쓰고, 알리는 일은 호스트의 세션 간 메시지가 해요.
- `card orchestrate`가 안전한 단계를 직접 수행하는 일은 C-782가 해요. 이 SPEC은 후보 함수와 READY 때의 배정까지고, C-782는 그 함수를 불러 써요(경계는 Decisions D-3).
- 배정된 레인이 죽었을 때 다른 레인으로 자동으로 바꾸지 않아요. `card auditor-candidates`가 배정된 세션의 임대 상태를 보여 주고, 바꾸는 일은 리더의 `card assign`이에요.
- 호스트의 idle·busy 표시는 읽지 않아요. 쉬는 레인은 원장과 레지스트리로만 판정해요(`ListAgents`의 상태는 장부 밖이에요).
- 리뷰 판정, 랜딩, 예약 생성·해제는 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a card has a READY range `base..head`, the candidate rule shall name as eligible each registered agent lane whose lease is live, whose entry has a host session id and that holds no card. · failure: none — a registry that cannot be read names no lane, and REQ-8 shows the card as unassigned.
- REQ-2: The candidate rule shall exclude every session that holds or ever held a reservation of the card, in any generation and status, offer and reclaim included.
- REQ-3: The candidate rule shall exclude every session named by a `Moai-Session` trailer of a commit in `base..head`.
- REQ-4: When a lane has had several host sessions (a cleared lane), the candidate rule shall judge the lane by all of its sessions. · failure: none — a lane with no previous session is judged by its current one.
- REQ-5: When `card auditor-candidates` is called, it shall print the candidates, each excluded lane with its reason and the assigned auditor, and write nothing. · failure: none — a card without a READY range prints an empty candidate list with the reason `no_ready_range`.
- REQ-6: When `card assign` is called, it shall refuse an auditor that the candidate rule excludes as `author` or `commit_author` and name the reason. · failure: none — the refusal writes nothing and names the reason.
- REQ-7: When the READY note of a card is recorded, the ledger shall write one `card.audit_assigned` event for the first candidate in the rule's order. · failure: none — with no candidate nothing is written and REQ-8 shows it.
- REQ-8: When a card has a READY range and no candidate, `card orchestrate plan` shall list it under `attention` as `audit_unassigned` with the excluded lanes and their reasons. · failure: none — the plan is read-only and a registry it cannot read is listed under `attention` as before.
- REQ-9: The candidate rule shall order candidates by the fewest cards in `review` already assigned to the lane without a verdict, then by lane name order, so that two plans of an unchanged state agree.
- REQ-10: The author of a change shall never be assigned by REQ-7 or by `card assign`, whatever state the registry is in.

## Acceptance

- AC-1 (REQ-1, REQ-9): in a fixture ledger with three live agent lanes, one of them holding another card, `card auditor-candidates` lists the two free lanes in the order of REQ-9 and excludes the third as `busy` · verify: `cargo test --offline --locked --test card card_auditor_candidates_cli`
- AC-2 (REQ-2, REQ-10): a lane that held a card in generation 1 and was reclaimed, and a lane that was offered it, are excluded as `author`; READY of generation 2 never assigns either · verify: `cargo test --offline --locked --test card card_auditor_candidates_cli`
- AC-3 (REQ-3): a lane whose session wrote a commit of `base..head` as `Moai-Session` (with and without a `:<12hex>` worktree key) is excluded as `commit_author`; the same lane is eligible for a card whose range holds none of its commits · verify: `cargo test --offline --locked --test card card_auditor_candidates_cli`
- AC-4 (REQ-4): a lane whose previous session held the card and whose current session did not is excluded as `author` · verify: `cargo test --offline --locked --test card card_auditor_candidates_cli`
- AC-5 (REQ-5): the command's answer has `writes: false`, and the ledger's event count is the same before and after; a card with no READY range answers `no_ready_range` · verify: `cargo test --offline --locked --test card card_auditor_candidates_cli`
- AC-6 (REQ-6): `card assign` of a commit author is refused with `commit_author` and writes nothing; of a free non-author it writes one event as before · verify: `cargo test --offline --locked --test card card_roles_cli`
- AC-7 (REQ-7): after `card review` of a card, exactly one `card.audit_assigned` event names the first candidate, and `card verdict` by another session is refused as before while the assigned session's verdict is accepted · verify: `cargo test --offline --locked --test card card_auditor_candidates_cli`
- AC-8 (REQ-8): with every lane an author or busy, `card review` writes no assignment event, and `card orchestrate plan` lists `audit_unassigned` with each lane's reason · verify: `cargo test --offline --locked --test card orchestrate_cli`

## Scope

- write: `.moai/specs/SPEC-20261209-auditor-auto-assign/spec.md`
- write: `src/card/auditor_candidates.rs`, `src/card/roles.rs`, `src/card/work.rs`, `src/card/orchestrate.rs`, `src/card/mod.rs`
- write: `tests/card/card_auditor_candidates_cli.rs`, `tests/card/card_roles_cli.rs`, `tests/card/orchestrate_cli.rs`, `tests/card/main.rs`
- write: `src/ops/card.rs`, `src/help.rs`, `tests/fixtures/help/*.txt`, `docs/design-review/appendix/operations/card.md`
- read-only: `src/ledger/workflow.rs`, `src/lane_registry.rs`, `src/trailers.rs`
- forbidden: `.git/.moai-cli/**`

## Plan

1. 승인 뒤 RED: AC-1~AC-8을 `tests/card/card_auditor_candidates_cli.rs`(새 모듈, `tests/card/main.rs`에 등록)와 기존 `card_roles_cli`(assign)·`orchestrate_cli`에 둬요. 오늘 사례(한 generation의 보유자가 뒤 generation의 리뷰를 맡으려다 `card verdict`에 거절됨)를 AC-2의 첫 테스트로 고정해요. 버려도 되는 HOME과 `git init`한 임시 저장소를 쓰고, 레인 등록은 `session-register`로 임시 클론에 만들어요.
2. `src/card/auditor_candidates.rs`: 후보 함수 하나(예약 보유 이력, 범위의 커밋 작성자, 레인의 모든 세션, busy, 임대, 정렬)와 읽기 명령의 답을 만들어요. READY 범위는 오케스트레이트의 `ready_heads`를 공유 함수로 옮겨 같은 값을 읽어요.
3. `card assign`(`roles.rs`)이 같은 함수의 제외 이유를 쓰게 하고, `card review`(`work.rs`)가 READY 기록 뒤 같은 트랜잭션 밖에서 첫 후보를 배정해요(배정 실패는 READY를 되돌리지 않아요).
4. `card orchestrate plan`이 후보가 없는 카드를 `attention`에 올리고 리뷰 요청이 같은 후보를 이름으로 보여 줘요.
5. 공유 파일(`ops/card.rs`, `help.rs`, 도움말 픽스처, 문서)은 `card line-lease`로 짧게 써요.
6. `moai check affected --card`, guard-mutant 줄(tier 2), READY.

## Risks

- 자동 배정된 레인이 죽거나 /clear 중이면 그 카드는 다른 세션이 verdict를 못 써요. `card auditor-candidates`가 배정된 세션의 임대 상태를 보여 주고 리더가 `card assign`으로 바꾸는 길이 그대로 있어요(Non-goals). 지금도 같은 길이에요.
- 커밋 작성자를 `Moai-Session`으로만 판정해서, 트레일러가 빠진 커밋은 잡지 못해요. 그 경우 예약 보유 이력(REQ-2)이 두 번째 방어선이에요.
- C-782가 같은 파일 `src/card/orchestrate.rs`를 고쳐요. 이 SPEC이 먼저 랜딩되고 C-782는 그 위에서 시작해요(C-774가 C-782를 막는 링크가 있어요).
- 공유 파일 `src/ops/card.rs`를 다른 카드도 고쳐요. `card line-lease`로 짧게 쓰고 커밋 직후 돌려줘요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 후보 규칙은 한 함수에 두고 읽기 명령, 수동 배정, 자동 배정이 같은 함수를 읽어요. | 리더 노트 13732(결정 125): 수동 배정도 같은 검사를 해야 해요. | 세 호출을 각각 옛 검사로 되돌려요. |
| D-2 | 쉬는 레인은 원장(잡고 있는 카드 없음)과 레지스트리(임대 유효, 세션 id 있음)로만 판정하고 호스트의 idle 표시는 읽지 않아요. | `orchestrate plan`의 `free`와 같은 정의라서 두 곳이 어긋나지 않아요. | 호스트 상태를 읽는 조건을 후보 함수에 더해요. |
| D-3 | C-774는 후보 함수와 READY 때의 배정을 맡고, C-782는 `orchestrate`의 수행 옵션에서 그 함수를 불러 써요. `orchestrate`가 배정을 직접 쓰는 일은 이 SPEC 밖이에요. | C-782의 선행 링크와 리더의 요구 3. | C-782가 후보 함수를 대신 구현해요. |
| D-4 | `card assign`의 `commit_author` 거절은 observe 단계 없이 바로 막아요. | 리더만 쓰는 수동 명령이라 거짓 거절은 리더가 곧바로 보고, 막는 대상은 작성자 아닌 세션 규칙 하나뿐이에요. 거절 건수와 거짓 거절은 Result에 적어요. | 거절 분기를 지워요. |
| D-5 | READY가 기록된 뒤의 자동 배정이 실패해도 READY는 그대로예요. 배정은 장부 밖 알림이 아니라 별도 이벤트라서 다시 시도할 수 있어요. | READY 노트가 제출 신호이고 배정은 그 뒤 단계예요. | 배정을 READY와 같은 트랜잭션에 넣어요. |

## Interview

- Q1: 자동 배정의 이벤트 주체(`by`)는 무엇으로 쓸까요? 지금 `card assign`은 `leader`만 받아요. 대안은 새 값 `auto`예요. → A: 사용자 승인(2026-12-09, 기본값): 이벤트 주체는 `auto`예요(`card show`의 배정 이벤트에서 자동 배정인지 구분돼요).
- Q2: 후보가 둘 이상일 때 고르는 순서는 어떻게 할까요? 기본값은 이미 배정된 리뷰 건수가 적은 레인, 같으면 레인 이름 순이에요(REQ-9). 대안은 이름 순만이에요. → A: 사용자 승인(2026-12-09, 기본값): REQ-9대로예요.
- Q3: 후보가 하나도 없으면 어떻게 할까요? 기본값은 배정하지 않고 리더 라운드의 `attention`에 보여 주는 거예요(REQ-8). 대안은 가장 최근에 쉬기 시작한 작성자 아닌 세션까지 넓히는 거예요(규칙을 약하게 해서 권하지 않아요). → A: 사용자 승인(2026-12-09, 기본값): 배정하지 않고 `attention`에 보여 줘요.

## Result

구현 헤드 `8903e04f2a`(기준 `db5aae1e64`)예요. 후보 규칙은 `src/card/auditor_candidates.rs`의 `evaluate` 한 곳에만 있고, 세 곳이 그걸 읽어요.

- `card auditor-candidates <카드>`: 후보와 제외된 레인(첫 번째 이유)을 보여 주고 아무것도 쓰지 않아요(`writes: false`).
- `card review`·`card submit`: READY 뒤 첫 후보를 `auto`로 배정해요(`card.audit_assigned`, 한 번만). 이미 배정됐거나 후보가 없으면 쓰지 않고 이유(`auditor.reason`)만 답해요.
- `card orchestrate plan`: 감사 요청마다 후보 레인 목록이나 배정된 감사자를 보여 주고, 후보가 없으면 `attention`에 `audit_unassigned`와 레인별 이유를 올려요.
- `card assign`: 범위의 커밋을 쓴 세션은 `commit_author`로 거절해요. 범위를 읽을 수 없으면 거절하지 않고 `warnings`로 알려요.

검증(제가 이 헤드에서 직접 돌린 것):

- `cargo test --offline --locked --test card -- card_auditor_candidates_cli card_roles_cli orchestrate_cli` → exit 0, 72개 통과(AC-1~8 테스트 포함, 오늘의 사례는 `ac2_the_holder_of_generation_one_never_reviews_generation_two`).
- `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0.
- `card` 테스트 크레이트 전체와 가드 뮤턴트 열 개는 구현 에이전트가 돌렸다고 보고한 것이고 제가 다시 돌리지 않았어요(READY 노트에 줄을 그대로 옮겨요).

결정과 남은 것:

- READY 범위가 없는 카드는 `no_ready_range`로 모든 레인이 제외돼요(REQ-5의 빈 후보와 맞춰요).
- 가짜 40자리 헤드를 쓰는 기존 `orchestrate_cli` 테스트는 범위를 읽을 수 없어 `range_unreadable`이 되므로, 기대값이 비어 있던 테스트 하나(`landed_a_head_inside_the_tip_…`)가 이제 두 개의 `audit_unassigned`를 기대해요.
- offer는 이벤트만 쓰고 예약 행을 만들지 않아요. 구현 에이전트의 첫 구현은 그래서 offer만 받고 수락하지 않은 레인을 후보로 남겼고, AC-2 문구와 어긋났어요. 제가 읽어서 찾아 고쳤어요: `card.offer` 이벤트의 `to`(취소된 offer 포함)를 `author`로 세고, `card assign`도 같은 이유로 거절해요(`ac2_a_lane_that_was_offered_…`, `ac6_assign_of_a_session_the_card_was_offered_to_…`; 가드를 끈 뮤턴트에서 앞의 테스트가 exit 101로 실패하는 걸 봤어요).
- 리더 브리프(`src/leader_brief.rs`)는 모르는 `attention` 종류를 무시해서 `audit_unassigned`가 아직 거기에는 안 보여요. 범위 밖이라 `docs/later.md` 후보로 남겨요.
- D-2의 `free` 정의에서는 READY를 내고 `held_for_review`로 기다리는 레인도 `busy`라서 후보 풀이 좁을 수 있어요. 승인된 결정이라 그대로 두고, 실제 후보 수는 새 빌드를 설치한 뒤 `card auditor-candidates`로 읽어요(이 레인은 설치된 빌드가 옛 것이라 아직 읽지 못했어요).
