---
id: SPEC-20261129-manifest-python-removal
title: "The manifest and build-folder Python tools and their tests are removed, and self_check runs no Python"
status: approved
revision: 2
created: 2026-11-29
approval:
  by: user
  at: 2026-11-29
  basis: "개정 2: 카드 결정 노트 11495(리더 기록, 시각 정정 노트 11498): 사용자가 리더 세션의 질문 도구로 직접 \"SPEC 고쳐 범위에 넣기 (추천)\"을 골랐고, 그 설명에 이 선택을 개정의 승인으로 기록하고 레인이 승인 블록을 옮겨 적는다고 적혀 있었어요. 사용자가 고른 것은 노트에 적힌 변경 설명이고, 개정 2 본문은 그 뒤 레인이 적었어요(개정 번호, Interview Q4, Non-goals 한 줄, Scope write 한 줄). 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요. approval_digest 는 요구·인수 기준·forbidden·Decisions 만 덮어서 개정 1 과 같은 값이에요. 개정 1 의 승인: 카드 결정 노트 11436(리더 기록, 2026-11-29T10:39:15Z), 질문 1 \"승인 (추천)\"(head 03ac16eb98, digest sha256:6399992865ee…), 질문 2(D-2) \"남기고 Python만 빼기 (추천)\"."
  digest: "sha256:450487aeec04bfb5ecceedf0d192a8f77b3901fe73fa71542f23b8f6fcfada28"
---

# The manifest and build-folder Python tools and their tests are removed, and self_check runs no Python

## Intent

사용자 지시(2026-11-24T22:15:56Z, 카드 노트)는 `tools` 와 Python 코드를 지우고 Rust 로 바꾸는 거예요. 앞 조각(`SPEC-20261129-skill-manifest-command`)이 `moai skill-manifest check|write` 를 만들고 매니페스트 도구의 보호를 Rust 테스트로 옮겼어요. 이 조각은 그다음이에요: Python 파일 7개를 지우고, `tools/self_check.sh` 에서 Python 을 걷고, 지워지는 파일을 부르던 곳을 고쳐요.

지우는 일과 게이트 파일을 바꾸는 일이라 tier 2 예요. 사용자가 승인하기 전에는 구현하지 않아요.

### 지우는 파일

| 파일 | 지우는 이유 | 대신하는 것 |
| --- | --- | --- |
| `tools/source_manifest.py` | 같은 일을 하는 `moai` 명령이 있어요 | `moai skill-manifest check|write` |
| `tests/source_manifest_test.py` | 지우는 도구의 테스트예요 | `tests/skill_manifest_cli.rs`, `tests/source_manifest_facts.rs`, `tests/manifest_merge_driver_cli.rs`(대응표는 앞 조각 SPEC 의 Result) |
| `tests/prop_manifest_test.py` | 지우는 도구의 속성 테스트예요 | `manifest_merge::tests::render_is_stable_under_any_entry_order_and_its_own_output` |
| `tools/build_folder.py` | 부르는 곳이 없어요(스크립트에는 주석만 남았어요). 흐름은 워크트리의 `target/` 을 써요 | `env` 는 `moai lane-env`. `clean`·`seed`·`remove` 는 옮기지 않아요 |
| `tests/build_folder_test.py` | 지우는 도구의 테스트(42개)예요 | `env` 의 이름 규칙은 `tests/lane_env_cli.rs`. 검사 스크립트의 `CARGO_INCREMENTAL=0` 단정만 새 Rust 테스트로 옮겨요 |
| `tests/agents_local_build_folder_test.py` | 5개 가운데 `CLAUDE.md` 의 check set 블록과 `- Build folders:` 줄을 읽는 2개는 그 줄이 tip 에 없어서 지금은 통과할 수 없어 보여요(글을 읽어 판단했고 실행하지 않았어요) | 나머지 3개는 아직 맞아서 새 Rust 테스트로 옮겨요: `CLAUDE.md` 에 `CARGO_TARGET_DIR=/tmp/` 가 없고, `docs/lane-loop-contract.md` 의 빌드 폴더 줄이 있고, how-to 문서 셋(`protocol-v1`, `message-test-isolation`, `e2e-matrix`)의 `sh` 블록이 `CARGO_TARGET_DIR` 를 정하지 않아요. 앞의 2개 대신 `CLAUDE.md` 의 지금 문장(`do not set` `CARGO_TARGET_DIR`)을 읽어요 |
| `tests/self_check_test.py` | `self_check.sh` 의 Python 항목을 고정해서, 스크립트를 바꾸면 고쳐야 하는데 이 프로젝트에서는 Python 을 쓰지 않아요 | `tests/self_check_script.rs`(새 파일) |

### `tools/self_check.sh` 를 바꾸는 방법

