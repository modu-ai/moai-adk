//! What the check engine does with a project's check contract
//! (SPEC-20261231-project-check-contract), driven in temporary folders. The declared commands
//! are fakes that write one line each to a log outside the repository, so what ran is counted by
//! that log and no language toolchain is used. Each fixture has its own HOME, where the pass
//! records stay from one run to the next, and its own slot folder.
// The declared commands are `sh -c` commands (C-977), so the runs are `cfg(unix)`.
#![cfg_attr(windows, allow(dead_code, unused_imports))]

mod common;
use common::git::{git, git_ok};
use moai_cli::project_ci_plan::{ci_plan, CiRequest};
use moai_cli::state_root::MOAI_DIR;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::TempDir;

struct Fixture {
    repo: TempDir,
    home: TempDir,
    /// The call log, the slot folder and the tool version file, all outside the repository.
    side: TempDir,
    base: String,
}

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

impl Fixture {
    /// A repository of `files` whose profile holds `structure` and the checks `checks` makes
    /// from the path of the call log.
    fn new(structure: Value, checks: impl Fn(&str) -> Value, files: &[(&str, &str)]) -> Fixture {
        let (repo, home, side) = (
            TempDir::new().unwrap(),
            TempDir::new().unwrap(),
            TempDir::new().unwrap(),
        );
        // The folder `project-register` makes; the records live under it.
        fs::create_dir_all(home.path().join(MOAI_DIR).join("projects/demo")).unwrap();
        fs::write(
            side.path().join("limits.json"),
            r#"{"max":4,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
        )
        .unwrap();
        fs::write(side.path().join("tool-version"), "v1\n").unwrap();
        let mut fixture = Fixture {
            repo,
            home,
            side,
            base: String::new(),
        };
        let root = fixture.repo.path().to_path_buf();
        git_ok(&root, &["init", "-q", "-b", "main"]);
        git_ok(&root, &["config", "user.email", "t@example.invalid"]);
        git_ok(&root, &["config", "user.name", "t"]);
        let log = fixture.log_path().display().to_string();
        fixture.profile(&structure, &checks(&log));
        for (rel, text) in files {
            put(&root, rel, text);
        }
        // The run writes its logs under `target/`, which no commit of the fixture takes.
        put(&root, ".gitignore", "target/\n");
        fixture.commit("base");
        fixture.base = fixture.head();
        fixture
    }

    fn log_path(&self) -> PathBuf {
        self.side.path().join("calls.log")
    }

    fn profile(&self, structure: &Value, checks: &Value) {
        let profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "A workspace",
            "tools": ["Node"], "development_methods": ["TDD"], "hosts": ["claude"],
            "structure": structure, "checks": checks,
        });
        put(
            self.repo.path(),
            &format!("{MOAI_DIR}/project.yaml"),
            &serde_json::to_string_pretty(&profile).unwrap(),
        );
    }

    fn commit(&self, message: &str) {
        git_ok(self.repo.path(), &["add", "-A"]);
        git_ok(
            self.repo.path(),
            &["commit", "-q", "--allow-empty", "-m", message],
        );
    }

    fn head(&self) -> String {
        git(self.repo.path(), &["rev-parse", "HEAD"])
            .trim()
            .to_string()
    }

    /// Writes `changes` and commits them.
    fn change(&self, changes: &[(&str, &str)]) {
        for (rel, text) in changes {
            put(self.repo.path(), rel, text);
        }
        self.commit("change");
    }

    /// One `check affected` run of the range from the base to the head, `--card` unless
    /// [`Fixture::run_as`] says otherwise: the whole answer and the lines the fake commands
    /// wrote during it, sorted.
    fn run(&self) -> (Value, Vec<String>) {
        self.run_as(&["--card", "--keep-going"])
    }

    /// One `check affected` of the range from the base to the head, not yet started.
    fn command(&self, pick: &[&str]) -> Command {
        let range = format!("{}..{}", self.base, self.head());
        let mut command = Command::new(crate::common::MOAI_BIN);
        command
            .args(["check", "affected", &range, "--dir"])
            .arg(self.repo.path())
            .arg("--slot-dir")
            .arg(self.side.path())
            .args(pick)
            .env("HOME", self.home.path())
            .env_remove("MOAI_HOME")
            .env_remove("CARGO_TARGET_DIR")
            .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
            .stdin(Stdio::null());
        command
    }

    /// [`Fixture::run`] with `pick` in place of `--card --keep-going`.
    fn run_as(&self, pick: &[&str]) -> (Value, Vec<String>) {
        let _ = fs::remove_file(self.log_path());
        let out = self.command(pick).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let answer: Value = serde_json::from_str(text.lines().next().unwrap_or(""))
            .unwrap_or_else(|_| panic!("{text} / {}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(answer["ok"], true, "{answer}");
        let mut calls: Vec<String> = fs::read_to_string(self.log_path())
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect();
        calls.sort();
        (answer["result"].clone(), calls)
    }

    fn calls(&self) -> Vec<String> {
        self.run().1
    }
}

/// The entry of `result.contract` for one instance.
fn entry<'a>(result: &'a Value, check: &str, package: Option<&str>) -> &'a Value {
    result["contract"]
        .as_array()
        .unwrap_or_else(|| panic!("no contract entries in {result}"))
        .iter()
        .find(|e| e["check"] == check && e["package"].as_str() == package)
        .unwrap_or_else(|| panic!("no entry {check} {package:?} in {result}"))
}

