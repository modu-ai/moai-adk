---
id: SPEC-20261204-land-keep-untracked
title: "Landings keep untracked files alive in the checked-out integration worktree"
status: approved
revision: 1
created: 2026-12-04
approval: {by: user, at: 2026-12-04, basis: "승인 (추천)", digest: "sha256:26c94e5ac712242f127936bccae85c742f9c238d73d0c0bada12da2ec0ee4569"}
---

# Landings keep untracked files alive in the checked-out integration worktree

## Intent

`card land`가 통합 브랜치를 옮긴 뒤 체크아웃된 작업 트리를 따라가는 follow(`git read-tree -m -u`)가, 그 커밋에서 추적에서 빠진 파일을 디스크에서 지웠습니다(2026-12-04 프라이머리의 docs/ 349개 손실). 이 변경은 그 파일들을 랜딩 뒤에도 디스크에 남게 하고, 남을 것을 보장할 수 없으면 랜딩을 거부합니다.

## Docs

랜딩이 어떤 파일을 추적에서 빼는 커밋을 통합 브랜치에 합칠 때, 그 브랜치를 체크아웃한 작업 트리의 해당 파일은 이제 지워지지 않습니다. 파일은 디스크에 그대로 남고(내용은 이동 전 팁의 것), git 상태에서는 추적되지 않는 파일로 보입니다. 예: `docs/`를 추적에서 빼는 커밋을 랜딩하면 `docs/`의 파일들이 작업 트리에 남아 있어, 따로 보관 폴더로 옮기거나 다시 추적할지 사용자가 정할 수 있습니다. 이 개념은 [Agentic Git Flow](/concepts/agentic-git-flow/)의 랜딩 절과 [Go 세대에서 옮기기](/start/migrate-from-go/)의 "작업 트리는 모든 파일을 지킨다"는 약속과 이어집니다. 랜딩이 이 보장을 할 수 없는 상황(스냅샷 실패, 검증 실패)이면 랜딩은 그대로 거부되고 아무것도 바뀌지 않습니다.

## Interview

카드 본문의 할 일과 사용자 승인에서 물었고 답한 선택입니다:

- Q1: 보존 방식은 무엇으로? 작업 트리를 건드리지 않고 ref만 옮기는 방법과, 이동 전에 빠지는 파일을 스냅샷으로 지켰다 복원하는 방법이 있습니다. → A: 후자를 카드 본문이 예로 들었고, 사용자가 승인(추천)으로 골랐습니다. follow 계약(SPEC-20261125)은 유지됩니다.
- Q2: 보장할 수 없을 때 랜딩은 어떻게 하나? → A: 브랜치를 옮기기 전에 거부하고 아무것도 바꾸지 않으며, 잃었을 경로를 이름 댑니다(카드 본문 할 일 2).
- Q3: 검증 범위는 `card land`와 `card land-batch` 중 어느 경로? → A: 두 경로 모두 임시 저장소 Rust 테스트로 고정합니다(카드 본문 할 일 3).
- Q4: 같은 결함을 사용자 프로젝트가 맞을 수 있는데 릴리스 노트는? → A: 랜딩 노트에 복구 문장을 적어 릴리스 PR 본문에 옮깁니다(카드 본문 할 일 4).

## Requirements

- REQ-1: When a landing of `card land` or `card land-batch` moves the integration branch that a worktree has checked out and the move untracks paths (each present in the old tip's tree, absent from the new tree, and clean in that worktree), the follow step shall leave every such file on disk after the update with the old tip's content as an untracked file.
- REQ-2 (REQ-1): IF the follow cannot secure those files (the pre-move snapshot or the post-update verification fails), THEN the landing shall refuse before moving the branch and leave the repository unchanged.
- REQ-3: The refusal of REQ-2 shall name the untracked paths it would have lost, up to the answer's listing limit.
- REQ-4: The follow of a move that untracked paths shall verify after the update that every such file is on disk and report the outcome in the answer's `worktree_follow` value.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4): a temp-repo fixture whose integration branch is checked out in a second worktree lands a head that untracks files with `card land`; after the landing every untracked file exists on disk with its old content, and a broken follow (snapshot made impossible) refuses the landing with the paths named · verify: `cargo test --offline --locked --test land_keep_untracked_files`
- AC-2 (REQ-1): the same fixture lands through `card land-batch`; after the batch every untracked file exists on disk with its old content · verify: `cargo test --offline --locked --test land_keep_untracked_files`

## Scope

- write: `src/card/follow.rs`
- write: `src/card/land.rs`
- write: `src/card/land/batch.rs`
- write: `src/card/land/sync.rs`
- write: `tests/land_keep_untracked_files.rs`
- write: `.moai/specs/SPEC-20261204-land-keep-untracked/`

## Plan

1. follow의 plan 단계에서 이동이 untrack하는 경로를 계산합니다: 이전 팁과 새 트리의 차집합에서, 작업 트리에 로컬 수정이 없는 경로만 고릅니다(수정이 있는 경로는 SPEC-20261125의 기존 보호가 그대로 유지합니다).
2. apply 전에 각 경로의 이동 시점 바이트를 확보합니다(객체에서 읽기). 확보에 실패하면 REQ-2로 브랜치 이동 전에 거부하고 아무것도 바꾸지 않습니다.
3. read-tree 뒤에 경로별 존재를 검증하고, 빠진 파일을 확보해 둔 바이트로 되살립니다. 결과(untracked 경로 수, 복원 여부)를 응답의 `worktree_follow`에 기록합니다(REQ-4).
4. `card land`와 `card land-batch` 두 경로를 임시 저장소 fixture로 검증합니다: 통합 브랜치를 체크아웃한 둘째 작업 트리에서 untrack head를 랜딩하고 파일 생존을 단언합니다(AC-1, AC-2).
5. 릴리스 노트 문장("이 결함으로 이미 지워진 파일은 랜딩 전 팁에서 `git archive <tip> <경로>`로 되살릴 수 있습니다")을 이 카드의 랜딩 노트에 적어 리더가 릴리스 PR 본문에 옮기게 합니다.

## Non-goals

- follow의 나머지 계약(SPEC-20261125-land-checked-out-branch)은 그대로입니다. 로컬 수정 보호, 무시 파일 덮어씀 창(기존 Risks)은 이 변경이 다루지 않습니다.
- 랜딩 거부 사유 중 untrack과 무관한 것들은 이 변경이 다루지 않습니다.

## Risks

- read-tree의 무시 파일 덮어씀 창(SPEC-20261125 Risks)은 이 변경으로도 남습니다. untrack 보존은 같은 밀리초 창의 영향을 받을 수 있어, apply 후 존재 검증과 복원(REQ-4)을 방어선으로 둡니다.
- untrack 경로가 매우 많으면 경로 목록과 응답 나열이 커집니다. 응답 나열은 기존 LISTED 상한을 따르고, 복원은 디스크 스냅샷이 아니라 git 객체에서의 재독으로 구현해 메모리 상한을 피합니다.
- 두 작업 트리가 같은 브랜치를 체크아웃하는 배치는 드물지만, follow 대상을 찾는 기준(브랜치당 하나)이 여러 작업 트리를 만나면 첫 작업 트리만 따라갑니다. 이는 SPEC-20261125의 기존 동작과 같고 이 변경이 넓히지 않습니다.
