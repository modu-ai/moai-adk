---
id: SPEC-20261130-windows-target-check
title: "check affected lints the Windows target when a project declares it and the range changes Rust"
status: approved
revision: 1
created: 2026-11-30
approval:
  by: user
  at: 2026-11-29
  basis: "사용자가 리더 대화의 질문 도구에서 직접 고른 답(리더의 카드 decision 노트 11494, ref note:628:534ea1dcff1705e0f905073f2a05311e, 시각 정정 노트 11497: 2026-11-29T22:40:15Z 무렵): \"승인, 기본값 그대로 (추천)\", 가짜 C 도구는 \"허용 (추천)\". 대상은 커밋 a640fd14107f 의 글(파일 sha256:ef8bf5589e38fbeb6ac08e2cb67d2b829555033948978f613f9bec5e99bb0578). 레인 agent-enos 가 리더 요청으로 그 노트를 옮겨 적었어요"
  digest: "sha256:dab86c2e63d466be619de65218035c94116de4f0cf6109303f9fe420dde7f52f"
---

# check affected lints the Windows target when a project declares it and the range changes Rust

## Intent

Windows 에서만 드러나는 오류가 랜딩 뒤에 발견돼요. unix 전용 코드가 컴파일 오류를 냈고(SPEC-20261129-windows-type-check 가 고쳐요), `src/session.rs` 의 clippy 오류가 랜딩 뒤에 들어왔어요(`db16de3979` 가 고쳤어요). `moai check affected` 가 그 범위를 Windows 대상으로도 lint 하게 해서 랜딩 전에 잡아요.

이 단계가 말해 주는 것은 `x86_64-pc-windows-msvc` 설정의 타입 체크와 clippy 뿐이에요. C 코드는 가짜 C 도구로 건너뛰어요. C 컴파일, 링크, 실행은 `not_run` 이고 원격 Windows 잡이 마지막 확인이에요.

## Requirements

- REQ-1: When the checked tree declares the `x86_64-pc-windows-msvc` target and the range changes a Rust path, the `check affected` command shall plan one heavy step labelled `windows_clippy` after `clippy` and before `test`, in the card set, the full set, `--list` and the wide check of `card land-batch`.
- REQ-2: The `windows_clippy` step shall run `cargo clippy --locked --offline --all-targets --target x86_64-pc-windows-msvc -- -D warnings` as a step whose non-zero exit makes the run `FAIL`. · failure: the step log holds the cargo output
- REQ-3 (REQ-1): If the tree declares no Windows target, the range changes no Rust path or the host is Windows, then the `check affected` command shall plan no such step and answer the same keys and summary words as before.
- REQ-4: While the host is not Windows, the `windows_clippy` step shall give its own process `CC_x86_64_pc_windows_msvc` and `AR_x86_64_pc_windows_msvc` that name two stand-in programs at one fixed path under the build folder.
- REQ-5 (REQ-4): If a value for that target is already set in the environment, then the `check affected` command shall leave that value as it is.
- REQ-6: If the standard library of the target cannot be found, then the `check affected` command shall report the step as `windows_clippy=not_run` with the reason, starting no cargo for it and giving it no exit status.
- REQ-7: If a stand-in path or its folder is a link or is not the expected kind of file, then the `check affected` command shall report the step as failed with the reason, writing nothing through that path.
- REQ-8: The stand-in programs shall create the object named by `-Fo<path>` and the library named by `-out:<path>`, and do nothing else.

정의(판정에 쓰는 말):

- Windows 대상 선언: `dist-workspace.toml` 의 `[dist] targets` 에 `x86_64-pc-windows-msvc` 가 있거나, `.moai/project.yaml` 의 `ci.systems` 에 `windows` 가 있어요.
- Rust 경로: `.rs` 파일, `Cargo.toml`, `Cargo.lock`, `.cargo/` 아래, `rust-toolchain`, `rust-toolchain.toml`.
- 대상 확인: `rustc --print target-libdir --target x86_64-pc-windows-msvc` 가 답한 폴더가 실제로 있어야 해요. 이 명령은 대상이 없어도 경로를 답해요. `rustc` 를 실행할 수 없어도 `not_run` 이에요.

