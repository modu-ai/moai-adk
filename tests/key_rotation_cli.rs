//! The GLM key rotation (SPEC-20261209-glm-key-rotation) through the real binary: a project
//! bound to a comma-separated list of named glm keys (`moai key-use glm a,b`), each `moai glm`
//! launch picking the bundle's next name under the turn lock, the pick recorded in `glm.turn`
//! and pinned to the host process as `MOAI_GLM_KEY_NAME`.
//!
//! Every case runs this build's `moai` with `HOME` at a temporary folder and the working
//! directory at a temporary git project; the real home and the real vault are never read. Keys
//! are synthetic values made at run time and stored by the binary's own `key-set`, so the
//! entries carry the real format. The host is a fake `claude` program placed first on `PATH`
//! that records seven variables of its environment in one line
//! `auth|zai|name|subagents|wf_max|watchdog|wd_max`: on unix a vault glm key reaches the host
//! through `Z_AI_API_KEY` and the lane gets no auth token (SPEC-20261122-glm-profile REQ-2).
//!
//! The `share_`, `live_` and `sweep_` cases pin SPEC-20261226-glm-key-random-share: the pick
//! that answers one of the fewest-live names at random, the per-session live records and the
//! machine-wide pick lock under the shared HOME state folder, and the sweep of lockless
//! leftovers. The `inject_`, `peek_`, `status_`, `override_` and `bind_` cases pin the same
//! SPEC's launcher wiring: the four limit variables of a glm launch and their shell presets,
//! the candidates display of a dry run, `key-which` and `key-status`, the `--key` override's
//! own live record, and the retired turn record.
//!
//! The value sweep (AC-8): after every scenario the temporary `HOME` is walked and no synthetic
//! value may appear in any file there (the vault stores values encrypted); the one allowed place
//! for a launched value is the fake host's `Z_AI_API_KEY` record, and `MOAI_GLM_KEY_NAME`
//! carries the picked name, never a value.
#![cfg(unix)]

mod common;
use common::pty::{env_with, piped, Seen};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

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

/// The four limit variables of a glm launch (REQ-12), by name.
const VAR_SUBAGENTS: &str = "CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS";
const VAR_WORKFLOW_MAX: &str = "CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS";
const VAR_WATCHDOG: &str = "CLAUDE_CODE_RETRY_WATCHDOG";
const VAR_WATCHDOG_MAX_MS: &str = "CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS";

/// `bin` run from an explicit project directory: one launch of this build's `moai` whose
/// working directory is `dir` and whose `HOME` is the temporary home. The four limit
/// variables are removed, so a preset is only ever one a case sets on purpose.
fn bin_in(dir: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(crate::common::MOAI_BIN);
    cmd.current_dir(dir)
        .env("HOME", home)
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env_remove("Z_AI_API_KEY")
        .env_remove("MOAI_GLM_KEY_NAME")
        .env_remove(VAR_SUBAGENTS)
        .env_remove(VAR_WORKFLOW_MAX)
        .env_remove(VAR_WATCHDOG)
        .env_remove(VAR_WATCHDOG_MAX_MS);
    cmd
}

fn bin(home: &Path) -> Command {
    bin_in(project(), home)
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
    store_in(project(), home, name, value)
}

/// `store` from an explicit project directory, so a second project holds its own entries.
fn store_in(dir: &Path, home: &Path, name: &str, value: &str) {
    let mut child = bin_in(dir, home)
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
    op_in(project(), home, args)
}

/// `op` from an explicit project directory.
fn op_in(dir: &Path, home: &Path, args: &[&str]) -> (Option<i32>, Value, String) {
    let out = bin_in(dir, home).args(args).output().unwrap();
    let text = both(&out);
    assert_no_value(&text, &format!("{args:?}"));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code(), v, text)
}

/// Binds the project to the name list `list` (`moai key-use glm a,b`) and asserts the answer
/// wrote exactly those names.
fn bind(home: &Path, list: &str) {
    bind_in(project(), home, list)
}

