---
id: SPEC-20261209-card-land-removes-card-worktree
title: "card land가 랜딩 끝난 카드 워크트리를 조건이 모두 확인될 때만 지워요"
status: approved
revision: 1
created: 2026-12-09
parent: SPEC-20261123-cleanup-outbox
approval:
  by: user
  at: 2026-12-09
  basis: "사용자 지시(결정 로그 131행, 2026-12-09 KST, \"모두 추천대로 진행\")의 위임으로 리더가 추천(기본값)대로 승인했어요: USER-DECISION 노트 13748, 결정 로그 133행. 대상 SPEC-20261209-card-land-removes-card-worktree revision 1, head dbd4cc9aa71a5d799db73f52e57f9d2181110f8f. 리더가 이 digest를 moai spec show로 직접 읽었고 레인 agent-abraham이 같은 값을 다시 읽어 옮겨 적었어요."
  digest: "sha256:02ac9d98037819b0c3d47ee1f829cda61869f52c21d3c56af71e0755e0264049"
---

# card land가 랜딩 끝난 카드 워크트리를 조건이 모두 확인될 때만 지워요

## Intent

랜딩이 끝난 카드의 워크트리가 `.claude/worktrees/` 아래에 계속 쌓여요(2026-12-07 측정: 연결된 워크트리 1,223개, 2026-12-09 `worktree-new` 경고: 1,302개, 상한 25). `card land`의 정리는 이 자리의 워크트리를 `preserved_location` 이유로 늘 남겨요. 코드가 그렇게 정한 자리는 `src/worktree_gc.rs`의 `preserved_location` 판정이고, 랜딩의 `Pace`가 `remove_place`를 켜지 않기 때문이에요. SPEC-20261123-cleanup-outbox의 D-5와 SPEC-20261123-worktree-slots의 D-8은 이 보존을 "넓히기는 사용자 선택"으로 남겼어요.

사용자가 2026-12-05에 그 선택을 했어요. 질문 "랜딩이 끝난 카드의 워크트리를 어떻게 정리할까요?"에 "랜딩 때 자동 제거 (Recommended)"로 답했고, 조건은 "키트가 만들었고, 통합 브랜치에 머지됐고, 추적 변경과 사용자 파일이 없는 것만 자동이에요. 하나라도 확인이 안 되면 남기고 목록으로 보여 줘요"예요(결정 로그 2026-12-05 02:55Z 행). 이 SPEC은 그 선택을 구현해요. 지우기라 tier 2이고, 이 SPEC의 승인이 구현의 선행 조건이에요.

두 가지를 더 막아요. 하나는 2026-12-09에 다시 일어난 사고예요. 판정 때 자동 정리가 다른 레인의 워크트리 빌드 산출물을 지웠어요. 새 삭제는 그 카드가 예약한 자기 워크트리로만 좁히고, 열린 카드가 이름 부르는 워크트리는 스윕도 건너뛰어요. 다른 하나는 키트가 만들었다는 증거가 코드에 없다는 점이에요. 이 SPEC은 지금 있는 기록(예약 행)만으로 증명 가능한 정의를 쓰고, 읽을 수 없는 사실이 하나라도 있으면 지우지 않아요.

## Docs

카드가 닫히면(`card land`, `card land-batch`, `card finish`, `card done`) 그 카드의 예약이 이름 부른 워크트리가 다음 조건을 모두 만족할 때 같은 명령 안에서 지워져요: `.claude/worktrees/` 바로 아래에 있고, 예약된 브랜치 위에 있으며, 머지됐고, 추적 변경과 사용자 파일이 없고, 열린 예약·실행 중인 프로세스·열린 파일이 없어요. 그다음 이미 있는 머지 확인 단계가 브랜치도 지워요. 하나라도 어기거나 읽을 수 없으면 워크트리와 브랜치는 남고, 명령 응답의 `cleanup.worktrees` 목록에 이유가 실려요. 새 이유 `not_kit_made`는 위 정의를 못 채운 직계 폴더에 붙어요.

예: 레인이 `card take --worktree .claude/worktrees/ann-c9 --branch spec/x-20261209`로 일하고 리더가 `card land`로 닫으면, 응답의 `cleanup.worktrees[0].status`가 `removed`이고 폴더와 `git worktree list` 항목이 사라져요.

## Non-goals

