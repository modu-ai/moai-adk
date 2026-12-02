---
id: SPEC-20261202-key-cli-usability
title: "moai 키 명령 사용법 줄, 폴더 이동·이름 변경 경고, key-list 명령"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "리더 세션의 선택 질문(2026-12-02)에서 사용자가 \"승인 (추천)\" 을 골랐어요. 리더가 장부 결정 노트 12210 에 질문과 답, 기준 해석(카드 기준 1 의 고치기 전 실패는 새 동작 테스트에 해당, 두 프로젝트 두 키 테스트는 보존 확인) 을 그대로 적었고 레인은 그 노트를 옮겨 적어요."
  digest: "sha256:12c901d8f10fb626a2d5cdc8a66eb77e85292bd8fdcb1f229230e2174f26dac1"
---

# moai 키 명령 사용법 줄, 폴더 이동·이름 변경 경고, key-list 명령

## Intent

사용자가 2026-12-02에 glm 키를 프로젝트마다 하나씩, 두 프로젝트에 이름 있는 키 두 개로 쓰는 시나리오를 물었고, 리더가 통합 tip `8e76d66db5039030687c6bccf168c2879dabdb93` 에서 전수 조사했어요(키 테스트 69건 통과, 3건 건너뜀). 두 시나리오 모두 동작하지만 여섯 군데가 아팠어요: 벌거벗은 키 명령의 사용법 줄이 없고, 주 폴더를 옮기거나 이름을 바꾸면 프로젝트 키와 연결이 조용히 풀려 공용 키로 넘어가며, 연결이 있는 프로젝트에서 `key-status` 가 연결을 말해 주지 않고, 환경 변수가 무엇을 건너뛰는지 `key-which` 가 말해 주지 않고, 사용자 문서가 없고, 두 프로젝트 두 이름을 한 번에 잇는 테스트가 없어요. 여기에 사용자가 2026-12-02에 저장한 키 이름과 연결된 프로젝트를 보여 주는 명령(`key-list`)을 만들기로 골랐어요. 이 선택은 `SPEC-20261201-glm-key-modes` 의 Non-goal 과 D-9 를 뒤집어요.

이 변경은 이미 랜딩된 두 작업 위에 얹혀요. `SPEC-20261201-glm-key-modes` 는 이름 있는 키와 프로젝트 연결, 고르는 순서를 만들었고, `SPEC-20261201-key-vault-leaks` 는 키 명령 줄의 사용법 오류를 입력을 보여 주지 않는 고정 문구로 바꿨어요(그 REQ-1, REQ-2). 이 SPEC 의 사용법 줄은 그 고정 문구 경로를 명령별로 한 줄 더 구체화하는 것이고, 어느 exit 코드도 바꾸지 않아요.

## Docs

`moai key-use` 나 `moai key-status` 를 인자 없이 치면 이제 그 명령의 사용법 줄과 예시 한 줄이 보여요. 입력한 어떤 글자도 다시 보여 주지 않는 건 그대로예요.

프로젝트 폴더를 옮기거나 이름을 바꾸면 그 프로젝트는 지금처럼 공용 키로 실행되지만, 이제 `key-which glm` 과 런처가 알려 줘요: 보관함에 같은 이름에서 다른 식별자로 저장해 둔 키 항목이 있으니 `moai key-use glm <name>` 으로 다시 연결하거나 `moai key-set glm --shared` 로 공용 키를 다시 두라는 말이에요.

연결이 있는 프로젝트에서 `key-status glm` 은 연결된 키 이름과 `moai key-which glm` 을 함께 알려 줘요. 환경 변수 `ANTHROPIC_AUTH_TOKEN` 이 있으면 `key-which glm` 이 그 변수가 건너뛰는 보관함 쪽 선택(연결 이름 포함)을 함께 알려 줘요. `moai key-list glm` 은 저장해 둔 키 이름과 각 이름에 연결된 프로젝트 폴더를 보여 줘요. 어느 답에도 키 값과 길이, 지문은 없어요.

## Non-goals

