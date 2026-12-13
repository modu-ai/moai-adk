---
id: SPEC-20261210-python-free-repo
title: "moai-adk 자체의 남은 Python을 걷어내기(라벨 동기화·벤치마크·isolation·프로필)"
status: approved
revision: 1
created: 2026-12-10
branch: spec/python-free-repo-20261210
approval: {by: user, at: 2026-12-10, basis: "리더의 USER-DECISION 노트 14133(결정 로그 165행): 사용자 지시('python 코드 모두 걷어내고 테스트는 rust 기반으로만 moai-adk 로컬 개발', 결정 로그 164행)에 따라 리더가 이 head의 SPEC을 승인했어요. 승인 digest는 리더가 워크트리 c926-python-free의 head 6ad3dedddbb09be153a393a1447d938260708bfb spec.md로 `moai spec show`를 돌려 읽은 값이고, 작성 레인이 같은 head에서 같은 값을 다시 읽어 이 블록으로 옮겨 적었어요.", digest: "sha256:9b74bfae7274c426dd3b5ff4cc0bc972f5831f4b3c58cfee21194d2b53c02644"}
---

# moai-adk 자체의 남은 Python을 걷어내기(라벨 동기화·벤치마크·isolation·프로필)

## Intent

이 저장소 자체의 로컬 개발과 CI에 남은 Python을 걷어내요(사용자 지시, 결정 로그 164행: "python 코드 모두 걷어내고 테스트는 rust 기반으로만 moai-adk 로컬 개발"). 이관 카드(C-843·C-920·C-921·C-922·C-923)와 C-924(검사 세트의 unittest 단계)가 걷어내는 것 밖에 남은 Python은 네 곳이에요: 라벨 동기화 워크플로의 히어독, 벤치마크 스크립트의 인라인 계산 세 곳, rc.1 isolation 검증 스크립트의 JSON 다섯 곳, 그리고 이 저장소 자신의 프로필에 남은 python 표기예요.

**구분**: 사용자 프로젝트를 위한 Python 지원은 대상이 아니에요 — moai가 사용자의 Python 프로젝트를 감지하고 단계를 돌리는 기능(`skills/moai/references/languages/python.md`, 템플릿 문서, `src`의 감지 코드)은 그대로 유지돼요. 이 SPEC이 거두는 것은 moai-adk 저장소 자체가 들고 있는 Python만이에요.

### Sources

- `.github/workflows/moai-label-sync.yml`(이 워크트리, 2026-12-10에 직접 읽음): 37~39행 `actions/setup-python`(`python-version: "3.12"`), 40~41행 `Install PyYAML`, 46~75행 plan job의 diff 단계 — `python - <<'PY'` 히어독이 `.github/moai/labels.yml`을 `yaml.safe_load`로 읽어 원격 라벨 JSON과 비교하고 `GITHUB_STEP_SUMMARY` 표와 `GITHUB_OUTPUT`의 `create` JSON을 만들어요. apply job(85~93행)은 이미 `jq`만 써요. 보호 규칙 테스트는 트리거·권한·이벤트만 고정해요 — `tests/card/github_workflow_rules.rs`의 `WORKFLOWS`·`ALLOWED_WRITES` 목록(30~48행 부근)과 `tests/card/release_ci_v4.rs` 485~509행의 `moai-label-sync.yml` 트리거 검사(`workflow_dispatch`만, pull_request 없음) — python 단계의 교체는 이 규칙들을 건드리지 않아요.
- `scripts/benchmark.sh`: `bench_op_time`(42~60행 부근, `python3 - <<'PYEOF'` — `perf_counter_ns`로 warmup+samples를 돌려 정렬 후 p50/p95/min/max 마크다운 표), `bench_op_rss`(69행 부근, `/usr/bin/time -l` 출력의 max RSS를 `re`로 파싱), `bench_loc`(126행 부근, `git ls-files -z`의 바이트·개행 합계).
- `tools/local-rc1-isolation.sh` 37~59행: `python3 -I -c 'import json,…'` 다섯 곳 — plan 응답 JSON에서 `result`를 뽑아 새 파일로 쓰고(`.result` 복사 ×4), `plan_digest`를 꺼내 `--plan-digest` 인자로 넘겨요(project·generation·agents·update 네 다리).
- `.moai/project.yaml`: 7행 `tools` 배열의 `"Python"`, 24~26행 `languages` 배열의 `"python"` — 이 저장소 자신의 표기예요. `agents-plan`의 관리 구절("tools: Rust, Python")은 이 `tools` 값에서 만들어지므로 값 제거가 함께 바꿔요.
- **미확인**: 구현 PLAN에서 `moai labels-plan`의 출력이 plan job의 diff 표와 `create` JSON을 그대로 줄 수 있는지 확인해요 — 줄 수 있다면 히어독 대체는 새 코드 없이 기존 명령 호출이 되고, 못 준다면 jq+shell로 labels.yml의 세 그룹을 파싱하는 방법을 같은 자리에서 정해요. `scripts/benchmark.sh`의 백분위는 정렬 뒤 인덱스로 jq가 계산해요.

