---
id: SPEC-20261209-land-join-shared-files
title: "리더의 랜딩 join이 공유 파일 때문에 막히지 않게요: card land 내부 join과 리더용 line-lease"
status: approved
revision: 1
created: 2026-12-09
parent: SPEC-20261209-card-overlap-merge-tree
approval:
  by: user
  at: 2026-12-09
  basis: "사용자 지시(결정 로그 131행, 2026-12-09 KST, \"모두 추천대로 진행\")의 위임으로 리더가 추천(기본값, 선택지 1)대로 승인했어요: USER-DECISION 노트 13843, 결정 로그 145행. 대상 SPEC-20261209-land-join-shared-files revision 1, head 78ad1aed3d35181f7463e17ec43a294c2b69b116. 리더가 이 digest를 moai spec show로 직접 읽었고 레인 agent-gideon이 같은 값을 다시 읽어 옮겨 적었어요."
  digest: "sha256:fc84a7abae5bbd8055d30f3e094ef6f7bd4a1a9feaa24bdb3efb5484bc3adbcc"
---

# 리더의 랜딩 join이 공유 파일 때문에 막히지 않게요: card land 내부 join과 리더용 line-lease

## Intent

제출된 head의 base 뒤로 통합 팁(`NeXT`)이 움직이면 단일 `card land`는 `stale_base`로 거절하고 랜더에게 손수술을 시켜요: 팁의 새 워크트리에서 `git merge --no-ff <head>`로 머지를 만들고 그 머지 head를 다시 랜딩하는 길이에요(`skills/moai/references/flows/next-flow.md` 54행, `src/card/land.rs:631-641`). 그런데 그 수술이 공유 파일(profile `shared_files`) 충돌을 만나면 막혀요. 랜더에게는 카드 예약이 없어서 `card line-lease`를 못 받고(`reservation::fenced`는 그 카드의 holder 세션과 generation을 요구해요 — `src/ledger/reservation.rs:185-215`), 충돌 해결 쓰기는 공유 파일 가드에 거절돼요(`src/hook_guards.rs:1234-1241`). 손으로 푼 머지는 clean join이 아니라 `no_pass`가 되어 머지 커밋 자체의 새 판정이 필요해요(`src/card/land.rs:172-196`). 2026-12-09에 이 부류가 두 번 기록됐어요: PASS인 head 하나가 짝을 기다렸고(C-876, `docs/later.md:207`), 충돌 head는 land-batch가 떨어뜨려 레인이 손 join을 해야 했어요(C-886, `docs/later.md:211`).

한편 명령 안 join 기계는 이미 착지돼 있어요. `card land-batch`는 `git merge-tree --write-tree`와 `commit-tree`로 워크트리 없이 조인을 만들고(`src/card/land/batch.rs:586-665`), 충돌 head는 파일 이름을 말하고 떨어뜨려요. `card land-sync`도 같은 plumbing과 사설 워크트리 검사를 써요(`src/card/land/sync.rs:188-234`). 이 SPEC은 그 길을 단일 `card land`의 `stale_base` 자리로 옮겨요: merge-tree 판정이 clean이면 명령이 스스로 조인을 만들고, 조인 위의 wide check를 통과시킨 뒤, 원래 head의 감사 PASS로 조인을 덮어 같은 호출 안에서 착지해요. 오늘 승인된 SPEC-20261209-card-overlap-merge-tree의 `join:` 판정이 이 refusal에 이미 붙어 있어서, 충돌은 미리 파일 이름까지 말해요.

카드 기준이 "내부 join 또는 리더용 line-lease"를 물었기 때문에 이 선택은 Decisions 표의 D-1에 두고, 기각된 line-lease 쪽은 Non-goals에 기록해요. 착지 경로를 바꾸는 변경이라 tier 2이고, 이 SPEC의 승인이 구현의 선행 조건이에요.

## Docs

