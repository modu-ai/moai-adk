---
id: SPEC-20261130-bundle-home-check
title: "bundle 두 명령에 HOME 쓰기 확인을 걸고, 그 기록이 Go 표식이 되지 않게 해요"
status: approved
revision: 1
created: 2026-11-30
parent: SPEC-20261127-home-write-check
approval:
  by: user
  at: 2026-11-30
  basis: "카드 결정 노트 11785(리더 기록, 2026-11-30T21:44:04Z): 사용자가 리더 세션의 질문 도구에서 'SPEC-20261130-bundle-home-check를 추천안 여덟 개 그대로 승인할까요?' 에 '모두 추천안으로 승인 (추천)' 을 골랐어요. 선택지 설명: 'enos가 승인 블록을 옮기고, 앞선 두 카드가 랜딩된 뒤 구현해요'. 인용한 질문 글에는 digest 가 없고, 노트가 승인 대상을 아래 approval_digest(head 0c22ee676d)로 적었어요. 레인은 옮기기 전에 moai spec show 로 같은 값을 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:50a9a2f7e364371db8317624cd44043de92dce9c3270e972b6dd4482cd4ed5de"
---

# bundle 두 명령에 HOME 쓰기 확인을 걸고, 그 기록이 Go 표식이 되지 않게 해요

## Intent

`moai bundle add`·`moai bundle remove` 는 HOME 쓰기 확인(`home_write::check`) 없이 HOME 에 써요. 이 두 명령이 만드는 `~/.moai/user-assets.json` 은 Go 세대 표식과 모양이 같아서, 한 번 실행하면 HOME 이 `mixed` 나 `go` 로 판정되고 확인을 거는 다른 쓰기 명령이 모두 거절될 수 있어요(코드 읽기, 실행하지 않았어요). 기록 파일의 이름을 바꿔 판정을 바로잡고, 두 명령에 확인을 걸고, 앞 SPEC 이 적은 bundle 예외를 없애요. 판정 수정과 확인은 한 head 로 랜딩해요. 확인만 먼저 들어가면 두 번째 bundle 명령이 스스로 만든 파일 때문에 거절돼요.

## Docs

랜딩한 뒤 사용자가 읽는 내용이에요(Interview 의 추천안 기준).

- `moai bundle add`·`moai bundle remove` 는 `go`, `mixed`, `interrupted`, `refuse` 인 HOME 에서 아무것도 쓰지 않고, 거절 이유와 다음 순서를 알려요.
- `~/.moai` 가 없는 HOME 에서 처음 실행하면 이 세대의 표식 `~/.moai/moai.json` 을 먼저 만들어요.
- 선택 기록은 `~/.moai/bundle-assets.json` 이에요. 저널과 잠금도 `bundle-assets` 로 시작해요. Go 도구와 기록·잠금을 함께 쓰지 않아요.
- 앞선 빌드의 `bundle add` 가 만든 `~/.moai/user-assets.json` 은 자동으로 옮기지 않아요. 그 파일 때문에 HOME 이 `mixed`·`go` 로 읽히고, `files` 에 항목이 하나 이상 있고 모든 항목의 `moai_version` 이 이 세대의 버전이며, `bundle-assets.json` 이 아직 없으면 이름을 `bundle-assets.json` 으로 바꿔요. 항목이 없는 기록은 Go 도구의 것인지 구별할 수 없으니 그대로 두고 거절 글이 알려 주는 정리 단계를 따르세요. 그 밖에 확실하지 않을 때도 그대로 두세요.
- 속하는 개념: bundle, HOME 쓰기 확인.

## Non-goals

- Go 표식 판정 규칙(`src/home_state.rs`)을 바꾸는 것.
- 앞선 기록을 자동으로 읽거나 옮기는 것.
- `cleanup-plan` 의 증거 규칙(`src/update_cleanup.rs`)을 바꾸는 것(Interview Q6 의 추천안).
- `~/.moai` 아래 개별 파일의 링크와 설치 대상 폴더(`~/.claude`) 아래 링크를 새로 검사하는 것.
- `bundle list` 와 `bundle` 의 프로젝트 쪽 동작.

## Read forms

지금 동작이에요. `e1b5f38747` 의 코드를 읽었고 실행하지 않았어요.

