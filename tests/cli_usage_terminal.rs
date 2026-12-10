//! C-805: the error paths speak to a person on a terminal and keep the envelope for a pipe.
//!
//! A usage error (clap refuses the command line) and an operation refusal (`ok:false`) print no
//! JSON on a terminal's stdout; stderr carries what is wrong, the command's usage line, the way
//! to its `--help`, and, for an unknown option-shaped argument, the near option clap knows
//! (`--share` typed, `--shared` known). A pipe, a file or `--json` keeps the envelope and the
//! exit code exactly as they were, so every skill, agent and test that reads the contract keeps
//! reading it. The key-leak rule (REQ-1 of SPEC-20261201-key-vault-leaks) holds on every path:
//! a word the user typed on a key command line is never repeated, and the suggestion names a
//! known option only.

#![cfg(unix)]
mod common;

use common::pty::{env_with, piped, stdout_on_terminal, Terminal};
use std::path::PathBuf;
use tempfile::TempDir;

/// A fixture whose folder and HOME are private, so no command touches real state.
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
                ("PATH", &common::git::path_env()),
                ("HOME", self.home.to_str().unwrap()),
                ("LANG", "en_US.UTF-8"),
                ("TERM", "xterm-256color"),
            ],
            extra,
        )
    }
}

/// Every `--share` occurrence on the screen is the tail of `--shared`, never the bare typed
/// word: the suggestion names the known option, the typed word is not repeated (REQ-1).
fn screen_names_only_the_known_option(text: &str) {
    assert_eq!(
        text.matches("--share").count(),
        text.matches("--shared").count(),
        "a bare --share is printed: {text}"
    );
}

/// AC-1: at a terminal the usage error of a key command prints no JSON on stdout; stderr
/// carries what is wrong, the usage line, the near option `--shared`, and the way to `--help`,
/// each once.
#[test]
fn a_terminal_usage_error_names_the_near_option_and_prints_no_json() {
    let f = fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN)
            .args(["key-set", "glm", "--share"])
            .cwd(&f.dir);
        for (k, v) in f.env(&[]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert_eq!(out.code, Some(2), "{}", out.text);
    assert!(
        !out.text.contains("{\"protocol_version\""),
        "the envelope reached the terminal: {}",
        out.text
    );
    assert_eq!(
        out.text.matches("unexpected argument").count(),
        1,
        "{}",
        out.text
    );
    assert!(out.text.contains("Usage: moai key-set"), "{}", out.text);
    assert!(out.text.contains("near option: --shared"), "{}", out.text);
    assert!(out.text.contains("moai key-set --help"), "{}", out.text);
    screen_names_only_the_known_option(&out.text);
}

/// The CLI's human text is English under every language setting (#2825 R1), the near option
/// included.
#[test]
fn a_korean_setting_reads_the_same_english_text() {
    let f = fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN)
            .args(["key-set", "glm", "--share"])
            .cwd(&f.dir);
        for (k, v) in f.env(&[("MOAI_LANG", "ko")]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert!(!out.text.contains("{\"protocol_version\""), "{}", out.text);
    assert!(out.text.contains("near option: --shared"), "{}", out.text);
    screen_names_only_the_known_option(&out.text);
}

/// AC-2: a pipe keeps today's bytes — the envelope on stdout, the fixed line on stderr, exit 2.
#[test]
fn a_pipe_keeps_the_envelope_and_the_fixed_line() {
    let f = fx();
    let p = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["key-set", "glm", "--share"],
    );
    assert_eq!(p.code, Some(2), "{} {}", p.stdout, p.stderr);
    let v: serde_json::Value = serde_json::from_str(p.stdout.trim()).expect("the envelope");
    assert_eq!(v["ok"], serde_json::json!(false), "{v}");
    assert_eq!(v["operation"], serde_json::json!("key.set"), "{v}");
    assert_eq!(v["error"]["kind"], serde_json::json!("usage"), "{v}");
    assert_eq!(
        p.stderr, "unexpected argument; see --help\n",
        "today's bytes"
    );
}

