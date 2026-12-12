---
id: SPEC-20261201-key-vault-leaks
title: "키 명령의 인자 노출과 연결된 홈 상태 폴더 따라가기 막기"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-02
  basis: "리더 세션의 선택 질문(2026-12-02)에서 사용자가 인자 숨김 범위는 \"키 명령 줄 전체 (추천)\", 링크 거절 범위는 \"보관함을 읽는 모든 경로 (추천)\" 를 고른 뒤, 개정 1을 \"이 digest로 승인 (추천)\" 으로 승인했어요. 리더가 장부 결정 노트 12072 에 질문과 답을 그대로 적었고 레인은 그 노트를 옮겨 적어요."
  digest: "sha256:d768c5c61db742e0100b3ca9c78bc7ed4f67c0d4f3e26e28b81db0cbef8a91e6"
---

# 키 명령의 인자 노출과 연결된 홈 상태 폴더 따라가기 막기

## Intent

키를 다루는 사람이 값을 명령 인자로 잘못 붙여 넣어도 화면과 스크롤백에 다시 남지 않아야 해요. 그리고 HOME 의 상태 폴더가 링크일 때는 보관함을 읽는 모든 경로가 같은 방식으로 거절해야 해요. 공용 범위의 링크 검사는 `SPEC-20261124-identity-home-arg` 가 후속 항목으로 남긴 부분이에요.

2026-12-01에 head `06a942653b`(이름 키 작업을 담은 head)의 바이너리를 temp HOME 과 가짜 값으로 잰 현재 동작이에요. 통합 tip `729693d93d` 의 바이너리는 이번에 다시 돌리지 않았어요.

- 비밀 모양 샘플이 stderr 에 그대로 보인 명령 줄은 7개예요: `key-helper glm <값>`, `key-helper glm --<값>`, `key-helper glm <값> --hook`, `--color=<값> key-helper glm`, `help key-helper <값>`, `key-set glm <값> --hook`, 그리고 명령 자리에 값을 둔 `moai <값>`.
- `key-set`, `key-status`, `key-remove`, `key-use`, `key-which`, `key-import-plan`, `key-import-apply` 에 남는 인자를 준 경우는 고정 문구만 보였어요. provider 자리와 이름 자리에 값을 준 경우도 값을 보여 주지 않았어요.
- 상태 폴더가 링크인 HOME 에서 `key-status glm --shared` 는 링크를 따라가 `present` 라고 답해요(exit 0). `key-remove glm --shared` 미리보기도 링크 너머를 보고 답해요(exit 0). `key-import-plan glm --shared` 는 링크 너머의 보관 항목을 풀어 보고, 보관 항목이 없으면 링크 너머의 옛 키 파일을 읽어 가져오기를 제안해요(exit 0).
- 같은 HOME 에서 프로젝트 범위 조회, `key-helper`, `key-set`, `key-use`, `key-import-apply`, `key-remove --yes` 는 거절하고, `key-status --name` 은 `unsafe` 라고 답해요.
- `moai update` 의 keys 계획도 같은 읽기를 써요(코드로 읽음, 실행해 재지 않음).

## Docs

키 명령을 잘못 입력해도 입력한 값을 다시 보여 주지 않아요. 예를 들어 `moai key-helper glm <붙여 넣은 값>` 은 고정 문구만 보여 주고 끝나요. HOME 의 MoAI 상태 폴더가 링크이면 `key-status --shared`, `key-remove --shared`, `key-import-plan --shared` 도 다른 키 명령처럼 거절하고 링크 너머를 읽지 않아요. 상태 폴더가 진짜 폴더이면 지금과 똑같이 동작해요. 이미 화면에 보인 키는 폐기하고 새로 발급받으세요.

## Non-goals

- 런처 `cc`, `glm` 에 넘긴 프롬프트와 인자는 바꾸지 않아요.
- 키 명령 단어가 없는 명령 줄의 사용법 오류는 바꾸지 않아요. 알 수 없는 첫 단어를 보여 주는 지금 동작도 그대로예요.
- 상태 폴더의 쓰기 권한 규칙을 이름 키 밖의 읽기에 넓히지 않아요.
- 쓰기 경로의 HOME 검사, 프로젝트 확인(`identity`) 의 거절 규칙, 보관 항목의 형식과 암호화는 바꾸지 않아요.
- 이미 터미널, 스크롤백, 셸 기록에 남은 값은 지우지 않아요.
- 도움말에 남은 예전 상태 폴더 경로 문구는 별도 작업이 맡아요.

