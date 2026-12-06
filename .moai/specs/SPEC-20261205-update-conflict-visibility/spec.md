---
id: SPEC-20261205-update-conflict-visibility
title: "moai update 충돌 가시성: 대기 파일 이름, 요약 한 줄, 비교 방법"
status: approved
revision: 1
created: 2026-12-05
branch: spec/update-conflict-visibility-20261205
approval: {by: user, at: 2026-12-05, basis: "리더 ANSWER(2026-12-05): 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요 — SPEC-20261205-update-conflict-visibility 개정 1(노트 12983, 커밋 6fc6eb1; 레인이 물은 쉬운 말 문안: ① 대기 파일의 ~ 경로를 안내 줄이 직접 말하고 파일당 한 번 ② 계층 요약이 파일당 한 줄로 접힘 ③ 충돌 안내가 내 경로·새 파일 경로·diff 명령을 말함; 봉투에 agents_dir 필드 추가; 화면 문구와 봉투 필드 하나만 변경, 스키마·statusline·by_state 불변). 리더 결정 노트 12984. 아래 digest는 승인 질문이 보여 준 값(레인이 다시 읽어 대조 — 같음)인 approval@2 ledger 기록값이에요.", digest: "sha256:0b7ea5e5ebdb6fa80f727e5bf30c3dd291110ce78943121d04178a3a9e84ee01"}
---

# moai update 충돌 가시성: 대기 파일 이름, 요약 한 줄, 비교 방법

## Intent

C-673 랜딩 뒤 사용자가 다시 붙여 넣은 moai update 화면(빌드 78)에서 세 가지가 남았어요(리더 조사 노트 12583, C-673 결정 노트 12867). ① 라우팅 파일이 충돌이면 흐름 파일이 대기하는데 안내가 "rules/moai.md is a conflict; this file waits"만 말하고 기다리는 파일의 이름을 말하지 않아요. 연결된 프로필 폴더가 있으면 같은 안내가 호스트마다 한 번씩 붙어요. ② 질문 화면의 계층 요약은 아직 호스트마다 한 줄을 만들어서 화면 행은 한 행으로 접힌 것과 다르게 "충돌이 두 번" 보일 수 있어요. ③ 충돌 해결 안내가 "내 파일과 새 파일을 비교해 하나를 고르세요"만 말하고 새 파일이 어디 있는지, 무엇과 비교할지 명령을 알려 주지 않아요. 읽는 사람은 충돌을 직접 푸는 사용자와 그 화면을 함께 보는 리더·레인이에요.

지금 동작은 두 번 잰 사실이에요(이 브랜치 tip 2cb4cb2ada에서 읽음, 2026-12-05): 대기 안내의 detail은 `src/home_routing/rules.rs:651-660`에서 만들어지고 기다리는 파일의 경로는 같은 JSON의 `flow.path`에 이미 있으며, 화면은 `src/update_tux.rs:1390-1401`에서 detail만 그대로 출력해 연결된 클론이 같은 detail을 호스트당 한 번씩 밀어요. 계층 요약의 라우팅 블록은 `src/update.rs:2557-2565`의 호스트 루프이고 접기 키(`routing_summary_file`, `src/update.rs:2530-2535`)는 이미 존재해요. 해결 안내는 `src/update_tux.rs:1172-1184`의 `conflict_next_text`이고 새 파일 경로는 미리보기 JSON의 `package`(설치된 버전 폴더의 skills/moai, `src/update.rs:2679-2682`)에서 화면 계층이 만들 수 있어요.

## Docs

`moai update` 화면이 충돌을 스스로 풀 수 있게 말해요. 라우팅 파일이 충돌이면 대기하는 흐름 파일의 ~로 줄인 경로를 같은 안내 줄에서 말해요(두 언어 모두). 대기 안내는 실제 파일마다 한 번만 나와요(연결된 프로필 폴더가 몇 개여도). 질문의 계층 요약은 라우팅 파일 하나당 한 줄을 말해요(연결 행은 그 행이 이름하는 기본 행에 접히고, 세기는 실제 파일 기준). 충돌 행의 해결 안내는 충돌 파일의 ~ 경로와 새 파일의 경로, 실행할 수 있는 diff 명령을 함께 말해요(라우팅은 설치된 패키지의 라우팅 원본, 에이전트는 에이전트 원본). 상태 스키마와 JSON의 계획 필드는 바뀌지 않고, 경로는 출력할 때만 ~로 접혀요. 에이전트 원본 디렉터리를 미리보기 봉투가 하나 더 실어요.

## Non-goals