리더가 `card land <card> --head <40hex>`를 부르는데 팁이 앞서 있으면, 이제 그 자리에서 두 갈래로 갈라져요. merge-tree 판정이 clean이면 명령이 조인 커밋(첫 부모 = 팁, 메시지는 batch 조인형)을 만들고, 사설 워크트리에서 조인 위의 wide check를 돌린 뒤 그 조인을 같은 호출로 착지해요. 답의 `join`은 조인 커밋을, `join_of`는 원래 head를, `runs`는 검사 범위·종료·로그를 이름 대요. 충돌이거나 git이 판정할 수 없으면 오늘과 똑같은 `stale_base` 거절(`join: conflict in <paths>` 또는 `join: unjudged`)이 오고 아무것도 쓰지 않아요. `card land --preflight`의 clean stale head는 `would_land`에 조인 커밋을 이름 대고 아무것도 쓰지 않아요.

예: 두 레인이 `src/help.rs`를 각자 한 줄 고쳐 제출했고 첫 head가 착지해 팁이 움직였어요. 리더가 두 번째 head를 `card land`로 부르면, merge-tree가 깨끗한 삼방 결과를 내므로 명령이 조인을 만들어 wide check를 통과시키고 착지해요 — 손수술 워크트리도, 공유 파일 가드 거절도 없어요.

## Non-goals

- The leader-only line-lease path. C-702 already rejected it (decision note 12473: a lease proves permission, not content, and needs a human to list shared files every landing; USER-DECISION 12482 approved the merge-tree byte-proof direction instead, now landed as SPEC-20261203-shared-file-three-way-join). The card title names it as the alternative, so it is recorded here as settled.
- Changing the shared-file write guard or the three-way exception (`src/hook_guards.rs`): the internal join commit is made with `commit-tree` plumbing and never passes the tool-preflight; no guard text changes.
- `card land-batch`'s join behavior, its retry loop (`MAX_TIP_MOVES`) and the landing queue (`src/card/land/queue.rs`, held by C-862): unchanged.
- The hand-made merge head path (`card land --head <merge>` on a tip line): unchanged (REQ-9).
- Updating `skills/moai/references/flows/next-flow.md` (the hand-surgery paragraph at line 54) and other landing-flow prose: a separate docs card after this lands.
- C-757's worktree removal and C-862's queue automation: separate changes; the file overlap with them is a sequencing matter for the leader, recorded in Risks.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card land` judges a head whose first-parent line does not hold the integration tip and `git merge-tree --write-tree` of the tip and the head exits 0, the command shall land the clean join it builds from them — a merge commit whose first parent is the tip and whose tree is the merge-tree result — reading the verdict check for that join against the original head.
- REQ-2 (REQ-1): IF the wide check of the join exits non-zero, THEN the command shall refuse with the check result named, before any ledger row or ref move.
- REQ-3 (REQ-1): IF the merge of the tip and the head conflicts, or `git merge-tree` ends with a status other than 0, THEN the command shall refuse as `stale_base` with the join judgment it names today (`join: conflict in <paths>`, or `join: unjudged (<why>)`) and land nothing.
- REQ-4 (REQ-1): IF the integration tip moved between the join build and the branch compare-and-swap, THEN the command shall refuse without building a second join in the same call, and a run of the same call again builds the join on the new tip.
- REQ-5: When the command builds an internal join, the command shall first confirm that the caller is the session of the registered leader entry, the way `card land-sync` confirms it.
- REQ-6 (REQ-5): IF that confirmation refuses, THEN the command shall refuse before the join is built and write nothing.
- REQ-7: When `card land --preflight` judges a stale head whose join is clean, the command shall answer `would_land` naming the join commit it would land, with no ref moved, no ledger write and no check run.
- REQ-8 (REQ-7): IF the join of a previewed head conflicts or git cannot judge it, THEN the preview shall answer the same `stale_base` refusal with the join judgment that the landing names.
- REQ-9: When the head stands on the tip or the tip already holds it, the command shall land it with the checks of today unchanged, with no wide check and no join · failure: none — only the stale branch changes, so a hand-made merge head (`card land --head <merge>`) keeps the path of today.
- REQ-10: When the internal join lands, the answer shall name the join commit, the original head and the run record (range, exit, log) beside the landing fields · failure: none — it only adds fields.
- REQ-11: The message of an internal-join commit shall name the SPEC of the card, or the head alone when the card names none, and never a card number, in the form the batch join commits use · failure: none — a fixed format string.

## Acceptance

All checks are Rust tests in temporary repositories and a temporary HOME; none touches this machine's real checkout, worktrees or ledger. The new tests live in a new `tests/card/card_land_join_cli.rs` module of the `card` target; three existing tests that pin today's stale_base text are rewritten for the new behavior (AC-3, AC-7).

- AC-1 (REQ-1): a submitted head goes stale after the tip moves, and one `card land` call lands its clean join: the branch moves to the join commit, the card closes at the join head, the original head's PASS covers the join, and the answer names `join`, `join_of` and `runs` · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_stale_head_lands_its_clean_join_in_one_call)'`
- AC-2 (REQ-2): a seam check program that exits non-zero makes the landing refuse with the check result named, and the branch and the ledger are untouched · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_failed_wide_check_refuses_the_join_before_any_write)'`
- AC-3 (REQ-3): a conflicting head is refused with `join: conflict in <paths>`, a fake git exiting with another status is refused with `join: unjudged`; only the clean clause of the existing test changes to a landing assertion · verify: `cargo nextest run --locked --offline --test card -E 'test(card_overlap_cli::stale_base_names_the_join_before_a_worktree_exists)'`
- AC-4 (REQ-4): a git wrapper that moves the branch at update-ref time (the ac50 way) makes the landing refuse with `tip_moved`, with no second join in the same call and the card still open · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_tip_that_moved_under_the_join_refuses_without_a_second_join)'`
- AC-5 (REQ-5, REQ-6): a joinable head of a session that is not the registered leader ends in the leader refusal before any join is built · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::an_internal_join_needs_the_registered_leader_session)'`
- AC-6 (REQ-7, REQ-8): the preview of a clean stale head answers `would_land` with the join commit and writes nothing, and the preview of a conflicting head answers today's `stale_base` refusal · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::the_preview_names_the_join_it_would_land)'`
- AC-7 (REQ-9): the git calls of an on-tip landing and of a hand-made merge head are today's (the rest of the golden stays); the stale_base clause of the golden regenerates with `MOAI_n=1` and its diff is read back · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_boundary_cli::card_land_boundary_git_calls_of_land)'`
- AC-8 (REQ-1, REQ-11): the join commit message names the SPEC, carries the Moai-Spec / Moai-Session trailers and no card number, in the batch join form · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::the_join_commit_message_names_the_spec)'`
- AC-9 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8, REQ-9, REQ-10, REQ-11): the dangerous path runs with the real binary in a throwaway repository and HOME: two submitted heads that change the same shared file, the tip moves, one `card land` call lands the clean join; the conflicting counterpart is refused with the file names; a hand-edited join head keeps today's `no_pass` refusal. The three results go into the SPEC Result · verify: none — the danger-path run is recorded in the Result
- AC-10: the card receipt · verify: `moai check affected --card <base>..<head>` once at READY, `result=PASS` quoted in the READY note

