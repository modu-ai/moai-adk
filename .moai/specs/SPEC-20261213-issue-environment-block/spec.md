---
id: SPEC-20261213-issue-environment-block
title: "이슈 초안과 버그 양식에 원인 찾기용 환경 블록 넣기"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 선택(리더 채팅 질문, 추천값으로 승인·환경 붙여넣기 칸 선택, 2026-12-13 23:29 KST; 리더 USER-DECISION 노트 15090, 결정 로그 325행)", digest: "sha256:c32de8979919a4b33bdd16d1cba9782dcd9abf551a6901fa618b0ebcb23a0613"}
---

# 이슈 초안과 버그 양식에 원인 찾기용 환경 블록 넣기

## Intent

moai가 패닉 때 만드는 이슈 초안은 버전, OS·ARCH, 명령, 위치, 오류만 담아요. 설치 경로, 세대(v3/v4), 남은 v3 훅, Claude Code·git 버전 같은 것은 사람이 따로 되물어야 해요(GitHub #3249). 저장소의 이슈 양식 넷은 내부 작업용 한국어 양식이라 외부 버그 신고에 맞지 않아요. 초안과 새 공개 버그 양식이 같은 형식의 환경 블록을 갖게 해요.

이 SPEC은 `SPEC-20261208-improvement-participation`의 REQ-13(초안에 담는 항목을 버전·OS·ARCH·하위 명령·위치·오류 첫 줄로 제한)을 REQ-1·REQ-2로 바꿔요. 나머지 참여 규칙(동의, 가림, 보내기 전 전체 표시, 기본 No)은 그대로예요.

## Docs

버그를 신고하는 사람을 위한 것이에요. `moai doctor --issue-info`를 실행하면 버전, OS, 설치 종류, 셸, git·Claude Code 버전, v3 흔적 같은 13줄이 나오고, 공개 버그 양식의 환경 칸에 붙이면 돼요. 경로, 사용자 이름, 프로젝트 이름, 환경 변수 값은 나오지 않아요. 읽지 못한 값은 `unknown`으로 나와요. 3.x 사용자는 이 명령이 없어서 환경 칸을 비워 둘 수 있어요.

## Non-goals

- 패닉이 아닌 실패(오류 종료)에서 초안을 만들지 않아요.
- 초안의 제목과 지문(중복 판정)은 바꾸지 않아요.
- 설치 스크립트(install.sh·ps1)를 구별하는 표식은 만들지 않아요.
- 내부 작업 양식 넷의 내용과 규칙은 바꾸지 않아요.
- 초안의 예비 링크를 새 양식으로 바꾸지 않아요(양식이 `main`에 닿은 뒤의 일).

## Requirements

- REQ-1: The panic draft body shall hold the environment block, one blank line, then the command, location and error lines.
- REQ-2: The environment block shall hold the lines `moai version`, `OS`, `Build`, `Install`, `Shell`, `git`, `Claude Code`, `API endpoint`, `PATH moai`, `v3 traces`, `Earlier state folder`, `Project` and `Language` in that order.
- REQ-3: Each value of the block shall be a build constant, a word from a list in the source, a dotted number, a hex commit or a language tag of the fixed shape.
- REQ-4: The block shall never hold a path, a user name, a host name, a URL, a project name or an environment variable value.
- REQ-5: IF a value cannot be read, THEN moai shall print `unknown` on that line.
- REQ-6: When moai starts a version probe for the block, moai shall stop the probe after five seconds.
- REQ-7 (REQ-6): IF a probe is missing, fails or is stopped, THEN moai shall print `unknown` with the reason `not found`, `unreadable` or `timeout` on that line.
- REQ-8: The collector shall gather the block only for a draft moai is about to show or for `moai doctor --issue-info`.
- REQ-9: The fingerprint of a failure shall be computed from the command, location and masked error line only.
- REQ-10: When `moai doctor --issue-info` runs, moai shall print the block alone on standard output, on a terminal and on a pipe alike.
- REQ-11 (REQ-10): IF that block holds a secret shape or the HOME path, THEN moai shall exit non-zero without printing the block.
- REQ-12: The command `moai doctor --issue-info` shall write no file.
- REQ-13: The draft and `moai doctor --issue-info` shall use one renderer for the block.
- REQ-14: The public bug form shall require the version, operating system, install method, reproduction and redaction fields.
- REQ-15: The public bug form shall name `moai doctor --issue-info` as the source of its environment field.
- REQ-16: The public bug form shall set only the label `type:fix`.

환경 블록의 형식(키는 영어, 한 줄에 하나, 모든 줄이 늘 있음):

```
moai version: 4.2650.1
OS: macos 27.2 aarch64
Build: release, commit 1c6db3461d4f
Install: release-layout
Shell: zsh
git: 2.50.1
Claude Code: 2.1.346
API endpoint: default
PATH moai: rust
v3 traces: home none, project none, project hooks 0
Earlier state folder: absent
Project: languages rust, typescript; flow next-flow
Language: ko
```

| 줄 | 출처 | 규칙 |
| --- | --- | --- |
| moai version | `BUILD_VERSION` | 늘 있음 |
| OS | `consts::OS`·`ARCH`와 버전: macOS `SystemVersion.plist`, Linux `/etc/os-release`(WSL은 `/proc/sys/kernel/osrelease`), Windows `cmd /c ver` | 배포판 id는 목록 밖이면 `other`, 버전은 `N(.N){0,3}`만 |
| Build | `BUILD_NOTE`, `BUILD_COMMIT` | release·CI·local·unnumbered, 커밋 12자리(`+dirty`), 40자리 hex가 아니면 `commit unknown` |
| Install | 정규화한 실행 파일 위치 | `release-layout`, `cargo`, `cargo-target`, `other`. 경로는 적지 않음 |
| Shell | `$SHELL`의 파일 이름 | 아는 셸 목록, 그 밖은 `other` |
| git | `git --version` | 숫자만 |
| Claude Code | 기존 `claude_version()` | 숫자만 |
| API endpoint | 이 프로세스의 `ANTHROPIC_BASE_URL` | `default`, `z.ai`, `other`만. URL은 적지 않음 |
| PATH moai | 기존 PATH의 첫 `moai` 검사 | 세대 낱말(`rust`, `go`, `unknown`, `not probed`, `none`) |
| v3 traces | HOME·프로젝트 분류와 `.claude/settings.json`의 Go 세대 훅 | 판정 낱말과 개수만. 프로젝트 폴더가 없으면 `n/a` |
| Earlier state folder | `~/.moai-cli`가 있는지 | `present`, `absent`, `unknown` |
| Project | 프로필의 감지 언어(목록 밖은 `other N`)와 흐름 이름 | 프로필이 없으면 `none`, 못 읽으면 `unreadable`. `tools` 글은 넣지 않음 |
| Language | 기록된 HOME 언어, 없으면 로캘 | `ll`·`ll-RR` 모양만 |

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-13): 픽스처 값으로 만든 블록이 정해진 13줄 순서와 같고, 초안 본문은 블록, 빈 줄, Command·Location·Error예요 · verify: `cargo nextest run --locked --offline --lib participation::facts`
- AC-2 (REQ-3, REQ-4): 사용자 이름, HOME, 프로젝트 폴더 이름, 토큰 모양, 경로를 os-release·프로필·로캘·SHELL·API 주소·가짜 도구 출력에 심어도 블록에 남지 않아요 · verify: `cargo nextest run --locked --offline --test participation_cli issue_block_leaks`
- AC-3 (REQ-5, REQ-6, REQ-7): git·claude가 없음·실패·멈춤·이상 출력이거나 HOME이 없으면 `unknown`이고 추측한 값이 없어요 · verify: `cargo nextest run --locked --offline --test participation_cli issue_block_unknown`
- AC-4 (REQ-8, REQ-9): 참여하지 않거나 파이프인 패닉은 git·claude를 부르지 않고, 환경이 바뀌어도 같은 오류는 다시 묻지 않아요 · verify: `cargo nextest run --locked --offline --test participation_cli issue_block_quiet`
- AC-5 (REQ-10, REQ-11, REQ-12, REQ-13): 같은 환경에서 `doctor --issue-info`의 출력이 초안의 블록과 바이트까지 같고, 터미널과 파이프가 같고, 파일을 쓰지 않아요 · verify: `cargo nextest run --locked --offline --test participation_cli issue_info` 그리고 `cargo nextest run --locked --offline --test moai_doctor_cli`
- AC-6 (REQ-14, REQ-15, REQ-16): 공개 양식의 필수 칸, 명령 안내, 라벨이 맞고 내부 양식 넷의 규칙은 그대로예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(github_repo_settings)'`
- AC-7 (REQ-1): 카드 체크가 `result=PASS`예요 · verify: `moai card ci-check <card> --generation <g>`

