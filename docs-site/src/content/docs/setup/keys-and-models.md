---
title: Keys and models
description: Store provider keys in the vault, verify and remove them, share a key across projects, and undo an update's key work.
sidebar:
  order: 2
---

A **provider key** (the secret that authenticates sessions to a model provider, such as a z.ai GLM key) is stored once in the **vault** — MoAI's encrypted store under `~/.moai/vault` — and used by sessions afterwards without anyone seeing the value again. This page covers storing, checking and removing a key, the order in which a key is picked, the shared key for teams, and how to undo key work an update did.

## Why a vault

The vault keeps each key as one encrypted entry. Key commands never echo the value: the answer to a store or check command never contains it, and a status answer never shows the value, its length or a fingerprint. The first `moai key-set` creates the vault's machine key, which encrypts everything stored after it.

## Store a key

The value is read from standard input, never from the command line. In a terminal the command refuses unless you ask for the hidden prompt:

```sh
moai key-set glm --prompt
```

Type the key at the hidden prompt (echo off). Otherwise pass the value in from a file or a pipe:

```sh
moai key-set glm < key.txt
```

## Check it

```sh
moai key-status glm
```

`moai key-status` reports whether the entry exists, is intact and decrypts — without showing it. This is the check to run after storing: `exists and decrypts` means a session can use the key.

## Remove it

```sh
moai key-remove glm
```

Without `--yes` the command only reports what would be removed; `moai key-remove glm --yes` removes it. The vault's machine key and any legacy key file on disk are never touched.

## The pick order

```mermaid
flowchart LR
    env["ANTHROPIC_AUTH_TOKEN<br/>in the environment"] -->|"set"| run["that value is used"]
    env -->|"not set"| proj["the project key<br/>this project's vault entry"]
    proj -->|"found"| run
    proj -->|"not found"| shared["the shared key<br/>the vault's shared entry"]
```

Which key a GLM session runs with is decided in one order, first match wins:

1. **`ANTHROPIC_AUTH_TOKEN` in the environment** — the variable the provider client reads. If it is set, that value runs and the vault is not consulted.
2. **The project key** — the entry stored for the current project (`moai key-set glm` without `--shared`).
3. **The shared key** — the entry every project uses (`--shared`).

## A shared key for teams

`--shared` stores the key every project uses, in the vault's shared folder — one key to set on a machine that works in many projects:

```sh
moai key-set glm --shared --prompt
moai key-status glm --shared
moai key-remove glm --shared --yes
```

## What moai cc does with keys

`moai cc` does not read the vault: it starts Claude Code, which signs in itself. GLM sessions are the ones that need a stored key — the launcher needs `ANTHROPIC_AUTH_TOKEN` in the environment or a key file — and the vault feeds them through the host's own helper: `moai key-helper glm` prints the stored key (the project's entry, else the shared one) as the one thing on standard output, and Claude Code runs it as its `apiKeyHelper` (the helper command a host calls when it needs the key). It prints only to a standard output that is not a terminal; a terminal, a missing entry or a blocked entry prints one plain line on standard error and exits 1.

## Bring an old key file in

A key you kept in a plain file can move into the vault in two steps. `moai key-import-plan glm` previews the import — which file, which destination folder — without ever printing the value and without writing anything. `moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm` copies the previewed file's key in; the read-back must match, and the legacy file is kept.

## Undo an update's key work

Two revert commands undo what one `moai update` confirmed, each from the receipt id that update printed:

- `moai keys-revert --receipt <keys-id> --permission-reference <ref> ~` removes the vault entries the update imported — only while an entry still holds what the update wrote; an entry changed since is skipped and named. The original key file is never touched.
- `moai models-revert --receipt <models-id> --permission-reference <ref> ~` puts the launcher settings file back as the receipt of the update's model save kept it — the text before the save, byte for byte, or no file when there was none. A file changed since is left alone and named.

## Models and effort

Which model and effort a session starts with is a launcher pick, not a key setting — the defaults per host and role, and the flags that override them, are on [Sessions](/setup/sessions/).

Named keys — several named keys per project with per-project selection — are planned, not shipped yet; today a project has one entry per provider, plus the shared one.

## Where to go next

[Sessions](/setup/sessions/) for the launch flags, and [First run](/start/first-run/) for where storing a key sits in the first-session order.
