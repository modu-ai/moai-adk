---
id: SPEC-20261210-launcher-name-ownership
title: "Launcher lane names: -n short form, machine-wide ownership, and a resume refusal that names a working path"
status: approved
revision: 1
created: 2026-12-10
approval: {by: user, at: 2026-12-10, basis: "사용자가 직접 요청한 수정(결정 131 위임 — 리더 USER-DECISION 노트, 결정 로그 163행), D-1~D-5 기본값", digest: "sha256:d855f3e62e1cb6a00e50cab0339d33543973690b750dfab1df1fea16b322d59f"}
---

# Launcher lane names: -n short form, machine-wide ownership, and a resume refusal that names a working path

## Intent

사용자가 다른 프로젝트(fortune-factory)에서 `moai glm -a -r <id> -n agent-joseph`을 실행했을 때 `-n`은 없는 인자였고, `--name agent-joseph`와 그 뒤의 `moai glm -a`는 "agent-joseph is already held by a session of project moai-adk"로 거절됐다. 원인은 둘이다. (1) 런처에 `-n` 단축형이 없다. (2) 이름의 기계 전체 잠금(`~/.moai/session-names/<name>.live`)은 살아 있는 동안만 유효하고, 새 이름을 고르는 `plan_lane`도 살아 있는 잠금과 이 클론의 등록부만 보므로(`src/session/machine_names.rs`의 `probe`·`without_holder_names`), 48개 이름 목록(`src/session.rs:56` `AGENT_NAMES`)을 공유하는 프로젝트들이 서로 다른 시각에 같은 이름을 등록부에 가질 수 있다. 충돌은 두 레인이 모두 살아 있으려 할 때만 드러나는데, 재개하는 레인은 자기 이름을 유지해야 해서(`src/main.rs:1297`) 거절 문구의 `--name <name>` 조언이 재개에서는 통하지 않는다. 이 SPEC은 -n 단축형, 처음 잡은 프로젝트가 이름을 소유하는 기계 전체 영구 기록, 사실인 거절 문구와 재명명 재개 경로를 더해 사용자 결정 2026-11-27(이름은 이 컴퓨터의 어느 프로젝트에서도 겹치지 않음)을 실제로 지키게 한다.

## Interview

- Q1: SPEC-20261210-launcher-name-ownership rev 1(approval_digest sha256:d855f3e62e1cb6a00e50cab0339d33543973690b750dfab1df1fea16b322d59f)를 승인하나요 — 승인(D-1 소유 기록 파일 형태·D-2 첫 claim 소유와 해제 제외·D-3 plan_fixed도 소유 검사·D-4 -n은 세션 이름 인자만·D-5 재명명은 등록부 이름만, 기본값) / 수정 후 재승인? → A: 승인(사용자가 직접 요청한 수정 "-n --name 도 추가하고, 이 문제의 원인을 찾아서 해결해라", 결정 131 위임; 리더 USER-DECISION 노트가 digest를 직접 읽어 확인했고, 레인이 이 블록을 옮겨 적음).

## Docs

`moai cc -n <이름>`이 `moai cc --name <이름>`과 같아진다. 새 레인 이름을 고를 때 다른 프로젝트가 소유한 이름은 건너뛰어 두 프로젝트가 같은 레인 이름을 갖는 일이 새로 생기지 않는다. 재개가 이름 때문에 거절되면 거절 문구가 이름을 쥔 프로젝트·pid·시작 시각을 알려주고, 실제로 되는 길(`--name agent-<다른 이름>`로 등록부 이름을 바꿔 재개)을 안내한다. 개념 소속: 세션 런처(`moai cc`, `moai glm`).

## Non-goals

- 소유 기록의 해제·이전 명령(소유가 어긋난 기존 충돌은 재명명 재개 경로로 우회) — 별도 카드.
- `.live` 잠금 메커니즘 자체의 변경(잠금은 계속 살아 있는 동안만 유효; 소유 기록은 별개 파일).
- 사용자의 `~/.claude` 설정과 `~/.moai` 데이터를 직접 다루는 테스트(임시 HOME 픽스처만).
- Windows·Linux 실측(다음 릴리스 실행 — 기준 4의 not_run).
- 테스트 skip과 게이트 완화(어떤 형태든 금지).

## Requirements

