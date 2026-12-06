---
id: SPEC-20261206-cheap-checks-first
title: "가벼운 검사는 순서표 자리를 잡기 전에 끝내고, 커밋 때 거르고, Rust가 안 바뀌면 무거운 단계를 빼요"
status: approved
revision: 1
created: 2026-12-06
approval: {by: user, at: 2026-12-06, basis: "리더 USER-DECISION 노트 13193(AskUserQuestion, 17:04 KST): 추천대로 승인, Q0 승인, Q1~Q6 A. 결정 기록 17:04 KST 줄과 같음. 옮겨 적기는 노트 13094 방식(작성 레인이 옮겨 적기). 작성 레인이 digest를 다시 읽어 같은지 확인", digest: "sha256:504d4e42ecd7f7fa8f8d1fd8c5c750f72cd6b64e4d69e2e1f06437f5ee69638d"}
---

# 가벼운 검사는 순서표 자리를 잡기 전에 끝내고, 커밋 때 거르고, Rust가 안 바뀌면 무거운 단계를 빼요

## Intent

`check affected` 는 가벼운 단계(fmt, 트레일러, 표 검사)가 실패할 범위에서도 먼저 무거운 실행 자리를 기다려요. 트레일러 오류는 커밋 때가 아니라 체크 때 알게 돼요. Rust 파일이 안 바뀐 카드 범위도 clippy 와 단위 테스트를 돌려요. 가드는 약하게 하지 않고, 이미 있는 검사를 앞으로 당기고 필요 없는 무거운 단계만 빼요. 랜딩 체크는 그대로예요.

## Docs

가벼운 검사가 실패하면 `check affected` 는 실행 자리를 요청하지 않고 그 단계 이름으로 끝나요. `spec/` 브랜치에서 `Moai-Spec` 이 없는 커밋 메시지는 커밋 때 거절되고, `check fast` 도 트레일러를 판정해요. Rust 경로가 안 바뀐 범위의 `--card` 체크는 clippy 와 단위 테스트를 빼고 나머지를 그대로 돌려요.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 열린 선택은 `## Decisions` 와 카드의 결정 노트에 있어요.

## Non-goals

- 테스트 단위의 시간 제한과 테스트 묶음 순서. 다른 SPEC(`spec/test-split-20261206`)이 맡아요.
- 실행 자리 나누기와 `--max` 규칙(다른 SPEC `spec/slot-share-20261206`), 같은 범위 재실행 결과 재사용(다른 카드).
- 랜딩 체크(`card land-batch`, `--full`, 맨 몸의 전체 체크)가 도는 단계 바꾸기.
- 같은 트리에서 이미 통과한 무거운 단계를 건너뛰기.

## Risks

- 같은 함수 `run_measured` 와 `hold_slot` 을 다른 레인(테스트 묶음, 자리 나누기, 재사용)이 고쳐요. 먼저 랜딩된 쪽의 tip 을 머지한 뒤 고쳐요.
- 커밋 메시지 검사가 병합 메시지까지 거절하면 레인의 join 병합이 막혀요. 병합 중(`MERGE_HEAD`)은 이 규칙을 적용하지 않아요.
- Rust 가 안 바뀐 범위에서 `--lib`·`--bin` 을 빼면 `--test` 가 하나도 없는 실행이 모든 테스트를 고를 수 있어요. 빈 선택은 단계를 빼요. `cargo nextest` 가 빈 선택에서 내는 종료 코드는 아직 문서로 확인하지 않았어요.
- `check_flaky` 가 다시 도는 경로(`Moved`)의 대체 필터가 단위 테스트를 되돌릴 수 있어요.
- 커밋 훅은 설치된 `moai` 를 불러요. 새 빌드가 설치되기 전에는 효과가 없어요.
- 재사용 결과를 자리 요청 전에 돌려주면 한 번 `cargo nextest --version` 을 부르는 일이 생겨요. 기록이 없는 처음 실행은 그 일을 하지 않아요.

## Requirements

