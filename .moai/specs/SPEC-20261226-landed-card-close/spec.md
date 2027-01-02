---
id: SPEC-20261226-landed-card-close
title: "랜딩한 review 카드의 분리와 보류된 기준의 사용자 결정 철회"
status: approved
revision: 2
created: 2026-12-26
branch: spec/card-close-gaps-20270102
approval: {by: user, at: 2027-01-02, basis: "2027-01-02 사용자 승인, 리더 채팅", digest: "sha256:d846ff6cf7b4e96256369134638366fc2287bcd9dc5d0680a786b53a528ff715"}
---

# 랜딩한 review 카드의 분리와 보류된 기준의 사용자 결정 철회

## Intent

랜딩은 끝났는데 기준이 남은 `review` 카드를 닫지 못하는 경우가 두 가지 있어요. 예약이 `released`면 `card split`이 거절하고, 사용자가 기준을 철회해도 리뷰어 보류가 남아 있으면 `card finish --withdraw`가 `finish_held`로 거절해요. 두 길을 열되, 사용자 결정 없이 보류나 기준이 사라지는 길은 만들지 않아요.

## Docs

리더가 쓰는 두 가지가 바뀌어요.

- `moai card split C-n --head <40hex> --by leader`가 랜딩이 증명된 `review` 카드면 예약이 `released`여도 돼요. 열린 기준을 새 카드로 옮기고 옛 카드를 닫아요.
- 보류된 기준을 철회하려면 리더가 그 카드에 `USER-DECISION` 노트를 쓰고, 노트 안에 `withdraw-criteria: 8` 줄(여러 개면 `8, 9`)을 넣어요. 그다음 `moai card finish C-n --head <40hex> --by leader --withdraw "8=USER-DECISION note <번호>: <사유>"`를 실행하면 8의 보류가 풀리면서 철회되고 카드가 닫혀요. `card.hold_released` 이벤트가 남아요.

`withdraw-criteria:` 줄은 살아 있는 리더 세션만 쓸 수 있어요. 이 줄이 없는 노트는 지금처럼 보류를 풀지 못해요. 원장이 "리더 확인을 통과했다"는 기록을 남기지 않은 표시 노트(이 개정 전에 쓴 노트 포함)도 보류를 풀지 못해요. 그때는 리더가 새 노트를 써요. 임대가 끝난 `active` 카드의 기준 철회는 새 명령 없이 `card reclaim` 뒤 `card criterion --withdraw`로 해요.

## Interview

- Q1: `SPEC-20261226-landed-card-close` 1판의 설계를 승인할까요(D-1에서 D-4는 추천안)? 리더 채팅의 질문이에요. → A: 설계 승인 여부를 묻는 항목에 모두 '진행', D-1에서 D-4는 추천안 그대로 (2026-12-26, 결정 노트 16150)
- Q2: 독립 리뷰가 지적한 두 가지(개정 전에 쓴 표시 노트가 보류를 푸는 것, `met` 기준이 없는 분리가 판정 없이 되는 것)를 어떻게 할까요? 리더 채팅의 질문이에요. → A: 앞의 것만 엄하게 바꾸고, 뒤의 것은 지금 동작을 유지하며 문장만 맞춰요 (2027-01-02, 결정 로그 12:40)

## Requirements

- REQ-1: When the leader runs `card split` on a `review` card whose reservation is `released` and whose `--head` is proven landed, the command shall move every open criterion to a new card and close the old card.
- REQ-2 (REQ-1): IF the leader session, the landing proof, a card HOLD, a `card finish` gate of a call the split makes (a card with no `met` criterion is withdrawn rather than closed, so the verdict gate of a close does not apply to it) or a held `met` criterion refuses, THEN the command shall create no card and change no criterion or card state.
- REQ-3: When `card finish --withdraw N=<reason>` names a `USER-DECISION` note of the card that has a `withdraw-criteria:` line listing N and carries the record of REQ-8, the command shall release the reviewer holds on N and withdraw N in the closing call.
- REQ-4 (REQ-3): IF N is held and no note named by the reason has both a `withdraw-criteria:` line listing N and the record of REQ-8, THEN the command shall refuse with `finish_held` and write nothing.
- REQ-5: When a withdrawal releases a hold, the ledger shall record `card.hold_released` with the note number in the closing transaction · failure: none — one transaction with the close.
- REQ-6: IF a session other than a live leader writes a note that has a `withdraw-criteria:` line, THEN `card note` shall refuse it.
- REQ-7: The ledger shall keep every reviewer hold that the call releases neither by `--release-hold` nor by REQ-3.
- REQ-8: When `card note` accepts from a live leader session a note that has a `withdraw-criteria:` line, the ledger shall record in the same transaction that this note passed the leader check · failure: none — the record is written with the note or the note is not written.