| 실행 전 HOME | `bundle add` 를 한 번 한 뒤 |
| --- | --- |
| `none`, `empty`, `unknown` | `go` |
| `rust` | `mixed` |
| `rust-first` | `rust-first` 그대로이고 그 기록이 은퇴 대기 Go 항목이 돼요 |
| `go`, `mixed` | 거절 없이 써요 |
| `interrupted`(옆에 백업) | `.moai` 를 만들고 `go` 나 `unknown` 이 돼요 |
| `refuse`(`.moai` 가 폴더 링크) | 링크를 따라 써요 |

- 첫 쓰기는 `acquire_user_lock` 의 `create_dir_all`(`src/user_assets.rs:414-417`)이에요. 잠금만 만들고 실패해도 `unknown` 이 남아요.
- `remove` 만 실행해도, 아는 팩 이름이면 새 기록을 저장해요.
- `bundle list` 는 쓰지 않아요.
- `cleanup-plan` 은 `~/.moai/user-assets.json` 을 Go 목록으로 읽어요(`src/update_cleanup.rs:334-377`). bundle 이 설치한 `moai-*` 스킬이 그 기록과 맞으면 보관 대상이 돼요(`:580-617`).
- `user-assets*.json` 과 앞선 잠금 가드 이름은 HOME 은퇴에서 Go 항목이에요(`src/home_layout.rs:167-168`).

## Interview

- Q1: 판정은 어떻게 고칠까요? 지금: Rust 와 Go 의 기록은 일부러 같은 모양이고, 빈 기록은 내용으로 구별할 수 없어요. 선택지: (추천) Rust 의 파일 이름을 `bundle-assets*` 로 바꾸고 Go 표식 규칙은 그대로 둬요. 고치는 곳은 `src/user_assets.rs`, `src/home_layout.rs`, bundle 테스트의 파일 이름이에요. 앞선 기록이 있는 HOME 은 그대로이고 Go 도구와 기록을 함께 쓰지 않아요 / 작성자 필드를 더해 내용으로 구별해요. `home_state`, `update_cleanup`, 두 쪽 테스트를 고치고, 이름 기준 은퇴 행은 남고, Go 도구가 다시 쓴 파일에도 필드가 남을 수 있고, 표식 규칙이 약해져요 / 올바른 Rust 표식이 있으면 `user-assets.json` 을 Go 표식으로 세지 않아요. `none`·`empty`·`unknown` 이 `go` 가 되는 것은 남고, 실제 `mixed` HOME 이 `rust` 로 읽혀 정리 안내를 잃어요. -> A: 추천안. Rust 의 파일 이름을 `bundle-assets*` 로 바꾸고 Go 표식 규칙은 그대로 둬요(노트 11785)
- Q2: 저널·잠금·가드 이름은요? 선택지: (추천) 네 파일을 모두 `bundle-assets` 이름으로 바꿔 HOME 표 한 줄로 덮어요 / 잠금과 가드는 앞 이름을 두어 Go 도구와 서로 막아요(가드 이름은 은퇴에서 Go 항목이에요) / `~/.moai/bundles/` 하위 폴더로 옮겨요(링크를 검사할 곳이 하나 늘어요). -> A: 추천안. 네 파일을 모두 `bundle-assets` 이름으로 바꾸고 HOME 표 한 줄로 덮어요(노트 11785)
- Q3: `~/.moai` 가 없거나 빈 HOME 은요? 지금: 판정만 고치면 `unknown` 이 남아요. 선택지: (추천) `none` 만 `home_root::adopt_new` 로 표식을 만들고 `empty`·`unknown` 은 그대로 둬요. HOME 폴더 자체가 없으면 지금은 만들지만 이 선택에서는 실패해요 / `empty` 에도 표식을 만들어요(새 함수가 필요해요) / 표식을 만들지 않아요(새 HOME 은 `rust` 가 아니에요). -> A: 추천안. `none` 만 `home_root::adopt_new` 로 표식을 만들어요(노트 11785)
- Q4: 앞선 빌드가 만든 `user-assets.json` 은요? 선택지: (추천) 옮기지 않고 Docs 에 손으로 이름을 바꾸는 조건을 적어요. 거절 HOME 에서는 이전도 쓰기라서 확인에 걸려요 / 이전 명령을 별도 후속 작업으로 만들어요 / `rust-first` HOME 에서만 앞 이름을 읽어 옮겨요. -> A: 추천안. 자동으로 옮기지 않고 Docs 에 손으로 이름을 바꾸는 조건을 적어요(노트 11785)
- Q5: 확인은 어디에 둘까요? 선택지: (추천) `add`·`remove` 에서 팩 이름 확인 뒤에 부르고 그다음 표식을 만들어요 / `add_with`·`remove_with` 안 / `src/ops/bundle.rs`(다른 호출자가 확인 없이 쓸 수 있어요). -> A: 추천안. `add`·`remove` 에서 팩 이름 확인 뒤에 부르고 그다음 표식을 만들어요(노트 11785)
- Q6: `cleanup-plan` 이 Rust 기록을 Go 증거로 읽는 유실 경로는 어디서 닫을까요? 지금: 이름을 바꾸면 새 설치에는 닫혀요. 앞선 기록이 있는 HOME, 그리고 내용이 같은 파일을 Go 목록이 증명하는 경우는 남고, 보관은 `cleanup-revert` 로 되돌릴 수 있는 이동이에요. 선택지: (추천) 남는 경우는 후속 작업으로 하고 Risks 에 적어요 / 여기서 닫아요(`src/update_cleanup.rs` 와 테스트가 늘어요). -> A: 추천안. 남는 경우는 후속 작업으로 하고 Risks 에 적어요(노트 11785)
- Q7: "스캔의 bundle 예외 행이 없어진다"는 어떤 모양일까요? 지금: 경로 함수 네 개는 상태 폴더를 푸는 함수라 스캔에 행이 있어야 해요. 선택지: (추천) 네 행은 예외 문구 없는 보통 `Resolver` 행으로 남기고 `add`·`remove` 의 `Entry` 행을 더해요 / 경로 함수 네 개를 하나로 합쳐 네 행을 없애요(형제 SPEC 의 호출 목록도 바뀌어요). -> A: 추천안. 네 행은 예외 문구 없는 보통 `Resolver` 행으로 남기고 `add`·`remove` 의 `Entry` 행을 더해요(노트 11785)
- Q8: 두 명령의 새 확인을 observe 단계 없이 바로 막게 할까요? 지금: 새로 막는 검사는 observe 부터 시작하는 것이 이 저장소의 규칙이에요. 이 확인은 다른 쓰기 명령에서 이미 막고 있어요. 선택지: (추천) 바로 막아요. 카드 기준이 첫 쓰기 전의 중단을 요구해요 / observe 로 먼저 랜딩해 걸린 횟수를 기록하고 결정 뒤에 막아요(그동안 거절 HOME 에서도 계속 써요). -> A: 추천안. observe 단계 없이 바로 막아요(노트 11785)

