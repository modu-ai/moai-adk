//! `moai card` secret-screen follow-ups (card C-132, SPEC-20261120-card-secret-followups): the
//! audit N3·N5·N7 shapes the screen of SPEC-20261119-card-secret-screen still lets through —
//! name forms (blanks around the equals sign, quoted names, camel/joined names), the `--reason`
//! of `card reclaim`, values after the separators beyond `= : ,` — each on the four surfaces
//! (note text, title, body, `--ac`). The one-long-word time bound of these shapes is a count of
//! work in the unit tests of `card::input` (SPEC-20261120-card-screen-work-count), not a clock.
//!
//! Every secret-shaped word is joined from pieces so this file holds none; every command runs
//! against a temporary HOME; the real `~/.moai` is not read or written.

use crate::common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";

/// Joins pieces so this file holds no secret-shaped word.
fn words(parts: &[&str]) -> String {
    parts.concat()
}

fn run(home: &TempHome, args: &[&str]) -> Output {
    home.command(args).output().expect("run moai")
}

/// `moai card <args>` as `session`: the holder comes from the environment's session id.
fn card_as(home: &TempHome, session: &str, args: &[&str]) -> Output {
    let mut all = vec!["card"];
    all.extend_from_slice(args);
    let mut cmd = home.command(&all);
    cmd.env(SESSION_VAR, session);
    cmd.output().expect("run moai")
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

fn result(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["operation"], json!("card"), "{v}");
    v["result"].clone()
}

/// The refusal: exit 1, its `kind` and its message.
fn refusal(out: &Output) -> (String, String) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        v["error"]["message"].as_str().unwrap().to_string(),
    )
}

fn p(project: &Path) -> String {
    project.to_str().unwrap().to_string()
}

/// A HOME with a project `demo` and its registered ledger.
fn registered() -> (TempHome, String) {
    let home = TempHome::new();
    let project = home.project("demo");
    ledger::register(home.path(), "demo").unwrap();
    (home, p(&project))
}

