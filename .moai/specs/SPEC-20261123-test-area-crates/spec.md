---
id: SPEC-20261123-test-area-crates
title: "The integration tests run from eight area crates, one area moved per slice, with test names kept as module paths and check affected building only area crates"
status: approved
revision: 4
created: 2026-11-23
parent: null
branch: spec/test-area-crates-20261123
approval: {by: user, at: 2026-12-06, basis: "카드 노트 13212(리더 대화의 선택 질문, 2026-12-06 18:14 KST)와 결정 기록의 같은 시각 줄: SPEC 개정 4 승인, 유지 기준 (a) 실행 파일당 차가운 빌드 CPU 0.4초 이상 감소이고 나머지 빌드가 10% 넘게 느려지지 않으면 유지, 시범 뒤 범위 (a) repo 영역만 옮기고 숫자를 보고 다시 묻기, D-13 파일 이동은 C-817 랜딩 뒤", digest: "sha256:898b98114accb5d8fa8beb2bdc72152572361d1382d0e1a17f9c4d5f39b3b139"}
---

# Integration tests in area crates

## Intent

Every `tests/*.rs` file is its own test binary, 435 of them at tip `4b173d8849`. Each binary links the library again and compiles `tests/common` again (359 files declare `mod common;`).

A one-file change in `src/` makes the receipt check do two expensive things:
- `cargo clippy --all-targets` type-checks all 435 test crates;
- the test step builds and links 43 to 70 of them.

A change under `tests/common/` selects all 359 that declare it. The leader measured two such runs standing at 737 and 745 arguments for 23 minutes while seven lanes waited.

This SPEC merges the integration tests into eight area crates (`tests/<area>/main.rs`, one module per old file). A one-file change then builds eight test binaries, and clippy checks eight test crates. Test function names are kept; the old target name becomes the module path. The move is one area per slice, in the order that breaks the fewest open branches.

This SPEC plans the work only. No file moves before build 19 is made (leader decision 6961).

개정 4(2026-12-06, 카드 C-819, 파일럿 카드 C-804를 합친 카드)는 팁을 다시 재서 얻을 수 있는 몫의 크기를 정해요. 최근 체크 로그 59건에서 테스트 단계의 cargo 빌드는 nextest 실행 시간의 4.4%(바이너리 100개 이상인 26건의 중앙값, 범위 0.4~7.8%)이고, `clippy --all-targets`는 체크의 약 7%, nextest 실행이 나머지 약 90%예요. 바이너리를 합쳐도 실행이 하는 일(같은 테스트, nextest에서는 테스트마다 프로세스 하나)은 그대로라서 실행 시간은 줄지 않아요. 합쳐서 줄일 수 있는 것은 빌드와 `clippy`의 몫(체크의 약 10%)과 새 워크트리의 차가운 첫 빌드예요. 슬라이스 1은 실행 파일 520개의 차가운 `--no-run` 빌드를 161.49초로 쟀고, 합친 바이너리 하나당 wall 0.16초(CPU 0.81초)를 줄였어요. 이를 남은 562개 파일에 선형으로 늘리면 wall 약 88초예요(변하는 부하에서 한 번씩 잰 값의 직선 추정이고 상한이 아니에요, "팁 `f42501cebc`에서 다시 잰 값" 참고). 그래서 남은 일은 차가운 체크마다 약 1~1.5분의 한정된 절약이고, 파일 이동은 체크의 실행 시간을 맡는 카드(SPEC-20261206-test-split)가 먼저 랜딩한 뒤에 해요(D-13).

### Measurements (tip `4b173d8849`, 2026-11-22T20:0xZ–20:11Z, read only, nothing built)

| item | value | command |
| --- | --- | --- |
| integration test targets | 435 | `ls tests/*.rs \| wc -l` |
| `#[test]` functions in them | 5,029 (237,791 lines) | `grep -c '#\[test\]' tests/*.rs` summed |
| files declaring `mod common;` | 359; other shared modules: `go_project_real_run` 5, `prop` 3, `renamed`, `link`, `helpers`, `git_hooks` 1 each | `grep -h -o '^mod [a-z_]*;' tests/*.rs \| sort \| uniq -c` |
| folders under `tests/` | `common`, `fixtures`, `e2e` | `find tests -mindepth 1 -maxdepth 1 -type d` |
| files that call `set_var`, `remove_var` or `set_current_dir` | 3: `commit_identity_guard_2878`, `update_switch_layer`, `worktree_place_cli` | `grep -l` |
| files with a process-global static (`OnceLock`, `Mutex`, `thread_local!` …) | 9 | `grep -l` |
| files naming `CLAUDE_CODE_SESSION_ID` | 29 | `grep -l` |
| `check affected --list` on 14 one-`src/`-file commits | 43–70 targets, always 42 listed scans, 8–9 Python modules; steps `clippy --all-targets`, `test --lib`, `test --bins`, `test --test …` | `moai check affected --list <c>~1..<c>` |
| areas those selections touch, under the split below | all 8 for each of the four sampled commits (`src/profile.rs`, `src/main.rs`, `src/card/remote_copy.rs`, `src/ui_text.rs`); the always-on scan list alone spans every area | the same lists mapped by the area table |
| `--test <name>` occurrences | `tools/repo_scans.json` 38; SPEC files 2,306 in 272 SPECs; docs, skills, agents, tools and src 74 | `grep -o` |
| `src/` files naming `tests/<name>.rs` | 13 | `git grep -l` |
| `tests/*.rs` files changed on the 40 newest unmerged `spec/` branches | 103 (project 29, update 15, home 14, spec 11, lane 11, screen 9, card 8, repo 2, not on tip 4) | `git diff --name-only <merge-base> <branch> -- 'tests/*.rs'` per branch |

### 팁 `f42501cebc`에서 다시 잰 값 (2026-12-06, 읽기만, cargo는 돌리지 않았어요, 카드 C-819 노트 13206)

위 표 이후로 트리가 바뀌었어요. card 영역은 이미 크레이트 하나이고 파일 수도 늘었어요.

| 항목 | 값 | 읽은 방법 |
| --- | --- | --- |
| 최상위 `tests/*.rs` | 566개, 모든 첫 단어가 `tests/areas.toml`에 있어요(매핑 안 된 단어 없음) | `ls tests/*.rs`, 첫 단어를 영역 표와 대조 |
| 이미 크레이트 하나인 card 영역 | `tests/card/main.rs`와 모듈 파일 131개, `#[test]` 함수 1,828개 | `ls tests/card/*.rs`, `grep -c` |
| `mod common;`을 선언한 파일 | 459개 | `grep -l` |
| 따로 두는 파일(`solo`) | 4개 | `tests/areas.toml` |

아직 최상위에 있는 영역별 파일과 `#[test]` 함수(전체 566개 파일, 테스트 7,235개):

| 영역 | 파일 | 테스트 | 합치지 않은 브랜치가 바꾼 테스트 파일(브랜치×파일 쌍) |
| --- | --- | --- | --- |
| project | 121 | 1,648 | 26 |
| spec | 123 | 1,510 | 31 |
| update | 83 | 1,248 | 22 |
| home | 76 | 952 | 19 |
| lane | 72 | 925 | 30 |
| repo | 47 | 465 | 11 |
| screen | 40 | 386 | 15 |
| solo | 4 | 101 | (그대로 둬요) |

