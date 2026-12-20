---
id: SPEC-20261217-check-tool-rules
title: "검사 선택·도구 정리 묶음"
status: draft
revision: 1
created: 2026-12-17
approval: {by: user, at: 2026-12-16, basis: "승인, 기본안 그대로 (Recommended) — 리더 채팅의 질문(2026-12-17, C-1063 SPEC 승인 질문)에서 사용자가 고른 답. D-1 문자열 리터럴 대조로 테스트 고르기, D-2 프로세스 한도가 가까우면 슬롯 거절, D-3 자식 없이 sysctl로 측정, D-4 새 명령 moai throwaway-repo.", digest: "sha256:e6ca7acfec86ca51913071b6fd692d946ed270307f21b232510c5b60b0bbc9e8"}
---

# 검사 선택·도구 정리 묶음

## Intent

later.md 정리(결정 298·301, 백업 줄 129·132·137·138·273)의 네 항목을 하나의 SPEC으로 묶어요. (132·138) `check affected`가 모듈의 사용자 문구나 출력 키를 고정한 테스트도 고르고, (273) 검사 자식 환경에서 세션 id 변수를 지우고, (129) 사용자 프로세스 수가 `kern.maxprocperuid`에 가까우면 `heavy-slot-acquire`가 새 슬롯을 거절하고, (137) 위험 경로 실측용 임시 저장소 도구를 더해요. 바뀌는 표면이 검사 선택과 슬롯 규칙이라 한 묶음이고, `src/check_affected.rs`·`src/heavy_slot.rs`는 바닥 경로(검사 선택 코드가 최근 바닥 목록에 들어온 경로)라 tier 2 SPEC이에요. 그 바닥 추가 작업은 이미 끝났어요(카드 본문의 "겹치면 먼저" 조건 해소).

## Docs

- `moai check affected`의 선택이 넓어져요: 변경 hunk의 문자열 리터럴이 어떤 Rust 테스트 텍스트가 고정한 문구와 같으면 그 테스트 표적도 골라요. 선택 사유 줄이 `pins:` 클래스로 리터럴의 원본 파일을 이름 대요. 오늘은 도움말 골든(tests/help_layout.rs의 8개)이나 거절 문구 테스트(tests/claude_settings_scale_keys.rs:240 "looks like a credential") 같은 고정이 경로 규칙에 안 보여요.
- 검사 자식(테스트·clippy·스캔·fmt·프로브)의 환경에서 `CLAUDE_CODE_SESSION_ID`·`CODEX_THREAD_ID`가 사라져요. 자식 검사가 세션 id를 상속해 읽는 일이 없어요. 빌드 번호 변수를 지우는 지금의 `unnumbered` 배선과 같은 자리예요.
- `heavy-slot-acquire`가 사용자 프로세스 수가 사용자 한도의 여유 안에 들어오면 busy 답변(exit 75)으로 거절해요. 여유는 `limits.json` 키(`max_load_pct` 옆)로 켜는 opt-in이에요.
- 새 명령 `moai throwaway-repo`가 `<worktree>/target/throwaway/<name>`에 독립 git 저장소를 만들어 위험 경로(CLAUDE.md "Dangerous path") 실측용 임시 세계를 준비해 줘요. 도움말에 같이 실려요.

## Non-goals

- 훅·가드 판정의 변경: 임시 저장소 안의 `git reset --hard`는 지금처럼 Ask(`hook_guards.rs:271`)이고, 이 SPEC은 가드 우회를 만들지 않아요.
- `session_current`의 SOURCES 목록이나 세션 id의 의미 변경 — 읽는 쪽(검사 자식 배선)만 바꿔요.
- CPU 부하 대기 규칙(AUTO_LOAD_PCT 150·CPU_WAIT_CAP 300초)과 메모리 압박 거절(over_limits) 같은 기존 슬롯 규칙의 변경.
- 문자열 리터럴 밖의 내용 기반 선택 규칙(주석·식별자·함수 이름 대조).
- 검사 자식에 변수를 되돌려 주는 allowlist 옵션.
- 임시 저장소 명령의 삭제·강제 옵션(`worktree_new` 선례).

