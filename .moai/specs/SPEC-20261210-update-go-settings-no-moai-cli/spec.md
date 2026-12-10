---
id: SPEC-20261210-update-go-settings-no-moai-cli
title: "update의 go-settings가 .moai-cli/를 새로 만들지 않아요"
status: approved
revision: 1
created: 2026-12-10
branch: spec/update-go-settings-no-moai-cli-20261210
approval: {by: user, at: 2026-12-11, basis: "사용자 선택 2026-12-11 01:53 KST, 리더 채팅에서 직접 물음 '승인 (Recommended)'; 결정 로그 208행, USER-DECISION 노트 14384", digest: "sha256:6ec9fc35082a777cdc9f145514e6d4a5b6a1e12437994e0686440d89d5914399"}
---

# update의 go-settings가 .moai-cli/를 새로 만들지 않아요

## Intent

`/moai update`의 go-settings 단계가 검사 영수증을 `state_root::path(root, "receipts")`에 쓰는데, go 세대 판정 프로젝트에서 그 경로는 `.moai-cli/receipts`라서 원래 `.moai-cli/`가 없던 프로젝트에 폴더를 새로 만들어요(사용자 지시 규칙: 옛 `.moai-cli/`는 있는 곳에서 읽기만 하고 새로 만들지 않음). go-state가 영수증을 백업으로 옮긴 뒤 빈 폴더가 leftover 질문으로 남아 `all_unchanged=false`가 돼요(발견: 빌드 117 e2e, manifest 없음·깨짐 두 케이스). 영수증 자리를 고치고 빈 이전 폴더는 leftover에서 뺴요.

## Docs

- `/moai update`를 도는 사용자: v3 프로젝트에서 update가 끝나면 moai가 만든 빈 `.moai-cli/` 폴더를 묻는 질문이 사라져요. 원래 `.moai-cli/`가 있던 프로젝트의 내용은 그대로예요.
- 되돌리기: go-settings의 되돌리기 백업(before/settings.json, 비밀이 있을 수 있어 0600)은 흐름 전체에서 살아남고 go-state 되돌리기 뒤에도 되찾을 수 있어요.
- 개념: 이 변경은 update의 go-settings·go-state 단계와 project-update의 leftovers 조사가 쓰는 자리 규칙의 정리예요.

## Non-goals

- 빈 `.moai-cli/` 폴더의 자동 삭제: 이 카드는 질문만 없애요(폴더는 그대로, 손으로 `rmdir`은 위험 없음). 지우는 일은 별도 카드로.
- `src/project_update.rs`의 변경: `all_unchanged`와 `open`은 survey 모듈을 통해 흐르므로 이 파일은 그대로예요(겹치는 C-949도 회피).
- `src/settings_write.rs`의 변경: 그 가드(부모 상태 폴더가 실재할 때만 기록)는 이미 올바른 규범이에요.
- go 판정 프로젝트의 `dir()` 해석 변경(`state_root.rs` 무변경).

## Requirements

- REQ-1: IF a go-generation project has `.moai/` as a real directory but no `.moai-cli/`, THEN the go-settings replace-apply shall write its receipt under `<project>/.moai/receipts/`.
- REQ-2 (REQ-1): IF neither `.moai/` nor `.moai-cli/` exists as a real directory, THEN the go-settings replace-apply shall refuse with nothing written.
- REQ-8 (REQ-1): IF the go-settings replace-apply writes a receipt, THEN it shall create no `.moai-cli/` folder.
- REQ-3: IF `.moai-cli/` already exists as a real directory, THEN the go-settings replace-apply shall keep the receipt at `.moai-cli/receipts/` exactly as today.
- REQ-9 (REQ-3): IF `.moai-cli/` already exists, THEN the go-settings replace-apply shall not remove or modify any pre-existing `.moai-cli/` entry.
- REQ-4: IF the go-state wholesale move applies after a go-settings apply, THEN go-state shall carry the receipt folder into `<project>/.moai/receipts/` by one rename that never overwrites an existing target.
- REQ-10 (REQ-4): IF the go-state apply carried a receipt, THEN it shall record the carry as an undoable move row.
- REQ-11 (REQ-4): IF the go-state apply runs, THEN its plan shall list no receipt folder as a restore candidate.
- REQ-5 (REQ-4): IF go-state reverts, THEN it shall move the carried receipt back into the go backup folder, so the go-settings revert still finds it.
- REQ-6: IF the earlier folder `.moai-cli/` exists but holds no entries, THEN the project update's leftovers survey shall not list it as a leftover.
- REQ-7 (REQ-6): IF the earlier folder exists but cannot be read, THEN the survey shall keep listing it.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-6, REQ-8): manifest 없음·깨짐·정상 v3 프로젝트 모양이 update 단계를 끝내면 `.moai-cli/` 폴더가 없고(원래 없던 경우) leftovers가 `all_unchanged`를 false로 만들지 않아요 · verify: `cargo test --locked --offline --test go_settings_cli --test project_update_leftovers_cli`
- AC-2 (REQ-3, REQ-9): 원래 `.moai-cli/`가 있던 프로젝트에서 apply 전후 나무 비교로 삭제·수정 0, 추가는 새 영수증 폴더뿐이고(빌드 117이 남긴 옛 영수증 포함) 그 안에 남는 것은 없어요 · verify: `cargo test --locked --offline --test go_settings_cli`
- AC-3 (REQ-4, REQ-5, REQ-10, REQ-11): go-settings apply 뒤 go-state apply를 거치면 영수증이 `.moai/receipts/go-settings-<id>/`에 그대로 있고(`before/settings.json` 포함) `.moai-backup`에는 receipts가 없으며, `go-settings-revert`가 성공하고 go-state 되돌리기 뒤에도 go-settings revert가 영수증을 다시 찾아요 · verify: `cargo test --locked --offline --test go_settings_cli`
- AC-4 (REQ-7): 읽을 수 없는 이전 폴더는 여전히 leftover로 나와요 · verify: `cargo test --locked --offline --test project_update_leftovers_cli`

