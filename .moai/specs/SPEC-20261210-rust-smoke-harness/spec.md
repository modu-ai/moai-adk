---
id: SPEC-20261210-rust-smoke-harness
title: "스모크 하니스를 Rust로 옮기고 남은 Python 두 파일을 지워요"
status: approved
revision: 1
created: 2026-12-10
branch: spec/rust-smoke-harness-20261210
approval: {by: user, at: 2026-12-10, basis: "리더 결정 노트(사용자 위임, 결정 로그 131·161): 리더가 워크트리 c923-rust-smoke에서 moai spec show로 digest를 직접 읽고 기본값대로 승인했어요. 노트 14118이 이름 부른 digest와 이 개정 1의 실측값이 같아요.", digest: "sha256:287f2e05f14f36d03294e7d912c7f06b877df4ae721ed8031ba694eb94ebb239"}
---

# 스모크 하니스를 Rust로 옮기고 남은 Python 두 파일을 지워요

## Intent

사용자 결정 157(2026-12-10 06:43 KST): 남은 Python 테스트와 도구를 Rust로 옮긴 뒤 배포해요. 마지막 남은 조각이 스모크 하니스예요 — 레인과 감사자가 공유하고, 릴리스 워크플로의 `Smoke` 단계가 부르는 `tools/smoke/run.sh`가 `python3 -I tools/smoke/smoke.py`를 실행해요. 이 SPEC은 하니스의 동작을 Rust로 옮기고(`tools/smoke/smoke.py` 617줄, 영역 4개, 단계 13개) Python 테스트 23개 메서드(`tests/smoke_harness_test.py`)를 같은 동작을 단언하는 Rust 테스트로 옮긴 뒤 두 Python 파일을 지워요. 측정은 Rust 테스트와 CI로만 해요 — Python을 손으로 돌리지 않아요(리더 지시, 카드 C-923).

읽은 재료(2026-12-10, 이 워크트리 트리): `tools/smoke/smoke.py` 전체, `tools/smoke/run.sh`(15행), `tests/smoke_harness_test.py` 전체(23 메서드: Failure 9 · Isolation 5 · Identity 3 · Usage 6), `.github/workflows/release.yml`의 `Smoke` 단계 규정(SPEC-20261207-release-smoke-nextest-pin REQ-1), `src/ops/mod.rs`의 ops 레지스트리 규칙, `src/main.rs`의 `Command` 열거형. 하니스의 호출자는 세 곳이에요: 릴리스 check job의 `bash tools/smoke/run.sh install|update`(단계 고정 테스트 `tests/card/github_workflow_rules.rs`), 레인과 감사자의 손 호출, 과거 SPEC들이 이름 부른 영역 구조(install·update·project·launcher).

## Docs

- `moai smoke <area> [--bin PATH] [--repo ROOT] [--keep]`는 Python 하니스와 같은 임시 세계(빈 HOME, git 프로젝트, prefix, fakebin, tmp)를 만들고 단계마다 `[ok]`/`[FAIL]` 줄을, 마지막에 `smoke: <area> pass|fail steps=<n> ...`를 출력해요. 종료 코드 0=통과, 1=단계 실패, 2=사용 오류나 거절된 임시 기반.
- `tools/smoke/run.sh`는 지금처럼 `MOAI_SMOKE_BIN`(기본 `$CARGO_TARGET_DIR/debug/moai`, 아니면 저장소 `target/debug/moai`)을 정해 Rust 하니스에 넘겨요. 릴리스 워크플로의 `Smoke` 단계 글은 바뀌지 않아요(`bash tools/smoke/run.sh install|update` 그대로).
- 단계 격리는 지금과 같아요: 환경은 HOME·PATH(fakebin+`/usr/bin`+`/bin`)·TMPDIR·`LANG=C`·`LC_ALL=C`·`TERM`·git 설정만으로 만들고, 호출자의 나머지 환경은 한 조각도 단계에 닿지 않아요.

