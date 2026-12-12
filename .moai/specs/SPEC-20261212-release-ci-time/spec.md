---
id: SPEC-20261212-release-ci-time
title: "release CI runs its tests in partitions, starts the builds early and skips the Rust checks for a docs-only release"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자가 리더 채팅의 승인 질문에서 '승인 (Recommended)'을 골랐어요(2026-12-12 16:56 KST; USER-DECISION 노트 14770, 결정 로그 264행), Q1·Q2 기본값", digest: "sha256:a85b526cd7cc727873bb2d8c1cfc9369fd84c7674dbac47879cfc980a2ea2248"}
---

# release CI runs its tests in partitions, starts the builds early and skips the Rust checks for a docs-only release

## Intent

릴리스 CI 한 번이 77~87분 걸려요(run 48932586852, 48923042502, 48941360228). 가장 긴 줄은 macOS check 한 잡(65~77분)이고, 빌드는 세 check가 모두 끝난 뒤에야 시작해서 4~8분이 더 붙어요. 2026-12-12 최신 측정(run 48941360228)의 잡 안 단계별 시간은 다음과 같아요.

| target | 컴파일 | nextest | clippy | 잡 합계 |
| --- | --- | --- | --- | --- |
| linux-x86_64 | 5분 35초 | 21.4분(13,003개) | 3분 20초 | 약 31분 |
| windows-x86_64 | 5분 30초 | 21.5분(6,669개) | 1분 58초 | 약 30분 |
| macos-arm64 | 8분 26초 | 52.1분(13,044개) | 3분 30초 | 약 65분 |

시간을 쓰는 곳은 한 러너에서 순서대로 도는 nextest예요. 이 SPEC은 같은 검사 전부를 지키면서 (A) target마다 nextest를 `slice:k/N` 버킷으로 나눠 러너 여럿에서 동시에 돌리고, (B) 빌드를 plan 바로 뒤에 시작하며, (D) 이전 릴리스 태그부터 문서만 바뀐 릴리스는 Rust check를 건너뛰고, (F) clippy는 Linux에서 한 번만 돌려요(사용자 결정 263, 2026-12-12). 예상 시간은 macOS 약 30분, Linux·Windows 약 18분, 릴리스 전체 약 32분이에요(모두 예상이고 실제 run에서 측정해 Result에 적어요).

## Docs

릴리스를 미는 사람이 보는 것은 같아요: `release/v{head}.{yearweek}.{n}`을 push하면 한 run이 `ci`를 보고해요. 달라지는 것은 run의 잡 목록(check가 target마다 버킷 여러 개로 나뉘고, Linux에 `rest`, 문서만 바뀐 릴리스에 `docs-site`가 생겨요)과 걸리는 시간이에요. `release.yml`과 `candidate-target.yml`의 머리 주석이 새 잡 목록과 규칙을 적어요. 사용자 문서는 바뀌지 않아요: `none:` 릴리스 절차와 `ci` 이름은 그대로예요.

## Non-goals

