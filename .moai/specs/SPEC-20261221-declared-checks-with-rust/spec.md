---
id: SPEC-20261221-declared-checks-with-rust
title: "선언한 체크는 .rs 파일이 있어도 돌아요: 루트 Cargo.toml이 없으면 선언한 체크만, 둘 다 있으면 둘 다"
status: approved
revision: 1
created: 2026-12-21
branch: spec/declared-checks-with-rust-20261222
approval: {by: user, at: 2026-12-21, basis: "승인 (Recommended)", digest: "sha256:1d4f1e764e0d4687c166d0dcbeede0838deca651fc7b2a5ad61274119c91d9d5"}
---

# 선언한 체크는 .rs 파일이 있어도 돌아요

## Intent

GitHub #3270(zellycloud, 4.2651.2)과 카드 C-1165예요. 프로필 `.moai/project.yaml`의 `checks`를 선언했는데도, 저장소가 `.rs` 파일을 하나라도 추적하면 `moai check affected`가 그 체크를 읽지 않아요. `read_stack`(`src/check_affected.rs`)이 루트 `Cargo.toml`이나 추적된 `.rs` 하나로 저장소를 Rust로 정하고, 그러면 cargo 단계만 계획해서 선언한 체크를 말없이 버려요. 그 결과 PASS가 선언한 체크 없이 나올 수 있어요. 이 명령은 `card submit`의 READY, `card ci-check`, 후보·랜딩 워크플로, 단일·조인·배치 랜딩이 모두 부르는 체크 게이트라서 tier 2예요.

이 SPEC은 판정을 이렇게 바꿔요.

| 저장소 | 체크 |
| --- | --- |
| 루트 `Cargo.toml` 있음 + 읽을 수 있는 `checks` | cargo 단계 다음에 선언한 체크 (둘 다) |
| 루트 `Cargo.toml` 있음 + `checks` 없음 | cargo 단계만 (지금과 같음) |
| 루트 `Cargo.toml` 없음 + 읽을 수 있는 `checks` | 선언한 체크만. `.rs`가 추적돼도 같아요 |
| 루트 `Cargo.toml` 없음 + `checks` 없음 + 추적된 `.rs` 또는 git이 답하지 못함 | cargo 단계만 (지금과 같음) |
| 그 밖 | 아무것도 검증하지 못했어요: `not_run` (지금과 같음) |

이 SPEC은 SPEC-20261125-check-affected-non-rust의 REQ-1, REQ-5와 D-1을 대신해요. 그 SPEC은 혼합 저장소를 범위 밖에 두었고, 이 SPEC이 그 빈자리를 채워요.

## Docs

- 코드에서 다시 확인한 것(2026-12-21 23:43 KST, 읽은 head `a843861f03`, 설계 전문 `~/.moai/reports/moai-adk/issues-20261221/plan-3270.md`):
  - `read_stack`(`src/check_affected.rs:2494`)은 `root.join("Cargo.toml").is_file() || tracks_rust(root, head)`이면 곧바로 `Stack::Rust`를 돌려줘요. 프로필은 그 뒤에야 읽어요. 계획과 같아요.
  - `tracks_rust`(2486행)는 git이 답하지 못하면 `true`예요. `plan_steps`(2543행)는 `Stack::Rust`에서 cargo 단계를, `Declared`에서 `other_steps`를 계획해요. 계획과 같아요.
  - `Stack`을 `== Stack::Rust`로 묻는 곳은 `check_affected.rs`의 3577, 3594, 5140, 5203, 5273행과 `check_fast.rs:488`이에요. 러너 탐침(3577), reuse 기록(5273 이하)과 문서 전용 receipt 지름길(SPEC-20261221-docs-only-receipt-reuse)(5140)이 모두 여기에 걸려 있어요. 계획서는 이 가운데 reuse만 짚었고, 지름길은 이 SPEC이 새로 짚는 것이에요(REQ-10).
  - 계획서의 판정표는 "추적된 `.rs`이거나 git이 답하지 못하면 Rust" 줄이 "루트 매니페스트 없음 + `checks`" 줄 다음에 와야 해요. 표의 위에서 아래 순서가 곧 규칙이라서 Intent의 표에도 같은 순서로 적었어요.
  - 계획서의 "`fmt` 단계는 루트 매니페스트 없이 통과하지 못한다"는 코드 읽기로만 확인했어요(`steps_for`의 `cargo fmt --all -- --check`). 실제 실행은 하지 않았어요(`not_run`). 구현 카드의 테스트가 `--list`로 단계 이름을 고정해요.
