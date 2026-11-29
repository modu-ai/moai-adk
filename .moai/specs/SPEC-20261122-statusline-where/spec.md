---
id: SPEC-20261122-statusline-where
title: "The first line of the status line says who the session is and where it stands, and git runs only when something changed"
status: draft
revision: 2
created: 2026-11-22
parent: SPEC-20261122-statusline-flow
---

# 상태줄 1번째 줄: 누구이고 어디에 있나, git 은 바뀔 때만

## Intent

**개정 2 (2026-11-29).** 사용자 지시(리더 대화, 원문): "↑, ↓, +N -> 이게 나오도록 해라". 첫 줄의 통합 브랜치 항목에 upstream 과의 앞섬·뒤처짐 `↑N ↓N` 을, 체크아웃한 브랜치 항목에 변경 파일 수 `+N` 을 다시 보여요. 0 은 쓰지 않고, 폭이 좁으면 이 숫자부터 빠져요. upstream 은 로컬 ref 만 읽고 fetch 도 네트워크도 쓰지 않아요. 아래의 요구 사항과 Layouts 는 개정 2 의 것이에요. 이 개정이 대신하는 다른 SPEC 의 규칙은 D-12 에 적었어요. 개정 1 의 설명은 아래에 그대로 둬요.

부모 SPEC `SPEC-20261122-statusline-flow` 의 줄 역할 중 **1번째 줄**이에요. 사용자가 고른 모양(리더 결정 기록 5935): 모델, 저장소, 작업트리, 브랜치, 통합 브랜치와의 거리, PR. 지금 1번째 줄은 태그·모델·노력·Claude Code 버전·MoAI 버전이고, 저장소·브랜치·PR·작업트리 이름표는 2번째 줄에 있어요. 줄 바꿈의 이유와 조사 표는 부모 SPEC 에 있어요(조사 보고서 `statusline-redesign-2026-11-22.md`).

이 SPEC 이 더 정하는 것은 **비용**이에요. 지금은 그릴 때마다 `git status` 를 돌려서 이 저장소에서 중앙값 70 ms(p90 105 ms), 분리된 HEAD 에서는 git 이 세 번 돌아 중앙값 89 ms(p90 123 ms)예요. 호스트는 갱신을 300 ms 모아서 한 번 부르고 실행 중인 스크립트를 취소하니(공식 문서, 2026-11-21T23:52Z 받음) 한 번의 비용이 곧 화면이 느려지는 정도예요. 사용자 선택에 따라 그릴 때는 읽기만 한다는 옛 규칙을 바꿔서 `$TMPDIR` 에 세션별 캐시를 쓰고, git 은 바뀐 것이 보일 때만 돌려요. 공식 문서도 같은 방식을 권해요("세션 id 로 임시 파일에 캐시").

**고르지 않아서 그대로 두는 것:** 이슈·PR 수 `⬇️ n 🔀 n` 과 그 `gh` 갱신(10분마다, 네트워크). 사용자가 고르지 않았어요(결정 기록 5935). 대신 제품 문서의 "네트워크를 쓰지 않는다"는 문장이 틀리다는 점은 부모 SPEC REQ-12 가 고쳐요.

## Non-goals

- 이슈·PR 수와 `gh` 갱신을 없애거나 바꾸는 것(고르지 않았어요).
- 줄 2·3 의 내용. 그리고 작업트리 이름표 `WT-c<카드>-<이름>`: 카드는 부모 SPEC 의 🎯 로 옮겨 가요.
- 캐시를 다른 세션이나 다른 컴퓨터와 나누는 것.

## Requirements

