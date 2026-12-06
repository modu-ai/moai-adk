---
id: SPEC-20261206-test-split
title: "체크 한 번의 테스트를 빠른 묶음과 느린 묶음으로 나누고 영향받는 것만 돌려요"
status: approved
revision: 1
created: 2026-12-06
approval: {by: user, at: 2026-12-06, basis: "리더 USER-DECISION 노트 13169(D-1 조건부 인정과 SPEC 승인)와 13175(D-5 추가), 결정 기록 293·294행(15:34 KST): 추천대로 승인. 작성 레인이 digest를 다시 읽어 같은지 확인하고 옮겨 적음", digest: "sha256:9b758812c0dc5063b343daa5c28807a10d6a876f80f25bbb197786d419771e94"}
---

# 체크 한 번의 테스트를 빠른 묶음과 느린 묶음으로 나누고 영향받는 것만 돌려요

## Intent

One wide check run costs 48 minutes of wall time, and a lane waits for it again after every failure. The numbers below come from the recorded logs of `target/check-affected-*/` (162 test logs, 828 summary files, read 2026-12-06 15:20 KST); no new test run was made for them.

- The full test step of the 6c3d0e160b head ran 11,102 tests in 549 binaries: 2,869 s wall at 5 threads. The sum of the per-test times is 14,327 s, so the five threads were never idle.
- 8,798 integration tests (each starts the `moai` binary, most also a temporary git repository and a temporary HOME) take 13,910 s, 97% of the total. 2,304 unit tests take 417 s. One binary, `card`, holds 1,786 tests and 2,436 s.
- Time sits in the middle, not in a tail: 8 tests of 60 s or more and 47 of 20 to 60 s take 2,189 s (15%); 527 of 5 to 20 s and 2,435 of 1 to 5 s take 9,974 s (70%); the 8,085 tests under 1 s take 2,165 s (15%).
- The machine has 16 CPUs and 128 GiB; the check runs 4 or 5 threads (89 summaries say 4, 739 say 5) and `uptime` read a load average of 69.6 at 15:20 KST. The same 3,153 tests (each over 0.5 s in the first run) took 15,023 s summed in one recorded run and 6,581 s in another run of the same thread count (ratio 0.44, median per-test ratio 0.47): wall time follows machine load more than test cost, so more threads alone do not help and less work per check does.
- 149 of the 828 recorded runs failed in the test step (295 failed in all; 124 stopped before the test step). Of 379 recorded `FAIL` lines the most repeated are file-scan and table tests: `the_repository_tests_stay_within_the_state_folder_baseline` 60, `area_table_maps_every_real_test_file` 31, `this_repository_manifest_is_what_the_tool_writes` 16, `source_manifest_covers_every_package_file` 16, `every_walking_test_file_is_listed_or_exempt` 14. The 109 tests of those binaries take 20 s in total, yet a failing run reports them only when the whole step ends.
- Replay of the 24 recorded runs that failed in the test step (their base and head still exist) through today's `check affected --card --list`: of 59 failing tests, 42 have their test binary in the selection, 9 are lib unit tests (not judged by binary), and 8 are not selected, in 6 of the 24 ranges. All 8 are repository-wide scan tests (`state_folder_literal_scan` 4, `test_area_layout`, `windows_unix_gate_scan`, `test_identity_list_2878`, and the test `the_repository_specs_pass_check` of `spec_cli`). They cost seconds, so the scan group always runs whole whatever the selection says (REQ-1). A further real miss, from the leader's record, was a shared function whose callers' test files the review's card set did not run (`card_land_sync_cli` and `card_leader_release_cli`); today's selection of that head's range names both, and they are fixed samples (REQ-7).
- Landing runs the wide set once per batch (about the 2,869 s above) although every head arrived with its own card-set receipt, and the full `cargo test` runs every five landings on top.

So the cost has three parts: failures found late, work that no change touched, and load. This SPEC orders the test step so cheap failures stop it early, bounds the slow tests, sets the thread count from the machine, proves the selection omits nothing on fixed samples and recorded failures, and puts the landing question to the user.

## Docs

none: the groups, the time limit and the summary words are developer-facing; the lane guide names the new `stopped_at=test_scan` style and `timeout=` words in the same change that adds them.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 열린 선택은 `## Decisions` 와 카드의 결정 노트에 있고, 사용자가 D-1(조건부 인정)과 D-5를 추천대로 골랐어요.

## Non-goals

