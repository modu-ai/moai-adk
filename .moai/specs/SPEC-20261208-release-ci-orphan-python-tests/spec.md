---
id: SPEC-20261208-release-ci-orphan-python-tests
title: "릴리스 CI의 unittest 단계를 막는 Python 테스트 129개를 정리해요: 가리키던 파일과 바이너리 이름이 사라진 것들"
status: approved
revision: 1
created: 2026-12-08
branch: spec/release-ci-orphan-python-tests-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 13570과 결정 로그 85(2026-12-08 09:4x KST): 사용자가 리더 채팅의 선택 질문에서 ① Rust로 옮긴 뒤 삭제를 골랐어요(Q1 선택지 ①, Q2 옮긴 뒤 지우기). 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 head 7d17859e99a9ed3f4837ca4abd9de424937af378의 spec.md로 `moai spec show`를 돌려 노트와 결정 로그 줄에 맞춰 다시 읽어 옮겨 적었어요.", digest: "sha256:c4bc34c0ae0bc9b81aed3d3c4acd1de6b44397b0de53dd880760af0aad6bb253"}
---

# 릴리스 CI의 unittest 단계를 막는 Python 테스트 129개를 정리해요: 가리키던 파일과 바이너리 이름이 사라진 것들

## Intent

릴리스 `release/v4.2651.0`의 실행 47909905681에서 리눅스 `check`의 `tools/local_check.sh` unittest 단계가 `Ran 387 tests in 71.212s`, `FAILED (failures=411, errors=3, skipped=8)`로 끝나서 집계 `ci`가 실패했어요(리더가 받아 둔 로그 `target/leader/release-linux.log`를 2026-12-08에 이 세션이 다시 읽었어요). 이것이 릴리스를 막는 두 번째 원인이에요. 이 SPEC은 그 단계를 다시 초록으로 만드는 방법 네 가지를 비교하고, 기본값으로 하나를 제안해요. 게이트가 도는 방식을 바꾸는 일이라 승인은 사용자가 해요.

로그의 `FAIL:`/`ERROR:` 항목을 모듈별로 센 값이에요(하위 케이스를 따로 세므로 387 메서드보다 커요). 합이 411과 3으로 정확히 맞아요.

| 모듈 | 항목 | 메서드(모듈 전체) | 원인(로그에서 읽은 것) |
| --- | --- | --- | --- |
| `check_pr_reaudit_test` | 210 FAIL | 48 | `tests/self_audit_run.py`가 `target/debug/moai-cli`를 찾는데 바이너리 이름은 `moai`예요(SPEC-20261129-retire-moai-cli-name). 단계가 바이너리를 만들지도 않아요 |
| `check_pr_zero_selected_test` | 153 FAIL | 32 | 같은 원인 |
| `check_pr_self_audit_test` | 40 FAIL | 38 | 같은 원인 |
| `smoke_harness_test` | 7 FAIL | 30 | 5개는 같은 `moai-cli not built` 원인이고, 2개(`VerifyStepTest`)는 `skills/moai/workflows/run.md`에서 사라진 문장을 찾아요 |
| `support_matrix_test` | 1 FAIL | 5 | `docs/support-matrix.md`를 읽는데 `docs/`는 공개 트리에 없어요(SPEC-20261202-internal-docs-private) |
| `local_check_test` | 2 ERROR | 54 | `.github/workflows/ci.yml`을 읽는데 SPEC-20261207-release-ci-v4가 지웠어요 |
| `ci_install_ripgrep_test` | 1 ERROR | 20 | 같은 `ci.yml` |

나머지 모듈 14개(통과, 160 메서드)는 이 단계에서 그대로 초록이에요.

## Docs

이 저장소를 고치는 사람이 읽는 변화예요. 사용자 문서와 README는 바뀌지 않아요.

- 선택지 ①(기본값)이면 `tools/local_check.sh`의 unittest 단계는 그대로 남고, 남은 Python 테스트 258개가 계속 돌아요. `CONTRIBUTING.md`의 `python3 -m unittest discover` 줄도 그대로예요.
- 한 줄 예: 새 클론에서 `tools/local_check.sh`의 unittest 단계를 돌리면 `OK`로 끝나요(지금은 `FAILED (failures=411, errors=3)`).

