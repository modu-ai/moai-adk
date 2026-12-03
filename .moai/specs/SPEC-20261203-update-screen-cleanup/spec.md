---
id: SPEC-20261203-update-screen-cleanup
title: "update 화면과 정리: 프로젝트별 보고서 한도, 충돌 한 줄, held 표시, 다음 행동"
status: draft
revision: 1
created: 2026-12-03
---

# update 화면과 정리: 프로젝트별 보고서 한도, 충돌 한 줄, held 표시, 다음 행동

## Intent

리더 배차(2026-12-03, C-708)의 다섯 가지예요. ① tidy 의 보고서 한도가 폴더 전체 합계로 재져서 큰 프로젝트 하나가 한도를 넘기면 작은 프로젝트의 오래된 파일까지 보관 후보가 돼요(코드: src/tidy/rules.rs 의 Thresholds·fields, src/tidy/inventory.rs 의 rows·Measure — reports 종목의 items 가 프로젝트 구분 없이 합산돼요). ② 연결된 프로필의 기본 파일이 충돌이면 기본 행과 프로필 행에 같은 충돌이 두 줄로 나와요(코드: src/update_tux.rs ~1245-1300 의 default_row_of·folded·noted — 지금은 Ok 일 때만 접어요). ③ held(이번 실행에서 보류) 파일의 연결 행이 linked 로 보여요(같은 블록). ④ 라우팅·에이전트 충돌 행에 파일 경로와 다음 행동이 없어요(같은 블록의 parts.push 와 update_tux.rs:2688 의 agents part). ⑤ "Nothing left to apply" 문구(코드: src/update_tux.rs:710 근처의 NothingLeft)를 바꿔요. 권한 바닥(src/update)이라 사용자 승인이 먼저예요.

## Docs

정리는 보고서를 프로젝트별로 재요: 큰 프로젝트 하나가 한도를 넘겨도 그 프로젝트의 파일만 보관 후보가 되고, 작은 프로젝트의 파일은 그대로 있어요. 화면은 같은 충돌을 한 줄만 보여요(연결된 프로필은 기본 파일의 충돌 행 하나로 접혀요). 보류된 파일은 linked 가 아니라 보류라고 보이고, 라우팅·에이전트 충돌 줄은 파일 경로와 다음 행동을 보여요. 아무것도 적용할 것이 없을 때의 마무리 문구는 새 문장으로 바뀌어요.

## Non-goals

- tidy 의 임계값 숫자(max_mib 500·max_files 2000·archive_after_days 90)와 규칙 표는 그대로예요.
- tidy 의 적용(archive·delete)과 안전 장치는 그대로예요. 이 SPEC 은 화면과 후보 선정의 측정만 바꿔요.
- held 의 정의(24시간)와 held 가 적용을 막는 동작은 그대로예요.
- 충돌의 실제 해결 명령(conflict-replace·backup-then-replace)은 그대로예요. 화면에 다음 행동을 보여주는 것만 더해요.

## Requirements

- REQ-1: When the tidy plan measures the reports folder against its thresholds, it shall measure max_mib and max_files for each project folder under it, so that one project's size never puts another project's files among the archive candidates. · failure: none — the measure decides candidacy only, it never deletes.
- REQ-2: When a linked profile's default file is in conflict, the update screen shall show that conflict on one row, named by the default file's path. · failure: none — the row is display only, the conflict itself is decided elsewhere.
- REQ-3: When a linked profile's file is held from this run, the update screen shall show the held state on that profile's row instead of the linked mark. · failure: none — the held mark is display only.
- REQ-4: When the update screen renders a routing or agents conflict row, the row shall name the conflicting file's path and the next action that resolves it. · failure: none — the row is display only.
- REQ-5: While a run has nothing to apply, the update screen's closing wording shall be the text decision D-4 records, in the answer's language. · failure: none — the wording is display only.
- REQ-6 (REQ-1): While the tidy plan and the update screen run, everything outside REQ-1 to REQ-5 shall stay exactly as before.

## Acceptance

- AC-1 (REQ-1): 임시 홈의 보고서 폴더에 한도를 넘는 큰 프로젝트과 넘지 않는 작은 프로젝트를 놓으면, tidy 계획의 보관 후보가 큰 프로젝트의 파일에서만 나오고 작은 프로젝트의 파일은 후보가 아니에요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(the_reports_threshold_measures_each_project_apart)'`
- AC-2 (REQ-2, REQ-3): 연결된 프로필의 기본 파일이 충돌이면 화면에 그 충돌이 한 줄만 나오고, 보류된 파일의 연결 행은 linked 가 아니라 보류로 나와요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_screen_shows_a_conflict_once_and_a_held_file_not_as_linked)'`
- AC-3 (REQ-4): 라우팅 충돌 행과 에이전트 충돌 행이 파일 경로와 다음 행동을 이름해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_conflict_rows_name_the_file_and_the_next_step)'`
- AC-4 (REQ-5): 아무것도 적용할 것이 없는 실행의 마무리 문구가 D-4 의 새 문장(두 언어)이에요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_nothing_left_wording_is_the_decided_text)'`
- AC-5 (REQ-6): 이 변경이 만지지 않은 update·tidy 의 기존 골든·CLI 시험이 무변경으로 통과해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden --test update_conflict_baseline_cli --test update_user_layer_cli`

## Scope

- write: `src/tidy/rules.rs`
- write: `src/tidy/inventory.rs`
- write: `src/tidy/plan.rs`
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
| D-1 | reports 의 max_mib·max_files 는 프로젝트 폴더별로 따로 재고, 후보 선정도 그 측정 안에서만 해요. | 기준 1: 큰 프로젝트 하나가 작은 프로젝트의 파일을 보관 후보로 만들지 않기. | 개정 |
| D-2 | 충돌 접기는 지금과 반대로: 기본 파일이 충돌이면 연결 프로필 행을 기본 행 하나로 접어요. Ok 접기는 지금처럼 유지해요. | 기준 2: 같은 충돌 한 줄. | 개정 |
| D-3 | held 의 연결 행은 held 로 보여요. | 기준 2: held 파일이 linked 로 보이는 오류. | 개정 |
| D-4 | NothingLeft 문구는 한국어 "모두 최신이에요 — 적용할 것이 없어요", 영어 "Everything is up to date — nothing to apply" 로 바뀌어요. | 리더 배차 다섯째 항목. 승인 시 사용자가 이 문장을 고칠 수 있어요. | 개정 |

## Interview

- Q1: update 화면과 정리의 다섯 가지를 어떻게 다룰까요? → A: 권한 바닥(src/update)이라 SPEC 초안부터. 2026-12-03 리더 배차(C-708).
- Q2: 설계 방향은? → A: tidy 는 reports 를 프로젝트별로 재고, 화면은 충돌 한 줄·held 표시·파일 경로와 다음 행동·새 마무리 문구. 2026-12-03 리더 배차 지시(다섯 항목, 임시 HOME 픽스처 Rust 테스트만, tip 12eb63a706)에 따른 초안이에요.
