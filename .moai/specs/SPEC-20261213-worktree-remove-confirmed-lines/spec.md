---
id: SPEC-20261213-worktree-remove-confirmed-lines
title: "worktree-remove-apply가 확인된 줄만 다시 검사해 적용해요"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "리더 결정 노트 15009와 결정 로그 310(2026-12-13 19:39 KST): 사용자가 리더 창의 선택 질문에서 \"승인 (Recommended)\"을 골랐어요. D-1~D-4 기본값 그대로예요. 승인 대상 digest는 리더가 head 225ef3d29c8bd4be3c274c63171fb0d71a120a02에서 moai spec show로 직접 읽은 approval_digest예요."
  digest: "sha256:d29f15987f0b8bb592ca2726ece257183a351692e0befe5a941308c9828e4f8b"
---

# worktree-remove-apply가 확인된 줄만 다시 검사해 적용해요

## Interview

- Q1: 무엇이 막고 있어요? → A: 결정 304 배포 뒤 정리에서 `worktree-remove-apply`가 세 번 연속 `stale or altered plan: the recomputed digest differs`로 거절됐어요(미리보기 remove 22개, skip 869개). 레인이 일하는 저장소에서는 지울 수 없어요.
- Q2: 왜 늘 거절돼요? → A: 적용이 계획 전체를 다시 계산해 digest를 맞대요. 미리보기와 적용 사이에 레인 워크트리 하나가 커밋·검사로 바뀌거나, 랜딩으로 새 remove 후보가 생기거나, 시간 예산에 닿는 위치가 달라지면 remove 집합이 달라져서 digest가 달라져요.
- Q3: 어디까지 바꿔요? → A: 이전 SPEC(`SPEC-20261211-worktree-remove-disposable-ignored`)의 D-4가 선택지 B로 남겨 둔 쪽이에요. 적용이 미리보기에서 확인된 remove 줄만 받아 그 줄만 다시 계산하고, 줄마다 지우기 직전에 다시 검사해요.
- Q4: 줄이 바뀌면요? → A: 그 줄만 건너뛰고 이유를 보고해요. 나머지 줄은 지워요. 미리보기에 없던 새 후보는 건드리지 않아요.

## Intent

`moai worktree-remove-apply`가 미리보기와 적용 사이에 저장소가 조금이라도 움직이면 통째로 거절돼서, 여러 레인이 일하는 저장소에서는 한 번도 적용되지 못해요(워크트리 1,019개, fseventsd 부하의 원인). 미리보기의 remove 줄마다 확인 코드를 붙이고, 적용이 그 줄만 받아 그 줄만 다시 계산해 지우게 해서, 확인된 줄은 그대로 지워지고 바뀐 줄만 건너뛰게 해요.

## Docs

`moai worktree-remove-plan`의 후보마다 `line_digest`가 붙고 답의 `apply` 줄이 remove 줄마다 `--line <경로>:<line_digest>`를 담아요. 미리보기에 기본값과 다른 `--recent-minutes`, `--budget-ms`, `--max-checked`를 줬다면 같은 값도 함께 담겨요. `plan_digest`는 그 줄들의 확인 코드예요. `moai worktree-remove-apply`는 `--line`으로 받은 줄만 다시 계산하고 지우기 직전에 다시 검사해서 지워요. 바뀐 줄이나 사라진 워크트리는 그 줄만 `skipped`로 건너뛰며 이유가 나오고, 미리보기에 없던 새 후보는 건드리지 않아요. `--line`을 주지 않으면 지금처럼 계획 전체의 digest를 맞대요. 예: `moai worktree-remove-apply --integration-ref NeXT --line .claude/worktrees/a:0123456789abcdef --plan-digest sha256:… --permission-reference <ref> .`. 개념: 확인한 목록만 지운다.

## Non-goals

