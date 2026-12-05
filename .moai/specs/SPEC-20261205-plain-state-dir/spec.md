---
id: SPEC-20261205-plain-state-dir
title: "프로젝트 상태 폴더 상수를 .moai로: .moai-cli 사용 종료(사용자 결정)"
status: approved
revision: 2
created: 2026-12-05
branch: spec/plain-state-dir-20261205
approval: {by: user, at: 2026-12-05, basis: "리더 ANSWER(2026-12-05): 사용자가 개정 2를 승인했어요(결정 노트 12859, 옮기기 포함). 대상은 이 SPEC 의 개정 2이고, 리더가 같은 approval digest 를 다시 읽어 확인했어요. 승인 질문에 넣은 digest 는 이 SPEC 이 승인 전에 기록한 값이에요.", digest: "sha256:15731c320f4ec2de04fbc2b9186f592f0fde430d919d25cee774be4c6f1b7f55"}
---

# 프로젝트 상태 폴더 상수를 .moai로: .moai-cli 사용 종료(사용자 결정)

## Intent

사용자 결정(리더 대화, 2026-12-05, C-753): "프로젝트 상태 폴더 이름 상수를 .moai로 옮겨라. .moai-cli 더이상 사용안한다." 현재 `project_state!()`가 ".moai-cli"를 돌려주고(Issue #2725 S1이 매크로 한 곳으로 모았음), `fixed_state!()`(클론 공유 상태 D3·워크트리 D6·레거시 읽기 D7)와 `HOME_STATE_DIR`(이전 홈 상태 폴더)도 같은 이름을 써요(#2725 S2의 ".moai 이전"은 대기값이었어요). C-748의 조사(노트 12838)로 확인된 사실: 제품 렌더는 .moai-cli를 만들지 않고, 테스트 스캐폴딩(`TempHome::project`가 `PROJECT_STATE_DIR`로 폴더를 만듦)이 만들어요. 기존 데이터 처리는 사용자가 '옮기기'를 골랐어요(개정 2, 노트 12855): 첫 command가 이전 폴더를 .moai로 옮기고, 충돌·실패 시 덮어쓰지 않고 되돌려요. 읽는 사람은 moai를 개발하는 세션과 레인이에요.

## Docs

프로젝트 상태 폴더의 이름이 `.moai`가 돼요. 예: `moai card add`가 쓰는 `<project>/.moai/project.yaml`(이름만 바뀌고 절차는 같아요). 워크트리 위치(`.claude/worktrees`)와 HOME 상태(`~/.moai`)는 그대로예요. 개발 저장소의 `.moai-cli` 폴더는 이후에도 디스크에 남지만 아무 command도 읽거나 쓰지 않아요. 이 변화는 `moai update`가 새 상수를 실어 오는 빌드 설치 뒤부터 적용돼요.

## Non-goals

- 바이너리의 옛 이름 `bin/moai-cli`·`moai-cli` 링크(bin_names.rs)는 상태 폴더와 무관한 별개 개념이라 이 카드는 만지지 않아요.
- 기존 `.moai-cli` 데이터는 첫 command가 `.moai`로 옮겨요(REQ-5..REQ-7 — 충돌 시 덮어쓰지 않고 멈춰 되돌려요); 옮긴 뒤 빈 폴더가 제거돼요.
- 워크트리의 물리 위치(`.claude/worktrees`, #2723·D6의 후속)는 이 카드에서 이름만 고쳐요.
- HOME의 `~/.moai`로 이미 옮겨진 상태(SPEC-20261123-home-state-retire)는 그대로예요.

## Requirements

- REQ-1: `project_state!()` shall return ".moai" so `PROJECT_STATE_DIR` and every project-tree path under the macro move to `.moai` (#2725 S2, user decision 2026-12-05). · failure: none — the old folder stays on disk untouched (D-3), so nothing is lost
- REQ-2: The fixed names shall stop using ".moai-cli": the clone-shared state under the git common dir and the worktrees name under the primary checkout rename per the Decisions table (D-3, D-6), and the legacy earlier-root read (D-7) reads ".moai" instead. · failure: none — each destination is a name change; no file moves
- REQ-3: The `HOME_STATE_DIR` constant and its reads shall be removed, so no code path reads the earlier home-state folder any more. · failure: none — the home state root moved in SPEC-20261123-home-state-retire, so nothing is lost
- REQ-4: The test scaffolding (`TempHome::project`) and the state-folder scans, direct-sites table and goldens shall follow the new name, with the every-spelling pin in `src/lib.rs` pinning ".moai". · failure: none — a stale ".moai-cli" reference fails its own scan
- REQ-5: When a project still holds the earlier state folder, the first command that resolves the project state shall move every entry of that folder into `.moai` and go on under the new name. · failure: none — the moved entries keep their bytes, so nothing is lost
- REQ-6 (REQ-5): IF an entry exists on both sides, or any move step fails, THEN the run shall stop before anything is overwritten, move the already-moved entries back into the earlier folder, and answer with both folder names and the way to go on. · failure: none — nothing is overwritten and the original state is restored
- REQ-7 (REQ-5): IF every entry moved and read back equal, THEN the run shall remove the emptied earlier folder once. · failure: none — the removal runs only after the read-back proved the move

## Acceptance

- AC-1 (REQ-1, REQ-4): `PROJECT_STATE_DIR`이 ".moai"를 담고, TempHome::project가 만든 상태 폴더가 `<project>/.moai`이며, path_root_direct_sites·state_folder_literal_scan·state_dir_tests가 ".moai-cli" 참조 없이 통과하는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites --test state_folder_literal_scan --test state_dir_tests`
- AC-2 (REQ-2): CLONE_STATE_DIR·WORKTREES_DIR·D7 레거시 읽기가 Decisions 표의 새 이름을 쓰고, 관련 시험이 통과한다 · verify: `cargo nextest run --offline --locked --test worktree_place_cli --test home_workdir` → `home_workdir` 대상이 존재하지 않으면 `cargo nextest run --offline --locked --lib note_terms` 형식의 lib 단위 시험으로 대체한다
- AC-3 (REQ-3): 이전 홈 상태 폴더를 읽는 code path가 없어지고(검색 0건) home_retire 계열 테스트가 통과한다 · verify: `cargo nextest run --offline --locked --test home_retire_cli`
- AC-4 (REQ-5): 임시 프로젝트의 이전 폴더(상태 더미)가 첫 command에서 `.moai`로 옮겨지고 command가 진행되는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites`
- AC-5 (REQ-6): 같은 이름이 양쪽에 있거나 이동이 실패하면 덮어쓰지 않고 이미 옮긴 항목을 이전 폴더로 되돌리며, 답이 두 폴더 이름과 계속 방법을 이름하는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites`
- AC-6 (REQ-7): 전 항목의 이동과 읽기 검증이 끝난 뒤 빈 이전 폴더가 한 번 제거되는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites`

## Scope

- write: `src/lib.rs`(line-lease — shared_files), `tests/common/home.rs`, `tests/**`(위 표·스캔·골든 중 ".moai-cli" 참조 파일), `src/update.rs`, `src/update/**`, `src/apply.rs`(레거시 마커 이름 바꾸기), `.moai/specs/SPEC-20261205-plain-state-dir/**`
- read-only: `docs/**`(사유 대조), `CLAUDE.md`(문장 충돌 대조 — 변경은 사용자 승인 몫)
- forbidden: `CLAUDE.md`, `src/bin_names.rs` — 승인 없는 문장 편집과 바이너리 이름(`bin/moai-cli`)은 이 카드 밖이고, 기존 폴더의 생성·이동·삭제도 하지 않아요(D-2)
- line-lease: `src/lib.rs`(shared_files)

## Plan

1. (했어요) 분류: src 466곳(100파일) — 매크로 정의 3곳(lib.rs:265-295)과 매크로 경유가 대부분, `.moai-cli` 리터럴은 레거시 마커·D7 읽기·백업 폴더, `bin/moai-cli`는 별개 개념(제외); tests 2126곳(266파일 — TempHome::project·골든·스캔).
2. 승인 뒤 슬라이스 A: `project_state!()`·`fixed_state!()`·`HOME_STATE_DIR`의 이름을 Decisions 표대로 바꾸고 lib.rs의 every-spelling 핀을 ".moai"로 (src/lib.rs는 line-lease).
3. 슬라이스 B: TempHome::project와 상태 폴더 스캔·골든·update 가족 문자열을 상수 경유로 되돌려(하드코딩 금지) RED→GREEN.
4. 슬라이스 C: 전/후 집계와 `moai check affected --card`, READY. CLAUDE.md 문장 충돌은 사용자 승인 절차로.

## Risks

- 테스트 266파일의 기계적 치환이 골든·스캔 핀을 깨뜨려요 — 상수 경유로 되돌린 뒤 개별 핀만 손으로 고치고, 모듈 단위로 나눠 검증해요.
- 프로젝트의 기존 `.moai` 폴더(Go 세대)와 새 Rust 상태가 같은 이름이 되어 충돌할 수 있어요 — state_root가 이미 두 세대를 구분해 왔으므로(결정 기록) 구분 로직이 그대로 적용되는지 테스트로 확인해요.
- 설치된 바이너리가 옛 상수를 갖는 동안 새·옛 폴더가 잠깐 공존해요(C-704 설치 지연) — 랜딩 뒤 리더의 설치 절차가 표준 해소예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `project_state!()`는 ".moai"를 돌려요 | 사용자 결정 2026-12-05(C-753) · #2725 S2 | 상수 되돌림(별도 결정) |
| D-2 | 기존 `.moai-cli` 데이터는 상태를 푸는 첫 command가 `.moai`로 옮겨요: 이름이 양쪽에 있으면 덮어쓰지 않고 멈춰 안내하고, 실패 시 이미 옮긴 항목을 되돌리며, 전 항목 이동·검증 뒤 빈 이전 폴더를 한 번 제거해요 | 사용자 "옮기기" 선택(노트 12855, 개정 2) | 상수 되돌림(별도 결정); 옮겨진 데이터는 .moai에 그대로 |
| D-3 | 클론 공유 상태(D3)는 git common dir 아래 이름만 "moai"로 바꿔 계속 공유해요(체크아웃별 .moai로 옮기면 워크트리 간 공유가 깨져요) | 카드 본문 할일 2 · 고정 이름의 공유 목적(#2725 D3) | 이름 재조정 |
| D-4 | 워크트리 이름(D6)과 레거시 읽기(D7)도 ".moai-cli" 대신 새 이름을 따라요 | 사용자 결정 ".moai-cli 더이상 사용안한다" | 이름 재조정 |
| D-5 | `HOME_STATE_DIR` 상수와 `~/.moai-cli` 읽기를 없애요 | 사용자 결정 · SPEC-20261123-home-state-retire(이미 ~/.moai가 본진) | 상수·읽기 복원 |

## Interview

- Q1: 예전 폴더에 데이터가 있으면 어떻게 되나요? → A: 사용자가 '옮기기'를 골랐어요(개정 2, 노트 12855). 첫 command가 이전 폴더를 .moai로 옮기고, 같은 이름이 양쪽에 있으면 덮어쓰지 않고 멈춰 양쪽을 안내해요. 옮긴 뒤 빈 폴더는 한 번 제거돼요.
- Q2: 옮기는 도중에 실패하면 데이터가 사라지나요? → A: 사라지지 않아요. 이미 옮긴 항목을 이전 폴더로 되돌려 원래 상태로 만들고, 답이 어디까지 진행됐는지 알려 줘요(REQ-6).
- Q2: CLAUDE.md의 "earlier .moai-cli read only" 문장은요? → A: 이 카드로 문장이 결정과 어긋나면 바뀐 문장을 사용자에게 보여 주고 승인을 받아 반영해요(카드 본문 할일 5).
