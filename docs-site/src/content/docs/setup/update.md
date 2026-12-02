---
title: Update and recovery
description: Update MoAI from the installed package, apply the writes host by host, and recover when an update leaves a host pending.
sidebar:
  order: 4
---

`moai update` updates MoAI from the installed package: it previews what it would write, asks once, and writes only on a yes. When an update leaves a **host** (the Claude Code installation on this machine) half-done — started but not finished — the recovery commands show it and undo it. This page covers the update command, its low-level plan/apply pair, recovery, and repairing the files one apply published.

```mermaid
flowchart TD
    upd["moai update<br/>previews, asks once, writes"] --> done["hosts committed"]
    upd -->|"a host left pending"| rp["recovery-plan<br/>previews the recovery"]
    rp --> ra["recovery-apply<br/>reverts the update there"]
```

## moai update

`moai update` installs the copies the host needs from the package that came with this binary: the `moai` skill (the instruction package Claude Code loads so it can run the workflow) and the base agents, plus MoAI's managed sections in the host's settings files. It shows what it checked, what changes and what to do next, then asks once; only a yes writes. Runs that cannot ask pass the preview's digest instead: `moai update --confirm <plan-digest>`. On a terminal the output is a readable summary; a pipe gets the JSON envelope. When everything is already installed and current, it says so.

The update also carries the Go-era clean-ups behind their own confirm tokens (archiving Go leftovers, retiring the Go `~/.moai` items, the tidy step, the command-name switch) — those belong to [Migrate from Go](/start/migrate-from-go/).

Two boundaries to keep in mind:

- `moai update` refreshes host copies, not a project's applied files. What it means when a project's applied files are older than the installed build is the next section.
- `moai update` never installs hooks where none are. A project that already installed the MoAI hook set has its set rewritten by the update; a project that wants the hooks first runs `hooks-plan` and `hooks-apply` (see [Host settings](/setup/host-settings/)).

## The plan/apply pair

`moai update-plan <home> <stage>` previews what update writes to host copies, host by host. It is the low-level step under `update`: to update MoAI, run `update` — it previews with the installed package and asks once; to preview a project's own files, run `project-update-plan` (see [Project setup](/workflow/project-setup/)). Use `update-plan` only when you hold both a home folder and a staged package (a package directory carrying `SKILL.md`, the state update-apply applies from). `moai update-apply` applies that preview host by host: the plan travels on standard input and must match a fresh recompute of the same inputs.

## Recovery

`moai recovery-plan <home>` previews recovering the hosts an update left pending — the read-only view of which host copies stopped between started and committed. `moai recovery-apply` reverts only that update's changes on those pending hosts, under the same discipline: the plan travels on standard input and must match a fresh recompute.

## Repairing one apply

`moai apply-recover --receipt <id> <project>` reverts exactly the files one apply published, from that apply's receipt. Files changed since the apply are skipped, never overwritten.

## When the project is behind

MoAI records, in the project's generation manifest, the build that last applied the project's files. When that record is older than the moai installed now, the session-start text carries one sentence telling the session to have you run `/moai update`, and the status line's MoAI item shows the build followed by `(🔄 need update!)`. Applying the update re-records the current build and both notices disappear. A project this generation never applied carries neither notice — see [Project setup](/workflow/project-setup/) and [Host settings](/setup/host-settings/) for the two displays.

## Where MoAI installs

A release install places each version at `~/.moai/versions/<version>/bin/moai` and links the `moai` command from `~/.moai/path`, so versions sit side by side and an upgrade replaces only a link. The `bin-names-plan` and `bin-names-apply` helpers manage the link inside this build's version folder — see [Install](/start/install/).

## Where to go next

[Host settings](/setup/host-settings/) is what the update refreshes, and [Install](/start/install/) is the first install these commands keep current.
