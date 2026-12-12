---
id: SPEC-20261203-update-screen-cleanup
title: "update 화면과 정리: 프로젝트별 보고서 한도, 충돌 한 줄, held 표시, 다음 행동"
status: approved
revision: 2
created: 2026-12-03
approval:
  by: user
  at: 2026-12-03
  basis: "리더 세션의 선택 질문에서 사용자가 \"승인 (추천)\" 을 골랐어요. 리더가 장부 결정 노트 12537 에 질문과 답, 대상 digest 를 그대로 적었고 레인은 digest 를 다시 읽어 같은 값을 확인한 뒤 이 블록을 옮겨 적었어요."
  digest: "sha256:08228241b67bf653e31421571afbf389226601baec9b0e58bffd292830799b4e"
---

# update 화면과 정리: 프로젝트별 보고서 한도, 충돌 한 줄, held 표시, 다음 행동

## Intent

리더 배차(2026-12-03, C-708)의 다섯 가지예요. 사용자 실측(노트 12532): 다른 프로젝트(~/MoAI/other-site.example)에서 업데이트하니 mo.ai.kr 보고서 83개가 보관 목록에 나왔고, 충돌 두 개는 해결 방법 없이 남았어요. ① 보고서 한도(500MiB·2000개)를 모든 프로젝트를 합쳐 재요(코드: src/tidy/inventory.rs:314-336) — 처음 명세는 프로젝트마다 세라고 했어요(SPEC-20261122-home-tidy D-5 "a project"). ② 링크된 두 번째 설정 폴더 때문에 같은 라우팅 충돌이 두 번 나와요(src/home_routing/rules.rs:571-579, src/update_tux.rs:1307-1308). ③ 보류(held) 흐름 파일이 "reached through a link … no second copy" 로 괜찮아 보여요(rules.rs:572). ④ 라우팅·에이전트 충돌에 해결 방법이 없어요(update_tux.rs:1867-1872 — 백업 후 교체 제안은 호스트 설정에만 있어요, SPEC-20261125-update-conflict-baseline REQ-10). ⑤ "Nothing left to apply" 가 Still open 옆에 있어 끝난 것처럼 읽혀요(코드: src/update_tux.rs:710 근처의 NothingLeft). 권한 바닥(src/update)이라 사용자 승인이 먼저예요.

## Docs

정리는 보고서를 프로젝트별로 재요: 큰 프로젝트 하나가 한도를 넘겨도 그 프로젝트의 파일만 보관 후보가 되고, 작은 프로젝트의 파일은 그대로 있어요. 화면은 같은 충돌을 한 줄만 보여요(연결된 프로필은 기본 파일의 충돌 행 하나로 접혀요). 보류된 파일은 linked 가 아니라 보류라고 보이고, 라우팅·에이전트 충돌 줄은 파일 경로와 다음 행동을 보여요. 아무것도 적용할 것이 없을 때의 마무리 문구는 새 문장으로 바뀌어요.

## Non-goals

- tidy 의 임계값 숫자(max_mib 500·max_files 2000·archive_after_days 90)와 규칙 표는 그대로예요.
- tidy 의 적용(archive·delete)과 안전 장치는 그대로예요. 이 SPEC 은 화면과 후보 선정의 측정만 바꿔요.
- held 의 정의(24시간)와 held 가 적용을 막는 동작은 그대로예요.
- 충돌의 실제 해결 명령(conflict-replace·backup-then-replace)은 그대로예요. 화면에 다음 행동을 보여주는 것만 더해요.

## Requirements

