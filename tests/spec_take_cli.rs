//! SDD-7 (SPEC-20261118-spec-take): `moai spec take <SPEC-ID>` starts work on a SPEC — checks
//! it, creates or switches to its branch `spec/<slug>-<yyyymmdd>`, links a card on request and
//! prints the next commands. Push and draft PR run only when asked. Everything happens in a
//! temporary HOME, a temporary repository, a local bare repository as the remote and a fake
//! `gh`: never the network, the real HOME or the real ledger.

mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::Value;
use std::fs;
#[cfg(unix)] // only the unix-only test's fake gh takes a Path
use std::path::Path;
use std::path::PathBuf;
use std::process::Output;

const BRANCH: &str = "spec/login-fix-20261117";

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{} / {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn ok(out: &Output) -> Value {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    v["result"].clone()
}

fn refused(out: &Output) -> String {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(1), "{v}");
    v["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// A HOME, a registered ledger and a git repository `demo` on branch `main` with one commit.
struct World {
    home: TempHome,
    project: PathBuf,
}

impl World {
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        let w = World { home, project };
        w.git(&["init", "-q", "-b", "main"]);
        fs::write(w.project.join("a.txt"), "a\n").unwrap();
        w.git(&["add", "-A"]);
        w.commit("init");
        w
    }

    fn p(&self) -> &str {
        self.project.to_str().unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        common::git::git(&self.project, args)
    }

    fn commit(&self, message: &str) {
        common::git::git_ok(
            &self.project,
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "-m",
                message,
            ],
        );
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut cmd = self.home.command(args);
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.output().expect("run moai")
    }

    /// `moai spec take <id> --project P <extra>`.
    fn take(&self, id: &str, extra: &[&str], env: &[(&str, &str)]) -> Output {
        let mut all = vec!["spec", "take", id, "--project", self.p()];
        all.extend_from_slice(extra);
        self.run(&all, env)
    }

    /// A draft SPEC `SPEC-20261117-<slug>` that passes `spec check` (placeholders filled).
    fn draft_spec(&self, slug: &str) -> String {
        let r = ok(&self.run(
            &[
                "spec",
                "new",
                slug,
                "--title",
                "Login fix",
                "--minimal",
                "--date",
                "2026-11-17",
                "--project",
                self.p(),
            ],
            &[],
        ));
        let id = r["id"].as_str().unwrap().to_string();
        let path = self.project.join(".moai/specs").join(&id).join("spec.md");
        fs::write(&path, filled(&fs::read_to_string(&path).unwrap())).unwrap();
        id
    }

    fn branch(&self) -> String {
        self.git(&["rev-parse", "--abbrev-ref", "HEAD"])
    }

    /// A committed project profile whose `work_flow.integration_branch` names `branch`
    /// (C-105 slice 1). A full valid profile — `read_profile` parses it whole, so the
    /// required keys (purpose, tools, methods, hosts, a decision) are all there.
    fn profile_flow(&self, integration_branch: &str) {
        let body = format!(
            "{{\"schema_version\":2,\"project_id\":\"demo\",\
             \"purpose\":\"Fixture\",\
             \"tools\":[\"Rust\"],\
             \"development_methods\":[\"TDD\"],\
             \"hosts\":[\"claude\"],\
             \"decisions\":[{{\"id\":\"d1\",\"topic\":\"tools\",\"value\":\"Rust\",\
             \"source\":\"user\",\"scope\":\"project\"}}],\
             \"work_flow\":{{\"flow\":\"m-flow\",\"integration_branch\":\
             \"{integration_branch}\"}}}}"
        );
        // The live profile sits under the state folder the scene resolves to
        // (SPEC-20261205-plain-state-dir), overwriting the helper's minimal file.
        let path = self.project.join(moai_cli::project_state!("project.yaml"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
        self.git(&["add", "-A"]);
        self.commit("profile");
    }

    /// Branches, HEAD and the status: what a refusal must leave as it was.
    fn state(&self) -> (String, String, String) {
        (
            self.git(&[
                "branch",
                "--list",
                "--format=%(refname:short) %(objectname)",
            ]),
            self.git(&["rev-parse", "HEAD"]),
            self.git(&["status", "--porcelain"]),
        )
    }
}

/// A template's text with every `<…>` placeholder filled with the word `filled`.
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

#[test]
fn take_without_base_reads_the_profile_integration_branch() {
    let w = World::new();
    // The branch the profile names, one commit ahead of main.
    w.git(&["switch", "-q", "-c", "m-flow/integration"]);
    fs::write(w.project.join("b.txt"), "b\n").unwrap();
    w.git(&["add", "-A"]);
    w.commit("integration");
    let integration = w.git(&["rev-parse", "HEAD"]);
    w.git(&["switch", "-q", "main"]);
    w.profile_flow("m-flow/integration");
    let id = w.draft_spec("login-fix");
    let r = ok(&w.take(&id, &[], &[]));
    assert_eq!(r["base"], "m-flow/integration", "{r}");
    assert_eq!(r["base_source"], "profile", "{r}");
    assert_eq!(w.branch(), BRANCH);
    assert_eq!(w.git(&["rev-parse", "HEAD"]), integration);
    assert_eq!(
        w.git(&["config", &format!("branch.{BRANCH}.moai-base")]),
        "m-flow/integration"
    );
}

#[test]
fn take_reports_given_and_recorded_bases() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    // The SPEC is committed on main, so every later take from main finds it.
    w.git(&["add", "-A"]);
    w.commit("spec");
    let r = ok(&w.take(&id, &["--base", "main"], &[]));
    assert_eq!(r["base"], "main");
    assert_eq!(r["base_source"], "given", "{r}");
    // A re-take reads the base recorded on the branch.
    w.git(&["switch", "-q", "main"]);
    let r = ok(&w.take(&id, &[], &[]));
    assert_eq!(r["base_source"], "recorded", "{r}");
    assert_eq!(r["created"], false);
    assert_eq!(r["switched"], true);
    // The recorded base of a re-take wins over a later profile value (D-1).
    // The named branch exists and the profile is committed on main, so a
    // flipped precedence would start the re-take from it, visibly.
    w.git(&["switch", "-q", "-c", "m-flow/integration"]);
    fs::write(w.project.join("b.txt"), "b\n").unwrap();
    w.git(&["add", "-A"]);
    w.commit("integration");
    w.git(&["switch", "-q", "main"]);
    w.profile_flow("m-flow/integration");
    let r = ok(&w.take(&id, &[], &[]));
    assert_eq!(r["base"], "main");
    assert_eq!(r["base_source"], "recorded", "{r}");
}

#[test]
fn a_profile_base_that_is_not_a_commit_is_refused_and_changes_nothing() {
    let w = World::new();
    w.profile_flow("not-a-commit");
    let id = w.draft_spec("login-fix");
    let before = w.state();
    let why = refused(&w.take(&id, &[], &[]));
    assert!(why.contains("is not a commit"), "{why}");
    assert_eq!(w.state(), before);
}

#[test]
fn an_empty_profile_integration_branch_falls_back_to_the_current_branch() {
    // REQ-2: an empty value reads as unset — the profile is invalid for
    // work_flow, so take falls back to the current branch, not to "".
    let w = World::new();
    w.profile_flow("");
    let id = w.draft_spec("login-fix");
    let r = ok(&w.take(&id, &[], &[]));
    assert_eq!(r["base"], "main");
    assert_eq!(r["base_source"], "current-branch", "{r}");
}

#[test]
fn a_detached_head_without_any_base_still_refuses() {
    // No profile in this world, no `--base`, nothing recorded: the old refusal.
    let w = World::new();
    let id = w.draft_spec("login-fix");
    w.git(&["add", "-A"]);
    w.commit("spec");
    w.git(&["switch", "-q", "--detach", "HEAD"]);
    let before = w.state();
    let why = refused(&w.take(&id, &[], &[]));
    assert!(why.contains("no base"), "{why}");
    assert_eq!(w.state(), before);
}

#[test]
fn a_given_base_wins_over_the_profile_integration_branch() {
    // Bundle-4 audit B1: the profile names a branch, `--base main` is given —
    // main wins, and the result says so (given), from main's own commit.
    let w = World::new();
    w.git(&["switch", "-q", "-c", "m-flow/integration"]);
    fs::write(w.project.join("b.txt"), "b\n").unwrap();
    w.git(&["add", "-A"]);
    w.commit("integration");
    w.git(&["switch", "-q", "main"]);
    w.profile_flow("m-flow/integration");
    let id = w.draft_spec("login-fix");
    w.git(&["add", "-A"]);
    w.commit("spec");
    let r = ok(&w.take(&id, &["--base", "main"], &[]));
    assert_eq!(r["base"], "main", "{r}");
    assert_eq!(r["base_source"], "given", "{r}");
    assert_eq!(w.branch(), BRANCH);
    assert_eq!(w.git(&["rev-parse", "HEAD"]), w.git(&["rev-parse", "main"]));
    assert_eq!(
        w.git(&["config", &format!("branch.{BRANCH}.moai-base")]),
        "main"
    );
}

#[test]
fn take_creates_the_branch_and_prints_the_next_commands() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    let base = w.git(&["rev-parse", "HEAD"]);
    let r = ok(&w.take(&id, &[], &[]));
    assert_eq!(r["action"], "take");
    assert_eq!(r["spec"], id.as_str());
    assert_eq!(r["branch"], BRANCH);
    assert_eq!(r["base"], "main");
    // C-105 slice 1: no profile in this world, so the base is the current branch
    // and the result says so.
    assert_eq!(r["base_source"], "current-branch");
    assert_eq!(r["created"], true, "{r}");
    assert_eq!(r["switched"], true, "{r}");
    assert_eq!(r["pushed"], false);
    assert!(r["draft_pr"].is_null(), "{r}");
    assert_eq!(w.branch(), BRANCH);
    assert_eq!(
        w.git(&["rev-parse", BRANCH]),
        base,
        "the branch starts at the base"
    );
    // The new SPEC file travels with the switch, still uncommitted.
    assert!(w
        .project
        .join(".moai/specs")
        .join(&id)
        .join("spec.md")
        .is_file());
    let next: Vec<&str> = r["next"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        next,
        [
            format!("moai trailers --spec {id}").as_str(),
            &format!("git push -u origin {BRANCH}"),
            &format!(
                "gh pr create --draft --base main --head {BRANCH} --title 'Login fix' --body 'SPEC: {id}'"
            ),
        ],
        "{r}"
    );
    // Again on the branch: nothing to create or switch; still fine.
    let again = ok(&w.take(&id, &[], &[]));
    assert_eq!(
        (again["created"].clone(), again["switched"].clone()),
        (false.into(), false.into())
    );
    // From another branch it switches back to the existing one.
    w.git(&["switch", "-q", "main"]);
    let back = ok(&w.take(&id, &["--base", "main"], &[]));
    assert_eq!(
        (back["created"].clone(), back["switched"].clone()),
        (false.into(), true.into())
    );
    assert_eq!(w.branch(), BRANCH);
}

