---
id: SPEC-20261206-slot-share
title: "컴퓨터 전체 자리 수 한 곳, 랜딩용 자리, 프로젝트별 상한, 높은 번호부터 잡기, 병렬 수 한 곳"
status: draft
revision: 2
created: 2026-12-06
branch: spec/slot-share-20261206
---

# 컴퓨터 전체 자리 수 한 곳, 랜딩용 자리, 프로젝트별 상한, 높은 번호부터 잡기, 병렬 수 한 곳

## Intent

같은 컴퓨터에서 여러 프로젝트와 여러 레인이 무거운 실행(체크, 빌드, 테스트)을 동시에 돌려도 서로 굶기지 않게 해요. 오늘 코드는 `limits.json`의 `max`(없으면 3)보다 큰 `--max`를 이미 그 값으로 줄이지만, 아래 문제가 남아 있어요(2026-12-06 15:32 KST, NeXT `c531d958ff`를 읽은 결과).

- `check affected`·`check fast`의 `--max` 기본값은 4이고 `card land-batch`도 4를 넘겨서, 기본으로 돌 때마다 "looser than limits.json" 줄이 나와요.
- 자리를 낮은 번호부터 잡고 호출자는 자기 `--max`만큼의 번호(0부터)만 봐요. 그래서 `--max 2` 호출자는 3번째 자리가 비어 있어도 못 보고 기다려요.
- 랜딩 우선은 대기 순서만 바꾸고 자리를 남기지 않아요. 레인의 체크가 자리를 다 쥐면 랜딩은 기다려요.
- 자리 기록에 프로젝트가 없어서 한 프로젝트가 자리를 전부 채울 수 있어요. 2026-12-06에 다른 프로젝트의 체크가 자리 하나를 오래 쥐었어요.
- 병렬 수를 정하는 식이 네 곳에 복사돼 있고(`check_affected.rs`, `heavy_slot.rs`, `check_fast.rs`, `audit_prep.rs`), 테스트 스레드 수는 4로 고정이에요. 같은 값을 SPEC-20261206-load-control(S3)과 테스트 분할 작업(SPEC-20261206-test-split)도 정하려고 해요.

이 SPEC은 여섯 가지를 해요. (1) 컴퓨터 전체 실행 수를 `limits.json`의 `max` 한 곳에서만 정해요. (2) 좁은 호출자가 굶지 않게 높은 번호부터 잡아요. (3) 맨 위 자리 하나를 리더의 랜딩용으로 남겨요. (4) 슬롯 기록에 프로젝트를 남기고 프로젝트별 상한(전체의 절반 올림)을 둬요. (5) 병렬 수를 한 함수에서만 계산해요. (6) 개정 2: 컴퓨터 전체에서 카드 체크가 한 번에 하나만 돌게 해요(사용자 결정 2026-12-06 19:12 KST, 지금은 레인마다 체크 하나라 레인 여섯이면 체크 여섯이 동시에 돌아요). 랜딩 체크는 이 규칙에 묶이지 않고 예약된 자리를 써요.

## Docs

- `src/heavy_slot.rs`: `effective()`가 호출자 `--max`를 `limits.json` 값으로 줄이고(`DEFAULT_MAX` 3), `free_slots`·`take_one`·`my_slots`가 낮은 번호부터 잡아요. 기록에는 프로젝트가 없고, `LimitsFile`은 `deny_unknown_fields`라 새 키를 이전 빌드가 거절해요(종료 125).
- `src/check_affected.rs`: 랜딩 우선(`front_place`)은 `--full`을 리더가 돌릴 때 대기 순서만 앞세워요. `DEFAULT_TEST_THREADS` 4, `default_jobs` = max(코어/슬롯, 2).
- `src/ops/check.rs`, `src/card/land/batch.rs`: 기본 `--max` 4.
- `skills/moai/references/internal/build-slots.md`: 키 네 개만 적혀 있고 `min_cpu_free_pct`가 빠져 있어요. 이 SPEC이 이 문서를 코드와 맞춰요.
- 읽은 사실은 이 SPEC을 쓴 레인의 조사 두 건(2026-12-06 15:31~15:33 KST, 읽기 전용)과 계획 한 건(15:42 KST)이에요. 각 줄 번호는 위 base에서 읽은 값이고, 구현 전에 다시 읽어요.
- 사용자의 이 컴퓨터는 개인 설정에 병렬 수 변수 세 개가 5로 정해져 있어요. SPEC-20261206-load-control D-4(개인 설정 우선)에 따라, 사용자가 그 값을 빼기 전에는 계산한 병렬 수가 효과가 없어요. 이 SPEC은 그 파일을 쓰지 않아요.
- 독자에게 바뀌는 점(`build-slots.md`): `limits.json`의 `max`가 컴퓨터 전체 상한이에요. 레인 체크는 `max`보다 한 자리 적게만 쓰고 맨 위 자리는 리더의 랜딩 체크 몫이에요. 한 프로젝트는 전체의 절반 올림까지만 써요. 예: `max` 3이면 레인은 자리 2개까지, 한 프로젝트도 최대 2개까지예요. `moai heavy-slot-status`가 이 값을 보여 줘요.

