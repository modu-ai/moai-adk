---
id: SPEC-20261221-install-ps51-menu-verbatim
title: "install.ps1이 Windows PowerShell 5.1에서 언어 메뉴를 끝까지 보여 주고 상태 폴더를 일반 경로로 받기"
status: approved
revision: 1
created: 2026-12-21
approval: {by: user, at: 2026-12-21, basis: "사용자 선택 2026-12-21 리더 채팅 AskUserQuestion: install-ps51-menu-verbatim rev 1 승인 (Recommended) — Concat 18곳 모두 -join, 접두어는 바이너리와 스크립트 양쪽에서 제거; USER-DECISION 노트 15929", digest: "sha256:150c1b2cd35132a2921c75cd05b5224bccec6d1c26640fc01749dae2843e8a2d"}
---

# install.ps1이 Windows PowerShell 5.1에서 언어 메뉴를 끝까지 보여 주고 상태 폴더를 일반 경로로 받기

## Intent

GitHub #3269(4.2651.2, Windows 한국어, Windows PowerShell 5.1)는 설치 스크립트가 두 곳에서 멈춘다고 알려요.

1. 언어 메뉴가 `2) 한국어` 줄에서 끊겨요. `install/install.ps1:147`·`:148`이 `[string]::Concat`을 인자 4개로 불러요. 같은 호출은 모두 18곳이고(147–149, 983–985, 990–992, 997–999, 1048–1049, 1052–1053, 1056–1057), 인자가 4개인 곳은 147·148 둘뿐이에요(149는 3개, 나머지는 8–47개). **5.1에서 4개 인자 호출이 왜 실패하는지는 코드를 읽어서는 확인되지 않았어요**(`[char]` 인자의 오버로드 선택으로 보이지만 미확인). 그래서 이 SPEC은 원인을 단정하지 않고, 18곳을 한 규칙(`-join`)으로 바꾼 뒤 5.1 실행으로 증명해요.
2. 바이너리의 `install-inspect`가 돌려주는 `home_state_root`에 `\\?\` 접두사(verbatim)가 붙어 있어요. `src/install.rs:1253`이 `fs::canonicalize`로 얻은 홈을 `:1299`에서 그대로 출력해요. 앞선 SPEC-20261211-windows-verbatim-real-paths는 `plan_receipt`만 고쳤어요. 스크립트(`install/install.ps1:773`)는 이 값을 `IsPathRooted`로만 검사하고 이어서 경로를 조합하므로, 접두사가 붙으면 이후 단계가 틀어져요.

바이너리 쪽만 고치면 이미 배포된 버전으로는 계속 실패하므로 스크립트에서도 접두사를 벗겨요(사용자 결정 기본값 3).

## Docs

`none:` 사용자에게 보이는 설치 안내·메뉴 문구는 달라지지 않아요(ko·ja·zh 문구는 코드 포인트까지 같아요). Windows 5.1에서 끝까지 동작하게 되는 것뿐이에요.

## Requirements

- REQ-1: The `install/install.ps1` script shall build every multi-part localized text with the `-join` operator over an array, with no `[string]::Concat` call left.
- REQ-2: The language menu of `install/install.ps1` shall return `ko` for the answer `2`, `ja` for `3` and `zh` for `4`, with all four choices printed, under Windows PowerShell 5.1 and under PowerShell 7.
- REQ-3: Every localized text that `install/install.ps1` printed before this change shall consist of the same code points after it.
- REQ-4: The `install-inspect` answer of the moai binary shall name `home_state_root` without the Windows verbatim prefix (`\\?\` and `\\?\UNC\`), every other path unchanged.
- REQ-5: IF the `home_state_root` that `install/install.ps1` reads from `install-inspect` begins with `\\?\` or `\\?\UNC\`, THEN the script shall strip the prefix before it uses the path.
- REQ-6: The `canonical_home` value that `install-inspect` passes to `normalize_home` and to the receipt lookups shall stay the canonical path, so the receipt and alias comparisons keep matching forms.
- REQ-7: Under Windows PowerShell 5.1 with a temporary HOME and a local `file://` release, `install/install.ps1` shall finish the install with exit code 0, also when `install-inspect` answers a prefixed `home_state_root`.