## Acceptance

- AC-1 (REQ-1): the step is planned after clippy and before test for a declared Windows target · verify: `cargo test --locked --offline --test check_affected_windows windows_step_is_planned_between_clippy_and_test`
- AC-2 (REQ-3): no step for an undeclared project or a range without a Rust path · verify: `cargo test --locked --offline --test check_affected_windows windows_step_is_absent_without_a_declaration_or_rust`
- AC-3 (REQ-2, REQ-4): the step passes the stand-in variables to cargo, and its failure fails the run · verify: `cargo test --locked --offline --test check_affected_windows windows_step_runs_with_stand_ins_and_its_failure_fails_the_run`
- AC-4 (REQ-5): a value the user set is kept · verify: `cargo test --locked --offline --test check_affected_windows windows_step_keeps_a_compiler_the_user_set`
- AC-5 (REQ-6): a missing standard library gives not_run with the reason and cargo is not started for the target · verify: `cargo test --locked --offline --test check_affected_windows windows_step_without_the_target_is_not_run`
- AC-6 (REQ-7): a link at a stand-in path is not followed · verify: `cargo test --locked --offline --test check_affected_windows windows_stand_in_link_is_not_followed`
- AC-7 (REQ-8): the stand-ins create the named files · verify: `cargo test --locked --offline --test check_affected_windows windows_stand_ins_create_the_named_files`
- AC-8 (REQ-2): a type error inside `cfg(windows)` in a real small crate fails the step; on a machine without the target the test asserts `not_run` and prints `not_run:` · verify: `cargo test --locked --offline --test check_affected_windows windows_only_type_error_fails_the_step`

## Scope

- write: `.moai/specs/SPEC-20261130-windows-target-check/`, `src/check_affected.rs`, `src/check_affected/`, `src/ops/check.rs`, `tests/check_affected_windows.rs`, `docs/design-review/appendix/operations/check.md`
- read-only: `dist-workspace.toml`, `.moai/project.yaml`, `src/profile.rs`, `src/card/land/batch.rs`
- forbidden: 있던 단계의 명령이나 판정을 바꾸는 것, 대상이나 도구를 설치하는 것, `rust-toolchain.toml` 에 `targets` 추가, Python, 실제 HOME 쓰기, push·태그·릴리스

## Plan

1. 이 초안을 커밋하고 아래 Interview 의 세 질문을 사용자에게 여쭤요. 승인 전에는 코드를 쓰지 않아요.
2. SPEC-20261129-windows-type-check 의 수리(head `7bd3d749`)와 `check affected` 를 고치는 다른 열린 작업이 랜딩한 tip 을 머지해요. 그 수리 없이는 지금 tip 의 Windows lint 가 실패해요.
3. RED: AC-1 ~ AC-8 의 테스트(새 파일 `tests/check_affected_windows.rs`).
4. GREEN: 새 모듈 `src/check_affected/windows.rs` 에 선언·대상 확인·가짜 도구를 두고, `plan_steps()` 와 실행 루프에 잇는 부분만 `src/check_affected.rs` 를 고쳐요. 도움말과 문서를 고쳐요.
5. 가드 뮤턴트: 계획에서 단계를 빼면 AC-8 이 실패해야 해요.
6. 단계가 더하는 시간을 처음 실행과 다시 실행에서 재서 Result 에 적어요.
7. 확인: `moai check affected --card`. 위험한 길(링크, 사용자 환경 변수)은 임시 폴더에서 실행해 보여요.

## Interview

