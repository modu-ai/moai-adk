---
id: SPEC-20261130-card-scope-cap
title: "범위가 상한에 찬 카드도 공유 파일은 line-lease 로 쓰고, 글롭끼리의 가짜 겹침을 없애요"
status: approved
revision: 1
created: 2026-11-30
parent: SPEC-20261124-shared-files-profile
approval:
  by: user
  at: 2026-11-30
  basis: "원장 노트 11765(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. 상한 질문에 '(가) 공유 파일 임차만 상한에서 빼기 (추천)', 겹침 질문에 '(가) 겹침 판정을 정확하게 (추천)', 'SPEC-20261130-card-scope-cap 초안(head fa3873f1bc, digest sha256:c093cb44…)을 추천안 (가)·(가)의 글 그대로 승인할까요?' 질문에 '이 digest로 승인 (추천)'. 승인 질문은 카드 동작 문서의 낡은 문장을 같이 고치는 것(D-4)과 카드 기준 1 을 (가)에 맞게 바꾸는 것을 함께 말했어요. D-1·D-2·D-3·D-5 는 그 질문에 따로 적히지 않았고 승인 digest 가 담아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:c093cb44c7d70f3476dd104679f8227db359a36b579b3063677dd0ed6adbe3dc"
---

# 범위가 상한에 찬 카드도 공유 파일은 line-lease 로 쓰고, 글롭끼리의 가짜 겹침을 없애요

## Intent

카드의 예약은 쓰기 범위 패턴을 64개까지 담아요. `card line-lease` 가 잠깐 더하는 경로도 이 수에 들어가서, 범위가 64개인 카드는 한 줄만 고치면 되는 파일도 빌리지 못해요(원장 노트 11736: `write scope has 65 patterns, at most 64`, 커밋 없음). 공유 파일은 `card scope` 로 넣을 수 없고 line-lease 가 유일한 길이라, 상한에 찬 카드는 쓰던 항목을 내놓기 전에는 공유 파일을 고칠 수 없어요.

자리를 내는 길은 이미 있어요. `card give-back` 이 예약의 항목을 돌려주고, 여러 항목을 글롭 하나로 바꿀 수 있어요(원장 노트 11737 이 그 순서를 정했고, 노트 11738 에서 돌려주기와 글롭 추가가 됐어요). 그런데 상한 거절 글은 그 길을 말하지 않아요. 또 그때 넣은 `tests/update_*.rs` 가 다른 카드의 `tests/*.py` 와 겹친다고 알려졌어요(원장 노트 11738·11740). 확장자가 달라 두 패턴에 함께 맞는 경로는 없어요.

2026-11-30 에 읽은 코드(NeXT `bfb7d7e8b3`):

- 상한은 `src/ledger/reservation.rs` 의 `MAX_SCOPE_PATTERNS` 64 예요. `scope_return::lease_take` 는 예약 전체에 새 경로를 더한 목록으로 `widen_in_tx` 를 불러서 `check_scope` 의 상한에 걸려요. `card scope` 가 받는 목록은 `src/card/dispatch.rs` 의 `checked_scope` 가 같은 수로 거절해요.
- `card give-back` 은 `scope_return::give_back` 이고 살아 있는 lease 도 필요 없어요.
- 겹침은 `src/scope.rs` 의 `overlap` 이 경로 조각마다 봐요. 두 조각에 모두 `*` 가 있으면 `segments_compatible` 이 맞는 이름이 있다고 가정하고 참을 답해요(`(true, true) => true`).
- 쥔 경로를 새 세대로 옮기는 곳(`adopt`, reclaim, offer 수락, handoff)은 행을 그대로 복사하고 상한을 다시 보지 않아요.

읽는 쪽은 카드를 맡는 레인, 범위를 정하는 리더, 이 변경을 감사하는 세션이에요.

## Docs

랜딩한 뒤 사용자가 읽는 내용이에요.

- 카드 범위가 64개에 차 있어도 `card line-lease` 로 공유 파일(프로필 `shared_files` 가 덮는 파일 하나)은 빌릴 수 있어요. 명령이 끝나면 돌려줘요.
- 공유 파일이 아닌 경로를 더 쓰려면 자리를 먼저 내요. 안 쓰는 항목을 `card give-back` 으로 돌려주거나, 항목 하나를 돌려주고 여러 항목을 덮는 글롭을 `card scope` 로 더한 뒤 덮인 항목들을 돌려줘요. 상한 거절 글이 이 길을 알려 줘요.
- `*` 가 양쪽에 있는 두 패턴은 함께 맞는 이름이 있을 때만 겹친다고 해요. `tests/*.py` 와 `tests/update_*.rs` 는 더는 겹치지 않아요.
- 속하는 개념: 카드 예약.

