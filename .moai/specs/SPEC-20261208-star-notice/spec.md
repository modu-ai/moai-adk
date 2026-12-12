---
id: SPEC-20261208-star-notice
title: "설치와 update가 성공으로 끝나면 공식 문서와 GitHub star 안내를 보여 줘요"
status: approved
revision: 2
created: 2026-12-08
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 13629와 결정 로그 111·112·113(2026-12-08): 사용자가 승인했어요. 작성 레인이 head 9a37d16e30에서 `moai spec show`가 같은 digest를 내는 것을 읽고 옮겨 적었어요.", digest: "sha256:5b0bc0379583c0b5a7a6d13adda178dc376ca5ca78f48c622e24da6b942b2ae8"}
---

# 설치와 update가 성공으로 끝나면 공식 문서와 GitHub star 안내를 보여 줘요

## Intent

사용자 지시(결정 로그 103 ②, 111, 112)대로, 설치 스크립트 둘(`install/install.sh`, `install/install.ps1`)과 `moai update`가 성공으로 끝날 때 마지막에 공식 문서 안내와 "마음에 드셨다면 star를 눌러 주세요" 안내를 보여 줘요. 읽는 사람은 설치나 업데이트를 터미널에서 직접 마친 사용자예요. 스크립트가 읽는 출력은 바뀌지 않아요. 설치 스크립트와 `src/update*`를 건드려서 tier 2이고 승인은 사용자가 해요.

## Docs

성공으로 끝난 화면의 마지막 네 줄이 이렇게 돼요.

| 언어 | 첫째 줄 | 셋째 줄 |
| --- | --- | --- |
| `ko` | `공식 문서는 여기에서 볼 수 있어요.` | `moai-adk가 마음에 드셨다면 GitHub star를 눌러 주세요.` |
| `ja` | `公式ドキュメントはこちらです。` | `moai-adk が気に入ったら、GitHub でスターをお願いします。` |
| `zh` | `官方文档在这里：` | `如果您喜欢 moai-adk，请在 GitHub 上为它点个 Star。` |
| 그 밖 | `Read the official documentation:` | `If you like moai-adk, please give it a star on GitHub.` |

둘째 줄은 `https://adk.mo.ai.kr`, 넷째 줄은 `https://github.com/modu-ai/moai-adk`예요. 언어는 태그의 첫 부분(`zh-CN`이면 `zh`)으로 골라요. 설치 스크립트의 `--help`에 있는 "MoAI's own messages stay English"에는 이 안내가 예외라는 말을 더해요. 자동으로 star를 누르거나 브라우저를 열지 않아요.

## Non-goals

- 네트워크 호출, 자동 star, 브라우저 열기.
- 보여 준 횟수를 기억하거나 끄는 설정. 성공으로 끝날 때마다 보여 줘요.
- 설치 스크립트의 다른 메시지와 `moai update`의 다른 화면 문구를 번역하는 일. `moai update` 화면의 본문은 지금처럼 en·ko예요.
- 번체 중국어 문장, 언어마다 다른 문서 주소.
- `--revert-switch`처럼 설치나 업데이트의 완료가 아닌 화면.
- 사용자 개선 참여 동의(결정 103 ①)는 다른 카드가 맡아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `install/install.sh` finishes with the MoAI skill and agents installed or up to date and its standard output is a terminal, the installer shall print the notice as its last four lines. · failure: none — the install is already complete, and a line that cannot be printed undoes nothing.
- REQ-2: When `install/install.ps1` finishes with the MoAI skill and agents installed or up to date and its output is not redirected, the installer shall print the same notice as its last four lines. · failure: none — same reason as REQ-1.
- REQ-3: When `moai update` ends on its screens with everything up to date or with a run applied completely, the screen shall end with the notice. · failure: none — drawing the screen writes nothing.
- REQ-4: A run that fails, that the user declines or cancels, whose screen still names a command to confirm, or that leaves a part undone or in conflict shall show no notice.
- REQ-5: A run whose output is the JSON envelope, a pipe, a file or `MOAI_OUTPUT=quiet` shall print exactly what it prints today.
- REQ-6: The notice shall be four lines in this order: a sentence that points to the official documentation, `https://adk.mo.ai.kr`, a sentence that asks for a GitHub star and `https://github.com/modu-ai/moai-adk`.
- REQ-7: Both sentences shall be Korean, Japanese or Chinese when the user's language is `ko`, `ja` or `zh`, and English for every other language.
- REQ-8: Showing the notice shall make no network call.
- REQ-9: Showing the notice shall write no file.
- REQ-10: An install script shall take the user's language from the conversation language it settled in that run.
- REQ-11: `moai update` shall take the user's language from the first of `MOAI_LANG`, the project's `language.user_chat`, the conversation language recorded in HOME and the locale that has a value.
- REQ-12: An install script that prints the notice shall print no `Documentation:` line that points at the repository.

