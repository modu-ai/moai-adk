---
id: SPEC-20261201-worktree-remove-confirm
title: "Remove landed worktrees under .claude/worktrees through moai with a confirm code"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-02
  basis: "사용자가 리더 대화의 질문에서 직접 고른 답(리더 결정 노트 12206, AskUserQuestion): \"승인 (추천)\", 대상 SPEC-20261201-worktree-remove-confirm revision 1. 질문은 레인 노트 12205의 쉬운 말 문안을 리더가 줄여 물었어요. 레인 agent-luke 가 리더 요청으로 옮겨 적었어요."
  digest: "sha256:19c6e5a6371e52187ed7f8db09ef6130b28d8d63bf9f8ddf3beb58e589ec6533"
---

# Remove landed worktrees under .claude/worktrees through moai with a confirm code

## Intent

2026-12-01 기준 이 저장소의 `.claude/worktrees` 아래 워크트리가 937개까지 쌓였어요. 읽기 실행 `moai worktree-gc-plan /Users/goos/MoAI/moai-adk --integration-ref NeXT` (exit 0)가 전부 `skip`으로 답했어요: `remove` 0, `trim` 0, cap 기준 count 936 · over 911. 리더가 `git worktree remove`를 직접 하면 moai-boundary/git-state 훅이 막고(이 세션 소유 체크아웃이 아니라서), `worktree-gc-plan`/`worktree-gc-apply`는 그 자리에서 빌드 출력만 다뤄요.

이 SPEC은 moai에 지우기 경로를 더해요: 머지돼서 아무도 안 쓰고 안전하다고 증명된 워크트리만 `worktree-remove-plan`이 확인 코드와 함께 목록으로 보여 주고, 사용자가 확인한 뒤 리더가 `worktree-remove-apply`를 그 코드로 돌려 목록만 지워요(`git worktree remove` 무 `--force`, 그다음 `git worktree prune`). 기존 skip 규칙은 전부 그대로 유지하고, 판정에 필요한 사실을 읽을 수 없으면 그 워크트리는 목록에 절대 안 들어가요(닫힘).

지우는 일이라 tier 2로 다뤄요. 개발 중 실제 워크트리는 하나도 지우지 않고, 위험 경로는 임시 저장소의 Rust 테스트에서만 돌아요. 실측 수치는 읽기 실행에서 나온 것이고 측정 단계에서 실제 워크트리나 git 상태를 바꾸지 않았어요.

## Docs

리더가 쓰는 결과물이에요. 흐름은 두 단계예요.

1. 목록 보기: `moai worktree-remove-plan /Users/goos/MoAI/moai-adk --integration-ref NeXT` — 지울 수 있는 워크트리 경로 목록과 `plan_digest`(확인 코드), 바로 복사할 apply 명령줄을 읽기 전용으로 돌려줘요.
2. 사용자가 목록을 확인한 뒤: `moai worktree-remove-apply /Users/goos/MoAI/moai-adk --integration-ref NeXT --plan-digest <코드> --permission-reference <사용자 확인 참조>` — 코드가 현재 상태와 일치할 때만 그 목록을 지우고, 끝에 prune을 한 번 돌려요.

기존 `worktree-gc-plan`/`worktree-gc-apply`, 랜딩 자동 정리의 답은 하나도 안 바뀌어요. 이 계열의 개념(계획 → 확인 코드 → 적용)은 `worktree-gc`, `tidy`, `card guard-repoint`와 같은 가문이에요.

## Interview

- Q1: 어느 SPEC에 쓰나요? → A: 새 SPEC으로 써요. 승인된 SPEC을 개정하면 승인 블록이 빠져 그 SPEC의 다른 카드가 영향을 받아요(레인 결정, 2026-12-01).
- Q2: 워크트리를 지운 뒤 브랜치도 지우나요? → A: 아니요. 브랜치는 남아요. `worktree-gc-apply`가 지금 그렇고 카드 본문도 remove + prune만 이름해요. 브랜치 삭제 선택지는 이 SPEC에 없어요(레인 결정, 2026-12-01, 되돌릴 수 있는 선택).
- Q3: prune은 언제 돌아요? → A: 하나라도 지웠을 때만 그 적용 안에서 한 번 돌아요. 지울 게 없으면 아무것도 하지 않아요(레인 결정, 2026-12-01, 되돌릴 수 있는 선택).

