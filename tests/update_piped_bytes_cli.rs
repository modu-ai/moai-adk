//! The bytes `moai update` and `moai config models` write to streams that are not a person's
//! screen (SPEC-20261225-update-screen-language REQ-3, AC-3). The files under
//! `tests/fixtures/update_piped/` were recorded from the code before the screen-language change,
//! and every later revision must write the same bytes under every language setting. Set
//! `MOAI_PIPED_BASELINE_WRITE=1` to record them; without it the test only compares.
//!
//! Every case runs a copy of the built binary against a synthetic package in a temporary HOME,
//! with the cwd inside it. The real HOME and the repository's `skills/` are never read.

#![cfg(unix)]

mod common;
use common::pty::{output_within, Terminal};
use common::CleanEnv;

use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

/// Set to `1` to write the fixtures instead of comparing with them.
const WRITE_ENV: &str = "MOAI_PIPED_BASELINE_WRITE";

/// The language settings that must all give the recorded bytes; the first one records them.
const LANGS: [&str; 5] = ["en", "ko", "ja", "zh", "fr"];

/// The installed version folder of the synthetic package.
const VERSION_FOLDER: &str = "a";

/// Wide enough that no summary cell is cut: a cut would keep part of the temporary root, whose
/// text differs between machines.
const TERMINAL_COLUMNS: &str = "4000";