- 상태 스키마(`card`·plan JSON의 state/action 값)는 바뀌지 않아요 — 표시 라벨과 안내 문장만이에요.
- statusline 집계는 이미 닫힌 hold·충돌을 올바르게 세므로 이 SPEC이 손대지 않아요.
- `ledger status`의 by_state 히스토그램은 저장 상태의 통계라 그대로예요.
- 기본-경고 대 --enforce 동작(worktree 한도)은 이 SPEC 밖이에요.
- `tests/fixtures/update_tux/preview-*.json`의 옛 상태 폴더 경로는 이 카드에서 고치지 않아요(상태 폴더 문자열은 C-753의 스캔 영역).
- 에이전트 충돌의 새 파일 경로를 패키지 경로 문자열에서 자르는 방식은 쓰지 않아요(봉투 필드를 더하는 게 정확해요).

## Requirements

- REQ-1: When a routing file is a conflict and a flow file waits behind it, the `moai update` screen's waiting notice shall name the waiting file's home-folded path in both languages, keeping the waiting wording. · failure: none — the waiting wording itself carries the state, so a detail without a path is the defect the pin catches
- REQ-2: A waiting file shall be named once per real file on the screen, however many profile folders read it through a link; a flow detail that is not the waiting notice keeps rendering verbatim. · failure: none — deduplication beyond the waiting notice is a different rule and stays out
- REQ-3: The question screen's layer summary shall print one line per distinct routing file — a row read through a link folds into the default row it names — with counts per real file. · failure: none — a linked row whose default row is absent keeps its own line, so nothing is hidden
- REQ-4: A conflict row's guidance shall name the conflicting file's home-folded path, the new file's home-folded path (the installed package's routing source for routing rows; the installed agents source for agents rows) and a runnable compare command, in both languages, with no em dash in the wording it prints. · failure: none — a host whose conflict-replace flag applies keeps the apply-command wording, so the flag path is not narrowed
- REQ-5: When a preview JSON is printed, the screen shall keep the plan details as data, shorten paths to the home form at print only, and carry one optional envelope field that names the installed agents source directory without changing any other plan schema field. · failure: none — the envelope field is optional, so consumers that ignore it see today's shape

## Acceptance

- AC-1 (REQ-1, REQ-2): 기본 호스트의 flow가 held(path·detail 보유)이고 연결된 클론이 같은 것을 가진 픽스처에서, 화면의 대기 줄은 접힌 흐름 경로를 이름으로 담고 대기 문구를 유지하며 정확히 한 번 나와요. 고치기 전에는 실패해요. · verify: `cargo test --offline --locked --test update_tux_golden`
- AC-2 (REQ-1): rules.rs의 JSON detail이 기다리는 파일의 경로(파일 이름 moai-flow.md 포함)를 담고 "waits"를 유지하는 것을 픽스처가 단언해요. 고치기 전에는 실패해요. · verify: `cargo test --offline --locked --test home_routing_rules`
- AC-3 (REQ-3): 손으로 만든 라우팅 행들(기본 + 같은 파일을 이름하는 연결 행 + 기본 없는 연결 행)에서 layer_summary는 구분된 파일마다 정확히 한 줄을 말하고 연결 중복은 줄을 더하지 않아요. 고치기 전에는 실패해요. · verify: `cargo test --offline --locked --lib`
- AC-4 (REQ-4, REQ-5): 충돌 행의 안내가 접힌 충돌 경로·접힌 새 파일 경로·`diff` 명령을 담고(라우팅과 에이전트 행 각각), "resolve"/"해결"을 유지하며 em dash가 없어요. 고치기 전에는 실패해요. · verify: `cargo test --offline --locked --test update_screen_words_cli`
- AC-5 (REQ-4): 골든 행 시험이 충돌 행의 경로+diff 존재를 단언하고 기존 단정(파일 이름·resolve·em dash 부재)을 유지해요. · verify: `cargo test --offline --locked --test update_tux_golden`
- AC-6 (REQ-2, REQ-5): 기존 회귀 핀이 통과해요 — legacy flow note는 그대로 한 줄, held JSON action은 불변. · verify: `cargo test --offline --locked --test update_conflict_baseline_cli`

## Scope

