---
id: SPEC-20261201-home-scan-remaining-misses
title: "HOME 쓰기 스캔에 남은 놓침 다섯 가지를 닫아요"
status: approved
revision: 1
created: 2026-12-01
parent: SPEC-20261201-home-scan-misses
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11954(리더 기록, 2026-12-01): 사용자가 리더 세션의 질문 도구에서 개정 1(head 7da609975f, digest sha256:4e23fd83…155d)을 남는 놓침을 이 카드 기준 밖에 두고 승인할지 묻는 질문에 '승인, 남는 놓침은 그대로 두기 (추천)'을 골랐어요. 같은 노트에서 Q1~Q4 는 한 질문으로 묶어 '모두 추천안 (추천)', Q5 는 '(a) 이 규칙만의 기록 먼저 (추천)'이에요. 남는 놓침은 새 카드를 열지 않고 SPEC 에만 적어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:4e23fd83de1332743540f5786f3f89fea54d3301814bd53981cb1b6a3350155d"
---

# HOME 쓰기 스캔에 남은 놓침 다섯 가지를 닫아요

## Intent

`tests/home_write_scan.rs` 는 `SPEC-20261201-home-scan-misses` 가 범위 밖에 둔 다섯 모양을 놓쳐요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요. 소스는 그 SPEC 의 변경이 랜딩된 뒤에 고쳐요.

### 모양별 측정

NeXT `39beac6436` 의 `src/` 를 2026-12-01(UTC)에 글자 검색과 직접 읽기로 센 값이에요. 스캔과 cargo 는 돌리지 않았어요. 스캔의 읽는 법은 이전 SPEC 의 head `8eed373f74` 를 기준으로 했고, 그 변경은 아직 랜딩 전이에요.

| 모양 | 찾은 곳 | HOME 에 닿는 곳 | 비고 |
|---|---|---|---|
| 1. `Read` 함수가 메서드 호출로 쓰기 | `Read` 함수 71개 중 `card::command::export` 하나, 3곳(`card/export_dir.rs:156, 226, 227`, 깊이 3) | 0 (HOME 상태 폴더 안의 대상은 `export_dir.rs:207` 이 거절해요) | 같은 호출 쌍은 표준 라이브러리 쓰기로 이미 잡혀요 |
| 2. `Read` 함수에서 닿는 프로세스 시작 | `Read` 함수 9개, 10곳 | HOME 경로를 넘기거나 쓰는 곳 3(`install.rs:548`, `worktree_gc.rs:345`, `identity.rs:120`), 나머지 7곳은 안 읽었어요 | 값이나 타입 경로로 부르는 `lsof`, `ps` 2곳은 이름 추적이 닿지 않아요 |
| 3. 이름 바꾸기, glob import | 이름 바꾸기 0, glob 1곳(`home_routing/rules.rs:19` 의 `use super::*;`)에서 호출 5개 | 5 | 지금은 5줄 모두 세지 않아요 |
| 4. 이름에 `home` 이 없는 값에 상태 폴더 `join` | 직접 join 67개(66줄, 함수 46개) | HOME 1(`heavy_slot.rs:722`), HOME 또는 프로젝트 1(`state_root.rs:545`), 별칭 경유 1(`baseline.rs:629`) | 프로젝트 쪽이 62개예요 |
| 5. 상태 폴더 이름을 인자로 받기 | HOME 호출 5곳 | 5 | 프로젝트 호출은 약 37곳(추정)이에요 |

아이 프로세스가 실제로 무엇을 쓰는지, 타입에 따른 메서드, 매크로가 만드는 값, 외부 크레이트의 쓰기는 재지 않았어요.

## Docs

`src/` 를 고치는 사람에게 달라지는 것: `Read` 함수나 그 도우미에 메서드 호출 쓰기나 프로세스 시작을 더하거나, 목록의 함수를 glob 또는 다른 이름으로 가져오거나, `home` 을 다루는 함수에서 상태 폴더를 `join` 하거나, `home` 값과 상태 폴더 이름을 함께 넘기면 `tests/home_write_scan.rs` 의 표나 이유를 적은 목록에 줄이 있어야 해요. 처음에는 알리기만 하고(observe), 기록된 결정 뒤에 실패해요. 개념: HOME 쓰기 스캔.

## Non-goals

