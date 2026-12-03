---
id: SPEC-20261203-release-leader-name
title: "card release의 leader 게이트가 등록 이름을 묻지 않아요"
status: approved
revision: 1
created: 2026-12-03
approval:
  by: user
  at: 2026-12-03
  basis: "리더 세션의 선택 질문에서 사용자가 \"승인 (추천)\" 을 골랐어요. 리더가 장부 결정 노트 12521 에 질문과 답, 대상 digest 를 그대로 적었고 레인은 digest 를 다시 읽어 같은 값을 확인한 뒤 이 블록을 옮겨 적었어요."
  digest: "sha256:a0844d4672f970b0460281ef6179d591cb1bc391e54108d5728c3af2da4e5f73"
---

# card release의 leader 게이트가 등록 이름을 묻지 않아요

## Intent

카드 본문의 실측(2026-12-02): 런처(`moai cc -l`)가 리더 창을 `leader-<project>` 이름으로 등록하는데, `card release C-601 --by leader`의 leader 게이트가 원장 항목의 이름이 정확히 `leader`인지까지 물어 not_leader로 거절했어요. 같은 이유로 `session-register --name leader --mode leader`도 leader-moai-adk가 살아 있다며 거절돼서, 리더는 런처 이름 아래에서는 죽은 레인의 예약을 영영 풀 수 없었어요. 이 SPEC은 그 게이트가 이름이 아니라 모드와 세션으로 리더를 확인하게 고쳐요. 권한 판정 코드라 사용자 승인이 먼저예요.

## Docs

leader 게이트는 이제 등록 이름을 보지 않아요. 세션 원장에 살아 있는 `leader` 모드 항목이 있고, 그 항목의 session이 이 호출의 세션이면 통과해요 — 이름이 `leader`든 `leader-moai-adk`든 무엇이든요. 이 호출의 세션이 그런 항목의 session이 아니면, 세션 id가 없으면, 원장을 읽지 못하면, 지금과 똑같이 거절해요. `card release`의 나머지 단계(살아 있는 임대의 증명, 판정 PASS 거절)도 지금과 같아요.

## Non-goals

- `--by leader` 요건은 그대로예요(다른 단어는 그대로 거절돼요).
- 살아 있는 임대를 풀 때의 증명(early proof) 검사는 한 줄도 안 바뀌어요.
- verdict가 PASS인 review 카드의 거절(verdict_pass)도 그대로예요.
- 세션 원장의 형식이나 등록 절차는 바뀌지 않아요.

## Requirements

- REQ-1: When a card command's leader gate runs for a call whose session is the session of a lane-registry entry in mode `leader` whose lease is still live, the gate shall accept the call whatever that entry's name is.
- REQ-2 (REQ-1): IF the call carries no session id, THEN the gate shall refuse exactly as it does today.
- REQ-3 (REQ-1): IF no live entry in mode `leader` names the call's session as its session, THEN the gate shall refuse exactly as it does today.
- REQ-4 (REQ-1): IF the lane registry cannot be read, THEN the gate shall refuse as it does today, never an answer of yes.
- REQ-5: While the gate refuses a call, its refusal wording shall name the mode-and-session requirement without pinning an entry name.
- REQ-6 (REQ-1): While this SPEC's change lands, `card release`'s steps around the gate and the gate's other callers shall keep their behavior except for the name freedom.

## Acceptance

