---
id: SPEC-20261208-leader-lease-renew-same-session
title: "리더 임대가 조용히 끝나도 같은 세션이 land-batch를 계속하고 자기 이름을 다시 등록할 수 있어요"
status: approved
revision: 1
created: 2026-12-08
branch: card/leader-lease-renew-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 note:739:13517과 결정 로그 72(2026-12-08 03:19 KST): 사용자가 Q1(land-batch만)·Q2(사전 점검도 갱신)의 답을 반영한 본문에 '승인'을 골랐어요. 승인 digest는 리더가 head c5d7d8b226의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:c0607a4ed07d8e305cd62446ff91e1ae3a66de5111ab816fb0ea624f29c5dd5d"}
---

# 리더 임대가 조용히 끝나도 같은 세션이 land-batch를 계속하고 자기 이름을 다시 등록할 수 있어요

## Intent

리더 창의 등록 임대는 조용히 끝나요(세션은 계속 일하고 `card land`와 `card assign`도 계속 돼요). 리더가 2026-12-04 한 번, 2026-12-08 한 번, 같은 원인으로 멈췄어요.

1. `moai card land-batch`가 "no live leader entry in mode `leader` for this session is registered"로 거절됐어요. 거절문이 알려 준 `moai session-register . --mode leader`는 `--name`이 없어서 다시 실패했어요.
2. 같은 세션이 `moai session-register <project> --name leader-moai-adk --mode leader`로 자기 이름을 갱신하려 했더니 "name `leader-moai-adk` is in use by another instance until 2026-12-07T17:37:42Z"로 거절됐어요. 임대가 끝난 뒤에야 등록됐어요(리더 기록, 카드 노트 13513).

이전 시도(SPEC-20261205-leader-lease-renew, head f08e012f12)는 갱신을 모든 리더 게이트가 쓰는 공용 함수 `leader_reason`에 넣었어요. 그래서 `land-sync`와 `card release --by leader`도 끝난 임대를 되살려서 "끝난 임대는 아무도 확인하지 않아요" 테스트 둘이 깨졌고(`card_land_sync_cli::ac2_…`, `card_leader_release_cli::ac9_…`) 묶음 체크가 떨어졌어요(카드 노트 13155, 13164). 이 SPEC은 갱신을 `land-batch` 한 곳에만 두고, 거절문을 동작하는 명령으로 고치고, 같은 세션의 이름 갱신을 막지 않게 해요. 읽는 사람은 `land-batch`를 돌리는 리더와 이 변경을 리뷰하는 세션이에요.

## Docs

- `moai card land-batch`는 호출한 세션 자신의 리더 항목이 끝난 임대여도 그 항목의 임대를 다시 늘리고 계속해요. `--preflight`도 같은 게이트를 지나서 같은 갱신이 일어나요(레지스트리 항목의 임대만 움직이고 카드와 브랜치는 그대로예요).
- 리더 게이트의 "항목 없음" 거절문은 `moai session-register . --name leader-<프로젝트 이름> --mode leader`를 알려 줘요(끝난 항목이 있으면 그 항목의 이름으로 알려 주는 지금의 문구는 그대로예요).
- `moai session-register`는 같은 이름의 살아 있는 항목이 같은 세션의 것이면 `--instance` 없이도 그 항목을 갱신해요. 다른 세션의 항목이면 지금처럼 거절해요.
- 읽은 자료: 카드 본문과 노트 13155, 13164, 13177, 13513, `src/card/land/batch.rs`(`leader_reason`, `confirm_leader`, `land_batch`), `src/lane_registry.rs`(`register_with`), `src/card/land/sync.rs:416`, `src/card/dispatch.rs:731`, `src/check_affected.rs:3868`, 이전 head f08e012f12의 SPEC과 구현.

## Non-goals

