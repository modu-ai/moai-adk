//! SPEC-20261125-install-build-number: `build-number next` records and prints the next install
//! build number, `build-number show` reads it. SPEC-20261212-dev-build-version: the number belongs
//! to a version `{head}.{yearweek}.{serial}` whose serial is read from the tags of the project's
//! remote `origin`, and it counts from 1 for each version. Every run uses a temporary HOME, a
//! temporary project with a temporary bare `origin` and a clean environment; the real HOME state
//! folder and the real remote are never read or written.
mod common;

use common::git::git_ok;
use common::home::{Entry, TempHome};
use serde_json::{json, Value};
use std::fs;
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::process::Output;

const LOG: &str = "build-number.log";

struct World {
    home: TempHome,
    project: PathBuf,
    /// The bare repository the project's `origin` points at; the release tags live there.
    origin: PathBuf,
    /// The project's state folder under the temporary HOME, where the record lives.
    state: PathBuf,
}

/// The ISO yearweek of the current UTC date, which is the week a `build-number next` run names.
fn this_week() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let (y, m, d) = moai_cli::headver::civil_from_days(secs.div_euclid(86_400));
    moai_cli::headver::yearweek(y, m, d)
}

fn world() -> World {
    let home = TempHome::new();
    let project = home.project("demo");
    fs::write(project.join("HEADVER"), "4\n").unwrap();
    let state = moai_cli::ledger::location::project_dir(home.path(), "demo").unwrap();
    fs::create_dir_all(&state).unwrap();
    // The project is a git repository with one commit and an `origin` that is a bare repository.
    let origin = home.path().join("origin.git");
    fs::create_dir_all(&origin).unwrap();
    git_ok(&origin, &["init", "-q", "--bare"]);
    // The release CI failure of C-1141 (macOS, run 50051397715): the snapshot taken before `show`
    // held `origin.git/objects/maintenance.lock` and the one after did not. A background
    // `git maintenance run --auto` of the bare `origin`, started by the `git push` of a release
    // tag, was still running when the first snapshot was taken, although the fixture runner
    // passes `gc.auto=0` and `maintenance.auto=false` to its own git calls: the process that runs
    // in `origin` reads that repository's configuration, so `origin` carries the settings itself
    // and never runs maintenance.
    for (key, value) in [
        ("receive.autogc", "false"),
        ("gc.auto", "0"),
        ("maintenance.auto", "false"),
    ] {
        git_ok(&origin, &["config", key, value]);
    }
    git_ok(&project, &["init", "-q"]);
    git_ok(
        &project,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git_ok(
        &project,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "start",
        ],
    );
    World {
        home,
        project,
        origin,
        state,
    }
}

impl World {
    fn run(&self, action: &str) -> Output {
        self.home
            .command(&[
                "build-number",
                action,
                "--project",
                self.project.to_str().unwrap(),
            ])
            .output()
            .expect("run moai")
    }

    fn log(&self) -> String {
        fs::read_to_string(self.state.join(LOG)).unwrap_or_default()
    }

    /// The installed version folders the floor is read from.
    fn install(&self, name: &str) {
        let versions = moai_cli::home_workdir::root(self.home.path()).join("versions");
        fs::create_dir_all(versions.join(name)).unwrap();
    }

    /// A release tag on the remote `origin`: made in the project and pushed.
    fn tag(&self, name: &str) {
        git_ok(&self.project, &["tag", name]);
        git_ok(&self.project, &["push", "-q", "origin", name]);
    }

    /// The release tag `moai-adk-v4.<this week>.<serial>`.
    fn release(&self, serial: u32) {
        self.tag(&format!("moai-adk-v4.{}.{serial}", this_week()));
    }
}