- AC-1 (REQ-1): 단위 시험이 두 이름을 다 보여요: 원장에 `leader-moai-adk`와 `leader` 이름의 살아 있는 leader 모드 항목이 각각 있을 때, 그 항목의 session으로 게이트를 부르면 둘 다 통과해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(the_leader_gate_accepts_a_live_leader_mode_entry_whatever_its_name)'`
- AC-2 (REQ-2, REQ-3, REQ-4): 세션 id가 없거나, 다른 세션의 항목만 있거나, 원장을 읽지 못하면 지금과 같이 거절돼요. 고치기 전에도 통과해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(no_leader_entry_and_no_session_id_confirm_nothing)'`
- AC-3 (REQ-1, REQ-5, REQ-6): `card release --by leader`가 leader-<project> 이름의 항목 아래에서 죽은 레인의 예약을 증명이 갖출 때 풀어요. 다른 세션의 호출은 거절되고, 그 거절 문구가 항목 이름을 못 박지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test card -E 'test(card_release_succeeds_with_a_named_leader_entry_and_refuses_others)'`
- AC-4 (REQ-6): `card release`의 기존 CLI 시험 파일 전체가 무변경으로 통과해요. · verify: `cargo nextest run --offline --locked --test card`

## Scope

- write: `src/card/land/batch.rs`
- write: `tests/card/card_leader_release_cli.rs`
- write: `.moai/specs/SPEC-20261203-release-leader-name/**`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. RED: 두 이름의 단위 시험(AC-1)과 release CLI 시험(AC-3)을 먼저 써서 베이스에서 실패를 기록하고 커밋해요. AC-2·AC-4의 보존 시험도 같이 놓아요.
2. GREEN: `src/card/land/batch.rs`의 leader 게이트가 이름 조건을 빼고 모드·임대·session만 비교하게 고치고, 거절 문구를 REQ-5 대로 고쳐요.
3. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 시험의 뮤턴트.

## Risks

- 게이트가 이름을 보지 않게 되면 leader 모드 항목이 여러 개일 때 어떤 항목이든 그 session만 맞으면 통과해요. 항목의 session이 호출 세션과 같아야 한다는 조건은 그대로라, 다른 세션이 리더 행세를 할 수 없어요.
- 이 게이트를 같이 쓰는 land-batch·land-sync·check-affected 배치 게이트도 같은 자유를 얻어요. 이것이 이 SPEC의 의도예요(한 게이트, 한 동작).
- 거절 문구가 바뀌어 문구를 세는 테스트가 있다면 그 테스트를 이 카드에서 고쳐요(Scope의 두 파일 안에서).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 리더 확인은 (모드 `leader`, 임대 생존, session 일치)의 세 가지고, 항목 이름은 보지 않아요. | 카드 본문의 실측(런처 이름 leader-<project> 아래 release가 항상 거절)과 런처 이름 결정(SPEC-20261125-agent-team-session-names·2026-11-27 이름 잠금). | 개정 |
| D-2 | 게이트는 하나예요: release·land-batch·land-sync·check-affected 배치가 같은 함수를 타므로 고침도 한 곳이에요. | 코드 실측(2026-12-03): release_by_leader 와 land-batch 가 같은 leader_reason 를 부름. | 개정 |
| D-3 | 거절 문구는 모드·session 요건을 이름하고 `--name leader` 자리표를 없애요. | REQ-5. 잘못된 안내를 남기면 런처 이름 아래에서 같은 함정이 반복돼요. | 개정 |

## Result

구현 커밋은 RED `1caecf9b7a60e629a68b18ad9ed5a2e3fda20f28`(두 이름 단위 시험 + release CLI 시험), verify 수정 `7884101de2d1516fe0789560d65ce20aa1b1e4e6`(AC-3·AC-4 의 verify 줄이 없는 타깃 card_leader_release_cli 를 이름해 실제 card 통합 타깃으로 고침 — verify 문자열은 승인 커버 밖이라 승인 digest 불변), GREEN `04a80f3abc4636aa9e0f40b7beec42e0ddbe93ab`(leader_reason 의 이름 동등 조건 제거 + 거절 문구 갱신)이고 고치지 않은 베이스는 `050698518ad2e3144aed0106830817cff7f85c09`(승인 기록 커밋)예요. RED 단위 시험은 named-differently 전제(leader-moai-adk)에서 실패했고 RED CLI 시험은 (a) not_leader 로 실패했어요 — 문구 절반(REQ-5)은 (a) 패닉 뒤라 미도달로 기록되고, 베이스 거절 텍스트에 `--name leader` 가 있는 것이 실행 출력으로 확인됐어요.

검증 기록이에요. AC-1·AC-2 의 verify 명령(--lib -E, 시험 둘)은 GREEN 트리에서 exit 0, `2 tests run: 2 passed` 이고, AC-3 의 verify 명령(--test card -E)은 exit 0, `1 test run: 1 passed` 이고, AC-4 의 verify 명령(--test card 전체)은 exit 0, `1804 tests run: 1804 passed`(356.9초)예요. 게이트를 만지는 lib 시험 전부(`/confirm_leader/ or /leader/` 필터) 58/58, 문구를 핀으로 잡는 four_causes 계열 둘을 명시 실행해 2/2 였어요. cargo fmt --all 과 cargo clippy --offline --locked --all-targets -- -D warnings 은 exit 0 이에요.

새 가드 시험 둘의 뮤턴트예요.

- guard-mutant: the_leader_gate_accepts_a_live_leader_mode_entry_whatever_its_name | the entry name equality re-added to the gate lookup | exit 100
- guard-mutant: card_release_succeeds_with_a_named_leader_entry_and_refuses_others | the session-equality match arm of the gate replaced with an unconditional Ok | exit 100

뮤턴트는 매번 실행 뒤 git restore src/card/land/batch.rs 로 되돌렸고 git status --short 로 트리를 확인했어요.

위험 경로 실측이에요. release CLI 시험이 임시 HOME 의 원장과 임시 세션 원장에서 실제 `card release --by leader` 명령을 돌려요: launcher 이름(leader-moai-adk)의 항목 아래에서 죽은 임대의 예약이 released 로 끝나고 카드가 ready 로 돌아가며, 다른 세션의 호출은 not_leader 로 거절되고 원장은 한 줄도 안 바뀌어요. 실제 HOME·실제 원장·실제 세션 원장은 만지지 않았어요.

설계와 다른 점과 남은 것이에요.

- 범위 밖 문서 세 곳이 옛 표현을 유지해요: src/ops/card.rs 의 release 문서 주석("the live registered `leader` entry"), 그리고 등록 안내(--name leader 를 이름하는 lane_run·loop.md·세 시험) — 등록을 이름으로 하는 것은 여전히 유효한 길이라 지금은 유효하고, 각 소유 카드가 고칠 것.
- tests/card/card_leader_release_cli.rs 는 C-700 의 예약과 겹친다고 원장이 기록했어요(overlaps, 파일 잠금 없음) — 랜딩 순서는 리더가 ①규칙으로 조율해요.
- Windows 는 이 세션에서 not_run 이에요.

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met

## Interview

- Q1: release의 leader 게이트 이름 문제를 어떻게 다룰까요? → A: 권한 판정 코드(src/card/land 바닥)라 SPEC 초안부터. 2026-12-03 리더 배차(C-687).
- Q2: 설계 방향은? → A: 리더 게이트에서 이름 동등 조건을 빼고 모드·임대·session 비교만 남기고, 거절 문구의 `--name leader` 안내를 빼며, 두 이름의 단위 시험과 release CLI 시험을 넣어요. 2026-12-03 리더 배차 지시(both names 테스트, tip 241ec56f2c, C-706·C-676 감사 우선)에 따른 초안이에요.