- REQ-1: The status line shall write its first line as the items model with effort, repository with the issue and pull request counts, integration branch with its tip and its counts against its upstream, checked-out branch with its changed files and pull request in this order · failure: none — an item without its input is left out with its separator and the first line is left out when all are
- REQ-2: The status line shall read the branch name or the short commit of a detached HEAD from the `HEAD` file of the git directory without starting a process · failure: none — an unreadable `HEAD` leaves the checked-out item out, shows no count and starts no process
- REQ-3: The status line shall write the checked-out item as `🌳 <branch> +<n>` where `<n>` is the number of entries of `git status --porcelain` in the session's working tree, an untracked folder being one entry · failure: none — a git that cannot answer leaves `+<n>` out and a detached HEAD has no checked-out item
- REQ-4: The status line shall write the integration item as `🅱️ <name>(🏷️ <tip>) ↑<a> ↓<b>` where `<a>` is the number of commits the local ref `refs/heads/<name>` has and its upstream ref does not and `<b>` the number only the upstream ref has · failure: none — without an upstream ref or when git cannot answer no `↑` or `↓` is written and no error is shown
- REQ-5: The status line shall keep the git facts it shows in a per-session cache file under `$TMPDIR` named by the stdin session id and owned by the user alone · failure: none — an unwritable cache folder means every render asks git and the line is still the same
- REQ-6: While the cache of a session holds the same git directory, work state, `HEAD` content, integration branch commit and upstream commit and an age below ten seconds, the status line shall start no process for git · failure: none — any difference, an older cache or a record without the upstream commit asks git again and rewrites the cache
- REQ-7: The status line shall start at most two git processes in one render, `git status` and then `git rev-list` only when the integration commit and the upstream commit differ, and none for the commits of the refs, the upstream setting or the short commit of a detached HEAD · failure: none — a `rev-list` that cannot answer writes no cache record
- REQ-8: The status line shall show no tag on its first line · failure: none — the lane registry and the stdin session name are not read and a session name changes nothing on the line
- REQ-9: The status line shall write the pull request item as `🔗 #<n> <state>` and as `🔗 !<n> <state>` when the host says the request kind is a merge request · failure: none — a missing pull request leaves the item out
- REQ-10: The status line shall read the model name only from the stdin model and the effort only from the stdin effort and thinking fields · failure: none — a missing model shows the shortened model id and then nothing
- REQ-11: The status line shall write the first line in the widest of the forms of the Layouts section whose width fits the budget of the parent SPEC · failure: none — the narrowest form is written when none fits
- REQ-12: The statusline documentation shall say that the status line starts git and a detached `gh` refresh and writes a cache under `$TMPDIR` · failure: none — the stale sentence "reads only" is found by the doc test
- REQ-13: The status line shall write no `↑`, `↓` or `+` whose number is zero · failure: none — with all three zero the first line has the bytes it has without any count
- REQ-14: The status line shall take as the upstream of the integration branch the ref its `branch.<name>.remote` and `branch.<name>.merge` settings name when that ref exists and else `refs/remotes/origin/<name>` · failure: none — when neither ref exists no `↑` or `↓` is written
- REQ-15: The status line shall take the upstream commit for the counts from the local repository's files and refs, without a fetch and without any network use · failure: none — the counts are as old as the last fetch that something else ran
- REQ-16: While the width budget is smaller than the first line with its counts, the status line shall drop the `↑`, `↓` and `+` counts before any other part of the line · failure: none — the later steps are the ones of the Layouts section

## Acceptance

- AC-1 (REQ-1, REQ-9, REQ-10): the first line of every case — worktree session with a pull request, main checkout, generic project, merge request, missing model — is exactly the string of its golden, plain and with color.
  verify: `cargo test --offline --locked --test statusline_cards line_one_items_`
- AC-2 (REQ-2, REQ-7): with a fake `git` first on `PATH` that counts its starts, a branch, a detached HEAD, a missing `HEAD` and an integration ref that differs from its upstream start at most the two processes of REQ-7 and none for the short commit.
  verify: `cargo test --offline --locked --test statusline_git_env head_file_and_process_count`
- AC-3 (REQ-7, REQ-14): the arguments of both git calls name commits only, the configured upstream is read from the config text with git's rules for case, quotes, comments and repeated keys, and an unsafe name is no upstream.
  verify: `cargo test --offline --locked --lib statusline::state::where_tests`
- AC-4 (REQ-5, REQ-6): a second render within ten seconds with the same `HEAD` starts no `git`, a changed `HEAD` or a changed integration commit or an eleven-second-old cache starts git again, an unwritable folder still renders, the file is mode 0600 in a 0700 folder and named only by the session id.
  verify: `cargo test --offline --locked --test statusline_git_env session_cache_`
- AC-5 (REQ-8): a session name of `leader`, `agent-3` or anything else changes no byte of line 1 and no lane registry file is opened.
  verify: `cargo test --offline --locked --test statusline_tag_order the_session_name_changes_nothing`
