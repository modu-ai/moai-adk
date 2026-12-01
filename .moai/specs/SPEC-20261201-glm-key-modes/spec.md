---
id: SPEC-20261201-glm-key-modes
title: "GLM 키를 이름으로 여러 개 보관하고 전역 기본 키나 프로젝트별 키를 골라요"
status: draft
revision: 1
created: 2026-12-01
---

# GLM 키를 이름으로 여러 개 보관하고 전역 기본 키나 프로젝트별 키를 골라요

## Intent

지금 보관함은 프로젝트 폴더마다 glm 키 하나와 모든 프로젝트가 같이 쓰는 `_shared` 키 하나를 둬요. 런처는 `ANTHROPIC_AUTH_TOKEN`, 프로젝트 항목, `_shared` 순서로 읽어요. 키에 이름이 없어서 한 사람이 개인 플랜 키와 팀 플랜 키를 두고 오가려면 프로젝트마다 값을 다시 입력해야 하고, 다음 실행이 어느 키를 쓸지 보여 주는 명령도 없어요.

z.ai 문서(2026-12-01 읽음)는 개인 플랜, 팀 플랜, 표준 API의 키를 따로 관리하고 서로 바꿔 쓸 수 없다고 해요. 팀 플랜은 좌석과 사람이 1:1이고 팀원은 각자 자기 키를 받아요. 계정이나 좌석을 나눠 쓰면 안 되고, 플랜 키는 지원 도구 안에서만 써야 해요. 한 컴퓨터에서 프로젝트마다 키를 바꾸는 것에 대한 규칙은 읽은 페이지에서 찾지 못했어요.

2026-12-01에 base `3cfda4f05a` 에서 temp HOME 과 가짜 값으로 잰 현재 동작이에요.

- 기존 키 테스트 대상 6개의 60건이 통과해요(`key_vault_cli`, `launcher_key_vault`, `launcher_glm_key_file`, `key_set_prompt_terminal_cli`, `key_helper_cli`, `key_import_cli`).
- `key-set` 은 있는 항목을 묻지 않고 바꿔요. 깨진 `_shared` 항목과 권한 000인 항목도 같아요.
- 깨졌거나 읽을 수 없는 `_shared` 항목은 `key-status` 가 `unsafe` 로 답하고(exit 0), `key-helper` 는 키를 내주지 않아요(exit 1).
- 연결된 워크트리는 같은 프로젝트 항목을 읽어요. 폴더 이름이 같은 다른 클론과, 이름을 바꾼 주 폴더는 그 항목을 찾지 못해요. 이름을 되돌리면 다시 찾아요.
- `~/.moai` 가 링크인 HOME 에서 프로젝트 범위의 조회와 `key-helper`, `key-set --shared` 는 거절하지만, `key-status --shared` 는 링크를 따라가 `present` 라고 답해요.
- `key-helper` 에 인자를 하나 더 주면 사용법 오류가 그 인자를 stderr 에 그대로 보여요. `key-import-plan`, `key-import-apply` 는 보여 주지 않아요.

## Docs

GLM 키를 이름을 붙여 여러 개 저장할 수 있어요. 저장은 `moai key-set glm --name work --prompt` 예요. `moai key-use glm work` 는 모든 프로젝트의 기본 키로 정하고(개인 모드), 프로젝트 폴더에서 `moai key-use glm work --project` 는 그 프로젝트에서만 쓰게 해요(팀 모드). `moai key-use glm --clear` 와 `--clear --project` 로 되돌려요. `moai key-which glm` 은 지금 폴더에서 `moai glm` 이 어느 키를 쓰는지 이름과 모드로 알려 주고, `moai key-list glm` 은 저장한 이름을 보여 줘요. 어느 명령도 키 값을 보여 주지 않아요.

고르는 순서는 `ANTHROPIC_AUTH_TOKEN`, 프로젝트에 연결한 이름, 프로젝트 항목, 전역 기본 이름, `_shared` 항목이에요. 연결하거나 기본으로 정한 이름의 키가 없거나 읽을 수 없으면 다른 키로 넘어가지 않고 멈춰요. 아무것도 정하지 않으면 지금과 똑같이 동작해요. 이름과 연결은 이 컴퓨터의 `~/.moai/vault` 에만 저장되고 저장소에 커밋되지 않아요. 워크트리는 연결을 같이 쓰지만, 주 폴더의 이름이나 위치를 바꾸면 다시 연결해야 해요.

## Non-goals

