---
id: SPEC-20261130-home-scan-shapes
title: "HOME 쓰기 스캔이 못 세는 모양"
status: approved
revision: 1
created: 2026-11-30
parent: SPEC-20261127-home-write-check
approval:
  by: user
  at: 2026-11-30
  basis: "레저 노트 11753(리더 기록: 사용자가 리더 세션의 질문 도구에서 head 4e2defa932 와 digest sha256:d7c12ac5…d51916 을 적은 질문에 '모두 추천안으로 승인 (추천)'을 골랐어요)을 근거로 이 레인이 옮겨 적었어요. 이 레인은 그 선택을 직접 보지 않았고, 사용자는 이 SPEC 의 글을 직접 보지 않았어요. 질문에 적힌 것은 D-1, D-5 의 표준 라이브러리 쓰기 규칙, D-6, 모양 3의 카드 기준 추가, D-7, D-8, D-9, 구현 순서예요. D-2, D-3(bundle 쓰기 네 함수의 예외), D-4, D-10 과 D-5 의 놓침은 질문에 따로 적히지 않았고, 승인한 digest 에 들어 있어요"
  digest: "sha256:d7c12ac5389e90d28b20000177bead8674eefc7b5cd3a2e852fac51658d51916"
---

# HOME 쓰기 스캔이 못 세는 모양

## Intent

`tests/home_write_scan.rs` 는 HOME 상태 폴더를 푸는 정해진 호출과, 이름에 `home` 이 든 값에 상태 폴더를 `join` 한 곳만 세요. 그래서 새 HOME 쓰기가 다음 네 모양으로 들어오면 스캔이 통과해요.

1. `Resolver` 행 함수를 불러 받은 경로에 새로 쓰기
2. `Read` 행 함수 안에 쓰기를 더하기
3. `.join` 앞이 호출 결과인 모양(`Path::new(home).join(..)`)
4. 받는 값 이름에 `home` 이 없는 모양(`src/heavy_slot.rs:722` 의 `h.join(".moai")`)

앞의 둘은 부모 SPEC 의 스캔 정의(HOME 루트 해석 함수의 사용) 밖이고, 셋째는 지금 어디에도 적혀 있지 않고, 넷째는 부모 SPEC 의 Risks 에 있어요. 이 SPEC 은 모양마다 스캔 규칙, 실행 테스트, 알려진 놓침 가운데 하나를 정해요. 아래 요구사항과 수용 기준은 Interview 의 추천안을 고른 경우예요. 다른 선택이면 요구사항을 고쳐 다시 승인받아요.

### 모양별 비용

head `bfb7d7e8b3` 에서 2026-11-30(UTC)에 글자 검색과 읽기로 센 것이에요. 컴파일러나 탐지기로 잰 값이 아니에요. `Read` 행 45개와 `Resolver` 행 37개는 검색으로 다시 확인했고, 모양 4의 직접 join 52곳은 검색으로 50곳을 다시 세고 나머지 2곳(`ops/spec.rs:322`, `project_update/leftovers.rs:328`)은 읽어서 확인했어요. 호출자 수와 실행 테스트가 닿는 수는 조사 결과를 그대로 적었어요.

- 모양 1: 호출 지점 171곳, 부르는 함수 132개(행 있음 75, 없음 57). 없는 57개 가운데 쓰는 함수는 24개(받은 경로에 쓰기 21, 부른 함수가 쓰기 3), 쓰지 않는 함수는 33개(58%)예요. 값으로 넘기는 곳을 세면 하나가 늘어요. 호출 표는 이미 행이 있는 75개 함수에 더한 호출도 잡고, 표에 없는 호출자만 보는 대안은 그것을 놓쳐요.
- 모양 2: 표준 라이브러리 쓰기를 본문에 직접 둔 `Read` 함수는 0개예요. 도우미를 거쳐 파일을 쓰는 것은 `card export` 하나(`--out` 폴더)이고, 프로세스를 시작하는 것은 9개예요. HOME 스냅숏을 비교하는 실행 테스트는 45행 가운데 39행이 닿는 명령을 돌려요(함수 진입은 안 봤어요).
- 모양 3: 제품 코드에 0곳이에요.
- 모양 4: 모두 세면 새 줄이 55개예요(직접 join 52, `format!` 3). HOME 은 2곳(`heavy_slot.rs:722` 경로 비교, `state_root.rs:745` 읽기), HOME·프로젝트 겸용 1곳(`state_root.rs:545` 읽기), 프로젝트나 워크트리 루트 49곳, 그 밖 3곳이에요. HOME 에 쓰는 곳은 찾지 못했어요.
- 카드의 네 모양 밖: `home` 이 든 이름의 값에도 별칭 상수를 join 하면 세지 않아요(`home_workdir.rs:71` `STATE_DIR`, `home_layout.rs:235` `moai`, `recovery.rs:113` `new`).