- AC-6 (REQ-11): each form of line 1 is exactly the string written in the Layouts section and changes at its boundary.
  verify: `cargo test --offline --locked --lib statusline::render::line_one_form_tests`
- AC-7 (REQ-12): the document test finds the sentences about git, `gh` and the cache and not the stale ones.
  verify: `cargo test --offline --locked --test statusline_numbers_only the_statusline_doc_describes_the_cache`
- AC-8 (REQ-3, REQ-4, REQ-13): with a real repository and the real binary, ahead only, behind only, both and changed files only show exactly those counts, all zero is the line without any count, no upstream shows no count and no error, and a detached HEAD keeps `↑ ↓` without `+N`.
  verify: `cargo test --offline --locked --test statusline_counts`
- AC-9 (REQ-14, REQ-15): the configured upstream comes before `origin`, a configured upstream without a ref falls back to `origin`, a name that leaves the ref folders is refused, a packed ref and a large config file are read, and the counts need no remote at all.
  verify: `cargo test --offline --locked --test statusline_counts upstream`
- AC-10 (REQ-16): the counted form is the widest, one column less gives exactly L0 and no narrower form carries `↑`, `↓` or `+`.
  verify: `cargo test --offline --locked --lib statusline::render::line_one_form_tests::the_counts_are_dropped_before_anything_else`
- AC-11 (REQ-15): a render with a spent budget starts no git, so the counts never run outside the render deadline.
  verify: `cargo test --offline --locked --test statusline_git_env head_file_and_process_count_a_spent_budget_starts_no_git`

### Layouts

Widths as `unicode-width` counts them; the strings and widths are the ones `statusline::render::line_one_form_tests` pins. `v2026.11.0` is a fixture integration branch name; no name is shortened.

| form | text | cols |
|---|---|---|
| C widest, with counts | `🧠 Sonnet 5.5 high·t \| 📡 modu-ai/moai-adk, ⬇️ 1 🔀 0 \| 🅱️ v2026.11.0(🏷️ b3ba2b3) ↑3 ↓1 \| 🌳 spec/ready-mutant-line-20261123 +2 \| 🔗 #1234 pending` | 146 |
| L0 no git counts | `🧠 Sonnet 5.5 high·t \| 📡 modu-ai/moai-adk, ⬇️ 1 🔀 0 \| 🅱️ v2026.11.0(🏷️ b3ba2b3) \| 🌳 spec/ready-mutant-line-20261123 \| 🔗 #1234 pending` | 137 |
| L1 no issue and PR counts | `🧠 Sonnet 5.5 high·t \| 📡 modu-ai/moai-adk \| 🅱️ v2026.11.0(🏷️ b3ba2b3) \| 🌳 spec/ready-mutant-line-20261123 \| 🔗 #1234 pending` | 126 |
| L2 short | `🧠 Sonnet high \| 📡 moai-adk \| 🅱️ v2026.11.0(🏷️ b3ba2b3) \| 🌳 spec/ready-mutant-line-20261123 \| 🔗 #1234` | 104 |
| L3 no effort, no repository | `🧠 Sonnet \| 🅱️ v2026.11.0(🏷️ b3ba2b3) \| 🌳 spec/ready-mutant-line-20261123 \| 🔗 #1234` | 85 |
| L4 narrowest | `🧠 Sonnet \| 🅱️ v2026.11.0 \| 🌳 spec/ready-mutant-line-20261123` | 62 |
| detached HEAD | `🧠 Sonnet 5.5 high·t \| 📡 modu-ai/moai-adk, ⬇️ 1 🔀 0 \| 🅱️ v2026.11.0(🏷️ b3ba2b3)` | 81 |
| integration ref missing | `🧠 Sonnet 5.5 high·t \| 📡 modu-ai/moai-adk, ⬇️ 1 🔀 0 \| 🅱️ v2026.11.0(🏷️ n/a) \| 🌳 spec/ready-mutant-line-20261123` | 114 |
| no integration branch known | `🧠 Sonnet 5.5 high·t \| 📡 modu-ai/moai-adk, ⬇️ 1 🔀 0 \| 🌳 main` | 63 |

