---
id: SPEC-20261207-release-ci-v4
title: "v4 릴리스 CI: release/** 푸시 한 번에 세 OS 체크와 빌드, 그 밖에는 아무것도 돌지 않게"
status: approved
revision: 2
created: 2026-12-07
branch: spec/release-ci-v4-20261207
approval: {by: user, at: 2026-12-07, basis: "사용자 결정 2026-12-07 08:4x KST, 리더 세션의 질문 도구에서 기본값으로 승인 (Recommended)을 골랐어요: ci.yml·candidate.yml 파일째 삭제, 집계 체크 이름 ci 유지, moai-label-sync.yml PR 트리거 삭제(결정 로그 ㉑ 줄, 카드 노트 note:831:56cbd19dcaec6f7d8b2fb4832ed9ca55). 대상은 draft 커밋 7494df9ca9이고, digest는 이 head에서 moai spec show로 다시 읽은 approval_digest이며 리더가 읽은 값과 같아요.", digest: "sha256:c9cb193a616bb470cb66741251d6d9cd35055d1e616fe3096a779024b8299bb8"}
---

# v4 릴리스 CI: release/** 푸시 한 번에 세 OS 체크와 빌드, 그 밖에는 아무것도 돌지 않게

## Intent

사용자가 2026-12-07 08:3x KST에 정한 일이에요(결정 로그 ⑳). 지금 원격 통합 브랜치 이름은 `v2026.11.0`이고, `ci.yml`은 그 브랜치로 가는 모든 PR과 푸시에서 두 OS 체크(리눅스, macOS)를 돌리고 릴리스 PR에서만 Windows를 더해요. `audit-gate.yml`, `check-guard.yml`도 `v2026.11.0`에만 반응해요. 작업은 로컬 카드 장부와 NeXT에서 하고 GitHub에는 진짜 배포만 가기로 했으니, 평소에는 아무 CI도 돌지 않고 `release/**` 브랜치를 푸시한 한 번에만 세 OS(linux-x86_64, macos-arm64, windows-x86_64) 체크와 세 OS 빌드를 하는 것이 맞아요. 릴리스 PR(→ `v4`)에서는 독립 리뷰의 `audit-gate`와 보호 파일 검사 `check-guard`만 돌아요. 브랜치 이름도 `v2026.11.0`은 지나간 버전이라 `v4`로 바꾸고, 저장소 글과 테스트가 옛 이름을 가리키지 않게 해요(CLAUDE.md §8 브랜치 이름 줄, 결정 ⑪을 이 SPEC이 맡아요).

## Docs

이 저장소를 만지는 사람과 릴리스를 하는 사람이 읽는 변화예요.

- 평소(NeXT 푸시, 카드 랜딩, 일반 PR, `candidate/**` 푸시)에는 GitHub Actions가 아무것도 돌리지 않아요.
- 릴리스는 `git push origin <sha>:refs/heads/release/v{head}.{yearweek}.{n}` 한 번으로 시작해요. 릴리스 브랜치 형식은 이것 하나뿐이고(사용자 결정 2026-12-07, 결정 로그 ㉔) `release/rc/…`는 `plan`이 거절해요. 프리릴리스 표시는 없어졌어요. 그 한 번의 실행이 `plan`(번호 정하기) → 세 OS 체크(`candidate-target.yml` 재사용) → 세 OS 빌드를 하고, 마지막 집계 체크 `ci`가 모두 성공했을 때만 성공해요.
- 릴리스 PR은 `release/…` 브랜치에서 `v4`로 열어요. 그 PR에서는 `audit-gate`와 `check-guard`만 돌고, 필수 체크는 그 푸시 실행의 `ci`와 `moai/audit`예요.
- 한 줄 예: `git push origin 828d92c59e3c:refs/heads/release/v4.2650.0` 다음에 `gh pr create --base v4 …`.

개념: GitHub는 배포 게이트만 가지고, 일상 검증은 로컬 `moai check affected`가 해요(CLAUDE.md Flow 7·8).

## Non-goals