- Q1: Windows 표준 라이브러리가 없는 기계에서 실행 전체의 `result=` 는 어떻게 하나요? → A: 다른 단계로 정해요(사용자 선택, 리더의 카드 노트 11494). 요약에 `windows_clippy=not_run` 이 남고 리뷰의 receipt 단계에는 넣지 않아요. 고르지 않은 안은 실행 전체를 `not_run` 으로 하는 것이었어요.
- Q2: 이 단계는 어떤 프로젝트에 붙나요? → A: Windows 대상을 선언한 프로젝트만이에요(위 정의, 사용자 선택, 노트 11494). 이 저장소는 `dist-workspace.toml` 에 이미 선언돼 있어요. 고르지 않은 안은 모든 Rust 프로젝트였어요.
- Q3: 제품이 가짜 C 도구를 스스로 만들어 써도 되나요? → A: 허용이에요(사용자 선택, 노트 11494). 빌드 폴더의 고정 경로에 적고, 그 단계의 프로세스에만 대상 이름이 붙은 환경 변수로 알려요. 사용자가 이미 지정한 값은 그대로 둬요. SPEC-20261119-windows-unix-gate 의 D-1("가짜 C 도구가 있어야 해서 매 PR 검사로 둘 수 없어요")을 뒤집는 결정이에요.

## Non-goals

- `moai check fast` 의 단계.
- `aarch64` 와 `-gnu` Windows 대상, 링크, 실행, C 코드 확인.
- 대상 설치(`rustup target add`).
- 손으로 Windows 체크를 하라고 적은 곳의 정리(`docs/ci-rc-ci-spec.md`, `tools/review_checklist.json`, `skills/moai/references/internal/shell-guards.md`). 뒤의 둘은 체크 목록 파일과 스킬 사본이라 따로 해요.

## Risks

- 이 단계가 `test` 앞에서 실패하면 다음 실행의 재실행은 전체 테스트로 돌아가요.
- 가짜 도구가 만든 빈 라이브러리가 `target/x86_64-pc-windows-msvc/` 에 남아요. 그 폴더로 실제 링크를 하려면 진짜 컴파일러를 환경 변수로 줘야 해요(값이 바뀌면 cargo 가 빌드 스크립트를 다시 돌려요).
- 호스트 clippy 에 더해 한 번 더 lint 해서 체크가 길어져요.
- Windows 전용 의존성이 로컬에 내려받아 있지 않으면 `--offline` 때문에 단계가 실패해요.
- 대상이 없는 기계(예: Linux CI)에서 AC-8 은 `not_run` 쪽만 확인해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `check` 가 아니라 `clippy -D warnings` 를 돌려요 | 같은 트리에서 Windows `cargo check` 는 통과하고 clippy 는 실패한 일이 있었어요(`src/session.rs`) | 명령을 바꿔요 |
| D-2 | 단계 이름은 `windows_clippy` 예요 | 요약 키는 `:` 앞까지이고, 테스트 로그는 `-test` 접미사로 찾아요 | 이름을 바꿔요 |
| D-3 | `rustup` 을 부르지 않고 `rustc` 로 대상을 확인해요 | rustup 이 아닌 툴체인에서도 답해요 | `rustup target list` 를 써요 |
| D-4 | 선언은 검사하는 트리에서 읽어요 | 다른 단계 선택과 같아요. 선언을 지우는 변경은 리뷰가 봐요 | base 와 head 를 합쳐 읽어요 |

## Result

실패하는 테스트는 `6473974a9b` 에 먼저 커밋했어요(8개 모두 단계가 없어서 실패, exit 101). 구현은 `249e64a1ff`, 운영 문서는 `f49f83f9c8` 이에요. 아래 명령은 Acceptance 에 적힌 그대로 `f49f83f9c8` 에서 슬롯으로 하나씩 돌렸어요(macOS).

