---
id: SPEC-20261214-install-old-bin-link
title: "설치와 moai update가 예전 ~/.moai/bin/moai 링크도 새 버전으로 옮겨요"
status: approved
revision: 1
created: 2026-12-14
approval:
  by: user
  at: 2026-12-14
  basis: "리더 USER-DECISION 노트 15269(2026-12-14 18:12 KST, 결정 로그 같은 시각 줄): 사용자가 리더 채팅의 질문 'C-1101 승인'에 '승인 (권장)'을 골랐어요. 리더가 head 728fb0eb22 에서 moai spec show 로 직접 읽은 approval_digest 를 노트가 이름으로 적었고 아래 digest 와 같아요. 결정 D-1~D-5 는 기본값 그대로예요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었어요."
  digest: "sha256:ba669e33eaef53c8c476a5b3001230cf5258f3795e994f60bf61c9ccea63d9d0"
---

# 설치와 moai update가 예전 ~/.moai/bin/moai 링크도 새 버전으로 옮겨요

## Intent

4.2650.1이 깔린 macOS에서 `install.sh`로 4.2651.0을 설치하면 새 링크 폴더 `~/.moai/path/moai`만 새 버전을 가리켜요. 예전 설치가 PATH 앞에 두게 한 `~/.moai/bin/moai`(그리고 그 링크를 가리키는 `~/.local/bin/moai`)는 4.2650.1에 그대로 남아서, 설치와 `moai update`를 모두 마쳐도 셸의 `moai`가 예전 버전이에요. 같은 릴리스에서 고친 #3245, #3247, #3253, #3254의 수정도 적용되지 않고, 에이전트 세션은 경고 없이 예전 버전으로 돌아가요(GitHub #3258). 이 SPEC은 예전 위치 링크가 MoAI가 만든 버전 링크이면 설치 스크립트와 `moai update`가 새 버전으로 바꾸고, 사용자 파일이면 건드리지 않고 PATH 순서 안내를 보여 주게 해요.

## Docs

예전 위치는 `<상태 폴더>/bin/moai`(Windows는 `bin\moai.exe`)예요. 상태 폴더는 설치할 때 쓰는 `~/.moai`예요. 이 링크가 `<상태 폴더>/versions/<버전>/bin/moai`(또는 예전 이름 `bin/moai-cli`)를 가리키면 MoAI가 만든 링크예요. 두 곳이 이 링크를 다뤄요.

- 설치 스크립트(`install.sh`, `install.ps1`)는 새 버전을 놓고 `<링크 폴더>/moai`를 링크한 바로 다음에 예전 위치를 살펴요. MoAI가 만든 링크이면 새 버전의 `bin/moai`로 바꿔요(임시 이름으로 만들고 이름을 덮어써서 `moai`가 비는 순간이 없어요). 이미 새 버전이면 그대로 두고, 아무것도 없으면 폴더도 링크도 만들지 않아요. 일반 파일, 폴더, `versions/` 밖을 가리키는 링크이면 건드리지 않고 무엇인지 경고한 다음, 셸이 다른 `moai`를 먼저 찾으면 링크 폴더를 PATH 앞에 두는 줄을 보여 줘요.
- `moai update`의 `bin_names` 단계는 같은 위치를 `earlier_link` 항목으로 미리 보여 줘요. 상태는 `absent`(없음), `current`(이 빌드를 가리킴), `stale`(더 오래된 MoAI 버전을 가리킴: 적용하면 이 빌드로 바꿈), `kept`(그 밖의 모든 경우: 쓰지 않고 이유와 PATH 안내를 보여 줌)예요. 미리 보기 뒤에 링크가 바뀌었으면 적용이 거절돼요.

## Non-goals

