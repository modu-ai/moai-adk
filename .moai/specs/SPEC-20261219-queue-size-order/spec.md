---
id: SPEC-20261219-queue-size-order
title: "heavy-slot 대기열: 같은 등급 안에서 테스트 대상이 적은 검사가 먼저"
status: draft
revision: 1
created: 2026-12-19
approval: {by: user, at: 2026-12-19, basis: "사용자 승인 2026-12-19 12:12 KST: SPEC-20261219-queue-size-order 1판, D-1~D-4 그대로, 리더 채팅 AskUserQuestion '승인'", digest: "sha256:61de35b6c28fd130627d201e1a9bd58f45e2738ff58e123853862f900e05890a"}
---

# heavy-slot 대기열: 같은 등급 안에서 테스트 대상이 적은 검사가 먼저

## Intent

heavy-slot 대기열의 순서는 지금 `랜딩 → p0(릴리스를 막는 카드) → p1 → p2 → 카드 없음`이고, 같은 등급 안에서는 먼저 온 순서예요(`C-945`, 단위 u1·u6, 통합 prio_c1·c1b). 사용자 제안(2026-12-10 13:29 KST)의 마지막 단계는 같은 등급 안에서 예상 크기가 작은 검사를 먼저 세우는 것이에요. 2026-12-10 측정에서 테스트 대상 수는 중앙값 118, 상위 10% 325, 최대 679라서, 큰 검사 뒤에서 작은 검사가 오래 기다려요. 크기(테스트 대상 수)는 `moai check affected`만 알고 대기열 이름은 `heavy_slot`이 만들어서, 지금은 둘이 이어져 있지 않아요(`C-945` 노트 15770). 이 SPEC은 그 연결과 이름 규칙을 더해요. 동시 실행 수, 로드 규칙, 랜딩 슬롯과 1~3단계 순서는 바꾸지 않아요. 순서 코드를 바꾸므로 tier 2예요.

## Docs

- `check affected`는 슬롯을 요청하기 직전에 계획된 테스트 대상 수를 `heavy_slot`에 알려요. 이 값은 그 한 번의 슬롯 요청에만 쓰여요.
- 대기 파일 이름의 도착 부분 앞 네 자리는 `00` + 등급 두 자리예요. 지금은 `10`(p0), `20`(p1), `30`(p2)이에요. 등급의 일의 자리를 크기 띠(0~9)로 써요: p0는 `10`~`19`, p1은 `20`~`29`, p2는 `30`~`39`예요. 이름은 글자로 정렬되므로 등급 안에서 띠가 작은 검사가 먼저이고, 같은 띠는 도착 순서예요. 다른 등급과는 섞이지 않아요(p0의 가장 큰 띠 `19`도 p1의 가장 작은 띠 `20`보다 앞이에요).
- 띠는 대상 수 구간으로 정해요(구간 경계는 측정으로 정하고 상수 문서에 기록해요). 크기를 모르는 호출자(대상 수를 알리지 않은 `heavy-slot-acquire` 같은 호출)는 가장 큰 띠 `9`를 써서 같은 등급의 측정된 검사 뒤에 서요.
- 나이 상한(600초)에 닿은 대기자는 지금처럼 p0 자리를 받고, 이때 이름은 크기 띠 0이에요. 큰 검사가 끝없이 밀리지 않아요.
- 랜딩(`0000`)과 카드 없는 호출자(나노초 이름)는 바뀌지 않아요.
- `heavy-slot-status`의 대기자 목록은 등급에 크기 띠를 더해 보여줘요(이름에서 읽어요).

## Non-goals

- 동시 실행 수, `max_load_pct` 로드 규칙, 프로젝트 상한, 맨 위 랜딩 슬롯 예약을 바꾸는 것.
- 랜딩 검사와 카드 없는 호출자의 이름을 바꾸는 것, 1~3단계 순서를 바꾸는 것.
- `limits.json`에 새 키를 더하는 것(옛 빌드가 모르는 키를 거절해요).
- 검사 안에서 실패할 만한 테스트를 먼저 돌리는 것(별도 카드).
- 검사 시간을 예측하는 것: 크기는 테스트 대상 수 하나예요.

