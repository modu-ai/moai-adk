---
id: SPEC-20261221-gc-plan-merged-clean
title: "병합되고 깨끗한 워크트리를 remove 후보로 올리는 규칙의 빈 곳을 메워요"
status: approved
revision: 1
created: 2026-12-21
approval: {by: user, at: 2026-12-21, basis: "사용자 선택 2026-12-21 리더 채팅 AskUserQuestion(USER-DECISION 노트 15913): gc-plan SPEC '승인 (Recommended)', D-1 레인 메모 '보고 폴더로 옮긴 뒤 제거 (Recommended)', D-2~D-5 초안 기본안. 승인 범위는 명령 수정까지이고 실제 삭제는 랜딩 뒤 따로 확인", digest: "sha256:ac93811144710cf8bdd762765f3849e7fa40d4c4832545b355e87963c6c6c826"}
---

# 병합되고 깨끗한 워크트리를 remove 후보로 올리는 규칙의 빈 곳을 메워요

## Intent

리더는 `moai worktree-gc-plan . --integration-ref NeXT`가 워크트리 1,245개 중 remove 0·trim 2·skip 1,243을 내고 867개를 `no_build_output`으로 건너뛰어서, "병합됐고 깨끗한 워크트리를 remove 후보로 보는 규칙이 없다"고 읽었어요. 코드를 읽고 두 계획을 다시 재어 보니 원인이 둘로 갈려요.

1. **`worktree-gc-plan`은 설계상 remove를 내지 않아요.** 이 계획은 `.claude/worktrees/`의 워크트리를 `build_only`로 다뤄서 `trim` 또는 `skip`만 답해요(`src/worktree_gc.rs:214`, `:231`; SPEC-20261129-worktree-build-trim REQ-1). 빌드 출력이 없으면 `nothing_to_trim`이라 병합 여부조차 읽지 않고 `no_build_output`으로 끝나요(`:2201`, `:2251`). 이 이유 개수는 "지울 수 없다"가 아니라 "이 계획의 일이 아니다"예요. 병합되고 깨끗하고 예약 없는 워크트리를 통째로 remove 후보로 올리는 규칙은 `worktree-remove-plan`(`Pace.remove_place`, SPEC-20261201-worktree-remove-confirm)에 이미 있고, 예약·열린 파일·프로세스·잠금·최근 변경·레인 현재 디렉터리 확인도 같은 `decide`를 지나가요.
2. **진짜 막힘은 remove-plan 쪽의 무시 파일이에요.** 같은 시점(2026-12-21 13:16~13:31 KST, tip `862a5ac574`, 예산 900000ms, 부하 약 25)에 `moai worktree-remove-plan . --integration-ref NeXT`를 읽기 전용으로 돌린 답이에요.

| 계획의 판정 | 개수 |
| --- | --- |
| remove | 62 |
| skip: `ignored_files_outside_build_output` 하나뿐 | 579 |
| skip: `untracked_files`가 있음(무시 파일 포함 80) | 121 |
| skip: `preserved_location`(`.claude/worktrees` 밖·깊은 경로) 계열 | 137 |
| skip: `not_merged` 계열 | 106 |
| skip: `nested_worktree` 계열 | 61 |
| skip: `tracked_changes` 계열 | 40 |
| skip: 프로세스·열린 파일·최근 변경·예약 등 | 약 20 |
| 예산이 끝나 평가 못 함(`remaining`) | 4 |

후보는 모두 1,118개(remove 62 + skip 1,056)예요. "계열" 행은 이유가 겹쳐서(예: `nested_worktree`와 `not_merged`) 행의 합이 후보 수보다 커요.

579개가 한 이유로 막혀 있어요. 그 안의 남은 무시 파일을 종류로 묶으면(`ignored_kept` 기준) 다음과 같아요.

