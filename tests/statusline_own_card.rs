//! SPEC-20261211-statusline-card-number: the card a session works on shows after the MoAI version
//! of the second line as `🗂️ C-<number>`. The tests run the real binary through `TempHome`
//! against a ledger built in that HOME (nothing of the real environment is read).

mod common;

use common::home::TempHome;
use moai_cli::ledger;
use moai_cli::statusline::icons::{OWN_CARD, WORK};
use moai_cli::statusline::width::{display_width, LINE_MARGIN};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

struct Fixture {
    home: TempHome,
    project: PathBuf,
}

fn fixture(with_ledger: bool) -> Fixture {
    let home = TempHome::new();
    let project = home.project("demo");
    common::git::git_in(&project, &["init", "-q", "-b", "main"]);
    common::git::git_in(
        &project,
        &["commit", "-q", "--allow-empty", "-m", "fixture"],
    );
    if with_ledger {
        ledger::register(home.path(), "demo").unwrap();
    }
    Fixture { home, project }
}

impl Fixture {
    /// A linked worktree under the HOME, and the card that reserves it (held by `holder`).
    fn card_in_worktree(&self, folder: &str, holder: &str, lease: i64) -> (i64, PathBuf) {
        let dir = self.home.path().join("wt").join(folder);
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        common::git::git_in(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &format!("spec/{folder}"),
                dir.to_str().unwrap(),
            ],
        );
        let dir = dir.canonicalize().unwrap();
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        let mut card = 0;
        l.with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                 VALUES ('t', 'active', 'test', ?1, ?1)",
                rusqlite::params![now],
            )?;
            card = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO reservation (card_id, generation, holder, status, acquired_at, \
                 lease_until, updated_at, worktree, branch) \
                 VALUES (?1, 1, ?2, 'held', ?3, ?4, ?3, ?5, 'work')",
                rusqlite::params![card, holder, now, now + lease, dir.to_string_lossy()],
            )?;
            Ok(())
        })
        .unwrap();
        (card, dir)
    }

    /// The second line of one render run from `dir` for the session `session_id`.
    fn second_line(&self, dir: &Path, session_id: &str, columns: Option<usize>) -> String {
        let stdin = serde_json::json!({
            "session_id": session_id,
            "cwd": dir,
            "model": {"display_name": "Opus"},
            "workspace": {"current_dir": dir, "project_dir": self.project},
        });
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
        let text = String::from_utf8(out.stdout).unwrap();
        text.lines().nth(1).unwrap_or_default().to_string()
    }
}

fn moai() -> String {
    format!("🗿 {}", moai_cli::BUILD_VERSION)
}

/// AC-2: the folder that is a card's reserved worktree names the card right after the MoAI
/// version, and the cards the session holds are named by its session id from anywhere else.
#[test]
fn the_card_of_the_session_follows_the_moai_version() {
    let f = fixture(true);
    let (card, dir) = f.card_in_worktree("demo-1-work", "another-session", 3600);
    assert_eq!(
        f.second_line(&dir, "this-session", None),
        format!("{} | {OWN_CARD} C-{card} | {WORK} 1", moai())
    );
    // Outside the worktree a session that holds nothing shows no card item, its separator
    // included (REQ-4); the one that holds the card shows it (REQ-3).
    assert_eq!(
        f.second_line(&f.project, "a-stranger", None),
        format!("{} | {WORK} 1", moai())
    );
    let (mine, _) = f.card_in_worktree("demo-2-mine", "this-session", 3600);
    assert_eq!(
        f.second_line(&f.project, "this-session", None),
        format!("{} | {OWN_CARD} C-{mine} | {WORK} 2", moai())
    );
}

/// AC-2 (REQ-5): a line that is too narrow drops the card right after the MoAI version and
/// before the flow, and keeps the flow longer than the card.
#[test]
fn a_narrow_line_drops_the_card_before_the_flow() {
    let f = fixture(true);
    let (card, dir) = f.card_in_worktree("demo-1-work", "this-session", 3600);
    let full = format!("{} | {OWN_CARD} C-{card} | {WORK} 1", moai());
    let without_moai = format!("{OWN_CARD} C-{card} | {WORK} 1");
    let flow = format!("{WORK} 1");
    let fits = |text: &str| display_width(text) + LINE_MARGIN;
    assert_eq!(f.second_line(&dir, "this-session", Some(fits(&full))), full);
    assert_eq!(
        f.second_line(&dir, "this-session", Some(fits(&full) - 1)),
        without_moai
    );
    assert_eq!(
        f.second_line(&dir, "this-session", Some(fits(&without_moai) - 1)),
        flow
    );
}

/// AC-2 (REQ-6): the `cards` switch off hides the card item and keeps the flow.
#[test]
fn the_cards_switch_off_hides_the_card_item() {
    let f = fixture(true);
    let (_, dir) = f.card_in_worktree("demo-1-work", "this-session", 3600);
    let options = moai_cli::state_root::path(&f.project, "config/sections/statusline.yaml");
    std::fs::create_dir_all(options.parent().unwrap()).unwrap();
    std::fs::write(options, "statusline:\n  segments:\n    cards: false\n").unwrap();
    let line = f.second_line(&dir, "this-session", None);
    assert!(!line.contains(OWN_CARD), "{line}");
}

/// AC-2 (REQ-4): with no ledger that can be read nothing is guessed: no card item.
#[test]
fn a_project_without_a_ledger_shows_no_card_item() {
    let f = fixture(false);
    let line = f.second_line(&f.project, "this-session", None);
    assert!(!line.contains(OWN_CARD), "{line}");
}
