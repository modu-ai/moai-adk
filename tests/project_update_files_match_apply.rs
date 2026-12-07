//! C-733: every step of `moai project-update-plan` that writes files names those files in its
//! preview (`files`: path and action), and the names equal what its printed apply command
//! really writes. The cases run the built binary in a temporary project with an empty
//! temporary HOME; the real checkout and HOME are never read.

#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
const REF: &str = "test:c733";
const PLACEHOLDER: &str = "<permission-reference>";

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

    fn write(&self, rel: &str, body: &str) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    /// Runs the binary with `stdin` and returns the whole envelope.
    fn run(&self, args: &[&str], stdin: &[u8]) -> Value {
        let mut child = Command::new(EXE)
            .args(args)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", "/usr/bin:/bin")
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

    /// Every regular file under the project and HOME with its bytes; a project file is keyed by
    /// its path inside the project, a HOME file as `~/<path>`. Links are not followed.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let mut out = BTreeMap::new();
        for (base, prefix) in [(&self.root, ""), (&self.home, "~/")] {
            let mut stack = vec![base.clone()];
            while let Some(d) = stack.pop() {
                for e in fs::read_dir(&d).unwrap() {
                    let p = e.unwrap().path();
                    let m = fs::symlink_metadata(&p).unwrap();
                    if m.is_dir() {
                        stack.push(p);
                    } else if m.is_file() {
                        let rel = p.strip_prefix(base).unwrap().to_str().unwrap();
                        out.insert(format!("{prefix}{rel}"), fs::read(&p).unwrap());
                    }
                }
            }
        }
        out
    }

    /// The profile PROJECT writes: the detected facts through `project-plan`, then `project-apply`.
    fn with_profile(&self) {
        let detect = self.call(&["project-detect", self.p()], b"");
        let profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
            "github_issues": true,
            "detected": detect["detected"],
        });
        let plan = self.call(
            &["project-plan", self.p()],
            &serde_json::to_vec(&profile).unwrap(),
        );
        let digest = plan["plan_digest"].as_str().unwrap().to_string();
        self.call(
            &[
                "project-apply",
                self.p(),
                "--plan-digest",
                &digest,
                "--permission-reference",
                REF,
            ],
            &serde_json::to_vec(&plan).unwrap(),
        );
    }

    /// `project-update-plan`; it writes nothing.
    fn plan(&self) -> Value {
        let before = self.files();
        let plan = self.call(&["project-update-plan", self.p()], b"");
        assert_eq!(before, self.files(), "project-update-plan wrote something");
        plan
    }

    /// Runs one step's printed command; the permission reference is the only placeholder.
    fn apply_step(&self, step: &Value) -> Value {
        let argv: Vec<String> = step["apply"]["argv"]
            .as_array()
            .unwrap_or_else(|| panic!("a ready step prints its command: {step}"))
            .iter()
            .map(|w| w.as_str().unwrap().to_string())
            .collect();
        assert_eq!(argv[0], "moai", "{argv:?}");
        let args: Vec<&str> = argv[1..]
            .iter()
            .map(|w| if w == PLACEHOLDER { REF } else { w.as_str() })
            .collect();
        let stdin = match &step["apply"]["stdin"] {
            Value::Null => Vec::new(),
            v => serde_json::to_vec(v).unwrap(),
        };
        self.run(&args, &stdin)
    }
}

/// Every step of a plan, in order, whatever its phase.
fn steps(plan: &Value) -> Vec<Value> {
    plan["phases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|ph| ph["steps"].as_array().unwrap().iter().cloned())
        .collect()
}

/// The files a ready step's preview says its apply writes: the `files` rows that are not
/// `unchanged` or `skip`.
fn previewed(step: &Value) -> Result<BTreeSet<String>, String> {
    let files = step["preview"]["files"].as_array().ok_or_else(|| {
        format!(
            "step {} has no preview.files: {}",
            step["step"], step["preview"]
        )
    })?;
    Ok(files
        .iter()
        .filter(|f| !matches!(f["action"].as_str(), Some("unchanged" | "skip")))
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect())
}

/// The files `after` holds that `before` did not hold or held with other bytes, leaving out the
/// run's own receipt (its name carries the request id of that run).
fn written(
    before: &BTreeMap<String, Vec<u8>>,
    after: &BTreeMap<String, Vec<u8>>,
) -> BTreeSet<String> {
    after
        .iter()
        .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
        .map(|(path, _)| path.clone())
        .filter(|path| !path.contains("/receipts/"))
        .collect()
}

/// Applies every ready step of the plan one by one and checks each against its preview.
fn check_every_ready_step(fx: &Fx, expect: &[&str]) {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..12 {
        let plan = fx.plan();
        let Some(step) = steps(&plan).into_iter().find(|s| {
            s["state"] == json!("ready")
                && s["apply"].is_object()
                && !seen.contains(&s["step"].as_str().unwrap().to_string())
        }) else {
            break;
        };
        let id = step["step"].as_str().unwrap().to_string();
        let said = previewed(&step).unwrap_or_else(|e| panic!("{e}"));
        let before = fx.files();
        let v = fx.apply_step(&step);
        assert_eq!(v["ok"], json!(true), "{id}: {v}");
        let did = written(&before, &fx.files());
        assert_eq!(said, did, "step {id}: the preview and the apply differ");
        seen.push(id);
    }
    for id in expect {
        assert!(
            seen.iter().any(|s| s == id),
            "step {id} never ran: {seen:?}"
        );
    }
}

#[test]
fn the_profile_preview_names_the_files_project_apply_writes() {
    let fx = Fx::new();
    fx.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    fx.with_profile();
    // A new manifest changes the detected facts, so the profile step is an update.
    fx.write("package.json", "{\"name\": \"demo\"}\n");
    let plan = fx.plan();
    let profile = steps(&plan)
        .into_iter()
        .find(|s| s["step"] == json!("profile"))
        .expect("a profile step");
    assert_eq!(profile["state"], json!("ready"), "{profile}");
    let said = previewed(&profile).unwrap_or_else(|e| panic!("{e}"));
    let before = fx.files();
    let v = fx.apply_step(&profile);
    assert_eq!(v["ok"], json!(true), "{v}");
    let did = written(&before, &fx.files());
    assert!(
        did.iter()
            .any(|p| p.ends_with("manifests/profile-baseline.json")),
        "the apply writes the baseline: {did:?}"
    );
    assert_eq!(said, did);
}

#[test]
fn every_ready_step_previews_the_files_its_apply_writes() {
    let fx = Fx::new();
    fx.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    fx.with_profile();
    fx.write("package.json", "{\"name\": \"demo\"}\n");
    check_every_ready_step(
        &fx,
        &[
            "profile",
            "generation",
            "claude-settings",
            "hooks",
            "github",
        ],
    );
}
