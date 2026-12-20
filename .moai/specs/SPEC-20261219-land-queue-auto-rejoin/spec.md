---
id: SPEC-20261219-land-queue-auto-rejoin
title: "land-queue 자동 조인과 조인 줄 재리뷰"
status: approved
revision: 1
created: 2026-12-19
approval: {by: user, at: 2026-12-19, basis: "사용자 승인 2026-12-19 11:37 KST: SPEC-20261219-land-queue-auto-rejoin 1판, D-1~D-6 그대로, 리더 채팅 AskUserQuestion '승인'", digest: "sha256:060d0957326c7a89e8249b9b85be957ac0e4cf44d757a1558cc4f1c7d64a5bf6"}
---

# land-queue 자동 조인과 조인 줄 재리뷰

## Intent

PASS를 받은 head가 팁이 움직여서 stale이 되면, 지금은 리더가 조인을 직접 만들 길이 없어요. 사용자 결정 330(2026-12-14)과 2026-12-18 하루의 경험이 이걸 보여 줘요.

- 합침이 깨끗한 stale head는 `card land --resolve-tree`가 "풀 게 없다"며 거절해요. 깨끗한 조인은 `card land` 안에서만, 곧바로 랜딩하는 한 번의 호출로만 만들어져요.
- 다른 워크트리에서 머지하는 것은 moai-boundary 훅이 거절해요. 리더가 손으로 조인할 자리가 없어요.
- 그래서 2026-12-18에 두 카드는 레인이 새 팁 위에 커밋을 다시 올리고 `card repair`로 예약 위치를 옮겼어요. 이 길은 NeXT-Flow의 "레인은 움직인 팁을 머지하지 않아요"와 어긋나요.
- 조인이 만든 줄을 누가 다시 보는지가 정해져 있지 않아요. 충돌을 푼 조인은 "자기 PASS가 있어야 랜딩"인데, 그 PASS를 줄 리뷰어를 리더가 매번 손으로 골라요. 같은 날 두 카드는 이 왕복에서 리뷰가 두 번 돌았어요.

이 SPEC은 조인을 한 곳(`card rejoin`)에서 깨끗한 조인과 충돌 조인 모두 만들게 하고, `card land-queue`가 stale head를 만나면 깨끗한 조인은 직접 만들고 충돌 조인은 필요한 해결 명령을 정확히 알려 주게 해요. 조인이 만들어지면 조인에서 바뀐 줄만 가리키는 재리뷰를 작성자와 옛 보유자를 뺀 레인에 자동으로 배정해요.

## Docs

`moai card rejoin <C-n> --head <40hex> --by leader [--resolve-tree <tree>] [--preflight]`가 새로 생겨요. 리더가 stale head를 팁 위로 올리는 한 걸음이에요: 깨끗하면 인자 없이, 충돌하면 해결한 tree를 줘요. 답에는 조인 head, 재리뷰 배정, 리뷰어가 볼 diff 명령이 있어요. `card land-queue` 답에는 `rejoined`(만든 조인), `needs_resolution`(충돌 경로와 다음 명령), `rejoin_waiting`(조인의 PASS를 기다리는 head)이 더해져요. 흐름 문서 `next-flow.md`의 Landing 절과 `leader.md`의 land 단계가 이 순서로 바뀌어요. 랜딩 규칙과 게이트는 바뀌지 않아요.

## Interview

- Q1: 충돌 조인은 사람이 해결한 tree가 있어야 만들 수 있어요. 큐는 충돌 head에 대해 해결 명령만 정확히 알려 주고 리더가 tree를 만들어 `card rejoin --resolve-tree`로 넘기게 할까요? → A: 예(기본). 기계적으로 충돌을 푸는 길은 리더 판단을 대신하는 일이라 이 SPEC에 넣지 않아요(D-2).
- Q2: 깨끗하게 합쳐지고 공유 파일이 없는 stale head는 지금처럼 `card land` 안의 조인(원래 PASS가 덮어요)에 맡길까요? → A: 예(기본). 조인이 바꾼 줄이 없어서 재리뷰할 줄도 없어요(D-3).

## Non-goals