## Non-goals

- 남은 Python 테스트 258개를 Rust로 옮기거나 지우는 일은 "체크와 도구에서 Python 걷어내기" 카드의 다른 슬라이스예요. 이 SPEC은 지금 실패하는 129개만 다뤄요.
- `.github/workflows/**`는 바꾸지 않아요(보호 목록, tier 2). 선택지 ②에서도 워크플로우는 그대로이고 `tools/local_check.sh`만 바뀌어요.
- 릴리스를 다시 푸시하는 일은 사람 몫이에요(새 `release/v{head}.{yearweek}.{n}`). 이 SPEC은 푸시하지 않아요.
- `candidate-target.yml`의 `Install PyYAML (tests/github_assets_test.py)` 단계는 이 SPEC 밖이에요. 그 테스트 파일이 트리에 없다는 것만 관찰로 남겨요(`docs/later.md`에 한 줄).
- `tools/check_support_matrix.py`와 그 나머지 4개 테스트는 지우지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `tools/local_check.sh` runs its `unittest` step in a clean checkout of the release tip, the step shall end with `OK` and exit 0 on Linux, macOS and Windows. · failure: none — a failing Python test is the step's own failure and nothing is undone.
- REQ-2: No Python test module shall name a binary path, a workflow file, a document or a sentence that the tree no longer has.
- REQ-3: Before the three `tests/check_pr_*_test.py` modules and `tests/self_audit_run.py` are deleted, each blocked-reason line they assert for `moai pr-self-audit-check` shall be asserted by a Rust test through the real command.
- REQ-4: The `unittest` step shall stay in `tools/local_check.sh` and keep running every remaining module.
- REQ-5: The module `tests/check_guard_test.py` shall keep covering `tools/check_guard.py`, the script that `check-guard.yml` runs on every pull request to `v4`.
- REQ-6: The SPEC Result shall list every deleted or rewritten test with the thing that no longer exists.
- REQ-7: The checks of this SPEC shall be taken in a fresh worktree where no untracked file exists, because a local untracked copy of `ci.yml` hid two of the failures.

## Acceptance

- AC-1 (REQ-1, REQ-2): in a fresh `git worktree add --detach` of the head, `moai check affected --card <base>..<head>` ends `result=PASS` with `test=0` and its unittest step reads `OK`; for the release tip the Linux `check` job of a new release run shows the same (`not_run` until a person pushes it) · verify: `moai check affected --card <base>..<head>`
- AC-2 (REQ-3): a table test in `tests/self_audit_cli.rs` runs the real `pr-self-audit-check` over one body per blocked-reason line the three modules assert and compares exit code and first stdout line; a mutant that removes one rule makes it fail · verify: `cargo nextest run --offline --locked --test self_audit_cli`
- AC-3 (REQ-2, REQ-6): after the change the 129 methods are gone or rewritten and the Result lists each with its missing target; the module counts read 258 methods in 21 modules · verify: `grep -c "def test_" tests/*_test.py`
- AC-4 (REQ-4): `tests/local_check_test.py` still pins the step list including `unittest`, and its other 52 methods pass · verify: `moai check affected --card <base>..<head>`
- AC-5 (REQ-5): `tests/check_guard_test.py` runs in the step and passes (24 methods) · verify: `moai check affected --card <base>..<head>`
- AC-6 (REQ-7): the READY receipt names the fresh worktree and that `git status --short` there showed nothing before the run · verify: `moai card show`

## Scope

- delete: `tests/check_pr_reaudit_test.py`, `tests/check_pr_zero_selected_test.py`, `tests/check_pr_self_audit_test.py`, `tests/self_audit_run.py` (after REQ-3 holds)
- write: `tests/self_audit_cli.rs` (the table test; a new `tests/self_audit_rules.rs` if the file would grow past review size)
- write: `tests/smoke_harness_test.py` (7 methods), `tests/support_matrix_test.py` (1), `tests/local_check_test.py` (2), `tests/ci_install_ripgrep_test.py` (1)
- write: `.moai/specs/SPEC-20261208-release-ci-orphan-python-tests/**`
- read-only: `tools/local_check.sh`, `src/self_audit.rs`, `tools/check_guard.py`, `.github/workflows/**`
- forbidden: `.github/workflows/**` and `tools/local_check.sh` under the default; remote settings and any push; the release branch

