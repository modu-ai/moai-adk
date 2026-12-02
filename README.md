# MoAI ADK

**English** · [한국어](README.ko.md) · [日本語](README.ja.md) · [中文](README.zh.md)

MoAI ADK is an open-source development kit that runs one workflow (read → plan → run → verify → audit → sync) inside Claude Code and Codex through a single shared `moai` skill, with GitHub Issues as the work ledger.

> **Status: release candidate, not yet released.** This branch (`v2026.11.0`) holds the Rust generation, version `2026.11.0-rc.1` (command `moai`). No release assets are published for it yet. The stable release today is the Go 3.x generation on the [`main`](https://github.com/modu-ai/moai-adk/tree/main) branch ([releases](https://github.com/modu-ai/moai-adk/releases)).

## Who it is for

Developers and teams who build software with Claude Code or Codex and want every change to carry recorded verification and an independent review before it merges.

## How it works

```mermaid
flowchart LR
    I["SPEC and card<br/>design and scope"] --> C["Take the card"]
    C --> W["Isolated worktree"]
    W --> R["Implement"]
    R --> V["Verify: run the checks,<br/>record exit codes"]
    V --> P["Pull request<br/>Moai-Spec trailer"]
    P --> A["Independent audit<br/>by another session"]
    A --> S["moai/audit status<br/>on the exact head"]
    S --> M["Merge"]
```

- **One card, one session.** The SPEC is the design; the card and its notes are the state.
- **No unobserved claims.** A check counts as passed only when its command ran and its output was read. Checks that did not run are reported as `not_run`, never as passed.
- **Independent audit.** A session other than the author reviews the exact head commit. The branch ruleset requires the `moai/audit` commit status before a pull request can merge.

The workflow text the hosts load is in [skills/moai/](skills/moai/SKILL.md).

## Status and compatibility

| Item | RC1 (`v2026.11.0` branch) | Go 3.x (`main` branch) |
| --- | --- | --- |
| Language | Rust | Go |
| Command | `moai` | `moai` |
| Version | `2026.11.0-rc.1` (prerelease, unreleased) | latest release `v3.1.2` |
| State folders | `.moai/` (new project; a project that began on the earlier RC keeps its `.moai-cli/`), `~/.moai/` (user; a write there is refused while it holds Go-generation files, was left by a stopped move or cannot be used) | `.moai/`, `~/.moai/` |
| Host entry | `/moai <request>` in Claude Code, `$moai <request>` in Codex | `/moai` commands in Claude Code |

The two generations do not update each other. Both can use a folder named `.moai`, so RC1 reads the marker files in it to tell whose it is before it changes anything there. Both commands are called `moai`; `moai --version` tells them apart (the release candidate ends its line with `(rust)`). Builds from before the rename also installed a file named `moai-cli`; the release candidate installs only `moai`, and an install or update will leave an existing `moai-cli` as it is.

**Supported platforms** (decided 2026-11-17, `SPEC-20261117-supported-platforms`): macOS on Apple silicon (`aarch64-apple-darwin`), Linux x86_64 (`x86_64-unknown-linux-gnu`) and Windows x86_64 (`x86_64-pc-windows-msvc`). Intel macOS and Linux arm64 are not supported: CI does not run them and the install scripts stop with an "Unsupported platform" message. CI tests Linux x86_64 and macOS arm64 and builds Windows x86_64; release archives are still published for macOS arm64 only.

**RC1 target scope** is macOS on Apple silicon (`aarch64-apple-darwin`) with Claude Code or Codex. This is a target, not a support guarantee: end-to-end tests of the hosts loading the skill have not run yet. The measured state of every combination is in [docs/support-matrix.md](docs/support-matrix.md) and [docs/host-support-matrix.md](docs/host-support-matrix.md).

## Install

### From a release (no Rust release yet)

The tree holds two installer scripts: `install/install.sh` (macOS and Linux) and `install/install.ps1` (Windows). Their addresses are `https://adk.mo.ai.kr/install.sh` and `https://adk.mo.ai.kr/install.ps1`, and the one-line commands are:

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

No Rust release exists yet (`gh release list` showed only Go 3.x releases on 2026-11-26), so until one is made these addresses serve the Go edition's scripts. To run RC1 now, build it from source (below). What the scripts do and which options they take is in [install/README.md](install/README.md). Release files will be verifiable with GitHub artifact attestations ([docs/release-attestation.md](docs/release-attestation.md)).

> 💡 **To cut costs — z.ai GLM recommended**: signing up via [this link](https://z.ai/subscribe?ic=1NDV03BGWU) grants bonus tokens. The link is also a way to sponsor moai-adk open-source development. Free models (GLM-4.7-Flash, GLM-4.5-Flash) exist too — see the [z.ai pricing](https://docs.z.ai/guides/overview/pricing).

### Build from source

Requirements: Git and [rustup](https://rustup.rs/). The toolchain is pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (Rust 1.94.1).

```sh
git clone https://github.com/modu-ai/moai-adk.git
cd moai-adk
git checkout v2026.11.0
cargo build --release --locked
./target/release/moai --version
```

The last command prints `moai 2026.11.0-rc.1 (rust)`; `./target/release/moai --version` prints the same line (the run on 2026-11-14 read it under the earlier file name `moai-cli`). These commands were run on 2026-11-14 on macOS 27.0.1 (arm64) with an empty Cargo home, at branch commit `0e9ad36fc4`; the release build took about 1 minute 26 seconds after the crate download, into an empty build folder on a heavily loaded machine. Other platforms were not tried with these exact steps.

## First run

The installer ends by printing the next steps, in this order:

1. `moai update` installs the MoAI skill and agents (it shows what it writes, then asks). The installer prints this step only when the skill is not installed yet.
2. In a project folder, start a session with `moai cc` (or `moai glm`).
3. In the session, run `/moai project` to set the project up.

The draft user flow also words the first request in natural language, in the host session at your project root:

- Claude Code: `/moai read this project and set it up`
- Codex: `$moai read this project and set it up`

Adding the `moai` skill to a project and these first-run steps and requests have **not been tested end to end yet** (`not_run`, pending the RC1 release). The draft user flow is in [docs/user-entry-draft.md](docs/user-entry-draft.md).

`moai --help` lists the internal commands the workflow calls. They are building blocks for the skill, not a daily interface.

## Facts

- Name: MoAI ADK (Agentic Development Kit)
- Repository: https://github.com/modu-ai/moai-adk
- License: Apache-2.0 ([LICENSE](LICENSE))
- RC1 implementation language: Rust; binary name `moai`
- RC1 version: `2026.11.0-rc.1` (prerelease, not yet released)
- RC1 target hosts: Claude Code and Codex on macOS arm64 (host end-to-end tests `not_run`)
- Work ledger: local cards (`moai card`); merge gate: the `moai/audit` commit status
- Previous generation: Go `moai` 3.x on the `main` branch
- Website: https://adk.mo.ai.kr (currently documents the Go 3.x generation)

## FAQ

**How is RC1 different from Go 3.x?**
RC1 is a rewrite in Rust with one common `moai` skill shared by Claude Code and Codex. A new project starts with a `.moai/` folder, and a project that began on the earlier RC keeps its `.moai-cli/` folder. The user state is in `~/.moai/`. While that folder holds Go 3.x files, was left by a stopped move or cannot be used, a plain RC1 command that would write there refuses and writes nothing, so it does not touch a Go 3.x setup. See [docs/rust-product-path.md](docs/rust-product-path.md).

**Can I use it today?**
You can build it from source and read the code and documents. It is not released, and the host end-to-end tests have not run. For daily use, the stable choice is still Go 3.x on `main`.

**Do I need both Claude Code and Codex?**
No. Either host is a target on its own. The same workflow text serves both; host differences are listed in [docs/host-support-matrix.md](docs/host-support-matrix.md).

**Does it change files in my home directory?**
RC1 keeps its user state in `~/.moai/`. While that folder holds the Go generation's files, was left by a stopped move or cannot be used, a plain RC1 command that would write there refuses and writes nothing. Commands that generate or apply managed files (for example project setup, host settings, hooks and skill copies) come as a plan → apply pair: the plan step writes nothing, and the apply step refuses to run without the plan's digest. Installing the skill into a host's skill folder is one of those explicit apply steps.

**How do I contribute?**
Read [CONTRIBUTING.md](CONTRIBUTING.md). You do not need to follow the internal claim and audit procedure; maintainers handle it for external pull requests.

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
