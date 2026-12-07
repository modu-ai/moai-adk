---
title: Worktrees
description: Make, move and clear worktrees — one checkout per change, beside the shared primary checkout.
sidebar:
  order: 5
---

MoAI's flow gives every change its own **worktree** (a separate checkout git keeps beside the main one): a lane works its card in its own worktree, and the **primary checkout** (the folder you cloned, which every session on the machine shares) is never written by a working session. New worktrees go to `<project>/.claude/worktrees/<name>`, one folder per change.

```mermaid
flowchart TD
    primary["primary checkout<br/>shared; no lane writes here"] --> integ["integration branch<br/>moves by compare-and-swap only"]
    primary --> wt["card worktrees beside it<br/>.claude/worktrees/lane-a, lane-b"]
```

## Make one

```sh
moai worktree-new lane-a --branch spec/my-feature-20261201
```

`moai worktree-new <name> --branch <branch>` makes the folder in the primary checkout on the new branch, cut from the integration branch (or from `--base <commit>`), then reads `git worktree list` back and prints the absolute path only when the folder exists on that branch at that base. The name is one plain folder name — lower-case letters, digits and `-`, at most 64 characters, never a path. A taken folder or branch, an unknown base, a link in the way: all refused, nothing made. The command only makes and reads back; it has no option to force, delete, prune or move a worktree.

## Fixed slots

`moai worktree-slot` manages fixed slots instead of per-card folders. `worktree-slot plan` lists the slots — `lane-01` to `lane-10`, `audit-1` to `audit-3`, and `seed` — with their state and the caps. `worktree-slot ensure` adds a missing slot detached at a commit and, when the slot has no `target/` while the seed has one, copies the seed's build output into it (an APFS clone on macOS), so the slot's first build starts warm. Past the worktree cap (`--max-worktrees`, 25 by default) or under the free-disk floor (`--min-free-percent`, 10 by default) a slot is refused.

## Move them

`moai worktree-move-plan` previews moving this clone's linked worktrees into a root folder — without `--root`, the primary checkout's `.claude/worktrees`. The preview lists every worktree as `move`, `keep` or `blocked`, with reasons: locked, uncommitted or untracked files, unpushed commits, a stash of its branch, a process inside it, a held branch. `moai worktree-move-apply` moves only what the plan listed: it re-checks processes and open files, runs `git worktree move` (never with force), reads the moved worktree back, and prints the command that moves each one back.

## Clear them

`moai worktree-remove-plan --integration-ref <ref>` is the read-only removal preview for the worktrees directly in `.claude/worktrees/`: it lists those merged into the integration ref that hold no reservation, no change, no lock, no process and no open file, each with its reasons. A fact it cannot establish keeps the worktree out. `moai worktree-remove-apply` removes the listed worktrees with `git worktree remove` (never with force; the branch stays), after re-checking each one right before the removal. It needs the plan's digest and a permission reference, and the leader runs it only after the user confirms the list.

`moai worktree-gc-plan --integration-ref <ref>` is the read-only plan for the whole clone: per linked worktree it answers `remove`, `trim` (the cargo build folders only) or `skip`, with reasons — a worktree whose head is contained in the integration ref counts as merged. A worktree directly in `.claude/worktrees/` is only trimmed or skipped, never removed. Check two things the plan cannot see: that no open card reservation names the worktree, and that no file in it is held open by another session. `moai worktree-gc-apply` then removes or trims the previewed set.

`moai branch-gc-plan --integration-ref <ref>` previews deleting the merged, unused local branches — merged into the integration ref, no worktree has it, no active card reservation names it, and it is not a preserved ref. `moai branch-gc-apply` runs `git branch -d` for the previewed set (never the forced form) and touches no remote branch. Deleting branches is the user's pick: run the apply only after they confirm.

## See the space

`moai worktree-report <project>` reports the space the worktrees use — their build folders and the temporary `moai-*` folders — facts only, no removal candidates (it sits under Diagnose in the command list, see [Commands](/reference/commands/)). `moai worktree-install-plan --scope <scope>` previews the install command for one scope of the project profile; the command is shown, never run.

## Rules of thumb

- One build folder per worktree: `<worktree>/target/`. Never point two worktrees at one build folder.
- A lane never removes a worktree, by hand or otherwise. Removal goes through a plan/apply pair, which recomputes the plan and refuses to act when its digest differs from the preview's.

## Where to go next

[Cards](/workflow/cards/) is the ledger whose reservations name these worktrees, and [Leader and lane sessions](/workflow/team/) is the round that moves cards through them.