## Interview

- Q1: 크기를 모르는 호출자는 어디에 서나요? → A: 기본값: 같은 등급의 가장 큰 띠(뒤). 측정된 작은 검사가 앞서는 것이 목적이에요.
- Q2: 띠 경계는? → A: 기본값: 2026-12-10 측정(중앙값 118, 상위 10% 325, 최대 679)을 바탕으로 구현 때 `summary.txt`를 다시 재서 정하고 상수 문서에 남겨요.
- Q3: 이 SPEC 1판을 승인할까요? → A: 리더 채팅에서 `approval_digest`와 함께 물어요(아직 답 없음).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `check affected` asks for a slot with a planned test-target count, the run shall pass that count to the heavy-slot queue for that one request.
- REQ-2 (REQ-1): IF the count is missing or cannot be read, THEN the run shall queue in the largest size band of its class.
- REQ-3: When two ranked waiters of the same class wait, the queue shall serve the one in the smaller size band first. · failure: none — this line only orders the queue and refuses nothing
- REQ-4: While two ranked waiters share a class and a size band, the queue shall serve them in arrival order. · failure: none — this line keeps today's rule inside the band
- REQ-5: While two waiters differ in class, the queue shall serve the lower class first whatever their size bands are. · failure: none — this line keeps the order of steps 1 to 3
- REQ-6: When a waiter has waited for the age cap, the queue shall give it the p0 place with size band 0 and its own first arrival. · failure: none — a name that cannot be renamed keeps its place, as the age rule of `C-945` does
- REQ-7: While a caller is the landing or has no card rank, the queue shall keep its waiting name as it is today. · failure: none — this line keeps the landing and unranked names
- REQ-8: While the queue decides how many callers run at once, which load rule applies and which slot the landing keeps, the size band shall not enter that decision. · failure: none — this line keeps the slot rules
- REQ-9: When `heavy-slot-status` lists a ranked waiter, the entry shall show its priority and its size band read from the waiting name. · failure: none — a name with no band shows none
- REQ-10: When an older build reads a name with a size band, the name shall keep the `<20 digits>-<pid>-<end>` shape so the slot rules read it unchanged. · failure: none — this line keeps the shape

## Acceptance

- AC-1 (REQ-3): 같은 등급에서 대상이 적은 검사가 먼저 온 큰 검사보다 먼저 슬롯을 받아요(통합) · verify: `cargo test --locked --offline --test heavy_slot_cli size_s1`
- AC-2 (REQ-3, REQ-4, REQ-5, REQ-7): 이름 정렬이 랜딩 < p0 < p1 < p2 < 카드 없음을 지키고, 등급 안에서 띠 순서와 도착 순서를 따라요(단위) · verify: `cargo test --locked --offline --lib heavy_slot::tests::size_u1`
- AC-3 (REQ-1, REQ-2): `check affected`가 대상 수를 알리고, 못 읽으면 가장 큰 띠로 서요 · verify: `cargo test --locked --offline --lib heavy_slot::tests::size_u2`
- AC-4 (REQ-6): 나이 상한에 닿은 큰 검사가 p0 자리와 띠 0을 받고 자기 도착을 지켜요 · verify: `cargo test --locked --offline --test heavy_slot_cli size_s3`
- AC-5 (REQ-8): 동시 실행 수, 로드 규칙, 랜딩 슬롯 테스트가 고치지 않은 채 통과해요 · verify: `cargo test --locked --offline --test heavy_slot_cli prio_c`
- AC-6 (REQ-9, REQ-10): status가 등급과 띠를 보이고, 띠가 있는 이름이 같은 모양이에요(단위) · verify: `cargo test --locked --offline --lib heavy_slot::tests::size_u3`

## Scope

- write: `src/heavy_slot.rs`
- write: `src/check_affected.rs` (슬롯 요청 직전에 대상 수를 알리는 곳만)
- write: `tests/heavy_slot_cli.rs`
- write: `.moai/specs/SPEC-20261219-queue-size-order/spec.md`
- read-only: `src/ops/check.rs`, `src/ops/batch.rs`, `skills/moai/references/internal/loop.md`
- forbidden: `tests/areas.toml`, `src/lib.rs`, `src/ledger/**`

