//! SPEC-20261128-resource-defaults, step 2 (AC-1, AC-2): `moai resource-plan` reads this
//! machine and prints recommended heavy-run settings without writing anything. The machine is
//! injected (`MOAI_TEST_HOST`, a debug-build seam), and every run has a temporary HOME and
//! `XDG_CACHE_HOME`, so nothing real is read or written.
#![cfg(unix)]
mod common;

use common::cli::{ok_result, tree_state, write_file};
use common::CleanEnv;
use moai_cli::heavy_slot;
use moai_cli::resource_defaults::{KEY_DISK_FLOOR, KEY_SLOTS, KEY_TEST_THREADS, RESOURCES_FILE};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::{Command, Output};
use tempfile::TempDir;

const EXE: &str = common::MOAI_BIN;

/// Every path and byte of a folder, as `tree_state` lists them.
type Tree = Vec<(String, Vec<u8>)>;

/// One way to break a file: what it is called, and how to set it up in a world.
type Breakage = (&'static str, Box<dyn Fn(&World)>);

/// A temporary HOME (with its cache folder) and a temporary project folder.
struct World {
    home: TempDir,
    project: TempDir,
}

impl World {
    fn new() -> Self {
        World {
            home: tempfile::tempdir().unwrap(),
            project: tempfile::tempdir().unwrap(),
        }
    }

    fn cache(&self) -> PathBuf {
        self.home.path().join("cache")
    }

    /// The default slot folder under this world's `XDG_CACHE_HOME`.
    fn slot_dir(&self) -> PathBuf {
        self.cache().join("moai").join("heavy-slots")
    }

    /// The folder of the builds from before the name change.
    fn earlier_dir(&self) -> PathBuf {
        self.cache().join("moai-cli").join("heavy-slots")
    }

    fn put(&self, dir: &std::path::Path, name: &str, text: &str) {
        write_file(dir, name, text.as_bytes());
    }

    /// `moai <sub> <project> <args>` with this world's temporary HOME and cache folder; the
    /// child never sees the real ones.
    fn command_for(
        &self,
        sub: &str,
        host: &str,
        extra_env: &[(&str, &str)],
        args: &[&str],
    ) -> Command {
        let mut c = Command::new(EXE);
        c.clean_env()
            .env("HOME", self.home.path())
            .env("XDG_CACHE_HOME", self.cache())
            .env("MOAI_TEST_HOST", host)
            .envs(extra_env.iter().copied())
            .arg(sub)
            .arg(self.project.path())
            .args(args);
        c
    }

    fn command(&self, host: &str, extra_env: &[(&str, &str)], args: &[&str]) -> Command {
        self.command_for("resource-plan", host, extra_env, args)
    }

    fn run(&self, host: &str, args: &[&str]) -> Output {
        self.command(host, &[], args).output().unwrap()
    }

    /// The `result` of a successful preview.
    fn preview(&self, host: &str, args: &[&str]) -> Value {
        let out = self.run(host, args);
        assert!(
            out.status.success(),
            "resource-plan {args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        ok_result(&out)
    }

    fn trees(&self) -> (Tree, Tree) {
        (
            tree_state(self.home.path()),
            tree_state(self.project.path()),
        )
    }
}

/// The recommendation `name` of a preview.
fn rec<'a>(preview: &'a Value, name: &str) -> &'a Value {
    &preview["recommendations"][name]
}

/// The numbers of a preview: slots, test threads, lanes.
fn numbers(preview: &Value) -> (u64, u64, u64) {
    let n = |name: &str| rec(preview, name)["number"].as_u64().unwrap();
    (n("slots"), n("test_threads"), n("lanes"))
}

fn host_row<'a>(preview: &'a Value, name: &str) -> &'a Value {
    preview["host"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no host row {name}: {preview}"))
}

/// The injected machine of a spec row: `cpus`, memory GB and free disk GB.
fn machine(cpus: u64, mem_gb: u64, free_gb: u64) -> String {
    format!("cpus={cpus},mem_gb={mem_gb},free_gb={free_gb}")
}

#[test]
fn res_ac1_a_low_spec_machine_gets_one_slot_two_threads_one_lane() {
    let w = World::new();
    let p = w.preview(&machine(2, 8, 500), &[]);
    assert_eq!(numbers(&p), (1, 2, 1), "{p}");
    assert_eq!(rec(&p, "slots")["value"], "auto");
    assert_eq!(
        rec(&p, "slots")["number"],
        heavy_slot::auto_slots(2, Some(8)),
        "the slot count is what `auto` gives"
    );
    assert_eq!(rec(&p, "test_threads")["value"], "2");
    assert_eq!(rec(&p, "lanes")["value"], "1");
}

#[test]
fn res_ac1_every_recommendation_has_a_basis_and_the_estimate_label() {
    let w = World::new();
    let p = w.preview(&machine(2, 8, 500), &[]);
    for name in ["slots", "test_threads", "disk_floor", "lanes"] {
        let r = rec(&p, name);
        assert!(
            r["basis"].as_str().is_some_and(|b| !b.is_empty()),
            "{name} has a basis: {r}"
        );
        assert_eq!(r["label"], "unverified_estimate", "{name}");
        assert!(
            r.get("overridden_by").is_some(),
            "{name} names its override"
        );
    }
    assert_eq!(rec(&p, "disk_floor")["value"], "50");
}

#[test]
fn res_ac1_the_host_readings_are_each_labelled_measured() {
    let w = World::new();
    let p = w.preview("cpus=2,mem_gb=8,free_gb=500,perf=1,eff=1", &[]);
    let rows = p["host"].as_array().unwrap();
    assert!(!rows.is_empty());
    for r in rows {
        assert_eq!(r["label"], "measured", "{r}");
    }
    assert_eq!(host_row(&p, "logical_cpus")["value"], 2);
    assert_eq!(host_row(&p, "performance_cores")["value"], 1);
    assert_eq!(host_row(&p, "efficiency_cores")["value"], 1);
    assert_eq!(host_row(&p, "memory_gb")["value"], 8);
    assert_eq!(host_row(&p, "free_disk_gb")["value"], 500);
}

#[test]
fn res_ac1_a_reading_that_failed_is_null_not_zero() {
    let w = World::new();
    let p = w.preview("cpus=2", &[]);
    assert_eq!(host_row(&p, "logical_cpus")["value"], 2);
    for name in [
        "performance_cores",
        "efficiency_cores",
        "memory_gb",
        "free_disk_gb",
    ] {
        assert_eq!(host_row(&p, name)["value"], Value::Null, "{name}");
        assert_eq!(host_row(&p, name)["label"], "measured", "{name}");
    }
}

