---
id: SPEC-20261203-land-installed-stale
title: "card land은 훅·가드 변경이 설치본보다 새로우면 installed_stale로 알리고, ledger 목록은 체크아웃에서 읽어요"
status: approved
revision: 2
created: 2026-12-03
branch: card/land-installed-stale-20261203
approval: {by: user, at: 2026-12-03, basis: "리더 결정 노트 12505: 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 ① 훅이나 가드를 고친 head를 랜딩할 때 설치본이 오래됐으면 installed_stale로 알리고 자동 설치는 하지 않는 것, ② check affected의 ledger 단계가 체크아웃의 src/check_fast.rs에서 목록을 읽고 읽지 못하면 상수로 물러나는 것을 담았어요. 승인 대상 digest는 작성자가 spec show로 확인한 이 개정 1의 값이에요.", digest: "sha256:f004a5001e72035f872c969be047d0159db5dca6de8e5fcd5c08d59011856194"}
---

# card land은 훅·가드 변경이 설치본보다 새로우면 installed_stale로 알리고, ledger 목록은 체크아웃에서 읽어요

## Intent

같은 원인의 두 증상이 세 번 반복됐어요. (1) 훅·가드 코드를 고친 head를 랜딩해도 설치된 `moai`(훅이 부르는 실행 파일)가 그보다 오래되면 새 가드가 아직 돌지 않아요 — 랜딩이 이를 알리지 않으면 레인은 옛 가드 위에서 일해요. (2) `check affected`의 ledger 단계는 시험 대상 목록을 자기 바이너리에 컴파일된 상수(`src/check_fast.rs`의 `LEDGER`)에서 읽고, 비교는 체크아웃의 트리에서 읽어요 — 바이너리가 트리보다 오래되면 목록의 이름이 트리에 없어 `rule_history_guard: no test target … fix the ledger list in src/check_fast.rs` 같은 거짓 실패가 나와요(C-676 조인 실측, 노트 12491). 이 SPEC은 (1)에 `installed_stale` 답 필드를 더하고, (2)는 ledger 목록을 체크아웃의 자기 소스 텍스트에서 읽게 해요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- 훅이나 가드 경로(`src/hook`, `src/ops/hook`, `src/go_hooks`, `src/ops/go_hooks` 아래)를 고친 head를 랜딩했는데 설치 링크의 버전이 실행 중인 빌드보다 오래되면, `card land` 답에 `installed_stale` 필드가 나와 두 버전을 이름해요.
- 예: 훅 코드를 고친 head를 랜딩했는데 설치 링크가 `4.2649.74`를 가리키고 실행 빌드가 `4.2649.75`면, 답에 `installed_stale`이 나와요.
- 그런 경로를 고치지 않은 랜딩, 또는 설치본이 같거나 더 새로운 랜딩에서는 필드가 나오지 않아요.
- `check affected`의 ledger 단계는 목록을 체크아웃의 `src/check_fast.rs` 텍스트에서 읽어요 — 바이너리가 트리보다 오래되어도 트리의 목록으로 트리를 판정해 거짓 실패가 사라져요.
- 속하는 개념: 랜딩 답의 상태 필드와 `check affected`의 ledger 단계.

## Non-goals

- 설치본의 자동 재설치나 버전 올림 — 알림만 해요(설치는 사용자 결정, CLAUDE.local.md의 C-704 규칙).
- `card land` 이외 명령(예: `check affected` 답 자체)에 `installed_stale`을 더하는 일.
- 목록을 데이터 파일으로 옮기는 일 — 체크아웃 텍스트 읽기로 충분해요(도구 렌더·원장 목록의 이중 유지를 만들지 않아요).
- octopus 머지나 `git merge --no-commit` 상태의 ledger 판정 변경.

## Requirements

- REQ-1: When a landing moves the integration branch onto a head whose changed files include a path under `src/hook`, `src/ops/hook`, `src/go_hooks`, or `src/ops/go_hooks`, `card land` shall judge the execution link's installed version under `home` against the running build · failure: none — a landing whose head touches none of the prefixes judges nothing.
- REQ-2 (REQ-1): IF that judgment names an installed version older than the running build, THEN `card land` shall add an `installed_stale` field to its answer naming the installed version and the running build.
- REQ-3 (REQ-2): IF the installed version is not older, THEN `card land` shall leave its answer without the field · failure: none — the negative of REQ-2's gate.
- REQ-4 (REQ-1): IF the landing's head touches none of the hook or guard prefixes, THEN the answer shall carry no `installed_stale` field whatever the versions are · failure: none — the field is keyed on REQ-1's trigger.
- REQ-5: The ledger step of `check affected` shall resolve its list of names from the working tree's own `src/check_fast.rs` text instead of the constant compiled into the binary · failure: none — when that text cannot be read, the compiled constant is used and the step's report names the running build beside the failure.
- REQ-6: The behavior of `card land` outside this SPEC's new field shall stay exactly as before · failure: none — the field is the only change to the command's answers.
- REQ-7: The behavior of the ledger step outside the list source shall stay exactly as before · failure: none — the swap of the list source is the only change to that step.

