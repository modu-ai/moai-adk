---
id: SPEC-20261206-lane-restart-takeover
title: "재시작한 레인이 자기 카드를 이어받고, 종료가 증명된 보유자의 작업은 그 자리에서 넘겨요"
status: approved
revision: 1
created: 2026-12-06
approval: {by: user, at: 2026-12-06, basis: "리더 USER-DECISION 노트 13091(AskUserQuestion, 09:54 KST): 기본값대로 승인, Q1~Q5 A. 옮겨 적기는 노트 13094(09:56 KST, 작성 레인이 옮겨 적기). 작성 레인이 digest를 다시 읽어 같은지 확인", digest: "sha256:9d514447c3a9c5cc67dfb6fc6c6b893bbb4901028d648719d75dbeefec042bf5"}
---

# 재시작한 레인이 자기 카드를 이어받고, 종료가 증명된 보유자의 작업은 그 자리에서 넘겨요

## Intent

레인을 다시 띄우면 예전 등록 항목이 덮어써지고, 워크트리 기록이 어긋나고, 같은 이름의 새 런처가 예전 보유자로 읽혀서 카드가 임대 끝까지 묶여요. 가드는 약하게 하지 않고, 이미 있는 증거를 정확하게 읽고 없던 증거를 예약에 남겨요.

## Docs

재시작한 레인은 자기 카드 워크트리에서 `session-register --continue` 와 `card adopt` 를 먼저 실행해요. 리더는 보유자 프로세스가 끝난 것이 확인되면 임대 끝을 기다리지 않고 `card release --by leader` 로 풀 수 있고, 남은 커밋과 커밋 안 된 변경은 같은 워크트리에서 다음 보유자가 이어받아요.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 열린 선택은 `## Decisions` 와 카드의 결정 노트에 있어요.

## Non-goals

- 증거가 하나도 남지 않은 예전 예약을 푸는 길
- 등록이 없는 살아 있는 세션의 이름을 피하는 것
- 원장 스키마 변경, `card adopt` 의 증거 변경, `card reclaim` 의 동작 변경

## Risks

- 호스트의 세션 기록(`<설정 폴더>/sessions/*.json` 의 `sessionId`, `pid`, `procStart`)은 2026-12-06 에 파일 필드 이름을 읽어 본 관찰이에요. 공식 문서로 확인하지 않았어요. 형식이 바뀌면 증거를 못 읽고 지금처럼 거절해요.
- 설정 폴더가 둘 이상이면 다른 폴더의 기록은 안 보여요. 그래서 "목록에 없음"은 증거로 쓰지 않고, 적어 둔 프로세스가 끝났는지로만 판단해요.
- 예전 대화를 다른 설정 폴더에서 `--resume` 하면, 원래 프로세스가 끝난 것으로 읽힐 수 있어요. 워크트리 안의 프로세스 검사는 그대로 남아요.
- Windows 처럼 프로세스 시작 시각을 비교할 수 없는 곳은 지금 규칙 그대로예요.
- 이 수정이 설치되기 전에 잡은 예약은 holder 가 갱신하기 전까지 적어 둔 프로세스가 없어요. 이미 죽은 보유자의 예약에는 이 길이 생기지 않아요.
- `card repair` 로 고정된 워크트리를 바꿀 수 있는지 RUN 에서 먼저 확인해요.

## Requirements

