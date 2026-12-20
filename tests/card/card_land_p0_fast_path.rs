//! The p0 fast path of `card land` (SPEC-20261217-release-rehearsal REQ-16 to REQ-20): with
//! `work_flow.p0_fast_path: rehearsal` and `--p0-rehearsal`, a complete green run of
//! `release-rehearsal.yml` on exactly the join commit (branch `candidate/release-dry-<join12>-on-
//! <tip12>`) answers the gate of one p0 head; every other case asks the land gate as without the
//! flag. A throwaway repository and HOME, a local bare repository standing in for GitHub (a git
//! wrapper maps the github.com address to it) and a stand-in `gh` that answers the run lists, the
//! jobs and the artifacts from files the test writes. The real HOME, the network and the real
//! remote are never used.
#![cfg(unix)]

// check-affected: when-changed src/card/land/p0_fast_path.rs
use crate::card_land_batch_cli::{git, result, World, S_LEAD};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;

pub(crate) const REHEARSAL: &str = ".github/workflows/release-rehearsal.yml";
pub(crate) const LAND_GATE: &str = ".github/workflows/land-gate.yml";
const GITHUB: &str = "https://github.com/o/r.git";
const ZEROS: &str = "0000000000000000000000000000000000000000";
/// The profile with the fast path on.
pub(crate) const ON: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\", \"p0_fast_path\": \"rehearsal\"}}";
/// The profile with no `p0_fast_path` key: the default.
pub(crate) const NO_KEY: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\"}}";

/// The jobs of a complete green rehearsal of a join on a tip, as the run lists them.
const GREEN_JOBS: [&str; 14] = [
    "rehearsal / plan",
    "rehearsal / check / linux-x86_64 / test",
    "rehearsal / check / macos-arm64 / test",
    "rehearsal / check / windows-x86_64 / test",
    "rehearsal / build / build / linux-x86_64",
    "rehearsal / build / glibc ceiling / linux-x86_64",
    "rehearsal / build / baseline container / linux-x86_64",
    "rehearsal / build / binary version / linux-x86_64",
    "rehearsal / build / v3 archive / linux-x86_64",
    "rehearsal / build / installer archive / linux-x86_64",
    "rehearsal / build / v3 checksums",
    "rehearsal / build / build set",
    "rehearsal / land gate / linux",
    "rehearsal",
];

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A world whose landing can reach a stand-in GitHub that runs the rehearsal and the land gate.
pub(crate) struct P0 {
    pub(crate) w: World,
    pub(crate) dir: PathBuf,
    pub(crate) bare: PathBuf,
    cargo: PathBuf,
}