/// `bind` from an explicit project directory, so a second project binds its own list.
fn bind_in(dir: &Path, home: &Path, list: &str) {
    let (code, v, text) = op_in(dir, home, &["key-use", "glm", list]);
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

/// What the fake host saw, from the one line
/// `auth|zai|name|subagents|wf_max|watchdog|wd_max` it recorded (the four tail fields are
/// SPEC-20261226-glm-key-random-share REQ-12's variables, read by the inject_ cases).
struct HostEnv {
    auth: String,
    zai: String,
    name: String,
    subagents: String,
    workflow_max_agents: String,
    watchdog: String,
    watchdog_max_wait_ms: String,
}

fn host_env(record: &str) -> HostEnv {
    let parts: Vec<&str> = record.split('|').collect();
    assert_eq!(
        parts.len(),
        7,
        "the host record is auth|zai|name|subagents|wf_max|watchdog|wd_max: {record:?}"
    );
    HostEnv {
        auth: parts[0].into(),
        zai: parts[1].into(),
        name: parts[2].into(),
        subagents: parts[3].into(),
        workflow_max_agents: parts[4].into(),
        watchdog: parts[5].into(),
        watchdog_max_wait_ms: parts[6].into(),
    }
}

/// A fake `claude` program first on `PATH`, in a temp folder of its own, appending the seven
/// variables of its environment as one line to a log there. Returns the folder (the log is
/// read before it drops) and the command of one real `moai <host>` launch.
fn host_launch(host: &str, home: &Path, args: &[&str]) -> (tempfile::TempDir, Command) {
    host_launch_in(project(), host, home, args)
}

/// `host_launch` from an explicit project directory.
fn host_launch_in(
    dir: &Path,
    host: &str,
    home: &Path,
    args: &[&str],
) -> (tempfile::TempDir, Command) {
    let dir_log = tempfile::tempdir().unwrap();
    let log = dir_log.path().join("env.log");
    let fake = dir_log.path().join("claude");
    fs::write(
        &fake,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$ANTHROPIC_AUTH_TOKEN|$Z_AI_API_KEY|$MOAI_GLM_KEY_NAME|$CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS|$CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS|$CLAUDE_CODE_RETRY_WATCHDOG|$CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS\" >> '{}'\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cmd = bin_in(dir, home);
    cmd.env("PATH", common::git::path_env_with(&[dir_log.path()]));
    cmd.arg(host).args(args);
    (dir_log, cmd)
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

/// A second fresh git project per test process, beside `project()` under the same rules, so a
/// launch of another project under the same temporary HOME is possible (REQ-4).
fn project2() -> &'static Path {
    static PROJECT: OnceLock<tempfile::TempDir> = OnceLock::new();
    PROJECT
        .get_or_init(|| {
            let p = tempfile::Builder::new()
                .prefix("key-rotation-project2-")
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

/// The machine-wide folder of per-session live records under the shared HOME state folder
/// (SPEC-20261226-glm-key-random-share D-1): `<HOME state>/glm-key-live`.
fn live_dir(home: &Path) -> PathBuf {
    moai_cli::home_root::path(home).join("glm-key-live")
}

/// One live record of `key`: `<HOME state>/glm-key-live/<key>/<name>.live`.
fn live_record(home: &Path, key: &str, name: &str) -> PathBuf {
    live_dir(home).join(key).join(format!("{name}.live"))
}

/// The machine-wide pick lock over one pick critical section (REQ-7):
/// `<HOME state>/glm-key-pick.lock`.
// @cc:later the launcher creates and holds the pick lock at exactly this path; the refusal test
// plants the file here and reads no other path.
fn pick_lock(home: &Path) -> PathBuf {
    moai_cli::home_root::path(home).join("glm-key-pick.lock")
}

/// Plants a live record of `key` and holds its exclusive lock in the TEST process until the
/// returned file drops: a planted session a probe counts and a sweep must leave alone. The
/// body holds record fields and never a value (REQ-3, REQ-19).
fn hold_record_lock(home: &Path, key: &str, name: &str) -> fs::File {
    let path = live_record(home, key, name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    hold_exclusive(&file, &path);
    file
}

/// Takes the exclusive lock of `file` — `try_lock`, the stable exclusive try-lock, in a
/// bounded poll — so the TEST process holds it against any probe or launcher.
fn hold_exclusive(file: &fs::File, path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match file.try_lock() {
            Ok(()) => return,
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => panic!(
                "{}: the test cannot take the exclusive lock: {e}",
                path.display()
            ),
        }
    }
}

/// How long a barrier host waits for its condition before it gives up. The deadline sits below
/// the test-side wait, so an expired wait finds every launch already ended and nothing hangs.
const BARRIER_HOST_SECS: u64 = 15;

/// What a barrier host waits for: `need` or more `*.live` records under `watch`, then — after
/// touching `barrier` — every file in `release`, in any order.
struct BarrierWait<'a> {
    watch: &'a Path,
    need: u32,
    barrier: &'a Path,
    release: &'a [&'a Path],
}

/// A fake host that waits, with a bounded poll that exits 97 on expiry, until `wait`'s
/// condition holds, then records its environment once and exits 0. A hung run fails instead of
/// hanging; the settle sleep before the barrier is touched puts a record's create-to-lock
/// moment behind the barrier.
fn barrier_host_launch_in(
    dir: &Path,
    host: &str,
    home: &Path,
    args: &[&str],
    wait: &BarrierWait<'_>,
) -> (tempfile::TempDir, Command) {
    let dir_log = tempfile::tempdir().unwrap();
    let log = dir_log.path().join("env.log");
    let fake = dir_log.path().join("claude");
    let mut script = format!(
        "#!/bin/sh\nend=$(( $(date +%s) + {BARRIER_HOST_SECS} ))\nwhile [ \"$(date +%s)\" -lt \"$end\" ]; do\n  n=0\n  for f in '{watch}'/*/*.live; do [ -e \"$f\" ] && n=$((n+1)); done\n  if [ \"$n\" -ge {need} ] && [ ! -f '{barrier}' ]; then sleep 0.5; touch '{barrier}'; fi\n  if [ -f '{barrier}' ]; then\n    ok=yes\n",
        watch = wait.watch.display(),
        need = wait.need,
        barrier = wait.barrier.display(),
    );
    if !wait.release.is_empty() {
        let list = wait
            .release
            .iter()
            .map(|p| format!("'{}'", p.display()))
            .collect::<Vec<_>>()
            .join(" ");
        script.push_str(&format!(
            "    for r in {list}; do [ -f \"$r\" ] || ok=no; done\n"
        ));
    }
    script.push_str(&format!(
        "    if [ \"$ok\" = yes ]; then\n      printf '%s\\n' \"$ANTHROPIC_AUTH_TOKEN|$Z_AI_API_KEY|$MOAI_GLM_KEY_NAME|$CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS|$CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS|$CLAUDE_CODE_RETRY_WATCHDOG|$CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS\" >> '{}'\n      exit 0\n    fi\n  fi\n  sleep 0.05\ndone\nexit 97\n",
        log.display()
    ));
    fs::write(&fake, script).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cmd = bin_in(dir, home);
    cmd.env("PATH", common::git::path_env_with(&[dir_log.path()]));
    cmd.arg(host).args(args);
    (dir_log, cmd)
}

/// Whether `path` appears within `secs`, polled at 100 ms. The test-side bound sits above a
/// barrier host's own deadline, so an expired wait leaves no launch running behind it.
fn appears_within(path: &Path, secs: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if path.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// A candidates list as `(name, live count)` pairs, in the answer's order (REQ-16).
// @cc:later the shape is pinned here: a candidates list names the bundle's entries, each
// carrying `name` and its held live-record count as `live`; the displays embed it under
// `result.candidates` (key-status, key-which) and the dry run at its top level.
fn candidates_of(list: &Value) -> Vec<(String, u64)> {
    list.as_array()
        .unwrap_or_else(|| panic!("the answer lists candidates: {list}"))
        .iter()
        .map(|e| {
            (
                e["name"]
                    .as_str()
                    .unwrap_or_else(|| panic!("a candidate names its key: {e}"))
                    .to_string(),
                e["live"]
                    .as_u64()
                    .unwrap_or_else(|| panic!("a candidate carries its live count: {e}")),
            )
        })
        .collect()
}

/// The `candidates` answer of `key-status glm` and `key-which glm` (REQ-16).
fn candidates(v: &Value) -> Vec<(String, u64)> {
    candidates_of(&v["result"]["candidates"])
}

/// The live count one `name` reads in the status answer.
fn live_of(v: &Value, name: &str) -> u64 {
    candidates(v)
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("the answer lists {name}: {v}"))
        .1
}

/// One launch of the seeded pick through the fake host: the launcher reads the test-only seed
/// seam `MOAI_TEST_PICK_SEED` (REQ-2) and the host records the name it picked.
// @cc:later the launcher reads the pick's seed from exactly this variable name; until the seam
// exists every pick answers the bundle's first name.
fn seeded_pick(home: &Path, seed: u64) -> HostEnv {
    let (dir, mut cmd) = host_launch("glm", home, &[]);
    cmd.env("MOAI_TEST_PICK_SEED", seed.to_string());
    let out = cmd.output().unwrap();
    let text = both(&out);
    assert_no_value(&text, "the seeded launch");
    assert!(
        out.status.success(),
        "seed {seed}: the launch failed: {text}"
    );
    record_of(&dir)
}

/// Whether the launch answer's `env_keys` names `var`.
fn env_keys_have(v: &Value, var: &str) -> bool {
    v["env_keys"]
        .as_array()
        .is_some_and(|list| list.iter().any(|k| k.as_str() == Some(var)))
}

/// The launch answer's notes as one text, for a names-it-or-does-not assertion.
fn notes_text(v: &Value) -> String {
    match v["notes"].as_array() {
        Some(list) => list
            .iter()
            .filter_map(|n| n.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        None => String::new(),
    }
}

/// Every record path under the live folder, sorted; empty when the folder is absent. A
/// refusal's leak check compares what the live folder held before and after.
fn live_files(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(keys) = fs::read_dir(live_dir(home)) else {
        return out;
    };
    for key in keys.flatten() {
        if let Ok(records) = fs::read_dir(key.path()) {
            out.extend(records.flatten().map(|r| r.path()));
        }
    }
    out.sort();
    out
}

/// One real `moai <host>` launch with `preset` entries added to the launcher's environment:
/// `(exit code, stdout envelope, both streams, what the host saw)`. The inject_ cases read
/// the envelope's `env_keys` and `notes` and the host record's four variables.
fn launch_seen(
    host: &str,
    home: &Path,
    args: &[&str],
    preset: &[(&str, &str)],
) -> (Option<i32>, Value, String, Option<HostEnv>) {
    let (dir, mut cmd) = host_launch(host, home, args);
    for (var, value) in preset {
        cmd.env(var, value);
    }
    let out = cmd.output().unwrap();
    let text = both(&out);
    assert_no_value(&text, "the launch");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    let record = fs::read_to_string(dir.path().join("env.log"))
        .ok()
        .map(|r| {
            let mut lines = r.lines();
            let line = lines.next().unwrap_or_default().to_string();
            assert_eq!(lines.next(), None, "one launch, one record line: {r:?}");
            host_env(&line)
        });
    (out.status.code(), v, text, record)
}

/// SPEC-20261226-glm-key-random-share AC-1 (REQ-1, REQ-2): three sequential launches under
/// fixed seeds answer their seed's name — the same seed repeats its answer — and no launch
/// leaves any turn state behind (REQ-10).
#[test]
fn bundle_three_sequential_seeded_launches_repeat_their_seed() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    assert_turn(h.path(), None, "before the first launch");

    for seed in ["1", "2", "3"] {
        let first = launch_seen("glm", h.path(), &[], &[("MOAI_TEST_PICK_SEED", seed)]);
        assert_eq!(first.0, Some(0), "{}: {}", seed, first.2);
        let record = first.3.expect("the host ran");
        assert!(
            record.name == "a" || record.name == "b",
            "seed {seed}: the pick answers a bound name: {}",
            record.name
        );
        assert_eq!(record.zai, synthetic(&record.name), "{}", first.2);
        assert_eq!(record.auth, "", "a vault key gives the lane no auth token");
        // The same seed repeats its answer.
        let again = launch_seen("glm", h.path(), &[], &[("MOAI_TEST_PICK_SEED", seed)]);
        assert_eq!(again.0, Some(0), "{}: {}", seed, again.2);
        let again = again.3.expect("the host ran");
        assert_eq!(
            again.name, record.name,
            "seed {seed}: the seeded pick repeats its answer"
        );
        assert_turn(h.path(), None, "no launch writes a turn record");
    }
    sweep_home(h.path(), "bundle three sequential launches");
}

/// SPEC-20261226-glm-key-random-share AC-3 (REQ-7, REQ-8): two launches started together pick
/// under one pick lock one after the other — each host holds at its barrier until both live
/// records exist, so the second launch reads the first one's held record and the two picks
/// never land on one key — each host gets its own key value, no turn state is touched and no
/// lock is left behind.
#[test]
fn bundle_two_concurrent_launches_take_different_names_and_touch_no_turn() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    assert_turn(h.path(), None, "before the launches");

    let shared = tempfile::tempdir().unwrap();
    let barrier = shared.path().join("barrier");
    let watch = live_dir(h.path());
    let (d1, mut c1) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &[],
        &BarrierWait {
            watch: &watch,
            need: 2,
            barrier: &barrier,
            release: &[],
        },
    );
    let (d2, mut c2) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &[],
        &BarrierWait {
            watch: &watch,
            need: 2,
            barrier: &barrier,
            release: &[],
        },
    );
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
        "the pick lock makes the second launch read the first one's held record: the two \
         picks never land on one key"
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
    assert_turn(h.path(), None, "no launch writes a turn record");
    assert!(!turn_lock(h.path()).exists(), "no turn lock is left behind");
    assert!(
        !pick_lock(h.path()).exists(),
        "the pick lock is gone after both launches"
    );
    sweep_home(h.path(), "bundle two concurrent launches");
}