- REQ-1: When a registration without `--continue` would remove from the registry the id of another host session that holds a `held` reservation whose recorded worktree exists, the `session-register` command shall refuse it with a message that names `--continue` and each such worktree and leave the registry unchanged.
- REQ-2 (REQ-1): IF the ledger exists and cannot be read while a registration would remove another session id, THEN the `session-register` command shall refuse it and leave the registry unchanged.
- REQ-3: When `session-register` continues or renews an entry from a git worktree recorded by a `held` reservation of the entry's session or of a listed previous session, the `session-register` command shall accept that worktree as the lane's own and record it as the entry's `worktree`.
- REQ-4 (REQ-3): IF the running worktree is neither the entry's `worktree` nor recorded by such a reservation, or the ledger cannot be read, THEN the `session-register` command shall decide from the entry's `worktree` alone as it does today.
- REQ-5: When a session takes, adopts, reclaims or renews a card, the card command shall record in that ledger event the pid and process start of the host process whose session record names the caller's session id. · failure: none — 기록을 못 읽으면 비워 두고, 비어 있으면 REQ-6 의 길이 열리지 않아요
- REQ-6: When the recorded host process of a holder no longer runs and no readable host session record names the holder session with a running process, the leader's early release shall treat the holder as exited without relying on the registry entry or the `.live` name lock.
- REQ-7 (REQ-6): IF the recorded process still runs, or its record is missing or not comparable, or a registry entry of the holder has a running lease, THEN `card release --by leader` shall use today's proofs and refuse with `lease_live` whenever they do not all pass.
- REQ-8: When the leader releases a `held` reservation with a running lease whose holder passes every early proof except that the recorded worktree on the reserved branch holds uncommitted changes or unpushed commits, the ledger shall release it without changing any file and mark that worktree and branch as handed over.
- REQ-9 (REQ-8): IF any other proof is missing or unreadable, or the recorded worktree is not on the reserved branch, THEN `card release --by leader` shall refuse with `lease_live` and write nothing.
- REQ-10 (REQ-8): IF the next reservation of a handed-over card names another worktree or branch while the handed-over folder exists, THEN the ledger shall refuse it with a message that names the pinned worktree and branch and write nothing.
- REQ-11: When the launcher picks a random lane name, the launcher shall skip every name whose registry entry lists as its session or a previous session the holder of a `held` reservation.
- REQ-12 (REQ-11): IF the ledger or the registry cannot be read, THEN the launcher shall pick as it does today and print one line that names what it could not read.

## Decisions

- D-1: 보유자가 끝난 것이 증명되면, 커밋과 커밋 안 된 변경을 모두 같은 워크트리와 브랜치에서 다음 보유자에게 넘겨요. 파일은 지우지도 옮기지도 않아요. 다른 선택: 커밋만 넘기기, 지금 규칙 유지.
- D-2: 보유자 종료는 예약에 적어 둔 호스트 프로세스(pid 와 시작 시각)로 판단해요. 등록 항목이 덮어써졌거나 없어도 읽을 수 있어요. 다른 선택: 런처마다 새 난수 id, 이름 잠금 그대로.
- D-3: 재시작한 레인은 자기가 잡은 카드의 워크트리 어느 곳에서든 이어받아요. 다른 선택: 항목에 적힌 한 곳에서만.
- D-4: 적어 둔 프로세스도 등록 항목도 없는 예전 예약은 풀지 않고 임대 끝을 기다려요. 다른 선택: "호스트 세션 목록에 없음"을 증거로 인정(추측이라 권하지 않음).
- D-5: 등록 없이 살아 있는 세션의 이름을 피하는 일은 조사 뒤 별도 카드로 해요. 다른 선택: 이 SPEC 에 넣기.

## Acceptance

- AC-1 (REQ-1, REQ-2): 워크트리가 남은 `held` 예약을 가진 이름에 일반 등록하면 `--continue` 와 워크트리를 알려 주며 거절하고 항목 파일이 바이트 그대로예요. 원장을 못 읽어도 거절하고, 예약이 없으면 지금처럼 등록돼요 · verify: `cargo nextest run --locked --offline --test session_registry_cli keep_evidence_`
- AC-2 (REQ-3, REQ-4): 재시작한 같은 이름 세션이 예약 워크트리에서 `--continue` 와 `card adopt` 를 통과하고, 상관없는 폴더는 지금처럼 거절해요. `work.md` 는 재시작한 레인에게 `--continue` 를 먼저 하라고 적어요 · verify: `cargo nextest run --locked --offline --test card --test lane_team_names restart_takeover_`
- AC-3 (REQ-5, REQ-6, REQ-7): 적어 둔 프로세스가 끝난 보유자는 등록 항목이 없거나 같은 이름의 새 런처가 있어도 풀려요. 프로세스가 살아 있거나, 같은 세션 id 가 살아 있는 기록에 있거나, 적어 둔 것이 없으면 거절해요. 워크트리 안에 프로세스가 있으면 계속 거절해요 · verify: `cargo nextest run --locked --offline --test card holder_process_`
- AC-4 (REQ-8, REQ-9, REQ-10): 커밋과 커밋 안 된 변경이 남은 워크트리를 풀어도 파일, HEAD, stash 목록이 그대로이고, 다른 증거가 하나라도 없으면 `lease_live` 예요. 다음 `card take` 는 그 워크트리와 브랜치로만 되고, `card reclaim` 은 지금과 같아요 · verify: `cargo nextest run --locked --offline --test card handover_pin_`
- AC-5 (REQ-11, REQ-12): 하나만 빼고 모든 이름이 보유자 이름인 임시 프로젝트에서 `moai cc -a --dry-run` 이 남은 이름을 고르고, 원장을 못 읽으면 한 줄 알리고 지금처럼 골라요 · verify: `cargo nextest run --locked --offline --test launcher_machine_names_cli holder_name_`

