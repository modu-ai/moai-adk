---
id: SPEC-20261208-improvement-participation
title: "사용자 개선 참여: 동의를 묻고, moai가 패닉하면 가린 이슈 초안을 보여 준 뒤 확인을 받아 올려요"
status: approved
revision: 2
created: 2026-12-08
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 13645와 결정 로그 114·115(2026-12-08): 사용자가 승인했어요. 작성 레인이 head d6da019c33에서 `moai spec show`가 같은 digest를 내는 것을 읽고 옮겨 적었어요.", digest: "sha256:1717a7d77b5ab300c46c36e3978d4e9c9a13b3e934e78360fafe445f1612f4d9"}
---

# 사용자 개선 참여: 동의를 묻고, moai가 패닉하면 가린 이슈 초안을 보여 준 뒤 확인을 받아 올려요

## Intent

사용자 지시(결정 로그 103 ①)대로, 설치와 `moai update`가 "사용자 개선 참여"에 동의하는지 한 번 묻고 답을 HOME에 저장해요. 동의한 사용자의 터미널에서 moai가 패닉하면, 경로·환경 변수·비밀 값·프로젝트 이름을 가린 이슈 초안을 보여 주고 "보낼까요?"를 한 번 물은 뒤 사용자의 `gh` 계정으로 `modu-ai/moai-adk`에 올려요. 그 저장소는 공개예요. 외부로 내용을 보내고 HOME에 쓰는 기능이라 tier 2이고 승인은 사용자가 해요.

## Docs

동의 질문(설치와 `moai update`에서 한 번, Enter는 예). Enter, `y`, `yes`만 예이고 다른 글자는 아니오예요. 한국어는 이렇고 en·ja·zh도 같은 뜻이에요.

```
사용자 개선 참여에 동의할까요?
moai 안에서 오류가 나면 가린 이슈 초안을 보여 드리고, 보낼지 그때마다 다시 물어요.
지금은 아무것도 보내지 않고, `moai participation off`로 언제든 끌 수 있어요. [Y/n]
```

명령은 셋이에요. `moai participation`은 지금 상태를 보여 주고, `moai participation on`과 `off`는 답을 바꿔요. 설치 스크립트는 `--if-absent`를 붙여 처음 한 번만 적어요.

패닉이 나면 지금처럼 패닉 메시지가 나온 뒤에 초안과 질문이 이어져요.

```
Title: moai card note: panic at src/card/note.rs:41

moai version: 4.2650.0
OS: macos aarch64
Command: card note
Location: src/card/note.rs:41
Error: called `Result::unwrap()` on an `Err` value: Os { code: 2, message: <value> }

이 내용을 공개 저장소 github.com/modu-ai/moai-adk에 당신의 GitHub 계정으로 올려요. 보낼까요? [y/N]
```

`gh`가 없거나 로그인하지 않았으면 질문 없이 초안과 `https://github.com/modu-ai/moai-adk/issues/new`만 보여 줘요.

## Non-goals