impl P0 {
    /// `profile`: the project profile. `rehearsal_file`: the tip holds `release-rehearsal.yml`.
    pub(crate) fn new(profile: &[u8], rehearsal_file: bool) -> P0 {
        let w = World::with_profile(profile);
        if rehearsal_file {
            w.tip_adds(REHEARSAL, "name: release rehearsal\n");
        } else {
            w.tip_adds("notes/tip.md", "tip\n");
        }
        let cargo = w.fake_cargo();
        let dir = w.scripts.path().join("p0");
        fs::create_dir_all(&dir).unwrap();
        let bare = dir.join("remote.git");
        git(&dir, &["init", "--bare", "-q", bare.to_str().unwrap()]);
        executable(
            &bare.join("hooks/pre-receive"),
            &format!(
                "#!/bin/sh\nwhile read old new ref; do\n  echo \"$old $new $ref\" >> '{d}/receive.log'\n  case \"$ref\" in refs/heads/candidate/release-dry-*)\n    if [ \"$new\" != {z} ] && [ -e '{d}/reject-dry-push' ]; then exit 1; fi\n  esac\ndone\nexit 0\n",
                d = dir.display(),
                z = ZEROS
            ),
        );
        let real_git = w.git_bin.display().to_string();
        git(&w.project, &["remote", "add", "origin", GITHUB]);
        let wrapper = dir.join("git");
        executable(
            &wrapper,
            &format!(
                "#!/bin/sh\ncase \"$*\" in\n  *\"remote get-url origin\"*) echo '{GITHUB}'; exit 0;;\nesac\nexec '{real_git}' -c 'url.{b}.insteadOf={GITHUB}' \"$@\"\n",
                b = bare.display()
            ),
        );
        w.extra_env
            .borrow_mut()
            .push(("MOAI_GIT_BIN", wrapper.into_os_string()));
        // The stand-in `gh`. `@JOIN@`, `@JOIN12@` and `@TIP12@` in a run list or an artifact
        // become the join commit and the two names of the newest pushed candidate branch.
        let gh = dir.join("gh");
        executable(
            &gh,
            &format!(
                "#!/bin/sh\nD='{d}'\necho \"$*\" >> \"$D/gh.log\"\nREF=$('{g}' --git-dir '{b}' for-each-ref --format='%(refname:short)' 'refs/heads/candidate/*' | tail -1)\nREST=$(echo \"$REF\" | sed -E 's#^candidate/(land|release-dry)-##')\nJ12=${{REST%%-on-*}}\nT12=${{REST##*-on-}}\nJ=''\n[ -n \"$REF\" ] && J=$('{g}' --git-dir '{b}' rev-parse \"refs/heads/$REF\")\nfill() {{ sed -e \"s/@JOIN@/$J/g\" -e \"s/@JOIN12@/$J12/g\" -e \"s/@TIP12@/$T12/g\" \"$1\"; }}\nif [ \"$1\" = run ] && [ \"$2\" = download ]; then\n  name=''; out=''\n  while [ $# -gt 0 ]; do case \"$1\" in --dir) out=\"$2\";; --name) name=\"$2\";; esac; shift; done\n  src=\"$D/artifacts\"\n  [ -n \"$name\" ] && src=\"$D/artifacts/$name\"\n  [ -d \"$src\" ] || {{ echo 'no artifacts' >&2; exit 1; }}\n  cp -R \"$src/.\" \"$out/\"\n  find \"$out\" -type f | while read f; do fill \"$f\" > \"$f.tmp\" && mv \"$f.tmp\" \"$f\"; done\n  exit 0\nfi\nfor a; do url=$a; done\ncase \"$url\" in\n  *'status=queued'*) f=\"$D/busy-queued.json\" ;;\n  *'status=in_progress'*) f=\"$D/busy-in_progress.json\" ;;\n  *'/actions/runs?'*) f=\"$D/runs.json\" ;;\n  *'/runs/'*'/jobs'*) id=${{url#*/runs/}}; id=${{id%%/*}}; f=\"$D/jobs-$id.json\" ;;\n  *) f='' ;;\nesac\nif [ -n \"$f\" ] && [ -f \"$f\" ]; then\n  printf 'HTTP/2.0 200 OK\\r\\nx-ratelimit-limit: 5000\\r\\nx-ratelimit-remaining: 4999\\r\\n\\r\\n'\n  fill \"$f\"\nelif [ -n \"$f\" ] && case \"$f\" in */busy-*) true;; *) false;; esac; then\n  printf 'HTTP/2.0 200 OK\\r\\n\\r\\n{{\"workflow_runs\": []}}'\nelse\n  printf 'HTTP/2.0 404 Not Found\\r\\n\\r\\n{{}}'\n  exit 1\nfi\n",
                d = dir.display(),
                g = real_git,
                b = bare.display()
            ),
        );
        w.extra_env
            .borrow_mut()
            .push(("MOAI_FORGE_GH_BIN", gh.into_os_string()));
        P0 {
            w,
            dir,
            bare,
            cargo,
        }
    }

    /// A run of `name` from `path`, ended `conclusion`, on `sha` (`@JOIN@`: the join).
    fn run(id: u64, name: &str, path: &str, sha: &str, conclusion: &str) -> Value {
        json!({
            "id": id, "name": name, "path": path, "head_sha": sha,
            "status": "completed", "conclusion": conclusion,
        })
    }

    fn write_runs(&self, runs: Vec<Value>) {
        fs::write(
            self.dir.join("runs.json"),
            json!({"workflow_runs": runs}).to_string(),
        )
        .unwrap();
    }

    fn write_jobs(&self, id: u64, jobs: &[(&str, &str)]) {
        let listed: Vec<Value> = jobs
            .iter()
            .map(|(n, c)| json!({"name": n, "conclusion": c}))
            .collect();
        fs::write(
            self.dir.join(format!("jobs-{id}.json")),
            json!({"jobs": listed}).to_string(),
        )
        .unwrap();
    }

