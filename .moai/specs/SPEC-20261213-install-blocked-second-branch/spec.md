---
id: SPEC-20261213-install-blocked-second-branch
title: "설치기가 막힌 스킬 폴더를 최신으로 보고하지 않아요"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "카드 결정 노트 15038과 결정 기록 314행(리더 기록): 사용자가 리더 채팅에서 '승인, ps1도 같이 (Recommended)'를 골랐어요. 레인은 옮기기 전에 head ab5accc88f에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:97191c9bd91afa6dba9343cff149d5c02e5e00c1361d4848c0a93bd89a5d88ab"
---

# 설치기가 막힌 스킬 폴더를 최신으로 보고하지 않아요

## Intent

v3(Go 세대)를 쓰던 사람이 v4를 설치할 때, 설치기는 `moai update --json` 미리보기를 읽고 스킬·에이전트를 깔아 줘요. 그런데 `~/.claude/skills/moai`가 v3 폴더라서 `moai update`가 그 호스트를 막고 아무것도 쓰지 않은 채 "적용할 것 없음"으로 답하면, 설치기가 "이미 설치되어 있고 최신이에요"라고 말해요. 거짓 성공 줄이에요. `install.sh`의 첫 읽기에는 막힘 검사가 있는데, 홈 정리(`--confirm-home`) 뒤에 다시 읽는 두 번째 읽기에는 없어요. `install.ps1`에는 두 읽기 모두 없어요. v3 사용자는 스킬이 v3 그대로인데 설치가 잘 끝났다고 믿게 돼요. 두 설치기가 두 읽기 모두에서 막힘을 사실대로 말하고 끝내는 명령을 알려 주게 해요. 새 설치 경로 점검(v3 → v4 종단 테스트)이 찾은 구멍이에요.

## Docs

- 설치 끝에 "이미 설치되어 있고 최신이에요" 대신 막힌 이유와, 막힌 호스트를 끝내는 명령(`moai update --confirm <digest> --confirm-backup-replace <token>`)이 나와요. 옛 폴더는 날짜 붙은 백업으로 옮겨지고 아무것도 지워지지 않아요.
- 막힘이 없으면 지금처럼 "이미 설치되어 있고 최신이에요"가 나와요.
- 속하는 개념: 설치기의 스킬·에이전트 설치 단계.

## Non-goals

- `moai update`의 막힘 판정, 안내 토큰, `--confirm-backup-replace` 동작을 바꾸는 것.
- 막힌 호스트를 설치기가 스스로 백업·교체하는 것(사람이 명령을 돌려요).
- 막힘 글의 "Go 세대" 표현을 바꾸는 것.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a preview that has nothing to apply names a blocked host, `install.sh` shall print the blocked reason and not the up-to-date line, after the first preview and after the one read again following the home clean-up. · failure: none — 출력 글만 바뀌고 아무것도 쓰지 않아요.
- REQ-2: When that preview also carries a backup-replace token and a plan digest, `install.sh` shall print the finishing `moai update --confirm <digest> --confirm-backup-replace <token>` command. · failure: none — 토큰이나 digest가 없으면 명령 없이 이유만 보여요.
- REQ-3: When a preview that has nothing to apply names a blocked host, `install.ps1` shall print the blocked reason and not the up-to-date line, after the first preview and after the one read again following the home clean-up. · failure: none — 출력 글만 바뀌고 아무것도 쓰지 않아요.
- REQ-4: When that preview also carries a backup-replace token and a plan digest, `install.ps1` shall print the finishing `moai update --confirm <digest> --confirm-backup-replace <token>` command. · failure: none — 토큰이나 digest가 없으면 명령 없이 이유만 보여요.
- REQ-5: When a preview that has nothing to apply names no blocked host, both installers shall print the up-to-date line as they do now. · failure: none — 막힘 검사가 아무 줄도 더하지 않아요.

## Acceptance

- AC-1 (REQ-1): 첫 읽기가 "적용할 것 없음 + 막힌 호스트"인 임시 HOME 설치의 출력에 막힌 이유가 있고 "already installed and up to date"가 없어요 · verify: `cargo test --locked --offline --test install_script_cli a_blocked_host_is_not_reported_up_to_date`
- AC-2 (REQ-1): 홈 정리 뒤 다시 읽은 미리보기가 "적용할 것 없음 + 막힌 호스트"여도 같아요 · verify: `cargo test --locked --offline --test install_script_cli a_blocked_host_is_not_reported_up_to_date`
- AC-3 (REQ-2): 두 경우 모두 출력에 `--confirm <digest> --confirm-backup-replace <token>`이 든 명령이 있어요 · verify: `cargo test --locked --offline --test install_script_cli a_blocked_host_is_not_reported_up_to_date`
- AC-4 (REQ-3, REQ-4): PowerShell 설치기도 같은 두 경우에 이유와 명령을 보여 주고 최신 줄이 없어요(`pwsh`가 있을 때만 확인) · verify: `cargo test --locked --offline --test install_script_cli a_blocked_host_is_not_reported_up_to_date_under_pwsh`
- AC-5 (REQ-5): 막힘이 없는 "적용할 것 없음"은 두 설치기 모두 최신 줄을 그대로 보여요 · verify: `cargo test --locked --offline --test install_script_cli a_blocked_host_is_not_reported_up_to_date`
- AC-6 (REQ-1): 앞선 설치기 테스트가 그대로 통과해요 · verify: `cargo test --locked --offline --test install_script_cli --test install_no_dead_ends`

