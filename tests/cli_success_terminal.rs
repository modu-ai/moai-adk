//! C-943, RED step of SPEC-20261210-tty-success-text: a successful command speaks to a person on
//! a terminal and keeps the JSON envelope byte-identical for a pipe or `--json`.
//!
//! Three layers, all against the fixtures these tests build themselves:
//!
//! - The pipe goldens (AC-3) pin today's stdout bytes of the AC-1 commands, run piped. They are
//!   green now and must stay byte-identical through the terminal-text change (REQ-3).
//! - The walk (AC-2, REQ-6, REQ-7) enumerates every command word the clap tree answers, from
//!   `help --all` and each group's `--help`, requires a table row for every word (a new
//!   subcommand without a row fails the test naming it), and runs each row's read-only form at a
//!   terminal: no `{"protocol_version"` on stdout. Today this layer is red: the success path
//!   still prints the envelope at a terminal.
//! - The AC-4 cases: `--json` keeps the envelope at a terminal, and `MOAI_OUTPUT` and the
//!   terminal language are honoured once the human text exists.
//!
//! The fixtures follow `tests/cli_usage_terminal.rs` (the `fx()` temp pair) with, for the ledger
//! commands, the project profile, git repository, registered ledger, one SPEC and one card that
//! `common/home.rs` and `branch_gc_cli.rs` build the same way. Every child runs with the clean
//! environment (`CleanEnv`) plus PATH/HOME/LANG/TERM, so nothing of the caller's session leaks
//! into the pinned bytes.

#![cfg(unix)]
mod common;

use common::git;
use common::pty::{env_with, piped, stdout_on_terminal, Terminal};
use moai_cli::ledger;
use serde_json::{json, Value};
use std::path::PathBuf;
use tempfile::TempDir;

/// The envelope's first bytes: what a terminal must not carry (AC-1) and what `--json` must.
const ENVELOPE_HEAD: &str = "{\"protocol_version\"";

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

/// The fixture the ledger commands need: the project profile (`common/home.rs`'s shape), a git
/// repository (`session-register` refuses `--names` without one, identity_status no_git), the
/// registered ledger (`moai_cli::ledger::register`, the way `branch_gc_cli.rs` does), one SPEC
/// and one card. Everything after this runs inside the fixture.
fn ledger_fx() -> Fx {
    let f = fx();
    let state = f.dir.join(moai_cli::PROJECT_STATE_DIR);
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(
        state.join("project.yaml"),
        "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
    )
    .unwrap();
    git::git_ok(&f.dir, &["init", "-q", "-b", "main"]);
    std::fs::write(f.dir.join("a.txt"), "a\n").unwrap();
    git::git_ok(&f.dir, &["add", "a.txt"]);
    git::git_ok(
        &f.dir,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-q",
            "-m",
            "init",
        ],
    );
    ledger::register(&f.home, "demo").unwrap();
    let spec = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &[
            "spec",
            "new",
            "walk",
            "--title",
            "Walk fixture",
            "--minimal",
            "--date",
            "2026-12-10",
        ],
    );
    assert_eq!(spec.code, Some(0), "{} {}", spec.stdout, spec.stderr);
    let card = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["card", "add", "--title", "t", "--ac", "fixture"],
    );
    assert_eq!(card.code, Some(0), "{} {}", card.stdout, card.stderr);
    f
}

/// Blanks the fixture's own clock stamps (`created_at`, `updated_at`, `now` are epoch seconds
/// the fixture setup mints fresh in every run) so the rest of the envelope compares exactly.
fn normalize_clock_stamps(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, item) in map {
                if matches!(key.as_str(), "created_at" | "updated_at" | "now") && item.is_number() {
                    *item = json!(0);
                }
                normalize_clock_stamps(item);
            }
        }
        Value::Array(items) => {
            for item in items {
                normalize_clock_stamps(item);
            }
        }
        _ => {}
    }
}

/// The `target` folder this build sits in: the prefix of the absolute path a refusal names.
fn target_dir() -> String {
    PathBuf::from(common::MOAI_BIN)
        .ancestors()
        .nth(2)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string()
}

