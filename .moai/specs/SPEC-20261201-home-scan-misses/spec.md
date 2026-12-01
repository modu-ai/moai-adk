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

## Result

두 번에 나눠 랜딩해요. 이번은 첫 랜딩(observe)이에요. 이 Result 의 AC 줄은 커밋 `2f137e743a`(base `6011f07e40`)에서 2026-12-01(UTC)에 각 verify 명령을 적힌 그대로 슬롯 안에서 돌린 결과예요. 그 뒤 소스에서는 예외 이유 문장 하나만 바꿨어요(상태 폴더 이름을 글자로 적어 `test_tables` 체크가 거절했어요). 바꾼 내용으로 대상 전체를 다시 돌려 23 passed 였어요. 전환값 `LATER_RULES_ENFORCED` 는 꺼져 있고 `NEW_RULES_ENFORCED` 는 켜진 채예요. `src/` 는 바꾸지 않았고, 이 SPEC 과 레지스트리 설명 말고 바꾼 파일은 `tests/home_write_scan.rs` 뿐이에요.

- AC-1: met — `a_resolver_row_outside_the_call_list_is_reported` 1 passed.
- AC-2: met — `a_new_call_of_a_forwarding_function_is_reported` 1 passed.
- AC-3: met — `every_value_spelling_of_a_listed_name_is_counted` 1 passed.
- AC-4: met — `a_write_through_a_helper_in_a_read_function_is_reported` 1 passed.
- AC-5: met — `a_helper_write_exception_holds_only_its_named_pair` 1 passed.
- AC-6: met — `a_state_folder_alias_joined_onto_a_home_is_counted` 1 passed.
- AC-7: met — `home_write_scan` 대상 전체 23 passed.
- AC-8: met — `the_repository_run_judges_with_the_checked_in_switches` 1 passed.
- AC-9: met — `every_home_root_use_in_product_code_is_classified` 1 passed, 출력은 `0 new-rule lines` 와 `0 later-rule lines` 예요.
- AC-10: not met — 전환 랜딩의 기준이에요. 테스트 `the_helper_and_alias_rules_fail_the_run_after_the_switch` 는 아직 쓰지 않았어요.

### 고치기 전 실패

각 단계에서 바꾸기 전에 대상 전체를 돌렸고, 실패는 모두 단언 실패였어요.

- 전환값 배선: 16개를 돌려 새 테스트 2개 실패.
- 값으로 넘기기와 별칭: 19개를 돌려 4개 실패.
- resolver 목록: 21개를 돌려 3개 실패.
- 도우미 규칙: 23개를 돌려 2개 실패.

분류 단계는 테스트를 더하지 않았고, 이 SPEC 이 더한 `a_new_call_of_a_forwarding_function_is_reported` 의 단언을 바꿨어요. `LATER_RESOLVER_CALLS` 의 항목 11개는 `ROOT_CALLS` 에도 있어서, 모듈 경로를 붙인 호출은 기존 규칙의 줄로 남아요. 테스트는 이제 그 호출에는 기존 규칙의 줄을, 정의 파일에서 이름만으로 부른 호출에는 이번 규칙의 줄을 기대해요.

### 뮤턴트

`2f137e743a` 에서 마지막으로 돌린 뮤턴트는 10개이고 모두 exit 100 이었어요.

- `judge_lines` 에서 전환값 무시하기.
- `repository_run` 의 이전 새 규칙 전환값을 `false` 로 바꾸기.
- `repository_run` 의 이번 규칙 전환값을 `true` 로 바꾸기.
- 값으로 넘기기 세기 끄기.
- 별칭 맞추기 끄기.
- 이번 규칙 표의 분류 규칙 빼기.
- 목록 밖 `Resolver` 줄 빼기.
- `LATER_RESOLVER_CALLS` 로 세는 사용 끄기.
- 호출한 함수로 쓰기를 전파하는 부분 빼기.
- 예외를 부르는 함수 하나만으로 넓히기.

### 센 값

