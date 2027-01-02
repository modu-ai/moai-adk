//! SPEC-20261125-headver-weekly-release AC-3 and AC-4: the release workflow names a release
//! `release/v{head}.{yearweek}.{n}`; `{yearweek}` is the ISO week of the push's own UTC date
//! (SPEC-20261208-headver-build-week AC-2 and AC-5, which replaces the earlier next-Monday week).
//! These tests take the plan script and the verify script out
//! of `.github/workflows/release.yml` and run them in temporary git repositories and folders
//! with a fixed clock, so the real HOME, the network and the real repository are never touched.
//! The week arithmetic of the plan script (plain integer math, because the date commands of
//! Linux and macOS differ) is checked against `headver::yearweek` over a table of days.

#![cfg(unix)]

use crate::common::CleanEnv;
use crate::github_yaml_read::{read, Yaml};
use moai_cli::headver;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
};
use tempfile::TempDir;

/// A file of this repository, read when the test runs (not `include_str!`, which the scan tables
/// would ask to list).
fn repo_text(relative: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relative))
        .unwrap_or_else(|e| panic!("{relative}: {e}"))
}

static WORKFLOW: LazyLock<String> = LazyLock::new(|| repo_text(".github/workflows/release.yml"));
/// The build set `release.yml` calls (SPEC-20261217-release-rehearsal): the binary build and the
/// jobs that read its binary, which the rehearsal calls too.
static BUILD: LazyLock<String> = LazyLock::new(|| repo_text(".github/workflows/release-build.yml"));
/// The reusable workflow the release workflow calls for its checks; the release workflow pins
/// every action to the same commit it pins.
static CANDIDATE_TARGET: LazyLock<String> =
    LazyLock::new(|| repo_text(".github/workflows/candidate-target.yml"));
/// The two artifact actions of the v3 archives and the commits their tags name (read with
/// `gh api` on 2026-12-07: upload-artifact v7.0.2, download-artifact v8.0.2).
const ARTIFACT_PINS: [(&str, &str); 2] = [
    (
        "actions/upload-artifact",
        "cf430e030ddbb5b0abf93d22962f4752f3646cd9",
    ),
    (
        "actions/download-artifact",
        "9000827ccba6bdab643e8b6fd33ac0654aef8333",
    ),
];
/// The Node action of the docs-only release's `docs-site` job (SPEC-20261212-release-ci-time) and
/// the commit its tag `v7.2.0` names (read with `gh api repos/actions/setup-node/git/ref/tags/v7.2.0`
/// on 2026-12-12). The other workflows do not use it, so this file pins it on its own.
const NODE_PIN: (&str, &str) = (
    "actions/setup-node",
    "8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce",
);
const NUMBER_STEP: &str = "Number the release";
const VERIFY_STEP: &str = "Binaries, tag and release note agree";

/// The `run: |` script of the step named `step` in `release.yml`, without its indentation.
fn step_script(step: &str) -> String {
    step_script_in(&WORKFLOW, step)
}

/// The `run: |` script of the step named `step` in `text`, without its indentation.
fn step_script_in(text: &str, step: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let header = format!("- name: {step}");
    let start = lines
        .iter()
        .position(|l| l.trim() == header)
        .unwrap_or_else(|| panic!("no step {step:?}"));
    let run = (start..lines.len())
        .find(|&i| lines[i].trim() == "run: |")
        .unwrap_or_else(|| panic!("step {step:?} has no run block"));
    script_at(&lines, run)
}

/// The block that follows the `run: |` line at index `run`.
fn script_at(lines: &[&str], run: usize) -> String {
    let first = lines[run + 1];
    let indent = first.len() - first.trim_start().len();
    let mut out = String::new();
    for line in &lines[run + 1..] {
        if line.trim().is_empty() {
            out.push('\n');
            continue;
        }
        if line.len() - line.trim_start().len() < indent {
            break;
        }
        out.push_str(&line[indent..]);
        out.push('\n');
    }
    out
}

/// Every `run: |` script of `release.yml` and of the build set it calls.
fn all_scripts() -> Vec<String> {
    let mut scripts = scripts_of(&WORKFLOW);
    scripts.extend(scripts_of(&BUILD));
    scripts
}

/// Every `run: |` script of one workflow text.
fn scripts_of(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    (0..lines.len())
        .filter(|&i| lines[i].trim() == "run: |")
        .map(|i| script_at(&lines, i))
        .collect()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = crate::common::git::command()
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

struct Repo {
    _tmp: TempDir,
    dir: PathBuf,
    /// The one commit; the remote NeXT branch points at it.
    sha: String,
}

/// A repository with one commit holding `HEADVER` (when given) and a remote NeXT branch at it.
fn repo(head_text: Option<&str>) -> Repo {
    let tmp = TempDir::new().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap().join("clone");
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "work"]);
    fs::write(dir.join("file.txt"), "x\n").unwrap();
    if let Some(text) = head_text {
        fs::write(dir.join("HEADVER"), text).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    let sha = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["update-ref", "refs/remotes/origin/NeXT", &sha]);
    Repo {
        _tmp: tmp,
        dir,
        sha,
    }
}

/// Days since 1970-01-01 of a Gregorian date (written here, apart from the library's copy).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Seconds since the epoch of a UTC date at noon.
fn noon(y: i64, m: i64, d: i64) -> i64 {
    days(y, m, d) * 86_400 + 12 * 3600
}

/// The yearweek of the UTC date of `epoch`, by the library's ISO week code.
fn library_yearweek(epoch: i64) -> String {
    let (y, m, d) = headver::civil_from_days(epoch.div_euclid(86_400));
    format!("{:04}", headver::yearweek(y, m, d))
}

struct Run {
    ok: bool,
    stderr: String,
    outputs: HashMap<String, String>,
}

/// Runs the plan script as GitHub does (`bash -eo pipefail`), in `repo`, with a fixed clock.
fn plan(repo: &Repo, branch: &str, pushed: &str, epoch: i64) -> Run {
    plan_with(repo, branch, pushed, Some(epoch), &[])
}