- `manifest` 항목: `python3 -I tools/source_manifest.py check` → `cargo run --offline --locked --quiet --bin moai -- skill-manifest check`. 항목의 전제 파일은 `skills/moai/SKILL.md` 예요. 지금처럼 도구 파일을 전제로 두면 도구를 지운 뒤 항목이 `skip` 되고, 매니페스트를 전제로 두면 매니페스트가 없을 때 `skip` 돼요. 설치된 `moai` 가 아니라 검사하는 트리에서 빌드해요. `--pre-ready` 와 일반 실행 두 곳을 모두 바꾸고, 빌드가 필요하므로 무게는 `heavy`(cargo 슬롯)예요. 슬롯이 거절하면 `not_run` 이고 마지막 줄은 `pass` 가 아니에요.
- 매니페스트가 없으면 `skill-manifest check` 는 오류로 끝나요(코드로 확인). 이 경우를 고정하는 테스트가 아직 없어서 `tests/skill_manifest_cli.rs` 에 한 개를 더해요.
- `--pre-ready` 의 `py-source-manifest` → `cargo test --offline --locked --test skill_manifest_cli --test source_manifest_facts`.
- `--pre-ready` 의 `py-repo-scans` → `cargo test --offline --locked --test repo_scans_table`. 전제 파일 `tests/repo_scans_test.py` 가 이미 없어서 지금은 `skip` 돼요. 빠져 있던 확인을 되살려요.
- `python` 항목, `--full-python`, Python 슬롯과 그 환경 변수를 없애요.
- 나머지 항목(`bin-moai`, `bin-moai-cli`, `clippy`, `fmt`, `fmt-ops`, `git-env-scrub`, `home-isolation`, `ac-command-lint`, `package-inspect`, `package-size`, `diff-check`, `spec-check`, `skill-package`)과 마지막 줄·종료 코드의 약속은 그대로예요.

### `tools/repo_scans.json` 을 바꾸는 방법

- 규칙 `source-manifest-tool-output`: `tests` 에서 Python 항목을, `checks` 에서 `python3 -m unittest tests.source_manifest_test` 를 빼요. `rules` 에서 지우는 두 파일을 빼고 `src/skill_manifest.rs`, `src/manifest_merge.rs` 를 넣어요. `test_targets` 의 `source_manifest_facts` 와 `scope`(`skills/moai/`)는 그대로예요. `rejects` 문장은 `moai skill-manifest write` 를 말해요.
- 읽기 스캔의 `prefix` 줄 `tools/build_folder.py`, `tools/source_manifest.py` 를 빼요.
- 다른 규칙의 조건과 범위는 바꾸지 않아요.

### 게이트가 약해지지 않는 근거

- 병합·배포 게이트(`tools/local_check.sh` 의 단계, `.github/workflows/**`, `src/gate.rs`, `tools/protected_checks.json`)는 그대로예요. `local_check.sh` 는 `tools/build_folder.py` 를 말하는 빌드 폴더 주석만 바꿔요.
- 남는 Python 은 지우는 파일에 기대지 않아요: `git grep -E "source_manifest|build_folder|self_check|full-python|py-source-manifest" -- "*.py"` 를 지우는 7개를 빼고 돌려 결과가 없었어요(이름으로 찾은 범위예요). `.github/**` 와 `tests/areas.toml` 에도 그 파일 이름이 없고, `src/gate.rs` 와 `tools/protected_checks.json` 의 `tools/self_check.sh` 보호 줄은 파일이 남으므로 그대로예요.
- 줄어드는 것 하나: `self_check.sh` 의 일반 실행은 지금 바뀐 `tests/*_test.py` 를 `python` 항목으로 돌려요. 이 항목을 없애면 이 스크립트는 남은 Python 테스트를 더는 돌리지 않아요. CI 의 `unittest discover`(`tools/local_check.sh`)는 그대로 돌려요. 승인할 때 이 점을 봐 주세요.
- `moai check affected` 는 지금도 Python 을 돌리지 않아요(`no_step_runs_python_or_builds_the_binary_by_itself`). 바뀌지 않아요.
- 매니페스트 확인은 남아요: `self_check.sh` 의 `manifest` 항목, 스킬을 바꾼 범위에서 도는 `source_manifest_facts`, `tests/skill_manifest_cli.rs`.
- CI 의 `unittest discover` 에서는 지운 테스트 5개 파일이 빠져요(`source_manifest_test`, `prop_manifest_test`, `build_folder_test`, `agents_local_build_folder_test`, `self_check_test`). 아직 맞는 보호는 위 표의 Rust 테스트가 받고, 구현의 Result 에 사례별 대응표를 적어요.
- 옮기지 않는 사례: 없어지는 기능의 테스트(build_folder 의 `clean`·`seed`·`remove`, `self_check.sh` 의 Python 항목·Python 슬롯), 그리고 이미 본문에 없는 말을 고정하는 `self_check_test.py` 의 `SkillDocsNameThePythonSlotTest` 와 `test_the_reference_names_the_runner_and_every_item`(스킬 `self-check.md` 에 `self_check`·`--pre-ready`·`python slot` 이 없어요. 글을 읽어 확인했고 실행하지 않았어요).