## Non-goals

- 부하 자동 조절 SPEC(SPEC-20261206-load-control)이 맡은 CPU·부하 관문 자체와 상태별(`busy`·`idle`) 병렬 수. 이 SPEC은 상태가 없는 값(`normal`)만 한 함수에 모아요.
- `limits.json`에 새 키를 더하는 일(D-3). 이전 빌드가 새 키를 거절하는 문제는 키를 쓰지 않는 것으로 피해요.
- 이미 도는 실행을 멈추거나 우선순위를 바꾸는 일, 슬롯 파일 형식과 대기 순서 규칙을 바꾸는 일, 메모리·디스크 거절(종료 75) 변경.
- `--short` 폴더와 예전 캐시 폴더의 슬롯을 컴퓨터 전체 합계와 프로젝트 상한에 더하는 일(D-5).
- 사용자의 Claude 설정 파일을 쓰는 일.
- 프로세스 그룹 소유와 시간 상한(슬롯 프로세스 그룹 작업의 일), 테스트 분할과 영향 범위 선택(테스트 분할 작업의 일).
- Linux·Windows에서의 확인(`not_verified`).

## Requirements

- REQ-1: The slot tools shall 컴퓨터 전체 실행 수의 상한을 슬롯 폴더의 `limits.json` `max`(없으면 3) 한 곳에서만 정하고, 호출자의 `--max`가 그 값보다 크면 그 값으로 줄인다.
- REQ-2: When `check affected`, `check fast`, `audit-prep`, `card land-batch`가 `--max` 없이 슬롯을 잡으면, the slot tools shall 컴퓨터 전체 상한 값을 쓰고 "looser than" 알림을 내지 않는다 · failure: none — 값이 하나뿐이에요.
- REQ-3: When `--max`가 작은 호출자의 범위 안에 빈 자리가 있으면, the slot hold shall 더 큰 호출자가 높은 번호를 쥐고 있어도 그 자리를 바로 잡는다 · failure: none — 범위 안에 자리가 없으면 기다리는 오늘 동작이에요.
- REQ-4: The slot hold shall 빈 자리 중 호출자 범위에서 가장 높은 번호부터 잡는다.
- REQ-5: While 컴퓨터 전체 상한이 2 이상이면, the slot hold shall 레인 호출자에게 가장 높은 번호(`max`-1) 한 자리를 열지 않는다.
- REQ-6: When 등록된 리더가 `check affected --full`(랜딩 묶음의 넓은 체크 포함)로 슬롯을 잡으면, the slot hold shall 예약된 자리까지 열어 준다 · failure: none — 예약 자리도 차 있으면 기다리는 오늘 동작이에요.
- REQ-7: When 슬롯 기록을 쓰면, the slot tools shall 프로젝트 키(기본 작업 트리 폴더 이름과 그 경로 해시의 앞 12자리)를 기록에 넣고 대기 파일 내용에도 넣는다.
- REQ-8 (REQ-7): IF 호출 폴더가 git 저장소 밖이라 키를 만들 수 없으면, THEN the slot tools shall 키 없이 쓰고 그 실행을 프로젝트 상한으로 세지도 막지도 않는다.
- REQ-9: While 한 프로젝트의 도는 실행 수가 프로젝트 상한(컴퓨터 전체 상한의 절반, 올림) 이상이면, the slot hold shall 그 프로젝트의 새 호출자를 대기 순서를 지킨 채 기다리게 하고 다른 프로젝트의 호출자는 막지 않는다.
- REQ-10: The slot hold shall 랜딩 호출자(REQ-6)를 프로젝트 상한 때문에 기다리게 하지 않고 그 실행을 프로젝트의 실행 수에는 센다.
- REQ-11: The slot hold shall 프로젝트 상한 때문에 기다리는 앞선 대기자를, 빈 자리를 쓸 수 있는 뒤 대기자의 자리 계산에서 뺀다.
- REQ-12: The slot tools shall 빌드 병렬 수와 테스트 스레드 수를 `heavy_slot::parallelism(코어, 자리 수)` 한 함수에서만 계산하고, 값은 오늘과 같게(빌드 max(코어/자리 수, 2), 테스트 스레드 4) 둔다.
- REQ-13: The `heavy-slot-status` command shall 컴퓨터 전체 상한, 예약된 자리, 프로젝트 상한, 도는 실행마다의 프로젝트 키를 아무것도 쓰지 않고 보고한다.
- REQ-14: The change shall 메모리·디스크 거절(종료 75), 대기 순서 규칙, 슬롯 파일 형식, 물려받은 슬롯 재사용, `limits.json`의 키 집합, `--short` 폴더의 동작을 그대로 둔다 · failure: none — 바꾸지 않는 동작이에요.
- REQ-15 (개정 2): The `check affected` command shall 랜딩 체크(REQ-6의 리더 `--full`과 `card land-batch`의 넓은 체크)가 아닌 실행이 무거운 슬롯을 요청하기 전에, 슬롯 폴더 안 `card-seat` 폴더의 한 자리를 대기 순서대로 잡고 그 실행이 끝날 때 놓는다. 그 결과 컴퓨터 전체에서 카드 체크는 한 번에 하나다.
- REQ-16 (REQ-15): IF 실행이 슬롯을 이미 물려받았으면, THEN the `check affected` command shall 카드 자리를 요청하지 않는다 · failure: none — 바깥 홀더의 순서가 우선이고 교착을 막아요.
- REQ-17 (REQ-15): While 다른 카드 체크가 카드 자리를 쥐고 있으면, the waiting `check affected` shall 무거운 슬롯을 요청하지 않고 `<out>/heavy-slot.log`에 대기 줄과 홀더의 이름·경과 초를 한 번 적는다.
- REQ-18: The `heavy-slot-status` command shall 아무것도 쓰지 않고 `card_seat`에 `busy`(참 또는 거짓), 홀더(이름, pid, 경과 초), 기다리는 수를 보고한다. 이 `busy`는 카드 자리의 상태이고 부하 자동 조절 SPEC의 기계 상태와 다른 말이다.
- REQ-19 (REQ-15): IF 카드 자리를 쥔 프로세스가 SIGKILL로 끝났으면, THEN the slot tools shall 다음 대기자가 슬롯과 같은 방법으로 자리를 되찾게 한다.
- REQ-20: The change shall 랜딩 체크, `check fast`, `audit-prep`, `heavy-slot-acquire`를 카드 자리 때문에 기다리게 하지 않고, 슬롯 파일 형식과 `limits.json` 키 집합을 그대로 둔다 · failure: none — 바꾸지 않는 동작이에요.