/// AC-2: `--json` on a terminal keeps the envelope too.
#[test]
fn an_explicit_json_flag_keeps_the_envelope_on_a_terminal() {
    let f = fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN)
            .args(["key-set", "glm", "--share", "--json"])
            .cwd(&f.dir);
        for (k, v) in f.env(&[]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert_eq!(out.code, Some(2), "{}", out.text);
    assert!(
        out.text.contains("{\"protocol_version\""),
        "no envelope with --json: {}",
        out.text
    );
}

/// AC-3: a word typed on a key command line is repeated nowhere — not on the terminal screen
/// and not on a pipe — also when that word is the one clap refuses (a stray word, a pasted
/// option-shaped key, a value glued to a flag, a word that poses as a usage line).
#[test]
fn a_typed_word_on_a_key_line_is_never_repeated() {
    let f = fx();
    let typed = "hunter2typed";
    let lines: [&[&str]; 6] = [
        &["key-set", "glm", "--share", "hunter2typed"],
        &["key-set", "glm", "hunter2typed"],
        &["key-set", "glm", "--hunter2typed"],
        &["key-status", "glm", "--shared=hunter2typed"],
        &["key-use", "glm", "work", "hunter2typed"],
        &["key-set", "glm", "x\nUsage: hunter2typed"],
    ];
    for line in lines {
        let out = {
            let mut term = Terminal::new(common::MOAI_BIN).args(line).cwd(&f.dir);
            for (k, v) in f.env(&[]) {
                term = term.env(k, v);
            }
            term.run()
        };
        assert_eq!(out.code, Some(2), "{line:?}: {}", out.text);
        assert!(
            !out.text.contains(typed),
            "{line:?}: the typed word reached the screen: {}",
            out.text
        );
        let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), line);
        assert!(
            !p.stdout.contains(typed) && !p.stderr.contains(typed),
            "{line:?}: the typed word reached the pipe: {} {}",
            p.stdout,
            p.stderr
        );
    }
}

/// AC-4: an operation refusal is human text on a terminal (no JSON) and the envelope on a pipe.
#[test]
fn an_operation_refusal_is_human_on_a_terminal_and_envelope_on_a_pipe() {
    let f = fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN)
            .args(["card", "take", "C-1"])
            .cwd(&f.dir);
        for (k, v) in f.env(&[]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert_eq!(out.code, Some(1), "{}", out.text);
    assert!(
        !out.text.contains("{\"protocol_version\""),
        "the refusal envelope reached the terminal: {}",
        out.text
    );
    assert!(!out.text.is_empty(), "the screen is empty");
    let p = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["card", "take", "C-1"],
    );
    assert_eq!(p.code, Some(1), "{} {}", p.stdout, p.stderr);
    let v: serde_json::Value = serde_json::from_str(p.stdout.trim()).expect("the envelope");
    assert_eq!(v["ok"], serde_json::json!(false), "{v}");
}

/// The card's shape of the human text: a usage error of another kind (a required argument left
/// out) shows the command's usage line and the way to `--help` too.
#[test]
fn a_terminal_missing_argument_shows_the_usage_line_and_prints_no_json() {
    let f = fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN)
            .args(["card", "take"])
            .cwd(&f.dir);
        for (k, v) in f.env(&[]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert_eq!(out.code, Some(2), "{}", out.text);
    assert!(!out.text.contains("{\"protocol_version\""), "{}", out.text);
    assert!(out.text.contains("Usage: moai card take"), "{}", out.text);
    assert!(out.text.contains("--help"), "{}", out.text);
}

/// AC-2 companion: a terminal stdout with a piped stderr keeps stderr's bytes as they were.
#[test]
fn a_terminal_stdout_with_a_piped_stderr_keeps_stderr_bytes() {
    let f = fx();
    let s = stdout_on_terminal(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["key-set", "glm", "--share"],
    );
    assert!(!s.stdout.contains("{\"protocol_version\""), "{}", s.stdout);
    assert_eq!(
        s.stderr, "unexpected argument; see --help\n",
        "today's bytes"
    );
    assert_eq!(s.code, Some(2));
}