- REQ-1: When the tidy plan measures the reports folder against its thresholds, it shall group its items by their first path segment under the folder, measure max_mib and max_files for each project's group, and choose archive candidates only from a group whose own measure passed, so that one project's size never puts another project's files among the candidates. · failure: none — the measure decides candidacy only, it never deletes.
- REQ-2: When a linked profile's default file is in conflict, the update screen shall show that conflict on one row, named by the default file's path. · failure: none — the row is display only, the conflict itself is decided elsewhere.
- REQ-3: When a linked profile's file is held or blocked from this run, the update screen shall show the held or blocked state on that profile's row instead of the linked mark. · failure: none — the held mark is display only.
- REQ-4: When the update screen renders a routing or agents conflict row, the row shall name the conflicting file's path and the next action that resolves it. · failure: none — the row is display only.
- REQ-5: While open rows remain after a run, the update screen's closing wording shall tell the person that nothing was applied this run, how many rows still need a person, and the file paths with next actions of those rows, without an em dash. · failure: none — the wording is display only.
- REQ-6 (REQ-1): While the tidy plan and the update screen run, everything outside REQ-1 to REQ-5 shall stay exactly as before.
- REQ-7: While the screen renders the tidy row, it shall name the scope that decision D-6 records. · failure: none — the label is display only.
- REQ-8: While the tidy plan lists report candidates, each candidate's row shall name the project its file belongs to. · failure: none — the label is display only.
- REQ-9: While no row is open after a run, the screen's closing wording shall say everything is up to date, without an em dash. · failure: none — the wording is display only.

## Acceptance

