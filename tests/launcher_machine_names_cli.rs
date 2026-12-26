//! SPEC-20261127-launcher-session-names: the launcher names a lane `agent-<name>` and the
//! coordination window `leader-<project name>`, and no other session on the machine holds the
//! same name. A name is claimed first in `<name>.live` of the `session-names` folder of the home state folder (an exclusive
//! lock the OS drops when the launcher or its host ends), then in the clone's own `.live` lock.
//! The first claim of a name also writes a permanent ownership record `<name>.owner` beside the
//! lock (the owning project and the recorded time), and a record naming another project gates
//! the name for this launcher, live lock or not (SPEC-20261210-launcher-name-ownership).
//! Real launches run a stub `claude` executable from a temporary PATH in temporary git projects
//! that share one temporary HOME; no real host starts and the real HOME is never touched.
#![cfg(unix)]
mod common;
use common::CleanEnv;
use moai_cli::session::{AGENT_NAMES, LAST_SUFFIX};
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant, SystemTime},
};

/// A host stub that leaves a mark, and waits for a release file when the test names one, so a
/// test can look at the locks while the host runs.
const STUB: &str = "#!/bin/sh
printf started > \"$MOAI_TEST_HOST_MARKER\"
if [ -n \"$MOAI_TEST_HOST_RELEASE\" ]; then
  n=0
  while [ ! -e \"$MOAI_TEST_HOST_RELEASE\" ] && [ \"$n\" -lt 1200 ]; do
    sleep 0.1
    n=$((n + 1))
  done
fi
exit 0
";

/// One temporary HOME and one host stub shared by every project of a test.
struct Env {
    home: tempfile::TempDir,
    bin: tempfile::TempDir,
}

fn git(dir: &Path, args: &[&str]) {
    let ok = common::git::command()
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn env() -> Env {
    let bin = tempfile::tempdir().unwrap();
    let path = bin.path().join("claude");
    fs::write(&path, STUB).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    Env {
        home: tempfile::tempdir().unwrap(),
        bin,
    }
}

/// An initialized git project (settings present, so no first-launch initialization runs).
fn project() -> tempfile::TempDir {
    let project = tempfile::tempdir().unwrap();
    git(project.path(), &["init", "-q"]);
    let settings = moai_cli::state_root::path(project.path(), "project.yaml");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(settings, "{}\n").unwrap();
    project
}

fn command(e: &Env, p: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(crate::common::MOAI_BIN);
    c.args(args)
        .current_dir(p)
        .env("PATH", common::git::path_env_with(&[e.bin.path()]))
        .env("HOME", e.home.path())
        .env("USERPROFILE", e.home.path())
        .env("MOAI_TEST_HOST_MARKER", p.join("host-started"))
        .env_remove("MOAI_TEST_HOST_RELEASE")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL");
    c
}

fn run(e: &Env, p: &Path, args: &[&str]) -> Output {
    command(e, p, args).output().unwrap()
}

/// The session name the launcher reported, after asserting it succeeded.
fn name(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["name"].as_str().unwrap_or("").to_string()
}

/// A refused launch: exit 1, nothing on stdout, a message on stderr (returned).
fn refused(out: &Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(!stderr.is_empty());
    stderr
}

fn started(p: &Path) -> bool {
    p.join("host-started").exists()
}

fn machine_dir(e: &Env) -> PathBuf {
    moai_cli::home_workdir::root(e.home.path()).join("session-names")
}

fn machine_live(e: &Env, name: &str) -> PathBuf {
    machine_dir(e).join(format!("{name}.live"))
}

fn clone_sessions(p: &Path) -> PathBuf {
    moai_cli::clone_root::path(&p.join(".git")).join("sessions")
}

fn leader_name(p: &Path) -> String {
    format!("leader-{}", moai_cli::session::project_name(p))
}

/// What another launcher does: an exclusive lock on the machine-wide file of `name`, with a body
/// that says which project holds it and the process id and epoch it started with.
fn hold_machine(e: &Env, name: &str, project: &str) -> fs::File {
    fs::create_dir_all(machine_dir(e)).unwrap();
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(machine_live(e, name))
        .unwrap();
    f.lock().unwrap();
    (&f).write_all(
        format!("name={name}\nproject={project}\npid=424242\ntime=1700000000\n").as_bytes(),
    )
    .unwrap();
    f
}

/// Holds every name of the launcher's list except `except`, as another project's launchers.
fn hold_all_but(e: &Env, except: Option<&str>) -> Vec<fs::File> {
    moai_cli::session::AGENT_NAMES
        .iter()
        .filter(|n| Some(**n) != except)
        .map(|n| hold_machine(e, &format!("agent-{n}"), "other-project"))
        .collect()
}

fn machine_owner(e: &Env, name: &str) -> PathBuf {
    machine_dir(e).join(format!("{name}.owner"))
}

/// An ownership record of `name` as if `project` had claimed it at a known epoch, with no lock.
fn own_machine(e: &Env, name: &str, project: &str) {
    fs::create_dir_all(machine_dir(e)).unwrap();
    fs::write(
        machine_owner(e, name),
        format!("project={project}\ntime=1700000000\n"),
    )
    .unwrap();
}

/// Writes an ownership record naming `project` for every name of the launcher's list except
/// `except`, with no lock anywhere: ownership gates a name whether its lock is live or not
/// (AC-3 of SPEC-20261210-launcher-name-ownership).
fn own_all_but(e: &Env, except: Option<&str>, project: &str) {
    moai_cli::session::AGENT_NAMES
        .iter()
        .filter(|n| Some(**n) != except)
        .for_each(|n| own_machine(e, &format!("agent-{n}"), project));
}

/// Whether the lock of the file at `path` is held by someone else right now.
fn lock_held(path: &Path) -> bool {
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .unwrap();
    matches!(f.try_lock(), Err(fs::TryLockError::WouldBlock))
}

/// A bounded wait for a path to appear.
fn wait_for(path: &Path) {
    let start = Instant::now();
    while !path.exists() {
        // A hang guard, so the bound is generous.
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{} never appeared",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn wait_exit(mut child: Child) -> Output {
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("launcher did not exit");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap()
}

/// AC-1 (REQ-1, REQ-3, REQ-5): another project's launchers hold 47 of the 48 names, so a lane of
/// this project can only be the free one, and a held `leader-<project>` refuses the second `-l`.
/// The name the first project claimed stays its property once the launch ends
/// (SPEC-20261210-launcher-name-ownership REQ-6, D-2: ownership is permanent, the earlier leg
/// that let project B reuse it is replaced by this): with the other names still held B starts
/// on a numbered name, and with them released B starts on a name A does not own.
#[test]
fn collision_two_projects_never_share_a_name() {
    let e = env();
    let a = project();
    let b = project();
    let free = moai_cli::session::AGENT_NAMES[20];
    let held = hold_all_but(&e, Some(free));
    // Project A's launcher, `-a`: the only name left is the free one, whatever the seed.
    assert_eq!(
        name(&run(&e, a.path(), &["cc", "-a"])),
        format!("agent-{free}")
    );
    assert!(started(a.path()));
    assert!(machine_live(&e, &format!("agent-{free}")).is_file());
    assert!(machine_owner(&e, &format!("agent-{free}")).is_file());
    // Project B cannot take the name A claimed though its lock is free again: the ownership
    // record gates it (REQ-6), so with the other 47 still held B takes a numbered name.
    let second = name(&run(&e, b.path(), &["glm", "-a"]));
    assert_eq!(number_of(&second), Some(2), "{second}");
    assert!(started(b.path()));
    // With the locks released B starts, on a name A does not own.
    drop(held);
    let taken = name(&run(&e, b.path(), &["glm", "-a"]));
    assert_ne!(taken, format!("agent-{free}"), "{taken}");
    // The leader of a project name another launcher holds is refused, with a hint to `--name`.
    let leader = leader_name(b.path());
    let other = hold_machine(&e, &leader, "some-other-project");
    let _ = fs::remove_file(b.path().join("host-started"));
    let err = refused(&run(&e, b.path(), &["cc", "-l"]));
    assert!(err.contains("some-other-project"), "{err}");
    assert!(err.contains("--name"), "{err}");
    assert!(!started(b.path()));
    drop(other);
    assert_eq!(name(&run(&e, b.path(), &["cc", "-l"])), leader);
}

/// AC-2 (REQ-2): with all 48 listed names held machine-wide and every numbered name owned by
/// another project, `-a` starts no host and names `--name`.
#[test]
fn used_up_every_name_held_machine_wide_refuses_a_lane() {
    let e = env();
    let p = project();
    let _held = hold_all_but(&e, None);
    own_every_round(&e);
    let err = refused(&run(&e, p.path(), &["cc", "-a"]));
    assert!(err.contains("--name"), "{err}");
    assert!(!started(p.path()));
}

// ---- ownership records (SPEC-20261210-launcher-name-ownership REQ-4..REQ-9) ----

/// SPEC-20261210-launcher-name-ownership AC-3 (REQ-4, REQ-5): a launch's claim writes the
/// ownership record beside the lock — the owning project and the recorded time, and no path
/// (D-7 of SPEC-20261127); a direct claim records its project too, a record naming another
/// project is never overwritten and the claim refuses with the owning project named, and a
/// record naming the same project is refreshed with the new time.
#[test]
fn claim_writes_the_owner_record_and_never_overwrites_another_projects() {
    let e = env();
    let p = project();
    let holder = moai_cli::session::project_name(p.path());
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-l"])),
        leader_name(p.path())
    );
    let body = fs::read_to_string(machine_owner(&e, &leader_name(p.path()))).unwrap();
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(lines.len(), 2, "{body}");
    assert_eq!(lines[0], format!("project={holder}"), "{body}");
    let secs: u64 = lines[1].strip_prefix("time=").unwrap().parse().unwrap();
    assert!(secs > 0, "{body}");
    assert!(!body.contains('/'), "the record names no path: {body}");
    // A direct claim of another name records this project too.
    let held =
        moai_cli::session::machine_names::claim(e.home.path(), "agent-ben", &holder).unwrap();
    let body = fs::read_to_string(machine_owner(&e, "agent-ben")).unwrap();
    assert!(body.contains(&format!("project={holder}")), "{body}");
    drop(held);
    // A record naming another project is never overwritten; the claim refuses with the owning
    // project named (REQ-5).
    let refused_claim =
        moai_cli::session::machine_names::claim(e.home.path(), "agent-ben", "another-project");
    match refused_claim {
        Err(moai_cli::session::machine_names::Refusal::Held { project, .. }) => {
            assert_eq!(project.as_deref(), Some(holder.as_str()));
        }
        other => panic!("the foreign-owned name is refused, got {other:?}"),
    }
    let body = fs::read_to_string(machine_owner(&e, "agent-ben")).unwrap();
    assert!(body.contains(&format!("project={holder}")), "{body}");
    // A record naming the same project is refreshed: the new claim rewrites the time.
    fs::write(
        machine_owner(&e, "agent-ben"),
        format!("project={holder}\ntime=0\n"),
    )
    .unwrap();
    let held =
        moai_cli::session::machine_names::claim(e.home.path(), "agent-ben", &holder).unwrap();
    drop(held);
    let body = fs::read_to_string(machine_owner(&e, "agent-ben")).unwrap();
    assert!(!body.contains("time=0\n"), "{body}");
    assert!(body.contains(&format!("project={holder}")), "{body}");
}

/// SPEC-20261210-launcher-name-ownership AC-3 (REQ-6): a candidate whose ownership record names
/// another project is skipped with no live lock anywhere, and the pick is the next free name —
/// in the preview and in the real launch.
#[test]
fn plan_lane_skips_a_foreign_owned_name_and_picks_the_next() {
    let e = env();
    let p = project();
    let free = moai_cli::session::AGENT_NAMES[33];
    own_all_but(&e, Some(free), "other-project");
    // The preview names the free name: the skip needs no lock.
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-a", "--dry-run"])),
        format!("agent-{free}")
    );
    // And the real launch starts it.
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-a"])),
        format!("agent-{free}")
    );
    assert!(started(p.path()));
}

/// SPEC-20261212-lane-resume-new-name AC-6 (REQ-1, REQ-2, REQ-4): the resumed-name plan keeps a
/// free name, moves only a name that another project owns (or another launcher holds) to the
/// planner's pick with the old name and its holder named, and refuses when no name is free.
#[test]
fn plan_resumed_moves_only_a_refused_name() {
    let e = env();
    let p = project();
    let home = e.home.path();
    let candidates = || Ok(vec!["agent-one".to_string(), "agent-two".to_string()]);
    // A free name stays as it is and moves nothing.
    let (plan, moved) =
        moai_cli::session::machine_names::plan_resumed(home, p.path(), "agent-ben", candidates)
            .unwrap();
    assert_eq!(plan.name, "agent-ben");
    assert!(moved.is_none(), "{moved:?}");
    // A name another project owns moves to the first candidate, naming that project.
    own_machine(&e, "agent-ben", "other-project");
    let (plan, moved) =
        moai_cli::session::machine_names::plan_resumed(home, p.path(), "agent-ben", candidates)
            .unwrap();
    assert_eq!(plan.name, "agent-one");
    let moved = moved.expect("the owned name moved");
    assert_eq!(moved.old, "agent-ben");
    assert_eq!(moved.by.as_deref(), Some("other-project"));
    let line = moai_cli::session::machine_names::moved_message(&moved, &plan.name);
    for word in ["agent-ben", "other-project", "agent-one", "reservation"] {
        assert!(line.contains(word), "{word} in {line}");
    }
    // A candidate that is owned too is skipped by the planner.
    own_machine(&e, "agent-one", "other-project");
    let (plan, _) =
        moai_cli::session::machine_names::plan_resumed(home, p.path(), "agent-ben", candidates)
            .unwrap();
    assert_eq!(plan.name, "agent-two");
    // No free candidate refuses with the used-up message.
    own_machine(&e, "agent-two", "other-project");
    let err =
        moai_cli::session::machine_names::plan_resumed(home, p.path(), "agent-ben", candidates)
            .unwrap_err();
    assert!(err.contains("is free for this project"), "{err}");
    assert!(err.contains("--name agent-"), "{err}");
}

/// SPEC-20261210-launcher-name-ownership AC-3 (REQ-7): when every name the launcher can give,
/// listed and numbered, is owned by another project, with no live lock anywhere, the pick refuses
/// with the used-up wording and no host starts.
#[test]
fn used_up_when_every_name_is_owned_by_another_project() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    own_every_round(&e);
    let err = refused(&run(&e, p.path(), &["cc", "-a"]));
    assert!(
        err.contains("0 are held by running sessions"),
        "no lock is live: {err}"
    );
    assert!(err.contains("--name"), "{err}");
    assert!(!started(p.path()));
}

