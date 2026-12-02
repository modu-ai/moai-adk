//! SPEC-20261202-apply-recover-home: `apply-recover` asks for a confirmation before it reverts a
//! HOME file. Every HOME here is a folder inside a temporary tree, and every child process starts
//! from a cleared environment.
#![cfg(unix)]

mod common;

use common::cli::{ok_result, write_file};
use common::home::{Entry, TempHome};
use moai_cli::apply::{Receipt, ReceiptEntry};
use serde_json::{json, Value};
use std::{
    ffi::OsStr,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const ID: &str = "agents-apply-fixture-1";
const PERMISSION: &str = "fixture-approved";
const WRONG_TOKEN: &str = "sha256:0000";
const NOT_REGULAR: &str = "target is not a bounded regular file";

/// What a recovery does with one published file: `("restore" or "remove", receipt path)`.
type Change<'a> = (&'a str, &'a str);

const AT_HOME: [Change; 2] = [("restore", "notes.txt"), ("remove", ".gitignore")];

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

    fn command(&self, args: &[&str]) -> Command {
        self.command_for(common::MOAI_BIN, args)
    }

    fn recover_command(
        &self,
        root: &Path,
        id: &str,
        permission: &str,
        token: Option<&str>,
    ) -> Command {
        let mut cmd = self.command(&["apply-recover"]);
        cmd.arg(root)
            .args(["--receipt", id, "--permission-reference", permission]);
        if let Some(token) = token {
            cmd.args(["--confirm-home", token]);
        }
        cmd
    }

    fn recover(&self, root: &Path, token: Option<&str>) -> Answer {
        answer(self.recover_command(root, ID, PERMISSION, token))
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

    fn assert_unchanged(&self, was: &[Entry], what: &str) {
        let changed = self.changed_since(was);
        assert!(changed.is_empty(), "{what}: changed {changed:?}");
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
}

fn answer(mut cmd: Command) -> Answer {
    let out = cmd.output().unwrap();
    let body = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| json!({"stderr": String::from_utf8_lossy(&out.stderr)}));
    Answer {
        success: out.status.success(),
        body,
    }
}

/// The token of the blocked refusal that lists every change of `listed` and none of `unlisted`,
/// or what is wrong with the answer.
fn blocked(answer: &Answer, listed: &[Change], unlisted: &[Change]) -> Result<String, String> {
    let message = answer.message();
    let token = message
        .split_whitespace()
        .skip_while(|word| *word != "--confirm-home")
        .nth(1)
        .unwrap_or("");
    let digits = token.strip_prefix("sha256:").unwrap_or("");
    let names = |(action, path): &Change| message.contains(&format!("{action} {path}"));
    let mut wrong = Vec::new();
    if answer.success {
        wrong.push("exit status 0".to_string());
    }
    if answer.kind() != "blocked" {
        wrong.push("error.kind is not blocked".into());
    }
    if !message.starts_with("recover blocked: ") {
        wrong.push("no `recover blocked: ` prefix".into());
    }
    if !message.contains("nothing was written") {
        wrong.push("no `nothing was written`".into());
    }
    for change in listed.iter().filter(|c| !names(c)) {
        wrong.push(format!("not listed: {change:?}"));
    }
    for (_, path) in unlisted {
        if names(&("restore", path)) || names(&("remove", path)) {
            wrong.push(format!("listed, but no HOME file: {path}"));
        }
    }
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_alphanumeric()) {
        wrong.push("no `--confirm-home sha256:...` token".into());
    }
    if wrong.is_empty() {
        Ok(token.to_string())
    } else {
        Err(format!("{}; answer {}", wrong.join(", "), answer.body))
    }
}

#[track_caller]
fn assert_blocked(answer: &Answer, listed: &[Change], unlisted: &[Change]) -> String {
    blocked(answer, listed, unlisted).unwrap_or_else(|why| panic!("{why}"))
}

#[track_caller]
fn assert_stale(answer: &Answer, what: &str) {
    assert!(!answer.success, "{what}: {}", answer.body);
    assert_eq!(answer.kind(), "stale_plan", "{what}: {}", answer.body);
    assert!(
        answer.message().starts_with("stale or altered plan"),
        "{what}: {}",
        answer.body
    );
}

fn old_bytes(path: &str) -> Vec<u8> {
    format!("before {path}\n").into_bytes()
}

