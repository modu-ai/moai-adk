---
id: SPEC-20261219-card-host-record
title: "card take 와 card verdict 이벤트에 작성·감사 세션의 호스트(claude, glm)를 남기고 card show 에 보여요"
status: approved
revision: 1
created: 2026-12-19
branch: spec/card-host-record-20261219
approval: {by: user, at: 2026-12-19, basis: "사용자 승인 2026-12-19 10:04 KST: SPEC-20261219-card-host-record 1판, D-1~D-4 기본안, 리더 채팅 AskUserQuestion '승인'", digest: "sha256:c5cf9018fa7e6386a9f4dcdb7f14c74f1cb9c2a60570ea80b95a751ae18207ac"}
---

# card take 와 card verdict 이벤트에 작성·감사 세션의 호스트(claude, glm)를 남기고 card show 에 보여요

## Interview

- Q1: 문제가 무엇이었나요? -> A: 카드 원장에 작성 세션과 감사 세션의 호스트 종류가 남지 않아요. mo.ai.kr 리더의 보고(2026-12-03, 사용자 지시로 전달)예요. 레인 8개 중 3개는 터미널 목록의 agentIdentity 가 비어서 화면을 읽고서야 호스트를 알았어요. "구현과 검수는 특정 하네스만 한다" 같은 정책을 지키려면 호스트가 기록에 남아야 해요.
- Q2: 값은 어디서 읽나요? -> A: 카드 본문이 "launcher 가 넘겨주는 값이나 세션 등록 값에서 읽고, 모르면 unknown, 손으로 넣는 값이 아니에요"라고 해요. 코드를 읽으면 launcher(`src/session.rs`)는 `SessionRequest.host`(`claude` 또는 `glm`)를 알고 있고, 세션 등록 항목에는 호스트 종류가 없어요. 그래서 launcher 가 host 프로세스에 환경 변수를 넘기는 쪽을 제안해요(D-1).
- Q3: 이 SPEC 을 쓰면서 사용자에게 새로 물은 것은요? -> A: 없어요. Decisions 의 D-1~D-4 는 승인할 때 고르는 선택지예요.
- Q4: 왜 tier 2 인가요? -> A: 원장 이벤트(`reserve`, `card.verdict`)의 payload 스키마와 `card show` 의 `roles` 모양을 바꾸기 때문이에요(리더 지시: 장부 스키마를 바꾸면 tier 2).

## Intent

`card take` 가 쓰는 `reserve` 이벤트와 `card verdict` 가 쓰는 `card.verdict` 이벤트에 그 명령을 부른 세션의 호스트(`claude`, `glm`, 모르면 `unknown`)를 남기고, `card show` 가 작성 세션과 감사 세션의 호스트를 보여요. 값은 launcher 가 host 프로세스에 넘긴 환경 변수에서 읽으며 사람이 명령 옵션으로 넣을 수 없어요. 읽는 사람: 사용자(승인), 레인, 감사자, 리더(정책 확인).

## Non-goals

- 호스트에 따라 구현이나 감사를 막는 정책 자체. 이 SPEC 은 기록과 표시까지예요.
- `unknown` 이외의 값을 launcher 밖에서 정하는 방법(옵션, 설정 파일)과 이미 기록된 이벤트의 값 채우기(소급).
- Codex, OMP 등 철회된 호스트를 값 목록에 넣는 일. 값은 `claude`, `glm`, `unknown` 셋이에요.
- 세션 등록 항목(`.git/.moai-cli/sessions/*.json`)의 스키마 변경.
- 착지, 감사 판정, 게이트의 판단 규칙 변경. 호스트는 어떤 게이트도 읽지 않아요.

## Requirements

