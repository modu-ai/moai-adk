---
id: SPEC-20261212-floor-area-table-need
title: "a wide source path that needs a missing area table runs the full set, whatever its class reason is"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-13, basis: "사용자 결정(이 SPEC의 승인, A 전체 세트, 2026-12-13 02:04 KST; 리더 USER-DECISION 노트 14846, 결정 로그 280행)", digest: "sha256:4cf3247e664fd5aed6449999e87f63a6daa63876ae87a90d75f55c4834742fe8"}
---

# a wide source path that needs a missing area table runs the full set, whatever its class reason is

## Intent

`check affected --card`는 바닥·권한·레저 저장소처럼 선택으로 좁힐 수 없는 경로를 "wide 경로"로 이름 붙이고, 카드 세트를 그대로 둔 채 랜딩의 넓은 검사에 맡겨요(SPEC-20261207-lean-checks-auto-landing REQ-2). 같은 REQ-2는 반대쪽도 정해요: 영역 표(`tests/areas.toml`)가 없어서 카드 세트가 표가 알려 줄 테스트를 놓칠 소스 경로가 있으면 전체 세트가 답이에요. 이 둘이 한 경로에서 만나면 지금은 앞의 것이 이겨요. `select_card_with_registry`가 경로마다 첫 이유만 남기는데(`src/check_affected.rs`의 중복 제거), 그 줄이 지우는 두 번째 이유가 바로 "area table"이라서, 바닥 경로(예: `src/gate.rs`, `src/ops/card.rs`)가 영역 표 없는 저장소에서는 카드 세트에 머물러요. 바닥 경로를 네 개 더 늘린 앞선 변경의 리뷰가 이 점을 짚었어요(그 경로가 넓어졌기 때문이에요). 이 SPEC은 중복 제거 전에 "표가 필요함"을 읽어서 그 경로가 전체 세트로 가게 하고, 같은 리뷰가 짚은 두 번째 항목(`src/ledger/` 보호를 다시 보는 테스트)도 한 슬라이스로 해요.

## Docs

사용자에게 보이는 말은 하나뿐이에요: 영역 표가 없는 저장소에서 바닥·권한·레저 저장소 소스 파일을 바꾸는 카드는 READY의 카드 체크가 전체 세트가 돼요(결과 줄은 `selection=full`, `card_wide`의 이유는 전과 같은 첫 이유). 영역 표가 있는 저장소(이 저장소)와 소스 파일이 아닌 wide 경로(`Cargo.toml`, `.moai/project.yaml`)는 달라지지 않아요.

## Non-goals

- `wide_class`의 목록, `NARROWED_FLOOR`, `src/gate.rs`의 바닥 표, 랜딩의 넓은 검사는 건드리지 않아요.
- 영역 표가 있을 때의 선택은 건드리지 않아요: 표가 있으면 바닥 경로는 지금처럼 카드 세트와 `audit floor` 이름 붙이기예요.
- `card_wide`에 새 필드를 더하거나 요약 줄의 단어를 바꾸지 않아요.
- 어떤 단언도 빼거나 느슨하게 하지 않아요. 기대값이 바뀌는 줄은 D-3에 모두 적었고 모두 더 엄격한 쪽이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `check affected --card` judges a range that holds a source path (`src/**/*.rs`) of a wide class which no test names and which needs an area table the repository lacks, the card selection shall be the full set · failure: none — a boolean read from the path list
- REQ-2: The reason `card_wide` names for that range shall stay the first reason found for the range, as it is for a range that mixes a wide path and a missing-table path today.
- REQ-3: When the repository has an area table, or a test names the changed module, a wide source path shall keep the card set and its deferral to the landing's wide check · failure: none — the existing deferral rule, unchanged
- REQ-4: The test that keeps the ledger folder under the wide classes shall assert that a changed file under `src/ledger/` which a test names is named `audit floor` and keeps the card set, besides the assertion that `src/ledgers/` is named nothing.

## Acceptance

