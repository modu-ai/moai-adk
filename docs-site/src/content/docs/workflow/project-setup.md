---
title: Project setup
description: Start with moai cc and /moai project — MoAI previews every write and applies only the preview you saw.
sidebar:
  order: 1
---

MoAI ties plan → implement → real verification → independent review (for risky changes) → landing into one flow inside Claude Code. Setting a project up records how that flow runs in yours: it writes one **project profile** (`.moai/project.yaml`, at the project root) plus the generated files that hang off it — the managed section of `CLAUDE.md`, project agents and skills. You describe the project in your own words, MoAI proposes a profile, and nothing is written until you have seen exactly what would be written. To begin, run `moai cc` (or `moai glm`) in the project folder and type `/moai project`.

## plan → apply: read before write

Every writing command comes in a plan/apply pair. **Plan** reads the project and prints a preview; it writes nothing. **Apply** writes exactly that preview and refuses without `--plan-digest`, the digest of the preview it may apply — what lands is what you saw. Where a pair has a third command, **revert** undoes an apply. For the profile: `moai project-detect <project>` reads the facts and writes nothing, `moai project-plan <project>` previews the profile it proposes, you answer the interview questions between the two, and `moai project-apply` writes it only with the plan's digest.

## What the profile records

The profile is one YAML file recording what detection and the interview confirmed:

- `tools` — the languages and tool facts the interview confirmed.
- `work_flow` — the work flow the project runs, including its **integration branch** (the local branch every finished change joins; default `NeXT`).
- `shared_files` — files more than one card may need to write; never in a card's write scope, written only through a **line lease** (`moai card line-lease`; see [Cards](/workflow/cards/)).
- `forbidden_paths` — path patterns the session's own tools may not touch (next section).

## Forbidden paths

`forbidden_paths` is an optional top-level key with `patterns` and a `mode`:

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

Patterns are path-segment globs: without `/` a pattern matches one segment at any depth, with `/` it matches that run of consecutive segments, and `*` and `?` stay inside one segment. A Claude Code PreToolUse hook reads the list before a tool runs. It catches `Read`, `Grep` and `Glob` calls by the path fields they carry, shell commands by every word and redirection target of every command they split into — including commands behind `sh -c`, `eval` or a substitution — and the walking commands `find`, `du` and recursive `ls` by their start paths. An older moai that reads a profile carrying the key ignores it.

![How forbidden_paths glob patterns match path segments, and the observe and enforce branches](../../../assets/c-forbidden-paths.png)

*Where a pattern matches, and the two modes.*

`mode` decides what a caught call gets. **observe** — also the value when no mode is written — passes the call through and appends one `would_block` line to the hook's observe log, so a project can measure the noise before it blocks anyone. **enforce** refuses the call with a fixed reason that names the finding class and carries no byte of your command, path or pattern.

- The first install of the hook set is the `hooks-plan` then `hooks-apply` pair — plan previews the set, apply writes it. `moai update` refreshes an installed set; it does not install hooks where none are. A project whose installed set predates this key needs its settings rewritten the same way before the hook watches `Read`, `Grep` and `Glob` as well.

## Updating a project

MoAI moves, and the project's applied files move with it only when the update is applied. `moai project-update-plan` previews the whole update in one view — every file, every choice. `moai project-update-decline` declines a choice step until later; `moai project-update-keep` keeps the held step's files and clears the mark. `moai project-update-leftovers-apply` archives leftovers of an earlier generation into a backup; `moai project-update-leftovers-revert` puts them back. The apply also tidies the **generation manifest** — the record of which files MoAI's apply steps own: a managed entry whose file no longer exists and that no plan touches any more is dropped from the manifest, and the file itself is neither created nor deleted.

The manifest also records the build that last applied the project. When that build is older than the moai installed now, two places tell you: the session-start text carries one sentence asking the session to have the user run `/moai update`, and the status line's MoAI item shows the running build followed by `(🙏 /moai update)`. Applying the update again records the current build and both notices go away.

## Language and generated files

- `moai language-setup` chooses the writing language item by item; `moai language-set` records the conversation language in HOME. After it, cards, notes and chat follow the language you picked; commands, paths and code stay as they are.
- `moai agents-plan` previews the CLAUDE.md managed section and `moai agents-apply` writes it — the generated team-rules section at the end of the project's `CLAUDE.md`, regenerated from the profile.
- `moai generation-plan` previews the project's generated agent and skill files; `moai generation-apply` writes the previewed ones.
- `moai work-flow-plan` reads only: it prints the evidence behind the integration-branch question, so the answer comes from the repository instead of a guess.

## Where to go next

Daily use lives on the other workflow pages: [Cards](/workflow/cards/) for the local card ledger, [Checks](/workflow/verify/) for verifying a change, and [Documentation](/workflow/docs/) for what every SPEC owes the project's docs.