const DOCTOR_GOLDEN: &str = r#"{"protocol_version":1,"operation":"doctor","ok":true,"result":{"writes":false,"checks":[{"id":"config_folder","state":"ok","summary":"the Claude config folder resolves","evidence":{"variable":"CLAUDE_CONFIG_DIR","default":".claude"},"next":""},{"id":"config_dir_link","state":"not_applicable","summary":"CLAUDE_CONFIG_DIR is unset or is the ~/.claude folder","evidence":{"relocated":false},"next":""},{"id":"claude_version","state":"unknown","summary":"claude was not found on PATH, so no minimum version was judged","evidence":{"reason":"not_found","rows":[]},"next":"install Claude Code or put it on PATH"},{"id":"login","state":"unknown","summary":"no login source is visible from names and files (on macOS the login may be in the Keychain)","evidence":{"variables":{"ANTHROPIC_API_KEY":"unset","ANTHROPIC_AUTH_TOKEN":"unset","CLAUDE_CODE_OAUTH_TOKEN":"unset","ANTHROPIC_PROFILE":"unset","CLAUDE_CODE_USE_BEDROCK":"unset","CLAUDE_CODE_USE_VERTEX":"unset","CLAUDE_CODE_USE_FOUNDRY":"unset"},"credentials_file":"absent","would_pick":"none_visible","expiry":"unknown"},"next":"run `claude auth status --text` yourself, or `moai doctor --auth-status`, to see the login and its expiry"},{"id":"api_key","state":"ok","summary":"no API key variable or apiKeyHelper entry is present","evidence":{"present":[],"unreadable_settings":[]},"next":""},{"id":"managed_locks","state":"ok","summary":"no managed lock is in effect in the files that were read","evidence":{"keys":{"allowManagedHooksOnly":{"state":"unset","source":null,"surfaces":[],"ignored_in":[],"unreadable":[],"discarded":[]},"strictPluginOnlyCustomization":{"state":"unset","source":null,"surfaces":[],"ignored_in":[],"unreadable":[],"discarded":[]},"allowManagedModsOnly":{"state":"unset","source":null,"surfaces":[],"ignored_in":[],"unreadable":[],"discarded":[]},"disableAllHooks":{"state":"unset","source":null,"surfaces":[],"ignored_in":[],"unreadable":[],"discarded":[]}},"not_read":["policyHelper (never run)","server-managed settings","--settings of a session"]},"next":"a managed lock is set by the organization: ask whoever deploys managed-settings.json before changing it"},{"id":"cross_session_inbound","state":"warn","summary":"crossSessionInbound is unset: a lane started with -l or -a runs with bypassed permissions and holds messages then","evidence":{"value":"unset","source":null,"unreadable":[],"not_read":["policyHelper (never run)","server-managed settings","--settings of a session"]},"next":"set crossSessionInbound to \"accept\" in the user settings (or the managed file) for lanes that must receive messages"},{"id":"host_capabilities","state":"ok","summary":"the host reads as cli; 0 of 8 features are unverified for it in the docs that were read","evidence":{"host":"cli","cells":{"remote_control":{"value":"yes","docs":"remote-control.md","line":"the SPEC evidence table kept this row; the page section was not kept","read_at":"2026-11-27"},"cross_session_same_machine":{"value":"yes","docs":"cross-session-messaging.md","line":"Availability","read_at":"2026-11-27"},"cross_session_other_machine":{"value":"yes","docs":"cross-session-messaging.md","line":"needs Remote Control (Availability)","read_at":"2026-11-27"},"mods":{"value":"yes","docs":"plugins/mods/overview.md","line":"the SPEC evidence table kept this row; the page section was not kept","read_at":"2026-11-27"},"plugins":{"value":"yes","docs":"plugins/mods/overview.md","line":"the SPEC evidence table kept this row; the page section was not kept","read_at":"2026-11-27"},"output_styles":{"value":"yes","docs":"output-styles.md","line":"the SPEC evidence table kept this row; the page section was not kept","read_at":"2026-11-27"},"rate_limit_status_line":{"value":"yes","docs":"statusline.md","line":"Rate limit usage (Pro, Max, Ultra)","read_at":"2026-11-27"},"artifacts":{"value":"yes","docs":"artifacts.md","line":"Availability","read_at":"2026-11-27"}}},"next":"`moai doctor --table` prints the whole table"}],"pointers":[{"command":"claude doctor","covers":"installation and settings diagnostics, without starting a session","docs":"verified"},{"command":"/status","covers":"the session's account, model and settings sources","docs":"verified"},{"command":"/context","covers":"what fills the context window","docs":"unverified"},{"command":"/doctor prompt-audit","covers":"the prompt files in use","docs":"unverified"},{"command":"/skill-doctor","covers":"skill loading problems","docs":"unverified"},{"command":"/usage","covers":"plan usage and limits","docs":"unverified"}]}}"#;

