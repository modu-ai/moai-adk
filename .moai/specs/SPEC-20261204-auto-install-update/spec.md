---
id: SPEC-20261204-auto-install-update
title: "moai 바이너리 업데이트를 백그라운드에서 자동 설치하고 /moai update를 안내해요"
status: approved
revision: 1
created: 2026-12-04
branch: spec/auto-install-update-20261204
approval: {by: user, at: 2026-12-04, basis: "리더 결정 노트 12691: 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 ① 확인 시점(하루 1회 이하, moai 실행·상태줄 갱신 때 백그라운드) ② 내려받기 원본(GitHub 릴리스 moai-adk-v* 자산 + 릴리스 흐름의 사람 확인 자산 첨부 단계 추가) ③ 검증 수준(첫 판은 체크섬까지, 서명은 인프라 후) ④ 끄기(설정+환경변수, 로컬 개발 빌드 항상 무시) ⑤ 채널(설치 버전이 따라감)을 담았어요. 승인은 실제 릴리스·태그·게시를 허락하지 않고 release.yml 변경과 테스트까지만이며, 위험 경로 실측은 임시 HOME 픽스처로만 해요. 승인 대상 digest는 작성자가 spec show로 다시 읽어 같은 값을 확인한 이 개정 1의 값이에요.", digest: "sha256:e9cfd7ca810597d22729fd8285d8ecc04833b0a8217eea2e2ed97e53f2e35d75"}
---

# moai 바이너리 업데이트를 백그라운드에서 자동 설치하고 /moai update를 안내해요

## Intent