/// The paths that differ between two HOME snapshots, one line each, with what differs: an entry
/// that was added or removed, or the fields (kind, length, modification time, bytes) that changed.
fn home_diff(before: &[Entry], after: &[Entry]) -> String {
    let mut lines = Vec::new();
    for old in before {
        match after.iter().find(|e| e.path == old.path) {
            None => lines.push(format!("removed: {}", old.path)),
            Some(new) if new != old => {
                let mut what = Vec::new();
                if new.kind != old.kind {
                    what.push(format!("kind {} -> {}", old.kind, new.kind));
                }
                if new.len != old.len {
                    what.push(format!("len {} -> {}", old.len, new.len));
                }
                if new.mtime_ns != old.mtime_ns {
                    what.push(format!("mtime_ns {} -> {}", old.mtime_ns, new.mtime_ns));
                }
                if new.bytes != old.bytes {
                    what.push("bytes differ".to_string());
                }
                lines.push(format!("changed: {} ({})", old.path, what.join(", ")));
            }
            Some(_) => {}
        }
    }
    for new in after {
        if !before.iter().any(|e| e.path == new.path) {
            lines.push(format!(
                "added: {} ({}, {} bytes)",
                new.path, new.kind, new.len
            ));
        }
    }
    lines.join("\n")
}

