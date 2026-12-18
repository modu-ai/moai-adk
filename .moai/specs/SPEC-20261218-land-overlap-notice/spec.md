---
id: SPEC-20261218-land-overlap-notice
title: "대기 중인 head들의 겹침을 READY·land-queue 때 미리 알려 주기"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 14:55 KST): '승인' — SPEC 1판 그대로(READY·land-queue 겹침 알림, 충돌 head만 묶음에서 제외)", digest: "sha256:2223ca1ac75d8e5656009a726a7787e8a5e911c5a53062224461f94c83e6e727"}
---

# 대기 중인 head들의 겹침을 READY·land-queue 때 미리 알려 주기

## Intent

리뷰·랜딩을 기다리는 head들은 저마다 팁에서 따로 잘려 나와서, head 하나만 보면 통과하는데 합치면 같은 줄을 두고 부딪쳐요. 지금은 이 부딪침을 `card land-batch`가 조인 단계에서 알아요(`conflict_reason`, `join_failed`). 그러면 같은 묶음에 든 head가 통째로 빠지거나 `needs_rejoin`이 늦게 나와서, 리더가 랜딩 직전에야 알고 조인 충돌 해결을 해요(사용자 결정 330, 2026-12-18 하루에 6장).

이 SPEC은 두 곳에서 같은 판정을 일찍 보여 줘요.

1. `card review`(READY 직후)가 이 카드의 head와 다른 대기 카드들의 head를 `git merge-tree --write-tree`로 견주어 겹침을 답에 담아요. 작성한 레인과 리더가 바로 알아요.
2. `card land-queue`가 묶음을 만들기 전에 같은 판정으로 줄 안의 head 쌍을 견주어요. 앞선 head와 충돌하는 head는 이번 묶음에서 빼고, 어느 카드 뒤에 어떤 경로가 부딪치는지와 다음 걸음(그 카드가 랜딩된 뒤 `card land --resolve-tree` 조인)을 답에 적어요.

겹침 판정은 이미 있는 `overlap::judge_merge`(같은 `git merge-tree --write-tree`)를 그대로 써요. 새로 만드는 것은 대기 head 목록을 읽어 쌍마다 판정하는 얇은 층과 두 곳의 연결이에요. 변경 경로(`src/card/land/queue.rs`, `src/card/work.rs`)는 tier 2 바닥에 걸리므로 이 SPEC의 승인이 구현 조건이에요.

## Docs

none: `card review` 답에 `waiting_overlaps`, `card land-queue` 답에 `overlaps`가 더해져요. 랜딩 규칙과 게이트는 바뀌지 않아요.

## Interview

- Q1: 이 SPEC 1판(REQ-1~9·D-1~D-4)을 승인할까요? → A: 승인 — 리더 채팅 질문 2026-12-18 14:55 KST, USER-DECISION 노트 15730(approval_digest sha256:2223ca1ac75d8e5656009a726a7787e8a5e911c5a53062224461f94c83e6e727).

## Non-goals