## Requirements

- REQ-1: When a changed hunk of the checked range holds a string literal that the text of a Rust test file pins, `moai check affected` shall pick that test file's target too, carrying a `pins:`-class reason that names the literal's changed source file.
- REQ-2 (REQ-1): IF no changed hunk holds a literal that any test text pins, THEN the selection shall return exactly the set today's path rules return.
- REQ-3: When `moai check affected` spawns a child step (test, clippy, scan, fmt or probe), it shall remove the session id variables of `session_current::SOURCES` (`CLAUDE_CODE_SESSION_ID`, `CODEX_THREAD_ID`) from that child's environment, the way the build-number variables are cleared today.
- REQ-4 (REQ-3): IF the parent environment carries none of the SOURCES variables, THEN the child steps and the wide-set gate shall answer exactly as they do today.
- REQ-5: When the user's live process count is within the headroom of the user's process limit at a slot judgment, `heavy-slot-acquire` shall refuse the slot with the busy answer (exit 75) that names the measured count and the limit, at both judgment points — before queueing and again after waiting.
- REQ-6 (REQ-5): IF the process limit or the live process count cannot be measured on the running OS, THEN the slot judgment shall behave exactly as it does today, without the new refusal.
- REQ-7: The process headroom shall be read from a `limits.json` key beside `max_load_pct`, whose absence keeps the rule off.
- REQ-8: When `moai throwaway-repo` runs with a name, it shall create the staging folder `<worktree>/target/throwaway/<name>` and run `git init` in it as its first git child.
- REQ-9: `moai throwaway-repo` shall run every child with the git identity environment scrubbed (`identity::scrub_git_env`).
- REQ-10: `moai throwaway-repo` shall verify the staging repository before it answers — asserting `.git` exists and re-reading the repository top level — carrying the created path and that evidence in its answer envelope.
- REQ-11 (REQ-8): IF the staging folder already exists or `git init` fails, THEN `moai throwaway-repo` shall refuse with the error envelope naming the reason and leave the existing folder untouched.
- REQ-12: `moai throwaway-repo` shall offer no delete, reset or force option.

## Acceptance

- AC-1 (REQ-1, REQ-2): 문구를 고정한 테스트도 고르고 사유에 원본 파일이 남아요 · verify: `cargo test --locked --offline --test check_affected_selection`
- AC-2 (REQ-1): 리플레이 표본에 새 선택 규칙의 행이 더해져요 · verify: `cargo test --locked --offline --test check_affected_selection_replay`
- AC-3 (REQ-3, REQ-4): 검사 자식 환경에 세션 id 변수가 없고, 부모에 없으면 답변이 그대로예요 · verify: `cargo test --locked --offline --lib -- check_affected::session_id_check_environment check_affected::unnumbered_check_environment`
- AC-4 (REQ-5, REQ-6, REQ-7): 한도 여유 안에서 슬롯이 거절되고, 측정 불가 OS에서는 지금 답변이 유지돼요 · verify: `cargo test --locked --offline --test heavy_slot_cli`
- AC-5 (REQ-8, REQ-9, REQ-10, REQ-11, REQ-12): 임시 저장소 명령이 스크럽·검증·거절 규칙을 지켜요 · verify: `cargo test --locked --offline --test card -- throwaway_repo_cli::`
- AC-6 (REQ-8): 새 명령이 도움말과 골든에 실려요 · verify: `cargo test --locked --offline --test help_layout`

## Scope

