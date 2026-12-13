---
id: SPEC-20261213-fresh-home-marker
title: "새로 설치한 HOME에서 카드 장부를 쓸 수 있게, 표지 없는 v4 설치를 알아봐요"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "카드 결정 노트 14913과 결정 기록 291행(리더 기록): 2026-12-13 12:47 KST에 사용자가 리더 채팅 질문 'C-1049 승인' 에 '승인 (Recommended)' 를 골랐어요. 레인은 옮기기 전에 head 8d3f46b9ed에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:aab11fb818e3d4b3302d018b1b782eacbd4eced030f9d43c402c604afc016de3"
---

# 새로 설치한 HOME에서 카드 장부를 쓸 수 있게, 표지 없는 v4 설치를 알아봐요

## Intent

GitHub 이슈 #3245예요. `install.sh`로 v4를 새로 설치하면 `moai ledger-register-plan`이 `home_not_ready`로 답해 카드를 쓸 수 없어요. 설치기는 `~/.moai/versions`와 `~/.moai/path`를 먼저 만들고, HOME 표지(`~/.moai/moai.json`)를 쓰는 `home_root::adopt_new`는 판정이 `none`일 때만 써요. 그래서 그 HOME은 계속 `unknown`이고, `unknown`은 장부 등록을 거절해요(코드 읽기, `bb44270db2`에서 실행하지 않았어요). 이 SPEC은 v4 설치가 만든 모양의 HOME만 골라 등록을 허용하고 표지를 써요. 다른 HOME의 판정은 바꾸지 않아요.

## Docs

- 새로 설치한 뒤 바로 `moai ledger-register-plan .`이 `register`로 답해요.
- 이미 설치해 막혀 있던 HOME도 새 바이너리로는 그대로 `register`가 돼요. `moai update` 적용이나 `moai bundle add`를 하면 표지 `~/.moai/moai.json`이 생겨요.
- 이 버전이 만들지 않는 항목(예: 이전 3.x의 `cache/`, `todo/`, `db/`)이 `~/.moai`에 있으면 지금처럼 막혀요. 거절 글이 그 항목 이름을 알려 주고, 설치기도 같은 글을 경고 한 줄로 보여 줘요.
- Claude Code가 없는 컴퓨터에서는 설치기가 `moai update`를 부르지 않으므로 경고 줄이 나오지 않아요.
- 속하는 개념: HOME 세대 판정, 카드 장부 등록.

## Non-goals

- `classify_home`의 판정 규칙(`src/state_root.rs`)과 Go 세대 표식 규칙(`src/home_state.rs`)을 바꾸는 것.
- Go 은퇴(`home-retire`)의 대상과 동작을 바꾸는 것.
- `ledger-register-apply`가 HOME 표지를 쓰게 하는 것.
- `versions/`가 없는 설치(`cargo install`, 손으로 복사한 바이너리)를 알아보는 것.

## Interview

- Q1: `SPEC-20261213-fresh-home-marker` revision 1을 승인할까요? 리더 채팅의 질문 'C-1049 승인' 이에요. Decisions 표의 D-1부터 D-5까지는 따로 묻지 않았고 승인 대상에 든 추천안 그대로예요. -> A: '승인 (Recommended)' (2026-12-13 12:47 KST, 결정 기록 291행, 노트 14913)

## Requirements

"표지 없는 v4 설치"는 다음이 모두 참인 HOME이에요: 판정이 `unknown`이고, `~/.moai/versions/<v>/bin/moai`(Windows는 `moai.exe`)가 링크를 거치지 않는 일반 파일이며, `~/.moai`의 1단계 이름이 모두 읽히고 이 세대가 쓰는 이름이에요(HOME 표의 `Writes` 행, `archive`, `build`, `edit-diagnostics`, `session-names`, 일반 파일 `.DS_Store`).

