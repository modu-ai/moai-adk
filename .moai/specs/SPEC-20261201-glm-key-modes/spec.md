---
id: SPEC-20261201-glm-key-modes
title: "GLM 키를 이름으로 여러 개 보관하고 프로젝트마다 쓸 키를 골라요"
status: approved
revision: 3
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "리더 세션의 선택 질문(2026-12-01)에서 사용자가 REQ-13 은 \"개정 3: 쓰기 열린 때만 거절 (추천)\" 을 고른 뒤, 개정 3을 \"이 digest로 승인 (추천)\" 으로 승인했어요. 리더가 장부 결정 노트 12011 과 12026 에 질문과 답을 그대로 적었고 레인은 그 노트를 옮겨 적어요."
  digest: "sha256:ed8aa5221e1591e1e48483b6f9bdb5133641694db4030e703c453de1d836e631"
---

# GLM 키를 이름으로 여러 개 보관하고 프로젝트마다 쓸 키를 골라요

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

GLM 키를 이름을 붙여 여러 개 저장할 수 있어요. 저장은 `moai key-set glm --name work --prompt` 예요. 프로젝트 폴더에서 `moai key-use glm work` 를 실행하면 그 프로젝트는 `work` 키를 써요. `moai key-use glm --clear` 로 연결을 풀어요. `moai key-which glm` 은 지금 폴더에서 `moai glm` 이 어느 키를 쓰는지 알려 줘요. 어느 명령도 키 값을 보여 주지 않아요.

고르는 순서는 `ANTHROPIC_AUTH_TOKEN`, 프로젝트에 연결한 이름, 프로젝트 항목, `_shared` 항목이에요. 모든 프로젝트가 같이 쓰는 키는 지금처럼 `moai key-set glm --shared` 로 둬요. 연결한 이름의 키가 없거나 읽을 수 없으면 다른 키로 넘어가지 않고 멈춰요. 아무것도 연결하지 않으면 지금과 똑같이 동작해요. 이름과 연결은 이 컴퓨터의 `~/.moai/vault` 에만 저장되고 저장소에 커밋되지 않아요. 워크트리는 연결을 같이 쓰지만, 주 폴더의 이름이나 위치를 바꾸면 다시 연결해야 해요.

## Non-goals

- 개인 모드와 팀 모드 같은 모드를 두지 않고, 명령의 출력에도 모드를 보이지 않아요.
- 전역 기본 이름을 정하는 기록과 저장한 이름을 나열하는 명령은 만들지 않아요.
- 저장 항목의 형식, 암호화, `.master.key`, 프로젝트 폴더 이름 규칙은 바꾸지 않아요. 기존 항목을 옮기지 않아요.
- 키가 유효한지 z.ai 에 물어보지 않아요. 한도에 따라 키를 자동으로 바꾸거나 여러 키의 사용량을 합치지 않아요.
- 다른 사람의 키를 받아 오거나 나눠 주는 기능은 만들지 않아요.
- `cc` 런처, `key-import-*` 의 동작, `moai update` 의 keys 계층, `.moai/project.yaml` 은 바꾸지 않아요.
- `claude` 같은 다른 provider 의 이름 있는 키는 만들지 않아요. `key-set claude` 로 저장만 하는 지금 동작은 그대로이고, `moai cc` 는 지금처럼 보관함을 읽지 않아요.
- 도움말과 주석에 남은 예전 상태 폴더 경로 문구를 고치는 일은 별도 작업이 맡아요.
- `key-helper` 의 남는 인자 표시와 링크된 상태 폴더의 `key-status --shared` 읽기는 별도 작업이 맡아요.
- 프로젝트 안에서 깨진 프로젝트 항목을 모델 단계가 다시 묻고 바꾸는 지금 동작은 바꾸지 않아요.

## Requirements