## Requirements

추천안 기준이에요. 선택이 달라지면 승인 전에 고쳐요.

- REQ-1: The bundle commands shall name their record, journal, lock and lock guard in the HOME state folder `bundle-assets.json`, `bundle-assets-journal.json`, `bundle-assets.lock` and `bundle-assets.acquire-guard.guard`.
- REQ-2: The HOME name table shall list the four names of REQ-1 as names that this generation writes and keeps.
- REQ-3: When `bundle add` or `bundle remove` names a known pack, the command shall call `home_write::check` in its entry function before its first write under HOME.
- REQ-4 (REQ-3): IF `home_write::check` refuses, THEN the command shall exit non-zero with the refusal text of the check and change no file under HOME or under the target of a linked state folder.
- REQ-5: When the check passes on a HOME whose verdict is `none`, the command shall publish this generation's HOME marker through `home_root::adopt_new` before its first bundle write.
- REQ-6 (REQ-5): IF the marker cannot be published, THEN the command shall exit non-zero before it writes a bundle file or a pack entry.
- REQ-7: The bundle commands shall write nothing under HOME for an unknown pack name.
- REQ-8: A completed `bundle add` or `bundle remove` shall leave the verdict `rust` on a HOME that was `none` or `rust` before it.
- REQ-9: A completed `bundle add` or `bundle remove` shall leave a HOME that passed the write check before it in a verdict that passes the check after it.
- REQ-10: While a HOME holds no Go asset list, the `cleanup-plan` command shall keep a skill folder that only the bundle record names, with the reason `unrecorded`.
- REQ-11: The HOME write scan shall list `add` and `remove` of `src/user_assets.rs` as `Entry` rows.
- REQ-12: The HOME write scan shall class no bundle writer as a write without the write check.