- `src/` 의 제품 코드를 바꾸지 않아요. 분류하다 검사 없는 HOME 쓰기가 나오면 멈추고 제품 작업을 따로 만들어요.
- 실행 테스트(`tests/home_write_cli.rs`)는 더하지 않아요.
- 목록 밖의 메서드(`.write(`, 인자 없는 판단이 필요한 `.open(`, 다른 이름의 쓰기 메서드)는 계속 놓쳐요. 도우미 쓰기 예외에 있는 쌍은 그 아래의 새 메서드 쓰기도 가려요.
- `worktree_gc.rs:574` 의 `lsof`(`Read` 함수 8개)와 `home_state.rs:411` 의 `ps`(3개)는 값이나 타입 경로로 불러 계속 놓쳐요(`/proc` 이 없을 때만 실행돼요). `Command::new` 가 아닌 프로세스 시작도 놓쳐요.
- 목록의 함수를 담지 않은 상위 모듈의 이름 바꾸기, 두 단계 이상의 glob, 목록 밖 `ROOT_CALLS` 함수의 glob 은 놓쳐요.
- HOME 위치 `baseline.rs:629`(클로저 인자), `home` 이 없는 값의 별칭 join, 함수 글에 `home` 이 한 번도 없는 join 은 놓쳐요.
- HOME 위치 `key_vault.rs:989`(상수 배열을 받는 클로저 인자), 여러 단계 전달, `FOLDER_NAMES` 밖의 상수는 놓쳐요.

## Requirements

- REQ-1: The `home_write_scan` test shall report the same lines of the earlier rules for one input with the rules of this SPEC present as without them.
- REQ-2: When the scan reads the body of a function that a table classes `Read`, the `home_write_scan` test shall look for a call of a method on the method write list.
- REQ-3 (REQ-2): IF such a call is found and the method write exception list does not hold that function paired with itself, THEN the `home_write_scan` test shall report one line that names the file, the function and the method.
- REQ-4: When a `Read` function calls a function that holds or reaches a standard-library write or a listed method write, the `home_write_scan` test shall pair the two by the walk of the helper write rule.
- REQ-5 (REQ-4): IF such a pair is neither a pair of the helper write rule nor on the method write exception list, THEN the `home_write_scan` test shall report one line that names the caller and the called function.
- REQ-6 (REQ-4): IF an entry of the method write exception list has no reason or matches nothing found, THEN the `home_write_scan` test shall report one line that names the entry.
- REQ-7: When the walk from the `Read` functions reaches a function that calls `Command::new`, the function itself included, the `home_write_scan` test shall count the `Read` functions that reach it.
- REQ-8 (REQ-7): IF the process start list holds no entry for that function with that count and a reason, THEN the `home_write_scan` test shall report one line that names the file, the function and the count.
- REQ-9 (REQ-7): IF an entry of the process start list matches no found function, THEN the `home_write_scan` test shall report one line that names the entry.
- REQ-10: When a product `use` declaration imports by glob a module that holds a function of either earlier resolver call list, the `home_write_scan` test shall count as a glob use every use that a bare import of that name would make it count, in a file that does not define the name.
- REQ-11 (REQ-10): IF the glob uses of a function differ from its call table lines of this SPEC, THEN the `home_write_scan` test shall report one line that names the file and the function.
- REQ-12: When a product `use` declaration brings in under another name a function of `ROOT_CALLS` or of a resolver call list, or a module that holds one, the `home_write_scan` test shall record a renamed import.
- REQ-13 (REQ-12): IF a renamed import is recorded, THEN the `home_write_scan` test shall report one line that names the file and the declared path.
- REQ-14: When a join that no other rule counts names the state folder, by a name of `FOLDER_NAMES` or a string that spells it, inside a function whose signature or body holds a word or string containing `home` in any letter case, the `home_write_scan` test shall count one home-function join.
- REQ-15 (REQ-14): IF the home-function joins of a function differ from the sum held by its join table lines and its non-HOME join entries, THEN the `home_write_scan` test shall report one line that names the file and the function.
- REQ-16 (REQ-14): IF a non-HOME join entry has no reason, THEN the `home_write_scan` test shall report one line that names the entry.
- REQ-17: When a call by path or bare name passes an argument whose last name contains `home` together with a state folder constant, a state folder string, a `format!` that captures or spells the state folder, or a `let` name of the same function bound to such a `format!`, the `home_write_scan` test shall count one folder pass.
- REQ-18 (REQ-17): IF the folder passes of a function differ from its pass table lines, THEN the `home_write_scan` test shall report one line that names the file and the function.
- REQ-19: The `home_write_scan` test shall apply the class rules of the rows to every row table line of this SPEC.
- REQ-20: The `home_write_scan` test shall report, as a line of this SPEC, a function that a table of this SPEC classes `Resolver` and that no resolver call list holds, the list of this SPEC included.
- REQ-21: The `home_write_scan` test shall count the uses of a function on the resolver call list of this SPEC only as uses of this SPEC, held by its call table.
- REQ-22: The `home_write_scan` test shall report, as lines of this SPEC, every write that a function classed `Read` only by a table of this SPEC holds or reaches.
- REQ-23: While the switch of these rules is off, the `home_write_scan` test shall print the lines of these rules and their count without failing on them.
- REQ-24: While the switch of these rules is off, the `home_write_scan` test shall fail on every line that it fails on before this change.
- REQ-25: While the switch of these rules is on, the `home_write_scan` test shall fail on every line of these rules.
- REQ-26: The run of the checked-in sources shall count and judge with the checked-in value of every switch.