## Acceptance

- AC-1 (REQ-1, REQ-2): `limits.json` max 3에서 `--max 4`는 3으로 줄고 알림이 나와요. `--max` 없는 `check affected`·`check fast`·`audit-prep`·`land-batch` 호출은 3을 쓰고 "looser than" 줄이 없어요 · verify: `cargo nextest run --locked --offline --lib heavy_slot::share_tests --test heavy_slot_share_cli --test heavy_slot_front_cli share_ac1_`
- AC-2 (REQ-3, REQ-4): 넓은 호출자가 하나 돌고 있어도 `--max 1` 호출자는 자기 범위의 빈 자리를 바로 잡아요. 넓은 호출자는 범위의 가장 높은 빈 자리를 잡아요 · verify: `cargo nextest run --locked --offline --lib heavy_slot::share_tests --test heavy_slot_share_cli share_ac2_`
- AC-3 (REQ-5, REQ-6): 상한 2 이상에서 레인은 `max`-1번 자리를 잡지 못하고 `--name leader`인 `heavy-slot-acquire`도 같아요. 등록된 리더의 `check affected --full`은 레인 자리가 다 찼을 때 그 자리를 잡아요. 상한 1에서는 아무것도 예약하지 않아요 · verify: `cargo nextest run --locked --offline --lib --test heavy_slot_front_cli --test heavy_slot_share_cli share_ac3_`
- AC-4 (REQ-7, REQ-8, REQ-9, REQ-10): 기록에 프로젝트 키가 있어요. 상한에 닿은 프로젝트는 기다리고 다른 프로젝트 호출자는 시작해요. 랜딩 호출자는 상한 때문에 기다리지 않아요. git 밖 폴더는 세지도 막지도 않아요 · verify: `cargo nextest run --locked --offline --lib --test heavy_slot_front_cli --test heavy_slot_share_cli share_ac4_`
- AC-5 (REQ-11): 상한에 닿은 프로젝트의 앞선 대기자가 있어도, 다른 프로젝트의 뒤 대기자는 빈 자리를 바로 잡아요 · verify: `cargo nextest run --locked --offline --lib heavy_slot::share_tests --test heavy_slot_share_cli share_ac5_`
- AC-6 (REQ-12): `parallelism`이 한 곳이고 옛 호출 자리(`default_jobs`, `build_jobs_cap`, `check fast`, `audit-prep`)가 모두 그 함수로 가요. 값은 오늘과 같아요 · verify: `cargo nextest run --locked --offline --lib heavy_slot::share_tests --test heavy_slot_jobs_cleanup_cli --test check_affected_one_slot`
- AC-7 (REQ-14): 기존 슬롯·체크·audit-prep 테스트가 단언을 약하게 하지 않고 통과해요(`check_affected_one_slot`의 슬롯 번호 단언 두 곳만 새 정확한 값으로 바뀌어요). 알 수 없는 키(예: `max_per_project`)가 든 `limits.json`은 지금처럼 종료 125로 거절돼요 · verify: `cargo nextest run --locked --offline --lib heavy_slot --test heavy_slot_cli --test heavy_slot_fifo_cli --test heavy_slot_front_cli --test heavy_slot_jobs_cleanup_cli --test check_affected_one_slot --test audit_prep_cli --test check_fast_cli --test heavy_slot_share_cli share_ac7_`
- AC-8 (REQ-13): 상태 JSON에 컴퓨터 전체 상한, 예약된 자리, 프로젝트 상한, 실행별 프로젝트 키가 있고 폴더 내용은 바뀌지 않아요 · verify: `cargo nextest run --locked --offline --test heavy_slot_share_cli share_ac8_`
- AC-9 (REQ-1, REQ-4, REQ-5, REQ-9, REQ-12): 모듈 문서와 `build-slots.md`가 컴퓨터 전체 상한, 예약 자리, 높은 번호부터 잡기, 프로젝트 상한, 병렬 수 한 곳을 같은 말로 적어요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli share_ac9_ --test run_sync_text --test next_flow_skill_scan`
- AC-10 (REQ-3, REQ-6): 바꾸기 전후에 랜딩 체크가 자리를 기다린 시간(`slot_wait`)을 같은 레인 구성에서 각각 3번 이상 재서 Result에 적어요(`flow-measure`의 백분위는 표본 5개 이상에서만 나와서, 랜딩별 행을 `jq`로 읽어 중앙값과 최댓값을 적어요). 기준선의 중앙값이 이미 0초라서 "줄어야 한다"는 채울 수 없어요(개정 2). 중앙값과 최댓값이 오르지 않으면 유지하고, 오르면 되돌려요. 합성 부하는 만들지 않아요 · verify: `moai flow-measure --hours 24`
- AC-11 (REQ-15, REQ-16, REQ-17): 같은 슬롯 폴더(max 3)에서 카드 체크 둘이 동시에 오면 둘째는 첫째가 끝날 때까지 시작하지 않고 로그에 대기 줄이 있어요. 리더 `--full`은 기다리지 않아요. 슬롯을 물려받은 체크는 자리를 요청하지 않아요 · verify: `cargo nextest run --locked --offline --test heavy_slot_front_cli --test check_affected_one_slot share_ac11_`
- AC-12 (REQ-18): 상태 JSON의 `card_seat`가 자리를 쥔 때 `busy` 참과 홀더를, 비었을 때 거짓을 보이고 폴더 내용은 바뀌지 않아요 · verify: `cargo nextest run --locked --offline --test heavy_slot_share_cli share_ac12_`
- AC-13 (REQ-19, REQ-20): 죽은 홀더의 카드 자리를 다음 대기자가 되찾고, 슬롯 파일 형식과 `limits.json` 키는 그대로예요 · verify: `cargo nextest run --locked --offline --test heavy_slot_share_cli share_ac13_`
- AC-14 (REQ-15, REQ-16, REQ-17, REQ-18): 모듈 문서와 `build-slots.md`가 카드 자리, 순서(카드 자리 먼저, 그다음 무거운 슬롯), 상태 필드를 같은 말로 적어요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli share_ac14_`

