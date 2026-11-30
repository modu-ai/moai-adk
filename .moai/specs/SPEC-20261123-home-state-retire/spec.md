---
id: SPEC-20261123-home-state-retire
title: "The earlier HOME state folder <home>/.moai-cli is archived whole under <home>/.moai/archive by one confirmed step, and every command then resolves <home>/.moai and never reads the earlier folder"
status: approved
revision: 10
created: 2026-11-23
approval:
  by: user
  at: 2026-11-29
  basis: "리더 노트 11465(사용자 선택, 2026-11-29~30, 리더 세션의 질문 도구): 개정 10 초안(커밋 f2253b2e91, 부모 b59688b09b)을 승인할지 묻는 질문에 사용자가 직접 '승인 (추천)'을 골랐고, 설명은 '이 글 그대로 승인해요. eli가 승인 블록을 옮겨 적고, 뒤집은 테스트를 커밋한 뒤 조각 2a READY를 내요'예요. 질문에 적은 것은 AC-20 을 빼는 것, 수정 범위에 tests/update_conflict_baseline_cli.rs 를 더해 테스트 둘을 뒤집는 것(옛 백업은 recovery 로 되살릴 수 없고 파일은 남음), 이미 고친 문서 두 곳을 범위에 적는 것이에요. 같은 노트에 리더가 Scope 를 부모와의 diff 로 읽어 사용자에게 보인 세 가지와 같았다고 적었어요. 노트가 적은 사용자의 행동은 그 선택이고, 개정 10 글 전체를 사용자가 읽었다는 기록은 없어요. 선택은 리더가 옮긴 글이고 이 레인이 직접 보지는 않았어요. digest 는 SPEC-READY 노트 11455 의 커밋 f2253b2e91 에서 moai spec show 로 읽은 approval_digest 이고, Interview Q9 를 더한 뒤에 다시 읽어도 같았어요."
  digest: "sha256:0a6ad3679a662639eed00d99200ab89fc5ea915893ef8a17d01764172a196823"
---

# 옛 HOME 상태 폴더 `<home>/.moai-cli` 는 읽지 않고, 확인 한 번으로 `<home>/.moai/archive/` 아래에 통째로 치워요

## Intent

### 개정 10(2026-11-29) — AC-20 은 C-613 에 두고, 조각 2a 가 고친 파일 셋을 Scope 에 넣어요

개정 9 의 승인 블록은 커밋 `926d5291d5` 에 있어요. 이 개정이 바꾸는 것은 셋이에요.

1. AC-20(옛 정리 보관을 `cleanup-revert` 가 거절)을 이 SPEC 에서 빼요. 리더 결정(C-613 노트 11357)에 따라 그 코드와 검증은 C-613 이 해요. C-613 SPEC-20261127-home-write-check 개정 4 의 REQ-26·AC-24·D-25 가 같은 동작과 같은 이름의 테스트를 갖고 있고, 그 브랜치의 커밋 `30f8c6941f` 에 코드가 있어요(2026-11-29 읽음, 랜딩 전). AC-20 의 Scope 줄(`src/update_cleanup.rs`)과 Plan 2b 항목도 빼요. AC 번호 20 은 다시 쓰지 않아요. 사용자 선택(노트 11326, Q7, D-19)은 그대로이고 C-613 의 AC-24 로 확인해요. REQ-18 의 글은 그대로라서 이 길도 REQ-18 에 속해요.
2. Scope 에 `tests/update_conflict_baseline_cli.rs`(ac13 테스트 둘을 "제시하지 않음"으로 뒤집기)를 더해요. SPEC-20261125-update-conflict-baseline REQ-21/AC-13은 노트 10937 ②·D-16에 의해 대체됨(리더 결정 노트 11430, D-21). 그 SPEC 의 글은 고치지 않아요.
3. Scope 에 조각 2a 가 고친 문서 둘(`docs/rust-product-path.md`, `docs/design-review/appendix/operations/worktree_move_plan.md`)을 더해요. 두 문서는 지운 `old_root` 분류를 말하던 곳이고, 지금까지는 `card scope` 로만 더해져 있었어요.

새로 생긴 것은 D-21, D-22 이고, 나머지 요구와 기준의 글은 개정 9 그대로예요. 이 초안은 draft 이고 승인 블록이 없어요: 사용자의 답을 적은 리더 노트가 온 뒤에만 넣어요.

### 개정 9(2026-11-29) — 병합에 필요한 삭제 둘을 Scope 에 넣어요

개정 8 의 승인 블록은 커밋 `ea93327aca` 에 있어요(근거: 원장 노트 11326, 11329). 먼저 랜딩하는 C-613 이 `home_retire::is_session_registry` 와 그 테스트 하나를 넣는데, 둘 다 이 SPEC 이 지우는 `home-install`(REQ-24)에만 걸려 있어요. C-613 의 head `768320bc76` 을 읽으면(2026-11-29) 그 함수를 부르는 곳은 `src/home_install.rs` 의 `go_items_pending` 하나이고, 테스트 `the_install_waits_for_go_items_but_not_for_the_session_registry` 는 `home-install-plan` 을 불러요(원장 노트 11323, 11336). 사용자가 직접 골랐어요(원장 노트 11338). C-613 의 선택(원장 노트 11307, 설치 게이트가 세션 레지스트리를 기다리지 않음)은 뒤집히는 것이 아니라 대상 명령이 없어져요. 바뀐 글은 Scope 이고 새로 생긴 것은 Q8, D-20 이에요. 요구와 기준의 글은 개정 8 그대로예요. 이 초안은 draft 이고 승인 블록이 없어요: 리더가 digest 와 개정 8 대비 diff 를 확인한 뒤에 승인 블록을 넣어요.

### 개정 8(2026-11-29) — 두 가지 선택을 글에 옮겨요

개정 7 은 사용자가 승인했어요(원장 노트 10937, 10939, 승인 블록은 커밋 `4768583852`). 조각 1 의 리뷰(노트 11308)와 C-613 의 리뷰(노트 11323)가 두 가지를 찾았고, 사용자가 직접 골랐어요(원장 노트 11326). 바뀐 글은 REQ-18, AC-13, Scope, Plan, Risks 이고 새로 생긴 것은 AC-20, D-18, D-19, Q7 이에요. 나머지 요구와 기준의 글은 개정 7 그대로예요. 이 초안은 draft 이고 승인 블록이 없어요: 리더가 개정 7 대비 diff 를 읽어 확인한 뒤에 승인 블록을 넣어요.

1. 옛 폴더 아래에 있는 git 등록 워크트리: 지금 동작을 남기고 REQ-18 과 AC-13 에 예외를 넣어요. git 의 워크트리 목록으로 일하는 명령은 어디에 있는 워크트리든 목록에 올리고 git 으로 읽고 옮겨요. 옛 폴더의 그 밖의 것은 나열하지도 열지도 않아요(D-18).
2. 앞선 빌드가 `<home>/.moai-cli/cleanup` 에 만든 정리 보관: 해석기를 고정한 뒤에는 `cleanup-revert` 가 찾지 않고 거절해요(D-19, AC-20). `src/update_cleanup.rs` 를 쓰기 목록에 더해요.

조각 2 는 2a 와 2b 로 나눠 제출해요(Plan).

### 개정 7(2026-11-28) — 개정 6 을 읽은 코드에 맞춰 바로잡아요

개정 6 은 사용자가 승인했어요(원장 노트 10910, 승인 블록은 커밋 `c9a734ed89`). 승인 뒤 연구가 읽은 코드와 어긋난 곳을 찾았고(원장 노트 10926), 사용자가 직접 골라 답했어요(원장 노트 10937, 2026-11-27~28). 이 개정이 바꾸는 것은 아래 여섯과 그에 따른 범위·기준·순서뿐이에요. 글이 바뀐 것은 REQ-18, AC-13, Scope, Plan, Risks 와 Decisions 의 D-7·D-14 이고, 새로 생긴 것은 REQ-24, REQ-25, AC-18, AC-19, D-15..D-17 이에요. 나머지 요구(REQ-1..REQ-11, REQ-14..REQ-17, REQ-19..REQ-23)와 기준(AC-1..AC-12, AC-14..AC-17)의 글은 개정 6 그대로예요. 이 초안은 draft 이고 승인 블록이 없어요: 리더가 개정 6 대비 diff 를 읽어 이 여섯뿐인지 확인한 뒤 승인 노트를 쓰고, 그 노트를 인용한 승인 블록을 그 뒤에 넣어요.

1. E, D-7 의 새 값: 쓰기 검사를 먼저 넣어요. Go 세대·mixed·interrupted·refuse 판정의 `~/.moai` 를 가진 HOME 에 쓰는 곳이 지금 둘(`backup_root`, `ledger::check_home_ready`)뿐이고 약 20곳은 검사 없이 써서, 리졸버를 `.moai` 로 고정하면 v3(Go) 사용자의 폴더에 새 파일을 섞어 쓰게 돼요. 공통 쓰기 검사는 별도 카드와 별도 SPEC 이고(그 SPEC 은 따로 승인받아요), 이 SPEC 의 리졸버 고정(REQ-16)과 픽스처 이동(REQ-22)은 그 카드가 통합 가지에 랜딩된 뒤에만 랜딩해요(순서 게이트, Plan). 개정 6 의 D-7 (a)는 이 답으로 바뀌어요.
2. B, 이동기를 지워요: `home-install-plan/apply/revert` 세 명령과 그 테스트, 도움말 항목을 지우고 `registration_blocked` 는 남겨요(REQ-24, AC-18). 이동기가 부르던 별칭 읽기 `committed_aliases` 는 빈 표를 답하게 해요(REQ-25, D-15; 이 한 가지는 선택지에 적히지 않은 딸린 결과예요).
3. A, REQ-18 에 보관 명령 예외: `home-archive-plan/apply/revert`(`src/home_state_retire.rs`)는 옛 폴더를 나열하고 `lstat` 하고 옮기는 것이 존재 이유라서 REQ-18 에서 빠져요.
4. C, 목록 밖의 직접 읽기 셋도 없애요: `key_vault.rs` 의 `.moai-cli/.env.glm`(`LEGACY_GLM_FILES`), `session.rs` 의 옛 키 파일 확인(`legacy_key_file`), `recovery.rs` 의 `<home>/.moai-cli/backups`(그 파일을 쥔 카드가 랜딩된 뒤).
5. D, `worktree_move.rs` 가 알아보는 옛 `worktrees` 루트 읽기도 없애요(`old_root()`, 분류 `"old_root"`).
6. G, AC-13 정정: `shim_check.rs:148-149` 는 `#[cfg(test)]` 안의 문자열 상수이고 프로덕션 읽기가 없어요. 소스의 옛 폴더 글자 수 표는 `allow.tsv` 가 아니라 `src/home_root.rs` 의 단위 테스트 `home_state_paths_are_resolved_per_home` 예요.