A count is written only when it is above zero, so with `↑3` alone the integration item ends in `↑3`. The forms drop in the order git counts (`↑ ↓ +`), issue and pull request counts, repository owner with model version, thinking mark and request state, effort and repository, integration tip and request. A detached HEAD keeps `↑ ↓` behind the tip in the widest form and has no `🌳` item.

## Scope

- write: `.moai/specs/SPEC-20261122-statusline-where/**` (this slice); the code slice writes `src/statusline/{state,render,counts}.rs`, `tests/statusline_*.rs`, the goldens and the statusline section of the product document. Revision 2 writes the same set and `src/statusline/segments.rs`.
- forbidden: any `git` command that writes, a fetch or other network call for the counts, a cache outside `$TMPDIR`, the lane registry.

## Plan

One landing after the flow line of the parent SPEC: (1) red tests for the file read of `HEAD` and the process counts; (2) the cache with its key and age rule behind a small struct so the key and the folder are one place; (3) the new items and forms; (4) goldens and the document sentences. The detached `gh` refresh is not touched.

## Risks

1. **The cache key misses a dirty edit.** A change to a tracked file that does not touch `HEAD`, the index or the refs of the key is not seen until the cache is ten seconds old; the host's `refreshInterval` of 30 seconds and every assistant message re-run the command, so `+N` is at most ten seconds late. That is the price of "git only when something changed"; the age is one constant.
2. **`$TMPDIR` may be empty or shared.** On macOS it is per user; where it is unset the cache goes under `/tmp` in a folder made `0700` and the render refuses a folder that another user owns. A refused or unwritable folder falls back to asking git, never to failing.
3. **The integration branch name.** It is the one the project profile names and else the remote's default branch; a repository with neither shows no `🅱️` item and no `↑ ↓`. How the profile names it is read in the code slice and noted in its Result.
4. **Sessions multiply files.** One small file per session id in `$TMPDIR`; files older than a day are removed by the render that writes a new one, at most ten per render.
5. **The upstream ref is as old as the last fetch.** The counts are exact for the local refs and say nothing about what the remote holds now.
6. **The config file is read, not asked.** An upstream set in an included file or in `config.worktree`, or a remote whose fetch refspec maps branches elsewhere, is not followed; the line then falls back to `origin/<name>` or shows no `↑ ↓`.

## Decisions

