---
id: SPEC-20261207-v3-reexec-self-install
title: "A v4 binary that the v3 moai update left outside a version folder settles itself into the state folder and takes over the install"
status: approved
revision: 1
created: 2026-12-07
branch: card/v3-reexec-self-install-20261207
approval: {by: user, at: 2026-12-07, basis: "리더의 USER-DECISION 노트와 결정 로그 67(2026-12-07 23:58 KST): 사용자가 리더 채팅의 선택 질문에서 '승인 (Recommended)'을 골랐어요(Q1 옛 경로의 v4 파일을 링크로 바꾸기, Q2 --moai-reexeced가 있을 때만). 승인 digest는 리더가 head d0ecd9c2e11f46d6d6663bd2f5805b49a6b7e6d5의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 head에서 같은 값을 다시 읽어 옮겨 적었어요.", digest: "sha256:0166d118ecf38fb319c9e79293ac80538fcdd4f8dff22af2cb4858a569c67663"}
---

# A v4 binary that the v3 moai update left outside a version folder settles itself into the state folder and takes over the install

## Intent

v3(Go) `moai update`가 v4 릴리스를 찾으면 자기 파일을 `<경로>.backup.<unix>`로 복사한 뒤 같은 경로에 v4 바이너리를 놓고 `moai --moai-reexeced update …`로 다시 실행해요(`moai-adk-go`의 `internal/cli/update_version.go:164-179`, `internal/cli/update.go:828-830`과 `:902`을 읽었어요). 그때 v4는 `~/.moai/versions/<버전>/bin/` 밖에서 돌고 옆에 `skills/moai`와 `agents`가 없어서, 지금은 설치 명령만 안내하고 멈춰요(`SPEC-20261207-upgrade-path-v3`의 D-4). 사용자 지시: v3 update 때 v4 실행 파일로 바꾸고, 백업해서 정리한 뒤, v4로 설치해요.

그래서 이 경우에는 v4가 스스로 `~/.moai` 버전 폴더에 자리를 잡아요. 내장 패키지(앞선 SPEC `SPEC-20261207-upgrade-path-v3`)가 이미 바이너리 안에 있으니 새 의존은 필요 없어요. 자신을 `versions/<버전>/bin/moai`에 복사하고, 내장 skills와 agents를 펼치고, 링크 `<state>/path/moai`를 만들거나 바꾸고, 옛 경로를 그 링크로 이어 놓은 뒤, 설치된 바이너리로 `update`를 이어서 마쳐요. 이 일은 v3가 넘겨주는 `--moai-reexeced` 첫 인자가 있을 때만 해요. 개발자가 `target/debug/moai`를 바로 돌리는 경우처럼 플래그가 없으면 지금처럼 설치 명령만 안내하고 아무것도 쓰지 않아요.

## Docs

- v3에서 올라오는 사용자: v3 `moai update`가 끝나면 `~/.moai/versions/<버전>/`에 v4 바이너리와 skills, agents가 생기고, 처음 쓰던 `moai` 경로는 그 설치로 이어져요(Windows는 파일 그대로 남아요). 이후 v4의 자동 업데이트가 같은 링크를 따라 새 버전을 올려요.
- v3가 만든 백업 `moai.backup.<unix>`는 지우지 않아요. 출력이 백업 경로와 v3로 되돌리는 명령을 보여 줘요.
- 쓸 수 없는 곳(링크, 쓰기 권한 없음, 디스크 오류)에서는 아무것도 바꾸지 않고 설치 명령 `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`를 안내해요.
- docs-site의 v3 업그레이드 설명 쪽은 이 SPEC이 랜딩된 뒤 같은 문구로 맞춰요(`docs-site`는 이 SPEC의 쓰기 범위 밖이고 docs 쪽 카드에서 해요).

## Non-goals