- 셸 설정 파일과 PATH를 고치지 않아요. 줄만 보여 줘요.
- 예전 위치에 링크를 새로 만들지 않아요. 이미 있는 MoAI 링크만 옮겨요.
- 자동 업데이트(`auto_update`)의 링크 바꾸기는 이 SPEC이 바꾸지 않아요. 같은 증상이 거기서 다시 나오면 따로 카드를 열어요.
- `~/.local/bin/moai` 같은 사용자 링크는 건드리지 않아요. 예전 위치 링크가 옮겨지면 그 링크도 따라가요.
- Windows의 `moai update`는 복사본을 링크로 판단하지 못해서 `kept`로 두고, Windows의 바꾸기는 설치 스크립트만 맡아요.
- 지워지는 파일이 없어요. 옛 버전 폴더와 링크가 가리키던 파일은 그대로 남아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the installer has linked `moai` into the link folder and `<state home>/bin/moai` is a symbolic link to a MoAI version file (`<state home>/versions/<v>/bin/moai` or `bin/moai-cli`) other than the new one, the installer shall replace it with a link to the new version's `bin/moai`, made under a temporary name and renamed over the old one.
- REQ-2 (REQ-1): IF the folder cannot be written or the rename fails, THEN the installer shall leave the earlier link as it was and print a warning with the exact command that makes the link.
- REQ-3: When `<state home>/bin/moai` already leads to the new version's `bin/moai`, the installer shall change nothing there. · failure: none — nothing is written
- REQ-4: When `<state home>/bin/moai` does not exist, the installer shall create neither the folder nor the link. · failure: none — nothing is written
- REQ-5: When `<state home>/bin/moai` is a regular file, a folder or a link to anything outside `<state home>/versions/`, the installer shall change nothing and print what it is and, for a link, where it points. · failure: none — it only prints
- REQ-6: When the installer left `<state home>/bin/moai` as it is and the shell finds a `moai` other than the link folder's, the installer shall print the line that puts the link folder first on PATH. · failure: none — it only prints
- REQ-7: The installer shall touch nothing beyond the one name `<state home>/bin/moai` there: no version folder, link target or `moai-cli` name is deleted or changed.
- REQ-8: The PowerShell installer shall follow REQ-1 to REQ-7, copying where it already copies and treating a copy as its own when its bytes equal a `bin\moai.exe` of one version folder.
- REQ-9: The `moai update` command-names plan shall report an `earlier_link` entry with the path, the kind of the entry, its target and one of `absent`, `current`, `stale` or `kept`. · failure: none — it only reads
- REQ-10: When the earlier link leads to a MoAI version file of an older version than this build, the plan shall be `stale`, count as a write and name both versions in the preview. · failure: none — it only previews
- REQ-11: When the earlier link is `kept`, the `moai update` preview shall give the reason and the PATH-order guidance, and no write is made there. · failure: none — it only previews
- REQ-12: When the confirmed plan holds a `stale` earlier link, `moai update` shall repoint it to this build's `bin/moai`, made under a temporary name and renamed over the old one.
- REQ-13 (REQ-12): IF the plan changed since the preview, the link changed or the rename fails, THEN `moai update` shall write nothing there and report why.

## Acceptance