- AC-1: met — `windows_step_is_planned_between_clippy_and_test` 1 passed.
- AC-2: met — `windows_step_is_absent_without_a_declaration_or_rust` 1 passed. Windows 호스트 조건은 모듈 테스트 `a_windows_host_or_a_missing_condition_plans_nothing` 만 확인해요.
- AC-3: met — `windows_step_runs_with_stand_ins_and_its_failure_fails_the_run` 1 passed.
- AC-4: met — `windows_step_keeps_a_compiler_the_user_set` 1 passed.
- AC-5: met — `windows_step_without_the_target_is_not_run` 1 passed(가짜 `rustc`).
- AC-6: met — `windows_stand_in_link_is_not_followed` 1 passed(폴더 링크, `cc` 링크, 폴더가 파일, `cc` 가 폴더, `ar` 링크).
- AC-7: met — `windows_stand_ins_create_the_named_files` 1 passed.
- AC-8: met — `windows_only_type_error_fails_the_step` 1 passed. 이 기계에는 Windows 표준 라이브러리가 있어서 실제 도구로 타입 오류를 잡는 쪽이에요.

새 테스트 15개(통합 8, 모듈 7)마다 코드를 하나씩 빼거나 바꾼 뮤턴트가 그 테스트를 실패시켰어요(AC-6 은 두 개, 모두 16개, 전부 exit 101). 계획에서 단계를 빼면 AC-8 이 실패해요.

시간(이 저장소, 이 기계): Windows 대상의 첫 clippy 는 47.72초, 바뀐 것 없이 다시 돌리면 0.24초, `src/lib.rs` 의 수정 시각을 갱신한 뒤에는 37.15초였어요(cargo 가 말한 시간, 슬롯 대기 제외, 임시 가짜 도구).

승인된 글에 없어서 구현하며 정한 것(요구사항 안):

- 가짜 도구의 자리는 `<빌드 폴더>/windows-stand-ins/{cc,ar}` 예요. 새 파일을 쓰고 이름을 바꿔 넣어서 링크나 하드 링크를 거쳐 쓰지 않아요.
- REQ-5 의 "그 대상의 값"은 대상 이름이 붙은 두 철자만이에요. `TARGET_CC`·`CC`(`AR`)만 있으면 이 단계에서는 가짜 도구가 우선해요.
- 대상 확인은 슬롯을 잡은 뒤에 해요. 슬롯을 못 얻으면 다른 cargo 단계처럼 슬롯의 코드예요.
- 읽거나 파싱할 수 없는 `dist-workspace.toml`·profile 은 선언하지 않은 것으로 봐요. `.cargo/` 는 최상위만 Rust 경로예요. `--lane` 에도 단계가 붙어요.

확인하지 않은 것: Windows·Linux 호스트에서의 실행, 표준 라이브러리가 실제로 없는 기계, C 컴파일·링크·실행.

리뷰에서 나온 수리:

- 독립 리뷰는 head `39dbd49557` 을 통과시키면서, `RUSTC_WRAPPER=sccache` 이면 코드와 상관없이 이 단계가 실패하는 것을 찾았어요. 리더가 랜딩 전에 고치라고 지시했어요(카드 노트 11593).
- 그 head 에서 제품 명령으로 재현했어요: `windows_clippy=101`, `result=FAIL`, `libsqlite3-sys` 빌드가 "sccache: caused by: Compiler not supported".
- 실패하는 테스트 `windows_step_runs_without_a_rustc_wrapper` 를 `457e66490b` 에 먼저 커밋했고(exit 101), `755dee4ed7` 에서 고쳤어요.
- `755dee4ed7` 에서 테스트 파일의 9개와 모듈 테스트 7개가 통과했고, 가드 뮤턴트 하나(두 변수를 빼기)는 exit 101 이었어요.
- 승인된 요구사항 안에서 더한 것이에요: REQ-4 의 가짜 도구 변수는 그대로이고, 이 단계에 빈 값의 `RUSTC_WRAPPER` 와 `CARGO_BUILD_RUSTC_WRAPPER` 를 더했어요. 이 단계는 wrapper 의 캐시 없이 컴파일해요.
- 그 대상의 컴파일러를 사용자가 지정했어도 이 단계에서는 wrapper 없이 돌아요.
- wrapper 를 지정하고 수리한 head 에서 돌리는 카드 확인은 카드의 수리 노트에 기록해요.
