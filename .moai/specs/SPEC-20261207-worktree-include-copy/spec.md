---
id: SPEC-20261207-worktree-include-copy
title: "moai 가 만드는 레인 워크트리에 .worktreeinclude 가 고른 로컬 파일이 복사되고, .gitignore 의 낡은 줄이 정리돼요"
status: approved
revision: 3
created: 2026-12-07
approval:
  by: user
  at: 2026-12-07
  basis: "사용자가 리더 세션의 질문 도구에서 직접 고른 답(카드 노트 13441, 결정 로그 ㊸; 충돌 선택은 ㊶): 개정 3 승인, 옛 SPEC-20261203-project-hooks-default 의 REQ-10 때문에 `!/.claude/settings.json` 줄을 남기고 나머지만 정리; 리더가 head a48b8e1e67 에서 moai spec show 로 approval_digest 를 읽었고 저도 같은 값을 다시 읽었어요"
  digest: "sha256:6e4f9ae495926bc6e9827a110b585eabd8a5f7f2ca09f83aa07526cc548891c9"
---

# moai 가 만드는 레인 워크트리에 .worktreeinclude 가 고른 로컬 파일이 복사되고, .gitignore 의 낡은 줄이 정리돼요

## Intent

사용자 지시(2026-12-07, 리더가 카드로 전달): 워크트리를 만들 때 `CLAUDE.local.md` 와 `.claude` 의 로컬 파일이 꼭 들어가야 해요. 공식 문서(code.claude.com/docs/en/worktrees.md)는 `.worktreeinclude` 를 Claude Code 가 만드는 워크트리(`--worktree`, 서브에이전트 격리, 데스크톱)에만 적용한다고 말해요. 레인은 `moai worktree-new` 로 `git worktree add` 를 불러서 워크트리를 만들고 `EnterWorktree(path)` 로 들어가기 때문에, 이 경로에는 복사가 일어난다는 문장이 없어요. 이 SPEC 은 세 가지를 해요.

1. 루트 `.worktreeinclude` 를 추적 파일로 두고 레인에 필요한 로컬 파일을 나열해요.
2. `moai worktree-new` 와 `moai worktree-apply`(claim 워크트리) 가 새 워크트리를 만들고 난 뒤, 그 목록이 고른 git 무시 파일을 primary 체크아웃에서 복사해요. 링크, 폴더 밖을 가리키는 경로, 비밀 이름의 파일은 복사하지 않고 이름을 알려요.
3. `.gitignore` 에서 추적되지 않는 파일을 다시 포함하던 줄, 루트 규칙과 겹치는 줄, 낡은 주석 두 개를 정리해요.

이 변경은 `src/worktree_include` 와 `.worktreeinclude` 와 `.claude/` 를 다루는데, 셋 다 tier 2 floor 경로예요(`skills/moai/references/audit.md`). 그래서 승인된 SPEC 아래에서만 랜딩돼요.

## Docs