| 막는 종류 | 그 종류까지 규칙이 덮으면 풀리는 워크트리(누적) | 왜 지금은 남나요 |
| --- | --- | --- |
| `target/.nextest-git-bin`(218곳에 있음) | 2 | 폴더 안이 시스템 `git`을 가리키는 **심볼릭 링크** 하나예요. 규칙은 일반 파일만 받으므로(`worktree_gc.rs:918`) 링크가 남아요 |
| 위에 더해 `target/check-affected-*`·`target/submit-*`(옛 형식 영수증) | 29 | 영수증 인식이 오늘의 폴더 모양만 받아요(`evidence_kind`, `:1352`). 예: `submit-<12hex>`가 다섯 게이트 로그 대신 `06-check_affected.log`를 가진 옛 모양 |
| 위에 더해 `target/windows-stand-ins`(37)·`target/flycheck0`(29) | 37 | 규칙표에 없어요 |
| 위에 더해 `docs-site/dist`(25) | 62 | 규칙표에 `docs-site/.astro/`만 있어요 |
| 나머지 | 514는 그래도 막혀요 | 레인이 `target/<이름>/`에 남긴 메모·로그·테스트 폴더(`audit`·`agent-*`·`leader`·`land-scans`·`hook-*-tests` 등)와 `docs/*` 사본 11곳 |

기계가 만든 종류만 덮으면 최대 62개가 더 풀려요(겹치는 워크트리가 있어 합이 아니라 누적 개수예요). 나머지 514개는 사람이 남긴 메모일 수 있어서 규칙이 아니라 사용자 결정이 필요해요(D-1). CLAUDE.md는 "`target/<name>/`의 메모와 로그는 카드가 열려 있는 동안만 두고, 남길 것은 카드나 SPEC에 옮긴다"고 이미 말해요.

이 SPEC은 (a) gc-plan의 `no_build_output`이 틀린 곳을 가리키지 않게 하고, (b) 기계가 만든 무시 파일 규칙의 빈 곳을 메우고, (c) 레인 메모 폴더를 어떻게 할지 사용자 결정을 받아요. 지우기는 tier 2라서 이 SPEC의 승인이 구현 조건이고, 실제 삭제는 구현이 랜딩된 뒤 리더가 계획을 사용자에게 보여 주고 따로 확인받아요.

## Docs

`moai worktree-gc-plan`의 답에 `removal_route`가 더해져요. `.claude/worktrees/` 안에서 `no_build_output` 하나로 건너뛴 워크트리가 몇 개이고 그 판정은 `moai worktree-remove-plan`이 한다는 안내예요. 후보 판정과 `plan_digest`는 그대로예요. `moai worktree-remove-plan`은 옛 형식의 검사 영수증과 `target/.nextest-git-bin`의 링크, `target/windows-stand-ins`, `target/flycheck0`, `docs-site/dist`가 병합된 워크트리의 remove를 더는 막지 않아요. 각 후보의 `disposable_rules`에 통과한 규칙 이름이 나와요. 예: 병합된 워크트리에 `target/.nextest-git-bin/git`(링크)만 남았으면 `remove`이고 `disposable_rules`에 `nextest_git_bin`이 있어요. 계획의 `apply` 줄은 `--cursor`와 `--max-checked`를 함께 실어서 그대로 붙여 넣으면 같은 페이지를 다시 계산해요.

## Non-goals

