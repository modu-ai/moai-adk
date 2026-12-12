---
id: SPEC-20261130-ci-python-removal
title: "The CI workflows run no Python of their own: classification is removed and the two verdict tools become moai commands"
status: approved
revision: 1
created: 2026-11-30
approval:
  by: user
  at: 2026-11-30
  basis: "카드 결정 노트 11587(리더 기록, 2026-11-30T04:28:38Z): 리더가 AskUserQuestion으로 \"… CI 조각 SPEC(SPEC-20261130-ci-python-removal, head e4f2f69724, digest sha256:f3b8ebb1d174…)을 승인할까요?\" 라고 물었고 답은 \"승인 (추천)\"이에요. 선택지 설명은 \"고르신 다섯 가지와 D-4·D-6·D-8 기본안으로 이 SPEC을 승인해요\"였고, 질문에는 D-4·D-6·D-8 설명과 파일 7개 삭제·.github 워크플로 4개 변경(tier 2)이 들어 있었어요. 다섯 가지(D-2·D-3·D-5·D-7·D-9)의 선택은 카드 결정 노트 11580이에요. D-1은 리더 결정이에요(노트 11580). 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:f3b8ebb1d1745908dfcc05d9b07eb33b52b7cd47f287ff5552756ba91ab39fd2"
---

# The CI workflows run no Python of their own: classification is removed and the two verdict tools become moai commands

## Intent

사용자 지시(2026-11-24T22:15:56Z, 카드 노트)는 `tools` 와 Python 코드를 지우고 Rust 로 바꾸는 거예요. 이 조각은 CI 워크플로가 직접 돌리는 Python 을 걷어요: `ci_scope`·`ci_superseded`·`candidate_summary` 도구와 인라인 `python3 -c` 예요. 삭제이고 `.github/**` 와 게이트 파일을 바꿔서 tier 2 예요. 사용자가 승인하기 전에는 코드를 쓰지 않아요.

이 초안은 기본안으로 썼어요. `## Decisions` 의 열린 선택은 `## Interview` 의 Q4–Q8 에서 모두 기본안으로 정해졌어요. SPEC 승인은 머리글의 `approval` 에 적었어요. 요구·인수 기준·Decisions 를 바꾸면 다시 승인받아요.

읽은 base 는 `a41be39e4f4edd19233e1681bdbac749ab703065` 예요. 아래 사실은 파일을 읽어 확인한 것이고 테스트와 CI 는 실행하지 않았어요.

### 지우는 파일 (기본안)

| 파일 | 하는 일 | 대신하는 것 |
| --- | --- | --- |
| `tools/ci_scope.py` | 일반 PR 의 macOS 생략과 docs-only 생략을 판정해요 | 판정을 없애요: 늘 전체 matrix, 전체 검사(D-2) |
| `tools/ci_superseded.py` | 취소된 push run 이 새 run 에 밀려난 것인지 판정해요 | `moai gate-ci-superseded` |
| `tools/candidate_summary.py` | candidate 의 세 타깃 판정이에요 | `moai gate-candidate-summary` |
| `tests/ci_scope_test.py` (47) | 분류표·matrix 결정 스크립트·워크플로 모양 | 남는 보호는 `tests/card/release_pr_three_os.rs`. 분류표 사례는 기능과 함께 버려요 |
| `tests/ci_superseded_test.py` (13) | 위 도구의 테스트 | `tests/workflow_ci_steps.rs` |
| `tests/candidate_summary_test.py` (12) | 위 도구의 테스트 | `tests/workflow_ci_steps.rs` |
| `tests/ci_smoke_step_test.py` (16) | `ci.yml` smoke 단계의 모양과 실패 동작 | `tests/workflow_ci_steps.rs` |

괄호는 사례 수예요(조사 에이전트가 파일을 읽어 센 값).

### 워크플로에서 바뀌는 곳

- `ci.yml` `targets`: 파일 목록 API 와 분류기를 부르는 분기를 없애고 matrix 는 늘 전체예요. `release` 출력은 남아요.
- `ci.yml` `check`·`windows-build`: "Scope (docs-only detection)" 단계를 없애고 `CI_SCOPE` 는 `full` 이에요. `tests/local_check_test.py` 가 "Check set" 의 `docs-only` 분기를 글로 고정해서 그 분기는 남아요(Python 파일은 고치지 않아요).
- `ci.yml` `ci-verdict`: `python3 -I tools/ci_superseded.py` → checkout 한 트리에서 빌드한 `moai gate-ci-superseded`.
- `candidate.yml` Verdict: `python3 tools/candidate_summary.py` → 같은 방식의 `moai gate-candidate-summary`.
- `audit-gate.yml`: `python3 -c` 두 줄 → `jq`. 이 job 은 이미 base 커밋의 `moai` 를 빌드해요.
- `ci.yml`, `candidate-target.yml`: 요약 줄의 `python --version` 을 빼요.

### 이 조각 뒤에도 남는 CI 의 Python

