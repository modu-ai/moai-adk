---
id: SPEC-20261231-landing-cleanup-same-rules
title: "랜딩 정리가 직접 확인하는 삭제와 같은 규칙으로 워크트리를 지워요"
status: approved
revision: 1
created: 2026-12-31
parent: SPEC-20261209-card-land-removes-card-worktree
approval: {by: user, at: 2026-12-31, basis: "2026-12-31 사용자 승인, 기본값 D-1~D-7과 D-10 그대로, 리더 채팅", digest: "sha256:ad8623aa2071abe36ac5670d80409cf26f066c0e3f3cbb2e0e16c621dec6fc04"}
---

# 랜딩 정리가 직접 확인하는 삭제와 같은 규칙으로 워크트리를 지워요

## Intent

카드가 닫히면 `card land`가 그 카드의 워크트리와 브랜치를 지우게 돼 있지만, 실제로는 거의 지우지 못해요. 장부의 `cleanup.step`에서 마지막 결과가 2026-12-14 이후인 워크트리는 155곳이고, 151곳이 남았고 3곳은 이미 없었고 1곳은 미뤄졌어요. 지운 것은 0곳이에요. 그중 110곳은 이유가 `ignored_files_outside_build_output` 하나예요.

원인은 기준이 둘이라는 점이에요. 버려도 되는 파일 표(`DISPOSABLE_RULES`)와 레인 기록을 옮기는 규칙은 사용자가 확인하는 `worktree-remove-plan`/`worktree-remove-apply`에만 켜져요. `plan_settled`는 `disposable`을 `pace.remove_place`에 묶고, `act_on`도 재확인에 `pace.remove_place`를 넘겨요. 랜딩 정리는 `Pace.place_removal`을 쓰니까 둘 다 꺼진 채로 돌아요. 테스트 `a_landing_recheck_never_applies_the_disposable_table`이 이 동작을 고정하고 있어요.

사용자가 2026-12-31 13:17 KST에 정했어요. 랜딩한 카드의 워크트리와 브랜치는 안전 조건을 모두 만족하면 묻지 않고 지워요. 안전 조건은 머지됨, 추적 중인 변경과 추적 안 된 파일이 없음, 프로세스·열린 파일·다른 예약·안쪽 워크트리가 없음, 기록을 보관하고 확인함이에요. `--force`와 `git branch -D`는 쓰지 않고, 읽을 수 없는 것이 있으면 이유와 함께 남겨요.

규칙을 켜기만 해서는 부족해요. 2026-12-31에 남아 있는 카드 워크트리 11곳의 파일 이름을 읽기만 해서 비교했어요(NeXT `e08854c491`). 파일만 놓고 보면 직접 확인하는 삭제의 지금 규칙으로 통과하는 곳은 1곳이에요. 전날 리더가 지울 수 있는 것을 이미 지웠기 때문에 어려운 것만 남은 표본이고, 전체 비율로 읽으면 안 돼요.

| 남는 파일 | 표본 | 직접 확인하는 삭제의 지금 규칙 | 이 SPEC |
| --- | --- | --- | --- |
| `target/check-affected-<12hex>/`, `submit-<12hex>/` | 8 | 형식이 맞으면 기록으로 옮겨요. 다만 옆에 버릴 파일만 있으면 `check-affected-<12hex>/`는 지워요 | 항상 옮겨요(D-1) |
| `target/check-affected-<12hex>.run-<n>/` | 2 | `check-affected-`로 시작해서 지워요. 실패한 앞 실행의 로그예요(`check_flaky::keep_earlier`) | 옮겨요(D-1) |
| `target/check-affected-reuse/`, `.nextest-git-bin/`, `flycheck0/`, `windows-stand-ins/`, `hook-bash-boundary-tests/` | 9 | 표에 있어서 지워요 | 같은 표를 써요 |
| 그 밖의 `target/hook-*-tests/`(표본에서는 빈 폴더) | 2 | 레인 기록으로 옮겨요 | 같아요 |
| `target/<카드나 레인 이름>/`, `target/rehearsal-<12hex>/`, `target/` 바로 아래 파일 | 11 | 일반 파일뿐이면 옮겨요 | 같아요 |
| 위 폴더 안의 `.git`이나 링크(테스트용 저장소) | 3 | 남겨요 | 남기고 이유를 보여 줘요(D-3) |
| `.moai/local/check-flaky.jsonl` | 2 | 표에 있어서 지워요 | 같은 표를 써요 |
| `.moai/local/cache/spec-trailers.json` | 4 | **규칙이 없어서 남겨요** | 표에 더해요 |
| `docs/decisions-*.md`(268~402바이트 발췌) | 7 | **규칙이 없어서 남겨요** | 옮겨요(D-2) |
| `CLAUDE.local.md`, `.claude/settings.local.json` | 5 | 원본과 같으면 안전, 다르면 표에 있어서 지워요 | 같은 표를 써요 |
| `.claude/agents`, `.claude/skills` 등 포함 목록 사본 | 5 | 원본과 같으면 안전, 다르면 남겨요. 표본은 모두 같았어요 | 같아요(D-4) |
| `.claude/scheduled_tasks.lock` | 1 | 남겨요 | 남기고 이유를 보여 줘요(D-4) |
| `docs-site/.astro/`, `docs-site/dist/` | 3 | 표에 있어서 지워요 | 같은 표를 써요 |
| `docs-site/node_modules/` | 3 | 맨 위 폴더만 다뤄서 하위 폴더는 남겨요 | 잠금 파일로 다시 설치할 수 있으면 지워요(D-5) |

기본값대로면 표본 11곳 중 8곳이 파일 조건을 통과해요. 나머지 3곳은 레인 기록 안의 테스트용 저장소 때문에 남아요. `rehearsal-<12hex>/`와 `target/` 바로 아래 파일은 표본에 없어서 코드로만 확인했어요.

Rust 프로젝트만의 문제도 아니에요. 같은 날 리더가 잰 한 Node 프로젝트에는 등록된 워크트리가 1,214곳, 닫힌 카드가 863장 있어요. 그 워크트리에는 `node_modules/`와 `.worktreeinclude`가 복사한 환경 파일이 있어서, 둘을 무조건 남기면 거의 모두 남아요. Next.js 프로젝트라면 빌드 결과인 `.next/`도 마찬가지예요. 지금 랜딩 정리는 `node_modules/`가 있으면 `install_folder`로 남기고, 직접 확인하는 삭제는 맨 위 폴더와 맨 위 잠금 파일만 봐요.

재시도에도 빈 곳이 있어요. `process_in_use`나 `file_open_in_use`로 미룬 요청은 장부에 남고 횟수 제한이 없어요(한 요청의 최대 시도는 615번). 다만 `run_pending`은 다른 카드가 닫힐 때만 불려요. `card land-queue`를 라운드마다 돌려도 랜딩할 것이 없으면 재시도하지 않아요.

## Docs

