---
id: SPEC-20261202-shared-file-guard-merge-commit
title: "The shared-file guard allows a merge commit that only brings already-committed content"
status: approved
revision: 1
created: 2026-12-02
approval: {by: user, at: 2026-12-02, basis: "머지 중이고 공유 파일 내용이 머지 원본 커밋의 내용과 한 글자도 다르지 않을 때만 허용, 손으로 바뀐 곳이 있거나 머지가 아니면 지금처럼 거절, 레인 쪽은 느슨해지지 않음 — 이 설계 승인 질문에 대한 사용자 선택: 승인 (추천)", digest: "sha256:ac0a8aa85a0ff815f3160e1acf9eb36b5ef9a0122a5952770e353f40805c5eae"}
---

# The shared-file guard allows a merge commit that only brings already-committed content

## Interview

- Q1: 랜딩 조인이 막히는 공유 파일 가드를 이 방향으로 고칠까요? 머지 중이고 공유 파일 내용이 머지 원본 커밋의 내용과 한 글자도 다르지 않을 때만 허용하고, 손으로 바뀐 곳이 있거나 머지가 아니면 지금처럼 거절하며, 레인 쪽은 느슨해지지 않아요. → A: "승인 (추천)"(사용자 2026-12-02, 리더 세션 선택, 카드 결정 노트 12402). 기록 전 digest 재출력으로 sha256:ac0a8aa85a0ff815f3160e1acf9eb36b5ef9a0122a5952770e353f40805c5eae 일치 확인.

## Intent

The shared-file line-lease guard refuses every `git commit` whose taken paths overlap a `shared_files` entry unless this session holds a live lease. A landing join is such a commit: the lander merges an audited lane head into the integration tip, and a head that touched `src/help.rs` (a shared file) makes the join commit take that path. The lane leased the line when it wrote the content, but the lander holds no reservation, so `card line-lease` has nothing to lease and the join is refused. Every landing of a head that touched a shared file is blocked. This change teaches the guard the one case that is not a new write: a commit in an in-progress merge whose staged content for the path is byte-identical to the content the merge source already committed.

## Docs

none: the change adjusts a development-machine guard's refusal for the landing join; the product's commands, outputs and documents are unchanged for a user of the kit.

## Non-goals

- No weakening of the lane-side refusal: a `git add` of a shared file, a file-tool write of a shared file, and a commit outside a merge are refused exactly as today.
- No lease bypass: the allowance reads no lease at all and grants nothing to a session that writes new content.
- No change to which paths a commit takes (`commit_taken_paths` keeps its staged-plus-changed reading).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a `git commit` command's taken paths overlap a shared file and the checkout holds an in-progress merge whose source heads all contain the path with content identical to the staged content, the guard shall allow the commit without a lease.
- REQ-2 (REQ-1): IF any overlapped path's staged content differs from every source head's content, or the path is absent from a source head, or the checkout holds no in-progress merge, THEN the guard shall refuse the commit with today's lease refusal sentence.
- REQ-3: The guard shall refuse a shared-file hit for every command and tool it refuses today, unchanged. · failure: none — a preservation rule restates today's behavior.
- REQ-4: The allowance shall run only the guard's existing read-only query helpers, opening the ledger no more often than today. · failure: none — a preservation rule has no failure step.

## Acceptance

- AC-1 (REQ-1): in a temporary repository with an in-progress merge whose staged `src/help.rs` equals the source head's content, the guard allows a `git commit` that takes it. · verify: `cargo test --locked --test hooks_shared_file_line_lease_cli a_merge_commit_bringing_the_source_content_passes`
- AC-2 (REQ-2, REQ-3): a staged `src/help.rs` that differs from the source head refuses with the lease sentence, a source head without the path refuses, a commit outside a merge refuses, and a `git add` of the shared file refuses. · verify: `cargo test --locked --test hooks_shared_file_line_lease_cli a_merge_commit_with_new_content_refuses a_merge_commit_without_the_path_in_the_source_refuses a_commit_outside_a_merge_still_refuses a_shared_file_add_still_refuses`
- AC-3 (REQ-4): the environment scan and the boundary scan stay green. · verify: `cargo test --locked --test cargo_env_developer_dir --test hook_write_boundary_cli`
- AC-4 (REQ-1, REQ-2, REQ-3): the card receipt passes on the final head. · verify: `moai check affected --card fc0d3132d611efe13b77d2c6c664695e6d574359..HEAD`

The dangerous path (REQ-1 changing a commit gate) runs in a throwaway before READY, per the standing dangerous-path rule: a temporary repository at a registered path with an in-progress merge over the real shared file, the built binary's hook judgment invoked for allow and for both refusal shapes, then a real `git commit` through the hook's own command; the record (commands, exits, the allow line and the two refusals) goes to the SPEC Result and the READY note.

