//! C-733: every step of `moai project-update-plan` that writes files names those files in its
//! preview (`files`: path and action), and the names equal what its printed apply command
//! really writes. The cases run the built binary in a temporary project with an empty
//! temporary HOME; the real checkout and HOME are never read.

#![cfg(unix)]

mod common;
#[path = "common/go_project_real_run.rs"]
mod go_project_real_run;

use common::CleanEnv;
use go_project_real_run::{install_step, GoFx, Node};
use moai_cli::state_root::{GO_BACKUP, MOAI_DIR};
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
        self.with_profile_of(json!({}));
    }

    /// [`Fx::with_profile`] with `extra` keys (a `ci` answer, for one) merged into the profile.
    fn with_profile_of(&self, extra: Value) {
        let detect = self.call(&["project-detect", self.p()], b"");
        let mut profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
            "github_issues": true,
            "detected": detect["detected"],
        });
        for (key, value) in extra.as_object().unwrap() {
            profile[key] = value.clone();
        }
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

/// The files a ready step's preview says its apply writes: the `files` rows whose action
/// writes (`create`, `update`, `merge`, `remove`, `move`, `copy`); a `stale`, `unchanged` or
/// `skip` row writes nothing.
fn previewed(step: &Value) -> Result<BTreeSet<String>, String> {
    let files = step["preview"]["files"].as_array().ok_or_else(|| {
        format!(
            "step {} has no preview.files: {}",
            step["step"], step["preview"]
        )
    })?;
    Ok(files
        .iter()
        .filter(|f| {
            matches!(
                f["action"].as_str(),
                Some("create" | "update" | "merge" | "remove" | "move" | "copy")
            )
        })
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect())
}

/// The files `after` holds that `before` did not hold or held with other bytes, and the files
/// `before` held that `after` does not (a move or a removal), leaving out the run's own
/// receipt (its name carries the request id of that run).
fn written(
    before: &BTreeMap<String, Vec<u8>>,
    after: &BTreeMap<String, Vec<u8>>,
) -> BTreeSet<String> {
    let changed = after
        .iter()
        .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
        .map(|(path, _)| path.clone());
    let gone = before
        .keys()
        .filter(|path| !after.contains_key(*path))
        .cloned();
    changed
        .chain(gone)
        .filter(|path| !path.contains("/receipts/"))
        .collect()
}

/// Every regular file and link under a Go fixture's project and HOME, keyed like [`Fx::files`]:
/// a project file by its path inside the project, a HOME file as `~/<path>`. A link reads as the
/// text `link:<target>`.
fn go_files(fx: &GoFx) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for (path, node) in fx.tree() {
        let key = match path.strip_prefix(&fx.root) {
            Ok(rel) => rel.to_str().unwrap().to_string(),
            Err(_) => format!(
                "~/{}",
                path.strip_prefix(&fx.home).unwrap().to_str().unwrap()
            ),
        };
        match node {
            Node::File(bytes) => {
                out.insert(key, bytes);
            }
            Node::Link(target) => {
                out.insert(key, format!("link:{}", target.display()).into_bytes());
            }
            Node::Dir => {}
        }
    }
    out
}

/// Applies the command `step` prints in the Go fixture and checks the files it changed against
/// the files the step's preview names.
fn go_compare(fx: &GoFx, step: &Value) {
    let id = step["step"].as_str().unwrap().to_string();
    let said = previewed(step).unwrap_or_else(|e| panic!("{e}"));
    let before = go_files(fx);
    let v = fx.apply_step(step);
    assert_eq!(v["ok"], json!(true), "{id}: {v}");
    let did = written(&before, &go_files(fx));
    assert_eq!(said, did, "step {id}: the preview and the apply differ");
}