`check-guard.yml`(D6), `moai-label-sync.yml`(D-5), `unittest` 단계가 쓰는 `setup-python`·PyYAML 설치(`ci.yml`, `candidate-target.yml`)와 `tools/local_check.sh` 의 `unittest` 단계예요. 간접 호출도 남아요: `ci.yml` 의 smoke 단계가 `tools/smoke/run.sh` 를 거쳐 `smoke.py` 를 돌려요(smoke 조각). 그래서 카드 기준 2 는 이 조각 뒤에도 열려 있어요.

## Non-goals

- `.github/workflows/check-guard.yml` 과 `tools/check_guard.py` 를 바꾸지 않아요. D6 은 사용자 몫이고 따로 기다려요.
- `setup-python`, PyYAML 설치, `local_check.sh` 의 `unittest` 단계를 없애지 않아요(마지막 조각).
- `moai-label-sync.yml` 을 바꾸지 않아요(D-5).
- smoke harness 와 mutate 도구를 옮기지 않아요.
- 원격에 push 하거나 CI 를 돌리지 않아요. ruleset 설정을 바꾸지 않아요.

## Requirements

- REQ-1: The repository shall track none of the seven Python files of the removal table.
- REQ-2: The change shall leave no direct Python command in four workflows (ci, candidate, candidate-target, audit-gate) apart from the setup and install steps that the remaining unittest step needs.
- REQ-3: The workflow `ci.yml` shall run the full target matrix and the full check scope on every run.
- REQ-4: When the audit gate step reads the gate's answer, the step shall post the same commit status and end with the same exit code as before.
- REQ-5 (REQ-4): IF the gate's answer is empty, is not JSON, is not `ok` or names no state, THEN the audit gate step shall post a failure status and exit non-zero.
- REQ-6: When the candidate verdict job runs, `moai gate-candidate-summary` shall report the same verdict as the removed script for the same inputs.
- REQ-7 (REQ-6): IF the needs record is missing or unreadable, or a target is not a success with tests run on the expected commit, THEN `moai gate-candidate-summary` shall report FAIL and exit 1.
- REQ-8: When the `ci-verdict` job reads a cancelled push run, `moai gate-ci-superseded` shall write `state=superseded` only in the replaced-wait case that the removed script accepts.
- REQ-9 (REQ-8): IF the jobs or their annotations cannot be read, THEN `moai gate-ci-superseded` shall write no state and exit 2.
- REQ-10: The Rust tests shall hold every protection of the deleted tests that still applies after this change.
- REQ-11: The change shall cover every new source file of the two verdicts in all three checker lists while keeping every entry those lists have.
- REQ-12: The change shall leave `check-guard.yml`, `tools/check_guard.py`, `moai-label-sync.yml`, `release.yml` and `tools/local_check.sh` as they are.

## Acceptance

- AC-1 (REQ-1): 지운 7개 경로에 대해 아무것도 나오지 않아요.
  verify: `git ls-files tools/ci_scope.py tools/ci_superseded.py tools/candidate_summary.py tests/ci_scope_test.py tests/ci_superseded_test.py tests/candidate_summary_test.py tests/ci_smoke_step_test.py`
- AC-2 (REQ-2): 네 워크플로에서 Python 을 부르는 줄이 `unittest` 용 설치 단계뿐이에요.
  verify: manual: `git grep -n python -- .github/workflows/ci.yml .github/workflows/candidate.yml .github/workflows/candidate-target.yml .github/workflows/audit-gate.yml` 의 줄을 읽어, 남는 줄이 `setup-python`·PyYAML 설치·주석뿐인지 확인해요.
- AC-3 (REQ-3): 일반 PR·push·수동 실행·릴리스 PR 모두 전체 matrix 이고 `release` 출력이 남으며, `check` 와 `windows-build` 는 전체 검사를 해요.
  verify: `cargo nextest run --locked --offline --test card --test workflow_ci_steps -E 'test(/release_pr_three_os::/) | test(/^scope_/)'`
- AC-4 (REQ-4, REQ-5): 워크플로의 단계 스크립트를 가짜 `gh`·`moai` 로 돌려 상태와 종료 코드가 같고, 빈 응답·JSON 아님·`ok` 거짓·state 없음은 failure 예요. Python 은 불리지 않아요.
  verify: `cargo nextest run --locked --offline --test audit_gate_cli`
- AC-5 (REQ-6, REQ-7): 지운 테스트의 candidate 12 사례가 같은 판정과 종료 코드를 내고, 워크플로가 이 명령을 불러요.
  verify: `cargo nextest run --locked --offline --test workflow_ci_steps -E 'test(/^candidate_/)'`
- AC-6 (REQ-8, REQ-9): 지운 테스트의 superseded 13 사례(기록된 run 픽스처 포함)가 같은 판정을 내고, 읽기 실패는 state 없이 종료 2 예요.
  verify: `cargo nextest run --locked --offline --test workflow_ci_steps -E 'test(/^superseded_/)'`
- AC-7 (REQ-10): smoke 단계 보호를 Rust 테스트가 확인하고, Result 에 삭제 테스트의 사례별 대응표(Rust 테스트 또는 버린 이유)가 있어요.
  verify: `cargo nextest run --locked --offline --test workflow_ci_steps -E 'test(/^smoke_/)'`