/// `epoch` of `None` leaves `SOURCE_DATE_EPOCH` unset, so the script reads the clock itself.
fn plan_with(
    repo: &Repo,
    branch: &str,
    pushed: &str,
    epoch: Option<i64>,
    extra: &[(&str, &str)],
) -> Run {
    let work = repo.dir.parent().unwrap();
    let script = work.join("plan.sh");
    fs::write(&script, step_script(NUMBER_STEP)).unwrap();
    let out_file = work.join("github_output");
    let _ = fs::remove_file(&out_file);
    fs::write(&out_file, "").unwrap();
    let mut cmd = Command::new("bash");
    cmd.args(["-eo", "pipefail"])
        .arg(&script)
        .current_dir(&repo.dir)
        .clean_env()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("HOME", work)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("REF_NAME", branch)
        .env("PUSHED", pushed)
        .env("GITHUB_OUTPUT", &out_file);
    if let Some(epoch) = epoch {
        cmd.env("SOURCE_DATE_EPOCH", epoch.to_string());
    }
    for (k, v) in extra {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    let outputs = fs::read_to_string(&out_file)
        .unwrap()
        .lines()
        .filter_map(|l| {
            l.split_once('=')
                .map(|(k, v)| (k.to_string(), v.to_string()))
        })
        .collect();
    Run {
        ok: out.status.success(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        outputs,
    }
}

/// REQ-5 and REQ-6: the first release of a head and week is serial 0, the next one is 1, and the
/// week is the one of the push's own date.
#[test]
fn a_push_names_its_own_week_with_serial_zero() {
    // Tuesday 2026-12-08 is in ISO week 2650.
    let tuesday = repo(Some("4\n"));
    let run = plan(
        &tuesday,
        "release/v4.2650.0",
        &tuesday.sha,
        noon(2026, 12, 8),
    );
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(run.outputs["tag"], "moai-adk-v4.2650.0");
    git(&tuesday.dir, &["tag", "moai-adk-v4.2650.0"]);
    let second = plan(
        &tuesday,
        "release/v4.2650.1",
        &tuesday.sha,
        noon(2026, 12, 8),
    );
    assert!(second.ok, "{}", second.stderr);
    assert_eq!(second.outputs["version"], "4.2650.1");

    let r = repo(Some("4\n"));
    // Wednesday 2026-12-02 is in ISO week 2649.
    let run = plan(&r, "release/v4.2649.0", &r.sha, noon(2026, 12, 2));
    assert!(run.ok, "{}", run.stderr);
    for (key, want) in [
        ("version", "4.2649.0"),
        ("tag", "moai-adk-v4.2649.0"),
        ("head", "4"),
        ("yearweek", "2649"),
        ("serial", "0"),
    ] {
        assert_eq!(run.outputs[key], want, "{key}: {:?}", run.outputs);
    }
    assert_eq!(run.outputs["sha"], r.sha);
    assert_eq!(run.outputs["epoch"], noon(2026, 12, 2).to_string());
    // There is no pre-release mark any more: the plan writes no such output.
    assert!(!run.outputs.contains_key("prerelease"), "{:?}", run.outputs);
    // The head comes from HEADVER: a repository at head 12 plans 12.2649.0.
    let twelve = repo(Some("12\n"));
    let run = plan(
        &twelve,
        "release/v12.2649.0",
        &twelve.sha,
        noon(2026, 12, 2),
    );
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(run.outputs["version"], "12.2649.0");
}

/// REQ-5 and the year boundary of the SPEC: the week and its year are the ISO ones of the push's
/// date. Literals: Monday 2026-12-28 and Sunday 2027-01-03 are in 2653, Monday 2027-01-04 in 2701.
#[test]
fn the_release_week_follows_the_iso_week_year_at_a_year_boundary() {
    let r = repo(Some("4\n"));
    for (y, m, d, week) in [
        (2026, 12, 24, "2652"), // Thursday
        (2026, 12, 27, "2652"), // Sunday
        (2026, 12, 28, "2653"), // Monday: a push on a Monday names the week it opens
        (2026, 12, 30, "2653"),
        (2027, 1, 3, "2653"), // Sunday: still the 53rd week of 2026
        (2027, 1, 4, "2701"),
        (2025, 12, 22, "2552"),
        (2025, 12, 29, "2601"), // already ISO week 1 of 2026
        (2026, 11, 29, "2648"), // Sunday
        (2026, 11, 30, "2649"), // Monday
    ] {
        let name = format!("release/v4.{week}.0");
        let run = plan(&r, &name, &r.sha, noon(y, m, d));
        assert!(run.ok, "{y}-{m}-{d} {name}: {}", run.stderr);
        assert_eq!(run.outputs["yearweek"], week, "{y}-{m}-{d}");
        // The week before and after are refused: the name must spell the computed week.
        let wrong: u32 = week.parse::<u32>().unwrap() + 1;
        let run = plan(&r, &format!("release/v4.{wrong}.0"), &r.sha, noon(y, m, d));
        assert!(!run.ok, "{y}-{m}-{d} accepted week {wrong}");
        assert!(
            run.stderr.contains(&format!("4.{week}.0")),
            "{}",
            run.stderr
        );
    }
}

/// AC-3: the script's integer arithmetic and the library's ISO week code agree on the days around
/// every year boundary of a long span (53-week years included) and on a sample of ordinary days.
#[test]
fn the_script_agrees_with_headver_yearweek_over_a_table_of_days() {
    assert_eq!(days(2026, 11, 17) * 86_400, 1_794_873_600);
    assert_eq!(days(2027, 1, 4) * 86_400, 1_799_020_800);
    let r = repo(Some("4\n"));
    let mut table: Vec<(i64, i64, i64)> = Vec::new();
    for (y, m, d, span) in [
        (2020, 12, 24, 20),
        (2025, 12, 20, 20),
        (2026, 12, 20, 25),
        (2027, 12, 25, 15),
        (2032, 12, 25, 15),
        (2099, 12, 24, 20),
    ] {
        for step in 0..span {
            let day = days(y, m, d) + step;
            let (yy, mm, dd) = headver::civil_from_days(day);
            table.push((yy, i64::from(mm), i64::from(dd)));
        }
    }
    for month in 1..=12 {
        for day in [1, 15, 28] {
            table.push((2026, month, day));
            table.push((2028, month, day));
        }
    }
    for (y, m, d) in table {
        let epoch = noon(y, m, d);
        let want = library_yearweek(epoch);
        let run = plan(&r, &format!("release/v4.{want}.0"), &r.sha, epoch);
        assert!(run.ok, "{y}-{m}-{d} want {want}: {}", run.stderr);
        assert_eq!(run.outputs["yearweek"], want, "{y}-{m}-{d}");
    }
}

/// REQ-5: the serial is the lowest one no tag of the same head and week uses; tags of another
/// head or week do not count, and a name that spells a used serial is refused.
#[test]
fn the_serial_is_the_lowest_one_no_tag_uses() {
    let r = repo(Some("4\n"));
    let clock = noon(2026, 12, 2);
    for tag in [
        "moai-adk-v4.2648.0",
        "moai-adk-v5.2649.0",
        "moai-adk-v4.2650.3",
    ] {
        git(&r.dir, &["tag", tag]);
    }
    // None of those is of head 4 and week 2649, so the serial is still 0.
    assert!(plan(&r, "release/v4.2649.0", &r.sha, clock).ok);
    git(&r.dir, &["tag", "moai-adk-v4.2649.0"]);
    let used = plan(&r, "release/v4.2649.0", &r.sha, clock);
    assert!(!used.ok, "a serial a tag uses is never reused");
    assert!(used.stderr.contains("4.2649.1"), "{}", used.stderr);
    let next = plan(&r, "release/v4.2649.1", &r.sha, clock);
    assert!(next.ok, "{}", next.stderr);
    assert_eq!(next.outputs["serial"], "1");
    assert_eq!(next.outputs["tag"], "moai-adk-v4.2649.1");
    // A gap does not matter: the next serial is one above the highest.
    git(&r.dir, &["tag", "moai-adk-v4.2649.5"]);
    let six = plan(&r, "release/v4.2649.6", &r.sha, clock);
    assert!(six.ok, "{}", six.stderr);
    assert!(!plan(&r, "release/v4.2649.1", &r.sha, clock).ok);
    assert!(!plan(&r, "release/v4.2649.2", &r.sha, clock).ok);
}

/// SPEC-20261208-headver-build-week REQ-14: `CLAUDE.md` states the development form, the release
/// week and the branch name of the SPEC in Flow 8 and in its HeadVer section.
#[test]
fn claude_md_states_the_build_week_rule_in_flow_8_and_the_headver_section() {
    let text = repo_text("CLAUDE.md");
    let flow = text
        .lines()
        .find(|l| l.starts_with("8. Release."))
        .expect("Flow 8 is one line that starts with `8. Release.`");
    let section = text
        .split_once("\n## Development build versions (HeadVer)\n")
        .expect("the HeadVer section")
        .1
        .split("\n## ")
        .next()
        .unwrap();
    for want in [
        "`release/v{head}.{yearweek}.{n}`",
        "ISO week of the push's UTC date",
        "starts at `.0`",
        "SPEC-20261208-headver-build-week",
    ] {
        assert!(flow.contains(want), "Flow 8 does not say {want:?}: {flow}");
    }
    for want in [
        "`{head}.{yearweek}.{serial}-dev.{build}`",
        "`release/v{head}.{yearweek}.{n}`",
        "ISO week of the push's UTC date",
        "starts at `.0`",
        "SPEC-20261208-headver-build-week",
        // SPEC-20261212-dev-build-version REQ-13: the serial is the next release number, the
        // build counts from 1 for each version, and both variables ride together.
        "SPEC-20261212-dev-build-version",
        "next release number",
        "`moai-adk-v{head}.{yearweek}.*`",
        "restarts at 1 for each version",
        "`MOAI_LOCAL_BUILD=<build> MOAI_DEV_SERIAL=<serial>`",
        "`moai build-number next`",
    ] {
        assert!(
            section.contains(want),
            "the HeadVer section does not say {want:?}: {section}"
        );
    }
    // The old form with a fixed 0 and the counter that never restarts are no longer the rule.
    assert!(!section.contains("`{head}.{yearweek}.0-dev.{build}`"));
    assert!(!section.contains("-dev+"));
    assert!(!section.contains("never restarts"));
    assert!(!text.to_lowercase().contains("next monday"));
}

/// REQ-5: tags of another family, or of another shape of name that merely contains the prefix,
/// never block the plan.
#[test]
fn tags_of_other_families_do_not_block_the_plan() {
    let r = repo(Some("4\n"));
    for tag in [
        "moai-adk-v4.2640.6",
        "v3.1.3",
        "go-v1.2.3",
        "moai-cli-v2026.11.0-rc.1",
        "xmoai-adk-v4.2649.50",
    ] {
        git(&r.dir, &["tag", tag]);
    }
    let run = plan(&r, "release/v4.2649.0", &r.sha, noon(2026, 12, 2));
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(run.outputs["tag"], "moai-adk-v4.2649.0");
}

/// Without `SOURCE_DATE_EPOCH` the script reads the clock itself, once, and passes that reading
/// on as `epoch`. The week is computed from the reading taken before the run; a run that crosses
/// a Monday midnight is skipped so the test never depends on the wall clock's luck.
#[test]
fn without_a_given_epoch_the_clock_is_read_once() {
    let r = repo(Some("4\n"));
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    };
    let before = now();
    let week = library_yearweek(before);
    let run = plan_with(&r, &format!("release/v4.{week}.0"), &r.sha, None, &[]);
    let after = now();
    if library_yearweek(after) != week {
        return;
    }
    assert!(run.ok, "{}", run.stderr);
    let epoch: i64 = run.outputs["epoch"].parse().unwrap();
    assert!(
        before <= epoch && epoch <= after,
        "{epoch} not in {before}..{after}"
    );
    assert_eq!(run.outputs["yearweek"], week);
}

/// REQ-5: a tag of the same head and week with a shape the plan does not read stops it.
#[test]
fn a_malformed_tag_of_the_same_week_stops_the_plan() {
    for bad in [
        "moai-adk-v4.2649.01",
        "moai-adk-v4.2649.x",
        "moai-adk-v4.2649.4294967296",
    ] {
        let r = repo(Some("4\n"));
        git(&r.dir, &["tag", bad]);
        let run = plan(&r, "release/v4.2649.0", &r.sha, noon(2026, 12, 2));
        assert!(!run.ok, "{bad} was skipped");
        assert!(run.stderr.contains(bad), "{bad}: {}", run.stderr);
    }
}

/// REQ-6: a head, week or serial that is not the computed one is refused, and the refusal names
/// the version the release should have.
#[test]
fn a_name_that_spells_another_version_is_refused() {
    let r = repo(Some("4\n"));
    let clock = noon(2026, 12, 2);
    for name in [
        "release/v5.2649.0", // head is not the HEADVER head
        "release/v3.2649.0",
        "release/v4.2648.0", // the week before
        "release/v4.2650.0", // the next Monday's week, the earlier rule
        "release/v4.2649.1", // a serial no tag precedes
    ] {
        let run = plan(&r, name, &r.sha, clock);
        assert!(!run.ok, "{name} was accepted");
        assert!(
            run.stderr
                .contains("the version of this release is 4.2649.0"),
            "{name}: {}",
            run.stderr
        );
        assert!(
            run.outputs.is_empty(),
            "{name} wrote outputs: {:?}",
            run.outputs
        );
    }
}

/// The release candidate form `release/rc/v{head}.{yearweek}.{n}` is gone: the plan refuses it at
/// the shape check, even when it spells the very version the release should have, and names the
/// one shape that is left.
#[test]
fn a_release_candidate_branch_is_refused() {
    let r = repo(Some("4\n"));
    let clock = noon(2026, 12, 2);
    // The same name without `rc/` is accepted at this clock, so only the shape differs.
    assert!(plan(&r, "release/v4.2649.0", &r.sha, clock).ok);
    for name in ["release/rc/v4.2649.0", "release/rc/v4.2650.0"] {
        let run = plan(&r, name, &r.sha, clock);
        assert!(!run.ok, "{name} was accepted");
        assert!(
            run.stderr
                .contains("the branch must be release/v{head}.{yearweek}.{n}"),
            "{name}: {}",
            run.stderr
        );
        assert!(
            run.outputs.is_empty(),
            "{name} wrote outputs: {:?}",
            run.outputs
        );
    }
}

/// REQ-6: the earlier `release/<40 hex>` shape and every other shape is refused.
#[test]
fn the_earlier_and_other_shapes_are_refused() {
    let r = repo(Some("4\n"));
    let clock = noon(2026, 12, 2);
    let hex = r.sha.clone();
    let mut names = vec![
        format!("release/{hex}"),
        format!("release/rc/{hex}"),
        format!("release/v{hex}"),
    ];
    for name in [
        "release/v4.2649",
        "release/v4.2649.0.1",
        "release/v4.649.0",
        "release/v4.26490.0",
        "release/v04.2649.0",
        "release/v10000.2649.0",
        "release/v4.2649.00",
        "release/v4.2649.01",
        "release/v4.2649.-1",
        "release/v4.2649.0-dev",
        "release/v4.2649.0+meta",
        "release/V4.2649.0",
        "release/4.2649.0",
        "release/rc/4.2649.0",
        "release/rc/rc/v4.2649.0",
        "release/x/v4.2649.0",
        "release/v4.2649.0/x",
        "release//v4.2649.0",
        "release/v4.2649.4294967296",
        "release/v4.2649.99999999999",
        "release/",
        "release",
        "main",
        "",
    ] {
        names.push(name.to_string());
    }
    for name in names {
        let run = plan(&r, &name, &r.sha, clock);
        assert!(!run.ok, "{name:?} was accepted");
        assert!(run.outputs.is_empty(), "{name:?} wrote outputs");
    }
}

/// REQ-7: the pushed commit must be on the remote NeXT branch, and the branch must be there.
#[test]
fn a_commit_outside_the_remote_next_branch_is_refused() {
    let r = repo(Some("4\n"));
    let clock = noon(2026, 12, 2);
    let first = r.sha.clone();
    fs::write(r.dir.join("more.txt"), "y\n").unwrap();
    git(&r.dir, &["add", "-A"]);
    git(&r.dir, &["commit", "-q", "-m", "two"]);
    let second = git(&r.dir, &["rev-parse", "HEAD"]);
    // NeXT is at the first commit: the second is not on it.
    let outside = plan(&r, "release/v4.2649.0", &second, clock);
    assert!(!outside.ok);
    assert!(
        outside.stderr.contains("is not on the remote NeXT branch"),
        "{}",
        outside.stderr
    );
    // The first commit is on NeXT.
    assert!(plan(&r, "release/v4.2649.0", &first, clock).ok);
    // Once NeXT holds the second commit, both are on it.
    git(&r.dir, &["update-ref", "refs/remotes/origin/NeXT", &second]);
    assert!(plan(&r, "release/v4.2649.0", &second, clock).ok);
    assert!(plan(&r, "release/v4.2649.0", &first, clock).ok);
    // No NeXT branch in the clone at all.
    git(&r.dir, &["update-ref", "-d", "refs/remotes/origin/NeXT"]);
    let missing = plan(&r, "release/v4.2649.0", &second, clock);
    assert!(!missing.ok);
    assert!(
        missing.stderr.contains("remote NeXT branch"),
        "{}",
        missing.stderr
    );
    // The branch name of the clone's local `work` branch does not stand in for it.
    let local = plan_with(
        &r,
        "release/v4.2649.0",
        &second,
        Some(clock),
        &[("NEXT_REF", "work")],
    );
    assert!(local.ok, "NEXT_REF is the test's seam: {}", local.stderr);
}

/// A pushed value that is not a full lowercase commit id is refused.
#[test]
fn a_pushed_commit_that_is_not_a_full_commit_id_is_refused() {
    let r = repo(Some("4\n"));
    let clock = noon(2026, 12, 2);
    let upper = r.sha.to_uppercase();
    for pushed in [&r.sha[..12], upper.as_str(), "", "HEAD"] {
        let run = plan(&r, "release/v4.2649.0", pushed, clock);
        assert!(!run.ok, "{pushed:?} was accepted");
    }
}

/// REQ-5: the head is the one line of HEADVER, 0 to 9999, no sign, no leading zero.
#[test]
fn the_head_file_must_hold_one_head() {
    let clock = noon(2026, 12, 2);
    for (text, name, ok) in [
        (Some("0\n"), "release/v0.2649.0", true),
        (Some("9999\r\n"), "release/v9999.2649.0", true),
        (Some("4"), "release/v4.2649.0", true),
        (Some("04\n"), "release/v4.2649.0", false),
        (Some("10000\n"), "release/v10000.2649.0", false),
        (Some("+4\n"), "release/v4.2649.0", false),
        (Some("4\n5\n"), "release/v4.2649.0", false),
        (Some(""), "release/v4.2649.0", false),
        (None, "release/v4.2649.0", false),
    ] {
        let r = repo(text);
        let run = plan(&r, name, &r.sha, clock);
        assert_eq!(run.ok, ok, "{text:?} {name}: {}", run.stderr);
    }
}

/// The legs of the build matrix as `(target, binary file name, binary dir under target/)`:
/// the binary is `moai` on Linux and macOS and `moai.exe` on Windows; the Linux leg builds
/// for `x86_64-unknown-linux-gnu.2.17` (SPEC-20261217-linux-glibc-baseline), so its binary
/// lands under the triple's own folder and the other legs keep `release`.
const TARGETS: [(&str, &str, &str); 3] = [
    ("linux-x86_64", "moai", "x86_64-unknown-linux-gnu/release"),
    ("macos-arm64", "moai", "release"),
    ("windows-x86_64", "moai.exe", "release"),
];

/// A fake binary named `exe` that prints the given two `--version` lines, placed at
/// `target/<bin_dir>/`.
fn fake_binaries(dir: &Path, bin_dir: &str, exe: &str, first: &str, second: &str) {
    let bin = dir.join("target").join(bin_dir);
    fs::create_dir_all(&bin).unwrap();
    let path = bin.join(exe);
    fs::write(
        &path,
        format!("#!/bin/sh\nprintf '%s\\n' '{first}'\nprintf '%s\\n' '{second}'\n"),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

struct Verify {
    ok: bool,
    stderr: String,
    summary: String,
}

/// The matrix leg a verification runs for.
struct Leg<'a> {
    target: &'a str,
    exe: &'a str,
    bin_dir: &'a str,
}

fn verify(
    first: &str,
    second: &str,
    version: &str,
    serial: &str,
    tag: &str,
    branch: &str,
    target: (&str, &str, &str),
) -> Verify {
    let leg = Leg {
        target: target.0,
        exe: target.1,
        bin_dir: target.2,
    };
    verify_with(first, second, version, serial, tag, branch, &leg)
}

fn verify_with(
    first: &str,
    second: &str,
    version: &str,
    serial: &str,
    tag: &str,
    branch: &str,
    leg: &Leg,
) -> Verify {
    let tmp = TempDir::new().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    fake_binaries(&dir, leg.bin_dir, leg.exe, first, second);
    let script = dir.join("verify.sh");
    fs::write(&script, step_script_in(&BUILD, VERIFY_STEP)).unwrap();
    let summary = dir.join("summary.md");
    fs::write(&summary, "").unwrap();
    let out = Command::new("bash")
        .args(["-eo", "pipefail"])
        .arg(&script)
        .current_dir(&dir)
        .clean_env()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("VERSION", version)
        .env("SERIAL", serial)
        .env("TAG", tag)
        .env("SHA", "a".repeat(40))
        .env("KIND", "release")
        .env("REF_NAME", branch)
        .env("TARGET", leg.target)
        .env("EXE", leg.exe)
        .env("BIN_DIR", leg.bin_dir)
        .env("GITHUB_STEP_SUMMARY", &summary)
        .output()
        .unwrap();
    Verify {
        ok: out.status.success(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        summary: fs::read_to_string(&summary).unwrap(),
    }
}

const RELEASE_LINE: &str = "release build 0 (MOAI_RELEASE_VERSION), built 2026-11-25 UTC (ISO week 2026-W48), package 2026.11.0-rc.1";

/// REQ-8 and REQ-9: the build job writes the release note only when the binary and the tag spell
/// the version, on every target leg of the matrix (`moai` on Linux and macOS, `moai.exe` on
/// Windows).
#[test]
fn the_build_job_checks_both_lines_and_the_tag() {
    for target in TARGETS {
        build_job_checks_both_lines_and_the_tag_on(target);
    }
}

fn build_job_checks_both_lines_and_the_tag_on(target: (&str, &str, &str)) {
    let good = verify(
        "moai-cli 4.2649.0 (rust)",
        RELEASE_LINE,
        "4.2649.0",
        "0",
        "moai-adk-v4.2649.0",
        "release/v4.2649.0",
        target,
    );
    assert!(good.ok, "{target:?}: {}", good.stderr);
    for text in [
        format!("## Release note: moai-adk-v4.2649.0 ({})", target.0).as_str(),
        "- version: 4.2649.0",
        "- serial: 0",
    ] {
        assert!(good.summary.contains(text), "{text}: {}", good.summary);
    }
    // The note has no pre-release line any more.
    assert!(
        !good.summary.contains("pre-release"),
        "the note names a pre-release: {}",
        good.summary
    );
    // The first line of the binary may say `moai` instead of `moai-cli`.
    let moai = verify(
        "moai 4.2649.0 (rust)",
        RELEASE_LINE,
        "4.2649.0",
        "0",
        "moai-adk-v4.2649.0",
        "release/v4.2649.0",
        target,
    );
    assert!(moai.ok, "{target:?}: {}", moai.stderr);

    let bad: Vec<(&str, &str, &str, &str, &str, &str)> = vec![
        // The first line carries another version, a suffix, or the wrong generation mark.
        (
            "moai-cli 4.2649.1 (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0-dev (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (go)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        // The second line says another kind of build or another serial.
        (
            "moai-cli 4.2649.0 (rust)",
            "local build 5 (MOAI_LOCAL_BUILD), built 2026-11-25 UTC",
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            "CI build 0 (MOAI_BUILD_NUMBER), built 2026-11-25 UTC",
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            "unnumbered build (no MOAI_LOCAL_BUILD or MOAI_BUILD_NUMBER), built 2026-11-25 UTC",
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            "release build 1 (MOAI_RELEASE_VERSION), built 2026-11-25 UTC",
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            "",
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        // The tag, the serial or the branch does not spell the version.
        (
            "moai-cli 4.2649.0 (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.1",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-cli-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "1",
            "moai-adk-v4.2649.0",
            "release/v4.2649.0",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/v4.2649.1",
        ),
        (
            "moai-cli 4.2649.0 (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/4.2649.0",
        ),
        // The release candidate branch no longer passes, even when it spells the version.
        (
            "moai-cli 4.2649.0 (rust)",
            RELEASE_LINE,
            "4.2649.0",
            "0",
            "moai-adk-v4.2649.0",
            "release/rc/v4.2649.0",
        ),
    ];
    for (first, second, version, serial, tag, branch) in bad {
        let run = verify(first, second, version, serial, tag, branch, target);
        assert!(
            !run.ok,
            "{target:?}: {first:?} / {second:?} / {tag} / {serial} / {branch} passed"
        );
        assert!(
            !run.summary.contains("Release note"),
            "a failing check wrote the note: {}",
            run.summary
        );
    }
    // A missing binary fails.
    let tmp = TempDir::new().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    let script = dir.join("verify.sh");
    fs::write(&script, step_script_in(&BUILD, VERIFY_STEP)).unwrap();
    let out = Command::new("bash")
        .args(["-eo", "pipefail"])
        .arg(&script)
        .current_dir(&dir)
        .clean_env()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("VERSION", "4.2649.0")
        .env("SERIAL", "0")
        .env("TAG", "moai-adk-v4.2649.0")
        .env("SHA", "a".repeat(40))
        .env("KIND", "release")
        .env("REF_NAME", "release/v4.2649.0")
        .env("TARGET", target.0)
        .env("EXE", target.1)
        .env("GITHUB_STEP_SUMMARY", dir.join("summary.md"))
        .output()
        .unwrap();
    assert!(!out.status.success());
}

/// REQ-10: the workflow starts from a push to `release/**` only, holds a read-only token and no
/// secret, builds with the release version and no other build number, and writes nothing out.
#[test]
fn the_workflow_publishes_nothing() {
    let before_jobs = WORKFLOW.split("\njobs:").next().unwrap();
    let triggers = before_jobs
        .split("\non:\n")
        .nth(1)
        .unwrap()
        .split("\npermissions:")
        .next()
        .unwrap();
    assert_eq!(
        triggers.trim_end(),
        "  push:\n    branches: ['release/**']",
        "only a push to a release branch starts it"
    );
    // The workflow without its comment lines: the rules below read code, not prose.
    let code: String = WORKFLOW
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    for text in [
        "workflow_dispatch",
        "pull_request",
        "schedule:",
        "concurrency",
    ] {
        assert!(!code.contains(text), "{text}");
    }
    // Every permissions block is `contents: read` and nothing else; the aggregate job holds an
    // empty token (`permissions: {}`).
    let mut blocks = 0;
    let lines: Vec<&str> = WORKFLOW.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() == "permissions:" {
            blocks += 1;
            assert_eq!(lines[i + 1].trim(), "contents: read", "line {}", i + 1);
        }
    }
    assert_eq!(
        blocks, 7,
        "the workflow, the plan, the three checks, the build call and the docs-site job"
    );
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.trim() == "permissions: {}")
            .count(),
        1,
        "the aggregate job holds an empty token"
    );
    assert!(!code.contains("write"), "no write permission or step");
    // The build set it calls (`release-build.yml`) is held to the same rules: called by a workflow
    // only, a read token on the workflow and on every job but the aggregate, which holds none.
    let build_code: String = BUILD
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let build_lines: Vec<&str> = BUILD.lines().collect();
    let build_triggers = BUILD
        .split("\njobs:")
        .next()
        .unwrap()
        .split("\non:\n")
        .nth(1)
        .unwrap()
        .split("\npermissions:")
        .next()
        .unwrap();
    assert!(
        build_triggers.starts_with("  workflow_call:\n"),
        "the build set starts by a call only: {build_triggers}"
    );
    for text in [
        "push:",
        "workflow_dispatch",
        "pull_request",
        "schedule:",
        "concurrency",
    ] {
        assert!(!build_code.contains(text), "{text}");
    }
    let mut build_blocks = 0;
    for (i, line) in build_lines.iter().enumerate() {
        if line.trim() == "permissions:" {
            build_blocks += 1;
            assert_eq!(
                build_lines[i + 1].trim(),
                "contents: read",
                "line {}",
                i + 1
            );
        }
    }
    assert_eq!(
        build_blocks, 8,
        "the workflow and its seven jobs that read the repository or an artifact"
    );
    assert_eq!(
        build_lines
            .iter()
            .filter(|l| l.trim() == "permissions: {}")
            .count(),
        1,
        "the aggregate job `build-set` holds an empty token"
    );
    assert!(!build_code.contains("write"), "no write permission or step");
    for script in all_scripts() {
        for word in [
            "gh release",
            "gh api",
            "gh pr",
            "git tag",
            "git push",
            "git remote",
            "curl ",
            "upload-artifact",
            "attest",
            "secrets.",
            "id-token",
            "GITHUB_TOKEN",
            "${{",
        ] {
            assert!(!script.contains(word), "a script holds {word:?}:\n{script}");
        }
    }
    // The build is a release build: the plan's version, and no other number source.
    let build_env = BUILD
        .split("\n  build:\n")
        .nth(1)
        .unwrap()
        .split("    steps:")
        .next()
        .unwrap();
    assert!(
        build_env.contains("MOAI_RELEASE_VERSION: ${{ inputs.version }}"),
        "{build_env}"
    );
    // The release workflow hands the plan's version to that build set, as a release.
    let call = WORKFLOW.split("\n  build:\n").nth(1).unwrap();
    let call = call.split("\n  docs-site:\n").next().unwrap();
    for wanted in [
        "uses: ./.github/workflows/release-build.yml",
        "version: ${{ needs.plan.outputs.version }}",
        "kind: release",
        "ref_name: ${{ github.ref_name }}",
    ] {
        assert!(call.contains(wanted), "the build call lacks {wanted:?}");
    }
    assert!(
        !call.contains("artifact_prefix"),
        "a release names its artifacts without a prefix"
    );
    for var in ["MOAI_LOCAL_BUILD", "MOAI_BUILD_NUMBER"] {
        assert!(
            !code
                .lines()
                .chain(build_code.lines())
                .any(|l| l.trim_start().starts_with(&format!("{var}:"))),
            "{var} is set"
        );
    }
    // Every action is pinned to a full commit id, the one candidate-target.yml uses.
    let mut uses = 0;
    for line in WORKFLOW
        .lines()
        .chain(BUILD.lines())
        .filter(|l| l.trim_start().starts_with("- uses:"))
    {
        let spec = line.trim_start().trim_start_matches("- uses:").trim();
        let (action, sha) = spec.split(' ').next().unwrap().split_once('@').unwrap();
        assert!(
            sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
            "{spec}"
        );
        // The two artifact actions that keep the v3 archives (SPEC-20261207-upgrade-path-v3,
        // user decision 2026-12-07) are the only actions this file pins on its own; each SHA is
        // the commit its tag names, read with `gh api` on 2026-12-07.
        let artifact_pin = ARTIFACT_PINS.contains(&(action, sha)) || NODE_PIN == (action, sha);
        assert!(
            artifact_pin || CANDIDATE_TARGET.contains(&format!("{action}@{sha}")),
            "candidate-target.yml does not pin {spec}"
        );
        uses += 1;
    }
    assert!(uses >= 2, "{uses}");
}

/// The settings of the two jobs the plan and the build rely on: no stored credential, the tags
/// fetched for the plan, the build on the commit the plan checked, the plan's clock reading, bash
/// as the shell, and no secret, token scope or publishing action anywhere in the file.
#[test]
fn the_jobs_keep_their_settings() {
    let code: String = WORKFLOW
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    for word in [
        "secrets.",
        "secrets:",
        "GITHUB_TOKEN",
        "id-token",
        "attest",
        "gh release",
        "gh api",
        "git push",
    ] {
        assert!(!code.contains(word), "the workflow holds {word:?}");
        assert!(
            !BUILD
                .lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .any(|l| l.contains(word)),
            "the build set holds {word:?}"
        );
    }
    // The v3 archives are kept as workflow artifacts (SPEC-20261207-upgrade-path-v3, user
    // decision 2026-12-07): the artifact actions appear only as their two pinned `uses` lines,
    // three uploads (the v3 archive and the installer archive of each build leg, and the joined
    // v3 set; SPEC-20261209-release-install-archives) and one download.
    // The artifact actions live in the build set (`release-build.yml`); `release.yml` itself keeps
    // none. In the build set: the binary of each target, the v3 archive and the installer archive
    // of each target and the joined v3 set are uploaded (four upload steps); the jobs that read
    // the binary download it, and the checksum job downloads the three v3 archives (six downloads).
    assert!(
        !code.contains("upload-artifact") && !code.contains("download-artifact"),
        "release.yml keeps no artifact action"
    );
    let build_code: String = BUILD
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    for (action, sha) in ARTIFACT_PINS {
        let wanted = format!("uses: {action}@{sha} ");
        let found = build_code.matches(&wanted).count();
        let want = if action.ends_with("upload-artifact") {
            4
        } else {
            6
        };
        assert_eq!(
            found, want,
            "{action} is used {found} times, expected {want}"
        );
    }
    assert_eq!(
        build_code.matches("upload-artifact").count(),
        4,
        "upload-artifact appears outside its four pinned uses lines"
    );
    assert_eq!(
        build_code.matches("download-artifact").count(),
        6,
        "download-artifact appears outside its six pinned uses lines"
    );
    // Each archive upload keeps its artifact for seven days at most (leader order 2026-12-07): the
    // archives are a check copy for the person who publishes, not a store. The binary a build
    // hands to the jobs after it is kept one day.
    assert_eq!(
        build_code.matches("retention-days: 7\n").count(),
        3,
        "each archive upload keeps its files 7 days"
    );
    assert_eq!(
        build_code.matches("retention-days: 1\n").count(),
        1,
        "the handed-over binary is kept one day"
    );
    assert_eq!(
        build_code.matches("retention-days").count(),
        4,
        "a retention-days line other than the three 7-day ones and the one-day binary"
    );
    let (plan_job, rest) = code
        .split_once("\n  check-linux-x86_64:\n")
        .expect("a check job");
    let (_, rest) = rest.split_once("\n  build:\n").expect("a build job");
    let (call_job, rest) = rest
        .split_once("\n  docs-site:\n")
        .expect("a docs-site job");
    let (_, ci_job) = rest.split_once("\n  ci:\n").expect("an aggregate job");
    assert!(plan_job.contains("\n  plan:\n"), "a plan job");
    // Every checkout keeps no credential; the plan reads every tag of the clone it checks out.
    // Two checkouts in `release.yml` (the plan and the docs-site job) and three in the build set
    // (the build and the two archive jobs, which read `skills/` and `agents/`).
    assert_eq!(code.matches("uses: actions/checkout@").count(), 2);
    assert_eq!(code.matches("persist-credentials: false").count(), 2);
    assert_eq!(build_code.matches("uses: actions/checkout@").count(), 3);
    assert_eq!(build_code.matches("persist-credentials: false").count(), 3);
    assert!(
        plan_job.contains("fetch-tags: true"),
        "the plan reads the tags"
    );
    assert!(
        plan_job.contains("fetch-depth: 0"),
        "the plan reads the history"
    );
    // The build waits for the plan only (SPEC-20261212-release-ci-time: the aggregate `ci` is what
    // fails when a check failed) and hands the plan's commit and clock reading to the build set.
    assert!(call_job.contains("    needs: plan\n"));
    assert!(call_job.contains("sha: ${{ needs.plan.outputs.sha }}"));
    assert!(call_job.contains("epoch: ${{ needs.plan.outputs.epoch }}"));
    // The build set: the binary of each target is built on the matrix leg's runner, on the commit
    // the caller named, with the caller's clock reading.
    let build_job = build_code
        .split_once("\n  build:\n")
        .expect("a build job")
        .1
        .split_once("\n  glibc-ceiling:\n")
        .expect("a glibc ceiling job")
        .0;
    assert!(build_job.contains("    runs-on: ${{ matrix.runner }}"));
    for (target, exe, bin_dir) in TARGETS {
        let leg = build_job
            .split(&format!("- target: {target}\n"))
            .nth(1)
            .unwrap_or_else(|| panic!("no matrix leg {target}"));
        assert!(
            leg.lines()
                .take(2)
                .any(|l| l.trim() == format!("exe: {exe}")),
            "the leg {target} does not name the binary {exe}"
        );
        assert!(
            leg.lines()
                .take(3)
                .any(|l| l.trim() == format!("bin_dir: {bin_dir}")),
            "the leg {target} does not name its binary dir {bin_dir}"
        );
    }
    assert!(build_job.contains("ref: ${{ inputs.sha }}"));
    assert!(build_job.contains("SOURCE_DATE_EPOCH: ${{ inputs.epoch }}"));
    // Every job that runs a script runs it under bash: in `release.yml` the plan, the docs-site job
    // and the aggregate step; in the build set the build, the five jobs that read its binary, the
    // checksum job and the aggregate step.
    assert_eq!(code.matches("shell: bash").count(), 3);
    assert!(plan_job.contains("shell: bash") && ci_job.contains("shell: bash"));
    assert_eq!(build_code.matches("shell: bash").count(), 8);
    assert!(build_job.contains("shell: bash"));
}

/// SPEC-20261121-moai-name REQ-25: the tag family the plan script names, the `TAG_PREFIX` of
/// `install.sh` and the `$TagPrefix` of `install.ps1` are one string, and neither script nor the
/// install README spells the earlier family. The earlier family is joined at run time so this
/// file does not spell it either.
#[test]
fn the_install_scripts_and_the_release_plan_name_one_tag_family() {
    // The plan names the tag as `tag="<family>${version}"`.
    let family = WORKFLOW
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("tag=\"")
                .and_then(|rest| rest.strip_suffix("${version}\""))
        })
        .expect("the plan script names the tag as tag=\"<family>${version}\"")
        .to_string();
    assert_eq!(
        family, "moai-adk-v",
        "the release plan changed its tag family"
    );
    let sh = repo_text("install/install.sh");
    let ps1 = repo_text("install/install.ps1");
    assert!(
        sh.lines().any(|l| l == format!("TAG_PREFIX=\"{family}\"")),
        "install.sh TAG_PREFIX is not {family:?}"
    );
    assert!(
        ps1.lines()
            .any(|l| l == format!("$TagPrefix = \"{family}\"")),
        "install.ps1 $TagPrefix is not {family:?}"
    );
    let earlier = ["moai", "cli", "v"].join("-");
    for (name, text) in [
        ("install/install.sh", &sh),
        ("install/install.ps1", &ps1),
        ("install/README.md", &repo_text("install/README.md")),
    ] {
        assert!(
            !text.contains(&earlier),
            "{name} still spells the earlier tag family"
        );
    }
}

