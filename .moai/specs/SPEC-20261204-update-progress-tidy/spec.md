---
id: SPEC-20261204-update-progress-tidy
title: "moai update는 실행 직후 진행을 보여 주고 tidy 훑기는 후보 종류를 먼저 봐요"
status: approved
revision: 1
created: 2026-12-04
branch: spec/update-progress-tidy-20261204
approval: {by: user, at: 2026-12-04, basis: "리더 결정 노트 12616: 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 ① 실행 직후와 단계별 진행 줄(stderr만, --json stdout 불변) ② tidy 후보 종류 우선 훑기와 비후보 최상위만 방문 ③ 마감에 걸린 계획의 partial 표시 ④ keep 항목 요약과 화면 상한·프로젝트별 합계, nothing_to_apply의 confirm_with 제거 ⑤ 삭제·이동 규칙·후보 판정·마감 값의 유지와 거절 결정 digest 기억의 미채택(D-2)을 담았어요. 승인 대상 digest는 작성자가 spec show로 확인한 이 개정 1의 값이에요.", digest: "sha256:3abae7f7d3b02f02b07c7a884c0f07928858816304f08294563947d4c6b8739d"}
---

# moai update는 실행 직후 진행을 보여 주고 tidy 훑기는 후보 종류를 먼저 봐요

## Intent

`moai update`는 끝날 때까지 약 30초 동안 아무것도 보여 주지 않아 다운된 것처럼 보여요. 사용자 요구(2026-12-04): "업데이트 중이라는 상태 메세지를 먼저 보여주도록 하자. 업데이트 할 내용이 많을 경우 다운 된것으로 오인할 수가 있다."

측정(리더 실측과 조사 에이전트, 빌드 78, 2026-12-03 21:45–21:53 UTC, tip 1709c062b0): update 실행 real 31.3초 가운데 30.0초가 tidy의 상태 폴더 훑기이고 나머지 단계는 합쳐서 약 1.3초예요. 원인은 tidy 훑기가 모든 최상위 폴더를 알파벳 순서로 방문하는 것으로, 정리 후보가 될 수 없는 대형 폴더(build 약 67GB, claude-profiles 약 8.2GB)를 다 훑은 뒤에야 후보 폴더(reports)에 닿아요. 마감(30초)에 걸린 계획은 빈 목록이 되고, 화면은 그 부분을 말없이 생략해요. 진행 표시 도우미(`src/progress.rs`, stderr 터미널 전용)는 이미 있지만 update가 그 목록에 없어요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- `src/progress.rs`: 이미 있는 진행 도우미 — stderr가 터미널일 때만 설치되는 싱크에 단계마다 한 줄을 쓰고, 파이프·훅·테스트 환경에서는 아무 것도 쓰지 않으며 stdout 봉투는 만지지 않아요. `shows_progress` 목록(`src/main.rs`)에 이 싱크를 설치할 명령을 나열하는데 update가 빠져 있어요.
- `src/tidy/mod.rs`: 한 번의 기본 마감은 30초예요. `src/tidy/inventory.rs`의 훑기는 자식을 알파벳 순서로 정렬해 전부 방문하고 항목마다 메타데이터를 읽어요.
- `src/update_tux/tidy.rs`: 정리 후보 화면이 후보를 매번 전부 나열해요(상한도 요약도 없음). `src/update.rs`: 미리보기 JSON이 `nothing_to_apply`일 때도 `confirm_with`를 넣어요.
- 공식 문서로 확인한 것은 없어요 — 이 변경은 제품의 출력 순서와 훑는 범위에 관한 것이라 외부 규격이 없어요.

## Non-goals

- 삭제·이동 규칙과 후보 판정(무엇이 후보인지)은 그대로예요.
- `--json` stdout의 형태는 바꾸지 않아요(진행 줄은 stderr 전용이고 비터미널에서는 아무 것도 써요).
- 30초 마감 값 자체는 바꾸지 않아요 — 훑는 순서와 범위로 비용을 줄여요.
- 거절한 결정을 digest로 기억하는 것은 이 SPEC이 채택하지 않은 선택지예요(D-2).

## Requirements

