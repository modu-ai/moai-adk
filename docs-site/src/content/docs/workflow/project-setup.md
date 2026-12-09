---
title: Project setup
description: Set a project up with /moai project, read the profile it writes, and keep it up to date.
sidebar:
  order: 1
---

Setting a project up for MoAI means writing one **project profile** (`.moai/project.yaml`, the file at the project root that records what the project is and how MoAI works in it) plus the generated files that hang off it — the managed section of `CLAUDE.md`, project agent and skill files, and more. You describe the project in your own words; MoAI proposes a profile; and nothing is written until you have seen exactly what would be written.

## The plan → apply shape

Every writing command on this page comes in a plan/apply pair, and all the pairs follow one shape. The **plan** command reads the project and prints a preview; it writes nothing. The **apply** command writes exactly that preview — and refuses without it, because it takes `--plan-digest` (the digest of the preview it is allowed to apply) as an argument, so what lands is what you saw. Where a pair has a third command, **revert** undoes an apply.

```mermaid
flowchart TD
    det["project-detect<br/>reads the facts, writes nothing"] --> plan["project-plan<br/>previews the whole profile"]
    plan --> apply["project-apply<br/>writes the previewed profile,<br/>only with its plan digest"]
    apply --> upd["project-update-plan<br/>previews the whole update in one view"]
    upd --> run["/moai update<br/>applies the update from the<br/>installed package"]
```

Start a session in the project folder with `moai cc` (or `moai glm`) and type `/moai project`; it walks the first half of the picture. `moai project-detect <project>` reads the project's facts and writes nothing. `moai project-plan <project>` previews the profile it proposes. You answer the interview questions between plan and apply, and `moai project-apply` writes the profile only when it is given the digest of the plan you saw.

## What the profile records

The profile is one YAML file and it records what detection and the interview confirmed:

- `tools` — the languages and tool facts the interview confirmed.
- `work_flow` — the work flow the project runs, including its **integration branch** (the one local branch every finished change joins; the default name is `NeXT`, and each project sets its own in this file).
- `shared_files` — files more than one card may need to write. A card never puts them in its scope; it writes them only through a **line lease** (a short lease on specific lines of the file, `moai card line-lease`; see [Cards](/workflow/cards/)).
- `forbidden_paths` — path patterns the session's own tools may not touch (next section).

## Forbidden paths

`forbidden_paths` is an optional top-level key with a list of `patterns` and a `mode`:

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

Patterns are path-segment globs: a pattern without `/` matches one segment at any depth, a pattern with `/` matches that run of consecutive segments, and `*` and `?` stay inside one segment. A Claude Code PreToolUse hook reads the list before a tool runs. It catches `Read`, `Grep` and `Glob` calls by the path fields they carry, and shell commands by every word and redirection target of every command they split into — including commands behind `sh -c`, `eval` or a substitution. The walking commands `find`, `du` and recursive `ls` are judged by their start paths too: a walk that starts outside the session checkout, or at a folder that is the ancestor of a pattern, is caught. An older moai that reads a profile carrying the key ignores it.

![How forbidden_paths glob patterns match path segments, and the observe and enforce branches](../../../assets/c-forbidden-paths.png)

*Where a pattern matches, and the two modes.*

`mode` decides what a caught call gets. **observe** (also the value when no mode is written) passes the call through and appends one `would_block` line to the hook's observe log, so a project can measure the noise before it blocks anyone. **enforce** refuses the call with a fixed reason that names the finding class and carries no byte of your command, path or pattern.

Two related facts about the hook's settings:

- When a hook refusal points you at a setting, it names the hook config file of the **HOME state folder** (`~/.moai`, the per-user folder where MoAI keeps its state): `~/.moai/hook-config.toml` (with a note about the older `~/.moai/config` file while only that one exists). The rules that are off by default — outside-project writes, shared-primary-checkout protection, protected-branch commits, the commit-identity guard — are turned on there.
- A project that already has the MoAI hook set installed needs its settings rewritten — by `moai update`, or by `hooks-plan` then `hooks-apply` — before the hook watches `Read`, `Grep` and `Glob` as well. `moai update` refreshes an installed set; it does not install hooks where none are.

## Updating a project

MoAI moves, and the project's applied files move with it only when the update is applied. `moai project-update-plan` previews the whole update in one view — every file, every choice, one plan. Where the preview offers a choice you would rather not answer now, `moai project-update-decline` declines that choice step (and can ask again later). Two commands handle what earlier generations left behind: `moai project-update-leftovers-apply` archives leftovers of an earlier generation into a backup, and `moai project-update-leftovers-revert` puts them back.

The update also tidies the generation manifest — the record of which files MoAI's apply steps own. When a managed entry names a file that no longer exists and that no plan touches any more, the preview carries a warning naming the file, and the apply drops that entry from the manifest. The file itself is not created and not deleted. Entries whose files still exist, entries the plan still writes (`CLAUDE.md`, `REVIEW.md`, `.gitignore`), and entries that record a file the plan remembers deleting, all stay.

### When the project is behind

MoAI records, in the project's generation manifest, the build that last applied it. When that record is older than the moai installed now, two places tell you: the session-start text carries one sentence asking the session to have the user run `/moai update`, and the status line's MoAI item shows the running build followed by `(🙏 /moai update)`. Applying the update again records the current build and both notices go away. A project this generation never applied carries neither notice.

## Language and generated files

- `moai language-setup` chooses the writing language item by item; `moai language-set` records the conversation language in HOME. After it, cards, notes and chat follow the language you picked; commands, paths and code stay as they are.
- `moai agents-plan` previews the CLAUDE.md managed section and `moai agents-apply` writes it — the generated team-rules section at the end of the project's `CLAUDE.md`, regenerated from the profile.
- `moai generation-plan` previews the project's generated agent and skill files; `moai generation-apply` writes the previewed ones.
- `moai work-flow-plan` reads only: it prints the evidence behind the integration-branch question, so the answer comes from the repository instead of a guess.

## Where to go next

The generated workflow's daily use lives on the other workflow pages: [Cards](/workflow/cards/) for the local card ledger (the work ledger; GitHub is not the ledger), [Checks](/workflow/verify/) for verifying changes, and [Documentation](/workflow/docs/) for what every SPEC owes the project's docs.
