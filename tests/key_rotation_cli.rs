//! The GLM key rotation (SPEC-20261209-glm-key-rotation) through the real binary: a project
//! bound to a comma-separated list of named glm keys (`moai key-use glm a,b`), each `moai glm`
//! launch picking the bundle's next name under the turn lock, the pick recorded in `glm.turn`
//! and pinned to the host process as `MOAI_GLM_KEY_NAME`.
//!
//! Every case runs this build's `moai` with `HOME` at a temporary folder and the working
//! directory at a temporary git project; the real home and the real vault are never read. Keys
//! are synthetic values made at run time and stored by the binary's own `key-set`, so the
//! entries carry the real format. The host is a fake `claude` program placed first on `PATH`
//! that records three variables of its environment in one line `auth|zai|name`: on unix a vault
//! glm key reaches the host through `Z_AI_API_KEY` and the lane gets no auth token
//! (SPEC-20261122-glm-profile REQ-2).
//!
//! The value sweep (AC-8): after every scenario the temporary `HOME` is walked and no synthetic
//! value may appear in any file there (the vault stores values encrypted); the one allowed place
//! for a launched value is the fake host's `Z_AI_API_KEY` record, and `MOAI_GLM_KEY_NAME`
//! carries the picked name, never a value.
#![cfg(unix)]

mod common;
use common::pty::{env_with, piped, Seen};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

/// One fresh git project per test process — cargo-nextest runs every test as its own process,
/// and a shared fixed folder made their `git init` runs collide on `.git/config`'s lock. A
/// `static` is never dropped, so the folder stays; it is made under `CARGO_TARGET_TMPDIR` so
/// what stays is inside `target/` (cleared by `cargo clean`), never in the system temp folder.
fn project() -> &'static Path {
    static PROJECT: OnceLock<tempfile::TempDir> = OnceLock::new();
    PROJECT
        .get_or_init(|| {
            let p = tempfile::Builder::new()
                .prefix("key-rotation-project-")
                .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
                .unwrap();
            let init = common::git::command()
                .args(["init", "-q"])
                .current_dir(p.path())
                .status()
                .unwrap();
            assert!(init.success());
            p
        })
        .path()
}

fn bin(home: &Path) -> Command {
    let mut cmd = Command::new(crate::common::MOAI_BIN);
    cmd.current_dir(project())
        .env("HOME", home)
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env_remove("Z_AI_API_KEY")
        .env_remove("MOAI_GLM_KEY_NAME");
    cmd
}

fn home() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

/// A synthetic value that cannot be a real one, unique to this test process.
fn synthetic(tag: &str) -> String {
    format!("moai-test-key-{}-{tag}", std::process::id())
}

/// The two synthetic values of the bundle, named by their tags.
fn assert_no_value(text: &str, what: &str) {
    for tag in ["a", "b"] {
        let value = synthetic(tag);
        assert!(!text.contains(&value), "{what}: key text in the output");
    }
}

