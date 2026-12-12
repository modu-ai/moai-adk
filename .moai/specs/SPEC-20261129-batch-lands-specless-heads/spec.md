---
id: SPEC-20261129-batch-lands-specless-heads
title: "land-batch가 SPEC 없는 카드의 tier 0/1 head도 묶음에 넣어요"
status: approved
revision: 2
created: 2026-11-29
approval:
  by: user
  at: 2026-11-29
  basis: "카드 결정 노트 11537(리더 기록, 2026-11-29T23:40:21Z): 사용자가 리더 세션의 질문 도구로 직접 \"승인, 더 엄격하게 (추천)\"을 골랐어요. 물은 대상은 revision 1(커밋 05d120e623, approval_digest sha256:e9cd5193a524…)이고, 고른 답이 D-3을 대안(floor 경로에 더해 verdict의 tier 2도 제외)으로 정했어요. revision 2에서 달라진 글(Interview, Intent 한 문장, REQ-1, REQ-2, AC-2, 읽기 전용 경로 한 줄, Plan, Risks, D-1, D-3)은 선택 뒤에 레인이 적었고, 그래서 approval_digest가 사용자에게 보인 revision 1의 값과 달라요. 사용자는 revision 2의 글을 보지 않았어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:b13ebd1411c1ae14447900a55ec455b3cad8de8a001e96b1b747c36b0b710894"
---

# land-batch가 SPEC 없는 카드의 tier 0/1 head도 묶음에 넣어요

## Interview

- Q1: SPEC 없는 카드도 tier 0·1이면 묶음에서 함께 랜딩하게 하는 게이트 변경을 승인할까요, 그리고 SPEC 없는 카드를 계속 빼는 기준(D-3)은 무엇으로 할까요? → A: "승인, 더 엄격하게 (추천)". 고른 답의 설명: "승인해요. 민감한 경로(삭제, 권한, 게이트, HOME)를 건드리는 카드나, 리뷰어가 tier 2로 판정한 카드는 지금처럼 SPEC이 있어야 랜딩해요. 게이트가 느슨해지는 범위가 가장 작아요." 사용자가 리더 세션의 질문 도구에서 직접 골랐어요(카드 결정 노트 11537).

## Intent

tier 0/1 카드는 SPEC 을 쓰지 않는데(`plan.md` Card branches), `moai card land-batch` 는 SPEC 없는 카드를 `no_spec` 으로 빼요. 이유는 join 커밋의 제목과 `Moai-Spec` 줄에 SPEC 이름이 필요해서예요. 그래서 그 카드는 `card land` 로 혼자 랜딩해야 하고, `card land` 는 tip 에서의 fast-forward 만 받아서 묶음이 이어지는 동안 계속 다시 머지하게 돼요(2026-11-29~30 에 같은 원인이 세 번 되풀이됐어요).

`SPEC-20261124-card-select-batch-land` 의 REQ-18("SPEC 없는 카드의 head 는 뺀다")을 tier 2 head 에만 남기고, 같은 SPEC 의 REQ-16(join 커밋 이름)은 SPEC 없는 head 의 이름 형식을 더해요. 그 SPEC 문서는 고치지 않아요. tier 2 head 는 tier 2 floor 경로를 바꾸거나, 카드에 tier 2 를 말한 verdict 기록이 있는 head 예요(D-3).

## Non-goals

- 감사 verdict, self_verdict, lander_review, receipt, scan, docs, first-parent, tier floor 검사는 바꾸지 않아요. 묶음은 head 마다 지금과 같은 랜딩 검사를 불러요.
- `card land`(단독)와 `card land-sync` 는 바꾸지 않아요.
- 묶음의 크기, leader 확인, wide check, 나누기, tip 이동 처리는 그대로예요.
- 답의 키는 늘리지 않아요.

## Requirements

