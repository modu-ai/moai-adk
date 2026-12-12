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
use moai_cli::project_update::leftovers::GO_BACKUPS;
use moai_cli::state_root::{EARLIER_PROJECT_DIR, GO_BACKUP, MOAI_DIR};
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
    Ok(writing_rows(files))
}

/// The paths of the rows that write: `create`, `update`, `merge`, `remove`, `move`, `copy`.
fn writing_rows(rows: &[Value]) -> BTreeSet<String> {
    rows.iter()
        .filter(|f| {
            matches!(
                f["action"].as_str(),
                Some("create" | "update" | "merge" | "remove" | "move" | "copy")
            )
        })
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

/// [`writing_rows`] of a JSON array that must be there (a `files` key of a decline object, say).
fn rows_written(rows: &Value) -> BTreeSet<String> {
    writing_rows(
        rows.as_array()
            .unwrap_or_else(|| panic!("no rows where rows are expected: {rows}")),
    )
}

/// The command of a decline object, as a step the fixtures' `apply_step` can run.
fn command_step(argv: &Value) -> Value {
    json!({"step": "decline", "apply": {"argv": argv, "stdin": Value::Null}})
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

/// A Go project whose user settings moved with the Go folder and whose profile is written: the
/// settings merge now asks what to merge back.
///
/// With `own`, the project already holds that settings file when the install steps run (written
/// after the move, so it is the project's own): a `statusLine` there that differs from the earlier
/// one is a conflict.
fn go_project_awaiting_settings_merge(own: Option<&str>) -> GoFx {
    let fx = go_project_with_user_settings();
    let moved = step_named(&fx.update_plan(), "go-state");
    assert_eq!(fx.apply_step(&moved)["ok"], json!(true));
    if let Some(body) = own {
        fx.write(".claude/settings.json", body);
    }
    fx.with_profile();
    for step in steps(&fx.update_plan())
        .into_iter()
        .filter(|s| s["state"] == json!("ready"))
    {
        assert_eq!(fx.apply_step(&step)["ok"], json!(true), "{step}");
    }
    fx
}

#[test]
fn the_settings_merge_preview_names_the_files_claude_settings_apply_writes() {
    let fx = go_project_awaiting_settings_merge(None);
    let step = step_named(&fx.update_plan(), "claude-settings-merge");
    assert_eq!(step["state"], json!("needs_decision"), "{step}");
    go_compare(&fx, &step);
}

/// A decline round trip of a choice step: its `decline.files` name the record the printed decline
/// command writes (a `create` while there is no record); once the step reads `skip` the same
/// command changes nothing and names nothing, and `decline.ask_again_files` name what the
/// ask-again command writes (an `update`).
fn decline_round_trip(
    step_name: &str,
    plan: &dyn Fn() -> Value,
    run: &dyn Fn(&Value) -> Value,
    files: &dyn Fn() -> BTreeMap<String, Vec<u8>>,
) {
    let step = step_named(&plan(), step_name);
    assert_eq!(step["state"], json!("needs_decision"), "{step}");
    let decline = step["preview"]["decline"].clone();
    let said = rows_written(&decline["files"]);
    assert_eq!(
        said.len(),
        1,
        "{step_name}: the decline writes one record: {decline}"
    );
    assert_eq!(decline["files"][0]["action"], json!("create"), "{decline}");
    let before = files();
    let v = run(&command_step(&decline["argv"]));
    assert_eq!(v["ok"], json!(true), "{step_name}: {v}");
    assert_eq!(
        said,
        written(&before, &files()),
        "{step_name}: the decline preview and its command differ"
    );

    let step = step_named(&plan(), step_name);
    assert_eq!(step["state"], json!("skip"), "{step}");
    let decline = step["preview"]["decline"].clone();
    assert!(
        rows_written(&decline["files"]).is_empty(),
        "{step_name}: a recorded decline changes nothing: {decline}"
    );
    let before = files();
    assert_eq!(run(&command_step(&decline["argv"]))["ok"], json!(true));
    assert_eq!(
        before,
        files(),
        "{step_name}: the recorded decline wrote something"
    );
    let said = rows_written(&decline["ask_again_files"]);
    assert_eq!(
        decline["ask_again_files"][0]["action"],
        json!("update"),
        "{decline}"
    );
    let v = run(&command_step(&decline["ask_again_argv"]));
    assert_eq!(v["ok"], json!(true), "{step_name}: {v}");
    assert_eq!(
        said,
        written(&before, &files()),
        "{step_name}: the ask-again preview and its command differ"
    );
}

#[test]
fn the_agents_picks_decline_previews_the_record_its_command_writes() {
    let fx = picks_project();
    decline_round_trip(
        "agents-picks",
        &|| fx.plan(),
        &|step| fx.apply_step(step),
        &|| fx.files(),
    );
}

#[test]
fn the_agents_local_merge_decline_previews_the_record_its_command_writes() {
    let fx = settled();
    let claude = fs::read_to_string(fx.root.join("CLAUDE.md")).unwrap();
    fx.write("CLAUDE.md", &format!("{claude}\n@AGENTS.md\n"));
    fx.write("AGENTS.local.md", "# My notes\n\nReply in Korean.\n");
    decline_round_trip(
        "agents-local-merge",
        &|| fx.plan(),
        &|step| fx.apply_step(step),
        &|| fx.files(),
    );
}

/// Applies the command of one preview choice in the Go fixture and checks the files it changed
/// against the choice's own `files` rows.
fn go_compare_choice(fx: &GoFx, id: &str, choice: &Value) {
    let said = rows_written(&choice["files"]);
    assert!(!said.is_empty(), "choice {id} names no file: {choice}");
    let before = go_files(fx);
    let v = fx.apply_step(&json!({"step": id, "apply": choice["apply"]}));
    assert_eq!(v["ok"], json!(true), "choice {id}: {v}");
    assert_eq!(
        said,
        written(&before, &go_files(fx)),
        "choice {id}: the preview and its command differ"
    );
}

fn choice_named(step: &Value, id: &str) -> Value {
    step["preview"]["choices"]
        .as_array()
        .and_then(|all| all.iter().find(|c| c["id"] == json!(id)))
        .unwrap_or_else(|| panic!("no `{id}` choice: {step}"))
        .clone()
}

/// A conflict of the settings merge: the project's `statusLine` is not the earlier one. Its two
/// choices name the files they write: `keep-mine` merges the rest into the settings file, `skip`
/// writes the decline record.
#[test]
fn the_settings_conflict_choices_preview_the_files_their_commands_write() {
    let own = json!({"statusLine": {"type": "command", "command": "current-status"}}).to_string();
    let fx = go_project_awaiting_settings_merge(Some(&own));
    let step = step_named(&fx.update_plan(), "claude-settings-merge");
    assert_eq!(step["state"], json!("conflict"), "{step}");
    go_compare_choice(&fx, "keep-mine", &choice_named(&step, "keep-mine"));
    // The conflict stays after keep-mine: the way out is the decline.
    let step = step_named(&fx.update_plan(), "claude-settings-merge");
    assert_eq!(step["state"], json!("conflict"), "{step}");
    go_compare_choice(&fx, "skip", &choice_named(&step, "skip"));
}

/// A settled project that still has the Go backups folder: a leftover the plan lets the user
/// keep. The folder name is spelled by the library's constant.
fn project_with_go_backups() -> Fx {
    let fx = settled();
    fx.write(&format!("{GO_BACKUPS}/20260101T000000Z/old.txt"), "old\n");
    fx
}

fn leftover_of(plan: &Value, path: &str) -> Value {
    plan["leftovers"]
        .as_array()
        .and_then(|all| all.iter().find(|e| e["path"] == json!(path)))
        .unwrap_or_else(|| panic!("no leftover {path}: {}", plan["leftovers"]))
        .clone()
}

/// A kept leftover names the record its `keep` command writes (a `create` while there is none);
/// kept already, the same command names nothing and the `ask_again` command names the record (an
/// `update`).
#[test]
fn a_kept_leftover_previews_the_record_its_keep_command_writes() {
    let fx = project_with_go_backups();
    let path = format!("{GO_BACKUPS}/");
    let entry = leftover_of(&fx.plan(), &path);
    let said = rows_written(&entry["keep_files"]);
    assert_eq!(said.len(), 1, "{entry}");
    assert_eq!(entry["keep_files"][0]["action"], json!("create"), "{entry}");
    let before = fx.files();
    let v = fx.apply_step(&command_step(&entry["keep"]));
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(said, written(&before, &fx.files()), "keep");

    let entry = leftover_of(&fx.plan(), &path);
    assert_eq!(entry["kept"], json!(true), "{entry}");
    assert!(rows_written(&entry["keep_files"]).is_empty(), "{entry}");
    let said = rows_written(&entry["ask_again_files"]);
    assert_eq!(
        entry["ask_again_files"][0]["action"],
        json!("update"),
        "{entry}"
    );
    let before = fx.files();
    let v = fx.apply_step(&command_step(&entry["ask_again"]));
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(said, written(&before, &fx.files()), "ask again");
}

#[test]
fn the_settings_merge_decline_previews_the_record_its_command_writes() {
    let fx = go_project_awaiting_settings_merge(None);
    decline_round_trip(
        "claude-settings-merge",
        &|| fx.update_plan(),
        &|step| fx.apply_step(step),
        &|| go_files(&fx),
    );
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

/// C-863 gap 4: above 60 rows the reports preview folds rows into folder rows (`partial`),
/// and what it lists still covers every file the apply changes and nothing that does not change.
#[test]
fn a_large_reports_preview_is_bounded_and_still_covers_what_reports_move_apply_moves() {
    let fx = go_project_with_plans_key();
    common::git::git_ok(&fx.root, &["init", "-q"]);
    let settings = step_named(&fx.update_plan(), "go-settings");
    assert_eq!(fx.apply_step(&settings)["ok"], json!(true));
    for n in 0..75 {
        fx.write(&st(&format!("reports/run-{}/r{n}.md", n % 3)), "a report");
    }
    let step = step_named(&fx.update_plan(), "reports");
    assert_eq!(step["state"], json!("ready"), "{step}");
    let rows = step["preview"]["files"].as_array().unwrap();
    assert!(rows.len() <= 60, "{} rows: {rows:?}", rows.len());
    assert!(rows.iter().any(|r| r["partial"] == json!(true)), "{rows:?}");
    // 75 files, each a `move` from and a `create` to.
    let stood_for: u64 = rows.iter().map(|r| r["files"].as_u64().unwrap_or(1)).sum();
    assert_eq!(stood_for, 150, "{rows:?}");
    assert!(
        step["preview"]["files_folded"]
            .as_str()
            .is_some_and(|s| s.contains("150")),
        "{step}"
    );
    // C-863 gap 3: each folded `move` row stands for exactly the files written above under it.
    let written_files: Vec<String> = (0..75)
        .map(|n| st(&format!("reports/run-{}/r{n}.md", n % 3)))
        .collect();
    for row in rows
        .iter()
        .filter(|r| r["partial"] == json!(true) && r["action"] == json!("move"))
    {
        let under = format!("{}/", row["path"].as_str().unwrap());
        let count = written_files
            .iter()
            .filter(|f| f.starts_with(&under))
            .count();
        assert_eq!(json!(count), row["files"], "{row}");
    }
    go_compare_folders(&fx, &step);
}

/// C-863 gap 3: a `move` row that names a folder stands for every file under it. Applies the
/// printed command and checks that each such file leaves its place and that its bytes are found
/// under a path the preview says it creates; the changed files and the rows cover each other.
/// Returns how many files the `move` rows held, and the tree after the apply.
fn apply_and_follow_moves(fx: &GoFx, step: &Value) -> (usize, BTreeMap<String, Vec<u8>>) {
    let said = previewed(step).unwrap_or_else(|e| panic!("{e}"));
    let rows = step["preview"]["files"].as_array().unwrap().clone();
    let paths_of = |action: &str| -> Vec<String> {
        rows.iter()
            .filter(|r| r["action"] == json!(action))
            .map(|r| r["path"].as_str().unwrap().to_string())
            .collect()
    };
    let (moved, created) = (paths_of("move"), paths_of("create"));
    let covers = |row: &str, file: &str| file == row || file.starts_with(&format!("{row}/"));

    let before = go_files(fx);
    let v = fx.apply_step(step);
    assert_eq!(v["ok"], json!(true), "{v}");
    let after = go_files(fx);

    let did: BTreeSet<String> = written(&before, &after)
        .iter()
        .map(|p| stamp_placeholder(p))
        .collect();
    let uncovered: Vec<&String> = did
        .iter()
        .filter(|f| !said.iter().any(|r| covers(r, f)))
        .collect();
    // A file that moves away and is copied back to the same place reads as unchanged.
    let restored = |r: &str| {
        created.iter().any(|c| c == r)
            && moved.iter().any(|m| covers(m, r))
            && before.get(r).is_some_and(|b| after.get(r) == Some(b))
    };
    let idle: Vec<&String> = said
        .iter()
        .filter(|r| !restored(r) && !did.iter().any(|f| covers(r, f)))
        .collect();
    assert!(
        uncovered.is_empty() && idle.is_empty(),
        "changed files the preview does not name {uncovered:?}; rows that change nothing \
         {idle:?}; rows {said:?}; changed {did:?}"
    );

    let mut checked = 0;
    for row in &moved {
        for (path, bytes) in before.iter().filter(|(p, _)| covers(row, p)) {
            checked += 1;
            if !created.iter().any(|c| covers(c, path)) {
                assert!(!after.contains_key(path), "{path} stayed in place");
            }
            assert!(
                after.iter().any(|(p, b)| {
                    b == bytes && created.iter().any(|c| covers(c, &stamp_placeholder(p)))
                }),
                "{path} is under no path the preview creates: {created:?}; after {:?}",
                after.keys().collect::<Vec<_>>()
            );
        }
    }
    (checked, after)
}

#[test]
fn every_file_under_a_go_state_folder_row_moves_under_a_path_the_preview_creates() {
    let fx = go_project_with_user_settings();
    fx.write(&st("notes/one.md"), "note one");
    fx.write(&st("notes/deep/two.md"), "note two");
    let step = step_named(&fx.update_plan(), "go-state");
    let (checked, _) = apply_and_follow_moves(&fx, &step);
    assert!(
        checked >= 3,
        "the folder rows held only {checked} file(s): {step}"
    );
}

/// C-863 gap 2: the Go folder stays (it holds a nested checkout) while a proven file outside it
/// still moves.
#[test]
fn the_go_state_preview_of_a_staying_folder_names_what_still_moves() {
    let mut fx = GoFx::new();
    fx.deployed(&st("config/sections/a.yaml"), "a: 1\n");
    fx.deployed(".claude/workflows/free.md", "# free\n");
    fx.write(&st("kept/checkout/.git"), "gitdir: /nowhere\n");
    fx.manifest();
    let step = step_named(&fx.update_plan(), "go-state");
    assert_eq!(step["preview"]["layout"], json!("folder_stays"), "{step}");
    assert_eq!(step["state"], json!("needs_decision"), "{step}");
    let (checked, after) = apply_and_follow_moves(&fx, &step);
    assert!(checked >= 1, "{step}");
    assert!(after.contains_key(&st("config/sections/a.yaml")), "{step}");
}

/// C-863 gap 2: the earlier state folder moves into a new state folder; a name both sides
/// hold stays where it is, so no `move` row may stand for it.
#[test]
fn the_go_state_preview_of_the_earlier_state_names_what_moves_into_the_new_folder() {
    let fx = GoFx::new();
    let earlier = |rel: &str| format!("{EARLIER_PROJECT_DIR}/{rel}");
    fx.write(&st("project.yaml"), "new profile\n");
    fx.write(&earlier("project.yaml"), "old profile\n");
    fx.write(&earlier("manifests/generation.json"), "{\"g\":1}\n");
    fx.write(&earlier("state/github/counts.json"), "{}\n");
    fx.write(&earlier("reports/r.md"), "# r\n");
    let step = step_named(&fx.update_plan(), "go-state");
    assert_eq!(
        step["preview"]["layout"],
        json!("legacy_into_new"),
        "{step}"
    );
    let (checked, after) = apply_and_follow_moves(&fx, &step);
    assert!(checked >= 2, "{step}");
    assert_eq!(
        after.get(&earlier("project.yaml")).map(|b| b.as_slice()),
        Some(b"old profile\n".as_slice()),
        "{step}"
    );
}

/// C-863 gap 2: local settings that name the Go folder get the printed command with the rewrite
/// pick; its preview names the local file it rewrites.
#[test]
fn the_go_state_preview_with_the_rewrite_pick_names_the_local_settings_it_changes() {
    const LOCAL: &str = ".claude/settings.local.json";
    let mut fx = GoFx::new();
    fx.deployed(&st("config/sections/a.yaml"), "a: 1\n");
    fx.deployed(&st("status_line.sh"), "#!/bin/sh\necho line\n");
    fx.write(
        LOCAL,
        &json!({"statusLine": {"type": "command",
                "command": format!("bash {}", st("status_line.sh"))}})
        .to_string(),
    );
    fx.manifest();
    let step = step_named(&fx.update_plan(), "go-state");
    assert!(
        step["apply"]["argv"]
            .as_array()
            .is_some_and(|w| w.contains(&json!("--rewrite-local-references"))),
        "{step}"
    );
    assert!(
        previewed(&step).unwrap().contains(LOCAL),
        "the preview names the local settings: {step}"
    );
    go_compare_folders(&fx, &step);
}

/// C-863 gap 2: after the answers change, the ci preview names the workflow it merges and keeps
/// the file it no longer generates as `stale`, which the apply leaves alone.
#[test]
fn the_ci_preview_of_changed_answers_names_the_merge_and_leaves_the_stale_file() {
    let fx = Fx::new();
    fx.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    let mut answers = ci_answers();
    answers["ci"]["deploy"] = json!({"enabled": true, "target": "pages"});
    fx.with_profile_of(answers);
    let first = step_named(&fx.plan(), "ci");
    assert_eq!(fx.apply_step(&first)["ok"], json!(true), "{first}");

    let mut answers = ci_answers();
    answers["checks"][1]["command"] = json!("cargo test --locked");
    fx.with_profile_of(answers);
    let ci = step_named(&fx.plan(), "ci");
    assert_eq!(ci["state"], json!("ready"), "{ci}");
    let actions: BTreeSet<&str> = ci["preview"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["action"].as_str())
        .collect();
    assert!(
        actions.contains("merge") && actions.contains("stale"),
        "{ci}"
    );
    let said = previewed(&ci).unwrap_or_else(|e| panic!("{e}"));
    let before = fx.files();
    let v = fx.apply_step(&ci);
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(said, written(&before, &fx.files()), "{ci}");
}

/// C-863 gap 2: a workflow edited by hand is a `conflict`: the step prints no command and its
/// preview names nothing to write.
#[test]
fn the_ci_preview_of_a_hand_edited_workflow_names_no_write() {
    let fx = Fx::new();
    fx.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    fx.with_profile_of(ci_answers());
    let first = step_named(&fx.plan(), "ci");
    assert_eq!(fx.apply_step(&first)["ok"], json!(true), "{first}");
    // Edited by hand and changed by the answers: both sides moved from the recorded text.
    fx.write(".github/workflows/moai-check.yml", "name: mine\n");
    let mut answers = ci_answers();
    answers["checks"][1]["command"] = json!("cargo test --locked");
    fx.with_profile_of(answers);
    let ci = step_named(&fx.plan(), "ci");
    assert_eq!(ci["state"], json!("conflict"), "{ci}");
    assert!(ci["apply"].is_null(), "{ci}");
    assert!(previewed(&ci).unwrap().is_empty(), "{ci}");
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