const KEY_LIST_GLM_GOLDEN: &str = r#"{"protocol_version":1,"operation":"key.list","ok":true,"result":{"provider":"glm","keys":[],"unread_records":[],"value_shown":false}}"#;

const KEY_WHICH_GLM_GOLDEN: &str = r#"{"protocol_version":1,"operation":"key.which","ok":true,"result":{"provider":"glm","source":null,"name":null,"blocked":{"code":"key_absent","reason":"ANTHROPIC_AUTH_TOKEN is not set or is empty in this environment and the vault holds no glm key","next":"store it with `moai key-set glm` reading the value from stdin, or set the variable; the launcher never prints or stores the value"},"value_shown":false}}"#;

const CARD_LIST_GOLDEN: &str = r#"{"protocol_version":1,"operation":"card","ok":true,"result":{"action":"list","project_id":"demo","ledger":"ready","count":1,"open":1,"cards":[{"name":"C-1","card_id":1,"title":"t","kind":"task","state":"draft","priority":"p2","rev":2,"updated_at":1796880307,"source":null,"spec":null,"landed":false}],"writes":false}}"#;

const CARD_NEXT_GOLDEN: &str = r#"{"protocol_version":1,"operation":"card","ok":true,"result":{"action":"next","project_id":"demo","ledger":"ready","holder":null,"now":1796880307,"next":null,"next_is":null,"mine":[],"offered":[],"ready":[],"skipped":[],"warnings":[],"landing":{"checked":false,"branch":null,"truncated":false,"note":"git proofs were not checked: the project profile cannot be read; only recorded merged pull request links were used","spec_trailer_hints":[]},"stale":[],"writes":false,"wip":{"per_lane":2,"lanes":0,"limit":0,"count":0,"at_limit":false,"not_counted":[],"registry_error":null,"unreadable":[]},"audit_needed":[],"partial_landing":[]}}"#;

const CARD_STATS_GOLDEN: &str = r#"{"protocol_version":1,"operation":"card","ok":true,"result":{"action":"stats","project_id":"demo","ledger":"ready","writes":false,"now":1796880308,"open":1,"closed":0,"waiting_to_land":{"count":0,"oldest_age_secs":null,"cards":[]},"landed_open_criteria":{"count":0,"cards":[]},"ended_reservations":[],"ended_auditors":[],"decisions":[],"proposals":[],"needs_a_hand":{"count":0,"first":null},"unread":[]}}"#;

const CARD_SHOW_GOLDEN: &str = r#"{"protocol_version":1,"operation":"card","ok":true,"result":{"name":"C-1","card_id":1,"title":"t","body":"","kind":"task","state":"draft","priority":"p2","write_scope":[],"rev":2,"created_by":"user","created_at":1796880307,"updated_at":1796880307,"closed_at":null,"source":null,"source_url":null,"action":"show","project_id":"demo","criteria":[{"seq":1,"text":"fixture","verify":"","status":"open","evidence_ref":null,"withdrawn_reason":null,"updated_at":1796880307}],"notes":[],"links":[],"spec":null,"spec_link":null,"reservation":null,"hold":null,"prerequisites":[],"writes":false,"roles":{"authors":[],"auditor":null,"lander":null,"author_host":null,"auditor_host":null}}}"#;

const SESSION_NAMES_GOLDEN: &str = r#"{"protocol_version":1,"operation":"session.register","ok":true,"result":{"action":"session.names","project":"demo","leader":"leader-demo","agent_prefix":"agent-","earlier":{"leader":"demo-leader","agent_prefix":"demo-agent-"},"writes":false}}"#;

