//! `check` (SPEC-20261120-check-affected): checks over a change. One word, one action; the
//! logic is `moai_cli::check_affected`.

use std::path::PathBuf;

/// Pick the tests a change can break and check them
///
/// `moai check affected <base>..<head>` picks, from the paths the range changes, every test
/// target of the same area (the file, the folder or the operation) and of the area's first
/// word, the changed test files, fixtures and shared helpers, every target
/// `tools/repo_scans.json` names and the tests that name this host's operating system. It
/// picks and runs no Python test. It adds the library and binary tests, `git diff --check`,
/// `cargo fmt`, `rustfmt --edition 2021` of each changed operation file, `bash -n` of each
/// changed script and `cargo clippy`; the tests run in one call.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Runs commands. Pick the tests a range can break, run them, answer in one line
    ///
    /// Runs commands (`--list` only reads). The range is `<base>..<head>` (two dots); the changed
    /// paths are `<base>...<head>`, so a head behind its base's tip counts only its own changes.
    /// The checkout must be at the head with no modified tracked file, otherwise nothing runs.
    /// The cheap steps all run; after any failed step no later step starts, the answer's `skipped`
    /// lists the steps that did not start and `stopped_at` names the failed step; `--keep-going`
    /// runs every step anyway. The first heavy step of a Rust repository is the `ledger` step of
    /// `check fast` (the tests that fail when a hand-kept table was not updated), so a failed
    /// `ledger` step stops `clippy` and `test`. The cargo steps (clippy,
    /// one `test` call by `cargo nextest run`, or `cargo test` when nextest is missing) run under
    /// one heavy slot held from the first to the last; a slot that is not obtained gives its exit
    /// code to each of them and no cargo starts. The `test` step runs with a test-thread cap: the
    /// value saved as `test_threads` in the slot folder's `resources.json`
    /// (SPEC-20261128-resource-defaults) when the file holds one, else the built-in 4 (also when
    /// the file cannot be read or used), given to nextest as `-j <n>` and to `cargo test` as
    /// `RUST_TEST_THREADS=<n>`; a `NEXTEST_TEST_THREADS` or `RUST_TEST_THREADS` the caller set
    /// stays as it is and wins over both. The `test` step also gets a private `TMPDIR`: a new
    /// `moai-affected-<id>` folder under the first root of the caller's `TMPDIR`, the macOS user
    /// temporary folder and `/tmp` that lies outside the worktree, inside no git repository and
    /// has no session id shape in its path (the other steps keep the caller's `TMPDIR`; with no
    /// such root the test step inherits it). A passed `test` step removes that folder and
    /// nothing else; a failed one keeps it. The answer's `test_tmpdir` says `removed`, `kept`
    /// (with its path), `left` (with the reason it was not removed), `inherited` (with the
    /// reason) or `not_run`. The answer has one `summary` line of `key=value` words in a fixed
    /// order: `check-affected`, base, head, targets, scans, `selection=lane` (only a `--lane` run
    /// writes it: its `summary.txt` is no check result for a READY or REPAIRED note, a bare run is),
    /// `selection=card` (only a `--card` run that narrowed writes it; its `summary.txt` is a
    /// check result for a READY or REPAIRED note; a `--card` run falls back to the full set only
    /// when it lacks a table it needs, a missing area table or an unreadable scan table, and then
    /// writes the bare line) followed by `card_by=<reasons>` (the sorted `area:<name>`,
    /// `module:<word>` and `units:<module path>` reasons why the set is narrow, or `none`) and,
    /// when the range holds a path the card set cannot narrow, `card_deferred=<reason>` (dependencies,
    /// build-settings, common-settings, ledger-storage, permission or audit-floor: the landing's
    /// wide check covers it), then `card_rule=4` (the card selection rule of the run: the landing
    /// batch counts the cover of a card result only when it carries this word),
    /// `test-threads=<n>` (the cap the
    /// `test` step ran with), the exit status of each step in the order they ran, then
    /// `result=PASS` when every status is 0 and `result=FAIL` otherwise. A run whose slot waited
    /// for CPU headroom (`min_cpu_free_pct` in the slot folder's `limits.json`) also writes
    /// `slot_wait=<seconds>` before `result=`; a run that did not wait writes no such word.
    /// Which checks run follows from a `Cargo.toml` at the top folder of the repository and from
    /// `checks`, the list of check commands in `.moai/project.yaml` (no profile, one that cannot
    /// be read, and an absent or empty list all count as no `checks`). The five rules:
    /// {n}1. A `Cargo.toml` at the top folder and `checks`: the cargo steps, then the declared
    /// checks.
    /// {n}2. A `Cargo.toml` at the top folder and no `checks`: the cargo steps only.
    /// {n}3. No `Cargo.toml` at the top folder and `checks`: the declared checks only, also when a
    /// `.rs` file is tracked.
    /// {n}4. No `Cargo.toml` at the top folder, no `checks`, and a tracked `.rs` file or a git
    /// that cannot answer: the cargo steps only.
    /// {n}5. Anything else: nothing is verified and the result is `not_run`.
    ///
    /// Each declared check is a heavy `sh -c` step labeled `check:<id>`, in the declared order.
    /// `git diff --check` and `bash -n` of each changed script run under every rule. A
    /// `Cargo.toml` that the merge base holds and the range deletes counts as one at the top
    /// folder, and so does a merge base git cannot read. Under rule 3 the summary line carries
    /// `rust=not_run` when the head tracks a `.rs` file or a `Cargo.toml` below the top folder, or
    /// git cannot answer. A `Cargo.toml` at the top folder beside a profile that cannot be read
    /// adds `declared=unreadable` to the line. Under rule 5, when no step failed, the result is
    /// `not_run`, never `PASS`: the line ends in `result=not_run`, the answer's `not_run.next`
    /// says what to write in the profile, and the READY note gate takes no check result from it.
    /// The command exits 0 only when the summary says `result=PASS`; `result=FAIL` and
    /// `result=not_run` exit 1 with the same answer printed (`--list` has no result and exits 0).
    /// Writes the step logs,
    /// `heavy-slot.log` and `summary.txt` (the summary line, whatever its result: the check result
    /// `card note` reads before it keeps a READY or REPAIRED note of this head) under
    /// `<build folder>/check-affected-<head>` (or `--out`). The bare command
    /// selects the full set; `--lane` selects the precise lane set, a subset of it: a scan of
    /// `tools/repo_scans.json` joins only when a changed path is in its scope or is one of its
    /// rule files, a change to `tests/common/<sub>.rs` selects only the tests that name
    /// `common::<sub>`, and a test tagged with the host OS joins only by its area. A changed
    /// `skills/` or `docs/` path selects the tests whose source names that path, in both sets.
    /// Two rules only add targets, so nothing the other rules select drops out. A changed
    /// `skills/` path or `tests/` Rust file adds the `skill_references_scan` target, when the
    /// checked tree has it, to every set. The bare command and `--card` (not `--lane`) also add
    /// every `--test <name>` and `--test=<name>` named on a `verify:` line (a value wrapped onto the
    /// next indented line is read; a `manual:` line is not) of the SPECs of the range: the SPEC
    /// documents the range changes and the SPECs its non-merge commits name by a `Moai-Spec`
    /// trailer, read from the head commit's tree. A name that is no target of the checked tree
    /// adds nothing, a name of an area crate adds its modules, and a SPEC that cannot be read
    /// adds nothing and fails nothing; the `--list` answer's `spec_targets_unread` counts those
    /// SPECs (`null` for `--lane`).
    /// The answer's `selection` field says `lane` or `full`; with `--integration-ref <ref>` its
    /// `range_note` warns when the base lies behind the merge base with that ref.
    ///
    /// A Rust repository whose checked tree declares the Windows target (`x86_64-pc-windows-msvc`
    /// in `[dist] targets` of `dist-workspace.toml`, or `windows` in `ci.systems` of the profile)
    /// also gets a heavy `windows_clippy` step after `clippy` when the range changes a Rust path
    /// and the host is not Windows: `cargo clippy --locked --offline --all-targets --target
    /// x86_64-pc-windows-msvc -- -D warnings`. C code is not compiled: that step alone gets
    /// `CC_x86_64_pc_windows_msvc` and `AR_x86_64_pc_windows_msvc`, which name two stand-ins under
    /// `<build folder>/windows-stand-ins/` (a value already set for the target stays). A link or a
    /// wrong kind of file there fails the step with nothing written through it. When `rustc` shows
    /// no standard library of the target, the step does not run: the summary says
    /// `windows_clippy=not_run`, its step record has `state` `not_run`, no exit status and the
    /// reason, and `result=` follows the other steps. C compiling, linking and running are not
    /// checked.
    /// That step also gets `RUSTC_WRAPPER` and `CARGO_BUILD_RUSTC_WRAPPER` set and empty, so no
    /// rustc wrapper (environment or cargo config) runs in it and it uses no wrapper cache.
    ///
    /// A range that changes a path under `docs-site/` or `install/install.sh` or
    /// `install/install.ps1` also gets a heavy `site` step before `test`: it builds the docs site
    /// the way its host does (`npm ci`, `npm run build` in `docs-site/`, the Node major that
    /// `docs-site/package.json` `engines.node` requires, 24 without one). A missing Node or one of
    /// another major fails the step with the reason in its log; it never reads as `not_run`.
    ///
    /// Examples:{n}  moai check affected main..HEAD --list{n}  moai check affected --card main..HEAD
    Affected {
        /// The range, `<base>..<head>`.
        range: String,
        /// Print the selection and the steps; run and write nothing.
        #[arg(long)]
        list: bool,
        /// The repository (default: the current folder).
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        /// The heavy slot folder (default: the machine's).
        #[arg(long)]
        slot_dir: Option<PathBuf>,
        /// The most heavy builds at once; only a value below the machine's takes effect
        /// (`limits.json` of the slot folder, 3 without one).
        #[arg(long)]
        max: Option<u32>,
        /// The free disk space, in GB, a heavy build needs; without this flag the floor is the
        /// `min_free_gb` of `limits.json` in the slot folder (50 without one), and the flag can
        /// only raise it.
        #[arg(long)]
        min_free_gb: Option<u32>,
        /// Where the step logs go.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Select the precise lane set instead of the full set (the default).
        #[arg(long)]
        lane: bool,
        /// Select what this card's change reaches: the tests the range changes or adds, the
        /// tests that name a changed module, the scans it touches. A source path that no name
        /// narrows (a `mod.rs`, a path no test names) takes the tests of its area in
        /// `tests/areas.toml`, and the library's unit tests narrow to the changed modules. When
        /// more than 10 targets reach a module, every one of them is selected and the tests of
        /// the path's area beside them; the same holds for the targets that name a changed file's
        /// folder module, except `card`, `forge` and `ledger`, which add none past 10. A wide
        /// path (dependencies, build or common settings,
        /// permission guards, ledger storage, the audit floor) gives the full set. The card set
        /// also takes the targets that `verify:` lines of the range's SPECs name and the
        /// `skill_references_scan` target of a changed `skills/` path or `tests/` Rust file.
        #[arg(long, conflicts_with = "lane")]
        card: bool,
        /// The integration branch: a range whose base lies behind its merge base with the head
        /// gets a `range_note` in the answer.
        #[arg(long)]
        integration_ref: Option<String>,
        /// Run the full selection and read no earlier run: without this flag a run on a head
        /// whose earlier run failed re-runs only the tests that failed there (`rerun_of=` in the
        /// summary), and a head that moved runs the diff's targets and the earlier failures. A
        /// test group the earlier run never started (`test_not_run=` in its summary) is not
        /// narrowed: it runs on the plain selection and the summary says `rerun_unrun=`.
        #[arg(long)]
        full: bool,
        /// Run every step even after one failed; the default stops before the first step that
        /// follows a failed one.
        #[arg(long)]
        keep_going: bool,
    },
    /// Runs commands. Run the cheap checks and the ledger tests of a range, every one of them
    ///
    /// Runs commands: `git diff --check`, `cargo fmt --check`, `rustfmt --check` of each changed
    /// operation file, the table check of the test files the range adds, the end-line check
    /// (every changed text file ends in a newline) and the ledger tests, the few tests that fail
    /// when a hand-kept table was not updated. No step stops the others: the answer lists every
    /// failed step with its exit code, its log and the names of its failing tests, `result` is
    /// `PASS` or `FAIL`, and `FAIL` exits 1. The range is `<base>..<head>` and the checkout must
    /// be at the head with no modified tracked file, otherwise nothing runs. The ledger step
    /// runs under one heavy slot. The step logs go under `<build folder>/check-fast-<head>` (or
    /// `--out`); no `summary.txt` is written, because only `check affected` writes the check result
    /// of a READY note.
    ///
    /// Examples:{n}  moai check fast main..HEAD
    Fast {
        /// The range, `<base>..<head>`.
        range: String,
        /// The repository (default: the current folder).
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        /// The heavy slot folder (default: the machine's).
        #[arg(long)]
        slot_dir: Option<PathBuf>,
        /// The most heavy builds at once; only a value below the machine's takes effect
        /// (`limits.json` of the slot folder, 3 without one).
        #[arg(long)]
        max: Option<u32>,
        /// The free disk space, in GB, a heavy build needs; without this flag the floor is the
        /// `min_free_gb` of `limits.json` in the slot folder (50 without one), and the flag can
        /// only raise it.
        #[arg(long)]
        min_free_gb: Option<u32>,
        /// Where the step logs go.
        #[arg(long)]
        out: Option<PathBuf>,
        /// The integration branch (kept for the same options as `check affected`).
        #[arg(long)]
        integration_ref: Option<String>,
    },
    /// Writes files. Write the table lines and manifest a range needs, print the rest
    ///
    /// Writes files in the checkout: the skill package's source manifest in the order the tool
    /// writes it, without any `sha256` (it holds none), the first word of a new test file in
    /// `tests/areas.toml` (only for a word given with
    /// `--area <word>=<area>`), and a new test target of an `always` scan in
    /// `tools/repo_scans.json` (a name in its `test_targets` list, or a `--test` option on a
    /// check line without a name filter) when the result reads as growth of that table. A
    /// filtered check line is never changed. It writes nothing for a choice a person makes (an
    /// allow-list row, an exemption reason, a manifest entry's origin, an area for a first word
    /// that no `--area` names, a scan whose check lines all filter): the line to add is printed
    /// as it is, in `print`. A
    /// file that is a link, or lies under a linked folder, is not written and is named. After
    /// writing it asks the same checks again: `result` is `PASS` only when nothing is left to
    /// print, `nothing_to_do` is `true` when it wrote nothing and nothing is left, and `FAIL`
    /// exits 1. The range is `<base>..<head>` and the checkout must be at the head with no
    /// modified tracked file; commit what it wrote and run it again on the new head.
    ///
    /// Examples:{n}  moai check fix main..HEAD
    Fix {
        /// The range, `<base>..<head>`.
        range: String,
        /// The repository (default: the current folder).
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        /// The area of the first word of a new test file, as `<word>=<area>`; repeat for more.
        #[arg(long, value_parser = parse_area)]
        area: Vec<(String, String)>,
    },
    /// Reads the ledger. Print the tests that passed only on a retry, with their counts
    ///
    /// Reads `check-flaky.jsonl` in the `local` folder of the project's state folder, and adds
    /// the counts of one an earlier build left in the earlier state folder: the test step of
    /// `check affected` retries a failing test twice (`--retries 2 --flaky-result pass`), lists
    /// one that passed on a retry as FLAKY in the summary line, in `flaky.txt` of the check folder
    /// and in the new ledger (one line per run). The answer lists each name with its count; a name
    /// seen twice has `status` `fix`: fix that test. An unreadable ledger answers an error and no
    /// counts.
    ///
    /// Examples:{n}  moai check flaky
    Flaky {
        /// The repository (default: the current folder).
        #[arg(long, default_value = ".")]
        dir: PathBuf,
    },
}

