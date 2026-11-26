---
id: SPEC-20261126-reports-staged-guard
title: "reports 폴더 아래의 추가·수정을 담은 커밋을 호스트 훅 가드가 거절해요"
status: draft
revision: 3
created: 2026-11-26
branch: spec/reports-staged-guard-20261126
---

# reports 폴더 아래의 추가·수정을 담은 커밋을 호스트 훅 가드가 거절해요

## Intent

사용자 지시(2026-11-25): "reports 커밋을 하면 안된다. 그리고 .moai-cli 제거하기로 하지 않나? reports는 ~/.moai/reports으로 모두 옮기고 제거해라". 추적 해제, `.gitignore`, 추적 파일 0개 스캔은 `SPEC-20261121-project-state-move` 가 착지했고, 커밋 시점의 거절은 그 SPEC 에서 빠져 이 SPEC 으로 왔어요(그 SPEC 의 D-8: 호스트 훅 가드). 지금은 `git add -f` 로 보고서를 다시 담아 커밋해도 막는 것이 없고, 스캔은 `check affected` 가 도는 때에야 걸려요. 이 SPEC 은 Claude Code 의 Bash 도구가 부르는 `git commit` 앞에서, 그 커밋이 가져갈 변경 가운데 루트의 상태 폴더 `reports` 아래 추가·수정이 있으면 거절해요. 삭제는 통과해요.

NeXT 끝 `5a6aa857d3` 에서 읽은 사실: `tool_preflight_deny`(`src/hook_engine.rs`)는 Bash 가드와 선택 가드 뒤에서 `issue/` 브랜치의 커밋만 청구 토큰을 검사해요. 커밋 내용을 보는 가드는 없어요. 저장소의 git `pre-commit` 은 `git diff --cached --check` 만 해요. `src/hooks.rs` 는 훅 목록을 만드는 파일이라 이 규칙의 자리가 아니에요.

## Non-goals

- 같은 명령 줄이 만들거나 옮겨 오는 파일(`cp`, 리다이렉션, `git mv`)을 훅 시점에 읽는 일: 아직 없어서 읽을 수 없어요.
- `cd x && git commit` 의 `x` 를 따라가는 일(세션 폴더만 읽어요), 설정의 git alias, `--git-dir`·`--work-tree`·`GIT_INDEX_FILE`·`-p`·`--interactive`·`--pathspec-from-file` 형태.
- merge·cherry-pick·revert·rebase·`commit-tree`·터미널에서 한 커밋: 훅 도구 밖이에요.
- git 의 `pre-commit` 훅을 바꾸거나 설치하는 일.
- 루트가 아닌 중첩 프로젝트의 상태 폴더, 예외 파일, 끄는 설정.
- `.gitignore` 와 문서(`docs/`) 변경.

## Requirements

- REQ-1: When the changes a Bash `git commit` would take, read before the command line runs, include a change other than a deletion under a `reports` folder of a root state folder, the tool-preflight guard shall deny the call with one fixed sentence on every branch, a dry run included. · failure: none
- REQ-2 (REQ-1): IF the changes under those folders are only deletions or renames out of them, THEN the guard shall add no refusal.
- REQ-3: When a commit takes worktree changes through `-a`, `--all` or `-i`, the guard shall judge those changes as well as the whole staged set. · failure: none
- REQ-4 (REQ-3): IF a query for worktree changes fails, THEN the guard shall decide from the staged changes it could read.
- REQ-5: When an earlier `git add` or `git stage` on the same command line would stage an existing file under those folders, the guard shall deny the line whatever the later commit names. · failure: none
- REQ-6: The guard shall judge each commit in the directory that its `-C` options name, reading that work tree's own index.
- REQ-7: The guard shall match the folder prefix from the work-tree root without regard to ASCII case and without being changed by `diff.relative`.
- REQ-8 (REQ-1): IF git cannot answer for the directory, THEN the guard shall add no refusal and leave the call to the other guards.
- REQ-9: The tool-preflight capabilities answer shall name this guard and the commit forms it does not read.
- REQ-10: When a commit names pathspecs without `-i`, the guard shall judge only the staged and worktree changes under those pathspecs in each reading of the line that REQ-11 adds, apart from the refusal of REQ-12. · failure: none
- REQ-11 (REQ-1): Where the guard cannot tell whether text on the command line runs, such as an `add` or `commit` argument starting with `#`, text after a `#` or the body of a here-document, it shall judge the line both with that text left out or cut there and with it kept, leaving out of the kept reading only the body of a quoted here-document that forms a commit message, and deny when any reading takes a report. · failure: none
- REQ-12 (REQ-1): IF a comment, a here-document body other than a commit message, or a line that cannot be split names both `git` and `commit` once its quote marks and backslashes are removed, THEN the guard shall deny the call when `git add -A` in the session folder, forced when the line asks for force, would stage a report or `git commit -a` there would take one.