- 서로 다른 점: 계획서는 새 변형 `Stack::RustAndDeclared(checks)`를 제안해요. 이 SPEC은 그 이름을 요구하지 않고 동작만 정해요. `Stack`을 `Rust`로 묻는 위 여섯 곳이 "cargo가 있음"과 "순수 Rust"를 구분해야 한다는 것만 구현의 제약이에요(Plan).
- 새 summary 낱말 `rust=not_run`, `declared=unreadable`은 숫자가 아니어서 `passed_run_base`의 "숫자 낱말은 단계 종료 코드" 규칙에 걸리지 않아요(`src/card/ready_receipt.rs:346`). 읽는 쪽 코드는 바뀌지 않아요.
- 배치의 생략(리더 지적 반영): 랜딩 배치는 조인의 선택에서 Rust 대상을 구하고(`src/card/land/batch.rs:1960` 근처), `cov.all_qualified && delta.is_empty()`이면 `Round::Skip`으로 가서 넓은 체크를 아예 돌리지 않아요. 선언한 체크는 Rust 대상이 아니라서 `.ts`만 바꾼 head 둘은 대상이 0개이고, 두 head가 각자 통과한 receipt를 가지면 조인의 선언한 체크가 한 번도 돌지 않고 랜딩돼요. 따로는 통과하고 합치면 깨지는 변경이 체크 없이 들어가요. 이 SPEC은 그 길을 닫아요(REQ-19~21). 코드 읽기로 확인한 것: 좁힌 실행(`Round::Delta`)은 `check affected`의 `delta` 선택을 받고(`check_affected.rs:5129`), 선언 단계를 만드는 `plan_steps`의 `Declared` 갈래(`other_steps`)는 그 선택을 읽지 않아서, Rust 대상이 0개인 delta도 `diff_check`와 `check:*`를 돌려요. 이 줄은 실행해서 확인하지 않았어요(`not_run`). 구현 카드의 테스트(AC-11)가 먼저 실패하는 모습으로 고정해요.
- 읽은 자료(2026-12-21): `src/check_affected.rs`(2436~2580, 3572~3640, 5140~5148, 5228~5256, 5612~5622), `src/check_fast.rs:480~500`, `src/ops/check.rs:60`, `src/card/ready_receipt.rs:332~360`, `src/card/land/batch.rs:1940~1985`, `tests/check_affected_non_rust.rs`, SPEC-20261125-check-affected-non-rust, SPEC-20261221-docs-only-receipt-reuse.

## Non-goals

