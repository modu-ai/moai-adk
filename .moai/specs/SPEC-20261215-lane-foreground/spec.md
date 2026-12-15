---
id: SPEC-20261215-lane-foreground
title: "Lane launches run long commands in the foreground"
status: approved
revision: 1
created: 2026-12-15
branch: spec/lane-foreground-20261215
approval: {by: user, at: 2026-12-15, basis: "카드 노트 15361(리더 대화에서 사용자가 승인을 골랐어요)과 결정 로그 357. digest는 리더가 spec show로 읽었고 작성 레인이 head d73af55fd86d659ed0e541a9df8ec03f12498cbf에서 같은 값을 확인하고 옮겨 적었어요.", digest: "sha256:03b5cee97824e7404e1dfdc384ea5e7a481ad2edb3986beae6db738fecf443ef"}
---

# Lane launches run long commands in the foreground

## Intent

레인이 긴 명령을 백그라운드로 돌리면 화면에는 "N background tasks"만 보여서 사용자가 진행을 알 수 없어요(결정 355: "진행상황이 전혀 보이지 않는다"). 레인(`moai cc|glm -a`)은 긴 명령을 앞에서 돌리고, 카드 단계를 Claude Code 작업 목록으로 보여요(결정 356). 리더는 백그라운드를 그대로 쓰되 넓은 검사를 직접 돌리지 않아요.

## Docs