- 게이트를 약하게 하지 않아요: 실패를 PASS로 읽는 길, 테스트 0개 통과, 판정이 실패했을 때 검사를 생략하는 길은 만들지 않아요. 판정이 실패하면 전체 세트예요.
- 패치 릴리스에서 바뀐 범위만 검사하는 일(결정 263의 C)은 이 SPEC에 넣지 않아요. 이유와 되돌리는 길은 D-8과 Interview Q1에 있어요.
- 컴파일 결과 캐시(결정 263의 F 가운데 캐시)는 넣지 않아요: 이유는 D-7이에요.
- 랜딩 게이트(`land-gate.yml`)와 lane의 카드 체크(`candidate.yml`), `candidate-os.yml`의 동작은 바뀌지 않아요. `candidate-target.yml`을 호출하는 `land-gate.yml`은 새 입력을 주지 않으므로 지금과 같은 전체 세트를 받아요(`check` 잡이 레그 하나(`all`)로 돌고, 그 뒤 `tally` 잡이 그 레그의 출력을 같은 이름으로 넘겨요).
- 브랜치 보호, ruleset, 필수 상태 이름 `ci`, 릴리스 브랜치 형식, 태그·릴리스 만들기·게시(사람의 일)는 바뀌지 않아요.
- Windows·macOS runner 종류, nextest 버전 고정(0.9.151)과 checksum은 바뀌지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a release run checks a target, the check shall split that target's nextest run into N buckets `slice:k/N` (k from 1 to N), each bucket on its own runner, with N set per target by `release.yml` (macos-arm64 3, linux-x86_64 2, windows-x86_64 2). · failure: none — a bucket that fails or does not start fails the target check through REQ-8 and REQ-9
- REQ-2: When a bucket's nextest run ends, the bucket job shall pass only if tests_run is a positive whole number and tests_passed equals tests_run. · failure: none — a missing, zero or non-numeric count fails the job, as the single job does today
- REQ-3: The first bucket of a target shall run the doctests of that target.
- REQ-4: A bucket other than the first of a target shall not run the doctests.
- REQ-5: The last bucket of a target shall run the smoke harness (the `install` and `update` areas) of that target.
- REQ-6: A bucket other than the last of a target shall not run the smoke harness.
- REQ-7: When a bucket job ends, it shall keep its record (the three counts run, passed and skipped from the nextest `Summary [` line) as a workflow artifact named after its target and bucket, kept for one day. · failure: none — a missing record fails the tally through REQ-9
- REQ-8: When every bucket job of a target has ended, a tally job shall pass only if it read exactly N records, every record's run plus skipped is one total, every record's passed equals its run with run positive, and the sum of run is not above that total.
- REQ-9 (REQ-8): IF a record is missing, unreadable, from a bucket that is not one of the N, or breaks a check of REQ-8, THEN the tally shall fail and name the bucket and the count that broke.
- REQ-10: The check workflow shall return the outputs `tests_run`, `tests_passed` and `tests_skipped` as sums over the buckets (skipped is the total minus the sum of run), under the names it returns today. · failure: none — the outputs are read from the tally, and a failed tally returns none
- REQ-11: When the caller gives no `legs` input (the land gate and every other caller), the check workflow shall run the one job it runs today, with the same steps and the same outputs. · failure: none — the default leg is the unchanged job
- REQ-12: The linux-x86_64 check shall run clippy, the rustfmt checks and `git diff --check` once, in a `rest` job beside its buckets. · failure: none — a failed `rest` job fails the target check through the aggregate
- REQ-13: The macos-arm64 and windows-x86_64 checks shall not run clippy, the rustfmt checks or `git diff --check`.
- REQ-14: When the plan succeeds, the `build` jobs shall start without waiting for the check jobs. · failure: none — the aggregate `ci` fails when any check fails, whatever the builds did
- REQ-15: The aggregate `ci` shall wait for the plan, the three checks, the builds, the v3 checksums and the docs-site job, and succeed only when every job's result is the one the plan's mode expects: in mode `full` the checks, builds and checksums succeeded and `docs-site` was skipped, in mode `docs` the builds, checksums and `docs-site` succeeded and the three checks were skipped; a `skipped` result never stands for a required `success`.
- REQ-16: The plan shall set the mode `docs` only when it found a previous release tag (`moai-adk-v{head}.{yearweek}.{serial}`) that is a proper ancestor of the pushed commit, the path list of the changes from that tag's commit to the pushed commit is not empty, and every path in it is under `docs-site/` or `docs/` or is a root file whose name begins with `README`.
- REQ-17 (REQ-16): IF a tag cannot be listed, a tag of the family has another shape, no tag is an ancestor, the path list cannot be read or is empty, a path is outside the list, or the plan fails in any other step of the decision, THEN the plan shall set the mode `full` and name the reason in its log.
- REQ-18: When the mode is `docs`, the `docs-site` job shall run `npm ci` and `npm run build` in `docs-site/` under Node 24 and succeed only when both exit 0. · failure: none — a failing command fails the job and so `ci`
- REQ-19: When the mode is `docs`, the three check jobs shall not run. · failure: none — a check that ran in mode `docs` fails `ci` through REQ-15
- REQ-20: When the mode is `full`, the `docs-site` job shall not run. · failure: none — a `docs-site` that ran in mode `full` fails `ci` through REQ-15
- REQ-21: The script `tools/local_check.sh` shall accept `MOAI_LOCAL_CHECK_PARTITION=slice:k/N` only with `LOCAL_CHECK_LEG=nextest` in CI, pass it to nextest as `--partition`, run the doctest step only for k=1, and exit 2 before any step for a malformed value, k above N, or a use outside the nextest leg in CI. · failure: none — exit 2 before any step is the refusal
- REQ-22: The release run shall keep the workflow rules the other workflows keep: `permissions: contents: read` at the top and on every job (the aggregate `{}`), no secret, no tag, release or push, no `concurrency`, no `${{ }}` inside a `run:` script, and every `uses` pinned to a full commit SHA.
- REQ-23: The check workflow shall upload only the per-bucket record of REQ-7 and no binary, archive or log.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4, REQ-5, REQ-6, REQ-12, REQ-13, REQ-14): the pin test reads `release.yml` and `candidate-target.yml` and holds the legs per target (3, 2 and 2 buckets named `p<k>of<N>`, one `rest` on linux only), the doctests only on bucket 1, the smoke harness only on the last bucket and `build` needing only `plan` · verify: `cargo test --locked --offline --test card release_ci_time_legs`
- AC-2 (REQ-2, REQ-7, REQ-8, REQ-9, REQ-10): the tally script extracted from the workflow, run on fixture records, passes a complete set and returns the sums, and fails with the bucket named for a missing record, a differing total, a run that is not a passed count, a zero run, a record of an unexpected bucket and a bucket count that is not N · verify: `cargo test --locked --offline --test card release_ci_time_tally`
- AC-3 (REQ-11): a call of `candidate-target.yml` without `legs` has the one leg `all` and the steps and outputs of the file before this change, and `land-gate.yml` passes no new input · verify: `cargo test --locked --offline --test card release_ci_time_default_leg` and `cargo test --locked --offline --test workflow_ci_steps`
- AC-4 (REQ-21): a dry run of `tools/local_check.sh` with a partition prints `--partition slice:2/3` in the test step, no doctest step for k=2, and exits 2 for `slice:0/3`, `slice:4/3`, `count:1/3`, `slice:1/3` without the leg, and `slice:1/3` outside CI · verify: `cargo test --locked --offline --test repo_local_check local_check_partition`
- AC-5 (REQ-15): the aggregate script, run table by table over the mode and the results, succeeds for exactly the two expected rows and fails, naming every job that is wrong, for every other row (a skipped check in mode `full`, a succeeded `docs-site` in mode `full`, a succeeded check in mode `docs`, and the old failure cases) · verify: `cargo test --locked --offline --test card release_ci_v4`
- AC-6 (REQ-16, REQ-17): the plan's mode step, run in throwaway git repositories with tags, answers `docs` for a docs-site only change, a docs only change and a root README change since a tag that is an ancestor, and `full` for no tag, a tag that is not an ancestor, one path outside the list (a `src/` file next to a docs file), an empty change, a tag of another shape and an unreadable repository · verify: `cargo test --locked --offline --test card release_ci_time_plan_mode`
- AC-7 (REQ-18, REQ-19, REQ-20, REQ-22, REQ-23): the workflow rules hold for every changed workflow file, `docs-site` runs only in mode `docs` with the pinned Node action, the checks run only in mode `full`, and the only artifact the check workflow uploads is the record · verify: `cargo test --locked --offline --test card github_workflow_rules` and `cargo test --locked --offline --test card release_branch_version`
- AC-8 (REQ-1, REQ-14): one real release run of the landed workflow ends green and its job times are quoted in the Result; the longest check job is below 40 minutes · verify: manual: after the landing, the person's first `release/v…` push; the leader reads `gh run view <run> --json jobs` and records each job's minutes in the Result

