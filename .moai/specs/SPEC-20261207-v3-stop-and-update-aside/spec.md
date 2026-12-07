---
id: SPEC-20261207-v3-stop-and-update-aside
title: "v3가 돌고 있으면 확인받고 종료한 뒤 옮기고, moai update도 같은 일을 해요"
status: approved
revision: 3
created: 2026-12-07
approval:
  by: user
  at: 2026-12-08
  basis: "리더 USER-DECISION 노트(결정 로그 68·69, 2026-12-08 00:41 KST): 사용자가 리더 채팅에서 설치 때 자동 마이그레이션(68)과 'v3 종료를 먼저 (Recommended)'(69)를 골랐어요. 리더가 head 9e9fce6f42 에서 moai spec show 로 직접 읽은 approval_digest 를 노트가 이름으로 적었고 결정 로그 69번 행과 아래 digest 와 같아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었어요."
  digest: "sha256:739215fa1035bad7c302fdb0684aa8167bd5adde82ed75168525319bd1e21662"
---

# v3가 돌고 있으면 확인받고 종료한 뒤 옮기고, moai update도 같은 일을 해요

## Intent

SPEC-20261207-install-go-aside 는 설치 스크립트가 PATH 앞의 v3(Go 세대) `moai` 를 확인받고 `moai.v3-backup-<UTC>` 로 옮기게 했어요. 사용자가 2026-12-07 밤에 두 가지를 더 지시했어요(카드 본문, 리더 전달). 하나는 설치와 업데이트 때 그 v3 파일로 돌고 있는 프로세스가 있으면 종료하고 진행하라는 것이고, 다른 하나는 v4 `moai update` 에서도 PATH 의 첫 `moai` 가 v3 이면 같은 확인과 백업 이름 옮기기를 하라는 것이에요. 사용자가 그 뒤에 하나를 더 지시했어요(revision 2). v3 가 있는 머신에서 v4 를 새로 설치하면 `~/.moai` 의 마이그레이션도 자동으로 되게 하라는 것이에요. 지금 설치 스크립트는 `moai update --json` 미리 보기를 읽고 `--confirm <plan_digest>` 만 적용하는데, `~/.moai` 에 Go 세대 파일이 남아 있으면 `moai update` 가 쓰기를 거절해서 스킬과 에이전트가 설치되지 않아요(`src/home_write.rs` 의 안내가 `moai update --confirm-home <토큰>` 을 먼저 실행하라고 해요). 이 SPEC 은 그 셋을 정해요. 프로세스를 종료하는 일은 되돌릴 수 없어서 tier 2 이고, 그래서 사용자 승인을 받은 SPEC 먼저예요.

## Docs

설치 스크립트와 `moai update` 는 PATH 의 첫 `moai` 가 v3 이면 한 번 묻는데, 그 질문에 이제 그 파일로 돌고 있는 프로세스의 pid 가 함께 나와요. 예를 들면 "`/usr/local/bin/moai` 는 v3 이고 pid 4242 가 돌고 있어요. 그 프로세스에 종료 신호(SIGTERM)를 보내고 이 파일을 `moai.v3-backup-<UTC>` 로 옮길까요? [y/N] " 이에요. 같은 질문에 예라고 답하거나(`--yes` 도 예예요) 그 pid 들에게 SIGTERM 을 한 번 보내고, 최대 10초 기다리고, 그다음 앞선 SPEC 과 같은 이름 바꾸기를 해요. 10초 뒤에도 남은 프로세스는 다시 건드리지 않고 pid 만 출력해요(`SIGKILL` 은 쓰지 않아요). 이름 바꾸기는 돌고 있는 파일에도 되기 때문에 남은 프로세스가 있어도 진행해요. 경로가 그 v3 파일이 아닌 `moai`(다른 폴더의 v3, v4, 이름만 같은 프로그램)와 설치 스크립트 자신과 그 부모는 건드리지 않아요. Windows 에는 SIGTERM 에 해당하는 신호가 없어서 PowerShell 설치 스크립트는 프로세스를 종료하지 않고 pid 와 `Stop-Process` 명령만 보여 주고 이름은 바꿔요(결정 D-4, 사용자 확인이 필요해요).

