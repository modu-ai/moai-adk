---
id: SPEC-20261208-python-test-port
title: "Python 테스트를 Rust로 옮길 때 지키는 것: 케이스 대응과 repo 스캔 등록"
status: approved
revision: 1
created: 2026-12-08
branch: card/release-ci-orphan-python-tests-20261208
approval: {by: user, at: 2026-12-09, basis: "사용자 선택(리더 USER-DECISION 노트 13692, 결정 로그 119행)", digest: "sha256:798f14eca2a170824b66e9c0ddd6c6b3bfe1015c4e6fd3eaf10c29235b630ca5"}
---

# Python 테스트를 Rust로 옮길 때 지키는 것: 케이스 대응과 repo 스캔 등록

## Intent

체크에서 Python을 걷어내려면 지금 통과하는 Python 테스트도 Rust로 옮겨야 해요. 옮긴 테스트가 저장소의 추적 파일을 읽으면, 그 파일이 바뀔 때 `moai check affected`가 그 테스트를 고르도록 `tools/repo_scans.json`에 항목이 있어야 해요. 이 파일은 tier 2 바닥 목록에 있어 승인된 SPEC 없이는 랜딩할 수 없어요.

앞선 `SPEC-20261208-release-ci-orphan-python-tests`는 실패하던 129개 메서드만 다루고 나머지를 Non-goals로 뺐어요. 이 SPEC은 대상이 Python이 아닌 테스트 모듈을 옮기는 일을 다뤄요: `tests/ci_install_ripgrep_test.py`(대상 `tools/ci-install-ripgrep.sh`)와 `tests/local_check_test.py`(대상 `tools/local_check.sh`).

## Docs

none: 이 저장소를 고치는 사람만 보는 테스트 이동이에요. 사용자 문서, README, 명령의 동작은 바뀌지 않아요.

## Non-goals

- Python 도구 자체를 옮기는 일(`tools/atlas_*.py`, `tools/mutate.py`, `tools/smoke/smoke.py`, `tools/check_guard.py`)과 그 테스트 모듈. 도구의 동작이 바뀌는 일이라 따로 SPEC을 써요.
- `tools/local_check.sh`의 `unittest` 단계를 빼는 일. 게이트 변경이라 이 SPEC 밖이에요.
- `.github/workflows/**` 변경.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: A slice of this SPEC that deletes a Python test module shall leave, for every test method of that module, a Rust test that asserts the same behavior or a Result line that names the method and why it has none.
- REQ-2: Every ported Rust test that reads a tracked file of the repository shall be selected by an entry of `tools/repo_scans.json` whose scope holds that file.
- REQ-3: A slice of this SPEC shall change `tools/repo_scans.json` only by adding entries for the tests it ports and by removing lines that name a file the same slice deletes.
- REQ-4: A slice of this SPEC shall leave the shell scripts under test and `.github/workflows/**` unchanged.
- REQ-5: A ported test that ends processes shall signal only a process group that the test itself created.

## Acceptance

- AC-1 (REQ-1): for each deleted module the Result gives the count of Python methods and of Rust tests and lists every method without one; the ported tests pass · verify: `cargo nextest run --offline --locked --test repo_ci_install_ripgrep`
- AC-2 (REQ-2): the table test of the scans passes with the new entries and without an exemption line for a deleted file · verify: `cargo nextest run --offline --locked --test repo_scans_table`
- AC-3 (REQ-3): the diff of `tools/repo_scans.json` between the slice base and head holds only added entries and lines that name deleted files; no earlier scan loses a test, a rule or a scope · verify: `git diff <base>..<head> -- tools/repo_scans.json`
- AC-4 (REQ-4): the slice diff holds no path under `.github/workflows` and no `tools/*.sh` · verify: `git diff --stat <base>..<head> -- 'tools/*.sh' .github/workflows`
- AC-5 (REQ-5): the installer test's start budget lets the 40th fake command start and kills the run's own process group at the 41st while the test runner stays alive · verify: `cargo nextest run --offline --locked --test repo_ci_install_ripgrep -E 'test(/budget/)'`

## Scope

- write: `tests/repo_ci_install_ripgrep.rs` and one new Rust test file for the `local_check.sh` cases
- write: `tests/repo_scans_table.rs` (exemption lines of deleted files), `tests/e2e_host_fixture.rs` (its head comment)
- write: `tools/repo_scans.json`, only through `moai card line-lease`
- write: `.moai/specs/SPEC-20261208-python-test-port/**`
- delete: `tests/ci_install_ripgrep_test.py`, `tests/local_check_test.py` (after REQ-1 holds), `tests/e2e/host-codex.sh` (the live-host script of a withdrawn host)
- read-only: `tools/ci-install-ripgrep.sh`, `tools/local_check.sh`
- forbidden: `.github/workflows/**`, any change to `tools/*.sh`, remote settings and any push

## Plan

