---
id: SPEC-20261201-home-receipt-write-check
title: "검사 없는 HOME 영수증 쓰기"
status: approved
revision: 1
created: 2026-12-01
parent: SPEC-20261127-home-write-check
approval:
  by: user
  at: 2026-12-01
  basis: "레저 노트 11851(리더 기록: 사용자가 리더 세션의 질문 도구에서 Q1·Q2·Q3 의 '(가) … (추천)'과, head 712fa74ebf 와 digest sha256:afdb306b…fd7b9 를 적은 승인 질문의 '이 digest로 승인 (추천)'을 골랐어요. 2026-12-01T02:18:40Z)을 근거로 이 레인이 옮겨 적었어요. 이 레인은 그 선택을 직접 보지 않았고, 사용자는 이 SPEC 의 글을 직접 보지 않았어요. 질문에 적힌 것은 D-1, D-2, D-3 의 선택과 D-4(stderr), D-5(전환값), D-7(관찰 기간 없음), 카드 기준 추가예요. D-6 과 요구사항·AC 의 글은 질문에 따로 적히지 않았고 승인한 digest 에 들어 있어요"
  digest: "sha256:afdb306b91c94d0cd5a8d5ee62d62c38f39414fded0dd7c15c2f098b342fd7b9"
---

# 검사 없는 HOME 영수증 쓰기

## Intent

거절해야 하는 HOME(`go`, `mixed`, `interrupted`, `refuse`)에 아직 영수증이 써질 수 있는 길이 세 곳 있어요. 앞의 두 곳은 HOME 쓰기 스캔의 알림 두 줄이고, 셋째는 리뷰에서 나왔어요. 셋 다 코드를 읽어 확인했고 실행으로 재현하지는 않았어요(base `63426a25de`).

1. `src/hook_entry.rs` `append_receipt`: 훅 진입점이 실패 영수증을 `<HOME>/.moai/projects/<id>/hook-entry.jsonl` 에 검사 없이 덧붙여요. 입력을 읽지 못함, 이벤트 이름 불일치, `session-context` 의 레저 실패일 때예요.
2. `src/install.rs` `record_receipt`: 설치 영수증 폴더를 만들고 파일을 써요. 검사가 없어요. `src/` 에는 부르는 곳이 없고 테스트만 불러요.
3. `src/hooks.rs` `append_receipt_line_in`: 거절 HOME 이면 영수증을 프로젝트 쪽에 써요. 작업 폴더가 그 HOME 이면 "프로젝트 쪽"이 HOME 의 상태 폴더라서 거절한 HOME 에 써요.

스캔의 전환(알림을 실패로 바꾸기)은 이 작업 뒤에 따로 해요.

## Docs

거절해야 하는 HOME 을 쓰는 사람에게 달라지는 것: 위 세 길이 HOME 에 아무것도 쓰지 않아요. 훅의 답과 종료 코드는 그대로이고, 진입점은 영수증을 건너뛴 이유를 stderr 한 줄에 적어요. 하나만 답이 달라져요. 작업 폴더가 바로 그 거절 HOME 이고 Stop 규칙을 enforce 로 켠 경우에는, 막은 기록을 남길 수 없어서 턴 끝을 막지 않아요. 예: Go HOME 폴더에서 훅이 돌면 `~/.moai/receipts` 에 새 줄이 생기지 않아요.

## Non-goals

