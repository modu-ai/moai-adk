---
id: SPEC-20261218-batch-slot-idle-release
title: "랜딩 배치가 검사하지 않는 동안 heavy 슬롯을 돌려주기"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 11:51 KST): '① 승인 (Recommended)' — SPEC 1판 그대로(검사 없는 동안 슬롯 반납 + phase 기록; SPEC-20261206-batch-landing-reuse REQ-3 변경 포함)", digest: "sha256:1d148535006db8e5875e740ca92ff4f97d75e36e018ea762e4b9913abfc246f5"}
---

# 랜딩 배치가 검사하지 않는 동안 heavy 슬롯을 돌려주기

## Intent

`moai card land-batch`는 첫 로컬 검사에서 heavy 슬롯을 하나 잡고 배치가 끝날 때까지 쥐고 있어요(SPEC-20261206-batch-landing-reuse REQ-3). 그래서 GitHub 랜딩 게이트를 기다리는 동안, 머리를 랜딩하는 동안, 랜딩 뒤 정리 동안에도 슬롯이 검사 없이 점유돼요. 보유 기록은 슬롯을 얻은 방식(`kind: queued`)을 그대로 두고, 1800초가 넘으면 `stalled`로 보여서 실제로 멈춘 슬롯과 구별되지 않아요. 머신 슬롯 5개 가운데 하나가 검사 없이 막히고, 리더 라운드의 "멈춘 슬롯" 점검이 거짓 경고를 내요.

읽은 사실(2026-12-18, 이 저장소의 코드에서 읽음):

- 슬롯은 `Checker::take_slot`이 잡아요(`src/card/land/batch.rs:881-921`, 이름 `land-batch`, 앞자리 `front = true`). 첫 호출은 로컬 검사 앞이 아니라 게이트 앞의 컴파일 검사(`precompile`, `src/card/land/batch/precompile.rs:121`의 `prepare`)예요. 슬롯은 `Checker::release`(`batch.rs:980-1000`)에서만 놓이고, 그것은 `finish`가 배치 맨 끝(`batch.rs:2156`)에서 불러요.
- 컴파일 검사가 끝난 뒤의 GitHub 게이트(`ci_gate::attempt`, `batch.rs:1164`)는 원격 실행을 기다리고 로컬 슬롯을 쓰지 않아요. 게이트가 초록이거나 빨강이면 로컬 검사는 아예 돌지 않아요(`batch.rs:1167-1195`). 게이트가 답하지 않을 때만 로컬 넓은 검사가 같은 슬롯에서 돌아요(`batch.rs:1196-1205`).
- 보유 기록의 `kind`는 슬롯을 잡는 순간 한 번 써요: 기다렸으면 `queued`, 바로 얻었으면 `acquired`(`src/heavy_slot.rs:4498`)이고 그 뒤 바뀌지 않아요. `queued`는 "아직 줄 서 있다"가 아니라 "기다린 끝에 얻었다"는 뜻이에요.
- 카드가 적은 관찰과 맞아요: 2026-12-17 01:08~02:05 KST의 배치(게이트 run 49843615854가 끝난 뒤에도 기록은 `queued`, held 2872초, `stalled true`)와 mo.ai.kr의 03:23 KST 기록(넓은 검사는 01:26~01:51에 끝났는데 기록은 7163초 `queued·stalled`).

바꾸려는 것: 배치가 로컬에서 검사하지 않는 동안에는 슬롯을 돌려주고, 다시 로컬 검사가 필요하면 앞자리로 다시 받아요. 그리고 보유 기록이 지금 무엇을 하는 중인지를 따로 적어서 상태가 실제와 어긋나 보이지 않게 해요.

결정이 필요해요(사용자): 이것은 승인된 SPEC-20261206-batch-landing-reuse REQ-3("배치가 끝날 때까지 쥐고 있어서 각 검사가 같은 슬롯을 물려받는다")을 바꿔요. 슬롯을 놓으면 같은 배치의 다음 로컬 검사가 앞자리라도 한 번 더 줄을 서야 해요.

## Docs

`moai heavy-slot-status`의 보유 항목에 `phase`가 더해져요: `checking`(검사 명령이 도는 중), `waiting_remote`(원격 게이트를 기다리는 중), `landing`(검사 없이 랜딩·정리 중). 랜딩 배치는 검사가 없는 동안 슬롯을 놓으니, 위 두 단계의 보유는 목록에 나타나지 않아요. 호출자가 `phase`를 쓰지 않은 기록(다른 빌드)은 지금처럼 읽어요.

