---
id: SPEC-20261210-rust-check-guard
title: "check-guard를 Python에서 Rust moai 서브커맨드로"
status: approved
approval: {by: user, at: 2026-12-10, basis: "USER-DECISION C-922 — 리더가 위임 결정 131(결정 로그 159행)과 사용자 결정 157로 승인, moai spec show의 digest를 직접 읽어 확인", digest: "sha256:e1bf4b8b7512909cbedac26f25ba90ebed8c82b1df54d43e2c0dd58c695eb7f4"}
revision: 1
created: 2026-12-10
parent: null
---

# check-guard를 Python에서 Rust moai 서브커맨드로

## Intent

남은 Python을 Rust로 옮기는 사용자 결정(2026-12-10)의 한 조각: `tools/check_guard.py`(247줄, SPEC-20261119-check-guard)를 `moai check-guard` 서브커맨드로 옮기고 Python 파일과 그 테스트(`tests/check_guard_test.py`, 24개 메서드)를 지운다. 게이트의 계약(같은 인자·같은 종료 코드·같은 fail-safe)은 그대로고, 측정은 Rust 테스트와 CI만 한다.

## Docs

CI 관리자: check-guard 잡이 더 이상 `python3`를 쓰지 않는다. 워크플로는 audit-gate.yml의 선례(SPEC 머리 주석이 인용하는 그 잡)대로 base 체크아웃에서 `cargo build --locked --bin moai`로 빌드한 `./target/debug/moai check-guard`를 부른다 — 보호 규칙의 코드도 목록과 함께 base 커밋에서 온다(PR이 자기 사본을 실행·열람하지 못하는 원칙 유지). PR 작성자에게 보이는 것(JSON 판정·Markdown 요약·`declare audit-tier: 2` 요구·레이블)은 모두 그대로다.

## Non-goals

- 보호 목록의 내용 변경은 하지 않는다. 다만 파일 이전에 맞춰 목록의 한 항목을 바꾼다(`tools/check_guard.py` 제거, `src/check_guard.rs` 추가 — tests/protected_paths_one_list.rs가 요구하는 gate::TIER2_PREFIXES 정합 포함).
- ruleset·필수 검사 이름 변경은 하지 않는다(SPEC-20261119 D3의 별도 사용자 결정).
- `gh` 호출 방식(레이블 생성·부착)은 그대로 — 자식 프로세스로 `gh`를 부르는 것만 옮긴다.

## Requirements

- REQ-1: When a pull request is judged, the `moai check-guard` subcommand shall accept the same options as tools/check_guard.py (`--list`, `--files`, `--body` required; `--summary`, `--pr`, `--repo`, `--label` optional) and emit the same JSON verdict shape on stdout and the same Markdown summary file. · failure: none — emitting the verdict cannot itself fail.
- REQ-2: When the judgment finishes, the command shall exit 0 on pass, 1 on fail or fail-safe, and 2 on a usage error with the usage line on stdout. · failure: none — the exit code is the outcome itself.
- REQ-3 (REQ-1): IF the protected list is missing or not a JSON object of non-empty strings, the file list is empty or unreadable or carries a control character, or the body is unreadable, THEN the command shall fail safe — nothing on stdout, the reason in the summary, exit 1 — and never pass.
- REQ-4: When the check-guard workflow job judges a pull request, it shall replace the `python3 tools/check_guard.py` call line with `./target/debug/moai check-guard` built from the checked-out base commit (`cargo build --locked --bin moai`, the audit-gate.yml precedent), keeping the same arguments. · failure: none — the call line cannot itself fail.
- REQ-5: Every deleted Python test method shall keep an assertion of the same behavior in a Rust test named after it (`tests/check_guard_cli.rs`), with no test deleted, skipped or weakened. · failure: none — a missing assertion is caught by the acceptance count, not by a failure path.
- REQ-6: When a pull request changes a protected path and its body does not declare exactly `audit-tier: 2` (the `gate::parse_body_tier` grammar), the command shall fail with the same `declare audit-tier: 2` reason the Python guard used. · failure: none — refusing is the outcome.
- REQ-7: When a label call fails, the command shall record it without flipping the verdict. · failure: none — recording cannot fail.

