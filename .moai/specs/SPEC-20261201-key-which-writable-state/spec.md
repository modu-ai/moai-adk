---
id: SPEC-20261201-key-which-writable-state
title: "상태 폴더가 쓰기 열려 있어도 이름 키를 쓰지 않으면 지금처럼 실행되도록 문장을 맞춰요"
status: approved
revision: 1
created: 2026-12-01
parent: SPEC-20261201-glm-key-modes
approval:
  by: user
  at: 2026-12-02
  basis: "원장 노트 12186(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. '~/.moai 폴더를 다른 사용자도 쓸 수 있게 열어 둔 경우의 문장을 하나로 맞춰요. 동작은 바뀌지 않아요. 이름 붙인 키를 쓸 때는 지금처럼 거절하고, 키 이름을 연결하지 않았다면 moai glm과 key-which는 저장한 키로 그대로 동작해요. 기존 설계 문서는 고치지 않고, 새 문서에 두 문장이 다르면 이 문서가 앞선다고 적어요. 이 문서를 승인할까요?'에 '승인 (추천)'. 묶는 값은 개정 1, head 89cc29ad0f74c58d9ea0cf31a5b7fdb6669bf5eb, 아래 digest예요(레인 노트 12181). 레인은 그 선택을 직접 보지 않고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:aed7d519dd0e074a52344f881a004983187edf079ac9be6b37510f5d4b8d24c4"
---

# 상태 폴더가 쓰기 열려 있어도 이름 키를 쓰지 않으면 지금처럼 실행되도록 문장을 맞춰요

## Intent

`SPEC-20261201-glm-key-modes` 의 두 문장이 서로 어긋나요. REQ-13 은 HOME 의 상태 폴더를 그룹이나 다른 사용자가 쓸 수 있으면 "여기서 더한 명령"이 거절하고 항목을 읽지 않는다고 해요. REQ-9 와 REQ-10 은 연결이 없으면 런처가 전과 같이 동작하고 `key-which` 가 런처가 쓸 출처를 알려 준다고 해요. `key-which` 는 여기서 더한 명령이라서, 연결이 없는 폴더에서 어느 문장을 따라야 하는지 글만으로는 정할 수 없어요. 하나로 맞추는 작업이에요.

2026-12-02에 통합 tip `1b0f07d3bc` 의 바이너리를 temp HOME 과 가짜 값으로 잰 현재 동작이에요(macOS). 연결이 없고 상태 폴더가 0720 이거나 0702 일 때, 프로젝트 항목을 저장한 경우와 공용 항목을 저장한 경우 모두 같았어요.

- 런처(dry-run)는 exit 0 으로 그 항목을 써요.
- `key-helper` 는 exit 0 으로 그 항목의 값을 stdout 에 내줘요.
- `key-which` 는 그 항목을 출처로 답하고 `blocked` 가 없어요.
- `key-status glm --name` 은 이름 항목을 `unsafe` 로 답하고, `key-use` 는 exit 1 로 거절해요.

연결이 있으면 같은 상태 폴더에서 런처, `key-helper`, `key-which` 가 모두 멈춰요(`SPEC-20261201-glm-key-modes` AC-7 의 테스트가 이미 잡아요).

코드 위치는 `src/session.rs`(`key-which` 가 런처와 같은 읽기를 써요), `src/key_vault.rs` 의 상태 폴더 검사(이름 키가 아니면 링크만 거절해요)와 연결 읽기(기록 파일이 없으면 권한 검사를 하지 않아요)예요. 코드로 읽었어요.

## Docs

HOME 의 `~/.moai` 폴더를 이 컴퓨터의 다른 사용자도 쓸 수 있게 열어 두었어도, 프로젝트에 키 이름을 연결하지 않았다면 `moai glm` 은 지금처럼 프로젝트 항목이나 공용 항목의 키로 실행되고 `moai key-which glm` 도 그 출처를 알려 줘요. 이름을 붙인 키를 저장하거나, 연결하거나, 연결을 읽어 쓰는 동작은 폴더가 이렇게 열려 있으면 거절하고 항목을 읽지 않아요. `chmod go-w ~/.moai` 로 닫으면 모두 동작해요. 폴더가 링크이면 어느 쪽도 거절해요.

## Non-goals