1. `ci_install_ripgrep` 슬라이스: 커밋 `95f928408a`, `ecf8f09d1b`, `e427fa1820`에 이미 구현돼 있어요(이 SPEC보다 먼저 썼어요). 승인 전에는 랜딩하지 않아요.
2. `local_check` 슬라이스: 승인 뒤에 52개 메서드를 Rust로 옮겨요.

## Risks

- Python 테스트를 지우는 변경이라 옮기면서 단언이 약해질 수 있어요. REQ-1의 Result 대응 목록과 리뷰가 확인해요.
- `ci_install_ripgrep` 테스트는 가짜 명령이 41번째로 시작하면 프로세스를 죽여요. 대상은 테스트가 만든 프로세스 그룹뿐이고(REQ-5), 실행으로 확인해요(AC-5).
- 옮긴 테스트는 macOS에서만 돌려 봤어요. Linux 증거는 첫 릴리스 실행이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 앞선 SPEC을 고치지 않고 새 SPEC으로 해요 | 앞선 승인은 실패하던 129개만 덮고 `tools/repo_scans.json`은 쓰기 범위 밖이에요 | 두 SPEC을 합치는 개정 |
| D-2 | 대상이 Python 도구인 테스트 모듈은 빼요 | 테스트만 옮길 수 없고 도구의 동작을 바꾸는 일이에요 | 범위를 넓히는 개정(새 승인) |

## Interview

- Q1: 대상이 셸 스크립트인 Python 테스트 두 모듈을 Rust로 옮기면서 `tools/repo_scans.json`에 스캔 항목을 더하는 이 SPEC을 승인하나요? → A: 승인(사용자 선택, 결정 로그 119행 — USER-DECISION 노트 13692의 digest가 이 head에서 같음).

## Result

승인은 위 Q1에 기록했어요. 두 슬라이스가 끝났어요.

- `ci_install_ripgrep` 슬라이스(head `e427fa1820`, base `18ba9af1b8`): Python 19개 메서드에 Rust 테스트 19개가 하나씩 대응하고 옮기지 않은 것은 없어요. 스캔 `ci-install-ripgrep`을 더했어요. 카드 체크 `result=PASS`(카드 노트 13674).
- 참고: 앞서 랜딩한 host 스크립트 판정 슬라이스(`18ba9af1b8`)도 스캔 `e2e-host-claude-verdict`를 SPEC 없이 더했어요. 이 SPEC의 승인이 그 랜딩을 소급해 덮지는 않아요.
- `local_check` 슬라이스(head `d9ea6b31d4c3033d6d86e972436030ab6d891c4e`, base `719d5e38a00676f380b621c431acf419183bbb3b`, 현재 통합 팁 위로 다시 자른 브랜치): Python 52개 메서드 가운데 47개에 Rust 테스트가 하나씩 대응해요(REQ-1, AC-1). 대응 없는 5개는 python 슬롯 전용 동작이고, SPEC-20261210-drop-python-check-step이 `tools/local_check.sh`에서 python 슬롯을 지워서 옮길 대상이 없어졌어요: `xdg_cache_home_names_the_default_folder`(XDG 기본 폴더), `empty_settings_mean_the_defaults`(빈 설정의 기본값), `an_empty_xdg_cache_home_falls_back_to_home`(빈 XDG의 HOME 대체), `the_folder_setting_alone_works_without_home`(HOME 없이 폴더만 주기), `the_python_slot_name_is_the_heavy_name_with_a_suffix`(슬롯 이름의 `-py` 접미사). 나머지 python 슬롯 테스트 5개는 cargo 단계 슬롯 테스트(슬롯 사용 단계, 한도·이름 설정, HOME 없음, 거절의 종료 코드, 슬롯 명령 없음)로 바뀌었어요. `tests/repo_local_check.rs`가 가짜 cargo·rustfmt·rustc 도구를 PATH에 올려 `tools/local_check.sh`의 단계 목록, 짧은 줄, 긴 줄 검증을 그대로 pin하고, 마무리 실행은 테스트가 만든 프로세스 그룹만 신호해요(REQ-5). 스캔 `local-check-ported-to-rust`(always, 규칙 tests/repo_local_check.rs·tools/local_check.sh, 범위 tools/local_check.sh·Cargo.toml·src/ops)를 더하고, 지운 모듈의 면제 줄과 이력 줄을 같은 슬라이스에서 뺐어요(REQ-2, REQ-3, AC-2·AC-3). `tools/*.sh`와 `.github/workflows/**`은 그대로예요(REQ-4, AC-4). `cargo nextest run --offline --locked --test repo_local_check` 47/47을 이 Mac에서 통과했어요; 카드 체크는 head `d9ea6b31d4c3`에서 7단계 모두 exit 0로 result=PASS였고 `repo_scans_table`은 그 ledger 단계에 들어 있어요. Linux·Windows 증거는 첫 릴리스 실행이에요.