- 충돌을 기계가 푸는 일은 하지 않아요. 해결한 tree는 항상 사람(리더)이 줘요.
- `card land`, `card land-batch`의 조인과 `conflict_reason`, `card land --resolve-tree`는 바꾸지 않아요. 랜딩 경로와 게이트 규칙이 그대로여야 이 SPEC이 게이트를 약하게 하지 않아요.
- 레인이 새 팁에 머지하거나 리베이스하는 길은 열지 않아요. 조인은 리더만 만들어요.
- 조인이 만든 줄 밖(원래 head가 이미 PASS를 받은 줄)을 다시 리뷰하게 하지 않아요.
- 리뷰어 후보 규칙(`auditor_candidates`)은 바꾸지 않아요. 조인 head에 같은 규칙을 한 번 더 적용해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card rejoin` is given a card's stale head whose merge with the tip is clean, the command shall build a join commit whose first parent is the tip and whose second parent is the head, keep it under `refs/moai/rejoin/<card>/<join12>` and answer its id.
- REQ-2 (REQ-1): IF the head is not stale (the tip holds it, or the tip is on its first-parent line) or the merge cannot be judged, THEN the command shall refuse and change nothing.
- REQ-3: When `card rejoin` is given a card's stale head whose merge with the tip conflicts and `--resolve-tree` names a resolution tree, the command shall build the join with that tree as REQ-1 does and add the fixed resolution line to its message.
- REQ-4 (REQ-3): IF the merge conflicts and no `--resolve-tree` is given, or the tree is not a tree object of the repository or is the unmerged merge-tree result, THEN the command shall refuse, name the conflicting paths and the call that gives a resolution, and change nothing.
- REQ-5: When the command has built a join, it shall write one `REJOIN` note on the card that names the join, the audited head, the tip, the kind (`clean` or `resolved`), the paths the review covers and the diff command the reviewer runs. · failure: none — it records what REQ-1 and REQ-3 did.
- REQ-6: When the join is `resolved`, the command shall assign a reviewer for the join head by the candidate rule of `card auditor-candidates`, which leaves out every session that holds or held the card, wrote a commit of the card's own range or built the resolution.
- REQ-7: When the join is `clean` and its paths share a file with the commits the tip gained since the head's merge base, the command shall assign a reviewer as REQ-6 does. · failure: none — REQ-10 covers a missing reviewer for both kinds.
- REQ-8: While the join is `clean` and shares no file with the commits the tip gained, the command shall build no review request and leave the head to the landing's own join, covered by its PASS. · failure: none — it keeps today's behavior.
- REQ-9: When a reviewer is assigned for a join, the review request shall name the changed lines only: `git diff --cc <join>` for a `resolved` join, and `git diff <audited head> <join> -- <shared paths>` for a `clean` one. · failure: none — it only fixes what the request names.
- REQ-10 (REQ-6): IF no lane passes the candidate rule, THEN the command shall still keep the join and its note, say why no reviewer was assigned and leave the assignment to `card assign`.
- REQ-11: When `card land-queue` reads a pick whose head is stale and whose merge with the tip is clean, the queue shall build its join as `card rejoin` does and name it under `rejoined`.
- REQ-12 (REQ-11): IF the merge of a stale pick conflicts, THEN the queue shall build nothing, name the pick under `needs_resolution` with the conflicting paths and the `card rejoin --resolve-tree` call, and leave the other picks in their groups.
- REQ-13: While a pick has a join waiting for its PASS, the queue shall leave that pick out of every group and name it under `rejoin_waiting` with the join and its assigned reviewer.
- REQ-14: When a join's PASS is recorded for its head, the queue shall pick the join head as that card's head, so the batch takes it as an on-tip head. · failure: none — it reads the card's newest PASS like any other pick.
- REQ-15: While `--preflight` is given, `card rejoin` and `card land-queue` shall answer what they would build and assign and write no commit, ref, note, ledger row or assignment. · failure: none — read-only like the rest of the preflight.
- REQ-16: When a caller other than the session of the registered leader entry calls `card rejoin`, the command shall refuse and write nothing. · failure: none — the refusal is the behavior.

## Acceptance

- AC-1 (REQ-1, REQ-2): a stale clean head gets a join with the tip as first parent and the head as second parent and a ref under `refs/moai/rejoin`, and a head the tip holds is refused with the ledger unchanged · verify: `cargo test --locked --offline --test card land_rejoin_cli::a_clean_stale_head_gets_a_join_and_a_ref`
- AC-2 (REQ-3, REQ-4): a conflicting head with a resolution tree gets a `resolved` join whose message holds the resolution line, and without the tree, with a non-tree or with the unmerged merge-tree result it is refused naming the paths · verify: `cargo test --locked --offline --test card land_rejoin_cli::a_conflicting_head_needs_a_resolution_tree`
- AC-3 (REQ-5, REQ-9): the `REJOIN` note names join, audited head, tip, kind, paths and the diff command, and the command for a `resolved` join is `git diff --cc` · verify: `cargo test --locked --offline --test card land_rejoin_cli::the_rejoin_note_names_the_changed_lines_only`
- AC-4 (REQ-6, REQ-10): a `resolved` join is assigned to a lane that neither held the card nor wrote its commits, and with no such lane the join and note stay and the answer says why · verify: `cargo test --locked --offline --test card land_rejoin_cli::the_reviewer_is_never_an_author_or_an_old_holder`
- AC-5 (REQ-7, REQ-8): a clean join that shares a file with the tip's new commits assigns a reviewer, and one that shares none assigns none and builds no review request · verify: `cargo test --locked --offline --test card land_rejoin_cli::a_clean_join_is_reviewed_only_when_it_shares_a_file`
- AC-6 (REQ-11, REQ-12, REQ-13): `card land-queue` builds the clean join, names the conflicting pick under `needs_resolution` with its paths and call, and leaves a waiting pick out of the groups · verify: `cargo test --locked --offline --test card land_rejoin_cli::the_queue_rejoins_a_clean_pick_and_names_a_conflicting_one`
- AC-7 (REQ-14): after `card verdict --head <join>` the queue picks the join head and the batch lands it · verify: `cargo test --locked --offline --test card land_rejoin_cli::a_passed_join_is_picked_and_landed`
- AC-8 (REQ-15): both commands with `--preflight` leave refs, notes, ledger and assignment as they were · verify: `cargo test --locked --offline --test card land_rejoin_cli::the_preflight_writes_nothing`
- AC-9 (REQ-16): a caller that is not the registered leader session is refused and nothing is written · verify: `cargo test --locked --offline --test card land_rejoin_cli::only_the_leader_session_rejoins`
- AC-10 (REQ-5, REQ-12): the flow text names the order (`card land-queue`, then `card rejoin` for `needs_resolution`, then the reviewer's `card verdict`, then the landing) and the fixtures of the help text match · verify: `cargo test --locked --offline --test card land_rejoin_cli::the_flow_text_and_help_name_the_order`

## Scope

- write: `src/card/land/rejoin.rs` (new; the module path stays `card::rejoin`, and the tier 2 floor prefix `src/card/land` covers it), `src/card/mod.rs`, `src/card/land/queue.rs`, `src/card/overlap.rs`, `src/card/auditor_candidates.rs`, `src/ops/card.rs` (shared: written through `card line-lease`), `tests/card/land_rejoin_cli.rs`, `tests/card/main.rs`, `tests/fixtures/help/*.txt` (shared: only the `card rejoin` and `card land-queue` fixtures, through `card line-lease`), `docs/design-review/appendix/operations/card.md` (shared: through `card line-lease`), `skills/moai/references/flows/next-flow.md`, `skills/moai/workflows/leader.md`
- read-only: `src/card/land.rs`, `src/card/land/batch.rs`, `src/card/landed.rs`, `src/landcore.rs`, `src/card/roles.rs`
- forbidden: the landing, the join and `conflict_reason` of `src/card/land.rs` and `src/card/land/batch.rs`, the guard, gate and verdict rules

## Plan

1. Write the failing tests of AC-1 to AC-9 in `tests/card/land_rejoin_cli.rs` on a temporary git repository and a temporary home (a clean stale head, a conflicting one, two lanes that held or wrote the card, one lane that did not).
2. In `src/card/land/rejoin.rs` build the join with the same plumbing `card land` uses (`landcore::merge_tree`, `commit_tree`, the batch join message), the ref, the `REJOIN` note and the assignment; the reviewer rule comes from `auditor_candidates::evaluate` with the join's own range (tip..join, so only the card's own commits name its authors).
3. In `src/card/auditor_candidates.rs` accept the `REJOIN` note as a hand-back note that names a head and a base, so the existing assignment and `card wait --as reviewer` need no new path.
4. In `src/card/land/queue.rs` call the same function for each stale pick and add `rejoined`, `needs_resolution` and `rejoin_waiting` to the answer; a join with a PASS is picked through the existing `choose_head`.
5. In `src/ops/card.rs` add the `Rejoin` action, then the help fixture and the card operations appendix; write the flow text.
6. Run `moai spec check`, the affected tests and the card check; write the Result.

## Risks

- The queue now writes commits and refs (not the integration branch) on a real run. The ref name is fixed under `refs/moai/rejoin/` and `card worktree-gc` and `git gc` must keep it; the guard of the integration branch is not involved, and the dangerous-path run in a throwaway proves the ref is not the integration branch.
- A clean join that shares a file is reviewed on the shared paths only. A semantic clash between two heads that touch different files is not seen here; it stays the landing gate's job, as before.
- A resolved join is authored by the leader. The reviewer rule leaves out its builder, but a leader who is also an old holder of the card is covered only by the same exclusion list. The note records who built the join so the audit can see it.
- The join of a head waits for its PASS and keeps the pick out of the groups. If no reviewer answers, the card waits; `rejoin_waiting` names the join and the assigned reviewer so the leader sees why.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | One command, `card rejoin`, builds both kinds of join; `card land --resolve-tree` stays as it is | The refusal of a clean join is inside `card land`, which also lands; a command that only joins has no reason to refuse a clean join | Fold `card rejoin` back into `card land` under its own SPEC |
| D-2 | The queue builds only clean joins; a conflict needs the leader's resolution tree | A resolution is a judgment about two heads; building one by machine is authored work no session verified | Add a resolver under its own SPEC |
| D-3 | A clean join is reviewed only when it shares a file with what the tip gained | A clean join that shares no file changes no line a PASS has not covered; a review would cost a round for nothing | Review every stale join |
| D-4 | The review request is the changed lines of the join, `git diff --cc` or the shared paths | The card says "조인에서 바뀐 줄만"; a full re-review repeats the PASS | Name the whole range |
| D-5 | The join's range for the candidate rule is `tip..join` | It holds only the card's own commits, so the authors of the tip's commits are not excluded for nothing | Use `audited head..join` |
| D-6 | The join is kept by a ref under `refs/moai/rejoin/` | A commit object alone can be collected before its reviewer reads it | Keep the id in the note only |

## Result

범위: `912f92a56b47..08c1eee813ff`. 모두 헤드 `08c1eee813ff`에서 돌린 결과예요.

- AC-1: met — `cargo test --locked --offline --test card land_rejoin_cli` 12개 통과 (`a_clean_stale_head_gets_a_join_and_a_ref`)
- AC-2: met — 같은 실행 (`a_conflicting_head_needs_a_resolution_tree`)
- AC-3: met — 같은 실행 (`the_rejoin_note_names_the_changed_lines_only`)
- AC-4: met — 같은 실행 (`the_reviewer_is_never_an_author_or_an_old_holder`)
- AC-5: met — 같은 실행 (`a_clean_join_is_reviewed_only_when_it_shares_a_file`)
- AC-6: met — 같은 실행 (`the_queue_rejoins_a_clean_pick_and_names_a_conflicting_one`)
- AC-7: met — 같은 실행 (`a_passed_join_is_picked_and_landed`)
- AC-8: met — 같은 실행 (`the_preflight_writes_nothing`)
- AC-9: met — 같은 실행 (`only_the_leader_session_rejoins`)
- AC-10: met — AC가 적은 `land_rejoin_cli::the_flow_text_and_help_name_the_order`가 커밋된 흐름 문서(`git show HEAD:`)의 순서와 `card rejoin --help`의 플래그를 확인해요. 흐름 문서를 파일로 읽는 확인은 저장소 스캔 표에 올라 있는 `next_flow_skill_scan::flow_reference_names_the_rejoin_order`가 작업 파일에 대해 한 번 더 해요. `tests/fixtures/help/`의 고정 파일은 바꾸지 않았어요(`card rejoin` 고정 파일이 없어요).

### 바꾼 파일

- `src/card/land/rejoin.rs` (새 파일): 모듈 경로는 `card::rejoin`이고 `src/card/mod.rs`에서 `#[path]`로 이어요. `src/card/rejoin.rs`에 두었더니 `card_floor_walk`가 실패해서 tier 2 바닥 접두사 `src/card/land` 아래로 옮겼어요.
- `src/card/mod.rs`, `src/card/land/queue.rs` (`rejoin_stale`: `rejoined`, `needs_resolution`, `rejoin_waiting`; `needs_resolution` pick마다 `needs_rejoin`에 `join_failed` 항목을 남겨요), `src/card/overlap.rs` (`tip_shared_files`), `src/card/auditor_candidates.rs` (`REJOIN` 노트를 `ready_range`, `evaluate_with`, `assign_for_join`이 읽어요), `src/ops/card.rs` (`Action::Rejoin`, `card line-lease`로 적용)
- 테스트: `tests/card/land_rejoin_cli.rs`(12개), `tests/card/main.rs`, `tests/cli_success_terminal.rs`(`card rejoin` WALK 행), `tests/next_flow_skill_scan.rs`(흐름 순서 테스트; 실행 중에 `next-flow.md`를 읽는 테스트는 저장소 스캔 표에 올라야 해서 여기로 옮겼어요)
- 문서: `skills/moai/references/flows/next-flow.md`(8189 -> 8163바이트), `skills/moai/workflows/leader.md`(10799 -> 10865바이트)

### 보안 검토에서 고친 것

`reused()`는 `REJOIN` 노트의 작성자가 리더이고 출처가 local이며 조인의 `^1`이 팁, `^2`가 head일 때만 노트를 믿어요 (`a_forged_rejoin_note_is_never_reused`).

### 검증

- `cargo test --locked --offline --test card land_rejoin_cli`: 12개 통과
- `cargo clippy --offline --locked --all-targets -- -D warnings`: exit 0
- `moai check affected --card 912f92a56b47..08c1eee813ff`: `result=PASS` (targets=182, selection=card, 요약 `target/check-affected-08c1eee813ff/summary.txt`). `target/check-affected-8eb71d2e5419`의 재실행이에요. 앞선 실행은 테스트 단계가 `card_floor_walk`에서 한 번 실패했고 위 이동으로 고쳤어요.
- 위험 경로: 실제 바이너리로 던질 저장소에서 `card rejoin`을 돌렸어요(`target/throwaway/danger-rejoin-1` 깨끗한 조인, `danger-rejoin-3` 충돌 조인과 `--resolve-tree`). 조인 부모는 팁과 head, ref `refs/moai/rejoin/<card>/<join12>`가 남고 통합 팁은 그대로예요. 같은 호출을 되풀이하면 만든 조인을 재사용하고, preflight는 아무것도 쓰지 않아요. 리더가 아닌 세션과, 트리 없는 충돌, 커밋 id, 병합 안 된 merge-tree 결과는 거절돼요(충돌은 경로를 이름으로 알려요).
- 가드 뮤턴트(모두 잡힘, exit 101): `reused`의 부모 루프, `newest_rejoin_note`의 작성자 AND, 리더 게이트, `--resolve-tree`의 충돌 표식 검사, 커밋 작성자 제외, `previous_sessions` 제외, `tip_shared_files` 비움, 큐 preflight 가드. 테스트하지 않은 것: 조인을 만든 세션 제외(`extra_authors`). 리더 세션은 레인이 아니라서 닿는 경우가 없어요.

### 남은 것과 not_run

- 카드 세트를 넘는 넓은 `check affected` 전체 집합은 돌리지 않았어요(not_run). Windows와 Linux 결과는 주장하지 않아요.
- `card note`는 `REJOIN `으로 시작하는 레인의 노트 본문도 여전히 받아요. 믿지 않을 뿐이에요(위 보안 검토).
- 조인 정보는 구조화된 이벤트가 아니라 자유 텍스트 노트에서 읽어요.
- `docs/design-review/appendix/operations/card.md`(카드 연산 부록)는 바꾸지 않았어요.
- 이 레인의 사고: 에이전트의 픽스처 스크립트가 실제 저장소에서 git 명령을 돌렸어요(HEAD가 main으로 옮겨졌고, 가지 `integ`, `integ-work`, `lane` 세 개와 가짜 레인 레지스트리 파일 하나가 남았어요). HEAD는 되돌렸고, 가지와 파일은 리더가 정리하도록 남겨 뒀어요.