- REQ-1: When `check affected` runs a plan that has a heavy step, the command shall run every cheap step before it asks for a heavy-slot seat.
- REQ-2 (REQ-1): IF a cheap step fails and `--keep-going` is not set, THEN the command shall end with `stopped_at` naming that step and without a `heavy-slot.log`, a slot record or a runner probe.
- REQ-3: When a passed record of the same inputs exists and every cheap step passed, the command shall answer from the record before it asks for a heavy-slot seat. · failure: none — 기록을 못 읽으면 기록이 없는 것으로 보고 지금처럼 자리를 요청해요
- REQ-4: When the commit-msg scan judges a draft on a `spec/` branch, the scan shall refuse a draft without a `Moai-Spec` trailer and name the SPEC id read from the branch.
- REQ-5 (REQ-4): IF the draft is judged outside a git repository, on another branch, or while a merge is in progress, THEN the scan shall apply no `Moai-Spec` rule.
- REQ-6: When `check fast` plans a range, it shall include the `trailers` step with the same findings `check affected` uses, listed only when a finding fails. · failure: none — 판정이 실패하면 그 단계가 실패로 나오고, 깨끗하면 단계가 보이지 않아요
- REQ-7: When `check affected --card` runs over a range that changes no Rust path, the plan shall hold no `clippy` step and no library or binary unit-test selection. · failure: none — 변경 경로를 못 읽으면 지금처럼 모든 단계를 계획해요
- REQ-8: When `card land-batch`, `--full` or a bare full check plans a range, the plan shall keep every step it has today. · failure: none — 이 요구는 바뀌지 않는 것을 정해요

## Decisions

- D-1: 커밋 훅의 `Moai-Spec` 검사는 이미 사용자가 승인한 다른 SPEC(`SPEC-20261204-trailer-check-commit-msg`)의 규칙과 같은 것이고, 이 SPEC 이 규칙을 다시 적어 승인을 받아요. 그 카드의 남은 일은 이 카드가 맡고 리더가 그 카드를 풀어요. 다른 선택: 그 카드에 두고 여기서는 `check fast` 만.
- D-2: 시간 제한은 이 SPEC 에서 빼요. 테스트 묶음 SPEC 이 목록의 느린 테스트에 제한을 넣고, 목록 밖 테스트의 안전 한도는 그 레인에 부탁해요. 다른 선택: 그 SPEC 이 랜딩된 뒤 여기서 안전 한도를 넣기.
- D-3: Rust 경로가 안 바뀐 범위는 clippy 와 단위 테스트만 빼요. 표 검사, 스캔, 선택된 `--test` 는 그대로 돌아요. 감사 바닥 경로(문서 등)가 바뀌어 선택이 넓어지는 일은 그대로예요. 다른 선택: 비-Rust 바닥 경로도 좁은 선택 유지(가드를 약하게 해서 권하지 않아요).
- D-4: 재사용 기록이 있을 때만 `cargo nextest --version` 으로 실행기를 한 번 확인하고, 통과 기록이 있으면 자리 요청 없이 답해요. 다른 선택: 항상 자리를 먼저 요청(지금 규칙).
- D-5: 커밋 메시지 검사는 `spec/` 브랜치의 `Moai-Spec` 과 값의 모양만 봐요. `Moai-Session` 은 범위 검사도 실패로 치지 않으니 요구하지 않아요. 다른 선택: 세 트레일러 모두 요구.
- D-6: `check fast` 는 가벼운 단계를 모두 돌린 뒤 ledger 단계에서 자리를 요청하는 지금 방식을 유지하고 트레일러만 더해요. 다른 선택: 가벼운 단계가 실패하면 ledger 단계 전에 멈추기.
- D-7: 테스트 묶음과 자리 나누기 SPEC 의 레인이 먼저 랜딩하면 그 tip 을 머지한 뒤 이어서 고쳐요. 다른 선택: 이 SPEC 이 먼저 랜딩.

## Acceptance