## Docs

- 사용자가 은닉하지 않는 텍스트 중 이 SPEC이 고치는 것: 라벨 동기화 워크플로의 요약 표 생성 방식(출력 형식은 유지), `scripts/benchmark.sh`의 출력 표(형식 유지), `tools/local-rc1-isolation.sh`의 진행 출력(형식 유지). 스킬·문서에는 이 스크립트들의 Python 사용이 언급되지 않는지 구현 PLAN의 grep에서 확인해요.

## Non-goals

- 사용자 프로젝트를 위한 Python 지원: `skills/moai/references/languages/python.md`, 템플릿 문서, `src`의 Python 프로젝트 감지 코드, 사용자 프로젝트의 Python 검사 단계 — 전부 대상 밖이에요.
- 이관 카드들의 몫: `tests/*.py` 파일의 Rust 이관(C-843·C-920·C-921·C-922·C-923)과 검사 세트의 unittest 단계 제거(C-924).
- 테스트 skip·게이트 완화, 워크플로의 트리거·권한·이벤트 변경, 브랜치 팁 머지 — 전부 금지예요.
- `.moai/project.yaml`의 다른 값: `work_flow`, `lane_run`, `shared_files` 등은 그대로예요.

## Requirements

- REQ-1: IF `moai-label-sync.yml`의 plan job이 라벨 차이를 만들면 THEN the job shall do it without `actions/setup-python`, without `Install PyYAML` and without a `python` heredoc, keeping the step summary table and the `create` output exactly as the dry run produces them today, with the apply job staying as it is.
- REQ-2: IF `scripts/benchmark.sh` times an operation, samples its RSS or sums bytes and lines, THEN it shall do it with `jq` and shell only, keeping each output table's format, with the script carrying no `python3` invocation.
- REQ-3: IF `tools/local-rc1-isolation.sh` extracts a plan's `result` or `plan_digest`, THEN it shall do it with `jq` alone (`jq '.result'`, `jq -r '.plan_digest'`), with no `python3` invocation and no new helper file.
- REQ-4: IF `.moai/project.yaml` describes this repository, THEN its `tools` and `languages` shall carry no `Python`/`python` entry, with every other value unchanged and the generated managed section following the new `tools` value.
- REQ-5: IF a Rust test or a text of this repository locks the parts this SPEC removes (the label-sync heredoc, the benchmark python blocks, the isolation python calls), THEN the test shall be updated so no assertion names them, and the tests that lock the label-sync triggers, permissions and events keep passing unchanged.
- REQ-6: IF the check pipeline runs after this change, THEN `grep -rn "python" scripts tools .github/workflows/moai-label-sync.yml` shall find no runnable python invocation in this repository's own scripts and workflows, with the user-facing python support outside this scope untouched.

## Acceptance

- AC-1 (REQ-1, REQ-4): `moai-label-sync.yml` carries no setup-python, no PyYAML install and no python heredoc, keeps its triggers, permissions, events and the apply job unchanged, and the summary-table and `create` outputs are produced by the replacement · verify: `cargo nextest run --locked --offline --no-fail-fast --test github_workflow_rules --test release_ci_v4` and the tests card/github_workflow_rules.rs already locks
- AC-2 (REQ-2): `scripts/benchmark.sh` carries no `python3` and keeps its three output tables' format · verify: `grep -c "python3" scripts/benchmark.sh` (0) plus the plan-level run recorded in the Result
- AC-3 (REQ-3): `tools/local-rc1-isolation.sh` extracts result and plan_digest with `jq` only · verify: `grep -c "python3" tools/local-rc1-isolation.sh` (0) plus the plan-level run recorded in the Result
- AC-4 (REQ-4, REQ-6): `.moai/project.yaml` names no Python/python for this repository and the managed section follows · verify: `moai spec check` plus the repository grep recorded in the Result
- AC-5 (REQ-1…REQ-6): the SPEC passes the spec check · verify: `moai spec check SPEC-20261210-python-free-repo`

