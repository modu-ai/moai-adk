//! SPEC-20261201-glm-key-modes: named glm keys and the binding of a project to one of them,
//! through the real binary. Every case uses a temporary HOME and synthetic values; the real
//! home, the real vault and any OS key store are never read. No output may hold a key, except
//! the stdout of a `key-helper` that hands one out.
//!
//! The layout the cases build and read: a named entry is `<vault>/_name-<name>/glm.key` in the
//! stored entry format, sealed to the folder `_name-<name>`; the binding of a project is
//! `<vault>/<project folder>/glm.use`, one line holding the name, file `0600`, folders `0700`.
#![cfg(unix)]

mod common;
use common::home::{Entry, TempHome};
use common::pty::output_within;
use moai_cli::key_vault::{self, Scope};
use serde_json::Value;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Output;

const WORK_KEY: &str = "FAKE-glm-work-key-not-real";
const TEAM_KEY: &str = "FAKE-glm-team-key-not-real";
const PROJECT_KEY: &str = "FAKE-glm-project-key-not-real";
const SHARED_KEY: &str = "FAKE-glm-shared-key-not-real";
const ENV_KEY: &str = "FAKE-glm-env-key-not-real";
const NEW_KEY: &str = "FAKE-glm-new-key-not-real";
const PLANTED_KEY: &str = "FAKE-glm-planted-key-not-real";
const ALL_KEYS: [&str; 7] = [
    WORK_KEY,
    TEAM_KEY,
    PROJECT_KEY,
    SHARED_KEY,
    ENV_KEY,
    NEW_KEY,
    PLANTED_KEY,
];

const TOKEN: &str = "ANTHROPIC_AUTH_TOKEN";
const ENV_SOURCE: &str = "env:ANTHROPIC_AUTH_TOKEN";
const WORK_SOURCE: &str = "vault:named:glm:work";
const TEAM_SOURCE: &str = "vault:named:glm:team";
const PROJECT_SOURCE: &str = "vault:project:glm";
const SHARED_SOURCE: &str = "vault:shared:glm";

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn holds(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|w| w == text.as_bytes())
}

fn both_streams(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn assert_no_key(text: &str, what: &str) {
    for key in ALL_KEYS {
        assert!(!text.contains(key), "{what}: key text in the output");
    }
}

/// Nothing under the HOME was added, removed or rewritten.
fn assert_unchanged(before: &[Entry], after: &[Entry], what: &str) {
    let gone = before
        .iter()
        .filter(|e| !after.contains(e))
        .map(|e| format!("before: {} {}", e.kind, e.path));
    let new = after
        .iter()
        .filter(|e| !before.contains(e))
        .map(|e| format!("after: {} {}", e.kind, e.path));
    let changed: Vec<String> = gone.chain(new).collect();
    assert!(changed.is_empty(), "{what}: the HOME changed: {changed:#?}");
}

/// Every file and link of a snapshot, without the folders and the times.
fn files(snapshot: &[Entry]) -> Vec<(String, Vec<u8>)> {
    snapshot
        .iter()
        .filter(|e| e.kind != "dir")
        .map(|e| (e.path.clone(), e.bytes.clone()))
        .collect()
}

/// Removes whatever stands at `path`: a file, a link or an empty folder.
fn clear_path(path: &Path) {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => fs::remove_dir(path).unwrap(),
        Ok(_) => fs::remove_file(path).unwrap(),
        Err(_) => {}
    }
}

/// The reason `key-which` reports is the one the launcher prints for the same folder.
fn assert_same_reason(blocked: &Value, launcher: &str) {
    let reason = blocked
        .as_str()
        .or_else(|| blocked["reason"].as_str())
        .unwrap_or_else(|| panic!("no reason in blocked: {blocked}"));
    assert!(!reason.is_empty(), "an empty reason: {blocked}");
    assert!(
        launcher.contains(reason),
        "not the launcher's reason: {blocked} against {launcher}"
    );
    if let Some(code) = blocked["code"].as_str() {
        assert!(launcher.contains(code), "{blocked} against {launcher}");
    }
}

/// A temporary HOME by its canonical path, with `work`, a folder that is no git work tree.
struct Fx {
    tmp: TempHome,
    home: PathBuf,
}

impl Fx {
    fn new() -> Self {
        let tmp = TempHome::new();
        let home = fs::canonicalize(tmp.path()).unwrap();
        fs::create_dir(home.join("work")).unwrap();
        Self { tmp, home }
    }

    fn plain(&self) -> PathBuf {
        self.home.join("work")
    }

