//! `card land-batch` with the landing gate on GitHub (SPEC-20261212-land-gate-ci): the join is
//! pushed to `candidate/land-<join12>-on-<tip12>`, the run of `land-gate.yml` decides the wide
//! check, and the branch goes when the run ended. A throwaway repository, a throwaway HOME, a
//! local bare repository standing in for GitHub (a git wrapper maps the github.com address to it)
//! and a stand-in `gh` that answers the run list, the jobs and the artifacts from files the test
//! writes. The real HOME, the network and the real remote are never used.
#![cfg(unix)]

// check-affected: when-changed src/card/land/ci_gate.rs
use crate::card_land_batch_cli::{git, names, result, World, CHECK, S_LEAD};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const WORKFLOW: &str = ".github/workflows/land-gate.yml";
const GITHUB: &str = "https://github.com/o/r.git";
const ZEROS: &str = "0000000000000000000000000000000000000000";
const LOCAL_PROFILE: &[u8] = b"{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\", \"integration_branch\": \"integ\", \"land_gate\": \"local\"}}";

/// Where the origin of the fixture points.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Remote {
    /// A github.com address that the git wrapper maps to the local bare repository.
    Github,
    /// The bare repository's own path: a remote that is no GitHub.
    Plain,
    /// No `origin` at all.
    None,
}

