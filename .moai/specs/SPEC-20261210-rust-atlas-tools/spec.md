---
id: SPEC-20261210-rust-atlas-tools
title: "남은 Python atlas 도구와 테스트 두 모듈을 Rust로 옮겨요"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "사용자 결정 157(2026-12-10, \"남은 Python 테스트와 도구를 Rust로 옮긴 뒤 배포\")의 슬라이스 (4)이고 결정 131의 위임으로 리더가 추천(기본값, 선택지 1)대로 승인했어요: USER-DECISION 노트 14125, 결정 로그 162행. 대상 SPEC-20261210-rust-atlas-tools revision 1, head dd37544d6bac1d4c11a80504f708ee6dd3af2d70. 리더가 이 digest를 moai spec show로 직접 읽었고 레인 agent-gideon이 같은 값을 다시 읽어 옮겨 적었어요."
  digest: "sha256:b37f15453647c122663289fddd7121ede62b589b675150f337532344a158e7aa"
---

# 남은 Python atlas 도구와 테스트 두 모듈을 Rust로 옮겨요

## Intent

사용자 결정 157(2026-12-10): 남은 Python 테스트와 도구를 Rust로 옮긴 뒤 배포해요. 이 카드 C-921은 그 슬라이스 (4)로, C10a/C10b 계측의 남은 조각이에요: `tools/atlas_baseline.py`(250줄, Issue #2346의 고정 입력 베이스라인·심판)와 `tools/atlas_three_arm.py`(235줄, 3-실험통로 실행기), 그리고 `tests/atlas_baseline_test.py`(메서드 10)와 `tests/atlas_three_arm_selection_test.py`(메서드 9). 호출자를 먼저 확인했어요: 두 도구는 제품 코드·문서·CI 어디에서도 호출되지 않고, 부르는 곳은 테스트뿐이에요(`tests/search_atlas.rs`의 `--judge`, `tests/atlas_three_arm.rs`의 runpy, 그리고 이 카드가 지우는 두 .py 모듈). 그래서 moai 서브커맨드가 아니라 테스트 헬퍼(`tests/common/`)로 옮기는 게 맞아요(D-1). 옮긴 뒤 Python 네 파일은 삭제되고, 이 실험의 측정은 Rust 테스트와 CI만으로 남아요.

## Docs

제품 사용자에게는 변화가 없어요 — 두 도구는 테스트 전용이었어요. 바뀌는 독자는 실험 계측을 돌리는 유지보수자예요. `cargo nextest run --locked --offline --test atlas_baseline`이 committed `baseline.json`과 fresh rg-only 실행을 비교하고, fixture가 바뀐 뒤에는 `MOAI_ATLAS_BASELINE_WRITE=1`을 붙여 같은 테스트를 돌리면 `baseline.json`을 fresh 실행으로 다시 써요(D-3, 하우스 golden 시암과 같은 형태). 3-실험통로 측정은 `cargo nextest run --locked --offline --test atlas_three_arm`으로 돌아요.

## Non-goals

- The check pipeline's Python steps and slots: C-924 owns their removal; this card only deletes its four files and leaves no atlas Python behind.
- `tools/mutate.py` and its seven test modules: C-920's slice of the same user decision.
- The frozen fixtures: `tests/fixtures/atlas/**` (`corpus.json`, `source_snapshot.json`, `baseline.json`) stay byte-identical — no threshold, no task, no snapshot change; the port measures the same pinned numbers.
- A moai subcommand for the atlas measurement: rejected, D-1.
- `tests/areas.toml` and `tools/repo_scans.json`: untouched (D-5).
- Linux·Windows verification of the ported tests: the next release run measures it (card criterion 4 stays open at submit).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The ported baseline helper (`tests/common/atlas_baseline.rs`) shall reproduce the deleted `tools/atlas_baseline.py` — the frozen-input load validation, the rg-only measurement build, the committed-baseline check over the nine keys and the threshold judge — searching with the rg resolved from PATH the `shutil.which` way, with the same exit meanings (0 consistent or passed, 1 refused or failed).
- REQ-2 (REQ-1): IF the rg found on PATH fails a search with an exit other than 0 or 1, THEN the helper shall fail the check and the build with the tool's stderr diagnostic and write no baseline file — the C-910 rule that the PATH wrapper is the one that runs.
- REQ-3: The ported three-arm helper (`tests/common/atlas_three_arm.rs`) shall reproduce the deleted `tools/atlas_three_arm.py` — the three cumulative arms (rg, +Map, +Graph) over the frozen scored tasks, the `literal-evidence-v1` answer selection (Map seeds, the three-hop evidence walk, literal containment hits) and the per-arm judge against the pinned thresholds, writing the same artifact files.
- REQ-4 (REQ-3): IF an operation answer omits results, escapes the frozen scope, reports a stale or different index generation, or exceeds the seed cap, THEN the helper shall fail the arm with the refusal the deleted tool raised.
- REQ-5: Each of the nineteen deleted Python test methods shall keep a Rust test asserting the same behavior — no skip, no `#[ignore]`, no gate weakening — except the methods the SPEC Result names with a reason.
- REQ-6: When the four Python files are deleted, the two Rust harness tests shall drive the ported helpers in place of their python3 spawns — `tests/search_atlas.rs` judging through the helper, `tests/atlas_three_arm.rs` orchestrating through it · failure: none — the subjects are test files only, so a miss is the test failing, not a product path.
- REQ-7: When the four Python files are deleted, the repository shall keep no live reference to their paths from tests, scans or documents · failure: none — the scan table rows are prefix matches that tolerate a dead path (`tests/repo_scans_table.rs:570-575` reads a scope prefix as `starts_with`).
- REQ-8: The C-706 pycache guard test shall be removed once its Python subject (the python3 spawns and the tools import it scanned) is deleted, with its name and reason recorded in the SPEC Result.
- REQ-9: The baseline consistency test shall compare the committed `baseline.json` against a fresh build and rewrite it only when `MOAI_ATLAS_BASELINE_WRITE=1`.
- REQ-10: The atlas measurement shall run only as Rust tests and CI — no hand-run Python and no new product command.

## Acceptance

All checks are Rust tests; the frozen fixtures are read from the checkout and copied into temporary projects, never modified. The ported methods live in two new targets: `tests/atlas_baseline.rs` (10 tests) and `tests/atlas_three_arm_selection.rs` (9 tests) — one Rust test per deleted Python method.

- AC-1 (REQ-1, REQ-9): the committed baseline matches a fresh build through the helper (deleted method 1; the write seam lives here) · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::the_committed_baseline_matches_a_fresh_build)'`
- AC-2 (REQ-1): a live src add/modify/delete cannot change the frozen measurements (T-033 stays 0.0/0.0; baseline bytes unchanged for check and build) · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::a_live_source_add_modify_delete_cannot_change_the_frozen_measurements)'`
- AC-3 (REQ-1): ground truth outside the snapshot is refused even when the live file exists · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::ground_truth_outside_the_snapshot_is_refused_even_when_the_live_file_exists)'`
- AC-4 (REQ-1): twenty-nine real tasks are refused but exactly thirty are accepted, and the check then passes · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::twenty_nine_tasks_are_refused_but_exactly_thirty_are_accepted)'`
- AC-5 (REQ-1): a changed floor or reported minimum is not a consistent baseline, and the file is untouched · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::a_changed_floor_or_reported_minimum_is_not_a_consistent_baseline)'`
- AC-6 (REQ-1): the judge accepts equality and refuses each binding metric regression, naming the one failed metric · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::the_judge_accepts_equality_and_refuses_each_binding_metric_regression)'`
- AC-7 (REQ-1): the judge refuses omitted hard tasks and duplicate rows · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::the_judge_refuses_omitted_hard_tasks_and_duplicate_rows)'`
- AC-8 (REQ-1): mean floors allow a compensating improvement, not per-task floors · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::mean_floors_allow_compensating_improvement_not_per_task_floors)'`
- AC-9 (REQ-2): a tampered snapshot digest refuses the build before any baseline write · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::a_tampered_snapshot_digest_refuses_the_build_before_any_baseline_write)'`
- AC-10 (REQ-2): a PATH rg wrapper that fails searches with exit 2 (passing --version) fails the check and the build with its diagnostic, without writing · verify: `cargo nextest run --locked --offline --test atlas_baseline -E 'test(atlas_baseline::a_search_error_from_the_path_wrapper_fails_check_and_build_without_writing)'`
- AC-11 (REQ-3): graph evidence changes answer selection — the eight pure-selection behaviors (hit set and support edge, edge or evidence removal, query control, Map-required start, raw context unchanged, context-document dedup, fourth hop as context, unknown file refusal) · verify: `cargo nextest run --locked --offline --test atlas_three_arm_selection`
- AC-12 (REQ-3, REQ-4): a graph result reaches answers through the real runner call site (the synthetic binary adapter; raw contexts, operation counts and the judge pinned) · verify: `cargo nextest run --locked --offline --test atlas_three_arm_selection -E 'test(atlas_three_arm_selection::a_graph_result_reaches_answers_through_the_real_runner_call_site)'`
- AC-13 (REQ-6): the harness runs all 42 scored tasks through the ported helper with today's assertions (three arms, operation counts, raw-context sums), and `tests/search_atlas.rs` judges through the helper · verify: `cargo nextest run --locked --offline --test atlas_three_arm --test search_atlas -E 'test(frozen_corpus_three_arm_results_are_scored_and_each_stage_runs) | test(c10a_corpus_through_search_matches_the_rg_baseline_and_passes_the_judge)'`
- AC-14 (REQ-7): no live reference to the deleted Python paths remains (git tracked files and the touched tree) · verify: none — the absence is recorded in the SPEC Result
- AC-15 (REQ-8): the C-706 pycache guard test is gone from `tests/atlas_three_arm.rs`, its name and reason in the SPEC Result · verify: none — recorded in the SPEC Result
- AC-16 (REQ-5): all nineteen ported tests pass on macOS · verify: `cargo nextest run --locked --offline --test atlas_baseline --test atlas_three_arm_selection`
- AC-17 (REQ-10): the next release run's Linux·Windows checks pass the ported targets · verify: none — CI measures it; the card criterion stays open at submit (`--keep-open 4`)

