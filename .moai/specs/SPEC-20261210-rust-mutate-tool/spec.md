---
id: SPEC-20261210-rust-mutate-tool
title: "Port the mutation runner and its tests from Python to Rust"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "leader-moai-adk의 위임 승인 요청(결정 131)에 대한 사용자 결정 157 '옮긴 뒤 배포', 결정 로그 158행"
  digest: "sha256:3569dc8d29a18060c8553f6e05f2a5fc3532836b0943098cdac47c46b7c23329"
---

# Port the mutation runner and its tests from Python to Rust

## Intent

남은 Python을 Rust로 옮긴 뒤 배포하는 사용자 결정(리더 2026-12-10 06:48 KST경)에 따라, 변이 실행기 tools/mutate.py(1,040줄, stdlib 전용)와 그 테스트 7모듈(tests/mutate_test.py 22·mutate_compiler_test.py 20·mutate_source_safety_test.py 13·mutate_deadline_test.py 12·mutate_gitlink_test.py 10·mutate_timeout_pin_test.py 7·mutate_native_tool_test.py 7 = 메서드 91개, `def test_` grep 실측)을 Rust로 옮겨요. 저장소 전수 검색에서 tools/mutate.py의 호출자는 테스트뿐이므로(자식 프로세스 `[python, -I, tools/mutate.py, --spec …]` 계약과 라이브러리 직접 접근), Rust로는 테스트 헬퍼(스위트)가 되고 moai 서브커맨드는 만들지 않아요.

## Docs

`none:` 변이 실행기는 개발 도구이고 제품 바이너리의 동작은 바뀌지 않아요. 사용자에게 보이는 변화는 저장소에서 Python이 사라지는 것과 Windows CI에서 변이 검사가 같은 Rust 스위트로 도는 것뿐이에요.

## Requirements

- REQ-1: 변이 실행기의 관찰 가능한 동작(격리 HEAD 클론 스냅숏과 원본 안전 검증·복원, gitlink 하위 저장소 판정, deadline·진행 창·호출 예산 타임아웃, 컴파일러 요약 판정, 네이티브 도구 해상도, CLI 계약) shall Rust 테스트 헬퍼로 이식된다.
- REQ-2: 삭제되는 Python 테스트 메서드 91개 각각 shall 같은 동작을 단언하는 Rust 테스트로 옮겨지거나, 이식이 불가능·무의미한 경우 SPEC Result에 이름과 이유가 기록된다.
- REQ-3: 스폰한 자식의 정리 shall 실행기가 만든 프로세스 그룹만 대상으로 한다(유닉스 pgid, Windows Job Object 계약 유지).
- REQ-4: 테스트 skip·`#[ignore]`·게이트 완화는 없고, 측정 shall Rust 테스트와 CI로만 한다.
- REQ-5: tools/mutate.py와 tests/mutate*_test.py 7모듈 shall 삭제되고, check affected의 Python 픽스처 참조(tests/check_affected_cli.rs와 src/check_affected.rs 테스트 모듈의 경로 목록)는 새 이름으로 갱신된다.

## Acceptance

- AC-1 (REQ-1, REQ-2): 이식된 Rust 변이 스위트가 `cargo test --locked --offline --test <새 스위트>`에서 전부 통과하고, 삭제된 메서드 이름 목록과 Rust 테스트의 대응이 SPEC Result에 기록돼요 · verify: `cargo test --locked --offline --test mutate_runner`
- AC-2 (REQ-3): 자식 정리가 자기 프로세스 그룹만 죽이는 것을 단언하는 테스트가 스위트 안에서 통과해요 · verify: AC-1과 같은 실행
- AC-3 (REQ-4, REQ-5): `env -u CLAUDE_CODE_SESSION_ID moai check affected --card bee208867e29b0837c61d6b56717d80fa16c7252..<head>`가 전 단계 exit 0이고(Python 단계 소멸), `grep -rn 'mutate' tests/*.py tools/*.py`가 대상 부재를 보여요 · verify: 위 check affected 명령과 grep
- AC-4 (REQ-1): 다음 릴리스 실행의 Windows·Linux·macOS 검사에서 변이 스위트가 통과해요 · verify: 릴리스 실행 로그(실측은 CI — 그 전까지 열어 둠)

