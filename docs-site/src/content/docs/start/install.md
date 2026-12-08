---
title: Install
description: Build MoAI ADK v4 from source today, what the installer scripts do after the first v4 release, how to verify the installation, and where its state lives.
sidebar:
  order: 1
---

MoAI installs one command, named `moai`. This page covers how to get it, how to check the installation, and where MoAI keeps its state.

You need a Claude Code install. MoAI starts its sessions in Claude Code, which you install yourself and sign in to; z.ai GLM runs through the same launcher (`moai glm`).

Supported platforms: macOS on Apple silicon, Linux x86_64 and Windows x86_64. Intel macOS and Linux arm64 are not supported; the installer scripts stop with an "Unsupported platform" message on them before anything is downloaded or written. No end-to-end test of Claude Code loading the skill on a release has run yet (`not_run`), so treat the platform list as the targets, not as a guarantee.

## Install today: build from source

No v4 release is published yet. The latest published release is still the Go edition, `v3.1.2` (read 2026-12-07). Until the first v4 release, MoAI v4 is built from source with Git, [rustup](https://rustup.rs/) and `cargo build --release --locked`. The steps are in `CONTRIBUTING.md`, section "Build and install the binary from source", in the v4 branch of the repository. The build produces one binary, named `moai`; put it on your PATH or run it by path.

## Install from a release (after the first v4 release)

Two installer scripts are in the repository's `install/` folder:

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

On Windows (PowerShell):

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

Until the first v4 release these two addresses still serve the Go edition's scripts, so do not run them to get v4. Once the files behind the addresses are replaced, the scripts do this:

- Download `moai-<target>.tar.xz` (`.zip` on Windows) and its `.sha256` file from the release named `moai-adk-v<version>`, and check the digest. A missing or different digest stops the install before anything outside a temporary folder is written.
- Place the binary at `~/.moai/versions/<version>/bin/moai` and link the `moai` command from `~/.moai/path`, so several versions can sit side by side and an upgrade replaces only a link.
- Never edit your PATH or shell profiles. When the `moai` command is not on PATH afterwards, they print the line to add, and you add it yourself.
- Offer to install the `moai` skill and the base agents into the Claude Code they find. They show what would be written and ask first.

Options: `--version <V>` pins a version, `--install-dir <D>` sets the folder of the `moai` link, `--language <code>` sets the conversation language and `--yes` accepts the skill and agent install without a question. The full list is in `install/README.md`.

## Check the installation

```sh
moai --version
```

The first line reads `moai <version> (rust)`. A development build prints, for example, `moai 4.2650.0-dev+105 (rust)`. Versions follow HeadVer: `4` is the generation and `{yearweek}` is the ISO week-year and week of the build as four digits (week 50 of 2026 is `2650`). A development build is `4.<yearweek>.0-dev+<build>`. A release is `4.<yearweek>.<n>`, and the releases of one week are numbered from `.0`. The Cargo package version is `4.0.0`; the second line of `moai --version` names it. The `(rust)` ending is what tells this generation apart from the Go edition of MoAI, which installs a command with the same name. When another `moai` comes first on PATH, or none is installed, the skill stops and says so rather than running against the wrong binary.

`moai install-inspect` shows the installed MoAI binaries: which versions sit where on this machine, and which user state folder they use.

## What moai update installs

`moai update` installs the `moai` skill (the instruction package Claude Code loads so it can run the workflow) and the base agents (the helper sessions the workflow hands its steps to) into the Claude Code it finds. It shows what it is about to write, then asks; only a yes writes. MoAI's sections in the host's settings files are part of that write. When everything is already installed and up to date, it says that. The update commands and their repair tools are on [Update](/setup/update/).

At a terminal, the installer and `moai update` ask once whether you take part in improving MoAI, and an install or update that completes closes with the address of the official documentation (https://adk.mo.ai.kr) and a request for a GitHub star. Both are described on [Update](/setup/update/#when-an-install-or-update-finishes).

## Where state lives

The **state** is the folders where MoAI keeps its records and settings. A plain `moai` command keeps project state in the project's `.moai/` folder and user state in the `.moai/` folder of your home (`~/.moai/`). Commands that would write managed files (host settings, hooks, skill copies; hooks are small scripts the host runs at fixed moments) show a plan of the writes first and apply only the plan you confirmed.

The Go edition can use a folder with the same name. v4 reads the marker files in a `.moai/` folder to tell whose it is, and a plain v4 command that would write into a folder holding Go-edition files refuses and writes nothing. [Migrating from v3.x to v4.x](/start/migrate-from-go/) covers moving such a folder.

## Install helper commands

- `moai install-inspect`: show the installed MoAI binaries.
- `moai build-number`: hand out the next install build number. Development builds are versioned `{head}.{yearweek}.0-dev+{build}`; `moai build-number next` records one new number above every number recorded before, so two builds never take the same one, and `moai build-number show` reads it without writing.

## Starting a session

`moai cc` starts a Claude Code session and `moai glm` starts one on z.ai GLM. The launchers take options such as `--model`, `--effort`, `--name` and `--permissions`; `--dry-run` prints the command they would start as JSON without starting anything. The full option list and the session roles are on [Sessions](/setup/sessions/), and the first-session order is on [First run](/start/first-run/).