- write: `.moai/specs/SPEC-20261217-check-tool-rules/spec.md`, `src/check_affected.rs`(항목 1·2와 안쪽 테스트), `src/heavy_slot.rs`(항목 3), `src/throwaway_repo.rs`(새, 항목 4), `src/ops/throwaway_repo.rs`(새, 항목 4), `tests/heavy_slot_cli.rs`, `tests/check_affected_selection.rs`, `tests/check_affected_selection_replay.rs`, `tests/card/throwaway_repo_cli.rs`(새), `tests/card/main.rs`(모듈 한 줄), `src/check_flaky.rs`와 `src/check_fast.rs`(선택 재유도 호출부 한 줄씩 — 리터럴을 facts에서 그대로 넘기게), `tests/fixtures/selection-samples/samples.tsv`(replay 표본 한 행)
- shared through a line lease: `src/lib.rs`(항목 4 한 줄), `src/help.rs`(항목 4 두 곳), `tests/areas.toml`(새 이름 단어 규칙이 필요할 때만), `tests/fixtures/help/*.txt`(도움말 골든)
- read-only: `src/session_current.rs`, `src/identity.rs`, `src/contract.rs`, `src/headless_run.rs`, `src/card/ci_check.rs`, `src/card/submit.rs`, `tests/common/`
- forbidden: 훅·가드 파일(`src/hook*`, `src/hook_guards*`)의 판정 변경, 랜딩·게이트 경로(`src/card/land*`, `src/gate.rs`), `.github/`, 사용자 홈 아래의 설정·상태 데이터, CPU 대기 규칙과 메모리 압박 거절의 완화

## Plan

1. (273) 자식 env가 모이는 `run_step_into`에서 `session_current::SOURCES`를 env_remove하고, `unnumbered_check_environment`(`src/check_affected.rs:3600`) 옆에 `sh -c`로 `${VAR-unset}`을 에코하는 같은 모양 테스트를 더해요.
2. (132·138) 변경 hunk의 문자열 리터럴 → 테스트 텍스트 대조(source_readers 확장, `pins:` 사유, 최소 길이 규칙)를 선택 규칙에 더하고, `tests/check_affected_selection.rs`와 replay 표본(`samples.tsv` 행)을 갱신해요.
3. (129) sysctlbyname 계열 측정(`kern.maxprocperuid`·프로세스 수, 자식 없음), `limits.json` 키 읽기, 큐잉 전(3658)·대기 뒤(3944) 두 거절 자리, `MOAI_TEST_MACHINE` 주입 키(`parse_machine` 확장), `tests/heavy_slot_cli.rs` 거절 행(`a_machine_over_the_limits_starts_nothing` 옆)을 더해요.
4. (137) `throwaway-repo` 명령을 worktree_new 4파일 배선(`src/ops/throwaway_repo.rs`, `src/throwaway_repo.rs`, `src/help.rs` 두 곳, `src/lib.rs` 한 줄)으로 더하고, `tests/card/throwaway_repo_cli.rs`(등록 `tests/card/main.rs` 한 줄)와 도움말 골든을 갱신해요.
5. 승인 후 `card scope`로 위 경로를 예약에 더하고, line-lease 파일은 `card line-lease`로 기록한 뒤 구현·검증(카드 검사는 GitHub ci-check)→ READY.

## Risks