- 키 값, 길이, 지문을 어디에도 보여 주지 않아요. 지금도 그런 것과 같아요.
- `glm` 밖의 provider 에는 이름 있는 키와 이 명령을 두지 않아요.
- 키 명령이 아닌 줄의 사용법 오류와, 인자가 남는 경우나 모르는 플래그처럼 Required 가 빠진 게 아닌 종류의 키 명령 오류는 지금 고정 문구 그대로예요.
- 연결이나 프로젝트 항목이 있을 때의 실행은 바꾸지 않아요. 옮겨진 폴더도 공용 키로 넘어가는 동작 자체는 그대로고, 조용한 것만 없애요.
- 환경 변수가 있을 때 런처가 경고 노트를 더하지 않아요. 그 경우는 `key-which` 가 대신해요.
- 어떤 키에도 연결 기록이 없는 고아 연결은 `key-list` 가 따로 나열하지 않아요. `key-which` 와 `key-remove --name` 이 이미 보여 줘요.
- 보관 항목의 형식, 암호화, `.master.key`, 프로젝트 폴더 이름 규칙은 바꾸지 않아요.
- `key-helper`, `key-set`, `key-remove`, `key-import-*`, `keys-revert` 의 동작은 바꾸지 않아요.
- 사용자 문서는 keys 페이지와 README 만 고쳐요. 다른 문서 페이지는 그대로예요.
- Windows 의 링크와 junction 동작은 확인하지 않아요(지금과 같아요).

## Requirements