## Scope

- write: `install/install.sh`
- write: `install/install.ps1`
- write: `install/README.md`
- write: `tests/install_script_cli.rs`
- write: `.moai/specs/SPEC-20261213-install-blocked-second-branch/spec.md`
- read-only: `src/update.rs`
- forbidden: `tests/areas.toml`

실제 사용자 HOME과 `~/.claude`는 읽지도 쓰지도 않아요. 테스트는 임시 HOME과 가짜 `moai`만 써요.

## Plan

1. `tests/install_script_cli.rs`: 가짜 `moai`가 홈 정리 뒤 읽기에서도 "적용할 것 없음"으로 답할 수 있게 환경 변수를 하나 더하고, 실패하는 테스트를 먼저 써요(첫 읽기, 홈 정리 뒤 읽기, 막힘 없음, `pwsh`).
2. `install/install.sh`: 첫 읽기의 막힘 보고를 함수로 뽑아 두 읽기가 같이 써요.
3. `install/install.ps1`: 같은 보고를 두 읽기에 더해요.
4. `install/README.md`: 막힘을 말하는 한 줄을 더해요.
5. 카드 체크를 돌려요.

## Risks

- `install.sh`는 직전에 랜딩된 다른 작업이 같은 함수를 바꿨어요. 이 SPEC은 그 변경이 들어간 팁 위에서 시작해요.
- `install.ps1`의 JSON 읽기는 `ConvertTo-Json`이 문자 일부를 이스케이프하므로 이유 글이 `'`처럼 보일 수 있어요. 테스트가 이유의 앞 낱말로 확인해요.
- PowerShell 경로는 `pwsh`가 있을 때만 확인돼요(Windows 실제 실행은 `not_run`).

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 카드가 이름 댄 `install.sh`의 두 번째 읽기 말고 `install.ps1`의 두 읽기도 함께 고쳐요 | 레인 추천. `install.ps1`에는 막힘 검사가 어디에도 없어서 같은 거짓 성공 줄이 첫 읽기에도 나와요. 두 설치기는 같은 줄을 약속해요 | `install.ps1` 변경만 되돌려요 |
| D-2 | 막힘 글은 지금 첫 읽기의 글을 그대로 써요 | 레인 추천. 글을 바꾸면 이 SPEC의 범위가 넓어져요 | 해당 없음 |

## Interview

- Q1: `SPEC-20261213-install-blocked-second-branch` revision 1을 승인할까요, `install.ps1`도 같이 고칠까요? 리더 채팅의 질문이에요. Decisions 표의 D-1(ps1까지 범위 확대)과 D-2(막힘 글 그대로)는 승인 대상에 든 추천안 그대로예요. -> A: '승인, ps1도 같이 (Recommended)' (결정 기록 314행)

## Result

코드 head `1d30abf9e4`(브랜치 `spec/install-blocked-second-branch-20261213`, base `1c6db3461d`)에서 확인했어요. 아래 증거는 모두 이 head로 돌린 결과예요.

### 만든 것

- `install/install.sh`: 첫 읽기의 막힘 보고를 함수 `report_blocked_host`로 뽑아, 첫 읽기와 홈 정리 뒤 다시 읽는 두 번째 읽기가 같이 써요. 막힘이면 이유와 `bin/moai update --confirm <digest> --confirm-backup-replace <token>` 명령을 보여 주고 최신 줄을 찍지 않아요.
- `install/install.ps1`: 같은 보고 `Write-BlockedHost`를 두 읽기에 더했어요. 이 설치기에는 어느 읽기에도 막힘 검사가 없었어요.
- `install/README.md`: 막힘일 때 설치기가 하는 말 한 문장.
- `tests/install_script_cli.rs`: 가짜 `moai`가 홈 정리 뒤 읽기에서도 "적용할 것 없음"으로 답할 수 있게 `FAKE_CLEANED_NOTHING`을 더하고, 테스트 `a_blocked_host_is_not_reported_up_to_date`와 `…_under_pwsh`를 더했어요.

### Acceptance

- AC-1~AC-3, AC-5: met — `cargo test --locked --offline --test install_script_cli a_blocked_host_is_not_reported_up_to_date` 통과. 수정 전에는 2개 모두 실패(sh는 홈 정리 뒤 읽기, pwsh는 첫 읽기에서 최신 줄이 나왔어요).
- AC-4: met on a Mac — `…_under_pwsh` 통과(이 기계의 `pwsh`로). Windows 실제 실행은 `not_run`.
- AC-6: met — 카드 체크 `moai check affected --card 1c6db3461d..HEAD` `result=PASS targets=31`(로그 `target/check-affected-1d30abf9e455`), 그 안에 `install_script_cli`와 `install_no_dead_ends`가 들어 있어요.
- 가드 변이: sh의 두 번째 읽기 검사를 지우면 `a_blocked_host_is_not_reported_up_to_date`가, ps1의 첫 읽기 검사를 지우면 `…_under_pwsh`가 exit 101로 실패해요(둘 다 되돌렸어요).

### 그 밖에

- 카드 체크의 `site` 단계는 이 기계의 기본 Node가 22라서 한 번 실패했어요(`docs-site needs Node 24`, 코드와 무관). Node 24를 PATH 앞에 두고 같은 범위를 다시 돌려 PASS를 받았어요.
- Windows 실제 설치기 실행은 `not_run`이에요.