- `worktree-gc-plan`이 remove를 내게 하지 않아요(D-2). 그 계획의 `trim` 전용 설계와 digest는 그대로예요.
- 막는 사유(커밋 안 된 변경, 추적 안 되는 파일, 열린 파일, 도는 프로세스, 살아 있는 예약, 잠금, 최근 변경, 레인의 현재 디렉터리, 설치 폴더, 읽지 못한 사실)는 하나도 느슨하게 하지 않아요.
- 병합되지 않은 워크트리와 스쿼시로만 병합이 확인되는 워크트리는 규칙 확장으로 remove되지 않아요(조상 병합만).
- `.claude/worktrees/` 밖(`~/.moai/worktrees`, `preserved_location` 137개)은 이 SPEC의 범위가 아니에요.
- `worktree-remove-apply`의 확인된 줄 재검사와 digest 규칙은 바꾸지 않아요. 같은 규칙표를 읽는 것만 같아져요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `worktree-gc-plan` lists a worktree of the place as `skip` with `no_build_output` as its only reason, the answer shall count it in a `removal_route` block that names `worktree-remove-plan` as the command that judges it for removal. · failure: none — the block is read-only text outside the candidates and the digest
- REQ-2: When the removal preview reads a link inside `target/.nextest-git-bin/` of an ancestor-merged worktree and the link's folder is a real folder, the plan shall count the link as disposable under the rule `nextest_git_bin` without following it.
- REQ-3 (REQ-2): IF a disposable rule meets a link in any other place, a link whose folder is itself a link, or a special file, THEN the plan shall keep the worktree out of `remove` with `ignored_files_outside_build_output`.
- REQ-4: When a `check-affected-<12hex>` or `submit-<12hex>` folder of an earlier generation holds only regular files whose names a table of earlier receipt forms lists, the plan shall recognize the folder as evidence of its kind.
- REQ-5 (REQ-4): IF one entry of such a folder is a link, a folder, a file the table does not list or a file that cannot be read, THEN the plan shall leave the whole folder as a kept entry.
- REQ-6: When the removal preview reads regular files below `target/windows-stand-ins/`, `target/flycheck0/` or `docs-site/dist/` of an ancestor-merged worktree, the plan shall count them as disposable under a rule named for each folder. · failure: none — a link or special file below them is REQ-3's refusal and a folder outside these three stays as today
- REQ-7: While a worktree has a live reservation, a lock, a process or a file held open in it, is the lane's current directory, or is not an ancestor of the integration tip, the plan shall keep it out of `remove` whatever its ignored files are.
- REQ-8: When the plan answers with a `next_cursor`, its ready-made `apply` line shall carry both `--cursor` and the `--max-checked` the plan ran with, with the cursor quoted for the shell. · failure: none — a missing or wrong flag makes the apply recompute a different page, which the digest gate refuses as `stale or altered plan`
- REQ-9: Where D-1 is answered B, when an ancestor-merged worktree whose card's reservations have all ended holds a direct child folder `target/<name>/` that no rule names, the plan shall list it as an evidence move to the project's reports folder. · failure: none — an unresolvable reports folder keeps today's skip (the evidence SPEC's fail-closed rule)

## Acceptance

- AC-1 (REQ-1): the `worktree-gc-plan` answer of a temporary project with two merged place worktrees that have no `target/` carries `removal_route` with `skipped_no_build_output` 2 and the command name, and its `plan_digest` equals the one of the same project before the change · verify: `cargo nextest run --locked --offline --test worktree_gc removal_route`
- AC-2 (REQ-2, REQ-3): a merged worktree whose only ignored entry is `target/.nextest-git-bin/git` as a link plans `remove` with `disposable_rules` `nextest_git_bin`, and the link's target file is still there after the apply; the same worktree with a link elsewhere, with a link behind a linked folder and with a socket stays `skip` · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm disposable_nextest`
- AC-3 (REQ-4, REQ-5): a merged worktree holding an earlier-form `submit-<12hex>` and `check-affected-<12hex>` folder plans `remove`, and one extra file, link or subfolder in either folder keeps it `skip` · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm earlier_receipt`
- AC-4 (REQ-6): a merged worktree holding regular files below the three folders plans `remove` with one rule name each, and a worktree with an unlisted ignored file stays `skip` · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm disposable_stand_ins`
- AC-5 (REQ-7): a live reservation, a lock, a running child process, a file held open, the lane's current directory and a not-merged head each keep a worktree that otherwise passes AC-2 to AC-4 at `skip` with today's reason · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm`
- AC-6 (REQ-8): the `apply` line of a plan run with `--max-checked 2` carries `--cursor '<path>'` and `--max-checked 2`, and running that line removes only the confirmed page · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm the_apply_line_carries_the_page`
- AC-7 (REQ-9): with D-1 = B, a settled merged worktree holding `target/audit/note.md` plans `remove` with an evidence move of that file, its apply moves the bytes before the removal, and an open reservation or an unresolvable reports folder keeps today's skip · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence lane_notes`
- AC-8 (REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7): the dangerous path runs for real in a temporary repository and HOME: `worktree-remove-plan` and `worktree-remove-apply` over a merged worktree with the `.nextest-git-bin` link (removed, link target intact), one with a link elsewhere, one with a file held open by a live child, one a reservation names, and one that is the lane's current directory (all four kept), and the READY receipt names that run and its log folder · manual: the auditor reads the READY receipt and the throwaway log folder.
- AC-9 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8, REQ-9): the existing worktree modules pass unchanged · verify: `cargo nextest run --locked --offline --test worktree_gc --test worktree_gc_apply --test worktree_remove_confirm --test worktree_gc_moai_evidence --test worktree_gc_hygiene --test worktree_gc_slots --test worktree_gc_claude_place --test worktree_gc_install_dir`
- AC-10 (REQ-2, REQ-3, REQ-4, REQ-5, REQ-6): the same `moai worktree-remove-plan . --integration-ref NeXT` over this repository, run on the installed build after the landing, reports the before and after `remove` counts, and the Result records them (62 before, at tip `862a5ac574`) · manual: the leader reads the two plan answers.

