---
title: Migrating from v3.x to v4.x
description: Move your project and home state from MoAI v3.x (the Go generation) to v4.x (the Rust generation).
sidebar:
  order: 3
---

MoAI has two generations. The **Go generation** (v3.x, written in Go; its latest published release is `v3.1.2`) and the **Rust generation** (v4.x, written in Rust, built from source until the first v4 release; see [Install](/start/install/)) both install a command named `moai`. `moai --version` tells them apart: the v4.x generation's version line ends with `(rust)`. The generations do not update each other, so a machine moving from one to the other moves its state with the mover commands on this page.

## Installing v4 on a machine that has v3

If the `moai` command on your PATH is still v3, a fresh v4 install keeps v3 from shadowing it. The installer script (`install.sh`; `install.ps1` on Windows) installs v4 and links it, then checks which `moai` the shell finds first. When that is v3, it asks two questions, each showing what a yes will do, and does the work in this order (macOS and Linux):

1. **Installs and links v4.** Nothing of v3 changes yet.
2. **Asks about v3, then stops it.** The first question shows the v3 file (and the real file behind it when it is a link), the pid of every v3 process still running from that file, and the name the file would get. On a yes (a terminal answer of `y` or `yes`, or the `--yes` option) each of those processes gets one termination signal (SIGTERM), and the installer waits up to 10 seconds. It never sends SIGKILL: a process still alive after that is only named. Other `moai` programs (v4, a v3 in another folder, an unrelated tool of the same name) and the installer itself are never touched.
3. **Asks about the skill and the agents, and backs up `~/.moai`.** The second question shows where the skill and the agents go. When your home state folder still holds Go-generation files, it also shows where they move: a dated backup folder, and nothing is deleted. On a yes the installer runs `moai update --confirm-home <token>` to move those files, then `moai update --confirm <digest>` to install the skill and the agents. `--yes` answers both questions.
4. **Renames the v3 file, last.** If you said yes to the first question, the v3 file is renamed inside its own folder to `moai.v3-backup-<UTC>`. A link is renamed and the file it points to stays where it is. The installer prints the one-line command that undoes the rename, links `moai` again if the v3 file sat in the link folder, and says whether the v4 `moai` is now the first on PATH.

Each question is answered on its own. A no at the first one leaves the v3 file and its processes alone and prints the exact `mv` command. A no at the second one writes nothing to your home folder and prints `moai update --confirm-home <token>` and `moai update` to run yourself. With no terminal to ask at and no `--yes`, both are treated as a no. When the folder of the v3 file is not writable, or the backup name is already taken, the v3 file is left alone and the exact command is printed. The installer never uses `sudo` and never overwrites an existing backup name.

On Windows `install.ps1` has no polite stop signal to send, so it ends no process, and its order differs from the list above: it installs the skill and the agents (with the same home backup step) first, then asks one question about v3 that shows the pids still running, renames the file to `moai.v3-backup-<UTC>.exe` on a yes (a running file can be renamed and the processes keep running from the moved file), and prints the `Stop-Process` command for you to run yourself. The Windows script has not been run on Windows yet (`not_verified`).

`moai update` from v4 offers the same for a v3 that is first on PATH. Its preview adds a step that names the v3 file (and the real file behind a link), the pids still running from it and the name it would get. Only `moai update --confirm-go-aside <token>` applies that step, never the plain yes at the terminal question, because ending a process cannot be undone. The token is a digest of exactly what the preview showed, so a process that started after the preview makes it stale and the update asks you to preview again. The confirmed run sends SIGTERM once to each of those processes, waits up to 10 seconds, sends nothing else, names any process that still runs, and then renames the file inside its own folder to `moai.v3-backup-<UTC>`. It runs alone and cannot be combined with another confirm option. On Windows it signals no process.

Project folders are not touched, because the installer does not know them: run `moai update` in each project to move its v3 `.moai/` (the plan comes first and writes nothing).

If you update from inside v3 instead, the v3 `moai update` that fetches v4 puts the v4 binary at the path you started from. Its first run then settles in: it copies itself to `~/.moai/versions/<version>/bin/moai` together with the skill and the agents it carries, points `~/.moai/path/moai` at that copy and, on a platform with links, replaces the old path with a link to `~/.moai/path/moai`. The next `moai update` works from there. The backups v3 made (`moai.backup.<unix>`) are never removed; the output names the newest one and the command that puts it back. Four things can stop it short:

- If the old path cannot be replaced by a link, the v4 binary stays at the old path, the install still finishes, and the output gives the reason and the command that links it by hand.
- If a path it would write (or a folder above it) is a link, is not a regular file or folder, or cannot be written, or if an installed `bin/moai` of that version differs from the running binary, it writes nothing outside its own stage folder and names the path or prints the install command `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`, and the update exits with an error.
- If the link rename fails or the link read back does not name the new version, the previous `~/.moai/path/moai` stays as it was, only what this run created is removed, the install command is printed and the update exits with an error.
- If `~/.moai` still holds v3 files, the first run settles nothing and changes nothing in `~/.moai`. It prints the home clean-up command `moai update --confirm-home <token>` together with the install command, and the update exits with an error. Run the install command: its second question names that clean-up and its backup folder, as described above.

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