    /// A git work tree with one commit inside the HOME.
    fn repo(&self, name: &str) -> PathBuf {
        let repo = self.home.join(name);
        fs::create_dir(&repo).unwrap();
        common::git::git_ok(&repo, &["init", "-q"]);
        common::git::git_ok(
            &repo,
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "init",
            ],
        );
        repo
    }

    /// A linked worktree of `repo`.
    fn worktree(&self, repo: &Path, name: &str) -> PathBuf {
        let linked = self.home.join(name);
        common::git::git_ok(
            repo,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                linked.to_str().unwrap(),
            ],
        );
        linked
    }

    fn run(&self, cwd: &Path, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Output {
        let mut cmd = self.tmp.command(args);
        cmd.current_dir(cwd)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .env("GIT_CEILING_DIRECTORIES", &self.home)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
        for (name, value) in env {
            cmd.env(name, value);
        }
        output_within(&mut cmd, stdin.map(str::as_bytes))
    }

    /// A key command: its exit code, its envelope and both streams, which hold no key.
    fn cli(&self, cwd: &Path, args: &[&str], stdin: Option<&str>) -> (Option<i32>, Value, String) {
        let out = self.run(cwd, args, stdin, &[]);
        let text = both_streams(&out);
        assert_no_key(&text, &format!("{args:?}"));
        let envelope = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{args:?}: no envelope ({e}): {text}"));
        (out.status.code(), envelope, text)
    }

    /// The result of a key command that succeeds under the operation name `operation`.
    fn ok(&self, operation: &str, cwd: &Path, args: &[&str], stdin: Option<&str>) -> Value {
        let (code, envelope, text) = self.cli(cwd, args, stdin);
        assert_eq!(code, Some(0), "{args:?}: {text}");
        assert_eq!(envelope["ok"], true, "{args:?}: {envelope}");
        assert_eq!(envelope["operation"], operation, "{args:?}: {envelope}");
        envelope["result"].clone()
    }

    /// A key command that refuses and writes nothing: its exit code and both streams.
    fn refused(&self, cwd: &Path, args: &[&str], stdin: Option<&str>) -> (Option<i32>, String) {
        let before = self.tmp.snapshot();
        let (code, envelope, text) = self.cli(cwd, args, stdin);
        assert_ne!(code, Some(0), "{args:?}: {text}");
        assert_eq!(envelope["ok"], false, "{args:?}: {envelope}");
        assert_unchanged(&before, &self.tmp.snapshot(), &format!("{args:?}"));
        (code, text)
    }

    /// `glm --dry-run` in `cwd`: its exit code, its stdout JSON and both streams.
    fn dry(&self, cwd: &Path, env: &[(&str, &str)]) -> (Option<i32>, Value, String) {
        let out = self.run(
            cwd,
            &["glm", "--name", "key-names-test", "--dry-run"],
            None,
            env,
        );
        let text = both_streams(&out);
        assert_no_key(&text, "the launcher");
        (
            out.status.code(),
            serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
            text,
        )
    }

    /// The key source a launch from `cwd` names.
    fn source(&self, cwd: &Path, env: &[(&str, &str)]) -> String {
        let (code, answer, text) = self.dry(cwd, env);
        assert_eq!(code, Some(0), "{text}");
        answer["key_source"]
            .as_str()
            .unwrap_or_else(|| panic!("no key_source: {text}"))
            .to_string()
    }

    /// `key-helper glm` hands out exactly `key` in `cwd`.
    fn helper_gives(&self, cwd: &Path, env: &[(&str, &str)], key: &str) {
        let out = self.run(cwd, &["key-helper", "glm"], None, env);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{stderr}");
        assert_eq!(stderr, "", "nothing on stderr");
        assert!(
            out.stdout == key.as_bytes(),
            "key-helper did not hand out the expected fake key {key:.14}.."
        );
    }

    /// The launcher and `key-helper` both stop in `cwd` with one of `fixes` in their message,
    /// and neither writes anything. Returns the launcher's output.
    fn assert_stops(&self, cwd: &Path, fixes: &[&str], what: &str) -> String {
        let before = self.tmp.snapshot();
        let (code, answer, text) = self.dry(cwd, &[]);
        assert_eq!(code, Some(1), "{what}: the launcher did not stop: {text}");
        assert_eq!(answer, Value::Null, "{what}: {text}");
        assert!(text.contains("blocked:"), "{what}: {text}");
        assert!(text.contains("next:"), "{what}: {text}");
        assert!(
            fixes.iter().any(|fix| text.contains(fix)),
            "{what}: none of {fixes:?} in {text}"
        );

        let out = self.run(cwd, &["key-helper", "glm"], None, &[]);
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            matches!(out.status.code(), Some(c) if c != 0),
            "{what}: key-helper did not stop: {stderr}"
        );
        assert!(out.stdout.is_empty(), "{what}: stdout of a refusal");
        assert_eq!(stderr.trim().lines().count(), 1, "{what}: {stderr}");
        assert_no_key(&stderr, what);
        assert!(
            fixes.iter().any(|fix| stderr.contains(fix)),
            "{what}: none of {fixes:?} in {stderr}"
        );
        assert_unchanged(&before, &self.tmp.snapshot(), what);
        text
    }

    fn vault(&self) -> PathBuf {
        moai_cli::home_root::path(&self.home).join("vault")
    }

    fn folder(&self, repo: &Path) -> String {
        key_vault::project_scope_in(repo, Some(&self.home))
            .unwrap()
            .expect("a git work tree")
            .folder()
            .to_string()
    }

    fn named_entry(&self, name: &str) -> PathBuf {
        self.vault().join(format!("_name-{name}")).join("glm.key")
    }

    fn project_entry(&self, repo: &Path) -> PathBuf {
        self.vault().join(self.folder(repo)).join("glm.key")
    }

    fn record(&self, repo: &Path) -> PathBuf {
        self.vault().join(self.folder(repo)).join("glm.use")
    }

    /// `key-set glm` with `flags`, the value on stdin.
    fn store(&self, cwd: &Path, flags: &[&str], value: &str) {
        let mut args = vec!["key-set", "glm"];
        args.extend_from_slice(flags);
        self.ok("key.set", cwd, &args, Some(value));
    }

    /// Plants an entry in the vault folder `folder` with the library, in the stored format.
    fn plant(&self, folder: &str, provider: &str, value: &str) {
        key_vault::set(
            &self.home,
            &Scope::Project(folder.to_string()),
            provider,
            value,
        )
        .unwrap();
    }

    fn plant_named(&self, name: &str, value: &str) {
        self.plant(&format!("_name-{name}"), "glm", value);
    }

    /// Writes the binding record of `repo` by hand, with `text` as its content. The vault
    /// exists already.
    fn bind(&self, repo: &Path, text: &str) {
        let record = self.record(repo);
        let folder = record.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        set_mode(folder, 0o700);
        clear_path(&record);
        fs::write(&record, text).unwrap();
        set_mode(&record, 0o600);
    }
}

