---
id: SPEC-20261202-home-root-apply-confirm
title: "HOME 이 루트일 때 apply 세 명령이 확인을 받아요"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "원장 노트 12175(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. 첫 질문(홈 폴더 자체를 프로젝트 자리로 쓸 때 먼저 묻게 할 명령 범위, 합치기도 같이?)에 '세 가지만 (추천)', 둘째 질문(지금 설계대로 승인?)에 '승인 (추천)'. 묶는 값은 개정 1, head 5b0e766e15, 아래 digest 예요(레인 노트 12173). 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:fd2eb3aa437425ca8a317b98e6e50e8cba4f47e1486bf1e613e259c0c5134a02"
---

# HOME 이 루트일 때 apply 세 명령이 확인을 받아요

## Intent

`project-apply`, `agents-apply`, `agents-merge-revert` 는 프로젝트 루트에 파일을 써요. 루트가 HOME 이거나 HOME 을 담은 폴더이거나 HOME 의 상태 폴더·도구 설정 폴더 안이면, 쓰이는 파일이 HOME 파일이에요. 세 명령은 권한 참조만 받고 그대로 써요. 권한 참조는 사람이 승인했다는 확인이 아니라서, HOME 에 쓰기 전에 사람이 고를 자리가 없어요.

SPEC-20261202-apply-recover-home(개정 1, 사용자 승인)은 `apply-recover` 에 미리 보기 뒤 확인 코드(`--confirm-home <토큰>`)를 더했어요. 이 SPEC 은 같은 방식을 세 명령에 더해요.

2026-12-01T23:16Z(한국 시간 12-02)에 base `bb320d4ed5` 로 빌드한 바이너리를 임시 HOME 에서 돌려 잰 현재 동작이에요(Rust 프로브, 비운 환경과 임시 HOME, 2건 통과). 실제 HOME 은 열지 않았어요.

- 루트가 HOME 일 때 `project-apply` 가 권한 참조만으로 성공하고 HOME 에 `.moai/project.yaml`, `.moai/manifests/profile-baseline.json`, `.moai/moai.json`, 영수증 파일을 만들어요.
- 이어서 `agents-apply` 가 `CLAUDE.md`, `.gitignore`, `.moai/manifests/generation.json`, 영수증 파일을 만들어요.
- `agents-merge-apply` 가 `CLAUDE.local.md` 와 영수증 폴더를 만들고, `agents-merge-revert` 가 권한 참조만으로 `CLAUDE.local.md` 를 지우고 영수증 파일을 바꿔요. 이 되돌리기는 코드 읽기가 아니라 실행으로 확인했어요.
- HOME 아래의 보통 프로젝트(`proj`)에서는 같은 명령이 같은 모양으로 `proj` 안에만 써요(유지할 동작).
- 세 명령이 확인 없이 HOME 에 쓴다는 점은 SPEC-20261202-apply-recover-home 작업의 측정(원장 노트 12087)과 같아요.

## Docs

세 명령은 HOME 파일을 쓰게 되는 경우에 아무것도 쓰지 않고 멈춰요. 답에는 쓰게 될 HOME 파일마다 할 일(만들기, 바꾸기, 지우기, 되돌리기)과 확인 토큰이 나와요. 파일 목록을 사용자에게 보여 준 뒤 같은 명령에 `--confirm-home <토큰>` 을 붙여 다시 실행하면 전과 같이 써요. 토큰은 루트, 계획(되돌리기는 영수증)과 목록의 HOME 파일에 묶여 있어서, 그 사이에 하나라도 바뀌면 낡은 토큰은 거절돼요. HOME 아래에 둔 보통 프로젝트는 전처럼 바로 써요.

예: `moai agents-merge-revert ~ --receipt <ID> --permission-reference <REF>` 는 목록과 토큰을 답해요. 목록을 보여 준 뒤 `--confirm-home <토큰>` 을 더해 실행해요.

알아 둘 한계가 있어요. 토큰은 실수로 쓰는 것을 막을 뿐이고 사용자가 승인했다는 증명은 아니에요. 답에서 읽은 토큰을 그대로 넣을 수 있어요.

## Non-goals