설치 스크립트는 `moai update --json` 미리 보기에 `~/.moai` 정리 단계(`home` 부분, `apply_flag` 가 `--confirm-home <토큰>`)가 있으면, 스킬과 에이전트를 설치하는 같은 확인 질문에 그 내용과 백업 위치를 함께 보여 줘요. 같은 질문에 예라고 답하거나(`--yes` 도 예예요) `moai update --confirm-home <토큰>` 을 먼저 적용하고, 미리 보기를 다시 읽어서 새 `plan_digest` 로 `--confirm` 을 적용해요. 거절하거나 물을 터미널도 `--yes` 도 없으면 아무것도 바꾸지 않고 `moai update`, `moai update --confirm-home <토큰>` 명령만 보여 줘요. `install.ps1` 도 같아요. 프로젝트 안의 v3 파일은 설치 스크립트가 프로젝트를 모르므로 건드리지 않고, 프로젝트마다 `moai update` 를 실행하라는 안내로 남겨요(지금과 같아요).

`moai update` 는 미리 보기에 "PATH 의 첫 moai 가 v3" 단계를 하나 더 보여 줘요. 그 단계는 `--confirm-go-aside <토큰>` 으로만 적용돼요. 토큰은 미리 보기가 보여 준 내용(v3 경로, pid 목록, 옮길 이름)의 다이제스트이고, 터미널의 일반 예 답은 이 단계를 적용하지 않아요(`--confirm-switch` 와 같은 규칙이에요).

## Non-goals

- `~/.moai` 정리 단계 자체(무엇을 어디로 옮기는지)는 `moai update` 의 기존 단계가 정해요. 이 SPEC 은 그 단계를 설치 스크립트가 부르게만 하고 바꾸지 않아요.
- 프로젝트 안의 v3 파일(`.moai`, 훅, 설정)은 설치 스크립트가 읽거나 바꾸지 않아요. 프로젝트마다 `moai update` 가 해요.
- `SIGKILL` 이나 그 밖의 강제 종료, 프로세스 그룹 전체 종료, 이름이 같다는 이유로 하는 종료(`pkill moai` 류)는 하지 않아요.
- v3 파일의 삭제와 바이트 변경은 하지 않아요(SPEC-20261207-install-go-aside 의 REQ-5).
- 다른 사용자의 프로세스와 root 권한이 필요한 종료는 하지 않아요.
- PATH 와 셸 설정 파일은 고치지 않아요.
- 설치 도중 실행되는 v3 가 아니라 `moai update` 자신이 v3 인 경우(옛 `moai update`)는 다루지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the first moai on PATH is the Go generation and processes run that file, the installer shall print their pids in its question. · failure: none — printing cannot fail the install
- REQ-2: When the person answers yes at a terminal or the run has --yes, the installer shall send SIGTERM once to each process that runs the Go moai file and wait up to 10 seconds for them to end.
- REQ-3 (REQ-2): IF a process is still running after 10 seconds or its signal is refused, THEN the installer shall send no further signal, print the pids that remain and continue with the rename.
- REQ-4: The installer shall send a signal only to a process that belongs to the current user, whose executable is that same file, and that is not the installer or one of its ancestors.
- REQ-5: Immediately before each signal the installer shall read that process's executable again and skip the process when it is no longer that file.
- REQ-6: The installer shall send no signal other than SIGTERM, so SIGKILL is never sent.
- REQ-7: When the person declines, there is no terminal to ask at and no --yes, or the folder is not writable, the installer shall send no signal. · failure: none — it only prints
- REQ-8: When the processes that run the Go moai file cannot be listed, the installer shall say so and continue with the rename without a signal. · failure: none — it only reports
- REQ-9: The PowerShell installer shall print the pids and the `Stop-Process` command, end no process and continue with the rename.
- REQ-10: When the first moai on PATH is the Go generation, `moai update` shall show a step with the Go moai path, the pids that run it and the name it would be moved to, and write nothing in the preview. · failure: none — a preview writes nothing
- REQ-11: When `moai update` runs with `--confirm-go-aside` and the token equals the preview's, it shall apply REQ-2 to REQ-6 and then move the Go moai to `moai.v3-backup-<UTC>` by the rules of SPEC-20261207-install-go-aside (REQ-2 to REQ-6).
- REQ-12 (REQ-11): IF the token differs from the preview's, THEN `moai update` shall apply nothing of this step and name the new preview.
- REQ-13: `moai update` shall not apply this step by a plain yes at its terminal question, only by `--confirm-go-aside`.
- REQ-14: When the `moai update --json` preview has a home-folder clean-up step with an `apply_flag`, the installer shall show that step and its backup folder in the question that asks about the skill and the agents. · failure: none — it only prints
- REQ-15: When the person answers yes at a terminal or the run has --yes and the preview has the clean-up step, the installer shall apply `--confirm-home <token>` first, read the preview again and then confirm the new `plan_digest`.
- REQ-16 (REQ-15): IF the clean-up fails or the second preview names no plan, THEN the installer shall stop there, say what was changed and print the `moai update` commands.
- REQ-17: When the person declines, or there is no terminal to ask at and no --yes, the installer shall change nothing in the home state folder and print `moai update` and `moai update --confirm-home <token>`. · failure: none — it only prints
- REQ-18: The PowerShell installer shall follow REQ-14 to REQ-17.

