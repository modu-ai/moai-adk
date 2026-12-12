---
id: SPEC-20261205-hook-worktree-nesting
title: "훅이 워크트리 안이나 target/ 아래에 만드는 raw git worktree add를 거절해요"
status: approved
revision: 3
created: 2026-12-05
branch: spec/hook-worktree-nesting-20261205
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 13684와 결정 로그 117: 사용자가 '승인, 기본값 4개'를 골랐어요. 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 같은 head 24ce007c27에서 `moai spec show`로 같은 값을 읽어 확인하고 옮겨 적었어요.", digest: "sha256:ab25e17c9c761f3fcaf042ea28f35af6bb8e8f43dc065309afef2ef58482daf6"}
---

# 훅이 워크트리 안이나 target/ 아래에 만드는 raw git worktree add를 거절해요

## Intent

레인과 리더가 직접 실행한 raw `git worktree add`가 워크트리 안이나 빌드 폴더 안에 워크트리를 만들어, 2026-12-05 측정에서 중첩 93개가 남았어요. 키트의 명령(`moai worktree-new`, 랜딩의 임시 워크트리)은 `moai` 프로세스가 git을 직접 실행해서 훅을 지나지 않아요. 그래서 PreToolUse 가드가 raw 명령의 중첩만 거절하고 대신 쓸 명령을 알려 줘요. 사용자는 2026-12-05에 개정 2의 이 방향을 승인했어요. 개정 3은 방향을 바꾸지 않고, 그 뒤 드러난 것을 반영해요: 배포되는 리뷰 절차가 카드 워크트리 안에 리뷰 워크트리를 만들게 하는 점, 버려도 되는 저장소의 위험 경로 실측이 `target/` 아래에서 도는 점, 거절 문구의 형식, 그리고 지금 도구가 개정 2의 승인 digest를 인정하지 않는 점이에요. 읽는 사람은 워크트리를 직접 만드는 레인과 리더예요.

## Docs

- 이 프로젝트 저장소에서 `git worktree add`의 대상이 linked 워크트리 안이나 어느 checkout의 `target/` 아래면 거절돼요. 거절 문구는 본 위치와 `moai worktree-new <name> --branch <branch>`를 알려 줘요.
- 그대로 되는 것: 기본 체크아웃의 `.claude/worktrees/<name>`, 세션 자신의 워크트리의 `.claude/worktrees/<name>`(리뷰 워크트리), 저장소 밖의 폴더, 다른 저장소의 워크트리, `moai worktree-new`와 `moai card land-batch`.
- 예: 레인이 자기 워크트리에서 `git worktree add ../c9-other/sub NeXT`를 실행하면 거절돼요. `git worktree add --detach .claude/worktrees/audit-kim <head>`는 통과해요.
- 훅 변경은 설치된 `moai`를 새 팁으로 다시 빌드해야 적용돼요.
- 읽은 자료: `src/hook_bash_boundary.rs`, `skills/moai/workflows/audit.md` 2단계, `skills/moai/workflows/agent.md`의 워크트리 만들기, 이전 구현(`577f5be550`)과 실행하지 않은 테스트(`755ffc4876`).

## Non-goals

- 이미 있는 중첩 워크트리를 찾거나 지우지 않아요.
- 셸 스크립트 파일 안에서 실행되는 git은 판정하지 않아요(훅은 Bash 호출의 글만 읽어요).
- `moai` 명령의 워크트리 위치 규칙은 바꾸지 않아요.
- 리뷰 절차(`audit.md`)는 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a PreToolUse Bash call runs `git worktree add` on the project's repository with a target inside the folder of a linked worktree, the hook shall refuse the call. · failure: none — a refused call creates nothing.
- REQ-2: When such a call has a target under the `target/` folder of any checkout of the project's repository, the hook shall refuse the call. · failure: none — a refused call creates nothing.
- REQ-3: Where the target sits under the `.claude/worktrees/` folder of the session's own worktree, the hook shall let the call pass.
- REQ-4: The hook shall let a `git worktree add` pass whose target is in no linked worktree and under no checkout's `target/`.
- REQ-5: Where the command acts on a repository other than the project's, the hook shall make no nesting judgment.
- REQ-6: The hook shall read the target path from the folder the command runs git in, `-C` included, after the options of `worktree add` and their values.
- REQ-7: The refusal shall carry the prefix `moai-boundary/worktree-nested`, the place it saw and the command `moai worktree-new <name> --branch <branch>`.
- REQ-8 (REQ-1, REQ-2): IF the target path cannot be read from the command text, THEN the nesting judgment shall let the call pass.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-7): in a temporary repository, an add inside another linked worktree, inside the session's own worktree outside `.claude/worktrees/`, and under `target/` of the primary and of a linked checkout is refused with the place and the command named, and nothing is created · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`
- AC-2 (REQ-3, REQ-4): an add under the session's own `.claude/worktrees/`, under the primary's `.claude/worktrees/` and into a temporary folder passes, as do the Bash calls `moai worktree-new` and `moai card land-batch` · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`
- AC-3 (REQ-5): a throwaway repository under the session worktree's `target/` adds its own worktree and passes · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`
- AC-4 (REQ-6): a relative target under `git -C` and a target after `-b`, `-B`, `--lock --reason <text>`, `--orphan` and `-f` are judged by the real target path · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`
- AC-5 (REQ-8): a target made of an unset variable gets no `worktree-nested` refusal, and the answers of the other boundary checks stay · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`

