---
id: SPEC-20261222-worktree-remove-apply-recheck
title: "워크트리 정리의 적용이 계획과 같은 분류를 쓰고, `.`으로 받아도 같은 답을 내요"
status: approved
revision: 1
created: 2026-12-22
approval: {by: user, at: 2026-12-22, basis: "2026-12-22 23:21 KST 리더 채팅 AskUserQuestion 선택: 승인 (Recommended), 워크트리 정리 적용 결함 수정 SPEC rev 1", digest: "sha256:5c231f0030e56655c1877cc560cd8bb8f8abc5c8a70302d443d28ff3e447240e"}
---

# 워크트리 정리의 적용이 계획과 같은 분류를 쓰고, `.`으로 받아도 같은 답을 내요

## Intent

SPEC-20261221-gc-plan-merged-clean이 랜딩된 뒤 실제 정리에서 두 결함이 드러났어요. 코드 줄 번호는 NeXT `c518df6d4f9d` 기준이에요.

**1. 계획은 remove인데 적용이 거절해요.** `removal_file_refusal`(`src/worktree_gc.rs:2907`)이 `disposable = ancestor_of_tip && planned.is_empty()`로 정해요. 옮길 기록이 하나라도 있으면 버려도 되는 파일 규칙을 끄고 다시 읽어서, 계획이 버려도 된다고 본 파일이 남은 파일로 세어져요. 2026-12-22 18:08 KST에 저장한 계획(tip `c786ac81b8`)에서 remove 345개 가운데 292개가 `evidence_moves`와 `disposable_rules`를 함께 가져요. 둘이 섞인 워크트리를 실제로 지우는 테스트가 없었어요.

**2. 프로젝트를 `.`으로 넘기면 기록을 옮길 수 없어요.** `evidence_reports_dir`(`:1493`)가 받은 경로의 마지막 이름으로 보고 폴더를 정하는데(`src/home_workdir.rs:138`), `.`에는 마지막 이름이 없어요. 답에는 이유가 나오지 않아요.

## Docs

`moai worktree-remove-apply`가 계획에서 `evidence_moves`와 `disposable_rules`를 함께 가진 워크트리를 지워요. 기록은 `~/.moai/reports/<project>/worktree-evidence/<워크트리 이름>/`으로 옮기고, 버려도 되는 파일은 워크트리와 함께 지워져요. 남은 기록이 계획의 목록과 다르면 지금처럼 `refused: files_outside_build_output`이에요.

`worktree-gc-plan`과 `worktree-remove-plan`의 답에 `evidence_reports`가 더해져요. 정해지면 `{"folder": "<경로>"}`, 정해지지 않으면 `{"folder": null, "reason": "<이유>"}`예요. 프로젝트를 `.`으로 넘겨도 전체 경로와 같은 후보, 같은 `plan_digest`, 같은 `apply` 줄이 나와요.

## Non-goals

- 남게 만드는 규칙과 버려도 되는 파일의 표는 바꾸지 않아요. 새로 지울 수 있게 되는 종류는 SPEC-20261222-worktree-remove-merged-records에서 따로 정해요.
- 커밋 안 한 변경, 추적 안 된 파일, 합쳐지지 않은 것, 예약, 잠금, 열린 파일, 프로세스, 최근 변경, 현재 디렉터리를 보는 규칙은 바꾸지 않아요.
- `--force`와 `git branch -D`는 쓰지 않아요.
- 실제 삭제는 이 SPEC이 하지 않아요. 랜딩 뒤 리더가 목록을 보여 주고 따로 확인받아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line.
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason".
-->
- REQ-1: When `worktree-remove-apply` reads the files of a `remove` entry of an ancestor-merged worktree again, the re-check shall classify them with the function and inputs the removal preview used, whether or not the entry names evidence moves.
- REQ-2 (REQ-1): IF the kept entries the re-check reads are not the same set as the sources of the entry's `evidence_moves`, THEN the apply shall refuse that entry with `refused: files_outside_build_output` before any move or removal.
- REQ-3: The removal preview, the trim plan and both applies shall name the reports folder from the folder name of the primary checkout, whatever form the project argument takes.
- REQ-4: When the reports folder cannot be resolved, the plan answer shall give the reason in an `evidence_reports` field outside the candidates and the plan digest. · failure: none — the field is read-only text and every candidate keeps today's decision
- REQ-5: The ready-made `apply` line of the removal preview shall name the project by its absolute path.
- REQ-6: While a worktree has a live reservation, a lock, a process or a held-open file in it, is the current directory, has a tracked change or an untracked file, or is not an ancestor of the integration tip, the removal preview and its apply shall keep it whatever its ignored files are.

