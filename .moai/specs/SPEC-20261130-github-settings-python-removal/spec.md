---
id: SPEC-20261130-github-settings-python-removal
title: "The GitHub settings checks are Rust tests and the four Python files are removed"
status: approved
revision: 1
created: 2026-11-30
approval:
  by: user
  at: 2026-11-30
  basis: "카드 결정 노트 11590(리더 기록, 2026-11-30T04:33:45Z): 리더가 AskUserQuestion으로 \"… GitHub 설정 조각 SPEC(SPEC-20261130-github-settings-python-removal, head 1a835a2684, digest sha256:23798d8de247…)을 승인할까요? …\" 라고 물었고 답은 \"승인 (추천)\"이에요. 선택지 설명은 \"D-1~D-9 기본안(위 ①~⑥)으로 이 SPEC을 승인해요. 다른 카드와 겹치는 파일이 없어 바로 구현해요\"였어요. 질문의 ①~⑥은 모르는 YAML 모양은 실패, 수집기와 그 테스트 16건은 대신 없이 버림, jq 가 없으면 실패, check-guard 판정 절반은 남는 Python 테스트가 덮음, 워크플로는 안 바꾸고 바뀌는 .github 파일은 .github/moai/README.md 글뿐, 다른 카드가 잡은 파일은 안 건드림이에요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:23798d8de247974335f8a7f6989a88fe99fc0e3e555fd6af2c0ab08725308129"
---

# The GitHub settings checks are Rust tests and the four Python files are removed

## Intent

사용자 지시(2026-11-24T22:15:56Z, 카드 노트)는 `tools` 와 Python 코드를 지우고 Rust 로 바꾸는 거예요. 이 조각은 이 저장소의 GitHub 설정(이슈 양식, 라벨, PR 템플릿, 워크플로)과 제품 GitHub 템플릿을 검사하는 Python 을 걷어요. 지우는 일이고 `.github/**` 와 스캔 표를 바꿔서 tier 2 예요. 사용자가 승인하기 전에는 코드를 쓰지 않아요.

CI 조각(`SPEC-20261130-ci-python-removal`)보다 먼저 해요. `tests/github_assets_test.py` 가 CI 조각이 바꾸는 워크플로 줄을 글로 고정하고 `candidate_summary.py` 를 읽어서, 순서를 바꾸면 CI 의 `unittest` 가 깨져요.

읽은 base 는 `a41be39e4f4edd19233e1681bdbac749ab703065` 예요. 아래 사실은 파일을 읽어 확인한 것이고 테스트와 CI 는 실행하지 않았어요.

### 지우는 파일

| 파일 | 사례 | 대신하는 것 |
| --- | --- | --- |
| `tests/github_assets_test.py` | 46 | `tests/card/` 의 Rust 모듈. 46건 모두 옮겨요 |
| `tests/github_templates_test.py` | 11 | 같은 곳. 11건 모두 옮겨요 |
| `tests/github_inventory_test.py` | 17 | 픽스처 비밀 모양 1건만 옮기고 16건은 수집기와 함께 버려요 |
| `tests/github_inventory_collect.py` | 0 | 대신하는 도구가 없어요(D-2) |

사례별 대응은 같은 폴더의 `cases.md` 에 있어요.

## Non-goals

- `.github/workflows/**` 를 바꾸지 않아요. PyYAML 설치 단계와 낡게 되는 단계 이름은 CI 조각의 몫이에요(D-7).
- `.github/ISSUE_TEMPLATE/**`, `.github/moai/labels.yml`, `templates/github/**`, `tests/fixtures/github/**` 의 내용을 바꾸지 않아요.
- `src/**` 를 바꾸지 않아요. 새 의존성을 넣지 않아요.
- `tools/check_guard.py` 와 그 테스트를 바꾸지 않아요. D6 은 사용자 몫이에요.
- 원격에 push 하거나 CI 를 돌리지 않아요.

## Requirements