## Non-goals

- 워크트리 브랜치의 삭제.
- `.claude/worktrees` 바로 아래가 아닌 자리(home, project, go, codex 등)의 제거 동작 변경 — 그 자리에는 이미 `worktree-gc-apply`의 remove 경로가 있어요.
- 랜딩 자동 정리(`card land`가 부르는 정리)의 동작 변경.
- 원격 조작(푸시, 릴리스)과의 연동.
- 권한 참조의 실제 권한 검증 — 권한은 호스트 소유이고 참조는 형식만 검증하는 기존 계약을 그대로 따라요.
- 시간 예산(`budget_spent`) 동작의 변경 — 못 본 워크트리는 목록에 안 들어가는 방향을 유지해요.

## Requirements

- REQ-1: When `worktree-remove-plan` runs on a project with `--integration-ref REF`, the plan shall answer a read-only envelope (`writes: false`) that examines only the linked worktrees sitting directly in the primary checkout's `.claude/worktrees/` folder, and whose `remove` entries are exactly those among them that are no fixed slot, are merged into REF, carry no tracked and no untracked change and no ignored file outside the cargo build output, hold no live card reservation by path or by checked-out branch, have no change inside the recent-change window, are not locked or prunable, run no process inside, hold no file open inside, nest no other worktree, are not the current directory, are not an empty worktree inside the keep window, and carry no install folder.
- REQ-2 (REQ-1): IF a qualification fact cannot be established (git failed, the process table or the open-file table is unavailable, the claim ledger is unreadable, the ignored-file census goes over its limit, or the time budget is spent), THEN `worktree-remove-plan` shall answer that worktree `skip` with the named `*_unknown`, `*_unavailable` or `budget_spent` reason and never `remove`.
- REQ-3: When `worktree-remove-plan` answers at least one `remove` entry, the plan shall answer an envelope whose `plan_digest` binds that set (computed only from each entry's path, head, action, reasons and trim paths) and whose `apply` hint is a ready-made `worktree-remove-apply` command line carrying that digest and a `--permission-reference <ref>` placeholder · failure: none — the digest is computed in memory from the listed entries and the plan writes nothing.
- REQ-4: When `worktree-remove-apply` runs, it shall refuse before any write unless the plan it recomputes from the same inputs and flags carries exactly `--plan-digest`.
- REQ-5 (REQ-4): IF the recomputed digest differs from `--plan-digest` (a wrong code, or the repository changed after the plan), THEN `worktree-remove-apply` shall refuse with the stale-or-altered-plan message and write nothing.
- REQ-6 (REQ-4): IF `--permission-reference` is missing, empty, `null`, a placeholder, longer than 128 bytes or carries a control character, THEN `worktree-remove-apply` shall refuse with `permission reference required` and write nothing.
- REQ-7: When the digest and the permission reference pass, `worktree-remove-apply` shall re-check each `remove` entry immediately before acting on it (nesting, claims by path and by branch, claim-check availability, process, open file, tracked change, install folder, ignored-file census).
- REQ-8 (REQ-7): IF an entry fails its re-check, THEN `worktree-remove-apply` shall report that entry `refused` (or `failed` when the command itself could not run), touch nothing of it, and go on to the remaining entries without retrying.
- REQ-9: When the digest and the permission reference pass, `worktree-remove-apply` shall remove each `remove` entry with `git worktree remove` without `--force`, leaving the worktree's branch in place · failure: none — a git refusal surfaces as the entry's `failed` detail, which REQ-8 reports.
- REQ-10: When at least one entry is reported `removed`, `worktree-remove-apply` shall run `git worktree prune` in the repository once afterwards and report the prune outcome in its answer.
- REQ-11 (REQ-10): IF the prune fails, THEN the answer shall report the prune failure and keep the per-entry results unchanged.
- REQ-12: The two new commands shall leave unchanged every decision of every existing caller (`worktree-gc-plan`, `worktree-gc-apply`, the landing cleanup, `optimize.plan`, `hygiene`) and every worktree the recomputed plan does not list as `remove` · failure: none — the removal flag defaults to off and only the two new commands turn it on, and the apply loop acts only on `remove` entries.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4, REQ-5, REQ-9, REQ-10, REQ-12): On a temp repo holding two merged worktrees (one with no build folder at all), one unmerged, one with a tracked change, one under a live card reservation, one locked, one changed inside the recent window, one fixed slot and one deeper path, the preview lists exactly the two merged worktrees; apply with the right code removes exactly those two (paths gone, git registration gone, branches kept, per-entry `removed`, prune reported), leaves every other worktree registered with its files, and a wrong digest and a stale code (the repo changed after the plan) both refuse with nothing written. · verify: `cargo test --test worktree_remove_confirm removes_only_the_merged_clean_unreserved_and_refuses_a_wrong_or_stale_code`
- AC-2 (REQ-2): A worktree with a loose untracked file and one with a process working inside keep their worktrees and answer `skip` with `untracked_files` and `process_in_use`. · verify: `cargo test --test worktree_remove_confirm an_untracked_file_and_a_working_process_keep_their_worktree`
- AC-3 (REQ-6): Apply without a usable permission reference refuses `permission reference required` and writes nothing. · verify: `cargo test --test worktree_remove_confirm refuses_without_a_permission_reference`
- AC-4 (REQ-4, REQ-7): A worktree that comes into use after the plan is not touched: the apply refuses before any write. · verify: `cargo test --test worktree_remove_confirm a_worktree_in_use_after_the_plan_is_not_touched`
- AC-5 (REQ-2): In the decide unit table every existing skip reason still blocks a removable entry (`locked`, `live_claim`, `not_merged`, `tracked_changes`, `recent_change`, `untracked_files`, `install_folder`, `file_open_in_use`, the young-empty window, `fixed_slot`). · verify: `cargo test --lib worktree_gc`
- AC-6 (REQ-12): The existing commands answer unchanged: for `worktree-gc-plan`/`worktree-gc-apply` a worktree under `.claude/worktrees/` stays `trim` or `skip`, never `remove`, and elsewhere stays `preserved_location`. · verify: `cargo test --test worktree_gc_claude_place`
- AC-7 (REQ-3): The two subcommands are registered and each has an operations document fragment whose first line names it. · verify: `cargo test --bin moai operations_doc_matches_code`
- AC-8 (REQ-3): The help tables carry the two commands consistently and the golden files match. · verify: `cargo test --test help_layout`
- AC-9 (REQ-1): The new test file spells no state-folder name and passes the literal scan. · verify: `cargo test --test state_folder_literal_scan`

