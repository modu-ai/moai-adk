---
id: SPEC-20261218-card-check-merged-registry
title: "카드 체크가 등록 테스트를 팁과 합친 트리에서도 돌리고 깨지면 READY에 알려요"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 승인 2026-12-19 08:20 KST: SPEC-20261218-card-check-merged-registry 1판, 선택 A(합친 트리 실패는 알림만, result=는 head 쪽으로), 리더 채팅 AskUserQuestion '승인, A 알림만'", digest: "sha256:81d8a35845cf9f6eaf44fab95c61772231e8291621b08d313a5f89a96cfb7da3"}
---

# 카드 체크가 등록 테스트를 팁과 합친 트리에서도 돌리고 깨지면 READY에 알려요

## Intent

"모든 X는 표에 한 줄" 같은 등록 테스트(명령 표, 바닥 목록, 키 고정)는 head 하나만으로는 통과하는데, 다른 head가 새 X를 더하면 합친 트리에서만 깨져요. 오늘 랜딩 게이트가 실제로 그렇게 실패했어요(resource-plan/apply 명령이 명령 표에 줄이 없었고, 그 전에는 `card_floor_walk`, `card_land_boundary` 키 고정 테스트도 같아요). 저장소에는 이미 이런 테스트를 모은 등록부 `tools/repo_scans.json`과, 두 쪽의 변경이 만나면 어느 항목이 필요한지 판정하는 `repo_scans::needed`가 있어요. 그런데 판정은 랜딩 때만 쓰이고 카드 체크(`check affected --card`)는 head 쪽만 돌려요. 카드 체크가 READY 전에 head와 로컬 통합 팁을 `git merge-tree --write-tree`로 합치고, 판정이 고른 등록 항목을 합친 트리에서 한 번 더 돌려 결과를 summary 한 줄과 READY에 알리도록 해요. 알림만 하고 카드 체크의 `result=`를 바꾸지 않아요: 막는 일은 랜딩 게이트가 이미 해요.

## Docs

none: 바뀌는 것은 카드 체크의 summary 한 단어와 READY 인용뿐이에요. 사용 방법은 그대로예요.

## Requirements

- REQ-1: When `check affected --card <base>..<head>`가 카드 단계를 끝내면, the 명령 shall 프로필의 통합 브랜치 로컬 팁과 head를 `git merge-tree --write-tree`로 합치고 그 트리를 임시 폴더(`<out>/merged/`, 분리된 워크트리)에 꺼내요.
- REQ-2 (REQ-1): When 합침이 충돌 없이 끝나면, the 명령 shall `repo_scans`의 판정(팁 쪽 변경과 head 쪽 변경이 한 항목의 규칙 파일과 범위에서 만나는 경우)이 고른 등록 항목의 `checks`를 합친 트리에서 heavy slot 안에서 돌려요.
- REQ-3 (REQ-2): The 명령 shall 결과를 summary 한 줄의 `merged=` 단어로 써요: `pass`, `fail:<항목 id,…>`, `none`(고른 항목 없음), `conflict`(합침 충돌), `not_run:<이유>`(팁 없음, 이미 팁 위에 있음, 등록부 읽기 실패, 임시 폴더 실패). 어느 값이어도 `result=`는 head 쪽 단계만으로 정해요.
- REQ-4 (REQ-3): IF `merged=fail`이면, THEN the 명령 shall 실패한 항목 id와 로그 위치를 한 줄로 더 찍어서 READY 노트가 그대로 인용하게 해요.
- REQ-5: The 등록부 shall 이번 실패 두 가지 부류의 테스트를 항목으로 가져요: 명령 표(모든 명령이 표에 한 줄), `card_land_boundary` 키 고정. 이미 항목이 있으면 더하지 않아요. `tools/repo_scans.json`은 공유 파일이라 `card line-lease`로만 써요.
- REQ-6: The `--list` 모드 shall 합친 트리 단계를 계획에 보이되(읽기 전용) 아무것도 쓰지 않아요.
- REQ-7 (REQ-1): IF 임시 합친 트리 폴더가 남아 있으면, THEN the 명령 shall 다음 실행 전에 그 폴더(`<out>/merged/` 안, 상대 경로)만 지우고 다른 경로는 건드리지 않아요.
- REQ-8 (REQ-1, REQ-2): IF 통합 브랜치 팁을 읽지 못하거나 임시 폴더나 등록부를 읽지 못하면, THEN the 명령 shall `merged=not_run:<이유>`로 알리고 `result=`는 head 쪽 결과로 끝내요.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 팁 쪽이 새 명령을 더하고 head 쪽이 명령 표 테스트를 바꾼 두 head의 픽스처에서, 나중 head의 카드 체크 summary가 `merged=fail:<id>`를 말하고 `result=`는 head 쪽 결과 그대로예요 · verify: `cargo test --test check_affected_binary_tests merged_registry_reports_a_break_only_the_merge_shows`
- AC-2 (REQ-3): 충돌하는 두 head는 `merged=conflict`, 팁 위에 이미 있는 head는 `merged=not_run:on_tip`, 고른 항목이 없으면 `merged=none`이에요 · verify: `cargo test --test check_affected_binary_tests merged_registry_words`
- AC-3 (REQ-4): `merged=fail`일 때 한 줄이 실패 항목 id와 로그 위치를 담아요 · verify: `cargo test --test check_affected_binary_tests merged_registry_fail_line`
- AC-4 (REQ-5): 등록부가 명령 표와 `card_land_boundary` 키 고정 항목을 갖고, `tests/repo_scans_table.rs`가 통과해요 · verify: `cargo test --test repo_scans_table`
- AC-5 (REQ-6): `--list`가 합친 트리 단계를 보이고 아무 파일도 쓰지 않아요 · verify: `cargo test --test check_affected_binary_tests merged_registry_list_writes_nothing`
- AC-6 (REQ-7): 남은 `<out>/merged/`만 지워지고 같은 폴더 밖의 파일은 그대로예요 · verify: `cargo test --test check_affected_binary_tests merged_registry_cleans_only_its_folder`

## Scope

- write: `src/check_affected.rs`
- write: `src/check_affected/merged.rs`
- write: `src/repo_scans.rs` (판정 함수 `needed_between` 공개)
- write: `tests/check_affected_binary_tests.rs`
- lease: `tools/repo_scans.json` (공유 파일, `card line-lease`)

## Plan

1. `repo_scans::needed_between`을 공개하고, 병합한 트리에서 돌릴 항목을 고르는 `merged.rs`를 써요(합침, 임시 분리 워크트리, 항목 실행, 정리).
2. `check affected --card`의 단계 뒤에 그 단계를 붙이고 summary에 `merged=` 단어를 더해요. `--list`는 계획만 보여요.
3. 두 head 픽스처(팁이 명령을 더하고, head가 표 테스트를 바꿔요)로 테스트를 써요.
4. `tools/repo_scans.json`에 명령 표와 `card_land_boundary` 키 고정 항목을 `card line-lease`로 더해요.
5. 뮤턴트: 합친 트리 실행을 지우면 AC-1이, 정리 범위를 넓히면 AC-6이 실패해야 해요.

## Interview

- none: 리더의 카드 본문(결정 330, NeXT-Flow 개선 2c)이 방향을 이미 담고 있어요. 열린 선택 하나: 합친 트리의 실패로 카드 체크를 막을지 알리기만 할지인데, 카드가 "READY에 알려요"라고 해서 알리기만 해요(랜딩 게이트가 막아요).

## Result

(구현 뒤 채워요.)
