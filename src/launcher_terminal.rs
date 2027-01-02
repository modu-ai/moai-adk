//! What the launcher (`moai cc|glm`) prints around a session (#3004 P9).
//!
//! After the host exits the launcher used to print one JSON line (`executed:true`), which a
//! person at a terminal should never see. The JSON envelope stays for a pipe, a file and
//! `--json`; on a terminal the launcher prints plain text instead, the way `moai update` does
//! (#2894): nothing after a normal exit, a line or two on stderr after a failed one, and a short
//! readable summary for `--dry-run`. Notes that carry a warning are printed once, before the
//! host starts. Nothing here ever prints a key or token value: the envelope itself holds
//! variable names only.
use crate::session::NOTE_ADVISOR_OMITTED_GLM;
use serde_json::Value;

/// Whether the launcher prints the JSON envelope: always with `--json`, and whenever stdout is
/// not a terminal, so every pipe and file reader sees the answer it saw before.
pub fn wants_envelope(json_flag: bool, stdout_is_tty: bool) -> bool {
    json_flag || !stdout_is_tty
}

/// The terminal rule for this process: plain text, no envelope.
pub fn wants_human(json_flag: bool) -> bool {
    use std::io::IsTerminal;
    !wants_envelope(json_flag, std::io::stdout().is_terminal())
}

/// Lines printed on stderr before the host starts: the warnings among the composed notes.
/// Informational notes stay out.
pub fn startup_lines(composed: &Value) -> Vec<String> {
    // Decided in #3004 P9: the notes that say an option was dropped are limits the user must
    // see; the other notes (role defaults, model mapping, permission mode, key source) only
    // describe what the launcher chose and stay in the envelope.
    const WARNINGS: [&str; 1] = [NOTE_ADVISOR_OMITTED_GLM];
    let notes = composed["notes"].as_array().into_iter().flatten();
    notes
        .filter_map(Value::as_str)
        .filter(|n| WARNINGS.contains(n))
        .map(|n| format!("moai: {n}"))
        .collect()
}

/// The launcher word for a host, for the line that tells the user what to run next.
fn host_word(host: &str) -> &str {
    match host {
        "claude" => "cc",
        other => other,
    }
}

/// The text printed on stderr after the host ended, or `None` after a normal exit.
pub fn after_text(v: &Value) -> Option<String> {
    let host = v["host"].as_str().unwrap_or("the host");
    let what = match v["exit_code"].as_i64() {
        Some(0) => return None,
        Some(code) => format!("moai: {host} exited with code {code}."),
        None => format!("moai: {host} was stopped by a signal (no exit code)."),
    };
    Some(format!(
        "{what}\nRun `moai {} --dry-run` to see the command it was started with.",
        host_word(v["host"].as_str().unwrap_or("cc"))
    ))
}

const WIDTH: usize = 80;

/// One shell word: left as it is when it needs no quoting, else in single quotes.
fn shell_word(w: &str) -> String {
    let plain = !w.is_empty()
        && w.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./=:,@%+".contains(c));
    if plain {
        w.to_string()
    } else {
        format!("'{}'", w.replace('\'', "'\\''"))
    }
}