/// SPEC-20261201-glm-key-modes AC-1 (REQ-1, REQ-2, REQ-20)
#[test]
fn a_named_key_is_stored_sealed_and_a_bad_name_writes_nothing() {
    let fx = Fx::new();
    let repo = fx.repo("project");
    // A refusal of today, so the nothing-written rule is held against a command that exists.
    fx.refused(&fx.plain(), &["key-set", "glm", "--shared"], Some("  "));

    for (cwd, name, value) in [
        (fx.plain(), "work", WORK_KEY),
        (repo.clone(), "team", TEAM_KEY),
    ] {
        let set = fx.ok(
            "key.set",
            &cwd,
            &["key-set", "glm", "--name", name],
            Some(value),
        );
        let entry = fx.named_entry(name);
        assert_eq!(set["written"], true, "{set}");
        assert_eq!(set["encrypted"], true, "{set}");
        assert_eq!(set["value_shown"], false, "{set}");
        assert_eq!(set["path"], entry.to_str().unwrap(), "{set}");
        assert!(fs::read(&entry).unwrap().starts_with(b"MOAIKV1\n"));
        assert_eq!(mode(&entry), 0o600);
        assert_eq!(mode(entry.parent().unwrap()), 0o700);
        // Sealed to its own folder name: the library opens it there and nowhere else.
        let scope = Scope::Project(format!("_name-{name}"));
        assert!(
            key_vault::read_entry(&fx.home, &scope, "glm")
                .unwrap()
                .as_deref()
                == Some(value),
            "the entry of {name} does not open to its value"
        );
    }
    assert_eq!(
        TempHome::names_in(&fx.vault()),
        [".master.key", "_name-team", "_name-work"],
        "two named entries and the machine key, no project folder"
    );
    for entry in fx.tmp.snapshot() {
        for key in [WORK_KEY, TEAM_KEY] {
            assert!(!holds(&entry.bytes, key), "plain key in {}", entry.path);
        }
    }

    // The name rule at its edges: 1 and 32 characters pass.
    let longest = "a".repeat(32);
    for name in ["a", "a-1", longest.as_str()] {
        fx.store(&fx.plain(), &["--name", name], NEW_KEY);
        assert!(fx.named_entry(name).is_file(), "{name}");
    }

    let too_long = format!("zqbad{}", "q".repeat(28));
    assert_eq!(too_long.len(), 33);
    // Built at run time: a name with the shape of a secret that passes the character rule.
    let secret = format!("{}-zqbad-not-a-key", "sk");
    let bad: [&str; 11] = [
        "", "Zqbad", "9zqbad", "-zqbad", "zqbad_x", "zqbad.x", "zqbad x", "../zqbad", "a/zqbad",
        &too_long, &secret,
    ];
    let quoted_nowhere = |text: &str, name: &str| {
        assert!(
            !text.to_ascii_lowercase().contains("zqbad"),
            "the refusal of {name:?} quotes it: {text}"
        );
    };
    // On a HOME with no vault, nothing at all is made.
    let empty = Fx::new();
    for name in bad {
        let flag = format!("--name={name}");
        let (_, text) = empty.refused(&empty.plain(), &["key-set", "glm", &flag], Some(NEW_KEY));
        quoted_nowhere(&text, name);
        assert!(!empty.vault().exists(), "{name:?} made the vault");
    }
    // With an entry planted under each name a path can hold, only the name rule refuses.
    for name in bad.iter().filter(|n| !n.is_empty() && !n.contains('/')) {
        fx.plant_named(name, PLANTED_KEY);
    }
    for name in bad {
        let flag = format!("--name={name}");
        for (args, stdin) in [
            (vec!["key-set", "glm", &flag], Some(NEW_KEY)),
            (vec!["key-status", "glm", &flag], None),
            (vec!["key-remove", "glm", &flag], None),
            (vec!["key-remove", "glm", &flag, "--yes"], None),
            (vec!["key-use", "glm", "--", name], None),
        ] {
            let (_, text) = fx.refused(&repo, &args, stdin);
            quoted_nowhere(&text, name);
        }
    }

    // Only glm has names: another provider is refused even where an entry would answer.
    fx.plant("_name-work", "claude", PLANTED_KEY);
    for (args, stdin) in [
        (vec!["key-set", "claude", "--name", "other"], Some(NEW_KEY)),
        (vec!["key-set", "claude", "--name", "work"], Some(NEW_KEY)),
        (vec!["key-status", "claude", "--name", "work"], None),
        (vec!["key-remove", "claude", "--name", "work"], None),
        (
            vec!["key-remove", "claude", "--name", "work", "--yes"],
            None,
        ),
        (vec!["key-use", "claude", "work"], None),
        (vec!["key-use", "claude", "--clear"], None),
        (vec!["key-which", "claude"], None),
    ] {
        fx.refused(&repo, &args, stdin);
    }

    // `--name` and `--shared` name two places: a usage error.
    for (args, stdin) in [
        (
            vec!["key-set", "glm", "--name", "work", "--shared"],
            Some(NEW_KEY),
        ),
        (
            vec!["key-status", "glm", "--name", "work", "--shared"],
            None,
        ),
        (
            vec!["key-remove", "glm", "--name", "work", "--shared"],
            None,
        ),
        (
            vec!["key-remove", "glm", "--name", "work", "--shared", "--yes"],
            None,
        ),
    ] {
        let (code, text) = fx.refused(&repo, &args, stdin);
        assert_eq!(code, Some(2), "{args:?}: {text}");
    }
}