## Acceptance

- AC-1 (REQ-1, REQ-2): 설치 스크립트가 `--yes` 로 돌고 PATH 의 첫 `moai` 가 v3 이고 그 파일로 돌고 있는 가짜 v3 프로세스가 있으면, 질문 줄에 그 pid 가 나오고, 프로세스가 끝나고, v3 파일이 `moai.v3-backup-<UTC>` 로 남아요(바이트 동일). · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_running_go_moai_is_stopped_with_term_and_moved_aside)'`
- AC-2 (REQ-2): 터미널에서 `y` 를 답해도 같은 결과예요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_answer_yes_stops_the_running_go_moai_and_moves_it)'`
- AC-3 (REQ-7): 거절, 터미널 없음에 `--yes` 없음, 쓰기 권한 없음이면 프로세스는 계속 돌고 파일은 그대로예요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(no_consent_leaves_the_running_go_moai_alone)'`
- AC-4 (REQ-3, REQ-6): `SIGTERM` 을 무시하는 가짜 프로세스는 10초 뒤에도 남고, 설치 스크립트는 다른 신호를 보내지 않고 pid 를 출력하고 이름 바꾸기를 이어요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_process_that_ignores_term_is_listed_and_never_killed)'`
- AC-5 (REQ-4): 다른 폴더의 같은 이름 프로세스, 이름만 같은 프로세스, 설치 스크립트의 부모는 신호를 받지 않아요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(only_the_process_of_that_file_gets_the_signal)'`
- AC-6 (REQ-5): 목록을 읽은 뒤 pid 가 다른 프로그램으로 바뀐 경우를 흉내 내면 그 pid 는 건너뛰어요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_pid_that_changed_program_is_skipped)'`
- AC-7 (REQ-8): 프로세스 목록을 읽을 수 없으면 한 줄로 알리고 신호 없이 이름만 바꿔요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_unreadable_process_list_moves_without_a_signal)'`
- AC-8 (REQ-9): `install.ps1` 이 pid 와 `Stop-Process` 명령을 출력하고 프로세스를 종료하지 않아요. 텍스트와 이 Mac 의 `pwsh` 로 확인하고 Windows 결과는 주장하지 않아요(not_verified). · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(the_ps1_installer_lists_pids_and_ends_nothing)'`
- AC-9 (REQ-10): `moai update` 미리 보기가 v3 경로, pid 목록, 옮길 이름을 보여 주고 아무것도 쓰지 않아요. · verify: `cargo nextest run --offline --locked --test update_go_aside -E 'test(the_preview_names_the_go_moai_its_pids_and_the_new_name)'`
- AC-10 (REQ-11): `--confirm-go-aside` 로 돌린 `moai update` 가 가짜 v3 프로세스를 끝내고 파일을 백업 이름으로 옮겨요. · verify: `cargo nextest run --offline --locked --test update_go_aside -E 'test(the_confirmed_run_stops_and_moves_the_go_moai)'`
- AC-11 (REQ-12, REQ-13): 다른 토큰이나 터미널의 일반 예 답으로는 아무것도 적용되지 않아요. · verify: `cargo nextest run --offline --locked --test update_go_aside -E 'test(a_wrong_token_or_a_plain_yes_applies_nothing)'`
- AC-12 (REQ-6): `src/update/go_aside.rs` 와 설치 스크립트의 어디에도 `SIGKILL`, `kill -9`, `-KILL` 이 없어요. · verify: `cargo nextest run --offline --locked --test update_go_aside -E 'test(no_kill_signal_is_sent_anywhere)'`
- AC-14 (REQ-14, REQ-15): 가짜 `moai update --json` 미리 보기에 홈 상태 폴더 정리 단계가 있고 `--yes` 로 돌면, 질문 줄에 그 단계와 백업 위치가 나오고 `--confirm-home <토큰>` 이 먼저 불린 뒤 미리 보기를 다시 읽어 새 digest 로 `--confirm` 이 불려요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_home_cleanup_step_is_confirmed_before_the_plan)'`
- AC-15 (REQ-15): 터미널에서 `y` 를 답해도 같은 순서예요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_answer_yes_confirms_the_home_cleanup_first)'`
- AC-16 (REQ-16): 정리가 실패하면 `--confirm` 을 부르지 않고 바뀐 것과 명령을 말해요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_failed_home_cleanup_stops_before_the_plan)'`
- AC-17 (REQ-17): 거절하거나 터미널도 `--yes` 도 없으면 `--confirm-home` 도 `--confirm` 도 부르지 않고 두 명령만 출력해요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(no_consent_leaves_home_alone_and_prints_both_commands)'`
- AC-18 (REQ-18): `install.ps1` 이 같은 순서와 문장을 가져요. 텍스트와 이 Mac 의 `pwsh` 로 확인하고 Windows 결과는 주장하지 않아요(not_verified). · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(the_ps1_installer_confirms_the_home_cleanup_first)'`
- AC-13: 앞선 SPEC 의 설치 스크립트 테스트와 기존 `moai update` 테스트가 그대로 통과해요. · verify: `cargo nextest run --offline --locked --test install_script_cli --test update_switch_layer`