/// `spec show`'s envelope today; `{STATE}` is the state folder's name, taken from the crate's
/// constant at runtime and never spelled in this file.
const SPEC_SHOW_GOLDEN_TEMPLATE: &str = r#"{"protocol_version":1,"operation":"spec","ok":true,"result":{"action":"show","path":"{STATE}/specs/SPEC-20261210-walk/spec.md","spec":{"id":"SPEC-20261210-walk","id_form":"new","title":"Walk fixture","status":"draft","status_as":"draft","status_legacy":false,"revision":1,"created":"2026-12-10","parent":null,"approval":null,"unknown_keys":[],"form":"minimal","sections":["Intent","Docs","Requirements","Acceptance","Scope","Plan"],"requirements":[{"id":"REQ-1","number":1,"line":25,"kind":"gears","refs":[],"trigger":true,"failure_none":false,"text":"When <trigger>, the <subject> shall <behavior>."},{"id":"REQ-2","number":2,"line":26,"kind":"unwanted","refs":["REQ-1"],"trigger":false,"failure_none":false,"text":"IF <the step REQ-1 needs fails>, THEN the <subject> shall <safe behavior>."}],"acceptance":[{"id":"AC-1","number":1,"line":30,"refs":["REQ-1","REQ-2"],"text":"<observable result that shows REQ-1 and REQ-2 hold>","verify":"<command that checks it>","manual":null,"unknown":null}],"scope":{"write":["<path the change writes>"],"read_only":[],"forbidden":[]},"result":[],"digest":"sha256:34838c410cd334701ae49286c6cfed68043c6870d5e46a932c6174405f5343c4","approval_digest":"sha256:5753d936a412e54cae9c3fcc802230dd9aea4c91869bab1f908d89f13cd5747a","approval_covers":null,"findings":[{"code":"placeholder","severity":"warning","line":25,"message":"template text `<…>` still to fill; fill it before approval"},{"code":"placeholder","severity":"warning","line":26,"message":"template text `<…>` still to fill; fill it before approval"},{"code":"placeholder","severity":"warning","line":30,"message":"template text `<…>` still to fill; fill it before approval"},{"code":"placeholder","severity":"warning","line":34,"message":"template text `<…>` still to fill; fill it before approval"},{"code":"placeholder","severity":"warning","line":38,"message":"template text `<…>` still to fill; fill it before approval"}]},"local_cards":{"local":true,"ledger":"ready","count":0,"cards":[]}}}"#;

fn spec_show_golden() -> String {
    SPEC_SHOW_GOLDEN_TEMPLATE.replace("{STATE}", moai_cli::PROJECT_STATE_DIR)
}

/// The one refusal envelope a fixture can pin exactly modulo the build path: a debug build has
/// no skill package beside it, so `update` refuses and names `<target>/skills/moai`.
const UPDATE_JSON_GOLDEN: &str = r#"{"protocol_version":1,"operation":"update.run","ok":false,"error":{"kind":"internal","message":"no skill package installed with this binary (expected <target>/skills/moai); install a whole version with `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`, or use update-plan and update-apply with a package folder instead","retryable":false}}"#;

/// The place `moai doctor` adds to each `not_read` list on this host (`not_read` in
/// `src/moai_doctor/locks.rs`): macOS and Windows each name one more place; Linux names none.
/// The golden is the Linux bytes, so the host's own entry is appended after the last common one.
const DOCTOR_HOST_NOT_READ: &str = if cfg!(target_os = "macos") {
    r#","macOS managed preferences domain com.anthropic.claudecode""#
} else if cfg!(windows) {
    r#","Windows registry HKLM\\SOFTWARE\\Policies\\ClaudeCode""#
} else {
    ""
};

/// SPEC-20261210-tty-success-text AC-3: `doctor`'s pipe bytes are today's bytes.
#[test]
fn pipe_golden_doctor_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["doctor"]);
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    // Two checks (`managed_locks`, `cross_session_inbound`) carry the list; the anchor must be
    // in both, or the host line below would silently stop being added.
    let anchor = r#""--settings of a session"]"#;
    assert_eq!(
        DOCTOR_GOLDEN.matches(anchor).count(),
        2,
        "the not_read anchors"
    );
    let expected = DOCTOR_GOLDEN.replace(
        anchor,
        &format!(r#""--settings of a session"{DOCTOR_HOST_NOT_READ}]"#),
    );
    assert_eq!(p.stdout.trim_end(), expected, "today's bytes");
}

/// AC-3: `key-list glm`'s pipe bytes are today's bytes.
#[test]
fn pipe_golden_key_list_glm_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["key-list", "glm"]);
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    assert_eq!(p.stdout.trim_end(), KEY_LIST_GLM_GOLDEN, "today's bytes");
}

/// AC-3: `key-which glm`'s pipe bytes are today's bytes.
#[test]
fn pipe_golden_key_which_glm_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["key-which", "glm"]);
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    assert_eq!(p.stdout.trim_end(), KEY_WHICH_GLM_GOLDEN, "today's bytes");
}