## Scope

- write: `.moai/specs/SPEC-20261209-land-join-shared-files/spec.md`
- write: `src/card/land.rs` (the Stale branch internal join, the re-entry, the joined-once guard, the leader gate, the LandRequest field, the answer fields, the module comment)
- write: `src/card/land/batch.rs` (the join_message helper extracted as pub(super), one check_cmd None line in the batch LandRequest)
- write: `src/ops/card.rs` (the MOAI_TEST_LAND_CHECK seam, the card land help sentence)
- write: `tests/card/card_land_join_cli.rs` (new), one mod line in `tests/card/main.rs`
- write: `tests/card/card_land_cli.rs` (the stale parts of ac4 and ac50), `tests/card/card_overlap_cli.rs` (the stale_base join-judgment test), `tests/card/card_land_boundary_cli.rs` (the stale_base refusal test and a golden step for the join success)
- write: `tests/fixtures/land_boundary/land_git_calls.txt` (regenerated with MOAI_n=1)
- read-only: `src/card/land/check.rs`, `src/card/overlap.rs`, `src/card/landed.rs`, `src/card/follow.rs`, `src/card/guard.rs`, `src/card/land/scans.rs`, `src/landcore/mod.rs`, `src/ledger/reservation.rs` (the line-lease rejection evidence), `skills/moai/references/flows/next-flow.md` (the hand-surgery paragraph, unchanged here)
- forbidden: `src/hook_guards.rs` (C-793 holds it; this SPEC changes no guard), `skills/moai/**`, `CLAUDE.md`, `src/card/land/queue.rs` (C-862 holds it), the real repositories, worktrees, ledger and HOME of this machine (every test and the dangerous-path run use temporary ones), any widening of the branch CAS rules or of the landing verdict gates, any weakening of a gate

