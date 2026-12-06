---
id: SPEC-20261207-land-batch-leader-expiry-message
title: "리더 등록 임대가 끝났을 때 land-batch 거절 문장이 끝난 시각과 그대로 칠 수 있는 재등록 명령을 알려요"
status: approved
revision: 1
created: 2026-12-07
approval:
  by: user
  at: 2026-12-07
  basis: "사용자가 리더 세션의 질문 도구에서 직접 고른 답(카드 노트 13293, 결정 로그 12-07 06:4x 줄): \"승인\", D-1 은 SPEC 초안대로 자리표; 리더가 기록 직전에 head 77195c99d5 에서 moai spec show 로 approval_digest 를 읽었고 저도 같은 값을 다시 읽었어요"
  digest: "sha256:dfe14dc33e07c9595155b6980a1cfcd27fde86f9922b5c5f4d70b4ae4a46ff5d"
---

# 리더 등록 임대가 끝났을 때 land-batch 거절 문장이 끝난 시각과 그대로 칠 수 있는 재등록 명령을 알려요

## Intent

리더 창의 등록 임대(기본 4시간)가 끝난 채로 `card land-batch`나 `card land-sync`를 부르면 "no live leader entry in mode `leader` for this session is registered" 로 거절돼요. 그 문장이 알려 주는 명령 `moai session-register . --mode leader` 에는 `--name` 이 없어서, 그대로 치면 `session-register` 가 이름이 없다고 다시 거절해요. 같은 일이 2026-12-07 까지 세 번 있었어요(리더가 이 일을 맡기며 카드 본문에 적은 사실이에요). 이 SPEC 은 거절 문장만 고쳐요: 이 세션의 leader 항목이 만료됐으면 만료됐다는 사실과 끝난 시각, 항목 이름이 들어간 재등록 명령을 말하고, 항목이 없으면 이름 자리표(`--name <name>`)가 있는 명령을 말해요. 거절 조건은 바꾸지 않아요.

## Docs

- `src/card/land/batch.rs` 의 `leader_reason` 이 `land-batch` 와 `land-sync` 가 함께 쓰는 리더 관문이에요. 살아 있는 leader 모드 항목이 없을 때의 문장이 한 곳(`None` 갈래)에 있어요.
- 독자에게 바뀌는 점: 임대가 끝난 리더는 거절 문장의 명령을 그대로 복사해서 쳐도 돼요. 항목이 없는 새 창은 자리표만 바꿔서 쳐요.
- 읽은 사실: NeXT `a627914553` 에서 `src/card/land/batch.rs` 를 읽었어요(2026-12-07 05:30 KST, 읽기 전용). 줄 번호는 구현 전에 다시 읽어요.
- `moai session-register` 는 이름이 필수예요(`--name`). 임대가 끝난 이름은 `--instance` 없이 다시 부르면 새 `instance` 를 받아요(`moai session-register --help`).

예: 이 세션의 항목 `leader-moai-adk` 의 임대가 `1970-01-01T00:01:40Z` 에 끝났으면 거절 문장에 `its entry `leader-moai-adk` expired at 1970-01-01T00:01:40Z; the leader window renews it with `moai session-register . --name leader-moai-adk --mode leader` (`/moai leader`)` 가 나와요.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 문구 변경뿐이고 열린 선택은 `## Decisions` 에 있어요.

## Non-goals

- 거절 조건 변경: 살아 있는 leader 모드 항목, 같은 세션 검사, 세션 id 없는 호출 거절은 그대로예요.
- 다른 세션의 항목 때문에 거절되는 문장("this session is not the session of the registered leader entry")과 레지스트리를 읽지 못할 때의 문장 변경.
- 임대 기본 시간(4시간) 변경, 리더 등록을 자동으로 갱신하는 일.
- `card land-batch` 와 `card land-sync` 밖의 거절 문장.

## Requirements