카드가 `card land`, `card land-batch`, `card land-queue`, `card finish`, `card done`으로 닫히면 그 카드의 워크트리를 `worktree-remove-plan`과 같은 규칙으로 판단해요. 버려도 되는 파일, 추적 중인 잠금 파일로 다시 설치할 수 있는 `node_modules/`, `package.json` 옆의 빌드 결과(`.next/`, `.turbo/`, `.astro/`), 원본 체크아웃과 똑같은 `.env` 사본은 워크트리와 함께 지워요. 체크 결과와 레인 기록은 `~/.moai/reports/<project>/worktree-evidence/<워크트리 이름>/`으로 옮긴 뒤 워크트리를 지워요. 이어서 머지된 브랜치를 `git branch -d`로 지워요.

예: 레인이 `target/<레인 이름>/note.md`와 체크 결과를 남긴 카드를 리더가 랜딩하면, 응답의 `cleanup.worktrees[0].status`가 `removed`이고 두 기록은 위 폴더에 있어요.

남은 워크트리는 `card land-queue` 응답의 `cleanup`에 이유별 개수와 막은 파일로 나와요. 원본과 다르거나 원본에 없는 `.env`가 있으면 `secret_name`과 그 경로만 나오고 내용은 나오지 않아요. 다른 프로세스가 쓰고 있어서 미룬 것은 다음 `card land-queue`가 다시 시도해요.

## Non-goals

- 리뷰 워크트리와 중첩을 바꾸지 않아요. `nested_worktree`로 남는 것은 그대로예요.
- 호스트가 만든 `agent-<해시>` 워크트리, `.claude/worktrees/` 밖의 워크트리, 예약이 없는 워크트리는 다루지 않아요.
- 워크트리 개수 상한과 디스크 하한은 바꾸지 않아요.
- 기록을 처음부터 워크트리 밖에 쓰는 일은 하지 않아요.
- 이미 `settled_with_kept`로 끝난 요청을 다시 열지 않아요. 지금 쌓인 워크트리는 `worktree-remove-plan`/`worktree-remove-apply`로 확인받고 지워요.
- 판정 뒤 정리, 빌드 폴더만 비우는 스윕, `worktree-gc-plan`/`worktree-gc-apply`의 규칙은 바꾸지 않아요.
- `node_modules/`, `.next/`, `.turbo/`, `.astro/` 말고 다른 설치 폴더나 빌드 결과(`dist/`, `.venv/`, `vendor/` 등)를 지우는 규칙은 더하지 않아요. 지금처럼 막은 경로로 보여 줘요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line.
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason".
-->
"Proven worktree" is a worktree that `Pace.place_removal` proves kit-made for the closing card (SPEC-20261209-card-land-removes-card-worktree REQ-2). "Record" is an entry that `evidence_kind` recognizes. "Accepted folder" is a `node_modules`, `.next`, `.turbo` or `.astro` folder that REQ-7 lets go.

- REQ-1: When a card closes through `card land`, `card land-batch`, `card land-queue`, `card finish` or `card done`, the cleanup shall judge the ignored files of each proven worktree whose head is an ancestor of the integration tip with the disposable table and the record recognition of the removal preview.
- REQ-2 (REQ-1): IF the plan or the re-check right before the removal finds a link outside the rule `nextest_git_bin` and an accepted folder, a special file, a `.git` entry, a `node_modules`, `.next`, `.turbo` or `.astro` that is no accepted folder, an ignored file that no rule names or a fact it cannot read, THEN the cleanup shall keep the worktree and its branch with the reason and move or delete nothing of it.
- REQ-3: While a proven worktree has a tracked change, an untracked file, a head outside the integration tip, a process or an open file inside, an active reservation of its path or branch, a nested worktree or a lock, or is the current directory, the cleanup shall keep it and its branch whatever its ignored files are.
- REQ-4: When a worktree to be removed holds records, the apply shall move every record to `<reports folder>/worktree-evidence/<worktree name>/<path>` and take each source file away only after the destination holds its bytes, never deleting a record as a disposable file.
- REQ-5 (REQ-4): IF a destination name exists or a move fails, THEN the apply shall keep the worktree and its branch and name the entry in the refusal.
- REQ-6: The removal judgement of a landing and of the removal preview shall also take as records a `target/check-affected-<12hex>.run-<n>/` folder of plain files and folders and an ignored regular file below a real `docs/` folder, and as disposable the one file `.moai/local/cache/spec-trailers.json` under the rule `spec_trailer_cache`.
- REQ-7: The removal judgement of a landing and of the removal preview shall let a folder at the top or below a workspace folder go with its worktree, any link inside deleted as a link, only when it is a real folder that git ignores and that holds no tracked path, the walk of SPEC-20261214-worktree-node-cleanup REQ-2 accepts it, and it is either a `node_modules` that meets REQ-3 of that SPEC and has a tracked and unchanged lock file (`bun.lock`, `bun.lockb`, `pnpm-lock.yaml`, `package-lock.json`, `npm-shrinkwrap.json`, `yarn.lock`) beside it or in a folder above it inside the worktree, or a `.next`, `.turbo` or `.astro` with a tracked `package.json` beside it.
- REQ-8: While an ignored entry outside the cargo build output and every accepted folder has a credential file name (`check_tree::secret_name_here` or `go_state::has_secret_component`) and is not a regular file with the same bytes as the primary checkout's file at the same path, the removal judgement of a landing and of the removal preview shall keep the worktree with the reason `secret_name` and the path alone.
- REQ-9: When `card land-queue` runs without `--preflight` and lands no head, it shall run every pending cleanup request once, without the sweep over the place. · failure: none — a problem is the `error` of the `cleanup` block, the request stays pending and the rest of the answer stands
- REQ-10: The `card land-queue` answer shall carry a `cleanup` block with the worktrees git still lists whose newest cleanup result is kept, deferred or failed: their number for each reason, and for at most 20 of them the card, the path, the reasons and up to five blocking paths.
- REQ-11: Each `cleanup.step` row shall name what brings its target back or what kept it: the records folder and the number of records for a removed worktree, the commit for a deleted branch, up to five blocking paths for a kept worktree.
- REQ-12: The verdict cleanup, the sweep, `worktree-gc-plan` and `worktree-gc-apply` shall answer and act as before.

## Acceptance

Every check is a Rust test in a temporary repository and a temporary HOME. None touches this machine's worktrees, ledger or HOME.