- REQ-1: The repository shall track none of the four Python files of the removal table.
- REQ-2: When the card test target runs, the repository settings check shall judge this repository's GitHub settings files and fixtures by every rule the removed tests held for them.
- REQ-3 (REQ-2): IF a settings file or a fixture breaks one of those rules, THEN the repository settings check shall fail with the file named.
- REQ-4: When the card test target runs, the product template check shall judge `templates/github/` by every rule the removed template tests held.
- REQ-5 (REQ-4): IF a template or its manifest entry breaks one of those rules, THEN the product template check shall fail with the template named.
- REQ-6: When the card test target runs, the workflow rule check shall judge the files under `.github/workflows/` by every rule the removed tests held for them.
- REQ-7 (REQ-6): IF a workflow breaks one of those rules or `jq` cannot be started, THEN the workflow rule check shall fail with the workflow named.
- REQ-8: When a ported check reads YAML, the YAML reader shall read it from its lines without a new dependency.
- REQ-9 (REQ-8): IF the YAML reader meets a shape it does not know, THEN the YAML reader shall fail with that line named.
- REQ-10: The change shall leave no scan row, history pin, allow-list row or README sentence that names a removed file.
- REQ-11: When a file read by a ported check changes, the scan table shall select the module that reads it.
- REQ-12 (REQ-11): IF the scan table does not name a reader of a repository file, THEN the repository scan test shall fail.

## Acceptance

- AC-1 (REQ-1): 지운 4개 경로에 대해 아무것도 나오지 않아요.
  verify: `git ls-files tests/github_assets_test.py tests/github_inventory_collect.py tests/github_inventory_test.py tests/github_templates_test.py`
- AC-2 (REQ-2, REQ-3): 저장소 설정 모듈의 테스트가 통과해요.
  verify: `cargo nextest run --locked --offline --test card -E 'test(/^github_repo_settings::/)'`
- AC-3 (REQ-4, REQ-5): 제품 템플릿 모듈의 테스트가 통과해요.
  verify: `cargo nextest run --locked --offline --test card -E 'test(/^github_product_templates::/)'`
- AC-4 (REQ-6, REQ-7): 워크플로 규칙 모듈의 테스트가 통과해요.
  verify: `cargo nextest run --locked --offline --test card -E 'test(/^github_workflow_rules::/)'`
- AC-5 (REQ-8, REQ-9): YAML 판독기 테스트가 아는 모양은 읽고 모르는 모양은 줄을 대며 실패해요.
  verify: `cargo nextest run --locked --offline --test card -E 'test(/^github_yaml_read::/)'`
- AC-6 (REQ-6, REQ-7): `check-guard` 의 `jq` 식이 옛 이름과 새 이름을 내고, `jq` 를 못 띄우면 실패해요.
  verify: `cargo nextest run --locked --offline --test card -E 'test(/^github_workflow_rules::check_guard_/)'`
- AC-7 (REQ-2, REQ-3): 픽스처에 비밀·개인 경로·이메일 모양이 없고, 있으면 파일을 대며 실패해요.
  verify: `cargo nextest run --locked --offline --test card -E 'test(/^github_repo_settings::fixtures_/)'`
- AC-8 (REQ-3, REQ-5, REQ-7, REQ-9): 새 guard 테스트마다 뮤턴트 결과 한 줄이 있고 `exit 0` 이 없어요.
  verify: manual: READY 노트의 `guard-mutant: <test> | <지운 코드> | exit <n>` 줄.
- AC-9 (REQ-11, REQ-12): 저장소 스캔 표 테스트가 통과하고, 새 모듈의 선택 규칙이 있어요.
  verify: `cargo nextest run --locked --offline --test repo_scans_table`
- AC-10 (REQ-10): 표·허용 목록·README·규칙 이력에 지운 파일 이름이 남지 않아요.
  verify: `git grep -n -E 'github_(assets|templates)_test|github_inventory_(collect|test)' -- tools/repo_scans.json tests/fixtures/state_folder_literals/allow.tsv .github/moai/README.md docs/rule-history.md`
