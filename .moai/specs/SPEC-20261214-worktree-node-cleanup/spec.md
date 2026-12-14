---
id: SPEC-20261214-worktree-node-cleanup
title: "Reclaim a rebuildable node_modules of a merged idle worktree"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "권장값대로 승인 (리더 노트 15240, 결정 로그 2026-12-14 15:16 KST)", digest: "sha256:c53754757b4b03194d5ceccf55766fc542c3db746908daf426f0a60e211a6ae0"}
---

# 머지되고 쉬는 워크트리의 다시 설치할 수 있는 node_modules 회수

## Intent

Node 프로젝트에서는 끝난 워크트리가 정리되지 않고 쌓여요(modu-ai/moai-adk#3256: 37개, 약 36 GB). 자동 비우기는 Cargo `target/`만 보고, 삭제는 `node_modules/` 안의 파일이 20,000개를 넘어 `file_census_unknown`이 되거나 `install_folder`로 건너뛰어요. lockfile이 추적되어 다시 설치할 수 있고 다른 파일이 없을 때만 회수해요.

이 SPEC의 승인은 리더 결정 6895403187(B, 설치 폴더는 남기고 삭제는 사용자 몫)에 대한 사용자의 답이에요. `.claude/worktrees/` 바로 아래 워크트리의 자동 비우기와 `worktree-remove-plan`에서만 그 결정과 SPEC-20261201 D-4·SPEC-20261211 REQ-4의 `install_folder` 항목을 바꿔요.

## Docs

`worktree-gc` 자동 비우기가 조건을 채운 `node_modules/`를 지우고, `worktree-remove-plan`은 그런 워크트리를 `rebuildable_install`(회수 용량 추정치)과 함께 `remove` 후보로 내요. 지운 뒤에는 `npm ci` 같은 설치 명령으로 다시 만들어요. 패키지 안을 손으로 고치고 patch 파일로 옮기지 않은 내용은 되살아나지 않아요.

## Non-goals

- 카드 랜딩·verdict가 자기 워크트리를 지우는 경로, `.claude/worktrees/` 밖의 워크트리, `optimize`, `hygiene`는 바꾸지 않아요.
- 하위 패키지의 `node_modules/`, `.venv`, `vendor` 같은 다른 설치 폴더는 다루지 않아요(있으면 지금처럼 남겨요).
- 자기 커밋이 없는 detached 리뷰 워크트리를 자동 비우기 대상으로 넓히지 않아요.
- 릴리스, 태그, 푸시.

## Requirements

- REQ-1: The plan shall treat a top-level `node_modules` as rebuildable only when it is a real folder, one root lockfile (`package-lock.json`, `npm-shrinkwrap.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lock`, `bun.lockb`) is tracked, and git tracks no path under `node_modules`.
- REQ-2: The plan shall treat the folder as not rebuildable when its walk meets a `.git` entry, a socket or FIFO, a folder it cannot read, a mount point or another device, or runs out of the time budget.
- REQ-3: The plan shall treat the folder as not rebuildable when its top level holds anything other than package folders (a `package.json` inside), `@scope` folders, dot folders, links and the package managers' own files (`.package-lock.json`, `.modules.yaml`, `.yarn-integrity`, `.yarn-state.yml`, `.pnpm-workspace-state.json`, `.pnpm-workspace-state-v1.json`).
- REQ-4: When the automatic trim judges a place worktree that passes every trim guard and holds no untracked file and no kept ignored entry outside a rebuildable `node_modules`, the plan shall list `node_modules` in `trim_paths`.
- REQ-5 (REQ-4): IF another file exists or the folder is not rebuildable, THEN the plan shall leave `node_modules` out of `trim_paths`.
- REQ-6: When `worktree-remove-plan` finds a rebuildable `node_modules` and no other blocking reason, the plan shall list the worktree as `remove` with `rebuildable_install` naming the estimated bytes.
- REQ-7 (REQ-6): IF the folder is not rebuildable, THEN the plan shall keep today's skip.
- REQ-8: The plan shall count the newest modification time inside the folder toward the recent window.
- REQ-9: When apply acts on a worktree whose plan listed the folder, the apply shall check REQ-1 to REQ-4 and the folder's entry count and newest modification time again right before the delete.
- REQ-10 (REQ-9): IF that check fails or a value differs from the plan, THEN the apply shall refuse the entry and delete nothing of it.
- REQ-11: The apply shall delete `node_modules` without following any link (Windows junctions included) before it runs `git worktree remove` without `--force`.
- REQ-12: The landing removal, worktrees outside the place, `optimize` and `hygiene` shall keep today's decision for an install folder.

## Acceptance

- AC-1 (REQ-1, REQ-4, REQ-5): 머지·유휴이고 lockfile이 추적되며 다른 파일이 없는 워크트리는 `node_modules/`(파일 20,000개 초과 포함)만 비워지고 워크트리와 추적 파일은 남아요. lockfile이 없거나 미추적이거나 다른 파일이 있으면 그대로예요 · verify: `cargo nextest run --locked --offline --test worktree_node_cleanup_cli`
- AC-2 (REQ-6, REQ-7): `worktree-remove-plan`이 용량과 함께 `remove`로 답하고 apply가 워크트리를 지워요(브랜치는 남아요). 조건이 안 맞으면 지금처럼 skip이에요 · verify: `cargo nextest run --locked --offline --test worktree_node_cleanup_cli`
- AC-3 (REQ-1, REQ-2, REQ-3): 추적 파일, `.git`, 특수 파일, 읽을 수 없는 폴더, 최상단의 낯선 파일(`.env`, 메모)이 있으면 남겨요 · verify: `cargo nextest run --locked --offline --test worktree_node_cleanup_cli`
- AC-4 (REQ-8, REQ-9, REQ-10): 안쪽 최근 변경은 건너뛰고, 계획 뒤에 바뀌면 apply가 거절하고 아무것도 지우지 않아요 · verify: `cargo nextest run --locked --offline --test worktree_node_cleanup_cli`
- AC-5 (REQ-11): `node_modules` 안팎의 링크가 가리키는 워크트리 밖 파일은 지운 뒤에도 남고, 링크인 `node_modules`는 손대지 않아요 · verify: `cargo nextest run --locked --offline --test worktree_node_cleanup_cli`
- AC-6 (REQ-12): 기존 판정 테스트가 단언 변경 없이 통과해요 · verify: `cargo nextest run --locked --offline --test worktree_gc_install_dir --test worktree_landing_remove --test worktree_remove_confirm --test worktree_gc --test worktree_gc_apply --test worktree_gc_claude_place`

## Scope

- write: `src/worktree_gc.rs`
- write: `src/worktree_cleanup.rs` (주석)
- write: `src/ops/worktree_gc_plan.rs`, `src/ops/worktree_gc_apply.rs`, `src/ops/worktree_remove_plan.rs`, `src/ops/worktree_remove_apply.rs` (도움말)
- write: `tests/worktree_node_cleanup_cli.rs`
- write: `skills/moai/references/internal/build-slots.md`, `docs-site/src/content/docs/setup/worktrees.md`와 `ko`·`ja`·`zh`의 같은 페이지

## Interview

- Q1: D-1·D-2를 권장값으로 쓴 이 SPEC 1판을 승인할까요? → A: 권장값대로 승인(2026-12-14 15:16 KST, 사용자. 리더 노트 15240, 결정 로그 같은 시각 행).

## Decisions

승인 때 사용자가 정해요. 아래는 이 SPEC이 쓴 권장값이고, 다른 선택이면 SPEC을 고쳐 다시 승인받아요.

| ID | 질문 | 이 SPEC의 값 | 다른 선택 |
| --- | --- | --- | --- |
| D-1 | 어디까지 지우나 | 자동 비우기(`card land`·`card verdict` 뒤, 묻지 않음)와 확인하는 `remove` 둘 다 | 확인하는 `remove`만 / 지금처럼 남김 |
| D-2 | `node_modules` 안의 낯선 파일 | 최상단에 있으면 남김(REQ-3) | 무엇이 있든 지움 |

## Risks

- 용량은 추정 상한이에요. pnpm·bun의 하드링크는 저장소에 남아요.
- 패키지 폴더 안에 손으로 넣은 파일과 수정은 구별할 수 없어 함께 지워져요.
- 최상단 lockfile이 `package.json`과 맞는지, 설치가 그 lockfile에서 나왔는지는 확인하지 않아요.
- 프로세스와 열린 파일 확인은 `target/`과 같아요. 다른 사용자나 컨테이너의 프로세스는 보이지 않아요.
- Windows 동작은 CI에서만 확인해요. 이 Mac에서는 `not_run`이에요.

## Plan

1. 실패하는 테스트를 `tests/worktree_node_cleanup_cli.rs`에 먼저 써요.
2. `src/worktree_gc.rs`에 재설치 가능 판정(개수·최신 시각 포함)을 두고, 계획과 적용이 같은 함수를 써요.
3. census는 판정을 통과한 `node_modules/`만 한 덩어리로 건너뛰어요.
4. 문서와 도움말을 맞추고, 버릴 저장소에서 비우기와 삭제를 실제로 돌려 READY에 적어요.

## Result

바뀐 것: `src/worktree_gc.rs`(재설치 가능 판정과 계획·적용 공용 함수, 단위 테스트 6개), `src/worktree_cleanup.rs`(주석), `src/ops/worktree_gc_plan.rs`·`worktree_gc_apply.rs`·`worktree_remove_plan.rs`·`worktree_remove_apply.rs`(도움말), `tests/worktree_node_cleanup_cli.rs`(13개), 그리고 `skills/moai/references/internal/build-slots.md`와 docs-site `setup/worktrees.md`의 en·ko·ja·zh 4쪽이에요.

- AC-1: met — `cargo nextest run --locked --offline --test worktree_node_cleanup_cli` 13개 통과. 머지·유휴이고 lockfile이 추적되며 다른 파일이 없는 워크트리는 `node_modules/`만 비워지고 워크트리와 추적 파일은 남아요. lockfile이 없거나 미추적이거나 다른 파일이 있으면 그대로예요.
- AC-2: met — 같은 명령. `worktree-remove-plan`이 `rebuildable_install`(용량)과 함께 `remove`로 답하고, apply가 워크트리를 지우며 브랜치는 남아요. 조건이 안 맞으면 지금처럼 skip이에요.
- AC-3: met — 같은 명령. 추적 파일, `.git`, 특수 파일, 읽을 수 없는 폴더, 최상단의 낯선 파일이 있으면 남겨요.
- AC-4: met — 같은 명령. 안쪽 최근 변경은 건너뛰고, 계획 뒤에 바뀌면 apply가 거절하고 아무것도 지우지 않아요.
- AC-5: met — 같은 명령. `node_modules` 안팎의 링크가 가리키는 워크트리 밖 파일은 지운 뒤에도 남고, 링크인 `node_modules`는 손대지 않아요.
- AC-6: met — 기존 모듈(`worktree_gc_install_dir`, `worktree_landing_remove`, `worktree_remove_confirm`, `worktree_gc`, `worktree_gc_apply`, `worktree_gc_claude_place`, `worktree_gc_moai_evidence`)과 lib `worktree_gc`를 함께 돌려 187개 중 187개가 통과했어요. 단언은 바꾸지 않았어요.

그 밖의 확인: `cargo clippy -D warnings`와 `cargo fmt --check` 둘 다 exit 0이에요. 가드 뮤턴트 18개를 하나씩 넣어 모두 테스트가 잡았어요(killed).

버릴 저장소에서 실제로 돌린 결과: 비우기가 워크트리를 남기고 `node_modules`만 지웠고, 워크트리 밖을 가리키던 링크의 대상은 그대로 남았어요. 낡은 plan으로 apply를 하면 아무것도 쓰지 않고 거절했어요. 제거 미리보기가 용량을 `rebuildable_install`로 나열했고 apply가 워크트리를 지웠으며 브랜치는 남았어요. 최상단에 낯선 파일이 하나 있으면 `node_modules`를 남겼어요.

SPEC 본문과 다른 점 둘: `rebuildable_install` 항목에는 용량 외에 `entries`(항목 수)와 `newest_mtime_ns`(가장 최근 변경 시각)도 실려요(REQ-9가 다시 비교하는 값이에요). Windows에서는 마운트 지점이 재해석 지점(reparse point)이라 링크로 다뤄요.

not_run: Windows의 junction 처리, `node_modules` 아래 실제 Linux 마운트 지점(macOS에서는 mountinfo 파서 테스트만 돌았어요).

한계: 자기 커밋이 없는 detached 리뷰 워크트리는 자동으로 비우지 않아요. 패키지 폴더 안에서 손으로 고친 내용은 삭제와 함께 사라져요. 용량은 추정치예요.