## Scope

- write: `.moai/specs/SPEC-20261210-python-free-repo/**`, `.github/workflows/moai-label-sync.yml`, `.github/workflows/candidate.yml`, `.github/workflows/candidate-os.yml`, `.github/workflows/land-gate.yml`, `.github/workflows/check-guard.yml`(Python 설치·호출 줄만), `.moai/project.yaml`(`detected.languages`의 python 한 줄만), `tests/card/github_workflow_rules.rs`(걷어낸 분기를 고정하던 규칙을 새 상태에 맞게), `scripts/benchmark.sh`, `tools/local-rc1-isolation.sh`, `.moai/project.yaml`, `tests/*.rs`(고정 테스트가 REQ-5로 갱신될 때만)
- read-only: `skills/moai/**`(사용자용 Python 지원의 확인), `tests/card/github_workflow_rules.rs`·`tests/card/release_ci_v4.rs`의 규칙(변경 금지 — REQ-5의 보존 대상), 이관 카드들의 SPEC
- forbidden: 테스트 skip·게이트 완화, 워크플로의 트리거·권한·이벤트 변경, 사용자 프로젝트용 Python 지원의 제거·수정, 브랜치 팁 머지

## Plan

1. (이 슬라이스) SPEC 초안을 커밋하고 approval digest를 리더에게 보내요 — 세 파일의 구현은 승인 뒤 바로 할 수 있어요.
2. 승인 뒤: PLAN에서 `moai labels-plan` 출력 확인으로 REQ-1의 대체 길을 확정하고 세 파일을 조각으로 구현해요(순서: isolation(가장 기계적) → benchmark → label-sync).
3. `.moai/project.yaml`의 python 표기 제거와 관리 구절 확인, REQ-5의 테스트 갱신은 이관 카드(C-843·C-920~C-924) 랜딩 뒤 새 base에서 마무리해요 — 그때 리더가 base를 알려요.
4. `cargo fmt --all`, `moai check affected --card`, `card submit`으로 READY를 냅니다.

## Risks

- `moai-label-sync.yml`의 히어독이 labels.yml의 세 그룹 구조를 정확히 파싱하고 있어서 대체가 표·`create` 출력의 형식을 어긋나게 할 수 있어요 — REQ-1이 형식 동일성을 고정하고, 구현 PLAN에서 실제 출력 비교로 확인해요.
- `scripts/benchmark.sh`의 백분위 계산을 jq로 옮길 때 경계(빈 rows, warmup 0)가 어긋날 수 있어요 — 기존 표의 실제 출력과 비교해요.
- isolation 스크립트의 `.result` 복사를 jq로 바꾸면 plan 응답의 빈 result 형태가 다를 수 있어요 — 스크립트의 `2>/dev/null` 폴백 동작을 유지해요.

## Interview

- Q1: 라벨 동기화의 히어독 대체 길은 무엇인가요? → A: (리더 디스패치 지시, 2026-12-10) 구현 PLAN에서 `moai labels-plan`의 출력이 plan job의 diff와 같은 것을 주는지 먼저 확인하고, 준다면 기존 명령 호출로 대체해요("새 코드 없이"), 못 준다면 jq+shell 파싱으로 같은 표를 만들어요.
- Q2: 게이트를 완화할 이유가 있을까요? → A: 없어요 — 테스트 skip·게이트 완화·워크플로 트리거·권한·이벤트 변경은 전부 금지예요(리더 디스패치, 결정 로그 164행).

## Decisions

- D-1: 라벨 동기화의 히어독은 `moai labels-plan`이 같은 출력을 주는지 확인한 뒤, 주면 그 호출로, 아니면 jq+shell로 대체해요 — 어느 쪽이든 요약 표와 `create` JSON의 형식은 지금과 같아요.
- D-2: benchmark의 세 python 블록은 jq+shell로 재작성해요 — 타이밍·RSS·LOC의 출력 형식 유지가 기준이에요.
- D-3: isolation의 `.result`·`plan_digest` 추출은 jq 단독으로 대체하고 새 도우미 파일을 만들지 않아요.
- D-4: 이 저장소 자신의 프로필에서 `Python`/`python` 표기만 걷어내고, 사용자 프로젝트용 Python 지원은 건드리지 않아요.

## Result

첫 슬라이스(세 파일)가 브랜치 `spec/python-free-repo-20261210`의 head `3562c8b2e4…`까지 구현됐어요(SPEC 리비전 1 승인, 노트 14133·결정 로그 165행). 둘째 슬라이스(REQ-4와 REQ-6, REQ-5의 일부)는 이관 카드(C-843·C-920~C-924) 랜딩 뒤 리더가 안내하는 새 base에서 진행 예정이에요.