- `home_write::check` 의 판정과 거절 글을 바꾸는 일.
- HOME 쓰기 스캔의 전환값 `NEW_RULES_ENFORCED` 를 켜는 일.
- 작업 폴더가 HOME 의 상태 폴더 아래에 있는 별도 프로젝트인 경우의 프로젝트 쪽 쓰기(D-2). 설정 적용 영수증 같은 다른 프로젝트 쪽 쓰기도 포함해요(D-6).
- `record_receipt` 를 부르는 설치 명령을 만드는 일.
- 훅 엔진(`src/hook_engine.rs`)의 판정을 바꾸는 일.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the hook entry has a failure receipt to append under HOME, the hook entry shall call `home_write::check` before it creates or opens the receipt log.
- REQ-2 (REQ-1): IF the check refuses the HOME, THEN the hook entry shall change nothing under the HOME.
- REQ-3: While the check refuses the HOME, the hook entry shall answer a `PreToolUse` name with the same deny object and exit code 0 as for a HOME that passes.
- REQ-4: While the check refuses the HOME, the hook entry shall name the refusal in its `no receipt` line on stderr.
- REQ-5: When `record_receipt` is asked to record an installation receipt, `record_receipt` shall call `home_write::check` before it creates a folder or a file under HOME.
- REQ-6 (REQ-5): IF the check refuses the HOME, THEN `record_receipt` shall return the refusal as its error and change nothing.
- REQ-7: While the working folder is the HOME that the check refuses, the same folder on disk with links followed, the hook receipt writer shall create no folder and write no receipt line.
- REQ-8: While the working folder is that refused HOME, the hook receipt writer shall return a fixed reason as its error.
- REQ-9: While the working folder is that refused HOME, an enforced turn-validation rule shall let the turn end, as it does for any block that cannot be recorded.
- REQ-10: While the check refuses the HOME and the working folder is another folder, the hook receipt writer shall write the line on the project side as before.
- REQ-11: The `home_write_scan` test shall report no observe line for `append_receipt` or `record_receipt`.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4): `go`, `mixed`, `interrupted`, `refuse` 임시 HOME 에 등록한 프로젝트에서 영수증 사유 셋(입력 읽기 실패, 이벤트 불일치, `session-context` 레저 실패)을 일으켜도 HOME 스냅숏이 그대로이고, stderr 한 줄에 `no receipt` 와 `Nothing was written.` 이 있어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test hook_entry_cli -E 'test(a_refused_home_gets_no_entry_receipt)'`
- AC-2 (REQ-3): 같은 상황에서 `PreToolUse` 두 이름의 거절 객체가 통과하는 HOME 에서와 같고, 모든 사유의 종료 코드가 0 이에요. · verify: `cargo nextest run --offline --locked --test hook_entry_cli -E 'test(a_refused_home_keeps_the_entry_answer)'`
- AC-3 (REQ-5, REQ-6): `go`, `mixed`, `interrupted`, 새 marker, 링크인 `.moai` HOME 에서 `record_receipt` 가 `Nothing was written.` 이 든 오류를 돌려주고 HOME 과 링크 대상이 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test install_cli -E 'test(a_refused_home_gets_no_installation_receipt)'`
- AC-4 (REQ-7, REQ-8): 작업 폴더가 거절 HOME(링크를 거친 길 포함)이면 고정된 사유의 오류가 오고 폴더와 줄이 생기지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(a_refused_home_as_the_working_folder_gets_no_log)'`
- AC-5 (REQ-7, REQ-9): SPEC 브랜치이고 Stop 규칙을 enforce 로 켠 거절 HOME 을 작업 폴더로 `tool-observe`, `turn-validation`, `hook-receipt` 를 실행하면 종료 0 이고, 턴 끝을 막지 않고, `hook-receipt` 는 `recorded: false` 이고, HOME 스냅숏이 그대로예요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(hooks_run_inside_a_refused_home_leave_it_unchanged)'`
- AC-6 (REQ-10): 거절 HOME 이어도 다른 프로젝트 폴더에서는 프로젝트 쪽에 줄이 써지고, 통과하는 HOME 을 작업 폴더로 해도 줄이 써져요. · verify: `cargo nextest run --offline --locked --lib -E 'test(a_project_beside_a_refused_home_still_logs)'`
- AC-7 (REQ-11): 스캔 실행이 통과하고 출력의 알림 줄 수가 0 이에요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(every_home_root_use_in_product_code_is_classified)' --success-output immediate`
- AC-8 (REQ-3, REQ-10): 바꾼 코드를 지나는 기존 테스트가 통과해요. · verify: `cargo nextest run --offline --locked --test hook_entry_cli --test hook_session_start_cli --test hook_write_boundary_cli --test hook_conformance_cli --test install_cli --test exe_link_cli --test update_moved_receipts --test cli_name_moai`

## Scope

- write: `.moai/specs/SPEC-20261201-home-receipt-write-check/spec.md`
- write: `src/hook_entry.rs`
- write: `src/install.rs`
- write: `src/hooks.rs`
- write: `tests/hook_entry_cli.rs`
- write: `tests/install_cli.rs`
- write: `tests/home_write_cli.rs`
- write: `tests/home_write_scan.rs`
- read-only: `src/home_write.rs`
- forbidden: `src/home_write.rs`
- forbidden: `src/hook_engine.rs`
- forbidden: `src/hook_guards.rs`
- forbidden: `tests/hooks_cli.rs`

## Plan

