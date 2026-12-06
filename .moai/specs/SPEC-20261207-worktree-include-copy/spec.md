---
id: SPEC-20261207-worktree-include-copy
title: "moai 가 만드는 레인 워크트리에 .worktreeinclude 가 고른 로컬 파일이 복사되고, .gitignore 의 낡은 줄이 정리돼요"
status: draft
revision: 1
created: 2026-12-07
---

# moai 가 만드는 레인 워크트리에 .worktreeinclude 가 고른 로컬 파일이 복사되고, .gitignore 의 낡은 줄이 정리돼요

## Intent

사용자 지시(2026-12-07, 리더가 카드로 전달): 워크트리를 만들 때 `CLAUDE.local.md` 와 `.claude` 의 로컬 파일이 꼭 들어가야 해요. 공식 문서(code.claude.com/docs/en/worktrees.md)는 `.worktreeinclude` 를 Claude Code 가 만드는 워크트리(`--worktree`, 서브에이전트 격리, 데스크톱)에만 적용한다고 말해요. 레인은 `moai worktree-new` 로 `git worktree add` 를 불러서 워크트리를 만들고 `EnterWorktree(path)` 로 들어가기 때문에, 이 경로에는 복사가 일어난다는 문장이 없어요. 이 SPEC 은 세 가지를 해요.

1. 루트 `.worktreeinclude` 를 추적 파일로 두고 레인에 필요한 로컬 파일을 나열해요.
2. `moai worktree-new` 가 새 워크트리를 만들고 다시 읽은 뒤, 그 목록이 고른 git 무시 파일을 primary 체크아웃에서 복사해요. 링크, 폴더 밖을 가리키는 경로, 비밀 이름의 파일은 복사하지 않고 이름을 알려요.
3. `.gitignore` 에서 추적되지 않는 파일을 다시 포함하던 줄, 루트 규칙과 겹치는 줄, 낡은 주석 두 개를 정리해요.

이 변경은 `src/worktree_include` 와 `.worktreeinclude` 와 `.claude/` 를 다루는데, 셋 다 tier 2 floor 경로예요(`skills/moai/references/audit.md`). 그래서 승인된 SPEC 아래에서만 랜딩돼요.

## Docs

- `src/worktree_new.rs` 의 `make` 가 `moai worktree-new` 의 본체예요: `git worktree add -b <branch> <path> <sha>` 를 부르고 `read_back` 으로 다시 읽은 뒤 `path`, `branch`, `base`, `head`, `warning` 을 답해요. 복사는 `read_back` 가 성공한 뒤에 한 번만 해요.
- `src/worktree_include.rs` 는 지금 읽기만 해요(`parse`, `deciding_rule`, `secret_lines`, `secret_name`, `local_instructions_line`, `warnings`). `.gitignore` 문법으로 한 줄씩 읽어 마지막에 맞는 줄이 정하는 규칙(`deciding_rule`)과 비밀 이름 판별(`secret_name`)이 이미 있어서 복사도 같은 규칙을 써요. 새 복사 함수도 이 모듈에 둬요: `tests/worktree_include_guard.rs` 는 이 모듈 밖의 소스가 `.worktreeinclude` 이름을 쓰지 못하게 해요.
- 지금 `warnings` 는 `CLAUDE.local.md` 를 고르는 줄을 이름으로 알려요. 이것은 `SPEC-20261122-worktree-place` 의 REQ-15, REQ-16, D-8(리더 노트 6026: "`CLAUDE.local.md` 는 한 사람의 지시라서 빌드 입력이 아니에요")에서 왔고, 그 SPEC 의 AC-12(`worktree_place_include_`)가 지켜요. 이 SPEC 이 `CLAUDE.local.md` 를 목록에 넣으므로 그 결정과 부딪쳐요: `## Decisions` 의 D-1 이에요.
- 읽은 사실: NeXT `a627914553` 에서 위 파일들을 읽었어요(2026-12-07 07:07 KST, 읽기 전용). 줄 번호는 구현 전에 다시 읽어요.
- `CLAUDE.md` 는 "`.claude/worktrees/` 아래 워크트리는 primary 체크아웃의 `CLAUDE.local.md` 를 읽지만 `CLAUDE.md` 는 읽지 않는다"고 적어요(`SPEC-20261123-claude-md-rewrite` 의 실측). 그래서 AC-4 는 복사 전후에 레인 워크트리에서 `CLAUDE.local.md` 와 프로젝트 agents 가 실제로 로드되는지 측정해서 카드 노트에 적어요. 측정 전에는 어느 쪽도 가정하지 않아요.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 열린 선택은 `## Decisions` 에 있어요.

