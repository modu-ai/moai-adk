---
id: SPEC-20261201-install-probe-home
title: "설치 확인 실행에 실제 홈 대신 임시 홈 주기"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-02
  basis: "원장 노트 12160(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. '설치된 moai 파일을 한 번 실행해 볼 때 실제 홈 폴더를 알려 주는데 어떻게 할까요?' 에 '빈 임시 폴더를 홈으로 (추천)', 이 설계 문서 첫 번째 개정의 승인 질문에 '승인 (추천)'. 노트의 묶는 값은 revision 1, head 1fd58eccd737e8b3eeffdaa25a52d2abc08d480e, 아래 digest 예요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:67a69caf06b3d8bf9cd9478281fdf0ac85be486ae0821d3b501cd2bb84da5791"
---

# 설치 확인 실행에 실제 홈 대신 임시 홈 주기

## Intent

MoAI 는 PATH 나 설치 자리에서 찾은 `moai` 파일이 Rust 빌드인지 알려고 그 파일을 `--version` 이나 `statusline --help` 로 직접 실행해요(설치 확인, 이 SPEC 에서는 "확인 실행"). 훅 설치, 상태 줄 쓰기, Go 설정 정리의 런처 확인, 업데이트의 링크 전환이 이 실행을 써요. 지금은 세 곳이 실제 홈 폴더를 그대로 넘겨요. 낯선 프로그램이 홈 아래에 쓰지 않는다는 확인은 없어요. 홈 쓰기 스캔(`SPEC-20261201-home-scan-remaining-misses`)이 이것을 남은 알림 한 줄로 남겼어요. 확인 실행의 프로그램이 받는 홈을 매번 새 빈 임시 폴더로 바꾸고 끝나면 지워서, 그 프로그램이 홈에 무엇을 쓰든 실제 홈에 닿지 않게 해요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

측정(2026-12-01 UTC, 통합 tip `238773f954` 위, 임시 홈 픽스처, 이 워크트리의 측정 테스트, cargo 실행):

| 호출 | 프로그램이 본 `HOME` | 홈 아래에 쓴 것 |
| --- | --- | --- |
| 이 빌드의 `--version` 과 `statusline --help` | 임시 폴더 | 없음(홈과 작업 폴더 항목 0개) |
| 훅 설치 판정 | 넘겨받은 홈 | 있음(픽스처 프로그램이 쓴 파일) |
| 상태 줄 판정 | 넘겨받은 홈 | 있음 |
| Go 설정 정리의 런처 확인 | 넘겨받은 홈 | 있음 |
| 설치 목록(`install-inspect`) | 비어 있음 | 없음 |

재지 않은 것: 업데이트의 링크 전환 호출, Windows·Linux, 프로그램이 `HOME` 변수가 아니라 사용자 정보에서 홈을 찾는 경우, Go 빌드(저장소 규칙으로 실행하지 않아요). 이 빌드가 홈에 쓰지 않는다는 측정은 이 빌드만의 사실이고, 찾은 프로그램이 무엇이든 그렇다는 증거가 아니에요.

용어:

- 확인 실행: 찾은 파일을 `--version` 이나 `statusline --help` 한 인자로 한 번 실행하고 첫 줄만 읽는 일(`src/install.rs` 의 `probe_args_env`).
- 임시 홈: 확인 실행 한 번마다 시스템 임시 자리에 새로 만들고 그 뒤 지우는 빈 폴더.

## Docs

- 확인 실행의 프로그램은 실제 홈 폴더를 받지 않아요. 비어 있는 임시 폴더가 홈이고 작업 폴더예요. 끝나면 그 폴더는 지워져요.
- 달라지는 점: 홈 폴더를 뒤져서 진짜 `moai` 를 찾아 실행하는 직접 만든 래퍼 스크립트는 우리 빌드로 읽히지 않아요. 그러면 훅과 상태 줄은 쓰이지 않고 보류 이유가 나와요. 진짜 `moai` 를 PATH 맨 앞에 두면 풀려요.
- 막지 못하는 것: 프로그램이 홈이 아닌 경로를 직접 지정해 쓰는 일이에요.
- 속하는 개념: 설치 확인, 홈 쓰기 스캔.

## Non-goals

