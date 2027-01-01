//! SPEC-20270101-leader-contract AC-1 to AC-4: a leader starts, registers and renews only in the
//! primary checkout on the profile's integration branch and without a card, takes and accepts none,
//! and the round plan finds it by mode and reports it once it stands elsewhere. Temporary git
//! projects and a temporary HOME; the host is a stub that only records its arguments.
#![cfg(unix)]

mod common;

use common::git::git;
use common::home::TempHome;
use moai_cli::leader_round::registration::check_place;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

const LEAD: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const LANE: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const BRANCH: &str = "NeXT";

struct Fx {
    home: TempHome,
    project: PathBuf,
    stub: tempfile::TempDir,
}

impl Fx {
    /// A project whose profile names `NeXT`, checked out on it, with a registered ledger.
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        git(&project, &["init", "-q", "-b", BRANCH]);
        git(&project, &["config", "user.email", "t@example.invalid"]);
        git(&project, &["config", "user.name", "t"]);
        let stub = tempfile::tempdir().unwrap();
        common::write_executable(
            &stub.path().join("claude"),
            &format!(
                "#!/bin/sh\n: > '{}'\n",
                stub.path().join("host-ran").display()
            ),
        );
        let fx = Fx {
            home,
            project,
            stub,
        };
        fx.profile(Some(BRANCH));
        git(&fx.project, &["add", "-A"]);
        git(&fx.project, &["commit", "-q", "-m", "init"]);
        ledger::register(fx.home.path(), "demo").unwrap();
        fx
    }

    fn profile(&self, branch: Option<&str>) {
        let mut profile = json!({"schema_version": 2, "project_id": "demo"});
        if let Some(branch) = branch {
            profile["work_flow"] = json!({"flow": "next-flow", "integration_branch": branch});
        }
        fs::write(self.profile_path(), profile.to_string()).unwrap();
    }

    fn profile_path(&self) -> PathBuf {
        self.project
            .join(moai_cli::PROJECT_STATE_DIR)
            .join("project.yaml")
    }

    /// A linked worktree of the project on a new branch `name`.
    fn worktree(&self, name: &str) -> PathBuf {
        let path = self.home.path().join("trees").join(name);
        git(
            &self.project,
            &["worktree", "add", "-q", "-b", name, path.to_str().unwrap()],
        );
        path
    }

    fn run_in(&self, dir: &Path, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.home.command(args);
        cmd.current_dir(dir)
            .env("PATH", common::git::path_env_with(&[self.stub.path()]))
            .env("ANTHROPIC_AUTH_TOKEN", "dummy-token-for-tests");
        if let Some(session) = session {
            cmd.env("CLAUDE_CODE_SESSION_ID", session);
        }
        cmd.output().unwrap()
    }

    fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.run_in(&self.project, session, args)
    }

    fn ok(&self, session: Option<&str>, args: &[&str]) -> Value {
        let out = self.run(session, args);
        assert!(out.status.success(), "{args:?}: {}", said(&out));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()["result"].clone()
    }

    fn project_str(&self) -> &str {
        self.project.to_str().unwrap()
    }

    /// `session-register --mode leader` from `dir`, renewing when `instance` is given.
    fn register(&self, dir: &Path, session: &str, name: &str, instance: Option<&str>) -> Output {
        let mut args = vec![
            "session-register",
            self.project_str(),
            "--name",
            name,
            "--mode",
            "leader",
        ];
        if let Some(instance) = instance {
            args.extend(["--instance", instance]);
        }
        self.run_in(dir, Some(session), &args)
    }

    /// The registration that succeeds; its instance.
    fn lead(&self, name: &str) -> String {
        let out = self.register(&self.project, LEAD, name, None);
        assert!(out.status.success(), "{}", said(&out));
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["result"]["instance"].as_str().unwrap().to_string()
    }

    fn entry(&self, name: &str) -> Option<Vec<u8>> {
        let dir = moai_cli::clone_root::path(&self.project.join(".git")).join("sessions");
        moai_cli::lane_registry::entry_file(&dir, name)
            .ok()
            .flatten()
            .and_then(|path| fs::read(path).ok())
    }

    /// A `ready` card; its name.
    fn card(&self) -> String {
        let added = self.ok(
            None,
            &[
                "card",
                "add",
                "--title",
                "t",
                "--scope",
                "a.txt",
                "--ac",
                "it works",
                "--project",
                self.project_str(),
            ],
        );
        let name = added["name"].as_str().unwrap().to_string();
        self.ok(
            None,
            &["card", "ready", &name, "--project", self.project_str()],
        );
        name
    }

    fn take(&self, session: &str, card: &str, worktree: &Path, branch: &str) -> Output {
        self.run(
            Some(session),
            &[
                "card",
                "take",
                card,
                "--worktree",
                worktree.to_str().unwrap(),
                "--branch",
                branch,
                "--project",
                self.project_str(),
            ],
        )
    }

    fn show(&self, card: &str) -> Value {
        self.ok(
            None,
            &["card", "show", card, "--project", self.project_str()],
        )
    }

    fn plan(&self, session: &str) -> Value {
        self.ok(
            Some(session),
            &["card", "orchestrate", "plan", self.project_str()],
        )
    }
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[track_caller]
fn refused(out: &Output, what: &str, why: &str) {
    let text = said(out);
    assert!(!out.status.success(), "{text}");
    for needle in [what, why, "moai card handoff", "moai cc -l"] {
        assert!(text.contains(needle), "lacks `{needle}`: {text}");
    }
}