#[test]
fn take_refuses_and_changes_nothing() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    let before = w.state();
    // Not there, a Go-generation id, or an id in no form.
    for missing in ["SPEC-20261117-nothing-here", "SPEC-AUTH-001", "C-87"] {
        let m = refused(&w.take(missing, &[], &[]));
        assert!(m.starts_with("spec take refused: "), "{missing}: {m}");
        assert_eq!(w.state(), before, "{missing}");
    }
    // A SPEC with an error (no frontmatter).
    let broken = w.project.join(".moai/specs/SPEC-20261117-broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("spec.md"), "# no frontmatter\n").unwrap();
    let broken_state = w.state();
    let m = refused(&w.take("SPEC-20261117-broken", &[], &[]));
    assert!(m.contains("error"), "{m}");
    assert_eq!(w.state(), broken_state);
    fs::remove_dir_all(&broken).unwrap();
    // A change outside the SPEC's own folder.
    fs::write(w.project.join("a.txt"), "changed\n").unwrap();
    let dirty = w.state();
    let m = refused(&w.take(&id, &[], &[]));
    assert!(m.contains("a.txt"), "{m}");
    assert_eq!(w.state(), dirty);
    w.git(&["checkout", "-q", "--", "a.txt"]);
    // `--draft-pr` without `--push`: refused before any write.
    let m = refused(&w.take(&id, &["--draft-pr"], &[]));
    assert!(m.contains("--push"), "{m}");
    assert_eq!(w.state(), before);
    // The branch exists and carries another SPEC's commit.
    w.git(&["switch", "-q", "-c", BRANCH]);
    fs::write(w.project.join("b.txt"), "b\n").unwrap();
    w.git(&["add", "b.txt"]);
    w.commit("other work\n\nMoai-Spec: SPEC-20261117-other-fix");
    w.git(&["switch", "-q", "main"]);
    let held = w.state();
    let m = refused(&w.take(&id, &[], &[]));
    assert!(m.contains("SPEC-20261117-other-fix"), "{m}");
    assert_eq!(w.state(), held);
}

