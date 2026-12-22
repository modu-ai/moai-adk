---
id: SPEC-20261221-host-procstart-forms
title: "Host session probe reads both procStart forms"
status: approved
approval: {by: user, at: 2026-12-21, basis: "USER-DECISION C-1163 (노트 15928) — 리더가 사용자의 직접 선택(리더 채팅 AskUserQuestion)으로 승인, moai spec show의 digest를 직접 읽어 확인", digest: "sha256:823dea683bdd883b4f14f7b75ecf4bba3f56db9aa3a4ee706bbb6da8e56197d8"}
revision: 1
created: 2026-12-21
---

# Host session probe reads both procStart forms


## Interview

- none: 범위와 리더 결정은 GitHub 이슈 #3268, 계획 `plan-3268-3272.md`(Card A), 독립 합격 기준표 `acceptance-3268.md`에서 왔어요. 사용자에게 새로 묻지 않았어요.

## Intent

Linux에서 Claude Code는 세션 기록의 `procStart`를 `/proc/<pid>/stat` 22번째 필드(부팅 뒤 clock tick 숫자)로 쓴다고 #3268 보고자가 측정했어요(여기서는 미확인). moai는 이 값을 `ps -o lstart=`의 날짜 문자열과 비교해서 둘이 같을 수 없어요. 그래서 살아 있는 레인이 `Exited`로 읽히고, `--lane-check`는 `host_session: absent`를 답하고, 다른 워크트리의 두 번째 창이 `--continue`로 그 레인을 가로챌 수 있어요. 이 Mac은 날짜를 써서 재현되지 않아요. 같은 거짓 `Exited` 때문에 Linux에서는 `host_process_of_session`이 프로세스를 못 찾아 원장에 `start: null`이 저장되고, 조기 회수가 거부돼요. 이 수정은 프로브가 두 형식을 모두 읽게 해요. 덧붙여 `absent` 힌트는 프로젝트 언어를 따르고, `orca` 프로그램 조회는 스킬이 이미 약속한 `ORCA_CLI_COMMAND`를 따르게 해요.

## Docs

`moai session-register --lane-check <name>`은 Linux에서 살아 있는 레인에 `listed`를 답하고, 레인이 사라졌다는 힌트를 더 내지 않아요. 힌트는 프로젝트의 `language.user_chat` 언어로 나와요(프로필이 없으면 한국어). Orca 프로그램은 `MOAI_ORCA_BIN`, `ORCA_CLI_COMMAND`, `orca` 순서로 찾아요. 그 밖에 사용자가 보는 변화는 없어요.

## Non-goals