## Acceptance

- AC-1 (REQ-1, REQ-6, REQ-12): 터미널(pty)에서 `--yes`로 설치를 마치면 마지막 네 줄이 안내이고 `Documentation:` 줄이 없어요 · verify: `cargo nextest run --locked --offline --test install_script_cli star_notice`
- AC-2 (REQ-4, REQ-5): `install.sh`에서 출력이 파이프이거나, 설치 질문에 아니오라고 답하거나, skill 설치가 실패하거나, Claude Code가 없으면 안내가 없고 지금의 `Documentation:` 줄이 남아요 · verify: `cargo nextest run --locked --offline --test install_script_cli star_notice`
- AC-3 (REQ-2, REQ-4, REQ-5, REQ-12): `install.ps1`도 `pwsh`로 같은 경우를 확인해요. 실제 Windows 동작은 다음 릴리스 run 전까지 unverified예요 · verify: `cargo nextest run --locked --offline --test install_script_cli star_notice_ps1`
- AC-4 (REQ-3, REQ-4, REQ-7): update 화면에서 전부 최신, 끝까지 적용한 실행은 ko·ja·zh·en 안내로 끝나고, 거절, 낡은 digest, 확인할 명령이 남은 실행, 실패하거나 충돌이 남은 실행은 안내가 없어요 · verify: `cargo nextest run --locked --offline --test update_tux_golden star_notice`
- AC-5 (REQ-5): `moai update --json`과 파이프로 받은 `moai update`의 출력에 안내가 없어요 · verify: `cargo nextest run --locked --offline --test update_screen_words_cli star_notice`
- AC-6 (REQ-7, REQ-10): 설치에서 대화 언어가 ko·ja·zh이면 그 언어의 문장이고 en이면 영어예요 · verify: `cargo nextest run --locked --offline --test install_script_cli star_notice_language`
- AC-7 (REQ-8, REQ-9): 안내를 더하는 diff는 정해진 문자열의 출력문과 이미 있는 언어 설정을 읽는 일뿐이에요 · manual: 리뷰어가 diff를 읽어 네트워크 호출과 파일 쓰기가 없음을 확인해요
- AC-8 (REQ-11): `MOAI_LANG`, 프로젝트 `user_chat`, HOME에 적힌 대화 언어, locale 순서로 안내 언어가 정해져요 · verify: `cargo nextest run --locked --offline --test update_screen_words_cli star_notice_language`

## Scope

- write: `install/install.sh`, `install/install.ps1`, `src/update_tux.rs`, `src/update_tux/tidy.rs`(남은 tidy 단계를 화면 끝이 같은 판정으로 읽도록 `tidy_next` 옆에 한 함수; 구현 중 범위에 더함)
- write(테스트): `tests/install_script_cli.rs`, `tests/update_tux_golden.rs`, `tests/update_screen_words_cli.rs`, 안내 때문에 기대 화면이 바뀌는 `update_tux_*` 테스트
- write: `.moai/specs/SPEC-20261208-star-notice/spec.md`
- write(REQ-4, 리더가 범위에 더함): `src/update.rs`는 안내 언어를 REQ-11 순서로 정해 화면 코드에 넘기는 호출과, 남긴 충돌을 화면 코드에 알리는 줄만
- read-only: `src/ui_text.rs`, `src/language.rs`, `src/main.rs`
- forbidden: `.github/**`, `CLAUDE.md`, `.moai/project.yaml`, `src/install.rs`