## Plan

1. (읽었어요, 2026-12-08) 사실: 팁(b4787508726306b44c3f35e89e2d3f1b6fbff37c)에서 `tools/check_pr_*.py`는 없어요(커밋 66e2eb4c3f가 지웠어요). 그러나 세 모듈의 대상은 그 도구가 아니라 Rust 명령 `moai pr-self-audit-check`이고(`src/self_audit.rs`, `tests/self_audit_run.py`의 주석), 모듈은 118 메서드로 그 명령의 규칙을 경우별로 확인해요. 이 명령을 겨냥한 Rust 테스트는 `src/self_audit.rs`의 단위 테스트 3개와 `tests/self_audit_cli.rs`의 5개예요(`#[test]` 수를 센 값이고, 게이트 테스트가 이 명령을 부르는 줄은 세지 않았어요). 그래서 이 모듈들은 "고아"가 아니라 대체 없이 지우면 규칙 단위 확인이 사라지는 테스트예요.
2. 첫 슬라이스: 세 모듈이 단언하는 "막힘 이유" 줄 목록을 만들어 SPEC Result에 적고(읽기만), `tests/self_audit_cli.rs`에 표 테스트를 세워요(REQ-3). 명령이 이미 있어서 처음부터 초록이므로, 규칙 한 줄을 뺀 뮤턴트가 실패하는 것으로 빨강을 보여요(`guard-mutant` 줄).
3. 둘째 슬라이스: 세 모듈과 `tests/self_audit_run.py`를 지우고 실패하는 11개 메서드를 지우거나 고쳐요(smoke 7, support_matrix 1, local_check 2, ci_install_ripgrep 1). 지운 테스트마다 사라진 대상을 Result에 한 줄씩 적어요(REQ-6). 테스트 삭제는 `test_weakening`(`src/test_weakening.rs`)이 `test_deleted`로 심사자에게 올리는 변경이라, 이 SPEC의 승인과 Result 목록이 그 근거예요.
4. 새 워크트리(`git worktree add --detach … <head>`)에서 `cargo fmt --all` 뒤 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요(REQ-7).
5. 랜딩 뒤 리더가 사람에게 새 릴리스 브랜치 푸시를 넘겨요. 그 실행의 리눅스 `check` unittest 단계가 `OK`인지가 마지막 증거예요(AC-1의 `not_run` 부분).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 선택지 ①로 한다(기본값, Q1 답 대기) | 실패 원인이 모두 "대상이 사라짐"이고 게이트 도구 테스트를 끄지 않아요 | 지운 테스트를 `git revert`로 되살리는 개정 |
| D-2 | `check_pr_*` 규칙 경우는 Rust로 옮긴 뒤 지운다(기본값, Q2 답 대기) | 세 모듈 118 메서드가 이 명령 규칙의 경우별 확인이고 Rust 쪽 전용 테스트는 8개예요 | 옮기지 않고 지우는 개정 |
| D-3 | `smoke_harness_test`의 실패 7개는 지운다(기본값, Q3 답 대기) | 가리키던 바이너리 이름과 문장이 사라졌고 `install`·`update` 영역은 릴리스 `Smoke` 단계가 돌려요 | 바이너리 이름을 고쳐 살리고 문장을 되살리는 개정 |
| D-4 | 체크는 빈 워크트리에서 받는다 | 추적되지 않는 로컬 사본이 실패 셋을 가렸어요 | 없음(확인 방법일 뿐) |

### Options

사용자가 아침에 고르는 선택지예요. "지우는 검사"는 이 선택으로 CI와 로컬에서 더는 돌지 않는 검사, "남는 검사"는 계속 도는 검사예요. 메서드 수는 `grep -c "def test_"`로 읽은 값이에요.