/// A world whose landing can reach a stand-in GitHub.
pub(crate) struct Gate {
    pub(crate) w: World,
    pub(crate) dir: PathBuf,
    pub(crate) bare: PathBuf,
    /// The file the fake cargo logs into: what the local wide check ran.
    cargo: PathBuf,
}

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Gate {
    pub(crate) fn new() -> Gate {
        Gate::build(Remote::Github, true, None)
    }

    /// `workflow`: the tip holds `land-gate.yml`. `profile`: another project profile.
    fn build(remote: Remote, workflow: bool, profile: Option<&[u8]>) -> Gate {
        let w = match profile {
            Some(bytes) => World::with_profile(bytes),
            None => World::new(),
        };
        if workflow {
            w.tip_adds(WORKFLOW, "name: land gate\n");
        }
        let cargo = w.fake_cargo();
        let dir = w.scripts.path().join("gate");
        fs::create_dir_all(&dir).unwrap();
        let bare = dir.join("remote.git");
        git(&dir, &["init", "--bare", "-q", bare.to_str().unwrap()]);
        // Every update the bare repository receives is logged; a marker file makes it refuse.
        executable(
            &bare.join("hooks/pre-receive"),
            &format!(
                "#!/bin/sh\nwhile read old new ref; do\n  echo \"$old $new $ref\" >> '{d}/receive.log'\n  case \"$ref\" in refs/heads/candidate/land-*)\n    if [ \"$new\" = {z} ] && [ -e '{d}/reject-delete' ]; then exit 1; fi\n    if [ \"$new\" != {z} ] && [ -e '{d}/reject-push' ]; then exit 1; fi\n  esac\ndone\nexit 0\n",
                d = dir.display(),
                z = ZEROS
            ),
        );
        let real_git = w.git_bin.display().to_string();
        match remote {
            Remote::Github => {
                git(&w.project, &["remote", "add", "origin", GITHUB]);
                let wrapper = dir.join("git");
                executable(
                    &wrapper,
                    &format!(
                        "#!/bin/sh\ncase \"$*\" in\n  *\"remote get-url origin\"*) echo '{GITHUB}'; exit 0;;\n  *update-ref*refs/heads/integ*) '{m}' heavy-slot-status --dir \"$HOME/.cache/moai/heavy-slots\" 2>&1 | tr -d ' \\n' | grep -o '\"heavy_runs\":[0-9]*' >> '{d}/slots-at-land.log';;\nesac\nexec '{real_git}' -c 'url.{b}.insteadOf={GITHUB}' \"$@\"\n",
                        b = bare.display(),
                        m = crate::common::MOAI_BIN,
                        d = dir.display()
                    ),
                );
                w.extra_env
                    .borrow_mut()
                    .push(("MOAI_GIT_BIN", wrapper.into_os_string()));
            }
            Remote::Plain => {
                git(
                    &w.project,
                    &["remote", "add", "origin", bare.to_str().unwrap()],
                );
            }
            Remote::None => {}
        }
        // The stand-in `gh`: step N (the N-th pushed gate branch) answers from `step-N/`, and
        // `step-default/` answers a step without its own folder. `@JOIN12@` and `@TIP12@` in an
        // artifact become the two names the pushed branch carries.
        let gh = dir.join("gh");
        executable(
            &gh,
            &format!(
                "#!/bin/sh\nD='{d}'\necho \"$*\" >> \"$D/gh.log\"\n'{m}' heavy-slot-status --dir \"$HOME/.cache/moai/heavy-slots\" 2>&1 | tr -d ' \\n' | grep -o '\"heavy_runs\":[0-9]*' >> \"$D/slots-at-gh.log\"\nN=$(awk '$3 ~ /candidate\\/land-/ && $2 !~ /^0+$/' \"$D/receive.log\" 2>/dev/null | wc -l | tr -d ' ')\nS=\"$D/step-$N\"\n[ -d \"$S\" ] || S=\"$D/step-default\"\nif [ \"$1\" = run ] && [ \"$2\" = download ]; then\n  while [ $# -gt 0 ]; do [ \"$1\" = --dir ] && out=\"$2\"; shift; done\n  [ -d \"$S/artifacts\" ] || {{ echo 'no artifacts' >&2; exit 1; }}\n  REF=$('{g}' --git-dir '{b}' for-each-ref --format='%(refname:short)' 'refs/heads/candidate/land-*' | tail -1)\n  REST=${{REF#candidate/land-}}\n  J=${{REST%%-on-*}}\n  T=${{REST##*-on-}}\n  cp -R \"$S/artifacts/.\" \"$out/\"\n  find \"$out\" -type f | while read f; do sed -e \"s/@JOIN12@/$J/g\" -e \"s/@TIP12@/$T/g\" \"$f\" > \"$f.tmp\" && mv \"$f.tmp\" \"$f\"; done\n  exit 0\nfi\nfor a; do url=$a; done\ncase \"$url\" in\n  *'/actions/runs?'*) f=\"$S/runs.json\" ;;\n  *'/jobs'*) f=\"$S/jobs.json\" ;;\n  *) f='' ;;\nesac\nif [ -n \"$f\" ] && [ -f \"$f\" ]; then\n  printf 'HTTP/2.0 200 OK\\r\\nx-ratelimit-limit: 5000\\r\\nx-ratelimit-remaining: 4999\\r\\n\\r\\n'\n  cat \"$f\"\nelse\n  printf 'HTTP/2.0 404 Not Found\\r\\n\\r\\n{{}}'\n  exit 1\nfi\n",
                d = dir.display(),
                m = crate::common::MOAI_BIN,
                g = real_git,
                b = bare.display()
            ),
        );
        w.extra_env
            .borrow_mut()
            .push(("MOAI_FORGE_GH_BIN", gh.into_os_string()));
        Gate {
            w,
            dir,
            bare,
            cargo,
        }
    }

    /// One step of the stand-in run source: the run ended as `conclusion`, its jobs ended as
    /// listed, and `artifacts` are files (path under the artifact folder, text) it left.
    pub(crate) fn step(
        &self,
        name: &str,
        conclusion: &str,
        jobs: &[(&str, &str)],
        artifacts: &[(&str, &str)],
    ) {
        let step = self.dir.join(format!("step-{name}"));
        fs::create_dir_all(&step).unwrap();
        let run = json!({
            "id": 7700, "name": "land gate", "path": WORKFLOW,
            "status": "completed", "conclusion": conclusion,
        });
        fs::write(
            step.join("runs.json"),
            json!({"workflow_runs": [run]}).to_string(),
        )
        .unwrap();
        let listed: Vec<Value> = jobs
            .iter()
            .map(|(n, c)| json!({"name": n, "conclusion": c}))
            .collect();
        fs::write(step.join("jobs.json"), json!({"jobs": listed}).to_string()).unwrap();
        for (path, text) in artifacts {
            let file = step.join("artifacts").join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
    }

    /// A run that ended green on both targets, with the summary line the Linux job left.
    /// `extra` is put into the line before its result word.
    pub(crate) fn green(&self, name: &str, extra: &str) {
        let line = format!(
            "check-affected base=@TIP12@ head=@JOIN12@ targets=9 scans=listed:1{extra} test-threads=4 diff_check=0 fmt=0 ledger=0 clippy=0 test=0 result=PASS\n"
        );
        self.step(
            name,
            "success",
            &[("linux", "success"), ("windows / check", "success")],
            &[("land-gate-linux/summary.txt", &line)],
        );
    }

    /// A run that ended red; `failed` is the failing-tests artifact, none when the run left none.
    fn red(&self, name: &str, failed: Option<&str>) {
        let artifacts: Vec<(&str, &str)> = failed
            .map(|text| vec![("land-gate-failed-tests/failed-tests.txt", text)])
            .unwrap_or_default();
        self.step(
            name,
            "failure",
            &[("linux", "failure"), ("windows / check", "success")],
            &artifacts,
        );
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

    /// The gate branches pushed, in order, each with the commit it was pushed at.
    pub(crate) fn pushed_at(&self) -> Vec<(String, String)> {
        self.received()
            .into_iter()
            .filter(|(_, new, r)| r.starts_with("refs/heads/candidate/land-") && new != ZEROS)
            .map(|(_, new, r)| (r.trim_start_matches("refs/heads/").to_string(), new))
            .collect()
    }

    /// The gate branches pushed, in order.
    pub(crate) fn pushed(&self) -> Vec<String> {
        self.received()
            .into_iter()
            .filter(|(_, new, r)| r.starts_with("refs/heads/candidate/land-") && new != ZEROS)
            .map(|(_, _, r)| r.trim_start_matches("refs/heads/").to_string())
            .collect()
    }

    /// The gate branches deleted, in order.
    fn deleted(&self) -> Vec<String> {
        self.received()
            .into_iter()
            .filter(|(_, new, r)| r.starts_with("refs/heads/candidate/land-") && new == ZEROS)
            .map(|(_, _, r)| r.trim_start_matches("refs/heads/").to_string())
            .collect()
    }

    /// The gate branches the bare repository still holds.
    fn remaining(&self) -> String {
        git(
            &self.bare,
            &[
                "for-each-ref",
                "--format=%(refname)",
                "refs/heads/candidate/",
            ],
        )
    }

    /// What the stand-in `gh` was asked, one call per line.
    fn gh_calls(&self) -> String {
        fs::read_to_string(self.dir.join("gh.log")).unwrap_or_default()
    }

    /// What the fake cargo ran: the precompile and, when the gate gave no answer, the local wide
    /// check.
    pub(crate) fn cargo_calls(&self) -> String {
        fs::read_to_string(&self.cargo).unwrap_or_default()
    }

    /// The lines of [`Gate::cargo_calls`] that are not the precompile
    /// (SPEC-20261214-land-gate-precompile): what the local wide check ran.
    fn wide_calls(&self) -> Vec<String> {
        self.cargo_calls()
            .lines()
            .filter(|l| !l.starts_with("cargo check --all-targets"))
            .map(String::from)
            .collect()
    }

    /// The full-set records the ledger holds.
    fn full_rows(&self) -> i64 {
        let ledger = moai_cli::ledger::open_read_only(self.w.home.path(), "demo").unwrap();
        ledger
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM event WHERE kind = 'check.run' \
                 AND json_extract(payload, '$.pick') = 'full'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// Every pushed gate branch was deleted and none stays.
    pub(crate) fn assert_branches_gone(&self) {
        let pushed = self.pushed();
        assert_eq!(
            self.deleted(),
            pushed,
            "each pushed branch is deleted once: {:?}",
            self.received()
        );
        assert_eq!(self.remaining(), "", "the bare repository holds none");
    }
}

fn run_of(r: &Value, i: usize) -> &Value {
    &r["runs"][i]
}

/// AC-1 (REQ-1, REQ-3, REQ-4, REQ-9): both targets green, so the join check is PASS: one branch
/// is pushed, no local check runs, both heads land and the full-set record is written.
#[test]
fn land_gate_green_two_heads_push_one_branch_and_land_both() {
    let g = Gate::new();
    g.green("default", "");
    let cards = g.w.many(2, None);
    let tip = g.w.integ();
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["stopped"].is_null(), "{r}");
    assert_eq!(r["checks_run"], json!(1), "{r}");
    assert_eq!(run_of(&r, 0)["gate"]["outcome"], json!("green"), "{r}");
    assert_eq!(run_of(&r, 0)["exit"], json!(0), "{r}");
    assert_eq!(run_of(&r, 0)["scans_covered"], json!(true), "{r}");
    for (card, head) in &cards {
        assert_eq!(g.w.state(card), "done", "{card}");
        assert!(g.w.is_ancestor(head, &g.w.integ()), "{head}");
    }
    let join = g.w.integ();
    let branch = format!("candidate/land-{}-on-{}", &join[..12], &tip[..12]);
    assert_eq!(g.pushed(), vec![branch.clone()], "one push, by that name");
    assert_eq!(run_of(&r, 0)["gate"]["branch"], json!(branch), "{r}");
    g.assert_branches_gone();
    // The local check never ran, and the Linux line is the run's log.
    assert_eq!(g.wide_calls(), Vec::<String>::new(), "no local cargo step");
    let log = fs::read_to_string(run_of(&r, 0)["log"].as_str().unwrap()).unwrap();
    assert!(log.contains(&format!("head={}", &join[..12])), "{log}");
    assert!(log.trim_end().ends_with("result=PASS"), "{log}");
    // REQ-9: the run's full PASS is the ledger's next full-set record.
    assert_eq!(g.full_rows(), 1);
}

/// The `heavy_runs` readings the stand-in `gh` took of the slot folder, one per call.
fn slot_runs_at_gh(g: &Gate) -> Vec<String> {
    fs::read_to_string(g.dir.join("slots-at-gh.log"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

/// A fake cargo that writes the slot count it sees into `log` before every `step` it is given.
fn slot_logging_cargo(g: &Gate, slots: &Path, steps: &str, log: &Path, more: &str) {
    g.w.fake_cargo_doing(&format!(
        "case \"$1\" in {steps})\n  '{m}' heavy-slot-status --dir '{s}' | tr -d ' \\n' | grep -o '\"heavy_runs\":[0-9]*' | sed \"s/^/$1 /\" >> '{l}'\n  {more};;\nesac",
        m = crate::common::MOAI_BIN,
        s = slots.display(),
        l = log.display(),
    ));
}

/// SPEC-20261218-batch-slot-idle-release AC-1 (REQ-1): the compile check runs under the batch's
/// slot, and the wait for the gate and the landings that follow hold none.
#[test]
fn land_gate_green_holds_no_slot_while_the_gate_runs() {
    let g = Gate::new();
    let slots = g.w.slots(2);
    g.green("default", "");
    let cards = g.w.many(2, None);
    let log = g.dir.join("slots-at-cargo.log");
    slot_logging_cargo(&g, &slots, "check", &log, ":");
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let at_gh = slot_runs_at_gh(&g);
    assert!(!at_gh.is_empty(), "the gate was never asked: {r}");
    assert!(
        at_gh.iter().all(|l| l == "\"heavy_runs\":0"),
        "the batch kept its slot while it waited for the gate: {at_gh:?}"
    );
    // The landing moves the integration branch once per head, with the slot already given back.
    let at_land = fs::read_to_string(g.dir.join("slots-at-land.log")).unwrap_or_default();
    assert!(
        at_land.lines().count() >= 2 && at_land.lines().all(|l| l == "\"heavy_runs\":0"),
        "the batch kept its slot while its heads landed: {at_land:?}"
    );
    let at_cargo = fs::read_to_string(&log).unwrap_or_default();
    assert!(
        at_cargo.lines().all(|l| l == "check \"heavy_runs\":1") && !at_cargo.is_empty(),
        "the compile check ran without the batch's slot: {at_cargo:?}"
    );
}

/// AC-2 (REQ-3): the gate gives no answer, so the local wide check needs a slot again: the batch
/// takes it and the steps run under it.
#[test]
fn land_gate_fallback_takes_the_slot_again_for_the_local_check() {
    // A cancelled run is no answer, but the batch waited for it, so the slot had gone back.
    let g = Gate::new();
    let slots = g.w.slots(2);
    g.step(
        "default",
        "cancelled",
        &[("linux", "cancelled"), ("windows / check", "cancelled")],
        &[],
    );
    let log = g.dir.join("slots-at-cargo.log");
    slot_logging_cargo(&g, &slots, "check|clippy|test", &log, ":");
    // The git wrapper of the world reads the slot folder whenever the integration branch moves.
    let at_land = g.dir.join("slots-at-land.log");
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["cancelled"]);
    let at_gh = slot_runs_at_gh(&g);
    assert!(
        !at_gh.is_empty() && at_gh.iter().all(|l| l == "\"heavy_runs\":0"),
        "the batch kept its slot while it waited for the gate: {at_gh:?}"
    );
    // The local wide check is over when the heads land: the slot went back before the first.
    let landed_at = fs::read_to_string(&at_land).unwrap_or_default();
    assert!(
        landed_at.lines().count() >= 2 && landed_at.lines().all(|l| l == "\"heavy_runs\":0"),
        "the batch kept its slot while its heads landed: {landed_at:?}"
    );
    let at_cargo = fs::read_to_string(&log).unwrap_or_default();
    let steps: Vec<&str> = at_cargo.lines().collect();
    assert!(steps.len() >= 2, "{at_cargo:?}");
    assert!(
        steps.iter().all(|l| l.ends_with("\"heavy_runs\":1")),
        "a step ran without the slot: {at_cargo:?}"
    );
    assert!(
        steps.iter().any(|l| l.starts_with("clippy ")),
        "the local wide check never ran: {at_cargo:?}"
    );
    // The landings ran after the last step and the batch ended: nothing is held.
    let after = moai_cli::heavy_slot::status(&slots).unwrap();
    assert_eq!(after["heavy_runs"], json!(0), "{after}");
}

/// AC-3 (REQ-2): the slot the local check needs cannot be taken again, so the batch stops with
/// `check_not_started` and lands nothing.
#[test]
fn land_gate_fallback_refuses_when_the_slot_cannot_be_taken_again() {
    let g = Gate::new();
    let slots = g.w.slots(2);
    g.step(
        "default",
        "cancelled",
        &[("linux", "cancelled"), ("windows / check", "cancelled")],
        &[],
    );
    // The compile check is the last thing that runs under the first slot; it spoils the limits.
    let spoil = format!(
        "echo '{{\"bogus\": 1}}' > '{}'",
        slots.join(moai_cli::heavy_slot::LIMITS_FILE).display()
    );
    g.w.fake_cargo_doing(&format!("case \"$1\" in check) {spoil};; esac"));
    let cards = g.w.many(2, None);
    let before = g.w.integ();
    let r = g.w.batch_wide(&cards);
    assert_eq!(r["stopped"]["code"], json!("check_not_started"), "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(g.w.integ(), before, "a head landed");
    assert!(
        !g.cargo_calls().contains("cargo clippy"),
        "a local step ran without a slot: {}",
        g.cargo_calls()
    );
}

/// AC-1 (REQ-4): a green run whose Linux line is no full run (`selection=card`) lands the heads
/// with the scans left uncovered, and writes no full-set record.
#[test]
fn land_gate_green_a_line_that_is_no_full_run_leaves_the_scans_uncovered() {
    let g = Gate::new();
    g.green("default", " selection=card");
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(run_of(&r, 0)["gate"]["outcome"], json!("green"), "{r}");
    assert_eq!(run_of(&r, 0)["scans_covered"], json!(false), "{r}");
    assert_eq!(g.full_rows(), 0, "a part run is no full-set record");
    g.assert_branches_gone();
}

/// AC-2 (REQ-5, SPEC-20261216-land-gate-github-bisect): a red run names its failing tests in the
/// artifact; the bisect runs first, and a stand-in that answers every half green contradicts the
/// red parent until its round cap hands the set to the local path, which sets the one head that
/// owns the failing test's file aside, drops it, and the rest is checked once more on the gate
/// and lands — with no local check anywhere.
#[test]
fn land_gate_red_the_failing_test_names_one_head_and_the_rest_lands() {
    let g = Gate::new();
    g.red("1", Some("        FAIL [   0.1s] moai::card t1::broken\n"));
    g.green("default", "");
    let cards = g.w.test_heads(3, &[]);
    let r = g.w.batch_wide(&cards);
    assert_eq!(
        names(&r["landed"]),
        vec![cards[0].0.clone(), cards[2].0.clone()],
        "{r}"
    );
    assert_eq!(names(&r["dropped"]), vec![cards[1].0.clone()], "{r}");
    let why = r["dropped"][0]["reason"].as_str().unwrap();
    assert!(why.starts_with("suspect_check_failed"), "{why}");
    assert!(why.contains("t1::broken"), "{why}");
    assert_eq!(r["checks_run"], json!(2), "{r}");
    assert_eq!(run_of(&r, 0)["gate"]["outcome"], json!("red"), "{r}");
    assert_ne!(run_of(&r, 0)["exit"], json!(0), "{r}");
    assert_eq!(run_of(&r, 1)["gate"]["outcome"], json!("green"), "{r}");
    // SPEC-20261216-land-gate-github-bisect: the bisect runs before the local machinery. The
    // stand-in answers every half from `step-default`, so both halves of a red parent come back
    // green and the set is split again, until the round cap hands it to the local path: the red
    // join, six rounds of two half joins, then the reduced join.
    let pushed = g.pushed();
    assert_eq!(pushed.len(), 14, "{pushed:?}");
    for round in pushed[1..13].chunks(2) {
        assert_ne!(
            round[0], round[1],
            "a round pushes two half joins: {pushed:?}"
        );
    }
    assert_eq!(run_of(&r, 0)["bisect"]["outcome"], json!("local"), "{r}");
    assert_eq!(run_of(&r, 0)["bisect"]["rounds"], json!(6), "{r}");
    g.assert_branches_gone();
    assert_eq!(
        g.wide_calls(),
        Vec::<String>::new(),
        "no local wide check for the failure"
    );
}

/// AC-2 (REQ-6): a red run with no artifact takes the rule that holds today for a log that names
/// no test: the set is halved, and no local wide check runs.
#[test]
fn land_gate_red_without_the_artifact_halves_the_set_and_runs_no_local_check() {
    let g = Gate::new();
    g.red("1", None);
    g.green("default", "");
    let cards = g.w.many(3, None);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 3, "{r}");
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(
        r["checks_run"],
        json!(3),
        "red, then the half, then the rest: {r}"
    );
    assert_eq!(run_of(&r, 0)["gate"]["outcome"], json!("red"), "{r}");
    assert_ne!(run_of(&r, 0)["exit"], json!(0), "{r}");
    g.assert_branches_gone();
    assert_eq!(
        g.wide_calls(),
        Vec::<String>::new(),
        "no local wide check for the failure"
    );
}

/// The words of the reason a gate attempt stopped with, and that the local wide check then ran.
fn assert_fallback(g: &Gate, r: &Value, words: &[&str]) {
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let gate = &run_of(r, 0)["gate"];
    assert_eq!(gate["outcome"], json!("unanswered"), "{r}");
    let why = gate["why"].as_str().unwrap_or_default();
    for word in words {
        assert!(why.contains(word), "{word} in {why}");
    }
    assert!(
        g.cargo_calls().contains("cargo clippy"),
        "the local wide check ran: {}",
        g.cargo_calls()
    );
    // The reason is in the gate's own log, beside the run's log.
    let log = gate["log"].as_str().expect("the gate names its log");
    assert!(fs::read_to_string(log).unwrap().contains(why), "{log}");
}

/// AC-3 (REQ-2): origin is no github.com remote: nothing is pushed and the local check decides.
#[test]
fn land_gate_fallback_origin_is_not_a_github_remote() {
    let g = Gate::build(Remote::Plain, true, None);
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["github.com"]);
    assert!(g.received().is_empty(), "nothing was pushed");
    assert_eq!(g.gh_calls(), "");
}

/// AC-3 (REQ-2): a project with no origin takes the local check.
#[test]
fn land_gate_fallback_no_origin_remote() {
    let g = Gate::build(Remote::None, true, None);
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["origin"]);
    assert_eq!(g.gh_calls(), "");
}

/// AC-3 (REQ-2): the join tree holds no `land-gate.yml`: no run can exist, nothing is pushed.
#[test]
fn land_gate_fallback_the_workflow_file_is_not_in_the_join() {
    let g = Gate::build(Remote::Github, false, None);
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["land-gate.yml"]);
    assert!(g.received().is_empty(), "nothing was pushed");
}

/// AC-3 (REQ-2): the push is refused: the local check decides.
#[test]
fn land_gate_fallback_the_push_is_refused() {
    let g = Gate::new();
    fs::write(g.dir.join("reject-push"), "").unwrap();
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["refused"]);
    assert_eq!(g.remaining(), "");
}

