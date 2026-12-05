# SPEC-20261205-heavy-slot-guards

## Summary

- Requirement: 무거운 작업 슬롯이 살아 있지만 멈춘 실행 때문에 몇 시간 붙잡히지 못하게 한다 — 측정·자기 대기 금지·붙잡는 시간 상한·감지와 표시·짧은 실행 전용 칸·CPU를 보는 슬롯 수·sccache 자동 적용.
- Status: 초안 (draft) — 슬라이스 S1~S5와 기준값은 승인 대상이다.
- Date: 2026-12-05 · Card: C-803 · Author draft: agent-aaron

## Background

- 사건(2026-12-05): C-799의 `moai heavy-slot-acquire --name agent-aaron --max 2 -- cargo test --locked --test card land_batch`가 3시간 넘게 slot-1을 쥐었어요. 테스트 픽스처 안의 `moai card land-batch`(임시 HOME)가 자기 slot-0을 쥔 채 같은 waiting 줄에 다시 서서 자기를 기다렸어요(CPU 0%, 자식 없음). `--max 2` 아래 모든 레인이 slot-0 하나로 줄을 섰고 랜딩 11건이 멈췄어요.
- 오늘 코드의 구멍: 죽은 pid의 슬롯만 정리하고(src/heavy_slot.rs), 살아 있지만 멈춘 실행은 알아채지 못해요. 일반 cargo test에는 시간 제한이 없고 .config/nextest.toml에도 slow-timeout·terminate-after가 없어요.
- 사용자 지시(2026-12-05): "모두 해결하고 이런 문제가 다시 발생하지 않도록 로직을 개선해라" · 사용자 선택(노트 13001): 무거운 슬롯 시스템 로직 전수 조사 후 개선 — 조사 보고서 `~/.moai/reports/moai-adk/heavy-slot-survey-2026-12-05.md`.
- 선행 결정: sccache(2026-11-22 사용자 결정, 다음 메모리 인덱스의 sccache 항목들), one-slot 규칙(C-703, 2026-12-03), REQ-7 cargo 금지 계약(SPEC-20261125-check-affected-exit-code).

## Requirements (draft — 승인 대기)

- REQ-1 (S1 측정): 슬롯 acquire가 대기 초·쥔 초·획득 종류(inherited·acquired·queued)를 기록한다 · failure: none — 상속·즉시·대기가 summary와 status에서 구분되어 읽힌다. `moai flow-measure`는 슬롯 기록을 읽어 대기 시간의 p50·p90을 낸다(사용자 보완, 노트 13007).
- REQ-2 (S2a 자기 대기 금지): 같은 슬롯 폴더의 슬롯을 이미 쥔 프로세스, 또는 그 조상에서 MOAI_HEAVY_SLOT_FD를 물려받은 자식이 같은 폴더에 다시 acquire하면 줄을 서지 않고 그 슬롯을 그대로 쓴다 · failure: none — 교착을 재현하는 테스트가 이 동작을 고정한다.
- REQ-3 (S2b 붙잡는 시간 상한): heavy-slot-acquire가 **자기 자식 프로세스 그룹에만** 상한(기본 45분 제안, `--max-hold`로 조정)을 두고, 넘으면 그 자식 그룹만 TERM→KILL로 멈추고 슬롯을 반환한다 · exit 코드와 `held over cap`를 남긴다 · failure: none — 다른 프로세스는 건드리지 않는다.
- REQ-4 (S2c 감지·표시): 기다리는 쪽이 슬롯을 쥔 쪽의 이름·명령·쥔 시간을 한 줄로 보여 주고, heavy-slot status가 오래 쥔 슬롯을 stalled 후보로 표시한다 · failure: none — stalled 판정 기준은 D-3(승인 대상).
- REQ-5 (S3 짧은 실행 전용 칸): 슬롯 1~2개를 짧은 실행 전용 칸으로 둬서 짧은 실행이 긴 실행 뒤에 줄 서지 않게 한다 · failure: none — 짧은 실행의 판정 기준은 D-2(승인 대상).
- REQ-6 (S4 CPU를 보는 슬롯 수): CPU가 놀면 슬롯 수를 늘리고(+2 제안), 거의 다 쓰이면 새 긴 실행은 최대 5분만 대기한다 · failure: none — 슬롯 한도는 D-5(승인 대상).
- REQ-7 (S5 sccache 자동 적용): 2026-11-22 사용자 결정의 sccache 적용을 슬롯 시스템이 자동으로 해 준다 · failure: none — release·audit-prep·가짜 CC 테스트는 제외(D-6).
- REQ-8 (무변화): 이 SPEC이 만지지 않는 것 — 슬롯 파일 프로토콜, 거절된 슬롯의 cargo 금지(REQ-7 of SPEC-20261125-check-affected-exit-code), one-slot 규칙, 죽은 pid 정리 — 은 그대로 둔다 · failure: none.

