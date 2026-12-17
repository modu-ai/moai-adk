---
id: SPEC-20261217-ci-speed
title: "릴리스·랜딩 CI를 빠르게: 빌드 캐시 보관, macOS·Windows 분할, Docker 테스트 분리"
status: approved
revision: 2
created: 2026-12-17
approval: {by: user, at: 2026-12-17, basis: "사용자 선택(리더 채팅 질문, 2026-12-17 21:4x KST): rest 레그 추가 — 랜딩 게이트 Windows를 p1of2·p2of2·rest 세 레그로(Windows clippy·fmt·diff-check 유지). 개정 2(head 3b60bc52c0)가 그 선택을 담음. 나머지는 rev 1 승인(노트 15667) 그대로", digest: "sha256:1e212a1bae9307d5cd3cbcaf6957bfef1461399edd2b593c26535dfdb69fb62a"}
---

# 릴리스·랜딩 CI를 빠르게: 빌드 캐시 보관, macOS·Windows 분할, Docker 테스트 분리

## Intent

사용자 지시(2026-12-17): "CI 속도 무조건 빠르게, 심도 있게 분석해서 처리". 오늘 4.2651.1 릴리스의 실측(리더가 모은 원자료 `target/leader/ci-speed/`, 릴리스 run 50033511508 외 20개 run)으로 시간이 어디서 나가는지 먼저 갈랐어요.

- 릴리스 점검의 끝은 macOS 점검 레그예요: 32.2 / 32.0 / 35.9분(run 50033511508). 한 레그는 컴파일 9.6~11.1분과 테스트 21.2~23.6분이고 러너는 3 vCPU예요. Linux 점검 레그는 18.2 / 19.5분, Windows는 20.5 / 17.7분이라 macOS가 끝을 정해요. 빌드 잡(macOS 6.8분, Windows 9.1분)은 점검 레그와 나란히 돌아서 끝에 오르지 않아요.
- 랜딩 게이트의 Windows는 한 잡이고 23.6~38.9분이에요(run 49992662149 23.6분, 50007939639 36.6분, 50014705608 35.4분, 50026612522 36.1분, 49999440875 38.9분 실패). 테스트 단계가 1376.8초예요.
- Linux 점검 레그 `p2of2`에는 동적 Docker 테스트 `release_glibc_baseline::the_current_build_refuses_and_the_zigbuild_build_runs_in_the_baseline_container`가 314.5초 들어 있어요(Windows·macOS에서는 0.01~0.05초로 건너뛰어요).
- 모든 점검 잡이 `No cache found`로 처음부터 컴파일해요. 캐시 보관 워크플로(`cache-warm.yml`)는 NeXT에는 있지만 `origin/main`에는 없고, 저장된 것은 이전 캐시 테스트 브랜치(`warm/…`) 범위의 Linux·Windows 둘뿐이라(98 MB·104 MB) `candidate/**` 푸시와 릴리스 브랜치가 읽을 수 없어요.

이 SPEC은 여섯 가지 변경을 정하고, 각각이 실제로 얼마나 줄이는지를 근거 숫자와 함께 적어요. 한 가지는 먼저 밝혀 둬요: 캐시는 이 여섯 가지 중 가장 작게 줄여요. 이전 SPEC(SPEC-20261214-ci-build-cache) 실측에서 캐시가 준 시간은 Windows 세 단계 합쳐 약 100초였고 Linux는 오차 안이었어요(워크스페이스 크레이트가 매번 다시 컴파일되기 때문이에요). 그래서 캐시 변경은 "있으면 좋은 것"으로 두고 macOS 캐시는 측정으로 계속 둘지를 정해요(REQ-9). 가장 큰 단축은 macOS 분할(-5분대)과 랜딩 게이트 Windows 분할(-10분대)이에요.

릴리스 리허설·빠른 경로를 다루는 별도 SPEC(리뷰 daniel)과 `release.yml`을 같이 만져요. 경계는 Decisions D-6에 적었어요.

