---
id: SPEC-20261216-cli-help-complete
title: "CLI 도움말 완결성: 키·런처 예제와 명령 트리 옵션 설명·예시 가드"
status: draft
revision: 1
created: 2026-12-16
branch: spec/cli-help-complete-20261216
---

# CLI 도움말 완결성: 키·런처 예제와 명령 트리 옵션 설명·예시 가드

## Intent

이름 붙은 glm 키는 여러 개 저장해 프로젝트에 목록으로 묶어 실행마다 돌려 쓸 수 있지만(SPEC-20261209-glm-key-rotation), 그 흐름의 예제가 도움말에 없어 처음 쓰는 사람은 키 하나 저장법만 보게 돼요. 사용자 주문(2026-12-16, 리더 채팅)은 키 여러 개 저장·교차 사용 예제부터 넣고, 모든 명령의 빠진 옵션 설명과 예시를 잡는 가드와 조사를 내달렸어요. 읽는 사람은 터미널에서 `moai <command> --help`를 읽는 사람과, 도움말이 빠진 채로 자라지 않게 맞는 검증자예요.

## Docs

키 여러 개 흐름이 각 명령 도움말의 예시에 들어가요: `moai key-set glm --name glm-1 --prompt`와 `moai key-set glm --name glm-2 --prompt`로 둘을 저장하고, `moai key-use glm glm-1,glm-2`로 프로젝트에 순환을 묶고, `moai glm --key glm-2 -a`로 이번 실행만 다른 키를 써요. `--key` 설명은 묶인 목록의 순환(한 번 실행마다 다음 이름, 돌아가는 세션은 키를 바꾸지 않음)을 같이 말해요. 새 가드 테스트는 명령 트리의 모든 보이는 명령을 돌며 옵션 설명과 예시 유무를 검사하고, 지금 빠진 것은 이름 붙은 기준선 목록과 개수 상한으로 잠가요 — 빈 곳을 메우는 커밋은 목록에서 그 이름을 빼야 하고, 새로 빠진 곳은 테스트가 그 명령 이름으로 실패해요.

## Non-goals

- card·spec·check 등 하위 명령의 빈 예시를 실제로 채우기: 뒤의 슬라이스 카드가 목록에서 하나씩 빼는 방식으로 커밋에 보여요. 이 SPEC은 기준선에 남겨 두기만 해요.
- 상위 명령의 한국어 도움말 전면 이동(S6e 다음 슬라이스): 이 SPEC이 고치는 명령의 한국어 표 항목만 새 영문과 어긋나지 않게 함께 고쳐요.
- 도움말의 JSON 봉투·터미널 출력 계층 변경: 없어요. 도움말은 사람이 읽는 글이에요.
- 옵션 설명이 없는 곳을 실제로 메우기: 기준선 목록에 기록만 해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The help of `moai key-set` shall show examples that store two named glm keys, spelled `--name glm-1` and `--name glm-2`, beside the plain form.
- REQ-2: The help of `moai key-use` shall show an example that binds a comma-separated name list (`moai key-use glm glm-1,glm-2`) beside its single-name and `--clear` examples.
- REQ-3: The `--key` help that `moai cc` and `moai glm` show shall describe the project's bound list: each launch picks the next name, a running session keeps its key for its whole life, `--key` uses exactly the named key for that one launch and leaves the rotation untouched, and the claude host refuses the flag.
- REQ-4: The help of `moai cc` and `moai glm` shall each carry three examples, one of them a launch that names a key (`glm --key glm-2 -a`).
- REQ-5: The examples this SPEC adds shall carry key names only and no key value anywhere.
- REQ-6: A guard test shall enumerate every command word the rendered tree answers, from `moai help --all` and each top-level `--help`'s Commands section, and for every word's `--help` require description text on each rendered option and an `Examples:` section with at least one example.
- REQ-7: The guard shall hold the gaps it finds in named baseline lists pinned by exact set equality and by count caps, so a gap that a change fills leaves its list in the same commit and a new gap fails the test naming the word.
- REQ-8 (REQ-7): IF a change makes a baseline entry no longer hold, THEN the guard shall fail until that entry leaves the baseline in the same commit.
- REQ-9: The Korean help tables that carry an entry of a command whose English help this SPEC changes (`ABOUT_KO`, `LONG_ABOUT_KO`, `ARG_HELP_KO`) shall agree with the changed English text.
- REQ-10: The guard test shall run every process with a temporary HOME and touch no real vault and no user repository.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-5): the key-set examples store `glm-1` and `glm-2` and the key-use examples bind `glm-1,glm-2`, names only · verify: `cargo nextest run --locked --offline --bin moai key_examples`
- AC-2 (REQ-3, REQ-4): the `--key` help of `cc` and `glm` describes the rotation and each launcher shows three examples with one named-key launch · verify: `cargo nextest run --locked --offline --bin moai key_examples`
- AC-3 (REQ-6, REQ-7, REQ-8): the guard passes with the baseline lists exactly equal to the gaps it finds and the caps equal to the list lengths · verify: `cargo nextest run --locked --offline --test cli_help_completeness`
- AC-4 (REQ-9): the Korean entries of the changed commands carry the rotation words with the new English · verify: `cargo nextest run --locked --offline --bin moai the_moved_groups_read_korean` and the changed entries quoted in the Result
- AC-5: the existing help pins and the terminal walk stay green on the changed text · verify: the card check receipt of `moai card ci-check C-1112 --generation <g>` with `result=PASS`

