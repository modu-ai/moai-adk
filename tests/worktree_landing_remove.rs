//! SPEC-20261209-card-land-removes-card-worktree: a card that closes through `card land`,
//! `card land-batch`, `card finish` or `card done` loses the worktree its reservation names, in the
//! same command, only when every fact that proves the worktree is the card's own, merged and idle
//! can be read and holds. Anything else keeps the worktree and its branch and names the reason.
//!
//! Every test runs the real `moai` binary (or, where the landing cannot reach the fact, the
//! library function the binary calls) in a temporary repository with a temporary HOME; nothing of
//! the real checkout, its worktrees, its ledger or the real HOME is read or written. The process
//! table is the debug-only `MOAI_TEST_PROCESS_TABLE` seam (a table file, or the real table where a
//! test starts real children), passed to each child with `cmd.env`; no test sets a variable of its
//! own process.
//!
//! The tests are written before the change: the positive tests fail on the code that keeps every
//! worktree of the place with `preserved_location`, and the `kept_*` tests pin what must stay
//! whatever the change does. A reason a test names that the current code never gives (for example
//! `not_kit_made`) fails on that assertion only, after the folder, branch and ledger checks.
#![cfg(unix)]
#![allow(dead_code)]

mod common;

use common::home::TempHome;
use moai_cli::card::cleanup::{self, Options};
use moai_cli::worktree_gc::{self, Pace};
use moai_cli::{ledger, worktree_cleanup, worktree_slot};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_EXEC: &str = "eeeeeeee-0000-4000-8000-0000000000ee";
/// The independent reviewer of the PASS a landing relies on.
const S_AUDITOR: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const WORKTREE_KEY: &str = "0123456789ab";

/// The profile of an m-flow project whose integration branch is `integ`.
const PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";

/// A check program for `card land-batch`: it logs the range and passes.
const CHECK: &str = "#!/bin/sh\necho \"$1\" >> \"$BATCH_LOG\"\nexit 0\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    all.extend_from_slice(args);
    common::git::git(dir, &all)
}

/// A commit with the tree of `tree_of`, the given parents in order and one message; no ref moves.
fn commit_with(project: &Path, tree_of: &str, parents: &[&str], message: &str) -> String {
    let tree = git(project, &["rev-parse", &format!("{tree_of}^{{tree}}")]);
    let mut args = vec!["commit-tree", tree.as_str()];
    for parent in parents {
        args.push("-p");
        args.push(parent);
    }
    args.push("-m");
    args.push(message);
    git(project, &args)
}

fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// Asserts exit 0 and a success envelope, and unwraps the result.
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
    v["result"].clone()
}

fn number(name: &str) -> i64 {
    name.trim_start_matches("C-").parse().unwrap()
}

fn now_three_days_on() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    now + 3 * 86_400
}

/// Writes `text` to `path`, creating the folders above it.
fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Every file under `dir` (relative path and bytes) and every folder, sorted: two listings are equal
/// only when nothing under `dir` was added, removed or changed. A link is its target path and,
/// one step behind it, the bytes of what it points at.
fn listing(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(root: &Path, dir: &Path, follow: bool, out: &mut Vec<(String, Option<Vec<u8>>)>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            let meta = fs::symlink_metadata(&p).unwrap();
            if meta.is_dir() {
                out.push((rel, None));
                walk(root, &p, follow, out);
                continue;
            }
            // Only a regular file's bytes: a FIFO's `fs::read` blocks forever (the
            // kind is checked before the open — the same order the product keeps).
            let bytes = if meta.is_file() {
                fs::read(&p).unwrap_or_default()
            } else if meta.file_type().is_symlink() {
                let target = fs::read_link(&p).unwrap_or_default();
                let mut seen = format!("-> {}\n", target.to_string_lossy()).into_bytes();
                match fs::metadata(&p) {
                    Ok(m) if follow && m.is_file() => seen.extend(fs::read(&p).unwrap_or_default()),
                    Ok(m) if follow && m.is_dir() => {
                        let mut behind = Vec::new();
                        walk(&p, &p, false, &mut behind);
                        behind.sort();
                        seen.extend(format!("{behind:?}").into_bytes());
                    }
                    _ => {}
                }
                seen
            } else {
                b"special file".to_vec()
            };
            out.push((rel, Some(bytes)));
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, true, &mut out);
    out.sort();
    out
}

/// The entry of the request of `card` in an answer of the executor.
fn entry<'a>(answer: &'a Value, card: &str) -> &'a Value {
    answer["requests"]
        .as_array()
        .unwrap_or_else(|| panic!("no requests list: {answer}"))
        .iter()
        .rev()
        .find(|r| r["card_id"] == json!(number(card)))
        .unwrap_or_else(|| panic!("no request of {card}: {answer}"))
}

/// The `cleanup_outbox` entry of a command answer for `card`.
fn outbox<'a>(got: &'a Value, card: &str) -> &'a Value {
    assert_eq!(got["cleanup_outbox"]["error"], json!(null), "{got}");
    entry(&got["cleanup_outbox"], card)
}

/// The worktree cleanup answer of `card`'s request (`cleanup.worktrees[..]`, `not_a_worktree`,
/// `sweep`): the command's own `cleanup` key where it has one, else the request entry's.
fn cleaned(got: &Value, card: &str) -> Value {
    if got["cleanup"].is_object() {
        return got["cleanup"].clone();
    }
    outbox(got, card)["cleanup"].clone()
}

/// Every reason and detail the cleanup gave for the card's first worktree: the request entry's
/// target, every row of `cleanup.worktrees` and the `not_a_worktree` list, as one text.
fn why(got: &Value, card: &str) -> String {
    let t = &outbox(got, card)["worktrees"][0];
    let mut text = format!("{} {}", t["reasons"], t["detail"]);
    let c = cleaned(got, card);
    for row in c["worktrees"].as_array().into_iter().flatten() {
        text.push_str(&format!(" {} {}", row["reasons"], row["detail"]));
    }
    text.push_str(&format!(" {}", c["not_a_worktree"]));
    text
}

/// The `cleanup.worktrees` row of the worktree called `name` in the place, when the plan listed it.
fn row<'a>(cleanup: &'a Value, name: &str) -> Option<&'a Value> {
    let want = format!("{}/{}", worktree_slot::SLOT_DIR, name);
    cleanup["worktrees"]
        .as_array()?
        .iter()
        .find(|r| r["path"] == json!(want))
}

/// The candidate of a plan for the worktree called `name` in the place.
fn candidate<'a>(plan: &'a Value, name: &str) -> &'a Value {
    let want = format!("{}/{}", worktree_slot::SLOT_DIR, name);
    plan["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["path"] == json!(want))
        .unwrap_or_else(|| panic!("no candidate {want}: {plan}"))
}

/// One kit-made worktree of the place, its branch and the card that took them.
struct Kit {
    wt: PathBuf,
    branch: String,
    card: String,
}

#[derive(Clone, Copy)]
enum Close {
    Land,
    Finish,
    Done,
}

struct World {
    home: TempHome,
    dir: tempfile::TempDir,
    /// The canonical project folder; its place is `<project>/.claude/worktrees`.
    project: PathBuf,
    p: String,
    /// A canonical folder outside the project: the folder a command runs in unless a test says
    /// otherwise, and the home of every fixture folder that must not sit in the place.
    neutral: PathBuf,
    git_bin: PathBuf,
    extra_env: RefCell<Vec<(String, String)>>,
    /// The folder the `moai` commands run in; `None` is `neutral`.
    cwd: RefCell<Option<PathBuf>>,
    /// The process table file the seam names for the next commands; `None` keeps the default of
    /// the test (the empty table, or the real one after `use_real_process_table`).
    table: RefCell<Option<PathBuf>>,
    now: u64,
    head: String,
}

impl World {
    fn new() -> Self {
        let now = now_three_days_on();
        let home = TempHome::new();
        let project = fs::canonicalize(home.project("demo")).unwrap();
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "a.txt"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        fs::write(project.join("b.txt"), "b\n").unwrap();
        git(&project, &["add", "b.txt"]);
        // Signed by the lane session: a close on a landed head reads the verdict of the head, and
        // that check needs the authors of the head.
        git(
            &project,
            &[
                "commit",
                "-q",
                "-m",
                &format!("the card's change\n\nMoai-Session: {S_A}:{WORKTREE_KEY}"),
            ],
        );
        let head = git(&project, &["rev-parse", "HEAD"]);
        let tip = commit_with(&project, &head, &[&head], "integration moved on");
        git(&project, &["update-ref", "refs/heads/integ", &tip]);
        let dir = tempfile::Builder::new()
            .prefix("moai-test-landing-")
            .tempdir()
            .unwrap();
        let neutral = fs::canonicalize(dir.path()).unwrap();
        let world = World {
            p: project.to_str().unwrap().to_string(),
            home,
            dir,
            project,
            neutral,
            git_bin: git_executable(),
            extra_env: RefCell::new(vec![
                (worktree_cleanup::NOW_SEAM.to_string(), now.to_string()),
                // The cleanup's process check runs `lsof`, which it finds on the caller's PATH.
                (
                    "PATH".to_string(),
                    std::env::var("PATH").unwrap_or_default(),
                ),
            ]),
            cwd: RefCell::new(None),
            table: RefCell::new(None),
            now,
            head,
        };
        world.write_profile();
        world
    }