// ---- the three target checks run side by side (SPEC-20261209-release-install-archives AC-9) ----

/// The three target check jobs of the release run.
const CHECK_JOBS: [&str; 3] = [
    "check-linux-x86_64",
    "check-macos-arm64",
    "check-windows-x86_64",
];

/// The jobs a job's `needs` names: none, a single name or a list.
fn needed_jobs(job: &Yaml) -> Result<Vec<String>, String> {
    match job.get("needs") {
        None => Ok(Vec::new()),
        Some(Yaml::Str(one)) => Ok(vec![one.clone()]),
        Some(Yaml::Seq(items)) => items
            .iter()
            .map(|item| {
                item.str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("a `needs` item is not a job name: {item:?}"))
            })
            .collect(),
        Some(other) => Err(format!("`needs` is {other:?}")),
    }
}

/// The judge of AC-9 over the text of `release.yml`: no check job waits for another check job,
/// the build matrix keeps `fail-fast: false` and no `fail-fast: true` stands anywhere, and the
/// aggregate job still runs when a job failed or was skipped. It reads the text it is given, so a
/// test can hand it a changed copy held in memory.
fn parallel_checks_judge(text: &str) -> Result<(), String> {
    let flow = read(text).map_err(|e| format!("release.yml is not readable: {e}"))?;
    let jobs = flow
        .get("jobs")
        .and_then(Yaml::map)
        .ok_or("release.yml has no jobs")?;
    for name in CHECK_JOBS {
        let job = jobs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, job)| job)
            .ok_or_else(|| format!("no job {name}"))?;
        for need in needed_jobs(job)? {
            if CHECK_JOBS.contains(&need.as_str()) {
                return Err(format!("{name} waits for {need}"));
            }
        }
    }
    let find = |name: &str| {
        jobs.iter()
            .find(|(key, _)| key == name)
            .map(|(_, job)| job)
            .ok_or_else(|| format!("no job {name}"))
    };
    // The build is one call of the build set (SPEC-20261217-release-rehearsal), judged below.
    let call = find("build")?.get("uses").and_then(Yaml::str);
    if call != Some("./.github/workflows/release-build.yml") {
        return Err(format!(
            "the job `build` does not call the build set: {call:?}"
        ));
    }
    if let Some(line) = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .find(|l| l.contains("fail-fast: true"))
    {
        return Err(format!("the workflow holds `fail-fast: true`: {line}"));
    }
    let ci_if = find("ci")?.get("if").and_then(Yaml::str);
    if ci_if != Some("${{ !cancelled() }}") {
        return Err(format!(
            "the aggregate job `ci` does not run on `!cancelled()`: {ci_if:?}"
        ));
    }
    Ok(())
}