- 같은 파일을 서로 다른 줄에서 바꿔서 텍스트로는 깨끗이 합쳐지는 head 쌍은 가르지 않아요. 답에 `same`으로 알릴 뿐이에요(D-2). 합쳐서 깨지는 의미 충돌(테스트끼리의 상호작용)은 이 SPEC 밖이고 랜딩 게이트의 몫이에요.
- `card land-batch`의 조인과 `conflict_reason`은 바꾸지 않아요. 큐가 빼지 못한 쌍은 지금처럼 배치가 걸러요.
- 겹침을 이유로 랜딩이나 `card review`를 거절하지 않아요. 알림이지 게이트가 아니에요(기존 `card overlap`의 D-2와 같아요).
- 빼 놓은 head의 조인을 큐가 대신 하지 않아요. 조인은 리더가 `card land --resolve-tree`로 해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card review` sends a card to review, the answer shall list under `waiting_overlaps` each other card in review whose waiting head conflicts with this card's head in `git merge-tree --write-tree` or changes a file this head changes.
- REQ-2 (REQ-1): IF this card's head or a waiting head cannot be read or judged, THEN the answer shall name that card under `waiting_overlaps` with the merge word `unjudged` and the reason; the review stays recorded.
- REQ-3: When `card land-queue` has two or more qualifying heads, the queue shall leave a head out of every group when its merge with a head kept earlier in the queue conflicts.
- REQ-4: When the queue leaves a head out for a conflict, the queue shall name the card, the head, the earlier card, the conflicting paths and the next step under `overlaps`. · failure: none — it reports what REQ-3 did.
- REQ-5 (REQ-3): IF the merge of two qualifying heads cannot be judged, THEN the queue shall keep both heads in the groups; the batch still judges the join.
- REQ-6: While `--preflight` is given, the queue shall name `overlaps` as in a real run; the preflight writes nothing. · failure: none — read-only like the rest of the preflight.
- REQ-7: When a head is left out for a conflict, the queue shall not count it among the heads that decide the group sizes. · failure: none — it only sets which heads the sizing sees.
- REQ-8: When a card's head overlaps no other waiting head, the `card review` answer shall carry an empty `waiting_overlaps`. · failure: none — it pins the empty shape.
- REQ-9: While two qualifying heads merge cleanly, the queue shall keep both in the groups, also when they change one file. · failure: none — it keeps today's behavior.

## Acceptance

- AC-1 (REQ-1): two heads that change the same line answer a `conflict` entry naming the other card and the conflicting path, and two heads that change one file on different lines answer a `clean` entry with `same` · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::waiting_overlaps_name_a_conflict_and_a_shared_file`
- AC-2 (REQ-2): a waiting head that names no commit is listed `unjudged` with its reason, and the call answers a list, not an error · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::an_unreadable_head_is_unjudged_not_an_error`
- AC-3 (REQ-3, REQ-4): three heads where the second conflicts with the first leave the second out and name it under `overlaps` with the first card and the paths · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::the_queue_leaves_a_conflicting_head_out_and_names_it`
- AC-4 (REQ-5, REQ-9): two heads that share a file but merge cleanly stay in one group, and an unjudged pair stays in the groups · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::a_clean_pair_that_shares_a_file_stays_together`
- AC-5 (REQ-6): `card land-queue --preflight` with two review cards whose heads conflict answers `overlaps` and the ledger and refs are the same before and after · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::the_preflight_names_overlaps_and_writes_nothing`
- AC-6 (REQ-7): five heads where one is left out size the groups as four heads, not five · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::a_left_out_head_does_not_count_in_the_group_sizes`
- AC-7 (REQ-8): `card review` of a card whose head overlaps no other waiting head answers `waiting_overlaps: []` · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::a_review_with_no_overlap_answers_an_empty_list`
- AC-8 (REQ-1): `card review` through the CLI answers the conflict entry of AC-1 for two real review cards · verify: `cargo test --locked --offline --test card land_overlap_notice_cli::the_review_answer_carries_the_waiting_overlap`

## Scope

- write: `src/card/overlap.rs`, `src/card/land/queue.rs`, `src/card/work.rs`, `tests/card/land_overlap_notice_cli.rs`, `tests/card/main.rs` (the `card` area crate takes the test file; the tables gate refuses a top-level `tests/*.rs` there)
- read-only: `src/card/land/batch.rs`, `src/card/land/receipt.rs`, `src/card/landed.rs`, `src/landcore.rs`
- forbidden: `src/card/land.rs` and `src/card/land/batch.rs` (the landing, the join and `conflict_reason`), the guard, gate and verdict rules

## Plan

1. Write the failing tests of AC-1 to AC-7 in `tests/land_overlap_notice_cli.rs` on a temporary git repository (two and three heads cut from one tip), then AC-8 on a temporary home with two review cards.
2. In `src/card/overlap.rs` split `read_branch` so the files of a head can be read from a head id, and add `pub fn head_pairs` (the entries of one head against the others) and `pub fn split_conflicting` (the heads kept and the heads left out, in queue order).
3. In `src/card/land/queue.rs` expose the waiting heads (`pub(crate) fn waiting_heads`) from `picks`, call `split_conflicting` after `split_held`, size the groups on the kept heads and add `overlaps` to the answer.
4. In `src/card/work.rs` add `waiting_overlaps_of` beside `lands_on_check_result` (it never fails the review) and put its list in the review answer.
5. Run `moai spec check`, the affected tests and the card check; write the Result.

## Risks

