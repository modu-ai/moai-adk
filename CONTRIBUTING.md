# Contributing to MoAI ADK

Thank you for your interest in MoAI ADK. Anyone can contribute: bug reports, questions, documentation fixes and code are all welcome.

This guide is for MoAI ADK v4, the Rust generation. No v4 release has been published yet. The Go 3.x generation lives on `main` and has its own guide there; please base v4 work on the `v4` branch.

By participating you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

1. **Search first.** Look through [open Issues](https://github.com/modu-ai/moai-adk/issues) and [Discussions](https://github.com/modu-ai/moai-adk/discussions) for the same topic.
2. **Open an Issue for anything non-trivial.** Use one of the Issue forms (bug fix, feature, investigation). For a larger change, agree on the scope in the Issue before writing code; a pull request that changes a lot without a prior discussion is hard to review.
3. **Questions go to Discussions**, not Issues. See [SUPPORT.md](SUPPORT.md).
4. **Security problems go to the private channel** in [SECURITY.md](SECURITY.md), never to a public Issue.

### Good first issues

Issues labelled [`good first issue`](https://github.com/modu-ai/moai-adk/labels/good%20first%20issue) are chosen to need little context about the internals. [`help wanted`](https://github.com/modu-ai/moai-adk/labels/help%20wanted) marks work where outside help is especially welcome. Leave a comment on the Issue before you start so two people do not do the same work.

## Development setup

You need Git, [rustup](https://rustup.rs/), [cargo-nextest](https://nexte.st/) and Python 3. The Rust toolchain is pinned in [`rust-toolchain.toml`](rust-toolchain.toml), so rustup selects the right version for you.

```sh
git clone https://github.com/<your-account>/moai-adk.git
cd moai-adk
git remote add upstream https://github.com/modu-ai/moai-adk.git
git fetch upstream
git checkout -b <your-branch> upstream/v4
cargo fetch --locked
```

`cargo fetch --locked` downloads the pinned dependencies once; the checks below then run offline.

### Build and install the binary from source

You need Git and [rustup](https://rustup.rs/) — the toolchain version is pinned in [`rust-toolchain.toml`](rust-toolchain.toml), so rustup selects the right one. The build produces one binary, named `moai`.

```sh
git clone https://github.com/modu-ai/moai-adk.git
cd moai-adk
git checkout v4
cargo build --release --locked
./target/release/moai --version
```

The last line should print `moai 4.<yearweek>.0-dev (rust)`: `4` is the HeadVer head, the next number is the ISO week of the build, and `-dev` marks a development build, which no release is. Put the built binary somewhere on your PATH, or run it by path until you do. These steps were measured on 2026-11-14 on macOS 27.0.1 (arm64) with an empty Cargo home, at branch commit `0e9ad36fc4`; the release build took about 1 minute 26 seconds after the crate download, into an empty build folder on a heavily loaded machine. Other platforms were not tried with these exact steps.

## The check set

Run the check set before you push. One script runs it: [`tools/local_check.sh`](tools/local_check.sh) — a release run (below) runs the same file on each platform, so a local run and CI cannot drift apart. It checks your HEAD merged with the latest tip of the integration branch on `origin` in a temporary worktree (name it with `LOCAL_CHECK_BASE_BRANCH=v4`), so commit your changes first; a tree with uncommitted changes fails the run without running anything. `LOCAL_CHECK_DRY_RUN=1 tools/local_check.sh` prints the steps without running them.

The script runs exactly these steps, in this order:

```sh
cargo fetch --locked
RUST_MIN_STACK=8388608 cargo nextest run --offline --locked --no-fail-fast
RUST_MIN_STACK=8388608 cargo test --offline --locked --doc
cargo clippy --offline --locked --all-targets -- -D warnings
cargo fmt --check
rustfmt --check --edition 2021 src/ops/*.rs
python3 -m unittest discover -v -s tests -p '*_test.py'
git diff --check <base>...<head>
```

The Python tests need PyYAML; CI runs them with Python 3.12 and `PyYAML==6.0.2` (`python -m pip install "PyYAML==6.0.2"`). CI does not run on an ordinary push or pull request: it runs once for a release, when a maintainer pushes a `release/v{head}.{yearweek}.{n}` branch, and then runs this check set and a build on Linux, macOS and Windows. A pull request to `v4` runs only the audit gate and the protected-check guard, so run the check set yourself before you open it.

Rules that apply to every change:

- **Do not report a check you did not run as passed.** If you could not run something, say so in the pull request and give the reason.
- **Add or update tests** with code changes. When you add or change a limit, test both sides of the edge.
- **Keep secrets out** of code, Issues, pull requests and logs: write the variable name, never its value.
- **Comments and instruction files are in English.** User-facing text can follow the language of the document it belongs to.

## Working on the documentation

The documentation site lives in [`docs-site/`](docs-site): Astro + Starlight, built with Node 24 ([`.nvmrc`](docs-site/.nvmrc)).

```sh
npm ci --prefix docs-site --cache target/npm-cache
npm run --prefix docs-site build
```

The English pages under `docs-site/src/content/docs/` are the source; the `ko/`, `ja/` and `zh/` folders mirror them page for page. After you change an English page, check the translations with:

```sh
cargo run --locked --offline --bin moai -- docs-sync --project .
```

After you bring a translated page back in line with its source, record the page as checked with `moai docs-stamp docs-site/src/content/docs/ko/<path>.md` (the same for `ja/` and `zh/`).

## Commits and pull requests

- **Target branch:** `v4`.
- **Link the Issue with `Refs #<number>`** in the pull request description. Please do not use closing keywords such as `Closes` or `Fixes`; maintainers close Issues after integration.
- **Commit messages:** a short imperative summary line, Conventional Commits style is welcome (`fix: …`, `docs: …`, `feat(scope): …`), followed by a body that explains why.
- **Keep the pull request focused** on one Issue. Unrelated cleanups belong in their own pull request.
- **Describe what you verified:** the commands you ran and their results.
- **Allow edits from maintainers** on your pull request. If your branch conflicts with the integration branch, or changes a file that the integration branch has also changed since you branched, it takes the latest integration branch once before the merge, and this lets a maintainer do that for you.

You do **not** need to use the internal pull request template, claim comments, commit trailers or the `## Self-Audit` section. Those belong to the maintainers' agent workflow, and maintainers fill them in for external contributions (see below).

## How an external pull request is reviewed and merged

MoAI ADK is developed with coding-agent sessions that follow the same workflow the kit provides. Your pull request joins that flow like this:

1. **Claim on your behalf.** A maintainer records a claim for your work on the linked Issue, so that no agent session starts the same work.
2. **No test run on the pull request.** A pull request to `v4` starts only `audit-gate` and `check-guard`; the check set runs once for a release, not for a pull request (see above). The evidence for your change is the check set you ran yourself, with its real output in the pull request description.
3. **Independent audit.** A reviewer session that did not write the change audits the exact head commit against the Issue, the diff and the evidence. It posts a verdict on the pull request, either PASS or FAIL. A FAIL lists what to fix.
4. **Merge gate.** The branch ruleset requires status checks before merge, among them `check-guard` and the `moai/audit` commit status on the audited head. The `audit-gate` check (`.github/workflows/audit-gate.yml`) reads the audit verdict comments on the pull request and posts the `moai/audit` status itself — success on PASS, failure otherwise — so no status is posted by hand; a verdict posted after the gate ran is picked up when the gate job is re-run. The `check-guard` check (`.github/workflows/check-guard.yml`) refuses a pull request that changes the repository's protected check files unless the pull request body declares `audit-tier: 2`. The ruleset does not require the branch to be up to date: a branch without conflicts and without a file that both sides changed merges as it is, without an update that would invalidate its audit. Otherwise the branch takes the latest integration branch once, and the new head needs its CI and a new audit.
5. **New pushes need a new audit.** Any new commit after the verdict invalidates it, and the audit runs again on the new head.

Expect review comments in English or Korean. A response-time target for first replies has not been set yet (**pending maintainer decision**).

## License of contributions

MoAI ADK is licensed under the [Apache License 2.0](LICENSE). There is no CLA and no DCO sign-off requirement. Under section 5 of the license, any contribution you intentionally submit for inclusion is provided under the same Apache-2.0 terms, unless you explicitly state otherwise.

## Contributing with a coding agent

You are welcome to use Claude Code or another agent. Please make sure that:

- the agent reads the repository's instruction files and the Issue before it changes anything;
- every check reported in the pull request was actually run, with its real output;
- you have read and understood the change you submit; you are responsible for it.

## Where to talk

- Questions and ideas: [GitHub Discussions](https://github.com/modu-ai/moai-adk/discussions)
- Bugs and tasks: [GitHub Issues](https://github.com/modu-ai/moai-adk/issues)
- Live chat: [Discord](https://discord.gg/Z7E7Mdc5aN). Decisions and anything that must be findable later go to an Issue or a Discussion.
