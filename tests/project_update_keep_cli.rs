//! The `keep-project-files` choice of the held generation step persists (C-801, user decision
//! note 12989): after `project-update-keep` the `project-update-plan` reads the generation stage
//! unchanged, a later build does not ask again, and the plan carries no keep choice.
//!
//! Every case runs the built binary in a temporary project with an empty temporary HOME; the
//! real checkout and HOME are never read. The fixture applies the harness once and then removes
//! the recorded request from the manifest, which is the 11-25-era shape this card's report came
//! from: the manifest owns the project agent files without a recorded request.

#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
const REF: &str = "test:c801-keep";
const OLDER_BUILD: &str = "2026.11.0-rc.1";

struct Fx {
    _tmp: TempDir,
    home: PathBuf,
    root: PathBuf,
}

impl Fx {
    fn new() -> Fx {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, root) = (base.join("home"), base.join("project"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&root).unwrap();
        Fx {
            _tmp: tmp,
            home,
            root,
        }
    }

    fn p(&self) -> &str {
        self.root.to_str().unwrap()
    }

    fn run(&self, args: &[&str], stdin: &[u8]) -> Value {
        let mut child = Command::new(EXE)
            .args(args)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", common::git::path_env())
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        match pipe.write_all(stdin) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
            Err(e) => panic!("stdin write failed: {e}"),
        }
        drop(pipe);
        let out = child.wait_with_output().unwrap();
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "{args:?}: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    }

    fn call(&self, args: &[&str], stdin: &[u8]) -> Value {
        let v = self.run(args, stdin);
        assert_eq!(v["ok"], json!(true), "{args:?}: {v}");
        v["result"].clone()
    }

    /// A project with a claude profile and the harness applied: CLAUDE.md and the generation
    /// manifest exist, so the update flow manages the project's files.
    fn with_applied_harness(&self) {
        let detect = self.call(&["project-detect", self.p()], b"");
        let profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
            "detected": detect["detected"],
        });
        let bytes = serde_json::to_vec(&profile).unwrap();
        let plan = self.call(&["project-plan", self.p()], &bytes);
        let digest = plan["plan_digest"].as_str().unwrap().to_string();
        let answer = serde_json::to_vec(&plan).unwrap();
        self.call(
            &[
                "project-apply",
                self.p(),
                "--plan-digest",
                &digest,
                "--permission-reference",
                REF,
            ],
            &answer,
        );
        // The update flow's first generation apply writes CLAUDE.md and the manifest.
        let plan = self.update_plan();
        let step = self.generation_step_of(&plan);
        let apply = step["apply"].as_object().expect("a ready generation step");
        let argv: Vec<String> = apply["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let argv: Vec<String> = argv
            .into_iter()
            .map(|a| a.replace("<permission-reference>", REF))
            .collect();
        let stdin = serde_json::to_vec(&apply["stdin"]).unwrap();
        let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
        self.call(&args, &stdin);
        // The 11-25-era manifest owns the project agent files without a recorded request.
        self.drop_request_record();
    }

    fn update_plan(&self) -> Value {
        self.call(&["project-update-plan", self.p()], b"")
    }

    fn generation_step_of(&self, plan: &Value) -> Value {
        plan["phases"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .flat_map(|p| p["steps"].as_array().cloned().unwrap_or_default())
            .find(|s| s["step"] == json!("generation"))
            .unwrap_or_else(|| {
                panic!(
                    "no generation step in {}",
                    serde_json::to_string(plan).unwrap_or_default()
                )
            })
    }

    fn generation(&self) -> Value {
        let plan = self.update_plan();
        self.generation_step_of(&plan)
    }

    /// The project's generation manifest, through the product's own state resolution.
    fn manifest(&self) -> PathBuf {
        moai_cli::state_root::path(&self.root, "manifests/generation.json")
    }

    /// Removes the recorded request and records the project agent files the 11-25-era manifest
    /// owned (the card report's shape: prj-local-check.md and prj-reviewer.md without a
    /// recorded request).
    fn drop_request_record(&self) {
        let path = self.manifest();
        let mut manifest: Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        manifest
            .as_object_mut()
            .unwrap()
            .remove("generation_request");
        manifest["owned_files"] = json!([
            {"path": "prj-local-check.md", "section_id": "generation:native-role:prj-local-check", "baseline_sha256": "sha256:fixture"},
            {"path": "prj-reviewer.md", "section_id": "generation:native-role:prj-reviewer", "baseline_sha256": "sha256:fixture"},
        ]);
        fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    }

    /// Ages the recorded build, as a newly installed build leaves the record behind.
    fn age_record(&self) {
        let path = self.manifest();
        let mut manifest: Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        manifest["generator_version"] = json!(OLDER_BUILD);
        fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    }
}

fn choices_of(step: &Value) -> Vec<Value> {
    step["preview"]["choices"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// After the harness apply the generation stage is held with the keep choice; the keep settles
/// it and the stage reads unchanged, so the update no longer asks and the plan carries no keep
/// choice (criterion 1).
#[test]
fn keep_reads_the_generation_stage_unchanged() {
    let fx = Fx::new();
    fx.with_applied_harness();
    let step = fx.generation();
    assert_eq!(step["state"], json!("needs_decision"), "{step}");
    assert!(
        choices_of(&step)
            .iter()
            .any(|c| c["id"] == json!("keep-project-files")),
        "{step}"
    );
    fx.call(
        &["project-update-keep", fx.p(), "--permission-reference", REF],
        b"",
    );
    let step = fx.generation();
    assert_eq!(step["state"], json!("unchanged"), "{step}");
    assert!(choices_of(&step).is_empty(), "{step}");
}

/// A kept manifest does not ask again after a build change: the record ages, the stage stays
/// unchanged and no keep choice comes back (criterion 2, note 12989).
#[test]
fn a_kept_manifest_does_not_ask_again_after_a_new_build() {
    let fx = Fx::new();
    fx.with_applied_harness();
    fx.call(
        &["project-update-keep", fx.p(), "--permission-reference", REF],
        b"",
    );
    fx.age_record();
    let step = fx.generation();
    assert_eq!(step["state"], json!("unchanged"), "{step}");
    assert!(choices_of(&step).is_empty(), "{step}");
}
