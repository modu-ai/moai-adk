# 사례 대응표

지우는 파일의 테스트 사례와 Rust 쪽 자리예요. 파일을 읽어 만든 표이고 테스트는 실행하지 않았어요. "모듈" 은 `tests/card/` 아래 파일이에요.

- R: `github_repo_settings.rs`
- P: `github_product_templates.rs`
- W: `github_workflow_rules.rs`
- "뒤 조각" 표시는 그 단정이 읽는 글을 CI 조각이나 그 뒤 조각이 바꾼다는 뜻이에요. 그런 문자열 단정은 따로 `#[test]` 로 모아서 뒤 조각이 Rust 만 고치게 해요.

## `tests/github_assets_test.py` (46)

| 번호 | Python 테스트 | 모듈 | 비고 |
| --- | --- | --- | --- |
| A1 | test_forms_parse_and_follow_the_form_schema | R | |
| A2 | test_redaction_checkbox_is_required_in_every_form | R | |
| A3 | test_checklist_starts_unchecked_and_decisions_start_on_hold | R | |
| A4 | test_form_set_is_exactly_the_decided_four | R | |
| A5 | test_each_form_sets_at_most_its_one_decided_type_label | R | |
| A6 | test_forms_carry_the_agent_ready_fields | R | |
| A7 | test_boundary_behaviour_is_asked_for_code_changes | R | |
| A8 | test_followup_form_links_the_original_work | R | |
| A9 | test_config_disables_blank_issues_and_links_https_only | R | |
| A10 | test_label_manifest_is_consistent | R | 라벨 파서가 일부를 덮어요. 중복·색·설명 길이·`status:` 없음을 단정해요 |
| A11 | test_rc_axes_follow_the_decided_taxonomy | R | |
| A12 | test_label_manifest_matches_the_recorded_remote | R | `tests/fixtures/github/labels.json` |
| A13 | test_label_scheme_decisions_44_to_49 | R | README 문구도 읽어요 |
| A14 | test_permissions_are_least_privilege | W | |
| A15 | test_ci_builds_carry_the_run_number_on_the_first_attempt_only | W | |
| A16 | test_ci_targets_decide_scope_from_the_base_commit | W | 뒤 조각(CI) |
| A17 | test_audit_gate_reads_verdicts_with_a_read_only_token | W | `tests/audit_gate_cli.rs` 가 일부를 덮어요 |
| A18 | test_every_action_is_pinned_to_a_commit_sha | W | |
| A19 | test_rc_ci_moves_the_full_matrix_after_merge_without_cancelling_it | W | |
| A20 | test_rc_ci_post_merge_macos_waits_are_replaced_by_a_newer_merge | W | |
| A21 | test_every_scope_step_has_the_commit_it_diffs_against | W | 뒤 조각(CI) |
| A22 | test_rc_ci_dependency_cache_is_written_only_by_post_merge_runs | W | |
| A23 | test_rc_ci_runs_tests_with_pinned_nextest_and_doc_tests_separately | W | `tools/local_check.sh` 도 읽어요 |
| A24 | test_rc_ci_runs_every_target_as_a_nextest_and_a_rest_leg | W | 뒤 조각(마지막): python 요약 행, Build 단계 |
| A25 | test_rc_ci_reports_the_rc_ci_check_on_prs_to_the_integration_branch | W | 뒤 조각(마지막): `unittest discover` |
| A26 | test_rc_ci_runs_the_supported_targets_and_fails_when_any_fails | W | |
| A27 | test_rc_ci_reads_a_superseded_push_run_as_neutral_only_through_the_verdict | W | 뒤 조각(CI) |
| A28 | test_label_sync_is_a_dry_run_unless_applied_by_hand | W | |
| A29 | test_no_workflow_names_a_dropped_platform | W | |
| A30 | test_candidate_verification_starts_only_from_a_push_to_a_candidate_branch | W | |
| A31 | test_candidate_values_reach_scripts_through_env_only | W | |
| A32 | test_candidate_runs_the_three_targets_and_one_verdict_needs_all_of_them | W | 뒤 조각(CI) |
| A33 | test_candidate_check_names_are_the_ones_the_tip_gate_ignores | W | 문자열을 다시 쓰지 않고 `flow::is_candidate_check` 에 job 이름을 넣어요 |
| A34 | test_candidate_summary_script_judges_the_same_three_targets | W | 뒤 조각(CI): `tools/candidate_summary.py` 를 글로 읽어요 |
| A35 | test_candidate_target_checks_out_the_pinned_commit_and_counts_the_tests | W | |
| A36 | test_candidate_windows_tools_are_checksummed_before_they_are_unpacked | W | |
| A37 | test_candidate_path_has_no_release_publish_secret_or_write_scope | W | |
| A38 | test_template_carries_the_rc1_pr_contract | R | |
| A39 | test_template_names_the_rust_checker | R | |
| A40 | test_previous_generation_files_are_not_recreated | R | |
| A41 | test_readme_records_the_same_removed_paths | R | |
| A42 | test_check_guard_workflow_judges_from_the_base_checkout | W | 뒤 조각(check_guard) |
| A43 | test_files_step_json_fields_are_valid_gh_names | W | |
| A44 | test_files_step_jq_yields_old_and_new_names_and_the_guard_judges_them | W | `jq` 절반과 목록의 `.github/workflows/**` 를 단정해요. 판정 절반은 D-6 |
| A45 | test_check_guard_reads_files_and_body_from_the_api | W | |
| A46 | test_audit_instructions_read_the_review_rules_from_the_base_ref | R | |