## Scope

- write: `.moai/specs/SPEC-20261205-hook-worktree-nesting/spec.md`
- write: `src/hook_bash_boundary.rs`, `tests/hook_bash_boundary_cli.rs`
- read-only: `skills/moai/workflows/audit.md`
- forbidden: the real repositories of this machine in a test or a measured run; the kit's own creation commands

## Plan

1. 승인 뒤 최신 `NeXT`에서 새 브랜치를 끊고 `577f5be550`과 `755ffc4876`의 내용을 옮겨요(이전 브랜치를 머지하지 않아요).
2. RED: AC-1~AC-5를 `tests/hook_bash_boundary_cli.rs`에 둬요. 이전 테스트 중 "자기 `.claude/worktrees/`도 예외가 아니다"는 Q1의 답에 맞춰요.
3. `src/hook_bash_boundary.rs`의 판정을 고쳐요: 명령이 실행되는 저장소, `-C` 기준의 대상, 옵션 뒤의 대상, 거절 문구.
4. 버려도 되는 저장소에서 거절과 통과를 실제로 돌려요. 저장소를 `git init`하고 `.git`이 있는지 먼저 확인하며 `GIT_DIR`·`GIT_WORK_TREE`를 비워요.
5. `moai check affected --card`, 새 가드 테스트의 guard-mutant 줄(tier 2), READY.

## Risks

- 지나친 거절이 레인의 일을 막을 수 있어요. 통과 사례(AC-2, AC-3)를 거절 사례와 같은 파일에 고정해요.
- Q1의 예외 때문에 리뷰 워크트리는 계속 중첩돼요. 리뷰가 끝난 뒤 치우는 일은 이 SPEC 밖이에요.
- 가드는 설치된 `moai`가 새로 빌드되기 전까지 예전 동작이에요.

## Interview

- Q1: 세션 자신의 워크트리의 `.claude/worktrees/` 아래를 예외로 둘까요? 리뷰 절차가 바로 이 자리에 리뷰 워크트리를 만들어요. 대안은 거절하고 리뷰 절차를 바꾸는 거예요. → A: 사용자 승인(2026-12-08, 기본값): 예외로 둬요(REQ-3).
- Q2: 버려도 되는 다른 저장소가 `target/` 아래에서 자기 워크트리를 만드는 것을 어떻게 할까요? 위험 경로 실측이 이 모양이에요. 대안은 위치만 보고 거절하는 거예요. → A: 사용자 승인(2026-12-08, 기본값): 판정하지 않아요(REQ-5).
- Q3: 거절 문구의 형식은요? 대안은 개정 2의 `git refused: …; nothing was made`예요. → A: 사용자 승인(2026-12-08, 기본값): 다른 bash 가드와 같은 `moai-boundary/worktree-nested:` 형식(REQ-7).
- Q4: 명령 글에서 대상 경로를 읽을 수 없으면요? 대안은 거절하는 거예요. → A: 사용자 승인(2026-12-08, 기본값): 이 판정은 통과시켜요(REQ-8). 실수를 막는 가드이고, 변수를 쓰는 정상 명령까지 막지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | linked 워크트리 안과 `target/` 아래의 raw `git worktree add`를 훅이 거절하고 대신 쓸 명령을 알려 줘요. | 사용자의 선택(결정 로그 2026-12-05, 개정 2 승인). | 판정 분기를 지워요. |
| D-2 | 판정은 bash boundary 한 곳에 두고 `moai` 명령의 워크트리 생성은 건드리지 않아요. | 키트의 생성 경로는 훅을 지나지 않고, 중첩은 raw 명령에서 나왔어요. | 판정 분기를 지워요. |

## Result

구현은 커밋 `3299e4e5b2`예요(베이스 `e784833e0d`). 그 head의 `check affected --card`(selection=card, targets=56)가 `result=PASS`이고, `cargo nextest run --test hook_bash_boundary_cli`는 56개가 모두 통과해요. 인수 기준별 결과예요.

- AC-1: met · 다른 linked 워크트리 안, 자기 워크트리 안(`.claude/worktrees/` 밖), 기본·linked 체크아웃의 `target/` 아래가 거절되고 문구에 본 위치와 `moai worktree-new <name> --branch <branch>`가 있어요. 버려도 되는 저장소의 실측에서 거절 7건은 아무것도 만들지 않았어요.
- AC-2: met · 자기와 기본 체크아웃의 `.claude/worktrees/`, 저장소 밖 폴더, `moai worktree-new`와 `moai card land-batch`가 통과해요.
- AC-3: met · 세션 워크트리의 `target/` 아래 다른 저장소가 자기 워크트리를 만드는 호출이 통과해요.
- AC-4: met · `git -C` 기준의 상대 경로와 `-b`, `-B`, `--lock --reason`, `--orphan`, `-f` 뒤의 대상이 실제 경로로 판정돼요.
- AC-5: met · 변수로 된 대상에는 `worktree-nested` 거절이 없고, 다른 검사의 답(`unreadable`)은 그대로예요.

REQ-3의 예외는 `.claude/worktrees/` 안에 이미 있는 다른 워크트리의 내부까지는 풀지 않아요(REQ-1, Docs의 `<name>` 자리). `git worktree move`로 옮기는 대상은 이 SPEC의 범위가 아니라서 판정하지 않아요.