- 프로그램을 가두는 일(샌드박스)이나 파일 시스템 쓰기 차단은 하지 않아요.
- 확인 실행의 인자, 시간 제한, 출력 길이 제한, 고정 PATH, 프로젝트 안 파일을 실행하지 않는 규칙은 바꾸지 않아요.
- 공개 함수의 시그니처는 바꾸지 않아요. 더는 쓰이지 않는 `home` 인자를 없애는 일은 따로 해요.
- 홈 쓰기 스캔의 판정 규칙이나 전환값을 바꾸지 않아요. 전환(enforce)은 이 SPEC 이 아니에요.
- 래퍼 스크립트를 위한 우회(홈 일부를 복사하거나 링크하는 일)는 하지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the install probe starts a found program, the probe shall give that program a new empty temporary folder as its `HOME`.
- REQ-2 (REQ-1): IF the temporary folder cannot be made, THEN the probe shall start no program and report no output.
- REQ-3: When the found program has ended or has been stopped at the time limit, the probe shall remove the temporary folder without following a link inside it. · failure: none — a folder that cannot be removed stays in the temporary place and changes no answer
- REQ-4: The probe shall start the found program with a cleared environment that holds only the fixed `PATH` and the temporary folder as `HOME` (and on Windows `USERPROFILE` and `SYSTEMROOT`).
- REQ-5: The probe shall start the found program with the temporary folder as its working folder.
- REQ-6: When a found program prints no Rust signature under the temporary `HOME`, the callers of the probe shall report it as they report any program that is not the Rust build. · failure: none — nothing is written on that answer
- REQ-7: The `home_write_scan` test shall hold one process start entry for the probe whose reason names the temporary `HOME` and the test that checks it.
- REQ-8: The `home_write_scan` test shall report no remaining line for the probe.

## Acceptance

- AC-1 (REQ-1): 이 빌드의 `--version` 과 `statusline --help` 를 임시 홈에서 실행해도 홈과 작업 폴더에 아무것도 남지 않아요. 측정한 사실을 고정하는 테스트라 고치기 전에도 통과해요. · verify: `cargo nextest run --offline --locked --test install_probe_home_cli -E 'test(this_build_writes_nothing_below_a_temporary_home)'`
- AC-2 (REQ-1, REQ-4, REQ-5): 훅 설치 판정, 상태 줄 판정, 런처 확인, 링크 전환의 확인 실행마다 픽스처 프로그램이 받은 `HOME` 은 넘긴 홈이 아니고 시작할 때 비어 있고 작업 폴더와 같으며, 환경 변수 이름이 정해진 것뿐이고, 넘긴 홈 아래에 아무것도 생기지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test install_probe_home_cli -E 'test(a_found_program_gets_a_home_of_its_own_from_every_probe)'`
- AC-3 (REQ-3): 프로그램이 끝났을 때와 시간 제한에 걸려 멈췄을 때 모두 임시 폴더가 사라지고 시간 제한에 걸린 답은 그대로예요. · verify: `cargo nextest run --offline --locked --test install_probe_home_cli -E 'test(the_temporary_home_is_removed_after_the_program_ends_or_is_stopped)'`
- AC-4 (REQ-3): 프로그램이 임시 홈 안에 바깥 폴더로 가는 링크를 심어도 지울 때 따라가지 않아서 바깥 폴더의 파일이 남아요. · verify: `cargo nextest run --offline --locked --test install_probe_home_cli -E 'test(a_link_inside_the_temporary_home_is_not_followed_when_it_is_removed)'`
- AC-5 (REQ-2): 임시 폴더를 만들 수 없으면 프로그램이 시작되지 않고 출력이 없는 답이에요(unix). · verify: `cargo nextest run --offline --locked --test install_probe_home_cli -E 'test(no_program_starts_when_the_temporary_folder_cannot_be_made)'`
- AC-6 (REQ-6): 홈 폴더 안의 진짜 `moai` 를 찾아 실행하는 래퍼는 임시 홈에서는 찾지 못해 Rust 로 읽히지 않고 보류 쪽 답이 나와요. 이전 테스트의 그 부분을 새 동작으로 바꾼 테스트예요. · verify: `cargo nextest run --offline --locked --test binary_state_cli -E 'test(the_probed_moai_gets_a_home_of_its_own)'`
- AC-7 (REQ-7, REQ-8): 저장소 스캔 실행이 확인 실행 함수에 남은 알림 줄을 내지 않고, 그 함수의 프로세스 시작 항목이 닿는 수와 이유와 함께 있어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(the_install_probe_process_start_is_held_by_its_entry)'`
- AC-8 (REQ-1, REQ-6): 이웃 테스트가 모두 통과해요. · verify: `cargo nextest run --offline --locked --test install_probe_home_cli --test binary_state_cli --test status_line_cli --test update_switch_cli --test go_settings_cli --test install_candidates --test home_write_scan`
- AC-9 (REQ-4): 확인 실행의 상수와 단위 테스트가 통과해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(install::)'`

## Scope