- 원격 설정은 코드가 아니에요: 원격 브랜치 이름 바꿈(`v2026.11.0` → `v4`), 보관 태그 `archive/v2026.11.0`, 규칙 26791615의 대상과 필수 체크 이름은 코드 랜딩 뒤에 리더가 사용자 확인을 받고 해요(카드 기준 5). 이 SPEC은 그 설정을 하지 않아요.
- 릴리스 워크플로우는 태그, 릴리스, 업로드, 비밀 읽기를 하지 않아요(지금 `release.yml`의 규칙 그대로). 바이너리를 올리는 일은 이 SPEC 밖이에요.
- 번호 정하기(`plan`) 단계의 규칙(브랜치 이름 모양, 서버 시계, 태그별 일련번호, NeXT 안의 커밋만)은 바꾸지 않아요.
- `candidate-target.yml`의 단계(체크 세트, 고정 SHA, 테스트 수 확인)는 바꾸지 않아요. 입력을 이 SPEC의 호출이 그대로 넘겨요.
- 쓰이지 않게 되는 `moai gate-ci-superseded`, `moai gate-candidate-summary` 명령과 그 테스트의 삭제는 이 SPEC 밖이에요(`docs/later.md`에 한 줄로 남겨요).
- 보호 파일 목록(`tools/protected_checks.json`)은 바꾸지 않아요. `.github/workflows/**`가 이미 목록에 있어요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a branch named `release/**` is pushed, the release workflow shall run the plan, then the check set on linux-x86_64, macos-arm64 and windows-x86_64, then the release build on the same three targets, all for the planned commit.
- REQ-2 (REQ-1): IF the plan, a target check or a target build does not succeed (failed, cancelled or skipped), THEN the aggregate check `ci` of that run shall fail and name the job.
- REQ-3: The release workflow shall report one aggregate check named `ci` that succeeds only when the plan, the three target checks and the three target builds all succeeded.
- REQ-4: Each target check of the release workflow shall be a call of `.github/workflows/candidate-target.yml` that passes the planned commit as its `sha` input.
- REQ-5: Each target build of the release workflow shall build the planned commit with `cargo build --release --locked` and `MOAI_RELEASE_VERSION` set from the plan, and never set `MOAI_LOCAL_BUILD` or `MOAI_BUILD_NUMBER`.
- REQ-6 (REQ-5): IF the built binary's first `--version` line, its second line or the tag does not agree with the plan, THEN that target build shall fail.
- REQ-7: The release workflow shall create no tag and no release, upload nothing, read no secret and hold a read-only token.
- REQ-8: A push of any branch other than `release/**` (the integration branch `NeXT` and `candidate/**` included) and a pull request that does not target `v4` shall start no workflow run.
- REQ-9: When a pull request targets `v4`, only the workflows `audit-gate` and `check-guard` shall run. · failure: none — a workflow that is not listed has no trigger, so there is nothing to fail.
- REQ-10: Every tracked text file shall name `v2026.11.0` only in the places the scan test lists, each with its reason (history, archive or a quoted old decision).
- REQ-11: A commit with no check run shall read `pending` in the tip judgment, never `red`.
- REQ-12: The rules the removed workflows' tests pinned for the files that stay (every `uses` pinned to a full commit SHA, no `${{ }}` inside a `run:` script, no `concurrency` in `release.yml`, read-only permissions) shall stay pinned by tests.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4): a test over `release.yml` reads the jobs and shows `plan`, three target checks that `uses: ./.github/workflows/candidate-target.yml` with `sha: ${{ needs.plan.outputs.sha }}` and the three targets' runner, timeout and nextest inputs of today's `candidate.yml`, three builds that need the three checks, and one job named `ci` that needs every other job and runs with `!cancelled()` · verify: `cargo nextest run --offline --locked --test card -E 'test(release_ci_v4) and test(release_run_)'`
- AC-2 (REQ-2): the aggregate step's script, run over stand-in results, exits 0 for seven `success` and exits 1 with the job name for each of the seven jobs being `failure`, `cancelled` or `skipped` · verify: `cargo nextest run --offline --locked --test card -E 'test(release_ci_v4) and test(aggregate_)'`
- AC-3 (REQ-5, REQ-6): the build job's verification script, run with a fake binary per target shape (`moai` on linux and macOS, `moai.exe` on Windows), accepts a matching binary and refuses a wrong first line, a wrong second line and a tag that does not spell the version · verify: `cargo nextest run --offline --locked --test card -E 'test(release_branch_version) and test(build_job)'`
- AC-4 (REQ-7): the existing publishing rules of `release.yml` (no tag, release, upload, secret; read-only token; no `concurrency`; pinned `uses`) pass over the new file as they are, apart from the job names · verify: `cargo nextest run --offline --locked --test card -E 'test(release_branch_version) and (test(publishes_nothing) or test(jobs_keep_their_settings))'`
- AC-5 (REQ-8, REQ-9): a test parses `on:` of every file in `.github/workflows/` and shows: `push` only in `release.yml` with `branches: ['release/**']`; `pull_request` only in `audit-gate.yml` and `check-guard.yml`, each with `branches: [v4]`; `candidate-target.yml` with `workflow_call` only; no `pull_request_target` and no `schedule` anywhere · verify: `cargo nextest run --offline --locked --test card -E 'test(release_ci_v4) and test(triggers_)'`
- AC-6 (REQ-10): the scan test finds no `v2026.11.0` in any tracked text file outside its list, and every list entry names a file and a reason · verify: `cargo nextest run --offline --locked --test card -E 'test(release_ci_v4) and test(v4_scan_)'`
- AC-7 (REQ-11): the tip judgment over an empty list of check runs answers `pending` · verify: `cargo nextest run --offline --locked --lib -E 'test(tip_ci_judgment)'`
- AC-8 (REQ-12): the rules test over every workflow file passes for the files that stay, and the Result lists each removed test with the file or job that made it moot (no removed test without that line) · verify: `cargo nextest run --offline --locked --test card -E 'test(github_workflow_rules)'`
- AC-9 (REQ-1, REQ-9, REQ-10): the repository's remaining check set is green at READY · verify: `moai check affected --card` over the range from the base to the head, run bare and once

