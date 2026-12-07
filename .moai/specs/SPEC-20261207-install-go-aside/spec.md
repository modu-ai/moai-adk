---
id: SPEC-20261207-install-go-aside
title: "새로 설치할 때 PATH 앞의 v3 moai를 확인받고 백업 이름으로 옮겨요"
status: approved
revision: 1
created: 2026-12-07
approval:
  by: user
  at: 2026-12-07
  basis: "리더 USER-DECISION 노트 13463(2026-12-07, 결정 로그 55): 사용자가 리더 채팅의 질문에 '승인 (Recommended)'을 골랐어요. 리더가 head 0b663c8d7c 에서 moai spec show 로 직접 읽은 approval_digest 를 노트가 이름으로 적었고 아래 digest 와 같아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었어요."
  digest: "sha256:2ca9c6e4a6d3eca536d2f25d14f57ad8de7f0d3351c8154a5cc9aad94a39512b"
---

# 새로 설치할 때 PATH 앞의 v3 moai를 확인받고 백업 이름으로 옮겨요

## Intent

v3(Go 세대) 사용자가 업데이트하지 않고 v4 설치 스크립트를 새로 돌리면, 지금 스크립트는 경고 한 줄과 `moai update` 미리 보기 명령만 보여 줘요(`install/install.sh` 의 `finish`, `install/install.ps1` 의 끝 부분). v3 `moai` 가 PATH 앞에 그대로 남아서 설치가 끝난 뒤에도 `moai` 를 치면 v3 가 실행되고, 사용자는 v4 를 설치한 것을 알아채지 못해요(사용자가 2026-12-07 에 직접 지적했고, 결정 로그 54 에서 '확인 받고 백업으로 옮기기'를 골랐어요). 이 SPEC 은 설치 스크립트가 그 v3 파일을 보여 주고, 한 번 묻고, 지우지 않고 같은 폴더에서 백업 이름으로 옮기도록 해요.

## Docs

`install.sh` 와 `install.ps1` 은 새 v4 를 설치하고 링크한 다음, PATH 에서 가장 먼저 잡히는 `moai` 가 v3 이면 그 경로(링크면 가리키는 실제 파일도)를 보여 주고 한 번 물어요. 터미널에서 `y` 또는 `yes` 를 답하거나 `--yes` 를 주면 그 파일을 같은 폴더에서 `moai.v3-backup-<UTC>` 로 이름만 바꿔요(Windows 는 `moai.v3-backup-<UTC>.exe`). 파일은 지우지 않고 바이트도 그대로예요. 되돌리는 `mv` 명령을 한 줄로 보여 줘요. 거절하거나, 물을 터미널도 `--yes` 도 없거나, 그 폴더에 쓸 권한이 없으면 아무것도 바꾸지 않고 정확한 `mv` 명령만 보여 줘요. 스크립트는 `sudo` 를 쓰지 않아요. 예를 들어 `/usr/local/bin/moai` 가 v3 이면 `/usr/local/bin/moai.v3-backup-20261207T110000Z` 가 돼요. 그 뒤 설치한 v4 가 PATH 에서 먼저 잡히는지 알려 주고, 아니면 PATH 에 더할 줄을 정확히 보여 준 다음 `moai update` 미리 보기로 v3 의 상태 이전을 이어서 안내해요.

## Non-goals