/// A fake command that logs `word` and the package folder it ran in.
fn fake(word: &str, log: &str) -> String {
    format!("echo \"{word} $(git rev-parse --show-prefix)\" >> '{log}'")
}

fn node_structure() -> Value {
    json!({
        "layout": "monorepo",
        "packages": [
            {"id": "web", "path": "apps/web", "kind": "app", "depends_on": ["ui"]},
            {"id": "admin", "path": "apps/admin", "kind": "app"},
            {"id": "ui", "path": "packages/ui", "kind": "package"}
        ],
        "shared": ["pnpm-lock.yaml"],
        "no_effect": ["docs/**", "*.md", "apps/web/*.md"]
    })
}

fn node_checks(log: &str) -> Value {
    json!([
        {"id": "unit", "command": fake("unit", log), "each": "package"},
        {"id": "lint", "command": fake("lint", log)},
        {"id": "e2e", "command": fake("e2e", log), "inputs": ["web"], "stage": "landing"}
    ])
}

const NODE_FILES: &[(&str, &str)] = &[
    ("apps/web/index.ts", "export const a = 1;\n"),
    ("apps/web/NOTES.md", "a\n"),
    ("apps/admin/index.ts", "export const a = 1;\n"),
    ("packages/ui/index.ts", "export const a = 1;\n"),
    ("pnpm-lock.yaml", "a\n"),
    ("tsconfig.json", "{}\n"),
    ("docs/guide.md", "a\n"),
];

fn node() -> Fixture {
    Fixture::new(node_structure(), node_checks, NODE_FILES)
}

const EVERY_CHANGE_CHECK: &[&str] = &[
    "lint ",
    "unit apps/admin/",
    "unit apps/web/",
    "unit packages/ui/",
];

/// AC-3: with no record every instance of the change stage runs, in its package folder, and a
/// landing-stage check does not; with records and nothing changed, none runs.
#[test]
#[cfg(unix)]
fn affected_runs_every_instance_once_and_then_reuses_it() {
    let fixture = node();
    let (first, calls) = fixture.run();
    assert_eq!(calls, EVERY_CHANGE_CHECK);
    assert_eq!(entry(&first, "unit", Some("web"))["outcome"], "ran");
    assert_eq!(entry(&first, "unit", Some("web"))["reason"], "no record");
    let head = fixture.head();

    let (second, calls) = fixture.run();
    assert_eq!(calls, Vec::<String>::new());
    let reused = entry(&second, "unit", Some("web"));
    assert_eq!(reused["outcome"], "reused");
    assert_eq!(reused["head"], head.as_str());
    assert!(
        Path::new(reused["log"].as_str().unwrap()).is_file(),
        "{reused}"
    );
}

#[test]
#[cfg(unix)]
fn affected_narrows_to_what_a_change_can_reach() {
    let fixture = node();
    fixture.run();

    fixture.change(&[("apps/admin/index.ts", "export const a = 2;\n")]);
    let (result, calls) = fixture.run();
    assert_eq!(calls, ["lint ", "unit apps/admin/"]);
    let admin = entry(&result, "unit", Some("admin"))["reason"]
        .as_str()
        .unwrap();
    assert!(admin.contains("apps/admin/index.ts"), "{admin}");

    // A package others depend on runs its own checks and theirs.
    fixture.change(&[("packages/ui/index.ts", "export const a = 2;\n")]);
    assert_eq!(
        fixture.calls(),
        ["lint ", "unit apps/web/", "unit packages/ui/"]
    );

    // `no_effect` outside every package folder reaches no check.
    fixture.change(&[("docs/guide.md", "b\n")]);
    assert_eq!(fixture.calls(), Vec::<String>::new());

    // Inside a package folder it is that package's file.
    fixture.change(&[("apps/web/NOTES.md", "b\n")]);
    assert_eq!(fixture.calls(), ["lint ", "unit apps/web/"]);
}