- AC-1 (REQ-1, REQ-7): 임시 HOME에 4.2650.1 배치(`bin/moai`가 `versions/4.2650.1/bin/moai` 링크)를 만들고 설치하면 `bin/moai`가 새 버전을 가리키고 `bin/moai --version`이 새 버전을 보고해요. 옛 버전 폴더와 링크 폴더의 다른 이름은 그대로예요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_earlier_bin_link_to_an_older_version_is_moved_to_the_new_one)'`
- AC-2 (REQ-3, REQ-4): 이미 새 버전을 가리키거나 없으면 아무것도 바뀌지 않고 `bin` 폴더도 생기지 않아요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_earlier_bin_link_that_is_current_or_absent_changes_nothing)'`
- AC-3 (REQ-5, REQ-6, REQ-7): `bin/moai`가 일반 파일이거나 `versions/` 밖을 가리키는 링크이면 바이트와 링크 대상이 그대로이고, 무엇인지와 PATH 줄을 출력해요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_earlier_bin_file_that_is_not_ours_is_left_with_the_path_line)'`
- AC-4 (REQ-2): 쓸 수 없는 `bin` 폴더이면 링크가 그대로이고 만드는 명령을 출력해요. · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(an_unwritable_earlier_bin_folder_gets_the_command_only)'`
- AC-5 (REQ-8): `install.ps1`이 같은 흐름을 글자로 가져요. Windows에서 돌린 결과는 주장하지 않아요(not_verified). · verify: `cargo nextest run --offline --locked --test install_script_cli -E 'test(the_ps1_installer_has_the_earlier_bin_step_in_text)'`
- AC-6 (REQ-9, REQ-10, REQ-11): 미리 보기가 `absent`, `current`, `stale`, `kept`를 구분하고 `stale`만 쓰기로 세요. 더 새로운 버전을 가리키는 링크는 `kept`예요. · verify: `cargo nextest run --offline --locked --test bin_names_cli -E 'test(the_earlier_link_plan_reports_stale_current_kept_and_absent)'`
- AC-7 (REQ-12, REQ-13): 확인한 적용이 `stale` 링크를 이 빌드로 바꾸고, 미리 보기 뒤에 링크가 바뀌었으면 거절해요. · verify: `cargo nextest run --offline --locked --test bin_names_cli -E 'test(apply_repoints_a_stale_earlier_link_and_refuses_a_changed_one)'`
- AC-8 (REQ-11, REQ-12): `moai update`의 미리 보기와 적용이 같은 일을 하고, 요약이 예전 링크를 이름으로 보여 줘요. · verify: `cargo nextest run --offline --locked --test bin_names_cli -E 'test(update_repoints_a_stale_earlier_link_and_leaves_a_kept_one)'` · `cargo nextest run --offline --locked --lib -E 'test(the_summary_names_the_earlier_link)'`
- AC-9 (REQ-7): 기존 설치 스크립트와 `bin_names` 테스트가 그대로 통과해요. · verify: `cargo nextest run --offline --locked --test install_script_cli --test bin_names_cli`

## Scope

- write: `install/install.sh`
- write: `install/install.ps1`
- write: `install/README.md`
- write: `src/bin_names.rs`
- write: `src/update.rs`
- write: `tests/install_script_cli.rs`
- write: `tests/bin_names_cli.rs`
- write: `.moai/specs/SPEC-20261214-install-old-bin-link/spec.md`
- read-only: `src/headver.rs`
- read-only: `src/auto_update.rs`
- forbidden: `CLAUDE.md`

## Plan

1. `tests/install_script_cli.rs`에 위 설치 테스트를 먼저 써서 지금 스크립트에서 실패하는 것을 확인해요. 가짜 릴리스는 파일에 있는 `fake_cli`를 써요.
2. `install.sh`에 `link_earlier_bin` 한 단계를 더해요. `link_commands` 바로 뒤에서 불리고, 링크 판정은 `link_commands`와 같은 규칙(`$STATE_HOME/versions/` 안을 가리키는 링크만 우리 것)을 따르고, 바꾸기는 임시 이름 + `mv -f`예요. 남긴 링크가 있으면 `finish`의 마지막 안내 앞에서 PATH 줄을 보여 줘요.
3. `install.ps1`에 같은 단계를 `$linkCommands` 블록 뒤에 더해요(복사본의 소유 판정은 `Get-Sha256`으로 같은 방식).
4. `src/bin_names.rs`의 `Plan`에 `earlier_link`를 더하고 `plan_for`가 채워요. 판정은 읽기 전용이고 `headver::is_newer`로 버전을 비교해요. 비교할 수 없는 버전 이름이면 `kept`예요. `writes()`가 `stale`에도 참이에요.
5. `apply_for`가 이름 단계 다음에 `stale` 링크를 같은 방식(임시 이름 + 이름 바꾸기)으로 바꿔요. 다이제스트가 이 항목을 덮어서 미리 보기 뒤 변경은 거절돼요.
6. `src/update.rs`의 요약이 `earlier link:` 줄을 보여 주고, 적용 결과가 바꾼 경로를 `written`에 담아요.
7. 위험 경로(실제 링크 바꾸기)는 일회용 임시 HOME에서 직접 돌려요. 실제 HOME의 링크와 PATH는 건드리지 않아요.