| Id | Decision | Basis | Undo |
|---|---|---|---|
| D-1 | cache age ten seconds, keyed by the `HEAD` file content and the integration branch commit | the host re-runs the line on each assistant message and every 30 seconds idle; `git status` costs 70–145 ms | one constant |
| D-2 | `HEAD` is read from the file, not from `git symbolic-ref`; the short commit is the first seven characters | a detached HEAD cost three git processes today (89 ms median) | go back to asking git |
| D-3 | the issue and pull request counts and their `gh` refresh stay on the repository item | the user did not pick their removal (note 5935) | a later pick |
| D-4 | the `🌳` item shows the host's worktree name only; the card number moves to `🎯` of the parent SPEC | the parent SPEC's D-2 of revision 1 (the label repeated the card) | restore the label |
| D-5 | no tag; no lane registry; no session-name shapes | the redesign removes the resident leader and agent names (note 5934) | none planned |
| D-6 | (개정 2) 첫 줄에 `↑N ↓N` 과 `+N` 을 다시 보여요. 0 은 쓰지 않아요 | 사용자 지시 2026-11-29 | 숫자 쓰기를 걷어요 |
| D-7 | (개정 2) upstream 은 설정된 것(`branch.<통합>.remote`·`merge`)을 먼저 쓰고, 없을 때만 `refs/remotes/origin/<통합>` 으로 대신해요. 설정된 upstream 의 ref 가 없을 때도 `origin/<통합>` 을 봐요. 그 ref 도 없으면 숫자를 쓰지 않아요 | 리더 결정 2026-11-29("설정된 upstream이 있으면 그걸 먼저 쓰고, 없을 때만 …"), ref 가 없는 경우의 해석은 리더가 확인 | 순서를 바꿔요 |
| D-8 | (개정 2) 설정은 공통 git 폴더의 `config` 파일을 직접 읽어요(프로세스 없음, 8 MiB 까지). `include` 와 `config.worktree` 는 따라가지 않고, 원격의 가지는 `refs/remotes/<remote>/<가지>` 로 보며, `remote` 는 마지막 값·`merge` 는 첫 값을 쓰고, `remote = .` 는 로컬 가지예요. git 에는 커밋 해시만 넘겨요 | 렌더당 프로세스를 늘리지 않기 위해서예요. 한계는 리더가 받아들였어요(Risk 6) | `git for-each-ref` 한 번으로 바꿔요 |
| D-9 | (개정 2) `+N` 은 `git status --porcelain` 의 항목 수예요(추적하지 않는 폴더는 하나). 상태별로 나누지 않아요 | 기준 1 의 "changed files of the session's worktree" | 세는 법을 바꿔요 |
| D-10 | (개정 2) 좁은 폭에서는 git 숫자만 빠지는 단계가 맨 먼저예요 | 사용자 지시: "좁은 모양에서는 숫자부터 빠져요." | 단계를 합쳐요 |
| D-11 | (개정 2) detached `HEAD` 는 통합 항목의 `↑ ↓` 만 보이고 `+N` 은 없어요. 읽을 수 없는 `HEAD` 는 숫자도 프로세스도 없어요. 두 커밋이 같으면 `rev-list` 를 부르지 않고, `rev-list` 가 답하지 못하면 캐시를 쓰지 않아요 | 항목이 없는 곳에는 숫자를 붙일 곳이 없고, 틀린 값을 캐시에 남기지 않아요 | 해당 분기를 바꿔요 |
| D-12 | (개정 2) 이 개정이 대신하는 규칙: `SPEC-20261123-statusline-order-bars` 의 REQ-11(첫 줄에 `↑ ↓ +` 없음)과 그 AC-14, REQ-12 의 폭 단계(맨 앞에 git 숫자 단계가 더해져요). `SPEC-20261123-statusline-integration-distance` 의 REQ-1·REQ-3(레인 가지와 통합 브랜치의 거리, `status --branch` 머리 숫자)과 REQ-6 의 둘째 프로세스 조건. 두 SPEC 파일은 고치지 않아요. AC-14 의 테스트는 `the_lane_shows_its_changed_files_and_no_distance_to_the_integration_branch` 로 이름이 바뀌었어요. `🧭` 거리 항목은 돌아오지 않아요 | 사용자 지시가 더 새 것이에요 | 그 SPEC 들의 규칙으로 되돌려요 |

## Result

**개정 2 (2026-11-29).** 실패하는 테스트를 먼저 커밋하고(`5e786da486`), 구현을 `7acb2cdc40` 에 넣었어요. 아래 verify 명령은 구현 커밋의 코드에서 적힌 그대로 돌렸어요(heavy slot 안에서).

- AC-1: met — `line_one_items_` 7 통과.
- AC-2: met — `head_file_and_process_count` 7 통과.
- AC-3: met — `statusline::state::where_tests` 17 통과.
- AC-4: met — `session_cache_` 15 통과.
- AC-5: met — `the_session_name_changes_nothing` 2 통과.
- AC-6: met — `line_one_form_tests` 14 통과.
- AC-7: met — `the_statusline_doc_describes_the_cache` 1 통과.
- AC-8: met — `statusline_counts` 17 통과.
- AC-9: met — `statusline_counts upstream` 11 통과.
- AC-10: met — `the_counts_are_dropped_before_anything_else` 1 통과.
- AC-11: met — `head_file_and_process_count_a_spent_budget_starts_no_git` 1 통과.

골든 `b02-git-dirty-ahead`, `b08-forge-zero-counts`, `b09-forge-counts-hidden-fields-enabled`, `b10-forge-suppressed` 를 다시 기록했어요. 바뀐 것은 `+N` 과, 기록 시점의 개발 버전 문자열(`4.2648.0` → `4.2648.0-dev`)이에요. 돌리지 않은 것: 실제 터미널의 폭 확인, 이 저장소에서의 렌더 시간 측정.

개정 1: SPEC 만이에요. 돌린 것: 줄 1 모양 너비 측정(`unicode-width` 프로브, 2026-11-22). 돌리지 않은 것: 실제 git 저장소에서의 캐시 적중 측정, 시험들.