## Non-goals

- 상한 64 를 바꾸는 것.
- `card give-back`, `card scope`, `card take` 의 상한 세는 법을 바꾸는 것.
- 덮인 항목을 글롭으로 한 번에 바꾸는 새 명령이나 옵션.
- 원장 스키마 변경과 임차 행 표시.
- 프로필의 다른 64 한도(`shared_files`, `forbidden_paths`).
- `workflow::covers` 와 `card::precheck` 의 경로 판정 변경.
- 조각에 `**` 가 있는 비교의 변경.

## Requirements

- REQ-1: The line lease shall count toward the scope cap of 64 only the patterns that are not shared files, where a shared file is a path without `*` that an entry of the profile's `shared_files` covers.
- REQ-2: IF the patterns that count would exceed 64 after a line lease adds its paths, THEN the `card line-lease` command shall refuse, write nothing, run no command and name `card give-back` as the way to make room.
- REQ-3: While a shared file is leased past the cap, the reservation shall hold it as a row that the overlap reads of other cards see.
- REQ-4: IF `card scope` refuses a list for holding more than 64 entries, THEN the refusal shall name `card give-back` and one covering glob as the ways to make room.
- REQ-5: When a reservation holds a leased path that a killed line lease left behind, `card give-back` shall free it whether the reservation holds more than 64 patterns or not · failure: none — a path the reservation does not hold is refused as today and nothing is written.
- REQ-6: When both path segments that the overlap rule compares hold `*`, the overlap rule shall call them compatible exactly when one name matches both segments · failure: none — a path that climbs out of the repository still overlaps everything, as today.
- REQ-7: The `card line-lease` help and the card operations document shall state what the cap counts during a line lease.

## Acceptance

- AC-1 (REQ-1): 임시 프로젝트의 프로필이 공유 파일을 적고 한 카드가 범위 64개로 잡혀 있을 때, 그 공유 파일의 `card line-lease` 가 명령을 돌리고 돌려준 뒤 예약이 원래 64개예요. 테스트는 코드를 고치기 전에 상한 거절로 실패해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(a_full_card_leases_a_shared_file_past_the_scope_cap)'`
- AC-2 (REQ-3): 상한에 찬 카드가 공유 파일을 빌린 동안 다른 카드의 겹침 읽기가 그 경로와 빌린 카드를 답하고, 돌려준 뒤에는 답하지 않아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(a_shared_lease_past_the_cap_is_seen_by_the_overlap_read)'`
- AC-3 (REQ-1, REQ-2): 상한에 찬 카드에서 공유 파일이 아닌 경로, 공유 파일과 아닌 경로를 섞은 목록, `*` 가 든 경로의 임차는 거절되고, 거절 글에 `card give-back` 이 있고, 원장은 그대로이고 명령은 돌지 않아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(a_full_card_is_refused_a_lease_that_counts_and_told_how_to_make_room)'`
- AC-4 (REQ-4, REQ-5): 범위가 64개를 넘게 남은 예약에서 `card scope` 의 거절 글이 `card give-back` 과 글롭을 말하고, 남은 임차 경로를 `card give-back` 으로 돌려준 뒤에는 다시 넓힐 수 있어요 · verify: `cargo nextest run --locked --offline --test card -E 'test(a_left_over_lease_row_is_freed_and_the_scope_refusal_names_the_way)'`
- AC-5 (REQ-6): 작은 글자 집합의 모든 패턴 쌍에서 `overlap` 의 답이 두 패턴에 함께 맞는 이름이 있는지와 같고, `tests/*.py` 와 `tests/update_*.rs` 는 겹치지 않고 `tests/*.rs` 와 `tests/update_*.rs` 는 겹쳐요. 테스트는 코드를 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --lib -E 'test(two_wildcard_segments_overlap_exactly_when_one_name_fits_both)'`
- AC-6 (REQ-7): `card line-lease` 도움말과 카드 연산 문서가 상한 세는 규칙을 말해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(help_names_the_rules_of_the_three_commands)'`

## Scope

- write: `.moai/specs/SPEC-20261130-card-scope-cap/`, `src/ledger/scope_return.rs`, `src/ledger/reservation.rs`, `src/card/work.rs`, `src/card/dispatch.rs`, `src/scope.rs`, `tests/card/card_line_lease_cli.rs`, `tests/card/ledger_scope_return.rs`

## Plan