/// The HOME holds exactly what `before` saw; when it does not, the message names every path that
/// was added, removed or changed.
#[track_caller]
fn assert_home_unchanged(w: &World, before: &[Entry], why: &str) {
    let after = w.home.snapshot();
    assert!(after == before, "{why}:\n{}", home_diff(before, &after));
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {} / {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn result(out: &Output) -> Value {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn refused(out: &Output) -> String {
    let v = envelope(out);
    assert_eq!(out.status.code(), Some(1), "{v}");
    assert_eq!(v["ok"], json!(false), "{v}");
    v["error"]["message"].as_str().unwrap().to_string()
}

fn build(out: &Output) -> u64 {
    result(out)["build"].as_u64().unwrap()
}

/// The `env` text of an answer without its last variable, `SOURCE_DATE_EPOCH`, which must name a
/// clock within a minute of the test's own (SPEC-20261212-review-followups REQ-3).
fn env_without_clock(answer: &Value) -> String {
    let env = answer["env"].as_str().unwrap();
    let (rest, clock) = env
        .rsplit_once(" SOURCE_DATE_EPOCH=")
        .unwrap_or_else(|| panic!("no SOURCE_DATE_EPOCH in {env:?}"));
    let secs: i64 = clock.parse().unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert!((now - 60..=now + 1).contains(&secs), "{env:?} at {now}");
    rest.to_string()
}

#[test]
fn three_runs_hand_out_one_two_three_and_record_them() {
    let w = world();
    for want in 1..=3u64 {
        let r = result(&w.run("next"));
        assert_eq!(r["build"], json!(want), "{r}");
        // SPEC-20261212-dev-build-version REQ-6: the `env` text holds both variables, and the
        // clock the version was read at (SPEC-20261212-review-followups REQ-3).
        assert_eq!(
            env_without_clock(&r),
            format!("MOAI_LOCAL_BUILD={want} MOAI_DEV_SERIAL=0"),
            "{r}"
        );
        assert_eq!(r["serial"], json!(0), "{r}");
        let version = r["version"].as_str().unwrap();
        assert_eq!(
            version,
            format!("4.{}.0-dev+{want}", this_week()),
            "no tag yet: the serial is 0"
        );
        assert_eq!(r["recorded"], json!(true), "{r}");
    }
    let log = w.log();
    let numbers: Vec<&str> = log.lines().map(|l| l.split('\t').next().unwrap()).collect();
    assert_eq!(numbers, ["1", "2", "3"], "{log}");
    for line in log.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        assert!(moai_cli::state_root::utc_stamp(fields[1]), "{line}");
        // REQ-7: the line names its version after the three fields.
        assert_eq!(fields.len(), 4, "{line}");
        assert_eq!(fields[3], format!("4.{}.0", this_week()), "{line}");
    }
}
/// SPEC-20261212-dev-build-version REQ-5: the floor is the highest installed build of the SAME
/// version, in either dev form; a folder of another serial, week or head does not count.
#[test]
fn the_first_number_starts_above_the_highest_installed_build_of_its_version() {
    let w = world();
    let yw = this_week();
    w.install(&format!("4.{yw}.0-dev+60"));
    w.install(&format!("4.{yw}.0-dev+x"));
    w.install(&format!("4.{yw}.1-dev+900"));
    w.install(&format!("5.{yw}.0-dev+900"));
    w.install(&format!("4.{}.0-dev+800", yw - 1));
    w.install(&format!("4.{yw}.0"));
    w.install("notes");
    assert_eq!(build(&w.run("next")), 61);
    assert_eq!(build(&w.run("next")), 62);
    // An installed folder that appears later raises the floor, and a number never goes back.
    w.install(&format!("4.{yw}.0-dev+70"));
    assert_eq!(build(&w.run("next")), 71);
}

/// The earlier folder form `<head>.<yearweek>.<build>-dev` is a build of serial 0 of its week.
#[test]
fn the_first_number_continues_above_a_folder_of_the_earlier_dev_form() {
    let w = world();
    let yw = this_week();
    w.install(&format!("4.{yw}.36-dev"));
    assert_eq!(build(&w.run("next")), 37);
    w.install(&format!("4.{yw}.90-dev"));
    assert_eq!(build(&w.run("next")), 91);
}

/// REQ-3: the serial is one above the highest tag of the head and week on `origin`.
#[test]
fn the_serial_is_one_above_the_highest_release_tag_of_the_week() {
    let w = world();
    let yw = this_week();
    let r = result(&w.run("next"));
    assert_eq!(r["serial"], json!(0), "{r}");
    w.release(0);
    let r = result(&w.run("next"));
    assert_eq!(r["serial"], json!(1), "{r}");
    assert_eq!(r["version"], json!(format!("4.{yw}.1-dev+1")), "{r}");
    assert_eq!(
        env_without_clock(&r),
        "MOAI_LOCAL_BUILD=1 MOAI_DEV_SERIAL=1",
        "{r}"
    );
    w.release(2);
    let r = result(&w.run("next"));
    assert_eq!(r["serial"], json!(3), "{r}");
    assert_eq!(r["version"], json!(format!("4.{yw}.3-dev+1")), "{r}");
}

/// Only the tags of the same head and week count.
#[test]
fn tags_of_another_head_or_week_or_family_do_not_count() {
    let w = world();
    let yw = this_week();
    w.tag(&format!("moai-adk-v5.{yw}.4"));
    w.tag(&format!("moai-adk-v4.{}.7", yw - 1));
    w.tag(&format!("moai-adk-v44.{yw}.6"));
    w.tag("v4.0.0");
    w.tag("candidate-4");
    let r = result(&w.run("next"));
    assert_eq!(r["serial"], json!(0), "{r}");
    assert_eq!(r["build"], json!(1), "{r}");
}

/// The build number counts from 1 for each version: a new tag changes the serial and the count
/// restarts; the numbers of the old version stay in the record.
#[test]
fn the_build_number_restarts_at_one_when_the_serial_changes() {
    let w = world();
    let yw = this_week();
    w.release(0);
    assert_eq!(build(&w.run("next")), 1);
    assert_eq!(build(&w.run("next")), 2);
    assert_eq!(build(&w.run("next")), 3);
    w.release(1);
    let r = result(&w.run("next"));
    assert_eq!(r["build"], json!(1), "{r}");
    assert_eq!(r["serial"], json!(2), "{r}");
    assert_eq!(r["version"], json!(format!("4.{yw}.2-dev+1")), "{r}");
    assert_eq!(build(&w.run("next")), 2);
    let log = w.log();
    let rows: Vec<(String, String)> = log
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f[0].to_string(), f[3].to_string())
        })
        .collect();
    let one = format!("4.{yw}.1");
    let two = format!("4.{yw}.2");
    let want: Vec<(String, String)> = [
        ("1", &one),
        ("2", &one),
        ("3", &one),
        ("1", &two),
        ("2", &two),
    ]
    .iter()
    .map(|(n, v)| (n.to_string(), v.to_string()))
    .collect();
    assert_eq!(rows, want, "{log}");
}

/// A new ISO week names another version, so its count starts at 1 whatever the week before gave.
#[test]
fn the_build_number_restarts_at_one_in_a_new_week() {
    let w = world();
    w.release(0);
    assert_eq!(build(&w.run("next")), 1);
    assert_eq!(build(&w.run("next")), 2);
    // 2027-01-04 12:00 UTC is Monday of ISO week 2701, which has no tag.
    let r =
        moai_cli::build_number::next_at(&w.project, w.home.path(), None, 1_799_064_000).unwrap();
    assert_eq!(r["build"], json!(1), "{r}");
    assert_eq!(r["serial"], json!(0), "{r}");
    assert_eq!(r["version"], json!("4.2701.0-dev+1"), "{r}");
    assert_eq!(
        r["env"],
        json!("MOAI_LOCAL_BUILD=1 MOAI_DEV_SERIAL=0 SOURCE_DATE_EPOCH=1799064000"),
        "{r}"
    );
    let log = w.log();
    assert!(log.trim_end().ends_with("\t4.2701.0"), "{log}");
}

