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

    fn command(&self, host: &str, extra_env: &[(&str, &str)], args: &[&str]) -> Command {
        let mut c = Command::new(EXE);
        c.clean_env()
            .env("HOME", self.home.path())
            .env("XDG_CACHE_HOME", self.cache())
            .env("MOAI_TEST_HOST", host)
            .envs(extra_env.iter().copied())
            .arg("resource-plan")
            .arg(self.project.path())
            .args(args);
        c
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