## Acceptance

- AC-1 (REQ-1): a merged temporary worktree holding a lane-notes folder, a `target/.nextest-git-bin/git` link and a `CLAUDE.local.md` copy plans `remove` with both `evidence_moves` and `disposable_rules`, and the ready-made apply line removes it with the notes at their destination · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm mixed_evidence`
- AC-2 (REQ-2): an entry whose worktree gained a notes folder, lost a planned folder or gained a human file after the plan is refused by the re-check, no file moved and the worktree is still registered · verify: `cargo nextest run --locked --offline --lib worktree_gc`
- AC-3 (REQ-3, REQ-5): `worktree-remove-plan .` run in the primary checkout gives the candidates, `evidence_moves`, `plan_digest` and `apply` line of the full-path run, and that line removes the worktree · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm project_dot`
- AC-4 (REQ-4): with a HOME that cannot be resolved the answer holds `evidence_reports.folder` null with a reason, and the worktree with records stays `skip` · verify: `cargo nextest run --locked --offline --test worktree_remove_confirm reports_unresolved`
- AC-5 (REQ-6): the existing worktree modules pass unchanged · verify: `cargo nextest run --locked --offline --test worktree_gc --test worktree_gc_apply --test worktree_remove_confirm --test worktree_gc_moai_evidence --test worktree_gc_hygiene --test worktree_gc_slots --test worktree_gc_claude_place --test worktree_gc_install_dir`
- AC-6 (REQ-1, REQ-2, REQ-6): the dangerous path runs for real in a temporary repository and HOME with the machine's process table: a mixed worktree is removed with its records at the destination, and mixed worktrees with a held-open file, a reservation and the current directory are kept; the READY note names the run and its log folder · manual: the auditor reads the READY note and the log folder.
- AC-7 (REQ-1): after the landing the leader reads `worktree-remove-plan` over this repository on the installed build, and after the user confirms the list records how many entries the apply removed and refused · manual: the leader reads the plan and apply answers.

## Scope

- write: `src/worktree_gc.rs`, `src/ops/worktree_remove_plan.rs`
- write: `tests/worktree_remove_confirm.rs`
- write: `.moai/specs/SPEC-20261222-worktree-remove-apply-recheck/spec.md`
- read-only: `src/ops/worktree_remove_apply.rs`, `src/home_workdir.rs`
- forbidden: `CLAUDE.md`, `skills/**`, the guard reasons of `decide`, the disposable rule table, the removal command (`git worktree remove` without `--force`)

## Plan

1. Write the failing tests of AC-1 to AC-4.
2. Make `removal_file_refusal` take the disposable split for every ancestor-merged removal entry and compare the kept set with the planned set.
3. Resolve the reports folder from the primary checkout in the plan and the apply, add `evidence_reports`, print the absolute project path in the apply line.
4. Run the AC, the dangerous path, the card check and `moai spec check`.

## Risks