fn new_bytes(path: &str) -> Vec<u8> {
    format!("after {path}\n").into_bytes()
}

fn store(root: &Path) -> PathBuf {
    root.join(moai_cli::apply::receipts_rel(root))
}

fn receipt_file(root: &Path) -> PathBuf {
    store(root).join(format!("{ID}.json"))
}

/// Where the receipt keeps the earlier bytes of `path`.
fn kept_file(root: &Path, path: &str) -> PathBuf {
    store(root).join(format!("{ID}.before")).join(path)
}

fn published(path: &str, before: Option<String>) -> Value {
    json!({"path": path, "decision": "merge", "before_sha256": before,
        "after_sha256": moai_cli::digest(&new_bytes(path)), "published": true, "error": null})
}

/// The state one apply leaves: the written files, the kept bytes and a hand-written receipt.
fn write_receipt(root: &Path, changes: &[Change]) {
    let mut entries = Vec::new();
    for &(action, path) in changes {
        write_file(root, path, &new_bytes(path));
        let before = (action == "restore").then(|| old_bytes(path));
        if let Some(bytes) = &before {
            write_file(root, kept_file(root, path).to_str().unwrap(), bytes);
        }
        entries.push(published(path, before.map(|b| moai_cli::digest(&b))));
    }
    let receipt = json!({"schema_version": 1, "request_id": ID, "operation": "agents.apply",
        "clone_id": null, "workspace_id": null, "entries": entries, "status": "complete"});
    let bytes = serde_json::to_vec(&receipt).unwrap();
    write_file(root, receipt_file(root).to_str().unwrap(), &bytes);
}

fn paths<'a>(changes: &[Change<'a>]) -> Vec<&'a str> {
    changes.iter().map(|(_, path)| *path).collect()
}

/// The `result` of a successful recovery of a hand-written receipt.
fn reverted_result(reverted: &[&str], skipped: &[&str]) -> Value {
    let skipped: Vec<Value> = skipped
        .iter()
        .map(|p| json!({"path": p, "reason": "user_changed_since_apply"}))
        .collect();
    json!({"state": "reverted", "receipt": ID, "operation": "agents.apply",
        "reverted": reverted, "skipped": skipped, "host_verified": false})
}

#[track_caller]
fn assert_reverted(root: &Path, changes: &[Change]) {
    for &(action, path) in changes {
        let want = (action == "restore").then(|| old_bytes(path));
        assert_eq!(fs::read(root.join(path)).ok(), want, "{action} {path}");
    }
}

/// Runs a command that reads `input` on stdin and returns its `result`.
fn piped(mut cmd: Command, input: &Value) -> Value {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, input.to_string().as_bytes());
    ok_result(&child.wait_with_output().unwrap())
}

/// A real `project-plan` and `project-apply` with HOME as the project: the receipt id and the
/// entries it published.
fn apply_profile(tree: &Tree, purpose: &str) -> (String, Vec<ReceiptEntry>) {
    let home = tree.home.to_str().unwrap();
    let mut input = common::cli::profile(None);
    input["purpose"] = json!(purpose);
    let plan = piped(tree.command(&["project-plan", home]), &input);
    let apply = |token: Option<&str>| {
        let mut cmd = tree.command(&[
            "project-apply",
            home,
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            PERMISSION,
        ]);
        if let Some(token) = token {
            cmd.args(["--confirm-home", token]);
        }
        cmd
    };
    // The apply at HOME waits for the confirmation (SPEC-20261202-home-root-apply-confirm): the
    // fixture confirms it with the token of the blocked answer, the way a person does.
    let mut first = apply(None);
    let mut child = first
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, plan.to_string().as_bytes());
    let out = child.wait_with_output().unwrap();
    let body: Value = serde_json::from_slice(&out.stdout).unwrap();
    let applied = if body["ok"] == json!(true) {
        body["result"].clone()
    } else {
        let message = body["error"]["message"].as_str().unwrap_or("");
        let token = message
            .split_whitespace()
            .skip_while(|word| *word != "--confirm-home")
            .nth(1)
            .unwrap_or_else(|| panic!("no token in {body}"));
        piped(apply(Some(token)), &plan)
    };
    let id = applied["receipt"].as_str().unwrap().to_string();
    let bytes = fs::read(store(&tree.home).join(format!("{id}.json"))).unwrap();
    let receipt: Receipt = serde_json::from_slice(&bytes).unwrap();
    let entries: Vec<ReceiptEntry> = receipt
        .entries
        .into_iter()
        .filter(|e| e.published)
        .collect();
    assert!(!entries.is_empty(), "the apply published nothing");
    (id, entries)
}