## Interview

- Q1: `tools/build_folder.py` 는 `moai` 명령으로 옮기나요? → A: 옮기지 않고 지워요(리더 결정 2026-11-29, 카드 노트 11417 의 답). `env` 의 일은 `moai lane-env` 가 하고, `clean`·`seed`·`remove` 는 더 쓰지 않는 `~/.moai/build/` 용이에요.
- Q2: CI(`.github/workflows/**`)의 Python 도 이 조각에서 걷나요? → A: 아니에요. 따로 해요(리더 2026-11-29).
- Q3: `tools/self_check.sh` 를 고칠까요, 폐기할까요? → A: 남기고 Python 만 빼요(D-2 의 기본안). 사용자가 2026-11-29 에 직접 골랐어요(카드 결정 노트 11436). 폐기는 하지 않아요.
- Q4: 조각 1b에서 지운 테스트 두 개의 이름이 `docs/rule-history.md` 의 `pins:` 에 남아 `rule_history_guard` 가 실패해요. 이 파일은 승인 SPEC 범위 밖인데 어떻게 할까요? → A: "SPEC 고쳐 범위에 넣기 (추천)". 고른 답의 설명: "SPEC을 개정해 수정 범위에 docs/rule-history.md를 넣고 지운 테스트 두 이름만 빼요. 같은 일을 하는 테스트 파일의 주석 한 줄(tests/optimize_plan_cli.rs:859)도 함께 고쳐요. 이번 질문에서 고르시면 그 개정의 승인으로 기록하고, 레인이 승인 블록을 옮겨 적어요." 사용자가 리더 세션의 질문 도구에서 직접 골랐어요(카드 결정 노트 11495, 시각 정정 11498).

## Non-goals

- `.github/**`, `tools/local_check.sh` 의 단계, `tools/ci_scope.py`, `tools/check_guard.py`, `tools/protected_checks.json`, `src/gate.rs` 를 바꾸지 않아요(`local_check.sh` 는 빌드 폴더 주석만).
- 남는 다른 Python 파일(`mutate`, `smoke`, `check_guard`, `ci_scope`, GitHub 설정 테스트 등)은 다음 조각들이에요.
- `~/.moai/build/` 의 남은 폴더를 지우지 않아요.
- 배포 스킬 글(`skills/**`)을 바꾸지 않아요.
- 과거 SPEC, `docs/rule-history.md`, `docs/claude-md-rule-provenance.md` 의 기록 문장은 고치지 않아요. `docs/rule-history.md` 에서 바꾸는 것은 `pins:` 칸 두 줄(L63, L64)에서 지운 테스트 두 이름 `build_folder_test.py`, `agents_local_build_folder_test.py` 를 빼는 것뿐이에요(개정 2).

## Requirements

- REQ-1: The repository shall track none of the seven Python files of the removal table.
- REQ-2: The `manifest` item of `tools/self_check.sh` shall check the skill source manifest with `skill-manifest check` built from the checked tree.
- REQ-3: If the skill package is present and its manifest is missing or stale, then the `manifest` item of `tools/self_check.sh` shall fail.
- REQ-4: The script `tools/self_check.sh` shall run no Python in any of its modes.
- REQ-5: The Rust tests shall hold every protection of the deleted tests that still applies after this change.
- REQ-6: The live files of the repository shall name no deleted file as a file that exists, apart from records and fixture strings.
- REQ-7: The change shall leave the gate files `.github/**`, `tools/protected_checks.json`, `tools/ci_scope.py`, `tools/check_guard.py`, `src/gate.rs` and the steps of `tools/local_check.sh` as they are.

## Acceptance

- AC-1 (REQ-1): 지운 7개 경로에 대해 아무것도 나오지 않아요.
  verify: `git ls-files tools/source_manifest.py tools/build_folder.py tests/source_manifest_test.py tests/prop_manifest_test.py tests/build_folder_test.py tests/agents_local_build_folder_test.py tests/self_check_test.py`
- AC-2 (REQ-2, REQ-3): 스크립트를 임시 저장소와 가짜 `cargo` 로 돌려, `manifest` 항목이 그 명령을 부르고, 명령이 실패하면(매니페스트가 낡음·없음) 마지막 줄이 `fail` 이며, 매니페스트가 없어도 `skip` 이 아니며, cargo 슬롯이 거절하면 `not_run` 이에요.
  verify: `cargo nextest run --locked --offline --test self_check_script -E 'test(/^manifest_/)'`
- AC-3 (REQ-4): 세 가지 호출(기본, `--pre-ready`, 모르는 인자 `--full-python`)에서 `python3` 가 한 번도 불리지 않고, `--full-python` 은 사용법 오류(종료 2)예요.
  verify: `cargo nextest run --locked --offline --test self_check_script -E 'test(/^no_python_/)'`