    fn write_profile(&self) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, PROFILE).unwrap();
    }

    fn set_env(&self, key: &str, value: &str) {
        let mut env = self.extra_env.borrow_mut();
        env.retain(|(k, _)| k != key);
        env.push((key.to_string(), value.to_string()));
    }

    fn run_in(&self, cwd: &Path) {
        *self.cwd.borrow_mut() = Some(cwd.to_path_buf());
    }

    /// The next commands read the process table in `lines` (`cwd <path>` and `open <path>` lines).
    fn table(&self, lines: &str) {
        let at = self.neutral.join("process-table");
        fs::write(&at, lines).unwrap();
        *self.table.borrow_mut() = Some(at);
    }

    /// The next commands name a table file that does not exist: the table cannot be read.
    fn missing_table(&self) {
        *self.table.borrow_mut() = Some(self.neutral.join("no-such-process-table"));
    }

    fn no_table(&self) {
        *self.table.borrow_mut() = None;
    }

    /// `moai <args>` as `session`, with the git program named.
    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env("MOAI_GIT_BIN", &self.git_bin);
        for (key, value) in self.extra_env.borrow().iter() {
            cmd.env(key, value);
        }
        if let Some(table) = self.table.borrow().as_ref() {
            cmd.env(common::PROCESS_TABLE_SWITCH, table);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        let dir = self
            .cwd
            .borrow()
            .clone()
            .unwrap_or_else(|| self.neutral.clone());
        cmd.current_dir(dir);
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project <project>` with the profile written last.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.write_profile();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all)
    }

    /// A folder of the fixture, outside the project.
    fn outside(&self, name: &str) -> PathBuf {
        self.neutral.join(name)
    }

    /// A path of the place (`<project>/.claude/worktrees/<name>`).
    fn place(&self, name: &str) -> PathBuf {
        self.project.join(worktree_slot::SLOT_DIR).join(name)
    }

    /// A worktree the way the kit makes one: `git worktree add -b lane/<name>` directly in the
    /// place, on a branch of its own, at the card's change (which the tip contains), clean.
    fn kit(&self, name: &str) -> (PathBuf, String) {
        let at = self.place(name);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        let branch = format!("lane/{name}");
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &branch,
                at.to_str().unwrap(),
                &self.head,
            ],
        );
        (at, branch)
    }

    /// A linked worktree detached at the card's change, in a folder of the fixture outside the
    /// place.
    fn detached_outside(&self, name: &str) -> PathBuf {
        let at = self.outside(name);
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                at.to_str().unwrap(),
                &self.head,
            ],
        );
        at
    }

    fn branch_at_head(&self, name: &str) {
        git(&self.project, &["branch", name, &self.head]);
    }

    fn has_branch(&self, name: &str) -> bool {
        !git(
            &self.project,
            &["for-each-ref", &format!("refs/heads/{name}")],
        )
        .is_empty()
    }

    /// True when git lists a worktree whose folder has the name of `dir`'s last element.
    fn registered(&self, dir: &Path) -> bool {
        let want = dir.file_name().unwrap();
        git(&self.project, &["worktree", "list", "--porcelain"])
            .lines()
            .filter_map(|l| l.strip_prefix("worktree "))
            .any(|p| Path::new(p).file_name() == Some(want))
    }

    /// A task card with `criteria`, its own scope path, taken by `S_A` in `worktree` (on `branch`
    /// when given); returns its name. The generation is 1.
    fn card_in(
        &self,
        scope: &str,
        worktree: &Path,
        branch: Option<&str>,
        criteria: &[&str],
    ) -> String {
        let mut args = vec![
            "add",
            "--title",
            "fixture card",
            "--kind",
            "task",
            "--scope",
            scope,
        ];
        for text in criteria {
            args.push("--ac");
            args.push(text);
        }
        let name = result(&self.card(None, &args))["name"]
            .as_str()
            .unwrap()
            .to_string();
        result(&self.card(None, &["ready", &name]));
        let mut take = vec![
            "take",
            name.as_str(),
            "--worktree",
            worktree.to_str().unwrap(),
        ];
        if let Some(b) = branch {
            take.extend(["--branch", b]);
        }
        result(&self.card(Some(S_A), &take));
        name
    }

    /// A kit-made worktree and the card that took it with its path and branch.
    fn kit_card(&self, name: &str) -> Kit {
        let (wt, branch) = self.kit(name);
        let card = self.card_in(
            &format!("apps/{name}/"),
            &wt,
            Some(branch.as_str()),
            &["one"],
        );
        Kit { wt, branch, card }
    }

    /// Makes the card's reservation name `relative`, the way an earlier `card take` could record
    /// it (`card take` now records the absolute top of the checkout it names).
    fn record_relative_worktree(&self, card: &str, relative: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        conn.execute(
            "UPDATE reservation SET worktree = ?1 WHERE card_id = ?2 AND status = 'held'",
            rusqlite::params![relative, number(card)],
        )
        .unwrap();
    }

    /// Makes every reservation of the (closed) card active again: the landed card still reserves.
    fn reserve_again(&self, card: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        conn.execute(
            "UPDATE reservation SET status = 'held' WHERE card_id = ?1",
            rusqlite::params![number(card)],
        )
        .unwrap();
    }

    /// The card gives its reservation back: the card is open again and the reservation ended.
    fn release(&self, card: &str) {
        result(&self.card(Some(S_A), &["release", card, "--generation", "1"]));
    }

    /// A candidate on the current integration tip: a merge commit with the tip as its first
    /// parent and a lane commit as its second.
    fn candidate_now(&self) -> String {
        let base = self.integ();
        // A number in the message keeps two candidates of one run apart: the same tree, parent,
        // author and message within one second give the same commit.
        static CANDIDATES: AtomicUsize = AtomicUsize::new(0);
        let n = CANDIDATES.fetch_add(1, Ordering::SeqCst);
        let lane = commit_with(
            &self.project,
            &self.head,
            &[&self.head],
            &format!("the lane head {n}\n\nMoai-Session: {S_A}:{WORKTREE_KEY}"),
        );
        commit_with(
            &self.project,
            &base,
            &[&base, &lane],
            "merge the lane head on the tip",
        )
    }

    fn integ(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/integ"])
    }

    /// One independent tier 0 PASS of `head`, written as `card verdict` writes it.
    fn pass_of(&self, card: &str, head: &str) {
        let base = git(&self.project, &["rev-parse", &format!("{head}^1")]);
        let payload = json!({
            "head": head, "base": base, "verdict": "pass", "tier": 0,
            "evidence": "the fixture's evidence", "receipt": null, "reviewer": S_AUDITOR,
        });
        self.verdict_row(card, head, &payload, "test-verdict");
    }

    /// The PASS for a head that changes code: judged at tier 1, so it cites a green receipt.
    fn pass_of_code(&self, card: &str, head: &str) {
        let base = git(&self.project, &["rev-parse", &format!("{head}^1")]);
        let payload = json!({
            "head": head, "base": base, "verdict": "pass", "tier": 1,
            "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "test", "exit": 0}]},
            "reviewer": S_AUDITOR,
        });
        self.verdict_row(card, head, &payload, "test-verdict-code");
    }

    fn verdict_row(&self, card: &str, head: &str, payload: &Value, key: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("{key}-{card}-{head}"),
                S_AUDITOR,
                number(card),
                payload.to_string()
            ],
        )
        .unwrap();
    }

    /// Sends the card to review as `S_A` and lands a candidate as the leader; returns the answer.
    fn land(&self, card: &str) -> Value {
        self.land_generation(card, "1")
    }

    /// The same for a card taken again: `generation` is the one its last `take` answered with.
    fn land_generation(&self, card: &str, generation: &str) -> Value {
        result(&self.card(Some(S_A), &["review", card, "--generation", generation]));
        let candidate = self.candidate_now();
        self.pass_of(card, &candidate);
        let got = result(&self.card(
            None,
            &[
                "land",
                card,
                "--head",
                &candidate,
                "--met",
                "1=the test",
                "--by",
                "leader",
            ],
        ));
        assert_eq!(got["closed"], json!(true), "{got}");
        got
    }

    /// `session-register --name leader --mode leader` as `S_A`: `card finish --by leader` is
    /// accepted only from the session of the registry's live leader entry
    /// (SPEC-20261217-session-registry-cleanup REQ-1), and a finish inside the holder's lease
    /// needs the holder's own session, so the holder is also the registered leader here.
    ///
    /// A registration is accepted only on the integration branch and from a session that holds no
    /// card (SPEC-20270101-leader-contract REQ-2), so HEAD names `integ` and the holder is set
    /// aside while `S_A` registers; both are restored before the finish.
    fn register_leader(&self) {
        let path = ledger::ledger_path(self.home.path(), "demo").unwrap();
        let pass = |from: &str, to: &str| {
            let conn = Connection::open(&path).unwrap();
            let sql = "UPDATE reservation SET holder = ?2 WHERE holder = ?1";
            conn.execute(sql, [from, to]).unwrap();
        };
        let head = git(&self.project, &["symbolic-ref", "HEAD"]);
        git(&self.project, &["symbolic-ref", "HEAD", "refs/heads/integ"]);
        pass(S_A, "set-aside");
        let out = self.run(
            Some(S_A),
            &[
                "session-register",
                self.p.as_str(),
                "--name",
                "leader",
                "--mode",
                "leader",
            ],
        );
        pass("set-aside", S_A);
        git(&self.project, &["symbolic-ref", "HEAD", head.trim()]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// `card finish` as the holder, who is also the registered leader, on the card's change.
    fn finish(&self, card: &str) -> Value {
        self.pass_of_code(card, &self.head);
        self.register_leader();
        result(&self.card(
            Some(S_A),
            &[
                "finish",
                card,
                "--head",
                &self.head,
                "--met",
                "1=the test",
                "--by",
                "leader",
            ],
        ))
    }

    /// `card review`, `card landed`, `card criterion` and `card done`, as the holder.
    fn done(&self, card: &str) -> Value {
        result(&self.card(Some(S_A), &["review", card, "--generation", "1"]));
        result(&self.card(
            Some(S_A),
            &["landed", card, "--head", &self.head, "--by", "leader"],
        ));
        result(&self.card(
            Some(S_A),
            &[
                "criterion",
                card,
                "1",
                "--generation",
                "1",
                "--met",
                "--evidence",
                "the test",
            ],
        ));
        result(&self.card(Some(S_A), &["done", card, "--generation", "1"]))
    }

    fn close(&self, card: &str, how: Close) -> Value {
        match how {
            Close::Land => self.land(card),
            Close::Finish => self.finish(card),
            Close::Done => self.done(card),
        }
    }

    /// The payloads of one kind of event of a card, oldest first.
    fn payloads(&self, card: &str, kind: &str) -> Vec<Value> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare("SELECT payload FROM event WHERE card_id = ?1 AND kind = ?2 ORDER BY event_id")
            .unwrap();
        st.query_map(rusqlite::params![number(card), kind], |r| {
            r.get::<_, String>(0)
        })
        .unwrap()
        .map(|p| serde_json::from_str(&p.unwrap()).unwrap())
        .collect()
    }

    fn steps(&self, card: &str) -> Vec<Value> {
        self.payloads(card, "cleanup.step")
    }

    fn state(&self, card: &str) -> String {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [number(card)],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// Ignores `target/` in every worktree of the project (the common exclude file), so build
    /// output and moai evidence under `target/` are ignored files and not untracked ones.
    fn ignore_target(&self) {
        fs::write(self.project.join(".git/info/exclude"), "target/\n").unwrap();
    }

    /// A worktree of the place that the sweep may trim: merged into the tip, clean, with a commit
    /// of its own, a cargo build folder (`target/debug/.cargo-lock`), and next to it files the
    /// sweep must keep (`target/tmp`, a note in `target/`). Nobody reserves it.
    fn sweep_worktree(&self, name: &str) -> (PathBuf, String) {
        let (wt, branch) = self.kit(name);
        put(&wt.join(format!("{name}.txt")), "work\n");
        git(&wt, &["add", &format!("{name}.txt")]);
        git(&wt, &["commit", "-q", "-m", name]);
        let wt_head = git(&wt, &["rev-parse", "HEAD"]);
        let tip = self.integ();
        let taken = commit_with(
            &self.project,
            &tip,
            &[&tip, &wt_head],
            "integration takes the sweep worktree",
        );
        git(&self.project, &["update-ref", "refs/heads/integ", &taken]);
        put(&wt.join("target/debug/.cargo-lock"), "");
        put(&wt.join("target/debug/artifact.o"), "built\n");
        put(&wt.join("target/tmp/keep-tmp.txt"), "tmp\n");
        put(&wt.join("target/keep-note.txt"), "a note of mine\n");
        (wt, branch)
    }

    /// `card verdict` (PASS, tier 0) by an auditor that never held `card`, naming `wt` as the
    /// audit worktree; the card was sent to review by its holder first.
    fn verdict(&self, card: &str, wt: &Path) -> Value {
        self.verdict_with(card, wt, false)
    }

    /// The same, and when `end_reservation` the card's reservation has ended before the verdict
    /// (nothing reserves the worktree any more).
    fn verdict_with(&self, card: &str, wt: &Path, end_reservation: bool) -> Value {
        result(&self.card(Some(S_A), &["review", card, "--generation", "1"]));
        if end_reservation {
            let conn =
                Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
            conn.execute(
                "UPDATE reservation SET status = 'released' WHERE card_id = ?1",
                rusqlite::params![number(card)],
            )
            .unwrap();
        }
        let base = git(&self.project, &["rev-parse", &format!("{}^1", self.head)]);
        result(&self.card(
            Some(S_AUDITOR),
            &[
                "verdict",
                card,
                "--head",
                &self.head,
                "--base",
                &base,
                "--verdict",
                "pass",
                "--tier",
                "0",
                "--evidence",
                "read the diff",
                "--worktree",
                wt.to_str().unwrap(),
            ],
        ))
    }

    /// The folder and branch of `k` still stand, no step removed anything, and `reason` is among
    /// what the cleanup said for the worktree.
    fn assert_kept(&self, got: &Value, k: &Kit, reason: &str) {
        assert!(k.wt.is_dir(), "the worktree folder is gone: {got}");
        assert!(
            self.registered(&k.wt),
            "git no longer lists the worktree: {got}"
        );
        assert!(self.has_branch(&k.branch), "the branch is gone: {got}");
        let acted = self
            .steps(&k.card)
            .iter()
            .any(|s| s["status"] == json!("removed") || s["status"] == json!("deleted"));
        assert!(!acted, "a step removed something: {got}");
        let text = why(got, &k.card);
        println!("{reason}: {text}");
        assert!(
            text.contains(reason),
            "the reason `{reason}` is missing from `{text}`: {got}"
        );
    }

    /// The worktree and its branch are gone, and the request says so.
    fn assert_removed(&self, got: &Value, k: &Kit) {
        let entry = outbox(got, &k.card);
        assert_eq!(entry["worktrees"][0]["status"], json!("removed"), "{got}");
        assert_eq!(entry["branches"][0]["status"], json!("deleted"), "{got}");
        assert!(!k.wt.exists(), "the worktree folder is still there: {got}");
        assert!(!self.registered(&k.wt), "git still lists it: {got}");
        assert!(!self.has_branch(&k.branch), "the branch is still there");
    }
}

// ---- AC-1: the removal inside `card land` -----------------------------------------------------

/// AC-1: a clean, merged worktree directly in the place whose reservation names its path and its
/// branch is removed inside `card land`, and its merged branch goes after it; another lane's
/// worktree and branch stay.
#[test]
fn a_clean_merged_kit_made_worktree_is_removed_inside_card_land() {
    let w = World::new();
    let k = w.kit_card("ann-c9");
    let (other, other_branch) = w.kit("bob-c1");
    let _held = w.card_in("apps/bob/", &other, Some(other_branch.as_str()), &["two"]);
    let got = w.land(&k.card);
    let first = &got["cleanup"]["worktrees"][0];
    println!("cleanup.worktrees[0]: {first}");
    assert_eq!(first["status"], json!("removed"), "{got}");
    assert_eq!(
        first["path"],
        json!(format!("{}/ann-c9", worktree_slot::SLOT_DIR)),
        "{got}"
    );
    assert!(!k.wt.exists(), "the folder is still there: {got}");
    assert!(!w.registered(&k.wt), "git still lists the worktree: {got}");
    assert!(!w.has_branch(&k.branch), "the merged branch is still there");
    assert_eq!(outbox(&got, &k.card)["status"], json!("settled"), "{got}");
    // Another lane's worktree and branch are not this card's and stay.
    assert!(other.is_dir() && w.registered(&other));
    assert!(w.has_branch(&other_branch));
}

// ---- AC-3: `card finish` and `card done` -------------------------------------------------------

#[test]
fn finish_and_done_finish_removes_the_worktree_and_the_branch() {
    let w = World::new();
    let k = w.kit_card("fin-a");
    let (other, other_branch) = w.kit("fin-other");
    let _held = w.card_in(
        "apps/fin-other/",
        &other,
        Some(other_branch.as_str()),
        &["two"],
    );
    let got = w.finish(&k.card);
    assert_eq!(got["closed"], json!(true), "{got}");
    w.assert_removed(&got, &k);
    assert!(other.is_dir() && w.registered(&other), "{got}");
    assert!(w.has_branch(&other_branch));
}

#[test]
fn finish_and_done_done_removes_the_worktree_and_the_branch() {
    let w = World::new();
    let k = w.kit_card("don-a");
    let (other, other_branch) = w.kit("don-other");
    let _held = w.card_in(
        "apps/don-other/",
        &other,
        Some(other_branch.as_str()),
        &["two"],
    );
    let got = w.done(&k.card);
    assert_eq!(got["state"], json!("done"), "{got}");
    w.assert_removed(&got, &k);
    assert!(other.is_dir() && w.registered(&other), "{got}");
    assert!(w.has_branch(&other_branch));
}

#[test]
fn finish_and_done_finish_keeps_a_worktree_with_a_tracked_change() {
    let w = World::new();
    let k = w.kit_card("fin-dirty");
    put(&k.wt.join("a.txt"), "changed\n");
    let got = w.finish(&k.card);
    assert_eq!(got["closed"], json!(true), "{got}");
    w.assert_kept(&got, &k, "tracked_changes");
}

#[test]
fn finish_and_done_done_keeps_a_worktree_with_a_tracked_change() {
    let w = World::new();
    let k = w.kit_card("don-dirty");
    put(&k.wt.join("a.txt"), "changed\n");
    let got = w.done(&k.card);
    assert_eq!(got["state"], json!("done"), "{got}");
    w.assert_kept(&got, &k, "tracked_changes");
}

// ---- AC-4: what stays, with the reason --------------------------------------------------------

#[test]
fn kept_a_dirty_tracked_file() {
    let w = World::new();
    let k = w.kit_card("dirty-one");
    put(&k.wt.join("a.txt"), "changed\n");
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "tracked_changes");
    assert_eq!(fs::read_to_string(k.wt.join("a.txt")).unwrap(), "changed\n");
}

#[test]
fn kept_an_untracked_user_file() {
    let w = World::new();
    let k = w.kit_card("untracked-one");
    put(&k.wt.join("notes.txt"), "work in progress\n");
    let got = w.land(&k.card);
    assert!(k.wt.join("notes.txt").is_file(), "the user file is gone");
    w.assert_kept(&got, &k, "untracked_files");
}

/// SPEC-20261231-landing-cleanup-same-rules REQ-1: only a worktree the closing card proves
/// kit-made is judged with the disposable table. A direct child of the place whose reservation
/// names no branch proves nothing: the table-listed file stays, as does the worktree.
#[test]
fn kept_an_ignored_file_when_the_worktree_is_unproven() {
    let w = World::new();
    let at = w.place("unproven-one");
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    let branch = "lane/unproven-one";
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            branch,
            at.to_str().unwrap(),
            &w.head,
        ],
    );
    // The reservation names the folder but no branch: no pair proves kit-made.
    let card = w.card_in("apps/unproven-one/", &at, None, &["one"]);
    fs::write(w.project.join(".git/info/exclude"), "CLAUDE.local.md\n").unwrap();
    put(&at.join("CLAUDE.local.md"), "my notes\n");
    let k = Kit {
        wt: at,
        branch: branch.to_string(),
        card,
    };
    let got = w.land(&k.card);
    assert!(
        k.wt.join("CLAUDE.local.md").is_file(),
        "the ignored file is gone: {got}"
    );
    w.assert_kept(&got, &k, "not_kit_made");
}

#[test]
fn kept_an_unmerged_head() {
    let w = World::new();
    let k = w.kit_card("unmerged-one");
    put(&k.wt.join("own.txt"), "my commit\n");
    git(&k.wt, &["add", "own.txt"]);
    git(&k.wt, &["commit", "-q", "-m", "a commit the tip lacks"]);
    let own = git(&k.wt, &["rev-parse", "HEAD"]);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "not_merged");
    assert_eq!(git(&k.wt, &["rev-parse", "HEAD"]), own);
}

#[test]
fn kept_another_cards_live_reservation_by_path() {
    let w = World::new();
    let k = w.kit_card("claimed-path");
    // Another open card reserves the same folder (no branch named).
    let claimer = w.card_in("apps/claimer-path/", &k.wt, None, &["held"]);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "live_claim");
    assert_ne!(w.state(&claimer), "done");
}

#[test]
fn kept_another_cards_live_reservation_by_branch() {
    let w = World::new();
    let k = w.kit_card("claimed-branch");
    // Another open card reserves another folder on the same branch.
    let elsewhere = w.detached_outside("claimer-branch-wt");
    let claimer = w.card_in(
        "apps/claimer-branch/",
        &elsewhere,
        Some(k.branch.as_str()),
        &["held"],
    );
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "live_claim");
    assert_ne!(w.state(&claimer), "done");
    assert!(elsewhere.is_dir() && w.registered(&elsewhere));
}

/// A worktree the landed card itself still reserves: the card is closed but its reservation is
/// active again, so the retry of the request finds a claim and keeps the worktree.
#[test]
fn kept_a_worktree_still_reserved_by_the_landed_card() {
    let w = World::new();
    let k = w.kit_card("reserved-self");
    let next = w.kit_card("reserved-next");
    // The first landing is held up by a process, so the request stays pending.
    w.table(&format!("cwd {}\n", k.wt.display()));
    let first = w.land(&k.card);
    assert_eq!(
        outbox(&first, &k.card)["status"],
        json!("pending"),
        "{first}"
    );
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{first}");
    // The process is gone, but the landed card reserves the folder again.
    w.reserve_again(&k.card);
    w.no_table();
    let got = w.land(&next.card);
    let older = entry(&got["cleanup_outbox"], &k.card);
    println!("the retry of the older request: {older}");
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
    assert!(w.has_branch(&k.branch), "{got}");
    let text = format!(
        "{} {}",
        older["worktrees"][0]["reasons"], older["worktrees"][0]["detail"]
    );
    assert!(text.contains("live_claim"), "{text}: {got}");
}

#[test]
fn kept_a_file_held_open() {
    let w = World::new();
    let k = w.kit_card("open-file");
    w.table(&format!("open {}\n", k.wt.join("a.txt").display()));
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "file_open_in_use");
}

#[test]
fn kept_a_process_working_inside() {
    let w = World::new();
    let k = w.kit_card("busy-cwd");
    w.table(&format!("cwd {}\n", k.wt.display()));
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "process_in_use");
}

#[test]
fn kept_a_nested_worktree() {
    let w = World::new();
    let k = w.kit_card("nest-outer");
    let inner = k.wt.join("inner");
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            inner.to_str().unwrap(),
            &w.head,
        ],
    );
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "nested_worktree");
    assert!(inner.is_dir() && w.registered(&inner), "{got}");
}

/// A link at the worktree path is never followed: the folder behind it and its files stay, the
/// link stays, and so does the card's branch.
#[test]
fn kept_a_link_at_the_worktree_path() {
    let w = World::new();
    let precious = w.outside("precious");
    put(&precious.join("keep.txt"), "not a worktree\n");
    let link = w.place("link-wt");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&precious, &link).unwrap();
    let branch = "lane/link-wt".to_string();
    w.branch_at_head(&branch);
    let card = w.card_in("apps/link-wt/", &link, Some(branch.as_str()), &["one"]);
    let got = w.land(&card);
    let entry = outbox(&got, &card);
    println!("link entry: {entry}");
    assert!(precious.join("keep.txt").is_file(), "{got}");
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link was replaced or removed: {got}"
    );
    assert!(w.has_branch(&branch), "{got}");
    assert_eq!(entry["worktrees"][0]["status"], json!("kept"), "{got}");
    assert!(
        entry["worktrees"][0]["reasons"]
            .to_string()
            .contains("link_path"),
        "{got}"
    );
}

#[test]
fn kept_a_fixed_slot() {
    let w = World::new();
    let slot = worktree_slot::SLOTS[0];
    let k = w.kit_card(slot);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "fixed_slot");
}

/// A plain folder at the reserved path that git does not list is no worktree: it is named in
/// `not_a_worktree` and nothing in it is touched.
#[test]
fn kept_an_unregistered_folder() {
    let w = World::new();
    let plain = w.place("plain-dir");
    put(&plain.join("mine.txt"), "my file\n");
    let branch = "lane/plain-dir".to_string();
    w.branch_at_head(&branch);
    let card = w.card_in("apps/plain-dir/", &plain, Some(branch.as_str()), &["one"]);
    let before = listing(&plain);
    let got = w.land(&card);
    let c = cleaned(&got, &card);
    println!(
        "not_a_worktree: {}; the branch afterwards: {}",
        c["not_a_worktree"],
        w.has_branch(&branch)
    );
    assert!(plain.is_dir(), "{got}");
    assert_eq!(listing(&plain), before, "the folder changed: {got}");
    assert!(
        c["not_a_worktree"].to_string().contains("plain-dir"),
        "{got}"
    );
}

/// A worktree another open card reserves is not this card's: it stays untouched while this card's
/// own worktree goes.
#[test]
fn kept_a_worktree_of_another_card() {
    let w = World::new();
    let mine = w.kit_card("mine-one");
    let theirs = w.kit_card("theirs-one");
    let before = listing(&theirs.wt);
    let head = git(&theirs.wt, &["rev-parse", "HEAD"]);
    let got = w.land(&mine.card);
    w.assert_removed(&got, &mine);
    assert!(theirs.wt.is_dir() && w.registered(&theirs.wt), "{got}");
    assert!(w.has_branch(&theirs.branch), "{got}");
    assert_eq!(git(&theirs.wt, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        listing(&theirs.wt),
        before,
        "the other card's worktree changed"
    );
    assert_ne!(w.state(&theirs.card), "done");
}

/// A worktree of the place that no reservation names is nobody's to remove here.
#[test]
fn kept_a_worktree_no_reservation_names() {
    let w = World::new();
    let mine = w.kit_card("named-one");
    let (orphan, orphan_branch) = w.kit("orphan-one");
    let before = listing(&orphan);
    let got = w.land(&mine.card);
    w.assert_removed(&got, &mine);
    assert!(orphan.is_dir() && w.registered(&orphan), "{got}");
    assert!(w.has_branch(&orphan_branch), "{got}");
    assert_eq!(listing(&orphan), before, "the unnamed worktree changed");
}

/// The reservation names a branch, but another branch is checked out in the folder: nothing proves
/// the lane worked on the reserved branch there.
#[test]
fn kept_a_worktree_on_another_branch() {
    let w = World::new();
    let at = w.place("other-branch");
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "lane/checked-out-here",
            at.to_str().unwrap(),
            &w.head,
        ],
    );
    let reserved = "lane/reserved-not-here".to_string();
    w.branch_at_head(&reserved);
    let card = w.card_in("apps/other-branch/", &at, Some(reserved.as_str()), &["one"]);
    let k = Kit {
        wt: at,
        branch: reserved,
        card,
    };
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "not_kit_made");
    assert!(w.has_branch("lane/checked-out-here"), "{got}");
}

#[test]
fn kept_a_detached_head() {
    let w = World::new();
    let at = w.place("detached-one");
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            at.to_str().unwrap(),
            &w.head,
        ],
    );
    let reserved = "lane/detached-one".to_string();
    w.branch_at_head(&reserved);
    let card = w.card_in("apps/detached-one/", &at, Some(reserved.as_str()), &["one"]);
    let k = Kit {
        wt: at,
        branch: reserved,
        card,
    };
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "not_kit_made");
}

#[test]
fn kept_when_the_landing_runs_inside_it() {
    let w = World::new();
    let k = w.kit_card("inside-one");
    w.run_in(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "current_directory");
}

/// An install folder (`node_modules`) keeps the worktree whatever its files are.
#[test]
fn kept_an_install_folder() {
    let w = World::new();
    let k = w.kit_card("install-one");
    fs::create_dir_all(k.wt.join("node_modules")).unwrap();
    let got = w.land(&k.card);
    assert!(k.wt.join("node_modules").is_dir(), "{got}");
    w.assert_kept(&got, &k, "install_folder");
}

#[test]
fn kept_a_locked_worktree() {
    let w = World::new();
    let k = w.kit_card("locked-one");
    git(
        &w.project,
        &[
            "worktree",
            "lock",
            "--reason",
            "fixture lock",
            k.wt.to_str().unwrap(),
        ],
    );
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "locked");
}

/// A deeper path of the place (a folder inside a folder of the place) is no direct child.
#[test]
fn kept_a_deeper_path_of_the_place() {
    let w = World::new();
    let at = w.place("group-one").join("deep-wt");
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    let branch = "lane/deep-wt".to_string();
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            &branch,
            at.to_str().unwrap(),
            &w.head,
        ],
    );
    let card = w.card_in("apps/deep-wt/", &at, Some(branch.as_str()), &["one"]);
    let k = Kit {
        wt: at,
        branch,
        card,
    };
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "preserved_location");
}

/// A relative reserved path is read against the primary checkout, never against the folder the
/// command runs in: the reservation names `rel-kit`, which is no folder of the project, while a
/// kit-made worktree of that name sits in the folder the command runs in. That worktree is not
/// the card's, so it stays.
#[test]
fn kept_a_worktree_the_card_named_relative() {
    let w = World::new();
    let k = w.kit_card("rel-kit");
    w.record_relative_worktree(&k.card, "rel-kit");
    w.run_in(&w.project.join(worktree_slot::SLOT_DIR));
    let got = w.land(&k.card);
    let entry = outbox(&got, &k.card);
    println!("relative entry: {entry}");
    assert!(
        k.wt.is_dir() && w.registered(&k.wt),
        "a worktree found through the folder of the run was removed: {got}"
    );
    assert!(w.has_branch(&k.branch), "{got}");
    assert_eq!(entry["worktrees"][0]["status"], json!("absent"), "{got}");
}

// ---- AC-5: a fact that cannot be read keeps the worktree ---------------------------------------

#[test]
fn kept_when_the_process_table_cannot_be_read() {
    let w = World::new();
    let k = w.kit_card("table-gone");
    w.missing_table();
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "process_check_unavailable");
}

/// A listing program that never answers: the check stops it at its limit and keeps the worktree.
/// A system that reads `/proc` never calls `lsof`, so the fixture has nothing to hang there.
#[test]
fn kept_when_lsof_hangs() {
    if Path::new("/proc/self/fd").exists() {
        println!("not run: this system reads /proc and never calls lsof");
        return;
    }
    let w = World::new();
    let stub = hung_lsof();
    w.use_hung_lsof(stub.path());
    let k = w.kit_card("lsof-hangs");
    let started = Instant::now();
    let got = w.land(&k.card);
    let took = started.elapsed();
    println!("the landing took {took:?} with an lsof that never answers");
    w.assert_kept(&got, &k, "process_check_unavailable");
    assert!(
        took < Duration::from_secs(90),
        "the run waited on lsof: {took:?}"
    );
}

/// The landing opens the ledger itself, so a ledger it cannot read cannot be arranged under a
/// running landing; the facts it hands the plan are read here through the library functions the
/// binary calls (`worktree_gc::plan_settled` and `worktree_cleanup::run`). With the ledger
/// unreadable no claim can be ruled out, so the worktree is kept and the cleanup removes nothing.
#[test]
fn kept_when_the_ledger_cannot_be_read() {
    let w = World::new();
    let k = w.kit_card("ledger-gone");
    fs::write(
        ledger::ledger_path(w.home.path(), "demo").unwrap(),
        b"this is not a database",
    )
    .unwrap();
    let pace = Pace {
        only: vec![k.wt.clone()],
        ..Pace::default()
    };
    let plan = plan_of(
        &w,
        &pace,
        std::slice::from_ref(&k.wt),
        Duration::from_millis(worktree_gc::DEFAULT_BUDGET_MS),
    );
    let c = candidate(&plan, "ledger-gone");
    println!("candidate with an unreadable ledger: {c}");
    assert_eq!(c["action"], json!("skip"), "{c}");
    assert!(
        c["reasons"].to_string().contains("claim_check_unavailable"),
        "{c}"
    );
    let answer = worktree_cleanup::run(
        &w.project,
        w.home.path(),
        &worktree_cleanup::Request {
            card_id: number(&k.card),
            integration_ref: "refs/heads/integ",
            trigger: worktree_cleanup::Trigger::Landing,
        },
    );
    println!("the cleanup answer: {answer}");
    assert!(answer["error"].is_string(), "{answer}");
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{answer}");
    assert!(w.has_branch(&k.branch), "{answer}");
}

/// The time budget is fixed inside the landing, so a spent budget is read through the library
/// plan with a budget of zero: no fact is read, the worktree is kept as `budget_spent`.
#[test]
fn kept_when_the_census_budget_is_spent() {
    let w = World::new();
    let k = w.kit_card("budget-gone");
    let pace = Pace {
        only: vec![k.wt.clone()],
        ..Pace::default()
    };
    let plan = plan_of(&w, &pace, std::slice::from_ref(&k.wt), Duration::ZERO);
    let c = candidate(&plan, "budget-gone");
    println!("candidate with a spent budget: {c}");
    assert_eq!(c["action"], json!("skip"), "{c}");
    assert!(c["reasons"].to_string().contains("budget_spent"), "{c}");
    assert!(k.wt.is_dir() && w.registered(&k.wt));
    assert!(w.has_branch(&k.branch));
}

fn plan_of(w: &World, pace: &Pace, settled: &[PathBuf], budget: Duration) -> Value {
    worktree_gc::plan_settled(
        &w.project,
        "refs/heads/integ",
        Duration::from_secs(worktree_gc::DEFAULT_RECENT_MINUTES * 60),
        budget,
        Some(w.now),
        false,
        pace,
        settled,
        Some(w.home.path()),
    )
    .unwrap()
}

/// A folder holding an `lsof` that hangs, for the PATH of the child.
fn hung_lsof() -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix("moai-test-lsof-")
        .tempdir()
        .unwrap();
    common::write_executable(&dir.path().join("lsof"), "#!/bin/sh\nexec sleep 30\n");
    dir
}

impl World {
    /// The next commands find the hung `lsof` first on PATH, read the real process table and stop
    /// an `lsof` after 300 ms.
    fn use_hung_lsof(&self, stub: &Path) {
        common::use_real_process_table();
        let git_dir = self.git_bin.parent().unwrap().display().to_string();
        self.set_env(
            "PATH",
            &format!("{}:{git_dir}:/usr/bin:/bin", stub.display()),
        );
        self.set_env("MOAI_TEST_LSOF_TIMEOUT_MS", "300");
    }
}

// ---- AC-7: the branch --------------------------------------------------------------------------

/// The branch goes only through the merged-only step, after the worktree is gone: the ledger's
/// steps list the worktree removal first.
#[test]
fn the_branch_is_deleted_only_after_the_worktree_is_gone() {
    let w = World::new();
    let k = w.kit_card("branch-after");
    let got = w.land(&k.card);
    w.assert_removed(&got, &k);
    let steps = w.steps(&k.card);
    println!("steps: {steps:?}");
    let at = |kind: &str, status: &str| {
        steps
            .iter()
            .position(|s| s["kind"] == json!(kind) && s["status"] == json!(status))
    };
    let worktree = at("worktree", "removed").expect("no worktree removal step");
    let branch = at("branch", "deleted").expect("no branch deletion step");
    assert!(worktree < branch, "{steps:?}");
}

/// The branch stays when its worktree stays, with the reason `worktree_kept`.
#[test]
fn the_branch_stays_when_the_worktree_stays() {
    let w = World::new();
    let k = w.kit_card("branch-stays");
    put(&k.wt.join("a.txt"), "changed\n");
    let got = w.land(&k.card);
    let entry = outbox(&got, &k.card);
    assert_eq!(entry["branches"][0]["status"], json!("kept"), "{got}");
    assert!(
        entry["branches"][0]["reasons"]
            .to_string()
            .contains("worktree_kept"),
        "{got}"
    );
    assert!(w.has_branch(&k.branch) && k.wt.is_dir());
}

/// A branch another worktree checks out after the worktree step is kept and reported, and that
/// worktree is not touched; the card's own worktree stays removed.
#[test]
fn the_branch_checked_out_after_the_worktree_step_is_kept() {
    let w = World::new();
    let k = w.kit_card("branch-race");
    // A process holds the first run back, so the request stays pending for the executor below.
    w.table(&format!("cwd {}\n", k.wt.display()));
    let first = w.land(&k.card);
    assert_eq!(
        outbox(&first, &k.card)["status"],
        json!("pending"),
        "{first}"
    );
    assert!(k.wt.is_dir(), "{first}");
    w.write_profile();
    let taker = w.outside("branch-race-taker");
    let take = || {
        git(
            &w.project,
            &["worktree", "add", "-q", taker.to_str().unwrap(), &k.branch],
        );
    };
    let got = cleanup::run_pending(
        &w.project,
        w.home.path(),
        S_EXEC,
        &Options {
            before_branch: Some(&take),
            ..Options::default()
        },
    );
    let e = entry(&got, &k.card);
    println!("the retry: {e}");
    assert_eq!(e["branches"][0]["status"], json!("kept"), "{got}");
    assert!(
        e["branches"][0]["reasons"]
            .to_string()
            .contains("checked_out"),
        "{got}"
    );
    assert!(
        !k.wt.exists(),
        "the card's own worktree stays removed: {got}"
    );
    assert!(w.has_branch(&k.branch));
    assert!(taker.is_dir() && w.registered(&taker));
}

// ---- AC-8: the sweep and the verdict ----------------------------------------------------------

/// The sweep frees the cargo build folders of a worktree of the place and nothing else of
/// `target/`, nor any file of the worktree.
#[test]
fn the_sweep_frees_only_cargo_build_folders_and_keeps_the_rest_of_target() {
    let w = World::new();
    let (sw, _branch) = w.sweep_worktree("sweep-one");
    let k = w.kit_card("sweep-main");
    let got = w.land(&k.card);
    let sweep = cleaned(&got, &k.card)["sweep"].clone();
    println!("sweep: {sweep}");
    assert!(
        !sw.join("target/debug").exists(),
        "the build folder stayed: {got}"
    );
    assert!(
        sw.join("target/tmp/keep-tmp.txt").is_file(),
        "target/tmp went"
    );
    assert!(
        sw.join("target/keep-note.txt").is_file(),
        "a note of target/ went"
    );
    assert!(
        sw.join("sweep-one.txt").is_file(),
        "a file of the worktree went"
    );
    assert!(w.registered(&sw), "the sweep removed a worktree");
    let r = row(&sweep, "sweep-one").unwrap_or_else(|| panic!("no sweep row: {sweep}"));
    assert_eq!(r["status"], json!("trimmed"), "{sweep}");
}

/// A worktree an open card names by path is skipped by the sweep even when that reservation has
/// ended. The reservation names no branch, so only the path can hold the sweep back.
#[test]
fn the_sweep_skips_a_worktree_an_open_card_names_by_path() {
    let w = World::new();
    let (sw, _sw_branch) = w.sweep_worktree("sweep-named-path");
    let open = w.card_in("apps/sweep-named-path/", &sw, None, &["one"]);
    w.release(&open);
    let k = w.kit_card("sweep-path-main");
    let got = w.land(&k.card);
    let sweep = cleaned(&got, &k.card)["sweep"].clone();
    println!("sweep: {sweep}");
    assert!(
        sw.join("target/debug/artifact.o").is_file(),
        "the sweep freed it: {got}"
    );
    assert!(sweep.to_string().contains("open_card"), "{sweep}");
    assert_ne!(w.state(&open), "done");
}

/// The same by branch: the open card's reservation names another folder but this branch.
#[test]
fn the_sweep_skips_a_worktree_an_open_card_names_by_branch() {
    let w = World::new();
    let (sw, sw_branch) = w.sweep_worktree("sweep-named-branch");
    let elsewhere = w.detached_outside("sweep-branch-wt");
    let open = w.card_in(
        "apps/sweep-named-branch/",
        &elsewhere,
        Some(sw_branch.as_str()),
        &["one"],
    );
    w.release(&open);
    let k = w.kit_card("sweep-branch-main");
    let got = w.land(&k.card);
    let sweep = cleaned(&got, &k.card)["sweep"].clone();
    println!("sweep: {sweep}");
    assert!(
        sw.join("target/debug/artifact.o").is_file(),
        "the sweep freed it: {got}"
    );
    assert!(sweep.to_string().contains("open_card"), "{sweep}");
}

/// Sets every time the change age of `wt` is read from to two days ago, so a sweep that reads
/// the real clock does not keep the worktree as recently changed. The plan's git runs take no
/// optional lock, so they do not rewrite the index afterwards.
fn age(wt: &Path) {
    let at = std::time::SystemTime::now() - Duration::from_secs(2 * 86_400);
    let gitdir = PathBuf::from(git(wt, &["rev-parse", "--absolute-git-dir"]));
    for p in [
        gitdir.join("index"),
        gitdir.join("HEAD"),
        gitdir.join("logs/HEAD"),
        wt.to_path_buf(),
        wt.join("target"),
        wt.join("target/debug"),
        wt.join("target/tmp"),
    ] {
        fs::File::open(&p).unwrap().set_modified(at).unwrap();
    }
}

/// REQ-11 with a fact that cannot be read: the names of the open cards come from a join with the
/// `card` table. With that table gone only this read fails (the reservation rows, which hold the
/// claims, still answer), so no worktree is known to be free of an open card and the sweep trims
/// nothing. The worktree here is one an open card names with an ended reservation: the claims do
/// not hold it, only the open-card names do.
#[test]
fn the_sweep_trims_nothing_when_the_open_card_names_cannot_be_read() {
    let w = World::new();
    let (sw, _branch) = w.sweep_worktree("sweep-unread");
    let open = w.card_in("apps/sweep-unread/", &sw, None, &["one"]);
    w.release(&open);
    let k = w.kit_card("sweep-unread-main");
    age(&sw);
    // Without the guard this worktree is one the sweep would trim.
    let pace = Pace {
        trim_place: true,
        claude_place_only: true,
        ..Pace::default()
    };
    let budget = Duration::from_millis(worktree_gc::DEFAULT_BUDGET_MS);
    let plan = plan_of(&w, &pace, &[], budget);
    let c = candidate(&plan, "sweep-unread");
    assert_eq!(c["action"], json!("trim"), "the precondition failed: {c}");

    let conn = Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=off; DROP TABLE card;")
        .unwrap();
    drop(conn);
    let answer = worktree_cleanup::run(
        &w.project,
        w.home.path(),
        &worktree_cleanup::Request {
            card_id: number(&k.card),
            integration_ref: "refs/heads/integ",
            trigger: worktree_cleanup::Trigger::Verdict,
        },
    );
    println!("the cleanup answer: {answer}");
    assert!(
        sw.join("target/debug/artifact.o").is_file(),
        "the sweep freed it: {answer}"
    );
    assert_eq!(answer["sweep"]["worktrees"], json!([]), "{answer}");
    assert_eq!(answer["sweep"]["trim_files"], json!(0), "{answer}");
    assert!(
        answer["sweep"]["error"]
            .as_str()
            .is_some_and(|e| e.contains("card")),
        "{answer}"
    );
    assert_eq!(answer["error"], json!(null), "{answer}");
}

/// SPEC-20261218-cleanup-sizing REQ-2: the run's one sweep never fails the run. With the `card`
/// table gone only the open-card names cannot be read, so the block carries the error and trims
/// nothing, and the own-card answer of `run_without_sweep` (which has no sweep key) is not
/// touched by it.
#[test]
fn a_failed_sweep_leaves_the_own_card_results() {
    let w = World::new();
    let (sw, _branch) = w.sweep_worktree("sweep-run-unread");
    let k = w.kit_card("sweep-run-unread-main");
    age(&sw);
    w.write_profile();
    let request = worktree_cleanup::Request {
        card_id: number(&k.card),
        integration_ref: "refs/heads/integ",
        trigger: worktree_cleanup::Trigger::Verdict,
    };
    let own = worktree_cleanup::run_without_sweep(&w.project, w.home.path(), &request);
    assert_eq!(own["sweep"], json!(null), "{own}");
    assert_eq!(own["error"], json!(null), "{own}");
    let conn = Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=off; DROP TABLE card;")
        .unwrap();
    let sweep = worktree_cleanup::sweep_run(
        &w.project,
        w.home.path(),
        &conn,
        "refs/heads/integ",
        &[number(&k.card)],
    );
    println!("the sweep: {sweep}");
    assert_eq!(sweep["worktrees"], json!([]), "{sweep}");
    assert_eq!(sweep["trim_files"], json!(0), "{sweep}");
    assert!(
        sweep["error"].as_str().is_some_and(|e| e.contains("card")),
        "{sweep}"
    );
    assert!(
        sw.join("target/debug/artifact.o").is_file(),
        "the sweep freed it: {sweep}"
    );
}

/// REQ-3: the cards whose requests a run took are left out of the sweep's open-card guard, so a
/// worktree one of them still names is the sweep's to trim; without them in the list the same
/// worktree is held back by that open card.
#[test]
fn the_sweep_leaves_the_run_cards_out_of_the_open_guard() {
    let w = World::new();
    let (sw, _branch) = w.sweep_worktree("sweep-run-card");
    let named = w.card_in("apps/sweep-run-card/", &sw, None, &["one"]);
    w.release(&named);
    age(&sw);
    w.write_profile();
    let conn = Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    let held =
        worktree_cleanup::sweep_run(&w.project, w.home.path(), &conn, "refs/heads/integ", &[]);
    println!("held: {held}");
    assert!(held.to_string().contains("open_card"), "{held}");
    assert!(
        sw.join("target/debug/artifact.o").is_file(),
        "the open card did not hold it back: {held}"
    );
    let freed = worktree_cleanup::sweep_run(
        &w.project,
        w.home.path(),
        &conn,
        "refs/heads/integ",
        &[number(&named)],
    );
    println!("freed: {freed}");
    let r = row(&freed, "sweep-run-card").unwrap_or_else(|| panic!("no sweep row: {freed}"));
    assert_eq!(r["status"], json!("trimmed"), "{freed}");
    assert!(
        !sw.join("target/debug").exists(),
        "the build folder stayed: {freed}"
    );
}

/// REQ-6: a worktree the plan keeps for a reason that does not depend on its size (a live claim of
/// a card) is not measured: its build folder holds bytes, yet its row says 0 bytes and 0 files,
/// while a trimmable sibling with the same content reports what it would free.
#[test]
fn a_skipped_worktree_is_not_measured() {
    let w = World::new();
    let (held, _b1) = w.sweep_worktree("measure-held");
    let (free, _b2) = w.sweep_worktree("measure-free");
    let claim = w.card_in("apps/measure-held/", &held, None, &["one"]);
    assert_ne!(w.state(&claim), "done");
    age(&held);
    age(&free);
    let pace = Pace {
        trim_place: true,
        claude_place_only: true,
        ..Pace::default()
    };
    let budget = Duration::from_millis(worktree_gc::DEFAULT_BUDGET_MS);
    let plan = plan_of(&w, &pace, &[], budget);
    let kept = candidate(&plan, "measure-held");
    assert_eq!(kept["action"], json!("skip"), "{kept}");
    assert!(
        kept["reasons"].to_string().contains("live_claim"),
        "the precondition failed: {kept}"
    );
    assert_eq!(kept["trim_bytes"], json!(0), "{kept}");
    assert_eq!(kept["trim_files"], json!(0), "{kept}");
    let trimmable = candidate(&plan, "measure-free");
    assert_eq!(trimmable["action"], json!("trim"), "{trimmable}");
    assert!(trimmable["trim_bytes"].as_u64().unwrap() > 0, "{trimmable}");
}

/// The verdict cleanup removes no worktree of the place, even a clean merged one a card
/// reserves and the verdict names as the audit worktree.
#[test]
fn a_verdict_removes_no_place_worktree() {
    let w = World::new();
    let k = w.kit_card("verdict-place");
    let got = w.verdict(&k.card, &k.wt);
    let c = &got["cleanup"];
    println!("verdict cleanup: {c}");
    assert_eq!(c["trigger"], json!("verdict"), "{got}");
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
    assert!(w.has_branch(&k.branch), "{got}");
    assert!(
        c["worktrees"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|r| r["status"] != json!("removed")),
        "{got}"
    );
}

/// The same with nothing else holding the worktree: the card's reservation ended before the
/// verdict, the change is merged, the worktree is clean and a reservation row names its path and
/// branch. A landing would remove it; the verdict still hands no pair and keeps it.
#[test]
fn a_verdict_keeps_a_worktree_a_landing_would_remove() {
    let w = World::new();
    let k = w.kit_card("verdict-free");
    let got = w.verdict_with(&k.card, &k.wt, true);
    let c = &got["cleanup"];
    println!("verdict cleanup: {c}");
    assert_eq!(c["trigger"], json!("verdict"), "{got}");
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
    assert!(w.has_branch(&k.branch), "{got}");
    assert!(
        c["worktrees"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|r| r["status"] != json!("removed")),
        "{got}"
    );
}

/// A worktree that only carries a reserved branch is not the reserved worktree: the card's first
/// reservation was path A on branch B, A moved on to another branch, B is now checked out in the
/// place worktree C, and the card's second reservation names C with a third branch. C's own pair
/// does not match its branch and B's pair does not match its path, so C stays, and so does A.
#[test]
fn kept_a_worktree_that_only_carries_a_reserved_branch() {
    let w = World::new();
    let k = w.kit_card("branch-only-a");
    git(&k.wt, &["switch", "-q", "-c", "lane/branch-only-moved"]);
    let c_path = w.place("branch-only-c");
    git(
        &w.project,
        &["worktree", "add", "-q", c_path.to_str().unwrap(), &k.branch],
    );
    let named = "lane/branch-only-named".to_string();
    w.branch_at_head(&named);
    w.release(&k.card);
    let taken = result(&w.card(
        Some(S_A),
        &[
            "take",
            &k.card,
            "--worktree",
            c_path.to_str().unwrap(),
            "--branch",
            &named,
        ],
    ));
    let generation = taken["generation"]
        .as_u64()
        .or_else(|| taken["reservation"]["generation"].as_u64())
        .unwrap_or_else(|| panic!("the take answered no generation: {taken}"))
        .to_string();
    let got = w.land_generation(&k.card, &generation);
    println!("branch-only land: {got}");
    assert!(c_path.is_dir() && w.registered(&c_path), "{got}");
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
    assert!(w.has_branch(&k.branch), "{got}");
}

/// The sweep after a verdict frees the same thing: cargo build folders only.
#[test]
fn the_sweep_after_a_verdict_frees_only_cargo_build_folders() {
    let w = World::new();
    let (sw, _branch) = w.sweep_worktree("sweep-verdict");
    let k = w.kit_card("verdict-sweep-main");
    let got = w.verdict(&k.card, &k.wt);
    let sweep = got["cleanup"]["sweep"].clone();
    println!("sweep: {sweep}");
    assert!(
        !sw.join("target/debug").exists(),
        "the build folder stayed: {got}"
    );
    assert!(sw.join("target/tmp/keep-tmp.txt").is_file());
    assert!(sw.join("target/keep-note.txt").is_file());
    assert!(sw.join("sweep-verdict.txt").is_file());
    assert!(w.registered(&sw));
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
}

// ---- AC-11: recognized moai evidence ------------------------------------------------------------

/// A proven worktree whose only leftover is one recognized evidence folder is removed after the
/// evidence moved to the reports folder of the temporary HOME.
#[test]
fn evidence_only_worktree_is_removed_after_the_evidence_moves_to_the_reports_folder() {
    let w = World::new();
    w.ignore_target();
    let k = w.kit_card("evidence-one");
    let body = "{\"schema_version\":1,\"findings\":[]}\n";
    put(&k.wt.join("target/audit-lane/findings.json"), body);
    let reports = moai_cli::home_workdir::reports_dir(w.home.path(), &w.project).unwrap();
    let moved = reports
        .join("worktree-evidence")
        .join("evidence-one")
        .join("target/audit-lane/findings.json");
    let got = w.land(&k.card);
    println!("moved evidence: {} ({})", moved.display(), moved.is_file());
    w.assert_removed(&got, &k);
    assert_eq!(
        fs::read_to_string(&moved).unwrap_or_default(),
        body,
        "the evidence did not reach the reports folder: {got}"
    );
}

/// One human file next to the evidence keeps the worktree, and the evidence stays where it is.
/// The blocker is a stray ignored file: a loose `target/` file is one of moai's records now
/// (SPEC-20261231-landing-cleanup-same-rules REQ-6), so it would no longer block.
#[test]
fn evidence_with_one_human_file_more_keeps_the_worktree() {
    let w = World::new();
    w.ignore_target();
    let k = w.kit_card("evidence-two");
    let body = "{\"schema_version\":1,\"findings\":[]}\n";
    put(&k.wt.join("target/audit-lane/findings.json"), body);
    exclude(&w, "stray.dat");
    put(&k.wt.join("stray.dat"), "a file of mine\n");
    let reports = moai_cli::home_workdir::reports_dir(w.home.path(), &w.project).unwrap();
    let moved = reports
        .join("worktree-evidence")
        .join("evidence-two")
        .join("target/audit-lane/findings.json");
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert!(k.wt.join("stray.dat").is_file(), "{got}");
    assert!(
        k.wt.join("target/audit-lane/findings.json").is_file(),
        "{got}"
    );
    assert!(
        !moved.exists(),
        "the evidence moved though the worktree stays: {got}"
    );
}

// ---- AC-12: the dangerous path, with real processes, links and removals -------------------------

/// A process group that is killed and reaped when it goes out of scope.
struct Reaper(std::process::Child);

impl Drop for Reaper {
    fn drop(&mut self) {
        common::kill_group(&mut self.0);
    }
}

fn wait_for(marker: &Path) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !marker.exists() {
        assert!(Instant::now() < deadline, "the child never started");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A link at the worktree path is never followed: once to a folder with someone's files, once to
/// a clean merged worktree outside the place that git lists. Nothing behind either link changes.
#[test]
fn danger_a_link_at_the_worktree_path_is_never_followed() {
    let w = World::new();
    let precious = w.outside("danger-precious");
    put(&precious.join("keep.txt"), "not a worktree\n");
    let link = w.place("danger-link");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&precious, &link).unwrap();
    w.branch_at_head("lane/danger-link");
    let card = w.card_in(
        "apps/danger-link/",
        &link,
        Some("lane/danger-link"),
        &["one"],
    );
    let before = listing(&precious);
    let got = w.land(&card);
    let entry = outbox(&got, &card);
    println!(
        "READBACK link to a folder: status={} reasons={} behind_unchanged={}",
        entry["worktrees"][0]["status"],
        entry["worktrees"][0]["reasons"],
        listing(&precious) == before
    );
    assert_eq!(listing(&precious), before, "{got}");
    assert!(fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(entry["worktrees"][0]["status"], json!("kept"), "{got}");
    assert!(w.has_branch("lane/danger-link"));

    // A link to a registered, clean, merged worktree: the worktree behind it stands.
    let real = w.detached_outside("danger-real");
    let alias = w.place("danger-alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    w.branch_at_head("lane/danger-alias");
    let card2 = w.card_in(
        "apps/danger-alias/",
        &alias,
        Some("lane/danger-alias"),
        &["one"],
    );
    let before_real = listing(&real);
    let got2 = w.land(&card2);
    let entry2 = outbox(&got2, &card2);
    println!(
        "READBACK link to a worktree: status={} reasons={} real_registered={} real_unchanged={}",
        entry2["worktrees"][0]["status"],
        entry2["worktrees"][0]["reasons"],
        w.registered(&real),
        listing(&real) == before_real
    );
    assert!(real.is_dir() && w.registered(&real), "{got2}");
    assert_eq!(listing(&real), before_real, "{got2}");
    assert_eq!(entry2["worktrees"][0]["status"], json!("kept"), "{got2}");
    assert!(w.has_branch("lane/danger-alias"));
}

/// A real process holds a file of the worktree open: the worktree is kept with the reason; once
/// the process is gone, the next close retries the request and removes it.
#[test]
fn danger_a_held_file_keeps_the_worktree_until_it_is_released() {
    common::use_real_process_table();
    let w = World::new();
    let k = w.kit_card("danger-held");
    let next = w.kit_card("danger-held-next");
    let marker = w.outside("danger-held-marker");
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "exec 3<\"$1\"; : > \"$2\"; exec sleep 120", "sh"])
        .arg(k.wt.join("a.txt"))
        .arg(&marker)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let holder = Reaper(common::spawn_group(&mut cmd));
    wait_for(&marker);
    let got = w.land(&k.card);
    println!(
        "READBACK held file: status={} reasons={} folder_present={} branch_present={}",
        outbox(&got, &k.card)["worktrees"][0]["status"],
        why(&got, &k.card),
        k.wt.is_dir(),
        w.has_branch(&k.branch)
    );
    w.assert_kept(&got, &k, "file_open_in_use");
    drop(holder);
    // The holder is gone: the next close retries the pending request and removes the worktree.
    let later = w.land(&next.card);
    let older = entry(&later["cleanup_outbox"], &k.card);
    println!(
        "READBACK after release: request status={} folder_present={}",
        older["status"],
        k.wt.is_dir()
    );
    assert!(
        !k.wt.exists(),
        "the worktree stayed after the holder ended: {later}"
    );
    assert!(!w.registered(&k.wt), "{later}");
}

/// A real child process works inside the worktree for the whole run: the worktree is kept.
#[test]
fn danger_a_child_working_inside_keeps_the_worktree() {
    common::use_real_process_table();
    let w = World::new();
    let k = w.kit_card("danger-cwd");
    let mut cmd = Command::new("sleep");
    cmd.arg("120")
        .current_dir(&k.wt)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = Reaper(common::spawn_group(&mut cmd));
    let got = w.land(&k.card);
    println!(
        "READBACK child inside: status={} reasons={} folder_present={}",
        outbox(&got, &k.card)["worktrees"][0]["status"],
        why(&got, &k.card),
        k.wt.is_dir()
    );
    w.assert_kept(&got, &k, "process_in_use");
    drop(child);
}

/// An `lsof` that never answers: the run ends at the check's limit, the worktree is kept.
#[test]
fn danger_a_hung_lsof_keeps_the_worktree_and_the_run_ends() {
    if Path::new("/proc/self/fd").exists() {
        println!("not run: this system reads /proc and never calls lsof");
        return;
    }
    let w = World::new();
    let stub = hung_lsof();
    w.use_hung_lsof(stub.path());
    let k = w.kit_card("danger-lsof");
    let started = Instant::now();
    let got = w.land(&k.card);
    let took = started.elapsed();
    println!(
        "READBACK hung lsof: took={took:?} status={} reasons={}",
        outbox(&got, &k.card)["worktrees"][0]["status"],
        why(&got, &k.card)
    );
    w.assert_kept(&got, &k, "process_check_unavailable");
    assert!(took < Duration::from_secs(90), "{took:?}");
}

/// A worktree whose folder name holds a space, a `;` and a command substitution is removed like
/// any other, and no shell ever reads the name: no sentinel appears anywhere and a sibling folder
/// of the place does not change.
#[test]
fn danger_a_path_name_with_spaces_and_shell_characters_is_removed_safely() {
    let w = World::new();
    let name = "sp ace;touch pwned-one;$(touch pwned-two)";
    let k = w.kit_card_named(name, "lane/danger-name");
    let sibling = w.place("sibling keep");
    put(&sibling.join("mine.txt"), "my file\n");
    let before = listing(&sibling);
    let got = w.land(&k.card);
    let sentinels: Vec<String> = [
        w.neutral.clone(),
        w.project.clone(),
        w.place(""),
        w.home.path().to_path_buf(),
    ]
    .iter()
    .flat_map(|dir| ["pwned", "pwned-one", "pwned-two"].map(|n| dir.join(n)))
    .filter(|p| p.exists())
    .map(|p| p.display().to_string())
    .collect();
    println!(
        "READBACK odd name: status={} removed={} sentinels={sentinels:?} sibling_unchanged={}",
        outbox(&got, &k.card)["worktrees"][0]["status"],
        !k.wt.exists(),
        listing(&sibling) == before
    );
    assert!(sentinels.is_empty(), "a shell read the name: {sentinels:?}");
    assert_eq!(listing(&sibling), before, "a sibling folder changed: {got}");
    w.assert_removed(&got, &k);
}

impl World {
    /// [`World::kit_card`] with a folder name and a branch of the caller's choosing.
    fn kit_card_named(&self, folder: &str, branch: &str) -> Kit {
        let at = self.place(folder);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                at.to_str().unwrap(),
                &self.head,
            ],
        );
        let card = self.card_in("apps/odd-name/", &at, Some(branch), &["one"]);
        Kit {
            wt: at,
            branch: branch.to_string(),
            card,
        }
    }
}

/// One real removal and one refusal in the same run: `card land-batch` lands two heads, one card's
/// worktree is clean and the other's holds an untracked file of its owner.
#[test]
fn danger_one_removal_and_one_refusal_in_the_same_run() {
    let b = Batch::new();
    let (wt1, br1) = b.kit("batch-clean");
    let (wt2, br2) = b.kit("batch-user-file");
    let c1 = b.review_card("apps/1/", &wt1, &br1);
    let c2 = b.review_card("apps/2/", &wt2, &br2);
    put(&wt2.join("owner-notes.txt"), "the owner's file\n");
    let h1 = b.lane("notes/1.md", "one\n");
    let h2 = b.lane("notes/2.md", "two\n");
    b.pass(&c1, &h1);
    b.pass(&c2, &h2);
    let r = result(&b.batch(&[(&c1, &h1), (&c2, &h2)]));
    println!("batch answer: {r}");
    println!(
        "READBACK removal: clean_folder_present={} clean_branch_present={} clean_registered={}",
        wt1.exists(),
        b.has_branch(&br1),
        b.registered(&wt1)
    );
    println!(
        "READBACK refusal: user_folder_present={} user_file_present={} user_branch_present={} steps={:?}",
        wt2.is_dir(),
        wt2.join("owner-notes.txt").is_file(),
        b.has_branch(&br2),
        b.steps(&c2)
    );
    assert_eq!(b.state(&c1), "done");
    assert_eq!(b.state(&c2), "done");
    assert!(
        !wt1.exists() && !b.registered(&wt1),
        "the clean worktree stayed: {r}"
    );
    assert!(!b.has_branch(&br1), "{r}");
    assert!(
        wt2.join("owner-notes.txt").is_file(),
        "the owner's file went: {r}"
    );
    assert!(wt2.is_dir() && b.registered(&wt2), "{r}");
    assert!(b.has_branch(&br2), "{r}");
    let steps = b
        .steps(&c2)
        .iter()
        .map(Value::to_string)
        .collect::<String>();
    assert!(steps.contains("untracked_files"), "{steps}");
}

// ---- AC-2: `card land-batch` -------------------------------------------------------------------

/// A world for `card land-batch`: a project whose first commit holds the SPEC every fixture card
/// names, a registered leader, lane heads on the first commit and a check program that passes.
/// It follows the world of the batch tests of the `card` target, which this file cannot import.
struct Batch {
    home: TempHome,
    project: PathBuf,
    p: String,
    git_bin: PathBuf,
    scripts: tempfile::TempDir,
    c0: String,
    spec: String,
    now: u64,
}

/// A template's text with every `<...>` placeholder filled with the word `filled`.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str("filled");
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

impl Batch {
    fn new() -> Self {
        let home = TempHome::new();
        let project = fs::canonicalize(home.project("demo")).unwrap();
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        git(&project, &["config", "user.name", "fixture"]);
        git(
            &project,
            &["config", "user.email", "fixture@example.invalid"],
        );
        fs::write(project.join("a.txt"), "a\n").unwrap();
        // A root `Cargo.toml` makes the fixture a Rust repository, as in the batch tests.
        fs::write(project.join("Cargo.toml"), "[workspace]\n").unwrap();
        // The SPEC every fixture card names: a card is landed only when its SPEC is in the tip.
        let spec = format!("SPEC-{}-fixture", "20261124");
        let made = home
            .command(&[
                "spec",
                "new",
                "fixture",
                "--title",
                "t",
                "--minimal",
                "--date",
                "2026-11-24",
                "--project",
                project.to_str().unwrap(),
            ])
            .stdin(Stdio::null())
            .output()
            .expect("run moai spec new");
        let spec_file = project
            .join(moai_cli::project_state!("specs"))
            .join(&spec)
            .join("spec.md");
        assert!(
            spec_file.is_file(),
            "{}",
            String::from_utf8_lossy(&made.stdout)
        );
        fs::write(&spec_file, filled(&fs::read_to_string(&spec_file).unwrap())).unwrap();
        // The landing reads the linked SPEC's `## Result` lines too (SPEC-20261216-landing-
        // ledger-rules REQ-6): the fixture carries the one line its cards' one criterion needs.
        let spec_text = fs::read_to_string(&spec_file).unwrap().replace(
            "## Scope",
            "## Result\n\n- AC-1 (REQ-1, REQ-2): met · evidence: the fixture test\n\n## Scope",
        );
        assert!(
            spec_text.contains("## Result"),
            "the fixture SPEC has no `## Scope` heading to put the Result before"
        );
        fs::write(&spec_file, spec_text).unwrap();
        git(
            &project,
            &[
                "add",
                "a.txt",
                "Cargo.toml",
                moai_cli::project_state!("specs"),
            ],
        );
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let b = Batch {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            git_bin: git_executable(),
            scripts: tempfile::tempdir().unwrap(),
            c0,
            spec,
            now: now_three_days_on(),
        };
        b.register_leader();
        b
    }

    fn write_profile(&self) {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, PROFILE).unwrap();
    }

    fn run(&self, session: Option<&str>, args: &[&str], check: Option<&Path>) -> Output {
        let mut cmd: Command = self.home.command(args);
        cmd.env("MOAI_GIT_BIN", &self.git_bin);
        cmd.env("BATCH_LOG", self.scripts.path().join("batch.log"));
        cmd.env(worktree_cleanup::NOW_SEAM, self.now.to_string());
        cmd.env("PATH", std::env::var("PATH").unwrap_or_default());
        if let Some(program) = check {
            cmd.env("MOAI_TEST_LAND_BATCH_CHECK", program);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.current_dir(self.scripts.path());
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.write_profile();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all, None)
    }

    /// `session-register --name leader --mode leader` as the leader session.
    fn register_leader(&self) {
        let out = self.run(
            Some(S_LEAD),
            &[
                "session-register",
                self.p.as_str(),
                "--name",
                "leader",
                "--mode",
                "leader",
            ],
            None,
        );
        assert_eq!(
            out.status.code(),
            Some(0),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A worktree directly in the place on a branch of its own, at the first commit (which the
    /// integration branch contains).
    fn kit(&self, name: &str) -> (PathBuf, String) {
        let at = self.project.join(worktree_slot::SLOT_DIR).join(name);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        let branch = format!("lane/{name}");
        git(
            &self.project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &branch,
                at.to_str().unwrap(),
                &self.c0,
            ],
        );
        (at, branch)
    }

    /// A card with its own scope that names the SPEC, taken by the lane in `wt` on `branch`, its
    /// criterion met and sent to review; returns its name.
    fn review_card(&self, scope: &str, wt: &Path, branch: &str) -> String {
        let added = result(&self.card(
            None,
            &[
                "add",
                "--title",
                "fixture card",
                "--kind",
                "task",
                "--scope",
                scope,
                "--ac",
                "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        self.link_spec(&name);
        result(&self.card(None, &["ready", &name]));
        result(&self.card(
            Some(S_A),
            &[
                "take",
                &name,
                "--worktree",
                wt.to_str().unwrap(),
                "--branch",
                branch,
            ],
        ));
        result(&self.card(
            Some(S_A),
            &[
                "criterion",
                &name,
                "1",
                "--generation",
                "1",
                "--met",
                "--evidence",
                "the lane's receipt",
            ],
        ));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        name
    }

    /// The SPEC link of `card`, written as `card spec` writes it (the event, without the SPEC
    /// file the command wants on disk).
    fn link_spec(&self, card: &str) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.spec', ?4)",
            rusqlite::params![
                format!("test-spec-{rows}"),
                S_LEAD,
                number(card),
                json!({"from": null, "to": self.spec}).to_string()
            ],
        )
        .unwrap();
    }

    /// A lane head on the first commit that adds `path`; no ref moves.
    fn lane(&self, path: &str, content: &str) -> String {
        let blob_file = self.project.join("put-on-blob.tmp");
        fs::write(&blob_file, content).unwrap();
        let blob = git(&self.project, &["hash-object", "-w", "put-on-blob.tmp"]);
        fs::remove_file(&blob_file).unwrap();
        let index = self.project.join(".git/put-on-index");
        let with_index = |args: &[&str]| -> String {
            let out = common::git::command()
                .arg("-C")
                .arg(&self.project)
                .args(args)
                .env("GIT_INDEX_FILE", &index)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        with_index(&["read-tree", &self.c0]);
        with_index(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{blob},{path}"),
        ]);
        let tree = with_index(&["write-tree"]);
        fs::remove_file(&index).unwrap();
        let message = format!(
            "the lane change\n\nMoai-Spec: {}\nMoai-Session: {S_A}:{WORKTREE_KEY}\nMoai-Verified: none",
            self.spec
        );
        git(
            &self.project,
            &["commit-tree", &tree, "-p", &self.c0, "-m", &message],
        )
    }

    /// A PASS of `head` by the independent reviewer, written as `card verdict` writes it.
    fn pass(&self, card: &str, head: &str) {
        let payload = json!({
            "head": head, "base": self.c0, "verdict": "pass", "tier": 0,
            "evidence": "the fixture's evidence",
            "receipt": {"head": head, "steps": [{"name": "fixture", "exit": 0}]},
            "reviewer": S_AUDITOR,
        });
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("test-verdict-{rows}"),
                S_AUDITOR,
                number(card),
                payload.to_string()
            ],
        )
        .unwrap();
    }

    /// `card land-batch --by leader` as the leader with the passing check program.
    fn batch(&self, pairs: &[(&str, &str)]) -> Output {
        let check = self.scripts.path().join("check.sh");
        common::write_executable(&check, CHECK);
        let joined: Vec<String> = pairs.iter().map(|(c, h)| format!("{c}={h}")).collect();
        let mut args = vec!["land-batch"];
        args.extend(joined.iter().map(String::as_str));
        args.extend(["--by", "leader"]);
        self.write_profile();
        let mut all = vec!["card"];
        all.extend_from_slice(&args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(Some(S_LEAD), &all, Some(&check))
    }

    fn has_branch(&self, name: &str) -> bool {
        !git(
            &self.project,
            &["for-each-ref", &format!("refs/heads/{name}")],
        )
        .is_empty()
    }

    fn registered(&self, dir: &Path) -> bool {
        let want = dir.file_name().unwrap();
        git(&self.project, &["worktree", "list", "--porcelain"])
            .lines()
            .filter_map(|l| l.strip_prefix("worktree "))
            .any(|p| Path::new(p).file_name() == Some(want))
    }

    fn state(&self, card: &str) -> String {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [number(card)],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn steps(&self, card: &str) -> Vec<Value> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare(
                "SELECT payload FROM event WHERE card_id = ?1 AND kind = 'cleanup.step' \
                 ORDER BY event_id",
            )
            .unwrap();
        st.query_map(rusqlite::params![number(card)], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|p| serde_json::from_str(&p.unwrap()).unwrap())
            .collect()
    }
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| e["card"].as_str().unwrap().to_string())
        .collect()
}

