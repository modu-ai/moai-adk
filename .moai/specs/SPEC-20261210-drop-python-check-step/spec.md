---
id: SPEC-20261210-drop-python-check-step
title: "검사 세트에서 Python unittest 단계와 python 슬롯을 걷어내기"
status: approved
revision: 3
created: 2026-12-10
branch: spec/drop-python-check-step-20261210
approval: {by: user, at: 2026-12-21, basis: "사용자 선택 2026-12-21 리더 채팅 AskUserQuestion: drop-python-check-step rev 3 '승인 (Recommended)' — REQ-8 세 러너 모두 제외 없는 전체 세트, AC-4 필터 export 0개와 초록 리허설 run", digest: "sha256:d60528a89d14d4ec12e145bae776cdfba15fd77116237b68a08072d0e530665b"}
---

# 검사 세트에서 Python unittest 단계와 python 슬롯을 걷어내기

## Intent

남은 Python(tools/의 도구 4개, tests/의 unittest 파일 13개)은 배포물에 0개인 로컬 개발 도구예요. 사용자 결정(결정 로그 192, 2026-12-10 16:21 KST): 이것들을 v4 뒤에 걷어내고, 지금은 검사 세트에서 python3를 돌리는 단계만 빼요. 결정 로그 194(2026-12-10, 193을 바로잡은 것): 제품 테스트(moai 바이너리의 Rust 테스트)는 세 OS(macOS·Windows·Linux) 모두에서 돌리고, 개발 도구 테스트(tools/의 도구·Python과 그 테스트)는 macOS에서 돌려요. v4는 세 OS 제품 테스트가 모두 녹색이 된 뒤 배포해요.

이 SPEC은 검사 도구에서 Python 전용 부분을 걷어내요: `tools/local_check.sh`의 unittest 단계와 python 슬롯, `.github/workflows/candidate-target.yml`의 setup-python과 PyYAML 설치 단계, 그리고 그것들을 고정하던 Rust 테스트. 나머지 검사 단계(Rust 테스트·doctest·clippy·fmt·ledger·smoke)는 그대로고 어떤 게이트도 완화되지 않아요. 남은 `tests/*.py` 파일 자체는 그대로 두고, unittest 단계가 빠지면 어디서도 돌지 않아요.

### Sources

- `tools/local_check.sh`(이 워크트리, 2026-12-10에 `grep`으로 직접 읽음):
  - 471행: unittest 단계 본체 — `step python unittest bash -c "... python3 -m unittest discover -v -s tests -p '*_test.py' ..."`(timeout 3000 경계 포함). 이 단계가 빠지면 `tests/*.py` 13개는 어디서도 돌지 않아요.
  - 163~170행: python 슬롯 설정 — `py_slot_max="${MOAI_PYTHON_SLOT_MAX:-2}"`, `py_slot_dir="${MOAI_PYTHON_SLOT_DIR:-}"`와 `XDG_CACHE_HOME`/`HOME` 폴백.
  - 390~405행: `step` 함수의 python 무게 갈래(`step python|heavy|light` 주석, python 가중치가 슬롯 폴더 없이 지나가면 경고를 출력하는 줄 포함).
  - 11행·14행·70행·82~83행: 문서 주석 — 전제("3.12 + PyYAML, ripgrep, the Rust toolchain"), 검사 단계 목록(test, doctest; rest: fetch, clippy, fmt, fmt-ops, unittest), python 슬롯 변수 설명.
  - 443행: test 단계 — `step heavy test bash -c 'RUST_MIN_STACK=8388608 cargo nextest run --offline --locked --no-fail-fast …'` (필터 없음 — 전체를 돌려요).
