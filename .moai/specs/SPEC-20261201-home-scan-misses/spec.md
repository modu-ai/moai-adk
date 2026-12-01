---
id: SPEC-20261201-home-scan-misses
title: "HOME 쓰기 스캔의 알려진 놓침을 닫아요"
status: approved
revision: 1
created: 2026-12-01
parent: SPEC-20261130-home-scan-shapes
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11901(리더 기록, 2026-12-01 05:26:13 UTC): 사용자가 리더 세션의 질문 도구에서 개정 1(head ca702dc6e6, digest sha256:25a32f17…4215)을 남는 놓침을 이 카드 기준 밖으로 두고 승인할지 묻는 질문에 '승인, 남는 놓침은 새 카드로 (추천)'을 골랐어요. 같은 노트의 Q1 답은 '(a) 분류한 것 모두 (추천)', Q2 답은 '(a) 여러 단계 따라가기 (추천)', Q3·Q4 답은 '기록 먼저 + 나머지 기본값 (추천)'이에요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:25a32f1799326116728b07cfa8b96576e025074736ee602e47a85669f0774215"
---

# HOME 쓰기 스캔의 알려진 놓침을 닫아요

## Intent

`tests/home_write_scan.rs` 의 새 규칙은 켜졌지만, 승인한 설계에 놓침이 있어요. 아래 네 가지는 지금 통과해요.

1. 목록의 함수가 돌려준 경로를 그대로 넘기는 함수(전달 함수)를 새로 불러 쓰기 (이전 SPEC 의 D-2)
2. 목록의 이름을 값으로 넘기는 몇 모양: `return 이름`, `이름 as F`, 본문이 이름 하나뿐인 클로저, 같은 이름을 스스로 묶는 함수의 다른 곳 (D-10)
3. `Read` 함수가 도우미 함수를 거쳐 쓰기 (D-5)
4. 상태 폴더를 담은 별칭 상수나 지역 이름을 HOME 값에 `join` 하기 (D-8)

또 저장소 실행이 체크인된 전환값을 넘기는지를 잡는 테스트가 없어요. 두 자리에 `false` 를 넣어도 `src/` 에 새 줄이 없는 동안은 테스트가 모두 통과해요(리뷰 지적, 읽기).

### 모양별 비용

tip `6011f07e40` 에서 2026-12-01(UTC)에 임시 코드를 스캔에 넣어 돌리거나 글자 검색한 값이에요. 임시 코드는 커밋하지 않았어요. 모듈 경로와 이름으로 맞춘 근사값이고 컴파일러로 잰 값이 아니에요.

- 모양 1: 호출 표에서 `Resolver` 인데 호출 목록에 없는 함수는 8개예요(`apply::receipt_path`, `claim::journal_root`, `home_layout::rust_path_in`, `home_root::backup_root`, `key_vault::vault_dir`, `layout::default_home_root_in`, `ledger::location::ledger_path`, `recovery::known_good_path`). 목록에 더하면 차이 줄이 38개예요. 새로 걸린 함수 가운데 경로를 다시 넘기는 3개(`key_vault::master_path`, `scope_dir`, `layout::default_home_root`)를 더 넣으면 50줄(함수 44개)이에요. 전달 함수를 모두 넣었을 때의 수는 재지 않았어요(`layout::switched_dir_in` 같은 다음 단계가 남아 있어요). `ledger::ledger_path` 로 다시 내보낸 이름은 정의 파일만 적으면 세지 않아요(제품 호출 3곳: `branch_gc.rs`, `worktree_gc.rs`, `card/precheck.rs`).
- 모양 2: 글자 검색으로 `return 이름` 은 같은 이름의 지역 값 한 곳(`project_detect.rs:1327`)뿐이고, `이름 as` 와 이름 하나뿐인 클로저는 0곳이에요. 지금 목록의 이름만 찾았고 `path`, `file` 같은 흔한 낱말 일부는 뺐어요. 같은 이름을 묶는 함수의 다른 곳은 재지 않았어요.
- 모양 3: `Read` 함수 71개 가운데, 표준 라이브러리 쓰기가 든 함수를 바로 부르는 것은 3개(모두 `update::host_receipt_path`), 여러 단계를 따라가면 7개 함수의 호출 쌍 9개예요: `card::command::export`, `recovery::known_good`·`prior_candidate`·`recovery_plan`, `update::plan_update_in`·`resolve_host_receipt`, `update_cleanup::projection_items`. 이 쌍이 실제로 HOME 에 쓰는지는 아직 읽지 않았어요. `host_receipt_path` 는 호출 표 설명상 apply 가 요청할 때만 폴더를 만들어요.
- 모양 4: 글자 검색으로 지금 2곳이에요(`home_workdir.rs` `root` 의 `home.join(STATE_DIR)`, `home_layout.rs` `check_root_in` 의 `let moai = …MOAI_DIR; home.join(moai)`). 이전 SPEC 이 셋으로 센 `recovery.rs` 의 한 곳은 지금 없어요. 이름만 `STATE_DIR` 인 다른 상수 세 개는 상태 폴더 값이 아니에요.