- AC-11 (REQ-10): 규칙 이력·허용 목록·은퇴 단어·배치 guard 가 통과해요.
  verify: `cargo nextest run --locked --offline --test rule_history_guard --test state_folder_literal_scan --test retired_host_words --test test_area_layout`
- AC-12 (REQ-2, REQ-4, REQ-6): `cases.md` 의 모든 사례에 Rust 테스트 이름이나 버린 이유가 있어요.
  verify: manual: Result 의 대응표를 감사자가 지운 파일의 테스트 이름과 대조해요. 명령 하나로 증명되지 않아요.
- AC-13 (REQ-2, REQ-4, REQ-6): 최종 head 의 카드 체크 결과가 PASS 예요.
  verify: manual: `moai check affected --card <base>..<head>` 의 `summary.txt`.

## Scope

- write: `.moai/specs/SPEC-20261130-github-settings-python-removal/`
- write: `tests/github_assets_test.py`, `tests/github_inventory_collect.py`, `tests/github_inventory_test.py`, `tests/github_templates_test.py`
- write: `tests/card/github_yaml_read.rs`, `tests/card/github_repo_settings.rs`, `tests/card/github_product_templates.rs`, `tests/card/github_workflow_rules.rs`, `tests/card/main.rs`
- write: `docs/rule-history.md`, `tests/fixtures/state_folder_literals/allow.tsv`, `.github/moai/README.md`, `docs/github-inventory-rc1.md`, `docs/later.md`
- write (line lease): `tools/repo_scans.json`
- forbidden: `.github/workflows/**`, `.github/ISSUE_TEMPLATE/**`, `.github/moai/labels.yml`, `templates/github/**`, `tests/fixtures/github/**`, `Cargo.toml`, `Cargo.lock`, `src/**`, `tools/protected_checks.json`, `tools/check_guard.py`, `tests/check_guard_test.py`, `tools/local_check.sh`, `skills/**`

## Plan

각 단계는 한 커밋이에요. 지금 통과하는 동작을 옮기는 일이라 characterization 으로 해요. 새 모듈을 넣는 커밋에는 그 모듈의 스캔 표 행도 같이 넣어요(없으면 `repo_scans_table` 이 실패해요).

1. 사용자 승인(tier 2).
2. YAML 판독기와 자체 테스트: `tests/card/github_yaml_read.rs`. 지금 쓰이는 모양만 읽어요(들여쓰기 매핑과 `- ` 항목, `[a, b]`, `{}`, 여러 줄 작은따옴표, `\n` 이 든 큰따옴표, `|`, `>-`, 주석).
3. 저장소 설정 모듈, 제품 템플릿 모듈, 워크플로 규칙 모듈을 차례로. CI 조각이 바꾸는 문자열의 단정(A16, A21, A27, A32, A34)은 각각 따로 `#[test]` 로 둬요.
4. 4개 파일을 지우고 핀을 고쳐요: `repo_scans.json` 의 `github-templates`·`github-assets`·`github-fixtures-private-shapes` 행을 Rust 행으로, `docs/rule-history.md`, `allow.tsv`, `.github/moai/README.md`, `docs/github-inventory-rc1.md`(라벨 픽스처를 다시 받는 `gh api` 한 줄을 남겨요), `docs/later.md`.
5. 새 guard 테스트마다 뮤턴트를 돌려요. 새 테스트에 실패 입력(깨진 양식, 고정 안 된 action, 비밀 모양 픽스처)을 넣어 실패를 확인해요.
6. `moai check affected --card` 한 번.

옮길 때 지킬 것: 줄 읽기는 `.lines()`, 비밀 모양 문자열(`ghp_`, `-----BEGIN`, `/Users/`)은 소스에 그대로 쓰지 않고 실행 때 조립해요, `jq` 는 임시 HOME 에서 돌려요, `docs/` 를 읽지 않아요.

