---
id: SPEC-20261215-card-triage
title: "정리 안 된 카드 분류 제안 명령"
status: approved
revision: 1
created: 2026-12-15
approval: {by: user, at: 2026-12-15, basis: "사용자 선택(리더 채팅, D-3 card stats가 제안한 카드만, D-5 릴리스 낱말+로컬 태그, 2026-12-15 12:13 KST; 리더 USER-DECISION 노트 15354, 결정 로그 353행)", digest: "sha256:bcfe703998520d70452ad0f615f3636c8555177d56de30fc69efdc062b949030"}
---

# 정리 안 된 카드 분류 제안 명령

## Intent

`moai card stats`는 "손이 필요하다"까지만 알려요. 정리 안 된 카드를 읽기 전용 명령 하나가 처리 제안으로 나눠 근거와 함께 보여 주고, 리더는 하루에 한 번 그 목록을 사용자에게 물어요.

## Docs

리더에게 보이는 변화: `moai card triage`가 카드마다 제안 하나(`waiting_to_land`, `close_satisfied`, `withdraw_criteria`, `close_superseded`, `continue`)와 근거, 다음 할 일을 보여 줘요. 예: `moai card triage`. 제안만 하고 아무것도 바꾸지 않아요.

## Non-goals

- 명령은 `withdraw`, `finish`, 배정, 랜딩을 실행하지 않아요.
- `card stats`의 답은 바꾸지 않아요.
- 네트워크로 릴리스 run의 성공 여부를 확인하지 않아요.
- 기준과 SPEC 결정의 뜻이 맞는지는 판단하지 않아요.
- `leader.md`의 크기 상한은 올리지 않아요.

## Requirements

- REQ-1: When `moai card triage` runs, the command shall take as population every card that `moai card stats` proposes for.
- REQ-2 (REQ-1): IF the ledger cannot be read, THEN the command shall exit non-zero and propose nothing.
- REQ-3: Where the ledger is absent, the command shall answer an empty list and create nothing.
- REQ-4: The command shall give each card exactly one of `waiting_to_land`, `close_satisfied`, `withdraw_criteria`, `close_superseded` or `continue`, the first that holds in that order.
- REQ-5: The command shall report for each card its state, its `card stats` code, its proposal, its evidence and a next step in words.
- REQ-6: Where one card's evidence cannot be read, the command shall name the unread part on that card and keep the other cards.
- REQ-7: Where `card stats` lists a card as waiting to land, the command shall propose `waiting_to_land` with the head and its age.
- REQ-8: Where a card landed inside the integration tip has no open criterion, or every open criterion waits for a release and a local `moai-adk-v*` tag contains the landed head, the command shall propose `close_satisfied` with the head and the tag.
- REQ-9: Where a landed card with open criteria links an approved SPEC and has a `USER-DECISION` note newer than those criteria, the command shall propose `withdraw_criteria` with the SPEC id, the note id and the criterion numbers.
- REQ-10: Where an unlanded card links the same SPEC as a landed card, or the similar-card search matches it to a landed card, the command shall propose `close_superseded` with that card, the matching signals and its head.
- REQ-11: The command shall propose `continue` for every other card, with its open criteria, the open and total counts and any blocker.
- REQ-12: The command shall write no ledger row, ref, index or work tree.
- REQ-13: When the first leader round of a local day runs, the leader shall run `moai card triage`, ask the user once about the whole list and act only on the picks.
- REQ-14 (REQ-13): IF the command fails or a part is unread, THEN the leader shall report it and act on no card of that part.

## Acceptance

- AC-1 (REQ-4, REQ-5, REQ-7, REQ-8, REQ-9, REQ-10, REQ-11): 픽스처에서 다섯 제안이 각각 근거와 함께 나와요 · verify: `cargo test --test card card_triage::five_proposals_each_carry_evidence`
- AC-2 (REQ-6, REQ-8, REQ-9, REQ-10): 리뷰어가 보류한 기준, 태그 없음, 결정 노트 없음, 랜딩 기록 없는 유사 카드는 닫기 제안이 되지 않아요 · verify: `cargo test --test card card_triage::missing_proof_is_never_a_close`
- AC-3 (REQ-12): 실행 전후로 원장, refs, 워크트리가 같아요 · verify: `cargo test --test card card_triage::triage_writes_nothing`
- AC-4 (REQ-1, REQ-2, REQ-3): 대상은 `card stats` 제안 카드이고, 원장 없음과 손상의 답이 정해진 대로예요 · verify: `cargo test --test card card_triage::absent_and_unreadable_ledger`
- AC-5 (REQ-5): 새 명령이 터미널 순회 표에 있어요 · verify: `cargo test --test cli_success_terminal every_enumerated_command_reads_human_at_a_terminal`
- AC-6 (REQ-12): 새 card 파일이 게이트 바닥 목록 규칙을 지켜요 · verify: `cargo test --lib card_floor_walk`
- AC-7 (REQ-13, REQ-14): `leader.md`에 하루 한 번 실행과 사용자 확인이 있고 크기 상한 안이에요 · verify: `cargo test --test leader_route`