- `.github/workflows/candidate-target.yml`: 단일 job `check`(runs-on: `${{ inputs.runner }}`, release.yml의 세 곳(191·205·220행)이 workflow_call로 부름) — 109~111행 `actions/setup-python`(`python-version: "3.12"`), 112~113행 `Install PyYAML (tests/github_assets_test.py)`(이 테스트 파일은 현재 tests/에 없어요 — 설치 단계는 이미 대상이 사라진 유물), 237행 `LOCAL_CHECK_MODE=in-place … bash tools/local_check.sh || failed=1`.
- **python3를 직접 실행하는 Rust 테스트 타깃(결정 194의 제외 대상, 근거)**: `grep -nE 'Command::new\("python' tests/*.rs`의 전체 결과는 두 파일뿐이에요 —
  - `tests/atlas_three_arm.rs` 9·114·157행: `Command::new("python3")`로 `tools/atlas_three_arm.py`와 baseline을 실행해요.
  - `tests/search_atlas.rs` 151~154행: `Command::new("python3")`로 `tools/atlas_baseline.py --judge`를 실행해요.
  - 다른 테스트의 python 문자열은 모두 검사 대상이지 실행이 아니에요: 단계 이름 검사(`bundle_verify_cli.rs` 570·1047행, `repo_scans_table.rs` 417·1810행, `boundary_repro.rs` 627행, `workflow_ci_steps.rs` 136행), 경로 존재 검사(`gate_registry_tier.rs` 693행, `check_affected_cli.rs` 226행, `workflow_ci_steps.rs` 1112·1130행) 등.
- **Python 도구의 의존성(결정 194의 근거)**: `tools/atlas_baseline.py`·`tools/atlas_three_arm.py`·`tools/check_guard.py`·`tools/mutate.py`와 `tests/*_test.py` 13개의 import는 모두 표준 라이브러리예요 — `grep -nE '^import |^from ' tools/*.py tests/*_test.py`에서 yaml·PyYAML은 0건이에요. 그래서 runner가 기본으로 가진 python3로 개발 도구 테스트가 돌아요(macOS runner에는 python이 기본 설치돼 있고, 버전 고정이 풀리는 것은 Risks로 기록해요).
- **이 카드 범위 밖의 python 단계(기록용, 별도 카드의 몫)**: `grep -rln 'python' .github/workflows/`는 세 파일을 줘요 — `candidate-target.yml`(이 카드가 고침), `check-guard.yml` 81행(`python3 tools/check_guard.py`), `moai-label-sync.yml` 37~49행(setup-python + PyYAML + `python - <<'PY'` 인라인 스크립트). 이 둘은 이 카드가 손대지 않아요.
- 그것들을 고정하거나 참조하는 Rust 테스트(`grep -rn "MOAI_PYTHON_SLOT\|unittest" tests/*.rs`의 결과): `tests/workflow_ci_steps.rs`(121행, local_check 단계 검사), `tests/bundle_verify_cli.rs`(41·569~590·860·970·1003·1047·1550행, unittest 단계 명령과 not_run·실패 분류), `tests/bundle_body_cli.rs`(359행, not_run 목록), `tests/repo_scans_table.rs`(417·430·1810행, 검사 명령이 cargo test 또는 unittest인지 판정), `tests/check_affected_cli.rs`(236행, check affected 명령에 python·unittest가 없음을 검사), `tests/boundary_repro.rs`(627~775행, unittest 출력 분류), `tests/next_flow_skill_scan.rs`(2460행)·`tests/run_sync_text.rs`(448행, 스킬 텍스트 검사), `tests/repo_claude_md.rs`(478행, 문서 문장), `tests/test_weakening.rs`(155행, Python 테스트 파일 예시).
- **미확인**: 구현 PLAN에서 `workflow_e2e.rs`와 그 밖의 테스트·문서(`docs-site/`, 스킬 텍스트)에 옛 단계 언급이 더 있는지 `grep`으로 다시 훑어요 — REQ-5의 대상 목록이 그 결과로 넓어질 수 있어요.

## Docs

- 사용자가 은닉하지 않는 텍스트 중 이 SPEC이 고치는 것: `tools/local_check.sh`의 헤더·전제 주석과 검사 단계 주석(Python 전용 부분이 빠진 목록으로), `tests/repo_claude_md.rs`가 고정하는 문서 문장(unittest discover 언급). docs-site의 검사 안내에 Python 단계가 남아 있는지는 구현 PLAN의 grep에서 확인해요.

## Non-goals

