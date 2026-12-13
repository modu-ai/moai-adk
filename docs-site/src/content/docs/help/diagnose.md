---
title: Diagnose problems
description: Find problems in a MoAI setup with the setup checks, the tracked-folder warnings, the clone identity, and the lessons the problems teach.
sidebar:
  order: 1
---

When a step of the workflow misbehaves, the first question is which layer the problem sits in. MoAI reads a Claude Code setup it did not install by itself. The commands on this page divide by layer: the setup checks (`doctor`, `claude-doctor`) look at the host, `check-tree` looks at the folders the project tracks, `identity`, `baseline-inventory` and `snapshot-describe` tell you where you are and what changed, and the `improve-*` family turns problems the project has already observed into lessons. Most of these commands only inspect and report, so diagnosing cannot make anything worse; three write, and only under gates — `improve-note` appends one line to a notes file, and `improve-apply` and `improve-revert` change or restore a project skill or agent file.

![Four layers a problem can sit in, each with the command that reads it, and the narrowing order from one to four](../../../assets/a-diagnose-layers.png)

## When something breaks

Run them in this order. Each narrows the layer the problem lives in:

1. `moai doctor`: is the MoAI layer of the setup sound?
2. `moai claude-doctor`: does Claude Code actually read your instruction file?
3. `moai check-tree`: is anything wrong in the tracked MoAI folders themselves?
4. `moai identity`: which clone or worktree is this folder, really?

| Command | Run it to answer |
| --- | --- |
| `doctor` | Is the MoAI layer of this Claude Code setup sound? |
| `claude-doctor` | Does a session started here read your own AGENTS.md? |
| `check-tree` | Do the tracked MoAI folders hold anything they should not? |
| `identity` | Where does this path sit: which clone, which worktree, which state roots? |
| `baseline-inventory` | What are this checkout's baseline facts, as typed JSON? |
| `snapshot-describe` | What are this project's HEAD and tracked changes right now? |
| `improve-signals` | What problems has this project actually observed, as counted classes? |
| `improve-note` | How does one more observed problem get recorded? |
| `improve-plan` | What would a lesson item change in a project skill or agent file? |
| `improve-eval` | Do the recorded runs pass the project's evaluation cases? |
| `improve-apply` | How are saved lesson plans applied, under gates and limits? |
| `improve-revert` | How is one applied lesson round put back from its receipt? |

## The setup checks

`moai doctor` diagnoses the **moai layer** of your Claude Code setup: the part MoAI installs and manages, as opposed to Claude Code itself. It checks the Claude config folder, the Claude Code version against the features MoAI uses, the login source and an API key that overrides it, the managed locks and the inbound message value in the settings files, and the host's capabilities. For everything it cannot check itself, it names the Claude Code check to run instead. It prints variable names and states only, never a secret value. Two options widen it: `--auth-status` also runs `claude auth status` once, and `--table` prints the whole capability table. `moai claude-doctor <PROJECT>` answers one narrower question: whether a session started in that project reads your own `AGENTS.md`, the instruction file a host may silently pick from somewhere else — the check for "I edited AGENTS.md and nothing changed". It complements `CLAUDE.md`, the instruction file MoAI itself writes and reads.

When you report a bug, `moai doctor --issue-info` prints a block of thirteen lines to paste into the environment field of the bug form: the moai version, the operating system, how moai was installed, the shell, the `git` and Claude Code versions and what is left of the 3.x generation. It holds no path, user name, project name or secret, and a value it cannot read is `unknown`. 3.x has no such command.

## The tracked folders

`moai check-tree <PROJECT>` warns about what the tracked MoAI folders hold — the files git tracks under the project's `.moai/` folder. It warns about five things: a file over 1 MiB, text that holds a personal path such as `/Users/<name>` or `/home/<name>`, a session UUID, a file named like a credential, and a project id a person chose instead of the random one. It names the path and a count or a size, never the matched text, and it always answers. It is the warning stage, not a gate. Run it after importing cards or copying state around, before committing anything from those folders.

## Where you are

Three commands answer "which checkout is this and what changed in it". Each prints typed JSON on standard output and writes nothing:

- `moai identity <PATH>` shows where a path sits in its clone: which clone or worktree it belongs to and the state roots that go with it. It answers "is this the primary checkout or a card worktree?".
- `moai baseline-inventory <PROJECT>` lists a checkout's baseline facts, the recorded state a comparison starts from. With `--go-baseline-commit` it also compares the `.claude` trees of a Go-generation baseline commit (read with `ls-tree` only).
- `moai snapshot-describe <PROJECT>` describes a project's HEAD commit and a digest of its tracked changes. It is the short answer to "did anything change under me".

## Problems as lessons

The `improve-*` family reads the problems a project has already observed and turns them into lessons for the project's own skill and agent files. It reads observed facts only, never an agent's own claim (a READY, DONE, CANDIDATE or MERGE-READY note) and never another tool's memory.

`moai improve-signals <PROJECT>` reads the observed problems of a project as counted **classes** (problems of one kind, counted together). The facts are the audit FAIL notes and the `LANE-BLOCKED … kind=<kind>` notes of the card ledger, the cards titled `flaky: <test>` with their recurrence notes, and the lines of the project's `improve/notes.jsonl`. Each fact is a signal; signals of one problem form a class with a count, a first and last time, and at most five examples. A class seen once is `observed_once`, and seen twice or more it is `candidate`. It writes nothing and proposes nothing. A project without a ledger or notes file reports each as `absent`.

`moai improve-note --kind <KIND> --key <KEY> --text <TEXT>` appends one observed problem to that notes file, creating the folder and the file when absent. The kind is one of `correction`, `failure` or `false_claim`; the key is the topic or command the note is about, at most 80 characters; the text is at most 200, and a secret-shaped word is written as `[redacted]`. A link or anything but a regular file on the way is refused, never followed.

`moai improve-plan --target <TARGET> <PROJECT>` plans lessons for one project skill or agent file (a file the project's generation manifest owns; see [Project setup](/workflow/project-setup/)). It shows what one to three lesson items would do to the file: the old and new sha-256, the item lines, whether the file still equals its generated baseline, and a `plan_digest` that an apply step is bound to. A proposal that fails a gate (`not_allowed`, `test_weakening`, `items`, `drift`, `secret`, `front_matter` or `budget`) is refused with every failing reason, and nothing is written.

`moai improve-eval` judges recorded runs against the project's evaluation cases. Without `--results` it lists the cases with their sha-256 values and an `eval_digest`; with `--results` and that digest it checks each case's recorded before and after runs and prints one verdict: `accept`, `reject`, `needs_human` or `blocked`. Nothing is run and nothing is written.

`moai improve-apply` reads one to three saved `improve-plan` answers on standard input and applies the round you picked. `--plan-digest` must match the first plan, every target must still hold the bytes the plan read (a changed one answers `stale_plan` or `conflict`), and the plan's gates and limits are checked again: one round a UTC day, three proposals a round, three items and twenty added lines a proposal, and one change of a target in seven days. A success keeps a receipt with the before bytes; a refusal writes nothing. `moai improve-revert --receipt <ID>` puts one applied round back from that receipt; a file a person changed since the apply is skipped and named.

## Where to go next

[Files and folders](/reference/files/) is where the state folders these commands read are laid out, [Checks](/workflow/verify/) is how a change is verified once the problem is found, and [Commands](/reference/commands/) lists every command by group, `worktree-report` and `install-inspect` among them.