## Acceptance

- AC-1 (REQ-1): 임시 저장소에서 보고서를 담은 커밋이 거절되고 커밋 수가 그대로이며 허용되는 대조 커밋은 들어가요(`spec/` 브랜치와 첫 커밋 포함); 추가·수정·형식 변경·폴더 안으로의 이름 바꾸기, `--dry-run`, 같은 줄에서 담긴 것을 내리고 커밋하는 줄이 모두 거절돼요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli a_denied_report_commit_makes_no_commit`
  verify: `cargo test --locked --offline --test hooks_reports_guard_cli add_modify_type_change_and_rename_in_are_refused`
- AC-2 (REQ-2): 삭제, 폴더 밖으로의 이름 바꾸기, 비슷한 경로(`docs/reports/`)는 통과해요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli deletions_rename_out_and_other_paths_pass`
- AC-3 (REQ-3, REQ-4, REQ-10, REQ-11): `-a`·`-am`·`--all`·`-i` 커밋과 보고서를 가리키는 pathspec 커밋은 거절되고, 담긴 보고서를 빼고 다른 경로만 적은 pathspec 커밋은 통과하며, heredoc 메시지·`-uall`·리다이렉션을 pathspec 으로 잘못 읽지 않아요. 예외로 `#` 으로 시작하는 낱말이 있으면 그 앞에서 자른 읽기도 판정해서, `git commit -m x -- '#notes.md'` 처럼 이름이 `#` 으로 시작하는 파일만 적은 커밋은 다른 보고서를 가져갈 수 있는 상태면 거절돼요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli commit_all_and_pathspec_changes_are_judged`
- AC-4 (REQ-5): 같은 줄의 `git add`(`-f`, `-A`, `-u` 포함) 뒤 커밋이 거절되고, 아직 없는 파일만 담는 줄은 통과해요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli an_add_on_the_same_line_is_judged`
- AC-5 (REQ-6): `git -C` 와 연결 워크트리는 자기 인덱스로 판정해요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli dash_c_and_linked_worktrees_read_their_own_index`
- AC-6 (REQ-7): 두 상태 폴더 이름이 대소문자와 무관하게, 하위 폴더에서 `diff.relative=true` 로 실행해도 걸려요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli both_folders_match_in_any_case_from_the_root`
- AC-7 (REQ-8): 저장소가 아닌 폴더에서는 이 가드가 아무것도 거절하지 않아요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli an_unreadable_folder_adds_no_refusal`
- AC-8 (REQ-9, REQ-1): capabilities 답이 이 가드와 읽지 않는 형태를 말하고, 기존 preflight 테스트가 질의 하나만큼 늘린 git 실행 횟수로 통과해요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli capabilities_name_the_reports_guard`
  verify: `cargo test --locked --offline --test hook_dispatch_cli`