| 선택 | 지우는 검사 | 남는 검사 | 릴리스 | 위험 |
| --- | --- | --- | --- | --- |
| ① 정리(기본값 제안): 실패하는 모듈과 메서드만 정리해요. 세 `check_pr_*` 모듈은 규칙 경우를 Rust로 옮긴 뒤 지워요 | 129 메서드: `check_pr_*` 3개 모듈 118 + smoke 7 + support_matrix 1 + local_check 2 + ci_install_ripgrep 1. 앞의 118은 Rust 표 테스트로 대체돼요 | 258 메서드, 21개 모듈: `check_guard` 24, `mutate_*` 88, `atlas_*` 19, `local_check` 52, `smoke` 23, `ci_install_ripgrep` 19 등 | 첫 슬라이스(Rust 이전)를 먼저 하면 그 뒤 슬라이스가 랜딩된 다음에 풀려요 | 이전된 경우가 원래 118 메서드보다 적게 옮겨지면 규칙 확인이 줄어요(AC-2와 Result 목록이 막아요). smoke 5개(`AreasTest`)는 실제 바이너리로 하네스의 영역을 도는 확인이에요. 릴리스 `Smoke` 단계(`candidate-target.yml`)는 `install`과 `update`만 돌아서, `launcher`와 `project` 영역을 실제 바이너리로 도는 곳이 없어져요(Q3, Risks) |
| ② `local_check.sh`에서 unittest 단계를 빼요(CLAUDE.md "Tests are Rust only") | 단계 전체: 387 메서드가 CI와 로컬 체크에서 안 돌아요. 그중 `check_guard_test`의 24 메서드는 `check-guard.yml`이 매 PR마다 돌리는 `tools/check_guard.py`의 유일한 테스트예요. `local_check_test`가 단계 목록을 못박고 있어 그 테스트도 고쳐야 해요 | Rust 테스트(nextest, doctest, clippy, fmt)만 | 가장 빨리 풀려요 | 테스트 파일은 트리에 남지만 아무도 돌리지 않는 죽은 글이 돼요. 게이트 도구 테스트가 빠지므로 "게이트는 약하게 하지 않아요" 원칙과 부딪혀요. 이 선택은 REQ-4, REQ-5를 버리는 개정이 필요해요 |
| ③ 릴리스를 미뤄요 | 없어요 | 387 메서드 전부(411+3 실패 그대로) | 풀리지 않아요. 같은 이유로 다음 릴리스 푸시도 실패해요 | 막힘이 남아 있어요. 그 사이 수리 슬라이스(① 또는 ④)를 하면 같은 일이에요 |
| ④ 고쳐서 살려요(요청 목록 밖, 비교용): `self_audit_run.py`가 `target/debug/moai`를 보게 하고 단계 앞에 바이너리를 만들며, 사라진 문장과 파일을 읽는 11 메서드는 `release.yml`과 지금의 `run.md`에 맞게 다시 써요 | 없어요 | 387 메서드 전부 | 바이너리 빌드와 다시 쓰기가 끝나면 풀려요 | unittest 단계가 빌드를 하게 되어(빌드 없는 파이썬 슬롯 설계와 어긋나요) 느려지고 Python이 더 오래 남아요. "Tests are Rust only"에 거슬러요 |

## Risks