## Acceptance

테스트 이름은 구현 때 그대로 쓰는 제안이에요(바꾸면 Result에 적어요). "최소 N건"은 `Summary`의 실행 건수(skip 제외)예요.

- AC-1 (REQ-1) · 새 `tests/install_ps1_text_cli.rs`의 `no_string_concat_call_remains_in_install_ps1`(스크립트 텍스트에 `[string]::Concat`이 0번) · 최소 1건, 모든 OS · verify: `cargo nextest run --locked --offline --test install_ps1_text_cli -E 'test(=no_string_concat_call_remains_in_install_ps1)'`
- AC-2 (REQ-3) · 같은 파일의 `localized_texts_keep_their_code_points`: 수정 전 스크립트에서 뽑은 ko·ja·zh 문구 18개의 코드 포인트 목록을 고정값으로 들고, 수정 후 스크립트가 `-join` 식을 계산한 값과 같음을 비교해요(실행기는 `pwsh`, 없으면 `not_run`으로 명시 출력하고 PASS로 세지 않아요) · 최소 1건 · verify: `cargo nextest run --locked --offline --test install_ps1_text_cli -E 'test(=localized_texts_keep_their_code_points)'`
- AC-3 (REQ-4) · `src/install.rs` 단위 테스트 `home_state_root_text_has_no_verbatim_prefix`: verbatim 드라이브 모양 홈, verbatim UNC 모양 홈, 일반 Unix 경로를 넣어 JSON의 `home_state_root` 텍스트에 접두사가 없음을 확인 · 최소 3건(세 입력 각각), 모든 OS · verify: `cargo nextest run --locked --offline --lib home_state_root_text`
- AC-4 (REQ-5) · `tests/install_ps1_text_cli.rs`의 `script_strips_the_verbatim_state_prefix_before_use`(`$stateHome` 처리가 두 접두사를 벗기는 식을 담고 있음을 텍스트로 확인) · 최소 1건, 모든 OS · verify: `cargo nextest run --locked --offline --test install_ps1_text_cli -E 'test(=script_strips_the_verbatim_state_prefix_before_use)'`
- AC-5 (REQ-2) · 새 `tests/install_ps1_windows_cli.rs`(`#[cfg(windows)]`)의 `language_menu_returns_ko_for_2_under_windows_powershell_5_1`, `..._ja_for_3_...`, `..._zh_for_4_...` · 최소 3건. 각 테스트는 `powershell.exe`(5.1)를 `-NoProfile`로 불러 스크립트를 AST로 파싱하고 `Read-LanguageChoice`(와 의존 함수 `Read-Answer`·`Print-Info`·`Print-Warning`)만 꺼내 표준 입력으로 답을 넣어요. 먼저 `$PSVersionTable.PSVersion.Major -eq 5`를 단언해 `pwsh`로 잘못 돌아도 실패하게 해요. **macOS·Linux에서는 컴파일되지 않아 `not_run`이에요** · verify: Windows 실행에서 `cargo nextest run --locked --offline --test install_ps1_windows_cli -E 'test(~language_menu_returns)'`
- AC-6 (REQ-4) · `install_ps1_windows_cli.rs`의 `install_inspect_home_state_root_has_no_verbatim_prefix`(Windows, 실제 바이너리와 임시 HOME) · 최소 1건, Windows에서만 · verify: Windows 실행에서 `cargo nextest run --locked --offline --test install_ps1_windows_cli -E 'test(=install_inspect_home_state_root_has_no_verbatim_prefix)'`
- AC-7 (REQ-7) · `install_ps1_windows_cli.rs`의 `full_install_succeeds_under_windows_powershell_5_1`와 `full_install_succeeds_when_the_state_root_is_prefixed`(후자는 접두사를 붙여 답하는 가짜 `moai`를 써요) · 최소 2건, Windows에서만. 로컬 `file://` 릴리스 zip과 임시 HOME을 써요(기존 `install_script_cli.rs`의 가짜 릴리스 도우미를 옮기지 않고 필요한 부분만 새로 만들어요) · verify: Windows 실행에서 `cargo nextest run --locked --offline --test install_ps1_windows_cli -E 'test(~full_install_succeeds)'`
- AC-8 (REQ-6) · 기존 `install_cli.rs`의 `install_inspect_*`(`install_inspect_names_the_home_state_root_by_its_marker` 포함)와 `install_script_cli.rs`가 macOS·Linux에서 그대로 통과(기대값 변경 없음) · 두 파일 전부 · verify: `cargo nextest run --locked --offline --test install_cli --test install_script_cli`