The card's own criterion is AC-1, run as a RED first: the test is written and shown failing before the change exists.

## Result

- AC-1: met — RED first (note 12214: exit 101, 5 failed on the missing subcommand); on the change `cargo test --test worktree_remove_confirm removes_only_the_merged_clean_unreserved_and_refuses_a_wrong_or_stale_code` passes (gate run, exit 0, 5 passed); the guard-mutant run with the digest equality check disabled answers exit 101 with the wrong code proceeding to removal, which the test refuses
- AC-2: met — `an_untracked_file_and_a_working_process_keep_their_worktree` passes in the same gate run (exit 0)
- AC-3: met — `refuses_without_a_permission_reference` passes in the gate run; the guard-mutant run with `validate_permission` call removed answers exit 101 (the apply succeeded without a reference and the test refused it)
- AC-4: met — `a_worktree_in_use_after_the_plan_is_not_touched` passes in the gate run (exit 0)
- AC-5: met — `cargo test --lib worktree_gc` exit 0, `27 passed; 0 failed` (includes the new decide tables `a_removable_entry_removes_only_when_every_existing_guard_is_silent` and `the_trim_only_reasons_never_block_a_removal`)
- AC-6: met — `cargo test --test worktree_gc_claude_place` exit 0, `23 passed; 0 failed`
- AC-7: met — `cargo test --bin moai operations_doc_matches_code` exit 0, 1 passed
- AC-8: met — `cargo test --test help_layout` exit 0, `11 passed` in assertion mode after the golden regeneration under the line lease
- AC-9: met — `cargo test --test state_folder_literal_scan` exit 0 in the ledger step of the card receipt (`target/check-affected-47e5dd0fef47`); the new test file spells no state-folder name

