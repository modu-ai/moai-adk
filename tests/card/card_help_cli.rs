//! C-1113 (criteria 1 and 2): every `moai card` subcommand's `--help` carries an
//! `Examples:` section and every option line of its `Options:` block carries a description.
//! Help text only: the tests run the binary read-only, with a temporary HOME and no ledger.

use crate::common;

use common::CleanEnv;
use std::process::Command;
use tempfile::TempDir;

/// One subcommand's `--help` output, read the way a person on a terminal pipe reads it:
/// temporary HOME, no session in the environment.
fn sub_help(args: &[&str]) -> String {
    let home = TempDir::new().unwrap();
    let out = Command::new(common::MOAI_BIN)
        .args(args)
        .clean_env()
        .env("HOME", home.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "`moai {} --help` failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The words under a `Commands:` heading. A word row sits at the list's own indent (two
/// spaces) and names a word and an about; a wrapped about line sits deeper and is left out.
/// The built-in `help` word is not a card action.
fn listed_commands(help: &str) -> Vec<String> {
    let mut lines = help.lines();
    lines
        .by_ref()
        .find(|l| l.starts_with("Commands:"))
        .unwrap_or_else(|| panic!("no Commands: heading in: {help}"));
    let mut words = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            break;
        }
        let is_word_row = line.starts_with("  ")
            && !line.starts_with("   ")
            && line[2..].chars().next().is_some_and(|c| !c.is_whitespace());
        if !is_word_row {
            continue;
        }
        let word = line[2..].split_whitespace().next().unwrap_or_default();
        if word != "help" {
            words.push(word.to_string());
        }
    }
    assert!(!words.is_empty(), "no commands under Commands:");
    words
}

/// The long flag of an option row (`None` for a short-only row) and the text after the flag
/// and its optional `<VALUE>` placeholder.
fn row_parts(row: &str) -> (Option<String>, String) {
    let mut end = 0usize;
    let mut long = None;
    let mut words = row.split_whitespace().peekable();
    // The flag token(s): `-h, --help` is two words, `--project` one, `-h` one.
    if let Some(w) = words.next() {
        end += w.len();
        if w.starts_with("--") {
            long = Some(w.to_string());
        } else if w.ends_with(',') {
            if let Some(w2) = words.next() {
                end += w2.len() + 1; // the comma's space
                if w2.starts_with("--") {
                    long = Some(w2.to_string());
                }
            }
        }
    }
    // The value placeholder: `<CARD>` or `[PROJECT]`.
    if let Some(w) = words.peek() {
        if w.starts_with('<') || w.starts_with('[') {
            let w = words.next().unwrap();
            end += w.len() + 1;
        }
    }
    (long, row[end.min(row.len())..].trim().to_string())
}

/// One row of an `Options:` block: the long flag it names, the text on the flag's own line
/// after flag and value, and the lines that follow it up to the next row (the next-line
/// layout puts the description there).
fn option_rows(help: &str) -> Vec<(Option<String>, String, Vec<String>)> {
    let mut lines = help.lines().peekable();
    let mut heading_at = None;
    for (i, line) in lines.clone().enumerate() {
        if line.starts_with("Options:") {
            heading_at = Some(i);
            break;
        }
    }
    let heading_at = heading_at.unwrap_or_else(|| panic!("no Options: heading in: {help}"));
    for _ in 0..=heading_at {
        lines.next();
    }
    let block: Vec<&str> = lines.by_ref().collect();
    // A row's flag starts at clap's two column indents: `2` for rows with a short flag, `6`
    // for long-only rows aligned beside them. Description lines (same-line wraps or the
    // next-line layout) sit deeper and are not rows.
    let row_at: Vec<usize> = block
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let indent = l.len() - l.trim_start().len();
            (indent == 2 || indent == 6) && l.trim_start().starts_with('-')
        })
        .map(|(i, _)| i)
        .collect();
    let mut rows = Vec::new();
    for (n, &i) in row_at.iter().enumerate() {
        let row = block[i];
        let stop = row_at.get(n + 1).copied().unwrap_or(block.len());
        let (long, rest) = row_parts(row.trim_start());
        let following: Vec<String> = block[i + 1..stop]
            .iter()
            .map(|l| l.trim().to_string())
            .collect();
        rows.push((long, rest, following));
    }
    rows
}