- AC-4 (REQ-5): 항목 순서·한 줄씩 보고·실패해도 계속·65536 바이트 경계·`skip`·`dry-run`·`dirty`·`fmt-ops`·`diff-check`·cargo 슬롯 거절은 not_run·`--pre-ready`·검사 스크립트의 `CARGO_INCREMENTAL=0`·검사 스크립트와 문서가 `CARGO_TARGET_DIR` 를 정하지 않기를 Rust 테스트가 확인해요.
  verify: `cargo nextest run --locked --offline --test self_check_script`
- AC-5 (REQ-6): 표·인용 목록·허용 목록·검토 목록의 테스트가 통과해요.
  verify: `cargo nextest run --locked --offline --test repo_scans_table --test skill_text_citations --test cli_text_citations --test state_folder_literal_scan --test review_checklist_cli --test protected_paths_one_list`
- AC-6 (REQ-6): 살아 있는 파일 가운데 지운 도구를 부르라고 말하는 곳이 없어요.
  verify: manual: `git grep -n -E "tools/(source_manifest|build_folder)\.py" -- . ':!.moai/specs'` 의 줄을 읽어, 남는 줄이 기록·픽스처 문자열뿐인지 확인해요.
- AC-7 (REQ-7): 게이트 파일의 diff 가 비어 있고 `local_check.sh` 는 빌드 폴더 주석만 달라요.
  verify: manual: `git diff <base>..<head> -- .github tools/protected_checks.json tools/ci_scope.py tools/check_guard.py src/gate.rs tools/local_check.sh`
- AC-8 (REQ-1): 최종 head 의 카드 체크 결과가 PASS 예요.
  verify: manual: `moai check affected --card <base>..<head>` 의 `summary.txt`.
- AC-9 (REQ-3): 매니페스트 파일이 없는 패키지에서 `moai skill-manifest check` 가 0 이 아닌 코드로 끝나고 아무 파일도 쓰지 않아요.
  verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(/^check_without_a_manifest/)'`

## Scope

- write: `tools/source_manifest.py`, `tools/build_folder.py`, `tests/source_manifest_test.py`, `tests/prop_manifest_test.py`, `tests/build_folder_test.py`, `tests/agents_local_build_folder_test.py`, `tests/self_check_test.py`
- write: `tools/self_check.sh`, `tools/local_check.sh`, `tools/review_checklist.json`, `tests/self_check_script.rs`, `tests/skill_manifest_cli.rs`
- write: `docs/ci-rc-ci-spec.md`, `docs/design-review/appendix/operations/manifest_merge_driver.md`, `docs/design-review/appendix/operations/skill_manifest.md`
- write: `tests/skill_text_citations.rs`, `tests/cli_text_citations.rs`, `tests/fixtures/state_folder_literals/allow.tsv`
- write: `tests/agent_defs_package.rs`, `tests/manifest_merge_driver_cli.rs`, `tests/source_manifest_facts.rs`, `src/lane_env.rs`, `src/optimize.rs`
- write: `tools/repo_scans.json`, `tests/areas.toml`
- write: `docs/rule-history.md`, `tests/optimize_plan_cli.rs`
- write: `.moai/specs/SPEC-20261129-manifest-python-removal/`
- forbidden: `.github/**`, `tools/protected_checks.json`, `tools/ci_scope.py`, `tools/check_guard.py`, `src/gate.rs`, `skills/**`

## Plan

1. 사용자 승인. tier 2 예요(`tools/self_check.sh`, `tools/repo_scans.json`, `tools/review_checklist.json` 은 보호 목록에 있어요).
2. 앞 조각이 랜딩돼 `moai skill-manifest` 와 `tests/skill_manifest_cli.rs` 가 들어간 tip 에서 워크트리를 만들어요. 쓰기 범위의 첫 줄 7개는 삭제이고, `local_check.sh` 는 빌드 폴더 주석만, `review_checklist.json` 은 매니페스트 충돌 항목의 명령만, `agent_defs_package.rs`·`manifest_merge_driver_cli.rs`·`source_manifest_facts.rs`·`lane_env.rs`·`optimize.rs` 는 주석만 바꿔요. `tools/repo_scans.json` 과 `tests/areas.toml` 은 공유 파일이라 줄 리스로 써요(`areas.toml` 은 새 테스트 파일에 필요할 때만).
3. RED: `tests/self_check_script.rs` 를 써요. 새 동작을 읽는 테스트(`manifest_`, `no_python_`)는 지금 스크립트에서 실패해야 해요. 옮기는 테스트는 지금도 통과해야 해요.
4. `self_check.sh` 를 고치고, 파일을 지우고, 표·목록·문서를 고쳐요.
5. 새 guard 테스트마다 뮤턴트를 돌려 READY 에 `guard-mutant:` 줄을 적어요.
6. `moai check affected --card` 한 번.

## Risks