코드 변경이라 본문이 그대로인 것: F, `classify_home` 이 HOME 판정에서 `<home>/.moai-cli/project.yaml` 을 `lstat` 하는 것을 없애요(REQ-16 의 "옛 폴더에 파일 시스템 호출 없음" 안이에요).

### 개정 6(조각 2) — 조각 1 이 이미 한 것과 이 개정이 더하는 것

판 번호: 머리말은 `revision: 4` 였고 Result 와 커밋 `1d540cc8a4` 는 "개정 5" 라고 적어서, 이 초안은 변경 이력의 마지막 번호 다음인 6 으로 매겨요.

- 조각 1(랜딩 완료, head `1d540cc8a4`, NeXT `1e8114aba0`, 2026-11-23): 독립 명령 `home-archive-plan`·`home-archive-apply`·`home-archive-revert`(`src/home_state_retire.rs`, `src/ops/home_archive_*.rs`). 미리보기·확인 토큰·저널·되돌리기·`PATH` 안내가 있고 AC-1..AC-11 이 met 예요. 리졸버, 읽기 지점 제거, `moai update` 연결, 픽스처 이동은 하지 않았어요(Result 의 "Not in this slice").
- 조각 2(이 개정): 위에서 하지 않은 넷을 한 가지에서 해요. (1) HOME 리졸버가 `<home>/.moai` 만 답해요(REQ-16, REQ-17). (2) 옛 폴더를 읽는 곳을 없애요(REQ-18). (3) `moai update` 가 보관 단계를 보이고 확인 뒤에만 적용해요(REQ-19, REQ-20, REQ-21, REQ-23). (4) 옛 폴더를 HOME 상태로 짓는 픽스처가 `<home>/.moai` 로 옮겨 가요(REQ-22). 사용자 선택 "이번 릴리즈 전에 함"(원장 노트 10871, 2026-11-27)이 이 조각을 이번 릴리스 안에 두는 근거이고, 승인이 아니라 진행 결정이에요. 승인은 이 초안이 SPEC-READY 로 올라간 뒤에 따로 받아요.

### 기존 결정(조각 1 때부터)

사용자 결정 6504(2026-11-22)와 리더 답(2026-11-23, 카드 C-199 노트)이에요.

- moai 는 `<home>/.moai-cli` 를 다시는 읽지 않아요. 대체 읽기도, 이동하려는 읽기도 없어요. 볼트는 다시 입력해요(`moai key-set glm --prompt`).
- 옛 폴더는 파일을 열지 않고 이름 바꾸기 한 번으로 `<home>/.moai/archive/moai-cli-<UTC>/` 아래로 옮겨요(같은 파일 시스템, 권한·바이트·볼트 0700/0600 그대로). 미리보기가 모든 항목과 막힘을 보이고, 확인 토큰 뒤에만 적용하고, 되돌리기는 이름을 되돌려요. 아무것도 지우지 않아요. 보관 폴더를 지우는 일은 사용자가 따로 골라요.
- HOME 리졸버는 `<home>/.moai` 만 답해요(`<home>/.moai-cli` 가 있든 없든). 이 변경은 옛 폴더를 HOME 상태로 짓는 픽스처 테스트와 함께 가야 해서(리더 결정 2026-11-23, 노트 7377) 조각 1 에서는 빠졌고 조각 2(개정 6)가 해요. 기존 카드 기준의 "옮긴 뒤 옛 경로도 읽음" 은 6504 에 따라 폐기해요. 카드 기준 문구는 아직 낡은 채라서 카드에서 고쳐 써야 해요(Decisions D-14).

왜 이동·병합이 아닌가: 옛 폴더에는 설치 id 가 바이너리 경로 해시라서 폴더가 옮겨지면 영수증이 낯선 것이 되고(`install.rs`, `update.rs` 의 별칭 읽기), 백업 영수증이 절대 경로를 품고, 이름이 겹치는 항목(`backups`, `bin`, `projects`, `state`)은 Go 세대와 한 폴더를 나눠 써요. 이 모든 읽기를 되살리는 이동은 6504 가 일부러 없앤 읽기를 되살려요. 보관 이동은 파일을 읽지 않아서 이 문제들이 생기지 않아요.

### 읽은 것(2026-11-23, NeXT 끝 `4266b0586c`, 읽기만)

- 이미 있는 짝: `src/home_retire.rs`(Go 상태를 `<home>/.moai-go-retired/<UTC>/` 로 치움)와 `src/move_journal.rs`(이름 바꾸기 한 번씩, 쓰기 전 저널, 재개, 같은 항목만 되돌림, 같은 장치만, 링크는 따라가지 않음). 새 단계는 이 둘의 뼈대를 그대로 써요.
- 이동기 `home-install-plan/apply/revert`(`src/home_install*.rs`)는 옛 폴더를 일부러 읽어요(`home_install.rs:40-41, 712-713, 792`). 이 읽기를 지우는 일은 `update.rs`·`tests/update_moved_receipts.rs`(다른 카드가 쥠)와 얽혀서 이번 조각 밖이에요(Non-goals).
- HOME 리졸버(`src/home_root.rs`)는 조각 1 에서 "옛 폴더가 있고 표식이 없으면 옛 폴더" 규칙 그대로 두었어요(2026-11-23 읽음).

### 읽은 것(2026-11-27, NeXT 끝 `d80ed2e7b6`, 읽기만, 이 기계의 실제 HOME 은 읽지 않았어요)

카드 기준 2("After the move every command resolves ~/.moai; old paths are still read; PATH guidance printed, shell files untouched")를 세 절로 나누어 tip 에서 읽었어요.

| 기준 2 의 절 | 지금 tip | 근거 |
| --- | --- | --- |
| 옮긴 뒤 모든 명령이 `~/.moai` 로 풀려요 | 충족 안 됨 | `src/home_root.rs:21-50` 의 `dir`·`path` 는 옛 폴더가 있고 표식이 없으면 옛 폴더를, 표식 없는 Go 세대 HOME 과 mixed·interrupted·refuse 판정 HOME 도 옛 폴더 이름을 답해요(`src/state_root.rs:734-749` 의 `resolves_to_moai` 가 그 밖의 판정에 `false`). 이 규칙을 고정한 `tests/path_root_default.rs` 의 `home_with_only_its_earlier_folder_stays_on_it`, `home_with_both_folders_and_no_marker_stays_on_the_earlier_one`, `home_with_a_go_state_folder_and_no_earlier_folder_stays_on_the_earlier_name`, `home_link_as_the_earlier_folder_counts_as_present` 는 REQ-16 이 뒤집어야 해요. 옛 폴더가 없는 빈 HOME 과 표식 있는 HOME 은 이미 `.moai` 를 답해요(`home_empty_resolves_to_moai`, `home_with_a_marker_resolves_to_moai`). |
| 옛 경로도 읽어요 | 사용자 결정 6504 와 충돌해요: 카드 문구가 낡았고 이 절은 충족으로도 폐기로도 적지 않아요 | 6504 는 읽지 않는다고 해요. tip 에서 옛 폴더를 읽는 곳(`.moai-cli` 글자로 찾음): `src/home_install.rs` 의 `old_root`(줄 41, 713, 792; 이동기가 일부러 읽어요), `src/update_keys.rs:180`(두 폴더를 다 읽어요), `src/shim_check.rs:149`(스크립트의 기본 경로 `$HOME/.moai-cli/path/moai-cli`), `src/worktree_move.rs:207-210`(옛 `worktrees` 루트를 알아보고 그대로 둬요, 옮기지 않아요). 노트 6507 의 `key_vault.rs:817`(옛 `.env.glm`)은 tip 에서 그 폴더 이름의 글자를 더는 찾지 못했어요(읽은 것, RED 단계가 다시 세요). `src/hooks.rs:268` 은 거절 목록이라 남겨요(6507). |
| `PATH` 안내를 보이고 셸 파일은 건드리지 않아요 | `home-archive-plan` 에서만 충족 | `tests/home_state_retire_cli.rs` 의 `path_guidance_lists_the_entries_that_name_the_earlier_folder_and_touches_no_shell_file`(AC-3). `moai update` 길에는 아직 증거가 없어요(그 길이 아직 이 단계를 부르지 않아요: `src/update.rs` 에 `home_state_retire`·`home-archive` 가 없어요). |

그 밖에 읽은 것: `moai update` 는 보관 단계를 부르지 않고(위), 조각 1 의 걸림돌이던 C-381 은 done 이에요. 옛 폴더 글자를 쓰는 시험은 `tests/fixtures/state_folder_literals/allow.tsv` 에 185개 파일, 1,658번이에요(프로젝트 쪽 `.moai-cli` 와 일부러 옛 배치로 짓는 픽스처가 섞인 수라서 HOME 상태 픽스처만의 수는 아니에요; 가르는 일은 RED 단계가 해요). 노트 7377 은 리졸버만 바꿨을 때 `check affected` 에서 28개, 전체에서 약 200개가 빨개졌다고 적고, 노트 6507 은 HOME 픽스처 파일을 78개로 적어요(둘 다 11-22/23 의 값이고 다시 재지 않았어요).

## Interview