## Docs

`src/` 를 고치는 사람에게 달라지는 것: HOME 루트를 돌려주는 함수를 새로 부르면 스캔의 호출 표에 줄이 있어야 하고, `Read` 로 분류된 함수에 표준 라이브러리 쓰기를 넣으면 스캔이 그 호출을 알려요. 예: `Read` 함수에 `std::fs::write(path, ..)` 를 더하면 파일, 함수, 호출 이름이 든 한 줄이 나와요. 처음에는 알리기만 하고(observe), 기록된 결정 뒤에 실패해요.

## Non-goals

- `src/` 의 제품 코드를 바꾸지 않아요. 스캔이 검사 없는 쓰기를 새로 찾으면 후속 작업으로 넘겨요(D-4).
- 실행 테스트(`tests/home_write_cli.rs`)는 더하지 않아요.
- 받는 값 이름에 `home` 이 없는 join(D-7), 별칭 상수 join(D-8), 한 번 더 감싼 경로 함수의 호출자(D-2), 프로젝트 도우미 함수를 거친 쓰기(D-5)는 잡지 않아요.
- `bundle add`·`bundle remove` 에 쓰기 검사를 거는 일은 별도 후속 작업이에요(D-3).

## Requirements

- REQ-1: When a product function under `src/` calls a function on the resolver call list, the `home_write_scan` test shall count one resolver call for that file and function.
- REQ-2 (REQ-1): IF the counted calls of a function differ from its resolver call table lines, THEN the `home_write_scan` test shall report one line that names the file and the function.
- REQ-3: The `home_write_scan` test shall keep the resolver call list as its own constant, apart from the rows that either table holds.
- REQ-4: The `home_write_scan` test shall apply the class rules of the existing rows to every resolver call table line.
- REQ-5: The `home_write_scan` test shall accept the exception class only for the bundle writers that this SPEC names.
- REQ-6: When the scan reads the body of a function classed `Read` in either table, the `home_write_scan` test shall look for each standard-library write on the write list of this SPEC.
- REQ-7 (REQ-6): IF the body holds such a write, THEN the `home_write_scan` test shall report one line that names the file, the function and the call.
- REQ-8: When the receiver of a state folder join is a call result whose callee or argument names a HOME, the `home_write_scan` test shall count the join as a resolving use.
- REQ-9 (REQ-8): IF such a use has no row, THEN the `home_write_scan` test shall report one line that names the file and the function.
- REQ-10: While the new rules are in observe, the `home_write_scan` test shall print their lines and the line count without failing on them.
- REQ-11: While the new rules are in observe, the `home_write_scan` test shall fail on every line of the earlier rules.
- REQ-12: When a recorded decision switches the new rules to enforce, the `home_write_scan` test shall fail on every line of the new rules · failure: none — until that decision REQ-10 holds.

## Acceptance