- REQ-1: When a batch pair names a card with no SPEC whose head changes no tier 2 floor path and whose card holds no verdict record that states tier 2, the command shall join and land that head with the other heads of the batch. · failure: none — 판정할 수 없는 경우는 REQ-2 가 정해요.
- REQ-2: IF a card with no SPEC changes a tier 2 floor path, holds a verdict record that states tier 2, or its floor or verdict records cannot be read, THEN the command shall drop that head with the reason `no_spec: the card names no SPEC, so its join commit cannot name one`.
- REQ-3: The command shall name a join commit of a head with no SPEC `merge(next-flow): head <12 hex> into <branch>` with the `Moai-Session` and `Moai-Verified: none` trailers, no `Moai-Spec` trailer and no card number.
- REQ-4: The command shall keep every other refusal, drop reason, answer key, ledger event and the join message of a head with a SPEC unchanged.

## Acceptance

- AC-1 (REQ-1, REQ-3): SPEC 없는 tier 0/1 head 와 SPEC 있는 head 가 wide check 한 번으로 함께 랜딩되고, SPEC 없는 head 의 join 커밋 메시지가 REQ-3 의 형식이에요. 구현 전에 실패하는 것을 먼저 확인해요. verify: `cargo test --locked --offline --test card card_land_batch`
- AC-2 (REQ-2): tier 2 floor 경로를 바꾸는 SPEC 없는 head, tier 2 를 말한 verdict 기록이 있는 SPEC 없는 head, verdict 기록을 읽을 수 없는 SPEC 없는 head 는 지금과 같은 `no_spec` 문구로 빠지고 나머지 head 는 랜딩돼요. verify: `cargo test --locked --offline --test card card_land_batch`
- AC-3 (REQ-4): 랜딩 경계 characterization 테스트가 통과해요. 바뀌는 것은 SPEC 없는 픽스처 head 의 입력(floor 경로를 바꾸게 해서 `no_spec` 문구를 계속 고정)과 `land_batch_git_calls.txt` 의 floor 읽기 줄뿐이고, 기대 문구와 assert 는 줄이지 않아요. verify: `cargo test --locked --offline --test card card_land_boundary`
- AC-4 (REQ-1): `plan.md` 의 Card branches 안내가 새 동작을 말하고 그 문구를 고정한 테스트가 통과해요. verify: `cargo test --locked --offline --test sdd_guidance card_branch`

## Scope