- After the fix an apply removes worktrees it refused before, 292 on this machine. The records move before the removal, and the disposable files are the ones the preview already listed.
- A file that appears between the re-check and `git worktree remove` in an ignored place goes with the worktree. The window is the time of the evidence moves and is the same as today's.
- A project given as a linked worktree path now names the reports folder after the primary checkout, not after that worktree. Records moved earlier stay where they are.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 이 SPEC을 새 삭제 규칙과 따로 승인받고 먼저 랜딩해요 | 이미 확인받은 종류(292개)를 지울 수 있게 되고, 고를 항목이 없어요 | 두 SPEC을 함께 랜딩해요 |
| D-2 | 보고 폴더 이름은 primary 체크아웃의 폴더 이름이에요 | `.`, 전체 경로, 연결된 워크트리 경로가 같은 곳을 써요 | 받은 경로를 절대 경로로 바꿔 그 이름을 써요 |

## Interview

- none: 범위는 카드 본문과 리더의 요청으로 정했고 고를 항목이 없어 따로 묻지 않았어요. 승인 선택은 카드의 USER-DECISION 노트에 있어요.

## Result

범위는 `c518df6d4f9d..bfb73871eb`예요. 실패하는 테스트를 먼저 커밋했고(`5846c3e7d0`, 새 테스트 5개 중 4개 실패, 다섯째는 원래 되던 거절을 고정해요) 수정은 `bc44dd4e5c`, 섞인 위험 경로 테스트는 `594a5e672c`, apply 줄 수정은 `bfb73871eb`예요. AC-1~AC-5의 verify 명령은 적힌 그대로 `bc44dd4e5c`에서 실행했고 로그는 `target/daniel/ac/summary.txt`예요.

- AC-1: met — exit 0, 1 passed
- AC-2: met — exit 0, `--lib worktree_gc` 38 passed
- AC-3: met — exit 0, `project_dot` 2 passed
- AC-4: met — exit 0, `reports_unresolved` 2 passed
- AC-5: met — exit 0, 8개 모듈 128 passed (`worktree_landing_remove`와 `worktree_cleanup_triggers`도 64 passed)
- AC-6: met — `cargo nextest run --locked --offline --no-capture --test worktree_remove_confirm mixed_evidence_dangerous_path`를 임시 저장소와 HOME, 이 머신의 프로세스 표로 실행해 exit 0, 로그는 `target/daniel/ac6/run.log`예요. 첫 실행은 테스트의 기대가 틀려 실패했어요(워크트리 안에서 도는 프로세스는 이유가 두 개예요).
- AC-7: not_run — 랜딩 뒤에 해요.

뒤 커밋을 넣은 다음 `--test worktree_remove_confirm`(32 passed), `--lib worktree_gc`(38 passed), clippy가 exit 0이었어요. 최종 head의 카드 검사는 READY 노트에 적어요. 새 테스트는 모두 뮤턴트에서 실패했어요(READY 노트).

구현하다가 REQ-5 안에서 하나 더 고쳤어요(새 요구사항은 아니에요). 연결된 워크트리 경로로 미리보면 apply 줄이 그 워크트리를 가리켰고, 그 워크트리가 `remove`면 적용이 지운 뒤 "not inside a git work tree"라고 답했어요(수정 전에 실패로 재현). 이제 줄은 primary 체크아웃을 가리켜요.

두 결함 밖에서 달라진 동작:
- 계획한 기록이 재확인 때 모두 없으면 거절해요(`card land`의 적용도 같아요).
- 프로젝트 인자의 형태와 상관없이 보고 폴더 이름은 primary 체크아웃을 따라요.
- `worktree-gc-plan`과 `worktree-remove-plan`의 답에 `evidence_reports`가 있어요.

하지 않은 것:
- 연결된 워크트리 경로를 `worktree-remove-apply`에 손으로 넣는 경우는 예전 동작 그대로예요. 그 워크트리를 지운 뒤 오류를 답하고 뒤 항목을 남길 수 있어요.
- `worktree-gc-apply`는 같은 루프를 쓰지만 이 경우를 실행해 보지 않았어요.
- Windows와 Linux는 실행하지 않았어요.