## Acceptance

- AC-1 (REQ-1): 같은 옵션·JSON·요약 계약이 Rust 명령에서 동작한다 · verify: `cargo test --locked --offline --test check_guard_cli`
- AC-2 (REQ-2): 종료 코드 계약(0·1·2)이 같다 · verify: `cargo test --locked --offline --test check_guard_cli`
- AC-3 (REQ-3): fail-safe 네 갈래(목록·경로·제어문자·본문)가 절대 통과하지 않는다 · verify: `cargo test --locked --offline --test check_guard_cli`
- AC-4 (REQ-4): 워크플로가 base 커밋 빌드의 `./target/debug/moai check-guard`를 부른다 · verify: `manual: .github/workflows/check-guard.yml의 diff가 cargo build --locked --bin moai와 ./target/debug/moai check-guard 호출을 보이고 python3 tools/check_guard.py가 없다`
- AC-5 (REQ-5): 24개 Python 메서드의 동작이 이름을 옮긴 Rust 테스트로 전부 통과한다 · verify: `cargo test --locked --offline --test check_guard_cli`
- AC-6 (REQ-6): 보호 경로 변경 + 선언 없음·하위 선언은 같은 이유로 거절된다 · verify: `cargo test --locked --offline --test check_guard_cli`
- AC-7 (REQ-7): 레이블 실패가 판정을 뒤집지 않는다 · verify: `cargo test --locked --offline --test check_guard_cli`
- AC-8: Python 파일 둘은 지워지고 보호 목록 항목이 새 모듈로 바뀐다 · verify: `manual: tools/check_guard.py와 tests/check_guard_test.py가 없고 tools/protected_checks.json에 src/check_guard.rs가 있으며 tools/check_guard.py 항목은 없다`

## Scope

- write: `src/check_guard.rs`(신설), CLI 연결 `src/main.rs`(공유 파일이면 `card line-lease`), `.github/workflows/check-guard.yml`, `tools/protected_checks.json`, `src/gate.rs`(TIER2_PREFIXES 정합), `tests/check_guard_cli.rs`(신설), `tools/check_guard.py`(삭제), `tests/check_guard_test.py`(삭제), `.moai/specs/SPEC-20261210-rust-check-guard/`, `skills/moai/references/audit.md`(tier 2 목록 정합), `skills/moai/references/source-manifest.json`(공유 파일 — `card line-lease`로 씀), `src/help.rs`(공유 파일 — `card line-lease`로 씀)
- read-only: `tools/ci_scope.py`(fail-safe 선례), `.github/workflows/audit-gate.yml`(빌드 선례), `src/gate.rs`의 parse_body_tier
- forbidden: `tools/protected_checks.json`의 보호 내용 변경, ruleset·필수 검사 이름, 테스트 skip·게이트 완화, Python 실행

## Plan

1. SPEC 커밋(이 파일) → 승인 요청(digest) → 승인 대기. 승인 전 구현 커밋 없음.
2. `src/check_guard.rs`: 인자 파싱(clap), 목록·경로·본문 적재와 fail-safe, entry_matches, declared_tier, 판정, 레이블(gh 자식 프로세스, 테스트용 seam), 요약 작성 — Python의 함수 대 함수 이식.
3. CLI 연결(line-lease)과 워크플로 호출 줄 교체(base 빌드 포함), `tools/protected_checks.json` 항목 교체 + `src/gate.rs` 정합.
4. `tests/check_guard_cli.rs`: 24개 메서드를 이름을 옮겨 이식(gh seam 교체).
5. Python 파일 둘 삭제. `cargo fmt --all` → `moai check affected` 맨 채로 → SPEC Result → `card submit --keep-open 4`(기준 4: 다음 CI 실측).

## Risks