- 체크별 경로 트리거(어떤 경로가 바뀔 때만 어떤 체크를 돌릴지): C-762. 이 SPEC 뒤에도 선언한 체크는 모든 변경에서 돌아요.
- Node, Python, Go 전체 흐름(워크트리와 정리 포함): C-788. 이 SPEC은 혼합 저장소의 submit·land 픽스처만 더해요.
- 중첩 패키지별 cargo 선택: C-696. 중첩된 cargo는 `checks`에 적어요(D-1).
- 순수 Rust 저장소의 배치 생략(`Round::Skip`, `Round::Delta`의 Rust 대상 계산). 이 SPEC은 선언한 체크가 있는 조인에서만 생략을 막고, 선언한 체크가 없는 저장소의 판정은 그대로예요(REQ-21).
- 읽는 쪽 코드(`ready_receipt`, `land/receipt`)의 변경. 새 낱말은 읽는 쪽이 이미 받아들이는 모양이에요. `land/batch.rs`는 REQ-19 한 곳만 바뀌어요.
- 사용자 HOME과 실제 NeXT에 대한 실행. 테스트는 임시 저장소에서만 돌려요.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: A repository shall count as Rust-and-declared when its top folder holds a `Cargo.toml` and its project profile declares at least one entry of `checks`.
- REQ-2: When a repository is Rust-and-declared, `moai check affected` shall plan the cargo steps it plans for a Rust repository and then one heavy `sh -c` step per declared check, labeled `check:<id>`, in the declared order. · failure: none — a failing declared check gives the result of REQ-3.
- REQ-3 (REQ-2): IF a declared check of a Rust-and-declared repository exits non-zero, THEN the command shall write `result=FAIL`.
- REQ-4: When the top folder holds no `Cargo.toml` and the profile declares at least one entry of `checks`, the command shall plan `git diff --check`, the `bash -n` steps and the declared steps only, whether or not the head tracks a `.rs` file. · failure: none — a failing declared check gives `result=FAIL` as it does for any declared repository.
- REQ-5 (REQ-4): IF the head tracks a `.rs` file or a `Cargo.toml` below the top folder, or git cannot answer, THEN the summary line of the run shall carry the word `rust=not_run`.
- REQ-6: When the top folder holds a `Cargo.toml` and the profile declares no `checks`, or the top folder holds none, the profile declares no `checks` and the head tracks a `.rs` file or git cannot answer, the command shall plan the same steps and write the same summary line as before this SPEC. · failure: none — nothing changes for these repositories.
- REQ-7: IF the top folder holds a `Cargo.toml` and the profile cannot be read, THEN the command shall plan the cargo steps and carry the word `declared=unreadable` in the summary line.
- REQ-8: When the base of the range holds a `Cargo.toml` at its top folder and the head holds none, the command shall plan the cargo steps of a Rust repository. · failure: none — those cargo steps then fail as they do today.
- REQ-9: The command shall read no reuse record and write none for a Rust-and-declared repository.
- REQ-10: The docs-only receipt shortcut of SPEC-20261221-docs-only-receipt-reuse shall write no `docs_receipt_of=` line for a Rust-and-declared repository.
- REQ-11: `moai check fast` shall plan the cargo steps for a Rust-and-declared repository.
- REQ-12: `moai check fast` shall plan no step of `checks`.
- REQ-13: When a repository is Rust-and-declared or declared-only, `moai card land` shall check a single, a join and a batch landing through the same `check affected` plan, declared steps included. · failure: none — a failing declared check gives the refusal of REQ-14.
- REQ-14 (REQ-13): IF a declared check fails in the landing check, THEN `moai card land` shall refuse the head.
- REQ-15: `moai card submit` shall write the READY check result from a `check affected --card` run whose plan holds the declared steps of the repository.
- REQ-16: The help text of `moai check affected` shall state the five-line rule of the Intent table. · failure: none — a document edit that a test reads.
- REQ-17: The Result of SPEC-20261125-check-affected-non-rust shall name this SPEC as the one that replaces its REQ-1, REQ-5 and D-1. · failure: none — a document edit that the spec check reads.
- REQ-18 (REQ-7): IF the profile cannot be read and every planned step exits 0, THEN the command shall write `result=PASS`.
- REQ-19: When the join of a landing batch is Rust-and-declared or declared-only, the batch shall run the declared steps of the join once before any head lands, even when the qualified receipts of its heads cover every Rust target of the join. · failure: none — a failing declared step gives the refusal of REQ-20.
- REQ-20 (REQ-19): IF a declared step fails on the join, THEN the batch shall treat the join check as failed, as it does for any failing wide check with its log folder kept.
- REQ-21: When the join of a landing batch holds no declared check, the batch shall decide between no check, a delta and the full set exactly as before this SPEC. · failure: none — nothing changes for these repositories.

## Acceptance

테스트 이름은 제안이에요. `NR`은 `tests/check_affected_non_rust.rs`예요. 각 verify는 이름으로 고른 테스트가 최소 건수만큼 실제로 실행되어야 PASS예요(0건 실행은 PASS가 아니에요).