#[test]
#[cfg(unix)]
fn affected_single_app_at_the_root_skips_a_no_effect_change() {
    let fixture = Fixture::new(
        json!({
            "layout": "single",
            "packages": [{"id": "app", "path": ".", "kind": "app"}],
            "no_effect": ["docs/**"]
        }),
        |log| json!([{"id": "test", "command": fake("test", log)}]),
        &[
            ("index.ts", "export const a = 1;\n"),
            ("docs/guide.md", "a\n"),
        ],
    );
    assert_eq!(fixture.calls(), ["test "]);
    fixture.change(&[("docs/guide.md", "b\n")]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
    fixture.change(&[("index.ts", "export const a = 2;\n")]);
    assert_eq!(fixture.calls(), ["test "]);
}

/// AC-5: a file no package holds, a shared file, a changed mode and a renamed file reach every
/// check that could read them.
#[test]
#[cfg(unix)]
fn widen_for_a_root_file_a_shared_file_a_mode_and_a_rename() {
    let fixture = node();
    fixture.run();

    fixture.change(&[("tsconfig.json", "{\"a\": 1}\n")]);
    assert_eq!(fixture.calls(), EVERY_CHANGE_CHECK);

    fixture.change(&[("pnpm-lock.yaml", "b\n")]);
    assert_eq!(fixture.calls(), EVERY_CHANGE_CHECK);

    git_ok(
        fixture.repo.path(),
        &["update-index", "--chmod=+x", "apps/admin/index.ts"],
    );
    git_ok(fixture.repo.path(), &["commit", "-q", "-m", "mode"]);
    git_ok(fixture.repo.path(), &["checkout", "-q", "--", "."]);
    assert_eq!(fixture.calls(), ["lint ", "unit apps/admin/"]);

    git_ok(
        fixture.repo.path(),
        &["mv", "apps/admin/index.ts", "apps/admin/main.ts"],
    );
    fixture.commit("rename");
    assert_eq!(fixture.calls(), ["lint ", "unit apps/admin/"]);
}

/// AC-5: a changed tool version, a changed contract, a damaged record and an uncommitted change
/// each run the check and name that reason.
#[test]
#[cfg(unix)]
fn widen_for_a_tool_a_contract_a_record_and_a_dirty_tree() {
    let side = TempDir::new().unwrap();
    let version = side.path().join("tool-version");
    fs::write(&version, "v1\n").unwrap();
    let mut structure = node_structure();
    structure["tools"] = json!([{"id": "node", "version": format!("cat '{}'", version.display())}]);
    let fixture = Fixture::new(structure.clone(), node_checks, NODE_FILES);
    fixture.run();
    let reason = |result: &Value| {
        entry(result, "unit", Some("admin"))["reason"]
            .as_str()
            .unwrap()
            .to_string()
    };

    fs::write(&version, "v2\n").unwrap();
    let (result, calls) = fixture.run();
    assert_eq!(calls, EVERY_CHANGE_CHECK);
    assert!(reason(&result).contains("tool"), "{result}");

    fs::remove_file(&version).unwrap();
    let (result, calls) = fixture.run();
    assert_eq!(calls, EVERY_CHANGE_CHECK);
    assert!(reason(&result).contains("node"), "{result}");
    fs::write(&version, "v2\n").unwrap();

    let records = fixture
        .home
        .path()
        .join(MOAI_DIR)
        .join("projects/demo/check-records");
    for file in fs::read_dir(&records).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            fs::write(path, "{").unwrap();
        }
    }
    let (result, calls) = fixture.run();
    assert_eq!(calls, EVERY_CHANGE_CHECK);
    assert!(reason(&result).contains("record"), "{result}");

    put(fixture.repo.path(), "apps/admin/new.ts", "export {};\n");
    let (result, calls) = fixture.run();
    assert_eq!(calls, ["lint ", "unit apps/admin/"]);
    assert!(reason(&result).contains("apps/admin/new.ts"), "{result}");
}

/// AC-7: a check with `evidence: never` runs every time; a failed run leaves no record and ends
/// the reuse of an earlier pass of the same fingerprint; `quick` leaves no record.
#[test]
#[cfg(unix)]
fn records_are_kept_only_for_a_full_clean_pass() {
    let gate = TempDir::new().unwrap();
    let open = gate.path().join("open");
    fs::write(&open, "").unwrap();
    let checks = |log: &str| {
        json!([
            {"id": "audit", "command": fake("audit", log), "evidence": "never"},
            {"id": "gated", "command": format!("{} && test -f '{}'", fake("gated", log), open.display())},
            {"id": "narrow", "command": fake("narrow", log), "quick": fake("quick", log)}
        ])
    };
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    assert_eq!(fixture.calls(), ["audit ", "gated ", "quick "]);
    assert_eq!(fixture.calls(), ["audit ", "quick "]);

    // The same fingerprint fails (the gate file is outside the inputs): a bare run reads no
    // record, so it starts the check again with `command`, and its failure ends the earlier
    // pass.
    fs::remove_file(&open).unwrap();
    let (result, calls) = fixture.run_as(&["--keep-going"]);
    assert_eq!(calls, ["audit ", "gated ", "narrow "]);
    assert_eq!(entry(&result, "gated", None)["outcome"], "failed");
    let (result, calls) = fixture.run();
    assert_eq!(calls, ["audit ", "gated "]);
    assert_eq!(entry(&result, "gated", None)["outcome"], "failed");
}

/// AC-7: a failed run ends the earlier pass of the same inputs, also when it ran over an
/// uncommitted file, so it could never have been kept as a pass.
#[test]
#[cfg(unix)]
fn records_of_a_pass_end_at_a_failed_run_over_a_dirty_tree() {
    let gate = TempDir::new().unwrap();
    let open = gate.path().join("open");
    fs::write(&open, "").unwrap();
    let checks = |log: &str| {
        json!([{"id": "gated",
                "command": format!("{} && test -f '{}'", fake("gated", log), open.display())}])
    };
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    assert_eq!(fixture.calls(), ["gated "]);
    assert_eq!(fixture.calls(), Vec::<String>::new());

    let stray = fixture.repo.path().join("apps/admin/new.ts");
    fs::write(&stray, "export {};\n").unwrap();
    fs::remove_file(&open).unwrap();
    let (result, calls) = fixture.run();
    assert_eq!(calls, ["gated "]);
    assert_eq!(entry(&result, "gated", None)["outcome"], "failed");

    fs::remove_file(&stray).unwrap();
    fs::write(&open, "").unwrap();
    assert_eq!(fixture.calls(), ["gated "]);
}