- AC-9 (REQ-11, REQ-12, REQ-1): 보고서가 담긴 상태에서 셸이 커밋을 실행하는 줄이 거절돼요: `$(date)#x`, `${x:- #}`, 백틱 안의 주석, `a\ #b` 뒤의 커밋, `if … then bash <<EOF`, `bash<<EOF`, `. /dev/stdin <<EOF`, `cat <<EOF | sh`, 따옴표 없는 본문의 `$(git commit …)`, `$((1<<2))` 다음 줄의 커밋, 큰따옴표 안의 명령 치환, `-c`·`eval` 스크립트 안의 같은 형태. 커밋 메시지로 쓰는 따옴표 친 heredoc 본문은 pathspec 을 가리지 않아요. 따옴표 짝에 가려 나눌 수 없는 커밋은 수정했거나 담지 않은 보고서만 있어도 거절되고, 보고서 변경이 삭제뿐이면 통과해요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli text_the_shell_may_run_is_judged`

## Scope

- write: `.moai/specs/SPEC-20261126-reports-staged-guard/spec.md`, `src/hook_guards.rs`, `src/hook_engine.rs`, `tests/hooks_reports_guard_cli.rs`, `tests/hook_dispatch_cli.rs`
- read-only: `src/hooks.rs`, `src/claim_verify.rs`, `src/state_root.rs`, `tests/reports_untracked.rs`, `tests/path_root_direct_sites.rs`
- forbidden: 기존 거절 규칙을 약하게 하는 것, 실제 HOME 설정을 읽고 쓰는 것(테스트는 임시 HOME 만), 공용 파일을 범위에 넣는 것, 카드 번호를 SPEC id·가지·커밋에 쓰는 것

## Plan

1. 실패하는 테스트를 새 파일 `tests/hooks_reports_guard_cli.rs` 에 먼저 써요(임시 저장소, 임시 HOME).
2. `src/hook_guards.rs` 에 규칙을 두어요. 명령 해석은 기존 `shell_commands`·`git_subcommands`(`src/claim_verify.rs`)와 `git_dir_of` 를 재사용하고 셸 해석기를 새로 만들지 않아요. 그 앞에서 `without_unrun_text` 가 글을 두 가지로 정리해요: 주석, 줄 잇기, 셸이 실행하지 않는 heredoc 본문을 걷어 낸 읽기와, 커밋 메시지가 확실한 본문만 빼고 남긴 읽기예요. 두 읽기를 적힌 그대로와 `open_shell_structure` 로 연 글로 읽고, 큰따옴표 안의 명령 치환과 `-c`·`eval` 스크립트도 같은 방식으로 읽어요. 걷어 낸 주석·본문이나 나눌 수 없는 글이 `git` 과 `commit` 을 말하면 세션 폴더를 `git add -A`(줄에 force 가 있으면 `-fA`)와 `git commit -a` 기준으로 판정해요(담긴 것만이 아니라 수정·미추적 보고서도 봐요. `-C` 는 따라가지 않아요). `add`·`commit` 인자는 끝까지 읽고, `--` 앞뒤의 `#` 으로 시작하는 낱말마다 거기서 자른 읽기를 하나씩 더해요. 어느 읽기든 보고서를 가져가면 거절해요.
   git 질의는 모두 `reports_git` 으로 돌려요(`git_lookup` 은 쓰지 않아요). 옵션은 `--no-optional-locks`, `-c core.fsmonitor=false`, `-c core.untrackedCache=false`, `-c core.hooksPath=/dev/null`, `-c protocol.allow=never` 이고, git 환경을 정리한 뒤 `GIT_NO_LAZY_FETCH=1`, 빈 `GIT_ALLOW_PROTOCOL`, `GIT_CONFIG_COUNT`·`GIT_CONFIG_KEY_<n>`·`GIT_CONFIG_VALUE_<n>` 덮어쓰기를 넣어요.
   - 담긴 것: `diff --cached --name-only -z --no-renames --no-relative --diff-filter=d --no-ext-diff --no-textconv --ignore-submodules=dirty`.
   - 작업 트리: 먼저 `config -z --name-only --get-regexp ^(filter|hook)\.` 로 이름을 읽어 filter 는 `clean`·`process` 를 비우고 `required=false`, hook 은 `enabled=false` 로 덮어요. 그 뒤 `status --porcelain -z --untracked-files=no --no-renames --ignore-submodules=dirty` 를 돌려, 작업 트리 쪽 변경이 삭제가 아닌 항목만 봐요. 이름을 못 읽으면 내용을 비교하지 않아요.
   - 같은 줄의 `git add`: 작업 트리 질의를 보고, `-u` 가 아니면 `ls-files -z --others --full-name`(`-f` 가 아니면 `--exclude-standard`)도 봐요.

   일반 커밋은 담긴 것 전체를 보고, `-a`·`-i` 는 작업 트리 질의를 더하며, pathspec 만 적은 커밋은 두 질의를 그 pathspec 으로 좁혀요. 어느 질의도 인덱스를 다시 쓰지 않아요.