#[test]
fn res_ac1_the_preview_leaves_the_file_trees_unchanged() {
    let w = World::new();
    let host = machine(2, 8, 500);
    let before = w.trees();
    assert!(before.0.is_empty(), "the world starts empty: {before:?}");
    for args in [
        &[][..],
        &["--recommended"],
        &["--slots", "2", "--min-free-gb", "60", "--test-threads", "3"],
    ] {
        w.preview(&host, args);
        assert_eq!(w.trees(), before, "after {args:?}");
    }
    // With files in place the preview reads them and still changes nothing.
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads":3}"#);
    w.put(
        &w.earlier_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":70}"#,
    );
    let before = w.trees();
    w.preview(&host, &["--recommended", "--replace", KEY_SLOTS]);
    assert_eq!(w.trees(), before, "with files in place");
}

#[test]
fn res_ac1_a_preview_without_a_choice_has_no_apply_part_and_no_digest() {
    let w = World::new();
    let p = w.preview(&machine(2, 8, 500), &[]);
    assert_eq!(p["apply"], Value::Null, "{p}");
    assert_eq!(p["plan_digest"], Value::Null);
    assert_eq!(p["choice"], Value::Null);
    assert_eq!(p["apply_offered"], true);
    assert_eq!(p["explanation"], Value::Null);
}

#[test]
fn res_ac1_an_override_variable_is_named_when_it_is_set() {
    let w = World::new();
    let host = machine(16, 128, 1000);
    let plain = w.preview(&host, &[]);
    assert_eq!(rec(&plain, "test_threads")["overridden_by"], Value::Null);
    assert_eq!(plain["build_jobs_overridden_by"], Value::Null);

    let out = w
        .command(
            &host,
            &[("NEXTEST_TEST_THREADS", "3"), ("CARGO_BUILD_JOBS", "5")],
            &[],
        )
        .output()
        .unwrap();
    assert!(out.status.success());
    let p = ok_result(&out);
    assert_eq!(
        rec(&p, "test_threads")["overridden_by"],
        "NEXTEST_TEST_THREADS"
    );
    assert_eq!(p["build_jobs_overridden_by"], "CARGO_BUILD_JOBS");

    let out = w
        .command(&host, &[("RUST_TEST_THREADS", "3")], &[])
        .output()
        .unwrap();
    assert_eq!(
        rec(&ok_result(&out), "test_threads")["overridden_by"],
        "RUST_TEST_THREADS"
    );
    let out = w
        .command(&host, &[("RUST_TEST_THREADS", "")], &[])
        .output()
        .unwrap();
    assert_eq!(
        rec(&ok_result(&out), "test_threads")["overridden_by"],
        Value::Null,
        "an empty variable overrides nothing"
    );
}

#[test]
fn res_ac2_a_high_spec_machine_gets_eight_slots_four_threads_eight_lanes() {
    let w = World::new();
    let p = w.preview(&machine(64, 512, 2000), &[]);
    assert_eq!(numbers(&p), (8, 4, 8), "{p}");
}

#[test]
fn res_ac2_a_mid_spec_machine_gets_four_slots_four_threads_four_lanes() {
    let w = World::new();
    let p = w.preview(&machine(16, 128, 1000), &[]);
    assert_eq!(numbers(&p), (4, 4, 4), "{p}");
}

#[test]
fn res_ac2_the_free_disk_bands_give_the_lane_counts() {
    let w = World::new();
    // 16 cores and 128 GB: `auto` gives 4 slots; the floor is 50 GB and the warning mark is
    // 100 GB (`heavy_slot::WARN_FREE_GB`).
    let warn = heavy_slot::WARN_FREE_GB;
    let floor = heavy_slot::DEFAULT_LIMITS.min_free_gb;
    let lanes = |host: String| w.preview(&host, &[])["recommendations"]["lanes"]["number"].clone();
    let at = |free: u64| lanes(machine(16, 128, free));
    assert_eq!(at(1000), 4, "100 GB or more: as many as `auto` gives slots");
    assert_eq!(at(warn), 4, "the last value of the open band");
    assert_eq!(at(warn - 1), 2, "under 100 GB: at most 2");
    assert_eq!(at(floor), 2, "the floor itself is not under the floor");
    assert_eq!(at(floor - 1), 1, "under the floor: 1");
    assert_eq!(at(0), 1);
    assert_eq!(lanes("cpus=16,mem_gb=128".into()), 1, "unreadable disk: 1");
}

#[test]
fn res_ac2_a_lane_basis_names_the_free_disk_band() {
    let w = World::new();
    let basis = |free: &str| {
        let host = format!("cpus=16,mem_gb=128{free}");
        w.preview(&host, &[])["recommendations"]["lanes"]["basis"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(
        basis(",free_gb=99").contains("under 100"),
        "{}",
        basis(",free_gb=99")
    );
    assert!(
        basis(",free_gb=10").contains("floor"),
        "{}",
        basis(",free_gb=10")
    );
    assert!(basis("").contains("could not be read"), "{}", basis(""));
}

#[test]
fn res_ac2_a_floor_in_the_limits_file_is_the_floor_in_force() {
    let w = World::new();
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":150}"#,
    );
    let p = w.preview(&machine(16, 128, 120), &[]);
    assert_eq!(rec(&p, "disk_floor")["value"], "150", "{p}");
    assert_eq!(
        rec(&p, "lanes")["number"],
        1,
        "120 GB is under a 150 GB floor"
    );
}

#[test]
fn res_ac2_the_earlier_folders_floor_counts_while_the_slot_folder_has_no_file() {
    let w = World::new();
    w.put(
        &w.earlier_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":70}"#,
    );
    let p = w.preview(&machine(16, 128, 1000), &[]);
    assert_eq!(rec(&p, "disk_floor")["value"], "70", "{p}");
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    let p = w.preview(&machine(16, 128, 1000), &[]);
    assert_eq!(
        rec(&p, "disk_floor")["value"],
        "50",
        "the slot folder's own file wins, and it has no floor"
    );
}

#[test]
fn res_ac2_a_chosen_flag_preview_prints_a_digest_and_the_same_flags_give_the_same_digest() {
    let w = World::new();
    let host = machine(16, 128, 1000);
    let flags = [
        "--slots",
        "auto",
        "--min-free-gb",
        "50",
        "--test-threads",
        "2",
    ];
    let first = w.preview(&host, &flags);
    let digest = first["plan_digest"].as_str().expect("a digest");
    assert!(
        digest.starts_with("sha256:") && digest.len() == "sha256:".len() + 64,
        "{digest}"
    );
    let second = w.preview(&host, &flags);
    assert_eq!(second["plan_digest"], first["plan_digest"]);

    let rec_a = w.preview(&host, &["--recommended"]);
    let rec_b = w.preview(&host, &["--recommended"]);
    assert!(rec_a["plan_digest"].is_string());
    assert_eq!(rec_a["plan_digest"], rec_b["plan_digest"]);
}

#[test]
fn res_ac2_a_changed_free_disk_does_not_change_the_digest() {
    let w = World::new();
    let digest = |free: u64| {
        let p = w.preview(&machine(16, 128, free), &["--recommended"]);
        (p["plan_digest"].clone(), rec(&p, "lanes")["number"].clone())
    };
    let (roomy, roomy_lanes) = digest(1000);
    let (tight, tight_lanes) = digest(40);
    assert_ne!(
        roomy_lanes, tight_lanes,
        "the free disk did change a reading"
    );
    assert!(roomy.is_string());
    assert_eq!(roomy, tight, "the digest never covers the free disk");
}

#[test]
fn res_ac2_the_digest_follows_the_choice_and_the_files_read() {
    let w = World::new();
    let host = machine(16, 128, 1000);
    let digest = |args: &[&str]| w.preview(&host, args)["plan_digest"].clone();
    let base = digest(&["--recommended"]);
    assert_ne!(base, digest(&["--slots", "2"]), "another choice");
    assert_ne!(
        digest(&["--slots", "2"]),
        digest(&["--slots", "3"]),
        "another value to write"
    );
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"max_load_pct":120}"#,
    );
    let with_file = digest(&["--recommended"]);
    assert_ne!(base, with_file, "a file now in place");
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"max_load_pct":130}"#,
    );
    assert_ne!(
        with_file,
        digest(&["--recommended"]),
        "other bytes in the file"
    );
}

