---
id: SPEC-20261210-drop-python-check-step
title: "검사 세트에서 Python unittest 단계와 python 슬롯을 걷어내기"
status: approved
revision: 1
created: 2026-12-10
branch: spec/drop-python-check-step-20261210
approval: {by: user, at: 2026-12-10, basis: "리더의 USER-DECISION 노트 14121(결정 로그 160행): 사용자 위임 결정 131과 사용자 결정 157('옮긴 뒤 배포')에 따라 리더가 이 head의 SPEC을 승인했어요. 승인 digest는 리더가 워크트리 c924-drop-python-step의 head 0dbddb4c54768228e071e75bfc32c006deff61a0 spec.md로 `moai spec show`를 돌려 읽은 값이고, 작성 레인이 같은 head에서 같은 값을 다시 읽어 이 블록으로 옮겨 적었어요.", digest: "sha256:7fb712d872bd219a1a23aad2a9d50bbf5a11e122d5681ac6a207c0cbd0418e17"}
---

# 검사 세트에서 Python unittest 단계와 python 슬롯을 걷어내기

## Intent

남은 Python을 Rust로 옮기는 이관(카드 C-843 local_check, C-920 mutate, C-921 atlas, C-922 check_guard, C-923 smoke — 사용자 결정 2026-12-10)이 끝나면 이 저장소의 검사 세트에 Python이 남지 않아요. 이 SPEC은 그 뒤의 마지막 조각으로, 검사 도구에서 Python 전용 부분을 걷어내요: `tools/local_check.sh`의 unittest 단계와 python 슬롯, `.github/workflows/candidate-target.yml`의 setup-python과 PyYAML 설치 단계, 그리고 그것들을 고정하던 Rust 테스트. 나머지 검사 단계(Rust 테스트·doctest·clippy·fmt·ledger·smoke)는 그대로고 어떤 게이트도 완화되지 않아요.

전제: 구현 시점에 `tests/*.py`가 0개여요 — 이관 카드들이 먼저 랜딩됐다는 것의 확인을 구현의 첫 단계로 검사해요(REQ-6).

### Sources

- `tools/local_check.sh`(이 워크트리, 2026-12-10에 `grep`으로 직접 읽음):
  - 471행: unittest 단계 본체 — `step python unittest bash -c "... python3 -m unittest discover -v -s tests -p '*_test.py' ..."`(timeout 3000 경계 포함).
  - 163~170행: python 슬롯 설정 — `py_slot_max="${MOAI_PYTHON_SLOT_MAX:-2}"`, `py_slot_dir="${MOAI_PYTHON_SLOT_DIR:-}"`와 `XDG_CACHE_HOME`/`HOME` 폴백(`$HOME/.cache/moai-cli/python-slots`).
  - 390~405행: `step` 함수의 python 무게 갈래(`step python|heavy|light` 주석, python 가중치가 슬롯 폴더 없이 지나가면 경고를 출력하는 줄 포함).
  - 11행·14행·70행: 문서 주석 — 검사 도구의 전제("3.12 + PyYAML, ripgrep, the Rust toolchain"), 검사 단계 목록(test, doctest; rest: fetch, clippy, fmt, fmt-ops, unittest), unittest·python 슬롯 변수의 설명.