뒤 조각에 알릴 것: CI 조각은 `tests/card/github_workflow_rules.rs` 를 고쳐야 해요. CI SPEC 의 write 목록에는 구현 시작 때 더해요(그 SPEC 의 Plan 2항).

## Risks

- 줄 단위 판독기는 PyYAML 보다 엄격해요. 뜻이 같은 서식 변경에도 실패할 수 있어요.
- 사례 표가 빠짐없이 옮겨졌는지는 명령 하나로 증명되지 않아요(AC-12 는 감사자의 대조예요).
- 수집기를 지우면 설정 목록과 `tests/fixtures/github/` 를 다시 수집하는 도구가 없어져요.
- `.github/workflows/ci.yml` 은 다른 카드가 잡고 있어요. 이 조각은 그 파일을 고치지 않지만, 먼저 랜딩된 변경이 옮긴 단정을 깨면 그 tip 에서 단정을 다시 읽어야 해요.
- 로컬에서 확인할 수 없는 것(not_run): GitHub 의 양식 렌더링, 실제 원격 라벨, 워크플로의 `if:`·`needs`·matrix 식 평가, token 권한, 실제 CI 실행, Windows 에서의 새 테스트(`jq` 존재, 줄바꿈).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 테스트는 기존 `card` 테스트 타깃의 모듈로 둬요 | `github` 는 `card` 영역 단어예요(`tests/areas.toml`). 옛 목록이 적은 최상위 `tests/github_assets_scan.rs` 는 배치 guard 와 어긋나요 | 모듈을 옮겨요 |
| D-2 | 수집기는 대신하는 도구 없이 지우고, 그 테스트 16건도 버려요. 픽스처 비밀 모양 1건만 옮겨요 | 리더 결정 D2·사용자 지시(카드 노트 8794)와 목록의 판정이에요. 잃는 것: 설정 목록과 픽스처의 재수집 | git 에서 되살려요 |
| D-3 | `github_assets_test.py` 46건과 `github_templates_test.py` 11건은 하나도 버리지 않고 Rust 단정으로 옮겨요. 기존 Rust 테스트가 일부를 덮어도 남는 부분을 단정해요 | 카드 기준 2: Python 에만 있던 보호는 Rust 테스트가 있어야 해요 | 해당 없음 |
| D-4 | YAML 은 새 크레이트 없이 줄 단위로 읽고, 모르는 모양은 실패해요 | 카드 노트 8794 의 D4 | 크레이트를 넣는 SPEC 을 따로 써요 |
| D-5 | `jq` 를 띄울 수 없으면 건너뛰지 않고 실패해요 | Python 은 건너뛰었어요. Rust 에서 일찍 반환하면 통과로 보여 게이트가 약해져요 | 건너뛰기를 넣어요 |
| D-6 | `check-guard` 의 "그 목록으로 guard 가 판정한다" 절반은 `tests/check_guard_test.py` 가 계속 덮고, 이 조각은 `jq` 출력과 실제 목록의 `.github/workflows/**` 를 단정해요. `check_guard` 조각이 이어서 옮겨요 | guard 가 Python 이고 D6 을 기다려요 | 해당 없음 |
| D-7 | 워크플로의 PyYAML 설치 단계와 낡게 되는 단계 이름·주석은 CI 조각에 맡겨요 | `tests/ci_scope_test.py` 와 `tests/ci_install_ripgrep_test.py` 가 아직 `yaml` 을 읽어요. `ci.yml` 은 다른 카드가 잡고 있어요 | CI SPEC 에서 지워요 |
| D-8 | 다른 카드가 잡은 파일에 남는 낡은 이름(`docs/rust-product-path.md`, `src/github_templates.rs`)은 고치지 않고 `docs/later.md` 에 한 줄 남겨요 | 보유 파일은 건드리지 않아요 | 보유가 풀린 뒤 고쳐요 |
| D-9 | SPEC 하나, 랜딩 한 번이에요 | `internal/sdd.md` 1항 | SPEC 을 나눠 다시 승인받아요 |