## Plan

1. SPEC approval comes first; no code before it. Implementation starts only after C-862, C-886 and C-873 have landed (they hold `src/card/land.rs`, `src/card/land/batch.rs`, `tests/card/main.rs` and the `tests/card/` folder); the base is re-read at that point.
2. Read the map again at the new base (`land.rs` Stale branch, `batch.rs` join and `run_check`, `sync.rs` make_merge, `overlap.rs` join_note, `check.rs` is_clean_join) and pin the refusal order in a comment.
3. RED: new `tests/card/card_land_join_cli.rs` (a `World` in the shape of `card_land_boundary_cli.rs`: temporary repository, registered leader session, receipt helper, seam script) plus the module line in `tests/card/main.rs`; rewrite the three existing stale_base pins for the new behavior; record the red table in a card note.
4. `src/card/land.rs`: add the `check_cmd` field to `LandRequest`; in the Stale branch, judge with `landcore::merge_tree_text(tip, head)` — non-clean ends in today's `stale_base` refusal (REQ-3); clean builds the join commit (batch-form message, REQ-11), refuses when the tip moved under a re-entry (REQ-4), re-enters the preflight (`preflight=Some(tip)`, head = join, `audited=Some(original head)`), runs the wide check through `batch::run_check` in a private worktree (REQ-2, D-3), re-enters `land_inner` for the move and the close; the answer gains `join`, `join_of`, `runs` (REQ-10). The internal-join path enters only after `batch::leader_reason(project, session, now, "land")` (REQ-5, D-5).
5. `src/card/land/batch.rs`: extract `join_message` as a `pub(super)` helper and call it from the batch; pass `check_cmd: None` in the batch `LandRequest`.
6. `src/ops/card.rs`: the `MOAI_TEST_LAND_CHECK` seam (the `cfg(debug_assertions)` pattern `sync.rs:589-616` pins) and the new `card land` help sentence.
7. Regenerate `tests/fixtures/land_boundary/land_git_calls.txt` with `MOAI_n=1` and read the diff: only the stale_base clause changes (merge-tree, commit-tree, the private worktree add/move/remove, the seam check call, update-ref).
8. Green, mutants, shape: every AC test passes, the untouched neighbor modules pass their named tests, one `guard-mutant:` line per new refusal branch (tier 2), `cargo fmt --all` and clippy.
9. The dangerous-path run of AC-9 in a throwaway repository and HOME, with the three results recorded in the SPEC Result.
10. READY: one `moai check affected --card <base>..<head>` on the head in this worktree, `result=PASS` quoted in the READY note; `<base>` is the NeXT tip read again from `moai card show C-894` at that moment.

## Interview

- none: 방향의 선택(내부 join vs 리더용 line-lease)은 카드 기준이 물은 것이지만, 원장이 이미 답을 줬어요 — C-702의 결정 노트 12473과 USER-DECISION 12482가 line-lease를 기각하고 merge-tree 바이트 증명을 승인했고, `docs/later.md` 207·211행(2026-12-09)이 단일 land의 내부 join을 원하는 변화로 적었어요. 남은 선택은 Decisions 표의 기본값으로 두고, 승인 질문은 카드 노트(LANE-BLOCKED kind=decision)로 리더에게 전달돼요.

## Risks