- Q1: 무엇이 필요한가요? → A: 카드의 둘째 조각(리더 지시, 2026-11-27): HOME 리졸버가 `~/.moai` 만 답하고, 옛 폴더를 읽는 곳을 없애고, `moai update` 가 옛 폴더 보관 단계를 미리보기와 확인으로 보이고, 옛 폴더를 HOME 상태로 짓는 픽스처가 `~/.moai` 로 옮겨 가요. 사용자는 이 조각을 이번 릴리즈 전에 하기로 골랐어요(원장 노트 10871).
- Q2: 개정 6 을 승인할까요? → A: 사용자가 직접 골랐어요(2026-11-27, 리더 세션의 질문 도구, 원장 노트 10910): "승인, 릴리즈 전에 함 (Recommended)". 질문에 적은 것은 ① 어떤 HOME 에서도 `~/.moai` 만 쓰고 `~/.moai-cli` 는 읽지도 만들지도 않음(결정 6504 그대로), ② `moai update` 가 옛 폴더가 있으면 보관 미리보기를 보이고 확인 뒤에만 옮김(지우지 않음, 새 빌드 설치 뒤에만), ③ 옛 볼트의 키는 옮기지 않고 `moai key-set glm --prompt` 안내, ④ 테스트 픽스처 파일 약 185개 이동이에요. 다른 선택지는 ①③만 이번에 하는 것, 전부 릴리즈 뒤로 미루는 것이었어요.
- Q3: D-7 과 D-8 을 어떻게 고를까요? → A: 사용자가 직접 골랐어요(같은 노트 10910): 둘 다 초안의 기본값 (a). D-7 은 `~/.moai` 를 쓰되 Go 세대·mixed·interrupted·refuse 판정 HOME 에 쓰는 것을 막는 기존 거절은 그대로 두고, D-8 은 보관하지 않은 옛 폴더를 알아보지도 않아요. 사용자는 문서와 릴리즈 노트로 보관 명령을 알게 돼요.
- Q4: D-9 와 D-10(`moai update` 에 보관 층을 이 조각에 넣고 새 빌드 설치 뒤에만 보관)은요? → A: Q2 의 ② 로 함께 승인됐어요(노트 10910). `src/update.rs`·`src/bin_names.rs`·`src/install.rs` 를 쥔 카드가 랜딩된 뒤에 그 층을 만들어요.
- Q5: 카드 기준 2 의 "old paths are still read" 절은 어떻게 읽나요? → A: 결정 6504 와 이 승인에 따라 "옛 폴더는 읽지 않는다(REQ-18)"로 읽어요(노트 10910, D-14 의 요청에 대한 리더의 답). 기준 2 는 "모든 명령이 `~/.moai` 로 풀리고, `~/.moai-cli` 는 읽지도 만들지도 않으며, `PATH` 안내를 보이고 셸 파일은 건드리지 않는다"예요.
- Q6: 승인 뒤 연구가 찾은 어긋남(원장 노트 10926)은 어떻게 할까요? → A: 사용자가 직접 골랐어요(2026-11-27~28, 리더 세션의 질문 도구, 원장 노트 10937). E(Go 세대·mixed·interrupted·refuse HOME 의 쓰기, 검사 없는 쓰기 약 20곳): "쓰기 검사를 먼저 넣음 (Recommended)" — 개정 6 의 D-7 (a)는 이 답으로 바뀌고, 리졸버 고정은 쓰기 검사 카드가 랜딩되기 전에 랜딩하지 않아요. B(이동기): "이동 명령을 지움 (Recommended)". A·C·D·G(REQ-18 에 보관 명령 제외, 목록 밖의 직접 읽기 셋, `worktree_move` 옛 루트, AC-13 정정): "정정 승인 (Recommended)". F(`classify_home` 의 옛 폴더 `lstat` 제거)는 본문이 그대로인 코드 변경이라 승인된 REQ-16 안이에요(리더 답).
- Q7: 옛 정리 보관과 옛 폴더 아래 git 워크트리(원장 노트 11325)는 어떻게 할까요? → A: 사용자가 직접 골랐어요(2026-11-29, 리더 세션의 질문 도구, 원장 노트 11326). 옛 정리 보관은 "못 찾는 대로 두기 (추천)", git 워크트리는 "지금 동작 유지, 글 고치기 (추천)"예요. 선택은 리더가 옮긴 글이고 이 레인이 직접 보지는 않았어요. Q5 의 "`~/.moai-cli` 는 읽지도 만들지도 않으며" 라는 읽기에도 이 워크트리 예외가 붙어요. 카드 기준 2 의 문구는 리더 몫이에요(D-14).
- Q8: 승인된 Scope 가 읽기 전용으로 적은 `src/home_retire.rs` 를 병합에서 고쳐야 하면(원장 노트 11336) 어떻게 허용할까요? → A: 사용자가 직접 골랐어요(2026-11-29, 리더 세션의 질문 도구, 원장 노트 11338): "SPEC 개정 9로 고치기 (추천)". 선택지의 설명은 "그 파일은 이 함수 삭제만, 테스트 파일은 그 테스트 삭제만" 쓸 수 있다고 적는 것이고, 글이 바뀌면 리더가 읽고 이 선택과 맞는지 확인해요(사용자에게 다시 묻지 않아요). 선택은 리더가 옮긴 글이고 이 레인이 직접 보지는 않았어요.
- Q9: 개정 10 초안(커밋 `f2253b2e91`)을 승인할까요? → A: 사용자가 직접 골랐어요(2026-11-29~30, 리더 세션의 질문 도구, 원장 노트 11465): "승인 (추천)", 설명은 "이 글 그대로 승인해요. eli가 승인 블록을 옮겨 적고, 뒤집은 테스트를 커밋한 뒤 조각 2a READY를 내요." 질문에 적은 것은 ① AC-20 을 이 SPEC 에서 빼요(C-613 승인 SPEC 이 같은 동작을 갖고 코드도 그쪽), ② 수정 범위에 `tests/update_conflict_baseline_cli.rs` 를 더해 recovery 가 옛 백업을 읽던 테스트 둘을 뒤집어요(노트 10937 의 선택에 따름; 예전 빌드가 `~/.moai-cli/backups` 에 만든 백업은 recovery 로 되살릴 수 없고 파일은 남아요), ③ 이미 고친 문서 두 곳을 범위에 적어요. 나머지 요구와 기준은 개정 9 그대로예요. 선택은 리더가 옮긴 글이고 이 레인이 직접 보지는 않았어요.

## Non-goals

- `src/update.rs` 의 별칭 읽기 호출(`earlier_ids_of`, `committed_aliases`)과 영수증 이름 짓기: `src/update.rs`·`src/bin_names.rs`·`src/install.rs` 는 C-604 가 쥐고 있어서 REQ-18 의 목록에 넣지 않고, 그 카드가 착지한 뒤의 일로 D-10 에 적어요.
- 보관 폴더를 지우는 일, 셸 파일(`.zshrc` 등) 수정, 설치 스크립트 수정, 볼트 내용 읽기·복사.
- 프로젝트 쪽 `.moai-cli`(리졸버 `state_root`, `clone_root`)는 그대로예요.
- 실제 HOME: 모든 테스트와 위험 경로 실행은 임시 HOME 이에요.

## Requirements

- REQ-1: The preview shall list each top-level entry of `<home>/.moai-cli` with its kind and mode read by `lstat` alone, opening no file and following no link · failure: none — a read changes nothing
- REQ-2: When `<home>/.moai-cli` is a real folder and nothing blocks, the preview shall plan one move of the whole folder to `<home>/.moai/archive/moai-cli-<stamp>/` and give a `plan_digest` and a `content_digest` · failure: none — a preview writes nothing
- REQ-3: IF `<home>/.moai-cli` is absent, THEN the preview shall report the action `none`
- REQ-4: IF `<home>/.moai-cli` is a link or not a folder, or `<home>/.moai` or `<home>/.moai/archive` exists and is not a folder, or the archive name is taken, or the two paths are on different file systems, THEN the preview shall report the action `blocked` with one named reason each · failure: refused — the apply writes nothing
- REQ-5: IF a process uses a path under `<home>/.moai-cli`, or the running binary lies inside it, or the process table cannot be read, THEN the preview shall report the action `blocked` · failure: refused — the apply writes nothing
- REQ-6: The preview shall list the `PATH` entries of the calling process that name `<home>/.moai-cli` and print the guidance to run `moai update` and use the folder it names, without reading or writing any shell file · failure: none — guidance text only
- REQ-7: When the apply is given a permission reference and the `content_digest` or `plan_digest` of a preview recomputed at that moment, it shall write the manifest whole under a temporary name (removing what stands there without following a link) and put it at the manifest name by one step, write the move journal, then rename `<home>/.moai-cli` to the archive name once, so no file outside `<home>/.moai/archive` is written and a crash leaves no empty manifest
- REQ-8: The apply shall leave no `<home>/.moai-cli`, an archive folder that holds the same entries with the same modes and bytes as before (the vault folder at 0700 and its files at 0600 included) and every Go-owned name of `<home>/.moai` as it was · failure: partial — the journal lets the revert or a rerun finish
- REQ-10: When the revert is given a permission reference, it shall rename the archive folder back only when it is still the recorded entry and `<home>/.moai-cli` is free, and delete nothing
- REQ-14 (REQ-7): IF the digest differs, the reference is missing, empty or a placeholder, or the action is not `retire`, THEN the apply shall write nothing
- REQ-15 (REQ-10): IF the reference is empty or a placeholder, the archive entry was replaced or `<home>/.moai-cli` exists again, THEN the revert shall leave the archive entry where it is
- REQ-11: The apply and the revert shall be safe to run again after a crash at any step, the one between the manifest and the journal included: a rerun with the same clock finishes the move, and a finished journal is left unchanged · failure: `needs_review` — a rename whose result cannot be proven is not repeated

조각 2 의 요구예요(개정 6, 초안). 번호 12 와 13 은 쓰지 않았어요(옛 개정에서 비었어요).