- 이 변경은 테스트를 지워요. `test_weakening`이 지운 테스트마다 심사자에게 올리므로 풀 리뷰를 전제하고, SPEC Result에 지운 테스트와 사라진 대상을 모두 적어요. 안전장치는 `git revert` 한 번이에요.
- 선택지 ①의 첫 슬라이스가 118 메서드의 규칙 경우를 모두 옮기지 못하면 그 명령의 확인이 줄어요. 옮기는 기준은 "세 모듈이 단언하는 막힘 이유 줄마다 Rust 테스트가 있다"이고, 목록은 첫 슬라이스의 읽기 결과예요.
- 선택지 ①은 `tools/smoke/run.sh`의 `launcher`와 `project` 영역을 실제 바이너리로 도는 유일한 확인(`smoke_harness_test`의 `AreasTest` 3개)을 없애요. 릴리스 `Smoke` 단계는 `install`과 `update`만 돌아요(`candidate-target.yml`을 읽었어요). 이 빈틈은 Q3와 Result에 적어요.
- `local_check_test`와 `ci_install_ripgrep_test`의 3개 실패는 `ci.yml`의 로컬 사본(기본 체크아웃에 추적되지 않는 파일)이 있으면 로컬에서는 통과해요. 그래서 이 SPEC의 체크는 빈 워크트리에서 받아요(REQ-7). `docs/support-matrix.md`도 같은 모양이에요(로컬에는 있고 공개 트리에는 없어요).
- 이 SPEC의 숫자는 로그에서 `FAIL:`와 `ERROR:` 줄을 센 값이에요. 리더가 보낸 메시지의 `check_pr_reaudit_test 182`는 로그와 맞지 않았고(182를 쓰면 합이 411이 안 돼요) 로그의 210으로 적었어요. 원인을 이 세션이 확인하지는 못했어요(unverified).
- 리눅스 로그만 읽었어요. macOS와 Windows의 같은 단계가 같은 모듈에서 실패하는지는 이 세션이 보지 못했어요(`not_run`). 원인이 파일과 이름의 부재라서 같을 가능성이 높지만 첫 새 릴리스 실행이 증거예요.
- `tools/local_check.sh`는 보호 목록에 없지만 CI와 로컬이 함께 쓰는 체크 세트라서, 선택지 ②는 `.github/workflows/**`를 건드리지 않더라도 게이트 변경으로 다뤄요(리더 지시).

## Interview

- Q1: 네 선택지 중 무엇으로 하나요? → A: (사용자 선택 대기) 기본값은 ①이에요. 막힌 원인이 "가리키던 대상이 사라진 것"이어서 그 테스트만 정리하면 되고, 지우는 118 메서드는 Rust로 대체하며, 게이트 도구 `check_guard.py`의 테스트와 나머지 모듈은 그대로 돌아요.
- Q2: `check_pr_*` 세 모듈의 규칙 경우를 Rust로 옮기고 나서 지우나요, 옮기지 않고 지우나요? → A: (사용자 선택 대기) 기본값은 옮긴 뒤 지우기예요. 옮기지 않으면 `pr-self-audit-check`의 규칙 확인이 8개(Rust 테스트 3 + 5)로 줄어요.
- Q3: `smoke_harness_test`의 실패 7개를 어떻게 하나요? 5개(`AreasTest`)는 실제 바이너리 이름만 낡았고, 2개(`VerifyStepTest`)는 `run.md`에서 사라진 문장을 찾아요. → A: (사용자 선택 대기) 기본값은 7개 모두 지우기예요. 문장이 `run.md`에서 사라진 것은 이미 정해진 변경이고, `install`과 `update` 영역은 릴리스 `Smoke` 단계가 돌려요. `launcher`와 `project` 영역의 실제 바이너리 확인이 없어지는 것은 `docs/later.md`에 한 줄로 남기고(그 단계에 두 영역을 더하는 것은 `.github/workflows/**`라서 tier 2 카드가 따로 해요), 사용자가 원하면 5개를 지우지 않고 바이너리 이름을 `moai`로 고쳐 살리는 것(선택지 ④의 일부)으로 바꿔요.

## Result

선택지 ①(Rust로 옮긴 뒤 삭제, 결정 로그 85)로 구현했어요. 작성은 agent-lazarus, 헤드는 READY 노트에 적어요.

### 옮긴 것(REQ-3, AC-2)

`tests/self_audit_rules.rs`(새 파일, 114개 테스트)가 `pr-self-audit-check`를 실제 명령으로 돌려 종료 코드와 첫 출력 줄의 토큰을 비교해요. 테스트 이름은 Python 메서드 이름을 그대로 써서 한 줄씩 대응해요. 명령의 지금 규칙에서 첫 실행에 모두 통과했어요. 최종 파일의 실행은 `target/c843/rules-green3.log`: 119 passed = 이 파일 114 + `self_audit_cli` 5.

| Python 모듈(메서드 수) | Rust 모듈 | 옮긴 수 | 옮기지 않은 것 |
| --- | --- | --- | --- |
| `check_pr_self_audit_test` (38) | `self_audit::` | 34 | 4(아래) |
| `check_pr_zero_selected_test` (32) | `zero_selected::` | 32 | 0 |
| `check_pr_reaudit_test` (48) | `reaudit::` | 48 | 0 |