- `.github/workflows/candidate-target.yml`: 109~111행의 `actions/setup-python` 단계(`python-version: "3.12"`), 112~113행의 `Install PyYAML (tests/github_assets_test.py)` 단계(`python -m pip install "PyYAML==6.0.2"`). 이 워크플로 파일에는 unittest 단계가 따로 없어요 — unittest는 `local_check.sh`의 검사 단계예요.
- 그것들을 고정하거나 참조하는 Rust 테스트(`grep -rn "MOAI_PYTHON_SLOT\|unittest" tests/*.rs`의 결과): `tests/workflow_ci_steps.rs`(121행, local_check 단계 검사), `tests/bundle_verify_cli.rs`(41·569~590·860·970·1003·1047·1550행, unittest 단계 명령과 not_run·실패 분류), `tests/bundle_body_cli.rs`(359행, not_run 목록), `tests/repo_scans_table.rs`(417·430·1810행, 검사 명령이 cargo test 또는 unittest인지 판정), `tests/check_affected_cli.rs`(236행, check affected 명령에 python·unittest이 없음을 검사), `tests/boundary_repro.rs`(627~775행, unittest 출력 분류), `tests/next_flow_skill_scan.rs`(2460행)·`tests/run_sync_text.rs`(448행, 스킬 텍스트 검사), `tests/repo_claude_md.rs`(478행, 문서 문장), `tests/test_weakening.rs`(155행, Python 테스트 파일 예시).
- **미확인**: 구현 PLAN에서 `workflow_e2e.rs`와 그 밖의 테스트·문서(`docs-site/`, 스킬 텍스트)에 옛 단계 언급이 더 있는지 `grep`으로 다시 훑어요 — REQ-5의 대상 목록이 그 결과로 넓어질 수 있어요. 리더 디스패치(2026-12-10 06:48 KST)의 단계 순서(이관 카드 랜딩 후 구현, 새 base 안내)는 그대로 따라요.

## Docs

- 사용자가 은닉하지 않는 텍스트 중 이 SPEC이 고치는 것: `tools/local_check.sh`의 헤더·전제 주석과 검사 단계 주석(Python 전용 부분이 빠진 목록으로), `tests/repo_claude_md.rs`가 고정하는 문서 문장(unittest discover 언급). docs-site의 검사 안내에 Python 단계가 남아 있는지는 구현 PLAN의 grep에서 확인해요.

## Non-goals

- 이관 그 자체: Python 테스트 파일(`tests/*.py`)을 Rust로 옮기는 일은 이관 카드들의 몫이고, 이 SPEC은 그것들이 먼저 랜딩된 뒤에 시작해요.
- 게이트 완화: 남은 검사 단계(Rust 테스트·doctest·clippy·fmt·ledger·smoke)와 그 경계(타임아웃, heavy 슬롯, 차단 규칙)는 그대로예요. 제거는 unittest 단계·python 슬롯·setup-python 단계에 한정돼요.
- 테스트 skip: 어떤 테스트도 건너뛰지 않아요 — Python 단계를 고정하던 단언은 REQ-5에 따라 갱신되거나 사라지고, 나머지는 유지돼요.
- `boundary_repro.rs`의 실패 분류 자체(`classify`)는 unittest 단계의 출력 분류로 살아 있다면 REQ-5에서 판단해요 — 다른 호출자가 없어지면 그 테스트도 단계와 함께 정리되고, 남아야 한다면 유지돼요.
- 브랜치 팁 머지와 배포: 이 SPEC의 구현은 리더가 안내하는 새 base 위에서 진행해요.

## Requirements

- REQ-1: IF `tools/local_check.sh`에서 검사 단계가 정의되면 THEN the unittest step (`python3 -m unittest discover …`) shall be removed with every step that runs `python3` or discovers `*_test.py`.
- REQ-2: IF `tools/local_check.sh` carries the python slot machinery, THEN `MOAI_PYTHON_SLOT_MAX`, `MOAI_PYTHON_SLOT_DIR`, the `py_slot_*` variables and the python-weight branch of the `step` function shall be removed together with the slot-folder fallback.
- REQ-3: IF `tools/local_check.sh` or `.github/workflows/candidate-target.yml` documents the check preconditions or steps, THEN the text shall be updated so it names no unittest step, no python slot and no PyYAML install.
- REQ-4: IF `.github/workflows/candidate-target.yml` runs, THEN it shall carry no `actions/setup-python` step and no `Install PyYAML` step, with the steps after them running unchanged.
- REQ-5: IF a Rust test of this repository locks the unittest step, the python slot, the PyYAML install or their texts (the files named in Sources), THEN the test shall be updated so no assertion names a removed step, no test keeps a skip or a relaxed gate, and the tests that lock the remaining steps keep passing.
- REQ-6: IF the implementation starts and `tests/*.py` is not empty, THEN the implementation shall stop there and report that the migration cards must land first.
- REQ-7: IF the check pipeline runs after this change, THEN the remaining steps (Rust test, doctest, clippy, fmt, ledger, smoke) shall run as they do today with no gate, timeout or blocking rule of those steps relaxed.

## Acceptance