## Scope

- write: `.github/workflows/release.yml` (the three target checks, the three builds, the aggregate `ci`)
- write: `.github/workflows/audit-gate.yml`, `.github/workflows/check-guard.yml` (`pull_request` branches `v4`)
- write: `.github/workflows/moai-label-sync.yml` (the `pull_request` trigger goes; D-4)
- delete: `.github/workflows/ci.yml`, `.github/workflows/candidate.yml` (D-1)
- write: `.github/moai/README.md`, `.github/pull_request_template.md`
- write: `CLAUDE.md` (§8 and "Repository and preservation boundaries", names of the branch and the check)
- write: `skills/moai/references/flows/landing-release.md`, `skills/moai/references/internal/check-rules.md`
- write: `tests/card/release_ci_v4.rs` (new), `tests/card/main.rs` (one `mod` line), `tests/card/release_branch_version.rs`, `tests/card/release_pr_three_os.rs`, `tests/card/github_workflow_rules.rs`, `tests/workflow_ci_steps.rs`
- write: the lines that spell `v2026.11.0` in `src/` and the other `tests/` files the scan lists (defaults and help examples become `v4`; the full list is the scan test's output in the first slice)
- write: `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`, `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`, `install/install.sh`, `install/install.ps1`, `docs-site/src/content/docs/**/concepts/agentic-git-flow.md` (where the lines name the branch or a version example)
- write: `.moai/specs/SPEC-20261207-release-ci-v4/**`
- read-only: `.github/workflows/candidate-target.yml`, `tools/local_check.sh`, `tools/protected_checks.json`
- forbidden: remote settings of any kind (rename, tag, ruleset, push); `src/gate_candidate_summary.rs` and `src/gate_ci_superseded.rs` (their removal is a later card); older SPEC files under `.moai/specs/` (history keeps the old name)

## Plan

1. (읽었어요, 2026-12-07) 지금 모양: `ci.yml`(534줄)은 `pull_request`·`push`·`workflow_dispatch`에 반응해 `targets`(행렬 결정), `check`(두 레그), `ci-verdict`, `windows-check`(릴리스 PR만), `ci`(집계), `windows-build`를 가져요. `candidate.yml`은 `candidate/**` 푸시에서 `pin`과 세 `candidate-target` 호출, 요약 `candidate`를 해요. `release.yml`은 `release/**` 푸시에서 `plan`과 리눅스 한 곳 `build`를 해요. `audit-gate.yml`·`check-guard.yml`은 `pull_request`(브랜치 `v2026.11.0`)만이고, `moai-label-sync.yml`은 같은 브랜치에 경로 필터가 있어요.
2. 첫 슬라이스(테스트 먼저): `tests/card/release_ci_v4.rs`에 AC-1, 2, 5, 6을 빨갛게 세워요(`release_run_`, `aggregate_`, `triggers_`, `v4_scan_`). 스캔 테스트의 첫 출력이 `v2026.11.0`이 남은 파일 전체 목록이고, 그 목록이 이 SPEC의 Scope 마지막 `write:` 줄을 확정해요.
3. `release.yml`: `plan` 뒤에 `check-linux-x86_64`, `check-macos-arm64`, `check-windows-x86_64`를 `candidate-target.yml` 호출로 만들어요(입력은 지금 `candidate.yml`의 값 그대로: 러너 `ubuntu-24.04`/`macos-15`/`windows-2025`, 제한 30/45/60분, nextest 자산과 sha256). 빌드는 세 러너의 행렬 `build`(`needs`가 세 체크)로 하고, 바이너리 이름은 행렬 값(`moai`, `moai.exe`)으로 읽어 지금의 `--version` 두 줄과 태그 확인을 그대로 써요. 집계 `ci`는 `if: ${{ !cancelled() }}`로 모든 `needs`의 결과가 `success`인지 보는 쉘 한 단계이고, 값은 `env:`로만 받아요(`${{ }}`를 `run:` 안에 쓰지 않아요).
4. `ci.yml`과 `candidate.yml`을 지워요(D-1). 이 둘의 테스트 중 대상 파일이 사라져서 의미가 없어지는 것만 지우고(`workflow_ci_steps.rs`의 `scope_*`·`smoke_*`와 `candidate_*` 중 YAML을 읽는 것, `release_pr_three_os.rs`의 결정 단계·Windows 호출 테스트), 지운 테스트마다 "무엇이 사라져서 의미가 없어졌는지"를 Result에 한 줄씩 적어요. 파일을 읽지 않는 명령 테스트(`superseded_*`, `candidate_*` 판정)는 명령이 남으니 그대로 둬요.
5. `audit-gate.yml`, `check-guard.yml`: `branches`를 `[v4]`로. `moai-label-sync.yml`: `pull_request` 트리거를 없애고 `workflow_dispatch`만 남겨요(D-4).
6. `v2026.11.0` → `v4`: 분기 기본값(`src/ops/bundle.rs` `DEFAULT_TIP`, `src/ops/gate_merge.rs` 기본 ref), 도움말 예시와 골든 파일, 테스트 입력, 프로필 예시, PR 템플릿, README 계열, 설치 스크립트의 버전 예시를 바꿔요. 지나간 결정과 이력(보관 태그 이름, 옛 SPEC, 결정 로그)은 스캔 테스트의 목록에 이유와 함께 남겨요.
7. 글: CLAUDE.md §8과 Repository 경계(브랜치 `v4`, 규칙 이름과 ID는 리더가 원격을 바꾼 뒤 읽은 값으로), `landing-release.md`의 릴리스 PR 체크 줄(PR 실행이 아니라 `release/**` 푸시 실행의 `ci`를 같은 head SHA에서 읽는다는 문장), `check-rules.md`의 "Where each target runs" 문단, `.github/moai/README.md`의 워크플로우 표.
8. `cargo fmt --all` 뒤 AC-1~8의 verify를 적은 그대로 돌리고, READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요. 워크플로우 변경은 `skills/moai/**`와 `CLAUDE.md`를 만지므로 랜딩 때 리더가 스킬 사본을 맞춰요.
9. 랜딩 뒤(리더, 사용자 확인 후): 원격 `v2026.11.0` → `v4` 이름 바꿈, 보관 태그 `archive/v2026.11.0`, 규칙 26791615의 대상과 필수 체크(`ci`, `moai/audit`)를 읽고 바꾼 값을 카드 노트에 적어요. 코드 기본값이 `origin/v4`를 먼저 가리키므로 이름 바꿈은 랜딩 직후 같은 라운드에 해요.

## Risks

- 이 변경은 `.github/workflows/**`와 `CLAUDE.md`(tier 2 바닥)를 바꿔요. 그래서 사용자 승인과 풀 리뷰가 필요하고, 게이트를 약하게 하지 않아요: `audit-gate`와 `check-guard`는 같은 규칙으로 `v4` PR에서 그대로 돌고, 릴리스 체크는 지금보다 줄지 않아요(세 OS 체크에 세 OS 빌드가 더해져요).
- 릴리스 PR의 `audit-gate`는 base 커밋(원격 `v4`, 읽은 값 `6a8fa9cacf`)에서 게이트를 빌드하므로, 그 시점의 낡은 `moai audit-gate`가 오늘의 AUDIT 줄 형식을 읽어야 해요. 첫 릴리스 PR 전에 리더가 한 번 확인해요(`gh pr` 전에 로컬에서 base 트리로 `moai audit-gate` 빌드와 샘플 판정 한 번). 이 SPEC이 고치지는 않아요.
- 체크 이름이 바뀌어요: `ci / <target> / <leg>`와 `windows-build`는 사라지고 집계 `ci`만 남아요(D-2). 게이트 코드(`src/flow.rs`, `src/gate.rs`, `src/queue_query.rs`)가 읽는 이름은 `ci`라서 코드는 그대로예요. `windows-build`는 "없음(`not_run`) 또는 `skipped`면 막지 않는다"로 이미 읽어요.
- NeXT에 CI 실행이 없으면 팁 판정은 `pending`으로 읽혀요(멈춤이 아님). AC-7이 이 값을 못박아요. `pending`이 멈춤으로 바뀌는 코드가 있으면 AC-7이 실패해서 알려 줘요.
- 원격 이름 바꿈 전에 코드가 `origin/v4`를 기본값으로 가리키는 짧은 시간이 있어요. 기본값은 프로필에 통합 브랜치가 없을 때만 쓰여서(이 저장소는 `NeXT`) 영향이 작고, 이름 바꿈을 랜딩 직후에 해서 줄여요.
- Windows에서 `--version` 확인 스크립트(`[ -x … ]`, `moai.exe`)와 릴리스 빌드는 실제 러너에서 아직 한 번도 돌지 않았어요(`not_run`). 모양은 테스트(AC-3, 가짜 바이너리)로 고정하지만 첫 실제 릴리스 실행이 그 증거예요. 실패하면 그 실행의 `ci`가 실패하고 수리는 새 커밋과 새 브랜치예요.
- 오래 걸려요: 한 릴리스 실행이 체크(Windows 최대 60분) 뒤에 빌드(최대 45분)를 해요(결정 ⑳의 순서). 병렬로 하면 시간은 줄지만 체크 실패 때 빌드 러너를 낭비해서 이 순서를 정했어요.
- 파일 삭제와 테스트 삭제는 되돌리기 어려워요. 삭제는 한 슬라이스로 하고 Result에 "지운 테스트와 사라진 대상"을 모두 적어요(AC-8). 안전장치는 `git revert` 한 번이에요.
- 문자열 바꾸기는 범위가 넓어요(`src` 약 35개 파일, 테스트와 문서). 스캔 테스트의 목록이 범위를 못박고, 한 번에 바꾸지 않고 스캔 출력이 0이 될 때까지 파일 묶음별로 나눠 커밋해요.
- `src/hook_guards.rs`의 줄은 테스트 입력이라 훅 동작은 바뀌지 않아요(`git push --force origin v2026.11.0` 예시를 `v4`로 바꿔도 보호 판정의 코드는 그대로예요). 그래도 `src/hook*`를 만지는 랜딩이라 설치된 가드는 리더가 다시 빌드한 뒤에 새 값이에요(`CLAUDE.local.md`의 "Installed guard lags the tip").

## Interview

- Q1: `ci.yml`과 `candidate.yml`을 파일째 지우나요, 트리거만 없애고 두나요? → A: (사용자 선택 대기) 기본값은 지우기예요(D-1). 트리거만 없애면 `workflow_dispatch`만 남는데, 원격에 기본 브랜치 워크플로우가 없어서 수동 실행도 못 하는 죽은 글이 되고 그 글을 테스트가 계속 살려 두기 때문이에요.
- Q2: 집계 체크 이름을 `ci`로 두나요, 새 이름(`release`)으로 하나요? → A: (사용자 선택 대기) 기본값은 `ci` 유지예요(D-2). 규칙 26791615의 필수 체크 `ci`가 그대로이고 게이트 코드가 읽는 이름도 `ci`라서 코드 변경이 없어요. 새 이름은 코드 세 군데와 규칙의 필수 체크 이름을 바꿔야 해요.
- Q3: `moai-label-sync.yml`의 `pull_request` 트리거를 없애나요? → A: (사용자 선택 대기) 기본값은 없애기예요(D-4). 라벨 파일이 바뀐 `v4` PR에서 `audit-gate`와 `check-guard` 말고 하나가 더 돌기 때문이에요(결정 ⑳의 "릴리스 PR은 둘만").

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `ci.yml`과 `candidate.yml`을 지운다(기본값, Q1 답 대기) | 트리거 없는 워크플로우는 못 도는 죽은 글이고 `candidate-target.yml`이 재사용 워크플로우로 남아요. 사용자 지시는 "PR·push 트리거와 candidate 트리거를 없앤다"(결정 ⑳)예요 | 두 파일을 `git revert`로 되살리는 개정 |
| D-2 | 집계 체크 이름은 `ci`로 둔다(기본값, Q2 답 대기) | 규칙의 필수 체크 이름과 게이트 코드가 읽는 이름이 같아서 코드 변경이 없어요 | 이름을 바꾸는 개정(코드 세 군데와 규칙) |
| D-3 | 체크 뒤에 빌드를 한다 | 사용자 결정 ⑳의 순서("체크 → 세 OS 빌드")예요. 체크가 실패하면 빌드 러너를 쓰지 않아요 | 병렬로 바꾸는 개정(`needs`만 달라져요) |
| D-4 | `moai-label-sync.yml`에서 `pull_request` 트리거를 없앤다(기본값, Q3 답 대기) | 릴리스 PR에서 도는 것은 `audit-gate`와 `check-guard`뿐이어야 해요(결정 ⑳) | 트리거를 `v4`로 되돌리는 개정 |
| D-5 | 집계 `ci`는 `needs` 결과를 보는 쉘 한 단계로 한다. 세 체크 호출이 이미 고정 커밋과 테스트 수를 스스로 확인해요 | `candidate-target.yml`이 고정 SHA 불일치와 "테스트 0개"를 실패로 처리해서 집계 명령 `moai gate-candidate-summary`의 재확인이 중복이고, 그 명령은 `pin` 작업 이름에 묶여 있어요 | 집계를 명령으로 바꾸는 개정 |

## Result

구현 커밋 두 개: `0e889333df`(워크플로우와 테스트), `c769f18cff`(v4 이름 바꾸기). AC-1~8의 verify 명령을 SPEC에 적힌 그대로 한 슬롯에서 돌렸고 모두 통과했어요(AC-6은 이력 목록에 `tests/card/release_branch_version.rs` 한 줄을 더해 다시 돌린 결과예요). AC-9(`check affected`)와 REQ-12의 원격 설정은 `not_run`이에요(점검 차례와 리더·사용자 몫).

| AC | 테스트 | 결과 |
| --- | --- | --- |
| 1 | `release_ci_v4` `release_run_` | 5개 통과 |
| 2 | `release_ci_v4` `aggregate_` | 5개 통과 |
| 3 | `release_branch_version` `build_job` | 1개 통과 |
| 4 | `release_branch_version` `publishes_nothing`, `jobs_keep_their_settings` | 2개 통과 |
| 5 | `release_ci_v4` `triggers_` | 4개 통과 |
| 6 | `release_ci_v4` `v4_scan_` | 2개 통과 |
| 7 | `--lib` `tip_ci_judgment` | 2개 통과 |
| 8 | `github_workflow_rules` | 28개 통과 |

### 관찰과 빈틈

- AC-2는 "일곱 job"이라고 적었지만 집계 `ci`가 보는 `needs`는 다섯이에요(`plan`, 세 체크, `build`; `build`는 세 target을 도는 행렬 하나). 승인된 문구를 바꾸면 다이제스트가 달라져서 그대로 두고, 테스트는 다섯 `needs`를 고정해요.
- `tools/smoke/run.sh`를 부르던 `Smoke harness` 단계는 `ci.yml`에만 있어서 사라졌어요. 그 점검은 지금 CI도 테스트도 고정하지 않아요.
- nextest 핀 검사 두 가지(`ci.yml`의 `version=`/`sum=`, `candidate.yml`의 64자리 형식)는 파일과 함께 없어졌어요. 64자리 형식은 `release_ci_v4`가 세 체크 job에서 다시 확인해요.
- `tools/local_check.sh`와 `tests/local_check_test.py`는 기본 base 브랜치가 `v2026.11.0`인 채예요(No Python 지시로 파이썬 테스트를 못 바꿈). 스캔의 이력 목록에 이유와 함께 적었고 `docs/later.md`에 원인 줄을 남겼어요. `tools/self_check.sh`는 파이썬과 묶여 있지 않아 기본값을 `v4`로 바꿨고 `check_pipeline_config`의 테스트와 맞아요.
- 넓은 체크(`check affected --card`, audit floor 경로 때문에 `full` 선택, 498개)의 첫 완주가 테스트 8개를 더 찾았고 모두 고쳤어요: `ci.yml`을 읽던 두 테스트, 빌드 확인 스크립트가 읽는 `TARGET`·`EXE`, 배포 문서 두 줄의 금지어와 문구 규칙, CLAUDE.md 규칙 표의 앵커 두 개, 위의 `self_check.sh` 기본값. `tests/ci_install_ripgrep_test.py`는 지워진 `ci.yml`을 읽지만 파이썬이라 손대지 않았어요(로컬 체크는 파이썬 테스트를 고르지 않아요).
- `moai gate-ci-superseded`, `moai gate-candidate-summary`를 부르는 워크플로우가 없어졌어요. 명령과 테스트는 그대로 두고 `docs/later.md`에 줄을 남겼어요.
- 릴리스 실행의 체크 이름은 `release / check / <target> / check` 꼴이에요. `is_candidate_check`가 이 이름을 어떻게 읽는지는 AC-9 실행에서 확인해요(`not_run`).
- Windows 빌드와 `--version` 확인 스크립트는 실제 Windows 러너에서 돌려 보지 못했어요(`not_run`).
- 사용자 결정 ㉔(2026-12-07, 리더 세션에서 직접 "release/v{head}.{yearweek}.{n} 형식만 사용한다")에 맞춰 개정 2에서 `release.yml`의 `plan`은 이 형식 하나만 받고 `release/rc/…`를 거절해요. `prerelease` 출력, `PRERELEASE` 환경 변수와 릴리스 노트의 `pre-release` 줄도 없어졌어요. CLAUDE.md §8과 릴리스 묶음 줄, 테스트(`release_ci_v4`가 rc 거절을 확인)를 맞췄어요. 승인 다이제스트는 개정 2에서도 같아요(요구·수락 기준은 그대로이고 Intent 문구만 바뀌었어요).
- 이 카드 밖에 rc 형식이 남은 곳(리더가 README와 docs-site는 별도 카드로 하기로 했어요): `skills/moai/references/internal/versioning.md`의 59·84행과 그 글을 고정하는 `tests/versioning_release_texts.rs`(rc 이름이 있어야 통과해요), README 계열, docs-site.

### 지운 테스트와 이유

정확한 `#[test]` 수(앞 → 뒤): `github_workflow_rules.rs` 43 → 28, `release_pr_three_os.rs` 8 → 2, `release_branch_version.rs` 16 → 16, `workflow_ci_steps.rs` 59 → 37. 지운 테스트마다 그것을 쓸모없게 만든 파일이나 job을 적었어요. 목록은 앞의 이름 기준이라 이름만 바뀌어 남은 두 개(`the_decide_step_and_the_release_workflow_accept_the_same_branch_names` → `the_release_plan_accepts_exactly_the_release_branch_names`, `scope_the_four_workflows_run_python_only_to_install` → `scope_the_workflows_run_python_only_to_install`)가 들어 있어요. 이름이 바뀐 것을 빼면 줄어든 수와 같아요(15, 6, 22).

```text
tests/card/github_workflow_rules.rs::ci_builds_carry_the_run_number_on_the_first_attempt_only | ci.yml `check` and `windows-build` jobs removed (file deleted)
tests/card/github_workflow_rules.rs::ci_targets_decide_scope_from_the_base_commit | ci.yml `targets` job and `check` name removed (file deleted)
tests/card/github_workflow_rules.rs::ci_targets_decide_scope_from_the_base_commit_pinned_text | ci.yml `targets` decide step removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_moves_the_full_matrix_after_merge_without_cancelling_it | ci.yml triggers, concurrency and `windows-build` condition removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_post_merge_macos_waits_are_replaced_by_a_newer_merge | ci.yml `check` concurrency group and matrix removed (file deleted)
tests/card/github_workflow_rules.rs::every_full_scope_job_sets_the_scope_and_keeps_the_diff_base | ci.yml `check` and `windows-build` CI_SCOPE jobs removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_dependency_cache_is_written_only_by_post_merge_runs | ci.yml `check` job dependency cache step removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg | ci.yml `check` matrix legs removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_hands_the_decided_matrix_from_targets_to_check | ci.yml `targets` -> `check` matrix hand-over removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg_pinned_text | ci.yml rest-leg build step and summary rows removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_runs_the_supported_targets_and_fails_when_any_fails | ci.yml `check`, `windows-x86_64` and aggregate `ci` jobs removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict | ci.yml `ci-verdict` job removed (file deleted)
tests/card/github_workflow_rules.rs::rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict_pinned_text | ci.yml `ci-verdict` step removed (file deleted)
tests/card/github_workflow_rules.rs::candidate_runs_the_three_targets_and_one_verdict_needs_all_of_them | candidate.yml `pin`, three target calls and `candidate` summary job removed (file deleted)
tests/card/github_workflow_rules.rs::candidate_runs_the_three_targets_and_one_verdict_needs_all_of_them_pinned_text | candidate.yml `candidate` verdict step removed (file deleted)
tests/card/release_pr_three_os.rs::a_release_pull_request_gets_the_full_matrix_and_the_windows_flag | ci.yml `decide` step removed (file deleted)
tests/card/release_pr_three_os.rs::an_ordinary_pull_request_gets_the_full_matrix_and_no_windows_flag | ci.yml `decide` step removed (file deleted)
tests/card/release_pr_three_os.rs::push_and_dispatch_keep_the_full_matrix | ci.yml `decide` step removed (file deleted)
tests/card/release_pr_three_os.rs::the_windows_job_calls_the_candidate_target_with_the_candidates_windows_inputs | ci.yml `windows-x86_64` job and candidate.yml `windows-x86_64` job removed (both files deleted)
tests/card/release_pr_three_os.rs::the_aggregate_fails_when_a_release_pull_requests_windows_check_did_not_succeed | ci.yml `ci` aggregate step (old shape with RELEASE/WINDOWS env) removed (file deleted)
tests/card/release_pr_three_os.rs::the_build_job_runs_on_a_release_pull_request_and_as_before_after_a_merge | ci.yml `windows-build` job removed (file deleted)
tests/card/release_pr_three_os.rs::the_decide_step_and_the_release_workflow_accept_the_same_branch_names | replaced by the_release_plan_accepts_exactly_the_release_branch_names: the ci.yml `decide` step half is gone, the release.yml plan half stays
tests/workflow_ci_steps.rs::scope_the_check_job_runs_the_full_scope | ci.yml `check` job removed (file deleted)
tests/workflow_ci_steps.rs::scope_the_windows_build_job_runs_the_full_scope | ci.yml `windows-build` job removed (file deleted)
tests/workflow_ci_steps.rs::scope_every_job_that_reads_the_full_scope_sets_it | ci.yml jobs reading CI_SCOPE removed (file deleted)
tests/workflow_ci_steps.rs::scope_the_targets_job_asks_no_classifier | ci.yml `targets` job removed (file deleted)
tests/workflow_ci_steps.rs::scope_the_four_workflows_run_python_only_to_install | replaced by scope_the_workflows_run_python_only_to_install: ci.yml and candidate.yml removed from the list, release.yml added (renamed, `installs` is 1 now)
tests/workflow_ci_steps.rs::candidate_the_verdict_step_ends_with_the_verdict | candidate.yml `candidate` job `Verdict` step removed (file deleted)
tests/workflow_ci_steps.rs::candidate_the_verdict_job_builds_the_command_from_its_checkout | candidate.yml `candidate` job removed (file deleted)
tests/workflow_ci_steps.rs::superseded_the_verdict_step_writes_a_state_only_for_a_read_run | ci.yml `ci-verdict` job `Superseded or failed` step removed (file deleted)
tests/workflow_ci_steps.rs::superseded_the_verdict_job_builds_the_command_from_its_checkout | ci.yml `ci-verdict` job removed (file deleted)
tests/workflow_ci_steps.rs::smoke_the_check_job_runs_the_harness_for_install_and_update | ci.yml `check` job `Smoke harness (install, update)` step removed (file deleted)
tests/workflow_ci_steps.rs::smoke_a_workflow_without_the_step_says_so_and_nothing_else | same smoke step of ci.yml `check` (file deleted)
tests/workflow_ci_steps.rs::smoke_the_step_in_another_job_is_not_the_check_job_step | same smoke step of ci.yml `check` (file deleted)
tests/workflow_ci_steps.rs::smoke_the_step_before_the_check_set_is_refused | same smoke step of ci.yml `check` (file deleted)
tests/workflow_ci_steps.rs::smoke_the_place_is_read_by_order_not_by_one_name | same smoke step of ci.yml `check` (file deleted)
tests/workflow_ci_steps.rs::smoke_continue_on_error_is_refused | same smoke step of ci.yml `check` (file deleted)
tests/workflow_ci_steps.rs::smoke_each_missing_part_is_named | same smoke step of ci.yml `check` (file deleted)
tests/workflow_ci_steps.rs::smoke_the_build_after_the_harness_is_refused | same smoke step of ci.yml `check` (file deleted)
tests/workflow_ci_steps.rs::smoke_the_step_comes_after_the_dependency_cache | ci.yml `check` job `Dependency cache` and smoke steps removed (file deleted)
tests/workflow_ci_steps.rs::smoke_both_areas_passing_exits_zero | ran the ci.yml smoke step script (file deleted)
tests/workflow_ci_steps.rs::smoke_a_failing_first_area_still_runs_the_second_and_exits_one | ran the ci.yml smoke step script (file deleted)
tests/workflow_ci_steps.rs::smoke_a_failing_second_area_exits_one | ran the ci.yml smoke step script (file deleted)
tests/workflow_ci_steps.rs::smoke_both_areas_failing_exits_one | ran the ci.yml smoke step script (file deleted)
tests/workflow_ci_steps.rs::smoke_a_break_after_a_failure_is_seen_by_the_run | ran the ci.yml smoke step script (file deleted)
```