- AC-1 (REQ-1, REQ-4, REQ-6): `card land`, `card finish` and `card done` each remove a worktree that holds every leftover this SPEC takes (the table's entries, a check result, its `.run-1` copy, a submit folder, a notes folder, a loose `target/` file, a `docs/` excerpt, the trailer cache, a changed `CLAUDE.local.md`); the branch is gone, each record has the same bytes at its destination, and no disposable file is there · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^rules_removed_/)'`
- AC-2 (REQ-2): each of a link in a notes folder, a FIFO, a nested clone, a linked `target`, a linked `docs`, a stray ignored file and an unresolved reports folder keeps the worktree and its branch, and the file listing of the worktree and of the reports folder is the same before and after · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^rules_kept_/)'`
- AC-3 (REQ-3): a worktree that passes AC-1 is kept with today's reason for each guard: tracked change, untracked file, unmerged head, process inside, open file, another card's reservation by path and by branch, nested worktree, lock, current directory · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^(rules_guard_|kept_)/)'`
- AC-4 (REQ-1, REQ-2, REQ-7, REQ-12): the re-check takes the table for a proven worktree of a landing and for the removal preview only; it refuses for the default `Pace`, for a head outside the tip, for a record gained or lost after the plan and for a stray file that appeared after it; a workspace install that is a link or holds a tracked path is no accepted folder · verify: `cargo nextest run --locked --offline --lib -E 'test(/worktree_gc::tests::/)'`
- AC-5 (REQ-4, REQ-5, REQ-6): in the removal preview and its apply a check result beside disposable files only is moved, not deleted, the `.run-<n>` folder and the `docs/` file are moved, and a taken destination name keeps the worktree and both files · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence -E 'test(/^shared_rules::/)'`
- AC-6 (REQ-8): in a landing and in the removal preview a `.env` equal to the primary's goes with the worktree and the primary's file stays; a `.env` with other bytes, a `.env` the primary lacks, a linked `.env`, a `.env` in a notes folder and directly in `target/`, and a `.pem` in a disposable folder each keep the worktree with `secret_name` and the path; nothing reaches the reports folder and no answer or ledger row holds the file's content · verify: `cargo nextest run --locked --offline --test worktree_landing_remove --test worktree_remove_confirm -E 'test(/secret_name/) | test(/_env_|_pem_/)'`
- AC-7 (REQ-9): a request deferred for a live process stays pending while the process lives; after it ends, a `card land-queue` with nothing to land removes the worktree and the branch, runs no sweep, and a `--preflight` run before it writes no event · verify: `cargo nextest run --locked --offline --test card -E 'test(/land_queue_retries_/)'`
- AC-8 (REQ-10): the queue answer counts kept worktrees for each reason, names the blocking path, leaves out a worktree git no longer lists and lists at most 20 rows with the full count · verify: `cargo nextest run --locked --offline --test card -E 'test(/land_queue_names_kept_/)'`
- AC-9 (REQ-11): the step rows of a removed worktree, a deleted branch and a kept worktree carry the folder and count, the commit and the blocking paths, and `git branch <name> <commit>` brings the branch back; a blocking path that holds the text of a temporary reason does not make the step deferred · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^step_names_/)'`
- AC-10 (REQ-3, REQ-12): the neighbouring targets pass, with only the test edits that Plan 2 lists · verify: `cargo nextest run --locked --offline --test worktree_gc --test worktree_gc_apply --test worktree_gc_claude_place --test worktree_gc_hygiene --test worktree_gc_install_dir --test worktree_gc_moai_evidence --test worktree_gc_slots --test worktree_remove_confirm --test worktree_remove_branch_cli --test worktree_cleanup_triggers --test card_cleanup_outbox_cli`
- AC-11 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-7, REQ-8, REQ-9): the dangerous path runs for real with the real binary, the machine's process table and a real `git worktree remove`: in one repository one worktree with every leftover, a workspace `node_modules` and a workspace `.next` that each hold a link to a folder outside and a `.env` equal to the primary's is removed with its records at the destination, and its neighbours with a held-open file, a child process inside, a linked `node_modules`, a linked `.next`, a taken destination name and a changed `.env` are kept with their bytes; every folder a link points at is unchanged; the READY note quotes the `READBACK` lines · verify: `cargo nextest run --locked --offline --test worktree_landing_remove -E 'test(/^danger_/)' --success-output immediate`
- AC-12 (REQ-4, REQ-12): the scan tests pass · verify: `cargo nextest run --locked --offline --test home_write_scan --test home_env_readers --test cli_text_citations --test repo_scans_cli --test state_folder_literal_scan`
- AC-13 (REQ-1, REQ-10): after the landing the leader reads the ledger for the next 10 closed cards on the installed build and records how many worktrees went in the same command, how many went on a retry, and the reasons of the rest · manual: the leader reads the `cleanup.step` rows and one `card land-queue` answer.
- AC-14 (REQ-2, REQ-7): in a landing and in the removal preview a worktree goes with a top-level `node_modules`, with a workspace one whose lock file is beside it, with one whose lock file is at the root and with one of more than 20,000 files; it is kept, with the folder still whole, for a linked `node_modules`, no lock file, an untracked lock file, a lock file changed in plain sight or hidden by `assume-unchanged`, a tracked file inside, a stray file at its top, and a folder changed after the plan; a `.next`, a `.turbo` and an `.astro`, each at the top and below a workspace folder with a tracked `package.json` beside it, go too, and a linked one, one with a tracked file inside and one with no tracked `package.json` beside it keep the worktree and stay whole; a walk that runs out of time answers `budget_spent` and stays pending · verify: `cargo nextest run --locked --offline --test worktree_landing_remove --test worktree_node_cleanup_cli -E 'binary(worktree_node_cleanup_cli) | test(/^install_rule_/)'`

## Scope

- write: `src/worktree_gc.rs` (`plan_settled`, `act_on`, `ignored_split`, `disposable_split`, `disposable_rule`, `DISPOSABLE_RULES`, `evidence_kind`, `lane_notes_folder`, `rebuildable_install`, `planned_install`, `recheck_entry`, `recheck_install`, `delete_install`, `Facts`, `decide`, `split_target`, `same_bytes`, `ignored_file_is_safe`, `walk_files`, `receipt_folder`, `neighbour_ok`, `tracked_lock_file`, `entry_files`, `move_evidence_entry`, `move_one_report`, `install_changed`, `branch_outcome`, the new `no_link_on_the_way`, `rel_text`, `in_refused_install`, `moved_since_plan`, `hidden_change`, `records_apart`, `cargo_strangers`, `outside_of` and the test seam `between_steps`)
- write: `src/branch_gc.rs` (`delete_one`, the new `delete_branch`, `delete_planned`, `apply`)
- write: `src/worktree_cleanup.rs` (the rows of `clean`, the module text)
- write: `src/card/cleanup.rs` (`run`, `worktree_targets`, `branch_targets`, the new `retry_pending`, `standing` and `refusal_word`)
- write: `src/card/land/queue.rs` (`land_queue`)
- write: `tests/worktree_landing_remove.rs`, `tests/worktree_gc_moai_evidence.rs`, `tests/worktree_remove_confirm.rs`, `tests/worktree_node_cleanup_cli.rs`, `tests/card/card_land_queue_cli.rs`, `tests/card_cleanup_outbox_cli.rs`
- write: `.moai/specs/SPEC-20261231-landing-cleanup-same-rules/spec.md`
- read-only: `src/ledger/cleanup_outbox.rs`, `src/card/land.rs`, `src/card/land/batch.rs`, `src/check_tree.rs`, `src/go_state.rs`, `src/home_workdir.rs`
- forbidden: `git worktree remove --force`, `git branch -D`, any widening of the verdict cleanup or of what the sweep trims, this machine's real worktrees, ledger and HOME