- AC-1 (REQ-1, REQ-2): 표에 없는 함수가 호출 목록의 함수를 불러 쓰는 심은 소스에서 그 함수 이름이 든 줄이 나오고 판정이 실패해요. 개수가 1인 줄의 함수가 두 번 부르면 한 줄이 더 나와요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_new_call_of_a_listed_resolver_is_reported)'`
- AC-2 (REQ-1): 정의 파일 안의 맨 이름 호출, `Self::`, `super::`, 여러 줄 묶음 import 뒤의 맨 이름, 값으로 넘기기를 세요. 다른 모듈의 같은 이름, 같은 이름의 메서드, 문자열, 테스트 모듈은 세지 않아요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(every_spelling_of_a_resolver_call_is_counted)'`
- AC-3 (REQ-3, REQ-4): 호출 표의 `Entry` 줄에 검사가 없거나, `Under` 가 입구 행을 가리키지 않거나, `Unknown` 이거나, 이유가 비면 줄이 나와요. 기존 표에 그 `Resolver` 행이 없어도 호출은 세요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_resolver_call_table_holds_the_row_class_rules)'`
- AC-4 (REQ-5): 이름을 적은 네 함수 밖에 예외 분류를 붙이면 줄이 나와요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_exception_class_is_refused_outside_the_named_functions)'`
- AC-5 (REQ-6, REQ-7): 쓰기 목록의 호출마다 그것을 넣은 `Read` 함수를 심으면 호출마다 한 줄이 나오고 판정이 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_direct_write_in_a_read_function_is_reported)'`
- AC-6 (REQ-6): 비교용 `fs::write` 는 줄이 나오고, `state_root::create_dir`, `.write_area`, 읽기만 하는 `OpenOptions`, 문자열, 주석은 줄이 없어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_write_look_alike_in_a_read_function_is_not_reported)'`
- AC-7 (REQ-8, REQ-9): `Path::new(home)`, `PathBuf::from(user_home)`, `"HOME"` 문자열이 든 호출 결과에 상태 폴더를 join 한 심은 소스는 줄이 나와요. `Path::new(root)` 의 join 은 줄이 없어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_state_folder_join_on_a_home_call_result_is_counted)'`
- AC-8 (REQ-10, REQ-11): 전환값이 꺼진 판정에 기존 규칙의 차이 하나와 새 규칙의 차이 하나를 주면 기존 줄만으로 실패하고, 새 줄은 알림 목록에 있어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(new_rule_lines_are_observed_while_earlier_lines_fail)'`
- AC-9 (REQ-10, REQ-12): 체크인된 소스의 실행이 통과하고 알림 줄 수를 출력해요. 그 수가 0 인 것은 출력에서 읽어 Result 에 적어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(every_home_root_use_in_product_code_is_classified)' --success-output immediate`
- AC-10 (REQ-12): 전환값이 켜지면 새 규칙의 차이 하나로 판정이 실패하고, 체크인된 전환값이 켜져 있어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_new_rules_fail_the_run_after_the_switch)'`

## Scope

- write: `.moai/specs/SPEC-20261130-home-scan-shapes/spec.md`
- write: `tests/home_write_scan.rs`
- write: `tools/repo_scans.json` 의 `home-write-check` 설명 한 항목(공유 파일이라 `card line-lease` 로 짧게 써요)
- read-only: `tests/home_write_cli.rs`, `tests/repo_scans_table.rs`, `.moai/specs/SPEC-20261127-home-write-check/spec.md`
- forbidden: `src/`

## Plan

먼저 필요한 것: `SPEC-20261123-home-state-retire` 의 다음 조각이 랜딩돼 `tests/home_write_scan.rs` 가 비어야 해요. 그 조각은 `Resolver` 행 둘을 없애고 행 넷의 개수를 바꿔서, 그 tip 에서 아래 숫자를 다시 세요.

1. observe 틀: 판정 함수가 기존 줄, 새 줄, 전환값을 받아요. 실패하는 테스트(AC-8)부터 써요.
2. 호출 목록과 호출 표(처음에는 빈 표), 탐지(AC-1~AC-3). 맨 이름은 정의 파일과 import 한 파일에서만 세고, 기존 `ROOT_CALLS` 가 이미 세는 표기는 다시 세지 않아요. would-block 을 기록해요.
3. `Read` 본문 규칙(AC-5, AC-6). 쓰기 목록: `fs::` 의 `write`·`create_dir`·`create_dir_all`·`remove_file`·`remove_dir`·`remove_dir_all`·`rename`·`copy`·`hard_link`·`set_permissions`·`symlink`, `File::create`·`create_new`, `DirBuilder`, `.write`·`.append`·`.create`·`.create_new`·`.truncate` 를 쓰는 `OpenOptions`.
4. 호출 결과 join 규칙(AC-7): `.join` 앞의 짝 괄호를 거슬러 올라가 호출 이름과 인자를 봐요.
5. 호출 표를 모두 읽어 분류하고 예외 줄을 더해요(AC-4). 검사 없는 쓰기를 새로 찾으면 멈춰요(D-4). would-block 과 오탐 수를 Result 에 적고 첫 랜딩(observe).
6. 통합 tip 에서 0줄을 두 번 확인하고 결정이 기록되면 전환값을 켜고(AC-10) 레지스트리 설명을 고쳐 두 번째 랜딩. 심은 쓰기가 실행을 실패시키는 것은 이 head 부터예요.