- `src/worktree_new.rs` 의 `make` 가 `moai worktree-new` 의 본체예요: `git worktree add -b <branch> <path> <sha>` 를 부르고 `read_back` 으로 다시 읽은 뒤 `path`, `branch`, `base`, `head`, `warning` 을 답해요. 복사는 `read_back` 가 성공한 뒤에 한 번만 해요.
- `src/worktree.rs` 의 `apply` 도 워크트리를 만들어요: 계획(`worktree-plan`)의 digest 를 다시 확인하고, 이미 쓰는 사람이 있는지 보고, 그다음에야 `git worktree add --lock --reason … -b <branch> <path> <base>` 를 불러요. 이 파일의 유일한 변경 git 호출이 그 한 줄이고, 성공한 뒤 로컬 exclude 줄과 기록 줄을 쓰며 그 실패는 답에 이름만 붙고 만든 것을 되돌리지 않아요. 복사는 이 뒤에 같은 방식으로 붙어요. primary 는 이 파일이 이미 `entries.first()` 로 읽어요. 이 경로의 답은 `decision: created` 와 `path`, `branch`, `identity` 등이고, 기존 테스트(`tests/worktree_cli.rs`)는 필드 하나씩 확인해서 필드를 더해도 깨지지 않아요.
- `src/worktree_include.rs` 는 지금 읽기만 해요(`parse`, `deciding_rule`, `secret_lines`, `secret_name`, `local_instructions_line`, `warnings`). `.gitignore` 문법으로 한 줄씩 읽어 마지막에 맞는 줄이 정하는 규칙(`deciding_rule`)과 비밀 이름 판별(`secret_name`)이 이미 있어서 복사도 같은 규칙을 써요. 새 복사 함수도 이 모듈에 둬요: `tests/worktree_include_guard.rs` 는 이 모듈 밖의 소스가 `.worktreeinclude` 이름을 쓰지 못하게 해요.
- 지금 `warnings` 는 `CLAUDE.local.md` 를 고르는 줄을 이름으로 알려요. 이것은 `SPEC-20261122-worktree-place` 의 REQ-15, REQ-16, D-8(리더 노트 6026: "`CLAUDE.local.md` 는 한 사람의 지시라서 빌드 입력이 아니에요")에서 왔고, 그 SPEC 의 AC-12(`worktree_place_include_`)가 지켜요. 이 SPEC 이 `CLAUDE.local.md` 를 목록에 넣으므로 그 결정과 부딪쳐요: `## Decisions` 의 D-1 이에요.
- 읽은 사실: NeXT `a627914553` 에서 위 파일들을 읽었어요(2026-12-07 07:07 KST, 읽기 전용). 줄 번호는 구현 전에 다시 읽어요.
- `CLAUDE.md` 는 "`.claude/worktrees/` 아래 워크트리는 primary 체크아웃의 `CLAUDE.local.md` 를 읽지만 `CLAUDE.md` 는 읽지 않는다"고 적어요(`SPEC-20261123-claude-md-rewrite` 의 실측). 그래서 AC-4 는 복사 전후에 레인 워크트리에서 `CLAUDE.local.md` 와 프로젝트 agents 가 실제로 로드되는지 측정해서 카드 노트에 적어요. 측정 전에는 어느 쪽도 가정하지 않아요.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 선택 3개는 사용자가 리더 대화에서 골랐고(2026-12-07) `## Decisions` 에 있어요.

## Non-goals

- Claude Code 가 만드는 워크트리(`--worktree`, 서브에이전트 격리)의 복사: 거기는 Claude Code 가 이미 해요.
- 독립 검토용 워크트리(`git worktree add --detach`, 착지 담당 세션이 만드는 것)에는 복사하지 않아요. 비밀을 읽는 쪽이 늘지 않게 하려는 거예요.
- 이미 있는 워크트리에 복사하는 일, 복사한 파일을 지우거나 되돌리는 일.
- `.worktreeinclude` 를 moai 가 쓰는 일(템플릿, 스킬 패키지, 소스에 이 파일을 싣지 않아요). 이 저장소 루트의 한 파일을 사람이 커밋하는 것뿐이에요.
- 이 두 명령 밖의 생성 경로(번들 빌드의 `git worktree add`, 슬롯 복원, 독립 검토용 분리 워크트리 등).

## Requirements

