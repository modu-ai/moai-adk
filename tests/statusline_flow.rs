//! SPEC-20261122-statusline-flow, the part of the flow line only the real binary can show: what
//! each line of the output is for, which stage item holds the session's own card, and the one
//! space after every icon. The line draws no own-card piece and the update mark is
//! `(🙏 /moai update)` (SPEC-20261202-flow-icons REQ-9 and REQ-11; the command the mark names,
//! SPEC-20261204-auto-install-update REQ-4).
//!
//! Every case runs the real binary through `TempHome` against a ledger built in that HOME and a
//! real linked worktree made with `git worktree add`. The read is local and read-only: the HOME
//! tree is compared entry by entry, bytes and modification times, before and after each render.

mod common;

use common::home::TempHome;
use moai_cli::ledger;
use moai_cli::statusline::icons::OWN_CARD;
use moai_cli::statusline::icons::{
    BLOCKED, CHECK, DONE, HAND, PARTIAL, PAUSED, QUESTION, READY, TODO, WORK,
};
use moai_cli::statusline::width::{display_width, ICONS, LINE_MARGIN};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

struct Fixture {
    home: TempHome,
    project: PathBuf,
}

fn fixture() -> Fixture {
    let home = TempHome::new();
    let project = home.project("demo");
    common::git::git_in(&project, &["init", "-q", "-b", "main"]);
    common::git::git_in(
        &project,
        &["commit", "-q", "--allow-empty", "-m", "fixture"],
    );
    ledger::register(home.path(), "demo").unwrap();
    Fixture { home, project }
}

/// One reservation to write: the card state it belongs to and what it holds.
struct Hold<'a> {
    card_state: &'a str,
    status: &'a str,
    holder: &'a str,
    worktree: &'a Path,
    /// Seconds from the ledger's clock to the end of the lease; negative = already over.
    lease: i64,
}

impl Fixture {
    fn worktree(&self, folder: &str, branch: &str) -> PathBuf {
        let dir = self.home.path().join("wt").join(folder);
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        common::git::git_in(
            &self.project,
            &["worktree", "add", "-q", "-b", branch, dir.to_str().unwrap()],
        );
        dir.canonicalize().unwrap()
    }

    /// One card and one reservation of it. Returns the card number.
    fn hold(&self, h: &Hold) -> i64 {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        let mut card = 0;
        l.with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                 VALUES ('t', ?1, 'test', ?2, ?2)",
                rusqlite::params![h.card_state, now],
            )?;
            card = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
                 lease_until, updated_at, worktree, branch) \
                 VALUES (?1, 1, ?2, ?3, ?4, ?5, ?4, ?6, 'work')",
                rusqlite::params![
                    card,
                    h.holder,
                    h.status,
                    now,
                    now + h.lease,
                    h.worktree.to_string_lossy()
                ],
            )?;
            Ok(())
        })
        .unwrap();
        card
    }

    fn note(&self, card: i64, body: &str) {
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card_note (card_id, kind, author, body, created_at) \
                 VALUES (?1, 'report', 'test', ?2, ?3)",
                rusqlite::params![card, body, now],
            )?;
            Ok(())
        })
        .unwrap();
    }

    /// One render as Claude Code runs it from `dir` for the session `session_id`.
    fn render(&self, dir: &Path, session_id: &str, worktree_name: Option<&str>) -> String {
        self.render_with(dir, session_id, worktree_name, None, None)
    }

    /// [`Fixture::render`] in a terminal `columns` wide, with `claude` as the Claude Code version
    /// of the render's input.
    fn render_with(
        &self,
        dir: &Path,
        session_id: &str,
        worktree_name: Option<&str>,
        columns: Option<usize>,
        claude: Option<&str>,
    ) -> String {
        let before = self.home.snapshot();
        let mut stdin = serde_json::json!({
            "session_id": session_id,
            "cwd": dir,
            "model": {"display_name": "Opus"},
            "workspace": {"current_dir": dir, "project_dir": self.project},
        });
        if let Some(name) = worktree_name {
            stdin["worktree"] = serde_json::json!({"name": name});
        }
        if let Some(version) = claude {
            stdin["version"] = serde_json::json!(version);
        }
        // The render writes its session cache under `$TMPDIR`: a folder of its own outside the
        // HOME, so the HOME snapshot below stays equal and nothing reaches the real `/tmp`.
        let tmp = tempfile::tempdir().unwrap();
        let mut cmd = self
            .home
            .command(&["statusline", "--render-budget-ms", "3600000"]);
        cmd.current_dir(dir)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("TMPDIR", tmp.path())
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(columns) = columns {
            cmd.env("COLUMNS", columns.to_string());
        }
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            self.home.snapshot(),
            before,
            "the render changed the HOME or the project"
        );
        String::from_utf8(out.stdout).unwrap()
    }
}