- REQ-1: `moai cc`와 `moai glm`(과 `--name`을 받는 레거시 `moai session`)의 세션 이름 인자 shall `-n`을 `--name`의 단축형으로 받아들인다.
- REQ-2 (REQ-1): IF `-n`과 `--name`이 같은 실행에 함께 주어지면, THEN 런처 shall 두 값이 같을 때만 받아들이고 다를 때는 한 줄로 거절한다.
- REQ-3: `moai help`와 `moai cc --help`, `moai glm --help` 출력(과 그 골든) shall `-n` 단축형을 보여준다.
- REQ-4: 런처가 기계 전체 이름 잠금을 잡을 때(`machine_names::claim`) shall 같은 폴더의 영구 소유 기록(`session-names/<name>.owner`, 내용은 `project=` 한 줄과 기록 시각, 경로 없음 — SPEC-20261127 D-7 준수)을 만들거나 읽고, 비어 있거나 같은 프로젝트이면 자신을 기록한다.
- REQ-5 (REQ-4): IF 소유 기록이 이미 다른 프로젝트를 가리키면, THEN `claim` shall 그 기록을 덮어쓰지 않고 그 프로젝트 이름을 거절 근거로 돌려준다.
- REQ-6: 새 레인 이름을 고르는 `plan_lane` shall 소유 기록이 다른 프로젝트인 후보 이름을 건너뛴다(살아 있는 잠금 여부와 무관).
- REQ-7 (REQ-6): IF 모든 후보가 다른 프로젝트 소유거나 잠겨 있으면, THEN `plan_lane` shall 현재의 used-up 문구로 거절한다.
- REQ-8: `plan_fixed`(명시적 `--name`, `-l`의 리더 이름 포함) shall 소유 기록이 다른 프로젝트인 이름을 거절한다.
- REQ-9: 이름이 거절될 때의 메시지 shall 잠금 몸체에서 읽은 쥔 프로젝트·pid·시작 시각을 알려주고, 살아 있는 잠금이면 `stop that session`을, 재개 중이면 `--name agent-<다른 이름>`으로 등록부 이름을 바꿔 재개하는 길을 함께 안내한다.
- REQ-10: `-a`와 재개(id 지정 또는 자동 재개 픽)가 함께올 때 명시적 `--name`(또는 `-n`)이 대화의 기록된 이름과 다르면, 런처 shall 그 이름이 자유(소유·잠금 검사 통과)일 때 등록부 항목의 세션 이름을 그 이름으로 바꾸고 새 이름으로 재개한다(카드 예약은 그대로).
- REQ-11 (REQ-10): IF 새 이름이 다른 프로젝트 소유거나 잠겨 있으면, THEN 런처 shall 등록부를 바꾸지 않고 REQ-9의 메시지로 거절한다.
- REQ-12: 위 동작 shall 이름 부린 테스트(최소 launcher_machine_names_cli, session_lane_check_cli, launcher_role_flags, help_layout)로 고정되고 테스트 skip과 게이트 완화는 없다.

## Acceptance

- AC-1 (REQ-1, REQ-2): `moai cc -n probe-check --dry-run`과 `moai cc --name probe-check --dry-run`이 같은 세션 이름을 계획하고, `-n a --name b`는 거절된다 · verify: `cargo test --offline --locked --test launcher_role_flags`
- AC-2 (REQ-3): 도움말과 골든이 `-n`을 보여준다 · verify: `cargo test --offline --locked --test help_layout`
- AC-3 (REQ-4, REQ-5, REQ-6, REQ-7): 임시 HOME에서 claim이 소유 기록을 만들고, 다른 프로젝트 소유 이름을 plan_lane이 건너뛰며(살아 있는 잠금 없이도), 전부 소유면 used-up 문구가 나온다 · verify: `cargo test --offline --locked --test launcher_machine_names_cli`
- AC-4 (REQ-8, REQ-9): 다른 프로젝트 소유·잠금 거절 메시지가 프로젝트·pid·시작 시각과 재개 길을 이름 붙인다 · verify: `cargo test --offline --locked --test launcher_machine_names_cli`
- AC-5 (REQ-10, REQ-11): 다른 이름을 준 재개가 등록부 이름을 바꾸고 카드 예약을 그대로 두며, 소유·잠긴 이름으로는 등록부를 바꾸지 않고 거절한다 · verify: `cargo test --offline --locked --test session_lane_check_cli`
- AC-6 (REQ-12): `cargo fmt --all`과 `env -u CLAUDE_CODE_SESSION_ID moai check affected --card <base>..<head>`가 PASS · verify: `moai check affected --card bee208867e29b0837c61d6b56717d80fa16c7252..<head>`

