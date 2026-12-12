---
id: SPEC-20261213-land-queue-tip-only
title: "land-queue groups only heads that move the current tip, and names the heads that landed or need a new join"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 결정(이 SPEC의 승인, 2026-12-13 04:12 KST; 리더 USER-DECISION 노트 14860, 결정 로그 283행)", digest: "sha256:9900d1749cc1855db9607f127588d2ab4278f5b59017b67db1eb00519a08632a"}
---

# land-queue groups only heads that move the current tip, and names the heads that landed or need a new join

## Intent

리더가 `moai card land-queue`를 돌리면 review 상태 카드의 head를 모두 훑어 2~8개씩 묶음으로 만들고, 묶음마다 넓은 검사를 한 번 돌려요(SPEC-20261207-lean-checks-auto-landing REQ-4). 2026-12-13 03:14 실행은 review 카드 60장을 훑었고, 낡은 head(이미 통합 팁에 든 head, 팁과 합쳐지지 않는 head)가 묶음에 섞여서 두 가지가 틀어졌어요. 하나, 묶음 체인의 끝(`last`)과 랜딩 거절을 가리는 부모(`parent`)가 팁에 이미 든 head의 옛 커밋이 되어서, 검사가 팁보다 오래된 트리(`land-gate.yml`이 없는 트리)에서 돌고 거절 문구는 "첫 부모가 통합 팁이 아니에요"를 후보마다 다른 커밋으로 말했어요. 둘, 실제로 랜딩할 카드들은 그 뒤 차례였고 리더는 12분 뒤 실행을 멈췄어요(그 사이 팁은 움직이지 않았어요). 이 SPEC은 (1) 큐가 head를 묶기 전에 지금의 통합 팁에 대해 한 번 가려서 이미 든 head를 별도 목록으로 빼고, (2) 팁과 깨끗이 합쳐지지 않아 다시 조인해야 하는 head를 검사 없이 그 이름으로 보고하고, (3) 배치가 팁을 움직이지 않는 head를 체인의 끝이나 부모로 쓰지 않게 해요.

## Docs

사용자(리더)에게 보이는 변화는 `card land-queue` 답에 두 목록이 더해지는 것뿐이에요: `landed_open`(통합 팁이 이미 head를 가진 카드, 닫아야 해요)과 `needs_rejoin`(지금의 팁과 합쳐지지 않아 새 조인이 필요한 카드). 두 목록의 카드는 묶음에도 `exceptions`에도 들어가지 않아요. 카드를 닫는 일은 하지 않아요.

## Non-goals