fn changes_of(entries: &[ReceiptEntry]) -> Vec<Change<'_>> {
    entries
        .iter()
        .map(|e| match e.before_sha256 {
            Some(_) => ("restore", e.path.as_str()),
            None => ("remove", e.path.as_str()),
        })
        .collect()
}

/// SPEC-20261202-apply-recover-home AC-1
#[test]
fn a_recover_at_home_writes_nothing_without_the_confirmation() {
    // Two real receipts: one that created files and one that replaced them.
    let fresh = Tree::new();
    let created = apply_profile(&fresh, "First purpose");
    let changed = Tree::new();
    apply_profile(&changed, "First purpose");
    let updated = apply_profile(&changed, "Second purpose");
    assert!(changes_of(&created.1).iter().any(|c| c.0 == "remove"));
    assert!(changes_of(&updated.1).iter().any(|c| c.0 == "restore"));

    for (tree, (id, entries)) in [(&fresh, &created), (&changed, &updated)] {
        let was = tree.snapshot();
        let first = answer(tree.recover_command(&tree.home, id, PERMISSION, None));
        assert_blocked(&first, &changes_of(entries), &[]);
        tree.assert_unchanged(&was, id);
    }

    let tree = Tree::new();
    write_receipt(&tree.home, &AT_HOME);
    let was = tree.snapshot();
    assert_blocked(&tree.recover(&tree.home, None), &AT_HOME, &[]);
    tree.assert_unchanged(&was, "a hand-written receipt");
}

/// One road to a HOME file. Without a confirmation the answer lists the HOME files and nothing
/// changes; the token of that answer then reverts the whole receipt.
fn road(tree: &Tree, root: &Path, home: &[Change], other: &[Change]) -> Result<(), String> {
    let all = [home, other].concat();
    write_receipt(root, &all);
    let was = tree.snapshot();
    let token = blocked(&tree.recover(root, None), home, other)?;
    let changed = tree.changed_since(&was);
    if !changed.is_empty() {
        return Err(format!("the refusal changed {changed:?}"));
    }
    let confirmed = tree.recover(root, Some(&token));
    if confirmed.body["result"] != reverted_result(&paths(&all), &[]) {
        return Err(format!(
            "the confirmed recovery answered {}",
            confirmed.body
        ));
    }
    assert_reverted(root, &all);
    Ok(())
}