    fn write_artifact(&self, path: &str, text: &str) {
        let file = self.dir.join("artifacts").join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// The Linux job's summary line: a full run of the join on the tip.
    const LINE: &'static str = "check-affected base=@TIP12@ head=@JOIN12@ targets=9 scans=listed:1 test-threads=4 diff_check=0 fmt=0 ledger=0 clippy=0 test=0 result=PASS\n";

    /// The land gate has a green run (id 7700): the answer a landing falls back to.
    pub(crate) fn land_gate_green(&self) -> Value {
        self.write_jobs(
            7700,
            &[("linux", "success"), ("windows / check", "success")],
        );
        self.write_artifact("land-gate-linux/summary.txt", P0::LINE);
        P0::run(7700, "land gate", LAND_GATE, "@JOIN@", "success")
    }

    /// The rehearsal has a run (id 8800) with `jobs` and `conclusion` on `sha`.
    pub(crate) fn rehearsal(&self, sha: &str, conclusion: &str, jobs: &[(&str, &str)]) -> Value {
        self.write_jobs(8800, jobs);
        self.write_artifact("rehearsal-land-gate-linux/summary.txt", P0::LINE);
        P0::run(8800, "release rehearsal", REHEARSAL, sha, conclusion)
    }

    pub(crate) fn green_jobs() -> Vec<(&'static str, &'static str)> {
        GREEN_JOBS.iter().map(|n| (*n, "success")).collect()
    }

    /// Both runs are there: a complete green rehearsal and a green land gate.
    pub(crate) fn both_green(&self) {
        self.rehearsal_with("@JOIN@", "success", &P0::green_jobs());
    }

    /// The rehearsal run is given by the caller (maybe a bad one), the land gate is green.
    pub(crate) fn rehearsal_with(&self, sha: &str, conclusion: &str, jobs: &[(&str, &str)]) {
        let rehearsal = self.rehearsal(sha, conclusion, jobs);
        let gate = self.land_gate_green();
        self.write_runs(vec![rehearsal, gate]);
    }

    pub(crate) fn busy(&self, status: &str, runs: Vec<Value>) {
        fs::write(
            self.dir.join(format!("busy-{status}.json")),
            json!({"workflow_runs": runs}).to_string(),
        )
        .unwrap();
    }

    pub(crate) fn make_p0(&self, card: &str) {
        let conn = rusqlite::Connection::open(
            moai_cli::ledger::ledger_path(self.w.home.path(), "demo").unwrap(),
        )
        .unwrap();
        conn.execute(
            "UPDATE card SET priority = 'p0' WHERE card_id = ?1",
            [card.trim_start_matches("C-").parse::<i64>().unwrap()],
        )
        .unwrap();
    }

    /// A card in review with an independent PASS whose head adds the land gate file, so the join
    /// onto the tip holds both workflow files. Returns the card and the head.
    pub(crate) fn card(&self, p0: bool) -> (String, String) {
        let card = self.w.review_card(".github/");
        let head = self.w.lane(LAND_GATE, "name: land gate\n");
        self.w.pass(&card, &head);
        if p0 {
            self.make_p0(&card);
        }
        (card, head)
    }

    /// `card land <card> --head <head> --by leader` with the flag when `flag` is set.
    pub(crate) fn land(&self, card: &str, head: &str, flag: bool) -> Output {
        let mut args = vec!["land", card, "--head", head, "--by", "leader"];
        if flag {
            args.push("--p0-rehearsal");
        }
        self.w.card(Some(S_LEAD), &args)
    }

    /// What the bare repository received: `(old, new, ref)` per update.
    pub(crate) fn received(&self) -> Vec<(String, String, String)> {
        fs::read_to_string(self.dir.join("receive.log"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                Some((w.next()?.into(), w.next()?.into(), w.next()?.into()))
            })
            .collect()
    }

    /// The candidate branches pushed (not deleted), in order.
    pub(crate) fn pushed(&self) -> Vec<String> {
        self.received()
            .into_iter()
            .filter(|(_, new, r)| r.starts_with("refs/heads/candidate/") && new != ZEROS)
            .map(|(_, _, r)| r.trim_start_matches("refs/heads/").to_string())
            .collect()
    }

    /// Every pushed candidate branch was deleted and none stays.
    pub(crate) fn assert_branches_gone(&self) {
        let deleted: Vec<String> = self
            .received()
            .into_iter()
            .filter(|(_, new, r)| r.starts_with("refs/heads/candidate/") && new == ZEROS)
            .map(|(_, _, r)| r.trim_start_matches("refs/heads/").to_string())
            .collect();
        // A push the remote refused was never there to delete.
        for branch in &deleted {
            assert!(self.pushed().contains(branch), "{:?}", self.received());
        }
        assert_eq!(
            git(
                &self.bare,
                &[
                    "for-each-ref",
                    "--format=%(refname)",
                    "refs/heads/candidate/"
                ]
            ),
            "",
            "the bare repository holds none"
        );
    }

    /// What the fake cargo ran besides the precompile: the local wide check.
    pub(crate) fn wide_calls(&self) -> Vec<String> {
        fs::read_to_string(&self.cargo)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.starts_with("cargo check --all-targets"))
            .map(String::from)
            .collect()
    }

