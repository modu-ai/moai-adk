---
id: SPEC-20261214-go-residue-tracked-kept
title: "go-residue가 git이 추적하는 파일을 옮기지 않아요"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "사용자 선택(리더 채팅, 권장값대로 D-1·D-2·D-3 승인, 2026-12-14 15:12 KST; 리더 USER-DECISION 노트 15238, 결정 로그 653행)", digest: "sha256:526a649af9f725a274b7d8d756824b94e47e6af95b304b1838b738e4c2c6be70"}
---

# go-residue가 git이 추적하는 파일을 옮기지 않아요

## Intent

`moai go-residue-apply --bundle proven`은 Go 세대가 남긴 파일을 `.moai/backups/`로 옮겨요. 지금은 git이 추적하는 파일(`status_line.sh`, `.claude/` 아래 템플릿 등)도 옮겨서 작업 트리에서 지워지고 git에 삭제로 보여요. GitHub #3254와 같은 종류의 사용자 데이터 손실이에요. 추적 파일은 옮기지 않고, 추적 여부를 확인할 수 없으면 아무 Go 파일도 옮기지 않아요. go-state의 추적 파일 보호(`SPEC-20261214-go-state-tracked-restores`)에서 리뷰가 짚은 두 가지(인덱스의 대소문자, 저장소의 `core.fsmonitor` 프로그램 실행)도 함께 고쳐요.

이 SPEC은 `SPEC-20261125-go-residue-apply`의 REQ-12(추적 파일을 옮기고 알려 줌)를 대신해요. 증명 방식, 묶음, 영수증, 되돌리기는 그대로예요.

## Docs

Go 3.x 프로젝트를 v4로 옮기는 사람을 위한 것이에요. git에 커밋한 Go 템플릿은 정리 단계를 실행해도 제자리에 남고, 미리보기가 "추적 중이라 남겨 둠"으로 이름과 수를 보여 줘요. 지우고 싶으면 `git rm <경로>`로 직접 지워요. 커밋하지 않은 Go 파일은 전처럼 백업으로 옮겨져요.

## Interview

- none: 초안을 쓸 때까지 사용자에게 물은 것은 없어요. 선택지는 Decisions에 있고 승인 때 함께 물었어요.

## Non-goals

- 추적 파일을 옮기는 선택지(`--pick` 포함).
- `leftovers` 단계와 `claude-md` 단계가 옮기는 파일.
- 바깥 저장소가 추적하지만 프로젝트에 자기 `.git`이 따로 있는 경우.
- git 저장소가 아닌 프로젝트의 동작 변경.

## Requirements

- REQ-1: The go-residue survey shall give every `go_same` or `go_changed` file that git tracks the action `keep`, so that no bundle and no `--pick` of `go-residue-apply` moves it.
- REQ-2: The go-residue step shall give the number of Go files it keeps because git tracks them, with at most 20 of their paths, in its reason and preview.
- REQ-3: IF the project or a folder above it holds a `.git` entry and the tracked list cannot be read, THEN the go-residue survey shall keep every `go_same` and `go_changed` file and name the git index under `unread_readers`.
- REQ-4: The go-residue survey shall count a file as tracked when its path or a folder above it inside the project matches a tracked entry without regard to letter case, or when a folder between the project and the file holds a `.git` entry.
- REQ-5: The go-residue and go-state tracked lists shall be read without running the program the repository configures as `core.fsmonitor`.
- REQ-6: The go-state tracked list shall include the files whose index path spells `.moai` in any letter case.

## Acceptance

- AC-1 (REQ-1, REQ-2): in a throwaway git repository with committed Go files (`.moai/status_line.sh`, a `.claude/` template, one changed file) beside uncommitted Go files, `--bundle proven` moves only the uncommitted ones, `git status --porcelain` shows no deletion, every committed file has the same bytes, the preview gives the kept names and count, and `--pick` of the committed changed file is refused · verify: `cargo nextest run --offline --locked --test project_update_go_residue_cli -E 'test(tracked_kept_)'`
- AC-2 (REQ-3, REQ-4): an unreadable git index moves nothing and is named; a file under a nested repository, and a file whose index path differs only in letter case, stay · verify: `cargo nextest run --offline --locked --test project_update_go_residue_cli -E 'test(tracked_kept_)'`
- AC-3 (REQ-5): with a `core.fsmonitor` program that writes a marker file, the go-residue preview and the go-state preview leave no marker · verify: `cargo nextest run --offline --locked --test project_update_go_residue_cli --test go_state_cli -E 'test(tracked_kept_)'`
- AC-4 (REQ-6): a committed file indexed as `.MoAI/…` is restored or holds the `.moai` folder, never deleted by the go-state apply · verify: `cargo nextest run --offline --locked --test go_state_cli -E 'test(tracked_kept_)'`
- AC-5 (REQ-1): the existing go-residue, go-state and update tests pass · verify: `cargo nextest run --offline --locked --test project_update_go_residue_cli --test go_state_cli --test update_end_to_end_cli --test project_update_plan_cli`

## Scope