/// AC-2: `card land-batch` removes the worktree of each landed head and leaves the card of a
/// dropped head as it was: its worktree, branch and state stay. Two heads add the same new file
/// with different text, so the second is dropped by its join, as in the batch tests.
#[test]
fn land_batch_removes_the_worktree_of_each_landed_head() {
    let b = Batch::new();
    let (wt1, br1) = b.kit("batch-one");
    let (wt2, br2) = b.kit("batch-two");
    let (wt3, br3) = b.kit("batch-three");
    let c1 = b.review_card("apps/1/", &wt1, &br1);
    let c2 = b.review_card("apps/2/", &wt2, &br2);
    let c3 = b.review_card("apps/3/", &wt3, &br3);
    let h1 = b.lane("notes/shared.md", "one\n");
    let h2 = b.lane("notes/shared.md", "two\n");
    let h3 = b.lane("notes/3.md", "ok\n");
    for (c, h) in [(&c1, &h1), (&c2, &h2), (&c3, &h3)] {
        b.pass(c, h);
    }
    let dropped_before = listing(&wt2);
    let r = result(&b.batch(&[(&c1, &h1), (&c2, &h2), (&c3, &h3)]));
    println!("batch answer: {r}");
    assert_eq!(names(&r["landed"]), vec![c1.clone(), c3.clone()], "{r}");
    assert_eq!(names(&r["dropped"]), vec![c2.clone()], "{r}");
    for (wt, br, card) in [(&wt1, &br1, &c1), (&wt3, &br3, &c3)] {
        println!(
            "READBACK landed {card}: folder_present={} registered={} branch_present={}",
            wt.exists(),
            b.registered(wt),
            b.has_branch(br)
        );
        assert_eq!(b.state(card), "done", "{r}");
        assert!(!wt.exists(), "the worktree of {card} is still there: {r}");
        assert!(
            !b.registered(wt),
            "git still lists the worktree of {card}: {r}"
        );
        assert!(
            !b.has_branch(br),
            "the branch of {card} is still there: {r}"
        );
    }
    // The dropped head's card is as it was: still open, with its worktree and branch.
    assert_ne!(b.state(&c2), "done", "{r}");
    assert!(wt2.is_dir() && b.registered(&wt2), "{r}");
    assert!(b.has_branch(&br2), "{r}");
    assert_eq!(
        listing(&wt2),
        dropped_before,
        "the dropped card's worktree changed"
    );
}

