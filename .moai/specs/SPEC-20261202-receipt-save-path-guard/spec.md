---
id: SPEC-20261202-receipt-save-path-guard
title: "되돌리기가 영수증 저장 폴더를 다른 철자로 적은 경로도 거절"
status: approved
revision: 2
created: 2026-12-02
approval:
  by: user
  at: 2026-12-07
  basis: "리더 USER-DECISION 노트 13452(2026-12-07, 결정 로그 ㊿): 사용자가 리더 채팅의 질문에 '승인 (Recommended)'을 골랐어요. 리더가 head c1738bd912 에서 moai spec show 로 직접 읽은 approval_digest 를 노트가 이름으로 적었고 아래 digest 와 같아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었어요."
  digest: "sha256:6ad0f280aff0955d0366409e7652799f51548f40e2fafb4b64b53fadca98b63a"
---

# 되돌리기가 영수증 저장 폴더를 다른 철자로 적은 경로도 거절

## Intent

`apply-recover` 는 영수증에 적힌 파일을 되돌려요. 영수증 저장 폴더와 이전 세대의 상태 폴더 안은 거절해야 하는데, 거절은 경로의 글자 앞부분만 비교해요(`src/apply.rs` 의 `guard_recoverable_path`). 그래서 `./` 나 `//` 를 섞거나 대문자로 적으면 지나가서, 이미 저장한 영수증과 되돌리기용 원본이 지워지거나 덮어써질 수 있어요. 2026-12-02 에 이 Mac(APFS)에서 `.MOAI-CLI/Receipts` 와 `receiptſ`(긴 s)가 `.moai-cli/receipts` 와 같은 폴더(같은 inode)인 것을 `ls -di` 로 확인했어요.

revision 1 은 막는 폴더의 목록을 그대로 두었는데(D-3), 영수증 저장 폴더를 HOME 쪽으로 옮긴 프로젝트(저장 위치 전환, `layout.json` 이 있는 경우)는 그 HOME 쪽 폴더가 목록에 없어요. 프로젝트 자신이 HOME 이거나 HOME 이 프로젝트 안에 있으면 영수증이 HOME 쪽 저장 폴더의 파일을 가리킬 수 있고, 그 파일은 철자와 상관없이 되돌려져요(코드를 읽어 확인했고 실행하지 않았어요, 리더 노트 12132). revision 2 는 그 폴더를 목록에 더해요.

## Docs

되돌리기(`apply-recover`)는 영수증 저장 폴더와 이전 세대의 상태 폴더 안에 있는 파일은 되돌리지 않아요. 이제 `./`, `//`, 대문자, 디스크가 같은 이름으로 보는 다른 글자로 경로를 적어도 거절해요. 거절하면 그 영수증의 파일은 하나도 바뀌지 않아요. 예를 들어 영수증의 경로가 `./.moai//receipts/a.json` 이면 `receipt names a receipt store path; refused` 로 끝나요. 그 밖의 파일은 지금처럼 되돌려요. 영수증 저장 폴더를 HOME 쪽으로 옮긴 프로젝트에서는 그 HOME 쪽 저장 폴더 안의 경로도 같은 문구로 거절해요.

## Non-goals

- 막는 폴더의 목록은 HOME 쪽으로 옮긴 영수증 저장 폴더 하나만 더하고(revision 2, D-3) 그 밖에는 바꾸지 않아요.
- HOME 파일을 되돌리기 전에 묻는 일은 SPEC-20261202-apply-recover-home 의 범위예요.
- 앞쪽 적용 명령(`project-apply`, `agents-apply` 등)의 경로 검사는 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The recovery shall judge each published path after leaving out its `.` parts and its empty parts.
- REQ-2: The recovery shall refuse a published path that names a blocked folder or anything under it in any letter case.
- REQ-3: The recovery shall refuse a published path with an existing part that the disk reports as the same folder as a blocked folder.
- REQ-4: The recovery shall change no file of a receipt that holds one refused path.
- REQ-5: The recovery shall revert every other published path as it does today.
- REQ-6: The recovery shall refuse a published path that names the receipt store a switched layout keeps in HOME, or anything under it, in any spelling that REQ-1 to REQ-3 judge.

## Acceptance