- Python 파일 자체의 제거·이관: `tools/*.py`와 `tests/*.py`는 그대로 두어요 — 이관 카드들(C-843·C-920·C-921·C-922·C-923·C-926)이 v4 뒤에 Rust로 옮겨요. 이 SPEC은 어디서도 python을 돌리는 단계만 지우고, 파일은 남겨요.
- rev 3부터 CI 테스트 단계는 어떤 타깃도 제외하지 않아요(D-5). 제품 테스트·doctest·clippy는 세 OS 그대로 돌아요.
- 게이트 완화: 남은 검사 단계(Rust 테스트·doctest·clippy·fmt·ledger·smoke)와 그 경계(타임아웃, heavy 슬롯, 차단 규칙)는 그대로예요. 제거는 unittest 단계·python 슬롯·setup-python 단계·(CI의) 개발 도구 테스트 타깃에 한정돼요.
- 테스트 skip: 어떤 테스트도 건너뛰지 않아요 — Python 단계를 고정하던 단언은 REQ-5에 따라 갱신되거나 사라지고, 나머지는 유지돼요. rev 3부터 CI는 테스트 타깃을 제외하지 않아요(D-5).
- `check-guard.yml`과 `moai-label-sync.yml`의 python 단계: 이 카드의 범위 밖이에요 — Sources에 기록했고 별도 카드의 몫이에요.
- `boundary_repro.rs`의 실패 분류 자체(`classify`)는 unittest 단계의 출력 분류로 살아 있다면 REQ-5에서 판단해요 — 다른 호출자가 없어지면 그 테스트도 단계와 함께 정리되고, 남아야 한다면 유지돼요.
- 브랜치 팁 머지와 배포: 이 SPEC의 구현은 리더가 안내하는 새 base 위에서 진행해요.

## Requirements

- REQ-1: IF `tools/local_check.sh`에서 검사 단계가 정의되면 THEN the unittest step (`python3 -m unittest discover …`) shall be removed with every step that runs `python3` or discovers `*_test.py`.
- REQ-2: IF `tools/local_check.sh` carries the python slot machinery, THEN `MOAI_PYTHON_SLOT_MAX`, `MOAI_PYTHON_SLOT_DIR`, the `py_slot_*` variables and the python-weight branch of the `step` function shall be removed together with the slot-folder fallback.
- REQ-3: IF `tools/local_check.sh` or `.github/workflows/candidate-target.yml` documents the check preconditions or steps, THEN the text shall be updated so it names no unittest step, no python slot and no PyYAML install.
- REQ-4: IF `.github/workflows/candidate-target.yml` runs, THEN it shall carry no `actions/setup-python` step and no `Install PyYAML` step, with the steps after them running unchanged.
- REQ-5: IF a Rust test of this repository locks the unittest step, the python slot, the PyYAML install or their texts (the files named in Sources), THEN the test shall be updated so no assertion names a removed step, no test keeps a skip or a relaxed gate, and the tests that lock the remaining steps keep passing.
- REQ-6: IF the check set leaves `tests/*.py` behind, THEN no step of `tools/local_check.sh` and no CI job shall run them or any other `python3` command — the files stay in the tree until the migration cards remove them.
- REQ-7: IF the check pipeline runs after this change, THEN the remaining steps (Rust test, doctest, clippy, fmt, ledger, smoke) shall run as they do today with no gate, timeout or blocking rule of those steps relaxed.
- REQ-8: IF the CI check job runs on any of Linux, Windows or macOS (the runners of `candidate-target.yml`), THEN the test step shall run the same full test set with no target excluded, `atlas_three_arm` and `search_atlas` included, because both are Rust tests that spawn the moai binary and run no `python3`.
- REQ-9: IF the aggregate check `ci` is computed from the release workflow's jobs, THEN it shall be computed from the jobs that remain, so removing nothing from those jobs turns it red and no removed step leaves it waiting forever.

## Acceptance