/// SPEC-20261201-glm-key-modes AC-2 (REQ-3, REQ-4, REQ-5)
#[test]
fn key_use_binds_and_clears_the_project() {
    let fx = Fx::new();
    let repo = fx.repo("project");
    let linked = fx.worktree(&repo, "linked");
    let folder = fx.folder(&repo);
    assert_eq!(fx.folder(&linked), folder, "the premise: one project");
    fx.store(&repo, &[], PROJECT_KEY);
    fx.store(&fx.plain(), &["--shared"], SHARED_KEY);
    fx.plant_named("work", WORK_KEY);
    fx.plant_named("team", TEAM_KEY);

    let record = fx.record(&repo);
    let used = fx.ok("key.use", &repo, &["key-use", "glm", "work"], None);
    assert_eq!(used["provider"], "glm", "{used}");
    assert_eq!(used["name"], "work", "{used}");
    assert_eq!(used["folder"], folder.as_str(), "{used}");
    assert_eq!(used["path"], record.to_str().unwrap(), "{used}");
    assert_eq!(used["written"], true, "{used}");
    assert_eq!(used["value_shown"], false, "{used}");
    let text = fs::read_to_string(&record).unwrap();
    assert_eq!(text.lines().collect::<Vec<_>>(), ["work"]);
    assert_eq!(mode(&record), 0o600);
    assert_eq!(mode(record.parent().unwrap()), 0o700);
    assert_eq!(mode(&fx.vault()), 0o700);
    assert_eq!(
        TempHome::names_in(record.parent().unwrap()),
        ["glm.key", "glm.use"],
        "the record and the project's entry, no temporary file"
    );

    fs::create_dir(linked.join("sub")).unwrap();
    for cwd in [linked.clone(), linked.join("sub")] {
        assert_eq!(fx.source(&cwd, &[]), WORK_SOURCE);
        fx.helper_gives(&cwd, &[], WORK_KEY);
    }
    // A binding made in the linked worktree is the binding of the project.
    let used = fx.ok("key.use", &linked, &["key-use", "glm", "team"], None);
    assert_eq!(used["path"], record.to_str().unwrap(), "{used}");
    assert_eq!(fx.source(&repo, &[]), TEAM_SOURCE);

    // An absent, broken or open entry is not bound, and the earlier binding stays.
    fx.refused(&repo, &["key-use", "glm", "nope"], None);
    fx.plant_named("broken", NEW_KEY);
    fs::write(fx.named_entry("broken"), "not a vault entry\n").unwrap();
    fx.refused(&repo, &["key-use", "glm", "broken"], None);
    set_mode(&fx.named_entry("work"), 0o644);
    fx.refused(&repo, &["key-use", "glm", "work"], None);
    set_mode(&fx.named_entry("work"), 0o600);
    // A project with nothing stored gets no folder from a refusal.
    let other = fx.repo("other");
    fx.refused(&other, &["key-use", "glm", "nope"], None);
    assert!(!fx.vault().join(fx.folder(&other)).exists());
    // Neither a name nor `--clear`.
    fx.refused(&repo, &["key-use", "glm"], None);
    // Outside a git work tree, and in a folder whose project cannot be resolved.
    fx.refused(&fx.plain(), &["key-use", "glm", "work"], None);
    let unresolved = fx.home.join("unresolved");
    fs::create_dir(&unresolved).unwrap();
    fs::write(unresolved.join(".git"), "this is no gitfile\n").unwrap();
    assert!(
        key_vault::project_scope_in(&unresolved, Some(&fx.home)).is_err(),
        "the premise: the project does not resolve"
    );
    fx.refused(&unresolved, &["key-use", "glm", "work"], None);

    // `--clear` removes the record of this project and no key entry.
    let relative = record
        .strip_prefix(&fx.home)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut kept = files(&fx.tmp.snapshot());
    kept.retain(|(path, _)| *path != relative);
    let cleared = fx.ok("key.use", &repo, &["key-use", "glm", "--clear"], None);
    assert_eq!(cleared["provider"], "glm", "{cleared}");
    assert_eq!(cleared["folder"], folder.as_str(), "{cleared}");
    assert_eq!(cleared["path"], record.to_str().unwrap(), "{cleared}");
    assert_eq!(cleared["removed"], true, "{cleared}");
    assert!(!record.exists());
    assert!(
        files(&fx.tmp.snapshot()) == kept,
        "--clear changed more than the record"
    );
    assert_eq!(fx.source(&linked, &[]), PROJECT_SOURCE);

    // With nothing recorded it says so and writes nothing.
    for cwd in [&repo, &other] {
        let before = fx.tmp.snapshot();
        let cleared = fx.ok("key.use", cwd, &["key-use", "glm", "--clear"], None);
        assert_eq!(cleared["removed"], false, "{cleared}");
        assert_unchanged(&before, &fx.tmp.snapshot(), "--clear with no record");
    }
    let empty = Fx::new();
    let repo = empty.repo("project");
    let before = empty.tmp.snapshot();
    let cleared = empty.ok("key.use", &repo, &["key-use", "glm", "--clear"], None);
    assert_eq!(cleared["removed"], false, "{cleared}");
    assert_unchanged(&before, &empty.tmp.snapshot(), "--clear with no vault");
}