/// AC-3: `card list`'s pipe bytes are today's bytes, the fixture's clock stamps blanked.
#[test]
fn pipe_golden_card_list_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["card", "list"]);
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    let mut actual: Value = serde_json::from_str(p.stdout.trim()).expect("the envelope");
    let mut expected: Value = serde_json::from_str(CARD_LIST_GOLDEN).expect("the golden");
    normalize_clock_stamps(&mut actual);
    normalize_clock_stamps(&mut expected);
    assert_eq!(actual, expected, "today's bytes");
}

/// AC-3: `card next`'s pipe bytes are today's bytes, the fixture's clock stamps blanked.
#[test]
fn pipe_golden_card_next_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["card", "next"]);
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    let mut actual: Value = serde_json::from_str(p.stdout.trim()).expect("the envelope");
    let mut expected: Value = serde_json::from_str(CARD_NEXT_GOLDEN).expect("the golden");
    normalize_clock_stamps(&mut actual);
    normalize_clock_stamps(&mut expected);
    assert_eq!(actual, expected, "today's bytes");
}

/// AC-3: `card stats`'s pipe bytes are today's bytes, the fixture's clock stamps blanked.
#[test]
fn pipe_golden_card_stats_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["card", "stats"]);
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    let mut actual: Value = serde_json::from_str(p.stdout.trim()).expect("the envelope");
    let mut expected: Value = serde_json::from_str(CARD_STATS_GOLDEN).expect("the golden");
    normalize_clock_stamps(&mut actual);
    normalize_clock_stamps(&mut expected);
    assert_eq!(actual, expected, "today's bytes");
}

/// AC-3: `card show C-1`'s pipe bytes are today's bytes, the fixture's clock stamps blanked.
#[test]
fn pipe_golden_card_show_c1_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["card", "show", "C-1"],
    );
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    let mut actual: Value = serde_json::from_str(p.stdout.trim()).expect("the envelope");
    let mut expected: Value = serde_json::from_str(CARD_SHOW_GOLDEN).expect("the golden");
    normalize_clock_stamps(&mut actual);
    normalize_clock_stamps(&mut expected);
    assert_eq!(actual, expected, "today's bytes");
}

/// AC-3: `session-register --names`'s pipe bytes are today's bytes.
#[test]
fn pipe_golden_session_register_names_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["session-register", "--names"],
    );
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    assert_eq!(p.stdout.trim_end(), SESSION_NAMES_GOLDEN, "today's bytes");
}

/// AC-3: `spec show`'s pipe bytes are today's bytes (the fixture's SPEC comes from `spec new`,
/// so its template content and digests are the binary's own constants).
#[test]
fn pipe_golden_spec_show_is_todays_bytes() {
    let f = ledger_fx();
    let p = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["spec", "show", "SPEC-20261210-walk"],
    );
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    assert_eq!(p.stdout.trim_end(), spec_show_golden(), "today's bytes");
}

/// AC-3: `update --json`'s pipe bytes are today's bytes modulo the build path the refusal names.
/// No exit-code assert: a debug build has no skill package beside it (`<target>/skills/moai`),
/// the same accepted shape `auto_update_cli.rs` runs `update --json` under.
#[test]
fn pipe_golden_update_json_is_todays_bytes() {
    let f = fx();
    let p = piped(common::MOAI_BIN, &f.dir, &f.env(&[]), &["update", "--json"]);
    let normalized = p.stdout.trim_end().replace(
        &format!("{}/skills/moai", target_dir()),
        "<target>/skills/moai",
    );
    assert_eq!(normalized, UPDATE_JSON_GOLDEN, "today's bytes");
}

/// AC-3, shape only: `heavy-slot-status`'s pipe envelope carries this machine's load numbers
/// (cpu_free_pct, load_1m, the slots other lanes hold) and no fixture can pin them byte-exactly,
/// so the pinned assertion here is the envelope's contract shape, not its volatile payload.
#[test]
fn heavy_slot_status_keeps_the_envelope_shape_on_a_pipe() {
    let f = fx();
    let p = piped(
        common::MOAI_BIN,
        &f.dir,
        &f.env(&[]),
        &["heavy-slot-status"],
    );
    assert_eq!(p.code, Some(0), "{} {}", p.stdout, p.stderr);
    let v: Value = serde_json::from_str(p.stdout.trim()).expect("the envelope");
    assert_eq!(v["protocol_version"], json!(1), "{v}");
    assert_eq!(v["operation"], json!("heavy_slot.status"), "{v}");
    assert_eq!(v["ok"], json!(true), "{v}");
    assert!(v["result"]["held"].is_array(), "{v}");
}