The first submit receipt run failed on the machine's disk floor only (`free 14 percent < limit 15`, every failure in `worktree_slot_cli`), recorded with the preserved folder `target/c674/check-affected-47e5dd0fef47-failed-disk-floor`; the receipt was rerun after the delegated cleanup.

## Scope

- write: `.moai/specs/SPEC-20261201-worktree-remove-confirm/**`, `src/worktree_gc.rs`, `src/ops/worktree_remove_plan.rs`, `src/ops/worktree_remove_apply.rs`, `tests/worktree_remove_confirm.rs`, `docs/design-review/appendix/operations/worktree_remove_plan.md`, `docs/design-review/appendix/operations/worktree_remove_apply.md`, `skills/moai/references/flows/next-flow.md`, `docs/lane-rules.md`, `docs/leader-rules.md`
- line-lease: `src/help.rs` and the golden help files `tests/fixtures/help/all.txt`, `all-60.txt`, `all-80.txt`, `all-dumb.txt` — shared files of the project profile, written only inside a `card line-lease`, the lease returned right after the commit
- read-only: the project's card ledger, the real `.claude/worktrees/` folders (measurement only), the integration branch refs
- forbidden: deleting or changing any real worktree, branch or git state during development (the dangerous path runs only in throwaway temp repos), pushing to a remote, release flows, the user-level Claude settings and MoAI state folders

## Plan

1. SPEC 본문 작성과 `moai spec check`, 승인 질문(카드 노트)과 사용자 선택 — 이 단계가 끝나야 코드를 써요 (tier 2).
2. RED: `tests/worktree_remove_confirm.rs`를 템플릿 `tests/worktree_gc_claude_place.rs`의 방식(TempHome, ledger 등록, `--now-unix` 시계 봉합, 프로세스 표 주입)으로 쓰고, 하위 명령이 없어 실패하는 것을 기록해요.
3. 라이브러리: `src/worktree_gc.rs`에 `Pace.remove_place`(기본 off)와 `Facts.removable`, `plan_remove_place`/`apply_remove_place`(prune 1회 포함), decide 분기; 기존 호출자는 무변경. 단위 테스트로 skip 규칙 표를 잠가요.
4. CLI: `src/ops/worktree_remove_plan.rs`, `src/ops/worktree_remove_apply.rs` (빌드 레지스트리가 자동 등록), apply 명령줄 안내 문구.
5. 공유 파일: `src/help.rs`와 골든 파일을 `card line-lease` 안에서 고치고 골든을 재생성해요.
6. 문서: operations 조각 2개, `skills/moai/references/flows/next-flow.md`(영어 한 문장), `docs/lane-rules.md`, `docs/leader-rules.md`.
7. 전체 확인(`cargo fmt --all`, clippy, 대상 테스트, `moai check affected` bare → `--card`), 커밋, READY. READY에는 새 가드 테스트마다 `guard-mutant:` 한 줄(digest 비교 제거, 권한 참조 검증 제거)과 위험 경로를 임시 저장소에서 실제로 돌린 결과가 들어가요.

## Risks