/// SPEC-20261202-apply-recover-home AC-2
#[test]
fn every_road_to_a_home_file_asks() {
    const FILES: [Change; 2] = [("restore", "settings.json"), ("remove", "made.txt")];
    const UNDER_HOME: [Change; 2] = [("restore", "home/notes.txt"), ("remove", "home/made.txt")];
    const SOURCE: [Change; 1] = [("restore", "src.txt")];
    let mut failures = Vec::new();
    let mut check = |name: &str, tree: &Tree, root: &Path, home: &[Change], other: &[Change]| {
        if let Err(why) = road(tree, root, home, other) {
            failures.push(format!("{name}: {why}"));
        }
    };

    for folder in [
        moai_cli::state_root::MOAI_DIR,
        moai_cli::HOME_STATE_DIR,
        ".claude",
        ".codex",
        ".omp",
        ".agents",
    ] {
        let tree = Tree::new();
        let root = tree.folder(tree.home.join(folder));
        check(&format!("root HOME/{folder}"), &tree, &root, &FILES, &[]);
    }

    let tree = Tree::new();
    let old = tree.home.join(moai_cli::state_root::MOAI_DIR);
    let root = tree.folder(old.join("worktrees/old"));
    check(
        "an old worktree in a state folder",
        &tree,
        &root,
        &FILES,
        &[],
    );

    let tree = Tree::new();
    check("root holds HOME", &tree, &tree.base, &UNDER_HOME, &[]);

    let mut tree = Tree::new();
    let real = tree.home.clone();
    tree.home = tree.base.join("home-link");
    symlink(&real, &tree.home).unwrap();
    check("HOME is a link", &tree, &real, &FILES, &[]);

    let mut tree = Tree::new();
    let outer = tree.folder("outer");
    let real = tree.folder("outer/home");
    tree.home = tree.base.join("home-link");
    symlink(&real, &tree.home).unwrap();
    check(
        "root holds the folder HOME links to",
        &tree,
        &outer,
        &UNDER_HOME,
        &[],
    );

    for (name, below) in [("a link to HOME", ""), ("a link into HOME", ".claude")] {
        let tree = Tree::new();
        let real = tree.folder(tree.home.join(below));
        let door = tree.base.join("door");
        symlink(&real, &door).unwrap();
        check(&format!("root is {name}"), &tree, &door, &FILES, &[]);
    }

    let linked_tool_folder = || {
        let tree = Tree::new();
        let project = tree.folder("project");
        let dotfiles = tree.folder("project/dotfiles");
        symlink(&dotfiles, tree.home.join(".claude")).unwrap();
        (tree, project, dotfiles)
    };
    let (tree, project, _) = linked_tool_folder();
    check(
        "a project a HOME tool folder links into",
        &tree,
        &project,
        &[("restore", "dotfiles/settings.json")],
        &SOURCE,
    );
    let (tree, _, dotfiles) = linked_tool_folder();
    check(
        "root is the folder a HOME tool folder links to",
        &tree,
        &dotfiles,
        &FILES,
        &[],
    );

    for variable in ["CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
        let mut tree = Tree::new();
        let config = tree.folder("config");
        tree.env.push((variable, config.clone()));
        let name = format!("root is {variable} outside HOME");
        check(&name, &tree, &config, &FILES, &[]);

        let mut tree = Tree::new();
        let project = tree.folder("project");
        let config = tree.folder("project/config");
        tree.env.push((variable, config));
        check(
            &format!("{variable} inside the project"),
            &tree,
            &project,
            &[("restore", "config/settings.json")],
            &SOURCE,
        );
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// SPEC-20261202-apply-recover-home AC-3
#[test]
fn the_confirmed_recover_reverts_the_home_files() {
    let tree = Tree::new();
    let [notes, ignore] = AT_HOME;
    let changes = [notes, ignore, ("restore", "edited.txt")];
    write_receipt(&tree.home, &changes);
    fs::write(tree.home.join("edited.txt"), "the user's edit\n").unwrap();
    let token = assert_blocked(&tree.recover(&tree.home, None), &AT_HOME, &[]);
    let done = tree.recover(&tree.home, Some(&token));
    assert!(done.success, "{}", done.body);
    assert_eq!(
        done.body["result"],
        reverted_result(&paths(&AT_HOME), &["edited.txt"])
    );
    assert_reverted(&tree.home, &AT_HOME);
    assert_eq!(
        fs::read_to_string(tree.home.join("edited.txt")).unwrap(),
        "the user's edit\n"
    );

    // A real update of the profile at HOME goes back to the bytes of the first apply.
    let tree = Tree::new();
    apply_profile(&tree, "First purpose");
    let (id, entries) = apply_profile(&tree, "Second purpose");
    let listed = changes_of(&entries);
    let first = answer(tree.recover_command(&tree.home, &id, PERMISSION, None));
    let token = assert_blocked(&first, &listed, &[]);
    let done = answer(tree.recover_command(&tree.home, &id, PERMISSION, Some(&token)));
    assert!(done.success, "{}", done.body);
    assert_eq!(done.body["result"]["state"], json!("reverted"));
    assert_eq!(done.body["result"]["reverted"], json!(paths(&listed)));
    assert_eq!(done.body["result"]["skipped"], json!([]));
    for entry in &entries {
        let now = fs::read(tree.home.join(&entry.path)).ok();
        assert_eq!(
            now.as_deref().map(moai_cli::digest),
            entry.before_sha256,
            "{}",
            entry.path
        );
    }

    // REQ-7: a receipt without a HOME file ignores the option.
    let tree = Tree::new();
    let project = tree.folder("home/work/project");
    write_receipt(&project, &AT_HOME);
    let done = tree.recover(&project, Some(WRONG_TOKEN));
    assert!(done.success, "{}", done.body);
    assert_eq!(done.body["result"], reverted_result(&paths(&AT_HOME), &[]));
    assert_reverted(&project, &AT_HOME);
}

/// SPEC-20261202-apply-recover-home AC-4
#[test]
fn a_stale_confirmation_writes_nothing() {
    let tree = Tree::new();
    let home = &tree.home;
    write_receipt(home, &AT_HOME);
    let token = assert_blocked(&tree.recover(home, None), &AT_HOME, &[]);
    let refused = |token: &str, what: &str| {
        let was = tree.snapshot();
        assert_stale(&tree.recover(home, Some(token)), what);
        tree.assert_unchanged(&was, what);
    };

    refused(WRONG_TOKEN, "another token");
    refused("", "an empty token");

    let notes = home.join("notes.txt");
    fs::write(&notes, "edited after the preview\n").unwrap();
    refused(&token, "a target's bytes changed");
    fs::write(&notes, new_bytes("notes.txt")).unwrap();

    let ignore = home.join(".gitignore");
    fs::remove_file(&ignore).unwrap();
    refused(&token, "a target was removed");
    fs::write(&ignore, new_bytes(".gitignore")).unwrap();

    let receipt = receipt_file(home);
    let original = fs::read(&receipt).unwrap();
    fs::write(&receipt, [original.as_slice(), b"\n"].concat()).unwrap();
    refused(&token, "the receipt changed");
    fs::write(&receipt, &original).unwrap();

    // The same receipt and files under another root.
    let first = tree.folder("home/.claude");
    let second = tree.folder("home/.codex");
    write_receipt(&first, &AT_HOME);
    write_receipt(&second, &AT_HOME);
    let foreign = assert_blocked(&tree.recover(&first, None), &AT_HOME, &[]);
    let was = tree.snapshot();
    assert_stale(&tree.recover(&second, Some(&foreign)), "another root");
    tree.assert_unchanged(&was, "another root");

    // With everything as it was previewed, the token still works.
    let done = tree.recover(home, Some(&token));
    assert!(done.success, "{}", done.body);
    assert_reverted(home, &AT_HOME);
}

/// SPEC-20261202-apply-recover-home AC-5
#[test]
fn a_mixed_receipt_waits_and_a_stop_names_what_changed() {
    const HOME_FILES: [Change; 2] = [
        ("restore", "home/notes.txt"),
        ("restore", "home/broken.txt"),
    ];
    const OTHERS: [Change; 3] = [
        ("restore", "skip.txt"),
        ("restore", "project.txt"),
        ("remove", "later.txt"),
    ];
    let changes = [
        OTHERS[0],
        OTHERS[1],
        HOME_FILES[0],
        HOME_FILES[1],
        OTHERS[2],
    ];
    for (folder_at_kept_bytes, cause) in [
        (false, "receipt backup not found; inspect before recovering"),
        (true, NOT_REGULAR),
    ] {
        // The root holds HOME, so only the files below `home/` are HOME files.
        let tree = Tree::new();
        let root = tree.base.clone();
        write_receipt(&root, &changes);
        fs::write(root.join("skip.txt"), "the user's edit\n").unwrap();
        let kept = kept_file(&root, "home/broken.txt");
        fs::remove_file(&kept).unwrap();
        if folder_at_kept_bytes {
            fs::create_dir(&kept).unwrap();
        }

        let was = tree.snapshot();
        let token = assert_blocked(&tree.recover(&root, None), &HOME_FILES, &OTHERS);
        tree.assert_unchanged(&was, "a mixed receipt without a confirmation");

        let stopped = tree.recover(&root, Some(&token));
        assert!(!stopped.success, "{}", stopped.body);
        assert_eq!(stopped.kind(), "partial", "{}", stopped.body);
        assert_eq!(
            stopped.message(),
            format!(
                "partial apply: recover {ID} reverted [project.txt, home/notes.txt]; \
                 failed at home/broken.txt: {cause}; \
                 skipped [skip.txt: user_changed_since_apply]; not attempted [later.txt]"
            )
        );
        assert_reverted(&root, &[OTHERS[1], HOME_FILES[0]]);
        for path in ["home/broken.txt", "later.txt"] {
            assert_eq!(fs::read(root.join(path)).unwrap(), new_bytes(path));
        }
        assert_eq!(
            fs::read_to_string(root.join("skip.txt")).unwrap(),
            "the user's edit\n"
        );
    }
}

const TWO_FILES: [Change; 2] = [("restore", "first.txt"), ("restore", "sub/second.txt")];

fn append_entry(tree: &Tree, path: &str) {
    let file = receipt_file(&tree.home);
    let mut receipt: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let entries = receipt["entries"].as_array_mut().unwrap();
    entries.push(published(path, None));
    fs::write(&file, serde_json::to_vec(&receipt).unwrap()).unwrap();
}

/// Moves `path` out of HOME and leaves a link to it in its place.
fn link_away(tree: &Tree, path: &str) {
    let moved = tree.folder("elsewhere").join("moved");
    fs::rename(tree.home.join(path), &moved).unwrap();
    symlink(&moved, tree.home.join(path)).unwrap();
}

fn folder_over(file: &Path) {
    fs::remove_file(file).unwrap();
    fs::create_dir(file).unwrap();
}

/// SPEC-20261202-apply-recover-home AC-6
#[test]
fn earlier_refusals_come_before_the_confirmation() {
    type Break = fn(&Tree);
    const BOUNDS: &str = "receipt path is not a bounded relative path; refused";
    const LINK: &str = "symlink target refused";
    // (case, permission reference, receipt id, error kind, message, how the fixture breaks)
    let cases: [(&str, &str, &str, &str, &str, Break); 9] = [
        (
            "permission reference",
            "placeholder",
            ID,
            "permission_reference_missing",
            "permission reference required",
            |_| (),
        ),
        (
            "receipt id",
            PERMISSION,
            "../escape",
            "invalid_input",
            "invalid receipt id; refused",
            |_| (),
        ),
        ("path guard", PERMISSION, ID, "invalid_input", BOUNDS, |t| {
            append_entry(t, "../outside.txt")
        }),
        (
            "receipt store path",
            PERMISSION,
            ID,
            "invalid_input",
            "receipt names a receipt store path; refused",
            |t| {
                let rel = moai_cli::apply::receipts_rel(&t.home);
                append_entry(t, &format!("{rel}/other.json"))
            },
        ),
        (
            "link at the first target",
            PERMISSION,
            ID,
            "invalid_input",
            LINK,
            |t| link_away(t, "first.txt"),
        ),
        (
            "link at a later target",
            PERMISSION,
            ID,
            "invalid_input",
            LINK,
            |t| link_away(t, "sub/second.txt"),
        ),
        (
            "link at a folder above a target",
            PERMISSION,
            ID,
            "invalid_input",
            LINK,
            |t| link_away(t, "sub"),
        ),
        (
            "folder at the first target",
            PERMISSION,
            ID,
            "invalid_input",
            NOT_REGULAR,
            |t| folder_over(&t.home.join("first.txt")),
        ),
        (
            "folder at a later target",
            PERMISSION,
            ID,
            "invalid_input",
            NOT_REGULAR,
            |t| folder_over(&t.home.join("sub/second.txt")),
        ),
    ];
    let mut failures = Vec::new();
    for (name, permission, id, kind, message, break_it) in cases {
        for token in [None, Some(WRONG_TOKEN)] {
            let tree = Tree::new();
            write_receipt(&tree.home, &TWO_FILES);
            break_it(&tree);
            let was = tree.snapshot();
            let got = answer(tree.recover_command(&tree.home, id, permission, token));
            if got.success || got.kind() != kind || got.message() != message {
                failures.push(format!("{name}, token {token:?}: answer {}", got.body));
            }
            let changed = tree.changed_since(&was);
            if !changed.is_empty() {
                failures.push(format!("{name}, token {token:?}: changed {changed:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    // A token that matched the preview does not get past what appeared afterwards.
    let later: [(&str, &str, Break); 3] = [
        ("a folder at a target", NOT_REGULAR, |t| {
            folder_over(&t.home.join("first.txt"))
        }),
        ("a link at a target", LINK, |t| link_away(t, "first.txt")),
        ("a folder at the kept bytes", NOT_REGULAR, |t| {
            folder_over(&kept_file(&t.home, "first.txt"))
        }),
    ];
    for (name, message, break_it) in later {
        let tree = Tree::new();
        write_receipt(&tree.home, &TWO_FILES);
        let token = assert_blocked(&tree.recover(&tree.home, None), &TWO_FILES, &[]);
        break_it(&tree);
        let was = tree.snapshot();
        let unconfirmed = tree.recover(&tree.home, None);
        assert!(!unconfirmed.success, "{name}: {}", unconfirmed.body);
        tree.assert_unchanged(&was, name);
        let got = tree.recover(&tree.home, Some(&token));
        assert!(!got.success, "{name}: {}", got.body);
        assert_eq!(got.kind(), "invalid_input", "{name}: {}", got.body);
        assert_eq!(got.message(), message, "{name}");
        tree.assert_unchanged(&was, name);
    }
}

/// SPEC-20261202-apply-recover-home AC-7
#[test]
fn an_unknown_home_asks_before_writing() {
    let mut failures = Vec::new();
    // The relative value names a real folder that does not hold the project.
    for home in [None, Some(""), Some("home")] {
        let tree = Tree::new();
        let project = tree.folder("project");
        write_receipt(&project, &AT_HOME);
        let run = |token: Option<&str>| {
            let mut cmd = tree.recover_command(&project, ID, PERMISSION, token);
            cmd.env_remove("USERPROFILE");
            match home {
                Some(value) => cmd.env("HOME", value),
                None => cmd.env_remove("HOME"),
            };
            answer(cmd)
        };
        let was = tree.snapshot();
        match blocked(&run(None), &AT_HOME, &[]) {
            Err(why) => failures.push(format!("HOME {home:?}: {why}")),
            Ok(token) => {
                tree.assert_unchanged(&was, "an unknown HOME");
                let done = run(Some(&token));
                assert!(done.success, "HOME {home:?}: {}", done.body);
                assert_reverted(&project, &AT_HOME);
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// SPEC-20261202-apply-recover-home AC-8
#[test]
fn the_library_recover_refuses_home_files() {
    const CHILD_ROOT: &str = "RECOVER_HOME_TEST_ROOT";
    if let Some(root) = std::env::var_os(CHILD_ROOT) {
        // The child: its HOME is the temporary folder the parent set.
        let error = moai_cli::apply::recover(Path::new(&root), ID, PERMISSION)
            .expect_err("a library recover without a confirmation must fail");
        assert!(error.contains("--confirm-home"), "{error}");
        return;
    }
    let tree = Tree::new();
    write_receipt(&tree.home, &AT_HOME);
    let was = tree.snapshot();
    let test = "the_library_recover_refuses_home_files";
    let out = tree
        .command_for(
            std::env::current_exe().unwrap(),
            &["--exact", test, "--nocapture", "--test-threads=1"],
        )
        .env(CHILD_ROOT, &tree.home)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "the child failed:\n{text}");
    assert!(text.contains("1 passed; 0 failed"), "{text}");
    tree.assert_unchanged(&was, "the library recover");
}

/// SPEC-20261202-apply-recover-home AC-9
#[test]
fn a_project_below_home_recovers_as_before() {
    const PLAIN: [Change; 2] = [("restore", "notes.txt"), ("remove", "made.txt")];
    const OWN: [Change; 3] = [
        ("restore", ".claude/settings.json"),
        ("restore", "notes.txt"),
        ("remove", "made.txt"),
    ];
    // The last two only share the start of a name with a tool folder and with HOME.
    let projects: [(&str, &[Change]); 4] = [
        ("home/work/project", &PLAIN),
        ("home/work/own-tool-folder", &OWN),
        ("home/.claude-projects/project", &PLAIN),
        ("home-beside", &PLAIN),
    ];
    for (rel, changes) in projects {
        let mut tree = Tree::new();
        tree.folder("home/.claude");
        let config = tree.folder("config");
        tree.env.push(("CLAUDE_CONFIG_DIR", config));
        let project = tree.folder(rel);
        let all = [changes, &[("restore", "edited.txt")]].concat();
        write_receipt(&project, &all);
        fs::write(project.join("edited.txt"), "the user's edit\n").unwrap();
        let done = tree.recover(&project, None);
        assert!(done.success, "{rel}: {}", done.body);
        assert_eq!(
            done.body["result"],
            reverted_result(&paths(changes), &["edited.txt"]),
            "{rel}"
        );
        assert_reverted(&project, changes);
        assert_eq!(
            fs::read_to_string(project.join("edited.txt")).unwrap(),
            "the user's edit\n"
        );
    }
}

/// SPEC-20261202-apply-recover-home AC-11
#[test]
fn the_help_says_what_the_confirmation_is() {
    let out = Tree::new()
        .command(&["apply-recover", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let help = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for words in ["--confirm-home", "shown to the user"] {
        assert!(help.contains(words), "no `{words}` in: {help}");
    }
}
