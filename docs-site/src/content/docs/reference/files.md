---
title: Files and folders
description: Where MoAI keeps its state — the project and HOME state folders, the files it generates, and the skill package it ships.
sidebar:
  order: 3
---

MoAI's writes land in three kinds of places, and knowing which is which explains most of the rest: the **state folders** (the folders where MoAI keeps its records and settings), the **generated files** (the files MoAI's apply steps write into a project, each with its own plan → apply pair), and the **skill package** (the instruction package every session loads, developed at `skills/moai/` in this repository and copied onto hosts by `moai update`).

## The state folders

A plain `moai` command keeps project state in the project's `.moai/` folder and user state in the `.moai/` folder of your home (`~/.moai/`). The layout:

```mermaid
flowchart TB
    proj["your project checkout"] --> pm["<project>/.moai/<br/>project.yaml, specs/, per-project stores"]
    proj --> legacy["<project>/.moai-cli/<br/>the earlier generation's folder;<br/>read where it exists,<br/>never created or deleted"]
    home["your home folder"] --> hm["~/.moai/<br/>vault, projects/, reports/, versions"]
```

Inside the project's `.moai/`:

- `project.yaml` — the project profile (see [Project setup](/workflow/project-setup/)).
- `specs/<SPEC-ID>/spec.md` — the SPECs (see [SPEC and TDD](/workflow/spec-and-tdd/)).
- the per-project stores — the records a project accumulates as it works: receipts, the outbox of durable messages bound for the forge, the journal of claims (see [Move from the Go generation](/start/migrate-from-go/); `layout-plan` and `layout-apply` can move these into the home layout).
- `backups/` — where a `go-residue-apply` moves leftovers it picked.

Inside `~/.moai/`:

- `projects/<project>/ledger.db` — the card ledger database (what `moai card` reads and writes; `moai ledger-status` prints the exact path).
- `reports/<project>/` — reports, always outside the repository. Reports that accumulated inside a project move there with `reports-move-plan` and `reports-move-apply` (see [Cleanup](/help/cleanup/)).
- `vault/` — the encrypted provider-key store (see [Keys and models](/setup/keys-and-models/)).
- `versions/<version>/bin/moai` and `path/` — a release install keeps every version side by side and links the `moai` command from `path/` (see [Install](/start/install/)).
- `archive/` — where home-archive moves and `tidy-apply` packs what it archives; `cleanup-revert` and `tidy-restore` read it back.
- `holding/<UTC date>/` — where `hygiene-apply` moves lane-work leftovers instead of deleting them (see [Cleanup](/help/cleanup/)).
- `hook-config.toml` — the hook config file a refusal names when a rule that is off by default needs turning on (see [Claude Code and git settings](/setup/host-settings/)).

One older folder can still sit beside these: a project that began on the earlier RC generation keeps its `.moai-cli/` folder, and a plain command reads it where it exists — `check-tree` warns about its tracked contents, `reports-move-plan` moves its untracked reports — but never creates it and never deletes it.

## Generated files

The files MoAI generates into a project each come from a **plan → apply** pair: the plan prints the preview and writes nothing; the apply writes exactly the previewed set, only with the preview's digest; where a pair has a third command, revert undoes one apply. The generated pieces:

- the managed section at the end of the project's `CLAUDE.md` — `moai agents-plan` previews it, `moai agents-apply` writes it, regenerated from the profile ([Project setup](/workflow/project-setup/)).
- the project's generated agent and skill files — `moai generation-plan` previews them, `moai generation-apply` writes them. The record of which files these apply steps own is the **generation manifest** (the project's record of the files MoAI's apply steps own, with the build that last applied them); the project update reads and tidies it.
- the hook set in the project's `.claude/settings.json` — `moai hooks-plan` previews it, `moai hooks-apply` writes it, `moai hooks-revert` undoes one applied set ([Claude Code and git settings](/setup/host-settings/)).

## The skill package

The **skill package** is the `moai` skill: the folder `skills/moai/` in this repository — `SKILL.md`, its references, templates and scripts — that `moai update` copies into the hosts it finds. Three copies exist by policy and are kept identical: the source in the repository, the user copy under the host's skills folder (for Claude Code, `~/.claude/skills/moai/`), and a project-local copy where a project opts into one.

The commands around it:

- `moai package-inspect <PACKAGE>` inspects a skill package's digests — the per-file hashes that say what the package contains, byte for byte.
- `moai package-resolve <PROJECT>` resolves which skill package a project uses: the profile can pin a repository package, or fall back to the user package — the answer says which one applies.
- `moai project-skill-plan <PROJECT>` previews project copies of the moai skill (a typed request on standard input; it writes nothing). `moai project-skill-apply` copies the staged skill into the project's host folders — only with `opt_in` in the request, and, with `--plan-digest` and `--permission-reference`, only the plan printed for this project and package. `moai project-skill-revert` undoes one applied copy from its rollback receipt.
- `moai skill-manifest check` answers whether `skills/moai/references/source-manifest.json` — the **source manifest**, the table that pairs every file under `skills/moai/` with its sha256 and a hand-written origin — still matches the package files; `moai skill-manifest write` recomputes every hash, keeps the `origin` entries and the key order, and drops only the entry of a file that is gone. A person's `origin` is never chosen by the command: an origin that differs between merge sides, a file with no entry, or a duplicated key is an error that names it, and nothing is written.
- `moai manifest-merge-driver` is the git merge driver of that manifest — run by git during a merge, not by hand. It joins the two sides of the manifest three-way, takes a both-sides-changed file's hash from git's own merge of that file, and only when it cannot decide does it leave git's text merge and exit non-zero. It is registered once per clone with the merge-driver line the repository's `docs/agents-md-maintenance.md` carries.

## Where to go next

[Project setup](/workflow/project-setup/) is the profile the state folders hold, [Update and recovery](/setup/update/) keeps the host copies current, [Documentation](/workflow/docs/) keeps the translations of this site in sync, and [Commands](/reference/commands/) lists every command named on this page.
