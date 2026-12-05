---
id: SPEC-20261205-heavy-slot-guards
title: "무거운 작업 슬롯: 측정, 자기 대기 금지, 붙잡는 시간 상한, 감지·표시, 짧은 실행 칸, CPU를 보는 슬롯 수, sccache 자동 적용"
status: approved
revision: 1
created: 2026-12-05
branch: spec/heavy-slot-guards-20261205
approval: {by: user, at: 2026-12-05, basis: "리더 결정 노트 13007(사용자 직접 승인): 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 REQ 8개 항목(측정·자기 대기 금지·붙잡는 시간 상한·감지 표시·짧은 실행 전용 칸·CPU를 보는 슬롯 수·sccache 자동 적용·무변화)과 다섯 슬라이스(S1→S5)와 제안 기준값(D-1~D-6)을 담았고, 보완 두 가지(flow-measure의 대기 p50/p90, 마지막 슬라이스 READY의 p90 521초 비교)를 함께 넣었어요. 보완으로 다이제스트가 바뀌면 작성 레인이 새 다이제스트로 승인 기록을 남긴다고 노트 13007이 정해요. 이 다이제스트는 보완을 반영한 개정 1의 실측값이에요.", digest: "sha256:088d0664ba2a94eebd2c03d2f254c7b8372ca10095fb7be26496da2fc3f081a7"}
---

# 무거운 작업 슬롯: 측정, 자기 대기 금지, 붙잡는 시간 상한, 감지·표시, 짧은 실행 칸, CPU를 보는 슬롯 수, sccache 자동 적용

## Intent

사용자 직접 지시(2026-12-05): "모두 해결하고 이런 문제가 다시 발생하지 않도록 로직을 개선해라". 사건: C-799의 `moai heavy-slot-acquire --name agent-aaron --max 2 -- cargo test --locked --test card land_batch`가 3시간 넘게 slot-1을 쥐었고, 테스트 픽스처 안의 `moai card land-batch`(임시 HOME)가 자기 slot-0을 쥔 채 같은 waiting 줄에 다시 서서 자기를 기다렸어요(CPU 0%, 자식 없음). `--max 2` 아래 모든 레인이 slot-0 하나로 줄을 섰고 랜딩 11건이 멈췄어요. 오늘 코드는 죽은 pid의 슬롯만 정리하고 살아 있지만 멈춘 실행은 알아채지 못해요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- `src/heavy_slot.rs`: 슬롯 파일 프로토콜과 waiting 큐가 있는 곳 — 죽은 pid 정리(17·2040행)만 있고 살아 있는 멈춤은 모른다.
- `.config/nextest.toml`: slow-timeout·terminate-after가 없다.
- `~/.moai/reports/moai-adk/heavy-slot-survey-2026-12-05.md`: 사용자 선택(노트 13001)의 전수 조사 보고서.
- `moai flow-measure`: 카드 흐름의 P50·P90을 재는 명령 — REQ-1의 슬롯 기록을 읽게 확장한다.

## Non-goals

- 다른 프로세스(내 자식이 아닌 것)를 멈추는 경로를 만들지 않는다.
- 슬롯 파일 프로토콜(파일 형식·waiting 큐 규칙)을 바꾸지 않는다.
- 거절된 슬롯의 cargo 금지(REQ-7 of SPEC-20261125-check-affected-exit-code)와 one-slot 규칙(C-703)을 약하게 하지 않는다.

## Requirements

- REQ-1 (S1 measurement): a slot acquisition shall record the seconds it waited, the seconds its holder has held it, and the acquisition kind (inherited, acquired, queued) · failure: none — the inherited, at-once and queued forms read apart in the summary and the status, and `moai flow-measure` shall turn the slot records into the wait p50 and p90 (user supplement, note 13007).
- REQ-2 (S2a self-wait ban): a process that already holds a slot of the same slot folder or a child that inherited MOAI_HEAVY_SLOT_FD from such an ancestor shall re-acquire the same folder without queueing and reuse that slot · failure: none — a test that reproduces the deadlock pins it.
- REQ-3 (S2b hold-time cap): heavy-slot-acquire shall cap its own child process group only at a hold-time limit (45 minutes by default, `--max-hold` adjusts) · failure: none — past the cap it stops that group with TERM then KILL, returns the slot, and leaves an exit code and `held over cap`; no other process is touched.
- REQ-4 (S2c detection and display): a waiter shall show the holder's name, command and held seconds on one line · failure: none — heavy-slot status marks a long-held slot as a stalled candidate; the stalled test is D-3.
- REQ-5 (S3 short-run slots): one or two slots shall stay reserved for short runs, so a short run does not queue behind a long one · failure: none — what a short run is, is D-2.
- REQ-6 (S4 CPU-aware slot count): a new long run shall wait at most 5 minutes when the slots are nearly full · failure: none — the slot count grows when the CPU is idle (+2 proposed); the cap is D-5.
- REQ-7 (S5 sccache automatically): the slot system shall apply the 2026-11-22 user decision's sccache automatically · failure: none — release, audit-prep and the fake-CC tests are excluded (D-6).
- REQ-8 (unchanged): everything this SPEC does not touch — the slot file protocol, the refused-slot cargo ban of the exit-code SPEC, the one-slot rule, the dead-pid cleanup — shall stay exactly as before · failure: none.