## Scope

- write: `.moai/specs/SPEC-20261207-v3-stop-and-update-aside/spec.md`
- write: `install/install.sh`
- write: `install/install.ps1`
- write: `install/README.md`
- write: `tests/install_script_cli.rs`
- write: `src/update/go_aside.rs` (new)
- write: `tests/update_go_aside.rs` (new)
- write: `src/update.rs` (the layer and its token)
- write: `src/update_tux.rs` (the preview text)
- write: `src/main.rs`, `src/help.rs` (the `--confirm-go-aside` option, when the shared-file rules allow; otherwise through `card line-lease`)
- read-only: `src/install.rs`, `src/ops/install_inspect.rs`, `src/worktree_gc.rs` (its `lsof` scan is the precedent)
- forbidden: `CLAUDE.md`

SPEC 이 승인되면 코드 경로는 `moai card scope` 로 넓혀요. 공유 파일(`shared_files`)과 tier 2 바닥 경로는 그 자리에서 다시 읽고 `card line-lease` 로 써요.

## Plan

1. 위험 경로부터 만들어요. 일회용 임시 HOME 에서 가짜 v3 실행 파일(진짜 실행 파일의 복사본이어야 해요: 스크립트는 실행 파일이 인터프리터라서 맞지 않아요)을 돌려 두고, 프로세스 식별 방법을 이 Mac 에서 직접 확인해요. 후보는 Linux 의 `/proc/<pid>/exe`, macOS 의 `lsof -F` 의 `txt` 항목, `ps` 의 실행 경로예요. 확인하기 전에는 어느 것이 되는지 주장하지 않아요(unverified).
2. `tests/install_script_cli.rs` 에 AC-1 ~ AC-8 의 테스트를 먼저 쓰고 지금 스크립트에서 실패하는 것을 확인해요.
3. `install.sh` 에 `go_pids`(식별), `go_stop`(SIGTERM, 10초, 남은 pid 출력)을 더하고 질문 문장을 바꿔요. `install.ps1` 은 pid 와 `Stop-Process` 명령 출력만 더해요.
4. `tests/update_go_aside.rs` 에 AC-9 ~ AC-12 를 먼저 쓰고, `src/update/go_aside.rs` 에 층(미리 보기, 토큰, 적용)을 `src/update/switch.rs` 의 모양대로 만들어요. 스크립트와 같은 이름 규칙과 식별 규칙을 써요.
5. `install/README.md` 를 고쳐요.
5-1. (revision 2) `tests/install_script_cli.rs` 의 가짜 `moai` 가 `update --json` 미리 보기에 `home` 부분을 돌려주게 하고 AC-14 ~ AC-18 의 테스트를 먼저 써서 실패하는 것을 확인해요. 그다음 `install.sh` 의 `install_skill` 이 `home.apply_flag` 를 읽고, 질문에 그 내용을 더하고, `--confirm-home` 을 먼저 부르고, 미리 보기를 다시 읽게 해요. `install.ps1` 도 같아요. v3 의 질문과 종료는 D-10 에 따라 스킬 단계 앞으로 옮기고, 이름 바꾸기는 마지막에 남겨요.
6. 위험 경로를 일회용 임시 HOME 에서 직접 돌리고(진짜 HOME 의 `moai` 와 실제 프로세스는 건드리지 않아요) 뮤턴트를 돌려요.