## Scope

- write: `.moai/specs/SPEC-20261213-issue-environment-block/`, `src/participation.rs`, `src/participation/facts.rs`, `src/ops/doctor.rs`, `src/main.rs`, `src/help.rs`, `tests/participation_cli.rs`, `tests/moai_doctor_cli.rs`, `tests/home_write_scan.rs`(HOME 읽기 표가 요구할 때), `tests/card/github_repo_settings.rs`, `tools/repo_scans.json`, `.github/ISSUE_TEMPLATE/bug-report.yml`, `.github/moai/README.md`, `SUPPORT.md`, `docs-site/src/content/docs/help/diagnose.md`, `docs-site/src/content/docs/ko/help/diagnose.md`, `docs-site/src/content/docs/ja/help/diagnose.md`, `docs-site/src/content/docs/zh/help/diagnose.md`
- read-only: `src/lib.rs`, `src/headver.rs`, `src/build_commit.rs`, `src/bin_names.rs`, `src/claude.rs`, `src/install.rs`, `src/state_root.rs`, `src/go_hooks.rs`, `src/language.rs`, `src/profile.rs`, `src/redact.rs`, `.github/ISSUE_TEMPLATE/config.yml`
- forbidden: 내부 작업 양식 넷 바꾸기, 기존 가림·still_sensitive 검사 약화, 기존 참여 테스트 삭제나 완화, 보호 설정(`.github`)에서 새 공개 양식과 그 README 줄 밖의 변경