/// SPEC-20261210-launcher-name-ownership AC-4 (REQ-8, REQ-9): a fixed name whose ownership
/// record names another project is refused with no live lock, and the message names the owning
/// project, the lock body's process id and start time, and both ways past it. The leader name
/// of `-l` is refused the same way.
#[test]
fn plan_fixed_refuses_a_foreign_owned_name_with_the_holder_facts() {
    let e = env();
    let p = project();
    own_machine(&e, "agent-ben", "other-project");
    fs::write(
        machine_live(&e, "agent-ben"),
        "name=agent-ben\nproject=other-project\npid=4242\ntime=1700000000\n",
    )
    .unwrap();
    let err = refused(&run(&e, p.path(), &["cc", "-l", "--name", "agent-ben"]));
    assert!(err.contains("other-project"), "{err}");
    assert!(err.contains("pid 4242"), "{err}");
    assert!(err.contains("started 2023-11-14T22:13:20Z"), "{err}");
    assert!(err.contains("stop that session"), "{err}");
    assert!(err.contains("--name agent-<other>"), "{err}");
    assert!(err.contains("card reservation"), "{err}");
    assert!(!started(p.path()));
    // The same refusal for the leader name of `-l`, with no explicit `--name`.
    own_machine(&e, &leader_name(p.path()), "other-project");
    let err = refused(&run(&e, p.path(), &["cc", "-l"]));
    assert!(err.contains("other-project"), "{err}");
    assert!(!started(p.path()));
}