- AC-1 (REQ-4, REQ-5): 루트 `Cargo.toml` 없이 `native/src/main.rs`를 추적하고 `checks` 둘(`lint`, `typecheck`)을 선언한 저장소(이슈 #3270의 재현 입력)에서 `src/a.ts`만 바꾼 범위의 `--list`는 `diff_check`, `check:lint`, `check:typecheck`만 내요(`fmt`, `clippy`, `test`, `ops_rustfmt` 없음). 중첩 `crates/a/Cargo.toml`만 있는 저장소도 같아요. 실행한 줄은 PASS이고 `rust=not_run`이 있어요. 막을 경우 짝: 같은 저장소에서 선언한 체크 하나가 실패하면 `result=FAIL`이에요 · verify: `cargo nextest run --locked --offline --test check_affected_non_rust -E 'test(nested_rs_runs_declared) | test(nested_manifest_runs_declared) | test(nested_declared_failure_fails)'` (최소 3건 실행)
- AC-2 (REQ-1, REQ-2, REQ-3): 루트 `Cargo.toml`과 `checks` 둘을 가진 저장소의 `--list`는 `diff_check`, `fmt`, `clippy`, `test` 다음에 `check:lint`, `check:test` 순서로 내요. 선언한 체크가 실패하면 `result=FAIL`이에요(cargo 단계가 통과해도) · verify: `cargo nextest run --locked --offline --test check_affected_non_rust -E 'test(root_manifest_runs_both)'` (최소 1건 실행; 실행 단계는 `cargo`를 가짜로 둔 임시 저장소)
- AC-3 (REQ-6): `Cargo.toml`만 있는 저장소, `.rs`만 있고 프로필이 없는 저장소, `.rs`만 있고 `checks` 없는 프로필이 있는 저장소의 `--list`는 이전과 같이 `diff_check`, `fmt`, `clippy`, `test`예요. 이 저장소의 `--list` 출력은 변경 전후가 같아요(구현 카드의 Result에 두 출력의 비교를 적어요) · verify: `cargo nextest run --locked --offline --test check_affected_non_rust -E 'test(a_rust_repository_keeps_its_steps)'` (최소 1건 실행, 사례 3개) 그리고 `--test check_affected_cli`의 기존 테스트 전체
- AC-4 (REQ-7, REQ-18): 루트 `Cargo.toml`이 있고 프로필이 읽히지 않는 저장소는 cargo 단계를 내고 summary에 `declared=unreadable`이 있어요. 읽히지 않는다는 이유로 FAIL하지 않아요 · verify: `cargo nextest run --locked --offline --test check_affected_non_rust -E 'test(an_unreadable_profile_keeps_cargo_and_says_so)'` (최소 1건 실행)
- AC-5 (REQ-8): 한 쌍이에요. 막을 경우: base에 루트 `Cargo.toml`이 있고 범위가 그것을 지우는 저장소(`checks` 선언)는 cargo 단계를 그대로 내고 선언한 체크도 더해요(매니페스트를 지워서 cargo 단계를 피하지 못해요). 허용할 경우: 어느 쪽 head에도 루트 `Cargo.toml`이 없는 저장소는 선언한 체크만 내요 · verify: `cargo nextest run --locked --offline --test check_affected_non_rust -E 'test(deleted_manifest_keeps_cargo) | test(never_a_manifest_runs_declared_only)'` (최소 2건 실행)
- AC-6 (REQ-9, REQ-10): 루트 `Cargo.toml`과 `checks`를 가진 저장소는 같은 범위를 두 번 돌려도 두 번째에 reuse 기록을 읽지 않고(`reused_of=` 없음, reuse가 꺼졌다는 이유가 답에 있어요) 선언한 체크가 다시 돌아요. README만 바뀐 head도 `docs_receipt_of=`가 없는 줄을 쓰고 선언한 체크를 돌려요 · verify: `cargo nextest run --locked --offline --test check_affected_non_rust -E 'test(a_mixed_run_is_never_reused)'` 그리고 `cargo nextest run --locked --offline --test card card_docs_receipt_cli::a_mixed_repository_runs_its_declared_checks_on_a_docs_head` (최소 2건 실행; 뒤의 것은 C-1160 랜딩 뒤에 있어요)
- AC-7 (REQ-11, REQ-12): `check fast`는 루트 `Cargo.toml`과 `checks`를 가진 저장소에서 cargo 단계를 내고 `check:*` 단계를 내지 않아요. 선언만 있는 저장소의 계획은 이전과 같아요 · verify: `cargo nextest run --locked --offline --test check_fast_cli -E 'test(a_mixed_repository_plans_cargo_and_no_declared_check) | test(a_declared_only_repository_keeps_its_fast_plan)'` (최소 2건 실행)
- AC-8 (REQ-13, REQ-14): 선언한 체크가 있는 혼합 저장소와 선언 전용 저장소에서 단일 랜딩, 조인 랜딩, 배치 랜딩이 모두 선언한 체크의 로그를 남기고, 선언한 체크가 실패하는 head는 거절돼요. 이 한 쌍이 막을 경우(실패하는 체크)와 허용할 경우(통과하는 체크)예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::land_mixed_single) | test(card_land_batch_cli::land_mixed_batch) | test(card_land_batch_cli::land_mixed_failing_check_refuses)'` (최소 3건 실행)
- AC-9 (REQ-15): `card submit`이 혼합 저장소에서 READY의 체크 결과를 `check affected --card`가 낸 선언한 단계 포함 계획에서 받아요. 지금 submit의 테스트는 `MOAI_TEST_SUBMIT_CHECK` 대역을 쓰므로, 실제 체크를 돌릴 수 있는지는 구현 카드가 처음에 확인하고 못 돌리면 `--list`의 계획과 대역의 인자로 고정해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_submit_cli::submit_mixed)'` (최소 1건 실행)
- AC-10 (REQ-16, REQ-17): `check affected --help`가 Intent 표의 다섯 줄을 말하고, SPEC-20261125-check-affected-non-rust의 Result가 이 SPEC을 이름으로 대신하는 SPEC으로 가리켜요 · verify: `cargo nextest run --locked --offline --test check_affected_non_rust -E 'test(help_names_the_stack_rule)'` (최소 1건 실행) 그리고 `moai spec check` (두 SPEC 모두 errors 0)
- AC-11 (REQ-19, REQ-20, REQ-21): 한 쌍이에요. 막을 경우: 선언한 체크(`check:typecheck`)가 있는 저장소에서 `.ts` 파일만 바꾼 head 둘이 따로는 통과하는 receipt를 가졌지만 합치면 선언한 체크가 실패하는 경우, 배치는 조인에서 선언한 체크를 돌려 거절하고 로그 폴더를 남겨요. 허용할 경우: 합쳐도 통과하는 두 head는 랜딩되고 조인의 선언한 체크 로그가 남아요. 순수 Rust 저장소(선언한 체크 없음)는 Rust 대상이 모두 receipt로 덮이면 지금처럼 아무 체크도 돌지 않아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::declared_checks_run_on_the_join_and_refuse_a_pair_that_breaks_together) | test(card_land_batch_cli::declared_checks_run_on_the_join_and_land_a_pair_that_passes) | test(card_land_batch_cli::ac1_receipts_covering_the_join_run_nothing_and_the_answer_counts_it)'` (최소 3건 실행; 셋째는 지금 있는 테스트로 순수 Rust의 생략을 고정해요)

