---
id: SPEC-20261202-apply-recover-home
title: "apply-recover 가 HOME 파일을 되돌리기 전에 확인을 받아요"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "리더 세션의 선택 질문(2026-12-02)에서 사용자가 홈 파일의 범위는 \"홈 자체와 설정 폴더만 (추천)\", 확인 방식은 \"미리보기 후 확인 코드 (추천)\" 를 고른 뒤, 이 설계 문서의 첫 번째 개정을 승인하는 질문에 \"승인 (추천)\" 이라고 답했어요. 리더가 장부 결정 노트 12089 에 질문과 답을 적고 revision 1 의 digest 를 묶었어요. 레인은 그 노트를 옮겨 적어요."
  digest: "sha256:3f8286305eb7aef3dbb9b974e070a970ff3cbe9fcb1d3f6e0906ac83270027e8"
---

# apply-recover 가 HOME 파일을 되돌리기 전에 확인을 받아요

## Intent

`moai apply-recover` 는 한 번의 apply 가 쓴 파일을 되돌려요. 만든 파일은 지우고, 바꾼 파일은 이전 바이트로 되돌려요. 프로젝트 루트가 HOME 이거나 HOME 의 설정 폴더이거나 HOME 을 담은 폴더이면, 권한 참조만으로 HOME 파일이 지워지고 바뀌어요. 권한 참조는 승인 확인이 아니라서, HOME 에 쓰기 전에 사람이 고를 자리가 없어요.

2026-12-02에 base `729693d93d` 의 바이너리를 임시 HOME 에서 돌려 잰 현재 동작이에요(Rust 프로브, 3건 통과).

- 루트가 HOME 일 때 `project-apply` 와 `agents-apply` 가 성공해요. 이어서 `apply-recover` 를 권한 참조만으로 실행하면 HOME 의 `CLAUDE.md` 가 바뀌고 `.gitignore`, `.moai/project.yaml`, `.moai/manifests/` 파일이 지워져요.
- 루트가 HOME, HOME 의 `.claude` 폴더, HOME 의 부모 폴더인 손으로 쓴 영수증 세 건도 HOME 파일을 되돌려요.
- HOME 아래의 보통 프로젝트도 되돌려요. 이 동작은 유지해요.

## Docs

`apply-recover` 가 HOME 파일을 되돌리게 되는 경우에는 아무것도 쓰지 않고 멈춰요. 같은 영수증의 프로젝트 파일도 쓰지 않아요. 답에는 HOME 파일마다 할 일과 확인 토큰이 나와요. 할 일은 되돌리기(`restore`), 지우기(`remove`), apply 뒤에 바뀌어서 건너뛰기(`skipped`) 중 하나예요. 파일 목록을 사용자에게 보여 준 뒤 같은 명령에 `--confirm-home <토큰>` 을 붙여 다시 실행하면 되돌려요. 토큰은 프로젝트 루트, 영수증, 목록의 HOME 파일에 묶여 있어서, 그 사이에 하나라도 바뀌면 낡은 토큰으로 거절돼요.

HOME 파일은 두 가지예요. 하나는 프로젝트 루트가 HOME 이거나 HOME 을 담은 폴더일 때 HOME 아래에 있는 대상이에요. 다른 하나는 HOME 의 상태 폴더나 도구 설정 폴더(`.moai`, `.claude` 등과 `CLAUDE_CONFIG_DIR`, `CODEX_HOME` 이 가리키는 폴더) 안에 있는 대상이에요. HOME 아래에 둔 보통 프로젝트에서 이런 대상이 없는 영수증은 전처럼 바로 되돌려요. HOME 이 없거나, 비었거나, 상대 경로인 경우처럼 HOME 을 알 수 없으면 되돌릴 대상을 모두 HOME 파일로 봐요.

알아 둘 한계가 두 가지예요.