- AC-8 (REQ-11): 새 소스 네 파일(`src/gate_ci_superseded.rs`, `src/gate_candidate_summary.rs`, `src/ops/gate_ci_superseded.rs`, `src/ops/gate_candidate_summary.rs`)이 보호 목록, tier 2 접두어, `checker-changes` 트리거에 모두 덮이고, 세 목록의 지금 항목은 그대로예요.
  verify: `cargo nextest run --locked --offline --test protected_paths_one_list --test workflow_ci_steps -E 'binary(protected_paths_one_list) | test(/^gate_/)'`
- AC-9 (REQ-12): 다섯 파일의 diff 가 비어 있어요.
  verify: manual: `git diff <base>..<head> -- .github/workflows/check-guard.yml tools/check_guard.py .github/workflows/moai-label-sync.yml .github/workflows/release.yml tools/local_check.sh`
- AC-10 (REQ-10): 저장소의 표·이력·검토 목록·배치·도움말 guard 가 통과해요.
  verify: `cargo nextest run --locked --offline --test repo_scans_table --test rule_history_guard --test review_checklist_cli --test test_area_layout --test help_layout`
- AC-11 (REQ-10): 최종 head 의 카드 체크 결과가 PASS 예요.
  verify: manual: `moai check affected --card <base>..<head>` 의 `summary.txt`.

## Scope

- write: `.github/workflows/ci.yml`, `.github/workflows/candidate.yml`, `.github/workflows/candidate-target.yml`, `.github/workflows/audit-gate.yml`
- write: `tools/ci_scope.py`, `tools/ci_superseded.py`, `tools/candidate_summary.py`, `tests/ci_scope_test.py`, `tests/ci_superseded_test.py`, `tests/candidate_summary_test.py`, `tests/ci_smoke_step_test.py`
- write: `src/gate_ci_superseded.rs`, `src/gate_candidate_summary.rs`, `src/ops/gate_ci_superseded.rs`, `src/ops/gate_candidate_summary.rs`
- write: `docs/design-review/appendix/operations/gate_ci_superseded.md`, `docs/design-review/appendix/operations/gate_candidate_summary.md`, `docs/design-review/appendix/operations/check.md`, `docs/ci-rc-ci-spec.md`
- write: `tests/workflow_ci_steps.rs`, `tests/audit_gate_cli.rs`, `tests/card/release_pr_three_os.rs`, `tests/test_area_layout.rs`, `tests/review_checklist_cli.rs`, `tests/fixtures/ci_superseded/`
- write: `src/main.rs`(새 gate 명령의 종료 코드 매핑), `tests/fixtures/state_folder_literals/allow.tsv`(지우는 테스트의 행)
- write: `tests/card/github_workflow_rules.rs`, `tests/card/github_yaml_read.rs`(선행 조각 테스트의 핀과 뮤턴트 후속), `docs/later.md`
- write: `tools/protected_checks.json`, `tools/review_checklist.json`, `docs/rule-history.md`
- write: `.moai/specs/SPEC-20261130-ci-python-removal/`
- write (line lease): `src/lib.rs`, `src/help.rs`, `tests/fixtures/help/*.txt`, `tools/repo_scans.json`
- forbidden: `.github/workflows/check-guard.yml`, `tools/check_guard.py`, `.github/workflows/moai-label-sync.yml`, `.github/workflows/release.yml`, `tools/local_check.sh`, `skills/**`

## Docs

- `moai` 에 `gate-ci-superseded`·`gate-candidate-summary` 두 명령이 더해져요(이 저장소의 CI 가 불러요). 운영 문서는 `docs/design-review/appendix/operations/` 의 두 파일이에요.
- CI 는 늘 전체 matrix 와 전체 검사를 해요. `docs/ci-rc-ci-spec.md` 를 고쳐요.

## Plan

1. 사용자 승인(tier 2).
2. 선행 두 가지를 확인해요: GitHub 설정 테스트 조각이 랜딩됐고(D-1), `ci.yml` 과 `docs/ci-rc-ci-spec.md` 를 잡고 있는 다른 카드(이름 `moai-cli` 제거 작업)가 놓았어요. 그 tip 에서 워크트리를 새로 만들고 줄 번호를 다시 읽어요. 선행 조각이 만든 Rust 설정 테스트가 이 조각이 바꾸는 문자열을 고정하면 Scope 의 write 에 그 파일을 더해요.
3. RED: `tests/workflow_ci_steps.rs` 를 써요. 워크플로의 `run:` 블록을 읽어 가짜 `gh` 와 실제 `jq` 로 돌려요. `tests/audit_gate_cli.rs` 의 `real_python3()` 는 "불리면 실패" 가짜로 바꿔요. `audit-gate.yml` 의 `jq` 는 `jq -r` 이어야 해요. `-r` 이 없으면 state 가 따옴표 붙은 `"pass"` 가 되어 통과한 head 에도 failure 가 올라가요. 값이 없으면 빈 줄이 되게 `// empty` 를 쓰고 `|| true` 를 남겨요.
4. `moai gate-ci-superseded`·`moai gate-candidate-summary` 를 더해요(도움말·운영 문서·게이트 목록 포함).
5. 워크플로를 바꾸고 7개 파일을 지우고 표·목록·문서·핀을 고쳐요(`rule-history.md` 의 지운 테스트 이름, `review_checklist.json`, `repo_scans.json` 의 `ci-scope-docs-paths` 규칙).
6. 낡아 보이는 `ci_scope_test.py` 두 사례(L851, L859-861 이 지금 `ci.yml` 글과 달라요. 실행하지 않았어요)는 그대로 옮기지 않고 지금 글에 맞춰 대응표에 적어요.
7. 새 guard 테스트마다 뮤턴트를 돌려 `guard-mutant:` 줄을 적고, fail-closed 위험 경로(깨진 입력, 읽기 실패)를 실제 단계 스크립트로 돌린 기록을 READY 에 적어요.
8. `moai check affected --card` 한 번.

