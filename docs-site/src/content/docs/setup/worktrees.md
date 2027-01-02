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

`moai worktree-new lane-a --branch spec/my-feature-20261201` makes the folder in the primary checkout on the new branch, cut from the integration branch (or from `--base <commit>`), then reads `git worktree list` back and prints the absolute path only when the folder exists on that branch at that base. The name is one plain folder name — lower-case letters, digits and `-`, at most 64 characters, never a path. A taken folder or branch, an unknown base, a link in the way: refused, nothing made. The command only makes and reads back; it has no option to force, delete, prune or move a worktree. `--enforce-limits` refuses the make when the linked-worktree count or the free disk share breaks the slot caps (see Fixed slots below); without it the same breach only warns.

## Fixed slots

`moai worktree-slot` manages fixed slots instead of per-card folders — the per-card folder of `worktree-new` is the flow's usual way, and slots are for when you want the folders to exist before work starts. `worktree-slot plan` lists the slots — `lane-01` to `lane-10`, `audit-1` to `audit-3`, and `seed` — with their state and the caps. `worktree-slot ensure` adds a missing slot detached at a commit and, when the slot has no `target/` while the seed has one, copies the seed's build output into it (an APFS clone on macOS), so the slot's first build starts warm. Past the worktree cap (`--max-worktrees`, 25 by default) or under the free-disk floor (`--min-free-percent`, 10 by default) a slot is refused. One build folder per worktree (`<worktree>/target/`); never point two worktrees at one build folder.

## Move them

`moai worktree-move-plan` previews moving this clone's linked worktrees into a root folder — without `--root`, the primary checkout's `.claude/worktrees`. The preview lists every worktree as `move`, `keep` or `blocked`, with reasons: locked, uncommitted or untracked files, unpushed commits, a stash of its branch, a process inside it, a held branch. `moai worktree-move-apply` moves only what the plan listed: it re-checks processes and open files, runs `git worktree move` (never with force), reads the moved worktree back, and prints the command that moves each one back.

## Clear them

`moai worktree-remove-plan --integration-ref <ref>` is the read-only removal preview for the worktrees directly in `.claude/worktrees/`: it lists those merged into the integration ref that hold no reservation, no change, no lock, no process and no open file. A fact it cannot establish keeps the worktree out. A folder that can be made again no longer keeps a worktree out: a `node_modules` (top level or in a workspace package) with a tracked, unchanged lock file beside it or above it, and a `.next`, `.turbo` or `.astro` folder with a tracked `package.json` beside it — each ignored by git and holding no tracked file. The top-level `node_modules` is listed as `rebuildable_install` with its bytes, the others under `workspace_installs`, and the apply deletes them (never through links) right before `git worktree remove`. An ignored file with a credential name, such as `.env`, keeps the worktree (`secret_name`) unless the primary checkout holds the same bytes at the same path. `moai worktree-remove-apply` removes the listed worktrees with `git worktree remove` (never with force), after re-checking each one right before the removal. It then deletes a removed worktree's branch with `git branch -d` when it is merged, checked out nowhere, named by no active card reservation and not a preserved name. Git can still refuse that delete, for example when the branch is not merged into its upstream (or, without one, into the checked-out branch); the branch then stays, and the answer shows its `branch` entry as `kept` with git's message. It needs the plan's digest and a permission reference, and the leader runs it only after the user confirms the list. A lane never removes a worktree by hand: removal goes through this pair, or happens when the card's head lands (see below). The preview prints one `--line <path>:<code>` for each worktree it lists, and the apply acts on exactly those lines: it recomputes only those worktrees and re-checks each one right before the removal, so a change elsewhere in the repository does not stop it. A line whose worktree changed or is gone since the preview is skipped with its reason and the others go on. The apply refuses and writes nothing when the lines do not match the plan's digest, and it never removes a worktree the lines do not name.

A listed worktree may still hold ignored files beyond build output. The preview says for each one what happens to them: `evidence_moves` names the records (check results and their earlier-run copies, audit findings, lane notes, ignored files under `docs/`) that are moved to `~/.moai/reports/<project>/worktree-evidence/<worktree>/` before the removal, and `disposable_rules` names the kinds of throwaway files that are deleted with the worktree. A check result folder named for its head (`check-affected-<head12>`, and its earlier-run copies) is never deleted: it is moved, or it keeps the worktree. The `evidence_reports` field gives that reports folder, or says why there is none; a worktree whose records cannot be moved stays. The apply reads the files again and refuses a worktree whose records differ from the listed ones.

A landing removes too. When a card closes (`moai card land`, `land-batch`, `land-queue`, `card finish`, `card done`), the worktree its reservation names — directly in `.claude/worktrees/`, on the reserved branch and merged into the integration branch — is judged by the same rules and removed in the same command, without a confirmation step. Its records move to the same reports folder and the merged branch is deleted with `git branch -d`; if git refuses, the branch stays. Any doubt keeps the worktree and its branch, and the step records why.

`moai worktree-gc-plan --integration-ref <ref>` is the read-only plan for the whole clone: per linked worktree it answers `remove`, `trim` (the cargo build folders) or `skip`. A worktree whose head is contained in the integration ref counts as merged; one directly in `.claude/worktrees/` is only trimmed or skipped, never removed. The trim also covers a top-level `node_modules` that a tracked lockfile can rebuild, when nothing else is left beside it. Check the two things the plan cannot see: that no open card reservation names the worktree, and that no file in it is held open by another session. `moai worktree-gc-apply` removes or trims the previewed set.

`moai branch-gc-plan --integration-ref <ref>` previews deleting the merged, unused local branches — merged into the integration ref, no worktree has it, no active card reservation names it, and it is not a preserved ref. `moai branch-gc-apply` runs `git branch -d` for the previewed set (never the forced form) and touches no remote branch. Deleting branches is the user's pick: run the apply only after they confirm.

For the space they use, `moai worktree-report <project>` reports facts only — build folders and the temporary `moai-*` folders, no removal candidates (see [Commands](/reference/commands/)). `moai worktree-install-plan --scope <scope>` previews the install command for one scope of the project profile; the command is shown, never run.

## Where to go next

[Cards](/workflow/cards/) is the ledger whose reservations name these worktrees, and [Leader and lane sessions](/workflow/team/) is the round that moves cards through them.