- base 빌드가 잡 시간을 늘린다(audit-gate.yml이 같은 빌드를 rust-cache restore-only로 이미 감당한다 — 같은 캐시 키를 공유한다).
- 종료 코드·JSON 모양이 하나라도 달라지면 required 검사 전환이 깨질 수 있다: 24개 이식 테스트가 계약을 못박고, AC-2의 manual 확인이 워크플로 diff를 잡는다.
- `gh`가 없는 환경(로컬 테스트)에서 레이블 호출은 seam으로 갈아 끼운다 — 네트워크 없음.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 워크플로는 설치본이 아니라 base 체크아웃의 `cargo build --locked --bin moai` 산물을 쓴다 | 워크플로 머리 주석의 원칙(PR이 자기 사본을 실행하지 못함)과 audit-gate.yml 선례 | 설치본 호출로 되돌리면 원칙이 깨진다 — SPEC 폐기 |
| D-2 | 보호 목록 항목 교체(.py → src/check_guard.rs)와 gate::TIER2_PREFIXES 정합 | tests/protected_paths_one_list.rs의 요구, 게이트 완화 없음 | 항목을 되돌리면 Python 시절로 |
| D-3 | Python 파일·테스트 삭제는 승인된 SPEC 안에서만 | 사용자 결정(남은 Python을 Rust로), 카드 p0·tier 2 | 파일을 git에서 복원 |

## Interview

- Q1: 이 이식을 승인할 것인가 — 같은 인자·JSON·요약·종료 코드 계약, base 커밋 빌드 호출(audit-gate.yml 선례), 24개 테스트 이식, 보호 목록 항목 교체(.py → src/check_guard.rs)? → A: 승인. 위임 결정 131과 사용자 결정 157("옮긴 뒤 배포")으로 리더가 기록했어요(USER-DECISION C-922 노트, 결정 로그 159행; digest sha256:e1bf4b8b…를 리더가 직접 읽어 확인).
- Q2: 워크플로가 설치본이 아니라 base 커밋 빌드를 쓰는 이유는? → A: 워크플로 머리 주석의 원칙 — PR이 자기 사본의 규칙을 실행·열람하지 못하게 하기 위함이고, audit-gate.yml이 같은 방식을 이미 쓴다(SPEC Docs·D-1).

## Result