// ---- AC-6: a holder that appears between the plan and the apply --------------------------------

/// A worktree the plan answers `remove` for is not removed when a claim appears, or an
/// unrecognized file, between the plan and the apply: the apply recomputes the plan, finds another
/// digest or a refusing fact, and removes nothing of that worktree. The pairs of path and
/// reserved branch the landing hands the plan are the new `Pace.place_removal`.
// compiles only after Pace.place_removal exists
#[test]
fn a_worktree_that_gains_a_holder_between_plan_and_apply_is_not_removed() {
    let w = World::new();
    let recent = Duration::from_secs(worktree_gc::DEFAULT_RECENT_MINUTES * 60);
    let budget = Duration::from_millis(worktree_gc::DEFAULT_BUDGET_MS);
    for (name, holder) in [("gap-claim", "claim"), ("gap-file", "file")] {
        let k = w.kit_card(name);
        // The card gave its reservation back: nothing claims the worktree at plan time.
        w.release(&k.card);
        let pace = Pace {
            only: vec![k.wt.clone()],
            place_removal: Some(vec![(k.wt.clone(), k.branch.clone())]),
            ..Pace::default()
        };
        let settled = vec![k.wt.clone()];
        let plan = plan_of(&w, &pace, &settled, budget);
        let c = candidate(&plan, name);
        println!("plan before the {holder} appears: {c}");
        assert_eq!(c["action"], json!("remove"), "the precondition failed: {c}");
        let digest = plan["plan_digest"].as_str().unwrap().to_string();
        // The holder appears between the plan and the apply.
        let _taker = if holder == "claim" {
            Some(w.card_in(&format!("apps/{name}-claimer/"), &k.wt, None, &["held"]))
        } else {
            put(&k.wt.join("late.txt"), "a file that appeared late\n");
            None
        };
        let applied = worktree_gc::apply_settled(
            &w.project,
            "refs/heads/integ",
            recent,
            budget,
            Some(w.now),
            &pace,
            &settled,
            Some(w.home.path()),
            &digest,
            &format!("worktree-cleanup landing {}", k.card),
        );
        println!("apply after the {holder} appeared: {applied:?}");
        match applied {
            Err(_) => {}
            Ok(v) => {
                let removed = v["results"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|r| r["status"] == json!("removed"));
                assert!(!removed, "the apply removed it: {v}");
            }
        }
        assert!(
            k.wt.is_dir() && w.registered(&k.wt),
            "the worktree went with a {holder} between plan and apply"
        );
        assert!(w.has_branch(&k.branch));
    }
}