## Interview

- Q1: Python 을 남길 수 있나요? → A: "tools나 python 코드 모두 제거하고 rust로 변경해라"(사용자 지시 2026-11-24T22:15:56Z, 카드 노트 8794). 예외 목록 없이 모두 옮겨요(사용자 결정, 카드 노트 6285).
- Q2: 조각 순서는? → A: GitHub 설정 조각을 CI 조각보다 먼저 해요(리더 결정, 카드 노트 11580).
- Q3: 수집기를 대신할 도구를 만드나요? → A: 만들지 않아요. "drop 17개는 그대로 지워요"(리더 결정 D2, 카드 노트 8794).
- Q4: YAML 크레이트를 넣나요? → A: 새 크레이트 없이 줄 단위 점검이에요(D4, 카드 노트 8794).

## Docs

none: 저장소 내부 테스트를 Rust 로 옮기는 일이라 제품의 동작·명령·출력은 바뀌지 않아요. 고친 저장소 문서는 `.github/moai/README.md`(로컬 확인이 `cargo test --test card` 명령을 안내해요), `docs/github-inventory-rc1.md`(수집기를 지운 기록), `docs/rule-history.md`(핀의 파일 이름), `docs/later.md`(두 줄: 낡은 테스트 이름, D-6 틈)예요.

## Result

아래 테스트 결과는 head `752c13cb0f5eb323796a89ec77a809274daa7ad8` 에서 이 SPEC 의 verify 명령을 적힌 그대로 heavy slot(`moai heavy-slot-acquire`) 안에서 돌려 확인한 거예요. 통합 브랜치 tip `3e3877ee29ac` 를 머지했어요(커밋 `4459da4097`). 그 앞 tip `c2b2d8ad498e` 가 `ci.yml` 의 바이너리 이름을 바꿔서 빌드 단계를 고정하는 단정은 `moai` 예요(커밋 `06ab28ebb5`).

첫 리뷰는 FAIL 이었어요. 옮긴 규칙이 홑 CR 을 줄바꿈으로 보지 않아, 그 뒤에 숨은 키나 step 이 통과했어요(지운 Python 은 거절했어요). 커밋 `bd494e21c4` 와 `752c13cb0f` 에서 고쳤어요.

- AC-1: met — 4개 경로에 대해 `git ls-files` 가 아무것도 출력하지 않아요.
- AC-2: met — 21 passed.
- AC-3: met — 13 passed.
- AC-4: met — 42 passed.
- AC-5: met — 11 passed.
- AC-6: met — 7 passed.
- AC-7: met — 1 passed.
- AC-8: met — 새 테스트 87개 모두 뮤턴트 하나씩이 exit 100 으로 실패했고 살아남은 뮤턴트는 없어요. 구현한 에이전트가 돌렸고 `guard-mutant:` 줄은 READY 노트에 있어요.
- AC-9: met — 34 passed.
- AC-10: met — `git grep` 이 아무것도 찾지 않아요(exit 1).
- AC-11: met — 51 passed.
- AC-12: met — 아래 대응표예요. 감사자가 지운 파일의 테스트 이름과 대조해요.
- AC-13: met — 최종 head 의 카드 체크 `summary.txt` 를 READY 노트에 그대로 적어요

### 사례 대응표

Python 테스트 이름은 `c2b2d8ad498e` 의 지운 파일에서, Rust 테스트 이름은 `tests/card/` 의 소스에서 확인했어요. A·T 번호는 `cases.md` 의 번호예요.

`tests/github_assets_test.py` 의 저장소 설정 사례는 `tests/card/github_repo_settings.rs` 에 있어요.