## Risks

- 예전 위치 링크가 가리키는 파일이 바뀌면 사용자의 `moai`가 갑자기 새 버전이 돼요. 그게 요청이라서(설치한 버전이 쓰여야 해요) 설치 출력에 바꾼 링크와 새 대상을 한 줄로 보여 줘요.
- 설치 스크립트는 `--version`으로 고정한 더 오래된 버전도 설치해요. 설치 스크립트는 `<링크 폴더>/moai`와 같은 규칙으로 순서를 따지지 않고 바꿔요(D-2).
- `moai update`는 어떤 버전의 실행 파일이 돌려도 쓸 수 있어요. 오래된 실행 파일이 더 새로운 버전을 가리키는 링크를 되돌리지 않도록 `moai update`는 더 오래된 버전을 가리킬 때만 `stale`로 봐요(D-3).
- Windows는 이 Mac에서 돌리지 못해요. PowerShell 분기는 글자만 확인해요.
- 자동 업데이트의 링크 바꾸기는 예전 위치를 따라가지 않아요(Non-goals). 같은 증상이 거기서 나오면 따로 고쳐야 해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 예전 위치에서 고치는 것은 MoAI가 만든 버전 링크뿐이에요. 사용자 파일이나 다른 곳을 가리키는 링크는 건드리지 않고 이유와 PATH 안내만 보여 줘요 (대안: 모두 덮어쓰기) | 이 작업 카드의 기대 동작이고, 설치 스크립트가 `<링크 폴더>/moai`에 이미 쓰는 규칙이에요 | 해당 없음 |
| D-2 | 설치 스크립트는 버전 순서를 따지지 않고 MoAI 버전 링크를 새로 놓은 버전으로 바꿔요 (대안: 새 버전일 때만) | 사용자가 `--version`으로 고른 버전이 쓰여야 하고, `<링크 폴더>/moai`도 같은 규칙으로 바뀌어요 | 순서를 따짐 |
| D-3 | `moai update`는 이 빌드보다 오래된 MoAI 버전을 가리키는 링크만 `stale`로 봐요. 같거나 새로운 버전, 비교할 수 없는 버전 이름은 `kept`예요 (대안: 모든 MoAI 링크를 바꿈) | 오래된 실행 파일이 `moai update`를 돌려도 더 새로운 설치를 되돌리지 않아요 | 순서를 따지지 않음 |
| D-4 | 예전 위치에 링크가 없으면 폴더도 링크도 만들지 않아요 (대안: 항상 만들기) | 새로 설치한 사용자의 홈을 어지럽히지 않고, 예전 위치는 `moai`가 이미 `path/`로 옮겨 갔어요 | 해당 없음 |
| D-5 | Windows의 `moai update`는 복사본을 `kept`로 둬요. 바꾸기는 설치 스크립트가 맡아요 | `moai update`가 복사본의 소유를 가리는 방법이 없고, 설치 스크립트는 `Get-Sha256`으로 이미 가려요 | 해당 없음 |

## Interview

- Q1: 이 작업을 왜 열었나요? → A: GitHub #3258(4.2651.0 설치와 update 뒤에도 `~/.moai/bin/moai`가 4.2650.1을 가리킴)에서 나와 4.2651.1에 넣는 카드예요. 리더가 카드를 열고 이 레인에 보냈어요.
- Q2: 기대 동작은 누가 정했나요? → A: 작업 카드 본문(리더가 이슈의 세 가지 기대 중 '예전 위치 링크가 MoAI 링크면 새 버전으로, 사용자 파일이면 건드리지 않고 PATH 안내'로 정함)이에요. 레인이 바꾸지 않았어요.
- Q3: 이 SPEC의 승인은요? → A: 리더가 사용자에게 받아요. 이 문서는 승인 전 초안이에요.

