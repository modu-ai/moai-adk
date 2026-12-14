---
id: SPEC-20261214-go-state-restore-conflict
title: "go-state preview offers no apply command while a restore conflict would refuse it"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "사용자 선택(리더 채팅, 권장값대로 승인, 2026-12-14 15:18 KST; 리더 USER-DECISION 노트 15242, 결정 로그 655행)", digest: "sha256:6b3fc4c555671abd8ca24bfea1f687559c8c8c156e91a70e7cb503b86f26aa23"}
---

# go-state preview offers no apply command while a restore conflict would refuse it

## Intent

`moai go-state` 미리보기의 restores에 `conflict` 행이 있어도 적용 명령이 나와서, 사용자가 확인하고 실행하면 항상 `restore conflict … nothing written`으로 거절돼요(GitHub #3252). 거절될 명령은 내지 않아요. 보고된 경우(v4 상태줄이 다시 만든 `.moai-cli/state/github/counts.json`)는 새 파일을 두고 그대로 적용할 수 있게 해요.

## Docs

Go 3.x 프로젝트를 v4로 옮기는 사람을 위한 것이에요. 옮길 자리에 이미 파일이 있으면 미리보기가 적용 명령 대신 어느 파일끼리 겹치는지와 무엇을 옮기면 되는지를 알려 줘요. GitHub 이슈·PR 수를 담은 캐시 파일 하나는 겹쳐도 새 파일을 두고 Go 쪽 사본은 `.moai-backup/`에 남겨요.

## Interview

- none: 초안을 쓸 때까지 사용자에게 물은 것은 없어요. 선택지는 Decisions의 D-1이고 승인 때 함께 물어요.

## Non-goals

- `.moai-cli/state/github`가 폴더가 아닌 파일일 때 적용이 중간에 실패하는 문제(코드로만 읽었고 실행해 보지 않았어요. 후속 작업).
- 터미널 요약이 다른 보류(`backup_ignore`, `ignored_tracked`)에서도 적용 안내 줄을 내는 문제(후속 작업).
- `skills/moai/workflows/update.md` 문구 변경.
- `go-residue` 단계의 후보 규칙.

## Requirements

- REQ-1: When `go-state-plan` finds a restore row whose action is `conflict` or `conflict_link`, the go-state update step shall print no apply command and read `needs_decision`.
- REQ-2 (REQ-1): IF the step is held for such a row, THEN the step reason and the plan warnings shall give the number of those rows, at most 20 of them as the Go target path with the path that blocks it, and what to move away.
- REQ-3: While the go-state step is held for a restore conflict, the update plan shall print no `go-residue`, `go-mcp` or leftovers command and keep every install step `blocked`.
- REQ-4: While the plan holds a restore conflict, the terminal summary of `go-state-plan` shall print no `go-state-apply` line.
- REQ-5: When the untracked Go file `state/github/counts.json` meets a regular file at `.moai-cli/state/github/counts.json`, `go-state-plan` shall give its restore row the action `skipped_existing` with a reason that says the newer file is kept and the Go copy stays in the backup.
- REQ-6 (REQ-5): IF the Go file is tracked by git, the blocking path is not a regular file or a path component is a link, THEN `go-state-plan` shall keep the `conflict` or `conflict_link` action.

## Acceptance

- AC-1 (REQ-1, REQ-2): with a user file on both sides the step is `needs_decision` with no apply command, its reason and warnings name both paths, an apply with that plan digest is still refused with the tree unchanged, and after the Go copy is moved away the next preview prints a command that succeeds · verify: `cargo nextest run --offline --locked --test update_end_to_end_cli -E 'test(restore_conflict_)'`
- AC-2 (REQ-1, REQ-2): a linked path component gives the same hold and names the link · verify: `cargo nextest run --offline --locked --test update_end_to_end_cli -E 'test(restore_conflict_)'`
- AC-3 (REQ-1): the preview with the local settings pick prints no command while a conflict stands · verify: `cargo nextest run --offline --locked --test update_end_to_end_cli -E 'test(restore_conflict_)'`
- AC-4 (REQ-3): while held, `go-residue` prints no command and the install steps read `blocked` · verify: `cargo nextest run --offline --locked --test update_end_to_end_cli -E 'test(restore_conflict_)'`
- AC-5 (REQ-5, REQ-6): in the reported `counts.json` case the preview offers the command, the apply exits 0, `.moai/state/github/counts.json` holds the newer bytes and the Go bytes stay in `.moai-backup/`; a tracked Go copy stays `conflict` · verify: `cargo nextest run --offline --locked --test update_end_to_end_cli -E 'test(restore_conflict_)'`
- AC-6 (REQ-4): the terminal summary prints no apply line for a plan with a conflict row and still prints it without one · verify: `cargo nextest run --offline --locked --lib -E 'test(restore_conflict_)'`
- AC-7 (REQ-1): the existing go-state, update and summary tests pass · verify: `cargo nextest run --offline --locked --test go_state_cli --test update_end_to_end_cli --test project_update_plan_cli --test project_update_files_match_apply --test path_root_direct_sites --test claude_md_layout_scan --test ui_summary_terminal_cli`

## Scope

- write: `.moai/specs/SPEC-20261214-go-state-restore-conflict/spec.md`
- write: `src/go_state.rs`
- write: `src/project_update.rs`
- write: `src/ui_summary.rs`
- write: `tests/update_end_to_end_cli.rs`
- read-only: `tests/go_state_cli.rs`, `src/statusline/counts.rs`, `src/state_root.rs`
- forbidden: 적용·revert·영수증 동작 변경, 있는 파일 덮어쓰기나 삭제, 보고된 캐시 파일 하나 말고 다른 파일을 자동으로 건너뛰기, `src/go_residue*.rs`, 사용자 실제 HOME과 실제 프로젝트(테스트는 일회용 저장소), `CLAUDE.md`

## Plan

1. RED: `restore_conflict_` 테스트(AC-1~AC-6)를 일회용 저장소로 쓰고 실패를 기록해요.
2. `src/go_state.rs`: 충돌 사유를 만드는 함수와 경고, 캐시 파일 한 개의 `skipped_existing` 판정을 더해요.
3. `src/project_update.rs`: go-state 단계를 보류하고, 보류 중에는 뒤 단계의 명령도 내지 않아요.
4. `src/ui_summary.rs`: 충돌이 있으면 적용 안내 줄을 내지 않아요.
5. 카드 체크와 guard mutant를 돌려요.

## Risks

- apply는 지금처럼 `conflict` 행이 있으면 아무것도 쓰지 않아요. 미리보기 쪽이 틀려도 파일은 바뀌지 않아요.
- 같은 파일(`src/go_state.rs`, `src/project_update.rs`)을 추적 템플릿 보존 작업(SPEC-20261214-go-residue-tracked-kept)도 고쳐요. 고치는 위치는 달라요. 랜딩 순서는 리더가 정해요.
- 이 변경은 `SPEC-20261214-go-state-tracked-restores` 위에서 만들어요. 그 변경을 먼저 랜딩해요.
- Linux·Windows 실행은 로컬에서 확인하지 않아요.

## Result

구현 커밋 `5ed806201e`(승인 SPEC 위). 구현 에이전트가 측정한 값이에요.

- RED: `restore_conflict_` 통합 테스트 7개와 `ui_summary` 단위 테스트 1개가 제품 수정 전에 모두 실패했어요(종료 코드 100).
- AC-1: `cargo nextest run --offline --locked --test update_end_to_end_cli -E 'test(restore_conflict_)'` 7 통과, 종료 코드 0(AC-1~AC-5가 같은 명령이에요).
- AC-2: 같은 명령에서 링크 경로 테스트가 통과했어요.
- AC-3: 같은 명령에서 로컬 설정 선택 경로 테스트가 통과했어요.
- AC-4: 같은 명령에서 뒤 단계 명령 보류 테스트가 통과했어요.
- AC-5: 같은 명령에서 `counts.json` 건너뛰기와 추적 파일 충돌 유지 테스트가 통과했어요.
- AC-6: `cargo nextest run --offline --locked --lib -E 'test(restore_conflict_)'` 1 통과, 종료 코드 0.
- AC-7: SPEC에 적힌 묶음 명령 243 통과, 종료 코드 0(최종 트리에서 다시 확인했어요).
- `cargo fmt --all`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `git diff --check` 모두 종료 코드 0이에요.
- guard mutant 9개를 하나씩 넣어 모두 새 테스트가 잡았어요(종료 코드 100). 대상은 단계 보류, 경고 추가, 링크 문구, 20개 상한, `others_pending`, 요약 줄 억제, `skipped_existing`의 세 조건(추적 여부·일반 파일·파일 이름)이에요.
- 적용·되돌리기·영수증 코드는 바꾸지 않았어요. Linux·Windows는 확인하지 않았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 충돌이 있으면 적용 명령을 내지 않고, 다시 만들어지는 캐시 `state/github/counts.json` 하나는 새 파일을 두고 건너뛰어요. | v4 상태줄이 이 파일을 다시 만들기 때문에, 막기만 하면 옮기는 사람이 매번 손으로 파일을 치워야 해요. Go 사본은 백업에 남아 지워지는 것이 없어요. | 대안: 건너뛰지 않고 명령 보류만 해요(REQ-5·REQ-6·AC-5가 빠지고 다시 승인해요) |
| D-2 | 보류한 단계의 상태는 `blocked`가 아니라 `needs_decision`이에요. | `blocked`면 옮기지 않은 프로젝트에 설치 단계가 진행돼요. 기존 보류 두 가지와 같은 방식이에요. | 후속 변경 |
| D-3 | 안내는 미리보기의 사유와 경고로만 하고 `update.md`는 고치지 않아요. | 세션은 경고를 이미 읽어 줘요. 그 파일은 다른 작업이 고치는 중이에요. | 후속 변경 |