승인 뒤에 카드 `C-1147`의 쓰기 범위를 위 경로로 넓혀요. 테스트는 임시 저장소와 임시 HOME만 써요.

## Plan

1. `tests/heavy_slot_cli.rs`와 `src/heavy_slot.rs`의 단위 테스트에 새 테스트를 먼저 쓰고, 크기 입력이 없어 실패하는 것을 봐요.
2. `src/heavy_slot.rs`: 크기 띠 상수와 대상 수 → 띠 함수, 이름 만들기와 이름 읽기에 띠를 더해요. 등급 확인은 `10..=19`, `20..=29`, `30..=39`를 각각 p0, p1, p2로 읽어요. 나이 올리기(`aged_name`)는 띠 0의 p0 이름을 만들어요. 대상 수를 한 번의 요청에만 알리는 입구를 둬요.
3. `src/check_affected.rs`: `hold_slot`이 슬롯을 요청하기 전에 계획된 대상 수를 알려요.
4. `heavy-slot-status`의 대기자 항목에 띠를 더해요.
5. 띠 경계는 `check-affected-*/summary.txt`의 `targets=` 값으로 재서 정하고, 값과 근거를 상수 문서에 적어요.
6. 새 가드 테스트마다 뮤턴트를 확인하고 카드 체크를 돌려요.

## Risks

- 순서 코드를 바꿔서 슬롯 규칙(동시 실행 수, 로드 규칙, 랜딩 슬롯)이 흔들리면 모든 검사가 멈출 수 있어요. 이름은 20자리 도착 부분의 모양을 지키고, 슬롯 규칙은 이름의 크기 띠를 읽지 않아요(REQ-8, AC-5).
- 설치된 옛 빌드가 새 이름을 읽으면 등급 판독이 `None`이라 등급 없음으로 보이고 나이 상한 규칙의 대상이 돼요. 슬롯 규칙 자체는 같은 세 부분을 읽어요. 설치본이 갱신될 때까지 순서와 표시만 달라질 수 있어요.
- 큰 검사가 작은 검사에 계속 밀릴 수 있어요. 나이 상한 600초가 막아요(REQ-6).
- 설치된 `moai`는 랜딩 뒤 녹색 팁에서 다시 설치해야 바뀌어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 크기 띠는 등급의 일의 자리(0~9)예요 | `src/heavy_slot.rs`의 등급 주석이 일의 자리를 크기 순위 자리로 예약해 뒀어요 | 이름 모양을 바꾸는 후속 SPEC |
| D-2 | 크기를 모르면 가장 큰 띠에 서요 | 측정된 작은 검사가 앞서는 것이 목적이에요. 레인 추천 | 띠 0으로 바꿈 |
| D-3 | 랜딩과 카드 없는 호출자는 크기를 쓰지 않아요 | 1~3단계 순서와 옛 빌드의 읽기를 지켜요 | 카드 없는 호출자에도 띠 적용 |
| D-4 | 새 `limits.json` 키를 더하지 않아요 | 옛 빌드가 모르는 키를 거절해요(`C-945`의 나이 상한 결정과 같아요) | 키 추가 |

## Result

구현은 아직 커밋 전이에요(기준 `a5f966953050c0027b79a2759b45132e9aad5b58`, 브랜치 `spec/queue-size-order-20261219`). `src/heavy_slot.rs`, `src/check_affected.rs`, `tests/heavy_slot_cli.rs`를 바꿨어요.

만든 것이에요.