/// SPEC-20261226-glm-key-random-share REQ-10, REQ-11: a stale turn lock of the retired
/// rotation no longer stops a launch — the launch proceeds and leaves it (the stale pick
/// lock's recovery is the pick machinery's own, covered by the lib tests) — and `key-use glm
/// --clear` removes it.
#[test]
fn lock_a_stale_turn_lock_is_left_by_launches_and_cleared() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    fs::write(turn_lock(h.path()), b"").unwrap();
    backdate(&turn_lock(h.path()), 60);
    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran past the stale turn lock");
    assert!(
        record.name == "a" || record.name == "b",
        "the pick answers a bound name: {}",
        record.name
    );
    assert!(
        turn_lock(h.path()).exists(),
        "the launch leaves the turn lock alone (REQ-10)"
    );

    let (code, v, text) = op(h.path(), &["key-use", "glm", "--clear"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["ok"], true, "{text}");
    assert!(
        !turn_lock(h.path()).exists(),
        "the clear removes the stale turn lock (REQ-11)"
    );
    sweep_home(h.path(), "stale lock");
}

/// SPEC-20261226-glm-key-random-share REQ-10, REQ-11: a live turn lock of the retired
/// rotation no longer stops a launch with `key_turn_busy` — that refusal is the pick lock's
/// now (`share_the_pick_refuses…` pins it) — and `--clear` leaves a live turn lock alone.
#[test]
fn lock_a_live_turn_lock_is_ignored_by_launches_and_left_by_clear() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    plant_live_lock(h.path());
    let before = fs::read_to_string(binding_record(h.path())).unwrap();

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the launch proceeds past the retired turn lock");
    assert!(
        record.name == "a" || record.name == "b",
        "the pick answers a bound name: {}",
        record.name
    );
    assert!(
        turn_lock(h.path()).exists(),
        "the launch leaves the live turn lock alone (REQ-10)"
    );
    assert_eq!(
        fs::read_to_string(binding_record(h.path())).unwrap(),
        before
    );

    let (code, v, text) = op(h.path(), &["key-use", "glm", "--clear"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["ok"], true, "{text}");
    assert!(
        turn_lock(h.path()).exists(),
        "the clear leaves a live turn lock alone (REQ-11)"
    );
    sweep_home(h.path(), "live turn lock");
}

