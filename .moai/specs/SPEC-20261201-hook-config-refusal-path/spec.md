---
id: SPEC-20261201-hook-config-refusal-path
title: "훅 거절 문구가 로더가 읽는 설정 파일을 가리키게 해요"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11848(리더 기록): 사용자가 리더 세션의 질문 도구에서 Q1·Q2·Q3 에 모두 (가)를 고르고, '… SPEC-20261201-hook-config-refusal-path 개정 1(digest sha256:5a9a2b04…4979)을 승인할까요?' 질문에 '이 digest로 승인 (추천)'을 골랐어요. 승인 대상 head 는 f30a4a7c9193c7469d1cf8f500b6c9f83522bb7a 이에요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:5a9a2b0451c3bb18d1713348a691dc7bd6ea783a1e38fce1d50f392853f74979"
---

# 훅 거절 문구가 로더가 읽는 설정 파일을 가리키게 해요

## Intent

훅이 호출을 거절할 때 "이 파일에 설정을 더하면 허용돼요" 라고 알려 주는데, 그 파일을 훅이 읽지 않아요. 문구를 따라 고친 사용자는 아무 변화도 보지 못해요.

2026-12-01 에 읽은 코드(NeXT `63426a25de`):

- `src/hook_guards.rs` 의 거절 문구 네 개(프로젝트 밖 쓰기, 공유 주 체크아웃, 보호 브랜치 커밋, 테스트 커밋 신원)는 `~/.moai-cli/hook-config.toml` 을 가리켜요.
- 로더 `hook_config::load_in` 은 HOME 상태 폴더 `~/.moai` 만 읽어요(SPEC-20261123-home-state-retire REQ-16, 조각 2b). 그 폴더의 `hook-config.toml` 이 어떤 형태로든 있으면 그것을 읽고, 없으면 옛 이름 `config` 를 읽어요. `config` 가 폴더면(`config/launcher.yaml`) 설정이 없는 것으로 봐요.
- 새 이름 파일이 있으면 옛 이름 파일은 읽지 않아요. 그래서 옛 이름 파일만 있는 HOME 에서 문구를 따라 `allow` 만 적은 새 파일을 만들면, 옛 파일에 켜 둔 다른 규칙이 꺼져요.
- 옛 문구를 글자 그대로 고정한 테스트는 `src/hook_guards.rs` 의 `the_denials_name_the_hook_config_file`, `tests/commit_identity_guard_2878.rs`, `tests/hook_dispatch_cli.rs` 셋이에요.

## Docs

- 거절 문구가 `~/.moai/hook-config.toml` 을 가리켜요. 그 파일만 아직 없고 옛 `~/.moai/config` 파일만 있으면 그 파일에 설정을 적으라고 함께 알려 줘요.
- 예: 프로젝트 밖 쓰기가 거절되면 `~/.moai/hook-config.toml` 의 `[hooks.outside_project_writes]` `allow` 에 폴더를 더해요.
- 속하는 개념: 훅 설정.

## Non-goals

- 거절하거나 허용하는 호출의 범위 변경.
- 로더가 읽는 파일과 그 순서 변경, 옛 폴더 `~/.moai-cli` 의 설정을 옮기거나 알려 주는 것.
- `config/launcher.yaml` 안내(`src/main.rs`, `src/session.rs`, 문서)의 옛 폴더 이름.
- `src/hook_engine.rs` 의 주석과 `docs/rust-product-path.md` 의 옛 경로 문장(D-3).

## Requirements

- REQ-1: When the tool-preflight hook refuses a call under an opt-in rule (outside-project write, shared primary checkout, protected-branch commit or commit identity), the refusal shall name `hook-config.toml` of the HOME state folder `.moai` as the hook config file · failure: none — 호출은 그대로 거절돼요.
- REQ-2: When the tool-preflight hook refuses a call under one of those rules, the refusal shall say that the older file `config` of that folder takes the setting while only that file exists · failure: none — 호출은 그대로 거절돼요.
- REQ-3: The refusal sentences of those rules shall name no path under the earlier HOME state folder `.moai-cli`.
- REQ-4: The tool-preflight hook shall refuse and allow the same calls as before this change.

## Acceptance