- REQ-1: When a key command is refused because a required argument is missing, the `moai` binary shall print on stderr that subcommand's fixed usage line and one fixed example that quote no argument typed on the line.
- REQ-2 (REQ-1): IF the refusal is of any other kind, or the line names no key command, THEN the `moai` binary shall keep the stderr text, the stdout envelope and the exit code each refused line has today.
- REQ-3: When a launch from a project resolves a vault folder that holds no glm entry and no binding record, and a sibling vault folder with the same `<name>-` prefix and a different hex holds a glm entry or a binding record, `key-which glm` shall report a fixed warning that names an earlier name of this folder and another clone as the two possibilities and names the commands that re-record the key. · failure: none — a vault read that stops answers as today
- REQ-4 (REQ-3): IF the project's own entry or binding is present, or no sibling folder matches, THEN `key-which glm` shall answer as before this change.
- REQ-5: When the glm launcher's vault read falls through to the shared entry or finds none, and the warning of REQ-3 applies to that folder, the launcher shall push that same fixed warning into its launch notes. · failure: none — the note is additive; the picked source, the exit code and every refusal stay as today
- REQ-6 (REQ-5): IF the launch picks a named or project key, or the launch stops, THEN the launcher shall push no such note.
- REQ-7: When `key-status glm` runs in a project whose binding record is readable, the command shall add the bound key's name and a pointer to `moai key-which glm` to its answer. · failure: none — the command reads only
- REQ-8 (REQ-7): IF the project has no readable binding record, or the scope is `--name` or `--shared`, THEN `key-status` shall answer exactly as before this change.
- REQ-9: When the source `key-which glm` answers is the `ANTHROPIC_AUTH_TOKEN` variable, the command shall also report the source and the bound name the vault would pick with that variable unset. · failure: none — nothing stored or a refused read is reported as none
- REQ-10: When `key-list glm` runs, the command shall list every stored named glm key by name with its entry state and the project folders whose binding records name it. · failure: none — an absent vault answers an empty list
- REQ-11 (REQ-10): IF a name folder or a record is a link or is writable by others or cannot be read, or the provider is not glm, THEN the command shall refuse or report that piece and skip nothing silently.
- REQ-12: When two projects on one machine are each bound to a different named key, a launch and a `key-helper` run in each project folder shall take that project's own key. · failure: none — this holds today; the requirement pins the pick order so this change cannot disturb it
- REQ-13: While any key command runs, it shall print no key value, no key length and no fingerprint in any output, message, log or record, except the value `key-helper` hands to a stdout that is not a terminal, as today.
- REQ-14: The keys page of the user docs and `README.md` shall describe `key-set`, `key-use`, `key-which` and `key-list` with the fixed-refusal text and the moved-folder warning of this change.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-13): 벌거벗은 `moai key-use` 와 `moai key-status` 가 각자 그 명령의 고정 사용법 줄과 예시 한 줄을 stderr 에 출력하고, 입력한 어떤 글자도 출력에 없으며, exit 코드 2와 stdout 봉투는 지금과 같아요. 다른 종류의 오류와 다른 명령의 줄은 지금 문구 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_bare_key_command_prints_its_own_usage_line)'`
- AC-2 (REQ-3, REQ-4, REQ-13): 주 폴더를 옮긴 뒤 `key-which glm` 은 고정 경고(이 폴더의 이전 이름과 다른 클론라는 두 가능성, 다시 기록하는 명령)를 답하고, 출처 답과 exit 코드는 바뀌지 않으며 값·길이·지문은 어디에도 없어요. 항목이나 연결이 있거나 형제가 없으면 답이 예전 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_moved_project_folder_is_warned_in_key_which)'`
- AC-3 (REQ-5, REQ-6): 옮겨진 폴더에서 `glm --dry-run` 은 지금처럼 exit 0 으로 공용 키를 고르고, 노트에 같은 고정 경고를 실어요. 연결이나 프로젝트·이름 키를 고르거나 실행이 멈추면 노트가 없어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(the_launcher_notes_a_moved_project_folder)'`
- AC-4 (REQ-7, REQ-8): 연결이 있는 프로젝트에서 `key-status glm` 은 연결된 이름과 `moai key-which glm` 안내를 답에 더해요. 연결이 없거나 읽을 수 없거나 `--name`·`--shared` 범위인 답은 글자까지 예전과 같아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(key_status_points_to_key_which_for_a_bound_project)'`
- AC-5 (REQ-9, REQ-13): 환경 변수가 있을 때 `key-which glm` 은 변수를 치웠을 때 보관함이 고르는 출처와 연결 이름을 함께 답해요. 저장된 게 없거나 읽기가 거절하면 없음으로 답하고, 변수가 없는 건강한 답은 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(key_which_names_the_vault_pick_the_variable_bypasses)'`
- AC-6 (REQ-10, REQ-11, REQ-13): `key-list glm` 이 저장된 이름과 항목 상태, 각 이름에 연결된 프로젝트 폴더를 나열하고, 읽을 수 없는 기록은 `unread_records` 로 알려요. 링크나 열린 권한, glm 이 아닌 provider 는 거절하거나 그 조각을 알려요. 어떤 답에도 값·길이·지문이 없어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(key_list_names_the_stored_keys_and_their_projects)'`
- AC-7 (REQ-12): 임시 HOME 의 두 저장소 A·B 에 이름 있는 키 `a`·`b` 를 각각 연결하면, 각 폴더의 `glm --dry-run` 이 `vault:named:glm:a`·`vault:named:glm:b` 를 이름으로 답하고 각 폴더의 `key-helper glm` 이 그 프로젝트의 가짜 값을 내줘요. 이 시나리오는 지금도 동작해서 고치기 전과 후 모두 통과하는 보존 확인이에요(RED 가 아니에요). · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(two_projects_launch_with_their_own_named_keys)'`
- AC-8 (REQ-14): keys 페이지가 `key-set`, `key-use`, `key-which`, `key-list` 와 고정 거절 문구, 폴더 이동 경고를 설명하고 README 가 `key-use` 와 `key-which` 를 이름으로 언급해요. 안내 문서 검사 테스트가 자리 표시자 페이지에서 실패해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(the_keys_docs_describe_the_key_commands)'`
- AC-9 (REQ-2, REQ-8, REQ-12, REQ-13): 기존 동작이 보존돼요. `SPEC-20261201-key-vault-leaks` 의 고정 문구 숨김과 exit 코드, `SPEC-20261201-glm-key-modes` 의 고르는 순서와 거절, 기존 키 테스트와 도움말 골든이 기대값 변경 없이 통과해요. · verify: `cargo nextest run --offline --locked --test key_vault_cli --test launcher_key_vault --test launcher_glm_key_file --test glm_profile_cli --test key_helper_cli --test key_import_cli --test update_keys_cli --test key_names_cli --test help_layout`

## Scope