- REQ-1: When `key-set glm --name <name>` receives a usable value, the command shall store it as the named entry `<name>` in the stored entry format of today, in a vault folder no project folder name can take.
- REQ-2 (REQ-1): IF a name is not 1 to 32 characters of a-z, 0-9 and `-` starting with a letter, or has a secret shape, THEN the command that received it shall refuse without quoting it and write nothing.
- REQ-3: When `key-use glm <name>` runs inside a git work tree, the command shall record `<name>` as the binding of that project under the HOME vault.
- REQ-4 (REQ-3): IF the named entry is absent or unusable, or the project of the current folder cannot be resolved, THEN `key-use` shall refuse and write nothing.
- REQ-5: When `key-use glm --clear` runs, the command shall remove the binding of that project and no key entry. · failure: none — with nothing recorded it answers that nothing was removed
- REQ-6: The launcher shall take the glm key from the first of these that exists: a usable `ANTHROPIC_AUTH_TOKEN`, the binding of the project, the entry of the project, the shared entry.
- REQ-7: The `key-helper` command shall hand out the vault key that this order picks for the folder it runs in.
- REQ-8: IF a binding record cannot be read, or names an absent or unusable entry, THEN the launcher and `key-helper` shall stop with a message naming the command that fixes it, and read no later source.
- REQ-9: While the project has no binding, the launcher shall report the same key sources and the same refusals as before this change.
- REQ-10: When `key-which glm` runs, the command shall report the source a launch from this folder would use, with the name for a named entry. · failure: none — a launch that would stop is reported with the reason the launcher gives
- REQ-11: When `key-status glm --name <name>` runs, the command shall report the state of that named entry. · failure: none — it reads only
- REQ-12: When `key-remove glm --name <name>` removes or previews an entry, the command shall report which project folders are bound to the name, leaving those records in place. · failure: none — a launch that reaches such a record stops by REQ-8
- REQ-13: IF the state folder under HOME is a link or is writable by group or other users, or the vault folder or the folder of a record or a named entry is a link or is not private, THEN each command and each launcher read added here shall refuse and read no entry.
- REQ-14: While the glm key in use is a named entry, the glm key step of `moai update` shall print its name and the command that changes it and ask for no key.
- REQ-15: IF a binding record exists and cannot be used, THEN the glm key step shall print the command that fixes it and write no key.
- REQ-16: When the glm key step runs outside a git work tree and the shared entry exists and cannot be read, the step shall say so and ask before it replaces the entry.
- REQ-17 (REQ-16): IF the answer to that question is not `n` or `new`, THEN the step shall write nothing.
- REQ-18: The key commands shall never write a key value to their output, a record, a message or a log, except `key-helper` to a stdout that is not a terminal, as today.
- REQ-19: The key help shall describe the named keys with the pick order on `key-use`, `key-which` and every `--name` option.
- REQ-20: IF the provider given to `--name`, `key-use` or `key-which` is not `glm`, THEN the command shall refuse and write nothing.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-20): temp HOME 에서 이름 있는 키 둘을 저장하면 봉인된 항목 두 개가 생기고 값은 파일과 출력 어디에도 평문으로 없어요. 규칙에 어긋나거나 비밀 모양인 이름은 그 글자를 보여 주지 않고 거절하고 아무것도 쓰지 않아요. `glm` 이 아닌 provider 의 이름 저장, `key-use`, `key-which` 도 거절하고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_named_key_is_stored_sealed_and_a_bad_name_writes_nothing)'`
- AC-2 (REQ-3, REQ-4, REQ-5): 프로젝트 연결을 정하고 풀 수 있고, 연결된 워크트리는 같은 연결을 읽어요. 없는 키, 깨진 키, git 밖의 연결은 거절하고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(key_use_binds_and_clears_the_project)'`
- AC-3 (REQ-6, REQ-7): 네 출처를 하나씩 더해 가며 dry-run 런처의 출처 이름과 `key-helper` 가 내주는 가짜 값이 순서대로 바뀌어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(the_launcher_and_the_helper_pick_in_one_order)'`
- AC-4 (REQ-8, REQ-12): 연결한 이름의 키를 지우거나 망가뜨리면, 프로젝트 항목과 `_shared` 가 있어도 런처와 `key-helper` 가 고치는 명령을 알려 주며 멈춰요. `key-remove --name` 의 미리보기와 결과는 연결한 프로젝트 폴더를 알려 줘요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_binding_that_points_nowhere_stops_the_launch)'`
- AC-5 (REQ-9): 연결이 없는 설정의 기존 키 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test key_vault_cli --test launcher_key_vault --test launcher_glm_key_file --test glm_profile_cli --test key_helper_cli --test key_import_cli --test update_keys_cli`
- AC-6 (REQ-10, REQ-11, REQ-18): `key-which` 와 `key-status --name` 이 출처, 이름, 상태를 알려 주고 어떤 가짜 값도 출력하지 않아요. 멈출 설정에서는 런처와 같은 이유를 알려 줘요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(which_and_status_say_what_a_launch_uses_without_a_value)'`
- AC-7 (REQ-13): HOME 의 상태 폴더가 링크이거나 그룹·다른 사용자가 쓸 수 있으면, 또는 보관함, 이름 폴더, 기록 파일이 링크이거나 권한이 열려 있으면 새 명령과 런처가 거절하고 링크 너머를 읽거나 쓰지 않아요. 상태 폴더가 읽기만 열려 있으면(0755) 이름 키가 그대로 동작해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_linked_or_open_vault_stops_the_named_reads)'`
- AC-8 (REQ-14, REQ-15): 터미널에서 이름 있는 키를 쓰는 중이면 모델 단계가 이름을 알려 주고 키를 묻지 않아요. 연결이 가리키는 키가 없으면 고치는 명령을 알려 주고 아무 항목도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_model_step_reachable_tty -E 'test(a_named_key_in_use_is_told_and_not_asked)'`
- AC-9 (REQ-16, REQ-17): git 밖에서 읽을 수 없는 `_shared` 항목이 있으면 모델 단계가 그 사실을 알려 주고 물어요. 거절하거나 답이 없으면 항목의 바이트가 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_model_step_reachable_tty -E 'test(an_unreadable_shared_key_is_replaced_only_after_a_yes)'`
- AC-10 (REQ-19): 새 명령과 `--name` 의 도움말이 이름 있는 키와 고르는 순서를 설명해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(the_new_key_help_explains_names_and_order)'`