- 이미 닫힌 카드의 기존 워크트리 청소. 그건 `worktree-remove-plan`/`worktree-remove-apply`와 C-856의 일이에요. 이 SPEC은 앞으로 닫히는 카드와 아직 대기 중인 정리 요청에만 적용돼요.
- 판정(`card verdict`)이 자리 워크트리를 지우는 일. 판정 정리의 동작은 그대로예요.
- `worktree-new`가 만들 때 기록을 남기는 일. 코드에 증거가 없다는 사실을 고치는 근본 대책이지만 `src/worktree_new.rs`는 이 카드의 범위 밖이에요. 후속 카드로 넘겨요.
- 원격 호출, `--force`, 워크트리 전체가 아닌 `target/` 통째 삭제, 고정 슬롯 삭제.
- `src/card/land.rs`, `src/card/land/batch.rs` 변경. `card land-batch`는 머리마다 같은 `run_pending` 실행기를 지나요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a card closes through `card land`, `card land-batch`, `card finish` or `card done`, the cleanup executor shall remove each worktree of that card for which REQ-2 to REQ-4 hold, with `git worktree remove` and no `--force`, inside that same command.
- REQ-2: A worktree shall count as kit-made only when a reservation row of the closed card names both its path and a branch, its path is a direct child of `<primary>/.claude/worktrees/` and no fixed slot, its last path element is no link, git lists it, and its HEAD is attached to the branch that row names.
- REQ-3: The executor shall remove a worktree only when its HEAD is inside the integration ref, it has no tracked change, and its file census shows no untracked file and no ignored file other than cargo build output, regenerable caches or recognized moai evidence.
- REQ-4: The executor shall remove a worktree only when no active reservation of any card names its path or its checked-out branch, no process works inside it, no process holds a file open inside it, it holds no nested worktree or install folder, it is not locked and it is not the folder the command runs in.
- REQ-5 (REQ-1): IF a fact of REQ-2 to REQ-4 cannot be read (git, the process table, the open-file table, the ledger, the file census or the time budget), THEN the executor shall keep the worktree and its branch and name the unreadable fact as the reason.
- REQ-6 (REQ-1): IF a worktree fails any condition of REQ-2 to REQ-4, THEN the executor shall keep it and its branch and list it in the `cleanup.worktrees` answer with every reason that held, `not_kit_made` included.
- REQ-7 (REQ-1): IF the plan recomputed at apply time carries another digest than the plan just read, or a claim, an open file, a process, a tracked change or an unrecognized file appears before the removal, THEN the apply shall refuse that worktree and remove nothing of it.
- REQ-8: The executor shall act only on worktrees that reservation rows of the closing card name, so a worktree of another card, of a lane that holds an open card or that no reservation names stays untouched.
- REQ-9: When a worktree was removed and no worktree of the card was kept, the executor shall delete the card's branch only through its existing merged-only `git branch -d` step. · failure: none — that step keeps the branch and says why.
- REQ-10: The cleanup sweep shall free only the cargo build folders under `target/`, for a landing and for a verdict alike.
- REQ-11: The cleanup sweep shall skip a worktree that a reservation row of a card that is not done names by path or by branch, in any reservation status.
- REQ-12: The verdict cleanup shall remove no worktree of the `.claude/worktrees/` place.
- REQ-13: The change shall leave the answers of every other caller of the plan and apply (`worktree-gc-plan`, `worktree-gc-apply`, `worktree-remove-plan`, `worktree-remove-apply`, `optimize`, `hygiene`) exactly as before, because the new `Pace` field defaults to off.

## Acceptance

