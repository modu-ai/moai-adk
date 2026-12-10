//! SPEC-20261210-windows-plain-root AC-2: the project and agents apply flows run end to end on a
//! project root given in its canonical form. On Windows `fs::canonicalize` returns a verbatim
//! path (`\\?\C:\…`), and a slash target joined onto it is a syntax error for the metadata calls
//! (os error 123); on macOS and Linux the canonical form is the plain one and the test is a
//! plain end-to-end run. The root is handed in canonical on purpose: it is what the apply flows
//! met in the release run that failed about 96 blocks.

mod common;
use common::git::{git_ok, path_env};
use common::CleanEnv;
use moai_cli::state_root;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const PERMISSION: &str = "fixture-approved";

struct Project {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
}

impl Project {
    /// A git repository whose root is the canonical form of a temporary folder.
    fn new() -> Project {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (root, home) = (base.join("project"), base.join("home"));
        fs::create_dir_all(root.join("skills/moai/workflows")).unwrap();
        fs::create_dir_all(&home).unwrap();
        git_ok(&root, &["init", "-q", "-b", "main"]);
        Project {
            _tmp: tmp,
            root,
            home,
        }
    }

    /// One command with its JSON stdin; the project path is the first argument after the name.
    fn run(&self, name: &str, rest: &[&str], stdin: &Value) -> Value {
        let root = self.root.to_str().unwrap();
        let mut args: Vec<&str> = vec![name, root];
        args.extend(rest);
        let mut child = Command::new(common::MOAI_BIN)
            .args(&args)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", path_env())
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        match pipe.write_all(stdin.to_string().as_bytes()) {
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

    fn ok(&self, name: &str, rest: &[&str], stdin: &Value) -> Value {
        let v = self.run(name, rest, stdin);
        assert_eq!(v["ok"], json!(true), "{name} {rest:?}: {v}");
        v["result"].clone()
    }

    fn apply(&self, name: &str, plan: &Value) -> Value {
        let digest = plan["plan_digest"].as_str().unwrap();
        self.ok(
            name,
            &[
                "--plan-digest",
                digest,
                "--permission-reference",
                PERMISSION,
            ],
            plan,
        )
    }
}

fn profile() -> Value {
    json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "interview_revision": "rc1-fixture-1",
    })
}

#[test]
fn the_project_flow_writes_the_profile_and_its_baseline_under_a_canonical_root() {
    let fx = Project::new();
    let plan = fx.ok("project-plan", &[], &profile());
    fx.apply("project-apply", &plan);
    let state = state_root::path(&fx.root, "");
    assert!(state.join("project.yaml").is_file(), "profile not written");
    assert!(
        state_root::path(&fx.root, "manifests/profile-baseline.json").is_file(),
        "profile baseline not written"
    );
    // A second plan reads both back through the slash-joined state paths.
    let again = fx.ok("project-plan", &[], &profile());
    assert_ne!(again["action"], json!("conflict"), "{again}");
}

#[test]
fn the_agents_flow_writes_its_manifest_under_a_canonical_root() {
    let fx = Project::new();
    let plan = fx.ok("project-plan", &[], &profile());
    fx.apply("project-apply", &plan);
    let request = json!({
        "protocol_version": 1, "language": "en",
        "workflow_reference": "skills/moai/workflows/", "local_file": "ignored",
    });
    let agents = fx.ok("agents-plan", &[], &request);
    fx.apply("agents-apply", &agents);
    assert!(
        state_root::path(&fx.root, "manifests/generation.json").is_file(),
        "generation manifest not written"
    );
}