/// The matrix jobs of the build set that run one leg per target.
const MATRIX_JOBS: [&str; 4] = ["build", "binary-version", "v3-archive", "installer-archive"];

/// The judge of the build set (`release-build.yml`): every matrix job keeps `fail-fast: false`, so a
/// failed leg never cancels the other targets, no `fail-fast: true` stands anywhere, every job that
/// reads the binary waits for `build` alone and the aggregate job `build-set` runs when a job
/// failed or was skipped and waits for every other job.
fn build_set_judge(text: &str) -> Result<(), String> {
    let flow = read(text).map_err(|e| format!("release-build.yml is not readable: {e}"))?;
    let jobs = flow
        .get("jobs")
        .and_then(Yaml::map)
        .ok_or("release-build.yml has no jobs")?;
    let find = |name: &str| {
        jobs.iter()
            .find(|(key, _)| key == name)
            .map(|(_, job)| job)
            .ok_or_else(|| format!("no job {name}"))
    };
    for name in MATRIX_JOBS {
        let fail_fast = find(name)?.get("strategy").and_then(|s| s.get("fail-fast"));
        if fail_fast != Some(&Yaml::Bool(false)) {
            return Err(format!(
                "the matrix of `{name}` does not keep `fail-fast: false`: {fail_fast:?}"
            ));
        }
    }
    if let Some(line) = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .find(|l| l.contains("fail-fast: true"))
    {
        return Err(format!("the build set holds `fail-fast: true`: {line}"));
    }
    // REQ-10: each job that reads the binary lists `build` in its `needs` and no other job that
    // verifies, so one failed verification never hides another.
    for name in [
        "glibc-ceiling",
        "baseline-container",
        "binary-version",
        "v3-archive",
        "installer-archive",
    ] {
        let needs = needed_jobs(find(name)?)?;
        if needs != ["build"] {
            return Err(format!("`{name}` needs {needs:?}, not `build` alone"));
        }
    }
    let aggregate = find("build-set")?;
    let aggregate_if = aggregate.get("if").and_then(Yaml::str);
    if aggregate_if != Some("${{ !cancelled() }}") {
        return Err(format!(
            "the aggregate job `build-set` does not run on `!cancelled()`: {aggregate_if:?}"
        ));
    }
    let mut waits = needed_jobs(aggregate)?;
    waits.sort();
    let mut every: Vec<String> = jobs
        .iter()
        .map(|(key, _)| key.clone())
        .filter(|key| key != "build-set")
        .collect();
    every.sort();
    if waits != every {
        return Err(format!(
            "the aggregate job `build-set` waits for {waits:?}, not for every other job {every:?}"
        ));
    }
    Ok(())
}