- `apply-recover` 는 SPEC-20261202-apply-recover-home 이 맡아요.
- `generation-apply`, `agents-merge-apply`, `claude-md-apply`, `github-apply`, `project-ci-apply` 같은 다른 apply 명령, 그리고 `moai cc|glm` 의 첫 시작이 부르는 프로필 쓰기는 이 SPEC 이 바꾸지 않아요. 같은 문제가 남는 목록은 Risks 에 있어요.
- 영수증 저장 경로 검사의 철자 문제는 별도 작업이 맡아요.
- HOME 설정 폴더 안의 링크가 프로젝트를 가리키는 경우는 알아내지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `project-apply`, `agents-apply` or `agents-merge-revert` would write a HOME file and receives no confirmation, the command shall write nothing. · failure: none — the answer is itself the refusal
- REQ-2: The blocked refusal shall list each HOME file with the action the command would take and give one confirmation token.
- REQ-3: The command shall count a file as a HOME file under the same judgement that `apply-recover` uses (SPEC-20261202-apply-recover-home REQ-3), taken from one shared function.
- REQ-4: When `--confirm-home` carries the token of the current root, plan or receipt, and HOME files, the command shall run as it ran before this change.
- REQ-5 (REQ-4): IF the token does not match the root, the plan or receipt and the current state of each HOME file, THEN the command shall write nothing and answer that the confirmation is stale.
- REQ-6: IF HOME is unset, empty or relative, THEN the command shall count every file it would write as a HOME file.
- REQ-7: While none of the files the command would write is a HOME file, the command shall write and answer as it did before this change.
- REQ-8: The command shall apply every earlier refusal (permission reference, stale or altered plan, receipt id, linked state folder, conflict) before it asks for the confirmation.
- REQ-9: The revert of a receipt of `agents-merge-apply --pick` shall ask once for the whole receipt.
- REQ-10: The parts of that revert that go to the recovery shall write without asking again once the revert is confirmed.
- REQ-11: The help of each of the three commands shall say that `--confirm-home` takes the token of the refusal after the listed files were shown to the user.

## Acceptance

- AC-1 (REQ-1, REQ-2): 임시 HOME 이 루트일 때 세 명령 각각을 권한 참조만으로 실행하면 HOME 의 모든 바이트가 그대로이고, 답은 blocked 이며 파일마다 할 일과 토큰이 있어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(a_command_at_home_writes_nothing_without_the_confirmation)'`
- AC-2 (REQ-3): HOME 의 설정 폴더가 루트인 경우, HOME 을 담은 폴더가 루트인 경우, 링크를 거쳐 HOME 파일에 닿는 경우에도 확인 없이는 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(every_road_to_a_home_file_asks)'`
- AC-3 (REQ-4): 거절 답의 토큰을 붙이면 세 명령이 확인 기능이 없던 때와 같은 파일과 같은 답으로 끝나요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(the_confirmed_command_writes_what_it_wrote_before)'`
- AC-4 (REQ-5): 토큰을 받은 뒤 루트의 파일, 계획 또는 영수증을 바꾸면 그 토큰은 거절되고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(a_stale_confirmation_writes_nothing)'`
- AC-5 (REQ-6): HOME 이 없거나 비었거나 상대 경로이면 확인 없이는 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(an_unknown_home_asks_before_writing)'`
- AC-6 (REQ-7): HOME 아래의 보통 프로젝트에서는 세 명령이 `--confirm-home` 없이 전처럼 써요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(a_project_below_home_is_written_as_before)'`
- AC-7 (REQ-8): 권한 참조가 없거나, 계획이 낡았거나, 영수증 번호가 틀렸거나, 상태 폴더가 링크이면 확인 토큰이 있어도 전과 같은 거절이고 아무것도 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(earlier_refusals_come_before_the_confirmation)'`
- AC-8 (REQ-9, REQ-10): 루트가 HOME 인 `agents-merge-apply --pick move` 영수증을 되돌릴 때 한 번의 토큰으로 모든 부분이 되돌아오고, 토큰이 없으면 어느 부분도 바뀌지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(a_pick_receipt_is_confirmed_once_for_all_its_parts)'`
- AC-9 (REQ-11): 세 명령의 `--help` 가 `--confirm-home` 과, 목록의 파일을 사용자에게 보인 뒤 토큰을 넣으라는 것을 말해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test home_root_confirm -E 'test(the_help_says_what_the_confirmation_is)'`
- AC-10 (REQ-7): 기존의 apply·되돌리기 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test profile_apply_engine --test apply_receipt --test project_apply_no_old_folder_cli --test agents_only_move_cli --test agents_choices_step_cli --test claude_md_picks_cli --test home_write_cli`

## Scope