fn line(out: &str, n: usize) -> String {
    out.lines().nth(n).unwrap_or_default().to_string()
}

/// The MoAI version item of this build: the render's input carries no Claude Code version, so
/// this item alone opens the second line (SPEC-20261123-statusline-order-bars REQ-1).
fn moai() -> String {
    format!("🗿 {}", moai_cli::BUILD_VERSION)
}

/// The card item of a session (`🗂️ C-<number>`, SPEC-20261211-statusline-card-number): it follows
/// the MoAI version.
fn own(card: i64) -> String {
    format!("{OWN_CARD} C-{card}")
}

/// A card whose held reservation names the session's worktree is counted by its stage item,
/// whoever holds it; a marker note moves it from one stage item to the next. A session in that
/// worktree also shows the card after the MoAI version, whoever holds it
/// (SPEC-20261211-statusline-card-number REQ-2).
#[test]
fn the_card_held_in_this_worktree_counts_in_its_stage_item() {
    let f = fixture();
    let wt = f.worktree("demo-1-work", "spec/20260101-demo-work");
    let card = f.hold(&Hold {
        card_state: "active",
        status: "held",
        holder: "another-session",
        worktree: &wt,
        lease: 3600,
    });
    let out = f.render(&wt, "this-session", Some("demo-1-work"));
    assert_eq!(
        line(&out, 1),
        format!("{} | {} | {WORK} 1", moai(), own(card)),
        "{out}"
    );
    assert!(!out.contains('🎯'), "{out}");
    f.note(card, "LANE-READY-INTEGRATION C-1 head=abc");
    let out = f.render(&wt, "this-session", Some("demo-1-work"));
    // The card moved on: it is counted as handed over and no longer as in progress.
    assert_eq!(
        line(&out, 1),
        format!("{} | {} | {CHECK} 1", moai(), own(card)),
        "{out}"
    );
    f.note(card, "LANE-BLOCKED kind=decision which option");
    let out = f.render(&wt, "this-session", Some("demo-1-work"));
    // Blocked stands beside the flow; the zero of the question item is hidden.
    assert_eq!(
        line(&out, 1),
        format!("{} | {} | {BLOCKED} 1", moai(), own(card)),
        "{out}"
    );
    // A session whose folder is no card's worktree and that holds nothing shows no card item.
    let out = f.render(&f.project, "a-stranger", None);
    assert_eq!(line(&out, 1), format!("{} | {BLOCKED} 1", moai()), "{out}");
}

/// From the main checkout, with no worktree of mine, the live cards the session holds show as
/// `🗂️` with the lowest number and `+<others>`, and are counted like any other card of the ledger;
/// a card held by someone else counts the same way and draws no item for a stranger
/// (SPEC-20261211-statusline-card-number REQ-3 and REQ-4).
#[test]
fn the_live_cards_of_the_session_show_after_the_version_and_count_like_any_other() {
    let f = fixture();
    let elsewhere = f.worktree("demo-2-else", "spec/20260102-else");
    let first = f.hold(&Hold {
        card_state: "active",
        status: "held",
        holder: "this-session",
        worktree: &elsewhere,
        lease: 3600,
    });
    let theirs = f.worktree("demo-3-theirs", "spec/20260103-theirs");
    f.hold(&Hold {
        card_state: "active",
        status: "held",
        holder: "someone-else",
        worktree: &theirs,
        lease: 3600,
    });
    let out = f.render(&f.project, "this-session", None);
    assert_eq!(
        line(&out, 1),
        format!("{} | {} | {WORK} 2", moai(), own(first)),
        "{out}"
    );
    assert!(!out.contains('🎯'), "{out}");
    // A second card of the session: the lowest number stays and the other one is counted.
    let more = f.worktree("demo-4-more", "spec/20260104-more");
    f.hold(&Hold {
        card_state: "review",
        status: "held_for_review",
        holder: "this-session",
        worktree: &more,
        lease: 3600,
    });
    let out = f.render(&f.project, "this-session", None);
    assert!(
        line(&out, 1).starts_with(&format!("{} | {} +1 | ", moai(), own(first))),
        "{out}"
    );
    let out = f.render(&f.project, "a-stranger", None);
    assert!(!line(&out, 1).contains(OWN_CARD), "{out}");
    assert!(line(&out, 1).contains(&format!("{WORK} 2")), "{out}");
    assert!(!out.contains('🎯'), "{out}");
}

