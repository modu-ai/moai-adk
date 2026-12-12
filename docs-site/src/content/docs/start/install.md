---
title: Install
description: Get the moai binary — build from source today, the installer scripts after the first v4 release — then check the installation and where state lives.
sidebar:
  order: 1
---

MoAI installs one command, named `moai`. You also need a Claude Code install: MoAI starts its sessions in Claude Code, which you install yourself and sign in to. z.ai GLM runs through the same launcher (`moai glm`).

## Install today: build from source

No v4 release is published yet: the latest published release is still the Go edition, `v3.1.2` (`gh release list`, read 2026-12-09; `v3.1.3` exists only as a Draft release). Until the first v4 release, build from source with Git and [rustup](https://rustup.rs/): the steps are in `CONTRIBUTING.md`, section "Build and install the binary from source", in the v4 branch — clone the repository ([github.com/modu-ai/moai-adk](https://github.com/modu-ai/moai-adk)), check out `v4`, run `cargo build --release --locked`.

The build produces one binary, named `moai`; put it on your PATH or run it by path.

Targets: macOS on Apple silicon, Linux x86_64 and Windows x86_64. Intel macOS and Linux arm64 are not supported — the installer scripts stop with an "Unsupported platform" message on them before anything is downloaded or written. No end-to-end test of Claude Code loading the skill on a release has run yet (`not_run`), so treat the list as the targets, not as a guarantee.

## Install from a release (after the first v4 release)

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

On Windows (PowerShell):

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

Today these two addresses still serve the Go edition's installer (the file behind the first address opens "MoAI-ADK Go Edition Installer", read 2026-12-09), so do not run them to get v4. Once the files behind the addresses are replaced, the scripts do this:

- Download the release archive and its checksum, and check the digest; a missing or different digest stops the install before anything outside a temporary folder is written.
- Place the binary at `~/.moai/versions/<version>/bin/moai` and link the `moai` command from `~/.moai/path`, so versions sit side by side and an upgrade replaces only a link.
- Never edit your PATH or shell profiles: when `moai` is not on PATH afterwards, they print the line to add and you add it yourself.
- Offer to install the `moai` skill and the base agents into the Claude Code they find, showing what would be written and asking first.

Options: `--version <V>` pins a version, `--install-dir <D>` sets the folder of the link, `--language <code>` sets the conversation language, `--yes` answers the questions; the full list is in `install/README.md`.

## Check the installation

```sh
moai --version
```

The first line reads `moai <version> (rust)` — for example `moai 4.2650.0-dev+110 (rust)`. Versions follow HeadVer: `4` is the generation, `{yearweek}` is the ISO week of the build's UTC date as four digits; a development build is `4.<yearweek>.<serial>-dev+<build>`, where `<serial>` is the next release number of that week (0 when none was made yet), a release is `4.<yearweek>.<n>`, and `n` starts at `.0` for each head and week. The `(rust)` ending separates this generation from the Go edition, which installs a command with the same name.

`moai install-inspect` lists the installed MoAI binaries: which versions sit where on this machine.

## `moai update`

`moai update` installs the `moai` skill and the base agents into the Claude Code it finds. It shows what it is about to write, then asks; only a yes writes. At a terminal it also asks once whether you take part in improving MoAI, and a completed install or update closes with the documentation address (https://adk.mo.ai.kr) and a request for a GitHub star. Details and the recovery commands: [Update](/setup/update/).

## Where state lives

Project state stays in the project's `.moai/` folder and user state in `~/.moai/`. Commands that would write managed files (host settings, hooks, skill copies) show a plan of the writes first. A plain v4 command refuses to write into a `.moai/` folder that holds Go-generation marker files; [Migrating from v3.x to v4.x](/start/migrate-from-go/) covers moving such a folder.

## Start a session

`moai cc` starts a Claude Code session and `moai glm` starts one on z.ai GLM. The launch options are on [Sessions](/setup/sessions/), and the order of your first session is on [First run](/start/first-run/).
