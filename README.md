<div align="center">

<img src="assets/images/moai-adk-og.jpg" alt="MoAI-ADK, the Agentic Development Kit: pixel-art moai statues on a coast at sunset" width="720" />

# MoAI ADK

**Plan, build, verify and review with Claude Code: one shared `moai` skill, a local card ledger, and an independent review before every change lands.**

[![GitHub stars](https://img.shields.io/github/stars/modu-ai/moai-adk?style=flat&label=%E2%98%85&color=08C)](https://github.com/modu-ai/moai-adk) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-08C?style=flat)](LICENSE) [![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](Cargo.toml) [![Host: Claude Code](https://img.shields.io/badge/Claude%20Code-D97757?style=flat)](https://claude.com/claude-code) [![Platforms: macOS arm64, Linux x86_64, Windows x86_64](https://img.shields.io/badge/macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Windows%20x86__64-4493F8?style=flat)](#status-and-compatibility) [![Documentation](https://img.shields.io/badge/docs-adk.mo.ai.kr-08C?style=flat)](https://adk.mo.ai.kr)

**English** · [한국어](README.ko.md) · [日本語](README.ja.md) · [中文](README.zh.md)

[Install](#install) · [First run](#first-run) · [Documentation](https://adk.mo.ai.kr) · [Releases](https://github.com/modu-ai/moai-adk/releases)

</div>

MoAI ADK is an open-source development kit that runs one workflow (read → plan → run → verify → audit → sync) inside Claude Code through a single shared `moai` skill, with local cards (`moai card`) as the work ledger. Version 4 is a rewrite in Rust, and its first release is 4.2650.0.

> **Status: v4 is released.** This repository holds the Rust generation (v4, command `moai`). Its version form is `4.<yearweek>.<n>`, and the first release is `4.2650.0` ([releases](https://github.com/modu-ai/moai-adk/releases)). The earlier Go 3.x generation stays on the [`main`](https://github.com/modu-ai/moai-adk/tree/main) branch (latest `v3.1.2`).

## Who it is for

Developers and teams who build software with Claude Code, or with z.ai GLM through the same launcher, and want every change to carry recorded verification and an independent review before it lands.

## Why MoAI ADK

Each point below is something the `moai` command or the skill does today; the commands are real and `moai help --all` lists them.

- **One skill, one workflow.** A single `moai` skill covers read, plan, run, audit, sync, project setup, update, improve, and the two team roles (`agent` and `leader`). The host loads only the part a request needs.
- **Verification you can check.** `moai check affected` picks the tests, scans, formatting and lint a change can break and runs them under one resource limit. A card records each command and its exit code, and a check that did not run is reported as `not_run`, never as passed.
- **Review by someone else.** The session that wrote a change never reviews it. Another session reads the exact commit, records a verdict, and the change lands once on the local integration branch.
- **Local first.** Cards, notes and verdicts live in a local ledger (`moai card`), so work does not wait for a server. GitHub is used only for a release, and `moai card-import-plan` can bring a repository's open issues in as cards.
- **Preview, then apply, with a way back.** Commands that write files come in pairs: the `-plan` command writes nothing and prints a digest, and the `-apply` command refuses to run without it. Hook sets, state moves, instruction-file replacements and updates each have a `-revert` or a recovery command.
- **Safe to start from v3.** The installer and `moai update` ask before they touch a Go 3.x setup, move the old state into a backup, and print the command that undoes the move. See [Migrating from v3.x to v4.x](docs-site/src/content/docs/start/migrate-from-go.md).
- **Parallel work without collisions.** One card is held by one session in its own worktree, with a write scope that is checked before every write.
- **Cost and host choice.** `moai cc` starts Claude Code; `moai glm` starts the same session on z.ai GLM, with keys kept in moai's own key vault.
- **A code map.** `moai index-build` builds an index of the repository that the skill uses to find code.
- **Your language.** The conversation language is one of English, 한국어, 日本語 or 中文, chosen at install (a menu or `--language`) and asked again when a project's profile is set up; everything the commands print stays English.

## How it works

```mermaid
flowchart TD
    I["SPEC and card<br/>design and scope"] --> C["Take the card"]
    C --> W["Own worktree"]
    W --> R["Implement"]
    R --> V["Verify: run the checks,<br/>record exit codes"]
    V --> A["Independent review<br/>by another session"]
    A --> L["Land once on the<br/>local integration branch"]
    L --> P["Release only: one release branch,<br/>one pull request to v4"]
```

- **One card, one session.** The SPEC is the design; the card and its notes are the state.
- **No unobserved claims.** A check counts as passed only when its command ran and its output was read.
- **Independent review.** A session other than the author reviews the exact head commit and records a verdict. A change lands only with its check results and a passing verdict.
- **GitHub only for a release.** Pull requests and CI exist only for a release: one release branch `release/v{head}.{yearweek}.{n}`, one CI run that tests and builds on Linux, macOS and Windows, and one release pull request to `v4`.

The workflow text the host loads is in [skills/moai/](skills/moai/SKILL.md).

## Install

### From a release

The installers are `install/install.sh` (macOS and Linux) and `install/install.ps1` (Windows), served from these addresses:

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

The installer finds the newest `moai-adk-v<version>` release (or the one you name with `--version`), downloads the archive for your platform (`moai-<target>.tar.xz`, `.zip` on Windows) and its `.sha256` from the release, and stops before writing anything if the checksum is missing or different. It never edits your PATH or shell profiles; it prints the line to add. What the scripts do and which options they take is in [install/README.md](install/README.md).

### If this machine already has v3

When the first `moai` on your PATH is v3, the installer asks two questions, each showing what a yes will do. On a yes to the first it stops the v3 processes that run from that file (SIGTERM only, never SIGKILL). On a yes to the second it moves the Go-generation `~/.moai` into a backup and installs the skill and agents. Last, it renames the v3 file to `moai.v3-backup-<UTC>` in its own folder. It deletes nothing and prints the one-line command that undoes the rename. A no, no terminal, or a folder you cannot write changes nothing for that step and prints the exact commands. The steps, and the other way in (a v3 `moai update`), are in [Migrating from v3.x to v4.x](docs-site/src/content/docs/start/migrate-from-go.md).

### From source

To build it yourself, follow [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source).

### Lower the cost with z.ai GLM

> 💡 **z.ai GLM recommended**: signing up via [this referral link](https://z.ai/subscribe?ic=1NDV03BGWU) grants bonus tokens. The referral link and the referral credit it earns are used for moai-adk open-source development. Free models (GLM-4.7-Flash, GLM-4.5-Flash) exist too; see the [z.ai pricing](https://docs.z.ai/guides/overview/pricing).

MoAI ADK runs Claude Code, which you install yourself and connect to your Claude account or to another provider such as GLM; sign-in stays with Claude Code. A provider key you choose to use is kept in moai's own key vault (`moai key-set glm`). `key-use` binds a project to a named key, `key-which` shows which key a launch uses, and `key-list` lists stored keys and their bound projects.

## First run

The installer ends by printing the next steps, in this order:

1. `moai update` installs the MoAI skill and agents (it shows what it writes, then asks). The installer prints this step only when the skill is not installed yet.
2. In a project folder, start a session with `moai cc` (or `moai glm`).
3. In the session, run `/moai project` to set the project up.

After that you can word the first request in natural language, in the Claude Code session at your project root: `/moai read this project and set it up`.

The installers are tested against a temporary home folder and a local test release (`tests/install_script_cli.rs`, `tests/install_archive_cli.rs`). A recorded end-to-end run of Claude Code loading the skill has not been done yet (`not_run`), so report what you find.

`moai --help` lists the commands you use directly. To list every command, including the building blocks the skill calls, give the `help` command the `--all` option.

At a terminal, an install that ends with the skill and agents in place, and a `moai update` that ends up to date or fully applied, close with the address of the official documentation (https://adk.mo.ai.kr) and a request for a GitHub star. Piped and `--json` output does not carry these lines.

## Taking part in improving MoAI (optional)

At a terminal, the installer and `moai update` ask once whether you take part (Enter means yes). Nothing is sent at that moment. When you take part and `moai` itself crashes in your terminal, it shows you a masked issue draft: the version, the operating system, the command names, the source location and one error line with values, paths and names masked. It then asks whether to send it, and the default is no. A yes posts the draft with your own `gh` account to the public repository github.com/modu-ai/moai-adk; without a signed-in `gh` you get the draft and the new-issue address. The same failure is not asked about twice. CI, pipes and Claude Code sessions are never asked, and an install run with `--yes` does not ask either.

```sh
moai participation        # show your answer
moai participation off    # stop taking part (`on` takes part again)
```

## Status and compatibility

| Item | v4 (Rust) | Go 3.x (`main` branch) |
| --- | --- | --- |
| Language | Rust | Go |
| Command | `moai` | `moai` |
| Version | `4.<yearweek>.<n>`, first release `4.2650.0` | latest release `v3.1.2` |
| State folders | `.moai/` (new project; a project that began on an earlier build keeps its `.moai-cli/`), `~/.moai/` (user; a write there is refused while it holds Go-generation files, was left by a stopped move or cannot be used) | `.moai/`, `~/.moai/` |
| Host entry | `/moai <request>` in Claude Code; `moai glm` starts the same session on z.ai GLM | `/moai` commands in Claude Code |

The two generations do not update each other. Both can use a folder named `.moai`, so v4 reads the marker files in it to tell whose it is before it changes anything there. Both commands are called `moai`; `moai --version` tells them apart: the first line of v4 ends with `(rust)` and carries the HeadVer build, for example `moai 4.2650.0-dev+110 (rust)` for a development build.

Versions follow [HeadVer](https://github.com/line/headver). `4` is the generation and `<yearweek>` is the ISO week of the build (`2650` is week 50 of 2026). A development build is `4.<yearweek>.0-dev+<build>`. The releases of one week are numbered from `.0` (`4.2650.0`, then `4.2650.1`), each from a branch `release/v4.<yearweek>.<n>`. The Cargo package version is `4.0.0`, and the second line of `moai --version` names it.

**Supported platforms:** macOS on Apple silicon (`aarch64-apple-darwin`), Linux x86_64 (`x86_64-unknown-linux-gnu`) and Windows x86_64 (`x86_64-pc-windows-msvc`). Intel macOS and Linux arm64 are not supported, and the install scripts stop with an "Unsupported platform" message. CI runs only for a release, and then it tests and builds all three.

The target is Claude Code on these platforms. This is a target, not a support guarantee.

The project's documentation is the site https://adk.mo.ai.kr and its source, the Astro site in `docs-site/` in this repository; build it with `npm --prefix docs-site run build`.

## Facts

- Name: MoAI ADK (Agentic Development Kit)
- Repository: https://github.com/modu-ai/moai-adk
- License: Apache-2.0 ([LICENSE](LICENSE))
- Implementation language: Rust; binary name `moai`
- Version form: `4.<yearweek>.<n>` (HeadVer); first release `4.2650.0`
- Host: Claude Code, and z.ai GLM through the same launcher
- Platforms: macOS arm64, Linux x86_64, Windows x86_64
- Work ledger: local cards (`moai card`)
- Release: one branch `release/v{head}.{yearweek}.{n}` and one pull request to `v4`; merge gate: the `moai/audit` commit status, posted by `audit-gate` from an independent review of the pull request head
- Previous generation: Go `moai` 3.x on the `main` branch
- Website: https://adk.mo.ai.kr

## FAQ

**How is v4 different from Go 3.x?**
v4 is a rewrite in Rust with one common `moai` skill for Claude Code. The work ledger is local cards, not GitHub Issues, and GitHub is used only for a release. The state is in `.moai/` and `~/.moai/`. While `~/.moai/` holds Go 3.x files, was left by a stopped move or cannot be used, a plain v4 command that would write there refuses and writes nothing, so it does not touch a Go 3.x setup.

**Can I use it today?**
Yes: install `4.2650.0` with the command above and start with `moai cc`. It is the first release of v4, and a recorded end-to-end run of a host loading the skill has not been done yet, so expect rough edges and report them. Go 3.x on `main` stays available.

**Which host do I need?**
Claude Code, which you install yourself. z.ai GLM runs through the same launcher with `moai glm`.

**Does it change files in my home directory?**
v4 keeps its user state in `~/.moai/`. While that folder holds the Go generation's files, was left by a stopped move or cannot be used, a plain v4 command that would write there refuses and writes nothing. Commands that generate or apply managed files (for example project setup, host settings, hooks and skill copies) come as a plan → apply pair: the plan step writes nothing, and the apply step refuses to run without the plan's digest. Installing the skill into a host's skill folder is one of those explicit apply steps. Your participation answer is kept in `~/.moai/config/participation.yaml`.

**How do I contribute?**
Read [CONTRIBUTING.md](CONTRIBUTING.md). You do not need to follow the maintainers' internal card and review procedure; maintainers handle it for external pull requests.

## Contributing, support and security

- Contribute: [CONTRIBUTING.md](CONTRIBUTING.md)
- Ask a question or get help: [SUPPORT.md](SUPPORT.md)
- Report a vulnerability privately: [SECURITY.md](SECURITY.md)
- Code of conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## License

Apache License 2.0. See [LICENSE](LICENSE).

---

## Star history

<a href="https://www.star-history.com/?type=date&repos=modu-ai%2Fmoai-adk">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&theme=dark&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
 </picture>
</a>