## Acceptance

- AC-1 (REQ-1): 예약이 `released`인 랜딩된 `review` 카드에서 `card split`이 열린 기준을 새 카드로 옮기고 옛 카드를 닫아요. `met` 기준이 있는 카드와 하나도 없는 카드 둘 다요. `met`이 하나도 없는 카드는 닫지 않고 withdraw하므로 닫기의 판정 관문 대상이 아니에요. 고치기 전에는 실패해요. · verify: `cargo test --locked --offline --test card card_split_cli::`
- AC-2 (REQ-2): 랜딩 증명이 없거나, 리더가 아니거나, 카드 HOLD·`card finish`의 관문·`met` 보류가 걸리면 거절해요. 새 카드가 없고 기준과 카드 상태가 그대로예요. · verify: `cargo test --locked --offline --test card card_split_cli::`
- AC-3 (REQ-3, REQ-5): `withdraw-criteria: 2` 줄이 있는 노트를 이름하면 2의 보류가 풀리며 카드가 닫히고 `card.hold_released`가 남아요. 고치기 전에는 `finish_held`예요. · verify: `cargo test --locked --offline --test card card_finish_withdraw::`
- AC-4 (REQ-4): 다음은 모두 `finish_held`로 거절하고 원장이 그대로예요. 줄 없이 "criterion 2"만 적은 노트, 다른 번호만 적은 줄, 번호가 날짜에만 있는 노트, 다른 카드의 노트, `USER-DECISION`이 아닌 노트. 2와 3이 보류된 카드에서 2만 지목하면 3을 이름하며 거절해요. · verify: `cargo test --locked --offline --test card card_finish_withdraw::`
- AC-5 (REQ-6): 리더가 아닌 세션이 `withdraw-criteria:` 줄이 있는 노트를 쓰면 거절하고 노트가 남지 않아요. · verify: `cargo test --locked --offline --test card card_finish_withdraw::`
- AC-6 (REQ-7): 기존 보류·분리 테스트가 그대로 통과해요. · verify: `cargo test --locked --offline --test card -- card_finish_release_hold:: card_land_open_criteria::`
- AC-7 (REQ-3): 이 변경이 든 설치본으로 C-815 기준 8과 C-502 기준 3을 실제로 철회하고, 명령과 출력을 카드 노트에 남겨요. · verify: `moai card show C-815` 와 `moai card show C-502`
- AC-8 (REQ-3, REQ-4, REQ-8): 통과 기록이 없는 로컬 `USER-DECISION` 노트(`withdraw-criteria: 2` 줄이 있고, 개정 전에 쓴 노트와 같은 상태)를 이름하면 `finish_held`로 거절하고 원장이 그대로예요. 고치기 전에는 풀려요. 같은 카드에 리더가 `card note`로 새 노트를 쓰고 그 노트를 이름하면 보류가 풀리며 닫혀요. · verify: `cargo test --locked --offline --test card card_finish_withdraw::`

## Scope

- write: `src/card/split.rs`
- write: `src/card/finish.rs`
- write: `src/card/work.rs`
- write: `src/ledger/workflow.rs`
- write: `tests/card/card_split_cli.rs`
- write: `tests/card/card_finish_withdraw.rs`
- write: `src/ops/card.rs` (공유 파일, 도움말 줄만 `card line-lease`로)
- write: `skills/moai/references/flows/ended-holders.md` (`card scope`로 범위를 넓힌 뒤)
- write: `skills/moai/references/source-manifest.json` (공유 파일, 해시 한 줄만 `card line-lease`로)