/// One stream's name and its bytes.
type Streams = Vec<(&'static str, Vec<u8>)>;

/// One case's name and the text of its fixture: exit code and streams, normalised.
type Recorded = Vec<(&'static str, Vec<u8>)>;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/update_piped")
}

/// One HOME with the synthetic package installed beside a copy of this build.
struct World {
    tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    version: PathBuf,
    exe: PathBuf,
}

/// A fresh HOME: the participation question off, a model saved for every tool and role (so no
/// product default reaches the bytes), and the package installed but not applied.
fn world() -> World {
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let home = root.join("home");
    let state = moai_cli::home_root::path(&home);
    fs::create_dir_all(state.join("config")).unwrap();
    fs::write(
        state.join("config/participation.yaml"),
        b"{\"participation\":{\"enabled\":false,\"shown\":[]}}\n",
    )
    .unwrap();
    let models = json!({"launcher": {"role_access": "prompt", "models": {
        "claude": {
            "leader": {"model": "claude-opus-5-5", "effort": "high"},
            "agent": {"model": "claude-sonnet-5-5", "effort": "low"},
        },
        "glm": {
            "leader": {"model": "zai/glm-5.4[1m]", "effort": "high"},
            "agent": {"model": "zai/glm-5.3-flash", "effort": "low"},
        },
    }}});
    fs::write(
        moai_cli::update_models::settings_path(&home),
        format!("{models}\n"),
    )
    .unwrap();

    let version = state.join("versions").join(VERSION_FOLDER);
    fs::create_dir_all(version.join("bin")).unwrap();
    fs::create_dir_all(version.join("agents")).unwrap();
    let exe = version.join("bin/moai-cli");
    common::copy_executable(Path::new(common::MOAI_BIN), &exe);
    fs::hard_link(&exe, version.join("bin/moai")).unwrap();
    let package = [
        (
            "SKILL.md",
            "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody v1\n",
        ),
        ("workflows/update.md", "# UPDATE\nv1\n"),
        ("references/routes.json", "{\"routes\":1}\n"),
    ];
    for (rel, body) in package {
        let path = version.join("skills/moai").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    World {
        tmp,
        root,
        home,
        version,
        exe,
    }
}

impl World {
    fn env(&self, lang: &str) -> Vec<(&'static str, String)> {
        vec![
            ("PATH", common::git::path_env()),
            ("HOME", self.home.to_str().unwrap().to_string()),
            ("LC_ALL", "C".to_string()),
            ("MOAI_LANG", lang.to_string()),
            // The once-a-day background check must not start a child that reaches the network.
            ("MOAI_AUTO_UPDATE", "0".to_string()),
        ]
    }

    /// `moai <args>` with stdin `/dev/null` and both output streams as pipes.
    fn piped(&self, lang: &str, extra: &[(&str, &str)], args: &[&str]) -> Output {
        let mut cmd = Command::new(&self.exe);
        cmd.args(args).clean_env().current_dir(&self.home);
        for (key, value) in self.env(lang) {
            cmd.env(key, value);
        }
        for (key, value) in extra {
            cmd.env(key, value);
        }
        output_within(&mut cmd, None)
    }

    /// `moai <args>` on a pseudo terminal; a case moves the streams it wants off it.
    fn terminal(&self, lang: &str, args: &[&str]) -> Terminal {
        let mut term = Terminal::new(&self.exe)
            .args(args)
            .cwd(&self.home)
            .env("TERM", "xterm-256color")
            .env("NO_COLOR", "1")
            .env("COLUMNS", TERMINAL_COLUMNS);
        for (key, value) in self.env(lang) {
            term = term.env(key, value);
        }
        term
    }
}

/// Replaces the values that differ between two runs of the same code, and nothing else.
struct Normaliser {
    /// The temporary root, canonical first: on macOS it contains the raw path as its tail.
    roots: [String; 2],
    /// The 64-hex strings seen so far, in order of first appearance.
    digests: Vec<Vec<u8>>,
}

impl Normaliser {
    fn normalise(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut text = bytes.to_vec();
        for root in &self.roots {
            text = replace(&text, root.as_bytes(), b"<ROOT>");
        }
        let text = replace(&text, moai_cli::BUILD_VERSION.as_bytes(), b"<VERSION>");
        let mut out = Vec::with_capacity(text.len());
        let mut at = 0;
        while at < text.len() {
            let rest = &text[at..];
            let before = at.checked_sub(1).map(|i| text[i]);
            if !before.is_some_and(is_lower_hex) && run(rest, is_lower_hex) == 64 {
                let digest = &rest[..64];
                let seen = self.digests.iter().position(|d| d == digest);
                let index = seen.unwrap_or_else(|| {
                    self.digests.push(digest.to_vec());
                    self.digests.len() - 1
                });
                out.extend_from_slice(format!("<H{}>", index + 1).as_bytes());
                at += 64;
                continue;
            }
            if !before.is_some_and(|b| b.is_ascii_digit()) {
                if let Some(len) = stamp_len(rest) {
                    out.extend_from_slice(b"<STAMP>");
                    at += len;
                    continue;
                }
                if let Some(len) = receipt_suffix_len(rest) {
                    out.extend_from_slice(b"<ID>");
                    at += len;
                    continue;
                }
            }
            out.push(rest[0]);
            at += 1;
        }
        out
    }

    /// The fixture text of one case: the exit code, then each stream with its byte count.
    fn record(&mut self, code: Option<i32>, streams: Streams) -> Vec<u8> {
        let code = code.expect("the command ended by a signal");
        let mut out = format!("exit: {code}\n").into_bytes();
        for (label, bytes) in streams {
            let bytes = self.normalise(&bytes);
            out.extend_from_slice(format!("--- {label}: {} bytes\n", bytes.len()).as_bytes());
            out.extend_from_slice(&bytes);
            out.push(b'\n');
        }
        out.extend_from_slice(b"--- end\n");
        out
    }
}

fn replace(text: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    assert!(!needle.is_empty(), "nothing to replace");
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        if text[at..].starts_with(needle) {
            out.extend_from_slice(with);
            at += needle.len();
        } else {
            out.push(text[at]);
            at += 1;
        }
    }
    out
}

fn is_lower_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
}

/// How many bytes at the start of `text` satisfy `wanted`.
fn run(text: &[u8], wanted: fn(u8) -> bool) -> usize {
    text.iter().take_while(|b| wanted(**b)).count()
}

fn digit(byte: u8) -> bool {
    byte.is_ascii_digit()
}

