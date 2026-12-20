//! SPEC-20261128-resource-defaults, step 2 (AC-1, AC-2): `moai resource-plan` reads this
//! machine and prints recommended heavy-run settings without writing anything. The machine is
//! injected (`MOAI_TEST_HOST`, a debug-build seam), and every run has a temporary HOME and
//! `XDG_CACHE_HOME`, so nothing real is read or written.
#![cfg(unix)]
mod common;

use common::cli::{ok_result, tree_state, write_file};
use common::CleanEnv;
use moai_cli::heavy_slot;
use moai_cli::resource_defaults::{
    self as rd, KEY_DISK_FLOOR, KEY_SLOTS, KEY_TEST_THREADS, RESOURCES_FILE,
};
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};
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

/// SPEC-20261128-resource-defaults, step 10: the command goes through `resource_defaults` —
/// `gather`'s machine reading and limits state, `plan`, and `Choice::from_flags` — so what it
/// prints is what the module computes from the same pieces.
#[test]
fn res_rd_the_command_prints_the_module_api_s_plan() {
    let w = World::new();
    let host = machine(8, 64, 400);
    let p = w.preview(&host, &["--recommended"]);

    // The module path, from the same pieces `gather` reads: the injected machine, the empty
    // world's limits state, the heavy-slot support this unix-only target has, and no override
    // variables — the child runs with a clean environment.
    let expected_host = rd::HostReading {
        logical_cpus: Some(8),
        memory_gb: Some(64),
        free_disk_gb: Some(400),
        ..rd::HostReading::default()
    };
    let limits = heavy_slot::read_limits_file(&w.slot_dir()).ok().flatten();
    let (disk_floor_gb, slot_limit) = rd::limits_state(limits.as_ref());
    let expected = rd::plan(&rd::PlanInput {
        host: expected_host,
        disk_floor_gb,
        slot_limit,
        heavy_slots_supported: true,
        env_set: Vec::new(),
    });
    assert_eq!(
        p["recommendations"],
        json!({
            "slots": expected.slots,
            "test_threads": expected.test_threads,
            "disk_floor": expected.disk_floor,
            "lanes": expected.lanes,
        }),
        "the command's plan is the module's: {p}"
    );

    // The choice the flags make goes through the same `Choice::from_flags`.
    let choice = rd::Choice::from_flags(true, None, None, None, &[], &expected)
        .expect("the recommended choice is well formed")
        .expect("this system offers the apply step");
    assert_eq!(
        p["choice"]["slots"],
        match choice.slots {
            Some(rd::SlotsChoice::Auto) => json!("auto"),
            Some(rd::SlotsChoice::Fixed(n)) => json!(n),
            None => Value::Null,
        },
        "{p}"
    );
    assert_eq!(p["choice"]["min_free_gb"], json!(choice.min_free_gb));
    assert_eq!(p["choice"]["test_threads"], json!(choice.test_threads));
    assert_eq!(p["choice"]["replace"], json!([]));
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

// AC-8: the test threads saved in `resources.json` reach the heavy run tools.

/// Roomy machine numbers, so the disk of the machine running the tests never decides a run.
const ROOMY: &str = "free_gb=1000,swap_pct=0";

/// What a command under a slot prints about the two test thread variables.
const SHOW_THREADS: &str = r#"echo "nextest=[$NEXTEST_TEST_THREADS] libtest=[$RUST_TEST_THREADS]""#;

/// What [`SHOW_THREADS`] prints when neither variable is set.
const NO_THREADS: &str = "nextest=[] libtest=[]";

/// `moai heavy-slot-acquire` in this world: its cache folder, a temporary HOME, a plain PATH and
/// no test thread variable unless the test adds one. `dir` is the slot folder, the default one
/// when `None`.
fn slot_command(w: &World, dir: Option<&std::path::Path>, flags: &[&str]) -> Command {
    let mut c = Command::new(EXE);
    c.clean_env()
        .env("HOME", w.home.path())
        .env("XDG_CACHE_HOME", w.cache())
        .env("PATH", "/usr/bin:/bin")
        .env("MOAI_TEST_MACHINE", ROOMY)
        .arg("heavy-slot-acquire")
        .args(flags)
        .args(["--name", "res-ac8"]);
    if let Some(d) = dir {
        c.arg("--dir").arg(d);
    }
    c
}

/// A run of [`SHOW_THREADS`] under a slot with `env` set for the wrapper.
fn threads_run(
    w: &World,
    dir: Option<&std::path::Path>,
    env: &[(&str, &str)],
    flags: &[&str],
) -> Output {
    let mut c = slot_command(w, dir, flags);
    c.envs(env.iter().copied())
        .args(["--", "/bin/sh", "-c", SHOW_THREADS]);
    c.output().unwrap()
}

fn printed(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

/// The lines of stderr that speak of `resources.json`: what the tools say about the file
/// itself. The settings line (the res_ac10 tests) names the file as the source of the
/// threads a run applies; it is not commentary about the file.
fn resources_lines(out: &Output) -> Vec<String> {
    said(out)
        .lines()
        .filter(|l| l.contains(RESOURCES_FILE) && !l.contains("heavy-slot: settings "))
        .map(str::to_string)
        .collect()
}

/// How many exit lines the wrapper printed: the one line every started command gets.
fn exit_lines(out: &Output) -> usize {
    said(out).matches(" exited ").count()
}

#[test]
fn res_ac8_a_saved_value_reaches_a_command_run_under_a_slot() {
    let w = World::new();
    // The value comes the way a person saves it: through `resource-apply`.
    w.apply(&host(), &["--test-threads", "2"]);
    assert_eq!(read_json(&w.resources())[KEY_TEST_THREADS], 2);
    // The default slot folder, the one the apply wrote into.
    let out = threads_run(&w, None, &[], &[]);
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(printed(&out), "nextest=[2] libtest=[2]");
    assert!(resources_lines(&out).is_empty(), "{}", said(&out));
    assert_eq!(exit_lines(&out), 1, "{}", said(&out));
    // A new value is the new value: nothing is cached between runs.
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads": 6}"#);
    let out = threads_run(&w, None, &[], &[]);
    assert_eq!(printed(&out), "nextest=[6] libtest=[6]");
}

#[test]
fn res_ac8_a_slot_folder_named_by_dir_is_the_one_read() {
    let w = World::new();
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads": 2}"#);
    let other = w.home.path().join("other-slots");
    w.put(&other, RESOURCES_FILE, r#"{"test_threads": 5}"#);
    let out = threads_run(&w, Some(&other), &[], &[]);
    assert_eq!(printed(&out), "nextest=[5] libtest=[5]", "{}", said(&out));
    // A folder with no file runs as today, whatever the default folder holds.
    let empty = w.home.path().join("empty-slots");
    let out = threads_run(&w, Some(&empty), &[], &[]);
    assert_eq!(printed(&out), NO_THREADS, "{}", said(&out));
    assert!(resources_lines(&out).is_empty(), "{}", said(&out));
}

#[test]
fn res_ac8_a_variable_the_caller_set_wins_over_the_saved_value() {
    let w = World::new();
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads": 2}"#);
    // Neither variable is touched when the caller set one: no saved value joins it.
    let out = threads_run(&w, None, &[("NEXTEST_TEST_THREADS", "7")], &[]);
    assert_eq!(printed(&out), "nextest=[7] libtest=[]", "{}", said(&out));
    let out = threads_run(&w, None, &[("RUST_TEST_THREADS", "6")], &[]);
    assert_eq!(printed(&out), "nextest=[] libtest=[6]", "{}", said(&out));
    let both = [("NEXTEST_TEST_THREADS", "7"), ("RUST_TEST_THREADS", "6")];
    let out = threads_run(&w, None, &both, &[]);
    assert_eq!(printed(&out), "nextest=[7] libtest=[6]", "{}", said(&out));
    // Not a number is still the caller's own word.
    let out = threads_run(&w, None, &[("NEXTEST_TEST_THREADS", "num-cpus")], &[]);
    assert_eq!(printed(&out), "nextest=[num-cpus] libtest=[]");
    // An empty variable is no value: the saved one is used.
    let out = threads_run(&w, None, &[("NEXTEST_TEST_THREADS", "")], &[]);
    assert_eq!(printed(&out), "nextest=[2] libtest=[2]", "{}", said(&out));
    // The caller's value wins also when the saved file cannot be used, and says so.
    w.put(&w.slot_dir(), RESOURCES_FILE, "{not json");
    let out = threads_run(&w, None, &[("NEXTEST_TEST_THREADS", "7")], &[]);
    assert_eq!(printed(&out), "nextest=[7] libtest=[]", "{}", said(&out));
}

#[test]
fn res_ac8_keys_of_the_file_the_code_does_not_know_are_ignored() {
    let w = World::new();
    w.put(
        &w.slot_dir(),
        RESOURCES_FILE,
        r#"{"later_key": {"a": [1, 2]}, "test_threads": 3, "x": null, "lanes": 9}"#,
    );
    let out = threads_run(&w, None, &[], &[]);
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(printed(&out), "nextest=[3] libtest=[3]");
    assert!(resources_lines(&out).is_empty(), "{}", said(&out));
    // A file of unknown keys only saves no threads, and says nothing about it.
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"later_key": 4}"#);
    let out = threads_run(&w, None, &[], &[]);
    assert_eq!(printed(&out), NO_THREADS);
    assert!(resources_lines(&out).is_empty(), "{}", said(&out));
}

#[test]
fn res_ac8_a_missing_file_runs_as_today_and_says_nothing() {
    let w = World::new();
    let out = threads_run(&w, None, &[], &[]);
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(printed(&out), NO_THREADS);
    assert!(resources_lines(&out).is_empty(), "{}", said(&out));
    assert_eq!(exit_lines(&out), 1, "{}", said(&out));
}

#[test]
fn res_ac8_a_file_that_cannot_be_used_runs_as_today_and_says_so_once() {
    let oversized = " ".repeat(5000);
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("not json", b"{not json".to_vec()),
        ("empty", Vec::new()),
        ("an array", b"[3]".to_vec()),
        ("a bare number", b"3".to_vec()),
        ("zero", br#"{"test_threads": 0}"#.to_vec()),
        ("negative", br#"{"test_threads": -1}"#.to_vec()),
        ("a fraction", br#"{"test_threads": 2.5}"#.to_vec()),
        (
            "a whole number written as a fraction",
            br#"{"test_threads": 4.0}"#.to_vec(),
        ),
        ("text", br#"{"test_threads": "4"}"#.to_vec()),
        ("a boolean", br#"{"test_threads": true}"#.to_vec()),
        ("a list", br#"{"test_threads": [2]}"#.to_vec()),
        (
            "too large for a count",
            br#"{"test_threads": 99999999999999999999}"#.to_vec(),
        ),
        ("over the size cap", oversized.into_bytes()),
    ];
    for (what, bytes) in cases {
        let w = World::new();
        write_file(&w.slot_dir(), RESOURCES_FILE, &bytes);
        let out = threads_run(&w, None, &[], &[]);
        // The command still runs, exactly as without the file.
        assert!(out.status.success(), "{what}: {}", said(&out));
        assert_eq!(printed(&out), NO_THREADS, "{what}");
        // One short line says the file was not used and why; it is no exit line.
        let lines = resources_lines(&out);
        assert_eq!(lines.len(), 1, "{what}: {}", said(&out));
        assert!(lines[0].contains("not used"), "{what}: {}", lines[0]);
        assert!(!lines[0].contains(" exited "), "{what}: {}", lines[0]);
        assert_eq!(exit_lines(&out), 1, "{what}: {}", said(&out));
        // The file is left as it was.
        assert_eq!(std::fs::read(w.resources()).unwrap(), bytes, "{what}");
    }
}

#[test]
fn res_ac8_the_line_for_a_bad_number_names_the_key_and_the_file() {
    let w = World::new();
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads": 0}"#);
    let out = threads_run(&w, None, &[], &[]);
    let lines = resources_lines(&out);
    assert_eq!(lines.len(), 1, "{}", said(&out));
    assert!(lines[0].contains(KEY_TEST_THREADS), "{}", lines[0]);
    assert!(
        lines[0].contains(&w.resources().display().to_string()),
        "{}",
        lines[0]
    );
}

#[test]
fn res_ac8_a_link_a_folder_or_a_pipe_in_place_of_the_file_is_not_followed() {
    use std::os::unix::fs::symlink;
    // A link to a good file: the file behind it is never read.
    let w = World::new();
    w.put(&w.slot_dir(), "real.json", r#"{"test_threads": 3}"#);
    symlink(w.slot_dir().join("real.json"), w.resources()).unwrap();
    let out = threads_run(&w, None, &[], &[]);
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(printed(&out), NO_THREADS);
    let lines = resources_lines(&out);
    assert_eq!(lines.len(), 1, "{}", said(&out));
    assert!(lines[0].contains("not a plain file"), "{}", lines[0]);
    assert_eq!(
        std::fs::read_to_string(w.slot_dir().join("real.json")).unwrap(),
        r#"{"test_threads": 3}"#
    );
    // A link to nothing is a link, not a missing file.
    let w = World::new();
    std::fs::create_dir_all(w.slot_dir()).unwrap();
    symlink(w.slot_dir().join("gone.json"), w.resources()).unwrap();
    let out = threads_run(&w, None, &[], &[]);
    assert_eq!(printed(&out), NO_THREADS);
    assert_eq!(resources_lines(&out).len(), 1, "{}", said(&out));
    // A folder.
    let w = World::new();
    std::fs::create_dir_all(w.resources()).unwrap();
    let out = threads_run(&w, None, &[], &[]);
    assert_eq!(printed(&out), NO_THREADS);
    assert_eq!(resources_lines(&out).len(), 1, "{}", said(&out));
    // A pipe: it is never opened, so the run neither blocks nor reads.
    let w = World::new();
    std::fs::create_dir_all(w.slot_dir()).unwrap();
    let c = std::ffi::CString::new(w.resources().to_str().unwrap()).unwrap();
    // SAFETY: mkfifo(3) on a path inside this test's temporary folder.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let out = threads_run(&w, None, &[], &[]);
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(printed(&out), NO_THREADS);
    assert_eq!(resources_lines(&out).len(), 1, "{}", said(&out));
}

#[test]
fn res_ac8_a_slot_inherited_from_an_outer_holder_gets_the_saved_value() {
    let w = World::new();
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads": 2}"#);
    // The outer holder drops both variables before it starts the inner caller, so the value the
    // inner one prints can only have come from the inner caller's own file read.
    let mut c = slot_command(&w, None, &[]);
    c.args(["--", "/usr/bin/env", "-u", "NEXTEST_TEST_THREADS"])
        .args(["-u", "RUST_TEST_THREADS", EXE])
        .args(["heavy-slot-acquire", "--name", "inner", "--"])
        .args(["/bin/sh", "-c", SHOW_THREADS]);
    let out = c.output().unwrap();
    assert!(out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("it inherited"), "{}", said(&out));
    assert_eq!(printed(&out), "nextest=[2] libtest=[2]", "{}", said(&out));
    // The inherited caller says as well when the file cannot be used.
    w.put(&w.slot_dir(), RESOURCES_FILE, "{not json");
    let mut c = slot_command(&w, None, &[]);
    c.args(["--", "/usr/bin/env", "-u", "NEXTEST_TEST_THREADS"])
        .args(["-u", "RUST_TEST_THREADS", EXE])
        .args(["heavy-slot-acquire", "--name", "inner", "--"])
        .args(["/bin/sh", "-c", SHOW_THREADS]);
    let out = c.output().unwrap();
    assert!(said(&out).contains("it inherited"), "{}", said(&out));
    assert_eq!(printed(&out), NO_THREADS);
    // The outer caller reads the file and so does the inner one: two lines, one per caller.
    assert_eq!(resources_lines(&out).len(), 2, "{}", said(&out));
}

#[test]
fn res_ac8_a_short_run_reads_the_main_folders_file() {
    let w = World::new();
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads": 2}"#);
    let out = threads_run(&w, None, &[], &["--short"]);
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(printed(&out), "nextest=[2] libtest=[2]", "{}", said(&out));
    // The short folder holds slots and nothing else of this: no file is made there.
    let short = w.slot_dir().with_file_name("heavy-slots-short");
    assert!(!short.join(RESOURCES_FILE).exists());
}

// The test step of `check affected`: temporary git repositories and fake `cargo` and `rustfmt`
// scripts only, as the `check affected` tests do; the real tools and the machine's slots are
// never used.

/// A repository with one commit on top of a base that changes a path a test depends on.
struct Affected {
    dir: TempDir,
    range: String,
}

impl Affected {
    fn new() -> Self {
        use common::git::{git, git_ok};
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git_ok(p, &["init", "-q", "-b", "main"]);
        git_ok(p, &["config", "user.email", "t@example.invalid"]);
        git_ok(p, &["config", "user.name", "t"]);
        let files = [
            ("README.md", "x\n"),
            ("Cargo.toml", common::FIXTURE_MANIFEST),
            ("src/update_models.rs", "// a\n"),
            ("tests/update_command_cli.rs", "fn main() {}\n"),
            ("tests/home_isolation_scan.rs", "fn main() {}\n"),
            ("tests/common/mod.rs", "// helper\n"),
            (
                "tools/repo_scans.json",
                r#"{"about":"fixture","scans":[
  {"id":"home","checks":["cargo test --offline --locked --test home_isolation_scan"]}]}"#,
            ),
        ];
        for (rel, text) in files {
            write_file(p, rel, text.as_bytes());
        }
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "base"]);
        let base = git(p, &["rev-parse", "HEAD"]);
        write_file(p, "src/update_models.rs", b"// b\n");
        git_ok(p, &["add", "-A"]);
        git_ok(p, &["commit", "-q", "-m", "change"]);
        let head = git(p, &["rev-parse", "HEAD"]);
        Affected {
            dir,
            range: format!("{base}..{head}"),
        }
    }
}

/// A folder of fake tools: each appends `<tool> <args>` and then the thread variable it saw to
/// `calls.log`; a call that has the word in `FAKE_FAIL` among its arguments exits 3.
struct FakeTools {
    dir: TempDir,
}

impl FakeTools {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for n in ["cargo", "rustfmt"] {
            let script = format!(
                "#!/bin/sh\necho \"{n} $*\" >> \"$FAKE_CALLS\"\necho \"{n} env RTT=$RUST_TEST_THREADS NTT=$NEXTEST_TEST_THREADS\" >> \"$FAKE_CALLS\"\ncase \"$FAKE_FAIL\" in\n  '') ;;\n  *) case \" $* \" in *\" $FAKE_FAIL \"*) exit 3 ;; esac ;;\nesac\nexit 0\n"
            );
            let path = dir.path().join(n);
            std::fs::write(&path, script).unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        FakeTools { dir }
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("calls.log")).unwrap_or_default()
    }

    /// The `cargo` lines of the calls log that run a test step.
    fn test_calls(&self) -> Vec<String> {
        self.calls()
            .lines()
            .filter(|l| l.starts_with("cargo nextest run ") || l.starts_with("cargo test "))
            .map(str::to_string)
            .collect()
    }

    /// PATH with the fakes first and only `git` and the system's tools after them.
    fn path(&self) -> String {
        let git_dir = Command::new("sh")
            .args(["-c", "dirname \"$(command -v git)\""])
            .output()
            .unwrap();
        format!(
            "{}:{}:/usr/bin:/bin",
            self.dir.path().display(),
            String::from_utf8_lossy(&git_dir.stdout).trim()
        )
    }
}

/// A slot folder whose limits let a run start, with `resources` as its `resources.json` when
/// given.
fn affected_slots(resources: Option<&[u8]>) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    write_file(
        d.path(),
        heavy_slot::LIMITS_FILE,
        br#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    );
    if let Some(bytes) = resources {
        write_file(d.path(), RESOURCES_FILE, bytes);
    }
    d
}

/// `check affected` on the fixture with the fake tools: the output, and the summary line. With
/// `nextest` false the fake `cargo nextest --version` fails, so libtest's `cargo test` runs.
fn affected_run(
    fx: &Affected,
    tools: &FakeTools,
    slots: &TempDir,
    nextest: bool,
    env: &[(&str, &str)],
) -> (Output, String) {
    let home = tempfile::tempdir().unwrap();
    let out = Command::new(EXE)
        .clean_env()
        .env("HOME", home.path())
        .env("PATH", tools.path())
        .env("FAKE_CALLS", tools.dir.path().join("calls.log"))
        .env("FAKE_FAIL", if nextest { "" } else { "--version" })
        .envs(env.iter().copied())
        .args(["check", "affected", &fx.range, "--dir"])
        .arg(fx.dir.path())
        .arg("--slot-dir")
        .arg(slots.path())
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {} / {}",
            String::from_utf8_lossy(&out.stdout),
            said(&out)
        )
    });
    assert_eq!(v["ok"], true, "{v} / {}", said(&out));
    let summary = v["result"]["summary"].as_str().unwrap().to_string();
    (out, summary)
}