3. `src/hook_engine.rs` 의 `tool_preflight_deny` 에서 identity 가드 뒤, `issue/` 브랜치만 보는 조기 반환 앞에 불러요. 거절은 `permissionDecision=deny`, 문장은 `MoAI tool-preflight:` 로 시작하는 고정 문장이고 로그에는 고정 이유만 남겨요.
4. capabilities 답에 가드 이름과 읽지 않는 형태를 더하고, `tests/hook_dispatch_cli.rs` 의 git 실행 횟수 단정과 그 테스트 이름을 새 값에 맞춰요.
5. `cargo fmt --all`, 표적 테스트(nextest 포함), 가드 뮤턴트, 위험 경로 실행, `check affected --card` 한 번. 위험 경로 실행은 leader 결정 10013 에 따라 셸 스크립트나 바이너리 직접 실행이 아니라 `tests/hooks_reports_guard_cli.rs` 의 Rust 통합 테스트로 해요. 세 테스트가 만든 바이너리의 `hook-dispatch --host claude --event tool-preflight` 를 임시 저장소에 대고 돌려요.
   - `a_denied_report_commit_makes_no_commit`: 거절한 커밋은 커밋 수가 그대로이고, 허용한 대조 커밋은 들어가요.
   - `the_queries_run_no_program_the_repository_names`: 프로그램을 지정한 저장소에서 가드의 질의가 그 프로그램을 실행하지 않아요.
   - `the_queries_leave_the_index_as_it_is`: 가드가 답한 앞뒤의 `.git/index` 바이트가 같아요.

   테스트 파일이 직접 띄우는 git·훅·셸 자식은 환경을 비운 뒤 `PATH`, 임시 HOME(`USERPROFILE` 포함), 임시 `CLAUDE_CONFIG_DIR`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_SYSTEM=/dev/null`, `LC_ALL=C` 를 받아요(`Fixture::isolate`). `clean_env` 는 `DEVELOPER_DIR` 와 프로세스 표 테스트 스위치를 더 넣어요. 실행 파일을 쓰는 공용 도우미 `common::write_executable` 의 `sh` 는 부른 쪽 환경을 물려받고 파일을 쓰고 모드를 바꾸기만 해요.

## Risks

- **사용자 프로젝트에도 적용돼요(tier 2, 새 거절).** 훅을 설치한 모든 프로젝트에서 보고서 폴더를 커밋하면 거절돼요. 사용자 지시와 보고서 저장 위치(`~/.moai/reports/<project>/`)와 맞지만, HTML 보고서 스킬 묶음이 `.moai/reports/` 에 쓰는 프로젝트가 커밋하던 흐름은 막혀요.
- 커밋 하나에 git 질의가 하나 이상 늘어요.
- 훅은 실행 전 상태를 읽어요: 같은 줄에서 담긴 것을 내리고 커밋해도 거절돼요. 거절 문장이 따로 한 명령으로 내리라고 알려 줘요.
- 같은 줄에서 보고서를 담고 다른 경로만 커밋해도 거절해요.
- heredoc 메시지의 따옴표가 셸 분해를 깨뜨리면 본문이 pathspec 으로 읽힐 수 있어요: AC-3 의 테스트로 막아요.
- 훅 시간 제한(10초)이나 엔진 오류는 막지 않아요. 착지한 바이너리를 설치해야 동작해요.

## Decisions

| id | decision | why | alternative |
| --- | --- | --- | --- |
| D-1 | 예외 파일 없음(`plan-audit/.gitkeep` 도 거절) | `SPEC-20261121-project-state-move` 의 REQ-11 이 추적 파일 0개를 예외 없이 정했고 지금도 0개예요. `.gitignore` 268~271줄은 그 파일을 아직 풀어 두지만 이 SPEC 은 그 파일을 안 바꿔요 | 그 경로 하나 예외(처음 선택지 글은 스캐폴드 파일 통과였어요) |
| D-2 | 작업 트리 루트의 상태 폴더만 | 기존 `.gitignore` 와 스캔이 루트 기준이에요 | 중첩 폴더까지 |
| D-3 | 같은 줄의 `git add` 도 판정 | 에이전트가 가장 자주 쓰는 형태라 빼면 가드가 쉽게 지나가져요 | `add -f` 글자만 거절하거나 범위 밖 |
| D-4 | `cd x && git commit` 은 범위 밖 | 셸 이동을 안전하게 따라가는 장치가 없어요 | 글자 `cd` 구간만 따라가기 |
| D-5 | git 이 답하지 못하면 통과 | 기존 identity 가드의 관례이고, 그런 폴더의 커밋은 대개 git 이 실패해요 | 거절 또는 묻기 |
| D-6 | 훅을 설치한 모든 프로젝트에 적용 | 담긴 것이 있는데 폴더가 지워진 경우도 잡아요 | 상태 폴더가 있을 때만 |
| D-7 | 끄는 설정 없음 | 보고서 커밋 금지는 사용자 지시예요 | HOME 설정 스위치 |
| D-8 | 문서 변경 없음 | 카드 기준에 문서가 없어요 | `docs/hooks-generation.md` 에 한 줄 |
| D-9 | 대소문자는 항상 무시 | 대소문자를 구별하는 파일 시스템에서 `.MOAI/Reports` 를 거절해도 해가 없고, 설정을 읽는 git 실행이 늘지 않아요 | `core.ignorecase` 를 따르기 |
| D-10 | 기존 실행 횟수 테스트의 1→2, 5→6 | 담긴 것을 읽는 질의가 하나 필요해요. 늘어난 만큼만 바꾸고 단정은 그대로 정확한 수예요 | 상태 폴더가 있을 때만 질의 |

## Result

구현해 브랜치 `spec/reports-staged-guard-20261126`(기준 `c0d094923b`)에 커밋했어요. 가드 뮤턴트는 아래처럼 돌렸어요. 독립 감사와 `check affected` 는 이 글을 쓸 때 아직 돌지 않았고, 영수증은 제출 노트에 적어요.

커밋:

- `9bdd719907`: 가드보다 먼저 쓴 실패하는 테스트
- `8fb04401ce`: 가드
- `bcdbe0d6df`: 잘못 통과하던 두 경우를 닫고, 질의가 저장소가 지정한 프로그램을 실행하지 않게 했어요
- `3c0ee77daa`: `#` 낱말을 경로와 주석 두 가지로 읽어요
- `89cbc27ce0`: `#` 낱말마다 자른 읽기를 더해요
- `542c9daa37`: `--` 뒤의 `#` 도 자르고, 작업 트리 질의를 `status` 로 바꾸고, 테스트 하네스의 환경을 격리했어요