#[test]
fn take_links_the_card_in_the_local_ledger() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    let added = ok(&w.run(
        &[
            "card",
            "add",
            "--title",
            "t",
            "--kind",
            "fix",
            "--scope",
            "src/",
            "--project",
            w.p(),
        ],
        &[],
    ));
    let name = added["name"].as_str().unwrap().to_string();
    let r = ok(&w.take(&id, &["--card", &name], &[]));
    assert_eq!(r["card"]["changed"], true, "{r}");
    assert_eq!(r["card"]["spec"], id.as_str());
    let shown = ok(&w.run(
        &[
            "spec",
            "show",
            &id,
            "--project",
            w.p(),
            "--home",
            w.home.path().to_str().unwrap(),
        ],
        &[],
    ));
    assert_eq!(shown["local_cards"]["count"], 1, "{shown}");
    // No card number reaches a shared place: the printed commands name none.
    assert!(!r["next"].to_string().contains(&name), "{r}");
}

/// Every path and byte under the temporary HOME: the project, its `.git` and the ledger.
fn everything(w: &World) -> Vec<(String, Vec<u8>)> {
    common::cli::tree_state(w.home.path())
}

#[test]
fn a_card_refusal_changes_nothing() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    for (card, says) in [
        ("C-999", "there is no C-999"),
        ("#5", "C-number"),
        ("login", "C-number"),
    ] {
        let before = everything(&w);
        let m = refused(&w.take(&id, &["--card", card], &[]));
        assert!(m.starts_with("spec take refused: "), "{card}: {m}");
        assert!(m.contains(says), "{card}: {m}");
        assert_eq!(everything(&w), before, "{card}");
        assert_eq!(w.branch(), "main");
    }
    // A project without a ledger.
    let bare = World::new();
    let bare_id = bare.draft_spec("login-fix");
    fs::remove_dir_all(bare.home.path().join(".moai")).unwrap();
    let before = everything(&bare);
    let m = refused(&bare.take(&bare_id, &["--card", "C-1"], &[]));
    assert!(m.contains("ledger"), "{m}");
    assert_eq!(everything(&bare), before);
}