fn count(home: &TempHome, table: &str) -> i64 {
    let l = ledger::open_read_only(home.path(), "demo").unwrap();
    l.conn()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

/// The card `C-1` of these tests, so a note has a card to go on.
fn with_seed_card() -> (TempHome, String) {
    let (home, project) = registered();
    result(&run(
        &home,
        &["card", "add", "--title", "seed", "--project", &project],
    ));
    (home, project)
}

/// `card note C-1 --kind report --by agent-7` with `text` on stdin.
fn note_with(home: &TempHome, project: &str, text: &str) -> Output {
    let args = [
        "card",
        "note",
        "C-1",
        "--kind",
        "report",
        "--by",
        "agent-7",
        "--project",
        project,
    ];
    let mut child = home
        .command(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run moai");
    common::feed_stdin(&mut child, text.as_bytes());
    child.wait_with_output().unwrap()
}

/// Every card the ledger holds, as `--differs-from` options with their reason.
fn differs_from_every_card(home: &TempHome, project: &str) -> Vec<String> {
    let listed = result(&run(home, &["card", "list", "--all", "--project", project]));
    let mut args = Vec::new();
    for card in listed["cards"].as_array().unwrap() {
        args.push("--differs-from".to_string());
        args.push(card["name"].as_str().unwrap().to_string());
    }
    args.push("--differs-because".to_string());
    args.push("another text of the same screen test".to_string());
    args
}

/// The four text surfaces the screen covers: a note, a title, a body and an `--ac` entry.
fn on_every_surface(home: &TempHome, project: &str, text: &str) -> Vec<(&'static str, Output)> {
    vec![
        ("note", note_with(home, project, text)),
        ("title", {
            // One screen test adds its texts one after another; the similar-card screen would
            // name the card before it, so every card the ledger holds is named as different.
            let differs = differs_from_every_card(home, project);
            let mut args = vec!["card", "add", "--title", text, "--project", project];
            args.extend(differs.iter().map(String::as_str));
            run(home, &args)
        }),
        (
            "body",
            run(
                home,
                &[
                    "card",
                    "add",
                    "--title",
                    "t",
                    "--body",
                    text,
                    "--project",
                    project,
                ],
            ),
        ),
        (
            "criterion",
            run(
                home,
                &[
                    "card",
                    "add",
                    "--title",
                    "t",
                    "--ac",
                    text,
                    "--project",
                    project,
                ],
            ),
        ),
    ]
}

/// A held card `C-2` (added with a scope, made ready, taken by `S_A`), so `card reclaim` has a
/// card to name.
fn held_card(home: &TempHome, project: &str) {
    result(&run(
        home,
        &[
            "card",
            "add",
            "--title",
            "held",
            "--ac",
            "one",
            "--scope",
            "src/a/",
            "--project",
            project,
        ],
    ));
    result(&run(home, &["card", "ready", "C-2", "--project", project]));
    result(&card_as(home, S_A, &["take", "C-2", "--project", project]));
}

/// AC-1 (REQ-1..4): the three N3 name forms are refused on every surface, and plain prose that
/// holds the same shapes without an assignment — or a spaced equals sign behind a plain name —
/// still passes.
#[test]
fn name_forms_blanks_quotes_and_camel_are_refused_on_every_surface() {
    let (home, project) = with_seed_card();
    let (tk, ak) = (words(&["to", "ken"]), words(&["api", "-", "key"]));
    let refused = [
        words(&["run --my-", &tk, " = 7"]),
        words(&["run ", &ak, " = 7"]),
        words(&["run \"my-", &ak, "\"=x"]),
        words(&["run myApi", "Key=1"]),
        words(&["run my", "Token", "Count=1"]),
        // Audit B2: the joined `apikey` behind a hump, the `key` hump behind a lower-case `api`
        // (`myApiKey` is covered by both branches, so neither is proved by it), and a quoted
        // name before a spaced equals sign.
        words(&["run myA", "pikey=1"]),
        words(&["run myapi", "Key=1"]),
        words(&["run \"pass", "word\" = x"]),
    ];
    for text in &refused {
        for (surface, out) in on_every_surface(&home, &project, text) {
            let (kind, message) = refusal(&out);
            assert_eq!(kind, "invalid_input", "{surface}: {text}: {message}");
            assert!(
                message.contains("shape of a secret"),
                "{surface}: {text}: {message}"
            );
        }
    }
    assert_eq!(count(&home, "card"), 1, "only the seed card exists");
    assert_eq!(count(&home, "card_note"), 0);
    assert_eq!(count(&home, "card_ac"), 0);

    let plain = [
        words(&["the ", &tk, " count is seven"]),
        words(&["a quoted \"my-", &ak, "\" mention"]),
        "count = total".to_string(),
        words(&["see the ", &tk, "s list"]),
        words(&["run ", &tk, "s=3 wide=1"]),
        "run --config=prod.yaml --api-version=2".to_string(),
    ];
    for text in &plain {
        for (surface, out) in on_every_surface(&home, &project, text) {
            let r = result(&out);
            assert!(
                r["action"] == json!("note") || r["action"] == json!("add"),
                "{surface}: {text}: {r}"
            );
        }
    }
}

/// AC-2 (REQ-5): the reclaim reason meets the same one screen — a secret-named assignment in it
/// is refused before any ledger read, a clean reason still passes that check.
#[test]
fn reclaim_reason_shares_the_one_screen() {
    let (home, project) = with_seed_card();
    held_card(&home, &project);
    let bad = words(&["holder gone; --max-", "to", "ken-age=5 stayed plain"]);
    let (kind, message) = refusal(&card_as(
        &home,
        S_B,
        &[
            "reclaim",
            "C-2",
            "--generation",
            "1",
            "--by",
            "leader",
            "--reason",
            &bad,
            "--project",
            &project,
        ],
    ));
    assert_eq!(kind, "invalid_input", "{message}");
    assert!(message.contains("shape of a secret"), "{message}");

    // A clean reason passes the screen; the command refuses later, for the live lease, without
    // naming a secret shape.
    let (kind, message) = refusal(&card_as(
        &home,
        S_B,
        &[
            "reclaim",
            "C-2",
            "--generation",
            "1",
            "--by",
            "leader",
            "--reason",
            "holder gone; lease ended cleanly",
            "--project",
            &project,
        ],
    ));
    assert_ne!(kind, "invalid_input", "{message}");
    assert!(!message.contains("shape of a secret"), "{message}");
}

/// The five text surfaces: the four of [`on_every_surface`] and `card criterion-add`.
fn on_five_surfaces(home: &TempHome, project: &str, text: &str) -> Vec<(&'static str, Output)> {
    let mut all = on_every_surface(home, project, text);
    all.push((
        "criterion-add",
        run(
            home,
            &[
                "card",
                "criterion-add",
                "C-1",
                "--ac",
                text,
                "--project",
                project,
            ],
        ),
    ));
    all
}

/// SPEC-20261201-card-input-followups REQ-3..REQ-6 (AC-2): a secret-named assignment passes only
/// when its value is one whole stand-in; real shapes and everything around a stand-in are refused.
#[test]
fn only_a_whole_stand_in_value_passes_the_screen() {
    let (home, project) = with_seed_card();
    let (tk, pw) = (words(&["to", "ken"]), words(&["pass", "word"]));
    let (sec, ak) = (words(&["sec", "ret"]), words(&["api", "_", "key"]));
    // Credential samples, each joined from pieces.
    let aws = words(&["AK", "IA", "ABCDEFGHIJKLMNOP"]);
    let github = words(&["gh", "p_", "Ab3dEfGh1jKlMn0pQrStUvWxYz012345"]);
    let openai = words(&["s", "k-", "Ab3dEfGh1jKlMn0pQrSt"]);
    let slack = words(&["xo", "xb-", "123456789012-abcdefghij"]);
    let google = words(&["AI", "za", "SyA1234567890abcdefghijklmnopqrstu"]);
    let jwt = words(&[
        "ey",
        "JhbGciOiJIUzI1NiJ9.",
        "ey",
        "JzdWIiOiIxIn0.c2lnbmF0dXJl",
    ]);
    let long = "a".repeat(41);

    let passing = [
        format!("{tk}=<value>"),
        format!("{tk}=<{}>", "a".repeat(40)),
        format!("{pw}=$DB_PASSWORD"),
        format!("{sec}=${{API_KEY}}"),
        format!("{sec}=$_A1"),
        format!("{ak}=***"),
        format!("{tk}=*****"),
        format!("{tk}=..."),
        format!("{tk}=…"),
        format!("run --{tk}=\"<your-token>\" once"),
        format!("run `{pw}=<value>` now"),
        format!("{tk} = <value>"),
        format!("{tk} =<value>"),
        format!("{pw} = $DB_PASSWORD"),
        // Quotes that close inside the assignment.
        format!("run \"{pw}\"=<value> once"),
        format!("run \"{tk}=<value>\" once"),
        format!("run `{tk} = <value>` once"),
        format!("{tk} = \"<value>\" once"),
        format!("{pw} =\"<value>\" once"),
        // Nested pairs: the name, the value and the whole assignment may each be wrapped.
        format!("run \"{pw}\"=\"<value>\" once"),
        format!("run '{pw}' = '<value>' once"),
        format!("run {pw}=\"'<value>'\" once"),
        format!("run \"'{pw}'=<value>\" once"),
        format!("run `{pw}=\"<value>\"` once"),
    ];
    for text in &passing {
        for (surface, out) in on_five_surfaces(&home, &project, text) {
            let r = result(&out);
            assert_eq!(r["writes"], json!(true), "{surface}: {text}: {r}");
        }
    }

    let before = (
        count(&home, "card"),
        count(&home, "card_note"),
        count(&home, "card_ac"),
    );
    let refused = [
        // Real shapes, bare and as the value of a secret name.
        aws.clone(),
        github.clone(),
        openai.clone(),
        slack.clone(),
        google.clone(),
        jwt.clone(),
        format!("{tk}={aws}"),
        format!("{tk}={github}"),
        format!("{tk}={openai}"),
        format!("{tk}={slack}"),
        format!("{tk}={google}"),
        format!("{tk}={jwt}"),
        // A real shape dressed as a stand-in.
        format!("{tk}=<{github}>"),
        format!("{pw}=${aws}"),
        format!("{pw}=${{{aws}}}"),
        // A real shape beside a stand-in, in the same word.
        format!("{aws}.{tk}=<value>"),
        format!("{github};{pw}=$DB_PASSWORD"),
        // Values that are no stand-in.
        format!("{pw}=hunter2"),
        format!("{sec}=<Hunter2>"),
        format!("{sec}=<hunter2>"),
        format!("{pw}=$ecretPass"),
        format!("{pw}=$2b$12$abcdefghijklmnopqrstuv"),
        format!("{tk}=x"),
        format!("{tk}=xxx"),
        format!("{tk}="),
        format!("{tk}=\"\""),
        format!("{tk}=**"),
        format!("{tk}=<>"),
        format!("{tk}=<{long}>"),
        format!("{tk}=$"),
        format!("{tk}=${{A"),
        format!("{tk}=$1ABC"),
        format!("{tk}=.."),
        // Something before or after the stand-in.
        format!("{tk}=<value>abc"),
        format!("{tk}=abc<value>"),
        format!("{tk}=<value>,"),
        format!("{tk}=<va\"lue>"),
        // A second value that is real.
        format!("{pw}=<value>;{tk}=abc123"),
        format!("{tk}=abc123;{pw}=<value>"),
        format!("{tk}={pw}=<value>"),
        // The same behind a name the shared screen does not know.
        format!("{sec}=abc123;{pw}=<value>"),
        format!("{sec}={pw}=<value>"),
        // The spaced forms.
        format!("{tk} = hunter2"),
        format!("{tk} =x"),
        format!("{tk} == <value>"),
        format!("{tk}= <value>"),
        // A quote left open: the value goes on past the stand-in.
        format!("{pw}=\"<value> hunter2\""),
        format!("{pw}='... hunter2'"),
        format!("run \"{pw}=<value> hunter2\""),
        format!("{pw} = \"<value> hunter2\""),
        format!("run \"{pw} = *** hunter2\""),
        format!("{pw}=\"<value>'"),
        // A quote on the name side never closes the value's quote.
        format!("\"admin {pw}\"=\"<value> hunter2\""),
        format!("\"admin {pw}\" = \"<value> hunter2\""),
        format!("user's_{pw}='<value> hunter2'"),
        format!("\"{pw}=\"<value> hunter2\""),
        format!("{pw}=\"\"<value> hunter2\"\""),
        format!("`db {pw}`=`<value> hunter2`"),
        format!("{pw}=\"'<value>\"' hunter2'"),
        format!("{pw} =\"<value> hunter2\""),
        // A wrap around the whole assignment that closes elsewhere, and a quote the name opens.
        format!("'{pw}=\"<value>\" hunter2'"),
        format!("\"admin {pw}\"=<value> hunter2"),
        format!("user's_{pw}=<value> hunter2'"),
    ];
    for text in &refused {
        for (surface, out) in on_five_surfaces(&home, &project, text) {
            let (kind, message) = refusal(&out);
            assert_eq!(kind, "invalid_input", "{surface}: {text}: {message}");
            assert!(
                message.contains("shape of a secret"),
                "{surface}: {text}: {message}"
            );
        }
    }
    assert_eq!(
        before,
        (
            count(&home, "card"),
            count(&home, "card_note"),
            count(&home, "card_ac")
        ),
        "a refused text is not stored"
    );
}

/// SPEC-20261201-card-input-followups REQ-7..REQ-9 (AC-3): the refusal says where each refused
/// word stands and how to reword it, and repeats none of the text.
#[test]
fn a_refusal_names_the_line_and_word_and_how_to_reword() {
    let (home, project) = with_seed_card();
    let (tk, pw) = (words(&["to", "ken"]), words(&["pass", "word"]));
    let text = format!("a first line that is fine\nrun {tk}=hunter2 and {pw} = hunter3 now\n");
    for (surface, out) in on_five_surfaces(&home, &project, &text) {
        // A one-line field refuses the line breaks before the screen reads it.
        if surface != "note" && surface != "body" {
            continue;
        }
        let (_, message) = refusal(&out);
        assert!(message.contains("2 word(s)"), "{surface}: {message}");
        assert!(
            message.contains("at line 2 word 2, line 2 word 4;"),
            "{surface}: {message}"
        );
        for part in ["<value>", "$NAME", "name the field differently"] {
            assert!(message.contains(part), "{surface}: {part}: {message}");
        }
        assert!(!message.contains("hunter"), "{surface}: {message}");
        assert!(!message.contains("a first line"), "{surface}: {message}");
    }

    // Five places are named and the rest are counted.
    let many = vec![format!("{tk}=hunter2"); 7].join("\n");
    let (_, message) = refusal(&note_with(&home, &project, &many));
    assert!(message.contains("7 word(s)"), "{message}");
    assert!(
        message.contains(
            "at line 1 word 1, line 2 word 1, line 3 word 1, line 4 word 1, line 5 word 1 and 2 more;"
        ),
        "{message}"
    );
    assert!(!message.contains("line 6"), "{message}");

    // A one-line field of another command names its place too.
    held_card(&home, &project);
    let evidence = format!("ran it with {pw}=hunter4");
    let (_, message) = refusal(&card_as(
        &home,
        S_A,
        &[
            "criterion",
            "C-2",
            "1",
            "--generation",
            "1",
            "--met",
            "--evidence",
            &evidence,
            "--project",
            &project,
        ],
    ));
    assert!(message.contains("at line 1 word 4;"), "{message}");
}

/// AC-3 (REQ-6): a credential-shaped value after each separator beyond `= : ,` is refused on
/// every surface, and ordinary separator prose passes.
#[test]
fn separators_values_are_refused_on_every_surface() {
    let (home, project) = with_seed_card();
    let key = words(&["AK", "IA", "ABCDEFGHIJKLMNOP"]);
    for sep in [";", "/", "|", "@", "?", "&", ".", "+", "#", "\\", "("] {
        let text = format!("see{sep}{key}");
        for (surface, out) in on_every_surface(&home, &project, &text) {
            let (kind, message) = refusal(&out);
            assert_eq!(kind, "invalid_input", "{surface} `{sep}`: {message}");
        }
    }
    assert_eq!(count(&home, "card_note"), 0);
    assert_eq!(count(&home, "card_ac"), 0);

    let plain = [
        "see; the docs/guide.md, page 3.5".to_string(),
        "a|b c&d e?f g+h".to_string(),
        "user@site.com x#y (see)".to_string(),
    ];
    for text in &plain {
        for (surface, out) in on_every_surface(&home, &project, text) {
            let r = result(&out);
            assert!(
                r["action"] == json!("note") || r["action"] == json!("add"),
                "{surface}: {text}: {r}"
            );
        }
    }
}