/// SPEC-20261226-glm-key-random-share AC-6 (REQ-18, REQ-10): `--key b` uses exactly b and no
/// launch touches the turn state; the next ordinary launch answers one of the bundle's names
/// and the turn state is still untouched.
#[test]
fn override_key_b_uses_b_and_leaves_the_turn_unchanged() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    fs::write(turn_record(h.path()), "b\n").unwrap();
    let turn_before = fs::read(turn_record(h.path())).unwrap();

    let (code, text, record) = run_host("glm", h.path(), &["--key", "b"]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.name, "b", "{text}");
    assert_eq!(record.zai, synthetic("b"), "{text}");
    assert_eq!(
        fs::read(turn_record(h.path())).unwrap(),
        turn_before,
        "the override leaves the turn record unchanged"
    );

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert!(
        record.name == "a" || record.name == "b",
        "the ordinary launch answers a bound name: {}",
        record.name
    );
    assert_eq!(
        fs::read(turn_record(h.path())).unwrap(),
        turn_before,
        "the ordinary launch leaves the turn record unchanged"
    );
    sweep_home(h.path(), "override");
}

/// SPEC-20261209-glm-key-rotation AC-3 (REQ-9): an absent `--key` name stops the launch before
/// the host with `key_absent`; the name may be quoted, no value ever is. The refusal leaves
/// nothing behind: no live record and no pick lock (SPEC-20261226-glm-key-random-share, the
/// leader directive that a failed path leaks no lock).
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
    assert!(
        live_files(h.path()).is_empty(),
        "the refusal leaves no live record behind"
    );
    assert!(
        !pick_lock(h.path()).exists(),
        "the refusal leaves no pick lock behind"
    );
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