## Scope

- write: `.moai/specs/SPEC-20261210-rust-atlas-tools/spec.md`
- write: `tests/common/atlas_baseline.rs` (new), `tests/common/atlas_three_arm.rs` (new), two `pub mod` lines in `tests/common/mod.rs`
- write: `tests/atlas_baseline.rs` (new, 10 tests), `tests/atlas_three_arm_selection.rs` (new, 9 tests)
- write: `tests/atlas_three_arm.rs` (the harness drives the helper; the python-spawn graph test retires with its subject; the C-706 guard removed), `tests/search_atlas.rs` (the judge call through the helper)
- delete: `tools/atlas_baseline.py`, `tools/atlas_three_arm.py`, `tests/atlas_baseline_test.py`, `tests/atlas_three_arm_selection_test.py`
- read-only: `tests/fixtures/atlas/**` (byte-identical), the `moai` binary under test (`CARGO_BIN_EXE_moai`), `src/**` (no product change), `Cargo.toml` and `Cargo.lock` (no new dependencies)
- forbidden: `src/**` product code, `tests/areas.toml` and `tools/repo_scans.json` (planned untouched; a forced change goes through `card line-lease` and is recorded), content changes to `tests/fixtures/atlas/**`, `skills/moai/**`, `CLAUDE.md`, any test skip, `#[ignore]` or gate weakening, the user's MoAI home state and the machine's real checkout state