fn both(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn has_sub(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Stores `value` as the named glm key `name` with the binary's `key-set`, value on stdin.
fn store(home: &Path, name: &str, value: &str) {
    let mut child = bin(home)
        .args(["key-set", "glm", "--name", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, value.as_bytes());
    let out = child.wait_with_output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("key-set {name}: no envelope ({e})"));
    assert_eq!(
        v["ok"],
        true,
        "{name}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `(exit code, stdout envelope, both streams)` of one moai operation; neither stream may hold
/// a synthetic value.
fn op(home: &Path, args: &[&str]) -> (Option<i32>, Value, String) {
    let out = bin(home).args(args).output().unwrap();
    let text = both(&out);
    assert_no_value(&text, &format!("{args:?}"));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code(), v, text)
}

/// Binds the project to the name list `list` (`moai key-use glm a,b`) and asserts the answer
/// wrote exactly those names.
fn bind(home: &Path, list: &str) {
    let (code, v, text) = op(home, &["key-use", "glm", list]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["ok"], true, "{text}");
    assert_eq!(v["result"]["written"], true, "{v}");
    assert_eq!(
        v["result"]["names"],
        json!(list.split(',').collect::<Vec<&str>>()),
        "{v}"
    );
}

/// `(exit code, stdout JSON, both streams)` of `moai glm --dry-run` with `args`; no synthetic
/// value may appear.
fn dry(home: &Path, args: &[&str]) -> (Option<i32>, Value, String) {
    let out = bin(home)
        .arg("glm")
        .args(args)
        .arg("--dry-run")
        .output()
        .unwrap();
    let text = both(&out);
    assert_no_value(&text, "glm --dry-run");
    (
        out.status.code(),
        serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
        text,
    )
}

/// What the fake host saw, from the one line `auth|zai|name` it recorded.
struct HostEnv {
    auth: String,
    zai: String,
    name: String,
}

fn host_env(record: &str) -> HostEnv {
    let parts: Vec<&str> = record.split('|').collect();
    assert_eq!(
        parts.len(),
        3,
        "the host record is auth|zai|name: {record:?}"
    );
    HostEnv {
        auth: parts[0].into(),
        zai: parts[1].into(),
        name: parts[2].into(),
    }
}

/// A fake `claude` program first on `PATH`, in a temp folder of its own, appending the three
/// key variables of its environment as one line to a log there. Returns the folder (the log is
/// read before it drops) and the command of one real `moai <host>` launch.
fn host_launch(host: &str, home: &Path, args: &[&str]) -> (tempfile::TempDir, Command) {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("env.log");
    let fake = dir.path().join("claude");
    fs::write(
        &fake,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$ANTHROPIC_AUTH_TOKEN|$Z_AI_API_KEY|$MOAI_GLM_KEY_NAME\" >> '{}'\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cmd = bin(home);
    cmd.env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()));
    cmd.arg(host).args(args);
    (dir, cmd)
}

/// The fake host's record of the launch `dir` holds, one line.
fn record_of(dir: &tempfile::TempDir) -> HostEnv {
    let log = dir.path().join("env.log");
    let r = fs::read_to_string(&log).unwrap_or_else(|e| panic!("{}: {e}", log.display()));
    let mut lines = r.lines();
    let line = lines.next().unwrap_or_default().to_string();
    assert_eq!(lines.next(), None, "one launch, one record line: {r:?}");
    host_env(&line)
}

/// One real `moai <host>` launch with `args` under a fake host: `(exit code, both streams, what
/// the host saw)`. The record is `None` when the host never ran.
fn run_host(host: &str, home: &Path, args: &[&str]) -> (Option<i32>, String, Option<HostEnv>) {
    let (dir, mut cmd) = host_launch(host, home, args);
    let out = cmd.output().unwrap();
    let text = both(&out);
    assert_no_value(&text, "the launcher");
    let log = dir.path().join("env.log");
    let record = fs::read_to_string(&log).ok().map(|r| {
        let mut lines = r.lines();
        let line = lines.next().unwrap_or_default().to_string();
        assert_eq!(lines.next(), None, "one launch, one record line: {r:?}");
        host_env(&line)
    });
    (out.status.code(), text, record)
}

/// The environment of a `key-helper` run: `HOME` at the temporary home, the inherited `PATH`,
/// and `pin` as the launcher's `MOAI_GLM_KEY_NAME` when given.
fn helper_env(home: &Path, pin: Option<&str>) -> common::pty::Env {
    let path = std::env::var("PATH").unwrap_or_default();
    let mut base = vec![("HOME", home.to_str().unwrap()), ("PATH", path.as_str())];
    if let Some(pin) = pin {
        base.push(("MOAI_GLM_KEY_NAME", pin));
    }
    env_with(&base, &[])
}

/// `moai key-helper glm` in the project, on a pipe, the way Claude Code runs it.
fn helper(home: &Path, pin: Option<&str>) -> Seen {
    piped(
        crate::common::MOAI_BIN,
        project(),
        &helper_env(home, pin),
        &["key-helper", "glm"],
    )
}

/// The project's vault folder: `<HOME state>/vault/<folder>` of the temporary project.
fn vault_folder(home: &Path) -> PathBuf {
    let folder = moai_cli::key_vault::project_scope_in(project(), Some(home))
        .unwrap()
        .expect("the temporary project is a git work tree")
        .folder()
        .to_string();
    moai_cli::home_root::path(home).join("vault").join(folder)
}

fn binding_record(home: &Path) -> PathBuf {
    vault_folder(home).join("glm.use")
}

fn turn_record(home: &Path) -> PathBuf {
    vault_folder(home).join("glm.turn")
}

fn turn_lock(home: &Path) -> PathBuf {
    vault_folder(home).join(".glm.turn.lock")
}

/// The turn record's content: `None` when absent, the trailing line end stripped.
fn turn(home: &Path) -> Option<String> {
    match fs::read_to_string(turn_record(home)) {
        Ok(text) => Some(text.trim_end_matches('\n').to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => panic!("read the turn record: {e}"),
    }
}

fn assert_turn(home: &Path, expected: Option<&str>, what: &str) {
    assert_eq!(turn(home).as_deref(), expected, "{what}: the turn record");
}

/// Plants a live turn lock (a fresh file, the private mode the launcher creates it with).
fn plant_live_lock(home: &Path) {
    let lock = turn_lock(home);
    fs::write(&lock, b"").unwrap();
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o600)).unwrap();
}

/// Sets the mtime of `path` `seconds_ago` before now, for the stale lock of AC-2. Both times go
/// back: `utimes` takes `[atime, mtime]` and the launcher's stale check reads the mtime.
// @cc:careful the launcher's stale window (`TURN_LOCK_STALE_MS`) is 10 seconds; if it is raised
// past this 60 seconds the backdated lock is no longer stale and this helper's callers fail.
fn backdate(path: &Path, seconds_ago: i64) {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = CString::new(path.as_os_str().as_bytes()).unwrap();
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let stamp = libc::timeval {
        tv_sec: now - seconds_ago,
        tv_usec: 0,
    };
    let times = [stamp, stamp];
    let rc = unsafe { libc::utimes(c.as_ptr(), times.as_ptr()) };
    assert_eq!(rc, 0, "utimes({})", path.display());
    // Read back what the launcher's stale check reads: the mtime is now `seconds_ago` old.
    let modified = fs::symlink_metadata(path).unwrap().modified().unwrap();
    let age = std::time::SystemTime::now()
        .duration_since(modified)
        .unwrap();
    assert!(
        age.as_secs() as i64 >= seconds_ago,
        "the mtime of {} did not go back",
        path.display()
    );
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// AC-8: no synthetic value in any file under the temporary `HOME` — the vault stores values
/// encrypted and the launcher never writes one there.
fn sweep_home(home: &Path, what: &str) {
    let mut files = Vec::new();
    collect_files(home, &mut files);
    for file in files {
        let bytes = fs::read(&file).unwrap_or_else(|e| panic!("{what}: {}: {e}", file.display()));
        for tag in ["a", "b"] {
            let value = synthetic(tag);
            assert!(
                !has_sub(&bytes, value.as_bytes()),
                "{what}: {}.. in {}",
                &value[..14],
                file.display()
            );
        }
    }
}

/// SPEC-20261209-glm-key-rotation AC-1 (REQ-3, REQ-4): with `a,b` bound, three sequential
/// launches pick a, b, a; each launch records its pick in the host's environment and advances
/// the turn record once.
#[test]
fn bundle_three_sequential_launches_pick_a_then_b_then_a() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    assert_turn(h.path(), None, "before the first launch");

    for expected in ["a", "b", "a"] {
        let (code, text, record) = run_host("glm", h.path(), &[]);
        assert_eq!(code, Some(0), "{text}");
        let record = record.expect("the host ran");
        assert_eq!(record.name, expected, "{text}");
        assert_eq!(record.zai, synthetic(expected), "{text}");
        assert_eq!(record.auth, "", "a vault key gives the lane no auth token");
        assert_turn(h.path(), Some(expected), "after the launch");
    }
    sweep_home(h.path(), "bundle three sequential launches");
}

/// SPEC-20261209-glm-key-rotation AC-1 (REQ-5): two launches started together on an empty turn
/// take the turn lock one after the other — the first holder picks a, the second picks b — and
/// the final turn record holds b. The case is deterministic: the pick is computed and recorded
/// under the lock, so no timing is asserted.
#[test]
fn bundle_two_concurrent_launches_take_different_names_and_end_on_b() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    assert_turn(h.path(), None, "before the launches");

    let (d1, mut c1) = host_launch("glm", h.path(), &[]);
    let (d2, mut c2) = host_launch("glm", h.path(), &[]);
    let p1 = c1.spawn().unwrap();
    let p2 = c2.spawn().unwrap();
    let o1 = p1.wait_with_output().unwrap();
    let o2 = p2.wait_with_output().unwrap();
    for (out, what) in [(&o1, "first"), (&o2, "second")] {
        let text = both(out);
        assert_no_value(&text, what);
        assert!(out.status.success(), "{what} launch failed: {text}");
    }
    let r1 = record_of(&d1);
    let r2 = record_of(&d2);
    assert_ne!(
        r1.name, r2.name,
        "two concurrent launches never take the same name"
    );
    assert!(
        (r1.name == "a" && r2.name == "b") || (r1.name == "b" && r2.name == "a"),
        "the two picks are a and b: {} and {}",
        r1.name,
        r2.name
    );
    assert_eq!(
        r1.zai,
        synthetic(&r1.name),
        "each host got its own key value"
    );
    assert_eq!(
        r2.zai,
        synthetic(&r2.name),
        "each host got its own key value"
    );
    assert_turn(
        h.path(),
        Some("b"),
        "the second lock holder recorded the last pick",
    );
    assert!(
        !turn_lock(h.path()).exists(),
        "the lock is gone after both launches"
    );
    sweep_home(h.path(), "bundle two concurrent launches");
}