## Scope

- write: `.github/workflows/release.yml`, `.github/workflows/candidate-target.yml`, `tools/local_check.sh`, `tests/repo_local_check.rs`, `tests/card/release_ci_v4.rs` (the new `release_ci_time_*` tests join this file, which the scan table already lists), `tests/card/release_branch_version.rs`, `tests/card/github_workflow_rules.rs`, `tests/workflow_ci_steps.rs`, `tests/card/release_suite.rs` and `tests/install_archive_cli.rs` (their two older release workflow pins follow the new job graph), `.moai/specs/SPEC-20261212-release-ci-time/`
- read-only: `.github/workflows/land-gate.yml`, `.github/workflows/candidate.yml`, `.github/workflows/candidate-os.yml`, `docs-site/package.json`, `Cargo.toml`, `rust-toolchain.toml`
- forbidden: branch protection and rulesets, the `ci` job name, the release branch and tag rules, any step that publishes, tags or reads a secret, `CLAUDE.md`, `src/`

## Plan

1. Write the tests of AC-1 to AC-7 first and see them fail (RED): the pin test over the legs, the tally and plan-mode scripts run from fixtures, the aggregate table, the dry runs of `local_check.sh`.
2. `tools/local_check.sh`: add `MOAI_LOCAL_CHECK_PARTITION` (REQ-17) and its dry-run output.
3. `candidate-target.yml`: add the optional inputs (`legs`, default `["all"]`), turn `check` into a matrix over the legs, add the record artifact and the `tally` job with the unchanged output names; keep the default call identical to today's single job.
4. `release.yml`: set the legs per target, let `build` need `plan` only, add the mode step to `plan`, `if` on the checks, the `docs-site` job (a new pinned Node action) and the new aggregate table.
5. Update the pin tests that name the old job graph (`release_ci_v4.rs`, `release_branch_version.rs`, `github_workflow_rules.rs`, `workflow_ci_steps.rs`) so they pin the new graph and weaken no rule.
6. Run `check affected --card`; run the bucket legs once on GitHub in a throwaway probe on a `candidate/**` branch (not part of the head) to read real bucket times before the READY, and quote them as measured and not as the release run.