- AC-1 (REQ-1): 임시 홈의 보고서 폴더에 한도를 넘는 큰 프로젝트과 넘지 않는 작은 프로젝트를 놓으면, tidy 계획의 보관 후보가 큰 프로젝트의 파일에서만 나오고(첫 경로 마디 기준 묶음) 작은 프로젝트의 파일은 후보가 아니에요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(the_reports_threshold_measures_each_project_apart)'`
- AC-2 (REQ-2, REQ-3): 연결된 프로필의 기본 파일이 충돌이면 화면에 그 충돌이 한 줄만 나오고, 보류·차단된 파일의 연결 행은 linked 가 아니라 그 상태로 나와요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_screen_shows_a_conflict_once_and_a_held_file_not_as_linked)'`
- AC-3 (REQ-4): 라우팅 충돌 행과 에이전트 충돌 행이 파일 경로와 다음 행동을 이름해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_conflict_rows_name_the_file_and_the_next_step)'`
- AC-4 (REQ-5, REQ-9): 열린 행이 남은 실행의 마무리 문구는 "이번 실행에서 적용할 것은 없어요. N개는 직접 처리해야 해요:" 형태로 개수를 세고 그 아래 파일 경로와 다음 행동을 나열하며 em dash 가 없고, 열린 행이 없으면 "모두 최신이에요"라고 말해요(두 언어). 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_closing_wording_counts_open_rows_and_names_no_em_dash)'`
- AC-5 (REQ-7, REQ-8): tidy 줄이 D-6 이 기록한 범위를 이름하고, 보고서 후보의 행이 어느 프로젝트인지 이름해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_tidy_rows_name_the_home_scope_and_each_candidate_its_project)'`
- AC-6 (REQ-6): 이 변경이 만지지 않은 update·tidy 의 기존 골든·CLI 시험이 무변경으로 통과해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden --test update_conflict_baseline_cli --test update_user_layer_cli`

## Scope

- write: `src/tidy/rules.rs`
- write: `src/tidy/inventory.rs`
- write: `src/tidy/plan.rs`
- write: `src/home_routing/rules.rs`
- write: `src/update_tux.rs`
- write: `src/update_tidy.rs`
- write: `tests/update_tux_golden.rs`
- write: `tests/fixtures/` (화면 골든 갱신분)
- write: `.moai/specs/SPEC-20261203-update-screen-cleanup/**`
- read-only: `src/update.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. RED: AC-1 의 tidy 단위 시험과 AC-2..AC-4 의 화면 시험을 먼저 써서 베이스에서 실패를 기록하고 커밋해요.
2. GREEN: tidy 의 프로젝트별 측정(rules·inventory·plan), 화면의 접기·held·다음 행동·문구(update_tux)를 구현하고 골든을 의식적으로 재생성해요.
3. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 시험의 뮤턴트.

## Risks

- 화면 골든이 바뀌어요: 접기·held·다음 행동·문구는 모두 골든 줄을 옮겨요. 골든은 의식적으로 재생성하고 diff 로 순수 추가·변경만 확인해요.
- 프로젝트별 측정은 reports 아래 프로젝트 폴더 구분을 새로 읽어요. 폴더 구조가 다른 설치(프로젝트 폴더가 없는 옛 모양)에서는 전체 측정으로 물러나요.
- agents 충돌 행의 다음 행동 문구는 routing 과 같은 모양이되 agents 의 실제 해결 절차 이름을 따라요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | reports 의 items 는 폴더 안 첫 경로 마디(프로젝트)로 묶고, max_mib·max_files 는 프로젝트별로 따로 재며, 후보 선정도 그 측정이 넘은 프로젝트 안에서만 해요. 화면의 후보 행은 어느 프로젝트인지 이름해요. | 기준 1과 노트 12532 항목 1(원래 명세 SPEC-20261122-home-tidy D-5 "a project"). | 개정 |
| D-2 | 충돌 접기: 기본 파일이 충돌이면 같은 파일을 가리키는 연결 프로필 행을 기본 행 하나로 접어요(home_routing 규칙과 화면 접기 모두). Ok 접기는 지금처럼 유지해요. | 기준 2와 노트 12532 항목 2(src/home_routing/rules.rs:571-579, update_tux.rs:1307-1308). | 개정 |
| D-3 | held·blocked 의 연결 행은 linked 로 바꾸지 않고 그 상태로 보여요. | 노트 12532 항목 3(rules.rs:572). | 개정 |
| D-4 | 열린 행이 남으면 마무리 문구는 "이번 실행에서 적용할 것은 없어요. N개는 직접 처리해야 해요:" 형태로 개수를 세고 그 아래 파일 경로와 다음 행동을 나열해요. 열린 행이 없으면 "모두 최신이에요". em dash 는 쓰지 않아요. | 리더 개정 지시(2026-12-03)와 노트 12532 항목 5 — 옛 문구가 Still open 옆에서 끝난 것처럼 읽혔어요. | 개정 |
| D-5 | 라우팅·에이전트 충돌 행의 다음 행동은 그 절차가 이미 갖춘 안내(적용 플래그가 있으면 그 명령, 없으면 직접 처리 안내)를 보여요. 백업 후 교체(conflict-replace)를 라우팅·에이전트로 넓히지는 않아요 — 호스트 설정 전용으로 남아요. | 노트 12532 항목 4의 "넓힐지는 SPEC에서 정해요"에 대한 이 카드의 선택. | 개정 |
| D-6 | tidy 줄은 범위 `~/.moai (모든 프로젝트)` 를 이름해요. | 노트 12532 항목 5. | 개정 |

## Result

구현 커밋은 RED `ab415e4e728c23d058bd8b1794b8bfc6f77e656f`(시험 다섯), GREEN `2f70bb868017539cd3379a9466c0e887d270c5dd`(프로젝트별 측정·접기·held·다음 행동·문구·골든 재생성)이고 고치지 않은 베이스는 `d3b7c49c3b6310c73bb43929c270eea66a1f62c1`(승인 기록 커밋)이에요. RED 다섯은 각자 명시된 전제에서 실패했어요: tidy 시험은 작은 프로젝트의 파일이 유출되는 지점(plan.rs:302), 화면 시험은 충돌 세 줄(1080), 마크만 있는 행(1132), 개수 없는 옛 문구와 em dash(1185), 범위·프로젝트 이름 없는 tidy 행(1254).

검증 기록이에요. AC-1 의 verify 명령(--lib -E)과 여기에 더한 폴백 시험(the_reports_folder_without_projects_measures_the_whole_folder)은 exit 0, `2 tests run: 2 passed` 이고, AC-2..AC-5 의 verify 명령(--test update_tux_golden -E, 시험 넷)은 exit 0, `4 tests run: 4 passed` 이고, AC-6 의 verify 명령(골든 전체 + conflict_baseline + user_layer)은 exit 0, `73 tests run: 73 passed` 이고, update_command_cli 의 문구 핀 시험(갱신 후)도 exit 0 였어요. 화면 골른 15개는 MOAI_UPDATE_GOLDEN_WRITE=1 로 의식적으로 재생성했고 diff 는 에이전트 행 구분자(— → ·)와 마무리 블록뿐이었어요. cargo fmt --all 과 cargo clippy --offline --locked --all-targets -- -D warnings 은 exit 0 이에요.

새 가드 시험 여섯 + 하나의 추가 뮤턴트예요.

- guard-mutant: the_reports_threshold_measures_each_project_apart | the per-project grouping of reports_over reverted to one global group | exit 100
- guard-mutant: the_reports_folder_without_projects_measures_the_whole_folder | the whole-folder fallback group removed from reports_over | exit 100
- guard-mutant: the_screen_shows_a_conflict_once_and_a_held_file_not_as_linked | the conflict fold of linked profiles removed (Ok-only fold as before) | exit 100
- guard-mutant: the_conflict_rows_name_the_file_and_the_next_step | the conflict row's path and next action append removed | exit 100
- guard-mutant: the_closing_wording_counts_open_rows_and_names_no_em_dash | the closing wording reverted to the old Nothing left to apply text | exit 100
- guard-mutant: the_tidy_rows_name_the_home_scope_and_each_candidate_its_project | the candidate project naming removed (item_project always None) | exit 100
- guard-mutant: the_screen_shows_a_conflict_once_and_a_held_file_not_as_linked | the home_routing conversion reverted to the old non-conflict-to-linked condition | exit 0 (survived — 아래 알려진 갭)

뮤턴트는 매번 실행 뒤 git restore 로 되돌렸고 git status --short 로 트리를 확인했어요.

위험 경로 실측이에요. 화면 시험과 tidy 시험이 임시 홈·임시 원장에서 실제 렌더러와 계획을 돌려요: 프로젝트별 후보 분리, 한 줄 접기, held 표시, 경로·다음 행동, 새 마무리 문구(개수·목록·em dash 없음)가 전부 관찰돼요. 실제 HOME 은 만지지 않았어요.

설계와 다른 점과 남은 것이에요.

- D-3 의 rules.rs 절반은 화면 종단에서 관측되지 않아요: 옛 변환으로 되돌려도 화면이 기본 행의 held 상태를 그대로 보여주기 때문이에요(위의 생존 뮤턴트). 변환의 효과는 계획 JSON 의 프로필 action·detail 에만 남는데, 그 값을 핀하는 시험이 없어요. 화면 동작 자체는 시험으로 보호돼요.
- SPEC Scope 초안이 src/update_tux/tidy.rs(REQ-7·REQ-8 의 실제 위치)와 단어 핀 두 파일을 놓쳐 카드 스코프를 같은 generation 에서 세 번 넓혔어요(사유 기록).
- 영어 문구의 복수형(1 row / N rows)은 D-4 형태 안에서 구현이 정리했어요.
- Windows 는 이 세션에서 not_run 이에요.

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met
- AC-5: met
- AC-6: met

## Interview

- Q1: update 화면과 정리의 다섯 가지를 어떻게 다룰까요? → A: 권한 바닥(src/update)이라 SPEC 초안부터. 2026-12-03 리더 배차(C-708).
- Q2: 설계 방향은? → A: tidy 는 reports 를 프로젝트별로 재고, 화면은 충돌 한 줄·held 표시·파일 경로와 다음 행동·새 마무리 문구. 2026-12-03 리더 배차 지시(다섯 항목, 임시 HOME 픽스처 Rust 테스트만, tip 12eb63a706)에 따른 초안이에요.
- Q3: 개정 2는 무엇을 바꿨어요? → A: 사용자 혼란의 원인(충돌이 남은데 모두 최신 문구)을 반영해 마무리 문구를 열린 행 개수·목록 형태로 바꾸고 em dash 를 빼고, tidy 줄의 범위 표시와 후보의 프로젝트 이름을 REQ 로 더하고, 노트 12532 의 코드 위치(home_routing/rules.rs 를 Scope 에 추가)와 프로젝트별 grouping 의 원래 명세 근거를 적었어요. 2026-12-03 리더 지시.