fn ci_answers() -> Value {
    json!({
        "ci": {"kind": "cli", "systems": ["linux"], "deploy": {"enabled": false},
               "visibility": "public", "strict": "report"},
        "checks": [
            {"id": "build", "command": "cargo build"},
            {"id": "test", "command": "cargo test"}
        ],
    })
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

#[test]
fn the_ci_preview_names_the_files_project_ci_apply_writes() {
    let fx = Fx::new();
    fx.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    fx.with_profile_of(ci_answers());
    let plan = fx.plan();
    let ci = steps(&plan)
        .into_iter()
        .find(|s| s["step"] == json!("ci"))
        .expect("a ci step");
    assert_eq!(ci["state"], json!("ready"), "{ci}");
    let said = previewed(&ci).unwrap_or_else(|e| panic!("{e}"));
    let before = fx.files();
    let v = fx.apply_step(&ci);
    assert_eq!(v["ok"], json!(true), "{v}");
    let did = written(&before, &fx.files());
    assert!(
        did.iter().any(|p| p.ends_with("manifests/ci.json")),
        "the apply records the CI manifest: {did:?}"
    );
    assert_eq!(said, did, "the ci preview and the apply differ");
}

/// The settings step writes `.claude/settings.json` first; `hooks` is planned against that file.
fn after_settings(fx: &GoFx) -> Value {
    let plan = fx.update_plan();
    let step = install_step(&plan, "claude-settings").expect("a claude-settings step");
    if step["state"] == json!("ready") {
        let out = fx.apply_step(step);
        assert_eq!(out["ok"], json!(true), "{out}");
    }
    fx.update_plan()
}

/// A path under the Go generation's state folder; its name is spelled once, by the library's own
/// constant, so the state-folder literal scan counts none here.
fn st(rel: &str) -> String {
    format!("{}/{rel}", MOAI_DIR)
}

/// A Go-generation project whose settings carry a Go-made `plansDirectory` (no launcher is
/// needed to clean that key) and that the Go manifest does not record, so `go-settings` is the
/// step that cleans it and `go-state` is not given the file.
fn go_project_with_plans_key() -> GoFx {
    let mut fx = GoFx::new();
    fx.deployed(&st("config/sections/a.yaml"), "a: 1\n");
    fx.write(
        ".claude/settings.json",
        &format!(r#"{{"model":"opus","plansDirectory":"{}"}}"#, st("plans")),
    );
    fx.manifest();
    fx
}

fn step_named(plan: &Value, name: &str) -> Value {
    steps(plan)
        .into_iter()
        .find(|s| s["step"] == json!(name))
        .unwrap_or_else(|| panic!("no {name} step: {plan}"))
}

/// The user's own settings a Go project holds: the shared file moves into the backup with the Go
/// folder, so none of these keys may name that folder.
fn user_settings() -> Value {
    json!({
        "permissions": {"allow": ["Bash(git status)"], "deny": ["Read(./.env)"],
                        "additionalDirectories": ["/tmp/elsewhere"]},
        "env": {"EDITOR": "vim"},
        "model": "opus",
        "outputStyle": "Explanatory",
        "statusLine": {"type": "command", "command": "my-status"},
        "hooks": {"PreToolUse": [{"hooks": [{"type": "command", "command": "my-check"}]}]},
        "enabledPlugins": {"x@y": false},
    })
}

/// A Go project whose recorded settings and local settings `go-state-apply` will move and copy.
fn go_project_with_user_settings() -> GoFx {
    let mut fx = GoFx::new();
    fx.deployed(&st("config/sections/a.yaml"), "a: 1\n");
    fx.deployed(".claude/settings.json", &user_settings().to_string());
    fx.write(".claude/settings.local.json", "{\"model\":\"local\"}\n");
    fx.manifest();
    fx
}

/// The apply's UTC stamp (`20261207T224438Z`) read as the plan's `<UTC>` placeholder.
fn stamp_placeholder(path: &str) -> String {
    let is_stamp = |part: &str| {
        part.len() == 16
            && part.as_bytes()[8] == b'T'
            && part.ends_with('Z')
            && part[..8].bytes().all(|b| b.is_ascii_digit())
            && part[9..15].bytes().all(|b| b.is_ascii_digit())
    };
    path.split('/')
        .map(|part| if is_stamp(part) { "<UTC>" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

/// [`go_compare`] for a step whose preview names a folder where the apply moves the folder's
/// files: a row covers the file named by it or any file under it, every changed file is covered
/// by a row, and every row covers a changed file.
fn go_compare_folders(fx: &GoFx, step: &Value) {
    let id = step["step"].as_str().unwrap().to_string();
    let said = previewed(step).unwrap_or_else(|e| panic!("{e}"));
    let before = go_files(fx);
    let v = fx.apply_step(step);
    assert_eq!(v["ok"], json!(true), "{id}: {v}");
    let did: BTreeSet<String> = written(&before, &go_files(fx))
        .iter()
        .map(|p| stamp_placeholder(p))
        .collect();
    let covers = |row: &str, file: &str| file == row || file.starts_with(&format!("{row}/"));
    let uncovered: Vec<&String> = did
        .iter()
        .filter(|f| !said.iter().any(|r| covers(r, f)))
        .collect();
    let idle: Vec<&String> = said
        .iter()
        .filter(|r| !did.iter().any(|f| covers(r, f)))
        .collect();
    assert!(
        uncovered.is_empty() && idle.is_empty(),
        "step {id}: changed files the preview does not name {uncovered:?}; rows that change \
         nothing {idle:?}; rows {said:?}; changed {did:?}"
    );
}

#[test]
fn the_go_state_preview_names_the_files_and_folders_go_state_apply_moves() {
    let fx = go_project_with_user_settings();
    let step = step_named(&fx.update_plan(), "go-state");
    assert_eq!(step["state"], json!("needs_decision"), "{step}");
    assert_eq!(step["apply"]["argv"][1], json!("go-state-apply"), "{step}");
    go_compare_folders(&fx, &step);
}

/// A settled project: a profile, then every ready step applied one at a time, each against a
/// fresh plan, until none is left.
fn settled() -> Fx {
    let fx = Fx::new();
    fx.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    fx.with_profile();
    for _ in 0..12 {
        let plan = fx.plan();
        let Some(step) = steps(&plan)
            .into_iter()
            .find(|s| s["state"] == json!("ready") && s["apply"].is_object())
        else {
            return fx;
        };
        let v = fx.apply_step(&step);
        assert_eq!(v["ok"], json!(true), "{step}: {v}");
    }
    panic!("the project never settled: {}", fx.plan());
}

#[test]
fn the_agents_local_merge_preview_names_the_files_agents_merge_apply_writes() {
    let fx = settled();
    // `CLAUDE.md` imports `AGENTS.md`, so the merge step (not the picks) offers the personal file.
    let claude = fs::read_to_string(fx.root.join("CLAUDE.md")).unwrap();
    fx.write("CLAUDE.md", &format!("{claude}\n@AGENTS.md\n"));
    fx.write("AGENTS.local.md", "# My notes\n\nReply in Korean.\n");
    let step = step_named(&fx.plan(), "agents-local-merge");
    assert_eq!(step["state"], json!("needs_decision"), "{step}");
    let said = previewed(&step).unwrap_or_else(|e| panic!("{e}"));
    let before = fx.files();
    let v = fx.apply_step(&step);
    assert_eq!(v["ok"], json!(true), "{v}");
    let did = written(&before, &fx.files());
    assert!(did.contains("CLAUDE.local.md"), "{did:?}");
    assert_eq!(said, did, "the preview and the apply differ");
}

/// The picks step of a settled project that holds a personal `AGENTS.local.md`.
fn picks_project() -> Fx {
    let fx = settled();
    fx.write("AGENTS.local.md", "# My notes\n\nReply in Korean.\n");
    fx
}

#[test]
fn every_agents_pick_previews_the_files_its_apply_writes_and_deletes() {
    let mut checked = 0;
    for id in ["move", "remove-originals"] {
        let fx = picks_project();
        let pick = |id: &str| -> Value {
            let step = step_named(&fx.plan(), "agents-picks");
            step["preview"]["choices"]
                .as_array()
                .and_then(|all| all.iter().find(|c| c["id"] == json!(id)))
                .unwrap_or_else(|| panic!("no `{id}` choice: {step}"))
                .clone()
        };
        // The originals are offered for removal only after the move.
        if id == "remove-originals" {
            assert_eq!(fx.apply_step(&pick("move"))["ok"], json!(true));
        }
        let choice = pick(id);
        let listed = |key: &str| -> Vec<String> {
            choice[key]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| p["path"].as_str().or(p.as_str()).unwrap().to_string())
                .collect()
        };
        let said: BTreeSet<String> = listed("writes")
            .into_iter()
            .chain(listed("deletes"))
            .collect();
        let before = fx.files();
        let v = fx.apply_step(&choice);
        assert_eq!(v["ok"], json!(true), "{id}: {v}");
        let did = written(&before, &fx.files());
        assert_eq!(said, did, "choice {id}: the preview and the apply differ");
        checked += 1;
    }
    assert_eq!(checked, 2);
}

#[test]
fn the_go_residue_preview_names_the_files_go_residue_apply_moves() {
    let mut fx = GoFx::new();
    // A Rust state (marker and profile) beside files the Go generation left, proven by a manifest
    // and byte-identical to what it deployed, in a git repository that tracks them.
    fx.write(
        &st("moai.json"),
        &json!({"generation": "moai", "created_by": "moai-cli test",
                "go_backup": GO_BACKUP})
        .to_string(),
    );
    fx.write(&st("project.yaml"), "schema_version: 2\n");
    fx.deployed(&st("policies/core/a.md"), "# core policy\n");
    fx.deployed(&st("workflows/gtd.md"), "# gtd workflow\n");
    fx.manifest();
    common::git::git_ok(&fx.root, &["init", "-q"]);
    common::git::git_ok(&fx.root, &["add", "-A"]);
    common::git::git_ok(
        &fx.root,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-q",
            "-m",
            "fixture",
        ],
    );
    let step = step_named(&fx.update_plan(), "go-residue");
    assert!(step["apply"].is_object(), "{step}");
    go_compare_folders(&fx, &step);
}

#[test]
fn the_settings_merge_preview_names_the_files_claude_settings_apply_writes() {
    let fx = go_project_with_user_settings();
    let moved = step_named(&fx.update_plan(), "go-state");
    assert_eq!(fx.apply_step(&moved)["ok"], json!(true));
    fx.with_profile();
    for step in steps(&fx.update_plan())
        .into_iter()
        .filter(|s| s["state"] == json!("ready"))
    {
        assert_eq!(fx.apply_step(&step)["ok"], json!(true), "{step}");
    }
    let step = step_named(&fx.update_plan(), "claude-settings-merge");
    assert_eq!(step["state"], json!("needs_decision"), "{step}");
    go_compare(&fx, &step);
}

#[test]
fn the_go_settings_preview_names_the_file_go_settings_apply_cleans() {
    let fx = go_project_with_plans_key();
    let step = step_named(&fx.update_plan(), "go-settings");
    assert_eq!(step["state"], json!("ready"), "{step}");
    go_compare(&fx, &step);
}

#[test]
fn the_reports_preview_names_the_files_reports_move_apply_moves() {
    let fx = go_project_with_plans_key();
    // The reports step asks git which files are tracked: the project is a repository.
    common::git::git_ok(&fx.root, &["init", "-q"]);
    let settings = step_named(&fx.update_plan(), "go-settings");
    assert_eq!(fx.apply_step(&settings)["ok"], json!(true));
    fx.write(&st("reports/earlier.md"), "an earlier report");
    fx.write(&st("reports/issue-bodies/1.md"), "a body");
    let step = step_named(&fx.update_plan(), "reports");
    assert_eq!(step["state"], json!("ready"), "{step}");
    go_compare(&fx, &step);
}

#[test]
fn the_go_hooks_preview_names_the_files_go_hooks_apply_moves_and_writes() {
    let fx = GoFx::new();
    fx.write(".claude/hooks/moai/handle-a.sh", "#!/bin/sh\necho a\n");
    fx.write(".claude/hooks/moai/handle-b.sh", "#!/bin/sh\necho b\n");
    let handlers: Vec<Value> = ["handle-a.sh", "handle-b.sh"]
        .iter()
        .map(|s| json!({"type": "command", "command": format!("bash .claude/hooks/moai/{s}")}))
        .collect();
    fx.write(
        ".claude/settings.json",
        &json!({
            "hooks": {"PreToolUse": [{"matcher": "*", "hooks": handlers}]},
            "permissions": {"deny": ["Bash(rm -rf:*)", "Read(./.env)"]},
        })
        .to_string(),
    );
    fx.with_profile();
    let plan = after_settings(&fx);
    let step = install_step(&plan, "hooks").expect("a hooks step");
    assert_eq!(step["state"], json!("ready"), "{step}");
    assert_eq!(step["apply"]["argv"][1], json!("go-hooks-apply"), "{step}");
    go_compare(&fx, step);
}