## Scope

- `src/check_affected.rs`(`Stack`, `read_stack`, `tracks_rust` 확장, `plan_steps`, `stack_word`, 러너 탐침과 reuse 앞의 "cargo가 있음"과 "순수 Rust"의 구분, summary 낱말)
- `src/check_fast.rs`(`plan`의 `rust` 판정)
- `src/ops/check.rs`(도움말 한 줄)
- `src/card/land/batch.rs`(조인에 선언한 체크가 있으면 `Round::Skip`으로 가지 않는 조건 한 곳, REQ-19)
- `tests/check_affected_non_rust.rs`, `tests/check_fast_cli.rs`, `tests/card/card_submit_cli.rs`, `tests/card/card_land_batch_cli.rs`, `tests/card/card_docs_receipt_cli.rs`
- `.moai/specs/SPEC-20261125-check-affected-non-rust/spec.md`(Result 한 줄)
- 이 SPEC 폴더
- 공유 파일은 `card line-lease`로만 써요. 상태 폴더 문자열 고정물 `tests/fixtures/state_folder_literals/allow.tsv`의 37행과 79행은 리터럴 개수가 바뀔 때만 건드려요.

겹치는 줄(C-1160, 같은 `src/check_affected.rs`): 이 SPEC의 구현은 C-1160이 랜딩된 뒤에 NeXT 끝에서 시작해요. 겹치는 곳은 `NOT_STEP_WORDS`(5804행, C-1160이 항목을 더함), `run_measured`의 문서 receipt 지름길 블록(5140~5148행, `facts.stack == Stack::Rust`로 막혀 있어요), `docs_receipt_line`(5863행)과 테스트 `tests/card/card_docs_receipt_cli.rs`예요. 혼합 저장소가 `Stack::Rust`가 아니게 되면 지름길은 자동으로 꺼지고, REQ-10이 그것을 테스트로 고정해요.

## Plan

1. 수정 전 실패 증거를 먼저 남겨요. AC-1의 재현 입력(`native/src/main.rs`를 추적하고 `src/a.ts`만 바꾼 저장소, 프로필은 `check:typecheck`를 선언)으로 `nested_rs_runs_declared`를 수정 전 코드에서 돌려, `check:typecheck`가 계획에 없다는 단언 실패의 로그를 `<워크트리>/target/c1165/before.log`에 남기고, 수정 뒤 같은 입력이 통과하는 로그를 `after.log`에 남겨요. 두 로그는 카드 노트에 인용해요. 컴파일 오류, 시간 초과, 실행 0건은 증거가 아니에요: 이름으로 고른 테스트가 1건 이상 실행되고 단언 한 줄에서 실패한 로그만 받아요. 테스트는 CLI(`--list`와 실행)로만 그 저장소를 읽어서 수정 전 코드에서도 컴파일돼요. AC-11의 두 테스트도 같은 방식으로, 조인에서 선언한 체크가 돌지 않아 거절이 나오지 않는 단언 실패를 먼저 남겨요.
2. `src/check_affected.rs`: "cargo가 있음"과 "순수 Rust"를 나눠요. 러너 탐침(3577행)은 cargo가 있을 때, reuse 기록과 문서 지름길(5140, 5273행 이하)은 순수 Rust일 때만 따라요. 혼합 저장소의 선언한 단계는 cargo 단계 뒤에 붙어요.
3. `read_stack`을 Intent 표의 순서로 다시 써요. 루트 매니페스트는 체크아웃과 range의 base 양쪽에서 읽어요(REQ-8). 프로필이 읽히지 않으면 `declared=unreadable`(REQ-7).
4. `check_fast::plan`은 "cargo가 있음"을 따르고 선언한 체크는 계획하지 않아요.
5. 도움말과 이전 SPEC의 Result 한 줄을 고쳐요.
6. 혼합 submit·land 픽스처를 더하고 `check affected`로 이 SPEC의 범위를 확인해요.