- REQ-1: The `classify_home` function shall return the same verdict as before for every HOME shape.
- REQ-2: The system shall judge a HOME an unmarked v4 install only when all conditions of the definition above hold.
- REQ-3: When ledger registration is judged on an unmarked v4 install, the system shall not answer `home_not_ready`. · failure: none — 판정만 하고 아무것도 쓰지 않아요.
- REQ-4: When `adopt_new` runs on an unmarked v4 install, the system shall publish the schema-1 HOME marker into the existing state folder without creating the folder. · failure: none — 게시 실패는 지금처럼 `adopt_new` 오류로 올라가 부른 명령이 비영 종료해요.
- REQ-5: When registration is blocked on a HOME state folder holding entries this version does not write, the refusal shall name at most eight of those entries with the advice to keep what this version made. · failure: none — 거절 글만 바뀌어요.
- REQ-6: The registration refusal shall mention none of `moai update`, `--confirm-home` or `home-install`.
- REQ-7: When an update preview runs on a HOME that REQ-5 covers, `moai update --json` shall carry that message in `home_not_ready`, outside the plan digest. · failure: none — 표시 필드만 더해요.
- REQ-8: When a preview carries `home_not_ready`, `install.sh` and `install.ps1` shall print it once as a warning, also when nothing is to apply. · failure: none — 필드가 없으면 아무 줄도 없고 설치는 그대로 끝나요.

## Acceptance

- AC-1 (REQ-3): `install.sh`로 임시 HOME에 새로 설치하면(`--install-dir` 포함) `ledger-register-plan`이 `register`이고 적용이 성공해요 · verify: `cargo test --locked --offline --test install_script_cli a_fresh_install_can_register_the_ledger`
- AC-2 (REQ-4): 표지 없는 v4 HOME에서 `update` 뒤 `--confirm`이 `moai.json`을 쓰고 판정이 `rust`가 돼요 · verify: `cargo test --locked --offline --test home_fresh_install_cli update_confirm_marks_an_unmarked_v4_home`
- AC-3 (REQ-4): 같은 HOME에서 `bundle add`가 성공하고 표지를 써요 · verify: `cargo test --locked --offline --test home_fresh_install_cli bundle_add_marks_an_unmarked_v4_home`
- AC-4 (REQ-2): `go`, `mixed`, `rust`, `rust-first` HOME, 3.1.x 모양(`cache`, `todo`, `db`와 `versions/`), 버전 바이너리가 없는 HOME은 판정과 등록 답이 그대로이고 표지가 생기지 않아요 · verify: `cargo test --locked --offline --test home_fresh_install_cli other_homes_keep_their_verdict`
- AC-5 (REQ-1): 앞선 판정·거절 테스트가 그대로 통과해요 · verify: `cargo test --locked --offline --test path_root_default --test home_install_go_retire --test home_write_cli --test bundle_user_assets_cli`
- AC-6 (REQ-5): 3.1.x 모양 HOME의 거절 글이 `cache`, `todo`, `db`만 이름 대고 `versions`·`path`를 옮기라고 하지 않아요 · verify: `cargo test --locked --offline --test home_fresh_install_cli a_3_1_home_names_only_its_foreign_entries`
- AC-7 (REQ-6): 거절 글이 `moai update`, `--confirm-home`, `home-install`을 말하지 않아요 · verify: `cargo test --locked --offline --test home_install_go_retire`
- AC-8 (REQ-7): `home_not_ready`는 낯선 항목이 있을 때만 나오고 `plan_digest`는 그대로예요 · verify: `cargo test --locked --offline --test update_user_layer_cli --test home_fresh_install_cli`
- AC-9 (REQ-8): `install.sh`가 그 글을 한 번 보여 주고, 적용할 것이 없을 때도 보여 줘요 · verify: `cargo test --locked --offline --test install_script_cli a_home_that_is_not_ready_prints_the_line`
- AC-10 (REQ-1): HOME 쓰기 스캔과 설치 경로 문서 테스트가 통과해요 · verify: `cargo test --locked --offline --test home_write_scan --test docs_installer_paths`

## Scope

- write: `src/home_install.rs`
- write: `src/home_root.rs`
- write: `src/update.rs`
- write: `install/install.sh`
- write: `install/install.ps1`
- write: `install/README.md`
- write: `tests/home_write_scan.rs`
- write: `tests/install_script_cli.rs`
- write: `tests/home_fresh_install_cli.rs`
- write: `tests/update_command_cli.rs`
- write: `tests/update_run_receipt_cli.rs`
- write: `.moai/specs/SPEC-20261213-fresh-home-marker/spec.md`
- read-only: `src/state_root.rs`, `src/home_layout.rs`, `src/home_state.rs`
- forbidden: `tests/areas.toml`

