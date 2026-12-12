---
id: SPEC-20261209-windows-dispatch-check
title: "Windows 고침을 빨리 확인하는 수동 워크플로"
status: approved
revision: 1
created: 2026-12-09
branch: spec/windows-dispatch-check-20261209
approval: {by: user, at: 2026-12-09, basis: "승인 대상은 결정 137A의 수동 Windows 확인 워크플로와 그 추천값 D-1~D-6(candidate-target 재사용 거절, ref 검증의 git rev-parse --verify 정규화, 의존성 캐시 저장 켬, 시간 제한 90분, nextest 값은 release.yml 그대로, 로그 파일 이름 미고정)이에요. 사용자 위임 결정 131·137에 따라 리더가 head ffea08370ff78d60b57ee055b5a73c5a107a6ea5의 approval_digest를 moai spec show로 직접 읽고 승인했어요(결정 로그 140행, 카드 노트 note:898:USER-DECISION 13825). digest는 이 head에서 moai spec show로 다시 읽은 approval_digest이며 리더가 읽은 값과 같아요.", digest: "sha256:7ee73bfbe388325ef51093adfafa17134b8a00b8121b73a3225329c77a31cf32"}
---

# Windows 고침을 빨리 확인하는 수동 워크플로

## Intent

Windows 테스트 실패 2,521개(C-893, 노트 13802)를 고치는 묶음 카드(C-895~C-897)는 지금 Windows 러너가 달리는 유일한 길인 릴리스 브랜치 푸시(약 90분짜리 release 실행 전체)를 묶음 하나 확인할 때마다 기다려야 해요. 이 SPEC은 결정 137A가 고른 수동 확인 길을 만들어요: 브랜치(또는 커밋)와 nextest 필터를 입력으로 받아 `windows-2025`에서 빌드와 그 테스트만 돌리는 `workflow_dispatch` 전용 워크플로 하나예요. 사람이나 리더가 직접 실행하고 자동 트리거는 없어요. 읽는 사람은 묶음 카드를 고치는 레인과 그걸 확인해 주는 리더이고, 첫 dispatch 결과가 그 고침의 Windows 증거가 돼요.

## Docs

`gh workflow run windows-check.yml -f ref=<브랜치 또는 40-hex> -f filter='binary(gate_check_cli)'` 한 줄이 그 브랜치 위의 그 테스트만 Windows에서 돌려요. job 요약에 커밋, 도구 버전, nextest 요약(run·passed·skipped)이 남고, 테스트가 하나라도 실패하거나 하나도 안 돌면 job이 실패해요. 기록은 GitHub Actions의 실행 목록에 남아 실패 분석이 남긴 "Windows에서 먼저 확인할 것" 항목을 묶음마다 닫게 해요. 개념은 `docs-site`의 릴리스 확인 절과 같은 맥락이지만 문서 페이지의 변경은 이 SPEC에 없어요.

## Non-goals