## Docs

none: CI 내부 변경이에요. 릴리스 산출물, 에셋 이름, 설치 절차, 제품 명령은 그대로예요. 사람이 바뀌는 곳은 하나예요: 랜딩 게이트와 릴리스 점검의 잡 목록이 늘어요(Windows 게이트 `check p1of2`·`check p2of2`·`check rest`, macOS `check p1of4`~`p4of4`).

## Non-goals

- 릴리스 `build` 잡(배포되는 바이너리를 만드는 잡)이 캐시를 복원하게 하는 것: 이 잡은 점검 레그와 나란히 돌아서 끝에 오르지 않으므로 얻을 시간이 없고, 캐시된 산출물을 배포 바이너리에 섞는 위험만 남아요(D-3).
- 릴리스 리허설·빠른 경로·집계 규칙(리허설 SPEC의 범위).
- `Cargo.toml`·`src/` 변경(컴파일 프로파일, 테스트 바이너리 통합 같은 설계 변경): 측정 없이 정하지 않아요. 후보는 Decisions D-7에만 적어요.
- 유료 대형 러너(`macos-15-large` 등): 비용이 바뀌어 사용자 결정이 필요해요.
- 테스트를 줄이거나 건너뛰는 것(Docker 테스트 한 개의 자리 이동은 REQ-7에서 다뤄요).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The workflow `cache-warm.yml` shall run on a daily schedule and by manual dispatch, both from `main`, checking out the tip of `NeXT` for those two triggers while a push of `main` or `warm/**` checks out the pushed ref as today.
- REQ-2: The workflow `cache-warm.yml` shall build and save the cache of the checked-out code under the shared key `moai-gate-${{ runner.os }}` for Linux, Windows and macOS, so that the cache scope is the run's ref (`main`) and the content is the code it checked out.
- REQ-3: The workflow `cache-warm.yml` shall hold a macOS job (`macos-15`) that builds, with the toolchain step and job `env` of the restoring macOS jobs, the same three things the Linux and Windows jobs build.
- REQ-4: The workflow `cache-warm.yml` shall keep `contents: read`, no secret, no `${{ }}` inside a `run:` script, every `uses` pinned to a full commit SHA, and no dispatch input that names a ref or a repository.
- REQ-5: The check legs of `release.yml` and the Windows target of `land-gate.yml` shall keep restoring the `moai-gate-${{ runner.os }}` cache with `save-if: false` (no change to `candidate-target.yml`), while the release `build` jobs restore no cache.
- REQ-6: The workflow `release.yml` shall run the macOS check as four legs, `p1of4` to `p4of4`, in place of three.
- REQ-7: The workflow `land-gate.yml` shall run its Windows target as three legs, `p1of2`, `p2of2` and `rest`, in place of the one `all` job, with every job name still holding `windows` so that the landing's reading of the run stays valid, the `rest` leg being the one place where the Windows native `cargo clippy -D warnings`, `cargo fmt --check`, the formatting check of the generated sources and `git diff --check` run.
- REQ-8: The Docker container test `the_current_build_refuses_and_the_zigbuild_build_runs_in_the_baseline_container` shall not run in the nextest check legs, the `baseline container run` step of the release `build` job staying the one container run of a release.
- REQ-9: IF the restored cache does not shorten a macOS check leg's compile by at least 60 seconds against the measured cold legs, THEN this card shall remove the macOS job from `cache-warm.yml` in the same change and record the measurement in the Result.
- REQ-10: IF a restore finds no cache, THEN every restoring job shall continue with a cold build without failing.
- REQ-11: The guard tests `github_workflow_rules`, `release_ci_v4` and `release_glibc_baseline` shall pin the new triggers, the macOS job, the leg lists and the moved Docker test, each pin failing when its line is reverted.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4, REQ-11): `cache-warm.yml` carries the `schedule`, `workflow_dispatch` and push triggers, the `ref` expression that picks `NeXT` for the first two, and the rules of REQ-4, and the guard test fails when any of them is reverted · verify: `cargo nextest run --locked --offline --test card github_workflow_rules release_ci_v4`
- AC-2 (REQ-2, REQ-3): a manual dispatch on `main` (`gh workflow run cache-warm.yml --ref main`) saves one cache entry per OS under the `main` ref, each key `v0-rust-moai-gate-<OS>-…`, and the run log of every job says `Cache saved with key` · verify: `gh cache list --ref refs/heads/main --json key,sizeInBytes,createdAt`
- AC-3 (REQ-5, REQ-10): a `candidate/**` run of the card check, the landing gate and the release check legs each log `Restored from cache key` for their OS (one observation per workflow, run ids in the Result), and a run on a repository state without the entry logs `No cache found` and still ends `success` · verify: `gh run view <run id> --log | grep -E 'Restored from cache key|No cache found'`
- AC-4 (REQ-6, REQ-11): the macOS release check shows four legs `check p1of4` to `check p4of4`, together they run every test the three legs ran (the tests run sum is unchanged) and the last leg runs the smoke harness · verify: `cargo nextest run --locked --offline --test card release_ci_v4`, and the `tests_run` output of the first release run after the change against 13915 (4634 run + 9281 skipped in run 50033511508, leg `p3of3`)
- AC-5 (REQ-7): a `candidate/land-**` push runs the Windows target as three legs (`p1of2`, `p2of2`, `rest`), the `rest` leg's log shows the clippy, fmt and diff-check steps with exit 0, the run's `windows` jobs all end `success`, and `land-batch` reads that run as green (`verdict` in `src/card/land/ci_gate.rs` matches on the substring `windows`) · verify: `cargo nextest run --locked --offline --lib card::land::ci_gate`, and one real landing gate run quoted in the Result
- AC-6 (REQ-7): a red Windows leg of the landing gate still hands its failing tests (`land-gate-failed-tests-windows`) to the landing's triage · verify: a throwaway `candidate/land-**` push with one failing test, run id in the Result (observe: record the result, do not change the triage)
- AC-7 (REQ-8, REQ-11): the Docker test is skipped by nextest's default run and runs with `--run-ignored only`, and the release `build` job still runs the ceiling and container steps · verify: `cargo nextest run --locked --offline --test card release_glibc_baseline` and `cargo nextest run --locked --offline --test card release_glibc_baseline --run-ignored only` (the second one only on a runner with docker)
- AC-8 (REQ-9): the Result lists, for the same leg kinds, the compile time of a cold run and of a run with the restored cache (run ids, Linux, Windows and macOS), and says whether the macOS job stays · verify: none — the numbers and run ids are in the Result and are read with `gh run view <run id> --json jobs`
- AC-9: the Result lists before and after times of the same job kinds (macOS check leg, Windows landing gate, Linux `p2of2`, whole release run), each with its run id · verify: none — the table in the Result, run ids readable with `gh run view`
- AC-10: the SPEC carries the user's approval and lands after an independent PASS · verify: none — the USER-DECISION note, the `moai spec approve` record and the audit verdict name it in the ledger