## Acceptance

검증은 임시 HOME 픽스처에서만 해요. AC-1 의 테스트를 가장 먼저 커밋해 실패를 기록하고, 다른 새 테스트도 제품 코드보다 먼저 커밋해요.

- AC-1 (REQ-1, REQ-8): `rust` 임시 HOME 에서 `bundle add backend` 뒤와 `bundle remove backend` 뒤의 판정이 `rust` 이고, 새 이름의 기록이 있고 `user-assets.json` 은 없어요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_rust_home_stays_rust_after_add_and_remove`
- AC-2 (REQ-5, REQ-8): `none` HOME 에서 `add` 와, 다른 `none` HOME 에서 `remove` 가 표식을 만들고 판정이 `rust` 예요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_new_home_is_marked_rust_by_add_and_remove`
- AC-3 (REQ-6): HOME 폴더가 없으면 `add`·`remove` 가 0 이 아닌 종료이고 폴더가 생기지 않아요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_marker_failure_installs_nothing`
- AC-4 (REQ-7): `none` HOME 에서 모르는 팩 이름은 0 이 아닌 종료이고 HOME 스냅숏이 같아요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_unknown_pack_on_new_home_writes_nothing`
- AC-5 (REQ-9): `none`, `empty`, `unknown`, `rust`, `rust-first` HOME 에서 `add` 다음 `remove` 가 모두 성공하고, 각 명령 뒤의 판정이 확인을 통과해요. `empty`·`unknown` 은 표식이 생기지 않아요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_ready_homes_take_a_second_bundle_command`
- AC-6 (REQ-3, REQ-4): 거절 표에 `bundle add`·`bundle remove` 가 있고, 상태 폴더가 있는 모양과 없는 모양의 모든 거절 HOME 에서 0 이 아닌 종료, 확인의 거절 글, 같은 스냅숏이에요. 상태 폴더 없는 `interrupted` 를 포함해요 · verify: `cargo test --locked --offline --test home_write_cli a_refused_home_stops_every_listed_write_command_before_its_first_write`
- AC-7 (REQ-4): 팩을 설치한 HOME 이 `go` 나 `mixed` 가 된 뒤 `remove` 는 멈추고 설치한 파일과 기록이 그대로예요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_refused_home_keeps_installed_pack_files`
- AC-8 (REQ-4): `interrupted` 의 두 모양(옆에 백업, 되돌리지 않은 receipt)에서 `add`·`remove` 가 첫 폴더 생성 전에 멈추고, 판정이 `interrupted` 그대로예요. 백업 모양에서는 `.moai` 가 생기지 않아요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_interrupted_home_stays_interrupted`
- AC-9 (REQ-4): `.moai` 가 HOME 안 폴더, HOME 밖 폴더, 없는 대상을 가리키는 링크일 때 `add`·`remove` 가 멈추고, HOME 과 링크 대상이 그대로이고 `.claude` 가 생기지 않아요(위험한 길 실행) · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_linked_state_folder_runs_stop_and_change_nothing`
- AC-10 (REQ-3): 쓰기를 받는 HOME 의 실행 표에 두 명령이 있고 설치와 제거를 해요 · verify: `cargo test --locked --offline --test home_write_cli a_ready_home_is_written_as_before_by_every_listed_command`
- AC-11 (REQ-1): bundle 테스트 전체가 파일 이름 말고는 앞선 기대를 바꾸지 않고 통과해요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli`
- AC-12 (REQ-1, REQ-9): 링크로 부른 `add`·`remove`·`list` 테스트가 고친 줄 없이 통과해요 · verify: `cargo test --locked --offline --test go_path_retired_cli`
- AC-13 (REQ-2): 새 이름이 HOME 표에 있고 이 세대가 쓰는 이름이에요 · verify: `cargo test --locked --offline --lib every_rust_written_home_name_is_in_the_table`
- AC-14 (REQ-2): `rust-first` HOME 의 `home-retire-plan` 이 새 기록을 `keep`, `this_generation` 으로 답해요 · verify: `cargo test --locked --offline --test bundle_user_assets_cli bh_retire_preview_keeps_the_bundle_record`
- AC-15 (REQ-10): `bundle add backend` 뒤의 `cleanup-plan` 은 Go 목록이 `absent` 이고 `.claude/skills/moai-domain-backend` 가 `keep`, `unrecorded` 예요 · verify: `cargo test --locked --offline --test update_cleanup_cli bh_cleanup_plan_does_not_archive_bundle_installs`
- AC-16 (REQ-11, REQ-12): 스캔에 두 입구 행이 있고, bundle 쓰기 함수의 호출 줄은 입구 함수 아래이고, 예외를 말하는 note 가 없어요 · verify: `cargo test --locked --offline --test home_write_scan bh_bundle_writers_are_entry_rows`
- AC-17 (REQ-11, REQ-12): 체크인한 소스와 스캔의 표가 맞아요. 입구 함수 몸에 확인이 없으면 실패해요 · verify: `cargo test --locked --offline --test home_write_scan every_home_root_use_in_product_code_is_classified`

## Scope

- write: `.moai/specs/SPEC-20261130-bundle-home-check/`, `src/user_assets.rs`, `src/home_layout.rs`, `tests/bundle_user_assets_cli.rs`, `tests/update_cleanup_cli.rs`, `tests/home_write_cli.rs`, `tests/home_write_scan.rs`, `docs/guide/_inbox/SPEC-20261130-bundle-home-check.md`
- read-only: `src/home_write.rs`, `src/home_root.rs`, `src/home_state.rs`, `src/state_root.rs`, `src/home_retire.rs`, `src/update_cleanup.rs`, `src/ops/bundle.rs`, `tests/go_path_retired_cli.rs`, `tests/common/home.rs`, `tests/fixtures/`, `.moai/specs/SPEC-20261127-home-write-check/spec.md`, `.moai/specs/SPEC-20261120-user-asset-bundles/spec.md`, `.moai/specs/SPEC-20261130-home-scan-shapes/spec.md`
- line-lease: `tools/repo_scans.json` 의 `home-write-check` 설명이 bundle 예외를 말할 때만 그 한 줄
- forbidden: Go 표식 판정이나 기존 home-write 기대를 약하게 하는 것, 실제 HOME 읽기와 쓰기, `.claude/` 설정 쓰기, 네트워크, Python, push·태그·릴리스

## Plan

1. 이 초안을 커밋하고 Interview 의 질문을 사용자에게 여쭤요. 승인 전에는 코드와 테스트를 쓰지 않아요.
2. 먼저 필요한 것: `SPEC-20261123-home-state-retire` 의 다음 조각과 `SPEC-20261130-home-scan-shapes` 의 두 랜딩(observe, enforce). 구현의 base 는 그 뒤의 통합 tip 이고, 스캔 행과 호출 표와 실행 테스트의 도우미를 그 tip 에서 다시 읽어요.
3. RED: AC-1 의 테스트만 커밋해 실패를 기록하고, 이어서 다른 새 테스트를 커밋해요.
4. 파일 이름, HOME 표, 앞선 파일 이름을 쓰는 bundle 테스트.
5. `add`·`remove` 의 확인과 표식.
6. 스캔 행과 호출 표(형제 SPEC 이 더한 예외 줄, 예외 분류, 대상 목록, 그 테스트를 걷어내요), 실행 테스트의 두 줄.
7. docs inbox, 필요하면 레지스트리 설명.
8. 새 가드 테스트마다 가드 뮤턴트, AC-9 의 위험한 길 실행, verify 명령, `moai check affected --card`, READY. 4~6 은 한 head 로 제출해요.

반대 순서로 이 작업이 `SPEC-20261130-home-scan-shapes` 보다 먼저 랜딩하게 되면, 그 SPEC 의 REQ-5 와 AC-4 는 그대로 구현할 수 없어서 개정과 재승인이 필요해요. 네 함수는 처음부터 입구 함수 아래로 분류돼요.

## Overrides

아래 줄은 이 SPEC 이 랜딩한 때부터 효력이 없어지거나 달라져요. 그 SPEC 파일들은 고치지 않아요. 줄 번호는 `e1b5f38747`(형제 SPEC 은 `68bb27576c`) 기준이에요.

`SPEC-20261127-home-write-check`

| 줄 | 달라지는 것 |
| --- | --- |
| Non-goals(:40): bundle 두 명령의 검사와 판정 수정 | 이 SPEC 이 해요. 판정은 파일 이름으로 바로잡아요 |
| REQ-3(:59)의 "other than those REQ-38 names" | 그 구절이 없어요 |
| REQ-4(:60)의 "and REQ-38" | REQ-28 의 예외만 남아요 |
| REQ-38(:94) | 철회해요 |
| AC-3(:100)의 개정 7 bundle 예외 문장 | 없어요. 두 명령도 AC-3 의 대상이에요 |
| AC-30(:127) | 철회해요. 같은 테스트 대상은 이제 확인이 있는 동작을 판정해요 |
| Risks(:246)의 bundle 줄 | 새 설치에는 해결돼요. 남는 것은 이 SPEC 의 Risks 예요 |
| D-32(:288) | Undo 칸대로 확인을 걸고 예외를 지워요 |

개정 기록(:34 의 (5)), Scope 의 설명(:137), Q20(:310), Result(:370, :419, :507, :508)는 그때의 기록으로 남고 현재 규칙이 아니에요.

`SPEC-20261120-user-asset-bundles`

| 줄 | 달라지는 것 |
| --- | --- |
| Intent(:12, :14)의 `user-assets.json` 과 같은 자산 파일 | 파일이 `bundle-assets.json` 이에요 |
| REQ-3(:39)의 Go 경로 | 새 경로예요. 기록의 모양은 그대로예요 |
| REQ-6(:42)의 Go 가드 파일과 Go 도구의 가드 존중 | 새 가드 이름이고 Go 도구와 서로 막지 않아요 |
| D3(:87)의 Go 경로 | 모양만 유지해요 |

`SPEC-20261130-home-scan-shapes`

| 항목 | 달라지는 것 |
| --- | --- |
| Non-goals 의 "bundle 쓰기 검사는 별도 후속 작업" | 이 SPEC 이 그 작업이에요 |
| REQ-5, AC-4 | 철회해요. 예외 분류, 대상 목록, 그 테스트를 지워요 |
| D-3 | Undo 칸대로 예외를 지우고 네 함수의 호출 줄을 입구 함수 아래로 바꿔요 |
| Plan 5 의 예외 줄, Risks 의 예외 분류 줄 | 해당 없어요 |

## Risks

모두 코드 읽기이고 실행하지 않았어요.

- 앞선 기록이 있는 HOME 은 계속 `mixed`·`go` 라서 두 명령도 거절해요. 그 기록의 설치본은 보관 후보로 남아요.
- 로컬에는 이 세대의 릴리스 태그(`moai-adk-v*`)가 없어요(원격은 확인하지 않았어요). 앞선 기록은 개발 빌드나 설치본에서 `bundle add` 를 돌린 HOME 에 있을 수 있어요. 2026-11-30 에 사용자의 실제 HOME 에는 그 파일이 없다고 작업 기록이 적어요. 이 SPEC 은 실제 HOME 을 읽지 않았어요.
- `rust-first` HOME 의 실제 Go 목록이 같은 내용의 파일을 증명하면 `cleanup-plan` 이 여전히 보관 대상으로 봐요(되돌릴 수 있는 이동).
- 고치기 전의 `bundle add` 때문에 `interrupted` HOME 이 이미 `unknown`·`go` 가 됐다면 이 변경은 알아내지 못해요.
- 앞선 Go 실행 파일이 동시에 돌면 잠금 이름이 달라 `~/.claude/skills` 를 함께 쓸 수 있어요.
- Go 시절의 팩 선택은 새 기록에 없어요. 은퇴나 정리 뒤의 `remove` 는 기록이 없어 설치한 파일을 남겨요. 앞선 Rust 기록만 있는 `rust-first` HOME 도 같아요.
- 확인은 `~/.moai` 아래 개별 파일의 링크(저널 쓰기는 링크를 따라가요)와 설치 대상 폴더 아래의 링크를 보지 않아요(지금도 그래요).
- 확인과 쓰기 사이에 HOME 이 바뀌는 경우는 다른 명령과 같이 막지 않아요.
- HOME 폴더가 없으면 이제 실패해요. `none` HOME 의 첫 실행 두 개가 겹치면 한쪽이 표식 단계에서 한 번 실패할 수 있어요.
- tidy 목록은 새 이름을 `not_in_table` 로 보일 수 있어요(목록에만 있고 제안하지 않아요).
- `tests/home_write_scan.rs` 는 앞선 두 작업이 끝나야 비어요. 작업 예약의 쓰기 범위는 64패턴이 상한이라 파일을 정확히 적어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 파일 이름을 바꾸고 Go 표식 규칙은 그대로 둬요(Q1) | 판정을 약하게 하지 않아요. Go 세대 제거는 2026-11-21 사용자 결정이에요(`SPEC-20261121-path-root-moai-default`). 초안 기본값, 승인 때 확인 | 이름을 되돌려요(확인과 함께 되돌려야 스스로 거절하지 않아요) |
| D-2 | 네 이름을 모두 바꾸고 HOME 표에 `bundle-assets*` 한 줄을 둬요(Q2) | 앞선 가드 이름은 은퇴에서 Go 항목이에요. 초안 기본값 | 잠금 이름만 되돌리기 |
| D-3 | 입구 함수에서 팩 이름, 확인, 표식의 순서예요(Q5) | 스캔은 함수 몸의 직접 호출을 세고, 모르는 이름은 폴더를 만들지 않아요. 초안 기본값 | 위치 옮기기 |
| D-4 | `none` 만 표식을 만들어요(Q3) | `moai update` 의 적용과 star 질문이 같은 함수를 써요. 초안 기본값 | 호출 지우기 |
| D-5 | 앞선 기록은 옮기지 않아요(Q4) | 거절 HOME 에서는 이전도 쓰기예요. 초안 기본값 | 후속 작업으로 이전 명령 |
| D-6 | observe 단계 없이 바로 막아요(Q8) | 새 검사가 아니라 이미 막는 확인을 두 명령에 더해요. 카드 기준이 첫 쓰기 전의 중단을 요구해요. 초안 기본값 | 두 호출 지우기 |
| D-7 | 경로 함수 네 행은 보통 `Resolver` 행이에요(Q7) | 스캔 정의상 그 함수들은 사용 지점이에요. 초안 기본값 | 함수 합치기 |
| D-8 | 정리 명령의 남는 경우는 후속 작업이에요(Q6) | 새 설치는 닫히고 남는 이동은 되돌릴 수 있어요. 초안 기본값 | 이 SPEC 에 범위 더하기 |
| D-9 | 이 작업이 랜딩하면 `SPEC-20261127-home-write-check` 의 REQ-38, AC-30, D-32, AC-3 의 bundle 예외 문장, REQ-3·REQ-4 의 REQ-38 예외 구절이 효력을 잃고, `SPEC-20261130-home-scan-shapes` 의 REQ-5, AC-4, D-3 이 효력을 잃고, `SPEC-20261120-user-asset-bundles` 의 REQ-3·REQ-6·D3 의 Go 경로와 Go 가드는 REQ-1 의 이름으로 바뀌어요 | 앞 SPEC 을 고치면 그 승인이 풀려서 새 SPEC 에 적어요. 줄 번호는 Overrides 절에 있어요. 초안 기본값, 승인 때 확인 | 이 SPEC 의 랜딩을 되돌리면 앞 줄이 다시 효력을 가져요 |

## Result

2026-12-01 구현. 제품 변경 커밋은 `5fa8d57fec`이고, 테스트를 먼저 커밋했어요(`b4cce1b785` AC-1 실패 기록, `d2c79fde36` 나머지 새 테스트, `880d4de812` AC-16). 구현의 base 는 `SPEC-20261201-home-scan-misses` 의 observe 랜딩이 들어간 `NeXT a0585c8144` 예요.

고치기 전에는 AC-1, 2, 3, 5, 6, 7, 8, 9, 13, 14, 15, 16 의 테스트가 단언에서 실패했어요(AC-4, AC-10 은 처음부터 통과). 고친 뒤 AC-1~17 의 verify 명령을 적힌 그대로 한 번씩 돌려 모두 exit 0 이에요(`5fa8d57fec` 커밋 직전의 작업 트리. 그 뒤 커밋에 더 들어간 것은 테스트 파일 머리 주석, 레지스트리 설명 한 줄, docs inbox 예요).

- AC-1: met · `bh_rust_home_stays_rust_after_add_and_remove`
- AC-2: met · `bh_new_home_is_marked_rust_by_add_and_remove`
- AC-3: met · `bh_marker_failure_installs_nothing`
- AC-4: met · `bh_unknown_pack_on_new_home_writes_nothing`
- AC-5: met · `bh_ready_homes_take_a_second_bundle_command`
- AC-6: met · `a_refused_home_stops_every_listed_write_command_before_its_first_write`
- AC-7: met · `bh_refused_home_keeps_installed_pack_files`
- AC-8: met · `bh_interrupted_home_stays_interrupted`
- AC-9: met · `bh_linked_state_folder_runs_stop_and_change_nothing`(위험한 길 실행: 임시 폴더 안의 링크 세 모양, 최종 코드에서 다시 실행해 1 passed)
- AC-10: met · `a_ready_home_is_written_as_before_by_every_listed_command`
- AC-11: met · `bundle_user_assets_cli` 15 passed. 앞선 테스트 여섯 개는 파일 이름(과 rustfmt 줄바꿈)만 바뀌었고, 파일 머리 주석 한 곳을 새 이름에 맞춰 고쳤어요
- AC-12: met · `go_path_retired_cli` 2 passed, 파일 변경 없음
- AC-13: met · `every_rust_written_home_name_is_in_the_table`
- AC-14: met · `bh_retire_preview_keeps_the_bundle_record`
- AC-15: met · `bh_cleanup_plan_does_not_archive_bundle_installs`
- AC-16: met · `bh_bundle_writers_are_entry_rows`
- AC-17: met · `every_home_root_use_in_product_code_is_classified`

가드 뮤턴트(`5fa8d57fec`, 하나씩 넣고 되돌림):

guard-mutant: bh_rust_home_stays_rust_after_add_and_remove | manifest_path returns the old name user-assets.json | exit 101
guard-mutant: bh_new_home_is_marked_rust_by_add_and_remove | the adopt_new call in remove deleted | exit 101
guard-mutant: bh_marker_failure_installs_nothing | in add, the adopt_new error ignored | exit 101
guard-mutant: bh_unknown_pack_on_new_home_writes_nothing | the unknown-pack check in add deleted | exit 101
guard-mutant: bh_ready_homes_take_a_second_bundle_command | manifest_path returns the old name | exit 101
guard-mutant: bh_refused_home_keeps_installed_pack_files | the home_write::check call in remove deleted | exit 101
guard-mutant: bh_interrupted_home_stays_interrupted | the home_write::check call in add deleted | exit 101
guard-mutant: bh_linked_state_folder_runs_stop_and_change_nothing | the home_write::check call in add deleted | exit 101
guard-mutant: bh_retire_preview_keeps_the_bundle_record | the bundle-assets* row of HOME_TABLE deleted | exit 101
guard-mutant: bh_cleanup_plan_does_not_archive_bundle_installs | manifest_path returns the old name | exit 101
guard-mutant: bh_bundle_writers_are_entry_rows | the CALL_ROWS line of save_manifest changed to class Read | exit 101
guard-mutant: every_home_root_use_in_product_code_is_classified | the home_write::check call in remove deleted | exit 101
guard-mutant: a_refused_home_stops_every_listed_write_command_before_its_first_write | the home_write::check call in add deleted | exit 101
guard-mutant: every_rust_written_home_name_is_in_the_table | the bundle-assets* row of HOME_TABLE deleted | exit 101

스캔에서 예외 분류, 대상 목록, 그 테스트(`the_exception_class_is_refused_outside_the_named_functions`)를 지웠어요(REQ-12, D-9). 다른 규칙·표·단언은 그대로예요. 두 입구가 함께 부르는 쓰기 함수는 `add` 아래로 적었고(한 줄은 입구 하나만 가리켜요), `remove` 몸의 확인은 `remove` 입구 행이 요구해요. `tools/repo_scans.json` 의 `home-write-check` 설명에서 bundle 예외 구절과 `REQ-5` 인용을 뺐어요(라인 리스).

남은 것(이 SPEC 의 범위 밖이거나 파일 이름이 아닌 글): `src/ops/bundle.rs:229-230` 의 도움말이 아직 "user-assets manifest" 라고 해요(읽기 전용 파일). `src/user_assets.rs` 의 오류 글은 `user-assets:` 로 시작해요. Linux·Windows 실행과 전체 `cargo test` 는 돌리지 않았어요.