All checks are Rust tests in temporary repositories and a temporary HOME; none touches this machine's real checkout, worktrees or ledger. The new tests are `tests/worktree_landing_remove.rs` (target `worktree_landing_remove`) and, for the batch, a module of the `card` target.

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-8): a clean, merged worktree under `.claude/worktrees/` whose reservation names its path and branch is removed inside `card land`; the answer's `cleanup.worktrees[0].status` is `removed`, the folder and its `git worktree list` entry are gone · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(a_clean_merged_kit_made_worktree_is_removed_inside_card_land)'`
- AC-2 (REQ-1): `card land-batch` removes the worktree of each landed head and leaves the card of a dropped head as it was · verify: `cargo nextest run --locked --offline --test card -E 'test(land_batch_removes_the_worktree_of_each_landed_head)'`
- AC-3 (REQ-1): `card finish` and `card done` remove under the same conditions and keep under the same failures · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^finish_and_done_/)'`
- AC-4 (REQ-2, REQ-3, REQ-4, REQ-6, REQ-8): each fixture keeps its worktree and its branch and names its reason: dirty tracked file, untracked user file, unmerged head, live reservation of another card by path, by branch, a worktree the landed card still reserves, a file held open, a process working inside, a nested worktree, a link at the worktree path, a fixed slot, an unregistered folder, a worktree of another card, a worktree no reservation names, another branch, a detached HEAD, the landing running inside it, an install folder, a locked worktree, a deeper path of the place · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^kept_/)'`
- AC-5 (REQ-5): an unreadable process table, an open-file listing that hangs, an unreadable ledger or a spent census budget keeps the worktree and names the unreadable fact · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^kept_when_/)'`
- AC-6 (REQ-7): a holder that appears between plan and apply makes the apply refuse the worktree and nothing is removed · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(a_worktree_that_gains_a_holder_between_plan_and_apply_is_not_removed)'`
- AC-7 (REQ-9): the branch is deleted only after the worktree is gone, and stays when the worktree stays · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^the_branch_/)'`
- AC-8 (REQ-10, REQ-11, REQ-12): the sweep frees build folders and keeps the rest of `target/`, skips a worktree an open card names even with an ended reservation, and a verdict removes no place worktree · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^(the_sweep_|a_verdict_)/)'`
- AC-9 (REQ-13): the existing pins pass without an edit: `ac3_a_worktree_under_the_preserved_place_stays_with_its_branch`, `ac36_a_worktree_under_the_preserved_place_is_kept`, `a_worktree_under_claude_worktrees_is_preserved`, and the `worktree_gc*`, `worktree_remove_confirm`, `worktree_cleanup_triggers` and verdict targets · verify: `moai check affected --card <base>..<head>` selection, each target by `cargo nextest run --locked --offline --test <name>`
- AC-10 (REQ-2, REQ-3, REQ-5): the `decide` table gives `not_kit_made` for an unproven direct child and every existing blocking reason still blocks · verify: `cargo nextest run --locked --offline --lib -E 'test(/worktree_gc::tests::/)'`
- AC-11 (REQ-3): a proven worktree holding only recognized moai evidence is removed after the evidence moves to the reports folder, and one human file more keeps it · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^evidence_/)'`
- AC-12 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7): the dangerous path runs with the real binary, real processes, real links and a real `git worktree remove` in a throwaway repository and HOME: a link at the worktree path, a held file, a hung child process, a hung `lsof`, a path name with spaces, `;` and `$(…)`, one real removal and one refusal in the same run; the READY note quotes the read-back values · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^danger_/)' --success-output immediate`
- AC-13 (REQ-1, REQ-13): the scan tests pass: `home_write_scan`, `home_env_readers`, `cli_text_citations`, `repo_scans_cli`, `state_folder_literal_scan` · verify: each as `cargo nextest run --locked --offline --test <name>`

## Scope

- write: `.moai/specs/SPEC-20261209-card-land-removes-card-worktree/spec.md`
- write: `src/worktree_gc.rs` (`Pace.place_removal`, the proof in `plan_settled`, the `not_kit_made` reason, a claim read for the sweep guard)
- write: `src/worktree_cleanup.rs` (the pairs for the landing trigger only, the sweep guard)
- write: `src/card/cleanup.rs` (one module-doc sentence, no behavior change)
- write: `src/ops/worktree_gc_plan.rs`, `src/ops/worktree_gc_apply.rs` (one line `place_removal: None,` each; they build `Pace` field by field and stop compiling without it)
- write: `tests/worktree_landing_remove.rs` (new), `tests/card/card_land_batch_worktree_cli.rs` (new) and one `mod` line in `tests/card/main.rs`
- read-only: `src/card/land.rs`, `src/card/land/batch.rs` (other cards hold them), `src/worktree_new.rs`, `src/ledger/reservation.rs` (`history`), `tests/card_cleanup_outbox_cli.rs`, `tests/worktree_gc.rs`
- forbidden: the real repositories, worktrees, ledger and HOME of this machine (every test and the dangerous-path run use temporary ones); `src/lib.rs`; any widening of the verdict cleanup; any `--force`

## Plan