## Acceptance

- AC-1 (REQ-1): 대기·쥔 초와 종류가 summary.txt의 slot_wait=와 heavy-slot status에 나타나고 `moai flow-measure`가 슬롯 기록으로 대기 p50·p90을 출력한다 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli --test heavy_slot_status_cli`와 `moai flow-measure`
- AC-2 (REQ-2): 자기 대기 교착이 재현 테스트로 고정되고 큐 없이 재사용된다 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-3 (REQ-3): throwaway에서 멈춘 자식이 상한에 멈추고 다른 프로세스는 그대로이며 슬롯이 반환된다 · verify: 위험 경로 실측 — READY에 명령·관찰·exit 코드 기록
- AC-4 (REQ-4): status의 stalled 표시와 대기 쪽 한 줄 · verify: `cargo nextest run --locked --offline --test heavy_slot_status_cli`
- AC-5 (REQ-5): 짧은 실행이 긴 실행을 건너뛴다 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-6 (REQ-6): CPU 상태에 따른 슬롯 수 변동과 5분 대기 상한 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-7 (REQ-7): sccache 적용과 제외 목록 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli`
- AC-8: 위험 경로(프로세스 그룹 멈춤·슬롯 파일)는 throwaway에서만 도는 것을 READY 실측이 보여 준다 · verify: READY에 명령·관찰 기록.

## Scope

- write: 슬라이스 시작 시 `card scope`로 확정한다. 초안 범위: `src/heavy_slot.rs`, `src/check_affected.rs`, `tests/heavy_slot_cli.rs`, `tests/heavy_slot_status_cli.rs`, `tests/check_affected_exit_code.rs`, `.config/nextest.toml`, 슬라이스가 요구하는 스킬·문서 파일.
- read-only: 슬롯 폴더의 다른 레인 기록, 레저.

## Plan

1. S1 측정 — REQ-1, AC-1.
2. S2 멈춤·자기 대기 — REQ-2, REQ-3, REQ-4, AC-2, AC-3, AC-4.
3. S3 짧은 실행 전용 칸 — REQ-5, AC-5.
4. S4 CPU를 보는 슬롯 수 — REQ-6, AC-6.
5. S5 sccache 자동 적용 — REQ-7, AC-7. S5의 READY는 슬라이스 기록으로 잰 대기 p90을 2026-12-05 기준 521초와 비교해 보여 준다(사용자 보완, 노트 13007).

## Risks

- REQ-3의 프로세스 그룹 멈춤은 위험 경로다: throwaway에서만 도는 것을 READY 실측이 보여 준다(AC-8), 실제 HOME·다른 프로세스·다른 레인의 슬롯은 만지지 않는다.
- CPU를 보는 슬롯 수(REQ-6)는 부하 측정의 흔들림이 슬롯 수를 흔들 수 있다 — 상한(D-5)이 흔들림을 묶는다.
- 짧은 실행 판정(D-2)이 넓으면 긴 실행이 전용 칸을 훔친다 — 판정은 보수적으로 둔다.

## Interview

- Q1: SPEC-20261205-heavy-slot-guards를 승인하시겠어요? 슬라이스 S1~S5와 제안 기준값(상한 45분, 짧은 실행 판정, stalled 판정, 칸 1~2개, CPU +2, 새 긴 실행 최대 5분 대기, sccache 제외 목록)을 담았어요. → A: **승인 (추천)** — 기준값 그대로(사용자 2026-12-05, 결정 노트 13007).
- Q2: 승인 질문에 함께 적은 보완 두 가지는요? → A: SPEC에 넣어요 — (a) REQ-1/AC-1에 flow-measure가 슬롯 기록으로 대기 p50/p90을 낸다, (b) 마지막 슬라이스 READY에 그 기록으로 잰 대기 p90을 오늘 기준 521초와 비교. 보완으로 다이제스트가 바뀌면 작성 레인이 새 다이제스트로 승인 기록을 남긴다(리더는 기록하지 않음)(결정 노트 13007).

## Decisions

- D-1: 붙잡는 시간 상한 기본 **45분**, `--max-hold`로 조정.
- D-2: 짧은 실행의 판정 — 단일 filterset의 nextest 실행, 단일 `--help`·fmt·clippy 같은 도구 호출, 선언된 checks 한 항목.
- D-3: stalled 판정 기준 — pid 살아 + CPU 0% + 살아 있는 자식 없음 + 쥔 시간 30분 초과.
- D-4: 짧은 실행 전용 칸 수 — 1~2개.
- D-5: CPU 보는 슬롯 수 — 놀면 +2, 늘린 상한은 기본 +4 이내, 거의 다 쓰이면 새 긴 실행 최대 5분 대기.
- D-6: sccache 제외 목록 — release, audit-prep, 가짜 CC 테스트(2026-11-22 결정의 목록 그대로).