### 수정 전에 단언이 실패하는 것을 남기는 방법

1. 테스트를 먼저 커밋하고(수정 전 트리) 모든 OS에서 도는 AC-1·AC-3·AC-4를 실행해 **실패 로그**를 `target/<name>/before-fix-*.log`에 남겨요. 그 `Summary` 줄(실패 N건)을 Result에 인용해요. 수정은 다음 커밋이에요.
2. Windows 전용 AC-5~AC-7은 수정 전 head에서 Windows CI로 한 번 돌려야 빨간 상태가 남아요. 이는 `candidate/**` 푸시가 필요하므로 사용자의 푸시 허락 뒤에만 해요. 허락이 없으면 "수정 전 빨강 미관측(not_run)"으로 적어요.
3. **AC-5가 수정 전에도 초록이면** `Concat`은 원인이 아니에요. 그때는 수정으로 넘어가지 않고 SPEC을 개정해 실제 원인(5.1의 `[char]` 오버로드가 아닌 다른 지점)을 다시 찾아요.

### Windows에서만 증명되는 것 · not_run

AC-5·AC-6·AC-7은 macOS에서 컴파일되지 않아요. 로컬 레인은 `not_run`으로 적고, 증거는 아래 CI 실행이에요. 이 셋이 `not_run`인 동안 카드 기준 1·3은 "met"이 아니에요(앞선 SPEC-20261211의 AC-3 방식처럼 열어 둬요).

### CI에서 PowerShell 5.1을 돌리는 방법 (제안)

릴리스 리허설(`release-rehearsal.yml`의 `check-windows-x86_64`, runner `windows-2025`)과 카드 체크의 Windows 잡은 이미 nextest를 돌려요. Windows 러너에는 `powershell.exe`(5.1)가 OS와 함께 있으므로, AC-5~AC-7을 `#[cfg(windows)]` Rust 테스트로 `powershell.exe`를 직접 불러 돌리면 **워크플로 파일을 바꾸지 않고** 기존 Windows 체크에 들어가요(`.github/workflows/**`는 이 SPEC의 쓰기 범위 밖이에요). 테스트가 5.1을 단언하므로 러너 이미지가 바뀌어 `powershell.exe`가 없거나 버전이 다르면 skip이 아니라 **실패**해요. 대안(별도 워크플로 단계에서 `powershell -File install.ps1`을 돌림)은 `release*.yml`·`candidate-target.yml`(tier-2 floor)을 건드리므로 더 큰 SPEC이 필요해서 제안하지 않아요.

### 기존 테스트 기대값

이 변경으로 **바꿀 기존 기대값은 없어요**(`Concat`을 읽는 테스트가 없고, 줄 번호로 `install.ps1`을 인용하는 테스트도 없음을 `grep`으로 확인했어요). 스크립트 텍스트를 읽는 테스트는 구현 때 아래를 다시 돌려 확인하고, 바뀌는 것이 있으면 이유와 함께 이 목록에 더해요: `install_script_cli.rs`, `install_cli.rs`, `install_archive_cli.rs`, `docs_installer_paths.rs`, `cargo_manifest_facts.rs`, `skill_text_citations.rs`, `update_go_aside.rs`, `omp_launcher_removed.rs`, `host_small_fixes_cli.rs`, `tests/card/release_glibc_baseline.rs`, `tests/card/release_branch_version.rs`. `tests/repo_scans_table.rs:107`·`:860`은 `install/install.ps1`을 읽는 테스트를 스캔 표에 올리는 곳이므로, 새 테스트가 스크립트를 읽으면 `tools/repo_scans.json`에 항목이 필요할 수 있어요(구현 때 `check affected --list`로 확인).

## Interview