## Interview

- Q1: 남은 Python을 Rust로 옮긴 뒤 배포할까요? → A: "그렇다"(사용자 결정 157 "옮긴 뒤 배포"·"모든 레인 활용", 결정 로그 158행; 승인 digest는 요청 전 `moai spec show`가 출력한 `sha256:3569dc8d29a18060c8553f6e05f2a5fc3532836b0943098cdac47c46b7c23329`).
- Q2: mutate.py의 Rust 형태는요? → A: 호출자가 테스트뿐임이 검색으로 확인되어 테스트 헬퍼(스위트)로 만든다(리더 기본값).

## Scope

- write: `tests/*.rs`(새 변이 스위트·헬퍼, tests/check_affected_cli.rs 픽스처 갱신), `src/check_affected.rs`(테스트 모듈의 Python 픽스처 경로 갱신)
- delete: `tools/mutate.py`, `tests/mutate_test.py`, `tests/mutate_compiler_test.py`, `tests/mutate_source_safety_test.py`, `tests/mutate_deadline_test.py`, `tests/mutate_gitlink_test.py`, `tests/mutate_timeout_pin_test.py`, `tests/mutate_native_tool_test.py`
- read-only: `.github/workflows/`(변경 없음 확인), `src/identity.rs`(scrub 계약 참조), `src/claude.rs`(developer-dir 계약 참조)
- forbidden: `src/forge/transport.rs`와 변이 실행기 밖 제품 동작 변경, 테스트 skip·`#[ignore]`·게이트 완화, Python 코드 유지·추가

## Plan

1. Rust 변이 스위트(헬퍼 + 테스트)를 tests/ 아래에 이식한다.
2. Python 파일 8개를 삭제하고 check_affected 픽스처를 갱신한다.
3. `cargo fmt --all` 후 AC-1·AC-2·AC-3의 검증을 실행한다.
4. SPEC Result를 채우고 제출한다. AC-4는 다음 릴리스 실행으로 남긴다.

## Decisions

- 서브커맨드가 아니라 테스트 헬퍼: 저장소 전수 검색에서 tools/mutate.py의 호출자는 테스트뿐(리더 기본값).
- 메서드 수는 `def test_` grep 실측 91(리더 통지의 88과의 차이는 계수 방식).
- Windows 프로세스 그룹 정리는 기존 Python의 Job Object 계약을 Rust 테스트로 옮겨 단언하고, Windows 실측은 다음 릴리스 실행으로 남긴다.

## Result

변이 실행기 `tools/mutate.py`(1,040줄)와 그 테스트 7모듈을 지우고, 실행기는 `tests/mutate_runner/runner.rs`(3,475줄)의 테스트 전용 Rust 포트로, 테스트는 같은 크레이트의 5개 모듈로 옮겼어요. moai 서브커맨드는 만들지 않았어요(호출자가 테스트뿐). 삭제된 Python 테스트 메서드는 기준 커밋 `bee208867e29b0837c61d6b56717d80fa16c7252`에서 `def test_`로 센 실측 88개예요(본문 Intent·Decisions의 91은 계수 오류이고, 모듈별 차이는 mutate_test 22→21, deadline 12→11, native_tool 7→6이에요. 원인은 확인하지 못했어요 — unverified). 88개 중 75개는 같은 동작을 단언하는 Rust 테스트로 옮겼고, 13개(native_tool 6, timeout_pin 7)는 대상이 Rust에 없어서 옮기지 않고 아래에 이유를 적었어요(REQ-2). 전체 테스트는 삭제·픽스처 갱신·gitlink 모듈을 포함한 작업 트리에서 실행했고, 그 내용이 이어서 커밋돼요. Windows 결과는 이 Mac에서 `not_run`이에요.

### 인수 기준

