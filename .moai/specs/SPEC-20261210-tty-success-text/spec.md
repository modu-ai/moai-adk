---
id: SPEC-20261210-tty-success-text
title: "터미널 성공 출력: 터미널이면 사람 글, 파이프·--json이면 JSON"
status: draft
revision: 1
created: 2026-12-10
branch: spec/tty-success-text-20261210
---

# 터미널 성공 출력: 터미널이면 사람 글, 파이프·--json이면 JSON

## Intent

사용자가 터미널에서 `moai doctor`를 쳤을 때 한 줄짜리 JSON 봉투가 그대로 나오는 문제를 고쳐요(사용자 지시, 2026-12-10 12:55 KST, 리더 채널: "moai cli 관련 모든 테스트 진행해서 이런 문제 없도록 해라"). C-805가 사용법 오류·거절에 이미 만든 규칙("터미널이면 글, 파이프·`--json`이면 JSON")을 성공 출력까지 넓혀요. 결정 로그 181행(노트 14178): 이 카드는 v4 배포를 막는 일이고 p0이에요.

## Docs

- 터미널에서 moai를 치는 사용자: 성공 명령이 무엇을 했는지·핵심 값·다음에 할 명령을 사람이 읽는 글로 봐요. 예: `moai doctor`가 JSON 한 줄 대신 검사 결과와 다음 명령을 글로 보여줘요.
- 파이프·파일로 moai를 읽는 에이전트와 스킬(레인 포함): 아무 변화도 없어요. 레인 세션의 Bash 도구 stdout은 터미널이 아니어서(리더가 `[ -t 1 ]`로 측정, 2026-12-10) JSON 봉투를 그대로 봐요.
- 개념: 이 변경은 터미널 사용법 오류가 이미 쓰는 출력 계약의 성공 쪽 절반이에요.

## Non-goals

- 파이프·파일·`--json` 출력의 형식 변경: 바이트 단위로 오늘과 같아야 해요(REQ-3).
- 오류 경로 재작성: C-805가 이미 터미널 글을 내요(src/main.rs `errors_are_human`).
- 명령마다 손으로 만든 글의 전면 작성: 이미 있는 요약(`is_summary_op`의 plan·apply·revert·update.run, 런처)은 유지하고, 나머지는 결과 키·값의 기본 글로 커버해요.
- stderr 요약 채널 제거·변경(`ui_summary::maybe_print`).

## Requirements

- REQ-1: IF stdout is a terminal and `--json` is absent, THEN a successful `moai` command shall print human-readable text on stdout (what was done, the key values, the command to run next) and no JSON envelope.
- REQ-2 (REQ-1): IF the command has no hand-written terminal text, THEN the common output layer shall render a default readable text from the result's keys and values (table or list) and never the raw JSON.
- REQ-3: IF stdout is a pipe or a file, or `--json` is given, THEN a successful command shall print the JSON envelope byte-identical to the output this change replaces.
- REQ-4: IF `MOAI_OUTPUT` is set to `plain` or `quiet`, THEN the terminal text shall honour that mode the way the JSON path honours it today.
- REQ-5: IF the terminal language (`ui_lang`) is not the default, THEN the terminal text shall be written in that language.
- REQ-6: The test suite shall read every subcommand from the clap command tree and run each command's read-only form in a test terminal (a pseudo terminal or a debug-build-only test switch).
- REQ-7 (REQ-6): IF a subcommand's stdout in the test terminal contains `{"protocol_version"`, or a new subcommand has no read-only form registered for the walk, THEN the test shall fail.

## Acceptance

- AC-1 (REQ-1, REQ-2): 터미널에서 `--json` 없이 실행한 성공 명령(doctor, key-list glm, key-which glm, heavy-slot-status, card list, card show, card next, card stats, session-register --names, spec show 포함)은 JSON 봉투를 내지 않고 사람이 읽는 글을 내요 · verify: `cargo test --test cli_success_terminal`
- AC-2 (REQ-6, REQ-7): clap 트리의 모든 하위 명령을 도는 테스트가 있고, 새 하위 명령이 읽기 전용 형태 없이 추가되면 그 테스트가 실패해요 · verify: `cargo test --test cli_success_terminal`
- AC-3 (REQ-3): 같은 명령을 파이프로 실행하면 JSON 봉투가 오늘과 바이트 단위로 같아요 · verify: `cargo test --test cli_success_terminal`의 파이프 케이스(현재 출력을 골든으로 고정)
- AC-4 (REQ-4, REQ-5): `--json`은 터미널에서도 JSON이고, 터미널 글은 `MOAI_OUTPUT=plain|quiet`와 터미널 언어를 지켜요 · verify: `cargo test --test cli_success_terminal`
- AC-5 (REQ-1): 설치본에서 사용자가 친 `moai doctor`가 사람이 읽는 글로 나와요 · verify: 리더가 설치 뒤 script(1) 의사 터미널에서 확인(레인 검증 밖)