- AC-1 (REQ-1, REQ-2): fmt 가 실패하는 범위와 `spec/` 브랜치에서 `Moai-Spec` 이 없는 범위의 `check affected` 는 `heavy-slot.log` 도 슬롯 기록도 만들지 않고 그 단계 이름으로 끝나요 · verify: `cargo nextest run --locked --offline --test check_affected_modes_cli cheap_first_`
- AC-2 (REQ-3): 통과 기록이 있는 범위는 자리 요청 없이 기록으로 답하고, 기록이 없는 처음 실행에서 자리가 거절되면 `cargo fmt` 밖의 cargo 를 시작하지 않아요 · verify: `cargo nextest run --locked --offline --test check_affected_modes_cli cheap_first_reuse_`
- AC-3 (REQ-4, REQ-5): 임시 저장소의 `spec/x` 브랜치에서 `Moai-Spec` 없는 초안은 거절되며 SPEC id 를 알려 주고, 있으면 통과해요. 병합 메시지, 다른 브랜치, git 밖은 통과해요 · verify: `cargo nextest run --locked --offline --test card commit_msg_draft_`
- AC-4 (REQ-6): `Moai-Spec` 이 없는 커밋이 있는 `spec/` 범위의 `check fast` 는 실패하는 `trailers` 단계를 보이고, 깨끗한 범위는 그 단계를 보이지 않아요 · verify: `cargo nextest run --locked --offline --test check_fast_cli check_fast_trailers_`
- AC-5 (REQ-7): 문서만 바뀐 범위의 `--card --list` 에 `clippy`, `--lib`, `--bin` 이 없고, `.rs` 가 바뀐 범위는 그대로 가져요 · verify: `cargo nextest run --locked --offline --test check_affected_selection card_without_rust_`
- AC-6 (REQ-8): 전체 선택의 `--list` 와 랜딩이 쓰는 옵션은 문서만 바뀐 범위에서도 `clippy` 와 단위 테스트를 그대로 가져요 · verify: `cargo nextest run --locked --offline --test check_affected_selection landing_keeps_`
- AC-7 (REQ-1, REQ-4, REQ-6): 기존 자리·트레일러·빠른 검사 테스트가 약해지지 않고 통과해요 · verify: `cargo nextest run --locked --offline --test check_affected_one_slot --test check_affected_trailers --test check_fast_cli`

## Scope

- write: `.moai/specs/SPEC-20261206-cheap-checks-first/`
- write: `src/check_affected.rs`
- write: `src/check_affected/windows.rs`
- write: `src/check_fast.rs`
- write: `src/check_flaky.rs`
- write: `src/trailers.rs`
- write: `src/ops/trailer_check.rs`
- write: `tests/check_affected_modes_cli.rs`
- write: `tests/check_affected_selection.rs`
- write: `tests/check_affected_one_slot.rs`
- write: `tests/check_affected_trailers.rs`
- write: `tests/check_fast_cli.rs`
- write: `tests/card/trailer_check_cli.rs`

## Plan

이 SPEC 은 다음 문장을 바꿔요: `check affected` 가 무거운 단계 전에 자리를 먼저 요청하던 순서, 커밋 메시지 검사가 `Moai-Spec` 을 안 보던 것, 카드 체크가 Rust 변경이 없어도 clippy 와 단위 테스트를 돌리던 것.

1. 승인: 이 SPEC 을 사용자가 승인한 뒤에 코드를 써요. 승인은 작성 레인이 리더의 결정 노트를 옮겨 적어요.
2. 순서(REQ-1~3): 실패하는 테스트 → `run_measured` 에서 자리 요청을 첫 무거운 단계 앞으로 늦추기 → 재사용 답을 그 앞에서 하기.
3. 커밋 검사(REQ-4~5): 초안 하나를 같은 규칙으로 판정하는 함수 → 훅이 쓰는 `trailer-check` 에 저장소 폴더 전달.
4. `check fast`(REQ-6): `trailers_step` 을 공유해 `plan` 에 더하기.
5. Rust 변경 없음(REQ-7~8): 계획 함수에서 `--card` 요청이고 Rust 경로가 없을 때만 clippy 와 단위 테스트 선택을 빼기. 빈 선택은 테스트 단계를 빼기. `windows.rs` 는 `rust_path` 를 `pub(super)` 로 여는 것만.
6. 위험 경로: 임시 저장소에서 fmt 가 실패하는 범위와 트레일러 없는 커밋을 앞뒤로 돌려 READY 에 싣고, 자리를 다른 프로세스가 쥔 상태에서 걸린 시간을 앞뒤로 재요. 새 가드 테스트마다 `guard-mutant:` 한 줄이에요.
7. 랜딩 뒤 리더가 새 빌드를 설치해야 커밋 훅이 이 규칙을 써요.