## Scope

- write: `src/main.rs`, `src/session/machine_names.rs`, `src/lane_registry.rs`, `tests/*.rs`(스코프 확장 — 결정 사유는 card scope 이벤트), 공유 파일은 `card line-lease`로 짧게: `tests/fixtures/help/*.txt`(도움말 골든), `src/help.rs`(요약 화면이 -n을 거론하면), `skills/moai`(스킬 문서가 런처 옵션을 거론하면)
- read-only: `src/session.rs`(AGENT_NAMES·잠금 도우미), `src/home_workdir.rs`, `src/home_write.rs`, `src/card/resume_pick.rs`
- forbidden: 사용자의 호스트 설정 폴더와 홈 상태 폴더(저장소 밖; 테스트는 임시 HOME 픽스처만), `.github/workflows/release.yml`, 테스트 skip과 게이트 완화

## Plan

1. `-n` 단축형을 `LaunchOpts.name`(src/main.rs:130)과 레거시 `session` 명령의 `name`에 더하고, `-n`+`--name` 동시 입력 검사와 도움말 문서 줄을 갱신한다.
2. `machine_names.rs`에 소유 기록(`<name>.owner`, 경로 없음)을 더한다: claim이 기록하고, `plan_lane`·`plan_fixed`가 읽어 다른 프로젝트 소유를 건너뛰거나 거절한다. 잠금 몸체의 pid·time을 읽는 헬퍼를 `holder_project` 옆에 더한다.
3. 거절 메시지를 고친다: 프로젝트·pid·시작 시각(잠금 몸체) + 재개 중인 호출자를 위한 `--name agent-<다른 이름>` 재명명 안내. `held_message`와 `held_lane_names` 호출부의 문구를 함께 고친다.
4. 재명명 재개: `lane_registry.rs`에 항목의 세션 이름을 바꾸는 함수를 더하고, `launch()`의 재개 경로(src/main.rs:1282-1299, 1322-1336)에서 명시적 `--name`이 기록된 이름과 다를 때 소유·잠금 검사를 통과하면 이름을 바꾼 뒤 새 이름으로 진행한다.
5. 이름 부린 테스트를 고정하고(launcher_machine_names_cli·session_lane_check_cli·launcher_role_flags·help_layout), 공유 골든은 line-lease로 갱신한다.
6. `cargo fmt --all` → `moai check affected --card` 맨 채로 → SPEC Result → card submit.

## Risks

- 소유 기록이 이름 풀을 프로젝트 간에 나눠 갖게 한다: 48개 이름에서 여러 프로젝트가 오래 소유를 쌓으면 새 레인이 이름을 못 얻을 수 있다 — used-up 문구가 이미 `--name <name>`을 안내하고, 소유는 첫 프로젝트가 살아 있는 동안만 의미가 있도록 기록에 시각을 남긴다(이번 범위에서는 자동 해제 없음, Non-goals).
- 기존에 겹친 이름(agent-joseph처럼 이미 두 프로젝트 등록부에 있는 것)은 소급되지 않는다: 소유 기록은 새 claim이 쓰고, 기존 충돌은 재명명 재개 경로로 푼다.
- plan_fixed가 소유까지 검사하면 명시적 이름의 실패 사례가 늘어난다: 메시지가 pid·시각과 재명명 길을 알려줘 막힌 곳이 즉시 풀린다.
- 도움말 골든과 스킬 문서는 공유 파일이라 line-lease로 짧게 쓴다 — 두 카드가 같은 골든 줄을 고치면 착지에서 랜더가 조인한다.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 소유 기록은 `<name>.owner` 한 파일(내용 `project=` + 기록 시각, 경로 없음) | SPEC-20261127 D-7(개인 정보: 경로를 적지 않음)과 `.live`와 별개 영구 기록 요구(기준 2) | 파일 형식을 바꾸려면 이 SPEC의 개정 |
| D-2 | 소유는 첫 claim 프로젝트가 가지고 덮어쓰지 않는다; 해제는 이번 범위 밖 | 기준 2("처음 잡은 프로젝트가 소유")와 최소 변경 원칙 — 해제 규칙은 소유가 쌓인 뒤 별도 결정 | 해제 명령을 별도 SPEC으로 |
| D-3 | plan_fixed도 소유를 검사해 명시적 이름도 다른 프로젝트 소유면 거절 | 기준 2의 목적(새로 겹치는 일 금지)은 수동 이름에도 적용되어야 성립; 재명명 재개가 실제 길 | plan_fixed를 잠금만 검사로 되돌림 |
| D-4 | `-n`은 세션 이름 인자에만(cc·glm·레거시 session); 키 명령의 `--name`은 키 이름이라 제외 | 기준 1의 "런처 명령"은 세션 이름을 이름 붙이는 명령; 키 이름은 다른 개념 | 레거시 session에서 `-n`을 뺌 |
| D-5 | 재명명 재개는 등록부 항목의 세션 이름만 바꾸고 카드 예약은 그대로 둔다 | 기준 3("소유는 예약이지 이름이 아니에요") | 재명명 대신 재개 거절 유지로 되돌림 |