## Scope

- write: `.moai/specs/SPEC-20261206-slot-share/spec.md`
- write: `src/heavy_slot.rs`, `src/check_affected.rs`, `src/check_fast.rs`, `src/audit_prep.rs`, `src/ops/check.rs`, `src/ops/audit_prep.rs`, `src/card/land/batch.rs`, `src/main.rs`
- write: `skills/moai/references/internal/build-slots.md`
- write: `tests/heavy_slot_share_cli.rs`, `tests/heavy_slot_cli.rs`, `tests/heavy_slot_front_cli.rs`, `tests/check_affected_one_slot.rs`
- read-only: `tests/heavy_slot_fifo_cli.rs`, `tests/heavy_slot_jobs_cleanup_cli.rs`, `tests/audit_prep_cli.rs`, `tests/check_fast_cli.rs`, `src/lane_env.rs`, `src/update.rs`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

구현은 이 SPEC의 승인 뒤, 슬롯의 프로세스 그룹·시간 상한 작업이 랜딩된 통합 브랜치 끝에서 시작해요. 같은 `src/heavy_slot.rs`를 바꾸기 때문이에요. 시작 전에 새 끝을 이 브랜치에 병합하고, 병합이나 커밋은 이 워크트리의 `check affected`가 도는 동안 하지 않아요.