/// SPEC-20261226-glm-key-random-share AC-4 (REQ-18, REQ-10): under a fixed seed the pick
/// answers that seed's name; the host's environment carries the picked key's NAME in
/// `MOAI_GLM_KEY_NAME` and never a value, the vault key itself travels only in
/// `Z_AI_API_KEY`, and the lane gets no auth token.
#[test]
fn pin_the_host_env_carries_the_name_and_never_a_value() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, _, text, record) =
        launch_seen("glm", h.path(), &[], &[("MOAI_TEST_PICK_SEED", "0")]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(
        record.name, "a",
        "seed 0 answers the first tied name: {text}"
    );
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

/// SPEC-20261226-glm-key-random-share AC-5 (REQ-16, REQ-17): `--dry-run` and `key-which` name
/// a resolution and record nothing — no live record, no pick lock, no turn state — and a real
/// seeded launch between them changes nothing they answer: with no live sessions the displays
/// name the first tied name every time (REQ-10: no launch reads or writes the turn state).
#[test]
fn peek_dry_run_and_key_which_never_advance_the_turn() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_dry_names_no_one(&v);
    assert_turn(h.path(), None, "the dry run wrote no turn record");
    assert!(!turn_lock(h.path()).exists(), "the dry run took no lock");

    let (code, v, text) = op(h.path(), &["key-which", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_which_names_no_one(&v);
    assert_turn(h.path(), None, "key-which wrote no turn record");

    let (code, _, text, record) =
        launch_seen("glm", h.path(), &[], &[("MOAI_TEST_PICK_SEED", "0")]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(
        record.name, "a",
        "seed 0 answers the first tied name: {text}"
    );
    assert_turn(h.path(), None, "the real launch wrote no turn record");

    let (code, v, text) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_dry_names_no_one(&v);
    assert_turn(h.path(), None, "the dry run after the launch");

    let (code, v, text) = op(h.path(), &["key-which", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_which_names_no_one(&v);
    assert_turn(h.path(), None, "key-which after the launch");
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

/// SPEC-20261226-glm-key-random-share AC-6 (REQ-10, REQ-11): a launch touches no turn state,
/// `--clear` removes the binding and a leftover turn record, and a bundle recorded again
/// answers as before.
#[test]
fn bind_clear_removes_the_binding_and_the_turn_record() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    // A leftover of the retired rotation, as an earlier version of moai could have left it.
    fs::write(turn_record(h.path()), "a\n").unwrap();
    let (code, text, _) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(
        fs::read(turn_record(h.path())).unwrap(),
        b"a\n",
        "the launch leaves the leftover turn record alone"
    );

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
    assert_which_names_no_one(&v);
    sweep_home(h.path(), "clear");
}

/// SPEC-20261226-glm-key-random-share AC-5 (REQ-16): `key-status glm` on a bound bundle names
/// the list and records nothing — no launch and no turn state touched (the candidates and the
/// scheme are `status_bundle_shows_candidates…`'s pins).
#[test]
fn status_a_bundle_names_the_list_without_recording() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["result"]["names"], json!(["a", "b"]), "{v}");
    assert!(
        v["result"].get("name").is_none(),
        "a bundle names no one key: {v}"
    );
    assert_turn(h.path(), None, "key-status touched no turn record");
    assert!(
        !turn_lock(h.path()).exists(),
        "key-status took no turn lock"
    );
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

/// SPEC-20261209-glm-key-rotation AC-8 (REQ-17), carried over (SPEC-20261226
/// AC-7): after a full scenario, the launched value appears exactly where the design put it —
/// the fake host's `Z_AI_API_KEY` — `MOAI_GLM_KEY_NAME` carries the picked name only, no
/// launcher or operation output holds a value, no file under the temporary `HOME` holds one,
/// and the never-launched b appears nowhere at all. The launch is seeded, so the picked name
/// is pinned.
#[test]
fn sweep_no_synthetic_value_appears_outside_the_pinned_variable() {
    let h = home();
    let a = synthetic("a");
    let b = synthetic("b");
    store(h.path(), "a", &a);
    store(h.path(), "b", &b);
    bind(h.path(), "a,b");

    let (code, _, text, record) =
        launch_seen("glm", h.path(), &[], &[("MOAI_TEST_PICK_SEED", "0")]);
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
        "seed 0 answers the first tied name; MOAI_GLM_KEY_NAME carries the name, never a value"
    );

    let mut text = text;
    // The launcher's dry-run answer is the composed JSON, not the operation envelope, so it is
    // read through `dry`: it holds no `ok`, and on a bundle it lists the candidates and names
    // no one key.
    let (code, v, t) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{t}");
    assert_dry_names_no_one(&v);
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

/// SPEC-20261226-glm-key-random-share AC-1 (REQ-1, REQ-2): one seed answers the same name on
/// every run, and 120 seeded launches cover every bound name with each name inside the bounds
/// the test states — [40, 80] of 120 for two names, a margin twice the 60 a uniform pick
/// expects. The ordered rotation this SPEC replaces passes the bounds by accident (120
/// sequential launches alternate a and b, 60/60), so the repeated seed is what tells the
/// seeded draw from the rotation: the rotation answers a and then b for the same seed.
#[test]
fn share_seeded_runs_pick_every_bound_name_within_stated_bounds() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let first = seeded_pick(h.path(), 1);
    let second = seeded_pick(h.path(), 1);
    assert_eq!(
        second.name, first.name,
        "seed 1: the seeded pick repeats its answer, the turn rotation answers \
         a then b ({} then {})",
        first.name, second.name
    );

    let mut a = 0usize;
    let mut b = 0usize;
    for seed in 1..=120u64 {
        let record = seeded_pick(h.path(), seed);
        match record.name.as_str() {
            "a" => a += 1,
            "b" => b += 1,
            other => panic!("seed {seed}: the pick answered {other:?}"),
        }
    }
    assert!((40..=80).contains(&a), "a was picked {a} times of 120");
    assert!((40..=80).contains(&b), "b was picked {b} times of 120");
    sweep_home(h.path(), "seeded share");
}

/// SPEC-20261226-glm-key-random-share AC-1 (REQ-1): one locked live record makes `a` the
/// busier key, and every seeded pick answers `b`, the fewest-count name, whatever the seed
/// says. Before live counting exists every pick answers `a`.
#[test]
fn share_fewest_live_count_wins_over_a_busier_key() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    let _held = hold_record_lock(h.path(), "a", "busier-session");

    for seed in 1..=10u64 {
        let record = seeded_pick(h.path(), seed);
        assert_eq!(
            record.name, "b",
            "seed {seed}: the only live key leaves b as the fewest"
        );
    }
    sweep_home(h.path(), "fewest wins");
}

/// SPEC-20261226-glm-key-random-share AC-3 (REQ-7, REQ-8): four launches start together and
/// each host holds at its barrier until all four live records exist, so the four picks
/// genuinely overlap and none sweeps a live session's record away; the four recorded names
/// then hold both keys, never one key four times.
#[test]
fn share_concurrent_launches_never_all_record_one_key() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let shared = tempfile::tempdir().unwrap();
    let barrier = shared.path().join("barrier");
    let watch = live_dir(h.path());
    let wait = BarrierWait {
        watch: &watch,
        need: 4,
        barrier: &barrier,
        release: &[],
    };

    let mut launches = Vec::new();
    for _ in 0..4 {
        let (dir, mut cmd) = barrier_host_launch_in(project(), "glm", h.path(), &[], &wait);
        let child = cmd.spawn().unwrap();
        launches.push((dir, child));
    }

    let mut names = Vec::new();
    for (i, (dir, child)) in launches.into_iter().enumerate() {
        let out = child.wait_with_output().unwrap();
        let text = both(&out);
        assert_no_value(&text, &format!("launch {i}"));
        names.push(record_of(&dir).name);
    }
    assert!(
        names.contains(&"a".to_string()) && names.contains(&"b".to_string()),
        "the four records hold both keys: {names:?}"
    );
    sweep_home(h.path(), "concurrent share");
}

/// SPEC-20261226-glm-key-random-share AC-3 (REQ-7): a pick lock another holder keeps stops the
/// launch before the host with the existing `key_turn_busy` refusal, and the refused launch
/// writes nothing — the binding stays as it was.
#[test]
fn share_the_pick_refuses_with_key_turn_busy_when_the_pick_lock_is_held() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let lock = pick_lock(h.path());
    fs::create_dir_all(lock.parent().unwrap()).unwrap();
    fs::write(&lock, b"").unwrap();
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o600)).unwrap();
    let held = OpenOptions::new().read(true).open(&lock).unwrap();
    hold_exclusive(&held, &lock);
    let before = fs::read_to_string(binding_record(h.path())).unwrap();

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("blocked: key_turn_busy"), "{text}");
    assert!(record.is_none(), "the host never ran: {text}");
    assert_eq!(
        fs::read_to_string(binding_record(h.path())).unwrap(),
        before,
        "the refused launch wrote nothing"
    );
    sweep_home(h.path(), "pick lock held");
}

/// SPEC-20261226-glm-key-random-share AC-2 (REQ-3, REQ-4, REQ-5): two `--key a` launches hold
/// two live records of one key at once and the status answer reads a: 2 while both run; after
/// one launcher ends and the OS releases its lock, the same answer reads a: 1.
#[test]
fn live_two_launches_of_one_key_count_two_then_one_after_a_drop() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let shared = tempfile::tempdir().unwrap();
    let barrier = shared.path().join("barrier");
    let release_1 = shared.path().join("release-1");
    let release_2 = shared.path().join("release-2");
    let watch = live_dir(h.path());
    let (d1, mut c1) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &["--key", "a"],
        &BarrierWait {
            watch: &watch,
            need: 2,
            barrier: &barrier,
            release: &[&release_1],
        },
    );
    let (d2, mut c2) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &["--key", "a"],
        &BarrierWait {
            watch: &watch,
            need: 2,
            barrier: &barrier,
            release: &[&release_2],
        },
    );
    let p1 = c1.spawn().unwrap();
    let p2 = c2.spawn().unwrap();

    assert!(
        appears_within(&barrier, 25),
        "the barrier never opened: two live records of key a never existed"
    );

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "a"), 2, "both launches hold their record: {v}");

    fs::write(&release_1, b"").unwrap();
    let o1 = p1.wait_with_output().unwrap();
    assert!(o1.status.success(), "the first launch ended: {}", both(&o1));

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "a"), 1, "the dropped lock counts one less: {v}");

    fs::write(&release_2, b"").unwrap();
    let o2 = p2.wait_with_output().unwrap();
    assert!(
        o2.status.success(),
        "the second launch ended: {}",
        both(&o2)
    );
    assert_eq!(record_of(&d1).name, "a", "the first launch holds a");
    assert_eq!(record_of(&d2).name, "a", "the second launch holds a");
    sweep_home(h.path(), "two launches of one key");
}