## `tests/github_templates_test.py` (11)

| 번호 | Python 테스트 | 모듈 | 비고 |
| --- | --- | --- | --- |
| T1 | test_every_template_file_is_listed_once_with_all_fields | P | |
| T2 | test_template_sha256_is_the_template_itself | P | 원시 바이트를 해시해요 |
| T3 | test_derived_forms_keep_the_structure_of_their_repository_form | P | |
| T4 | test_no_unresolved_placeholder | P | `src/github_templates.rs` 의 테스트는 코드에 박힌 목록만 봐요. manifest 의 모든 파일을 단정해요 |
| T5 | test_four_forms_are_promoted_in_each_language | P | |
| T6 | test_each_variant_is_written_in_its_language | P | |
| T7 | test_forms_follow_the_form_schema | P | |
| T8 | test_label_template_is_secret_free | P | |
| T9 | test_no_template_carries_this_repository | P | |
| T10 | test_product_labels_are_one_list_without_remote_state_or_area_seeds | P | |
| T11 | test_form_labels_exist_and_product_labels_are_this_repository_labels | P | |

## `tests/github_inventory_test.py` (17)

| Python 테스트 | 처리 |
| --- | --- |
| test_fixtures_carry_no_secret_or_personal_shapes | R 로 옮겨요 |
| test_argv_is_always_an_explicit_get | 수집기와 함께 버려요 |
| test_body_or_method_arguments_are_refused | 수집기와 함께 버려요 |
| test_recorded_request_log_is_get_only | 수집기와 함께 버려요 |
| test_source_names_no_writing_method_flag | 수집기와 함께 버려요 |
| test_pull_request_key_separates_prs | 수집기와 함께 버려요 |
| test_issue_redaction_keeps_only_the_whitelist | 수집기와 함께 버려요 |
| test_axes_and_unknown | 수집기와 함께 버려요 |
| test_inventory_counts_every_remote_label | 수집기와 함께 버려요 |
| test_build_is_deterministic | 수집기와 함께 버려요 |
| test_schema_fields_and_projects | 수집기와 함께 버려요 |
| test_manifest_reconciliation_is_reported | 수집기와 함께 버려요 |
| test_projects_unavailable_without_scope | 수집기와 함께 버려요 |
| test_eight_form_paths_are_hashed | 수집기와 함께 버려요 |
| test_adopted_forms_match_the_assets_test | 수집기와 함께 버려요 |
| test_every_open_issue_is_mapped | 수집기와 함께 버려요 |
| test_candidates_need_a_reason | 수집기와 함께 버려요 |

`tests/github_inventory_collect.py` 에는 테스트가 없어요.