pub const OPERATION: &str = "check.affected";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    match args.action {
        Action::Affected {
            range,
            list,
            dir,
            slot_dir,
            max,
            min_free_gb,
            out,
            lane,
            card,
            integration_ref,
            full,
            keep_going,
        } => {
            let pick = if card {
                moai_cli::check_affected::Pick::Card
            } else if lane {
                moai_cli::check_affected::Pick::Lane
            } else {
                moai_cli::check_affected::Pick::Full
            };
            if list {
                return moai_cli::check_affected::list(
                    &dir,
                    &range,
                    pick,
                    integration_ref.as_deref(),
                );
            }
            let opts = moai_cli::check_affected::RunOptions {
                slot_dir,
                max,
                min_free_gb,
                out,
                pick,
                integration_ref,
                full,
            };
            let mut answer = moai_cli::check_affected::run_with(&dir, &range, &opts, keep_going)?;
            // SPEC-20261124-ready-receipt-gate: the summary line is the receipt `card note` reads.
            let written = match (answer["out"].as_str(), answer["summary"].as_str()) {
                (Some(out), Some(summary)) => {
                    let out = std::path::PathBuf::from(out);
                    moai_cli::card::ready_receipt::write_summary(&out, summary)?;
                    Some((out, summary.to_string()))
                }
                _ => None,
            };
            // SPEC-20261206-batch-runner-row: the runner's own ledger row, which a batch asks for
            // before it reuses the file. A row that cannot be written changes no result.
            if let Some((out, summary)) = written {
                let row = match moai_cli::ledger::command::resolve_home(None) {
                    Ok(home) => {
                        moai_cli::card::land::runner_row::record(&dir, &home, &out, &summary)
                    }
                    Err(why) => serde_json::json!({"written": false, "why": why}),
                };
                answer["runner_row"] = row;
            }
            Ok(answer)
        }
        Action::Fast {
            range,
            dir,
            slot_dir,
            max,
            min_free_gb,
            out,
            integration_ref,
        } => {
            let opts = moai_cli::check_fast::Options {
                slot_dir,
                max,
                min_free_gb,
                out,
                integration_ref,
                cargo: None,
            };
            moai_cli::check_fast::run(&dir, &range, &opts)
        }
        Action::Fix { range, dir, area } => {
            let opts = moai_cli::check_fix::Options {
                areas: area,
                integration_ref: None,
            };
            moai_cli::check_fix::run(&dir, &range, &opts)
        }
        Action::Flaky { dir } => moai_cli::check_flaky::report(&dir),
    }
}

/// `<word>=<area>`, split on the first `=`; a value without one, or with an empty side, is a usage
/// error.
fn parse_area(value: &str) -> Result<(String, String), String> {
    match value.split_once('=') {
        Some((word, area)) if !word.is_empty() && !area.is_empty() => {
            Ok((word.to_string(), area.to_string()))
        }
        _ => Err(format!("`{value}` is not `<word>=<area>`")),
    }
}
