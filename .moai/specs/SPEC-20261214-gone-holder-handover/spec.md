---
id: SPEC-20261214-gone-holder-handover
title: "사라진 보유자의 카드는 리더가 근거를 남기고 풀고, 이어 뜬 레인은 자기 카드를 이어받아요"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "리더 USER-DECISION 노트 15182(10:48 KST)의 사용자 선택 '그대로 승인 (권장)'. 작성 레인이 옮겨 적었고, 결정 로그 2026-12-14 10:48 KST 줄과 head b59c588aad 의 approval_digest 가 같음을 확인", digest: "sha256:fc2acfd0855fe23e86e249ab88cfdeb0093f2c6a20aa370e3bb6cf469fabc5df"}
---

# 사라진 보유자의 카드는 리더가 근거를 남기고 풀고, 이어 뜬 레인은 자기 카드를 이어받아요

## Intent

세션 등록도 호스트 프로세스 기록도 없는 보유자가 사라지면 카드가 임대 끝까지 묶여요(GitHub #3250). 재개한 레인은 세션 id 가 바뀌면 자기 카드를 이어받지 못해요. 새 명령이나 플래그 없이 기존 증거를 넓혀 두 경우를 풀고, 증거가 하나라도 없으면 지금처럼 거절해요.

## Docs

리더는 사라진 보유자의 카드를 `card release --by leader --reason` 으로 풀어요. 재개한 레인은 카드 워크트리에서 `card adopt` 로 이어받아요.

## Interview

- none: 배차와 카드 본문이 범위를 정했고, 열린 선택은 `## Decisions` 에 기본값과 함께 있어요.

## Non-goals

- 새 명령, 새 플래그, 장부 스키마 변경
- `card reclaim`, `card rescue`, `card stats --ended-holders`, `session-register` 의 동작 변경
- 보유자의 설정 폴더 기록, 부모 프로세스 추적, 대화 기록 읽기
- 처음 세션 id 만 남은 낡은 등록 항목의 수정
- `workflows/leader.md` 수정

## Risks

- 호스트 세션 기록(`<설정 폴더>/sessions/<pid>.json`)은 관찰한 형식이고 공식 문서로 확인하지 않았어요. 형식이 바뀌면 거절해요.
- 부재 증거의 남는 오판: 등록한 적 없는 살아 있는 보유자가 다른 설정 폴더를 쓰거나 세션 id 가 바뀌었고, 워크트리 밖에 있으며, 모두 커밋한 경우예요. 파일은 지워지지 않고 옛 보유자의 다음 `card check` 가 거절돼요. 리더의 해제는 지금처럼 사용자에게 먼저 물어요.
- `ps` 는 인자를 한 줄로 이어 보여 줘요. 첫 입력 문장에 `--resume <보유자 id>` 가 들어 있으면 일치해요. 예약 워크트리 안에서 실행해야 하고 보유자가 실행 중이 아니어야 해요.
- `/clear` 뒤에 같은 pid 가 유지되는지, Linux 의 `procStart` 형식이 `ps -o lstart=` 와 같은지는 확인하지 못했어요. 다르면 거절해요.
- 적힌 프로세스가 없는 보유자의 커밋 안 된 변경은 `card rescue` 로도 옮길 수 없어 임대 끝을 기다려요.

## Requirements

- REQ-1: When 리더가 임대가 살아 있는 `held` 예약을 `--by leader` 로 풀려 하고, 보유자에게 적힌 호스트 프로세스가 없고, 부재 증거와 워크트리 검사가 모두 성립하면, `card release` 명령 shall 예약을 풀고 `early_proof.liveness` 를 `host-session-absent` 로 남겨요.
- REQ-2: While 보유자를 부재로 판단하는 동안, 부재 증거 shall 호스트 세션 id 모양의 보유자 id, 실행 중인 리더 자신의 호스트 기록, 보유자를 가리키는 실행 중이거나 비교할 수 없는 기록이 없음, 보유자를 `session` 으로 적은 항목과 임대가 살아 있으면서 `previous_sessions` 에 적은 항목이 없음을 모두 요구해요.
- REQ-3: While 보유자를 부재로 판단하는 동안, 워크트리 검사 shall 커밋 안 된 변경, 예약 브랜치의 stash, 초안일 수 있는 ignored 항목, 워크트리 안의 프로세스 중 하나라도 있으면 통과시키지 않아요.
- REQ-4 (REQ-1): IF 부재 증거나 워크트리 검사가 하나라도 없거나 읽을 수 없으면, THEN `card release --by leader` shall `lease_live` 로 거절하고 빠진 증거를 알려 주며 장부와 워크트리에 아무것도 쓰지 않아요.
- REQ-5: The 부재 증거 shall `card release --by leader` 에서만 쓰여요.
- REQ-6: When 호출 세션의 등록 항목이 보유자를 `previous_sessions` 에 적었고 예약 워크트리가 실행 중 워크트리와 같으면, `card adopt` 명령 shall 항목의 `worktree` 가 다른 값이어도 이어받게 해요.
- REQ-7: When 등록 항목 증거가 성립하지 않고, 호출자의 호스트 프로세스가 보유자에게 적힌 프로세스(pid 와 시작 시각)이거나 그 명령줄이 `--resume` 으로 보유자 id 를 이으면, `card adopt` 명령 shall 호출자를 같은 레인으로 인정해요.
- REQ-8: While REQ-7 의 증거로 판단하는 동안, `card adopt` 명령 shall 보유자를 가리키는 실행 중 기록이 없고, 보유자를 `session` 으로 적은 항목이 없고, 예약 워크트리가 실행 중 워크트리와 같기를 요구해요.
- REQ-9 (REQ-6, REQ-7): IF 증거가 하나라도 없거나 읽을 수 없으면(명령줄 조회가 제한 시간 안에 끝나지 않는 경우 포함), THEN `card adopt` 명령 shall `not_same_lane`, `holder_registered`, `other_worktree` 중 해당 코드로 거절하고 아무것도 쓰지 않아요.
- REQ-10: When `card adopt` 가 성공하면, 장부 shall `card.adopt` 이벤트의 `proof` 에 어느 증거였는지 남겨요. · failure: none — 값은 이미 판정한 증거에서 나와요
- REQ-11: The 레인 재시작 안내(`skills/moai/workflows/agent.md`) shall `--continue` 가 거절돼도 각 카드 워크트리에서 `card adopt` 를 실행하라고 적어요.
- REQ-12: The `card release` 와 `card adopt` 의 도움말 shall 새 증거를 적어요.

## Decisions

- D-1: 적힌 프로세스가 없는 보유자는 REQ-2 와 REQ-3 이 모두 성립하면 리더가 풀어요. `SPEC-20261206-lane-restart-takeover` D-4 를 이 경우에 한해 바꿔요. 다른 선택: D-4 유지(긍정 증거가 없으면 임대 끝까지 대기).
- D-2: 같은 레인의 증거는 같은 호스트 프로세스이거나 `--resume <보유자 id>` 로 이어 뜬 프로세스예요. 다른 선택: 보유자 프로세스 종료와 워크트리 일치만으로 인정(그 워크트리의 어느 세션이든 이어받아요), 코드 변경 없이 리더 해제 뒤 다시 `take`(review 상태를 잃어요).
- D-3: `previous_sessions` 증거가 있으면 등록 항목의 워크트리가 달라도 이어받아요. 워크트리를 적지 않은 항목은 계속 거절해요. 다른 선택: 지금 규칙 유지.
- D-4: 부재 증거로 푸는 길은 커밋 안 된 변경을 넘기지 않아요. 푸시하지 않은 커밋은 워크트리에 남아요. 다른 선택: 종료가 증명된 프로세스처럼 변경도 넘기기.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 적힌 프로세스가 없는 보유자의 active 카드와 review 카드가 임대 안에 풀려 `ready` 가 되고, 이벤트에 `host-session-absent` 와 사유가 남고, 워크트리의 파일, HEAD, stash 가 그대로예요 · verify: `cargo nextest run --locked --offline --test card gone_holder_released_`
- AC-2 (REQ-2, REQ-3, REQ-4): 리더 기록 없음, 보유자를 가리키는 기록, 등록 항목, 커밋 안 된 변경, 워크트리 안 프로세스, 실행 중인 적힌 프로세스, 세션 id 모양이 아닌 보유자가 각각 거절되고 장부 덤프가 같아요 · verify: `cargo nextest run --locked --offline --test card gone_holder_refused_`
- AC-3 (REQ-5): 부재 증거가 모두 성립해도 `card reclaim` 은 거절해요 · verify: `cargo nextest run --locked --offline --test card gone_holder_only_release_`
- AC-4 (REQ-6): 항목의 워크트리만 다른 재시작 레인이 이어받아요 · verify: `cargo nextest run --locked --offline --test card resumed_lane_entry_`
- AC-5 (REQ-7, REQ-8, REQ-10): 항목이 다른 id 와 다른 워크트리를 적은 재개(`--resume` 인자)와 같은 프로세스의 id 교체가 이어받고 이벤트에 `proof` 가 남아요 · verify: `cargo nextest run --locked --offline --test card resumed_lane_adopts_`
- AC-6 (REQ-8, REQ-9): 다른 id 를 잇는 프로세스, 실행 중인 보유자 기록, 보유자를 적은 항목, 다른 워크트리가 각각 거절되고 장부 덤프가 같아요 · verify: `cargo nextest run --locked --offline --test card resumed_lane_refused_`
- AC-7 (REQ-11, REQ-12): 안내 문장과 두 도움말에 새 경로가 있어요 · verify: `cargo nextest run --locked --offline --test card resumed_lane_text_`
- AC-8 (REQ-4, REQ-9): 기존 해제, 이어받기, 회수, rescue 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test card card_leader_release_cli:: card_adopt_cli:: card_reclaim_early_cli:: card_rescue_cli::`
- AC-9 (REQ-11): 고정된 재시작 문장과 순서가 그대로예요 · verify: `cargo nextest run --locked --offline --test lane_team_names restart_takeover_`

## Scope

- write: `.moai/specs/SPEC-20261214-gone-holder-handover/`
- write: `src/card/early_reclaim.rs`
- write: `src/card/adopt.rs`
- write: `src/ledger/adopt.rs`
- write: `tests/card/card_leader_release_cli.rs`
- write: `tests/card/card_adopt_cli.rs`
- write: `skills/moai/workflows/agent.md`
- line-lease: `src/ops/card.rs`
- line-lease: `skills/moai/references/source-manifest.json`
- read-only: `src/host_wake.rs`
- read-only: `src/lane_registry.rs`
- read-only: `src/ledger/reservation.rs`
- forbidden: `src/card/dispatch.rs`
- forbidden: `src/card/rescue.rs`
- forbidden: `src/card/ended_holders.rs`
- forbidden: `src/ops/session_register.rs`
- forbidden: `skills/moai/workflows/leader.md`

## Plan

1. 거절과 통과 테스트를 먼저 써요.
2. 리더 해제의 부재 증거를 넣어요.
3. `card adopt` 의 같은 레인 증거를 넓혀요.
4. 안내와 도움말을 고쳐요.
5. 위험 경로 실행과 가드 뮤턴트를 READY 에 남겨요.

## Result

코드 커밋은 `dfe2a25b20`(부재 증거로 리더 해제)과 `a4273d49a1`(호스트 프로세스나 `--resume` 으로 `card adopt`, 더 엄격한 부재 증거, `agent.md` 문장, CLI 도움말)이에요. 아래 테스트는 `a4273d49a1` 내용의 최종 트리에서 heavy slot 안에서 `--locked --offline` 로 돌렸고 모두 exit 0 이에요.

- AC-1: met — `gone_holder_` 14 passed (AC-1..3 을 함께 실행)
- AC-2: met — 같은 `gone_holder_` 실행
- AC-3: met — 같은 `gone_holder_` 실행
- AC-4: met — 1 passed
- AC-5: met — 2 passed
- AC-6: met — 7 passed
- AC-7: met — 3 passed
- AC-8: met — 네 모듈 119 passed
- AC-9: met — 1 passed

- 그 밖의 검사: `cargo fmt --all` 변경 없음, `cargo clippy --all-targets -D warnings` 통과. 새 가드 테스트는 가드를 빼면 모두 실패(exit 100)했어요. adopt 와 안내·도움말 부분은 구현 전 실패 실행이 없어 가드 뮤턴트로 대신해요.
- not_run: `--lib early_reclaim`, `--lib ledger::adopt`, 스킬 구조·스캔 테스트, source-manifest 와 도움말 골든 테스트, `moai check affected`, Linux, Windows. GitHub 카드 체크는 이 글 뒤에 돌고 결과는 READY 노트에 남겨요.
- 관찰하지 못한 것: `/clear` 뒤 같은 pid 유지, Linux 의 프로세스 시작 시각 형식.
- SPEC 문장보다 더 정한 것: 등록 항목이 없는 재개 세션은 레인 이름으로 세션 id 를 남겨요. 호스트 세션 폴더의 `*.json` 하나라도 읽을 수 없으면 부재 해제와 프로세스 증거가 모두 거절돼요. 장부의 빈 최신 기록 뒤에 옛 `host_process` 기록이 있어도 부재 해제는 거절해요.
- 2026-12-14 이 머신에서 본 것: 재개한 레인의 호스트 세션 기록은 새 세션 id 를 담고 명령줄은 옛 id 를 이어요(기록 `ec0d5639`, `--resume 64390af8`). 그래서 12-14 재현은 `--resume` 증거가 맡아요.
- 남은 일: 설치된 moai 를 다시 빌드해야 적용돼요. 세션 `64390af8` 이 가진 review 카드 여섯 장은 그때까지 그대로예요.
- 알려진 빈틈(파일이 범위 밖이라 고치지 않음): 커밋 안 된 변경 때문에 부재 해제가 거절되면 안내가 여전히 `card rescue` 를 권하는데, rescue 는 임대가 살아 있는 이런 보유자를 거절해요. 또 `--resume <보유자>` 를 담은 프롬프트 인자는 `ps` 출력에서 옵션과 구별할 수 없어요.