## Result

- base `f42501cebc39975ebfeb35a384a238e3771016f7`, 코드 커밋 5개: `bfcc0815b0`(REQ-1~3), `8554bde7fb`(REQ-4~6), `34b02fd6be`(REQ-7~8), `5774aad7a9`(가짜 PASS 고침), `b54aeb3f6f`(가드와 테스트 후속 고침).
- 바뀐 경로: `src/check_affected.rs`, `src/check_affected/windows.rs`(`rust_path` 를 `pub(super)` 로만 염), `src/check_fast.rs`, `src/trailers.rs`, `src/ops/trailer_check.rs`, `tests/check_affected_modes_cli.rs`, `tests/check_affected_selection.rs`, `tests/check_fast_cli.rs`, `tests/card/trailer_check_cli.rs`, `tests/repo_scans_table.rs`. 마지막 파일은 `FILE_READ_EXEMPT` 표의 한 줄만 넓혔고, 카드 범위를 이유와 함께 넓혀서(`card scope`, 겹침 없음) 고쳤어요. 이 SPEC 의 `## Scope` 줄은 바꾸지 않았어요.
- 바뀐 동작: (REQ-1~3) `check affected` 는 가벼운 단계를 모두 끝낸 뒤에 실행 자리를 요청해요. 가벼운 단계가 실패하면 자리 요청, 슬롯 기록, 실행기 확인 없이 끝나요. 같은 입력의 통과 기록이 있으면 자리 요청 전에 기록으로 답하고, 기록이 있는 실행만 먼저 실행기를 확인해요. (REQ-4, 5) 커밋 메시지 초안 검사(`moai trailer-check --message-file`)가 `--dir` 의 저장소를 읽고, `spec/` 브랜치에서 유효한 `Moai-Spec` 이 하나 없는 초안을 실패로 판정해요(`missing_spec`, `malformed_spec`, SPEC id 는 브랜치에서 읽음). 저장소 밖, 다른 브랜치, 분리된 HEAD, 병합 중에는 이 규칙이 없어요. (REQ-6) `check fast` 는 판정이 실패할 때만 `trailers` 단계를 보여요. (REQ-7) Rust 경로가 없는 범위의 `--card` 는 clippy 와 `--lib`·`--bin` 선택을 계획하지 않고, 선택된 테스트가 없으면 테스트 단계도 계획하지 않아요. (REQ-8) 맨 몸, `--lane`, `--full`, 랜딩 체크(`wide_options`)는 그대로예요.
- AC-1: met — `cargo nextest run --locked --offline --test check_affected_modes_cli cheap_first_` 5개 통과(Acceptance 에 적힌 대로 실행).
- AC-2: met — `cargo nextest run --locked --offline --test check_affected_modes_cli cheap_first_reuse_` 3개 통과(Acceptance 에 적힌 대로 실행).
- AC-3: met — `cargo nextest run --locked --offline --test card commit_msg_draft_` 5개 통과. 커밋 훅(`git commit`)을 거치는 실행은 not_run 이에요(아래 위험 경로 참고).
- AC-4: met — `cargo nextest run --locked --offline --test check_fast_cli check_fast_trailers_` 2개 통과.
- AC-5: met — `cargo nextest run --locked --offline --test check_affected_selection card_without_rust_` 2개 통과.
- AC-6: met — `cargo nextest run --locked --offline --test check_affected_selection landing_keeps_` 1개 통과.
- AC-7: met — `--test check_affected_one_slot --test check_affected_trailers --test check_fast_cli` 21개 통과(테스트 픽스처를 고친 뒤). 단언은 약해지지 않았어요.
- 그 밖의 검사: `cargo fmt --all` 종료 코드 0 다음 `cargo fmt --all -- --check` 종료 코드 0, `cargo build --locked --offline --bin moai` 종료 코드 0, lib `check_affected::tests::` 59개 통과, `--test repo_scans_table` 34개 통과, 더 넓은 lib 묶음 122개 통과. 이 숫자는 검증 하위 에이전트가 무거운 단계 자리 아래서 돌린 결과이고, 부모 세션은 그 보고와 diff 를 읽었으며 직접 다시 돌리지 않았어요.
- 검증 중 찾아서 고친 것: (1) `--keep-going` 에서 실패한 가벼운 단계가 자리를 쥔 채 실행기 확인까지 가고, fmt 가 실패했는데 일치하는 통과 기록이 `result=PASS` 로 답했어요. 기록은 실패한 단계가 없을 때만 답하게 고쳤어요(`5774aad7a9`, 고침이 없으면 실패하는 테스트 추가). (2) `tests/check_fast_cli.rs` 의 `a_failed_ledger_step_stops_clippy_and_test` 는 문서만 바뀐 카드 범위에 clippy 와 test 가 있다고 가정했어요. 픽스처가 `src/lib.rs` 를 바꾸게 했고(REQ-7 의 결과) 단언은 그대로예요. (3) 초안 검사에 같은 저장소 밖 경우를 끝내는 가드가 둘 있었어요(동등 뮤턴트, 종료 코드 0). 하나만 남겼어요. (4) `tests/check_affected_selection.rs` 의 표 줄을 넓혔어요(새 줄을 넣으면 같은 파일이 두 번 나와요).
- 위험 경로(`target/c814/danger` 의 임시 저장소, git init 을 먼저 하고 임시 HOME, 앞 = 설치된 `moai 4.2649.90-dev`, 뒤 = `target/debug/moai`): (a) 다른 프로세스가 하나뿐인 자리를 쥔 상태에서 fmt 가 실패하는 범위: 앞 37초, `stopped_at` fmt, `heavy-slot.log` 있음, `waiting 1 of 1 for 1 slot(s)`. 뒤 0초, `stopped_at` fmt, `heavy-slot.log` 없음, clippy 와 test 는 건너뜀. (b) `spec/` 브랜치에서 트레일러 없는 초안: 앞 종료 코드 0(통과), 뒤 종료 코드 1 `missing_spec`(`moai trailers --spec SPEC-20261206-danger` 를 알려 줘요). 트레일러가 있으면 종료 코드 0, `main` 에서 트레일러가 없어도 종료 코드 0. (b) 는 `moai trailer-check --dir <repo> --message-file <draft>` 를 직접 불러 확인했어요. 하네스가 `PATH=... git commit`(PATH 를 정하는 명령)을 거절해서 커밋 훅 경로 자체는 not_run 이에요.
- 가드 뮤턴트(tier 2): 17줄, 모두 종료 코드 100(`target/c814/mutants.txt`, READY 노트와 `card submit --mutants` 에 실려요). 동등 뮤턴트 1개(종료 코드 0)는 중복 가드를 지워서 고쳤어요.
- 이 SPEC 에 포함되지 않은 것: 시간 제한은 D-2 에 따라 테스트 묶음 SPEC 의 레인이 맡아요. 그 레인이 리더에게 빠른 묶음의 안전 한도에 SPEC 개정이 필요하다고 알릴 거예요. 카드 기준 4번은 D-2 에 따라 그쪽으로 옮겨요.
- 절차 메모: 슬라이스 2와 3 은 리더의 2026-12-06 20:15 KST 부하 순서 때문에 cargo 없이 먼저 커밋했고 이번 턴에서야 검증했어요. `windows.rs` 의 `pub(super)` 는 `card check` 직전에 고쳤고(바로 뒤 `allowed: true`) 예약 임대가 턴 중에 끝나서 보유자가 `card renew` 로 갱신했어요. 하위 에이전트의 첫 실행은 끝난 임대에서 멈췄고 우회하지 않았어요.
- 남은 일: `check affected --card` 영수증은 READY 노트에 채워요(이 줄을 쓸 때는 not_run). 랜딩 뒤 리더가 새 빌드를 설치해야 커밋 훅이 새 규칙을 써요.
