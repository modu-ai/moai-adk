---
title: Sessions
description: Start sessions with moai cc and moai glm, name them, the launcher defaults, and usage limits.
sidebar:
  order: 1
---

MoAI runs its workflow inside a **session** (one Claude Code conversation working in your project folder). Two launcher commands start sessions: `moai cc` starts one in Claude Code, and `moai glm` starts one on z.ai GLM (the same Claude Code, pointed at GLM), which needs a provider key in the environment or a key file (see [Keys and models](/setup/keys-and-models/)). This page covers the launch options, the two ways a session takes a role, session names, and how to check usage limits.

## Two ways to reach a role

```mermaid
flowchart TB
    plain["moai cc or moai glm<br/>a plain session, no role"] --> inside["type /moai leader<br/>or /moai agent inside it"]
    inside --> role["role set;<br/>work arrives as a message"]
    launch["role at launch:<br/>moai cc -l, moai cc -a,<br/>moai glm -l, moai glm -a"] --> role
```

A session starts with **no role**. A **role** is the **leader** (the coordination window that supervises, relays and lands) or a **lane** (a session that works one card in its own worktree). The author, the reviewer and the lander of one change are three different sessions. A role is entered one of two ways:

- **Inside a plain session.** Type `/moai leader` or `/moai agent` as a message. These commands set the mode and take no instruction text; the work itself arrives afterwards as a cross-session message (see [Leader and lane sessions](/workflow/team/)).
- **At launch.** `moai cc -l` (or `moai glm -l`) starts the coordination window; `moai cc -a` (or `moai glm -a`) starts a lane. A role launch names the session, starts it in the permission bypass (`--dangerously-skip-permissions`) unless `--permissions` is given, and hands the host its first input: `/moai leader` for `-l`, `/moai agent` for `-a`.

A plain launch accepts an extra first-prompt argument, though no host takes it today (a Claude host is told it was not passed); a role launch hands the host the first input itself, so the two cannot be combined.

## Launcher defaults

When nothing is saved and neither `--model` nor `--effort` is given:

| Launch | Model | Effort |
| --- | --- | --- |
| `cc` or `glm`, plain or with `-l` | `opus` | `medium` |
| `cc` with `-a` | `claude-sonnet-5-5` | `high` |
| `glm` with `-a` | `glm-5.3-flash` | `max` |

On GLM the alias `opus` stands for `glm-5.4[1m]`, so `moai glm -l` passes `--model opus --effort medium` and runs that GLM model at effort `medium`. z.ai converts `medium` to `high` when it processes it (per z.ai's own documentation, read 2026-11-30), so pass `--effort low` when you want a genuinely lighter run. An explicit `--model` or `--effort` wins over the defaults, and a choice saved by `moai update` wins too: the flag or the saved pick always beats the default.

The defaults live in the launcher; nothing you have to configure. To see the command a launch would run without starting anything:

```sh
moai cc -a --dry-run
```

`--dry-run` (alias `--print-command`) prints the composed command as JSON instead of starting the host.

## The other launch options

- `--name <NAME>`: the session name. None by default; `-l` names the session `leader-<project name>` and `-a` takes a name chosen at random among the free `agent-<english name>` names. With a role flag, an explicit `--name` replaces those names and is held on this machine the same way.
- `--permissions`: keep permission prompts. No permission flag at all is passed, so the host starts in the mode its own settings choose. Without it a launch starts in its host's mode: `cc` in auto mode (`--permission-mode auto`), `glm` in the bypass. The user setting `launcher.role_access` sets `auto`, `full` or `prompt` for every launch.
- `--advisor [<MODEL>]`: an **advisor** (a second model the session can call for hard reasoning) on Claude hosts: `fable`, `opus`, `sonnet` or a full `claude-*` id, `opus` when the model is left out. None by default, also with `-a`; the user setting `launcher.advisor` can turn it on. It may bill to usage credits. `--no-advisor` passes no advisor even when the setting turns it on.
- `-r`, `--resume [<id>]`: continue a session by its id or name; without a value Claude Code opens its session picker. `-c`, `--continue`: continue the most recent conversation in the current folder. Giving both is refused. `moai glm -a -r agent-ruth` continues the conversation of the lane `agent-ruth`; a lane resume needs the lane's name, so a value that is not a lane name (a session id), a bare `-r` and `-c` are refused with a hint to repeat the command as `moai glm -a -r <value> --name agent-<name>`. A leader resumes with `moai cc -l -r <id>` and keeps the name `leader-<project name>`. If another session holds the name, the launch is refused and says so.
- A resumed session is not sent the `/moai agent` or `/moai leader` first input again, because its conversation already holds the role. With `-a` or `-l` the permission mode, model, effort, advisor and key helper are chosen as for a new launch; `-r` or `-c` without a role flag starts in the host's own permission mode with no bypass. `--dry-run` shows the command line, resume flag included, as the JSON `argv`.

## Session names and the registry

Names are held machine-wide: a HOME-level lock means a name no other session on this machine holds, across every project. Starting a `-l` or `-a` session takes its name; a plain `--name` session holds its name the same way. A leader is named `leader-<project>` (for example `leader-myproject`) and a lane `agent-<name>`. The commands behind the lock:

- `moai session-register --names`: read-only. Prints the project name the launcher uses, the leader session name and the agent name prefix of this project (for example `leader-myproject` and `agent-`).
- `moai session-register --name agent-<name> .`: registers this session under its lane name in the clone's registry (the per-clone record of which session holds which name). A name another live session holds is refused. The entry carries a lease of four hours by default: renew it (`--instance` from the first answer) at every take and wake, and free the name with `--release` when the lane ends. `--mode leader|agent` records the session's mode for the status line tag; pass it again at every renewal.
- `moai session-register --show --name agent-<name> .`: prints the current holder, lease end and host session, or `free`; `--list` lists every entry of the registry.
- `moai session-register --lane-check <name>`: read-only. Says whether a listed session name is a lane of this clone; the leader runs it before it sends a message to a lane.
- `moai session-current`: prints this session's own id (the host session id from the environment), or `null` when none is set. It reads and writes no file.

`moai session` is the legacy launcher kept for compatibility; prefer `cc` and `glm`. It runs Claude only, requires `--name`, and takes `--role leader|agent` (default `agent`) plus the same model, effort and advisor flags.

## Usage limits

`moai usage-limit <HOME>` reports how close the usage limits are. It reads the usage record the Claude Code status line keeps in its cache (this works only when the command's `TMPDIR` matches the status line's), and answers one of `ok`, `near` (a usage window at 90% or more), `reached` or `unknown`, with `renew_until` (reset plus 15 minutes) for `near` and `reached`. It writes nothing.

```sh
moai usage-limit ~
```

A lane that a GLM usage limit stopped is reported by `moai lane-limit-resume` (see [Leader and lane sessions](/workflow/team/)).

## Where to go next

[First run](/start/first-run/) is the order of a first session; [Leader and lane sessions](/workflow/team/) is what the two roles do all day; [Keys and models](/setup/keys-and-models/) is where the GLM key comes from.
