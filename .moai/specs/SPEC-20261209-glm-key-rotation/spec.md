---
id: SPEC-20261209-glm-key-rotation
title: "GLM 키 여러 개를 번갈아 쓰기"
status: approved
revision: 1
created: 2026-12-09
branch: spec/glm-key-rotation-20261209
approval: {by: user, at: 2026-12-09, basis: "승인 대상은 GLM 키 회전과 그 추천값 D-1~D-6(턴 기록은 마지막 뽑힌 이름 한 줄, create-new 잠금과 오래된 잠금 회복, 잠금 실패 시 key_turn_busy 거절, 뽑힌 이름을 MOAI_GLM_KEY_NAME env로 호스트에 고정, --key 공유 플래그와 claude 경로 거절, BINDING_MAX 512)이에요. 사용자 위임 결정 131에 따라 리더가 head b0ceb95a20874dbc59638c137f1715f7122edcde의 approval_digest를 moai spec show로 직접 읽고 승인했어요(결정 로그 151행, 카드 노트 note:908:USER-DECISION 13906). digest는 이 head에서 moai spec show로 다시 읽은 approval_digest이며 리더가 읽은 값과 같아요. 검사·제출·랜딩은 C-901 랜딩 뒤예요.", digest: "sha256:cccb211b9a9b689e9604fe573604449a3c594392ddcc39cf03b8c99afd2a9927"}
---

# GLM 키 여러 개를 번갈아 쓰기

## Intent

이름 붙은 GLM 키는 여러 개 저장할 수 있지만(`moai key-set glm --name <n>`) 프로젝트에 묶이는 키는 하나(`moai key-use glm <n>`)라서, 사용량 한도(429)가 오면 손으로 `key-use`를 다시 쳐야 했어요. 같은 날 한 레인이 429로 멈춘 일이 있었고(사용자 요청 2026-12-09, 나중에 사용자가 확인한 바로는 429는 사용량 한도가 아니라 동시 접속 한도예요), 이 SPEC은 `moai key-use glm a,b`처럼 이름 목록을 묶으면 `moai glm`이 새 실행마다 목록에서 차례로 다음 키를 고르는 회전을 만들어요. 읽는 사람은 여러 GLM 키를 등록해 쓰는 사람이고, 429가 오면 그 레인을 다시 띄우는 것만으로 다음 키로 넘어가요.

## Docs

`moai key-use glm a,b`로 두 키를 묶으면 각 `moai glm` 실행이 a, b, a, … 순서로 키를 고르고, `moai glm --key b`는 이번 실행만 b를 써요. `moai key-status glm`이 묶인 목록과 다음 차례를 보여 줘요. 429는 동시 접속 한도라서 해제 시각까지 기다릴 필요가 없어요 — 잠깐 쉬었다가 그 레인을 다시 띄우면 다음 키로 가요. 실행 중인 세션의 키는 바뀌지 않아요(Claude Code는 시작 때 토큰을 받아요). 이 문장이 참조 문서의 키 절에 한 줄로 들어가요(SYNC).

## Non-goals