- write: `src/card/land/batch.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `tests/card/card_land_boundary_cli.rs`
- write: `tests/fixtures/land_boundary/**`
- write: `skills/moai/workflows/plan.md`
- write: `tests/sdd_guidance.rs`
- write: `.moai/specs/SPEC-20261129-batch-lands-specless-heads/spec.md`
- read-only: `src/card/land/check.rs`
- read-only: `src/card/land.rs`
- read-only: `src/ledger/workflow.rs`
- forbidden: `src/gate.rs`
- forbidden: `CLAUDE.md`

공유 파일 `skills/moai/references/source-manifest.json`(`plan.md` 의 해시)은 라인 리스로 써요.

## Plan

1. 열한 번째 묶음의 새 tip `32dc8718d2`(랜딩 경계 `src/landcore` 포함)을 이 브랜치에 한 번 머지하고 `batch.rs` 와 characterization 테스트를 다시 읽어요.
2. AC-1·AC-2 의 실패하는 테스트를 먼저 커밋해요.
3. `attach_specs`: SPEC 없는 카드는 레저의 verdict 기록(`workflow::verdict_events`)을 읽어 말한 tier 의 가장 큰 값을 구하고, tip 과 그 값으로 `check::floor_tier` 를 불러요(랜딩과 `bundle check` 가 쓰는 같은 규칙). verdict 행 수와 읽힌 수가 다르면 읽을 수 없는 것으로 봐요(`card show` 와 WIP 한도가 쓰는 방식). 결과가 2 이거나 읽지 못하면 지금 문구로 빼고, 아니면 남겨요. `Item.spec` 은 `Option<String>` 이 되고 join 메시지와 trailer 가 REQ-3 을 따라요. 새 git 호출은 `src/landcore` 를 거쳐요.
4. 경계 characterization 의 픽스처 입력과 골든, `plan.md` 문장, `sdd_guidance` 문구, manifest 해시를 고쳐요.
5. 새 거절 판정 테스트의 guard 뮤턴트를 돌리고 카드 체크 후 READY 를 내요.

## Risks

- 게이트 동작을 바꾸지만 floor 경로를 바꾸지 않고 리뷰어도 tier 2 로 판정하지 않은 head 는 SPEC 없이도 묶음에 들어가요. 지금도 `card land` 단독으로는 들어가요.
- verdict 기록은 묶음을 시작할 때 한 번 읽어요. wide check 가 도는 동안 새로 기록된 tier 2 는 이 판정에 들어가지 않아요(새 FAIL 은 지금처럼 랜딩이 거절해요).
- verdict 가 없는 SPEC 없는 head 는 이제 join 과 wide check 를 거친 뒤 preflight 에서 `land_refused: … no_pass` 로 빠지고, 남은 head 는 다시 join 해 체크하고 랜딩해요(SPEC 있는 head 와 같아요). 묶음은 멈추지 않지만 wide check 가 한 번 더 들어요. 지금은 시작할 때 빠져요. (승인 뒤 2026-11-30 에 코드를 읽고 "묶음이 멈춰요"라는 틀린 문장을 바로잡았어요. 승인 digest 가 덮는 글은 바뀌지 않았어요.)
- floor 는 tip 에서 head 까지의 전체 변화에 더해, head 가 새로 넣는 커밋마다 재요(감사 노트 11601, 2026-11-30). 전체 변화만 보면 묶음의 다른 head 가 더한 floor 파일을 되돌리는 head 가 아무것도 바꾸지 않은 것으로 보여요. 그래서 자기 브랜치에서 floor 파일을 고쳤다가 되돌린 head 도 함께 빠져요.
- 머지 커밋은 두 부모를 git 이 머지한 tree 와 다른 부분을 그 커밋의 변화로 재요. 부모가 셋 이상인 머지, 부모 없는 커밋, git 이 머지를 계산하지 못한 커밋이 있으면 빠져요. 줄 더하기만 floor 에서 빼는 scan registry 파일의 충돌을 머지 커밋에서 푼 head 는 충돌 표시 줄이 지워진 것으로 읽혀 빠질 거예요(코드로만 읽었어요).
- join 제목에 SPEC 이 없으면 그 랜딩을 SPEC 이름으로 찾을 수 없어요. head 12자리와 레저의 `landed` 이벤트로 찾아요.
- tip 이 이미 가진 SPEC 없는 head 는 floor 를 읽을 수 없는 것(REQ-2)으로 보고 빼요. tip 에서 그 head 까지의 범위가 비어서 바뀐 경로가 없는 것처럼 읽혀요(감사 노트 11573, 2026-11-30). verdict 의 base 로 다시 재는 방법은 reviewer 가 적는 base 에 기대서 고르지 않았어요. floor 를 바꾸지 않은 head 도 함께 빠져요.
- head 의 커밋 가운데 일부만 tip 에 이미 있으면 floor 는 head 가 tip 에 더하는 것으로 재요(`card land`, `bundle check` 와 같은 계산). 이미 들어간 커밋이 바꾼 경로는 세지 않아요.
- 묶음이 SPEC 없는 head 의 join 을 옮긴 뒤 카드를 닫기 전에 멈추면, 다시 돌린 묶음은 그 head 를 `no_spec` 으로 빼요. 이 경우의 마무리(`card land`)는 실행해 보지 않았어요.

## Docs

- `skills/moai/workflows/plan.md` 의 Card branches 2단계 문장.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 이 변경은 tier 2 로 다뤄요. | floor 경로만 보면 1 이지만(`src/card/` 는 `gate::TIER2_PREFIXES` 에 없어요) 랜딩 명령의 거절 하나를 일부 head 에서 없애는 게이트 동작 변경이에요. 사용자가 tier 2 로 승인했어요(카드 결정 노트 11537) | 다른 tier 로 바꾸려면 SPEC 을 고쳐 다시 승인받아요 |
| D-2 | SPEC 없는 head 의 join 제목은 `merge(next-flow): head <12 hex> into <branch>` | 카드 번호는 커밋 메시지에 쓰지 않아요. `src` 에서 join 제목을 해석하는 곳은 없어요 | 제목 형식 한 줄과 테스트를 바꿔요 |
| D-3 | SPEC 없는 head 는 tier 2 floor 경로를 바꾸거나, 카드의 verdict 기록 가운데 하나라도(head·리뷰어·PASS/FAIL 을 가리지 않고) tier 2 를 말하면 빼요. | 사용자 선택 "승인, 더 엄격하게"(카드 결정 노트 11537). `batch.rs` 가 레저의 verdict 기록을 직접 읽으므로 `card land` 의 답과 키는 바뀌지 않아요 | floor 경로만 보도록 바꾸려면 SPEC 을 고쳐 다시 승인받아요 |

## Result

- AC-1: met — `specless_tier_zero_and_one_heads_join_a_batch_and_name_their_head` 가 구현 전에 실패했고(`3b25599f6c`), 지금 `card_land_batch` 36개가 통과해요. tip 을 깨끗이 머지한 head 와 floor 밖의 충돌을 푼 head 도 묶음에 들어가요.
- AC-2: met — floor 경로, tier 2 verdict, 읽을 수 없는 verdict 행, 읽을 수 없는 floor, tip 이 이미 가진 head, 묶음의 floor 변화를 되돌리는 head, 머지 커밋이 따로 고친 head 일곱 테스트가 통과해요. 앞의 넷은 옛 코드에서도 통과했고(SPEC 없는 head 를 모두 뺐어요), 지키는 것은 guard 뮤턴트(모두 실패로 잡혔어요)로 확인했어요.
- 첫 리뷰는 FAIL 이었어요(감사 노트 11573): tip 이 이미 가진, floor 경로를 바꾼 SPEC 없는 head 를 `moved:false` 로 랜딩하고 카드를 닫았어요. `specless_head_the_tip_already_holds_is_dropped` 가 고치기 전에 실패했고(`f1da4ef96d`), `82ef51765b` 에서 고쳤어요.
- 두 번째 리뷰도 FAIL 이었어요(감사 노트 11601): 같은 묶음에서 SPEC 있는 head 가 더한 floor 파일을 SPEC 없는 head 가 되돌리면 랜딩돼 그 파일이 사라졌어요. `specless_head_that_undoes_a_floor_change_of_the_batch_is_dropped`(순서 둘 × 쌓은 커밋 둘)와 `specless_head_with_an_edited_merge_is_dropped` 가 고치기 전에 실패했고(`408fa18ef0`), `7bed74b9ae` 에서 고쳤어요. 그 수정은 floor 밖의 충돌을 푼 머지까지 빼서 REQ-1 과 어긋났어요. `specless_head_that_resolved_a_conflicting_merge_joins` 로 먼저 확인하고(`2cd2b355f1`) `a8868c3c8c` 에서 고쳤어요.
- AC-3: met — `card_land_boundary` 14개가 통과해요. 골든은 테스트의 쓰기 모드로 다시 만들어 id 번호가 새로 매겨졌고, id 를 빼고 base 와 비교하면 늘어난 것은 git 호출 다섯 줄(floor 읽기 셋, tip 포함 여부 읽기 둘)뿐이에요.
- AC-4: met — `sdd_guidance card_branch` 4개가 통과해요.
- 확인하지 않은 것: verdict 조회 쿼리 자체가 실패하는 경로는 테스트가 강제하지 않고 코드로만 읽었어요. Linux·Windows 는 돌리지 않았어요.
- 후속: `docs/later.md:34` 가 적은 문제를 이 변경이 풀어요(쓰기 범위 밖이라 고치지 않았어요).
