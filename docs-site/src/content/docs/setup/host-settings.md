---
title: Claude Code and git settings
description: The managed pieces MoAI writes into Claude Code settings, git hooks and HOME — each previewed as a plan, applied from the plan, and reversible.
sidebar:
  order: 3
---

MoAI does not edit your host configuration quietly. Everything it installs into a project or into your HOME — settings keys, **hooks** (small commands the host runs at fixed moments), git hooks, the routing rules and output style in `~/.claude` — is a managed piece, and every managed piece follows the same shape: **plan** previews the writes and writes nothing; **apply** writes exactly the previewed set and only with the preview's digest or token; **revert** undoes one apply, from its **receipt** (the record an apply writes of what it published).

```mermaid
flowchart TD
    plan["the plan command<br/>previews every write,<br/>writes nothing"] --> apply["the apply command<br/>writes only the previewed set,<br/>with the plan digest or token"]
    apply --> revert["the revert command<br/>undoes one apply,<br/>from its receipt"]
```

The pieces divide by where they write: project pieces go into the project's `.claude/settings.json` and `.git/hooks/`, HOME pieces into `~/.claude/`. Most applies take a `--permission-reference` — a reference you supply that records the user approval behind the write; it is recorded, not verified.

## Project settings

### Claude Code settings keys

`moai claude-settings-plan <project>` previews a three-way merge of the managed keys — `outputStyle`, `statusLine`, `permissions`, `env`, `model` — into the project's `.claude/settings.json`; a request that names any other key is refused. `--scope local` plans the same keys into `.claude/settings.local.json` instead (the file Claude Code also reads for sessions in a linked worktree). `--keep-owned` keeps unnamed MoAI-owned keys at their owned values, so setting one key never drops another. `moai claude-settings-apply` writes the preview; a conflict plan offers a confirm token that keeps the existing file in the settings backup folder and replaces the conflicting keys after you confirm.

### Read deny rules for key files

`moai secret-deny-plan <project>` lists the `Read` deny rules (permission rules that refuse the Read tool for matching files) that would keep Claude Code away from the project's key files, plus the entries of a `.claudeignore` as rules — each with the files it matches and the settings file it would go into. Files are matched by name and never opened. Pick rules with `--pick <rule>` (repeatable); `--retire-claudeignore` also moves `.claudeignore` into the settings backup folder as the last step of the apply — it is never deleted. `moai secret-deny-apply` adds only the picked rules to `permissions.deny`: every other key and permission entry stays, and the original file is kept in the backup folder.

### The MoAI hook set

`moai hooks-plan --host claude <project>` previews the MoAI hook set for Claude Code, and `moai hooks-apply` writes it with the preview's digest. The set wires the host's hook events to MoAI's runner: the **PreToolUse** guard that checks tool calls before they run (the forbidden-paths check is part of it — see [Project setup](/workflow/project-setup/)), the session-start check, and the observe and validation events. Two internal commands do the work the installed settings call: `moai hook-receipt` records one receipt line from the host's hook input, and `moai hook-dispatch` runs one MoAI hook duty and prints the host's native answer — you rarely run either by hand. `moai hooks-revert --receipt <id>` undoes the hook layer one confirmed update applied, from its receipt.

One update rule to know: `moai update` rewrites an installed hook set but never installs hooks where none are. A project that installed the set earlier reruns `hooks-plan` and `hooks-apply` (or `moai update`) to pick up newer coverage — without that rewrite the hook does not watch `Read`, `Grep` and `Glob` calls.

### Git hooks

`moai git-hooks-plan <project>` previews the git hooks MoAI manages in `.git/hooks/`: the Go-generation hooks (recognised by their hash files and headers) retire, the shipped Rust hook texts install in the free names, and every hook without MoAI marks stays byte for byte. `moai git-hooks-apply --confirm-git-hooks <token>` performs exactly that preview — retired hooks move to `.git/hooks/moai-retired-<stamp>/`, never deleted — and `moai git-hooks-revert <stamp>` puts them back (only over hooks this feature installed or that were absent).