- `~/.moai/build/` 에 남은 옛 폴더를 지우는 명령이 없어져요. `moai optimize-plan` 은 계속 보고만 해요. 지우려면 사용자가 손으로 해요.
- `tools/repo_scans.json`, `tools/self_check.sh`, `tools/review_checklist.json` 을 바꾼 head 가 배포 PR 에 들어가면 PR 본문에 `audit-tier: 2` 를 적어야 해요(`tools/protected_checks.json`, check-guard).
- `self_check.sh` 의 테스트를 Rust 로 옮기는 양이 커요(원본 65개 가운데 Python 항목·문서 고정을 뺀 40여 개). 스크립트를 폐기하면 이 일이 없어져요(D-2 의 다른 안).
- CI 의 unittest 는 다음 조각까지 남은 Python 테스트를 계속 돌려요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `build_folder` 는 옮기지 않고 지움: `env` 는 `moai lane-env` 가 하고 `clean`·`seed`·`remove` 는 더 쓰지 않는 `~/.moai/build/` 용 | 리더 결정 2026-11-29. 저장소 규칙은 빌드 폴더를 워크트리의 `target/` 하나로 둬요 | 도구와 테스트를 git 에서 되살려요 |
| D-2 | 기본안: `self_check.sh` 는 남기고 Python 만 걷어요. 다른 안: 스크립트 폐기 | 폐기의 근거: 스킬·레인 문서·`CLAUDE.md` 가 이 스크립트를 부르지 않고, 흐름은 `moai check affected` 를 써요. 기본안을 고른 이유: 폐기는 보호 목록과 `src/gate.rs` 를 바꿔야 하고 항목마다 대신하는 확인을 증명해야 해요 | 폐기를 고르면 이 SPEC 을 고쳐 다시 승인받아요 |
| D-3 | 지금 `skip` 되는 `py-repo-scans` 자리에 `repo_scans_table` 을 넣어요 | 목록의 목적(READY 전에 표 항목 누락 잡기)을 지금은 못 하고 있어요 | 항목을 빼요 |
| D-4 | 새 테스트 파일 이름은 `tests/self_check_script.rs` | 인벤토리 SPEC(`SPEC-20261121-rust-only-inventory`)이 정한 이름 | 이름 한 곳 |

## Result

구현 head `edf15d8b100336c084bf3948bfd49cec86c5c2c0`, base `3eb983940ec21b6d49e12a97f328892879797edd`(승인 개정 2). 스크립트와 `tests/self_check_script.rs` 는 `52eac6a6eea0` 뒤로 바뀌지 않았어요. RED 는 `5671f133c9` 에서 확인했어요: `self_check_script`·`skill_manifest_cli` 85개 가운데 68개 통과, 17개 실패(모두 `manifest_`·`no_python_`).

- AC-1: met — `git ls-files` 7개 경로에서 출력이 없어요.
- AC-2: met — `manifest_` 12개 통과.
- AC-3: met — `no_python_` 5개 통과.
- AC-4: met — `self_check_script` 64개 통과.
- AC-5: met — 타깃 6개의 75개 통과.
- AC-6: met — 남은 줄을 읽었어요. 지운 도구를 부르라고 말하는 곳은 없어요. 남은 줄은 지웠다고 적었거나 과거형으로 적은 주석(`src/lane_env.rs`, `src/optimize.rs`, `tests/agent_defs_package.rs`, `tests/optimize_plan_cli.rs`), 픽스처 문자열(`src/check_affected.rs`, `tests/card/card_take_scope_cli.rs`), 배포 글에 개발 도구 이름이 나오면 막는 목록(`tests/skill_text_citations.rs`, `tests/cli_text_citations.rs`)이에요.
- AC-7: met — 게이트 파일 diff 는 `tools/local_check.sh` 의 주석 두 줄뿐이에요.
- AC-8: met — `edf15d8b10` 의 `moai check affected --card --full`: `check-affected base=3eb983940ec2 head=edf15d8b1003 targets=254 scans=listed:199 test-threads=5 diff_check=0 fmt=0 bash_n=0 test_tables=0 ledger=0 clippy=0 test=0 result=PASS`(테스트 6000개 통과, 1307개 건너뜀). 이 Result 를 담은 최종 head 의 확인 줄은 READY 노트에 있어요.
- AC-9: met — `check_without_a_manifest` 1개 통과.

### 구현에서 정한 것