실제 사용자 HOME의 상태 폴더와 Claude 설정 폴더는 읽지도 쓰지도 않아요. 테스트는 임시 HOME만 써요.

## Plan

1. `src/home_install.rs`: 실패 테스트를 먼저 쓰고, `unmarked_v4_install(home)`과 낯선 이름 목록 함수를 더해요. `registration_blocked`는 그 HOME을 막지 않고, 낯선 이름이 있으면 거절 글에 이름을 적어요.
2. `src/home_root.rs`: `adopt_new`가 표지 없는 v4 설치도 받고, 폴더는 새 HOME일 때만 만들어요.
3. `src/update.rs`: 미리보기 JSON에 `home_not_ready`를 더해요.
4. `install/install.sh`, `install/install.ps1`, `install/README.md`: 그 글을 경고 한 줄로 보여 줘요.
5. 테스트를 더하고 HOME 쓰기 스캔 행을 맞춘 뒤 카드 체크를 돌려요.

## Risks

- Go도 쓰는 이름(`config`, `state`, `logs`, `backups`, `reports`, `projects`, `worktrees`)만 있고 `versions/`가 생긴 3.x HOME은 이 세대로 채택돼요. 그런 HOME은 지금도 `unknown`이라 Go 은퇴 대상이 아니었어요. `cache`, `todo`, `db` 중 하나라도 있으면 채택하지 않아요.
- 표지가 생긴 뒤 Go 도구가 다시 쓰면 `go`가 아니라 `mixed`(쓰기 거절)가 돼요. 판정 규칙 그대로예요.
- 앞으로 `~/.moai`에 새 1단계 이름을 더하면서 HOME 표에 넣지 않으면 표지 없는 HOME이 다시 막혀요. 표지가 있는 HOME은 영향이 없고, `home_layout`의 이름 테스트가 `Writes` 행 누락을 잡아요.
- 설치 픽스처 중 표지 없는 v4 모양인 것은 `update` 적용 때 표지가 생겨요. `update_*` 테스트로 확인해요.
- `install/install.sh`는 다른 작업의 지난 예약과 겹쳐요. 랜딩 때 겹침을 확인해요.
- PowerShell 경로는 `pwsh`가 있을 때만 확인돼요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 판정은 그대로 두고, 표지 없는 v4 설치를 따로 알아봐 등록을 허용하고 표지를 써요 | 레인 추천. 판정을 `rust`로 바꾸면 남는 기록이 없고 낯선 파일 하나로 다시 뒤집혀요 | 새 함수와 두 호출을 지워요 |
| D-2 | v4 설치의 증거는 `versions/<v>/bin/moai`예요. `path/moai`는 요구하지 않아요 | `--install-dir`·`MOAI_INSTALL_DIR`이면 명령이 다른 곳에 놓여요(`install/install.sh:632`) | 조건 추가 |
| D-3 | `ledger-register-apply`는 표지를 쓰지 않아요 | 레인 추천. 미리보기의 `would_create`·`plan_digest`에 없는 쓰기가 생겨요 | `adopt_new` 호출 추가 |
| D-4 | 3.1.x처럼 막히는 HOME은 설치기가 경고 한 줄을 보여 줘요 | 레인 추천. 지금은 아무 말 없이 `--confirm-home`을 건너뛰어요 | 필드와 출력 두 곳을 지워요 |
| D-5 | 앞선 결정을 좁혀요: `SPEC-20261118-home-install-go-retire` REQ-6·D-2(`unknown` 거절)는 표지 없는 v4 설치에 적용하지 않고, `SPEC-20261130-bundle-home-check` REQ-5(`none`만 표지)는 그 HOME까지 넓혀요 | 이슈 #3245. 다른 `unknown`은 그대로 거절해요 | D-1과 같아요 |

## Result

확인한 head는 `7595e48f2a464c048e78c3340583aa976a7db1a7`, 기준은 통합 팁 `bb44270db254283b91b105ed7816126f79f3f040`이에요.