- 공식 v3 바이너리를 실행하는 실측. 이 프로젝트는 `moai-adk-go`의 바이너리를 실행하지 않아요. v3 쪽은 소스를 읽은 값과 임시 폴더의 v3 모델(옛 경로의 `moai`와 `moai.backup.<unix>`)로만 증명하고, 공식 v3 실행은 `not_run`이에요.
- 플래그 없는 실행(`moai update`, `target/debug/moai`)이 스스로 자리를 잡는 일. 그 경우는 지금처럼 설치 명령만 안내해요.
- PATH나 셸 설정 파일을 고치는 일, 같은 PATH에 남은 다른 `moai`(v3 설치본)를 지우는 일.
- v3 백업을 지우거나 되돌리는 일. 되돌리는 명령은 출력에 보여 주기만 하고 실행하지 않아요.
- Windows 실행. 코드는 Windows에서 옛 경로를 링크로 바꾸지 않고 그대로 두며, 실제 Windows 실행은 `not_run`이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `moai --moai-reexeced update` runs from a binary outside a `versions/<version>/bin/` folder with no package beside it, the update shall make `<state>/versions/<version>/` hold `bin/moai` copied from the running binary and the `skills/moai` and `agents` the binary carries.
- REQ-2 (REQ-1): IF a path the settle would write, or any folder above it from the state folder down, is a link or not a regular file or folder, or cannot be written, THEN the update shall write nothing outside its own stage folder, remove that stage folder, print the install command and exit non-zero.
- REQ-3 (REQ-1): IF `<state>/versions/<version>/bin/moai` already exists and differs from the running binary, THEN the update shall write nothing and name that path.
- REQ-4 (REQ-1): When the version folder is complete and its skill package passes the package rules, the update shall point `<state>/path/moai` at `../versions/<version>/bin/moai` by one rename of a link written beside it.
- REQ-5 (REQ-4): When the bin link points at the new version and the old path is a regular file on a platform with symlinks, the update shall replace the old path with a link to `<state>/path/moai` by one rename of a link written beside it.
- REQ-6 (REQ-5): IF the old path cannot be replaced, THEN the update shall keep the v4 binary at the old path, finish the install and print the reason and the command that links it by hand.
- REQ-7: The update shall leave every `<old path>.backup.<unix>` file as it is and print the newest one's path and the command that puts it back.
- REQ-8 (REQ-4): When the bin link has been switched, the update shall continue as the binary in the new version folder with the arguments as given, without the leading flag, and exit with that run's status · failure: none — a failing continued run is that run's own status and nothing is undone.
- REQ-9: When the first argument is not `--moai-reexeced`, the update shall print the install command for a binary outside a version folder with no package beside it and write nothing · failure: none — this is the behavior before this SPEC and the only change is that the flagged run no longer takes this branch.
- REQ-10 (REQ-4): IF the link rename fails or the link read back does not name the new version, THEN the update shall leave the previous `<state>/path/moai` as it was, remove only the version folder and stage files this run created, print the install command and exit non-zero.

## Acceptance

- AC-1 (REQ-1): The v3 model runs `moai --moai-reexeced update` from an old path and the state folder then holds the version folder with `bin/moai`, `skills/moai` and `agents`, and the run exits 0 · verify: `cargo nextest run --locked --offline --test self_install_cli a_reexeced_update_outside_the_layout_settles_into_the_state_folder`
- AC-2 (REQ-2): A linked state folder, a linked target or a state folder that cannot be written makes the run write nothing, remove its stage folder and print the install command · verify: `cargo nextest run --locked --offline --test self_install_cli a_linked_or_unwritable_state_folder_changes_nothing_and_prints_the_install_command`
- AC-3 (REQ-3): A version folder with a different `bin/moai` is refused, nothing is written and the path is named · verify: `cargo nextest run --locked --offline --test self_install_cli a_version_folder_with_a_different_binary_is_refused`
- AC-4 (REQ-4): The bin link has the shape `../versions/<version>/bin/moai` and the next `moai update` from the installed binary exits 0 · verify: `cargo nextest run --locked --offline --test self_install_cli the_bin_link_is_made_and_the_next_update_exits_zero`
- AC-5 (REQ-5): The old path becomes a link to `<state>/path/moai` and running it runs the installed binary · verify: `cargo nextest run --locked --offline --test self_install_cli the_old_path_becomes_a_link_to_the_installed_binary`
- AC-6 (REQ-6): An old path that cannot be replaced keeps the v4 binary, the install is complete and the output says why and how to link by hand · verify: `cargo nextest run --locked --offline --test self_install_cli a_failed_old_path_link_keeps_the_v4_binary_and_says_why`
- AC-7 (REQ-7): The v3 backup is still there byte for byte, and the output names it and the restore command · verify: `cargo nextest run --locked --offline --test self_install_cli the_v3_backup_stays_and_its_restore_command_is_printed`
- AC-8 (REQ-8): The run continues as the installed binary and its exit status is the run's exit status · verify: `cargo nextest run --locked --offline --test self_install_cli the_run_continues_as_the_installed_binary`
- AC-9 (REQ-9): Without the leading flag the run prints the install command and writes nothing · verify: `cargo nextest run --locked --offline --test self_install_cli without_the_flag_only_the_install_command_is_printed`
- AC-10 (REQ-10): A link switch that fails leaves the previous link, removes only what the run created, prints the install command and exits non-zero · verify: `cargo nextest run --locked --offline --test self_install_cli a_failed_link_switch_leaves_the_previous_link_and_removes_only_its_own_folder`