/// AC-3 (REQ-2): the run source cannot be used: nothing is pushed and the local check decides.
#[test]
fn land_gate_fallback_the_run_source_cannot_be_used() {
    let g = Gate::new();
    g.w.extra_env
        .borrow_mut()
        .push(("MOAI_FORGE_GH_BIN", "relative/gh".into()));
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["MOAI_FORGE_GH_BIN"]);
    assert!(g.received().is_empty(), "nothing was pushed");
}

/// AC-3 and AC-4 (REQ-2, REQ-7): a run that ended with no result (cancelled) is no answer.
#[test]
fn land_gate_fallback_a_cancelled_run_is_no_answer() {
    let g = Gate::new();
    g.step(
        "default",
        "cancelled",
        &[("linux", "cancelled"), ("windows / check", "cancelled")],
        &[],
    );
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["cancelled"]);
    assert_eq!(g.pushed().len(), 1, "the branch was pushed");
    g.assert_branches_gone();
}

/// AC-3 (REQ-2): a green run that left no usable summary is no answer.
#[test]
fn land_gate_fallback_a_green_run_without_a_summary_is_no_answer() {
    let g = Gate::new();
    g.step(
        "default",
        "success",
        &[("linux", "success"), ("windows / check", "success")],
        &[("land-gate-linux/notes.txt", "no summary here\n")],
    );
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_fallback(&g, &r, &["summary.txt"]);
    g.assert_branches_gone();
}