- 사용 통계, 텔레메트리, 자동 전송. 확인 질문에 예라고 답하지 않으면 아무것도 나가지 않아요.
- 패닉이 아닌 실패(거절, 잘못된 입력, JSON 응답의 `kind`가 `internal`인 오류).
- 스택 넘침, 메모리 부족, 신호로 죽는 경우, 메인 스레드로 올라오지 않는 다른 스레드의 패닉.
- 다른 사람이 올린 같은 이슈를 찾는 일, 라벨, 첨부 파일, 로그, 백트레이스.
- 브라우저 열기, 본문을 채운 주소 만들기.
- `forge-report`의 `issue-report` 템플릿과 그 전송 경로를 바꾸는 일.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When an install script finishes an install at a terminal and no answer is recorded, the installer shall ask the participation question once, with yes as the default.
- REQ-2: When `moai update` ends successfully on its screens at a terminal and no answer is recorded, the command shall ask the same question once.
- REQ-3 (REQ-1, REQ-2): IF the participation question meets the end of input or an interrupt, THEN moai shall record nothing.
- REQ-4: The answer shall be recorded in `config/participation.yaml` below the HOME state folder, written under the rules of `moai language-set --home`.
- REQ-5: If that file is absent, is a link, is not a regular file or cannot be parsed, then moai shall treat the user as not participating.
- REQ-6: The commands `moai participation`, `moai participation on` and `moai participation off` shall show or change the recorded answer.
- REQ-7: An install script run with `--yes` shall ask no participation question.
- REQ-8: A run that is not interactive shall ask no participation or send question.
- REQ-9: While a run is not interactive or its user is not participating, moai shall keep today's output, files and exit code for a panic.
- REQ-10: A run shall count as interactive only when standard input and standard error are terminals, `CI`, `CLAUDECODE` and `CLAUDE_CODE_CHILD_SESSION` are empty or unset, `--json` is absent, `MOAI_OUTPUT` is not `quiet` and the command is not `hook`.
- REQ-11: When a panic reaches the main thread of an interactive run of a participating user, moai shall show the draft it would send, title and body whole, after today's panic message.
- REQ-12 (REQ-11): IF building or showing the draft fails, THEN moai shall end the run with the panic's own exit code, sending nothing.
- REQ-13: The draft shall hold only the moai version, the operating system and architecture, the subcommand names, the source location and the masked first line of the panic message.
- REQ-14: The subcommand names in the draft shall never include an argument or an option value.
- REQ-15: The source location shall be a path relative to its crate or to the Rust library, never an absolute path.
- REQ-16: The error line shall replace quoted values, path-like words, environment variable values and assignments, secret shapes, email addresses and the names of the user, the HOME folder, the current folder and the project folder with placeholders.
- REQ-17: The error line shall be at most 300 characters.
- REQ-18: IF the finished draft still holds a secret shape or the HOME path, THEN moai shall show only the new-issue address, sending nothing.
- REQ-19: When the draft is shown and `gh` is installed and signed in to github.com, moai shall ask once whether to send it, naming the public repository, with no as the default.
- REQ-20 (REQ-19): IF `gh` is missing or signed out, THEN moai shall show the draft with the new-issue address, asking nothing.
- REQ-21: When the user answers yes, moai shall run `gh issue create` once against `github.com/modu-ai/moai-adk`, passing the shown body on standard input and no `GH_REPO` or `GH_HOST` from the environment.
- REQ-22 (REQ-21): IF that `gh` run fails or does not finish within 30 seconds, THEN moai shall report that the issue may not exist, with the new-issue address and no retry.
- REQ-23: An answer other than yes shall send nothing.
- REQ-24: A failure whose command, source location and masked error line were already shown shall not be shown or asked again on that machine.
- REQ-25: The run shall end with the panic's own exit code whatever the user answers.
- REQ-26: The participation question shall come before the closing documentation and star notice of an install or an update.
- REQ-27: The participation question shall record yes only for an empty line, `y` or `yes` in any case, and no for every other answered line.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-7, REQ-26, REQ-27): 터미널(pty)의 `install.sh`는 한 번 묻고 답을 적으며, 이미 적혀 있거나 `--yes`이거나 출력이 파이프이면 묻지 않아요. Enter·`y`·`yes`는 예, 다른 글자는 아니오로 적고, 입력이 끝나면 아무것도 적지 않아요 · verify: `cargo nextest run --locked --offline --test install_script_cli participation`
- AC-2 (REQ-1, REQ-7): `install.ps1`도 `pwsh`로 같은 경우를 확인해요. 실제 Windows는 다음 릴리스 run 전까지 unverified예요 · verify: `cargo nextest run --locked --offline --test install_script_cli participation_ps1`
- AC-3 (REQ-2, REQ-26, REQ-27): update 화면은 성공 끝에서 한 번 묻고(Enter는 예), 실패·거절·파이프·`--json`에서는 묻지 않아요 · verify: `cargo nextest run --locked --offline --test participation_cli update`
- AC-4 (REQ-4, REQ-5, REQ-6): `on`·`off`·상태가 파일을 쓰고 읽으며, 링크·폴더·깨진 파일은 쓰지 않고 참여하지 않음으로 읽어요 · verify: `cargo nextest run --locked --offline --test participation_cli consent`
- AC-5 (REQ-8, REQ-9, REQ-10): 동의하지 않았거나, 파이프이거나, `CI`·`CLAUDECODE`·`--json`·`hook`이면 패닉의 출력과 종료 코드가 같고, HOME에 새 파일이 없고, 가짜 `gh`가 한 번도 불리지 않아요 · verify: `cargo nextest run --locked --offline --test participation_cli silent`
- AC-6 (REQ-11, REQ-13, REQ-14, REQ-15, REQ-16, REQ-17, REQ-18): 경로, 환경 변수 값, 토큰 모양, 이메일, 사용자 이름, 프로젝트 폴더 이름, 인자 값을 넣은 패닉의 초안에 그 어느 것도 남지 않아요 · verify: `cargo nextest run --locked --offline --test participation_cli draft`
- AC-7 (REQ-19, REQ-21, REQ-23, REQ-25): 가짜 `gh`로, 아니오와 빈 답은 `issue create`를 부르지 않고, 예는 정확히 한 번 부르며 본문이 보여 준 것과 같고, 종료 코드는 101이에요 · verify: `cargo nextest run --locked --offline --test participation_cli send`
- AC-8 (REQ-12, REQ-20, REQ-22, REQ-24): `gh`가 없음, 로그아웃, 실패, 시간 초과, 같은 오류 두 번째가 각각 적힌 대로예요 · verify: `cargo nextest run --locked --offline --test participation_cli failure`