- 리터럴 대조는 잡음을 만들 수 있어요(짧고 흔한 문자열) — 최소 길이 규칙을 두고 사유에 원본 파일을 남겨 감사가 검증하게 해요.
- 프로세스 수·한도 측정은 OS마다 달라요 — 읽지 못하는 OS에서 규칙은 꺼지고 그 거동이 REQ-6으로 고정돼요(macOS 먼저, Linux·Windows는 비활성).
- 새 명령은 도움말 골든과 `help.rs`·`lib.rs`(공유 파일)를 바꿔요 — 골든·핀을 같은 커밋에서 갱신하고 line-lease로 조율해요.
- 세션 id 제거는 부모 env를 읽는 와이드셋 게이트(`src/check_affected.rs:4477`)에 닿으면 안 돼요 — REQ-4가 지금 답변을 고정해요.
- 실측 절차 안의 `git reset --hard`는 가드가 지금처럼 물어요 — 실측 스크립트는 물음을 예상하고, 가드 우회는 금지예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | **제안, 기본안 A.** A: 변경 hunk의 문자열 리터럴을 읽어 테스트 텍스트의 리터럴과 대조해 선택에 더해요(source_readers 확장, 사유 `pins:`, 최소 길이 규칙). B: `areas.toml` 옆 수동 매핑 표를 유지해요 | 노트 15572의 선택지 (a)·(b). 골든(폴더+join)과 거절 문구 테스트가 오늘 규칙에 안 보이는 구멍이 근거예요 | B로 바꾸거나 규칙을 빼요 |
| D-2 | **제안, 기본안 A.** A: 한도 여유 안이면 거절(over_limits 메모리 압박 선례). B: CPU처럼 대기로 바꿔요 | 백업 줄 129와 카드 본문이 "거절"로 적어요 | B(대기)로 |
| D-3 | **제안, 기본안 A.** A: 자식 없는 sysctl 측정(sysctlbyname 선례, macOS 먼저), 읽지 못하는 OS는 규칙 비활성. B: `ps` 자식 계수(hygiene.rs:79 선례, 이식성 우선) | 노트 15572의 측정 선택지. 슬롯 판정 안에서 자식 하나를 덜 띄우는 쪽이 안전해요 | B(ps)로 |
| D-4 | **제안, 기본안 A.** A: 새 명령 `moai throwaway-repo`(word `throwaway_repo`, worktree_new 배선 선례) — `target/throwaway/<name>`에 git init + 스크럽 + 검증 답변, 삭제·강제 옵션 없음. B: 문서 절차 줄만(스크립트 예시) | 백업 줄 137과 카드 본문 "moai 임시 저장소 도구" | 명령을 빼고 B로 |

## Interview

- none: 선택은 Decisions의 기본값이고 승인에서 바꿀 수 있어요(D-1~D-4).

## Result

- 구현(기본안 A 네 항목, 커밋 3b4fd89abe → 4d1eaba30b): (273) 검사 자식 5지점(run_step_into·cargo·rustc 프로브·rustfmt 배치·git 판독)에서 `session_current::SOURCES`를 env_remove; (132·138) `read_facts`가 `diff -U0`의 추가 줄에서 12자 이상 문자열 리터럴을 모으고(`Facts.hunk_literals`) 카드 세트가 테스트 텍스트가 고정한 리터럴의 표적을 `pins:<변경 파일>` 사유로 더함 — 재유도 호출부(`src/check_flaky.rs`·`src/check_fast.rs` 헬퍼)도 facts의 리터럴을 넘기고 replay 표본 1행(`wording_pin_throwaway`)을 더함; (129) `limits.json` 키 `max_proc_pct`(0~100, 0과 미기재는 규칙 끔)와 자식 없는 실측(`kern.maxprocperuid`는 sysctlbyname, 계수는 `KERN_PROC_RUID` 답 길이를 항목 크기 648로 나눔 — 실측 가드 테스트가 프로세스표와 대조); (137) `moai throwaway-repo` 명령(worktree_new 배선, `target/throwaway/<name>`, 첫 git 자식 `git init`, 모든 자식 identity 스크럽, `.git`·톱레벨 재읽기 검증 뒤 답변, 존재 폴더·실패 거절, 파괴 옵션 없음).
- 검사는 READY 노트가 인용하는 카드 검사 수신증(`target/check-affected-<head12>/summary.txt`, GitHub ci-check)으로 남겨요; 각 슬라이스의 대상 테스트는 구현 커밋 전에 실행해 통과를 확인했고, 새 가드 테스트 7개의 뮤턴트 결과는 READY 노트의 `guard-mutant` 줄에 있어요.
- 승인 블록의 결정 문안에 카드 번호가 도구 기록 그대로 남아 `spec check`의 observe 경고 1개가 있어요(내용 수정 없음).