## Scope

- write: `src/go_settings_clean.rs`, `src/go_state.rs`, `src/project_update/leftovers.rs`, `tests/go_settings_cli.rs`, `tests/project_update_leftovers_cli.rs`, `tests/update_end_to_end_cli.rs`, `.moai/specs/SPEC-20261210-update-go-settings-no-moai-cli/spec.md`
- read-only: `src/project_update.rs`(무변경), `src/state_root.rs`(상수·리졸버만 사용), `src/settings_write.rs`(규범 선례)
- forbidden: 빈 `.moai-cli/` 자동 삭제, `state_root::dir()` 해석 변경, 테스트 skip·게이트 완화, `src/project_update.rs` 변경
- 조건부(스캔이 스스로 요구할 때만, 그때 리더에게 범위 문의): `tests/path_root_direct_sites.rs`, `tests/home_write_scan.rs`, `tests/fixtures/state_folder_literals/allow.tsv`(C-923·C-952가 점유 — 넓히지 않고 중단)

## Plan

1. RED 테스트를 기존 파일 두 곳에 만들어요: `tests/go_settings_cli.rs`(세 v3 모양에서 `.moai-cli/` 부재 단정, 영수증 이동·되돌리기 가능, 기존 `.moai-cli/` 나무 비교, 무상태 거절)와 `tests/project_update_leftovers_cli.rs`(빈 이전 폴더 미목록·비어 있지 않음·읽기 불가는 목록 유지).
2. `src/go_settings_clean.rs`: `receipts_dir`를 존재 가드로(부모가 실재하면 `state_root::path` 그대로, 아니면 `MOAI_DIR` 폴백), `new_receipt_dir`는 create_dir_all 전에 부모 실재를 요구하고 없으면 거절, symlink 검사를 실제 쓰는 부모로, `revert`의 검사도 같은 해석으로.
3. `src/go_state.rs`: `restore_excluded`에 receipts 접두 제외, 통째 이동 뒤 `<go_backup>/receipts` → `.moai/receipts` 구조 rename("carried" 행), 되돌리기가 carried 행을 엔트리보다 먼저 되감기(기존 "state" 행 모방 금지 — 그 되감기는 `.moai-cli/` 접두를 벗겨 다시 만듦).
4. `src/project_update/leftovers.rs`: survey의 Earlier 갈래에 빈 폴더 가드(read_dir에 항목 없으면 미목록, 읽기 실패는 목록 유지).
5. 스캔 테스트(path_root_direct_sites·home_write_scan)는 스캔이 스스로 요구할 때만 대면하고, 예상은 무변경이에요(새 `.moai-cli` 철자 없음, receipts_dir은 리졸버 유지).
6. `cargo fmt --all` → `moai check affected --card <base>..<head>` bare → READY.

## Risks