#[test]
fn res_ac2_the_digest_names_where_the_files_were_read() {
    let a = World::new();
    let b = World::new();
    let host = machine(16, 128, 1000);
    let digest = |w: &World| w.preview(&host, &["--recommended"])["plan_digest"].clone();
    assert_ne!(
        digest(&a),
        digest(&b),
        "two empty worlds read the files at different places"
    );
}

#[test]
fn res_ac2_the_apply_part_lists_keys_old_new_values_and_target_files() {
    let w = World::new();
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"max":2,"min_free_gb":80}"#,
    );
    let p = w.preview(
        &machine(16, 128, 1000),
        &[
            "--slots",
            "auto",
            "--test-threads",
            "2",
            "--replace",
            KEY_SLOTS,
        ],
    );
    let apply = &p["apply"];
    assert_eq!(apply["would_write"], true, "{p}");
    let change = |key: &str| {
        apply["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["key"] == key)
            .unwrap_or_else(|| panic!("no key {key}: {apply}"))
            .clone()
    };
    let slots = change(KEY_SLOTS);
    assert_eq!(slots["old"], 2);
    assert_eq!(slots["new"], "auto");
    assert_eq!(slots["action"], "replace");
    assert!(slots["path"]
        .as_str()
        .unwrap()
        .ends_with(heavy_slot::LIMITS_FILE));
    let threads = change(KEY_TEST_THREADS);
    assert_eq!(threads["old"], Value::Null);
    assert_eq!(threads["new"], 2);
    assert_eq!(threads["action"], "write");
    assert!(threads["path"].as_str().unwrap().ends_with(RESOURCES_FILE));
    let paths: Vec<&str> = apply["writes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths.len(), 2, "{apply}");
    assert!(paths.iter().any(|p| p.ends_with(heavy_slot::LIMITS_FILE)));
    assert!(paths.iter().any(|p| p.ends_with(RESOURCES_FILE)));
    assert!(
        apply["keys"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["key"] != KEY_DISK_FLOOR),
        "a key that was not chosen is not listed"
    );
}

#[test]
fn res_ac2_a_value_in_the_file_is_kept_unless_replace_names_it() {
    let w = World::new();
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    let host = machine(16, 128, 1000);
    let kept = w.preview(&host, &["--slots", "auto"]);
    assert_eq!(
        kept["apply"]["keys"][0]["action"], "keep_existing",
        "{kept}"
    );
    assert_eq!(kept["apply"]["would_write"], false);
    let replaced = w.preview(&host, &["--slots", "auto", "--replace", KEY_SLOTS]);
    assert_eq!(replaced["apply"]["keys"][0]["action"], "replace");
    assert_eq!(replaced["apply"]["would_write"], true);
}

#[test]
fn res_ac2_the_apply_part_says_when_the_earlier_file_would_be_carried_over() {
    let w = World::new();
    w.put(
        &w.earlier_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":70,"max_load_pct":120}"#,
    );
    let host = machine(16, 128, 1000);
    let p = w.preview(&host, &["--slots", "auto"]);
    let carry = &p["apply"]["carry_over"];
    assert_eq!(carry["would_carry"], true, "{p}");
    assert_eq!(carry["keys"].as_array().unwrap().len(), 2);
    assert!(carry["earlier_path"].as_str().unwrap().contains("moai-cli"));
    let p = w.preview(&host, &["--test-threads", "2"]);
    assert_eq!(
        p["apply"]["carry_over"]["would_carry"], false,
        "no new limits file is made for the threads alone"
    );
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    let p = w.preview(&host, &["--slots", "auto", "--replace", KEY_SLOTS]);
    assert_eq!(p["apply"]["carry_over"]["would_carry"], false);
}

#[test]
fn res_ac2_a_request_that_lowers_the_floor_is_shown_as_refused_with_no_digest() {
    let w = World::new();
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":80}"#,
    );
    let p = w.preview(
        &machine(16, 128, 1000),
        &["--min-free-gb", "60", "--replace", KEY_DISK_FLOOR],
    );
    assert_eq!(p["apply"]["keys"][0]["action"], "refused", "{p}");
    assert_eq!(p["apply"]["would_write"], false);
    assert!(!p["apply"]["refusals"].as_array().unwrap().is_empty());
    assert_eq!(p["plan_digest"], Value::Null);
}

#[test]
fn res_ac2_an_unusable_file_is_shown_as_refused_and_nothing_is_changed() {
    let w = World::new();
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, "{not json");
    let before = w.trees();
    let p = w.preview(&machine(16, 128, 1000), &["--slots", "auto"]);
    assert_eq!(p["apply"]["would_write"], false, "{p}");
    assert!(!p["apply"]["refusals"].as_array().unwrap().is_empty());
    assert_eq!(p["plan_digest"], Value::Null);
    assert_eq!(w.trees(), before);
    // The plain preview still answers, with the problem named.
    let p = w.preview(&machine(16, 128, 1000), &[]);
    assert_eq!(rec(&p, "slots")["value"], "auto");
    assert_eq!(p["files"]["limits"]["state"], "unusable", "{p}");
}

