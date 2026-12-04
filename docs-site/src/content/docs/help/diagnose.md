---
title: Diagnose problems
description: Find problems in a MoAI setup — the setup checks, the tracked-folder warnings, the clone identity, and the lessons the problems teach.
sidebar:
  order: 1
---

When a step of the workflow misbehaves, the first question is which layer the problem sits in: MoAI reads a Claude Code setup it did not install by itself, and every command on this page is **read-only** (it inspects and reports, and writes nothing), so diagnosing can never make anything worse. The commands divide by layer: the setup checks (`doctor`, `claude-doctor`) look at the host, `check-tree` looks at the folders the project tracks, `identity`, `baseline-inventory` and `snapshot-describe` tell you where you are and what changed, and the `improve-*` family turns problems the project has already observed into lessons.

![Four layers a problem can sit in, each with the command that reads it, and the narrowing order from one to four](../../../assets/a-diagnose-layers.png)

*The four layers, and the order that narrows a problem down.*

## When something breaks

Run them in this order — each narrows the layer the problem lives in:

1. `moai doctor` — is the MoAI layer of the setup sound?
2. `moai claude-doctor` — does Claude Code actually read your instruction files?
3. `moai check-tree` — is anything wrong in the tracked MoAI folders themselves?
4. `moai identity` — which clone or worktree is this folder, really?

| Command | Run it to answer |
| --- | --- |
| `doctor` | Is the MoAI layer of this Claude Code setup sound? |
| `claude-doctor` | Does a session started here read your own AGENTS.md? |
| `check-tree` | Do the tracked MoAI folders hold anything they should not? |
| `identity` | Where does this path sit — which clone, which worktree, which state roots? |
| `baseline-inventory` | What are this checkout's baseline facts, as typed JSON? |
| `snapshot-describe` | What are this project's HEAD and tracked changes right now? |
| `improve-signals` | What problems has this project actually observed, as counted classes? |
| `improve-note` | How does one more observed problem get recorded? |
| `improve-plan` | What would a lesson item change in a project skill or agent file? |
| `improve-eval` | Do the recorded runs pass the project's evaluation cases? |

## The setup checks

`moai doctor` diagnoses the **moai layer** of your Claude Code setup — the part MoAI installs and manages, as opposed to Claude Code itself. It checks the Claude config folder, the Claude Code version against the features MoAI uses, the login source and an API key that overrides it, the managed locks and the inbound message value in the settings files, and the host's capabilities. Everything it cannot check itself, it names as the Claude Code check to run instead. It prints variable names and states only, never a secret value. Two options widen it: `--auth-status` also runs `claude auth status` once, and `--table` prints the whole capability table — every host and feature with its docs line.

`moai claude-doctor <PROJECT>` answers one narrower question: whether a session started in that project reads your own `AGENTS.md` — the instruction file a host may silently pick from somewhere else. It is the check for "I edited AGENTS.md and nothing changed".

## The tracked folders

`moai check-tree <PROJECT>` warns about what the tracked MoAI folders hold: it reads the files git tracks under the project's `.moai/` and `.moai-cli/` folders (the current and the earlier generation's state folders — see [Files and folders](/reference/files/)) and warns about five things — a file over 1 MiB, text that holds a personal path such as `/Users/<name>`, a session UUID, a file named like a credential, and a project id a person chose instead of the random one. It names the path and a count or a size, never the matched text, and it always answers — it is the warning stage, not a gate. Run it after importing cards or copying state around, before committing anything from those folders.

## Where you are

Three commands answer "which checkout is this and what changed in it", each printing typed JSON on standard output and writing nothing:

- `moai identity <PATH>` shows where a path sits in its clone: which clone or worktree it belongs to and the state roots that go with it. The answer to "is this the primary checkout or a card worktree?".
- `moai baseline-inventory <PROJECT>` lists a checkout's baseline facts — the recorded state a comparison starts from. With `--go-baseline-commit` it also compares the `.claude` trees of a Go-generation baseline commit (read with `ls-tree` only).
- `moai snapshot-describe <PROJECT>` describes a project's HEAD commit and a digest of its tracked changes — the short answer to "did anything change under me".

## Problems as lessons

The `improve-*` family reads the problems a project has already observed and turns them into lessons for the project's own skill and agent files. It reads observed facts only — never an agent's own claims, never another tool's memory.

`moai improve-signals <PROJECT>` reads the observed problems of a project as counted **classes** (problems of one kind, counted together): the audit-FAIL notes and the `LANE-BLOCKED … kind=<kind>` notes of the card ledger, the cards titled `flaky: <test>` with their recurrence notes, and the lines of the project's `improve/notes.jsonl`. Each fact is a signal; signals of one problem form a class with a count, a first and last time, and at most five examples. A class seen once is `observed_once`, seen twice or more it is `candidate`. It writes nothing and proposes nothing.

`moai improve-note --kind <KIND> --key <KEY> --text <TEXT>` appends one observed problem to that notes file, creating it when absent. The kind is one of `correction`, `failure` or `false_claim`; the key is the topic or command the note is about; a secret-shaped word is written as `[redacted]`. A link or anything but a regular file on the way is refused, never followed.

`moai improve-plan --target <TARGET> <PROJECT>` plans lessons for one project skill or agent file (a file the project's generation manifest owns — see [Project setup](/workflow/project-setup/)). It shows what one to three lesson items would do to the file: the old and new sha-256, the item lines, and a `plan_digest` an apply step would be bound to. A proposal that fails a gate — not allowed on this file, weakening a test, drifted from its generated baseline, secret-shaped, over budget — is refused with every failing reason, and nothing is written.

`moai improve-eval` judges recorded runs against the project's evaluation cases. Without `--results` it lists the cases with their sha-256 values and an `eval_digest`; with `--results` and that digest it checks each case's recorded before and after runs and prints one verdict: `accept`, `reject`, `needs_human` or `blocked`. Nothing is run and nothing is written.

## Where to go next

[Files and folders](/reference/files/) is where the state folders these commands read are laid out, [Checks](/workflow/verify/) is how a change is verified once the problem is found, and [Commands](/reference/commands/) lists every command by group, `worktree-report` and `install-inspect` among them.