마지막 열은 합치지 않은 최신 `spec/`·`card/` 브랜치 40개를 통합 팁과 비교해서 읽었어요(`git diff --name-only <merge-base> <branch> -- 'tests/*.rs' 'tests/card/*.rs'`). 40개 중 30개가 테스트 파일을 바꾸고, card는 `tests/card/`와 최상위 card 파일을 합쳐 30쌍이에요. 그래서 D-5의 "건드리는 곳이 적은 순서"는 repo, screen, home, update, project, lane, spec이에요.

체크 시간이 어디로 가는지는 모든 워크트리의 최신 `05-test.log` 59건과, 가장 넓은 12건의 단계 로그 수정 시각에서 읽었어요(`Finished … in`은 cargo 빌드, `Summary [ …s]`는 nextest 실행이에요).

| 항목 | 값 |
| --- | --- |
| 빌드와 실행 합 중 빌드의 몫, 59건 전체 | 중앙값 6.1%(0.4~50.7%) |
| 같은 값, 바이너리 100개 이상인 26건 | 중앙값 4.4%(0.4~7.8%) |
| 가장 넓은 12건(바이너리 189~285개) | cargo 빌드 18~88초, nextest 실행 458~1,457초, `clippy` 37~91초, ledger 36~92초, test 단계 478~1,550초 |
| 체크 전체 중 빌드와 `clippy`의 몫 | 약 10%(예: 554초 중 18.4초+39초, 1,721초 중 88초+86초) |
| test 단계에서 빌드와 실행을 뺀 시간(목록과 시작), 가장 넓은 12건 | 1~5초 |

확인하지 못한 것: 이 빌드들이 차가운 빌드였는지(폴더를 재사용하면 cargo 빌드가 짧아져요), 바이너리별 컴파일과 링크의 분리(`cargo build --timings`가 필요한데 돌리지 않았어요, 리더의 2026-12-06 결정: 측정하려고 전체 빌드나 테스트를 돌리지 않아요), 테스트 실행 파일의 크기.

### Sources (read whole)

- `~/.moai/reports/moai-adk/test-load-redesign-2026-11-21.md`:
  - §3.1 and §3.5: the counts at that time, 379 targets and 324 `mod common`.
  - §5 P6 and §6 S9: area crates; `autotests`; risk "충돌 폭탄" (a conflict bomb); "one area per slice".
  - §9.3, matklad "Delete Cargo Integration Tests": "compile … decreased 3x", "artifacts decreased 5x".
  - §9.3, nextest "process-per-test": isolation is kept when crates merge.