슬라이스(각각 RED 테스트 먼저):

- S0 기준 측정: 코드를 바꾸기 전에 `moai heavy-slot-status`와 `moai flow-measure --hours 24`를 읽고 Result에 적어요. 이 기록만 따로 커밋해요.
- S1 RED 테스트: 새 `tests/heavy_slot_share_cli.rs`(`share_ac1_`~`share_ac8_`), `tests/heavy_slot_front_cli.rs`에 `Lab::with_max`와 `share_ac1_`·`share_ac3_`, `src/heavy_slot.rs`의 `share_tests`. 임시 HOME과 임시 저장소만 쓰고 `git init`은 첫 호출로 하고 존재를 확인해요.
- S2 기본값: `--max`를 `Option<u32>` 기본 `None`으로(`src/ops/check.rs`, `src/ops/audit_prep.rs`, `src/check_affected.rs`, `src/check_fast.rs`, `src/audit_prep.rs`, `src/card/land/batch.rs`).
- S3 높은 번호부터: `take_one`과 `my_slots`.
- S4 랜딩용 자리: `Limits`에 컴퓨터 전체 상한 필드, `hold_ordered`에서 레인 호출자의 범위를 `max`-1로. `--short`는 상한 0으로 두어 자기 폴더를 그대로 써요.
- S5 프로젝트 기록과 상한: 기록과 대기 파일에 키, 상한에 닿은 앞선 대기자를 자리 계산에서 빼기, 상태 보고.
- S6 병렬 수 한 곳: `heavy_slot::parallelism`으로 옛 복사본을 모두 옮겨요(값은 그대로).
- S7 문서와 옮겨진 단언: 모듈 문서, `build-slots.md`, `check_affected_one_slot`의 슬롯 번호 단언(기본 `max` 4인 폴더에서 레인의 가장 높은 번호는 2가 돼서 `slot 2`로 고쳐요, 단언을 약하게 하지 않아요).
- S9 카드 체크 자리(개정 2, 승인 뒤에만): REQ-15~REQ-20. `hold_slot`이 슬롯을 잡기 전에 `card-seat`를 먼저 잡아요. 테스트는 `share_ac11_`~`share_ac14_`. 순서는 S4(예약 자리) 뒤예요.
- S8 확인과 READY: `cargo fmt --all`, `moai check affected --card`. READY에는 임시 HOME의 `limits.json` max 3, 임시 저장소 둘, 레인 둘과 리더의 `--full` 한 번을 실제로 돌린 결과와 가드 테스트마다의 `guard-mutant` 줄을 실어요. 랜딩 뒤 새 빌드를 설치해야 효과가 있고, 스킬 복사본은 리더가 맞춰요.

