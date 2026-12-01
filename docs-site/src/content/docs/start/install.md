---
title: Install
description: Install MoAI ADK from a release or from source, verify the installation, and see where its state lives.
sidebar:
  order: 1
---

MoAI installs one command, named `moai`. This page covers what you need, the two ways to install it, how to check the installation, and where MoAI keeps its state.

## What you need

- **Git** — MoAI's flow works in git repositories.
- **A Claude Code install** — MoAI starts its sessions in Claude Code, which you install yourself and sign in to. z.ai GLM runs through the same launcher (`moai glm`).
- **[rustup](https://rustup.rs/)** — only for building from source; the toolchain version is pinned in the repository's `rust-toolchain.toml`.

Supported platforms: macOS on Apple silicon, Linux x86_64 and Windows x86_64. Intel macOS and Linux arm64 are not supported — the install scripts stop with an "Unsupported platform" message on them before anything is downloaded or written.

## Install from a release

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

On Windows (PowerShell):

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

No Rust release is published yet, so at the time of writing these addresses still serve the Go edition's install scripts. Until a Rust release is published, build from source (next section). The scripts take `--version <V>` to pin a version and `--channel rc` to also accept release candidates (prereleases). Neither script edits your PATH or shell profiles: when the `moai` command is not on PATH afterwards, they print the line to add, and you add it yourself.

## Build from source

Requirements: Git and rustup. The build produces one binary, named `moai`.

```sh
git clone https://github.com/modu-ai/moai-adk.git
cd moai-adk
git checkout v2026.11.0
cargo build --release --locked
./target/release/moai --version
```

The last line should print `moai 2026.11.0-rc.1 (rust)`. Put the built binary somewhere on your PATH, or run it by path until you do.

## Check the installation

```sh
moai --version
```

The first line reads `moai <version> (rust)` — for example `moai 2026.11.0-rc.1 (rust)`. The `(rust)` ending is what tells this generation apart from the Go edition of MoAI, which installs a command with the same name. When another `moai` comes first on PATH — or none is installed — the skill stops and says so, rather than running against the wrong binary.

`moai install-inspect` shows the installed MoAI binaries: which versions sit where on this machine, and which user state folder they use.

## What moai update installs

`moai update` installs the `moai` skill (the instruction package Claude Code loads so it can run the workflow) and the base agents (the helper sessions the workflow hands its steps to) into the Claude Code it finds. It shows what it is about to write, then asks; only a yes writes. MoAI's sections in the host's settings files are part of that write. When everything is already installed and up to date, it says that. The update commands and their repair tools are on [Update](/setup/update/).

## Where state lives

The **state** is the folders where MoAI keeps its records and settings. A plain `moai` command keeps project state in the project's `.moai/` folder and user state in the `.moai/` folder of your home (`~/.moai/`). A release install places each version at `~/.moai/versions/<version>/bin/moai` and links the `moai` command from `~/.moai/path`, so several versions can sit side by side and an upgrade replaces only a link. Commands that would write managed files — host settings, hooks (small scripts the host runs at fixed moments), skill copies — show a plan of the writes first and apply only the plan you confirmed.

## Install helper commands

- `moai install-inspect` — show the installed MoAI binaries.
- `moai bin-names-plan` — preview the `moai` file in this build's version folder. Versions installed before the rename kept the file name `moai-cli`; the plan says which name this build's folder holds, and `moai bin-names-apply` makes the previewed `moai` link so both names resolve to the same binary. Only this build's own version folder is touched — PATH, shell files and any other `moai` on the machine are never written.
- `moai build-number` — hand out the next install build number. Development builds are versioned `{head}.{yearweek}.{build}`; the command appends the next number to a log under `~/.moai/projects/` under a lock, so two builds never take the same number.

## Starting a session

`moai cc` starts a Claude Code session and `moai glm` starts one on z.ai GLM. The launchers take options such as `--model`, `--effort`, `--name` and `--permissions`; `--dry-run` prints the command they would start as JSON without starting anything. The full option list and the session roles are on [Sessions](/setup/sessions/), and the first-session order is on [First run](/start/first-run/).