## Result

구현은 계획 1~4단계를 이 브랜치의 커밋 여섯 개로 진행했다(순서대로): `b4367a37a920`(SPEC 초안), `2f95306369c4`(승인 기록 이관), `ffca2c7efe93`(1단계 — `-n` 단축형, REQ-2 동시 입력 검사, 도움말·골든), `5d859f5bbe2d`(2~3단계 — 소유 기록, plan_lane·plan_fixed 소유 검사, pid·시각을 알려주는 거절 문구), `b92457a32495`(4단계 — 등록부 이름 변경과 재명명 재개 연결), `0ccc98570202`(도움말 수정 — clap 인자 id를 `name`으로 고정하고 `-n` 한국어 문구 유지).

- AC-1: met — `cargo test --offline --locked --test launcher_role_flags` 26 passed. `-n` 단축형과 `-n`+`--name` 동시 입력 거절을 고정한다.
- AC-2: met — `cargo test --offline --locked --test help_layout` 14 passed(골든 갱신 후). 공유 골든 `tests/fixtures/help`는 `moai card line-lease … --path tests/fixtures/help -- env MOAI_HELP_GOLDEN_WRITE=1 cargo test --test help_layout`(exit 0)로 갱신했다.
- AC-3: met — `cargo test --offline --locked --test launcher_machine_names_cli` 16 passed. 레드 퍼스트: 구현 전 6개 실패를 기록했다.
- AC-4: met — 같은 `launcher_machine_names_cli` 16 passed. 소유·잠금 거절 메시지가 프로젝트·pid·시각과 재개 길을 이름붙인다.
- AC-5: met — `cargo test --offline --locked --test session_lane_check_cli` 13 passed(이 중 6개가 이번 재명명 재개 테스트). 레드 퍼스트: 적색 실행 두 번.
- AC-6: met — 첫 실행은 테스트 단계에서 FAILED(`help_rules::the_moved_groups_read_korean_in_their_help`: 도움말의 `occurrences` 필드가 clap 인자 id를 함께 바꿔 한국어 도움말 조회가 깨짐)였고, 인자 id를 `name`으로 고정한 수정(커밋 `0ccc98570202`) 뒤 재실행에서 PASS. 요약 줄: `check-affected base=bee208867e29 head=0ccc98570202 targets=57 scans=listed:1 selection=card … diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0 test=0 rerun_of=…/check-affected-b92457a32495 scan_s=11s fast_s=348s slow_s=102s rerun_unrun=slow result=PASS`(전체 줄은 `target/check-affected-0ccc98570202/summary.txt`).

레인이 다시 돌린 확인도 모두 통과했다: `launcher_role_flags` 26, `launcher_machine_names_cli` 16, `session_lane_check_cli` 13, `home_write_scan` 37 — 전부 exit 0; clippy(`--all-targets`, `-D warnings`)도 exit 0.

남은 것:
- Windows·Linux 실측은 이 SPEC의 비목표(Non-goals)로 다음 릴리스 실행에서 측정한다 — 이번 제출 시점에 not_run으로 남겨 둔다(리더 지시).
- 소유 기록의 해제·이전 명령은 아직 없다(SPEC 비목표 — 별도 카드). 코드에 `@cc:later`(src/session/machine_names.rs:171)로 표기했다.
- 소유 기록이 이름 풀을 프로젝트 간에 나눠 갖는 문제의 원인 해결(소유 수명 또는 해제·이전 명령)은 docs/later.md에 기록됐고, 별도 카드로 열린다.