- 동작을 바꾸지 않아요. 런처, `key-helper`, `key-which`, `key-status`, `key-use` 의 답은 이번 작업 전후가 같아요.
- 상태 폴더의 쓰기 권한 규칙을 이름 키 밖의 읽기에 넓히지 않아요(`SPEC-20261201-key-vault-leaks` 의 Non-goals 와 D-3 와 같은 방향이에요).
- 다른 사용자가 열린 상태 폴더를 이용해 키 값을 빼낼 수 있는지는 재지 않아요.
- `SPEC-20261201-glm-key-modes` 의 다른 요구와 확인 조건은 바꾸지 않아요.

## Requirements

- REQ-1: IF a command or a launcher read uses a named key or a binding record while the state folder under HOME is a link or is writable by group or other users, or while the vault folder or the folder of that record or named entry is a link or is not private, THEN it shall refuse and read no entry.
- REQ-2: While the project has no binding record, a state folder that is writable by group or other users shall not stop the launcher, `key-helper` or `key-which`, which answer with the entry of the project or the shared entry as before the named keys.

## Acceptance

- AC-1 (REQ-1, REQ-2): 상태 폴더가 0720 이거나 0702 인 temp HOME 에서, 연결이 없으면 프로젝트 항목을 저장한 경우와 공용 항목을 저장한 경우 모두 런처가 그 출처로 실행하고 `key-helper` 가 그 가짜 값을 내주고 `key-which` 가 그 출처를 `blocked` 없이 답해요. 같은 폴더에서 `key-status --name` 은 `unsafe`, `key-use` 는 거절이고, 연결이 있으면 런처와 `key-helper` 가 멈추고 `key-which` 가 `blocked` 를 답해요. 어느 경우에도 폴더의 권한은 그대로이고 가짜 값은 `key-helper` 의 stdout 밖에 없어요. 이 테스트는 지금 동작을 고정하므로 고치기 전에도 통과해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_writable_state_folder_stops_only_the_named_reads)'`
- AC-2 (REQ-1): `SPEC-20261201-glm-key-modes` 의 AC-7 테스트(링크이거나 쓰기가 열린 보관함이 이름 키 읽기를 멈추고, 읽기만 열린 상태 폴더는 멈추지 않아요)가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_linked_or_open_vault_stops_the_named_reads)'`
- AC-3 (REQ-2): 연결이 없는 설정의 기존 키 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test key_vault_cli --test launcher_key_vault --test launcher_glm_key_file --test glm_profile_cli --test key_helper_cli --test key_import_cli --test update_keys_cli`

## Scope

- write: `tests/key_names_cli.rs`
- write: `.moai/specs/SPEC-20261201-key-which-writable-state/spec.md`
- read-only: `src/key_vault.rs`
- read-only: `src/session.rs`
- read-only: `.moai/specs/SPEC-20261201-glm-key-modes/spec.md`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. 지금 바이너리의 동작을 고정하는 테스트 `a_writable_state_folder_stops_only_the_named_reads` 를 `tests/key_names_cli.rs` 에 더해요. 코드는 바꾸지 않아요.
2. 이 SPEC 이 승인되면 `SPEC-20261201-glm-key-modes` 의 REQ-13 과 D-10 을 읽는 방법이 이 SPEC 의 REQ-1 과 REQ-2 예요. 그 SPEC 의 본문을 고치는 일은 이 SPEC 의 범위 밖이에요(Decisions D-4).
3. 위험 경로: temp HOME 에서 실제 바이너리로 쓰기가 열린 상태 폴더를 실행해요. 실제 HOME 과 실제 보관함은 열지 않고 가짜 값만 써요.
4. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 테스트의 뮤턴트 한 줄(연결을 읽는 쪽의 상태 폴더 검사를 지우면 테스트가 실패하는 것을 보여요).

## Risks

- 상태 폴더가 그룹이나 다른 사용자에게 쓰기 열려 있고 연결이 없으면, 저장한 키가 지금처럼 그대로 쓰여요. 이 SPEC 은 그 동작을 바꾸지 않고 문장만 맞춰요. 다른 사용자가 열린 폴더로 보관함을 바꿔치기할 수 있는지는 재지 않았어요.
- 연결이 있는 프로젝트와 연결이 없는 프로젝트가 같은 HOME 에서 다르게 동작해요. 쓰기가 열린 폴더에서 `key-which` 가 `blocked` 를 알리는지로 구별돼요.
- Windows 에는 권한 검사가 없어요(지금과 같아요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 연결이 없으면 쓰기가 열린 상태 폴더에서도 런처, `key-helper`, `key-which` 가 지금처럼 동작해요. | 사용자 답(Q1). 이름 키 작업은 연결이 없으면 전과 같이 동작하기로 했어요(`SPEC-20261201-glm-key-modes` REQ-9, D-4). | 개정 |
| D-2 | 쓰기 권한 검사는 이름 키와 연결 기록을 쓸 때만 해요. | 사용자 답(Q1). `SPEC-20261201-key-vault-leaks` 의 D-3 과 Non-goals 와 같은 방향이에요. | 규칙을 넓히는 개정 |
| D-3 | `key-which` 만 거절하는 안과 알림만 더하는 안은 두지 않아요. | 사용자 답(Q1). 실행은 되는데 `key-which` 는 멈춘다고 답하면 REQ-10 과 다시 어긋나요. | 개정 |
| D-4 | `SPEC-20261201-glm-key-modes` 를 고치지 않고 이 SPEC 이 REQ-13 을 읽는 방법을 적어요. | 그 SPEC 은 사용자가 승인한 digest 로 랜딩했어요. 본문을 바꾸면 승인이 떨어지고 같은 결정이 두 곳에 나뉘어요. 두 SPEC 이 다르면 이 SPEC 이 앞서요. | 그 SPEC 의 개정과 승인 |

## Interview

- Q1: HOME 의 MoAI 상태 폴더를 이 컴퓨터의 다른 사용자도 쓸 수 있게 열어 두었고 프로젝트에 키 이름을 연결하지 않았다면, 저장한 키로 지금처럼 실행해도 될까요? 설계 문서의 문장끼리 이 부분이 달라서 하나로 맞춰야 해요. → A: 지금처럼 쓰고 문장만 맞추기(추천안). 2026-12-02 리더 세션의 선택 질문이고 리더가 카드의 결정 노트 12155 에 질문과 답을 그대로 적었어요. 이 SPEC 의 개정은 아직 승인되지 않았어요.

## Result

- AC-1: met — `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_writable_state_folder_stops_only_the_named_reads)'` 통과. 적힌 그대로 heavy-slot(--max 2)에서 돌렸어요.
- AC-2: met — `cargo nextest run --offline --locked --test key_names_cli -E 'test(a_linked_or_open_vault_stops_the_named_reads)'` 통과.
- AC-3: met — `cargo nextest run --offline --locked --test key_vault_cli --test launcher_key_vault --test launcher_glm_key_file --test glm_profile_cli --test key_helper_cli --test key_import_cli --test update_keys_cli` 통과(62 passed, 3 skipped — 설치된 `claude`를 실행하는 `#[ignore]`).