- 분류 전 이번 규칙의 줄은 52개였어요: resolver 호출 41, 별칭 join 2, 도우미 쌍 9. 41은 Intent 에서 잰 38에 `ledger::ledger_path` 재수출로 부른 제품 호출 3곳을 더한 수이고, 도우미 쌍 9개는 잰 쌍과 같아요.
- 분류 뒤에는 0줄이에요. `LATER_CALL_ROWS` 63줄, `LATER_JOIN_ROWS` 2줄, `HELPER_WRITE_EXCEPTIONS` 9개를 적었어요.
- `LATER_RESOLVER_CALLS` 는 후속 세 차례를 거쳐 9개에서 25개로 늘었어요.
- 새 `Entry` 줄은 모두 `cli:` 로 시작해요.

### D-7 확인

알림 줄의 함수를 읽은 결과, 쓰기 검사 없이 HOME 에 쓰는 곳과 어느 분류에도 맞지 않는 줄은 찾지 못했어요. 함수 읽기는 구현 에이전트가 했어요. 레인은 `card export` 예외(`resolve_out` 이 상태 폴더 안의 폴더를 거절해요), `apply::recover` 와 `guard_recoverable_path`, 예외 뒤의 영수증 도우미 호출이 모두 `create` 에 `false` 를 넘기는 것을 다시 읽었어요.

### 설계에 적히지 않아 구현에서 정한 것

- 이번 규칙만 세는 사용은 자기 표(`LATER_CALL_ROWS`, `LATER_JOIN_ROWS`)에만 담아요. 그래서 전환값이 꺼진 동안 기존 규칙과 이전 새 규칙의 판정은 달라지지 않아요.
- 예외 하나는 부르는 함수와 불리는 함수의 쌍을 덮어요. 같은 불리는 함수를 거치는 쓰기 경로가 나중에 늘어도 그 쌍은 알리지 않아요.
- `apply::recover` 는 `WayOut` 으로 분류했어요. SPEC-20261127-home-write-check 는 `apply-recover` 를 막지 않아요. 이 함수는 받은 프로젝트 아래에만 써요. `guard_recoverable_path` 가 영수증 저장 경로 말고도 `.moai/` 경로를 막는 것은 프로젝트 상태 폴더가 `.moai` 가 아닐 때뿐이에요.

### 그대로 둔 것

이 SPEC 의 어느 규칙도 알리지 않아서 바꾸지 않았어요.

- 기존 `Resolver` 행 가운데 폴더를 만드는 함수가 있어요: `update::host_receipt_path`(`create` 가 `true` 일 때), `home_root::adopt_new`, `home_routing` 과 `home_style` 의 `new_receipt_dir`.
- `resolve_host_receipt` 는 앞선 두 표(`ROWS`, `CALL_ROWS`)에서 분류가 달라요.

### Non-goals 밖의 놓침

구현하면서 코드를 읽어 본 것이고 테스트로 확인하지 않았어요. 모듈 문서의 "Not seen" 목록도 함께 보세요.

- 호출 경로나 인자에 HOME 이름이 있는 호출의 결과에 별칭을 join 하면 어느 규칙도 세지 않아요. REQ-8 은 이름에 `home` 이 든 값에 하는 join 만 말해요. join 인자에 `MOAI_DIR` 이나 `HOME_STATE_DIR` 이름이 그대로 있으면 이전 새 규칙인 호출 결과 join 규칙이 세요.
- 형식 문자열 안에 담긴 이름은 별칭 사용으로 보지 않아요.
- 재수출을 거쳐 부른 함수는, 그 모듈의 호출 목록 항목이 없으면 resolver 호출로 세지 않아요. 도우미 규칙은 재수출 경로로 부른 도우미를 짝짓지 않아요.

### 확인하지 않은 것

AC-10, Linux 와 Windows 테스트는 돌리지 않았어요. 전환 조건(D-6)은 아직 채우지 않았어요. 연속한 두 통합 tip 의 이번 규칙 0줄과 리더의 기록된 결정이 남아 있어요.