#[test]
fn res_ac2_a_symlinked_file_is_unusable() {
    let w = World::new();
    w.put(&w.slot_dir(), "real.json", r#"{"max":2}"#);
    std::os::unix::fs::symlink(
        w.slot_dir().join("real.json"),
        w.slot_dir().join(heavy_slot::LIMITS_FILE),
    )
    .unwrap();
    let p = w.preview(&machine(16, 128, 1000), &["--slots", "auto"]);
    assert_eq!(p["files"]["limits"]["state"], "unusable", "{p}");
    assert_eq!(p["apply"]["would_write"], false);
}

#[test]
fn res_choice_flags_that_cannot_work_together_or_alone_are_refused() {
    let w = World::new();
    let host = machine(16, 128, 1000);
    let refused = |args: &[&str]| {
        let out = w.run(&host, args);
        assert!(!out.status.success(), "{args:?} must fail");
        assert!(!out.stdout.is_empty(), "an envelope on stdout for {args:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["ok"], json!(false), "{v}");
    };
    refused(&["--recommended", "--slots", "2"]);
    refused(&["--recommended", "--test-threads", "2"]);
    refused(&["--recommended", "--min-free-gb", "60"]);
    refused(&["--slots", "0"]);
    refused(&["--slots", "many"]);
    refused(&["--test-threads", "0"]);
    refused(&["--replace", KEY_SLOTS]);
    refused(&["--slots", "2", "--replace", "nope"]);
    refused(&["--slots", "2", "--replace", KEY_TEST_THREADS]);
}

#[test]
fn res_noslots_a_system_without_heavy_slots_gets_an_explanation_and_no_apply_step() {
    let w = World::new();
    let host = format!("{},no_heavy_slots", machine(16, 128, 1000));
    for args in [&[][..], &["--recommended"], &["--slots", "2"]] {
        let p = w.preview(&host, args);
        assert_eq!(p["apply_offered"], false, "{p}");
        assert!(
            p["explanation"]
                .as_str()
                .is_some_and(|e| e.contains("heavy slot")),
            "{p}"
        );
        assert_eq!(p["apply"], Value::Null, "no apply step for {args:?}");
        assert_eq!(p["plan_digest"], Value::Null);
    }
}

#[test]
fn res_noslots_an_unreadable_cpu_or_memory_proposes_one_slot_and_one_lane() {
    let w = World::new();
    let p = w.preview("mem_gb=128,free_gb=1000", &[]);
    assert_eq!(rec(&p, "slots")["value"], "1", "{p}");
    assert_eq!(rec(&p, "lanes")["number"], 1);
    assert!(rec(&p, "slots")["basis"]
        .as_str()
        .unwrap()
        .contains("could not read"));
    let p = w.preview("cpus=64,free_gb=1000", &[]);
    assert_eq!(rec(&p, "slots")["value"], "1", "{p}");
    assert_eq!(rec(&p, "lanes")["number"], 1);
}

// ---------------------------------------------------------------------------------------------
// `moai resource-apply` (step 3: AC-4 to AC-7). The command writes under the machine's slot
// folder, so every run here has a temporary HOME and `XDG_CACHE_HOME` of its own (`World`),
// and a refusal is judged by comparing every byte of both folders before and after.
// ---------------------------------------------------------------------------------------------

/// A permission reference the contract accepts.
const PERMISSION: &str = "test-approval-1";
/// A digest of the right shape that no plan has.
const NO_SUCH_DIGEST: &str =
    "sha256:0000000000000000000000000000000000000000000000000000000000000000";

fn host() -> String {
    machine(16, 128, 1000)
}

fn read_json(path: &std::path::Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The keys of a JSON object in file order.
fn key_names(value: &Value) -> Vec<String> {
    value.as_object().unwrap().keys().cloned().collect()
}

/// The names in a folder, sorted; empty when the folder is not there.
fn listing(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

impl World {
    fn limits(&self) -> PathBuf {
        self.slot_dir().join(heavy_slot::LIMITS_FILE)
    }

    fn resources(&self) -> PathBuf {
        self.slot_dir().join(RESOURCES_FILE)
    }

    /// `resource-apply` with the given choice flags, digest and permission reference.
    fn apply_output(
        &self,
        host: &str,
        extra_env: &[(&str, &str)],
        flags: &[&str],
        digest: &str,
        permission: &str,
    ) -> Output {
        let mut args: Vec<&str> = flags.to_vec();
        args.extend([
            "--plan-digest",
            digest,
            "--permission-reference",
            permission,
        ]);
        self.command_for("resource-apply", host, extra_env, &args)
            .output()
            .unwrap()
    }

    /// The digest a preview of `flags` prints; a digest nothing has when the preview refuses.
    fn digest_for(&self, host: &str, flags: &[&str]) -> String {
        self.preview(host, flags)["plan_digest"]
            .as_str()
            .unwrap_or(NO_SUCH_DIGEST)
            .to_string()
    }

    /// Preview, then apply with that digest: asserts success and returns the result.
    fn apply(&self, host: &str, flags: &[&str]) -> Value {
        let digest = self.digest_for(host, flags);
        let out = self.apply_output(host, &[], flags, &digest, PERMISSION);
        assert!(
            out.status.success(),
            "resource-apply {flags:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        ok_result(&out)
    }

    /// An apply that must be refused: a failing exit, an error envelope, and not one byte of
    /// either folder changed. Returns the error object.
    fn refuse_with(
        &self,
        host: &str,
        extra_env: &[(&str, &str)],
        flags: &[&str],
        digest: &str,
        permission: &str,
    ) -> Value {
        let before = self.trees();
        let out = self.apply_output(host, extra_env, flags, digest, permission);
        assert!(
            !out.status.success(),
            "resource-apply {flags:?} must fail: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "an envelope on stdout for {flags:?}: {e}: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(v["ok"], json!(false), "{v}");
        assert_eq!(self.trees(), before, "{flags:?} changed a file: {v}");
        v["error"].clone()
    }

    /// An apply refused with the digest and reference a good call carries.
    fn refuse(&self, host: &str, flags: &[&str]) -> Value {
        let digest = self.digest_for(host, flags);
        self.refuse_with(host, &[], flags, &digest, PERMISSION)
    }

    /// The backups of `name` in the slot folder, sorted by file name.
    fn backups_of(&self, name: &str) -> Vec<PathBuf> {
        let prefix = format!("{name}.bak-");
        listing(&self.slot_dir())
            .into_iter()
            .filter(|n| n.starts_with(&prefix))
            .map(|n| self.slot_dir().join(n))
            .collect()
    }
}

fn message(error: &Value) -> &str {
    error["message"].as_str().unwrap_or_default()
}

// ---- AC-4: the digest, the permission reference and CI stop a write ----

#[test]
fn res_ac4_a_matching_digest_and_reference_write_the_chosen_keys() {
    let w = World::new();
    // Two CPUs recommend 2 test threads; the built-in 4 is the value in force.
    let r = w.apply(&machine(2, 8, 500), &["--recommended"]);
    assert_eq!(r["applied"], true, "{r}");
    // The floor in force is the floor chosen, so only the slot count and the threads are new.
    assert_eq!(read_json(&w.limits()), json!({"max": "auto"}));
    assert_eq!(read_json(&w.resources()), json!({"test_threads": 2}));
    assert_eq!(r["written"].as_array().unwrap().len(), 2, "{r}");
    assert_eq!(
        listing(&w.slot_dir()),
        [heavy_slot::LIMITS_FILE, RESOURCES_FILE]
    );
}

#[test]
fn res_ac4_a_digest_that_is_not_the_plans_writes_nothing() {
    let w = World::new();
    let h = host();
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"max":2,"max_load_pct":120}"#,
    );
    let flags = ["--slots", "auto", "--replace", KEY_SLOTS];
    let other = w.digest_for(&h, &["--slots", "3", "--replace", KEY_SLOTS]);
    for digest in ["", "not-a-digest", NO_SUCH_DIGEST, other.as_str()] {
        let e = w.refuse_with(&h, &[], &flags, digest, PERMISSION);
        assert_eq!(e["kind"], "stale_plan", "{digest:?}: {e}");
        assert!(message(&e).contains("re-preview"), "{e}");
        assert!(message(&e).contains("nothing was written"), "{e}");
    }
    // The digest is the only thing that stopped it.
    let r = w.apply(&h, &flags);
    assert_eq!(r["applied"], true);
    assert_eq!(read_json(&w.limits())["max"], "auto");
}

#[test]
fn res_ac4_a_file_that_changed_after_the_preview_makes_the_digest_stale() {
    let w = World::new();
    let h = host();
    let flags = ["--slots", "auto", "--replace", KEY_SLOTS];
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    let digest = w.digest_for(&h, &flags);
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":5}"#);
    let e = w.refuse_with(&h, &[], &flags, &digest, PERMISSION);
    assert_eq!(e["kind"], "stale_plan", "{e}");
    assert_eq!(read_json(&w.limits()), json!({"max": 5}));
}

#[test]
fn res_ac4_a_permission_reference_that_is_empty_or_a_placeholder_writes_nothing() {
    let w = World::new();
    let h = host();
    let flags = ["--slots", "auto"];
    let digest = w.digest_for(&h, &flags);
    let too_long = "a".repeat(129);
    for permission in [
        "",
        "   ",
        "null",
        "placeholder",
        "bad\nref",
        too_long.as_str(),
    ] {
        let e = w.refuse_with(&h, &[], &flags, &digest, permission);
        assert_eq!(
            e["kind"], "permission_reference_missing",
            "{permission:?}: {e}"
        );
    }
    assert!(!w.slot_dir().exists());
    // The reference is the only thing that stopped it.
    assert_eq!(w.apply(&h, &flags)["applied"], true);
}

#[test]
fn res_ac4_a_call_without_the_digest_or_the_reference_flag_writes_nothing() {
    let w = World::new();
    let h = host();
    let before = w.trees();
    for args in [
        &["--slots", "auto"][..],
        &["--slots", "auto", "--permission-reference", PERMISSION],
        &["--slots", "auto", "--plan-digest", NO_SUCH_DIGEST],
    ] {
        let out = w
            .command_for("resource-apply", &h, &[], args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?} must fail");
        assert_eq!(w.trees(), before, "{args:?}");
    }
}

#[test]
fn res_ac4_the_ci_variable_refuses_the_apply_only_when_it_has_a_value() {
    let w = World::new();
    let h = host();
    let flags = ["--slots", "auto"];
    let digest = w.digest_for(&h, &flags);
    for ci in ["1", "true", "false", "0", " "] {
        let e = w.refuse_with(&h, &[("CI", ci)], &flags, &digest, PERMISSION);
        assert_eq!(e["kind"], "blocked", "CI={ci:?}: {e}");
        assert!(message(&e).contains("CI"), "{e}");
        assert!(message(&e).contains("nothing was written"), "{e}");
    }
    assert!(!w.slot_dir().exists());
    // An empty `CI` is not a value: the apply goes through.
    let out = w.apply_output(&h, &[("CI", "")], &flags, &digest, PERMISSION);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(read_json(&w.limits()), json!({"max": "auto"}));
}

#[test]
fn res_ac4_a_system_without_heavy_slots_refuses_the_apply() {
    let w = World::new();
    let none = format!("{},no_heavy_slots", host());
    for flags in [&["--slots", "2"][..], &["--recommended"]] {
        // The digest a system with slots printed for the same flags.
        let digest = w.digest_for(&host(), flags);
        let e = w.refuse_with(&none, &[], flags, &digest, PERMISSION);
        assert_eq!(e["kind"], "blocked", "{flags:?}: {e}");
        assert!(message(&e).contains("heavy slot"), "{e}");
    }
    assert!(!w.slot_dir().exists());
}

// ---- AC-5: what the person wrote stays, and the disk floor is never lowered ----

#[test]
fn res_ac5_a_hand_written_value_stays_without_replace() {
    let w = World::new();
    let h = host();
    let written = r#"{"max":2,"max_load_pct":120}"#;
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, written);
    let r = w.apply(&h, &["--slots", "auto"]);
    assert_eq!(std::fs::read_to_string(w.limits()).unwrap(), written);
    assert_eq!(r["written"], json!([]), "{r}");
    assert_eq!(r["kept"][0]["key"], KEY_SLOTS, "{r}");
    assert_eq!(r["kept"][0]["in_file"], 2);
    assert_eq!(
        listing(&w.slot_dir()),
        [heavy_slot::LIMITS_FILE],
        "no backup, nothing new"
    );
    // With the recommended values only the new key lands; the old line is byte for byte.
    let r = w.apply(&machine(2, 8, 500), &["--recommended"]);
    assert_eq!(std::fs::read_to_string(w.limits()).unwrap(), written);
    assert_eq!(read_json(&w.resources()), json!({"test_threads": 2}));
    assert_eq!(r["kept"][0]["key"], KEY_SLOTS);
}

#[test]
fn res_ac5_replace_changes_only_the_named_key() {
    let w = World::new();
    let h = host();
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"max":2,"min_free_gb":80,"max_load_pct":120}"#,
    );
    // Two keys differ; only `max` is named.
    w.apply(
        &h,
        &[
            "--slots",
            "auto",
            "--min-free-gb",
            "90",
            "--replace",
            KEY_SLOTS,
        ],
    );
    let after = read_json(&w.limits());
    assert_eq!(after["max"], "auto", "the text `auto` survives: {after}");
    assert_eq!(after["min_free_gb"], 80);
    assert_eq!(after["max_load_pct"], 120);
    assert_eq!(key_names(&after), ["max", "min_free_gb", "max_load_pct"]);
    // Now the floor, alone.
    w.apply(&h, &["--min-free-gb", "90", "--replace", KEY_DISK_FLOOR]);
    let after = read_json(&w.limits());
    assert_eq!(after["max"], "auto");
    assert_eq!(after["min_free_gb"], 90);
    assert_eq!(key_names(&after), ["max", "min_free_gb", "max_load_pct"]);
}

#[test]
fn res_ac5_the_test_threads_follow_the_same_replace_rule() {
    let w = World::new();
    let h = host();
    let written = r#"{"test_threads":2,"note":"mine"}"#;
    w.put(&w.slot_dir(), RESOURCES_FILE, written);
    w.apply(&h, &["--test-threads", "3"]);
    assert_eq!(std::fs::read_to_string(w.resources()).unwrap(), written);
    w.apply(&h, &["--test-threads", "3", "--replace", KEY_TEST_THREADS]);
    let after = read_json(&w.resources());
    assert_eq!(after, json!({"test_threads": 3, "note": "mine"}));
    assert_eq!(key_names(&after), ["test_threads", "note"]);
}

#[test]
fn res_ac5_a_request_that_lowers_the_disk_floor_is_refused() {
    let w = World::new();
    let h = host();
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":80}"#,
    );
    for lower in ["79", "60", "1", "0"] {
        let flags = ["--min-free-gb", lower, "--replace", KEY_DISK_FLOOR];
        let e = w.refuse(&h, &flags);
        assert_eq!(e["kind"], "blocked", "{lower}: {e}");
        assert!(message(&e).contains("lowers the disk floor"), "{e}");
    }
    // The floor itself writes nothing; one above it is written once `--replace` names it.
    let r = w.apply(&h, &["--min-free-gb", "80", "--replace", KEY_DISK_FLOOR]);
    assert_eq!(r["written"], json!([]));
    w.apply(&h, &["--min-free-gb", "81", "--replace", KEY_DISK_FLOOR]);
    assert_eq!(read_json(&w.limits()), json!({"min_free_gb": 81}));
}