- 크기 띠는 등급의 일의 자리예요(p0 `10`~`19`, p1 `20`~`29`, p2 `30`~`39`). 대상 수 → 띠 함수는 `size_band`이고, 대상 수를 모르면 띠 9예요.
- 띠 경계 `BAND_EDGES = [20, 40, 80, 120, 170, 210, 250, 300]`은 2026-12-19에 읽은 `summary.txt` 400개의 `targets=` 값으로 정했어요(최소 0, 하위 10% 17, 중앙값 154, 상위 10% 321, 최대 706). 이 경계로 400개가 띠 0~8에 61, 38, 37, 39, 36, 56, 47, 41, 45개씩 들어가요. 근거는 `BAND_EDGES`의 문서 주석에 있어요.
- `announce_targets`(스레드 로컬)를 `check_affected::hold_slot`이 슬롯을 요청하기 직전에 `sel.rust.len()`으로 불러요. 값은 그 한 번의 요청에만 쓰여요.
- `heavy-slot-status`의 대기자 항목에 `size_band`가 더해졌어요. 랜딩과 등급 없는 대기자는 `null`이에요.
- 디버그 빌드의 `MOAI_TEST_MACHINE`에 `targets=<n>` 키를 더했어요.
- 나이 상한(REQ-6): 랜딩과 띠 0의 p0 대기자를 뺀 모든 대기자가 자기 도착을 지키며 p0 띠 0으로 올라가요. 띠가 0보다 큰 p0 대기자도 올라가요.

확인한 것이에요.

- 코드를 쓰기 전에 새 테스트가 실패하는 것을 확인했어요: 단위 `size_` 실행은 0 passed, 3 failed(exit 101), 통합 `size_` 실행은 0 passed, 2 failed(exit 101).
- 최종 트리에서 lib `heavy_slot` 112 passed, `heavy_slot_cli` 94 passed, `prio_c` 10 passed, `heavy_slot_front_cli` 10 passed, `heavy_slot_fifo_cli` 16 passed예요. `cargo clippy -D warnings`, `rustfmt --check`, `git diff --check`는 각각 exit 0이에요.
- 손으로 만든 뮤턴트 7개가 각각 테스트 하나를 실패시켰어요(exit 101): `class_with_band`가 띠를 무시(`size_u1`), `size_band(None)`이 0을 돌려줌(`size_u2`), status에서 `size_band` 키를 뺌(`size_u3`), `aged_name`이 띠 9를 씀(`size_s3`), `hold_ordered`가 `size_band(None)`을 넘김(`size_s1`), `announce_targets` 호출을 뺌(`size_u2`), 기다림 루프가 `should_age`를 씀(`size_s4`).

- AC-1: met — `size_s1`이 통과했어요(exit 0).
- AC-2: met — `heavy_slot::tests::size_u1`이 통과했어요(exit 0).
- AC-3: met — `heavy_slot::tests::size_u2`가 통과했어요(exit 0).
- AC-4: met — `size_s3`이 통과했어요(exit 0).
- AC-5: met — `prio_c` 10개가 통과했어요(exit 0). 다만 고치지 않은 채는 아니에요(아래 첫째 항목).
- AC-6: met — `heavy_slot::tests::size_u3`이 통과했어요(exit 0).

계획과 다르거나 더해진 점이에요.

- D-2 때문에 호출자가 대상 수를 알리지 않으면 띠 9이므로, 등급이 있는 이름이 `0019`/`0029`/`0039`로 시작해요. 그래서 `prio_c1`, `prio_c1b`, `prio_c5`, `prio_c10`, `prio_c7`과 다른 두 줄의 정확한 접두 검사 `0010`/`0020`/`0030`을 `001`/`002`/`003`으로 바꿨어요. `prio_c7`의 p0 대기자는 작은 대상 수를 알려서(p0 띠 0, 나이가 오르지 않는 유일한 자리) "p0는 나이가 오르지 않는다"는 단언을 그대로 뒀어요. 따라서 AC-5의 `prio_c`는 접두 검사를 고친 채 통과해요.
- `size_s4`는 SPEC의 AC에 없는 테스트예요. 띠 8의 p0 대기자가 나이 상한 뒤 띠 0이 되는 경로를 지켜요.

돌리지 않은 것이에요: READY 카드 체크, 전체 `cargo test`, Windows와 unix가 아닌 경로(대기열 코드는 unix 전용이에요). 설치된 옛 빌드는 moai를 다시 설치하기 전까지 띠가 붙은 이름을 등급 없음으로 읽어요(Risks).