## Plan

1. Start after the user approved this SPEC. Write the failing tests of AC-1 to AC-9 and AC-14 first; the landing tests that expect a kept worktree mostly pass today, so record which ones start green.
2. Edit the tests that pin the old rule, and no other: `a_landing_recheck_never_applies_the_disposable_table` (now: only a proven worktree gets the table), `kept_an_ignored_file_the_removal_preview_would_dispose` (now removed), `evidence_with_one_human_file_more_keeps_the_worktree` (its loose `target/` file is a record now, so it takes a stray ignored file instead). Also give the fixture commits of `tests/card_cleanup_outbox_cli.rs` one fixed commit date, changing no assertion (user decision 2027-01-01). Any other red test is a finding, not an edit.
3. `src/worktree_gc.rs`, the switch: in `plan_settled` make `disposable` equal `f.removable && merged_by == Some("ancestor")`; `removable` is already true only for the preview and a proven worktree. In `act_on` pass `pace.remove_place || (place && pace.place_removal.is_some())` as `removal_preview`. Add a non-empty `disposable_rules` to the digest record of the non-preview plan; the trim plan has none, so its digest does not move.
4. `src/worktree_gc.rs`, the rules: add `spec_trailer_cache`; drop the branch of `disposable_split` that turns recognized receipts into disposable entries; let `disposable_rule` leave `<12hex>.run-<n>` alone and `evidence_kind` take it through `lane_notes_folder`; take a `docs/` file in `evidence_kind` as `docs_copy`.
5. `src/worktree_gc.rs`, the names: with the table on, `ignored_split` asks `same_bytes` first, then keeps an entry with a credential name before any other safe or disposable rule; `lane_notes_folder` and the loose-file case refuse one. An accepted folder is not walked for names, because packages ship files such as `test.pem`. A `Facts` field carries it to `decide` as `secret_name`.
   The installs: set `judged` for a `kit_proven` worktree too. Give `rebuildable_install` the folder that holds `node_modules`; take the folders from the `!!` entries of the `git status` that `ignored_split` already reads, so there is no extra disk scan. Look for the lock file from that folder up to the worktree root, as a regular file with the tag `H` of `git ls-files -v`, and pass paths to git literally. The candidate keeps `rebuildable_install` for the top level and gains a list for the workspace folders; the digest, `recheck_install` and `delete_install` take both, every install is checked again before the first one goes, and a spent budget answers `budget_spent`. The trim plan keeps the top-level `node_modules` only.
   The build output: `.next`, `.turbo` and `.astro` go through the same function, walk, digest, re-check and delete with two differences: a tracked `package.json` beside the folder replaces the lock file, and `install_top_entry` is not asked. The root `.turbo` needs no other neighbour: the code reads `turbo.json` only to detect a monorepo (`src/project_scale_detect.rs`), and the root `package.json` stands beside it. `docs-site/.astro/` stays with its table row, which is asked first.
6. `src/worktree_cleanup.rs` and `src/card/cleanup.rs`: carry `ignored_kept` and `evidence_moves` from the plan to the answer row and into `Step.detail`. Set that text after `worktree_targets` chose the status, because `is_temporary` searches the detail for reason words. `branch_targets` puts the planned tip into the detail of a deleted branch.
7. `src/card/cleanup.rs`: `retry_pending` is `run` without the sweep; keep `Options` as it is. `standing` reads the newest `cleanup.step` of each worktree and drops those that `worktree_slot::linked` no longer lists.
8. `src/card/land/queue.rs`: call `retry_pending` when the run is no preflight and landed nothing (a landing that closes a card already runs `run_pending`), then add the `cleanup` block. `--preflight` only reads `standing`.
9. Run the AC, the dangerous path, the guard mutants below, `moai check affected --card` and `moai spec check`.
10. The documents that describe the rule (`skills/moai/references/flows/next-flow.md`, `skills/moai/references/internal/build-slots.md`, the worktree page of `docs-site/` in four languages) go to a documents card that lands before the next release.

Guard mutants for the READY note, one line each; an `exit 0` is repaired first:

| Mutant | Code removed | Test that must fail |
| --- | --- | --- |
| m1 | `ancestor_of_tip` of `removal_file_refusal` becomes true | the lib re-check test of AC-4 |
| m2 | `place &&` and the `place_removal` test in `act_on` | the default-`Pace` case of AC-4 |
| m3 | the credential-name check in `ignored_split` | `secret_name` at the top and in a disposable folder (AC-6) |
| m4 | the credential-name check in `lane_notes_folder` | `secret_name` in a notes folder (AC-6) |
| m5 | the real-folder and plain-file test of the `docs/` record | the linked `docs` case of AC-2 |
| m6 | the plain-file walk of a `.run-<n>` folder | a link in that folder (AC-2) |
| m7 | the restored receipt-to-disposable branch | the check result beside disposable files (AC-5) |
| m8 | the `--preflight` test before `retry_pending` | the no-event check of AC-7 |
| m9 | the lock file lookup of `rebuildable_install` | no lock file (AC-14) |
| m10 | the `H` tag test of the lock file | the lock file hidden by `assume-unchanged` (AC-14) |
| m11 | the tracked-path question of `rebuildable_install` | the lib test of a tracked path in a workspace install (AC-4) |
| m12 | both real-folder tests of the install (the lookup and `walk_install`) | the lib test of a linked workspace install (AC-4) |
| m13 | the tracked `package.json` test of a build output folder | a `.next` with no tracked `package.json` beside it (AC-14) |
| m14 | the byte comparison before the credential-name check becomes "the primary has the file" | the `.env` with other bytes (AC-6) |

## Risks

- This deletes without a question. The table is what decides, so a wrong row loses a file. Each row is an exact file or folder, everything unnamed stays, and the records are moved instead of deleted.
- A changed `CLAUDE.local.md` or `.claude/settings.local.json` in a worktree goes with it, as in the confirmed removal. A lane that wrote something there loses it.
- Two rules older than this SPEC still count files as safe and delete them: `*.log` files outside `target/`, and `target/agent-<number>/` and `target/lane-<number>/`. This SPEC does not change them.
- Notes can hold tokens in files with ordinary names. They move to the user's own reports folder with group and other bits removed; only names are checked, never contents.
- The move is proven by a hard link to the same file, or by reading a copy back. No hash is recorded, so a later change in the reports folder is not detected.
- A worktree name used again meets its earlier records at the destination, and the worktree is then kept (REQ-5). Nothing is replaced.
- A move that fails halfway leaves the entries before it in the reports folder. The next `worktree-remove-plan` lists what is left.
- A request that waits for a long-lived process is tried in every round and adds about five ledger rows each time. The retry also reads the machine's open files. AC-13 measures how often it happens.
- A hand edit inside `node_modules/` is lost, and only a stray file at its top is noticed; a `.env` deep in a package is not. A lock file above the folder may belong to another package set, and then the reinstall does not bring exactly that folder back.
- A large install takes time to walk and to delete. The budget of one plan is 120 seconds, so a `worktree-remove-plan` over hundreds of old Node worktrees answers `budget_spent` for the rest and needs several runs.
- What still stays: a `.env` that differs because the primary's was edited later, a `node_modules` linked by `worktree.symlinkDirectories` and a test repository in the notes. The share for Node projects is not measured, so no removal rate is promised.
- A build may embed a copy of an environment file or its values in `.next/`. File names inside an accepted folder are not checked, so that copy goes with the folder. A setting kept only in `.turbo/` goes too.
- On Windows there is no process table, so every worktree is kept, as today. No Windows result is claimed from Mac fixtures.