## Non-goals

- 슬롯 개수, 부하 문턱, CPU 여유 규칙, 앞자리 규칙 자체를 바꾸지 않아요.
- `check affected`와 `check fast`의 슬롯 동작을 바꾸지 않아요(한 검사 명령이 도는 동안은 슬롯을 쥐는 것이 맞아요).
- 보유 기록의 `kind`(`queued`·`acquired`) 값의 뜻을 바꾸지 않아요. 지금 무엇을 하는 중인지는 새 키 `phase`가 말해요.
- 죽은 홀더의 슬롯을 되찾는 기존 경로를 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a landing batch has no local check running (its compile check is done and it waits for the remote gate, or its heads are landing), the batch shall hold no heavy slot.
- REQ-2 (REQ-1): IF the slot cannot be taken again when a later local check needs it, THEN the batch shall refuse that check as `check_not_started` and land nothing further.
- REQ-3: When a batch needs a local check after it gave its slot back, the batch shall queue for the slot at the leader's front place. · failure: none — a slot that cannot be taken again is REQ-2's refusal
- REQ-4: When a holder writes its slot record, the holder shall state the phase of its work in the record. · failure: none — a record write that fails leaves the record as before, as it does today
- REQ-5: When `heavy-slot-status` reads a record without a phase, the status shall report it as it does today. · failure: none — an absent key reads as the earlier record
- REQ-6: When the holder of a slot has ended its check and its process still lives, the status shall not count that record as a running check. · failure: none — a record whose state cannot be read stays listed as held, as it is today

## Acceptance

- AC-1 (REQ-1): 게이트가 답한 배치(초록)가 컴파일 검사 뒤 랜딩 끝까지 슬롯을 쥐지 않아요(슬롯 폴더에서 `land-batch` 기록이 사라진 것을 이음새로 확인) · verify: `cargo nextest run --offline --locked --test card -E 'test(=card_land_gate_cli::land_gate_green_holds_no_slot_while_the_gate_runs)'`
- AC-2 (REQ-3): 게이트가 답하지 않아 로컬 넓은 검사가 필요하면 앞자리로 다시 받아서 검사가 돌아요 · verify: `cargo nextest run --offline --locked --test card -E 'test(=card_land_gate_cli::land_gate_fallback_takes_the_slot_again_for_the_local_check)'`
- AC-3 (REQ-2): 다시 받지 못하면 `check_not_started`로 거절하고 아무 머리도 랜딩하지 않아요 · verify: `cargo nextest run --offline --locked --test card -E 'test(=card_land_gate_cli::land_gate_fallback_refuses_when_the_slot_cannot_be_taken_again)'`
- AC-4 (REQ-4, REQ-5): 새 기록은 `phase`를 담고, `phase`가 없는 기록은 지금과 같이 읽어요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=heavy_slot::phase_tests::a_record_states_its_phase_and_an_old_record_without_one_reads_as_before)'`
- AC-5 (REQ-6): 검사가 끝났는데 프로세스가 남은 기록은 검사 보유로 세지 않아요(픽스처) · verify: `cargo nextest run --offline --locked --lib -E 'test(=heavy_slot::phase_tests::status_never_counts_an_ended_check_as_held)'`
- AC-6 (REQ-1): 카드 체크가 `result=PASS`예요 · verify: `moai check affected --card <base>..<head>`

## Scope

- write: `src/heavy_slot.rs`, `src/card/land/batch.rs`, `src/card/land/batch/precompile.rs`, `src/card/land/ci_gate.rs` (한 줄 콜백: 푸시 뒤 대기 직전에만 슬롯을 돌려줘요), `.moai/specs/SPEC-20261218-batch-slot-idle-release/`
- read-only: `src/check_affected.rs`, `src/check_fast.rs`, `.moai/specs/SPEC-20261206-batch-landing-reuse/spec.md`
- forbidden: 슬롯 개수·부하·CPU 규칙 변경, 다른 호출자(`check affected`, `check fast`)의 슬롯 동작 변경, 기존 단언 삭제나 완화

## Plan