## Scope

- write: `src/worktree_gc.rs`, `src/ops/worktree_gc_plan.rs`, `src/ops/worktree_remove_plan.rs`
- write: `tests/worktree_gc.rs`, `tests/worktree_remove_confirm.rs`, `tests/worktree_gc_moai_evidence.rs`
- write: `.moai/specs/SPEC-20261221-gc-plan-merged-clean/spec.md`
- read-only: `src/ops/worktree_remove_apply.rs`, `src/ops/worktree_gc_apply.rs`, `src/home_write.rs`, `src/state_root.rs`
- forbidden: `CLAUDE.md`, `skills/**`, the removal command itself (`git worktree remove` without `--force`, the brief re-check before it) and the deletion and permission rules of the apply

## Plan

1. Write the failing tests of AC-1 to AC-7 in temporary projects (a link behind a real folder, a link behind a linked folder, an earlier-form receipt, the three folders, a reservation, a held-open file, the current directory).
2. Read the earlier receipt forms from the 579 blocked worktrees (read-only: folder names and file names, never contents) and write them into one table with the rule that names each; the table, not code, is what widens.
3. Add the link case to the disposable rules (a link counts only when its parent folder is a real folder and the walk never follows it), the three folders to the table, and the earlier receipt forms to `evidence_kind`.
4. Add `removal_route` to the gc-plan answer outside the digest, and `--max-checked` plus a quoted cursor to the remove-plan `apply` line.
5. If D-1 = B, extend the evidence move to a `target/<name>/` folder of a settled merged worktree through the existing move-then-remove apply.
6. Run the dangerous path of AC-8, the card check and `moai spec check`; fill the Result with the before and after counts of AC-10.

## Risks