## Scope

- write: `.moai/specs/SPEC-20261206-lane-restart-takeover/`
- write: `src/lane_registry.rs`
- write: `src/ops/session_register.rs`
- write: `src/host_wake.rs`
- write: `src/ledger/adopt.rs`
- write: `src/ledger/reservation.rs`
- write: `src/card/early_reclaim.rs`
- write: `src/card/dispatch.rs`
- write: `src/session/machine_names.rs`
- write: `src/main.rs`
- write: `skills/moai/workflows/work.md`
- write: `skills/moai/workflows/leader.md`
- write: `tests/session_registry_cli.rs`
- write: `tests/lane_team_names.rs`
- write: `tests/launcher_machine_names_cli.rs`
- write: `tests/card/card_adopt_cli.rs`
- write: `tests/card/card_leader_release_cli.rs`
- line-lease: `skills/moai/references/source-manifest.json`
- line-lease: `src/ops/card.rs`
- forbidden: `src/ledger/schema.rs`

## Plan

이 SPEC 은 다음 SPEC 의 문장을 바꿔요: `SPEC-20261123-lane-continues-card` REQ-1~3 (이어받기는 여전히 명시적 명령), `SPEC-20261120-launcher-liveness` REQ-2, `SPEC-20261125-card-take-records-worktree` REQ-9·REQ-11, `SPEC-20261124-reclaim-keeps-worktree` REQ-5 (`card reclaim` 에는 그대로, 리더 해제에서만 REQ-8 이 바꿔요), `SPEC-20261120-reclaim-dead-holder` REQ-3, `SPEC-20261127-launcher-session-names` 의 무작위 이름 고르기.

1. 등록: 실패하는 테스트 → 증거를 지우는 등록 거절(REQ-1~2) → 카드 워크트리 인정(REQ-3~4) → `work.md` 의 등록 문단에 재시작 절차 추가.
2. 프로세스 증거: 호스트 세션 기록 읽기 → 예약 이벤트에 적기 → 조기 해제에서 읽기(REQ-5~7).
3. 인수 해제: 커밋·미커밋 넘기기와 고정(REQ-8~10), 리더 문서 한 줄. `leader.md` 는 크기 상한까지 224바이트가 남아요.
4. 이름 고르기(REQ-11~12).
5. 위험 경로: 임시 프로젝트에서 재시작 시나리오를 고치기 전과 후에 실행해 READY 에 실어요. 새 가드 테스트마다 `guard-mutant:` 한 줄, `moai check affected --card` 는 `--max 2` 슬롯 규칙을 따라요.
6. 랜딩 뒤 리더가 새 빌드를 설치하고 스킬 사본을 맞춰야 동작해요.

## Result