/// SPEC-20261209-glm-key-rotation AC-2 (REQ-7): a turn lock older than the stale window is
/// removed once and the launch proceeds; after it the lock is gone and the turn advanced once.
#[test]
fn lock_a_stale_lock_is_removed_once_and_the_launch_proceeds() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    // One launch first, so the planted lock is clearly a left-over: the turn holds a when it
    // appears.
    let (code, text, _) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_turn(h.path(), Some("a"), "the first launch");
    assert!(!turn_lock(h.path()).exists(), "no lock is left behind");

    fs::write(turn_lock(h.path()), b"").unwrap();
    backdate(&turn_lock(h.path()), 60);
    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran past the stale lock");
    assert_eq!(record.name, "b", "{text}");
    assert_turn(h.path(), Some("b"), "the launch after the stale lock");
    assert!(
        !turn_lock(h.path()).exists(),
        "the launch removed the stale lock and left none"
    );
    sweep_home(h.path(), "stale lock");
}

/// SPEC-20261209-glm-key-rotation AC-2 (REQ-6): a live lock held past the retry window stops
/// the launch before the host starts with the `key_turn_busy` refusal; the lock, the turn
/// record and the binding stay as they were.
#[test]
fn lock_a_live_lock_stops_the_launch_before_the_host_with_key_turn_busy() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    plant_live_lock(h.path());
    let before = fs::read_to_string(binding_record(h.path())).unwrap();

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("blocked: key_turn_busy"), "{text}");
    assert!(text.contains("next:"), "{text}");
    assert!(record.is_none(), "the host never ran: {text}");
    assert_turn(h.path(), None, "the refused launch wrote no turn record");
    assert!(
        turn_lock(h.path()).exists(),
        "the live lock is not the refused launch's to remove"
    );
    assert_eq!(
        fs::read_to_string(binding_record(h.path())).unwrap(),
        before
    );
    sweep_home(h.path(), "live lock");
}