/// SPEC-20261226-glm-key-random-share AC-2 (REQ-4): a launch of a second project under the
/// same temporary HOME counts its session into the same key total — the answer read from that
/// second project shows both records, and after the first launcher ends it reads one less.
#[test]
fn live_another_project_counts_into_the_same_total() {
    let h = home();
    for dir in [project(), project2()] {
        store_in(dir, h.path(), "a", &synthetic("a"));
        store_in(dir, h.path(), "b", &synthetic("b"));
        bind_in(dir, h.path(), "a,b");
    }

    let shared = tempfile::tempdir().unwrap();
    let barrier_1 = shared.path().join("barrier-1");
    let barrier_2 = shared.path().join("barrier-2");
    let release_1 = shared.path().join("release-1");
    let release_2 = shared.path().join("release-2");
    let watch = live_dir(h.path());
    let (d1, mut c1) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &["--key", "a"],
        &BarrierWait {
            watch: &watch,
            need: 1,
            barrier: &barrier_1,
            release: &[&release_1],
        },
    );
    let p1 = c1.spawn().unwrap();
    assert!(
        appears_within(&barrier_1, 25),
        "the first project's launch created no live record"
    );

    let (d2, mut c2) = barrier_host_launch_in(
        project2(),
        "glm",
        h.path(),
        &["--key", "a"],
        &BarrierWait {
            watch: &watch,
            need: 2,
            barrier: &barrier_2,
            release: &[&release_2],
        },
    );
    let p2 = c2.spawn().unwrap();
    assert!(
        appears_within(&barrier_2, 25),
        "the second project's launch created no live record"
    );

    // The total read from the second project: both sessions of one machine, both projects.
    let (code, v, text) = op_in(project2(), h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "a"), 2, "both projects count together: {v}");

    fs::write(&release_1, b"").unwrap();
    let o1 = p1.wait_with_output().unwrap();
    assert!(o1.status.success(), "the first launch ended: {}", both(&o1));
    let (code, v, text) = op_in(project(), h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "a"), 1, "the drop counts one less: {v}");

    fs::write(&release_2, b"").unwrap();
    let o2 = p2.wait_with_output().unwrap();
    assert!(
        o2.status.success(),
        "the second launch ended: {}",
        both(&o2)
    );
    assert_eq!(record_of(&d1).name, "a", "the first project holds a");
    assert_eq!(record_of(&d2).name, "a", "the second project holds a");
    sweep_home(h.path(), "another project");
}

/// SPEC-20261226-glm-key-random-share AC-3 (REQ-9): a thing that is not a regular file where a
/// record would be is neither counted — a locked record of another key counts beside it — nor
/// removed by a launch, and the locked record stays.
#[test]
fn live_a_record_that_is_not_a_regular_file_is_skipped() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let dir_record = live_record(h.path(), "a", "not-a-file");
    fs::create_dir_all(&dir_record).unwrap();
    let _held = hold_record_lock(h.path(), "b", "held-session");

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "a"), 0, "the directory is not counted: {v}");
    assert_eq!(live_of(&v, "b"), 1, "the locked record counts: {v}");

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.name, "a", "the directory breaks no pick: {text}");
    assert!(dir_record.is_dir(), "the directory is not removed");
    assert!(
        live_record(h.path(), "b", "held-session").exists(),
        "the locked record is not removed"
    );
    sweep_home(h.path(), "not a regular file");
}

/// SPEC-20261226-glm-key-random-share AC-3 (REQ-9, D-2): the next launch's pick removes a
/// lockless leftover record and keeps a locked one, and the locked one still counts after the
/// launch.
#[test]
fn sweep_next_pick_removes_a_lockless_leftover_and_keeps_a_locked_record() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let leftover = live_record(h.path(), "a", "leftover-session");
    fs::create_dir_all(leftover.parent().unwrap()).unwrap();
    fs::write(
        &leftover,
        "key=a\nproject=key-rotation-test\npid=999\nstart=0\n",
    )
    .unwrap();
    fs::set_permissions(&leftover, fs::Permissions::from_mode(0o600)).unwrap();
    let _held = hold_record_lock(h.path(), "b", "held-session");

    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.name, "a", "{text}");

    assert!(
        !leftover.exists(),
        "the next pick removed the lockless leftover"
    );
    assert!(
        live_record(h.path(), "b", "held-session").exists(),
        "the locked record survives the sweep"
    );
    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "b"), 1, "the locked record still counts: {v}");
    sweep_home(h.path(), "sweep leftover");
}

/// SPEC-20261226-glm-key-random-share REQ-9: a record folder that is a link is not swept, so a
/// launch leaves what it points to.
#[test]
fn sweep_leaves_what_a_linked_record_folder_points_to() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let outside = tempfile::tempdir().unwrap();
    let loose = outside.path().join("loose.live");
    fs::write(&loose, "not a record\n").unwrap();
    fs::create_dir_all(live_dir(h.path())).unwrap();
    std::os::unix::fs::symlink(outside.path(), live_dir(h.path()).join("a")).unwrap();

    let (_, text, _) = run_host("glm", h.path(), &[]);
    assert!(
        loose.exists(),
        "the launch left what the link points to: {text}"
    );
}

/// SPEC-20261226-glm-key-random-share AC-4 (REQ-12): a plain roleless `moai glm` launch names
/// the four limit variables in `env_keys`, and the fake host receives them with 4, 4, 1 and
/// 1800000. Before session.rs calls the machinery nothing is injected.
#[test]
fn inject_glm_launch_lists_and_carries_the_four_limit_vars() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text, record) = launch_seen("glm", h.path(), &[], &[]);
    assert_eq!(code, Some(0), "{text}");
    for var in [
        VAR_SUBAGENTS,
        VAR_WORKFLOW_MAX,
        VAR_WATCHDOG,
        VAR_WATCHDOG_MAX_MS,
    ] {
        assert!(env_keys_have(&v, var), "env_keys names {var}: {text}");
    }
    let record = record.expect("the host ran");
    assert_eq!(record.subagents, "4", "{text}");
    assert_eq!(record.workflow_max_agents, "4", "{text}");
    assert_eq!(record.watchdog, "1", "{text}");
    assert_eq!(record.watchdog_max_wait_ms, "1800000", "{text}");
    sweep_home(h.path(), "inject glm");
}