`parallelism` 한 곳은 이 SPEC이 맡고, SPEC-20261206-load-control S3(상태별 값)과 테스트 분할 작업(SPEC-20261206-test-split)은 이 함수만 바꾸도록 서로 맞춰요. 먼저 랜딩되는 쪽이 함수를 만들고 뒤쪽은 그 위에 얹어요.

## Risks

- 레인 자리가 `max`-1로 줄어서 `max` 3이면 레인은 동시에 2개만 돌아요. 랜딩이 안 오는 동안 한 자리가 비어 있어요(D-1).
- 프로젝트 상한은 전체의 절반 올림이라 `max` 3이면 2예요. 레인 자리 수와 같아서 한 프로젝트의 레인 둘이 다른 프로젝트 레인을 모두 막을 수 있어요(D-2).
- 대기 파일에 프로젝트 줄을 더해요. 이전 빌드는 내용을 읽지 않아서 안전해요(계획이 코드를 읽어 확인한 값이고, 구현 전에 다시 읽어요). 이전 빌드는 프로젝트 상한과 예약 자리를 몰라서 섞여 돌면 효과가 줄어요.
- 같은 프로젝트의 두 호출자가 거의 동시에 보면 상한을 잠깐 하나 넘을 수 있어요(D-7).
- 실행마다 `git`으로 기본 작업 트리를 읽어요. 읽지 못하면 키 없이 쓰고 세지 않아요(REQ-8).
- 개인 설정이 병렬 수 변수를 정하고 있어서 이 컴퓨터에서는 계산한 병렬 수가 적용되지 않아요(D-6).
- 새 빌드를 설치하기 전에는 아무것도 달라지지 않아요.
- `check_affected_one_slot`의 슬롯 번호 단언 두 곳이 바뀌어요. 결과가 같아야 하는 동작이 아니라 예약 자리 때문에 번호가 달라지는 것이에요.

## Interview

- Q1: 이 작업의 범위와 방향은? → A: (사용자 결정, 2026-12-06 14:11 KST, 카드 본문) 컴퓨터 전체 자리 수는 한 곳, 랜딩용 자리 하나, 프로젝트별 상한(기본 전체의 절반 올림), 높은 번호부터 잡기, 테스트 병렬 수를 자리 수와 CPU에서 계산. 사용자 지시(15:14 KST): 병목 근본 해결을 모두 최우선으로.
- Q2: 남은 선택은 무엇인가? → A: 아래 Decisions D-1~D-11이에요. 권장안은 코드를 읽은 결과에 근거한 제안이고, 사용자 답을 받기 전에는 정해지지 않아요.

## Decisions