/// SPEC-20261201-glm-key-modes AC-3 (REQ-6, REQ-7)
#[test]
fn the_launcher_and_the_helper_pick_in_one_order() {
    let fx = Fx::new();
    let repo = fx.repo("project");
    let other = fx.repo("other");
    let (code, _, text) = fx.dry(&repo, &[]);
    assert_eq!(code, Some(1), "nothing stored: {text}");
    assert!(text.contains("blocked: key_absent"), "{text}");

    fx.store(&fx.plain(), &["--shared"], SHARED_KEY);
    assert_eq!(fx.source(&repo, &[]), SHARED_SOURCE);
    fx.helper_gives(&repo, &[], SHARED_KEY);

    fx.store(&repo, &[], PROJECT_KEY);
    assert_eq!(fx.source(&repo, &[]), PROJECT_SOURCE);
    fx.helper_gives(&repo, &[], PROJECT_KEY);

    fx.plant_named("work", WORK_KEY);
    fx.bind(&repo, "work\n");
    assert_eq!(
        fx.source(&repo, &[]),
        WORK_SOURCE,
        "the binding comes before the project's entry"
    );
    fx.helper_gives(&repo, &[], WORK_KEY);
    // The binding is this project's alone.
    for cwd in [&other, &fx.plain()] {
        assert_eq!(fx.source(cwd, &[]), SHARED_SOURCE);
        fx.helper_gives(cwd, &[], SHARED_KEY);
    }
    // A project entry behind a binding is not read, broken or not.
    set_mode(&fx.project_entry(&repo), 0o644);
    assert_eq!(fx.source(&repo, &[]), WORK_SOURCE);
    fx.helper_gives(&repo, &[], WORK_KEY);
    set_mode(&fx.project_entry(&repo), 0o600);

    // A blank variable hides nothing; a usable one comes first. The helper hands out the
    // vault key either way.
    assert_eq!(fx.source(&repo, &[(TOKEN, "   ")]), WORK_SOURCE);
    assert_eq!(fx.source(&repo, &[(TOKEN, ENV_KEY)]), ENV_SOURCE);
    fx.helper_gives(&repo, &[(TOKEN, ENV_KEY)], WORK_KEY);

    fx.ok("key.use", &repo, &["key-use", "glm", "--clear"], None);
    assert_eq!(fx.source(&repo, &[]), PROJECT_SOURCE);
    fx.helper_gives(&repo, &[], PROJECT_KEY);
}

/// SPEC-20261201-glm-key-modes AC-4 (REQ-8, REQ-12)
#[test]
fn a_binding_that_points_nowhere_stops_the_launch() {
    let fx = Fx::new();
    let repo = fx.repo("project");
    fx.store(&fx.plain(), &["--shared"], SHARED_KEY);
    fx.store(&repo, &[], PROJECT_KEY);
    // A stop of today, so the stop rule is held against reads that exist.
    set_mode(&fx.project_entry(&repo), 0o644);
    fx.assert_stops(&repo, &["chmod 600 "], "an open project entry");
    set_mode(&fx.project_entry(&repo), 0o600);

    fx.plant_named("work", WORK_KEY);
    fx.plant_named("team", TEAM_KEY);
    fx.bind(&repo, "work\n");
    let entry = fx.named_entry("work");
    let sealed = fs::read(&entry).unwrap();
    let outside = fx.home.join("outside.key");
    fs::write(&outside, &sealed).unwrap();
    set_mode(&outside, 0o600);

    // The named entry is gone or unusable: the project's and the shared key are not used.
    const ENTRY_FIXES: [&str; 2] = ["moai key-set glm --name work", "moai key-use glm"];
    clear_path(&entry);
    fx.assert_stops(&repo, &ENTRY_FIXES, "an absent named entry");
    // The variable still comes before a binding that cannot be used.
    assert_eq!(fx.source(&repo, &[(TOKEN, ENV_KEY)]), ENV_SOURCE);

    fs::write(&entry, &sealed).unwrap();
    set_mode(&entry, 0o644);
    fx.assert_stops(
        &repo,
        &[ENTRY_FIXES[0], ENTRY_FIXES[1], "chmod 600 "],
        "an open named entry",
    );
    set_mode(&entry, 0o600);
    fs::write(&entry, "not a vault entry\n").unwrap();
    fx.assert_stops(&repo, &ENTRY_FIXES, "a plain-text named entry");
    fs::write(&entry, fs::read(fx.named_entry("team")).unwrap()).unwrap();
    fx.assert_stops(&repo, &ENTRY_FIXES, "an entry sealed for another name");
    clear_path(&entry);
    symlink(&outside, &entry).unwrap();
    fx.assert_stops(&repo, &ENTRY_FIXES, "a linked named entry");
    clear_path(&entry);
    fs::write(&entry, &sealed).unwrap();
    set_mode(&entry, 0o600);
    assert_eq!(fx.source(&repo, &[]), WORK_SOURCE, "restored");

    // The record cannot be read, or names nothing usable.
    const RECORD_FIX: &str = "moai key-use glm";
    let record = fx.record(&repo);
    set_mode(&record, 0o644);
    fx.assert_stops(&repo, &[RECORD_FIX, "chmod 600 "], "an open record");
    let elsewhere = fx.home.join("outside.use");
    fs::write(&elsewhere, "work\n").unwrap();
    set_mode(&elsewhere, 0o600);
    clear_path(&record);
    symlink(&elsewhere, &record).unwrap();
    fx.assert_stops(&repo, &[RECORD_FIX], "a linked record");
    clear_path(&record);
    fs::create_dir(&record).unwrap();
    set_mode(&record, 0o700);
    fx.assert_stops(&repo, &[RECORD_FIX], "a folder for a record");
    clear_path(&record);
    for (what, content) in [("an empty record", ""), ("two names", "work\nteam\n")] {
        fx.bind(&repo, content);
        fx.assert_stops(&repo, &[RECORD_FIX], what);
    }
    // Invalid names with an entry planted under each: only the name rule stops the read, and
    // the message does not quote the record.
    let secret = format!("{}-zqbad-not-a-key", "sk");
    for name in ["Zqbad_x", secret.as_str()] {
        fx.plant_named(name, PLANTED_KEY);
        fx.bind(&repo, &format!("{name}\n"));
        let text = fx.assert_stops(&repo, &[RECORD_FIX], "an invalid record");
        let helper = fx.run(&repo, &["key-helper", "glm"], None, &[]);
        for shown in [text, both_streams(&helper)] {
            assert!(
                !shown.to_ascii_lowercase().contains("zqbad"),
                "the record is quoted: {shown}"
            );
        }
    }
    fx.bind(&repo, "zeta\n");
    fx.assert_stops(
        &repo,
        &["moai key-set glm --name zeta", RECORD_FIX],
        "a name with no entry",
    );

    // `key-remove --name` tells which projects are bound and leaves their records.
    let other = fx.repo("other");
    let third = fx.repo("third");
    fx.bind(&repo, "work\n");
    fx.bind(&other, "work\n");
    fx.bind(&third, "team\n");
    let mut bound = vec![fx.folder(&repo), fx.folder(&other)];
    bound.sort();
    let bound_of = |result: &Value| {
        let mut folders: Vec<String> = result["bound_projects"]
            .as_array()
            .unwrap_or_else(|| panic!("no bound_projects: {result}"))
            .iter()
            .map(|f| f.as_str().unwrap().to_string())
            .collect();
        folders.sort();
        folders
    };
    let records = || [&repo, &other, &third].map(|p| fs::read_to_string(fx.record(p)).unwrap());
    let records_before = records();

    let before = fx.tmp.snapshot();
    let preview = fx.ok(
        "key.remove",
        &fx.plain(),
        &["key-remove", "glm", "--name", "work"],
        None,
    );
    assert_unchanged(&before, &fx.tmp.snapshot(), "the preview");
    for field in ["provider", "scope", "folder", "path", "exists", "next"] {
        assert!(!preview[field].is_null(), "{field}: {preview}");
    }
    assert_eq!(preview["path"], entry.to_str().unwrap(), "{preview}");
    assert_eq!(preview["exists"], true, "{preview}");
    assert_eq!(preview["removed"], false, "{preview}");
    assert_eq!(preview["name"], "work", "{preview}");
    assert_eq!(bound_of(&preview), bound, "{preview}");

    let removed = fx.ok(
        "key.remove",
        &fx.plain(),
        &["key-remove", "glm", "--name", "work", "--yes"],
        None,
    );
    for field in ["provider", "scope", "folder", "path"] {
        assert!(!removed[field].is_null(), "{field}: {removed}");
    }
    assert_eq!(removed["removed"], true, "{removed}");
    assert_eq!(removed["name"], "work", "{removed}");
    assert_eq!(bound_of(&removed), bound, "{removed}");
    assert!(!entry.exists());
    assert!(fx.named_entry("team").is_file());
    assert_eq!(records(), records_before, "the records stay");
    for cwd in [&repo, &other] {
        fx.assert_stops(cwd, &ENTRY_FIXES, "after the removal");
    }

    fx.plant_named("lonely", NEW_KEY);
    let preview = fx.ok(
        "key.remove",
        &fx.plain(),
        &["key-remove", "glm", "--name", "lonely"],
        None,
    );
    assert!(bound_of(&preview).is_empty(), "{preview}");
}

