---
id: SPEC-20261214-ci-build-cache
title: "랜딩 게이트와 카드 체크가 Rust 빌드 캐시를 실제로 복원해요"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "사용자 선택(리더 채팅 질문 'C-1099 승인' → '승인 (권장)', 2026-12-14 17:50 KST; 리더 USER-DECISION 노트 15263, 결정 로그 659행)", digest: "sha256:4e89d1d3c9f7904aeccde3bdd3b3d7703258d1360ad562ea36e9f6551c8711d7"}
---

# 랜딩 게이트와 카드 체크가 Rust 빌드 캐시를 실제로 복원해요

## Intent

랜딩 게이트(`land-gate.yml`)와 카드 체크(`candidate*.yml`)의 `Swatinem/rust-cache` 단계는 한 번도 캐시를 저장하지 않아서 모든 job이 의존성부터 새로 컴파일해요. 저장소의 활성 캐시는 0개예요(`gh api repos/modu-ai/moai-adk/actions/cache/usage`, 2026-12-14 17:3x KST). 원인은 두 겹이에요.

1. 이 단계들은 `save-if: false`라서 저장하지 않아요.
2. 저장하게 바꿔도 소용없어요. 이 워크플로는 일회용 `candidate/**`·`candidate/land-**` 브랜치 push에서만 돌고, GitHub는 push 실행에게 "현재 브랜치와 기본 브랜치(`main`)의 캐시"만 복원하게 해요. 형제·자식 브랜치와 `NeXT`의 캐시는 못 읽어요(공식 문서 "Workflow runs cannot restore caches created for child branches or sibling branches", 2026-12-14 17:38 KST에 읽음). 일회용 브랜치가 저장한 캐시는 그 브랜치에서만 읽혀서 다시 쓰이지 않아요.

그래서 캐시는 `main` 범위로 저장해야 하고, 게이트와 카드 체크는 그 캐시를 복원만 해요. 이 SPEC은 `main`에서 도는 캐시 데우기 워크플로(`cache-warm.yml`)를 추가하고, 복원하는 job들의 캐시 키를 그 워크플로와 맞춰요.

## Docs

운영자와 레인이 보는 것은 두 가지예요.

- 릴리스 PR이 `main`에 합쳐지면 `cache-warm` 실행이 `main` 범위로 캐시를 저장해요. 그 뒤의 랜딩 게이트와 카드 체크는 같은 의존성을 복원하고 빌드 단계가 짧아져요.
- 캐시는 7일 동안 읽히지 않으면 지워져요. 랜딩이 매일 읽으면 살아 있고, 며칠 쉬었다면 `cache-warm`을 `main`에서 수동으로 한 번 실행해요(`gh workflow run cache-warm.yml --ref main`).

## Interview

- none: 사용자 승인 해결안(결정 기록 2026-12-14 17:35 KST, 해결안 2)의 범위 안이에요. 선택지는 Decisions에 있고 승인 때 함께 물어요.

## Non-goals

- 샤딩·nextest archive 재사용(랜딩 게이트 샤딩 작업): 같은 `land-gate.yml`의 다른 줄이에요. 이 SPEC은 캐시 단계 줄만 바꿔요.
- 릴리스 CI(`release.yml`)의 빌드 흐름, `windows-check.yml`(자기 브랜치에서 반복 실행해서 저장을 켜 둔 별도 흐름), `audit-gate.yml`.
- macOS 캐시 데우기: 게이트의 대상이 아니에요.
- 캐시를 쓰는 대신 빌드 결과물을 아티팩트로 옮기는 방식.

## Requirements