- write: `src/ops/project_apply.rs`
- write: `src/ops/agents_apply.rs`
- write: `src/ops/agents_merge_revert.rs`
- write: `src/apply.rs`
- write: `src/profile.rs`
- write: `src/agents.rs`
- write: `src/contract.rs`
- write: `src/agents_local_merge.rs`
- write: `src/agents_local_merge/picks.rs`
- write: `src/help.rs`
- write: `tests/home_root_confirm.rs`
- write: `tests/apply_recover_home.rs`
- write: `tests/project_ci_update_cli.rs`
- write: `tests/home_write_scan.rs`
- write: `tests/home_env_readers.rs`
- write: `docs/rust-product-path.md`
- write: `docs/design-review/appendix/operations/project_apply.md`
- write: `docs/design-review/appendix/operations/agents_apply.md`
- write: `docs/design-review/appendix/operations/agents_merge_revert.md`
- write: `docs/guide/_inbox/SPEC-20261202-home-root-apply-confirm.md`
- write: `.moai/specs/SPEC-20261202-home-root-apply-confirm/spec.md`
- read-only: `src/launcher_init.rs`
- read-only: `src/key_vault.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. 이 SPEC 의 승인과 SPEC-20261202-apply-recover-home 의 랜딩을 기다려요. `src/apply.rs` 의 HOME 판정(`HomeFolders`)과 토큰 만들기를 두 작업이 함께 쓰므로, 그쪽이 랜딩된 tip 위에서 시작해요.
2. RED: `tests/home_root_confirm.rs` 를 먼저 써서 지금 바이너리에서 실패하는 것을 기록해요. 임시 HOME 과 실제 plan 으로 만든 apply, 손으로 쓴 영수증을 써요.
3. GREEN: `src/apply.rs` 에 HOME 판정과 토큰 확인을 명령 단위로 부를 수 있는 함수로 내고(`apply-recover` 가 쓰는 것과 같은 함수), 세 명령이 모든 거절 뒤 첫 쓰기 앞에서 부르게 해요. 확인은 명령 입구(`src/ops/`)가 정하고, 모든 거절 뒤 첫 쓰기 앞에서 부르려고 `src/profile.rs` 와 `src/agents.rs` 의 안쪽 함수에 인자 하나(`HomeAsk`)만 더해요. 라이브러리의 `apply`·`agents_apply` 와 `moai cc|glm` 첫 시작이 부르는 경로는 그 인자를 `Never` 로 주어서 동작이 그대로예요.
4. `agents-merge-revert` 는 영수증의 모든 부분이 쓰는 파일을 한 목록으로 모아 한 번 묻고, 확인된 뒤에는 부분마다 부르는 `apply::recover` 가 다시 묻지 않게 확인된 호출을 써요.
5. `--confirm-home` 을 세 명령의 인자에 더하고 도움말과 문서를 맞춰요. 스캔 표의 행은 같은 파일을 만지는 작업이 랜딩된 뒤에 통합 tip 을 한 번 머지해서 맞춰요.
6. 위험 경로: 링크인 HOME, 설정 폴더가 루트인 경우, 확인 뒤 중간 실패를 임시 HOME 에서 실제 바이너리로 실행해요. 실제 HOME 은 열지 않아요.
7. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 테스트의 뮤턴트.

## Risks

- 토큰은 실수로 쓰는 것을 막아요. 에이전트는 답에서 읽은 토큰을 그대로 넣을 수 있어서, 사용자의 승인을 증명하지 않아요.
- 같은 문제가 남는 명령이 있어요(이 SPEC 이 바꾸지 않아요; `agents-merge-apply` 는 실행으로 확인했고 나머지는 코드를 읽었어요): `agents-merge-apply`, `generation-apply`, `claude-md-apply`, `github-apply`, `project-ci-apply`, 그리고 `moai cc|glm` 첫 시작의 프로필 쓰기(`src/launcher_init.rs`). 루트가 HOME 이면 이들도 확인 없이 HOME 에 써요.
- `src/apply.rs` 는 SPEC-20261202-apply-recover-home 과 영수증 저장 경로 검사 작업도 고쳐요. 나중에 랜딩하는 쪽이 통합 tip 을 머지해요.
- 예전 빌드의 moai 는 확인 없이 써요.
- Windows 와 Linux 에서는 실행하지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 확인 방식은 SPEC-20261202-apply-recover-home 과 같아요: 첫 실행은 아무것도 쓰지 않고 목록과 토큰을 답하고, `--confirm-home <토큰>` 으로 다시 실행해요. | 사용자가 그 SPEC 에서 고른 방식이에요. 세 명령이 서로 다르게 묻지 않아요. | 개정 |
| D-2 | HOME 파일의 판정은 `apply-recover` 와 같은 함수를 써요. | 같은 규칙을 두 군데에 적지 않아요. | 개정 |
| D-3 | 확인은 명령 입구에 두고 라이브러리 함수는 바꾸지 않아요. | `moai cc|glm` 첫 시작과 `generation-apply` 도 같은 라이브러리 함수를 불러서, 입구가 아닌 곳에 두면 그 경로들이 아무 안내 없이 멈춰요. | 라이브러리로 옮김 |
| D-4 | 쓸 파일이 영수증뿐인 경우(계획이 `unchanged` 이거나 `conflict`)도 HOME 에서는 묻지 않고 쓰지 않아요. | 영수증도 HOME 상태 폴더에 쓰는 파일이에요. | 개정 |
| D-5 | `agents-merge-apply` 는 이 SPEC 에서 다루지 않아요(질문 Q1 의 답에 따라 바뀔 수 있어요). | 카드가 이름 붙인 세 명령만 범위예요. | 개정으로 더함 |

## Interview

- Q1: 되돌리는 명령(`agents-merge-revert`)만 묻고 그 짝인 `agents-merge-apply`(HOME 에 `CLAUDE.local.md` 를 써요)는 묻지 않아도 될까요? → A: 세 가지만(추천안, D-5). 원장 노트 12175(리더 기록)에 따르면 사용자가 '세 가지만 (추천)'을 골랐고, 합치기와 그 밖의 명령은 따로 카드로 이어요. 레인은 그 선택을 직접 보지 않았어요.
- Q2: 이 설계의 첫 번째 개정을 승인할까요? → A: 승인(추천안). 같은 노트에 따른 것이에요.

## Result

구현은 c6203d76bf 이에요. `src/apply.rs` 에 공유 함수 `confirm_home_writes` 와 `HomeAsk`(`Never`·`Ask`)를 두었고, 판정은 `apply-recover` 가 쓰는 `HomeFolders::holds` 그대로예요. 세 명령의 입구(`src/ops/`)가 `--confirm-home` 을 받아 `profile::apply_asking`, `agents::agents_apply_asking`, `agents_local_merge::revert_asking`·`picks::revert_asking` 으로 넘겨요. 라이브러리의 `apply`·`agents_apply`·`revert`, `launcher_init`, `generation-apply` 는 `Never` 라서 전과 같이 써요. 질문은 모든 이른 거절 뒤, 첫 쓰기 앞에서 해요.

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met
- AC-5: met
- AC-6: met
- AC-7: met
- AC-8: met
- AC-9: met
- AC-10: met

계획에서 달라진 점이에요.

- Scope 의 `src/profile.rs`, `src/agents.rs` 를 read-only 에서 write 로, `src/contract.rs` 를 write 에 더했어요. 요구와 AC 는 그대로이고 승인 digest 도 같아요(커밋 5f2767f389). 이른 거절이 라이브러리 함수 안에 있어서, 그 뒤에 묻는 자리가 거기뿐이에요.
- conflict 계획(D-4 와 REQ-8): 답은 전과 같은 conflict 거절이에요. 그 거절 영수증만 HOME 에서는 확인을 받은 뒤에 써요. 확인을 받을 수 없는 계획이라 HOME 에서는 거절 영수증이 남지 않아요.
- 기존 테스트 두 파일의 준비 단계를 고쳤어요(기댓값은 그대로). `tests/apply_recover_home.rs` 는 HOME 이 루트인 `project-apply` 준비에서 막힌 답의 토큰으로 확인해요. `tests/project_ci_update_cli.rs` 는 호출마다 만든 임시 HOME 을 자식 프로세스가 끝나기 전에 지워서 "알 수 없는 HOME" 이 됐는데, 끝날 때까지 두도록 고쳤어요. 둘 다 카드 세트 체크가 잡았어요.
- `src/help.rs` 의 한국어 인자 표에 세 명령의 `confirm_home` 줄을 더했어요(`help_rules` 테스트가 요구해요).
- 영수증을 이미 되돌린 `agents-merge-revert`(`state: unchanged`)는 쓰는 것이 없어서 묻지 않아요.
- pick 되돌리기의 부분 복구와, 실패한 pick apply 의 되돌림(rollback)은 다시 묻지 않아요(REQ-10). apply-recover 확인이 들어온 뒤 HOME 루트에서 rollback 의 `recover` 가 그 확인에 걸렸을 가능성은 코드만 읽었고 실행으로 재지는 않았어요.
- "HOME 을 담은 폴더"가 루트인 경우는 그 폴더 안에 쓰는 `.moai/…` 가 HOME 을 거치지 않아서 HOME 파일이 아니에요. AC-2 의 그 길은 "전처럼 쓴다" 검사(`a_project_below_home_is_written_as_before`)로 옮겼고, AC-2 는 설정 폴더와 링크로 닿는 길을 재요.
- 가드 변이: 변이 5종을 실제로 돌려 6줄을 얻었어요(`target/c667/mutants.txt`, 모두 exit 100). 변이 4(단일 되돌리기가 묻지 않는 경우)는 6개 테스트를 실패시켰지만, 그 변이 전용 줄은 필요 없어서 줄에 넣지 않았어요.

돌리지 못한 것이에요. Windows, Linux 는 not_run 이에요. `agents-merge-apply`, `generation-apply`, `claude-md-apply`, `github-apply`, `project-ci-apply`, `moai cc|glm` 첫 시작은 Risks 에 적은 대로 이 SPEC 이 바꾸지 않았어요.