- `tools/repo_scans.json` 에 스캔 `reads-self-check-script` 하나를 더했어요(`always`, 타깃 `repo_scans_table`·`self_check_script`, 규칙 파일 3개, 범위 16줄). 새 테스트 파일이 저장소 파일을 읽어서 `every_file_reader_has_an_always_scan_or_an_exemption` 이 실패했고, 위 "바꾸는 방법"은 다른 규칙의 조건·범위를 바꾸지 않는다고 정했기 때문이에요. 기존 규칙은 SPEC 에 적은 두 곳만 바꿨어요. `FILE_READ_EXEMPT` 는 쓰기 범위 밖이라 쓰지 않았고, 픽스처 안에서만 쓰는 이름도 범위에 넣었어요(실행이 늘 뿐이에요). `tools/self_check.sh` 가 규칙 파일이라 스크립트를 바꾸면 이 테스트가 골라져요.
- `tests/skill_text_citations.rs`·`tests/cli_text_citations.rs` 는 쓰기 목록에 있지만 바꾸지 않았어요. 지운 도구 이름을 `DEV_WORDS` 에서 빼면 배포 글을 막는 범위가 좁아져요.
- `tools/review_checklist.json` 은 명령과 함께 종료 코드도 2 → 1 로 고쳤어요. 새 명령은 사람이 골라야 할 때 1 로 끝나요(`tests/skill_manifest_cli.rs` 의 `refused`).
- `py-source-manifest` 의 전제 파일은 `tests/skill_manifest_cli.rs`, `py-repo-scans` 의 전제 파일은 `tests/repo_scans_table.rs` 예요. 빌드한 `moai-cli` 는 `spec-check` 만 읽어요.
- 새 테스트의 `python_bait` 는 지운 도구 경로를 글자로 적지 않고 스크립트 옆 경로로 만들어요.
- 뮤턴트가 빈틈 두 곳을 찾아 테스트를 강화했어요(`52eac6a6ee`): dry-run 두 테스트는 로그 폴더가 있는 상태에서 항목 줄이 `dry-run` 인지 보고, 옵션 모양 base 테스트는 `--octopus` 도 넣어요.
- `tests/areas.toml` 은 바꾸지 않았어요(필요 없었어요).
- 개정 2: 첫 카드 체크(head `52eac6a6eea0`)에서 `rule_history_guard` 의 `every_test_file_named_in_the_history_exists` 가 실패했어요. `docs/rule-history.md` 의 `pins:` 두 줄(L63, L64)이 지운 테스트를 적고 있었는데 승인 범위 밖이었어요. 사용자가 SPEC 개정을 골랐고(카드 노트 11495), 두 이름만 뺐어요. `(+9 more)`·`(+13 more)` 는 다시 재지 않았어요: 가드는 숨은 이름을 읽지 않아서, 그 안에 지운 파일이 있는지는 확인하지 않았어요.
- 개정 2 뒤 첫 카드 체크는 디스크 여유가 하한 15% 아래라서 42개가 실패했어요(카드 노트 11511). 리더가 사용자 선택으로 공간을 비운 뒤 같은 head 에서 다시 돌려 통과했어요. 하한과 테스트는 바꾸지 않았어요.

### 사례 대응

`tests/self_check_test.py` 65개:

| 원본 묶음(개수) | 옮긴 곳 |
| --- | --- |
| `SelfCheckTest`(11) | 같은 이름. `test_package_file_bound_passes_at_65536_and_fails_at_65537_bytes` → `the_package_file_bound_passes_at_the_limit_and_fails_one_byte_over` |
| `FmtOpsTest`(3) | 같은 이름 |
| `DiffCheckTest`(5) | 같은 이름. 공백 두 사례는 `…_fails_the_diff_check` |
| `HeavySlotTest`(5) | 같은 이름. `test_the_name_can_be_set` → `the_slot_name_can_be_set` |
| `PreReadyTest`(17) | `pre_ready_` 접두어의 테스트. 낡은 binary 두 사례는 `pre_ready_every_source_of_the_stale_rule_makes_the_binary_stale` 하나, Python 슬롯 항목 사례는 `manifest_pre_ready_cargo_items_run_in_the_heavy_slot_and_a_refusal_is_not_run`, `--full-python` 과 함께 쓰는 사례는 `no_python_full_python_is_a_usage_error` |
| `SelfCheckSourcesTest`(3) | 앞의 2개는 같은 이름. `test_the_reference_names_the_runner_and_every_item` 은 옮기지 않아요(위 "게이트가 약해지지 않는 근거") |
| `PythonItemTest`(5), `PythonSlotTest`(10), `SkillDocsNameThePythonSlotTest`(6) | 옮기지 않아요: 없어지는 기능과 본문에 없는 말 |

- `tests/agents_local_build_folder_test.py` 5개: `CLAUDE.md` 의 없어진 두 줄을 읽던 2개 → `claude_md_says_not_to_set_cargo_target_dir`; 나머지 3개 → `no_rule_in_claude_md_assigns_a_per_session_target_dir`, `the_lane_loop_contract_row_names_the_worktree_target`, `the_how_to_commands_set_no_target_dir`.
- `tests/build_folder_test.py` 42개: `ScriptsTest` 1개 → `the_check_scripts_turn_incremental_output_off`. `env`·`clean`·`remove`·`seed` 의 41개는 없어지는 도구의 기능이라 옮기지 않아요(`env` 의 이름 규칙은 `tests/lane_env_cli.rs`).
- `tests/source_manifest_test.py`·`tests/prop_manifest_test.py`: 앞 조각 SPEC 의 Result 에 대응표가 있어요.
- 원본에 없던 단정: `the_check_scripts_set_no_cargo_target_dir`, `cargo_gets_incremental_off_and_no_target_dir_from_the_script`, `manifest_`·`no_python_` 17개.