로컬에서 확인할 수 없는 것(not_run 으로 적어요): 워크플로의 `if:`·`needs`·matrix 식 평가, token 권한, runner 의 `jq`·toolchain, 실제 API 응답, concurrency 취소, ruleset 의 필수 체크 이름. lane 은 push 하지 않아요.

## Risks

- `ci.yml` 과 `docs/ci-rc-ci-spec.md` 는 지금 다른 카드(번호는 카드 노트에 적었어요)가 잡고 있어요. 놓기 전에는 구현을 시작할 수 없고 줄 번호가 바뀔 수 있어요.
- `docs/design-review/appendix/operations/check.md` 는 검토 중인 다른 카드가 고쳤을 수 있어 구현 전 tip 에서 다시 읽어요.
- D-2: 일반 PR 도 macOS 까지 돌고 docs-only 커밋도 전체 검사를 해요. CI 사용 시간이 늘 수 있어요(얼마인지는 재지 않았어요).
- D-3: 저장소 전용 판정 두 개가 배포되는 `moai` 바이너리에 들어가요. `ci-verdict` 와 candidate Verdict job 에 toolchain 과 `cargo build` 가 생겨요. 두 job 은 push run 이 취소됐을 때와 `candidate/**` push 때만 돌아요.
- 새 테스트는 `jq` 가 필요해요. 이 Mac 에는 `/usr/bin/jq` 가 있고, runner 이미지 목록에도 있어요(읽기만). Unix 전용 테스트로 둬요.
- 이 head 가 배포 PR 에 들어가면 PR 본문에 `audit-tier: 2` 를 적어야 해요.
- 워크플로 변경은 다음 릴리스 PR 의 실제 run 에서 처음 확인돼요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 기본안: GitHub 설정 테스트 조각을 이 조각보다 먼저 해요. 다른 안: 그 테스트 이식을 이 SPEC 에 합쳐요 | `tests/github_assets_test.py` 가 이 조각이 바꾸는 워크플로 줄을 글로 고정하고 `candidate_summary.py` 를 import 해요. Python 파일은 고치지 않고 지우기만 해요. 먼저 하는 조각은 `ci.yml` 을 안 고쳐서 지금 막혀 있지 않아요. 앞서 정한 "CI 조각 먼저" 순서의 일부를 바꿔서 리더가 정해요 | 합치기로 하면 이 SPEC 의 범위와 인수 기준을 늘려 다시 승인받아요 |
| D-2 | 기본안: `ci_scope` 분류를 없애고 늘 전체 matrix 와 전체 검사를 해요. 다른 안: (가) `moai ci-scope` 를 job 마다 빌드해서 써요 (나) 그 명령이 든 릴리스 바이너리를 내려받아 써요 (다) `jq` 와 데이터 파일로 판정해요 | 분류는 일반 PR 과 docs-only 커밋에서만 일을 줄여요. `v2026.11.0` 대상 PR 은 2026-11-20 이후 없어요(`gh pr list`, 2026-11-30). (가) 는 `targets`(제한 5분, 빌드 없음)와 검사 job 의 앞부분에 빌드가 필요하고, (나) 는 릴리스가 한 번 먼저 나가야 하고, (다) 는 도구를 Rust 로 두라는 지시와 맞지 않아요. 없애면 게이트는 더 엄격해져요. 앞서 정한 docs-only 생략(#2527)과 플랫폼 matrix(#2554 U10)를 되돌리는 선택이라 사용자가 골라요 | 도구·테스트·워크플로를 git 에서 되살려요 |
| D-3 | 기본안: `ci_superseded` 와 `candidate_summary` 는 `moai` 명령으로 옮겨요. 다른 안: 워크플로 안의 `gh api`+`jq` 로 바꿔요 | 목록의 판정(inventory)과 리더 결정 8794 가 `moai` 명령이고, 사용자 지시는 Rust 로 바꾸는 거예요. `jq` 안은 빌드와 제품 명령이 늘지 않지만 판정 로직이 Rust 밖에 남아요. 이름이 `gate-` 로 시작하면 소스가 기존 보호(`src/gate*.rs`, `src/gate`, `src/ops/gate`) 아래라 `gate.rs` 와 skill 문서를 안 고쳐요. 명령 파일 두 개는 보호 목록에, 네 파일은 `checker-changes` 트리거에 더해요 | 명령을 지우고 단계를 되돌려요 |
| D-4 | `audit-gate.yml` 의 JSON 읽기는 `jq` 로 해요 | 필드 두 개를 꺼내는 셸 연결이에요. 이 job 이 빌드하는 `moai` 는 base 커밋이라 새 선택지를 넣어도 다음 릴리스까지 없어요 | 두 줄을 되돌려요 |
| D-5 | 기본안: `moai-label-sync.yml` 은 뒤 조각에서 해요. 다른 안: 지금 옮기거나 워크플로를 없애요 | `labels.yml` 은 `jq` 로 못 읽어요. `moai labels-apply` 는 PATCH 도 해서 만들기만 하는 이 워크플로와 같지 않아요. `labels-plan` 출력과 비교는 하지 않았어요 | 이 SPEC 은 그 파일을 건드리지 않아요 |
| D-6 | 지우는 `tools/ci_scope.py` 의 목록 항목(`gate.rs`, `protected_checks.json`, `checker-changes` 트리거)은 남겨요 | 게이트 목록을 줄이지 않아요. 항목의 파일이 있는지 보는 검사는 `protected_paths_one_list` 에 없어요(읽어 확인) | 항목을 지워요 |
| D-7 | 기본안: `review_checklist.json` 의 머지 차단 규칙 "docs/ 를 읽는 테스트는 `ci_scope.py` 에 deny" 를 지워요. 다른 안: 문구만 바꿔 남겨요 | D-2 를 고르면 docs-only 생략이 없어져 규칙이 지키는 것이 없어져요. 차단 규칙을 빼는 일이라 승인에 넣어요 | 규칙 한 줄을 되살려요 |
| D-8 | SPEC 하나, 랜딩 한 번이에요. 다른 안: `audit-gate.yml` 만 다루는 SPEC 을 먼저 나눠요(`parent` 로 연결) | `internal/sdd.md` 1항: "One SPEC = one branch … = one landing". `audit-gate.yml` 만 D-1 과 `ci.yml` 보유자를 안 기다려요. 나누면 먼저 갈 수 있지만 승인이 두 번이에요 | SPEC 을 나눠 다시 승인받아요 |
| D-9 | D-2 기본안이면 "Check set" 의 `docs-only` 분기를 닿지 않는 코드로 남기고, `tests/local_check_test.py` 를 지우는 마지막 조각에서 같이 지워요 | 그 Python 테스트가 분기 글을 고정하고, Python 파일은 고치지 않아요 | 그 테스트를 이 조각에서 지우고 보호를 옮기면 분기도 지울 수 있어요 |

## Interview

- Q1: Python 을 남길 수 있나요? → A: "tools나 python 코드 모두 제거하고 rust로 변경해라"(사용자 지시 2026-11-24T22:15:56Z, 카드 노트 8794). 예외 목록 없이 모두 옮겨요(사용자 결정, 카드 노트 6285).
- Q2: `check-guard.yml` 을 이 조각에 넣나요? → A: 빼거나 HOLD 로 적어요. D6 은 사용자 몫이에요(리더 2026-11-30).
- Q3: 조각 순서는? → A: CI 조각을 설치·배포·GitHub 설정·마지막 조각보다 먼저 해요(리더 결정, 카드 노트 11560). GitHub 설정 조각과의 순서만 카드 노트 11580 에서 바뀌었어요(Q4).
- Q4: GitHub 설정 테스트가 CI 조각의 줄을 고정해요. 순서를 어떻게 하나요(D-1)? → A: GitHub 설정 조각을 먼저 해요(리더 결정, 카드 노트 11580).
- Q5: 분류기(`ci_scope`)를 없애나요, 옮기나요(D-2)? → A: "분류 없애기 (추천)"(사용자 선택, 카드 노트 11580).
- Q6: 두 판정 도구는 `moai` 명령인가요, 워크플로 `jq` 인가요(D-3)? → A: "moai 명령으로 (추천)", 이름은 `gate-*` 예요(사용자 선택, 카드 노트 11580).
- Q7: label 동기화 워크플로와 검토 목록의 차단 규칙(D-5, D-7)은 기본안대로 하나요? → A: "이번엔 안 바꾸기 (추천)", "D-2 따라 지우기 (추천)"(사용자 선택, 카드 노트 11580).
- Q8: 닿지 않는 `docs-only` 분기(D-9)는 어떻게 하나요? → A: "남겨두고 마지막 조각에서 지우기 (추천)"(사용자 선택, 카드 노트 11580).

## Result

### 바뀐 것

- `moai gate-ci-superseded`·`moai gate-candidate-summary` 두 명령을 더했어요. 워크플로 단계는 빌드한 바이너리를 바로 불러요. 요약은 명령이 `GITHUB_STEP_SUMMARY` 에, `state=` 는 `GITHUB_OUTPUT` 에 직접 덧붙여요.
- `ci.yml` 은 분류 분기와 "Scope" 단계를 없앴고 `check`·`windows-build` job 의 `env` 에 `CI_SCOPE: full` 을 뒀어요. `audit-gate.yml` 은 `jq -rs` 로 읽어요.
- 표의 파일 7개를 지우고 목록·핀·문서를 고쳤어요. `review_checklist.json` 의 `test-reads-docs` 규칙은 D-7 대로 지웠어요.
- `tools/repo_scans.json` 에서 `ci-scope-docs-paths` 규칙을 지우고, `tests/workflow_ci_steps.rs` 가 읽는 파일이 바뀌면 그 테스트를 고르는 `reads-workflow-ci-steps` 행을 더했어요.

### 인수 기준

head `e23ef30d22db8020f08f65caa9b46607f601d679`(두 번째 수리 뒤, base 는 NeXT `bfb7d7e8b388`)에서 SPEC 의 verify 명령을 적힌 대로(heavy 슬롯 안에서) 돌렸어요. 이 head 뒤의 커밋은 이 문서만 바꿔요. 앞선 head 두 개의 실패와 수리는 이래요: `e3f92a5fd6` 의 카드 체크 FAIL 은 `afb85227d8` 에서 `clean_env` 로 바꿔 고쳤고, 리뷰 FAIL 은 아래 "두 번째 수리" 예요.

- AC-1: met — `git ls-files` 의 출력이 비었어요.
- AC-2: met — 남는 줄은 `setup-python`·PyYAML 설치와 주석이에요.
- AC-3: met — exit 0, 14 passed.
- AC-4: met — exit 0, 7 passed.
- AC-5: met — exit 0, 17 passed.
- AC-6: met — exit 0, 18 passed.
- AC-7: met — exit 0, 14 passed. 대응표는 아래에 있어요.
- AC-8: met — exit 0, 9 passed.
- AC-9: met — base `bfb7d7e8b388` 부터의 diff 가 비었어요.
- AC-10: met — exit 0, 79 passed.
- AC-11: met — 판정 근거는 이 문서 커밋을 head 로 돌린 카드 체크의 `summary.txt` 이고 READY 노트에 그대로 적어요. 그 노트에 `result=PASS` 가 없으면 이 줄은 성립하지 않아요.

가짜 `gh`·`moai` 로 돌린 것이고, GitHub runner 에서의 워크플로 실행(`if:`·`needs`·matrix 식, token 권한, runner 의 `jq`·toolchain, 실제 API 응답)은 not_run 이에요.

### 두 번째 수리

- 리뷰 FAIL: `ci.yml` 의 `targets` job 출력 `matrix: ${{ steps.decide.outputs.matrix }}` 를 지키던 단정이 Rust 에 없었어요. `rc_ci_hands_the_decided_matrix_from_targets_to_check` 를 더했어요.
- 대응표를 지운 파일과 다시 대조해 둘을 더 고쳤어요: smoke 단계 뒤의 단계가 검사 스크립트를 `bash tools/local_check.sh` 가 아닌 꼴로 불러도 거절해요. `ci_scope` 표의 행 둘(`aggregate_ci_name_and_needs_unchanged`, `decide_script_classifies_only_pull_requests`)에 남는 보호를 적었어요. 후보 12·superseded 13 사례는 빠진 단정을 찾지 못했어요(읽어 대조).
- `audit-gate.yml` 은 NUL 바이트가 든 답, BOM 으로 시작하는 답, UTF-8 이 아닌 답을 failure 로 올려요. NUL 사례는 고치기 전 단계 스크립트에서 `state=success` 로 올라가는 것을 테스트로 확인했어요(exit 100).

### 삭제 테스트 대응표

`W` 는 `tests/workflow_ci_steps.rs`, `R` 은 `tests/card/release_pr_three_os.rs`, `G` 는 `tests/card/github_workflow_rules.rs` 예요.

`tests/ci_superseded_test.py` (13):

| Python 사례 | Rust 테스트 (W) |
| --- | --- |
| every_leg_of_every_target_passed_but_one_wait_is_superseded | superseded_one_wait_among_passed_legs_is_superseded |
| a_failed_leg_beside_the_superseded_one_fails | superseded_a_failed_leg_beside_the_wait_fails |
| a_wait_with_the_target_only_group_fails | superseded_a_wait_with_the_target_only_group_fails |
| a_cancel_for_any_other_reason_fails | superseded_a_cancel_for_any_other_reason_fails |
| a_cancelled_job_that_started_fails | superseded_a_cancelled_job_that_started_fails |
| only_a_macos_target_can_be_superseded | superseded_only_a_macos_target_can_be_superseded |
| only_a_push_run_can_be_superseded | superseded_only_a_push_run_can_be_superseded |
| the_aggregate_result_must_be_cancelled | superseded_the_matrix_result_must_be_cancelled |
| no_target_or_no_superseded_target_fails | superseded_no_target_or_no_replaced_wait_fails |
| unreadable_jobs_fail_instead_of_raising | superseded_unreadable_job_entries_fail_instead_of_crashing |
| the_state_line_goes_to_the_step_output | superseded_the_state_line_is_appended_to_the_step_output |
| the_read_is_attempt_scoped_and_annotations_are_read_only_for_cancelled_targets | superseded_the_read_is_scoped_to_the_attempt_and_reads_cancelled_targets_only |
| a_failed_read_writes_no_state_and_exits_2 | superseded_a_failed_read_writes_no_state |

`tests/candidate_summary_test.py` (12):

| Python 사례 | Rust 테스트 (W) |
| --- | --- |
| three_targets_on_the_pinned_sha_with_tests_run_pass | candidate_three_targets_on_the_pinned_commit_pass |
| a_missing_target_fails | candidate_a_missing_target_fails |
| any_result_other_than_success_fails | candidate_a_result_other_than_success_fails |
| a_target_that_checked_out_another_sha_fails | candidate_a_target_on_another_commit_fails |
| zero_or_unreadable_tests_never_pass_windows_included | candidate_zero_or_unreadable_test_counts_never_pass |
| passed_must_equal_run | candidate_passed_must_equal_run |
| skipped_is_reported_and_may_be_zero | candidate_skipped_is_reported_and_may_be_zero |
| the_pin_job_must_agree_with_the_expected_sha | candidate_the_pin_job_must_agree_with_the_runs_commit |
| a_malformed_expected_sha_fails | candidate_a_malformed_run_commit_fails |
| unknown_shapes_fail_instead_of_raising | candidate_unknown_shapes_fail_instead_of_crashing |
| cli_exit_code_follows_the_verdict | candidate_the_exit_follows_the_verdict |
| cli_without_inputs_fails_closed | candidate_missing_or_unreadable_inputs_fail_closed |

`tests/ci_smoke_step_test.py` (16). 지운 파일은 빌드 대상을 `moai-cli` 로 적고 있어서 지금 `ci.yml`(`moai`)과 달랐어요(실행하지 않았어요). Rust 테스트는 지금 글에 맞췄어요.

| Python 사례 | Rust 테스트 (W) |
| --- | --- |
| a_whole_step_has_no_problem, the_check_job_runs_the_smoke_harness_for_install_and_update | smoke_the_check_job_runs_the_harness_for_install_and_update |
| a_workflow_without_the_step_says_so_and_nothing_else | smoke_a_workflow_without_the_step_says_so_and_nothing_else |
| the_step_in_another_job_is_not_the_check_job_step | smoke_the_step_in_another_job_is_not_the_check_job_step |
| the_step_before_check_set_is_refused | smoke_the_step_before_the_check_set_is_refused |
| the_place_is_read_by_order_not_by_one_name | smoke_the_place_is_read_by_order_not_by_one_name |
| continue_on_error_is_refused | smoke_continue_on_error_is_refused |
| each_missing_part_is_named, failing_exit_needs_the_exit_and_the_flag | smoke_each_missing_part_is_named |
| the_build_after_the_harness_is_refused | smoke_the_build_after_the_harness_is_refused |
| the_smoke_step_comes_after_the_dependency_cache | smoke_the_step_comes_after_the_dependency_cache |
| both_pass_exits_zero | smoke_both_areas_passing_exits_zero |
| a_failing_first_area_still_runs_the_second_and_exits_one | smoke_a_failing_first_area_still_runs_the_second_and_exits_one |
| a_failing_second_area_exits_one | smoke_a_failing_second_area_exits_one |
| both_failing_exits_one | smoke_both_areas_failing_exits_one |
| a_break_exit_or_continue_on_error_would_be_seen | smoke_a_break_after_a_failure_is_seen_by_the_run |

`tests/ci_scope_test.py` (47):

| Python 사례 (묶음, 수) | 대응 |
| --- | --- |
| CiScopeTest: all_docs_is_docs_only, one_src_file_is_full, exact_deny_files_are_full, e2e_receipts_prefix_is_full, space_applied_record_alone_is_full, design_review_fixes_prefix_is_full, non_doc_suffix_is_full, rename_from_src_is_full, docs_deletion_only_is_docs_only, reports_path_is_docs_only, empty_input_is_full, single_blank_line_is_full, garbage_input_is_full, script_exit_zero_and_json, script_src_file_full (15) | 버렸어요: 분류기를 없앴어요(D-2). 늘 전체 검사라는 보호는 W `scope_*` 와 G `every_full_scope_job_sets_the_scope_and_keeps_the_diff_base` |
| MainExceptionPathTest: internal_error_fails_safe_to_full (1) | 버렸어요(D-2) |
| DocumentationDriftTest: fragmented_docs_paths_are_denied, every_referenced_docs_path_is_denied (2) | 버렸어요: deny 목록이 없어요(D-2, D-7) |
| CiScopePlatformTest: platform_sensitive_paths_need_macos, non_platform_paths_stay_linux_only, platform_prefix_does_not_leak_outside_the_family, empty_input_needs_macos, unusable_path_fails_safe_to_macos, json_carries_platform_keys, internal_error_fails_safe_to_macos, historical_failed_merge_file_lists (8) | 버렸어요: 모든 실행에 macOS 가 있어요(D-2). R `an_ordinary_pull_request_gets_the_full_matrix_and_no_windows_flag` |
| WorkflowContractTest: scope_steps_pass_rename_sources (1) | 버렸어요: diff 로 범위를 정하는 단계가 없어요 |
| CiDecideScriptTest: push_and_dispatch_get_the_full_matrix (1) | R `push_and_dispatch_keep_the_full_matrix` |
| CiDecideScriptTest: a_platform_sensitive_pr_gets_macos, a_plain_pr_stays_linux_only, a_broken_classifier_falls_back_to_the_full_matrix, a_truncated_files_api_answer_falls_back_to_the_full_matrix, an_empty_files_api_answer_falls_back_to_the_full_matrix, a_broken_files_api_falls_back_to_the_full_matrix, a_rename_serves_both_paths_from_the_jq, the_truncation_guard_counts_api_items_not_path_lines, a_failed_files_call_falls_back_in_the_runner_shell, a_failed_item_count_call_falls_back_in_the_runner_shell, a_failed_total_call_falls_back_in_the_runner_shell (11) | 버렸어요: PR 은 늘 전체 matrix 이고 API 를 부르지 않아요. R `an_ordinary_pull_request_gets_the_full_matrix_and_no_windows_flag`, W `scope_the_targets_job_asks_no_classifier` |
| CiWorkflowMatrixContractTest: targets_job_decides_the_matrix, check_consumes_the_targets_output, full_matrix_literal_lives_in_targets (3) | G `rc_ci_hands_the_decided_matrix_from_targets_to_check`(job 출력 `matrix` 가 decide 단계 출력, 그 출력을 읽는 곳 1번, 전체 목록 1번), `rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg`(`include` 식과 전체 목록 내용), `rc_ci_runs_the_supported_targets_and_fails_when_any_fails`(`needs: [targets]`). 버렸어요: `macos_needed` 라는 글(D-2) |
| CiWorkflowMatrixContractTest: aggregate_ci_name_and_needs_unchanged (1) | G `rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch`(`ci` job 이름), `rc_ci_runs_the_supported_targets_and_fails_when_any_fails`, `rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict`. 지운 사례의 `needs` 는 지금 글보다 낡았어요 |
| CiWorkflowMatrixContractTest: windows_build_still_push_only (1) | G `rc_ci_moves_the_full_matrix_after_merge_without_cancelling_it`, R `the_build_job_runs_on_a_release_pull_request_and_as_before_after_a_merge`. 지운 사례의 `if` 는 지금 글보다 낡았어요 |
| CiWorkflowMatrixContractTest: targets_paths_come_from_the_files_api (1) | 버렸어요: 경로를 읽지 않아요 |
| CiWorkflowMatrixContractTest: decide_script_classifies_only_pull_requests (1) | 분류는 버렸어요. 남는 보호: R `push_and_dispatch_keep_the_full_matrix`(이벤트가 release 판정을 갈라요), G `ci_targets_decide_scope_from_the_base_commit_pinned_text`(`github.event_name`), G `rc_ci_hands_the_decided_matrix_from_targets_to_check`(`targets` 가 base 커밋을 체크아웃) |
| CiWorkflowMatrixContractTest: decide_script_pins_its_fail_safe_branches (1) | G `ci_targets_decide_scope_from_the_base_commit_pinned_text`: `matrix` 대입은 `matrix="$full"` 하나뿐이에요 |

### 지운 스크립트와 다른 점

- 후보 요약은 신뢰하지 않는 값에서 출력 가능한 ASCII 가 아닌 글자와 `|` 를 `?` 로 바꿔요(Python `isprintable` 보다 엄격해요).
- 후보 요약은 문자열이 아닌 값을 JSON 표기로 적어요(Python 은 `True`·`{'a': 1}` 같은 Python 표기). 판정은 같아요.
- superseded: 라이브 API 답의 job 이 객체가 아니거나 이름이 문자열이 아니면 종료 2 예요(Python 은 비정상 종료). 정수가 아닌 job id 도 종료 2 예요. `--jobs-file` 의 같은 입력은 `state=fail`, 종료 0 이에요.
- `--jobs-file` 의 `NaN` 같은 JSON 이 아닌 값은 읽기 실패예요.
- `audit-gate.yml` 은 `ok` 가 JSON `true` 이고 문서가 정확히 하나일 때만 state 를 읽어요. NUL 바이트가 있거나 BOM 으로 시작하거나 UTF-8 이 아닌 답은 `jq` 에 넘기지 않고 failure 예요(`jq` 만으로는 셋 다 pass 가 읽혀요).
- 후보 판정이 FAIL 이면 `moai` 의 실패 봉투 메시지에 Markdown 이 담겨요.
- API 는 `gh api -X GET -i <url>` 꼴로 읽어요(`GhTransport`).