1. AC-1·AC-3·AC-4 테스트를 먼저 쓰고 실패를 기록해요.
2. `lease_take` 에 프로필의 공유 목록을 넘기고, 임차에서만 상한이 공유 파일이 아닌 패턴을 세게 해요. 거절 글에 길을 더해요.
3. AC-2 테스트를 더해요.
4. AC-5 테스트를 먼저 쓰고, 두 조각에 `*` 가 있을 때 첫 글자 부분과 끝 글자 부분이 서로 맞는지를 보게 해요.
5. 공유 파일(`src/ops/card.rs`, `docs/design-review/appendix/operations/card.md`, 바뀌면 `tests/fixtures/help/` 의 파일)은 `card line-lease` 로 써요.

## Risks

- 공유 파일 목록은 명령이 읽는 프로필(`--project`)에서 와요. 워크트리의 프로필을 고치면 임의의 파일이 공유 파일로 세어져요. `take`·`scope` 의 공유 거절도 같은 파일을 믿어요.
- 임차 중에 프로세스가 죽으면 예약이 64개를 넘게 남아요. 그동안 `card scope` 넓히기는 거절되고, `card give-back` 이 풀어 줘요. 새 세대로 옮기는 곳은 행을 그대로 복사해요.
- `overlap` 을 고치면 claim 충돌(`scope::check`), 공유 파일 거절(`shared_overlap`), 빈 예약 채우기(`fill_empty_scope`)의 답도 같이 바뀌어요. 바뀌는 쌍은 함께 맞는 이름이 없는 것뿐이에요.
- 글롭을 만드는 순서는 그대로 여러 명령이에요. 중간에 거절되면 예약이 일부만 바뀐 채 남아요.

## Interview

- Q1: 범위가 상한에 찬 카드가 경로를 더 쓰는 길을 어떻게 할까요? 지금: line-lease 도 상한에 세어져 거절돼요. `card give-back` 으로 자리를 낼 수는 있고, 공유 파일은 line-lease 말고는 길이 없어요. 선택지: (기본안 가) 공유 파일의 line-lease 만 상한에서 빼고, 상한 거절 글에 give-back 과 글롭 길을 적어요(공유 파일이 아닌 경로는 자리를 내야 해요) / (나) 모든 line-lease 를 상한에서 빼요(아무 파일이나 상한 위에서 빌릴 수 있어서 상한이 임차에는 없어져요. 원장 노트 11734·11737 에서는 공유 파일이 아닌 파일을 상한 위에서 빌리는 일을 파일마다 사용자에게 물었어요) / (다) `card scope` 에 더하는 글롭이 덮는 항목을 한 번에 바꾸는 옵션을 만들어요(명령이 늘고, 공유 파일 임차는 그대로 막혀요) / (라) 상한을 128 로 올려요(같은 벽이 뒤로 갈 뿐이에요). -> A: 기본안 (가)예요. 사용자 선택 '(가) 공유 파일 임차만 상한에서 빼기 (추천)'(원장 노트 11765, 2026-11-30).
- Q2: 글롭끼리의 가짜 겹침을 어떻게 할까요? 지금: 두 조각에 모두 `*` 가 있으면 겹친다고 가정해요. 선택지: (기본안 가) `overlap` 의 그 비교를 정확하게 해요. 함께 맞는 이름이 없는 쌍만 빠지는 것을 모든 짧은 패턴 쌍의 테스트로 확인하고, claim 충돌·공유 거절·채우기도 같은 답을 써요 / (나) 카드 예약의 겹침 목록(`card_overlap`)만 정확하게 해요(공유 거절의 가짜 거절은 남고 판정이 두 갈래가 돼요) / (다) 그대로 두고 글롭을 쓸 때의 가짜 알림을 받아들여요. -> A: 기본안 (가)예요. 사용자 선택 '(가) 겹침 판정을 정확하게 (추천)'(원장 노트 11765, 2026-11-30).

## Decisions