- write: `src/main.rs`
- write: `src/key_vault.rs`
- write: `src/ops/key_status.rs`
- write: `src/ops/key_which.rs`
- write: `src/ops/key_list.rs`
- write: `src/session.rs`
- write: `tests/key_names_cli.rs`
- write: `docs-site/src/content/docs/setup/keys-and-models.md`
- write: `README.md`
- write: `docs/design-review/appendix/operations/key_list.md`
- write: `.moai/specs/SPEC-20261202-key-cli-usability/spec.md`
- line-lease: `src/help.rs`
- line-lease: `tests/fixtures/help/*.txt`
- read-only: `src/identity.rs`
- read-only: `src/glm_settings.rs`
- read-only: `src/ops/mod.rs`
- read-only: `build.rs`
- read-only: `src/ui.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. RED: `tests/key_names_cli.rs` 에 동작 테스트 일곱 개와 문서 검사 하나, 보존 확인 하나를 먼저 써서 지금 바이너리에서 여섯 동작과 문서 검사가 실패하고 보존 확인은 통과하는 것을 기록해요. 어떤 소스 변경보다 RED 커밋을 먼저 해요(뮤턴트를 돌릴 때 되돌리기가 커밋되지 않은 편집을 지워요).
2. REQ-1: `src/main.rs` 의 사용법 오류 한 곳에서, 키 명령의 Required 누락 거절에 그 명령의 고정 사용법 줄과 예시 한 줄을 stderr 와 stdout 봉투에 출력해요. exit 코드와 다른 종류는 그대로예요.
3. REQ-3: `src/key_vault.rs` 에 읽기 전용 형제 검사를 두고, 조건이 맞을 때 고정 경고 문장을 돌려줘요. 읽기 결과 자체는 그대로예요.
4. REQ-3, REQ-5: `src/ops/key_which.rs` 가 경고를 답에 실고, `src/session.rs` 의 glm 런처가 자기 보관함 읽기가 공용으로 넘어갔을 때 노트에 실어요.
5. REQ-7: `src/key_vault.rs` 에 연결 이름 읽기 감싸개를 두고 `src/ops/key_status.rs` 가 연결이 읽힐 때 이름과 안내를 더해요.
6. REQ-9: `src/ops/key_which.rs` 가 출처가 환경 변수일 때 변수를 치운 보관함 읽기를 한 번 더 해서 건너뛴 선택을 답에 실어요.
7. REQ-10: `src/key_vault.rs` 에 이름 목록 읽기를 두고, 새 `src/ops/key_list.rs` 와 명령 조각 문서, `src/help.rs` 세 줄(줄 리스), 도움말 골든 8개(줄 리스, 재생성)로 `key-list` 를 더해요.
8. REQ-14: keys 페이지를 `SPEC-20261201-glm-key-modes` 의 Docs 두 문단을 옮겨 쓰고, README 한 줄을 키워요.
9. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 기존 키 테스트 전체와 `help_layout`, 새 가드 테스트마다 뮤턴트 한 번.

## Risks

- 같은 프로젝트의 클론 두 개가 한 컴퓨터에 있으면 경고가 거짓 양성이 될 수 있어요. 경고 문장이 두 가능성(이전 이름, 다른 클론)을 함께 말해서 잘못된 안내가 되지 않게 해요. 프로필에 프로젝트 이름이 없는 저장소는 이름 변경 시 이름 부분도 바뀌어 경고가 나지 않아요. 지금처럼 조용한 것은 그대로예요.
- 사용법 줄을 명령별로 더하면 `SPEC-20261201-key-vault-leaks` 의 고정 문구 검사(`tests/key_helper_cli.rs`, `tests/usage_line_cli.rs`)와 exit 코드를 해치지 않아야 해요. 그 검사들은 모르는 인자 종류를 고정해요; 이 변경이 만지는 건 Required 누락 종류예요.
- `key-list` 를 더하면 도움말 골든 8개가 바뀌고 명령 조각 문서가 필요해요(강제 검사 `operations_doc_matches_code`). 재생성과 조각 파일을 빼먹으면 READY 검사가 막혀요.
- 새 문자열(사용법 줄, 경고 문장, 도움말, `key-list` 답)은 인용 검사(`cli_text_citations`)를 통과해야 해요: 카드 번호, 이슈 번호, 결정 인용, 개발 스크립트 이름이 없어요.
- `tests/key_names_cli.rs` 와 `README.md`·`docs-site/` 는 각각 다른 카드가 예약 중이에요. 나중에 랜딩하는 쪽이 머지해요.
- AC-7 의 두 프로젝트 시나리오는 지금도 동작해요. 이 카드 기준 1 의 "각 테스트가 고치기 전에 실패" 문구는 새 동작 테스트에만 해당되고, 이 테스트는 보존 확인으로 기록돼요(D-7).
- Windows 의 링크와 junction 동작은 확인하지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 명령별 사용법 줄은 이번에는 `key-use` 와 `key-status` 둘만 더해요. | 카드가 이름을 둘로 정했어요. 명령 하나 더하는 건 표 한 줄이에요. | 개정 |
| D-2 | 새 사용법 줄은 stderr 와 stdout 봉투 메시지에 같이 실어요. | 지금 둘은 하나의 답이고, 키 명령의 봉투 메시지를 고정한 프로토콜 골든은 없어요. | 개정 |
| D-3 | Required 누락이 아닌 종류(모르는 인자, 잘못된 값 등)는 지금 고정 문구 그대로예요. | `SPEC-20261201-key-vault-leaks` REQ-1 의 고정 문구 원칙과 그 검사들이 그 종류를 고정해요. | 개정 |
| D-4 | `key-list` 의 답은 이름과 항목 상태, 연결된 폴더, 읽을 수 없는 기록 목록이에요. 고아 연결은 따로 나열하지 않아요. | `key-which` 와 `key-remove --name` 이 이미 고아를 보여 주고, "빠뜨리지 않고 알린다"는 요구를 이 구성이 만족해요. | 개정 |
| D-5 | 폴더 이동 경고는 형제 폴더 이름을 인용하지 않는 고정 문장 한 개예요. | 사용법 오류 고정 문구와 같은 원칙이고, 문장이 두 가능성을 함께 말해요. | 개정 |
| D-6 | 환경 변수가 있을 때는 런처가 경고 노트를 더하지 않아요. | 그 실행은 보관함을 읽지 않았고, 그 경우는 `key-which` 의 REQ-9 가 대신해요. | 개정 |
| D-7 | 두 프로젝트 두 이름 테스트는 고치기 전과 후 모두 통과하는 보존 확인으로 기록해요. | 리더 조사(2026-12-02)가 두 시나리오가 이미 동작함을 잰 head 에서 확인했어요. | 개정 |
| D-8 | 명령 이름은 `key-list` 예요. | `SPEC-20261201-glm-key-modes` D-9 의 Undo 칸이 이 되돌리기 경로를 `key-list` 로 미리 적어 두었어요. | 이름 바꾸는 개정 |
| D-9 | `src/help.rs` 와 도움말 골든 8개는 카드 범위가 아니라 줄 리스로 써요. | 프로필 `shared_files` 규칙. | 규칙이라 되돌림 없음 |

## Interview

- Q1: 저장해 둔 키 이름과, 각 이름이 연결된 프로젝트를 보여 주는 명령을 만들까요? 키 값은 절대 보여 주지 않아요. 예전 설계에서는 만들지 않는다고 정했기 때문에, 만들면 그 결정을 바꾸는 것이에요. → A: 만들기(추천안). 2026-12-02 리더 세션의 선택 질문. `SPEC-20261201-glm-key-modes` 의 Non-goal 과 D-9 를 뒤집어요.
- Q2: 이 설계서(개정 1)를 승인할까요? → A: 승인(추천안). 2026-12-02 리더 세션의 선택 질문. 같은 답에서 리더가 기준 해석을 기록했어요: 카드 기준 1 의 "각 테스트가 고치기 전에 실패" 는 새 동작 테스트에 해당하고, 두 프로젝트 두 키 테스트는 고치기 전과 후 모두 통과하는 보존 확인이에요(D-7 과 같음). 그 테스트가 고치기 전에 실패하면 동작 결함이라 READY 에 적고 리더에게 알려요.

## Result

구현 head 는 브랜치 `spec/key-cli-usability-20261202` 의 `9db30461379cb408131d56c5e263ccd1f43b7531` 이에요. 커밋 여덟 개는 순서대로 승인된 SPEC, RED 테스트, 동작별 커밋 여섯 개(사용법 줄, 폴더 이동·이름 변경 경고, key-status 안내, 환경 변수가 건너뛰는 보관함 선택, key-list, keys 문서)예요.

RED 는 소스 변경보다 먼저 커밋했고(`e5e008609a2dfe2f108d5f6cee1be1d21ba6c386`), 고치지 않은 베이스 바이너리 `8e76d66db5039030687c6bccf168c2879dabdb93` 에서 슬롯마다 테스트 하나씩 돌렸어요. EXPECTED_RED 일곱 개(a_bare_key_command_prints_its_own_usage_line, a_moved_project_folder_is_warned_in_key_which, the_launcher_notes_a_moved_project_folder, key_status_points_to_key_which_for_a_bound_project, key_which_names_the_vault_pick_the_variable_bypasses, key_list_names_the_stored_keys_and_their_projects, the_keys_docs_describe_the_key_commands)는 각각 새 동작 검사에서만 실패했고, 같은 실행에서 지금 동작의 고정들은 그대로 통과했어요. 보존 확인 two_projects_launch_with_their_own_named_keys 는 고치기 전 바이너리에서도 통과했어요(exit 0). 이건 AC-7 과 리더가 기록한 기준 해석이 예상한 대로예요. 이 테스트가 고치기 전에 실패했으면 동작 결함이라 READY 에 적고 리더에게 알렸을 거예요; 실패하지 않았어요.

검증 기록이에요. AC-1..AC-9 의 `verify:` 명령을 전부 head `9db3046137` 에서 적힌 그대로, 각각 `moai heavy-slot-acquire --name agent-lazarus --` 안에서 돌렸어요. AC-1..AC-8 은 각각 exit 0, `1 test run: 1 passed` 이고 AC-9 의 전수 실행은 exit 0, `88 tests run: 88 passed, 3 skipped` 이에요. 건너뛴 3건은 설치된 claude 바이너리를 실행하는 기존 `#[ignore]` 테스트로, 이 대상들의 이전 실행에서도 매번 건너뛰었어요.