## Plan

1. SPEC approval first; no implementation commit before the leader records the digest approval.
2. RED: the helper skeletons (`tests/common/atlas_baseline.rs`, `tests/common/atlas_three_arm.rs`) with signatures and error types, the two new test files with the nineteen ported tests named and failing on the missing helpers, two `pub mod` lines in `tests/common/mod.rs`; the red table goes into a card note.
3. Port `tools/atlas_baseline.py` into `tests/common/atlas_baseline.rs`: `load_inputs`, `build` (materialize, rg search, `measure`, `summary`), `check`, `judge`, `rg_command` (POSIX: scan PATH for an executable `rg`; Windows: scan PATH with PATHEXT; bare `rg` fallback) and `rg_version`.
4. Port `tools/atlas_three_arm.py` into `tests/common/atlas_three_arm.rs`: `select_answers`, `context_document`, and `run` with an operation-adapter closure seam so the pipeline test drives a synthetic binary the way the Python test mocked `subprocess.run`.
5. Green the nineteen tests in `tests/atlas_baseline.rs` and `tests/atlas_three_arm_selection.rs`.
6. Rewire the harnesses: `tests/search_atlas.rs` calls the judge helper; `tests/atlas_three_arm.rs` drives the three-arm helper, retires the python-spawn graph test (replaced by the selection target) and removes the C-706 guard (D-4).
7. Delete the four Python files; confirm no live reference remains (AC-14) and that `tests/areas.toml` and `tools/repo_scans.json` needed no change (D-5).
8. `cargo fmt --all`, clippy in the slot, then `env -u CLAUDE_CODE_SESSION_ID moai check affected --card bee208867e29b0837c61d6b56717d80fa16c7252..<head>` once at READY; fill the SPEC Result (the 10+9 → 10+9 method counts, any named exceptions, the guard removal); `card submit --keep-open 4`; the READY note and `LANE-DONE C-921 READY head=<10hex> (gideon)` to the leader.