fn planned(checks: Value) -> Result<Vec<(String, String)>, String> {
    let root = TempDir::new().unwrap();
    let path = root
        .path()
        .join(moai_cli::state_root::rel(root.path(), "project.yaml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small tool",
        "tools": ["Node"], "development_methods": ["TDD"], "hosts": ["claude"],
        "work_flow": {"flow": "github-flow", "integration_branch": "trunk"},
        "ci": {"kind": "cli", "systems": ["linux"], "deploy": {"enabled": false},
               "visibility": "public", "strict": "report"},
        "structure": {"layout": "monorepo", "packages": [
            {"id": "web", "path": "apps/web", "kind": "app"}
        ]},
        "checks": checks
    });
    fs::write(path, serde_json::to_vec_pretty(&profile).unwrap()).unwrap();
    let request = CiRequest {
        protocol_version: 1,
        runs_per_month: Some(40),
        language: None,
        remove: Vec::new(),
    };
    ci_plan(root.path(), request)
        .map(|p| {
            let plan = serde_json::to_value(p).unwrap();
            plan["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| (f["path"].to_string(), f["rendered_sha256"].to_string()))
                .collect()
        })
        .map_err(|e| e.to_string())
}

/// AC-19 (REQ-26): a generated workflow would run the command once at the root, so none is
/// planned, and the answer names the checks and what to do.
#[test]
fn ci_plan_refuses_a_check_that_runs_once_per_package() {
    let error = planned(json!([
        {"id": "unit", "command": "pnpm test", "each": "package"},
        {"id": "style", "command": "pnpm lint"},
        {"id": "types", "command": "pnpm tsc", "each": "package"}
    ]))
    .unwrap_err();
    for part in [
        "unit",
        "types",
        "once at the root",
        "without `each`",
        "by hand",
    ] {
        assert!(error.contains(part), "{part}: {error}");
    }
    assert!(!error.contains("style"), "{error}");
}

#[test]
fn ci_plan_without_each_plans_the_same_files_as_before() {
    let plain = planned(json!([{"id": "unit", "command": "pnpm test"}])).unwrap();
    let staged = planned(json!([
        {"id": "unit", "command": "pnpm test", "stage": "landing", "inputs": ["web"]}
    ]))
    .unwrap();
    assert!(!plain.is_empty());
    assert_eq!(plain, staged);
}

fn reference_structure() -> Value {
    json!({
        "layout": "monorepo",
        "packages": [
            {"id": "web", "path": "apps/web", "kind": "app"},
            {"id": "admin", "path": "apps/admin", "kind": "app"},
            {"id": "ui", "path": "packages/ui", "kind": "package"}
        ],
        "no_effect": ["docs/**", "apps/docs/**"]
    })
}

fn web_check(log: &str) -> Value {
    json!([{"id": "e", "command": fake("e", log), "inputs": ["web"]}])
}

/// A fixture with one check over `web`, whose pass over `files` on top of the node files is
/// recorded.
fn referencing(files: &[(&str, &str)]) -> Fixture {
    let mut all = NODE_FILES.to_vec();
    all.extend_from_slice(files);
    let fixture = Fixture::new(reference_structure(), web_check, &all);
    assert_eq!(fixture.calls(), ["e "]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
    fixture
}

/// Changes `target` and asserts that the check runs again and names `reference`.
fn reached(fixture: &Fixture, target: &str, reference: &str) {
    fixture.change(&[(target, "changed\n")]);
    let (result, calls) = fixture.run();
    assert_eq!(calls, ["e "], "{target}: {result}");
    let named = entry(&result, "e", None)["references"].to_string();
    assert!(named.contains(reference), "{target}: {named}");
}

/// AC-16: an undeclared `../` reference into another package, to a folder and to a `no_effect`
/// file makes a change of the target run the check and names `file:line`.
#[test]
#[cfg(unix)]
fn references_reach_a_package_a_folder_and_a_no_effect_file() {
    let file = referencing(&[("apps/web/a.ts", "// x\nimport '../admin/index.ts';\n")]);
    // A sibling of the named file: the whole owning package is an input.
    reached(&file, "apps/admin/other.ts", "apps/web/a.ts:2");

    let folder = referencing(&[(
        "apps/web/a.json",
        "{\"include\": [\"../../packages/ui/\"]}\n",
    )]);
    reached(&folder, "packages/ui/index.ts", "apps/web/a.json:1");

    let quiet = referencing(&[("apps/web/a.sh", "cat ../../docs/guide.md\n")]);
    reached(&quiet, "docs/guide.md", "apps/web/a.sh:1");
}

/// AC-16: a reference that resolves only from the package folder, one through a symbolic link
/// and one behind a second reference are followed.
#[test]
#[cfg(unix)]
fn references_follow_the_package_folder_a_link_and_a_second_reference() {
    let package = referencing(&[(
        "apps/web/src/deep/c.json",
        "{\"path\": \"../admin/index.ts\"}\n",
    )]);
    reached(
        &package,
        "apps/admin/index.ts",
        "apps/web/src/deep/c.json:1",
    );

    let second = referencing(&[
        ("apps/web/a.ts", "import '../admin/index.ts';\n"),
        ("apps/admin/b.ts", "import '../../packages/ui/index.ts';\n"),
    ]);
    reached(&second, "packages/ui/index.ts", "apps/admin/b.ts:1");

    let mut link = referencing(&[]);
    std::os::unix::fs::symlink(
        "../../docs/guide.md",
        link.repo.path().join("apps/web/guide"),
    )
    .unwrap();
    link.commit("link");
    link.base = link.head();
    assert_eq!(link.calls(), ["e "]);
    reached(&link, "docs/guide.md", "apps/web/guide:1");
}

/// AC-16: the same bytes at two places add each place's own target, and a reference to no
/// tracked path adds nothing.
#[test]
#[cfg(unix)]
fn references_resolve_from_their_own_place_and_skip_untracked_paths() {
    let line = "cat ../../docs/one.md\n";
    let twice = referencing(&[
        ("apps/web/r.sh", line),
        ("apps/web/sub/r.sh", line),
        ("docs/one.md", "a\n"),
        ("apps/docs/one.md", "a\n"),
    ]);
    reached(&twice, "apps/docs/one.md", "apps/web/sub/r.sh:1");

    let nothing = referencing(&[("apps/web/a.ts", "import '../admin/nothing.ts';\n")]);
    nothing.change(&[("apps/admin/index.ts", "changed\n")]);
    assert_eq!(nothing.calls(), Vec::<String>::new());
}

/// AC-16: a reference added after the first run is found on the next one.
#[test]
#[cfg(unix)]
fn references_added_later_are_found() {
    let fixture = referencing(&[]);
    fixture.change(&[("apps/web/a.ts", "import '../admin/index.ts';\n")]);
    assert_eq!(fixture.calls(), ["e "]);
    reached(&fixture, "apps/admin/index.ts", "apps/web/a.ts:1");
}

/// AC-16: a package at the repository root owns no referenced path, so a reference to a
/// `no_effect` root file adds that file alone.
#[test]
#[cfg(unix)]
fn references_to_a_root_file_do_not_pull_in_the_root_package() {
    let mut structure = reference_structure();
    structure["packages"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "root", "path": ".", "kind": "package"}));
    structure["no_effect"] = json!(["*.md"]);
    let mut all = NODE_FILES.to_vec();
    all.push(("apps/web/a.sh", "cat ../../NOTES.md\n"));
    all.push(("NOTES.md", "a\n"));
    let fixture = Fixture::new(structure, web_check, &all);
    assert_eq!(fixture.calls(), ["e "]);
    fixture.change(&[("apps/admin/index.ts", "changed\n")]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
    reached(&fixture, "NOTES.md", "apps/web/a.sh:1");
}

/// AC-16, REQ-20: a link that leaves the repository and a file whose object is absent run the
/// check every time, are named and leave no pass.
#[test]
#[cfg(unix)]
fn references_that_cannot_be_read_run_the_check_and_keep_no_pass() {
    let mut link = referencing(&[]);
    let outside = link.side.path().join("tool-version");
    std::os::unix::fs::symlink(outside, link.repo.path().join("apps/web/out")).unwrap();
    link.commit("link");
    link.base = link.head();
    for _ in 0..2 {
        let (result, calls) = link.run();
        assert_eq!(calls, ["e "]);
        let reason = entry(&result, "e", None)["reason"].to_string();
        assert!(reason.contains("apps/web/out"), "{reason}");
    }

    let gone = referencing(&[]);
    let root = gone.repo.path();
    let absent = "1111111111111111111111111111111111111111";
    git_ok(
        root,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{absent},apps/web/gone"),
        ],
    );
    // The index names a file no folder holds; the run must not read that as an edit.
    git_ok(root, &["update-index", "--skip-worktree", "apps/web/gone"]);
    let tree = git(root, &["write-tree", "--missing-ok"]);
    let head = gone.head();
    let commit = git(
        root,
        &["commit-tree", tree.trim(), "-p", &head, "-m", "gone"],
    );
    git_ok(root, &["update-ref", "HEAD", commit.trim()]);
    for _ in 0..2 {
        let (result, calls) = gone.run();
        assert_eq!(calls, ["e "]);
        let reason = entry(&result, "e", None)["reason"].to_string();
        assert!(reason.contains("apps/web/gone"), "{reason}");
    }
}