- AC-1 (REQ-1, REQ-2): in a fixture with no `tests/areas.toml`, a changed `src/gate.rs`, `src/git_hooks/mod.rs`, `src/ledger/schema.rs`, `src/ledger/migrate.rs` or `src/hook_guards.rs` gives `selection` full, a `card_wide.reason` of its class (`audit floor`, `ledger storage`, `permission`) and `card_wide.paths` of that one path, and the unit tests pin it for `src/ledger/schema.rs` and `src/hook_guards.rs` without a table · verify: `cargo test --locked --offline --test check_affected_card_select wide_`
- AC-2 (REQ-3): the same two unit rows keep `Pick::Card` and the deferral when the call gives an area table that names their area, and a wide non-source path (`Cargo.toml`, `tools/local_check.sh`, `REVIEW.md`) keeps the card set with no table · verify: `cargo test --locked --offline --lib a_wide_path_defers_to_the_landing`
- AC-3 (REQ-4): a changed `src/ledger/sweep.rs` in the select fixture gives `card_wide.reason` `audit floor` and `selection` card, and `src/ledgers/sweep.rs` gives a null `card_wide` · verify: `cargo test --locked --offline --test check_affected_card_select wide_classes`

## Scope

- write: `src/check_affected.rs`, `tests/check_affected_card_select.rs`, `.moai/specs/SPEC-20261212-floor-area-table-need/`, and the test files that name a changed expectation of D-3 (named in the READY note once the first check shows them; only the expectation of the row of D-3 moves)
- read-only: `src/gate.rs`, `tests/areas.toml`, `tests/check_affected_card_areas.rs`, `tests/check_affected_selection.rs`
- forbidden: changing `wide_class`, `NARROWED_FLOOR`, `src/gate.rs`, the landing's wide check, a field of the `--card` answer, and removing or loosening any assertion

## Plan

1. Write the new and changed tests first and see them fail (RED): the five integration rows of D-3, the unit test for a missing table, the `src/ledger/sweep.rs` assertion.
2. Make the deferral decision read the wide list before the first-reason dedup (`src/check_affected.rs`, the `Wide` build in `select_card_with_registry`): the `deferrable` word is false when any entry of the pre-dedup list is `area table`; the dedup and the named reason stay as they are.
3. Move the unit rows of D-3 to a call with an area table so they keep proving the deferral, and add the unit test that pins the missing-table answer.
4. Run the targets of AC-1 to AC-3, then `cargo fmt --all` and `check affected --card`; move any other test the check names (D-3).

## Risks

- A few more tests stay fixture-bound to the old answer than D-3 lists: the first card check shows them, and each is changed the same way (the expectation goes from card to full, nothing is removed).
- A repository without `tests/areas.toml` that changes a wide source file now runs the full set at READY where it ran the card set before. That is the cost the earlier SPEC accepted for a non-floor path, extended to the same path when it is also a wide class.
- The installed `moai` is compiled: the change reaches it only when the installed binary is rebuilt from a green tip (decision 245).

## Interview