## Acceptance

- AC-1 (REQ-2, REQ-3): 목록의 메서드마다 심은 `Read` 함수 본문에서 줄이 하나씩 나오고, 닮은 이름, 문자열, 주석, 테스트 모듈에서는 나오지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_method_write_in_a_read_function_is_reported)'`
- AC-2 (REQ-4, REQ-5): 한 단계와 두 단계 아래 도우미의 메서드 쓰기가 쌍으로 나오고, 표준 라이브러리 쓰기로 이미 잡히는 쌍은 다시 나오지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_method_write_reached_through_a_helper_is_paired_with_its_read_function)'`
- AC-3 (REQ-6): 이유가 있는 예외는 그 쌍만 막고, 이유가 비었거나 맞는 것이 없는 예외는 줄이 나와요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_method_write_exception_holds_only_its_named_pair)'`
- AC-4 (REQ-7, REQ-8): `Read` 함수 본문이나 도우미 뒤의 `Command::new` 가 파일, 함수, 닿는 `Read` 함수 수가 든 줄로 나와요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_process_start_reached_from_a_read_function_is_reported)'`
- AC-5 (REQ-8, REQ-9): 수가 달라지거나, 이유가 비었거나, 맞는 함수가 없는 항목은 줄이 나와요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_process_start_entry_holds_only_its_place_and_count)'`
- AC-6 (REQ-10, REQ-11): 상위 모듈이나 모듈 glob 아래의 호출은 세고, 같은 이름을 그 파일이 정의한 경우와 테스트 모듈은 세지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_listed_function_brought_in_by_a_glob_is_counted)'`
- AC-7 (REQ-12, REQ-13): 이름을 바꾼 함수, 모듈, 묶음의 `self as` 는 줄이 나오고, 트레이트의 `as _` 와 목록 밖 이름은 나오지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_renamed_import_of_a_listed_function_is_reported)'`
- AC-8 (REQ-14, REQ-15): `home` 이 없는 값의 상태 폴더 join 은 `home` 이 나오는 함수에서만 세고, 이전 join 규칙과 두 번 세지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_state_folder_join_in_a_function_that_names_home_is_counted)'`
- AC-9 (REQ-15, REQ-16): HOME 이 아니라는 항목은 그 함수와 수만 막고, 이유가 있어야 해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_non_home_join_entry_holds_only_its_named_function_and_count)'`
- AC-10 (REQ-17, REQ-18): `home` 값 옆의 상수, 문자열, 바로 쓴 `format!`, `let` 으로 묶은 `format!` 을 여러 줄에 걸쳐서도 세고, 프로젝트 루트, 메서드 `join`, 매크로는 세지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_state_folder_name_passed_beside_a_home_is_counted)'`
- AC-11 (REQ-1, REQ-19, REQ-22): 이번 규칙의 사용은 이번 표만 막고, 이전 규칙의 줄은 달라지지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_remaining_rule_use_is_held_by_its_own_table_alone)'`
- AC-12 (REQ-20, REQ-21): 목록에 없는 `Resolver` 줄은 보고되고, 이번 목록 함수의 사용은 이전 줄에 들어가지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(a_resolver_of_a_remaining_table_is_listed_and_counted_apart)'`
- AC-13 (REQ-24): 대상 전체가 통과하고, 고치기 전에 있던 테스트가 모두 통과해요. · verify: `cargo nextest run --offline --locked --test home_write_scan`
- AC-14 (REQ-23, REQ-26): 저장소 실행이 체크인된 전환값대로 이번 규칙의 줄을 알리거나 실패해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_repository_run_judges_the_remaining_rules_with_their_switch)'`
- AC-15 (REQ-23): 체크인된 소스의 실행이 통과하고 이번 규칙의 알림 줄 수를 출력해요. 그 수를 Result 에 적어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(every_home_root_use_in_product_code_is_classified)' --success-output immediate`
- AC-16 (REQ-25): 전환값이 켜지면 이번 규칙의 줄 하나로 판정이 실패해요. 전환 랜딩 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_remaining_rules_fail_the_run_after_their_switch)'`