/// SPEC-20261212-review-followups REQ-3: the answer names the clock the version was read at, and
/// that clock is in the week the version names, so a build that starts after midnight of the
/// week's last day still builds the version that was handed out. 2027-01-03 23:59:59 UTC is the
/// last second of ISO week 2653; 2027-01-04 00:00:00 UTC is week 2701.
#[test]
fn the_env_names_the_clock_so_a_later_build_keeps_the_week_of_its_serial() {
    let w = world();
    let last_second = 1_799_020_799_i64;
    let r = moai_cli::build_number::next_at(&w.project, w.home.path(), None, last_second).unwrap();
    assert_eq!(r["version"], json!("4.2653.0-dev+1"), "{r}");
    assert_eq!(
        r["env"],
        json!("MOAI_LOCAL_BUILD=1 MOAI_DEV_SERIAL=0 SOURCE_DATE_EPOCH=1799020799"),
        "{r}"
    );
    // The week of the clock in the answer is the week of the version, and one second later is
    // another week: a build that read its own clock then would not match its serial.
    let week_of = |secs: i64| {
        let (y, m, d) = moai_cli::headver::civil_from_days(secs.div_euclid(86_400));
        moai_cli::headver::yearweek(y, m, d)
    };
    assert_eq!(week_of(last_second), 2653);
    assert_eq!(week_of(last_second + 1), 2701);
}

/// REQ-7, REQ-8: a record of the earlier form (three fields) still reads and counts for no
/// version, so the first number of a version is 1.
#[test]
fn an_earlier_record_still_reads_and_counts_for_no_version() {
    let w = world();
    let earlier = "1\t20261125T000000Z\t-\n2\t20261125T000100Z\t-\n9\t20261125T000200Z\t-\n";
    fs::write(w.state.join(LOG), earlier).unwrap();
    assert_eq!(build(&w.run("next")), 1);
    assert_eq!(build(&w.run("next")), 2);
    let log = w.log();
    assert!(
        log.starts_with(earlier),
        "the earlier lines changed:\n{log}"
    );
    assert_eq!(log.lines().count(), 5, "{log}");
}

/// REQ-4: when the remote tags cannot be read, nothing is recorded and no number is given.
#[test]
fn a_project_without_an_origin_gets_no_number_and_a_reason() {
    let w = world();
    git_ok(&w.project, &["remote", "remove", "origin"]);
    let before = w.home.snapshot();
    let message = refused(&w.run("next"));
    assert!(
        message.contains("remote tags could not be read"),
        "{message}"
    );
    assert_eq!(w.log(), "", "a refused run recorded a number");
    assert_home_unchanged(&w, &before, "a refused run changed the HOME");
    let message = refused(&w.run("show"));
    assert!(
        message.contains("remote tags could not be read"),
        "{message}"
    );
}

#[test]
fn a_remote_that_cannot_be_reached_gets_no_number_and_a_reason() {
    let w = world();
    // The repository `origin` points at is gone.
    fs::remove_dir_all(&w.origin).unwrap();
    let message = refused(&w.run("next"));
    assert!(
        message.contains("remote tags could not be read"),
        "{message}"
    );
    assert_eq!(w.log(), "");
}

/// A tag of the week with another shape stops the read (the release plan stops on it too).
#[test]
fn a_tag_of_the_week_with_another_shape_gets_no_number_and_names_the_tag() {
    for odd in ["01", "x", "1-rc1"] {
        let w = world();
        w.release(0);
        let tag = format!("moai-adk-v4.{}.{odd}", this_week());
        w.tag(&tag);
        let message = refused(&w.run("next"));
        assert!(message.contains(&tag), "{odd}: {message}");
        assert_eq!(w.log(), "", "{odd}: a number was recorded");
    }
}