## Risks

- 프로세스 종료는 되돌릴 수 없어요. v3 가 파일을 쓰는 중이면 쓰던 일이 끊겨요. SIGTERM 은 정리할 기회를 주지만 v3 가 그 신호를 어떻게 다루는지 이 SPEC 은 확인하지 못했어요(unverified). 그래서 묻고, pid 를 보여 주고, SIGKILL 을 쓰지 않아요.
- 설치 스크립트를 v3 `moai` 에서 띄운 경우(예: v3 의 업데이트 명령이 이 스크립트를 실행)에는 그 v3 가 스크립트의 조상이라 건드리지 않아요(REQ-4). 조상을 찾지 못하면 신호를 보내지 않고 pid 만 보여 줘요.
- pid 는 재사용될 수 있어요. 목록을 읽고 신호를 보내기까지 틈이 있어서 REQ-5 가 신호 직전에 다시 읽어요. 그래도 틈이 0 은 아니에요.
- `lsof` 는 부하가 큰 Mac 에서 0.7초에서 6초 걸려요(`src/worktree_gc.rs` 가 같은 사실을 적어요). 시간 제한이 필요해요.
- Windows 는 이 Mac 에서 실행하지 못해요. `Stop-Process` 는 즉시 끝내는 동작이라 SIGTERM 과 같지 않아서 기본은 끝내지 않기예요(D-4).
- 순서(revision 3): 지금 설치 스크립트는 스킬과 에이전트 단계를 먼저 하고 PATH 의 v3 단계를 마지막에 해요. `~/.moai` 정리는 Go 세션이 아직 돌고 있으면 미리 보기가 막을 수 있어요(`src/home_write.rs` 안내). 그래서 질문은 스킬 단계 앞으로 옮기고, 예이면 돌고 있는 v3 를 그 자리에서 먼저 종료해요. 이름 바꾸기는 마지막에 남아요(D-10). 그 사이 새 v3 프로세스가 시작되면 정리가 한 번 더 막힐 수 있고, 그때는 명령만 남아요.
- `~/.moai` 정리는 옮기는 일이에요(백업 폴더로 이동, 지우지 않아요). 되돌림은 `moai update` 가 알려 주는 방식을 따라요. 이 SPEC 은 그 방식을 확인하지 않았어요(unverified).
- 실제 `moai update` 가 Go 세대 `~/.moai` 에서 미리 보기에 `home` 부분과 `--confirm-home` 을 내는지는 이 Mac 의 일회용 HOME 에서 직접 돌려 확인해요. 확인하기 전에는 가짜 미리 보기로만 테스트해요.
- 같은 일을 셸, PowerShell, Rust 세 곳에서 해서 규칙이 어긋날 수 있어요. AC 가 같은 시나리오를 세 곳에서 확인해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 프로세스 종료와 이름 바꾸기는 같은 질문 하나로 물어요. `--yes` 는 동의예요 (대안: 질문을 둘로 나눔) | 리더 제안 기본값이에요. 사용자는 '종료하고 진행'을 지시했어요(카드 본문). 레인은 사용자의 선택을 직접 보지 않았어요 | 질문을 나눔 |
| D-2 | 신호는 SIGTERM 만, 프로세스마다 한 번, 10초 기다리고, 남으면 pid 를 출력해요. SIGKILL 은 쓰지 않아요 (대안: 남으면 SIGKILL) | 리더 제안 기본값이에요. 강제 종료는 v3 의 쓰기를 끊을 수 있어요 | 해당 없음 |
| D-3 | 대상은 실행 파일이 그 v3 파일(링크는 실제 파일)과 같은 프로세스, 현재 사용자의 것, 설치 스크립트 자신과 조상이 아닌 것만이에요 (대안: 이름이 `moai` 인 전부) | 다른 `moai`(v4, 다른 폴더의 v3)를 건드리지 않아요. 카드 기준 3 이에요 | 해당 없음 |
| D-4 | Windows 는 프로세스를 끝내지 않고 pid 와 `Stop-Process` 명령만 보여 줘요. 이름은 바꿔요 (대안: `Stop-Process` 로 끝냄) | PowerShell 에는 SIGTERM 에 해당하는 신호가 없고 `Stop-Process` 는 즉시 끝내요. 실행 중인 `.exe` 의 이름 바꾸기는 되므로 진행에 지장이 없어요. 사용자에게 확인이 필요해요: 이 결정은 레인의 제안이고 리더의 기본값에 없던 것이에요 | `Stop-Process` 로 바꿈 |
| D-5 | 남은 프로세스가 있어도 이름 바꾸기는 해요 (대안: 남으면 멈춤) | 실행 중인 파일도 이름은 바꿀 수 있어요(카드 본문). 남은 프로세스는 옮겨진 파일로 계속 돌아요 | 남으면 멈춤 |
| D-6 | `moai update` 의 새 단계는 `--confirm-go-aside <토큰>` 으로만 적용해요. 터미널의 일반 예 답은 적용하지 않아요 (대안: 일반 예 답도 적용) | 프로세스 종료는 되돌릴 수 없어요. `--confirm-switch` 가 같은 이유로 같은 규칙을 써요(`src/update/switch.rs`) | 일반 예 답도 허용 |
| D-7 | 이름 규칙, 쓰기 권한, 이미 있는 이름, 링크는 SPEC-20261207-install-go-aside 의 규칙을 그대로 써요 (대안: 새 규칙) | 두 경로가 같은 이름을 만들어요 | 해당 없음 |
| D-9 | (revision 2) 설치 스크립트는 미리 보기에 `~/.moai` 정리 단계가 있으면 스킬·에이전트와 같은 질문 하나에 그 내용과 백업 위치를 보여 주고, 예이면 `--confirm-home <토큰>` 을 먼저 적용한 뒤 미리 보기를 다시 읽어 `--confirm` 을 적용해요 (대안: 정리를 따로 한 번 더 물음) | 리더가 전한 사용자 지시예요('v3 가 있으면 v4 새로 설치 때 마이그레이션이 자동으로'). 레인은 그 지시를 직접 듣지 않았어요. `src/home_write.rs` 의 안내가 같은 순서를 사람에게 시켜요 | 질문을 나눔 |
| D-10 | (revision 3) 실행 중인 v3 의 종료를 스킬·에이전트 설치와 `~/.moai` 정리 앞으로 옮겨요. 질문은 여전히 하나이고 그 앞 자리에서 한 번 물어요. 예이면 그 자리에서 pid 들에게 SIGTERM 을 보내고, 이름 바꾸기는 그대로 마지막에 해요 (대안: 순서를 바꾸지 않고 정리가 막히면 명령만 남김) | 사용자가 골랐어요(결정 로그 69, 리더 전달; 레인은 그 선택을 직접 보지 않았어요). 돌고 있는 Go 세션이 정리를 막을 수 있어서(`src/home_write.rs` 안내) 먼저 끝내면 같은 실행에서 정리가 돼요 | 이름 바꾸기와 종료를 다시 마지막으로 옮김 |
| D-8 | 프로세스 식별은 먼저 이 Mac 에서 되는 방법을 확인한 뒤 정해요 (대안: lsof 로 고정) | 스크립트 실행 파일은 인터프리터라서 식별 방법이 맞는지 확인하기 전에는 주장하지 않아요 | 해당 없음 |