- Card B(레인 선택, `auditor_candidates`, `orchestrate`, `agent.md` 문구)와 그 SPEC.
- 같은 워크트리에서 옛 세션이 `listed`인 채로 하는 `--continue`: 지금처럼 동작해요(리더 결정).
- `/proc` 위치를 환경 변수로 바꾸는 `MOAI_PROC_ROOT` 같은 이음새: 만들지 않아요.
- `config_dir_mismatch`의 한국어 문구 `메시지가 닿지 않아요`(`src/lane_registry.rs`), `.github`와 `agent.md` 변경.
- Orca 실행: `src/leader_pulse.rs`는 `orca` 문자열과 인자 목록만 내보내고 실행하지 않아요(파일 머리 주석이 말해요). 실제로 시작하는 곳은 `src/lane_send.rs`의 `ProcessOrca::from_env` 한 곳이고, `lane_limit_resume`, `lane_screen`, `lane_send`가 이를 써요. 그래서 `leader_pulse`는 그대로 둬요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a session record's `procStart` consists only of digits and `ps` finds the process, the probe shall compare it with field 22 of that process's `/proc/<pid>/stat` and answer `Running` when they are equal.
- REQ-2 (REQ-1): IF field 22 differs from the digits, THEN the probe shall answer `Exited`, because the pid belongs to another process.
- REQ-3 (REQ-1): IF `/proc/<pid>/stat` cannot be read or has no field 22 after its last `)`, THEN the probe shall answer `Unknown`, never `Exited`.
- REQ-4: When `ps` reports no process for the pid, the probe shall answer `Exited` for a digit form and for a date form. · failure: none — a missing process is itself the answer; a `ps` that cannot answer is REQ-5.
- REQ-5 (REQ-4): IF `ps` fails or prints nothing, THEN the probe shall answer `Unknown`.
- REQ-6: When a session record's `procStart` is a `ps` date, the probe shall compare it with the process start as today, with runs of blanks folded. · failure: none — behaviour unchanged, the date comparison keeps its tests.
- REQ-7: IF `procStart` is empty, or neither digits only nor a date of the form `Day Mon D HH:MM:SS YYYY`, THEN the probe shall answer `Unknown`.
- REQ-8: When `host_process_of_session` finds a live process for a record with a digit `procStart`, it shall return that process with `start` in the `ps` date form the ledger stores. · failure: none — a record that does not match is REQ-9.
- REQ-9 (REQ-8): IF the ticks differ or cannot be read, THEN `host_process_of_session` shall return no process.
- REQ-10: The digit comparison shall take the `/proc` folder as an argument of an internal function, which the product call fills with `/proc` and no environment variable can change.
- REQ-11: When `--lane-check` finds a registered lane whose `host_session` is `absent`, the command shall write the `hint` in the language of the project's `language.user_chat`. · failure: none — the language choice cannot fail; a profile that cannot be read is REQ-12.
- REQ-12 (REQ-11): IF the project has no profile or the profile has no `user_chat`, THEN the command shall write the Korean hint as today.
- REQ-13: When `ProcessOrca::from_env` builds the program name, it shall take `MOAI_ORCA_BIN`, else `ORCA_CLI_COMMAND`, else `orca`. · failure: none — every branch has a value.
- REQ-14 (REQ-13): IF a variable is unset or empty, THEN `ProcessOrca::from_env` shall use the next one in that order.
- REQ-15: When early reclaim or `card finish` reads a holder whose session record has a digit `procStart`, the holder's liveness shall follow REQ-1 to REQ-3, so a live holder is kept and an ended holder is taken. · failure: none — the answers of REQ-1 to REQ-3 carry every failure.
- REQ-16: When `--continue` is asked from another worktree for a lane whose recorded session has a digit `procStart` and a live process, the command shall refuse and write no registry file. · failure: none — a refusal is the safe answer; an `Unknown` host state keeps the existing refusal.

## Acceptance

테스트 이름과 번호는 리뷰의 독립 합격 기준표(`acceptance-3268.md`)를 따라요. 각 줄 앞의 `[A-1]`은 그 표의 번호예요. verify는 모듈 경로가 아니라 테스트 이름으로 골라요(`cargo test --lib <이름>`은 안쪽 모듈 `tests::host_session_state` 안의 테스트도 고르기 때문이에요). 실행 건수가 "최소"보다 적으면 통과가 아니라 실패예요(0건 선택은 증거가 아니에요). 호스트가 돌릴 수 없는 검사는 PASS가 아니라 `not_run`이에요.