## Interview

- Q1: 랜딩한 카드의 워크트리와 브랜치를 묻지 않고 지울까요? → A: 안전 조건을 모두 만족하면 지워요. 사용자 결정 2026-12-31 13:17 KST.
- Q2: D-1부터 D-7까지와 D-10의 기본값으로 시작할까요? → A: 아직 묻지 않았어요. D-5, D-6, D-10의 기본값 B는 Node 프로젝트 측정값을 보고 리더가 2026-12-31에 정한 제안이에요.

## Decisions

D-1부터 D-7까지와 D-10은 사용자가 고르고, 비워 두면 기본값이에요. D-8과 D-9는 설계 결정이에요.

| Id | Decision | Options and default | Basis |
| --- | --- | --- | --- |
| D-1 | 버릴 파일만 옆에 있을 때의 체크 결과와 `.run-<n>` 폴더 | **A 두 경로 모두 항상 옮김(기본값)** / B 지금의 직접 확인하는 삭제처럼 지움 | 2026-12-31 결정은 "기록을 보관하고 확인함"을 조건으로 둬요. SPEC-20261211 D-2는 READY 노트에 인용돼 있다는 이유로 지우기로 했으니 A면 그 결정을 바꿔요 |
| D-2 | `docs/` 아래의 무시된 파일(표본 11곳 중 7곳) | **A 옮긴 뒤 제거(기본값)** / B 남김 | 7곳 모두 원본 결정 기록에 없는 줄이 1~2줄 있었어요. 옮기면 잃는 것이 없어요. SPEC-20261222 D-5의 "남김"을 이 폴더에서만 바꿔요 |
| D-3 | 레인 기록 안의 테스트용 저장소(`.git`)와 링크 | **A 남기고 이유를 보여 줌(기본값)** / B 저장소의 커밋이 원본에 모두 있을 때만 지우는 규칙을 별도 SPEC으로 | 커밋이 다른 곳에 있는지 이 명령은 알 수 없어요 |
| D-4 | `target/` 밖의 다른 무시 파일(달라진 `.claude/` 사본, `.claude/scheduled_tasks.lock`, `.playwright-mcp/` 등) | **A 남기고 이유를 보여 줌(기본값)** / B 일반 파일이면 모두 옮긴 뒤 제거 | 규칙에 없는 파일은 남긴다는 지금 테스트를 유지해요. 설계 문서 7절("표에 없는 파일은 보관하고 확인한 뒤에만 지움")을 글자대로 읽으면 B예요. B는 더 많이 지우지만 무엇이 옮겨질지 미리 알 수 없어요 |
| D-5 | `node_modules/`(맨 위와 작업 공간 폴더 아래) | A 남기고 이유를 보여 줌 / **B REQ-7의 조건을 모두 채우면 워크트리와 함께 지움(기본값)** | A면 Node 프로젝트의 워크트리가 거의 모두 남아요. B는 추적 중인 잠금 파일로 다시 설치할 수 있는 것만 지워요. 이 저장소 표본에서는 2곳이 더 풀려요 |
| D-6 | 자격 증명 이름의 파일이 원본 체크아웃의 사본과 같을 때 | A 그래도 남김 / **B 바이트까지 같으면 지금처럼 워크트리와 함께 지움(기본값)** | 같은 내용이 원본에 남아 있어서 잃는 것이 없어요. 다르거나 원본에 없으면 남기고 경로만 보여 줘요. 설계 문서 7절은 원본과 같은 사본을 따로 말하지 않아요 |
| D-7 | 사용 중이라 미룬 요청의 재시도 | **A 랜딩이 없는 `card land-queue`마다 한 번, 횟수 제한 없음(기본값)** / B 지금처럼 다른 카드가 닫힐 때만 / C 정한 횟수 뒤에 `kept`로 끝냄 | 새 예약 작업 없이 리더가 라운드마다 쓰는 명령에 붙어요. 지금도 횟수 제한은 없어요 |
| D-8 | 규칙은 한 벌만 둬요 | REQ-6, REQ-7, REQ-8은 `worktree-remove-plan`에도 같이 적용돼요 | 기준이 둘로 갈라진 것이 이번 문제의 원인이에요. 직접 확인하는 삭제는 여전히 사용자가 확인해요. 이미 쌓인 Node 워크트리도 이 명령으로 지울 수 있게 돼요 |
| D-9 | 이 SPEC이 바꾸는 앞선 규칙 | SPEC-20261209 REQ-3의 무시 파일 범위, SPEC-20261211 Non-goals의 "랜딩 정리는 그대로"와 D-2, SPEC-20261222 D-4의 `docs-site/node_modules/`와 D-5의 `docs/` 부분, SPEC-20261214 REQ-12의 랜딩 부분과 REQ-1의 "맨 위 폴더, 맨 위 잠금 파일" 및 Non-goals의 랜딩·하위 패키지 항목(빌드 폴더만 비우는 스윕에서는 그대로). 그 문서들은 고치지 않아요 | 규칙을 바꾸는 문서가 바뀌는 규칙을 이름으로 적어요 |
| D-10 | `.next/`, `.turbo/`, `.astro/` 빌드 결과 | A 남기고 막은 경로를 보여 줌 / **B 옆에 추적 중인 `package.json`이 있으면 워크트리와 함께 지움(기본값)** | A면 Next.js 프로젝트의 워크트리가 거의 모두 남아요. 설치 폴더가 아니라 빌드 결과라서 잠금 파일은 보지 않아요. 표의 한 줄은 고정 경로라 작업 공간 폴더를 담지 못해서 REQ-7의 검사를 함께 써요 |

## Result

2027-01-02 기준 제품 코드와 테스트의 head는 `41ba158c4b08c75ad064fd21773bd3df73c0a61a`예요. 아래의 관련 테스트·AC verify·clippy·뮤턴트 기록은 그 앞의 `43105efef52cd7fa321464421fe698ef92500b69`(따로 적은 것은 더 앞, 다시 만들기 전 브랜치 `spec/landing-cleanup-same-rules-20261231`의 커밋)에서 돌렸어요. 그 뒤의 수정("세 번째 리뷰 뒤에 더 고친 것")은 GitHub 카드 체크로 확인하고 결과를 카드 노트에 적어요.

이번 변경이 바꾼 것:

- 랜딩 뒤 정리가 사용자가 확인하는 삭제와 같은 규칙 한 벌로 판단해요: 카드가 닫히면 그 카드의 검증된 워크트리의 무시 파일을 삭제 미리보기와 같은 버릴 파일 표와 기록 인식으로 판단해요(REQ-1). 표에 이름이 있는 파일과 원본과 같은 `.env`는 워크트리와 함께 지워지고, 영수증은 언제나 기록 폴더로 옮겨져요(D-1).
- 영수증의 `.run-<n>` 복사본과 `docs/` 아래의 무시된 파일도 기록으로 옮겨요(REQ-6). `.moai/local/cache/spec-trailers.json`은 버릴 파일 규칙으로 더해요.
- 자격 증명 이름의 파일은 원본 체크아웃과 바이트까지 같을 때만 지워지고, 다르면 워크트리가 `secret_name` 이유와 경로 하나로 남아요(REQ-8, D-6).
- 작업 공간의 `node_modules`와 추적 중인 잠금 파일로 다시 설치할 수 있는 맨 위 `node_modules`, 그리고 옆에 추적 중인 `package.json`이 있는 `.next`·`.turbo`·`.astro`는 워크트리와 함께 가요(REQ-7, D-5·D-10). 폴더가 계획 뒤에 바뀌면 미리보기의 line digest가 달라져 적용이 거절돼요.
- `card land-queue`는 아무것도 랜딩하지 않은 실행에서 미뤄진 정리 요청을 스윕 없이 한 번씩 다시 돌리고, 응답의 `cleanup` 블록이 이유별 개수와 최대 20행을 보여 줘요(REQ-9·REQ-10). `--preflight`는 읽기만 해요.
- 정리 단계 행은 옮긴 기록 폴더와 개수, 지운 브랜치의 커밋, 남은 워크트리의 막은 경로를 이름으로 적어요(REQ-11).

설계 검토 뒤에 더 고친 것:

- 의심스러우면 남겨요(REQ-2, REQ-7): 링크와 특수 파일, 받아들이지 않은 설치·빌드 폴더 안의 파일, 읽지 못한 `target/`, 원본 쪽 경로에 링크가 있는 `.env` 비교, 보지 않기로 표시한(`assume-unchanged`·`skip-worktree`) 추적 파일이 디스크에 있는 워크트리는 남아요. 형제 패키지의 잠금 파일과 위쪽 폴더의 `package.json`은 더는 근거가 아니에요.
- 적용이 계획의 head와 브랜치, 파일 목록을 기록 이동 전, 이동 뒤, 설치 폴더 삭제 뒤에 다시 읽어요(REQ-3). 설치 폴더를 다시 걷다 시간이 다하면 `budget_spent`예요.
- 삭제와 이동은 중간에 링크가 있으면 거절해요. 빈 기록 폴더도 옮겨지고, 밖에 다른 이름(하드 링크)이 있는 원본은 복사해서 권한을 건드리지 않고, 옮기는 사이 바뀐 원본은 남겨요.
- `docs/` 기록과 응답에 더한 키는 삭제 판정과 랜딩에만 붙어요(REQ-12).
- 대기열 응답은 워크트리마다 가장 새 결과만 세고, 쉼표가 든 경로를 한 경로로 보여 주고, 재시도가 지운 것도 `writes`에 반영해요(REQ-10). 지운 브랜치의 커밋은 git이 실제로 지웠다고 답한 값이에요(REQ-11).

독립 사전 리뷰 뒤에 더 고친 것:

- 설치 폴더를 지운 뒤의 재확인이 처음 확인과 같은 범위예요(REQ-3). 건너뛰는 폴더 없이 카드 예약·중첩, 브랜치 예약, 파일, 계획 뒤 이동, 숨긴 변경을 다시 읽고, 지운 폴더가 다시 생겨 있으면 남겨요.
- 보지 않기로 표시한 추적 파일은 "찾을 수 없음"일 때만 없는 것으로 봐요. 읽지 못한 경로와 UTF-8이 아닌 이름은 남겨요(REQ-2).
- 기록의 목적지를 링크까지 풀었을 때 지울 워크트리 안이거나 풀 수 없으면 이동을 거절해요(REQ-4).
- 적용이 거절한 워크트리도 대기열 응답에 이유 단어가 붙어요(REQ-10).
- 보존 테스트가 링크 값과 링크 대상의 바이트를 함께 비교하고, 바깥 파일은 내용으로 확인해요(AC-11).
- `check-affected-<12hex>`와 `.run-<n>`을 cargo 표식이 있어도 기록으로 보는 것은 통째 삭제를 판단할 때(삭제 미리보기와 랜딩)만이에요. 기본 GC와 스윕은 `target/`을 예전처럼 읽어요(REQ-12).
- 랜딩 정리는 `CACHEDIR.TAG`가 있는 `target/` 하위 폴더 바로 아래에 cargo가 만들지 않는 항목이 있으면 워크트리를 남겨요(REQ-2). `.cargo-lock`까지 함께 있는 폴더도 같은 검사를 거쳐요. `.cargo-lock`만 있는 프로필 폴더(예: `target/debug`)는 보지 않아요.

세 번째 리뷰 뒤에 더 고친 것:

- 설치 폴더나 빌드 폴더를 지우지 못한 결과에도 `apply_failed` 이유가 붙어 대기열의 행과 이유별 개수에 나와요(REQ-10). 테스트: `land_queue_names_kept_a_failed_install_delete`.
- 랜딩 정리의 적용 재확인은 git의 워크트리 목록을 다시 읽어, 적용을 시작한 뒤 안에 생긴 워크트리가 있으면 남겨요(REQ-3). 목록을 읽지 못하면 `status_unknown`이에요. 다른 모드에서 `trim`은 예전처럼 적용이 처음 읽은 목록만 보고, `remove`는 파일 검사(`ignored_split`)가 예전처럼 목록을 다시 읽어요(REQ-12). 테스트: `what_appears_during_an_install_delete_keeps_the_worktree`의 `nested`, `apply_reads_nesting_and_claims_again_right_before_it_acts`.
- `land_queue_names_kept_a_failed_install_delete`와 `what_appears_during_an_install_delete_keeps_the_worktree`는 이 Mac에서 돌리지 못해(디스크 여유가 모자라 빌드가 거절돼요) GitHub 카드 검사로 돌렸어요. 뮤턴트 결과는 아래 가드 뮤턴트에 있어요.

관련 테스트(lib의 GC·브랜치·정리·최적화 모듈, 랜딩 정리·증거·삭제 확인·node 정리·카드 정리 대기열·브랜치 GC·워크트리 삭제 통합 테스트, `land_queue_`): 343/343 통과.

확인(AC별). `43105efef5`의 수는 각 AC의 verify 명령을 적힌 그대로 한 자리에서 차례로 실행한 결과예요(모두 exit 0). `47009c5b58`의 수는 Linux 카드 검사(run 53237918306)의 테스트 로그에서 그 필터에 드는 통과 테스트를 센 것이고, 이 head에서 verify 명령 자체는 not_run이에요.