/// The example lines under an `Examples:` heading; an empty list when the heading is not
/// there (a missing section is the assertion's finding, not a parse failure).
fn example_lines(help: &str) -> Vec<&str> {
    let mut lines = help.lines();
    if lines
        .by_ref()
        .find(|l| l.starts_with("Examples:"))
        .is_none()
    {
        return Vec::new();
    }
    lines
        .take_while(|l| !l.trim().is_empty())
        .filter(|l| l.starts_with("  moai "))
        .collect()
}

/// The long flags an example line names: `--met`, `--project`, but not the bare `--`
/// separator and not a `--flag=value` value part. Only the words before the bare `--`
/// separator are the command's own: what follows runs as another program (`card line-lease`).
fn example_flags(example: &str) -> Vec<String> {
    let command = example.split(" -- ").next().unwrap_or(example);
    command
        .split_whitespace()
        .filter(|w| w.starts_with("--") && w.len() > 2)
        .map(|w| w.split('=').next().unwrap_or(w).to_string())
        .collect()
}

/// The actions `moai card --help` lists, with the subactions of `orchestrate` spelled out
/// (`orchestrate plan`).
fn card_actions() -> Vec<String> {
    let mut actions = listed_commands(&sub_help(&["card", "--help"]));
    if actions.iter().any(|w| w == "orchestrate") {
        for sub in listed_commands(&sub_help(&["card", "orchestrate", "--help"])) {
            actions.push(format!("orchestrate {sub}"));
        }
    }
    actions
}

/// C-1113 criterion 1: every card subcommand `--help` shows an `Examples:` section with at
/// least one real invocation, and every flag an example names is an option that command's own
/// help lists (the example parses as typed, without running it).
#[test]
fn every_card_subcommand_help_shows_examples() {
    let actions = card_actions();
    assert!(!actions.is_empty(), "card lists no actions");

    let mut missing = Vec::new();
    let mut unknown = Vec::new();
    for action in &actions {
        let args: Vec<&str> = std::iter::once("card")
            .chain(action.split_whitespace())
            .chain(std::iter::once("--help"))
            .collect();
        let help = sub_help(&args);
        let examples = example_lines(&help);
        if examples.is_empty() {
            missing.push(action.clone());
            continue;
        }
        let known: Vec<String> = option_rows(&help)
            .into_iter()
            .filter_map(|(long, _, _)| long)
            .collect();
        for example in examples {
            for flag in example_flags(example) {
                if !known.contains(&flag) {
                    unknown.push(format!("{action} {flag}"));
                }
            }
        }
    }
    assert!(missing.is_empty(), "no Examples: section: {missing:?}");
    assert!(
        unknown.is_empty(),
        "flag not an option of its command: {unknown:?}"
    );
}

/// C-1113 criterion 2: every option line of every card subcommand's `Options:` block carries
/// description text, in the same-line and next-line layouts alike. A `[default: …]` or
/// `[possible values: …]` line is not a description.
#[test]
fn every_card_subcommand_option_has_a_description() {
    let actions = card_actions();

    let mut missing = Vec::new();
    for action in &actions {
        let args: Vec<&str> = std::iter::once("card")
            .chain(action.split_whitespace())
            .chain(std::iter::once("--help"))
            .collect();
        let help = sub_help(&args);
        let rows = option_rows(&help);
        assert!(
            !rows.is_empty(),
            "`moai {action}` help has no options block: {help}"
        );
        for (long, rest, following) in rows {
            let described = !rest.is_empty()
                || following
                    .iter()
                    .any(|l| !l.is_empty() && !l.starts_with('['));
            if !described {
                missing.push(format!("{action} {}", long.unwrap_or_default()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "option without a description: {missing:?}"
    );
}