- D-1 랜딩용 자리. 선택: (a) 컴퓨터 전체 상한이 2 이상이면 항상 맨 위 자리 하나를 레인에게 열지 않고, 등록된 리더의 `check affected --full`(랜딩 묶음 체크 포함)만 쓴다 (b) 랜딩이 기다릴 때만 남긴다 (c) 상한이 3 이상일 때만 남긴다. 권장 (a): (b)는 랜딩이 나중에 와서 보면 이미 모두 차 있어서 효과가 없어요. 결과: 지금 `max` 3에서는 레인이 동시에 2개예요. 리더가 아닌 세션의 `heavy-slot-acquire`는 레인으로 봐요.
- D-2 프로젝트 상한. 선택: (a) 전체의 절반 올림(사용자가 카드에 정한 값, `max` 3이면 2) (b) 절반 내림(3이면 1) (c) 레인 자리 수(`max`-1)의 절반 (d) 다른 프로젝트가 돌거나 기다릴 때만 거는 상한. 권장 (a): 사용자가 정한 값이에요. 다만 `max` 3이면 한 프로젝트가 레인 자리 둘을 모두 쥘 수 있어서 다른 프로젝트 레인은 기다려요. (d)는 놀리는 자리가 없지만 사용자의 "넘지 않는다"와 달라요.
- D-3 상한을 어디에 두나. 선택: (a) 코드 기본값만 쓰고 파일에 새 키를 더하지 않는다 (b) `limits.json`에 `max_per_project` 키를 더한다 (c) 새 빌드만 읽는 따로 둔 파일. 권장 (a): (b)는 `deny_unknown_fields`라서 모든 이전 빌드가 종료 125로 거절해요. 사용자가 값을 바꾸고 싶으면 별도 결정으로 키를 더해요.
- D-4 굶는 좁은 호출자를 푸는 방법. 선택: (a) 모든 호출자가 높은 번호부터 잡는다 (b) 랜딩용만 높은 번호부터(문제를 풀지 못해요) (c) `--max`의 뜻을 개수로 바꾼다(큰 수정). 권장 (a): 로그의 슬롯 번호가 넓은 호출자에게는 바뀌어요.
- D-5 `--short` 실행과 예전 캐시 폴더의 실행을 합계와 상한에 세나. 선택: (a) 세지 않는다 (b) 센다. 권장 (a): 짧은 실행 칸은 따로 두기로 한 설계이고, 예전 폴더는 지울 예정이고 기록에 키가 없어요. 이 선택은 컴퓨터 전체 합계가 `max`를 넘을 수 있음을 인정해요.
- D-6 테스트 스레드 식. 선택: (a) 한 함수로 모으되 값은 오늘과 같이 4 (b) min(4, max(코어/자리 수, 2)) (c) 빌드 병렬 수와 같게. 권장 (a): SPEC-20261206-load-control D-3의 `normal` 값이 4이고, (b)·(c)는 `test-threads=`와 `-j 4`를 읽는 테스트 약 5개를 컴퓨터마다 달라지게 해요. 카드의 "자리 수와 CPU에서 계산"이라는 말보다 약해요. 이 컴퓨터는 개인 설정이 5로 정해서 어느 쪽이든 효과가 없어요. 함수 소유는 이 SPEC이고, load-control S3와 테스트 분할 작업의 병렬 수 항목은 이 함수만 바꿔요.
- D-7 상한 경쟁. 선택: (a) 알고 두 호출자가 같은 순간에 보면 하나 넘는 것을 문서에 적는다 (b) 잡은 뒤 다시 확인하고 뒤 호출자를 물린다. 권장 (a): 테스트는 순서대로 시작해서 확인해요.
- D-8 프로젝트 키. 선택: (a) 기본 작업 트리 폴더 이름과 경로 해시의 앞 12자리 (b) `.moai/project.yaml`의 프로젝트 id (c) 현재 폴더의 git 최상위. 권장 (a): 워크트리가 달라도 같은 프로젝트로 보고, MoAI가 아닌 프로젝트도 돼요.
- D-9 `--max` 기본값. 선택: (a) `Option<u32>` 기본 없음(컴퓨터 전체 값을 씀) (b) 4를 유지하고 알림을 받아들인다. 권장 (a).
- D-10 순서. 선택: (a) 승인 뒤 슬롯 프로세스 그룹 작업이 랜딩된 끝에서 시작 (b) 지금 끝에서 시작하고 병합은 나중. 권장 (a): 같은 파일이라 충돌과 이중 검증을 줄여요.
- D-11 대신하는 요구. SPEC-20261206-load-control의 REQ-7·REQ-8·D-3의 병렬 수 값 위치와 테스트 분할 작업의 계산 위치는 이 SPEC의 `parallelism` 함수 위에서 정해요. 승인된 SPEC 파일은 고치지 않아요.