## Risks

- 모든 시간 예상은 계산이에요(컴파일 + 52.1분/3 등). 컴파일은 버킷마다 다시 하고, nextest의 `slice`는 테스트 수를 고르게 나눌 뿐 시간을 고르게 나누지 않아요. 가장 느린 버킷이 긴 줄을 정해요. 실제 run에서 측정해 Result에 적어요(AC-8).
- macOS 동시 실행 한도는 문서상 Free·Pro·Team에서 5개예요(Actions limits 페이지, 2026-12-12 읽음). 공개 저장소에 다른 한도가 있는지와 한도를 넘으면 대기인지 취소인지는 문서에 없어요(미확인). 그래서 macOS는 버킷 3개와 빌드 1개, 합쳐 4개로 한도 아래에 둬요. 다른 macOS run(`candidate-os.yml`의 둘)이 겹치면 5개를 넘을 수 있어요.
- `slice`가 버킷을 겹치지 않고 빠짐없이 나누는 것은 nextest의 문서된 동작에 기대요(전체 테스트를 나열한 뒤 라운드로빈). 합산 검사는 모든 버킷이 돌았고 같은 목록 크기를 봤다는 것을 증명하지, nextest 자체의 분할이 옳다는 것을 증명하지는 않아요. 빈 버킷의 동작은 문서에 없어요(미확인): 0.9.151의 `--no-tests` 기본은 `fail`이라 빈 버킷은 시끄럽게 실패해요.
- 빌드가 check보다 먼저 시작하므로, check가 실패한 run에도 빌드 산출물(워크플로 artifact, 7일)이 남아요. 게시하는 사람은 `ci`가 성공한 run의 것만 받아야 해요(머리 주석과 이 위험에 적어요).
- clippy를 Linux에서만 돌리면 `cfg(windows)`·`cfg(target_os = "macos")` 코드의 lint는 Linux 컴파일에 들어가지 않아요. 측정된 clippy는 Windows 1분 58초, macOS 3분 30초인데 별도 잡으로 병렬로 돌리면 전체 시간을 늘리지 않아요. 결정 263은 Linux만이라서 그대로 따르고, 사용자가 원하면 Windows용 clippy 잡을 하나 더하는 것이 되돌리는 길이에요(D-6).
- fmt·`git diff --check`도 Linux `rest`에서만 돌아요. 이 둘은 소스 글자만 읽어서 OS마다 결과가 같지만, Windows의 줄 끝 처리가 달라지면 놓쳐요.
- 문서 전용 모드는 이전 태그가 초록 `ci`를 받은 커밋이라는 가정에 기대요(태그를 만드는 사람의 단계). 태그가 다른 커밋을 가리키면 그 가정이 깨져요. 이 가정을 CI가 확인하지는 못해요.
- `docs-site` 잡은 새 고정 액션(`actions/setup-node` v7.2.0, 커밋 `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce`, 2026-12-12에 읽음)을 써요. 전체 모드 릴리스는 docs-site 빌드를 하지 않아요(지금과 같아요).