`.github`는 프로필의 보호 영역이에요. 이 SPEC은 새 공개 양식 하나와 `.github/moai/README.md`의 그 설명만 바꿔요. `src/help.rs`와 `tools/repo_scans.json`은 공유 파일이라 line lease로 써요.

## Plan

1. `src/participation/facts.rs`를 테스트부터: 값 모으기와 글 만들기를 나눠 픽스처로 형식과 OS 파서를 고정해요.
2. 초안에 블록을 넣어요. 지문을 먼저 계산하고 이미 보인 오류면 모으지 않아요. 가짜 `git`·`claude`(멈춤 포함)로 확인해요.
3. `moai doctor --issue-info`를 넣고 터미널·파이프 모두 블록만 출력해요.
4. 공개 양식 `bug-report.yml`과 README 설명, 양식 테스트(내부 넷의 규칙은 그대로, 공개 양식 규칙을 따로).
5. `SUPPORT.md`와 네 언어의 `diagnose.md`.
6. guard mutant, 멈춘 도구의 위험 경로 직접 실행, 카드 체크, `## Result`.

## Risks

- 참여에 동의한 사용자가 전보다 많은 항목을 보내게 돼요. 보내기 전 전체가 보이고 기본이 No인 것은 그대로예요.
- 최악의 경우 도구 확인이 차례로 5초씩 걸려 초안이 약 15초 늦어요.
- Windows 버전 읽기는 릴리스 CI까지 확인되지 않아요(`participation_cli`는 unix 전용).
- GitHub가 양식을 그리는 것은 `main`에 닿은 뒤에야 확인돼요.
- 약화 테스트 검사가 양식 개수 테스트(넷)를 바꾸는 head를 보류할 수 있어요.
- `src/main.rs`는 지금 다른 작업의 예약에 있어요. 쓰기 전에 그 보유자와 순서를 맞춰요.

## Interview

- none: 승인 전이에요. 승인할 때 D-1~D-9(추천값)을 함께 물어요. 공개되는 글이 달라지는 D-1~D-6은 꼭 확인이 필요해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 참여 동의를 다시 묻지 않아요 | 보낼 때마다 전체 초안을 보이고 기본이 No예요 | 동의를 다시 받기 |
| D-2 | 프로젝트 줄에는 언어와 흐름 이름만 넣어요 | `tools`는 자유 글이라 이름이 새어 나갈 수 있어요 | 허용 목록 도구 이름과 `+N other` |
| D-3 | 설치 스크립트를 구별하지 않고 `release-layout`이라고 적어요 | 구별하려면 설치 스크립트가 HOME에 표식을 써야 해요 | 설치 표식 추가 |
| D-4 | "cc·glm" 대신 `API endpoint`를 `default`·`z.ai`·`other`로 적어요 | 실행 중인 세션의 실제 값이고 URL은 남지 않아요 | 항목 빼기 |
| D-5 | PATH의 첫 `moai`에 `--version`을 실행해요 | 남은 3.x 실행 파일을 보여요 | 항목 빼기 |
| D-6 | `~/.moai-cli`는 v3 흔적이 아니라 따로 한 줄로 적어요 | 이 Rust 세대의 옛 이름이에요 | 줄 빼기 |
| D-7 | 공개 양식은 영어에 한국어를 함께 적어요 | 외부 사용자가 읽어요 | 한국어만 |
| D-8 | 환경 붙여넣기 칸은 선택이에요 | 3.x 사용자에게는 명령이 없어요 | 필수 |
| D-9 | 초안의 예비 링크를 아직 새 양식으로 돌리지 않아요 | 양식은 `main`에 닿아야 동작해요 | `?template=bug-report.yml`로 바꾸기 |