#[test]
fn res_ac5_the_built_in_floor_is_never_lowered_either() {
    let w = World::new();
    let h = host();
    let e = w.refuse(&h, &["--min-free-gb", "49"]);
    assert!(message(&e).contains("lowers the disk floor"), "{e}");
    assert!(!w.slot_dir().exists());
    let r = w.apply(&h, &["--min-free-gb", "50"]);
    assert_eq!(r["written"], json!([]), "the floor in force is no change");
    assert!(!w.slot_dir().exists(), "and no folder is made for it");
    w.apply(&h, &["--min-free-gb", "51"]);
    assert_eq!(read_json(&w.limits()), json!({"min_free_gb": 51}));
}

#[test]
fn res_ac5_an_unchanged_request_writes_nothing() {
    let w = World::new();
    let h = host();
    w.put(
        &w.slot_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"max":"auto","min_free_gb":50}"#,
    );
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads":4}"#);
    let before = w.trees();
    let r = w.apply(&h, &["--recommended"]);
    assert_eq!(r["written"], json!([]), "{r}");
    assert_eq!(r["backups"], json!([]));
    assert_eq!(w.trees(), before);
    // An empty world: the built-in values in force need no file and no folder.
    let w = World::new();
    let before = w.trees();
    let r = w.apply(&h, &["--test-threads", "4", "--min-free-gb", "50"]);
    assert_eq!(r["written"], json!([]), "{r}");
    assert_eq!(w.trees(), before);
}