- `land-sync`, `card release --by leader`, `check affected`의 리더 게이트는 끝난 임대를 되살리지 않고 지금처럼 거절해요. 테스트 둘이 이미 그렇게 고정하고 있어요. 카드 본문 할 일 1의 "리더 명령을 쓸 때마다 갱신"은 이 SPEC에서 `land-batch`로 좁혀요(이전 SPEC의 Interview Q2와 같은 결정이에요).
- 끝나기 전에 상태줄이나 명령 출력으로 알리는 방법은 이 SPEC 밖이에요.
- 다른 이름의 살아 있는 리더 항목이 있을 때의 거절, 한 번에 하나의 조율 창 규칙, 항목 파일의 스키마와 이벤트는 그대로예요.
- 다른 세션 id의 항목을 가로채는 일(`--continue`의 증명 규칙)은 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card land-batch` runs and the calling session owns a leader entry whose lease has ended, the command shall renew that entry's lease to the default lease under the registry write lock before it judges the gate.
- REQ-2 (REQ-1): IF a live leader entry of another name exists, THEN the command shall refuse naming that entry, with the ended entry left as it is.
- REQ-3: When a session that owns no leader entry meets the leader gate, the refusal shall name `moai session-register . --name leader-<project name> --mode leader`. · failure: none — the printed command is the way out.
- REQ-4: When `card land-sync`, `card release --by leader` or `check affected` meets a leader entry whose lease has ended, the command shall refuse as it does today and renew nothing. · failure: none — the refusal is today's behavior.
- REQ-5: When `session-register` gets a name whose live entry names the calling host session and the call gives no `--instance`, the registration shall renew that entry. · failure: none — the entry is the caller's own.
- REQ-6 (REQ-5): IF the live entry of the name names another host session, THEN `session-register` shall refuse with the message it gives today.

## Acceptance

- AC-1 (REQ-1, REQ-2): 끝난 임대의 자기 리더 항목이 `land-batch` 게이트에서 갱신돼 임대가 옛 값 너머로 가고, 다른 이름의 살아 있는 리더 항목이 있으면 갱신 없이 그 이름을 대며 거절돼요 · verify: `cargo nextest run --locked --offline --test leader_lease_renew_cli`
- AC-2 (REQ-3): 항목 없는 세션의 거절문이 이름한 등록 명령이 그대로 실행돼 등록에 성공해요 · verify: `cargo nextest run --locked --offline --test leader_lease_renew_cli`
- AC-3 (REQ-4): 끝난 임대의 항목으로 `land-sync`와 `card release --by leader`는 거절돼요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_sync_cli) | test(card_leader_release_cli)'`
- AC-4 (REQ-5, REQ-6): 살아 있는 자기 항목의 이름을 `--instance` 없이 다시 등록하면 갱신돼 새 임대를 받고, 다른 세션의 살아 있는 항목이면 지금의 거절문이 나와요 · verify: `cargo nextest run --locked --offline --test leader_lease_renew_cli`

## Scope