- Deleting, skipping or weakening any test, or lowering a gate, without a recorded user decision.
- Changing what a READY note must carry, or who lands.
- Making one integration test cheaper (a shared fixture template instead of a fresh repository per test): measured here, built in a later card.
- A new measurement run of the whole test suite before the leader lifts the hold on measurement runs.

## Requirements

- REQ-1: When the test step starts, the check shall run the scan group, then the fast group, then the slow group, the fast and slow groups with the range's selection and the scan group whole whatever the selection.
- REQ-2 (REQ-1): IF a group fails, THEN the check shall start no later group and write `stopped_at=test_scan` (or `test_fast`, `test_slow`), the failing test names and the later groups as `not_run` in the summary.
- REQ-3: The nextest profile shall define the scan group as the repository-wide scan and table tests (the binaries `state_folder_literal_scan`, `test_area_layout`, `source_manifest_facts`, `repo_scans_table`, `cargo_env_developer_dir`, `windows_unix_gate_scan`, `orca_optional_3005`, `ac_command_lint`, `test_identity_list_2878` and the test `the_repository_specs_pass_check` of `spec_cli`) and the slow group as the tests that took 20 s or more in the recorded full run, and leave every other test to the fast group.
- REQ-4: The nextest profile shall end a slow-group test that runs past 180 s (a `slow-timeout` period of 60 s with `terminate-after` 3) as a failure.
- REQ-5: When the nextest output holds a `TIMEOUT` line, the check shall name each timed-out test after `timeout=` in the summary · failure: none — a log without a `TIMEOUT` line adds nothing to the summary.
- REQ-6: The check shall take its test-thread count from the machine's CPU count divided by the heavy-slot maximum, at least 2, unless the caller sets `NEXTEST_TEST_THREADS`.
- REQ-7: When a fixed sample range (docs only, ordinary direct code change, shared-rule change, and a change to a shared function whose callers sit in other test files, the sample being the range that missed `card_land_sync_cli` and `card_leader_release_cli`) is selected, the selection shall hold every test binary that the sample's committed expectation lists · failure: none — a missing binary is REQ-8's test failure.
- REQ-8 (REQ-7): IF a binary of the expectation is missing from the selection, THEN the replay test shall fail and name the sample and the binary.
- REQ-9: The replay test shall select, for each recorded past test failure (range and failing test), a set that holds the failing test's binary, the scan group counting as selected.
- REQ-10: When `land-batch` lands heads whose joined range touches no wide-class path (permission, hub, audit floor, ledger storage), it shall run the join's selection in place of the wide set and keep the full run on the tip every five landings · switched on only after the replay shows zero omissions (D-1).
- REQ-11 (REQ-10): IF the join's selection cannot be built, THEN `land-batch` shall run the wide set as it does today.
- REQ-12: The check summary shall carry the time of each group as `scan_s=`, `fast_s=` and `slow_s=`, so that before and after are read from receipts.

## Acceptance

- AC-1 (REQ-1, REQ-2): a fixture run with a failing scan test starts no fast or slow group, writes `stopped_at=test_scan` with the failing name, and lists `fast` and `slow` as `not_run` · verify: `cargo nextest run --locked --offline --test check_affected_test_phases phases_`
- AC-2 (REQ-3, REQ-4): the profile's scan and slow filtersets parse, the slow set holds every test of the recorded 20 s list, the fast set holds none of them, and each slow test carries the 60 s period with `terminate-after` 3 · verify: `cargo nextest run --locked --offline --test check_affected_test_phases groups_`
- AC-3 (REQ-5): a canned nextest log with one `TIMEOUT` line gives `timeout=` followed by that test's name in the summary, and a log without one gives no `timeout=` word · verify: `cargo nextest run --locked --offline --test check_affected_test_phases timeout_`
- AC-4 (REQ-6): the thread count is the CPU count divided by the slot maximum, never below 2, and the caller's `NEXTEST_TEST_THREADS` still wins · verify: `cargo nextest run --locked --offline --test check_affected_defaults_cli threads_`
- AC-5 (REQ-7, REQ-8): the three fixed samples select every binary of their committed expectation, and a deleted expectation entry makes the replay test fail naming the sample · verify: `cargo nextest run --locked --offline --test check_affected_selection_replay samples_`
- AC-6 (REQ-9): every recorded past failure whose range exists in the repository is selected (the scan group counts as selected, so the eight replay misses of the Intent are covered), and a range that no longer exists is counted as `unreplayed` in the test output, never as passed · verify: `cargo nextest run --locked --offline --test check_affected_selection_replay past_failures_`
- AC-7 (REQ-10, REQ-11): the switch is off while AC-5 or AC-6 shows an omission, and once both show none, a joined range with no wide-class path runs the selection, one with a wide-class path or an unbuildable selection runs the wide set, and the fifth landing runs the full set · verify: `cargo nextest run --locked --offline --test card land_batch_selection_`
- AC-8 (REQ-12): a run summary carries `scan_s=`, `fast_s=` and `slow_s=` with the group times · verify: `cargo nextest run --locked --offline --test check_affected_test_phases times_`
- AC-9 (REQ-1, REQ-3, REQ-6, REQ-10): the test step's P50 before and after, taken from receipts of comparable ranges with the machine load written beside each, is quoted in the Result and not worse than before · verify: `moai check affected --card <base>..<head>` run once at READY, its summary line quoted

