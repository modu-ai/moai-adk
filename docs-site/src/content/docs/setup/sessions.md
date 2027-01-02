---
title: Sessions
description: Start sessions with moai cc and moai glm, the leader and lane roles, the launcher defaults, and usage limits.
sidebar:
  order: 1
---

MoAI ties plan → implement → real verification → independent review from another session for risky changes → landing into one flow, inside Claude Code. A **session** is one Claude Code conversation in your project folder. `moai cc` starts one, and `moai glm` starts one on z.ai GLM (the same Claude Code, pointed at GLM), which needs a key in the environment or the moai vault (see [Keys and models](/setup/keys-and-models/)). Sessions take one of two roles: the **leader** supervises, relays and lands, and a **lane** works one card in its own worktree — a reviewed change has three different sessions: its author, reviewer and lander.

## Two ways to reach a role

```mermaid
flowchart TB
    plain["moai cc or moai glm<br/>a plain session, no role"] --> inside["type /moai leader<br/>or /moai agent inside it"]
    inside --> role["role set;<br/>work arrives as a message"]
    launch["role at launch:<br/>moai cc -l, moai cc -a,<br/>moai glm -l, moai glm -a"] --> role
```

A session starts with no role; enter one two ways:

- **Inside a plain session.** Type `/moai leader` or `/moai agent` as a message. They set the mode and take no instruction text; the work arrives afterwards as a cross-session message (see [Leader and lane sessions](/workflow/team/)).
- **At launch.** `moai cc -l` starts the coordination window, `moai cc -a` a lane (same for `moai glm`). A role launch names the session, starts it in the permission bypass (`--dangerously-skip-permissions`) unless `--permissions` is given, and hands the host its first input: `/moai leader` for `-l`, `/moai agent` for `-a`. A leader stands in the primary checkout, on the profile's integration branch when it names one: from a linked worktree or another branch `-l` is refused with the recovery steps, before a name is claimed or a file is written. Registering and renewing a leader are refused the same way, and also while the session holds a card.

A plain launch takes an extra first-prompt argument, though no host accepts one today; a role launch hands the host the first input itself, so the two cannot be combined.

## Launcher defaults

With nothing saved and no `--model` or `--effort` flag:

| Launch | Model | Effort |
| --- | --- | --- |
| `cc` or `glm`, plain or with `-l` | `opus` | `medium` |
| `cc` with `-a` | `claude-sonnet-5-5` | `high` |
| `glm` with `-a` | `glm-5.3-flash` | `max` |