## Scope

Draft stage (this card, now): only the SPEC folder.

- write: `.moai/specs/SPEC-20261217-ci-speed/**`

After approval (the card's scope grows by these lines, recorded on the card):

- write: `.github/workflows/cache-warm.yml`
- write: `.github/workflows/release.yml` (the `legs:` line of `check-macos-arm64` only)
- write: `.github/workflows/land-gate.yml` (the `legs:` input of the Windows call only)
- write: `tests/card/release_glibc_baseline.rs` (the one `#[ignore]` and the guard for it)
- write: `tests/card/github_workflow_rules.rs`, `tests/card/release_ci_v4.rs` (pins of the triggers, jobs and legs)
- read-only: `.github/workflows/candidate-target.yml`, `candidate.yml`, `candidate-os.yml` (their `Dependency cache` steps already restore the key; no change)
- read-only: `src/card/land/ci_gate.rs` (the landing's reading of job names)
- forbidden: `Cargo.toml`, `Cargo.lock`, `src/`, `.config/nextest.toml`, `skills/`, `docs-site/`, every other workflow file, the release `build` job and `plan` job of `release.yml`

## Plan

1. SPEC draft, the user's approval (the digest goes to the user through the leader).
2. After approval: the card's scope grows by the lines above; one commit per item in this order, each with its guard test: (6) Docker test, (4) macOS legs, (5) Windows gate legs, (1)(2)(3) cache-warm.
3. Land the four commits, then run `cache-warm.yml` once by dispatch from `main` after 4.2651.1 carries the file into `main` (until then `main` has no `cache-warm.yml`; a `warm/<name>` push proves the mechanism on its own branch, the way SPEC-20261214-ci-build-cache did).
4. Measure: the first release run and the first landing gate run after the change, and the cold-versus-warm pair of REQ-9. Write the numbers in the Result.

## Risks

- Cache savings are small. The measured gain of a warm cache is about 100 seconds over three steps on Windows and none on Linux (SPEC-20261214-ci-build-cache Result, runs 49250650598 and 49252882966, one pair). macOS is unmeasured, so REQ-9 makes the macOS cache job conditional on a measurement. Noticed by: AC-8.
- macOS concurrency (limit 5 jobs per plan). Four check legs plus the `build` job use all five macOS slots of a release run. Any other macOS job started in that window (a card check's `candidate-os.yml` macOS job, a `warm` macOS job, a release rehearsal) waits in the queue. Mitigation: the `cache-warm.yml` schedule runs at a quiet hour (18:17 UTC, 03:17 KST), and a rehearsal and a release must not run at the same time (the boundary is in D-6). Noticed by: a macOS job `queued` for more than ten minutes in `gh run view`. Undo: set the `legs:` back to three.
- Slice balance. `slice:k/N` splits by test count, not by time, so four macOS legs do not each get a quarter of the time; the measured time of one leg can differ by ±10 percent (run 50033511508: legs of 1859, 1877 and 2097 seconds). The expected gain is stated as a range for that reason. Noticed by: the leg times in AC-9.
- `#[ignore]` on a test is a weakened-test signal for the landing's scan. The card is tier 2 and takes an independent review anyway; the review checks that the same property stays guarded by the `build` job's ceiling and container steps (REQ-8) and that the ignored test still runs on request. Noticed by: the scan hold on the head.
- The landing reads the Windows run by job-name substring `windows` and requires every such job to end `success` (`src/card/land/ci_gate.rs`, `verdict`). A leg job that ends `skipped` or `cancelled` makes the run unusable (falls back to the local wide check), never a false green. The failing-tests artifact name of a red Windows leg is the one thing not read in this draft (AC-6 observes it).
- Cache poisoning, see D-4 for the model and the mitigation.
- A scheduled workflow can be delayed in high load and is disabled after 60 days without repository activity in a public repository (GitHub docs, read 2026-12-17 20:49 KST). This repository is public and active; a dispatch from `main` runs the same job by hand. Noticed by: no `cache-warm` run in `gh run list --workflow cache-warm.yml` for two days.
- 10 GB cache limit per repository (GitHub docs). Three entries of about 100 MB per lockfile hash, entries unused for 7 days are removed, so the steady state is a few hundred MB. Noticed by: `gh cache list` totals.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The warm run writes the `main` scope from the `NeXT` tip on a daily schedule and by dispatch (REQ-1, REQ-2). The key holds the lockfile hash of the checked-out code, and the restore key is the same key without that hash, so a job whose lockfile differs restores the newest entry with the same prefix (`src/config.ts` lines 73-133 and `src/restore.ts` line 41 of Swatinem/rust-cache at `d1527c8f67`, read 2026-12-17 20:50 KST; the README says the same: "try to restore from a previous `Cargo.lock` version"). `isCacheUpToDate` (`src/save.ts` line 25) skips the save when the exact key was restored, so a daily run does not write 100 MB again for an unchanged lockfile. Each restore also counts as an access against the 7-day eviction. | GitHub docs (read 2026-12-17 20:49 KST): "Workflow runs can restore caches created in either the current branch or the default branch" and "GitHub will remove any cache entries that have not been accessed in over 7 days"; `schedule` and `workflow_dispatch` are among the triggers that may write the default branch's scope. A `candidate/**` push can read only its own branch and `main`, so the scope has to be `main`, and only a run on `main` writes it. Scheduled workflows run on the default branch's latest commit ("Scheduled workflows will only run on the default branch"), so the `NeXT` content comes from the `ref` of the checkout step, not from the trigger. | Delete the `schedule:` block (the cache is then written only by a push of `main`, as in SPEC-20261214-ci-build-cache). `gh cache delete --all` empties the scope. |
| D-2 | A `macos-15` warm job joins `cache-warm.yml` (REQ-3), conditional on the measurement of REQ-9. | `macos-15` has 3 vCPU (M1), 7 GB, arm64 for public repositories (GitHub-hosted runners reference, read 2026-12-17 20:49 KST). The restoring macOS jobs already read `moai-gate-macOS` (the key holds `runner.os`), so only the writer is missing. The macOS compile of 9.6 to 11.1 minutes is mostly the workspace crate and 625 test binaries, which a dependency cache does not hold; the gain is unknown until REQ-9 measures it. | Remove the job; the restoring steps stay and log `No cache found`. |
| D-3 | The release `build` jobs restore no cache (REQ-5). The check legs already restore the key through `candidate-target.yml` (lines 217-225); the card names "check and build jobs", and this SPEC changes only the check side, where nothing needs to be edited. | A `build` job ends 6.8 minutes (macOS), 9.1 minutes (Windows) and 5 to 6 minutes (Linux) into a run whose check legs take 18 to 36 minutes, so a faster `build` shortens nothing. A restore into the job that makes the shipped bytes would also pull compiled artifacts from a shared cache into the release; keeping the shipped binary on a cold target directory removes that path. | If a future run shows a `build` job on the critical path, a release-profile key (`moai-release-<OS>`) with its own warm job is the next step, in its own card. |
| D-4 | Cache poisoning model and mitigation. Who can write the `main` scope: a run of `cache-warm` triggered by a push of `main`, the schedule or a dispatch by a person with write access. Who reads it: the `candidate/**` and `candidate/land-**` runs of the lanes and the release branch runs, none of which holds a secret; their token is `contents: read`. What the entry holds: the compiled `target/` of a locked build (the workspace crate and the registry dependencies of `Cargo.lock`) of the `NeXT` tip. The risk is a compiled artifact planted in the entry that a later job trusts (cargo fingerprints registry crates by package id and features, not by a hash of their compiled bytes). Mitigations: (1) the warm job runs only code that landed on `NeXT` after an independent review, with no secret and a read-only token; (2) no dispatch input names a ref, so a dispatch cannot point the warm job at an arbitrary branch (REQ-4); (3) the release `build` jobs read no cache (D-3), so the bytes that ship never come from a cache; (4) restoring jobs only decide pass or fail, and the aggregate `ci` needs every check; (5) `cache-warm.yml` is a tier-2 gate file, changed only through a card with an independent review. | GitHub docs (read 2026-12-17 20:49 KST) restrict the triggers that may write the default scope "to reduce this risk". The security hardening page has no paragraph on caches (read 2026-12-17 20:49 KST), so the model above is this SPEC's own reading, not a quoted rule. | Bump the key prefix (`prefix-key: v1`) in the warm and restoring steps so every old entry is unreachable, or `gh cache delete --all`; the next warm run writes a clean entry. |
| D-5 | The Docker test gets `#[ignore = "…"]` and runs on request with `--run-ignored only` (REQ-8); it leaves the check legs with no change to `.config/nextest.toml` or `candidate-target.yml`. The alternatives were a nextest filter in `candidate-target.yml` or `local_check.sh` (shared by local checks, a wider change) and a profile filter (the fast, slow and scan filters must stay one partition, pinned by `tests/check_affected_test_phases.rs`). | The container run of the real release binary stays in the `build` job (`baseline container run`, the ceiling step beside it), which reads the same property on the shipped bytes. The test's own "current build refuses" half was the RED proof of SPEC-20261217-linux-glibc-baseline AC-1, recorded in its Result; it guards no line that changes later. Expected gain: 314.5 seconds of Linux runner time, but only about 75 seconds of release wall time, because Linux `p1of2` (1040 s) is almost as long as `p2of2` (1115 s) (run 50033511508). | Remove the attribute. |
| D-6 | Boundary with the release rehearsal SPEC (rehearsal and fast path). This SPEC owns: `cache-warm.yml`, the `legs:` of `check-macos-arm64` in `release.yml`, the `legs:` of the Windows call in `land-gate.yml`, and the Docker test. The rehearsal SPEC owns: the triggers and the `plan` job of `release.yml`, the rehearsal branch name, the aggregate `ci` rule and the fast path of the landing. The two edits in `release.yml` are in different hunks; whichever lands second is joined onto the new tip by the lander, once. One interaction: a rehearsal runs the same macOS check legs, so a rehearsal and a release (or two rehearsals) at the same time need ten macOS slots and the limit is five. The rehearsal SPEC states that a rehearsal waits for a running release, and this SPEC's four legs make the cost of an overlap higher, not different. | Both cards are tier 2 on `release.yml`; the macOS limit is "Maximum concurrent macOS jobs: 5" on the Free, Pro and Team plans and 50 on Enterprise (GitHub Actions limits, read 2026-12-17 20:49 KST). | n/a |
| D-8 | The landing gate's Windows target runs three legs, `p1of2`, `p2of2` and `rest` (REQ-7, revision 2). Revision 1 had two legs and dropped the Windows native clippy, fmt and diff-check from the landing CI, which the old single `all` job ran (landing gate run 50026612522); the independent review of the first implementation found it (note 15671) and the user chose "add a rest leg" (leader decision note 15672, 2026-12-17 21:51 KST). | `candidate-target.yml` accepts the leg `rest` (step `Leg`: `kind=rest`, `smoke=false`) and the step `Check set` exports `LOCAL_CHECK_LEG=rest`; `tools/local_check.sh` documents `rest` as exactly fetch, clippy, fmt, fmt-ops, diff-check (the header comment of the `LOCAL_CHECK_LEG` option) and runs clippy as `cargo clippy --offline --locked --all-targets -- -D warnings`. The release run already uses the same leg on Linux (`p1of2`, `p2of2`, `rest`). The three legs run at the same time on three runners, so the wall time is the slowest of them, not the sum; the cost is one more Windows runner. The `rest` leg runs no test, so it never needs the smoke harness (`smoke=false`, the last `p` leg carries it). The Windows `rest` duration is not measured yet (AC-8 records it, the Linux `rest` leg took 4.7 minutes in run 50033511508). | Remove `rest` from the `legs` list and the guard pin; the clippy, fmt and diff-check of Windows then leave the landing CI again, which is the weakening this decision closes. |
| D-7 | Not in this SPEC, measure first: the macOS compile is 9.6 to 11.1 minutes for one workspace crate with 625 test binaries (`Starting 4634 tests across 625 binaries`), and the debug information of the `test` profile (`Finished test profile [unoptimized + debuginfo]`) and linking are the likely cost. CI-only environment values (`CARGO_PROFILE_TEST_DEBUG`) change the cache key hash because the key hashes every `CARGO*` value, so they would have to be set the same in the warm and restoring jobs. This is a hypothesis: nothing was run or read about it yet. A measurement card compares two `warm/<name>` runs (default and reduced debug information) before any decision. | The user's order is "as fast as possible"; the largest remaining cost after this SPEC is this compile, and an unmeasured guess is not put into a gate file. | n/a |

### Research of this draft

Primary reads (the quoted text is what the fetch tool returned, not the raw page bytes):

| Source | Read (KST) | What it says (short quote) |
| --- | --- | --- |
| GitHub docs, dependency caching reference | 2026-12-17 20:49 | "Workflow runs can restore caches created in either the current branch or the default branch (usually `main`)." · "GitHub will remove any cache entries that have not been accessed in over 7 days." · "By default, the limit is 10 GB per repository." · `schedule` and `workflow_dispatch` are listed among "only these workflow triggers can create or overwrite caches in the default branch's scope" |
| GitHub docs, events that trigger workflows (`schedule`) | 2026-12-17 20:49 | "Scheduled workflows will only run on the default branch." · "The `schedule` event can be delayed during periods of high loads" · "In a public repository, scheduled workflows are automatically disabled when no repository activity has occurred in 60 days." |
| GitHub docs, usage limits | 2026-12-17 20:49 | Maximum concurrent macOS jobs: Free 5, Pro 5, Team 5, Enterprise 50 (shared by standard and larger runners). |
| GitHub docs, GitHub-hosted runners | 2026-12-17 20:49 | `macos-15` public and private: 3 (M1) vCPU, 7 GB, arm64. `ubuntu-24.04` and `windows-2025` public: 4 vCPU, 16 GB. |
| GitHub docs, security hardening for GitHub Actions | 2026-12-17 20:49 | Not found: the page has no paragraph on caches or cache poisoning. |
| Swatinem/rust-cache `d1527c8f67` (v2.9.3): `src/config.ts`, `src/restore.ts`, `src/save.ts`, `action.yml` | 2026-12-17 20:50 | The key is `v0-rust` + `-<shared-key>` + `-<OS>-<arch>` + `-<hash of rustc and CARGO*/CC*/RUST* values>` + `-<hash of the lockfiles>`; the restore key is the same without the lockfile hash; `action.yml` runs `dist/save.js` as `post`; `save.ts` skips the save when the exact key was restored. |
| Raw run data | 2026-12-17 20:41 (leader) | `target/leader/ci-speed/` (jobs-*.json of 21 runs, step logs, per-test times). Numbers in the Intent come from `jobs-50033511508.json`, `phase.tsv` (compile and test phases per leg) and `tests-154237421604.tsv` (the Docker test, 314.521 s). |

Estimated savings, each from the measured numbers above and the assumption written beside it:

| Item | Before (run) | After (estimate) | Assumption |
| --- | --- | --- | --- |
| (4) macOS 3 to 4 legs | test phase 1274 to 1400 s per leg, 4634 tests per leg (run 50033511508 and 12-16 run phases) | about 955 to 1050 s per leg, saving 5.3 to 5.8 minutes per leg; the slowest leg 35.9 minutes to about 30 | time follows the test count; compile (about 10.5 minutes per leg) runs in parallel and does not shrink |
| (5) Windows gate 1 to 3 legs (`p1of2`, `p2of2`, `rest`, revision 2) | test step 1376.8 s inside a 23.6 to 38.9 minute job | about 690 s of tests per `p` leg, saving about 10 to 11 minutes of the job; the `rest` leg (clippy, fmt, diff-check, no test) runs beside them and its Windows duration is not measured yet; the extra legs' setup runs in parallel | time follows the test count; Windows has no concurrency limit that matters (20 total) |
| (6) Docker test out of the legs | Linux `p2of2` 1115 s, `p1of2` 1040 s | `p2of2` about 800 s; release wall time about 75 s shorter, runner time 314.5 s shorter | the legs are not re-balanced |
| (1)(2)(3) cache | Windows warm minus cold about 100 s over three steps, Linux within noise, macOS unmeasured | Windows up to about 100 s per leg, Linux about 0, macOS decided by REQ-9 | one measured pair on Windows and Linux (SPEC-20261214-ci-build-cache); the macOS value is not an estimate yet |

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 승인(초안 그대로). 2026-12-17 20:57 KST 리더 채팅의 승인 질문에 대한 사용자 픽이고, 리더가 카드 노트 15667에 기록했어요.
- Q2: 랜딩 게이트 Windows를 두 레그로만 나누면 Windows 네이티브 clippy·fmt·diff-check가 빠져요. 어떻게 할까요? → A: "rest 레그 추가"(레그 셋: p1of2·p2of2·rest). 2026-12-17 21:51 KST 사용자 선택이고 리더가 카드 노트 15672에 적었어요. 이 선택으로 REQ-7이 개정 2가 됐고, 개정 2의 승인은 리더가 새 digest를 읽고 카드 노트 15673에 기록했어요.

## Result

구현 완료, 측정은 아직이에요(2026-12-17). 구현 커밋 네 개를 승인 head `9b6cffc246` 위에 쌓았어요.

- (6) Docker 테스트 분리: `release_glibc_baseline` 테스트에 `#[ignore]`를 달고 `--run-ignored only`로 돌려요. 가드 테스트가 `#[ignore]`와 build 잡의 `baseline container run` 단계를 함께 고정해요. 뮤턴트(`#[ignore]` 제거)는 exit 100으로 잡혔어요.
- (4) macOS 점검 레그 3→4: `release.yml`의 `legs`가 `p1of4`..`p4of4`예요. 가드 예산이 4에서 5로 바뀌었어요(4레그와 build 잡 하나가 5칸을 써요). 뮤턴트(레그를 3으로 되돌림)는 exit 100으로 잡혔어요.
- (5) 랜딩 게이트 Windows 1→3 레그(rev 2): `land-gate.yml` Windows 호출에 `legs: '["p1of2","p2of2","rest"]'`을 달았고 잡 이름 `windows`는 그대로예요. `rest` 레그가 Windows 네이티브 clippy·fmt·diff-check를 돌려서, rev 1(두 레그)이 빼먹었던 게이트 약화를 막아요(D-8). 뮤턴트(legs 제거, `rest`만 제거)는 exit 100으로 잡혔어요. 실패 테스트 산출물 `land-gate-failed-tests`는 Linux 잡만 올려서 레그 사이 이름 충돌은 없어요.
- (1)(2)(3) 캐시: `cache-warm.yml`에 매일 18:17 UTC 스케줄(서울 03:17)과 입력 없는 수동 실행을 더했고, 둘은 `NeXT` 팁을 checkout해요(push는 푸시한 커밋을 그대로). `macos-15` 잡을 더했고 요약 잡이 세 잡을 기다려요. 릴리스 `build` 잡에는 캐시 단계가 없고 가드 테스트가 `rust-cache` 문구가 `release.yml`에 없음을 고정해요(D-3). 뮤턴트(스케줄 제거, `rust-cache` 문구 추가)는 둘 다 exit 100으로 잡혔어요.

가드 테스트 실행: `cargo nextest run --offline --locked --test card github_workflow_rules release_ci_v4` 98개 통과, `release_glibc_baseline` 5개 통과, 모두 로컬(macOS)이에요.

아직 하지 않은 것(not_run): AC-2(`main`에서 수동 실행으로 OS별 캐시 저장), AC-3(복원 로그), AC-4의 `tests_run` 합계 비교, AC-5·AC-6(랜딩 게이트 실제 실행), AC-8·AC-9의 전후 시간표. `cache-warm.yml`이 `main`에 올라가는 4.2651.1 배포 뒤에 측정하고, 그때 REQ-9에 따라 macOS 잡의 유지 여부를 이 Result에 적어요.