- release.yml과 그 집계 `ci` job의 변경: 릴리스 게이트는 그대로예요(REQ-19).
- candidate-target.yml의 재사용이나 변경: 검토 결과 거절이에요(D-1).
- push·pull_request 트리거: 결정 137A가 자동 실행을 두지 않기로 했어요.
- Windows 실패 자체의 고침(G1~G12 묶음): C-895~C-897 카드의 몫이에요.
- 결정 137B(cfg(unix) 정리): 별도 카드예요.
- macOS·Linux용 같은 수동 워크플로: 필요가 오면 그때 정해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The workflow `.github/workflows/windows-check.yml` shall start only on a manual `workflow_dispatch`, with no `push`, `pull_request`, `pull_request_target` or `workflow_call` trigger.
- REQ-2: The dispatch inputs shall be exactly `ref` and `filter`: `ref` a required string naming a branch or a 40-hex commit, `filter` an optional string whose empty default selects every test.
- REQ-3: The workflow shall declare `permissions: contents: read` at the top and on every job it holds.
- REQ-4: The workflow shall hold exactly one job that runs on `windows-2025` with a job time limit of 90 minutes and `defaults.run.shell: bash`.
- REQ-5: The workflow shall declare no `concurrency`, so a newer dispatch never cancels an older run.
- REQ-6: When a dispatch names `ref`, the job shall check out that ref first, with the pinned checkout action, `persist-credentials: false` and `fetch-depth: 0`, before any build step.
- REQ-7 (REQ-6): IF the checked-out head is not the same commit as the `ref` input — the input resolved with `git rev-parse --verify "$PINNED^{commit}"` so a branch name and a 40-hex commit compare equally — THEN the job shall fail before building, printing both the input and the checked-out head.
- REQ-8: The job shall compare the downloaded ripgrep archive's SHA-256 with the reviewed literal before it unpacks the archive.
- REQ-9: The job shall install the toolchain that `rust-toolchain.toml` names by removing a partial install and retrying at most three times.
- REQ-10: The job shall download `cargo-nextest` 0.9.151 for the asset `x86_64-pc-windows-msvc` and compare the archive's SHA-256 with the reviewed literal before it unpacks it.
- REQ-11: The job shall refuse an installed `cargo-nextest` whose first version line is not exactly the pinned version.
- REQ-12: The job shall keep the dependency cache saving enabled, so repeated dispatches of the same branch restore its cache.
- REQ-13: When the tools are installed, the job shall build with `cargo build --locked` and run `RUST_MIN_STACK=8388608 cargo nextest run --offline --locked`, passing the `filter` input to nextest only when it is not empty.
- REQ-14 (REQ-13): IF the build or the selected tests fail, THEN the job shall end failed with that step's own exit code.
- REQ-15: When the check step has ended, the record step shall report the nextest counts — run, passed, skipped — from its `Summary [` line in the job summary.
- REQ-16 (REQ-15): IF the check step ended without a `Summary [` line, THEN the record step shall still run and the job summary names no counts.
- REQ-17: The job's last step shall fail the job when no test ran or fewer tests passed than ran, with the message `compiling is not a pass`.
- REQ-18: The trigger set, the inputs, the job shape, the checkout verification, the tool pins, the filter flow and the empty-run refusal shall be pinned by Rust tests that judge the checked-in files and refuse broken copies.
- REQ-19: The change shall leave `release.yml` and `candidate-target.yml` byte-identical to their state at the base.
- REQ-20: The workflow shall add no secret, no token read, no push, no tag, no release publish, no artifact upload and no Python step.

## Acceptance

