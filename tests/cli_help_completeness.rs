//! C-1112, SPEC-20261216-cli-help-complete: the completeness guard of the help people read.
//!
//! The guard walks every command word the rendered tree answers — the words `moai help --all`
//! names and, under each of them, the words its `--help` Commands section names — and reads
//! each word's `--help` the way a person does: every rendered option must carry description
//! text, and an `Examples:` section with at least one example must exist (REQ-6). Today's
//! gaps live in the two named baseline lists below, pinned twice over (D-2): the found gaps
//! must equal the baseline exactly, and the baseline may not grow past its cap. A change that
//! fills a gap removes its entry in the same commit (REQ-8); a new gap fails this test naming
//! the word.
//!
//! The clap help action of a parent (`card help`, `help` as a word's last segment) is
//! plumbing: it answers `--help` with a usage error, so the scan skips those words.
//!
//! Every child runs with a temporary HOME and a clean environment (REQ-10): no test touches
//! the real vault or the user repository. `MOAI_HELP_TABLE=1` makes the run print the
//! per-group summary table the card's investigation note quotes.

#![cfg(unix)]
mod common;

use common::pty::{env_with, piped};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use tempfile::TempDir;

/// Words whose `--help` renders no `Examples:` section yet (the gap baseline of REQ-7). A
/// slice that fills a word's examples removes its name here in the same commit; a new gap is
/// added here and under the cap below. The list is the run's own count at the tip of
/// 2026-12-16 (the card's investigation note quotes the same numbers): all of them are
/// nested actions — the top-level commands are already complete (`every_command_has_examples`).
static EXAMPLE_BASELINE: &[&str] = &[
    "audit-slot done",
    "audit-slot prep",
    "build-number next",
    "build-number show",
    "bundle add",
    "bundle body",
    "bundle build",
    "bundle check",
    "bundle list",
    "bundle ready",
    "bundle remove",
    "bundle verify",
    "card accept",
    "card add",
    "card adopt",
    "card assign",
    "card auditor-candidates",
    "card check",
    "card ci-check",
    "card criterion",
    "card criterion-add",
    "card done",
    "card drift",
    "card export",
    "card finish",
    "card fold",
    "card give-back",
    "card guard",
    "card guard-mode",
    "card guard-repoint",
    "card handoff",
    "card hold",
    "card hold-candidates",
    "card inbox",
    "card land",
    "card land-batch",
    "card land-queue",
    "card land-sync",
    "card landed",
    "card line-lease",
    "card list",
    "card next",
    "card note",
    "card offer",
    "card orchestrate",
    "card overlap",
    "card pr",
    "card precheck",
    "card prereq",
    "card query",
    "card ready",
    "card reclaim",
    "card release",
    "card release-finish",
    "card release-landed",
    "card remote-copy",
    "card renew",
    "card reopen",
    "card repair",
    "card rescue",
    "card review",
    "card review-brief",
    "card scope",
    "card show",
    "card spec",
    "card spec-gate",
    "card split",
    "card stats",
    "card status",
    "card submit",
    "card sweep",
    "card take",
    "card timeline",
    "card triage",
    "card unhold",
    "card verdict",
    "card wait",
    "card withdraw",
    "check affected",
    "check fast",
    "check fix",
    "check flaky",
    "config models",
    "eval run",
    "eval score",
    "lane-run goal",
    "lane-run prompt",
    "lane-run set",
    "lane-run show",
    "leader brief",
    "leader-run begin",
    "leader-run end",
    "leader-run status",
    "skill-manifest check",
    "skill-manifest write",
    "spec approve",
    "spec check",
    "spec close",
    "spec list",
    "spec new",
    "spec show",
    "spec take",
    "tdd done",
    "tdd green",
    "tdd red",
    "tdd reopen",
    "tdd status",
    "worktree-slot ensure",
    "worktree-slot plan",
];

/// The most example gaps the baseline may hold: the count the investigation note quotes. The
/// two words the tip grew after this branch was cut (`card release-finish`, `config models`)
/// were added at the red join gate of 2026-12-16, in the same commit as this line.
const EXAMPLE_BASELINE_CAP: usize = 109;

/// (word, option) pairs whose option renders without description text yet. The three live
/// under `lane-run` (the card's investigation note); a slice that describes them removes the
/// pair here in the same commit.
static OPTION_BASELINE: &[(&str, &str)] = &[
    ("lane-run goal", "--card"),
    ("lane-run prompt", "--lane"),
    ("lane-run set", "--lane"),
];