## Interview

- Q1: 이 작업을 왜 열었나요? → A: 사용자가 2026-12-07 23:5x KST 에 '설치·업데이트 때 v3 가 돌고 있으면 종료하고 진행해요. 백업을 받아 정리한 뒤 v4 로 설치해요'라고 지시했어요(카드 본문, 결정 로그 65, 리더 전달). 레인은 그 말을 직접 듣지 않았어요.
- Q2: 종료 방식은 누가 정했나요? → A: 리더 제안 기본값이에요(같은 질문 안에서, 그 v3 파일 경로로 돈 프로세스에만 SIGTERM, 10초 대기, SIGKILL 없음, 남으면 pid 출력). 사용자가 고른 것이 아니에요. 승인 질문에서 사용자가 고르게 해요.
- Q3: 열린 질문 → A: D-4(Windows 에서 종료하지 않기), D-5(남아도 이름 바꾸기)는 레인이 덧붙인 제안이에요. 승인 질문에 따로 보여 줘야 해요.

- Q4: revision 2 는 왜 생겼나요? → A: 사용자가 같은 날 밤에 'v3 가 있는 머신에서 v4 를 새로 설치하면 마이그레이션이 자동으로 되게 해요'라고 지시했어요(결정 로그 66 뒤, 리더 전달). 레인은 그 말을 직접 듣지 않았어요. revision 1 은 사용자가 승인했고(노트 13491, 결정 로그 66, digest sha256:4dd627292826f169a1ec5a2be9abc49d0b1e815d0f24e397b8c3cf5f4b89d267) 이번 revision 은 새 승인이 필요해요.
- Q5: 단계 순서는 누가 정했나요? → A: 사용자가 'v3 종료를 먼저'를 골랐다고 리더가 전했어요(결정 로그 69). D-10 이 그 선택이에요. 레인은 그 선택을 직접 보지 않았어요.