확인은 2026-12-02, base `1b0f07d3bc0ef6caf546f774462cdd30da5a4370` 위의 head `89cc29ad0f74c58d9ea0cf31a5b7fdb6669bf5eb` 트리에서 macOS로 돌렸어요(jade). 코드는 이 SPEC에서 바뀌지 않았어요(테스트가 지금 동작을 고정해요). 가드 뮤턴트는 새 테스트 기준으로 두 번 심어 잰 값이고 둘 다 exit 100이에요(커밋 전 심어 `git checkout -- src/key_vault.rs`로 되돌림):

- guard-mutant: a_writable_state_folder_stops_only_the_named_reads | `src/key_vault.rs:754` `check_state_folder(home, matches!(scope, Scope::Named(_)))` 를 `check_state_folder(home, true)` 로(연결 없는 읽기도 멈춰요) | exit 100
- guard-mutant: a_writable_state_folder_stops_only_the_named_reads | 같은 줄을 `check_state_folder(home, false)` 로(이름 읽기가 안 멈춰요) | exit 100

첫 시도는 `src/key_vault.rs:799`의 `check_named_folders` 줄(연결 기록을 읽을 때의 폴더 검사)을 지웠고 exit 0이었어요. 연결이 있는 경우는 이어서 읽는 이름 항목 읽기(:754)가 같은 거절을 해서 그 줄은 테스트로 가려낼 수 없어요(중복 검사). `src/key_vault.rs`는 이 SPEC의 쓰기 범위 밖이라 임시 측정으로만 바꾸고 되돌렸어요.

돌리지 않은 것: Windows·Linux 실행, 다른 사용자가 열린 상태 폴더로 키 값을 빼낼 수 있는지의 재기(Risks와 Non-goals에 적혀요).