- AC-1: met. `43105efef5` 5/5, `47009c5b58` 통과 5개.
- AC-2: met. `43105efef5` 10/10, `47009c5b58` 통과 10개.
- AC-3: met. `43105efef5` 42/42, `47009c5b58` 통과 42개.
- AC-4: met. `43105efef5` 52/52, `47009c5b58` 통과 52개.
- AC-5: met. `43105efef5` 3/3, `47009c5b58` 통과 3개.
- AC-6: met. `43105efef5` 12/12, `47009c5b58` 통과 12개. 처음 verify 명령은 `secret_name` 필터라 랜딩 쪽이 빠져서 `_env_`·`_pem_` 필터를 더한 명령이에요.
- AC-7: met. `43105efef5` 1/1, `47009c5b58` 통과 1개.
- AC-8: met. `43105efef5` 4/4, `47009c5b58` 통과 5개(테스트 1개 추가).
- AC-9: met. `43105efef5` 2/2, `47009c5b58` 통과 2개.
- AC-10: met. `43105efef5` 205/205, `47009c5b58` 통과 205개. `tests/card_cleanup_outbox_cli.rs`의 `git` 헬퍼에서 픽스처 커밋 날짜를 고정했어요(사용자 결정 2027-01-01, Plan 2). 단언은 바꾸지 않았어요.
- AC-11: met. `43105efef5` 7/7, `47009c5b58` 통과 7개. `47009c5b58`의 CI 로그에는 `READBACK` 줄이 남지 않아, 카드 노트에는 `43105efef5`의 출력을 인용해요.
- AC-12: met. `43105efef5` 88/88, `47009c5b58` 통과 88개.
- AC-13: not_run. 설치 뒤 리더 측정.
- AC-14: met. `43105efef5` 26/26, `47009c5b58` 통과 26개.
- `cargo clippy --lib --tests -- -D warnings` exit 0, 포맷 검사 exit 0. 이 SPEC의 앞선 커밋에 남아 있던 clippy 오류 2개(`recheck_entry`의 인자 수, 테스트 헬퍼의 lifetime)도 여기서 고쳤어요.
- 카드 체크(`check affected --card`): `43105efef5`에서는 not_run(사용자 결정 2027-01-01 17:56, 묶음마다 한 번). 네 번째 수정은 `card ci-check`로 돌려요.

알려진 한계:

- 읽지 못한 프로세스는 지금처럼 건너뛰어요. 그 프로세스가 워크트리 안에서 일해도 보이지 않아요.
- 마지막 재확인과 `remove_dir_all`·`git worktree remove` 사이에는 틈이 남아요.
- 이동 뒤 재확인이 거절하면 이미 옮긴 기록은 기록 폴더에 남아요.
- 보지 않기로 표시한 추적 파일이 디스크에 있으면 내용이 같아도 워크트리가 남아요.
- 설치 폴더는 지금처럼 항목 수와 가장 새 수정 시각만 비교해요(SPEC-20261214 REQ-9).
- 정리 대기열 파일을 다시 읽지 못했을 때의 기존 동작은 이 SPEC 범위 밖이에요.
- 낯선 파일 검사는 표식 폴더 바로 아래만 봐요. 프로필 폴더 안과 더 깊은 곳에 둔 기록은 가려내지 못해요.
- 낯선 파일 검사는 랜딩 정리에만 있어요. 스윕의 빌드 정리는 예전처럼 잠금 표식(`.cargo-lock`)이 있는 cargo 폴더를 지우므로, 랜딩에서 남긴 파일도 그 폴더에 잠금 표식이 같이 있으면 나중에 스윕이 지울 수 있어요. 삭제 미리보기도 예전 그대로예요.
- `CACHEDIR.TAG` 폴더 바로 아래에 코드의 허용 이름(`src/worktree_gc.rs`의 `cargo_strangers`)에도, 프로필·대상 트리플 폴더에도 해당하지 않는 항목이 있으면 의심으로 보고 워크트리를 남겨요. 그런 이름을 쓰는 도구의 `--target-dir` 폴더도 남아요.
- 허용 이름은 이름과 종류(파일·폴더)만 봐요. 허용한 파일의 내용과 허용한 폴더의 안쪽은 읽지 않아요.
- 기록 목적지 확인은 지울 워크트리 하나와만 비교해요. 보고 폴더에 다른 삭제 대상을 가리키는 링크를 심어 두면 기록이 그쪽으로 갈 수 있어요.
- `target/notes/` 아래에 설치·빌드 폴더 이름의 하위 폴더가 있으면 워크트리를 남기지 않고 그 안의 파일을 기록으로 옮겨요.
- 통째로 무시된 상위 폴더 아래의 설치 폴더(예: `scratch/web/node_modules`)는 찾지 못해서 워크트리가 남아요.
- 적용 중에 조상 검사(`merge-base`)가 실패하면 버릴 파일 표만 꺼지고, 계획 뒤에 건 워크트리 잠금은 재확인이 읽지 않아요. 커밋은 브랜치에 남고, 잠긴 워크트리는 git이 제거를 거절해요.
- `target/` 바로 아래의 `.env`는 원본과 같아도 남아요.
- 브랜치 tip을 읽는 것과 지우는 것은 원자적이지 않고, git 출력에서 지운 커밋을 읽지 못하면 계획의 tip을 적어요.
- 목적지 확인과 이동 사이에 목적지나 원본을 바꿔치기하는 경합은 막지 못해요.
- 원본 쪽 경로의 링크 검사, 기록 목적지가 지울 워크트리 밖인지 보는 검사, 계획 뒤 이동의 재확인은 모든 모드에 걸려요. 지우는 일을 줄이기만 해요.
- 적용을 시작한 뒤 안에 생긴 워크트리를 재확인이 따로 다시 찾는 것(`nested_since`)은 랜딩 정리에만 있어요. 다른 모드에서 `trim`은 적용이 처음 읽은 목록만 보고, `remove`는 파일 검사가 예전처럼 목록을 다시 읽어요(REQ-12).
- 마지막 목록 읽기 뒤, 삭제가 끝나기 전에 생긴 워크트리는 막지 못해요.

이번 변경 전부터 있던 동작:

- `docs/` 아래의 `.log` 파일은 `.log` 규칙에 먼저 걸려 기록으로 옮기지 않고 지워요(Risks의 `*.log` 규칙).
- `git worktree list --porcelain`을 `-z` 없이 읽고, `target`의 `lstat` 실패를 빈 폴더로 읽어요.
- 스윕의 `trim`은 FIFO로 바뀐 항목도 지워요.
- 미룸(`deferred`) 판단은 거절·실패 문구에 임시 이유 단어가 들어 있는지를 부분 문자열로 봐요. 경로 이름에 그 단어가 들어 있으면 남김을 미룸으로 셀 수 있어요.
- 원본과 바이트를 비교하거나 이동을 확인할 때 파일 전체를 메모리에 읽어요.