## Interview

- Q1: 결정 263의 C(패치 릴리스는 이전 태그부터 바뀐 범위만 검사)를 이 SPEC에 넣을까요? → A: 기본값은 넣지 않아요(D-8). 근거: 2026-12-12 `moai check affected --list HEAD~20..HEAD`가 테스트 바이너리 606개 가운데 507개를 골랐어요(변경 55개 파일). `src/`가 바뀐 범위는 거의 전체 세트가 되고, `--card` 세트는 의존성·빌드 설정·권한·리뷰 바닥 경로(audit-floor)를 "랜딩의 넓은 검사가 덮는다"며 미루는데 릴리스에는 그 넓은 검사가 없어요. A와 B 뒤의 릴리스가 약 32분이라 C가 줄일 수 있는 시간도 크지 않아요. 사용자가 C를 원하면 이 SPEC의 개정으로 추가해요.
- Q2: clippy를 어디서 돌릴까요? → A: 결정 263대로 Linux 한 번이에요(D-6). Windows 한 잡을 병렬로 더하는 선택은 시간이 늘지 않지만, 결정 263을 바꾸는 일이라 사용자의 선택이에요.
- Q3: 이 개편을 v4 배포를 기다리지 않고 지금 구현할까요? → A: 사용자 결정 246(2026-12-12): 지금 구현·랜딩해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Tests are split with `--partition slice:k/N`, not `count:` | nextest docs at 0.9.151: `count` is per binary and deprecated, `slice` lists all tests and deals them round-robin (read 2026-12-12) | change the word in the legs and `local_check.sh` |
| D-2 | N per target is macos-arm64 3, linux-x86_64 2, windows-x86_64 2, one number each in `release.yml` | measured per-step times and the macOS limit of 5 concurrent jobs (4 used) | change the number and the leg names together; a pin test holds that they agree |
| D-3 | Per-bucket counts travel as a one-day artifact read by a tally job | GitHub: matrix legs of one output name overwrite each other (workflow syntax, read 2026-12-12) | none needed beyond reverting the workflow |
| D-4 | The reusable check workflow keeps its output names and a default of one `all` leg | the land gate calls it without the new inputs | none |
| D-5 | `build` needs only `plan`; `ci` decides by the mode's expected results and treats `skipped` as success only where the mode expects it | decision 263 B; GitHub: a skipped dependency skips its dependents unless the job uses a status function (needs docs, read 2026-12-12) | restore `needs` of the checks on `build` |
| D-6 | clippy, rustfmt checks and `git diff --check` run once, on Linux | decision 263 F | add the leg `rest` to another target in `release.yml` |
| D-7 | No compile cache | a cache saved by a run on a `release/**` branch is read only by runs of that branch or of the default branch, and a release branch is used once; only a `push` run on the default branch can seed one for the next release (GitHub dependency-caching docs and rust-cache README, read 2026-12-12); a seeding workflow on `main` is a decision about running Actions outside a release | add a seeding workflow with the user's pick |
| D-8 | The range check for patch releases (decision 263 C) is not in this SPEC | see Interview Q1 | revise this SPEC with the user's pick |
| D-9 | `docs` mode needs a previous release tag that is an ancestor and a non-empty list of paths all in `docs-site/`, `docs/` or a root `README*`; any doubt is `full` | decision 263 D and the fail-closed rule | set the mode step to always answer `full` |
| D-10 | The smoke harness runs in the last bucket of each target, not in a leg of its own | keeps the macOS job count at 4 | add a `smoke` leg |