## Risks

- **체크를 건너뛰게 만드는 수정이 게이트를 약하게 하지 않는지(첫 줄 질문)**: 아니에요. 세 방향을 따로 봤어요.
  - 새로 도는 체크: 혼합 저장소는 이전에 버려지던 선언한 체크가 더 돌아요(더 엄격해요).
  - 사라지는 체크: 루트 매니페스트 없이 `checks`를 선언한 저장소는 cargo 단계가 사라져요. 코드 읽기로는 `cargo fmt --all`이 루트 매니페스트 없이 통과하지 못해서 잃는 PASS가 없어요(AC-5의 `--list`가 이름을 고정하고, 실제 실행은 `not_run`). 예외가 하나 있어요: cargo는 부모 폴더의 매니페스트도 찾으니, `<project>/.claude/worktrees/` 아래 워크트리는 오늘도 부모 크레이트로 통과할 수 있어요. 그건 틀린 프로젝트에 대한 PASS라서 사라져도 손해가 아니에요.
  - 우회로: 범위가 루트 `Cargo.toml`을 지워서 cargo 단계를 피하는 길은 REQ-8이 막고 AC-5의 짝이 고정해요.
- **닫은 빈틈(리더 지적)**: 배치가 모든 Rust 대상이 receipt로 덮였다고 보고 넓은 체크를 생략하던 길(`batch.rs:1960`)은 선언한 체크에 대상이 없어서 조인에서 그 체크를 돌리지 않았어요. 이 SPEC이 닫아요(REQ-19~21, D-8). 비용: 선언한 체크가 있는 저장소는 배치마다 조인에서 선언한 체크를 한 번 더 돌려요. 선언한 체크가 느리면 배치가 느려져요. 생략이 사라지는 것은 선언한 체크가 있는 저장소뿐이에요.
- 선언한 체크가 있는 혼합 저장소는 지금 통과하던 체크가 새 체크 때문에 실패할 수 있어요(D-2). 그 체크는 프로젝트가 직접 선언한 것이라 오류가 아니라 숨은 실패가 드러난 것이에요.
- 프로필이 새 바이너리에서만 읽히고 옛 바이너리에서 읽히지 않는 경우: 루트 매니페스트가 있으면 cargo 단계와 `declared=unreadable` 낱말(D-4). FAIL로 두면 옛 바이너리를 쓰는 모두가 막혀요.
- 구현이 C-1160의 줄과 겹쳐서 순서가 바뀌면 충돌해요. C-1160 랜딩 뒤 NeXT 끝에서 시작해요(Scope의 겹치는 줄).

## Interview