## Risks

- 요구사항이 못 잡는 것: 한 번 더 감싼 경로 함수의 호출자, 도우미 함수와 `cap_std` `Dir` 메서드를 거친 쓰기, 이름을 바꿨거나 glob 으로 가져온 호출, 표준 라이브러리 함수를 맨 이름으로 가져온 쓰기, `Read` 함수가 시작하는 프로세스, `home` 이 없는 이름의 join, 별칭 상수 join, 더 긴 호출 사슬.
- 전환 뒤에는 쓰지 않는 새 호출도 표가 없으면 실패해요(지금 표에 없는 호출자 57곳 중 33곳은 쓰지 않아요). `src/` 를 고치는 작업이 `tests/home_write_scan.rs` 도 고쳐야 하고, 그 파일은 한 번에 한 작업만 잡아요.
- 분류하다가 검사 없는 쓰기가 나오면 제품 작업이 따로 필요하고 전환이 늦어져요.
- 예외 분류는 검사 게이트에 새로 생기는 통과 길이에요. REQ-5 가 대상 함수를 고정해요.
- 행의 열쇠가 파일과 함수 이름이라 한 파일의 같은 이름 함수는 줄을 함께 써요.
- 같은 이름이 여러 모듈에 있어서(`state_root`, `new_receipt_dir`, `lock_path`, `manifest_path` 등) 이름만 맞추면 틀려요. AC-2 가 확인해요.
- nextest 는 통과한 테스트의 출력을 감춰요. 알림 줄은 `--success-output immediate` 로 봐요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 모양 1은 호출 표 규칙: 호출 목록의 함수를 부르는 (파일, 함수)마다 개수와 분류를 적어요 (대안: 지금 표에 없는 호출자만 있는지 보기, 쓰는 호출자만, 실행 테스트, 알려진 놓침) | 초안 기본값, 사용자 승인 때 확인 | 호출 표와 규칙을 지움 |
| D-2 | 호출 목록은 지금의 `Resolver` 함수로 고정하고 그 경로를 돌려주기만 하는 함수의 호출자는 알려진 놓침이에요 (대안: 그 함수들도 목록에 넣기) | 초안 기본값, 사용자 승인 때 확인 | 목록에 더함 |
| D-3 | `user_assets.rs` 의 `save_manifest`·`acquire_user_lock`·`clear_journal`·`write_journal` 은 부모 SPEC D-32 를 가리키는 고정 예외 분류예요 (대안: bundle 검사 작업이 먼저 랜딩되기를 기다리기) | 초안 기본값, 사용자 승인 때 확인 | bundle 두 명령에 검사를 건 뒤 예외를 지움 |
| D-4 | 분류하다가 검사 없는 다른 쓰기를 찾으면 멈추고 제품 작업을 따로 만들며 전환은 기다려요 (대안: 사용자가 예외에 더하기) | 초안 기본값, 사용자 승인 때 확인 | 해당 없음 |
| D-5 | 모양 2는 표준 라이브러리 쓰기만 보는 본문 규칙이고 도우미를 거친 쓰기와 프로세스 시작은 알려진 놓침이에요 (대안: `Command::new` 더하기, 도우미 이름 더하기, 실행 테스트) | 초안 기본값, 사용자 승인 때 확인 | 규칙을 지움 |
| D-6 | 모양 3은 스캔 규칙이에요 (대안: 알려진 놓침) | 초안 기본값, 사용자 승인 때 확인 | 규칙을 지움 |
| D-7 | 모양 4는 알려진 놓침이에요 (대안: 상태 폴더 join 을 모두 세기, 제품 코드의 변수 이름 바꾸기) | 초안 기본값, 사용자 승인 때 확인 | 규칙을 더함 |
| D-8 | 별칭 상수 join(`home_workdir.rs` 의 `STATE_DIR` 등 세 곳)은 알려진 놓침이에요 (대안: 공개 상수 `home_workdir::STATE_DIR` 만 세기) | 초안 기본값, 사용자 승인 때 확인 | 규칙을 더함 |
| D-9 | 새 규칙은 코드 안의 전환값으로 observe 에서 시작하고, 통합 tip 에서 두 번 연속 0줄, 호출 표의 모든 `Entry` 줄에 실행 행 이름이나 `no_runtime` 이유, 리더의 기록된 결정이 있으면 켜요 (대안: 환경 변수, observe 없이 바로 켜기) | 내부 규칙 "막는 새 검사는 observe 부터" | 전환값을 끔 |
| D-10 | 호출하지 않고 값으로 넘기는 사용도 세요 (대안: 알려진 놓침) | 초안 기본값, 사용자 승인 때 확인 | 규칙을 뺌 |