- REQ-1: When a `moai update` run starts in a session whose stderr is a terminal, the run shall print its first progress line before the preview computation begins and one progress line at each stage of the run in the run's order · failure: none — the stages are the ones the Plan lists.
- REQ-2 (REQ-1): The run shall keep every progress byte off stdout · failure: none — the `--json` stdout stays identical to the same run without progress lines and a non-terminal stderr installs no sink and writes nothing anywhere.
- REQ-3: The tidy inventory shall visit the top-level entries of the state folder in an order that puts the candidate kinds (reports, logs, evidence, receipts) first and that stops at the top level of every non-candidate entry (a build folder, a worktree folder, another product's folder, an unknown name) · failure: none — what counts as a candidate and what may be archived or deleted stays exactly as before.
- REQ-4 (REQ-3): A tidy plan whose scan hits its time limit shall be marked as partial, never reported as an empty result · failure: none — entries the scan actually visited keep their over-limit marking.
- REQ-5: The tidy result shall not list keep items one by one: the `--json` preview summarizes keep items per folder (or leaves them out of the item list), and the terminal screen shows the first few candidates and per-project totals instead of every candidate · failure: none — archive and delete candidates keep their rows and the pick command stays.
- REQ-6: When the preview carries `nothing_to_apply`, it shall carry no `confirm_with` · failure: none — the tidy screen follows the same rule and prints no pick command then.
- REQ-7: Everything this SPEC does not touch shall stay exactly as before · failure: none.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-6): TTY 표준오류를 가진 세션에서 `moai update`가 실행 직후 첫 진행 줄과 단계별 진행 줄을 stderr에 쓰고, `--json`의 stdout이 진행 줄 없는 실행과 같으며, `nothing_to_apply`인 미리보기가 `confirm_with`를 갖지 않는 것을 Rust 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test update_cli`
- AC-2 (REQ-3, REQ-4): 큰 build 폴더를 넣은 임시 상태 폴더에서 reports 후보가 마감 전에 나오고, 마감에 걸린 계획이 빈 목록이 아니라 partial로 표시되며, 비후보 최상위 항목은 최상위만 방문하는 것을 테스트가 측정해 보여 줘요 · verify: `cargo nextest run --locked --offline --test update_tux_tidy`
- AC-3 (REQ-5): 미리보기와 화면이 keep 항목을 하나하나 나열하지 않고 화면이 첫 몇 개의 후보와 프로젝트별 합계를 보여 주는 것을 골든 시험이 보여 줘요 · verify: `cargo nextest run --locked --offline --test update_tux_golden`

## Scope

- write: `src/main.rs`
- write: `src/tidy/mod.rs`
- write: `src/tidy/inventory.rs`
- write: `src/update.rs`
- write: `src/update_tidy.rs`
- write: `src/update_tux/tidy.rs`
- write: `tests/update_cli.rs`
- write: `tests/update_tux_tidy.rs`
- write: `tests/update_tux_golden.rs`
- write: `tests/home_tidy_cli.rs`
- write: `tests/install_no_dead_ends.rs`
- write: `tests/repo_scans_table.rs`
- read-only: `src/progress.rs`(도우미 재사용), `src/update_tux/`(나머지), `src/tidy/`(나머지)
- forbidden: 삭제·이동 규칙의 변경, 후보 판정의 변경, `--json` stdout 형태의 변경, 마감 값의 변경

## Plan

1. (했어요) 조사: `shows_progress` 목록, tidy 마감과 훑기, 후보 화면, `confirm_with` 지점, `progress.rs` 도우미 API를 읽었어요.
2. 승인 뒤: `shows_progress`에 update를 더하고 update 실행 경로에 단계별 `progress::note`를 배선해요(첫 줄은 미리보기 계산 전). 진행 단계는 패키지, 스킬·에이전트·규칙, hooks, git hooks, 정리 훑기의 여섯이에요.
3. tidy inventory: 후보 종류를 먼저 방문하고 비후보 최상위 항목은 최상위만 방문하며, 마감에 걸린 계획을 partial로 표시해요.
4. 미리보기와 화면: keep 항목을 폴더별로 요약(또는 항목 목록에서 뺌), 화면은 첫 몇 개와 프로젝트별 합계, `nothing_to_apply`의 `confirm_with`를 빼요.
5. 세 시험 모듈을 갱신하고 `moai check affected --card`와 SPEC Result를 적어요.

## Risks

- 진행 줄은 TTY 감지에 의존해요 — 훅·테스트 같은 비터미널 stderr에서는 아무 것도 쓰지 않아 기존 출력 계약이 유지돼요.
- 훑는 순서 변경으로 마감 시점의 통계(바이트·파일 수)가 이전과 달라져요 — partial 표시가 그 사실을 알리고, 통계 소비자는 preview의 tidy 부분뿐이에요.
- 후보 폴더 자체가 마감보다 큰 경우에도 partial로 정직하게 표시돼요 — 빈 목록으로 위장하지 않아요.

## Interview

- none: 방향과 기본안은 사용자 요구(2026-12-04)와 리더 조사(카드 본문의 측정과 원인)가 정했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 훑는 순서·범위와 표시 방식만 바꾸고 후보 판정·삭제·이동 규칙은 그대로 둬요 | 카드 본문의 제약과 REQ-7 | 후보 판정을 바꾸는 개정 |
| D-2 | 거절한 결정을 digest로 기억하는 것은 이 SPEC이 채택하지 않은 선택지로 기록만 해요 | 표시 방식 변경으로 카드의 불평이 해소되고 상태 추가는 이 변경의 범위를 넘어요 | 채택하는 개정 |
| D-3 | 진행 줄은 stderr 전용이고 `--json` stdout은 바뀌지 않아요 | 기존 출력 계약(REQ-2)과 `progress.rs` 설계 | json에 진행을 넣는 개정 |