테스트(`tests/hooks_reports_guard_cli.rs`): `a_denied_report_commit_makes_no_commit`, `add_modify_type_change_and_rename_in_are_refused`, `deletions_rename_out_and_other_paths_pass`, `commit_all_and_pathspec_changes_are_judged`, `an_add_on_the_same_line_is_judged`, `dash_c_and_linked_worktrees_read_their_own_index`, `both_folders_match_in_any_case_from_the_root`, `an_unreadable_folder_adds_no_refusal`, `capabilities_name_the_reports_guard`, `the_queries_run_no_program_the_repository_names`, `each_kind_of_work_tree_change_is_judged`, `the_queries_leave_the_index_as_it_is`.

검증(`542c9daa37` 과 바이트가 같은 작업 트리, macOS): 23개 명령이 모두 exit 0 이에요. 새 테스트 파일은 `cargo test` 와 nextest 에서 각각 12개 통과, `hook_dispatch_cli` 는 각각 53개 통과, `hooks_cli` 61, `hook_preflight_bypass_cli` 6, lib `hook_` 68, 저장소 스캔 `path_root_direct_sites` 5·`git_env_scrub` 3·`state_folder_literal_scan` 13·`test_area_layout` 19·`home_isolation_scan` 15·`test_temp_names_scan` 5, `cargo clippy --all-targets -- -D warnings` 통과. AC 의 verify 줄도 이 안에서 적힌 그대로 돌렸어요.

가드 뮤턴트(`d9da798f6d`, 테스트마다 하나, `cargo test --test hooks_reports_guard_cli -- --exact <이름>`): 12개 모두 단언 실패로 `exit 101` 이에요. 원본을 되돌린 것을 `cmp` 로 확인했고 전체 12개를 다시 돌려 통과했어요.