## Plan

1. 테스트 먼저: 위 이름의 테스트를 쓰고 지금 코드에서 안내가 없어 실패하는 것을 봐요.
2. `install.sh`의 `finish`와 `install.ps1`의 끝에, skill이 준비됐고 출력이 터미널일 때만 네 줄을 더하고 그때는 `Documentation:` 줄을 빼요. `curl | sh`는 stdin만 파이프라서 stdout(`[ -t 1 ]`)으로 판단해요. 설치 스크립트가 부르는 `moai update`는 `--json`이라 안내가 두 번 나오지 않아요.
3. `src/update_tux.rs`의 성공 끝 두 곳(전부 최신, 적용 완료)에 네 줄을 더해요. 안내 언어는 화면 언어(en·ko)와 따로, REQ-11 순서로 읽어 `View`에 담아요.
4. `install.ps1`은 파일을 ASCII로 두려고 한국어·일본어·중국어 문장을 지금 언어 메뉴처럼 문자 코드로 만들어요.

## Risks

- 설치 스크립트에는 "자기 메시지는 영어"라는 규칙과 그 테스트(`the_installers_own_output_stays_english`)가 있어요. 그 테스트는 파이프 출력이라 안내가 없어 계속 통과하지만, 터미널의 ko·ja·zh 사용자에게는 영어 규칙의 예외가 생겨요.
- ja·zh 사용자는 영어로 된 update 화면 끝에서 일본어나 중국어 문장을 봐요.
- 일본어와 중국어 문장은 원어민 확인을 받지 않았어요(unverified).
- 기대 화면을 통째로 비교하는 update 테스트는 성공 화면이 늘어서 함께 고쳐야 해요.
- 개선 참여 동의 카드가 같은 설치·update 흐름을 바꿔요. 나중에 랜딩하는 쪽이 겹침을 맞춰야 해요.
- `https://adk.mo.ai.kr`는 새 문서 사이트를 배포하기 전까지 v3 사이트를 보여 줘요.

## Interview

- Q1: `moai update`가 "전부 최신"으로 끝날 때도 보여 줄까요? → A: 보여 줘요 (사용자 선택, 결정 111).
- Q2: 설치 스크립트에서 어디까지 되면 성공인가요? → A: skill과 agents까지 설치됐거나 최신일 때만이에요 (사용자 선택, 결정 111).
- Q3: 안내 문장의 언어는요? → A: en·ko·ja·zh 네 가지예요 (사용자 선택, 결정 111).
- Q4: (사용자가 먼저 지시) 완료 안내에 공식 문서 안내도 넣나요? → A: https://adk.mo.ai.kr 안내를 넣어요. 조건과 언어는 star 안내와 같아요 (사용자 지시, 결정 112).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | "전부 최신"에도 보여 줘요. | 사용자 선택(결정 111). | 그 화면의 호출 한 줄을 지워요. |
| D-2 | 설치는 skill까지 준비됐을 때만 보여 줘요. | 사용자 선택(결정 111). | 조건 하나를 지워요. |
| D-3 | en·ko·ja·zh 네 언어예요. | 사용자 선택(결정 111). | 문장을 더하거나 빼요. |
| D-4 | 확인할 명령이 남은 화면(옛 파일 정리, 스위치 스크립트, Go `moai` 옮기기, 훅, 충돌 교체)에는 안내를 붙이지 않아요. | 화면 마지막에 읽을 것은 남은 명령이에요. 그 단계가 끝난 실행에서 안내가 나와요. | 조건 하나를 지워요. |
| D-5 | 공식 문서 안내를 같이 넣고, 순서는 문서 다음 star예요. | 넣는 것은 사용자 지시(결정 112), 순서는 레인이 정했어요. | 두 줄씩 자리를 바꿔요. |
| D-6 | `moai update`의 안내 언어는 `MOAI_LANG`, 프로젝트 `user_chat`, HOME의 대화 언어, locale 순서예요. | 화면 언어 규칙에는 ja·zh가 없고, 설치 때 고른 언어가 HOME에 있어요. | HOME 단계를 빼요. |
| D-7 | 안내가 나갈 때는 설치 스크립트의 `Documentation:` 줄을 빼요. | 문서 링크가 둘이 되고 저장소 링크가 두 번 나와요. | 그 조건을 지워요. |