- Check cost: every stale single landing runs a full wide check (minutes). `card land-batch` stays the recommended path for several heads; `card land-sync` already pays the same cost for one. Visible in the answer's `runs` (range, exit, log).
- Tip movement: a tip move under the join refuses without a retry (D-6); on a busy repository the leader calls `card land-batch`, which retries (`MAX_TIP_MOVES`). The refusal text names the next action.
- Holder overlap (sequencing): `src/card/land.rs` and `tests/card/main.rs` are held by C-862, `src/card/land/batch.rs` by C-886, the `tests/card/` folder by C-873. Implementation waits for those landings and re-reads the base; the plan's line numbers are against 821d5987ac28.
- C-757 (unlanded worktree-removal change): the private worktree remove/prune path may change after it lands; the answer keeps a `worktree_left`-style field (batch REQ-8 shape) so a stuck worktree stays visible.
- Unreferenced objects: a refused clean join still leaves the join commit and tree objects (like a batch join); `git gc` collects them, and SPEC-20261209-card-overlap-merge-tree already approved the same cost.
- Preview promise: SPEC-20261206-land-preflight promises that a preview names "the same refusal a land would give now"; when a clean join becomes a landing, the preview must answer `would_land` instead — REQ-7/REQ-8 and AC-6 pin it.
- `git merge-tree --write-tree` needs git 2.38.0 or later (already a dependency of SPEC-20261209-card-overlap-merge-tree; this machine has 2.54.0). The Windows minimum is unverified; C-893 (Windows cleanup) is in progress. Any exit other than 0 or 1 refuses fail-closed as `join: unjudged`.
- Double judgment: the preflight re-entry plus the final re-entry run the cheap checks twice (batch already does, `batch.rs:1070-1083` against `1200-1211`). Small, kept for consistency.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The sanctioned path is the internal join alone; the leader line-lease is a rejected non-goal | C-702 rejected it (decision note 12473: a lease proves permission, not content, and needs a human to list shared files every landing; USER-DECISION 12482 approved the merge-tree byte-proof), and `docs/later.md:207`/`:211` ask for exactly this internal join. **The user decides this.** | a recorded decision adds the lease path later |
| D-2 | The internal join is always on for a stale clean head, no flag | what `docs/later.md` asks for; a flag would keep the manual path as the default and revive the C-702 problem | add a flag in a later revision |
| D-3 | The join's wide check is re-run like the batch's, and the scans are covered by that own run when it can read receipts, else by today's judgment | `batch.rs:861-863` and `scans.rs:86-97`; the join tree is content the lane's check never saw. The wide check itself is common to both options | raise to the sync rule (forced own receipt) in a later revision |
| D-4 | The join commit message uses the batch join form (`merge(next-flow): <SPEC> into <branch>, head <head12>`, Moai-Spec / Moai-Session trailers, no card number) | one form for all join commits keeps the audit and the reading single; the card-number ban is a repository rule | a revision changes the form |
| D-5 | The registered-leader gate covers the internal-join path only (`batch::leader_reason(project, session, now, "land")`); on-tip and inside landings keep today's `--by leader` word check | the join plus wide check is what land-sync and land-batch already bind to the registered leader; an on-tip landing is today's behavior and its tests stay | a revision widens or drops the gate |
| D-6 | A tip move between the join build and the compare-and-swap refuses with no same-call retry (the land-sync way) | one call is the leader's to repeat; a retry loop would double the wide check. Several heads already retry in `card land-batch` | a later revision adds the `MAX_TIP_MOVES` reuse |
| D-7 | The hand-made merge head path (`card land --head <merge>`) stays as it is | a hand-made merge head stands OnTip, so the Stale branch never catches it; the conflict-repair path (a tier 2 review join) keeps its way | none needed (non-change) |

## Result

브랜치 `spec/land-join-shared-files-20261209`에서 구현됐어요(SPEC 리비전 1 기준). RED 커밋 `e80a90f29173305b7ac8dbc760a66826be9717bd`(10/10 EXPECTED_RED — 새 모듈 6개와 재작성 4핀 전부 의도한 단언에서 실패), GREEN 커밋 `143d296f248194f023b2e20850476ff8b65ecb52`(내부 join 구현), joined-once 핀 커밋 `593eed416e69fcf18b9d712a4b88699a8646a103`(wide check 중 팁 이동 시나리오 — 재리뷰 중 뮤턴트 3 생존으로 발견한 미고정 가드를 채움).

