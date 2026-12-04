---
id: SPEC-20261202-claude-code-cli-hints
title: "Claude Code 세션 안에서 건너뛴 질문을 한 줄 안내로 알려요"
status: approved
revision: 1
created: 2026-12-02
branch: spec/claude-code-cli-hints-20261202
approval:
  by: leader
  at: 2026-12-02
  basis: "user answer relayed by the leader in card note 12286 (AskUserQuestion, recorded by leader-moai-adk): '승인 (추천)' for revision 1 at head f5fbe8ba04651b6dfd4138ebe84cc919c9134a60; the approval target digest was recorded in card note 12283 before the question and read from that head; quoted into this file by the lane that holds the card"
  digest: "sha256:8faa2c59c98daaab989a7e23f114f05f342404ee2e55cf058d41fd70f4d05c29"
---

# Claude Code 세션 안에서 건너뛴 질문을 한 줄 안내로 알려요

## Intent

Claude Code 세션(하위 프로세스) 안에서 사람에게 묻는 창은 멈추거나 조용히 건너뛰어요. 리더 보고서 16절 항목 23이 이 카드를 만들었고, 공식 문서는 CLI가 `CLAUDECODE`·`CLAUDE_CODE_CHILD_SESSION`을 보고 안내를 내는 패턴을 제시해요(출처는 카드 노트 12239, 그대로 인용). 코드 리서치(카드 노트 12244): 묻는 곳은 모두 터미널 게이트 뒤에 있어서 세션 안에서는 이미 묻지 않고 건너뛰지만, 그 건너뛰기가 조용해서 세션은 이유를 몰라요. 이 SPEC은 기준 1의 글 그대로, 건너뛴 질문마다 한 줄 안내를 더해요. 세션 밖 출력은 안 바뀌어요(기준 2). 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- Claude Code 세션 안(`CLAUDECODE` 또는 `CLAUDE_CODE_CHILD_SESSION` 설정)에서 질문을 건너뛰면, 한 줄 안내가 stderr에 나와요: 무슨 질문을 건너뛰었는지와 사람이 터미널에서 직접 돌리는 방법이에요.
- 예: 세션 안의 `moai update`가 확인 질문을 건너뛰면, 오늘의 조용한 건너뛰기에 한 줄 안내가 더 나와요.
- 그 밖의 출력은 안 바뀌어요: 사람 터미널에서는 질문이 그대로 나오고, Claude Code 밖 파이프(CI)에서는 오늘처럼 조용해요.
- 세션 안에서 배너·요약 표가 빠지는 것은 기존 tty 규칙이라 이 SPEC 전과 같아요(짧은 출력은 이미 그렇게 나와요).
- 속하는 개념: CLI의 출력 형성(tty·환경 변수 게이트)과 사람 질문.

## Non-goals

- `<claude-code-hint />` 태그 — 공식 마켓플레이스에 오른 CLI의 플러그인 권유용이라 moai는 대상이 아니에요(공식 문서의 그 부분).
- 질문을 묻는 조건의 변경 — tty 규칙 그대로예요. `CLAUDECODE`로 묻기를 막거나 시작하지 않아요.
- IDE 통합 터미널에서의 질문 — 사람이 답할 수 있고 `CLAUDECODE`가 설정되어도 터미널이면 질문은 그대로 진행돼요(안내는 묻기를 건너뛸 때만 나와요).
- `key-set --prompt`의 터미널 거절 문장 — 이미 안내 꼴(터미널이 아니면 오류로 끝나요)이라 그대로예요.
- 세션 안 출력의 다른 줄이기 — 이 SPEC은 안내 줄 외에 출력을 더하거나 줄이지 않아요.

## Requirements

- REQ-1: When a command declines to ask a person a question because stdin and stderr are not both terminals, and the `CLAUDECODE` or `CLAUDE_CODE_CHILD_SESSION` variable is set, the CLI shall print exactly one hint line to stderr that names the question it skipped and says the command is a person's to run at a terminal · failure: none — the decline and the tty rule are the ones the command already applies.
- REQ-2 (REQ-1): The CLI shall give that hint line at every place that declines a person's question for lack of a terminal: the `[y/N]` confirms of `progress` (`ask_terminal` and `ask_terminal_screen`, which `moai update` and `key-remove` call), `moai update`'s model questions, `moai update`'s agent-file conflict chooser, and `language-setup`'s interactive mode.
- REQ-3 (REQ-1): When neither variable is set, the CLI shall keep every answer and every printed line exactly as before this SPEC · failure: none — the hint is keyed on those two variables only.

## Acceptance