/// The walk's one row: the command word ("card list" for an action), its read-only argv tail,
/// what its terminal stdout must hold, and whether the AC-1 rows also pin exit 0.
#[derive(Clone, Copy)]
enum Want {
    /// Human text: no JSON envelope on the terminal's stdout (AC-1; the default).
    Human,
    /// Nothing on stdout at all (the hook-shaped commands that answer on stderr alone).
    Quiet,
    /// The envelope stays because the argv itself asked for JSON (`update --json`).
    Envelope,
}

struct Row {
    word: &'static str,
    tail: &'static [&'static str],
    want: Want,
    exit_zero: bool,
}

/// Every command word the clap tree answers, one row each (REQ-6, REQ-7). A tail is the
/// read-only, stdin-free form of the word: empty where the bare word answers with usage text
/// (clap refuses before anything runs), a real argument where the read-only form needs one.
/// `update` is the one Envelope row today: its `--json` is the escape hatch AC-4 keeps.
static WALK: &[Row] = &[
    Row {
        word: "cc",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "glm",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-detect",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-update-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-update-decline",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-update-keep",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-update-leftovers-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-update-leftovers-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "work-flow-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "language-setup",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "language-set",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "index-build",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check-tree",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check-guard",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "smoke",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "config",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "config models",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "config help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "ledger-status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "docs-inbox",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "docs-status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "docs-collect",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "docs-sync",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "docs-stamp",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tdd",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "ledger-export",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "ledger-register-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "ledger-register-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card-import-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card-import-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card-summary-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card-summary-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "ledger-recover-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "ledger-recover-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "generation-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "generation-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "github-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "github-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-ci-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-ci-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "labels-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "labels-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claude-settings-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claude-settings-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "secret-deny-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "secret-deny-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "hooks-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "hooks-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "hooks-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "git-hooks-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "git-hooks-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "git-hooks-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-hooks-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-hooks-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-hooks-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-settings-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-settings-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-settings-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-mcp-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-mcp-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-mcp-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-merge-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-merge-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-merge-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claude-md-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claude-md-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claude-md-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "update",
        tail: &["--json"],
        want: Want::Envelope,
        exit_zero: false,
    },
    Row {
        word: "go-state-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-state-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-state-revert-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-state-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-residue-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "go-residue-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-state-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-state-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-state-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-retire-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-retire-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-retire-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-archive-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-archive-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-archive-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "host-wake",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "star-ask",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "participation",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-move-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-move-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "update-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "update-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "reports-move-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "reports-move-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "cleanup-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "cleanup-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "cleanup-revert-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "cleanup-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tidy-inventory",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tidy-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tidy-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tidy-restore",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "recovery-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "recovery-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "apply-recover",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "layout-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "layout-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "migrate-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "migrate-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "migrate-recovery-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "migrate-recover",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "skills-legacy",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bin-names-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bin-names-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-home-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-home-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "agents-home-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-routing-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-routing-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-routing-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-style-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-style-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "home-style-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "key-set",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "key-status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "key-remove",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "key-use",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "key-which",
        tail: &["glm"],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "key-list",
        tail: &["glm"],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "key-helper",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "key-import-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "key-import-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "keys-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "models-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claude-doctor",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "doctor",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "install-inspect",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "identity",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-report",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "optimize-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "baseline-inventory",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "improve-signals",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "improve-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "improve-note",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "improve-eval",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "improve-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "improve-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-acquire",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-verify",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-timeout-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-expired",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-claim-stale",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-show",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-release",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-handoff",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "claim-link",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "queue-free",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "queue-query",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "flow-measure",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-tick",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-pulse",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-run",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-round",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-next",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-loop-line",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-stop-hook",
        tail: &[],
        want: Want::Quiet,
        exit_zero: false,
    },
    Row {
        word: "lane-resume-note",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-resume-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-duty-line",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-run",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-screen",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-send",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-limit-resume",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-handoff-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-safe-to-reset",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "close-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card-times",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-env",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "session-register",
        tail: &["--names"],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "session-current",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "usage-limit",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "heavy-slot-acquire",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "heavy-slot-status",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "resource-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "resource-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "goal-show",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "goal-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "goal-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "goal-block",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "gate-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "gate-merge",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "gate-loop",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "gate-schedule-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "gate-schedule-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "gate-ci-superseded",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "gate-candidate-summary",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "wait",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "scope-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "pr-body-render",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "pr-confirm",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-claim",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-verdict-line",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-gate",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "release-audit-summary",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "trailers",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "trailer-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "build-number",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-clone-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-slot",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-prep",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-done",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "labels-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "decision-due",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "decision-file-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "decision-append",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "flow-wip-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "dispatch-record",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "dispatch-ack",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "dispatch-start",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "dispatch-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "message-record",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "message-ack",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "message-reconcile",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "effect-intend",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "effect-confirm",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "effects-reconcile",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "review-package",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "review-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "repo-scans",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "pr-self-audit-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "flake-classify",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "flake-record",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-delta",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-reduce",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "parity-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "plan-admit",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "run-verify",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "eval",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "statusline",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "hook-receipt",
        tail: &[],
        want: Want::Quiet,
        exit_zero: false,
    },
    Row {
        word: "hook-dispatch",
        tail: &[],
        want: Want::Quiet,
        exit_zero: false,
    },
    Row {
        word: "manifest-merge-driver",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "skill-manifest",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "forge-read",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "forge-links-probe",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "forge-report",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "forge-audit-status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "index-query",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "atlas-map",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "atlas-graph",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "atlas-tag-scan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "search",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "context-bundle",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "context-verify",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "decision-record",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "cost-report",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "snapshot-describe",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "package-inspect",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "package-resolve",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-skill-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-skill-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "project-skill-revert",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "archive-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "archive-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "archive-restore",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "archive-search",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-gc-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-gc-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-remove-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-remove-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "branch-gc-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "branch-gc-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-slot",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-new",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "throwaway-repo",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-install-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "hygiene-plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "hygiene-apply",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "session",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-slot prep",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-slot done",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "audit-slot help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "build-number next",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "build-number show",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "build-number help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle ready",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle body",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle build",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle verify",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle add",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle remove",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle list",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "bundle help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card list",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "card show",
        tail: &["C-1"],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "card timeline",
        tail: &["C-1"],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card precheck",
        tail: &["C-1"],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card export",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card add",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card ready",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card scope",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card take",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card withdraw",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card fold",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card sweep",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card hold",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card unhold",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card prereq",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card hold-candidates",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card landed",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card split",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card assign",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card auditor-candidates",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card spec",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card release",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card release-landed",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card rescue",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card handoff",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card reclaim",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card adopt",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card offer",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card accept",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card next",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "card inbox",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card stats",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "card triage",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "card audit-stats",
        tail: &[],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "card exposed",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card query",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card overlap",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card orchestrate",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card wait",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card note",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card criterion",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card criterion-add",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card pr",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card review",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card review-brief",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card submit",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card give-back",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card line-lease",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card reopen",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card done",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card finish",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card land",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card land-batch",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card land-queue",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card rejoin",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card release-finish",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card land-sync",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card verdict",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card drift",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card guard-repoint",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card guard-mode",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card guard",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card remote-copy",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card renew",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card repair",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card ci-check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card spec-gate",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "card help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check affected",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check fast",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check fix",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check flaky",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "check help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "eval run",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "eval score",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "eval help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-run show",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-run set",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-run prompt",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-run goal",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "lane-run help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader brief",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-run begin",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-run end",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-run status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "leader-run help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "skill-manifest check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "skill-manifest write",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "skill-manifest help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec new",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec check",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec list",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec show",
        tail: &["SPEC-20261210-walk"],
        want: Want::Human,
        exit_zero: true,
    },
    Row {
        word: "spec take",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec close",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec approve",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "spec help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tdd red",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tdd green",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tdd reopen",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tdd done",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tdd status",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "tdd help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-slot plan",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-slot ensure",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
    Row {
        word: "worktree-slot help",
        tail: &[],
        want: Want::Human,
        exit_zero: false,
    },
];

/// The word of a line indented by exactly two spaces, if it names a command: deeper indents are
/// wrapped description text, and the `Options:` block sits at six.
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

/// SPEC-20261210-tty-success-text AC-1, AC-2 (REQ-6, REQ-7): every command word the tree
/// answers runs in the test terminal without a JSON envelope on stdout, and a new subcommand
/// with no row fails the test naming it. The AC-1 rows also pin exit 0.
#[test]
fn every_enumerated_command_reads_human_at_a_terminal() {
    let f = ledger_fx();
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

    let table: std::collections::HashSet<&str> = WALK.iter().map(|row| row.word).collect();
    let missing: Vec<&String> = words
        .iter()
        .filter(|w| !table.contains(w.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "commands with no row in the walk table (REQ-7): {missing:?}"
    );

    let mut failures: Vec<String> = Vec::new();
    for row in WALK {
        let mut args: Vec<&str> = row.word.split(' ').collect();
        args.extend_from_slice(row.tail);
        let s = stdout_on_terminal(common::MOAI_BIN, &f.dir, &f.env(&[]), &args);
        let mut problems: Vec<String> = Vec::new();
        if row.exit_zero && s.code != Some(0) {
            problems.push(format!("exit code {:?}, want 0", s.code));
        }
        match row.want {
            Want::Human => {
                if s.stdout.contains(ENVELOPE_HEAD) {
                    problems.push("the JSON envelope reached the terminal stdout".into());
                }
            }
            Want::Quiet => {
                if !s.stdout.is_empty() {
                    problems.push(format!("stdout held {} bytes, want none", s.stdout.len()));
                }
            }
            Want::Envelope => {
                if !s.stdout.contains(ENVELOPE_HEAD) {
                    problems.push("no envelope on the terminal stdout".into());
                }
            }
        }
        if !problems.is_empty() {
            failures.push(format!("moai {} -> {}", row.word, problems.join("; ")));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} walk rows broke their terminal contract:\n{}",
        failures.len(),
        WALK.len(),
        failures.join("\n")
    );
}

/// SPEC-20261210-tty-success-text AC-4 (REQ-1): `--json` keeps the envelope at a terminal. The
/// refusal envelope is what a fixture can produce (no skill package beside a debug build), and
/// the point is the flag contract, so no exit code is pinned here.
#[test]
fn an_explicit_json_flag_keeps_the_envelope_on_a_terminal() {
    let f = fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN)
            .args(["update", "--json"])
            .cwd(&f.dir);
        for (k, v) in f.env(&[]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert!(
        out.text.contains(ENVELOPE_HEAD),
        "no envelope with --json: {}",
        out.text
    );
}

/// AC-4 (REQ-4): under `MOAI_OUTPUT=plain` the terminal text carries no colour escape and no
/// non-ASCII symbol. Today the pipe envelope is what prints, and it already satisfies this; the
/// assertion holds the human text to the same rule once it exists.
#[test]
fn a_plain_terminal_row_prints_ascii_text() {
    let f = ledger_fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN).args(["doctor"]).cwd(&f.dir);
        for (k, v) in f.env(&[("MOAI_OUTPUT", "plain")]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(
        out.text.is_ascii(),
        "non-ASCII output under MOAI_OUTPUT=plain: {}",
        out.text
    );
    assert!(!out.text.contains('\x1b'), "{}", out.text);
    assert!(!out.text.is_empty(), "the screen is empty");
}

/// AC-4 (REQ-4, D-3): under `MOAI_OUTPUT=quiet` a successful command prints nothing on the
/// terminal's stdout; the pipe and `--json` envelopes are quiet's business no more than today's.
#[test]
fn a_quiet_terminal_row_prints_nothing() {
    let f = ledger_fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN).args(["doctor"]).cwd(&f.dir);
        for (k, v) in f.env(&[("MOAI_OUTPUT", "quiet")]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert!(
        out.text.is_empty(),
        "stdout held bytes under MOAI_OUTPUT=quiet: {}",
        out.text
    );
}

/// AC-4 (REQ-5): the terminal text is English under every language setting, the way
/// `ui_lang` fixes it; `tests/cli_usage_terminal.rs` pins the same rule for the error arms.
#[test]
fn a_korean_setting_reads_the_same_english_text() {
    let f = ledger_fx();
    let out = {
        let mut term = Terminal::new(common::MOAI_BIN).args(["doctor"]).cwd(&f.dir);
        for (k, v) in f.env(&[("MOAI_LANG", "ko")]) {
            term = term.env(k, v);
        }
        term.run()
    };
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(
        out.text.is_ascii(),
        "the terminal text is not English under MOAI_LANG=ko: {}",
        out.text
    );
    assert!(!out.text.is_empty(), "the screen is empty");
}