## Scope

- write: `src/hook_guards.rs`
- write: `tests/hooks_shared_file_line_lease_cli.rs`
- write: `.moai/specs/` (this SPEC)
- read-only: the leader's join worktree `.claude/worktrees/land-c496` (the refusal reproduction site; read-only)

## Plan

1. Commit this SPEC on the branch first; link it to the card; ask the approval through the leader.
2. Read the merge source's blob compare: a `git diff --cached --name-only <source head> -- <path>` styled query through the guard's own read-only query helper, one query per overlapped path, only when the checkout is mid-merge (`REV_PARSE MERGE_HEAD` style query first).
3. Implement REQ-1..REQ-4 in `shared_file_guard`'s commit branch with the new tests of AC-1 and AC-2 in the guard's test file.
4. Run the dangerous path in a throwaway (the record goes to the Result and READY).
5. Run the AC gates, `cargo fmt`, `cargo clippy`, then `moai check affected --card` on the final head; READY.

## Risks

- A wrong blob compare could let a smuggled write ride a merge; the negative test (AC-2) and the guard-mutant on the compare itself pin it.
- The source heads list grows with octopus merges; every source head must agree, else refuse (conservative by construction).
- The allowance must not open the ledger for non-shared commands; the shared-file rule's own requirement tests (its ledger-read rule) stay in place and green.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The allowance compares the staged content against every source head named by the in-progress merge (`MERGE_HEAD` entries), and requires the path to exist in each source head; one differing source refuses. | the leader's direction: only content that an audited head already committed rides the join | tighten or drop the allowance in a later card |
| D-2 | The compare runs through the guard's existing read-only query helper style, no new process kinds and no ledger reads beyond today's overlap-only read. | REQ-4; the shared-file rule's own ledger-read requirement stays | none needed |
| D-3 | The refusal sentence is byte-identical to today's for every refused case. | the lane-side refusal must not weaken (leader direction) | none needed |

## Result

- AC-1: met — `a_merge_commit_bringing_the_source_content_passes` passes (`cargo test --locked --test hooks_shared_file_line_lease_cli a_merge_commit_bringing_the_source_content_passes`, 1 passed); the dangerous path ran in a throwaway at `target/c698/dangerous-path/` (removed before READY, script and outputs quoted here): an in-progress merge with the shared file staged byte-identical to the source head → the built binary's `hook-dispatch --host claude --event tool-preflight` answered allow (empty output), and the real `git commit -m join` succeeded (`b5aa8ad join`).
- AC-2: met — the four refusal tests pass (`4 passed`); the throwaway's differing-content shape answered `deny` with today's byte-identical lease sentence naming `src/profile.rs` and the `card line-lease` form.
- AC-3: met — `cargo test --locked --test cargo_env_developer_dir --test hook_write_boundary_cli`: 5 passed and 11 passed.
- AC-4: met — the card receipt on the final head b77ca9f1e8: `check-affected base=fc0d3132d611 head=b77ca9f1e8a3 targets=71 scans=listed:52 test-threads=5 diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0 test=0 result=PASS` (target/check-affected-b77ca9f1e8a3/summary.txt).
- Guard-mutant lines (tier 2): the three mutants each exited 101 with the tree restored clean after — the gate forced open: `a_commit_outside_a_merge_still_refuses`, `a_merge_commit_with_new_content_refuses`, `a_merge_commit_without_the_path_in_the_source_refuses`, `git_commit_refuses_shared_file_staged` FAILED (4 of 12); the compare `lists_any_of_the_paths` forced true: `a_merge_commit_bringing_the_source_content_passes` FAILED (11 passed, 1 failed); the source-head detection emptied: `a_merge_commit_bringing_the_source_content_passes` FAILED (11 passed, 1 failed).
- Implementation deviations, both recorded here and conservative: the source heads are read from the git folder's `MERGE_HEAD` file (every non-empty line, trimmed to 40 hex), not from a `rev-parse` query — a probed `rev-parse --revs-only MERGE_HEAD` prints only the first head of an octopus merge, and the D-2 file-read route already allowed this; a widened commit reading (`-a`, `-i`, path words) keeps today's refusal even when the staged content equals the source heads — their work-tree side is unread by the staged compare, so a hand-edited work tree could ride the commit (narrower than REQ-1's letter, on the conservative side the leader named).
- AC-2's recorded `verify:` command is not valid cargo syntax as written (multiple filters need a `--` separator); the approval digest covers the line, so the approved wording stays and the equivalent runnable form was the evidence: `cargo test --locked --test hooks_shared_file_line_lease_cli -- a_merge_commit_with_new_content_refuses a_merge_commit_without_the_path_in_the_source_refuses a_commit_outside_a_merge_still_refuses a_shared_file_add_still_refuses` → `4 passed; 0 failed` (2026-12-02, this worktree).