## Scope

- write: `src/participation.rs`(새 파일), `src/ops/participation.rs`(새 파일), `src/lib.rs`, `src/main.rs`, `src/help.rs`, `src/update_tux.rs`
- write: `install/install.sh`, `install/install.ps1`
- write(테스트): `tests/participation_cli.rs`(새 파일), `tests/install_script_cli.rs`, `tests/common/pty.rs`, `tests/update_command_cli.rs`, `tests/update_model_step_reachable_tty.rs`, `tests/update_flat_agents_tty.rs`, 새 명령과 새 HOME 파일 때문에 바뀌는 목록 테스트와 표
- write: `.moai/specs/SPEC-20261208-improvement-participation/spec.md`
- read-only: `src/redact.rs`, `src/language.rs`, `src/forge/report.rs`, `src/statusline/counts.rs`
- forbidden: `.github/**`, `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. SPEC-20261208-star-notice가 랜딩한 팁에서 시작해요. `install.sh`, `install.ps1`, `src/update_tux.rs`를 둘이 함께 고쳐요.
2. 테스트 먼저. 패닉은 디버그 빌드에서만 읽는 테스트용 환경 변수로 일으키고(릴리스 빌드에는 없어요), `gh`는 인자와 표준 입력을 적는 가짜 실행 파일이에요.
3. `src/participation.rs`에 저장, 대화형 판정, 가리기, 초안, 전송을 둬요. 비밀 값 모양은 `redact`의 함수를 써요.
4. `src/main.rs`에서 명령 실행을 `catch_unwind`로 감싸고, 패닉 훅은 지금 메시지를 그대로 낸 뒤 메시지와 위치만 담아 둬요. 질문은 풀림(unwind)이 끝난 뒤에 해요.
5. 설치 스크립트는 지금의 언어 질문과 같은 방식으로 묻고 `moai participation <on|off> --if-absent`로 적어요. 이 명령이 없는 옛 moai면 조용히 넘어가요.

## Risks

- 가리기는 모양으로 거르는 것이라 완전하지 않아요. 마지막 방어는 사용자가 초안 전체를 읽고 답하는 질문이에요.
- 가리기가 넓어서 원인을 알기 어려운 초안이 나올 수 있어요. 위치 줄은 남아요.
- 공개 저장소에 중복 이슈가 쌓일 수 있어요. 같은 기계에서는 한 번만 물어요.
- 패닉 훅과 `catch_unwind`는 모든 명령의 진입점을 지나요. 참여하지 않은 실행이 지금과 같다는 것을 AC-5가 고정해요.
- ja·zh 질문 문장은 원어민 확인을 받지 않았어요(unverified).
- 30초 상한은 재 보지 않은 값이에요.
- 동의 질문의 Enter가 예라서, 읽지 않고 Enter를 누른 사용자도 참여가 돼요. 참여만으로는 아무것도 나가지 않고, 전송은 초안마다 따로 묻는 질문(기본 아니오)이 막아요.

조사해서 정한 것:

- `gh issue create`: `--repo [HOST/]OWNER/REPO`, `--title`, `--body-file -`(표준 입력). 2026-12-08에 이 기계의 `gh issue create --help`로 읽었어요. 채택.
- `modu-ai/moai-adk`: 공개, Issues 켜짐. 2026-12-08에 `gh repo view --json visibility,hasIssuesEnabled`로 읽었어요.
- `src/forge/report.rs`의 `issue-report`: 기각. 있는 Issue에 실행 보고 댓글 하나를 관리하는 형태이고(run id, 체크 목록, outbox, 자체 토큰 전송), 새 Issue를 사용자의 `gh`로 만드는 데 맞지 않아요.
- `src/redact.rs`의 `redact_outgoing`, `contains_secret_shape`: 채택.
- `src/contract.rs`의 `classify`는 알아보지 못한 모든 오류 글을 `internal`로 둬요. 그래서 "내부 오류"를 `kind`로 정하지 않았어요.
- 패닉을 잡는 코드는 지금 진입점에 없어요(`src`에서 `set_hook` 0건).

## Interview

- Q1: 어떤 실패에서 초안을 만들까요? (가) 패닉만 (나) `kind`가 `internal`인 실패도 → A: (가) 패닉만이에요 (사용자 선택, 결정 114).
- Q2: 동의 질문에서 Enter만 누르면요? (가) 아니오 (나) 예 → A: (나) 예예요. 전송 질문의 기본 아니오는 그대로예요 (사용자 선택, 결정 114).
- Q3: 초안의 오류 요약에 무엇을 넣을까요? (가) 가린 첫 줄과 소스 위치 (나) 소스 위치만 → A: (가) 가린 첫 줄과 소스 위치예요 (사용자 선택, 결정 114).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 초안을 보여 주고 확인을 받은 뒤에만 보내요. | 사용자 지시(결정 103 ①). | 없어요. |
| D-2 | `gh`가 없으면 초안과 새 이슈 주소만 보여 줘요. | 리더가 전한 사용자 지시. | 그 갈래를 바꿔요. |
| D-3 | `--yes` 설치는 묻지도 적지도 않아요. | `--yes`는 설치에 대한 답이지 전송 동의가 아니에요. | 조건 하나를 지워요. |
| D-4 | 레인과 CI처럼 터미널이 없거나 에이전트 세션이면 아무 일도 없어요. | 카드 본문의 지시. | 조건을 지워요. |
| D-5 | 질문 언어는 설치·update 끝 안내와 같은 en·ko·ja·zh예요. 이슈 초안의 항목 이름은 영어예요. | 같은 화면에서 언어가 갈리지 않게 하고, 공개 이슈는 영어 항목으로 모아요. | 문장을 빼요. |
| D-6 | 같은 오류는 보냈든 아니든 다시 묻지 않아요. | 카드 본문의 지시. | 기록 파일에서 지워요. |
| D-7 | 동의 질문의 Enter는 예이고, 전송 질문의 Enter는 아니오예요. | 사용자 선택(결정 114). | 기본값 한 곳을 바꿔요. |
| D-8 | 동의 질문에서 Enter·`y`·`yes`가 아닌 글자는 아니오로 적어요. | 기본이 예라서, 알아보지 못한 답을 예로 읽지 않아요(레인이 정했어요). | 다시 묻기로 바꿔요. |

## Result

2026-12-09, 레인 agent-moses(재개 대기 중 보류 순서로 마지막 검사들은 다음 라운드에).

- 들어간 것: `moai update` 화면 끝의 동의 질문(`src/update_tux.rs`의 show가 안내 시작점에서 잘라 질문), `install.sh`·`install.ps1`의 finish 동의 질문(`--if-absent` 기록), 터미널 테스트 10개의 픽스처 시드(participation off), p_state_dir 가드 뮤턴트를 죽이는 lib 단위 테스트(consent_is_wanted_only_when_the_state_folder_exists).
- 위험 경로 실행(expect pty, 임시 HOME 4곳, 가짜 gh): update 신규 HOME은 Apply·도구 단계 뒤 동의 질문 1회와 기록, 재실행은 질문 없음, install.sh는 설치 후 질문 1회와 기록, EOF 설치는 기록·전송 없음. 네 실행 모두 exit 0, 가짜 gh 호출 0회. 닫는 문서·star 안내는 질문보다 뒤(REQ-26). 레인 환경(CLAUDECODE=1)에서는 제품이 설계대로 묻지 않음(REQ-8·D-4 확인).
- 가드 뮤턴트 22개(`target/samuel/c877-mutants-2.txt`): 21개 exit=100, p_state_dir만 exit=0(상태 폴더가 없는 HOME은 통합 테스트가 못 만드는 조건) → lib 단위 테스트로 수정. 기준 실행 exit=0. 수정 테스트 자체의 검증 실행은 아직 못 돌림(not_run).
- 테스트: update_command_cli·update_model_step_reachable_tty·update_flat_agents_tty 전체 40개 40 통과(0 skipped, exit 0). install_script_cli의 participation 5개와 participation_cli 17개는 앞 레인 로그(`target/samuel-c877-install.log`, `target/samuel-c877-update.log`)에서 통과.
- not_run(보류 순서): cargo fmt, `env -u CLAUDE_CODE_SESSION_ID moai check affected --card`, 수정 테스트의 nextest --lib 실행, clippy. READY 전에 돌려요.
- unverified(이전부터): 실제 Windows·Linux 실행(AC-2가 스스로 밝힘), ja·zh 문장 원어민 확인, 실제 gh 전송(가짜만).