- Q1: 영역 표가 없는 저장소에서 바닥·권한·레저 저장소 소스 파일을 바꾸는 카드가 READY에서 카드 세트로 끝나도 될까요, 전체 세트를 돌려야 할까요? 지금은 카드 세트이고(랜딩의 넓은 검사가 전체를 한 번 더 돌려요), 같은 카드가 영역 표 없는 다른 소스 파일을 바꾸면 전체 세트예요 → A: 이 SPEC은 전체 세트를 권해요(D-1). 이유: 카드 세트가 표가 알려 줄 테스트를 놓친다는 SPEC-20261207-lean-checks-auto-landing REQ-2의 이유가 바닥 경로에도 그대로 있고, 랜딩 검사가 없는 저장소에서는 그 넓은 검사가 돌지 않아요. 카드 세트를 그대로 두는 쪽(B)을 고르면 이 SPEC은 AC-3의 `src/ledger/` 단언과, 지금의 동작을 일부러 고정하는 테스트 한 개만 남기도록 고쳐 다시 승인받아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The `deferrable` word of the wide answer is read from the wide list before the first-reason dedup, so a path that is a wide class and also needs a missing area table makes the range non-deferrable | `select_card_with_registry` pushes ("class", path) in the first pass and ("area table", path) in the module pass, then keeps one entry per path under its first reason; the second entry is the one that carries the need, and the deferral word reads only the survivors. SPEC-20261207-lean-checks-auto-landing REQ-2 says a missing table keeps the full set "also next to a path that would defer"; the same path is that case | read `deferrable` after the dedup again |
| D-2 | The named reason stays the first reason found | a range of `Cargo.toml` and `src/lonely.rs` already answers full with the reason `dependencies`; the summary word and the `card_wide` shape do not change | none needed |
| D-3 | The expectation of these rows changes from the card set to the full set, and nothing else in them: in `wide_classes_fall_back_to_the_full_set_and_say_why` the rows `src/gate.rs` (`audit floor`), `src/git_hooks/mod.rs` (`audit floor`), `src/ledger/schema.rs` and `src/ledger/migrate.rs` (`ledger storage`), `src/hook_guards.rs` (`permission`); in the unit test `a_wide_path_defers_to_the_landing_and_keeps_the_card_set` the rows `src/ledger/schema.rs` and `src/hook_guards.rs`, which keep their card expectation by calling with an area table | they exercised the very path D-1 changes with no table; the new expectation is stricter, the deferral itself stays pinned with a table | restore the expectation |
| D-4 | The two non-source wide paths of the rows (`tools/local_check.sh`, `REVIEW.md`, `install/git-hooks/pre-push`) and `Cargo.toml` do not need an area table, so they keep the card set | `is_source` in the module pass is `src/**/*.rs`; the rest never pushes `area table` | none needed |
| D-5 | The assertion that the earlier floor change moved away from `src/ledger/` returns as a second fixture beside the `src/ledgers/` one, not by changing the `src/ledgers/` assertion | the test kept its name and lost the folder it is named for when the example paths moved off the floor | none needed |

## Result

- 고침: `src/check_affected.rs`의 `select_card_with_registry`가 영역 표가 필요하다는 사실(`area table`)을 경로별 첫 이유 중복 제거 전에 읽어 `deferrable`을 정해요. 보여 주는 이유는 그대로 첫 이유(클래스)이고, 영역 표가 없는 저장소에서 클래스 이름이 붙은 소스 경로(`src/gate.rs`, `src/git_hooks/mod.rs`, `src/ledger/schema.rs`, `src/ledger/migrate.rs`, `src/hook_guards.rs`)를 어떤 테스트도 이름으로 부르지 않으면 카드 선택이 전체 세트가 돼요(AC-1).
- 테스트: 통합 `wide_classes_fall_back_to_the_full_set_and_say_why`의 5줄은 기대값이 카드 세트에서 전체 세트로 바뀌고(이유와 경로 단언은 그대로), 단위 `a_wide_path_defers_to_the_landing_and_keeps_the_card_set`은 영역 표 없음·있음 두 호출로 나뉘어 소스 경로의 지연이 표가 있을 때 계속 고정돼요(AC-2). 새 단위 `a_wide_source_path_that_needs_a_missing_table_runs_the_full_set_and_keeps_its_reason`(AC-1)과 통합 `wide_classes_catch_the_ledger_folder_and_name_the_audit_floor`(AC-3, `src/ledger/sweep.rs`가 `audit floor`로 이름 붙고 카드 세트 유지)를 더했어요. 어떤 단언도 빼거나 느슨하게 하지 않았어요.
- 가드 뮤턴트(실행함): `deferrable`을 중복 제거 뒤로 되돌리면 새 단위 테스트와 통합 `wide_classes_fall_back_to_the_full_set_and_say_why`가 실패하고(exit 101), `wide_class`의 바닥 판정을 뒤집으면 `wide_classes_catch_the_ledger_folder_and_name_the_audit_floor`가 실패해요(exit 101).
- 확인 못 한 것: 설치된 moai는 컴파일된 코드를 읽으므로 초록 팁에서 다시 빌드해 설치하기 전까지 새 동작은 설치본에 닿지 않아요(결정 245). 같은 파일을 예약한 다른 카드와의 겹침은 랜딩 때 한 번 조인해요.