## Docs

`src/` 를 고치는 사람에게 달라지는 것: 경로 전달 함수를 새로 부르거나, `Read` 함수가 파일을 쓰는 도우미를 부르거나, 별칭 상수를 HOME 에 붙이면 `tests/home_write_scan.rs` 의 표에 줄이 있어야 해요. 처음에는 알리기만 하고(observe), 기록된 결정 뒤에 실패해요.

## Non-goals

- `src/` 의 제품 코드를 바꾸지 않아요. 분류하다 검사 없는 HOME 쓰기가 나오면 멈추고 제품 작업을 따로 만들어요.
- 실행 테스트(`tests/home_write_cli.rs`)는 더하지 않아요.
- 메서드 호출(`.save()` 같은 도우미, `cap_std` `Dir` 메서드), `Read` 함수가 시작하는 프로세스, 값으로 넘긴 도우미를 거친 쓰기는 계속 놓쳐요.
- 이름을 바꿔(`as`) 또는 glob 으로 가져온 함수, `home` 이 없는 이름의 값에 하는 join, 더 긴 호출 사슬 뒤의 join, 함수 인자로 받은 별칭은 계속 놓쳐요.
- 묶은 블록 안에서 묶기 전에 쓴 같은 이름은 지역 값으로 봐요.

## Requirements

- REQ-1: The `home_write_scan` test shall require the resolver call list to hold every function that a line of either table classes `Resolver`.
- REQ-2 (REQ-1): If a line classed `Resolver` names a function that the resolver call list does not hold, then the `home_write_scan` test shall report one line that names the file and the function.
- REQ-3: The `home_write_scan` test shall count a call of a listed function through a module that re-exports it under the same name.
- REQ-4: The `home_write_scan` test shall count one resolver call for a listed name that stands as a value after `return`, before `as`, as the whole body of a closure, or outside the block of every binding of that name in its function.
- REQ-5: The `home_write_scan` test shall pair each function classed `Read` with every function that it calls by a module path, by `Self`, by a name of its own file or by an imported name and that holds a standard-library write or reaches one through such calls.
- REQ-6 (REQ-5): If such a pair is not in the helper write exception list, then the `home_write_scan` test shall report one line that names the caller and the called function.
- REQ-7 (REQ-6): If an entry of the exception list has no reason or matches no found pair, then the `home_write_scan` test shall report one line that names the entry.
- REQ-8: The `home_write_scan` test shall count one resolving use for a join, onto a value whose name holds `home`, of a constant or static whose value spells the state folder, or of a `let` name bound to such a constant in the same function.
- REQ-9: While the switch of these rules is off, the `home_write_scan` test shall print the lines of these rules and their count without failing on them.
- REQ-10: While the switch of these rules is off, the `home_write_scan` test shall fail on every line that it fails on before this change.
- REQ-11: When a recorded decision turns the switch of these rules on, the `home_write_scan` test shall fail on every line of these rules · failure: none — until that decision REQ-9 holds.
- REQ-12: The run of the checked-in sources shall count and judge with the checked-in switch values.

## Acceptance