On GLM the aliases `opus` and `fable` stand for `glm-5.4[1m]` and `sonnet` and `haiku` for `glm-5.3-flash`; z.ai accepts a `medium` reasoning effort and runs it as `high` ("Auto-converted", per z.ai's documentation), so pass `--effort low` when you want a genuinely lighter run. An explicit flag beats the table, a choice saved by `moai update` beats the table, and a flag beats the saved choice. `moai cc -a --dry-run` prints the command a launch would run as JSON, without starting it (`--dry-run`, alias `--print-command`).

`claude-opus-5-6` and `claude-sonnet-5-6` are also model choices: pass one with `--model` or pick it in `moai update`. They need Claude Code 2.1.354 or later, and the defaults above are unchanged.

## The other launch options

- `--name <NAME>`: the session name. None by default; `-l` names it `leader-<project name>`, `-a` takes a free `agent-<english name>` at random; only when no name of the launcher's list is free on this machine does it take a numbered one such as `agent-<english name>-2` (numbers 2 to 9), and it refuses only when those are all taken too. With a role flag, an explicit `--name` replaces those names and is held on this machine the same way.
- `--permissions`: keep permission prompts — no permission flag is passed, and the host starts in the mode its own settings choose. Without it a plain launch starts in its host's mode: `cc` in auto mode, `glm` in the bypass; a role launch (`-l`, `-a`) starts in the bypass. The user setting `launcher.role_access` sets `auto`, `full` or `prompt` for a plain launch (`moai update` asks `auto` or `full` once on a terminal): `moai glm` never uses auto mode, so a saved `auto` is the bypass there, and a role launch (`-l`, `-a`) ignores it.
- `--advisor [<MODEL>]`: a second model for hard reasoning, on Claude hosts: `fable`, `opus`, `sonnet` or a full `claude-*` id, `opus` when left out. None by default, also with `-a`; the setting `launcher.advisor` turns it on, and `--no-advisor` overrides it. May bill to usage credits.
- `--alias-model` (glm only): map every model alias (`opus`, `sonnet`, `haiku`, `fable`) to this launch's model, so a subagent that declares `model: opus` runs the same model as the lane. The model is `--model`, else the saved launcher model, else the role default; `moai cc` refuses it. Saved for every launch with `moai update` as the setting `launcher.glm_alias_model`; an absent setting keeps the default table.
- `--autocompact <SIZE>`: the auto-compact window of a `-l` or `-a` launch, a token count from 100000 to 1000000 or a form like `400k` or `1M`. Without it `moai cc` passes no window and the host chooses, while `moai glm` sets 1000000 on every launch. A launch with no role ignores the option.
- `--color <WHEN>`: `auto`, `always` or `never`. Put it before the command, as in `moai --color never cc`.
- `-r`, `--resume [<id>]`: continue a session by id or name; bare `-r` opens the host's picker. `-c`, `--continue` continues the most recent conversation in this folder; both together are refused. A lane resumes its own conversation with `moai glm -a -r agent-ruth`; a value that is not the lane's name, and a bare `-r` or `-c` with `-a`, are refused with the exact command to repeat. A leader resumes with `moai cc -l -r <id>`, run from the primary checkout.
- `--key <NAME>`: run this launch on exactly that named glm key. The bound list is ignored for this one launch, and the session counts as a live session on that key like any other. An `ANTHROPIC_AUTH_TOKEN` set in the environment (and not blank) comes first: then neither `--key` nor the bound list is used, and the session counts on no key. Without `--key`, a project bound to a bundle picks one at random among the keys with the fewest live sessions on this machine. The way a 429-blocked lane resumes on another key: `moai glm -a -r agent-<name> --key <other key>` continues the same conversation on the new key. The codes are explained in [Keys and models](/setup/keys-and-models/).
- A resumed session is not sent `/moai agent` or `/moai leader` again — its conversation already holds the role. Mode, effort, advisor and key helper are chosen as for a new launch; `--dry-run` shows the resume command too.

## Session names and the registry

Names are held machine-wide: a HOME-level lock means a name no other session on this machine holds, across every project. Starting a `-l` or `-a` session takes its name; a plain `--name` session holds its name the same way. The commands behind the lock:

- `moai session-register --names`: read-only. Prints the project name the launcher uses, the leader session name and the agent name prefix of this project.
- `moai session-register --name agent-<name> .`: registers this session under its lane name in the clone's registry. A name another live session holds is refused. The entry carries a four-hour lease: renew it (`--instance` from this command's first answer) at every take and wake, free the name with `--release` when the lane ends, and record the mode with `--mode leader|agent` at every renewal.
- `moai session-register --show --name agent-<name> .`: the current holder, lease end and host session, or `free`; `--list` lists every entry.
- `moai session-register --lane-check <name>`: read-only. Says whether a name is a lane of this clone; the leader runs it before it messages a lane.
- `moai session-register --await-rename .`: waits until the host lists this session under an `agent-` name, then registers it in mode `agent`; `/moai agent` starts it, so `/rename` needs no further line. When the wait time ends (`--wait-secs`, default 14400) or the session is gone, it answers `no_rename` and writes nothing.
- `moai session-current`: prints this session's own host session id, or `null` when none is set.

`moai session` is the legacy launcher kept for compatibility: Claude only, requires `--name`, takes `--role leader|agent` (default `agent`) plus the same model, effort and advisor flags. Prefer `cc` and `glm`.

## Usage limits

`moai usage-limit ~` reports how close the usage limits are: one of `ok`, `near` (a usage window at 90% or more), `reached` or `unknown`, with `renew_until` (reset plus 15 minutes) for `near` and `reached`. It reads the record the Claude Code status line keeps in its cache — this works only when the command's `TMPDIR` matches the status line's — and writes nothing. A lane that a GLM usage limit stopped is reported by `moai lane-limit-resume` (see [Leader and lane sessions](/workflow/team/)).

## Where to go next

[First run](/start/first-run/) is the order of a first session; [Leader and lane sessions](/workflow/team/) is what the two roles do all day; [Keys and models](/setup/keys-and-models/) is where the GLM key comes from.