| 번호 | Rust 테스트 | 비고 |
| --- | --- | --- |
| A1 | `forms_parse_and_follow_the_form_schema` | |
| A2 | `redaction_checkbox_is_required_in_every_form` | |
| A3 | `checklist_starts_unchecked_and_decisions_start_on_hold` | |
| A4 | `form_set_is_exactly_the_decided_four` | |
| A5 | `each_form_sets_at_most_its_one_decided_type_label` | |
| A6 | `forms_carry_the_agent_ready_fields` | |
| A7 | `boundary_behaviour_is_asked_for_code_changes` | |
| A8 | `followup_form_links_the_original_work` | |
| A9 | `config_disables_blank_issues_and_links_https_only` | |
| A10 | `label_manifest_is_consistent` | |
| A11 | `rc_axes_follow_the_decided_taxonomy` | |
| A12 | `label_manifest_matches_the_recorded_remote` | |
| A13 | `label_scheme_decisions_hold` | Python 이름은 `test_label_scheme_decisions_44_to_49` |
| A38 | `template_carries_the_rc1_pr_contract` | |
| A39 | `template_names_the_rust_checker` | |
| A40 | `previous_generation_files_are_not_recreated` | |
| A41 | `readme_records_the_same_removed_paths` | |
| A46 | `audit_instructions_read_the_review_rules_from_the_base_ref` | |

`tests/github_assets_test.py` 의 워크플로 사례는 `tests/card/github_workflow_rules.rs` 에 있어요. 뒤 변경이 고칠 글은 `_pinned_text` 테스트와 A21·A34 에 모았어요.

| 번호 | Rust 테스트 | 비고 |
| --- | --- | --- |
| A14 | `permissions_are_least_privilege` | |
| A15 | `ci_builds_carry_the_run_number_on_the_first_attempt_only` | |
| A16 | `ci_targets_decide_scope_from_the_base_commit`, `ci_targets_decide_scope_from_the_base_commit_pinned_text` | |
| A17 | `audit_gate_reads_verdicts_with_a_read_only_token` | |
| A18 | `every_action_is_pinned_to_a_commit_sha` | |
| A19 | `rc_ci_moves_the_full_matrix_after_merge_without_cancelling_it` | |
| A20 | `rc_ci_post_merge_macos_waits_are_replaced_by_a_newer_merge` | |
| A21 | `every_scope_step_has_the_commit_it_diffs_against` | |
| A22 | `rc_ci_dependency_cache_is_written_only_by_post_merge_runs` | |
| A23 | `rc_ci_runs_tests_with_pinned_nextest_and_doc_tests_separately` | `tools/local_check.sh` 도 읽어요 |
| A24 | `rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg`, `rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg_pinned_text` | |
| A25 | `rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch`, `rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch_pinned_text` | |
| A26 | `rc_ci_runs_the_supported_targets_and_fails_when_any_fails` | |
| A27 | `rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict`, `rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict_pinned_text` | |
| A28 | `label_sync_is_a_dry_run_unless_applied_by_hand` | |
| A29 | `no_workflow_names_a_dropped_platform` | |
| A30 | `candidate_verification_starts_only_from_a_push_to_a_candidate_branch` | |
| A31 | `candidate_values_reach_scripts_through_env_only` | |
| A32 | `candidate_runs_the_three_targets_and_one_verdict_needs_all_of_them`, `candidate_runs_the_three_targets_and_one_verdict_needs_all_of_them_pinned_text` | |
| A33 | `candidate_check_names_are_the_ones_the_tip_gate_ignores` | `flow::is_candidate_check` 에 job 이름을 넣어요 |
| A34 | `candidate_summary_script_judges_the_same_three_targets` | Python 은 모듈을 불러 `TARGETS` 를 읽었고, Rust 는 한 줄로 쓴 `TARGETS = (...)` 를 글로 읽어요 |
| A35 | `candidate_target_checks_out_the_pinned_commit_and_counts_the_tests` | |
| A36 | `candidate_windows_tools_are_checksummed_before_they_are_unpacked` | |
| A37 | `candidate_path_has_no_release_publish_secret_or_write_scope` | |
| A42 | `check_guard_workflow_judges_from_the_base_checkout`, `check_guard_workflow_judges_from_the_base_checkout_pinned_text` | |
| A43 | `check_guard_files_step_json_fields_are_valid_gh_names` | |
| A44 | `check_guard_files_step_jq_yields_old_and_new_names`, `check_guard_list_protects_the_workflows`, `check_guard_fails_when_jq_cannot_be_started` | `tools/check_guard.py` 를 실제 목록으로 돌리던 판정 절반은 옮기지 못했고 대신하는 검사가 없어요. Rust 로 옮기려면 Python 을 돌려야 해요. D-6 의 근거는 틀렸어요(아래 "남은 것") |
| A45 | `check_guard_reads_files_and_body_from_the_api` | |
| (번호 없음) | `workflow_set_is_exactly_the_decided_seven` | Python 의 `workflows()` 도우미에 있던 파일 목록 단정을 따로 테스트로 뒀어요 |