- Q1: 이 SPEC을 어디까지 진행해도 되는가 → A: 초안까지만 써요. push, merge, 이슈 댓글과 종료는 허락 뒤에만 해요(2026-12-21 21:11 KST 지시, 리더 전달). 승인은 사용자가 리더 채팅에서 골라요.
- Q2: 판정 규칙의 기본 방향은 무엇인가 → A: 계획서 `plan-3270.md`의 방향을 받았어요(루트 `Cargo.toml` 없으면 선언한 체크만, 둘 다 있으면 둘 다, 범위가 매니페스트를 지워도 cargo 유지). 코드에서 다시 확인했고 다른 점은 Docs에 적었어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 루트 `Cargo.toml` 없음 + `checks` 선언: 선언한 체크만. 중첩된 cargo는 `checks`에 적는다. 열려 있음: 중첩 매니페스트를 찾아 cargo를 추측해 돌릴 수도 있지만 어디서 돌릴지 정하는 일이 C-696의 범위예요. | 계획서 D1; 추측은 프로젝트가 쓰지 않은 명령을 돌려요. | `read_stack`의 한 갈래를 바꿔요. |
| D-2 | 루트 `Cargo.toml` + `checks`: 둘 다 돈다. 열려 있음: 프로필 스위치나 경고만 두는 길도 있지만 선언한 체크를 말없이 버리던 오류의 뿌리가 그대로 남아요. 지금 통과하던 일부 프로젝트는 실패할 수 있어요. | 계획서 D2; 이슈 #3270. | 혼합을 cargo만으로 되돌려요(REQ-1~3). |
| D-3 | 선언한 체크만 도는데 head가 `.rs`나 중첩 `Cargo.toml`을 추적하면 summary에 `rust=not_run`을 적는다. 열려 있음: 말없이 두는 길. | `.rs`가 있는데 cargo를 돌리지 않았다는 사실이 PASS 줄에서 사라지면 읽는 사람이 속아요. | 낱말을 빼요(REQ-5). |
| D-4 | 루트 `Cargo.toml` + 읽히지 않는 프로필: cargo 단계 + `declared=unreadable`. 열려 있음: FAIL. | 새 프로필을 옛 바이너리가 읽는 경우 FAIL이면 모두가 막혀요. | REQ-7을 FAIL로 바꿔요. |
| D-5 | 범위가 루트 `Cargo.toml`을 지우면 cargo 단계를 유지한다. 열려 있음: 선언만으로 전환. | 매니페스트를 지워서 cargo 단계를 피하는 길을 막아요. 그런 카드는 오늘처럼 막혀 있어요. | REQ-8을 빼요. |
| D-6 | 혼합 저장소의 reuse 기록과 문서 receipt 지름길은 끈다. 열려 있음: cargo 몫만 재사용. | reuse의 키는 rustc 지문이어서, 재사용된 PASS가 선언한 체크를 가릴 수 있어요. | REQ-9, REQ-10을 빼고 키에 선언한 체크의 해시를 더해요. |
| D-7 | `check fast`는 cargo가 있으면 cargo 단계만 계획하고 선언한 체크는 계획하지 않는다. 열려 있음: 선언한 체크도 빠른 길에 넣기. | `check fast`는 도구 체인 없는 가벼운 체크라는 약속이에요. 선언한 체크는 무거울 수 있어요. | REQ-12를 바꿔요. |
| D-8 | 랜딩 배치는 선언한 체크가 있는 조인에서 체크 생략(`Round::Skip`)을 하지 않고 선언한 단계를 조인에서 돌린다. 열려 있음: 후속 카드로 미루기. | 리더 지적(2026-12-21): `.ts`만 바꾼 head 둘은 Rust 대상이 0개라 따로는 통과하고 합치면 깨지는 변경이 체크 없이 랜딩돼요. 이 SPEC이 선언한 체크를 게이트에 올리는 것이므로 그 게이트의 빈틈을 같이 닫는 쪽이 일관돼요. 좁은 변경(조건 한 곳)이에요. | REQ-19~21과 AC-11을 빼요(배치 생략은 지금과 같아요). |

## Result

2026-12-23에 구현했어요. 로그는 워크트리의 `target/c1165/`에 있고 git이 트래킹하지 않아요. 카드 세트 체크는 이 Result를 커밋한 뒤에 돌려서 READY 노트에 적어요.

커밋(`afd202e6ba` 위, 이 Result를 커밋하기 전까지, 오래된 것부터):

- `efee0b350c` SPEC 초안
- `ce406d558e` 리비전 1 승인 기록
- `f9092ab80d` 더 새로운 끝에서 만든 브랜치로 SPEC 이동
- `247e50a749` 실패하는 선언 체크 테스트 추가
- `ad47e85a15` cargo가 있을 때도 없을 때도 선언한 체크 실행
- `2d6f85234e` 배치 조인에서 선언한 체크 실행, 프로필을 읽지 못하면 문서 receipt 지름길 끄기
- `5744935d96` 도움말의 다섯 줄 규칙, submit 테스트, SPEC-20261125-check-affected-non-rust의 Result 한 줄

수정 전후의 증거:

- 수정 전(`before.log`): AC-1 테스트 3건과 AC-11 테스트 2건이 단언에서 실패했어요. `nested_rs_runs_declared`와 `nested_declared_failure_fails`는 계획이 `diff_check`, `fmt`, `clippy`, `test`여서, `nested_manifest_runs_declared`는 선언한 체크만 돌았지만 요약에 `rust=not_run`이 없어서 실패했어요. AC-11의 막을 경우는 head 둘이 모두 랜딩돼서, 허용할 경우는 `checks_run`이 1이 아니라 0이어서 실패했어요.
- 수정 후: AC-1 테스트 3건 통과(`after.log`), `final.log` 19/19, `final-part3-non-rust.log` 18/18, `final-part3-submit.log` 31/31, `final-part3-card-areas.log` 13/13 통과.

수락 기준:

- AC-1: met — `nested_rs_runs_declared`, `nested_manifest_runs_declared`, `nested_declared_failure_fails` (`final-part3-non-rust.log`).
- AC-2: met — `root_manifest_runs_both` (`final-part3-non-rust.log`).
- AC-3: met — `a_rust_repository_keeps_its_steps`(`final-part3-non-rust.log`), `check_affected_cli` 24건 통과(`targets.log`, Windows 전용 1건은 `not_run`). 이 저장소에서 `check affected afd202e6ba..247e50a749 --list`(그때의 HEAD)를 변경 전 바이너리와 새 바이너리로 돌린 출력이 바이트까지 같아요(`list-before.json`, `list-after.json`).
- AC-4: met — `an_unreadable_profile_keeps_cargo_and_says_so` (`final-part3-non-rust.log`), `card_docs_receipt_cli::a_docs_head_with_an_unreadable_profile_says_so` (`final.log`).
- AC-5: met — `deleted_manifest_keeps_cargo`, `never_a_manifest_runs_declared_only` (`final-part3-non-rust.log`).
- AC-6: met — `a_mixed_run_is_never_reused`(`final-part3-non-rust.log`), `card_docs_receipt_cli::a_mixed_repository_runs_its_declared_checks_on_a_docs_head`(`final.log`).
- AC-7: met — `a_mixed_repository_plans_cargo_and_no_declared_check`, `a_declared_only_repository_keeps_its_fast_plan` (`targets.log`).
- AC-8: met — `land_mixed_single`, `land_mixed_batch`, `land_mixed_failing_check_refuses` (`final.log`).
- AC-9: met — `submit_mixed`, `submit_mixed_failing_check_refuses`(`final-part3-submit.log`). 대역 `MOAI_TEST_SUBMIT_CHECK` 없이 가짜 `cargo`를 둔 저장소에서 `check affected --card`가 실제로 돌아요. 통과 쪽은 픽스처에 area 표가 없어 전체 세트이고, `selection=card` 줄은 거절 쪽이 고정해요.
- AC-10: met — `help_names_the_stack_rule`(`final-part3-non-rust.log`), 두 SPEC의 `moai spec check` errors 0.
- AC-11: met — `declared_checks_run_on_the_join_and_refuse_a_pair_that_breaks_together`, `declared_checks_run_on_the_join_and_land_a_pair_that_passes`, `ac1_receipts_covering_the_join_run_nothing_and_the_answer_counts_it` (`final.log`).

AC-11 픽스처가 본문과 다른 점: head 둘을 stacked로 만들었어요. stacked가 아닌 쌍은 배치가 조인 커밋을 만들고, 조인 커밋에는 receipt가 없어서 원래도 체크를 돌려요. `Round::Skip`에 닿는 것은 stacked 쌍뿐이에요. 그래서 Docs가 적은 위험은 실제로는 더 좁고, 현실의 경우는 선언한 체크를 무시한 바이너리가 쓴 receipt예요. 픽스처의 둘째 receipt가 그 경우를 흉내 내요.

SPEC 안에서 고른 것:

- 혼합 저장소의 stack 낱말은 `rust+declared`예요.
- REQ-8의 base는 merge base에서 읽어요.
- 선언한 체크 때문에 배치가 생략 대신 체크를 돌릴 때, 혼합 저장소는 cargo 단계도 돌려요.
- 그 실행은 생략했다면 인정됐을 scan coverage를 exit 0일 때만 유지해요(`the_forced_declared_round_keeps_the_scan_coverage_of_a_skip`).
- 문서 receipt 지름길은 프로필을 읽지 못할 때도 꺼져요(REQ-7).

동작 변화: 선언 전용 저장소가 중첩 `.rs` 파일을 트래킹하면 `moai check fast`는 이제 cargo 단계를 계획하지 않아요(코드 읽기로 확인, 이 입력의 테스트는 없어요).

남은 빈틈:

- 프로필이 트래킹되지 않았거나 다른 바이너리가 기록을 쓴 경우, 재사용한 reuse 기록의 줄에는 `declared=unreadable`이 없을 수 있어요. 코드 읽기로만 확인했고 테스트하지 않았어요.
- 생략 대신 돌린 배치 체크가 0이 아닌 코드로 끝날 때의 coverage를 보는 테스트가 없어요.
- base 끝에는 매니페스트가 있고 분기점에는 없는 경우의 테스트가 없어요.
- `check_affected_cli` 전체 실행은 `2d6f85234e` 커밋 전의 것이에요.
- docs-site `workflow/verify.md`(4개 언어)의 선언 체크 문장은 이 카드의 범위 밖이라 고치지 않았어요.
- Windows, Linux: `not_verified`.

guard mutant: 새 테스트와 바꾼 테스트 23건이 각각 뮤턴트에서 실패했어요(exit 100). 줄은 `mutants.txt`에 있어요.