- REQ-1: The `cache-warm` workflow shall run on `push` to `main`, on `workflow_dispatch` and on `push` to `warm/**`, and on no `schedule`.
- REQ-2: The `cache-warm` workflow shall save the Rust dependency cache on one Linux job and one Windows job.
- REQ-3: The `cache-warm` jobs shall use the same toolchain step, job `env` and `shared-key` `moai-gate-${{ runner.os }}` as the restoring jobs.
- REQ-4: The `cache-warm` jobs shall compile the artifacts the gate compiles: `cargo build --locked --bin moai`, the test binaries (`cargo test --locked --no-run --all-targets`) and `cargo clippy --locked --all-targets`.
- REQ-5: Every `Dependency cache` step of `land-gate.yml`, `candidate.yml`, `candidate-os.yml` and `candidate-target.yml` shall set `shared-key: moai-gate-${{ runner.os }}`.
- REQ-6: Every `Dependency cache` step of those four workflows shall keep `save-if: false`.
- REQ-7: The `cache-warm` workflow shall hold the read-only token, pin every `uses` to a full commit SHA, keep no `${{ }}` inside a `run:` script and use no `concurrency`, as the other gate workflows do.
- REQ-8: Each `cache-warm` job shall write to its step summary the cache key it saved, whether the cache was restored exactly, and the time of its build step.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4, REQ-8): a push of `warm/<name>` saves a cache (the log of the run shows `Cache saved with key`) on both jobs, and a second push of the same branch restores it with `cache-hit` `true` and a shorter build step · verify: record both run ids with `gh run view <id> --log`, the saved key and the two build step times in the SPEC Result
- AC-2 (REQ-3, REQ-5): the `Restore Key` that a restoring job logs equals the `Cache Key` of the `cache-warm` job of the same operating system with the lockfile hash removed · verify: compare the two log lines of one `cache-warm` run and one `candidate/**` card check run and record both run ids
- AC-3 (REQ-5, REQ-6, REQ-7): the rules test pins the new workflow and the `shared-key` and `save-if: false` lines, and fails when any of them changes · verify: `cargo nextest run --offline --locked --test card -E 'test(cache_warm_)'`
- AC-4 (REQ-1, REQ-2): after the release that carries `cache-warm.yml` reaches `main`, its `push` run saves a cache with the `main` scope, and the next landing gate run restores it · verify: `gh cache list --ref refs/heads/main` lists the Linux and Windows entries, and the next `land gate` run logs `Restored from cache` or `Cache restored` with a lower build step time than the before-run; record run ids and times
- AC-5: the existing workflow rules tests pass · verify: `cargo nextest run --offline --locked --test card -E 'test(github_workflow_rules)'`

## Scope

- write: `.moai/specs/SPEC-20261214-ci-build-cache/spec.md`
- write: `.github/workflows/cache-warm.yml` (new)
- write: `.github/workflows/land-gate.yml` (the `Dependency cache` step lines only)
- write: `.github/workflows/candidate.yml` (the `Dependency cache` step lines only)
- write: `.github/workflows/candidate-os.yml` (the `Dependency cache` step lines only)
- write: `.github/workflows/candidate-target.yml` (the `Dependency cache` step lines only)
- write: `tests/card/github_workflow_rules.rs`
- write: `tests/card/release_ci_v4.rs` (the list of workflow files and the trigger rule of `cache-warm.yml`; added after the approval, the SPEC text is unchanged)
- read-only: `.github/workflows/windows-check.yml`, `.github/workflows/release.yml`, `.github/workflows/audit-gate.yml`, `tools/local_check.sh`
- forbidden: any other line of the four gate workflows (the gate sharding work edits them), a `schedule` trigger, a secret, a push to `main`, a release, `CLAUDE.md`

## Plan

1. Read the exact cache key rules of `Swatinem/rust-cache` at the pinned commit (done, `moai-research`, 2026-12-14 17:38 KST) and the save path of the cache scope in the GitHub Docs (done).
2. RED: the rules tests for `cache-warm.yml` and the `shared-key` lines fail first.
3. Write `cache-warm.yml` from the Linux job of `land-gate.yml` and the Windows job's toolchain step, with `save-if` left on, then add the `shared-key` line to the four restoring steps.
4. Push `warm/<name>` twice and record AC-1 and AC-2; run the card check through GitHub.
5. After the release reaches `main`, record AC-4 (the leader or this lane, a later step; the card stays open until then).

## Risks