- AC-1 (REQ-1, REQ-2): `Resolver` 로 분류했지만 호출 목록에 없는 함수를 심으면 파일과 함수가 든 줄이 하나 나와요. 목록에 있으면 없어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_resolver_row_outside_the_call_list_is_reported)'`
- AC-2 (REQ-3): 더한 전달 함수를 새로 부르는 심은 함수와, `ledger::ledger_path` 로 부르는 심은 함수에서 그 함수의 줄이 나와요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_new_call_of_a_forwarding_function_is_reported)'`
- AC-3 (REQ-4): `return 이름`, `이름 as F`, 이름 하나뿐인 클로저, 묶은 블록 밖의 값 사용은 세고, 묶은 블록 안의 지역 값, 필드, 패턴은 세지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(every_value_spelling_of_a_listed_name_is_counted)'`
- AC-4 (REQ-5, REQ-6): `Read` 함수가 쓰기 도우미를 한 단계, 두 단계, import 한 이름으로 부르는 심은 소스는 줄이 나오고, 읽기만 하는 도우미, 메서드 호출, 문자열, 주석, 테스트 모듈은 줄이 없어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_write_through_a_helper_in_a_read_function_is_reported)'`
- AC-5 (REQ-6, REQ-7): 이유가 있는 예외 쌍은 줄이 없고, 이유가 비었거나 맞는 쌍이 없는 예외는 줄이 나와요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_helper_write_exception_holds_only_its_named_pair)'`
- AC-6 (REQ-8): 같은 파일의 상수, import 한 상수, 별칭 상수를 다시 가리키는 상수, 지역 `let` 별칭을 HOME 값에 join 하면 줄이 나오고, 값이 다른 같은 이름의 상수와 프로젝트 루트 join 은 줄이 없어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_state_folder_alias_joined_onto_a_home_is_counted)'`
- AC-7 (REQ-9, REQ-10): 전환값이 꺼진 판정에 기존 규칙의 차이와 이번 규칙의 차이를 주면 기존 줄만으로 실패하고 이번 줄은 알림 목록에 있어요. 고치기 전에 있던 테스트는 모두 통과해요. · verify: `cargo nextest run --offline --locked --test home_write_scan`
- AC-8 (REQ-12): 저장소 실행이 쓰는 함수에 이번 규칙 또는 이전 새 규칙의 차이가 든 심은 소스를 주면, 체크인된 전환값대로 실패하거나 알려요. 그 함수 안의 전환값을 `false` 로 바꾸면 이 테스트가 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_repository_run_judges_with_the_checked_in_switches)'`
- AC-9 (REQ-9): 체크인된 소스의 실행이 통과하고 알림 줄 수를 출력해요. 그 수를 Result 에 적어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(every_home_root_use_in_product_code_is_classified)' --success-output immediate`
- AC-10 (REQ-11): 전환값이 켜지면 이번 규칙의 차이 하나로 판정이 실패하고, 체크인된 전환값이 켜져 있어요. 전환 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_helper_and_alias_rules_fail_the_run_after_the_switch)'`

## Scope

- write: `.moai/specs/SPEC-20261201-home-scan-misses/spec.md`
- write: `tests/home_write_scan.rs`
- write: `tools/repo_scans.json` 의 home-write-check 설명 한 항목(공유 파일이라 card line-lease 로 짧게 써요)
- read-only: `tests/home_write_cli.rs`, `tests/repo_scans_table.rs`, `.moai/specs/SPEC-20261130-home-scan-shapes/spec.md`
- forbidden: `src/`

## Plan

1. 저장소 실행의 판정을 함수 하나로 묶고 AC-8 부터 써요. 이번 규칙의 전환값(꺼짐)과 알림 틀을 더해요(AC-7).
2. 모양 2와 4의 탐지(AC-3, AC-6), 모양 1의 목록 규칙과 재수출(AC-1, AC-2).
3. 모양 3의 도우미 규칙과 예외 목록(AC-4, AC-5).
4. 새 줄의 함수를 읽어 호출 표와 행을 채워요. 검사 없는 HOME 쓰기가 나오면 멈춰요. 첫 랜딩(observe).
5. 통합 tip 에서 이번 규칙의 알림 0줄을 연속 두 tip 에서 확인하고, 새 호출 표 `Entry` 줄마다 `cli:` 이름이나 `no_runtime:` 이유를 확인한 뒤, 기록된 결정으로 전환값을 켜요(AC-10). 두 번째 랜딩.

## Risks