- A link rule can delete through a link if the walk follows it. The rule counts the link only when it is the entry itself and its folder is a real folder; the removal deletes the folder with `git worktree remove`, which unlinks the link and never reads its target. AC-2 and AC-8 check that the target file is still there.
- Widening the receipt table can hide a receipt a person wanted. A receipt of an earlier generation is a log of a check that already ran; the closed card holds the quoted result. A receipt the table does not list stays kept, so a mistake in the table errs toward keeping.
- The counts above are one read at a high machine load (about 25); a plan at another time can differ by the lanes' own work. The Result records both reads with the tip they ran on.
- Deleting worktrees lowers the count but frees little disk (the earlier plan measured about 13 GiB for 31 worktrees); the disk numbers the card asks for come from the remove-plan `before_free_bytes` and a `df` read.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | **User pick.** What happens to a lane's `target/<name>/` notes and logs in a settled, merged worktree (514 of the 579 blocked): **A** keep them as kept entries (the worktrees stay and the count does not fall), **B** move them to `~/.moai/reports/<project>/` through the existing evidence move before the removal, **C** delete them with the worktree. Recommended: **B**. | CLAUDE.md says such notes are kept only while the card is open and that what must survive goes into the card or SPEC; B keeps the bytes in one reports folder, so no note is lost, and reuses the move-then-remove apply of SPEC-20261204-worktree-gc-moai-evidence. C loses what a lane did not copy; A leaves 514 worktrees. B grows the reports folder by the size of those notes (not measured yet; the Result records it). | Stop moving; the reports folder keeps what was moved |
| D-2 | `worktree-gc-plan` stays trim-only and only names the right command (`removal_route`); remove is judged by `worktree-remove-plan`. | SPEC-20261129 REQ-1 and the 2026-12-01 split made the two plans on purpose; making gc-plan remove would change its digest and its apply, which `card land` and `optimize` read. The leader's count of 867 came from using the trim plan for a removal question. | Drop `removal_route` |
| D-3 | Apply is not in this SPEC's code: `worktree-remove-apply` and its confirmed-lines re-check are not changed. Removal happens in pages with `--max-checked`; the first page is **100** examined worktrees, the leader raises it only after the first page's digest matched and its removals read back. | The apply already takes `--cursor` and `--max-checked` (SPEC-20261210-cleanup-pages) and re-checks each confirmed line (SPEC-20261213); the open gap is only the `apply` line of the plan (REQ-8). A full read took about 15 minutes at load 25, so a page is the unit the user can confirm. | Raise or lower the page size; no code undoes it |
| D-4 | The 62 plus the machine-made class (up to 62 more) are the only removals this SPEC enables for the user to confirm; the actual removal list is shown by the leader after the landing and confirmed separately. | Same condition as the approved SPEC-20261210-cleanup-pages (decision log 207): an approval covers the command change, not the deletion. | none — nothing is deleted by this SPEC |
| D-5 | The 137 `preserved_location` and the 106 `not_merged` worktrees stay out. | Out of the place or carrying commits the integration branch lacks; deleting them would lose work. | none |

## Interview

- Q1: 이 SPEC 1판(D-1~D-5)을 승인할까요? → A: 승인 (Recommended), D-1은 보고 폴더로 옮긴 뒤 제거 — 리더 채팅 질문 2026-12-21, USER-DECISION 노트 15913.

## Result

구현 head를 기준으로 적어요. 카드 세트 체크는 `check-affected base=862a5ac57483 head=bafccbb6ec8b targets=130 selection=card … result=PASS`(전 단계 exit 0, 폴더 `target/check-affected-bafccbb6ec8b`)예요.