- carried 행이 revert_plan의 항목 유도("state entry outside the earlier root" 가드)에 걸릴 수 있어요 — 구현 전 go_state.rs의 revert 항목 유도 부분을 읽고, AC-3의 되돌리기 테스트가 고정해요.
- 통째 백업이 `.moai/receipts`를 `.moai-backup`으로 삼키는 순서(이동은 백업 뒤)를 놓치면 영수증이 사라져요 — AC-3가 `.moai-backup`에 receipts가 없음을 단정해요.
- 빈 폴더 가드가 plan_digest의 양쪽(조사·적용 모두 디스크에서 유도)을 어긋나게 할 수 있어요 — 양쪽이 같은 survey를 부르므로 한 가드로 일치하고, AC-1이 적용 명령의 STALE 없음을 확인해요.

## Interview

- Q1: 영수증을 왜 `.moai/`로 옮기되 존재 가드로 하나요? → A: go 판정에서 `state_root::dir()`은 `.moai-cli`를 답하지만(resolves_to_moai가 go에서 false) 그건 해석 이름일 뿐 폴더를 만들 권리가 아니에요; `.moai-cli/`가 실재하면 오늘과 같은 자리(기준 2), 없으면 v4 자리, 둘 다 없으면 거절이 최소 변경이에요.
- Q2: go-settings가 먼저 뛰는 순서는 바뀌나요? → A: 아니요 — go-settings가 go-state보다 먼저인 순서는 plan digest에 묶여 있고(수정 불가), 영수증은 항상 go-state 전에 존재하므로 구조가 성립해요.

## Decisions

- D-1: `receipts_dir`는 존재 가드 해석(부모 실재 → `state_root::path` 그대로, 아니면 `root/<MOAI_DIR>/receipts`), 둘 다 없으면 apply는 아무것도 쓰지 않고 거절해요 — 영수증만 있는 `.moai/`는 세대 분류를 unknown으로 만들어 신규 표시를 망치므로 새로 만들지 않아요.
- D-2: go-state는 통째 백업 뒤 `<go_backup>/receipts`를 `.moai/receipts`로 한 rename으로 구조하고("carried" 행), restore 후보에서 빼며, 되돌리기는 carried 행을 엔트리보다 먼저 되감아 go 백업으로 돌려놓아요.
- D-3: survey는 빈 이전 폴더를 목록에서 빼고 읽기 불가 폴더는 목록에 유지해요(증명 못한 빈칸은 숨기지 않음) — digest 양쪽이 같은 survey를 부르므로 한 가드로 일치해요.
- D-4: `src/project_update.rs`는 무변경이고 카드의 원래 쓰기 범위는 쓰지 않아요.

## Result

- 측정 기준: 11fa6e813e67 (제출 head와 체크 결과는 카드 노트가 가져요)
- 바뀐 경로:
  - `src/go_settings_clean.rs`: `receipts_dir`가 공개 함수가 되었고 존재 가드를 가져요. 이전 상태 폴더는 그 부모가 실재하는 폴더일 때만 쓰고, 아니면 새 상태 폴더를 써요. `new_receipt_dir`는 두 부모가 모두 없으면 아무것도 쓰지 않고 거절해요.
  - `src/go_state.rs`: `restore_excluded`가 `receipts`를 제외해요. `apply_moving_folder`는 `<go_backup>/receipts`를 `.moai/receipts`로 한 번의 rename으로 옮기고, 이동 행의 새 종류 "carried"로 기록해요(기존 대상 위에는 덮어쓰지 않아요). `read_receipt`·`revert_plan`·`revert`가 carried 행을 다루고, 되돌리기는 엔트리를 먼저 되감은 뒤 rust-aside rename을 되감아요.
  - `src/project_update/leftovers.rs`: `holds_an_entry` 보조 함수를 추가했어요. survey는 이전 상태 폴더에 항목이 있을 때만 목록에 올리고, 읽을 수 없는 폴더는 목록에 남겨요.
  - `tests/go_settings_cli.rs`: 고정 경로 보조 함수가 `go_settings_clean::receipts_dir`를 써요. 새 테스트 `the_three_v3_shapes_leave_no_earlier_folder_behind`, `the_receipt_is_carried_through_the_go_state_move_and_back`, `an_apply_on_an_existing_moai_cli_changes_nothing_already_there`를 추가했어요.
  - `src/go_settings_clean.rs`의 단위 테스트 `a_receipt_is_never_given_a_state_folder_to_live_in`: 상태 폴더가 없으면 `new_receipt_dir`가 거절하고 아무것도 만들지 않아요(REQ-2). 명령줄로는 상태 폴더가 없는 프로젝트가 "고칠 것 없음"으로 읽혀 이 거절에 닿지 않아서, 직접 호출로 고정해요.
  - `tests/project_update_leftovers_cli.rs`: `an_empty_earlier_folder_is_no_leftover`, `a_non_empty_earlier_folder_is_still_a_leftover`, `an_unreadable_earlier_folder_is_still_a_leftover`를 추가했어요.
  - `tests/update_end_to_end_cli.rs`: `may_stay_behind`가 `.moai/receipts`도 허용하고, `shape_g`·`shape_h`·`the_earlier_state_folder_is_stated_once_the_state_lives_in_moai`의 기대가 "빈 이전 폴더는 leftover가 아니고, 항목이 있는 폴더는 여전히 leftover"로 바뀌었어요. 이 파일은 구현 중에 Scope의 write 목록과 카드 범위에 더했어요(새 동작을 따르는 기대 3개와 되돌리기 허용 헬퍼만 갱신).
  - `src/project_update.rs`는 변경하지 않았어요(D-4).