- AC-1 (REQ-1, REQ-20): the trigger rule accepts the checked-in file and refuses copies that add `push:`, `pull_request:` or `workflow_call:`, and the secret-and-publish ban reads the new file with the others · verify: `cargo nextest run --locked --offline --test card windows_check_is_started_only_by_hand -- github_yaml_read::`
- AC-2 (REQ-2): the inputs rule accepts the file and refuses copies that make `ref` optional or give `filter` a non-empty default · verify: `cargo nextest run --locked --offline --test card windows_check_inputs_are_ref_and_filter -- github_yaml_read::`
- AC-3 (REQ-3, REQ-4, REQ-5): the job shape rule refuses a runner other than `windows-2025`, a limit other than 90, a second job, a missing job `permissions` and a `concurrency` block, and the whole-set `least_privilege` passes on the new file · verify: `cargo nextest run --locked --offline --test card windows_check_job_shape permissions_are_least_privilege -- github_yaml_read::`
- AC-4 (REQ-6, REQ-7): the checkout rule refuses an unpinned checkout, `persist-credentials: true`, `fetch-depth: 1`, a literal comparison that drops the resolution, and a checkout that is not the first step · verify: `cargo nextest run --locked --offline --test card windows_check_checks_out_the_input -- github_yaml_read::`
- AC-5 (REQ-8, REQ-9, REQ-10, REQ-11, REQ-12): the tools rule refuses a changed ripgrep or nextest checksum, an unpack before the comparison, another nextest version or asset, a lost version-line check and `save-if: false`, and the whole-set `actions_pinned` passes on the new file · verify: `cargo nextest run --locked --offline --test card windows_check_installs_the_pinned_tools every_action_is_pinned_to_a_commit_sha -- github_yaml_read::`
- AC-6 (REQ-13, REQ-14): the build-and-filter rule refuses a lost build step, a lost `RUST_MIN_STACK` prefix, an unconditional filter and a `${{ }}` expression in any run of the new file · verify: `cargo nextest run --locked --offline --test card windows_check_builds_then_runs_the_filtered_tests candidate_values_reach_scripts_through_env_only -- github_yaml_read::`
- AC-7 (REQ-15, REQ-16, REQ-17): the record rule refuses `success()` in place of `always()`, a step after `Tests ran` and a lost `compiling is not a pass` · verify: `cargo nextest run --locked --offline --test card windows_check_counts_and_refuses_an_empty_run -- github_yaml_read::`
- AC-8 (REQ-18): the decided-set test names six workflows, the release_ci_v4 trigger module judges six files and carries the windows-check assertion · verify: `cargo nextest run --locked --offline --test card workflow_set_is_exactly_the_decided_workflows triggers_every_workflow_file_is_judged_here triggers_the_other_workflows -- github_yaml_read::`
- AC-9 (REQ-19): the diff of the change names no line in `release.yml` or `candidate-target.yml` · verify: `git diff <base>..<head> -- .github/workflows/release.yml .github/workflows/candidate-target.yml` prints nothing
- AC-10 (REQ-13): the first dispatch on the real `windows-2025` runner ends green for a filter naming one small binary (예: `binary(gate_check_cli)`, isaiah의 G1 확인 절차) on the landed head · manual: the leader runs `gh workflow run windows-check.yml -f ref=<head> -f filter=...` after the landing and reads the run's summary; `not_run` until then — the Mac fixture proves the YAML and the tests, not Windows itself

## Scope

- write: `.github/workflows/windows-check.yml`
- write: `tests/card/github_workflow_rules.rs`
- write: `tests/card/release_ci_v4.rs`
- write: `.moai/specs/SPEC-20261209-windows-dispatch-check/**`
- read-only: `.github/workflows/candidate-target.yml`
- read-only: `.github/workflows/release.yml`
- read-only: `.github/workflows/moai-label-sync.yml`
- read-only: `tests/card/github_yaml_read.rs`
- read-only: `tests/workflow_ci_steps.rs`
- read-only: `tests/build_commit_cli.rs`
- read-only: `tools/local_check.sh`
- read-only: `tools/repo_scans.json`
- read-only: `tests/areas.toml`
- forbidden: `.github/workflows/candidate-target.yml`
- forbidden: `.github/workflows/release.yml`
- forbidden: `.github/workflows/audit-gate.yml`
- forbidden: `.github/workflows/check-guard.yml`
- forbidden: `.github/workflows/moai-label-sync.yml`
- forbidden: `tools/repo_scans.json`
- forbidden: `tests/areas.toml`
- forbidden: `Cargo.toml`

Notes on the scope, outside the path lines: `tests/card/windows_check_workflow.rs` stays uncreated — the card scope holds the path but the rules live in the settled `github_workflow_rules.rs` module beside its helpers. The card scope also holds `candidate-target.yml` from the take; the SPEC forbids touching it because reuse is rejected (D-1). The scan table (`github-workflow-rules`, scope prefix `.github/`) already selects the changed files, so `repo_scans.json` and `areas.toml` need no edit; the `(37)` literal beside that scan is a doc number that already drifts from the real count and no test enforces it (same shape as `github_repo_settings` `(19)` vs 21) — a non-blocking line, not this card's change.

## Plan