/// SPEC-20261212-review-followups REQ-2: a remote tag name that is not UTF-8 text is an answer
/// that cannot be read, not an answer with no tags: `next` and `show` refuse, name why, and
/// record nothing. The name is written into the bare remote's `packed-refs` as raw bytes, which
/// needs no file of that name (a macOS file system refuses such a name).
#[test]
fn a_tag_name_that_is_not_utf8_gets_no_number_and_a_reason() {
    let w = world();
    w.release(0);
    let sha = common::git::git(&w.project, &["rev-parse", "HEAD"]);
    let mut packed = format!("{sha} refs/tags/moai-adk-v4.{}.", this_week()).into_bytes();
    packed.extend_from_slice(&[0xff, b'\n']);
    fs::write(w.origin.join("packed-refs"), packed).unwrap();
    for action in ["next", "show"] {
        let message = refused(&w.run(action));
        assert!(
            message.contains("the remote tags could not be read") && message.contains("not UTF-8"),
            "{action}: {message}"
        );
        assert_eq!(w.log(), "", "{action}: a number was recorded");
    }
}

/// A read that runs past its limit is stopped and refused. The remote's upload-pack command is a
/// sleep, so `git ls-remote` waits; the limit is one second.
#[cfg(unix)]
#[test]
fn a_read_that_runs_past_the_limit_gets_no_number() {
    let w = world();
    git_ok(
        &w.project,
        &["config", "remote.origin.uploadpack", "sleep 8 #"],
    );
    let started = std::time::Instant::now();
    let out = w
        .home
        .command(&[
            "build-number",
            "next",
            "--project",
            w.project.to_str().unwrap(),
        ])
        .env("MOAI_BUILD_NUMBER_REMOTE_SECS", "1")
        .output()
        .expect("run moai");
    let message = refused(&out);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(7),
        "the read was not stopped at its limit: {:?}",
        started.elapsed()
    );
    assert!(message.contains("no answer within 1 seconds"), "{message}");
    assert_eq!(w.log(), "");
}

#[test]
fn a_remote_wait_that_is_not_a_number_of_seconds_is_refused() {
    let w = world();
    for bad in ["0", "121", "x", "01", "1.5"] {
        let out = w
            .home
            .command(&[
                "build-number",
                "next",
                "--project",
                w.project.to_str().unwrap(),
            ])
            .env("MOAI_BUILD_NUMBER_REMOTE_SECS", bad)
            .output()
            .expect("run moai");
        let message = refused(&out);
        assert!(
            message.contains("MOAI_BUILD_NUMBER_REMOTE_SECS"),
            "{bad}: {message}"
        );
        assert_eq!(w.log(), "", "{bad}");
    }
}

/// REQ-10: `show` reads the tags like `next`, answers the version and serial and writes nothing.
#[test]
fn show_answers_the_version_and_the_serial_and_writes_nothing() {
    let w = world();
    let yw = this_week();
    w.release(0);
    let before = w.home.snapshot();
    let r = result(&w.run("show"));
    assert_eq!(r["serial"], json!(1), "{r}");
    assert_eq!(r["next"], json!(1), "{r}");
    assert_eq!(r["version"], json!(format!("4.{yw}.1-dev+1")), "{r}");
    assert_eq!(r["last"], Value::Null, "{r}");
    assert_home_unchanged(&w, &before, "show changed the HOME");
    assert_eq!(build(&w.run("next")), 1);
    assert_eq!(build(&w.run("next")), 2);
    let r = result(&w.run("show"));
    assert_eq!(r["last"]["build"], json!(2), "{r}");
    assert_eq!(r["next"], json!(3), "{r}");
    assert_eq!(r["version"], json!(format!("4.{yw}.1-dev+3")), "{r}");
}