- REQ-16: The HOME resolvers `home_root::dir` and `home_root::path` shall answer `<home>/.moai` for every HOME — an empty one, one with only `<home>/.moai-cli`, one with both folders, one whose earlier folder is a link, one with a Go-generation `<home>/.moai`, one with a schema-1 and one with a schema-2 marker — making no file-system call on `<home>/.moai-cli`; what a writer does under a Go, mixed, interrupted or refused `<home>/.moai` is D-7 · failure: none — a resolver writes nothing
- REQ-17: IF `<home>/.moai-cli` is absent or archived, THEN a command that writes HOME state shall create no `<home>/.moai-cli` and no folder of that name · failure: none — a command that cannot write under `<home>/.moai` stops with its own refusal, never falling back to the earlier name
- REQ-18: Every command shall open, list or follow no path under `<home>/.moai-cli`, the key import of `src/update_keys.rs`, the legacy key file lookups of `src/key_vault.rs` and `src/session.rs`, the prior-install backup lookup of `src/recovery.rs` and the worktree plan of `src/worktree_move.rs` included, except the archive commands `home-archive-plan`, `home-archive-apply` and `home-archive-revert`, and except a linked worktree git has registered for the repository: wherever it lies, a command that works from git's worktree list may list it, read it through git and move it through git (`worktree-move-apply` with `git worktree move`), while nothing else under `<home>/.moai-cli` is listed or opened and `<home>/.moai-cli/worktrees` is no known root; the refusal list of `src/hooks.rs` keeps the folder name · failure: none — a removed read changes only what is no longer carried over (the vault is re-entered, REQ-21)
- REQ-19: WHEN `moai update` runs on a HOME whose `<home>/.moai-cli` is a real folder, it shall show the archive preview of REQ-2 with the `PATH` guidance of REQ-6 and the notice of REQ-21 · failure: none — a preview writes nothing
- REQ-20 (REQ-23): IF the archive preview is blocked, the token differs, the permission reference is missing, empty or a placeholder, or the install of the new build did not succeed, THEN `moai update` shall archive nothing and name the reason, leaving the update's own result as it would be without this step
- REQ-21: The preview of `moai update` and of `home-archive-plan` shall say that the keys held in the earlier vault are not carried over and name `moai key-set glm --prompt`, without opening the vault or any file of the earlier folder · failure: none — text only
- REQ-22: A test fixture that builds `<home>/.moai-cli` as the HOME's state shall build `<home>/.moai` through the resolver instead, in the same branch as REQ-16; a fixture that exists to prove the archive, a blocked case or the earlier layout stays, and its count in `tests/fixtures/state_folder_literals/allow.tsv` is not raised · failure: none — the scan table test and the whole Rust suite catch a missed fixture
- REQ-23: WHEN `moai update` is given the confirm token of its archive layer (a layer beside `--confirm-home`, `--confirm-cleanup` and `--confirm-switch`) and a permission reference, it shall archive the folder as REQ-7 says, after the new build is installed under `<home>/.moai/versions` · failure: REQ-20 — the refusals of REQ-14 and REQ-20 keep every file where it is
- REQ-24: The CLI shall offer no `home-install-plan`, `home-install-apply` or `home-install-revert` command, with their help entries, help golden lines and tests removed and the check `registration_blocked` kept · failure: the CLI's own refusal of an unknown command
- REQ-25: The alias reader `committed_aliases` of `src/home_install.rs` shall answer an empty table without opening a path under `<home>/.moai-cli`, so that its callers in `src/install.rs`, `src/update.rs` and `src/update/extra_skill.rs` keep their signature · failure: none — a receipt written under an earlier install id is no longer inherited (the archive keeps it)

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): in a temporary HOME with `<home>/.moai-cli` (vault, versions, path, receipts, a file and a link inside) and a Go `<home>/.moai`, the preview lists every top-level entry with kind and mode, plans one move, names the archive folder and writes nothing (a before and after snapshot of the HOME is equal); a HOME without the folder reports `none` · verify: `cargo nextest run --test home_state_retire_cli -E 'test(the_preview_)'`
- AC-2 (REQ-4, REQ-5): each blocked case — a link, a plain file, a link as `<home>/.moai`, a file as `archive`, a taken name, a held-open file (a child holding a file under the folder), a running binary inside the folder, an unreadable process table — reports `blocked` with its reason and the apply refuses with the HOME unchanged · verify: `cargo nextest run --test home_state_retire_cli -E 'test(blocked_)'`
- AC-3 (REQ-6): a `PATH` that names `<home>/.moai-cli/path` is listed in the preview with the guidance text, and a `.zshrc` in the temporary HOME is byte-identical afterward · verify: `cargo nextest run --test home_state_retire_cli -E 'test(path_guidance_)'`
- AC-4 (REQ-7, REQ-8, REQ-14): with a valid reference and token the apply leaves no `<home>/.moai-cli`; the archive folder holds a byte-identical tree with identical modes (vault 0700, its files 0600), a file under the Go `<home>/.moai` names is byte-identical, a stale or altered token and a missing reference write nothing · verify: `cargo nextest run --test home_state_retire_cli -E 'test(the_apply_)'`
- AC-5 (REQ-10, REQ-15): the revert restores the folder with the same tree hash and modes; it refuses (and `revert_partial`) when `<home>/.moai-cli` was recreated or the archive entry was replaced; a second revert changes nothing · verify: `cargo nextest run --test home_state_retire_cli -E 'test(the_revert_)'`
- AC-6 (REQ-11): a crash injected after the journal, after marking the move, after the rename and before the commit leaves a journal that a rerun finishes and that the revert undoes · verify: `cargo nextest run --test home_state_retire_cli -E 'test(a_crash_)'`
- AC-8 (REQ-1, REQ-2, REQ-7, REQ-10): the new files pass the repository scans and the help text of the three commands exists in both languages · verify: `cargo nextest run --test help_layout --test state_folder_literal_scan`
- AC-9 (REQ-7, REQ-8): the dangerous path runs once with a binary built from the head in a throwaway HOME (preview, apply, a held-open child, revert), table in the READY note · verify: `moai home-archive-plan --home <temp>` with the built binary
- AC-10 (REQ-1, REQ-2, REQ-4, REQ-5, REQ-11, REQ-15): a folder of 500 entries is planned and moved, a folder of 501 is `blocked` with `not_fully_listed` and the first 500 listed; a program that holds a file under the folder open (its working folder elsewhere) blocks with `in_use:file_open`; the revert with an empty or placeholder reference moves nothing; a crash between the manifest and the journal is finished by a rerun of the same clock, and a manifest that is not this step's keeps the clock `stamp_taken` · verify: `cargo nextest run --test home_state_retire_cli -E 'test(blocked_at_501) | test(blocked_while_a_program_holds) | test(blocked_when_a_manifest) | test(the_revert_refuses_an_empty) | test(a_crash_between)'`
- AC-11 (REQ-7, REQ-11): a link planted at the temporary manifest name after a crash is removed and never followed (the file it points at, outside HOME, keeps its bytes and mode); a crash after the temporary file is whole leaves no file at the manifest name, a leftover temporary name does not block the clock, and the rerun finishes with a manifest that parses · verify: `cargo nextest run --test home_state_retire_cli -E 'test(a_link_planted_at_the_temporary_manifest_name) | test(the_first_manifest_is_written_whole)'`

### 조각 2 의 기준(개정 6, 초안)

기준의 이름과 검증 명령은 RED 단계가 테스트를 쓰면서 확정해요. 아래 필터는 그 테스트가 달고 나올 이름이고, 이 초안 시점에는 아직 없는 테스트도 있어요(`not_run`).

- AC-12 (REQ-16, REQ-17): 임시 HOME 에서 `home_root::dir`·`path` 가 빈 HOME, 옛 폴더만 있는 HOME, 둘 다 있는 HOME, 옛 폴더가 링크인 HOME, Go 세대 `<home>/.moai` HOME, schema-1·schema-2 표식 HOME, 읽을 수 없는 옛 폴더 HOME 모두에서 `.moai` 를 답해요. Intent 표의 네 테스트가 `.moai` 를 단언하도록 뒤집혀요. 빈 임시 HOME 에서 `install-inspect` 와 `key-set` 은 `<home>/.moai-cli` 를 만들지 않아요 · verify: `cargo nextest run --locked --offline --test path_root_default -E 'test(home_)'`
- AC-13 (REQ-18, REQ-25): 옛 폴더에 볼트 항목·키 파일(`.env.glm` 포함)·백업·`worktrees`·`path`·`home-install` 저널을 지어 둔 임시 HOME 에서 `update_keys` 의 계획, `key_vault` 와 `session` 의 옛 키 파일 확인, `recovery` 의 옛 백업 확인(그 파일을 쥔 카드가 랜딩된 뒤), `worktree_move` 의 계획, `committed_aliases` 가 그 폴더의 어떤 항목도 읽지 않고 행·표에 올리지 않아요. 예외는 git 에 등록된 워크트리 하나예요(REQ-18): 그 폴더 아래에 있어도 `worktree_move` 의 계획은 다른 워크트리처럼 올리고 git 으로 읽어요(`location` 은 `other`, 옮길 후보이고 `old_root` 라는 분류는 없어요). 등록되지 않은 폴더와 파일은 올리지 않아요. 소스의 옛 폴더 글자 수 표는 `src/home_root.rs` 의 단위 테스트 `home_state_paths_are_resolved_per_home` 이고 그 행이 읽기를 지운 파일마다 줄어요(`tests/state_folder_literal_scan.rs` 는 `tests/` 만 세요). `shim_check.rs` 에는 프로덕션 읽기가 없어서 검증 대상이 아니고, 테스트 안 문자열 상수 두 줄의 글자만 고쳐요 · verify: `cargo nextest run --locked --offline --test home_earlier_folder_unread`, `cargo nextest run --locked --offline --lib -E 'test(home_state_paths_are_resolved_per_home)'`, `cargo nextest run --locked --offline --test state_folder_literal_scan` 와 `cargo nextest run --locked --offline --test worktree_move -E 'test(new_and_go_place_worktrees_are_kept_and_an_earlier_root_one_is_other)'`
- AC-14 (REQ-19, REQ-20, REQ-21, REQ-23): 임시 HOME 에 옛 폴더가 있을 때 `moai update` 가 보관 미리보기·`PATH` 안내·볼트 안내를 보이고, 확인 토큰과 참조가 맞을 때만 적용해요. 새 빌드 설치가 먼저 끝난 뒤에만 적용하고, 막힘·낡은 토큰·참조 없음·설치 실패에서는 아무것도 보관하지 않고 업데이트 결과가 그대로예요. 볼트 안내는 `moai key-set glm --prompt` 를 이름으로 대요 · verify: `cargo nextest run --locked --offline --test update_home_archive_cli`(새 테스트 파일)
- AC-15 (REQ-22): HOME 상태를 옛 폴더로 짓던 픽스처가 `<home>/.moai` 를 짓고, 옛 배치를 일부러 짓는 픽스처의 수는 `allow.tsv` 에서 늘지 않아요. 전체 Rust 테스트가 초록일 때만 READY 예요(리더 결정 노트 7377) · verify: `moai check affected <base>..<head>` 와 리더의 전체 `cargo nextest run --locked --offline`
- AC-16 (REQ-16..REQ-21): 위험한 길 — 머리에서 빌드한 바이너리로 던져 버릴 HOME 에서 `moai update`(미리보기, 파일을 연 자식 프로세스가 막는 경우, 적용, `home-archive-revert`, 두 번째 되돌리기), 표는 READY 노트에 · verify: 빌드한 바이너리를 `HOME=<temp>` 로 돌려 `moai update` 와 `moai home-archive-revert --home <temp>`(`moai update` 는 `--home` 옵션이 없고 HOME 을 환경에서 읽어요)
- AC-17 (REQ-16..REQ-22): 이웃 — 바뀐 파일이 저장소 스캔·도움말·소스 목록 시험을 통과해요 · verify: `cargo nextest run --locked --offline --test help_layout --test state_folder_literal_scan --test source_manifest_facts --test next_flow_skill_scan` 와 `moai spec check SPEC-20261123-home-state-retire`
- AC-18 (REQ-24): `moai home-install-plan`, `moai home-install-apply`, `moai home-install-revert` 는 모르는 명령으로 거절돼요. 도움말과 도움말 골든에 그 줄이 없고, `registration_blocked` 를 부르는 `ledger-register-plan/apply` 를 밟는 테스트(RED 단계가 `rg -l 'ledger-register-' tests` 로 찾아 이름을 확정해요)는 그대로 통과해요 · verify: 새 테스트 `cargo nextest run --locked --offline --test home_earlier_folder_unread -E 'test(the_mover_commands_are_gone)'`, `cargo nextest run --locked --offline --test help_layout` 와 RED 단계가 확정한 `ledger-register-` 테스트
- AC-19 (REQ-16, REQ-22): 순서 게이트 — 리졸버 고정(REQ-16)과 픽스처 이동(REQ-22)을 담은 head 는 공통 쓰기 검사 카드가 통합 가지에 랜딩된 뒤에만 랜딩해요. 읽기 제거(REQ-18)와 이동기 삭제(REQ-24, REQ-25)는 그 전에 따로 제출해도 돼요 · verify: `moai card show C-613` 의 상태가 `done` 이고 그 카드의 랜딩 head 가 통합 가지의 조상이에요(리더가 랜딩 전에 읽어요)

## Scope