#[test]
fn res_ac5_a_request_that_chooses_nothing_is_refused() {
    let w = World::new();
    let e = w.refuse_with(&host(), &[], &[], NO_SUCH_DIGEST, PERMISSION);
    assert!(message(&e).contains("choice"), "{e}");
    assert!(!w.slot_dir().exists());
}

#[test]
fn res_ac5_a_replace_for_a_key_that_is_not_chosen_is_refused() {
    let w = World::new();
    let flags = ["--slots", "2", "--replace", KEY_TEST_THREADS];
    w.refuse_with(&host(), &[], &flags, NO_SUCH_DIGEST, PERMISSION);
    assert!(!w.slot_dir().exists());
}

// ---- AC-6: the earlier folder's file is carried over whole ----

/// A file of the earlier folder with every key older builds read.
const EARLIER_FULL: &str = r#"{"min_free_gb":70,"max_swap_pct":30,"min_mem_free_pct":20,"min_cpu_free_pct":15,"max_load_pct":120}"#;

#[test]
fn res_ac6_every_key_of_the_earlier_file_lands_in_the_new_file() {
    let w = World::new();
    let h = host();
    w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, EARLIER_FULL);
    let earlier_before = tree_state(&w.earlier_dir());
    let r = w.apply(&h, &["--slots", "auto"]);
    let earlier: Value = serde_json::from_str(EARLIER_FULL).unwrap();
    let new = read_json(&w.limits());
    for (key, value) in earlier.as_object().unwrap() {
        assert_eq!(&new[key.as_str()], value, "{key} is carried: {new}");
    }
    assert_eq!(new["max"], "auto");
    let mut want = key_names(&earlier);
    want.push(KEY_SLOTS.to_string());
    assert_eq!(
        key_names(&new),
        want,
        "the earlier keys first, then the new one"
    );
    assert_eq!(
        r["carried_over"]["keys"].as_array().unwrap().len(),
        5,
        "{r}"
    );
    assert!(r["carried_over"]["from"]
        .as_str()
        .unwrap()
        .contains("moai-cli"));
    assert_eq!(r["written"][0]["created"], true);
    assert_eq!(r["backups"], json!([]), "a new file has nothing to back up");
    assert_eq!(
        tree_state(&w.earlier_dir()),
        earlier_before,
        "never written"
    );
    // The stricter floor of the earlier file is still the floor in force.
    let file = heavy_slot::read_limits_file(&w.slot_dir())
        .unwrap()
        .unwrap();
    assert_eq!(file.min_free_gb, Some(70));
    assert_eq!(file.max_load_pct, Some(120));
    assert!(file.auto);
}