## Acceptance

- AC-1 (REQ-1, REQ-2): 임시 저장소에서 훅 경로(`src/hooks.rs` 아래)를 고친 head를 랜딩하고 설치 링크를 더 오래된 버전 폴더로 고정하면, land 답이 `installed_stale`(설치 버전과 실행 빌드 이름 포함)을 가져요. 이 테스트는 바꾸기 전에는 실패해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_installed_stale_cli::a_hook_or_guard_landing_names_the_stale_install)'`
- AC-2 (REQ-3, REQ-4): 같은 자리에서 훅 경로를 고치지 않은 head를 랜딩하거나 설치 링크가 실행 빌드와 같으면 답에 `installed_stale` 필드가 없어요. 고치기 전에도 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_installed_stale_cli::a_landing_without_the_hook_paths_or_a_fresh_install_carries_no_field)'`
- AC-3 (REQ-5): ledger 단계가 목록을 체크아웃의 `src/check_fast.rs` 텍스트에서 푸는 단위 시험이 통과해요 — 텍스트의 `Entry::Target` 이름 목록이 상수와 같고, 텍스트에서 이름을 지우면 그 이름이 missing이 되지 않아요 · verify: `cargo nextest run --locked --offline --lib -E 'test(check_fast::tests::the_ledger_names_come_from_the_tree_text)'`
- AC-4 (REQ-6, REQ-7): `card land`의 기존 거절·답과 ledger 단계의 기존 동작을 고정하는 기존 시험들이 통과해요 · verify: `cargo nextest run --locked --offline --test card --test check_fast_cli`
- AC-5 (REQ-1..REQ-7): 카드 영수증이 최종 head에서 통과해요 · verify: `moai check affected --card <base>..HEAD`

## Scope

- write: `src/card/land.rs`
- write: `src/check_fast.rs`
- write: `tests/card/main.rs`
- write: `tests/card/land_installed_stale_cli.rs`
- write: `tests/fixtures/land_boundary/` (랜딩 git 호출 목록의 golden — 새 읽기 호출 한 줄씩 추가)
- write: `.moai/specs/SPEC-20261203-land-installed-stale/`
- read-only: `src/update.rs`(`execution_link_version`), `src/headver.rs`(`compare`·`is_newer`), `src/lib.rs`(`BUILD_VERSION`), `src/gate.rs`(`TIER2_PREFIXES`), `src/landcore/mod.rs`(`changed_names_from_top`)
- forbidden: 설치본의 자동 재설치, `src/update.rs` 동작 변경, settings 파일

## Plan

1. (했어요) 코드 조사: land 답 조립 지점(land.rs:803-823), 설치 링크 버전 판독(update.rs:1219-1238, pub(crate), `--version` 실행 없음), headver 비교(update.rs:1571-1572가 쓰는 짝), 훅/가드 접두어 집합(gate.rs TIER2_PREFIXES), ledger 목록 상수(check_fast.rs:29-45)와 트리 비교(check_fast.rs:84-93, 181-192).
2. 승인 뒤: AC-1..AC-3의 Rust 시험을 `tests/card/land_installed_stale_cli.rs`(신규, tests/card/main.rs에 모듈 등록)에 넣고 바꾸기 전 실패(AC-2·AC-4는 통과)를 기록해요.
3. `land_inner`의 답 조립에 REQ-1의 조건부 필드를 더해요(변경 경로는 `changed_names_from_top`, 버전 비교는 `execution_link_version` + `headver::compare`).
4. `check_fast.rs`의 ledger 단계가 목록을 체크아웃 텍스트에서 파싱하게 하고, 텍스트를 못 읽으면 상수로 물러나며 그때 실행 빌드를 이름해요.
5. `moai tdd` 사이클, `moai check affected --card`, SPEC Result.

## Risks

- 실행 링크가 없는 설치 형태( PATH 설치)에서는 `execution_link_version`이 None을 내요 — 그때는 installed_stale을 내지 않아요(알림의 근거가 없음). 이 경계는 시험이 고정해요.
- `changed_names_from_top`은 standing이 OnTip일 때만 계산되므로 배치 사전검토 답에는 필드가 안 나올 수 있어요 — 기준 1의 문언(랜딩 답)과 일치하는 한계로 Result에 기록해요.
- 체크아웃 텍스트 파싱은 `Entry::Target("이름")`·`Entry::Module("이름")` 줄의 단순 스캔이라 형식이 바뀌면 목록이 비어요 — 그때는 컴파일 상수로 물러나고(REQ-3 failure 절) 시험이 빈 파싱을 거절해요.
- 실제 설치본 대조는 시험 환경에서 가짜 버전 폴더로 대체해요 — 실제 설치본 대조는 확인하지 않아요.

