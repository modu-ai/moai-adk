---
title: Cleanup
description: Free up space and archive leftover files — every step previews first, applies from the preview, and keeps the bytes so it can undo.
sidebar:
  order: 2
---

MoAI keeps bytes: moves go to backups, applies write receipts, and reverts read those receipts back. That is why cleanup on this page is not deletion. Every family follows one rule of thumb: **always run the plan first, read every path it names, then apply** — and the archives keep every byte, so a revert can put them back.

```mermaid
flowchart TD
    plan["Plan<br/>previews every item,<br/>writes nothing"] --> read["You read the preview<br/>item by item"]
    read --> apply["Apply<br/>acts only on the previewed set,<br/>bound to its digest or token"]
    apply --> revert["Revert<br/>puts the bytes back<br/>from the receipt or archive"]
```

## HOME leftovers

`moai cleanup-plan <HOME> <STAGE>` previews archiving leftover MoAI files in HOME: files in the host `moai` skill folders that the staged package no longer carries, Go-era `moai-*` skills and agents, and Go `~/.moai` leftovers. Each item is `archive` only when proven unchanged — by the host receipt or the Go user-asset manifest — otherwise `keep` with a reason. Secrets are never read and links never followed; the preview writes nothing. The `<STAGE>` argument is the **staged package** (a package directory carrying `SKILL.md`, the same folder `update-plan` reads — see [Update and recovery](/setup/update/)).

`moai cleanup-apply` recomputes that plan and, only when its `confirm_token` matches the one you pass, moves every archive item into a new folder under the state folder — `<state>/cleanup/<UTC>` — beside a `manifest.tsv` and a `receipt.json`. It refuses before moving anything when an item sits on another file system, and it deletes nothing.

Two commands undo one cleanup. `moai cleanup-revert-plan --stamp <STAMP> <HOME>` reads the receipt of the cleanup named by its archive folder name and lists each item as `restore` (archived, unchanged, original free), `done` (already back), `conflict` (something is at the original path) or `missing` (the archived copy is gone or changed). `moai cleanup-revert --stamp <STAMP> <HOME>` then moves every archived item back: any `conflict` or `missing` item refuses the whole revert before anything moves, and items already back are skipped, so a rerun is safe.

## The home folder, item by item

The **tidy** family looks inside `~/.moai/` (the HOME state folder) entry by entry:

- `moai tidy-inventory <HOME>` lists every top-level entry with its class — `owned_live`, `owned_stale`, `retired_tool`, `other_product`, `unknown` or `protected` — with size, newest change and the reason, plus one row per folder kind that grows (reports, logs, evidence, worktrees, build, receipts) with its count, size and the thresholds it passes. A key, a credential or a link is listed by its own directory data only and never opened.
- `moai tidy-plan <HOME>` previews the tidy: each candidate carries an action (`archive`, `delete` or `keep`), the rule that made it a candidate, and the reason it is kept. What needs git proof is kept as `proof_pending`; another product's entries, unknown entries and protected entries are never offered. The only `delete` it ever offers is an empty folder of a retired tool. The answer carries a `digest` of the candidate list.
- `moai tidy-apply <HOME> --confirm <DIGEST> --pick <PATH> …` acts only on the picked items, and only when the plan's digest still matches. An archive item is packed, compressed, into `~/.moai/archive/<UTC>` with a `list.json`, read back, and compared against the list and the source before any file is removed — a folder only when empty, never recursively. An item with a secret-shaped name, a link, a special or unreadable part is skipped whole, and so is a retired-tool item while a Go session may be live. Nothing outside `~/.moai/` changes.
- `moai tidy-restore <HOME> --archive <NAME> --pick <PATH> …` puts the files of a tidy archive back. Each item is checked whole against its `list.json` before any of its files is written; every file is created only where nothing exists, with the listed mode and time. It never overwrites or removes what exists and it keeps the archive.

## Reports out of the repository

Reports belong under `~/.moai/reports/<project>/`, outside the repository (see [Files and folders](/reference/files/)). A project that accumulated reports inside itself moves them out in two steps: `moai reports-move-plan <PROJECT>` previews moving the files git does not track under the project's `.moai-cli/reports` and `.moai/reports` folders to the home folder, with the same relative paths — a file git tracks stays where it is and is only counted, and a destination name that already exists is kept and counted as skipped. `moai reports-move-apply` moves what the plan listed after you confirmed it: the plan is re-made first, so a file added, moved or tracked since the preview makes it stale and nothing moves. Folders it creates are owner-only, and running it again moves nothing.

## Space you can free

`moai optimize-plan <PROJECT> --integration-ref <REF>` is the read-only first step: it previews space that can be freed — linked worktrees whose head is already merged into the integration ref (squash merges included), cargo build folders under the roots you name, and reports — each with its size, last change, retention, the reasons it is kept, and how to restore it. A worktree is a `remove` candidate only with an independent-audit PASS for its exact head; a live claim, a HOLD or a part the plan cannot observe keeps it. A worktree that sits directly under the repository's `.claude/worktrees/` is never a `remove` candidate — the plan trims its cargo build folders or skips it whole. The command deletes nothing — the removal itself stays with `moai worktree-gc-apply` after you confirm (see [Worktrees](/setup/worktrees/)).

The **hygiene** pair moves lane-work leftovers to a holding folder instead of deleting them. `moai hygiene-plan <PROJECT> --integration-ref <REF>` lists what may move to `~/.moai/holding/<UTC date>/`: linked worktrees `worktree-gc-plan` would remove (merged, clean, unused, idle) and cargo build outputs sitting directly in the temporary folder — each item `hold` or `keep` with its reason, and a fact that cannot be read keeps the item. `moai hygiene-apply` re-computes the plan, refuses unless the digest matches, re-checks each `hold` item for use right before it moves (a working folder, a command line, open files), writes its manifest line, then moves it with one same-file-system rename — never a copy. An item in use or unrenamable is skipped and reported; moved worktrees are pruned from git's list.

## Where to go next

[Files and folders](/reference/files/) is the layout these commands tidy, [Update and recovery](/setup/update/) is the recovery and repair pair for a half-done update, and [Migrate from Go](/start/migrate-from-go/) is the page for the older-generation movers these clean-ups run behind.