## Scope

- write: `src/key_vault.rs`
- write: `src/session.rs`
- write: `src/model_effort_questions.rs`
- write: `src/ops/key_set.rs`
- write: `src/ops/key_status.rs`
- write: `src/ops/key_remove.rs`
- write: `src/ops/key_use.rs`
- write: `src/ops/key_which.rs`
- write: `src/ui_text.rs`
- write: `src/help.rs`
- write: `docs/design-review/appendix/operations/key_set.md`
- write: `docs/design-review/appendix/operations/key_status.md`
- write: `docs/design-review/appendix/operations/key_remove.md`
- write: `docs/design-review/appendix/operations/key_use.md`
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
2. GREEN: `key_vault` 에 이름 폴더, 연결 기록 읽기·쓰기, 고르는 순서 하나를 두고 런처, `key-helper`, `key-which`, 모델 단계가 같이 써요. `key-use`, `key-which` 명령 파일과 `--name` 을 더해요.
3. 도움말, 명령 문서 조각, 문서 초안을 맞춰요. 공유 파일은 줄 리스로 써요.
4. 위험 경로: temp HOME 에서 실제 바이너리로 링크된 폴더, 열린 권한, 가리키는 곳이 없는 연결을 실행해요. 실제 보관함과 실제 HOME 은 열지 않고 가짜 값만 써요.
5. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 테스트의 뮤턴트.

## Risks