## Requirements

- REQ-1: When a command line that holds a key command word is refused as a usage error, the `moai` binary shall print fixed text that quotes no argument typed on that line. · failure: none — the refusal itself is the safe answer
- REQ-2: The `moai` binary shall keep the exit code that each refused key command line has today.
- REQ-3: When `key-helper` is refused as a usage error, the command shall write nothing to stdout. · failure: none — Claude Code reads stdout as the key
- REQ-4: IF the state folder under HOME is a link, THEN each vault entry read shall refuse with `key_file_unsafe` and read no file behind the link.
- REQ-5: IF the state folder under HOME is a link, THEN `key-remove` shall refuse its preview without reporting what is behind the link.
- REQ-6: IF the state folder under HOME is a link, THEN `key-import-plan` shall refuse and read no old key file behind the link.
- REQ-7: While the state folder under HOME is a real folder or absent, the key commands shall answer as before this change.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 비밀 모양 샘플을 남는 인자, 플래그 모양, `--hook` 을 붙인 줄, `help` 뒤, 잘못된 `--color` 값으로 준 키 명령 줄에서 stdout 과 stderr 에 샘플이 없어요. exit 코드는 지금과 같고(`--hook` 줄은 1, 나머지는 2), `key-helper` 의 stdout 은 비어 있어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_helper_cli -E 'test(a_refused_key_command_line_quotes_no_argument)'`
- AC-2 (REQ-4, REQ-5, REQ-6): 상태 폴더가 링크인 temp HOME 에서 `key-status glm --shared` 는 `unsafe` 와 이유를 답하고, `key-remove glm --shared` 미리보기와 `key-import-plan glm --shared` 는 거절해요. keys 계획은 보관 항목을 `unsafe` 로 답해요. 어느 답에도 링크 너머의 키 파일 사실이 없고 링크 너머의 바이트는 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test key_vault_cli -E 'test(shared_reads_refuse_a_linked_home_state_root)'`
- AC-3 (REQ-7): 기존 키 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test key_vault_cli --test key_names_cli --test launcher_key_vault --test launcher_glm_key_file --test glm_profile_cli --test key_helper_cli --test key_import_cli --test update_keys_cli`

## Scope

- write: `src/main.rs`
- write: `src/key_vault.rs`
- write: `tests/key_helper_cli.rs`
- write: `tests/key_vault_cli.rs`
- write: `docs/guide/_inbox/SPEC-20261201-key-vault-leaks.md`
- write: `.moai/specs/SPEC-20261201-key-vault-leaks/spec.md`
- read-only: `src/identity.rs`
- read-only: `src/home_write.rs`
- read-only: `src/update_keys.rs`
- read-only: `src/session.rs`
- read-only: `src/model_effort_questions.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. 이름 키 작업이 통합 브랜치에 랜딩한 뒤 그 tip 을 머지하고 시작해요. 두 작업이 `src/key_vault.rs` 를 같이 만져요.
2. RED: AC-1, AC-2 의 테스트를 먼저 써서 지금 바이너리에서 실패하는 것을 기록해요.
3. GREEN: 사용법 오류 처리 한 곳에서 키 명령 줄을 가려 고정 문구만 쓰게 하고, `key_vault` 의 읽기, 미리보기, 가져오기 계획 앞에 링크 검사 하나를 둬요.
4. 위험 경로: temp HOME 에서 실제 바이너리로 링크된 상태 폴더를 실행해요. 실제 HOME 과 실제 보관함은 열지 않고 가짜 값만 써요.
5. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 테스트의 뮤턴트.

## Risks