/// AC-4 (REQ-8): a branch that cannot be deleted is named in the answer and in the gate's log;
/// the landing is not changed by it.
#[test]
fn land_gate_branch_that_cannot_be_deleted_is_named() {
    let g = Gate::new();
    g.green("default", "");
    fs::write(g.dir.join("reject-delete"), "").unwrap();
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    let pushed = g.pushed();
    assert_eq!(pushed.len(), 1);
    assert_eq!(run_of(&r, 0)["gate"]["left"], json!(pushed[0]), "{r}");
    assert_eq!(r["left"], json!([pushed[0]]), "{r}");
    let log = run_of(&r, 0)["gate"]["log"].as_str().unwrap();
    assert!(fs::read_to_string(log).unwrap().contains(&pushed[0]));
    assert_eq!(g.remaining(), format!("refs/heads/{}", pushed[0]));
}

/// AC-5 (REQ-10): a check program of the test seam runs, and the gate reaches no remote.
#[test]
fn land_gate_seam_a_check_program_reaches_no_remote() {
    let g = Gate::new();
    g.green("default", "");
    let cards = g.w.many(2, None);
    let check = g.w.script("check.sh", CHECK);
    let pairs: Vec<(&str, &str)> = cards
        .iter()
        .map(|(c, h)| (c.as_str(), h.as_str()))
        .collect();
    let mut args = vec!["land-batch"];
    let joined: Vec<String> = pairs.iter().map(|(c, h)| format!("{c}={h}")).collect();
    args.extend(joined.iter().map(String::as_str));
    args.extend(["--by", "leader"]);
    let r = result(&g.w.card_with(Some(S_LEAD), &args, Some(&check)));
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert_eq!(g.w.ranges().len(), 1, "the program ran once");
    assert!(run_of(&r, 0)["gate"].is_null(), "{r}");
    assert_eq!(g.gh_calls(), "", "no gh call");
    assert!(g.received().is_empty(), "no push");
}

/// AC-5 (REQ-10): the profile's `land_gate: local` reaches no remote either; the local wide check
/// decides.
#[test]
fn land_gate_seam_the_local_setting_reaches_no_remote() {
    let g = Gate::build(Remote::Github, true, Some(LOCAL_PROFILE));
    g.green("default", "");
    let cards = g.w.many(2, None);
    let r = g.w.batch_wide(&cards);
    assert_eq!(names(&r["landed"]).len(), 2, "{r}");
    assert!(run_of(&r, 0)["gate"].is_null(), "{r}");
    assert!(
        g.cargo_calls().contains("cargo clippy"),
        "{}",
        g.cargo_calls()
    );
    assert_eq!(g.gh_calls(), "", "no gh call");
    assert!(g.received().is_empty(), "no push");
}
