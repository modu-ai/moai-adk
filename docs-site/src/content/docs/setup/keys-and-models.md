---
title: Keys and models
description: Store GLM keys in the vault, bind projects to a key or a bundle, see which key a launch takes, handle a 429, and re-record after a folder move.
sidebar:
  order: 2
---

`moai glm` runs a Claude Code session on z.ai GLM, and every GLM session needs a key. If you are blocked on the key, this page unblocks you in a few commands: store a key (`key-set`), bind a project to it (`key-use`), see which key a launch takes (`key-which`), and check or list what is stored (`key-status`, `key-list`); a moved folder has its fix below. If you sign up for z.ai, you can use the [referral link](https://z.ai/subscribe?ic=1NDV03BGWU); the referral credit it earns funds moai-adk open-source development. z.ai also has free models (GLM-4.7-Flash, GLM-4.5-Flash); see the [z.ai pricing](https://docs.z.ai/guides/overview/pricing).

GLM keys live in moai's own key vault on this machine (`~/.moai/vault`). Key names and project bindings are stored only in the vault and are never committed to a repository. No command prints a key value, its length or a fingerprint; the one exception is `key-helper`, which hands the key to Claude Code's `apiKeyHelper` on a stdout that is not a terminal.

## Store a key

`moai key-set glm` stores a GLM key in the vault, encrypted. Give the value at a hidden prompt (`moai key-set glm --prompt`) or on standard input (`moai key-set glm < key.txt`); the prompt reads the value with echo off, so what you type is never echoed, and stdin is the route scripts take. `moai key-set glm --shared` stores the key every project uses together: the shared entry a launch falls back to when it has no key of its own. `moai key-set glm --name work --prompt` stores a key under the name `work`, so different projects on one machine can use different keys.

## Bind a project

Run `moai key-use glm work` in the project folder: the project then uses the key stored as `work`. A comma-separated list binds a bundle: `moai key-use glm a,b` makes every new `moai glm` launch pick uniformly at random among the names whose live count on this machine is the fewest. The count is machine-wide: every launch holds one per-session record while its host runs, so the projects on this machine count together and the bundle spreads its launches by itself. A running session never changes its key — the pick happens at launch. `moai key-status glm` shows the bound names with their live counts and the scheme instead of a single next pick. A session started before this update counts as zero until it is restarted, so restart the GLM sessions you keep open once after installing. `moai key-use glm --clear` removes the binding; it does not delete the stored key.

## Which key a launch uses

`moai key-which glm` names where a `moai glm` launch from the current folder takes its key from — on a bundle it shows the candidates with their live counts and the scheme. `moai glm --key <name>` overrides the share for that launch alone: it uses exactly that named key and holds that key's live record like any launch (a `moai cc` launch with `--key` refuses — a named key is a GLM feature). A launch resolves its key in this order (the variable also outranks `--key`):

1. The `ANTHROPIC_AUTH_TOKEN` environment variable — when it is set, the launch takes it and the vault is not read; `key-which glm` also names the vault pick the variable bypasses
2. The name bound to the project (`moai key-use glm`)
3. The project's own vault entry
4. The shared entry (`moai key-set glm --shared`)

A launch that picks a project's bound name stops when that key is absent or unreadable — it never falls through to another key. Re-record the key or set the shared key before launching.

## When a launch is rate-limited (429)

GLM answers HTTP 429 with an inner code, and the code picks the fix. `[1302]` is transient burst pressure: another session or request holds the same key at that moment, and the credits are not the problem — every session launched with `moai glm` carries a retry watchdog that waits the burst out, with the wait bounded at 30 minutes by default. `[1308]` and `[1310]` mean the key's usage is exhausted — its 5-hour or weekly/monthly limit; retrying cannot clear them, the bounded wait ends the request, and the session shows the guidance. Rebind without the exhausted key (`moai key-use glm a,c,d`) and relaunch; `moai glm -a -r <session id> --name agent-<name> --key <other name>` continues the conversation on the new key. z.ai's peak hours are Mon–Fri 14:00–18:00 UTC+8 and the reset times follow that clock, per the [z.ai developer documentation](https://docs.z.ai/devpack/overview) and its [FAQ](https://docs.z.ai/devpack/faq).

Every `moai glm` session also caps concurrent subagents and workflow agents at 4 each (`CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS`, `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS`). The retry watchdog and its 30-minute wait bound are defaults too (`CLAUDE_CODE_RETRY_WATCHDOG`, `CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS`). For all four variables, a non-empty value already set in the launching shell is kept and the launch names it; an empty one counts as unset. A value set in a settings file's `env` block wins over the values the launcher injects.

## The moved-folder warning

The vault keeps project keys and bindings under a folder whose name is made from the project's name. Renaming or moving the primary project folder changes which vault folder resolves, so a launch falls through to the shared key, or finds none. `moai key-which glm` and the launcher warn when a sibling vault folder with the same name prefix but a different hex holds a key or a binding: the folder may have had an earlier name, or this folder may be another clone of the same project. Re-record the key with `moai key-use glm <name>`, or the shared key with `moai key-set glm --shared`.

## Check, list and remove

- `moai key-status glm` reports the state of the entry the pick order chooses — that it exists, is safe and decrypts — without showing the key. `key-status glm --shared` checks the shared entry, `key-status glm --name <name>` a named one.
- `moai key-list glm` lists every stored named glm key with its entry state and the project folders bound to it; a record it cannot read is reported, never silently skipped.
- `moai key-remove glm` only reports what it would remove; `moai key-remove glm --yes` removes it. `--shared` and `--name <name>` choose the shared entry or a named key. Removing a named key leaves its project bindings in place: a project bound to a removed key stops at its next launch until it gets another key. The vault's machine key and any old key file are never touched.

## Import an old key file, undo an update

A key kept in a plain file moves into the vault in two steps. `moai key-import-plan glm` previews the import (which file, which destination folder), never prints the value and writes nothing. `moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm` copies the previewed file's key into the vault; the read-back must match, and the old file stays. `--shared` on both commands imports into the shared entry instead of the project's.

Two commands undo one confirmed `moai update`, each from the receipt id that update printed. `moai keys-revert --receipt <keys-id> --permission-reference <ref> ~` removes a vault entry the update imported — only while the entry still holds what the update wrote; an entry changed since is skipped and named, and the original key file is never touched. `moai models-revert --receipt <models-id> --permission-reference <ref> ~` puts the launcher settings file back as the update's model save kept it — byte for byte, or no file when there was none; a file changed since is left alone and named.

## What the GLM route does not offer

A `moai glm` session reaches Claude Code through the z.ai gateway, and some Claude Code features need something the gateway does not provide. For some of them Claude Code still lists a tool, so a tool that is offered is not always a tool you can use. Not available on the GLM route: Artifact publishing, claude.ai connectors, Code Mode, the advisor, web-fetch subagents, the gateway's WebSearch, Remote Control, Channels, Chrome, and voice dictation. Remote Control and voice dictation need a claude.ai identity, which a GLM session does not have. The list is kept as text on this page; no command checks it at run time.

The launcher sets `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1` for a GLM session. It removes the Anthropic beta headers that the gateway rejects, and also turns off four things: context management, the beta fields in tool schemas, the format field of structured output, and MCP tool search. Claude Code 2.1.304 or later also retries without the context-management fields on its own when the gateway rejects them.

Which model and effort a session starts with is a launcher choice, not a key setting. The defaults and the flags that override them are in [Sessions](/setup/sessions/).