## Non-goals

- Claude Code 가 만드는 워크트리(`--worktree`, 서브에이전트 격리)의 복사: 거기는 Claude Code 가 이미 해요.
- 독립 검토용 워크트리(`git worktree add --detach`, 착지 담당 세션이 만드는 것)에는 복사하지 않아요. 비밀을 읽는 쪽이 늘지 않게 하려는 거예요.
- 이미 있는 워크트리에 복사하는 일, 복사한 파일을 지우거나 되돌리는 일.
- `.worktreeinclude` 를 moai 가 쓰는 일(템플릿, 스킬 패키지, 소스에 이 파일을 싣지 않아요). 이 저장소 루트의 한 파일을 사람이 커밋하는 것뿐이에요.
- `src/worktree.rs` 의 claim 경로(`git worktree add --lock`)와 다른 생성 경로: D-3 에서 정해요.

## Requirements

- REQ-1: When `moai worktree-new` has made a worktree and read it back, it shall copy into it each git-ignored regular file of the primary checkout that the primary's `.worktreeinclude` selects, keeping the file's permission bits and skipping a path that already exists in the new worktree. · failure: none — a copy that fails is REQ-2
- REQ-2 (REQ-1): IF a copy fails, THEN `moai worktree-new` shall name the path and the reason in its answer, keep the worktree as read back and delete nothing.
- REQ-3: When `moai worktree-new` has copied or declined to copy, it shall answer the copied paths, the skipped paths and the named paths. · failure: none — the answer is text only
- REQ-4: When a selected path is a link, resolves outside the primary checkout, is not a regular file, is larger than 1 MiB, or has a secret name (`secret_name`), the copy shall copy nothing for it and name the path and the reason. · failure: none — the path is only named
- REQ-5: The copy shall stop at 200 files and name the paths it left.
- REQ-6: When the primary has no `.worktreeinclude`, or it is a link, not a regular file, over its size limit or not UTF-8, `moai worktree-new` shall make the worktree with no copy and say why none was done. · failure: none — nothing is copied
- REQ-7: The repository shall track a root `.worktreeinclude` that lists `CLAUDE.local.md`, `.claude/settings.local.json`, `.claude/agents/`, `.claude/skills/`, `.claude/rules/`, `.claude/hooks/` and `.claude/output-styles/`.
- REQ-8: The `.gitignore` shall not ignore the root `.worktreeinclude`.
- REQ-9: The `.gitignore` shall not carry the two re-include lines for `.claude/settings.json` that name an untracked file, the lines that repeat a root rule at lines 297 and 298, or the two outdated comments (`CARGO_TARGET_DIR`, "outside .claude/").
- REQ-10: A clean primary checkout shall show no `?? .claude/` line in `git status --short`.
- REQ-11 (D-1): The read-only `.worktreeinclude` check shall stop naming a line that selects `CLAUDE.local.md`.
- REQ-12: The read-only `.worktreeinclude` check shall keep naming the lines that select secret files.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6): in a temporary repository with a temporary HOME, `moai worktree-new` copies the selected ignored files, leaves tracked and existing files as they are, names a link, an outside path, a secret name, an oversized file and the files past the cap, and makes the worktree with no copy and a reason when the list is missing or unreadable · verify: `cargo nextest run --locked --offline --test worktree_include_copy`
- AC-2 (REQ-7, REQ-8, REQ-9, REQ-10): the root `.worktreeinclude` lists the seven paths of REQ-7, `git check-ignore` does not match it, `.claude/settings.local.json` stays ignored, and the removed lines are gone · verify: `cargo nextest run --locked --offline --test worktree_include_copy gitignore_`
- AC-3 (REQ-11, REQ-12): the check names a secret line and no `CLAUDE.local.md` line · verify: `cargo nextest run --locked --offline --test worktree_place_cli worktree_place_include_`
- AC-4 (REQ-1): a lane worktree made by `moai worktree-new` loads `CLAUDE.local.md` and the project agents, measured before and after the change and written in the card note · verify: manual — the card note holds the two readings (the session's loaded-files line) and the time of each

## Scope

- write: `.moai/specs/SPEC-20261207-worktree-include-copy/`
- write: `src/worktree_new.rs`
- write: `src/worktree_include.rs`
- write: `.worktreeinclude`
- write: `.gitignore`
- write: `tests/worktree_include_copy.rs`
- write: `tests/worktree_include_guard.rs`
- write: `tests/worktree_place_cli.rs`
- forbidden: `src/worktree.rs`
- forbidden: `src/hook`

## Plan

1. `src/worktree_include.rs` gets one function that reads the primary's list, lists the primary's ignored files (`git ls-files --others --ignored --exclude-standard -z`), keeps those the list selects with `deciding_rule`, and returns the plan: paths to copy, paths named with a reason. It reads and plans only.
2. A second function copies the plan into the new worktree: it opens the source without following a link, checks that the real path stays inside the primary, creates parent folders only inside the new worktree, never overwrites and keeps the permission bits.
3. `make` calls them after `read_back` and adds `include` (copied, skipped, named) to its answer; a failed copy never fails the make.
4. The `.worktreeinclude` and `.gitignore` edits come in the same card, then the D-1 change of `warnings`.
5. Guard mutant lines for the new guards (tier 2): the link refusal, the outside-path refusal and the secret-name refusal each get one, by removing the check and reading the test fail.

## Risks

- Copying private files is what the existing guard exists to warn about. The copy is therefore narrow by design: a secret name, a link, an outside path and an oversized file are never copied, only named, and `.claude/settings.local.json` is the one local settings file on the list (it may hold a person's allow rules; D-2).
- `git ls-files --others --ignored` on a primary with a large `target/` can be slow; the plan lists ignored folders without walking into those the list cannot select, and the copy cap of 200 files bounds the work. The first implementation reads the real cost before the cap is fixed.
- A tracked root `.worktreeinclude` is read by Claude Code for its own worktrees too, so the same list reaches `--worktree` and subagent worktrees. That is the intent, and the list holds no secret name.
- The primary may not be the folder `worktree-new` ran in; the copy reads the primary found from the git common directory, as `make` already does.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `CLAUDE.local.md` goes on the include list and the read-only check stops naming it (REQ-6). This reverses D-8 of `SPEC-20261122-worktree-place`; the check keeps naming secret lines. Another choice: keep the warning and let it name this repository's own line each time | the user's instruction of 2026-12-07 (relayed by the leader) names `CLAUDE.local.md` as a file that must be in the worktree; a later user decision may undo D-8 (its Undo column). User pick pending | one list line and one check branch |
| D-2 | `.claude/settings.local.json` is on the list (recommended, as the card says). Another choice: leave it off and copy only the agents, skills, rules, hooks and output styles | the card names it; the file holds a person's local permissions, so it is the line most worth a pick. User pick pending | one list line |
| D-3 | Only `moai worktree-new` copies now (recommended). Another choice: also the claim path of `src/worktree.rs`, which runs `git worktree add --lock` for `moai worktree` claims | `skills/moai/workflows/work.md` names `worktree-new` as the lane's way; the claim path is another command and card. User pick pending | a later card |