## Scope

- write: `.moai/specs/SPEC-20261201-home-scan-remaining-misses/spec.md`
- write: `tests/home_write_scan.rs`
- write: `tools/repo_scans.json` 의 home-write-check 설명 한 항목(공유 파일이라 card line-lease 로 짧게 써요)
- write: `docs/guide/_inbox/SPEC-20261201-home-scan-remaining-misses.md`(`moai docs-inbox` 가 만드는 `## Docs` 사본)
- read-only: `tests/home_write_cli.rs`, `tests/repo_scans_table.rs`, `tests/state_folder_literal_scan.rs`, `.moai/specs/SPEC-20261130-home-scan-shapes/spec.md`, `.moai/specs/SPEC-20261201-home-scan-misses/spec.md`
- forbidden: `src/`, `tests/fixtures/state_folder_literals/allow.tsv`

## Plan

0. 승인이 기록되고 `SPEC-20261201-home-scan-misses` 의 변경이 랜딩돼 `tests/home_write_scan.rs` 가 풀린 뒤에 시작해요. 통합 tip 을 합치고 범위를 넓혀요. 고치기 전의 통과 수와 알림 수를 Result 에 적고, `Read` 함수를 다시 세요.
1. RED: 컴파일되는 뼈대(빈 줄 모음, 꺼진 전환값, 빈 표)와 AC-1~12, AC-14 의 테스트만 넣고, 각각 assert 에서 실패하는 것을 확인해 커밋해요. 심는 상태 폴더 이름은 `moai_cli::state_root::MOAI_DIR` 로 만들어요(글자 `.moai` 는 `state_folder_literal_scan` 에 걸려요).
2. 이번 규칙의 줄 모음, 판정, 저장소 실행, 표, `Resolver` 목록과 `Read` 규칙(AC-11, 12, 14).
3. glob 과 이름 바꾸기(AC-6, 7), join(AC-8, 9), 인자 전달(AC-10), 메서드 쓰기(AC-1~3), 프로세스 시작(AC-4, 5). 새 표시는 이전 규칙이 읽는 모음에 넣지 않아요.
4. 모듈 주석(규칙과 못 보는 것)과 `tools/repo_scans.json` 설명(line-lease).
5. 알림에 나온 함수를 읽어 표를 채워요(아이 프로세스가 하는 일 포함). 검사 없는 HOME 쓰기가 나오면 멈춰요. 모양별 수를 Result 에 적고, fmt, clippy, `moai check affected --card`, 새 테스트마다 가드 뮤턴트 한 줄로 첫 랜딩(observe)해요.
6. 연속한 두 통합 tip 에서 이번 규칙의 알림이 0줄이고, 표의 `Entry` 줄마다 `cli:` 이름이나 `no_runtime:` 이유가 있고, 리더의 기록된 결정이 있으면 AC-16 을 먼저 쓰고 전환값을 켜요. 두 번째 랜딩이에요.

## Risks

- 이전 SPEC 의 변경이 랜딩 전이라 이름, 표, 기존 쌍 9개가 달라질 수 있어요. 랜딩 뒤에 다시 세요.
- `tests/home_write_scan.rs` 는 한 번에 한 작업만 고쳐요. 이전 SPEC 의 전환 랜딩과 순서를 정해야 해요.
- 이름으로 맞추는 규칙이라 파일과 상관없는 `.save`, `.rename`, `.write_all` 이 잡힐 수 있어요. 이유를 적는 예외가 유일한 해결이에요.
- `Resolver` 로 새로 분류하는 함수(예: `home_routing/rules.rs` 의 `state_file`)는 호출 줄을 더 만들어요. 거기까지만 읽었어요.
- 프로세스 시작 10곳 중 7곳은 아이 프로세스의 효과를 읽지 않았어요.
- 프로세스 항목은 수만 맞으면 읽는 함수가 하나 빠지고 하나 들어와도 조용해요.
- 전환값이 꺼진 동안에는 저장소 실행의 전환값을 `false` 로 고정하는 뮤턴트를 AC-14 가 잡지 못해요. 전환 뒤에 잡혀요.
- 알림 줄 수는 첫 랜딩 전에는 직접 읽은 값(처음 약 28줄 이하)이고 스캔 결과가 아니에요.