| ID | 기본값 | 이유 | 뒤집으려면 |
| --- | --- | --- | --- |
| D-1 | 상한 64 와 `card scope`·`take`·`add` 의 세는 법은 그대로예요 | 상한을 고정한 요구(SPEC-20261119-card-scope-widen REQ-4)와 테스트(`card_dispatch_cli`, `reservation` 단위 테스트)가 있고, 막힌 것은 임차였어요 | Q1 의 (라) |
| D-2 | 공유 파일은 `*` 없는 경로이고 `shared_files` 항목이 `workflow::covers` 로 덮는 것이에요 | `src/**` 같은 넓은 패턴은 공유 파일 하나와 겹쳐도 상한에서 빠지면 안 돼요. 새 판정을 만들지 않아요 | 다른 판정을 지정 |
| D-3 | 상한에서 빼는 것은 line-lease 안에서만이에요 | `card scope` 는 공유 파일을 어차피 받지 않아요. 남은 임차 행은 give-back 이 풀어요 | 넓히기에도 같은 규칙 |
| D-4 | 카드 연산 문서의 line-lease 칸과 scope 칸에서 겹치면 기다리거나 거절한다는 낡은 문장을 같이 고쳐요 | 쓰기 잠금을 없앤 SPEC-20261125-card-no-file-locks 뒤의 코드와 어긋나요 | 문서는 상한 문장만 |
| D-5 | 안 쓰는 항목을 빼는 새 명령은 만들지 않아요 | `card give-back` 이 이미 해요 | Q1 의 (다) |

## Result

2026-11-30(UTC), 코드 head `b031f608f3`(기준 NeXT `bfb7d7e8b3`), macOS. AC 의 verify 명령 6개는 heavy-slot 안에서 적힌 그대로 14:25:37Z 부터 돌렸고 14:27:32Z 에 결과를 확인했어요. 모두 exit 0 이고 각각 1 passed 예요. 고치기 전의 실패는 RED 커밋 `5616a94d58` 의 `moai tdd red` 기록이고 6개 모두 예상한 이유로 실패했어요. mutant 1~5 와 7 은 `baed5979df` 에서, mutant 6 은 `b031f608f3` 에서도 돌렸고 모두 exit 100 이었으며 돌린 뒤 파일을 되돌렸어요. 두 head 사이에서 바뀐 것은 AC-2 테스트의 비교 순서, AC-6 테스트의 문장 하나, 카드 연산 문서의 같은 문장이에요.

- AC-1: met — `a_full_card_leases_a_shared_file_past_the_scope_cap` 1 passed. 고치기 전에는 `65 patterns` 상한 거절로 실패했어요. 상한을 셀 때 공유 파일을 빼지 않으면 다시 실패해요.
- AC-2: met — `a_shared_lease_past_the_cap_is_seen_by_the_overlap_read` 1 passed. 상한을 넘긴 임차의 행을 저장하지 않으면 임차 중 겹침 읽기 비교가 `[]` 라서 실패해요.
- AC-3: met — `a_full_card_is_refused_a_lease_that_counts_and_told_how_to_make_room` 1 passed. 공유 파일 판정에서 `*` 조건을 빼면 `docs/help/*.txt` 임차가 통과해 버려 실패해요.
- AC-4: met — `a_left_over_lease_row_is_freed_and_the_scope_refusal_names_the_way` 1 passed. `card scope` 거절 글의 안내를 빼면 `lacks card give-back` 으로 실패해요.
- AC-5: met — `two_wildcard_segments_overlap_exactly_when_one_name_fits_both` 1 passed. `{a,b,*}` 4글자 이하의 모든 패턴 쌍을 `{a,b}` 6글자 이하 이름과 `workflow::covers` 로 대조해요. 고치기 전에는 2644쌍, 끝 글자 조건을 빼면 1242쌍의 답이 틀려요. 겹침을 놓치지 않는 것은 `a_pair_that_covers_one_path_always_overlaps` 도 보고(고치기 전 `4207ac6532` 에서 통과), 판정을 `a == b` 로 좁히면 실패해요. 디스크 검사가 이름에 `*` 가 든 링크에 계속 닿는 것은 `inspection_still_reaches_a_link_whose_name_holds_a_star` 가 보고, 그 조건을 빼면 실패해요.
- AC-6: met — `help_names_the_rules_of_the_three_commands` 1 passed. 고치기 전에는 도움말에 `cap of 64` 가 없어 실패했어요.

테스트가 보지 못하는 것:

- `card take` 가 빈 범위를 마지막 예약에서 채울 때는 공유 파일을 빼기 전에 상한 64 를 봐요(`src/card/take_scope.rs` 의 `choose`). 남은 임차 행으로 64개를 넘긴 채 반납된 카드는 `--scope` 없이는 다시 잡히지 않을 수 있어요. 코드를 읽은 것이고 돌려 보지 않았어요.
- 카드 연산 문서의 `card take` 칸에는 겹치면 `conflict` 라는 낡은 문장이 남아 있어요(D-4 는 scope·line-lease 칸만).
- 공유 파일 목록은 명령이 읽는 워크트리의 프로필에서 와요(Risks).
- Windows·Linux 에서는 돌리지 않았어요.