/// SPEC-20261201-glm-key-modes AC-6 (REQ-10, REQ-11, REQ-18)
#[test]
fn which_and_status_say_what_a_launch_uses_without_a_value() {
    let fx = Fx::new();
    let repo = fx.repo("project");
    // `key-which` exits 0 whatever it reports, writes nothing, and agrees with the launcher.
    let which = |fx: &Fx, cwd: &Path, env: &[(&str, &str)], source: Option<&str>| {
        let before = fx.tmp.snapshot();
        let out = fx.run(cwd, &["key-which", "glm"], None, env);
        let text = both_streams(&out);
        assert_no_key(&text, "key-which");
        assert_eq!(out.status.code(), Some(0), "{text}");
        let envelope: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("no envelope ({e}): {text}"));
        assert_eq!(envelope["ok"], true, "{envelope}");
        assert_eq!(envelope["operation"], "key.which", "{envelope}");
        let result = envelope["result"].clone();
        assert_eq!(result["provider"], "glm", "{result}");
        assert_eq!(result["value_shown"], false, "{result}");
        assert_eq!(result["source"].as_str(), source, "{result}");
        let name = source.and_then(|s| s.strip_prefix("vault:named:glm:"));
        assert_eq!(result["name"].as_str(), name, "{result}");
        assert_unchanged(&before, &fx.tmp.snapshot(), "key-which");
        match source {
            Some(source) => {
                assert!(result["blocked"].is_null(), "{result}");
                assert_eq!(fx.source(cwd, env), source);
            }
            None => {
                let (code, _, launcher) = fx.dry(cwd, env);
                assert_eq!(code, Some(1), "{launcher}");
                assert_same_reason(&result["blocked"], &launcher);
            }
        }
    };
    which(&fx, &repo, &[], None);

    let legacy = Fx::new();
    let old = legacy.home.join(key_vault::LEGACY_GLM_FILES[0]);
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(&old, format!("GLM_API_KEY={PLANTED_KEY}\n")).unwrap();
    which(&legacy, &legacy.plain(), &[], None);

    fx.store(&fx.plain(), &["--shared"], SHARED_KEY);
    which(&fx, &repo, &[], Some(SHARED_SOURCE));
    which(&fx, &fx.plain(), &[], Some(SHARED_SOURCE));
    fx.store(&repo, &[], PROJECT_KEY);
    which(&fx, &repo, &[], Some(PROJECT_SOURCE));
    fx.plant_named("work", WORK_KEY);
    fx.bind(&repo, "work\n");
    which(&fx, &repo, &[], Some(WORK_SOURCE));
    which(&fx, &repo, &[(TOKEN, ENV_KEY)], Some(ENV_SOURCE));
    fx.bind(&repo, "zeta\n");
    which(&fx, &repo, &[], None);
    fx.bind(&repo, "work\n");
    set_mode(&fx.record(&repo), 0o644);
    which(&fx, &repo, &[], None);
    set_mode(&fx.record(&repo), 0o600);

    // `key-status --name` reads only.
    let status = |name: &str, entry: &str| {
        let before = fx.tmp.snapshot();
        let result = fx.ok(
            "key.status",
            &fx.plain(),
            &["key-status", "glm", "--name", name],
            None,
        );
        assert_unchanged(&before, &fx.tmp.snapshot(), "key-status --name");
        for field in ["provider", "scope", "folder", "path"] {
            assert!(!result[field].is_null(), "{field}: {result}");
        }
        assert_eq!(result["provider"], "glm", "{result}");
        assert_eq!(result["name"], name, "{result}");
        assert_eq!(result["entry"], entry, "{result}");
        assert_eq!(
            result["path"],
            fx.named_entry(name).to_str().unwrap(),
            "{result}"
        );
        assert_eq!(result["value_shown"], false, "{result}");
        assert_eq!(result["blocked"].is_null(), entry != "unsafe", "{result}");
    };
    status("zeta", "absent");
    status("work", "present");
    set_mode(&fx.named_entry("work"), 0o644);
    status("work", "unsafe");
    which(&fx, &repo, &[], None);
    set_mode(&fx.named_entry("work"), 0o600);
    fs::write(fx.named_entry("work"), "not a vault entry\n").unwrap();
    status("work", "unsafe");
    which(&fx, &repo, &[], None);
}