- AC-1: met(macOS) — `cargo test --locked --offline --test mutate_runner` 전체 실행이 통과했어요. 이식 대응표는 아래에 있고, 이름·개수는 `git grep -c "def test_"`(기준 커밋)와 `grep -c "#[test]"`(작업 트리)로 실측했어요. 13개(native_tool 6, timeout_pin 7)는 아래 이유로 옮기지 않았어요.
  - 결과: `test result: ok. 93 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 96.04s` (포팅 75 + smoke 18, 힙 슬롯, 로그 `target/c920-full.log`)
- AC-2: met(macOS) — 자기 프로세스 그룹만 정리하는 단언은 `tests/mutate_runner/runner_smoke.rs`의 `cleanup_kills_only_the_runners_own_group`이에요(대상 자식과 손자는 죽고 별도 그룹의 방관자 프로세스는 살아 있음을 확인해요). AC-1과 같은 실행에서 통과했어요.
- AC-3: not_run — `check affected --card`는 아직 실행하지 않았어요. 파일 쪽 확인으로 `ls tests/mutate_test.py tools/mutate.py`는 두 파일 모두 없다고 답했고, `grep -rn 'mutate' tests/*.py tools/*.py`는 출력이 없었어요(종료 코드는 읽지 않았어요).
- AC-4: not_run — 다음 릴리스 실행의 Windows·Linux·macOS 로그로만 확인할 수 있어서 열어 둬요. 이식한 모듈은 모두 `#![cfg(unix)]`라 Windows 측정은 이 SPEC에서 증거가 없어요.

### 이식 대응표 (Python 메서드 → Rust 테스트, 75행)

Rust 테스트는 모두 `tests/mutate_runner/<모듈>.rs`에 있고, `main.rs`에 등록돼 있어요. 이름은 `test_` 접두를 떼고 관사(`a_`, `the_`, `an_`)를 붙이거나 어순을 조금 바꿨어요.

`mutate_test.py` 21개 → `mutate_test.rs` (MutationCLI 16, DeveloperDirTest 5)

| Python | Rust |
| --- | --- |
| test_code_line_can_be_replaced_by_a_comment | a_code_line_can_be_replaced_by_a_comment |
| test_clone_restoration_uses_its_own_checkout_mode | clone_restoration_uses_its_own_checkout_mode |
| test_mutant_is_observed_once_per_explicit_target_in_independent_clone | a_mutant_is_observed_once_per_explicit_target_in_an_independent_clone |
| test_status_is_based_on_real_libtest_counts_and_exit_not_any_failure | status_is_based_on_real_libtest_counts_and_exit_not_any_failure |
| test_restoration_failure_stops_before_next_mutation_and_never_follows_symlink | a_restoration_failure_stops_before_the_next_mutation_and_never_follows_a_symlink |
| test_hidden_index_flags_block_restoration_and_next_mutation | hidden_index_flags_block_restoration_and_the_next_mutation |
| test_repeated_runs_use_distinct_retained_workspaces_and_targets | repeated_runs_use_distinct_retained_workspaces_and_targets |
| test_invalid_spec_and_mutation_inputs_are_rejected_before_cargo | invalid_spec_and_mutation_inputs_are_rejected_before_cargo |
| test_comment_lines_and_duplicate_old_lines_cannot_be_mutated | comment_lines_and_duplicate_old_lines_cannot_be_mutated |
| test_tracked_symlink_and_symlink_parent_are_rejected | tracked_symlinks_and_symlink_parents_are_rejected |
| test_dirty_source_is_rejected_without_resetting_user_changes | a_dirty_source_is_rejected_without_resetting_user_changes |
| test_target_must_be_strictly_inside_owned_target_with_real_path_boundaries | the_target_must_be_strictly_inside_the_owned_target_with_real_path_boundaries |
| test_target_root_symlink_cannot_promote_an_external_directory_to_owned_target | a_target_root_symlink_cannot_promote_an_external_directory_to_the_owned_target |
| test_malformed_json_is_rejected_without_running_cargo | malformed_json_is_rejected_without_running_cargo |
| test_unborn_head_is_rejected_without_creating_a_commit | an_unborn_head_is_rejected_without_creating_a_commit |
| test_inherited_git_redirects_cannot_mutate_or_select_another_repository | inherited_git_redirects_cannot_mutate_or_select_another_repository |
| test_an_existing_caller_folder_wins | an_existing_caller_folder_wins |
| test_a_missing_caller_folder_falls_back_to_the_command_line_tools | a_missing_caller_folder_falls_back_to_the_command_line_tools |
| test_no_folder_at_all_passes_none | no_folder_at_all_answers_none |
| test_the_fixture_env_carries_that_folder_and_drops_a_stale_one | the_fixture_env_carries_the_folder_and_drops_a_stale_one |
| test_without_any_folder_a_stale_caller_value_is_dropped | without_any_folder_a_stale_caller_value_is_dropped |