- write: `.moai/specs/SPEC-20261201-install-probe-home/spec.md`
- write: `src/install.rs`
- write: `src/status_line.rs`
- write: `src/go_settings_clean.rs`
- write: `src/update/switch.rs`
- write: `tests/install_probe_home_cli.rs`
- write: `tests/binary_state_cli.rs`
- write: `tests/home_write_scan.rs`
- write: `docs/guide/_inbox/SPEC-20261201-install-probe-home.md`
- write: `tests/areas.toml` — 공유 파일이라 card line-lease 로 새 테스트 파일의 행만 써요.
- read-only: `src/hooks.rs`
- read-only: `src/hook_legacy.rs`
- read-only: `src/main.rs`
- read-only: `tests/status_line_cli.rs`
- read-only: `tests/update_switch_cli.rs`
- forbidden: 설치된 HOME 과 실제 사용자 설정, 이 컴퓨터에 설치된 moai 나 Go 빌드의 실행, `moai-adk-go` 쓰기

## Plan

1. 실패하는 테스트를 `tests/install_probe_home_cli.rs` 에 먼저 넣어요. 지금 있는 측정 테스트를 AC-1~AC-5 로 바꾸고, AC-6 은 `tests/binary_state_cli.rs` 의 래퍼 테스트를 새 동작으로 바꿔요. 실패를 기록해 커밋해요(승인 뒤).
2. `src/install.rs` 의 확인 실행에서 호출자가 넘기는 환경 인자를 없애고, 임시 폴더(`tempfile`)를 만들어 `HOME`(Windows 는 `USERPROFILE` 도)과 작업 폴더로 주고, 프로그램이 끝나거나 멈춘 뒤에 폴더 값을 떨어뜨려 지워요. 폴더를 못 만들면 시작하지 않아요. 이 함수의 설명 주석(`@MX:WARN` 포함)을 새 동작에 맞춰요.
3. 호출 네 곳(`install.rs` 의 PATH 판정, `status_line.rs`, `go_settings_clean.rs`, `update/switch.rs`)이 더는 홈을 넘기지 않게 바꿔요. 공개 함수의 시그니처는 두고, 쓰이지 않게 된 인자는 이름 앞에 밑줄을 붙여 설명 주석에 이유를 적어요.
4. `tests/home_write_scan.rs` 에서 확인 실행의 프로세스 시작 항목(닿는 수는 실행해서 센 값)과 이유를 더하고 AC-7 의 테스트를 넣어요. 주석(`probe_args_env` 에 항목이 없다는 설명)을 고쳐요.
5. 안내 초안, `tests/areas.toml` 행(라인 리스)을 쓰고, 이웃 테스트와 `moai check affected --card` 를 돌려요. 위험 경로 실행(지우기와 프로세스 시작)은 AC-3~AC-5 의 임시 폴더 테스트가 해요: 링크, 멈춘 자식, 만들 수 없는 임시 자리. 새 가드 테스트마다 뮤턴트를 한 번씩 돌려요(커밋한 뒤).

## Risks

- 이름 바꾸기용 래퍼 스크립트(홈 안의 `moai` 로 보내는 것)를 PATH 앞에 둔 사용자는 이 변경 뒤에 훅과 상태 줄 쓰기가 보류돼요. 이 저장소의 예전 측정 파일에 그런 래퍼가 하나 있어요. 이 컴퓨터에 지금도 있는지는 홈을 읽지 않아서 확인하지 않았어요.
- 프로그램이 `HOME` 변수가 아니라 사용자 정보에서 홈을 찾으면 실제 홈에 쓸 수 있어요(재지 않았고 unverified).
- 임시 폴더를 확인 실행마다 만들고 지워요. 설치 목록은 후보 최대 64개를 확인해서 폴더 만들기와 지우기가 그만큼 늘어요(지연은 재지 않았어요).
- 시스템 임시 자리가 실제 홈 아래에 있으면 임시 홈도 그 아래에 생겼다 지워져요. 프로그램이 임시 홈 밖을 직접 지정해 쓰는 일은 여전히 막지 못해요.
- Windows 에서는 `USERPROFILE` 만 바꾸고 레지스트리나 토큰에서 홈을 찾는 프로그램은 막지 못해요(Windows 는 실행하지 않았어요).
- 스캔 항목은 닿는 수와 이유만 맞으면 조용해서, 읽는 함수가 바뀌어도 수가 같으면 못 잡아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 확인 실행의 프로그램에 빈 임시 폴더를 홈으로 줘요. 래퍼 스크립트가 홈에서 진짜 `moai` 를 찾지 못하는 것을 받아들여요 (대안: 지금처럼 실제 홈을 줘서 래퍼를 계속 인식하고 위험을 받아들이는 항목을 둠, 우리 링크만 실제 홈을 주고 나머지는 임시 홈). 사용자 확인이 필요해요 | 낯선 프로그램이 홈에 쓰지 않는다는 확인은 이 방법밖에 보일 수 없어요. 카드 기준의 앞쪽 안이에요 | 호출자가 홈을 넘기던 이전 동작을 되돌려요 |
| D-2 | 알림 줄은 코드가 임시 홈을 주고 테스트가 그것을 확인한 뒤 프로세스 시작 항목의 이유로 막아요. 스캔 규칙은 바꾸지 않아요 (대안: 항목 없이 사라지게 스캔이 임시 홈 모양을 알아보도록 규칙을 더함). 리더 확인이 필요해요: 카드 기준은 "예외 항목 없이"라고 쓰는데, 스캔은 `Command::new` 가 있으면 홈 처리와 상관없이 줄을 내요 | 이전 SPEC 의 D-8 이 위험을 받아들이는 항목을 막고 확인한 이유가 있는 항목을 허용해요. 항목의 이유는 이 변경이 처음으로 참이 돼요 | 항목을 빼고 규칙 변경을 따로 해요 |
| D-3 | 임시 폴더는 시스템 임시 자리에 만들고 지워요. 쓸 수 없는 가짜 경로를 주는 방법은 쓰지 않아요 (대안: 존재하지 않는 경로를 홈으로 줌) | 카드가 임시 홈을 말해요. 쓸 수 없는 경로는 정상 프로그램도 시작에서 실패할 수 있어요 | 경로를 바꿔요 |
| D-4 | 임시 폴더를 작업 폴더로도 줘요 (대안: 지금처럼 시스템 임시 자리) | 시스템 임시 자리가 실제 홈 아래면 상대 경로 쓰기가 홈에 닿아요 | 작업 폴더만 되돌려요 |
| D-5 | 공개 함수의 시그니처는 두고 쓰이지 않는 인자는 밑줄로 남겨요. 인자 정리는 따로 해요 | 바꾸면 호출 파일이 늘어 확인 범위가 넓어져요 | 인자를 없애요 |