## Interview

- Q1: 메서드 호출 쓰기는 어떤 메서드를 잡나요? (a, 추천) 측정한 목록(`.write_all`, `.write_fmt`, `.set_len`, `.set_permissions`, `.persist`, `.persist_noclobber`, `.save`, `.open_with`, `.create_dir`, `.create_dir_all`, `.rename`, `.remove_file`, `.remove_dir`, `.remove_dir_all`, `DirBuilder` 를 쓰는 함수의 `.create`): 지금 도우미 안 2줄, 새 쌍 0, 확인된 오탐 없음. (b) `.write_all` 만: 더 작지만 다른 메서드를 놓쳐요. (c) 넓은 목록: `ledger/open.rs:391, 404`, `session.rs:538`, `hook_config.rs:268`, `hooks.rs:539` 같은 오탐이 늘어요. → A: (a). Q1~Q4 를 묶은 질문에 "모두 추천안 (추천)" (원장 노트 11954)
- Q2: 프로세스 시작은 무엇을 한 줄로 보나요? 세 안 모두 HOME 3곳을 잡고 `lsof`, `ps` 는 놓쳐요. (a, 추천) 함수마다 닿는 `Read` 함수 수와 함께: 약 10줄, 새로 읽는 함수가 생기면 다시 알려요. (b) 함수만: 10줄, 새 호출자는 조용해요. (c) 호출 쌍마다: 약 26쌍(추정). → A: (a). Q1~Q4 를 묶은 질문에 "모두 추천안 (추천)" (원장 노트 11954)
- Q3: glob 과 이름 바꾸기는요? (a, 추천) glob 으로 들어온 호출을 세고(5줄, 오탐 0, HOME 5곳 모두) 이름 바꾸기는 선언을 알려요(지금 0줄). (b) glob 줄 하나만 알려요: 그 아래 새 호출은 조용해요. (c) 모든 glob: 7줄 중 6줄이 오탐이에요. → A: (a). Q1~Q4 를 묶은 질문에 "모두 추천안 (추천)" (원장 노트 11954)
- Q4: join 과 인자로 넘기는 상태 폴더 이름은요? (a, 추천) `home` 이 나오는 함수의 join(9줄 중 7줄은 이유를 적는 예외)과 호출 쪽의 `home` 값 + 상태 폴더 이름(4줄, HOME 호출 5곳 중 4곳). `baseline.rs:629` 와 `key_vault.rs:989` 는 놓쳐요(둘 다 읽어 본 결과 읽기만 해요). (b) (a)에 받는 쪽 규칙: 29줄 더(상태 경로 6, 모름 7, 예상 오탐 16), 놓침은 `baseline.rs:629` 하나. (c) 모든 직접 join(66줄 중 64줄 오탐)과 상수를 넘기는 모든 호출(약 40, 대부분 프로젝트). → A: (a). Q1~Q4 를 묶은 질문에 "모두 추천안 (추천)" (원장 노트 11954)
- Q5: 랜딩 방식과 나머지 기본값은요? (a, 추천) 이번 규칙만의 전환값으로 observe 먼저, 조건을 채우고 리더의 기록된 결정으로 켜요. 이름 바꾸기는 `ROOT_CALLS` 도 보고, 이번 SPEC 의 `Resolver` 목록을 따로 두고, 검사 없는 HOME 쓰기가 나오면 멈춰요. (b) 이전 SPEC 의 전환값을 같이 써요: 이미 켜졌으면 바로 실패하고, 꺼졌으면 그 전환이 늦어져요. (c) 처음부터 막아요. → A: "(a) 이 규칙만의 기록 먼저 (추천)" (원장 노트 11954)

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 메서드 쓰기는 이름 목록으로 잡고, `.create` 는 `DirBuilder` 를 쓰는 함수에서만 잡아요 (대안: `.write_all` 만, 넓은 목록) | 측정에서 확인된 오탐이 없는 가장 넓은 목록이에요 | 규칙을 뺌 |
| D-2 | 프로세스 시작은 `Command::new` 를 가진 함수마다 닿는 `Read` 함수 수를 적은 항목으로 막아요 (대안: 함수만, 호출 쌍) | 줄 수가 적고 새 호출자를 알려요 | 규칙을 뺌 |
| D-3 | glob 은 들어온 호출을 세고, 이름 바꾸기는 선언을 알려요 (대안: glob 줄만, 모든 glob) | HOME 5곳을 모두 잡고 오탐이 없어요 | 규칙을 뺌 |
| D-4 | join 은 `home` 이 나오는 함수에서 세고, 전달은 호출 쪽에서 `home` 값 옆의 상태 폴더 이름을 세요 (대안: 받는 쪽 규칙 추가, 모든 join) | HOME 위치를 가장 적은 줄로 잡아요. 놓치는 두 곳은 읽기만 해요 | 규칙을 뺌 |
| D-5 | 이번 규칙은 자기 전환값을 갖고 observe 에서 시작해요. 연속한 두 통합 tip 의 0줄, `Entry` 줄의 실행 행 이름이나 `no_runtime` 이유, 리더의 기록된 결정이 있으면 켜요 (대안: 이전 전환값 공유, 바로 enforce) | 막는 새 검사는 observe 부터라는 규칙과 이전 SPEC 의 D-6 | 전환값을 끔 |
| D-6 | 이번 표시와 표는 이전 규칙이 읽는 모음과 따로 두고, 이번 `Resolver` 목록의 사용은 이번 줄로만 세요 (대안: 기존 목록에 더하기) | 이미 켜진 규칙의 판정이 달라지지 않아야 해요 | 목록을 합침 |
| D-7 | 이름 바꾸기는 `ROOT_CALLS` 와 모든 `Resolver` 목록을 봐요 (대안: `Resolver` 목록만) | 이전 규칙은 이름 바꾸기를 보지 않아요 | 범위를 줄임 |
| D-8 | 분류하다 검사 없는 HOME 쓰기를 찾으면 멈추고 제품 작업을 따로 만들며 전환은 기다려요 (대안: 사용자가 예외에 더하기) | 이전 SPEC 의 D-7 | 해당 없음 |