## Scope

- write: `src/help.rs` — shared file, written in short through `moai card line-lease`
- write: `src/main.rs`
- write: `tests/cli_help_completeness.rs`
- write: `.moai/specs/SPEC-20261216-cli-help-complete/**`
- read-only: `src/ops/key_set.rs`, `src/ops/key_use.rs`, `src/ops/key_which.rs`, `src/ops/key_list.rs`, `src/ops/key_status.rs`, `src/ops/key_remove.rs`, `src/ops/key_import_plan.rs`, `src/ops/key_import_apply.rs`, `src/ops/keys_revert.rs`
- read-only: `tests/fixtures/help/` — golden files, touched through `card line-lease` only if the changed text moves them
- forbidden: `Cargo.toml`, `src/key_vault.rs`, `tests/key_rotation_cli.rs`, `docs-site/`

Notes on the scope, outside the path lines: the card's write scope holds the key ops and `tests/cli_success_terminal.rs` as write paths; this change only reads the key ops and expects no edit of the walk test. Examples stay within the existing per-command bound of one to three (`every_example_parses`).

## Plan

1. 계획(완료): src/help.rs의 EXAMPLES·ARG_HELP·ABOUT_KO·LONG_ABOUT_KO·ARG_HELP_KO 표와 main.rs의 clap 문서 주석, 기존 핀(every_command_has_examples, every_argument_is_described, every_example_parses — 상위 명령만)을 읽었어요. 빠진 곳은 하위 명령의 예시와 (있다면) 하위 옵션 설명이에요.
2. 이 SPEC을 커밋하고 `moai bundle check`로 등급을 읽어요. 2로 읽히면 구현 없이 `LANE-BLOCKED kind=decision` 노트로 멈춰요.
3. src/help.rs(line-lease): EXAMPLES의 key-set·key-use·cc·glm을 교체하고, ABOUT_KO key-use, LONG_ABOUT_KO key-use·key-status, ARG_HELP_KO의 `cc|glm` `key` 항목을 새 영문과 같은 뜻으로 고쳐요.
4. src/main.rs: LaunchOpts의 `--key` 문서 주석을 순환 설명으로 고치고, help_rules에 내용 핀 테스트(`key_examples_*`)를 더해요.
5. tests/cli_help_completeness.rs(신설): 열거(hlep --all + Commands 섹션)·스캔(옵션 설명·예시 절)·기준선 정확 일치·개수 상한·`MOAI_HELP_TABLE` 환경 변수가 걸 때 그룹별 요약표 출력. 먼저 빈 기준선으로 RED 실행해 빠짐 목록을 읽고, 그 목록으로 기준선과 상한을 채워 GREEN을 만들어요.
6. `cargo fmt --all` → clippy → AC-1~AC-3의 대상 테스트 → 커밋(line-lease 반납) → `moai card ci-check C-1112 --generation <g>` → READY(같은 라운드 LANE-DONE).

## Risks

