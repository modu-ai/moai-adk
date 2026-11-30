---
id: SPEC-20261130-landing-floor-followups
title: "랜딩 코드를 tier 2 floor 에 넣고 골든 파일 선택과 배치 테스트를 채워요"
status: approved
revision: 1
created: 2026-11-30
parent: SPEC-20261130-land-floor-merge-bases
approval:
  by: user
  at: 2026-11-30
  basis: "카드 결정 노트 11723(리더 기록): 사용자가 리더 세션의 질문 도구(2026-11-30T11:19:28Z 직전)에서 답했어요. floor 질문에 '(가) 두 파일과 폴더 모두 (추천)', 골든 선택 질문에 '(a) 테스트 파일에 선언 네 줄 (추천)', 'SPEC-20261130-landing-floor-followups 초안(head 980044c007, digest sha256:1a053771…)을 추천안 (가)·(a)의 글 그대로 승인할까요?' 질문에 '이 digest로 승인 (추천)'. 승인 질문이 함께 정해지는 것으로 말한 것은 D-4·D-5·D-6 이고, D-1 은 그 질문에 따로 적히지 않았으며 승인 digest 가 담아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:1a053771a25cd7c130c932d0c554f6ba5eb2ccbaf96b0c1b4788c19625e1120b"
---

# 랜딩 코드를 tier 2 floor 에 넣고 골든 파일 선택과 배치 테스트를 채워요

## Intent

`SPEC-20261130-land-floor-merge-bases` 를 랜딩한 뒤 남은 틈 셋을 메워요.

1. 랜딩 판정과 브랜치 이동 코드(`src/card/land.rs`, `src/card/landed.rs`, `src/card/land/`)가 tier 2 floor 목록(`gate::TIER2_PREFIXES`)에 없어요. 게이트를 바꾸는 head 가 tier 1 로 보여요.
2. `check affected --card` 가 랜딩 git 호출 골든 파일(`tests/fixtures/land_boundary/`)의 변경에서 그 파일을 읽는 테스트 모듈 `card_land_boundary_cli` 를 고르지 않아요. 픽스처 폴더는 같은 이름으로 시작하는 테스트 타깃만 고르는데 이 모듈 이름은 `land_boundary` 로 시작하지 않아요.
3. 앞 SPEC 의 사례 5(통합 tip 이 노트 파일을 게이트 경로로 이름을 바꿨고 head 는 옛 이름의 파일을 고침)를 `card land-batch` 로 확인하는 테스트가 없어요.

지금 동작(코드 읽기, "관찰" 표시만 실행해 봄):

| 사례 | 지금 | 이 SPEC 뒤 |
| --- | --- | --- |
| `moai bundle check`: `src/card/land.rs`·`landed.rs`·`land/` 를 바꾼 head | `audit_floor` 1 | 2. 말한 tier 가 2 보다 낮은 PASS 뿐이면 `audit_tier_low` |
| `moai card submit`: 같은 head | `--mutants` 없이 받음 | `--mutants FILE` 이 없으면 거절: `the head is tier 2 (a path under the tier 2 floor): pass `--mutants FILE` …` |
| `moai card land-batch`: 같은 경로를 바꾼 SPEC 없는 head | 다른 조건이 맞으면 배치에 들어감 | `no_spec` 으로 빠짐 |
| `moai card land`, 배치의 head 별 판정 | tier 1 이라 이미 다른 세션의 PASS 와 receipt 가 필요 | 랜딩 통과·거절은 그대로. 기록되는 tier 만 2 |
| `moai check affected --card`: `src/card/land/` 의 파일 | 영역 세트 | 그대로(REQ-3) |
| `moai check affected --card`: `src/card/land.rs`, `src/card/landed.rs` | 영역 세트 | 전체 세트(`audit floor`) |
| 릴리스 audit summary | head 의 tier 1 | tier 2 로 적혀 `plan_digest` 가 달라짐. 옛 빌드의 preview 를 새 빌드로 post 하면 stale 로 거절 |
| `check affected --card`: 골든 파일 변경 | 모듈을 안 고름(관찰: `--list --card 3e3877ee29..8c490d15c3` 은 골든 둘을 바꾼 범위인데 타깃 7개에 `card_land_boundary_cli` 없음) | 고름(REQ-5) |
| `card land-batch`: 사례 5 의 head, receipt 없는 PASS | 떨어뜨림(`card land` 는 기존 테스트가 있고, 배치는 코드 읽기) | 그대로. 테스트를 더함(REQ-6, REQ-7) |

## Docs

none: moai 저장소 자신의 게이트 목록, 테스트 선택 선언, 테스트만 바뀌고 명령과 출력 형식은 그대로라 moai 를 쓰는 사람이 새로 할 일이 없어요.

## Non-goals

