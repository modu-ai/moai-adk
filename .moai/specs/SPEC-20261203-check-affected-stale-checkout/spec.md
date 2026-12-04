---
id: SPEC-20261203-check-affected-stale-checkout
title: "check affected ends STALE when the checkout moves mid-run"
status: approved
revision: 1
created: 2026-12-03
approval: {by: user, at: 2026-12-03, basis: "실행 중 체크아웃 이동 시 남은 단계를 멈춰 result=STALE로 끝내고, 시작 불일치 거절을 테스트로 고정하는 설계 승인 질문에 대한 사용자 선택: 승인", digest: "sha256:a277ec69df7cbc2ccf7a6e544913878bed3ffeca1b225fc9e689ced8f717996f"}
---

# check affected ends STALE when the checkout moves mid-run

## Interview

- Q1: 실행 중 체크아웃 이동 시 남은 단계를 멈춰 result=STALE로 끝내고, 시작 불일치 거절을 "단계 로그 없음"까지 테스트로 고정하는 이 방향으로 갈까요? → A: "승인"(사용자 2026-12-03, 리더 세션 선택). 기록 전 digest 재출력으로 sha256:a277ec69df7cbc2ccf7a6e544913878bed3ffeca1b225fc9e689ced8f717996f 일치 확인. 리더 지시 추가: 단계 경계 STALE 게이트는 새 가드이고 AC-1의 테스트가 그 가드 테스트이므로, READY에 `guard-mutant: none`이 아니라 실제 뮤턴트 줄을 넣는다.

## Intent

2026-12-02의 랜딩 작업에서 `check affected`가 도는 동안 같은 워크트리의 체크아웃이 움직였고, 그 실행은 움직인 뒤의 트리를 검사해 PASS를 내렸습니다. 움직인 트리 위의 증거는 무효라는 사용자 결정(2026-12-03)에 따라, 실행 도중 체크아웃 HEAD가 움직이면 남은 단계를 멈추고 결과를 PASS도 FAIL도 아닌 STALE로 끝내야 합니다. 또 실행이 시작될 때 범위의 head와 체크아웃 HEAD가 다르면 오늘 이미 거절하지만, 그 거절을 단계 로그가 없는 상태로 고정하는 테스트가 없었습니다.

## Docs

none: 검사 도구 자체의 판정 변경이고, 정상 실행(체크아웃이 움직이지 않는 실행)의 결과는 오늘과 같습니다. 움직인 실행은 이제 STALE로 끝나므로 영수증 인용이 거절됩니다.

## Non-goals

- 워크트리의 커밋되지 않은 변경(더티 상태) 감지는 이 SPEC의 범위가 아니에요. 시작 시의 더티 거절은 오늘 그대로고, 실행 중 더티 변화는 별도 카드가 판단합니다.
- 이미 실행된 단계의 로그를 지우지 않아요. STALE 실행의 로그는 남아 무엇까지 돌았는지 보여 줍니다.
- STALE을 다시 실행해 주는 기능은 없어요. 다시 실행은 사람이 합니다.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the checkout HEAD differs from the run's starting HEAD at any step boundary after the first step, `check affected` shall stop before the remaining steps and end with result STALE.
- REQ-2 (REQ-1): IF the checkout moves mid-run, THEN the summary line and the JSON answer shall carry result=STALE and stopped_at=checkout_moved in place of PASS and FAIL.
- REQ-3: When the checkout HEAD differs from the range's head at start, `check affected` shall refuse before running any step and write no step log into the output folder. · failure: none — the refusal restates today's behavior and the test pins it.
- REQ-4: A run whose checkout never moves shall end exactly as today (PASS with its stopped_at, or FAIL with its step exits). · failure: none — a preservation rule has no failure step.

## Acceptance

- AC-1 (REQ-1, REQ-2): a temporary repository's run has its checkout moved after the first step log appears (progress-bound, not a bare sleep), and the run ends with result=STALE and stopped_at=checkout_moved. · verify: `cargo test --locked --test check_affected_modes_cli a_run_whose_checkout_moves_mid_run_ends_stale`
- AC-2 (REQ-3): a run whose range head is not the checkout HEAD is refused with today's message and the output folder holds no step log. · verify: `cargo test --locked --test check_affected_modes_cli a_start_head_mismatch_refuses_before_any_step_log`
- AC-3 (REQ-4): the summary-line and JSON parser tests keep passing with STALE added as its own result value. · verify: `cargo test --locked --lib summary_line_checks`
- AC-4 (REQ-1..REQ-4): the card receipt passes on the final head. · verify: `moai check affected --card 418a3b062ee2d3b2c5ae11cd886bb6f15ab2da3d..HEAD`

## Scope

- write: `src/check_affected.rs`
- write: `tests/check_affected_modes_cli.rs`
- write: `.moai/specs/` (this SPEC)
- read-only: the running lanes' worktrees (the void-run evidence of 2026-12-02 is described in the card, never re-run here)

## Plan

1. Commit this SPEC on the branch first; link it to the card; ask the approval through the leader.
2. Add the step-boundary head guard in `run_measured`'s step loop: re-read `rev-parse HEAD` after each step; on change set `stopped_at=checkout_moved`, stop the remaining steps, and stamp result=STALE in the summary line and the JSON.
3. Add the two tests of AC-1 and AC-2 to `tests/check_affected_modes_cli.rs` (AC-1 bound by the first step log's appearance; AC-2 asserting the empty output folder).
4. Extend the summary-line and JSON parser tests with the STALE value (AC-3).
5. Run the AC gates, `cargo fmt`, `cargo clippy`, then `moai check affected --card 418a3b062ee2d3b2c5ae11cd886bb6f15ab2da3d..HEAD` on the final head; READY.

## Risks

- The step-boundary guard adds one `rev-parse HEAD` per step: a few milliseconds per step against an hour-long run.
- A false STALE (the detector moving HEAD itself) would void real evidence; the detector never checks out inside the run's repo — the only HEAD writer is a person or another session, which is exactly the case STALE must catch.
- STALE is a new result value: tools that parse `result=PASS|FAIL` (the READY gate, `card submit`'s receipt reuse) must treat STALE as not-PASS. The READY-note gate already requires the exact `result=PASS` line, so a STALE receipt is refused as not-PASS without new code.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The run stops at the first step boundary after the move (remaining steps skipped, `stopped_at=checkout_moved`, result=STALE) instead of running everything and stamping STALE at the end. | the user's order voids a run whose tree moved; the steps after the move waste an hour on evidence nobody may cite | run-to-end stamping in a later card |
| D-2 | Only the checkout HEAD move makes STALE; uncommitted work-tree changes mid-run stay outside this SPEC. | the card's title and criterion name the checkout HEAD move | a later card adds the dirty guard |
| D-3 | The start-mismatch refusal keeps today's message byte-identical; the new test only pins it and the empty output folder. | the refusal text is quoted by lanes and cards today | none needed |