// ---- SPEC-20261231-landing-cleanup-same-rules: the landing judges like the confirmed removal --

/// The five gate-log names `moai card submit` leaves in `target/submit-<head12>/`.
const SUBMIT_GATES: [&str; 5] = [
    "01-diff_check.log",
    "02-fmt.log",
    "03-ops_rustfmt.log",
    "04-tables.log",
    "05-trailers.log",
];

/// The one line of a genuine `check affected` receipt summary of `head12`.
fn receipt_line(base12: &str, head12: &str) -> String {
    format!(
        "check-affected base={base12} head={head12} targets=285 scans=listed:224 \
         test-threads=5 diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0 test=0 \
         result=PASS\n"
    )
}

/// Adds `name` to the project's common exclude file, so the leftover is an ignored file.
fn exclude(w: &World, name: &str) {
    let at = w.project.join(".git/info/exclude");
    let mut rules = fs::read_to_string(&at).unwrap_or_default();
    if !rules.contains(name) {
        rules.push_str(name);
        rules.push('\n');
        fs::write(&at, rules).unwrap();
    }
}

/// The reports-folder destination of one moved record of the worktree `name`.
fn moved_to(w: &World, name: &str, rel: &str) -> PathBuf {
    moai_cli::home_workdir::reports_dir(w.home.path(), &w.project)
        .unwrap()
        .join("worktree-evidence")
        .join(name)
        .join(rel)
}