- 목록에 없어야 할 워크트리가 지워지는 것: digest 재계산 게이트, 항목별 직전 재검증, 사실을 못 읽으면 닫힘(REQ-2), 여섯 상태를 잠그는 AC-1 테스트로 막아요. 놓치면 AC-1과 AC-4가 빨간 테스트로 드러나요.
- prune이 관련 없는 등록 정보를 건드리는 것: prune은 죽은 등록 정보만 정리하고, 삭제 후 1회만 돌고 결과를 답에 보고해요(REQ-10, REQ-11). 놓치면 AC-1의 prune 결과가 드러나요.
- 시간 예산으로 대다수가 미판정이 되는 것: 목록에서 빠지는 보수적 방향이라 안전하지만, 리더가 목록을 다시 돌려야 할 수 있어요(`--max-worktrees`와 재실행으로 나눠 봐요).
- help 골든 재생성 누락: `help_layout` 테스트가 잡아요.
- 기존 명령의 답이 바뀌는 것: AC-6과 기존 worktree_gc 테스트군이 잠가요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 명령 쌍 `worktree-remove-plan`/`worktree-remove-apply`, `src/ops/`에 한 파일씩(build.rs 레지스트리가 자동 등록), 연산 이름 `worktree.remove.plan`/`worktree.remove.apply` | ops 레지스트리는 공유 줄 없이 연산을 더하고(src/ops/mod.rs와 build.rs), 명명은 `worktree-gc-*` 관행을 따름 | 두 파일과 문서 조각, help 줄을 되돌림 |
| D-2 | 대상을 그 자리로 하드와이어: 1차 체크아웃 `.claude/worktrees/`의 직계 자식만 검사(claude_place_only 의미를 내장, 플래그 없음) | 카드가 겨냥한 자리는 여기뿐이고 다른 자리에는 이미 `worktree-gc-apply`의 remove 경로가 있음 | 검사 대상 플래그를 추가해 넓힘 |
| D-3 | 분류는 `Pace.remove_place` 플래그(기본 off, 새 명령 쌍만 켬): place 지오메트리는 공유하고 `build_only`는 trim 전용, `Facts.removable`이 decide 분기 하나를 더함 | `Pace`가 이 계열의 확립된 모드 스위치이고 기존 사유와 호출자가 하나도 안 바뀜 | 플래그와 분기를 제거 |
| D-4 | skip 규칙 유지의 답: 모든 기존 사유가 removal도 막음(`empty_worktree`, `install_folder`, `untracked_files`, `ignored_files_outside_build_output`, `file_open_in_use`, 모든 `*_unknown`/`*_unavailable`/`budget_spent` 포함). trim 전용인 `no_own_commit`/`own_commit_unknown`/`no_build_output`만 제외 | "기존 skip 규칙 전부 유지"가 카드 본문의 요구이고, 무시 파일·설치 폴더 가드는 자료 손실 가드이며, own_commit은 trim의 소유 증명용이라 merge 상태와 깨끗한 census가 이미 그 역할을 대신함 | 제외한 사유를 removal 분기에 다시 추가 |
| D-5 | 확인 코드는 `plan_digest`(재계산·비교로 검증)와 기록되는 `--permission-reference`; 프리뷰가 digest가 들어간 apply 명령줄을 그대로 출력; 오른 코드와 오래된 코드는 같은 쓰기-전 거부로 분류 | 이 계열의 하우스 패턴(`apply_settled`, `card guard-repoint`의 stale 답, `tidy-apply`의 `--confirm`)이고 계약 분류기가 해당 문구를 자동 분류함 | 별도 토큰 체계로 교체(프리뷰·apply 쌍을 함께 고침) |
| D-6 | `git worktree prune`는 하나라도 지웠을 때 새 apply 래퍼 안에서 1번만 돌고 결과를 답에 보고; 실패는 보고만 하고 삭제 결과는 유지; 다른 호출자는 prune하지 않음 | 카드 본문이 "remove, then prune"을 이름하고, 래퍼에 두면 `worktree-gc-apply`와 랜딩 정리가 그대로 유지됨 | 래퍼에서 prune 호출을 제거 |
| D-7 | 새 인자는 `--cursor`/`--worktree`/`--max-checked` 없이 `--recent-minutes`/`--budget-ms`/숨은 `--now-unix`(plan에만 `--max-worktrees`) — apply 재계산이 plan과 같은 입력이 되게 함 | 최근 창이 사유와 digest를 바꾸므로 재계산 입력이 같아야 거부 게이트가 성립함 | 플래그를 추가하되 apply 재계산 입력과의 정합성을 유지 |
| D-8 | 고정 슬롯과 더 깊은 경로는 목록에 `skip`(`fixed_slot`/`preserved_location`)으로 남아 보임 | 기존 `--claude-place-only` 관행과 그 테스트가 이 목록을 구속함 | 목록에서 제외(보임에만 영향) |