/// `card add` of a fix card with a scope of its own, optionally on `spec`; returns its name.
fn add_card(w: &World, scope: &str, spec: Option<&str>) -> String {
    let mut args = vec![
        "card",
        "add",
        "--title",
        "t",
        "--kind",
        "fix",
        "--scope",
        scope,
        "--ac",
        "fixture",
        "--project",
        w.p(),
    ];
    if let Some(spec) = spec {
        args.extend_from_slice(&["--spec", spec]);
    }
    let added = ok(&w.run(&args, &[]));
    added["name"].as_str().unwrap().to_string()
}

/// A link that an earlier build allowed and `card spec` refuses now (a second open card on one
/// SPEC), written as the ledger would hold it: a `card.spec` event with no relation.
fn legacy_link(w: &World, card: &str, spec: &str) {
    let n: i64 = card.trim_start_matches("C-").parse().unwrap();
    let raw =
        rusqlite::Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    raw.execute(
        "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES (?1, unixepoch(), 'test', ?2, 'card.spec', ?3)",
        rusqlite::params![
            format!("card.spec:{n}:legacy:{spec}"),
            n,
            serde_json::json!({"from": Value::Null, "to": spec}).to_string()
        ],
    )
    .unwrap();
}

/// Closes card `name` the way a landing leaves it: a met criterion, a `card.landed` event, then
/// `review` and `done`.
fn close_card(w: &World, name: &str) {
    let n: i64 = name.trim_start_matches("C-").parse().unwrap();
    let raw =
        rusqlite::Connection::open(ledger::ledger_path(w.home.path(), "demo").unwrap()).unwrap();
    raw.execute_batch(&format!(
        "UPDATE card_ac SET status = 'met', evidence_ref = 'test' WHERE card_id = {n}; \
         INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
         VALUES ('card.landed:{n}:test', unixepoch(), 'test', {n}, 'card.landed', '{{}}'); \
         UPDATE card SET state = 'ready' WHERE card_id = {n}; \
         UPDATE card SET state = 'active' WHERE card_id = {n}; \
         UPDATE card SET state = 'review' WHERE card_id = {n}; \
         UPDATE card SET state = 'done', closed_at = unixepoch() WHERE card_id = {n};"
    ))
    .unwrap();
}