- REQ-1(라벨 동기화, 커밋 `3562c8b2e4`): plan job의 diff 단계를 jq·sed·awk·grep으로 재작성했어요 — `actions/setup-python`·PyYAML 설치·`python - <<'PY'` 히어독 제거, 요약 표와 `create=` 출력 형식 유지, apply job과 트리거·권한·이벤트는 그대로(고정 테스트 파일 미변경). 로컬 검증(가상 원격 JSON 시딩): reused 25행(원본과 같은 순회 대상), added 12행(시딩 상태에서 present 2·differs 1·missing 10), `create=`가 10개 항목의 JSON 배열, 빈 경우 `create=[]` 형태 확인.
- REQ-2(benchmark, 커밋 `22d11bf0b6`): 세 `python3 - <<'PYEOF'` 블록을 bash·jq·awk로 재작성했어요. 타이밍은 bash `time` 키워드 + `TIMEFORMAT='%6R'`(마이크로초 정밀 — 이 머신의 bash에 EPOCHREALTIME이 없는 것을 첫 실측에서 발견), 백분위는 jq(nearest-rank — 첫 실측에서 slurp 플래그 누락을 발견), bytes/LOC는 `cat | wc`에 awk로 천 단위 콤마 유지. `bash scripts/benchmark.sh 4 1` 실측: 세 표 모두 원본 형식과 같은 출력.
- REQ-3(isolation, 커밋 `94e5d658dc`): `python3 -I -c` 여덟 곳을 jq로 교체 — `.result` 복사 네 곳(`jq '.result'`), `plan_digest` 네 곳(`jq -r '.plan_digest // empty'`, 키 없을 때 빈 값 유지). 스크립트의 `grep -c python3` = 0, `bash -n` 통과.
- REQ-4(프로필): 이관 카드 랜딩 뒤 팁 `1c6db3461d`의 `.moai/project.yaml`을 읽어 확인했어요. `tools`는 이미 Rust·TypeScript이고(docs-site용이라 그대로), 남은 python은 `detected.languages` 한 줄이라 그 줄만 뺐어요. 프로필의 다른 값은 바뀌지 않아요. `detected.lsp`의 `pyright`는 그대로 뒀고, 정리는 이 흐름이 끝난 뒤 따로 봐요(리더 결정). `tools` 줄은 팁과 같은 줄을 건드리면 합칠 때 충돌해서 이 브랜치에서는 만지지 않았어요.
- REQ-6(증거): 이 브랜치 head에서 `git ls-files '*.py'`는 0개이고, 추적되는 `*.sh`·`*.yml`·`*.yaml`·`*.ps1`·`Makefile`에서 python 인터프리터 호출과 `setup-python`·`pip install`을 찾는 `git grep`은 빈 출력이에요(`.moai/specs`·`docs-site`·`skills`·`templates`는 제외했어요).
- REQ-5: 첫 슬라이스 대상 테스트는 변경 불필요가 확인됐어요(고정 테스트 파일 미변경, label-sync의 트리거·권한·이벤트 규칙 보존). 나머지는 둘째 슬라이스에서.
- 워크플로 Python 흔적(팁 `9c1a50c72b`에서 읽음): `candidate.yml`·`candidate-os.yml`·`land-gate.yml`의 `actions/setup-python`과 `pip install PyYAML` 다섯 줄을 지웠고, `check-guard.yml`의 `tools/check_guard.py`를 부르던 대체 분기를 걷어 `moai check-guard` 명령만 심판으로 남겼어요(명령이 없는 base는 이전처럼 거절해요 — 릴리스 `moai-adk-v4.2650.0`과 팁 모두 `src/check_guard.rs`를 이미 가져서 그 분기는 죽은 길이에요). 검사 세트가 Python 단계를 더는 돌리지 않는 것은 `src/check_affected.rs`의 단위 테스트(`!s.program.contains("python")`)가 고정해요. 트리거·권한·이벤트는 그대로예요. `.github/workflows/*.yml`의 `PYTHONDONTWRITEBYTECODE` 환경 변수 줄은 호출이 아니라 남겼어요.

체크: `moai check affected --card 9c1a50c72b76..<head>`가 `result=PASS`예요(99개 타깃, 모든 단계 exit 0).

not_run: 실제 GitHub 러너에서의 label-sync 실행(CI)은 이 카드의 검증 밖이에요.