- REQ-1·REQ-11: Stale 갈래(src/card/land.rs)가 merge-tree 판정이 clean이면 조인 커밋을 만들어요(첫 부모 = 팁, `batch::join_message`의 batch 조인형 — SPEC 이름, 카드 번호 없음). REQ-2: wide check가 0이 아닌 종료로 끝나면 `check_failed: the wide check exited <n> on the join <join>; its log is <path>`로 거절해요. REQ-3: conflict·unjudged·git 오류는 오늘의 `stale_base` 거절(`join: …` 판정 포함)을 유지해요. REQ-4: 재진입이 audited를 싣고 Stale로 돌아오면 `builds no second join: run the same call again…`으로 거절해요(재조인 없음). REQ-5·6: 내부 join은 `batch::leader_reason(…, "land")` 통과 뒤에만 진행해요. REQ-7·8: `--preflight`의 clean stale head는 `would_land`에 join·join_of를 붙여 답해요. REQ-9: on-tip·손 머지 경로는 오늘 그대로예요. REQ-10: 답이 join·join_of·runs(range·exit·log·scans_covered)를 이름 대요.
- 검증: `cargo nextest run --locked --offline --test card` → 2013 tests run: 2013 passed(card_land_join_cli 7개 — AC-1~2·4~6·8 6개와 joined-once 핀 1개 — 재작성 4핀, 골든, 이웃 전부 포함; fmt 뒤 최종 트리에서 두 번 관측), `cargo clippy --offline --locked --all-targets -- -D warnings` exit 0, `cargo fmt --all` exit 0.
- 가드 뮤턴트 4건 모두 관측(각 1회, heavy slot, exit 100): ① 리더 게이트 무효화 → `an_internal_join_needs_the_registered_leader_session` 실패 ② `run.exit != 0`을 `< 0`으로 → `a_failed_wide_check_refuses_the_join_before_any_write` 실패 ③ 세 재진입의 audited를 None으로 → `a_tip_move_during_the_wide_check_refuses_without_a_second_join` 실패(이 테스트는 뮤턴트 3의 첫 변이가 생존해 발견한 미고정 가드를 채운 것 — 첫 변이는 테스트 시나리오가 실행하지 않는 줄이라 생존했고, 올바른 변이는 재진입 LandRequest의 audited 무효화) ④ join_message의 SPEC 이름 제거 → `the_join_commit_message_names_the_spec` 실패. 전부 원복 뒤 `git diff` 0줄 확인.
- 위험 경로 실측(AC-9): 실제 바이너리·임시 저장소·임시 HOME에서 세 시나리오를 한 번 실행 — ① 같은 공유 파일을 바꾼 두 제출 head + 팁 이동 뒤 `card land` 한 번 호출로 clean 조인 착지(`a_stale_head_lands_its_clean_join_in_one_call` PASS) ② 충돌 상대는 파일 이름과 함께 거절(`stale_base_names_the_join_before_a_worktree_exists` PASS) ③ 손 편집 머지 head는 no_pass 거절 유지(`a_resolved_or_edited_merge_is_refused_with_the_paths_the_auditor_must_read` PASS). nextest 3 run: 3 passed, exit 0.
- not_run: AC-2(실제 Windows run — 다음 Windows 실행에서 측정), 전체 cargo test(티어 2 캡 — named 모듈 2개: card, install::·program::의 lib 필터는 가드 관측 때 실행), Windows·Linux 실측.
- 편차: plan 대비 (1) 골든 재생성 변수는 MOAI_n이 아니라 MOAI_LAND_BOUNDARY_WRITE=1이에요 (2) 골든의 stale 시나리오는 세션 None이라 초록 뒤 리더 거절이 되어 시나리오를 재작성했어요 (3) preview가 preflight 재진입을 돌게 한 것은 SPEC-20261206의 "지금 착지가 내는 같은 거절" 약속 유지 때문이에요(관측 근거: preview would_land / 착지 authors_unknown) (4) AC-4·AC-8·ac4 2절의 픽스처·단정 수정은 단정 의도를 유지해요(green-slice.md 편차 6건 전문).