- REQ-1: When the leader gate refuses because this session's own leader entry has an ended lease, the refusal shall say that the entry expired, name the time its lease ended and print `moai session-register . --name <entry name> --mode leader`. · failure: none — a refusal that cannot read the entry is the registry-unreadable refusal as today
- REQ-2: When the leader gate refuses because no leader entry of this session exists, the refusal shall print `moai session-register . --name <name> --mode leader` with the name slot. · failure: none — the sentence is text only
- REQ-3: The leader gate shall keep its refusal conditions and the refusals for another session's entry, a missing session id and an unreadable registry unchanged.

## Acceptance

- AC-1 (REQ-1): the refusal of a call from a session whose leader entry ended says `expired at <time>` and prints the renewal command with the entry's own name, for `land-batch` and for `land-sync` · verify: `cargo nextest run --locked --offline --lib card::land::batch::tests::the_four_refusals`
- AC-2 (REQ-2): the refusal with no entry of this session, also when only another session's entry ended, prints the command with `--name <name>` · verify: `cargo nextest run --locked --offline --test card leader_no_entry_`
- AC-3 (REQ-3): the existing land-batch and land-sync refusal tests pass with their words for the other causes unchanged · verify: `cargo nextest run --locked --offline --test card card_land_batch_cli card_land_sync_cli`

## Scope

- write: `.moai/specs/SPEC-20261207-land-batch-leader-expiry-message/`
- write: `src/card/land/batch.rs`
- write: `tests/card/card_land_batch_cli.rs`
- forbidden: `src/lane_registry.rs`
- forbidden: `src/card/land.rs`

## Plan

1. 문장이 한 곳(`leader_reason` 의 `None` 갈래)에 있어서 그 갈래만 바꿔요: 이 세션의 leader 모드 항목 중 임대가 가장 늦게 끝난 것을 찾아 `expired at <UTC 시각>` 과 그 항목의 이름을 문장에 넣고, 없으면 `--name <name>` 자리표를 넣어요.
2. 단위 테스트(`four_causes`)와 통합 테스트(`card_land_batch_cli`)의 기대 문장을 같이 바꿔요. 다른 세션의 만료 항목은 이 세션의 항목이 아니라서 자리표 문장이에요.
3. 가드 mutant 한 줄: 세션 일치 조건을 빼면 단위 테스트가 실패해야 해요.

## Risks

- `src/card/land/batch.rs` 는 tier 2 경로라 승인된 SPEC 아래에서만 랜딩돼요. 이 SPEC 이 승인되기 전에는 제출할 수 없어요.
- 거절 문장은 세 통합 테스트(`land-batch`, `land-sync`)가 앞부분 `no live leader entry` 로 확인해요. 그 앞부분은 바꾸지 않아요.
- 항목 이름은 레지스트리 파일의 값이에요. 이름에 공백이나 따옴표가 있으면 복사한 명령이 틀릴 수 있어요. 이름은 `session-register` 가 정한 형식으로만 저장돼서 오늘 이 위험은 없어요(구현 전에 다시 확인해요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 만료된 항목이 없을 때의 명령에는 `--name <name>` 자리표를 둬요(추천). 다른 선택: 이 프로젝트의 리더 이름 규칙(`leader-<project>`)을 코드에서 계산해 채워요 | 사용자 선택 대기. 추천 이유: 이름 규칙은 `moai session-register --names` 가 이미 말하고, 문장은 읽기만 해야 해요 | 문장 한 곳 |

## Result

각 줄은 이 SPEC 의 검증 명령을 적힌 그대로 힙 슬롯에서 돌린 결과예요(`target/c823/ac.out`, 같은 커밋의 문장 변경 위에서).

- AC-1: met — `cargo nextest run --locked --offline --lib card::land::batch::tests::the_four_refusals` exit 0, 2 passed.
- AC-2: met — `cargo nextest run --locked --offline --test card leader_no_entry_` exit 0, 1 passed.
- AC-3: met — `cargo nextest run --locked --offline --test card card_land_batch_cli card_land_sync_cli` exit 0, 85 passed.