/// A lease that is over makes the card stale, and it is counted with the working ones
/// (SPEC-20261124-statusline-counts-truth REQ-7) whether its held reservation names this
/// worktree or not. The worktree still names the card of the session; from the main checkout an
/// ended lease is no card of the session (SPEC-20261211-statusline-card-number REQ-2 and REQ-3).
#[test]
fn an_expired_lease_counts_the_card_with_the_working_ones() {
    let f = fixture();
    let wt = f.worktree("demo-1-work", "spec/20260101-demo-work");
    let card = f.hold(&Hold {
        card_state: "active",
        status: "held",
        holder: "this-session",
        worktree: &wt,
        lease: -60,
    });
    let out = f.render(&wt, "this-session", Some("demo-1-work"));
    // The version opens the second line (SPEC-20261123-statusline-order-bars), the card follows.
    assert_eq!(
        line(&out, 1),
        format!("{} | {} | {WORK} 1", moai(), own(card)),
        "{out}"
    );
    assert!(!out.contains('🎯'), "{out}");
    // From the main checkout the worktree does not match and the lease is over: the same stale
    // count, and no card item.
    let out = f.render(&f.project, "this-session", None);
    assert_eq!(out.lines().count(), 3, "{out}");
    assert_eq!(line(&out, 1), format!("{} | {WORK} 1", moai()), "{out}");
    assert!(!out.contains('🎯'), "{out}");
}

/// Each line has one role: line 1 the session and where it stands, line 2 the flow, the last
/// line the usage windows. No icon of one role shows on another's line.
#[test]
fn three_lines_have_their_roles() {
    let f = fixture();
    let wt = f.worktree("demo-1-work", "spec/20260101-demo-work");
    f.hold(&Hold {
        card_state: "active",
        status: "held",
        holder: "this-session",
        worktree: &wt,
        lease: 3600,
    });
    let out = f.render(&wt, "this-session", Some("demo-1-work"));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[0].starts_with("🧠"), "{out}");
    assert!(lines[0].ends_with("🌳 spec/20260101-demo-work"), "{out}");
    assert!(!lines[0].contains("demo-1-work"), "{out}");
    // The version opens the flow line; no own-card piece closes it
    // (SPEC-20261202-flow-icons REQ-9).
    assert!(lines[1].starts_with("🗿 "), "{out}");
    assert!(lines[1].contains(&format!("{WORK} 1")), "{out}");
    assert!(!lines[1].contains('🎯'), "{out}");
    assert!(lines[2].contains("CW"), "{out}");
    for (n, role_icons) in [
        (
            0,
            [
                TODO, WORK, CHECK, READY, DONE, PARTIAL, BLOCKED, PAUSED, QUESTION, "🤖", "🗿",
            ]
            .as_slice(),
        ),
        (1, ["🌳", "🅱️", "📡", "🧠"].as_slice()),
        (2, [TODO, WORK, PARTIAL, "🌳", "🅱️", "🤖", "🗿"].as_slice()),
    ] {
        for icon in role_icons {
            assert!(!lines[n].contains(icon), "line {n} carries {icon}: {out}");
        }
    }
}