- 주 폴더를 옮기거나 이름을 바꾸면 연결을 찾지 못해서, 그 프로젝트가 아무 알림 없이 프로젝트 항목이나 `_shared` 키로 실행될 수 있어요. `key-which` 로 확인해요.
- 예전 빌드의 moai 는 연결 기록을 몰라서 프로젝트 항목이나 `_shared` 키를 써요.
- 저장한 이름을 나열하는 명령이 없어서, 이름을 잊으면 `moai` 명령으로 찾을 수 없어요.
- `key-helper` 는 실행된 폴더의 프로젝트를 봐요(지금과 같아요). Claude Code 가 어느 폴더에서 helper 를 부르는지는 확인하지 않았어요.
- 키를 이름 자리에 잘못 입력할 수 있어요. 길이와 글자 규칙, 비밀 모양 검사로 거절하고 글자를 보여 주지 않아요.
- Windows 에는 권한 검사가 없어요(지금과 같아요).
- 경로 문구를 고치는 별도 작업이 `src/ops/key_*.rs`, `src/key_vault.rs`, `src/session.rs`, `docs/rust-product-path.md` 의 같은 파일을 만져요. 나중에 랜딩하는 쪽이 머지해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 기존 `key-*` 명령을 확장해요: `key-set`, `key-status`, `key-remove` 의 `--name`, 새 `key-use`, `key-which`. | 사용자 답(Q1). 사용법 오류가 인자를 숨기는 `key.` 규칙을 그대로 받아요. | 개정 |
| D-2 | 모드를 두지 않고 전역 기본 이름도 두지 않아요. 모든 프로젝트가 같이 쓰는 키는 지금의 `_shared` 항목이에요. | 사용자 답(Q2)과 리더의 해석(이름 있는 키 저장, 프로젝트 연결, `key-which` 만 남겨요). | 개정 |
| D-3 | 프로젝트 연결은 HOME 의 보관함에 저장해요. | 사용자 답(Q3). | `key-use --clear` |
| D-4 | 순서는 환경 변수, 프로젝트 연결, 프로젝트 항목, `_shared` 예요. | 나중에 직접 정한 연결이 앞서고, 연결이 없으면 지금 순서와 같아요. | 개정 |
| D-5 | git 밖에서 읽을 수 없는 `_shared` 키를 묻지 않고 바꾸는 문제를 이번에 같이 고쳐요(REQ-16, REQ-17). | 사용자 답(Q4). 질문 문장이 이 문제를 다르게 설명해서 승인할 때 내용을 다시 확인해요. | REQ-16, REQ-17 을 빼는 개정 |
| D-6 | 이름 키를 지워도 그 이름을 가리키는 연결은 남기고, 실행은 멈춰요. | 그 프로젝트가 말없이 다른 키로 넘어가지 않게 해요. | `key-use --clear` |
| D-7 | 이름 키를 쓰는 중이면 모델 단계는 키를 묻지 않아요. | 프로젝트 항목에 쓴 값은 연결에 가려 쓰이지 않아요. | 개정 |
| D-8 | 이름과 연결은 `glm` 에만 둬요. | 사용자 답(Q5). `moai cc` 는 보관함의 키를 읽지 않아요. | provider 를 넓히는 개정 |
| D-9 | 이름을 나열하는 명령은 만들지 않아요. | 리더의 해석(D-2 와 같은 근거). | `key-list` 를 더하는 개정 |
| D-10 | HOME 의 상태 폴더는 링크이거나 그룹·다른 사용자의 쓰기 권한이 있을 때만 거절해요. 읽기만 열린 상태 폴더는 통과해요. | 사용자 답(Q8). 다른 HOME 쓰기가 상태 폴더를 기본 권한으로 만들 수 있고, 키와 연결은 0700 보관함 안에 있어요. | 개정 |

## Interview

- Q1: 키를 다루는 명령 모양을 어떻게 할까요? → A: 기존 명령 확장(추천안). 2026-12-01 리더 세션의 선택 질문.
- Q2: 개인(personal)·팀(team) 모드를 어떻게 다룰까요? → A: 팀/개인 모드 없이 키만 저장해서 처리(사용자가 직접 쓴 답).
- Q3: 프로젝트와 키의 연결을 어디에 저장할까요? → A: HOME 보관함(추천안).
- Q4: 옛 GLM 키 파일 정리 작업을 함께 할까요? → A: 같이(추천안). 실제 대상은 읽을 수 없는 공용 키를 묻지 않고 바꾸는 문제라서 질문 문장과 달라요.
- Q5: 키 보관함을 어느 제공자까지 다룰까요? → A: glm만(추천안).
- Q6: 질문 문장을 바로잡아, 모델 단계가 공용 키를 묻지 않고 덮어쓰는 문제를 같이 처리할까요? → A: 같이(추천안).
- Q7: 저장한 이름을 나열하는 명령을 되살릴까요? → A: 빼두기(추천안).
- Q8: 상태 폴더가 0700 이 아니면 이름 키를 거절하는 승인안은 보통 설치에서 막힐 수 있는데 어떻게 할까요? → A: 개정 3: 쓰기 열린 때만 거절(추천안).