- REQ-1: When `moai worktree-new` has made a worktree and read it back, or `moai worktree-apply` has answered `created`, the command shall copy into the new worktree each git-ignored regular file of the primary checkout that the primary's `.worktreeinclude` selects, keeping the file's permission bits and skipping a path that already exists in the new worktree. · failure: none — a copy that fails is REQ-2
- REQ-2 (REQ-1): IF a copy fails, THEN the command shall name the path and the reason in its answer, keep the worktree as it was made and delete nothing.
- REQ-3: When `moai worktree-new` or `moai worktree-apply` has copied or declined to copy, it shall answer the copied paths, the skipped paths and the named paths under one `include` field. · failure: none — the answer is text only
- REQ-4: When a selected path is a link, resolves outside the primary checkout, is not a regular file, is larger than 1 MiB, or has a secret name (`secret_name`), the copy shall copy nothing for it and name the path and the reason. · failure: none — the path is only named
- REQ-5: The copy shall stop at 200 files and name the paths it left.
- REQ-6: When the primary has no `.worktreeinclude`, or it is a link, not a regular file, over its size limit or not UTF-8, `moai worktree-new` and `moai worktree-apply` shall make the worktree with no copy and say why none was done. · failure: none — nothing is copied
- REQ-7: The repository shall track a root `.worktreeinclude` that lists `CLAUDE.local.md`, `.claude/settings.local.json`, `.claude/agents/`, `.claude/skills/`, `.claude/rules/`, `.claude/hooks/` and `.claude/output-styles/`.
- REQ-8: The `.gitignore` shall not ignore the root `.worktreeinclude`.
- REQ-9: The `.gitignore` shall keep its root line `!/.claude/settings.json` and drop the unanchored `.claude/*` and `!.claude/settings.json` lines that repeat the root rules and the two outdated comments (`CARGO_TARGET_DIR`, "outside .claude/").
- REQ-10 (D-1): The read-only `.worktreeinclude` check shall stop naming a line that selects `CLAUDE.local.md`.
- REQ-11: The read-only `.worktreeinclude` check shall keep naming the lines that select secret files.
- REQ-12: `moai worktree-apply` shall keep every field and every refusal of its existing answer, so that the plan digest, the conflicts and the record update request are unchanged.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6): in a temporary repository with a temporary HOME, `moai worktree-new` and `moai worktree-apply` copy the selected ignored files, leaves tracked and existing files as they are, names a link, an outside path, a secret name, an oversized file and the files past the cap, and makes the worktree with no copy and a reason when the list is missing or unreadable · verify: `cargo nextest run --locked --offline --test worktree_include_copy`
- AC-2 (REQ-7, REQ-8, REQ-9): the root `.worktreeinclude` lists the seven paths of REQ-7, `git check-ignore` matches neither it nor `.claude/settings.json`, `.claude/settings.local.json` stays ignored, the root line `!/.claude/settings.json` is there once, and the removed lines are gone · verify: `cargo nextest run --locked --offline --test worktree_include_copy gitignore_`
- AC-3 (REQ-10, REQ-11): the check names a secret line and no `CLAUDE.local.md` line · verify: `cargo nextest run --locked --offline --test worktree_place_cli worktree_place_include_`
- AC-4 (REQ-12): the existing `worktree-apply` tests pass with their fields and refusals unchanged · verify: `cargo nextest run --locked --offline --test worktree_cli`
- AC-5 (REQ-1): a lane worktree made by `moai worktree-new` loads `CLAUDE.local.md` and the project agents, measured before and after the change and written in the card note · verify: manual — the card note holds the two readings (the session's loaded-files line) and the time of each

## Scope

- write: `.moai/specs/SPEC-20261207-worktree-include-copy/`
- write: `src/worktree_new.rs`
- write: `src/worktree_include.rs`
- write: `src/worktree.rs`
- write: `.worktreeinclude`
- write: `.gitignore`
- write: `tests/worktree_include_copy.rs`
- write: `tests/worktree_include_guard.rs`
- write: `tests/worktree_place_cli.rs`
- forbidden: `src/hook`

## Plan

1. `src/worktree_include.rs` gets one function that reads the primary's list, lists the primary's ignored files (`git ls-files --others --ignored --exclude-standard -z`), keeps those the list selects with `deciding_rule`, and returns the plan: paths to copy, paths named with a reason. It reads and plans only.
2. A second function copies the plan into the new worktree: it opens the source without following a link, checks that the real path stays inside the primary, creates parent folders only inside the new worktree, never overwrites and keeps the permission bits.
3. `make` calls them after `read_back` and adds `include` (copied, skipped, named) to its answer; a failed copy never fails the make. `apply` of `src/worktree.rs` calls the same two functions right after its `git worktree add --lock` and the exclude line, with the primary it already reads as `entries.first()`, and adds the same `include` field to a `created` answer; a failed copy is named there and never undoes the creation. Neither command passes the new worktree's path through the shell: the copy is Rust file calls only.
4. The `.worktreeinclude` and `.gitignore` edits come in the same card, then the D-1 change of `warnings`.
5. Guard mutant lines for the new guards (tier 2): the link refusal, the outside-path refusal and the secret-name refusal each get one, by removing the check and reading the test fail.

## Risks

- Copying private files is what the existing guard exists to warn about. The copy is therefore narrow by design: a secret name, a link, an outside path and an oversized file are never copied, only named, and `.claude/settings.local.json` is the one local settings file on the list (it may hold a person's allow rules; D-2).
- `git ls-files --others --ignored` on a primary with a large `target/` can be slow; the plan lists ignored folders without walking into those the list cannot select, and the copy cap of 200 files bounds the work. The first implementation reads the real cost before the cap is fixed.
- A tracked root `.worktreeinclude` is read by Claude Code for its own worktrees too, so the same list reaches `--worktree` and subagent worktrees. That is the intent, and the list holds no secret name.
- The primary may not be the folder `worktree-new` ran in; the copy reads the primary found from the git common directory, as `make` already does, and `apply` reads it as its first worktree entry.
- `worktree-apply` may name any path as the new worktree (REQ-06C-12), also one outside the project's own place. The copy only writes inside that new worktree and only reads inside the primary, so a path elsewhere changes nothing about what is read; a target that resolves into the primary's own files is not possible because `git worktree add` refuses an existing non-empty path.
- `worktree.rs` is a larger file with a plan digest and a record update request; the copy is added after them and takes no part in either, so REQ-12 and `tests/worktree_cli.rs` guard that.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `CLAUDE.local.md` goes on the include list and the read-only check stops naming it (REQ-10). This reverses D-8 of `SPEC-20261122-worktree-place`; the check keeps naming secret lines | the user's pick of 2026-12-07 (decisions log, relayed by the leader): the recommended choice. It is the later user decision that D-8's Undo column allows | one list line and one check branch |
| D-2 | `.claude/settings.local.json` is on the list | the user's pick of 2026-12-07: the recommended choice. The file may hold a person's local allow rules, so it is the line to look at first if a copy is ever questioned | one list line |
| D-3 | Both `moai worktree-new` and the claim path of `src/worktree.rs` (`moai worktree-apply`, `git worktree add --lock`) copy | the user's pick of 2026-12-07: not the recommended choice (which was `worktree-new` only); revision 2 of this SPEC widens REQ-1, REQ-2, REQ-3, REQ-6, the scope, the plan and the acceptance to the claim path | the claim path's call in `apply` |
| D-4 | The root line `!/.claude/settings.json` stays in `.gitignore`; REQ-9 drops only the unanchored repeat lines and the two outdated comments | the user's pick of 2026-12-07 (decision log ㊶): the recommended choice, after the check of revision 2 found that `SPEC-20261203-project-hooks-default` REQ-10 keeps the repository's own `.gitignore` tracking that file and its test `the_generated_gitignore_tracks_settings_and_ignores_local` pins the line; the primary's untracked `.claude/settings.json` keeps showing as `?? .claude/` until it is committed or excluded locally | one line |

## Result

작업: 이 SPEC(revision 3, 승인 digest `sha256:6e4f9ae495926bc6e9827a110b585eabd8a5f7f2ca09f83aa07526cc548891c9`). 코드는 `a20d67d858` 이후 `src/`가 바뀌지 않았고, 개정 3은 `.gitignore`의 `!/.claude/settings.json` 줄과 `gitignore_` 테스트 2개, 이 SPEC만 바꿨어요. 기준(base)은 통합 브랜치 끝 `a627914553`이에요. 이 Result를 적은 커밋은 승인 줄 커밋 `a96807ff23` 위에서 이 파일만 바꿔요.

바뀐 것: `src/worktree_include.rs`(`copy_selected`와 그 도우미, `CLAUDE.local.md` 줄 경고 삭제), `src/worktree_new.rs`와 `src/worktree.rs`(`apply`)가 만든 뒤 복사를 부르고 답에 `include`를 더해요. 루트 `.worktreeinclude`(7줄)를 추적하고 `.gitignore`에서 중복 `.claude/*`와 `!.claude/settings.json`, `/.worktreeinclude`, 낡은 주석 2개를 정리했어요(루트 `!/.claude/settings.json`은 남겨요, D-4). 테스트는 `tests/worktree_include_copy.rs`(새 파일), `tests/worktree_place_cli.rs`(새 기준), `tests/repo_scans_table.rs`와 `tools/repo_scans.json`(등록)이에요. 이 clone의 `.git/info/exclude` 24행이 `/.worktreeinclude`를 무시해서 `.worktreeinclude`는 `git add -f`로 추적을 시작했어요(추적된 뒤에는 그 줄이 영향이 없어요).

검증:
- AC-1~AC-4 명령은 위 Acceptance의 `verify` 그대로예요. 개정 3 head에서 이 명령들을 돌린 결과(통과한 개수와 `check affected`의 test 단계 줄)는 READY 노트가 인용하는 `target/check-affected-<head12>/summary.txt`와 그 로그에 있어요. 개정 2 head(`7210a5f2ba`)에서는 AC-1 12개, AC-2 2개, AC-3 1개, AC-4 33개, 스캔 표 34개가 통과했고, 개정 3에서 바뀐 테스트(`gitignore_` 2개와 un-select 테스트)는 아직 이 문서를 쓴 시점에 돌리지 않았어요(not_run).
- 가드 뮤턴트(코드를 지우고 이름 붙인 테스트를 돌린 뒤 되돌렸어요, 코드는 그 뒤로 그대로예요): 비밀 이름 검사 제거 → `copy_names_a_secret_name_a_link_and_an_oversized_file_and_copies_nothing_for_them` exit 100, 링크·크기 검사 제거 → 같은 테스트 exit 100, 200개 상한 제거 → `copy_stops_at_the_cap_and_names_the_rest` exit 100.
- 개정 2 head `7b61d98918`의 `check affected` 한 번은 `launcher_auto_init::the_generated_gitignore_tracks_settings_and_ignores_local`이 실패해서(옛 SPEC `SPEC-20261203-project-hooks-default` REQ-10과 이 SPEC의 REQ-9 충돌) 증거가 아니에요. 그 전 `04f7c306b2`의 실행도 `test_tables`에서 멈춰 무효예요. 개정 3(사용자 선택 ㊶, ㊸)이 이 충돌을 풀어요.

Acceptance:
- AC-1: 개정 3 head의 실행 결과가 READY 노트에 있어요(이 문서를 쓴 시점에는 not_run, 개정 2 head에서는 통과).
- AC-2: 개정 3의 `gitignore_` 2개가 바뀌었어요(이 문서를 쓴 시점에는 not_run).
- AC-3: 개정 2 head에서 통과, 그 뒤 해당 테스트와 코드는 바뀌지 않았어요(READY 노트의 실행 결과를 봐요).
- AC-4: 개정 2 head에서 통과, `tests/worktree_cli.rs`와 `src/worktree.rs`의 이 변경 부분은 그 뒤로 그대로예요(READY 노트의 실행 결과를 봐요).
- AC-5: met — 카드 노트 13443(2026-12-07 17:44 KST): 이후 워크트리는 `include.copied`에 `.claude/agents/probe-ac5.md`와 `CLAUDE.local.md`를 답했고 `claude -p` 한 번에서 표지와 `probe-ac5`가 보였어요. 이전 워크트리는 파일이 없는 목록만 봤어요(세션 호출은 한 번만 하기로 했어요). `CLAUDE.local.md`는 이전에도 주 체크아웃에서 읽혔을 수 있어요.