## Result

구현 완료(커밋 `ebd902e2c1`, 이어서 테스트 수정 4개; 카드 체크 head `4dbcb07337`). 릴리스 run이 target마다 nextest를 버킷으로 나눠 동시에 돌리고, 빌드가 plan만 기다리고, 문서만 바뀐 릴리스가 Rust check를 건너뛰어요.

- REQ-1~REQ-10, REQ-12, REQ-13: `candidate-target.yml`이 `legs` 입력(기본 `["all"]`)을 받아 `check` 잡을 레그 matrix로 돌려요. 버킷 `p<k>of<N>`은 `tools/local_check.sh`의 nextest 레그에 `MOAI_LOCAL_CHECK_PARTITION=slice:k/N`을 줘요. 버킷 1이 doctest를, 마지막 버킷이 smoke를 돌려요. `rest` 레그(Linux만)가 clippy·rustfmt·diff 검사를 한 번 돌려요. 버킷은 run·passed·skipped를 하루짜리 산출물로 남기고 `tally` 잡이 읽어요. `release.yml`은 macOS 3, Linux 2+`rest`, Windows 2예요.
- REQ-11: `land-gate.yml`은 새 입력을 주지 않아 레그 하나(`all`)를 그대로 받아요: `check` 잡이 같은 단계로 돌고, 그 뒤 `tally` 잡이 그 출력을 같은 이름으로 넘겨요. 잡 이름은 기본 레그에서 `check`로 같아요.
- REQ-14, REQ-15, REQ-18~REQ-20: `build`는 `needs: plan`만이고, `ci`는 모드별 기대 결과(`full`: 체크·빌드·checksums 성공에 `docs-site` skipped, `docs`: 반대)와 다르면 실패해요. `docs-site` 잡은 `actions/setup-node` v7.2.0(커밋 `8fccf151e3ba`)으로 Node 24에서 `npm ci`·`npm run build`를 돌려요.
- REQ-16, REQ-17: `plan`의 모드 단계가 이전 릴리스 태그(조상, 버전 정렬로 가장 높은 것)부터 바뀐 경로가 모두 `docs-site/`·`docs/`·루트 `README*`일 때만 `docs`이고, 태그 없음·모양이 다른 태그·조상 아님·빈 변경·목록 밖 경로·읽기 실패는 모두 `full`이에요. 이름이 바뀐 파일은 두 이름 다 보도록 이름 변경 감지를 꺼요.
- REQ-21: `MOAI_LOCAL_CHECK_PARTITION`은 CI의 nextest 레그에서만 받고 `--partition`으로 넘기며, 잘못된 값·k>N·그 밖의 사용은 단계 전에 exit 2예요.
- REQ-22, REQ-23: 워크플로 규칙(읽기 전용 토큰, 비밀 없음, `concurrency` 없음, `run`에 `${{ }}` 없음, 모든 `uses` 커밋 고정)을 지켜요. 올리는 것은 버킷 기록 산출물 하나예요.

AC-1~AC-7은 met이에요.
- AC-1: `release_ci_time_legs`(레그 구성, macOS 동시 잡 예산, `build`의 `needs`)와 레그 단계 테스트 둘.
- AC-2: `release_ci_time_tally_*` 테스트 10개가 완전한 세트의 합과 누락·총합 불일치·passed≠run·0개·비숫자·다른 커밋·계획에 없는 기록·버킷 수 불일치를 가려요.
- AC-3: `release_ci_time_default_leg`와 `land-gate.yml`에 `legs`가 없는 것.
- AC-4: `tests/repo_local_check.rs`의 `local_check_partition_*` 4개(AC-4의 verify 명령을 이 테스트 파일로 고쳤어요).
- AC-5: 집계 스크립트를 모드 두 개 × 결과 일곱 개 표로 돌려요.
- AC-6: `release_ci_time_plan_mode_*`가 임시 git 저장소에서 `docs`와 `full` 경우를 가려요.
- AC-7: `github_workflow_rules`·`release_branch_version`·`release_suite`가 새 잡 그래프에서 통과해요.
- 카드 체크: GitHub Linux 러너에서 `result=PASS`(run 48957751533, head `4dbcb07337`; `targets=244`, 테스트 단계 exit 0, clippy 0).