바뀐 것:

- 판정이 `unknown`이고, 버전 바이너리가 있고, `~/.moai`의 1단계 이름이 모두 이 버전이 쓰는 이름인 HOME은 표지 없는 v4 설치로 알아봐 장부 등록을 통과시켜요(`src/home_install.rs`). `classify_home`은 바꾸지 않았어요.
- `home_root::adopt_new`가 그 HOME의 기존 폴더에 표지를 게시해요(`src/home_root.rs`). `adopt_new`를 부르는 곳은 `update` 적용, `bundle add`·`remove`, 스타 안내와 보고 동의 상태 저장이에요. 이 가운데 테스트가 표지를 확인하는 것은 `update --confirm`과 `bundle add`예요.
- 낯선 항목이 있는 HOME의 거절 글은 그 이름을 최대 8개 대요. 이름 안의 따옴표, 역슬래시, 백틱, 제어 문자는 `?`로 보여요.
- `update --json`이 낯선 항목이 있을 때 `home_not_ready`를 싣고(`src/update.rs`), `install.sh`와 `install.ps1`이 경고 한 줄로 보여 줘요. `install/README.md`에 안내를 더했어요.

수용 기준의 근거는 카드 체크의 테스트 로그(`09-test.log`)예요.

- AC-1: met — `a_fresh_install_can_register_the_ledger` 통과(기본 위치와 `--install-dir`).
- AC-2: met — `update_confirm_marks_an_unmarked_v4_home` 통과.
- AC-3: met — `bundle_add_marks_an_unmarked_v4_home` 통과.
- AC-4: met — `other_homes_keep_their_verdict` 통과(Linux 전용 모양은 아래 참고).
- AC-5: met — `path_root_default` 35개, `home_install_go_retire` 7개, `home_write_cli` 35개, `bundle_user_assets_cli` 15개 통과. 네 파일은 고치지 않았어요.
- AC-6: met — `a_3_1_home_names_only_its_foreign_entries` 통과.
- AC-7: met — `home_install_go_retire` 7개 통과.
- AC-8: met — `update_user_layer_cli` 14개, `home_fresh_install_cli` 7개 통과.
- AC-9: met — `a_home_that_is_not_ready_prints_the_line`과 `pwsh` 판이 통과(적용할 것이 없는 경우 포함).
- AC-10: met — `home_write_scan` 37개(새 읽기 함수 2개의 행을 더했어요), `docs_installer_paths` 7개 통과.

카드 체크(`moai check affected --card`): `result=PASS`. `diff_check`, `fmt`, `bash_n`, `test_tables`, `ledger`, `clippy`, `windows_clippy`, `site`, `test`가 모두 exit 0이고, 로그는 `target/check-affected-7595e48f2a46`에 있어요. 앞선 두 실행은 붉었어요: `test_tables`는 `tests/install_script_cli.rs`의 다섯 번째 상태 폴더 리터럴 때문이라 `7595e48f2a`에서 고쳤고, `site`는 PATH의 Node가 22였는데 `docs-site`는 24가 필요해서 Node 24를 PATH 앞에 두고 다시 돌렸어요.

계획에 없던 변경: 기존 픽스처 두 곳(`tests/update_command_cli.rs`, `tests/update_run_receipt_cli.rs`)이 스냅숏 전에 HOME에 표지를 만들어요. 그 결과, 표지 없는 v4 HOME에서는 모든 호스트가 막히거나 실행 기록이 `wrote: false`여도 `update --confirm`이 표지를 게시하고(REQ-4가 허용해요), 이 두 테스트는 그 경우를 더는 덮지 않아요.

확인 못 한 것:

- Linux. 이름을 읽을 수 없는 경우를 다루는 Linux 전용 코드는 컴파일도 실행도 하지 않았어요.
- 실제 Windows. `install.ps1`은 macOS의 `pwsh`에서만 돌렸어요.
- `shellcheck`. 설치돼 있지 않아서 `shellcheck_passes`는 검사 없이 통과로 끝나요.

실제 사용자 HOME은 읽지도 쓰지도 않았어요.