- REQ-1: When `moai cc` or `moai glm` starts a host session, the launcher shall export `MOAI_SESSION_HOST` with the value `claude` or `glm` (the launch's host) to the host process · failure: none — a launch without the variable records `unknown`.
- REQ-2: When `card take` writes the `reserve` event, the ledger shall record `host` in its payload: the value of `MOAI_SESSION_HOST` when it is `claude` or `glm`, otherwise `unknown` · failure: none — the take goes on with `unknown`.
- REQ-3: When `card verdict` writes the `card.verdict` event, the ledger shall record `host` in its payload by the same rule as REQ-2 · failure: none.
- REQ-4: The `card show` answer shall carry `roles.author_host` (the host of the newest `reserve` event, JSON null when the card was never held) and `roles.auditor_host` (the host of the newest `card.verdict` event, JSON null when none was written) · failure: none.
- REQ-5: Where an event written before this change has no `host` key, the `card show` answer shall read it as `unknown` · failure: none — nothing is rewritten.
- REQ-6 (REQ-2, REQ-3): IF `MOAI_SESSION_HOST` holds any other value (an empty string, `codex`, a long text), THEN the ledger shall record `unknown` and keep the other value out of the event · failure: none.
- REQ-7 (REQ-3): IF a `card verdict` call repeats an earlier call with the same head, base, verdict, tier, evidence, receipt, reviewer and host, THEN the ledger shall write nothing, as it does today · failure: none — the repeat check compares the payload, host included.

## Acceptance

- AC-1 (REQ-1): 두 호스트의 launch 구성(`--dry-run` 이나 합성 함수)이 `MOAI_SESSION_HOST=claude` 와 `MOAI_SESSION_HOST=glm` 을 host 프로세스 환경에 넣고, 값은 키나 토큰과 달리 출력해도 되는 낱말이에요 · verify: `cargo test --locked --offline --lib card_host_env`
- AC-2 (REQ-2, REQ-6): `MOAI_SESSION_HOST` 를 `claude`, `glm`, 비움, `codex` 로 두고 `card take` 를 부르면 `reserve` 이벤트 payload 의 `host` 가 `claude`, `glm`, `unknown`, `unknown` 이에요 · verify: `cargo test --locked --offline --test card card_host_record::take_`
- AC-3 (REQ-3, REQ-6, REQ-7): 같은 값 조합으로 `card verdict` 를 부르면 `card.verdict` payload 의 `host` 가 같은 규칙으로 남고, 같은 호출을 되풀이하면 이벤트가 하나만 있어요 · verify: `cargo test --locked --offline --test card card_host_record::verdict_`
- AC-4 (REQ-4, REQ-5): 작성 세션이 `glm` 이고 감사 세션이 `claude` 인 카드의 `card show` 가 `roles.author_host=glm`, `roles.auditor_host=claude` 를 보여요. 한 번도 잡지 않은 카드는 `author_host` 가 null 이고, `host` 키가 없는 옛 이벤트는 `unknown` 이에요 · verify: `cargo test --locked --offline --test card card_host_record::show_`
- AC-5 (REQ-2, REQ-3): 호스트 값을 명령 옵션으로 넣는 길이 없어요(`card take` 와 `card verdict` 의 도움말에 host 옵션이 없고, 환경 변수 말고는 payload 에 닿지 않아요) · verify: `cargo test --locked --offline --test card card_host_record::no_host_option`

## Scope

- write: `.moai/specs/SPEC-20261219-card-host-record/**`
- write (승인 뒤): `src/ledger/reservation.rs`(`reserve` 이벤트 payload), `src/ledger/workflow.rs`(`NewVerdict`·verdict payload), `src/card/roles.rs`(`roles_json`), `src/session.rs`(host 프로세스 환경), `tests/card/card_host_record.rs`(새 파일)와 `tests/card/main.rs`(모듈 한 줄, `tables` 게이트가 요구해요), `tests/cli_success_terminal.rs`(`card show` 골든의 `roles` 한 줄, 구현 때 확인한 결과)
- shared (line lease): `src/main.rs` 와 `src/help.rs`·골든 도움말은 도움말이 바뀔 때만 (바뀌지 않을 계획이에요)
- read-only: `src/card/verdict.rs`(호출만 넘겨요), `src/ops/card.rs`(`roles_of_shown` 호출), `src/host_wake.rs`
- forbidden: 사용자의 설정 파일, `skills/**`, 세션 등록 항목 스키마, 이 목록 밖의 파일

## Docs

none: 사용자가 읽는 문서나 명령 도움말이 바뀌지 않아요. 원장 이벤트와 `card show` 의 `roles` 에 칸이 늘 뿐이고, 호스트를 넣는 옵션은 만들지 않아요.

## Plan

1. 이 SPEC 초안을 커밋하고 `LANE-BLOCKED kind=decision` 노트에 `approval_digest` 를 담아 리더에게 알려요. 승인은 리더가 사용자 결정으로 기록해요. 레인은 승인을 기록하지 않아요.
2. 승인 뒤 범위를 넓혀요(`moai card scope`). RED: `tests/card_host_record.rs` 에 AC-2~AC-5 테스트, launcher 쪽 AC-1 테스트를 먼저 써서 실패를 봐요.
3. GREEN: 환경 변수 읽기 함수 하나(`claude`, `glm` 만 통과, 나머지는 `unknown`)를 두고, `reserve` 와 `card.verdict` payload 에 `host` 를 넣고, `roles_json` 이 두 값을 내요. launcher 가 환경 변수를 넘겨요.
4. 새 가드 테스트마다 뮤턴트 한 줄, `cargo fmt --all`, clippy, `moai check affected --card` 한 번, READY 노트. 원장 스키마를 바꾸므로 감사는 tier 2 전체 감사예요.

## Risks

- `card.verdict` 의 되풀이 검사는 payload 전체를 비교해서, 호스트가 다른 세션이 같은 판정을 되풀이하면 새 이벤트가 하나 더 써져요. 한 세션 안에서는 호스트가 바뀌지 않아서 지금의 되풀이 동작은 그대로예요(REQ-7).
- 환경 변수는 launcher 로 시작한 세션만 가져요. 직접 `claude` 를 연 세션이나 이번 변경 전에 시작한 세션은 `unknown` 이에요. 완화: 값이 없으면 `unknown` 으로 두라는 카드 본문의 규칙 그대로예요.
- 환경 변수는 사용자가 셸에서 바꿀 수 있어요. 이 값은 정책의 증거가 아니라 확인용 기록이에요(D-3).
- 이벤트 payload 에 키가 하나 늘어서, payload 를 통째로 비교하는 기존 테스트가 있으면 깨질 수 있어요. 구현 때 `rg` 로 찾아서 고쳐요.

## Decisions

승인 전 제안이에요. 기본값은 권장안이에요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 값의 출처(기본): launcher 가 `MOAI_SESSION_HOST` 를 host 프로세스에 넘기고 `card take`·`card verdict` 가 그 환경 변수를 읽어요. 대안: 세션 등록 항목에 `host` 칸을 더하고 거기서 읽어요 | launcher 가 이미 `host` 를 알고 있고, 등록 항목 스키마와 `session-register` 를 건드리지 않아 범위가 작아요. 카드 본문의 "launcher 가 넘겨주는 값"에 맞아요 | 환경 변수 읽기를 등록 항목 읽기로 바꿔요 |
| D-2 | 값 목록(기본): `claude`, `glm`, `unknown` 셋이고 그 밖의 값은 `unknown` 으로 적어요. 대안: 값을 그대로 적어요 | Codex 는 지원하지 않는다는 카드 본문, 긴 문자열이나 비밀이 payload 에 들어오지 않게 해요 | 목록에 값을 더해요 |
| D-3 | 표시 모양(기본): `roles.author_host` 와 `roles.auditor_host` 두 칸이에요(새 이벤트가 없는 쪽은 null). 대안: 이벤트마다 host 를 보여 주는 목록을 더해요 | `roles` 가 이미 작성자, 감사자, 착지자를 보여 줘서 같은 자리에 두면 읽는 쪽이 한 곳만 봐요 | 칸을 지우거나 목록으로 바꿔요 |
| D-4 | 되풀이 검사(기본): payload 비교에 host 를 포함해요. 대안: host 를 비교에서 빼요 | 같은 세션의 되풀이는 host 가 같아서 동작이 그대로이고 구현이 가장 작아요 | 비교에서 host 키를 걸러요 |

## Result

구현 커밋 `9bcd7816ec`. launcher 가 두 호스트의 프로세스에 `MOAI_SESSION_HOST`(`claude`·`glm`)를 넘기고, `reserve` 와 `card.verdict` 이벤트가 `host` 를 남겨요. `claude`·`glm` 말고는 모두 `unknown` 이에요. `card show` 의 `roles` 에 `author_host`·`auditor_host` 가 늘었고, 이벤트가 없으면 null, `host` 키가 없는 옛 이벤트는 `unknown` 이에요. 호스트를 넣는 명령 옵션은 없어요.

테스트(heavy slot 안, 모두 exit 0): `card_host_record` 7개, `--lib card_host_env` 2개, `card_roles_cli` 11개, `card_verdict_cli` 14개. `cli_success_terminal` 의 `card show` 골든 한 줄을 `roles` 두 칸에 맞춰 고쳤고(`pipe_golden_card_show_c1_is_todays_bytes` 통과), 같은 파일의 `pipe_golden_doctor_is_todays_bytes`(`config_dir_link` 검사)와 `every_enumerated_command_reads_human_at_a_terminal`(`throwaway-repo` 행 없음)은 이 변경과 닿지 않는 이유로 실패해요. 변경 전 기준선은 재지 않았어요(`not_run`).

가드 뮤턴트 5개를 직접 돌려 모두 exit 101 이었어요(`reserve` payload 의 host 삭제, `card.verdict` payload 의 host 삭제, `author_host` 를 null 로 고정, launcher 의 환경 변수 삭제, `codex` 통과).

개정: 구현 중에 AC-1 의 verify 가 `--bin moai-cli` 가 아니라 `--lib` 여야 하고(`src/session.rs` 는 라이브러리 크레이트) `card show` 골든이 `roles` 전체를 고정한다는 것을 확인해서, AC-1 의 verify 와 Scope 를 고쳤어요. 요구와 결정은 바뀌지 않았어요.