- AC-1 (REQ-1, REQ-2): `CLAUDECODE=1`과 터미널 아닌 stdin·stderr에서, `moai update`의 확인 질문과 모델 질문, 에이전트 파일 충돌 고르기, `key-remove`의 확인, `language-setup`의 대화형 모드가 각각 정확히 한 줄의 안내(건너뛴 질문 + 사람이 터미널에서 돌리는 명령)를 stderr에 프린트해요. 이 테스트는 바꾸기 전에는 실패해요 · verify: `cargo nextest run --locked --offline --test claude_code_cli -E 'test(a_declined_question_inside_claude_code_gets_one_hint_line)'`
- AC-2 (REQ-1): 같은 상황에서 `CLAUDE_CODE_CHILD_SESSION=1`만 설정해도 같은 한 줄 안내가 나와요 · verify: `cargo nextest run --locked --offline --test claude_code_cli -E 'test(a_hint_is_gated_on_the_child_session_variable_too)'`
- AC-3 (REQ-3): 두 변수 모두 없으면 같은 명령들에서 안내 줄이 없고 오늘의 답과 출력이 그대로예요. 고치기 전에도 통과해요 · verify: `cargo nextest run --locked --offline --test claude_code_cli -E 'test(a_hint_is_absent_outside_claude_code)'`
- AC-4 (REQ-3): 세션 환경 정화와 update 흐름의 기존 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test headless_run_cli --test update_end_to_end_cli --test update_tux_golden`

## Scope

- write: `.moai/specs/SPEC-20261202-claude-code-cli-hints/`
- write: `src/progress.rs`
- write: `src/update.rs`
- write: `src/language.rs`
- write: `tests/claude_code_cli.rs`
- read-only: `src/update_models.rs`, `src/agent_install.rs`, `src/ops/key_remove.rs`, `src/ui.rs`, `src/ui_summary.rs`, `src/banner.rs`, `src/launcher_terminal.rs`, `src/headless_run.rs`
- forbidden: 어떤 settings 파일, `skills/**`, 실제 원격으로의 push

## Plan

1. (했어요) 리서치: 보고서 16절 항목 23과 공식 문서 2페이지를 직접 읽고 출처를 기록했어요(노트 12239), 코드 지도를 읽었어요(노트 12244).
2. AC-1~AC-3의 테스트를 `tests/claude_code_cli.rs`에 넣고 바꾸기 전 실패(AC-3은 통과)를 `moai tdd red`로 기록해요.
3. `progress.rs`의 `ask_terminal`·`ask_terminal_screen`, `update.rs`의 모델 질문과 충돌 고르기 두 지점, `language.rs`의 대화형 모드에 게이트된 한 줄 안내를 더해요(문장은 스트림 언어를 따라요).
4. `moai tdd green`, `cargo fmt --all`, clippy, `moai check affected --card`, SPEC Result.

## Risks

- 안내 줄이 세션 출력에 한 줄 더해요. 두 변수가 설정된 경우에만이라 Claude Code 밖(CI 포함)은 0줄 변화이고, AC-3의 테스트가 고정해요.
- `ask_terminal`은 호출처가 많아서 키 제거·업데이트 확인이 같은 문장 형식을 함께 얻어요. AC-1의 테스트가 각 경로를 잡아요.
- `language-setup`의 안내는 EOF 기본값 경로에 한 줄을 더해요. 답과 종료는 그대로예요.
- 안내 문장이 스트림 언어(한국어/영어)를 따르는지는 기존 메시지 체계로 읽어요. 직접 재지 않아요.
- 실제 claude 세션에서는 확인하지 않아요. 테스트는 임시 세계에서 실제 바이너리를 불러요.

## Interview

- none: 이 SPEC은 카드 기준을 글 그대로 충족하는 설계라 사용자 승인 질문이 없어요(층은 tier 1); 세부 선택은 `## Decisions`에 기록해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 안내는 `CLAUDECODE` 또는 `CLAUDE_CODE_CHILD_SESSION`이 설정된 경우에만 나와요 | 공식 문서의 게이트 원칙("Emit the hint only when `CLAUDECODE` or `CLAUDE_CODE_CHILD_SESSION` is set, so it doesn't appear when a person runs your CLI directly", 카드 노트 12239 인용) — Claude Code 밖 출력 불변(기준 2) | tty만 보게 하면 CI 파이프 출력이 바뀌어요 — 그 때는 기준 2를 다시 정해요 |
| D-2 | 질문을 건너뛴 행동은 오늘과 같아요(조용한 거절·기본값) — 안내 줄만 더해요 | 기준 1은 "한 줄 안내로 대신"이고 묻기를 새로 막으라는 뜻이 아니에요(노트 12244: 세션 안에서는 이미 묻지 않아요) | 건너뛰지 않고 끝내게 하려면 기준 1의 문장을 다시 정해요 |
| D-3 | `language-setup`의 대화형 모드도 안내 대상이에요 | 기준 1의 "묻게 될 모든 명령" — 터미널에서는 네 질문을 프린트해요(`src/language.rs:629-634`, 노트 12244) | 빼려면 REQ-2의 목록에서 지워요 |

## Result

### 첫 구현과 AC 확인, 2026-12-02(UTC), head `91ea8d0991`, NeXT `b94a15c6a0` 머지, macOS

안내는 공용 도우미 하나와 호출 다섯 곳이에요. `declined_question_hint`(`src/progress.rs:205`)는 `CLAUDECODE` 또는 `CLAUDE_CODE_CHILD_SESSION`이 설정되고 비어 있지 않을 때만(공식 문서의 `[ -n "$CLAUDECODE" ]` 형태) stderr에 정확히 한 줄을 프린트해요: "This command skipped a question ({question}) because this Claude Code session has no terminal to ask in. Run this command yourself at a terminal to answer it." 부르는 곳은 두 progress 게이트(`ask_terminal_screen` `src/progress.rs:223`, `ask_terminal` `:259` — `moai update`와 `key-remove`가 쓰는 확인; 질문 문장은 stderr 스트림 언어를 따라요), `moai update` 모델 질문의 터미널 건너뛰기(`src/update.rs:3230` — 터미널 때문인 건너뛰기에만; 스크립트 실행과 이미 저장한 억제는 조용해요), 에이전트 파일 충돌 고르기(`src/update.rs:2911` — 스크립트 `--confirm` 적용 안에서도 나와요: digest가 적용 자체에 답하고 파일마다 질문에는 답하지 않아요), `key-remove`의 자체 초기 게이트(`src/ops/key_remove.rs:51` — 그 건너뛰기는 파이프에서 `ask_terminal`까지 닿지 않아요), `language-setup`의 대화형 진입(`src/language.rs:571` — 이 한 줄 뒤 동작은 그대로예요). 고친 커밋 `91ea8d0991`은 `progress.rs`·`update.rs`·`language.rs`·`src/ops/key_remove.rs`에 +55/-2예요.

- AC-1: met, 1 passed
- AC-2: met, 1 passed
- AC-3: met, 1 passed
- AC-4: met, 58 passed

- TDD 전 경로: 첫 RED는 `ce876b54ec`에서 `moai tdd red`로 기록했어요(슬롯 max 2: AC-1 필터 exit 100 test-failure, AC-2 exit 100, AC-3 exit 0). 그 RED head에서 locked 테스트 파일의 all-targets clippy가 `clippy::enum_variant_names`(`Session::ChildSession`)로 실패해서 사이클을 다시 열고(`moai tdd reopen`, 이유는 기록) 변형 이름을 `ChildOnly`로 바꿨어요(`4efe71d3bb`, 테스트 의미는 그대로). 바뀐 head `4efe71d3bb`에서 같은 세 필터로 RED를 다시 기록했어요(AC-1 exit 100, AC-2 exit 100, AC-3 exit 0). 고친 head `91ea8d0991`에서 `moai tdd green`이 세 필터 모두 exit 0이에요.
- AC-4 명령: `cargo nextest run --locked --offline --test headless_run_cli --test update_end_to_end_cli --test update_tux_golden` exit 0, `Summary [10.534s] 58 tests run: 58 passed, 0 skipped`.
- fmt·clippy: `cargo fmt --all` exit 0, `cargo clippy --lib --bins -- -D warnings` exit 0(프로덕션 편집). `cargo clippy --all-targets -- -D warnings`는 위 `ChildSession` lint를 잡은 검사예요(exit 101, 이름 바꾸기로 수리) — 바꾼 뒤에는 이 레인의 `check affected` 영수증이 돌려요.
- 카드 기준 1(테스트로 본 CLAUDECODE 설정 시 한 줄 안내)은 AC-1·AC-2의 증거로, 기준 2(Claude Code 밖 출력 불변)는 AC-3·AC-4의 증거로 충족돼요.
- 확인하지 않은 것: 실제 claude 세션(테스트는 임시 세계에서 실제 바이너리를 파이프 stdin으로 불러요), Windows·Linux 실행, 안내 문장의 한국어 출력(스트림 언어는 오늘 영어 전용이라 문장도 영어예요).