/// Greedy word wrap to `WIDTH` columns. `first` starts the first line and `rest` every later
/// one; `eol` ends every line but the last (a ` \` keeps a command line readable by the shell).
fn wrap(words: &[String], first: &str, rest: &str, eol: &str) -> String {
    let mut out = String::new();
    let mut line = first.to_string();
    let mut fresh = true;
    for w in words {
        let width = |s: &str| s.chars().count();
        let need = width(&line) + width(w) + width(eol) + usize::from(!fresh);
        if !fresh && need > WIDTH {
            out.push_str(&line);
            out.push_str(eol);
            out.push('\n');
            line = rest.to_string();
            fresh = true;
        }
        if !fresh {
            line.push(' ');
        }
        line.push_str(w);
        fresh = false;
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// The readable summary of a launch that was not executed (`--dry-run`), for stdout: the host,
/// the role and name, the command line, the environment variable names (never values), and the
/// notes.
pub fn preview_text(v: &Value) -> String {
    let text = |key: &str| v[key].as_str().unwrap_or("(none)").to_string();
    let words = |key: &str| -> Vec<String> {
        v[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    };
    let mut out = String::from("Dry run: nothing was started.\n");
    for (label, value) in [
        ("host", text("host")),
        ("role", text("role")),
        ("name", text("name")),
    ] {
        out.push_str(&format!("  {label:<8} {value}\n"));
    }
    // The inline `--settings` object of a GLM lane is one long JSON word: the summary leaves it
    // out of the command line and names it on a line of its own.
    let mut command: Vec<String> = Vec::new();
    // `Some(true)` when the object names the helper.
    let mut settings = None;
    let all = words("argv");
    let mut rest = all.iter();
    while let Some(word) = rest.next() {
        if word == "--settings" {
            settings = Some(rest.next().is_some_and(|v| v.contains("apiKeyHelper")));
        } else {
            command.push(shell_word(word));
        }
    }
    out.push_str(&wrap(&command, "  command  ", "             ", " \\"));
    if let Some(helper) = settings {
        out.push_str(if helper {
            "  settings one inline object: GLM pair list + key-helper command (not shown)\n"
        } else {
            "  settings one inline object: GLM pair list only (not shown)\n"
        });
    }
    let names = words("env_keys");
    if !names.is_empty() {
        let last = names.len() - 1;
        let listed: Vec<String> = names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                if i == last {
                    n.clone()
                } else {
                    format!("{n},")
                }
            })
            .collect();
        out.push_str("  env      (names only, no values)\n");
        out.push_str(&wrap(&listed, "           ", "           ", ""));
    }
    if let Some(source) = v["key_source"].as_str() {
        out.push_str(&format!("  key      read from {source} (never shown)\n"));
    } else if let Some(list) = v["candidates"].as_array() {
        // A bundle dry run names no one key: each name with its live count is one word of
        // the wrap, so a line never splits a name from its count.
        let mut parts = vec!["one of".to_string()];
        parts.extend(list.iter().filter_map(|c| {
            Some(format!(
                "{} ({} live),",
                c["name"].as_str()?,
                c["live"].as_u64()?
            ))
        }));
        parts.push("picked at launch (never shown)".to_string());
        out.push_str(&wrap(&parts, "  key      ", "           ", ""));
    }
    let notes = words("notes");
    if !notes.is_empty() {
        out.push_str("Notes:\n");
    }
    for note in &notes {
        let parts: Vec<String> = note.split_whitespace().map(str::to_string).collect();
        out.push_str(&wrap(&parts, "  - ", "    ", ""));
    }
    out
}

/// Prints the result of a launch: the envelope, or the plain text for a terminal.
pub fn report(v: &Value, human: bool) {
    if !human {
        println!("{v}");
        return;
    }
    if v["executed"] == Value::Bool(true) {
        if let Some(text) = after_text(v) {
            eprintln!("{text}");
        }
    } else {
        print!("{}", preview_text(v));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::NOTE_ADVISOR_OMITTED_GLM;
    use serde_json::json;

    /// The envelope of a session that ran, as `launch` returns it.
    fn ran(host: &str, exit_code: Value) -> Value {
        json!({"host": host, "role": Value::Null, "name": "lane-21",
            "argv": ["claude", "--name", "lane-21", "--model", "opus"],
            "env_keys": [], "notes": [],
            "host_loaded": false, "executed": true, "exit_code": exit_code})
    }

    // #3004 P9: the decision, in all four directions. Linux CI runs this one; the pseudo
    // terminal tests are macOS only.
    #[test]
    fn the_envelope_goes_to_a_pipe_or_json_and_never_to_a_bare_terminal() {
        assert!(wants_envelope(false, false), "a pipe or a file");
        assert!(wants_envelope(true, false), "--json on a pipe");
        assert!(wants_envelope(true, true), "--json on a terminal");
        assert!(!wants_envelope(false, true), "a terminal without --json");
    }

    #[test]
    fn a_normal_exit_prints_nothing() {
        assert_eq!(after_text(&ran("claude", json!(0))), None);
    }

    #[test]
    fn a_failed_exit_says_what_failed_and_what_to_run_next() {
        for (host, word) in [("claude", "cc"), ("glm", "glm")] {
            let text = after_text(&ran(host, json!(3))).expect("a failure prints");
            assert!(
                text.contains(&format!("{host} exited with code 3")),
                "{text}"
            );
            assert!(text.contains(&format!("`moai {word} --dry-run`")), "{text}");
            assert!(text.lines().count() <= 2, "{text}");
            assert!(!text.contains('{'), "{text}");
        }
    }

    #[test]
    fn a_host_stopped_by_a_signal_has_no_code_but_still_prints() {
        let text = after_text(&ran("claude", Value::Null)).unwrap();
        assert!(text.contains("claude was stopped by a signal"), "{text}");
        assert!(text.contains("moai cc --dry-run"), "{text}");
    }

    fn dry_run() -> Value {
        json!({"host": "glm", "role": Value::Null, "name": "lane-1",
            "argv": ["claude", "--name", "lane-1", "--model", "opus", "do it; rm 'x'"],
            "env_keys": ["ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN"],
            "notes": ["first note", "second note"],
            "host_loaded": false, "executed": false, "key_source": "vault:shared:glm"})
    }

    #[test]
    fn the_preview_names_the_settings_object_and_leaves_its_json_out() {
        let mut v = dry_run();
        v["argv"] = json!([
            "claude",
            "--settings",
            "{\"env\":{\"A\":\"b\"},\"apiKeyHelper\":\"/x/moai key-helper glm\"}",
            "--name",
            "lane-1"
        ]);
        let text = preview_text(&v);
        assert!(!text.contains('{') && !text.contains('"'), "{text}");
        assert!(text.contains("claude --name lane-1"), "{text}");
        assert!(text.contains("settings one inline object"), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 80), "{text}");
    }

    /// A bundle's preview lists its keys and names no one key as the one read.
    #[test]
    fn the_preview_of_a_bundle_lists_the_keys_and_picks_none() {
        let mut v = dry_run();
        v.as_object_mut().unwrap().remove("key_source");
        v["candidates"] = json!([{"name": "work", "live": 2}, {"name": "spare", "live": 0}]);
        let text = preview_text(&v);
        assert!(
            text.contains("one of work (2 live), spare (0 live)"),
            "{text}"
        );
        assert!(!text.contains("read from"), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 80), "{text}");
    }

    #[test]
    fn on_cmd_the_preview_names_no_helper_it_left_out() {
        let mut v = dry_run();
        v["argv"] = json!(["claude", "--settings", "{\"env\":{\"A\":\"b\"}}"]);
        let text = preview_text(&v);
        assert!(text.contains("settings one inline object"), "{text}");
        assert!(!text.contains("key-helper"), "{text}");
    }

    #[test]
    fn the_preview_is_readable_text_with_names_only() {
        let text = preview_text(&dry_run());
        assert!(!text.contains('{') && !text.contains('"'), "{text}");
        for want in [
            "nothing was started",
            "glm",
            "lane-1",
            "claude --name lane-1 --model opus 'do it; rm '\\''x'\\'''",
            "ANTHROPIC_BASE_URL, ANTHROPIC_AUTH_TOKEN",
            "vault:shared:glm",
            "first note",
            "second note",
        ] {
            assert!(text.contains(want), "{want}\n{text}");
        }
        assert!(text.lines().all(|l| l.chars().count() <= 80), "{text}");
    }

    #[test]
    fn a_long_command_wraps_with_a_continuation_the_shell_still_reads() {
        let mut v = dry_run();
        v["argv"] = json!([
            "claude",
            "--name",
            "agent-1",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--permission-mode",
            "auto",
            "--advisor",
            "fable",
            "a-prompt-word"
        ]);
        let text = preview_text(&v);
        assert!(text.lines().any(|l| l.ends_with(" \\")), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 80), "{text}");
    }

    #[test]
    fn only_warnings_are_printed_before_the_host_starts() {
        let composed = json!({"notes": [
            "no role: a plain host session; no role or session name is added (#2053)",
            "model aliases map to z.ai models for this session: opus to glm-5.4[1m]",
            NOTE_ADVISOR_OMITTED_GLM,
            "ANTHROPIC_AUTH_TOKEN comes from the moai key vault; it is passed to the host process only",
        ]});
        assert_eq!(
            startup_lines(&composed),
            [format!("moai: {NOTE_ADVISOR_OMITTED_GLM}")]
        );
        assert!(startup_lines(&json!({"notes": []})).is_empty());
    }
}
