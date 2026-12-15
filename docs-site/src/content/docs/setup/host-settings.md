---
title: Claude Code and git settings
description: The managed pieces MoAI writes into Claude Code settings, git hooks and HOME. Each is previewed as a plan, applied from the plan, and reversible.
sidebar:
  order: 3
---

MoAI does not edit your host configuration quietly. Everything it installs into a project or into your HOME — settings keys, **hooks** (small commands the host runs at fixed moments), git hooks, the routing rules and output style in `~/.claude` — is a managed piece, and every managed piece follows the same shape: **plan** previews the writes and writes nothing; **apply** writes exactly the previewed set, only with the preview's digest or token; **revert** undoes one apply, from its **receipt** (the record an apply writes of what it published). Project pieces go into the project's `.claude/settings.json` and `.git/hooks/`, HOME pieces into `~/.claude/`. Most applies take a `--permission-reference` — a reference you supply that records the user approval behind the write; it is recorded, not verified.

```mermaid
flowchart TD
    plan["the plan command<br/>previews every write,<br/>writes nothing"] --> apply["the apply command<br/>writes only the previewed set,<br/>with the plan digest or token"]
    apply --> revert["the revert command<br/>undoes one apply,<br/>from its receipt"]
```

## Project settings

### Claude Code settings keys and deny rules

`moai claude-settings-plan <project>` previews a three-way merge of the managed keys — `outputStyle`, `statusLine`, `permissions`, `env`, `model` — into the project's `.claude/settings.json`; a request that names any other key is refused. `--scope local` plans the same keys into `.claude/settings.local.json` instead (the file Claude Code also reads for sessions in a linked worktree). `--keep-owned` keeps unnamed MoAI-owned keys at their owned values, so setting one key never drops another. `moai claude-settings-apply` writes the preview; a conflict plan offers a confirm token that keeps the existing file in the settings backup folder and replaces the conflicting keys after you confirm.

`moai secret-deny-plan <project>` lists the `Read` deny rules that would keep Claude Code away from the project's key files, plus the entries of a `.claudeignore` as rules — each with the files it matches and the settings file it would go into; files are matched by name and never opened. Pick rules with `--pick <rule>` (repeatable); `--retire-claudeignore` also moves `.claudeignore` into the settings backup folder as the last step of the apply — it is never deleted. `moai secret-deny-apply` adds only the picked rules to `permissions.deny`: every other key and permission entry stays, and the original file is kept in the backup folder.

### The MoAI hook set

`moai hooks-plan --host claude <project>` previews the MoAI hook set for Claude Code, and `moai hooks-apply` writes it with the preview's digest. The set wires the host's hook events to MoAI's runner: the **PreToolUse** guard that checks tool calls before they run (the forbidden-paths check is part of it — see [Project setup](/workflow/project-setup/)), the session-start check, and the observe and validation events. Two internal commands do the work the installed settings call — `moai hook-receipt` records one receipt line, `moai hook-dispatch` runs one hook duty — you rarely run either by hand.

One update rule: `moai update` rewrites an installed hook set but never installs hooks where none are, so a project that installed the set earlier reruns `hooks-plan` and `hooks-apply` (or `moai update`) to pick up a newer set. A hook refusal that names a setting points at `~/.moai/hook-config.toml`, the hook config file of the HOME state folder (or the older `~/.moai/config` file, when that is all the machine has); the rules this file turns on are listed in [Project setup](/workflow/project-setup/).

### Git hooks and Go-era clean-ups

`moai git-hooks-plan <project>` previews the git hooks MoAI manages in `.git/hooks/`: the Go-generation hooks (recognised by their hash files and headers) retire, the shipped Rust hook texts install in the free names, and every hook without MoAI marks stays byte for byte. `moai git-hooks-apply --confirm-git-hooks <token>` performs exactly that preview — retired hooks move to `.git/hooks/moai-retired-<stamp>/`, never deleted — and `moai git-hooks-revert <stamp>` puts them back (only over hooks this feature installed or that were absent).

Two pairs clean a project that still carries Go-generation pieces: `moai go-hooks-plan` and `go-hooks-apply` replace the hook entries that run `.claude/hooks/moai/*` scripts (the scripts are archived, never deleted; entries of other tools block the plan), and `moai go-settings-plan` and `go-settings-apply` clean the Go `.moai/` references out of `.claude/settings.json` — a status line or plans directory that points at the Go script exactly is cleaned, while a value that differs by one character is yours and is only named. Each pair has its `revert`. These belong to [Migrate from Go](/start/migrate-from-go/).

### Guard modes

`git-hooks-apply` installs a `reference-transaction` hook that guards the integration branch, the local branch every finished change joins. Where another tool or a person commits on that branch too, the project can relax the guard:

| Mode | A change of the integration branch that no landing command announced |
| --- | --- |
| `enforce` (default) | refused; a project that never sets a mode keeps this |
| `warn` | passes, and the hook says on stderr why `enforce` would have refused it |
| `allow` | passes only as a fast-forward whose new commits all have a committer email on the list, from a session without `CLAUDECODE` set; everything else is refused |

The project profile, `.moai/project.yaml`, declares the mode in the `work_flow.guard` key. The file holds JSON: add the `guard` object to the `work_flow` object it already has and keep its other keys.

```json
{
  "work_flow": {
    "flow": "next-flow",
    "integration_branch": "NeXT",
    "guard": {
      "mode": "allow",
      "committers": ["dev@example.com"]
    }
  }
}
```

`mode` is `enforce`, `warn` or `allow`, and `allow` needs at least one committer (64 at most). The list is matched exactly against the committer email each commit holds. It is not authentication: anyone can set any committer email, and every tool that shares an email passes with it.

The declaration alone changes nothing. With the guard installed, switch the mode on from the primary checkout:

```sh
moai card guard-mode
moai card guard-mode --apply --plan-digest <plan_digest> --permission-reference <ref>
```

The first command is a preview: it writes nothing and shows the active and the declared mode, with a `plan_digest` when the apply would change something. The second writes the active mode to `moai/guard-mode` in the repository's common git folder, the one place the hook reads it from. `<ref>` is your own reference for the approval behind the change; it is recorded, not verified. A record that cannot be read, or that names another branch than the guarded one, means `enforce`. While the declared mode is not the active one, the `moai update` preview says so.

Every mode still refuses a branch name that differs from the integration branch only in letter case, an alias of the branch or a symbolic ref in its place, and renaming another branch onto it. (`git branch -C` and `-c` run no hook in any mode.) Other checks, such as what the MoAI hook set refuses in a Claude Code session, do not follow the mode.

The landing commands follow the active mode. In `warn`, `moai card land`, `land-batch` and `land-sync` go on from a tip that holds the last landed commit; in `allow`, only when every commit after that one is also by a listed committer. A tip that dropped the last landed commit is drift in every mode. Commits that arrive this way pass no MoAI review.

To go back, declare `enforce` (or remove the `guard` key), preview and apply. The preview lists the commits no landing brought (the newest 20), and the apply accepts that one tip so that the next landing can go on.

A `moai` without guard modes refuses a profile that holds `work_flow.guard` and keeps enforcing, so update `moai` on every machine that uses the repository before you add the key.

### Merging AGENTS.local.md

`moai agents-merge-plan` previews merging the text of a project's `AGENTS.local.md` into `CLAUDE.local.md` (the personal file Claude Code reads, kept out of git — the plan reports whether git ignores it and offers the ignore line when it does not); the text lands at the end of `CLAUDE.local.md`, created when it is missing, and a credential-shaped line blocks the plan. `moai agents-merge-apply` performs the merge and `moai agents-merge-revert` undoes it. For a project that holds `AGENTS.md` or `AGENTS.local.md`, `--pick move`, `--pick leave` or `--pick remove-originals` previews that pick instead — every file it writes, the text it copies and the reasons it is refused; where a CLAUDE file imports one of them, the `move` preview also lists each file and line it removes.

## HOME settings

### The base agents

`moai agents-home-plan <home> <package> <agents>` previews installing the five base MoAI agents (plan, research, impl, audit, docs — the helper sessions the workflow hands its steps to) into `~/.claude/agents`, answering per file: create, update, unchanged, preserved (your edit), conflict or remove_blocked. `moai agents-home-apply` installs the previewed set and `moai agents-home-revert` undoes one install.

### The routing rules

`moai home-routing-plan <home> <package>` previews the MoAI routing files in `~/.claude`, the one place the launcher keeps them: `rules/moai.md` and the flow rule `rules/moai-flow.md` (the two rules that point every session at the moai skill) are planned together — create, merge, unchanged or conflict. An earlier routing block inside `CLAUDE.md` is offered for removal only with `--remove-old-block`. `moai home-routing-apply` writes the preview; `moai home-routing-revert` undoes one apply.

### The output style

`moai home-style-plan <home> <package>` previews the MoAI-Style **output style** (the formatting rules Claude Code applies to its answers): Claude Code's style file and its default `outputStyle`, each create, merge, set, unchanged, conflict, skipped or blocked. `moai home-style-apply` writes it, `moai home-style-revert` undoes one apply.

## The status line

`moai statusline` renders the Claude Code status line from the session JSON on standard input — the one MoAI command that prints raw text instead of the JSON envelope, because Claude Code shows its stdout as it is; it always exits 0. The status line has a MoAI version item; the `moai_version` option turns it off. Every item is explained on [Status line](/reference/statusline/).

## Where to go next

[Update and recovery](/setup/update/) is the update that refreshes these pieces, and [Project setup](/workflow/project-setup/) is the project profile the hook set reads.