- `src/landcore/`, `src/card/follow.rs`, `src/card/spec_link.rs`, `src/card/drift.rs`, `src/card/guard.rs`, `src/ledger/workflow.rs` 처럼 랜딩에 함께 쓰이는 다른 파일을 floor 에 넣기.
- `tests/fixtures/` 의 다른 폴더에 있는 같은 선택 틈(이름 규칙에 걸리는 타깃이 없는 폴더).
- 선택 규칙(`src/check_affected.rs` 의 픽스처 규칙, 선언 규칙)의 변경.
- `card land` 의 판정, receipt 규칙, 리뷰어와 lander 규칙의 변경.
- floor 목록에서 항목을 빼는 변경, `check affected` 가 지금 고르는 테스트를 덜 고르는 변경.
- `docs/design-review/appendix/operations/gate_check.md` 의 오래된 floor 목록.
- 사례 5 모양의 SPEC 없는 head 를 따로 재는 테스트.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: Where a changed path starts with `src/card/land`, the floor tier code shall give the change tier 2.
- REQ-2: The tier 2 prefix list in `skills/moai/references/audit.md` shall name `src/card/land` as the code list does.
- REQ-3: When `check affected --card` reads a changed Rust source path under `src/card/land/`, the command shall treat it as an ordinary source path instead of an audit-floor path. · failure: none — any other `src/card/land*` path, `src/card/land.rs` and `src/card/landed.rs` included, stays on the audit floor and gives the full set.
- REQ-4: The test file `tests/card/card_land_boundary_cli.rs` shall declare each golden file under `tests/fixtures/land_boundary/` in a whole `// check-affected: when-changed` line.
- REQ-5: When a range changes one of those golden files, the `check affected` command shall select `card_land_boundary_cli` in the card set, the full set and the lane set. · failure: none — a golden that no line declares is selected as it is today, and the repository test of AC-4 fails on it.
- REQ-6: When the join `card land-batch` writes for a head puts the head's edit into a floor file through a rename on the tip and the head's PASS cites no receipt, the command shall drop that head with its card left in review. · failure: none — this is today's judgement; the change adds its test.
- REQ-7: When `card land-batch` drops a head for that reason, the command shall land the other passing heads of the batch. · failure: none — this is today's behaviour; the change adds its test.

## Acceptance

- AC-1 (REQ-1): `src/card/land/check.rs`, `src/card/land.rs`, `src/card/landed.rs` 를 바꾼 head 는 `bundle check` 의 `audit_floor` 가 2 이고 `src/card/work.rs` 를 바꾼 head 는 1 이에요. 테스트는 목록을 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test bundle_check_cli -E 'test(a_landing_file_change_has_the_tier_2_floor)'`
- AC-2 (REQ-2): 문서의 목록과 코드의 목록이 같고 `audit.md` 는 크기 한도와 문장 핀을 지키며 source manifest 가 맞아요 · verify: `cargo nextest run --locked --offline --test next_flow_skill_scan -E 'test(refs_audit_tiers_match_the_code_floor) | test(refs_audit_contract_holds_each_stated_item)'` and `cargo nextest run --locked --offline --test source_manifest_facts`
- AC-3 (REQ-3): `src/card/land/` 의 파일 변경은 영역 세트를 고르고, `src/card/land.rs`, `src/card/landed.rs`, 폴더 밖의 새 `src/card/land*` 파일은 `audit floor` 이유의 전체 세트예요 · verify: `cargo nextest run --locked --offline --test check_affected_card_areas -E 'test(narrowed_floor_paths_take_their_area_and_the_scan_table_pins_its_tests)'` and `cargo nextest run --locked --offline --lib -E 'test(the_named_floor_files_are_narrowed_and_their_siblings_stay_wide)'`
- AC-4 (REQ-4, REQ-5): `tests/fixtures/land_boundary/` 의 파일을 하나씩 바꾼 범위가 card·full·lane 세트에서 `card_land_boundary_cli` 를 골라요. 선언 줄이 빠진 골든이 있으면 실패하고, 테스트는 선언을 넣기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test check_affected_binary_tests -E 'test(a_land_boundary_golden_selects_its_boundary_test) | test(every_declared_path_names_a_file)'`
- AC-5 (REQ-6, REQ-7): 사례 5 의 head 를 `land-batch` 가 tier 2 이유로 떨어뜨려 게이트 파일이 tip 그대로이고 그 카드는 review 이며 다른 head 는 랜딩돼요. `src/card/land/check.rs` 를 커밋 `f6ec762201` 의 것으로 되돌리면 이 테스트가 실패해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_batch_drops_a_floor_change_a_tip_rename_carries)'`

## Scope