- D-12 (개정 2) 카드 체크 자리의 구현. 선택: (a) 슬롯 폴더 안 `card-seat` 폴더를 한 자리짜리 슬롯 폴더로 재사용해요. 기존 줄 서기, 대기 표시, 죽은 홀더 되찾기가 그대로 쓰이고, 슬롯 파일 형식과 `limits.json` 키는 안 바뀌어요. 순서는 항상 카드 자리 먼저, 그다음 무거운 슬롯이라 교착이 없어요 (b) 슬롯 기록에 `class` 필드를 더하고 카드 체크는 도는 슬롯에 카드 체크가 있으면 기다려요. 두 호출자가 같은 순간에 보면 둘 다 시작해서 "정확히 하나"가 약하고 기록 형식이 바뀌어요 (c) `check fast`, `audit-prep`, 손으로 친 `cargo`까지 같은 자리를 써요. 사용자의 말("카드 체크는 한 번에 하나")보다 넓고 `check fast`는 짧아서 이득이 작아요. 권장 (a). 부담: 홀더가 슬롯을 오래 기다리면 기계 전체 카드 체크가 서고, 멈춘 채 살아 있는 홀더는 풀리지 않아요(`heavy-slot-status`의 경과 초로 보이고, 30분 넘으면 레인이 자기 실행을 멈추는 기존 규칙이 받아요). 이전 빌드는 자리를 몰라서 섞여 돌면 효과가 줄어요.
- D-13 (개정 2) 상태 이름. `heavy-slot-status`의 `card_seat.busy`로 가르고, 부하 자동 조절 SPEC의 기계 상태 `busy`와 종료 코드 75와 섞지 않아요. 권장 그대로.
- D-14 (개정 2) 카드 체크가 돌고 있을 때 쓰는 말. 기다리는 체크는 슬롯을 요청하지 않아서 프로젝트 상한 집계에 들어가지 않아요. 그래서 카드 체크로는 프로젝트 상한이 거의 닿지 않고, 상한은 `audit-prep`, `check fast`, 손으로 친 `cargo`에 의미가 남아요. 승인된 D-2는 그대로예요.

## Result

- S0 기준 기록(2026-12-07 00:19 KST, NeXT `deaf6efbf8`의 빌드 4.2649.92-dev, 코드는 아직 안 바꿨어요). `moai heavy-slot-status`: 도는 실행 2개(`land-batch` 슬롯 1, `check-affected` 슬롯 2, 각각 320초와 385초째), `build_jobs_cap` 슬롯 3·코어 16·jobs 5, `min_cpu_free_pct` 0, load 27.14/17.63/15.34, 디스크 여유 632.7 GiB. `moai flow-measure --hours 24`: 랜딩 33건, `part slot_wait` n=21 P50 0초 P90 34초(랜딩별 값은 0초, 26초, 34초, 104초가 섞여 있고, 마지막 12건은 모두 0초), `part check` P50 1585초, 랜딩별 `slot_wait` 값은 `flow-measure`의 `landings[].parts.slot_wait.sec`에서 읽어요. 이 값은 AC-10의 "전" 기준이에요. "후" 값은 새 빌드를 설치하고 같은 레인 구성에서 랜딩 3번 이상이 일어난 뒤에만 읽을 수 있어요(설치 전에는 코드를 바꿔도 값이 안 바뀌어요).
- 개정 2 초안(2026-12-07 KST, 카드 노트 13219와 리더 위임 13256에서 출발): 개정 1은 2026-12-06 15:49 KST에 사용자가 승인했어요(digest `sha256:06efcce9fea587ba116511612c1c10e77450b3470199ffd9a4e873d17985aae3`, 개정 1 본문 기준). 개정 2는 REQ-15~REQ-20, AC-11~AC-14, D-12~D-14, S9를 더하고 AC-3·AC-4의 verify 줄과 AC-10 문구를 고쳐요. 개정 2는 사용자 승인 전이라 `draft`예요. 개정 1의 REQ-1~REQ-14는 바뀌지 않았어요.
- 승인됐어요(2026-12-06 15:49 KST, 권장안 그대로). 구현은 시작하지 않았어요. 슬롯 프로세스 그룹 작업이 통합 브랜치와 충돌해서 아직 랜딩되지 않았어요. 그 작업과 겹치지 않는 부분(S1~S3, 기본값, 문서 일부)부터 하고, 같은 줄을 바꾸는 부분은 그 작업이 정리된 뒤에 맞춰요.