1. 훅 진입점: 실패하는 테스트(AC-1, AC-2)를 먼저 쓰고, `append_receipt` 에서 등록 확인 뒤, 영수증 파일을 열기 전에 `home_write::check` 를 불러요. 링크와 미등록의 기존 사유는 그대로 둬요.
2. 설치 영수증: 실패하는 테스트(AC-3)를 먼저 쓰고, `record_receipt` 에서 폴더를 만들기 전에 검사를 불러요.
3. 훅 영수증 쓰기: 실패하는 테스트(AC-4, AC-5)를 먼저 쓰고, 프로젝트 쪽 갈래에서 `create_dir` 앞에 작업 폴더가 거절 HOME 인지 보고 고정 사유로 끝내요. 함수의 설명 주석을 고쳐요. 대조 테스트(AC-6)는 앞뒤로 통과해요.
4. 스캔 호출 표에 두 줄을 더해요(`append_receipt` 는 `BestEffort`, `record_receipt` 는 `Entry` 와 `no_runtime`). `RESOLVER_CALLS` 와 `ROWS` 는 그대로예요.
5. 검증: AC 의 명령, 새 검사마다 뮤턴트 하나, `cargo fmt --all`, `moai check affected --card`. 임시 HOME 바이너리 실행이 위험 경로의 증거예요.

## Risks

- 거절 HOME 에서 Stop 답이 바뀌는 곳(REQ-9)은 켜 둔 게이트가 그 폴더에서만 느슨해지는 것이에요. 사용자가 D-3 을 골라야 해요.
- 작업 폴더가 거절 HOME 일 때 훅 엔진이 Stop 규칙까지 가는지는 안 돌렸어요. 고치기 전 실패 실행(AC-5)에서 확인하고, 다르면 SPEC 을 고쳐 다시 승인받아요.
- macOS 에서 대소문자만 다른 HOME 경로가 같은 폴더로 판정되는지 확인하지 않았어요. 구현 때 테스트해요.
- `home_write::check` 는 부를 때마다 HOME 폴더 목록을 읽어요(Go 백업 확인). 진입점의 영수증은 실패일 때만 써서 드물어요. 시간은 재지 않았어요.
- 같은 모양의 다른 프로젝트 쪽 쓰기를 전부 조사하지 않았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `record_receipt` 는 남기고 쓰기 전에 검사를 불러요 (대안: 부르는 곳이 없으니 `record_receipt` 와 `installations_dir` 를 지우기. 테스트 파일 넷과 문서, 스캔 표를 함께 고쳐요) | 이 레인의 제안이에요. `docs/rust-product-path.md` 는 설치기가 생기면 부를 함수로 적어요 | 함수와 테스트를 지우는 변경 |
| D-2 | 작업 폴더가 거절 HOME 자체일 때만 프로젝트 쪽 쓰기를 건너뛰어요 (대안: HOME 상태 폴더 아래 전부. 옛 `~/.moai/worktrees/*` 체크아웃의 기록과 enforce Stop 이 함께 멈춰요) | 이 레인의 제안이에요. 부모 SPEC 은 프로젝트 쪽 쓰기를 범위 밖으로 둬요 | 조건을 `under_state_folder` 로 넓힘 |
| D-3 | 그 폴더에서 enforce Stop 규칙은 막은 기록을 남길 수 없으니 턴 끝을 허용해요 (대안 가: 기록 없이 막기. 훅 엔진을 고쳐야 하고 MoAI 의 연속 차단 상한이 세지 못해요. 대안 나: 막은 줄은 계속 쓰기. 거절 HOME 이 바뀌어요) | 엔진의 기존 규칙("기록할 수 없는 차단은 허용")과 같아요. 게이트가 느슨해지는 곳이라 사용자가 골라야 해요 | 대안 가를 새 요구사항으로 |
| D-4 | 진입점의 stderr 줄에는 검사의 거절 글 전체를 적어요 (대안: 세대 이름만 든 짧은 고정 사유) | 부모 SPEC 의 거절 글을 그대로 써요. 훅에서는 "다시 실행" 안내가 어색할 수 있어요 | 짧은 사유로 교체 |
| D-5 | 스캔은 호출 표 두 줄만 더하고 전환값은 꺼 둬요 | 전환은 통합 tip 의 0줄 실행과 기록된 결정이 필요해요(SPEC-20261130-home-scan-shapes D-9) | 해당 없음 |
| D-6 | HOME 상태 폴더 아래 프로젝트의 설정 적용 영수증 같은 다른 프로젝트 쪽 쓰기는 이 SPEC 에 넣지 않아요 (대안: 함께 고치기. 파일이 늘어요) | 이 레인의 제안이에요 | 별도 SPEC |
| D-7 | 새 검사 호출은 관찰 기간 없이 바로 막아요 (대안: 처음에는 알리기만 하고 계속 쓰기) | 이미 막고 있는 부모 SPEC 의 검사를 빠진 두 곳과 한 갈래에 거는 것이에요. 알리기만 하면 거절 HOME 에 계속 써요 | 검사 호출을 지움 |

## Interview

2026-12-01(UTC)에 리더 세션의 질문 도구로 받은 답이에요(레저 노트 11851, 질문은 노트 11847).