- `moai cc|glm -a`로 띄운 레인은 Bash와 서브에이전트의 백그라운드 실행이 꺼지고, 앞에서 도는 명령의 상한이 1시간이에요. 실행 중인 명령과 종료 코드가 레인 화면에 보여요.
- 셸에 `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`나 `BASH_MAX_TIMEOUT_MS`를 이미 둔 사용자는 그 값이 그대로 쓰여요. `settings.json`의 `env`에 둔 값도 호스트가 프로세스 환경 위에 덮어쓰므로 그대로 이겨요.
- 예: `BASH_MAX_TIMEOUT_MS=7200000 moai cc -a`는 상한을 2시간으로 둬요.
- 리더(`-l`)와 역할 없는 `moai cc|glm`은 바뀌지 않아요.
- 읽은 자료(https://code.claude.com/docs/en/env-vars, 2026-12-15): `BASH_MAX_TIMEOUT_MS`는 원문 표 행을 읽었어요(기본 600000, `BASH_DEFAULT_TIMEOUT_MS`와 더 큰 쪽이 실제 상한). `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`와 `CLAUDE_CODE_DISABLE_AGENT_VIEW` 설명은 모델 요약으로만 읽어서 `not_verified`예요. 요약에 따르면 Monitor와 MCP Tasks는 계속 백그라운드로 돌아요. 실제 동작은 손으로 써 보기(AC-7)에서 확인해요.

## Non-goals

- `CLAUDE_CODE_DISABLE_AGENT_VIEW`(백그라운드 세션)는 건드리지 않아요.
- 리더의 랜딩 명령 안에서 도는 로컬 대체 검사(land gate가 답하지 않을 때)는 코드를 바꾸지 않아요.
- 상태 표시줄은 `C-1103`의 몫이에요.
- 지금 돌고 있는 레인은 다시 띄우지 않아요. 다음 실행부터 적용돼요.

## Interview

- Q1: 긴 명령의 진행이 화면에 안 보이는 문제를 어떤 기본값으로 풀까요 → A: 역할별 기본값대로 진행해요(결정 355).
- Q2: 진행 표시는 무엇으로 할까요 → A: 둘 다 써요(결정 356).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When 레인 실행(`-a`, 이어 붙이는 `-a` 포함, 또는 agent 역할)을 시작하면, the launcher shall 호스트 환경에 `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`을 넣는다 · failure: none — 환경 변수를 넣는 일은 실패하지 않아요.
- REQ-2: When 레인 실행을 시작하면, the launcher shall 호스트 환경에 `BASH_MAX_TIMEOUT_MS=3600000`을 넣는다 · failure: none — 환경 변수를 넣는 일은 실패하지 않아요.
- REQ-3: Where 호출한 셸에 REQ-1이나 REQ-2의 변수가 이미 있으면(빈 값 포함), the launcher shall 그 값을 바꾸지 않는다.
- REQ-4: Where 실행이 레인 실행이 아니면, the launcher shall 두 변수를 더하지 않는다.
- REQ-5: When `--dry-run`으로 레인 실행을 조합하면, the launcher shall 더할 변수 이름만 `env_keys`에 적는다 · failure: none — 읽기만 해요.
- REQ-6: The leader guidance shall 리더가 넓은 검사를 직접 돌리지 않고 land gate나 쉬는 레인에 맡기도록 적는다.
- REQ-7: Where 레인에서 백그라운드 실행이 꺼져 있으면, the agent guidance shall `moai card wait`를 Monitor로 돌리도록 적는다.
- REQ-8: The agent guidance shall 카드 단계(take·구현·검사·READY·LANE-DONE)를 `TaskCreate`·`TaskUpdate`로 보이도록 적는다.
- REQ-9: The MoAI output style shall 작업 목록을 레인의 카드 단계 표시에는 쓰고 그 밖의 진행 표시는 지금의 진행 보드를 쓰도록 적는다.

## Acceptance

- AC-1 (REQ-1, REQ-2): 변수가 없는 환경의 가짜 claude 실제 실행에서 `cc -a`와 `glm -a`의 자식 환경에 두 값이 들어가요 · verify: `cargo nextest run --locked --offline --test launcher_lane_foreground_cli lane_gets_both`
- AC-2 (REQ-3): 호출 환경에 둔 값(빈 값 포함)이 자식에게 그대로 가요 · verify: `cargo nextest run --locked --offline --test launcher_lane_foreground_cli callers_value_wins`
- AC-3 (REQ-4): `-l`과 역할 없는 `cc|glm`의 자식 환경에는 런처가 두 변수를 더하지 않아요 · verify: `cargo nextest run --locked --offline --test launcher_lane_foreground_cli others_unchanged`
- AC-4 (REQ-5): `-a --dry-run`의 `env_keys`에 두 이름이 있고, `-l`에는 없어요 · verify: `cargo nextest run --locked --offline --test launcher_lane_foreground_cli dry_run_env_keys`
- AC-5 (REQ-6, REQ-7, REQ-8): 리더·레인 지침의 해당 문장을 리뷰어가 읽어요 · manual: `skills/moai/workflows/leader.md`, `skills/moai/workflows/agent.md`
- AC-6 (REQ-9): 출력 스타일의 "작업 목록" 문장이 바뀌어요 · manual: MoAI 스킬의 `output-style.md`
- AC-7 (REQ-1, REQ-2, REQ-7, REQ-8): 런처 기본값을 랜딩하기 전에, 쉬는 레인 한 곳을 두 변수를 손으로 둔 채 띄워 카드 한 장을 배차, 실행 중인 명령 표시, 종료 코드 확인, 독립 리뷰, 다음 배차까지 보고, 화면과 장부가 일치하는지와 Monitor 대기가 메시지를 받는지를 카드 노트에 남겨요 · manual: 카드 `C-1108`의 노트

## Scope

- write: `.moai/specs/SPEC-20261215-lane-foreground/spec.md`
- write: `src/session.rs`, `tests/launcher_lane_foreground_cli.rs`
- write: `skills/moai/workflows/leader.md`, `skills/moai/workflows/agent.md`, `skills/moai/references`
- write: `skills/moai/workflows/run.md`, `src/home_style.rs`, `tests/home_style_ownership_cli.rs`, `tests/fixtures/home-style/render-12.md`
- write (line-lease): `skills/moai/references/source-manifest.json`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

1. 승인 뒤 먼저 손으로 써 보기(AC-7)을 해요. 리더가 쉬는 레인 한 곳을 `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1 BASH_MAX_TIMEOUT_MS=3600000 moai cc -a`로 띄워요. 런처는 호출 환경을 물려주므로 코드 없이 써 볼 수 있어요.
2. 써 본 결과를 카드 노트로 남긴 뒤에 구현해요. 문제가 나오면 SPEC을 고쳐 다시 승인받아요.
3. 조인 순서: `src/session.rs`는 `C-1075`가 든 사슬, `C-1104`, `C-1105`, `C-1108`이에요. 앞 카드가 랜딩한 팁을 랜딩하는 쪽이 한 번 합쳐요. `skills/**`의 겹치는 파일(`C-1082`, `C-1087` 등)도 먼저 랜딩한 쪽 뒤에 합쳐요.
4. 테스트를 먼저 쓰고 `src/session.rs`, 지침, 출력 스타일, source manifest 순으로 바꿔요.

## Risks

- 1시간을 넘는 앞 명령은 끊겨요(백그라운드 자동 전환도 꺼져요). 높은 부하에서 heavy slot 대기까지 합치면 가능해요. 끊기면 종료 코드로 드러나고, 사용자가 `BASH_MAX_TIMEOUT_MS`를 올릴 수 있어요.
- `moai card wait`가 앞에서 돌면 그동안 메시지를 처리하지 못해요. REQ-7이 막고, AC-7에서 확인해요. Monitor 한 번의 상한은 30분이라 25분 대기는 들어가요.
- 서브에이전트의 `run_in_background`가 없어져요. 한 번에 여러 개를 시작하는 호출은 그대로 병렬이지만, 그동안 레인은 결과를 기다려요.
- land gate가 답하지 않으면 리더의 랜딩 명령이 로컬 검사를 돌려요(Non-goals).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 역할별 기본값: 레인만 앞에서 돌려요 | 사용자 결정 355 | `HOST_ENV` 옆의 레인 쌍을 지워요 |
| D-2 | 상한은 3600000 | 카드 본문(사용자가 고른 제안) | 값을 바꿔요 |
| D-3 | 작업 목록은 레인의 카드 단계에만 써요 | 결정 356 "둘 다" | 출력 스타일 문장을 되돌려요 |
| D-4 | 레인의 대기는 Monitor로 해요 | 백그라운드를 끄면 `run_in_background`가 없어요 | 지침 문장을 지워요 |

## Result

구현 커밋은 `6ea1baa068`(브랜치 `spec/lane-foreground-20261215`, 베이스 `7c91c15ad0`)예요. 바뀐 곳은 `src/session.rs`, `src/home_style.rs`, 출력 스타일과 리더·레인·실행 지침, 테스트 둘, 렌더 12 픽스처예요. 구현 중에 안 적었던 `src/home_style.rs`, `tests/home_style_ownership_cli.rs`, `tests/fixtures/home-style/render-12.md`, `skills/moai/workflows/run.md`를 Scope에 더했어요(출력 스타일 본문이 바뀌면 이전 렌더 목록과 고정 테스트가 따라야 해서요). 승인 digest는 그대로예요.

변수 `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`과 `BASH_MAX_TIMEOUT_MS=3600000`을 켠 창에서 앞에서 돌린 검사예요(15:37~16:2x KST).

- `cargo clippy --offline --locked --all-targets -- -D warnings`: 종료 코드 0, 1333초(약 22분). 기본 상한 10분을 넘겼는데도 끊기지 않았어요.
- `env -u CLAUDE_CODE_SESSION_ID moai check affected --card 7c91c15ad0..6ea1baa068`: 종료 코드 0, 2455초(약 41분), `result=PASS`, `selection=card`, `targets=252`, `diff_check=0 fmt=0 test_tables=0 ledger=0 clippy=0 windows_clippy=0 test=0`. 요약은 `target/check-affected-6ea1baa06862/summary.txt`예요.
- 변수가 없는 창에서 `cargo nextest run --locked --offline --test home_style_ownership_cli --test run_sync_text --test launcher_lane_foreground_cli`: 27개 통과.

- AC-1: met — `launcher_lane_foreground_cli`의 `lane_gets_both` 통과(위 27개와 카드 검사).
- AC-2: met — `callers_value_wins` 통과. 빈 값도 호출자 값이 이겨요.
- AC-3: met — `others_unchanged` 통과.
- AC-4: met — `dry_run_env_keys` 통과.
- AC-5: not_run — 리뷰어가 `skills/moai/workflows/leader.md`와 `agent.md`를 읽는 기준이에요.
- AC-6: met — `home_style_ownership_cli` 통과(렌더 12 고정, 예외 문장 고정).
- AC-7: not_run — 화면과 장부가 일치하는지는 독립 리뷰가 끝나야 채워져요. 관찰은 카드 노트로 남겨요.