/// SPEC-20261210-launcher-name-ownership AC-4 (REQ-9): a live lock refuses with the holder
/// project, process id and start time of its body, and keeps both ways past it in the text.
#[test]
fn a_live_held_name_refuses_with_the_holder_facts_and_both_ways() {
    let e = env();
    let p = project();
    let _held = hold_machine(&e, "agent-ben", "other-project");
    let err = refused(&run(&e, p.path(), &["cc", "-a", "--name", "agent-ben"]));
    assert!(err.contains("a session of project other-project"), "{err}");
    assert!(err.contains("pid 424242"), "{err}");
    assert!(err.contains("started 2023-11-14T22:13:20Z"), "{err}");
    assert!(err.contains("stop that session"), "{err}");
    assert!(err.contains("--name agent-<other>"), "{err}");
    assert!(!started(p.path()));
}

/// AC-3 (REQ-4, REQ-6): while the host runs both locks are held and the machine-wide file says
/// who holds it; when the host exits both are free.
#[test]
fn claim_holds_both_locks_while_the_host_runs_and_frees_them_after() {
    let e = env();
    let p = project();
    let leader = leader_name(p.path());
    let release = p.path().join("release");
    let child = command(&e, p.path(), &["cc", "-l"])
        .env("MOAI_TEST_HOST_RELEASE", &release)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id().to_string();
    wait_for(&p.path().join("host-started"));
    let machine = machine_live(&e, &leader);
    let clone = clone_sessions(p.path()).join(format!("{leader}.live"));
    assert!(lock_held(&machine), "the machine-wide lock is held");
    assert!(lock_held(&clone), "the clone's lock is held");
    let body = fs::read_to_string(&machine).unwrap();
    assert!(
        body.contains(&moai_cli::session::project_name(p.path())),
        "{body}"
    );
    assert!(body.contains(&leader), "{body}");
    assert!(body.contains(&pid), "{body}");
    fs::write(&release, "go").unwrap();
    assert_eq!(name(&wait_exit(child)), leader);
    assert!(!lock_held(&machine), "the machine-wide lock is free again");
    assert!(!lock_held(&clone), "the clone's lock is free again");
}