- v3 의 `~/.moai` 와 프로젝트 `.moai` 를 옮기는 일은 `moai update` 가 하는 일이라 이 SPEC 이 바꾸지 않아요.
- PATH 를 고치거나 셸 설정 파일을 쓰지 않아요. 줄만 보여 줘요.
- 첫 `moai` 가 v3 가 아닌 경우(`unknown`, 저장소 안의 파일, 이 세대)는 지금처럼 건드리지 않아요.
- v3 의 다른 파일(설정, 훅, 플러그인)은 건드리지 않아요.
- README 와 docs-site 의 이전 문서는 별도 문서 작업이 맡아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the first moai on PATH is the Go generation, the installer shall print that PATH entry and, when it is a link, the file it leads to. · failure: none — printing a path cannot fail the install
- REQ-2: When the first moai on PATH is the Go generation and the person answers yes at a terminal or the run has --yes, the installer shall rename that PATH entry inside its own folder to `moai.v3-backup-<UTC>`.
- REQ-3 (REQ-2): IF the folder is not writable, the backup name already exists or the rename fails, THEN the installer shall change nothing and print the exact `mv` command.
- REQ-4: When the person declines or there is no terminal to ask at and no --yes, the installer shall change nothing and print the exact `mv` command. · failure: none — it only prints
- REQ-5: The installer shall never run sudo, delete a file of the Go edition or change its bytes.
- REQ-6: When the rename is done, the installer shall print the one-line command that undoes it. · failure: none — it only prints
- REQ-7: After the install, the installer shall say whether the installed moai is the first moai on PATH and, when it is not, print the exact PATH line that puts it first.
- REQ-8: When the first moai on PATH was the Go generation, the installer shall name the `moai update` preview that continues the move of the Go state. · failure: none — it only prints
- REQ-9: The PowerShell installer shall follow REQ-1 to REQ-8 with the file name `moai.v3-backup-<UTC>.exe`.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-5, REQ-6, REQ-7, REQ-8): `--yes` 로 돌린 설치 뒤 v3 파일이 `moai.v3-backup-<UTC>` 로 남고 바이트가 같아요. 설치한 v4 가 PATH 에서 먼저 잡혀요. 출력에 v3 경로, 되돌리는 `mv` 명령, `moai update` 안내가 있어요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(go_moai_first_on_path_is_moved_aside_with_yes)'`
- AC-2 (REQ-2, REQ-6): 터미널에서 `y` 를 답해도 같은 결과예요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_answer_yes_at_a_terminal_moves_the_go_moai_aside)'`
- AC-3 (REQ-4, REQ-5): 터미널에서 거절하면 v3 파일이 바이트까지 그대로이고 `mv` 명령과 PATH 줄만 출력돼요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_declined_question_changes_nothing_and_prints_the_command)'`
- AC-4 (REQ-4, REQ-5): 터미널이 없고 `--yes` 도 없으면 묻지 않고 같은 출력만 나와요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(no_terminal_and_no_yes_changes_nothing_and_prints_the_command)'`
- AC-5 (REQ-3, REQ-5): 쓰기 권한이 없는 폴더의 v3 는 `--yes` 여도 그대로이고 `mv` 명령만 출력돼요. 백업 이름이 이미 있어도 덮어쓰지 않아요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_folder_that_cannot_be_written_gets_the_command_only) | test(an_existing_backup_name_is_never_overwritten)'`
- AC-6 (REQ-1, REQ-2): PATH 의 `moai` 가 링크이면 링크를 옮기고 가리키는 실제 파일은 그대로예요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(a_go_moai_behind_a_link_moves_the_link_and_keeps_the_file)'`
- AC-7 (REQ-7): v4 링크 폴더가 PATH 에 없으면 PATH 줄을 정확히 보여 줘요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(the_path_line_is_shown_when_the_installed_moai_is_not_first)'`
- AC-8 (REQ-9): `install.ps1` 이 같은 흐름과 이름 규칙을 가져요. 텍스트만 확인하고 Windows 에서 돌린 결과는 주장하지 않아요(not_verified). · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(the_ps1_installer_has_the_same_go_aside_flow_in_text)'`
- AC-9 (REQ-5): 기존 설치 스크립트 테스트가 그대로 통과해요. · verify: `cargo nextest run --offline --locked --test install_script_cli`

## Scope

- write: `install/install.sh`
- write: `install/install.ps1`
- write: `install/README.md`
- write: `tests/install_script_cli.rs`
- write: `.moai/specs/SPEC-20261207-install-go-aside/spec.md`
- read-only: `src/install.rs`
- forbidden: `CLAUDE.md`

## Plan

1. `tests/install_script_cli.rs` 의 가짜 `moai` 가 `install-inspect` 에서 첫 `moai` 의 경로를 돌려주게 고치고(지금은 `null`), 위 테스트들을 먼저 써서 지금 스크립트에서 실패하는 것을 확인해요.
2. `install.sh` 에서 `inspect` 가 `path_first_moai` 의 경로를 읽고, `finish` 앞에 한 단계를 더해요. 그 단계는 경로를 보여 주고, 묻고(`ask_line` 과 `answer_source`), 쓰기 가능을 확인하고, `mv` 로 이름만 바꾸고, 되돌리는 명령과 PATH 확인을 출력해요.
3. `install.ps1` 에 같은 단계를 더해요(`Read-Answer`, `Move-Item`).
4. `install/README.md` 의 8번 항목과 `--yes` 설명을 고쳐요.
5. 일회용 임시 HOME 에서 가짜 v3 로 위험 경로(이름 바꾸기)를 직접 돌려요. 실제 HOME 의 `moai` 는 건드리지 않아요.

## Risks