- 토큰은 실수로 쓰는 것을 막을 뿐이고, 사용자가 승인했다는 증명은 아니에요. 답에서 읽은 토큰을 그대로 넣을 수 있어요.
- HOME 의 상태 폴더나 도구 설정 폴더 안의 링크(파일 하나나 하위 폴더)가 프로젝트 안을 가리키면, 그 프로젝트의 되돌리기에서는 알아내지 못해요.

예: `moai apply-recover ~ --receipt <ID> --permission-reference <REF>` 는 목록과 토큰을 답해요. 목록을 보여 준 뒤 `--confirm-home <토큰>` 을 더해 실행해요.

## Non-goals

- `project-apply`, `agents-apply` 같은 앞쪽 apply 가 HOME 에 쓰기 전에 묻는 것은 다루지 않아요.
- `agents-merge-revert` 의 다른 되돌리기 단계가 HOME 에 쓰는 것과 그 명령의 안내 문장은 바꾸지 않아요.
- 영수증 저장 경로 검사를 다른 철자로 지나가는 문제는 별도 작업이 맡아요.
- HOME 의 설정 폴더에 있는 파일 하나가 프로젝트 안의 파일을 가리키는 링크인 경우는 알아내지 않아요. 알려면 HOME 을 훑어야 해요.
- 영수증의 형식, 되돌리기 순서, 부분 실패 답은 바꾸지 않아요.

## Requirements

- REQ-1: When `apply-recover` reads a receipt that publishes a HOME file and receives no confirmation, the command shall answer a blocked refusal without writing or removing a file. · failure: none — the answer is itself the refusal
- REQ-2: The blocked refusal shall list each HOME file with the action a recovery would take and give one confirmation token.
- REQ-3: The recovery shall count a published target as a HOME file when it lies under HOME while the project root is HOME or a folder that holds HOME, or when it lies in a state folder or tool folder of HOME, judged after links are resolved.
- REQ-4: When `apply-recover` receives `--confirm-home` with the token of the current receipt and files, the command shall revert the receipt as it reverts a receipt without HOME files.
- REQ-5 (REQ-4): IF the token does not match the root, the receipt and the current state of each HOME file, THEN the command shall write nothing and answer that the confirmation is stale.
- REQ-6: IF HOME is unset, empty or relative, THEN the recovery shall count every published target as a HOME file.
- REQ-7: While a receipt publishes no HOME file, the recovery shall write and answer as it did before this change.
- REQ-8: IF a library caller without a confirmation recovers a receipt that publishes a HOME file, THEN the recovery shall fail without writing and name the command option that confirms it.
- REQ-9: The recovery shall apply every earlier refusal of a receipt, a path or a permission reference before it asks for the confirmation.
- REQ-10: The help of `apply-recover` shall say that `--confirm-home` takes the token of the refusal after the listed files were shown to the user.

## Acceptance