- write: `src/home_routing/rules.rs`
- write: `src/update_tux.rs`
- write: `src/update.rs`
- write: `tests/update_screen_words_cli.rs`
- write: `tests/update_tux_golden.rs`
- write: `tests/home_routing_rules.rs`
- write: `.moai/specs/SPEC-20261205-update-conflict-visibility/spec.md`
- read-only: `src/home_routing.rs`
- read-only: `src/agents.rs`
- read-only: `src/agent_install.rs`
- read-only: `src/statusline/state.rs`
- read-only: `tests/update_conflict_baseline_cli.rs`
- read-only: `tests/claude_md_home_cli.rs`
- read-only: `tests/fixtures/update_tux`
- forbidden: `src/update_tux/tidy.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. RED: AC-1·AC-3·AC-4의 핀을 먼저 쓰고 지금 바이너리에서 실패를 기록해요. 핀 자리: update_tux_golden의 대기 줄 시험(AC-1), update.rs의 layer_summary 시험(AC-3), update_screen_words_cli의 안내 시험(AC-4).
2. rules.rs:651-660의 detail에 기다리는 파일의 경로를 더해요(AC-2). 문구는 "waits"를 유지해요.
3. update_tux.rs: 대기 줄을 flow.path에서 접어 구성하고 접힌 경로로 중복 제거해요(REQ-1·REQ-2). `conflict_next_text`가 충돌 경로·새 파일 경로를 받아 안내 문장과 `diff <yours> <new>`를 `: `로 이어 말하게 하고, 에이전트 부분도 fold_home을 통과시켜요(REQ-4).
4. update.rs: 미리보기 봉투에 에이전트 원본 디렉터리 필드를 하나 더해요(REQ-5), layer_summary의 라우팅 블록을 routing_summary_file 키로 한 줄씩 접어요(REQ-3).
5. 핀 갱신: update_screen_words_cli:121-125와 update_tux_golden:896-910의 안내 문자열 배열을 새 문구로, update_tux_golden:1141-1183을 강화해요. 골든 재생성은 예상 없음(픽스처에 충돌·held·flow detail 봉투가 없어요 — 확인된 조사 결론).
6. 문구를 바꾸면 그 문구를 고정한 다른 테스트를 grep해 card 세트에 안 잡혀도 직접 확인해요(스캔 표: style_banner_scan·project_update_generation_cli·update_generation_cli·install_inspect — 조사에서 충돌 없음 확인).
7. READY: cargo fmt --all, cargo clippy, `moai check affected --card <base>..<head>` bare, 위험 경로는 아님(삭제 없음 — 화면 문구 변경)이지만 삭제 도구가 아닌 이 카드의 일회성 실행 증거는 예외 없이 요구되지 않아요. tier 2라 guard-mutant는 새 가드 테스트 기준으로 판정해요.

## Risks

- src/update.rs는 C-753(lazarus, 상태 폴더 상수)과 겹쳐요 — 이 카드의 영역(2539-2595·2729-2743)과 C-753의 예상 영역(1206-1228 부근)은 선형으로 떨어져 있지만 같은 파일이라 머지 순서를 리더가 정해요.
- 문구 변경이 plan JSON의 detail 바이트를 바꿔 plan_digest가 달라져요 — digest는 한 실행 안의 preview-confirm 대조에만 쓰여 안전해요.
- 새 안내가 행을 길게 만들어요 — wrap은 공백에서 자르고 핀은 기존처럼 너비 400 보기를 써요.
- REQ-10 계열: 모든 새 문자열은 영어·한국어 쌍으로요. 한국어는 이미 핀된 개발자 용어(보류·충돌·해결)를 써요. SPEC-20261203 D-4의 em dash 금지를 안내 문장 안에서 유지하고 부분 안의 가운뎃점도 쓰지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 대기 파일 이름은 두 곳에 생겨요: rules.rs의 JSON detail에 경로를 더하고(AC-2), 화면은 flow.path에서 접어 구성해요 — JSON과 화면이 같은 사실을 말해요. | --json 소비자와 화면의 불일치를 막는 규칙(REQ-5) | 화면 전용으로 되돌림(개정) |
| D-2 | 계층 요약의 접기 키는 routing_summary_file(연결 행은 기본 행의 파일)이고 파일당 첫 행을 말해요. 행들의 worst-action 병합은 거절 — 어떤 행에도 없는 상태를 인쇄하게 돼요. | 화면의 D-2 규칙과 대칭, 기본 행이 먼저 오는 순서 보장(home_routing.rs:347) | 호스트별 유지로 되돌림(개정) |
| D-3 | 새 파일 경로: 라우팅은 봉투의 package + 라우팅 원본 상대 경로, 에이전트는 봉투에 더하는 에이전트 원본 디렉터리 + 파일 이름. diff 명령은 `diff <yours> <new>` 형태로 안내 문장 뒤에 `: `로 이어요. | 라우팅 원본은 render가 {invoke} 토큰 하나만 바꿔 diff가 실용적(조사 결론); 에이전트는 경로 자르기 대신 정확한 필드 | 안내 문장만으로 되돌림(개정) |
| D-4 | 대기 줄의 중복 제거 키는 접힌 흐름 경로예요(연결 클론이 기본 경로를 그대로 가지므로 같은 detail이면 같은 경로). 대기 안내가 아닌 flow detail은 그대로 한 줄씩. | consumer_folder가 링크 사례에서 detail을 복제하는 메커니즘(조사 실측) | 중복 제거 제거(개정) |

## Interview

- Q1: 이 초안을 그대로 승인할까요? (대기 파일 이름·한 번 표시, 계층 요약 한 줄, 안내의 새 파일 경로+diff 명령, 에이전트 원본 봉투 필드; 화면 문구만, 스키마·statusline·by_state 불변) → A: (사용자 답 대기 — LANE-BLOCKED로 요청)