- AC-1 (REQ-1…REQ-5, REQ-7): in a temporary project the check pipeline of `tools/local_check.sh` runs the remaining steps in the same order and with the same boundaries, no step runs `python3`, the unittest step and the python slot code are gone from the script and from `candidate-target.yml`, and the Rust tests that locked the removed parts no longer name them · verify: `cargo nextest run --locked --offline --no-fail-fast --test workflow_ci_steps --test bundle_verify_cli --test repo_scans_table --test check_affected_cli --test boundary_repro`
- AC-2 (REQ-1…REQ-9): the SPEC passes the spec check · verify: `moai spec check SPEC-20261210-drop-python-check-step`
- AC-3 (REQ-6): the tree keeps its `tests/*.py` files and no check step runs them · verify: `ls tests/*.py` non-empty and `grep -c "python3" tools/local_check.sh` names only the remaining non-python text, recorded in the READY note
- AC-4 (REQ-8, REQ-9): `candidate-target.yml` exports no `MOAI_LOCAL_CHECK_TEST_FILTER` on any runner, the test step of Linux, Windows and macOS runs `atlas_three_arm` and `search_atlas`, and the aggregate check `ci` still names the same set of remaining jobs · verify: `grep -c 'MOAI_LOCAL_CHECK_TEST_FILTER' .github/workflows/candidate-target.yml` prints 0, and the READY note quotes a green rehearsal run of the head

## Scope

- write: `.moai/specs/SPEC-20261210-drop-python-check-step/**`, `tools/local_check.sh`, `.github/workflows/candidate-target.yml`, `tests/*.rs`
- read-only: `tests/*.py`·`tools/*.py`(결정 192·194의 근거 확인), `docs-site/`, 스킬 텍스트, 이관 카드들의 SPEC과 결과, `.github/workflows/check-guard.yml`·`.github/workflows/moai-label-sync.yml`(기록만)
- forbidden: Python 테스트 파일의 남김·skip, 검사 게이트의 완화, 브랜치 팁 머지, 이 카드 범위 밖 파일

## Plan

1. (이 슬라이스) SPEC rev 2 초안을 커밋하고 approval digest를 리더에게 보내요 — 승인 뒤에 구현을 시작해요(이관 카드 랜딩은 더 이상 전제가 아니에요).
2. PLAN에서 `workflow_e2e.rs`와 문서·스킬 텍스트의 옛 단계 언급을 grep으로 다시 훑고 REQ-5의 대상 목록을 확정해요.
3. unittest 단계·python 슬롯·CI setup-python/PyYAML 제거와 테스트 갱신을 조각으로 진행해요. REQ-8(rev 3)에 따라 타깃 제외 필터는 두지 않아요.
4. `cargo fmt --all`, `moai check affected --card`, `card submit`으로 READY를 냅니다(리더가 안내하는 새 base).

## Risks

- GitHub runner의 기본 python 버전은 고정이 아니에요 — macOS CI의 개발 도구 테스트(`atlas_three_arm`·`search_atlas`)가 runner의 기본 python3로 돌아요. 도구가 표준 라이브러리만 쓰는 것(Sources)이 그 근거이고, 버전 고정이 필요해지면 별도 카드의 몫이에요.
- unittest 출력 분류(`classify`)의 호출자 판단을 잘못하면 실패 분류 테스트를 불필요하게 지울 수 있어요 — REQ-5는 "다른 호출자가 없을 때만 정리"로 정해요.
- 검사 단계 목록에서 unittest를 빼먹는 대신 다른 단계를 건드리는 실수 — AC-1이 남은 단계의 순서·경계 동일성을 검사해요.
- 필터를 지우면 Linux·Windows CI가 두 테스트를 도로 돌려요 — 두 테스트는 python3를 부르지 않지만 Windows에서 처음 도는 것이라, AC-4의 rehearsal run이 세 OS 초록인지로 확인해요.

## Interview