/// Whether `text` starts with `pattern`, where `d` in the pattern stands for any digit.
fn shaped(text: &[u8], pattern: &[u8]) -> bool {
    text.len() >= pattern.len()
        && pattern.iter().zip(text).all(|(p, b)| match p {
            b'd' => b.is_ascii_digit(),
            _ => p == b,
        })
}

/// The length of a UTC timestamp (`YYYY-MM-DDTHH:MM:SS[.f]Z`) or of a backup folder stamp
/// (`YYYYMMDDTHHMMSSZ`) at the start of `text`.
fn stamp_len(text: &[u8]) -> Option<usize> {
    if shaped(text, b"dddd-dd-ddTdd:dd:dd") {
        let mut len = 19;
        if text.get(len) == Some(&b'.') {
            len += 1 + run(&text[len + 1..], digit);
        }
        return (text.get(len) == Some(&b'Z')).then_some(len + 1);
    }
    shaped(text, b"ddddddddTddddddZ").then_some(16)
}

/// The length of a receipt suffix at the start of `text`: a clock reading of 13 digits or more
/// (milliseconds or nanoseconds since 1970), `-`, and a number (`<unix_ms>-<pid>`).
fn receipt_suffix_len(text: &[u8]) -> Option<usize> {
    let clock = run(text, digit);
    if clock < 13 || text.get(clock) != Some(&b'-') {
        return None;
    }
    let tail = run(&text[clock + 1..], digit);
    (tail > 0).then_some(clock + 1 + tail)
}

fn piped_streams(out: &Output) -> Streams {
    vec![
        ("stdout", out.stdout.clone()),
        ("stderr", out.stderr.clone()),
    ]
}

/// The `result` of a successful envelope on stdout.
fn ok_result(out: &Output) -> Value {
    let shown = || {
        format!(
            "stdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };
    let envelope: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("no envelope on stdout ({e})\n{}", shown()));
    assert!(out.status.success(), "{}", shown());
    assert_eq!(envelope["ok"], json!(true), "{}", shown());
    envelope["result"].clone()
}

/// Runs every case in one fresh HOME, in order (each starts from the state the earlier ones
/// left), and returns the normalised fixture texts with that HOME's temporary root. The
/// assertions here only make sure each case reaches the state its name says.
fn record(lang: &str) -> (Recorded, PathBuf) {
    let w = world();
    let mut normaliser = Normaliser {
        roots: [
            w.root.to_str().unwrap().to_string(),
            w.tmp.path().to_str().unwrap().to_string(),
        ],
        digests: Vec::new(),
    };
    let mut cases: Recorded = Vec::new();
    let mut keep = |name: &'static str, code: Option<i32>, streams: Streams| {
        cases.push((name, normaliser.record(code, streams)));
    };

    let preview = w.piped(lang, &[], &["update"]);
    let result = ok_result(&preview);
    assert_eq!(result["applied"], json!(false), "{result}");
    let digest = result["plan_digest"].as_str().unwrap().to_string();
    keep(
        "preview_not_installed",
        preview.status.code(),
        piped_streams(&preview),
    );

    let hinted = w.piped(lang, &[("CLAUDECODE", "1")], &["update"]);
    let said = String::from_utf8_lossy(&hinted.stderr);
    assert!(said.contains("skipped a question"), "no hint: {said}");
    keep(
        "preview_in_claude_code",
        hinted.status.code(),
        piped_streams(&hinted),
    );

    let as_json = w.piped(lang, &[], &["update", "--json"]);
    keep(
        "preview_json",
        as_json.status.code(),
        piped_streams(&as_json),
    );

    let quiet = w.piped(lang, &[("MOAI_OUTPUT", "quiet")], &["update"]);
    keep("preview_quiet", quiet.status.code(), piped_streams(&quiet));

    // Only stdout is a pipe. stderr is a terminal here, which REQ-3 leaves free to change.
    let screen = w
        .terminal(lang, &["update"])
        .stdin_not_a_terminal()
        .stdout_not_a_terminal()
        .run();
    keep(
        "preview_stdout_piped",
        screen.code,
        vec![("stdout", screen.stdout.into_bytes())],
    );

    // `--json` at a terminal keeps the question, so the whole screen is recorded. The answer is
    // no, which leaves the HOME not installed for the apply below.
    let screen = w.terminal(lang, &["update", "--json"]).answer("n\n").run();
    assert!(screen.text.contains("[y/N] "), "{}", screen.text);
    keep(
        "json_at_a_terminal",
        screen.code,
        vec![("terminal", screen.text.into_bytes())],
    );

    let applied = w.piped(lang, &[], &["update", "--confirm", &digest]);
    let result = ok_result(&applied);
    assert_eq!(result["applied"], json!(true), "{result}");
    keep(
        "apply_confirmed",
        applied.status.code(),
        piped_streams(&applied),
    );

    let again = w.piped(lang, &[], &["update"]);
    let result = ok_result(&again);
    assert_eq!(result["nothing_to_apply"], json!(true), "{result}");
    keep(
        "second_run_up_to_date",
        again.status.code(),
        piped_streams(&again),
    );

    let listed = w.piped(lang, &[], &["config", "models"]);
    let result = ok_result(&listed);
    let values = result["values"].as_array().unwrap();
    assert!(
        values.iter().all(|v| v["source"] == "saved_role"),
        "{result}"
    );
    keep(
        "config_models",
        listed.status.code(),
        piped_streams(&listed),
    );

    let asked = w.piped(lang, &[], &["config", "models", "--ask"]);
    assert!(!asked.status.success(), "--ask ran with no terminal");
    keep(
        "config_models_ask_no_terminal",
        asked.status.code(),
        piped_streams(&asked),
    );

    // The person's own text in an installed file, and a package that changes the same file.
    fs::write(
        w.home.join(".claude/skills/moai/workflows/update.md"),
        "# UPDATE\nmine\n",
    )
    .unwrap();
    fs::write(
        w.version.join("skills/moai/workflows/update.md"),
        "# UPDATE\nv2\n",
    )
    .unwrap();
    let conflicted = w.piped(lang, &[], &["update"]);
    let result = ok_result(&conflicted);
    assert!(result.to_string().contains("conflict"), "{result}");
    keep(
        "conflicting_file",
        conflicted.status.code(),
        piped_streams(&conflicted),
    );

    (cases, w.root.clone())
}