- 상태 폴더를 링크로 옮겨 둔 사람은 공용 키의 조회, 삭제 미리보기, 가져오기 계획이 거절돼요. 런처, `key-helper`, `key-set` 은 지금도 거절해서 그 HOME 에서는 보관함 키로 실행할 수 없어요.
- 남는 인자를 보여 주지 않으면 어느 글자가 틀렸는지 알기 어려워져요. 다른 키 명령은 지금도 같은 방식이에요.
- 키 명령 단어를 오타로 친 줄(`key-hepler`)은 키 명령 줄로 보지 않아요. 지금도 틀린 첫 단어만 보여 주고 뒤의 값은 보여 주지 않아요.
- Windows 의 링크와 junction 동작은 확인하지 않았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 인자를 숨기는 범위는 키 명령 단어가 있는 명령 줄이에요. | 초안 기본안(사용자 선택 대기). 측정한 노출 7개 중 6개를 덮고, 남는 하나(`moai <값>`)는 알 수 없는 명령 안내를 바꿔야 해서 뺐어요. | 개정 |
| D-2 | 링크 검사는 보관함 읽기 층에 두어 공용 범위의 모든 경로를 덮어요. | 초안 기본안(사용자 선택 대기). 측정에서 같은 노출이 `key-status` 밖의 두 명령에도 있었어요. | 개정 |
| D-3 | 공용 범위에서는 링크만 거절해요. | 요청은 링크 거절이에요. 이름 키 작업의 승인된 규칙은 그 작업이 더한 읽기에만 쓰기 권한 검사를 둬요. | 규칙을 넓히는 개정 |
| D-4 | `key-status` 는 `unsafe` 로 답하고, 삭제 미리보기와 가져오기 계획은 오류로 거절해요. | 이름 키의 `key-status --name` 과 `key-remove --name` 이 지금 답하는 모양이에요. | 개정 |
| D-5 | 범위를 정하는 함수의 공용 범위 처리는 바꾸지 않고 검사를 읽는 자리에 둬요. | `SPEC-20261124-identity-home-arg` 는 공용 범위의 링크 검사를 후속 항목으로 남겼고, 그 테스트는 범위를 정할 때 공용 범위가 HOME 을 읽지 않는다고 확인해요. | 개정 |

## Interview

- Q1: 명령에 잘못 붙은 인자가 오류 메시지에 그대로 보이는 것을 어디까지 숨길까요? → A: 키 명령 줄 전체(추천안). 2026-12-02 리더 세션의 선택 질문. D-1 의 "사용자 선택 대기" 는 이 답으로 끝났어요.
- Q2: HOME 의 상태 폴더가 링크일 때 거절하는 범위는요? → A: 보관함을 읽는 모든 경로(추천안). D-2 의 "사용자 선택 대기" 는 이 답으로 끝났어요.

## Result

구현 head 는 `41876420e7` 이에요. 통합 tip `4c66103cdd` 를 머지한 head `719f2fd2d7` 에서 시작했고 충돌은 없었어요. RED 는 `843eaf3858`(새 테스트 2개)과 `3d314a4645`(`hook latency` 줄 추가)에서 `moai tdd red` 로 기록했고, GREEN 뒤 `moai tdd green` 이 두 체크를 exit 0 으로 다시 돌렸어요. 아래 `verify:` 명령 3개는 `41876420e7` 에서 적힌 그대로 무거운 슬롯 안에서 돌렸고 모두 exit 0 이에요(1 passed, 1 passed, 69 passed 와 3 skipped). skipped 3개는 설치된 `claude` 를 실행하는 `#[ignore]` 테스트라서 돌리지 않았어요. 기존 키 테스트의 기댓값은 바꾸지 않았어요.

REQ-1 은 `moai hook latency` 의 자체 인자 파서에도 적용했어요. 키 명령 단어가 있는 줄에서는 이 도구의 실행 오류 이유도 같은 고정 문구가 돼요. REQ-4 의 `keys-revert` 비교 값 읽기는 단위 테스트 `entry_digest_refuses_a_linked_home_state_root` 가 잡아요.

위험 경로는 `41876420e7` 의 바이너리를 temp HOME 과 가짜 값으로 돌렸어요. 키 명령 단어가 있는 줄에서는 샘플이 보이지 않았고, 명령 자리에 값을 둔 `moai <값>` 은 Non-goals 대로 지금처럼 보여요. 링크된 상태 폴더에서는 `key-status --shared` 가 `unsafe` 를 답하고 `key-remove --shared` 와 `key-import-plan --shared` 가 `key_file_unsafe` 로 거절했으며, 링크 너머의 보관 항목은 남아 있었어요.

- guard-mutant: a_refused_key_command_line_quotes_no_argument | holds_key_command_word in src/main.rs always answers false | exit 100
- guard-mutant: shared_reads_refuse_a_linked_home_state_root | the link condition of the unnamed scopes in check_state_folder | exit 100
- guard-mutant: key_vault::tests::entry_digest_refuses_a_linked_home_state_root | the check_state_folder line in entry_digest | exit 100

확인하지 않은 것은 Windows 의 링크와 junction 동작, Linux, 전체 `cargo test` 예요.

- AC-1: met
- AC-2: met
- AC-3: met