/// SPEC-20261124-card-help-gates AC-16 (REQ-13): `spec take --card` refuses a card that `card
/// spec` would refuse to link to the SPEC, before it creates a branch, records a base or writes
/// the ledger. A card that already names the SPEC, a `done` or `hold` card and a SPEC with no
/// other open card are taken as before.
#[test]
fn spec_take_card_does_not_add_a_second_open_card_to_a_spec() {
    // The SPEC `id` has the open card C-1; C-2 names no SPEC yet.
    let setup = || {
        let w = World::new();
        let id = w.draft_spec("login-fix");
        let c1 = add_card(&w, "src/a", Some(&id));
        let c2 = add_card(&w, "src/b", None);
        assert_eq!((c1.as_str(), c2.as_str()), ("C-1", "C-2"));
        (w, id)
    };

    let (w, id) = setup();
    let before = everything(&w);
    let message = refused(&w.take(&id, &["--card", "C-2"], &[]));
    assert!(message.starts_with("spec take refused: "), "{message}");
    for word in ["conflict in spec", id.as_str(), "C-1", "--follow-up"] {
        assert!(
            message.contains(word),
            "the refusal lacks {word}: {message}"
        );
    }
    assert!(
        message.contains("nothing was changed"),
        "the refusal does not say it wrote nothing: {message}"
    );
    assert_eq!(everything(&w), before, "the refusal wrote something");
    assert_eq!(w.branch(), "main");

    // The card already names the SPEC: the link is a no-op and the take goes on.
    let (w, id) = setup();
    let r = ok(&w.take(&id, &["--card", "C-1"], &[]));
    assert_eq!(r["card"]["changed"], false, "{r}");

    // An older ledger holds a second open card on the same SPEC (a pair `card spec` would refuse
    // now): the card that already names the SPEC is still taken, not refused for its partner.
    let (w, id) = setup();
    let c3 = add_card(&w, "src/c", None);
    legacy_link(&w, &c3, &id);
    let r = ok(&w.take(&id, &["--card", "C-1"], &[]));
    assert_eq!(r["card"]["changed"], false, "{r}");

    // A `done` card and a `hold` card are not open cards, so each links to the SPEC.
    let (w, id) = setup();
    close_card(&w, "C-2");
    let r = ok(&w.take(&id, &["--card", "C-2"], &[]));
    assert_eq!(r["card"]["changed"], true, "{r}");
    let (w, id) = setup();
    ok(&w.run(
        &[
            "card",
            "withdraw",
            "C-2",
            "--reason",
            "fixture",
            "--by",
            "leader",
            w.p(),
        ],
        &[],
    ));
    let r = ok(&w.take(&id, &["--card", "C-2"], &[]));
    assert_eq!(r["card"]["changed"], true, "{r}");

    // A SPEC with no open card takes the open card.
    let (w, _) = setup();
    let other = w.draft_spec("other-fix");
    // `spec take` stops for a change outside the SPEC's own folder: commit the first SPEC.
    w.git(&["add", "-A"]);
    w.commit("specs");
    let r = ok(&w.take(&other, &["--card", "C-2"], &[]));
    assert_eq!(r["card"]["changed"], true, "{r}");
}