- 막는 사유(커밋 안 된 변경, 추적 안 되는 파일, 열린 파일, 도는 프로세스, 살아 있는 예약, 최근 변경, 설치 폴더, 확인할 수 없는 사실)는 하나도 느슨하게 하지 않아요. 줄마다 지우기 직전의 다시 검사도 그대로예요.
- 후보를 고르는 규칙과 remove만 묶는 digest 대상은 바꾸지 않아요. 바뀌는 것은 digest의 계산 단위(줄)와 적용이 받는 입력이에요.
- `worktree-gc-plan`, `worktree-gc-apply`, 카드 랜딩의 정리 큐, `optimize`, `hygiene`의 동작과 digest는 바꾸지 않아요.
- 미리보기는 읽기 전용으로 남아요. 줄 목록을 디스크에 저장하지 않고 `apply` 안내 줄이 들고 있어요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the removal preview lists a `remove` candidate, the plan shall give it a `line_digest` that binds its path, its head and the basis of its verdict. · failure: none — every `remove` candidate already carries the facts the digest hashes.
- REQ-2: The removal preview shall compute `plan_digest` from the `line_digest` values of its `remove` candidates only, so that a change to a skip candidate or to the totals leaves it as it was.
- REQ-3: When the removal preview builds its `apply` line, the line shall carry one `--line <path>:<line_digest>` for each `remove` candidate. · failure: none — building the text cannot fail.
- REQ-4: When the removal preview ran with a `--recent-minutes`, `--budget-ms` or `--max-checked` that is not the default, the `apply` line shall carry the same option and value. · failure: none — building the text cannot fail.
- REQ-5: When `worktree-remove-apply` is given `--line` arguments, the command shall recompute the plan entries of the named worktrees only and act on the given lines only.
- REQ-6 (REQ-5): IF the `line_digest` values of the given lines do not hash to `--plan-digest`, or a line is malformed or repeated, THEN the command shall refuse with the `stale or altered plan` message and write nothing.
- REQ-7: When a given line's recomputed entry is still `remove` with the same `line_digest`, the command shall run the per-entry re-check and the removal as today (`git worktree remove` without `--force`, the branch stays).
- REQ-8 (REQ-7): IF a given line's worktree is gone, or its recomputed entry is no longer `remove` or has another `line_digest`, THEN the command shall skip that line only, report it with status `skipped` and the reason, and go on with the other lines.
- REQ-9: The command shall never remove a worktree that no given line names, whatever the recomputed plan lists.
- REQ-10: When `worktree-remove-apply` is given no `--line`, the command shall compare the digest of the recomputed whole plan as today. · failure: none — it is the behavior that exists today and its refusal stays.
- REQ-11: The `plan_digest` of `worktree-gc-plan` and `worktree-gc-apply` shall keep binding every candidate as today.
- REQ-12: When the command removed at least one worktree, it shall run `git worktree prune` once and report its outcome in the answer's `prune` key. · failure: none — the per-entry results stand whatever the prune did.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): the preview gives each `remove` candidate a `line_digest`; `plan_digest` is the same before and after a skip candidate or the totals change and differs when a remove candidate's head changes; the `apply` line carries one `--line` per remove candidate and carries the non-default recent, budget and check-cap values. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm confirmed_lines_plan`
- AC-2 (REQ-5, REQ-6): `worktree-remove-apply` with a list that does not hash to the digest, a malformed line or a repeated line refuses with the `stale or altered plan` message and every worktree stays. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm confirmed_lines_refuse`
- AC-3 (REQ-5, REQ-7, REQ-9): after the preview, a skip worktree changes, a new landed worktree becomes removable and the skip list changes; the apply with the previewed lines still removes every confirmed worktree and leaves the new one in place. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm confirmed_lines_apply`
- AC-4 (REQ-8): after the preview, one confirmed worktree gets a commit and another is already removed; the apply skips those two with status `skipped` and a reason, removes the others, and the answer's status is `partial`. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm confirmed_lines_skip`
- AC-5 (REQ-10, REQ-11, REQ-12): the existing worktree pin modules pass unchanged, and the prune key stays as before. · verify: `cargo nextest run --locked --offline --test worktree_gc --test worktree_gc_apply --test worktree_remove_confirm --test worktree_gc_moai_evidence --test worktree_gc_hygiene --test worktree_gc_slots --test worktree_gc_claude_place --test worktree_gc_install_dir`
- AC-6 (REQ-5, REQ-7, REQ-8, REQ-9): the dangerous path is exercised in a throwaway: in a temporary repository and HOME, `worktree-remove-plan` and `worktree-remove-apply` run for real over merged worktrees while another worktree commits and a new merged worktree appears between the two commands; only the unchanged confirmed lines go. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm confirmed_lines_throwaway`

## Scope

- write: `src/worktree_gc.rs`
- write: `src/ops/worktree_remove_plan.rs`
- write: `src/ops/worktree_remove_apply.rs`
- write: `tests/worktree_remove_confirm.rs`
- write: `docs-site/src/content/docs/{,ko/,ja/,zh/}setup/worktrees.md` (the paragraph that says the apply refuses on a different digest)
- write: `.moai/specs/SPEC-20261213-worktree-remove-confirmed-lines/spec.md`
- read-only: `src/worktree_cleanup.rs`, `src/home_write.rs`, `tests/worktree_gc.rs`
- forbidden: `CLAUDE.md`, `skills/**` (the plan and its tests run in temporary repositories only)

## Plan

1. RED: the `confirmed_lines_` tests of AC-1 to AC-4 and AC-6 in `tests/worktree_remove_confirm.rs` (fixtures build temporary repositories with merged worktrees; the changes between preview and apply are real commits and new worktrees).
2. In `plan_settled`, give each remove candidate a `line_digest` (the first 16 hex of the digest of its path, head and basis) and compute the removal preview's `plan_digest` from those values; the other callers keep today's record (REQ-11).
3. Extract the part of `apply_settled` after the digest check into one function that acts on a plan's candidates (HOME checks, per-entry re-check, results), so the whole-plan apply and the line apply share it.
4. Add the line apply next to `apply_remove_place`: verify the list against the digest, keep the lines whose worktree still exists, recompute them with `Pace.only`, hand the matching `remove` entries to the shared function, report every other line as `skipped`, then run the existing prune.
5. Give `worktree-remove-apply` a repeatable `--line` option and have `worktree-remove-plan` build the `apply` line with the lines and the non-default options.
6. GREEN, then `check affected --card` at the head, then the throwaway run of AC-6.

## Risks

- A long `apply` line for a preview with hundreds of removals. The preview is a page (`--max-checked`), so the list stays bounded by the page; the shell argument limit is far above it.
- A line that names a path later reused for another worktree. The `line_digest` binds the head and the basis, so a reused path with another head is skipped.
- Dropping the whole-plan check for a line apply could let a stale list remove too much. The list is hashed to the confirm code, each line is recomputed, and the per-entry re-check right before the removal stays; a worktree no line names is never touched (REQ-9).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The apply carries the confirmed list as repeated `--line <path>:<line_digest>` arguments, hashed to `--plan-digest`. | The preview is read-only and writes no file; a hash alone cannot name which lines were confirmed, so the lines must travel with the command. | Take the list from a file argument in a later revision. |
| D-2 | `--line` is optional. Without it the apply compares the whole recomputed plan as today. | Existing callers and pin tests keep their behavior; the new path is the one the plan's `apply` line takes. | Remove the old path when no caller is left. |
| D-3 | A skipped line is reported with status `skipped`; the answer's overall status is `partial` when any line is skipped, refused or failed. | The per-entry results already report removed, refused and failed; a skipped line is one more reason and uses the same shape. | Report skipped lines in a separate key. |
| D-4 | `line_digest` is the first 16 hex of the line's digest; `plan_digest` is the digest of the sorted `line_digest` list. | It is a confirm code, not a security boundary; the per-entry re-check decides the removal. 64 bits keep the apply line short. | Use the full digest. |

## Result

- 구현: `src/worktree_gc.rs`가 remove 후보마다 `line_digest`(경로·head·근거의 digest 앞 16자리)를 주고 `plan_digest`를 그 줄 코드들의 digest로 바꿨어요. `apply_settled`의 digest 뒤쪽을 `apply_planned`로 빼서 두 적용기가 같은 본문을 쓰고, `apply_remove_lines`가 `--line`으로 받은 줄만 `Pace.only`로 다시 계산해 지우기 직전 재검사로 지워요. 바뀌었거나 사라진 줄은 `skipped`와 이유로 보고하고 `partial`을 줘요. `--line`이 없으면 이전 방식(계획 전체 digest 비교)이 그대로예요.
- 계획 쪽: `worktree-remove-plan`의 `apply` 줄이 remove 줄마다 `--line <경로>:<코드>`를 담고, 기본값과 다른 `--recent-minutes`·`--budget-ms`·`--max-checked`도 함께 담아요.
- 테스트: `tests/worktree_remove_confirm.rs`의 `confirmed_lines_*` 7개(plan, refuse 2개, apply, skip 2개, throwaway)와 기존 11개가 통과해요(`cargo nextest run --locked --offline --test worktree_remove_confirm`: 18 passed). throwaway 테스트(AC-6)는 계획이 출력한 `apply` 줄을 그대로 실행하면서 그 사이 다른 워크트리가 커밋되고, 잠기고, 새 후보가 생기고, skip 항목이 바뀌는 경우예요.
- 가드 뮤턴트 8개를 돌려 모두 죽였어요: 줄 digest 검증 제거, 반복 경로 검사 제거, 확인된 줄 필터 제거, 줄 digest 일치 비교 제거, remove 외 후보에 digest 부여, 예산 옵션 누락, 상태 `partial` 고정, skipped 행 누락. 처음에 살아남은 2개(확인된 줄 필터 제거, 반복 경로 검사 제거)는 테스트 2개를 추가해 잡았어요.
- 문서: `docs-site/src/content/docs/{,ko/,ja/,zh/}setup/worktrees.md`의 제거 단락을 새 동작으로 고쳤어요.
- 이 SPEC은 `worktree-remove-apply`만 바꿔요. `worktree-gc-plan`/`apply`의 digest와 `--cursor` 쪽은 그대로예요.