## Acceptance (초안)

- AC-1 (REQ-1): 대기·쥔 초와 종류가 summary.txt의 slot_wait=와 heavy-slot status에 나타난다 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli --test heavy_slot_status_cli` 및 `moai flow-measure`가 슬롯 기록으로 대기 p50·p90을 출력한다(사용자 보완, 노트 13007)
- AC-2 (REQ-2): 자기 대기 교착이 재현 테스트로 고정되고 큐 없이 재사용된다 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-3 (REQ-3): throwaway에서 멈춘 자식이 상한에 멈추고, 다른 프로세스는 그대로이며, 슬롯이 반환된다 · verify: 위험 경로 실측 — READY에 명령·관찰 기록
- AC-4 (REQ-4): status의 stalled 표시와 대기 쪽 한 줄 · verify: `cargo nextest run --locked --offline --test heavy_slot_status_cli`
- AC-5 (REQ-5): 짧은 실행이 긴 실행을 건너뛴다 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-6 (REQ-6): CPU 상태에 따른 슬롯 수 변동과 5분 대기 상한 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-7 (REQ-7): sccache 적용과 제외 목록 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-8: 위험 경로(프로세스 그룹 멈춤·슬롯 파일)는 throwaway에서만 도는 것을 READY 실측이 보여 준다 · verify: READY에 명령·관찰·exit 코드 기록.

## Decisions (모두 승인 대상 — 제안값)

- D-1: 붙잡는 시간 상한 기본 **45분**, `--max-hold`로 조정.
- D-2: 짧은 실행의 판정 — 제안: 단일 filterset의 nextest 실행, 단일 `--help`·fmt·clippy 같은 도구 호출, 선언된 checks 한 항목.
- D-3: stalled 판정 기준 — 제안: pid 살아 + CPU 0% + 살아 있는 자식 없음 + 쥔 시간 30분 초과.
- D-4: 짧은 실행 전용 칸 수 — 제안: 1~2개.
- D-5: CPU 보는 슬롯 수 — 제안: 놀면 +2, 늘린 상한은 기본 +4 이내, 거의 다 쓰이면 새 긴 실행 최대 5분 대기.
- D-6: sccache 제외 목록 — release, audit-prep, 가짜 CC 테스트(2026-11-22 결정의 목록 그대로).

## Slices (승인 뒤 순서)

1. S1 측정 — REQ-1, AC-1.
2. S2 멈춤·자기 대기 — REQ-2, REQ-3, REQ-4, AC-2, AC-3, AC-4.
3. S3 짧은 실행 전용 칸 — REQ-5, AC-5.
4. S4 CPU를 보는 슬롯 수 — REQ-6, AC-6.
5. S5 sccache 자동 적용 — REQ-7, AC-7. S5의 READY는 슬라이스 기록으로 잰 대기 p90을 2026-12-05 기준 521초와 비교해 보여 준다(사용자 보완, 노트 13007).

## Scope

- write: 슬라이스 시작 시 `card scope`로 확정한다. 초안 범위: `src/heavy_slot.rs`, `src/check_affected.rs`, `tests/heavy_slot_cli.rs`, `tests/heavy_slot_status_cli.rs`, `tests/check_affected_exit_code.rs`, `.config/nextest.toml`, 슬라이스가 요구하는 스킬·문서 파일.

## Notes

- 위험 경로(tier 2): REQ-3의 프로세스 그룹 멈춤과 슬롯 파일 다룸은 throwaway에서만 도는 것을 READY 실측이 보여 준다(AC-8). 실제 HOME·다른 프로세스·다른 레인의 슬롯은 만지지 않는다.
- 교착 사건의 자기 대기 경로(REQ-2)는 S1 랜딩이 먼저여도 테스트 픽스처 재현으로 단독 검증 가능하다.
