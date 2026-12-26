---
title: Quickstart
description: From a fresh install to your first landed change — start a session, run one card lap, and learn which update command touches what.
sidebar:
  order: 0
---

From a fresh install to your first landed change: start a session, run one change through a card, and keep the update commands straight.

You need two things before this page:

- The binary installed — see [Install](/start/install/).
- The project set up — run `/moai project`; the steps are on [First run](/start/first-run/).

<!-- @cc:later: the launcher options table matches the installed build 4.2650.0-dev+116; when a newer build changes an option or adds the short-form session-name option, update the table from that build's `moai cc --help` -->

## Launcher options

Run `moai cc` in your project folder (or `moai glm` for a z.ai GLM session): one session starts with no role. The options the launcher accepts:

| Option | What it does |
| --- | --- |
| `-l, --leader` | Start the coordination window: session `leader-<project name>`, permission bypass, first input `/moai leader` |
| `-a, --agent` | Start a lane: session `agent-<english name>` chosen at random among the free names (only when no name of the launcher's list is free on this machine, a numbered one such as `agent-<english name>-2`, numbers 2 to 9; refused only when those are all taken too), permission bypass, first input `/moai agent` |
| `--name <NAME>` | Session name (with a role flag this name replaces the derived one) |
| `--model <MODEL>` | Main model (default `opus`; `claude-opus-5-6` and `claude-sonnet-5-6` can be chosen with Claude Code 2.1.354 or later) |
| `--effort <EFFORT>` | Effort (default `medium` on `cc` and `glm`) |
| `--key <NAME>` | Use the named glm key for this launch only (read from the vault, never printed) |
| `--advisor [<MODEL>]` | Advisor model on Claude hosts (default `opus` when the value is left out); may bill to usage credits |
| `--permissions` | Keep permission prompts (without it `cc` starts in auto mode, `glm` in the bypass) |
| `-r, --resume [<ID>]` | Resume a conversation by id or name; bare `-r` opens the host's session picker; with `-a` give `--name` unless the value is the lane's `agent-` name |
| `-c, --continue` | Continue the most recent conversation in the current directory |
| `--dry-run` | Print the composed command as JSON instead of starting the host |

## One card lap

One change moves through one card, from the add to a landed commit. Run `/moai project` first — it creates the profile and registers the ledger. Then, in your project:

The lap runs on NeXT-Flow, MoAI's card flow — `moai card submit` refuses to hand a card in while the profile's `work_flow` names another flow, because the integration branch is read from it. When `/moai project` asks for the git work flow, pick NeXT-Flow (the "several AI agents work at the same time" option); to change an already-set profile, edit `.moai/project.yaml` (`work_flow.flow: next-flow`).

```sh
moai card add --title "Add a greeting module" --ac "The module prints a greeting" --scope src/
moai card ready C-1
moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change
moai card check C-1 --generation 1 --path src/greeting.rs
# edit the file, commit on the branch
moai card criterion C-1 1 --generation 1 --met --evidence "test run"
moai card submit C-1 --generation 1
# a risky change gets an independent review; the leader lands it
```

[Cards](/workflow/cards/) explains the card states between these commands.

## Alone or in a team

The lap above is NeXT-Flow, one developer's flow for isolated parallel agent sessions. A team works on top of it.

| Layer | Work | Shared |
| --- | --- | --- |
| Personal: NeXT-Flow | cards, worktrees, landing on the local integration branch | nothing of the card ledger |
| Team: GitHub Flow or git-flow | a pull request from that branch to `main`, human review, merge | SPECs, code, pull request reviews |

The card ledger is not shared. A git-flow team opens the pull request to its own integration branch, and opening it needs the `remote_copy` setting, off by default. See [Agentic Git Flow](/concepts/agentic-git-flow/).

## Update versus project

Three commands keep MoAI current, and they touch different layers:

| Command | Where it runs | What it touches | When to run it |
| --- | --- | --- | --- |
| `moai update` | your terminal | the user layer: the installed skill and agents and the global instructions under HOME, from the package that came with your `moai` binary | a new machine, or after you installed a new release |
| `/moai project` | inside a session | this project's facts: the interview records them in `.moai/project.yaml` and the managed section of `CLAUDE.md` | once per project, and again when the project's tools change |
| `/moai update` | inside a session | this project's MoAI-managed files and settings, plus any earlier-generation state | after a new version, on a project that already ran `/moai project` |

`moai update` does not download the `moai` binary. To move to a new release, run the [install script](/start/install/) again, then `moai update`.

What changes and what stays: the files you wrote yourself and the project's data stay as they are. Every write shows a preview and applies only after your confirmation, and reverts exist.

## Where to go next

- [Install](/start/install/) — how the binary and Claude Code land on your machine
- [How MoAI works](/concepts/how-it-works/) — the vocabulary the rest of the docs use
- [Cards](/workflow/cards/) — the card states and the full flow