#[test]
fn res_ac6_the_floor_in_the_earlier_folder_is_the_floor_in_force() {
    let w = World::new();
    w.put(
        &w.earlier_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":70}"#,
    );
    let e = w.refuse(&host(), &["--min-free-gb", "60"]);
    assert!(message(&e).contains("lowers the disk floor"), "{e}");
    assert!(!w.slot_dir().exists());
}

#[test]
fn res_ac6_a_broken_earlier_file_creates_no_new_file() {
    let h = host();
    let big = format!("{{\"max_load_pct\":120}}{}", " ".repeat(5000));
    let cases: Vec<Breakage> = vec![
        (
            "not json",
            Box::new(|w| w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, "{not json")),
        ),
        (
            "not an object",
            Box::new(|w| w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, "[1]")),
        ),
        (
            "over the size cap",
            Box::new(move |w| w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, &big)),
        ),
        (
            "a key older builds refuse",
            Box::new(|w| w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, r#"{"foo":1}"#)),
        ),
        (
            "a folder",
            Box::new(|w| {
                std::fs::create_dir_all(w.earlier_dir().join(heavy_slot::LIMITS_FILE)).unwrap()
            }),
        ),
        (
            "a link",
            Box::new(|w| {
                w.put(&w.earlier_dir(), "real.json", EARLIER_FULL);
                std::os::unix::fs::symlink(
                    w.earlier_dir().join("real.json"),
                    w.earlier_dir().join(heavy_slot::LIMITS_FILE),
                )
                .unwrap();
            }),
        ),
    ];
    for (why, make) in &cases {
        for flags in [
            &["--slots", "auto"][..],
            &["--recommended"],
            &["--min-free-gb", "60"],
        ] {
            let w = World::new();
            make(&w);
            let e = w.refuse(&h, flags);
            assert!(
                message(&e).contains("cannot be used"),
                "{why} {flags:?}: {e}"
            );
            assert!(
                !w.slot_dir().exists(),
                "{why} {flags:?}: no new file, no folder"
            );
            assert!(!w.limits().exists());
        }
    }
}

#[test]
fn res_ac6_the_test_threads_alone_do_not_carry_the_earlier_file() {
    let w = World::new();
    w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, EARLIER_FULL);
    let r = w.apply(&host(), &["--test-threads", "2"]);
    assert_eq!(listing(&w.slot_dir()), [RESOURCES_FILE], "{r}");
    assert_eq!(r["carried_over"]["keys"], json!([]));
    // A broken earlier file does not matter to a request that never reads it.
    let w = World::new();
    w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, "{not json");
    w.apply(&host(), &["--test-threads", "2"]);
    assert_eq!(read_json(&w.resources()), json!({"test_threads": 2}));
}

#[test]
fn res_ac6_a_file_in_the_slot_folder_is_not_joined_with_the_earlier_one() {
    let w = World::new();
    w.put(
        &w.earlier_dir(),
        heavy_slot::LIMITS_FILE,
        r#"{"min_free_gb":70}"#,
    );
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    let r = w.apply(&host(), &["--slots", "auto", "--replace", KEY_SLOTS]);
    assert_eq!(read_json(&w.limits()), json!({"max": "auto"}));
    assert_eq!(r["carried_over"]["keys"], json!([]));
    // Its own file wins over a broken earlier one.
    let w = World::new();
    w.put(&w.earlier_dir(), heavy_slot::LIMITS_FILE, "{not json");
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    w.apply(&host(), &["--slots", "auto", "--replace", KEY_SLOTS]);
    assert_eq!(read_json(&w.limits()), json!({"max": "auto"}));
}

// ---- AC-7: links and broken files are refused; a changed file keeps a backup ----

#[test]
fn res_ac7_a_symlinked_limits_file_is_refused_and_left_alone() {
    let w = World::new();
    w.put(&w.slot_dir(), "real.json", r#"{"max":2}"#);
    std::os::unix::fs::symlink(w.slot_dir().join("real.json"), w.limits()).unwrap();
    let e = w.refuse(&host(), &["--slots", "auto", "--replace", KEY_SLOTS]);
    assert_eq!(e["kind"], "blocked", "{e}");
    assert!(message(&e).contains("cannot be used"), "{e}");
    assert!(std::fs::symlink_metadata(w.limits())
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        std::fs::read_to_string(w.slot_dir().join("real.json")).unwrap(),
        r#"{"max":2}"#
    );
}

#[test]
fn res_ac7_a_symlinked_resources_file_is_refused_and_left_alone() {
    let w = World::new();
    w.put(&w.slot_dir(), "real.json", r#"{"test_threads":2}"#);
    std::os::unix::fs::symlink(w.slot_dir().join("real.json"), w.resources()).unwrap();
    let flags = ["--test-threads", "3", "--replace", KEY_TEST_THREADS];
    let e = w.refuse(&host(), &flags);
    assert!(message(&e).contains("cannot be used"), "{e}");
    assert_eq!(
        std::fs::read_to_string(w.slot_dir().join("real.json")).unwrap(),
        r#"{"test_threads":2}"#
    );
    // A bad file the request does not write is not in its way.
    let r = w.apply(&host(), &["--slots", "auto"]);
    assert_eq!(r["applied"], true);
    assert_eq!(read_json(&w.limits()), json!({"max": "auto"}));
    assert!(std::fs::symlink_metadata(w.resources())
        .unwrap()
        .file_type()
        .is_symlink());
}

#[test]
fn res_ac7_a_broken_oversized_or_non_plain_limits_file_is_refused_and_left_alone() {
    let big = format!("{{\"max\":2}}{}", " ".repeat(5000));
    let cases: Vec<Breakage> = vec![
        (
            "not json",
            Box::new(|w| w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, "{not json")),
        ),
        (
            "not an object",
            Box::new(|w| w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, "[1]")),
        ),
        (
            "over the size cap",
            Box::new(move |w| w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, &big)),
        ),
        (
            "a key older builds refuse",
            Box::new(|w| {
                w.put(
                    &w.slot_dir(),
                    heavy_slot::LIMITS_FILE,
                    r#"{"max":2,"foo":1}"#,
                )
            }),
        ),
        (
            "a folder",
            Box::new(|w| std::fs::create_dir_all(w.limits()).unwrap()),
        ),
    ];
    for (why, make) in &cases {
        let w = World::new();
        make(&w);
        let e = w.refuse(&host(), &["--slots", "auto", "--replace", KEY_SLOTS]);
        assert!(message(&e).contains("cannot be used"), "{why}: {e}");
    }
}