/// Every icon the flow line writes is followed by exactly one space in the real output, and the
/// line holds none of the icons that left the set. A withdrawn card is no paused item any more
/// (SPEC-20261206-dead-session-blockers REQ-13).
#[test]
fn icon_spacing_in_the_real_output() {
    let f = fixture();
    let wt = f.worktree("demo-1-work", "spec/20260101-demo-work");
    let card = f.hold(&Hold {
        card_state: "active",
        status: "held",
        holder: "this-session",
        worktree: &wt,
        lease: 3600,
    });
    f.note(card, "LANE-BLOCKED kind=decision x");
    {
        let mut l = ledger::open_write(f.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, now| {
            for state in ["hold", "draft", "ready"] {
                tx.execute(
                    "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                     VALUES ('t', ?1, 'test', ?2, ?2)",
                    rusqlite::params![state, now],
                )?;
            }
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at, closed_at) \
                 VALUES ('t', 'done', 'test', ?1, ?1, ?1)",
                rusqlite::params![now],
            )?;
            // A withdrawn hold card: no pick is owed for it and the line counts it nowhere.
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                 VALUES ('t', 'hold', 'test', ?1, ?1)",
                rusqlite::params![now],
            )?;
            let withdrawn = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES ('withdraw-fixture', ?1, 'test', ?2, 'card.withdraw', '{}')",
                rusqlite::params![now, withdrawn],
            )?;
            Ok(())
        })
        .unwrap();
    }
    let out = f.render(&wt, "this-session", Some("demo-1-work"));
    let flow = line(&out, 1);
    assert_eq!(
        flow,
        format!(
            "{} | {} | {TODO} 1 → {DONE} 1 | {BLOCKED} 1 {QUESTION} 1",
            moai(),
            own(card)
        ),
        "{out}"
    );
    for icon in [BLOCKED, QUESTION, TODO, DONE] {
        assert!(flow.contains(icon), "{icon} missing in {flow}");
    }
    assert!(!flow.contains(PAUSED), "no paused item: {flow}");
    for icon in ICONS {
        for (at, _) in flow.match_indices(icon) {
            let after = &flow[at + icon.len()..];
            assert!(after.starts_with(' '), "{icon}: `{after}` in {flow}");
            assert!(
                !after[1..].starts_with(' '),
                "{icon}: more than one space in {flow}"
            );
        }
    }
    for gone in moai_cli::statusline::icons::RETIRED {
        assert!(!out.contains(gone), "{gone} left the set: {out}");
    }
}

/// One `card` row with its own `updated_at`, `age_secs` before the ledger's clock; the card number.
fn insert_card(f: &Fixture, state: &str, age_secs: i64) -> i64 {
    let mut l = ledger::open_write(f.home.path(), "demo").unwrap();
    let mut id = 0;
    l.with_write_tx(|tx, now| {
        tx.execute(
            "INSERT INTO card (title, state, created_by, created_at, updated_at) \
             VALUES ('t', ?1, 'test', ?2, ?2)",
            rusqlite::params![state, now - age_secs],
        )?;
        id = tx.last_insert_rowid();
        Ok(())
    })
    .unwrap();
    id
}

/// The `result` of `moai card <args>` run in the fixture's project.
fn card_result(f: &Fixture, args: &[&str]) -> serde_json::Value {
    let mut all = vec!["card"];
    all.extend_from_slice(args);
    let out = f
        .home
        .command(&all)
        .current_dir(&f.project)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let envelope: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    envelope["result"].clone()
}

/// SPEC-20261206-dead-session-blockers AC-6 (REQ-12, REQ-13): a ledger with open, done, withdrawn
/// and folded cards has one open count in `card list` and `card stats`, the line draws the open
/// cards it draws and no paused item, and a withdrawn or folded card is in none of the counts.
#[test]
fn open_count_card_list_card_stats_and_the_line_agree() {
    let f = fixture();
    insert_card(&f, "draft", 0);
    insert_card(&f, "ready", 0);
    insert_card(&f, "hold", 0);
    {
        let mut l = ledger::open_write(f.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at, closed_at) \
                 VALUES ('t', 'done', 'test', ?1, ?1, ?1)",
                rusqlite::params![now],
            )?;
            for kind in ["card.withdraw", "card.fold"] {
                tx.execute(
                    "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                     VALUES ('t', 'hold', 'test', ?1, ?1)",
                    rusqlite::params![now],
                )?;
                let closed = tx.last_insert_rowid();
                tx.execute(
                    "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                     VALUES (?1, ?2, 'test', ?3, ?4, '{}')",
                    rusqlite::params![format!("{kind}-fixture"), now, closed, kind],
                )?;
            }
            Ok(())
        })
        .unwrap();
    }
    // Open: the draft, the ready card and the plain hold card. The line draws the ready card, the
    // hold card and the card closed today; the draft is not drawn, and nothing is paused.
    let listed = card_result(&f, &["list"]);
    let stats = card_result(&f, &["stats"]);
    assert_eq!(listed["open"], serde_json::json!(3), "{listed}");
    assert_eq!(stats["open"], serde_json::json!(3), "{stats}");
    assert_eq!(stats["closed"], serde_json::json!(2), "{stats}");
    let out = f.render(&f.project, "this-session", None);
    assert_eq!(
        line(&out, 1),
        format!("{} | {TODO} 1 → {DONE} 1 | {QUESTION} 1", moai()),
        "{out}"
    );
    assert!(!out.contains(PAUSED), "no paused item: {out}");
}