- AC-1 (REQ-1, REQ-2): 임시 HOME 이 루트인 영수증을 권한 참조만으로 되돌리면 HOME 의 모든 바이트가 그대로이고, 답은 blocked 이며 파일마다 할 일과 토큰이 있어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(a_recover_at_home_writes_nothing_without_the_confirmation)'`
- AC-2 (REQ-3): HOME 의 설정 폴더가 루트인 경우, HOME 을 담은 폴더가 루트인 경우, 링크를 거쳐 HOME 파일에 닿는 경우에도 확인 없이는 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(every_road_to_a_home_file_asks)'`
- AC-3 (REQ-4): 거절 답의 토큰을 붙이면 HOME 파일이 이전 바이트로 돌아오고 만든 파일은 지워져요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(the_confirmed_recover_reverts_the_home_files)'`
- AC-4 (REQ-5): 토큰을 받은 뒤 대상 파일이나 영수증을 바꾸면 그 토큰은 거절되고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(a_stale_confirmation_writes_nothing)'`
- AC-5 (REQ-1, REQ-4): HOME 파일과 프로젝트 파일이 함께 있는 영수증은 확인 없이는 어느 파일도 쓰지 않아요. 확인한 뒤 중간에 실패하면 답이 되돌린 파일, 실패한 파일, 시도하지 않은 파일을 알려 줘요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(a_mixed_receipt_waits_and_a_stop_names_what_changed)'`
- AC-6 (REQ-9): 등록된 경로에 폴더가 있거나, 루트 아래의 대상이 링크이거나, 영수증이 저장 경로를 가리키면 확인 토큰이 있어도 전과 같은 거절이고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(earlier_refusals_come_before_the_confirmation)'`
- AC-7 (REQ-6): HOME 이 없거나 비었거나 상대 경로이면 확인 없이는 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(an_unknown_home_asks_before_writing)'`
- AC-8 (REQ-8): 확인 없이 부르는 라이브러리 함수는 HOME 파일이 있는 영수증에서 아무것도 쓰지 않고, 오류에 `--confirm-home` 이 있어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(the_library_recover_refuses_home_files)'`
- AC-9 (REQ-7): HOME 아래의 보통 프로젝트는 `--confirm-home` 없이 전처럼 되돌려요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(a_project_below_home_recovers_as_before)'`
- AC-10 (REQ-7): 기존의 되돌리기 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test apply_recover_partial --test apply_receipt --test profile_apply_engine --test agents_conflict_choices_cli --test project_skills_generation --test empty_parent_prune_cli --test generation_request_record --test project_ci_plan_lib --test agents_local_merge_cli --test claude_md_picks_cli`
- AC-11 (REQ-10): `apply-recover --help` 가 `--confirm-home` 과, 목록의 파일을 사용자에게 보인 뒤 토큰을 넣으라는 것을 말해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_home -E 'test(the_help_says_what_the_confirmation_is)'`

## Scope