- write: `.moai/specs/SPEC-20261123-home-state-retire/spec.md`
- write: `src/home_state_retire.rs`, `src/ops/home_archive_plan.rs`, `src/ops/home_archive_apply.rs`, `src/ops/home_archive_revert.rs`, `src/help.rs`, `src/lib.rs`
- write: `src/home_root.rs`, `src/state_root.rs`, `src/home_install.rs`, `src/update_keys.rs`, `src/shim_check.rs`, `src/worktree_move.rs`, `src/key_vault.rs`, `src/session.rs`
- write: `src/home_install_apply.rs`, `src/ops/home_install_plan.rs`, `src/ops/home_install_apply.rs`, `src/ops/home_install_revert.rs`
- write: `src/recovery.rs`
- write: `src/update.rs`
- write: `tests/update_conflict_baseline_cli.rs`
- write: `docs/rust-product-path.md`, `docs/design-review/appendix/operations/worktree_move_plan.md`
- write: `tests/home_state_retire_cli.rs`, `tests/path_root_default.rs`, `tests/update_home_archive_cli.rs`, `tests/state_folder_literal_scan.rs`, `tests/home_earlier_folder_unread.rs`
- write: `tests/home_install_plan_cli.rs`, `tests/home_install_apply_cli.rs`, `tests/home_install_go_retire.rs`, `tests/update_moved_receipts.rs`, `tests/process_scan_snapshot_cli.rs`, `tests/process_table_default.rs`, `tests/check_affected_card_areas.rs`, `tests/common/home.rs`, `tests/worktree_move.rs`, `tests/worktree_place_cli.rs`, `tests/key_vault_cli.rs`, `tests/home_env_readers.rs`
- write: `tests/cli_diagnose.rs`, `tests/codex_home_update_removed.rs`, `tests/commit_identity_guard_2878.rs`, `tests/e2e_host_fixture.rs`, `tests/edit_diagnostics_cli.rs`, `tests/gate_schedule_cli.rs`, `tests/go_settings_cli.rs`, `tests/install_no_dead_ends.rs`, `tests/key_import_cli.rs`, `tests/language_set_cli.rs`, `tests/language_setting.rs`, `tests/language_three_questions.rs`, `tests/launcher_advisor_setting.rs`, `tests/launcher_key_vault.rs`, `tests/launcher_permissions_setting.rs`, `tests/path_root_direct_sites.rs`, `tests/recovery_cli.rs`, `tests/revert_twice_cli.rs`, `tests/session_check_language_cli.rs`, `tests/statusline_home_state.rs`
- write: `tests/update_adopt_cli.rs`, `tests/update_cleanup_cli.rs`, `tests/update_cli.rs`, `tests/update_command_cli.rs`, `tests/update_git_hooks_cli.rs`, `tests/update_headver.rs`, `tests/update_home_layer_cli.rs`, `tests/update_hooks_cli.rs`, `tests/update_installed_by_name.rs`, `tests/update_keys_cli.rs`, `tests/update_known_good.rs`, `tests/update_known_good_replace.rs`, `tests/update_model_pick.rs`, `tests/update_model_step_reachable_tty.rs`, `tests/update_switch_cli.rs`, `tests/update_switch_layer.rs`, `tests/update_user_layer_cli.rs`, `tests/update_version_folders.rs`, `tests/card/release_suite.rs`
- write: `tests/bin_names_cli.rs`, `tests/install_cli.rs`, `tests/hook_dispatch_cli.rs`, `tests/update_backup_replace.rs`, `tests/update_end_to_end_cli.rs`
- write: `docs/design-review/appendix/operations/home_install_plan.md`, `docs/design-review/appendix/operations/home_install_apply.md`, `docs/design-review/appendix/operations/home_install_revert.md`, `tests/fixtures/help/all-60.txt`, `tests/fixtures/help/all-80.txt`, `tests/fixtures/help/all-dumb.txt`
- write: `docs/design-review/appendix/operations/home_archive_plan.md`, `docs/design-review/appendix/operations/home_archive_apply.md`, `docs/design-review/appendix/operations/home_archive_revert.md`, `tests/fixtures/help/all.txt`, `tests/fixtures/state_folder_literals/allow.tsv`
- write: `src/home_retire.rs`, `tests/home_retire_cli.rs`
- read-only: `src/bin_names.rs`, `src/install.rs`, `src/hooks.rs`, `src/host_home.rs`, `src/move_journal.rs`, `src/home_state.rs`, `src/home_layout.rs`
- forbidden: the real HOME and anything under `<home>/.moai-cli`, shell profile files, the Go repository, a card number in a file name, SPEC id, branch or commit

쓰기 목록의 설명(목록 안에 두면 `card take` 가 항목을 경로로 읽지 못해 거절해요; 2026-11-27 의 거절 글):

- `src/lib.rs` 는 `pub mod` 한 줄이에요. `src/help.rs` 는 세 명령의 도움말(조각 1)과 `moai update` 의 새 층 한 줄이에요. `src/home_root.rs` 는 리졸버(REQ-16, REQ-17)와 표의 보관 모듈 행이에요. `src/state_root.rs` 는 `Unknown::OnlyRustNames` 도우미 삭제와 리졸버가 더는 부르지 않는 `resolves_to_moai` 의 HOME 쪽 호출 정리예요.
- `src/update.rs` 는 `moai update` 에 보관 층을 거는 곳이고 C-604 가 쥐고 있어요. 그 카드가 착지하기 전에는 쓰지 않아요(공유 파일이면 `card line-lease`, 아니면 C-604 착지 뒤에 이 카드의 범위로).
- 개정 7 이 더한 목록: HOME 상태 픽스처 46개 파일(REQ-22; 연구가 `allow.tsv` 의 185개 파일을 읽어 H 42개와 P 쪽 H 부분 4개로 가렸어요, 2026-11-27 읽음, 실행으로 재지 않았어요)과 이동기 삭제(REQ-24)에 딸려 고칠 파일(`tests/process_scan_snapshot_cli.rs`, `tests/process_table_default.rs`, `tests/check_affected_card_areas.rs`, `tests/common/home.rs`, `tests/home_env_readers.rs`, 도움말 골든 네 개와 이동기 도움말 문서 셋; `src/help.rs`·`src/lib.rs` 의 해당 줄은 공유 파일이라 `card line-lease` 로 고쳐요). 파일 이름은 2026-11-28 에 `rg` 로 읽어 모은 값이고, RED 단계가 빠진 것을 찾으면 이유를 적어 `card scope` 로 더해요.
- 다른 카드가 쥔 파일은 그 카드가 랜딩된 뒤에만 써요: `src/recovery.rs`·`tests/update_backup_replace.rs`(C-575), `src/update.rs`·`tests/bin_names_cli.rs`·`tests/install_cli.rs`(C-604), `tests/hook_dispatch_cli.rs`(C-557), `tests/update_end_to_end_cli.rs`(C-299), `tests/cli_diagnose.rs`·`tests/home_env_readers.rs`(C-409). 랜딩 순서는 리더가 맞춰요.
- `tests/install_script_test.py` 는 옛 리졸버 규칙을 파이썬으로 흉내 내요. 이 저장소는 파이썬을 쓰거나 고치지 않으므로 이 SPEC 의 쓰기 목록에 없고, 리졸버 고정 뒤 그 테스트가 어떻게 되는지는 READY 노트에 적어 리더가 정해요.
- `tests/update_conflict_baseline_cli.rs` 에는 ac13 테스트 둘(과 그 둘이 함께 쓰는 도우미)을 "recovery 가 옛 상태 폴더의 백업을 제시하지 않음"으로 뒤집는 것만 써요. SPEC-20261125-update-conflict-baseline REQ-21/AC-13은 노트 10937 ②·D-16에 의해 대체됨(D-21). 이 파일은 이 개정이 승인된 뒤에 커밋해요.
- `docs/rust-product-path.md` 와 `docs/design-review/appendix/operations/worktree_move_plan.md` 는 지운 옛 워크트리 루트 분류를 말하는 글만 고쳐요.
- `src/home_retire.rs` 에는 `is_session_registry` 함수(그 문서 주석 포함)를 지우는 것만 써요. `tests/home_retire_cli.rs` 에는 `the_install_waits_for_go_items_but_not_for_the_session_registry` 테스트(그 문서 주석 포함) 하나를 지우는 것만 써요. 두 파일의 다른 줄은 바꾸지 않아요. C-613 이 랜딩된 통합 브랜치 tip 을 병합할 때 해요(D-20).
- `tests/update_home_archive_cli.rs` 는 새 파일이에요. `tests/fixtures/help/all.txt` 는 `all-60.txt`·`all-80.txt`·`all-dumb.txt` 와 함께 도움말 골든이에요(공유 파일이면 `card line-lease`).

## Plan

1. RED: `tests/home_state_retire_cli.rs`, run on the tip so it fails for the missing command; the repair round adds the cases of AC-10 first (the crash window fails before the fix).
2. GREEN part 1: `src/home_state_retire.rs` (plan, apply, revert on `move_journal` with kind `state-retire`, token, in-use and running-binary checks) and the three op files. `<home>/.moai/archive` gets a row in the HOME name table if the table test asks for it.
3. (조각 1 은 여기까지 랜딩 완료.) 조각 2 의 순서(개정 7; 승인을 받은 뒤에만 시작해요. 개정 6 이 이미 덮는 일, 곧 REQ-18 목록 안의 읽기 제거와 `classify_home` 정리는 개정 6 승인으로 지금 시작해도 돼요):
   1. 이 개정을 커밋하고 카드에 SPEC-READY 로 알려요. 승인 기록은 사용자 선택을 인용한 리더 노트로만 와요.
   2. RED: `tests/path_root_default.rs` 의 뒤집을 테스트를 `.moai` 단언으로 바꾸고, `tests/home_earlier_folder_unread.rs`(`never_reads_the_earlier_folder_*`, `the_mover_commands_are_gone`)를 쓰고, 픽스처 목록을 확정해요. 팁에서 실패하는 것을 봐요(`moai tdd red`).
   3. 제출 조각 1 (쓰기 검사 카드를 기다리지 않아요): 읽기 제거(REQ-18: `update_keys`, `key_vault`, `session`, `worktree_move`, 그리고 `recovery` 는 C-575 랜딩 뒤), 이동기 삭제(REQ-24), `committed_aliases` 비우기(REQ-25), `classify_home` 의 옛 폴더 `lstat` 제거. 이 조각의 픽스처는 이동기·읽기 테스트의 삭제·수정뿐이에요.
   4. 제출 조각 2a (개정 8, 조각 1 랜딩 뒤, 쓰기 검사 카드를 기다리지 않아요): `recovery` 의 옛 백업 읽기 제거(REQ-18)와 그에 따라 뒤집는 ac13 테스트 둘(D-21, 개정 10 승인 뒤 커밋), unknown HOME 거절 문구에서 나오지 않는 `--confirm-home` 안내 고치기, `state_root.rs` 의 지운 이동기를 말하는 주석 고치기, `shim_check.rs` 테스트 문자열 두 줄(AC-13), 문서 두 곳.
   5. 제출 조각 2b (공통 쓰기 검사 카드가 통합 가지에 랜딩된 뒤에만, AC-19): 리졸버 고정(REQ-16, REQ-17)과 픽스처 이동(REQ-22)을 한 가지에서 해요. 옛 정리 보관의 후보 제거는 C-613 몫이고(D-22), 2b 의 head 에서 `src/update_cleanup.rs` 의 `load_receipt` 가 상태 폴더 후보를 읽지 않는지 확인해요. 전체 Rust 테스트가 초록일 때만 READY 예요(노트 7377). 리졸버 고정은 그 전에 브랜치에서 준비해 둘 수 있지만 제출하지 않아요. 다른 카드가 쥔 파일은 그 카드 랜딩 뒤에 NeXT 위에서 고쳐요.
   6. 제출 조각 3: `moai update` 의 보관 층(REQ-19..REQ-21, REQ-23). `src/update.rs` 를 쥔 카드가 착지한 뒤에 해요.
   7. 위험한 길(AC-16)과 가드 뮤턴트(새 가드 테스트마다 하나), 같은 head 의 `check affected` 영수증, 조각마다 READY.