## Interview

답은 2026-11-30 에 사용자가 추천안 전체를 한 번에 승인한 것이에요(승인 근거 참고). 질문마다 따로 고르지 않았어요.

- Q1: 모양 1(`Resolver` 함수로 받은 경로에 쓰기)은 무엇으로 막나요? → A: 호출 표 규칙. 다른 안은 표에 없는 호출자만(57줄, 쓰지 않는 33줄 포함), 쓰는 호출자만, 알려진 놓침이었어요.
- Q2: 모양 2(`Read` 함수 안의 쓰기)는 무엇으로 막나요? → A: 표준 라이브러리 쓰기 본문 규칙(지금 오탐 0, 도우미를 거친 쓰기는 놓침). 다른 안은 프로세스 시작까지(지금 0줄), 도우미 이름까지(안 쟀어요), 실행 테스트(45행 중 39행)였어요.
- Q3: 모양 3(호출 결과 뒤 `.join`)은 어떻게 하나요? → A: 스캔 규칙(지금 0곳이라 오탐 0).
- Q4: 모양 4(이름에 `home` 이 없는 join)는 어떻게 하나요? → A: 알려진 놓침. 모두 세는 안은 새 줄 55개 중 49개가 프로젝트 쪽이었어요.
- Q5: 모양 3·4 를 카드의 수용 기준에 더하나요? → A: 모양 3만 더해요.
- Q6: D-2·D-3·D-4·D-8·D-9·D-10 은 표의 기본값으로 두나요? → A: 모두 기본값. D-2 를 바꾸면 줄이 29개 더 생기고 그 아래 단계는 안 셌어요. D-8 의 별칭 상수 join 은 이번 조사에서 새로 나온 모양이에요.

## Result

두 번에 나눠 랜딩해요. 첫 랜딩(observe)은 전환값을 끈 채였고, 이 Result 의 AC 줄은 전환 랜딩의 마지막 소스 커밋 `8e6df8fae4`(base `6aef34d8a5`)에서 2026-12-01(UTC)에 각 verify 명령을 적힌 그대로 슬롯 안에서 다시 돌린 결과예요. 전환값 `NEW_RULES_ENFORCED` 는 켜져 있고 `src/` 는 바꾸지 않았어요.

- AC-1: met — `a_new_call_of_a_listed_resolver_is_reported` 1 passed.
- AC-2: met — `every_spelling_of_a_resolver_call_is_counted` 1 passed.
- AC-3: met — `the_resolver_call_table_holds_the_row_class_rules` 1 passed.
- AC-4: met — `the_exception_class_is_refused_outside_the_named_functions` 1 passed.
- AC-5: met — `a_direct_write_in_a_read_function_is_reported` 1 passed.
- AC-6: met — `a_write_look_alike_in_a_read_function_is_not_reported` 1 passed.
- AC-7: met — `a_state_folder_join_on_a_home_call_result_is_counted` 1 passed.
- AC-8: met — `new_rule_lines_are_observed_while_earlier_lines_fail` 1 passed.
- AC-9: met — `every_home_root_use_in_product_code_is_classified` 1 passed, 출력 `home-write-scan observe: 0 new-rule lines`. 전환값이 켜진 뒤에는 이 수가 늘 0 이라(새 줄은 실행을 실패시켜요) 새 줄이 없다는 근거는 실행의 통과예요.
- AC-10: met — `the_new_rules_fail_the_run_after_the_switch` 1 passed. 전환값을 켜기 전에는 실패했어요.