- write: `src/apply.rs`
- write: `src/contract.rs`
- write: `src/main.rs`
- write: `src/home_root.rs`
- write: `tests/apply_recover_home.rs`
- write: `tests/home_write_scan.rs`
- write: `tests/home_env_readers.rs`
- write: `docs/rust-product-path.md`
- write: `docs/guide/_inbox/SPEC-20261202-apply-recover-home.md`
- write: `.moai/specs/SPEC-20261202-apply-recover-home/spec.md`
- read-only: `src/home_write.rs`
- read-only: `src/hooks.rs`
- read-only: `src/key_vault.rs`
- read-only: `src/agents_local_merge/picks.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. RED: `tests/apply_recover_home.rs` 를 먼저 써서 지금 바이너리에서 실패하는 것을 기록해요. 임시 HOME 과 손으로 쓴 영수증, 실제 apply 한 건을 써요.
2. GREEN: `src/apply.rs` 에서 모든 경로 검사 뒤, 첫 쓰기 앞에 HOME 파일 판정과 토큰 검사를 둬요. 확인을 받는 함수를 더하고 기존 `recover` 는 확인 없이 그 함수를 불러요. HOME 은 `key_vault::home` 으로 읽고, 폴더가 같은지는 디스크의 신원으로 비교해요.
3. 거절은 blocked 종류가 되게 `src/contract.rs` 의 표에 한 줄을 더해요. `src/main.rs` 에 `--confirm-home` 을 더해요. 그 파일을 잡은 작업이 끝난 뒤에 써요.
4. 스캔 표의 행과 문서를 맞춰요. 같은 파일을 만지는 작업이 랜딩된 뒤에 통합 tip을 한 번 머지해요.
5. 위험 경로: 링크인 HOME 과 설정 폴더, 등록된 경로의 폴더, 확인 뒤의 중간 실패를 임시 HOME 에서 실제 바이너리로 실행해요. 실제 HOME 은 열지 않아요.
6. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 테스트의 뮤턴트.

## Risks

- 토큰은 실수로 쓰는 것을 막아요. 에이전트는 답에서 읽은 토큰을 그대로 넣을 수 있어서, 사용자의 승인을 증명하지 않아요.
- 루트가 HOME 일 때 `agents-merge-revert` 의 블록 부분은 되돌려지지 않고 남아요. 그 명령은 부분 되돌리기로 끝나고, 남은 것을 같은 명령으로 되돌리라는 안내가 맞지 않게 돼요. 이 경로는 코드로 읽었고 실행하지 않았어요.
- HOME 설정 폴더의 파일 하나가 프로젝트 파일을 가리키는 링크이면 그 프로젝트의 되돌리기는 묻지 않아요.
- 예전 빌드의 moai 는 확인 없이 되돌려요.
- Windows 와 Linux 에서는 실행하지 않았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | HOME 파일은 대상으로 판정해요. 루트가 HOME 이거나 HOME 을 담은 폴더일 때의 HOME 아래 대상, 그리고 HOME 의 상태 폴더·도구 설정 폴더 안의 대상이에요. HOME 아래의 보통 프로젝트는 묻지 않아요. | 기본안. HOME 아래 전부를 묻는 방식은 거의 모든 되돌리기를 막아 "프로젝트 되돌리기는 그대로" 와 부딪혀요. 루트만 보는 방식은 HOME 을 담은 루트와 링크를 놓쳐요. | 개정 |
| D-2 | 확인은 거절 답의 토큰을 `--confirm-home` 으로 넣는 방식이에요. 토큰은 루트, 영수증 바이트, HOME 파일마다의 할 일과 현재 바이트에 묶여요. | 기본안. 터미널 질문은 에이전트가 부를 수 없고, 단순 플래그는 본 목록과 묶이지 않아요. | 개정 |
| D-3 | 권한 참조는 이 확인을 대신하지 않아요. | 그 값은 승인 확인이 아니라고 코드가 정해 둬요. | 개정 |
| D-4 | 상태 폴더와 도구 설정 폴더는 HOME 의 `.moai`, `.moai-cli`, `.claude`, `.codex`, `.omp`, `.agents` 와 `CLAUDE_CONFIG_DIR`, `CODEX_HOME` 이 가리키는 폴더예요. 상태 폴더 안의 예전 워크트리도 포함해요. | 기본안. 기존 HOME 보호가 보는 폴더와 같아요. | 개정 |
| D-5 | HOME 을 알 수 없으면 모든 대상을 HOME 파일로 봐요. | 기본안. 판정할 수 없으면 쓰지 않아요. | 개정 |
| D-6 | HOME 파일이 하나라도 있는 영수증은 확인 없이는 프로젝트 파일도 쓰지 않아요. | 기본안. 반만 되돌린 상태를 만들지 않아요. | 개정 |
| D-7 | `agents-merge-revert` 쪽 코드는 바꾸지 않아요. | 기본안. 그 파일은 다른 작업이 바꾸는 중이고, 거절이 오류라서 블록이 남아요. | 후속 작업 |
| D-8 | 거절의 종류는 blocked 예요. | 기본안. 호출자가 입력 오류와 구분해요. | 개정 |
| D-9 | 영수증 저장 경로 검사의 철자 우회는 이 작업에서 고치지 않아요. | 기본안. 카드의 범위가 아니에요. 측정 결과는 따로 알려요. | 범위를 넓히는 개정 |

## Interview

- Q1: 홈 파일을 건드리기 전에 확인을 받을 때, 어느 파일을 확인이 필요한 홈 파일로 볼까요? → A: 홈 자체와 설정 폴더만(추천안, D-1). 2026-12-02 리더 세션의 선택 질문.
- Q2: 확인은 어떻게 받을까요? → A: 미리보기 후 확인 코드(추천안, D-2 의 토큰).
- Q3: 설계 문서의 첫 번째 개정을 승인할까요? → A: 승인(추천안).

## Result

아래 `verify:` 명령은 `17ec88eeeb` 에서 2026-12-01T19:26:00Z 부터 적힌 그대로 돌렸어요.

- AC-1: met — `1 test run: 1 passed`, exit 0
- AC-2: met — `1 test run: 1 passed`, exit 0
- AC-3: met — `1 test run: 1 passed`, exit 0
- AC-4: met — `1 test run: 1 passed`, exit 0
- AC-5: met — `1 test run: 1 passed`, exit 0
- AC-6: met — `1 test run: 1 passed`, exit 0
- AC-7: met — `1 test run: 1 passed`, exit 0
- AC-8: met — `1 test run: 1 passed`, exit 0
- AC-9: met — `1 test run: 1 passed`, exit 0
- AC-10: met — `145 tests run: 145 passed`, exit 0
- AC-11: met — `1 test run: 1 passed`, exit 0

RED 는 `46bc81f3a6` 이에요. `moai tdd red` 가 failure_class `test-failure`, exit 100 으로 기록했어요(테스트 9건 실패, AC-9 는 통과). GREEN 은 `37123b3eea` 에서 `moai tdd green` 이 통과했어요.

뮤턴트는 `17ec88eeeb` 에서 다시 돌렸어요. 코드를 하나씩 뺀 13건에서 각각 해당 테스트가 실패했어요(exit 100): 확인 테스트 10건, 계약 표의 종류 테스트, 끝에 구분자가 붙은 끊긴 링크의 단위 테스트, 두 상태 폴더 경로를 주는 함수의 단위 테스트예요. 그 함수에서 이전 폴더를 빼면 `every_road_to_a_home_file_asks` 도 실패해요. `guard-mutant:` 줄 전체는 제출 노트에 적어요.

위험 경로는 AC-2, AC-5, AC-6 테스트가 temp HOME 에서 실제 바이너리로 실행했어요: 링크인 HOME, 링크인 도구 설정 폴더, 링크를 거쳐 닿는 루트, 확인 뒤에 링크가 된 루트 아래 대상, 대상 자리와 보관한 바이트 자리의 폴더, 확인 뒤의 중간 실패. 이 테스트들은 실제 HOME 을 읽거나 쓰지 않았어요.

Plan 과 다른 점이에요.

- 다른 작업이 `src/main.rs` 를 잡고 있는 동안 이 파일을 썼어요. 리더가 겹침을 허용했고, 나중에 랜딩하는 쪽이 통합 tip을 머지해요.
- 통합 tip은 구현 전에 한 번 머지했어요(`2271fe7fcd`).
- 상태 폴더 이름은 `src/home_root.rs` 만 다루게 하는 저장소 가드가 있어요. 첫 체크가 거기서 실패해서, 두 상태 폴더 경로를 주는 함수를 그 파일에 더하고 범위에도 올렸어요. 가드의 허용 목록은 바꾸지 않았어요.

다루지 않았거나 돌리지 않은 것이에요(코드를 읽고 적었어요).

- HOME 의 상태 폴더나 도구 설정 폴더 안의 링크가 프로젝트 안을 가리키는 경우는 알아내지 못해요. 하위 폴더 링크도 같고, bind mount 도 같게 동작해요.
- `agents-merge-revert` 의 다른 단계는 이 확인을 거치지 않아요(D-7). 거절된 블록은 `kept` 에 남고 두 번째 revert 는 다시 시도하지 않아요. 토큰을 넣은 `apply-recover` 가 마저 되돌려요.
- 확인과 쓰기 사이에 생긴 변경은 다루지 않아요.
- Windows 에서 HOME 이 USERPROFILE 과 다르면 HOME 의 폴더만 판정해요.
- 아직 없는 이름은 대소문자를 접어서 맞춰요. 폭 없는 문자를 무시하는 파일 시스템은 다루지 않아요.
- 한 파일을 두 번 적은 손으로 쓴 영수증은 뒤의 할 일이 다르게 나올 수 있어요.
- HOME 이 없는 폴더를 가리키거나 도구 설정 폴더를 확인할 수 없으면 보통 프로젝트의 되돌리기도 blocked 가 돼요.
- Windows 와 Linux 에서는 실행하지 않았어요.
- `apply-recover` 를 말하는 프로젝트 스킬 글에는 이 확인 설명이 없어요(이 작업의 범위 밖).

`moai check affected` 는 이 커밋 뒤에 실행하고 결과는 제출 노트에 적어요.