2026-12-10, 이 워크트리(`.claude/worktrees/c922-rust-check-guard`, 브랜치 `spec/rust-check-guard-20261210`, head 56712c1f9f39bb58d80af76f62de43bb551177d4)에서 측정했어요. tools/check_guard.py(247줄)를 `moai check-guard` 서브커맨드로 옮겼어요 — src/check_guard.rs(신설, 378줄), src/main.rs CLI 연결, tests/check_guard_cli.rs(신설, 495줄). Python 파일 둘을 지웠어요(tools/check_guard.py 247줄, tests/check_guard_test.py 325줄; 24개 테스트 메서드는 이름을 옮긴 Rust 테스트로 전부 이식했고 skip·#[ignore]는 없어요). .github/workflows/check-guard.yml은 `python3 tools/check_guard.py` 호출을 base 커밋 빌드(`cargo build --locked --bin moai`)의 `./target/debug/moai check-guard`로 교체했어요(audit-gate.yml 선례, D-1). tools/protected_checks.json 항목을 tools/check_guard.py에서 src/check_guard.rs로 교체했고, src/gate.rs의 FLOOR_CLASSES에 ("src/check_guard", FloorClass::Gates)를 추가했어요(보호 목록과 TIER2_PREFIXES 정합, D-2).

측정한 검증(명령과 결과 그대로):

1. `cargo test --locked --offline --test check_guard_cli` → `test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s`, exit 0 (heavy slot)
2. `cargo test --locked --offline --test card github_workflow_rules` → `test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 2003 filtered out`, exit 0 (워크플로 핀 갱신 후)
3. `cargo test --locked --offline --test workflow_ci_steps gate_the_checker` → `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out`, exit 0 (보호 목록 핀 갱신 후)
4. `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0 (heavy slot)
5. `git diff --check` → 출력 없음

- AC-1: met — 같은 옵션·JSON 판정·Markdown 요약 계약이 위 1번 실행에서 통과해요
- AC-2: met — 종료 코드 계약(0·1·2)이 위 1번 실행에서 통과해요
- AC-3: met — fail-safe 네 갈래(목록·경로·제어문자·본문)가 절대 통과하지 않는다는 위 1번 실행에서 통과해요
- AC-4: met — 워크플로가 "Build moai from the base commit" 스텝의 `cargo build --locked --bin moai`로 빌드한 `./target/debug/moai check-guard`를 같은 인자로 부르고 `python3 tools/check_guard.py` 호출은 없어요(이 워크트리 head에서 워크플로 파일을 읽어 확인); 워크플로 핀 갱신 후 위 2번, 보호 목록 핀 갱신 후 위 3번도 통과했어요
- AC-5: met — 24 passed(위 1번); tests/check_guard_cli.rs에 skip·#[ignore] 없음
- AC-6: met — 보호 경로 변경 + 선언 없음·하위 선언의 거절이 위 1번 실행에서 통과해요
- AC-7: met — 레이블 실패가 판정을 뒤집지 않는다는 위 1번 실행에서 통과해요
- AC-8: met — tools/check_guard.py와 tests/check_guard_test.py가 없고 tools/protected_checks.json에 src/check_guard.rs가 있으며 tools/check_guard.py 항목은 없어요(이 워크트리에서 직접 확인)

남은 것(열어 둠): 카드 기준 4 — 다음 릴리스 실행과 PR의 check-guard 잡이 새 명령으로 통과하는 것은 CI 실측이 필요해서 이 카드에서 열어 둬요(READY receipt와 릴리스 CI에서 잼).

범위 밖으로 남는 낡은 참조(이 카드가 고치지 않음 — 후속 정리 카드 대상): SPEC Scope 밖인 tools/review_checklist.json의 checker-changes 트리거와 tools/repo_scans.json의 reads-workflow-ci-steps 스캔 scope에 남은 `tools/check_guard.py` prefix(삭제된 파일을 가리킴 — 어떤 파일도 더는 맞지 않음), src/gate.rs FLOOR_CLASSES의 ("tools/check_guard.py", Gates) 항목(삭제된 파일 — SPEC D-2가 요구하지 않아 유지).

두 번째 묶음(head 3287339292에서 측정, 2026-12-10): 카드 전체 검사(check affected --card)가 이식 뒤 남은 핀 여덟 개를 짚었고 모두 이 카드 범위 안에서 고쳤어요 — `check-guard`를 연산 맵(`check.guard`)과 도움말 표·예시에 넣고 about 줄을 규칙(60자 이하)에 맞췄어요(src/main.rs, src/help.rs는 공유 파일이라 `card line-lease`로 썼어요); usage 테스트가 바이너리를 임시 HOME으로 돌리게 했어요(tests/check_guard_cli.rs); 텍스트 인용 스캔의 DEV_WORDS에서 "check-guard"를 뺐어요 — 배포되는 서브커맨드의 이름은 개발 스크립트 이름이 아니라는 audit-gate 선례를 따른 결정이고, 이에 따라 앞서 임시로 넣었던 PENDING 두 행은 되돌렸어요(tests/cli_text_citations.rs); 스킬의 audit 계약 tier 2 목록에 `src/check_guard`를 넣고 핀되지 않은 산문 한 문장을 줄여 8,192바이트 예산을 지켰어요(skills/moai/references/audit.md), `moai skill-manifest write`로 source-manifest.json의 sha256을 다시 계산했어요. 예시 파서가 공백으로만 나누는 것에 맞춰 예시에서 따옴표 값을 뺐어요(help_rules::every_example_parses). 검증: `cargo nextest run --locked --offline --bin moai --test cli_text_citations --test next_flow_skill_scan --test source_manifest_facts -E 'test(help_rules) | test(every_subcommand_word_maps_to_one_operation) | binary(=cli_text_citations) | binary(=next_flow_skill_scan) | binary(=source_manifest_facts)'` → `Summary [   7.982s] 109 tests run: 109 passed, 57 skipped`, exit 0; `moai skill-manifest write` → PASS, changed [references/audit.md].

승인 경위: 승인 digest는 리더가 직접 읽었어요(카드 노트 14120, 2026-12-10 06:59 KST, sha256:e1bf4b8b…) — 승인 전 구현 커밋은 없어요(첫 구현 커밋 07:24:21 KST).