/// AC-4: the same three changes give the same answers in a project of three known languages and
/// in one whose packages were written by hand for a language nothing detects.
#[test]
#[cfg(unix)]
fn languages_do_not_change_what_a_change_reaches() {
    let answers = |extensions: [&str; 3], languages: [&[&str]; 3]| {
        let mut structure = node_structure();
        for (i, known) in languages.iter().enumerate() {
            if !known.is_empty() {
                structure["packages"][i]["languages"] = json!(known);
            }
        }
        let paths: Vec<String> = ["apps/web", "apps/admin", "packages/ui"]
            .iter()
            .zip(extensions)
            .map(|(folder, ext)| format!("{folder}/main.{ext}"))
            .collect();
        let mut files: Vec<(&str, &str)> = paths.iter().map(|p| (p.as_str(), "a\n")).collect();
        files.push(("docs/guide.md", "a\n"));
        let fixture = Fixture::new(structure, node_checks, &files);
        assert_eq!(fixture.calls(), EVERY_CHANGE_CHECK);
        [&paths[1], &paths[2], &"docs/guide.md".to_string()].map(|changed| {
            fixture.change(&[(changed, "changed\n")]);
            fixture.calls()
        })
    };
    let expected: [&[&str]; 3] = [
        &["lint ", "unit apps/admin/"],
        &["lint ", "unit apps/web/", "unit packages/ui/"],
        &[],
    ];
    assert_eq!(
        answers(["go", "ts", "py"], [&["go"], &["typescript"], &["python"]]),
        expected
    );
    assert_eq!(answers(["zzz", "qqq", "kkk"], [&[], &[], &[]]), expected);
}