## Result

revision 3 구현 결과예요(2026-12-08, 이 Mac의 macOS, 테스트는 `cargo test --offline --locked` 이름 지정 실행이에요. verify 줄의 nextest 대신 같은 이름의 테스트를 cargo test 로 돌렸어요). 로그는 작업 트리의 `target/c857/` 에 있고 카드 노트에 요약을 남겨요.

- AC-1: met · `a_running_go_moai_is_stopped_with_term_and_moved_aside` 통과(`install_script_cli` 63개 전체 ok, 같은 파일의 이전 실행도 ok).
- AC-2: met · `an_answer_yes_stops_the_running_go_moai_and_moves_it` 통과(터미널에서 `y`, 종료 신호 15).
- AC-3: met · `no_consent_leaves_the_running_go_moai_alone` 통과. 뮤턴트(동의 확인 제거)로 실패(exit 101)를 확인했어요.
- AC-4: met · `a_process_that_ignores_term_is_listed_and_never_killed` 통과. 뮤턴트(`kill -TERM` 을 `-KILL` 로)로 실패(exit 101)를 확인했어요.
- AC-5: partly met · `only_the_process_of_that_file_gets_the_signal` 통과(다른 폴더의 같은 이름 프로세스와 `sleep` 은 계속 돌고 목록에도 없어요). 뮤턴트(이름 `moai` 로 고르기)로 실패(exit 101)를 확인했어요. 설치 스크립트의 부모 프로세스를 빼는 일은 테스트가 없어요(not_run, 코드는 `go_ancestors` 가 해요).
- AC-6: met · `a_pid_that_changed_program_is_skipped` 통과. 뮤턴트(재확인 제거)로 실패(exit 101)를 확인했어요.
- AC-7: met · `an_unreadable_process_list_moves_without_a_signal` 통과. 뮤턴트(lsof 실패를 알아채지 않기)로 실패(exit 101)를 확인했어요.
- AC-8: met on pwsh, Windows not_verified · `the_ps1_installer_lists_pids_and_ends_nothing` 통과(이 Mac 의 pwsh, 텍스트에 강제 종료 없음). Windows 결과는 주장하지 않아요.
- AC-9: met · `the_preview_names_the_go_moai_its_pids_and_the_new_name` 통과(`update_go_aside` 8개 전체 ok).
- AC-10: met · `the_confirmed_run_stops_and_moves_the_go_moai` 통과. 실제 바이너리로 일회용 폴더의 가짜 Go `moai` 에 맞는 토큰을 줘서 `moai.v3-backup-<UTC>` 로 옮겨지고 내용이 그대로인 것도 읽었어요(프로세스 없음).
- AC-11: met · `a_wrong_token_or_a_plain_yes_applies_nothing` 통과. 뮤턴트(토큰 확인 두 곳 제거)로 실패했어요(update 뮤턴트 세 개를 한 번에 돌린 실행, exit 101, 실패한 테스트는 예상한 다섯 개예요). 실제 바이너리도 틀린 토큰과 다른 확인 플래그와의 결합을 거절하고 파일을 그대로 뒀어요.
- AC-12: met · `no_kill_signal_is_sent_anywhere` 통과. 뮤턴트(`libc::SIGKILL`)로 실패했어요(같은 update 뮤턴트 실행).
- AC-13: met · `install_script_cli` 63개와 `update_switch_layer` 18개, `update_switch_cli` 22개, `home_write_scan` 37개, `update_tux_golden` 27개 등 영향받을 수 있는 9개 파일이 통과했어요. 카드 체크(넓은 세트)는 병목 수정이 랜딩된 뒤에 따로 돌리고 그 결과는 카드 노트에 있어요.
- AC-14: met · `a_home_cleanup_step_is_confirmed_before_the_plan` 통과(호출 순서 `update --json`, `--confirm-home`, `update --json`, `--confirm <새 digest>`).
- AC-15: met · `an_answer_yes_confirms_the_home_cleanup_first` 통과.
- AC-16: met · `a_failed_home_cleanup_stops_before_the_plan` 통과. 뮤턴트(실패 뒤 계속)로 실패(exit 101)를 확인했어요.
- AC-17: met · `no_consent_leaves_home_alone_and_prints_both_commands` 통과. 뮤턴트(동의 없이 계속)로 실패(exit 101)를 확인했어요.
- AC-18: met on pwsh, Windows not_verified · `the_ps1_installer_confirms_the_home_cleanup_first` 통과(이 Mac 의 pwsh).

알려진 한계: 가짜 `moai update` 미리 보기로만 홈 정리 순서를 테스트했고, 실제 `moai update` 가 Go 세대 홈에서 `home` 부분과 `--confirm-home` 을 내는지는 이 구현에서 직접 돌려 보지 않았어요(unverified, `src/update_home.rs` 코드만 읽었어요). 실제 Go 세션이 돌고 있는 상태에서 `lsof` 로 읽는 경로는 가짜 v3 프로세스로만 확인했어요. Linux 의 `/proc/<pid>/exe` 경로와 Windows 는 이 Mac 에서 확인하지 못했어요. `moai update` 쪽 pid 재확인(`still_runs`)은 테스트가 없어요(설치 스크립트 쪽 `a_pid_that_changed_program_is_skipped` 만 있어요). 개발 빌드에는 스킬 패키지가 없어 `moai update --json` 미리 보기 전체는 이 빌드로 돌려 보지 못했고, 미리 보기는 라이브러리 테스트로 확인했어요.