## Result

이어받은 레인(samuel, 2026-12-09)이 먼저 작성한 레인이 남긴 테스트 위에서 구현을 마쳤어요. head와 받은 체크는 READY 노트에 있어요.

- 구현: `src/update_tux.rs`(안내 언어 설정, REQ-11 순서의 언어 결정, 남은 일 판정 `nothing_waits`, 두 성공 화면 끝의 `star_notice`), `src/update_tux/tidy.rs`(남은 tidy 단계 판정 한 함수), `src/update.rs`(실행 시작에 안내 언어를 정하는 호출, 승인된 충돌 교체가 없는 라우팅 충돌을 남겼다고 화면에 알리는 줄), `install/install.sh`와 `install/install.ps1`(끝 네 줄, 막는 조건 표시, 도움말 예외 문장).
- 구현 중 정한 것: `install.ps1`은 PowerShell 진행 표시줄을 꺼요. 터미널에서 줄 사이와 마지막 줄 뒤에 진행 표시줄 글자가 다시 그려져 마지막 네 줄 비교가 흔들렸고, 끈 뒤 `pwsh` 테스트가 135초에서 23초로 줄었어요. 설치 스크립트가 찍는 줄은 그대로예요.
- 이어받은 테스트에서 고친 것: 언어 테스트가 HOME의 대화 언어를 `ja`로 바꾸면 출력 스타일 계획이 바뀌어 화면이 "전부 최신"이 아니게 돼요. 바꾼 뒤 한 번 더 적용하는 단계(`settle`)를 더했어요.
- AC-1 met · AC-2 met(sh) · AC-3 met(`pwsh`, macOS) · AC-4 met · AC-5 met · AC-6 met · AC-8 met: 각 verify 명령의 이름으로 통과했어요. 실제 Windows 실행은 unverified예요.
- AC-7 not_run: 리뷰어가 diff를 읽는 manual 기준이에요. 작성 레인이 본 것: 더한 줄은 정해진 문자열의 출력, 이미 있는 언어 설정과 HOME의 언어 파일 읽기뿐이고 네트워크 호출과 파일 쓰기는 없어요.
- 가드 뮤턴트 23개를 하나씩 적용했어요. 처음 실행에서 20개가 죽고 3개가 살아남았어요: update 화면의 충돌 제안 확인(충돌 행이 이미 안내를 막아 늘 중복이라 지웠어요), 설치 스크립트 둘의 "Go `moai`를 묻고도 옮기지 못함"(쓸 수 없는 폴더의 Go `moai` 사례를 더해 둘 다 죽였어요). 삭제와 새 사례 뒤 같은 테스트 모음의 기준 실행은 통과예요.
- 위험 경로: 이 변경은 삭제·권한·프로세스 시작을 더하지 않아요. 설치 스크립트 둘은 임시 HOME과 가짜 릴리스 파일로 실제 스크립트를 끝까지 돌렸고(Go `moai`를 옮긴 경우, 쓸 수 없는 폴더라 옮기지 못한 경우 포함), `moai update`는 실제 바이너리를 임시 HOME에서 pty와 파이프로 돌렸어요.
- not_run과 unverified: 일본어·중국어 문장의 원어민 확인, 실제 Windows와 Linux 실행, 새로 빌드한 `moai`를 설치해 보는 일, 공개 `adk.mo.ai.kr` 주소의 응답.
- 범위: `src/update_tux/tidy.rs`를 구현 중에 범위에 더했고 Scope 줄에 적었어요. `src/main.rs`는 건드리지 않았어요.
