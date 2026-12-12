---
id: SPEC-20261202-internal-docs-private
title: "Keep internal development docs out of git; docs-site is the public docs"
status: approved
revision: 5
created: 2026-12-02
approval: {by: user, at: 2026-12-02, basis: "감사 수리의 Result 본문 편입 개정(REQ·AC 무변경, ## Result 절 추가와 result.md 형제 파일 삭제)에 대한 사용자 선택: 결과 넣어 다시 승인 (추천)", digest: "sha256:8cdfa91b454b57d712139155b397a98b9c3ecbf41370825f1cc5b2143d911d59"}
---

# Keep internal development docs out of git; docs-site is the public docs

## Intent

User decision 2026-12-02: moai-adk is an open-source project; the online docs (`docs-site`) are the public documentation and internal development documentation is private. Today the tree tracks 341 files under `docs/` and a set of one-off research inventories under `.moai-cli/manifests/`; several carry operator home paths. This change takes them out of the tracked tree while keeping every file on the working tree, and repairs every reader so a fresh clone builds and tests without them.

## Docs

none: the change moves internal development documentation and one-off research inventories out of the public tree; product behavior, command surface and the docs-site pages are unchanged. The only reader-visible text change is the README and one runtime note no longer pointing into the private folder.

## Interview

- Q1: docs/ 비공개 전환 방향과 내부 문서를 읽는 Python 테스트 처리는요? → A: 방향 "승인 (추천)", Python 테스트 "그 테스트를 지우기"(사용자 2026-12-02, 리더 세션 선택, 카드 결정 노트). 개정 2로 반영.
- Q2: 지운 테스트의 검사는 어떻게 하나요? → A: "꼭 python으로 해야 하나? rust나 sh가 더 낫지 않나?"(사용자 2026-12-02, 개정 2 재질문에 대한 답) — 개정 3으로 반영: 지우되 지킬 검사는 이번 카드에서 Rust로, sh는 제품 스크립트에만.
- Q3: 이 수정본으로 승인할까요? → A: "승인 (추천)"(사용자 2026-12-02, 개정 3 질문에 대한 답). 기록 전 digest 재출력으로 sha256:c5e4f4d48dbb6b576b0df039adf8420312ccb1ff2175038e6ee653d4413306c6 일치 확인. 개정 1·2 digest는 폐기.
- Q4: 개정 4(구현 계획 측정이 드러낸 두 가지): 측정 결과 REQ-5가 요구하는 판독기 파일이 처음 적은 것보다 22개 더 있어 Scope의 write 목록을 실측 전체로 넓혔고, 검사기가 SPEC 안의 경로 형태 예시까지 세기 때문에 D-6에서 그 예시 문구를 뺐어요. REQ·AC 본문은 그대로예요. → A: "승인 (추천)"(사용자 2026-12-02, 개정 4 질문에 대한 답). 기록 전 digest 재출력으로 sha256:c7628bf1666a35e2021faf6afd2c463721dc877d6d9b539b7e03ed6c3e517469 일치 확인. scope 확대 판단도 이 답으로 사용자 확인.

## Non-goals