/// `text` with the one place `from` replaced by `to`; the copy must differ, so a mutant that
/// matched nothing fails the test instead of passing it.
fn mutated(text: &str, from: &str, to: &str) -> String {
    assert_eq!(
        text.matches(from).count(),
        1,
        "{from:?} is not in the text once"
    );
    text.replacen(from, to, 1)
}

#[test]
fn parallel_checks_hold_in_the_release_workflow() {
    assert_eq!(parallel_checks_judge(&WORKFLOW), Ok(()));
    assert_eq!(build_set_judge(&BUILD), Ok(()));
    // A comment that names the retired setting is not a setting.
    let commented = format!("{}\n# fail-fast: true was never used\n", *WORKFLOW);
    assert_eq!(parallel_checks_judge(&commented), Ok(()));
    let commented = format!("{}\n# fail-fast: true was never used\n", *BUILD);
    assert_eq!(build_set_judge(&commented), Ok(()));
}

#[test]
fn parallel_checks_refuse_a_check_that_waits_for_another_check() {
    // A single name, a list that adds one, and the plan kept in the list.
    for (job, from, to, waits_for) in [
        (
            "check-macos-arm64",
            "    name: release / check / macos-arm64\n    needs: plan\n",
            "    name: release / check / macos-arm64\n    needs: check-linux-x86_64\n",
            "check-linux-x86_64",
        ),
        (
            "check-windows-x86_64",
            "    name: release / check / windows-x86_64\n    needs: plan\n",
            "    name: release / check / windows-x86_64\n    needs: [plan, check-macos-arm64]\n",
            "check-macos-arm64",
        ),
        (
            "check-linux-x86_64",
            "    name: release / check / linux-x86_64\n    needs: plan\n",
            "    name: release / check / linux-x86_64\n    needs: [plan, check-windows-x86_64]\n",
            "check-windows-x86_64",
        ),
    ] {
        let text = mutated(&WORKFLOW, from, to);
        assert_eq!(
            parallel_checks_judge(&text),
            Err(format!("{job} waits for {waits_for}"))
        );
    }
}