- write: `.moai/specs/SPEC-20261130-landing-floor-followups/`
- write: `src/gate.rs`
- write: `src/check_affected.rs`
- write: `skills/moai/references/audit.md`
- write: `tests/bundle_check_cli.rs`
- write: `tests/check_affected_card_areas.rs`
- write: `tests/check_affected_binary_tests.rs`
- write: `tests/card/card_land_boundary_cli.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `src/card/land/check.rs` (AC-5 의 실패 확인 때 잠깐 되돌렸다가 복원해요. 커밋하지 않아요)
- line-lease: `skills/moai/references/source-manifest.json`
- read-only: `src/card/submit.rs`
- forbidden: `src/card/land.rs`, `src/card/landed.rs`, `src/card/land/batch.rs`

## Plan

1. 사례 5 의 `land-batch` 테스트를 `tests/card/card_land_batch_cli.rs` 의 `mod floor_bases` 에 더해요(도우미 `renamed_to_floor`). `check.rs` 를 `f6ec762201` 로 되돌려 실패를 보고 바로 복원해요.
2. `tests/check_affected_binary_tests.rs` 에 골든 폴더를 읽어 파일마다 선택을 확인하는 테스트를 더해 실패를 본 뒤, `card_land_boundary_cli.rs` 에 파일 네 개의 선언 줄을 넣어요.
3. `tests/bundle_check_cli.rs` 에 floor 테스트를 더해 실패를 본 뒤, 한 커밋에서 `src/gate.rs` 목록(과 설명 주석), `src/check_affected.rs` 의 좁힘(`src/card/land/` 폴더만)과 그 주석·단위 테스트, `tests/check_affected_card_areas.rs` 의 픽스처와 기대, `audit.md` 목록을 고쳐요.
4. `audit.md` 는 8191 바이트로 한도 8192 에 닿아 있어요. 같은 단락의 "(`moai bundle check` uses it too)" 를 지워 자리를 내고, source manifest 는 `moai card line-lease` 로 써요.
5. `moai check affected --card` 를 한 번 돌리고 guard-mutant 줄(floor 항목 제거, 좁힘 제거, 선언 한 줄 제거, `check.rs` 되돌림)을 적어요.
6. 랜딩이 `skills/moai/**` 를 바꾸므로 리더가 같은 라운드에 `moai update` 와 `diff -rq` 를 해요.

## Risks

- floor 가 올라간 뒤 랜딩 파일을 바꾸는 카드는 `--mutants` 와 full 리뷰가 필요하고, SPEC 없는 카드는 배치에 못 들어가요. 새 `moai` 를 설치한 뒤부터 적용돼요.
- `src/card/land.rs`, `src/card/landed.rs` 를 바꾸는 카드는 제출 검사가 전체 세트가 돼서 검사가 길어져요.
- `src/card/landed.rs` 는 랜딩이 아닌 명령(`src/card/work.rs` 의 조회)도 써요. 그 부분만 바꾸는 카드도 tier 2 와 전체 세트가 돼요.
- 골든 파일이 새로 늘 때 선언을 빠뜨리면 카드 선택은 다시 놓치고, `check_affected_binary_tests` 가 도는 넓은 실행에서야 드러나요.
- `skills/moai/references/audit.md` 의 이름을 바꾸려는 SPEC 을 가진 다른 카드가 있어요. 파일을 쓰기 전에 보유자를 다시 확인해요.

## Interview

- Q1: floor 에 넣는 접두사는 무엇이고 `--card` 선택은 어떻게 하나요? 선택지: (가) `src/card/land` — `land.rs`·`landed.rs`·`land/` 를 floor 에 넣고, `--card` 는 `land/` 폴더만 지금처럼 영역 세트(추천, 이 초안의 글. 두 파일의 제출 검사는 전체 세트가 돼요), (나) 같은 floor 에 `land.rs`·`landed.rs` 도 영역 세트로 좁힘 — 제출 검사 시간은 안 늘지만, 승인된 좁힘의 조건 "게이트·훅·설치·비밀 코드는 그대로 넓게" 와 어긋나요, (다) `src/card/land/` 폴더만 floor 에 넣음 — 랜딩의 거절·브랜치 이동 코드(`land.rs`)는 tier 1 로 남아요. → A: (가). 사용자 선택은 "(가) 두 파일과 폴더 모두 (추천)"이에요(카드 노트 11723).
- Q2: 골든 파일 선택은 어떻게 고치나요? 선택지: (a) `card_land_boundary_cli.rs` 에 선언 네 줄(추천, 이 초안의 글. 선택 코드는 안 바뀜. 새 골든에 선언을 빠뜨리면 다시 놓침), (b) 선택 규칙을 늘려 픽스처 폴더 경로를 소스에 쓴 테스트를 모두 고름(다른 폴더의 같은 틈도 메워지고 선택이 넓어짐), (c) 픽스처 폴더 이름을 테스트 이름에 맞게 바꿈(이 폴더 하나만 고쳐짐). → A: (a). 사용자 선택은 "(a) 테스트 파일에 선언 네 줄 (추천)"이에요(카드 노트 11723).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 앞 SPEC 의 개정이 아니라 새 SPEC 으로 해요 | 앞 SPEC 은 완료됐고 floor 목록 변경을 범위 밖으로 둬요 | SPEC 을 철회해요 |
| D-2 | floor 접두사는 `src/card/land` 예요. `--card` 의 좁힘은 `SPEC-20261125-check-affected-card-areas` REQ-13 이 이름 붙인 `src/card/land/` 폴더만 지키고, `src/card/land.rs`·`src/card/landed.rs` 는 전체 세트가 돼요 | 거절과 브랜치 이동이 두 파일에 있어요. 새로 게이트가 되는 파일은 승인된 좁힘의 조건("게이트·훅·설치·비밀 코드는 그대로 넓게")에 따라 좁히지 않아요 | 목록 항목과 폴더 예외를 되돌려요 |
| D-3 | 골든 파일 선택은 `card_land_boundary_cli.rs` 의 선언 줄로 고쳐요 | 이미 있는 선언 규칙을 써서 선택 코드를 안 바꾸는 가장 작은 변경이에요 | 선언 네 줄을 지워요 |
| D-4 | 랜딩에 함께 쓰이는 다른 파일(`src/landcore/`, `src/card/follow.rs`, `src/card/spec_link.rs` 등)은 이번에 floor 에 넣지 않아요 | 이 SPEC 의 기준은 랜딩 코드 셋이에요. 남는 틈은 따로 정해요 | 목록에 항목을 더해요 |
| D-5 | 이 목록 확장은 observe 단계 없이 바로 적용해요 | 새 검사가 아니라 이미 막는 검사(`card submit` 의 `--mutants`, 배치의 `no_spec`, `bundle check`)가 읽는 목록에 항목을 더하는 일이에요 | 항목을 되돌려요 |
| D-6 | `audit.md` 의 자리는 목록 단락의 "(`moai bundle check` uses it too)" 를 지워서 내요 | 같은 사실을 앞 단락이 이미 말하고, 이 문장을 고정하는 테스트를 찾지 못했어요 | 문장을 되살려요 |

## Result

2026-11-30(UTC), 코드 head `a6fbd86a2a`(기준 NeXT `7d9bf60626`), macOS. AC 의 verify 명령은 heavy-slot 안에서 적힌 그대로 돌렸고 모두 exit 0 이에요. mutant 는 모두 이 코드에서 돌렸고 exit 100 이었으며, 돌린 뒤 파일을 되돌렸어요.

- AC-1: met — `a_landing_file_change_has_the_tier_2_floor` 1 passed. floor 항목 `src/card/land` 를 빼면(변경 전 상태) `audit_floor` 가 [1,1,1,1] 로 나와 실패해요(기대 [2,2,2,1]).
- AC-2: met — `refs_audit_tiers_match_the_code_floor`·`refs_audit_contract_holds_each_stated_item` 2 passed, `source_manifest_facts` 8 passed. `audit.md` 는 8174 바이트(한도 8192)이고 manifest 는 `card line-lease` 로 쓴 `audit.md` 해시 한 줄만 바뀌었어요.
- AC-3: met — `narrowed_floor_paths_take_their_area_and_the_scan_table_pins_its_tests` 1 passed, `the_named_floor_files_are_narrowed_and_their_siblings_stay_wide` 1 passed. 폴더 좁힘을 빼거나 접두사 `src/card/land` 로 넓히면 각각 실패해요.
- AC-4: met — `a_land_boundary_golden_selects_its_boundary_test`·`every_declared_path_names_a_file` 2 passed. 선언을 넣기 전에는 골든 네 개의 card·full·lane 12건이 모두 빠져 실패했고, 선언 한 줄(`shared_git_calls.txt`)을 빼면 3건이 빠져 실패해요.
- AC-5: met — `land_batch_drops_a_floor_change_a_tip_rename_carries` 1 passed. `src/card/land/check.rs` 를 `f6ec762201` 의 것으로 되돌리면 두 head 가 모두 랜딩돼 실패해요. 앞 SPEC 랜딩 전 tip `ad7f52632e` 의 그 파일은 `f6ec762201` 의 것과 같아요(diff 없음).

테스트가 보지 못하는 것:

- `card submit` 의 `--mutants` 요구와 배치의 `no_spec`, 릴리스 audit summary 의 tier 는 랜딩 파일 경로로 따로 재는 테스트가 없어요. 같은 floor 목록을 읽는 기존 코드예요.
- 사례 5 모양의 SPEC 없는 head 테스트는 없어요(Non-goals).
- `tests/fixtures/` 의 다른 폴더에 있는 같은 선택 틈은 그대로예요(Non-goals).