- write: `.moai/specs/SPEC-20261208-leader-lease-renew-same-session/spec.md`
- write: `src/card/land/batch.rs`, `src/lane_registry.rs`
- write: `tests/leader_lease_renew_cli.rs`, `tests/card/card_land_batch_cli.rs`
- read-only: `src/card/land/sync.rs`, `src/card/dispatch.rs`, `src/check_affected.rs`, `src/leader_round/registration.rs`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`, 항목 파일의 스키마

## Plan

1. 테스트 먼저(기준 시점에서 실패): `tests/leader_lease_renew_cli.rs`에 AC-1, AC-2, AC-4, `tests/card/card_land_batch_cli.rs`의 바뀐 거절문.
2. `src/lane_registry.rs`: 부른 세션의 리더 항목 임대를 잠금 안에서 늘리는 `renew_leader_lease`, `register_with`의 같은 세션 갱신(REQ-5, REQ-6).
3. `src/card/land/batch.rs`: `land_batch`가 `confirm_leader` 앞에서 한 번 갱신을 부르고, 공용 함수 `leader_reason`의 "항목 없음" 거절문을 동작하는 명령으로 바꿔요(REQ-1 ~ REQ-4).
4. 체크: `check affected --card`, READY에 `guard-mutant:` 줄(tier 2).

## Risks

- `--preflight`도 임대를 움직여서 "아무것도 쓰지 않는 사전 점검"이라는 말과 어긋날 수 있어요. 움직이는 것은 레지스트리 항목 하나의 임대뿐이고 카드 장부와 브랜치는 그대로예요. 어긋남이 문제면 사전 점검만 읽기 전용으로 두는 쪽으로 되돌려요(D-3).
- 같은 세션의 갱신은 호스트 세션 id가 증거라서 id가 없는 호출은 지금처럼 거절돼요.
- 이전 구현은 공용 게이트에 갱신을 넣어 다른 게이트 테스트를 깼어요. 이번에는 갱신이 `land_batch` 한 곳에만 있어서 REQ-4를 지켜요.

## Interview

- Q1: 갱신은 `land-batch`에만 두고 `land-sync`, `card release --by leader`, `check affected`는 끝난 임대를 지금처럼 거절하는 것이 맞나요? 카드 본문은 "리더 명령을 쓸 때마다 갱신"이라고 적었어요. → A: (사용자 결정, 2026-12-08 03:14 KST, 결정 로그 71) `land-batch`만이에요. 이전 SPEC의 Interview Q2와 같고, 다른 게이트의 "끝난 임대는 아무도 확인하지 않아요" 테스트가 이 결정을 고정해요.
- Q2: `--preflight`도 임대를 늘려야 하나요? → A: (사용자 결정, 2026-12-08 03:14 KST, 결정 로그 71) 사전 점검도 늘려요(D-3). 움직이는 것은 레지스트리 항목의 임대뿐이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 갱신은 `land_batch` 안에서만 하고 공용 게이트 함수는 읽기만 해요(사용자 결정, 결정 로그 71). | 이전 시도가 공용 함수에 넣어 land-sync와 release 테스트를 깼어요(노트 13164). | `land_batch`의 호출 한 줄을 지워요. |
| D-2 | 같은 세션의 이름 갱신은 호스트 세션 id가 같은 살아 있는 항목에만 열어요. | 리더가 자기 이름을 못 갱신한 일(노트 13513)과 한 번에 하나의 조율 창 규칙을 함께 지켜요. | `register_with`의 같은 세션 분기를 지워요. |
| D-3 | `--preflight`도 갱신해요(사용자 결정, 결정 로그 71). | 사전 점검이 끝난 임대로 거절되면 본 실행이 갱신해서 통과한다는 점과 어긋나요. | 사전 점검에서는 갱신을 건너뛰고 끝난 자기 항목을 통과로 읽어요. |

## Result

구현은 head 2eb9ac80ce에서 리뷰(PASS, tier 2 전체)를 거쳐 NeXT에 랜딩됐어요. 체크 결과는 그 head의 `check affected --card`(selection=card, targets=167)의 단계 7개가 모두 exit 0이에요(로그 폴더 `target/check-affected-2eb9ac80ceac`). 인수 기준별 결과예요.

- AC-1: met · `tests/leader_lease_renew_cli.rs`의 `an_ended_leader_lease_is_renewed_by_the_batch`(임대가 옛 값 너머로 감)와 `a_live_leader_entry_of_another_name_stops_the_renewal`(그 이름을 대며 거절, 끝난 항목은 그대로)이 통과해요. 뮤턴트 하나(다른 이름 거절 조건을 항상 거짓으로)는 exit 101로 죽었어요.
- AC-2: met · `the_refusal_names_a_register_command_that_works_as_printed`가 거절문의 등록 명령을 그대로 실행해 등록에 성공하는 것까지 확인해요.
- AC-3: met · `land-sync`와 `card release --by leader`는 끝난 임대를 계속 거절해요. `tests/card/card_land_sync_cli.rs`의 `ac2_no_entry_no_leader_mode_or_an_ended_lease_confirms_nobody`와 `tests/card/card_leader_release_cli.rs`의 `ac9_a_release_by_anyone_but_the_registered_leader_is_refused`(임대를 -60초로 만든 항목이 `not_leader`로 거절돼요)가 그 거절을 고정하고, 둘 다 같은 체크의 지정 테스트에 들어 있어요.
- AC-4: met · `a_session_renews_the_live_entry_of_its_own_name`(`--instance` 없이 갱신돼 더 긴 임대)과 `another_session_cannot_take_a_live_name`(지금의 거절문, 상대 항목은 그대로)이 통과해요. 뮤턴트 하나(같은 세션 비교를 지움)는 exit 101로 죽었어요.

D-3(`--preflight`도 갱신)은 구현 때 전용 테스트가 없었고, 후속 카드에서 `a_preflight_renews_the_registry_entry_and_changes_no_card_and_no_branch`가 레지스트리 항목 임대만 늘고 ref와 레지스트리 밖 파일은 그대로임을 고정해요.
