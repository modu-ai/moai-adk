---
id: SPEC-20261213-common-word-cap
title: "카드 선택이 상한을 넘어도 대상을 잃지 않게 하기"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "카드 결정 노트 15035와 결정 기록 313행(리더 기록): 2026-12-13 21:09 KST에 사용자가 리더 채팅 질문에서 '승인 (Recommended)' 를 골랐어요. 레인은 옮기기 전에 head 2e0643db53에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:d3e5d73715570ba949dd97d80a6dbb6197e33b11f4f0cd7b7d6b2e74e0f457ba"
---

# 카드 선택이 상한을 넘어도 대상을 잃지 않게 하기

## Intent

`moai check affected --card`는 바뀐 소스의 모듈을 부르는 테스트 대상이 `COMMON_WORD_CAP`(10)을 넘으면 그 이름 선택을 통째로 버리고 area 규칙만 써요(`src/check_affected.rs`, `b794f838ba` 기준). 폴더 모듈 선택도 10을 넘으면 아무것도 더하지 않아요. 그래서 테스트를 **하나 더하면 선택이 줄어요**. `heavy_slot`을 부르는 대상이 정확히 10개인 팁에 열한 번째 테스트를 더한 head 하나가 선택 리플레이 테스트를 깨뜨려 랜딩 게이트 세 run을 막았어요. 이 SPEC은 상한을 넘어도 대상을 잃지 않게 하고, 넓어진 규칙 때문에 옛 receipt가 덜 돌린 것을 다 돌린 것으로 세지 않게 해요.

## Docs

`--card` 선택에서 모듈 단어에 닿는 대상이 10개를 넘으면 닿는 대상을 모두 고르고, area 규칙의 대상도 더해요. 폴더 이름(`card`, `forge`, `ledger` 제외)도 10개를 넘으면 모두 골라요. 카드 검사 요약 줄에는 `card_rule=2`가 붙고, 랜딩 배치는 이 단어가 없는 카드 receipt의 커버를 믿지 않고 그 head의 대상을 다시 돌려요. 전체 실행과 레인 실행의 선택은 그대로예요.

## Non-goals

- 상한 값 10 자체를 바꾸는 것. 이 값은 이제 area 대상을 더할지와 `card_ignored_words` 표시만 정하고, 값의 근거를 잰 기록은 없어요.
- 상한과 무관하게 area 대상이 줄어드는 두 경우(닿는 대상이 0에서 1이 되거나, area 안 교집합이 비었다가 하나가 될 때). 후속으로 남겨요.
- `state_root`, `home_root`, `clone_root` 같은 흔한 단어를 목록으로 얼리는 것.
- 전체 실행, 레인 실행, 랜딩 게이트의 넓은 검사.

## Interview

- Q1: `SPEC-20261213-common-word-cap` revision 1을 승인할까요? 리더 채팅의 질문이에요. Decisions 표의 D-1부터 D-7까지(card_rule 표시와 batch 검사 포함)는 승인 대상에 든 추천안 그대로예요. -> A: '승인 (Recommended)' (2026-12-13 21:09 KST, 결정 기록 313행, 노트 15035)

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `check affected --card` reads a changed source file whose module more than 10 test targets reach, the command shall select every reaching target. · failure: none — this line only widens the selection
- REQ-2: When the reach is over 10 and the path has a table area, the command shall also select every target the area rule selects for that path. · failure: none — this line only widens the selection
- REQ-3: When the reach is over 10, the command shall name `module:<word>` among the reasons of that path. · failure: none — this line only sets the reason text
- REQ-4: When more than 10 targets name a changed file's folder module other than `card`, `forge` and `ledger`, the command shall select every target that names it. · failure: none — this line only widens the selection
- REQ-5: While more than 10 targets name the folder module `card`, `forge` or `ledger`, the command shall add no target by that folder name.
- REQ-6: When a card request falls back to the full set for a missing area table, the command shall add every target that reaches an over-10 module to that set. · failure: none — this line only widens the selection
- REQ-7: The command shall leave the full and lane selections unchanged.
- REQ-8: The `--card` help text shall state the over-10 rule.
- REQ-9: The summary line of a card check shall carry the word `card_rule=2`.
- REQ-10: IF a card receipt's summary line lacks `card_rule=2`, THEN the landing batch shall treat the head as having no qualified receipt.

## Acceptance