새 가드 테스트 일곱 개의 뮤턴트예요.

- guard-mutant: a_moved_project_folder_is_warned_in_key_which | the different-hex sibling condition of moved_folder_warning flipped (rest == hex to rest != hex) | exit 100
- guard-mutant: the_launcher_notes_a_moved_project_folder | the shared-source condition of the launcher's moved-warning push flipped (== to !=) | exit 100
- guard-mutant: key_list_names_the_stored_keys_and_their_projects | the unread_records.extend of list_names removed | exit 100
- guard-mutant: key_which_names_the_vault_pick_the_variable_bypasses | the without_variable field insert of key-which removed | exit 100
- guard-mutant: key_status_points_to_key_which_for_a_bound_project | the name and next field inserts of key-status removed | exit 100
- guard-mutant: a_bare_key_command_prints_its_own_usage_line | the key.use arm of key_usage_message renamed so no arm matches | exit 100
- guard-mutant: the_keys_docs_describe_the_key_commands | the key-list mention of the keys page mutated | exit 100

뮤턴트는 매번 실행 뒤 `git checkout --` 로 되돌렸고, key-list 뮤턴트의 첫 형태는 컴파일되지 않아(E0282) 기록한 실행 전에 컴파일되는 뮤턴트로 다시 만들었어요.