/// Fills `k` with every leftover this SPEC takes: a genuine receipt of the worktree's own merged
/// head, its `.run-1` copy, a submit folder, a notes folder, a loose `target/` file, a `docs/`
/// excerpt, the trailer cache and a changed `CLAUDE.local.md`. Everything is ignored through the
/// common exclude file. Returns the 12-hex head the records name and the bytes of every record
/// (read here, because the close takes the sources away).
fn fill_leftovers(w: &World, k: &Kit) -> (String, Vec<(String, String)>) {
    // `exclude` merges into the common exclude file; the World's `ignore_target` would overwrite
    // it and drop the caller's rules (the danger fixture's node_modules and .next).
    exclude(w, "target/");
    // The state folder's name comes from the resolver; a test never spells it.
    let state = format!("{}/", moai_cli::state_root::rel(&w.project, ""));
    let trailer_cache = moai_cli::state_root::rel(&w.project, "local/cache/spec-trailers.json");
    for name in [
        "CLAUDE.local.md",
        "docs/decisions-2026-11-08.md",
        state.as_str(),
        "stray.dat",
        ".env",
    ] {
        exclude(w, name);
    }
    let head12 = w.head[..12].to_string();
    let base12 = git(&w.project, &["rev-parse", "--short=12", "HEAD^"]);
    put(
        &k.wt
            .join(format!("target/check-affected-{head12}/summary.txt")),
        &receipt_line(&base12, &head12),
    );
    put(
        &k.wt
            .join(format!("target/check-affected-{head12}/01-test.log")),
        "ok\n",
    );
    put(
        &k.wt.join(format!(
            "target/check-affected-{head12}.run-1/summary-copy.txt"
        )),
        "copy\n",
    );
    for gate in SUBMIT_GATES {
        put(
            &k.wt.join(format!("target/submit-{head12}/{gate}")),
            "gate\n",
        );
    }
    put(&k.wt.join("target/notes-lane/note.md"), "note\n");
    put(&k.wt.join("target/loose-note.txt"), "loose\n");
    put(
        &k.wt.join("docs/decisions-2026-11-08.md"),
        "- the lane's line\n",
    );
    put(&k.wt.join(&trailer_cache), "{}\n");
    put(&k.wt.join("CLAUDE.local.md"), "my notes\n");
    let records: Vec<(String, String)> = [
        format!("target/check-affected-{head12}/summary.txt"),
        format!("target/check-affected-{head12}/01-test.log"),
        format!("target/check-affected-{head12}.run-1/summary-copy.txt"),
        format!("target/submit-{head12}/01-diff_check.log"),
        "target/notes-lane/note.md".to_string(),
        "target/loose-note.txt".to_string(),
        "docs/decisions-2026-11-08.md".to_string(),
    ]
    .into_iter()
    .map(|rel| {
        let body = fs::read_to_string(k.wt.join(&rel)).unwrap();
        (rel, body)
    })
    .collect();
    (head12, records)
}

/// AC-1: `card land` removes a proven worktree that holds every leftover this SPEC takes, moves
/// each record to the reports folder with the same bytes, and the disposable files go with the
/// worktree — none of them is at the destination.
fn assert_leftovers_removed(
    w: &World,
    k: &Kit,
    got: &Value,
    head12: &str,
    records: &[(String, String)],
) {
    w.assert_removed(got, k);
    for (rel, body) in records {
        let at = moved_to(w, &k.wt.file_name().unwrap().to_string_lossy(), rel);
        assert_eq!(
            fs::read_to_string(&at).unwrap_or_default(),
            *body,
            "the record {rel} did not reach the reports folder with the same bytes: {got}"
        );
    }
    assert!(!moved_to(
        w,
        &k.wt.file_name().unwrap().to_string_lossy(),
        "CLAUDE.local.md"
    )
    .exists());
    assert!(
        !moved_to(
            w,
            &k.wt.file_name().unwrap().to_string_lossy(),
            &moai_cli::state_root::rel(&w.project, "local/cache/spec-trailers.json")
        )
        .exists(),
        "a disposable file moved like a record: {got}"
    );
    let _ = head12;
}

#[test]
fn rules_removed_land_moves_the_records_and_disposes_the_table_files() {
    let w = World::new();
    let k = w.kit_card("leftovers-land");
    let (head12, records) = fill_leftovers(&w, &k);
    let got = w.land(&k.card);
    assert_leftovers_removed(&w, &k, &got, &head12, &records);
}

#[test]
fn rules_removed_finish_moves_the_records_and_disposes_the_table_files() {
    let w = World::new();
    let k = w.kit_card("leftovers-finish");
    let (head12, records) = fill_leftovers(&w, &k);
    let got = w.finish(&k.card);
    assert_eq!(got["closed"], json!(true), "{got}");
    assert_leftovers_removed(&w, &k, &got, &head12, &records);
}

#[test]
fn rules_removed_done_moves_the_records_and_disposes_the_table_files() {
    let w = World::new();
    let k = w.kit_card("leftovers-done");
    let (head12, records) = fill_leftovers(&w, &k);
    let got = w.done(&k.card);
    assert_eq!(got["state"], json!("done"), "{got}");
    assert_leftovers_removed(&w, &k, &got, &head12, &records);
}

/// AC-2: a link in a notes folder keeps the worktree whole.
#[test]
fn rules_kept_a_link_in_a_notes_folder() {
    let w = World::new();
    let k = w.kit_card("keep-link-notes");
    fill_leftovers(&w, &k);
    let outside = w.outside("keep-link-target");
    put(&outside.join("precious.txt"), "mine\n");
    std::os::unix::fs::symlink(&outside, k.wt.join("target/notes-lane/out")).unwrap();
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
    assert_eq!(
        fs::read_to_string(outside.join("precious.txt")).unwrap(),
        "mine\n"
    );
}

/// AC-2: a FIFO in a notes folder keeps the worktree whole.
#[test]
fn rules_kept_a_fifo_in_a_notes_folder() {
    let w = World::new();
    let k = w.kit_card("keep-fifo");
    fill_leftovers(&w, &k);
    let made = Command::new("mkfifo")
        .arg(k.wt.join("target/notes-lane/pipe"))
        .status()
        .unwrap();
    assert!(made.success());
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
}

/// AC-2: a link inside a receipt's `.run-<n>` copy keeps the worktree whole — the copy is no
/// record unless its walk met only plain files.
#[test]
fn rules_kept_a_link_in_a_run_folder() {
    let w = World::new();
    let k = w.kit_card("keep-link-run");
    fill_leftovers(&w, &k);
    let outside = w.outside("keep-link-run-target");
    put(&outside.join("precious.txt"), "mine\n");
    let head12 = git(&w.project, &["rev-parse", "--short=12", "HEAD"]);
    std::os::unix::fs::symlink(
        &outside,
        k.wt.join(format!("target/check-affected-{head12}.run-1/out")),
    )
    .unwrap();
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
    assert_eq!(
        fs::read_to_string(outside.join("precious.txt")).unwrap(),
        "mine\n"
    );
}

/// AC-2: a nested clone (a `.git` entry) in a notes folder keeps the worktree whole.
#[test]
fn rules_kept_a_nested_clone_in_a_notes_folder() {
    let w = World::new();
    let k = w.kit_card("keep-clone");
    fill_leftovers(&w, &k);
    put(&k.wt.join("target/notes-lane/clone/.git/HEAD"), "ref: x\n");
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
}

/// AC-2: a linked `target` is never read through and keeps the worktree.
#[test]
fn rules_kept_a_linked_target() {
    let w = World::new();
    let k = w.kit_card("keep-linked-target");
    let outside = w.outside("shared-target");
    put(&outside.join("debug/artifact.o"), "built\n");
    std::os::unix::fs::symlink(&outside, k.wt.join("target")).unwrap();
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "untracked_files");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
    assert_eq!(
        fs::read_to_string(outside.join("debug/artifact.o")).unwrap(),
        "built\n"
    );
}

/// AC-2: a linked folder below a real `docs/` is no record and keeps the worktree — the
/// record's walk refuses a link on the way (docs_record checks every component).
#[test]
fn rules_kept_a_linked_docs() {
    let w = World::new();
    let k = w.kit_card("keep-linked-docs");
    w.ignore_target();
    exclude(&w, "docs/decisions");
    let outside = w.outside("shared-docs");
    put(&outside.join("keep.md"), "mine\n");
    fs::create_dir_all(k.wt.join("docs")).unwrap();
    std::os::unix::fs::symlink(&outside, k.wt.join("docs/decisions")).unwrap();
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
    assert_eq!(
        fs::read_to_string(outside.join("keep.md")).unwrap(),
        "mine\n"
    );
}

/// AC-2: a stray ignored file no rule names keeps the worktree, beside every record.
#[test]
fn rules_kept_a_stray_ignored_file() {
    let w = World::new();
    let k = w.kit_card("keep-stray");
    fill_leftovers(&w, &k);
    put(&k.wt.join("stray.dat"), "mine\n");
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
    assert!(
        !moved_to(&w, "keep-stray", "stray.dat").exists(),
        "a stray file moved like a record: {got}"
    );
}

/// AC-3: the lasting tree guards keep a leftovers worktree with today's reasons.
#[test]
fn rules_guard_a_tracked_change_keeps_a_leftover_worktree() {
    let w = World::new();
    let k = w.kit_card("guard-dirty");
    fill_leftovers(&w, &k);
    put(&k.wt.join("a.txt"), "changed\n");
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "tracked_changes");
}

#[test]
fn rules_guard_an_untracked_file_keeps_a_leftover_worktree() {
    let w = World::new();
    let k = w.kit_card("guard-untracked");
    fill_leftovers(&w, &k);
    put(&k.wt.join("mine.txt"), "work in progress\n");
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "untracked_files");
}

#[test]
fn rules_guard_an_unmerged_head_keeps_a_leftover_worktree() {
    let w = World::new();
    let k = w.kit_card("guard-unmerged");
    fill_leftovers(&w, &k);
    put(&k.wt.join("own.txt"), "my commit\n");
    git(&k.wt, &["add", "own.txt"]);
    git(&k.wt, &["commit", "-q", "-m", "a commit the tip lacks"]);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "not_merged");
}

#[test]
fn rules_guard_a_claim_by_path_or_branch_keeps_a_leftover_worktree() {
    let w = World::new();
    let k = w.kit_card("guard-claim-path");
    fill_leftovers(&w, &k);
    let claimer = w.card_in("apps/claimer-path/", &k.wt, None, &["held"]);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "live_claim");
    assert_ne!(w.state(&claimer), "done");

    let k2 = w.kit_card("guard-claim-branch");
    fill_leftovers(&w, &k2);
    let elsewhere = w.detached_outside("guard-branch-wt");
    let claimer2 = w.card_in(
        "apps/claimer-branch/",
        &elsewhere,
        Some(k2.branch.as_str()),
        &["held"],
    );
    let got2 = w.land(&k2.card);
    w.assert_kept(&got2, &k2, "live_claim");
    assert_ne!(w.state(&claimer2), "done");
}

#[test]
fn rules_guard_a_nested_worktree_a_lock_and_the_current_directory_keep_leftovers() {
    let w = World::new();
    let k = w.kit_card("guard-nested");
    fill_leftovers(&w, &k);
    let inner = k.wt.join("inner");
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            inner.to_str().unwrap(),
            &w.head,
        ],
    );
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "nested_worktree");

    let k2 = w.kit_card("guard-locked");
    fill_leftovers(&w, &k2);
    git(
        &w.project,
        &[
            "worktree",
            "lock",
            "--reason",
            "fixture lock",
            k2.wt.to_str().unwrap(),
        ],
    );
    let got2 = w.land(&k2.card);
    w.assert_kept(&got2, &k2, "locked");

    let k3 = w.kit_card("guard-inside");
    fill_leftovers(&w, &k3);
    w.run_in(&k3.wt);
    let got3 = w.land(&k3.card);
    w.assert_kept(&got3, &k3, "current_directory");
}

#[test]
fn rules_guard_a_process_and_a_held_file_keep_a_leftover_worktree() {
    let w = World::new();
    let k = w.kit_card("guard-process");
    fill_leftovers(&w, &k);
    w.table(&format!(
        "cwd {}\nopen {}\n",
        k.wt.display(),
        k.wt.join("a.txt").display()
    ));
    let got = w.land(&k.card);
    let text = why(&got, &k.card);
    assert!(text.contains("process_in_use"), "{text}: {got}");
    assert!(text.contains("file_open_in_use"), "{text}: {got}");
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
    assert!(w.has_branch(&k.branch), "{got}");
}

/// AC-6 (D-6, B): a `.env` whose bytes are the primary checkout's own goes with the worktree,
/// and the primary's file stays.
#[test]
fn rules_removed_a_env_equal_to_the_primary_goes_with_the_worktree() {
    let w = World::new();
    let k = w.kit_card("env-equal");
    w.ignore_target();
    exclude(&w, ".env");
    fs::write(w.project.join(".env"), "A=1\n").unwrap();
    put(&k.wt.join(".env"), "A=1\n");
    let got = w.land(&k.card);
    w.assert_removed(&got, &k);
    assert_eq!(
        fs::read_to_string(w.project.join(".env")).unwrap(),
        "A=1\n",
        "the primary's file is gone: {got}"
    );
}

/// AC-6: a credential-named file that is not the primary's same-bytes copy keeps the worktree
/// with the reason `secret_name`, names the path alone, and nothing of it moves or is spelled.
fn assert_secret_kept(w: &World, k: &Kit, got: &Value, secret_rel: &str, secret_body: &str) {
    let text = why(got, &k.card);
    assert!(
        text.contains("secret_name"),
        "the reason `secret_name` is missing from `{text}`: {got}"
    );
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
    assert!(w.has_branch(&k.branch), "{got}");
    assert!(
        !moved_to(w, &k.wt.file_name().unwrap().to_string_lossy(), "").exists(),
        "something reached the reports folder: {got}"
    );
    // The step names the secret path, and nothing else of the census.
    let steps = w.steps(&k.card);
    let wt_step = steps
        .iter()
        .find(|s| s["kind"] == json!("worktree") && s["status"] == json!("kept"))
        .unwrap_or_else(|| panic!("no kept worktree step: {got}"));
    let detail = wt_step["detail"].as_str().unwrap_or_default();
    assert!(detail.contains(secret_rel), "the path is missing: {detail}");
    // No answer text and no ledger row holds the file's content.
    let answer = serde_json::to_string(got).unwrap();
    assert!(!answer.contains(secret_body.trim()), "{answer}");
    let payloads: Vec<String> = w
        .payloads(&k.card, "cleanup.step")
        .iter()
        .map(|p| p.to_string())
        .collect();
    let rows = payloads.join(" ");
    assert!(!rows.contains(secret_body.trim()), "{rows}");
}

#[test]
fn kept_a_env_with_other_bytes_names_the_secret_path() {
    let w = World::new();
    let k = w.kit_card("secret-differs");
    fill_leftovers(&w, &k);
    fs::write(w.project.join(".env"), "A=1\n").unwrap();
    put(&k.wt.join(".env"), "A=9\n");
    let got = w.land(&k.card);
    assert_secret_kept(&w, &k, &got, ".env", "A=9");
}

#[test]
fn kept_a_env_the_primary_lacks_names_the_secret_path() {
    let w = World::new();
    let k = w.kit_card("secret-absent");
    fill_leftovers(&w, &k);
    put(&k.wt.join(".env"), "B=2\n");
    let got = w.land(&k.card);
    assert_secret_kept(&w, &k, &got, ".env", "B=2");
}