- AC-1 (REQ-1, REQ-2): [A-1] 임시 `/proc` 폴더에서 `numeric_start_equal_to_the_ticks_is_running`: 같은 틱은 `Running`, 한 칸 다르면 `Exited`예요. 최소 1건, 단언 2개 · verify: `cargo test --lib numeric_start_equal_to_the_ticks_is_running`
- AC-2 (REQ-4): [A-2] 끝난 자식의 pid로 `numeric_start_of_an_exited_process_is_exited`. 최소 1건 · verify: `cargo test --lib numeric_start_of_an_exited_process_is_exited`
- AC-3 (REQ-6): [A-3] 기존 `a_running_record_of_the_session_is_listed`와 `an_exited_process_and_a_reused_pid_are_absent`는 수정 없이 통과하고, 새 `date_form_with_a_blank_fold_still_matches`가 `Mon Jan  1 00:00:00 2001`을 고정해요. 최소 3건 · verify: `cargo test --lib a_running_record_of_the_session_is_listed`, `cargo test --lib an_exited_process_and_a_reused_pid_are_absent`, `cargo test --lib date_form_with_a_blank_fold_still_matches`
- AC-4 (REQ-7): [A-4] `an_unrecognised_start_form_is_unknown_never_exited`가 `garbage`, `1.5`, `12ab`, `-5`, 공백뿐을 각각 단언해요. 최소 1건, 단언 5개 · verify: `cargo test --lib an_unrecognised_start_form_is_unknown_never_exited`
- AC-5 (REQ-3): [A-5] `numeric_start_without_a_readable_proc_is_unknown`이 폴더 없음, `)` 없는 stat, 필드 부족 stat에서 `Unknown`을 단언해요. 최소 1건, 단언 3개 · verify: `cargo test --lib numeric_start_without_a_readable_proc_is_unknown`
- AC-6 (REQ-1): [A-6] `proc_stat_field_22_is_read_after_the_last_paren`이 comm이 `(a b) c)`인 경우를 읽어요. 최소 1건, 단언 2개 · verify: `cargo test --lib proc_stat_field_22_is_read_after_the_last_paren`
- AC-7 (REQ-8, REQ-9): [A-7] `host_process_of_session_keeps_the_ledger_form_for_a_numeric_start`: 같은 틱은 날짜 형식 `start`의 `Some`, 다른 틱은 `None`이에요. 최소 1건, 단언 2개 · verify: `cargo test --lib host_process_of_session_keeps_the_ledger_form_for_a_numeric_start`
- AC-8 (REQ-1): [B-1] Linux에서 살아 있는 자식의 `/proc/<pid>/stat`에서 읽은 숫자 기록이면 `--lane-check`가 `hint` 없이 `listed`를 답해요(`host_session_listed_with_a_numeric_start`). 최소 1건, Linux 전용이라 이 Mac에서는 `not_run` · verify: `cargo test --test session_lane_check_cli host_session_listed_with_a_numeric_start`
- AC-9 (REQ-3): [B-1m] Linux가 아닌 곳에서 살아 있는 자식의 숫자 기록이면 `--lane-check`가 `absent`가 아니라 `unknown`을 답해요(`host_session_numeric_start_is_never_absent_off_linux`). 최소 1건 · verify: `cargo test --test session_lane_check_cli host_session_numeric_start_is_never_absent_off_linux`
- AC-10 (REQ-6): [B-1b, B-2, B-4] 기존 `host_session_absent`, `host_session_listed`, `host_session_reads_the_recorded_folder`, `host_session_unknown`이 수정 없이 통과해요. 최소 4건 · verify: `cargo test --test session_lane_check_cli host_session`
- AC-11 (REQ-16): [D-1, D-2, D-3] `continue_refuses_a_live_numeric_start_lane_from_another_worktree`는 거부하고 레지스트리 파일을 바꾸지 않아요. `continue_takes_a_lane_whose_dated_process_has_exited`는 레인을 이어받아요. 기존 `unknown` 테스트는 수정 없이 통과해요. 최소 3건 · verify: `cargo test --test session_lane_check_cli continue_`, `cargo test --test session_registry_cli continue_`
- AC-12 (REQ-15): [C1, C2, C3] `early_reclaim_keeps_a_live_holder_with_a_numeric_start`와 `early_reclaim_takes_an_ended_holder_with_a_numeric_start`는 `tests/card/` 밖의 새 파일 `tests/early_reclaim_numeric_cli.rs`에 둬요. 기존 `card_leader_release_cli`, `card_adopt_cli`는 수정 없이 통과해요. 최소 2건(새 테스트), Linux 전용이라 이 Mac에서는 `not_run` · verify: `cargo test --test early_reclaim_numeric_cli`
- AC-13 (REQ-11, REQ-12): [E-1, E-2] `lane_check_hint_follows_the_project_language`: `user_chat: en`이면 레인 이름이 든 영어 힌트에 한글이 없고, `user_chat: ko`와 프로필 없음은 지금의 한국어 문장 그대로예요. 기존 `host_session_absent`는 수정 없이 통과해요. 최소 1건, 단언 3개 · verify: `cargo test --test session_lane_check_cli lane_check_hint_follows_the_project_language`
- AC-14 (REQ-13, REQ-14): [E-4] 가짜 `orca` 스크립트 둘로 `orca_program_order_is_bin_then_command_then_name`: `MOAI_ORCA_BIN`이 이기고, 없으면 `ORCA_CLI_COMMAND`, 그것도 없으면 이름 `orca`예요. 빈 값은 건너뛰어요. 최소 1건, 단언 3개 · verify: `cargo test --test lane_limit_resume_cli orca_program_order_is_bin_then_command_then_name`
- AC-15 (REQ-5): [리뷰 요청, 표에 없음] `ps`가 실패하면(종료 코드 2) 그리고 아무것도 출력하지 않고 성공하면, `--lane-check`가 `absent`가 아니라 `unknown`을 답해요(`host_session_unknown_when_ps_fails`). 제품 코드를 바꾸지 않고, 자식 프로세스의 `PATH`에 가짜 `ps` 스크립트를 둔 임시 폴더를 넣는 테스트 설정만 써요. 수정 전에도 날짜 형식 기록에서는 `ps` 실패가 이미 `unknown`이라서 이 테스트는 회귀 보호예요. RED는 따로 만들지 않아요. 최소 2건 · verify: `cargo test --test session_lane_check_cli host_session_unknown_when_ps_fails`
- AC-16 (REQ-15): `card finish`는 `reviewer_ended`(`src/card/finish.rs:495`)에서 `host_wake::process_state`를 직접 불러 호출하고, 조기 회수는 `src/card/early_reclaim.rs:212`(`host_process_of_session`)와 `:374`, `:390`, `:439`(`process_state`), 끝난 holder 증명은 `src/card/ended_holders.rs:90`(`process_state`)에서 같은 함수를 써요. 그래서 `card finish`용 별도 한 쌍은 두지 않고, 이 경로가 `host_wake::process_state` 하나만 거친다는 것을 리뷰가 `path:line`으로 확인해요. AC-1~AC-5와 AC-12가 그 함수를 증명해요 · verify: `rg -n "process_state|host_process_of_session" src/card/finish.rs src/card/early_reclaim.rs src/card/ended_holders.rs`

