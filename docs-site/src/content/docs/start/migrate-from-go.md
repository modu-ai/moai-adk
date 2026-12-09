---
title: Migrating from v3.x to v4.x
description: Move your project and home state from MoAI v3.x (the Go generation) to v4.x (the Rust generation).
sidebar:
  order: 3
---

Two generations of MoAI install a command named `moai`: the **Go generation** (v3.x; its latest published release is `v3.1.2`) and the **Rust generation** (v4.x, built from source until the first v4 release; see [Install](/start/install/)). `moai --version` tells them apart — the v4 line ends with `(rust)` — and the generations do not update each other, so a machine that moves from one to the other moves its state with the mover commands on this page.

## Installing v4 on a machine that has v3

If the `moai` on your PATH is still v3, a fresh install keeps it from shadowing v4. The installer script (`install.sh`; `install.ps1` on Windows) installs and links v4 first, then checks which `moai` the shell finds first. When that is v3, it asks two questions, each showing what a yes does, and on macOS and Linux it works in this order:

1. **Installs and links v4.** Nothing of v3 changes yet.
2. **Asks about v3, then stops it.** The first question shows the v3 file (and the real file behind it when it is a link), the pid of every v3 process still running from that file, and the name the file would get. On a yes each of those processes gets one termination signal (SIGTERM), and the installer waits up to 10 seconds. It never sends SIGKILL: a process still alive after that is only named. Other `moai` programs and the installer itself are never touched.
3. **Asks about the skill and the agents, and backs up `~/.moai`.** The second question shows where the skill and the agents go and — when your home state folder still holds Go-generation files — the dated backup folder they move to; nothing is deleted. On a yes the installer runs `moai update --confirm-home <token>` to move those files, then `moai update --confirm <digest>` to install the skill and the agents. `--yes` answers both questions.
4. **Renames the v3 file, last.** On a yes to the first question, the v3 file is renamed inside its own folder to `moai.v3-backup-<UTC>`; a link is renamed and the file it points to stays where it is. The installer prints the one-line command that undoes the rename, and says whether the v4 `moai` is now first on PATH.

Each question is answered on its own. A no at the first leaves the v3 file and its processes alone and prints the exact `mv` command; a no at the second writes nothing to your home folder and prints `moai update --confirm-home <token>` and `moai update` to run yourself. With no terminal to ask at and no `--yes`, both are treated as a no. The installer never uses `sudo` and never overwrites an existing backup name.

On Windows `install.ps1` has no polite stop signal to send, so it ends no process: a running file can be renamed and the processes keep running from the moved file. Its order differs too — it installs the skill and the agents (with the same home backup step) first, then asks one question about v3 that shows the pids still running, renames the file to `moai.v3-backup-<UTC>.exe` on a yes, and prints the `Stop-Process` command for you to run yourself. The Windows script has not been run on Windows yet (`not_verified`).

## `moai update` from v4

From v4, `moai update` offers the same for a v3 that is first on PATH, but the stop step applies only with `moai update --confirm-go-aside <token>`: the token is a digest of exactly what the preview showed, so a process that started after the preview makes it stale and you preview again. The confirmed run sends SIGTERM once to each of those processes, waits up to 10 seconds, sends nothing else, names any process that still runs, then renames the file inside its own folder to `moai.v3-backup-<UTC>`. It runs alone, and a plain yes at the terminal question never applies it. On Windows it signals no process. Project folders are not touched, because the installer does not know them: run `moai update` in each project to move its v3 `.moai/` (the plan comes first and writes nothing).

If you update from inside v3 instead, the v3 `moai update` fetches v4, and v4's first run settles itself: it copies itself to `~/.moai/versions/<version>/bin/moai` together with the skill and agents it carries, and links `~/.moai/path/moai` to that copy. The backups v3 made (`moai.backup.<unix>`) are never removed; the output names the newest one and the command that puts it back. Four things stop it short:

- The old path cannot be replaced by a link: v4 stays at the old path, the install still finishes, and the output gives the reason and the command that links it by hand.
- A path it would write (or a folder above it) is a link, cannot be written, or an installed `bin/moai` of that version differs from the running binary: it writes nothing outside its own stage folder and prints the install command `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`.
- The link rename fails, or the link read back does not name the new version: the previous `~/.moai/path/moai` stays as it was, only what this run created is removed, and the install command is printed.
- `~/.moai` still holds v3 files: nothing settles and nothing in `~/.moai` changes. It prints `moai update --confirm-home <token>` together with the install command; that clean-up is the second question's step, described above.

