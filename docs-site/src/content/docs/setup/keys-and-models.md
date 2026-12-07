---
title: Keys and models
description: Store GLM keys in the vault, pick which key a launch uses, and undo what an update changed.
sidebar:
  order: 2
---

MoAI can run a session on GLM (z.ai) through the same Claude Code launcher: `moai glm`. If you sign up for z.ai, you can use the [referral link](https://z.ai/subscribe?ic=1NDV03BGWU). The referral link and the referral credit it earns are used for moai-adk open-source development. z.ai also has free models (GLM-4.7-Flash, GLM-4.5-Flash); see the [z.ai pricing](https://docs.z.ai/guides/overview/pricing).

GLM keys live in moai's own key vault on this machine (`~/.moai/vault`). Key names and project bindings are stored only in the vault and are never committed to a repository. No command prints a key value, its length or a fingerprint; the one exception is `key-helper`, which hands the key to Claude Code's `apiKeyHelper` on a stdout that is not a terminal.

The key commands are `key-set`, `key-use`, `key-which` and `key-list`, with `key-status` and `key-helper` beside them; each runs as `moai <command>`.

## What this page covers

- Storing GLM keys and naming them
- Binding a project to a named key
- Seeing which key a launch uses
- Checking, listing and removing keys without showing them
- What a moved or renamed project folder does
- Importing an old key file, and undoing what an update changed with a key or a model

## Storing keys

`moai key-set glm` stores a GLM key in the vault. Give the value at a hidden prompt (`moai key-set glm --prompt`) or on standard input (`moai key-set glm < key.txt`); the prompt hides its input, so what you type is never echoed. `moai key-set glm --shared` stores the key every project uses together: the shared entry a launch falls back to when it has no key of its own.

## Naming keys

`moai key-set glm --name work --prompt` stores a key under the name `work`. Named keys let different projects on one machine use different keys.

## Binding a project

Run `moai key-use glm work` in the project folder: the project then uses the key stored as `work`. `moai key-use glm --clear` removes the binding; it does not delete the stored key.

## Which key a launch uses

`moai key-which glm` names the key a `moai glm` launch from the current folder takes, and where it comes from. The environment variable `ANTHROPIC_AUTH_TOKEN` comes first: when it is set, the launch takes it and the vault is not read, and `key-which glm` also names the vault pick the variable bypasses, the source and the bound name the vault would choose with the variable unset.

## The pick order

1. The `ANTHROPIC_AUTH_TOKEN` environment variable
2. The name bound to the project (`moai key-use glm`)
3. The project's own vault entry
4. The shared entry (`moai key-set glm --shared`)

A launch that picks a project's bound name stops when that key is absent or unreadable. It never falls through to another key; re-record the key or set the shared key before launching.

## Checking, listing and removing keys

`moai key-status glm` reports the state of the entry the pick order chooses, without showing the key. `key-status glm --shared` checks the shared entry, and `key-status glm --name <name>` a named one. In a project with a binding, the answer names the bound key and points to `moai key-which glm`, which says which key a launch takes. `moai key-list glm` lists every stored named glm key with its entry state and the project folders bound to it; a record it cannot read is reported, never silently skipped. Neither command shows a key value, a length or a fingerprint.

`moai key-remove glm` only reports what it would remove; `moai key-remove glm --yes` removes it. `--shared` and `--name <name>` choose the shared entry or a named key. For a named key the answer also lists the projects bound to the name, and their bindings stay: a project bound to a removed key stops at its next launch until it gets another key. The vault's machine key and any old key file are never touched.

## The moved-folder warning

The vault keeps project keys and bindings under a folder whose name is made from the project's name. Renaming or moving the primary project folder changes which vault folder resolves, so a launch falls through to the shared key, or finds none. `moai key-which glm` and the launcher warn when a sibling vault folder with the same name prefix but a different hex holds a key or a binding: the folder may have had an earlier name, or this folder may be another clone of the same project. Those are the two possibilities. The warning names the commands that re-record the key: `moai key-use glm <name>`, or `moai key-set glm --shared` for the shared key.

## Importing an old key file

A key kept in a plain file moves into the vault in two steps. `moai key-import-plan glm` previews the import (which file, which destination folder), never prints the value and writes nothing. `moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm` copies the previewed file's key into the vault; the read-back must match, and the old file stays. `--shared` on both commands imports into the shared entry instead of the project's.

## Undoing what an update did

Two commands undo one confirmed `moai update`; each starts from the receipt id that update printed.

- `moai keys-revert --receipt <keys-id> --permission-reference <ref> ~` removes a vault entry the update imported, only while the entry still holds what the update wrote; an entry changed since is skipped and named. The original key file is never touched.
- `moai models-revert --receipt <models-id> --permission-reference <ref> ~` puts the launcher settings file back as the update's model save kept it: the text before the save, byte for byte, or no file when there was none. A file changed since is left alone and named.

## What the GLM route does not offer

A `moai glm` session reaches Claude Code through the z.ai gateway, and some Claude Code features need something the gateway does not provide. For some of them Claude Code still lists a tool, so a tool that is offered is not always a tool you can use. These are not available on the GLM route:

- Artifact publishing
- claude.ai connectors
- Code Mode
- The advisor
- Web-fetch subagents
- The gateway's WebSearch
- Remote Control
- Channels
- Chrome
- Voice dictation

Remote Control and voice dictation need a claude.ai identity, which a GLM session does not have. The list is kept as text on this page; no command checks it at run time.

## The beta switch

The launcher sets `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1` for a GLM session. It removes the Anthropic beta headers that the gateway rejects. The same switch also turns off four things:

- Context management
- The beta fields in tool schemas
- The format field of structured output
- MCP tool search

Claude Code 2.1.304 or later also retries without the context-management fields on its own when the gateway rejects them.

## Models and effort

Which model and effort a session starts with is a launcher choice, not a key setting. The defaults and the flags that override them are in [Sessions](/setup/sessions/).