## Scope

- write: `src/contract.rs`, `src/main.rs`, `src/ui_summary.rs`, `src/ui_text.rs`, `tests/cli_success_terminal.rs`, `.moai/specs/SPEC-20261210-tty-success-text/spec.md`
- read-only: `src/launcher_terminal.rs`(wants_envelope·wants_human 재사용 — 변경은 이 카드 범위 밖, 필요하면 참조만), `src/ui_summary.rs`의 기존 요약
- forbidden: 파이프·`--json` 출력 형식 변경, 오류 경로 재작성, 테스트 skip·게이트 완화, `src/help.rs`·`tests/fixtures/help/*.txt`(공유 파일 — 필요하면 card line-lease)

## Plan

1. PLAN에서 열린 사실을 확정해요: `--json` 플래그가 main dispatch에 담기는 자리, `ui_lang`·`MOAI_OUTPUT`의 현재 읽는 경로, 테스트 터미널 방식(script(1) 의사 터미널 vs 디버그 전용 스위치) — 리더 측정 스크립트 `target/leader/tty-output-probe.sh`는 참고만(기본 체크아웃, 읽기 전용).
2. 공용 출력 층 한 곳(src/main.rs의 `Ok(result)` 갈래)에서 규칙을 정해요: `wants_human(--json)`이면 기본 글 렌더러로, 아니면 오늘의 봉투 그대로.
3. 기본 글 렌더러를 `ui_text.rs`에 만들어요: 결과의 키·값을 읽기 쉬운 표·목록으로, 터미널 언어와 `MOAI_OUTPUT`을 지켜요.
4. `tests/cli_success_terminal.rs`: clap 트리 순회(각 하위 명령의 읽기 전용 형태 등록 테이블), 터미널 실행에서 `{"protocol_version"` 부정, 파이프 골든 비교, `--json`·`MOAI_OUTPUT` 케이스.
5. `cargo fmt --all` → `moai check affected --card <base>..<head>` → `moai card submit`으로 READY를 냅니다.

## Risks

- 파이프 출력의 바이트 동일성이 깨질 수 있어요 — 봉투 생성 코드(contract::success)는 그대로 두고 터미널 갈래만 갈라요; AC-3의 골든 비교가 고정해요.
- clap 트리 순회가 플래그가 꼭 필요한 명령(인수 없이는 실패하는 명령)을 만날 수 있어요 — 각 명령의 읽기 전용 형태를 테스트 테이블에 명시해 등록해요; 새 명령은 등록이 없으면 REQ-7로 실패해요.
- script(1) 의사 터미널 테스트가 플랫폼마다 다르게 동작할 수 있어요 — PLAN에서 의사 터미널과 디버그 전용 스위치 중 검증된 쪽을 고정해요.

## Interview

- Q1: 성공 출력의 터미널 판정은 어디서 하나요? → A: C-805·런처가 쓰는 규칙을 재사용해요(`launcher_terminal::wants_envelope`/`wants_human`, src/launcher_terminal.rs:15) — 판정을 명령마다 따로 만들지 않아요(카드 본문: "한 곳(공용 출력 층)에서 정하고").
- Q2: 레인·스킬의 JSON 읽기는 깨지지 않나요? → A: 에이전트의 Bash 도구 stdout은 터미널이 아니에요(리더 `[ -t 1 ]` 실측) — 파이프 경로는 REQ-3이 바이트 단위로 고정해요.

## Decisions

- D-1: 터미널 판정은 `launcher_terminal::wants_human(--json)` 한 곳으로 정해요 — 명령별 판단 금지(카드 본문).
- D-2: 명령별 손글씨가 이미 있는 곳(`is_summary_op`의 네 명령, 런처)은 유지하고, 나머지는 `ui_text.rs`의 기본 렌더러(키·값 표·목록)로 통일해요 — JSON 원문은 터미널에 그대로 내지 않아요(카드 본문).

## Result

(구현 뒤 SYNC에서 채워요)