## Result

두 번에 나눠 랜딩해요. 이번은 첫 랜딩(observe)이에요. 2026-12-01(UTC)에 통합 tip `729693d93d` 를 머지하고(머지 커밋 `7e0bca2b96`) join 표의 행 하나를 뺐어요(`1fe2174ff9`). 그 head 의 `check affected` 가 `ledger` 단계에서 실패했어요: AC-4 테스트의 심은 소스에 git 시작이 글자 그대로 있어 `git_fixture_calls_live_in_the_shared_helper` 가 거절했어요. 심은 프로그램 이름만 바꾼 커밋 `dd1e200fcd` 에서 AC-1~AC-15 의 verify 명령을 적힌 그대로 슬롯 안에서 다시 돌렸고 모두 exit 0 이었어요. 전환값 `REMAINING_RULES_ENFORCED` 는 꺼져 있고, `NEW_RULES_ENFORCED` 는 켜진 채, `LATER_RULES_ENFORCED` 는 꺼진 채예요. `src/` 는 바꾸지 않았고, 이 SPEC 말고 바꾼 파일은 `tests/home_write_scan.rs`, `tools/repo_scans.json`(스캔 설명에 문장 하나), `docs/guide/_inbox/SPEC-20261201-home-scan-remaining-misses.md` 예요.

- AC-1: met — `a_method_write_in_a_read_function_is_reported` 1 passed.
- AC-2: met — `a_method_write_reached_through_a_helper_is_paired_with_its_read_function` 1 passed.
- AC-3: met — `a_method_write_exception_holds_only_its_named_pair` 1 passed.
- AC-4: met — `a_process_start_reached_from_a_read_function_is_reported` 1 passed.
- AC-5: met — `a_process_start_entry_holds_only_its_place_and_count` 1 passed.
- AC-6: met — `a_listed_function_brought_in_by_a_glob_is_counted` 1 passed.
- AC-7: met — `a_renamed_import_of_a_listed_function_is_reported` 1 passed.
- AC-8: met — `a_state_folder_join_in_a_function_that_names_home_is_counted` 1 passed.
- AC-9: met — `a_non_home_join_entry_holds_only_its_named_function_and_count` 1 passed.
- AC-10: met — `a_state_folder_name_passed_beside_a_home_is_counted` 1 passed.
- AC-11: met — `a_remaining_rule_use_is_held_by_its_own_table_alone` 1 passed.
- AC-12: met — `a_resolver_of_a_remaining_table_is_listed_and_counted_apart` 1 passed.
- AC-13: met — `home_write_scan` 대상 전체 36 passed, 0 skipped.
- AC-14: met — `the_repository_run_judges_the_remaining_rules_with_their_switch` 1 passed.
- AC-15: met — `every_home_root_use_in_product_code_is_classified` 1 passed, 출력은 `0 new-rule lines`, `0 later-rule lines`, `1 remaining-rule lines` 이고 그 한 줄은 `process start reached from Read functions: src/install.rs fn probe_args_env, reached by 4` 예요.
- AC-16: not met — 전환 랜딩의 기준이에요. 테스트 `the_remaining_rules_fail_the_run_after_their_switch` 는 아직 쓰지 않았어요.

