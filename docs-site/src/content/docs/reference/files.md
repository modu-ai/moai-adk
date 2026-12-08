---
title: Files and folders
description: Where MoAI keeps its state, the project and HOME state folders, the files it generates, and the skill package it ships.
sidebar:
  order: 3
---

MoAI's writes land in three kinds of places, and knowing which is which explains most of the rest: the **state folders** (the folders where MoAI keeps its records and settings), the **generated files** (the files MoAI's apply steps write into a project, each with its own plan → apply pair), and the **skill package** (the instruction package every session loads, developed at `skills/moai/` in this repository and copied onto hosts by `moai update`).

## The state folders

A plain `moai` command keeps project state in the project's `.moai/` folder and user state in the `.moai/` folder of your home (`~/.moai/`). The layout:

```mermaid
flowchart TB
    proj["your project checkout"] --> pm["<project>/.moai/<br/>project.yaml, specs/, per-project stores"]
    home["your home folder"] --> hm["~/.moai/<br/>vault, projects/, reports/, versions"]
```

Inside the project's `.moai/`:

- `project.yaml`: the project profile (see [Project setup](/workflow/project-setup/)).
- `specs/<SPEC-ID>/spec.md`: the SPECs (see [SPEC and TDD](/workflow/spec-and-tdd/)).
- the per-project stores: the records a project accumulates as it works, such as receipts, the outbox of durable messages bound for the forge, and the journal of claims (see [Migrating from v3.x to v4.x](/start/migrate-from-go/); `layout-plan` and `layout-apply` can move these into the home layout).
- `backups/`: where `go-residue-apply` moves the leftovers it picked.

Inside `~/.moai/`:

- `projects/<project>/ledger.db`: the card ledger database, which `moai card` reads and writes. `moai ledger-status` reports whether the ledger exists, its schema version and its card counts by state.
- `reports/<project>/`: reports, always outside the repository. Reports that collected inside a project move there with `reports-move-plan` and `reports-move-apply` (see [Cleanup](/help/cleanup/)).
- `vault/`: the encrypted provider-key store (see [Keys and models](/setup/keys-and-models/)).
- `config/participation.yaml`: your answer to the participation question, shown and changed with `moai participation` (see [Update](/setup/update/#when-an-install-or-update-finishes)).
- `versions/<version>/bin/moai` and `path/`: an install keeps every version side by side and links the `moai` command from `path/` (see [Install](/start/install/)).
- `archive/`: where `tidy-apply` packs what it archives; `tidy-restore` reads it back.
- `holding/<UTC date>/`: where `hygiene-apply` moves lane-work leftovers instead of deleting them (see [Cleanup](/help/cleanup/)).
- `hook-config.toml`: the hook config file a refusal names when a rule that is off by default needs turning on (see [Claude Code and git settings](/setup/host-settings/)).

A project that began on an earlier build may still have a `<project>/.moai-cli/` folder; MoAI only reads it where it exists, so `check-tree` warns about its tracked contents and `reports-move-plan` moves its untracked reports, and MoAI never creates or deletes it.

## Generated files

The files MoAI generates into a project each come from a **plan → apply** pair. The plan prints the preview and writes nothing. The apply writes exactly the previewed set, and only with the preview's digest. Where a pair has a third command, a revert undoes one apply. The generated pieces:

- the managed section at the end of the project's `CLAUDE.md`: `moai agents-plan` previews it and `moai agents-apply` writes it, regenerated from the profile ([Project setup](/workflow/project-setup/)).
- the project's generated agent and skill files: `moai generation-plan` previews them and `moai generation-apply` writes them. The record of which files these apply steps own is the **generation manifest** (the project's record of the files MoAI's apply steps own, with the build that last applied them). The project update reads and tidies it.
- the hook set in the project's `.claude/settings.json`: `moai hooks-plan --host claude` previews it, `moai hooks-apply` writes it, and `moai hooks-revert` undoes one applied set ([Claude Code and git settings](/setup/host-settings/)).

## The skill package

The **skill package** is the `moai` skill: the folder `skills/moai/` in this repository, with `SKILL.md`, its references, templates and scripts, that `moai update` copies into the hosts it finds. Three copies exist by policy and are kept identical: the source in the repository, the user copy under the host's skills folder (for Claude Code, `~/.claude/skills/moai/`), and a project-local copy where a project opts into one.

The commands around it:

- `moai package-inspect <PACKAGE>` inspects a skill package's digests: the per-file hashes that say what the package contains, byte for byte.
- `moai package-resolve <PROJECT>` resolves which skill package a project uses. The profile can pin a repository package, or the project falls back to the user package, and the answer says which one applies.
- `moai project-skill-plan <PROJECT>` previews project copies of the moai skill (a typed request on standard input; it writes nothing). `moai project-skill-apply` copies the staged skill into the project's host folders, only with `opt_in` in the request. With `--plan-digest` and `--permission-reference` it applies only the plan printed for this project and package. `moai project-skill-revert` undoes one applied copy from its rollback receipt.
- `moai skill-manifest check` answers whether `skills/moai/references/source-manifest.json`, the **source manifest** that pairs every file under `skills/moai/` with its sha256 and a hand-written `origin`, is still the text `write` would produce. `moai skill-manifest write` recomputes every hash, keeps the `origin` entries and puts the files in sorted key order, and drops only the entry of a file that is gone. A choice a person makes is never made by the command: an `origin` that differs between merge sides, a file with no entry, or a key written twice is an error that names it, and nothing is written.
- `moai manifest-merge-driver` is the git merge driver of that manifest. Git runs it during a merge; nobody runs it by hand. It merges the two sides of the manifest three-way and takes the hash of a file both sides changed from git's own merge of that file. When it cannot decide, it leaves git's text merge in place, names the reason and exits 1. It is registered once per clone.

## Where to go next

[Project setup](/workflow/project-setup/) is the profile the state folders hold, [Update and recovery](/setup/update/) keeps the host copies current, [Documentation](/workflow/docs/) keeps the translations of this site in sync, and [Commands](/reference/commands/) lists every command named on this page.