### 전환 (D-9)

- 연속한 두 통합 tip 에서 AC-9 verify 명령을 돌렸고 둘 다 `0 new-rule lines`, 1 passed 였어요: `293bf3bc499a` 와 그다음 랜딩 `6aef34d8a567`. 처음에 같은 tip 에서 두 번 잰 것은 리더가 "두 번 연속"으로 보지 않았어요.
- 두 tip 의 호출 표 `Entry` 25줄은 모두 `cli:` 또는 `no_runtime:` 로 시작해요. `293bf3bc499a` 에서 `cli:` 이름 23개가 모두 `tests/home_write_cli.rs` 에 글자로 있는 것을 확인했어요.
- 리더의 기록된 결정: 카드 노트 11861, 측정 tip 을 바로잡은 노트 11863.
- 저장소 실행에 심은 사례: `src/install.rs` 에 표에 없는 호출 목록 함수의 쓰기, `Read` 함수 `read_receipts` 의 `fs::write`, 호출 결과 join 을 잠깐 넣고 AC-9 테스트를 돌리면 세 줄로 실패했어요(exit 100). 그 뒤 되돌려 `src/` 가 커밋과 같은 것을 확인했어요.
- 전환값을 끈 소스와, 켠 채 새 줄을 실패에서 뺀 소스에서 `the_new_rules_fail_the_run_after_the_switch` 가 실패해요(exit 100).
- 레지스트리 `tools/repo_scans.json` 의 `home-write-check` 설명에 새 규칙을 적었어요.

### 센 값

- 호출 목록은 이 tip 의 `Resolver` 함수 35개예요. 빈 호출 표에서 새 규칙의 줄(would-block)은 113개였고 모두 호출 표 규칙의 줄이었어요. `Read` 본문 쓰기와 호출 결과 join 은 0줄이에요.
- 111개 사용을 88줄로 분류했어요: `Entry` 24, `Under` 16, `Read` 34, `Resolver` 9, `BestEffort` 1, 예외 4. 함수 본문 읽기는 구현 에이전트가 했고, 레인은 `Under` 줄의 일부 호출 경로(`save_before_bytes`, `open_locked_journal_in` 등)를 다시 확인했어요.
- 오탐(실제 사용이 아닌데 센 것)은 0개로 보고됐어요.

### D-4 로 멈춘 것

쓰기 검사 없이 HOME 상태 폴더에 쓰는 곳을 두 곳 찾았고 줄을 주지 않았어요. 제품 작업이 따로 필요하고 전환은 그 뒤예요.

- `src/hook_entry.rs` `append_receipt`: 훅 진입점이 실패 영수증을 `~/.moai/projects/<id>/hook-entry.jsonl` 에 덧붙여요.
- `src/install.rs` `record_receipt`: 설치 영수증을 써요. `src/` 에는 부르는 곳이 없어요.

두 곳은 SPEC-20261201-home-receipt-write-check 에서 쓰기 검사를 부르고 호출 표 줄을 얻었어요. 그 랜딩 뒤에 전환했어요.

### 설계에 적히지 않아 구현에서 정한 것

- 전환값이 꺼진 동안 호출 결과 join 은 기존 `ROWS` 행을 채우지 않아요. 채우게 두면 행의 실제 사용을 join 으로 바꾼 경우가 기존 규칙의 줄 없이 지나가요(REQ-11). 그래서 전환 전에 새 join 이 생기면 행으로 덮을 수 없고 알림 줄이 남았어요. 전환 뒤에는 행의 개수가 join 도 담아요.
- 값으로 넘기기(D-10)는 같은 함수가 그 이름을 스스로 묶으면 세지 않아요. `return 이름`, `이름 as F`, 본문이 이름 하나뿐인 클로저는 놓침이에요. 모듈 문서의 "Not seen" 에 적었어요.

### 확인하지 않은 것

`cli:` 이름의 사례가 그 명령의 거절을 실제로 도는지(`tests/home_write_cli.rs` 의 이름만 확인했어요), Linux 와 Windows 실행.
