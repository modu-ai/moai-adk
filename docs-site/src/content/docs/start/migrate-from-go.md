---
title: Migrating from v3.x to v4.x
description: Move your project and home state from MoAI v3.x (the Go generation) to v4.x (the Rust generation).
sidebar:
  order: 3
---

MoAI has two generations. The **Go generation** (v3.x, written in Go; its latest published release is `v3.1.2`) and the **Rust generation** (v4.x, written in Rust, built from source until the first v4 release; see [Install](/start/install/)) both install a command named `moai`. `moai --version` tells them apart: the v4.x generation's version line ends with `(rust)`. The generations do not update each other, so a machine moving from one to the other moves its state with the mover commands on this page.

## Installing v4 on a machine that has v3

If the `moai` command on your PATH is still v3, a fresh v4 install keeps v3 from shadowing it. The installer script (`install.sh`; `install.ps1` on Windows) installs v4 and links it, then checks which `moai` the shell finds first. When that is v3, it asks **one** question and shows everything it would do with that yes: the v3 file (and the real file behind it when it is a link), the pid of every v3 process still running from that file, and the backup folder for the Go-generation `~/.moai`. On a yes (a terminal answer of `y` or `yes`, or the `--yes` option) it works in this order:

1. **Stops v3.** It sends each v3 process one termination signal (SIGTERM), waits up to 10 seconds and never sends SIGKILL. A process that is still alive after that is only named. Other `moai` programs (v4, a v3 in another folder, an unrelated tool of the same name) and the installer itself are never touched.
2. **Backs up `~/.moai`.** The Go-generation state of your home moves to a backup folder through the same step that `moai update --confirm-home <token>` uses. Nothing is deleted.
3. **Installs the skill and the agents**, the same step `moai update` does.
4. **Renames the v3 file** inside its own folder to `moai.v3-backup-<UTC>` (on Windows `moai.v3-backup-<UTC>.exe`). A link is renamed and the file it points to stays where it is. The installer prints the one-line command that undoes the rename.

On a no, with no terminal to ask at and no `--yes`, or when the folder of the v3 file is not writable, nothing changes and the installer prints the exact commands so you can run them yourself. It never uses `sudo` and never overwrites an existing backup name. Windows has no equivalent of SIGTERM, so `install.ps1` prints the pid and the `Stop-Process` command instead of stopping the process, and still renames the file after your yes; the Windows script has not been run on Windows yet (`not_verified`).

When it is done the installer says whether the v4 `moai` is now the first on PATH and, if not, prints the exact line that puts it there. Project folders are not touched, because the installer does not know them: run `moai update` in each project to move its v3 `.moai/` (the plan comes first and writes nothing).

If you update from inside v3 instead, a v3 `moai update` that fetches v4 leaves the v4 binary and its package under `~/.moai/versions/<version>/`; v4 sets itself up there and the path you started from becomes a link to it. The backup that v3 made (`moai.backup.<unix>`) is kept, and the output names it with the command that restores v3. When that cannot be done (the path is a link, you cannot write there, or the disk fails), nothing changes and the output shows the install command `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`.

## The state folder rule

A plain Rust-generation command keeps project state in the project's `.moai/` folder and user state in the `.moai/` folder of your home (`~/.moai/`). Before it changes anything in a `.moai/`, it reads the **markers** (small files inside the folder that record which generation owns it) and writes only when they say Rust. A plain command that would write into a folder holding Go-generation files, one a stopped move left half-done, or one that cannot be used, refuses and writes nothing, so running Rust-generation commands on a machine that still has Go state changes nothing. A **mover** (one of the migration commands below, which deliberately convert Go-generation state) does write across that line, and only after its checks pass.

## Plan, apply, revert — the pattern every mover follows

```mermaid
flowchart TD
    plan["Plan<br/>prints the preview and a digest,<br/>writes nothing"] --> read["You read the preview<br/>path by path"]
    read --> apply["Apply<br/>takes the digest,<br/>moves the bytes"]
    apply --> receipt["Receipt<br/>what moved, recorded"]
    receipt --> revert["Revert<br/>puts every byte back<br/>from the receipt"]
```