- The cache is readable from a push run only when it was saved on `main`. `cache-warm.yml` reaches `main` only through a release pull request, so no gate run benefits before that release, and AC-4 can be measured only after it. AC-1 to AC-3 prove the mechanism on a `warm/**` branch, whose cache only that branch reads.
- The key holds the `rustc` version and the `CARGO*`, `RUST*`, `CC*` environment values. A job whose `env` or toolchain differs from `cache-warm` finds no cache. AC-2 reads the keys, and the rules test pins the `env` of the four workflows against `cache-warm`.
- `main` carries the toolchain and lockfile of the last release. A `rust-toolchain.toml` change on `NeXT` gives a full miss until the next release; a lockfile change gives a partial hit.
- The 10 GB repository limit and the 7-day idle eviction can remove the cache; the next dispatch or release restores it. A miss costs what a run costs today.
- A `push` to `warm/**` runs two compile jobs. The prefix is for proof only and costs one run per push that someone makes.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The cache is saved by a `cache-warm.yml` run on `main`; gate and card-check jobs only restore it. | GitHub Docs: a push run restores only its own branch and the default branch; one-use `candidate/**` branches cannot share a cache. | Alternative: save on every candidate branch (never read again), or a shared artifact instead of the cache |
| D-2 | Triggers are `push` to `main`, `workflow_dispatch` and `push` to `warm/**`, no `schedule`. | The user rule that GitHub Actions runs for a release, a candidate or a landing only (`SPEC-20261207-release-ci-v4`); a `main` push happens at a release merge. | Alternative: a daily `schedule` keeps the cache alive without a landing |
| D-3 | All four restoring workflows use one `shared-key` per operating system, `moai-gate-${{ runner.os }}`, and stay `save-if: false`. | The default key holds the job id, so `cache-warm` and `land-gate` would never share a key; restoring without saving keeps one-use branches from filling the 10 GB limit. | Alternative: a job id in the key per workflow |
| D-4 | `cache-warm` compiles the same artifacts as the gate and runs no test. | A cache only needs the compiled dependencies; a test run would make the warm job as slow as a gate. | Alternative: run the whole check set once |

## Result

Head `dfa9078a98` (change) with the approval at `51ddd64385`. State when this was written: AC-1, AC-2, AC-3 and AC-5 are met; AC-4 is not_run until the release that carries `cache-warm.yml` reaches `main`.

Changed: `.github/workflows/cache-warm.yml` (new: a Linux job, a Windows job and a read-only `summary` job); the `Dependency cache` step of `land-gate.yml`, `candidate.yml`, `candidate-os.yml` and `candidate-target.yml` (only `shared-key: moai-gate-${{ runner.os }}` and the comment above it; `save-if: false` stays); `tests/card/github_workflow_rules.rs` (five `cache_warm_*` tests and the new rule set); `tests/card/release_ci_v4.rs` (the file list and `triggers_cache_warm_starts_on_a_main_or_warm_push_or_by_hand`).

Checks run:
- `cargo nextest run --offline --locked --test card -E 'test(github_workflow_rules) or test(cache_warm_) or test(release_ci_v4) or test(triggers_)'`: exit 0, 98 passed. `actionlint` over all 10 workflows: exit 0.
- Card check on GitHub, run 49249980757: `result=PASS`, 208 targets, `runner=actions-linux`.
- Guard mutants: six, each makes its test fail with exit 100 (listed in the READY note).

AC-1 (run ids): push of `warm/c1099` at `dfa9078a98` is run 49250650598. Both jobs logged `No cache found.` and saved `v0-rust-moai-gate-Linux-Linux-x64-eb296fae-6bc0b443` (103 706 265 B) and `v0-rust-moai-gate-Windows-Windows_NT-x64-10967d50-6bc0b443` (110 071 375 B); `gh cache list --ref refs/heads/warm/c1099` shows both. The second push of the same tree (empty commit `4c023c9219`) is run 49252882966: both jobs logged the same `Cache Key`, restored a cache of the same size (99 MB and 105 MB), and the step times fell:

| step | cold run 49250650598 | warm run 49252882966 |
| --- | --- | --- |
| windows build moai | 142 s | 101 s |
| windows test binaries | 333 s | 274 s |
| windows clippy | 182 s | 141 s |
| linux build moai | 55 s | 52 s |
| linux test binaries | 186 s | 202 s |
| linux clippy | 119 s | 129 s |

The gain is on Windows (about 40 s on the build step, about 100 s over the three steps); on Linux it is within the run-to-run noise, because the restored cache holds the dependencies and the workspace crate is compiled again either way.

AC-2: the restoring card check (run 49249980757) logged `Restore Key: v0-rust-moai-gate-Linux-Linux-x64-eb296fae` and `Cache Key: …-eb296fae-6bc0b443`, the same as `cache-warm`. It logged `No cache found.` as expected, because a `candidate/**` branch cannot read the cache of `warm/c1099`; only a cache saved on `main` is read by it.

AC-4 (not_run): after the release carries `cache-warm.yml` into `main`, run `gh cache list --ref refs/heads/main` and read the build-step times of the next `land gate` run.

Unchecked: no Linux or Windows run of a restoring gate with a hit has happened yet (only the warm jobs have read their own cache); the measured Windows gain is one pair of runs.