- 이름 바꾸기는 되돌릴 수 있지만 v3 를 쓰던 사용자는 `moai` 가 갑자기 v4 가 돼요. 그래서 묻고, 기본은 아니요이고, 되돌리는 명령을 보여 줘요.
- 링크 폴더(`<state home>/path`)가 PATH 에 없으면 v3 를 옮긴 뒤 `moai` 가 한동안 없어요. 질문 문장에 그 사실과 PATH 줄을 먼저 보여 줘요.
- 첫 `moai` 가 `/usr/local/bin` 처럼 root 소유 폴더에 있으면 쓰기 권한이 없어서 명령만 출력해요. `sudo` 를 쓰지 않아요(D-4).
- Windows 는 이 Mac 에서 실행하지 못해요. 실행 중인 `moai.exe` 의 이름 바꾸기와 PowerShell 의 분기는 텍스트만 확인해요.
- 설치 도중에 PATH 의 `moai` 가 바뀌는 경우(다른 프로세스)는 막지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 옮기기 전에 한 번 묻고 `--yes` 는 동의로 봐요. 터미널이 없고 `--yes` 도 없으면 묻지 않고 명령만 출력해요 (대안: 묻지 않고 옮기기) | 사용자가 '확인 받고 백업으로 옮기기'를 골랐어요(결정 로그 54). 스킬 설치 질문과 같은 규칙이라 사용자가 이미 아는 방식이에요 | 질문을 없애고 명령만 출력 |
| D-2 | 이름을 바꾸는 것은 PATH 에서 가장 먼저 잡히는 항목 자체예요. 링크이면 링크를 옮기고 실제 파일은 그대로 둬요 (대안: 링크가 가리키는 실제 파일을 옮기기) | 패키지 관리자가 가진 실제 파일을 건드리지 않고, 같은 폴더에서 이름만 바꾸면 되돌리기가 `mv` 한 줄이에요. 보여 주는 경로는 둘 다예요 | 실제 파일을 옮김 |
| D-3 | 첫 `moai` 가 Go 세대(`generation: go`)일 때만 해요 (대안: 알 수 없는 것도) | `unknown` 은 이 세대의 다른 도구일 수 있어서 지금처럼 건드리지 않아요 | 해당 없음 |
| D-4 | `sudo` 를 쓰지 않고 권한을 바꾸지도 않아요. 쓰기 권한이 없으면 `mv` 명령만 출력해요 | 설치 스크립트는 권한을 올리지 않는다는 원칙이에요. 사용자가 필요한 권한으로 직접 실행해요 | 해당 없음 |
| D-5 | 이름 바꾸기는 v4 를 놓고 링크한 뒤에, 마지막 안내 앞에서 해요 | 설치가 중간에 실패하면 v3 는 그대로이고, `moai` 가 비는 시간이 없어요 | 설치 앞으로 옮김 |
| D-6 | 백업 이름은 `moai.v3-backup-<UTC>`, UTC 는 `YYYYMMDDTHHMMSSZ` 예요. 같은 이름이 있으면 덮어쓰지 않아요 | 지우지 않는다는 규칙이고, 이름만 보고 언제 옮겼는지 알아요 | 해당 없음 |
| D-7 | Windows 는 `moai.exe` 를 `moai.v3-backup-<UTC>.exe` 로 바꿔요 | 같은 흐름이고 확장자만 지켜요. 실행 결과는 Mac 에서 주장하지 않아요 | 해당 없음 |

## Interview

- Q1: 이 작업을 왜 열었나요? → A: 사용자가 2026-12-07 에 'v3 사용자가 업데이트하지 않고 신규로 v4 설치할 때의 시나리오가 없다'고 지적했어요(결정 로그 54, 리더 전달).
- Q2: 어떻게 처리하기로 했나요? → A: 사용자가 '확인 받고 백업으로 옮기기'를 골랐어요(결정 로그 54). 레인은 그 선택을 직접 보지 않았고 리더가 전한 내용을 옮겨 적었어요.
- Q3: 이번 배포에 넣나요? → A: 리더가 넣기로 했다고 전했어요. 위험 경로 실행은 일회용 임시 HOME 에서만 하라고 했어요.

## Result

구현이 끝났고 카드 체크 결과는 아래 "카드 체크" 줄이 정해요. 확인한 머리 커밋은 이 문서를 고치기 전의 `0bc57485877d` 예요.