#[test]
fn an_option_shaped_base_or_remote_is_refused_and_writes_nothing() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    ok(&w.take(&id, &[], &[]));
    w.git(&["switch", "-q", "main"]);
    let planted = w.home.path().join("planted.txt");
    let base = format!("--base=--output={}", planted.display());
    for args in [
        vec![base.as_str()],
        vec!["--base", "no-such-branch"],
        vec!["--remote=-x", "--push"],
        vec!["--remote="],
    ] {
        let before = everything(&w);
        let m = refused(&w.take(&id, &args, &[]));
        assert!(m.starts_with("spec take refused: "), "{args:?}: {m}");
        assert_eq!(everything(&w), before, "{args:?}");
        assert!(!planted.exists(), "{args:?}");
    }
    // A recorded base that no longer names a commit is refused as well.
    w.git(&["config", "branch.spec/login-fix-20261117.moai-base", "gone"]);
    let before = everything(&w);
    let m = refused(&w.take(&id, &[], &[]));
    assert!(m.contains("gone"), "{m}");
    assert_eq!(everything(&w), before);
}

#[test]
fn a_new_base_is_recorded_and_counts_as_a_write() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    w.git(&["branch", "dev"]);
    let first = ok(&w.take(&id, &[], &[]));
    assert_eq!(
        (first["base"].clone(), first["base_recorded"].clone()),
        ("main".into(), true.into())
    );
    // Already on the branch, nothing else to do: no write.
    let same = ok(&w.take(&id, &[], &[]));
    assert_eq!(same["writes"], false, "{same}");
    assert_eq!(same["base"], "main");
    // `--base dev` changes only the recorded base, and that is a write.
    let moved = ok(&w.take(&id, &["--base", "dev"], &[]));
    assert_eq!(moved["base_recorded"], true, "{moved}");
    assert_eq!(moved["writes"], true, "{moved}");
    assert_eq!(
        w.git(&["config", "branch.spec/login-fix-20261117.moai-base"]),
        "dev"
    );
    // Later takes use the recorded base for the pull request.
    let later = ok(&w.take(&id, &[], &[]));
    assert_eq!(later["base"], "dev");
    assert!(
        later["next"][2].as_str().unwrap().contains("--base dev"),
        "{later}"
    );
}

#[test]
fn draft_pr_with_another_remote_is_refused_before_any_write() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    let before = everything(&w);
    let m = refused(&w.take(&id, &["--push", "--draft-pr", "--remote", "fork"], &[]));
    assert!(m.contains("origin"), "{m}");
    assert_eq!(everything(&w), before);
}