/// AC-3 (REQ-4): when the clone's own lock cannot be taken, the machine-wide lock is let go.
#[test]
fn claim_clone_lock_refusal_frees_the_machine_lock() {
    let e = env();
    let p = project();
    let leader = leader_name(p.path());
    fs::create_dir_all(clone_sessions(p.path())).unwrap();
    let clone = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(clone_sessions(p.path()).join(format!("{leader}.live")))
        .unwrap();
    clone.lock().unwrap();
    let err = refused(&run(&e, p.path(), &["cc", "-l"]));
    assert!(err.contains("already running"), "{err}");
    assert!(!started(p.path()));
    let machine = machine_live(&e, &leader);
    assert!(!machine.exists() || !lock_held(&machine));
}

/// AC-4 (REQ-7): a link or a missing HOME is refused with no host, and nothing is written
/// through the link.
#[test]
fn refuse_a_link_or_an_unresolved_home_starts_no_host() {
    // The `session-names` folder of the home state folder is a link.
    let e = env();
    let p = project();
    let elsewhere = e.home.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::create_dir_all(machine_dir(&e).parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, machine_dir(&e)).unwrap();
    let err = refused(&run(&e, p.path(), &["cc", "-l"]));
    assert!(err.contains("link") || err.contains("symlink"), "{err}");
    assert!(!started(p.path()));
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    // The lock file of the name is a link.
    let e = env();
    let p = project();
    let real = e.home.path().join("real-file");
    fs::write(&real, "3\n").unwrap();
    fs::create_dir_all(machine_dir(&e)).unwrap();
    std::os::unix::fs::symlink(&real, machine_live(&e, &leader_name(p.path()))).unwrap();
    refused(&run(&e, p.path(), &["cc", "-l"]));
    assert_eq!(fs::read_to_string(&real).unwrap(), "3\n");
    assert!(!started(p.path()));
    // The lock file of the name is a directory.
    let e = env();
    let p = project();
    fs::create_dir_all(machine_live(&e, &leader_name(p.path()))).unwrap();
    refused(&run(&e, p.path(), &["cc", "-l"]));
    assert!(!started(p.path()));
    // No home folder can be resolved.
    let e = env();
    let p = project();
    let out = command(&e, p.path(), &["cc", "-l"])
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .output()
        .unwrap();
    refused(&out);
    assert!(!started(p.path()));
}

/// AC-4 (REQ-8): a dry run only looks. It names the session it would start, creates no folder
/// or file, and refuses what the real launch would refuse.
#[test]
fn dry_run_only_probes_and_creates_nothing() {
    let e = env();
    let p = project();
    let lane = name(&run(&e, p.path(), &["cc", "-a", "--dry-run"]));
    assert!(lane.starts_with("agent-"), "{lane}");
    assert!(moai_cli::session::AGENT_NAMES.contains(&&lane["agent-".len()..]));
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-l", "--dry-run"])),
        leader_name(p.path())
    );
    assert_eq!(fs::read_dir(e.home.path()).unwrap().count(), 0);
    assert!(!clone_sessions(p.path()).exists());
    // With names held, the dry run names the free one and leaves the folder as it was.
    let free = moai_cli::session::AGENT_NAMES[7];
    let _held = hold_all_but(&e, Some(free));
    let before = fs::read_dir(machine_dir(&e)).unwrap().count();
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-a", "--dry-run"])),
        format!("agent-{free}")
    );
    assert_eq!(fs::read_dir(machine_dir(&e)).unwrap().count(), before);
    // A held leader name is refused in the preview, as in the real launch.
    let _leader = hold_machine(&e, &leader_name(p.path()), "some-other-project");
    refused(&run(&e, p.path(), &["cc", "-l", "--dry-run"]));
    assert!(!started(p.path()));
}

/// AC-5 (REQ-5): a `--name` beside a role flag is claimed machine-wide and refused when another
/// project holds it; a `--name` alone takes no machine-wide lock and runs as before.
#[test]
fn named_beside_a_role_flag_is_claimed_and_alone_is_not() {
    let e = env();
    let p = project();
    let _held = hold_machine(&e, "agent-ben", "other-project");
    let err = refused(&run(&e, p.path(), &["cc", "-a", "--name", "agent-ben"]));
    assert!(err.contains("other-project"), "{err}");
    assert!(err.contains("--name"), "{err}");
    assert!(!started(p.path()));
    // `-l --name` is claimed the same way.
    let err = refused(&run(&e, p.path(), &["cc", "-l", "--name", "agent-ben"]));
    assert!(err.contains("other-project"), "{err}");
    // A plain `--name` runs as before and leaves no machine-wide file for it.
    let e2 = env();
    let q = project();
    assert_eq!(
        name(&run(&e2, q.path(), &["cc", "--name", "agent-ben"])),
        "agent-ben"
    );
    assert!(!machine_dir(&e2).exists());
}

// ---- names of lanes that hold a card (SPEC-20261206-lane-restart-takeover REQ-11, REQ-12) ----

const LEDGER_ID: &str = "demo";

/// The registry entry of the lane `lane`: its host session `session` and the ids it had before.
/// The lease has ended, so the entry holds the name only through what it lists.
fn lane_entry(p: &Path, lane: &str, session: &str, previous: &[String]) {
    let dir = clone_sessions(p);
    fs::create_dir_all(&dir).unwrap();
    let entry = serde_json::json!({
        "schema_version": 1,
        "name": lane,
        "instance": "0123456789abcdef0123456789abcdef",
        "lease_until": 0,
        "mode": "agent",
        "session": session,
        "previous_sessions": previous,
    });
    fs::write(
        dir.join(format!("{lane}.json")),
        serde_json::to_vec(&entry).unwrap(),
    )
    .unwrap();
}

/// The project profile that names the ledger, and an empty ledger in the temporary HOME.
fn with_ledger(e: &Env, p: &Path) {
    assert!(
        p.join(".git").exists(),
        "the project must be a git repository"
    );
    let profile = moai_cli::state_root::path(p, "project.yaml");
    fs::write(
        profile,
        format!("{{\"schema_version\":2,\"project_id\":\"{LEDGER_ID}\"}}\n"),
    )
    .unwrap();
    moai_cli::ledger::register(e.home.path(), LEDGER_ID).unwrap();
}