## The state folder rule

A plain v4 command keeps project state in the project's `.moai/` folder and user state in `~/.moai/`. Before it writes into a `.moai/`, it reads the **markers** (small files inside the folder that record which generation owns it) and writes only when they say Rust. A plain command that would write into a folder holding Go-generation files, one a stopped move left half-done, or one that cannot be used, refuses and writes nothing. A **mover** (the migration commands below) crosses that line deliberately, and only after its checks pass.

## Plan, apply, receipt, revert

Every mover follows one pattern. The **plan** step prints the preview — every file it would read, move or rewrite, with where each goes — plus a **digest** (a checksum over that preview), and writes nothing. The **apply** step takes that digest and moves the bytes; it refuses without the digest, so what is applied is always exactly what was previewed. The apply writes a **receipt** (the record of what actually moved, kept beside the backup), and the **revert** step reads that receipt and puts every byte back. Movers delete nothing: moved originals go to a backup folder and stay there.

## The movers

### Project state
- `moai go-state-plan`, `moai go-state-apply`: preview, then move, the project's Go-era `.moai/` to a backup beside it (`.moai-backup`, or `.moai-backup-<UTC>` when that name is taken). `moai go-state-revert-plan` and `moai go-state-revert` preview and undo a folder move.
- `moai go-residue-apply`, `moai go-residue-revert`: move the picked Go-generation leftovers (files the `go-state-plan` preview found that both generations could use) into a backup under `.moai/backups/`, and put them back. Nothing outside the picked set moves.
- `moai go-hooks-plan`, `moai go-hooks-apply`, `moai go-hooks-revert`: replace the Go-era project **hooks** (small scripts an older setup wrote into the host's settings) with this generation's set, and undo the replacement.
- `moai go-settings-plan`, `moai go-settings-apply`, `moai go-settings-revert`: clean the Go-era settings keys from the project settings, and undo the clean-up.

### Home state
- `moai home-state-plan`, `moai home-state-apply`, `moai home-state-revert`: preview, move, and undo a move of the Go-era `~/.moai/` of your home.
- `moai home-retire-plan`, `moai home-retire-apply`, `moai home-retire-revert`: retire the Go items in `~/.moai` (set aside what the Go generation left there), and undo a retire.
- `moai home-archive-plan`, `moai home-archive-apply`, `moai home-archive-revert`: archive an earlier state folder of your home under `~/.moai/archive`, and undo the archive.
- `moai layout-plan`, `moai layout-apply`: move the per-project stores (the records a project accumulates: receipts, outbox, claim journal) into the home layout: copy, verify the copies, then switch. The originals are not deleted, so the project side stays the default until this opt-in runs.

### Data
- `moai migrate-plan`, `moai migrate-apply`: migrate Go MoAI data on a **test HOME** (a temporary home directory you supply, marked as a rehearsal fixture). The commands refuse your real home outright.
- `moai migrate-recovery-plan`, `moai migrate-recover`: preview and remove the imports one migration apply made.
- `moai skills-legacy`: list the legacy `moai-*` skill folders found on the machine, so old skill copies can be cleaned by hand.

### Instruction files
The **instruction files** are the files a host loads at session start: `CLAUDE.md`, `AGENTS.md` and their local companions.

- `moai agents-merge-plan`, `moai agents-merge-apply`, `moai agents-merge-revert`: merge `AGENTS.local.md` into `CLAUDE.local.md`, and undo the merge.
- `moai claude-md-plan`, `moai claude-md-apply`, `moai claude-md-revert`: preview the old instruction files and the project lines they hold, replace them with the new ones, and undo a replacement.

## Safety notes

- Run the plan first and read every path it names; the apply is bound to the plan's digest, so a preview read carelessly is still the preview that gets applied.
- A mover refuses to write when the state is a Go-generation folder, when a previous move was left interrupted, when the folder cannot be written, or when a path it would touch is a link; it stops at the first failed write.
- Every byte is kept: moves go to backups, applies record receipts, reverts restore from receipts, and no mover deletes anything itself.
- The data migration refuses your real home; it rehearses on a test HOME you supply.

**Next:** run the plan command for the state you move, read every named path, then apply.