## Scope

- write: `.moai/specs/SPEC-20261215-card-triage/`, `src/card/triage.rs`, `src/card/mod.rs`, `src/gate.rs`, `src/ops/card.rs`, `skills/moai/workflows/leader.md`, `tests/card/card_triage.rs`, `tests/card/main.rs`, `tests/cli_success_terminal.rs`, `tests/leader_route.rs`

## Plan

1. C-1076(`leader.md` 랜딩 전 변경)이 랜딩되고 C-1103(`src/card`) 보유자와 조율한 뒤 `card scope`로 `src/gate.rs`, `tests/cli_success_terminal.rs`, `tests/leader_route.rs`를 더해요.
2. 실패하는 픽스처 테스트(`tests/card/card_triage.rs`)를 먼저 써요.
3. `src/card/triage.rs`를 쓰고 `stats`, `landing_facts`, `partial_landings`, `contained_many`, `spec_link::cards_of`, `similar::find`를 다시 써요.
4. `src/ops/card.rs`는 `card line-lease` 아래에서 `Triage` 액션을 더해요.
5. `leader.md` 2단계에 `Once a day, in its first round, run moai card triage, ask the user once about the whole list, and act only on the picks.`를 넣고 다른 문장을 줄여 10880바이트 안에 맞춰요.
6. `cargo fmt --all` 뒤 카드 체크 `result=PASS`로 READY해요.

## Risks

- `leader.md`는 10864바이트(상한 10880)라 문장을 줄여야 해요.
- 실제 정리 안 된 카드 목록으로 분류 적중률은 재지 않았어요. `hand-60-proposal.md`를 찾지 못했어요.

## Interview

- none: 승인 전이에요. 승인 선택에 D-3(대상)과 D-5(릴리스 낱말 판정)를 함께 담아 물어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 명령은 `moai card triage`예요. | 카드 문구 "명령" | 한 액션 제거 |
| D-2 | 판정은 새 `src/card/triage.rs`에 두고 `gate.rs` 바닥 밖 목록에 한 줄 올려요. | `ended_holders.rs`는 870줄이고 대상이 달라요 | 파일 합치기 |
| D-3 | 대상은 `card stats`가 제안하는 카드예요(작업 중인 카드 제외). | 작업 중인 카드를 건드리지 않아요 | 대상을 끝나지 않은 전부로 넓히기 |
| D-4 | 다섯 이름을 snake_case로 쓰고, C-1051의 `pass_unlanded` 이름은 근거에 적어요. | C-1051 분류 이름과 맞춤 | 이름 바꾸기 |
| D-5 | "릴리스를 기다리는 기준"은 문장에 `릴리스`나 `release`가 있고 로컬 태그가 head를 담을 때예요. SPEC-20261213-ended-holder-cards가 낱말 추측을 Non-goal로 둔 것과 달라요. 제안일 뿐이고 닫기 전에 리더가 run을 확인해요. | 카드 본문의 닫기-충족 정의 | 이 조건을 빼고 `continue`로 두기 |
| D-6 | 릴리스 근거는 로컬 태그예요. run id는 리더가 닫기 전에 확인해요. | 네트워크 없는 읽기 전용 | 원격 조회 추가 |
| D-7 | 기준 거두기는 승인 SPEC과 더 새로운 `USER-DECISION` 노트가 함께 있을 때만 제안해요. | 뜻 판단을 하지 않아요 | 조건 완화 |
| D-8 | 대체 판정은 같은 SPEC 또는 `similar::find`예요. | 기존 읽기 재사용 | 커밋 메시지 검색 추가 |
| D-9 | 하루 한 번은 리더 세션이 기억해요. 장부에 쓰지 않아요. | 읽기 전용이라 다시 돌아도 해가 없어요 | 장부 노트 추가 |

## Result

대상 커밋은 `1454cc83e92ee820f40112be0e3494764b901a52`예요.

바뀐 것: `moai card triage`(`src/card/triage.rs`, `src/ops/card.rs`의 `Triage` 동작, `src/gate.rs`의 OFF 줄), 리더 라운드의 하루 한 번 단계(`skills/moai/workflows/leader.md`, 10873/10880바이트), 테스트 `tests/card/card_triage.rs`, 터미널 걷기 표 한 줄, `tests/leader_route.rs` 고정 한 개예요.

- AC-1~AC-4: met — `cargo test --test card card_triage::` 4/4 통과(처음에는 0 통과 4 실패였어요)
- AC-5: met — `every_enumerated_command_reads_human_at_a_terminal` 1/1
- AC-6: met — `card_floor_walk` 2/2
- AC-7: met — `leader_route` 28/28, 같은 문장을 고정한 다른 테스트 대상도 통과

남은 점: 카드 체크(`check affected --card`)와 가드 뮤턴트 실행은 READY에서 해요.