### 고치기 전 실패

RED 커밋 `28bbbcd6d3` 에서 대상 전체 36개를 돌려 새 테스트 13개가 단언에서 실패하고 23개가 통과했어요.

### 뮤턴트

`1fe2174ff9` 에서 하나씩 12개를 돌렸고, 모두 exit 100 이며 괄호에 적은 기준의 테스트가 실패했어요. 그 뒤 AC-4 의 테스트만 바뀌어서 AC-4 의 뮤턴트는 `dd1e200fcd` 에서 다시 돌렸고 exit 100 이었어요.

- 본문의 메서드 쓰기 줄 끄기(AC-1).
- 쌍을 따라갈 때 쓰는 함수의 호출자를 더하지 않기(AC-2).
- 예외를 부르는 함수 전체로 넓히기(AC-3).
- 새로 닿은 함수를 대기열에 넣지 않기(AC-4).
- 수 비교 빼기(AC-5).
- glob 모으기 끄기(AC-6).
- 이름 바꾸기 줄 빼기(AC-7).
- `home` 함수의 join 세기 끄기(AC-8).
- HOME 이 아니라는 항목의 이유 없음 줄 끄기(AC-9).
- 인자 전달 세기 끄기(AC-10).
- 이전 규칙의 행도 이번 사용을 담게 하기(AC-11).
- 전환값을 `true` 로 바꾸기(AC-14).

뮤턴트를 12개까지로 해서 AC-12 의 테스트는 최종 head 에서 뮤턴트를 돌리지 않았어요. 앞선 head `e4ead18826` 에서는 목록 밖 `Resolver` 줄을 빼는 뮤턴트가 이 테스트를 실패시켰어요. 같은 head 에서 프로세스 시작(AC-4)의 뮤턴트가 한 번 살아남아, 호출 세 단계 아래의 경우를 더했고(`0110b4adf8`) 같은 뮤턴트가 테스트를 실패시켰어요.

### 센 값

`Read` 함수와 알림 줄은 통합 tip 머지 전에 센 값이에요.

- 이전 규칙의 네 표에서 `Read` 로 분류한 함수는 92개예요. SPEC 의 측정 71개는 앞의 두 표만 센 값이고, 나머지 21개는 later 표에만 있어요. 이번 표까지 더하면 `e4ead18826` 에서 97개, `1fe2174ff9` 에서 96개예요.
- 도우미 쓰기 예외 쌍은 9개예요.
- 분류 전 이번 규칙의 줄은 27개였어요: glob 사용 5, 이름 바꾼 import 0, `home` 함수의 join 7, 인자 전달 4, 프로세스 시작 11, 메서드 쓰기 0.
  - join 은 SPEC 이 약 9줄로 봤어요. `home_workdir.rs:488` 은 `FOLDER_NAMES` 에 없는 `WORKTREES_DIR` 를 join 하고, `leftovers_archive.rs:663` 의 함수는 `home` 이 나오지 않아요.
  - 프로세스 시작은 약 10줄로 봤어요. 더 나온 것은 `card/precheck.rs` 의 `git` 이에요.
  - 메서드 쓰기 0줄: 도우미 안의 메서드 쓰기 2곳은 기존 쌍(`export` 에서 `write`)이 이미 덮어요.
- 분류하면서 새 `Read` 행(`heavy_slot.rs` 의 `of`)에서 `lane_env.rs` 의 `git` 에 새로 닿았고, `probe_args_env` 에 닿는 수는 3에서 4가 됐어요. 그래서 프로세스 시작은 12곳이고, 항목 11개와 알림 1줄이에요.
- 분류 뒤 항목: `REMAINING_RESOLVER_CALLS` 1개(`src/home_routing/rules.rs` 의 `state_file`), 호출 표 6줄, join 표 5줄, 전달 표 4줄, `NON_HOME_JOINS` 수 2짜리 1개(`src/hook_latency.rs` 의 `measure_in`), `PROCESS_STARTS` 11개, `METHOD_WRITE_EXCEPTIONS` 0개.