- 이미 있는 기록 폴더에 이름이 겹치지 않으면 합쳐요. 이것을 거절하려면 승인된 SPEC-20261204 REQ-3(중단된 이동은 다시 미리보기로 이어 감)을 개정해야 해서 사용자 답을 기다려요. 답이 오기 전에는 바꾸지 않아요.

가드 뮤턴트(가드를 하나씩 지우고 테스트를 실행, 끝나면 `git show HEAD:`로 되돌려 작업 트리가 깨끗한 것을 확인). 아래 첫 묶음은 head `3058ce5f48`에서 돌렸고, 이번에 줄이 바뀐 처음 두 개는 `43105efef5`에서 다시 돌렸어요:

- `guard-mutant: worktree_gc::tests::a_head_or_branch_that_moved_after_the_plan_refuses | moved_since_plan call before the first write | exit 100`
- `guard-mutant: worktree_gc::tests::what_appears_during_the_moves_keeps_the_worktree | re-check after the record moves | exit 100`
- `guard-mutant: worktree_gc::tests::a_parent_turned_into_a_link_deletes_and_moves_nothing_outside | link check before an install delete | exit 100`
- `guard-mutant: worktree_gc::tests::a_parent_turned_into_a_link_deletes_and_moves_nothing_outside | link check before a record move | exit 100`
- `guard-mutant: worktree_gc::tests::an_unreadable_target_is_kept | unreadable target entry | exit 100`
- `guard-mutant: worktree_gc::tests::a_backslash_name_matches_no_rule | Windows-only separator conversion | exit 100`
- `guard-mutant: worktree_gc::tests::an_empty_record_folder_arrives | empty record folder creation | exit 100`
- `guard-mutant: worktree_gc::tests::a_hard_linked_source_keeps_its_mode_outside | copy for a hard-linked source | exit 100`
- `guard-mutant: worktree_gc::tests::the_default_pace_takes_no_docs_record | removal-judgement condition on docs records (lib) | exit 100`
- `guard-mutant: worktree_gc::tests::a_spent_re_walk_answers_budget_spent | budget_spent answer of the install re-walk | exit 100`
- `guard-mutant: branch_gc::tests::a_deleted_branch_answers_the_commit_git_deleted | deleted commit read from git branch -d | exit 100`
- `guard-mutant: install_rule_a_sibling_lock_accepts_no_install | lock file directly in the folder | exit 100`
- `guard-mutant: install_rule_a_package_json_above_accepts_no_build_output | package.json directly beside a build output | exit 100`
- `guard-mutant: install_rule_a_refused_build_output_with_only_logs_keeps_the_worktree | keeping files of a refused install folder | exit 100`
- `guard-mutant: rules_guard_a_hidden_tracked_change_keeps_a_leftover_worktree | hidden tracked change check | exit 100`
- `guard-mutant: rules_guard_a_verdict_keeps_a_docs_file | removal-judgement condition on docs records (verdict) | exit 100`
- `guard-mutant: rules_kept_a_link_in_a_lane_folder | non-regular file gate in a lane folder | exit 100`
- `guard-mutant: rules_kept_an_env_whose_primary_folder_is_a_link | link check on the primary side of the copy test | exit 100`
- `guard-mutant: card_land_queue_cli::land_queue_names_kept_only_the_newest_result | status filter after the newest row | exit 100`
- `guard-mutant: card_land_queue_cli::land_queue_names_kept_a_path_with_a_comma_whole | JSON list of the kept paths | exit 100`
- `guard-mutant: card_land_queue_cli::land_queue_retries_a_pending_cleanup_and_names_the_kept_reason | retry removal counted as a write | exit 100`

이번 수정의 가드(head `1dc6154dd5`. `rules_kept_a_stray_file_in_a_tagged_build_folder`를 쓰는 네 개와 `receipt split of the stray check`는 테스트를 고친 `43105efef5`에서 돌렸어요):

- `guard-mutant: rules_removed_a_run_folder_with_a_cachedir_tag_is_moved | receipt split of the removal plan | exit 100`
- `guard-mutant: rules_kept_a_stray_file_in_a_tagged_build_folder | removal-only condition on the receipt split | exit 100`
- `guard-mutant: rules_kept_a_stray_file_in_a_tagged_build_folder | stray check of the landing plan | exit 100`
- `guard-mutant: rules_kept_a_stray_file_in_a_tagged_build_folder | landing-only condition on the stray check | exit 100`
- `guard-mutant: worktree_gc::tests::what_appears_during_an_install_delete_keeps_the_worktree | stray check of the apply re-check | exit 100`
- `guard-mutant: worktree_gc::tests::what_appears_during_an_install_delete_keeps_the_worktree | whole re-check after the install delete | exit 100`
- `guard-mutant: worktree_gc::tests::what_appears_during_an_install_delete_keeps_the_worktree | no folder skipped after the install delete | exit 100`
- `guard-mutant: worktree_gc::tests::a_hidden_file_that_cannot_be_seen_is_not_absent | a name that is no UTF-8 keeps | exit 100`
- `guard-mutant: worktree_gc::tests::a_hidden_file_that_cannot_be_seen_is_not_absent | only not-found reads as absent | exit 100`
- `guard-mutant: worktree_gc::tests::a_destination_that_leads_into_the_worktree_is_refused | resolved destination inside the worktree | exit 100`
- `guard-mutant: card_land_queue_cli::land_queue_names_kept_an_apply_refusal | reason word of an apply refusal | exit 100`
- `guard-mutant: rules_removed_a_run_folder_with_a_cachedir_tag_is_moved | receipt split of the stray check | exit 100`
- `guard-mutant: rules_removed_a_run_folder_with_a_cachedir_tag_is_moved | receipt split of the apply re-check | exit 100`

네 번째·다섯 번째 수정의 가드(head `316a3d273f`에 뮤턴트 커밋을 얹어 GitHub 카드 검사로 돌렸고, 뮤턴트는 카드 브랜치에 넣지 않았어요):

- `guard-mutant: card_land_queue_cli::land_queue_names_kept_a_failed_install_delete | reason word of a failed delete | exit 100`
- `guard-mutant: worktree_gc::tests::apply_reads_nesting_and_claims_again_right_before_it_acts | second read of the worktree list for a landing | exit 100`
- `guard-mutant: worktree_gc::tests::what_appears_during_an_install_delete_keeps_the_worktree | second read of the worktree list for a landing | exit 100`

두 번째 줄은 랜딩 `trim` 단언이 `trimmed`로 바뀌어 잡았어요. 세 번째 줄의 `nested`는 가드를 지워도 `remove`의 파일 검사가 남겨서, 이유 단어가 `files_outside_build_output`으로 달라지는 것으로 잡혀요.

Windows: head `65dbfdd797`의 `card ci-check --os all`(run 53231995053)에서 테스트 빌드가 `between_steps`를 쓰지 않는다는 오류로 clippy에서 멈췄어요. 이 함수를 부르는 테스트가 모두 unix 전용이라, 함수도 unix에서만 빌드해요. 이 수정 뒤의 결과는 카드 노트에 있어요.

남은 일: 문서 카드(Plan 10), AC-13 측정.