/// A fake `gh` that records its arguments and prints a pull request URL.
#[cfg(unix)] // only the unix-only test uses it
fn fake_gh(dir: &Path) -> (PathBuf, PathBuf) {
    let log = dir.join("gh-args.txt");
    let bin = dir.join("fake-gh");
    common::write_executable(
        &bin,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\necho https://github.example/o/r/pull/7\n",
            log.display()
        ),
    );
    (bin, log)
}

// Windows cannot start the stand-in for gh, a /bin/sh script, so this test stays unix-only.
#[cfg(unix)]
#[test]
fn push_and_draft_pr_run_only_when_asked() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    let remote = w.home.path().join("remote.git");
    common::git::git_ok(
        w.home.path(),
        &["init", "-q", "--bare", remote.to_str().unwrap()],
    );
    w.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    let (gh, log) = fake_gh(w.home.path());
    let gh_env = [("MOAI_FORGE_GH_BIN", gh.to_str().unwrap())];
    let on_remote = || {
        common::git::git(
            w.home.path(),
            &[
                "--git-dir",
                remote.to_str().unwrap(),
                "branch",
                "--list",
                BRANCH,
            ],
        )
    };
    // Default: nothing leaves the machine.
    let r = ok(&w.take(&id, &[], &gh_env));
    assert_eq!(r["pushed"], false);
    assert_eq!(on_remote(), "");
    assert!(!log.exists(), "gh was not run");
    // --push: the branch reaches the remote; gh still not run.
    let r = ok(&w.take(&id, &["--push"], &gh_env));
    assert_eq!(r["pushed"], true, "{r}");
    assert!(on_remote().contains(BRANCH), "{}", on_remote());
    assert!(!log.exists(), "gh was not run");
    // --push --draft-pr: the fake gh is called with the printed arguments.
    let r = ok(&w.take(&id, &["--push", "--draft-pr"], &gh_env));
    assert_eq!(
        r["draft_pr"]["url"], "https://github.example/o/r/pull/7",
        "{r}"
    );
    let args: Vec<String> = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(
        args,
        [
            "pr",
            "create",
            "--draft",
            "--base",
            "main",
            "--head",
            BRANCH,
            "--title",
            "Login fix",
            "--body",
            &format!("SPEC: {id}"),
        ]
    );
}

#[test]
fn the_push_never_forces_and_never_prompts() {
    let w = World::new();
    let id = w.draft_spec("login-fix");
    let remote = w.home.path().join("remote.git");
    common::git::git_ok(
        w.home.path(),
        &["init", "-q", "--bare", remote.to_str().unwrap()],
    );
    w.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    // A pre-push hook records the prompt setting the push runs with.
    let seen = w.home.path().join("prompt.txt");
    common::write_executable(
        &w.project.join(".git/hooks/pre-push"),
        &format!(
            "#!/bin/sh\nprintf '%s' \"${{GIT_TERMINAL_PROMPT-unset}}\" > '{}'\n",
            seen.display()
        ),
    );
    ok(&w.take(&id, &["--push"], &[("GIT_TERMINAL_PROMPT", "1")]));
    assert_eq!(fs::read_to_string(&seen).unwrap(), "0");
    // The remote branch moves ahead on its own: the next push must be rejected, not forced.
    w.git(&["switch", "-q", "--detach", "main"]);
    fs::write(w.project.join("c.txt"), "c\n").unwrap();
    w.git(&["add", "c.txt"]);
    w.commit("elsewhere");
    let ahead = w.git(&["rev-parse", "HEAD"]);
    w.git(&[
        "push",
        "-q",
        "--no-verify",
        "origin",
        &format!("HEAD:refs/heads/{BRANCH}"),
    ]);
    w.git(&["switch", "-q", "main"]);
    let out = w.take(&id, &["--push"], &[]);
    assert_ne!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let on_remote = common::git::git(
        w.home.path(),
        &["--git-dir", remote.to_str().unwrap(), "rev-parse", BRANCH],
    );
    assert_eq!(on_remote, ahead, "the diverged remote branch was kept");
}