- 변경: 머리 `822ee20c9cbd10a30e98fa445a66089814d0e48c`, 기준 `f3b5a1ac8ebbebcc72fab66aafd87f504b7895b1`. 커밋 순서는 `714ba76e9f` 등록(REQ-1~4), `c8e2cc7c72` 호스트 프로세스 증거(REQ-5~7), `7c75166415` 넘김과 고정(REQ-8~10), `822ee20c9c` 이름 고르기(REQ-11~12)예요.
- AC-1: met — `cargo nextest run --locked --offline --test session_registry_cli keep_evidence_` 6개 중 6개 통과
- AC-2: met — `cargo nextest run --locked --offline --test card --test lane_team_names restart_takeover_` 6개 중 6개 통과
- AC-3: met — `cargo nextest run --locked --offline --test card holder_process_` 10개 중 10개 통과
- AC-4: met — `cargo nextest run --locked --offline --test card handover_pin_` 8개 중 8개 통과
- AC-5: met — `cargo nextest run --locked --offline --test launcher_machine_names_cli holder_name_` 4개 중 4개 통과
- 영수증: 위 범위에 `moai check affected --card --max 2` 를 돌려 `result=PASS`, selection=card, targets=356, 테스트 7334개 실행에 7334개 통과(느린 것 2개), 5개 건너뜀이에요. diff_check, fmt, ops_rustfmt, ledger, clippy, windows_clippy, test 가 모두 exit 0 이고, 로그 폴더는 `target/check-affected-822ee20c9cbd/` 예요. 위 AC 테스트는 영수증 안에서도 다시 실행됐어요.
- 가드 뮤턴트: 등록 12개, 프로세스 증거 6개, 넘김과 고정 4개, 이름 고르기 3개예요. 모두 해당 테스트가 실패했고(exit 100), 처음에 살아남은 하나(exit 0)는 케이스를 추가해 고쳤어요.
- SPEC이 정하지 않아 고른 것 (1): REQ-8 의 넘김은 보유자의 적어 둔 호스트 프로세스가 끝난 것이 증명될 때만 적용돼요. 런처 잠금으로 푸는 길은 커밋 안 된 변경이나 푸시 안 된 커밋이 있으면 계속 거절해요.
- SPEC이 정하지 않아 고른 것 (2): 워크트리도 브랜치도 대지 않은 `card take` 는 고정된 짝을 써요.
- SPEC이 정하지 않아 고른 것 (3): 다음 보유자가 정상적으로 해제하면 고정은 사라져요.
- SPEC이 정하지 않아 고른 것 (4): 런처 후보 이름이 모두 보유자 이름이면 거절하고 `--name` 을 요청해요.
- SPEC이 정하지 않아 고른 것 (5): 이름 항목이 없는 `--continue` 는 일반 등록으로 보고 REQ-1 로 판단해요.
- SPEC이 정하지 않아 고른 것 (6): HOME 이 없거나 프로필에 프로젝트 id 가 없으면 원장을 못 읽는 것으로 봐요(REQ-2).
- SPEC이 정하지 않아 고른 것 (7): 같은 세션이 일반 재등록을 하면 `previous_sessions` 를 유지해요.
- SPEC이 정하지 않아 고른 것 (8): 기록된 프로세스는 `host_process` 키가 있는 가장 새 보유자 이벤트예요. 그래서 빈 갱신이 오래된 기록을 무효로 해요.
- 남은 틈: `card repair` 는 다음 `card take` 전에는 고정된 워크트리를 바꿀 수 없지만, 고정된 take 뒤에는 새 보유자가 repair 로 고정된 짝에서 벗어날 수 있어요(바꾸지 않았어요).
- 남은 틈: Windows 와 Linux 는 돌리지 않았어요. unix 가 아닌 곳의 프로세스 조회는 알 수 없음으로 답하고 지금의 증거 규칙으로 돌아가요.
- 남은 틈: 이 변경 전에 잡은 예약은 적어 둔 프로세스가 없어서 임대 끝까지 기다려요(D-4).
- 남은 틈: 랜딩 뒤 리더가 설치된 `moai` 와 스킬 사본을 새로 빌드해 맞춰야 이 변경이 동작해요.
- 과정 기록: 구현 에이전트 하나가 `python3 --version` 을 한 번 실행했고(스크립트는 아님), 다른 하나가 테스트가 남긴 sleep 을 지우려고 `pkill -f "sleep 30"` 을 한 번 실행했어요. 둘 다 프로젝트 규칙에 어긋나서 기록하고 되풀이하지 않아요.