moai 바이너리 설치는 지금 손으로 해요(릴리스 빌드를 만들고, 상태 폴더의 versions 폴더에 복사하고, bin 링크를 바꿈). 새 릴리스를 알아서 받아 오는 경로가 없어요. 사용자 제안(2026-12-04): "moai 바이너리는 자동으로 설치 업데이트 하고 /moai update를 하라고 안내를 하도록 처리를 바꾸는건 어떨까? claude도 자동 업데이트가 진행이 되고 ✔ Update installed · Restart to update 라고 안내하듯이." 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- Claude Code 공식 문서(https://code.claude.com/docs/en/setup, 2026-12-04 읽음): "Native installations automatically update in the background to keep you on the latest version.", "Claude Code checks for updates on startup and periodically while running. Updates download and install in the background, then take effect the next time you start Claude Code." — 확인은 시작 때와 실행 중 주기적, 설치는 백그라운드, 적용은 다음 시작부터예요. 채널은 `autoUpdatesChannel`("latest" 기본, "stable"은 보통 일주일 뒤), `minimumVersion`으로 다운그레이드 방지, 끄기는 settings의 env 키에 `DISABLE_AUTOUPDATER=1`(백그라운드 확인만 끔 — `claude update`는 유지), 모든 갱신 경로 차단은 `DISABLE_UPDATES`예요. 버전은 `~/.local/share/claude/versions/`에 두고 런처 심링크를 바꾸며, 오래된 버전은 실행 중인 것과 최신 두 개를 남기고 정리해요. 무결성은 릴리스마다 플랫폼별 SHA256을 담은 `manifest.json`을 GPG 서명해 검증하고(서명이 목록 전체를 전이적으로 보증), 그 위에 플랫폼 서명을 얹어요. 패키지 관리자 설치는 기본 수동이고 `CLAUDE_CODE_PACKAGE_MANAGER_AUTO_UPDATE=1`이면 백그라운드 업그레이드 후 성공 시 재시작 안내를 보여 줘요.
- 같은 문서의 settings-reference(https://code.claude.com/docs/en/settings-reference, 2026-12-04 읽음): 갱신 관련 키는 `autoUpdatesChannel`·`minimumVersion`(어느 설정 파일이든)과 관리자용 `requiredMinimumVersion`·`requiredMaximumVersion`이에요. 예전 문서의 `autoUpdates` 불리언 키는 이 페이지에 없어요(끄기는 위의 env 방식이 현행 문서예요 — anthropics/claude-code #56723).
- 이 저장소의 릴리스 현실: `.github/workflows/release.yml`(SPEC-20261125-headver-weekly-release)은 사람이 `release/**` 브랜치를 push할 때 번호와 tag `moai-adk-v{version}`을 정하고 바이너리를 빌드해 검증하지만, "create a tag, create or publish a release, upload anything"은 절대 하지 않아요 — tag와 릴리스 게시는 매번 사용자 확인(Skills case 2)이에요. 그래서 **오늘 게시된 자동 내려받기 원본(GitHub release 자산)은 없어요**. 또 SPEC-20261119의 Result가 기록한 갭: `install/install.sh`·`install.ps1`은 릴리스를 `moai-cli-v` 접두어로만 찾아 `moai-adk-v*` 게시를 찾지 못해요.
- 상태줄: `4.2649.78-dev (🙏 update)` 표시는 `src/statusline/render.rs`가 그리고, 조건은 `src/statusline/state.rs`의 `project_apply_is_older`(프로젝트 적용 층이 설치 바이너리보다 오래된 경우)예요. 지금 문구는 무엇을 해야 하는지 말하지 않아요.
- 위험 경로 실측은 임시 HOME과 가짜 릴리스 서버·픽스처로만 하고, 실제 `~/.moai`는 건드리지 않아요.

## Non-goals

- 스킬·에이전트·규칙과 프로젝트 층의 자동 적용 — 지금처럼 `/moai update`가 확인받고 적용해요.
- 릴리스 게시 자동화 — tag와 게시는 계속 사람이 확인해요.
- 서명 키 체계 — 이 저장소에 아직 서명 인프라가 없어 첫 판은 체크섬 검증까지예요(D-3).
- 로컬 개발 빌드(`-dev`, `MOAI_LOCAL_BUILD`)를 덮어쓰는 일 — 자동 갱신이 무시해요.

## Requirements

- REQ-1: When a `moai` command starts or the status line refreshes and the last automatic check is older than once per day, the run shall schedule one background update check that never waits on the user's command · failure: none — a check already done within the window runs again only on the next window.
- REQ-2 (REQ-1): The background check shall update the installed binary from the installed binary's release channel (release, or rc when the version marks a pre-release) — reading that channel's newest release metadata, downloading the release's binary asset, and verifying its checksum against the release's checksum asset before any install · failure: a failed download, an unverifiable checksum, or a mismatch leaves the installed binary and the bin link exactly as they are.
- REQ-3 (REQ-2): The install shall expand the verified binary into the versions folder under the state folder and replace the bin link atomically, so a running `moai` never loses its mapped binary · failure: none — the previous version stays installed and listed.
- REQ-4 (REQ-2): After a successful install, the status line, the next `moai` run and the status line's `update` marker shall name the installed version together with the `/moai update` command in one line · failure: none.
- REQ-5: When the off setting, the off environment variable, or a local development build of the running binary (a `-dev` version or one built with the local build counter) is in effect, the check shall download nothing and change nothing · failure: none — the check is skipped until the setting, the variable or the build type changes, and nothing on disk or the network is touched.
- REQ-6 (REQ-1): The change shall keep every automatic path limited to the binary · failure: none — the skills, agents, rules and the project layer keep the `/moai update` confirmation path exactly as before.
- REQ-7: Everything this SPEC does not touch shall stay exactly as before · failure: none.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 임시 HOME과 가짜 릴리스 픽스처에서 새 릴리스가 있으면 백그라운드가 체크섬을 검증한 뒤 versions 폴더에 펼치고 bin 링크를 원자적으로 바꾸며, 내려받기 실패·검증 불가·불일치 때 이전 버전과 링크가 그대로 남는 것을 Rust 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test auto_update_cli`
- AC-2 (REQ-4, REQ-5): 설치 뒤 상태줄과 다음 moai 실행이 `/moai update` 한 줄을 보여 주고 🙏 표시가 같은 명령을 말하며, 끄기 설정·끄기 환경변수·로컬 개발 빌드에서는 아무것도 받거나 바꾸지 않는 것을 Rust 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test auto_update_cli`

## Scope

- write: `src/auto_update.rs` (신규 — 확인·내려받기·검증·설치)
- write: `src/main.rs` (실행 시 확인 스케줄)
- write: `src/statusline/render.rs`, `src/statusline/state.rs` (안내 문구와 조건)
- write: `src/update.rs` (설치 후 한 줄 안내)
- write: `tests/auto_update_cli.rs` (신규)
- read-only: `src/install.rs`(versions·bin 링크 경로 재사용), `src/versioning.rs`(채널·-dev 판별), `.github/workflows/release.yml`(자산 형태 근거)
- forbidden: 실측을 사용자 상태 폴더에서 하는 것(위험 경로 실측은 임시 HOME만), 스킬·에이전트·규칙·프로젝트 층의 자동 적용, 릴리스 게시 자동화, 로컬 개발 빌드 덮어쓰기

## Plan

1. (했어요) 조사: 공식 문서 두 페이지(위 Docs)와 이 저장소의 릴리스 현실(워크플로는 업로드하지 않음, 태그 `moai-adk-v*`, install 스크립트 접두어 갭), 상태줄 조건 위치.
2. 승인 뒤: 설계 확정(D-1~D-5의 사용자 선택 반영) → 확인·내려받기·검증·설치의 `src/auto_update.rs` 구현과 배선 → 안내 문구와 끄기 → 시험(임시 HOME+가짜 서버 픽스처) → `moai check affected --card`, SPEC Result.
3. 위험 경로 실측은 임시 HOME에서만 해요.

## Risks

- 내려받기 원본: 오늘 게시된 자동 자산이 없어요 — D-2가 게시 흐름의 최소 추가(사람이 확인하고 자산을 붙이는 단계)를 전제로 해요. 원본이 없으면 자동 갱신은 조용히 대기해요(사용자에게 해가 없어요).
- 네트워크·프록시 환경에서 확인이 실패해도 조용히 넘어가요 — 실패는 다음 창에서 다시 시도돼요.
- 원자적 링크 교체는 같은 파일시스템에서만 보장돼요 — versions 폴더와 bin 링크가 같은 볼륨에 있어야 해요(지금 구조가 그래요).
- 실행 중인 바이너리 교체는 하지 않아요(링크만 바꿈) — 다음 실행부터 새 버전이에요.

## Interview

- none: 방향은 사용자 제안(2026-12-04)과 카드 본문의 설계 후보가 정했고, 공식 문서 조사는 이 SPEC의 Docs에 출처·시각과 함께 기록했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 확인은 하루 한 번 이하, `moai` 실행 때와 상태줄 갱신 때 백그라운드로 해요 — 사용자를 기다리게 하지 않아요 | 사용자 제안 + 공식 문서의 "startup and periodically" 모델 | 수동 확인만 두는 개정 |
| D-2 | 내려받기 원본은 GitHub 릴리스(태그 `moai-adk-v*`)의 바이너리 자산+체크섬 자산이고, 릴리스 흐름에 자산 첨부 단계를 추가해요(사람이 확인하고 붙여요) | 기존 태그 규칙 유지; 워크플로가 업로드하지 않는 오늘 구조의 최소 추가; install 스크립트 접두어 갭은 별도 과제로 유지 | 서명된 manifest 체계를 먼저 도입하는 개정 |
| D-3 | 첫 판의 검증은 체크섬 자산 대조까지예요 — 서명 검증은 서명 인프라가 생길 때 더해요 | 이 저장소에 GPG 인프라가 없어요 | 서명 검증을 요구하는 개정 |
| D-4 | 끄기는 프로필 설정 값과 환경 변수(이름은 구현에서 정하고 문서화)로 하고, 로컬 개발 빌드는 항상 무시해요 | 공식 문서의 DISABLE_AUTOUPDATER 모델 | 끄기를 빼는 개정 |
| D-5 | 채널은 설치된 바이너리의 버전이 따라가요(release, prerelease면 rc) — 설정으로 채널을 바꾸는 건 이 범위 밖이에요 | 채널 키는 공식 문서에 있지만 이 저장소의 채널 운용은 rc 단계라 최소부터 | 채널 설정을 더하는 개정 |