## Scope

- write: `src/host_wake.rs`
- write: `src/lane_registry.rs` (`lane_check` 힌트만)
- write: `src/lane_send.rs` (`ProcessOrca::from_env`만)
- write: `tests/session_lane_check_cli.rs`
- write: `tests/session_registry_cli.rs`
- write: `tests/lane_limit_resume_cli.rs`
- write: `tests/early_reclaim_numeric_cli.rs` (새 파일)
- write: `tests/areas.toml` (한 단어 `early`를 `lane` 배열에, 공용 파일이라 `card line-lease`로)
- read-only: `src/card/early_reclaim.rs`, `src/card/ended_holders.rs`, `src/card/finish.rs`, `src/leader_pulse.rs`
- forbidden: `tests/card/**`(다른 카드가 쥐고 있어요), `skills/**`, `CLAUDE.md`, `.github/**`

## Plan

1. 증거 순서: 동작마다 먼저 커밋 하나에 이음새를 옛 동작으로 넣고(`process_state_in(proc_root, pid, start)` 서명이 오늘의 비교를 부름) 새 테스트를 같이 넣어요. 그러면 실패 실행이 컴파일 오류가 아니라 단언 실패가 돼요. 그 실행의 로그를 남겨요. 다음 커밋에서 고치면 같은 입력의 같은 테스트가 통과해요. 컴파일 오류, 시간 초과, 0건 선택은 실패 증거가 아니에요.
2. `src/host_wake.rs`: `procStart`를 숫자, 날짜, 그 밖으로 나눠요. 프로세스가 있는지는 `ps`(`start_of_process`)가 계속 판단하고, 숫자 비교는 `ps`가 찾은 pid에만 해요. 필드 22는 `proc_root/<pid>/stat`의 마지막 `)` 뒤에서 읽어요. `host_process_of_session`은 `HostProcess.start`를 `ps` 형식으로 둬요.
3. `src/lane_registry.rs`: 힌트 문구를 프로젝트의 `ui_text::profile_chat`으로 골라요. 기본은 한국어예요.
4. `src/lane_send.rs`: 프로그램 이름 조회를 한 함수로 모아 `MOAI_ORCA_BIN`, `ORCA_CLI_COMMAND`, `orca` 순서로 찾아요.
5. 한쪽으로 쏠린 수정을 막는 변이: 숫자 형식을 항상 `Running`으로 만든 경우, 항상 `Unknown`으로 만든 경우가 AC-1, AC-2, AC-4를 종료 코드 0이 아닌 값으로 실패시켜야 해요. READY 노트에 `guard-mutant:` 줄로 남겨요.
6. Mac과 Linux: 이 Mac에는 `/proc`가 없어요. AC-1, AC-5, AC-6, AC-7은 `proc_root` 인자와 임시 폴더로, AC-9와 AC-11은 `/proc` 없음 그대로 이 Mac에서 RED와 GREEN을 얻어요. AC-2, AC-3, AC-4, AC-10, AC-13, AC-14, AC-15는 양쪽에서 돌아요. AC-8, AC-12와 AC-11의 Linux 쪽은 진짜 `/proc`가 필요해서 이 Mac에서는 `not_run`이고, Linux Actions 카드 체크(`runner=actions-linux`, 리더가 시작)가 증거예요. hidepid와 PID 네임스페이스는 재현하지 못해서 `not_run`이에요.