- AC-1 (REQ-1, REQ-2): 대상 10개일 때의 선택이 11개일 때의 선택에 모두 들어 있어요 · verify: `cargo test --locked --offline --test check_affected_card_areas an_eleventh_reader_of_a_module_drops_no_target`
- AC-2 (REQ-1): `heavy_slot`을 부르는 테스트를 하나 더해도 `ordinary_code` 샘플의 기대 대상이 모두 선택돼요 · verify: `cargo test --locked --offline --test check_affected_selection_replay samples_an_eleventh_reader_keeps_the_ordinary_code_sample_whole`
- AC-3 (REQ-3): 상한을 넘는 단어의 선택 사유에 `module:` 항목이 있어요 · verify: `cargo test --locked --offline --test check_affected_card_areas an_empty_module_filter_runs_the_whole_area`
- AC-4 (REQ-4, REQ-5): 폴더 이름 11개는 모두 고르고 `card` 폴더는 더하지 않아요 · verify: `cargo test --locked --offline --test check_affected_card_areas a_submodule_change_selects_the_tests_that_name_its_folder_module`
- AC-5 (REQ-6): area 표가 없는 전체 폴백에서도 상한을 넘는 단어의 대상이 남아요 · verify: `cargo test --locked --offline --test check_affected_card_areas a_common_module_without_an_area_table_keeps_its_readers`
- AC-6 (REQ-7): 전체와 레인 선택이 그대로예요 · verify: `cargo test --locked --offline --test check_affected_card_areas the_bare_and_lane_selections_are_unchanged`
- AC-7 (REQ-8): 도움말이 상한 초과 규칙을 말해요 · verify: `cargo test --locked --offline --test check_affected_card_areas the_card_help_states_the_over_cap_rule`
- AC-8 (REQ-1): 랜딩 대기 head `03b948da71`을 합친 분리 워크트리에서 선택 리플레이가 통과해요 · verify: `cargo test --locked --offline --test check_affected_selection_replay`
- AC-9 (REQ-9): 카드 요약 줄에 `card_rule=2`가 있어요 · verify: `cargo test --locked --offline --lib a_card_summary_line_carries_the_rule_word`
- AC-10 (REQ-10): 단어가 없는 카드 receipt는 배치가 세지 않아요 · verify: `cargo test --locked --offline --lib a_card_receipt_without_the_rule_word_is_not_counted`
- AC-11 (REQ-10): 기존 랜딩 배치와 큐 테스트가 통과해요 · verify: `cargo test --locked --offline --test card card_land_batch_cli::`

## Scope