## Plan

1. 실패하는 테스트를 먼저 써요(AC-1에서 AC-5).
2. `workflow.rs`: 닫는 트랜잭션에서 철회하는 기준의 보류만 풀고 `card.hold_released`를 남겨요. `--release-hold`와 `--withdraw`를 한 호출에 함께 쓰지 못하는 규칙은 그대로예요.
3. `finish.rs`: 이름한 노트의 `withdraw-criteria:` 줄에 있는 번호만 풀 대상으로 넘겨요. 거절 문구에 이 줄을 알려 줘요.
4. `work.rs`: `withdraw-criteria:` 줄이 있는 노트는 `REJOIN` 노트처럼 살아 있는 리더만 써요.
5. `split.rs`: `review`이고 예약이 `released`인 경로를 더해요. 모든 관문을 첫 쓰기 전에 확인해요. `met` 기준이 있어 닫는 분리는 `card finish`의 판정 관문을 건너뛰지 않아요. `met`이 하나도 없으면 닫지 않고 withdraw하므로 판정 관문의 대상이 아니고, 리더·랜딩 증명·HOLD는 두 경우 모두 확인해요.
6. 도움말과 `ended-holders.md`의 보류·분리 문장을 고쳐요.
7. (개정 2) AC-8의 실패하는 테스트를 먼저 써요. `work.rs`는 표시 노트의 통과 기록을 노트와 같은 트랜잭션에 남기고, `finish.rs`는 그 기록이 있는 노트만 보류 해제 근거로 넘겨요. 거절 문구는 새 노트를 쓰라고 알려 줘요.

## Non-goals

- `card criterion --withdraw`는 고치지 않아요. 지금은 보유자가 살아 있는 임대로 부르면 보류나 사용자 결정을 보지 않고 기준을 철회해요. 후속 작업으로 `docs/later.md`에 한 줄 남겨요.
- `--release-hold`의 숫자 일치 검사는 그대로 둬요.

## Risks

