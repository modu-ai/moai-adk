---
id: SPEC-20261218-cleanup-sizing
title: "청소 실행기의 sweep을 한 번만 돌리기"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 11:37 KST): '승인 (Recommended)' — SPEC 1판 그대로(sweep을 정리 실행당 1회, 워크트리 제거·배포는 범위 밖)", digest: "sha256:070885bf6b04a39fb430de34e9ecd2f3bfb598a1db628f5370fcfd12f1b7149b"}
---

# 청소 실행기의 sweep을 한 번만 돌리기

## Intent

랜딩과 `card finish`가 쓰기를 마친 뒤 청소 실행기(`card::cleanup::run_pending`)가 미결 청소 요청을 전부 돌려요. 요청 하나마다 `worktree_cleanup::run`이 카드 자신의 워크트리 정리(own-card pass)와 보존 폴더 전체를 훑는 sweep 패스(`sweep_pass`)를 모두 돌려요. sweep은 `claude_place_only`·`trim_place` 계획이라 `.claude/worktrees/`의 모든 워크트리를 열거하고, trim 후보마다 크기를 재요(`worktree_gc::plan_settled`의 `bytes_under`). 이 저장소에는 워크트리가 1,183개라 한 번에 약 70초가 걸리고, 요청이 N개면 N번 돌아서 한 번의 랜딩·finish가 3~5분 멈춰요(리더 실측 2026-12-17). 보존 사유로 미결에 남은 요청은 다음 finish·랜딩마다 다시 돌아 지연이 쌓여요.

이 SPEC은 sweep을 요청마다가 아니라 한 번의 실행(run)마다 한 번만 돌리게 해요. 카드 자신의 워크트리 정리는 요청마다 그대로 돌아요: 그 계획은 `Pace.only`로 카드의 워크트리에 묶여 있고, 계획이 `skip`으로 정한 후보는 크기를 재지 않아요(`src/worktree_gc.rs`의 `plan_settled`, 이 워크트리 팁에서 읽음). 그래서 N개 요청의 지연은 sweep N번에서 sweep 1번으로 줄어요. 변경 경로(`src/card/`, `src/worktree_cleanup.rs`)는 삭제를 다루는 tier 2 층위라 이 SPEC의 승인이 구현 조건이에요.

## Docs

none: `moai card finish`와 `moai card land`가 청소 뒤 멈추는 시간이 짧아지고, 청소가 지우거나 남기는 것은 그대로예요. 답의 `cleanup` 블록에 `sweep_runs`와 `elapsed_ms` 두 숫자가 더해져요.

## Interview

- Q1: 이 SPEC 1판(REQ-1~7·D-1~D-4)을 승인할까요? → A: 승인 (Recommended) — 리더 채팅 질문 2026-12-18 11:37 KST, USER-DECISION 노트 15707(approval_digest sha256:070885bf6b04a39fb430de34e9ecd2f3bfb598a1db628f5370fcfd12f1b7149b). sweep을 정리 실행당 1회로, 워크트리 제거·배포는 범위 밖.

## Non-goals

- sweep을 별도 주기나 명령으로 떼어내지 않아요(D-1). 랜딩 뒤 빌드 폴더를 줄여 디스크를 비우는 시점이 바뀌어서 따로 승인할 일이에요.
- 보존 사유 3종(`process_in_use`·`file_open_in_use`·`nested_worktree`), 삭제 전 확인, 계획의 digest 규칙은 바꾸지 않아요.
- `bytes_under`의 걷는 방식과 `plan_settled`의 후보 판정은 바꾸지 않아요.
- 카드 자신의 정리(own-card pass)를 여러 요청에 걸쳐 합치지 않아요(D-3).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When one cleanup run takes more than one pending request, the executor shall run the sweep pass once for the whole run, after the last request's own-card pass.
- REQ-2 (REQ-1): IF the sweep pass of the run fails or the open-card names it needs cannot be read, THEN the executor shall report that error in the sweep block and leave every own-card result of the run as it was.
- REQ-3: When the sweep pass runs for a run, the sweep shall leave out of its open-card guard every card whose request that run took. · failure: none — a guard that cannot be read is REQ-2's refusal.
- REQ-4: When a cleanup run ends, the executor shall put the number of sweep passes it ran and its elapsed milliseconds in its answer. · failure: none — read-only numbers of the finished run.
- REQ-5: When a run has run its sweep pass, the executor shall give every request entry that ran an own-card pass the one sweep answer under `cleanup.sweep`. · failure: none — a copy of an answer the run already holds.
- REQ-6: While the own-card plan decides a worktree is `skip`, the plan shall not measure that worktree's size. · failure: none — pins an existing behavior.
- REQ-7: When a verdict starts a cleanup, the executor shall run one own-card pass and one sweep pass as it does today. · failure: none — the path is unchanged.

## Acceptance