- AC-1 (REQ-1, REQ-4): `.` 과 겹친 `/` 로 적은 영수증 저장 폴더와 이전 상태 폴더의 경로가 거절되고 파일이 그대로예요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_paths -E 'test(a_path_with_dot_or_empty_parts_into_a_blocked_folder_is_refused)'`
- AC-2 (REQ-2, REQ-4): 대문자를 섞어 적은 같은 경로가 거절되고 파일이 그대로예요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_paths -E 'test(a_path_in_another_letter_case_into_a_blocked_folder_is_refused)'`
- AC-3 (REQ-3, REQ-4): 디스크가 같은 이름으로 보는 다른 글자(긴 s)로 적은 경로가 거절돼요. 그런 디스크에서는 바꾸기 전에 실패하고, 어느 디스크에서 돌렸는지 Result 에 적어요. · verify: `cargo nextest run --offline --locked --test apply_recover_paths -E 'test(a_spelling_the_disk_folds_onto_a_blocked_folder_is_refused)'`
- AC-4 (REQ-5): 보통 파일, 이름이 비슷한 다른 폴더의 파일, 두 폴더가 함께 있는 프로젝트의 `project.yaml` 은 지금처럼 되돌려요. · verify: `cargo nextest run --offline --locked --test apply_recover_paths -E 'test(every_other_path_is_still_reverted)'`
- AC-5 (REQ-5): 기존 거절 규칙 테스트가 통과해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(recover_guard)'`
- AC-6 (REQ-6, REQ-4): 영수증 저장 폴더를 HOME 쪽으로 옮긴 프로젝트(프로젝트가 HOME 자신)에서 그 HOME 쪽 저장 폴더 안의 파일을 적은 경로가 거절되고(철자 세 가지: 그대로, 대문자, `.` 과 겹친 `/`) 파일이 그대로예요. 저장 위치를 옮기지 않은 같은 프로젝트에서는 같은 이름의 경로를 되돌려요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test apply_recover_paths -E 'test(a_path_into_the_switched_receipt_store_is_refused)'`

## Scope

- write: `src/apply.rs`
- write: `tests/apply_recover_paths.rs`
- write: `tests/areas.toml` (shared file, line lease)
- write: `docs/rust-product-path.md`
- write: `docs/guide/_inbox/SPEC-20261202-receipt-save-path-guard.md`
- write: `.moai/specs/SPEC-20261202-receipt-save-path-guard/spec.md`
- read-only: `src/state_root.rs`
- forbidden: `CLAUDE.md`

## Plan

1. 임시 프로젝트에 손으로 만든 영수증을 놓고 라이브러리의 되돌리기를 부르는 테스트를 먼저 써서 지금 코드에서 실패하는 것을 확인해요.
2. `guard_recoverable_path` 가 경로를 부분으로 나눠 `.` 과 빈 부분을 빼고, 막는 폴더와 부분 단위로 대소문자 없이 비교해요.
3. 이어서 경로에서 이미 있는 부분마다 디스크의 파일 식별값(Unix 는 장치 번호와 inode, 그 밖의 시스템은 정규화한 실제 경로)을 막는 폴더의 값과 비교해요. 값을 읽지 못하면 거절해요.
4. 사용 문서의 거절 문장과 안내 초안(inbox)을 고쳐요.
5. `src/apply.rs` 는 SPEC-20261202-apply-recover-home 작업도 고쳐요. 나중에 랜딩하는 쪽이 tip 을 머지해요.
6. (revision 2) 저장 위치를 옮긴 프로젝트(프로젝트가 HOME 자신)에서 HOME 쪽 저장 폴더 안의 파일을 적은 영수증으로 되돌리기를 부르는 테스트를 먼저 써서 지금 코드에서 실패하는 것을 확인해요.
7. (revision 2) `guard_recoverable_path` 가 저장 위치를 옮긴 프로젝트의 HOME 쪽 저장 폴더를 막는 폴더 목록에 더해서 같은 이름 비교와 디스크 식별값 비교를 그대로 써요. 저장 위치를 옮기지 않은 프로젝트의 판정은 바뀌지 않아요.

## Risks

- 대소문자를 구분하는 디스크에서는 이름이 대소문자만 다른 별도 폴더의 파일도 거절해요(D-1). 상태 폴더 이름을 그렇게 쓴 프로젝트가 있으면 그 파일은 손으로 되돌려야 해요.
- Windows 와 Linux 는 이 Mac 에서 확인할 수 없어요. 8.3 짧은 이름과 끝에 붙은 점·공백은 실제 경로 비교에 기대고, 폴더가 아직 없으면 잡지 못할 수 있어요.
- AC-3 의 테스트는 디스크가 그 글자를 같게 보지 않으면 아무것도 확인하지 못해요. Result 에 실제로 확인한 디스크를 적어요.
- 검사와 쓰기 사이에 다른 프로세스가 폴더를 바꾸는 경우는 지금처럼 막지 않아요.
- (revision 2) HOME 쪽 저장 폴더는 프로젝트 자신이 HOME 이거나 HOME 이 프로젝트 안에 있을 때만 영수증 경로가 닿아요. 프로젝트 밖의 폴더로 가는 경로는 `relative_ok` 와 링크 검사가 이미 거절하므로, 이 개정이 막는 경우는 그 둘뿐이에요. 저장 폴더가 아직 없으면 이름 비교로만 걸러요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 대소문자만 다른 철자는 모든 시스템에서 거절해요 (대안: 디스크가 같은 폴더라고 답할 때만) | 규칙이 하나라 시스템마다 달라지지 않고, 폴더가 아직 없어도 같게 판단해요. 사용자 확인이 필요해요 | REQ-2 를 빼고 REQ-3 만 남김 |
| D-2 | `.` 과 빈 부분이 있는 경로는 정리해서 판단해요 (대안: 그런 철자가 있으면 영수증 전체를 거절) | 막는 폴더가 아닌 파일은 지금처럼 되돌려요 | 정리 대신 거절 |
| D-3 | 막는 폴더의 목록은 HOME 쪽으로 옮긴 영수증 저장 폴더 하나만 더하고 그 밖에는 그대로예요 (revision 1: 목록은 그대로) | revision 1 의 범위는 같은 곳을 다른 철자로 적는 우회였어요. revision 2 는 리더 노트 12132 의 코드 읽기가 찾은 빠진 폴더를 더해요(사용자가 이 일을 배포에 넣기로 했어요, 결정 로그 ㊳, 리더 전달) | 목록에서 그 폴더를 뺌 |
| D-4 | 섞인 구조의 `project.yaml` 예외는 정리한 경로가 정확히 그 이름일 때만 적용해요 | 예외는 넓히지 않아요. 대문자 철자는 거절해요 | 해당 없음 |

## Interview

- Q1: 이 작업을 왜 열었나요? → A: HOME 파일 되돌리기 작업 중에 영수증 저장 경로 거절이 다른 철자로 지나가는 것이 측정됐고(원장 노트 12087), 리더가 별도 작업으로 배정했어요.
- Q2: D-1 은? → A: 원장 노트 12133(리더 기록)에 따르면 사용자가 어디서나 막기를 골랐고 개정 1 을 승인했어요. 레인은 그 선택을 직접 보지 않았어요.
- Q3: HOME 쪽으로 옮긴 영수증 저장 폴더도 막는 폴더에 더할까요(revision 2)? → A: 사용자가 승인을 골랐어요(리더 노트 13452, 결정 로그 ㊿). 그 전에 사용자가 이 일을 배포에 넣기로 했다고 리더가 전했어요(㊳). 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었어요.

## Result

revision 2(HOME 쪽 저장 폴더, REQ-6, AC-6)는 아직 구현 전이에요. 아래는 revision 1 의 결과예요.

되돌리기의 경로 검사(`src/apply.rs` 의 `guard_recoverable_path`)가 경로를 이름 부분으로 나눠 `.` 과 빈 부분을 빼고, 막는 폴더와 부분 단위로 대소문자 없이 비교한 다음, 이미 있는 부분마다 디스크가 말하는 폴더 식별값(Unix 는 장치 번호와 inode, 그 밖의 시스템은 정규화한 실제 경로)을 막는 폴더의 값과 비교해요. 링크인 부분은 그대로 두고 `target` 이 거절해요. 섞인 구조의 `project.yaml` 예외는 정리한 경로가 정확히 그 이름일 때만 적용돼요. 막는 폴더의 목록과 거절 문구는 그대로예요.

시험한 디스크: 이 Mac(Darwin 27.2.0, APFS)만이에요. 대소문자와 긴 s 철자가 같은 폴더로 읽히는 것은 이 디스크에서 `ls -di` 와 테스트로 봤어요. 대소문자를 구분하는 디스크, Linux, Windows 는 실행하지 않았어요(not_run).

- AC-1: met — 적힌 명령이 1개 통과(`target/c666/ac1.log`). 처음 RED(`0fde2edc67`)에서는 `./.moai-cli/receipts/kept.json` 이 `reverted` 로 끝나며 실패했어요.
- AC-2: met — 적힌 명령이 1개 통과. RED 에서 `.MOAI-CLI/receipts/kept.json` 이 되돌려지며 실패했어요.
- AC-3: met — 적힌 명령이 1개 통과. 이 디스크는 긴 s 를 같은 폴더로 읽어서 RED 에서 `receiptſ` 가 되돌려지며 실패했고, 실행 때 `not_run` 줄이 나오지 않았어요. 그런 디스크가 아니면 이 테스트는 아무것도 확인하지 못해요.
- AC-4: met — 적힌 명령이 1개 통과. 바꾸기 전에도 통과해요(지금 동작을 지키는 테스트예요).
- AC-5: met — 적힌 명령이 2개 통과(`recover_guard_blocks_go_and_receipt_paths`, `recover_guard_in_a_moai_state_project`).

### 위험한 경로를 직접 돌린 것

되돌리기가 만든 파일을 지우는 갈래는 영수증 저장 폴더 안의 영수증을 지울 수 있어서, 다섯 번째 테스트 `a_created_file_named_through_another_spelling_is_not_removed` 가 만든 파일의 삭제를 다른 철자로 시킨 영수증을 실제 `moai apply-recover` 로 돌려요. 임시 프로젝트와 임시 HOME 에서 돌고, 거절된 영수증은 영수증도 같이 만든 보통 파일도 지우지 않으며, 철자 없는 같은 영수증은 보통 파일을 지워요. 이 테스트는 검사를 끄면(아래 마지막 뮤턴트) 실패해요. 이 테스트는 SPEC 의 AC 밖에서 더했어요.

### 한계

- 읽지 못하는 부분(권한 없음 등)은 검사가 거절해요. `target` 도 같은 경우를 같은 영수증 처리 전에 거절하므로 이 갈래만 따로 시험하지 못했어요.
- 8.3 짧은 이름과 끝에 붙은 점·공백(Windows)은 디스크 비교에 기대고, 막는 폴더가 아직 없으면 이름 비교로만 걸러요. 시험하지 않았어요.
- 검사와 쓰기 사이에 다른 프로세스가 폴더를 바꾸는 경우는 지금처럼 막지 않아요.
- TDD 잠금은 새 RED 없이 한 번 다시 열었어요: clippy 가 케이스 표의 타입을 너무 복잡하다고 해서 타입 별칭만 도입했어요. 그 뒤 삭제 테스트를 더했어요.
- 범위 밖 발견: HOME 쪽으로 옮긴 영수증 저장 폴더는 막는 목록에 없어요(코드를 읽어 확인, 실행하지 않음). 후속 카드는 리더가 열었어요.

### 뮤턴트

- guard-mutant: a_path_with_dot_or_empty_parts_into_a_blocked_folder_is_refused | `.` 과 빈 부분을 빼는 필터를 없앰 | exit 100
- guard-mutant: a_path_in_another_letter_case_into_a_blocked_folder_is_refused | 부분 비교에서 대소문자 무시를 없앰 | exit 100
- guard-mutant: a_spelling_the_disk_folds_onto_a_blocked_folder_is_refused | 디스크 식별값 비교를 끔 | exit 100
- guard-mutant: a_path_in_another_letter_case_into_a_blocked_folder_is_refused | 섞인 구조의 `project.yaml` 예외를 대소문자 무시로 넓힘 | exit 100
- guard-mutant: a_created_file_named_through_another_spelling_is_not_removed | 막는 폴더 검사 전체를 끔 | exit 100

### 영수증과 문서

체크 결과와 `moai check affected --card` 영수증은 READY 노트에 있어요. 문서는 `docs/rust-product-path.md` 의 되돌리기 문장과 `docs/guide/_inbox/SPEC-20261202-receipt-save-path-guard.md` 예요. `tests/areas.toml` 은 새 테스트 파일이 기존 `apply` 영역 이름에 들어가서 바꾸지 않았어요(`test_area_layout` 통과).