- A pair is judged on the two heads' own merge base, not on the tip. A head that conflicts only with the tip is `needs_rejoin` as before; a pair that conflicts only after the earlier head lands cannot be seen here. The queue is advice for the common case, and the batch still judges the join.
- The queue judges every pair of the kept heads, so a queue of n heads runs up to n(n-1)/2 merge-trees. The queue is capped by the ledger's review cards (today under twenty), and each judgment writes only unreferenced tree objects that `git gc` removes.
- A head left out waits for a later round. If the earlier head never lands, the later one stays out; `overlaps` names the earlier card so the leader sees why.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The separation criterion is a `git merge-tree --write-tree` conflict of the two heads | The card names `git merge-tree`, and `overlap::judge_merge` already answers it for `card overlap`, `ended_holders` and the batch, so the three readers cannot disagree | Keep the answer lists and group on the file overlap instead |
| D-2 | A shared file with a clean merge is reported (`same`) but does not separate heads | The six failures of 2026-12-18 were line conflicts in a table line or a list; splitting every shared file would shrink batches for no gain | Separate on `same` too |
| D-3 | The earlier head of the queue order stays and the later one leaves | The queue already orders by the first PASS (the first review first); the head that waited longest should not wait again | Keep the later one |
| D-4 | `card review` never refuses over an overlap | Same as the existing `card overlap`: advice only; a refusal would stop a lane for another card's head | Add a refusal under its own SPEC |

## Result

구현 커밋은 `0c43b38621`이에요.

변경한 곳

- `src/card/overlap.rs`: `read_branch`를 쪼개 head id에서 바로 파일을 읽는 `read_head`를 만들었고, 한 head를 다른 head들과 견주는 `head_pairs`와 head를 남길 것과 뺄 것으로 가르는 `split_conflicting`을 더했어요.
- `src/card/land/queue.rs`: `waiting_heads`로 기다리는 head를 내놓고, `sized_groups`가 남은 head만으로 묶음 크기를 정해요. `land_queue`는 답에 `overlaps`를 더해요.
- `src/card/work.rs`: `waiting_overlaps_of`가 `card review` 답에 `waiting_overlaps`를 더해요. 이 함수는 리뷰를 실패시키지 않아요.

동작

- 두 head가 같은 줄을 바꿔 머지가 충돌하면 큐는 앞선 head를 남기고 뒤 head를 묶음에서 빼요. 뺀 head는 `overlaps`에 앞선 카드와 충돌 경로로 이름이 나와요.
- 같은 파일을 다른 줄에서 바꾸는 쌍은 머지가 깨끗해서 가르지 않고 `same`으로만 알려요(D-2).
- 읽을 수 없는 head는 `git merge-tree`가 경로 없는 충돌(status 1, 빈 답)로 답해요. `split_conflicting`은 경로 없는 충돌을 판정불가로 보고 두 head를 모두 두어요(REQ-5). `judge_merge` 자체는 바꾸지 않았어요.

검증

- `cargo test --locked --offline --test card land_overlap_notice_cli`(테스트 파일은 `tests/card/land_overlap_notice_cli.rs`예요): 테스트 8개 모두 통과, 종료 0 (moai-impl 보고). AC-1부터 AC-8까지 테스트 이름과 1:1로 맞아요: AC-1 `waiting_overlaps_name_a_conflict_and_a_shared_file`, AC-2 `an_unreadable_head_is_unjudged_not_an_error`, AC-3 `the_queue_leaves_a_conflicting_head_out_and_names_it`, AC-4 `a_clean_pair_that_shares_a_file_stays_together`, AC-5 `the_preflight_names_overlaps_and_writes_nothing`, AC-6 `a_left_out_head_does_not_count_in_the_group_sizes`, AC-7 `a_review_with_no_overlap_answers_an_empty_list`, AC-8 `the_review_answer_carries_the_waiting_overlap`.
- `card review` 답의 모양을 고정한 기존 테스트는 없어요(moai-impl이 `given_back`, `kept`, `spec_gate`를 grep으로 확인했어요).
- 카드 체크(`check affected --card`)와 가드 뮤턴트: not_run. 이 Result를 쓰는 시점에는 돌리지 않았고, 뮤턴트 결과는 READY 노트에 적어요.

한계

- 쌍은 두 head의 머지 베이스로만 판정해요. 팁과만 충돌하는 head는 지금처럼 `needs_rejoin`이고, 앞 head가 랜딩된 뒤에야 생기는 충돌은 보지 못해요.
- 큐는 뺀 head의 조인을 대신 하지 않아요. 뺀 head는 다음 라운드를 기다려요.