- 호출 목록이 늘어 `src/` 를 고치는 작업이 `tests/home_write_scan.rs` 도 고치는 일이 많아져요. 그 파일은 한 번에 한 작업만 잡아요.
- 모양 3은 이름으로 호출을 맞춰요. 같은 파일의 같은 이름 함수와 모듈 경로가 겹치는 함수는 함께 잡힐 수 있어요.
- 모양 3은 여러 단계를 따라가므로, 먼 도우미에 쓰기를 하나 더하면 관계없어 보이는 `Read` 함수의 줄이 생길 수 있어요.
- 분류하다 검사 없는 쓰기가 나오면 제품 작업이 먼저 필요하고 전환이 늦어져요.
- Non-goals 에 적은 놓침은 남아요. 이 SPEC 을 닫아도 메서드 호출을 거친 쓰기는 잡히지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 호출 표나 행에서 `Resolver` 인 함수는 호출 목록에 있어야 하고, 더하며 새로 `Resolver` 가 되는 함수도 같아요 (대안: 지금 8개만 더하기, 반환 타입에 `Path` 가 든 함수를 모두 더하기) | 분류 줄이 이미 "경로를 넘긴다"를 적어요. 한 번 더하기만 하면 다음 전달 함수를 다시 놓쳐요. 반환 타입 안은 비용을 재지 않았어요 | 규칙을 빼고 더한 목록 항목과 표 줄을 지움 |
| D-2 | 재수출한 이름은 호출 목록에 그 모듈의 항목을 하나 더 적어요 (대안: `pub use` 를 탐지기가 따라가기) | 지금 해당은 `ledger::ledger_path` 하나예요(글자 검색) | 항목을 지움 |
| D-3 | 값으로 넘기는 네 모양을 모두 세고, 같은 이름을 묶는 함수는 묶은 블록 밖의 사용만 세요 (대안: 그런 함수의 모든 사용을 알려 이름을 바꾸게 하기, 놓침으로 두기) | 블록 밖은 지역 값일 수 없어요 | 규칙을 뺌 |
| D-4 | 도우미를 거친 쓰기는 호출을 여러 단계 따라가 잡고, 실제로 HOME 에 쓰지 않는 쌍은 이유를 적은 예외 목록에 둬요 (대안: 한 단계만, 쓰기 도우미 이름의 고정 목록) | 한 단계는 `card export` 를 놓쳐요(위 측정). 고정 목록은 새 도우미를 놓쳐요 | 규칙과 예외를 지움 |
| D-5 | 별칭은 상태 폴더 값을 가진 상수·static 과 같은 함수의 `let` 이름이에요 (대안: 이름 `STATE_DIR` 만 세기) | 같은 이름 `STATE_DIR` 이 다른 값인 곳이 세 곳이에요 | 규칙을 뺌 |
| D-6 | 이번 규칙은 자기 전환값을 갖고 observe 에서 시작해요. 새로 더한 호출 목록 항목에서 나온 줄도 이번 규칙의 줄이에요(목록을 따로 둬서 이미 켜진 규칙의 판정은 그대로예요). 연속한 두 통합 tip 의 0줄, 호출 표 `Entry` 줄의 실행 행 이름이나 `no_runtime` 이유, 리더의 기록된 결정이 있으면 켜요 (대안: 한 번에 enforce) | 내부 규칙 "막는 새 검사는 observe 부터" 와 이전 SPEC 의 D-9 | 전환값을 끔 |
| D-7 | 분류하다 검사 없는 HOME 쓰기를 찾으면 멈추고 제품 작업을 따로 만들며 전환은 기다려요 (대안: 사용자가 예외에 더하기) | 이전 SPEC 의 D-4 | 해당 없음 |
| D-8 | 저장소 실행의 세기와 판정은 함수 하나가 맡고, 테스트가 같은 함수로 심은 소스를 판정해요 (대안: 지금 모양을 두기) | 지금은 전환값 배선을 잡는 테스트가 없어요 | 함수를 다시 풀어 씀 |

## Interview

- Q1: 전달 함수는 어디까지 호출 목록에 넣나요? → A: `Resolver` 로 분류한 것 모두(D-1). 다른 안은 지금 8개만, 반환 타입에 `Path` 가 든 함수 모두였어요.
- Q2: 읽기로 분류한 함수가 도우미를 거쳐 쓰는 경우는 어떻게 잡나요? → A: 여러 단계 따라가기(D-4). 다른 안은 한 단계만, 쓰기 도우미 고정 목록이었어요.
- Q3: 기록만 하는 모드로 먼저 랜딩하고 조건을 채운 뒤 막는 모드로 바꾸나요? → A: 기록 먼저(D-6). 다른 안은 한 번에 막기였어요.
- Q4: D-2·D-3·D-5·D-7·D-8 은 표의 기본값으로 두나요? → A: 모두 기본값.
- Q5: 남는 놓침 다섯 가지를 이 카드 기준 밖에 두고 개정 1 을 승인하나요? → A: 승인, 남는 놓침은 새 카드로.