/// SPEC-20261206-dead-session-blockers AC-8 (REQ-17, REQ-18): the line counts the cards that
/// need a hand with `✋` and no card number (SPEC-20261211-statusline-card-number REQ-1), from
/// the same cards `card stats` makes a proposal for, whose first card it still names; a card
/// inside its limit is not counted. The render reads the ledger without writing (`render`
/// compares the HOME before and after) and the card read stays at four statements (a unit test in
/// `statusline::state`).
#[test]
fn needs_a_hand_the_line_counts_the_cards_past_their_limit_and_stats_names_the_first() {
    const DAY: i64 = 86_400;
    let f = fixture();
    let ready = insert_card(&f, "ready", 2 * DAY);
    insert_card(&f, "draft", 8 * DAY);
    // Inside its limit (a draft stays 7 days): not in the hand.
    insert_card(&f, "draft", DAY);
    let out = f.render(&f.project, "this-session", None);
    // The ready card is the one card of the road; the hand holds it and the old draft, counted
    // together and naming no card (SPEC-20261211-statusline-card-number REQ-1); no hold card is
    // in the count.
    assert_eq!(
        line(&out, 1),
        format!("{} | {TODO} 1 | {HAND} 2", moai()),
        "{out}"
    );
    let stats = card_result(&f, &["stats"]);
    assert_eq!(stats["needs_a_hand"]["count"], serde_json::json!(2));
    assert_eq!(
        stats["needs_a_hand"]["first"]["card_id"],
        serde_json::json!(ready),
        "{stats}"
    );
    // A ledger with nothing past a limit has no hand item.
    let quiet = fixture();
    insert_card(&quiet, "draft", 0);
    let out = quiet.render(&quiet.project, "this-session", None);
    assert!(!out.contains(HAND), "{out}");
}

// ---- the update mark (SPEC-20261201-statusline-update-mark, reshaped by
// SPEC-20261202-flow-icons REQ-11; the mark names the command that applies the update,
// SPEC-20261204-auto-install-update REQ-4) ----

/// What follows the build when the project's apply record is older than that build, and
/// while a version the background check installed waits to be applied.
const MARK: &str = "(🙏 /moai update)";

/// A build number older than every build this test runs as.
const OLDER_BUILD: &str = "1.2601.0";

fn marked() -> String {
    format!("{} {MARK}", moai())
}

/// The generation manifest of `root`, in the state folder the resolver names for it.
fn manifest(root: &Path) -> PathBuf {
    moai_cli::state_root::path(root, "manifests/generation.json")
}