- Q1: 카드를 둘로 나눌까요(#3267은 리허설이 필요 없음) 하나로 할까요? → A: 기본: 둘(이 SPEC은 #3269만). 사용자 확인 대기.
- Q2: `Concat` 고치는 범위는? → A: 기본: 18곳 전부(검사 가능한 규칙 하나). 대안: 147–148만.
- Q3: 오류 2는 바이너리와 스크립트 양쪽에서 벗길까요? → A: 기본: 양쪽(이미 배포된 버전도 설치되게). 대안: 바이너리만.
- Q4: 이 SPEC을 승인할까요(tier 2: `install/install.ps1`, `src/install.rs`가 릴리스 경로)? → A: 사용자 승인 대기(승인 digest는 리더가 `moai spec show`로 읽어요).

## Non-goals

- #3267(`card adopt`·`--continue`의 verbatim 비교)는 다른 SPEC·카드예요.
- 설치 스크립트의 문구·흐름·언어 목록은 바꾸지 않아요.
- `install.sh`와 `.github/workflows/**`는 건드리지 않아요.

## Scope

- write: `install/install.ps1`, `src/install.rs`, `tests/install_ps1_text_cli.rs`, `tests/install_ps1_windows_cli.rs`, 이 SPEC 폴더. 새 테스트가 스캔 표에 걸리면 `tools/repo_scans.json`(공유 파일이면 `card line-lease`로).
- forbidden: `.github/workflows/**`, `tools/*.sh`, `src/card/**`(#3267은 다른 SPEC·카드), 이미 배포된 릴리스 자산.

## Plan

1. 테스트 먼저(수정 전 트리): `install_ps1_text_cli.rs`와 `src/install.rs` 단위 테스트, 그리고 `install_ps1_windows_cli.rs`. 모든 OS 테스트의 실패 로그를 남겨요.
2. `install/install.ps1`: `Concat` 18곳을 `-join @(…)`으로 바꿔요(코드 포인트 목록은 그대로). `:773` 근처에서 `\\?\UNC\`(→ `\\`)와 `\\?\`를 벗겨요.
3. `src/install.rs`: `home_state_root`를 `plain_path`로 감싸요(`canonical_home`은 그대로).
4. `cargo fmt --all` 후 `check affected --card`, 그리고 `install/install.ps1`이 릴리스 경로이므로 리허설(`ci-check --rehearsal`, 푸시 허락 뒤)이 필요해요.
5. SPEC Result에 AC별 met·not_run과 근거를 적어요. Windows 증거는 리허설 run으로 채워요.

## Risks

- `Concat` 18곳을 바꿔도 5.1 실패의 원인이 다르면 같은 증상이 남아요. 그래서 AC-5를 수정 전 빨강으로 먼저 관측하도록 정했어요(위 3번 규칙).
- `-join`은 `[char]`를 문자열로 바꾸는 방식이 `Concat`과 달라질 수 있어요. AC-2가 코드 포인트 동일성을 잡아요.
- 접두사 제거를 스크립트에서 하므로 `\\?\UNC\서버\공유`가 `\\서버\공유`가 되는 점이 의도예요(REQ-5).
- 가짜 `moai`로 접두사를 흉내 내는 테스트(AC-7)는 실제 바이너리의 출력과 어긋날 수 있어서 AC-6이 실제 바이너리로 한 번 더 보여요.

## Decisions

- D-1: 카드는 #3269 하나만 이 SPEC으로 해요(#3267은 별도 SPEC·카드). 기본값, 사용자 확인 대기.
- D-2: `Concat` 18곳을 모두 `-join`으로 바꿔요(검사 가능한 규칙 하나). 기본값, 사용자 확인 대기.
- D-3: `\\?\` 접두사는 바이너리와 스크립트 양쪽에서 벗겨요(이미 배포된 버전도 설치되게). 기본값, 사용자 확인 대기.

## Result

구현은 승인 뒤 커밋 둘이에요(base `a843861f0383622be03c4755baec2c51ba824689`). 테스트가 먼저(`2d5a4b7d43a62209dfb05289082014af4a5e3389`), 수정이 다음(`a200fd2454735b2d043914147d1f6dc5f1cddcc0`)이에요. 로그는 레인 워크트리의 `target/sarah-c1166/`에 있어요(카드가 열려 있는 동안만 남아요).

Windows 증거는 `windows-check` 실행(PowerShell 5.1, `binary(install_ps1_windows_cli)` 6건)이에요.

- AC-1 met: 수정 전 `no_string_concat_call_remains_in_install_ps1`가 `18 Concat call(s) remain`으로 실패(`before-fix-2.log`), 수정 후 통과(`after-fix-1.log`).
- AC-2 met: 이 Mac의 `pwsh` 7에서 `localized_texts_keep_their_code_points`가 메뉴 1개와 참여 질문·별 안내 각 4개 언어, 모두 9개 문구를 수정 전 스크립트에서 뽑은 값과 코드 포인트까지 비교해요. 수정 전에도 후에도 통과해요(고정용이라 빨강이 아니에요). `pwsh`가 없는 실행에서는 `not_run:`을 출력하고 통과로 세지 않아요.
- AC-3 met: `home_state_root_text_has_no_verbatim_prefix` 하나가 드라이브형·UNC형·유닉스 경로 세 입력을 단언해요(SPEC은 입력마다 한 건으로 적었어요). 수정 후 통과. 수정 전 단언 실패는 이음새를 `home_state_root_value(state_root)`(접두사만 벗기는 순수 함수)로 바꾼 뒤의 모양에서 `plain_path`를 뺀 변이 E로 다시 확인했어요(`mutant-E.log`, `1 failed`). 처음 모양의 수정 전 로그는 `before-fix-2.log`에 있고 `drive form kept the prefix`로 실패했어요.
- AC-4 met: `script_strips_the_verbatim_state_prefix_before_use`가 수정 전 실패, 수정 후 통과. 텍스트 확인에 더해 `remove_verbatim_prefix_strips_both_forms_and_keeps_other_paths`가 `pwsh`로 함수를 실제 실행해 다섯 입력의 결과를 비교해요(SPEC에 없던 추가 테스트).
- AC-5 met: 고친 뒤 run 50937201485(`6b1ceca16a73`)에서 ko·ja·zh 메뉴 3건 통과(6건 모두 통과). 고치기 전 run 50937196705(`2d5a4b7d43a6`)에서는 6건 중 6건 실패했고, 메뉴 3건은 `[string]::Concat` 줄의 `ArgumentNullException`이었어요. 옛 바이너리 run 50940891036에서도 메뉴 3건 통과.
- AC-6 met: run 50937201485에서 `install_inspect_home_state_root_has_no_verbatim_prefix` 통과. 고치기 전 run 50937196705와 옛 바이너리 run 50940891036에서는 `verbatim prefix kept: \\?\C:\...`로 실패해요.
- AC-7 partial: 첫 테스트 `full_install_succeeds_under_windows_powershell_5_1`은 run 50937201485에서 통과하고, 고치기 전 run 50937196705에서는 `Join-Path`의 `"drive"` 인수 null로 실패했어요. SPEC에 적힌 두 번째 테스트 `full_install_succeeds_when_the_state_root_is_prefixed`는 없어요. 그 상황(접두사를 붙여 답하는 바이너리로 설치)은 옛 바이너리 비교 커밋 `f38184dba5bc`(`src/install.rs`만 `a843861f0383`)의 run 50940891036 한 번으로 확인했어요: 6건 중 5건 통과(전체 설치 포함), 접두사를 보여 주는 1건만 실패. 계속 지켜 주는 테스트는 함수 단위 테스트뿐이에요.
- AC-8 met: `install_cli`, `install_script_cli`, `install_archive_cli`, `docs_installer_paths`, `cargo_manifest_facts`, `skill_text_citations`, `update_go_aside`, `omp_launcher_removed`, `host_small_fixes_cli` 9개 바이너리 174건이 기대값 수정 없이 통과(`after-fix-ac8.log`, 164.6초).

수정 전 실패 로그(`before-fix-2.log`, head `2d5a4b7d43a6…`): `5 tests run: 1 passed, 4 failed`. 실패 넷은 모두 단언 실패예요(컴파일 오류·시간 초과·0건 선택 아님). 첫 실행(`before-fix-1.log`, 앞선 head)은 `pwsh`가 테스트용 HOME에 캐시를 만들어 HOME 가드가 실패로 처리해서, `pwsh`에 임시 HOME을 따로 주도록 테스트를 고치고 같은 커밋에 합쳤어요(푸시 전).

변경한 곳: `install/install.ps1`의 `[string]::Concat` 18곳을 `(-join @(…))`로(남은 `::Concat` 0), 접두사를 벗기는 `Remove-VerbatimPrefix` 함수와 `$stateHome`에서의 사용; `src/install.rs`의 `home_state_root`를 `plain_path`로 감싼 `home_state_root_value`(`canonical_home`은 그대로). 새 파일은 `tests/install_ps1_text_cli.rs`, `tests/install_ps1_windows_cli.rs`예요.

### SPEC과 달라진 것

- AC-7의 두 번째 테스트 `full_install_succeeds_when_the_state_root_is_prefixed`는 만들지 않았어요. 접두사를 붙여 답하는 가짜 `moai.exe`는 컴파일러 없이 만들 수 없어서, 같은 규칙(REQ-5)을 Windows PowerShell 5.1에서 직접 실행하는 `verbatim_prefix_is_stripped_under_windows_powershell_5_1`로 바꿨어요. 수정 전 바이너리(접두사를 붙여 답하는 쪽)를 쓰는 설치 실행은 run 50940891036으로 한 번 확인했고, 회귀를 막는 테스트로는 남아 있지 않아요.
- AC-7의 첫 테스트는 가짜 `moai`가 아니라 이 빌드의 실제 `moai.exe`를 zip으로 묶어 써요. 그래서 수정 전 스크립트와 바이너리에서는 실제 `\\?\` 답이 나오는 경로를 지나요.
- 기존 테스트 기대값 바꾼 것은 없어요. 표 가드 셋이 걸려서 가드가 안내한 방식으로 맞췄어요: `tools/repo_scans.json`의 `reads-shipped-files`(범위에 `install/install.ps1`이 이미 있어요)에 새 테스트 두 개를 `card line-lease`로 더했고, Windows 테스트의 `.moai` 문자열은 `moai_cli::home_root::MOAI_DIR`로 바꿨어요.
- 카드 체크가 head `e2983d0d244ebf0cefde27e99d1de70dc24962df`에서 `result=FAIL`이었어요. 원인은 `home_write_scan::every_home_root_use_in_product_code_is_classified`: 이음새 함수가 `home_root::path` 호출을 `inspect`에서 옮겨 와 분류표와 달라졌어요. 호출을 `inspect`에 되돌리고 이음새는 접두사를 벗기는 부분만 갖게 해서 분류표는 바꾸지 않았어요.
- Windows 테스트는 `powershell.exe`가 없으면 건너뛰지 않고 실패하고, 버전이 `5.1`로 시작하지 않아도 실패해요. 실행마다 `powershell.exe PSVersion = <값>`을 테스트 출력에 남겨요.

### 열려 있는 것

- 5.1에서 `[string]::Concat` 줄이 `ArgumentNullException`(`argument`)으로 실패하는 것은 사용자의 푸시 허락 뒤 run 50937196705에서 관측했어요(구현 뒤에 수정 전 커밋을 돌린 것이에요). `[char]` 인자에서 어느 오버로드가 골라지는지는 확인하지 않았어요.
- 카드 기준 1·3은 run 50937201485를 근거로 met이에요.
- 릴리스 경로(`install/install.ps1`)라서 필요한 세 OS 리허설(`ci-check --rehearsal`)은 `not_run`이에요.
- `irm … | iex` 방식의 설치는 `not_run`이에요.

### guard-mutant (tier 2)

`install/install.ps1`에 변이 넷을 따로 넣어 `install_ps1_text_cli`의 해당 테스트를 돌렸고, 모두 종료 코드 100으로 실패했어요(`mutant-A..D.log`, 복구 뒤 `git status` 깨끗). 바이너리 쪽은 변이 E(`home_state_root_value`에서 `plain_path`를 뺌)가 `home_state_root_text_has_no_verbatim_prefix`를 실패시켜요(`mutant-E.log`, 종료 코드 100, 복구 뒤 `git diff`는 수정 head와 같아요).
