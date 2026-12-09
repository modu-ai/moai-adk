# MoAI ADK

**English** · [한국어](README.ko.md) · [日本語](README.ja.md) · [中文](README.zh.md)

MoAI ADK is an open-source development kit that runs one workflow (read → plan → run → verify → audit → sync) inside Claude Code through a single shared `moai` skill, with local cards (`moai card`) as the work ledger. Version 4 is a rewrite in Rust.

> **Status: in development, no v4 release yet.** This repository holds the Rust generation (v4, command `moai`). Its version form is `4.<yearweek>.<n>`, and no release of it has been published. The latest published release is still the Go 3.x generation on the [`main`](https://github.com/modu-ai/moai-adk/tree/main) branch (`v3.1.2`, [releases](https://github.com/modu-ai/moai-adk/releases)).

## Who it is for

Developers and teams who build software with Claude Code, or with z.ai GLM through the same launcher, and want every change to carry recorded verification and an independent review before it lands.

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
- **No unobserved claims.** A check counts as passed only when its command ran and its output was read. Checks that did not run are reported as `not_run`, never as passed.
- **Independent review.** A session other than the author reviews the exact head commit and records a verdict. A change lands on the local integration branch only with its check results and a passing verdict, and it lands once.
- **GitHub only for a release.** Pull requests and CI exist only for a release: one release branch `release/v{head}.{yearweek}.{n}`, one CI run that tests and builds on Linux, macOS and Windows, and one release pull request to `v4`.

The workflow text the host loads is in [skills/moai/](skills/moai/SKILL.md).

## Status and compatibility

| Item | v4 (Rust) | Go 3.x (`main` branch) |
| --- | --- | --- |
| Language | Rust | Go |
| Command | `moai` | `moai` |
| Version | `4.<yearweek>.<n>` (no release yet) | latest release `v3.1.2` |
| State folders | `.moai/` (new project; a project that began on an earlier build keeps its `.moai-cli/`), `~/.moai/` (user; a write there is refused while it holds Go-generation files, was left by a stopped move or cannot be used) | `.moai/`, `~/.moai/` |
| Host entry | `/moai <request>` in Claude Code; `moai glm` starts the same session on z.ai GLM | `/moai` commands in Claude Code |

The two generations do not update each other. Both can use a folder named `.moai`, so v4 reads the marker files in it to tell whose it is before it changes anything there. Both commands are called `moai`; `moai --version` tells them apart: the first line of v4 ends with `(rust)` and carries the HeadVer build, for example `moai 4.2650.0-dev+105 (rust)` for a development build.

Versions follow [HeadVer](https://github.com/line/headver). `4` is the generation and `<yearweek>` is the ISO week of the build (`2650` is week 50 of 2026). A development build is `4.<yearweek>.0-dev+<build>`. The releases of one week are numbered from `.0` (`4.2650.0`, then `4.2650.1`), each from a branch `release/v4.<yearweek>.<n>`. The Cargo package version is `4.0.0`, and the second line of `moai --version` names it.

**Supported platforms:** macOS on Apple silicon (`aarch64-apple-darwin`), Linux x86_64 (`x86_64-unknown-linux-gnu`) and Windows x86_64 (`x86_64-pc-windows-msvc`). Intel macOS and Linux arm64 are not supported, and the install scripts stop with an "Unsupported platform" message. CI runs only for a release, and then it tests and builds all three.

The target is Claude Code on these platforms. This is a target, not a support guarantee: end-to-end tests of a host loading the skill have not run yet (`not_run`).

The project's documentation is the Astro site in `docs-site/` in this repository; build it with `npm --prefix docs-site run build`. The official documentation address is https://adk.mo.ai.kr; until the first v4 release it still serves the Go 3.x documentation.

## Install

### From a release (no v4 release yet)

The tree holds two installer scripts: `install/install.sh` (macOS and Linux) and `install/install.ps1` (Windows). Their addresses are `https://adk.mo.ai.kr/install.sh` and `https://adk.mo.ai.kr/install.ps1`, and the one-line commands are:

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

No v4 release exists yet (`gh release list` showed only Go 3.x releases on 2026-12-07), so until the first one is published these addresses serve the Go edition's scripts. What the scripts do and which options they take is in [install/README.md](install/README.md).

### If this machine already has v3

When the first `moai` on your PATH is v3, the installer asks two questions, each showing what a yes will do. On a yes to the first it stops the v3 processes that run from that file (SIGTERM only, never SIGKILL). On a yes to the second it moves the Go-generation `~/.moai` into a backup and installs the skill and agents. Last, it renames the v3 file to `moai.v3-backup-<UTC>` in its own folder. It deletes nothing and prints the one-line command that undoes the rename. A no, no terminal, or a folder you cannot write changes nothing for that step and prints the exact commands. On Windows `install.ps1` ends no process and runs its steps in a different order, and it has not been run on Windows yet; the page below has the details. The steps, and the other way in (a v3 `moai update`), are in [Migrating from v3.x to v4.x](https://adk.mo.ai.kr/start/migrate-from-go/).

### From source

To run v4 now, build it from source. The steps are in [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source).

### Lower the cost with z.ai GLM

> 💡 **z.ai GLM recommended**: signing up via [this referral link](https://z.ai/subscribe?ic=1NDV03BGWU) grants bonus tokens. The referral link and the referral credit it earns are used for moai-adk open-source development. Free models (GLM-4.7-Flash, GLM-4.5-Flash) exist too; see the [z.ai pricing](https://docs.z.ai/guides/overview/pricing).

## First run

The installer ends by printing the next steps, in this order:

1. `moai update` installs the MoAI skill and agents (it shows what it writes, then asks). The installer prints this step only when the skill is not installed yet.
2. Make a project folder and enter it: `mkdir my-project && cd my-project` (the Windows script prints `New-Item -ItemType Directory my-project; Set-Location my-project`).
3. Start a session there with `moai cc` (or `moai glm`; `-l` starts a leader, `-a` an agent), then set the project up inside it with `/moai project`.

After that you can word the first request in natural language, in the Claude Code session at your project root: `/moai read this project and set it up`.

These first-run steps and requests have **not been tested end to end yet** (`not_run`, no v4 release exists to test against).

`moai --help` lists the commands you use directly. To list every command, including the building blocks the skill calls, give the `help` command the `--all` option.

At a terminal, an install that ends with the skill and agents in place, and a `moai update` that ends up to date or fully applied, close with the address of the official documentation (https://adk.mo.ai.kr) and a request for a GitHub star. Piped and `--json` output does not carry these lines.

## Taking part in improving MoAI (optional)

At a terminal, the installer and `moai update` ask once whether you take part (Enter means yes). Nothing is sent at that moment. When you take part and `moai` itself crashes in your terminal, it shows you a masked issue draft: the version, the operating system, the command names, the source location and one error line with values, paths and names masked. It then asks whether to send it, and the default is no. A yes posts the draft with your own `gh` account to the public repository github.com/modu-ai/moai-adk; without a signed-in `gh` you get the draft and the new-issue address. The same failure is not asked about twice. CI, pipes and Claude Code sessions are never asked, and an install run with `--yes` does not ask either.

```sh
moai participation        # show your answer
moai participation off    # stop taking part (`on` takes part again)
```

## Facts

- Name: MoAI ADK (Agentic Development Kit)
- Repository: https://github.com/modu-ai/moai-adk
- License: Apache-2.0 ([LICENSE](LICENSE))
- Implementation language: Rust; binary name `moai`
- Version form: `4.<yearweek>.<n>` (HeadVer; no v4 release yet)
- Host: Claude Code, and z.ai GLM through the same launcher
- Platforms: macOS arm64, Linux x86_64, Windows x86_64
- Work ledger: local cards (`moai card`)
- Release: one branch `release/v{head}.{yearweek}.{n}` and one pull request to `v4`; merge gate: the `moai/audit` commit status, posted by `audit-gate` from an independent review of the pull request head
- Previous generation: Go `moai` 3.x on the `main` branch
- Website: https://adk.mo.ai.kr (serves the Go 3.x generation until the first v4 release)

## FAQ

**How is v4 different from Go 3.x?**
v4 is a rewrite in Rust with one common `moai` skill for Claude Code. The work ledger is local cards, not GitHub Issues, and GitHub is used only for a release. The state is in `.moai/` and `~/.moai/`. While `~/.moai/` holds Go 3.x files, was left by a stopped move or cannot be used, a plain v4 command that would write there refuses and writes nothing, so it does not touch a Go 3.x setup.

**Can I use it today?**
You can build it from source and read the code and documents. No v4 release exists yet, and the host end-to-end tests have not run. For daily use, the stable choice is still Go 3.x on `main`.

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

## Relation to Anthropic and Claude Code

- MoAI ADK runs Claude Code, which you install yourself and connect to your Claude account or to another provider such as GLM.
- MoAI ADK is not an Anthropic product: Anthropic has not built, endorsed or partnered with it.
- It does not use the Claude Code or Anthropic name or logo as its own name or logo.
- It does not modify the Claude Code executable; it starts Claude Code as Anthropic publishes it.
- It does not ask for, store or relay your Claude account credentials or session tokens; signing in stays with Claude Code. A provider key you choose to use, such as a GLM key, is kept in moai's own key vault (`moai key-set glm`). `key-use` binds a project to a named key, `key-which` shows which key a launch uses, and `key-list` lists stored keys and their bound projects.

## License

Apache License 2.0. See [LICENSE](LICENSE).