/// SPEC-20261209-glm-key-rotation AC-3 (REQ-8): `--key b` uses exactly b, leaves the turn
/// record unchanged, and the next ordinary launch picks b — a's next.
#[test]
fn override_key_b_uses_b_and_leaves_the_turn_unchanged() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    let (code, text, _) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_turn(h.path(), Some("a"), "the ordinary launch");

    let (code, text, record) = run_host("glm", h.path(), &["--key", "b"]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.name, "b", "{text}");
    assert_eq!(record.zai, synthetic("b"), "{text}");
    assert_turn(
        h.path(),
        Some("a"),
        "the override leaves the turn record unchanged",
    );

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(
        record.name, "b",
        "the next ordinary launch picks b, a's next: {text}"
    );
    assert_turn(h.path(), Some("b"), "the ordinary launch advanced once");
    sweep_home(h.path(), "override");
}

/// SPEC-20261209-glm-key-rotation AC-3 (REQ-9): an absent `--key` name stops the launch before
/// the host with `key_absent`; the name may be quoted, no value ever is.
#[test]
fn override_an_absent_key_refuses_key_absent_before_the_host() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, text, record) = run_host("glm", h.path(), &["--key", "missing"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("blocked: key_absent"), "{text}");
    assert!(
        text.contains("missing"),
        "the refusal names the absent key: {text}"
    );
    assert!(record.is_none(), "the host never ran: {text}");
    assert_turn(h.path(), None, "the refusal wrote no turn record");
    assert!(!turn_lock(h.path()).exists(), "no lock is left behind");
    sweep_home(h.path(), "absent override");
}