- Q1: 제품에서 부르는 곳이 없는 설치 영수증 함수는 어떻게 하나요? → A: 남기고 검사 걸기(D-1).
- Q2: 거절 HOME 폴더 자체에서 enforce Stop 규칙의 막은 기록을 남길 수 없으면요? → A: 턴 끝 허용(D-3). 켜 둔 게이트가 그 폴더에서 느슨해질 수 있다는 설명을 질문에서 봤어요.
- Q3: 어디서 프로젝트 쪽 쓰기를 건너뛰나요? → A: 작업 폴더가 그 HOME 일 때만(D-2).
- Q4: 이 digest 로 승인하나요? → A: 승인. 질문에 stderr 의 거절 글 전체, 스캔 전환값 꺼 둠, 관찰 기간 없이 바로 막음, 카드 기준 추가가 적혀 있었어요.

## Result

2026-12-01(UTC)에 마지막 소스 커밋 `722b5bc9e6`(base `63426a25de`)에서 각 AC 의 verify 명령을 적힌 그대로 슬롯 안에서 돌렸어요(그 뒤 커밋은 이 문서만 바꿔요). 위험 경로는 임시 HOME 을 쓰는 Rust 테스트로만 돌렸어요.

- AC-1: met — `a_refused_home_gets_no_entry_receipt` 1 passed. 고치기 전에는 네 거절 상태 모두에서 HOME 이 바뀌고 stderr 가 비어 실패했어요.
- AC-2: met — `a_refused_home_keeps_the_entry_answer` 1 passed. 고치기 전에도 통과하는 대조 테스트예요.
- AC-3: met — `a_refused_home_gets_no_installation_receipt` 1 passed. 고치기 전에는 다섯 모양 모두 영수증이 써졌어요.
- AC-4: met — `a_refused_home_as_the_working_folder_gets_no_log` 1 passed. 고치기 전에는 다섯 모양 모두 HOME 이 바뀌었어요.
- AC-5: met — `hooks_run_inside_a_refused_home_leave_it_unchanged` 1 passed. 고치기 전에는 `turn-validation` 이 막고 HOME 의 영수증 로그가 바뀌었어요. `moai hook-receipt` 는 훅으로 돌 때 아무것도 출력하지 않아서, 명령은 종료 0, 빈 stdout, HOME 그대로로 보고 `recorded: false` 는 같은 테스트의 자식 실행이 명령이 부르는 함수(`hooks::receipt`)의 답에서 읽어요.
- AC-6: met — `a_project_beside_a_refused_home_still_logs` 1 passed. 바깥 프로젝트, HOME 아래(상태 폴더 아래 포함) 프로젝트, 통과하는 HOME, 없는 HOME 을 봐요.
- AC-7: met — `every_home_root_use_in_product_code_is_classified` 1 passed, 출력 `home-write-scan observe: 0 new-rule lines`.
- AC-8: met — 91 tests run: 91 passed.

### 뮤턴트

새 테스트마다 새 검사를 빼거나 바꾼 소스에서 테스트가 실패하는 것(exit 100)을 마지막 소스 커밋 `722b5bc9e6`에서 다시 돌려 봤어요(lint 수정 뒤). AC-1·AC-3 은 검사 호출 삭제, AC-2 는 거절을 `expect` 로 바꿈, AC-4·AC-5 는 새 조건 끄기, AC-6 은 조건을 모든 거절 HOME 으로 넓힘이에요. 되돌린 뒤 트리가 깨끗한 것을 확인했어요.

### 설계에 적히지 않아 구현에서 정한 것

- "같은 폴더"는 unix 에서 장치 번호와 파일 번호로 비교해요. 경로 글자를 정규화해 비교하면 `/System/Volumes/Data` 를 거친 길에서 거절 HOME 이 써졌어요(바꿔 본 실행이 실패). unix 가 아니면 `worktree_slot::same` 을 써요(안 돌림).
- 이 검사는 상태 폴더 확인보다 앞이에요. 상태 폴더가 없는 거절 HOME 이 작업 폴더면 기존 사유 대신 새 고정 사유를 답해요.
- 대소문자가 다른 경로와 데이터 볼륨 경로의 사례는 이 Mac 에서 실행됐어요(Risks 의 대소문자 항목).

### 남은 것

- `src/settings_write.rs` 는 HOME 없이 이 함수를 불러요. 설정 적용 영수증 같은 다른 프로젝트 쪽 쓰기는 D-6 대로 바꾸지 않았어요.
- HOME 쓰기 스캔의 전환값은 꺼 둔 채예요.
- Linux 와 Windows 에서는 돌리지 않았어요.