/// Where AC-7 breaks the vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    StateFolder,
    Vault,
    NamedFolder,
    RecordFolder,
    Record,
}

/// SPEC-20261201-glm-key-modes AC-7 (REQ-13)
#[test]
fn a_linked_or_open_vault_stops_the_named_reads() {
    use Place::*;
    for place in [StateFolder, Vault, NamedFolder, RecordFolder, Record] {
        // The state folder is refused when others can write to it, each bit on its own; every
        // other place when it is not private.
        let open_modes: &[u32] = match place {
            StateFolder => &[0o720, 0o702],
            Vault | NamedFolder | RecordFolder => &[0o750],
            Record => &[0o640],
        };
        // `None` puts a link in the place, `Some` gives it that mode.
        for open in std::iter::once(None).chain(open_modes.iter().copied().map(Some)) {
            let linked = open.is_none();
            let what = match open {
                None => format!("{place:?}, a link"),
                Some(open_mode) => format!("{place:?}, mode {open_mode:o}"),
            };
            let fx = Fx::new();
            let repo = fx.repo("project");
            fx.plant_named("work", WORK_KEY);
            fx.bind(&repo, "work\n");
            assert_eq!(fx.source(&repo, &[]), WORK_SOURCE, "{what}: healthy");

            let broken = match place {
                StateFolder => moai_cli::home_root::path(&fx.home),
                Vault => fx.vault(),
                NamedFolder => fx.vault().join("_name-work"),
                RecordFolder => fx.record(&repo).parent().unwrap().to_path_buf(),
                Record => fx.record(&repo),
            };
            // The link's target is whole and private: only the refusal of the link stops a
            // read that follows it.
            let aside = fx.home.join("aside");
            if let Some(open_mode) = open {
                set_mode(&broken, open_mode);
            } else {
                fs::rename(&broken, &aside).unwrap();
                symlink(&aside, &broken).unwrap();
            }

            fx.assert_stops(&repo, &["blocked"], &what);
            let before = fx.tmp.snapshot();
            let which = fx.ok("key.which", &repo, &["key-which", "glm"], None);
            assert!(which["source"].is_null(), "{what}: {which}");
            assert!(!which["blocked"].is_null(), "{what}: {which}");
            assert_unchanged(&before, &fx.tmp.snapshot(), &what);
            fx.refused(&repo, &["key-use", "glm", "work"], None);

            if matches!(place, StateFolder | Vault | NamedFolder) {
                fx.refused(&repo, &["key-set", "glm", "--name", "work"], Some(NEW_KEY));
                // A status may answer `unsafe` instead of failing; it reads no entry.
                let before = fx.tmp.snapshot();
                let (_, envelope, _) =
                    fx.cli(&repo, &["key-status", "glm", "--name", "work"], None);
                assert!(
                    envelope["ok"] == false || envelope["result"]["entry"] == "unsafe",
                    "{what}: {envelope}"
                );
                assert_unchanged(&before, &fx.tmp.snapshot(), &what);
                fx.refused(&repo, &["key-remove", "glm", "--name", "work"], None);
                fx.refused(
                    &repo,
                    &["key-remove", "glm", "--name", "work", "--yes"],
                    None,
                );
            }
            if matches!(place, StateFolder | Vault) {
                fx.refused(&repo, &["key-set", "glm", "--name", "fresh"], Some(NEW_KEY));
            }
            if matches!(place, StateFolder | Vault | RecordFolder) {
                fx.refused(&repo, &["key-use", "glm", "--clear"], None);
            }
            if let Some(open_mode) = open {
                assert_eq!(mode(&broken), open_mode, "{what}: the mode was changed");
            }
            if place == Record && linked {
                // Whatever `--clear` answers for a linked record, the target is left alone.
                let target = fs::read(&aside).unwrap();
                fx.cli(&repo, &["key-use", "glm", "--clear"], None);
                assert_eq!(fs::read(&aside).unwrap(), target, "{what}");
            }
        }
    }

    // A state folder that others can only read stops nothing.
    for open_mode in [0o755, 0o750] {
        let what = format!("{StateFolder:?}, mode {open_mode:o}");
        let fx = Fx::new();
        let repo = fx.repo("project");
        fx.plant_named("work", WORK_KEY);
        fx.bind(&repo, "work\n");
        let state = moai_cli::home_root::path(&fx.home);
        set_mode(&state, open_mode);

        let (code, answer, text) = fx.dry(&repo, &[]);
        assert_eq!(code, Some(0), "{what}: {text}");
        assert_eq!(answer["key_source"], WORK_SOURCE, "{what}: {text}");
        fx.helper_gives(&repo, &[], WORK_KEY);
        let which = fx.ok("key.which", &repo, &["key-which", "glm"], None);
        assert_eq!(which["source"], WORK_SOURCE, "{what}: {which}");
        assert!(which["blocked"].is_null(), "{what}: {which}");
        fx.ok("key.use", &repo, &["key-use", "glm", "work"], None);
        fx.store(&repo, &["--name", "fresh"], NEW_KEY);
        assert!(fx.named_entry("fresh").is_file(), "{what}");
        assert_eq!(mode(&state), open_mode, "{what}: the mode was changed");
    }
}