#[test]
fn piped_and_json_output_is_the_recorded_bytes() {
    let write = std::env::var_os(WRITE_ENV).is_some_and(|v| v == "1");
    let (first, first_root) = record(LANGS[0]);

    // Two temporary HOMEs must normalise to the same bytes, or the recording means nothing.
    let (second, second_root) = record(LANGS[0]);
    assert_ne!(first_root, second_root);
    for ((name, one), (_, other)) in first.iter().zip(&second) {
        assert!(
            one == other,
            "{name} differs between two temporary HOMEs\n=== first\n{}\n=== second\n{}",
            String::from_utf8_lossy(one),
            String::from_utf8_lossy(other)
        );
    }

    if write {
        fs::create_dir_all(fixtures()).unwrap();
        for (name, bytes) in &first {
            fs::write(fixtures().join(format!("{name}.txt")), bytes).unwrap();
        }
    }

    compare(LANGS[0], &first);
    for lang in &LANGS[1..] {
        compare(lang, &record(lang).0);
    }
}

fn compare(lang: &str, now: &Recorded) {
    for (name, bytes) in now {
        let path = fixtures().join(format!("{name}.txt"));
        let kept = fs::read(&path).unwrap_or_else(|e| {
            panic!(
                "no recorded bytes at {} ({e}); record them from the code before the \
                 screen-language change with {WRITE_ENV}=1",
                path.display()
            )
        });
        assert!(
            *bytes == kept,
            "{name} under MOAI_LANG={lang} is not what {} records\n=== recorded\n{}\n=== now\n{}",
            path.display(),
            String::from_utf8_lossy(&kept),
            String::from_utf8_lossy(bytes)
        );
    }
}