- write: `.moai/specs/SPEC-20261214-go-residue-tracked-kept/spec.md`
- write: `src/go_residue.rs`
- write: `src/go_residue_apply.rs`
- write: `src/project_update.rs`
- write: `src/go_state.rs` (추적 목록을 읽는 git 호출만, go-state 추적 파일 보호가 랜딩한 뒤)
- write: `tests/project_update_go_residue_cli.rs`
- write: `tests/go_state_cli.rs`
- write: `tests/project_update_files_match_apply.rs` (미리보기 픽스처를 추적하지 않는 파일로 바꾸는 한 곳)
- write: `skills/moai/workflows/update.md`
- read-only: `src/go_residue/readers.rs`, `src/identity.rs`, `src/program.rs`
- forbidden: 파일 삭제, 비밀 이름 파일 열기, 영수증 형식 변경, 사용자 실제 HOME과 실제 프로젝트(테스트는 일회용 저장소), `CLAUDE.md`

## Plan

1. RED: `tracked_kept_` 테스트(AC-1~AC-4)를 일회용 저장소로 쓰고 실패를 기록해요.
2. `src/go_residue.rs`: 추적 목록을 읽는 함수를 실패-닫힘(fail-closed)으로 바꾸고, 추적 파일을 `keep`으로 두고, 남긴 이름과 수를 미리보기에 넣어요. `src/go_residue_apply.rs`의 추적 파일 이동 경고를 지워요.
3. `src/project_update.rs`의 단계 사유와 `update.md` 설명을 맞춰요. 추적 파일을 옮기는 것을 전제한 기존 픽스처는 추적하지 않는 파일로 바꿔요.
4. `src/go_state.rs`의 `ls-files`에 `-c core.fsmonitor=false`와 대소문자 무시를 넣어요.
5. 관련 테스트, guard mutant, 일회용 저장소에서 위험 경로를 실제로 실행하고 GitHub 카드 체크를 돌려요.

## Risks

- 판정이 애매하면 파일을 남기는 쪽으로 틀려요. 남은 Go 템플릿은 `.claude/`에 있으면 Claude Code가 계속 읽어요. 미리보기가 이름을 보여 주므로 사용자가 지울 수 있어요.
- macOS에서 git이 돌려주는 파일 이름과 매니페스트의 유니코드 정규화가 다르면 추적으로 못 볼 수 있어요. Go 템플릿 이름은 ASCII예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 추적 중인 Go 파일은 어느 묶음으로도, `--pick`으로도 옮기지 않아요. | 작업 카드의 기대 동작. 커밋한 파일은 사용자가 git으로 지울 수 있고 잘못 옮기면 작업 트리에서 사라져요. | 대안: `--pick`으로 이름을 지정하면 옮겨요 |
| D-2 | 추적 목록을 읽지 못하면 Go 파일을 하나도 옮기지 않아요. | 지금은 빈 목록으로 보고 옮겨요. 지우는 쪽으로 틀리면 안 돼요. | 대안: 그 항목만 사용자에게 물어요 |
| D-3 | 리뷰 후속 두 가지(대소문자, `core.fsmonitor`)를 go-state에도 적용해요. | 리더 노트 15221. 고치는 곳이 같은 git 호출이에요. | 후속 카드로 나눠요 |

## Result

구현 헤드의 결과예요. 모든 명령은 이 워크트리에서 `moai heavy-slot-acquire --name agent-thomas -- …` 안에서 실행했어요.

- AC-1·AC-2: `cargo nextest run --offline --locked --test project_update_go_residue_cli -E 'test(tracked_kept_)'` exit 0, 8 passed.
- AC-3: `… --test project_update_go_residue_cli --test go_state_cli -E 'test(tracked_kept_)'` exit 0, 10 passed. go-residue 미리보기·적용과 go-state 계획·적용 모두 `core.fsmonitor` 프로그램이 남긴 표시 파일이 없어요.
- AC-4: `… --test go_state_cli -E 'test(tracked_kept_)'` exit 0, 2 passed.
- AC-5: `… --test project_update_go_residue_cli --test go_state_cli --test update_end_to_end_cli --test project_update_plan_cli` exit 0, 216 passed.
- 위험 경로: `tracked_kept_committed_go_files_stay_and_only_uncommitted_ones_move`가 실제 바이너리로 일회용 git 저장소에서 커밋한 `status_line.sh`·`user.yaml`·`plan.md`와 커밋하지 않은 정책 파일을 함께 두고 적용해요. 커밋한 파일은 같은 바이트로 제자리에 남고, 커밋하지 않은 두 파일만 옮겨지고, `git status --porcelain`에 삭제가 없어요.
- guard mutant 4개가 모두 exit 100으로 잡혀요: pathspec의 `:(icase)` 제거, 접두어 비교를 대소문자 구분으로 되돌림, `git_in`의 `-c core.fsmonitor=false` 제거, `git_states`의 같은 플래그 제거. go-residue 쪽 두 개(git 실패를 빈 목록으로 보기, `item.tracked`를 `keep` 조건에서 빼기)도 exit 100이에요.
- 바뀐 동작 둘: `owned_elsewhere`였던 추적 파일(예: 추적 중인 `CLAUDE.md`)도 이제 `keep`이고 `kept_tracked`에 세어요. 읽는 중이라 `go_in_use`인 추적 파일은 `kept_tracked`에 세지 않아요.
- 이 변경이 하지 않은 것: `leftovers`·`claude-md` 단계의 git 호출, Windows·Linux 실행(맥 픽스처만).
