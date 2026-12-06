---
id: SPEC-20261205-plain-state-dir
title: "프로젝트 상태 폴더 상수를 .moai로: .moai-cli 사용 종료(사용자 결정)"
status: approved
revision: 3
created: 2026-12-05
branch: spec/plain-state-dir-20261205
approval: {by: user, at: 2026-12-06, basis: "리더 USER-DECISION 노트 13107(2026-12-06 10:24 KST): 사용자가 개정 3을 승인했어요(노트 13106의 바뀐 항목 1~6). 옮겨 적기는 사용자 결정 노트 13094에 따라 작성 레인이 같은 approval digest를 다시 확인한 뒤 했어요.", digest: "sha256:7e566d7a38970ae20063e11ee0ba76884b5a270446b1d923fb3ab61ec3a910c8"}
---

# 프로젝트 상태 폴더 상수를 .moai로: .moai-cli 사용 종료(사용자 결정)

## Intent

사용자 결정(리더 대화, 2026-12-05, C-753): "프로젝트 상태 폴더 이름 상수를 .moai로 옮겨라. .moai-cli 더이상 사용안한다." 바꾸기 전에는 `project_state!()`가 ".moai-cli"를 돌려주고(Issue #2725 S1이 매크로 한 곳으로 모았음), `fixed_state!()`(클론 공유 상태 D3·워크트리 D6·레거시 읽기 D7)와 `HOME_STATE_DIR`(이전 홈 상태 폴더)도 같은 이름을 썼어요. 기존 데이터 처리는 사용자가 '옮기기'를 골랐고(개정 2, 노트 12855), 옮기는 시점은 사람이 직접 실행하는 쓰기 command로 골랐어요(개정 3, 노트 13072). 읽는 사람은 moai를 개발하는 세션과 레인이에요.

## Docs

프로젝트 상태 폴더의 이름이 `.moai`가 돼요. 예전 `.moai-cli` 폴더가 있는 프로젝트에서 `moai card add`를 실행하거나 `moai update`를 확인해 적용하면 그 안의 내용을 `.moai`로 옮겨요. 훅, 상태줄, 읽기 command는 아무것도 옮기지 않고 예전 폴더를 읽어요. `.moai`가 이미 이 버전의 것이거나 Go 버전의 것이거나 링크이면, 또는 예전 폴더에 워크트리가 있으면 옮기지 않아요. HOME 상태(`~/.moai`)는 그대로예요. 이 변화는 새 상수를 실은 빌드를 설치한 뒤부터 적용돼요.

## Non-goals

- 바이너리의 옛 이름 `bin/moai-cli`와 `moai-cli` 링크는 바꾸지 않아요. `src/bin_names.rs`에서는 상수 이름이 바뀐 주석만 고쳐요.
- 클론 공유 상태의 실데이터는 옮기지 않아요. git 공통 폴더에 `.moai-cli`가 있거나 마커 없는 `.moai`가 있는 클론은 계속 거기를 읽고 쓰고, 새 클론만 `moai`를 써요(리더 결정, 노트 13018). 옮기려면 사용자 결정으로 새 카드를 열어요.
- 워크트리의 물리 위치(`.claude/worktrees`, #2723·D6의 후속)는 이 카드에서 이름만 고쳐요.
- HOME의 `~/.moai`로 이미 옮겨진 상태(SPEC-20261123-home-state-retire)는 그대로예요.
- `CLAUDE.md` 문장은 이 SPEC이 바꾸지 않아요.

## Requirements

- REQ-1: `project_state!()` shall return ".moai" so `PROJECT_STATE_DIR` and every project-tree path under the macro move to `.moai` (#2725 S2, user decision 2026-12-05). · failure: none — the old folder stays on disk until a person runs a write command
- REQ-2: The names for new state shall change (the clone-shared state under the git common dir becomes "moai" and the worktrees name follows), with earlier data staying where it is read today: `.moai-cli` or unmarked `.moai` under the git common dir, and in a project tree the old reports, old lane worktrees, the leftover notice and the project-detection skip of `.moai-cli`. · failure: none — each destination is a name change or an unchanged read; no data moves
- REQ-3: The `HOME_STATE_DIR` constant and the resolver reads of the earlier home-state folder shall be removed with every HOME protection of the earlier name left in force (recovery asking first, write checks, hook refusal, install recognition, the retire archive). · failure: none — protections are unchanged
- REQ-4: The test scaffolding (`TempHome::project`) and the state-folder scans, direct-sites table and goldens shall follow the new name, with the every-spelling pin in `src/lib.rs` pinning ".moai". · failure: none — a stale ".moai-cli" reference fails its own scan
- REQ-5: When a person runs `moai card add`, or a confirmed `moai update`, in a project that still holds the earlier state folder, the command shall move every entry of that folder into `.moai`, `card add` before it reads the project state and `update` after the confirmed apply, with hooks, the status line, read commands and previews moving nothing. · failure: none — the moved entries keep their bytes, so nothing is lost
- REQ-6 (REQ-5): IF a name exists on both sides and they are not both plain folders, or any step of the move fails, THEN the run shall stop before anything is overwritten, move the already-moved entries back into the earlier folder, and answer with both folder names and the way to go on. · failure: none — nothing is overwritten and the moved entries are restored
- REQ-7 (REQ-5): IF every entry moved and read back, THEN the run shall remove, once, only those earlier folders that are empty. · failure: none — a folder that holds anything stays and the move is undone
- REQ-8 (REQ-5): IF `.moai` is the Go generation's, mixed, interrupted, refused (a link included) or already this generation's, or the earlier folder holds Go marker shapes or any worktree, THEN the run shall move nothing and go on with what the resolver reads. · failure: none — nothing is written

## Acceptance

- AC-1 (REQ-1, REQ-4): `PROJECT_STATE_DIR`이 ".moai"를 담고, TempHome::project가 만든 상태 폴더가 `<project>/.moai`이며, 직접 표기 스캔이 통과하는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites --test state_folder_literal_scan`
- AC-2 (REQ-2): 워크트리 이름과 레거시 읽기가 Decisions 표의 새 이름을 쓰는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test worktree_place_cli`
- AC-3 (REQ-3): 해석기가 예전 홈 상태 폴더를 읽지 않으면서, 그 폴더 아래 복구는 계속 확인을 묻고 보관(retire) 계열 테스트가 통과한다 · verify: `cargo nextest run --offline --locked --test home_retire_cli --test apply_recover_home --test home_write_scan`
- AC-4 (REQ-5): 임시 프로젝트의 예전 폴더가 `card add`와 확인된 `update`에서 `.moai`로 옮겨지고, 미리보기와 읽기 command에서는 그대로인 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites`
- AC-5 (REQ-6): 겹치는 이름, `.moai` 안의 링크, 중간의 읽기 실패에서 덮어쓰지 않고 되돌리며 답이 두 폴더 이름과 계속 방법을 이름하는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites`
- AC-6 (REQ-7): 이동이 끝나면 빈 예전 폴더가 제거되고, 파일이 남은 폴더는 제거되지 않는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --lib state_dir_tests`
- AC-7 (REQ-8): Go·링크·이미 우리 것인 `.moai`, Go 표식이나 워크트리가 있는 예전 폴더에서 아무것도 옮겨지지 않는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites`
- AC-8 (REQ-2): 클론 해석기의 네 갈래(마커 있는 `.moai` / 예전 데이터 폴더 / 마커 없는 `.moai` 데이터 / `moai`)를 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_default`
- AC-9 (REQ-2): 예전 위치를 보는 곳(탐지 건너뛰기, 상태줄 우선순위, 예전 워크트리·reports·남은 폴더 안내)이 `.moai-cli`를 계속 보는 것을 테스트가 보여 준다 · verify: `cargo nextest run --offline --locked --test path_root_direct_sites`

## Scope

- write: `.moai/specs/SPEC-20261205-plain-state-dir/**`, `src/apply.rs`, `src/baseline.rs`, `src/bin_names.rs`, `src/optimize.rs`, `src/project_update/guide.rs`, `src/card/early_reclaim.rs`, `src/card/ready_leftovers.rs`, `src/claude_settings_merge.rs`, `src/clone_root.rs`, `src/go_state.rs`, `src/home_root.rs`, `src/home_state_retire.rs`, `src/home_workdir.rs`, `src/hooks.rs`, `src/migrate.rs`, `src/project_detect.rs`, `src/project_home.rs`, `src/star_ask.rs`, `src/state_root.rs`, `src/statusline/state.rs`, `src/update.rs`, `src/update/**`, `src/usage_limit.rs`, `tests/**`
- line-lease: `src/lib.rs`, `src/ops/card.rs`(shared_files)
- read-only: `docs/**`, `CLAUDE.md`
- forbidden: `CLAUDE.md` 편집, 바이너리 이름(`bin/moai-cli`) 변경, 실제 저장소의 기존 상태 폴더를 손으로 만들거나 옮기거나 지우기

## Plan

1. (했어요) 상수 이름 바꾸기, 테스트 픽스처·스캔·골든 정리, 클론 해석기 세 갈래.
2. (진행) 이동 함수의 안전 결함을 고쳐요(REQ-6..REQ-8).
3. 승인 뒤: `moai update`의 확인된 적용 경로에 이동을 걸고(REQ-5) RED→GREEN.
4. `moai check affected --card`, SPEC Result, READY.

## Risks

- 이동은 파일을 옮기고 폴더를 지우는 동작이에요. READY에 임시 프로젝트에서 실행한 증거를 실어요.
- 설치된 바이너리가 옛 상수를 갖는 동안 새 폴더와 옛 폴더가 잠깐 공존해요(C-704). 랜딩 뒤 리더의 설치 절차로 해소해요.
- `config/config.yaml` 같은 Go 표식 모양을 가진 예전 폴더, 워크트리가 있는 예전 폴더는 자동으로 옮겨지지 않아요. 해석기가 계속 읽으므로 데이터는 그대로 쓰여요.
- 이 저장소처럼 `.moai`가 이미 이 버전의 것이고 `.moai-cli`가 남아 있으면 그 폴더는 그대로 남아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `project_state!()`는 ".moai"를 돌려요 | 사용자 결정 2026-12-05(C-753) · #2725 S2 | 상수 되돌림(별도 결정) |
| D-2 | 기존 `.moai-cli` 데이터는 옮겨요: 겹치면 덮어쓰지 않고 멈춰 안내하고, 실패하면 되돌리고, 빈 폴더만 지워요 | 사용자 "옮기기" 선택(노트 12855) | 옮겨진 데이터는 .moai에 그대로 |
| D-3 | 클론 공유 상태는 git common dir 아래 새 이름 "moai"를 써요. 예전 데이터(`.moai-cli`, 또는 마커 없는 `.moai`)가 있는 클론은 그대로 써요 | 카드 본문 할일 2 · #2725 D3 · 리더 결정 노트 13018 · 마커 없는 갈래는 이번에 추가 | 이름 재조정 |
| D-4 | 워크트리 이름(D6)은 새 이름을 따르고, 예전 데이터가 남아 있는 곳을 보는 읽기(D7)는 `.moai-cli`를 계속 가리켜요 | 사용자 결정 ".moai-cli 더이상 사용안한다"는 새 상태에 적용 · 남은 데이터는 읽어야 함 | 이름 재조정 |
| D-5 | `HOME_STATE_DIR` 상수와 해석기의 예전 홈 폴더 읽기를 없애요. 예전 홈 폴더를 지키는 판단은 모두 그대로 둬요 | 사용자 결정 · 게이트는 약하게 하지 않음 | 상수·읽기 복원 |
| D-6 | 이동은 사람이 직접 실행하는 쓰기 command(`card add`, 확인된 `update`)에서만 해요 | 사용자 선택 (가), 노트 13072 | 다른 command에 추가(별도 결정) |
| D-7 | `.moai`가 이 이동의 대상이 아니거나 예전 폴더에 Go 표식·워크트리가 있으면 옮기지 않아요 | `state_root`의 "Go 폴더에는 쓰지 않음" · git 워크트리 등록 보호 | 조건 완화(별도 결정) |

## Interview

- Q1: 예전 폴더에 데이터가 있으면 어떻게 되나요? → A: '옮기기'를 골랐어요(노트 12855).
- Q2: 옮기는 도중에 실패하면 데이터가 사라지나요? → A: 사라지지 않아요. 옮긴 항목을 되돌리고 답이 두 폴더와 계속 방법을 알려 줘요(REQ-6).
- Q3: 언제 옮기나요? → A: 직접 실행하는 쓰기 command에서만 해요(노트 13072).
- Q4: `CLAUDE.md`의 "earlier `.moai-cli/` … read only where they exist" 문장은요? → A: 결정과 어긋나는 부분은 바뀐 문장을 사용자에게 보여 주고 승인을 받아요(카드 본문 할일 5).

## Result

각 줄은 해당 기준의 verify 명령과 같은 대상을 개별로 돌린 결과예요(로그는 target/c753/ 의 tests4.log, green3.log, crit2.log). 머지한 최신 NeXT에서 도는 넓은 묶음 결과는 READY 노트에 따로 인용해요.

- AC-1: met — path_root_direct_sites 와 state_folder_literal_scan 이 통과했어요(70개 중 70 통과, crit2.log). 표기 스캔의 허용 표는 이름을 일부러 쓰는 예전 구조 픽스처 파일만 올렸어요.
- AC-2: met — worktree_place_cli 가 통과했어요(green3.log). 새 이름 상수 WORKTREES_DIR 은 lib 단위 테스트가 고정하고, 예전 워크트리 제외는 baseline_git_env 의 the_earlier_lane_worktrees_stay_excluded 가 고정해요.
- AC-3: met — home_retire_cli, apply_recover_home, home_write_scan 이 통과했어요(tests4.log). HOME_STATE_DIR 상수와 해석기의 예전 홈 폴더 읽기는 없어졌고, 보호 판단은 EARLIER_HOME_STATE 로 base 그대로예요.
- AC-4: met — update_moves_the_earlier_folder_only_after_a_confirmed_apply 가 미리보기에서 그대로이고 확인된 적용 뒤 .moai 로 옮겨지는 것을 실제 바이너리로 관찰했고, a_read_command_leaves_the_earlier_folder_alone 이 읽기 command 에서 그대로인 것을 관찰했어요. 적용 조건을 지운 가드 뮤턴트가 첫 테스트를 죽였어요(exit 100).
- AC-5: met — a_name_on_both_sides_stops_the_move_and_restores_the_earlier_folder, a_link_inside_moai_stops_the_move, an_unreadable_folder_midway_moves_everything_back 가 통과했어요. 되돌리기와 겹침 중단을 지운 가드 뮤턴트가 각각 죽었어요(exit 100).
- AC-6: met — lib state_dir_tests::a_folder_that_gained_a_file_is_not_removed 와 통합 테스트 the_emptied_earlier_folder_is_removed_once_after_the_move(path_root_direct_sites)가 통과했어요. remove_dir 을 remove_dir_all 로 바꾼 가드 뮤턴트가 죽었어요(exit 100).
- AC-7: met — a_go_owned_moai_is_never_written, a_linked_moai_is_never_followed, an_earlier_folder_with_go_markers_stays, an_earlier_folder_with_worktrees_stays, a_leftover_beside_our_own_moai_is_left_alone 가 통과했어요. 분류·Go 표식·워크트리 확인을 지운 가드 뮤턴트가 각각 죽었어요(exit 100).
- AC-8: met — path_root_default 와 lib clone_root 가 통과했어요(green3.log, tests4.log). 클론 해석기는 네 갈래예요.
- AC-9: met, 범위 주의 — verify 명령(path_root_direct_sites)은 탐지 건너뛰기(detect_skips_the_state_folder_of_either_name)와 표기 스캔을 덮어요. 상태줄 우선순위(lib statusline::state), 예전 reports(optimize_plan_cli a_migrated_project_keeps_the_reports_of_both_roots), 예전 워크트리 제외(baseline_git_env), 남은 폴더 안내(lib project_update::leftovers)는 각자의 테스트가 덮고 모두 통과했어요.

승인 뒤 바뀐 점: ① HOME 을 프로젝트로 준 command 는 아무것도 옮기지 않아요(a_home_given_as_the_project_is_never_moved, 가드 뮤턴트 exit 100). ② 노트 13089 의 guide.rs·.moai/worktrees 항목은 하지 않았어요(제품 코드가 이미 예전 이름을 보고, 워크트리를 만드는 곳이 없어요). ③ 카드 기준 1 은 개정 3 문구의 기준 3 으로 바꿨어요(노트 13132).

남은 것과 빈틈: `update` 가 적용할 것이 없을 때(미리보기만 나올 때)는 옮기지 않아요(확인된 적용에서만). 이 저장소의 .moai-cli 는 워크트리가 있어 옮겨지지 않아요(REQ-8).