/// SPEC-20261209-glm-key-rotation AC-3 (REQ-9): a `--key` argument that breaks the name rule
/// stops the launch with `key_name_invalid` before the host, repeating no argument.
#[test]
fn override_a_bad_name_refuses_key_name_invalid_before_the_host() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, text, record) = run_host("glm", h.path(), &["--key", "9bad"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("blocked: key_name_invalid"), "{text}");
    assert!(
        !text.contains("9bad"),
        "the refusal does not repeat the argument: {text}"
    );
    assert!(record.is_none(), "the host never ran: {text}");
    assert_turn(h.path(), None, "the refusal wrote nothing");
    sweep_home(h.path(), "bad name override");
}

/// SPEC-20261209-glm-key-rotation AC-4 (REQ-10): the host's environment carries the picked
/// key's NAME in `MOAI_GLM_KEY_NAME` and never a value; the vault key itself travels only in
/// `Z_AI_API_KEY`, and the lane gets no auth token.
#[test]
fn pin_the_host_env_carries_the_name_and_never_a_value() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.name, "a", "{text}");
    assert_eq!(
        record.auth, "",
        "a vault key gives the lane no auth token: {text}"
    );
    assert_eq!(
        record.zai,
        synthetic("a"),
        "the vault key reaches the host through Z_AI_API_KEY"
    );
    sweep_home(h.path(), "pin");
}