1. SPEC approval comes first; no code before it.
2. RED: write `tests/worktree_landing_remove.rs` (and the batch module) in the shape of `tests/card_cleanup_outbox_cli.rs` (`World`, temporary HOME, real binary). The positive fixtures must fail on the current code and the negative ones pass already; record that table in a card note.
3. `src/worktree_gc.rs`: add `Pace.place_removal: Option<Vec<(PathBuf, String)>>` (pairs of worktree path and reserved branch). In `plan_settled` compute `kit_proven` from `e.branch` and the canonical path; `place = (trim_place || remove_place || kit_proven) && location == "claude" && !fixed_slot`. An unproven direct child keeps `preserved_location` and gains `not_kit_made` in `decide`. Never set `remove_place` on the whole landing `Pace`: it narrows the listing to the place and no test combines it with `only`.
4. `src/worktree_cleanup.rs` `clean()`: for `Trigger::Landing` only, read `reservation::history` of the card, keep rows with both a worktree and a branch whose path `registered()` accepts, pass them as `place_removal`. `Trigger::Verdict` passes `None`.
5. Sweep guard: `read_claims` also reports the paths and branches that reservation rows of a card that is not done name in any status; the sweep skips them with the reason `open_card`.
6. `src/ops/worktree_gc_plan.rs` and `src/ops/worktree_gc_apply.rs`: one line each. Doc sentence in `src/card/cleanup.rs`.
7. Run the pins and the scan tests; a changed `home_write_scan` row count means a new HOME call, so stop and review the design.
8. READY: one `moai check affected --card <base>..<head>` on the head, the guard-mutant lines, and the dangerous-path run of AC-12 with its read-back values.
9. Docs that quote the preserved place (`skills/moai/references/flows/next-flow.md`, `skills/moai/references/internal/build-slots.md`, the `card land` help text) go to a separate docs card.

## Interview

- none: 방향은 사용자가 2026-12-05에 "랜딩 때 자동 제거"로 정했고(결정 로그 2026-12-05 02:55Z 행), 이 SPEC의 승인 질문은 카드 노트 13747로 전달됐어요.

## Risks

- A lane session that stays inside its worktree leaves `process_in_use`; the request stays pending and the next `run_pending` retries. A lane that never leaves keeps its line.
- A proven worktree reads `lsof` once at plan time (cached per command) and at apply; a hung `lsof` can cost up to its 60 s limit. READY measures that time.
- On Windows there is no process table, so every worktree is kept with `process_check_unavailable`. This cannot be proven from Mac fixtures and no Windows result is claimed.
- D-2 proves "the card's lane worked on that branch in that path", not "the kit made the folder". A hand-made direct child whose reservation row matches passes; the guards of REQ-3 and REQ-4 are what protect it. The fix at the source is a creation record written by `worktree-new`, a follow-up card.
- `not_kit_made` is guidance for the person reading the list, not a safety guard. The safety guards are the existing ones.
- Whether the 2026-12-09 case came from the open-card gap the sweep guard closes is unverified; AC-8 pins the guard, not the cause.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `card land`, `card land-batch`, `card finish` and `card done` all remove under the same conditions | one shared executor; the card names only land and land-batch, so the user confirms the wider reach with this SPEC | add an `Options` field and branch at the callers |
| D-2 | "Kit-made" means REQ-2: a reservation row of the closed card names path and branch, a direct non-slot child of the place, no link, git lists it, HEAD attached to the reserved branch | the user's words "키트가 만들었고" have no proof in code today (`worktree-new` writes no record); the reservation row is the nearest record and the existing guards do the rest. **The user decides this.** | tighten with a creation record from `worktree-new` in a later card |
| D-3 | A new `Pace.place_removal` pair list, not `remove_place` on the whole landing `Pace` | `remove_place` narrows the listing (`worktree_gc.rs:1657-1663`) and has no test with `only` | switch to `remove_place` plus `only` once a test pins that combination |
| D-4 | The card's own registered worktrees stay `settled` (no recent-change window, no empty-worktree guard) | the card is closed and every other guard stays | keep the 120-minute window by dropping them from `settled` |
| D-5 | The sweep skips worktrees that a card not done names, in any reservation status | adds protection only; the 2026-12-09 cause is unverified | remove the guard; C-856 may take it instead |
| D-6 | The batch test lives in a `tests/card/` module | reuses `World` and the batch check seam | a copy in the new file |
| D-7 | The existing executor deletes the card's branch with `git branch -d` after the worktree is gone | already how other locations behave; only merged branches go. **The user confirms this.** | keep the branch of a place worktree with a new reason |
| D-8 | An unproven direct child shows `preserved_location` and `not_kit_made` together | the reader of the list sees why | drop the extra reason |
| D-9 | `Trigger::Verdict` removes no place worktree and keeps `Pace` unchanged | the 2026-12-09 case came from a verdict-side sweep | none needed |
| D-10 | The three existing preserved-place pins are not edited | their fixtures fail the proof, so they stay green; no edit is the evidence | none |
| D-11 | This SPEC replaces, inside REQ-1 to REQ-4 only, the sentences "a worktree under `.claude/worktrees/` is kept with `preserved_location`" of SPEC-20261123-cleanup-outbox (Non-goals, D-5) and SPEC-20261123-worktree-slots (D-8, D-17). Those SPECs are not edited | the user's pick of 2026-12-05 (decisions log line 261); a rule change names the record it replaces | withdraw this SPEC |