#[test]
fn kept_a_linked_env_names_the_secret_path() {
    let w = World::new();
    let k = w.kit_card("secret-linked");
    fill_leftovers(&w, &k);
    let outside = w.outside("env-outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join(".env"), "C=3\n").unwrap();
    std::os::unix::fs::symlink(&outside, k.wt.join(".env")).unwrap();
    let got = w.land(&k.card);
    assert_secret_kept(&w, &k, &got, ".env", "C=3");
    assert!(fs::symlink_metadata(k.wt.join(".env"))
        .unwrap()
        .file_type()
        .is_symlink());
}

#[test]
fn kept_a_env_in_a_notes_folder_names_the_secret_path() {
    let w = World::new();
    let k = w.kit_card("secret-notes");
    fill_leftovers(&w, &k);
    put(&k.wt.join("target/notes-lane/.env"), "D=4\n");
    let got = w.land(&k.card);
    assert_secret_kept(&w, &k, &got, "target/notes-lane/.env", "D=4");
    // The notes folder with a credential name in it is not a record either.
    assert!(k.wt.join("target/notes-lane/note.md").is_file(), "{got}");
}

/// A notes folder whose credential-named file is the primary's same-bytes copy (a safe file,
/// so no secret path blocks the record recognition): the folder is still no record
/// (lane_notes_folder refuses a credential name), so the worktree stays.
#[test]
fn kept_a_notes_folder_with_a_same_bytes_env_is_no_record() {
    let w = World::new();
    let k = w.kit_card("secret-notes-safe");
    fill_leftovers(&w, &k);
    fs::create_dir_all(w.project.join("target/notes-lane")).unwrap();
    fs::write(w.project.join("target/notes-lane/.env"), "S=1\n").unwrap();
    put(&k.wt.join("target/notes-lane/.env"), "S=1\n");
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
    assert_eq!(
        fs::read_to_string(k.wt.join("target/notes-lane/.env")).unwrap_or_default(),
        "S=1\n",
        "{got}"
    );
    assert!(
        !moved_to(&w, "secret-notes-safe", "target/notes-lane/.env").exists(),
        "the folder moved like a record: {got}"
    );
}

#[test]
fn kept_a_env_in_target_names_the_secret_path() {
    let w = World::new();
    let k = w.kit_card("secret-target");
    fill_leftovers(&w, &k);
    put(&k.wt.join("target/.env"), "E=5\n");
    let got = w.land(&k.card);
    assert_secret_kept(&w, &k, &got, "target/.env", "E=5");
}

#[test]
fn kept_a_pem_in_a_disposable_folder_names_the_secret_path() {
    let w = World::new();
    let k = w.kit_card("secret-pem");
    fill_leftovers(&w, &k);
    put(
        &k.wt.join("target/check-affected-x/server.pem"),
        "PEMBYTES=7\n",
    );
    let got = w.land(&k.card);
    assert_secret_kept(
        &w,
        &k,
        &got,
        "target/check-affected-x/server.pem",
        "PEMBYTES=7",
    );
}

/// AC-9: the step of a removed worktree names the records folder and their number, and the step
/// of its deleted branch names the commit that brings the branch back.
#[test]
fn step_names_removed_names_the_records_folder_and_the_branch_commit() {
    let w = World::new();
    let k = w.kit_card("steps-removed");
    let tip = git(&w.project, &["rev-parse", &k.branch]);
    fill_leftovers(&w, &k);
    let got = w.land(&k.card);
    w.assert_removed(&got, &k);
    let steps = w.steps(&k.card);
    let wt_step = steps
        .iter()
        .find(|s| s["kind"] == json!("worktree") && s["status"] == json!("removed"))
        .unwrap_or_else(|| panic!("no removed worktree step: {got}"));
    let detail = wt_step["detail"].as_str().unwrap_or_default();
    println!("removed worktree step: {detail}");
    assert!(
        detail.contains("worktree-evidence/steps-removed"),
        "the records folder is missing: {detail}"
    );
    assert!(
        detail.contains(": 6"),
        "the record count is missing: {detail}"
    );
    let br_step = steps
        .iter()
        .find(|s| s["kind"] == json!("branch") && s["status"] == json!("deleted"))
        .unwrap_or_else(|| panic!("no deleted branch step: {got}"));
    let br_detail = br_step["detail"].as_str().unwrap_or_default();
    println!("deleted branch step: {br_detail}");
    assert!(
        br_detail.contains(&tip),
        "the commit is missing: {br_detail}"
    );
    git(&w.project, &["branch", &k.branch, &tip]);
    assert!(w.has_branch(&k.branch), "the commit did not bring it back");
}

/// AC-9: the step of a kept worktree names up to five blocking paths, and a path that happens to
/// hold the text of a temporary reason does not turn the step deferred.
#[test]
fn step_names_kept_names_blocking_paths_and_stays_kept() {
    let w = World::new();
    let k = w.kit_card("steps-kept");
    fill_leftovers(&w, &k);
    // A stray ignored file (no rule names it, and it is no record) whose name holds the text of
    // a temporary reason.
    exclude(&w, "keep-recent_change.dat");
    put(&k.wt.join("keep-recent_change.dat"), "keep\n");
    let got = w.land(&k.card);
    let entry = outbox(&got, &k.card);
    assert_eq!(
        entry["worktrees"][0]["status"],
        json!("kept"),
        "a blocking path holding a temporary reason word must not defer: {got}"
    );
    assert_eq!(entry["status"], json!("settled_with_kept"), "{got}");
    let steps = w.steps(&k.card);
    let wt_step = steps
        .iter()
        .find(|s| s["kind"] == json!("worktree") && s["status"] == json!("kept"))
        .unwrap_or_else(|| panic!("no kept worktree step: {got}"));
    let detail = wt_step["detail"].as_str().unwrap_or_default();
    println!("kept worktree step: {detail}");
    assert!(
        detail.contains("keep-recent_change.dat"),
        "the blocking path is missing: {detail}"
    );
    assert_eq!(wt_step["status"], json!("kept"), "{detail}");
}

/// AC-9: the apply's own refusal names the path that blocked it, here a taken records
/// destination; a temporary reason's text in that path does not turn the step deferred.
#[test]
fn a_refusal_naming_a_path_with_a_temporary_word_stays_kept() {
    let w = World::new();
    let k = w.kit_card("steps-taken");
    fill_leftovers(&w, &k);
    exclude(&w, "docs/process_in_use.md");
    put(&k.wt.join("docs/process_in_use.md"), "note\n");
    let at = moved_to(&w, "steps-taken", "docs/process_in_use.md");
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(&at, "an earlier record\n").unwrap();
    let got = w.land(&k.card);
    let entry = outbox(&got, &k.card);
    let step = &entry["worktrees"][0];
    let detail = step["detail"].as_str().unwrap_or_default();
    assert!(
        detail.contains("destination name exists") && detail.contains("process_in_use"),
        "the taken destination did not refuse the apply: {got}"
    );
    assert_eq!(step["status"], json!("kept"), "{got}");
    assert_eq!(entry["status"], json!("settled_with_kept"), "{got}");
}

/// AC-11: the dangerous path runs for real — the real binary, the machine's process table and a
/// real `git worktree remove`. One repository holds the worktree with every leftover, a
/// workspace `node_modules` and a workspace `.next` that each hold a link to a folder outside
/// and a same-bytes `.env`, and six neighbours each held by one guard. Every folder a link
/// points at is unchanged afterwards.
#[test]
fn danger_a_worktree_with_every_leftover_and_accepted_folders_is_removed_for_real() {
    common::use_real_process_table();
    let w = World::new();
    exclude(&w, "node_modules");
    exclude(&w, ".next");
    fs::write(w.project.join(".env"), "A=1\n").unwrap();

    // The worktree that goes: every leftover, the accepted folders, their links outside.
    let star = w.kit_card("danger-star");
    track(
        &star.wt,
        &[
            ("package.json", "{}\n"),
            ("package-lock.json", "{}\n"),
            ("apps/web/package.json", "{}\n"),
            ("apps/web/package-lock.json", "{}\n"),
        ],
    );
    install_at(&star.wt.join("apps/web"));
    let star_outside = w.outside("danger-star-modules");
    fs::create_dir_all(star_outside.join("keep")).unwrap();
    fs::write(star_outside.join("keep/mine.txt"), "mine\n").unwrap();
    std::os::unix::fs::symlink(
        star_outside.join("keep"),
        star.wt.join("apps/web/node_modules/pkg/out"),
    )
    .unwrap();
    fs::create_dir_all(star.wt.join("apps/web/node_modules/pkg")).unwrap();
    // The .env sits below the folder's top: a stranger at the top of a `node_modules` is no
    // accepted folder (SPEC-20261214 REQ-3, kept by AC-14 here), and AC-11's star carries it.
    fs::write(star.wt.join("apps/web/node_modules/pkg/.env"), "A=1\n").unwrap();
    build_output(&star.wt.join("apps/web/.next"));
    std::os::unix::fs::symlink(
        star_outside.join("keep"),
        star.wt.join("apps/web/.next/out"),
    )
    .unwrap();
    fs::write(star.wt.join("apps/web/.next/.env"), "A=1\n").unwrap();
    let (star_head12, star_records) = fill_leftovers(&w, &star);
    fs::write(star.wt.join(".env"), "A=1\n").unwrap();
    merge_wt(&w, &star.wt);

    // The neighbour a taken destination name keeps: the same leftovers, the first record's
    // destination already taken.
    let taken = w.kit_card("danger-taken");
    let (taken_head12, taken_records) = fill_leftovers(&w, &taken);
    let taken_at = moved_to(&w, "danger-taken", &taken_records[0].0);
    fs::create_dir_all(taken_at.parent().unwrap()).unwrap();
    fs::write(&taken_at, "an earlier record\n").unwrap();
    merge_wt(&w, &taken.wt);

    // The neighbour a changed .env keeps.
    let secret = w.kit_card("danger-secret-env");
    let (_secret_head12, _secret_records) = fill_leftovers(&w, &secret);
    fs::write(secret.wt.join(".env"), "A=9\n").unwrap();
    merge_wt(&w, &secret.wt);

    // The neighbours a live process and a held-open file keep (the real process table).
    let holder = w.kit_card("danger-held-real");
    fill_leftovers(&w, &holder);
    let held_marker = w.outside("danger-held-marker");
    let mut held = Command::new("sh");
    held.args(["-c", "exec 3<\"$1\"; : > \"$2\"; exec sleep 120", "sh"])
        .arg(holder.wt.join("a.txt"))
        .arg(&held_marker)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let held_child = Reaper(common::spawn_group(&mut held));
    wait_for(&held_marker);

    let cwd_child = w.kit_card("danger-cwd-real");
    fill_leftovers(&w, &cwd_child);
    let mut sleeper = Command::new("sleep");
    sleeper
        .arg("120")
        .current_dir(&cwd_child.wt)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let sleeper_child = Reaper(common::spawn_group(&mut sleeper));

    // The neighbours a linked node_modules and a linked .next keep.
    let linked_nm = w.kit_card("danger-linked-nm");
    let nm_outside = w.outside("danger-shared-nm");
    fs::create_dir_all(nm_outside.join("pkg")).unwrap();
    fs::write(nm_outside.join("pkg/package.json"), "{}\n").unwrap();
    std::os::unix::fs::symlink(&nm_outside, linked_nm.wt.join("node_modules")).unwrap();
    let linked_next = w.kit_card("danger-linked-next");
    let next_outside = w.outside("danger-shared-next");
    fs::create_dir_all(&next_outside).unwrap();
    fs::write(next_outside.join("bundle.js"), "out\n").unwrap();
    std::os::unix::fs::symlink(&next_outside, linked_next.wt.join(".next")).unwrap();

    // Every setup sits before the first landing (a hand move between landings is a drift).
    let got = w.land(&star.card);
    w.assert_removed(&got, &star);
    let arrived = star_records.iter().all(|(rel, body)| {
        fs::read_to_string(moved_to(&w, "danger-star", rel)).unwrap_or_default() == *body
    });
    assert!(arrived, "a record did not reach the reports folder whole");
    println!(
        "READBACK star: removed; records at destination: {arrived}; branch gone: {}",
        !w.has_branch(&star.branch),
    );
    assert!(
        fs::read_to_string(star_outside.join("keep/mine.txt")).unwrap_or_default() == "mine\n",
        "the link target changed"
    );
    assert_eq!(
        fs::read_to_string(w.project.join(".env")).unwrap(),
        "A=1\n",
        "the primary's .env changed"
    );
    let _ = star_head12;

    let got_taken = w.land(&taken.card);
    let _taken_text = why(&got_taken, &taken.card);
    println!(
        "READBACK taken destination: folder_present={} branch_present={} first_record_intact={}",
        taken.wt.is_dir(),
        w.has_branch(&taken.branch),
        fs::read_to_string(&taken_at).unwrap_or_default() == "an earlier record\n"
    );
    assert!(taken.wt.is_dir() && w.registered(&taken.wt), "{got_taken}");
    assert!(w.has_branch(&taken.branch), "{got_taken}");
    assert!(
        fs::read_to_string(&taken_at).unwrap_or_default() == "an earlier record\n",
        "{got_taken}"
    );
    assert_eq!(
        fs::read_to_string(taken.wt.join(&taken_records[0].0)).unwrap_or_default(),
        taken_records[0].1,
        "the worktree's own record changed: {got_taken}"
    );
    let _ = taken_head12;

    let got_secret = w.land(&secret.card);
    let secret_text = why(&got_secret, &secret.card);
    println!(
        "READBACK secret env: reason_has_secret_name={} env_bytes_intact={}",
        secret_text.contains("secret_name"),
        fs::read_to_string(secret.wt.join(".env")).unwrap_or_default() == "A=9\n"
    );
    assert!(
        secret_text.contains("secret_name"),
        "{secret_text}: {got_secret}"
    );
    assert!(
        secret.wt.is_dir() && w.registered(&secret.wt),
        "{got_secret}"
    );
    assert_eq!(
        fs::read_to_string(secret.wt.join(".env")).unwrap(),
        "A=9\n",
        "{got_secret}"
    );

    let got_held = w.land(&holder.card);
    let held_text = why(&got_held, &holder.card);
    println!(
        "READBACK held file: reason_has_file_open_in_use={}",
        held_text.contains("file_open_in_use")
    );
    assert!(
        held_text.contains("file_open_in_use"),
        "{held_text}: {got_held}"
    );
    assert!(holder.wt.is_dir() && w.registered(&holder.wt), "{got_held}");
    drop(held_child);

    let got_cwd = w.land(&cwd_child.card);
    let cwd_text = why(&got_cwd, &cwd_child.card);
    println!(
        "READBACK child inside: reason_has_process_in_use={}",
        cwd_text.contains("process_in_use")
    );
    assert!(cwd_text.contains("process_in_use"), "{cwd_text}: {got_cwd}");
    assert!(
        cwd_child.wt.is_dir() && w.registered(&cwd_child.wt),
        "{got_cwd}"
    );
    drop(sleeper_child);

    let got_nm = w.land(&linked_nm.card);
    let _nm_text = why(&got_nm, &linked_nm.card);
    println!(
        "READBACK linked node_modules: folder_present={} link_intact={} target_intact={}",
        linked_nm.wt.is_dir(),
        fs::symlink_metadata(linked_nm.wt.join("node_modules"))
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false),
        fs::read_to_string(nm_outside.join("pkg/package.json")).unwrap_or_default() == "{}\n",
    );
    assert!(
        linked_nm.wt.is_dir() && w.registered(&linked_nm.wt),
        "{got_nm}"
    );
    assert!(fs::symlink_metadata(linked_nm.wt.join("node_modules"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        fs::read_to_string(nm_outside.join("pkg/package.json")).unwrap(),
        "{}\n",
        "{got_nm}"
    );

    let got_next = w.land(&linked_next.card);
    let _next_text = why(&got_next, &linked_next.card);
    println!(
        "READBACK linked .next: folder_present={} link_intact={} target_intact={}",
        linked_next.wt.is_dir(),
        fs::symlink_metadata(linked_next.wt.join(".next"))
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false),
        fs::read_to_string(next_outside.join("bundle.js")).unwrap_or_default() == "out\n",
    );
    assert!(
        linked_next.wt.is_dir() && w.registered(&linked_next.wt),
        "{got_next}"
    );
    assert!(fs::symlink_metadata(linked_next.wt.join(".next"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        fs::read_to_string(next_outside.join("bundle.js")).unwrap(),
        "out\n",
        "{got_next}"
    );
}

// ---- AC-14: the accepted folders of a landing --------------------------------------------------

/// Merges the worktree's own commit into the integration tip, so its head is an ancestor, and
/// moves `main` (the checkout's HEAD) onto it, so the branch is merged for `git branch -d` too.
fn merge_wt(w: &World, wt: &Path) {
    let head = git(wt, &["rev-parse", "HEAD"]);
    let tip = w.integ();
    let taken = commit_with(
        &w.project,
        &tip,
        &[&tip, &head],
        "integration takes the fixture worktree",
    );
    git(&w.project, &["update-ref", "refs/heads/integ", &taken]);
    // main holds the merge commit, never a kit's own head: a later kit's merge must not move
    // main backward, or an earlier kit's branch is no longer merged for `git branch -d`.
    git(&w.project, &["update-ref", "refs/heads/main", &taken]);
}

/// A real-looking install: a package, a scoped package, the manager's own file and a `.bin` link.
fn install_at(folder: &Path) {
    let nm = folder.join("node_modules");
    fs::create_dir_all(nm.join("pkg")).unwrap();
    fs::write(nm.join("pkg/package.json"), "{}\n").unwrap();
    fs::write(nm.join("pkg/index.js"), "module.exports = 1;\n").unwrap();
    fs::create_dir_all(nm.join("@scope/lib")).unwrap();
    fs::write(nm.join("@scope/lib/package.json"), "{}\n").unwrap();
    fs::write(nm.join(".package-lock.json"), "{}\n").unwrap();
    std::os::unix::fs::symlink("pkg/index.js", nm.join(".bin-tool")).unwrap();
}

/// A bundle folder of a build output at `folder`.
fn build_output(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("bundle.js"), "out\n").unwrap();
}

/// Tracks `files` in the worktree and commits them (call [`merge_wt`] after).
fn track(wt: &Path, files: &[(&str, &str)]) {
    for (path, body) in files {
        fs::create_dir_all(wt.join(path).parent().unwrap()).unwrap();
        fs::write(wt.join(path), body).unwrap();
        git(wt, &["add", path]);
    }
    git(wt, &["commit", "-q", "-m", "package files"]);
}

/// AC-14: a top-level `node_modules` with a tracked, unchanged lock file goes with the landing.
#[test]
fn install_rule_a_top_level_node_modules_goes_with_the_landing() {
    let w = World::new();
    let k = w.kit_card("install-top");
    exclude(&w, "node_modules");
    track(
        &k.wt,
        &[("package.json", "{}\n"), ("package-lock.json", "{}\n")],
    );
    install_at(&k.wt);
    merge_wt(&w, &k.wt);
    let got = w.land(&k.card);
    w.assert_removed(&got, &k);
    assert!(!k.wt.exists(), "{got}");
}

/// AC-14: a workspace `node_modules` goes when its lock file is beside it or at the root.
#[test]
fn install_rule_a_workspace_node_modules_goes_with_a_lock_beside_or_above() {
    let w = World::new();
    exclude(&w, "node_modules");
    let k = w.kit_card("install-beside");
    track(
        &k.wt,
        &[
            ("apps/web/package.json", "{}\n"),
            ("apps/web/package-lock.json", "{}\n"),
        ],
    );
    install_at(&k.wt.join("apps/web"));
    merge_wt(&w, &k.wt);
    let k2 = w.kit_card("install-above");
    // A tracked file inside `apps/web`: with only an ignored folder inside, git reports the
    // whole folder as one untracked entry and no ignored entry is listed.
    track(
        &k2.wt,
        &[
            ("package.json", "{}\n"),
            ("package-lock.json", "{}\n"),
            ("apps/web/.gitkeep", "\n"),
        ],
    );
    install_at(&k2.wt.join("apps/web"));
    merge_wt(&w, &k2.wt);
    let got = w.land(&k.card);
    w.assert_removed(&got, &k);
    let got2 = w.land(&k2.card);
    w.assert_removed(&got2, &k2);
}

/// AC-14 (D-10, B): a `.next`, a `.turbo` and a `.astro`, at the top and below a workspace
/// folder, go with the landing when a tracked `package.json` stands beside them.
#[test]
fn install_rule_a_build_output_goes_with_a_tracked_package_json_beside_it() {
    let w = World::new();
    let k = w.kit_card("build-output");
    for name in ["node_modules", ".next", ".turbo", ".astro"] {
        exclude(&w, name);
    }
    track(
        &k.wt,
        &[("package.json", "{}\n"), ("apps/web/package.json", "{}\n")],
    );
    for name in [".next", ".turbo", ".astro"] {
        fs::create_dir_all(k.wt.join(name)).unwrap();
        fs::write(k.wt.join(format!("{name}/bundle.js")), "out\n").unwrap();
        fs::create_dir_all(k.wt.join(format!("apps/web/{name}"))).unwrap();
        fs::write(k.wt.join(format!("apps/web/{name}/bundle.js")), "out\n").unwrap();
    }
    merge_wt(&w, &k.wt);
    let got = w.land(&k.card);
    w.assert_removed(&got, &k);
}

/// AC-14: a `.next` whose neighbouring `package.json` is on disk but not tracked is no accepted
/// folder. The file is an ignored copy of the primary's, so nothing else keeps the worktree.
#[test]
fn install_rule_a_build_output_beside_an_untracked_package_json_keeps_the_worktree() {
    let w = World::new();
    exclude(&w, ".next");
    exclude(&w, "apps/web/package.json");
    let k = w.kit_card("doubt-untracked-package");
    // A tracked file keeps `apps/web/` from being listed as one ignored folder.
    track(&k.wt, &[("apps/web/src.js", "x\n")]);
    fs::create_dir_all(w.project.join("apps/web")).unwrap();
    fs::write(w.project.join("apps/web/package.json"), "{}\n").unwrap();
    fs::write(k.wt.join("apps/web/package.json"), "{}\n").unwrap();
    build_output(&k.wt.join("apps/web/.next"));
    merge_wt(&w, &k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert!(k.wt.join("apps/web/.next/bundle.js").is_file(), "{got}");
}

/// AC-14: an accepted folder is not accepted on doubt, and the worktree keeps the folder whole:
/// a linked `node_modules`, no lock file, an untracked lock file, a lock file hidden by
/// `assume-unchanged`, a tracked file inside and a stray file at its top.
#[test]
fn install_rule_doubt_keeps_the_worktree_and_the_folder_whole() {
    let w = World::new();
    exclude(&w, "node_modules");
    // A linked node_modules.
    let k = w.kit_card("doubt-linked");
    track(
        &k.wt,
        &[("package.json", "{}\n"), ("package-lock.json", "{}\n")],
    );
    let outside = w.outside("shared-modules");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, k.wt.join("node_modules")).unwrap();
    merge_wt(&w, &k.wt);
    // No lock file anywhere.
    let k2 = w.kit_card("doubt-no-lock");
    track(&k2.wt, &[("package.json", "{}\n")]);
    install_at(&k2.wt);
    merge_wt(&w, &k2.wt);
    // A tracked file inside the folder.
    let k4 = w.kit_card("doubt-tracked-inside");
    track(
        &k4.wt,
        &[("package.json", "{}\n"), ("package-lock.json", "{}\n")],
    );
    install_at(&k4.wt);
    fs::write(k4.wt.join("node_modules/pkg/vendored.js"), "mine\n").unwrap();
    git(&k4.wt, &["add", "-f", "node_modules/pkg/vendored.js"]);
    git(&k4.wt, &["commit", "-q", "-m", "vendored"]);
    merge_wt(&w, &k4.wt);
    // A stray file at the top of the folder.
    let k5 = w.kit_card("doubt-stray-top");
    track(
        &k5.wt,
        &[("package.json", "{}\n"), ("package-lock.json", "{}\n")],
    );
    install_at(&k5.wt);
    fs::write(k5.wt.join("node_modules/memo.md"), "mine\n").unwrap();
    merge_wt(&w, &k5.wt);
    // An untracked (ignored) lock file. Its exclude sits after the tracks above: the exclude
    // would make their `git add package-lock.json` refuse.
    let k3 = w.kit_card("doubt-untracked-lock");
    exclude(&w, "package-lock.json");
    track(&k3.wt, &[("package.json", "{}\n")]);
    fs::write(k3.wt.join("package-lock.json"), "{}\n").unwrap();
    install_at(&k3.wt);
    merge_wt(&w, &k3.wt);

    // Every setup sits before the first landing: a hand move of the integration branch between
    // two landings is a drift the landing refuses.
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert!(outside.is_dir());
    let got2 = w.land(&k2.card);
    w.assert_kept(&got2, &k2, "ignored_files_outside_build_output");
    assert!(k2.wt.join("node_modules/pkg/index.js").is_file(), "{got2}");
    let got3 = w.land(&k3.card);
    w.assert_kept(&got3, &k3, "ignored_files_outside_build_output");
    assert!(k3.wt.join("node_modules/pkg/index.js").is_file(), "{got3}");
    let got4 = w.land(&k4.card);
    // The vendored file is committed, so the tree is clean: the install is refused by the
    // tracked-path check and the folder's other files count as kept census entries.
    w.assert_kept(&got4, &k4, "ignored_files_outside_build_output");
    assert!(
        k4.wt.join("node_modules/pkg/vendored.js").is_file(),
        "{got4}"
    );
    let got5 = w.land(&k5.card);
    w.assert_kept(&got5, &k5, "ignored_files_outside_build_output");
    assert!(k5.wt.join("node_modules/memo.md").is_file(), "{got5}");
}

/// AC-14: a lock file whose change `assume-unchanged` hides keeps the worktree: the index tag is
/// `h`, not `H`, so the folder is no accepted folder.
#[test]
fn install_rule_a_lock_hidden_by_assume_unchanged_keeps_the_worktree() {
    let w = World::new();
    let k = w.kit_card("doubt-assume-unchanged");
    exclude(&w, "node_modules");
    track(
        &k.wt,
        &[("package.json", "{}\n"), ("package-lock.json", "{}\n")],
    );
    install_at(&k.wt);
    fs::write(k.wt.join("package-lock.json"), "{\"changed\": true}\n").unwrap();
    git(
        &k.wt,
        &["update-index", "--assume-unchanged", "package-lock.json"],
    );
    merge_wt(&w, &k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert!(k.wt.is_dir() && w.registered(&k.wt), "{got}");
    assert_eq!(
        fs::read_to_string(k.wt.join("package-lock.json")).unwrap(),
        "{\"changed\": true}\n",
        "the folder was taken: {got}"
    );
}

// ---- Doubt keeps the worktree -------------------------------------------------------------------

/// REQ-7: a lock file of a sibling subpackage is neither beside nor above the folder.
#[test]
fn install_rule_a_sibling_lock_accepts_no_install() {
    let w = World::new();
    exclude(&w, "node_modules");
    let k = w.kit_card("doubt-sibling-lock");
    track(
        &k.wt,
        &[
            ("apps/web/package.json", "{}\n"),
            ("apps/other/package-lock.json", "{}\n"),
        ],
    );
    install_at(&k.wt.join("apps/web"));
    merge_wt(&w, &k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert!(
        k.wt.join("apps/web/node_modules/pkg/index.js").is_file(),
        "{got}"
    );
}

/// REQ-7: a `package.json` of a parent folder is not beside the build output.
#[test]
fn install_rule_a_package_json_above_accepts_no_build_output() {
    let w = World::new();
    exclude(&w, ".next");
    let k = w.kit_card("doubt-package-above");
    track(
        &k.wt,
        &[("package.json", "{}\n"), ("apps/web/src.js", "x\n")],
    );
    build_output(&k.wt.join("apps/web/.next"));
    merge_wt(&w, &k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert!(k.wt.join("apps/web/.next/bundle.js").is_file(), "{got}");
}

/// REQ-2: a refused build output keeps the worktree even when every file in it is one the
/// per-file rules call safe.
#[test]
fn install_rule_a_refused_build_output_with_only_logs_keeps_the_worktree() {
    let w = World::new();
    exclude(&w, ".next");
    let k = w.kit_card("doubt-refused-logs");
    put(&k.wt.join(".next/run.log"), "mine\n");
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert!(k.wt.join(".next/run.log").is_file(), "{got}");
}

/// REQ-3: a tracked change that `git status` does not show keeps the worktree.
#[test]
fn rules_guard_a_hidden_tracked_change_keeps_a_leftover_worktree() {
    for (flag, name) in [
        ("--assume-unchanged", "guard-assume"),
        ("--skip-worktree", "guard-skip"),
    ] {
        let w = World::new();
        let k = w.kit_card(name);
        fill_leftovers(&w, &k);
        git(&k.wt, &["update-index", flag, "a.txt"]);
        put(&k.wt.join("a.txt"), "changed\n");
        let got = w.land(&k.card);
        w.assert_kept(&got, &k, "tracked_changes");
        assert_eq!(
            fs::read_to_string(k.wt.join("a.txt")).unwrap(),
            "changed\n",
            "{got}"
        );
    }
}

/// REQ-12: the verdict cleanup takes no `docs/` file as a record.
#[test]
fn rules_guard_a_verdict_keeps_a_docs_file() {
    let w = World::new();
    exclude(&w, "docs/excerpt.md");
    let k = w.kit_card("verdict-docs");
    let audit = w.detached_outside("audit-docs");
    put(&audit.join("docs/excerpt.md"), "mine\n");
    let got = w.verdict(&k.card, &audit);
    println!("verdict cleanup: {}", got["cleanup"]);
    assert!(audit.join("docs/excerpt.md").is_file(), "{got}");
    assert!(w.registered(&audit), "{got}");
}

/// REQ-4, REQ-6: an earlier run's folder is a record even when it holds a `CACHEDIR.TAG`.
#[test]
fn rules_removed_a_run_folder_with_a_cachedir_tag_is_moved() {
    let w = World::new();
    let k = w.kit_card("leftovers-run-tag");
    let (head12, records) = fill_leftovers(&w, &k);
    put(
        &k.wt
            .join(format!("target/check-affected-{head12}.run-1/CACHEDIR.TAG")),
        "Signature\n",
    );
    let got = w.land(&k.card);
    assert_leftovers_removed(&w, &k, &got, &head12, &records);
}

/// REQ-2: a link in a lane's own `target/` folder keeps the worktree.
#[test]
fn rules_kept_a_link_in_a_lane_folder() {
    let w = World::new();
    let k = w.kit_card("keep-link-lane");
    fill_leftovers(&w, &k);
    let outside = w.outside("keep-link-lane-target");
    put(&outside.join("precious.txt"), "mine\n");
    put(&k.wt.join("target/agent-7/note.txt"), "note\n");
    std::os::unix::fs::symlink(&outside, k.wt.join("target/agent-7/out")).unwrap();
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");
    assert_eq!(
        fs::read_to_string(outside.join("precious.txt")).unwrap(),
        "mine\n"
    );
}

/// REQ-8: a primary folder that is a link back into the worktree makes no copy: the file is
/// the only one and stays.
#[test]
fn rules_kept_an_env_whose_primary_folder_is_a_link() {
    let w = World::new();
    exclude(&w, "conf");
    let k = w.kit_card("keep-env-link");
    put(&k.wt.join("conf/.env"), "A=1\n");
    std::os::unix::fs::symlink(k.wt.join("conf"), w.project.join("conf")).unwrap();
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "secret_name");
    assert!(k.wt.join("conf/.env").is_file(), "{got}");
}

/// The preservation check itself: a retargeted link and a link swapped for a folder differ.
#[test]
fn listing_tells_a_retargeted_link_apart() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    fs::create_dir_all(&root).unwrap();
    let at = root.join("link");
    std::os::unix::fs::symlink("one", &at).unwrap();
    let first = listing(&root);
    fs::remove_file(&at).unwrap();
    std::os::unix::fs::symlink("two", &at).unwrap();
    assert_ne!(listing(&root), first, "a retargeted link looks the same");
    fs::remove_file(&at).unwrap();
    fs::create_dir(&at).unwrap();
    assert_ne!(listing(&root), first, "a folder looks like the link");
    // The same link, other bytes behind it: a file, then a folder.
    fs::remove_dir(&at).unwrap();
    let behind = dir.path().join("behind");
    fs::create_dir_all(&behind).unwrap();
    fs::write(behind.join("file"), "one\n").unwrap();
    for target in [behind.join("file"), behind.clone()] {
        let _ = fs::remove_file(&at);
        std::os::unix::fs::symlink(&target, &at).unwrap();
        fs::write(behind.join("file"), "one\n").unwrap();
        let first = listing(&root);
        fs::write(behind.join("file"), "").unwrap();
        assert_ne!(listing(&root), first, "emptied behind {}", target.display());
    }
}

/// REQ-2, REQ-12: a file cargo did not write in a tagged build folder keeps the worktree at a
/// landing. The default plan, the sweep's and the removal preview's read the folder as before.
#[test]
fn rules_kept_a_stray_file_in_a_tagged_build_folder() {
    let w = World::new();
    exclude(&w, "target/");
    let k = w.kit_card("doubt-tagged");
    put(&k.wt.join("target/audit-x/CACHEDIR.TAG"), "tag\n");
    put(&k.wt.join("target/audit-x/.rustc_info.json"), "{}\n");
    put(&k.wt.join("target/audit-x/debug/.cargo-lock"), "");
    put(&k.wt.join("target/audit-x/debug/app"), "bin\n");
    put(&k.wt.join("target/audit-x/findings.json"), "{}\n");
    let before = listing(&k.wt);
    let got = w.land(&k.card);
    w.assert_kept(&got, &k, "ignored_files_outside_build_output");
    assert_eq!(listing(&k.wt), before, "the worktree changed: {got}");

    // Added after the landing, so the stray file alone kept the worktree there. A receipt
    // folder under a cargo tag is a record for a whole removal, cargo's otherwise.
    let receipt = "target/check-affected-0123456789ab";
    put(&k.wt.join(receipt).join("CACHEDIR.TAG"), "tag\n");

    for pace in [
        Pace {
            only: vec![k.wt.clone()],
            ..Pace::default()
        },
        Pace {
            trim_place: true,
            claude_place_only: true,
            ..Pace::default()
        },
        Pace {
            only: vec![k.wt.clone()],
            remove_place: true,
            ..Pace::default()
        },
    ] {
        let plan = plan_of(
            &w,
            &pace,
            &[],
            Duration::from_millis(worktree_gc::DEFAULT_BUDGET_MS),
        );
        let c = candidate(&plan, "doubt-tagged");
        if pace.remove_place {
            assert!(c["ignored_kept"].to_string().contains(receipt), "{c}");
            assert!(
                !c["ignored_kept"].to_string().contains("findings.json"),
                "{c}"
            );
        } else {
            assert_eq!(c["ignored_kept"], json!([]), "{c}");
        }
        if !pace.remove_place && !pace.trim_place {
            assert!(c["trim_paths"].to_string().contains(receipt), "{c}");
        }
    }
}