- 카드를 자동으로 닫지 않아요: `landed_open`은 보고뿐이고 `card finish`는 리더가 해요.
- 큐가 고르는 카드의 조건(newest PASS, READY 체크 결과, HOLD, 같은 head)은 바꾸지 않아요.
- 배치의 넓은 검사 규칙(전체 세트 주기, 델타, 랜딩 게이트)과 `card land`의 거절 문구는 바꾸지 않아요.
- `card land-queue` 도움말 문서(공유 파일)는 이 SPEC에서 바꾸지 않아요.
- 어떤 테스트도 빼거나 느슨하게 하지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card land-queue` has picked the heads of the cards in review, it shall read the integration tip once and keep every head that the tip already holds out of every group · failure: none — one git read; a tip that cannot be read refuses the call as it does today
- REQ-2: The answer of `card land-queue` shall list each head that the tip already holds under `landed_open` with its card and head.
- REQ-3: The call of `card land-queue` shall write nothing for a head that the tip already holds, `--preflight` or not.
- REQ-4: When a picked head does not join the tip cleanly, `card land-queue` shall list it under `needs_rejoin` with the reason the join gave · failure: none — the join is the one the batch makes before any check, so no new refusal path exists
- REQ-5: When a picked head does not join the tip cleanly, `card land-queue` shall run no check for it · failure: none — the join drops it before the first check, as the batch does today
- REQ-6: The batch shall take the end of its join chain, and the parent each landing refusal is judged against, only from heads that move the tip, so a check never runs on a tree older than the tip.
- REQ-7: When every head of a batch is held by the tip, the batch shall run no check and move no ref · failure: none — the existing no-move round, kept by a test

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): with two heads that qualify and one head the tip already holds, `land-queue --preflight` lists the held card under `landed_open`, groups only the other two, writes nothing, and the real run lands the two and leaves the held card in review · verify: `cargo test --locked --offline --test card card_land_queue_cli::`
- AC-2 (REQ-4, REQ-5): a head whose lane changed a file the tip changed since is listed under `needs_rejoin` with the join's conflict reason and no check range names it, while the heads that join land · verify: `cargo test --locked --offline --test card card_land_queue_cli::`
- AC-3 (REQ-6, REQ-7): a batch of one moving head and one head the tip holds checks the join of the moving head (the range ends at its join, not at the held head), and a batch of only held heads runs no check · verify: `cargo test --locked --offline --test card card_land_batch_cli::`

## Scope

- write: `src/card/land/queue.rs`, `src/card/land/batch.rs`, `src/card/land/batch/triage.rs`, `src/ops/card.rs` (the `land-queue` help text only, through a line lease), `tests/card/card_land_queue_cli.rs`, `tests/card/card_land_batch_cli.rs`, `.moai/specs/SPEC-20261213-land-queue-tip-only/`
- read-only: `src/card/landed.rs`, `src/card/land.rs`, `src/card/land/receipt.rs`
- forbidden: changing a refusal text of `card land`, the wide check rules, the card conditions of `picks`, and removing or loosening any assertion

## Plan

1. Write the tests first and see them fail (RED): the held-head and rejoin fixtures in `tests/card/card_land_queue_cli.rs`, the held-last fixture in `tests/card/card_land_batch_cli.rs`.
2. `queue.rs`: after `picks`, read the tip with `landed::tip_of`, sort the picked heads with `landed::contained_many`, move the held ones to `landed_open`, group only the rest, and move the batch's `join_failed:` drops to `needs_rejoin` in the answer.
3. `batch.rs`: take `last` (the end of the join chain) and the `parent` of `refused_by_landing` from the candidates that move the tip; a head the tip holds stays a candidate that lands as it is, but it never becomes the end of the chain.
4. Run the AC targets, `cargo fmt --all`, then `check affected --card`.

## Risks

- A head the tip holds that has a SPEC used to reach the batch and could become the end of the chain; after this change it reaches the batch only through a hand-made `land-batch` call and is then ignored as a chain end.
- The installed `moai` is compiled, so a running leader keeps the old queue until the binary is rebuilt from a green tip (decision 245).

## Interview

- Q1: 큐가 이미 팁에 든 카드를 닫아도 될까요? → A: 아니요. 이 SPEC은 목록만 내고(D-1), 닫는 일은 리더의 `card finish`예요. 자동 닫기를 원하면 따로 SPEC을 써요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The queue reports held heads and does not close their cards | the leader's ask names a report ("랜딩됨, 닫기 필요", 자동 닫기는 하지 않음); a close is a ledger write the queue does not own | none needed |
| D-2 | The queue sorts heads against one tip read at the start | the 12-13 03:14 run asked the batch about 60 heads one group at a time and read the tip inside each; one read keeps the queue's sort and the batch's join on the same tip | read the tip per group again |
| D-3 | `needs_rejoin` gets only the drops whose reason starts `join_failed:` | `join` in `batch.rs` names a head that cannot merge onto its cursor with that prefix before any check; other drops (`land_refused`, `check_failed`, `no_spec`) keep their place in `exceptions` | fold the list back into `exceptions` |
| D-4 | The end of the chain is the last candidate that moves the tip | `join` pushes a held head as a candidate whose commit is its own old commit and leaves the cursor where it was, while `last = cands.last()` and the `parent` of `refused_by_landing` take that commit; the 03:14 log fits it: three refusals name three different "tips" (19d72965, 0f6ebd09, 5aa3fd07) for candidates whose first parent is the one cursor ed157135, and the gate line says `land-gate.yml` is not in the join's tree | `last` from `cands.last()` again |

## Result

- 고침: `src/card/land/queue.rs`가 묶기 전에 통합 팁을 한 번 읽고 `landed::contained_many`로 head를 가려요. 팁이 이미 가진 head는 묶음에 들어가지 않고 답의 `landed_open`(카드·head·이유)에 올라요(닫기는 하지 않아요, D-1). 배치가 `join_failed`로 떨군 head는 `exceptions`가 아니라 `needs_rejoin`에 올라요(검사는 그 전에 이미 안 돌아요, D-3).
- 고침: `src/card/land/batch.rs`의 `chain_end`가 검사가 도는 체인 끝을 "앞 체인이 아직 갖지 않은 마지막 후보 커밋"으로 정해요(팁에 든 head의 옛 커밋이 끝이 되지 않아요). `refused_by_landing`의 parent는 체인이 이미 가진 head에서는 옮겨 가지 않아요(D-4). 03:14 실행의 "첫 부모가 통합 팁이 아니에요" 거절과 `land-gate.yml`이 조인 트리에 없다는 줄이 이 두 군데에서 나왔어요(테스트로 같은 모양을 재현했어요).
- 테스트(RED 확인 뒤 GREEN): `card_land_queue_cli`의 `a_head_the_tip_holds_is_reported_open_and_never_grouped`(AC-1)와 `a_head_that_does_not_join_the_tip_is_reported_for_a_new_join_and_never_checked`(AC-2), `card_land_batch_cli`의 `a_head_the_tip_holds_does_not_become_the_parent_of_the_next_head`와 `a_head_the_tip_holds_never_ends_the_chain_the_check_runs_on`(AC-3, 팁에 든 head만 있는 묶음은 검사도 ref 이동도 없음까지). 어떤 단언도 빼거나 느슨하게 하지 않았어요.
- 가드 뮤턴트(실행함, 모두 exit 101, 컴파일 실패가 아닌 해당 테스트 실패): 체인 끝을 `cands.last()`로 되돌림, parent를 늘 옮김, 팁이 가진 head를 하나도 안 가림, `join_failed`를 `needs_rejoin`으로 보내지 않음.
- 확인 못 한 것: 03:14 실행 자체의 재현(그날의 60장 review 상태)은 하지 않았고, 같은 모양을 임시 저장소 테스트로 재현했어요. `cover()`의 parent도 팁이 아닌 앞 체인에 든 head에서 같은 모양으로 되돌아갈 수 있지만(이 SPEC의 범위 밖) 건드리지 않았어요. 설치된 moai는 초록 팁에서 다시 빌드하기 전까지 옛 큐예요(결정 245).

### 후속(리뷰 비차단 지적 6건)

- 고침: `src/card/land/batch/triage.rs`의 probe도 `chain_end`로 끝을 정해요(REQ-6). 팁에 든 head가 probe의 끝이 되지 않아요.
- 고침: `src/card/land/queue.rs`는 고른 head가 전부 팁에 들어 있으면 "nothing qualifies" 대신 `landed_open`을 가리키는 줄을 써요. `needs_rejoin`은 팁과 겹치는 head만이 아니라 같은 묶음의 앞선 head와 겹쳐 새 조인이 필요한 head도 담아요. 이 범위를 모듈 주석에 맞게 적었어요(동작은 그대로예요).
- 고침: `src/ops/card.rs`의 `land-queue` 도움말이 충돌 head를 `exceptions`에 적는다는 옛 설명을 `landed_open`·`needs_rejoin`으로 바꿔요.
- 테스트: `a_head_the_tip_holds_never_ends_the_chain_the_check_runs_on`은 팁을 held head보다 앞선 커밋으로 옮겨 held head가 마지막에 오는 경우를 만들고 검사 범위의 시작과 끝을 확인해요. `a_batch_of_heads_the_tip_holds_runs_no_check_and_moves_no_ref`(팁에 든 head 2개, 검사도 ref 이동도 없음)와 `the_triage_probes_never_end_at_a_head_the_tip_holds`, `when_every_head_is_in_the_tip_the_note_names_the_open_list`를 더했어요.
- 가드 뮤턴트(실행함, 모두 exit 101, 컴파일 실패가 아닌 해당 테스트 실패): triage probe의 끝을 `cands.last()`로 되돌림, 체인 끝을 `cands.last()`로 되돌림, 팁에 든 head만 있는 묶음도 늘 검사함, 빈 큐 줄을 늘 옛 문구로 씀. 첫 시도에서 triage 뮤턴트가 exit 0이어서(검사 스크립트가 실패한 테스트 이름을 남기지 않아 probe가 돌지 않았어요) 테스트를 고쳐 다시 돌렸어요.