### 통합 tip 머지 뒤

- `src/statusline/state.rs` 의 `find_project_root` join 행이 맞는 것이 없다는 새 줄 하나가 나왔어요. tip 의 커밋 `9395f5d9f3` 이 그 join 을 `home` 이 나오지 않는 함수의 클로저로 옮겼어요. 행을 빼서 join 표는 4줄이에요. 다른 새 줄은 없었어요.
- 레지스트리 설명이 충돌해 tip 의 글을 두고 이 SPEC 의 문장을 뒤에 붙였어요.
- `SPEC-20261130-bundle-home-check` 의 변경이 랜딩된 뒤의 tip 이에요. 그 변경으로 대상의 테스트 하나(`the_exception_class_is_refused_outside_the_named_functions`)가 빠지고 하나(`bh_bundle_writers_are_entry_rows`)가 더해졌어요.

### D-8 과 남은 알림 1줄

`probe_args_env` 는 런처나 후보 경로에 있는 파일을 그대로 시작해서, HOME 아래에 쓰지 않는다는 이유를 적을 수 없어요. 승인된 D-8 안에서 리더가 (A)로 정했어요(원장 노트 12012): 이 줄에는 항목을 두지 않고, 제품 작업은 별도 카드가 맡고, 첫 랜딩은 observe 이고, 전환은 그 작업 뒤에 해요.

### Plan 순서와 달랐던 것

Plan 0 단계는 `SPEC-20261201-home-scan-misses` 가 랜딩된 뒤에 시작한다고 적었어요. 리더 지시로 랜딩 전에 그 변경의 제출 head 위에서 시작했어요(원장 노트 11980). 요구사항, 기준, 결정은 바꾸지 않았어요.

### 리뷰에서 볼 선택

REQ-5 와 REQ-22 를 읽어, 이번 규칙의 표만 `Read` 로 분류한 함수가 부르는 쌍은 그 아래에 표준 라이브러리 쓰기만 있어도 메서드 쓰기 예외 목록에 담을 수 있게 했어요.

### 못 보는 것과 넓게 보는 것

모듈 문서의 "Not seen" 목록과 그 아래 문단에 적은 것 가운데 이번 규칙의 것이에요.

- 프로세스 시작은 `Command` 라는 타입 이름으로 맞춰요. 같은 이름의 다른 타입도 세고, 다른 방식의 시작은 놓쳐요.
- `.create` 는 `DirBuilder` 를 쓰는 함수에서 받는 값과 상관없이 세요.
- 이번 SPEC 의 `Resolver` 목록 함수를 glob 으로 가져오면 세지 않아요.
- 인자 전달은 인자의 마지막 단어로 판단하고, 꺾쇠 안의 쉼표도 인자를 나눠요.
- 상태 폴더를 글 중간에만 적은 형식 문자열은 놓쳐요.
- 프로세스 항목은 수만 보므로, `Read` 함수 하나가 빠지고 하나가 들어와도 조용해요.

### 확인하지 않은 것

- `PROCESS_STARTS` 11곳이 시작하는 프로그램(`git`, `df`)이 스스로 무엇을 쓰는지와, 사용자의 git 설정이 시작하는 프로그램은 확인하지 않았어요.
- Linux 와 Windows 결과는 이 기록에 없어요.
- 전환 랜딩의 기준(AC-16)은 돌리지 않았어요. 전환 조건(D-5)은 아직 채우지 않았어요. 알림 1줄이 남아 있고, 연속한 두 통합 tip 의 0줄과 전환을 정하는 리더의 기록된 결정이 없어요.

### 테스트 시간

통합 tip 머지 전의 저장소 테스트(`every_home_root_use_in_product_code_is_classified`)는 고치기 전 9.0초(`e6c1a5e751`, 대상 23 passed, `0 new-rule lines`, `0 later-rule lines`)였어요. `68ec65ab77` 와 `cc54e31b2d` 두 커밋 사이에 돌린 실행 세 번은 13.6~16.8초로 약 1.5~1.9배였어요. `e4ead18826` 의 AC-15 실행은 9.5초였고, 구현 중 가장 긴 실행은 27.4초였어요. 장비 부하를 맞추지 않아 늘어난 비율은 확정하지 않았어요.