## Interview

- none: 방향과 범위는 리더 dispatch(2026-12-03, 노트 12491 포함)가 정했고 레인은 그 위에 설계를 세웠어요; 승인 질문은 초안 확정 뒤 리더 경로로 올라가요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 훅·가드 경로 집합은 `src/hook`, `src/ops/hook`, `src/go_hooks`, `src/ops/go_hooks` 접두어예요 | 설치된 훅이 부르는 게 설치본 `moai`(src/hooks.rs HOOK_BINARY)이므로 이 네 접두어가 훅·가드 동작의 실제 몸통이에요; gate.rs의 전체 TIER2_PREFIXES는 층 계산용이라 알림 용도로는 넓어요 | 집합을 넓히는 개정 |
| D-2 | 설치 버전은 실행 링크 폴더 이름(`update::execution_link_version(home)`)으로 읽어요 | update.rs 문서가 "절대 `--version`을 실행하지 않는다"고 보증하는 유일한 판독기예요 | PATH 실행 대조로 바꾸는 개정 |
| D-3 | ledger 목록은 체크아웃 텍스트 파싱으로 읽고, 못 읽으면 컴파일 상수로 물러나 그때 실행 빌드를 이름해요 | 노트 12491의 제안("알리거나 트리에서 읽게") 중 트리-읽기가 거짓 실패를 근본으로 지워요; 물러남은 fail-closed예요 | 상수 유지 + 알림만 하는 개정 |

## Result

- AC-1: met — RED `a85a8bc9a6`에서 `cargo nextest run --locked --offline --test card -E 'test(land_installed_stale_cli::a_hook_or_guard_landing_names_the_stale_install)'`이 실패(test-failure, moai tdd red 기록)하고, 구현 커밋 `2728cae051`에서 같은 명령이 통과해요. 임시 저장소+임시 HOME(실행 링크 `0.2601.1`)에서 `src/hooks.rs`를 고친 head의 랜딩 답이 `installed_stale` = `{"installed":"0.2601.1","running":<실행 빌드>}`를 갖고 답 전체에 한 번 나오는 것을 시험이 고정해요.
- AC-2: met — `cargo nextest run --locked --offline --test card -E 'test(land_installed_stale_cli::a_landing_without_the_hook_paths_or_a_fresh_install_carries_no_field)'` 통과. (훅 경로 없음 + 오래된 설치)와 (훅 경로 있음 + 실행 빌드와 같은 설치) 두 경우 모두 필드 없이 랜딩돼요. 이 시험은 구현 전에도 통과했어요(RED 기록의 병렬 확인).
- AC-3: met — `cargo nextest run --locked --offline --lib -E 'test(check_fast::tests::the_ledger_names_come_from_the_tree_text)'` 통과: 이 저장소의 실제 `src/check_fast.rs` 파싱이 컴파일 상수와 같고, 항목 하나를 지운 텍스트는 그 이름을 missing으로 보고하지 않아요. 가드 시험 `the_ledger_step_reads_the_tree_list_and_names_the_build_on_a_fallback`도 통과: 트리 텍스트만 있는 체크아웃은 깨끗한 heavy 실행을 계획하고, 텍스트가 없으면 상수로 물러나 실패 줄이 실행 빌드를 이름해요.
- AC-4: met — `cargo nextest run --locked --offline --test card --test check_fast_cli` 전체 1809/1809 통과(809.3초, exit 0; card + check_fast_cli 타깃 전체). 이 실행 이후 랜딩 경계 golden 두 개가 새 읽기 호출을 반영해 재생성됐어요(순수 추가 5줄, 삭제·순서 변경 없음 — `target/c704/golden-diff.txt`), 상태 폴더 리터럴 검사는 allow 행과 영역 단어 `land` 추가로 통과하고, 최종 head의 영수증(AC-5)이 두 타깃을 다시 전부 실행해 같은 결과를 내요.
- AC-5: met — 카드가 제출하는 head(바로 이 커밋)에서 `moai check affected --card 418a3b062ee2d3b2c5ae11cd886bb6f15ab2da3d..HEAD`가 PASS예요(전체 선택, 사유: 감사 바닥 `src/card/land.rs`; 요약 줄과 단계별 종료 코드는 카드 READY 영수증에 있어요).

한계 기록: 배치 사전검토 답은 쓰기 전에 일찍 돌아가므로 `installed_stale`을 갖지 않아요(Risks의 문언대로). 뮤턴트 5개(필드 억제·접두어 상수화·버전 비교 제거·트리 읽기 비활성화·상수 폴백 제거)가 전부 대응 시험으로 죽었어요(exit 100; `target/c704/guard-mutants.txt`).