`mutate_compiler_test.py` 20개 → `mutate_compiler_test.rs` (ActualCompilerTests 6, SyntheticCompilerProtocolTests 14)

| Python | Rust |
| --- | --- |
| test_actual_proc_macro_stderr_summary_is_compile_error_not_killed | a_proc_macro_stderr_summary_is_a_compile_error_not_a_killed_mutation |
| test_actual_multiline_compile_error_summary_is_not_runtime | a_multiline_real_compile_error_summary_is_not_a_runtime_result |
| test_actual_two_rust_tests_one_pass_one_fail_kills_mutation | two_real_rust_tests_one_pass_one_fail_kill_the_mutation |
| test_actual_zero_rust_tests_is_not_run | zero_real_rust_tests_are_a_not_run_verdict |
| test_actual_passing_rust_test_survives_mutation | a_passing_real_rust_test_lets_the_mutation_survive |
| test_actual_build_script_summary_and_panic_is_build_error | a_real_build_script_summary_with_a_panic_is_a_build_error |
| test_synthetic_compiler_stderr_summary_rejected | synthetic_compiler_stderr_summary_is_rejected |
| test_synthetic_compiler_stdout_before_build_finished_rejected | synthetic_compiler_stdout_summary_before_build_finished_is_rejected |
| test_synthetic_stdout_forged_build_json_cannot_hide_failed_build | synthetic_stdout_forged_build_json_cannot_hide_a_failed_build |
| test_synthetic_multiline_diagnostic_summary_rejected | synthetic_multiline_diagnostic_summary_is_rejected |
| test_synthetic_json_rendered_diagnostic_summary_rejected | synthetic_json_rendered_diagnostic_summary_is_rejected |
| test_synthetic_build_script_summary_not_runtime | synthetic_build_script_summary_is_not_a_runtime_result |
| test_synthetic_runtime_stderr_is_not_libtest_stdout | synthetic_runtime_stderr_is_not_libtest_stdout |
| test_synthetic_missing_build_finished_rejected | synthetic_missing_build_finished_marker_is_rejected |
| test_synthetic_failed_build_cannot_be_overridden_by_success | synthetic_failed_build_cannot_be_overridden_by_success |
| test_synthetic_missing_selected_artifact_rejected | synthetic_missing_selected_artifact_is_rejected |
| test_synthetic_wrong_selected_artifact_rejected | synthetic_wrong_selected_artifact_is_rejected |
| test_synthetic_non_test_artifact_rejected | synthetic_non_test_artifact_is_rejected |
| test_synthetic_artifact_without_executable_rejected | synthetic_artifact_without_executable_is_rejected |
| test_synthetic_ambiguous_selected_artifacts_rejected | synthetic_ambiguous_selected_artifacts_are_rejected |

`mutate_source_safety_test.py` 13개 → `mutate_source_safety_test.rs` (이름이 같은 9개는 `test_` 접두만 뗐어요)