- 나중에 사용자가 결정을 뒤집어도 앞선 노트는 그대로 유효해요. 리더가 어느 노트를 이름할지 골라야 해요.
- 변경 전 설치본은 `withdraw-criteria:` 줄을 누가 쓰든 받아요. 개정 2가 든 설치본은 통과 기록이 없는 표시 노트를 인정하지 않아요. 개정 전에 리더가 써 둔 표시 노트도 마찬가지라서, 아직 쓰지 않은 결정은 새 노트로 다시 써야 해요.
- AC-7은 랜딩 뒤 변경이 든 설치본이 있어야 확인할 수 있어요. READY 시점에는 `not_run`이에요.
- C-815는 노트 15898에 이 줄이 없어서 리더가 새 노트를 써야 해요. C-502는 작업 트리에 커밋하지 않은 내용이 있으면 `reclaim`이 거절할 수 있어요(확인하지 않았어요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 노트가 기준을 지목하는 방식은 리더만 쓰는 `withdraw-criteria: N` 줄이에요 | 지금의 숫자 검사는 날짜의 12·21이나 기준을 "유지"한다는 노트(C-502 노트 15352의 3)도 통과해요. 보류를 푸는 데는 느슨해요 | 카드 본문처럼 `--release-hold`와 같은 숫자 검사로 낮춰요. 이때 테스트 `a_verdict_hold_refuses_the_withdraw_close`의 기대가 뒤집혀요 |
| D-2 | C-502에는 새 코드를 만들지 않고 `card reclaim` 뒤 `card criterion --withdraw`를 써요 | 기준 2·4는 열어 두기로 했어요(결정 로그 12-21 13:26). `finish --withdraw`는 카드를 닫는 호출에서만 돼요 | 노트 관문이 있는 리더 철회 명령을 더해요 |
| D-3 | 예약이 `released`인 분리에서 보류된 열린 기준은 새 카드로 옮겨요. 보류는 따라가지 않아요 | `SPEC-20261213-finish-verdict-holds` D-5(승인됨)와 같은 규칙이에요. 기준은 새 카드에서 다시 충족하고 감사받아야 해요 | 거절로 바꿔요. 이때 보류가 걸린 카드는 분리로 닫지 못해요 |
| D-4 | `card criterion --withdraw`의 빈틈은 이 SPEC에 넣지 않아요 | 범위를 카드의 두 길로 좁혀요 | 여기서 함께 막아요 |
| D-5 | 리더 확인을 통과한 기록이 있는 표시 노트만 보류를 풀어요. 개정 전에 쓴 노트는 인정하지 않아요 | 사용자 선택(2027-01-02, 리더 채팅). 개정 전 노트는 누가 썼는지 다시 확인할 수 없어요 | 통과 기록 조건을 빼면 1판 동작으로 돌아가요 |
| D-6 | `met` 기준이 하나도 없는 `released` 분리는 지금처럼 판정 없이 withdraw해요 | 같은 선택. 원본은 `done`이 되지 않고 기준은 새 카드에 열린 채 남아요 | 첫 쓰기 전에 PASS 판정을 요구하고 AC-1을 고쳐요 |

## Result

2026-12-26 14:11 KST, 구현 head `bd627d3dd0aa40c9d6f74aa131631936c271d2bf`.

### 바뀐 것

- `card split`(`src/card/split.rs`): 예약이 `released`인 랜딩된 `review` 카드는 `--by leader`만 분리해요. `met` 기준이 있으면 카드를 만들기 전에 닫기의 관문을 쓰기 없이 먼저 묻고, 옮긴 기준의 철회와 닫기를 한 번에 써요.
- `card finish --withdraw`(`src/card/finish.rs`, `src/ledger/workflow.rs`): 이름한 `USER-DECISION` 노트에 `withdraw-criteria:` 줄이 그 기준을 적었을 때만 보류를 풀고 `card.hold_released`를 남겨요. `card import`로 들어온 노트(`origin='import'`)는 보류를 풀지 않아요.
- `card note`(`src/card/work.rs`): `withdraw-criteria:` 줄은 등록된 리더 세션만 써요.
- `src/ops/card.rs` 도움말과 `flows/ended-holders.md`. `source-manifest.json`은 이 문서의 해시를 적지 않아 바꾸지 않았어요.

### 확인

`cargo test --locked --offline --test card -- card_split_cli:: card_finish_withdraw:: card_finish_release_hold:: card_land_open_criteria::` 결과는 44 passed, 0 failed예요.

- AC-1: met — `card_split_cli::`의 분리 테스트(`met` 기준이 있는 카드와 없는 카드)
- AC-2: met — `card_split_cli::`의 거절 테스트 두 개
- AC-3: met — `card_finish_withdraw::a_marked_decision_note_releases_the_hold_it_withdraws`
- AC-4: met — `card_finish_withdraw::only_a_marker_line_releases_a_hold`
- AC-5: met — `card_finish_withdraw::a_marker_line_is_written_by_the_leader_only`
- AC-6: met — `card_finish_release_hold::`와 `card_land_open_criteria::` 통과
- AC-7: not_run — 랜딩 뒤 설치본이 있어야 해요
- AC-8: not_run — 개정 2의 구현 전이에요

- 문서 고정 테스트: `--test leader_route --test next_flow_skill_scan` 28·82 passed.
- 뮤턴트: 표시 줄 검사, `card note` 관문, 분리의 사전 관문, 분리의 리더 확인, 가져온 노트 제외를 하나씩 뺐을 때 해당 테스트가 모두 exit 101로 실패했어요.

### 남은 것

- 1판 구현(위 head)은 설치 전에 쓰인 `withdraw-criteria:` 줄의 쓴 사람을 다시 확인하지 않고 인정해요. 개정 2(REQ-8, AC-8)가 이 한계를 없애요. 구현하기 전까지는 남아 있어요.
- D-4(`card criterion --withdraw`의 빈틈)의 후속 한 줄은 카드 노트로 리더에게 넘겨요. 레인 워크트리에서는 `docs/later.md`를 쓸 수 없어요.