- write: `src/check_affected.rs`
- write: `src/ops/check.rs`
- write: `src/card/land/batch.rs`
- write: `tests/check_affected_card_areas.rs`
- write: `tests/check_affected_selection_replay.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `tests/card/card_land_queue_cli.rs`
- write: `tests/card/card_land_cli.rs`
- write: `tests/check_affected_selection.rs`
- write: `tests/check_affected_tmpdir.rs`
- write: `.moai/specs/SPEC-20261213-common-word-cap/spec.md`
- read-only: `src/card/receipt.rs`, `tests/fixtures/selection-samples/samples.tsv`
- forbidden: `tests/areas.toml`, `tools/repo_scans.json`

손으로 receipt를 쓰는 테스트 파일만 고쳐요. 테스트는 임시 저장소와 임시 HOME만 써요.

## Plan

1. `tests/check_affected_card_areas.rs`와 `tests/check_affected_selection_replay.rs`에 새 테스트를 먼저 쓰고 팁에서 실패를 봐요.
2. `src/check_affected.rs`: 상한을 넘으면 닿는 대상을 area 규칙 앞에서 더해요. 폴더 모듈은 `card`, `forge`, `ledger`만 지금처럼 둬요. 전체 폴백에 상한 초과 대상을 더하고, 요약 줄에 `card_rule=2`를 넣어요. 관련 문서 주석을 고쳐요.
3. `src/card/land/batch.rs`: 카드 receipt 줄에 `card_rule=2`가 없으면 자격 없는 receipt로 다뤄요. 손으로 receipt를 쓰는 테스트를 맞춰요.
4. `src/ops/check.rs`: `--card` 도움말을 고쳐요.
5. 분리 워크트리(브랜치 없음)에서 head와 `03b948da71`을 합쳐 리플레이를 돌려요.
6. 새 가드 테스트마다 뮤턴트를 확인하고 카드 체크를 돌려요.

## Risks

- 카드 체크가 길어질 수 있어요. 상한을 넘는 소스 35개에서 대상이 합쳐 556개(중앙값 +9) 늘어요. `state_root` +173, `home_root` +102, `clone_root` +39예요.
- 설치 직후에는 `card_rule=2`가 없는 옛 receipt의 head가 대상을 다시 돌려요. 랜딩 검사가 한 번 더 길어져요.
- 다른 head가 더한 테스트는 배치가 receipt로 커버됐다고 셀 수 있어요. 상한 아래에서도 이미 있는 일이고, 합집합이 범위를 넓혀요.
- `src/check_affected.rs`는 다른 카드들의 예약과 겹쳐요. 랜딩 때 조인이 필요할 수 있어요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 상한을 넘는 모듈 이름은 닿는 대상 전부와 area 규칙의 대상을 합쳐요 | 설계 측정. 지금보다 적게 고르는 경우가 없고 목록이 필요 없어요 | 이전 규칙으로 되돌림 |
| D-2 | 폴더 이름 `card`, `forge`, `ledger`는 지금처럼 상한을 넘으면 더하지 않아요 | 지금 36~150개가 부르고, 합치면 `ledger` 파일 하나의 선택이 16에서 152로 늘어요. 이 세 폴더는 닿는 수가 10 이하로 줄었다가 다시 넘으면 줄어들 수 있어요 | 세 이름 예외 제거 |
| D-3 | 흔한 단어를 목록으로 얼리지 않아요 | 얼리면 그 단어에서 기준 2가 깨져요 | 목록 추가 |
| D-4 | 상한과 무관한 area 축소 두 경우는 후속이에요 | 상한 때문이 아니라 범위를 나눠요 | 이 SPEC에 포함 |
| D-5 | 값 10은 그대로예요 | 이제 area 대상 추가와 `card_ignored_words`만 정해요. 값의 근거는 잰 적이 없어요 | 값 변경 |
| D-6 | 카드 요약 줄에 `card_rule=2`를 넣고 배치가 없는 receipt를 세지 않아요 | 배치는 receipt의 커버를 설치된 규칙으로 다시 계산해서, 넓힌 규칙이 옛 receipt의 커버를 부풀려요 | 단어 검사 제거 |
| D-7 | 조인 리플레이(기준 3)는 분리 워크트리에서 레인이 돌리고 브랜치에 남기지 않아요 | 레인은 통합 브랜치를 옮기지 않아요. 만든 워크트리는 리더가 정리해요 | 리더가 랜딩 게이트에서 확인 |

## Result

구현 커밋은 `0fd85fb032`(브랜치 `spec/common-word-cap-20261213`, 베이스 `b794f838ba644a68a7fc1ad2038cf9be40c245ac`)예요.

- 코드를 쓰기 전에 새로 쓰거나 고친 테스트가 실패하는 것을 확인했어요. 바뀌지 않은 `ordinary_code` 리플레이 샘플도 팁에서 이미 실패했어요(카드 선택이 옛 규칙이라서).
- 구현 트리에서 `check_affected` 계열, `check_affected::`·`card::land::` lib 테스트, 랜딩·제출 관련 `card` 테스트를 돌렸고, 범위 밖 2건을 고친 뒤 해당 대상이 23/23 통과했어요.
- 커밋한 head의 verify 명령, 조인 리플레이, 카드 체크, guard mutant 결과는 카드의 READY 노트에 기록해요.

계획과 다르거나 더해진 점이에요.

- `tests/check_affected_selection.rs`(look-alike 2건은 폴더 이름을 실제로 불러 `--card`에서 뽑혀요)와 `tests/check_affected_tmpdir.rs`(요약 줄 단어 목록)를 요구에 맞춰 `Scope`에 더하고 고쳤어요.
- 요약 줄의 `card_rule`은 `NOT_STEP_WORDS`에 더했어요. 이 변경이 없는 설치된 `moai`는 `card_rule=2`를 실패한 단계로 읽어서, tier 0/1 receipt 랜딩이 막히고 배치가 대상을 다시 돌려요(안전 쪽). 설치되면 없어져요.
- `work_flow.card_check`가 `actions`라서 GitHub에서 빌드한 `moai`가 쓰는 receipt에는 이 단어가 있어요.
- 폴더 예외는 폴더 모듈 경로 전체가 `card`, `forge`, `ledger`일 때만이에요. `card::land` 같은 하위 폴더는 10을 넘어도 모두 뽑아요.
