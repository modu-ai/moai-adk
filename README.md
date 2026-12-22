<p align="center"><img src="assets/images/moai-adk-og.jpg" alt="MoAI-ADK, the Agentic Development Kit: pixel-art moai statues on a coast at sunset" width="720" /></p>

# MoAI ADK

MoAI ADK is an open-source development kit that runs one workflow (read → plan → run → verify → audit → sync) inside Claude Code through a single shared `moai` skill, with local cards (`moai card`) as the work ledger. Version 4 is a rewrite in Rust.

<div align="center">

[![GitHub stars](https://img.shields.io/github/stars/modu-ai/moai-adk?style=flat&label=%E2%98%85&color=08C)](https://github.com/modu-ai/moai-adk) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-08C?style=flat)](LICENSE) [![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](Cargo.toml) [![Host: Claude Code](https://img.shields.io/badge/Claude%20Code-D97757?style=flat)](https://claude.com/claude-code) [![Platforms: macOS arm64, Linux x86_64, Windows x86_64](https://img.shields.io/badge/macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Windows%20x86__64-4493F8?style=flat)](#status-and-compatibility) [![Documentation](https://img.shields.io/badge/docs-adk.mo.ai.kr-08C?style=flat)](https://adk.mo.ai.kr)

**English** · [한국어](README.ko.md) · [日本語](README.ja.md) · [中文](README.zh.md)

[Install](#install) · [First run](#first-run) · [Documentation](https://adk.mo.ai.kr) · [Releases](https://github.com/modu-ai/moai-adk/releases)

</div>

> **Status:** This repository holds the Rust generation (v4, command `moai`) on its default branch, [`main`](https://github.com/modu-ai/moai-adk/tree/main). The first v4 release is `4.2650.0` and the current one is [`4.2652.0`](https://github.com/modu-ai/moai-adk/releases/tag/moai-adk-v4.2652.0); the Go generation (3.x) stays available as the [`v3.*` release tags](https://github.com/modu-ai/moai-adk/tags) (latest release `v3.1.2`). v4's version form is `4.<yearweek>.<n>` (HeadVer).

> **Coming from v3?** A v3 `moai update` does not bring v4: you move by installing v4 fresh, with the one-liner under [Install](#install) (`curl -fsSL https://adk.mo.ai.kr/install.sh | sh`, on Windows `irm https://adk.mo.ai.kr/install.ps1 | iex`). If the first `moai` on your PATH is v3, the installer shows it and asks before it stops a running v3 (SIGTERM) and renames it to `moai.v3-backup-<UTC>`, then asks again before it moves the Go-generation `~/.moai` into a backup. It deletes nothing and prints the command that undoes each step; with no terminal to ask at and no `--yes`, it moves nothing. After that, `moai update` installs the MoAI skill and agents, and the installer offers to run it for you. Details: [Migrate from v3.x to v4.x](https://adk.mo.ai.kr/start/migrate-from-go/).

## What it does for you

MoAI chains plan → implement → real verification → independent review by another session for risky changes → landing into one flow inside Claude Code, and merges parallel sessions' work safely once — NeXT-Flow: Work in parallel. Land once. The problem is familiar: verification you cannot check, authors reviewing their own work, and parallel sessions colliding.

One change's journey: your session takes a card, implements it in its own worktree with a write scope that is checked before every write, and runs `moai check affected` — the checks that change can break. A risky change (deletion, permissions, gates, your HOME) then lands only after a session that did not write it passes that exact head, while a low-risk one lands on its passing check — once, on the integration branch ([how review works](https://adk.mo.ai.kr/workflow/review-and-merge/)).

## Install

### From a release

The installers are `install/install.sh` (macOS and Linux) and `install/install.ps1` (Windows), served from these addresses:

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

The installer picks the newest release, or the one you name with `--version`, downloads the archive for your platform (`moai-<target>.tar.xz`, `.zip` on Windows) with its `.sha256`, and stops before writing anything if the checksum is missing or different. It never edits your PATH or shell profiles; it prints the line to add. What the scripts do and which options they take is in [install/README.md](install/README.md).

The site serves the Rust edition's installer, so this one-liner installs v4; to build the binary from source instead, see [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source).

### If this machine already has v3

When the first `moai` on your PATH is v3, the installer asks two questions, each showing what a yes will do: stop the running v3 processes with SIGTERM (never SIGKILL) and rename the v3 file to `moai.v3-backup-<UTC>`, and move the Go-generation `~/.moai` into a backup. It deletes nothing and prints the command that undoes each step; the details, and why a v3 `moai update` does not bring v4 (v4 comes only from a new install), are in [Migrating from v3.x to v4.x](docs-site/src/content/docs/start/migrate-from-go.md).

### Lower the cost with z.ai GLM

> 💡 **z.ai GLM recommended**: signing up via [this referral link](https://z.ai/subscribe?ic=1NDV03BGWU) grants bonus tokens. The referral link and the referral credit it earns are used for moai-adk open-source development. Free models (GLM-4.7-Flash, GLM-4.5-Flash) exist too; see the [z.ai pricing](https://docs.z.ai/guides/overview/pricing).

MoAI ADK runs Claude Code, which you install yourself and connect to your Claude account or to another provider such as GLM; sign-in stays with Claude Code. A provider key you choose to use is kept in moai's own key vault (`moai key-set glm`). `key-use` binds a project to one key or a rotation (`moai key-use glm a,b` — every new launch picks the next name), `moai glm --key <name>` runs a single launch on exactly that key, `key-which` shows which key a launch takes, and `key-list` lists stored keys and their bound projects. When GLM answers 429, the inner code picks the fix: `[1302]` is the concurrency limit — wait a moment and relaunch, spreading parallel sessions over keys; `[1308]` is that key's 5-hour usage limit — resume the session on another key or wait for the reset (z.ai's peak hours run on UTC+8; see the [documentation](https://adk.mo.ai.kr/setup/keys-and-models/)).

## Quick start

With the binary installed, three steps take you from there to your first landed change:

1. In your project folder, start a session: `moai cc` (or `moai glm` for a z.ai GLM session).
2. In that session, set the project up: `/moai project`.
3. Run one change through a card: `moai card add --title "Add a greeting module"`, `moai card ready C-1`, `moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change`.

These steps are NeXT-Flow, MoAI's card flow — `moai card submit` refuses to hand a card in while the profile's `work_flow` names another flow, so pick NeXT-Flow when `/moai project` asks for the git work flow (an already-set profile changes in `.moai/project.yaml`, `work_flow.flow: next-flow`).

The step-by-step page — launcher options, a full card lap, and which update command touches what — is the [Quickstart](https://adk.mo.ai.kr/start/quickstart/) page on the docs site.

## First run

The installer ends by printing the next steps, in this order:

1. `moai update` installs the MoAI skill and agents (it shows what it writes, then asks).
2. In a project folder, start a session with `moai cc` (or `moai glm`).
3. In the session, run `/moai project` to set the project up.

After that, word the first request in natural language, in the Claude Code session at your project root — for example `/moai read this project and set it up`.

Claude Opus 5.6 and Sonnet 5.6 can be chosen as models (Claude Code 2.1.354 or later); the default models are unchanged.

`moai --help` lists the commands you use directly. To list every command, including the building blocks the skill calls, give the `help` command the `--all` option.

The installers are tested against a temporary home folder and a local test release (`tests/install_script_cli.rs`, `tests/install_archive_cli.rs`). A recorded end-to-end run of a host loading the skill has not been done yet (`not_run`), so report what you find.

## How it works

- **One card, one session.** The SPEC is the design; the card and its notes are the state.
- **No unobserved claims.** A check counts as passed only when its command ran and its output was read.
- **Independent review.** A risky change lands only after a session other than the author passes the exact head commit; a low-risk change lands on its passing card check ([details](https://adk.mo.ai.kr/workflow/review-and-merge/)).
- **GitHub for checks and releases, in NeXT-Flow itself.** NeXT-Flow opens a pull request only for a release: one release branch `release/v{head}.{yearweek}.{n}`, a release run that tests and builds on Linux, macOS and Windows, and one release pull request to `main`. Besides that, a landing can have its check run on GitHub when the project has the land gate workflow, and a card check can run there when turned on.

The workflow text the host loads is in [skills/moai/](skills/moai/SKILL.md).

## Alone or in a team

NeXT-Flow is one developer's flow: parallel agent sessions, each isolated, landing on your local integration branch. A team works on top of it with GitHub Flow, or with its own git-flow.

| Layer | Work | Shared |
| --- | --- | --- |
| Personal: NeXT-Flow | cards, worktrees, landing on the local integration branch | nothing of the card ledger |
| Team: GitHub Flow or git-flow | a pull request from that branch to `main`, human review, merge | SPECs, code, pull request reviews |

The card ledger is a local, personal tool and is not shared; a team shares SPECs (`.moai/specs`), code and pull request reviews. A team that uses git-flow opens the pull request to its own integration branch instead of `main`. Opening a pull request needs the branch on the remote, so turn on the `remote_copy` setting, which is off by default.

## Why MoAI ADK

Each point below is something the `moai` command or the skill does today; `moai --help` lists them.

- **One skill, one workflow.** A single `moai` skill covers read, plan, run, verify, audit and sync inside Claude Code; the host loads only the part a request needs, and `moai index-build` builds the code map index the skill uses to find code.
- **Verification you can check.** `moai check affected` picks the tests, scans, formatting and lint a change can break and runs them under one resource limit; a card records each command and its exit code, and a check that did not run is reported as `not_run`, never as passed.
- **Review by someone else.** The session that wrote a change never reviews it. A risky change lands only with another session's PASS on its exact head; a low-risk one lands on its passing card check, once, on the local integration branch.
- **Local first.** Cards, notes and verdicts live in a local ledger (`moai card`), so work does not wait for a server: without a GitHub answer the checks run on your machine, and `moai card-import-plan` previews importing a repository's open issues as cards.
- **Preview, then apply, with a way back.** Commands that write files come in pairs: the `-plan` command writes nothing and prints a digest, the `-apply` command refuses to run without it; hook sets, state moves, instruction-file replacements and updates each have a `-revert` or a recovery command.
- **Parallel work without collisions.** One card is held by one session in its own worktree, with a write scope that is checked before every write.
- **Your language.** The conversation language is one of English, 한국어, 日本語 or 中文, chosen at install (a menu or `--language`) and asked again when a project's profile is set up; everything the commands print stays English.

## Status and compatibility

| Item | v4 (Rust, `main` branch) | Go 3.x (`v3.*` release tags) |
| --- | --- | --- |
| Language | Rust | Go |
| Command | `moai` | `moai` |
| Version | `4.<yearweek>.<n>` | latest release `v3.1.2` |
| State folders | `.moai/` (new project; a project that began on an earlier build keeps its `.moai-cli/`), `~/.moai/` (user; a write there is refused while it holds Go-generation files, was left by a stopped move or cannot be used) | `.moai/`, `~/.moai/` |
| Host entry | `/moai <request>` in Claude Code; `moai glm` starts the same session on z.ai GLM | `/moai` commands in Claude Code |

The two generations do not update each other. Both can use a folder named `.moai`, so v4 reads the marker files in it to tell whose it is before it changes anything there. Both commands are called `moai`; `moai --version` tells them apart: the first line of v4 ends with `(rust)` and carries the HeadVer build, for example `moai 4.2650.0-dev+110 (rust)` for a development build.

Versions follow [HeadVer](https://github.com/line/headver). `4` is the generation and `<yearweek>` is the ISO week of the build (`2650` is week 50 of 2026). A development build is `4.<yearweek>.<serial>-dev+<build>`, where `<serial>` is the next release number of that week (0 when none was made yet), and the releases of one week are numbered from `.0`, each from a branch `release/v4.<yearweek>.<n>`. The Cargo package version is `4.0.0`; the second line of `moai --version` names it.

**Supported platforms:** macOS on Apple silicon (`aarch64-apple-darwin`), Linux x86_64 (`x86_64-unknown-linux-gnu`) and Windows x86_64 (`x86_64-pc-windows-msvc`). The Linux binary runs on glibc 2.17 or later, and the Windows installer needs Windows PowerShell 5.1 or later. Intel macOS and Linux arm64 are not supported, and the install scripts stop with an "Unsupported platform" message. A release tests and builds all three. The target host is Claude Code; that is a target, not a support guarantee.

The project's documentation is the site https://adk.mo.ai.kr and its source, the Astro site in `docs-site/` in this repository; build it with `npm --prefix docs-site run build`.

## Facts

- Name: MoAI ADK (Agentic Development Kit)
- Repository: https://github.com/modu-ai/moai-adk
- License: Apache-2.0 ([LICENSE](LICENSE))
- Implementation language: Rust; binary name `moai`
- Version form: `4.<yearweek>.<n>` (HeadVer); the releases of one week are numbered from `.0`
- Host: Claude Code, and z.ai GLM through the same launcher
- Platforms: macOS arm64, Linux x86_64, Windows x86_64
- Work ledger: local cards (`moai card`)
- Release: one branch `release/v{head}.{yearweek}.{n}` and one pull request to `main`, merge gate: the `moai/audit` commit status.
- Previous generation: Go `moai` 3.x, kept as the `v3.*` release tags
- Website: https://adk.mo.ai.kr

## FAQ

**Can I use it today?** Yes: install v4 with the one-liner under *Install*, or build the binary from source. Go 3.x stays available as the `v3.*` release tags (see *Status* at the top). Expect rough edges and report them.

**Which host do I need?** Claude Code, which you install yourself; z.ai GLM runs through the same launcher with `moai glm` (see *Install*).

**Does it change files in my home directory?** v4 keeps its user state in `~/.moai/`; the exact rule for when a write there is refused is the State folders row in *Status and compatibility*. Managed files are written only by an explicit plan → apply step (see *Why MoAI ADK*).

## Contributing, support and security

- Contribute: [CONTRIBUTING.md](CONTRIBUTING.md)
- Ask a question or get help: [SUPPORT.md](SUPPORT.md)
- Report a vulnerability privately: [SECURITY.md](SECURITY.md)
- Code of conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

---

## Star history

<a href="https://www.star-history.com/?type=date&repos=modu-ai%2Fmoai-adk">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&theme=dark&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
 </picture>
</a>