fn write_manifest(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// The manifest bytes that name `build` as the build that applied the project's files.
fn applied_by(build: &str) -> String {
    serde_json::json!({"generator_version": build}).to_string()
}

fn record(root: &Path, build: &str) {
    write_manifest(&manifest(root), &applied_by(build));
}

/// The Go generation file the status line reads its template arrow from, naming an old template.
fn old_system_yaml(root: &Path) -> PathBuf {
    let file = root
        .join(moai_cli::state_root::MOAI_DIR)
        .join("config/sections/system.yaml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "moai:\n  template_version: v3.0.0\n").unwrap();
    file
}

/// A project whose apply record is older than the running build says so after the build, from a
/// folder below it too, with either state folder (REQ-1, REQ-5). Every render compares the HOME
/// and the projects in it before and after (REQ-7).
#[test]
fn an_older_apply_record_shows_the_update_mark() {
    let f = fixture();
    let other = f.home.path().join("work/other");
    std::fs::create_dir_all(&other).unwrap();
    record(&f.project, OLDER_BUILD);
    // The package version an earlier apply recorded.
    record(&other, "2026.11.0-rc.1");
    // One project of each layout.
    assert!(manifest(&f.project).starts_with(f.project.join(moai_cli::PROJECT_STATE_DIR)));
    assert!(manifest(&other).starts_with(other.join(moai_cli::state_root::MOAI_DIR)));
    for root in [&f.project, &other] {
        let below = root.join("src/deep");
        std::fs::create_dir_all(&below).unwrap();
        for dir in [root, &below] {
            let out = f.render(dir, "this-session", None);
            assert_eq!(line(&out, 1), marked(), "{}: {out}", dir.display());
            assert_eq!(out.matches(MARK).count(), 1, "{out}");
        }
    }
}

/// A record that is not older (the running build or a newer one), a manifest that cannot be read
/// and a manifest outside the session's project add no mark; a record that cannot be ordered
/// reads as behind and shows it (C-1064 REQ-9). A manifest also keeps the Go template arrow away; without one
/// the arrow stays (REQ-2 to REQ-5).
#[test]
fn a_current_or_missing_record_shows_no_mark() {
    let f = fixture();
    let unmarked = |dir: &Path| {
        let out = f.render(dir, "this-session", None);
        assert!(
            !out.contains("need update!") && !out.contains("🙏 update"),
            "{}: {out}",
            dir.display()
        );
        line(&out, 1)
    };
    let arrow = format!("🗿 3.0.0 -> {}", moai_cli::BUILD_VERSION);

    // The Go file makes the resolver answer the earlier folder, so it is written first.
    let go_file = old_system_yaml(&f.project);
    record(&f.project, moai_cli::BUILD_VERSION);
    assert_eq!(unmarked(&f.project), moai(), "the running build");
    record(&f.project, "9999.2653.1");
    assert_eq!(unmarked(&f.project), moai(), "a newer record");
    // C-1064 REQ-9: a record `headver::compare` cannot order reads as behind, so the mark shows.
    for value in ["not-a-version", ""] {
        record(&f.project, value);
        let out = f.render(&f.project, "this-session", None);
        assert_eq!(line(&out, 1), marked(), "recorded `{value}`: {out}");
    }
    write_manifest(&manifest(&f.project), "{ not json");
    assert_eq!(unmarked(&f.project), moai(), "not JSON");
    std::fs::remove_file(manifest(&f.project)).unwrap();
    assert_eq!(unmarked(&f.project), arrow, "no manifest, a Go file");
    std::fs::remove_file(go_file).unwrap();
    assert_eq!(unmarked(&f.project), moai(), "no manifest");

    // A project of this generation that kept a Go file.
    let moved = f.home.path().join("work/moved");
    let state = moved.join(moai_cli::state_root::MOAI_DIR);
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(
        state.join(moai_cli::state_root::RUST_MARKER),
        moai_cli::state_root::marker_bytes("test", &[]),
    )
    .unwrap();
    old_system_yaml(&moved);
    record(&moved, moai_cli::BUILD_VERSION);
    assert!(manifest(&moved).starts_with(&state));
    assert_eq!(unmarked(&moved), moai(), "a moved project");

    // The state folder of the HOME is never a project.
    write_manifest(
        &f.home.state_dir().join("manifests/generation.json"),
        &applied_by(OLDER_BUILD),
    );
    let plain = f.home.path().join("work/plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(unmarked(&plain), moai(), "only the HOME holds a record");

    // The search ends at the first folder that holds `.git`.
    let outer = f.home.path().join("work/outer");
    let (inside, repository) = (outer.join("plain"), outer.join("repository"));
    for dir in [&inside, &repository] {
        std::fs::create_dir_all(dir).unwrap();
    }
    record(&outer, OLDER_BUILD);
    common::git::git_in(&repository, &["init", "-q", "-b", "main"]);
    let out = f.render(&inside, "this-session", None);
    assert_eq!(line(&out, 1), marked(), "the control: {out}");
    assert_eq!(unmarked(&repository), moai(), "above the repository");
}

/// The mark belongs to the MoAI version item: it stays when the Claude Code version drops, leaves
/// with the build when that item drops, is part of the narrowest form of a line without a flow,
/// and `moai_version: false` hides both (REQ-6).
#[test]
fn the_update_mark_drops_with_the_moai_version() {
    let f = fixture();
    record(&f.project, OLDER_BUILD);
    let elsewhere = f.worktree("demo-1-work", "spec/20260101-demo-work");
    let card = f.hold(&Hold {
        card_state: "active",
        status: "held",
        holder: "this-session",
        worktree: &elsewhere,
        lease: 3600,
    });
    let second = |columns: Option<usize>| {
        let claude = Some("2.1.330");
        let out = f.render_with(&f.project, "this-session", None, columns, claude);
        line(&out, 1)
    };
    let flow = format!("{WORK} 1");
    // The card of the session follows the MoAI version and drops after it
    // (SPEC-20261211-statusline-card-number REQ-5).
    let without_moai = format!("{} | {flow}", own(card));
    let without_claude = format!("{} | {without_moai}", marked());
    let full = format!("🤖 2.1.330 | {without_claude}");
    // The narrowest terminal a text fits: the budget of a line is the columns less the margin.
    let fits = |text: &str| display_width(text) + LINE_MARGIN;
    assert_eq!(second(None), full);
    assert_eq!(second(Some(fits(&full))), full);
    assert_eq!(second(Some(fits(&full) - 1)), without_claude);
    assert_eq!(second(Some(fits(&without_claude))), without_claude);
    assert_eq!(second(Some(fits(&without_claude) - 1)), without_moai);
    assert_eq!(second(Some(fits(&without_moai))), without_moai);
    assert_eq!(second(Some(fits(&without_moai) - 1)), flow);

    let options = moai_cli::state_root::path(&f.project, "config/sections/statusline.yaml");
    std::fs::create_dir_all(options.parent().unwrap()).unwrap();
    std::fs::write(
        options,
        "statusline:\n  segments:\n    moai_version: false\n",
    )
    .unwrap();
    assert_eq!(second(None), format!("🤖 2.1.330 | {without_moai}"));

    let bare = fixture();
    record(&bare.project, OLDER_BUILD);
    let out = bare.render_with(
        &bare.project,
        "this-session",
        None,
        Some(3),
        Some("2.1.330"),
    );
    assert!(out.lines().any(|l| l == marked()), "{out}");
}

/// The settle command the preview's keep choice names clears the mark
/// (SPEC-20261127-update-old-manifest-way): a manifest that owns a generation file
/// (`generation:native-role:`) and records the last release renders the mark;
/// `moai project-update-keep` records the running build in it; the next render does not.
/// The project's profile is the placeholder one this fixture's `project` helper writes, so the
/// settle has no appliable plan to refuse against.
#[test]
fn the_update_mark_clears_after_a_keep_settle() {
    let f = fixture();
    let older = serde_json::json!({
        "schema_version": 1,
        "generator_version": "2026.11.0-rc.1",
        "template_version": "2026.11.0",
        "project_id": "demo",
        "profile_sha256": "sha256:0",
        "workflow_id": "project",
        "workflow_reference": ".moai/workflows/project/",
        "source_kind": "template",
        "sources": [],
        "canonical_sha256": null,
        "projections": ["claude"],
        "owned_files": [{
            "path": ".claude/agents/prj-local-check.md",
            "section_id": "generation:native-role:claude:prj-local-check",
            "baseline_sha256": "sha256:0",
        }],
        "activation_status": "active",
    });
    write_manifest(&manifest(&f.project), &older.to_string());
    let out = f.render(&f.project, "this-session", None);
    assert_eq!(line(&out, 1), marked(), "{out}");
    let settle = f
        .home
        .command(&[
            "project-update-keep",
            f.project.to_str().unwrap(),
            "--permission-reference",
            "test:statusline",
        ])
        .output()
        .unwrap();
    let envelope: serde_json::Value = serde_json::from_slice(&settle.stdout).unwrap_or_else(|_| {
        panic!(
            "no envelope: {} {}",
            String::from_utf8_lossy(&settle.stdout),
            String::from_utf8_lossy(&settle.stderr)
        )
    });
    assert_eq!(envelope["ok"], serde_json::json!(true), "{envelope}");
    let out = f.render(&f.project, "this-session", None);
    assert_eq!(line(&out, 1), moai(), "{out}");
}

// ---- C-727: the where items of the main checkout and the distance marks ----

impl Fixture {
    /// Names `branch` the project's integration branch, so a render has a `🅱️` item, and
    /// commits the profile so it is not an untracked entry of the fixture repository.
    fn set_integration(&self, branch: &str) {
        let folder = self.project.join(".moai");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("project.yaml"),
            format!("{{\"work_flow\": {{\"integration_branch\": \"{branch}\"}}}}\n"),
        )
        .unwrap();
        common::git::git_in(&self.project, &["add", ".moai"]);
        common::git::git_in(&self.project, &["commit", "-q", "-m", "profile"]);
    }
}

/// C-727: the main checkout shows no worktree item; its dirty count rides the `🅱️`
/// integration item.
#[test]
fn the_main_checkout_shows_no_worktree_item() {
    let f = fixture();
    f.set_integration("main");
    // The real project ignores the retired state folder (the managed .gitignore does); without
    // it the untracked folder would join the dirty count of this fixture.
    std::fs::write(f.project.join(".gitignore"), ".moai-cli/\n").unwrap();
    common::git::git_in(&f.project, &["add", ".gitignore"]);
    common::git::git_in(&f.project, &["commit", "-q", "-m", "gitignore"]);
    std::fs::write(f.project.join("tracked.txt"), "x\n").unwrap();
    let out = f.render(&f.project, "this-session", None);
    let line = out.lines().next().unwrap();
    assert!(!line.contains('🌳'), "{line}");
    assert!(line.contains("🅱️ main"), "{line}");
    assert!(line.contains("+1"), "{line}");
}

/// C-727: a linked worktree keeps the `🌳` item with the checked-out branch, beside the
/// `🅱️` integration item.
#[test]
fn a_linked_worktree_keeps_the_worktree_item() {
    let f = fixture();
    f.set_integration("main");
    let wt = f.worktree("where-side", "side");
    let out = f.render(&wt, "this-session", None);
    let line = out.lines().next().unwrap();
    assert!(line.contains("🅱️ main"), "{line}");
    assert!(line.contains("🌳 side"), "{line}");
}

/// The user decision on C-727 (note 12813 answer): a main checkout with no integration
/// branch configured keeps the branch name and the dirty count and carries no distance
/// marks.
#[test]
fn an_unprofiled_main_checkout_keeps_the_branch_and_dirty_without_distance() {
    let f = fixture();
    std::fs::write(
        f.project.join(".gitignore"),
        format!("{}/\n", moai_cli::PROJECT_STATE_DIR),
    )
    .unwrap();
    common::git::git_in(&f.project, &["add", ".gitignore"]);
    common::git::git_in(&f.project, &["commit", "-q", "-m", "gitignore"]);
    std::fs::write(f.project.join("tracked.txt"), "x\n").unwrap();
    let out = f.render(&f.project, "this-session", None);
    let line = out.lines().next().unwrap();
    assert!(line.contains("🅱️ main"), "{line}");
    assert!(line.contains("+1"), "{line}");
    assert!(!line.contains('↑') && !line.contains('↓'), "{line}");
    assert!(!line.contains('🌳'), "{line}");
}

/// C-727: a detached `HEAD` in the main checkout keeps the `🅱️` item and grows no `🌳`.
#[test]
fn a_detached_head_shows_no_worktree_item() {
    let f = fixture();
    f.set_integration("main");
    common::git::git_in(&f.project, &["checkout", "-q", "--detach"]);
    let out = f.render(&f.project, "this-session", None);
    let line = out.lines().next().unwrap();
    assert!(!line.contains('🌳'), "{line}");
    assert!(line.contains("🅱️ main"), "{line}");
}

/// C-727: with no origin ref the `🅱️` item carries no distance marks; with origin at the
/// same commit it shows the explicit `↑0 ↓0`; with origin ahead it shows `↓n`. Each render
/// uses its own session id so the session cache of one case cannot stand for the next.
#[test]
fn the_integration_distance_tells_same_from_uncountable() {
    let f = fixture();
    f.set_integration("main");
    let uncountable = f.render(&f.project, "s1", None);
    let line = uncountable.lines().next().unwrap();
    assert!(!line.contains('↑') && !line.contains('↓'), "{line}");

    common::git::git_in(
        &f.project,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    let same = f.render(&f.project, "s2", None);
    let line = same.lines().next().unwrap();
    assert!(line.contains("↑0 ↓0"), "{line}");

    common::git::git_in(&f.project, &["checkout", "-q", "--detach", "main"]);
    common::git::git_in(
        &f.project,
        &["commit", "-q", "--allow-empty", "-m", "ahead"],
    );
    common::git::git_in(
        &f.project,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    common::git::git_in(&f.project, &["checkout", "-q", "main"]);
    let behind = f.render(&f.project, "s3", None);
    let line = behind.lines().next().unwrap();
    assert!(line.contains("↓1"), "{line}");
}
