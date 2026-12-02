---
title: Keys and models
description: Set up keys and models.
sidebar:
  order: 2
---

GLM keys live in moai's own key vault on this machine (`~/.moai/vault`). Key names and project bindings are stored only in the vault and are never committed to a repository. No command prints a key value, its length or a fingerprint; the one exception is `key-helper`, which hands the key to Claude Code's `apiKeyHelper` on a stdout that is not a terminal.

## What this page covers

- Storing GLM keys and naming them
- Binding a project to a named key
- Seeing which key a launch uses
- Checking and listing keys without showing them
- What a moved or renamed project folder does

## Commands

- `key-set`, `key-use`, `key-which`, `key-list`
- `key-status`, `key-remove`, `key-helper`
- `key-import-plan`, `key-import-apply`
- `keys-revert`
- `models-revert`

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

## Checking and listing keys

`moai key-status glm` reports the state of the entry the pick order chooses, without showing the key. `key-status glm --shared` checks the shared entry, and `key-status glm --name <name>` a named one. In a project with a binding, the answer names the bound key and points to `moai key-which glm`, which says which key a launch takes. `moai key-list glm` lists every stored named glm key with its entry state and the project folders bound to it; a record it cannot read is reported, never silently skipped. Neither command shows a key value, a length or a fingerprint.

## The moved-folder warning

The vault keeps project keys and bindings under a folder whose name is made from the project's name. Renaming or moving the primary project folder changes which vault folder resolves, so a launch falls through to the shared key, or finds none. `moai key-which glm` and the launcher warn when a sibling vault folder with the same name prefix but a different hex holds a key or a binding: the folder may have had an earlier name, or this folder may be another clone of the same project. Those are the two possibilities. The warning names the commands that re-record the key: `moai key-use glm <name>`, or `moai key-set glm --shared` for the shared key.

## Keys are never shown

A key command refused because a required argument is missing prints that command's fixed usage line and one fixed example, and the text quotes nothing from the line you typed. No command ever shows a key value, its length or a fingerprint; the one exception stays `key-helper` handing the key to Claude Code's `apiKeyHelper` on a stdout that is not a terminal.