1. 이음새와 실패하는 테스트: `Checker`가 슬롯을 놓는 지점과 다시 받는 지점을 이음새로 갖게 하고 AC-1~AC-3을 먼저 빨갛게 만들어요. 기록의 `phase`와 `status` 읽기 테스트(AC-4, AC-5)도 먼저 써요.
2. `heavy_slot.rs`: 기록에 `phase`를 쓰고(`write_record`·`patch_record`), `status`가 읽어서 목록에 보여요. 검사가 끝난 기록은 보유로 세지 않아요.
3. `batch.rs`·`precompile.rs`: 컴파일 검사가 끝나면 슬롯을 놓고, 게이트가 답하지 않을 때와 안전한 재시도가 필요할 때만 앞자리로 다시 받아요. `finish`의 마지막 놓기는 그대로 둬요.
4. guard mutant(놓기 제거, 다시 받기 제거, 다시 받기 실패를 통과로 처리, `phase` 쓰기 제거)를 돌려 각 테스트가 빨개지는지 확인해요.
5. `## Result`를 채우고 READY를 써요.

## Risks

- 슬롯을 놓았다가 다시 받는 사이에 다른 호출자가 슬롯을 잡을 수 있어요. 게이트가 답하지 않는 드문 경우에는 앞자리여도 그만큼 기다려요. 지금은 배치가 쥐고 있어서 그 대기가 없어요.
- 다시 받는 호출이 부하 문턱(load 1m)에 걸리면 이미 컴파일 검사까지 끝난 배치가 로컬 검사 앞에서 `busy`로 거절될 수 있어요(REQ-2가 이것을 `check_not_started`로 처리해요).
- 이 SPEC은 `src/card/land`(tier 2 바닥) 변경을 담아요. 독립 감사가 필요해요.
- 로컬에서는 GitHub 게이트 경로를 실제로 돌려 볼 수 없어요. 게이트 분기는 이음새 테스트로 확인하고, 실제 효과는 다음 랜딩 배치의 보유 기록으로 확인해요(관측 전에는 효과를 주장하지 않아요).

## Interview

- Q1: 검사하지 않는 동안 슬롯을 돌려줄지(선택지 1), 기록만 바로잡고 슬롯은 배치 끝까지 쥘지(선택지 2), 보류할지(선택지 3) → A: 선택지 1 승인, SPEC 1판 그대로 (2026-12-18 11:51 KST, 사용자. 리더 노트 15712). SPEC-20261206-batch-landing-reuse REQ-3 변경이 승인 범위에 들어 있어요.

## Result

- 구현: `src/heavy_slot.rs`가 슬롯 기록에 `phase`(`checking`)를 쓰고 `status`가 읽어요. `phase`가 없는 옛 기록은 지금과 같이 읽어요. `src/card/land/batch.rs`는 컴파일 검사가 끝나면 슬롯을 돌려주고, 게이트가 답하지 않아 로컬 넓은 검사가 필요할 때만 앞자리로 다시 받아요. `src/card/land/ci_gate.rs`의 `before_wait` 콜백은 푸시 뒤 대기 직전에만 슬롯을 돌려줘요.
- 테스트(AC-1~AC-5): `land_gate_green_holds_no_slot_while_the_gate_runs`, `land_gate_fallback_takes_the_slot_again_for_the_local_check`, `land_gate_fallback_refuses_when_the_slot_cannot_be_taken_again`, `phase_tests::a_record_states_its_phase_and_an_old_record_without_one_reads_as_before`, `phase_tests::status_never_counts_an_ended_check_as_held`. `tests/heavy_slot_share_cli.rs`의 키 집합 핀은 `phase`를 이름으로 더 좁게 고정했어요(기존 단언을 약하게 하지 않았어요).
- 카드 체크(AC-6): `moai check affected --card <base>..<head>`가 `result=PASS`예요. `diff_check`·`fmt`·`ledger`·`clippy`·`windows_clippy`·`test` 단계가 모두 exit 0이에요. Windows 테스트 실행은 Mac에서 주장하지 않아요(`windows_clippy`는 컴파일 검사까지예요).
- 확인하지 않은 것: GitHub 게이트 경로는 로컬에서 돌려 볼 수 없어요. 효과는 다음 랜딩 배치의 슬롯 기록(`phase`, 점유 시간)으로 관측하기 전까지 주장하지 않아요.