/// The most undescribed options the baseline may hold.
const OPTION_BASELINE_CAP: usize = 3;

/// A private folder and HOME, the way `tests/cli_usage_terminal.rs` builds one.
struct Fx {
    _tmp: TempDir,
    home: PathBuf,
    dir: PathBuf,
}

fn fx() -> Fx {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let dir = tmp.path().join("dir");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    let home = std::fs::canonicalize(home).unwrap();
    Fx {
        _tmp: tmp,
        home,
        dir,
    }
}

impl Fx {
    fn env(&self, extra: &[(&str, &str)]) -> Vec<(String, String)> {
        env_with(
            &[
                ("PATH", "/usr/bin:/bin"),
                ("HOME", self.home.to_str().unwrap()),
                ("LANG", "en_US.UTF-8"),
                ("TERM", "xterm-256color"),
            ],
            extra,
        )
    }
}

/// The word of a line indented by exactly two spaces, if it names a command: deeper indents
/// are wrapped description text (the same reader `tests/cli_success_terminal.rs` uses).
fn two_space_word(line: &str) -> Option<String> {
    let rest = line.strip_prefix("  ")?;
    if rest.starts_with(' ') {
        return None;
    }
    let word = rest.split_whitespace().next()?;
    let first = word.chars().next()?;
    first.is_ascii_lowercase().then(|| word.to_string())
}

/// The action words of a `--help` screen's `Commands:` section, read the same way.
fn action_words(help: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut inside = false;
    for line in help.lines() {
        if line.trim_end() == "Commands:" {
            inside = true;
            continue;
        }
        if inside {
            if !line.starts_with(' ') && !line.trim().is_empty() {
                break;
            }
            if let Some(word) = two_space_word(line) {
                words.push(word);
            }
        }
    }
    words
}

/// Whether a trimmed line opens an option row: it starts with `--long` or `-s,`/`-s ` and
/// sits at the small indent rows use (2 inline, 6 next-line), never at the 10 cells the
/// rendered descriptions indent by.
fn is_flag_row(line: &str) -> bool {
    if !line.trim_start().starts_with('-') {
        return false;
    }
    line.len() - line.trim_start().len() <= 6
}

/// The flag id a row names: the `--long` token when one is rendered, else the short one.
fn flag_id(trimmed: &str) -> String {
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    tokens
        .iter()
        .find(|t| t.starts_with("--"))
        .or_else(|| tokens.first())
        .expect("a flag row holds a token")
        .trim_end_matches(',')
        .to_string()
}

/// The description text a row carries inline (text after two spaces on the flag line itself).
fn inline_tail(trimmed: &str) -> String {
    match trimmed.find("  ") {
        Some(pos) => trimmed[pos..].trim().to_string(),
        None => String::new(),
    }
}

/// What one word's long help renders: its option ids, the ones without description text,
/// and whether an `Examples:` section with a rendered example exists.
struct Scan {
    options: Vec<String>,
    undescribed: Vec<String>,
    has_examples: bool,
}

fn scan_help(text: &str) -> Scan {
    let lines: Vec<&str> = text.lines().collect();
    let has_examples = lines
        .windows(2)
        .any(|w| w[0].trim_end() == "Examples:" && w[1].trim_start().starts_with("moai "));
    let mut options = Vec::new();
    let mut undescribed = Vec::new();
    let mut in_options = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.trim_end() == "Options:" {
            in_options = true;
            i += 1;
            continue;
        }
        if in_options {
            // A new section heading (a non-indented line) ends the options section.
            if !line.starts_with(' ') && !line.trim().is_empty() {
                in_options = false;
                i += 1;
                continue;
            }
            let trimmed = line.trim_start();
            if is_flag_row(line) {
                let id = flag_id(trimmed);
                let mut described = inline_tail(trimmed);
                let mut j = i + 1;
                while j < lines.len() {
                    let next = lines[j];
                    if !next.starts_with(' ') && !next.trim().is_empty() {
                        break;
                    }
                    if is_flag_row(next) {
                        break;
                    }
                    described.push_str(next.trim_start());
                    j += 1;
                }
                i = j;
                options.push(id.clone());
                if described.trim().is_empty() {
                    undescribed.push(id);
                }
                continue;
            }
        }
        i += 1;
    }
    Scan {
        options,
        undescribed,
        has_examples,
    }
}

/// The help group of a word: its top-level word's group in the help table (a nested word
/// rides its parent's group).
fn group_of_word(word: &str) -> &'static str {
    let top = word.split(' ').next().unwrap_or(word);
    for g in moai_cli::help::GROUPS {
        if g.commands.iter().any(|(w, _)| *w == top) {
            return g.heading;
        }
    }
    "(outside the table)"
}