- 키 값의 저장·전달 방식 변경: stdin/`--prompt` 전용과 암호화 형식은 그대로예요.
- 실행 중 세션의 키 교체: Claude Code는 시작 때 토큰을 받으므로 불가능하고, 문서 한 줄로 다시 띄우는 길을 안내해요.
- 429 자동 재시도나 런처 안의 백오프: 레인을 다시 띄우는 건 사람·리더의 몫이에요.
- 다른 제공자(claude 등)의 이름 붙은 키: 이름 붙은 키는 glm 전용이 유지돼요.
- docs-site reference 페이지 정리: C-907이 그 디렉터리를 보유해요. 이 SPEC의 문서 변경은 참조 문서 한 줄(SYNC)과 코드 doc comment예요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: `moai key-use glm` shall accept a comma-separated name list as its binding argument, validating every name with the existing name rule and refusing empty items, duplicate items and a record longer than the record bound.
- REQ-2 (REQ-1): IF any name in the list has no stored glm entry or breaks the name rule, THEN `key-use` shall write nothing and refuse with the existing refusal shapes that never quote the name as typed there.
- REQ-3: The binding read shall read the record as a name list, so an earlier single-name record reads as a list of one and the pick order of one name is today's behavior.
- REQ-4: When the bound list holds two or more names, each real launch (`moai glm`, `-l`·`-a` included) shall pick the next name after the last recorded pick, wrapping to the first, or the first name when no usable turn record exists.
- REQ-5: The pick shall be recorded in a turn record under the project's vault folder through an atomic private write taken under a lock file, so two concurrent launches never hand consecutive launches the same name.
- REQ-6 (REQ-4): IF the turn lock cannot be taken within the retry window, THEN the launcher shall stop before starting the host, with a machine-readable refusal that names the next action.
- REQ-7 (REQ-6): IF the lock file is older than the stale window, THEN the launcher shall remove it once and retry once before that refusal stands.
- REQ-8: A launch with `--key <name>` shall use exactly that named key, ignore the bound list and leave the turn record unchanged.
- REQ-9 (REQ-8): IF the named key is absent or unusable, THEN the launch shall stop with the existing refusal shapes that never quote a value.
- REQ-10: The launcher shall pass the picked key's name — never a value — to its host process in the environment variable `MOAI_GLM_KEY_NAME`, so a running session keeps its key for its whole life.
- REQ-11: When `MOAI_GLM_KEY_NAME` names a stored glm key, the key-helper shall resolve that entry · failure: none — an unset variable or a name with no stored key falls through to the existing vault read, which is the behavior before this change.
- REQ-12: The launcher shall advance the turn record exactly once per real launch · failure: none — a single-name binding keeps no turn record and no lock, so there is nothing to advance.
- REQ-13: A dry run, the compose display and `key-which` shall report the next pick without advancing the turn record.
- REQ-14: `moai key-use glm --clear` shall remove the turn record together with the binding.
- REQ-15: `moai key-status glm` shall show the bound names and the next pick, without advancing, when the project binding holds a list.
- REQ-16: A launch of the claude host with `--key` shall stop with the existing named-provider refusal, repeating no argument.
- REQ-17: No key value shall appear in any output, log, session record, vault answer or test assertion.
- REQ-18: A value shall reach the vault only through stdin or `--prompt`, as before.
- REQ-19: The list parsing, the pick order, the turn record, the lock behavior, the `--key` override, the `MOAI_GLM_KEY_NAME` pinning and the value ban shall be pinned by Rust tests that run the built binary with a temporary HOME and never the user's real vault.

## Acceptance