/// AC-6: eight successive candidates run only what their changes reach, and every reused pass
/// names where it was taken. The checks are all of the change stage; no command of this slice
/// asks for a later stage with records.
#[test]
#[cfg(unix)]
fn candidates_in_a_row_run_only_what_changed() {
    let checks = |log: &str| {
        json!([
            {"id": "unit", "command": fake("unit", log), "each": "package"},
            {"id": "lint", "command": fake("lint", log)},
            {"id": "audit", "command": fake("audit", log), "evidence": "never"}
        ])
    };
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    let files = |folder: &str, count: usize| -> Vec<String> {
        (0..count).map(|n| format!("{folder}/f{n}.ts")).collect()
    };
    let seven = [files("apps/web", 4), files("apps/admin", 3)].concat();
    let candidates: [(Vec<String>, &[&str]); 8] = [
        (
            Vec::new(),
            &[
                "audit ",
                "lint ",
                "unit apps/admin/",
                "unit apps/web/",
                "unit packages/ui/",
            ],
        ),
        (
            seven,
            &["audit ", "lint ", "unit apps/admin/", "unit apps/web/"],
        ),
        (Vec::new(), &["audit "]),
        (
            files("packages/ui", 5),
            &["audit ", "lint ", "unit apps/web/", "unit packages/ui/"],
        ),
        (
            files("apps/admin", 7),
            &["audit ", "lint ", "unit apps/admin/"],
        ),
        (Vec::new(), &["audit "]),
        (files("docs", 5), &["audit "]),
        (Vec::new(), &["audit "]),
    ];
    let mut last = Value::Null;
    for (n, (changed, expected)) in candidates.into_iter().enumerate() {
        let text = format!("candidate {n}\n");
        let changes: Vec<(&str, &str)> = changed
            .iter()
            .map(|p| (p.as_str(), text.as_str()))
            .collect();
        fixture.change(&changes);
        let (result, calls) = fixture.run();
        assert_eq!(calls, expected, "candidate {n}: {result}");
        for e in result["contract"].as_array().unwrap() {
            if e["outcome"] == "reused" {
                assert!(
                    e["head"].as_str().is_some_and(|h| h.len() == 40)
                        && e["at"].as_u64().is_some_and(|at| at > 0)
                        && Path::new(e["log"].as_str().unwrap()).is_file(),
                    "{e}"
                );
            }
        }
        last = result;
    }
    let entries = last["contract"].as_array().unwrap();
    assert_eq!(entries.len(), 5, "{last}");
    assert!(
        entries
            .iter()
            .all(|e| e["outcome"] == "reused" || e["outcome"] == "ran"),
        "{last}"
    );
    assert_eq!(last["result"], "PASS", "{last}");
}

/// AC-8: a check whose command is not there, one that fails and one that never started each
/// keep the run from PASS, `failed` for the second and `not_run` for the others.
#[test]
#[cfg(unix)]
fn verdict_keeps_a_missing_a_failed_and_an_unstarted_check_from_pass() {
    let checks = |log: &str| {
        json!([
            {"id": "bad", "command": "exit 1"},
            {"id": "gone", "command": "moai-no-such-command-c762"},
            {"id": "fine", "command": fake("fine", log)}
        ])
    };
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    let (all, calls) = fixture.run();
    assert_eq!(calls, ["fine "]);
    assert_eq!(all["result"], "FAIL", "{all}");
    assert_eq!(entry(&all, "bad", None)["outcome"], "failed");
    assert_eq!(entry(&all, "gone", None)["outcome"], "not_run");
    assert_eq!(entry(&all, "gone", None)["reason"], "command not found");

    fixture.change(&[("apps/web/index.ts", "changed\n")]);
    let (stopped, calls) = fixture.run_as(&["--card"]);
    assert_eq!(calls, Vec::<String>::new());
    assert_eq!(stopped["result"], "FAIL", "{stopped}");
    for (check, outcome) in [("bad", "failed"), ("gone", "not_run"), ("fine", "not_run")] {
        assert_eq!(
            entry(&stopped, check, None)["outcome"],
            outcome,
            "{stopped}"
        );
    }
}