`tests/github_templates_test.py` 의 사례는 `tests/card/github_product_templates.rs` 에 있어요.

| 번호 | Rust 테스트 |
| --- | --- |
| T1 | `every_template_file_is_listed_once_with_all_fields` |
| T2 | `template_sha256_is_the_template_itself` |
| T3 | `derived_forms_keep_the_structure_of_their_repository_form` |
| T4 | `no_unresolved_placeholder` |
| T5 | `four_forms_are_promoted_in_each_language` |
| T6 | `each_variant_is_written_in_its_language` |
| T7 | `forms_follow_the_form_schema` |
| T8 | `label_template_is_secret_free` |
| T9 | `no_template_carries_this_repository` |
| T10 | `product_labels_are_one_list_without_remote_state_or_area_seeds` |
| T11 | `form_labels_exist_and_product_labels_are_this_repository_labels` |

`tests/github_inventory_test.py` 의 17건 중 1건은 `tests/card/github_repo_settings.rs` 로 옮겼고, 16건은 수집기와 함께 버렸어요(D-2). `tests/github_inventory_collect.py` 에는 테스트가 없어요.

| Python 테스트 | Rust 테스트 또는 버린 이유 |
| --- | --- |
| `test_fixtures_carry_no_secret_or_personal_shapes` | `fixtures_carry_no_secret_or_personal_shapes` |
| `test_argv_is_always_an_explicit_get` | 수집기와 함께 버림(D-2) |
| `test_body_or_method_arguments_are_refused` | 수집기와 함께 버림(D-2) |
| `test_recorded_request_log_is_get_only` | 버림(D-2). 이 사례는 남아 있는 `tests/fixtures/github/meta.json` 의 요청 기록을 판정했어요. 지금은 그 기록이 GET 이 아니게 바뀌어도 실패하는 검사가 없어요 |
| `test_source_names_no_writing_method_flag` | 수집기와 함께 버림(D-2) |
| `test_pull_request_key_separates_prs` | 수집기와 함께 버림(D-2) |
| `test_issue_redaction_keeps_only_the_whitelist` | 수집기와 함께 버림(D-2) |
| `test_axes_and_unknown` | 수집기와 함께 버림(D-2) |
| `test_inventory_counts_every_remote_label` | 수집기와 함께 버림(D-2) |
| `test_build_is_deterministic` | 수집기와 함께 버림(D-2) |
| `test_schema_fields_and_projects` | 수집기와 함께 버림(D-2) |
| `test_manifest_reconciliation_is_reported` | 수집기와 함께 버림(D-2) |
| `test_projects_unavailable_without_scope` | 수집기와 함께 버림(D-2) |
| `test_eight_form_paths_are_hashed` | 수집기와 함께 버림(D-2) |
| `test_adopted_forms_match_the_assets_test` | 수집기와 함께 버림(D-2) |
| `test_every_open_issue_is_mapped` | 수집기와 함께 버림(D-2) |
| `test_candidates_need_a_reason` | 수집기와 함께 버림(D-2) |