| Python | Rust |
| --- | --- |
| test_hidden_assume_unchanged_neighbor_is_blocked_without_cargo | hidden_assume_unchanged_neighbor_is_blocked_without_cargo |
| test_hidden_skip_worktree_neighbor_is_blocked_without_cargo | hidden_skip_worktree_neighbor_is_blocked_without_cargo |
| test_hidden_combined_flags_neighbor_is_blocked_without_cargo | hidden_combined_flags_neighbor_is_blocked_without_cargo |
| test_clean_assume_unchanged_flag_is_rejected_without_index_rewrite | clean_assume_unchanged_flag_is_rejected_without_index_rewrite |
| test_clean_skip_worktree_flag_is_rejected_without_index_rewrite | clean_skip_worktree_flag_is_rejected_without_index_rewrite |
| test_clean_combined_flags_are_rejected_without_index_rewrite | clean_combined_flags_are_rejected_without_index_rewrite |
| test_hidden_assume_unchanged_selected_file_is_blocked_without_cargo | hidden_assume_unchanged_selected_file_is_blocked_without_cargo |
| test_hidden_skip_worktree_selected_file_is_blocked_without_cargo | hidden_skip_worktree_selected_file_is_blocked_without_cargo |
| test_staged_ordinary_neighbor_is_blocked_without_index_rewrite | staged_ordinary_neighbor_is_blocked_without_index_rewrite |
| test_directory_symlink_parent_blocks_with_zero_external_opens | a_directory_symlink_parent_blocks_with_the_external_directory_untouched |
| test_multilevel_symlink_parent_blocks_with_zero_external_opens | a_multilevel_symlink_parent_blocks_with_the_external_directory_untouched |
| test_tracked_leaf_symlink_is_literal_with_zero_external_opens | a_tracked_leaf_symlink_stays_literal_with_the_external_sentinel_untouched |
| test_ordinary_blocked_input_final_snapshot_preserves_source | an_ordinary_blocked_input_final_snapshot_preserves_the_source |

세 심링크 테스트의 단언은 한 단계 바뀌었어요. Python은 `AUDITED_RUNNER`의 감사 훅으로 외부 sentinel에 대한 `open` 이벤트가 0건임을 증명했는데, 프로세스 안의 Rust 테스트는 `open` 시스콜을 가로챌 수 없어서 `blocked` 보고, sentinel 바이트 불변, 옮겨진 원본 불변, cargo 호출 0회를 단언하고 no-follow 읽기 경로는 `runner_smoke.rs`의 `read_regular_traverses_without_following_and_keeps_the_mode`와 `read_tracked_entry_reports_the_leaf_kind`가 단위 수준에서 고정해요(모듈 머리 주석에 적혀 있어요). 이 대체가 원래 단언과 같은 강도인지는 감사자가 판단해야 해요.

`mutate_deadline_test.py` 11개 → `mutate_deadline_test.rs` (이름은 `test_` 접두만 뗐어요)

| Python | Rust |
| --- | --- |
| test_expired_deadline_stops_before_communicate | expired_deadline_stops_before_communicate |
| test_exact_deadline_is_expired_before_communicate | exact_deadline_is_expired_before_communicate |
| test_not_expired_uses_remaining_budget | not_expired_uses_remaining_budget |
| test_slow_ready_startup_expires_without_wall_clock_assumption | slow_ready_startup_expires_without_wall_clock_assumption |
| test_handshake_does_not_reset_original_deadline | handshake_does_not_reset_original_deadline |
| test_deadline_begins_after_owned_process_creation | deadline_begins_after_owned_process_creation |
| test_communicate_timeout_sets_observable_timed_out | communicate_timeout_sets_observable_timed_out |
| test_expired_deadline_cleanup_refusal_is_fail_closed | expired_deadline_cleanup_refusal_is_fail_closed |
| test_communicate_exception_is_error_not_timeout | communicate_exception_is_error_not_timeout |
| test_process_creation_error_is_not_timeout_and_has_no_child | process_creation_error_is_not_timeout_and_has_no_child |
| test_actual_cli_original_point_two_timeout_preserves_source_and_restores_clone | actual_cli_original_point_two_timeout_preserves_source_and_restores_clone |

`mutate_gitlink_test.py` 10개 → `mutate_gitlink_test.rs` (이름은 `test_` 접두만 뗐어요)