- AC-1 (REQ-1): 네 거절 문구가 가리키는 첫 경로를 임시 HOME 에 만들어 세 규칙을 켜면 로더가 그 설정을 읽고, 그 경로가 `home_root::path(home).join(hook_config::HOOK_CONFIG_FILE)` 와 같아요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_refusal_config_path -E 'test(each_refusal_names_the_file_the_loader_reads)'`
- AC-2 (REQ-2): 네 문구의 둘째 경로에만 설정을 적으면 로더가 읽고, 새 이름 파일을 더하면 새 파일이 이겨요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_refusal_config_path -E 'test(each_refusal_names_the_older_file_read_when_it_is_alone)'`
- AC-3 (REQ-3): 네 문구 어디에도 `moai_cli::HOME_STATE_DIR` 이 없어요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_refusal_config_path -E 'test(no_refusal_names_the_earlier_home_folder)'`
- AC-4 (REQ-1, REQ-3): 디스패치의 프로젝트 밖 쓰기 거절이 새 경로를 말해요. 단언을 고친 뒤 코드를 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_dispatch_cli -E 'test(outside_project_writes_follow_the_config)'`
- AC-5 (REQ-1, REQ-3): 테스트 커밋 신원 거절이 새 경로를 말해요. 단언을 고친 뒤 코드를 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test commit_identity_guard_2878 -E 'test(a_test_identity_in_the_repository_config_refuses_every_committing_verb)'`
- AC-6 (REQ-1, REQ-3): 소스의 단위 테스트가 새 경로를 요구해요. 문구와 같은 커밋에서 고쳐요 · verify: `cargo nextest run --locked --offline --lib -E 'test(the_denials_name_the_hook_config_file)'`
- AC-7 (REQ-4): 네 규칙의 거절·허용 테스트가 고치기 전과 뒤에 모두 통과해요 · verify: `cargo nextest run --locked --offline --lib -E 'test(writes_outside_the_project_are_refused_when_turned_on) | test(a_shared_primary_checkout_is_not_moved_when_turned_on) | test(merges_and_branch_changes_are_refused_in_a_shared_primary_checkout) | test(commits_on_a_protected_branch_are_refused_in_the_primary_checkout)'`

## Scope

- write: `.moai/specs/SPEC-20261201-hook-config-refusal-path/`, `src/hook_guards.rs`, `tests/hook_refusal_config_path.rs`, `tests/commit_identity_guard_2878.rs`, `tests/hook_dispatch_cli.rs`
- read-only: `src/hook_config.rs`, `src/home_root.rs`

## Plan

1. 승인 뒤에 새 테스트와 옛 단언을 고치고 실패를 기록해요(AC-1~AC-5). 테스트는 폴더 이름을 글자로 적지 않고 `home_root::MOAI_DIR`, `HOME_STATE_DIR`, `hook_config::HOOK_CONFIG_FILE` 로 만들어요(`state_folder_literal_scan`).
2. `src/hook_guards.rs` 를 고치는 다른 두 작업이 랜딩된 것을 원장에서 확인하고 tip 을 머지해 범위를 넓혀요.
3. 네 문구와 단위 테스트를 한 커밋에서 고쳐요. 상수와 함수 모양은 그대로 둬요. `grep -n -e hook-config -e moai-cli src/hook_guards.rs` 로 새로 생긴 문구가 없는지 보고, 있으면 SPEC 에 더해 다시 승인을 받아요.
4. AC 의 verify 명령, 새 테스트마다 뮤턴트 한 번, 카드 체크를 돌려요.

## Risks

- 새 테스트는 네 문구만 확인해요. 다섯 번째 문구가 생기면 잡지 못해서 Plan 3 의 grep 으로 확인해요.
- `~/.moai/config` 는 보통 폴더라서(`config/launcher.yaml`), 옛 파일 안내 절은 대부분의 사용자에게 해당하지 않아요. 문구가 "그 파일만 있을 때" 라고 한정해요.
- `src/hook_guards.rs` 를 고치는 작업이 먼저 랜딩돼야 해서 줄 번호와 문구 수가 달라질 수 있어요.
- 실제 host 세션과 Windows·Linux 실행은 하지 않아요.

## Interview

- Q1: 문구에 설정 파일 경로를 어떤 모양으로 적을까요? → A: (가) `~/.moai/hook-config.toml` (원장 노트 11848, 리더 세션의 질문 도구에서 사용자가 답함, D-1).
- Q2: 옛 이름 파일 `~/.moai/config` 만 있는 컴퓨터의 문구를 어떻게 할까요? → A: (가) 그 경우 한 줄 더하기 (원장 노트 11848, D-2).
- Q3: 같은 옛 경로를 적은 다른 글(코드 주석 4곳, 문서 한 문장)은 어떻게 할까요? → A: (가) 거절 문구와 테스트만 (원장 노트 11848, D-3).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | (제안) 고정 문자열 `~/.moai/hook-config.toml` 을 써요. 다른 선택: 실제 절대 경로를 만들어 넣어요 | 가드 함수에는 HOME 이 없고, 절대 경로는 사용자의 HOME 경로를 대화와 거절 기록에 남겨요 | 문구 네 개를 되돌려요 |
| D-2 | (제안) 네 문구에 `, or in the older file ~/.moai/config while only that one exists` 절을 더해요. 다른 선택: 새 파일 이름만 적어요 / 실제로 읽은 파일을 가드에 넘겨요 | 옛 파일만 있는 HOME 에서 새 파일을 만들면 다른 규칙이 꺼져요. 새 이름만 적으면 그 HOME 에서 기준을 못 채워요. 앞선 리뷰(#3019)는 `config` 라는 이름을 쓰지 않게 했어요(폴더 이름이라서) | 절을 지워요 |
| D-3 | (제안) 거절 문구와 테스트만 고치고, `src/hook_engine.rs` 주석 네 곳과 `docs/rust-product-path.md` 한 문장은 후속으로 남겨요. 다른 선택: 주석까지 / 주석과 문서까지 | 카드 기준은 거절 문구만 말하고, 그 두 파일은 다른 작업이 고치고 있어요 | 후속에서 고쳐요 |

## Result

구현했어요. `src/hook_guards.rs` 의 거절 문구 네 개가 `~/.moai/hook-config.toml` 을 가리키고, 그 파일 없이 옛 `~/.moai/config` 파일만 있으면 거기에 적으라는 절을 함께 말해요. 상수와 함수 모양, 거절·허용 판단은 그대로예요. 단위 테스트 `the_denials_name_the_hook_config_file` 도 같은 커밋에서 고쳤어요.

### 2026-12-01(UTC), head `093bf2d506`, NeXT `6011f07e40` 위, macOS

- AC-1: met — verify 명령 exit 0, 1 passed
- AC-2: met — verify 명령 exit 0, 1 passed
- AC-3: met — verify 명령 exit 0, 1 passed
- AC-4: met — verify 명령 exit 0, 1 passed
- AC-5: met — verify 명령 exit 0, 1 passed
- AC-6: met — verify 명령 exit 0, 1 passed. 문구를 고치기 전에는 고친 단언이 실패했어요(exit 100)
- AC-7: met — verify 명령이 고치기 전(`56a831357a`)과 뒤에 모두 exit 0, 4 passed
- RED: `a5f1036373`(base `63426a25de`)에서 `moai tdd red` 로 AC-1~AC-5 의 다섯 줄이 모두 exit 100. `093bf2d506` 에서 `moai tdd green` 이 같은 다섯 줄을 통과로 기록했어요.
- 가드 뮤턴트(`093bf2d506` 에서 한 곳씩 바꾸고 되돌림): 보호 브랜치 문구의 파일 이름을 로더가 읽지 않는 이름으로 → AC-1 테스트 exit 100 / 커밋 신원 문구의 옛 파일 절 삭제 → AC-2 테스트 exit 100 / 프로젝트 밖 쓰기 문구의 옛 파일 경로를 `.moai-cli` 아래로 → AC-3 테스트 exit 100
- `grep -n -e hook-config -e moai-cli src/hook_guards.rs`: 설정 파일을 알려 주는 줄은 네 문구와 단위 테스트뿐이에요.
- 남긴 것(D-3): `src/hook_engine.rs` 주석 네 곳(옛 경로의 `hook-config.toml`)과 `docs/rust-product-path.md` 의 옛 경로 문장.
- 확인하지 않은 것: 실제 host 세션, Linux, Windows 실행.
- 보수(`892704614b`): 고친 단위 테스트의 "옛 폴더가 없다" 단언이 상태 폴더 가드 두 개에 차례로 걸렸어요(글자로 적으면 `project_state_dir_is_spelled_once`, 상수 `HOME_STATE_DIR` 로 적으면 `home_state_paths_are_resolved_per_home`). 옛 이름 없이 "문구가 적는 홈 경로(`~/`)는 모두 `~/.moai/` 아래" 라는 단언으로 바꿨어요. 앞선 단언이 거절하던 `~/.moai-cli/config` 도 거절해요. 네 문구 어디에도 옛 이름이 없다는 확인은 AC-3 의 테스트가 그대로 해요. 가드 허용 목록은 바꾸지 않았어요. 이 head 에서 AC-6 verify 명령 exit 0(1 passed), 위 두 가드 테스트 통과. 제품 코드는 `093bf2d506` 뒤로 바뀌지 않았어요.
