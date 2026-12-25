---
title: Update and recovery
description: Update MoAI from the installed package, replace a conflicting file, recover a pending host, and catch up a project that is behind.
sidebar:
  order: 4
---

`moai update` updates MoAI from the package installed with this binary: it previews what it would write, asks once, and writes only on a yes. When something goes half-done — a **host** (the Claude Code installation on this machine) left pending, a file in conflict, a project whose applied files are behind the installed build — this page has the fix for each, with its command.

```mermaid
flowchart TD
    upd["moai update<br/>previews, asks once, writes"] --> done["hosts committed"]
    upd -->|"a host left pending"| rp["recovery-plan<br/>previews the recovery"]
    rp --> ra["recovery-apply<br/>reverts the update there"]
```

## Update

`moai update` installs the copies the host needs from the package that came with this binary: the `moai` skill (the instruction package Claude Code loads so it can run the workflow), the base agents, and MoAI's managed sections in the host's settings files. It shows what it checked, what changes and what to do next, then asks once; only a yes writes. Runs that cannot ask pass the preview's digest: `moai update --confirm <plan-digest>`. On a terminal the output is a readable summary in the [screen language](#screen-language); a pipe gets the JSON envelope, and `--json` asks for the envelope on a terminal too. When everything is already installed and current, it says so.

`moai update` does not download the `moai` binary. To move to a new release, run the [install script](/start/install/) again, then `moai update`.

Two boundaries: `moai update` refreshes host copies, not a project's applied files (a project that is behind has its own section below); and it rewrites an installed hook set but never installs hooks where none are — a project that wants the hooks first runs `hooks-plan` and `hooks-apply` (see [Host settings](/setup/host-settings/)).

The Go-era clean-ups ride behind their own confirm options: archiving Go leftovers (`--confirm-cleanup`), retiring the Go `~/.moai` items (`--confirm-home`), the tidy step (`--confirm-tidy`), switching the `moai` name script to this build (`--confirm-switch`), replacing Go-generation git hooks (`--confirm-git-hooks`), and moving a v3 `moai` that is first on PATH aside (`--confirm-go-aside <token>`, which runs alone). Without `--confirm` each stays a preview. They belong to [Migrate from Go](/start/migrate-from-go/).

## Screen language

The screens of `moai update`, and the questions of `moai config models --ask`, are shown in one screen language per run: Korean (`ko`), English (`en`), Japanese (`ja`) or Chinese (`zh`). The first of these that has a value decides it:

1. `MOAI_LANG`
2. the project's `language.user_chat`, in `.moai/project.yaml`
3. the conversation language recorded in your home folder
4. the locale variables `LC_ALL`, `LC_MESSAGES` and `LANG`, in that order

With no value anywhere, the screen is English. A value that names any other language gives English too, and the later sources are not read: `MOAI_LANG=fr` is English even in a project set to `ko`. To set the language for one run:

```sh
MOAI_LANG=ko moai update
```

Some text stays English in every language: error messages, failure reasons, `--help` and `--json` output. Output to a pipe (not a terminal) and quiet output (`MOAI_OUTPUT=quiet`) do not change with the language.

## When a file is in conflict

The preview marks a file `conflict` when its bytes differ from what MoAI would write and MoAI has no record that it wrote them: you edited it, or an earlier install left no record. An update never overwrites a conflict by itself. For the skill, the agents and the rules files (`~/.claude/rules/moai.md`, `~/.claude/rules/moai-flow.md`) the preview offers a replacement: it names the files, the backup folder and a **confirm token** that binds the layer, the host and the exact bytes of each file. Add it to the confirmed run:

```sh
moai update --confirm <plan-digest> --confirm-conflict-replace <token>
```

With the token the update copies every conflicting file of that layer into `~/.moai/backups/` first, reads each copy back, and only then writes the package bytes. If a copy fails or a file changed after the preview, none of that layer's conflicting files is written. Without the token every file stays as it is, a token that matches nothing in the plan stops the update before it writes anything, and a token covers one layer — the agents and the rules each need their own.

## The low-level plan/apply pair

`moai update-plan <home> <stage>` previews what update writes to host copies, host by host, and `moai update-apply` applies that preview. They are the low-level steps under `update`: to update MoAI, run `update`; to preview a project's own files, run `project-update-plan` (see [Project setup](/workflow/project-setup/)). Use the pair only when you hold both a home folder and a staged package (a package directory carrying `SKILL.md`). The plan travels on standard input and must match a fresh recompute of the same inputs.

## Recovery

`moai recovery-plan <home>` previews recovering the hosts an update left pending — the read-only view of which host copies stopped between started and committed. `moai recovery-apply` reverts only that update's changes on those hosts; the plan travels on standard input and must match a fresh recompute. One apply you want to undo: `moai apply-recover --receipt <id> <project>` reverts exactly the files that apply published; files changed since are skipped, never overwritten.

## When the project is behind

MoAI records in the project's generation manifest the build that last applied the project's files. When that record is older than the moai installed now, the session-start text carries one sentence telling the session to have you run `/moai update`, and the status line's MoAI item shows the build followed by `(🙏 /moai update)`. Applying the update re-records the current build and both notices disappear. A project this generation never applied carries neither notice; see [Project setup](/workflow/project-setup/) and [Host settings](/setup/host-settings/) for the two displays.

## The closing notice

At a terminal, an install that ends with the skill and agents in place, and a `moai update` that ends up to date or fully applied, close with four lines: where the official documentation is (https://adk.mo.ai.kr) and a request for a GitHub star (https://github.com/modu-ai/moai-adk). The two sentences are in Korean, Japanese, Chinese or English, chosen in the same order as the [screen language](#screen-language). A run that failed, was declined or left something undone does not show them, and neither does piped or `--json` output. Showing them makes no network call and writes no file.

## Where MoAI installs

The installer scripts (see [Install](/start/install/)) place each version at `~/.moai/versions/<version>/bin/moai` and link the `moai` command from `~/.moai/path`, so versions sit side by side and an upgrade replaces only a link. The scripts install the v4 release; building from source is the other way ([Install](/start/install/)).

## Where to go next

[Host settings](/setup/host-settings/) is what the update refreshes, and [Install](/start/install/) is the first install these commands keep current.