### 뮤턴트

`tools/self_check.sh` 를 한 번에 한 곳씩 바꾸고 `self_check_script` 전체를 돌린 뒤 되돌렸어요. 처음 47개는 `33ee7028ec` 에서, 다시 돌린 3개(07c·12c·17c)는 `52eac6a6ee` 에서 돌렸어요. 처음 47개 가운데 3개가 살아남았어요. 2개(dry-run 분기, 옵션 모양 base)는 테스트의 빈틈이라 강화한 뒤 다시 잡았고, 1개(`fmt-ops` 의 폴더 없음 분기 제거)는 `item` 의 같은 확인이 같은 줄을 찍는 동등한 변경이라 "폴더가 없는데 통과로 보고"하는 변경으로 바꿔 잡았어요. 테스트별 줄:

```text
guard-mutant: every_item_runs_in_order_with_one_line_and_the_run_passes | bin-moai-cli command gets a test filter | exit 100
guard-mutant: whole_bin_runs_carry_no_test_name_filter | bin-moai-cli command gets a test filter | exit 100
guard-mutant: a_failing_item_is_reported_and_every_later_item_still_runs | item stops the run at the first failure | exit 100
guard-mutant: two_failures_are_both_named | item no longer records a failure | exit 100
guard-mutant: the_package_file_bound_passes_at_the_limit_and_fails_one_byte_over | package size bound plus one | exit 100
guard-mutant: an_empty_package_folder_is_a_skip_not_a_pass | package_size needs only the folder itself | exit 100
guard-mutant: an_item_whose_input_is_missing_is_skipped_with_the_reason | item need check removed | exit 100
guard-mutant: without_cargo_toml_every_cargo_item_is_skipped | Cargo.toml need line removed | exit 100
guard-mutant: dry_run_runs_nothing_and_never_passes | item dry-run branch never taken | exit 100
guard-mutant: an_uncommitted_change_is_flagged_on_the_last_line | dirty flag removed | exit 100
guard-mutant: an_unknown_argument_is_a_usage_error | unknown argument accepted | exit 100
guard-mutant: every_operation_file_is_checked_in_name_order | rustfmt gets only the first operation file | exit 100
guard-mutant: a_badly_formatted_operation_file_fails_the_run | rustfmt gets only the first operation file | exit 100
guard-mutant: no_operation_folder_is_a_skip | missing operation folder reported as a pass | exit 100
guard-mutant: a_committed_trailing_space_fails_the_diff_check | diff check compares with HEAD only | exit 100
guard-mutant: an_uncommitted_trailing_space_fails_the_diff_check | diff check stops at HEAD | exit 100
guard-mutant: a_trailing_space_already_in_the_base_does_not_count | diff check compares with the empty tree | exit 100
guard-mutant: a_base_that_does_not_resolve_is_not_run_never_a_pass | no_base no longer marks not_run | exit 100
guard-mutant: an_option_shaped_base_is_never_passed_to_git | option-shaped base guard removed | exit 100
guard-mutant: heavy_items_run_in_the_slot_under_a_per_run_name | per-run suffix of the slot name removed | exit 100
guard-mutant: the_slot_name_can_be_set | MOAI_HEAVY_SLOT_NAME ignored | exit 100
guard-mutant: a_slot_refusal_is_not_run_and_not_a_failure | slot refusal code no longer recognised | exit 100
guard-mutant: a_failure_beside_a_refusal_is_still_a_fail | not_run result overrides fail | exit 100
guard-mutant: a_command_failure_inside_the_slot_is_a_failure | item no longer records a failure | exit 100
guard-mutant: pre_ready_runs_only_its_items_in_order_and_passes | manifest item removed from pre-ready | exit 100
guard-mutant: pre_ready_without_a_built_binary_spec_check_is_not_run | built binary presence check removed | exit 100
guard-mutant: pre_ready_every_source_of_the_stale_rule_makes_the_binary_stale | stale rule reads src only | exit 100
guard-mutant: pre_ready_the_binary_path_can_be_named | MOAI_CLI_BIN ignored | exit 100
guard-mutant: pre_ready_a_draft_specs_closure_status_alone_passes_spec_check | closure_status exemption removed | exit 100
guard-mutant: pre_ready_any_other_code_fails_spec_check_even_beside_closure_status | exemption widened to every closure code | exit 100
guard-mutant: pre_ready_a_refusal_with_no_readable_code_fails_spec_check | empty code list no longer fails | exit 100
guard-mutant: pre_ready_no_changed_spec_is_a_skip_that_needs_no_binary | binary asked for before the SPEC list | exit 100
guard-mutant: pre_ready_a_base_that_does_not_resolve_is_not_run_for_diff_and_spec_checks | no_base no longer marks not_run | exit 100
guard-mutant: pre_ready_a_missing_test_file_is_a_skip_with_the_reason | item need check removed | exit 100
guard-mutant: pre_ready_a_failing_item_is_named_and_the_later_items_still_run | item stops the run at the first failure | exit 100
guard-mutant: pre_ready_dry_run_lists_the_items_and_runs_nothing | item dry-run branch never taken | exit 100
guard-mutant: pre_ready_a_new_uncommitted_spec_is_checked_too | untracked files left out of the SPEC list | exit 100
guard-mutant: pre_ready_one_failing_spec_among_two_fails_the_item_and_both_are_checked | loop stops after the first passing SPEC | exit 100
guard-mutant: the_bound_is_the_profile_limit | limit changed to 65535 | exit 100
guard-mutant: the_refusal_code_is_the_slot_busy_code | refusal code changed to 76 | exit 100
guard-mutant: the_check_scripts_turn_incremental_output_off | CARGO_INCREMENTAL set to 1 | exit 100
guard-mutant: the_check_scripts_set_no_cargo_target_dir | CARGO_TARGET_DIR export added | exit 100
guard-mutant: cargo_gets_incremental_off_and_no_target_dir_from_the_script | CARGO_INCREMENTAL set to 1 | exit 100
guard-mutant: manifest_runs_the_check_of_the_checked_tree_in_its_place | manifest item needs the manifest file | exit 100
guard-mutant: manifest_failure_fails_the_run_and_the_later_items_still_run | manifest item removed from the full run | exit 100
guard-mutant: manifest_failure_fails_the_pre_ready_run | manifest item removed from pre-ready | exit 100
guard-mutant: manifest_is_not_skipped_when_the_manifest_file_is_missing | manifest item needs the manifest file | exit 100
guard-mutant: manifest_is_skipped_only_without_a_skill_package_or_a_cargo_project | manifest item needs no skill package | exit 100
guard-mutant: manifest_runs_in_a_heavy_slot | manifest item made light | exit 100
guard-mutant: manifest_refused_slot_is_not_run_never_a_pass | manifest item made light | exit 100
guard-mutant: manifest_pre_ready_runs_its_items_and_commands_in_order | py-source-manifest command replaced by true | exit 100
guard-mutant: manifest_pre_ready_cargo_items_run_in_the_heavy_slot_and_a_refusal_is_not_run | manifest item made light | exit 100
guard-mutant: manifest_pre_ready_a_failing_source_or_scan_test_fails_the_run | py-source-manifest command replaced by true | exit 100
guard-mutant: manifest_pre_ready_the_repo_scan_test_needs_no_built_binary | py-repo-scans asks for the built binary | exit 100
guard-mutant: manifest_pre_ready_a_missing_repo_scan_test_file_is_a_skip | py-repo-scans needs no test file | exit 100
guard-mutant: no_python_in_the_default_run | python item added to the full run | exit 100
guard-mutant: no_python_in_the_pre_ready_run | python item added to pre-ready | exit 100
guard-mutant: no_python_full_python_is_a_usage_error | --full-python accepted again | exit 100
guard-mutant: no_python_item_or_command_is_listed_by_a_dry_run | python item added to the full run | exit 100
guard-mutant: no_python_item_waits_for_a_base | a python item waits for a base again | exit 100
guard-mutant: none | claude_md_says_not_to_set_cargo_target_dir, no_rule_in_claude_md_assigns_a_per_session_target_dir, the_lane_loop_contract_row_names_the_worktree_target and the_how_to_commands_set_no_target_dir read checked-in documents outside the write scope
guard-mutant: none | check_without_a_manifest_fails_and_writes_nothing pins src/skill_manifest.rs, which this SPEC does not change and the card may not write
```

### 남은 것

- `tools/self_check.sh` 를 진짜 명령으로 돌린 것은 `--pre-ready` 한 번이에요(head `52eac6a6eea0`): 항목 6개가 exit 0, `spec-check` 만 exit 1(그때 Result 를 아직 안 썼어요), 마지막 줄은 `result=fail`. Result 를 적은 뒤 그 항목의 명령(`moai-cli spec check <id> --closure`)만 다시 돌리면 `closure_status` 오류 하나만 남아요(상태가 `completed` 가 아니라서). 최종 head 의 `--pre-ready` 결과는 READY 노트에 적어요. 일반 실행은 가짜 `cargo` 로 도는 테스트만 했고 진짜 명령으로는 not_run 이에요.
- Windows·Linux 는 확인하지 않았어요(새 테스트 파일은 `cfg(unix)`).
- CI 의 unittest 는 남은 Python 테스트를 계속 돌려요. CI 조각과 `check_guard`(D6 은 사용자 몫)는 따로예요.