### Go-era clean-ups

Two pairs clean a project that still carries Go-generation pieces: `moai go-hooks-plan` and `go-hooks-apply` replace the hook entries that run `.claude/hooks/moai/*` scripts (the scripts are archived, never deleted; entries of other tools block the plan), and `moai go-settings-plan` and `go-settings-apply` clean the Go `.moai/` references out of `.claude/settings.json` — a status line or plans directory that points at the Go script exactly is cleaned, while a value that differs by one character is yours and is only named. Each has its `revert`. These belong to moving off the Go generation — see [Migrate from Go](/start/migrate-from-go/).

### Merging AGENTS.local.md

`moai agents-merge-plan` previews merging the text of a project's `AGENTS.local.md` into `CLAUDE.local.md` (the personal file Claude Code reads, kept out of git — the plan reports whether git ignores it and offers the ignore line when it does not); the text lands at the end of `CLAUDE.local.md`, created when it is missing, and a credential-shaped line blocks the plan. `moai agents-merge-apply` performs the merge and `moai agents-merge-revert` undoes it. For a project that holds `AGENTS.md` or `AGENTS.local.md`, `--pick move`, `--pick leave` or `--pick remove-originals` previews that pick instead — every file it writes, the text it copies and the reasons it is refused. Where a CLAUDE file imports one of them, the preview of `move` also lists each file and line it removes (`import-lines`); beside a Go-generation `CLAUDE.md` only `remove-originals` or `move` can be ready, and every other pick reads `blocked`.

## HOME settings

### The base agents

`moai agents-home-plan <home> <package> <agents>` previews installing the five base MoAI agents (plan, research, impl, audit, docs — the helper sessions the workflow hands its steps to) into HOME's host agent folders (`~/.claude/agents`). The preview answers per file: create, update, unchanged, preserved (your edit), conflict or remove_blocked. `moai agents-home-apply` installs the previewed set and `moai agents-home-revert` undoes one install.

### The routing rules

`moai home-routing-plan <home> <package>` previews the MoAI routing files in `~/.claude`, the one place the launcher keeps them: `rules/moai.md` and the flow rule `rules/moai-flow.md` (the two rules that point every session at the moai skill) are planned together — create, merge, unchanged or conflict. An earlier routing block inside `CLAUDE.md` is offered for removal only with `--remove-old-block`, and each host folder that is not written is listed with its reason. `moai home-routing-apply` writes the preview; `moai home-routing-revert` undoes one apply.

### The output style

`moai home-style-plan <home> <package>` previews the MoAI-Style **output style** (the formatting rules Claude Code applies to its answers): Claude Code's style file and its default `outputStyle`, each create, merge, set, unchanged, conflict, skipped or blocked. `moai home-style-apply` writes it, `moai home-style-revert` undoes one apply.

## The status line

`moai statusline` renders the Claude Code status line from the session JSON on standard input — the one MoAI command that prints raw text instead of the JSON envelope, because Claude Code shows its stdout as it is; it always exits 0. Its second line shows the MoAI item, and when the project's applied generation is older than the installed build, that item reads `🗿 <build> (🔄 need update!)`. Applying `moai update` re-records the build and the mark goes away; the mark drops together with the MoAI version when the line runs out of width, and both disappear when the `moai_version` option of `statusline.yaml` is off. A project this generation never applied, and a Go-generation project, keep their earlier display.

## When a hook refusal asks for a setting

A hook refusal that names a setting points at the hook config file of the HOME state folder: `~/.moai/hook-config.toml`. If only the older `~/.moai/config` file exists on the machine, the refusal says to write the setting there instead. The rules this file turns on — outside-project writes, shared-checkout protection and friends — are listed in [Project setup](/workflow/project-setup/).

## Where to go next

[Update and recovery](/setup/update/) is the update that refreshes these pieces, and [Project setup](/workflow/project-setup/) is the project profile the hook set reads.