#[test]
fn res_ac7_a_fifo_where_the_limits_file_belongs_is_refused_without_being_opened() {
    let w = World::new();
    std::fs::create_dir_all(w.slot_dir()).unwrap();
    let c = std::ffi::CString::new(w.limits().to_str().unwrap()).unwrap();
    // SAFETY: mkfifo(3) on a path inside this test's temporary folder.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let h = host();
    // The preview is refused too, and neither command blocks on the pipe.
    let out = w.apply_output(
        &h,
        &[],
        &["--slots", "auto", "--replace", KEY_SLOTS],
        NO_SUCH_DIGEST,
        PERMISSION,
    );
    assert!(!out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(message(&v["error"]).contains("cannot be used"), "{v}");
    use std::os::unix::fs::FileTypeExt;
    assert!(std::fs::symlink_metadata(w.limits())
        .unwrap()
        .file_type()
        .is_fifo());
    assert_eq!(listing(&w.slot_dir()), [heavy_slot::LIMITS_FILE]);
}

#[test]
fn res_ac7_a_slot_folder_that_is_a_link_is_refused() {
    let w = World::new();
    let real = w.home.path().join("elsewhere");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(w.slot_dir().parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, w.slot_dir()).unwrap();
    let e = w.refuse(&host(), &["--slots", "auto"]);
    assert!(message(&e).contains("link"), "{e}");
    assert!(listing(&real).is_empty());
}

#[test]
fn res_ac7_a_changed_file_leaves_a_backup_and_a_backup_is_never_overwritten() {
    let w = World::new();
    let h = host();
    let first = r#"{"max":2,"max_load_pct":120}"#;
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, first);
    let r = w.apply(&h, &["--slots", "auto", "--replace", KEY_SLOTS]);
    let backups = w.backups_of(heavy_slot::LIMITS_FILE);
    assert_eq!(backups.len(), 1, "{:?}", listing(&w.slot_dir()));
    assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), first);
    assert_eq!(
        r["backups"],
        json!([backups[0].display().to_string()]),
        "the result names the backup"
    );
    let second = std::fs::read_to_string(w.limits()).unwrap();
    // A second change, in the same second or not, keeps the first backup and adds another.
    w.apply(&h, &["--slots", "3", "--replace", KEY_SLOTS]);
    let backups = w.backups_of(heavy_slot::LIMITS_FILE);
    assert_eq!(backups.len(), 2, "{:?}", listing(&w.slot_dir()));
    let texts: Vec<String> = backups
        .iter()
        .map(|b| std::fs::read_to_string(b).unwrap())
        .collect();
    assert!(texts.iter().any(|t| t == first), "the first backup stays");
    assert!(texts.contains(&second), "the second change has its own");
    assert_eq!(read_json(&w.limits())["max"], 3);
}

#[test]
fn res_ac7_a_new_file_needs_no_backup_and_no_temporary_file_stays() {
    let w = World::new();
    let r = w.apply(&host(), &["--slots", "auto", "--test-threads", "2"]);
    assert_eq!(
        listing(&w.slot_dir()),
        [heavy_slot::LIMITS_FILE, RESOURCES_FILE],
        "{r}"
    );
    assert_eq!(r["backups"], json!([]));
    // A refused request leaves nothing behind either.
    let w = World::new();
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, "{not json");
    w.refuse(&host(), &["--slots", "auto"]);
    assert_eq!(listing(&w.slot_dir()), [heavy_slot::LIMITS_FILE]);
}

#[test]
fn res_ac7_limits_json_keeps_to_old_keys_and_the_test_threads_go_to_resources_json() {
    let w = World::new();
    w.apply(
        &host(),
        &[
            "--slots",
            "auto",
            "--min-free-gb",
            "80",
            "--test-threads",
            "2",
        ],
    );
    let limits = read_json(&w.limits());
    assert_eq!(limits, json!({"max": "auto", "min_free_gb": 80}));
    assert!(limits.get(KEY_TEST_THREADS).is_none());
    // The reader every build has accepts the file as written.
    let file = heavy_slot::read_limits_file(&w.slot_dir())
        .unwrap()
        .unwrap();
    assert_eq!(file.min_free_gb, Some(80));
    assert_eq!(key_names(&read_json(&w.resources())), [KEY_TEST_THREADS]);
    assert_eq!(read_json(&w.resources())[KEY_TEST_THREADS], 2);
}

#[test]
fn res_ac7_the_result_lists_files_keys_old_and_new_values_and_backups() {
    let w = World::new();
    w.put(&w.slot_dir(), heavy_slot::LIMITS_FILE, r#"{"max":2}"#);
    let r = w.apply(
        &host(),
        &[
            "--slots",
            "auto",
            "--test-threads",
            "3",
            "--replace",
            KEY_SLOTS,
        ],
    );
    assert_eq!(r["applied"], true, "{r}");
    let written = r["written"].as_array().unwrap();
    assert_eq!(written.len(), 2, "{r}");
    let entry = |name: &str| {
        written
            .iter()
            .find(|e| e["path"].as_str().unwrap().ends_with(name))
            .unwrap_or_else(|| panic!("no entry for {name}: {r}"))
            .clone()
    };
    let limits = entry(heavy_slot::LIMITS_FILE);
    assert_eq!(limits["created"], false);
    assert_eq!(limits["keys"][0]["key"], KEY_SLOTS);
    assert_eq!(limits["keys"][0]["old"], 2);
    assert_eq!(limits["keys"][0]["new"], "auto");
    let backup = limits["backup"]
        .as_str()
        .expect("the changed file has a backup");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), r#"{"max":2}"#);
    let resources = entry(RESOURCES_FILE);
    assert_eq!(resources["created"], true);
    assert_eq!(resources["keys"][0]["key"], KEY_TEST_THREADS);
    assert_eq!(resources["keys"][0]["old"], Value::Null);
    assert_eq!(resources["keys"][0]["new"], 3);
    assert_eq!(resources["backup"], Value::Null);
    assert_eq!(r["backups"], json!([backup]));
    assert_eq!(
        limits["sha256"],
        moai_cli::digest(&std::fs::read(w.limits()).unwrap()),
        "the digest of the bytes now in the file"
    );
}