- No history rewrite: the 341 `docs/` files stay in past commits; only the tip stops tracking them.
- No page moves into `docs-site`: its 100 content pages (en, ja, ko, zh) already hold the user-facing documentation. Restoring deep README links into `docs-site` belongs to the release-gate docs card.
- No edit to `skills/moai/`: its `docs/later.md` wording names a per-project convention, not this repository's files.
- The interactive installer surface is not ported here: the pty menu, the `curl … | sh` terminal runs, the PowerShell installer and the real-binary end-to-end stay with the rust-only-finish program's remaining slices (its inventory names them; D-9).
- No edit to `src/help.rs` command examples (`docs/decisions/bundle.md` and friends are per-project example paths, not this repository's files).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When this change lands, the tracked tree shall name no file under `docs/`.
- REQ-2 (REQ-1): IF a `docs/` file is removed from the index, THEN the working tree shall keep that file on disk with bytes unchanged.
- REQ-3: The `.gitignore` file shall ignore `docs/`, `.mcp.json`, `/references/`, `/.claudeignore`, `/.git_hooks/`, `/.gitlab/`, `/.worktreeinclude`, `*.tip-merged`, and the private manifest entries `assignments.json`, `baseline/`, `github-issues.json`, `github-duplicate-map.json`, `github-settings-inventory.json`, `issue-design-research.corrected.json`, `issue-design-research.json` under the manifests folder.
- REQ-4: The tracked set shall keep `.moai-cli/manifests/legacy-asset-map.json`, `.moai-cli/manifests/generation.json`, `.moai-cli/manifests/github-forms.sha256`, and `.moai-cli/manifests/profile-baseline.json` when this change lands. · failure: none — a keep-state has no failure step.
- REQ-5: No Rust source or test file shall open a `docs/` file of this repository at run time or compile time after this change.
- REQ-6 (REQ-5): IF a Rust assertion exists only to check a `docs/` file's text, THEN the change shall retire that assertion with its reason recorded on the branch instead of copying the file's text into the tracked tree.
- REQ-7: Every tracked file outside `tests/fixtures` shall hold no occurrence of the operator home path after this change.
- REQ-8: The README files shall point every public-documentation reference away from `docs/`.
- REQ-9: The runtime user-facing text shall name no `docs/` path of this repository after this change.
- REQ-10: When this change lands, the tree shall hold none of the six Python test files that read a `docs/` file of this repository. · failure: none — a removal rule has no failure step.
- REQ-11: Each check of the six files that verifies product behaviour against tracked files or a temporary project shall run again as a Rust test of this change.
- REQ-12 (REQ-11): IF a check of the six files verifies only the text of a `docs/` file of this repository, THEN the change shall drop that check with its reason recorded on the branch.

## Acceptance

- AC-1 (REQ-1, REQ-2): `git ls-files docs/` prints nothing, and the files still exist on the working tree. · verify: `git ls-files docs/ && git status --short docs/`
- AC-2 (REQ-3): `git check-ignore` names `docs/`, the local-only paths, and the private manifest entries. · verify: `git check-ignore -v docs/lane-rules.md .mcp.json references/a .claudeignore .git_hooks/a .gitlab/a .worktreeinclude a.tip-merged .moai-cli/manifests/github-issues.json .moai-cli/manifests/baseline/rc1-baseline.json`
- AC-3 (REQ-4): `git ls-files .moai-cli/manifests/` prints exactly the four keeper files named in REQ-4. · verify: `git ls-files .moai-cli/manifests/`
- AC-4 (REQ-5, REQ-6): the reader gate over Rust files prints nothing. · verify: `git grep -c -E 'include_str!\("\.\./docs/|include_bytes!\("\.\./docs/|read_to_string\("docs/|read\("docs/|read_to_string\(root\.join\("docs/|fs::read\("docs/' -- '*.rs'`
- AC-5 (REQ-7): the tree scan reports no `absolute_path` finding (`counts.absolute_path` is 0; it is 14 on the base, measured 2026-12-02). · verify: `moai check-tree .`
- AC-6 (REQ-8, REQ-9): the README and runtime-text link gate prints nothing. · verify: `git grep -c -E '\]\(docs/|docs/troubleshooting\.md' -- README.md README.ko.md src/session.rs`
- AC-7 (REQ-10): `git ls-files` prints nothing for the six Python test files of REQ-10. · verify: `git ls-files tests/host_matrix_test.py tests/install_script_test.py tests/release_rehearsal_test.py tests/oss_docs_test.py tests/space_applied_record_test.py tests/claude_statusline_wrapper_test.py`
- AC-8: docs-site still builds. · verify: `npm --prefix docs-site run build`
- AC-9 (REQ-1, REQ-3, REQ-5): the card receipt passes on the final head. · verify: `moai check affected --card 52d04d830c118aca6ac1dee050a07ac850bbfe72..HEAD`
- AC-10 (REQ-11): the three ported Rust test targets exist and pass. · verify: `cargo test --locked --test install_script_cli --test statusline_wrapper_cli --test docs_scans`

Gate measurements on the base (2026-12-02, this session): AC-4's pattern matches 24 lines today, AC-5's scan counts 14 `absolute_path` findings, AC-6's pattern matches 3 files — all three gates are live before the change and must be silent after.

## Scope

- write: `.gitignore`
- write: `docs/` (index removal only)
- write: `README.md`
- write: `README.ko.md`
- write: `.moai-cli/manifests/` (index removal of the private entries)
- write: `.moai/specs/` (home-path scrub of 13 files; this SPEC)
- write: `src/heavy_slot.rs`
- write: `src/main.rs`
- write: `src/session.rs`
- write: `src/update_tidy.rs`
- write: `src/versioning.rs`
- write: `src/check_fast.rs` (the LEDGER row that names the removed `rule_history_guard` target)
- write: `CLAUDE.md` (only the sentences the user types in the lane window; the lane never drafts them)
- write: `tests/repo_claude_md.rs`
- write: `tests/state_folder_mentions.rs`
- write: `tests/card/**` (the reader repairs under the card-test folder)
- write: `tests/next_flow_skill_scan.rs`
- write: `tests/launcher_retire_role_flags.rs`
- write: `tests/launcher_role_flags.rs`
- write: `tests/launcher_permissions_setting.rs`
- write: `tests/launcher_settings_receipt.rs`
- write: `tests/retired_host_words.rs`
- write: `tests/leader_reclaim_guidance.rs` (removed whole)
- write: `tests/self_check_script.rs`
- write: `tests/troubleshooting_doc.rs` (removed whole)
- write: `tests/rule_history_guard.rs` (removed whole)
- write: `tests/sync_marker_form.rs`
- write: `tests/skill_references_scan.rs`
- write: `tests/repo_small_mismatches.rs`
- write: `tests/product_cli.rs`
- write: `tests/audit_reads_by_object_id.rs`
- write: `tests/manifest_merge_driver_cli.rs`
- write: `tests/integration_guard_install.rs`
- write: `tests/integration_guard_repoint.rs`
- write: `tests/lane_next_rules.rs`
- write: `tests/lane_run_cli.rs`
- write: `tests/cli_text_citations.rs`
- write: `tests/go_state_classes_cli.rs`
- write: `tests/project_layer_follow_ups.rs`
- write: `tests/sdd_guidance.rs`
- write: `tests/statusline_numbers_only.rs`
- write: `tests/shipped_text_never_runs_moai_cli.rs`
- write: `tests/check_affected_modes_cli.rs`
- write: `tests/improve_note_cli.rs`
- write: `tests/improve_plan_cli.rs`
- write: `tests/bundle_body_cli.rs`
- write: `tests/bundle_build_cli.rs`
- write: `tests/bundle_verify_cli.rs`
- write: `tests/fixtures/shipped_text_moai_cli/allow.tsv`
- write: `tests/fixtures/state_folder_literals/allow.tsv` (the two Rust port files' literal rows)
- write: `tests/host_matrix_test.py` (removed)
- write: `tests/install_script_test.py` (removed)
- write: `tests/release_rehearsal_test.py` (removed)
- write: `tests/oss_docs_test.py` (removed)
- write: `tests/space_applied_record_test.py` (removed)
- write: `tests/claude_statusline_wrapper_test.py` (removed)
- write: `tests/install_script_cli.rs` (new, the Rust port)
- write: `tests/statusline_wrapper_cli.rs` (new, the Rust port)
- write: `tests/docs_scans.rs` (new, the Rust port)
- write: `tests/repo_scans_table.rs` (rows that name the removed files, and the completeness rows for the new files)
- write: `tests/home_tidy_cli.rs` (the stale comment that names the removed `operations_doc` module)
- line-lease: `tools/repo_scans.json` (the `design-review-fixes` rule is removed through `card line-lease`, never a card scope)
- read-only: the leader checkout evidence folder `target/leader/hygiene/`
- forbidden: rewriting the history of `docs/` (no filter, no rebase of published commits)

## Plan

1. Commit this SPEC on the branch first; widen the card scope to the write list above.
2. Untrack: `git rm --cached` the 341 `docs/` files and the 15 private manifest entries; add the REQ-3 rules to `.gitignore`.
3. Scrub the operator home path from the 13 `.moai/specs` files (replace the home prefix with `~`, record each file in the Result).
4. Rewrite the README and README.ko links (REQ-8) and the `src/session.rs` runtime note (REQ-9).
5. Repair the Rust readers per the measured list: convert reads to temporary-project fixtures where the point is behavior (fixture creators are unaffected by ignore rules), retire private-text assertions per REQ-6 with the reason in the Result; remove the two `include_str!`s (`src/heavy_slot.rs`, `src/main.rs`).
6. Drop the stale `docs/` rows of `tests/fixtures/shipped_text_moai_cli/allow.tsv` and align the atlas fixtures with the untracked set.
7. Port the kept checks to three new Rust test files (REQ-11, D-8): `tests/install_script_cli.rs` (the non-interactive install.sh surface), `tests/statusline_wrapper_cli.rs` (the wrapper lookup chain), `tests/docs_scans.rs` (public-file hygiene); drop the docs-text-only checks with their reasons in the Result.
8. Delete the six Python test files (`git rm`) and update the scanner rows that name them (`tests/state_folder_mentions.rs`, `tests/repo_scans_table.rs`).
9. Apply the user-typed CLAUDE.md sentences (they arrive in the lane window; see D-7).
10. Run the AC gates, `cargo fmt`, `cargo clippy`, then `moai check affected --card` on the final head; write the READY note.

## Risks

- Overlapping reservations: another open card holds `README.md`, a `docs-site` page and a SPEC folder; another holds `README.md`. Edits here may conflict at landing; the READY note names the order and the files.
- The shipped-text scan and the state-folder scan read the tracked file set; stale allowlist rows fail loudly at step 9 and are fixed in step 6.
- `moai check affected` maps `docs/**` paths from the areas table; the mapping still works because the files stay on disk.
- Deleting `tests/install_script_test.py` before the interactive port exists leaves the pty menu, the `curl … | sh` terminal runs and the PowerShell installer without automated checks until the rust-only-finish program lands its remaining slices; this SPEC ports the non-interactive surface so the largest part stays protected (D-8, D-9).
- The three ports are new Rust test files of real size; `moai check affected` picks them up for ranges that touch `install/`, `tools/`, and the public files, adding load by design.
- Fresh clones lose `docs/` entirely: every Rust reader is repaired here, and the readers among the Python tests are deleted or ported, so no test depends on an ignored file.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Keep `.moai-cli/manifests/legacy-asset-map.json` (a Rust test reads it), `generation.json` and `profile-baseline.json` (live product state) and `github-forms.sha256` tracked; untrack only the card-named one-off inventories (14 files). | card body + reader greps of this session, 2026-12-02 | add them back to the tracked set |
| D-2 | `skills/moai` keeps its `docs/later.md` convention wording (3 lines); no change. | the lines name a per-project convention, not this repo's files | reword in a later card if the convention moves |
| D-3 | Source comments may keep citing design docs under `docs/` (the files stay on the dev tree); only run-time and compile-time opens change. | the card fixes readers, not citations | reword citations in a later card |
| D-4 | User-facing pages stay in `docs-site` (already there); the README loses its `docs/` links now and a later docs card restores deep links into the site. | user decision 2026-12-02 (docs-site is the public docs) | re-add links when the site holds the pages |
| D-5 | The six Python test files are deleted, and the checks still worth keeping are re-homed as Rust tests in this change (user selection "그 테스트를 지우기", then, on the revision-2 re-ask, "꼭 python으로 해야 하나? rust나 sh가 더 낫지 않나?", 2026-12-02, relayed by the leader). Tests follow the Rust-only rule; `sh` is only ever the product script under test (`install.sh`), never a test language. The no-Python order stands: no Python is written or run by this change. | user decisions 2026-12-02 | restore the files from git history; the Rust ports stay as the checks of record |
| D-6 | This SPEC holds no operator home path anywhere: the AC-5 gate is the product's own tree scan (`moai check-tree .`), whose verify line names no path, and earlier revisions' character-class spelling is gone because the scan counts it too. | SPEC rule files refuse home paths (2026-12-01 lesson); the tree scan measured the character-class form as a hit, 2026-12-02 | none needed |
| D-7 | `CLAUDE.md` sentences are typed by the user in the lane window; the lane places exactly that text and commits it. The needed edits: the pointers to `docs/lane-rules.md`, `docs/leader-rules.md`, `docs/claude-md-rule-provenance.md`, `docs/decisions-2026-11-08.md`, `docs/later.md`, `docs/session-hub-research-2026-11-08.md`, `docs/agents-md-maintenance.md` (files stay on disk but leave the public tree), and the sentence that calls the integration branch a local branch (landings sync it to the origin). | CLAUDE.md changes only through a card whose write scope names it; the user types lane-window edits | the user re-edits CLAUDE.md |

## Result

- AC-1: met — `git ls-files docs/` prints nothing at the repair head and every `docs/` file stays on disk. The merged tip had added five `docs/` files back into the index through clean auto-merge sides (three new operations fragments, two inbox captures); they are untracked again with bytes unchanged, and the 341 originals stayed untracked on disk since slice 1.
- AC-2: met — `git check-ignore -v` names `docs/`, the local-only paths, and the private manifest entries (the rules are unchanged since slice 1).
- AC-3: met — `git ls-files .moai-cli/manifests/` prints exactly the four keeper files.
- AC-4: met — `moai check-tree .` reports no `absolute_path` finding.
- AC-5: met — the reader gate over `*.rs` prints nothing tree-wide, including the two join-shaped readers and the fixture-converted merge-machinery test the merge surfaced after the first audit.
- AC-6: met — the README and runtime-text link gate prints nothing.
- AC-7: met — `git ls-files` prints nothing for the six Python test files.
- AC-8: met — `npm --prefix docs-site run build` succeeds (node 24 from nvm; the site is untouched by the card).
- AC-9: met — the receipt `check affected --card fc0d3132d611..HEAD` passes on the repair head; the summary line is quoted in the READY note.
- AC-10: met — the three ported Rust test targets pass (`install_script_cli` 34, `statusline_wrapper_cli` 36, `docs_scans` 18 checks); the dangerous-path throwaway for the guard's own commit-allowance ran in the card's sibling work (its record lives there).

REQ-12 retired-assertion reasons. Every retired assertion below checked only the text of a `docs/` file that leaves the public tree, so REQ-5 forbids re-opening it; wherever the test also pinned behavior, that half was kept. The private text was never copied into the tracked tree.

- Whole-file retirements, reason "every check in the file reads a now-private `docs/` file": `tests/leader_reclaim_guidance.rs` (3 tests, all read `docs/leader-rules.md`), `tests/troubleshooting_doc.rs` (its subject is the private troubleshooting page; the runtime-note behavior stays pinned by the flipped assertions in `tests/launcher_permissions_setting.rs`), `tests/rule_history_guard.rs` (all checks read `docs/rule-history.md`).
- Whole-test retirements in repaired files, reason "the assertion's only subject was the private file's text": `tests/repo_claude_md.rs` — `lane_rules_keep_the_operator_as_the_only_one_who_opens_sessions`, `the_decisions_log_holds_no_transcribed_row`, `decisions_log_records_the_agents_md_removal_and_this_rewrite`; `tests/card/followup_per_spec_rules.rs` — `leader_and_lane_rules_name_the_later_list`; `tests/card/recurring_problems_rule.rs` — `the_provenance_table_names_the_instruction_and_its_causes`; `tests/cli_text_citations.rs` — `rationale_has_a_section_per_cleaned_file`; `tests/retired_host_words.rs` — `product_docs_have_no_retired_host_words` (all ten subjects private); `tests/self_check_script.rs` — `the_lane_loop_contract_row_names_the_worktree_target`, `the_how_to_commands_set_no_target_dir`; `tests/launcher_role_flags.rs` — `bible_ac6_the_decisions_log_carries_the_replacing_line`; `tests/launcher_retire_role_flags.rs` — `the_docs_name_the_effort_default_of_each_host`; `tests/lane_next_rules.rs` — `next_card_leader_clause_is_in_the_lane_rules`, `next_card_leader_clause_mutants_are_caught`; `tests/product_cli.rs` — `card_ledger_wording_decision_row_replaces_the_forge_only_row`; `tests/go_state_classes_cli.rs` — `the_product_path_rows_describe_the_move_of_the_root_files`; `tests/sdd_guidance.rs` — `the_decisions_log_supersedes_the_acc_clause`; `tests/integration_guard_install.rs` — `ac7_the_operations_documents_name_the_third_hook_the_record_the_line_and_the_codes`; `tests/integration_guard_repoint.rs` — `ac7_the_operations_documents_name_the_repoint_the_receipt_folder_and_the_withheld_hook`; `src/main.rs` — the `operations_doc` test module (its subject `docs/design-review/appendix/interfaces.md` and the fragments folder go private).
- Doc-half retirements, reason "the half pins private document text; the behavior half of the same test is kept": the provenance halves of `tests/card/recurring_problems_rule.rs` (`the_korean_wording_rule…`) and `tests/lane_next_rules.rs` (`the_retired_plan_comment_rule…`), the provenance block of `tests/card/followup_per_spec_rules.rs` (`recurrence_and_remote_failure_rules_use_the_later_list`), the `docs/rust-product-path.md` array entry of `src/heavy_slot.rs`'s three-text test, the `release-attestation.md` include halves of both `tests/card/release_suite.rs` tests, the lane-rules and hand-off halves of `tests/card/card_ready_leftovers_cli.rs`, the lane-rules halves of `tests/next_flow_skill_scan.rs` (`work_renews_before_waiting`, `worktree_entry…`, the two file arrays), the `pr-contract.md` assertion of `tests/sync_marker_form.rs`, the `docs` walk entry and LANE_RULES/BASELINE rows of `tests/audit_reads_by_object_id.rs`, the `docs/later.md` assertion of `tests/card/recurring_problems_rule.rs` (`the_rule_sentences_kept…`), the user-entry-draft half of `launcher_role_flags.rs`'s `bible_ac5…`, the three docs entries of `launcher_retire_role_flags.rs`'s `LIVE_FILES`, the `SPEC` const and §6-row block of `tests/product_cli.rs`, the `cleanup_plan.md` half of `tests/project_layer_follow_ups.rs`, the DOC-based assertions of `tests/statusline_numbers_only.rs`, the `ledger_reservation.md` doc half of `tests/card/card_generated_scope.rs`, the bundle doc halves of `tests/bundle_body_cli.rs`, `tests/bundle_build_cli.rs`, `tests/bundle_verify_cli.rs`, the `card.md` doc halves of `tests/card/card_criterion_add_cli.rs`, `tests/card/card_guard_cli.rs`, `tests/card/card_line_lease_cli.rs`, `tests/card/card_scope_widen_cli.rs`, `tests/card/card_timeline_cli.rs`, the two doc-only tests of `tests/check_affected_modes_cli.rs`, the `is_file` halves of `tests/improve_note_cli.rs` and `tests/improve_plan_cli.rs`, the `operations_document()` helper and its test of `tests/lane_run_cli.rs`, and `launcher_settings_receipt.rs`'s operations-document test.
- Data-row retirements, reason "the row names a path that left the tracked set, so the scan's own staleness checks would fail on a fresh clone": the twelve `docs/` KEPT rows and the two prefix strings of `tests/state_folder_mentions.rs`, the Python-file rows of the same table, the nineteen `docs/` rows of `tests/fixtures/shipped_text_moai_cli/allow.tsv` (dropped together with the GUIDES list that read those files), the ten `docs/` entries of `shipped_text_never_runs_moai_cli.rs`'s GUIDES list, the `design-review-fixes` rule, the `include-str-release-suite` and `reads-docs` rules and every `docs/` entry of `tools/repo_scans.json`, and the stale exemption rows of `tests/repo_scans_table.rs`.
- Conversions (not retirements): `tests/hot_file_ops_merge.rs` writes synthetic fixture documents into its temporary repository instead of copying the private ones.
- Handover (not this card's work): `SUPPORT.md` keeps one `docs/support-matrix.md` relative link until the next docs card re-homes it; the deleted Python checks' interactive installer surfaces (pty menu, `curl … | sh`, `install.ps1`, real-binary end-to-end) stay on the rust-only-finish program's remaining list.
| D-8 | Per-file verdict for the six Python test files (the user's "Rust로 옮김 / 이유 적고 뺌" split): `tests/install_script_test.py` → port the non-interactive install.sh surface to `tests/install_script_cli.rs` (release picking from feed and REST list, draft and pre-release skips, HeadVer channels and pinning, archive layout with version folders, hard links and command links, checksum verification, second-run no-write, language flag/env/locale recording and refusals, `--help` and HeadVer wording, platform detection with a fake `uname`, `sh -n` parse, shellcheck when installed); the pty menu, `curl \| sh` terminal runs, `install.ps1` and the real-binary end-to-end are not ported here. `tests/claude_statusline_wrapper_test.py` → port the wrapper lookup chain and stdin byte passthrough (38 checks, fake HOME names with metacharacters) to `tests/statusline_wrapper_cli.rs`; the one check that reads the design document's text is dropped (its subject goes private). `tests/oss_docs_test.py` → port the public-file hygiene checks (secret shapes, personal absolute paths, e-mail addresses, internal operation records, allow-listed query URLs, relative links resolving, byte-identical Apache-2.0 LICENSE, HOLD placeholders) to `tests/docs_scans.rs`; the `docs/llms.txt` entry is dropped (goes private). `tests/host_matrix_test.py` → dropped: its subject `docs/host-support-matrix.md` leaves the public tree, and REQ-5 forbids a public-repo test opening it; the matrix returns as a public docs-site page later and is checked then. `tests/release_rehearsal_test.py` → dropped: its subject `docs/release-rehearsal-2026-11-12.md` goes private. `tests/space_applied_record_test.py` → dropped: its subjects `docs/design-review/applied.md` and `pages.tsv` go private; the scan-registry rule `design-review-fixes` is removed with it in the same change. | user decision 2026-12-02 (revision 3 direction) + this session's file reads, 2026-12-02 | the dropped checks come back when their subjects become public again; the deferred installer surfaces return with the finish program's slices |
| D-9 | The three port files reuse the replacement paths the rust-only-finish program's inventory (`SPEC-20261121-rust-only-inventory`) already names for these files (`install_script_cli.rs`, `statusline_wrapper_cli.rs`, `docs_scans.rs`), so its later slices extend the same files instead of forking them; the surfaces this SPEC defers stay on that program's list, and the files it planned to drop elsewhere are not re-created here. | coordination with `SPEC-20261125-rust-only-finish`, whose submitted head touches none of the six files (checked 2026-12-02) | none needed; the inventory rows update when that program resumes |