/// A new card that `holder` holds, in a scope of its own.
fn hold_card(e: &Env, holder: &str, scope: &str) {
    let mut w = moai_cli::ledger::open_write(e.home.path(), LEDGER_ID).unwrap();
    let card = w
        .with_write_tx(|tx, now| {
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                 VALUES ('card', 'ready', 'test', ?1, ?1)",
                [now],
            )?;
            Ok(tx.last_insert_rowid())
        })
        .unwrap();
    moai_cli::ledger::reservation::reserve(
        &mut w,
        card,
        holder,
        &[scope.to_string()],
        3600,
        None,
        Some("lane"),
    )
    .unwrap();
}

/// Every name of the launcher's list except `except` has a registry entry, and the host session
/// of each, or one it had before (alternating), holds a card: the registry lists the holders of
/// the names, the ledger says they hold.
fn all_but_one_are_holder_names(e: &Env, p: &Path, except: &str) {
    for (i, n) in moai_cli::session::AGENT_NAMES.iter().enumerate() {
        if *n == except {
            continue;
        }
        let holder = format!("holder-{i}");
        let lane = format!("agent-{n}");
        if i % 2 == 0 {
            lane_entry(p, &lane, &holder, &[]);
        } else {
            let before = ["older".to_string(), holder.clone()];
            lane_entry(p, &lane, &format!("later-{i}"), &before);
        }
        hold_card(e, &holder, &format!("scope-{i}/"));
    }
}

/// SPEC-20261209-lane-name-resume REQ-9: a `-a` launch prints exactly one line that starts
/// with `moai: config folder `, whatever else its stderr carries (REQ-11 makes that line the
/// only one of a clean pick's stderr).
fn assert_config_folder_line(stderr: &str) {
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with("moai: config folder "))
        .collect();
    assert_eq!(lines.len(), 1, "exactly one config folder line: {stderr}");
}

/// AC-5 (REQ-11): every name but one belongs to a holder of a `held` reservation, as its session
/// or as a previous one, so the dry run names the remaining one, however often it is asked.
#[test]
fn holder_name_all_but_one_picks_the_remaining_name() {
    let e = env();
    let p = project();
    with_ledger(&e, p.path());
    let free = moai_cli::session::AGENT_NAMES[11];
    all_but_one_are_holder_names(&e, p.path(), free);
    for _ in 0..3 {
        let out = run(&e, p.path(), &["cc", "-a", "--dry-run"]);
        assert_eq!(name(&out), format!("agent-{free}"));
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        // The clean pick's stderr is exactly the config-folder line (REQ-11 of
        // SPEC-20261209-lane-name-resume) and nothing else.
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
        assert_config_folder_line(&stderr);
    }
}

/// Ends the reservations of `holder`, as a lane that finished its card does.
fn release_cards_of(e: &Env, holder: &str) {
    let mut w = moai_cli::ledger::open_write(e.home.path(), LEDGER_ID).unwrap();
    w.with_write_tx(|tx, _| {
        tx.execute(
            "UPDATE reservation SET status = 'released' WHERE holder = ?1",
            [holder],
        )?;
        Ok(())
    })
    .unwrap();
}

/// AC-5 (REQ-11): a name is skipped only for a `held` reservation. Other launchers hold every
/// name but `keep` machine-wide, so the pick is `keep` or nothing: a released reservation of the
/// session its entry lists, a card of a session no entry lists, and an entry with no card skip
/// nothing, and the name goes only when that session holds a card again.
#[test]
fn holder_name_without_a_held_reservation_is_picked_as_before() {
    let e = env();
    let p = project();
    with_ledger(&e, p.path());
    let keep = moai_cli::session::AGENT_NAMES[7];
    lane_entry(p.path(), &format!("agent-{keep}"), "holder-keep", &[]);
    let _held = hold_all_but(&e, Some(keep));
    let picked = |p: &Path| run(&e, p, &["cc", "-a", "--dry-run"]);
    // An entry that lists a session which holds no card.
    let out = picked(p.path());
    assert_eq!(name(&out), format!("agent-{keep}"));
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert_config_folder_line(&stderr);
    // A released reservation of that session, and a held one of a session no entry lists.
    hold_card(&e, "holder-keep", "scope-a/");
    release_cards_of(&e, "holder-keep");
    hold_card(&e, "nobody-lists-this-session", "scope-b/");
    let out = picked(p.path());
    assert_eq!(name(&out), format!("agent-{keep}"));
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert_config_folder_line(&stderr);
    // The session holds a card again: the only listed name left is skipped, so the pick is a
    // numbered one.
    hold_card(&e, "holder-keep", "scope-c/");
    let numbered = name(&picked(p.path()));
    assert_eq!(number_of(&numbered), Some(2), "{numbered}");
}

/// AC-5 (REQ-12): a ledger that is no database cannot be read: the launcher picks as it does
/// today (the holder names are not skipped, so only the machine-wide locks narrow the pick) and
/// says in one line that the ledger could not be read.
#[test]
fn holder_name_unreadable_ledger_picks_as_today_and_says_so_once() {
    let e = env();
    let p = project();
    with_ledger(&e, p.path());
    let remaining = moai_cli::session::AGENT_NAMES[5];
    all_but_one_are_holder_names(&e, p.path(), remaining);
    let path = moai_cli::ledger::ledger_path(e.home.path(), LEDGER_ID).unwrap();
    fs::write(path, "not a database").unwrap();
    let keep = moai_cli::session::AGENT_NAMES[20];
    let _held = hold_all_but(&e, Some(keep));
    let out = run(&e, p.path(), &["cc", "-a", "--dry-run"]);
    assert_eq!(name(&out), format!("agent-{keep}"));
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    // The two skip lines of the unreadable ledger (the resume pick's and the holder names')
    // stand, and the config-folder line is the one line that follows them (REQ-9 of
    // SPEC-20261209-lane-name-resume).
    assert_eq!(stderr.lines().count(), 3, "{stderr}");
    assert_config_folder_line(&stderr);
    assert!(stderr.contains("ledger"), "{stderr}");
    assert!(stderr.contains("cannot be read"), "{stderr}");
}