## Risks

- tier 2예요(조기 회수와 인수 판정이 바뀌어요). 지금 Linux에서는 `host_process_of_session`이 아무것도 못 찾아 원장에 `start: null`이 저장되고 `src/card/early_reclaim.rs`가 회수를 거부해요. 곧 조기 회수와 종료 증명이 우연히 꺼져 있어요. 이 수정은 Linux에서 그것을 처음 켜요. 잘못된 `Running`은 죽은 holder를 붙들고, 잘못된 `Exited`는 살아 있는 holder의 카드를 가져가요. AC-12가 쌍으로 막아요: 숫자 기록에서 살아 있는 holder는 지켜지고 끝난 holder는 회수돼요.
- 다른 PID 네임스페이스나 `hidepid`의 `/proc`에서는 다른 프로세스가 보이거나 아무것도 안 보일 수 있어요. 그래서 존재 판단은 `ps`가 하고, 읽을 수 없는 stat은 `Unknown`이에요. 읽을 수 있는 다른 프로세스의 stat은 `Exited`가 되고, 오늘의 날짜 불일치도 그래요. 이 환경들은 여기서 재현하지 못했어요.
- `procStart`의 숫자 형식은 Linux의 Claude Code에 대한 보고자 측정이고 여기서 확인하지 못했어요.
- 문구가 바뀌는 곳은 힌트 언어뿐이에요. 프로필을 읽을 수 없으면 한국어 문장이 그대로예요.

## Decisions

| Id | 결정 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | Card A는 tier 2이고 사용자가 승인한 SPEC을 따라요. | 리더 결정 2026-12-21(Linux에서 조기 회수가 켜져요). | SPEC을 되돌려요. |
| D-2 | 프로세스가 있는지는 `ps`로 보고, 숫자 비교는 살아 있는 pid에만 하고, 읽을 수 없는 stat은 `Unknown`이에요. | 리더 결정 2026-12-21. | 비교를 되돌려요. |
| D-3 | 비교 함수는 `/proc` 폴더를 인자로 받고, 환경 변수로 바꾸는 길은 없어요. | 리더 결정 2026-12-21. 환경이 증거를 위조할 수 있어서예요. | 인자의 출처는 나중에 SPEC으로 더해요. |
| D-4 | 같은 워크트리의 `--continue`는 지금 그대로예요. | 리더 결정 2026-12-21. | 이전 레인 SPEC을 고치는 새 SPEC이 필요해요. |
| D-5 | `absent` 힌트는 `language.user_chat`을 따르고 프로필이 없으면 한국어예요. | 리더 결정 2026-12-21. | 힌트 문구 선택을 되돌려요. |
| D-6 | Orca 프로그램은 한 함수에서 `MOAI_ORCA_BIN`, `ORCA_CLI_COMMAND`, `orca` 순서로 찾고, `leader_pulse`는 문자열만 내보내서 그대로 둬요. | 리더 결정 2026-12-21, `src/leader_pulse.rs`를 읽고 확인했어요. | 함수를 되돌려요. |

