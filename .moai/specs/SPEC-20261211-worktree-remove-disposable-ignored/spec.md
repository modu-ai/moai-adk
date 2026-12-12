---
id: SPEC-20261211-worktree-remove-disposable-ignored
title: "머지된 워크트리의 버려도 되는 무시 파일이 remove를 막지 않게 해요"
status: approved
revision: 1
created: 2026-12-11
approval:
  by: user
  at: 2026-12-11
  basis: "리더 결정 노트 14587과 결정 로그 236(2026-12-11 18:01 KST): 사용자가 리더 창의 선택 질문에서 \"승인 (Recommended)\"을 골랐어요. D-1~D-5 기본값 그대로이고, 열린 질문 항목(나머지 hook 테스트 폴더, .playwright-mcp, 레인 노트 폴더)은 목록에 넣지 않아요. 승인 대상 digest는 리더가 head 73afb4023d99390241208a50eaf1ccf8314b2169에서 읽은 값이에요."
  digest: "sha256:028a3bd743b647954c64ac0ddaab77af30bbfc62d31ca3ff125ec2915787ecc0"
---

# 머지된 워크트리의 버려도 되는 무시 파일이 remove를 막지 않게 해요

## Interview

- Q1: 무엇을 막고 있어요? → A: 머지된 워크트리 798개가 버려도 되는 무시 파일 때문에 remove되지 못해요(결정 233).
- Q2: 승인 뒤 순서는? → A: RED 테스트, 규칙 표, 계획과 apply 재확인, digest 좁히기, GREEN, 체크 결과와 위험 경로 실행 순서예요.

## Intent

`moai worktree-remove-plan`은 통합 브랜치에 이미 머지된(조상) 워크트리 798개를 `ignored_files_outside_build_output` 사유로 건너뛰어요(2026-12-11 16:44 KST 측정, 전체 1,318개 중 remove 121개·skip 1,197개). 남은 파일은 거의 전부 지워도 되는 것이에요: 상태 폴더의 옛 이름 사본, 자동 생성된 검사 결과 폴더, 테스트 임시 폴더, 도구 캐시, `.worktreeinclude`로 복사된 뒤 원본과 달라진 설정·지침 사본이에요. 사용자 결정 233이 "버려도 되는 무시 파일 목록을 정해 머지된 워크트리에 한해 remove를 막지 않게" 하라고 했어요. 이 SPEC은 그 목록과 근거를 적고, 같은 계획의 apply가 두 번 `stale_plan`으로 거절된 문제를 함께 풀어요: 미리보기가 약 20분 걸리는 동안 레인이 일해 건너뛴 항목이 바뀌면 digest가 달라져서, 지금은 apply가 거의 항상 낡은 계획으로 거절돼요. 이 SPEC은 digest를 remove 항목만으로 계산하게 해요.

## Docs

`moai worktree-remove-plan`의 후보에는 머지된 워크트리에 남은 무시 파일 중 목록에 든 것이 더는 `ignored_files_outside_build_output`을 일으키지 않아요. 그 워크트리는 다른 막는 사유가 없으면 `remove`가 되고, 후보 한 건에 어떤 규칙으로 통과했는지 `disposable_rules`(규칙 이름 배열)가 나와요. 목록 밖 무시 파일이 하나라도 있으면 지금처럼 skip이에요. `plan_digest`는 remove 후보(경로, head, 판정 근거)만 묶으므로, 건너뛴 항목이나 총계가 바뀌어도 digest는 그대로예요. 예: 레인이 다른 워크트리에서 일하는 동안 미리보기를 읽고, 사용자 확인 뒤 같은 digest로 `moai worktree-remove-apply`를 실행하면 remove 목록이 같은 한 거절되지 않아요. `moai worktree-gc-plan`과 `-apply`의 digest는 그대로예요.

## Non-goals