- AC-1 (REQ-1): two pending cleanup requests in one run answer `sweep_runs` 1, and the sweep block names no worktree twice · verify: `cargo test --locked --offline --test card_cleanup_outbox_cli several_pending_requests_run_one_sweep`
- AC-2 (REQ-2): a sweep whose open-card names cannot be read carries its `error` while both own-card results stay as they were · verify: `cargo test --locked --offline --test worktree_landing_remove a_failed_sweep_leaves_the_own_card_results`
- AC-3 (REQ-3): a worktree of a card whose request the run took is not held back by `open_card` in the run's sweep · verify: `cargo test --locked --offline --test worktree_landing_remove the_sweep_leaves_the_run_cards_out_of_the_open_guard`
- AC-4 (REQ-4): the answer carries `sweep_runs` and `elapsed_ms` for a run with requests and for a run with none · verify: `cargo test --locked --offline --test card_cleanup_outbox_cli the_answer_carries_the_sweep_count_and_elapsed`
- AC-5 (REQ-5): each request entry's `cleanup.sweep` equals the run's one sweep answer · verify: `cargo test --locked --offline --test card_cleanup_outbox_cli several_pending_requests_run_one_sweep`
- AC-6 (REQ-6): a worktree kept for a size-independent reason (a process in it) with a build folder reports `trim_bytes` 0 · verify: `cargo test --locked --offline --test worktree_landing_remove a_skipped_worktree_is_not_measured`
- AC-7 (REQ-7): the verdict cleanup still answers one own-card pass and one sweep · verify: `cargo test --locked --offline --test worktree_landing_remove`
- AC-8 (REQ-1, REQ-4): `moai card finish` with three pending requests in a temporary project with thirty settled place worktrees answers `sweep_runs` 1, and its wall time before and after is recorded in the Result · verify: `cargo test --locked --offline --test card_cleanup_outbox_cli`

## Scope

- write: `src/card/cleanup.rs`, `src/worktree_cleanup.rs`, `src/card/finish.rs` (only if the call site needs a change), `tests/card_cleanup_outbox_cli.rs`, `tests/worktree_landing_remove.rs`
- read-only: `src/worktree_gc.rs`, `src/worktree_report.rs`, `src/card/land.rs`, `src/card/work.rs` (they call `run_pending` and keep its signature)
- forbidden: `src/worktree_gc.rs` (the plan's decisions, guards and digest), `src/worktree_report.rs` (the sizing walk), the deletion and permission rules of the cleanup plan

## Plan

1. Write the failing tests of AC-1 to AC-6 in `tests/card_cleanup_outbox_cli.rs` and `tests/worktree_landing_remove.rs` (two pending requests, a failing sweep, the open-card guard, the answer numbers, a skipped worktree with a build folder).
2. In `src/worktree_cleanup.rs` split the sweep out of `clean`: `Request` gets a `sweep` mode (`Inline` keeps today's behavior for the verdict, `Deferred` skips the pass), and a public `sweep_once` builds the open-card guard with the run's cards left out and runs `sweep_pass` once.
3. In `src/card/cleanup.rs` run each request with `Deferred`, then call `sweep_once` after the loop, copy its answer into every request entry's `cleanup.sweep`, and add `sweep_runs` and `elapsed_ms` to the answer.
4. Measure before and after with `moai card finish` in a throwaway project: wall time and `sweep_runs` of the old build (read from the fixture's log) and the new build, and record them in the Result.
5. Run `moai spec check`, the affected tests and the card check; write the Result.

## Risks

- The sweep now sees the state after every request's own-card pass instead of between them. That is more accurate, not less; a worktree a request just removed is gone when the sweep lists the folder.
- A request entry's `cleanup.sweep` is a copy of the run's sweep, so a reader that sums `trim_bytes` over entries counts it more than once. The only readers are `wrote()` (a yes/no) and the tests, which read one entry; the answer's top-level `sweep_runs` tells how many passes ran.
- The sweep's permission reference names one card (`worktree-cleanup landing C-<id>`); a run with several cards names the last one. The reference only labels the apply and binds no rule.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The sweep runs once per cleanup run, still inside the run; it is not moved to a separate period or command | The card's four fixes name moving the whole-folder sizing out; the measured cause is the per-request repeat (the sweep is the only whole-folder pass in `clean`, `src/worktree_cleanup.rs` of this tip), and one sweep per run meets "no more than one measurement". A separate period changes when disk is freed after a landing, which the user decides | Call `sweep_pass` inside `clean` again and drop `sweep_once` |
| D-2 | Every request entry carries the run's one sweep answer under `cleanup.sweep` | `cleanup_of` and the tests read `cleanup.sweep` per card; keeping the shape keeps every reader working | Put the sweep only at the answer's top level and update the readers |
| D-3 | The own-card pass stays one per request | Its plan is bound to the card's own worktrees by `Pace.only` and skips measuring `skip` candidates, so it is not the cost; merging passes would change each request's digest and retry rules | none needed: nothing changes |
| D-4 | The answer gains `sweep_runs` and `elapsed_ms` | The run has no way to show how many passes ran; the before and after numbers must come from a moai answer, not a stopwatch | Remove the two fields |

## Result

구현 커밋 `570d692581`. 실행기는 요청마다 own-card 정리만 하고, 장소 sweep은 실행 한 번에 한 번만 돌려요. 답에 `sweep_runs`와 `elapsed_ms`가 있고, own-card 정리를 한 요청 항목마다 같은 sweep 답이 `cleanup.sweep`에 붙어요.

측정 (임시 프로젝트, 장소 워크트리 30개, 미결 요청 3개 · `three_pending_requests_over_thirty_place_worktrees_sweep_once`):
- 이후: `sweep_runs` 1, `elapsed_ms` 1007 (실행 한 번).
- 이전: sweep이 요청마다 돌아서 3번이에요(구조상 N번). 같은 fixture의 이전 시간은 측정하지 않았어요(`not_run`) — 이전 코드에는 `elapsed_ms`가 없어요.
- 실제 저장소(후보 923개): sweep 계획 한 번이 50.4초(`moai worktree-gc-plan --claude-place-only`), 현재 미결 요청은 1개예요.

테스트: `card_cleanup_outbox_cli` 37개 · `worktree_landing_remove` 55개 통과. 가드 뮤턴트 4개 모두 exit 101.

남은 한계(범위 밖): 정리 후보가 있는 sweep은 `src/worktree_gc.rs`의 `apply_settled`가 계획을 다시 세워 크기 측정이 2~3번 더 돌아요. 그 파일은 이 SPEC에서 금지라서 후속 카드 몫이에요.
