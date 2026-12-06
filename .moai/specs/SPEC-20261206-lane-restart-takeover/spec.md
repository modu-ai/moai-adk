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