Every mover is a **plan → apply** pair: the plan step prints the preview (every file it would read, move or rewrite, with where each goes) plus a **digest** (a checksum over that preview). The apply step refuses to run without the plan's digest, so what is applied is always exactly what was previewed. The apply writes a **receipt** (the record of what actually moved, kept beside the backup), and the revert step (most movers have one, with its own plan first where a move has one) reads that receipt and puts every byte back. Movers delete nothing: moved originals go to a backup folder and stay there.

## The movers, grouped

### Project state

- `moai go-state-plan`, `moai go-state-apply`: preview, then move, the Go-era `.moai/` folder of the project to a backup beside it (`.moai-backup`, or `.moai-backup-<UTC>` when that name is taken). `moai go-state-revert-plan` and `moai go-state-revert` preview and undo a folder move.
- `moai go-residue-apply`, `moai go-residue-revert`: move the chosen Go-generation leftovers (files the `go-state-plan` preview found that both generations could use) into a backup under `.moai/backups/`, and put them back. Nothing outside the picked set moves.
- `moai go-hooks-plan`, `moai go-hooks-apply`, `moai go-hooks-revert`: replace the Go-era project **hooks** (small scripts an older setup wrote into the host's settings, which the host runs at fixed moments) with this generation's set, and undo the replacement.
- `moai go-settings-plan`, `moai go-settings-apply`, `moai go-settings-revert`: clean the Go-era settings keys (settings entries the Go generation wrote that the Rust generation does not read) from the project settings, and undo the clean-up.

### Home state

- `moai home-state-plan`, `moai home-state-apply`, `moai home-state-revert`: preview, move, and undo a move of the Go-era `~/.moai/` folder of your home.
- `moai home-retire-plan`, `moai home-retire-apply`, `moai home-retire-revert`: retire the Go items in `~/.moai` (set aside what the Go generation left there), and undo a retire.
- `moai home-archive-plan`, `moai home-archive-apply`, `moai home-archive-revert`: archive an earlier state folder of your home under `~/.moai/archive`, and undo the archive.
- `moai layout-plan`, `moai layout-apply`: move the per-project stores (the records a project accumulates: its receipts, its outbox and its claim journal) into the home layout: copy, verify the copies, then switch. The originals are not deleted, so the default stays the project side until this opt-in runs.

### Data

- `moai migrate-plan`, `moai migrate-apply`: migrate Go MoAI data on a **test HOME** (an explicitly supplied temporary home directory marked as a rehearsal fixture). The commands refuse your real home, so a migration rehearsal cannot touch live data; a run against a real home is a separate, confirmed step.
- `moai migrate-recovery-plan`, `moai migrate-recover`: preview and remove the imports one migration apply made.
- `moai skills-legacy`: list the legacy `moai-*` skill folders found on the machine, so old skill copies can be cleaned by hand.

### Instruction files

The **instruction files** are the files a host loads at session start: `CLAUDE.md`, `AGENTS.md` and their local companions.

- `moai agents-merge-plan`, `moai agents-merge-apply`, `moai agents-merge-revert`: merge `AGENTS.local.md` into `CLAUDE.local.md`, and undo the merge.
- `moai claude-md-plan`, `moai claude-md-apply`, `moai claude-md-revert`: preview the old instruction files and the project lines they hold, replace them with the new ones, and undo a replacement.

## Safety notes

- Run the plan first, read every path it names, then apply. The apply is bound to the plan's digest, so a preview read carelessly is still the preview that gets applied.
- A mover refuses to write when the state is a Go-generation folder, when a previous move was left interrupted, or when the folder cannot be written. It also refuses when a path it would touch is a link, and it stops at the first failed write rather than continuing past it.
- Every byte is kept. Moves go to backups, applies record receipts, reverts restore from receipts, and nothing is deleted by a mover itself.
- The data migration refuses your real home outright; it rehearses on a test HOME you supply.