- 검증(각각 heavy slot 안에서 `cargo test --locked --offline --test <name>`):
  - `go_settings_cli`: 36 passed, 0 failed (의도한 RED 둘이 GREEN이 됐어요)
  - `project_update_leftovers_cli`: 18 passed
  - `go_state_cli`: 84 passed
  - `update_end_to_end_cli`: 10 passed (위의 기대 3개 갱신 뒤)
  - `home_write_scan`: 37 passed
  - `path_root_direct_sites`: 20 passed
  - `cargo test --locked --offline --lib a_receipt_is_never_given_a_state_folder_to_live_in`: 1 passed
  - 가드 변이(가드 코드를 빼고 그 테스트만 실행, 모두 exit 101로 실패): 부모 폴더 부재 거절(`a_receipt_is_never_given_a_state_folder_to_live_in`), 읽을 수 없는 폴더를 목록에서 뺌(`an_unreadable_earlier_folder_is_still_a_leftover`), 항목이 있는 폴더를 목록에서 뺌(`a_non_empty_earlier_folder_is_still_a_leftover`), 영수증 자리가 기존 이전 폴더를 무시함(`an_apply_on_an_existing_moai_cli_changes_nothing_already_there`)
  - `cargo clippy --offline --locked --all-targets -- -D warnings`: exit 0
  - `cargo fmt --all --check`: 변경 없음(깨끗)
- AC-1: met — manifest 없음·깨짐·정상 v3 모양 모두 update 단계 뒤 `.moai-cli/`가 없고(원래 없던 경우) `all_unchanged`가 true예요. 근거는 `the_three_v3_shapes_leave_no_earlier_folder_behind`(`go_settings_cli` 36 passed)와 `an_empty_earlier_folder_is_no_leftover`(`project_update_leftovers_cli` 18 passed)예요.
- AC-2: met — 원래 `.moai-cli/`가 있던 프로젝트에서 apply 전후 나무 비교로 기존 항목의 삭제·수정이 0이에요. 근거는 `an_apply_on_an_existing_moai_cli_changes_nothing_already_there`(`go_settings_cli` 36 passed)예요.
- AC-3: met — go-settings apply 뒤 go-state apply를 거쳐도 영수증이 `.moai/receipts/`에 남고 `.moai-backup`에는 receipts가 없으며, `go-settings-revert`가 성공하고 go-state 되돌리기 뒤에도 영수증을 다시 찾아요. 근거는 `the_receipt_is_carried_through_the_go_state_move_and_back`(`go_settings_cli` 36 passed)와 `go_state_cli` 84 passed예요. 두 상태 폴더가 모두 없을 때의 거절(REQ-2)은 단위 테스트 `a_receipt_is_never_given_a_state_folder_to_live_in`이 고정해요(통합 테스트로 쓴 첫 판은 거절을 빼도 통과해 가드를 못 고정해서 지웠어요).
- AC-4: met — 읽을 수 없는 이전 폴더는 여전히 leftover로 나와요. 근거는 `an_unreadable_earlier_folder_is_still_a_leftover`(`project_update_leftovers_cli` 18 passed)예요. 항목이 있는 폴더가 계속 목록에 나오는 것은 `a_non_empty_earlier_folder_is_still_a_leftover`가 고정해요.
- READY 체크 결과(`moai check affected --card`)는 카드 노트에 둬요.
- 실행하지 않은 것(not_run): Windows와 Linux 실행은 CI에서만 해요. Docker는 쓰지 않아요.
- 남은 것: 빈 `.moai-cli/` 폴더의 자동 삭제는 Non-goals대로 하지 않았어요(질문만 사라져요).