## Interview

- none: 방향의 선택은 이미 정해져 있어요 — 대상과 방식은 사용자 결정 157과 카드 본문(슬라이스 (4), REQ-1 원칙 전사), 호출자 확인 결과가 테스트 전용임을 보여 D-1(테스트 헬퍼)이 자연스럽고, 재생성 경로와 가드 처리는 하우스 선례(`card_land_boundary_cli.rs:804-817`의 golden 시암, C-706)가 답을 줘요. 승인 질문은 카드 노트(LANE-BLOCKED kind=decision)로 리더에게 전달돼요.

## Risks

- Windows: the ported rg resolution (PATHEXT) and the fake-wrapper test are written from the Python semantics, but the first real Windows measurement is the next release run (criterion 4, stays open). A miss shows as a red CI run, not a silent loosening — the wrapper-first rule is pinned on POSIX by AC-10.
- Cost: the three-arm harness runs 42 tasks through a real index-build and ops — today's Python version paid the same; visible in `check affected`'s slow phase.
- Overlaps (sequencing): C-918, C-919 and C-920 hold broad `tests/*.rs` scopes — the landing order is the leader's (recorded in the take's landing_overlaps). This card adds new files and edits two named harness files, so joins stay content-clean unless another card touches the same two.
- Python discovery shrink: the check pipeline's Python unittest step sees two fewer modules after this card (C-924 removes the steps later); the C-913/C-910 Windows counts move with it — recorded not_run until CI.
- Baseline pin: the fresh build must match the committed `baseline.json` byte-for-byte on the nine checked keys (AC-1); an rg version disagreement fails the check exactly as the deleted tool did — that is the pin working, not a port defect.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The port lands as test helpers in `tests/common/`, no moai subcommand | every caller is a test (`tests/search_atlas.rs --judge`, `tests/atlas_three_arm.rs` runpy, the two .py modules); no product surface needs it — the dispatch asked for the caller check first | a recorded decision promotes it to a moai command |
| D-2 | rg resolution ports `shutil.which` semantics: POSIX scans PATH for an executable `rg`; Windows scans PATH with PATHEXT; bare `rg` fallback | the C-910 guard requires the PATH wrapper to win; std has no `which`, and `Command::new` cannot run a `.bat` by bare name | simplify after the first Windows release run proves the simple form |
| D-3 | Baseline regeneration is a golden-style seam: the consistency test rewrites `baseline.json` only with `MOAI_ATLAS_BASELINE_WRITE=1` | the house golden pattern (`tests/card/card_land_boundary_cli.rs:804-817`); keeps the `--build` action alive without a product command | drop the seam when the baseline is declared immutable |
| D-4 | The C-706 pycache guard test is removed with the Python subject it guarded | its subject (python3 spawns in the two harness files and the tools import) ceases to exist; a vacuous pass would be a dead guard | reinstate the guard if any python3 spawn returns to the suite |
| D-5 | `tests/areas.toml` and `tools/repo_scans.json` stay untouched | the new test files keep the `atlas_` name fragment (area mapping) and the harness file names are unchanged; the scan rows are prefix matches that tolerate the dead tool path | a `card line-lease` edit if a layout or scan test demands it |

## Result

(구현 뒤 작성)