## Result

- AC-1: met — `1ff5fea64d`와 같은 소스에서 verify 명령 그대로 7/7(로컬)
- AC-2: met — 같은 소스, `issue_block_leaks` 2/2
- AC-3: met — 같은 소스, `issue_block_unknown` 2/2
- AC-4: met — 같은 소스, `issue_block_quiet` 2/2
- AC-5: met — 같은 소스, `issue_info` 4/4와 `moai_doctor_cli` 40/40
- AC-6: met — 같은 소스, `github_repo_settings` 22/22
- AC-7: not_run — 카드 체크는 제출할 때 돌려요. 여기서는 아직 돌리지 않았어요.

커밋(브랜치 `spec/issue-environment-block-20261213`):

- `3c554d610e`: 환경 블록, 패닉 초안, 공개 버그 양식 `.github/ISSUE_TEMPLATE/bug-report.yml`, `.github/moai/README.md`, `SUPPORT.md`, docs-site `help/diagnose.md`(en·ko·ja·zh)
- `2423473c8c`: `src/help.rs`의 help 예시와 한국어 인자 설명
- `1ff5fea64d`: `moai doctor --issue-info`

로컬 검사:

- `3c554d610e`: lib participation + participation_cli 37/37, 카드 테스트 github_repo_settings 22/22, 스캔 타깃 15개 188/188, cargo fmt 확인과 clippy `-D warnings` 통과, ko·ja·zh docs-stamp 완료
- `3c554d610e` 가드 뮤턴트 9개: 모두 exit 100
- `1ff5fea64d`: participation_cli + moai_doctor_cli 67/67, lib participation 14/14, 스캔 타깃 11개 165/165, help·명령줄 타깃 12개 96/96, lib·bin help 필터 48/48, bin 테스트 76/76, fmt 확인과 clippy 통과
- `1ff5fea64d` 가드 뮤턴트 8개: 5개는 exit 100, 3개(옵션 충돌, `--project` 전달, HOME 없음)는 함께 적용해 exit 101이고 테스트마다 자기 단언에서 실패
- 바꾼 기존 테스트: `form_set_is_exactly_the_decided_four` → `form_set_is_the_decided_four_and_the_public_form`
- 첫 카드 체크에서 `home_root` 가드가 `participation/facts.rs`의 옛 폴더 상수 직접 사용을 잡았어요. `home_root::both_state_dirs`를 쓰도록 고쳤고(동작은 같아요) 가드의 허용 목록은 그대로예요. 고친 뒤 lib home_root·participation 22/22, participation_cli·moai_doctor_cli·스캔 4개 111/111, fmt·clippy 통과

SPEC에 규칙이 없어 정한 것:

- 프로젝트 폴더는 현재 폴더부터 위로 HOME에 닿기 전까지에서 `.git`, `.moai`, `.moai-cli` 중 하나가 있는 가장 가까운 폴더예요.
- WSL은 `linux wsl <distro> <version> <arch>`로 나와요.
- 언어 태그는 두 글자 코드만 받아요.
- git과 claude는 기존 코드처럼 PATH로 찾고, moai 확인은 상대 경로 PATH 항목을 거부해요.
- 도구 셋이 멈추면 차례로 기다려 최악의 경우 약 15초예요.
- `--issue-info`를 `--auth-status`나 `--table`과 함께 쓰면 사용법 오류이고, `--managed-dir`는 무시해요. `--project`는 따라요.
- HOME이 없거나 비어 있으면 블록은 `unknown` 값을 담아 나와요.
- 거부할 때는 stderr 한 줄을 내고 exit 1이에요.
- 자동 업데이트 단계 전에 답하므로 업데이트 확인을 예약하지 않아요.

하지 않은 검사:

- Windows와 Linux 실행(Windows `ver` 경로는 픽스처로만 확인), docs site 빌드, GitHub의 양식 화면 확인

이 작업 밖에 남은 것:

- 초안의 예비 링크는 아직 이전 위치를 가리켜요(D-9).
- 공개 양식은 `main`에 닿아야 사용자에게 동작해요.