| Python | Rust |
| --- | --- |
| test_dirty_child_hidden_by_ignore_all_is_blocked_without_cargo | dirty_child_hidden_by_ignore_all_is_blocked_without_cargo |
| test_visible_dirty_child_is_blocked_without_cargo | visible_dirty_child_is_blocked_without_cargo |
| test_clean_initialized_child_is_allowed_without_source_changes | clean_initialized_child_is_allowed_without_source_changes |
| test_child_head_index_staged_and_untracked_changes_are_blocked | child_head_index_staged_and_untracked_changes_are_blocked |
| test_dirty_child_hidden_by_ignore_dirty_is_blocked_without_cargo | dirty_child_hidden_by_ignore_dirty_is_blocked_without_cargo |
| test_hidden_child_index_flags_are_blocked_without_rewriting_index | hidden_child_index_flags_are_blocked_without_rewriting_index |
| test_nested_gitlink_hidden_bytes_are_blocked_without_cargo | nested_gitlink_hidden_bytes_are_blocked_without_cargo |
| test_empty_uninitialized_gitlink_is_allowed_as_metadata_only | empty_uninitialized_gitlink_is_allowed_as_metadata_only |
| test_nonempty_uninitialized_gitlink_is_blocked_without_cargo | nonempty_uninitialized_gitlink_is_blocked_without_cargo |
| test_clone_gitlink_poison_blocks_restoration_and_next_mutation | clone_gitlink_poison_blocks_restoration_and_next_mutation |

### 옮기지 않은 테스트 13개 (REQ-2: 이식 불가능·무의미) — 감사자가 판단할 열린 점

- `tests/mutate_native_tool_test.py` 6개: test_ordinary_rustup_proxy_resolves_executable_native_tools, test_homebrew_installer_alias_resolves_executable_native_tools, test_hardlinked_proxies_use_samefile_manager_alias, test_native_path_tools_take_precedence_over_unrelated_manager, test_proxy_without_manager_reports_clear_native_prerequisite_error, test_manager_returning_proxy_or_unusable_path_reports_clear_error. 이 테스트들은 `mutate_compiler_test.py`의 `native_tool(name, outer_env)`(rustup 프록시 별칭 해상도, 28행) 헬퍼를 검증하는데, 이 헬퍼는 실행기가 아니라 Python 테스트 쪽 도구예요. Rust 컴파일러 모듈은 이 헬퍼를 두지 않고 `which`와 실제 `RUSTUP_HOME` 전달로 대체했어요(`mutate_compiler_test.rs` 118~124행 주석). 그래서 테스트할 대상이 Rust에는 없어요.
- `tests/mutate_timeout_pin_test.py` 7개: test_an_exited_child_that_overspent_the_budget_is_refused, test_a_shared_log_baseline_does_not_consume_this_childs_budget, test_pinned_constants, test_progress_inside_each_window_resets_the_deadline, test_a_child_without_progress_fails_with_the_no_progress_reason, test_progress_forever_stops_at_the_invocation_budget, test_slow_but_progressing_work_hits_the_hard_ceiling_not_the_deadline. 이 테스트들은 `tests/mutate_test.py`에만 있던 Python 하위 프로세스 하니스 `run_with_progress_budget`·`BudgetExceeded`와 상수 `PROGRESS_LOG_LINES_BUDGET=64`, `STEP_DEADLINE_SECONDS=120`, `HARD_CEILING_SECONDS=600`을 고정해요. Rust 포트는 실행기를 프로세스 안에서 돌려서 자식 예산 하니스가 없고(`mutate_test.rs` 머리 주석), 실행기 자신의 진행 예산 deadline 계약은 deadline 모듈이 맡아요. 하니스 상수를 고정하는 테스트가 무의미하다는 판단이 맞는지는 감사자가 확인해야 해요.

### 그 밖의 비이식·추가 사항