#[test]
fn a_record_that_is_not_whole_numbers_is_refused_and_left_as_it_is() {
    for (bad, why) in [
        ("garbage\n", "not a record line"),
        ("1\t20261125T000000Z\t-\n3", "a torn last line"),
        (
            "1\t20261125T000000Z\t-",
            "a whole last line without its line break",
        ),
        (
            "2\t20261125T000000Z\t-\n1\t20261125T000001Z\t-\n",
            "a number that goes down",
        ),
        ("0\t20261125T000000Z\t-\n", "zero"),
        ("01\t20261125T000000Z\t-\n", "a leading zero"),
        ("1\tyesterday\t-\n", "a time that is no UTC stamp"),
    ] {
        let w = world();
        fs::write(w.state.join(LOG), bad).unwrap();
        let message = refused(&w.run("next"));
        assert!(message.contains(LOG), "{why}: {message}");
        assert_eq!(w.log(), bad, "{why}: the record changed");
        let message = refused(&w.run("show"));
        assert!(message.contains(LOG), "{why}: {message}");
        assert_eq!(w.log(), bad, "{why}: show changed the record");
    }
}

#[test]
fn a_project_without_a_head_file_or_without_its_state_folder_is_refused() {
    let w = world();
    fs::remove_file(w.project.join("HEADVER")).unwrap();
    let message = refused(&w.run("next"));
    assert!(message.contains("HEADVER"), "{message}");
    assert_eq!(w.log(), "");

    let w = world();
    fs::remove_dir_all(&w.state).unwrap();
    let message = refused(&w.run("next"));
    assert!(message.contains("register"), "{message}");
    assert!(!w.state.exists(), "the command created the state folder");
}

#[cfg(unix)]
#[test]
fn a_state_folder_that_is_a_link_is_refused() {
    let w = world();
    let elsewhere = w.home.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::remove_dir_all(&w.state).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &w.state).unwrap();
    let message = refused(&w.run("next"));
    assert!(message.contains("link"), "{message}");
    assert!(
        !elsewhere.join(LOG).exists(),
        "the record was written through the link"
    );
}

#[test]
fn show_writes_nothing() {
    let w = world();
    let before = w.home.snapshot();
    let r = result(&w.run("show"));
    assert_eq!(r["last"], Value::Null, "{r}");
    assert_eq!(r["next"], json!(1), "{r}");
    assert_home_unchanged(&w, &before, "show changed the HOME");

    assert_eq!(build(&w.run("next")), 1);
    assert_eq!(build(&w.run("next")), 2);
    let before = w.home.snapshot();
    let r = result(&w.run("show"));
    assert_eq!(r["last"]["build"], json!(2), "{r}");
    assert_eq!(r["next"], json!(3), "{r}");
    assert_home_unchanged(&w, &before, "show changed the HOME");
}

#[test]
fn concurrent_runs_get_different_numbers() {
    let w = world();
    let children: Vec<_> = (0..8)
        .map(|_| {
            w.home
                .command(&[
                    "build-number",
                    "next",
                    "--project",
                    w.project.to_str().unwrap(),
                ])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("spawn moai")
        })
        .collect();
    let mut numbers: Vec<u64> = children
        .into_iter()
        .map(|c| build(&c.wait_with_output().expect("wait")))
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (1..=8).collect::<Vec<u64>>());
    let recorded: Vec<String> = w
        .log()
        .lines()
        .map(|l| l.split('\t').next().unwrap().to_string())
        .collect();
    assert_eq!(recorded, ["1", "2", "3", "4", "5", "6", "7", "8"]);
}

#[test]
fn the_record_names_the_session_that_asked() {
    let w = world();
    let id = "428e8b95-c84b-44e2-8496-8c71d0864a2b";
    let out = w
        .home
        .command(&[
            "build-number",
            "next",
            "--project",
            w.project.to_str().unwrap(),
        ])
        .env("CLAUDE_CODE_SESSION_ID", id)
        .output()
        .expect("run moai");
    assert_eq!(build(&out), 1);
    // The session is the third field; the version follows it.
    let session_of = |log: &str, line: usize| {
        log.lines()
            .nth(line)
            .unwrap()
            .split('\t')
            .nth(2)
            .unwrap()
            .to_string()
    };
    assert_eq!(session_of(&w.log(), 0), id, "{}", w.log());
    // Without a session id the record keeps a dash, and the number is still handed out.
    assert_eq!(build(&w.run("next")), 2);
    assert_eq!(session_of(&w.log(), 1), "-", "{}", w.log());
}

#[test]
fn the_record_file_is_private_to_its_owner() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let w = world();
        assert_eq!(build(&w.run("next")), 1);
        let mode = fs::metadata(Path::new(&w.state).join(LOG))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}