/// SPEC-20261209-glm-key-rotation AC-4 (REQ-11): with the pinned name set, `key-helper glm`
/// resolves exactly that entry; a pinned name with no stored key and an unset variable fall
/// through to the vault read the launcher makes.
#[test]
fn pin_the_helper_resolves_the_pinned_name_and_falls_through_without_it() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    // The pinned name outranks the turn record: the helper hands out b while the bundle's next
    // pick, read without advancing, is still a.
    let seen = helper(h.path(), Some("b"));
    assert_eq!(seen.code, Some(0), "{seen:?}");
    assert_eq!(
        seen.stdout,
        synthetic("b"),
        "the helper resolves the pinned name: {seen:?}"
    );
    assert_eq!(seen.stderr, "", "nothing on stderr: {seen:?}");

    let seen = helper(h.path(), Some("missing"));
    assert_eq!(seen.code, Some(0), "{seen:?}");
    assert_eq!(
        seen.stdout,
        synthetic("a"),
        "a pinned name with no stored key falls through to the vault read: {seen:?}"
    );

    let seen = helper(h.path(), None);
    assert_eq!(seen.code, Some(0), "{seen:?}");
    assert_eq!(
        seen.stdout,
        synthetic("a"),
        "no pinned name reads the vault as before: {seen:?}"
    );
    sweep_home(h.path(), "helper pin");
}

/// SPEC-20261209-glm-key-rotation AC-5 (REQ-13, REQ-12): `--dry-run` and `key-which` report the
/// next pick and advance nothing; the one real launch between them advances the turn exactly
/// once — from no pick to a, not past it.
#[test]
fn peek_dry_run_and_key_which_never_advance_the_turn() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["key_source"], "vault:named:glm:a", "{text}");
    assert_turn(h.path(), None, "the dry run wrote no turn record");
    assert!(!turn_lock(h.path()).exists(), "the dry run took no lock");

    let (code, v, text) = op(h.path(), &["key-which", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["result"]["source"], "vault:named:glm:a", "{v}");
    assert_eq!(v["result"]["name"], "a", "{v}");
    assert_turn(h.path(), None, "key-which wrote no turn record");

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.name, "a", "{text}");
    assert_turn(h.path(), Some("a"), "the real launch advanced exactly once");

    let (code, v, text) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["key_source"], "vault:named:glm:b", "{text}");
    assert_turn(h.path(), Some("a"), "the dry run after the launch");

    let (code, v, text) = op(h.path(), &["key-which", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["result"]["name"], "b", "{v}");
    assert_turn(h.path(), Some("a"), "key-which after the launch");
    sweep_home(h.path(), "peek");
}

/// SPEC-20261209-glm-key-rotation AC-5 (REQ-12): a single-name binding keeps no turn record and
/// no lock: a real launch answers the one name and writes no rotation state.
#[test]
fn peek_a_single_name_binding_writes_no_turn_record_or_lock() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    bind(h.path(), "a");

    let (code, v, text) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["key_source"], "vault:named:glm:a", "{text}");
    assert_turn(h.path(), None, "the single-name dry run");

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.name, "a", "{text}");
    assert_eq!(record.zai, synthetic("a"), "{text}");
    assert!(
        !turn_record(h.path()).exists(),
        "a single-name binding keeps no turn record"
    );
    assert!(
        !turn_lock(h.path()).exists(),
        "a single-name binding keeps no lock"
    );
    sweep_home(h.path(), "single name");
}

/// SPEC-20261209-glm-key-rotation AC-6 (REQ-1, REQ-2): an empty item in the list refuses and
/// writes nothing — not even the project's vault folder.
#[test]
fn bind_an_empty_item_refuses_and_writes_nothing() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));

    let (code, v, text) = op(h.path(), &["key-use", "glm", "a,,b"]);
    assert_ne!(code, Some(0), "{text}");
    assert_eq!(v["ok"], false, "{text}");
    assert!(!binding_record(h.path()).exists(), "nothing was written");
    assert!(
        !vault_folder(h.path()).exists(),
        "the vault folder was not created"
    );
    sweep_home(h.path(), "empty item");
}