1. Plan (완료): moai-plan이 카드·현물·테스트를 읽고 단계와 기준표를 냈어요; 스코프는 SPEC 폴더와 `tests/card/release_ci_v4.rs`로 두 번 넓어졌어요(card.scope 이벤트, 근거는 이벤트에 기록).
2. 이 SPEC을 커밋하고 approval_digest를 `moai spec show`로 읽어 리더에게 보고해요; 리더가 결정 131 절차로 승인하면 승인 문언을 frontmatter의 approval 블록으로 전사해요. 승인 전에는 구현 파일을 쓰지 않아요(tier 2).
3. `.github/workflows/windows-check.yml`을 써요: `workflow_dispatch`만, inputs `ref`·`filter`, 작업 하나(`windows-2025`, 90분, `bash`), 스텝은 checkout → 검증 → ripgrep → toolchain → cache → nextest → `cargo build --locked` → 필터 달린 nextest → 기록 → `Tests ran`. 모든 값은 env·with로 전달하고 run 안에 `${{`가 없어요.
4. `tests/card/github_workflow_rules.rs`의 `WORKFLOWS`를 6개로, 집합 테스트 이름에서 숫자를 떼고, 새 규칙 함수들과 broken-copy 케이스를 더하고 `text_rules()`에 등록해요. `tests/card/release_ci_v4.rs`의 트리거 모듈 배열을 6개로 고치고 windows-check 단언을 더해요.
5. `cargo fmt --all` → `git diff --check` → `cargo clippy --offline --locked --all-targets -- -D warnings` → AC-1~AC-8의 nextest 명령을 돌려요; READY 시점에 `moai check affected --card <base>..<head>`를 bare로, head 체크아웃에서 한 번 돌려요. 커밋은 `moai trailers` 트레일러를 붙여요.
6. READY 노트(첫 줄 `LANE-READY-INTEGRATION C-898 head=<40hex>`)와 같은 라운드의 `LANE-DONE`; 랜딩은 리더, 첫 dispatch도 리더예요(AC-10).

## Risks