/// AC-5 (REQ-12): a registry that cannot be read is named in the one line, and the pick is as
/// today.
#[test]
fn holder_name_unreadable_registry_picks_as_today_and_says_so_once() {
    let e = env();
    let p = project();
    with_ledger(&e, p.path());
    // An entry that is a link makes the registry unreadable for the strict reader.
    let dir = clone_sessions(p.path());
    fs::create_dir_all(&dir).unwrap();
    let target = p.path().join("elsewhere.json");
    fs::write(&target, "{}").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("agent-ann.json")).unwrap();
    let keep = moai_cli::session::AGENT_NAMES[20];
    let _held = hold_all_but(&e, Some(keep));
    let out = run(&e, p.path(), &["cc", "-a", "--dry-run"]);
    assert_eq!(name(&out), format!("agent-{keep}"));
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    // The skip lines of the unreadable registry stand, and the config-folder line is the one
    // line that follows them (REQ-9 of SPEC-20261209-lane-name-resume).
    assert_eq!(stderr.lines().count(), 3, "{stderr}");
    assert_config_folder_line(&stderr);
    assert!(stderr.contains("session registry"), "{stderr}");
}

// ---- numbered names when no listed name is free ----

/// The number of a numbered lane name, `agent-<listed name>-<k>`.
fn number_of(lane: &str) -> Option<u32> {
    let (listed, k) = lane.strip_prefix("agent-")?.rsplit_once('-')?;
    AGENT_NAMES.contains(&listed).then(|| k.parse().ok())?
}

/// `agent-<name>-<k>` of the listed name at `i`.
fn numbered(i: usize, k: u32) -> String {
    format!("agent-{}-{k}", AGENT_NAMES[i])
}

/// Another project owns round `k` of every listed name but those at the indexes in `except`.
fn own_round_but(e: &Env, k: u32, except: &[usize]) {
    (0..AGENT_NAMES.len())
        .filter(|i| !except.contains(i))
        .for_each(|i| own_machine(e, &numbered(i, k), "other-project"));
}

/// Another project owns every numbered name the launcher can give.
fn own_every_round(e: &Env) {
    (2..=LAST_SUFFIX).for_each(|k| own_round_but(e, k, &[]));
}

/// The clone's own lock of `lane`, as a launcher of this clone holds it.
fn hold_clone(p: &Path, lane: &str) -> fs::File {
    fs::create_dir_all(clone_sessions(p)).unwrap();
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(clone_sessions(p).join(format!("{lane}.live")))
        .unwrap();
    f.lock().unwrap();
    f
}

/// A registry entry of `lane` whose lease is still running.
fn leased_entry(p: &Path, lane: &str) {
    lane_entry(p, lane, "another-session", &[]);
    let path = clone_sessions(p).join(format!("{lane}.json"));
    let mut entry: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    entry["lease_until"] = serde_json::json!(4_102_444_800_i64);
    fs::write(path, serde_json::to_vec(&entry).unwrap()).unwrap();
}

/// The names whose machine-wide lock is held right now, in name order.
fn held_now(e: &Env) -> Vec<String> {
    let mut held: Vec<String> = fs::read_dir(machine_dir(e))
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "live") && lock_held(p))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    held.sort();
    held
}

/// Every file of the machine-wide names folder with its bytes and modification time.
fn machine_files(e: &Env) -> BTreeMap<String, (Vec<u8>, SystemTime)> {
    fs::read_dir(machine_dir(e))
        .unwrap()
        .map(|f| {
            let f = f.unwrap();
            let modified = f.metadata().unwrap().modified().unwrap();
            (
                f.file_name().to_string_lossy().into_owned(),
                (fs::read(f.path()).unwrap(), modified),
            )
        })
        .collect()
}

/// Both files of `lane` in the names folder name `project`.
fn assert_recorded(e: &Env, lane: &str, project: &str) {
    for file in [machine_live(e, lane), machine_owner(e, lane)] {
        let body = fs::read_to_string(&file).unwrap();
        assert!(body.contains(&format!("project={project}\n")), "{body}");
    }
}