- 가드가 clap이 렌더한 텍스트를 파싱해요: 옵션 설명의 두 모양(같은 줄·다음 줄)을 다 같은 규칙으로 읽게 하고, 파서가 깨지면 테스트가 명령 이름과 함께 실패해 원인이 보여요.
- 기준선의 정확 일치는 도움말을 함께 고치는 다른 카드와 겹치면 머지 시점에 어긋날 수 있어요: 넥스트플로우에서 lander가 join을 다시 검사해요.
- 기준 2의 "예시 3개 이상"과 `every_example_parses`의 명령당 1~3 상한이 같은 3에서 만나요: 네 개를 원하면 상한 개정이 필요하고, 이 SPEC은 3으로 충족해요.
- 도움말 문구를 고쳐 tests/fixtures/help 골든 파일이 움직일 수 있어요: 루트·`--all` 골든은 상위 명령의 예시·옵션을 담지 않아 움직이지 않을 것이고, 움직이면 line-lease로 함께 갱신해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 가드는 바이너리가 렌더한 `--help` 텍스트를 파싱해요 | 사람이 읽는 표면 그 자체를 검사하고, clap 트리는 bin 크레이트 안이라 통합 테스트에서 못 봐요 | 라이브러리가 트리 빌더를 공개하면 in-process 검사로 개정 |
| D-2 | 기준선 잠금은 정확 집합 일치 + 개수 상한의 이중이에요 | 정확 일치만이면 상한 개정 없이 목록이 늘어도 알 수 없고, 상한만이면 항목이 바뀌어도 알 수 없어요 | 부분 집합 검사로 완화(새 빠짐을 놓침) |
| D-3 | 예제와 핀은 키 이름(glm-1, glm-2)만 쓰고 값은 어디에도 안 써요 | 사용자 규칙(REQ-5, 카드 몸) | 없음(사용자 규칙) |
| D-4 | 예제 내용의 핀은 main.rs의 help_rules에, 열거 가드는 tests/에 둬요 | EXAMPLES의 기존 핀(every_example_parses)이 이미 help_rules에 있어 같은 자리예요 | 내용 핀을 tests로 옮김(bin 크레이트 트리가 필요할 때만 main.rs에 둠) |

## Interview

- Q1: 가드는 어디까지 돌아요? → A: `help --all`이 이름 대는 상위 명령과 각자 `--help`의 Commands 섹션이 이름 대는 하위까지, 사람에게 보이는 두 층이에요. 숨긴 명령·옵션은 렌더에 없어 검사 밖이고, 조사 노트에서 수와 사유를 적어요.
- Q2: 기준선에는 무엇이 남아요? → A: 지금 예시 절이 없는 하위 명령 전부(card·spec·check·bundle 등)와, RED 실행에서 나오는 설명 없는 렌더 옵션이 있으면 그 쌍이에요. 상위 명령은 기존 핀이 완결을 이미 잠갔어요.
- Q3: 예제 상한은? → A: 명령당 1~3(every_example_parses). key-set·key-use·glm은 3개로 재구성하고 cc도 3개로 채워요.

## Result

완료(2026-12-16, head b6231ad7cb14a863847f767a246ecee4088af1db + SPEC Result 커밋). 사용자 주문(2026-12-16, 리더 채팅, 결정 로그 375행)을 C-1112로 수행했어요.

바뀐 경로: src/help.rs(EXAMPLES의 key-set·key-use·key-status·key-remove·cc·glm, ABOUT_KO key-use, LONG_ABOUT_KO key-set·key-status·key-use, ARG_HELP_KO의 cc|glm key), src/main.rs(LaunchOpts의 --key 문서, help_rules의 key_examples_show_the_named_rotation 핀), src/ops/key_set.rs(본문과 --name 설명), tests/cli_help_completeness.rs(신설 가드), tests/fixtures/help/all{,-60,-80,-dumb}.txt(--key 문구가 움직인 4개).

검증(전부 이 세션이 heavy-slot에서 실행):
- `cargo nextest run --locked --offline --bin moai -E 'test(help) or test(example) or test(korean)' --test help_layout --test help_text_names_moai --test cli_help_completeness --test launcher_role_flags --test omp_launcher_removed --test shipped_text_never_runs_moai_cli` → 37 passed, 0 failed(2026-12-16 21:05 KST). key_examples_show_the_named_rotation, every_example_parses, the_moved_groups_read_korean_in_their_help, help_matches_its_goldens가 들어 있어요.
- `MOAI_HELP_TABLE=1 cargo nextest run --locked --offline --test cli_help_completeness --nocapture` → PASS(2026-12-16 21:05 KST). 조사 노트(note:1112:help-completeness-survey)의 그룹별 표와 기준선 수(107·3)가 같아요.
- `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0(2026-12-16 21:07 KST). `cargo fmt --all` 적용 후.
- 카드 체크는 GitHub에서: `moai card ci-check C-1112 --generation 2`의 영수증(최종 헤드, result=PASS, runner=actions-linux)이 READY의 증거예요.

기준 대응: AC-1·AC-2는 key_examples 핀, AC-3는 가드와 기준선·상한, AC-4는 the_moved_groups 핀과 바뀐 항목(ABOUT_KO key-use, LONG_ABOUT_KO key-set·key-status·key-use, ARG_HELP_KO cc|glm key), AC-5는 ci-check 영수증이어요.

남은 것: 없음. 뒤 슬라이스(C-1113의 card 하위 등)는 기준선 목록에서 이름을 빼는 커밋으로 진행해요.