## Scope

- write: `.moai/specs/SPEC-20261207-v3-reexec-self-install/spec.md`
- write: `src/self_package.rs`, `src/update.rs`, `src/main.rs`, and a new module `src/self_install.rs` if the settle does not fit `src/self_package.rs`
- write (shared files, line-lease): `src/lib.rs`, `tools/repo_scans.json`, and `tests/areas.toml` if the new test file needs an entry
- write: `tests/self_install_cli.rs` (new) and the tests that read the changed update text (`tests/self_package_cli.rs`, `tests/update_command_cli.rs`)
- read-only: `src/bin_names.rs`, `src/auto_update.rs` (the link swap and the refusal of linked components are reused by reading, not copied blindly), `src/home_write.rs`, `install/install.sh`, the `moai-adk-go` sources `internal/cli/update_version.go`, `internal/cli/update.go` and `internal/update/rollback.go`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`, `.github/`; tests use a temporary HOME and a temporary old-path folder only and never the installed user state, and no official v3 binary runs

## Plan

1. SPEC를 먼저 커밋하고 `moai spec show`의 `approval_digest`를 리더에게 알려요. 승인은 리더가 사용자에게 받고 USER-DECISION 노트로 남기면 이 레인이 승인 줄을 옮겨 적어요. 그다음 `card spec`으로 카드에 연결하고 `card scope`로 쓰기 범위를 넓혀요. 테스트와 체크는 승인 뒤에 해요.
2. 테스트를 먼저 써요(RED): v3 모델은 임시 폴더에 `moai`(테스트가 빌드한 바이너리의 복사본)와 `moai.backup.<unix>`를 두고, 임시 HOME으로 `moai --moai-reexeced update`를 돌려요.
3. 구현 순서: 플래그가 있을 때 분기(`src/main.rs`, `src/update.rs`), 버전 폴더 만들기와 펼치기(`src/self_package.rs` 또는 `src/self_install.rs`), 링크 만들기, 옛 경로 링크, 백업 안내, 설치된 바이너리로 이어서 실행.
4. 이름 있는 테스트만 heavy 슬롯에서 돌리고, 카드 체크는 리더가 알려 주는 차례에 한 번만 돌려요. 가드 테스트마다 `guard-mutant:` 줄을 READY에 실어요(tier 2: HOME 쓰기, 실행 파일 교체).

## Risks

- 공식 v3 바이너리는 실행하지 않아서 끝에서 끝까지의 실측이 없어요(`not_run`). v3의 동작(백업 복사, 같은 경로에 교체, `--moai-reexeced` 앞붙이기)은 읽은 소스이고, 그 소스가 배포된 v3.1.2와 같은지는 확인하지 못했어요(`unverified`).
- 옛 경로를 링크로 바꾸는 것(REQ-5)은 사용자가 PATH에 둔 파일을 바꾸는 일이에요. v3가 방금 같은 폴더에 `moai.backup.<unix>`를 썼으니 그 폴더는 쓸 수 있지만, 이 가정이 틀리면 REQ-6이 v4 파일을 그대로 남기고 이유를 알려요. 이 선택은 Interview Q1의 승인 대상이에요.
- 링크 위에 링크(`옛 경로 → <state>/path/moai → versions/<v>/bin/moai`)는 자동 업데이트가 `path/moai`만 바꾸어도 옛 경로가 따라가게 하려는 거예요. 반대로 사용자가 옛 경로 파일을 직접 관리하고 있으면 놀랄 수 있어서 출력에 한 줄로 알려요.
- 같은 시각에 자동 업데이트 확인(분리된 자식)이 같은 `path/moai`를 바꾸면 두 쓰기가 겹쳐요. 둘 다 beside 파일에 쓰고 rename 한 번이라 어느 한쪽이 이기고 링크는 항상 완전한 대상을 가리켜요.
- `~/.moai`가 없는 새 HOME도 만나요. 상태 폴더와 `versions`, `path`를 만드는 일은 `home_write::check`와 같은 규칙(링크 거절, 쓰기 확인) 아래에서만 해요.
- 새 `home_write_scan`, `help_layout` 같은 저장소 스캔 테스트가 새 쓰기 경로나 새 도움말 문구를 읽어요. 구현 뒤 해당 테스트를 이름으로 돌려 확인해요(`not_run` 상태로 SPEC에 남기지 않아요).
- Windows는 실행 중인 파일 위로 rename이 거절되고 링크 권한이 따로라서 옛 경로를 그대로 두는 것으로 정했어요. 실제 Windows 실행은 하지 않았어요(`not_run`).

## Interview

- Q1: v3가 놓은 옛 경로의 v4 파일을 어떻게 할까요(D-2)? → A: (사용자 선택, 2026-12-07, 결정 로그 67) `~/.moai`의 링크로 바꿔요. 못 바꾸면 파일 그대로 두고, Windows는 그대로 둬요.
- Q2: 이 일을 `--moai-reexeced` 첫 인자가 있을 때만 하나요(D-1)? → A: (사용자 선택, 2026-12-07, 결정 로그 67) 그래요. 플래그 없는 실행은 지금처럼 설치 명령만 안내해요.
- Q3: 이 SPEC의 승인은? → A: (사용자 선택, 2026-12-07, 결정 로그 67) 승인('승인 (Recommended)').

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 스스로 자리를 잡는 일은 `moai --moai-reexeced update`로 돌 때만 하고, 플래그가 없으면 설치 명령만 안내해요. | v3 updater만 이 플래그를 붙이고(`internal/cli/update.go:828-830`), 개발 빌드가 HOME에 스스로 복사되는 일을 막아요. 구현 레인의 제안이고 승인 대상이에요. | 플래그 조건을 빼요. |
| D-2 | 플래그가 있는 실행은 버전 폴더에 설치한 뒤 옛 경로를 `<state>/path/moai`로 가는 링크로 바꿔요(Unix). 못 바꾸면 v4 파일을 그대로 두고 이유를 알려요. | 사용자 지시(옛 경로 정리)와 카드 기준 2(링크로 바뀌거나 그대로 v4로 남아요). 링크로 바꾸어야 PATH의 `moai`가 자동 업데이트를 따라가요. 구현 레인의 제안이고 승인 대상이에요. | 옛 경로를 건드리지 않고 v4 파일로 두는 쪽으로 돌아가요. |
| D-3 | v3 백업은 지우지 않고 출력이 경로와 되돌리는 명령을 보여 줘요. | 카드 기준 2. 지우는 일은 이 SPEC 범위 밖이에요. | 해당 없음. |
| D-4 | 설치 뒤 `update`는 새 버전 폴더의 바이너리를 자식으로 돌려 이어요. | 옛 경로의 바이너리는 계속 레이아웃 밖이라 패키지를 옆에서 읽지 못해요(`installed_package_dir`). 자식 실행은 Unix와 Windows에서 같아요. | 같은 프로세스에서 패키지 경로를 직접 넘겨요. |

## Result

구현 head `534ccd57c66682d149d38f69ed641e1e4d8dcd37`, 카드 체크 `check-affected base=43e6c984d105 head=534ccd57c666 targets=217 … diff_check=0 fmt=0 test_tables=0 ledger=0 clippy=0 windows_clippy=0 test=0 … flaky=1 result=PASS`(selection=card). `flaky=1`은 이 변경과 무관한 `card_land_batch_cli::receipt_a_hand_made_receipt_without_a_runner_row`가 부하에서 한 번 실패하고 재시도에서 통과한 것이에요. 구현 전에 새 테스트 9개가 실패하는 것(RED)을 먼저 봤고, 가드마다 코드를 하나씩 뺀 뮤턴트 7개가 각자의 테스트를 실패시켰어요(모두 exit 100).

- AC-1: met · `self_install_cli a_reexeced_update_outside_the_layout_settles_into_the_state_folder` 통과: 임시 폴더의 옛 경로 `moai`(이 빌드의 복사본)와 `moai.backup.<unix>`에서 `moai --moai-reexeced update`를 돌리면 버전 폴더에 `bin/moai`(같은 바이트), 내장 skills와 agents가 생기고 exit 0이에요.
- AC-2: met · `a_linked_or_unwritable_state_folder_changes_nothing_and_prints_the_install_command` 통과: 링크인 상태 폴더, 링크인 `versions`, 쓸 수 없는 상태 폴더 세 경우 모두 아무것도 쓰지 않고 설치 명령을 안내해요. 뮤턴트(폴더 검사에서 링크 거절 제거)가 이 테스트를 실패시켰어요.
- AC-3: met · `a_version_folder_with_a_different_binary_is_refused` 통과. 뮤턴트(바이트 비교 제거) exit 100.
- AC-4: met · `the_bin_link_is_made_and_the_next_update_exits_zero` 통과: 링크 모양은 `../versions/<버전>/bin/moai`이고 설치된 바이너리의 다음 `moai update`가 exit 0이에요.
- AC-5: met · `the_old_path_becomes_a_link_to_the_installed_binary` 통과: 옛 경로가 `<state>/path/moai`로 가는 링크가 되고 실행하면 설치된 바이너리가 돌아요.
- AC-6: met · `a_failed_old_path_link_keeps_the_v4_binary_and_says_why` 통과: 옛 경로 폴더를 쓸 수 없게 하면 v4 파일이 그대로 남고 설치는 끝나 있으며 출력이 이유와 `ln -sf` 명령을 보여 줘요. 뮤턴트(`ln -sf` 안내 제거) exit 100.
- AC-7: met · `the_v3_backup_stays_and_its_restore_command_is_printed` 통과: 백업 두 개가 바이트까지 그대로이고 가장 새 백업의 경로와 `rm <옛 경로> && cp <백업> <옛 경로>`를 출력해요. 뮤턴트(되돌리기 명령 변경) exit 100.
- AC-8: met · `the_run_continues_as_the_installed_binary` 통과: 출력이 설치된 버전 폴더를 이름으로 대고, 같은 인자의 종료 코드가 설치된 바이너리를 직접 돌린 것과 같아요.
- AC-9: met · `without_the_flag_only_the_install_command_is_printed` 통과. 뮤턴트(플래그 조건 제거) exit 100.
- AC-10: met · `a_failed_link_switch_leaves_the_previous_link_and_removes_only_its_own_folder` 통과: `path`를 쓸 수 없게 하면 이전 링크, 이전 버전 폴더, 옛 경로 폴더가 그대로이고 이 실행이 만든 버전 폴더만 지워져요. 뮤턴트(정리 호출 제거) exit 100.
- 승인된 REQ-2 안의 경로(별도 AC 없음, 테스트 둘): `~/.moai`가 Go 세대이면 자리 잡기를 하지 않고 HOME 쓰기 확인의 정리 안내(`--confirm-home`)와 설치 명령만 출력하고 HOME은 바뀌지 않아요(`a_go_generation_home_gets_the_clean_up_guidance_and_nothing_is_written`). 정리가 끝난 HOME에서는 같은 `--moai-reexeced update`가 자리를 잡아요(`after_the_clean_up_the_same_run_settles`, 정리 단계 자체는 돌리지 않고 정리 뒤의 HOME을 만들어 썼어요). 뮤턴트(HOME 쓰기 확인 제거) exit 100.

### not_run (실행하지 않았어요)

- 공식 v3 바이너리로 임시 HOME에서 v3 `moai update`를 돌려 v4를 받아 이 경로를 타는 끝에서 끝까지의 실측(저장소 규칙상 하지 않아요). 이 SPEC의 v3 쪽은 읽은 소스(`update_version.go`, `update.go`, `rollback.go`)와 임시 폴더의 v3 모델로만 확인했고, 읽은 소스와 배포된 v3 바이너리의 일치는 `unverified`예요.
- 실제 사용자 HOME에서의 실행. 실제 v3 사용자의 `~/.moai` 모양(Go 세대 표지가 있는지)은 보지 않았어요.
- Go 세대 HOME의 정리 단계(`moai update --confirm-home <토큰>`)를 옛 경로의 바이너리에서 직접 돌리는 일: `moai update`는 정리 단계보다 먼저 옆의 패키지를 찾아서(`installed_package_dir`) 레이아웃 밖의 바이너리는 거기까지 가지 못해요. 그래서 이 경우 출력은 정리 안내와 설치 명령을 함께 보여 주고, 설치 명령으로 만든 버전 폴더의 `moai update`가 정리 단계를 보여 줘요.
- 디스크가 가득 찬 오류, Windows(옛 경로를 그대로 두고 설치 명령을 안내하는 것으로 정했어요), Linux 실행. 이 Mac에서만 돌렸어요.