#[test]
fn parallel_checks_refuse_a_build_matrix_that_cancels_its_legs() {
    // Each of the four matrix jobs of the build set keeps its own `fail-fast: false`: the n-th
    // occurrence is flipped or dropped, and the judge names that job.
    let nth = |text: &str, n: usize, to: &str| {
        let from = "      fail-fast: false\n";
        let at = text.match_indices(from).nth(n).expect("an occurrence").0;
        format!("{}{}{}", &text[..at], to, &text[at + from.len()..])
    };
    assert_eq!(BUILD.matches("      fail-fast: false\n").count(), 4);
    for (n, job) in MATRIX_JOBS.iter().enumerate() {
        let flip = nth(&BUILD, n, "      fail-fast: true\n");
        let err = build_set_judge(&flip).unwrap_err();
        assert!(
            err.contains(&format!(
                "the matrix of `{job}` does not keep `fail-fast: false`"
            )),
            "{err}"
        );
        // Dropping the line leaves the default, which cancels the other legs.
        let dropped = nth(&BUILD, n, "");
        let err = build_set_judge(&dropped).unwrap_err();
        assert!(
            err.contains(&format!(
                "the matrix of `{job}` does not keep `fail-fast: false`"
            )),
            "{err}"
        );
    }
    // A second `fail-fast: true` elsewhere is refused by its text, with the false kept.
    let extra = format!(
        "{}\n# end\n  extra:\n    strategy:\n      fail-fast: true\n",
        *BUILD
    );
    let err = build_set_judge(&extra).unwrap_err();
    assert!(err.contains("holds `fail-fast: true`"), "{err}");
    let extra = format!(
        "{}\n# end\n  extra:\n    strategy:\n      fail-fast: true\n",
        *WORKFLOW
    );
    let err = parallel_checks_judge(&extra).unwrap_err();
    assert!(err.contains("holds `fail-fast: true`"), "{err}");
}