## Result

구현 head 는 `3cb14c2036` 이고, 그 뒤에 통합 tip `729693d93d` 를 한 번 머지했어요(`2326ad747f`, 충돌은 `tests/home_write_cli.rs` 의 행 개수 한 곳). 아래 `verify:` 명령은 `3cb14c2036` 에서 적힌 그대로 돌렸고 모두 exit 0 이에요. 머지 뒤에는 `home_write_cli` 와 `home_write_scan` 57건이 통과했어요. 머지는 `src/key_vault.rs`, `src/session.rs`, `src/model_effort_questions.rs`, `src/ops/` 와 `tests/key_names_cli.rs` 를 바꾸지 않았어요.

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met
- AC-5: met
- AC-6: met
- AC-7: met
- AC-8: met
- AC-9: met
- AC-10: met

AC-5 는 60건 통과, 3건 건너뜀이고 나머지는 각 1건 통과예요. RED 는 `5bbc94d000`(새 테스트 9건 실패)과 개정 3의 `b9d0c70515`(0755 상태 폴더 경우 1건 실패)에 기록했어요.

위험 경로(Plan 4)는 AC-4 와 AC-7 테스트가 temp HOME 에서 실제 바이너리로 실행했어요: 링크된 상태 폴더·보관함·이름 폴더·기록, 열린 권한(상태 폴더 0720·0702, 다른 폴더 0750, 기록 0640), 가리키는 키가 없는 연결. 실제 보관함과 실제 HOME 은 열지 않았어요.

새 가드 테스트의 뮤턴트예요. 코드를 빼거나 바꾼 뒤 그 테스트가 실패했고 되돌렸어요. AC-7 의 셋은 `0d9b5c237c`, 나머지는 `3cb14c2036` 에서 돌렸고 두 head 사이에 대상 코드는 같아요.

- guard-mutant: a_named_key_is_stored_sealed_and_a_bad_name_writes_nothing | secret-shape check in check_key_name | exit 100
- guard-mutant: key_use_binds_and_clears_the_project | named-key read in bind | exit 100
- guard-mutant: the_launcher_and_the_helper_pick_in_one_order | binding lookup in read | exit 100
- guard-mutant: a_binding_that_points_nowhere_stops_the_launch | absent-key refusal in bound_key | exit 100
- guard-mutant: which_and_status_say_what_a_launch_uses_without_a_value | name field of key-which | exit 100
- guard-mutant: a_linked_or_open_vault_stops_the_named_reads | state folder mask 0o022 -> 0o020 | exit 100
- guard-mutant: a_linked_or_open_vault_stops_the_named_reads | state folder mask 0o022 -> 0o002 | exit 100
- guard-mutant: a_linked_or_open_vault_stops_the_named_reads | state folder mask removed (private rule) | exit 100
- guard-mutant: the_new_key_help_explains_names_and_order | pick-order sentence in key-use help | exit 100
- guard-mutant: a_named_key_in_use_is_told_and_not_asked | bound_key call in the model step | exit 100
- guard-mutant: an_unreadable_shared_key_is_replaced_only_after_a_yes | unreadable shared entry condition | exit 100

설계와 다른 점과 남은 것이에요.

- 보관함 순서(연결, 프로젝트, 공용)는 `key_vault` 에 두고, 환경 변수와 옛 키 파일 단계는 `session` 에 남겨 `key-which` 가 같은 함수를 불러요. HOME 을 읽는 자리 목록이 그 위치를 정해 둬서예요.
- `key-remove --name` 은 읽을 수 없는 연결 기록의 폴더를 `unread_records` 로 따로 알려요.
- 공용 항목의 상태를 확인조차 할 수 없으면 모델 단계는 전처럼 키를 묻고, 그 뒤의 쓰기가 실패해요. 항목은 바뀌지 않아요(코드로 읽음, 테스트 없음).
- 돌리지 않음: Windows·Linux, 다른 사용자가 가진 상태 폴더를 바이너리로 실행, 연결 기록 64바이트 상한의 경계, 전체 `cargo test`.