/// SPEC-20261226-glm-key-random-share AC-4 (REQ-14): a value the launching shell presets is
/// kept — the host sees 7 and 0 where they are preset, the default 4 where it is not — and
/// the launcher's notes name the kept variables instead of claiming an override.
#[test]
fn inject_preset_shell_values_are_kept_and_noted() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text, record) = launch_seen(
        "glm",
        h.path(),
        &[],
        &[(VAR_SUBAGENTS, "7"), (VAR_WATCHDOG, "0")],
    );
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(record.subagents, "7", "{text}");
    assert_eq!(record.watchdog, "0", "{text}");
    assert_eq!(
        record.workflow_max_agents, "4",
        "the unpreset variables keep the default: {text}"
    );
    let notes = notes_text(&v);
    assert!(
        notes.contains(VAR_SUBAGENTS),
        "the notes name the kept variable: {text}"
    );
    assert!(
        notes.contains(VAR_WATCHDOG),
        "the notes name the kept variable: {text}"
    );
    sweep_home(h.path(), "inject preset");
}

/// SPEC-20261226-glm-key-random-share AC-4 (REQ-14, the user decision on the empty value): a
/// preset that is present but empty counts as unset — the host receives the default 4, and
/// no note claims a kept value for the variable.
#[test]
fn inject_empty_shell_value_takes_the_default() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text, record) = launch_seen("glm", h.path(), &[], &[(VAR_WORKFLOW_MAX, "")]);
    assert_eq!(code, Some(0), "{text}");
    let record = record.expect("the host ran");
    assert_eq!(
        record.workflow_max_agents, "4",
        "the empty preset takes the default: {text}"
    );
    assert!(
        !notes_text(&v).contains(VAR_WORKFLOW_MAX),
        "no note claims the empty value as kept: {text}"
    );
    sweep_home(h.path(), "inject empty preset");
}

/// SPEC-20261226-glm-key-random-share AC-4 (REQ-13): a claude launch receives none of the
/// four — not in `env_keys`, not in the host's environment. The case guards the refusal
/// direction once the glm injection exists; until then nothing injects anywhere and it holds
/// for want of the thing it refuses.
#[test]
fn inject_claude_launch_carries_none_of_the_four() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));

    let (code, v, text, record) = launch_seen("cc", h.path(), &[], &[]);
    assert_eq!(code, Some(0), "{text}");
    for var in [
        VAR_SUBAGENTS,
        VAR_WORKFLOW_MAX,
        VAR_WATCHDOG,
        VAR_WATCHDOG_MAX_MS,
    ] {
        assert!(
            !env_keys_have(&v, var),
            "a cc launch lists no {var}: {text}"
        );
    }
    let record = record.expect("the host ran");
    assert_eq!(record.subagents, "", "{text}");
    assert_eq!(record.workflow_max_agents, "", "{text}");
    assert_eq!(record.watchdog, "", "{text}");
    assert_eq!(record.watchdog_max_wait_ms, "", "{text}");
    sweep_home(h.path(), "inject cc");
}

/// A dry run of a bundle names no one key (REQ-16): no `key_source`, the candidates instead.
fn assert_dry_names_no_one(v: &Value) {
    assert!(v.get("key_source").is_none(), "no one key is named: {v}");
    assert!(
        !candidates_of(&v["candidates"]).is_empty(),
        "the candidates are listed: {v}"
    );
}

/// `key-which` of a bundle names no one key (REQ-16): `source` and `name` are null.
fn assert_which_names_no_one(v: &Value) {
    assert!(v["result"]["source"].is_null(), "no one source: {v}");
    assert!(v["result"]["name"].is_null(), "no one name: {v}");
    assert!(!candidates(v).is_empty(), "the candidates are listed: {v}");
}

/// SPEC-20261226-glm-key-random-share REQ-16: the displays of a bundle do not depend on one
/// representative key: with the first bound entry unreadable, a dry run and `key-which` still
/// answer the candidates.
#[test]
fn peek_a_broken_first_candidate_does_not_stop_the_displays() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    let (code, v, text) = op(h.path(), &["key-status", "glm", "--name", "a"]);
    assert_eq!(code, Some(0), "{text}");
    let entry = PathBuf::from(v["result"]["path"].as_str().expect("the entry path"));
    fs::write(&entry, "not an entry\n").unwrap();

    let (code, v, text) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_dry_names_no_one(&v);

    let (code, v, text) = op(h.path(), &["key-which", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(v["result"]["blocked"].is_null(), "{v}");
    assert_which_names_no_one(&v);
    sweep_home(h.path(), "broken first candidate");
}

/// REQ-16, REQ-18: with the variable set, `key-which` of a bundle names no bound key as the
/// pick the variable bypasses.
#[test]
fn peek_key_which_under_the_variable_names_no_bundle_key() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let out = bin_in(project(), h.path())
        .args(["key-which", "glm"])
        .env("ANTHROPIC_AUTH_TOKEN", synthetic("env"))
        .output()
        .unwrap();
    let text = both(&out);
    assert_no_value(&text, "key-which under the variable");
    assert!(
        !text.contains(&synthetic("env")),
        "the variable's value is never shown"
    );
    let v: Value = serde_json::from_slice(&out.stdout).expect("the answer is JSON");
    assert_eq!(v["result"]["source"], "env:ANTHROPIC_AUTH_TOKEN", "{v}");
    assert!(v["result"]["name"].is_null(), "{v}");
    assert!(v["result"]["without_variable"]["name"].is_null(), "{v}");
    assert!(v["result"]["without_variable"]["source"].is_null(), "{v}");
    assert!(!candidates(&v).is_empty(), "{v}");
    sweep_home(h.path(), "key-which under the variable");
}

/// SPEC-20261226-glm-key-random-share AC-5 (REQ-16, REQ-17): a dry run answers the candidates
/// with their live counts and the picking scheme, and creates no live folder, no pick lock
/// and no turn state.
#[test]
fn peek_dry_run_shows_candidates_counts_scheme_and_touches_nothing() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text) = dry(h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    let seen = candidates_of(&v["candidates"]);
    assert!(
        seen.iter().any(|(n, _)| n == "a") && seen.iter().any(|(n, _)| n == "b"),
        "the dry run lists the candidates: {v}"
    );
    assert!(
        seen.iter().all(|(_, live)| *live == 0),
        "no session is live: {v}"
    );
    assert!(
        v["scheme"].as_str().is_some_and(|s| !s.is_empty()),
        "the dry run names the scheme: {v}"
    );
    assert_dry_names_no_one(&v);
    assert!(
        !live_dir(h.path()).exists(),
        "the dry run created no live folder"
    );
    assert!(
        !pick_lock(h.path()).exists(),
        "the dry run created no pick lock"
    );
    assert_turn(h.path(), None, "the dry run touched no turn record");
    assert!(
        !turn_lock(h.path()).exists(),
        "the dry run took no turn lock"
    );
    sweep_home(h.path(), "dry run candidates");
}