## Interview

- Q1: 왜 이 작업을 여나요? → A: 홈 쓰기 스캔의 첫 랜딩에서 이 한 줄이 남아 전환을 막고 있어요. 리더가 이 일을 따로 잡았어요.
- Q2: D-1 과 개정 1 승인은? → A: 원장 노트 12160(리더 기록)에 따르면 사용자가 빈 임시 폴더를 홈으로 주는 안을 고르고 개정 1 을 승인했어요. 레인은 그 선택을 직접 보지 않았어요.
- Q3: 카드 기준 "예외 항목 없이 알림 줄이 사라짐"은 어떻게 하나요? → A: 같은 노트의 리더 확인(가)에 따라 D-2 의 기본값으로 가요. 스캔 구조상 항목 없이는 줄이 사라지지 않아서, 리더가 새 기준(확인 실행이 임시 홈을 받는다는 것을 Rust 테스트가 확인하고 스캔 표의 항목이 그 테스트를 이유로 가리킴)을 더하고 옛 기준은 withdraw 해요.
- Q4: 겹치는 파일(`go_settings_clean.rs`, `home_write_scan.rs`)은요? → A: 같은 노트의 리더 확인(나)에 따라 몇 줄만 고치고 랜딩 때 리더가 합쳐요.

## Result

- AC-1: met — `this_build_writes_nothing_below_a_temporary_home` 통과(RED 실행에서도 통과하는 측정 고정 테스트), 새 head 에서 이웃 테스트 130개 실행 중 통과
- AC-2: met — `a_found_program_gets_a_home_of_its_own_from_every_probe` 가 RED 에서 실패하고(HOME 이 넘긴 홈) 구현 뒤 통과해요, 훅 판정·상태 줄·런처 확인·링크 전환·설치 목록 다섯 호출처
- AC-3: met — `the_temporary_home_is_removed_after_the_program_ends_or_is_stopped` 통과(끝났을 때와 300ms 제한에 멈췄을 때, 멈춘 답은 `wrong_generation`/`unknown`/`null`)
- AC-4: met — `a_link_inside_the_temporary_home_is_not_followed_when_it_is_removed` 통과(바깥 폴더의 `keep` 파일 유지)
- AC-5: met — `no_program_starts_when_the_temporary_folder_cannot_be_made` 통과(읽기 전용 TMPDIR, 쓸 수 있는 사용자는 건너뛰어요)
- AC-6: met — `the_probed_moai_gets_a_home_of_its_own` 통과(진짜 moai 를 홈 아래에서 찾는 shim 이 `wrong_generation`/`go`)
- AC-7: met — `the_install_probe_process_start_is_held_by_its_entry` 통과(`probe_args_env` 항목 4, 이유에 임시 HOME 과 테스트 이름)
- AC-8: met — install_probe_home_cli, binary_state_cli, status_line_cli, update_switch_cli, go_settings_cli, install_candidates, home_write_scan 130개 실행 130개 통과
- AC-9: met — `cargo nextest run --lib -E 'test(install::)'` 7개 실행 7개 통과
