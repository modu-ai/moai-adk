//! SPEC-20261202-home-root-apply-confirm: `project-apply`, `agents-apply` and
//! `agents-merge-revert` ask for a confirmation before they write a HOME file. Every HOME here is
//! a folder inside a temporary tree, and every child process starts from a cleared environment.
#![cfg(unix)]

mod common;

use common::git::git_ok;
use common::home::{Entry, TempHome};
use serde_json::{json, Value};
use std::{
    ffi::OsStr,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const PERMISSION: &str = "fixture-approved";
const WRONG_TOKEN: &str = "sha256:0000";
const LOCAL: &str = "My own notes\nPrefer tabs.\n";
const AGENTS: &str = "# Team rules\n\nWrite tests first.\n";

/// The three commands of the SPEC.
#[derive(Clone, Copy, Debug)]
enum Op {
    Project,
    Agents,
    Revert,
}

const OPS: [Op; 3] = [Op::Project, Op::Agents, Op::Revert];

/// One temporary tree (`base`) and the value its children get as HOME, `base/home` at first.
struct Tree {
    tmp: TempHome,
    base: PathBuf,
    home: PathBuf,
    env: Vec<(&'static str, PathBuf)>,
}

impl Tree {
    fn new() -> Self {
        let tmp = TempHome::new();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let home = base.join("home");
        fs::create_dir(&home).unwrap();
        Self {
            tmp,
            base,
            home,
            env: Vec::new(),
        }
    }

    /// The folder `base/rel`, created.
    fn folder(&self, rel: impl AsRef<Path>) -> PathBuf {
        let dir = self.base.join(rel);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn command_for(&self, program: impl AsRef<OsStr>, args: &[&str]) -> Command {
        let mut cmd = self.tmp.command_for(program, args);
        cmd.env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .current_dir(&self.base);
        cmd
    }

    /// Runs `moai args` with `stdin` (when there is some) on a copy of `cmd`'s settings.
    fn exec(&self, args: &[String], stdin: Option<&Value>, home: &Home) -> Answer {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut cmd = self.command_for(common::MOAI_BIN, &words);
        match home {
            Home::Tree => {}
            Home::Unset => {
                cmd.env_remove("HOME").env_remove("USERPROFILE");
            }
            Home::Value(value) => {
                cmd.env("HOME", value).env_remove("USERPROFILE");
            }
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let bytes = stdin.map(Value::to_string).unwrap_or_default();
        common::feed_stdin(&mut child, bytes.as_bytes());
        let out = child.wait_with_output().unwrap();
        let body = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| json!({"stderr": String::from_utf8_lossy(&out.stderr)}));
        Answer {
            success: out.status.success(),
            body,
        }
    }

    fn run(&self, call: &Call, token: Option<&str>) -> Answer {
        self.run_at(call, token, &Home::Tree)
    }

    fn run_at(&self, call: &Call, token: Option<&str>, home: &Home) -> Answer {
        let mut args = call.args.clone();
        if let Some(token) = token {
            args.extend(["--confirm-home".to_string(), token.to_string()]);
        }
        self.exec(&args, call.stdin.as_ref(), home)
    }

    /// A read-only or plain command whose answer must be a success; returns its `result`.
    fn result(&self, args: &[&str], stdin: Option<&Value>) -> Value {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let answer = self.exec(&args, stdin, &Home::Tree);
        assert!(answer.success, "{args:?}: {}", answer.body);
        answer.body["result"].clone()
    }

    /// Every entry of the whole tree, HOME and projects alike.
    fn snapshot(&self) -> Vec<Entry> {
        self.tmp.snapshot()
    }

    /// The paths added, removed or changed since `was`.
    fn changed_since(&self, was: &[Entry]) -> Vec<String> {
        let now = self.snapshot();
        let mut paths: Vec<String> = was
            .iter()
            .filter(|e| !now.contains(e))
            .chain(now.iter().filter(|e| !was.contains(e)))
            .map(|e| e.path.clone())
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }

    #[track_caller]
    fn assert_unchanged(&self, was: &[Entry], what: &str) {
        let changed = self.changed_since(was);
        assert!(changed.is_empty(), "{what}: changed {changed:?}");
    }

    /// Runs `call` until it has succeeded: a blocked answer is confirmed with its own token,
    /// the way a person does after seeing the list. Returns the answer that succeeded.
    #[track_caller]
    fn settle(&self, call: &Call) -> Answer {
        let first = self.run(call, None);
        if first.success {
            return first;
        }
        let token = first.token();
        assert!(!token.is_empty(), "not blocked, no token: {}", first.body);
        let done = self.run(call, Some(&token));
        assert!(done.success, "{:?}: {}", call.args, done.body);
        done
    }
}

/// What the child gets as HOME.
enum Home {
    Tree,
    Unset,
    Value(&'static str),
}

/// One command line and what it reads on stdin.
#[derive(Clone)]
struct Call {
    args: Vec<String>,
    stdin: Option<Value>,
}

impl Call {
    fn new(args: &[&str], stdin: Option<Value>) -> Self {
        Self {
            args: args.iter().map(|a| a.to_string()).collect(),
            stdin,
        }
    }
}

struct Answer {
    success: bool,
    body: Value,
}

impl Answer {
    fn kind(&self) -> &str {
        self.body["error"]["kind"].as_str().unwrap_or("")
    }

    fn message(&self) -> &str {
        self.body["error"]["message"].as_str().unwrap_or("")
    }

    /// The word after `--confirm-home` in the refusal, empty when there is none.
    fn token(&self) -> String {
        self.message()
            .split_whitespace()
            .skip_while(|word| *word != "--confirm-home")
            .nth(1)
            .unwrap_or("")
            .to_string()
    }
}

/// The token of the blocked refusal that lists each of `listed` (`"<action> <path>"`), or what is
/// wrong with the answer.
fn blocked(answer: &Answer, listed: &[String]) -> Result<String, String> {
    let message = answer.message();
    let token = answer.token();
    let digits = token.strip_prefix("sha256:").unwrap_or("");
    let mut wrong = Vec::new();
    if answer.success {
        wrong.push("exit status 0".to_string());
    }
    if answer.kind() != "blocked" {
        wrong.push("error.kind is not blocked".into());
    }
    if !message.starts_with("write blocked: ") {
        wrong.push("no `write blocked: ` prefix".into());
    }
    if !message.contains("nothing was written") {
        wrong.push("no `nothing was written`".into());
    }
    for line in listed
        .iter()
        .filter(|line| !message.contains(line.as_str()))
    {
        wrong.push(format!("not listed: {line}"));
    }
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_alphanumeric()) {
        wrong.push("no `--confirm-home sha256:...` token".into());
    }
    if wrong.is_empty() {
        Ok(token)
    } else {
        Err(format!("{}; answer {}", wrong.join(", "), answer.body))
    }
}

#[track_caller]
fn assert_blocked(answer: &Answer, listed: &[String]) -> String {
    blocked(answer, listed).unwrap_or_else(|why| panic!("{why}"))
}

#[track_caller]
fn assert_stale(answer: &Answer, what: &str) {
    assert!(!answer.success, "{what}: {}", answer.body);
    assert_eq!(answer.kind(), "stale_plan", "{what}: {}", answer.body);
    assert!(
        answer
            .message()
            .starts_with("stale or altered plan: the --confirm-home"),
        "{what}: {}",
        answer.body
    );
}

/// What the first call of each command lists at a root that is HOME and has no state yet. The
/// state folder is the one of this generation, spelled through its constant.
fn listed_at_home(op: Op) -> Vec<String> {
    let state = moai_cli::state_root::MOAI_DIR;
    match op {
        Op::Project => vec![
            format!("create {state}/project.yaml"),
            format!("create {state}/manifests/profile-baseline.json"),
        ],
        Op::Agents => vec![
            "create CLAUDE.md".to_string(),
            format!("create {state}/manifests/generation.json"),
        ],
        Op::Revert => vec!["remove CLAUDE.local.md".to_string()],
    }
}

fn profile_input() -> Value {
    let mut input = common::cli::profile(None);
    input["purpose"] = json!("First purpose");
    input
}

/// `project-apply root` of a previewed profile.
fn project_call(tree: &Tree, root: &Path) -> Call {
    let root = root.to_str().unwrap();
    let plan = tree.result(&["project-plan", root], Some(&profile_input()));
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    Call::new(
        &[
            "project-apply",
            root,
            "--plan-digest",
            &digest,
            "--permission-reference",
            PERMISSION,
        ],
        Some(plan),
    )
}

/// `agents-apply root` of a previewed managed section. The project profile is applied first.
fn agents_call(tree: &Tree, root: &Path) -> Call {
    fs::create_dir_all(root.join("skills/moai/workflows")).unwrap();
    tree.settle(&project_call(tree, root));
    let request = json!({"protocol_version": 1, "language": "en",
        "workflow_reference": "skills/moai/workflows/", "local_file": "ignored"});
    let root = root.to_str().unwrap();
    let plan = tree.result(&["agents-plan", root], Some(&request));
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    Call::new(
        &[
            "agents-apply",
            root,
            "--plan-digest",
            &digest,
            "--permission-reference",
            PERMISSION,
        ],
        Some(plan),
    )
}

/// `agents-merge-revert root` of the receipt a real `agents-merge-apply` left. That apply is not
/// one of the three commands and runs without a confirmation.
fn revert_call(tree: &Tree, root: &Path) -> Call {
    fs::write(root.join("AGENTS.local.md"), LOCAL).unwrap();
    let path = root.to_str().unwrap();
    let plan = tree.result(&["agents-merge-plan", path], None);
    assert_eq!(plan["action"], json!("merge"), "{plan}");
    let applied = tree.result(
        &[
            "agents-merge-apply",
            path,
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            PERMISSION,
        ],
        None,
    );
    let id = applied["receipt"].as_str().unwrap();
    revert_of(path, id)
}

fn revert_of(root: &str, id: &str) -> Call {
    Call::new(
        &[
            "agents-merge-revert",
            root,
            "--receipt",
            id,
            "--permission-reference",
            PERMISSION,
        ],
        None,
    )
}

/// The call of `op` with its setup done, at `root`.
fn call_of(op: Op, tree: &Tree, root: &Path) -> Call {
    match op {
        Op::Project => project_call(tree, root),
        Op::Agents => agents_call(tree, root),
        Op::Revert => revert_call(tree, root),
    }
}

/// SPEC-20261202-home-root-apply-confirm AC-1
#[test]
fn a_command_at_home_writes_nothing_without_the_confirmation() {
    for op in OPS {
        let tree = Tree::new();
        let call = call_of(op, &tree, &tree.home);
        let was = tree.snapshot();
        let first = tree.run(&call, None);
        assert_blocked(&first, &listed_at_home(op));
        tree.assert_unchanged(&was, &format!("{op:?}"));
        // The refusal is the same on the second ask: nothing was kept anywhere.
        let second = tree.run(&call, None);
        assert_eq!(assert_blocked(&second, &listed_at_home(op)), first.token());
    }
}

/// SPEC-20261202-home-root-apply-confirm AC-2
#[test]
fn every_road_to_a_home_file_asks() {
    let mut failures = Vec::new();
    for road in ["tool folder", "link to HOME"] {
        let tree = Tree::new();
        let root = match road {
            "tool folder" => tree.folder("home/.claude"),
            _ => {
                let link = tree.base.join("link");
                symlink(&tree.home, &link).unwrap();
                link
            }
        };
        for op in [Op::Project, Op::Revert] {
            let call = call_of(op, &tree, &root);
            let was = tree.snapshot();
            let answer = tree.run(&call, None);
            let wrong = blocked(&answer, &[]).err();
            let changed = tree.changed_since(&was);
            if wrong.is_some() || !changed.is_empty() {
                failures.push(format!("{road} {op:?}: {wrong:?} changed {changed:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// SPEC-20261202-home-root-apply-confirm AC-3
#[test]
fn the_confirmed_command_writes_what_it_wrote_before() {
    for op in OPS {
        let tree = Tree::new();
        let call = call_of(op, &tree, &tree.home);
        let first = tree.run(&call, None);
        let token = assert_blocked(&first, &listed_at_home(op));
        let was = tree.snapshot();
        let done = tree.run(&call, Some(&token));
        assert!(done.success, "{op:?}: {}", done.body);
        let changed = tree.changed_since(&was);
        // Every file the refusal listed is written; the receipt is listed by its folder.
        for line in &listed_at_home(op) {
            let path = line.split_once(' ').unwrap().1;
            assert!(
                changed.iter().any(|c| c == &format!("home/{path}")),
                "{op:?}: {path} not written, changed {changed:?}"
            );
        }
        assert!(
            changed.iter().any(|c| c.contains("receipts")),
            "{op:?}: no receipt, changed {changed:?}"
        );
        match op {
            Op::Project => assert_eq!(done.body["result"]["state"], json!("created")),
            Op::Revert => assert_eq!(done.body["result"]["state"], json!("reverted")),
            Op::Agents => assert!(done.body["result"]["receipt"].is_string()),
        }
    }
}

/// SPEC-20261202-home-root-apply-confirm AC-4
#[test]
fn a_stale_confirmation_writes_nothing() {
    for op in OPS {
        let tree = Tree::new();
        let call = call_of(op, &tree, &tree.home);
        let token = assert_blocked(&tree.run(&call, None), &listed_at_home(op));
        let was = tree.snapshot();
        assert_stale(&tree.run(&call, Some(WRONG_TOKEN)), "a made-up token");
        // The token of another root is no token of this one.
        let other = Tree::new();
        let other_call = call_of(op, &other, &other.home);
        let other_token = assert_blocked(&other.run(&other_call, None), &listed_at_home(op));
        assert_ne!(token, other_token, "{op:?}");
        assert_stale(&tree.run(&call, Some(&other_token)), "another root's token");
        tree.assert_unchanged(&was, &format!("{op:?}"));
    }
    // A listed file that changed after the list was shown makes the token stale.
    let tree = Tree::new();
    let call = revert_call(&tree, &tree.home);
    let token = assert_blocked(&tree.run(&call, None), &listed_at_home(Op::Revert));
    fs::write(tree.home.join("CLAUDE.local.md"), "edited after the list\n").unwrap();
    let was = tree.snapshot();
    assert_stale(&tree.run(&call, Some(&token)), "an edited file");
    tree.assert_unchanged(&was, "an edited file");
}

/// SPEC-20261202-home-root-apply-confirm AC-5
#[test]
fn an_unknown_home_asks_before_writing() {
    let mut failures = Vec::new();
    // The relative value names a real folder that does not hold the project.
    for (name, home) in [
        ("unset", Home::Unset),
        ("empty", Home::Value("")),
        ("relative", Home::Value("home")),
    ] {
        for op in [Op::Project, Op::Revert] {
            let tree = Tree::new();
            let project = tree.folder("project");
            let call = call_of(op, &tree, &project);
            let was = tree.snapshot();
            let answer = tree.run_at(&call, None, &home);
            match blocked(&answer, &[]) {
                Err(why) => failures.push(format!("HOME {name} {op:?}: {why}")),
                Ok(token) => {
                    tree.assert_unchanged(&was, &format!("HOME {name} {op:?}"));
                    let done = tree.run_at(&call, Some(&token), &home);
                    assert!(done.success, "HOME {name} {op:?}: {}", done.body);
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// SPEC-20261202-home-root-apply-confirm AC-6
#[test]
fn a_project_below_home_is_written_as_before() {
    // The empty name is the folder that holds HOME: no file the commands write lies on the way
    // to HOME. The last two only share the start of a name with a tool folder and with HOME.
    for rel in [
        "home/work/project",
        "home/.claude-projects/project",
        "home-beside",
        "",
    ] {
        for op in OPS {
            let mut tree = Tree::new();
            tree.folder("home/.claude");
            let config = tree.folder("config");
            tree.env.push(("CLAUDE_CONFIG_DIR", config));
            let project = tree.folder(rel);
            let call = call_of(op, &tree, &project);
            let done = tree.run(&call, None);
            assert!(done.success, "{rel} {op:?}: {}", done.body);
        }
    }
}

/// SPEC-20261202-home-root-apply-confirm AC-7
#[test]
fn earlier_refusals_come_before_the_confirmation() {
    let tree = Tree::new();
    let call = project_call(&tree, &tree.home);
    let token = assert_blocked(&tree.run(&call, None), &listed_at_home(Op::Project));
    let was = tree.snapshot();
    let with = |extra: &[(&str, &str)]| {
        let mut changed = call.clone();
        for (flag, value) in extra {
            let at = changed.args.iter().position(|a| a == flag).unwrap();
            changed.args[at + 1] = value.to_string();
        }
        changed
    };
    let cases = [
        (
            "no permission reference",
            with(&[("--permission-reference", "")]),
            "permission reference required",
        ),
        (
            "an altered plan digest",
            with(&[("--plan-digest", "sha256:00")]),
            "stale or altered plan; re-preview required",
        ),
    ];
    for (what, case, message) in cases {
        for token in [None, Some(token.as_str()), Some(WRONG_TOKEN)] {
            let answer = tree.run(&case, token);
            assert!(!answer.success, "{what}: {}", answer.body);
            assert!(
                answer.message().starts_with(message),
                "{what} {token:?}: {}",
                answer.body
            );
        }
    }
    tree.assert_unchanged(&was, "an earlier refusal");

    // A receipt id that is no receipt, and a receipts folder that is a link.
    let revert = Tree::new();
    let call = revert_call(&revert, &revert.home);
    let token = assert_blocked(&revert.run(&call, None), &listed_at_home(Op::Revert));
    let was = revert.snapshot();
    let unknown = revert_of(revert.home.to_str().unwrap(), "agents-local-merge-0");
    let linked = {
        let receipts = revert
            .home
            .join(moai_cli::state_root::dir(&revert.home))
            .join("receipts");
        fs::rename(&receipts, revert.base.join("receipts-away")).unwrap();
        symlink(revert.base.join("receipts-away"), &receipts).unwrap();
        call.clone()
    };
    let moved = revert.snapshot();
    for (what, case) in [
        ("an unknown receipt", &unknown),
        ("a linked state folder", &linked),
    ] {
        for token in [None, Some(token.as_str())] {
            let answer = revert.run(case, token);
            assert!(!answer.success, "{what}: {}", answer.body);
            assert!(
                !answer.message().starts_with("write blocked: "),
                "{what} {token:?}: {}",
                answer.body
            );
        }
    }
    revert.assert_unchanged(&moved, "the later refusals");
    assert_ne!(was, moved, "the fixture moved the receipts folder");
}

/// A project that holds `AGENTS.md`, `AGENTS.local.md` and its settled generation, at `root`, and
/// the receipt of the pick `move` there.
fn pick_receipt(tree: &Tree, root: &Path) -> String {
    git_ok(root, &["init", "-q", "-b", "main"]);
    fs::write(root.join("AGENTS.md"), AGENTS).unwrap();
    fs::write(root.join("AGENTS.local.md"), LOCAL).unwrap();
    let path = root.to_str().unwrap();
    let detect = tree.result(&["project-detect", path], None);
    let profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "detected": detect["detected"],
    });
    let plan = tree.result(&["project-plan", path], Some(&profile));
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    tree.settle(&Call::new(
        &[
            "project-apply",
            path,
            "--plan-digest",
            &digest,
            "--permission-reference",
            PERMISSION,
        ],
        Some(plan),
    ));
    let update = tree.result(&["project-update-plan", path], None);
    let generation = step(&update, "generation");
    if generation["state"] == "ready" {
        run_printed(tree, generation);
    }
    let picks = step(
        &tree.result(&["project-update-plan", path], None),
        "agents-picks",
    )
    .clone();
    let choice = picks["preview"]["choices"]
        .as_array()
        .unwrap_or_else(|| panic!("no choices: {picks}"))
        .iter()
        .find(|c| c["id"] == "move")
        .unwrap_or_else(|| panic!("no choice move: {picks}"))
        .clone();
    run_printed(tree, &choice)["receipt"]
        .as_str()
        .unwrap_or_else(|| panic!("no receipt: {choice}"))
        .to_string()
}

fn step<'a>(plan: &'a Value, name: &str) -> &'a Value {
    plan["phases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["steps"].as_array().into_iter().flatten())
        .find(|s| s["step"] == name)
        .unwrap_or_else(|| panic!("no step {name}: {plan}"))
}

/// Runs the command a step or one of its choices prints, the way a session does.
fn run_printed(tree: &Tree, with_apply: &Value) -> Value {
    let argv: Vec<String> = with_apply["apply"]["argv"]
        .as_array()
        .unwrap_or_else(|| panic!("no apply command: {with_apply}"))
        .iter()
        .map(|w| w.as_str().unwrap().to_string())
        .collect();
    let args: Vec<String> = argv[1..]
        .iter()
        .map(|w| {
            if w == "<permission-reference>" {
                PERMISSION.to_string()
            } else {
                w.clone()
            }
        })
        .collect();
    let answer = tree.exec(&args, Some(&with_apply["apply"]["stdin"]), &Home::Tree);
    assert!(answer.success, "{args:?}: {}", answer.body);
    answer.body["result"].clone()
}

/// SPEC-20261202-home-root-apply-confirm AC-8
#[test]
fn a_pick_receipt_is_confirmed_once_for_all_its_parts() {
    let tree = Tree::new();
    let id = pick_receipt(&tree, &tree.home);
    assert!(id.starts_with("agents-pick-"), "{id}");
    let call = revert_of(tree.home.to_str().unwrap(), &id);
    let was = tree.snapshot();
    let first = tree.run(&call, None);
    let token = assert_blocked(&first, &["CLAUDE.local.md".to_string()]);
    tree.assert_unchanged(&was, "a pick revert without the confirmation");
    // One token undoes every part: nothing is kept back for another confirmation.
    let done = tree.run(&call, Some(&token));
    assert!(done.success, "{}", done.body);
    assert_eq!(
        done.body["result"]["state"],
        json!("reverted"),
        "{}",
        done.body
    );
    assert_eq!(done.body["result"]["kept"], json!([]), "{}", done.body);
    assert!(!tree.home.join("CLAUDE.local.md").exists());
    assert_eq!(
        fs::read_to_string(tree.home.join("AGENTS.md")).unwrap(),
        AGENTS
    );
}

/// SPEC-20261202-home-root-apply-confirm AC-9
#[test]
fn the_help_says_what_the_confirmation_is() {
    for command in ["project-apply", "agents-apply", "agents-merge-revert"] {
        let out = Tree::new()
            .command_for(common::MOAI_BIN, &[command, "--help"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{command}: {out:?}");
        let help = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for words in ["--confirm-home", "shown to the user"] {
            assert!(help.contains(words), "{command}: no `{words}` in: {help}");
        }
    }
}

/// Switches the project `demo` into the home layout the way a verified layout apply leaves it: the
/// pointer file that makes the resolvers of the applies read their stores below HOME.
fn switch_layout(tree: &Tree) -> PathBuf {
    let dir = tree
        .home
        .join(moai_cli::state_root::dir(&tree.home))
        .join("projects/demo");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("layout.json"), b"{}").unwrap();
    dir
}

/// SPEC-20261202-home-root-apply-confirm REQ-1, REQ-2 and D-4 (audit of C-667): a revert in a
/// project whose layout is switched into HOME asks about every HOME file it writes, or writes none.
#[test]
fn a_switched_project_reverts_without_a_write_below_home() {
    for pick in [false, true] {
        let tree = Tree::new();
        tree.folder("home/.claude");
        let project = tree.folder("home/work/project");
        let id = if pick {
            pick_receipt(&tree, &project)
        } else {
            // The switch names the project through its profile, so the profile is on disk first.
            tree.settle(&project_call(&tree, &project));
            let call = revert_call(&tree, &project);
            let at = call.args.iter().position(|a| a == "--receipt").unwrap();
            call.args[at + 1].clone()
        };
        let state = switch_layout(&tree);
        // The control: the switch is live in this fixture, because an apply of the same project
        // lists its receipt below HOME and asks.
        let apply = tree.run(&project_call(&tree, &project), None);
        assert_eq!(apply.kind(), "blocked", "pick={pick}: {}", apply.body);
        assert!(
            apply.message().contains("<receipt>"),
            "pick={pick}: the apply lists no receipt: {}",
            apply.body
        );
        let before = tree.snapshot();
        let answer = tree.run(&revert_of(project.to_str().unwrap(), &id), None);
        let changed = tree.changed_since(&before);
        // The snapshot names paths from the tree; HOME is its `home` folder.
        let state_folder = Path::new("home").join(moai_cli::state_root::dir(&tree.home));
        let below_home: Vec<_> = changed
            .iter()
            .filter(|p| Path::new(p).starts_with(&state_folder))
            .collect();
        // Nothing the revert writes lies in HOME, so it asks nothing and writes none there.
        assert!(answer.success, "pick={pick}: {}", answer.body);
        assert!(
            below_home.is_empty(),
            "pick={pick}: a revert that asked nothing wrote below HOME: {below_home:?}"
        );
        // Its receipt is the one beside the project, now marked as reverted.
        let receipt = project
            .join(moai_cli::state_root::dir(&project))
            .join("receipts")
            .join(&id)
            .join("receipt.json");
        let saved: Value = serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
        assert!(
            saved["status"]
                .as_str()
                .is_some_and(|s| s.starts_with("reverted")),
            "pick={pick}: {saved}"
        );
        assert!(
            !state.join("receipts").exists(),
            "pick={pick}: receipts were written into the switched store {}",
            state.display()
        );
    }
}
