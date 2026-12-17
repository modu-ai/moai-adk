//! `moai card take` records the worktree as an absolute path, and `moai card repair` lets the
//! holder of a live reservation correct the branch or the worktree path it recorded
//! (SPEC-20261127-reservation-repair). Every test runs the binary on a temporary HOME and a
//! temporary repository whose integration branch is `integ`; the lane works in a linked worktree
//! on `lane`.

mod common;
use common::home::TempHome;
use moai_cli::ledger;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
/// The leader session: `card finish --by leader` is accepted only from the session of the
/// registry's live leader entry (SPEC-20261217-session-registry-cleanup REQ-1).
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const WORKTREE_KEY: &str = "0123456789ab";

fn profile() -> Vec<u8> {
    json!({
        "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
        "development_methods": ["sdd"], "hosts": ["claude"],
        "work_flow": {"flow": "m-flow", "integration_branch": "integ"},
    })
    .to_string()
    .into_bytes()
}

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

fn signed(subject: &str) -> String {
    format!(
        "{subject}\n\nMoai-Spec: SPEC-20261127-fixture\nMoai-Session: {S_A}:{WORKTREE_KEY}\nMoai-Verified: none"
    )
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

fn dump_tables(conn: &Connection, tables: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for table in tables {
        let mut st = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
            .unwrap();
        let n = st.column_count();
        let lines: Vec<String> = st
            .query_map([], |r| {
                let mut line = format!("{table}:");
                for i in 0..n {
                    line.push_str(&format!("{:?}|", r.get_ref(i)?));
                }
                Ok(line)
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        out.extend(lines);
    }
    out
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    /// The lane's linked worktree on `lane`, a sibling folder of the home's other folders.
    wt: PathBuf,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "integ"]);
        fs::write(project.join("a.txt"), "a\n").unwrap();
        fs::write(project.join(".gitignore"), "target/\n").unwrap();
        git(&project, &["add", "a.txt", ".gitignore"]);
        git(&project, &["commit", "-q", "-m", "init"]);
        let wt = home.path().join("lane-wt");
        git(
            &project,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane",
                wt.to_str().unwrap(),
                "integ",
            ],
        );
        World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            wt,
        }
    }

    /// The top of the lane worktree as the product records and prints it. Git spells it with
    /// `/` on Windows; the product writes the platform's own separators, so the components are
    /// joined again (the same string on unix).
    fn top(&self) -> String {
        PathBuf::from(git(&self.wt, &["rev-parse", "--show-toplevel"]))
            .components()
            .collect::<PathBuf>()
            .to_str()
            .unwrap()
            .to_string()
    }

    /// `moai card <args>` as `session` from the folder `cwd` (the test's own folder when `None`).
    fn card_in(&self, session: Option<&str>, cwd: Option<&Path>, args: &[&str]) -> Output {
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile()).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        let mut cmd: Command = self.home.command(&all);
        cmd.env("MOAI_GIT_BIN", common::git::git_executable());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_in(session, None, args)
    }

    /// `session-register --name leader --mode leader` as the leader session, so a `card finish
    /// --by leader` of `S_LEAD` passes the leader gate.
    fn register_leader(&self) {
        let mut cmd: Command = self.home.command(&[
            "session-register",
            self.p.as_str(),
            "--name",
            "leader",
            "--mode",
            "leader",
        ]);
        cmd.env("MOAI_GIT_BIN", common::git::git_executable());
        cmd.env(SESSION_VAR, S_LEAD);
        cmd.stdin(Stdio::null());
        let out = cmd.output().expect("run moai");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A `ready` task card with one criterion.
    fn ready_card(&self) -> String {
        let added = result(&self.card(
            None,
            &[
                "add", "--title", "fixture", "--kind", "task", "--scope", "docs/a/", "--ac", "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        result(&self.card(None, &["ready", &name]));
        name
    }

    /// A card taken by `S_A` in the lane worktree (an absolute path) on `branch`.
    fn taken(&self, branch: &str) -> (String, i64) {
        let name = self.ready_card();
        let took = result(&self.card(
            Some(S_A),
            &[
                "take",
                &name,
                "--worktree",
                self.wt.to_str().unwrap(),
                "--branch",
                branch,
            ],
        ));
        (name, took["reservation"]["generation"].as_i64().unwrap())
    }

    fn shown(&self, card: &str) -> Value {
        result(&self.card(None, &["show", card]))
    }

    /// The tables a call may write, as text, for a before and after comparison.
    fn dump(&self) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        dump_tables(
            l.conn(),
            &[
                "card",
                "card_ac",
                "card_note",
                "reservation",
                "reservation_scope",
                "event",
            ],
        )
    }

    /// The payloads of the `card.repair` events, oldest first, with their actor.
    fn repair_events(&self) -> Vec<(String, Value)> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare("SELECT actor, payload FROM event WHERE kind = 'card.repair' ORDER BY rowid")
            .unwrap();
        st.query_map([], |r| {
            let payload: String = r.get(1)?;
            Ok((
                r.get::<_, String>(0)?,
                serde_json::from_str(&payload).unwrap(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// Makes the reservation of `card` record `worktree` as it is, the way a take before
    /// SPEC-20261127-reservation-repair left a relative path.
    fn force_worktree(&self, card: &str, worktree: &str) {
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let mut w = ledger::open_write(self.home.path(), "demo").unwrap();
        w.with_write_tx(|tx, _| {
            tx.execute(
                "UPDATE reservation SET worktree = ?2 WHERE card_id = ?1",
                rusqlite::params![id, worktree],
            )?;
            Ok(())
        })
        .unwrap();
    }

    /// Ends the lease of the reservation of `card` one second ago.
    fn end_lease(&self, card: &str) {
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let mut w = ledger::open_write(self.home.path(), "demo").unwrap();
        w.with_write_tx(|tx, now| {
            tx.execute(
                "UPDATE reservation SET lease_until = ?2 WHERE card_id = ?1",
                rusqlite::params![id, now - 1],
            )?;
            Ok(())
        })
        .unwrap();
    }

    /// Asserts a refusal that wrote nothing: exit 1, `ok` false, a message that holds every
    /// needle and the ledger as it was. Returns the message.
    fn refuse(&self, out: &Output, needles: &[&str], before: &[String]) -> String {
        assert_eq!(
            out.status.code(),
            Some(1),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v = envelope(out);
        assert_eq!(v["ok"], json!(false), "{v}");
        let message = v["error"]["message"].as_str().unwrap().to_string();
        for needle in needles {
            assert!(
                message.contains(needle),
                "the reason lacks {needle}: {message}"
            );
        }
        assert_eq!(&self.dump(), before, "the refused call wrote to the ledger");
        message
    }
}

/// AC-1: a relative `--worktree` is recorded as the absolute path of the checkout's top, resolved
/// against the folder the command runs in; a folder that is missing, not a checkout, or not the
/// top of one is refused with the resolved path named and nothing is written. An absolute path
/// is recorded as it was given.
#[test]
fn take_records_a_relative_worktree_as_an_absolute_path() {
    let w = World::new();
    let card = w.ready_card();
    let took = result(&w.card_in(
        Some(S_A),
        Some(w.home.path()),
        &["take", &card, "--worktree", "lane-wt", "--branch", "lane"],
    ));
    let recorded = took["reservation"]["worktree"].as_str().unwrap();
    assert!(Path::new(recorded).is_absolute(), "{took}");
    assert_eq!(recorded, w.top(), "{took}");
    assert_eq!(w.shown(&card)["reservation"]["worktree"], json!(w.top()));

    // An absolute path is recorded exactly as it was given.
    let other = w.ready_card();
    let given = w.wt.to_str().unwrap();
    let took = result(&w.card_in(
        Some(S_A),
        Some(w.home.path()),
        &["take", &other, "--worktree", given],
    ));
    assert_eq!(took["reservation"]["worktree"], json!(given), "{took}");

    // Refusals: each leaves the ledger as it was and names the folder it resolved to.
    fs::create_dir_all(w.home.path().join("plain")).unwrap();
    fs::create_dir_all(w.wt.join("docs")).unwrap();
    for (rel, why) in [
        ("missing", "is not an existing folder"),
        ("plain", "is not the top of a git checkout"),
        ("lane-wt/docs", "is not the top of a git checkout"),
    ] {
        let card = w.ready_card();
        let before = w.dump();
        let out = w.card_in(
            Some(S_A),
            Some(w.home.path()),
            &["take", &card, "--worktree", rel],
        );
        let message = w.refuse(&out, &[why, rel], &before);
        assert!(
            message.contains(w.home.path().file_name().unwrap().to_str().unwrap()),
            "the resolved absolute path is named: {message}"
        );
        assert_eq!(w.shown(&card)["state"], json!("ready"));
    }
}

/// AC-2: the holder corrects the recorded branch; one `card.repair` event names the old value,
/// the new value, `--by` and `--reason`, and nothing else of the reservation changes.
#[test]
fn repair_changes_only_the_recorded_branch() {
    let w = World::new();
    let (card, g) = w.taken("lane-typo");
    let before = w.shown(&card)["reservation"].clone();
    assert_eq!(before["branch"], json!("lane-typo"));
    let g = g.to_string();

    let done = result(&w.card(
        Some(S_A),
        &[
            "repair",
            &card,
            "--generation",
            &g,
            "--branch",
            "lane",
            "--by",
            "eli",
            "--reason",
            "the branch was cut again under its right name",
        ],
    ));
    assert_eq!(done["action"], json!("repair"), "{done}");
    assert_eq!(done["events"], json!(1), "{done}");

    let after = w.shown(&card)["reservation"].clone();
    assert_eq!(after["branch"], json!("lane"), "{after}");
    let mut same_before = before.clone();
    let mut same_after = after.clone();
    for v in [&mut same_before, &mut same_after] {
        let o = v.as_object_mut().unwrap();
        o.remove("branch");
        o.remove("updated_at");
    }
    assert_eq!(
        same_before, same_after,
        "scope, lease, generation, holder and worktree stay"
    );

    let events = w.repair_events();
    assert_eq!(events.len(), 1, "{events:?}");
    let (actor, payload) = &events[0];
    assert_eq!(actor, "eli");
    assert_eq!(
        payload["branch"],
        json!({"from": "lane-typo", "to": "lane"})
    );
    assert_eq!(payload["by"], json!("eli"), "{payload}");
    assert_eq!(
        payload["reason"],
        json!("the branch was cut again under its right name")
    );
    assert!(payload.get("worktree").is_none(), "{payload}");
    assert_eq!(payload["generation"], json!(g.parse::<i64>().unwrap()));
}

/// AC-3: a reservation that recorded a relative worktree stops `card submit`; `card repair
/// --worktree <absolute path>` makes the same submit run at that path and send the card to review.
#[test]
fn repair_makes_a_relative_reservation_submittable() {
    let w = World::new();
    let (card, g) = w.taken("lane");
    let gen = g.to_string();
    result(&w.card(
        Some(S_A),
        &[
            "criterion",
            &card,
            "1",
            "--generation",
            &gen,
            "--met",
            "--evidence",
            "the fixture test",
        ],
    ));
    fs::create_dir_all(w.wt.join("docs/a")).unwrap();
    fs::write(w.wt.join("docs/a/x.txt"), "x\n").unwrap();
    git(&w.wt, &["add", "docs/a/x.txt"]);
    git(&w.wt, &["commit", "-q", "-m", &signed("the lane change")]);
    let head = git(&w.wt, &["rev-parse", "HEAD"]);
    let base = git(&w.project, &["rev-parse", "integ"]);
    let receipt = w.wt.join(format!("target/check-affected-{}", &head[..12]));
    fs::create_dir_all(&receipt).unwrap();
    fs::write(
        receipt.join("summary.txt"),
        format!(
            "check-affected base={} head={} targets=3 scans=listed:0 selection=card test-threads=5 diff_check=0 fmt=0 clippy=0 test=0 result=PASS\n",
            &base[..12],
            &head[..12]
        ),
    )
    .unwrap();

    // The reservation as an earlier take left it: the worktree is a relative path.
    w.force_worktree(&card, "lane-wt");
    let before = w.dump();
    let out = w.card(Some(S_A), &["submit", &card, "--generation", &gen]);
    let message = w.refuse(&out, &["lane-wt"], &before);
    assert!(
        message.contains("is not a folder") || message.contains("cannot change to"),
        "{message}"
    );

    result(&w.card(
        Some(S_A),
        &[
            "repair",
            &card,
            "--generation",
            &gen,
            "--worktree",
            &w.top(),
            "--by",
            "eli",
            "--reason",
            "the take recorded a relative path",
        ],
    ));
    assert_eq!(w.shown(&card)["reservation"]["worktree"], json!(w.top()));
    let events = w.repair_events();
    assert_eq!(events[0].1["worktree"]["from"], json!("lane-wt"));
    assert_eq!(events[0].1["worktree"]["to"], json!(w.top()));

    let submitted = result(&w.card(Some(S_A), &["submit", &card, "--generation", &gen]));
    assert_eq!(submitted["head"], json!(head), "{submitted}");
    assert_eq!(submitted["state"], json!("review"), "{submitted}");
}

/// AC-4: a session that does not hold the reservation, a stale generation, an ended lease, a
/// card nobody holds, a relative or missing path, a folder that is not the top of a checkout, a
/// branch name git refuses, a call with no value and a bad reason are each refused and the ledger
/// is as it was.
#[test]
fn repair_refusals_write_nothing() {
    let w = World::new();
    let (card, g) = w.taken("lane");
    let gen = g.to_string();
    fs::create_dir_all(w.home.path().join("plain")).unwrap();
    fs::create_dir_all(w.wt.join("docs")).unwrap();
    let top = w.top();
    let docs = w.wt.join("docs");
    let plain = w.home.path().join("plain");
    let long = "x".repeat(501);
    let repair = |session: &str, generation: &str, extra: &[&str]| -> Output {
        let mut args = vec![
            "repair",
            card.as_str(),
            "--generation",
            generation,
            "--by",
            "eli",
        ];
        args.extend_from_slice(extra);
        w.card(Some(session), &args)
    };

    let before = w.dump();
    // Who and which reservation.
    let out = repair(S_B, &gen, &["--branch", "x", "--reason", "r"]);
    w.refuse(&out, &["held by"], &before);
    let out = repair(S_A, "7", &["--branch", "x", "--reason", "r"]);
    w.refuse(&out, &["generation"], &before);
    let nobody = w.ready_card();
    let before_nobody = w.dump();
    let out = w.card(
        Some(S_A),
        &[
            "repair",
            &nobody,
            "--generation",
            "1",
            "--branch",
            "x",
            "--by",
            "eli",
            "--reason",
            "r",
        ],
    );
    w.refuse(&out, &[], &before_nobody);

    // The new values.
    let before = w.dump();
    let out = repair(S_A, &gen, &["--worktree", "lane-wt", "--reason", "r"]);
    w.refuse(&out, &["absolute"], &before);
    let missing = w.home.path().join("missing");
    let out = repair(
        S_A,
        &gen,
        &["--worktree", missing.to_str().unwrap(), "--reason", "r"],
    );
    w.refuse(&out, &["is not an existing folder"], &before);
    let out = repair(
        S_A,
        &gen,
        &["--worktree", plain.to_str().unwrap(), "--reason", "r"],
    );
    w.refuse(&out, &["is not the top of a git checkout"], &before);
    let out = repair(
        S_A,
        &gen,
        &["--worktree", docs.to_str().unwrap(), "--reason", "r"],
    );
    w.refuse(&out, &["is not the top of a git checkout", &top], &before);
    for bad in [
        "has space",
        "a..b",
        "-x",
        "refs/heads/x",
        "x.lock",
        "",
        "a~b",
    ] {
        let out = repair(S_A, &gen, &["--branch", bad, "--reason", "r"]);
        w.refuse(&out, &["--branch"], &before);
    }
    let out = repair(S_A, &gen, &["--reason", "r"]);
    w.refuse(&out, &["--branch", "--worktree"], &before);

    // The reason.
    for bad in ["", "   ", long.as_str(), "password=hunter2hunter2"] {
        let out = repair(S_A, &gen, &["--branch", "x", "--reason", bad]);
        w.refuse(&out, &["--reason"], &before);
    }

    // A lease that has ended: the holder renews first.
    w.end_lease(&card);
    let before = w.dump();
    let out = repair(S_A, &gen, &["--branch", "x", "--reason", "r"]);
    w.refuse(&out, &["lease"], &before);

    assert!(w.repair_events().is_empty(), "no refusal left an event");
}

impl World {
    /// A card taken, sent to review with its paths given back, and recorded as landed (the
    /// `card.landed` event) while its reservation row stays `held` — the
    /// landed-but-unfinished shape the 23 review cards hold today. Returns the card name.
    fn landed_review_card(&mut self, branch: &str) -> String {
        let (card, _gen) = self.taken(branch);
        result(&self.card(Some(S_A), &["review", &card, "--generation", "1"]));
        // The head the finish reads authors from: one signed commit on the integration
        // branch (its `Moai-Session` trailer names S_A, the session that finishes).
        git(
            &self.project,
            &[
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                &signed("the landed head"),
            ],
        );
        let head = git(&self.project, &["rev-parse", "integ"]);
        result(&self.card(None, &["landed", &card, "--head", &head, "--by", "user"]));
        // The finish of a repository-changing card reads a PASS verdict of the landed
        // head: the fixture card is docs-only (tier 0), so the verdict needs no receipt.
        result(&self.card(
            Some(S_B),
            &[
                "verdict",
                &card,
                "--head",
                &head,
                "--base",
                &git(&self.project, &["rev-parse", "integ~1"]),
                "--verdict",
                "pass",
                "--tier",
                "0",
                "--evidence",
                "the fixture's own green run",
            ],
        ));
        card
    }

    /// A [`landed_review_card`] whose reservation a landing released — the state
    /// SPEC-20261210-landed-reservations REQ-4 leaves behind (the card open, no held
    /// reservation).
    fn released_review_card(&mut self, branch: &str) -> String {
        let card = self.landed_review_card(branch);
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let mut l = ledger::open_write(self.home.path(), "demo").unwrap();
        l.with_write_tx(|tx, now| {
            tx.execute(
                "UPDATE reservation SET status = 'released', updated_at = ?1 \
                 WHERE card_id = ?2 AND status = 'held'",
                params![now, id],
            )?;
            Ok(())
        })
        .unwrap();
        card
    }

    /// Whether the card holds a `held` reservation (0 when it does not).
    fn held_reservations_of(&self, card: &str) -> i64 {
        let id: i64 = card.trim_start_matches("C-").parse().unwrap();
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let n: i64 = l
            .conn()
            .query_row(
                "SELECT count(*) FROM reservation \
                 WHERE card_id = ?1 AND status = 'held'",
                [id],
                |r| r.get::<_, i64>(0),
            )
            .unwrap();
        n
    }
}

/// C-953 (REQ-6): a released card whose verification criterion is measured met closes
/// without a held reservation — the close needs no reservation, and the reservation row
/// stays released.
#[test]
fn a_released_card_closes_when_its_criterion_is_measured_met() {
    let mut w = World::new();
    let card = w.released_review_card("c953close");
    assert_eq!(w.held_reservations_of(&card), 0);
    w.register_leader();
    let finished = result(&w.card(
        Some(S_LEAD),
        &[
            "finish",
            &card,
            "--generation",
            "1",
            "--by",
            "leader",
            "--met",
            "1=<ci run green>",
        ],
    ));
    assert_eq!(finished["closed"], json!(true), "{finished}");
    assert_eq!(
        finished["released"],
        json!(false),
        "no held reservation to release: {finished}"
    );
    assert_eq!(w.shown(&card)["state"], json!("done"));
    assert_eq!(w.held_reservations_of(&card), 0);
}

/// C-953 (REQ-7): a failed verification is recorded as a new card — the follow-up names
/// the failure, the released card keeps its record (review, the criterion open), and
/// nothing holds a reservation. The `card reopen` path needs a holder lease, which a
/// released card has none of, so the new-card path is the one the requirement takes.
#[test]
fn a_failed_verification_is_recorded_as_a_new_card_without_a_reservation() {
    let mut w = World::new();
    let card = w.released_review_card("c953fail");
    assert_eq!(w.held_reservations_of(&card), 0);
    let added = result(&w.card(
        None,
        &[
            "add",
            "--title",
            "the CI verification failed: follow-up",
            "--kind",
            "fix",
            "--scope",
            "docs/a/",
            "--ac",
            "the criterion measured green",
        ],
    ));
    let follow_up = added["name"].as_str().unwrap().to_string();
    // The released card keeps its record: review, the criterion open, no reservation.
    let shown = w.shown(&card);
    assert_eq!(shown["state"], json!("review"));
    assert_eq!(shown["criteria"][0]["status"], json!("open"));
    assert_eq!(w.held_reservations_of(&card), 0);
    assert_eq!(w.shown(&follow_up)["state"], json!("draft"));
}

/// C-953 (REQ-8): the leader's one-shot command releases the held reservation of the
/// review card that carries a landed record and leaves the unlanded one untouched — that
/// is the refusal of its release.
#[test]
fn release_landed_releases_only_the_landed_review_cards() {
    let mut w = World::new();
    let landed = w.landed_review_card("c953landed");
    assert_eq!(w.held_reservations_of(&landed), 1);
    let (unlanded, unlanded_gen) = w.taken("c953unlanded");
    w.card(
        Some(S_A),
        &[
            "review",
            &unlanded,
            "--generation",
            &unlanded_gen.to_string(),
        ],
    );
    assert_eq!(w.held_reservations_of(&unlanded), 1);
    let released = result(&w.card(None, &["release-landed", "--by", "leader"]));
    assert_eq!(released["count"], json!(1), "{released}");
    assert_eq!(
        released["released"][0]["card"],
        json!(landed.clone()),
        "{released}"
    );
    assert_eq!(
        w.held_reservations_of(&landed),
        0,
        "the landed card is released"
    );
    assert_eq!(
        w.held_reservations_of(&unlanded),
        1,
        "the unlanded card keeps its reservation"
    );
    // Without the leader word the command refuses and writes nothing.
    let before = w.dump();
    let out = w.card(None, &["release-landed", "--by", "user"]);
    assert_eq!(out.status.code(), Some(1), "{}", {
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(w.dump(), before, "a refusal writes nothing");
    // The landed card's own reservation is gone, so a second run releases nothing.
    let again = result(&w.card(None, &["release-landed", "--by", "leader"]));
    assert_eq!(again["count"], json!(0), "{again}");
}

/// C-953 (REQ-3): the leader listing's `--landed-unfinished` group names the review cards
/// that carry a landed record and still hold open criteria, with the landed head and the
/// open-criteria count.
#[test]
fn the_leader_listing_shows_the_landed_unfinished_group() {
    let mut w = World::new();
    let landed = w.released_review_card("c953group");
    let (open, _gen) = w.taken("c953openactive");
    let _ = open;
    let listed = result(&w.card(None, &["list", "--landed-unfinished"]));
    let group = &listed["landed_awaiting"];
    let rows = group.as_array().expect("the group is an array");
    assert_eq!(rows.len(), 1, "only the landed review card: {group}");
    assert_eq!(rows[0]["card"], json!(landed.clone()), "{group}");
    assert!(rows[0]["landed_head"].as_str().is_some(), "{group}");
    assert_eq!(rows[0]["open_criteria"], json!(1), "{group}");
}