    pub(crate) fn gh_calls(&self) -> String {
        fs::read_to_string(self.dir.join("gh.log")).unwrap_or_default()
    }

    /// The gate record of the one run of a landing's answer.
    pub(crate) fn gate(r: &Value) -> &Value {
        &r["runs"][0]["gate"]
    }
}

/// A rehearsal run that is not complete and green: its conclusion, its jobs and the word the
/// landing says about it.
type Case = (
    &'static str,
    Vec<(&'static str, &'static str)>,
    &'static str,
);

pub(crate) fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Asserts the landing took the ordinary land gate: its branch was pushed and no rehearsal one,
/// the gate answer is the land gate's, and the head landed on it.
fn assert_ordinary_gate(p: &P0, r: &Value, card: &str, dry: usize, words: &[&str], stderr: &str) {
    assert_eq!(p.w.state(card), "done", "{r}");
    let pushed = p.pushed();
    let lands = pushed
        .iter()
        .filter(|b| b.starts_with("candidate/land-"))
        .count();
    let dries = pushed
        .iter()
        .filter(|b| b.starts_with("candidate/release-dry-"))
        .count();
    assert_eq!(lands, 1, "the land gate branch: {pushed:?}");
    assert_eq!(dries, dry, "the rehearsal pushes: {pushed:?}");
    assert_eq!(pushed.len(), lands + dries, "{pushed:?}");
    p.assert_branches_gone();
    let gate = P0::gate(r);
    assert!(gate["source"].is_null(), "no p0 source: {r}");
    assert_eq!(gate["outcome"], json!("green"), "{r}");
    assert_eq!(gate["run_id"], json!(7700), "the land gate's run: {r}");
    for word in words {
        assert!(stderr.contains(word), "{word}: {stderr}");
    }
}

/// AC-6 (REQ-16): a complete green rehearsal run of the join answers the gate of one p0 head: the
/// branch is the rehearsal's own name with the tip, the land gate is never pushed, no local check
/// runs, the Linux line is the check receipt of the join, the branch is deleted and the head lands.
#[test]
fn a_green_rehearsal_of_the_join_lands_one_p0_head() {
    let p = P0::new(ON, true);
    p.both_green();
    let (card, head) = p.card(true);
    let tip = p.w.integ();
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_eq!(r["moved"], json!(true), "{r}");
    assert_eq!(p.w.state(&card), "done");
    let join = p.w.integ();
    let branch = format!("candidate/release-dry-{}-on-{}", &join[..12], &tip[..12]);
    assert_eq!(
        p.pushed(),
        vec![branch.clone()],
        "only the rehearsal branch"
    );
    p.assert_branches_gone();
    let gate = P0::gate(&r);
    assert_eq!(gate["source"], json!("p0-rehearsal"), "{r}");
    assert_eq!(gate["outcome"], json!("green"), "{r}");
    assert_eq!(gate["run_id"], json!(8800), "{r}");
    assert_eq!(gate["branch"], json!(branch), "{r}");
    assert_eq!(r["runs"][0]["scans_covered"], json!(true), "{r}");
    assert_eq!(p.wide_calls(), Vec::<String>::new(), "no local wide check");
    // Only the one artifact of the Linux job is downloaded, never the release archives.
    assert!(
        p.gh_calls().contains("--name rehearsal-land-gate-linux"),
        "{}",
        p.gh_calls()
    );
}

/// AC-6 (REQ-17): a rehearsal run that is not on the join commit itself is no answer; the land
/// gate runs.
#[test]
fn a_run_on_another_commit_asks_the_land_gate() {
    let p = P0::new(ON, true);
    p.rehearsal_with(&"0".repeat(40), "success", &P0::green_jobs());
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(
        &p,
        &r,
        &card,
        1,
        &["is not on the join commit"],
        &stderr(&out),
    );
}