옮기지 않은 4개는 문서 문장을 읽는 메서드예요(`check_pr_self_audit_test`의 `CheckRunRulesSingleSourceTest`, `NoAuthorCiLineTest`). 규칙 경우가 아니라서 REQ-3 밖이에요.
- `test_verify_holds_the_rules_once`: `skills/moai/workflows/run.md`에 "Check-run rules" 절이 없어요(`grep -cF`로 0).
- `test_other_places_reference_without_restating`: `audit.md`, `sync.md`에 "Check-run rules"가 없어요(0).
- `test_rules_say_the_auditor_cites_ci`: `run.md`와 `audit.md`의 문장이 없어요(0). 이 메서드가 읽던 `.github/pull_request_template.md`의 문장("저자는 `## Self-Audit` 절에 `ci:` 줄을 적지 않아도 된다")은 지금도 있어요.
- `test_no_merge_rule_waits_for_an_author_line`: `sync.md`의 문장이 없어요(0).

`test_pr_form_and_checker_use_the_same_ci_format`은 규칙 절반(채운 `ci:` 줄은 통과, 자리표시자는 차단)만 옮겼어요. 템플릿 파일을 읽던 절반(템플릿에 `ci: ci run=<run id> head=<40-hex head SHA>`가 있다는 확인)과 위 `test_rules_say_the_auditor_cites_ci`의 템플릿 문장은 이 SPEC에서 고정하지 않아요. 저장소 파일을 읽는 테스트는 `tools/repo_scans.json` 항목이 있어야 하는데(`test_tables`가 `read`와 `include_str!` 둘 다 거절했어요), 그 파일은 공유 파일이라 이 SPEC의 쓰기 범위 밖이에요.

가드 뮤턴트(`src/self_audit.rs`의 규칙 한 줄을 바꾸고 `cargo nextest run --test self_audit_rules`, 실행마다 원래대로 되돌렸어요, 스크립트 `target/c843/mutants.sh`):

| 뮤턴트 | 실패한 테스트 수 | 종료 코드 |
| --- | --- | --- |
| `0 passed` 검사 끔(`if false && …`) | 6 | 100 |
| 필터 대상 한도 `n > 1` → `n > 2` | 24 | 100 |
| `## 독립 review` 정확히 하나 → 하나 이상 비어 있지 않음 | 2 | 100 |
| 수리 확인 범위 줄 정확히 하나 → 비어 있지 않음 | 2 | 100 |

### 지운 것(REQ-6)

| 파일 | 지운 메서드 | 사라진 대상 |
| --- | --- | --- |
| `tests/check_pr_reaudit_test.py`, `check_pr_zero_selected_test.py`, `check_pr_self_audit_test.py`, `self_audit_run.py` | 모듈 3개 전체(118, 위 표) | 바이너리 `target/debug/moai-cli`(이름이 `moai`로 바뀌었고 이 단계는 바이너리를 만들지 않아요). 규칙 경우는 위 표대로 Rust로 옮겼어요 |
| `smoke_harness_test.py` | `AreasTest` 5(`test_install`, `test_update`, `test_project`, `test_launcher`, `test_all_runs_every_area_in_order`) | 같은 바이너리 `target/debug/moai-cli` |
| `smoke_harness_test.py` | `VerifyStepTest` 2(`test_every_sentence_is_in_verify_md`, `test_the_areas_named_are_the_areas_the_harness_accepts`) | `run.md`에서 사라진 문장 |
| `support_matrix_test.py` | `test_real_documents_have_no_secret_shapes` 1 | `docs/support-matrix.md` 등 `docs/`는 공개 트리에 없어요(SPEC-20261202-internal-docs-private) |
| `local_check_test.py` | `test_ci_uses_the_in_place_mode_exactly_once`, `test_ci_check_job_runs_the_script_instead_of_inline_steps` 2 | `.github/workflows/ci.yml`(SPEC-20261207-release-ci-v4가 지웠어요) |
| `ci_install_ripgrep_test.py` | `test_workflow_macos_brew_path_is_still_executable` 1 | 같은 `ci.yml` |