| 테스트 | 지우거나 바꾼 코드 | exit |
| --- | --- | --- |
| `a_denied_report_commit_makes_no_commit` | `hook_engine.rs:727` 거절 이유 고정(`fixed_reason`) 제거 | 101 |
| `add_modify_type_change_and_rename_in_are_refused` | `hook_guards.rs:2589` 셸 구조를 연 읽기 제거 | 101 |
| `deletions_rename_out_and_other_paths_pass` | `hook_guards.rs:2083` `--diff-filter=d` 제거 | 101 |
| `commit_all_and_pathspec_changes_are_judged` | `hook_guards.rs:2354` `#` 에서 자른 읽기 제거 | 101 |
| `an_add_on_the_same_line_is_judged` | `hook_guards.rs:2537` `--exclude-standard` 추가 제거 | 101 |
| `dash_c_and_linked_worktrees_read_their_own_index` | `hook_guards.rs:2601` `-C` 폴더 대신 세션 폴더 | 101 |
| `both_folders_match_in_any_case_from_the_root` | `hook_guards.rs:2379` 대소문자를 구별하는 비교 | 101 |
| `an_unreadable_folder_adds_no_refusal` | `hook_guards.rs:2476` 답 없는 질의를 거절로 | 101 |
| `capabilities_name_the_reports_guard` | `hook_engine.rs:342` `REPORTS_OPEN` 제거 | 101 |
| `the_queries_run_no_program_the_repository_names` | `hook_guards.rs:2106-2107` `core.fsmonitor=false` 제거 | 101 |
| `each_kind_of_work_tree_change_is_judged` | `hook_guards.rs:2496` `UD` 예외 제거 | 101 |
| `the_queries_leave_the_index_as_it_is` | `hook_guards.rs:2105` `--no-optional-locks` 제거 | 101 |

결정(조정 세션이 지시했어요):

1. `#` 낱말은 `--` 뒤에서도 거기서 자른 읽기를 더해요. `sh -c 'git commit -m x -- # note'` 처럼 셸에 넘긴 스크립트에서는 주석이어서, 담긴 보고서가 그대로 커밋돼요. 대가는 추가 거절이에요: 다른 보고서가 담겨 있으면 `git commit -m x -- '#notes.md'` 처럼 이름이 `#` 으로 시작하는 파일만 적은 커밋도 거절해요(`--` 가 없는 따옴표 친 `'#a'` 도 같아요). `git add -A -- '#notes.md'` 처럼 `-A` 가 있는 줄 뒤의 커밋은, 자른 읽기가 작업 트리 전체를 담는 것이 되어 아직 담지 않은 보고서가 있어도 거절해요(경로 앞에서 잘린 `git add --` 는 아무것도 담지 않아요).
2. 훅의 질의는 인덱스를 쓰지 않아요. `git diff` 는 `--no-optional-locks` 로도 시간만 바뀐 추적 파일이 있으면 인덱스를 다시 써요. 먼저 제안된 `diff-files --numstat` 은 시간만 바뀐 바이너리 파일을 나열했고, 대안인 `-c diff.autoRefreshIndex=false diff` 는 시간만 바뀐 파일을 모두 나열해서, `status --porcelain` 을 써요(git 2.54.0, Apple Git-157). `status` 가 내용 변경, 비움, 모드, 바이너리, 형식 변경, `add -N`, 병합 충돌 `UD` 를 잡고 시간만 바뀐 것과 삭제를 통과시키는 것은 `each_kind_of_work_tree_change_is_judged` 가, 앞의 두 방법이 시간만 바뀐 파일을 나열하는 것은 같은 테스트의 대조 단정이 봐요. 인덱스 바이트는 `the_queries_leave_the_index_as_it_is` 가 봐요.

남은 점:

- `hook.<name>.enabled=false` 덮어쓰기는 인덱스를 쓰는 질의가 없어져, 지워도 테스트가 잡지 못할 것으로 봐요(뮤턴트로 확인하지 않았어요). 방어로 남겨요.
- 담긴 것이 없는 `git commit --amend` 는 명세대로 통과해요.
- `the_queries_run_no_program_the_repository_names` 는 설정 기반 훅을 지원하는 git 이 필요해요. 위의 git 한 버전, macOS 에서만 돌렸고 Linux·Windows 와 이전 git 은 돌리지 않았어요.