## Result

코드 head `2ed2dd729e`에서 확인한 결과예요(base `a843861f03`). "Mac"은 이 head에서 verify 명령을 적힌 그대로 돌린 결과(2026-12-22, 로그 `target/eve/verify/run.log`), "Linux"는 GitHub Actions 카드 체크 run 50937256810(`runner=actions-linux result=PASS`)의 `07-test.log`예요.

- AC-1 met: Mac `numeric_start_equal_to_the_ticks_is_running` 1건 통과. Linux에서도 통과.
- AC-2 met: Mac `numeric_start_of_an_exited_process_is_exited` 1건 통과. Linux에서도 통과.
- AC-3 met: Mac `a_running_record_of_the_session_is_listed`, `an_exited_process_and_a_reused_pid_are_absent`, `date_form_with_a_blank_fold_still_matches` 각 1건 통과. 앞의 두 기존 테스트는 고치지 않았어요.
- AC-4 met: Mac `an_unrecognised_start_form_is_unknown_never_exited` 1건 통과. Linux에서도 통과.
- AC-5 met: Mac `numeric_start_without_a_readable_proc_is_unknown` 1건 통과. Linux에서도 통과.
- AC-6 met: Mac `proc_stat_field_22_is_read_after_the_last_paren` 1건 통과. Linux에서도 통과.
- AC-7 met: Mac `host_process_of_session_keeps_the_ledger_form_for_a_numeric_start` 1건 통과. Linux에서도 통과.
- AC-8 met: Linux `host_session_listed_with_a_numeric_start` 1건 통과. Mac에서는 컴파일되지 않아 0건이에요.
- AC-9 met: Mac `host_session_numeric_start_is_never_absent_off_linux` 1건 통과. Linux에서는 컴파일되지 않아요.
- AC-10 met: Mac `host_session` 필터 10건 통과(`host_session_absent`, `host_session_listed`, `host_session_reads_the_recorded_folder`, `host_session_unknown` 포함). 이 테스트 파일에서 지운 줄은 없어요.
- AC-11 met: Mac `session_lane_check_cli continue_` 2건, `session_registry_cli continue_` 8건 통과. Linux에서도 2건, 8건 통과.
- AC-12 met: Linux `early_reclaim_keeps_a_live_holder_with_a_numeric_start`, `early_reclaim_takes_an_ended_holder_with_a_numeric_start` 2건 통과, `card_leader_release_cli` 40건과 `card_adopt_cli` 29건 통과(`tests/card/` 변경 없음). Mac에서는 2건 ignored예요.
- AC-13 met: Mac `lane_check_hint_follows_the_project_language` 1건 통과. Linux에서도 통과.
- AC-14 met: Mac `orca_program_order_is_bin_then_command_then_name` 1건 통과. Linux에서도 통과.
- AC-15 met: Mac `host_session_unknown_when_ps_fails` 1건 통과(한 테스트 안에서 `ps` 종료 코드 2와 무출력 성공 두 경우). Linux에서도 통과.
- AC-16 met: Mac `rg` 결과에서 `card finish`(`src/card/finish.rs:495`), 조기 회수(`src/card/early_reclaim.rs:212`, `:374`, `:390`, `:439`), 끝난 holder 증명(`src/card/ended_holders.rs:90`)이 모두 `host_wake`의 두 함수를 써요. 독립 리뷰도 이 경로를 읽었어요.
- 알려진 한계: Claude Code가 Linux에서 `procStart`를 ticks로 기록한다는 것은 이슈 작성자의 측정이고 여기서 확인하지 않았어요. Linux 테스트의 숫자는 테스트가 `/proc`에서 읽어 만든 값이에요. `ps`가 pid를 못 보는 경우(hidepid, 다른 PID 네임스페이스)는 재현하지 않았어요. Windows에서는 새 테스트를 실행하지 않았어요(`windows_clippy`는 Mac 로컬 체크에서만 돌았어요).