#[test]
fn launch_starts_in_the_primary_checkout_whatever_its_name() {
    for args in [&["cc", "-l"][..], &["cc", "-l", "--name", "boss-1"][..]] {
        let f = Fx::new();
        let out = f.run(None, args);
        assert!(out.status.success(), "{args:?}: {}", said(&out));
        assert!(f.stub.path().join("host-ran").exists(), "{args:?}");
    }
}

#[test]
fn launch_is_refused_from_a_worktree_another_branch_and_an_unreadable_folder() {
    let f = Fx::new();
    let linked = f.worktree("card-one");
    let broken = f.home.path().join("broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join(".git"), "gitdir: /nonexistent/moai-test\n").unwrap();
    let unreadable = broken.clone();
    let check = |dir: &Path, why: &str| {
        for args in [
            &["cc", "-l"][..],
            &["cc", "-l", "-r", LEAD][..],
            &["cc", "-l", "-c"][..],
            &["glm", "-l", "--dry-run"][..],
        ] {
            let before = f.home.snapshot();
            let out = f.run_in(dir, None, args);
            refused(&out, "leader launch refused", why);
            assert!(!f.stub.path().join("host-ran").exists(), "{args:?}");
            assert_eq!(f.home.snapshot(), before, "{args:?} wrote something");
        }
    };
    check(&linked, "linked worktree");
    check(&unreadable, "the checkout cannot be read");
    // A `.git` that cannot be opened is refused as unread too, never passed as no repository.
    // Outside the HOME: its snapshot reads every file under it.
    let outside = tempfile::tempdir().unwrap();
    let closed = outside.path().to_path_buf();
    fs::create_dir_all(closed.join(".git")).unwrap();
    let mode = |mode: u32| {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(closed.join(".git"), fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(0o000);
    check(&closed, "the checkout cannot be read");
    // The round plan asks this check alone about another session's folder, with no second read
    // behind it, so it refuses what it cannot read on its own.
    for dir in [&unreadable, &closed] {
        let why = check_place(dir).unwrap_err();
        assert!(why.contains("the checkout cannot be read"), "{why}");
    }
    mode(0o755);
    git(&f.project, &["switch", "-q", "-c", "other"]);
    check(&f.project, "not the integration branch NeXT");
    git(&f.project, &["switch", "-q", "--detach"]);
    check(&f.project, "detached");
}

#[test]
fn launch_without_an_integration_branch_leaves_only_the_branch_unchecked() {
    let f = Fx::new();
    let linked = f.worktree("card-one");
    f.profile(None);
    git(&f.project, &["switch", "-q", "-c", "other"]);
    let out = f.run(None, &["cc", "-l", "--dry-run"]);
    assert!(out.status.success(), "{}", said(&out));
    let out = f.run_in(&linked, None, &["cc", "-l", "--dry-run"]);
    refused(&out, "leader launch refused", "linked worktree");
    fs::write(f.profile_path(), "work_flow: [not json").unwrap();
    let out = f.run(None, &["cc", "-l", "--dry-run"]);
    refused(&out, "leader launch refused", "the branch cannot be read");
    // A folder in no repository has no checkout to stand in.
    let plain = f.home.path().join("plain");
    fs::create_dir_all(&plain).unwrap();
    let out = f.run_in(&plain, None, &["cc", "-l", "--dry-run"]);
    assert!(out.status.success(), "{}", said(&out));
}

#[test]
fn register_and_renewal_are_refused_off_the_place_and_keep_the_entry() {
    let f = Fx::new();
    let linked = f.worktree("card-one");
    let out = f.register(&linked, LEAD, "leader", None);
    refused(&out, "leader registration refused", "linked worktree");
    assert_eq!(f.entry("leader"), None);

    let instance = f.lead("leader");
    let renew = || f.register(&f.project, LEAD, "leader", Some(&instance));
    assert!(renew().status.success());
    let held = f.entry("leader").unwrap();

    let out = f.register(&linked, LEAD, "leader", Some(&instance));
    refused(&out, "leader registration refused", "linked worktree");
    git(&f.project, &["switch", "-q", "-c", "other"]);
    refused(
        &renew(),
        "leader registration refused",
        "not the integration branch NeXT",
    );
    assert_eq!(f.entry("leader").unwrap(), held);

    git(&f.project, &["switch", "-q", BRANCH]);
    let out = renew();
    assert!(out.status.success(), "{}", said(&out));
}

#[test]
fn register_is_refused_for_a_session_that_holds_a_card_or_when_unread() {
    let f = Fx::new();
    let card = f.card();
    let tree = f.worktree("card-one");
    let out = f.take(LEAD, &card, &tree, "card-one");
    assert!(out.status.success(), "{}", said(&out));
    let out = f.register(&f.project, LEAD, "leader", None);
    refused(
        &out,
        "leader registration refused",
        "holds a card reservation",
    );
    assert_eq!(f.entry("leader"), None);
    let out = f.register(&f.project, LANE, "leader", None);
    assert!(out.status.success(), "{}", said(&out));

    let f = Fx::new();
    f.card();
    let stores: Vec<_> = f
        .home
        .snapshot()
        .into_iter()
        .filter(|e| e.kind == "file" && e.bytes.starts_with(b"SQLite format 3"))
        .collect();
    assert!(!stores.is_empty(), "no ledger file found under the HOME");
    for store in stores {
        fs::write(f.home.path().join(&store.path), "not a database").unwrap();
    }
    let out = f.register(&f.project, LEAD, "leader", None);
    refused(
        &out,
        "leader registration refused",
        "the card reservation cannot be read",
    );
    assert_eq!(f.entry("leader"), None);
}

#[test]
fn recovery_the_leader_takes_and_accepts_no_card_and_a_lane_does() {
    let f = Fx::new();
    f.lead("leader");
    let card = f.card();
    let tree = f.worktree("card-one");

    let before = f.show(&card);
    let out = f.take(LEAD, &card, &tree, "card-one");
    assert!(!out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains("the leader holds no card"),
        "{}",
        said(&out)
    );
    assert_eq!(f.show(&card), before);

    let out = f.run(None, &["cc", "-a"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(f.stub.path().join("host-ran").exists());
    let out = f.take(LANE, &card, &tree, "card-one");
    assert!(out.status.success(), "{}", said(&out));
    fs::write(tree.join("a.txt"), "one\n").unwrap();
    git(&tree, &["add", "a.txt"]);
    git(&tree, &["commit", "-q", "-m", "work"]);

    f.ok(
        Some(LANE),
        &[
            "card",
            "offer",
            &card,
            "--to",
            LEAD,
            "--generation",
            "1",
            "--project",
            f.project_str(),
        ],
    );
    let before = f.show(&card);
    let out = f.run(
        Some(LEAD),
        &[
            "card",
            "accept",
            &card,
            "--generation",
            "1",
            "--project",
            f.project_str(),
        ],
    );
    assert!(!out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains("the leader holds no card"),
        "{}",
        said(&out)
    );
    assert_eq!(f.show(&card), before);
}

#[test]
fn recovery_release_and_new_registration_keep_the_work() {
    recover("release");
}

#[test]
fn recovery_hand_over_and_new_registration_keep_the_work() {
    recover("handoff");
}

/// The recovery of a leader that holds a card, in its order: the card leaves the session by
/// `card release` or `card handoff`, then a new registration stands in the primary checkout.
fn recover(way: &str) {
    let f = Fx::new();
    let card = f.card();
    let tree = f.worktree("card-one");
    let out = f.take(LEAD, &card, &tree, "card-one");
    assert!(out.status.success(), "{}", said(&out));
    fs::write(tree.join("a.txt"), "not committed\n").unwrap();
    let out = f.register(&f.project, LEAD, "leader", None);
    refused(
        &out,
        "leader registration refused",
        "holds a card reservation",
    );

    let mut leave = vec!["card", way, &card, "--generation", "1"];
    leave.extend(["--project", f.project_str()]);
    if way == "handoff" {
        leave.extend(["--to", LANE]);
    }
    f.ok(Some(LEAD), &leave);
    let instance = f.lead("leader");
    git(&f.project, &["switch", "-q", "-c", "other"]);
    let out = f.register(&f.project, LEAD, "leader", Some(&instance));
    refused(
        &out,
        "leader registration refused",
        "not the integration branch NeXT",
    );
    f.ok(
        Some(LEAD),
        &[
            "session-register",
            f.project_str(),
            "--name",
            "leader",
            "--release",
            "--instance",
            &instance,
        ],
    );
    git(&f.project, &["switch", "-q", BRANCH]);
    f.lead("leader");

    assert_eq!(
        fs::read_to_string(tree.join("a.txt")).unwrap(),
        "not committed\n"
    );
    let status = common::git::command()
        .args(["status", "--porcelain", "--branch"])
        .current_dir(&tree)
        .output()
        .unwrap();
    let status = String::from_utf8_lossy(&status.stdout).into_owned();
    assert!(status.starts_with("## card-one"), "{status}");
    assert!(status.contains("a.txt"), "{status}");
}

#[test]
fn plan_finds_a_leader_by_mode_and_names_it_after_a_branch_switch() {
    let f = Fx::new();
    f.lead("leader-demo");
    let place = |plan: &Value| -> Vec<Value> {
        plan["attention"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["kind"] == "leader_place")
            .cloned()
            .collect()
    };
    let plan = f.plan(LEAD);
    assert_eq!(plan["window"]["status"], "registered", "{plan}");
    assert_eq!(place(&plan), Vec::<Value>::new());
    assert_eq!(f.plan(LANE)["window"]["status"], "other");

    git(&f.project, &["switch", "-q", "-c", "other"]);
    for session in [LEAD, LANE] {
        let items = place(&f.plan(session));
        assert_eq!(items.len(), 1, "{session}");
        assert_eq!(items[0]["evidence"]["leader"], "leader-demo");
        assert!(
            items[0]["reason"]
                .as_str()
                .unwrap()
                .contains("not the integration branch NeXT"),
            "{items:?}"
        );
    }
}