/// SPEC-20261201-key-which-writable-state AC-1 (REQ-1, REQ-2): a state folder that others can
/// write to stops the reads of a named key and of a binding record, and stops nothing else, so
/// with no binding the launcher, `key-helper` and `key-which` use the entry they used before.
#[test]
fn a_writable_state_folder_stops_only_the_named_reads() {
    for open_mode in [0o720, 0o702] {
        // No binding: the entry of the project or the shared entry is used, as before the
        // named keys; a named entry that exists is not read.
        for (stored, source, key) in [
            ("project", PROJECT_SOURCE, PROJECT_KEY),
            ("shared", SHARED_SOURCE, SHARED_KEY),
        ] {
            let what = format!("no binding, {stored} entry, mode {open_mode:o}");
            let fx = Fx::new();
            let repo = fx.repo("project");
            if stored == "project" {
                fx.plant(&fx.folder(&repo), "glm", key);
            } else {
                fx.plant("_shared", "glm", key);
            }
            fx.plant_named("work", WORK_KEY);
            let state = moai_cli::home_root::path(&fx.home);
            set_mode(&state, open_mode);

            let (code, answer, text) = fx.dry(&repo, &[]);
            assert_eq!(code, Some(0), "{what}: {text}");
            assert_eq!(answer["key_source"], source, "{what}: {text}");
            fx.helper_gives(&repo, &[], key);
            let which = fx.ok("key.which", &repo, &["key-which", "glm"], None);
            assert_eq!(which["source"], source, "{what}: {which}");
            assert!(which["blocked"].is_null(), "{what}: {which}");
            assert_no_key(&which.to_string(), &what);
            let (_, named, _) = fx.cli(&repo, &["key-status", "glm", "--name", "work"], None);
            assert!(
                named["ok"] == false || named["result"]["entry"] == "unsafe",
                "{what}: {named}"
            );
            fx.refused(&repo, &["key-use", "glm", "work"], None);
            assert_eq!(mode(&state), open_mode, "{what}: the mode was changed");
        }

        // A binding record: the launcher, `key-helper` and `key-which` stop and read no entry.
        let what = format!("a binding, mode {open_mode:o}");
        let fx = Fx::new();
        let repo = fx.repo("project");
        fx.plant(&fx.folder(&repo), "glm", PROJECT_KEY);
        fx.plant_named("work", WORK_KEY);
        fx.bind(&repo, "work\n");
        assert_eq!(fx.source(&repo, &[]), WORK_SOURCE, "{what}: healthy");
        let state = moai_cli::home_root::path(&fx.home);
        set_mode(&state, open_mode);
        fx.assert_stops(&repo, &["blocked"], &what);
        let which = fx.ok("key.which", &repo, &["key-which", "glm"], None);
        assert!(which["source"].is_null(), "{what}: {which}");
        assert!(!which["blocked"].is_null(), "{what}: {which}");
        assert_eq!(mode(&state), open_mode, "{what}: the mode was changed");
    }
}

/// SPEC-20261201-glm-key-modes AC-10 (REQ-19)
#[test]
fn the_new_key_help_explains_names_and_order() {
    let fx = Fx::new();
    for (command, takes_name_option) in [
        ("key-use", false),
        ("key-which", false),
        ("key-set", true),
        ("key-status", true),
        ("key-remove", true),
    ] {
        let out = fx.run(&fx.plain(), &[command, "--help"], None, &[]);
        let shown = both_streams(&out);
        assert_eq!(out.status.code(), Some(0), "{command} --help: {shown}");
        let text = shown.split_whitespace().collect::<Vec<_>>().join(" ");
        if takes_name_option {
            assert!(text.contains("--name"), "{command}: no --name: {text}");
        }
        // The pick order, in order: the variable, the bound name, the project's entry, the
        // shared one.
        let lower = text.to_ascii_lowercase();
        let mut from = 0;
        for word in ["anthropic_auth_token", "name", "project", "shared"] {
            let at = lower[from..].find(word).unwrap_or_else(|| {
                panic!("{command} --help does not say {word:?} in the pick order: {text}")
            });
            from += at + word.len();
        }
    }
}