## Scope

- write: `.moai/specs/SPEC-20261206-test-split/`
- write: `.config/nextest.toml`
- write: `src/check_affected.rs`
- write: `tests/check_affected_test_phases.rs`
- write: `tests/check_affected_selection_replay.rs`
- write: `tests/fixtures/selection-samples/`
- write: `tests/check_affected_defaults_cli.rs`
- write: `src/card/land.rs` (REQ-10 and REQ-11 only; the switch stays off until the replay shows zero omissions)
- shared files by `card line-lease`: `tests/areas.toml`, `tools/repo_scans.json`
- read-only: `target/check-affected-*/` of every worktree, `tests/spawn_cap_test.rs`, `tests/test_home_guard.rs` (they read `.config/nextest.toml`: the first `filter =` line is the spawning group's, and the block that ends the file must be the one without a `test-group` line)
- forbidden: `src/ledger/schema.rs`, `src/ledger/reservation.rs`, `tools/test_home_guard.sh`

## Plan

1. Measure and record: the tables above, plus the slowest 30 tests and the per-binary top list, in the Result (reading the existing logs with `jq`/`awk`, no new full run).
2. Put the decision D-1 to the user as a LANE-BLOCKED note, and write REQ-1 to REQ-9 and REQ-12 while it waits: they change no landing rule.
3. Profile and phases (REQ-1 to REQ-5, REQ-12) with the guard-mutant lines for each new guard test.
4. Thread count (REQ-6), after the slot-count work of the sibling card is read and the hold on measurement runs is lifted; one before-and-after measurement with the load written down.
5. Selection replay (REQ-7 to REQ-9): fixed samples first, then the recorded past failures.
6. REQ-10 and REQ-11 with the switch off; it goes on only after AC-5 and AC-6 show zero omissions (D-1, approved as conditional); the READY carries the dangerous-path run (a join with a wide-class path, a join with an unbuildable selection).

## Risks

- A selection that omits a test lets a failing head land: the fixed samples and the replay bound this, and the full run on the tip every five landings stays as the backstop; if the replay finds one omission the decision D-1 stays rejected.
- Nextest filtersets read the profile once: a renamed binary silently leaves the scan group; AC-2 pins the list against the real test files.
- The home-guard wrapper and the two tests that read `.config/nextest.toml` fail on a reordered block; the profile edit keeps their order.
- Timings in the recorded logs depend on machine load (ratio 0.44 between two runs); the 20 s boundary is a rule of thumb that the later measurement can move by a new SPEC revision.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Landing may accept the selection result of a joined range in place of the wide set when no wide-class path is touched, keeping the full run every five landings (REQ-10 and REQ-11), switched on only after the fixed samples and the replay show zero omissions | the user approved it as conditional on 2026-12-06 (decision note 13169), after the 15:14 KST instruction; a gate change needs the user | revert REQ-10 and REQ-11 and the `land.rs` change |
| D-2 | Three groups run in the order scan, fast, slow; a failing group stops the later ones | recorded: the five most repeated failures are scan and table tests, and the 109 tests of those binaries take 20 s in total | the profile and the phase list in `check_affected.rs` |
| D-3 | The slow boundary is 20 s and the limit is 180 s | recorded: 55 tests are 20 s or more, the slowest 107 s under load | change the two numbers in `.config/nextest.toml` |
| D-4 | The thread count is the CPU count divided by the slot maximum, at least 2 | recorded: 16 CPUs and 2 slots against 4 or 5 threads, with load 69.6; to be measured once the hold on measurement runs is lifted | restore `DEFAULT_TEST_THREADS` of 4 |
| D-5 | The scan group always runs whole, whatever the selection | recorded: the replay found 8 omitted tests in 6 of 24 failing ranges, all repository scans, which take 20 s in total; a lane's own choice, narrowing only the fast and slow groups | drop the exception from REQ-1 |
