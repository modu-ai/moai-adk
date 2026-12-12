---
id: SPEC-20261209-card-overlap-merge-tree
title: "열린 카드끼리 겹치는 파일과 머지 충돌을 명령이 먼저 계산해요"
status: approved
revision: 1
created: 2026-12-09
branch: card/card-overlap-merge-tree-20261209
approval: {by: user, at: 2026-12-09, basis: "리더의 USER-DECISION 노트 13737과 결정 로그 128행(2026-12-09): 사용자가 기본값대로 승인했어요(Q1~Q4). 작성 레인이 head 20f5f552e3에서 `moai spec show`가 같은 digest를 내는 것을 읽고 옮겨 적었어요.", digest: "sha256:9f243b1932ab5c0b21d4c9f3ef37d3f395629f9de1c766e5480242798fc9204f"}
---

# 열린 카드끼리 겹치는 파일과 머지 충돌을 명령이 먼저 계산해요

## Interview

- Q1: 리뷰 중인 카드가 바꾼 파일은 어디서 읽을까요: 카드 브랜치의 변경(기본값)과 READY 노트의 head 중에서요. → A: 카드 브랜치로 정했어요(사용자 승인, 2026-12-09)(예약이 브랜치를 끝까지 들고 있고, 노트의 head는 레인이 쓴 글이라 늦거나 틀릴 수 있어요).
- Q2: `card take`와 `card scope`가 리뷰 중인 카드와 겹치면 알리기만 할까요, 막을까요? → A: 알리기만으로 정했어요(사용자 승인, 2026-12-09; 기존 `overlaps`와 같은 규칙, `SPEC-20261125-card-no-file-locks`).
- Q3: 머지 워크트리를 만들기 전에 `merge-tree`로 충돌을 판정하자는 별도 카드를 이 SPEC에 합칠까요? → A: 합치기로 정했어요(사용자 승인, 2026-12-09; 같은 `merge-tree` 판정이 두 곳에 필요해요; REQ-11이 그 카드를 덮고, 랜딩 뒤 리더가 그 카드를 닫아요).
- Q4: 충돌하는 head를 묶음에서 어떻게 다룰까요? → A: 지금처럼 떨어뜨리되(사용자 승인, 2026-12-09), 이유에 충돌한 파일과 상대 카드를 적어요(순서 바꾸기는 하지 않아요).

## Intent

2026-12-09, 같은 훅 파일 `src/hook_bash_boundary.rs`를 바꾸는 카드 넷이 열려 있었고 그중 하나가 랜딩에 세 번 실패했어요. join이 충돌하고, 충돌을 푼 join은 tier 2라 새 체크와 새 리뷰를 받고, 그 사이에 다른 카드가 랜딩해 다시 충돌했어요(리더의 재발 근거 노트).

원인은 둘이에요. (1) 겹침을 알려 주는 곳은 `card take`와 `card scope`의 `overlaps`뿐인데, 그 목록은 열린 예약의 범위(`reservation_scope` 행)를 읽고 `card review`는 `keep`이 말하지 않은 경로를 모두 돌려줘요. 그래서 리뷰를 기다리는 카드는 파일을 바꿨는데도 범위가 비어 있고, 새 카드는 같은 파일을 받아도 아무 경고가 없어요. 읽은 곳: `src/ledger/scope_return.rs`(`review_keeping`), `src/ledger/reservation.rs`(`other_patterns`, `ACTIVE_STATUSES`). (2) 묶음은 `join`에서 충돌 head를 이미 떨어뜨리지만(`src/card/land/batch.rs`, `join` → `landcore::merge_tree_text`), 이유가 어느 카드와 어느 파일 때문인지 말하지 않고, 한 카드씩 손으로 합치는 `stale_base` 길에는 충돌 여부를 미리 알리는 곳이 없어요.