- Python의 `faulthandler.dump_traceback_later` 워치독과 Windows `.bat` cargo 심은 Rust에 대응물이 없어요. 모든 대기는 구성상 경계가 있고(헬퍼가 stdin EOF에서 끝나고 30초 뒤 자기 자식을 죽여요), Rust 가짜 cargo는 sh 스크립트이며 deadline·gitlink 모듈은 `#![cfg(unix)]`예요(각 모듈 머리 주석). 따라서 Windows 프로세스 그룹(Job Object) 정리는 이 SPEC의 테스트로는 단언되지 않았고 AC-4의 릴리스 실행에서만 측정돼요(Decisions의 마지막 줄이 약속한 Rust 이식은 unix 쪽만 있어요).
- Rust 쪽 추가: `runner.rs`의 스레드 로컬 타깃 훅 `install_target_hook`(CLI deadline 테스트가 파이프라인의 단일 `run_target` 호출을 바꿔 끼우는 용도), `mutate_test.rs`의 `FAKE_CARGO`를 `pub(crate)`로 열어 gitlink 모듈이 쓰게 한 것, `GitlinkDir::listdir`가 Python `os.listdir`처럼 `.`와 `..`를 건너뛰게 한 것(빈 초기화 안 된 gitlink가 빈 목록으로 보이도록).
- `runner_smoke.rs`의 18개 테스트는 Python 테스트에서 옮긴 것이 아니라 포트의 핵심부(해시, 인덱스 항목, 상대 경로, 원본 스냅숏, `validate`, 런타임 판정, deadline, 프로세스 그룹 정리, CLI 계약)를 고정하는 새 테스트라서 위 표에 없어요. `mutate_compiler_test.rs`에서 `#[test]` 문자열이 22번 나오는 것은 상수 문자열 2개가 같은 글자를 담고 있기 때문이고, 실제 테스트는 20개예요.
- Python 픽스처 이름 갱신: `src/check_affected.rs`(테스트 모듈 경로 목록의 `tools/mutate.py` → `tools/other_tool.py`), `tests/check_affected_cli.rs`(같은 교체), `tests/repo_scans_table.rs`(`tests/mutate_test.py` 항목 삭제).
- 테스트 구조 변경(카드 체크가 요구한 것, 게이트를 풀지 않았어요): `tests/areas.toml`에 아홉 번째 영역 `mutate_runner`를 올렸고, 같은 파일의 `[isolated]` 표와 `tests/test_area_layout.rs`의 좁은 면제를 더했어요(면제는 그 표에 든 영역의 모듈 중 본문에 `current_exe`가 있는 것, 곧 테스트마다 자기 자신을 다시 실행해 프로세스 상태를 가두는 모듈에만 적용되고, 일반 호출은 그대로 위반이에요; 계획된 트리 테스트가 둘 다 지켜요). `tests/cargo_env_developer_dir.rs`의 환경 비움 스캔은 `mutate_runner` 폴더를 읽지 않아요(이식한 러너는 호출자가 넘긴 환경 맵을 그대로 자식에게 주고 테스트가 그 맵을 단언하므로 공용 `clean_env`를 거칠 수 없어요). compiler 픽스처의 `cargo generate-lockfile`은 `tests/common/cargo.rs`의 `cargo_at`으로 시작해요(`tests/mutate_runner/main.rs`가 그 파일을 불러와요).
- Windows 타깃(`x86_64-pc-windows-msvc`) clippy가 `runner.rs`의 Windows 쪽에서 실제 컴파일 오류를 찾아 고쳤어요(trait 메서드의 unix cfg, 가변 파일 핸들, 클로저의 child 이동, 안 쓰는 import, `Handle::null()`, `unsafe` 밖의 `from_raw_handle`). 모든 테스트 모듈이 POSIX `sh` 가짜 cargo를 쓰는 `#![cfg(unix)]`라서 Windows 빌드에서는 러너 라이브러리를 부르는 곳이 없으므로 `runner.rs`에 `#![cfg_attr(windows, allow(dead_code))]`를 달았어요. Windows 쪽은 빌드·린트만 확인했고 실행은 AC-4의 릴리스 실행이 재요.
- 이전 판의 "main.rs 머리 주석이 미래형" 불일치는 지금 현재형으로 맞아 있어서 해소됐어요.