- 저장 항목의 형식, 암호화, `.master.key`, 프로젝트 폴더 이름 규칙은 바꾸지 않아요. 기존 항목을 옮기지 않아요.
- 키가 유효한지 z.ai 에 물어보지 않아요. 한도에 따라 키를 자동으로 바꾸거나 여러 키의 사용량을 합치지 않아요.
- 다른 사람의 키를 받아 오거나 나눠 주는 기능은 만들지 않아요.
- `cc` 런처, `key-import-*` 의 동작, `moai update` 의 keys 계층, `.moai/project.yaml` 은 바꾸지 않아요.
- `claude` 같은 다른 provider 의 이름 있는 키는 만들지 않아요. `key-set claude` 로 저장만 하는 지금 동작은 그대로이고, `moai cc` 는 지금처럼 보관함을 읽지 않아요.
- 도움말과 주석에 남은 예전 상태 폴더 경로 문구를 고치는 일은 별도 작업이 맡아요.
- `key-helper` 의 남는 인자 표시와 링크된 상태 폴더의 `key-status --shared` 읽기는 여기서 고치지 않아요. 따로 보고해요.
- 프로젝트 안에서 깨진 프로젝트 항목을 모델 단계가 다시 묻고 바꾸는 지금 동작은 바꾸지 않아요.

## Requirements

- REQ-1: When `key-set glm --name <name>` receives a usable value, the command shall store it as the named entry `<name>` in the stored entry format of today, in a vault folder no project folder name can take.
- REQ-2 (REQ-1): IF a name is not 1 to 32 characters of a-z, 0-9 and `-` starting with a letter, or has a secret shape, THEN the command that received it shall refuse without quoting it and write nothing.
- REQ-3: When `key-use glm <name>` runs without `--project`, the command shall record `<name>` as the global default name under the HOME vault.
- REQ-4: When `key-use glm <name> --project` runs inside a git work tree, the command shall record `<name>` as the binding of that project under the HOME vault.
- REQ-5 (REQ-3, REQ-4): IF the named entry is absent or unusable, or the project of `--project` cannot be resolved, THEN `key-use` shall refuse and write nothing.
- REQ-6: When `key-use glm --clear` runs, the command shall remove the global default record, or with `--project` the binding of that project, and no key entry. · failure: none — with nothing recorded it answers that nothing was removed
- REQ-7: The launcher shall take the glm key from the first of these that exists: a usable `ANTHROPIC_AUTH_TOKEN`, the binding of the project, the entry of the project, the global default name, the shared entry.
- REQ-8: The `key-helper` command shall hand out the vault key that this order picks for the folder it runs in.
- REQ-9: IF a binding or a default record that the order reaches cannot be read, or names an absent or unusable entry, THEN the launcher and `key-helper` shall stop with a message naming the command that fixes it, and read no later source.
- REQ-10: While no binding and no default name is recorded, the launcher shall report the same key sources and the same refusals as before this change.
- REQ-11: When `key-which glm` runs, the command shall report the source a launch from this folder would use, the name for a named entry, and the mode, `team` for a binding and `personal` for the default name or the shared entry. · failure: none — a launch that would stop is reported with the reason the launcher gives
- REQ-12: When `key-list glm` runs, the command shall list each named entry with its state and whether it is the global default or the binding of this project. · failure: none — it reads only
- REQ-13: When `key-status glm --name <name>` runs, the command shall report the state of that named entry. · failure: none — it reads only
- REQ-14: When `key-remove glm --name <name>` removes or previews an entry, the command shall report whether the name is the global default and which project folders are bound to it, leaving those records in place. · failure: none — a launch that reaches such a record stops by REQ-9
- REQ-15: IF the state folder under HOME, the vault folder or the folder of a record or a named entry is a link or is not private, THEN each command and each launcher read added here shall refuse and read no entry.
- REQ-16: While the glm key in use is a named entry, the glm key step of `moai update` shall print its name and the command that changes it and ask for no key.
- REQ-17: IF a binding or a default record exists and cannot be used, THEN the glm key step shall print the command that fixes it and write no key.
- REQ-18: When the glm key step runs outside a git work tree and the shared entry exists and cannot be read, the step shall say so and ask before it replaces the entry.
- REQ-19 (REQ-18): IF the answer to that question is not `n` or `new`, THEN the step shall write nothing.
- REQ-20: The key commands shall never write a key value to their output, a record, a message or a log, except `key-helper` to a stdout that is not a terminal, as today.
- REQ-21: The key help shall describe the named keys with the pick order and the two modes on `key-use`, `key-list`, `key-which` and every `--name` option.
- REQ-22: IF the provider given to `--name`, `key-use`, `key-list` or `key-which` is not `glm`, THEN the command shall refuse and write nothing.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-22): temp HOME 에서 이름 있는 키 둘을 저장하면 봉인된 항목 두 개가 생기고 값은 파일과 출력 어디에도 평문으로 없어요. 규칙에 어긋나거나 비밀 모양인 이름은 그 글자를 보여 주지 않고 거절하고 아무것도 쓰지 않아요. `glm` 이 아닌 provider 의 이름 저장과 새 명령도 거절하고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_named_key_is_stored_sealed_and_a_bad_name_writes_nothing)'`
- AC-2 (REQ-3, REQ-4, REQ-5, REQ-6): 기본 이름과 프로젝트 연결을 정하고 지울 수 있고, 연결된 워크트리는 같은 연결을 읽어요. 없는 키, 깨진 키, git 밖의 `--project` 는 거절하고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(key_use_records_and_clears_the_default_and_the_binding)'`
- AC-3 (REQ-7, REQ-8): 다섯 출처를 하나씩 더해 가며 dry-run 런처의 출처 이름과 `key-helper` 가 내주는 가짜 값이 순서대로 바뀌어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(the_launcher_and_the_helper_pick_in_one_order)'`
- AC-4 (REQ-9, REQ-14): 연결이나 기본 이름의 키를 지우거나 망가뜨리면, 프로젝트 항목과 `_shared` 가 있어도 런처와 `key-helper` 가 고치는 명령을 알려 주며 멈춰요. `key-remove --name` 의 미리보기와 결과는 기본 이름 여부와 연결한 프로젝트 폴더를 알려 줘요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_record_that_points_nowhere_stops_the_launch)'`
- AC-5 (REQ-10): 이름 기록이 없는 설정의 기존 키 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test key_vault_cli --test launcher_key_vault --test launcher_glm_key_file --test glm_profile_cli --test key_helper_cli --test key_import_cli --test update_keys_cli`
- AC-6 (REQ-11, REQ-12, REQ-13, REQ-20): `key-which`, `key-list`, `key-status --name` 이 출처, 이름, 모드, 상태를 알려 주고 어떤 가짜 값도 출력하지 않아요. 멈출 설정에서는 런처와 같은 이유를 알려 줘요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(which_and_list_say_what_a_launch_uses_without_a_value)'`
- AC-7 (REQ-15): HOME 의 상태 폴더, 보관함, 이름 폴더, 기록 파일이 링크이거나 권한이 열려 있으면 새 명령과 런처가 거절하고 링크 너머를 읽거나 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_linked_or_open_vault_stops_the_named_reads)'`
- AC-8 (REQ-16, REQ-17): 터미널에서 이름 있는 키를 쓰는 중이면 모델 단계가 이름을 알려 주고 키를 묻지 않아요. 기록이 가리키는 키가 없으면 고치는 명령을 알려 주고 아무 항목도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_model_step_reachable_tty -E 'test(a_named_key_in_use_is_told_and_not_asked)'`
- AC-9 (REQ-18, REQ-19): git 밖에서 읽을 수 없는 `_shared` 항목이 있으면 모델 단계가 그 사실을 알려 주고 물어요. 거절하거나 답이 없으면 항목의 바이트가 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_model_step_reachable_tty -E 'test(an_unreadable_shared_key_is_replaced_only_after_a_yes)'`
- AC-10 (REQ-21): 새 명령과 `--name` 의 도움말이 이름 있는 키, 고르는 순서, 두 모드를 설명해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(the_new_key_help_explains_names_order_and_modes)'`