합계 118 + 11 = 129. 함께 지운 죽은 코드: `smoke_harness_test.py`의 `STEPS`, `built_binary`, `VERIFY_FILE`, `local_check_test.py`의 `CI`, `INLINE_CHECK_COMMANDS`, `ci_install_ripgrep_test.py`의 `import yaml`. `grep -c "def test_" tests/*_test.py` 합이 258개 메서드, 21개 모듈이에요(AC-3).

### 남기는 것

- `tests/check_guard_test.py`(24)는 그대로예요(REQ-5). 리더가 제안한 "통과하는 것도 옮긴 뒤 지우기"는 SPEC REQ-5와 맞지 않아서 따르지 않았어요. 이 모듈은 `check-guard.yml`이 매 PR마다 돌리는 `tools/check_guard.py`의 유일한 테스트예요.
- `tools/local_check.sh`와 `.github/workflows/**`는 건드리지 않았어요.

### 수용 기준 상태

`moai check affected`는 Python 모듈을 하나도 고르지 않아요(`src/check_affected.rs`의 스캔 목록 읽기 주석: "a `unittest` check names no target: no Python module is selected"). 그래서 이 명령을 verify로 적은 AC-1, AC-4, AC-5의 Python 부분은 이 명령으로 증명할 수 없고, 레인은 Python을 돌리지 않아요(프로젝트 규칙).

| AC | 상태 | 근거 |
| --- | --- | --- |
| AC-1 | `check affected --card`는 PASS(READY 노트), unittest 단계 `OK`는 `not_run` | 새 릴리스 실행의 Linux `check` 잡이 증거예요 |
| AC-2 | 충족 | `cargo nextest run --offline --locked --test self_audit_cli` 5 passed. 표 테스트는 Scope가 허용한 `tests/self_audit_rules.rs`에 있고 114 passed, 뮤턴트 4개가 실패해요 |
| AC-3 | 충족 | `grep -c "def test_" tests/*_test.py` 합 258개 메서드, 21개 모듈 |
| AC-4 | `not_run` | `local_check_test.py`는 두 메서드와 안 쓰는 상수만 지웠어요. 남은 52개는 돌리지 않았어요 |
| AC-5 | `not_run` | `check_guard_test.py`는 손대지 않았어요(24개). 돌리지 않았어요 |
| AC-6 | 충족 | 체크는 `.claude/worktrees/c843-orphan-python-spec`에서 받았고 실행 전 `git status --short`가 비었어요. 무시된 항목은 `.claude/`, `CLAUDE.local.md`, `target/`뿐이고 `ci.yml` 사본과 `docs/`는 없어요 |

고친 Python 파일 4개(`smoke_harness_test.py`, `support_matrix_test.py`, `local_check_test.py`, `ci_install_ripgrep_test.py`)는 실행하지 않았어요. 편집 뒤 Pyright 정적 진단에는 정의되지 않은 이름이나 문법 오류가 없고, 원래 있던 Optional 경고만 남았어요. 정적 진단은 실행 증거가 아니에요.

### 알려진 빈틈

- `smoke` 영역 중 `launcher`와 `project`를 실제 바이너리로 도는 확인이 없어졌어요. 릴리스 `Smoke` 단계(`candidate-target.yml`)는 `install`과 `update`만 돌아요. 그 단계에 두 영역을 더하는 일은 `.github/workflows/**`라서 따로 tier 2 카드가 해요(`docs/later.md`에 한 줄, 리더 몫).
- 지운 `ci.yml` 읽기 테스트 3개가 지키던 것(체크 잡이 `tools/local_check.sh`를 인플레이스 모드로 한 번 부르는 모양, macOS brew 경로)을 지금의 `candidate-target.yml`에 맞게 다시 쓰지는 않았어요. 바뀌는 범위가 승인된 SPEC 밖이에요.
- PR 템플릿 문장 두 개(위)를 고정하던 확인이 없어졌어요. 템플릿 파일은 있고 문장도 지금 맞아요. 다시 고정하려면 `tools/repo_scans.json`에 항목을 더하는 카드가 따로 해요(공유 파일, `card line-lease`).
- 리눅스 `check`의 `unittest` 단계가 `OK`인지는 새 릴리스 실행이 증거예요(AC-1의 `not_run` 부분, 사람이 푸시해야 해요).