4. Dangerous path: build the binary in the worktree and run preview, apply with a held-open child, revert in a throwaway HOME.

## Risks

- A HOME whose running `moai` lives under `<home>/.moai-cli/versions` loses its launcher when archived. The preview blocks while the running binary is inside the folder and warns when `<home>/.moai` holds no version folder.
- The first head of this branch changed the resolver and turned about 200 fixture tests red (28 in `check affected`); the leader split the work (note 7377), so this slice leaves the resolver alone and the resolver change waits for the fixture move.
- A held-open file under the folder is judged by the process table once at the preview and again at the apply; a program that opens a file between the check and the rename is a race the rename itself does not see. The journal's own in-use check narrows it; the apply is a user-confirmed step.
- `<home>/.moai/archive` is new to a Go `<home>/.moai`; the name is not a Go name in the HOME table, and the apply writes nothing else there.

조각 2 의 위험(개정 6, 읽어서 안 것과 아직 안 잰 것을 가려요):

- 리졸버를 뒤집은 HOME 에 보관하지 않은 옛 폴더가 남아 있으면 그 폴더의 버전·런처·볼트·영수증이 모든 명령에게 보이지 않아요(REQ-16). 그때 명령이 무엇을 하는지는 D-8 이에요. 이 위험은 `moai update` 가 보관을 하기 전에 새 빌드를 받은 사용자에게 생겨요(읽은 것, 재현하지 못했어요).
- 보관 단계는 새 빌드가 `<home>/.moai/versions` 아래 먼저 깔린 뒤에만 돌아야 해요. 안 그러면 실행 중인 런처가 보관 폴더 안으로 사라져요(D-4 가 막지만 순서는 설치 경로가 정해요: `src/install.rs`, `src/bin_names.rs`, `src/update.rs`). 이 파일들을 C-604(설치의 기준 바이너리 이름 `moai`, active)가 쥐고 있어요.
- 볼트의 키는 보관된 폴더에 남아서 어떤 명령도 못 읽어요. 사용자는 `moai key-set glm --prompt` 로 다시 넣어야 해요(6504 의 선택). 이 사실을 미리보기가 말하지 않으면 키가 사라진 것으로 보여요(REQ-21).
- Go 세대 `<home>/.moai`(표식 없음) HOME 과 판정이 mixed·interrupted·refuse 인 HOME 에서 리졸버가 `.moai` 를 답하면 Rust 가 Go 폴더 쪽을 쓰게 돼요. 기존 테스트가 "Go's ~/.moai is never written" 를 고정하고 `backup_root` 가 그 판정들을 거절해요. 두 가지가 함께 성립하지 않아서 D-7 에서 골랐어요. 개정 7 의 읽은 것: 그런 HOME 을 거절하는 쓰기는 `backup_root`(`src/home_root.rs:61-64`)와 `ledger::check_home_ready`(`src/ledger/open.rs:245-248`) 둘뿐이고 약 20곳은 검사 없이 써요(2026-11-27 읽음, 실행으로 재현하지 않았어요). 그래서 공통 쓰기 검사를 먼저 넣고 리졸버 고정은 그 뒤에 랜딩해요(D-7, AC-19).
- 이동기 삭제(REQ-24)는 세 명령과 그 테스트(단위 17개, 통합 약 87개를 읽은 값)와 도움말 골든을 지워서 변경이 크고, 공유 파일 `src/help.rs`·`src/lib.rs` 와 도움말 골든을 건드려요. 지우기 전에 `rg` 로 부르는 곳을 다시 세고, 지운 뒤 `help_layout` 과 `ledger-register-` 테스트로 이웃을 봐요(AC-18). `committed_aliases` 를 비우면(REQ-25) 이전 설치 id 로 남은 영수증을 새 id 의 빌드가 이어받지 못해 `install-inspect` 가 `self` 대신 `stale_receipt` 를 보일 수 있어요(코드를 읽고 추정한 것, 실행으로 재현하지 않았어요).
- `worktree_move.rs` 의 옛 루트를 지워서 `<home>/.moai-cli/worktrees/…` 의 등록 워크트리는 "keep" 이 아니라 `other`(옮길 후보)예요(`tests/worktree_move.rs` 가 단언해요). 개정 8 은 사용자 선택에 따라 이 동작을 남겨요(D-18).
- `src/home_state_retire.rs` 에는 워크트리 검사가 없어요(`git grep -i worktree` 0줄). 옮기지 않은 등록 워크트리가 옛 폴더에 있으면 조각 3 의 보관이 git 모르게 폴더 이름을 바꿔 그 워크트리의 연결이 끊길 수 있어요. D-18 은 보관 전에 밖으로 옮길 길을 남길 뿐 이것을 막지 않아요. 코드를 읽은 것이고 실행하지 않았어요.
- 해석기를 고정하면 앞선 빌드가 `<home>/.moai-cli/cleanup` 에 만든 정리 보관을 `cleanup-revert` 가 못 찾아요(D-19). 파일은 남고 그 보관의 `manifest.tsv` 를 보고 손으로 옮겨요. 이 동작과 검증은 C-613 의 REQ-26·AC-24 에 있어요(D-22). C-613 이 그 변경 없이 닫히면 이 SPEC 의 REQ-18 이 이 길에서 충족되지 않아요.
- `recovery` 는 옛 상태 폴더 아래 백업을 되돌리기에 올리지 않아요(D-21). 앞선 빌드가 `<home>/.moai-cli/backups` 에 만든 백업이 있는 사용자는 `recovery-plan` 에서 `backup_unavailable` 을 보고, `recovery` 로는 원래 폴더를 되살릴 수 없어요. 백업 폴더는 옮기지도 지우지도 않아서 그 안의 `MANIFEST.json` 을 보고 손으로 옮겨야 해요("제시하지 않음"과 백업 바이트가 그대로인 것은 조각 2a 의 커밋 전 테스트가 임시 HOME 에서 통과했고, 손으로 옮기는 길은 돌려 보지 않았어요).
- 픽스처 이동은 파일 185개 · 글자 1,658번에 닿아요(`allow.tsv` 읽음). 이 가운데 다른 카드가 쥔 파일이 있어요: C-299(`src/main.rs`, `tests/update_end_to_end_cli.rs`, `tests/project_update_*`), C-330(`tests/project_ci_*`), C-409(`src/home_state.rs`, `src/apply.rs`, `src/identity.rs`, `tests/home_env_readers.rs`), C-557(`src/hooks.rs`), C-575(`src/recovery.rs`, `tests/recovery_cli.rs`, `tests/update_backup_replace.rs`), C-604(`src/update.rs`, `src/bin_names.rs`, `src/install.rs`, `tests/install_cli.rs`). 지금 예약 범위를 읽은 값이고 시간이 지나면 달라져요. 6507 이 말한 "다른 레인이 그 파일을 쥐지 않는 창"이 필요해요. 창 없이 시작하면 한 파일을 두 카드가 써요.
- 전체 Rust 테스트가 초록이어야 착지할 수 있다는 규칙 때문에(노트 7377), 픽스처 이동이 하나라도 빠지면 이 조각은 READY 가 안 돼요. 첫 시도가 `check affected` 에서 28개, 전체에서 약 200개를 빨갛게 했어요.
- 이 기계의 실제 `~/.moai-cli` 와 `~/.moai` 는 읽지도 옮기지도 않아요(리더 노트 10871). 그래서 실제 HOME 에서의 동작은 모두 `not_run` 이고 임시 HOME 의 Rust 테스트와 위험한 길 실행만 증거예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Archive by one rename of the whole folder, not move-and-merge | User decision 6504 (never read `<home>/.moai-cli`) and leader answer 2026-11-23 | Replace the step with the mover by a new decision |
| D-2 | The step is its own command pair, not a `moai update` layer yet (superseded by D-9 in revision 6) | `src/update.rs` is held by another card; the hook-up is one line after it lands | Add the layer later |
| D-3 | The old criterion "old paths are still read" is dropped | User decision 6504 | none |
| D-4 | The move stops while a process uses the folder or the running binary is inside it | A launcher inside the archived folder would break the session that runs the step | none |
| D-5 | The manifest stays written before the journal; a manifest of this step, HOME and stamp with no journal is taken as the rerun's own and replaced by one rename | `move_journal::apply` publishes the journal and moves in one call, so the manifest cannot be written between the two; the audit found a rerun of the same clock refused after a stop in that window (repair of the audit of slice 1) | Make the window impossible by writing the manifest after the journal once `move_journal` offers a hook |
| D-6 | Every manifest, the first and the replacement, goes through one helper: remove what stands at `<manifest>.json.tmp` (`remove_file` takes a link away, never its target), write the whole file there with `create_new`, then publish by `hard_link` (first manifest, the name must be free) or `rename` (this step's own earlier manifest) | The delta audit found the replacement opening the temporary name with create and truncate, which follows a planted link (NB1), and the first manifest written in place, so a kill left an empty file in 3 of 10 runs (R-N1) | Write in place again (not advised: both findings return) |
| D-7 | Go 세대·mixed·interrupted·refuse 판정의 `<home>/.moai` 를 가진 HOME: 쓰기 검사를 먼저 넣어요. HOME 에 쓰는 곳들이 공통으로 거치는 검사 하나(별도 카드와 별도 SPEC, 그 SPEC 은 따로 승인받아요)가 그런 HOME 에서 쓰기 전에 멈추고 `moai update` 의 정리 단계(`--confirm-home`)를 안내해요. 리졸버 고정(REQ-16)과 픽스처 이동(REQ-22)은 그 카드가 통합 가지에 랜딩된 뒤에만 랜딩해요(AC-19). 개정 6 의 (a)는 이 값으로 바뀌었어요 | 사용자가 직접 골랐어요(원장 노트 10937, 2026-11-27~28, 선택지 "쓰기 검사를 먼저 넣음 (Recommended)"; 다른 선택지는 그대로 진행, 폴더 고정을 릴리즈 뒤로). 근거: 그런 HOME 을 거절하는 쓰기가 둘뿐이고 약 20곳은 검사 없이 써서, 고정하면 v3(Go) 사용자의 폴더에 새 파일을 섞어 쓰게 돼요(원장 노트 10926). 기존 테스트 `home_with_a_go_state_folder_and_no_earlier_folder_stays_on_the_earlier_name` 은 어느 쪽이든 바뀌어요 | 검사 카드를 기다리지 않고 고정하려면 새 결정이 필요해요(사용자) |
| D-8 | 승인 때 골라요 — 보관하지 않은 옛 폴더가 남은 HOME 에서 다른 명령이 하는 일: (a) 옛 폴더를 건드리지도 알아보지도 않고 `.moai` 만 써요 — 기본(6504 그대로). (b) `moai update` 의 미리보기에서만 `lstat` 한 번으로 존재를 알아보고 보관 층을 안내해요(파일을 열거나 나열하지 않아요) | 6504 는 읽기를 막고, 존재 확인은 읽기가 아니에요. 이미 `home-archive-plan` 이 같은 `lstat` 을 해요 | (b)→(a) 안내 한 곳을 지워요 |
| D-9 | `moai update` 에 보관 층을 거는 것을 이 조각에 넣어요(`--confirm-<층>` 토큰은 기존 층들과 같은 꼴). 넣지 않는 대안은 독립 명령 둘만 두는 것 | 사용자 선택 노트 10871 의 설명이 "옛 폴더를 가진 기존 사용자가 첫 릴리즈에서 한 폴더로 정리돼요" 라서 업데이트 길이 없으면 그 사용자는 명령을 따로 알아야 해요. 조각 1 의 걸림돌이던 `src/update.rs` 의 C-381 은 done 이에요 | D-2 로 돌아가 층을 빼요 |
| D-10 | 보관 층은 새 빌드의 설치(`<home>/.moai/versions`)가 끝난 뒤에만 돌아요. 이동기 `home-install-*` 의 옛 폴더 읽기는 6507 대로 없애고, 별칭 읽기(`earlier_ids_of`, `committed_aliases`)와 `src/update.rs` 의 호출은 C-604 가 착지한 뒤에 정리해요 | 설치 전에 보관하면 실행 중인 런처가 사라져요(D-4). `src/update.rs`·`src/bin_names.rs`·`src/install.rs` 는 C-604 가 쥐고 있어요 | 별칭 읽기를 이 조각에서 지우려면 C-604 착지를 기다려요 |
| D-11 | 볼트는 옮기지 않아요. 키는 `moai key-set glm --prompt` 로 다시 넣고 미리보기가 그렇게 말해요(REQ-21). 보관은 아무것도 지우지 않으니 보관 폴더가 곧 백업이고, 그것을 지우는 일은 사용자가 따로 골라요 | 사용자 결정 6504 (3) | 없음(6504) |
| D-12 | 픽스처 이동은 리졸버 변경과 같은 가지에서 하고 전체 Rust 테스트가 초록일 때만 READY 예요. 옛 배치를 일부러 짓는 픽스처(보관 시험, 막힘 시험, 옛 배치 시험)는 남기고 그 글자 수는 `allow.tsv` 에서 늘리지 않아요 | 노트 7377 (리졸버만 바꾼 첫 head 는 착지하지 못했어요) | 없음(규칙) |
| D-13 | 뒤집을 기존 시험 넷은 `tests/path_root_default.rs` 의 `home_with_only_its_earlier_folder_stays_on_it`, `home_with_both_folders_and_no_marker_stays_on_the_earlier_one`, `home_with_a_go_state_folder_and_no_earlier_folder_stays_on_the_earlier_name`, `home_link_as_the_earlier_folder_counts_as_present` 예요(이름은 RED 단계가 다시 센다) | Intent 의 표 | 없음 |
| D-14 | 카드 C-199 의 기준 2 문구("old paths are still read")는 사용자 결정 6504 와 어긋나서, 레인이 좁히거나 충족으로 적지 않고 리더가 카드에서 고쳐 써 주기를 요청해요. 고쳐 쓴 문구가 오기 전에는 이 SPEC 의 Result 가 기준 2 를 절별로 적어요(개정 7: 원장 노트 10910 이 "옛 폴더는 읽지 않는다(REQ-18)"로 읽으라고 답했어요) | 지난 규칙: 예외 줄이 기준을 좁히지 않아요(C-565 FAIL) | 없음 |
| D-15 | 이동기 `home-install-plan/apply/revert` 를 지워요. `registration_blocked` 는 남겨요. 이동기가 부르던 별칭 읽기 `committed_aliases` 는 시그니처를 그대로 두고 빈 표를 답해요(REQ-25); 그 호출부(`install.rs`, `update.rs`, `update/extra_skill.rs`)는 다른 카드가 쥔 파일이라 이 조각에서 건드리지 않아요. D-10 의 둘째 반쪽(별칭 읽기는 그 카드 랜딩 뒤에)은 이 값으로 바뀌어요 | 사용자가 직접 골랐어요(원장 노트 10937: "이동 명령을 지움 (Recommended)", 다른 선택지는 이번에는 그대로 둠). 이동기는 존재 이유가 옛 폴더 읽기라 읽기만 따로 뺄 수 없어요(연구, 2026-11-27 읽음). `committed_aliases` 를 비우는 것은 이동기 삭제에 딸린 결과이고 그 선택지에 적히지 않았어요: 리더가 개정 7 diff 를 볼 때 확인해요 | 이동기 코드는 git 에 남아 있어요; 되살리려면 새 결정이 필요해요 |
| D-16 | 목록 밖의 직접 읽기 셋(`key_vault.rs`, `session.rs`, `recovery.rs`)과 `worktree_move.rs` 의 옛 루트 읽기도 없애요. `recovery.rs` 는 그 파일을 쥔 카드가 랜딩된 뒤에 해요 | 사용자가 직접 골랐어요(원장 노트 10937, 질문의 ②, ③ 항목: "정정 승인 (Recommended)") | 없음(6504) |
| D-17 | REQ-18 은 보관 명령 `home-archive-plan/apply/revert` 를 뺀다. AC-13 은 `shim_check.rs` 를 검증 대상에서 빼고 표를 `home_state_paths_are_resolved_per_home` 로 바로잡는다 | 사용자가 직접 골랐어요(원장 노트 10937, 질문의 ①, ④ 항목) | 없음 |
| D-18 | git 에 등록된 워크트리는 `<home>/.moai-cli` 아래에 있어도 git 의 목록으로 일하는 명령이 올리고 읽고 옮길 수 있어요. 지금 동작이에요 | 사용자가 직접 골랐어요(원장 노트 11326: "지금 동작 유지, 글 고치기 (추천)"). 노트 11325·11326 에 적힌 예외 문장은 "계획에 올리고 읽는다"까지였고, 계획의 적용이 옮기는 것과 목록으로 일하는 다른 명령까지 적은 것은 "지금 동작"의 풀이예요: 리더가 diff 를 볼 때 확인해요 | 예외를 지우고 동작을 고치려면 새 결정 |
| D-19 | 해석기를 고정한 뒤 `cleanup-revert` 는 `<home>/.moai-cli/cleanup` 의 옛 보관을 찾지 않고 거절해요. 파일은 남고 `manifest.tsv` 를 보고 손으로 옮겨요 | 사용자가 직접 골랐어요(원장 노트 11326: "못 찾는 대로 두기 (추천)"). C-613 승인 SPEC 의 D-25·AC-24 가운데 옛 보관 되돌리기 절과 어긋나서 그 글은 C-613 에서 고쳐요 | REQ-18 에 `cleanup-revert` 예외를 넣는 새 결정 |
| D-20 | `src/home_retire.rs` 에는 `is_session_registry` 삭제만, `tests/home_retire_cli.rs` 에는 설치 게이트 테스트 하나의 삭제만 써요 | 사용자가 직접 골랐어요(원장 노트 11338: "SPEC 개정 9로 고치기 (추천)"). 함수를 부르는 곳과 테스트가 부르는 명령이 REQ-24 로 없어져요 | 그 레지스트리 판정을 다른 곳에서 쓰게 하는 새 결정 |
| D-21 | `recovery` 는 옛 상태 폴더 아래 백업을 읽지도 되돌리기에 올리지도 않아요. SPEC-20261125-update-conflict-baseline REQ-21/AC-13은 노트 10937 ②·D-16에 의해 대체됨. 그 SPEC 의 글은 고치지 않고, `tests/update_conflict_baseline_cli.rs` 의 ac13 테스트 둘을 "제시하지 않음"으로 뒤집어요. 옛 백업 폴더는 옮기지도 지우지도 않아요 | 동작은 사용자 선택이에요(원장 노트 10937 의 ②, "recovery 의 옛 백업"도 없앰; D-16). 그 선택이 REQ-21 의 테스트를 뒤집는다는 것은 조각 2a 구현에서 드러났고(원장 노트 11429), 리더가 범위와 이 줄을 이 개정에 넣으라고 답했어요(원장 노트 11430, 사용자 승인이 아니에요) | `recovery` 가 옛 폴더의 백업을 다시 읽게 하는 새 결정 |
| D-22 | 옛 정리 보관의 상태 폴더 후보를 지우는 코드와 그 기준(옛 AC-20)은 C-613 이 해요. 이 SPEC 은 AC-20 을 두지 않고 `src/update_cleanup.rs` 를 쓰지 않아요 | 리더 결정(C-613 노트 11357): 한 변경을 두 카드가 쓰지 않아요. C-613 승인 SPEC 개정 4 의 AC-24 가 같은 검증이에요. 사용자 선택(노트 11326)은 그대로예요 | C-613 이 그 변경 없이 닫히면 새 개정으로 기준을 되살려요 |

## Result

Revision 3 cut the resolver change back out of this slice; revision 4 repairs the audit of that head (AC-10, decision D-5); revision 5 repairs the delta audit of revision 4 (AC-11, REQ-7, decision D-6). Checked on the head that carries this text, in this worktree, `cargo nextest` with `-j 4` in a heavy slot; the full unfiltered suite is the pull request's CI run.

- AC-1: met — `home_state_retire_cli` `the_preview_*` pass (listing by lstat, one move, `none`, writes nothing).
- AC-2: met — `blocked_*` pass (link, plain file, link as `.moai`, file as `archive`, taken name, held-open child, running binary inside, unreadable process table).
- AC-3: met — `path_guidance_*` pass; `.zshrc` stays byte-identical.
- AC-4: met — `the_apply_*` pass (no earlier folder left, same tree and modes, Go names untouched, stale token and missing reference write nothing).
- AC-5: met — `the_revert_*` pass (same tree and modes, `revert_partial` on a replaced entry or a recreated folder, second revert changes nothing).
- AC-6: met — `a_crash_*` pass (the four injected fault points of the journal and the one between the manifest and the journal).
- AC-8: met — `help_layout` goldens and `state_folder_literal_scan` pass; the help text exists for the three commands.
- AC-9: met — one run of the binary built from the head in a throwaway HOME (preview, a held-open child that blocks, refusals, apply, revert, second revert, link and absent cases); the table is in the READY note. The repair round ran it again for the stop between the manifest and the journal (preview of the same clock stays `retire` with the same digest, the rerun finishes, the tree equals the first, revert with a placeholder or empty reference moves nothing, revert restores vault 0700 and key 0600).
- AC-10: met — `blocked_at_501`, `blocked_while_a_program_holds`, `blocked_when_a_manifest`, `the_revert_refuses_an_empty` and `a_crash_between` pass; seven guard mutants (revert reference check removed, limit `>=`, one more listed entry, file-open ignored, every manifest taken as ours, own manifest still taken, orphan manifest not replaced) each fail their test.

- AC-11: met — `a_link_planted_at_the_temporary_manifest_name_is_replaced_and_never_followed` and `the_first_manifest_is_written_whole_under_a_temporary_name_and_published_by_one_step` pass; both failed before the fix (the planted link's target outside HOME was overwritten; the new fault point did not exist); two guard mutants (the removal of the temporary name dropped, the manifest written in place) each fail their tests. In a throwaway HOME with the built binary, the auditor's two probes ran again: a link at the temporary name leaves the outside file unchanged and the apply finishes, and ten `kill -9` runs left a manifest of 1058 bytes every time (zero bytes in 3 of 10 before) with the same-clock rerun `applied` each time.

Not in this slice: the HOME resolver change, the `state_root` helper removal, the mover's read points, `committed_aliases`/`earlier_ids_of`, the fixture move and the `moai update` hook-up.

### 개정 6(조각 2) — 초안, 2026-11-27

이 개정은 초안이고 코드는 한 줄도 쓰지 않았어요. REQ-16..REQ-22 와 AC-12..AC-17 은 새 요구이고 아직 만족되지 않았어요(`not_run`). 읽은 것은 Intent 의 "읽은 것(2026-11-27…)" 에 있고, 그 표가 카드 기준 2 의 세 절을 따로 적어요: 첫 절 충족 안 됨, 둘째 절은 6504 와 충돌해서 카드 문구를 고쳐 써야 하고(D-14), 셋째 절은 `home-archive-plan` 에서만 충족. 아래는 읽기만 했고 돌려 보지 않은 것이에요: `moai update` 의 보관 층, 리졸버 변경 뒤의 전체 Rust 테스트, 픽스처 가름(HOME 상태와 옛 배치), 이 기계의 실제 HOME. 승인은 받지 않았고(사용자 선택 노트 10871 은 진행 결정이에요), D-7, D-8 의 기본값은 승인 때 사용자가 골라요. (개정 6 은 그 뒤 원장 노트 10910 으로 승인됐어요, 아래 개정 7 참고.)

### 개정 7(조각 2) — 초안, 2026-11-28

개정 6 의 승인(원장 노트 10910) 뒤 연구가 코드를 읽고 어긋난 곳을 찾았고(원장 노트 10926) 사용자가 골랐어요(원장 노트 10937). 이 개정은 그 답만 SPEC 에 옮긴 초안이에요: REQ-18 의 보관 명령 제외와 목록 확장, REQ-24(이동기 삭제), REQ-25(별칭 읽기), AC-13 정정, AC-18, AC-19(순서 게이트), D-7 의 새 값, D-15..D-17, Scope·Plan·Risks 갱신. 이 개정 시점에 코드는 한 줄도 쓰지 않았고 AC-12..AC-19 는 모두 `not_run` 이에요. 개정 6 승인 뒤 읽기만 한 것: 이 기계의 실제 HOME 은 읽지도 옮기지도 않았고, 리졸버 고정 뒤 어느 픽스처가 깨지는지는 돌려 보지 않았어요(연구의 분류는 소스를 읽은 값이에요). 이 개정은 승인 전이라 `status: draft` 이고 승인 블록이 없어요; 개정 6 의 승인 블록은 커밋 `c9a734ed89` 에 있어요. 승인 전에도 해도 되는 일(개정 6 이 이미 덮는 REQ-18 목록 안의 읽기 제거와 `classify_home` 정리)과 승인 뒤에만 하는 일(이동기 삭제, 목록 밖 읽기 제거)은 Plan 에 갈라 적었어요.

### 개정 8 — 초안, 2026-11-29

개정 8 은 글만 바꿔요(원장 노트 11326 의 두 선택). 코드는 바꾸지 않았어요. 개정 7 의 조각 1 은 head `a61bb07b94` 로 리뷰 PASS(원장 노트 11308, `--open 2`)이고 이 글을 쓸 때 통합 가지에 랜딩되기 전이에요. AC-13 은 `not_met` 이에요(`recovery` 의 옛 백업 확인과 `shim_check.rs` 테스트 문자열 두 줄이 남았어요). AC-20 은 `not_run` 이에요. 개정 8 은 승인 전이라 `status: draft` 이고 승인 블록이 없어요; 개정 7 의 승인 블록은 커밋 `4768583852` 에 있어요. (개정 8 은 그 뒤 승인됐어요, 아래 개정 9 참고.)

### 개정 9 — 초안, 2026-11-29

개정 9 는 Scope 글만 바꿔요(원장 노트 11338). 코드는 바꾸지 않았어요. 조각 1 의 head `a61bb07b94` 는 배치 랜딩에서 `check_failed` 로 빠졌고(원장 노트 11335), `old_root` 단언을 고치는 일(원장 노트 11331; `tests/worktree_place_oldest_cli.rs` 는 Scope 의 "빠진 것은 `card scope` 로 더해요" 안내대로 카드 범위에만 더했어요)과 이 개정의 삭제 둘은 C-613 이 랜딩된 tip 을 병합할 때 해요. 병합, 테스트, `check affected` 는 `not_run` 이에요. 개정 8 의 승인 블록은 커밋 `ea93327aca` 에 있어요.

### 개정 10 — 승인(원장 노트 11465)과 조각 2a, 2026-11-29

개정 10 은 AC-20 을 빼고 Scope, Plan, Risks, Decisions 를 고쳐요. 승인 블록은 커밋 `42f42b8d4b` 에서 넣었고, 개정 9 의 승인 블록은 커밋 `926d5291d5` 에 있어요.

조각 2a 의 커밋은 `9aea4edf5c`(unknown HOME 거절 문구), `c5671a72b2`(주석, `shim_check.rs` 테스트 문자열, 문서 두 곳), `e2a8e16be3`(recovery 가 옛 폴더의 백업을 읽지 않음), `b59688b09b`(주석), `f70d3b9248`(뒤집은 ac13 테스트), `b8b2117507`(알려진 백업 위치의 링크로도 옛 폴더를 따라가지 않음)이에요. 마지막 것은 승인 뒤 확인에서 찾은 틈이에요: 링크 거절이 manifest 를 읽는 길에만 있어서 `MANIFEST.json`·`RESTORED.json` 을 보는 길은 링크를 따라갔어요.

아래 확인은 코드 head `b8b2117507` 의 워크트리에서 heavy slot 안에서 했고 모두 종료 0 이에요: AC-13 의 verify 네 명령(12/12, 1/1, 16/16, 1/1), `update_conflict_baseline_cli` 19/19(`f70d3b9248` 와, 에이전트의 커밋 전 최종 바이트에서), `update_backup_replace`·`update_cli`·`migrate_cli`·`plan_input_limit_cli`·`update_unmanaged_failclosed` 69/69, `help_layout`·`home_install_go_retire` 18/18, `card` 의 원장 모듈 153/153. `check affected` 의 결과와 head 는 READY 노트에 적어요.

- AC-13: met — verify 네 명령이 `b8b2117507` 에서 종료 0(`home_earlier_folder_unread` 12/12, 소스의 옛 폴더 글자 수 표 단위 테스트 1/1, `state_folder_literal_scan` 16/16, `worktree_move` 의 지정 테스트 1/1).
- AC-18: met — `the_mover_commands_are_gone`, `help_layout` 와 `ledger-register-` 를 밟는 테스트(`home_install_go_retire`, `card` 의 원장 모듈)가 통과해요.
- AC-14: not_run — `moai update` 의 보관 층은 조각 3 이에요.
- AC-16: not_run — 보관 층이 있어야 돌릴 수 있어요(조각 3).

AC-12, AC-15, AC-17, AC-19 의 판정은 아래 조각 2b 에 있어요.

### 조각 2b — 리졸버 고정과 픽스처 이동, 2026-11-30

공통 쓰기 검사가 랜딩된 통합 브랜치 tip `bfb7d7e8b3` 를 합친 브랜치에서 REQ-16, REQ-17, REQ-22 를 했어요. `home_root::dir`·`path` 는 모든 HOME 에서 `<home>/.moai` 를 답하고 옛 폴더를 보지 않아요. 같이 고친 것은 넷이에요: statusline 은 판정이 `rust`·`rust-first` 이고 Go 표식이 없는 HOME 의 `state/` 만 읽어요(원장 노트 11734), `go-settings-apply` 가 쓰는 status line 명령 문자열은 전체가 같을 때만 프로젝트 Go 폴더 참조에서 빼요(원장 노트 11732), `.moai` 가 폴더가 아닌 파일이면 계획과 읽기 길은 상태가 없는 것으로 읽고 쓰기는 그대로 거절해요(원장 노트 11718), `moai update --confirm-switch` 는 토큰을 비교하기 전에 쓰기 검사를 불러요(원장 노트 11751). 아래 확인은 head `5107f0d415` 의 워크트리에서 했고, 최종 head 의 체크 결과는 READY 노트에 적어요.

- AC-12: met — verify 명령이 종료 0(`path_root_default` 의 `home_` 테스트 12/12). D-13 의 네 테스트는 이름과 단언이 `.moai` 로 뒤집혔어요.
- AC-15: not_run — 레인 몫은 통과했어요: `check affected --card` 가 전체 선택(targets 630)으로 `10433 tests run: 10433 passed, 68 skipped`, `result=PASS` 였고 `tests/fixtures/state_folder_literals/allow.tsv` 는 바뀌지 않았어요. verify 에 있는 리더의 전체 `cargo nextest run --locked --offline` 은 돌리지 않았어요.
- AC-17: not_run — verify 명령은 통과했어요(저장소 스캔·도움말·소스 목록 115/115, `moai spec check` errors 0). 조각 2 전체(REQ-16..REQ-22)의 기준이라 조각 3 뒤에 판정해요.
- AC-19: met — C-613 은 `done` 이고 랜딩 head `bfb7d7e8b3` 는 통합 브랜치 tip `a6cc2ea8cf` 의 조상이에요(`git merge-base --is-ancestor` 종료 0). 리더가 랜딩 전에 다시 읽어요.