코드 조각(부모 SPEC Plan 3단계, 2026-11-22): 빨간 시험을 먼저 커밋하고 코드·옛 시험·골든·문서 문장을 다음 커밋에 넣었어요. 정한 것과 그 근거:

- git 프로세스 하나(REQ-7, 2026-11-23 정정): 아래의 "한 번" 과 `-c` 덮어쓰기는 `SPEC-20261123-statusline-integration-distance` 가 바꿨어요. `-c` 가 이미 있는 `branch.<가지>.merge` 값을 지우지 못해서 upstream 이 있는 가지의 숫자가 틀렸기 때문에, 통합 브랜치와 거리를 재는 레인 가지는 `status` 와 `rev-list` 두 프로세스를 불러요(REQ-7 은 그에 맞춰 "둘" 로 고쳤어요). 통합 가지 자신·통합 가지를 모름·분리된 `HEAD` 는 한 프로세스 이하, 캐시가 신선하면 0 이에요. 다음은 그 전의 결정이에요: 레인 가지에서는 `git --no-optional-locks -c branch.<가지>.remote=. -c branch.<가지>.merge=refs/heads/<통합> status --porcelain --branch` 한 번으로 통합 가지와의 거리와 더러움 표시를 함께 읽어요(git 2.54 로 확인: `## lane/x...next [ahead 2, behind 1]`). 통합 가지 자신에서는 덮어쓰지 않아서 `↑n` 이 아직 밀지 않은 착지 수예요. 통합 가지를 모르면 원래 upstream 숫자를 가지 항목에 보여요. 그래서 `🌳`/`🅱️` 항목의 `↑` 와 `🧭` 의 `↑` 는 레인 가지에서 같은 수예요(Layouts 의 `↑3` 두 번).
- 통합 가지 이름(Risk 3): 프로젝트 프로필(`profile::read_rel` 이 배치에 따라 고르는 `project.yaml` 의 `work_flow.integration_branch`, 안전한 이름만), 없으면 공통 git 폴더의 `refs/remotes/origin/HEAD` 파일, 둘 다 없으면 `🧭` 없음. 그 커밋은 `refs/heads/<이름>` 또는 `packed-refs` 파일에서 읽어요(프로세스 없음).
- 캐시 열쇠(D-1 보탬): `HEAD` 내용과 통합 커밋에 **git 폴더(HEAD 를 가진 작업트리별 폴더)** 를 더했어요. 없으면 같은 세션 id 로 다른 저장소를 10초 안에 그릴 때 앞 저장소의 숫자를 보여요(빨간 시험 `session_cache_another_folder_with_the_same_head_starts_one_git` 으로 먼저 확인).
- `pr.kind`: 공식 문서 `statusline.md`(1170줄 전체, 2026-11-22T08:29:32Z 받음) — "`pr.kind` | `mr` when `pr` describes a GitLab merge request. Absent for GitHub pull requests". 값 `mr` 만 `!` 로 써요.
- 버전 두 개(`🤖`, `🗿`)는 줄 1 에서 빠져 줄 3(사용량 줄) 끝으로 옮겼어요. 지금 글자 모양 그대로이고, 줄 3 의 모양은 `limits` 단계가 바꿔요.
- 태그·레인 등록부·`session_name` 읽기와 `WT-c<카드>-<이름>` 이름표(D-4)를 상태줄 코드에서 걷었어요. 이로써 `SPEC-20261119-statusline-worktree-label` 의 이름표 요구는 이 SPEC 이 대신해요(부모 SPEC 의 Supersedes 표에는 아직 없어요).
- 시험 격리: 바이너리를 돌리는 상태줄 시험과 골든 도구(`tools/statusline_golden.py`)는 실행마다 자기 임시 `TMPDIR` 을 줘요. 세션 id 가 없는 다른 시험 파일은 캐시를 쓸 수 없어서 그대로 뒀어요.

남은 것: 실제 터미널에서 `COLUMNS` 와 아이콘 너비를 재는 일(부모 Plan "3단계 전" 항목)은 하지 않았어요. 실제 저장소의 캐시 적중 측정도 하지 않았어요. 상태줄 문서의 레이아웃 예시와 줄 3 설명은 문서 단계(부모 Plan 5)의 몫이에요.
