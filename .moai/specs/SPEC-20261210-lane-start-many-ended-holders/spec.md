---
id: SPEC-20261210-lane-start-many-ended-holders
title: "A lane start plans a fresh name over two or more ended holders, resumes by session id without a name, and never judges a running host as ended"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "사용자 선택(리더 채팅, 위임 결정 131, 긴급 수정 요청), 결정 로그 171행, 카드 노트 14154: 전부 기본값대로 승인, head 0c4f013a5e5f06d4b5f8301346e1e33091c5494c"
  digest: sha256:f62c9af5ff4ce51283a5a4d9df0b457c37bd589b6330f2e607a0da3b3f002b33
---

# A lane start plans a fresh name over two or more ended holders, resumes by session id without a name, and never judges a running host as ended

## Intent

`SPEC-20261209-lane-name-resume`가 이름·재개 옵션 없는 `-a` 시작을 만들었는데 세 군데가 막혀요. ① 끝난 보유자의 카드가 둘 이상이면 매 카드 한 줄씩 나열하고 시작을 거절해요(실측: 32줄 거절) — 둘 이상일 때도 새 레인은 시작해야 해요. ② `moai glm -a -r <세션 id>`가 `--name` 없이는 거절돼요 — 세션 id는 세션 등록부가 이미 이름을 알아요. ③ 런처 프로세스가 끝났지만 호스트(claude/glm) 프로세스가 아직 도는 세션을 끝난 것으로 판정해 살아 있는 레인이 `still held by` 재개 목록에 나와요. 그리고 안내 문구가 `moai cc`로 고정돼 glm 실행에서 잘못된 명령을 알려요.

## Docs

`moai glm -a`를 기본 체크아웃에서 돌리는 사람에게: 끝난 보유자가 둘 이상이어도 새 레인 이름으로 시작돼요 — 첫 줄이 몇 개의 끝난 보유자가 있고 하나를 재개하는 정확한 명령인지 알려주고, 목록은 앞의 몇 건만 적어요. `moai glm -a -r <세션 id>`는 `--name` 없이도 그 세션의 등록부 이름으로 재개해요. 런처만 끝난 세션은 호스트 프로세스가 도는 동안 끝난 것으로 판정하지 않아요.

## Non-goals

- 정확히 한 명의 끝난 보유자에 대한 이어받기(SPEC-20261209 REQ-1)는 그대로예요.
- `-c`(--continue)와 이름 있는 `-r agent-<name>`의 동작은 그대로예요.
- `card take`의 이른 되찾기 게이트(work limit, worktree gate)는 그대로예요 — 이 SPEC은 런처 시작 판정만 다뤄요.
- 판정의 보수성은 유지돼요: liveness unknown, .live 부재, 읽기 실패는 여전히 끝난 증명이 아니에요.

## Requirements

- REQ-1: A `-a` launch with no `--name` and no resume option that finds two or more qualifying cards shall plan a fresh lane name and start, as the none case does · notice: REQ-4
- REQ-2: `moai glm -a -r <session id>` (and `--resume <id>`) with no `--name` shall resume under the lane name the session registry records for that session id — the entry whose `session` (or `previous_sessions`) names it · failure: REQ-5
- REQ-3: IF a readable host session record of the holder session runs, or its start cannot be compared, THEN the launcher-exit proof shall keep the holder from being judged ended even though its launcher lock file is gone, so a running lane never appears in the resume pick or the `still held by` listing — a record that is missing, unreadable or incomparable keeps today's conservative answer: not a proof of ended · failure: none — the refusal is today's behavior, pinned by the existing conservative tests
- REQ-4: The first stderr line of a launch that REQ-1 admits shall name the count of ended holders and the exact command that resumes one of them, with the per-card listing kept to the first few cards — never one line per card without a bound
- REQ-5: A session id no registry entry names shall be refused with the reason named; `-c` and a resume id that is itself a valid lane name keep today's behavior
- REQ-6: The guidance lines a launch prints shall name the launcher actually run — `moai glm -a …` for a glm launch, `moai cc -a …` for a cc launch

## Acceptance