/// SPEC-20261226-glm-key-random-share AC-5 (REQ-16, REQ-17): `key-which glm` on a bound
/// bundle shows the candidates with their live counts and records nothing — no live folder,
/// no pick lock, no turn state.
#[test]
fn peek_key_which_shows_candidates_without_recording() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text) = op(h.path(), &["key-which", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    let seen = candidates(&v);
    assert!(
        seen.iter().any(|(n, _)| n == "a") && seen.iter().any(|(n, _)| n == "b"),
        "key-which lists the candidates: {v}"
    );
    assert!(
        seen.iter().all(|(_, live)| *live == 0),
        "no session is live: {v}"
    );
    assert_which_names_no_one(&v);
    assert!(
        !live_dir(h.path()).exists(),
        "key-which created no live folder"
    );
    assert!(!pick_lock(h.path()).exists(), "key-which took no pick lock");
    assert_turn(h.path(), None, "key-which touched no turn record");
    assert!(!turn_lock(h.path()).exists(), "key-which took no turn lock");
    sweep_home(h.path(), "key-which candidates");
}

/// SPEC-20261226-glm-key-random-share AC-5 (REQ-16): `key-status glm` on a bundle answers
/// `candidates` with live counts and the scheme instead of one `next` name, and with two
/// `--key a` launches running the counts read a: 2.
#[test]
fn status_bundle_shows_candidates_with_live_counts_instead_of_next() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        v["result"].get("next").is_none(),
        "`next` is gone from the answer: {v}"
    );
    let seen = candidates(&v);
    assert!(
        seen.iter().any(|(n, _)| n == "a") && seen.iter().any(|(n, _)| n == "b"),
        "the answer lists the candidates: {v}"
    );
    assert!(
        v["result"]["scheme"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "the answer names the scheme: {v}"
    );

    let shared = tempfile::tempdir().unwrap();
    let barrier = shared.path().join("barrier");
    let release_1 = shared.path().join("release-1");
    let release_2 = shared.path().join("release-2");
    let watch = live_dir(h.path());
    let (_dir1, mut c1) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &["--key", "a"],
        &BarrierWait {
            watch: &watch,
            need: 2,
            barrier: &barrier,
            release: &[&release_1],
        },
    );
    let (_dir2, mut c2) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &["--key", "a"],
        &BarrierWait {
            watch: &watch,
            need: 2,
            barrier: &barrier,
            release: &[&release_2],
        },
    );
    let p1 = c1.spawn().unwrap();
    let p2 = c2.spawn().unwrap();

    assert!(
        appears_within(&barrier, 25),
        "the barrier never opened: two live records of key a never existed"
    );

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "a"), 2, "both launches hold their record: {v}");

    fs::write(&release_1, b"").unwrap();
    let o1 = p1.wait_with_output().unwrap();
    assert!(o1.status.success(), "the first launch ended: {}", both(&o1));
    fs::write(&release_2, b"").unwrap();
    let o2 = p2.wait_with_output().unwrap();
    assert!(
        o2.status.success(),
        "the second launch ended: {}",
        both(&o2)
    );
    sweep_home(h.path(), "status candidates");
}

/// SPEC-20261226-glm-key-random-share AC-6 (REQ-18): a `--key b` launch holds b's live
/// record like any launch while its host runs — the status answer reads b: 1 during the
/// barrier — and the host receives b.
#[test]
fn override_key_b_holds_b_s_live_record_like_any_launch() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");

    let shared = tempfile::tempdir().unwrap();
    let barrier = shared.path().join("barrier");
    let release = shared.path().join("release");
    let watch = live_dir(h.path());
    let (dir, mut cmd) = barrier_host_launch_in(
        project(),
        "glm",
        h.path(),
        &["--key", "b"],
        &BarrierWait {
            watch: &watch,
            need: 1,
            barrier: &barrier,
            release: &[&release],
        },
    );
    let p = cmd.spawn().unwrap();

    assert!(
        appears_within(&barrier, 25),
        "the barrier never opened: the launch created no live record of key b"
    );

    let (code, v, text) = op(h.path(), &["key-status", "glm"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(live_of(&v, "b"), 1, "the launch holds b's record: {v}");

    fs::write(&release, b"").unwrap();
    let o = p.wait_with_output().unwrap();
    assert!(o.status.success(), "the launch ended: {}", both(&o));
    assert_eq!(record_of(&dir).name, "b", "the host received b");
    sweep_home(h.path(), "override holds b");
}

/// SPEC-20261226-glm-key-random-share AC-6 (REQ-10, REQ-11): a launch neither reads nor
/// writes the turn record or its lock — a planted `glm.turn` and a stale turn lock are
/// byte-identical after a launch that proceeds on the live counts alone — and `key-use glm
/// --clear` still removes both.
#[test]
fn bind_no_launch_reads_or_writes_the_turn_record() {
    let h = home();
    store(h.path(), "a", &synthetic("a"));
    store(h.path(), "b", &synthetic("b"));
    bind(h.path(), "a,b");
    fs::write(turn_record(h.path()), "b\n").unwrap();
    fs::set_permissions(turn_record(h.path()), fs::Permissions::from_mode(0o600)).unwrap();
    plant_live_lock(h.path());
    backdate(&turn_lock(h.path()), 60);

    let turn_before = fs::read(turn_record(h.path())).unwrap();
    let lock_before = fs::read(turn_lock(h.path())).unwrap();
    let (code, text, record) = run_host("glm", h.path(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(record.is_some(), "the launch ran the host: {text}");
    assert_eq!(
        fs::read(turn_record(h.path())).unwrap(),
        turn_before,
        "the launch wrote no turn record"
    );
    assert_eq!(
        fs::read(turn_lock(h.path())).unwrap(),
        lock_before,
        "the launch left the planted lock"
    );
    assert!(
        turn_lock(h.path()).exists(),
        "the planted lock is not removed"
    );

    let (code, v, text) = op(h.path(), &["key-use", "glm", "--clear"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(v["result"]["removed"], true, "{v}");
    assert_eq!(v["result"]["turn_removed"], true, "{v}");
    assert!(
        !turn_record(h.path()).exists(),
        "the clear removes the turn record"
    );
    assert!(
        !turn_lock(h.path()).exists(),
        "the clear removes the stale turn lock"
    );
    sweep_home(h.path(), "no turn reads or writes");
}