/// A launcher whose host leaves `marker` and then waits for `release`.
fn spawn_held(e: &Env, p: &Path, args: &[&str], marker: &str, release: &Path) -> Child {
    command(e, p, args)
        .env("MOAI_TEST_HOST_MARKER", p.join(marker))
        .env("MOAI_TEST_HOST_RELEASE", release)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Waits until the host of `child` runs; a launcher that ends first fails with what it said.
fn wait_host(child: &mut Child, marker: &Path) {
    let start = Instant::now();
    while !marker.exists() {
        if let Some(status) = child.try_wait().unwrap() {
            let mut said = String::new();
            child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut said)
                .unwrap();
            panic!("the launcher ended ({status}) before its host started: {said}");
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "{} never appeared",
            marker.display()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// `moai session-register <args>` in the project as the host session `session`: its `result`.
fn session_register(e: &Env, p: &Path, session: &str, args: &[&str]) -> Value {
    let out = Command::new(crate::common::MOAI_BIN)
        .arg("session-register")
        .args(args)
        .current_dir(p)
        .clean_env()
        .env("HOME", e.home.path())
        .env("PATH", common::git::path_env())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("CLAUDE_CODE_SESSION_ID", session)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    v["result"].clone()
}

/// With every listed name unusable for a reason of each kind (another project's ownership,
/// machine-wide locks, locks of this clone), `-a` starts on a second-round name that carries the
/// machine-wide lock file and the ownership record of this project; a second-round name this
/// clone holds, by lock or by a running lease, is skipped.
#[test]
fn numbered_name_when_every_listed_name_is_taken() {
    for cli in ["cc", "glm"] {
        let e = env();
        let p = project();
        own_all_but(&e, None, "other-project");
        let lane = name(&run(&e, p.path(), &[cli, "-a"]));
        assert_eq!(number_of(&lane), Some(2), "{cli}: {lane}");
        assert!(started(p.path()));
        assert_recorded(&e, &lane, &moai_cli::session::project_name(p.path()));
    }
    // Machine-wide locks.
    let e = env();
    let p = project();
    let _held = hold_all_but(&e, None);
    let lane = name(&run(&e, p.path(), &["cc", "-a"]));
    assert_eq!(number_of(&lane), Some(2), "{lane}");
    // Locks of this clone.
    let e = env();
    let p = project();
    let _held: Vec<fs::File> = AGENT_NAMES
        .iter()
        .map(|n| hold_clone(p.path(), &format!("agent-{n}")))
        .collect();
    let lane = name(&run(&e, p.path(), &["cc", "-a"]));
    assert_eq!(number_of(&lane), Some(2), "{lane}");
    // Three second-round names are left to this project; one is locked here, one is leased.
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    own_round_but(&e, 2, &[3, 17, 30]);
    let _locked = hold_clone(p.path(), &numbered(3, 2));
    leased_entry(p.path(), &numbered(17, 2));
    for _ in 0..5 {
        let out = run(&e, p.path(), &["cc", "-a", "--dry-run"]);
        assert_eq!(name(&out), numbered(30, 2));
    }
    assert_eq!(name(&run(&e, p.path(), &["cc", "-a"])), numbered(30, 2));
}

/// The last round is still given: with one name of round [`LAST_SUFFIX`] left, `-a` takes it.
#[test]
fn the_last_numbered_round_is_still_given() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    (2..LAST_SUFFIX).for_each(|k| own_round_but(&e, k, &[]));
    own_round_but(&e, LAST_SUFFIX, &[21]);
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-a"])),
        numbered(21, LAST_SUFFIX)
    );
}

/// A registry folder that cannot be scanned (a link) leaves the listed names; with no listed name
/// left, the launch is refused with what stops the scan.
#[test]
fn an_unscannable_registry_leaves_only_the_listed_names() {
    let e = env();
    let p = project();
    let elsewhere = tempfile::tempdir().unwrap();
    let sessions = clone_sessions(p.path());
    fs::create_dir_all(sessions.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), &sessions).unwrap();
    let lane = name(&run(&e, p.path(), &["cc", "-a", "--dry-run"]));
    let listed = lane.strip_prefix("agent-").unwrap_or_default();
    assert!(AGENT_NAMES.contains(&listed), "{lane}");
    let _held: Vec<fs::File> = AGENT_NAMES
        .iter()
        .map(|n| hold_clone(p.path(), &format!("agent-{n}")))
        .collect();
    let err = refused(&run(&e, p.path(), &["cc", "-a", "--dry-run"]));
    assert!(err.contains("symlink"), "{err}");
}

/// Two launches at once, with one second-round name left, get two different numbered names, each
/// with its own machine-wide lock while its host runs.
#[test]
fn two_launches_at_once_get_two_numbered_names() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    own_round_but(&e, 2, &[9]);
    let release = p.path().join("release");
    let mut first = spawn_held(&e, p.path(), &["cc", "-a"], "first-started", &release);
    let mut second = spawn_held(&e, p.path(), &["cc", "-a"], "second-started", &release);
    wait_host(&mut first, &p.path().join("first-started"));
    wait_host(&mut second, &p.path().join("second-started"));
    let held = held_now(&e);
    assert_eq!(held.len(), 2, "both machine-wide locks are held: {held:?}");
    fs::write(&release, "go").unwrap();
    let mut lanes = [name(&wait_exit(first)), name(&wait_exit(second))];
    lanes.sort();
    assert_eq!(lanes.to_vec(), held);
    assert!(lanes.contains(&numbered(9, 2)), "{lanes:?}");
    assert!(
        lanes.iter().any(|l| number_of(l) == Some(3)),
        "the other takes the third round: {lanes:?}"
    );
    let project = moai_cli::session::project_name(p.path());
    for lane in &lanes {
        assert_recorded(&e, lane, &project);
    }
}

/// A numbered name another project owns is not used, and its record keeps its bytes.
#[test]
fn a_foreign_owned_numbered_name_is_never_used() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    own_round_but(&e, 2, &[]);
    let before = machine_files(&e);
    let lane = name(&run(&e, p.path(), &["cc", "-a"]));
    assert_eq!(number_of(&lane), Some(3), "{lane}");
    let after = machine_files(&e);
    for (file, kept) in &before {
        assert_eq!(after.get(file), Some(kept), "{file}");
    }
}

/// A free listed name comes before any numbered one, and a name the caller gives stays as given.
#[test]
fn a_listed_name_is_preferred_over_numbered_ones() {
    let e = env();
    let p = project();
    let free = AGENT_NAMES[13];
    own_all_but(&e, Some(free), "other-project");
    for _ in 0..3 {
        let out = run(&e, p.path(), &["cc", "-a", "--dry-run"]);
        assert_eq!(name(&out), format!("agent-{free}"));
    }
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-a"])),
        format!("agent-{free}")
    );
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-a", "--name", "agent-x"])),
        "agent-x"
    );
    assert_eq!(
        name(&run(&e, p.path(), &["cc", "-a", "-r", "agent-adam-2"])),
        "agent-adam-2"
    );
    // The library's order with exactly one listed name free in this clone: that name first and
    // every numbered one after it, whatever the seed.
    let clone = project();
    let _held: Vec<fs::File> = AGENT_NAMES
        .iter()
        .filter(|n| **n != free)
        .map(|n| hold_clone(clone.path(), &format!("agent-{n}")))
        .collect();
    for _ in 0..5 {
        let candidates = moai_cli::session::agent_candidates(clone.path(), 0).unwrap();
        assert_eq!(candidates[0], format!("agent-{free}"), "{candidates:?}");
        assert!(candidates.len() > 1, "{candidates:?}");
        assert!(
            candidates[1..].iter().all(|n| number_of(n).is_some()),
            "{candidates:?}"
        );
    }
}

/// A resume by session id whose recorded name another project owns moves to a numbered name when
/// no listed name is free, and the registry entry follows.
#[test]
fn a_refused_resumed_name_moves_to_a_numbered_one() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    let session = "22222222-2222-4222-8222-222222222222";
    lane_entry(p.path(), "agent-adam", session, &[]);
    let out = run(&e, p.path(), &["cc", "-a", "-r", session]);
    let lane = name(&out);
    assert_eq!(number_of(&lane), Some(2), "{lane}");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let moved = format!("agent-adam is held by project other-project; resuming as {lane}");
    assert!(stderr.contains(&moved), "{stderr}");
    let sessions = clone_sessions(p.path());
    assert!(!sessions.join("agent-adam.json").exists());
    assert!(sessions.join(format!("{lane}.json")).is_file());
}