#[test]
fn the_jobs_that_read_the_binary_wait_for_the_build_alone() {
    // REQ-10: a verification job that waited for another verification would hide it behind the
    // first failure. The `needs` of `glibc-ceiling` is changed to wait for the container job.
    let text = mutated(
        &BUILD,
        "  glibc-ceiling:\n    name: glibc ceiling / linux-x86_64\n    needs: build\n",
        "  glibc-ceiling:\n    name: glibc ceiling / linux-x86_64\n    needs: [build, baseline-container]\n",
    );
    let err = build_set_judge(&text).unwrap_err();
    assert!(err.contains("`glibc-ceiling` needs"), "{err}");
    // The aggregate must wait for every job: dropping one from its `needs` is refused.
    let text = mutated(
        &BUILD,
        "    needs: [build, glibc-ceiling, baseline-container, binary-version, v3-archive, installer-archive, v3-checksums]\n",
        "    needs: [build, glibc-ceiling, baseline-container, binary-version, v3-archive, installer-archive]\n",
    );
    let err = build_set_judge(&text).unwrap_err();
    assert!(err.contains("not for every other job"), "{err}");
}

#[test]
fn parallel_checks_refuse_an_aggregate_that_is_skipped_on_failure() {
    for to in [
        "    if: ${{ success() }}\n",
        "    if: ${{ always() }}\n",
        "",
    ] {
        let text = mutated(&WORKFLOW, "    if: ${{ !cancelled() }}\n", to);
        let err = parallel_checks_judge(&text).unwrap_err();
        assert!(
            err.contains("does not run on `!cancelled()`"),
            "{to:?}: {err}"
        );
        let text = mutated(&BUILD, "    if: ${{ !cancelled() }}\n", to);
        let err = build_set_judge(&text).unwrap_err();
        assert!(
            err.contains("does not run on `!cancelled()`"),
            "{to:?}: {err}"
        );
    }
}