## Result

구현이 랜딩됐어요(커밋 `f9d24501be`, 카드 머리 `eff9eb327b6632f444b14bf997c9bf3606469df4`). 바뀐 경로는 `src/bin_names.rs`, `src/update.rs`, `install/install.sh`, `install/install.ps1`, `install/README.md`, `tests/bin_names_cli.rs`, `tests/install_script_cli.rs`예요. 아래는 그 head의 리뷰와 체크 결과에서 읽은 것이에요.

| REQ | 결과 |
| --- | --- |
| REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-7 | `install.sh`가 `<상태 폴더>/bin/moai`를 임시 링크 + 이름 바꾸기로 새 버전에 옮겨요. 이미 새 버전이거나 없으면 아무것도 만들지 않고, 일반 파일·폴더·`versions/` 밖 링크는 그대로 두며 무엇인지 알려요. 쓸 수 없는 폴더는 링크를 그대로 두고 `ln -sf` 명령만 안내해요(설치는 성공). 임시 HOME에서 4.2650.1 위에 설치하면 4.2651.0을 보고하는 것까지 직접 돌렸어요. |
| REQ-6 | 남겨 둔 링크가 있으면 링크 폴더를 PATH 앞에 두는 줄을 보여 줘요(`kept` 테스트가 그 줄을 확인해요). |
| REQ-8 | `install.ps1`에 같은 단계를 넣었어요. 복사본은 `versions/*/bin/moai.exe`와 바이트가 같을 때만 우리 것으로 봐요. 이 맥의 `pwsh`로 옛 링크 이동과 사용자 파일 유지를 돌렸고, Windows 실행은 하지 않았어요(not_verified). Windows에서는 복사 규칙을 글자 테스트와 코드 읽기로만 확인했어요. |
| REQ-9, REQ-10, REQ-11 | `moai update`의 `bin_names` 계획이 `earlier_link`를 `absent`, `current`, `stale`, `kept`로 구분하고 `stale`만 쓰기로 세요. 더 새로운 버전이나 비교할 수 없는 이름은 `kept`예요. |
| REQ-12, REQ-13 | 확인한 적용이 `stale` 링크를 이 빌드의 `bin/moai`로 바꾸고, 미리 보기 뒤에 링크가 바뀌었으면 거절해요. |

테스트 결과(리뷰 노트 기준):

- `install_script_cli` 6개(옛 링크 교체, 현재·없음 무변경, 사용자 파일·밖 링크 유지와 PATH 줄, 쓸 수 없는 폴더, ps1 글자 확인, `pwsh` 실행)와 `bin_names_cli` 3개(계획 4상태, 적용 교체와 변경 거절, update 교체와 `kept` 유지)가 통과했어요(9 passed).
- 마지막 head `eff9eb327b`는 Windows 게이트에서 `update::user_layer_tests::the_summary_names_the_earlier_link`가 실패한 뒤의 수정이에요. 테스트가 PATH 안내 줄을 `/` 문자열로 고정했던 것을 제품과 같은 `Path::join`으로 만든 줄 전체로 바꿨어요(제품 코드는 그대로). 카드 체크(Actions, Linux)는 `result=PASS`였어요.
- 이 head를 실제 Windows에서 돌린 결과는 이 SPEC에 없어요. Windows 확인은 랜딩 게이트가 맡았어요.

SPEC과 달라진 점은 없어요. 요구, 기준, Decisions는 승인된 그대로예요. 자동 업데이트의 링크 바꾸기는 Non-goals대로 건드리지 않았어요.