/// SPEC-20261209-glm-key-rotation AC-6 (REQ-1): a duplicate name in the list refuses and writes
/// nothing.
#[test]
fn bind_a_duplicate_refuses_and_writes_nothing() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));

    let (code, v, text) = op(h.path(), &["key-use", "glm", "a,a"]);
    assert_ne!(code, Some(0), "{text}");
    assert_eq!(v["ok"], false, "{text}");
    assert!(!binding_record(h.path()).exists(), "nothing was written");
    sweep_home(h.path(), "duplicate");
}

/// SPEC-20261209-glm-key-rotation AC-6 (REQ-1, REQ-2): a name that breaks the name rule — here
/// one holding a space — refuses, alone and inside a list, and writes nothing.
#[test]
fn bind_a_name_with_a_space_refuses_and_writes_nothing() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));

    for list in ["a b", "a,b c"] {
        let (code, v, text) = op(h.path(), &["key-use", "glm", list]);
        assert_ne!(code, Some(0), "{text}");
        assert_eq!(v["ok"], false, "{text}");
        assert!(
            !binding_record(h.path()).exists(),
            "{list}: nothing was written"
        );
    }
    sweep_home(h.path(), "space name");
}

/// SPEC-20261209-glm-key-rotation AC-6 (REQ-1, D-6): the binding record's bound is 512 bytes —
/// fifteen 32-byte names (495 bytes with separators and the line end) bind, a sixteenth name
/// makes the record 528 bytes and refuses, and the refused bind leaves the passing record
/// unchanged.
// @cc:careful the bound is `BINDING_MAX` = 512 in `src/key_vault.rs`; if it moves, the
// fifteen/sixteen boundary of this test moves with it.
#[test]
fn bind_a_record_at_the_bound_passes_and_over_it_refuses() {
    let h = home();
    let name = |i: usize| format!("n{i:02}{}", "x".repeat(29)); // 32 bytes each
    for i in 0..15 {
        let n = name(i);
        store(h.path(), &n, &synthetic(&n));
    }
    let fifteen: Vec<String> = (0..15).map(&name).collect();
    bind(h.path(), &fifteen.join(","));

    let mut sixteen = fifteen.clone();
    sixteen.push(name(15));
    let list = sixteen.join(",");
    let (code, v, text) = op(h.path(), &["key-use", "glm", list.as_str()]);
    assert_ne!(code, Some(0), "{text}");
    assert_eq!(v["ok"], false, "{text}");
    assert!(text.contains("exceeds 512 bytes"), "{text}");
    assert_eq!(
        fs::read_to_string(binding_record(h.path())).unwrap(),
        format!("{}\n", fifteen.join(",")),
        "the refused bind wrote nothing: the record still holds the fifteen names"
    );
    sweep_home(h.path(), "binding bound");
}

/// SPEC-20261209-glm-key-rotation AC-6 (REQ-14): `--clear` removes the binding and the turn
/// record together; a bundle recorded again starts from its first name.
#[test]
fn bind_clear_removes_the_binding_and_the_turn_record() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    let (code, text, _) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_turn(h.path(), Some("a"), "the launch before the clear");

    let (code, v, text) = op(h.path(), &["key-use", "glm", "--clear"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["ok"], true, "{text}");
    assert_eq!(v["result"]["removed"], true, "{v}");
    assert_eq!(v["result"]["turn_removed"], true, "{v}");
    assert!(!binding_record(h.path()).exists(), "the binding is gone");
    assert!(
        !turn_record(h.path()).exists(),
        "the turn record is gone with the binding"
    );

    bind(h.path(), "a,b");
    let (code, v, text) = op(h.path(), &["key-which", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(
        v["result"]["name"], "a",
        "a bundle recorded again starts from its first name: {v}"
    );
    sweep_home(h.path(), "clear");
}

/// SPEC-20261209-glm-key-rotation AC-6 (REQ-15): `key-status glm` on a bound bundle names the
/// list and the next pick, read without advancing the turn record.
#[test]
fn status_a_bundle_shows_names_and_next_without_advancing() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    let (code, text, _) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_turn(h.path(), Some("a"), "the launch");

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["result"]["names"], json!(["a", "b"]), "{v}");
    assert_eq!(v["result"]["name"], "a", "{v}");
    assert_eq!(v["result"]["next"], "b", "{v}");
    assert_turn(h.path(), Some("a"), "key-status advanced nothing");
    sweep_home(h.path(), "status bundle");
}