- 머지되지 않은 워크트리와 스쿼시 머지로만 확인되는 워크트리는 이 목록으로 remove되지 않아요(조상 머지만).
- 막는 사유(커밋 안 된 변경, 추적 안 되는 파일, 열린 파일, 도는 프로세스, 살아 있는 예약, 최근 변경, 설치 폴더, 확인할 수 없는 사실)는 하나도 느슨하게 하지 않아요.
- 목록에 없는 무시 파일(비공개 문서 사본, 레인이 `target/<이름>/`에 남긴 노트와 로그, `.playwright-mcp/` 등)은 이 SPEC이 정하지 않아요. 아래 Decisions D-1의 열린 질문이에요.
- `worktree-gc-plan`·`worktree-gc-apply`·카드 랜딩 정리·`optimize`·`hygiene`의 동작과 digest는 바꾸지 않아요.
- apply가 미리보기의 remove 목록만 다시 확인하게 하는 빠른 경로(D-4의 선택지 B)는 이 SPEC의 기본 범위가 아니에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the removal preview reads the ignored files of a worktree that is an ancestor of the integration tip, the plan shall count a regular file that matches one rule of the disposable table as disposable and leave it out of the count that raises `ignored_files_outside_build_output`. · failure: none — a file that matches no rule stays counted by REQ-3
- REQ-2: When every ignored file of such a worktree is safe under today's table or disposable and no other blocking reason holds, the plan shall list the worktree as `remove` and name the matched rules in a `disposable_rules` array of the candidate. · failure: none — every other case keeps the skip of REQ-3 and REQ-4
- REQ-3: The plan shall keep a worktree out of `remove` when one ignored file matches no safe or disposable rule, when an ignored entry is a link, a special file, a `.git` mark or another worktree of this clone, or when the worktree is only squash merged.
- REQ-4: The plan shall keep every other blocking reason of today unchanged: a tracked change, an untracked file, an open file, a running process, a live reservation or claim, a change inside the recent window (a disposable file's modification time counts toward that window), an install folder, a build-output census it cannot read and an ignored-file count past the census limit.
- REQ-5: When `worktree-remove-apply` re-checks a `remove` entry right before the removal, the re-check shall classify the fresh ignored files with the same table and refuse the entry with `files_outside_build_output` when one file matches no rule. · failure: none — a refused entry is reported and the rest go on, as today
- REQ-6: When the removal preview computes `plan_digest`, it shall bind only the `remove` candidates, each by its path, its head and the basis of its verdict (its reasons, its evidence moves and its matched `disposable_rules`), so that a change to a skip candidate or to the totals leaves the digest unchanged. · failure: none — a changed remove candidate changes the digest by REQ-7
- REQ-7: IF the digest `worktree-remove-apply` recomputes differs from the one it was given (REQ-6), THEN the command shall refuse with the `stale or altered plan` message and write nothing.
- REQ-8: The `plan_digest` of `worktree-gc-plan` and `worktree-gc-apply` shall keep binding every candidate as today.
- REQ-9: When a `remove` candidate is applied, the command shall run `git worktree remove` without `--force` and keep the branch. · failure: none — a refusal by git leaves the worktree in place and is reported per entry as today; the disposable files go only with the worktree folder, never by a separate delete walk

## Acceptance

- AC-1 (REQ-1, REQ-2): a merged (ancestor) worktree whose only ignored files are one file of each rule of the table plans `remove` with the matched rule names in `disposable_rules`, and the same worktree with one unlisted ignored file plans `skip` with `ignored_files_outside_build_output`. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm disposable_`
- AC-2 (REQ-3): an ignored symlink, an ignored folder holding a `.git` mark, an ignored nested worktree of this clone and a squash-merged worktree each plan `skip`, whatever else the worktree holds. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm disposable_`
- AC-3 (REQ-4): with only listed ignored files, a tracked change, an untracked file, a file held open, a process in the worktree, a live reservation, an install folder and a disposable file newer than the recent window each keep the skip with today's reason. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm disposable_`
- AC-4 (REQ-5, REQ-9): after the plan, apply removes a worktree holding only listed files (the branch stays, the folder is gone); a worktree that gained an unlisted ignored file between plan and apply is refused with `files_outside_build_output` while the others are removed. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm disposable_`
- AC-5 (REQ-6, REQ-7, REQ-8): the digest of the preview is the same before and after a skip candidate or the totals change, differs when the head or the rules of a remove candidate change, `worktree-remove-apply` with the old digest after a remove candidate changed refuses and writes nothing, and the `worktree-gc-plan` digests of the existing pin tests do not move. · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm --test worktree_gc disposable_ digest`
- AC-6 (REQ-3, REQ-4, REQ-8): the existing worktree pin modules pass unchanged. · verify: `cargo nextest run --locked --offline --test worktree_gc --test worktree_gc_apply --test worktree_remove_confirm --test worktree_gc_moai_evidence --test worktree_gc_hygiene --test worktree_gc_slots --test worktree_gc_claude_place --test worktree_gc_install_dir`
- AC-7 (REQ-1, REQ-5, REQ-9): the dangerous path is exercised in a throwaway: in a temporary repository and HOME, `worktree-remove-plan` and `worktree-remove-apply` run for real over a merged worktree holding listed files (removed), a worktree with one unlisted file (skipped), one with a link and one with a file held open by a live child process (skipped), and the READY receipt names that run and the folder of its log. · manual: the auditor reads the READY receipt and the throwaway log folder.

## Scope

- write: `src/worktree_gc.rs`
- write: `tests/worktree_remove_confirm.rs`
- write: `tests/worktree_gc.rs`
- write: `.moai/specs/SPEC-20261211-worktree-remove-disposable-ignored/spec.md`
- read-only: `src/ops/worktree_remove_plan.rs`, `src/ops/worktree_remove_apply.rs`, `src/home_write.rs`
- forbidden: `CLAUDE.md`, `skills/**`, `src/ops/**` (the plan and its tests run in temporary repositories only)

## Plan

1. RED: the `disposable_` tests of AC-1 to AC-5 in `tests/worktree_remove_confirm.rs` (fixtures build temporary repositories and merged worktrees) and the digest pins in `tests/worktree_gc.rs`.
2. Write the disposable table next to `ignored_file_is_safe` in `src/worktree_gc.rs`: a rule name, a relative-path match (exact file or folder prefix) and a flag that the match is for a regular file only. A `target/<name>` entry whose name is in the table is walked file by file like a lane's temporary folder, so a link or a `.git` inside it keeps the worktree.
3. Pass a "disposable allowed" flag into `ignored_split` from the removal preview only when the worktree is an ancestor of the tip; the apply re-check passes the same flag for a `remove` entry. Count the matched rules into the candidate and keep the disposable files' modification times in the change-age input.
4. Narrow the digest in `plan_settled` when the removal preview is on; the other callers keep today's record (REQ-8).
5. GREEN, then `check affected --card` at the head, then the throwaway run of AC-7.

## Risks

- A disposable file the user still wants disappears with its worktree. The table holds only what the user's decision 233 and the measured census name, the worktree has to be merged, idle and outside the recent window, and `.claude/settings.local.json` and `CLAUDE.local.md` copies that differ from the primary's are lost with it (the primary's own copy stays).
- A rule that is too wide deletes an unrelated file. Rules are exact files or folder prefixes, never extensions or patterns on a bare name, and every file must be a regular file (links and special files never match); a test pins one unlisted sibling of each rule as `skip`.
- A digest that binds only remove candidates misses a change to a skip candidate. That is the intent: skip candidates are never acted on, and the per-entry re-check right before each removal stays (REQ-5).
- The file `src/worktree_gc.rs` is also changed by two other open cards; the code starts from a tip where both landed, and the join is the lander's.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Default table: `old_state_github` (`.moai-cli/state/github/**`), `local_settings_copy` (`.claude/settings.local.json`), `local_claude_md_copy` (`CLAUDE.local.md`), `check_affected_folders` (`target/check-affected-*/**`), `hook_test_scratch` (`target/hook-bash-boundary-tests/**`), `nextest_git_bin` (`target/.nextest-git-bin/**`), `astro_cache` (`docs-site/.astro/**`), `check_flaky_log` (`.moai/local/check-flaky.jsonl`). Open question, default NOT included: other `target/hook-*-tests/**` folders (4 more kinds seen), `.moai-cli/manifests/**`, `.playwright-mcp/**`, lane scratch folders `target/<name>/` and `target/audit*` (they may hold notes a lane still wants). Never included: ignored private docs under `docs/`. | Decision 233 and the census of `target/leader/wt-remove-plan2.json` read 2026-12-11 (the plan caps `ignored_kept` at 5 per candidate, so the counts are lower bounds); the regenerable ones mirror the table of `ignored_file_is_safe` (`.moai/state/github/` already counts). | Remove a rule from the table in one diff; the next plan skips those worktrees again. |
| D-2 | When a worktree's kept entries are all recognized moai evidence, the existing move-then-remove path of the evidence SPEC still runs unchanged (its receipts go to the reports folder). When disposable and other kept entries are mixed, the disposable ones are dropped before the evidence classifier reads the rest; a `check-affected-<12hex>` receipt in a mixed worktree is therefore deleted, not moved. | Decision 233 calls `target/check-affected-*` disposable; the receipts of a landed card are already quoted in its READY note. Option B (open): move recognized receipts there too — more code, nothing lost. | Choose B in a later SPEC revision. |
| D-3 | Ancestor merge only (`merged_by == ancestor`); squash-merged worktrees keep today's skip. | Decision 233 says "머지된(ancestor) 워크트리에 한해". | Allow squash merge in a later revision. |
| D-4 | Option A (default): `plan_digest` binds remove candidates only; `worktree-remove-apply` still recomputes the whole plan and compares the remove-only digest, then re-verifies each entry before acting. Option B (not in this SPEC): apply takes the previewed remove list and recomputes only those entries (`Pace.only`), refusing an entry whose fresh record differs; it needs a new `--plan-file` argument and the two files of `src/ops/`. | Skip drift is what made apply `stale_plan` twice; A removes that cause with no new argument. The remove set can still change during the long preview (an entry ages out of the recent window), and A then refuses; measure how often before choosing B. | Add B as a follow-up change when A is measured to refuse too often. |
| D-5 | A disposable file's modification time counts toward the recent-change window. | Keeps the "recent change" blocking reason whole; a lane that just wrote there is not idle. | Drop the files from the change-age input in a later revision. |