- AC-1 (REQ-1…REQ-7): in a temporary project the check pipeline of `tools/local_check.sh` runs the remaining steps in the same order and with the same boundaries, no step runs `python3`, the unittest step and the python slot code are gone from the script and from `candidate-target.yml`, and the Rust tests that locked the removed parts no longer name them · verify: `cargo nextest run --locked --offline --no-fail-fast --test workflow_ci_steps --test bundle_verify_cli --test repo_scans_table --test check_affected_cli --test boundary_repro`
- AC-2 (REQ-1…REQ-7): the SPEC passes the spec check · verify: `moai spec check SPEC-20261210-drop-python-check-step`
- AC-3 (REQ-6): at implementation time the tree holds no `tests/*.py` · verify: `ls tests/*.py 2>/dev/null` (empty) recorded in the READY note

## Scope

- write: `.moai/specs/SPEC-20261210-drop-python-check-step/**`, `tools/local_check.sh`, `.github/workflows/candidate-target.yml`, `tests/*.rs`
- read-only: `tests/*.py`(구현 전제 확인), `docs-site/`, 스킬 텍스트, 이관 카드들의 SPEC과 결과
- forbidden: Python 테스트 파일의 남김·skip, 검사 게이트의 완화, 브랜치 팁 머지, 이 카드 범위 밖 파일

## Plan

1. (이 슬라이스) SPEC 초안을 커밋하고 approval digest를 리더에게 보내요 — 구현은 승인과 이관 카드 랜딩(C-843·C-920·C-921·C-922·C-923)이 모두 끝난 뒤에 시작해요.
2. PLAN에서 `workflow_e2e.rs`와 문서·스킬 텍스트의 옛 단계 언급을 grep으로 다시 훑고 REQ-5의 대상 목록을 확정해요.
3. REQ-6의 전제 검사부터 구현하고, 단계·슬롯·CI 제거와 테스트 갱신을 조각으로 진행해요.
4. `cargo fmt --all`, `moai check affected --card`, `card submit`으로 READY를 냅니다(리더가 안내하는 새 base).

## Risks

- 테스트 중 일부가 Python 테스트 파일의 존재를 전제로 형성된 것(migration 카드들이 만든 새 테스트)일 수 있어요 — 전제 REQ-6이 그 상태를 먼저 확인하고, REQ-5의 갱신은 전제 뒤에만 일어나요.
- unittest 출력 분류(`classify`)의 호출자 판단을 잘못하면 실패 분류 테스트를 불필요하게 지울 수 있어요 — REQ-5는 "다른 호출자가 없을 때만 정리"로 정해요.
- 검사 단계 목록에서 unittest를 빼먹는 대신 다른 단계를 건드리는 실수 — AC-1이 남은 단계의 순서·경계 동일성을 검사해요.

## Interview

- Q1: 이 SPEC의 승인 절차는? → A: (리더 디스패치, 2026-12-10 06:48 KST) 1단계로 초안 커밋, 2단계로 approval digest를 `LANE-BLOCKED kind=decision` 노트로 보내고 `LANE-DONE … BLOCKED`를 남긴 뒤, 리더가 digest를 직접 읽고 승인해요. 구현은 승인 통지와 이관 카드 랜딩 완료 통지가 모두 온 뒤예요.
- Q2: 게이트를 완화할 이유가 있을까요? → A: 없어요 — 사용자 결정(리더 디스패치 전달, 2026-12-10)이 "남은 Python을 Rust로 옮긴 뒤 배포"이고, 제거는 Python 전용 부분에 한정돼요. REQ-7이 남은 단계의 동일성을 고정해요.

## Decisions

- D-1: 제거 대상은 unittest 단계·python 슬롯 기계·setup-python/PyYAML 단계에 한정하고, 나머지 검사 단계와 게이트는 그대로 둬요.
- D-2: 구현의 첫 단계가 `tests/*.py` 0개를 확인하는 전제 검사로 시작해요 — 이관 카드 랜딩이 먼저임을 도구가 강제해요.
- D-3: unittest 출력 분류 같은 공용 로직은 호출자가 남아 있으면 유지하고, 호출자가 없어지면 그 테스트와 함께 정리해요.

## Result

(구현 뒤에 채워요.)