이 SPEC은 계산을 명령이 하게 해요: 열린 카드(진행 중·리뷰 중)가 실제로 바꾼 파일의 겹침과 `shared_files` 겹침, 그리고 두 head의 머지 충돌을 `git merge-tree --write-tree`로 판정해 디스패치 전에 리더가 읽어요.

읽은 자료(2026-12-09): git 공식 문서 `git-merge-tree`(https://git-scm.com/docs/git-merge-tree, 읽기 성공) — 옵션 `--write-tree`(기본 모드), `--name-only`("just provide a list of filenames with conflicts"), `--no-messages`, `--merge-base`, `-z`; 종료 코드 "For a successful, non-conflicted merge, the exit status is 0. When the merge has conflicts, the exit status is 1."와 "If the merge is not able to complete (or start) due to some kind of error, the exit status is something other than 0 or 1 (and the output is unspecified)."; "does not read from or write to either the working tree or index"와 "a new toplevel tree object is created"(그래서 이 명령은 참조·인덱스·작업 폴더는 건드리지 않고 연결되지 않은 tree 객체만 남겨요, 묶음의 join과 같아요). 최소 버전: 문서 쪽은 이름을 대지 않아요. Git 2.38.0 릴리스 노트(`RelNotes/2.38.0.txt`, 태그 v2.38.0)가 "git merge-tree" learned a new mode where it takes two commits and computes a tree라고 알리고(플래그 이름은 노트에 없어요) 문서의 개정 목록이 2.38.0(2022-10-02)을 보여 줘서, 이 모드가 보이는 가장 이른 버전은 2.38.0이에요. `--name-only`·`--no-messages`가 어느 버전에서 더해졌는지는 두 자료에 없어요(`unverified`): 이 저장소의 `src/bundle.rs`가 이미 같은 두 옵션으로 부르고, 이 머신은 `git version 2.54.0`이에요.

## Docs

리더는 디스패치 전에 `moai card overlap`을 한 번 읽어요. 예: 열린 카드 `<a>`(리뷰 중)와 `<b>`(진행 중)가 `src/hook_bash_boundary.rs`를 같이 바꾸면 답이 쌍 하나를 `same: ["src/hook_bash_boundary.rs"]`, `merge: conflict`, `conflict_paths`와 함께 적고 `order`가 `<a>`를 먼저, `<b>`를 `land_after: <a>`로 놓아요. 새 카드를 받기 전에는 `moai card overlap --paths src/hook_bash_boundary.rs`로 어느 열린 카드가 그 파일을 이미 바꿨는지 봐요. `card take`와 `card scope`의 답에는 같은 정보가 `landing_overlaps`로 붙어요. `card land-batch`가 충돌하는 head를 떨어뜨릴 때는 이유가 `conflict: <a> and <b> both change src/hook_bash_boundary.rs` 꼴이고, `card land`가 `stale_base`를 답할 때는 `join: clean` 또는 `join: conflict` 와 그 경로가 같이 와서, 머지 워크트리를 만들기 전에 합치기가 쉬운지 알아요.

## Non-goals

- 겹치는 카드를 막거나 순서를 강제하는 것. 이 SPEC은 알리고 순서를 권해요(D-2).
- 충돌을 자동으로 풀거나 join 커밋을 대신 만드는 것, 그리고 랜딩 규칙(CAS, 판정, tier 바닥)을 바꾸는 것.
- `skills/moai/**`, `CLAUDE.md`, `docs/leader-rules.md`의 문장: 이 명령이 랜딩된 뒤 따로 맞춰요. 카드 기준 3(개인 메모의 손 비교 규칙이 필요 없어졌다는 보고)은 리더에게 보고하는 일이에요.
- 훅 파일 `src/hook_bash_boundary.rs`와 그 테스트: 건드리지 않아요.
- Windows·Linux 결과(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `moai card overlap` runs without `--paths`, the command shall list each card that is active or in review with the files its branch changed since its merge base with the integration branch.
- REQ-2 (REQ-1): IF the branch of a card cannot be read (the ref is missing or no merge base exists), THEN the command shall answer that card as `unjudged` with the reason and judge the other cards.
- REQ-3: When two listed cards changed the same file, the command shall answer that pair with those files and mark each file that `shared_files` of the profile names · failure: none — it only lists the intersection of two lists.
- REQ-4: When the branches of a pair of cards both exist, the command shall judge the pair with `git merge-tree --write-tree --name-only --no-messages` and answer `clean`, or `conflict` with the conflicting paths.
- REQ-5 (REQ-4): IF `git merge-tree` ends with a status other than 0 or 1, THEN the command shall answer the pair as `unjudged` with the reason and keep every other answer.
- REQ-6: When a pair overlaps, the command shall give an order that puts a card in review before an active card and the card with the earlier `card.review` event first, and name each later card with `land_after` · failure: none — the order is advice and refuses nothing.
- REQ-7: When `--paths` is given, the command shall answer each open card with the files of its branch that the given paths cover by the pattern rule of card scopes · failure: none — it only lists matches.
- REQ-8: The command shall change no ref, no ledger row, no index and no work tree · failure: none — it writes nothing but the unreferenced tree objects that `git merge-tree` creates.
- REQ-9: When `card take` or `card scope` answers the overlaps of a scope, the answer shall carry `landing_overlaps`, the cards in review whose changed files that scope covers, and no refusal follows from it · failure: none — it only adds a field.
- REQ-10: When `card land-batch` drops a head because its join conflicts (also with `--preflight`), the reason shall name the conflicting paths and the card whose head or the integration tip they conflict with · failure: none — the head was dropped before and only its reason text grows.
- REQ-11: When `card land` answers `stale_base`, the answer shall carry `join: clean`, or `join: conflict` with the conflicting paths, judged by `git merge-tree` of the tip and the head before any worktree exists · failure: none — it only adds a field to a refusal.
- REQ-12 (REQ-11): IF `git merge-tree` ends with a status other than 0 or 1, THEN the answer shall carry `join: unjudged` with the reason.

## Acceptance

- AC-1 (REQ-1, REQ-3): 임시 저장소 둘째 카드가 첫째 카드와 같은 비공유 파일을 바꾼 두 브랜치에서, 리뷰 중인 첫째 카드(범위가 비었어요)가 그 파일과 함께 쌍에 나와요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli a_card_in_review_still_overlaps_by_its_changed_files`
- AC-2 (REQ-3): 겹치는 파일이 `shared_files`에 들면 쌍이 그 파일을 `shared`로 표시해요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli a_shared_file_is_marked_in_the_pair`
- AC-3 (REQ-4): 같은 줄을 다르게 바꾼 두 head는 `merge: conflict`와 충돌 경로를, 다른 줄이나 다른 파일이면 `merge: clean`을 답해요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli the_pair_is_judged_by_merge_tree`
- AC-4 (REQ-2, REQ-5): 브랜치가 없는 카드는 `unjudged`로 나오고 나머지는 판정돼요. `git`이 `merge-tree`를 거절하는 픽스처(종료 코드 129)는 `unjudged`와 이유를 답하고 다른 답을 지우지 않아요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli an_unreadable_branch_or_old_git_is_unjudged`
- AC-5 (REQ-6): 쌍의 순서가 리뷰 중인 카드, 이른 `card.review`, 진행 중인 카드 순이고 뒤 카드가 `land_after`로 앞 카드를 이름 대요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli the_order_puts_review_before_active`
- AC-6 (REQ-7): `--paths`가 가리키는 파일을 바꾼 열린 카드가 답에 나와요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli paths_name_the_open_cards_that_changed_them`
- AC-7 (REQ-8): 명령 전후로 ref, 원장 행, 인덱스, 작업 폴더가 같아요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli the_command_changes_no_ref_ledger_index_or_work_tree`
- AC-8 (REQ-9): `card take` 답에 `landing_overlaps`가 리뷰 중인 카드를 담고 take는 성공해요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli take_names_the_cards_in_review_that_changed_the_scope`
- AC-9 (REQ-10): 서로 충돌하는 두 head를 `land-batch --preflight`에 주면 뒤 head가 `conflict:`로 떨어지고 이유가 파일과 상대 카드를 이름 대요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli a_conflicting_head_is_dropped_naming_the_paths_and_the_card`
- AC-10 (REQ-11, REQ-12): 팁이 움직인 `stale_base` 답이 `join: clean`, `join: conflict`와 경로, `join: unjudged`를 사실대로 담아요 · verify: `cargo nextest run --locked --offline --test card_overlap_cli stale_base_names_the_join_before_a_worktree_exists`

## Scope

- write: `.moai/specs/SPEC-20261209-card-overlap-merge-tree/spec.md`
- write: `src/card/overlap.rs`(새 파일), `src/card/mod.rs`, `src/ops/card.rs`(새 하위 명령과 도움말), `src/card/dispatch.rs`(`landing_overlaps`), `src/card/land/batch.rs`(충돌 이유), `src/card/land.rs`(`stale_base`의 `join`)
- write: `tests/card_overlap_cli.rs`(새 파일), 도움말 골든이 바뀌면 그 골든
- write(구현 중 발견, 2026-12-09): 카드 테스트는 `tests/card/` 영역 크레이트의 모듈이라(`tests/areas.toml`, `tests/test_area_layout.rs`가 옮겨진 영역의 최상위 파일을 막아요) 위 `tests/card_overlap_cli.rs`는 `tests/card/card_overlap_cli.rs`와 `tests/card/main.rs`의 모듈 한 줄로 읽어요. 위 verify 명령은 영역 표가 `--test card -E 'test(/card_overlap_cli::…/)'`로 풀어요. `tests/card/card_land_boundary_cli.rs`는 `stale_base` 문구를 글자까지 고정한 테스트라 REQ-11의 `join:` 말을 기대값에 더해요.
- write(구현 중 발견, 2026-12-09): `src/landcore/mod.rs`에 이름 있는 호출 `merge_tree_names` 하나(REQ-4의 인자 목록 그대로)와 `tests/fixtures/land_boundary/land_git_calls.txt`의 한 줄(랜딩 git 호출 골든이 `stale_base`의 `merge-tree` 호출 하나를 더 기록해요).
- read-only: `src/bundle.rs`(`conflict`의 호출 모양), `src/ledger/scope_return.rs`, `src/ledger/reservation.rs`, `src/profile.rs`
- forbidden: `src/hook_bash_boundary.rs`, `CLAUDE.md`, `skills/moai/**`, `.moai/project.yaml`, 랜딩 판정과 tier 바닥 규칙, 게이트를 약하게 하는 변경

## Plan

1. 읽기 먼저: `src/bundle.rs`의 `conflict`와 `landcore::merge_tree_text`가 `merge-tree`를 어떻게 부르는지, `card take`가 `overlaps`를 어디서 만드는지(`src/card/dispatch.rs`의 `overlaps_json`)를 읽고 같은 모양으로 `landing_overlaps`를 더해요. `card land`의 `stale_base` 답이 만들어지는 자리를 읽어요.
2. 테스트 먼저(기준 위에서 빨강): AC-1~AC-10의 테스트를 임시 저장소 픽스처로 쓰고 빨강을 봐요. `git`이 `merge-tree`를 거절하는 경우는 `PATH`의 가짜 `git`으로 만들어요.
3. `src/card/overlap.rs`: 열린 카드의 브랜치 변경 목록, 쌍의 교집합, `merge-tree` 판정, 순서. 판정은 `bundle.rs`와 같은 인자를 써요(종료 코드 0/1/그 밖).
4. `card take`/`card scope`의 `landing_overlaps`, `land-batch`의 충돌 이유, `card land`의 `join`.
5. 도움말과 골든을 맞춰요. 체크: `check affected --card`를 한 번(이 SPEC의 코드는 랜딩 경로라 tier 2예요).

## Risks

- `git merge-tree --write-tree`는 연결되지 않은 tree 객체를 만들어요(묶음의 join과 같아요). `git gc`가 치우지만 쌍이 많으면 객체가 늘어요. 열린 카드는 많아야 한 자릿수라 허용해요.
- 문서가 `--name-only`·`--no-messages`의 첫 버전을 말하지 않아요. 종료 코드가 0/1이 아니면 `unjudged`로 답하고 지금 길로 돌아가요(REQ-5, REQ-12). 이 머신의 git은 2.54.0이고 다른 환경의 최소 버전은 `unverified`예요.
- 리뷰 중인 카드의 브랜치가 사라지거나 되돌려지면 목록이 틀려요. 그때는 `unjudged`로 알려요(REQ-2).
- 이 SPEC의 원인 분석(`card review`가 범위를 돌려줘서 경고가 비어요)은 코드를 읽은 것이고 실제 카드로 다시 재현하지는 않았어요(`not_run`).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The changed files of an open card are read from its branch against its merge base with the integration branch, for active and review cards alike. | The reservation keeps the branch to the end; a note's head is written by the lane. | Read the head of the READY note instead. |
| D-2 | The overlaps are advice (a field and an order); nothing refuses a take, a scope or a landing because of them. | `SPEC-20261125-card-no-file-locks` keeps overlaps informational; the user's HOLD and gate rules stay untouched. | Add a refusal in a later recorded decision. |
| D-3 | A pair is judged by `git merge-tree --write-tree --name-only --no-messages`; any status other than 0 or 1 is `unjudged`. | The same call and the same status rule as `src/bundle.rs`; the docs name no first version for the two options. | Judge by a merge worktree as today. |
| D-4 | The separate card about judging a merge before a worktree exists is folded in (REQ-11, REQ-12): the stale-base answer carries the join judgment. | The same `merge-tree` judgment serves both cards; one SPEC, one review. | Keep that card as its own SPEC. |

## Result

구현은 2026-12-09 macOS에서 했어요(베이스 `fde85f4120`). 승인은 리비전 1의 결정 로그 128행과 승인 줄에 있고 기본값대로예요(Q1~Q4). cargo 명령은 모두 `moai heavy-slot-acquire --name agent-timothy --`로 감쌌어요.

커밋(브랜치 `card/card-overlap-merge-tree-20261209`): 테스트를 먼저 쓰고 구현 전에 빨강을 봤어요(새 CLI 테스트 10개가 모두 실패: `overlap` 하위 명령이 없고 `take` 답에 `landing_overlaps`가 없고 묶음 이유가 `join_failed: git merge-tree failed: `로 비었어요). 구현 `161c1f7165`, 그 뒤 `a8c655bb28`이 REQ-4의 인자 목록을 글자대로 맞췄어요: 첫 구현은 랜딩의 기존 호출(`--name-only` 없음)을 재사용해 충돌 파일 정보를 읽었는데 승인된 문구는 `--name-only --no-messages`라서 `landcore::merge_tree_names`를 더하고 파서를 한 줄에 한 이름으로 바꿨어요. 이 SPEC의 원인 분석은 구현으로 확인됐어요: `card review` 뒤 카드의 쓰기 범위가 비어 있는 것을 `a_card_in_review_still_overlaps_by_its_changed_files`가 고정하고, 그 카드가 `overlap`의 쌍에는 나와요.

- AC-1: met · `a_card_in_review_still_overlaps_by_its_changed_files` 통과(리뷰 카드의 `write_scope`가 `[]`인데 쌍과 `cards`에 `state: review`로 나와요).
- AC-2: met · `a_shared_file_is_marked_in_the_pair` 통과(`same`이 `a.txt`·`shared.rs`, `shared`가 `shared.rs`).
- AC-3: met · `the_pair_is_judged_by_merge_tree` 통과(같은 줄이면 `conflict`와 `conflict_paths`, 다른 줄이면 같은 파일이어도 `clean`).
- AC-4: met · `an_unreadable_branch_or_old_git_is_unjudged` 통과(브랜치가 없는 카드는 `unjudged`와 이유, 종료 코드 129를 내는 가짜 `git`은 쌍을 `unjudged`·이유 `129`로 답하고 `same`은 그대로).
- AC-5: met · `the_order_puts_review_before_active` 통과(번호가 높아도 먼저 리뷰한 카드가 앞이고 `land_after`가 앞 카드를 이름 대요; 원장 시각이 초 단위라 테스트가 1.1초 쉬어요).
- AC-6: met · `paths_name_the_open_cards_that_changed_them` 통과(파일 경로와 `tools/**` 패턴).
- AC-7: met · `the_command_changes_no_ref_ledger_index_or_work_tree` 통과(ref 목록, 인덱스, `status`, 원장 행 수가 같아요).
- AC-8: met · `take_names_the_cards_in_review_that_changed_the_scope` 통과(`take`와 `scope`의 `landing_overlaps`, 옛 `overlaps`는 비어 있어요).
- AC-9: met · `a_conflicting_head_is_dropped_naming_the_paths_and_the_card` 통과(`join_failed: conflict: <뒤 카드> and <앞 카드> both change conflict.txt`).
- AC-10: met · `stale_base_names_the_join_before_a_worktree_exists` 통과(`(join: clean)`, `(join: conflict in conflict.txt)`, `(join: unjudged …129…)`).
- 확인 실행: 새 CLI 테스트 10개와 단위 테스트 3개, 랜딩·미리보기·묶음·경계 테스트 모듈과 함께 109개 통과(`card_land_batch_cli`, `card_land_preflight_cli`, `card_land_boundary_cli`, `card_overlap_cli`, `card::overlap::`, `card_land_cli`의 `stale` 테스트), `card_dispatch_cli`·`card_no_file_locks_cli`를 포함한 62개도 따로 통과했어요.
- 랜딩 git 호출 골든: `land_git_calls.txt`에 `merge-tree --write-tree --name-only --no-messages` 한 줄이 늘었어요(`MOAI_LAND_BOUNDARY_WRITE=1`로 그 테스트 하나만 다시 만들고 diff가 한 줄 추가인 것을 읽었어요). `stale_base` 문구는 `card_land_boundary_cli`에서 `(join: clean)`만 더했어요. 문구를 고정한 테스트는 그 하나뿐이었어요.
- 가드 뮤턴트: 14개 모두 해당 테스트가 exit 100으로 실패해요(`161c1f7165`에서 열넷, 그 뒤 바뀐 코드의 넷 `conflict-clean`, `refused-is-clean`, `names-skip-tree`, `names-stop`은 `a8c655bb28`에서 다시 돌렸어요). 각 변이 뒤 `git diff -U0`가 코드 한 줄만 보였고 복구 뒤 `git diff --quiet HEAD`로 확인했어요.

못 한 것(not_run): 설치된 `moai`를 새로 빌드하지 않았어요(설치본은 `overlap` 명령이 없어요). 실제 저장소에서 `card overlap`을 돌리지 않았어요(테스트는 임시 저장소만 써요). 특수 문자 이름의 파일은 git이 따옴표로 감싸 출력하는 그대로 나와요(`-z`를 쓰지 않았어요). `--name-only`·`--no-messages`가 처음 들어간 git 버전은 공식 자료에 없어 `unverified`예요(종료 코드가 0과 1이 아니면 `unjudged`로 답해요; 이 머신은 git 2.54.0). Windows·Linux 결과 없음. 쓰기 범위를 구현 중에 `src/landcore/mod.rs`, 골든 한 줄, `tests/card/` 영역 크레이트 파일로 넓혔고 Scope 줄과 `card scope`의 이유에 적었어요. 다른 열린 카드의 예약 범위와 겹치는 파일이 있어요(`src/card/land/batch.rs`와 `tests/card/*`).