- Q1: 이 SPEC의 승인 절차는? → A: (리더 디스패치, 2026-12-10; 결정 192·194 반영) rev 2 초안 커밋 뒤 approval digest를 `LANE-BLOCKED kind=decision` 노트로 보내고 `LANE-DONE … BLOCKED`를 남기면, 리더가 digest를 직접 읽고 바로 승인해요. 구현은 승인 통지 뒤에 시작해요.
- Q2: 게이트를 완화할 이유가 있을까요? → A: 없어요 — 결정 192·194가 제품 테스트를 세 OS에서 유지하라고 정하고, 제거는 Python 전용 부분과 CI의 개발 도구 테스트 타깃에 한정돼요. REQ-7·REQ-8이 남은 단계의 동일성을 고정해요.
- Q3: rev 3에서 REQ-8의 제외 필터를 왜 걷나요? → A: (사용자 결정 2026-12-21 17:40) atlas_three_arm·search_atlas가 Rust로 옮겨져 python3를 더 이상 부르지 않아서, 두 테스트를 Linux·Windows CI에서 뺄 이유가 없어요. REQ-8·AC-4를 "필터 없음"으로 바꾸고 나머지 REQ는 그대로예요.

## Decisions

- D-1: 제거 대상은 unittest 단계·python 슬롯 기계·setup-python/PyYAML 단계에 한정하고, 나머지 검사 단계와 게이트는 그대로 둬요.
- D-2: `tests/*.py`는 이 SPEC이 지우지 않아요 — unittest 단계 제거로 어디서도 돌지 않게 되고, 파일의 제거·이관은 이관 카드들이(v4 뒤) 해요.
- D-3: unittest 출력 분류 같은 공용 로직은 호출자가 남아 있으면 유지하고, 호출자가 없어지면 그 테스트와 함께 정리해요.
- D-4 (rev 2, 대체됨 — D-5 참고): 개발 도구 테스트 타깃 제외(CI Linux·Windows)의 목록은 python3를 직접 실행하는 것만으로 정해요 — `Command::new("python3")`가 있는 유일한 두 타깃 `atlas_three_arm`·`search_atlas`.
- D-5 (rev 3, 사용자 결정 2026-12-21 17:40): 제외 필터를 두지 않아요. 두 타깃은 Rust로 옮겨져(SPEC-20261210-rust-atlas-tools) `moai` 바이너리를 띄울 뿐 `python3`를 부르지 않아요(`grep -nE 'Command::new\("python' tests/*.rs tests/common/*.rs`에 해당 호출 없음, 2026-12-21 읽음). 필터를 지우면 Linux·Windows CI의 테스트 범위가 넓어져요(게이트 완화 없음).

## Result

구현(agent-adam, 워크트리 c924-drop-python-step, 브랜치 spec/drop-python-check-step-20261210, base 0dbddb4c54768228e071e75bfc32c006deff61a0, READY head 47cb106fb20d732bda603bd820f81ebd4d30b3fb):