- Leader decision 6961 (the ledger card's note): the four questions this SPEC answers, and no code before build 19.
- Cargo의 타깃 자동 발견: `tests/<name>/main.rs`는 `<name>`이라는 테스트 타깃이고 `tests/<name>/<other>.rs`는 타깃이 아니에요. 개정 4에서 읽었어요(아래 "개정 4에서 읽은 자료").

### 개정 4에서 읽은 자료 (읽기 전용 조사 에이전트 둘, 2026-12-06 17:55~17:58 KST)

문서 페이지는 `doc.rust-lang.org/cargo/...`와 `/1.94.0/cargo/` 경로로, 소스는 cargo `master`로 읽었어요. 체크섬은 기록하지 않았어요(웹 읽기에는 체크섬이 나오지 않아요). 아래 인용은 에이전트의 보고에서 옮긴 것이고 읽은 쪽이 원문이에요.

- Cargo, 프로젝트 배치(`guide/project-layout.html`): "If a binary, example, bench, or integration test consists of multiple source files, place a main.rs file along with the extra modules within a subdirectory of the src/bin, examples, benches, or tests directory. The name of the executable will be the directory name." `tests/<name>/<other>.rs`가 타깃이 아니라는 직접 문장은 문서에 없고, cargo master의 `src/workspace/parser/targets.rs`(`infer_from_directory`, 주석 "test -> tests/*.rs, tests/*/main.rs")만 그걸 보여줘요. 1.94.1 소스는 읽지 않았어요. 이 저장소의 `tests/card/main.rs`는 슬라이스 1에서 실제로 `card` 타깃으로 빌드돼서 U-1은 해소됐어요.
- Cargo, 타깃(`reference/cargo-targets.html`): "When you run cargo test, Cargo will compile each of these files as a separate crate, and execute them." "Each integration test results in a separate executable binary". 권고: "In some cases this can be inefficient, as it can take longer to compile, and may not make full use of multiple CPUs when running the tests. If you have a lot of integration tests, you may want to consider creating a single integration test, and split the tests into multiple modules." `autotests = false`는 자동 발견만 끄고 직접 쓴 `[[test]]`만 빌드해요.
- Cargo, 프로필(`reference/profiles.html`): `dev`의 기본값은 `debug = true`, `incremental = true`, `codegen-units = 256`(증분일 때), macOS의 `split-debuginfo`는 `unpacked`이고 `[profile.test]`는 `dev`를 상속해요. 증분은 워크스페이스 멤버와 path 의존성에만 쓰여요.
- Cargo, `--timings`: 1.60부터 stable이고 사람이 읽는 HTML만 나와요. 컴파일 시간과 링크 시간을 따로 보여준다는 문장은 문서에 없어요. 그래서 이 개정은 링크 시간을 따로 재지 못했고, 한 번 돌려도 나눠졌을지 알 수 없어요.
- Cargo, fresh 판정(`fingerprint/mod.rs`, master): 소스 파일의 mtime을 dep-info 파일의 mtime과 비교하고, 소스 목록은 rustc가 낸 dep-info에서 가져와요. 모듈 하나를 고치면 그 타깃 전체가 dirty라는 것은 이 판정에서 읽어낸 추론이에요(문서 문장은 아니에요). 증분을 켰을 때 실제 재컴파일 범위는 문서에 없고, rustc-dev-guide의 CGU 단위 재사용 설명이 가장 가까워요.
- nextest(`nexte.st`): "Process-per-test: Each test lives in its own process."라서 전역 상태가 합친 바이너리 안에서도 테스트끼리 섞이지 않아요(`cargo test`는 한 프로세스의 스레드예요). 필터셋: `/regex/`는 앵커 없는 정규식이라 전체에 맞추려면 `/^regex$/`, `test()`의 기본은 contains, `binary()`와 `binary_id()`의 기본은 glob(0.9.64부터), `=`는 정확히 같음. 테스트 이름에는 바이너리 id가 붙지 않아요(`basic::retry_overrides_ignored`). 통합 테스트의 binary id는 `crate::bin`이에요. `nextest list`는 제외되지 않은 모든 바이너리를 실행해서 목록을 얻어요("If a filterset always excludes a particular binary, it will not be run, even to get the list of tests within it."). 바이너리 수와 list 시간을 잰 공개 자료는 없고, 이 저장소의 가장 넓은 체크 12건에서 test 단계의 목록과 시작 시간은 1~5초예요.
- 공개 측정(다른 프로젝트, 각각 한 번의 측정):
  - Cargo PR #5022 댓글(2018-02-10, 병합되지 않음): `cargo test --no-run` 68.87 s → 19.95 s, target 5.8 GB → 1.1 GB. 그러나 테스트 파일 하나를 고친 뒤 재빌드는 3.38 s → 4.96 s로 46.75% 느려졌어요.
  - matklad, "Delete Cargo Integration Tests"(2021-02-27): 컴파일 시간 3배, 산출물 크기 5배 감소, 실행 20 s → 13 s(이름 없는 프로젝트). 단점은 글에 없어요.
  - uv(astral-sh): 91개 바이너리를 하나로 합쳐 벤치마크가 35 s에서 9~14 s가 됐다가, 2026-06-10에 12개 harness로 다시 나눴어요. 이유: "changing one localized test relinks the entire integration suite." 표: 하나는 국소 수정 뒤 7.52 s에 실행 파일 96.5 MiB, 12개는 2.60 s에 591.2 MiB, 62개(파일당)는 2.58 s에 1,700.9 MiB.
  - Rune: 59개 바이너리를 하나로 합쳐 `cargo test` 43.697 s → 11.912 s(글의 날짜는 불명).
  - ndarray(Rust internals 스레드, 2021-11-20): 12코어에서 `touch src/lib.rs && cargo test --no-run -q`가 wall 2.28 s(하나) 대 2.47 s(여럿), CPU 5.91 s 대 25.27 s. 관리자는 합쳐도 즉각적인 이득이 크지 않고 파일 하나 재실행이 약간 느려지며 `cargo test --test <영역>`으로 영역만 고르던 방식이 사라진다고 했어요.
- 읽지 못했거나 확인하지 못한 것: `tests/<name>/main.rs` 형식이 처음 문서화된 Cargo 버전, 링크 시간과 `strip`·`debug`·`split-debuginfo`가 macOS 링크 시간에 주는 영향의 크기, 증분을 켠 상태에서 모듈 하나를 고쳤을 때 실제 재컴파일 범위, nextest `list` 시간과 바이너리 수의 관계, 필터 형태가 각각 처음 들어간 nextest 버전(확인된 것: 0.9.13 실험적 필터, 0.9.25 `kind`·`binary`·`-E`, 0.9.64 glob·`binary_id`), 현재 폴더가 테스트마다 격리된다는 직접 문장(프로세스 격리에서 따라 나오는 추론), `test(/^module::/)` 예제(문서에 없고 정규식 규칙과 list 출력에서 정리한 것). nextest 쪽 에이전트는 웹 도구 없이 `curl`로 읽었어요.

## Interview

- none: 범위는 리더의 카드 C-819예요(사용자의 2026-12-06 15:14 KST 우선순위 지시에서 나온 카드). 열려 있던 선택(유지 기준과 시범 뒤 범위)은 2026-12-06 18:14 KST에 사용자에게 물었고 승인 줄과 D-12, D-13에 기록돼 있어요.

## Non-goals

- No change to the library, the binaries or what a test asserts. Bodies move; assertions do not change.
- No rewrite of closed SPECs. Their recorded `--test <old>` commands are read through the area table (REQ-6).
- No change to the Python tests or to the unit tests in `src/`.
- No sccache or CoW change; the build-folder cards own those.

## Requirements

- REQ-1: The test tree shall hold one test crate per area at `tests/<area>/main.rs` for the eight areas of the area table.
- REQ-2: Each moved file shall become the module `<old target name>` of its area crate with every test function name unchanged.
- REQ-3: The area table shall be one tracked file `tests/areas.toml` that maps each first word of a test file name to its area.
- REQ-4: A scan test shall fail when a `tests/*.rs` file or an area module has a first word the area table does not map, or when a top-level `tests/<name>.rs` belongs to an area that has moved.
- REQ-5: When a change selects an old target that has moved, check affected shall build its area crate once and run the selected modules through a name filter.
- REQ-6: When a recorded AC command names `--test <old target>` of a moved area, the AC command lint shall resolve it through the area table.
- REQ-7: Each target list shall name the area crate and a module filter for every moved target in the slice that moves it (the lists are `tools/repo_scans.json`, `.config/nextest.toml` and `tools/ci_scope.py`).
- REQ-8: A test file that calls `set_var` or `remove_var` or `set_current_dir` shall stay a test target of its own.
- REQ-9: Each slice shall move exactly one area and land alone.
- REQ-10: Each slice shall record the cold `cargo test --no-run` CPU seconds, wall time, build-folder size and file count before and after, and the test count from `cargo nextest list` equal before and after.
- REQ-11 (REQ-5): If an area crate fails to build, then check affected shall report every selected module of that area as failed.
- REQ-12 (REQ-6): If a recorded `--test <name>` names neither a test target nor a mapped module, then the AC command lint shall fail on that line.
- REQ-13 (REQ-7): A scan command that names several modules of one area crate shall put the first filter before `--` and the others after it, as cargo takes one test name before `--`.
- REQ-14 (REQ-4): Each scan that reads the test sources shall read the module files of an area crate.
- REQ-15 (REQ-5): The selection of a moved module by its old target name shall add the area crate once as the `--test` argument and, under nextest, one filter set that keeps the solo targets whole and narrows the area crate to the picked modules.
- REQ-16 (REQ-14): The exemption and baseline tables of those scans shall name a moved file by its `tests/<area>/<module>.rs` path.
- REQ-17 (REQ-3): The home guard baseline shall name a moved test by the area crate as its binary and `<module>::<fn>` as its name.
- REQ-18 (REQ-2): A test that starts its own test binary again shall name the child test by its module path when the file is a module of an area crate.
- REQ-19 (REQ-1): The test tree shall keep a target of its own for each top-level test file that a `src/` unit test or a file held by another open card names by its top-level path.
- REQ-20 (REQ-10): A slice shall stay in the tree only while its numbers of REQ-10 and D-10 meet the criterion that the user chose at approval (D-12); otherwise it is reverted.
- REQ-21 (REQ-7): A slice shall change in the target lists (`tools/repo_scans.json`, `.config/nextest.toml`, `tools/ci_scope.py`) only the names of the targets it moves.
- REQ-22 (REQ-5): A slice shall leave the order of the check's steps, the rule that picks tests, and the groups and time limits of the nextest profile to SPEC-20261206-cheap-checks-first and SPEC-20261206-test-split, apart from the names of the targets it moves.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-9): after a slice, `tests/<area>/main.rs` declares one module per moved file, `cargo nextest list --test <area>` lists every moved test as `<old target>::<fn>`, and the total test count equals the count before the slice.
  verify: `cargo test --locked --offline --test test_area_layout`
- AC-2 (REQ-3, REQ-4): every first word of every test file and area module is in `tests/areas.toml`; a planted `tests/<moved area word>_x.rs` and a planted unmapped word each fail the scan.
  verify: `cargo test --locked --offline --test test_area_layout area_table_`
- AC-3 (REQ-5, REQ-11): for a one-`src/`-file range, `check affected --list` names at most the eight area crates plus the solo targets, and each test step carries a filter of the selected modules; a planted build failure of one area crate marks all its selected modules failed.
  verify: `cargo test --locked --offline --lib check_affected::tests::`
- AC-4 (REQ-6, REQ-12): a recorded AC line `cargo test --test <moved target> <filter>` passes the AC command lint, which resolves it to `--test <area> <moved target>::<filter>`; a line naming an unknown target fails it.
  verify: `cargo test --locked --offline --test ac_command_lint area_`
- AC-5 (REQ-7): no `--test <name>` in `tools/repo_scans.json`, `.config/nextest.toml` or `tools/ci_scope.py` names a target that is no longer a file.
  verify: `cargo test --locked --offline --test test_area_layout scan_list_`
- AC-6 (REQ-8): the three files that change process-global state stay top-level targets, and a scan fails when an area module calls `set_var`, `remove_var` or `set_current_dir`.
  verify: `cargo test --locked --offline --test test_area_layout solo_`
- AC-7 (REQ-10): the slice's READY quotes the before-and-after numbers of a cold `cargo test --no-run` in a throwaway worktree, and the equal nextest counts.
  verify: `cargo nextest list --locked --offline --workspace`
- AC-8 (REQ-20): the slice's READY names the criterion chosen at approval, quotes the four builds of D-10 before and after on the same machine, and states keep or revert · manual: read the READY note and the Result table of the slice
- AC-9 (REQ-21, REQ-22): the diff of a slice in `.config/nextest.toml`, `tools/repo_scans.json`, `tools/ci_scope.py` and `src/check_affected.rs` changes only names of the targets the slice moves, apart from the one change REQ-11 asks for in `src/check_affected.rs` · manual: the reviewer reads `git diff <base>..<head>` of those four paths

### The area table (first word of the file name → area; measured counts at `4b173d8849`)

| area | files | tests | first words |
| --- | --- | --- | --- |
| card | 81 | 1,059 | card claim ledger queue dispatch startable board journal handoff recurring close goal decision trailer commit forge labels github gitlab import release |
| update | 58 | 768 | update install migrate migration generation versioning switch models model retired removed self freshness baseline go |
| home | 48 | 524 | home hygiene worktree heavy process path exe binary bin archive recovery revert state apply |
| project | 66 | 777 | project profile language placeholder gitignore skeleton agents agent claude codex omp orca host hook hooks script secret key scope |
| lane | 50 | 601 | lane leader session launcher headless run work flow next message context usage pty stdin mode question |
| screen | 33 | 257 | statusline status ui style banner output help cli error html report reports troubleshooting struct |
| spec | 65 | 767 | spec sdd audit review gate check ac test flaky green parity boundary protected rule core bundle flake skills skill workflow product ontology public code doc |
| repo | 34 | 276 | atlas search index prop plan optimize diff edit e2e windows cargo ops hot no empty generic git repo layout base sync |

Total: 435 files, 5,029 tests, no file unmapped. The rule is the file name's first word, because it is the one fact every file already has. The words are grouped by the `src/` area the tests drive.

### Expected build count for a one-file `src/` change

| step | today | after all slices |
| --- | --- | --- |
| clippy `--all-targets` | lib, 2 bins, 435 test crates | lib, 2 bins, 8 area crates and 3 solo crates |
| test step build | 43–70 test binaries, each linking the library | the selected areas' crates: 8 for every sampled commit (the scan list spans all areas) plus any selected solo target |
| test step run | the selected targets | the same tests, through module filters; run time about equal |
| `tests/common` compiled | once per declaring target (359) | once per area crate (8) and solo crate |

The run time stays about the same because the same tests run. The saving is in compiling, linking and the build folder; the report quotes "compile … 3x" and "artifacts … 5x" for one project. Each slice measures its own numbers (REQ-10).

### Name filters and isolation

- Cargo: `cargo test --test <old> <f>` becomes `cargo test --test <area> <old>::<f>`, and a whole old target becomes `cargo test --test <area> <old>::`.
- Nextest: `binary(<old>)` becomes `binary(<area>) & test(/^<old>::/)`.
- Known limit of the cargo runner (found in slice 1): libtest filters are substrings, not prefixes. `cargo test --test card claim_cli::` also runs `card_reclaim_cli::…`, and `dispatch_cli::` also runs `card_dispatch_cli::…`. The cargo runner over-selects there; the nextest runner is exact, because the filter set anchors `^<module>::`. `check affected` runs nextest when it is installed, and the READY receipt names the runner.
- Selection stays by old target name (slice 1, D-6): `select_pick` is unchanged and the moved modules are read as `TestFile` entries of their area, so the name logic of SPEC-20261124-card-select-batch-land keeps working. Only `steps()` turns the picked old names into the one area `--test` and the filter set.
- HOME: every child gets its temporary HOME through `tests/common` (`Command::env("HOME", …)`, `env_clear` for git). That is per child process, not process-global, so it holds in one process.
- Session id: the 29 files that name `CLAUDE_CODE_SESSION_ID` set or remove it on the child `Command`. Any that call `std::env::set_var` instead fall under REQ-8.
- `cargo test` runs one area's tests as threads of one process; nextest keeps one process per test. The three solo files and the nine files with a process-global static are the only shared-state surface. The statics are read once and stay correct in one process; slice 0 checks each (U-2).

## Scope

- SPEC slice (now): `.moai/specs/SPEC-20261123-test-area-crates/**`.
- Slice 0 (after build 19):
  - `tests/areas.toml`;
  - `tests/test_area_layout.rs`;
  - `src/check_affected.rs` (module filter and area build);
  - `tools/check_ac_commands.py` or its Rust port (AC lint resolution);
  - `docs/design-review/appendix/operations/check.md`.
- Slices 1 to 8, one area each:
  - `tests/<area>/**` and the moved `tests/*.rs` of that area;
  - `tools/repo_scans.json`, `.config/nextest.toml` and `tools/ci_scope.py` (the moved names only);
  - the docs, skills and agents lines that name a moved `--test`.

## Plan

0. Slice 0: the table, the layout scan (it passes with nothing moved yet), check affected's area build with module filters, and the AC lint resolution. No file moves.
1. One slice per area, in this order. 순서는 열린 브랜치가 그 영역의 파일을 바꾼 횟수를 재서 적은 것부터예요. card 영역은 D-6에 따라 먼저 갔고 끝났어요(슬라이스 1). 2026-12-06에 다시 잰 나머지는 repo(11), screen(15), home(19), update(22), project(26), lane(30), spec(31)이에요. 슬라이스 2는 아래 repo 시범이고, 그 뒤 슬라이스는 시범의 유지·되돌림 판정(D-12)이 나고 사용자가 이 SPEC을 승인한 뒤에(D-11, D-13) 시작해요.

   Each slice does the following:
   - re-measure the open branches;
   - `git mv` the area's files into `tests/<area>/`;
   - write `main.rs`;
   - turn each file's `mod common;` into a use of the crate's one `common` module;
   - update the scan list, nextest file and ci_scope names;
   - run the area crate and its readers;
   - measure (REQ-10);
   - READY.
2. A lane whose open branch changes a moved file merges the tip once and moves its edit into the module (the scan of REQ-4 points it there). The lander states in each MERGED note which area moved.

### 슬라이스 2: repo 영역 (카드 C-804, 개정 3)

`f3b5a1ac8e`에서 repo 영역의 최상위 테스트 파일은 47개입니다. 44개를 `tests/repo/` 모듈로 옮기고 3개는 따로 남깁니다(D-9).

쓰는 곳: `tests/repo/**`, 옮기는 `tests/*.rs`, `tests/areas.toml`과 `tools/repo_scans.json`(둘 다 line lease), `tests/test_area_layout.rs`, `tests/repo_scans_table.rs`, `tests/state_folder_mentions.rs`, `tests/process_table_default.rs`, `tests/fixtures/state_folder_literals/allow.tsv`, `tests/fixtures/home_isolation/binary_without_home.txt`.

확인: AC-1, AC-5, AC-6, AC-7을 이 슬라이스에 적용하고, `moai check affected --list`가 `tests/repo/` 파일 하나의 변경에서 `--test repo`와 모듈 필터를 고르는지 출력으로 남깁니다. 전후 측정은 D-10의 네 가지를 같은 머신, 같은 명령으로 합니다. 사용자가 고른 기준이 나아지지 않으면 되돌립니다.

REQ-11(영역 바이너리 빌드 실패를 고른 모듈마다 보고)은 이 슬라이스에서도 열린 채입니다. 등록부를 늘리기가 아닌 방식으로 바꾸므로 tier 2이고, READY 체크는 넓은 세트가 돕니다.

## Risks

- R-1: Conflicts with open branches. A moved file that a branch edits becomes a rename conflict. The order and one area per slice keep each wave small; project, with 29 open edits, goes last.
- R-2: One process for an area under `cargo test`. Shared state across threads could make a test flaky. REQ-8 and the nine statics check guard it; nextest keeps process-per-test.
- R-3: The always-on scan list spans every area, so every check builds all eight crates. Each is bigger than one old binary. If one area crate's link time exceeds the old per-target sum, the slice's measurement shows it, and the area splits in two (the table allows up to 12). uv의 측정도 같은 범위를 가리켜요(개정 4 추가): 바이너리 91개를 하나로 합친 뒤 테스트 하나만 고쳐도 묶음 전체가 다시 링크돼서 12개 harness로 다시 나눴고(하나는 7.52초, 12개는 2.60초, 파일당 62개는 2.58초에 실행 파일 합 1,700.9 MiB), 그래서 영역은 8~12개가 쓸 만한 크기예요(D-1).
- R-4: `ac_command_lint` builds a target during a test when a recorded command names one outside the selection. With area crates it builds a whole area. Slice 0 resolves names through the table without building.
- R-5: 합친 영역의 테스트 파일 하나를 고치면 영역 크레이트 전체가 다시 컴파일돼요(크레이트 하나가 컴파일 단위 하나이고 Cargo의 fresh 판정은 파일 수정 시각이에요). 지금은 작은 바이너리 하나만 다시 컴파일돼요. 레인이 가장 자주 반복하는 빌드가 바로 이것이라서 D-10이 세 번째 빌드로 재고, D-12가 이를 10%보다 더 느리게 만드는 슬라이스를 되돌려요. 증분 컴파일(`dev`와 그 상속인 `test`의 기본)이 비용을 줄이는데 여기서는 재지 않았어요. 공개 측정이 같은 방향이에요(Cargo PR #5022에서 파일 하나를 고친 뒤 재빌드가 3.38초에서 4.96초, uv에서 하나로는 7.52초에 12개로는 2.60초).
- R-6: 전체 이동이 줄일 수 있는 몫은 작은데(차가운 빌드의 약 1~1.5분, 체크의 약 10%, 위 다시 잰 값) 파일 562개와 공유 목록을 건드려요. 순서, 슬라이스마다 영역 하나, D-12와 D-13이 단계를 작고 되돌릴 수 있게 하고, 시범 뒤에 멈추는 것도 유효한 결과예요.

## Decisions

| id | decision | reason | rejected |
| --- | --- | --- | --- |
| D-1 | Eight areas by the first word of the file name, in one tracked table. | Every file has the word; 435 files map with none left over; areas hold 33–81 files. | One crate `tests/it` (a one-line change relinks everything); split by src module (needs a module map that cargo's dep-info cannot give). |
| D-2 | Keep test function names; the old target name becomes the module path. | Filters translate mechanically (`<old>::`), and history and verdicts stay readable. | Renaming tests. |
| D-3 | Old SPECs keep `--test <old>`; the lint resolves them through the table. | 2,306 lines in 272 SPECs; closed SPECs are records. | Rewriting closed SPECs. |
| D-4 | Use auto-discovery of `tests/<area>/main.rs`, with no `autotests = false`. | No `Cargo.toml` edit: that file is hot, and editing it rebuilds every folder. Unmoved files stay targets during the migration. | `[[test]]` entries for every target. |
| D-5 | Order: fewest open-branch edits first. | Measured per area; it limits each wave of conflicts. | Biggest saving first. |
| D-6 | Slice 1 moves the card area first, ahead of the order of D-5 (leader dispatch, note 8564): the area that changes most often is where the saving counts. One area per slice still holds; the open branch that holds `tests/card_heartbeat_cli.rs` (C-117) is not moved yet. | The leader's priority; the conflict is one file, left on top. | Waiting for the fewest-edits order. |
| D-7 | `card_cleanup_outbox_cli` stays a top-level target (REQ-8: it calls `set_var`). | A process-global call must not share one process with other modules. | Moving it and rewriting its test. |
| D-8 | `tests/card_heartbeat_cli.rs` is a new file of the open card C-117 and is not on the integration tip, so slice 1 does not move it and does not write it. The layout scan (REQ-4) refuses a top-level `tests/card_*.rs` once the card area has moved, so C-117 adds it as `tests/card/card_heartbeat_cli.rs` with one `mod` line in `tests/card/main.rs` when it merges the tip. | C-117 holds the path; the scan points its author to the module. | Waiting for C-117 to land before moving the area. |
| D-9 | The repo area is the next slice and a pilot (card C-804): `repo_scans_table`, `git_env_scrub` and `e2e_temp_home_cli` stay targets of their own (REQ-19), so `src/check_affected.rs`, `src/check_fast.rs` and `src/heavy_slot.rs` are not changed. | The unit tests of the first two files read them as top-level targets; `tests/skill_references_scan.rs`, held by another open card, names the third. | Changing those `src/` files in this slice. |
| D-10 | The pilot measures four builds before and after: cold, nothing changed, one test file touched, and `tests/common/mod.rs` or a `src/` file touched. Which of them decide keeping or reverting the slice is the user's choice at approval, from the before numbers. | Merging can speed up one build and slow another down; no number is measured yet. | Choosing the measure from reasoning alone. |
| D-11 | Files move only after the user's approval and after the card that now edits the same test ledgers (C-753) has landed. The before numbers that decide are taken again on that tip. | Both change `tests/repo_scans_table.rs`, `tests/state_folder_mentions.rs` and the state folder allow list. | Moving on today's tip. |
| D-12 | 시범과 이후 슬라이스는 사용자가 승인 때 고른 기준이 D-10의 네 가지 빌드에서 맞을 때만 유지해요. 추천 기준: 차가운 빌드가 합친 바이너리 하나당 CPU 0.4초 이상 줄고(슬라이스 1은 0.81초), 나머지 세 빌드는 10%보다 더 느려지지 않아요. | 얻을 수 있는 몫이 작아서(체크의 약 10%, 위 다시 잰 값) 레인이 가장 자주 반복하는 빌드(테스트 파일 하나 수정)를 느리게 하는 슬라이스는 차가운 빌드에서 줄인 것보다 더 많이 잃어요. SPEC-20261206-lane-build-dir처럼 전체 빌드의 25%를 기준으로 삼으면 어떤 영역도 통과하지 못해요(47개 파일은 바이너리의 약 8%예요). 공개 측정도 같은 쪽이에요: Cargo PR #5022는 파일 하나를 고친 뒤 재빌드가 46.75% 느려졌고, uv는 하나로 합쳤다가 12개로 다시 나눴어요. | 슬라이스마다 차가운 빌드 25% 단축을 기준으로 삼기, 기준 없이 모든 슬라이스를 유지하기. |
| D-13 | 이 SPEC이 승인되고, 같은 테스트 표를 잡고 있던 카드(C-753)가 랜딩되고(랜딩됨), 체크의 실행 시간을 맡는 카드(SPEC-20261206-test-split, C-817)가 랜딩되기 전에는 파일을 옮기지 않아요. | 실행이 체크의 약 90%이고(위 다시 잰 값), 그 카드가 nextest 프로필을 바이너리 이름으로 바꾸는데 이동이 그 이름을 바꾸기 때문이에요. 2026-12-06 노트 13206의 측정 뒤 리더의 지시이고 사용자 승인이 아니에요. | 지금 repo 영역을 C-817과 동시에 옮기기. |
| D-14 | 같은 선택 코드와 `.config/nextest.toml`을 바꾸는 두 카드와의 경계("체크 카드와의 경계" 참고). | 세 카드가 `src/check_affected.rs`와 `.config/nextest.toml`을 고쳐요. 사실마다 주인이 하나면 슬라이스가 다른 카드의 규칙을 다시 쓰지 않아요. | 세 카드를 한 SPEC으로 묶기. |

### 체크 카드와의 경계

- 이 SPEC(카드 C-819)은 테스트 파일이 어디에 있는지(`tests/<area>/`), `tests/areas.toml`, 옮긴 옛 타깃 이름을 영역 크레이트와 모듈 필터로 바꾸는 일(`steps()`와 스캔 목록, REQ-5와 REQ-15), 세 타깃 목록에 적힌 옮긴 타깃의 이름을 맡아요.
- SPEC-20261206-test-split(카드 C-817)은 scan·fast·slow 묶음에 어떤 테스트가 드는지, 느린 테스트의 시간 제한, 테스트 스레드 수, 고정 선택 표본과 재생, 랜딩이 선택 결과를 인정하는지를 맡아요. 그 묶음의 필터셋은 바이너리 이름(`state_folder_literal_scan`, `test_area_layout`와 그 REQ-3의 나머지)으로 적혀 있어요. 그중 하나를 옮기는 슬라이스는 그 이름만 `binary(=<영역>) & test(/^<모듈>::/)`로 바꾸고 묶음의 나머지는 건드리지 않아요.
- SPEC-20261206-cheap-checks-first(카드 C-814)는 체크 단계의 순서, 순서표 자리를 요청하기 전에 일찍 끝내기, 범위가 어떤 단계를 계획하는지(예: Rust 경로가 안 바뀌면 `clippy` 없음), 커밋 때의 검사를 맡아요. 슬라이스는 이 중 아무것도 바꾸지 않아요.
- 셋 중 하나가 먼저 랜딩하면 공유 파일의 line lease 아래에서 나머지 브랜치에 머지해요. 영역 표와 nextest 이름이 접점이에요. C-817이 랜딩된 뒤에는 그 재생 테스트(고정 표본 셋과 기록된 실패)가 모든 슬라이스에서 초록이어야 해요. 옮긴 타깃은 영역 표로 읽으므로, 재생이 누락을 보고하게 만드는 슬라이스는 되돌려요.

### Unsettled

- U-1: (해소, 개정 4) Cargo의 `tests/<dir>/main.rs` 자동 발견은 이 저장소에서 슬라이스 1이 `tests/card/main.rs`를 `card` 타깃으로 실제로 빌드하고 실행해서 확인됐어요(Result).
- U-2: Check the nine files with a process-global static one by one. Each either reads a constant once or needs REQ-8.
- U-3: 영역마다 실제로 줄어드는 몫. 보고서의 3배와 5배는 다른 프로젝트의 값이에요. 개정 4에서 공개 측정 다섯 건을 읽었고(위 "개정 4에서 읽은 자료"), 이 저장소의 값은 슬라이스 1의 한 번 측정(바이너리당 wall 0.16초, CPU 0.81초)뿐이라서 시범이 영역마다 다시 재요(D-10, D-12).

## Result

Slice 1, the card area (2026-11-25, lane agent-3, base `b0bffbbd48`; the tested head is the one named in the READY note of the card). Status: slice 1 is repaired after the first audit (FAIL, blockers B1 and B2, see "Repair after the audit" below) and waits for the second independent audit. Slices 0 and 0b stay as they were (the table, the scan of it, the readers of an area folder).

What slice 1 holds:

- 100 test files of the card area are modules of `tests/card/main.rs` (`git mv`, one `mod` line each, sorted), each `mod common;` is `use crate::common;` and the crate declares `common` once (`#[path = "../common/mod.rs"]`). Six `use crate::common;` lines that nothing used were dropped.
- `card_cleanup_outbox_cli` calls `set_var`, so it stays a top-level target (REQ-8, D-7); `tests/areas.toml` lists it in `solo`. `tests/card_heartbeat_cli.rs` of the open card C-117 is not on the tip and is not moved (D-8).
- `src/check_affected.rs` (name resolution only; `select_pick` is unchanged): a moved module is read as a `TestFile` of its area and is still selected by its old target name, `steps()` puts the area crate on the command line once and, under nextest, adds one filter set (`kind(lib) | kind(bin) | binary(=<solo>) | (binary(=card) & (test(/^<module>::/) | …))`), and the scan list text is folded back to old names. REQ-5 and REQ-15.
- `tools/repo_scans.json` names a moved module as `--test card <module>::`, several modules of one crate as `--test card <first>:: -- <others>::` (REQ-13); `fold_area_checks` reads both forms.
- The scans that read the test sources (`repo_scans_table`, `home_isolation_scan`, the exemption and baseline tables, `state_folder_literals/allow.tsv`) read the module files of an area crate and name a moved file by `tests/card/<module>.rs` (REQ-14).

Measurements, one run each, on a clean `git archive` export, cold `cargo test --locked --offline --no-run` with `CARGO_INCREMENTAL=0`, no wrapper, inside one heavy slot, while other lanes ran (load average 18.7 before, 22.3 after). Scripts `baseline.sh` and `after.sh` in the lane's scratchpad:

| item | before `b0bffbbd48` | after (the card move, before the repairs) | change |
| --- | --- | --- | --- |
| wall time | 161.49 s | 145.85 s | −15.64 s (−9.7%) |
| CPU time (user + sys) | 566.98 + 87.79 = 654.77 s | 507.30 + 66.15 = 573.45 s | −81.32 s (−12.4%) |
| build folder `target/` | 2,464,028 KB | 2,139,976 KB | −324,052 KB (−13.1%) |
| files under `target/` | 5,566 | 4,631 | −935 (−16.8%) |
| test executables | 520 | 421 | −99 (100 modules became one crate) |
| peak memory | 3,029,336,064 B | 3,018,194,944 B | about equal |
| `cargo nextest list` lines | 8,171 | 8,179 | +8 |

The after run was taken on the card move before the repairs (a revision that the later squash into one code commit replaced); the repairs that the whole-area run and the receipts found (below) change no build step. The card area is 1,330 of the repository's tests, so the saving is one slice's share; the cargo runner builds the library once in both runs. The load differs between the runs and each is a single run, so the figures are an estimate of the order, not a benchmark.

Equal counts and names (AC-7, criterion 1 of the card):

- `cargo nextest list` before (8,171 lines) and after (8,179): the 1,330 tests of `moai-cli::card <module>::<fn>` fold to the old `moai-cli::<module> <fn>` with an empty difference both ways; the 8 extra lines are the 8 new unit tests of `check_affected::tests` that this slice adds (`scratchpad/compare_lists.py`).
- Selection under old and new names for the real range `0537ee7933~1..0537ee7933` (`check affected --list`, 95 old targets): the old names pick 3,323 tests (the lines of those targets in the list before the move, plus the library and the binary); the new step's own arguments, listed by `cargo nextest list`, pick 3,331, and the difference is the same 8 new unit tests (`target/agent-3/count_selected.py`).

Known limit of the cargo runner (SPEC "Name filters"): libtest filters are substrings, so `claim_cli::` also picks `card_reclaim_cli::` and `dispatch_cli::` also picks `card_dispatch_cli::`. Nextest is exact.

Checks (every cargo run in `moai heavy-slot-acquire --name agent-3 --max 4`):

- The readers, 12 test binaries (`test_area_layout`, `check_affected_cli`, `check_affected_scans_cli`, `check_affected_tables_cli`, `home_isolation_scan`, `hook_dispatch_cli`, `leader_cli`, `repo_scans_table`, `spec_doc`, `worktree_cleanup_triggers`, `ac_verify_required`, `state_folder_literal_scan`) and the lib tests of `check_affected::`: 254 passed. Before the repair 5 of 205 failed (the solo list, the exemption tables, the home isolation baseline), then 2 of 215 (`every_check_names_a_real_target_and_test` and the state folder baseline); each is repaired above.
- The whole moved area, `cargo nextest run --test card`, first run (`target/agent-3/card-area-run.log`, 320.8 s): 1,285 passed and 45 failed, in two causes that the moves had introduced and the readers above did not show. (a) 34 tests that the home guard tolerates by `<binary>` and `<test name>` (`tests/fixtures/test_home_guard/baseline.tsv`) failed with `HOME-GUARD: touched its HOME`, because the binary is now `card` and the name `<module>::<fn>`; the 37 rows of the moved modules are `card<TAB><module>::<fn>` now, and `check_baseline` of `tests/test_home_guard.rs` finds a test of an area crate in `tests/<area>/<module>.rs` (new test `a_baseline_line_of_an_area_crate_names_the_test_in_its_module_file`). (b) 11 tests of four modules (`ledger_open`, `ledger_recover`, `ledger_reservation`, `ledger_card_landed_migration_cli`) start their own test binary again with `--exact <name>` and waited for a racer that never ran; the child name now takes its module path from `module_path!()`, and stays `<fn>` when the file is a top-level target.
- The same run after those repairs, `cargo nextest run --test card --test test_home_guard` (`target/agent-3/card-area-run2.log`, 163.3 s): 1,384 passed, 0 failed.
- The first receipt of the slice (head `c57b68a792`, `target/check-affected-c57b68a79206/`) was FAIL, `clippy=101 test=100`, and found two more: `clippy::duplicate_mod` because two card modules each loaded `tests/common/ready_receipt.rs` by `#[path]` (it is declared once in `tests/card/main.rs` now and the two modules `use crate::ready_receipt`), and `rule_history_guard::every_test_file_named_in_the_history_exists` because it looked for a moved file only at `tests/<name>.rs` (it also looks in an area crate folder now, `tests/rule_history_guard.rs`, scope widened with a reason). After both, `cargo clippy --locked --offline --all-targets -- -D warnings` exits 0 and `rule_history_guard` plus the two `card_ready_*` modules pass (29 passed).
- Guard mutants (one slot call, `target/agent-3/mutants3.py`, tree clean afterwards), each killed with exit 100 by the named test: `steps()` adds the area crate once (`area_modules_run_through_their_crate_with_a_module_filter`), the module filter is anchored at `^` (`a_target_of_its_own_stays_whole_beside_an_area_crate` and the same test), and the scans read the module files of an area crate (`exemptions_are_not_stale` and `file_read_exemptions_are_readers_with_a_reason_once`).

- Receipts, bare `moai check affected` (150 targets, 135 scans): the first run failed in clippy (`duplicate_mod` of the shared `ready_receipt` helper, repaired by loading it once in `tests/card/main.rs`) and in `rule_history_guard` (it did not read an area folder); the second failed in one test, `layout_moved_areas_agree_with_their_main_rs`, which wanted a file for the `#[path]` module (repaired: a module under `#[path]` needs no file, like `common`); the third passed with 5,033 of 5,033 tests.

Per acceptance criterion:

- AC-1: met for the card area — `cargo test --locked --offline --test test_area_layout` passes at the head (part of the 254), and the list comparison above shows each moved test as `<module>::<fn>` with the total equal plus the 8 new unit tests.
- AC-2: met — unchanged by this slice, `area_table_*` pass in the 254.
- AC-3: partial — name resolution, the one `--test` per area crate and the nextest filter set are done and pinned by 8 new unit tests of `check_affected::tests`; the verify line is `cargo test --locked --offline --lib check_affected::tests::`. REQ-11 (report every selected module of a crate that fails to build as failed) is not done and stays open.
- AC-4: met — unchanged, `ac_command_lint area_` is part of the receipt's full set.
- AC-5: met for the names this slice moves — `scan_list_names_only_existing_targets_and_paths` and `every_check_names_a_real_target_and_test` pass; `.config/nextest.toml` and `tools/ci_scope.py` name no moved target.
- AC-6: met — `solo_files_stay_top_level_targets` lists `card_cleanup_outbox_cli` and passes.
- AC-7: met for slice 1 — the numbers and equal counts above.

Repair after the audit (2026-11-25, same branch, the leader's one-time instruction to merge the NeXT tip `0babbe3566` into it; the receipt of the repaired head is quoted in the REPAIRED note of the card):

- B1, the selection missed modules. `read_area_modules` counted only an exact `use crate::<helper>;` line as a helper use, but six moved modules (`close_check_cli`, `startable_shared`, `release_suite`, `ledger_forge_only_cli`, `close_step_2903`, `decision_file_cli`) name `crate::common::MOAI_BIN` by a path with no `use` line, so a change of `tests/common/` no longer selected their 15 tests. Repair: the helpers of a crate are the modules its `main.rs` declares that have no file of their own in the folder (`common`, `ready_receipt`); a module that names `crate::<helper>` as a whole word (a `use` line, a path, or a `use crate::{a, b}` group) is a user of it. Tests, all in `check_affected::tests`: `a_helper_named_by_a_path_alone_is_read_from_the_file_and_selected` reads temporary files in each form (and a longer name `crate::common_x` and a sibling module `crate::card_cli::f` are no use) and selects under both the full and the lane pick; `a_change_of_the_common_helper_selects_every_real_card_module_that_names_it` reads the repository's own `tests/card/` and requires each module that names the helper, the six among them, to be selected by `tests/common/mod.rs`.
- B2, the slice could not land on the tip. The merge of the NeXT tip needed three repairs, made on this branch: (a) `Selection` has the `areas` field and the NeXT `select_card` built a `Selection` without it (E0063 in the merged tree); `areas_of` now computes it for the full, lane and card picks, pinned by `the_card_pick_of_an_area_module_names_its_crate`. (b) `tests/fixtures/state_folder_literals/allow.tsv` and `tools/repo_scans.json` conflicted; the moved lines keep their area-crate form and the rows and targets the NeXT tip added are carried over. A script compared the test targets each of the 71 scans runs, folded to old names, with the NeXT table: it found one lost target (`repo_claude_md` in `reads-skills`), put back, then 0 of 71 differ. (c) `tests/card_land_batch_cli.rs`, added by the NeXT tip, is a card test and moved to `tests/card/card_land_batch_cli.rs` (one `mod` line in `main.rs`, `use crate::common`, its allow row under the new path).
- N1: `table_violations` also reads a module added to a moved area (`tests/<area>/<module>.rs`) against the state folder allow list by its longer path (`table_violations_read_a_module_added_to_a_moved_area_by_its_longer_path`). The scan table precheck (`scan_violations`) still reads only top-level files; the real `repo_scans_table` test catches an area module, so this stays a gap (9).
- Checks after the repair (all in `moai heavy-slot-acquire --name agent-3 --max 3`): the lib tests of `check_affected::tests::` 43 passed; on the merged tree `cargo nextest run` of the lib, `test_area_layout`, `state_folder_literal_scan`, `repo_scans_table`, `check_affected_card_select` and the `card_land_batch_cli::` modules of the card crate: 2002 passed, 0 failed.
- Guard mutants (`target/agent-3/mutants4.py` and `mutants5.py`, one slot call each, tree clean afterwards), each killed with exit 100 by the named test: a path use of a helper is no use (`a_helper_named_by_a_path_alone_is_read_from_the_file_and_selected` and the real-file test), `crate::common_x` counts as `crate::common` (the same first test), the card pick leaves `areas` empty (`the_card_pick_of_an_area_module_names_its_crate`), the allow list skips a module of a moved area (`table_violations_read_a_module_added_to_a_moved_area_by_its_longer_path`).
- Not done: REQ-11 stays open (audit N2, AC-3 stays partial). The merged tree was built by the checks above and the receipt of the repaired head, not by a whole `cargo test` (the leader's).

Gaps: (1) the figures are one run each under changing load. (2) Windows and Linux were not run. (3) REQ-11 is open, so a crate that fails to build is not reported per module. (4) The open card C-117 adds `tests/card_heartbeat_cli.rs`; the layout scan will refuse it at the top level (D-8). (5) `docs/release-rehearsal-2026-11-12.md` names `--test release_suite` as a record and is read through the table, not rewritten. (6) The shared files `src/check_affected.rs`, `tools/repo_scans.json` and `tests/fixtures/state_folder_literals/allow.tsv` were edited under a line lease, and `cargo fmt` later re-wrapped two lines of the new unit tests in `src/check_affected.rs` outside one. (7) The scope of the card grew twice with a reason (the readers, the home guard baseline). (8) The self-starting tests of four modules got a module-path prefix on the child name; that is the one change inside moved bodies, and without it eleven of them wait for a racer that never starts. (9) The scan table precheck does not read a module added to a moved area (audit N1); the allow list precheck does. The audit's N4 and N5 (the spec check size warning, about 55 lines of docs that name the old paths) are not part of this repair; N6 (a non-ASCII arrow in the new `areas` doc comment) is fixed, and the same arrow in the helper's own doc comment is now plain words too.

### 슬라이스 2: repo 영역 시범의 측정과 판정 (2026-12-07, 카드 C-819)

옮긴 것: repo 영역의 최상위 테스트 파일 47개 중 42개를 `tests/repo/main.rs`의 모듈로 옮겼어요(`git mv`, 모듈마다 `mod` 한 줄, `mod common;`은 `use crate::common;`). `cargo_env_developer_dir`, `e2e_temp_home_cli`, `git_env_scrub`, `repo_scans_table`, `windows_unix_gate_scan`은 `src/check_affected.rs`, `src/check_fast.rs`와 nextest scan 프로필이 이름으로 묶고 있어서(REQ-19) 따로 남기고 `tests/areas.toml`의 `solo`에 넣었어요. 이름이 따라가야 하는 곳은 `tools/repo_scans.json`(검사가 크레이트와 모듈 필터를 이름, REQ-13), `.config/nextest.toml`의 느린 목록 세 곳, 상태 폴더 허용 목록, HOME 격리 목록, `repo_scans_table`의 예외 표, `test_area_layout`의 solo 고정이었어요. 상대 경로를 쓰는 여섯 파일(`include_str!`와 `#[path]`)은 새 폴더에 맞췄고, 세 `prop_*` 모듈은 모듈 경로 아래 자기 테스트를 각각 지키려고 `#[allow(clippy::duplicate_mod)]`로 공유 생성기를 따로 읽어요. `repo_scans_table`의 읽는 코드는 `<모듈>::<함수>` 필터도 읽게 넓혔어요(검사는 약해지지 않았어요). 이 변경은 커밋 `7eb8c523cd`이고 카드 브랜치에는 없어요. 되돌린 슬라이스는 브랜치 `spec/test-area-crates-slice2-20261207`에 남아 있어요(전 기준은 `e1b4840845`, 새 tip `a627914553` 위).

측정(D-10): 같은 머신과 같은 명령 `cargo test --locked --offline --no-run`(`CARGO_INCREMENTAL=0`은 추적되는 `.cargo/config.toml`의 몫), `git archive`로 낸 폴더 둘(전 `e1b4840845`, 후 `7eb8c523cd`), 한 heavy slot 안에서 차례로, 각 한 번씩이에요. 스크립트와 로그는 카드 워크트리의 `target/c819/measure.sh`, `measure.log`, `measure/*.log`이고, 요약은 카드 노트 13285에 있어요. 부하(load average)는 전 11.7, 후 13.1로 후 쪽이 높았어요.

| 빌드 | 전 wall / CPU(user+sys) | 후 wall / CPU | 변화 |
| --- | --- | --- | --- |
| 차가운 빌드 | 90.91 s / 465.86 s | 90.64 s / 471.69 s | wall −0.3%, CPU +1.3% (+5.83 s) |
| 변경 없음 | 1.17 s / 1.09 s | 1.09 s / 1.02 s | wall −6.8%, CPU −6.4% |
| 테스트 파일 하나 touch | 1.28 s / 1.42 s | 3.20 s / 4.80 s | wall +150%, CPU +238% |
| `tests/common/mod.rs` touch | 49.63 s / 312.04 s | 53.67 s / 334.20 s | wall +8.1%, CPU +7.1% |

실행 파일은 572개에서 531개로(−41), `target/`은 2,763,128 KB에서 2,679,760 KB로(−3.0%), 파일은 6,237개에서 5,868개로(−5.9%) 줄었어요.

판정(D-12, 승인 때 사용자가 고른 기준 (a), 카드 노트 13212): 합친 실행 파일 41개에 대해 차가운 빌드 CPU가 줄지 않고 5.83초 늘었어요(바이너리당 +0.14초, 필요한 값은 −0.4초 이하). 테스트 파일 하나를 고친 뒤 재빌드는 wall +150%, CPU +238%로 10%를 넘었어요(절대값은 1.3초에서 3.2초). 나머지 두 빌드는 10% 안이에요. 그래서 기준에 맞지 않고 REQ-20에 따라 슬라이스를 되돌렸어요. 슬라이스 1(card)의 바이너리당 CPU 0.81초 감소는 repo 영역에서 다시 나오지 않았고, R-5(영역 크레이트 하나가 컴파일 단위 하나)가 테스트 파일 하나를 고친 뒤의 재빌드에서 나타났어요.

돌린 것(모두 heavy slot 안): `repo` 크레이트와 읽는 쪽 12묶음 `cargo nextest run`으로 647개 중 646개 통과, 1개 실패(`repo_scans_table`이 `<모듈>::<함수>` 필터를 읽지 못함, 읽는 코드를 넓힌 뒤 `repo_scans_table`, `test_area_layout`, `check_affected_scans_cli` 56개 모두 통과). 위 네 빌드. 돌리지 않은 것: 슬라이스 head의 `check affected --card`, `cargo nextest list` 개수 비교(AC-7), 전체 `cargo test`(슬라이스가 되돌려져서 필요하지 않아요). AC-8은 이 단락의 표로 채워요: 기준은 (a), 네 빌드의 전후를 적었고 판정은 되돌림이에요.

남은 일: 시범 뒤 범위(카드를 닫을지, 다른 영역을 시도할지)는 사용자에게 다시 묻는 리더의 몫이에요(승인 줄과 D-12, D-13의 "숫자를 보고 다시 묻기"). 이 단락은 승인 줄과 개정 번호를 바꾸지 않아요.