/// When no name is left the refusal counts the names running sessions hold apart from the names
/// that are only bound to another project, and shows a `--name` that works.
#[test]
fn the_refusal_counts_live_and_bound_names_and_shows_a_usable_name() {
    let e = env();
    let p = project();
    own_all_but(&e, Some(AGENT_NAMES[5]), "other-project");
    own_round_but(&e, 2, &[7]);
    (3..=LAST_SUFFIX).for_each(|k| own_round_but(&e, k, &[]));
    // Running sessions: two names with no ownership record, two beside another project's.
    let live = [
        format!("agent-{}", AGENT_NAMES[5]),
        format!("agent-{}", AGENT_NAMES[6]),
        numbered(7, 2),
        numbered(8, 2),
    ];
    let _held: Vec<fs::File> = live
        .iter()
        .map(|lane| hold_machine(&e, lane, "other-project"))
        .collect();
    // A name whose lock file cannot be judged (a folder in its place) is in neither count.
    fs::create_dir_all(machine_live(&e, &numbered(9, 2))).unwrap();
    // The first name above the numbered rounds is bound too, so the example is the one after.
    own_machine(&e, &numbered(0, LAST_SUFFIX + 1), "other-project");
    let total = AGENT_NAMES.len() * LAST_SUFFIX as usize;
    let err = refused(&run(&e, p.path(), &["cc", "-a"]));
    assert!(!started(p.path()));
    let expected = format!(
        "none of the launcher's {total} names is free for this project on this machine: {} are held by running sessions and {} belong to other projects;",
        live.len(),
        total - live.len() - 1
    );
    assert!(err.contains(&expected), "{expected}: {err}");
    assert!(!err.contains("SPEC") && !err.contains("C-"), "{err}");
    let example = offered_name(&err);
    assert_eq!(example, numbered(0, LAST_SUFFIX + 2), "{err}");
    let out = run(&e, p.path(), &["cc", "-a", "--name", example]);
    assert_eq!(name(&out), example);
    assert!(started(p.path()));
}

/// The `--name` a refusal offers.
fn offered_name(err: &str) -> &str {
    err.split("--name ")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap_or_else(|| panic!("no --name example: {err}"))
}

/// The refusal's `--name` example is usable in this clone too: a candidate this clone holds by a
/// running lease, by a lock, or by a lock that cannot be read is passed over.
#[test]
fn the_name_example_skips_a_name_this_clone_holds() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    own_every_round(&e);
    let offered = || offered_name(&refused(&run(&e, p.path(), &["cc", "-a"]))).to_string();
    leased_entry(p.path(), &numbered(0, LAST_SUFFIX + 1));
    assert_eq!(offered(), numbered(0, LAST_SUFFIX + 2));
    let _locked = hold_clone(p.path(), &numbered(0, LAST_SUFFIX + 2));
    assert_eq!(offered(), numbered(0, LAST_SUFFIX + 3));
    let unreadable = format!("{}.live", numbered(0, LAST_SUFFIX + 3));
    fs::create_dir_all(clone_sessions(p.path()).join(unreadable)).unwrap();
    let example = offered();
    assert_eq!(example, numbered(0, LAST_SUFFIX + 4));
    let out = run(&e, p.path(), &["cc", "-a", "--name", &example]);
    assert_eq!(name(&out), example);
}

/// A numbered name is a lane name like any other: it registers, passes the leader's lane check,
/// renews, and is kept by a resume by name and by session id.
#[test]
fn a_numbered_name_registers_lane_checks_and_resumes() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    let release = p.path().join("release");
    let mut child = spawn_held(&e, p.path(), &["cc", "-a"], "host-started", &release);
    wait_host(&mut child, &p.path().join("host-started"));
    let held = held_now(&e);
    assert_eq!(held.len(), 1, "{held:?}");
    let lane = held[0].as_str();
    assert_eq!(number_of(lane), Some(2), "{lane}");
    let session = "11111111-1111-4111-8111-111111111111";
    let register = [".", "--name", lane, "--mode", "agent"];
    let first = session_register(&e, p.path(), session, &register);
    let instance = first["instance"].as_str().unwrap().to_string();
    let check = session_register(&e, p.path(), session, &["--lane-check", lane]);
    assert_eq!(check["status"], "lane", "{check}");
    let mut renew = register.to_vec();
    renew.extend(["--instance", &instance]);
    session_register(&e, p.path(), session, &renew);
    fs::write(&release, "go").unwrap();
    assert_eq!(name(&wait_exit(child)), lane);
    assert_eq!(name(&run(&e, p.path(), &["cc", "-a", "-r", lane])), lane);
    assert_eq!(name(&run(&e, p.path(), &["cc", "-a", "-r", session])), lane);
}

/// A numbered pick changes no file that is already there: a dry run changes nothing and makes no
/// sessions folder, and a real launch adds only the two files of its own name.
#[test]
fn a_numbered_pick_leaves_existing_files_untouched() {
    let e = env();
    let p = project();
    own_all_but(&e, None, "other-project");
    // The lock file an ended session left behind, body and all.
    fs::write(
        machine_live(&e, "agent-adam"),
        "name=agent-adam\nproject=other-project\npid=4242\ntime=1700000000\n",
    )
    .unwrap();
    let before = machine_files(&e);
    let preview = name(&run(&e, p.path(), &["cc", "-a", "--dry-run"]));
    assert_eq!(number_of(&preview), Some(2), "{preview}");
    assert_eq!(machine_files(&e), before);
    assert!(!clone_sessions(p.path()).exists());
    let lane = name(&run(&e, p.path(), &["cc", "-a"]));
    let after = machine_files(&e);
    for (file, kept) in &before {
        assert_eq!(after.get(file), Some(kept), "{file}");
    }
    let added: Vec<&String> = after.keys().filter(|f| !before.contains_key(*f)).collect();
    assert_eq!(
        added,
        [&format!("{lane}.live"), &format!("{lane}.owner")],
        "{lane}"
    );
}