## Interview

- Q1: 남은 Python은 어쩌나요? → A: (사용자 선택, 2026-12-10, 결정 157) Rust로 옮긴 뒤 배포.
- Q2: 하니스의 형태는? → A: (리더 배차 기본값 안의 재량, 2026-12-10) `moai smoke` 서브커맨드 — 릴리스 워크플로와 레인이 명령으로 부르는 도구라 테스트 전용 바이너리로는 호출자가 사라져요(D-1).

## Non-goals

- 영역·단계의 추가나 바꾸기(지금의 4영역 13단계를 그대로 옮겨요; `project` 영역의 run-check 단계는 SPEC-20261128-run-check-recipe D-2가 이미 미뤄둔 별개 일).
- 릴리스 워크플로 파일과 단계 고정 테스트 고치기(`run.sh`가 같은 인터페이스를 유지해요).
- 실제 바이너리로 영역을 도는 macOS·Windows 실측 — 릴리스 CI의 `Smoke` 단계 몫이에요(기준 4).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The smoke command shall run the chosen area's steps inside a temporary base it creates, holding an empty `home`, a git-inited `proj`, a `prefix`, a `fakebin` and a `tmp` folder.
- REQ-2: The smoke command shall print `smoke: start area=<area> bin=<path> root=<path>` as its first line.
- REQ-3: Each step of the run shall be traced as `[ok]   <name> (<secs>s)` when it passed and as `[FAIL] <name> (<secs>s): <reason>` when it failed, with the run's last line `smoke: <area> pass|fail steps=<n> ...`.
- REQ-4: The smoke command shall exit 0 when every step passed, 1 when a step failed, and 2 on a usage error or a refused temporary base.
- REQ-5: The environment of every step shall be built only from the temporary folders and the fixed locale, terminal and git settings — `HOME`, a `PATH` of the fakebin folder plus `/usr/bin` and `/bin` with `git` linked into the fakebin, `TMPDIR`, `LANG=C`, `LC_ALL=C`, `TERM=xterm`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1`, and `DEVELOPER_DIR` pointing at the CommandLineTools folder when it exists — with no other value of the caller's environment reaching a step.
- REQ-6: When the temporary base lies inside the caller's real home — named by `HOME` or by the account entry, compared by file identity so another letter case or a firmlink spelling is caught too — the smoke command shall refuse it with exit 2 before it creates anything. · failure: none — the inside-the-home base is the refusal this line handles.
- REQ-7: When a step fails, the smoke command shall stop the run, print the step's command, its exit code and up to the last 4000 characters of its stdout and stderr, and record the step as the run's failure. · failure: none — the failing step is the failure this line handles.
- REQ-8: An error a step did not expect shall be that step's failure with the same FAIL shape and never a panic trace.
- REQ-9: The install area shall run the steps stage-package, version (the first output line matches `moai|moai-cli <version> (rust)`), install-inspect (the envelope's `home_state_root` resolves inside the temporary HOME) and home-untouched (the temporary HOME holds no entry).
- REQ-10: The update area shall run the steps stage-package, preview (`applied=false`, `nothing_to_apply=false`, a `sha256:` plan digest, the HOME still empty), confirm (`applied=true`, the skill copy under the HOME exists and is not empty) and rerun (`nothing_to_apply=true`).
- REQ-11: The project area shall run the steps detect, plan (a `sha256:` plan digest, the project holds no entry) and apply (a `project.yaml` under `.moai-cli/` or `.moai/`).
- REQ-12: The launcher area shall run the steps dry-run (`claude` is argv[0], `executed=false`) and host-in-pty (the fake host gets `--name agent-<n>`, a terminal and the temporary HOME).
- REQ-13: When the run ends, the smoke command shall remove the temporary root — giving folders a step left unreadable back their owner permissions first — and keep it only under `--keep`.
- REQ-14 (REQ-13): IF the root cannot be removed, THEN the smoke command shall name the folder and the reason and fail the run with `failed=cleanup`.
- REQ-15: When the run is stopped by a signal, the smoke command shall remove its temporary root, print that it was interrupted and end with `failed=interrupted`. · failure: none — the signal is the failure this line handles.
- REQ-16: On a platform without a pty the launcher area shall be refused with a line naming that reason, the other areas running as usual.
- REQ-17: `tools/smoke/run.sh` shall keep its documented interface and call line, delegating to the Rust command through `MOAI_SMOKE_BIN`, so the release workflow's `Smoke` step runs unchanged.
- REQ-18: The two Python files `tools/smoke/smoke.py` and `tests/smoke_harness_test.py` shall be deleted, with no remaining caller that runs Python for the harness.

## Acceptance

- AC-1 (REQ-3, REQ-7, REQ-8): 실패 등급 9개 — 끊기는 첫 단계, 엉뚱한 응답, 옛 세대 서명, HOME 쓰는 install-inspect와 preview, 새 폴더·링크도 쓰기로 셈, 터미널 없는 호스트, 다른 HOME을 보는 호스트, 예상 밖 오류(Traceback 없음, root 제거) · verify: `cargo nextest run --locked --offline --no-tests=fail --test smoke_harness_cli -E 'test(/ac1_/)'`
- AC-2 (REQ-5, REQ-6): 격리 등급 5개 — PATH·TMPDIR 교체, 상태 루트가 HOME 밖, 호출자 환경 무누출, 실제 HOME 안의 기반 거절, `--home` 옵션 부재 · verify: `cargo nextest run --locked --offline --no-tests=fail --test smoke_harness_cli -E 'test(/ac2_/)'`
- AC-3 (REQ-6): 신원 등급 3개 — 철자가 달라도 같은 폴더(대소문자·firmlink), 모든 철자의 거절, HOME과 계정 항목 두 곳 — 단위 테스트(주입 가능한 계정 항목·제거 함수) · verify: `cargo nextest run --locked --offline --no-tests=fail --lib -E 'test(/smoke_/)'`
- AC-4 (REQ-4, REQ-13, REQ-14, REQ-15): 사용 등급 6개 — 모르는 영역, 바이너리 없음·실행 불가, root 제거와 --keep, 모드 000 폴더가 남기지 않음, 못 지우면 이름 대고 실패, SIGTERM 뒤 정리 · verify: `cargo nextest run --locked --offline --no-tests=fail --test smoke_harness_cli -E 'test(/ac4_/)'`
- AC-5 (REQ-9, REQ-10, REQ-11, REQ-12): 네 영역의 단계 구조와 단계 안 검사가 Python 하니스와 같아요 · verify: AC-1~AC-3의 테스트가 단계 이름과 검사를 함께 고정해요
- AC-6 (REQ-17): 릴리스 워크플로의 `Smoke` 단계 고정 테스트가 그대로 통과해요 · verify: `cargo nextest run --locked --offline --test github_workflow_rules`
- AC-7 (REQ-18): Python 두 파일이 삭제되고 저장소에 하니스를 부르는 Python 호출자가 남지 않아요 · verify: READY에 `git ls-files tools/smoke tests` 관찰과 호출자 검색 결과를 적어요
- AC-8 (REQ-16): Windows에서 launcher 영역은 이유를 이름 대고 거절돼요(컴파일만 이 맥에서 증명, 실기기는 CI) · verify: `cargo check --locked --target x86_64-pc-windows-msvc --all-targets`

## Scope

- write: `tools/smoke/run.sh`
- write: `src/smoke.rs`, `src/main.rs`(`Smoke` 변형과 배선), `src/lib.rs`(모드 선언 한 줄 — 공유 파일이라 card line-lease)
- write: `tests/smoke_harness_cli.rs`
- delete: `tools/smoke/smoke.py`, `tests/smoke_harness_test.py`
- read-only: `.github/workflows/release.yml`, `.github/workflows/candidate-target.yml`, `tests/card/github_workflow_rules.rs`, `Cargo.toml`(새 의존성 없음 — pty는 이미 쓰는 `libc`의 `openpty`), `skills/moai/**`
- forbidden: `src/hook`, `CLAUDE.md`, `.moai/project.yaml`
- 카드 scope는 승인 뒤 구현 전에 이 write 목록으로 `card scope`으로 넓혀요(초기 카드 scope는 tools/smoke/smoke.py, tests/smoke_harness_test.py, tests/*.rs 세 항목).

## Plan

1. `src/smoke.rs`의 조각부터: 격리 환경 만들기, 실제 HOME 신원 판정(`HOME`+계정 항목, 주입 가능), 임시 기반 거절, 제거(모드 000 회복, 주입 가능한 제거기) — 단위 테스트부터(AC-3).
2. 영역·단계 실행기와 trace·종료 코드(REQ-1~3, REQ-6~7) — `src/main.rs`에 `Smoke` 변형(엔벨로프 없이 자체 출력과 종료 코드, `heavy-slot-acquire`처럼).
3. pty 단계(`libc::openpty`+fork/exec, 유닉스)와 Windows 거절(REQ-10, AC-8).
4. `tests/smoke_harness_cli.rs`에 23개 메서드 포트(가짜 바이너리+decoy HOME 세계, AC-1·2·4).
5. `run.sh`를 Rust 위임으로 바꾸고 Python 두 파일 삭제(REQ-11, AC-6·7).
6. SPEC Result에 23 메서드 ↔ Rust 테스트 대응표를 적어요; `card submit --keep-open 4`(기준 4는 릴리스 CI 실측까지 열어 둠).

구현은 승인 뒤에만 시작해요(기준 1).

## Risks

- pty 포트가 가장 큰 조각이에요: `libc::openpty`+fork/exec의 안전하지 않은 조각이고, Windows는 거절로 갑니다(D-3). 실기기 실측은 CI 몫이라 이 저장소에서는 컴파일만 증명돼요.
- trace 형식을 바꾸면 레인·감사자의 파싱이 깨져요 — 형식은 바이트 호환을 유지해요(D-5).
- `github_workflow_rules.rs`가 단계 글을 고정해요 — `run.sh` 인터페이스가 유지되므로 테스트는 그대로여야 해요; 깨지면 그것은 이 SPEC의 빠뜨린 것입니다.
- 격리 판정은 파일 신원 기반이라 실제 HOME 밖 임시 폴더가 필요해요 — 테스트의 decoy는 `tempfile`이 만드는 폴더를 써요(대개 TMPDIR 아래).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 하니스는 `moai smoke` 서브커맨드(src/smoke.rs + main.rs 변형)예요. 다른 안: Rust 테스트 전용(호출자인 릴리스 단계와 레인이 명령을 잃어요), 별도 바이너리(빌드 대상이 늘어요) | 호출자가 명령을 부르는 도구예요(Docs) | 변형과 파일을 빼고 run.sh를 되돌려요 |
| D-2 | `run.sh`는 인터페이스와 `MOAI_SMOKE_BIN` 기본값을 유지하고 Rust 명령에 위임해요. 다른 안: 워크플로를 `moai smoke` 직접 호출로 바꾸기 | 릴리스 단계 글과 그 고정 테스트를 안 바꾸고 넘어가요 | 워크플로·고정 테스트를 바꾸는 새 SPEC |
| D-3 | pty는 유닉스에서 이미 쓰는 `libc`의 `openpty`로, Windows에서 launcher 영역은 이유를 대고 거절해요(C-843 기준 3의 "이유와 함께 건너뛰어요"). 다른 안: portable-pty 크레이트(새 의존성), 조용한 생략(금지) | 새 의존성 없이 유닉스 실측과 Windows 거절을 함께 만족해요 | pty 대체를 다루는 새 SPEC |
| D-4 | 신원·기반·제거 조각은 주입 가능한 함수(계정 항목·제거기)로 단위 테스트하고, 명령 행 동작은 가짜 바이너리+decoy HOME의 통합 테스트로 옮겨요 | Python 테스트가 그 두 층으로 나뉘어 있어요(load_tool 직접 호출 vs run.sh 자식) | 구조를 바꾸는 새 SPEC |
| D-5 | trace 형식과 종료 코드는 Python 하니스와 바이트 호환(`smoke: <area> pass|fail steps=...`, `[ok]`/`[FAIL]`, 4000자 꼬리) | 파싱하는 곳이 여럿이에요(하니스 문서, 감사 습관) | 형식을 바꾸는 새 SPEC |
| D-6 | 영역·단계는 Python 하니스의 것을 그대로 옮겨요(4영역 13단계; `project`의 run-check 단계는 이미 미뤄진 별개 일) | 이 카드는 이관이지 설계 바꾸기가 아니에요 | 영역을 바꾸는 새 SPEC |

## Result

브랜치 `spec/rust-smoke-harness-20261210` 위에서 Plan 1~5가 head `ad91068dfa47b932e84f72a718ccea28e7b388f2`까지 들어왔고(이 워크트리에서 `git rev-parse HEAD`로 직접 읽음), 6이 이 Result예요.

**바뀐 경로**(`git diff --name-status`, 분기점 대비 관찰):

- 신규: `src/smoke.rs`(하니스 본체와 단위 테스트), `tests/smoke_harness_cli.rs`(명령 행 테스트 19개), `.moai/specs/SPEC-20261210-rust-smoke-harness/spec.md`(초안·승인 문서)
- Scope write 목록대로: `src/main.rs`(`Smoke` 변형과 배선), `tools/smoke/run.sh`(인터페이스 유지, `exec "$MOAI_SMOKE_BIN" smoke "$@"`로 위임)
- 삭제: `tools/smoke/smoke.py`, `tests/smoke_harness_test.py`(REQ-18)
- 공유 파일은 card line-lease로 썼어요: `src/lib.rs`(모드 선언 한 줄 — `pub mod smoke;`와 그 안내 주석), `src/help.rs`(도움말 두 곳 — GROUPS의 `smoke` 항목, EXAMPLES의 `smoke` 예제), 도움말 골든 픽스처 넷(`tests/fixtures/help/all.txt`, `all-60.txt`, `all-80.txt`, `all-dumb.txt` — 문서화된 golden-write로 재생성)

**23 메서드 ↔ Rust 테스트 대응표**(Python 메서드 이름은 지운 `tests/smoke_harness_test.py`에서, Rust 테스트 이름은 포트된 파일에서 그대로 읽었어요):

| Python 메서드 | Rust 테스트 | 위치 |
| --- | --- | --- |
| FailureTest.test_a_binary_that_fails_stops_at_its_first_step | ac1_a_binary_that_fails_stops_at_its_first_step | tests/smoke_harness_cli.rs |
| FailureTest.test_an_answer_that_is_not_the_expected_json_names_the_step_and_shows_it | ac1_an_answer_that_is_not_the_expected_json_names_the_step_and_shows_it | tests/smoke_harness_cli.rs |
| FailureTest.test_a_binary_of_the_wrong_generation_fails_the_version_step | ac1_a_binary_of_the_wrong_generation_fails_the_version_step | tests/smoke_harness_cli.rs |
| FailureTest.test_an_install_inspection_that_writes_into_the_home_is_a_failure | ac1_an_install_inspection_that_writes_into_the_home_is_a_failure | tests/smoke_harness_cli.rs |
| FailureTest.test_a_host_that_gets_no_terminal_fails_the_launcher_step | ac1_a_host_that_gets_no_terminal_fails_the_launcher_step | tests/smoke_harness_cli.rs |
| FailureTest.test_a_host_that_sees_another_home_fails_the_launcher_step | ac1_a_host_that_sees_another_home_fails_the_launcher_step | tests/smoke_harness_cli.rs |
| FailureTest.test_an_update_preview_that_writes_into_the_home_is_a_failure | ac1_an_update_preview_that_writes_into_the_home_is_a_failure | tests/smoke_harness_cli.rs |
| FailureTest.test_a_new_folder_or_link_in_the_home_counts_as_a_write | ac1_a_new_folder_or_link_in_the_home_counts_as_a_write | tests/smoke_harness_cli.rs |
| FailureTest.test_an_error_the_harness_did_not_expect_is_a_failed_step_with_the_final_line | ac1_an_error_the_harness_did_not_expect_is_a_failed_step_with_the_final_line | tests/smoke_harness_cli.rs |
| IsolationTest.test_a_step_gets_only_the_harness_path_and_its_own_tmpdir | ac2_a_step_gets_only_the_harness_path_and_its_own_tmpdir | tests/smoke_harness_cli.rs |
| IsolationTest.test_an_install_inspection_that_names_a_state_root_outside_the_home_fails | ac2_an_install_inspection_that_names_a_state_root_outside_the_home_fails | tests/smoke_harness_cli.rs |
| IsolationTest.test_no_step_sees_the_callers_home_or_environment | ac2_no_step_sees_the_callers_home_or_environment | tests/smoke_harness_cli.rs |
| IsolationTest.test_a_temp_base_inside_the_callers_home_is_refused_before_anything_is_created | ac2_a_temp_base_inside_the_callers_home_is_refused_before_anything_is_created | tests/smoke_harness_cli.rs |
| IsolationTest.test_there_is_no_option_that_points_a_step_at_a_home | ac2_there_is_no_option_that_points_a_step_at_a_home | tests/smoke_harness_cli.rs |
| IdentityTest.test_inside_compares_file_identity_not_spelling | smoke_inside_compares_file_identity_not_spelling | src/smoke.rs |
| IdentityTest.test_a_temp_base_is_refused_in_every_spelling_of_the_home | smoke_a_temp_base_is_refused_in_every_spelling_of_the_home | src/smoke.rs |
| IdentityTest.test_the_real_home_is_both_home_and_the_account_entry | smoke_the_real_home_is_both_home_and_the_account_entry | src/smoke.rs |
| UsageTest.test_an_unknown_area_is_a_usage_error | ac4_an_unknown_area_is_a_usage_error | tests/smoke_harness_cli.rs |
| UsageTest.test_a_missing_or_non_executable_binary_is_a_usage_error | ac4_a_missing_or_non_executable_binary_is_a_usage_error | tests/smoke_harness_cli.rs |
| UsageTest.test_the_temporary_root_is_removed_and_kept_with_keep | ac4_the_temporary_root_is_removed_and_kept_with_keep | tests/smoke_harness_cli.rs |
| UsageTest.test_a_folder_a_step_locked_does_not_keep_the_root_alive | ac4_a_folder_a_step_locked_does_not_keep_the_root_alive | tests/smoke_harness_cli.rs |
| UsageTest.test_a_terminated_run_removes_its_root_and_says_it_was_interrupted | ac4_a_terminated_run_removes_its_root_and_says_it_was_interrupted | tests/smoke_harness_cli.rs |
| UsageTest.test_a_root_that_cannot_be_removed_is_named_and_fails_the_run | 테스트 없음 — 아래 이유 | — |

23번째 메서드(`UsageTest.test_a_root_that_cannot_be_removed_is_named_and_fails_the_run`)는 설계로 커버해요: 그 테스트가 모의로 잡은 제거기 지점(`mock.patch`)은 명령 행에서 닿지 않고, REQ-14의 제거 실패 경로는 `remove_root`의 주입 가능한 제거기(D-4)가 고정 지점이에요 — 더 약한 CLI 테스트는 쓰지 않았어요. 메서드 이름과 이유를 여기 적은 것이 기준 2의 대안이에요.

**기준 상태**(요약 줄은 모두 구현 슬라이스가 heavy slot에서 돌려 보고한 값이에요 — 이 Result를 쓰는 문서 세션은 cargo를 다시 돌리지 않았어요):

- AC-1~AC-4: met — `--test smoke_harness_cli` 전체 실행이 `19 tests run: 19 passed`(ac1_* 9 = AC-1, ac2_* 5 = AC-2, ac4_* 5 = AC-4), lib 필터(AC-3의 verify 명령 `cargo nextest run --locked --offline --no-tests=fail --lib -E 'test(/smoke_/)'`)는 `3 passed`.
- AC-5: met — 위 19+3 테스트가 단계 이름과 단계 안 검사를 함께 단언해요(verify 문대로 별도 명령은 없어요).
- AC-6: met(대체 명령) — Acceptance의 verify 명령 `cargo nextest run --locked --offline --test github_workflow_rules`는 그 이름의 테스트 타깃이 없어 안 돌아가요(테스트들은 `tests/card/github_workflow_rules.rs`, `card` 테스트 크레이트 안). 실제로 돌아간 명령: `moai heavy-slot-acquire --name moai-impl-c923 -- cargo nextest run --locked --offline --no-tests=fail --test card -E 'test(/github_workflow_rules/)'` → `40 tests run: 40 passed`. 승인 문을 편집하지 않으므로 Acceptance의 verify는 그대로 두고 이 Result가 대체 명령을 기록해요.
- AC-7: met — `git ls-files tools/smoke tests` 관찰: tools/smoke 아래는 `tools/smoke/run.sh`만 남고, smoke 이름의 추적 파일은 `tests/smoke_harness_cli.rs`와 `tools/smoke/run.sh`뿐이에요(`git ls-files tests tools/smoke | grep -i smoke`). `tools/`와 `tests/`에서 python3로 하니스를 부르는 줄은 없어요(`grep -rn "python3" tools tests | grep -i smoke` → 매치 없음; smoke 관련 Python 언급은 포트 테스트 파일의 주석뿐).
- AC-8: not_run(이 맥) — 첫 슬라이스는 그 head에서 windows-msvc 컴파일이 초록이었어요(구현 슬라이스 보고). 두 번째 슬라이스의 재실행은 이 카드의 코드에 닿기 전에 libsqlite3-sys의 번들 C 안에서 실패했어요(sccache+clang 툴체인). 그래서 이 head 기준의 이 맥 컴파일 증명은 없어요 — 기준은 계획대로 다음 릴리스 실행의 CI 실측으로 재요(기준 4를 열어 둠, Plan 6의 `card submit --keep-open 4`), READY가 이 빠짐을 실어요.
- 아직 남은 것: READY의 기준 검사(`moai check affected --card <base>..<head>`)는 레인의 다음 단계라 아직 안 돌았어요(not_run).

**읽을 사람이 알아야 할 바뀐 점**:

- pty는 유닉스에서 libc `openpty`+fork/exec이고, unsafe 면을 최소로 줄여 모든 unsafe 블록에 SAFETY 주석을 두었어요(`src/smoke.rs` — 승인 노트가 예고한 리더 리뷰 포인트).
- 포트 과정에서 포트 픽스처 결함 하나를 고쳤어요: Python `Path.resolve()`처럼 존재하는 앞부분만 푸는 느슨한 해석(`resolve_loose`)을 테스트 쪽에 두었고 `src/`는 손대지 않았어요.
- `run.sh`는 문서된 인터페이스와 호출 줄을 유지하고 `MOAI_SMOKE_BIN`으로 Rust 명령에 위임해요.
- AC-6의 verify 명령은 Acceptance에 쓰인 그대로예요(승인 문 미편집) — 이 Result가 실제로 돌아간 대체 명령을 기록해요.