- SPEC rev 2 초안 커밋 `38fc2c4fd80f1b3067c6e6ef029eda371a4fc389`(결정 192·194 반영) — 승인 digest sha256:572cf5b8…, 리더 USER-DECISION 노트 14245(결정 로그 196행)로 승인되고 레인이 전사(`0b38402ad632917edb9e7876bf66d37919eecc53`).
- REQ-1·2: `tools/local_check.sh` 커밋 `f539cd28d304d9652a2eadc66a344b2ad62d6a8f` — unittest 단계(옛 471행)·python 슬롯 변수와 폴백(옛 162~172행)·`step`의 python 무게 갈래(옛 401~407행) 제거, `MOAI_PYTHON_SLOT_*` 설명 제거, 검사 단계 목록·전제 주석 갱신. `sh -n` 통과, `grep -c unittest` = 0, 남는 `python3` 언급은 REQ-8 필터 설명 주석 2곳뿐.
- REQ-3·4: `.github/workflows/candidate-target.yml` 커밋 `d20300b0fec5585f1e3bbdc5083d874268a410a4` — `actions/setup-python`(옛 109~111행)과 `Install PyYAML`(옛 112~113행) 제거, 뒤 단계 무변경. `Install PyYAML`이 고정하던 `tests/github_assets_test.py`는 이미 tests/에 없어요.
- REQ-8: local_check.sh의 test 단계가 `MOAI_LOCAL_CHECK_TEST_FILTER`를 nextest `-E`로 넘기고(비어 있으면 기존 명령 그대로), candidate-target.yml의 Check set 단계가 non-macOS runner(`RUNNER_LABEL`이 `macos*`로 시작하지 않을 때)에서 그 변수를 `'not (binary(atlas_three_arm) or binary(search_atlas))'`로 export해요. 제외 대상의 근거: `Command::new("python3")`로 python을 직접 실행하는 것은 tests/atlas_three_arm.rs(9·114·157행)와 tests/search_atlas.rs(151~154행)뿐 — 전체 tests/*.rs 정밀 grep으로 확인했어요. dry run 실측: 필터 있을 때 `cargo nextest run --offline --locked --no-fail-fast -E 'not (binary(atlas_three_arm) or binary(search_atlas))' 2>&1 | tee ci-test.log`, 없을 때 기존 명령 그대로.
- REQ-5: tests/workflow_ci_steps.rs 커밋 `3e845c4a0a66254edeb6c26d2ba60d1bea2e539e` — 워크플로 스코프 테스트를 "python은 설치뿐"에서 "어떤 스크립트도 python을 돌리지 않는다"(`scope_no_workflow_script_runs_python`)로 갱신. 갱신하지 않은 것과 근거: `bundle_verify_cli`·`bundle_body_cli`·`repo_scans_table`의 unittest 언급은 bundle verify 자신의 명령 목록과 repo_scans의 판정 로직 픽스처를 고정하는 것으로(local_check.sh의 단계도 아니고 CI job도 아님 — REQ-6의 범위 밖), `boundary_repro`의 unittest 출력 분류는 src/verify.rs의 classify 호출자가 남아 있어(D-3), `next_flow_skill_scan`·`run_sync_text`·`repo_claude_md`·`test_weakening`은 부정 검사·픽스처라 유지해요.
- REQ-5 수정 라운드: 첫 수신증이 test 단계에서 FAIL(exit 100) — `tests/card/github_workflow_rules.rs`가 옛 test 단계 줄(`step heavy test bash -c '…'`)과 unittest 단계를 고정했어요(Sources에 없던 REQ-5 대상 — check affected가 찾았어요). 커밋 `47cb106fb20d732bda603bd820f81ebd4d30b3fb`: `check_set_runs_nextest_and_doc_tests`를 새 이중따옴표 스크립트 줄로 갱신(고정은 필터 확장 앞에서 끊음), unittest 존재 규칙을 `check_set_runs_no_python_tests`(lacks `unittest discover` + 재도입 거부)로 교체, `text_rules()` 목록 갱신. 재실측: `cargo nextest run --offline --locked --no-fail-fast -E 'binary(=card) & test(/^github_workflow_rules::/)'` — `Summary 40 tests run: 40 passed, 2003 skipped`(1.890s).
- REQ-6: `ls tests/*.py` = 13개(트리에 남음), unittest 단계 제거로 어떤 검사 단계도 그것들을 돌리지 않아요.
- REQ-7: 남은 단계(fetch, test, doctest, clippy, fmt, fmt-ops, diff-check)의 명령·순서·경계 무변경 — 수신증의 단계별 exit가 확인해요.
- REQ-9: candidate-target.yml의 check 잡 자체는 유지(단계 제거만)이고 release.yml의 세 workflow_call(191·205·220행)도 무변경 — 집계 체크 ci는 남은 잡으로 그대로 계산돼요.
- 영향 모듈 사전 실측(heavy slot agent-adam-c924-pre 안): `cargo nextest run --offline --locked --no-fail-fast --test workflow_ci_steps --test self_check_script --test repo_scans_table --test check_affected_cli --test boundary_repro --test next_flow_skill_scan --test run_sync_text --test test_weakening --test bundle_verify_cli` — `Summary 305 tests run: 305 passed, 0 skipped`(54.665s).
- 범위 밖 기록의 정정: 리더가 노트 14245에서 확인 — 팁(NeXT ee7b432aae)에서는 check-guard.yml이 이미 `./target/debug/moai check-guard`를 쓰고(C-922 랜딩), moai-label-sync.yml에도 python 단계가 없어요. 이 워크트리 base가 옛 팁이라 보였던 것이고 별도 카드 불필요. 구현 파일은 리더 지시대로 팁 기준으로 읽어 동일 구조임을 확인했어요(`git show NeXT:tools/local_check.sh`, `git show NeXT:.github/workflows/candidate-target.yml`).
- 수신증(READY receipt, submit이 돌림): `check-affected base=0dbddb4c5476 head=47cb106fb20d targets=73 scans=listed:69 selection=card card_by=none card_deferred=audit-floor test-threads=5 diff_check=0 fmt=0 bash_n=0 ledger=0 clippy=0 windows_clippy=0 test=0 rerun_of=target/check-affected-3e845c4a0a66 scan_s=10s fast_s=349s slow_s=83s rerun_unrun=slow flaky=1 result=PASS`. 첫 수신증은 `target/check-affected-3e845c4a0a66`(result=FAIL, test exit 100 — 위 REQ-5 수정 라운드의 근거). flaky=1은 `heavy_slot_cli a_caller_waits_while_the_load_is_over_the_limit_and_runs_once_it_falls`의 재시도 통과(C-941이 고친 테스트의 관측이 이번 실행 환경에서 한 번 더 재시도를 썼어요 — skip이 아니고 nextest의 표준 재시도예요).
- 카드 기준 2의 문구는 rev 1 전제("tests/*.py가 0개예요 — 이관 카드들이 랜딩한 뒤")라 rev 2(결정 192)와 달라졌어요 — 리더가 기준 갱신의 몫이고, 이 READY에서 기준 2는 표시하지 않아요.

개정 3 (C-1159, agent-sarah, 2026-12-21 KST, 코드 head `5bb7b2760b38d948e68522153acc8ade10929334`, base `862a5ac57483c19fb4f942e3f93d7a463430cfe6`; 승인은 USER-DECISION 노트 15911):

- AC-1: met — `moai heavy-slot-acquire … cargo nextest run --locked --offline --no-fail-fast --test workflow_ci_steps --test bundle_verify_cli --test repo_scans_table --test check_affected_cli --test boundary_repro`가 154개 테스트 154 통과, 0 건너뜀으로 끝났어요(exit 0, `target/sarah/ac1.log`). `grep -ciE 'unittest|PYTHON_SLOT|setup-python|PyYAML'`는 `tools/local_check.sh`와 `candidate-target.yml` 모두 0이에요.
- AC-2: met — `moai spec check SPEC-20261210-drop-python-check-step`이 errors 0, warnings 1(카드 번호 observe 안내, 원래 있던 거예요)이에요.
- AC-3: not met as worded — 검증 문구는 `ls tests/*.py`가 비어 있지 않다고 하지만 지금은 추적되는 `*.py`가 0개예요(`git ls-files '*.py'`, C-843 노트 15891). REQ-6의 조건(검사 세트가 `tests/*.py`를 남기면 어떤 단계도 돌리지 않아요)은 파일이 없어 그대로 성립하고, `grep -c python3 tools/local_check.sh`는 0이에요. 문구의 "비어 있지 않음"은 이관 카드들이 끝난 지금 낡은 전제라서, 개정 4에서 고칠 몫으로 남겨요.
- AC-4: met — `grep -c MOAI_LOCAL_CHECK_TEST_FILTER .github/workflows/candidate-target.yml`이 0이에요(`git diff 862a5ac57483..5bb7b2760b38`이 export 블록을 지워요). `atlas_three_arm`·`search_atlas`에 `Command::new("python…")` 호출이 없어요(`grep -nE 'Command::new\("python' tests/*.rs tests/common/*.rs` 결과 없음). 같은 head의 카드 체크 `result=PASS`(`target/check-affected-5bb7b2760b38/summary.txt`)이고, 세 러너의 초록 rehearsal run 50738828959(head 5bb7b2760b38)가 필터 없는 전체 세트를 돌렸어요. READY 노트가 이 Result 커밋 뒤 head의 rehearsal 줄을 다시 인용해요.