### Python 규칙과 다른 점

아래는 Python 보다 엄격한 점이고, 지금의 실제 파일은 통과해요.

- CRLF 는 LF 로 읽고, 홑 CR, TAB·LF 가 아닌 제어 문자, U+2028, U+2029, U+FFFE, U+FFFF 는 파일과 줄을 대며 거절해요.
- YAML 판독기는 space·TAB 이 아닌 공백 문자(U+00A0, U+3000 등)를 거절해요. 인용문이나 주석 안이라 PyYAML 이 읽던 경우도 거절해요.

- 양식의 `required` 는 YAML `true` 여야 해요.
- 빈 manifest 목록과 빈 양식 목록은 거절해요.
- `derived_from: ""` 는 거절해요.
- 해시는 정확히 64자여야 해요.
- 이름으로 찾는 워크플로 단계는 정확히 하나 있어야 해요.
- 값의 타입을 확인해요.
- `--jq` 로 다시 읽지 않는 `--json` 호출은 실패해요.
- `jq` 가 없으면 건너뛰지 않고 실패해요.
- 모르는 YAML 모양은 실패해요.

### 남은 것

- 저장소 설정 검사의 하위 규칙 몇 개는 단정은 있지만 전용 깨진 입력이 없어요: 매핑이 아닌 양식, 빈 체크리스트, `outcome` 필수, scope 칸의 `비범위:` 줄, 빈 contact link `name`.
- D-6 근거가 틀렸음: 남는 테스트(`tests/check_guard_test.py`)는 자기 목록만 씀. D6 조각까지 `check_guard.py` 를 실제 목록으로 돌리는 확인이 없음. Rust 는 목록에 `.github/workflows/**` 가 있는지와 `jq` 출력을 따로 확인해요. 사용자는 이 틈을 기록하고 네 파일을 지우는 쪽을 골랐고(2026-11-30), D-6 의 승인 문장은 고치지 않았어요.
- `docs/github-plan-proposal.md` 14행, `tests/ci_scope_test.py` 890행과 `tests/ci_smoke_step_test.py` 209행의 주석에 지운 파일 이름이 남아요. 첫 것은 이 SPEC 의 write 범위 밖이고, 뒤의 둘은 CI 조각이 파일째 지워요.
- 워크플로 규칙 모듈이 띄우는 `jq` 에는 시간 제한이 없어요.
- 파일 text 를 받지 않는 규칙(`form_set`, `decided_set`, `no_concurrency`, `four_forms`, `form_languages`, `product_labels_are_repository_labels`)은 파일 text 를 인자로 받지 않아서 숨은 줄바꿈 주입 테스트가 없어요.
- 낡은 이름이 `docs/rust-product-path.md` 와 `src/github_templates.rs` 에 남아요(`docs/later.md` 한 줄).
- `ci.yml` 의 단계 이름 하나, `candidate-target.yml` 의 주석 하나와 단계 이름 하나에도 낡은 이름이 남아요(CI 조각, D-7).
- `docs/github-inventory-rc1.md` 의 HOLD-00B-3 행은 아직 수집기를 나중에 Rust 로 옮긴다고 적어요.
- 같은 문서에 적은 라벨 픽스처 갱신 한 줄 명령은 실행해 보지 않았어요(그 `jq` 부분은 픽스처를 그대로 재현해요).
- 전체 `cargo test`, Windows, Linux 는 not_run 이에요.

작업 중 기록: 구현 에이전트 하나가 명령을 하나씩 실행하는 규칙을 어기고 읽기 전용 git 명령을 파이프라인 안에서 돌렸고 거절된 것은 없어요. 다른 명령 하나는 워크트리 가드가 거절해서("split it into plain, separate commands") 평범한 명령으로 나눠 다시 실행했어요.