/// SPEC-20261209-glm-key-rotation AC-6 (REQ-3): a single-name binding answers `key-status glm`
/// in the old shape — the one name and the pointer, no list.
#[test]
fn status_a_single_name_keeps_the_old_answer_shape() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    bind(h.path(), "a");

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["result"]["name"], "a", "{v}");
    assert_eq!(
        v["result"]["next"], "moai key-which glm says which key a launch from this folder takes",
        "{v}"
    );
    assert!(
        v["result"].get("names").is_none(),
        "the old shape has no list: {v}"
    );
    sweep_home(h.path(), "status single");
}

/// SPEC-20261209-glm-key-rotation AC-7 (REQ-16): a launch of the claude host with `--key`
/// refuses with the named-provider refusal, repeating no argument, and starts no host.
#[test]
fn claude_launch_with_key_refuses_the_named_provider_without_the_host() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));

    let (dir, mut cmd) = host_launch("cc", h.path(), &["--key", "x"]);
    let out = cmd.output().unwrap();
    let text = both(&out);
    assert_no_value(&text, "the cc launch");
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        "named keys are for the provider glm only",
        "the named-provider refusal repeats no argument: {text}"
    );
    assert!(
        !dir.path().join("env.log").exists(),
        "the host never started"
    );
    sweep_home(h.path(), "cc refusal");
}

/// SPEC-20261209-glm-key-rotation AC-8 (REQ-17): the value sweep. After a full scenario, the
/// launched value appears exactly where the design put it — the fake host's `Z_AI_API_KEY` —
/// `MOAI_GLM_KEY_NAME` carries the picked name only, no launcher or operation output holds a
/// value, no file under the temporary `HOME` holds one, and the never-launched b appears
/// nowhere at all.
#[test]
fn sweep_no_synthetic_value_appears_outside_the_pinned_variable() {
    let h = home();
    let a = synthetic("a");
    let b = synthetic("b");
    store(h.path(), "a", &a);
    store(h.path(), "b", &b);
    bind(h.path(), "a,b");

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    // The one allowed place: the fake host's Z_AI_API_KEY carries the launched value, and the
    // pinned variable carries the name only.
    assert_eq!(record.auth, "", "a vault key gives the lane no auth token");
    assert_eq!(
        record.zai, a,
        "Z_AI_API_KEY is the one allowed place for the value"
    );
    assert_eq!(
        record.name, "a",
        "MOAI_GLM_KEY_NAME carries the name, never a value"
    );

    let mut text = text;
    // The launcher's dry-run answer is the composed JSON, not the operation envelope, so it is
    // read through `dry`: it holds no `ok`, and its `key_source` names the pick it recorded
    // nothing about (the real launch above holds a, so the peek reads b).
    let (code, v, t) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{t}");
    assert_eq!(v["key_source"], "vault:named:glm:b", "{t}");
    text.push_str(&t);
    for args in [
        vec!["key-status", "glm"],
        vec!["key-which", "glm"],
        vec!["key-use", "glm", "--clear"],
        vec!["key-use", "glm", "a,b"],
    ] {
        let (code, v, t) = op(h.path(), &args);
        assert_eq!(code, Some(0), "{t}");
        assert_eq!(v["ok"], true, "{v}");
        text.push_str(&t);
    }
    assert!(!text.contains(&a), "a value outside the host record");
    assert!(!text.contains(&b), "a value outside the host record");
    sweep_home(h.path(), "the value sweep");
}
