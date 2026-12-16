---
id: SPEC-20261216-card-help-examples
title: "moai card 하위 명령 도움말의 예시 절과 옵션 설명"
status: approved
revision: 1
created: 2026-12-16
approval: {by: user, at: 2026-12-17, basis: "모두 진행(보드 답변), 리더 노트 15540", digest: "sha256:74ada39da92e2d1d7b4a2e688b5079d2dde95fc5607bda9bdb459fffe545d476"}
---

# moai card 하위 명령 도움말의 예시 절과 옵션 설명

## Intent

사용자 지시(2026-12-16, 리더 채팅: "빠진 옵션이 없도록 cli 모든 명령어 조사해서 help 강화 하고 사용 예제를 추가해라")를 카드 C-1113이 옮겨요. `moai card`의 모든 하위 명령 도움말에 실제로 쓰는 예시 절을 더하고, 옵션 설명이 빠진 곳을 채워요. 도움말만 바꾸고 명령의 동작·JSON 틀·종료 코드는 그대로예요.

## Docs

`moai card <하위 명령> --help`가 `Examples:` 절을 보여 주고, 예시는 흐름의 순서(take → check → note → ci-check → criterion → submit → land·land-batch·land-queue → finish)를 따라가요. `--generation`·`--head`·`--resolve-tree` 같은 헷갈리기 쉬운 옵션은 언제 쓰는지 한 문장을 가져요. 새 검사 테스트가 모든 하위 명령을 돌아 이 두 가지를 고정해요.

## Requirements

- REQ-1: Every `moai card` subcommand's long help shall carry an `Examples:` section with at least one example invocation.
- REQ-2: Every option line of every `moai card` subcommand's `Options:` block shall carry description text.
- REQ-3 (REQ-1): The examples shall follow the flow order take → check → note → ci-check → criterion → submit → land.
- REQ-4 (REQ-1): The `--generation`, `--head` and `--resolve-tree` option descriptions shall each say when to use the option.
- REQ-5: The change shall be help text only.
- REQ-6 (REQ-5): IF the help of a command changes, THEN the command's name, behavior, JSON envelope and exit codes shall stay as they are.

## Acceptance

- AC-1 (REQ-1): 모든 하위 명령이 예시 절을 보여 줘요(모두 돌아 검사하는 테스트) · verify: `cargo test --locked --offline --test card card_help_cli::every_card_subcommand_help_shows_examples`
- AC-2 (REQ-2): 모든 옵션 줄에 설명이 있어요 · verify: `cargo test --locked --offline --test card card_help_cli::every_card_subcommand_option_has_a_description`
- AC-3 (REQ-5): 기존 card 테스트 전부 통과 · verify: `cargo test --locked --offline --test card`
- AC-4: card 체크가 result=PASS예요 · verify: `moai card ci-check C-1113 --generation 1`

## Scope

- write: `src/ops/card.rs`
- write: `tests/card/card_help_cli.rs`
- write: `tests/card/main.rs`
- write: `.moai/specs/SPEC-20261216-card-help-examples/`

`src/ops/card.rs` and `src/help.rs` are shared files of the profile: the help edits ran under `card line-lease`. The help goldens (`tests/fixtures/help/*.txt`) needed no change: the root help and `help --all` list commands, not options.

## Plan

1. 새 검사 테스트(`tests/card/card_help_cli.rs`)를 먼저 써요(적색: 예시 절 부재).
2. `src/ops/card.rs`의 도움말 문서 주석에 예시 절과 옵션 설명을 채워요(line-lease).
3. 영역 배치 게이트가 요구하면 테스트를 `tests/card/` 모듈로 옮겨요(C-1103 결정 선례).
4. 도움말 골든을 다시 만들고 바뀐 것이 없음을 확인해요.
5. 카드 체크(GitHub `card ci-check`)로 READY해요.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 승인(2026-12-17, 사용자의 "모두 진행" 보드 답변. 리더 노트 15540).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 검사 테스트는 `tests/card/` 모듈로 둬요. | test_area_layout의 영역 배치(C-1103 리더 결정 노트 15363 선례) | 최상위 두는 길(게이트 목록 확장) |
| D-2 | 예시의 플래그는 그 명령의 실제 옵션이어야 하고, 임시 HOME에서 실행해 usage error 0을 확인해요. | 테스트의 unknown 검사 + 예시 68개 실행 검사 | 실행 확인 빼기 |
| D-3 | 도움말 골든은 건드리지 않아요. | 루트·`help --all`은 명령 목록만 담아 이번 변경이 닿지 않아요 | 골든 재생성 |

## Result

아직 없음. 검증 뒤 채워요.