- AC-1 (REQ-3, REQ-4, REQ-5): with `key-use glm a,b` bound, three sequential launches pick a, b, a, and two launches started together never take the same name consecutively · verify: `cargo nextest run --locked --offline --test key_rotation_cli bundle_`
- AC-2 (REQ-6, REQ-7): a contended lock serializes the picks, a stale lock is removed once and retried, and an untakeable lock stops the launch before the host starts with a `key_turn_busy` refusal · verify: `cargo nextest run --locked --offline --test key_rotation_cli lock_`
- AC-3 (REQ-8, REQ-9): `moai glm --key b` picks b with the bundle bound, leaves the turn record unchanged, and the next ordinary launch picks b (a's next); an absent `--key` name refuses with `key_absent` · verify: `cargo nextest run --locked --offline --test key_rotation_cli override_`
- AC-4 (REQ-10, REQ-11): the fake host records `MOAI_GLM_KEY_NAME` with the picked name and no value, and `key-helper` resolves that name; without it the helper reads the vault as before · verify: `cargo nextest run --locked --offline --test key_rotation_cli pin_` and `cargo nextest run --locked --offline --test key_helper_cli`
- AC-5 (REQ-12, REQ-13): `--dry-run` and `key-which` change the turn record never, a real launch advances it exactly once, and a single-name binding writes no turn record or lock · verify: `cargo nextest run --locked --offline --test key_rotation_cli peek_`
- AC-6 (REQ-1, REQ-2, REQ-14, REQ-15): the list parse refuses empty, duplicate and unknown names writing nothing, `--clear` removes the turn record, and `key-status` shows the names and the next pick without advancing · verify: `cargo nextest run --locked --offline --test key_rotation_cli bind_ status_`
- AC-7 (REQ-16): `moai cc --key x` refuses with the named-provider refusal · verify: `cargo nextest run --locked --offline --test key_rotation_cli claude_`
- AC-8 (REQ-17): no synthetic value appears in the temporary HOME tree, the fake host's env record, or any launcher output · verify: the test sweep in `key_rotation_cli` plus `grep -r <synthetic value> <temp HOME>` quoted in the READY
- AC-9 (REQ-19): the earlier vault and launcher tests pass unchanged on single-name records · verify: `cargo nextest run --locked --offline --test key_vault_cli --test key_names_cli --test key_helper_cli --test launcher_key_vault --test glm_profile_cli --test update_keys_cli`
- AC-10 (REQ-4, REQ-12): the danger path — the real launch route with a vault key in a temporary HOME — is reproduced at READY by the same harness · manual: the `moai check affected --card <base>..<head>` receipt quotes the `key_rotation_cli` and `launcher_key_vault` runs with their exit codes and log folder; `not_run` until READY

## Scope

- write: `src/key_vault.rs`
- write: `src/ops/key_use.rs`
- write: `src/ops/key_status.rs`
- write: `src/session.rs`
- write: `src/main.rs`
- write: `tests/key_rotation_cli.rs`
- write: `.moai/specs/SPEC-20261209-glm-key-rotation/**`
- read-only: `src/ops/key_set.rs`
- read-only: `src/launcher_terminal.rs`
- read-only: `tests/launcher_key_vault.rs`
- read-only: `tests/areas.toml`
- read-only: `tests/fixtures/help/`
- read-only: `docs-site/src/content/docs/`
- forbidden: `src/lib.rs`
- forbidden: `tests/areas.toml`
- forbidden: `Cargo.toml`

Notes on the scope, outside the path lines: `tests/fixtures/help/all{,-60,-80,-dumb}.txt` are shared files — the `--key <NAME>` help line goes in through `moai card line-lease`, leased and returned around the commit. Every vault a test or the danger-path run touches is a temporary HOME; the real user vault is never opened by a test. The docs-site line is written in SYNC after the audit; the reference page itself stays with C-907.

## Plan

1. 계획(완료): moai-plan이 볼트·런처·ops 전 표면을 읽고 회전 메커니즘과 기준표를 냈어요; 스코프는 session.rs·main.rs·SPEC 폴더로 세 번째로 넓어졌고(card.scope rev 9), C-901과의 겹침이 답변에 명시됐어요.
2. 이 SPEC을 커밋하고 approval_digest를 `moai spec show`로 읽어 리더에게 보고해요; 리더가 결정 131 절차로 승인하면 승인 문언을 frontmatter approval 블록으로 전사해요. 승인 전에는 구현 파일을 쓰지 않아요(tier 2).
3. `src/key_vault.rs`: 묶음 기록 파싱(쉼표 목록, `BINDING_MAX` 512), `bind()`의 목록화(이름마다 존재 확인), `glm.turn` 읽기·쓰기(원자), `.glm.turn.lock` 획득·재시도·오래된 잠금 회복, `advance_turn`/`peek_turn`, `--clear`의 턴 제거, `bound_projects`의 포함 비교. 단위 테스트는 파일 안 모듈에.
4. `src/ops/key_use.rs`(목록 파싱·응답 모양)와 `src/ops/key_status.rs`(이름 목록 + 진행 없는 다음 이름). `src/main.rs`의 `LaunchOpts`에 `--key`, `src/session.rs`의 `SessionRequest` 통과, 프로세스당 한 번의 뽑기와 `MOAI_GLM_KEY_NAME` 주입, `glm_token`의 진행·들여다보기·지정 분기, `helper_value`의 env 선호.
5. `tests/key_rotation_cli.rs`(신규): `tests/launcher_key_vault.rs` 관용어(임시 HOME + 임시 git 프로젝트 + 가짜 `claude`), 기준 1·2·3 전체와 잠금·들여다보기·cc 거절 케이스. `#![cfg(unix)]`, 합성 키만.
6. `tests/fixtures/help/*.txt` 4개를 `card line-lease`로 갱신(`--key <NAME>` 도움말 줄)하고 커밋 뒤 반납. `cargo fmt --all` → clippy → AC-1~AC-9의 nextest 명령 → READY 시점 `moai check affected --card <base>..<head>` bare(head 체크아웃, `heavy-slot-status`가 busy가 아닐 때 — 리더 지시).
7. READY 노트(첫 줄 `LANE-READY-INTEGRATION C-908 head=<40hex>`)와 같은 라운드 `LANE-DONE`; 랜딩 순서는 리더가 정해요(C-901이 `src/session.rs`·`src/main.rs`를 보유 — 이 카드가 먼저 랜딩되면 lander가 join해요). 랜딩은 리더.

## Risks

- 회전 상태가 볼트 안의 두 파일(턴·잠금)로 늘어요: 쓰기는 모두 원자(임시+rename)라 중단이 흔적을 남기지 않고, 오래된 잠금은 mtime 규칙으로 한 번 회복해요. 그래도 잠금이 계속 점유되면 실행이 `key_turn_busy`로 멈춰요 — 호스트를 띄우지 않는 쪽을 골랐어요(D-3).
- 같은 프로젝트의 워크트리들(리더+레인)이 볼트 폴더를 공유해요: 턴 기록 하나로는 다른 레인의 뽑기가 내 세션의 키를 바꿔요 — 그래서 런처가 뽑힘을 env로 호스트에 고정해요(D-4, 계획이 정정한 핵심).
- `--key` 플래그가 `LaunchOpts`를 공유해 cc에도 생겨요: claude 경로는 기존 named-provider 거절로 막아요(D-5). 플래그 구조를 쪼개는 비용보다 싸요.
- 동시성 테스트는 타이밍에 민감할 수 있어요: 잠금 재시도 창(~2초/10ms)과 오래된 잠금 창(10초)을 리터럴로 고정하고, 두 프로세스가 서로 다른 이름을 뽑는 것만 단독해요.
- `BINDING_MAX` 512는 이름 15개까지예요: 카드 예시는 두 개지만 상한을 바이트로 두면 개수 상한 검사가 없어도 기록이 한 줄 규칙을 유지해요(D-6).
- 기존 테스트 다섯 개가 단일 이름 기록의 하위 호환 증거예요: 이들이 무수정 통과하지 못하면 하위 호환이 깨진 신호예요(AC-9).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 턴 기록은 마지막으로 뽑힌 이름을 한 줄로 저장해요(색인이 아니라) | 재묶음 뒤에도 의미가 남고(목록에 없는 이름은 첫 이름으로), 사람이 `key-status`로 읽을 수 있어요 | 색인 기반 기록으로의 개정 + 그 테스트 |
| D-2 | 잠금은 `create_new` 전용 파일(0600, `O_NOFOLLOW`)로 잡아요 — flock이 아니에요 | decision 137B가 flock을 unix 전용으로 둬서 Windows 호환이 필요하고, 짧은 임계구역에는 충분해요; 오래된 잠금(mtime > 10초)은 한 번 제거하고 재시도해요 | unix에서 flock으로 바꾸는 개정 |
| D-3 | 잠금을 못 얻으면 호스트를 띄우지 않고 `key_turn_busy` 거절로 멈춰요 | 잠금 없이 뽑으면 두 실행이 같은 키를 연달아 가져 기준 1을 깨요; 거절은 다음 행동(잠깐 뒤 다시 실행)을 이름으로 알려줘요 | 기다리지 않고 잠금 없이 진행하는 개정(기준 1과 충돌) |
| D-4 | 런처가 뽑힌 이름을 `MOAI_GLM_KEY_NAME`(이름만) env로 호스트에 고정하고 key-helper가 그 env를 선호해요 | 같은 프로젝트의 여러 워크트리가 볼트 폴더를 공유하는데 턴 기록만으로는 다른 레인의 뽑기가 내 세션의 도우름 읽기를 바꿔요 — 계획이 정정한 설계예요; 값은 env로 가지 않아요(REQ-17 유지) | 턴 기록만 쓰는 개정(실행 중 키 불변 보장이 깨져요) |
| D-5 | `--key` 플래그는 cc/glm이 공유하는 `LaunchOpts`에 두고, claude 경로는 기존 named-provider 거절로 막아요 | 인자 구조를 쪼개는 것보다 싸고 `check_named_provider`의 기존 모양과 같아요 | 인자 구조를 나누는 개정 |
| D-6 | `BINDING_MAX`를 64에서 512바이트로 올려요(32자 이름 15개) | 한 줄 기록 규칙과 `read_private` 상한 의미가 유지되고 개수 상한 검사가 없어도 묶기 시점의 존재 확인이 상한이 돼요 | 다른 상한의 개정(이름 목록 길이 검사를 더할 수 있어요) |

## Interview

- Q1: 회전 상태를 어디에 두나요? → A: 프로젝트 볼트 폴더의 `glm.turn`(마지막 뽑힌 이름)과 `.glm.turn.lock`이에요(D-1, D-2). 프로젝트 기록이라 카드가 "볼트의 프로젝트 기록에 순번"이라고 쓴 요구와 같아요.
- Q2: 동시 실행을 어떻게 막나요? → A: create-new 잠금 + 오래된 잠금 회복(D-2), 못 얻으면 실행을 멈춰요(D-3). 기준 1의 "같은 키가 연달아 나오지 않게"의 근거예요.
- Q3: 실행 중 세션의 키를 어떻게 고정하나요? → A: 런처가 뽑힌 이름을 `MOAI_GLM_KEY_NAME` env로 호스트에 넘기고 도우름이 그것을 선호해요(D-4). 값은 env로 가지 않아요.
- Q4: `moai cc --key`는? → A: 플래그는 공유하고 claude 경로는 거절이에요(D-5). REQ-16.
- Q5: 리더의 범위 지시(기준 4개, 임시 HOME만, 값 미출력, 무거운 실행은 busy가 아닐 때) → A: 기준과 AC-1~AC-10에 담았어요. 임시 HOME 제약은 REQ-18과 Scope의 forbidden 줄이에요.

## Result

구현 중이에요(완료 결과는 SYNC에서 채워요).