#[test]
fn res_ac8_a_saved_value_reaches_the_test_step_of_check_affected() {
    let fx = Affected::new();
    let slots = affected_slots(Some(br#"{"test_threads": 2, "later_key": [1]}"#));
    let tools = FakeTools::new();
    let (out, summary) = affected_run(&fx, &tools, &slots, true, &[]);
    assert!(summary.contains(" test-threads=2 "), "{summary}");
    assert!(resources_lines(&out).is_empty(), "{}", said(&out));
    // nextest: `-j 2` on the one test step, and on no other step.
    let calls = tools.calls();
    assert!(
        calls.contains("cargo nextest run --retries 2 --flaky-result pass -j 2 --locked"),
        "{calls}"
    );
    assert!(!calls.contains(" -j 4"), "{calls}");
    for l in calls.lines().filter(|l| l.starts_with("cargo ")) {
        assert_eq!(
            l.contains(" -j "),
            l.starts_with("cargo nextest run "),
            "only the nextest test step is capped: {l}"
        );
    }
    // libtest: the saved value is the step's `RUST_TEST_THREADS`.
    let tools = FakeTools::new();
    let (_, summary) = affected_run(&fx, &tools, &slots, false, &[]);
    assert!(summary.contains(" test-threads=2 "), "{summary}");
    let test_calls = tools.calls();
    let mut lines = test_calls.lines();
    let mut capped = 0;
    while let Some(l) = lines.next() {
        let Some(env) = lines.next() else { break };
        if l.starts_with("cargo test ") {
            assert!(env.contains(" RTT=2"), "{l} / {env}");
            capped += 1;
        }
    }
    assert_eq!(capped, 1, "{test_calls}");
    assert!(!test_calls.contains(" -j "), "{test_calls}");
}

#[test]
fn res_ac8_without_a_saved_value_check_affected_keeps_four() {
    for resources in [
        None,
        Some(&br#"{"later_key": 1}"#[..]),
        Some(&br#"{"test_threads": null}"#[..]),
    ] {
        // A repository of its own each time: a passed check of the same inputs is reused, and a
        // reused check would run no test step to look at.
        let fx = Affected::new();
        let slots = affected_slots(resources);
        let tools = FakeTools::new();
        let (out, summary) = affected_run(&fx, &tools, &slots, true, &[]);
        assert!(summary.contains(" test-threads=4 "), "{summary}");
        assert!(
            tools.calls().contains("--flaky-result pass -j 4 --locked"),
            "{}",
            tools.calls()
        );
        assert!(resources_lines(&out).is_empty(), "{}", said(&out));
    }
}

#[test]
fn res_ac8_a_variable_the_caller_set_wins_in_check_affected_too() {
    let fx = Affected::new();
    let slots = affected_slots(Some(br#"{"test_threads": 2}"#));
    // nextest's own variable: kept as it is, no `-j` over it, and the summary shows it.
    let tools = FakeTools::new();
    let (_, summary) = affected_run(&fx, &tools, &slots, true, &[("NEXTEST_TEST_THREADS", "7")]);
    assert!(summary.contains(" test-threads=7 "), "{summary}");
    let calls = tools.calls();
    assert!(!calls.contains(" -j "), "{calls}");
    assert!(
        calls.contains("cargo nextest run --retries 2 --flaky-result pass --locked"),
        "{calls}"
    );
    // libtest's variable: the step sees the caller's, never the saved one.
    let tools = FakeTools::new();
    let (_, summary) = affected_run(&fx, &tools, &slots, false, &[("RUST_TEST_THREADS", "8")]);
    assert!(summary.contains(" test-threads=8 "), "{summary}");
    let calls = tools.calls();
    assert!(calls.contains(" RTT=8"), "{calls}");
    assert!(!calls.contains(" RTT=2"), "{calls}");
}

#[test]
fn res_ac8_a_file_that_cannot_be_used_leaves_check_affected_at_four_and_says_so() {
    let cases: [(&str, &[u8]); 5] = [
        ("not json", b"{not json"),
        ("an array", b"[2]"),
        ("zero", br#"{"test_threads": 0}"#),
        ("text", br#"{"test_threads": "2"}"#),
        ("a fraction", br#"{"test_threads": 1.5}"#),
    ];
    for (what, bytes) in cases {
        // A repository of its own each time, so no earlier passed check is reused.
        let fx = Affected::new();
        let slots = affected_slots(Some(bytes));
        let tools = FakeTools::new();
        let (out, summary) = affected_run(&fx, &tools, &slots, true, &[]);
        assert!(summary.contains(" test-threads=4 "), "{what}: {summary}");
        assert!(
            tools.calls().contains("--flaky-result pass -j 4 --locked"),
            "{what}: {}",
            tools.calls()
        );
        let lines = resources_lines(&out);
        assert_eq!(lines.len(), 1, "{what}: {}", said(&out));
        assert!(lines[0].contains("not used"), "{what}: {}", lines[0]);
        assert!(!lines[0].contains(" exited "), "{what}: {}", lines[0]);
    }
    // A link in place of the file is not followed either.
    let fx = Affected::new();
    let slots = affected_slots(None);
    write_file(slots.path(), "real.json", br#"{"test_threads": 2}"#);
    std::os::unix::fs::symlink(
        slots.path().join("real.json"),
        slots.path().join(RESOURCES_FILE),
    )
    .unwrap();
    let tools = FakeTools::new();
    let (out, summary) = affected_run(&fx, &tools, &slots, true, &[]);
    assert!(summary.contains(" test-threads=4 "), "{summary}");
    assert_eq!(resources_lines(&out).len(), 1, "{}", said(&out));
}

#[test]
fn res_ac8_the_threads_of_the_slot_tools_and_check_affected_agree() {
    // One saved value, two tools: the wrapper and `check affected` hand the same number on.
    let fx = Affected::new();
    let slots = affected_slots(Some(br#"{"test_threads": 3}"#));
    let tools = FakeTools::new();
    let (_, summary) = affected_run(&fx, &tools, &slots, true, &[]);
    assert!(summary.contains(" test-threads=3 "), "{summary}");
    let w = World::new();
    let out = threads_run(&w, Some(slots.path()), &[], &[]);
    assert_eq!(printed(&out), "nextest=[3] libtest=[3]", "{}", said(&out));
    assert_eq!(tools.test_calls().len(), 1, "{}", tools.calls());
}

// AC-9: the project's `resources.max_slots` narrows the slot range of a hold. A real wrapper runs
// in a temporary git repository that holds the profile, with a temporary HOME and cache folder and
// a slot folder of its own. Its `limits.json` gives the machine three slots: a lane's range is the
// two below the top slot, and a project may hold two at once, so a first holder leaves a free slot
// for a second one unless the profile narrows the range. Waits are bounded by log markers; nothing
// real is read.

/// The slots the machine of an AC-9 case has.
const MACHINE_SLOTS: usize = 3;

/// How long a caller that should start (or queue) at once may take before the case fails.
const AT_ONCE: Duration = Duration::from_secs(20);

/// The longest a wrapper that should end may take.
const HANG: Duration = Duration::from_secs(120);

/// A wrapper in a process group of its own, killed with its command on drop.
struct Running {
    child: Option<Child>,
    group: i32,
}

impl Running {
    /// Waits for the wrapper, bounded by the hang guard, and returns its output.
    fn finish(mut self) -> Output {
        let mut child = self.child.take().unwrap();
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(
                start.elapsed() < HANG,
                "hang guard: the wrapper did not end"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        child.wait_with_output().unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // SAFETY: kill(2) on a process group this test created; ESRCH when it is already gone.
        unsafe { libc::kill(-self.group, libc::SIGKILL) };
        if let Some(mut c) = self.child.take() {
            let _ = c.wait();
        }
    }
}

/// Waits until `cond` holds; fails with `why` after [`AT_ONCE`].
fn wait_within(why: &str, mut cond: impl FnMut() -> bool) {
    let start = Instant::now();
    while !cond() {
        assert!(start.elapsed() < AT_ONCE, "{why}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn read_text(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// A throwaway repository with one commit at `<parent>/<name>`: `git init` comes first and its
/// result is checked before anything else runs. Returns the real path of the repository.
fn git_repo(parent: &std::path::Path, name: &str) -> PathBuf {
    let repo = parent.join(name);
    std::fs::create_dir_all(&repo).unwrap();
    common::git::git_in(&repo, &["init", "-q"]);
    assert!(
        repo.join(".git").exists(),
        "git init made no .git in {}",
        repo.display()
    );
    common::git::git_in(&repo, &["commit", "-q", "--allow-empty", "-m", "first"]);
    std::fs::canonicalize(&repo).unwrap()
}

/// The bytes of a project profile, with a `resources` value when one is given.
fn profile_bytes(resources: Option<Value>) -> Vec<u8> {
    let mut profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "interview_revision": "r1"
    });
    if let Some(resources) = resources {
        profile["resources"] = resources;
    }
    serde_json::to_vec(&profile).unwrap()
}

/// The profile of a project that caps its slots at `max_slots`.
fn capped(max_slots: Value) -> Vec<u8> {
    profile_bytes(Some(json!({ "max_slots": max_slots })))
}

/// Where a project keeps its profile, under `root`.
fn profile_file(root: &std::path::Path) -> PathBuf {
    root.join(moai_cli::PROJECT_STATE_DIR).join("project.yaml")
}

/// A temporary HOME, and a temporary folder holding a slot folder (three slots) and a git
/// repository whose profile file is `profile` (no file for `None`).
struct Narrow {
    home: TempDir,
    root: TempDir,
    repo: PathBuf,
}

impl Narrow {
    fn new(profile: Option<&[u8]>) -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let limits = format!(r#"{{"max":{MACHINE_SLOTS}}}"#);
        write_file(&root.path().join("slots"), "limits.json", limits.as_bytes());
        let repo = git_repo(root.path(), "repo");
        if let Some(bytes) = profile {
            let file = profile_file(&repo);
            write_file(file.parent().unwrap(), "project.yaml", bytes);
        }
        Narrow { home, root, repo }
    }

    fn slots(&self) -> PathBuf {
        self.root.path().join("slots")
    }

    /// A wrapper command with the temporary HOME and cache folder, a plain PATH and roomy machine
    /// numbers.
    fn command(&self) -> Command {
        let mut c = Command::new(EXE);
        c.clean_env()
            .env("HOME", self.home.path())
            .env("XDG_CACHE_HOME", self.home.path().join("cache"))
            .env("PATH", "/usr/bin:/bin")
            .env("MOAI_TEST_MACHINE", ROOMY);
        c
    }

    /// `heavy-slot-acquire <flags> --name <name> --dir <slots> -- /bin/sh -c <script>`, started in
    /// `cwd`, its stdout going to the file `stdout`.
    fn start(
        &self,
        cwd: &std::path::Path,
        flags: &[&str],
        name: &str,
        script: &str,
        stdout: &std::path::Path,
    ) -> Running {
        let mut c = self.command();
        c.current_dir(cwd)
            .arg("heavy-slot-acquire")
            .args(flags)
            .args(["--name", name, "--dir"])
            .arg(self.slots())
            .args(["--", "/bin/sh", "-c", script])
            .stdin(Stdio::null())
            .stdout(std::fs::File::create(stdout).unwrap())
            .stderr(Stdio::piped())
            .process_group(0);
        let child = c.spawn().unwrap();
        let group = child.id() as i32;
        Running {
            child: Some(child),
            group,
        }
    }

    /// One caller that takes a free slot, runs `script` and ends: its output.
    fn alone(&self, cwd: &std::path::Path, script: &str) -> Output {
        let out = self.root.path().join("alone-out");
        let run = self.start(cwd, &[], "alone", script, &out);
        let mut output = run.finish();
        assert!(output.status.success(), "{}", said(&output));
        // The wrapper's stdout went to the file, so the command's own output is read from there.
        output.stdout = std::fs::read(&out).unwrap();
        output
    }

    /// The slots held in the slot folder (the `--short` one when `short`): (slot, holder name).
    fn held(&self, short: bool) -> Vec<(u64, String)> {
        let dir = if short {
            self.root.path().join("slots-short")
        } else {
            self.slots()
        };
        let out = self
            .command()
            .args(["heavy-slot-status", "--dir"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", said(&out));
        let status: Value = serde_json::from_slice(&out.stdout).unwrap();
        status["result"]["held"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| {
                (
                    h["slot"].as_u64().unwrap(),
                    h["name"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }
}

/// What a second caller met while a first one held a slot.
struct Pair {
    /// The slot the first holder took.
    first_slot: u64,
    /// Whether the second caller queued (printed a waiting line) before it took a slot.
    second_waited: bool,
    /// The second caller's output once it ended.
    second: Output,
}

/// A first holder takes a slot and keeps it; then a second caller asks for one in the same
/// folder, both started in `cwd` with `flags`. A second caller that queues is let in once the
/// first holder is gone. Both run `/bin/sh` only, no real work.
fn pair(n: &Narrow, cwd: &std::path::Path, flags: &[&str]) -> Pair {
    let ready = n.root.path().join("ready");
    let ran = n.root.path().join("ran");
    let release = n.root.path().join("release");
    // The first holder keeps its slot until the release marker appears (at most about two
    // minutes, so a holder that outlives the test ends by itself).
    let first = n.start(
        cwd,
        flags,
        "first",
        &format!(
            "touch '{}'; i=0; while [ ! -e '{}' ] && [ $i -lt 600 ]; do sleep 0.2; i=$((i+1)); done",
            ready.display(),
            release.display()
        ),
        &n.root.path().join("first-out"),
    );
    wait_within("the first holder never started", || ready.exists());
    let held = n.held(flags.contains(&"--short"));
    assert_eq!(held.len(), 1, "{held:?}");
    let out = n.root.path().join("second-out");
    let second = n.start(
        cwd,
        flags,
        "second",
        &format!("touch '{}'", ran.display()),
        &out,
    );
    wait_within("the second caller neither started nor queued", || {
        ran.exists() || read_text(&out).contains("heavy-slot: waiting")
    });
    let second_waited = read_text(&out).contains("heavy-slot: waiting");
    if second_waited {
        assert!(
            !ran.exists(),
            "the second caller ran while it was queued: {}",
            read_text(&out)
        );
    }
    // The first holder ends, so its slot comes free for a second caller that queued.
    std::fs::write(&release, b"").unwrap();
    let second = second.finish();
    let first = first.finish();
    assert!(first.status.success(), "{}", said(&first));
    Pair {
        first_slot: held[0].0,
        second_waited,
        second,
    }
}

/// The lines of a wrapper's stderr that speak of the project's cap.
fn cap_lines(out: &Output) -> Vec<String> {
    said(out)
        .lines()
        .filter(|l| l.contains("resources.max_slots"))
        .map(str::to_string)
        .collect()
}

/// The lines of a wrapper's stderr that the wrapper itself printed.
fn wrapper_lines(out: &Output) -> usize {
    said(out)
        .lines()
        .filter(|l| l.starts_with("heavy-slot:"))
        .count()
}

/// The slot a caller named in its stderr, as `slot <n> taken by <name>`.
fn took(out: &Output, slot: u64, name: &str) -> bool {
    said(out).contains(&format!("slot {slot} taken by {name}"))
}

#[test]
fn res_ac9_a_narrowed_project_waits_where_an_unnarrowed_one_takes_a_slot() {
    // Without the key the first holder takes the highest slot of the lane range (1), so slot 0 is
    // free and the second caller starts at once.
    let plain = Narrow::new(Some(&profile_bytes(None)));
    let p = pair(&plain, &plain.repo, &[]);
    assert_eq!(p.first_slot, 1);
    assert!(!p.second_waited, "{}", said(&p.second));
    assert!(took(&p.second, 0, "second"), "{}", said(&p.second));
    // With `max_slots` 1 the range is slot 0 alone: the first holder takes it and the second
    // caller waits for it, then takes it when the first holder ends.
    let narrowed = Narrow::new(Some(&capped(json!(1))));
    let p = pair(&narrowed, &narrowed.repo, &[]);
    assert_eq!(p.first_slot, 0);
    assert!(p.second_waited, "{}", said(&p.second));
    assert!(p.second.status.success(), "{}", said(&p.second));
    assert!(took(&p.second, 0, "second"), "{}", said(&p.second));
    assert!(cap_lines(&p.second).is_empty(), "{}", said(&p.second));
}

#[test]
fn res_ac9_a_value_as_large_as_the_range_or_larger_changes_nothing() {
    // The lane range of this machine is two slots: 2 is its size (the last value that changes
    // nothing), and the machine's own count, a larger one and the largest the profile takes
    // change nothing either.
    for value in [2, MACHINE_SLOTS as u64, 5, u64::from(u32::MAX)] {
        let n = Narrow::new(Some(&capped(json!(value))));
        let p = pair(&n, &n.repo, &[]);
        assert_eq!(p.first_slot, 1, "max_slots {value}");
        assert!(!p.second_waited, "max_slots {value}: {}", said(&p.second));
        assert!(took(&p.second, 0, "second"), "max_slots {value}");
        assert!(cap_lines(&p.second).is_empty(), "max_slots {value}");
    }
    // The same at the function the hold asks: a value is never a wider range, and the first value
    // below the range's size narrows it.
    let n = Narrow::new(Some(&capped(json!(5))));
    let ask = |range: std::ops::Range<usize>| {
        heavy_slot::narrowed_offer(range, false, false, Some(&n.repo)).0
    };
    assert_eq!(ask(0..1), 0..1);
    assert_eq!(ask(0..2), 0..2);
    assert_eq!(ask(0..5), 0..5);
    assert_eq!(ask(0..9), 0..5);
    let n = Narrow::new(Some(&capped(json!(1))));
    assert_eq!(
        heavy_slot::narrowed_offer(0..2, false, false, Some(&n.repo)),
        (0..1, None)
    );
}

#[test]
fn res_ac9_a_landing_and_a_short_run_are_never_narrowed() {
    let n = Narrow::new(Some(&capped(json!(1))));
    let ordinary = heavy_slot::narrowed_offer(0..2, false, false, Some(&n.repo));
    assert_eq!(ordinary, (0..1, None), "an ordinary run is narrowed");
    for (landing, short) in [(true, false), (false, true), (true, true)] {
        let got = heavy_slot::narrowed_offer(0..2, landing, short, Some(&n.repo));
        assert_eq!(got, (0..2, None), "landing {landing}, short {short}");
    }
    // Neither reads the profile: an unreadable one gives them no line, an ordinary run one.
    let broken = Narrow::new(Some(b"{not json"));
    for (landing, short) in [(true, false), (false, true)] {
        let got = heavy_slot::narrowed_offer(0..2, landing, short, Some(&broken.repo));
        assert_eq!(got, (0..2, None), "landing {landing}, short {short}");
    }
    let (range, line) = heavy_slot::narrowed_offer(0..2, false, false, Some(&broken.repo));
    assert_eq!(range, 0..2);
    assert!(line.is_some());
    // A caller outside a repository has no project folder: nothing to read, nothing said.
    assert_eq!(
        heavy_slot::narrowed_offer(0..2, false, false, None),
        (0..2, None)
    );
}

#[test]
fn res_ac9_a_short_run_takes_its_two_slots_under_a_narrowing_profile() {
    // The `--short` folder keeps two slots whatever the profile says: the first holder takes the
    // higher one and the second caller starts at once, as it does without the key.
    for profile in [profile_bytes(None), capped(json!(1))] {
        let n = Narrow::new(Some(&profile));
        let p = pair(&n, &n.repo, &["--short"]);
        assert_eq!(p.first_slot, 1);
        assert!(!p.second_waited, "{}", said(&p.second));
        assert!(took(&p.second, 0, "second"), "{}", said(&p.second));
        assert!(cap_lines(&p.second).is_empty(), "{}", said(&p.second));
    }
}

#[test]
fn res_ac9_the_build_jobs_cap_is_not_larger_than_without_the_key() {
    let jobs = |profile: Option<Vec<u8>>| -> usize {
        let n = Narrow::new(profile.as_deref());
        let out = n.alone(&n.repo, r#"echo "$CARGO_BUILD_JOBS""#);
        printed(&out).parse().unwrap_or_else(|_| {
            panic!("no build jobs number: {} {}", printed(&out), said(&out));
        })
    };
    // What the run gets with no key is the cap of the machine's slot count, as today.
    let without = jobs(Some(profile_bytes(None)));
    assert_eq!(without, heavy_slot::build_jobs_cap(MACHINE_SLOTS));
    for value in [1, 2, 5] {
        let with = jobs(Some(capped(json!(value))));
        assert!(with <= without, "max_slots {value}: {with} > {without}");
        assert_eq!(with, without, "max_slots {value}");
    }
}

#[test]
fn res_ac9_zero_leaves_the_range_and_says_why_once() {
    let n = Narrow::new(Some(&capped(json!(0))));
    let p = pair(&n, &n.repo, &[]);
    assert_eq!(p.first_slot, 1);
    assert!(!p.second_waited, "{}", said(&p.second));
    assert!(took(&p.second, 0, "second"), "{}", said(&p.second));
    let lines = cap_lines(&p.second);
    assert_eq!(lines.len(), 1, "{}", said(&p.second));
    assert!(lines[0].contains("is 0"), "{}", lines[0]);
    assert!(!lines[0].contains(" exited "), "{}", lines[0]);
    // A caller alone says it once too.
    let alone = Narrow::new(Some(&capped(json!(0))));
    let out = alone.alone(&alone.repo, "true");
    assert_eq!(cap_lines(&out).len(), 1, "{}", said(&out));
}

#[test]
fn res_ac9_a_profile_that_cannot_be_read_leaves_the_range_and_says_why_once() {
    let broken: [(&str, Vec<u8>); 4] = [
        ("not a profile", b"{not json".to_vec()),
        ("resources is not an object", profile_bytes(Some(json!(5)))),
        ("a negative value", capped(json!(-1))),
        (
            "a mistyped name",
            profile_bytes(Some(json!({ "max_slot": 1 }))),
        ),
    ];
    for (what, bytes) in broken {
        let n = Narrow::new(Some(&bytes));
        // The reason is the profile code's own: the line carries it as it is.
        let why = moai_cli::profile::project_resources_max_slots(&n.repo)
            .expect_err("the case must be a profile that cannot be read");
        let p = pair(&n, &n.repo, &[]);
        assert_eq!(p.first_slot, 1, "{what}");
        assert!(!p.second_waited, "{what}: {}", said(&p.second));
        assert!(took(&p.second, 0, "second"), "{what}: {}", said(&p.second));
        let lines = cap_lines(&p.second);
        assert_eq!(lines.len(), 1, "{what}: {}", said(&p.second));
        assert!(lines[0].contains(&why), "{what}: {} / {why}", lines[0]);
        assert!(!lines[0].contains(" exited "), "{what}: {}", lines[0]);
        let alone = Narrow::new(Some(&bytes));
        let out = alone.alone(&alone.repo, "true");
        assert_eq!(cap_lines(&out).len(), 1, "{what}: {}", said(&out));
    }
}

#[test]
fn res_ac9_a_missing_profile_and_a_profile_without_the_key_say_nothing() {
    let cases: [(&str, Option<Vec<u8>>); 3] = [
        ("no profile file", None),
        ("a profile without the key", Some(profile_bytes(None))),
        (
            "an empty resources object",
            Some(profile_bytes(Some(json!({})))),
        ),
    ];
    let mut counts = Vec::new();
    for (what, profile) in cases {
        let n = Narrow::new(profile.as_deref());
        let p = pair(&n, &n.repo, &[]);
        assert_eq!(p.first_slot, 1, "{what}");
        assert!(!p.second_waited, "{what}: {}", said(&p.second));
        assert!(took(&p.second, 0, "second"), "{what}: {}", said(&p.second));
        assert!(
            cap_lines(&p.second).is_empty(),
            "{what}: {}",
            said(&p.second)
        );
        assert!(
            !said(&p.second).contains("profile"),
            "{what}: {}",
            said(&p.second)
        );
        counts.push(wrapper_lines(&p.second));
    }
    // No extra line of any kind against the run that has no profile file.
    assert!(counts.iter().all(|c| *c == counts[0]), "{counts:?}");
}

#[test]
fn res_ac9_the_profile_of_the_main_checkout_is_the_one_read() {
    // The profile sits in the main checkout only (it is not tracked): a run from a linked
    // worktree of that repository reads it there and is narrowed.
    let n = Narrow::new(Some(&capped(json!(1))));
    let linked = n.root.path().join("linked");
    common::git::git_in(
        &n.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "lane",
            linked.to_str().unwrap(),
        ],
    );
    assert!(linked.join(".git").exists());
    assert!(!profile_file(&linked).exists());
    let p = pair(&n, &linked, &[]);
    assert_eq!(p.first_slot, 0);
    assert!(p.second_waited, "{}", said(&p.second));

    // A profile in the linked worktree only is not read: the project is the main checkout.
    let n = Narrow::new(None);
    let linked = n.root.path().join("linked");
    common::git::git_in(
        &n.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "lane",
            linked.to_str().unwrap(),
        ],
    );
    write_file(
        profile_file(&linked).parent().unwrap(),
        "project.yaml",
        &capped(json!(1)),
    );
    let p = pair(&n, &linked, &[]);
    assert_eq!(p.first_slot, 1);
    assert!(!p.second_waited, "{}", said(&p.second));
    assert!(cap_lines(&p.second).is_empty(), "{}", said(&p.second));

    // A profile under HOME is never read.
    let n = Narrow::new(None);
    write_file(
        profile_file(n.home.path()).parent().unwrap(),
        "project.yaml",
        &capped(json!(1)),
    );
    let p = pair(&n, &n.repo, &[]);
    assert_eq!(p.first_slot, 1);
    assert!(!p.second_waited, "{}", said(&p.second));
    assert!(cap_lines(&p.second).is_empty(), "{}", said(&p.second));
}

// The landing exemption through the real wiring (SPEC-20261128 AC-9): the exemption is asked at
// `narrowed_offer` directly above, so a hold that handed the function the wrong `front` would
// pass every test here. A registered leader session's `--full` run of `check affected` is the
// landing of a hold in a repository whose profile caps `resources.max_slots` at 1: it keeps its
// `--max 2` range and takes slot 1, the top slot of that range, while the same run without the
// leader session queues in arrival order, is narrowed and can only take slot 0. The registry the
// leader is confirmed against lives in the repository's own git folder, so each run confirms in
// its own world.

/// A host session id in the shape the registry accepts (the front tests' leader id).
const LEADER: &str = "11111111-1111-4111-8111-111111111111";

impl Narrow {
    /// A Narrow whose repository also holds the smallest project a `check affected` run needs:
    /// the fixture of [`Affected`] in a base commit and a change commit on top of it, with the
    /// range between them. `Narrow::new` writes the profile before the commits, so the base
    /// commit carries it; the change commit does not touch it, and the narrowing reads the
    /// profile from the working tree, so the tracked copy changes nothing.
    fn with_project() -> (Narrow, String) {
        use common::git::{git, git_in};
        let n = Narrow::new(Some(&capped(json!(1))));
        for (rel, text) in [
            ("README.md", "x\n"),
            ("Cargo.toml", common::FIXTURE_MANIFEST),
            ("src/update_models.rs", "// a\n"),
            ("tests/update_command_cli.rs", "fn main() {}\n"),
            ("tests/home_isolation_scan.rs", "fn main() {}\n"),
            ("tests/common/mod.rs", "// helper\n"),
            (
                "tools/repo_scans.json",
                r#"{"about":"fixture","scans":[
  {"id":"home","checks":["cargo test --offline --locked --test home_isolation_scan"]}]}"#,
            ),
        ] {
            write_file(&n.repo, rel, text.as_bytes());
        }
        git_in(&n.repo, &["add", "-A"]);
        git_in(&n.repo, &["commit", "-q", "-m", "base"]);
        let base = git(&n.repo, &["rev-parse", "HEAD"]);
        write_file(&n.repo, "src/update_models.rs", b"// b\n");
        git_in(&n.repo, &["add", "-A"]);
        git_in(&n.repo, &["commit", "-q", "-m", "change"]);
        let head = git(&n.repo, &["rev-parse", "HEAD"]);
        (n, format!("{base}..{head}"))
    }
}

/// The fake tools of a `check affected` run: the AC-8 fakes of [`FakeTools`], plus the `python3`
/// fake the front tests put on their PATH — no step of this fixture calls it, and a call that
/// ever did would land in the call log instead of reaching the machine's own interpreter.
fn check_tools() -> FakeTools {
    let tools = FakeTools::new();
    let py = tools.dir.path().join("python3");
    std::fs::write(
        &py,
        "#!/bin/sh\necho \"python3 $*\" >> \"$FAKE_CALLS\"\nexit 0\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&py, std::fs::Permissions::from_mode(0o755)).unwrap();
    tools
}

/// Registers the leader session `sid` of the repository of `n`, the way the front tests do.
fn register_leader(n: &Narrow, sid: &str) {
    let out = n
        .command()
        .env("CLAUDE_CODE_SESSION_ID", sid)
        .args(["session-register", "--name", "leader", "--mode", "leader"])
        .arg(&n.repo)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", said(&out));
}

/// One `check affected <range> --full --max 2` run of the project in `n`, made by the session
/// `sid` (`None`: with no session id at all) with the fake tools on its PATH. The run starts in
/// the repository, in a process group of its own, bounded by the hang guard of [`Running`]; its
/// output and its log folder come back together.
fn full_check(n: &Narrow, tools: &FakeTools, range: &str, sid: Option<&str>) -> (Output, PathBuf) {
    let logs = n.root.path().join("check-out");
    std::fs::create_dir_all(&logs).unwrap();
    let mut c = n.command();
    c.current_dir(&n.repo)
        .env("PATH", tools.path())
        .env("FAKE_CALLS", tools.dir.path().join("calls.log"))
        .arg("check")
        .arg("affected")
        .arg(range)
        .args(["--dir"])
        .arg(&n.repo)
        .args(["--slot-dir"])
        .arg(n.slots())
        .args(["--out"])
        .arg(&logs)
        .args(["--max", "2"])
        .arg("--full");
    if let Some(sid) = sid {
        c.env("CLAUDE_CODE_SESSION_ID", sid);
    }
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let child = c.spawn().unwrap();
    let group = child.id() as i32;
    let run = Running {
        child: Some(child),
        group,
    };
    (run.finish(), logs)
}

#[test]
fn res_ac9_a_leader_full_run_keeps_its_two_slots_where_the_same_run_without_one_is_narrowed() {
    // The two runs share nothing: the second has its own repository, registry and slot folder,
    // so the first can leave nothing behind that the second reads.
    let (n, range) = Narrow::with_project();
    let tools = check_tools();
    register_leader(&n, LEADER);
    let (out, logs) = full_check(&n, &tools, &range, Some(LEADER));
    assert!(out.status.success(), "{} / {}", printed(&out), said(&out));
    let log = read_text(&logs.join("heavy-slot.log"));
    assert!(
        log.contains("front place"),
        "not the landing's place: {log}"
    );
    assert!(
        log.contains("slot 1 taken by check-affected"),
        "the landing did not keep its two slots: {log}"
    );
    assert!(
        !log.contains("slot 0 taken by check-affected"),
        "the landing was narrowed: {log}"
    );

    let (n, range) = Narrow::with_project();
    let tools = check_tools();
    let (out, logs) = full_check(&n, &tools, &range, None);
    assert!(out.status.success(), "{} / {}", printed(&out), said(&out));
    let log = read_text(&logs.join("heavy-slot.log"));
    assert!(log.contains("arrival order"), "not an ordinary run: {log}");
    assert!(
        log.contains("slot 0 taken by check-affected"),
        "the run without the leader session was not narrowed to one slot: {log}"
    );
    assert!(
        !log.contains("slot 1 taken by check-affected"),
        "the run without the leader session kept two slots: {log}"
    );
}

// AC-10 (REQ-16): one line right after the taken line names the settings a slot run applies
// and where each came from. The taken line itself stays byte for byte as it was, and the new
// line is a separate line on the channel the site already uses: stderr for the wrapper, the
// slot log for `check affected`, `check fast` and `audit-prep`.

/// The taken line of `name` (taken or inherited) and the settings line that follows it: the
/// two lines of `text`, taken first, failing when the settings line is not right behind.
fn taken_then_settings(text: &str, name: &str) -> (String, String) {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.contains(name) && (l.contains("taken by") || l.contains("it inherited")))
        .unwrap_or_else(|| panic!("no taken line for {name} in\n{text}"));
    let settings = lines
        .get(at + 1)
        .filter(|l| l.starts_with("heavy-slot: settings "))
        .unwrap_or_else(|| panic!("no settings line after {:?} in\n{text}", lines[at]));
    (lines[at].to_string(), settings.to_string())
}

/// One wrapper run of `n` in `cwd` with `flags` and `env`, running `script`: its output.
fn run_in(
    n: &Narrow,
    cwd: &std::path::Path,
    flags: &[&str],
    env: &[(&str, &str)],
    script: &str,
) -> Output {
    n.command()
        .envs(env.iter().copied())
        .current_dir(cwd)
        .arg("heavy-slot-acquire")
        .args(flags)
        .args(["--name", "ac10", "--dir"])
        .arg(n.slots())
        .args(["--", "/bin/sh", "-c", script])
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// A fake `cargo` (it answers the `nextest --version` probe) and `rustfmt`, every call logged
/// to `$FAKE_CALLS`: the folder (kept alive by the caller) and the `PATH` value.
fn ac10_fakes() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let cargo = "#!/bin/sh\n\
        echo \"$*\" >> \"$FAKE_CALLS\"\n\
        if [ \"$1 $2\" = \"nextest --version\" ]; then echo 'cargo-nextest 0.9.0'; fi\n\
        exit 0\n";
    for (name, text) in [("cargo", cargo), ("rustfmt", "#!/bin/sh\nexit 0\n")] {
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let git_dir = Command::new("sh")
        .args(["-c", "dirname \"$(command -v git)\""])
        .output()
        .unwrap();
    let path = format!(
        "{}:{}:/usr/bin:/bin",
        dir.path().display(),
        String::from_utf8_lossy(&git_dir.stdout).trim()
    );
    (dir, path)
}

/// The `check fast` fixture of the floor tests: a repository whose base commit carries every
/// ledger file and whose second commit changes one document, so the run has a range to check.
fn fast_repo() -> (tempfile::TempDir, String) {
    use common::git::{git, git_ok};
    use moai_cli::check_fast::{self, Entry};
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git_ok(p, &["init", "-q", "-b", "main"]);
    git_ok(p, &["config", "user.email", "t@example.invalid"]);
    git_ok(p, &["config", "user.name", "t"]);
    write_file(p, "Cargo.toml", b"[package]\nname = \"fixture\"\n");
    write_file(p, "README.md", b"fixture\n");
    write_file(
        p,
        "tests/areas.toml",
        b"[areas]\ncard = [\"card\"]\nspec = [\"check\", \"repo\"]\n\n[solo]\nfiles = []\n",
    );
    let mut lib = String::new();
    for e in check_fast::LEDGER {
        match e {
            Entry::Target(name) => write_file(p, &format!("tests/{name}.rs"), b"fn main() {}\n"),
            Entry::Tests(name, fns) => {
                let text: String = fns.iter().map(|f| format!("fn {f}() {{}}\n")).collect();
                write_file(p, &format!("tests/{name}.rs"), text.as_bytes());
            }
            Entry::Lib(path) => {
                lib.push_str(&format!(
                    "fn {}() {{}}\n",
                    path.rsplit("::").next().unwrap()
                ));
            }
        }
    }
    write_file(p, "src/check_affected.rs", lib.as_bytes());
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "base"]);
    let base = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    write_file(p, "docs/note.md", b"a note\n");
    git_ok(p, &["add", "-A"]);
    git_ok(p, &["commit", "-q", "-m", "change"]);
    let head = git(p, &["rev-parse", "HEAD"]).trim().to_string();
    (dir, format!("{base}..{head}"))
}

#[test]
fn res_ac10_a_taken_slot_prints_the_settings_right_after_the_taken_line() {
    let n = Narrow::new(Some(&capped(json!(1))));
    let out = n.alone(&n.repo, "true");
    let (taken, settings) = taken_then_settings(&said(&out), "alone");
    // The taken line is byte for byte the documented one; the settings line follows it. The
    // profile caps the slots at 1, so the only slot of the range is slot 0.
    assert_eq!(taken, "heavy-slot: slot 0 taken by alone", "{taken}");
    assert_eq!(
        settings,
        format!(
            "heavy-slot: settings slots=3 (limits.json) cap=1 (profile) floor=50GB (default) test-threads=4 (default) build-jobs={} (slot-derived)",
            heavy_slot::build_jobs_cap(3)
        ),
        "{}",
        said(&out)
    );
    assert!(!settings.contains(" exited "), "{settings}");
}

#[test]
fn res_ac10_the_sources_name_the_file_the_flag_or_the_default_that_decided() {
    let n = Narrow::new(Some(&capped(json!(1))));
    // The saved threads decide, and the limits file's floor wins over the caller's looser
    // flag, while the caller's tighter `--max` wins over the file's slot count.
    write_file(&n.slots(), RESOURCES_FILE, br#"{"test_threads":2}"#);
    write_file(
        &n.slots(),
        heavy_slot::LIMITS_FILE,
        br#"{"max":3,"min_free_gb":70}"#,
    );
    let out = run_in(
        &n,
        &n.repo,
        &["--max", "2", "--min-free-gb", "60"],
        &[],
        "true",
    );
    assert!(out.status.success(), "{}", said(&out));
    let (_, settings) = taken_then_settings(&said(&out), "ac10");
    assert_eq!(
        settings,
        format!(
            "heavy-slot: settings slots=2 (--max) cap=1 (profile) floor=70GB (limits.json) test-threads=2 (resources.json) build-jobs={} (slot-derived)",
            heavy_slot::build_jobs_cap(2)
        ),
        "{}",
        said(&out)
    );
    // A looser `--max` leaves the file's count in force: the file is named.
    let out = run_in(&n, &n.repo, &["--max", "9"], &[], "true");
    let (_, settings) = taken_then_settings(&said(&out), "ac10");
    assert!(settings.contains("slots=3 (limits.json)"), "{settings}");
    assert!(settings.contains("floor=70GB (limits.json)"), "{settings}");
    // The caller's own variable wins and is named, nextest's first; a value that carries the
    // words of an exit line is printed without them.
    let out = run_in(
        &n,
        &n.repo,
        &[],
        &[("NEXTEST_TEST_THREADS", "7 exited 8")],
        "true",
    );
    let (_, settings) = taken_then_settings(&said(&out), "ac10");
    assert!(
        settings.contains("test-threads=7 ended 8 (NEXTEST_TEST_THREADS)"),
        "{settings}"
    );
    assert!(!settings.contains(" exited "), "{settings}");
    // Outside a repository the project cap cannot be told.
    let plain = n.root.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let out = run_in(&n, &plain, &[], &[], "true");
    let (_, settings) = taken_then_settings(&said(&out), "ac10");
    assert!(settings.contains("cap=none (unknown)"), "{settings}");
    assert!(!settings.contains("profile"), "{settings}");
}

#[test]
fn res_ac10_check_affected_writes_the_settings_line_after_the_taken_line() {
    let (n, range) = Narrow::with_project();
    let tools = check_tools();
    let (out, logs) = full_check(&n, &tools, &range, None);
    assert!(out.status.success(), "{} / {}", printed(&out), said(&out));
    let log = read_text(&logs.join("heavy-slot.log"));
    let (taken, settings) = taken_then_settings(&log, "check-affected");
    assert_eq!(taken, "heavy-slot: slot 0 taken by check-affected", "{log}");
    assert_eq!(
        settings,
        format!(
            "heavy-slot: settings slots=2 (--max) cap=1 (profile) floor=50GB (default) test-threads=4 (default) build-jobs={} (slot-derived)",
            heavy_slot::build_jobs_cap(2)
        ),
        "{log}"
    );
    assert!(!settings.contains(" exited "), "{log}");
}

#[test]
fn res_ac10_check_fast_writes_the_settings_line_after_the_taken_line() {
    let (repo, range) = fast_repo();
    let slots = tempfile::tempdir().unwrap();
    write_file(
        slots.path(),
        heavy_slot::LIMITS_FILE,
        br#"{"max":2,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    );
    let (_tools, path) = ac10_fakes();
    let home = tempfile::tempdir().unwrap();
    let out_dir = repo.path().join("check-fast-out");
    let log = repo.path().join("calls.log");
    let out = Command::new(EXE)
        .clean_env()
        .env("HOME", home.path())
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .env("PATH", &path)
        .env("FAKE_CALLS", &log)
        .env("MOAI_TEST_MACHINE", ROOMY)
        .args(["check", "fast", &range, "--dir"])
        .arg(repo.path())
        .arg("--slot-dir")
        .arg(slots.path())
        .arg("--out")
        .arg(&out_dir)
        .current_dir(repo.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {} / {}",
            String::from_utf8_lossy(&out.stdout),
            said(&out)
        )
    });
    assert_eq!(v["ok"], true, "{v} / {}", said(&out));
    let log = read_text(&out_dir.join("heavy-slot.log"));
    let (taken, settings) = taken_then_settings(&log, "check-fast");
    assert_eq!(taken, "heavy-slot: slot 0 taken by check-fast", "{log}");
    assert_eq!(
        settings,
        format!(
            "heavy-slot: settings slots=2 (limits.json) cap=none (unknown) floor=0GB (limits.json) test-threads=4 (default) build-jobs={} (slot-derived)",
            heavy_slot::build_jobs_cap(2)
        ),
        "{log}"
    );
    assert!(!settings.contains(" exited "), "{log}");
}

/// One `audit-prep` run in a throwaway repository with a fake `cargo`, the machine text being
/// `machine`. The folders stay alive with the struct so the caller can read the slot log.
struct AuditPrepRun {
    out: Output,
    root: std::path::PathBuf,
    _dir: tempfile::TempDir,
    _slots: tempfile::TempDir,
    _tools: tempfile::TempDir,
    _home: tempfile::TempDir,
}

fn audit_prep_run(machine: &str) -> AuditPrepRun {
    // The audit-prep fixture of the floor tests: a one-commit repository and a fake `cargo`.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    write_file(&root, "Cargo.toml", b"[package]\nname = \"x\"\n");
    write_file(&root, "src/lib.rs", b"// a\n");
    write_file(&root, ".gitignore", b"/target/\n/.claude/\n");
    common::git::git_ok(&root, &["init", "-q", "-b", "main"]);
    common::git::git_ok(&root, &["config", "user.email", "t@example.invalid"]);
    common::git::git_ok(&root, &["config", "user.name", "t"]);
    common::git::git_ok(&root, &["add", "-A"]);
    common::git::git_ok(&root, &["commit", "-q", "-m", "one"]);
    let head = common::git::git(&root, &["rev-parse", "HEAD"])
        .trim()
        .to_string();
    let slots = tempfile::tempdir().unwrap();
    write_file(
        slots.path(),
        heavy_slot::LIMITS_FILE,
        br#"{"max":2,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    );
    let (tools, path) = ac10_fakes();
    let home = tempfile::tempdir().unwrap();
    let out = Command::new(EXE)
        .clean_env()
        .env("HOME", home.path())
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .env("PATH", &path)
        .env("CARGO", tools.path().join("cargo"))
        .env("FAKE_CALLS", tools.path().join("calls.log"))
        .env("MOAI_TEST_MACHINE", machine)
        .args(["audit-prep", "C-1", "--head", &head, "--project"])
        .arg(&root)
        .arg("--slot-dir")
        .arg(slots.path())
        .current_dir(&root)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    AuditPrepRun {
        out,
        root,
        _dir: dir,
        _slots: slots,
        _tools: tools,
        _home: home,
    }
}

// SPEC-20261128-resource-defaults AC-10: the settings line follows the taken line. The disk
// share is injected (`free_pct=50`), so the host's own free disk never decides the result.
#[test]
fn res_ac10_audit_prep_writes_the_settings_line_after_the_taken_line() {
    let run = audit_prep_run(&format!("{ROOMY},free_pct=50"));
    let (out, root) = (&run.out, &run.root);
    assert!(
        out.status.success(),
        "{} / {}",
        String::from_utf8_lossy(&out.stdout),
        said(out)
    );
    let log =
        read_text(&root.join(".claude/worktrees/audit-1/target/audit-prep-C-1.heavy-slot.log"));
    let (taken, settings) = taken_then_settings(&log, "audit-prep");
    assert_eq!(taken, "heavy-slot: slot 0 taken by audit-prep", "{log}");
    assert_eq!(
        settings,
        format!(
            "heavy-slot: settings slots=2 (limits.json) cap=none (unknown) floor=0GB (limits.json) test-threads=4 (default) build-jobs={} (slot-derived)",
            heavy_slot::build_jobs_cap(2)
        ),
        "{log}"
    );
    assert!(!settings.contains(" exited "), "{log}");
}

// C-1148: the injected free share passes the 10 percent floor of a slot add when it is over it.
#[test]
fn res_floor_an_injected_free_share_over_the_floor_lets_audit_prep_add_the_slot() {
    let run = audit_prep_run(&format!("{ROOMY},free_pct=50"));
    assert!(
        run.out.status.success(),
        "{} / {}",
        String::from_utf8_lossy(&run.out.stdout),
        said(&run.out)
    );
    assert!(
        run.root.join(".claude/worktrees/audit-1").is_dir(),
        "the slot was not added: {}",
        said(&run.out)
    );
}

// C-1148: the injected free share under the 10 percent floor refuses the slot add, and the
// refusal names the injected value, not the host's.
#[test]
fn res_floor_an_injected_free_share_under_the_floor_refuses_audit_prep() {
    let run = audit_prep_run(&format!("{ROOMY},free_pct=9"));
    assert!(
        !run.out.status.success(),
        "{}",
        String::from_utf8_lossy(&run.out.stdout)
    );
    assert!(
        said(&run.out).contains(
            "free disk under the floor: limit 10 percent, free 9 percent; nothing was added"
        ),
        "{}",
        said(&run.out)
    );
    assert!(
        !run.root.join(".claude/worktrees/audit-1").exists(),
        "a refused add left the slot folder"
    );
}

#[test]
fn res_ac10_an_inherited_slot_prints_the_settings_line_too() {
    // No limits file: the defaults are named. The outer holder takes a slot, the inner caller
    // inherits it, and both print the same settings line right after their own taken line.
    let w = World::new();
    w.put(&w.slot_dir(), RESOURCES_FILE, r#"{"test_threads":2}"#);
    let mut c = slot_command(&w, None, &[]);
    c.current_dir(&w.project)
        .args(["--", "/usr/bin/env", "-u", "NEXTEST_TEST_THREADS"])
        .args(["-u", "RUST_TEST_THREADS", EXE])
        .args(["heavy-slot-acquire", "--name", "inner", "--"])
        .args(["/bin/sh", "-c", SHOW_THREADS]);
    let out = c.output().unwrap();
    assert!(out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("it inherited"), "{}", said(&out));
    let (taken, settings) = taken_then_settings(&said(&out), "res-ac8");
    assert_eq!(
        taken,
        "heavy-slot: slot 1 taken by res-ac8",
        "{}",
        said(&out)
    );
    assert_eq!(
        settings,
        format!(
            "heavy-slot: settings slots=3 (default) cap=none (unknown) floor=50GB (default) test-threads=2 (resources.json) build-jobs={} (slot-derived)",
            heavy_slot::build_jobs_cap(3)
        ),
        "{}",
        said(&out)
    );
    let (_, inner) = taken_then_settings(&said(&out), "inner");
    assert!(inner.contains("test-threads=2 (resources.json)"), "{inner}");
    assert_eq!(inner, settings, "the inherited caller says the same");
}

/// The route text of `/moai project`, read from the checkout at run time.
fn project_route() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai/workflows/project.md"),
    )
    .unwrap()
}

/// The one line of the route that holds the resource step of SPEC-20261128-resource-defaults.
fn resource_step(route: &str) -> &str {
    route
        .lines()
        .find(|l| l.starts_with("6c. **Offer the machine's resource defaults"))
        .expect("project.md has the 6c resource step")
}

// SPEC-20261128-resource-defaults AC-11 (REQ-17): the route step shows the values with their
// basis and label, asks between the recommended values (first) and the user's own numbers, and
// sits between the steps 6b and 7, renumbering nothing.
#[test]
fn res_ac11_the_route_step_offers_the_recommended_values_first_and_the_own_numbers_second() {
    let route = project_route();
    let step = resource_step(&route);
    for needle in [
        "`moai resource-plan <project>`",
        "`measured`",
        "`unverified_estimate`",
        "`moai resource-apply <project> --plan-digest <plan_digest> --permission-reference <ref>`",
        "`plan_digest`",
        "their own numbers",
    ] {
        assert!(
            step.contains(needle),
            "the resource step lacks `{needle}`: {step}"
        );
    }
    let recommended = step
        .find("\"This computer's recommended values (Recommended)\"")
        .expect("the recommended option label");
    let own = step
        .find("\"Set the values myself\"")
        .expect("the own-numbers option label");
    assert!(
        recommended < own,
        "the recommended option comes first: {step}"
    );
    let line_of = |marker: &str| {
        route
            .lines()
            .position(|l| l.starts_with(marker))
            .expect(marker)
    };
    let deny = line_of("6b. **Offer the read deny rules");
    let resource = line_of("6c. **Offer the machine's resource defaults");
    let map = line_of("7. **Offer the code map.**");
    assert!(
        deny < resource && resource < map,
        "the resource step sits between 6b and 7, renumbering nothing"
    );
}

// SPEC-20261128-resource-defaults AC-11 (REQ-17): one ask per differing value already in the
// file, `--replace` for the keys the user chose to replace, and the apply writes only the
// chosen keys and never lowers the disk floor in force.
#[test]
fn res_ac11_the_route_step_asks_once_for_each_differing_value_and_applies_only_the_pick() {
    let route = project_route();
    let step = resource_step(&route);
    for needle in [
        "asked once per key",
        "differs from the pick",
        "whether to replace it",
        "--replace",
        "only the chosen keys",
        "never lowers the disk floor in force",
    ] {
        assert!(
            step.contains(needle),
            "the resource step lacks `{needle}`: {step}"
        );
    }
}

// SPEC-20261128-resource-defaults AC-11 (REQ-18): a declined or unanswered question and a
// non-interactive session call no apply command and save nothing; the apply refuses under `CI`.
#[test]
fn res_ac11_the_route_step_applies_nothing_when_the_question_is_declined_unanswered_or_not_interactive(
) {
    let route = project_route();
    let step = resource_step(&route);
    for needle in [
        "declined",
        "unanswered",
        "a session that is not interactive",
        "call no apply command",
        "`CI` is set",
    ] {
        assert!(
            step.contains(needle),
            "the resource step lacks `{needle}`: {step}"
        );
    }
}

// SPEC-20261128-resource-defaults AC-11: the final report and the Completion Check name the
// outcomes of the resource step.
#[test]
fn res_ac11_the_final_report_and_the_completion_check_name_the_resource_outcomes() {
    let route = project_route();
    let report = route
        .lines()
        .find(|l| l.starts_with("Final report: before the final report, show one table"))
        .expect("project.md has the final report paragraph");
    assert!(
        report.contains("the machine's resource defaults"),
        "the final report table does not name the resource defaults: {report}"
    );
    let completion = route
        .lines()
        .find(|l| l.starts_with("The applied profile's digest matches the approved plan"))
        .expect("project.md has the Completion Check paragraph");
    for needle in ["resource step of 6c", "saved nothing"] {
        assert!(
            completion.contains(needle),
            "the Completion Check lacks `{needle}`: {completion}"
        );
    }
}
