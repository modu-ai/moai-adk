---
id: SPEC-20261214-windows-launcher-exe
title: "Windows에서 Go 설정 정리가 moai.exe 런처를 찾아 상태줄을 교체하기"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "승인 (권장)", digest: "sha256:7ff5ddeb5e92ffafde6f7fd45ddefa3bf54e87421ac644fb2450f1790f4beee2"}
---

# Windows에서 Go 설정 정리가 moai.exe 런처를 찾아 상태줄을 교체하기

## Intent

Windows에서 `project-update-plan`의 `go-settings` 단계가 Rust 런처를 못 찾아 `held`가 되고, 그 뒤 업데이트 단계가 모두 멈춰요(modu-ai/moai-adk#3253의 보고). 원인은 두 가지예요. `src/go_settings_clean.rs`는 확장자 없는 `path/moai`와 `path/moai-cli`만 찾아요. 그리고 `path/moai`는 버전 폴더를 가리키는 심볼릭 링크일 때만 실행하는데, `install/install.ps1`은 Windows에서 `path\moai.exe`를 링크가 아니라 복사본으로 만들어요. 그래서 이름에 `.exe`만 붙여서는 `unprobed`로 남아 여전히 `held`예요. Windows에서 실행해 확인하지는 않았고, 코드와 설치 스크립트를 읽은 결과예요.

## Docs

Windows 사용자는 설치한 상태 그대로 `project-update-plan`을 다시 돌리면 돼요. 상태줄에 쓰는 명령은 `"$HOME/.moai/path/moai" statusline` 그대로예요.

## Non-goals

- 설치 스크립트가 링크를 만들게 바꾸지 않아요. Windows의 심볼릭 링크는 권한이 필요해요.
- macOS와 Linux의 런처 선택은 바꾸지 않아요.
- Windows 실행 결과를 Mac에서 주장하지 않아요.
- 릴리스, 태그, 푸시, 실제 HOME 설치.

## Requirements

- REQ-1: When Windows에서 HOME 상태 폴더의 Rust 런처를 찾으면, the command shall `path\moai.exe`를 먼저, `path\moai-cli.exe`를 다음으로 본다.
- REQ-2 (REQ-1): IF 두 런처 모두 Rust 빌드로 확인되지 않으면, THEN the command shall 아무것도 쓰지 않고 찾아본 파일 이름을 알리며 `held`로 답한다.
- REQ-3: When `path\moai.exe`가 일반 파일이고 같은 상태 폴더의 `versions\<버전>\bin\moai.exe`와 바이트가 같으면, the command shall 그 파일을 Rust 런처 확인 대상으로 실행한다.
- REQ-4 (REQ-3): IF `path/moai`가 버전 폴더를 가리키는 링크도 아니고 Windows의 버전 바이너리 복사본도 아니면, THEN the command shall 그 파일을 실행하지 않는다.
- REQ-5: The command shall 상태줄에 쓰는 런처 표기를 모든 플랫폼에서 `$HOME/.moai/path/moai`로 유지한다.

## Acceptance

- AC-1 (REQ-1): 플랫폼 접미사가 런처 파일 이름에 붙고, Windows 규칙에서 찾는 순서가 `moai.exe`, `moai-cli.exe`예요 · verify: `cargo nextest run --locked --offline --lib -E 'test(/go_settings_clean/)'`
- AC-2 (REQ-2): 런처가 없으면 `held`이고 설정 파일이 그대로예요 · verify: `cargo nextest run --locked --offline --test go_settings_cli`
- AC-3 (REQ-3, REQ-4): 버전 바이너리와 바이트가 같은 복사본만 실행 대상이고, 다른 내용의 파일, 링크인 버전 바이너리, 버전 폴더가 없는 경우는 실행 대상이 아니에요 · verify: `cargo nextest run --locked --offline --lib -E 'test(/go_settings_clean/)'`
- AC-4 (REQ-5): 쓰는 상태줄 명령에 `.exe`가 붙지 않아요 · verify: `cargo nextest run --locked --offline --lib -E 'test(/go_settings_clean/)'`
- AC-5 (REQ-1, REQ-3): Windows 대상 타입 검사가 통과해요(`windows_clippy=0`) · verify: `moai check affected 3a6f8d1470da55d3bac04ede46317e689f2f4170..HEAD`

## Scope

- write: `src/go_settings_clean.rs`
- write: `tests/go_settings_windows_cli.rs`
- write: `.moai/specs/SPEC-20261214-windows-launcher-exe`
- read-only: `install/install.ps1`
- read-only: `src/bin_names.rs`
- forbidden: `src/status_line.rs`

## Plan

1. 런처 파일 이름에 플랫폼 접미사(`std::env::consts::EXE_SUFFIX`)를 붙여요. 상태줄 표기는 그대로 둬요.
2. "설치 스크립트가 만든 복사본" 판정 함수를 더해요. `path` 쪽이 일반 파일이고, 상태 폴더의 `versions/*/bin/` 안 같은 이름의 일반 파일과 바이트가 같을 때만 참이에요. Windows에서만 실행 조건에 더해요. 판정 함수 자체는 모든 플랫폼에서 테스트해요.
3. `tests/go_settings_windows_cli.rs`에 `cfg(windows)` 통합 테스트를 더해요: 빌드한 `moai.exe`를 버전 폴더와 `path`에 복사하면 plan이 `replace`예요. 이 테스트는 Windows 러너에서만 돌아요.
4. 판정 함수의 가드를 지우면 실패하는 테스트를 확인해요(뮤턴트).

## Risks

- 실행 조건이 넓어져요. 다만 실행하는 파일은 설치 스크립트가 둔 버전 바이너리와 바이트가 같은 파일뿐이고, HOME에 쓸 수 있는 공격자는 지금도 링크 대상을 바꿀 수 있어요.
- 버전 바이너리를 읽어 비교하므로 설치 버전이 많으면 읽는 양이 늘어요.
- Windows 실행은 이 Mac에서 확인할 수 없어요. 타입 검사와 판정 함수 테스트까지만 여기서 확인해요.
- `$HOME/.moai/path/moai` 표기가 Git Bash에서 `moai.exe`로 실행된다는 것은 보고 내용이고 제가 확인하지 않았어요.

## Interview

- Q1: 설치한 버전의 실행 파일과 내용이 같은 복사본도 실행해 확인하는 이 SPEC 1판을 승인할까요? → A: 승인 (권장)(2026-12-14 12:02 KST, 사용자).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Windows에서는 버전 바이너리와 바이트가 같은 `path\moai.exe` 복사본도 실행해요 (선택지: (a) 바이트가 같은 복사본만 / (b) 이름이 맞는 모든 파일 / (c) 지금처럼 링크만). 기본값: (a) | 설치 스크립트가 자기 복사본을 알아보는 기준과 같아요. (b)는 사용자의 파일이나 Go 실행 파일을 실행할 수 있고, (c)는 고쳐지지 않아요 | 커밋을 되돌려요 |
| D-2 | 상태줄 명령 표기는 바꾸지 않아요 | 보고에서 Git Bash가 `.exe`를 붙여 실행했어요 | 표기에 접미사를 붙여요 |
| D-3 | `SPEC-20261129-retire-moai-cli-name`의 REQ-12 중 "링크일 때만 실행"을 Windows에서만 대체해요 | Windows 설치는 링크를 만들지 않아요 | D-1을 되돌리면 REQ-12가 그대로예요 |

## Result

- AC-1: met — `check affected`(6c46d477bc9d)에서 lib 테스트 통과, `the_launcher_file_carries_the_platform_suffix`. macOS에서는 접미사가 비어 있어 Windows 실행은 not_run
- AC-2: met — 같은 실행에서 `go_settings_cli` 통과(파일은 base와 같음)
- AC-3: met — `installer_copy` 단위 테스트 4개, 가드 뮤턴트 exit 100
- AC-4: met — `the_status_line_spelling_has_no_suffix`
- AC-5: met — 6c46d477bc9d에서 `windows_clippy=0`, `result=PASS`

지금까지 측정한 내용이에요.

- 바뀐 것: `src/go_settings_clean.rs`(찾는 런처 파일에 플랫폼 실행 파일 접미사를 붙임, Windows에서만 `versions/<v>/bin` 파일과 바이트가 같은 설치 스크립트 복사본을 받아들임, `held` 메시지에 찾아본 파일 이름을 적음), 새 파일 `tests/go_settings_windows_cli.rs`.
- 테스트 파일을 옮기기 전에 macOS에서 실행: lib 테스트 `test(/go_settings_clean/)` 13개 통과(그중 2개는 스텁을 상대로 먼저 실패), `--test go_settings_cli` 36개 통과, 호스트 clippy `-D warnings` 문제 없음.
- 가드 뮤턴트: 복사본 판정을 앞에서 `return true`로 바꾸자 `installer_copy` 테스트 4개 중 3개가 실패(exit 100). 원래대로 되돌렸어요.
- 598158d2b1에서 처음 실행한 `moai check affected`: `clippy=0`, `windows_clippy=0`, 테스트는 게이트 스캔 하나(`windows_unix_gate_scan`: Unix 공용 픽스처가 Windows에서 컴파일하는 파일에서 도달 가능해짐)에서 실패했고, Windows 케이스를 별도 파일로 옮겨 수정했어요.
- 8f3abeae9b1d에서 두 번째로 실행한 `moai check affected`는 `test_tables`에서 멈췄어요: 새 테스트 파일이 상태 폴더 이름을 리터럴로 적었고, `PROJECT_STATE_DIR`를 쓰도록 수정했어요.
- 6c46d477bc9d(base 3a6f8d1470da)에서 `moai check affected`가 `result=PASS`: `diff_check=0 fmt=0 test_tables=0 ledger=0 clippy=0 windows_clippy=0 test=0`, fast 4513개 통과, slow 21개 통과.
- not_run: Windows에서의 실행 전부(Windows 테스트 포함).
- 관찰만 하고 테스트하거나 바꾸지 않은 것: `src/ops/go_settings_plan.rs`는 홈 폴더를 `HOME`에서만 읽어요.