- AC-1: met · `go_moai_first_on_path_is_moved_aside_with_yes` 통과(백업 바이트 동일, 설치한 v4 가 먼저 잡힘, 되돌리는 명령과 `moai update` 안내 출력), `target/c852/green3.out`.
- AC-2: met · `an_answer_yes_at_a_terminal_moves_the_go_moai_aside` 통과(가짜 터미널에서 `[y/N] ` 에 `y`).
- AC-3: met · `a_declined_question_changes_nothing_and_prints_the_command` 통과(v3 바이트 그대로, `mv` 명령과 PATH 줄만 출력).
- AC-4: met · `no_terminal_and_no_yes_changes_nothing_and_prints_the_command` 통과(묻지 않고 같은 출력).
- AC-5: met · `a_folder_that_cannot_be_written_gets_the_command_only` 와 `an_existing_backup_name_is_never_overwritten` 통과.
- AC-6: met · `a_go_moai_behind_a_link_moves_the_link_and_keeps_the_file` 통과(링크만 옮기고 실제 파일은 그대로).
- AC-7: met · `the_path_line_is_shown_when_the_installed_moai_is_not_first` 통과.
- AC-8: met 텍스트 부분과 `pwsh` 실행 부분 · `the_ps1_installer_has_the_same_go_aside_flow_in_text` 와 이 Mac 의 `pwsh` 로 돌린 `the_ps1_installer_moves_a_go_moai_aside_under_pwsh_with_yes`, `the_ps1_installer_changes_nothing_under_pwsh_without_yes` 통과. Windows 에서 돌린 결과는 없어요: not_verified.
- AC-9: met · 카드 체크의 테스트 단계에서 `install_script_cli` 의 기존 테스트와 새 테스트가 모두 통과했어요(`target/check-affected-0bc57485877d/07-test.log`).
- 새 테스트는 모두 15개예요(셸 13개, `pwsh` 실행 2개; 텍스트 확인 1개는 셸 13개에 들어 있어요). 위 AC 줄에 없는 안전 조건도 고정해요: 셸이 처음 찾는 파일과 같은 파일만 옮김, 따옴표가 든 경로는 옮기지 않음, 링크 폴더의 Go `moai` 는 새 링크로 바뀜, Rust 가 먼저인 경우 아무것도 옮기지 않음.
- 뮤턴트(가드 하나씩 빼고 겨냥한 테스트가 실패하는지 확인, 모두 되돌림): 셸 일치 확인 → `a_file_that_is_not_the_moai_the_shell_finds_first_is_not_moved` 실패 exit 101, 따옴표 거절 → `a_path_with_a_quote_is_not_moved` 실패 exit 101, 나머지 여섯(쓰기 권한 확인, 백업 이름 중복 확인, 터미널 없음에서 동의, 거절을 동의로 처리, 후보 판정 범위, 이동 뒤 다시 링크)은 한 번에 적용해 여섯 테스트가 실패 exit 101, PowerShell 의 터미널 없음 동의 → `the_ps1_installer_changes_nothing_under_pwsh_without_yes` 실패 exit 101. 여섯을 한 번에 적용했기 때문에 가드와 테스트의 일대일 대응은 이름으로만 읽어요(`target/c852/mut1.out`, `mut2.out`, `mut3.out`, `ps1mut.out`).
- 위험 경로: 이름 바꾸기는 테스트마다 만든 일회용 임시 HOME 과 임시 PATH 폴더 안에서만 돌았어요(가짜 `moai`, 가짜 `date`). 실제 HOME 의 `moai` 는 읽지도 바꾸지도 않았어요. 권한 없는 폴더, 이미 있는 백업 이름, 링크, 따옴표 경로 경우도 같은 임시 폴더에서 돌았어요.
- 카드 체크: 첫 실행(head `3dac5087bf`)은 `test_scan` 에서 FAIL 이었고 원인은 제 테스트 헬퍼의 `.env_clear()` 였어요(`.clean_env()` 로 고침). 두 번째 실행(head `0bc57485877d`)은 3632개 중 3631개 통과, `heavy_slot_cli` 의 `a_slot_record_carries_the_wait_the_kind_and_the_hold_seconds` 한 개가 실패해 `result=FAIL` 이에요. 이 테스트는 제 변경과 겹치지 않고(`src/` 를 바꾸지 않음), 리더가 알려진 부하 민감 테스트로 C-854 에서 고친다고 전했어요. C-854 가 랜딩된 새 팁에서 한 번 더 돌려 모든 단계가 exit 0 이어야 랜딩해요: 아직 not_run.
- 한계: 설치 스크립트는 Windows 에서 돌리지 않았어요. 실제 사용자 HOME 에서의 설치도 돌리지 않았어요.