- 이 Mac에는 Windows가 없어요: 픽스처는 YAML과 테스트 로직만 증명하고 실제 러너 동작은 첫 dispatch가 증거예요(release.yml의 "its first run is its evidence"와 같은 성격). AC-10이 그 증거 자리예요.
- 첫 dispatch는 캐시가 없어 cold 빌드라 수십 분이에요; 같은 브랜치의 다음 dispatch부터 캐시가 붙어요(D-3). 캐시가 10GB 한도에 닿으면 오래된 것부터 지워져요.
- 브랜치 이름을 입력으로 넣으면 dispatch와 checkout 사이에 그 브랜치가 움직일 때 검증이 실패해요 — 큰 소리로 실패하는 게 설계예요(REQ-7); 그때는 40-hex로 다시 돌려요.
- 90분 제한은 필터 달린 실행에는 넉넉해요: 비용은 실패한 실행의 러너 시간이고, 사용자가 직접 실행하는 만큼 사용자가 조절해요(D-4).
- `git rev-parse --verify` 정규화(D-2)는 존재하지 않는 브랜치나 잘못된 SHA를 검증 단계의 실패로 바꿔요 — 메시지가 두 값을 찍으므로 원인이 읽혀요.
- 집합 고정 목록이 두 파일(`github_workflow_rules.rs`의 `WORKFLOWS`, `release_ci_v4.rs`의 트리거 모듈)에 나뉘어 있어요: 다음 워크플로 추가 때 두 곳을 다시 고쳐야 해요. 이번 변경은 두 곳을 같이 고쳐요.
- 워크플로 규칙 테스트(`github_workflow_rules.rs`)는 다른 열린 변경(C-885 등)이 읽는 파일 옆이에요: 이번 변경은 그 파일의 새 규칙만 더하고 기존 규칙의 문언은 고치지 않아요(집합 배열과 이름 하나만 제외).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | candidate-target.yml 재사용을 거절하고 별도 파일 `windows-check.yml`을 만들어요 | 결정 137A의 "재사용을 검토" 지시에 따른 검토 결과: candidate-target은 `workflow_call` 전용(14~15행)으로 release.yml의 check job만 부르고, 자기 규칙이 `-E`·`--skip`·`--filter-expr` 필터를 일괄 거부해요("no skip list: a test that cannot run on a target fails by name", 테스트 892~901행), full check set+smoke가 게이트의 계약이라 필터 입력 추가는 릴리스 게이트 변경이 돼요(REQ-19 위반) | candidate-target에 필터 입력을 더하는 개정과 release.yml 호출 변경 |
| D-2 | 검증 스텝은 `ref` 입력을 `git rev-parse --verify "$PINNED^{commit}"`으로 정규화해 비교해요 | 결정 137A가 입력을 "branch(또는 커밋)"로 정했는데 candidate-target에서 가져온 문자 비교 `[ "$head" != "$PINNED" ]`는 40-hex가 아닌 입력을 모두 거부해요; 정규화는 두 결정을 같이 만족해요(계획의 열린 질문 1 기본값). 사용자 선택 대기 | 입력을 40-hex로 제한하고 문자 비교로 되돌리는 개정 |
| D-3 | 의존성 캐시 저장을 켜요(rust-cache 기본값) | 같은 브랜치를 묶음 검증 동안 여러 번 dispatch하는 게 이 워크플로의 쓰임새라 candidate-target의 "브랜치는 한 번 쓰인다" 근거(`save-if: false`)가 여기엔 없어요; 캐시 키가 ref를 따라가 같은 브랜치의 dispatch가 읽어요. 사용자 선택 대기 | `save-if: false`로 되돌리는 개정(첫 실행 뒤 캐시 효과가 실측되면 다시 정할 수 있어요) |
| D-4 | job 시간 제한은 90분이에요 | release.yml의 windows-x86_64 타깃이 이미 90을 써요(모드 하나를 더 읽지 않게); 필터 달린 실행은 보통 더 빨리 끝나요. 사용자 선택 대기 | 다른 값으로의 개정과 그 테스트 핀 |
| D-5 | nextest 버전·자산·sha256을 release.yml windows-x86_64 타깃의 값 그대로 리터럴로 박아요 | 수동 dispatch는 타깃 입력이 필요 없고, 그 값들은 릴리스 게이트가 검토해 둔 리터럴이에요 | 입력으로 바꾸는 개정 |
| D-6 | nextest 출력 로그 파일 이름(`ci-test.log`)을 테스트가 고정하지 않아요 | 기록 스텝은 candidate-target과 같은 `Summary [` 파싱을 재사용하고, 파일 이름은 구현 디테일이에요(계획의 열린 질문 3 기본값) | 이름을 테스트로 고정하는 개정 |

## Interview

- Q1: 기존 candidate-target.yml을 재사용하나요? → A: 검토 결과 거절이에요(D-1). 근거는 필터 거부 규칙과 릴리스 게이트 계약이에요. 결정 137A의 "검토" 지시에 따른 판정이라 SPEC 승인이 같이 봐요.
- Q2: `ref`에 브랜치 이름이 들어오면 검증 스텝은 어떻게 하나요? → A: (사용자 선택 대기) 기본값은 정규화 비교예요(D-2). 40-hex 제한은 결정 137A 문언과 어긋나요.
- Q3: 의존성 캐시를 저장하나요? → A: (사용자 선택 대기) 기본값은 켜는 것(D-3)이에요. 이 워크플로는 같은 브랜치를 반복 dispatch하는 게 쓰임새라 달라요.
- Q4: job 시간 제한은 얼마인가요? → A: (사용자 선택 대기) 기본값은 90분(D-4)이에요. release.yml의 Windows 타깃 값이에요.
- Q5: 리더의 범위 지시(137A 구조, 트리거·권한 테스트 고정, 첫 실행은 리더) → A: 요구사항과 AC-1~AC-10에 담았어요. 사용자의 선택이 아니라 리더의 범위 지시예요.

## Result

구현 중이에요(완료 결과는 SYNC에서 채워요).