/// AC-9: a run that waited for the only work slot while another passed the same inputs starts
/// nothing of its own.
#[test]
#[cfg(unix)]
fn slot_wait_answers_reused_after_the_other_run_passed() {
    let checks =
        |log: &str| json!([{"id": "slow", "command": format!("{} && sleep 4", fake("slow", log))}]);
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    fs::write(
        fixture.side.path().join("limits.json"),
        r#"{"max":1,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
    )
    .unwrap();
    let first = fixture
        .command(&["--card", "--keep-going"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while !fs::read_to_string(fixture.log_path())
        .unwrap_or_default()
        .contains("slow")
    {
        assert!(
            started.elapsed().as_secs() < 120,
            "the first run never began"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let second = fixture
        .command(&["--card", "--keep-going"])
        .output()
        .unwrap();
    let first = first.wait_with_output().unwrap();
    let answer = |out: &std::process::Output| -> Value {
        serde_json::from_str(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or(""),
        )
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stdout)))
    };
    assert_eq!(
        entry(&answer(&first)["result"], "slow", None)["outcome"],
        "ran"
    );
    let waited = answer(&second);
    assert_eq!(
        entry(&waited["result"], "slow", None)["outcome"],
        "reused",
        "{waited}"
    );
    assert_eq!(
        fs::read_to_string(fixture.log_path())
            .unwrap()
            .lines()
            .count(),
        1
    );
}

/// AC-5: a check runs when a path its `inputs` name changes, also under `no_effect` or in a
/// package it does not depend on.
#[test]
#[cfg(unix)]
fn widen_for_the_paths_a_check_names() {
    let checks = |log: &str| {
        json!([
            {"id": "docs", "command": fake("docs", log), "inputs": ["docs"]},
            {"id": "ui", "command": fake("ui", log), "inputs": ["ui", "apps/admin/index.ts"]}
        ])
    };
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    assert_eq!(fixture.calls(), ["docs ", "ui "]);
    fixture.change(&[("docs/guide.md", "changed\n")]);
    assert_eq!(fixture.calls(), ["docs "]);
    fixture.change(&[("apps/admin/index.ts", "changed\n")]);
    assert_eq!(fixture.calls(), ["ui "]);
}

/// AC-5: with a package at the root, what no package folder holds and what only the root
/// package depends on reach every package's check, and another package reaches the root's.
#[test]
#[cfg(unix)]
fn widen_for_a_root_package_declared_beside_others() {
    let structure = json!({
        "layout": "monorepo",
        "packages": [
            {"id": "root", "path": ".", "kind": "package", "depends_on": ["tools"]},
            {"id": "web", "path": "apps/web", "kind": "app"},
            {"id": "tools", "path": "tools", "kind": "package"}
        ],
        "no_effect": ["docs/**"]
    });
    let checks =
        |log: &str| json!([{"id": "unit", "command": fake("unit", log), "each": "package"}]);
    let mut files = NODE_FILES.to_vec();
    files.push(("tools/gen.sh", "a\n"));
    let fixture = Fixture::new(structure, checks, &files);
    let every = ["unit ", "unit apps/web/", "unit tools/"];
    assert_eq!(fixture.calls(), every);
    fixture.change(&[("tsconfig.json", "changed\n")]);
    assert_eq!(fixture.calls(), every);
    fixture.change(&[("tools/gen.sh", "changed\n")]);
    assert_eq!(fixture.calls(), every);
    fixture.change(&[("apps/web/index.ts", "changed\n")]);
    assert_eq!(fixture.calls(), ["unit ", "unit apps/web/"]);
}

/// AC-16: a module path without its extension, or with the extension a build writes, names
/// the tracked file it stands for.
#[test]
#[cfg(unix)]
fn references_reach_a_file_named_without_its_extension() {
    for line in ["import '../admin/util';\n", "import '../admin/util.js';\n"] {
        let fixture = referencing(&[("apps/web/a.ts", line), ("apps/admin/util.ts", "a\n")]);
        reached(&fixture, "apps/admin/util.ts", "apps/web/a.ts:1");
    }
}

/// AC-16: a file an attribute calls binary is searched as every other.
#[test]
#[cfg(unix)]
fn references_are_found_in_a_file_an_attribute_calls_binary() {
    let fixture = referencing(&[
        (".gitattributes", "*.ts -diff\n"),
        ("apps/web/a.ts", "import '../admin/index.ts';\n"),
    ]);
    reached(&fixture, "apps/admin/index.ts", "apps/web/a.ts:1");
}

/// AC-16: a check's own command is read from the folder it runs in.
#[test]
#[cfg(unix)]
fn references_of_the_command_reach_from_its_folder() {
    let checks = |log: &str| {
        json!([{
            "id": "e",
            "command": format!("{} && cat ../admin/index.ts >/dev/null", fake("e", log)),
            "each": "package",
            "inputs": ["web"]
        }])
    };
    let fixture = Fixture::new(reference_structure(), checks, NODE_FILES);
    assert_eq!(fixture.calls(), ["e apps/web/"]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
    fixture.change(&[("apps/admin/index.ts", "changed\n")]);
    assert_eq!(fixture.calls(), ["e apps/web/"]);
}

/// AC-16, REQ-20: what cannot be followed inside the commit, a `..` behind a symbolic link and
/// a submodule, runs the check every time and keeps no pass.
#[test]
#[cfg(unix)]
fn references_that_cannot_be_followed_keep_no_pass() {
    let runs_twice = |fixture: &Fixture, named: &str| {
        for _ in 0..2 {
            let (result, calls) = fixture.run();
            assert_eq!(calls, ["e "], "{result}");
            let reason = entry(&result, "e", None)["reason"].to_string();
            assert!(reason.contains(named), "{reason}");
        }
    };

    let mut link = referencing(&[]);
    std::os::unix::fs::symlink("../../packages/ui", link.repo.path().join("apps/web/dep")).unwrap();
    put(
        link.repo.path(),
        "apps/web/a.sh",
        "cat dep/../x ./dep/../../admin\n../web/dep/../y\n",
    );
    link.commit("link");
    link.base = link.head();
    runs_twice(&link, "apps/web/a.sh");

    let mut module = referencing(&[]);
    let head = module.head();
    git_ok(
        module.repo.path(),
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{head},apps/web/vendor"),
        ],
    );
    fs::create_dir_all(module.repo.path().join("apps/web/vendor")).unwrap();
    git_ok(module.repo.path(), &["commit", "-q", "-m", "module"]);
    module.base = module.head();
    runs_twice(&module, "apps/web/vendor");
}

/// One check that logs itself and then runs `then`. The command is a script outside the
/// repository: one line with both temporary paths would pass the command length limit.
fn scripted(side: &Path, then: &str) -> impl Fn(&str) -> Value {
    let script = side.join("gated.sh");
    let then = then.to_string();
    move |log: &str| {
        fs::write(&script, format!("{}\n{then}\n", fake("gated", log))).unwrap();
        json!([{"id": "gated", "command": format!("sh '{}'", script.display())}])
    }
}

/// [`scripted`] whose first run alone does `then`.
fn gated_once(side: &Path, then: &str) -> impl Fn(&str) -> Value {
    let first = format!("if [ ! -e \"$0.done\" ]; then\n  : > \"$0.done\"\n  {then}\nfi");
    scripted(side, &first)
}

/// AC-7: a pass over a file git neither tracks nor ignores is not kept, so the next run over
/// the committed files alone starts the check.
#[test]
#[cfg(unix)]
fn records_are_not_kept_over_an_untracked_input() {
    let checks = |log: &str| json!([{"id": "gated", "command": fake("gated", log)}]);
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    let stray = fixture.repo.path().join("apps/admin/new.ts");
    fs::write(&stray, "export {};\n").unwrap();
    assert_eq!(fixture.calls(), ["gated "]);

    fs::remove_file(&stray).unwrap();
    assert_eq!(fixture.calls(), ["gated "]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
}

/// AC-7: a pass whose inputs changed while its command ran is not kept.
#[test]
#[cfg(unix)]
fn records_are_not_kept_when_an_input_changes_during_the_run() {
    let side = TempDir::new().unwrap();
    let checks = gated_once(side.path(), "echo x >> apps/admin/index.ts");
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    assert_eq!(fixture.calls(), ["gated "]);

    git_ok(
        fixture.repo.path(),
        &["checkout", "-q", "--", "apps/admin/index.ts"],
    );
    assert_eq!(fixture.calls(), ["gated "]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
}

/// AC-7: a pass during which HEAD moved is not kept, though the worktree is clean afterwards.
#[test]
#[cfg(unix)]
fn records_are_not_kept_when_head_moves_during_the_run() {
    let side = TempDir::new().unwrap();
    let checks = gated_once(
        side.path(),
        "echo x >> apps/admin/index.ts; \
         git -c user.name=t -c user.email=t@example.com commit -qam during",
    );
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    let before = fixture.head();
    assert_eq!(fixture.calls(), ["gated "]);
    assert_ne!(fixture.head(), before, "the command did not commit");

    git_ok(fixture.repo.path(), &["reset", "-q", "--hard", &before]);
    assert_eq!(fixture.calls(), ["gated "]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
}

/// REQ-7: a record is reused only while its log is there and it names the inputs asked for.
#[test]
#[cfg(unix)]
fn records_without_a_log_or_of_other_inputs_are_not_reused() {
    let checks = |log: &str| json!([{"id": "gated", "command": fake("gated", log)}]);
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    assert_eq!(fixture.calls(), ["gated "]);
    assert_eq!(fixture.calls(), Vec::<String>::new());
    let records = fixture
        .home
        .path()
        .join(MOAI_DIR)
        .join("projects/demo/check-records");

    fs::remove_dir_all(records.join("logs")).unwrap();
    let (result, calls) = fixture.run();
    assert_eq!(calls, ["gated "]);
    let reason = entry(&result, "gated", None)["reason"].to_string();
    assert!(reason.contains("log"), "{result}");

    for file in fs::read_dir(&records).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let mut record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            record["fingerprint"] = json!("0000");
            fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
        }
    }
    let (result, calls) = fixture.run();
    assert_eq!(calls, ["gated "]);
    let reason = entry(&result, "gated", None)["reason"].to_string();
    assert!(reason.contains("unreadable"), "{result}");
}

/// AC-7: a run stopped while its command ran leaves no pass and ends an earlier pass of the
/// same inputs.
#[test]
#[cfg(unix)]
fn records_of_a_pass_end_at_a_stopped_run() {
    let side = TempDir::new().unwrap();
    let checks = scripted(side.path(), "if [ -e \"$0.hold\" ]; then sleep 5; fi");
    let fixture = Fixture::new(node_structure(), checks, NODE_FILES);
    assert_eq!(fixture.calls(), ["gated "]);
    assert_eq!(fixture.calls(), Vec::<String>::new());

    // A bare run reads no record, so it starts the command again; stop it while that runs.
    let hold = side.path().join("gated.sh.hold");
    fs::write(&hold, "").unwrap();
    let _ = fs::remove_file(fixture.log_path());
    let mut stopped = fixture
        .command(&["--keep-going"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while !fs::read_to_string(fixture.log_path())
        .unwrap_or_default()
        .contains("gated")
    {
        assert!(started.elapsed().as_secs() < 120, "the run never began");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    stopped.kill().unwrap();
    stopped.wait().unwrap();

    fs::remove_file(&hold).unwrap();
    assert_eq!(fixture.calls(), ["gated "]);
}

/// AC-5: a changed contract runs every check and names the profile.
#[test]
#[cfg(unix)]
fn widen_for_a_changed_contract() {
    let fixture = node();
    fixture.run();

    let log = fixture.log_path().display().to_string();
    let mut checks = node_checks(&log);
    checks[1]["command"] = json!(fake("lint2", &log));
    fixture.profile(&node_structure(), &checks);
    fixture.commit("contract");
    let (result, calls) = fixture.run();
    assert_eq!(
        calls,
        [
            "lint2 ",
            "unit apps/admin/",
            "unit apps/web/",
            "unit packages/ui/"
        ]
    );
    let reason = entry(&result, "unit", Some("admin"))["reason"]
        .as_str()
        .unwrap();
    assert!(reason.contains("project.yaml"), "{result}");
}