`cargo fmt --all -- --check` 과 `cargo clippy --offline --locked --all-targets -- -D warnings` 은 head 에서 exit 0 이에요. `moai trailer-check` 도 범위 전체에서 exit 0 이에요(커밋 여덟 개, 지적 없음).

위험 경로는 키 테스트가 temp HOME 픽스처에 가짜 FAKE 값을 넣고 실제 바이너리를 통해서만 실행했어요. 실제 HOME 과 실제 보관함은 만지지 않았고, 어느 출력에도 키 값·길이·지문이 없었어요.

설계와 다른 점과 남은 것이에요.

- 폴더 이동 경고는 프로필이 프로젝트 이름을 정해 둘 때만 나와요. 프로필에 프로젝트 이름이 없는 저장소는 이름을 바꾸면 이름 부분도 같이 바뀌어 조용히 지나가요(Risks 절에 적었어요).
- key-list 의 보관함이 없을 때의 빈 목록 분기에는 전용 테스트가 없어요. 분기는 코드에 있고, 그 가드는 앞선 테스트들이 다루는 named-read 검사들이에요.
- 연결 기록을 읽을 수 없을 때 key-status 는 이 변경 전과 같은 답을 해요. 그 자리의 거절은 의도적으로 뺐고 `src/ops/key_status.rs` 의 `@cc:careful` 주석이 이유를 적어 두었어요.
- 돌리지 않음: Windows·Linux, 전체 `cargo test`, 보관함이 아예 없을 때의 런처 노트.

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met
- AC-5: met
- AC-6: met
- AC-7: met
- AC-8: met
- AC-9: met