## Scope

- write: `src/key_vault.rs`
- write: `src/session.rs`
- write: `src/model_effort_questions.rs`
- write: `src/ops/key_set.rs`
- write: `src/ops/key_status.rs`
- write: `src/ops/key_remove.rs`
- write: `src/ops/key_use.rs`
- write: `src/ops/key_list.rs`
- write: `src/ops/key_which.rs`
- write: `src/ui_text.rs`
- write: `src/help.rs`
- write: `docs/design-review/appendix/operations/key_set.md`
- write: `docs/design-review/appendix/operations/key_status.md`
- write: `docs/design-review/appendix/operations/key_remove.md`
- write: `docs/design-review/appendix/operations/key_use.md`
- write: `docs/design-review/appendix/operations/key_list.md`
- write: `docs/design-review/appendix/operations/key_which.md`
- write: `docs/rust-product-path.md`
- write: `docs/guide/_inbox/SPEC-20261201-glm-key-modes.md`
- write: `tests/key_names_cli.rs`
- write: `tests/update_model_step_reachable_tty.rs`
- write: `tests/model_effort_questions.rs`
- write: `tests/home_write_cli.rs`
- write: `tests/home_write_scan.rs`
- write: `tests/areas.toml`
- write: `tests/fixtures/help/*.txt`
- write: `tools/repo_scans.json`
- write: `.moai/specs/SPEC-20261201-glm-key-modes/spec.md`
- read-only: `src/identity.rs`
- read-only: `src/glm_settings.rs`
- read-only: `src/key_prompt.rs`
- read-only: `src/update_keys.rs`
- read-only: `src/lane_env.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. RED: `tests/key_names_cli.rs` 와 터미널 테스트 두 개를 먼저 써서 지금 바이너리에서 실패하는 것을 기록해요.
2. GREEN: `key_vault` 에 이름 폴더, 기록 읽기·쓰기, 고르는 순서 하나를 두고 런처, `key-helper`, `key-which`, 모델 단계가 같이 써요. 새 명령 파일 셋과 `--name` 을 더해요.
3. 도움말, 명령 문서 조각, 문서 초안을 맞춰요. 공유 파일은 줄 리스로 써요.
4. 위험 경로: temp HOME 에서 실제 바이너리로 링크된 폴더, 열린 권한, 가리키는 곳이 없는 기록을 실행해요. 실제 보관함과 실제 HOME 은 열지 않고 가짜 값만 써요.
5. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 테스트의 뮤턴트.

## Risks

- 주 폴더를 옮기거나 이름을 바꾸면 연결을 찾지 못해서, 팀 프로젝트가 아무 알림 없이 기본 키나 `_shared` 키로 실행될 수 있어요. `key-which` 로 확인할 수 있고, 저장 위치를 `project.yaml` 로 바꾸면 없어지는 위험이에요.
- 예전 빌드의 moai 는 이름 기록을 몰라서 프로젝트 항목이나 `_shared` 키를 써요.
- `key-helper` 는 실행된 폴더의 프로젝트를 봐요(지금과 같아요). Claude Code 가 어느 폴더에서 helper 를 부르는지는 확인하지 않았어요.
- 키를 이름 자리에 잘못 입력할 수 있어요. 길이와 글자 규칙, 비밀 모양 검사로 거절하고 글자를 보여 주지 않아요.
- Windows 에는 권한 검사가 없어요(지금과 같아요).
- 경로 문구를 고치는 별도 작업이 `src/ops/key_*.rs`, `src/key_vault.rs`, `src/session.rs`, `docs/rust-product-path.md` 의 같은 파일을 만져요. 나중에 랜딩하는 쪽이 머지해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 기존 `key-*` 이름을 이어 `key-set --name`, `key-use`, `key-list`, `key-which` 를 더해요. | 초안의 기본안이고 사용자 답을 기다려요. 사용법 오류가 인자를 숨기는 `key.` 규칙을 그대로 받아요. | 개정 |
| D-2 | 모드는 따로 저장하지 않고, 고른 방법에서 `personal` 과 `team` 을 보여 줘요. | 초안의 기본안이고 사용자 답을 기다려요. | 개정 |
| D-3 | 프로젝트 연결과 전역 기본 이름은 HOME 의 보관함에 저장해요. | 초안의 기본안이고 사용자 답을 기다려요. 팀원마다 자기 키를 쓰고 저장소에 이름이 남지 않아요. | `key-use --clear` |
| D-4 | 순서는 환경 변수, 프로젝트 연결, 프로젝트 항목, 기본 이름, `_shared` 예요. | 나중에 직접 정한 연결이 앞서고, 기록이 없으면 지금 순서와 같아요. | 개정 |
| D-5 | 읽을 수 없는 `_shared` 키를 말없이 바꾸는 문제를 이번에 같이 고쳐요. | 초안의 기본안이고 사용자 답을 기다려요. 같은 모델 단계 함수를 고쳐요. | REQ-18, REQ-19 를 빼는 개정 |
| D-6 | 이름 키를 지워도 그 이름을 가리키는 기록은 남기고, 실행은 멈춰요. | 팀 프로젝트가 말없이 개인 키로 넘어가지 않게 해요. | `key-use --clear` |
| D-7 | 이름 키를 쓰는 중이면 모델 단계는 키를 묻지 않아요. | 프로젝트 항목에 쓴 값은 연결에 가려 쓰이지 않아요. | 개정 |
| D-8 | 이름, 기본 키, 연결은 `glm` 에만 둬요. | 초안의 기본안이고 사용자 답을 기다려요. `moai cc` 는 보관함의 키를 읽지 않아서 다른 provider 의 이름은 쓰이는 곳이 없어요. | provider 를 넓히는 개정 |

## Interview

- Q1: 명령 모양은 어떻게 할까요? → A: 아직 답이 없어요(2026-12-01 리더에게 물음, 기본안 D-1).
- Q2: 모드 이름과 저장 방식은 어떻게 할까요? → A: 아직 답이 없어요(기본안 D-2).
- Q3: 프로젝트 연결을 어디에 저장할까요? → A: 아직 답이 없어요(기본안 D-3).
- Q4: 읽을 수 없는 `_shared` 키 문제를 같이 고칠까요? → A: 아직 답이 없어요(기본안 D-5).
- Q5: 이름, 기본 키, 연결을 `glm` 과 `claude` 공통으로 할까요? → A: 아직 답이 없어요(기본안 D-8).
