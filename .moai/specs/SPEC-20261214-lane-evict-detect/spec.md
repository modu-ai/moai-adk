---
id: SPEC-20261214-lane-evict-detect
title: "호스트에서 사라진 레인을 lane-check가 알아보고 깨우는 방법을 알려요"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "사용자 선택(리더 채팅 질문 'C-1102 승인' → '승인 (권장)', 2026-12-14 19:30 KST; 리더 USER-DECISION 노트 15288, 결정 로그 665행)", digest: "sha256:454e1c77da4a4c2880619c85bc1e83767835a055905a181bdc8fa8b4a29f23c9"}
---

# 호스트에서 사라진 레인을 lane-check가 알아보고 깨우는 방법을 알려요

## Intent

호스트가 쉬고 있는 레인의 프로세스를 끝내면(Orca의 idle 중지, 트레이스의 `closeCause: evict`) 레인의 탭이나 창은 열려 있는데 Claude 프로세스는 없어요. 그러면 세 가지가 한꺼번에 어긋나요(외부 사용자 이슈 modu-ai/moai-adk#3259, 2026-12-14).

- `ListAgents`에서 레인이 사라지고 크로스 세션 메시지가 실패해요.
- 레인의 `moai card wait`가 멈춰요.
- `moai session-register --lane-check <name>`은 레지스트리 임대가 살아 있어서 계속 `lane`이라고 답해요. 리더는 보낼 수 있다고 믿고, MoAI는 아무 설명도 하지 않아요.

임대는 갱신하는 세션이 있어야 이어져요. 하지만 한 번 갱신한 임대는 만료 때까지 남으므로, 프로세스가 없어진 뒤에도 최대 임대 시간 동안 `lane`으로 보여요. 호스트가 자기 세션 기록(`<설정 폴더>/sessions/<pid>.json`)을 이미 남기고, 레지스트리 항목은 호스트 세션 id(`session`)와 등록한 설정 폴더(`config_dir`)를 이미 기록해요. 이 둘을 대조하면 "임대는 살아 있는데 호스트에 그 세션의 프로세스가 없는 레인"을 호스트와 상관없이 알아볼 수 있어요.

이 SPEC은 (1) `lane-check`가 그 경우를 `host_session` 필드로 따로 알리고 깨우는 방법을 한 줄로 안내하게 하고, (2) 리더 문서가 그 답일 때 보내지 않고 사용자에게 알리게 하고, (3) Orca 쪽 증상·설정·대처는 어댑터 문서에만 적어요. 제품 코드는 Orca에 의존하지 않아요(결정 142).

조사 기록(2026-12-14 19:11 KST): Orca 문서 https://orca.dev/docs/agents/native-chat (UTC 10:11:37에 읽음, 본문 sha256 `a29d27436615971fec94eb559449530345d18d8115812a5a21a5fd3b5de0b0e0`)는 "Settings → Chat UI → Behavior"에서 "when idle chat agents stop"을 고르고 "select Never to keep them running"이며 "Stopping an idle agent does not delete its conversation"이라고 해요. 이 머신의 호스트 세션 폴더 11개 기록은 모두 살아 있는 프로세스의 것이고 종료된 프로세스의 기록은 남아 있지 않아요(읽기 전용 확인, 같은 시각). Orca CLI 1.4.309의 `orca terminal send --help`는 "To message another agent, use orca orchestration send; never type into its input"이라고 해요.

## Docs

- `moai session-register --lane-check <name>`의 답이 `lane`일 때 `host_session`이 `listed`, `absent`, `unknown` 중 하나로 붙어요. `absent`이면 한 줄 안내(`hint`)가 같이 나오고 표준 오류에도 한 줄이 찍혀요.
- 리더는 `absent`인 레인에게 메시지를 보내지 않고, ledger 노트 하나와 사용자에게 알리는 한 줄을 남겨요.
- Orca 사용자는 `references/adapters/orca.md`에서 증상(`closeCause: evict`), 세션을 유지하는 설정(Settings → Chat UI → Behavior, Never), 깨우는 방법을 읽어요.

## Interview

- none: 이 SPEC의 카드 본문과 이슈 #3259, 사용자 결정(2026-12-14, 열린 이슈는 모두 4.2651.1)이 범위를 정해요. 선택지는 Decisions에 있고 승인 때 함께 물어요.

## Non-goals

- 레인을 자동으로 깨우는 일(호스트 터미널에 입력을 보내는 것). 제품은 알아보고 알릴 뿐이에요.
- `lane-check`의 `status`(`lane`, `not_lane`)나 그 판정(live lock, 임대)을 바꾸는 일. 필드를 더할 뿐이에요.
- 레지스트리 항목의 형식·임대 시간·`session-register`의 쓰기 동작.
- 프로세스가 있는데 응답하지 않는 레인(멈춤)을 알아보는 일.
- 호스트가 Claude Code가 아닐 때의 감지(그 호스트는 `unknown`이에요).

## Requirements

- REQ-1: When `session-register --lane-check <name>` answers `status` `lane`, the answer shall carry `host_session` with exactly one of `listed`, `absent` or `unknown`.
- REQ-2: The check shall read the host session folder `<config dir>/sessions`, where `<config dir>` is the `config_dir` the entry recorded and, for an entry without one, the caller's own resolved configuration folder.
- REQ-3: The answer shall be `listed` when a record names the entry's session id and the process of that record runs with the start the record names (or with no start recorded).
- REQ-4: The answer shall be `absent` only when the `sessions` folder is readable and holds at least one record of any session, and either no record names the entry's session id or every record that names it belongs to a process that has exited.
- REQ-5 (REQ-1): IF the entry records no session id, no folder can be resolved, the `sessions` folder is missing, unreadable or without any record, or the process probe cannot tell for a record that names the session, THEN the answer shall carry `host_session` `unknown` and never `absent`.
- REQ-6: When `host_session` is `absent`, the answer shall carry `hint`, one line that names the lane, says that its registry lease runs but the host holds no process of its session, and says that input in the lane's own window wakes it. · failure: none
- REQ-7: When the answer carries `hint`, the command shall print the same line to standard error. · failure: none
- REQ-8: The answer shall keep `status`, `basis`, the exit status and the `config_dir_mismatch` field of every earlier answer unchanged.
- REQ-9: The check shall write no file, folder, lock or entry.
- REQ-10: The `moai` source files that decide this shall name no host application (`lane_registry.rs`, `host_wake.rs`, `ops/session_register.rs`).
- REQ-11: `workflows/leader.md` and `references/flows/team-messages.md` shall say that on `host_session` `absent` the sender sends nothing, writes one ledger note that names the lane and the answer, and tells the user the `hint` line, and that on `listed` and `unknown` the earlier rule holds.
- REQ-12: `references/adapters/orca.md` shall name the symptom (`closeCause: evict`, the tab stays open, the lane is missing from `ListAgents`), the setting that stops it (Settings → Chat UI → Behavior, when idle chat agents stop, `Never`) with its source and the time it was read, and how to wake the lane, marking what was not run on this machine.

## Acceptance

- AC-1 (REQ-1, REQ-3): a lane whose entry names a session that a host record lists with a running process answers `host_session` `listed` · verify: `cargo nextest run --offline --locked --test session_lane_check_cli -E 'test(host_session_listed)'`
- AC-2 (REQ-4, REQ-6, REQ-7): a lane whose session no record names, and one whose only record belongs to an exited process, answer `absent` with the `hint`, and the hint line reaches standard error · verify: `cargo nextest run --offline --locked --test session_lane_check_cli -E 'test(host_session_absent)'`
- AC-3 (REQ-5): no `sessions` folder, an empty folder, an entry without a session id and an unreadable folder each answer `unknown` and never `absent` · verify: `cargo nextest run --offline --locked --test session_lane_check_cli -E 'test(host_session_unknown)'`
- AC-4 (REQ-2): an entry recorded in another configuration folder than the caller's is read in its own folder, so the caller's folder does not make a live lane `absent` · verify: `cargo nextest run --offline --locked --test session_lane_check_cli -E 'test(host_session_reads_the_recorded_folder)'`
- AC-5 (REQ-8, REQ-9): the answer keeps `status` and `basis`, the earlier lane-check tests still pass, and the check changes no byte of the registry folder · verify: `cargo nextest run --offline --locked --test session_lane_check_cli`
- AC-6 (REQ-10): the three source files hold no `orca` (case-insensitive) · verify: `! grep -ni orca src/lane_registry.rs src/host_wake.rs src/ops/session_register.rs`
- AC-7 (REQ-11, REQ-12): the leader workflow, the team-messages flow and the Orca adapter carry the lines of REQ-9 and REQ-10, and the skill package tests pass · verify: `cargo nextest run --offline --locked --test lane_evict_docs --test agent_defs_package`
- AC-8 (REQ-1…REQ-7): the guard tests fail when a guard is removed · verify: the guard-mutant lines of the READY note, one per new guard test, each with `exit 100`

## Scope

- write: `.moai/specs/SPEC-20261214-lane-evict-detect/spec.md`
- write: `src/host_wake.rs` (one new function that classifies a session in a host session folder, and its unit tests)
- write: `src/lane_registry.rs` (`lane_check`: the `host_session` field and the `hint` only)
- write: `src/ops/session_register.rs` (the standard error line and the help text of `--lane-check`)
- write: `tests/session_lane_check_cli.rs`
- write: `tests/lane_evict_docs.rs` (new: pins the lines of REQ-9 and REQ-10 in the three documents)
- write: `skills/moai/workflows/leader.md` (step 3 only)
- write: `skills/moai/references/flows/team-messages.md` (the paragraph about `--lane-check` only)
- write: `skills/moai/references/adapters/orca.md`
- read-only: `src/session_current.rs`, `src/session.rs`, `src/card/wip_limit.rs`, `src/check_affected.rs`
- forbidden: the shared files of the profile except through `card line-lease` (`src/help.rs` and `tests/fixtures/help/*.txt` if the help text snapshot needs a line), the registry file format, the lease time, any `orca` call in `src/`, `CLAUDE.md`

## Plan

1. Read the registry entry fields and the host session records (done: `lane_registry.rs`, `host_wake.rs`, this machine's `sessions/` folder).
2. RED: the `session_lane_check_cli` tests for `listed`, `absent`, `unknown` and the recorded-folder case fail first; the docs test fails on the missing lines.
3. Add `host_wake::host_session_state` (records of the session, the process probe of each, the "folder holds a record" guard) and call it from `lane_check` for an answer of `lane`.
4. Print the `hint` line on standard error in `session_register.rs`; if a help snapshot changes, give the lease back right after the commit.
5. Edit the three documents (REQ-9, REQ-10) and the docs test.
6. Run the checks, then the guard mutants one by one and restore each.

## Risks

- A lane that restarted with `--resume` can get a new host session id. The entry names the new id after the lane's next `session-register` renewal; until then `absent` can name the old id. The `hint` says that the host holds no process of the registered session, never that the lane is dead, and the leader's rule is to send nothing and note, which costs one round at worst.
- A host that does not delete the record of an exited process leaves a stale file. REQ-3 and REQ-4 compare the recorded start with the live process, so a stale record reads as an exited process, and a probe that cannot tell reads as `unknown`.
- A caller whose environment names no configuration folder reads the default folder. An entry that records its own folder wins (REQ-2), so only an entry recorded without a folder (written before that field) uses the caller's.
- On Windows the process probe is missing, so `unknown` is the answer there; the leader's rule is then the one it has today.
- The wake instruction for Orca is partly unverified: whether `orca terminal send` into an evicted chat starts it again was not run here (the CLI help says not to type into an agent's input), and the issue reports only that a person typing into the tab does.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The answer stays `status: lane` and gains `host_session`; it does not become a new status. | Every sender today sends only on `lane`; a new status would make all of them treat a live-lease lane as not a lane in a way the earlier `not_lane` reasons do not say, and would change a documented answer. | Alternative: a status `lane_unreachable` that makes senders stop on their own |
| D-2 | `absent` needs a readable folder with at least one record of any session. | A host that keeps no records, or a folder of another profile, must never make a live lane look dead. | Alternative: treat a missing record as absent |
| D-3 | The check reads the folder the entry recorded (`config_dir`) before the caller's own. | The mismatch case of the earlier lane-check already shows that a lane of another profile exists; the caller's folder would read it as absent. | Alternative: read only the caller's folder |
| D-4 | The product only detects and tells; waking stays with the person or the adapter document. | Decision 142 keeps Orca out of `src/`; a host-neutral wake does not exist, and typing into another session's input is refused by Orca's own help. | Alternative: a `--wake` option that calls the host's channel |

## Result

2026-12-14에 verify 명령을 SPEC에 적힌 그대로 실행한 결과예요 (READY 노트가 가리키는 head).

- 코드: `host_wake::host_session_state`가 호스트 세션 폴더(`<설정 폴더>/sessions`)를 읽어 `listed`·`absent`·`unknown`을 판정하고, `lane_registry::lane_check`가 `lane` 답에 `host_session`을 더해요. `absent`이면 한 줄 `hint`를 답에 넣고 stderr로도 찍어요. `status`·`basis`·종료 코드·`config_dir_mismatch`는 그대로예요.
- 문서: `workflows/leader.md` 3단계, `flows/team-messages.md`의 Addressing 문단, `adapters/orca.md`의 새 절(증상·설정·깨우는 법).
- AC-1~AC-5: 각 verify 명령 통과 (AC-5는 18개 테스트 전부). AC-6: `grep` 결과 없음. AC-7: `lane_evict_docs`와 `agent_defs_package` 25개 통과.
- AC-8: 가드 뮤턴트 7개를 하나씩 넣어 실행했고 모두 `exit 100`이에요 (READY 노트에 줄별로 있어요). 첫 실행에서 stderr 줄을 지운 뮤턴트가 살아남아 stderr만 보는 단언으로 고쳤고 다시 `exit 100`이에요.
- 실행하지 않은 것: `ps`가 답하지 못하는 경우(`ProcessState::Unknown`)의 `unknown` 분기는 테스트로 만들 수 없어 코드 읽기로만 확인했어요. Orca에서 `orca terminal send`가 중지된 챗을 깨우는지는 실행하지 않았어요(`adapters/orca.md`에 적혀 있어요).