## Result

앞선 head `79148c9870`의 커밋 6개를 tip `9c1a50c72b`로 옮겼어요. 텍스트 충돌은 보존 자리 판정 한 곳이었고, tip의 경로 구성 요소 단위 읽기를 유지했어요.

옮기면서 찾은 동작을 고쳤어요(`77f36cf03e`). tip의 disposable ignored 표(SPEC-20261211-worktree-remove-disposable-ignored)가 제거 가능한 모든 항목에 켜져서, 랜딩 제거가 표에 있는 ignored 파일을 가진 워크트리도 지우게 돼 있었어요(고치기 전에 `CLAUDE.local.md`로 관측). 이제 이 표는 제거 미리보기의 계획과 apply 재확인에만 적용돼요. `worktree-gc-apply`도 같은 재확인을 쓰므로 표를 더는 적용하지 않고, 더 엄격해지기만 해요.

새 테스트는 `kept_an_ignored_file_the_removal_preview_would_dispose`, `a_landing_recheck_never_applies_the_disposable_table`, `the_sweep_trims_nothing_when_the_open_card_names_cannot_be_read`예요. 마지막 것은 앞선 리뷰가 FAIL을 낸 가드 뮤턴트를 죽여요.

아래 결과는 `77f36cf03e`에서 돌린 것이에요. clippy와 fmt도 깨끗해요. 카드 검사 결과는 READY 노트에 있어요.

- AC-1: met — `worktree_landing_remove` 52개 통과
- AC-2: met — `land_batch_removes_the_worktree_of_each_landed_head` 통과. D-6과 달리 테스트가 `tests/card/`가 아니라 `tests/worktree_landing_remove.rs`에 있어서, 적어 둔 `--test card` 대신 이 대상에서 돌아요
- AC-3: met — `worktree_landing_remove` 52개 통과
- AC-4: met — `worktree_landing_remove` 52개 통과
- AC-5: met — `worktree_landing_remove` 52개 통과
- AC-6: met — `worktree_landing_remove` 52개 통과
- AC-7: met — `worktree_landing_remove` 52개 통과
- AC-8: met — `worktree_landing_remove` 52개 통과
- AC-9: met — `worktree_gc`, `worktree_gc_apply`, `worktree_gc_claude_place`, `worktree_gc_moai_evidence`, `worktree_gc_hygiene`, `worktree_gc_slots`, `worktree_gc_install_dir`, `worktree_remove_confirm`, `worktree_cleanup_triggers`, `card_cleanup_outbox_cli`, `card` 대상이 고치지 않은 채 통과해요(AC-13 대상과 합쳐 2446개, 실패 0)
- AC-10: met — lib `worktree_gc`/`worktree_cleanup` 39개 통과
- AC-11: met — `worktree_landing_remove` 52개 통과
- AC-12: met — `danger_*` 6개 통과. read-back 값 인용은 READY 노트 몫이에요
- AC-13: met — `home_write_scan`, `home_env_readers`, `cli_text_citations`, `repo_scans_cli`, `state_folder_literal_scan` 통과(위 2446개에 포함)

돌리지 않았거나 남은 것:

- Windows와 Linux에서는 돌리지 않았어요.
- 실제 `lsof` 60초 한도는 재지 않았어요.
- 앞서 살아남은 가드 뮤턴트 3개는 앞선 제출에서 설명한 대로 남아 있어요.
- Plan 9의 문서(보존 자리를 인용하는 문서) 후속은 아직 열려 있어요.