/// AC-6 (REQ-18): any job that is not `success`, a missing job, a run that did not conclude
/// `success`, and a run of mode `docs` (its checks skipped) are no answer.
#[test]
fn a_rehearsal_that_is_not_complete_and_green_asks_the_land_gate() {
    let mut cases: Vec<Case> = Vec::new();
    let mut failed = P0::green_jobs();
    failed[2] = ("rehearsal / check / macos-arm64 / test", "failure");
    cases.push(("failure", failed, "macos-arm64"));
    let mut skipped = P0::green_jobs();
    skipped[11] = ("rehearsal / build / build set", "skipped");
    cases.push(("success", skipped, "build set: skipped"));
    let no_gate: Vec<(&str, &str)> = P0::green_jobs()
        .into_iter()
        .filter(|(n, _)| *n != "rehearsal / land gate / linux")
        .collect();
    cases.push(("success", no_gate, "land gate"));
    cases.push((
        "success",
        vec![("rehearsal / plan", "success"), ("rehearsal", "success")],
        "no job",
    ));
    let mut cancelled = P0::green_jobs();
    cancelled[1] = ("rehearsal / check / linux-x86_64 / test", "cancelled");
    cases.push(("cancelled", cancelled, "cancelled"));
    let mut timed_out = P0::green_jobs();
    timed_out[3] = ("rehearsal / check / windows-x86_64 / test", "timed_out");
    cases.push(("failure", timed_out, "timed_out"));
    for (conclusion, jobs, word) in cases {
        let p = P0::new(ON, true);
        p.rehearsal_with("@JOIN@", conclusion, &jobs);
        let (card, head) = p.card(true);
        let out = p.land(&card, &head, true);
        let r = result(&out);
        assert_ordinary_gate(&p, &r, &card, 1, &[word], &stderr(&out));
    }
}

/// AC-6 (REQ-19): a card that is not p0, a profile with the switch `off` or without the key (the
/// default) and a call without the flag ask the land gate; no rehearsal branch is ever pushed.
#[test]
fn a_landing_that_does_not_qualify_asks_the_land_gate() {
    let p = P0::new(ON, true);
    p.both_green();
    let (card, head) = p.card(false);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 0, &["not p0"], &stderr(&out));

    let off: Vec<u8> = String::from_utf8_lossy(ON)
        .replace("\"rehearsal\"", "\"off\"")
        .into_bytes();
    let p = P0::new(&off, true);
    p.both_green();
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 0, &["`off`"], &stderr(&out));

    let p = P0::new(NO_KEY, true);
    p.both_green();
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 0, &["`off`"], &stderr(&out));

    // The flag is not given: nothing is said about the fast path at all.
    let p = P0::new(ON, true);
    p.both_green();
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, false);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 0, &[], &stderr(&out));
    assert!(!stderr(&out).contains("p0 rehearsal"), "{}", stderr(&out));
}

/// AC-6 (REQ-20 and the macOS slots of REQ-24, REQ-25): a busy runner, a list that cannot be read,
/// a join without the workflow file, a refused push and an unusable run source are no answer, and
/// are never treated as green; nothing is left on the remote.
#[test]
fn no_answer_asks_the_land_gate_and_is_never_green() {
    // A release run holds the runners.
    let p = P0::new(ON, true);
    p.both_green();
    p.busy(
        "in_progress",
        vec![
            json!({"id": 4101, "name": "release", "path": ".github/workflows/release.yml",
                    "status": "in_progress"}),
        ],
    );
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 0, &["release.yml run 4101"], &stderr(&out));

    // The list of busy runs cannot be read.
    let p = P0::new(ON, true);
    p.both_green();
    fs::write(p.dir.join("busy-queued.json"), "not json").unwrap();
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 0, &["busy runs"], &stderr(&out));

    // The tip has no rehearsal workflow file.
    let p = P0::new(ON, false);
    p.both_green();
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 0, &["release-rehearsal.yml"], &stderr(&out));

    // The push is refused.
    let p = P0::new(ON, true);
    p.both_green();
    fs::write(p.dir.join("reject-dry-push"), "").unwrap();
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_ordinary_gate(&p, &r, &card, 1, &["was refused"], &stderr(&out));

    // The run source cannot be used: neither gate gets an answer, the local check decides, and
    // nothing is pushed.
    let p = P0::new(ON, true);
    p.both_green();
    p.w.extra_env
        .borrow_mut()
        .push(("MOAI_FORGE_GH_BIN", "relative/gh".into()));
    let (card, head) = p.card(true);
    let out = p.land(&card, &head, true);
    let r = result(&out);
    assert_eq!(p.w.state(&card), "done", "{r}");
    assert!(p.received().is_empty(), "nothing was pushed");
    assert!(P0::gate(&r)["source"].is_null(), "{r}");
    assert_ne!(p.wide_calls(), Vec::<String>::new(), "the local check ran");
}