/// SPEC-20261216-cli-help-complete AC-3 (REQ-6, REQ-7, REQ-8): the found gaps equal the
/// baseline lists exactly, and no list holds more than its cap.
#[test]
fn every_visible_word_has_examples_and_described_options() {
    let f = fx();
    let all = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["help", "--all"]);
    assert_eq!(all.code, Some(0), "{} {}", all.stdout, all.stderr);
    let top_level: Vec<String> = all.stdout.lines().filter_map(two_space_word).collect();
    assert!(
        top_level.len() >= 250,
        "help --all enumerated {} command words; the parser may have broken: {top_level:?}",
        top_level.len()
    );
    let mut words = top_level.clone();
    for top in &top_level {
        let help = piped(
            common::MOAI_BIN,
            &f.dir,
            &f.env(&[]),
            &[top.as_str(), "--help"],
        );
        for action in action_words(&help.stdout) {
            words.push(format!("{top} {action}"));
        }
    }
    assert!(
        words.len() >= 350,
        "the tree enumerated {} words; the parser may have broken: {words:?}",
        words.len()
    );

    let mut missing_examples: Vec<String> = Vec::new();
    let mut undescribed: Vec<(String, String)> = Vec::new();
    // group -> [commands, rendered options, undescribed options, words without examples]
    let mut table: BTreeMap<&'static str, [usize; 4]> = BTreeMap::new();
    for word in &words {
        // The clap help action answers `--help` with a usage error, not a help screen.
        if word.split(' ').next_back() == Some("help") {
            continue;
        }
        let args: Vec<&str> = word.split(' ').chain(["--help"]).collect();
        let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &args);
        assert_eq!(
            p.code,
            Some(0),
            "`moai {word} --help` did not answer: {} {}",
            p.stdout,
            p.stderr
        );
        let scan = scan_help(&p.stdout);
        let row = table.entry(group_of_word(word)).or_default();
        row[0] += 1;
        row[1] += scan.options.len();
        row[2] += scan.undescribed.len();
        if !scan.has_examples {
            row[3] += 1;
            missing_examples.push(word.clone());
        }
        for id in scan.undescribed {
            undescribed.push((word.clone(), id));
        }
    }

    if std::env::var_os("MOAI_HELP_TABLE").is_some() {
        println!("group | commands | options | undescribed | no examples");
        for (group, counts) in &table {
            println!(
                "{group} | {} | {} | {} | {}",
                counts[0], counts[1], counts[2], counts[3]
            );
        }
    }

    let baseline: BTreeSet<&str> = EXAMPLE_BASELINE.iter().copied().collect();
    let found: BTreeSet<&str> = missing_examples.iter().map(|w| w.as_str()).collect();
    let added: Vec<&str> = found.difference(&baseline).copied().collect();
    let filled: Vec<&str> = baseline.difference(&found).copied().collect();
    assert!(
        added.is_empty() && filled.is_empty(),
        "the example gaps moved: filled (remove from EXAMPLE_BASELINE in the same commit): {filled:?}; new gaps (add and raise the cap): {added:?}"
    );
    assert!(
        EXAMPLE_BASELINE.len() <= EXAMPLE_BASELINE_CAP,
        "EXAMPLE_BASELINE holds {} entries over its cap of {EXAMPLE_BASELINE_CAP}",
        EXAMPLE_BASELINE.len()
    );

    let option_baseline: BTreeSet<(&str, &str)> = OPTION_BASELINE.iter().copied().collect();
    let option_found: BTreeSet<(&str, &str)> = undescribed
        .iter()
        .map(|(w, id)| (w.as_str(), id.as_str()))
        .collect();
    let options_added: Vec<(&str, &str)> =
        option_found.difference(&option_baseline).copied().collect();
    let options_filled: Vec<(&str, &str)> =
        option_baseline.difference(&option_found).copied().collect();
    assert!(
        options_added.is_empty() && options_filled.is_empty(),
        "the undescribed-option gaps moved: filled (remove from OPTION_BASELINE in the same commit): {options_filled:?}; new gaps (add and raise the cap): {options_added:?}"
    );
    assert!(
        OPTION_BASELINE.len() <= OPTION_BASELINE_CAP,
        "OPTION_BASELINE holds {} entries over its cap of {OPTION_BASELINE_CAP}",
        OPTION_BASELINE.len()
    );
}
