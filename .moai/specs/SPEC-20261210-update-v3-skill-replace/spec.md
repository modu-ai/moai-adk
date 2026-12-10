---
id: SPEC-20261210-update-v3-skill-replace
title: "The guided backup-replace of an unmanaged skills/moai runs from the command the preview spells, and a blocked host never reads as up to date"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "사용자 선택(리더 채팅, 사용자 결정 184·위임 결정 131), 결정 로그 201행, 카드 노트 14268: 전부 기본값대로 승인, head 337eb66c7b594501a4e6f33d4b382eccfccaaf81"
  digest: sha256:754ca370582b24a5bada4d5ebb676acb4846d0b5878272004e77630bfa1c8453
---

# The guided backup-replace of an unmanaged skills/moai runs from the command the preview spells, and a blocked host never reads as up to date

## Intent

v4를 내기 전에 끝내야 하는 v3 이전 문제(사용자 결정 184의 둘째 🔴)예요. `~/.claude/skills/moai`가 Go-era 패키지(소유 기록 없음)면 `moai update` 미리 보기가 그 호스트를 blocked로 두고 `--confirm-backup-replace <token>`을 안내하는데, 그 플래그는 저수준 `update-apply`에만 있고 `moai update`는 그것을 unexpected argument로 거절해요(실측: 재현 노트 14212, exit 2). 안내만으로는 사용자가 도달할 수 없고, 저수준 길(update-plan → result를 stdin → update-apply, digest는 update-plan의 것)은 안내에 전혀 없어요. 같은 HOME에서 설치 스크립트는 blocked 호스트를 "already installed and up to date"로 끝내고, 언어 기록도 Go 파일이 치워지기 전에 돌아 실패해요(priscilla의 C-952 감사 발견, 기준 4).

## Docs

Go-era `skills/moai`를 가진 사람에게: `moai update` 미리 보기가 알려주는 명령(`moai update --confirm <digest> --confirm-backup-replace <token>`)을 그대로 돌리면 옛 폴더가 날짜 백업 폴더로 보관된 뒤 v4 패키지로 교체돼요. 되돌리기는 백업 폴더로 다시 옮기면 돼요. 설치 스크립트는 호스트가 막혀 있으면 막힌 이유와 끝내는 명령을 알려주고, 언어 기록은 Go 파일이 치워진 뒤에 이루어져요.

## Non-goals

- 소유 기록이 있는 정상 갈래의 세 방향 병합은 바뀌지 않아요.
- backup-then-replace의 자동 실행은 없어요 — 토큰 확인과 --confirm은 그대로예요.
- Go 세대 HOME 정리(--confirm-home)와 이름 전환(--confirm-switch)은 그대로예요.

## Requirements

- REQ-1: `moai update --confirm <digest>` shall take `--confirm-backup-replace <token>` (repeatable, never alone) and apply the backup-then-replace of the host whose `backup_then_replace.confirm_token` the confirmed plan names — the old folder moves into the dated backup, then the package replaces it.
- REQ-2: A token that no offer of the confirmed plan names shall be refused before the first write; the flag without `--confirm` is refused too.
- REQ-3: The installer shall not end a blocked host with the up-to-date success line — it names the blocked reason and the exact finishing command instead.
- REQ-4: The installer shall record the conversation language after the Go edition's file moved aside, so a Go-era home records it without the could-not-record warning; the recording stays before the closing notice.

## Acceptance

- AC-1 (REQ-1): RED→GREEN — `the_guided_backup_replace_flag_is_taken_by_update_confirm`: the preview token taken by `moai update --confirm` replaces the folder (`status: replaced`) and names `backup_dir`; today the same command exits 2 · verify: `cargo nextest run --locked --offline --test install_no_dead_ends`
- AC-2 (REQ-2): a token no plan offer names is refused before the first write; flag alone is refused · verify: 코드 판독(토큰 매칭 갈래) + 기존 without-flag 테스트 유지
- AC-3 (REQ-3): install.sh의 nothing_to_apply 분기가 `"preflight":"blocked"`를 보고 이유·명령을 말함 · verify: `bash -n install/install.sh` + shipped-text citation 스캔 통과
- AC-4 (REQ-4): RED→GREEN — `the_language_is_recorded_after_the_go_file_moved_aside`: Go shim이 있는 동안 거절하는 guard 아래 --yes 설치가 language.yaml을 기록하고 경고가 없음 · verify: `cargo nextest run --locked --offline --test install_script_cli`

## Scope

- write: `.moai/specs/SPEC-20261210-update-v3-skill-replace/spec.md`, `src/update.rs`, `src/main.rs`, `src/help.rs`, `install/install.sh`, `tests/install_no_dead_ends.rs`, `tests/install_script_cli.rs`
- read_only: `src/glm_settings.rs`, `src/host_wake.rs`
- forbidden: `src/hook*`, `src/program.rs`, `src/audit_clone.rs`, `src/card/**`, `src/ledger/**`

## Plan

1. 미리 보기가 안내하는 flag를 `moai update --confirm`이 실제로 받게 하고(토큰 검증 + backup-then-replace 적용), 안내 명령의 end-to-end를 테스트로 고정(RED 먼저).
2. install.sh의 nothing_to_apply 분기에 blocked 검사를 더해 이유·명령을 말하게 하고, shipped-text 인용 스캔을 통과하게 유지.
3. record_language를 finish의 go_aside 뒤로 옮기고 Go-guard 테스트로 고정(RED 먼저).

## Risks

- backup-then-replace는 사용자 데이터를 덮는 유일한 길이라 토큰 검증과 --confirm 조합을 빠뜨리면 안전이 무너져요 — REQ-2의 거절 갈래가 절반이에요.
- install.sh의 출력 순서를 바꾸면 마지막 화면 줄 단정(star notice)이 깨져요 — 언어 기록은 finish 안의 go_aside 직후에 두어 notice가 마지막으로 남아요.

## Interview

- Q1: 왜 구현 커밋이 승인보다 먼저 있나요? → A: 레인이 등급을 tier 1으로 잘못 판단해(SPEC 없이 진행하라는 디스패치 기준) 구현 커밋 4개와 check affected 수신증을 먼저 만들었어요. submit 게이트가 tier 2 바닥 경로(install.sh, src/update.rs)를 가리키며 처음 SPEC을 요구했고(카드 노트 14266), 되돌리면 수신증·재현 증거를 잃어 그대로 두고 소급 승인을 요청해요. later.md에 같은 원인(card take가 tier 2 바닥 경로를 볼 때 SPEC 요구)이 기록돼 있어요. 다른 질문은 없었어요 — 모든 기본값은 리더 디스패치와 사용자 결정 184·131이 정했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 안내 flag는 `moai update --confirm`이 받는 옵션이 되고, 토큰은 미리 보기의 backup_then_replace.confirm_token과 일치할 때만 백업 뒤 교체를 실행해요 | 리더 디스패치(C-948) + 사용자 결정 184; 사용자가 안내를 따라가면 끝까지 가야 해요 | update-apply 전용으로 되돌려요 |
| D-2 | install.sh는 blocked 호스트를 up-to-date로 끝내지 않고 이유·명령을 말해요 | 리더 디스패치(기준 3); 막다른 길을 성공 줄로 위장하지 않아요 | 성공 줄로 되돌려요 |
| D-3 | 언어 기록은 finish의 go_aside 뒤(마지막 안내보다 앞)로 옮겨요 | 리더 디스패치(기준 4, C-952 감사 발견); Go-era HOME은 쓰기를 거절해요 | 옛 순서로 되돌려요 |
