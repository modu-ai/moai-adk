---
title: Cleanup
description: Free up space and archive leftover files. Every step previews first, applies only from the preview, and keeps the bytes where it can.
sidebar:
  order: 2
---

The cleanup commands follow one rule: **run the plan first, read every path it names, then apply.** A plan writes nothing. An apply acts only on the previewed set and refuses when the digest or token you pass no longer matches. Most applies move files to an archive or holding folder instead of deleting them, and where a family has an undo command, it puts the bytes back.

```mermaid
flowchart TD
    plan["Plan<br/>previews every item,<br/>writes nothing"] --> read["You read the preview<br/>item by item"]
    read --> apply["Apply<br/>acts only on the previewed set,<br/>bound to its digest or token"]
    apply --> revert["Undo<br/>where the family has one,<br/>puts the bytes back"]
```

## HOME leftovers

`moai cleanup-plan <HOME> <STAGE>` previews archiving leftover MoAI files in HOME: files in the host `moai` skill folders that the staged package no longer carries, Go-era `moai-*` skills and agents, and Go `~/.moai` leftovers. An item is `archive` only when it is proven unchanged, by the host receipt or the Go user-asset manifest. Otherwise it is `keep`, with a reason. Secrets are never read and links are never followed. The `<STAGE>` argument is the staged package: a package folder that carries `SKILL.md`, the same folder `update-plan` reads (see [Update and recovery](/setup/update/)).

`moai cleanup-apply` recomputes that plan. Only when its `confirm_token` equals the one you pass does it move every `archive` item into a new folder `<state>/cleanup/<UTC>`, beside a `manifest.tsv` and a `receipt.json`. It refuses before moving anything when an item is on another file system, and it deletes nothing.

Two commands undo one cleanup. `moai cleanup-revert-plan --stamp <STAMP> <HOME>` reads the receipt of the cleanup named by its archive folder name and lists each item as `restore` (archived, unchanged, original place free), `done` (already back), `conflict` (something is at the original path) or `missing` (the archived copy is gone or changed). `moai cleanup-revert --stamp <STAMP> <HOME>` then moves every archived item back. One `conflict` or `missing` item makes it refuse the whole revert before anything moves. Items already back are skipped, so a rerun is safe.

## The home folder, item by item

The **tidy** family looks inside `~/.moai/` (the HOME state folder) entry by entry:

- `moai tidy-inventory <HOME>` lists every top-level entry with its class (`owned_live`, `owned_stale`, `retired_tool`, `other_product`, `unknown` or `protected`), its size, its newest change and the reason. It adds one row for each folder kind that grows (reports, logs, evidence, worktrees, build, receipts) with its count, its size and the thresholds it passes. A key, a credential, a link or a special file is listed from its own directory data and never opened or followed.
- `moai tidy-plan <HOME>` previews the tidy. Each candidate has an action (`archive`, `delete` or `keep`), the rule that made it a candidate and the reason it is kept. What needs git proof is kept as `proof_pending`. Another product's entries, unknown entries and protected entries are never offered. The only `delete` it offers is an empty folder of a retired tool. The answer carries a `digest` of the candidate list.
- `moai tidy-apply <HOME> --confirm <DIGEST> --pick <PATH> …` acts only on the picked items, and only when the plan's digest still equals `--confirm`. An `archive` item is packed into `~/.moai/archive/<UTC>` as a compressed archive with a `list.json`. The archive is read back and compared with the list and the source before any file is removed, one by one. A folder is removed only when it is empty, never recursively. An item with a secret-shaped name, a link, or a special or unreadable part is skipped whole, and so is a retired-tool item while a Go session may be live. Nothing outside `~/.moai/` changes.
- `moai tidy-restore <HOME> --archive <NAME> --pick <PATH> …` puts the files of a tidy archive back. Each item is checked whole against its `list.json` before any of its files is written, and every file is created only where nothing exists, with the listed mode and time. It never overwrites or removes what exists, and it keeps the archive.

## Reports out of the repository

Reports belong under `~/.moai/reports/<project>/`, outside the repository (see [Files and folders](/reference/files/)). A project that collected reports inside itself moves them out in two steps. `moai reports-move-plan <PROJECT>` previews moving the files git does not track under the project's `.moai/reports` folder, and under the reports folder of an earlier state folder where one exists, to `~/.moai/reports/<project>` with the same relative paths. A file git tracks stays where it is and is only counted. A destination name that already exists is kept and counted as skipped. The project must be a git repository, otherwise the plan is `blocked` and plans no move. `moai reports-move-apply` moves what the plan listed after you confirmed it. The plan is made again first, so a file added, moved or tracked since the preview makes it stale and nothing moves. Folders it creates are owner-only and moved files lose their group and other permission bits. Running it again moves nothing.

## Space you can free

`moai optimize-plan <PROJECT> --integration-ref <REF>` is the read-only first step. It previews space that can be freed: linked worktrees after their merge (squash merges included), cargo build folders under the roots you name with `--build-root`, and reports. Each row shows its size, last change, retention, the reasons it is kept and how to restore it. A worktree is a `remove` candidate only with an independent-audit PASS for its exact head. A live claim, a HOLD or a part the plan cannot observe keeps it. The command deletes nothing. The removal itself is `moai worktree-gc-apply` after you confirm (see [Worktrees](/setup/worktrees/)).

The **hygiene** pair moves lane-work leftovers to a holding folder instead of deleting them. `moai hygiene-plan <PROJECT> --integration-ref <REF>` lists what may move to `~/.moai/holding/<UTC date>/`: linked worktrees that `worktree-gc-plan` would remove (merged, clean, unused, idle), and cargo build outputs sitting directly in the temporary folder (a top `CACHEDIR.TAG`, untouched for 2 days, no process working in it or naming it). Each item is `hold` or `keep` with its reason, and a fact that cannot be read keeps the item. The answer carries a `plan_digest`. `moai hygiene-apply` recomputes the plan and refuses unless the digest matches. It re-checks each `hold` item for use right before it moves (a working folder, a command line, open files), writes the item's manifest line, and then moves it with one rename on the same file system, never a copy. An item that is in use or cannot be renamed is skipped and reported. Moved worktrees are pruned from git's list.

## Where to go next

[Files and folders](/reference/files/) is the layout these commands tidy, [Update and recovery](/setup/update/) holds the recovery and repair pair for a half-done update, and [Migrating from v3.x to v4.x](/start/migrate-from-go/) covers moving a Go-generation project.