AC-8은 not_run이에요: 랜딩 뒤 첫 릴리스 run으로 확인해요(`plan`이 푸시한 커밋이 원격 NeXT에 있어야 해서 랜딩 전에는 `release/**` 브랜치가 돌지 않아요). 그 전의 실측은 `candidate/probe-c1026-*` 브랜치(READY head 위의 임시 커밋, 랜딩 대상 아님)에서 같은 레그를 실제 러너에서 돌린 값이에요.
- 프로브 1(run 48953782920, 전체 테스트): 버킷 시간 macOS 31·33·36분, Windows 17·21분, Linux 15·18분과 `rest` 3분, `docs-site` 1분 미만. 가장 긴 줄은 macOS 36분이고 릴리스 전체는 plan·tally를 더해 약 38분이에요(계산, 지금 77~87분). 실행·총합 수: macOS 4,359개 × 3 버킷에 어느 버킷도 안 도는 11개, Linux 6,518 × 2에 13개, Windows 3,338+3,337에 4개로 이전 전체 실행의 skipped 값과 같아요.
- 프로브 2(run 48958961324, 필터를 `test(release_ci_time)`로 좁힘): 세 target 모두 성공하고 `tally`가 실제로 돌았어요(Linux 2 버킷 23개 실행·총 13,051, Windows 2 버킷 3개·총 6,681, macOS 3 버킷 23개·총 13,088). 기록 산출물 7개가 하루 만료로 남았고 `rest` 레그(clippy·fmt·diff)와 `docs-site` 잡(setup-node v7.2.0, Node 24)도 실제 러너에서 성공했어요. 컴파일과 준비에 쓰는 시간은 macOS 약 10분, Windows 약 7.5분, Linux 약 5분이에요.

계획과 달라진 점:
- 새 테스트는 별도 파일 대신 `tests/card/release_ci_v4.rs`에 합쳤어요(스캔 표에 이미 있는 파일이라 공유 파일 `tools/repo_scans.json`을 건드리지 않아요). 파일이 길어졌어요.
- 이 워크플로를 읽는 오래된 고정 테스트 둘을 새 구조에 맞췄어요: `release_suite`는 허용 액션 목록에 `actions/setup-node`를 더했고, `install_archive_cli`의 "파일 전체가 옛 기준 + 블록 하나" 비교는 빌드 잡 단계 영역만 비교하도록 좁혔어요(설치 아카이브 단계를 넣을 때 다른 단계가 안 바뀌었다는 보증은 그대로예요).
- `candidate_check_names_are_the_ones_the_tip_gate_ignores`의 규칙은 기본 레그의 이름이 `check`로 풀리는 식을 가려요.

남은 위험과 확인 못 한 것:
- 릴리스 run 전체는 아직 못 봤어요: `plan`의 모드 단계와 `ci`의 모드 표는 임시 저장소와 스크립트 테스트로만 가렸고 실제 `release/**` push에서는 랜딩 뒤 첫 run이 증거예요.
- macOS는 버킷 3개와 빌드 1개로 동시 4개예요(문서상 한도 5). 한도를 넘으면 대기인지 취소인지는 문서에 없어요(미확인). 버킷을 4개로 늘리면 약 6분 줄지만 한도에 닿아요.
- 버킷은 개수로 나뉘어 시간이 고르지 않아요(Windows 21분과 17분).
- 프로브 브랜치 `candidate/probe-c1026-ebd902e2c1`와 `candidate/probe-c1026-4dbcb07337`가 원격에 남아 있어요(레인은 삭제를 못 해서 리더가 지워야 해요).