- AC-1 met: `removal_route`는 `worktree-gc-plan`에서만 붙고 digest 계산 뒤에 더해져요(`tests/worktree_gc.rs removal_route_counts_the_skips_without_build_output`, 같은 계획을 두 번 읽어도 digest 동일). 변이 m5(조건에서 `no_build_output` 단독 검사 제거)가 이 테스트에 잡혀요.
- AC-2 met: 병합된 워크트리의 `target/.nextest-git-bin/git` 링크는 `remove`이고 `disposable_rules`에 `nextest_git_bin`이 나오며 링크 대상 파일은 apply 뒤에도 남아요. 다른 폴더의 링크, 링크 뒤의 폴더, FIFO는 `skip`이에요. 변이 m1(링크 허용을 모든 규칙으로 넓힘)이 `disposable_a_link_elsewhere…`에 잡혀요.
- AC-3 met: 옛 형식 `submit-<12hex>`(`06-check_affected.log` 포함 등 표에 있는 라벨)와 요약 없는 `check-affected-<12hex>`(head가 NeXT에 병합된 경우만, `os-windows.txt` 등 표의 파일)는 `remove`이고 `evidence_kinds`가 `check_affected`·`submit`이에요. 표에 없는 파일, 링크, 하위 폴더, NeXT에 없는 head는 `skip`이에요(m4: 병합 확인 제거가 잡혀요).
- AC-4 met: `windows-stand-ins`, `flycheck0`, `docs-site/dist`의 일반 파일은 규칙 이름 `windows_stand_ins`, `flycheck_cache`, `docs_site_dist`로 `remove`예요. 표에 없는 파일이 있으면 `skip`이에요. 변이 m3(노트 분류가 규칙이 이름 붙인 폴더를 가로챔)은 그 폴더만 남은 워크트리 케이스로 잡혀요.
- AC-5 met: 실제 자식 프로세스(열린 파일, 현재 디렉터리)와 예약, 링크가 있는 워크트리는 `skip`이고(`the_dangerous_path_runs_for_real_and_keeps_what_the_guards_name`), 변경 있음·최근 변경·잠금·미병합은 기존 테스트가 계속 지켜요. 잠금과 미병합은 새 케이스를 따로 더하지 않았어요.
- AC-6 met: 계획의 apply 줄은 `--max-checked`를 이미 실었고, 빠져 있던 것은 `--cursor` 값의 따옴표뿐이었어요. 이제 `shell_word`로 한 단어가 돼요(`the_apply_line_carries_the_page`, 공백이 든 경로로 셸에 읽혀 실행까지 확인). 변이 m6(따옴표 제거)이 잡혀요.
- AC-7 met(부분): 지명 폴더 규칙에 없는 `target/<이름>/`는 NeXT에 병합된 워크트리에서만 `lane_notes` 증거로 보고 폴더 통째로 보고 폴더로 옮긴 뒤 제거해요. 링크, `.git`, 병합되지 않은 head는 `skip`이에요. 변이 m2(링크 허용)와 m7(apply 재확인에서 분류를 끔)이 잡혀요. 열린 예약이 있는 경우는 `live_claim`으로 막히고(AC-5 실행), 보고 폴더를 못 구하는 경우는 기존 코드의 fail-closed 경로를 그대로 쓰며 이 SPEC용 테스트를 따로 더하지 않았어요(not_run).
- AC-8 met: AC-5의 실제 실행 테스트가 임시 저장소와 임시 HOME에서 `worktree-remove-plan`과 `worktree-remove-apply`를 기계의 실제 프로세스 표로 돌려요. nextest 링크 워크트리는 제거되고 링크 대상은 그대로이며, 링크 / 열린 파일 / 예약 / 현재 디렉터리 네 개는 남아요.
- AC-9 met(부분): 카드 세트 체크가 `worktree_gc` 영역의 타깃 130개를 돌려 모두 PASS예요. 이 안에서 `worktree_gc`(15), `worktree_gc_moai_evidence`(18), `worktree_remove_confirm`(26)을 따로도 돌려 모두 통과했어요. 기존 케이스 하나를 바꿨어요: `disposable_an_unlisted_file_a_link_or_a_mark_keeps_the_skip`의 `lookalike`(`target/check-affected/summary.txt`)는 REQ-9로 이제 `lane_notes` 이동 대상이라 그 케이스를 빼고 이유를 주석으로 적었어요. 이 한 건은 "기존 모듈이 그대로 통과"의 예외예요.
- AC-10 not_run: 설치된 빌드로 랜딩 뒤에 리더가 앞뒤 `remove` 수(앞: tip `862a5ac574`에서 62)를 읽어 적어요.

범위 밖으로 둔 것: `merged-11.log` 같은 표에 없는 옛 파일명은 계속 사람 몫(`skip`)이고, 폴더 규칙 표 파일과 노트가 함께 있는 워크트리는 이동과 삭제를 섞지 않는 기존 설계대로 `skip`이에요. 실제 삭제는 이 카드가 하지 않아요.