- AC-1 (REQ-1): RED→GREEN — 오늘은 끝난 보유자가 둘 이상인 픽스처에서 이름 없는 `-a` 드라이런이 매 카드 한 줄씩 나열해 거절되고, 수정 뒤에는 exit 0과 `agent-` 새 이름을 계획해요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli resume_pick::`
- AC-2 (REQ-2): RED→GREEN — 세션 등록부에 session id가 있는 `moai cc -a -r <id>` 드라이런이 오늘은 `--name` 요구로 거절되고, 수정 뒤에는 등록부 이름으로 재개돼요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli`
- AC-3 (REQ-3): RED→GREEN — 런처 .live가 없어도 호스트 세션 기록의 pid가 도는 보유자는 후보로 나오지 않고(살아 있는 레인이 `still held by` 목록에 나오지 않음), 호스트 기록을 읽지 못하면 오늘과 같이 후보에서 빠져요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli resume_pick::`
- AC-4 (REQ-4): 첫 줄이 끝난 보유자 수와 재개 명령을 적고 목록이 앞의 몇 건을 넘지 않아요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli resume_pick::`
- AC-5 (REQ-1): macOS에서 관련 테스트(launcher_role_flags, launcher_machine_names_cli, session_lane_check_cli, launcher_resume_cli)가 통과해요(heavy slot) · verify: heavy slot에서 위 테스트 대상
- AC-6 (REQ-6): glm 드라이런의 안내 문구가 `moai glm`을 적어요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli`

## Scope

- write: `.moai/specs/SPEC-20261210-lane-start-many-ended-holders/spec.md`, `src/main.rs`, `src/card/resume_pick.rs`, `src/card/early_reclaim.rs`, `src/lane_registry.rs`, `tests/launcher_resume_cli.rs`
- read_only: `src/session.rs`, `src/host_wake.rs`, `src/card/mod.rs`
- forbidden: `src/hook*`, `src/program.rs`, `src/audit_clone.rs`, `src/card/cleanup.rs`, `src/ledger/**`

## Plan

1. 테스트 먼저(RED): 기준 1·2·3·4의 테스트를 `tests/launcher_resume_cli.rs`에 더해요 — 둘 이상의 끝난 보유자 픽스처, 등록부 session id 재개, 호스트 기록 살아 있는 보유자, glm 문구.
2. 수정: `src/main.rs`(Many 갈래가 새 이름을 계획, `-r <id>`가 등록부 이름 조회), `src/card/resume_pick.rs`(첫 줄 알림·목록 상한·런처 이름을 문구에), `src/card/early_reclaim.rs`(`holder_launcher_exit_proof`가 호스트 세션 기록의 pid도 봄).
3. `cargo fmt --all` 뒤 `check affected --card` 수신증, SPEC Result, submit. 구현은 C-927 랜딩 뒤 시작해요.

## Risks

- 둘 이상의 끝난 보유자에서 시작 허용은 "어느 것을 재개할지 모른 채 새 레인"이 되는 상황을 만들어요 — 첫 줄 알림이 재개 명령을 정확히 알려주는 것이 이 SPEC의 절반이에요.
- `holder_launcher_exit_proof`는 resume pick(런처 시작)과 이른 되찾기(`holder_launcher_proof` → work limit)가 함께 쓰는 판정이라, 호스트 pid 검사를 더하면 두 흐름이 같이 보수적으로 바뀌어요 — live holder를 되찾는 카드는 없어져요.
- `-r <id>`의 등록부 조회는 registry가 읽히지 않으면 시작을 막지 않게 해요: 조회 실패는 오늘의 `--name` 요구 거절을 유지해요(안전 쪽).

## Interview

- none: 모든 기본값은 리더 디스패치(2026-12-10, C-928)가 정했어요 — 둘 이상은 새 이름 시작+알림, `-r <id>`는 등록부 이름, 호스트 pid 살아 있으면 끝난 아님, 문구는 실제 런처.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 둘 이상의 끝난 보유자는 거절 대신 새 이름으로 시작해요 — 첫 줄에 끝난 보유자 수와 재개 명령, 목록은 앞의 몇 건 | 리더 디스패치 기본값(C-928 기준 1); 카드 번호로 재개하는 법이 이미 있으니 막을 이유가 없어요 | 거절로 되돌려요 |
| D-2 | `-r <세션 id>`의 재개 이름은 세션 등록부(session·previous_sessions)의 등록 이름이에요; 등록부에 없는 id만 이유를 적고 거절해요 | 리더 디스패치 기본값(기준 2); 등록부가 레인 이름의 진실이에요 | `--name` 요구로 되돌려요 |
| D-3 | 런처 종료 증명이 호스트 세션 기록의 pid를 함께 봐요 — `process_exit_proven`과 같은 판정, 읽기 실패는 보수 쪽 | 리더 디스패치 기본값(기준 3); 호스트가 도는 동안 세션은 끝나지 않았어요 | 검사를 빼요 |
| D-4 | 안내 문구는 실제 실행한 런처를 적어요(glm이면 moai glm); 문구 함수가 런처 이름을 인자로 받아요 | 리더 디스패치 기본값(기준 4) | 고정 문구로 되돌려요 |

## Result

- 수정 head: `2f31382e8624cfbb13ba25ff270ee0ffb7be64b0` (브랜치 `spec/lane-start-many-ended-holders-20261210`, 승인 전사 커밋은 `a30d5a9a2d13bbedda90750a4e2b0fc47adfe40d`, 초안은 `0c4f013a5e5f06d4b5f8301346e1e33091c5494c`). 변경은 SPEC 파일과 `src/main.rs`, `src/card/resume_pick.rs`, `src/card/early_reclaim.rs`, `src/lane_registry.rs`, `tests/launcher_resume_cli.rs`예요.
- AC-1: met — RED 먼저: 두 끝난 보유자 픽스처에서 이름 없는 `-a` 드라이런이 매 카드 한 줄씩 나열해 거절(오늘 동작). 수정 뒤 `two_ended_holders_start_a_fresh_name_with_a_counted_notice` PASS: exit 0, 새 이름 `agent-lydia` 계획, 첫 줄이 "2 ended holders"와 재개 명령 `moai cc -a -r <sid>`을 적고 목록에 C-1·C-2를 적어요.
- AC-2: met — RED: `a_resume_by_session_id_takes_the_registry_name`(오늘은 `--name` 요구 거절). GREEN: 등록부 이름 `agent-priscilla`로 재개, `--resume <sid>` 유지. `a_resume_by_an_unregistered_id_is_refused_with_the_reason` GREEN: 등록부에 없는 id는 "no registry entry names session sess-unknown" 이유로 거절, 아무것도 시작 안 해요.
- AC-3: met — RED: `a_running_host_process_keeps_the_holder_from_the_pick`(오늘은 살아 있는 호스트도 후보로 재개). GREEN: pid가 도는 호스트 기록이 있으면 후보에서 빠지고 새 이름 `agent-noah`로 계획돼요. `an_unreadable_host_records_folder_is_never_a_proof` GREEN: 읽을 수 없는 records 폴더는 증명이 아니에요(안전 쪽).
- AC-4: met — `many_ended_holders_bound_the_listing_to_the_first_few` PASS: 5명의 끝난 보유자에서 첫 줄이 "5"를 적고 목록은 C-1·C-2·C-3만(C-4·C-5는 없어요).
- AC-5: met — `env -u CLAUDE_CODE_SESSION_ID moai check affected --card f3200811a4d1c23892a35c3d64ec40439bdf2ed5..2f31382e8624cfbb13ba25ff270ee0ffb7be64b0` → `check-affected base=2cce5a279749 head=2f31382e8624 targets=67 scans=listed:17 selection=card card_by=area:lane,module:card_early_reclaim,module:card_resume_pick,module:lane_registry,units:card::early_reclaim,units:card::resume_pick,units:lane_registry test-threads=5 diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0 test=0 base_from=f3200811a4d1 scan_s=7s fast_s=304s slow_s=42s result=PASS`(수신증 `target/check-affected-2f31382e8624`, 재사용 줄 없음). 선정에는 launcher_role_flags·launcher_resume_cli·session_lane_check_cli가 들어왔고 launcher_machine_names_cli는 선정 밖이라 heavy slot으로 따로: 11 passed, exit 0. `launcher_resume_cli` 전체 28 passed(RED 확인 포함).
- AC-6: met — `the_notice_names_the_launcher_that_runs` PASS: glm 드라이런의 첫 줄이 `moai glm -a -r <sid>`를 적고 `moai cc` 문구는 없어요.
- 남은 것: 카드 기준 6(설치본에서 기본 체크아웃의 `--dry-run`이 끝난 보유자 둘 이상일 때 새 이름을 계획)은 리더가 새 설치본(빌드 115 이상) 설치 뒤 확인하는 몫이라 레인 증거 밖이에요.
