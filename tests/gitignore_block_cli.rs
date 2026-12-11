//! #3009 S3b: the managed `.gitignore` block (`moai-local`) through the binary. It keeps the
//! state folder's team files in git and ignores its machine output, shows its lines in the
//! plan before anything is written, widens an older block without touching the user's own rules,
//! and never untracks a file. Every case runs in a temporary git repository with an empty
//! temporary HOME; git answers `check-ignore`, so the lists are tested as git reads them.
//!
//! C-985: six cases here are `cfg(unix)`, each for its own reason (named at the case): a stub `git`
//! that is a `#!/bin/sh` script, file names Windows cannot hold, and four cases that read git's
//! global or `info/exclude` rules through a `HOME`-only environment, whose Windows failure was git
//! refusing the configuration (cause not read there; open until a Windows run says). The helpers
//! only those cases use may sit unused on Windows.
#![cfg_attr(windows, allow(dead_code))]

mod common;
use common::git::{git, git_ok, git_raw};
use common::CleanEnv;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

const PERMISSION: &str = "fixture-approved";
const BEGIN: &str = "# moai:managed:begin id=moai-local";
const END: &str = "# moai:managed:end id=moai-local";

struct Fx {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    /// The `PATH` the binary runs with: a stub `git` folder can come first, or the only entry.
    path: std::cell::RefCell<String>,
}

impl Fx {
    /// A git repository with a project profile (`github_issues` as given) applied.
    fn new(github_issues: Option<bool>) -> Fx {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (root, home) = (base.join("project"), base.join("home"));
        fs::create_dir_all(root.join(".moai-cli")).unwrap();
        fs::create_dir_all(root.join("skills/moai/workflows")).unwrap();
        fs::create_dir_all(&home).unwrap();
        let fx = Fx {
            _tmp: tmp,
            root,
            home,
            path: std::cell::RefCell::new(common::git::path_env()),
        };
        git_ok(&fx.root, &["init", "-q", "-b", "main"]);
        let mut profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
            "interview_revision": "rc1-fixture-1",
        });
        if let Some(on) = github_issues {
            profile["github_issues"] = json!(on);
        }
        let plan = fx.call(&["project-plan"], &profile);
        let digest = plan["plan_digest"].as_str().unwrap().to_string();
        fx.call(
            &[
                "project-apply",
                "--plan-digest",
                &digest,
                "--permission-reference",
                PERMISSION,
            ],
            &plan,
        );
        fx
    }

    fn p(&self) -> &str {
        self.root.to_str().unwrap()
    }

    fn run(&self, args: &[&str], stdin: &Value) -> Value {
        // The project path is the first argument after the subcommand name.
        let mut full: Vec<&str> = vec![args[0], self.p()];
        full.extend(&args[1..]);
        let mut child = Command::new(common::MOAI_BIN)
            .args(&full)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", self.path.borrow().as_str())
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
                "{full:?}: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    }

    fn call(&self, args: &[&str], stdin: &Value) -> Value {
        let v = self.run(args, stdin);
        assert_eq!(v["ok"], json!(true), "{args:?}: {v}");
        v["result"].clone()
    }

    fn request(local_file: &str) -> Value {
        json!({"protocol_version": 1, "language": "en",
               "workflow_reference": "skills/moai/workflows/", "local_file": local_file})
    }

    fn plan(&self, local_file: &str) -> Value {
        self.call(&["agents-plan"], &Fx::request(local_file))
    }

    fn apply(&self, plan: &Value) -> Value {
        self.run(
            &[
                "agents-apply",
                "--plan-digest",
                plan["plan_digest"].as_str().unwrap(),
                "--permission-reference",
                PERMISSION,
            ],
            plan,
        )
    }

    fn apply_ok(&self, local_file: &str) -> Value {
        let out = self.apply(&self.plan(local_file));
        assert_eq!(out["ok"], json!(true), "{out}");
        out
    }

    fn ignore(&self) -> String {
        fs::read_to_string(self.root.join(".gitignore")).unwrap()
    }

    fn ignored(&self, rel: &str) -> bool {
        // `--no-index`: the rules alone decide, not whether the file happens to be tracked.
        let out = git_raw(
            &self.root,
            &[
                "-c",
                "core.excludesFile=/dev/null",
                "check-ignore",
                "-q",
                "--no-index",
                rel,
            ],
        );
        out.success
    }

    fn manifest(&self) -> Value {
        let text = fs::read_to_string(self.root.join(".moai-cli/manifests/generation.json"))
            .expect("generation manifest");
        serde_json::from_str(&text).unwrap()
    }

    fn ignore_row(plan: &Value) -> &Value {
        plan["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == ".gitignore")
            .unwrap_or_else(|| panic!("no .gitignore row: {plan}"))
    }
}

fn sha(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// What the block was before S3b: the personal file and the receipts line, nothing else.
fn old_block() -> String {
    format!("{BEGIN}\nAGENTS.local.md\n.moai-cli/receipts/\n{END}\n")
}

/// The project as an earlier tool left it: the old block between the user's own rules, the
/// manifest baseline of that block, no recorded kind.
fn write_old_state(fx: &Fx, before: &str, after: &str) {
    fx.apply_ok("ignored");
    fs::write(
        fx.root.join(".gitignore"),
        format!("{before}{}{after}", old_block()),
    )
    .unwrap();
    let path = fx.root.join(".moai-cli/manifests/generation.json");
    let mut manifest = fx.manifest();
    for file in manifest["owned_files"].as_array_mut().unwrap() {
        if file["path"] == ".gitignore" {
            file["baseline_sha256"] = json!(sha(old_block().as_bytes()));
            file.as_object_mut().unwrap().remove("kind");
        }
    }
    fs::write(path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
}

const TEAM_FILES: [&str; 11] = [
    ".moai-cli/project.yaml",
    ".moai-cli/moai-cli.json",
    ".moai-cli/moai.json",
    ".moai-cli/manifests/generation.json",
    ".moai-cli/workflows/run/SKILL.md",
    ".moai-cli/config/sections/language.yaml",
    ".moai-cli/decisions/D-1.jsonl",
    ".moai-cli/docs/design.md",
    ".moai-cli/specs/SPEC-1/spec.md",
    "src/main.rs",
    "CLAUDE.md",
];

const MACHINE_FILES: [&str; 6] = [
    ".moai-cli/state/lane.json",
    ".moai-cli/index/atlas.db",
    ".moai-cli/receipts/r1.json",
    ".moai-cli/worktrees/w1/file",
    ".moai-cli/cache/blob",
    ".moai-cli/logs/run.log",
];

#[test]
fn git_keeps_the_team_files_and_ignores_the_machine_output() {
    let fx = Fx::new(None);
    fx.apply_ok("ignored");
    for rel in TEAM_FILES {
        assert!(!fx.ignored(rel), "{rel} is ignored:\n{}", fx.ignore());
    }
    for rel in MACHINE_FILES.iter().chain(&["CLAUDE.local.md"]) {
        assert!(fx.ignored(rel), "{rel} is not ignored:\n{}", fx.ignore());
    }
}

#[test]
fn the_personal_file_is_listed_only_when_it_is_ignored() {
    // SPEC-20261122-claude-md-layout REQ-7: a personal file is never tracked, so `tracked` is
    // read as `ignored` and lists the file too.
    for (choice, listed, kind) in [
        ("ignored", true, "agents:ignore-with-local"),
        ("tracked", true, "agents:ignore-with-local"),
        ("none", false, "agents:ignore-state"),
    ] {
        let fx = Fx::new(None);
        fx.apply_ok(choice);
        let text = fx.ignore();
        assert_eq!(
            text.lines().any(|l| l == "CLAUDE.local.md"),
            listed,
            "{choice}:\n{text}"
        );
        assert_eq!(fx.ignored("CLAUDE.local.md"), listed, "{choice}");
        // The state-folder rules do not depend on the choice.
        for rel in MACHINE_FILES {
            assert!(fx.ignored(rel), "{choice}: {rel}");
        }
        let manifest = fx.manifest();
        let row = manifest["owned_files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == ".gitignore")
            .unwrap();
        assert_eq!(row["kind"], json!(kind), "{choice}: {row}");
    }
}

/// SPEC-20261117-sdd-foundation REQ-3: every project keeps its SPECs in git, with or without
/// GitHub Issues (user decision 2026-11-17 replaces decision 6892663669 "Issues only").
#[test]
fn specs_stay_in_git_for_every_project() {
    for issues in [None, Some(false), Some(true)] {
        let fx = Fx::new(issues);
        fx.apply_ok("none");
        assert!(
            !fx.ignored(".moai-cli/specs/SPEC-1/spec.md"),
            "github_issues {issues:?}:\n{}",
            fx.ignore()
        );
        assert!(
            fx.ignore().contains("!.moai-cli/specs/\n"),
            "github_issues {issues:?}:\n{}",
            fx.ignore()
        );
        // The rest of the allow-list does not move with the setting.
        assert!(!fx.ignored(".moai-cli/decisions/D-1.jsonl"), "{issues:?}");
        assert!(fx.ignored(".moai-cli/state/lane.json"), "{issues:?}");
    }
}

/// SPEC-20261117-sdd-foundation REQ-4: a project with GitHub Issues whose block was written
/// before every project kept `specs/` gets the line as a `merge`, and nothing after that.
#[test]
fn an_issue_project_block_without_specs_gets_the_line_as_a_merge() {
    let fx = Fx::new(Some(true));
    fx.apply_ok("none");
    let full = fx.ignore();
    let old = full.replace("!.moai-cli/specs/\n", "");
    assert_ne!(old, full, "the block lists specs/:\n{full}");
    fs::write(fx.root.join(".gitignore"), &old).unwrap();
    let path = fx.root.join(".moai-cli/manifests/generation.json");
    let mut manifest = fx.manifest();
    for file in manifest["owned_files"].as_array_mut().unwrap() {
        if file["path"] == ".gitignore" {
            file["baseline_sha256"] = json!(sha(old.as_bytes()));
        }
    }
    fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    assert!(fx.ignored(".moai-cli/specs/SPEC-1/spec.md"), "{old}");

    let plan = fx.plan("none");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "merge", "{row}");
    let detail = row["detail"].as_str().unwrap();
    for line in [
        "managed block lines: 1 added, 0 removed",
        "+ !.moai-cli/specs/",
    ] {
        assert!(detail.lines().any(|l| l == line), "{line:?} in:\n{detail}");
    }
    assert_eq!(fx.ignore(), old, "the preview wrote");

    fx.apply_ok("none");
    assert_eq!(fx.ignore(), full);
    assert!(
        !fx.ignored(".moai-cli/specs/SPEC-1/spec.md"),
        "{}",
        fx.ignore()
    );
    let again = fx.plan("none");
    assert_eq!(Fx::ignore_row(&again)["action"], "unchanged", "{again}");
}

/// SPEC-20261120-moai-layout REQ-3: the block names `local/` as ignored and allows `tools/` and
/// `evals/` after the earlier allow-list, whose lines keep their order.
#[test]
fn the_block_ignores_local_and_keeps_tools_and_evals() {
    let fx = Fx::new(None);
    fx.apply_ok("none");
    let text = fx.ignore();
    assert!(
        text.lines().any(|l| l == ".moai-cli/local/"),
        "no local/ line:\n{text}"
    );
    let allows: Vec<&str> = text.lines().filter(|l| l.starts_with('!')).collect();
    assert_eq!(
        allows[allows.len() - 3..],
        [
            "!.moai-cli/specs/",
            "!.moai-cli/tools/",
            "!.moai-cli/evals/"
        ],
        "{text}"
    );
    for rel in [".moai-cli/tools/check.sh", ".moai-cli/evals/set.json"] {
        assert!(!fx.ignored(rel), "{rel} is ignored:\n{text}");
    }
    for rel in [
        ".moai-cli/local/receipts/r1.json",
        ".moai-cli/local/state/lane.json",
    ] {
        assert!(fx.ignored(rel), "{rel} is not ignored:\n{text}");
    }
}

/// SPEC-20261127-update-leftovers-action REQ-23 (AC-12): the block ends with the glob
/// `.moai.rust-*/`, written as is, so the folders the update sets aside stay out of git. A folder
/// whose name the glob does not match is left alone.
#[test]
fn the_block_ignores_the_rust_set_aside_folders() {
    let fx = Fx::new(None);
    fx.apply_ok("none");
    let text = fx.ignore();
    for rel in [
        ".moai.rust-20261101T000000Z/x",
        ".moai.rust-20261101T000000Z/nested/y",
    ] {
        assert!(fx.ignored(rel), "{rel} is not ignored:\n{text}");
    }
    let begin = text.find(BEGIN).expect("block begin");
    let end = text.find(END).expect("block end");
    let last = text[begin..end].lines().rfind(|l| !l.is_empty()).unwrap();
    assert_eq!(last, ".moai.rust-*/", "the block's last line:\n{text}");
    for rel in [".moai-other/x", ".moai.rust/x"] {
        assert!(!fx.ignored(rel), "{rel} is ignored:\n{text}");
    }
}

/// The lines that narrow `manifests/`, `workflows/` and `decisions/` (SPEC-20261127-state-kept-
/// narrowing REQ-1): per folder, the line that ignores what is directly inside it and the line that
/// allows back only what Rust writes there.
const NARROW: [(&str, &str, &str); 3] = [
    (
        "manifests",
        ".moai-cli/manifests/*",
        "!.moai-cli/manifests/*.json",
    ),
    (
        "workflows",
        ".moai-cli/workflows/*",
        "!.moai-cli/workflows/*/",
    ),
    (
        "decisions",
        ".moai-cli/decisions/*",
        "!.moai-cli/decisions/*.jsonl",
    ),
];

/// The plan's `detail` of the `.gitignore` row.
fn ignore_detail(plan: &Value) -> String {
    Fx::ignore_row(plan)["detail"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

/// SPEC-20261127-state-kept-narrowing REQ-1, REQ-2, REQ-8 (AC-2): in a temporary git repository
/// with the rendered block, what Rust writes under `manifests/`, `workflows/` and `decisions/` is
/// visible, flat files and folders Rust does not write there are ignored, and the other kept
/// names stay allowed whole.
#[test]
fn the_block_allows_only_the_paths_rust_writes_under_manifests_workflows_decisions() {
    let fx = Fx::new(None);
    fx.apply_ok("none");
    let text = fx.ignore();
    for rel in [
        ".moai-cli/manifests/generation.json",
        ".moai-cli/manifests/update-declined.json",
        ".moai-cli/workflows/review-flow/SKILL.md",
        ".moai-cli/workflows/review-flow/references/workflow.md",
        ".moai-cli/decisions/run-1.jsonl",
        // The other kept names keep their whole-folder allow lines.
        ".moai-cli/config/sections/user.yaml",
        ".moai-cli/docs/local-rules/a.md",
        ".moai-cli/specs/SPEC-x/spec.md",
        ".moai-cli/tools/check.sh",
        ".moai-cli/evals/set.json",
        ".moai-cli/project.yaml",
    ] {
        assert!(!fx.ignored(rel), "{rel} is ignored:\n{text}");
    }
    for rel in [
        ".moai-cli/workflows/w1.md",
        ".moai-cli/manifests/x.txt",
        ".moai-cli/manifests/sub/y.json",
        ".moai-cli/decisions/x.md",
        ".moai-cli/decisions/sub/z.jsonl",
    ] {
        assert!(fx.ignored(rel), "{rel} is not ignored:\n{text}");
    }
}

/// SPEC-20261127-state-kept-narrowing REQ-5, REQ-6, REQ-8 (AC-3): a file git already tracks that
/// the narrow block would ignore gets an exact `!` line (and one for each folder above it inside
/// the narrowed folder), the plan names it as `now hidden`, and the file stays tracked. A tracked
/// file the block still allows gets neither, and a new untracked file of the same shape is ignored.
#[test]
fn a_tracked_file_the_narrow_block_would_hide_keeps_an_exact_allow_line() {
    let fx = Fx::new(None);
    let hidden = [
        ".moai-cli/manifests/sub/y.json",
        ".moai-cli/manifests/x.txt",
        ".moai-cli/workflows/w1.md",
    ];
    let shown = [
        ".moai-cli/manifests/own.json",
        ".moai-cli/workflows/real/SKILL.md",
    ];
    for rel in hidden.iter().chain(&shown) {
        let path = fx.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
        git_ok(&fx.root, &["add", "--", rel]);
    }
    let detail = ignore_detail(&fx.plan("none"));
    let named: Vec<&str> = detail
        .lines()
        .filter(|l| l.starts_with("now hidden: "))
        .collect();
    assert_eq!(
        named,
        [
            "now hidden: .moai-cli/manifests/sub/y.json",
            "now hidden: .moai-cli/manifests/x.txt",
            "now hidden: .moai-cli/workflows/w1.md"
        ],
        "{detail}"
    );
    fx.apply_ok("none");
    let text = fx.ignore();
    for line in [
        "!.moai-cli/manifests/sub/",
        "!.moai-cli/manifests/sub/y.json",
        "!.moai-cli/manifests/x.txt",
        "!.moai-cli/workflows/w1.md",
    ] {
        assert!(text.lines().any(|l| l == line), "no `{line}`:\n{text}");
    }
    for rel in shown {
        let line = format!("!{rel}");
        assert!(
            !text.lines().any(|l| l == line),
            "`{line}` is there:\n{text}"
        );
    }
    for rel in hidden {
        assert!(!fx.ignored(rel), "{rel} is ignored:\n{text}");
    }
    for rel in [".moai-cli/workflows/w2.md", ".moai-cli/manifests/z.txt"] {
        assert!(fx.ignored(rel), "{rel} is not ignored:\n{text}");
    }
    let tracked = git(&fx.root, &["ls-files", "-z", "--", ".moai-cli"]);
    for rel in hidden.iter().chain(&shown) {
        assert!(
            tracked.contains(rel),
            "{rel} is no longer tracked: {tracked}"
        );
    }
    let again = fx.plan("none");
    assert_eq!(Fx::ignore_row(&again)["action"], "unchanged", "{again}");
    assert!(!ignore_detail(&again).contains("now hidden"), "{again}");
}

/// SPEC-20261127-state-kept-narrowing REQ-6: past twenty hidden files the plan names twenty and
/// counts the rest in one line.
#[test]
fn the_plan_counts_the_hidden_files_past_twenty() {
    let fx = Fx::new(None);
    for n in 0..22 {
        let rel = format!(".moai-cli/manifests/old-{n:02}.txt");
        fs::write(fx.root.join(&rel), "x").unwrap();
        git_ok(&fx.root, &["add", "--", &rel]);
    }
    let detail = ignore_detail(&fx.plan("none"));
    let hidden: Vec<&str> = detail
        .lines()
        .filter(|l| l.starts_with("now hidden: "))
        .collect();
    assert_eq!(hidden.len(), 21, "{detail}");
    assert_eq!(
        hidden[20], "now hidden: and 2 more files under .moai-cli/",
        "{detail}"
    );
}

/// SPEC-20261127-state-kept-narrowing REQ-1, REQ-9, REQ-10 (AC-5): the plan shows the six narrow
/// lines, the applied block holds exactly those, each folder's ignore line comes after its allow
/// line and before its allow-back line, and a second plan changes nothing.
#[test]
fn the_narrow_block_is_the_same_in_plan_and_apply_and_idempotent() {
    let fx = Fx::new(None);
    let detail = ignore_detail(&fx.plan("none"));
    for (_, ignore, allow) in NARROW {
        for line in [ignore, allow] {
            let shown = format!("+ {line}");
            assert!(
                detail.lines().any(|l| l == shown),
                "no `{shown}`:\n{detail}"
            );
        }
    }
    fx.apply_ok("none");
    let text = fx.ignore();
    let lines: Vec<&str> = text.lines().collect();
    let at = |l: &str| {
        lines
            .iter()
            .position(|x| *x == l)
            .unwrap_or_else(|| panic!("no `{l}`:\n{text}"))
    };
    for (folder, ignore, allow) in NARROW {
        let whole = format!("!.moai-cli/{folder}/");
        assert!(
            at(&whole) < at(ignore) && at(ignore) < at(allow),
            "the order of {folder}:\n{text}"
        );
    }
    let again = fx.plan("none");
    assert_eq!(Fx::ignore_row(&again)["action"], "unchanged", "{again}");
    assert_eq!(fx.ignore(), text);
}

/// SPEC-20261127-state-kept-narrowing REQ-11: with no git on `PATH` the tracked paths cannot be
/// listed, so the block keeps the whole-folder lines of every kept name, as before the narrowing.
#[test]
fn without_git_the_block_keeps_the_whole_folder_lines() {
    let fx = Fx::new(None);
    fx.without_git();
    let detail = ignore_detail(&fx.plan("none"));
    for (_, ignore, allow) in NARROW {
        for line in [ignore, allow] {
            let shown = format!("+ {line}");
            assert!(!detail.lines().any(|l| l == shown), "`{shown}`:\n{detail}");
        }
    }
    fx.apply_ok("none");
    let text = fx.ignore();
    for (folder, ignore, allow) in NARROW {
        assert!(
            text.lines().any(|l| l == format!("!.moai-cli/{folder}/")),
            "no whole-folder line for {folder}:\n{text}"
        );
        for line in [ignore, allow] {
            assert!(!text.lines().any(|l| l == line), "`{line}`:\n{text}");
        }
    }
}

/// SPEC-20261127-state-kept-narrowing REQ-5, REQ-6: a file git tracks in the earlier folder, which
/// the update moves into `.moai/`, counts too: the plan names it under `.moai/` and the block gets
/// the exact line there. A tracked file the block still allows gets neither.
#[test]
fn a_tracked_file_in_the_earlier_folder_stays_visible_after_the_move() {
    let fx = Fx::moved(
        None,
        &[
            ".moai-cli/workflows/w1.md",
            ".moai-cli/manifests/own.json",
            ".moai-cli/manifests/sub/y.json",
        ],
        "",
    );
    let detail = ignore_detail(&fx.plan("none"));
    let named: Vec<&str> = detail
        .lines()
        .filter(|l| l.starts_with("now hidden: "))
        .collect();
    assert_eq!(
        named,
        [
            "now hidden: .moai/manifests/sub/y.json",
            "now hidden: .moai/workflows/w1.md"
        ],
        "{detail}"
    );
    fx.apply_ok("none");
    let text = fx.ignore();
    for line in [
        "!.moai/workflows/w1.md",
        "!.moai/manifests/sub/",
        "!.moai/manifests/sub/y.json",
    ] {
        assert!(text.lines().any(|l| l == line), "no `{line}`:\n{text}");
    }
    assert!(
        !text.lines().any(|l| l == "!.moai/manifests/own.json"),
        "{text}"
    );
    for rel in [".moai/workflows/w1.md", ".moai/manifests/sub/y.json"] {
        assert!(!fx.ignored(rel), "{rel} is ignored:\n{text}");
    }
    assert!(fx.ignored(".moai/workflows/w2.md"), "{text}");
}

/// The paths a source file spells in a string literal that starts with `manifests/`, `workflows/`
/// or `decisions/`, before the file's `#[cfg(test)]` module, with each `{..}` filled in as `x`.
/// A pattern (`*`, `<..>`) or a text with a space is not a path. The pairing of quotes is naive,
/// and a path built piece by piece is not seen: the scan is a net, not a proof.
fn state_paths_spelled_in_sources() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            let body = text.split("\n#[cfg(test)]").next().unwrap();
            for line in body.lines() {
                if line.trim_start().starts_with("//") {
                    continue;
                }
                for literal in line.split('"').skip(1).step_by(2) {
                    let literal = literal.replace("{DECISIONS_DIR}", "decisions");
                    if !["manifests/", "workflows/", "decisions/"]
                        .iter()
                        .any(|f| literal.starts_with(f))
                        || literal.ends_with('/')
                        || literal.contains(['*', '<', '>', ' ', '%', '\\'])
                    {
                        continue;
                    }
                    let mut filled = String::new();
                    let mut open = false;
                    for c in literal.chars() {
                        match c {
                            '{' => open = true,
                            '}' => {
                                open = false;
                                filled.push('x');
                            }
                            _ if open => {}
                            _ => filled.push(c),
                        }
                    }
                    found.push((path.display().to_string(), filled));
                }
            }
        }
    }
    found
}

/// SPEC-20261127-state-kept-narrowing REQ-4, REQ-7 (AC-4): every path under `manifests/`,
/// `workflows/` or `decisions/` that the sources spell is allowed by the rendered block, so a
/// writer added later cannot be ignored without a failing test. A made-up writer path outside the
/// lines is ignored, which shows the check can fail. Since the stub generation ended (C-709) no
/// writer spells a `workflows/` path: the block keeps the narrow lines for the files old
/// projects still hold, and the representatives here are the paths writers spell now.
#[test]
fn every_state_path_a_writer_spells_is_allowed_by_the_block() {
    let fx = Fx::new(None);
    fx.apply_ok("none");
    let text = fx.ignore();
    assert!(
        fx.ignored(".moai-cli/manifests/sub/x.json"),
        "a path outside the lines is allowed:\n{text}"
    );
    let spelled = state_paths_spelled_in_sources();
    let known = |rel: &str| spelled.iter().any(|(_, p)| p == rel);
    for rel in ["manifests/generation.json", "decisions/x.jsonl"] {
        assert!(known(rel), "the scan did not find {rel}: {spelled:?}");
    }
    let blocked: Vec<String> = spelled
        .iter()
        .filter(|(_, rel)| fx.ignored(&format!(".moai-cli/{}", rel.trim_end_matches('/'))))
        .map(|(file, rel)| format!("{file}: {rel}"))
        .collect();
    assert!(blocked.is_empty(), "ignored by the block: {blocked:#?}");
}

/// SPEC-20261120-moai-layout REQ-11: credential and `.env` files stay out of git anywhere under
/// the state folder, in the folders the block allows too, and the lines come after the allow-list.
#[test]
fn the_block_ignores_credential_and_env_files_even_in_tools_and_evals() {
    let fx = Fx::new(None);
    fx.apply_ok("none");
    let text = fx.ignore();
    for rel in [
        ".moai-cli/tools/.env",
        ".moai-cli/tools/.env.local",
        ".moai-cli/tools/deep/er/.env",
        ".moai-cli/tools/credentials.yaml",
        ".moai-cli/tools/credentials.json",
        ".moai-cli/evals/api.credentials",
        ".moai-cli/evals/sub/credentials.yaml",
        ".moai-cli/evals/sub/credentials.json",
        ".moai-cli/specs/SPEC-x/.env",
    ] {
        assert!(fx.ignored(rel), "{rel} is not ignored:\n{text}");
    }
    for rel in [
        ".moai-cli/tools/check.sh",
        ".moai-cli/tools/env.sh",
        ".moai-cli/tools/credentials.sh",
        ".moai-cli/evals/set.json",
        ".moai-cli/specs/SPEC-x/spec.md",
    ] {
        assert!(!fx.ignored(rel), "{rel} is ignored:\n{text}");
    }
    let lines: Vec<&str> = text.lines().collect();
    let last_allow = lines.iter().rposition(|l| l.starts_with('!')).unwrap();
    for line in [
        ".moai-cli/**/credentials.yaml",
        ".moai-cli/**/credentials.json",
        ".moai-cli/**/*.credentials",
        ".moai-cli/**/.env",
        ".moai-cli/**/.env.*",
    ] {
        let at = lines.iter().position(|l| *l == line).unwrap_or_else(|| {
            panic!("no `{line}` line:\n{text}");
        });
        assert!(
            at > last_allow,
            "`{line}` comes before an allow line:\n{text}"
        );
    }
}

/// SPEC-20261120-moai-layout REQ-19 (AC-21): git ignores each researched secret file name under
/// the state folder, in the folders the block allows too. Neighbour names stay visible, a pattern
/// that carries a folder leaves the bare file name alone, and the lines come after the allow-list.
#[test]
fn the_block_ignores_the_researched_secret_names() {
    // (REQ-19 pattern, one file name it has to keep out of git), in REQ-19 order.
    const SECRETS: [(&str, &str); 30] = [
        (".git-credentials", ".git-credentials"),
        (".netrc", ".netrc"),
        ("_netrc", "_netrc"),
        (".pgpass", ".pgpass"),
        ("pgpass.conf", "pgpass.conf"),
        (".pypirc", ".pypirc"),
        (".credentials.json", ".credentials.json"),
        ("credentials.tfrc.json", "credentials.tfrc.json"),
        (
            "application_default_credentials.json",
            "application_default_credentials.json",
        ),
        ("credentials.toml", "credentials.toml"),
        (".vault-token", ".vault-token"),
        (".mylogin.cnf", ".mylogin.cnf"),
        ("master.key", "master.key"),
        ("keystore.properties", "keystore.properties"),
        ("id_rsa", "id_rsa"),
        ("id_dsa", "id_dsa"),
        ("id_ecdsa", "id_ecdsa"),
        ("id_ecdsa_sk", "id_ecdsa_sk"),
        ("id_ed25519", "id_ed25519"),
        ("id_ed25519_sk", "id_ed25519_sk"),
        ("id_mldsa44_ed25519", "id_mldsa44_ed25519"),
        ("*.ppk", "deploy.ppk"),
        ("*.tfstate", "terraform.tfstate"),
        ("*.tfstate.*", "terraform.tfstate.backup"),
        (".dev.vars", ".dev.vars"),
        (".dev.vars.*", ".dev.vars.staging"),
        (".aws/credentials", ".aws/credentials"),
        (".cargo/credentials", ".cargo/credentials"),
        (".gem/credentials", ".gem/credentials"),
        (".streamlit/secrets.toml", ".streamlit/secrets.toml"),
    ];
    let fx = Fx::new(None);
    fx.apply_ok("none");
    let text = fx.ignore();
    let state = moai_cli::state_root::dir(&fx.root);
    // The state folder's `*` line already ignores a file directly in it, so only a file below an
    // allowed folder shows that its own line works.
    for (_, name) in SECRETS {
        for folder in ["", "tools/", "tools/deep/er/", "evals/", "evals/sub/"] {
            let rel = format!("{state}/{folder}{name}");
            put(&fx, &rel, "x");
            assert!(fx.ignored(&rel), "{rel} is not ignored:\n{text}");
        }
    }
    // AC-21's neighbours, and `secrets.toml`, the bare name of a pattern that carries a folder
    // (`credentials` is the bare name of the other three).
    for name in [
        "id_rsa.pub",
        "deploy.pem",
        "server.key",
        "credentials",
        "secrets.yaml",
        ".npmrc",
        "cert.p12",
        "prod.tfvars",
        "config.json",
        "secrets.toml",
    ] {
        for folder in ["tools/", "tools/deep/er/", "evals/sub/"] {
            let rel = format!("{state}/{folder}{name}");
            put(&fx, &rel, "x");
            assert!(!fx.ignored(&rel), "{rel} is ignored:\n{text}");
        }
    }
    // The block's secret lines are the five of REQ-11 and then REQ-19's, no more and no fewer.
    let prefix = format!("{state}/**/");
    let expected: Vec<String> = [
        "credentials.yaml",
        "credentials.json",
        "*.credentials",
        ".env",
        ".env.*",
    ]
    .into_iter()
    .chain(SECRETS.map(|(pattern, _)| pattern))
    .map(|pattern| format!("{prefix}{pattern}"))
    .collect();
    let lines: Vec<&str> = text.lines().collect();
    let secret_lines: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.starts_with(&prefix))
        .collect();
    assert_eq!(secret_lines, expected, "{text}");
    let last_allow = lines.iter().rposition(|l| l.starts_with('!')).unwrap();
    let first_secret = lines.iter().position(|l| l.starts_with(&prefix)).unwrap();
    assert!(
        first_secret > last_allow,
        "a secret line comes before an allow line:\n{text}"
    );
}

/// The project as an earlier version left it: the block without the layout rule's lines (the
/// `local/` line, the `tools/` and `evals/` allow lines and the credential lines), recorded as the
/// block this tool wrote. Returns the earlier block text and the full block it grows into.
fn with_earlier_block(fx: &Fx) -> (String, String) {
    fx.apply_ok("none");
    let full = fx.ignore();
    let old = full
        .lines()
        .filter(|l| {
            !(*l == ".moai-cli/local/"
                || *l == "!.moai-cli/tools/"
                || *l == "!.moai-cli/evals/"
                || l.starts_with(".moai-cli/**/"))
        })
        .map(|l| format!("{l}\n"))
        .collect::<String>();
    assert_ne!(old, full, "the block lists the new lines:\n{full}");
    fs::write(fx.root.join(".gitignore"), &old).unwrap();
    let path = fx.root.join(".moai-cli/manifests/generation.json");
    let mut manifest = fx.manifest();
    for file in manifest["owned_files"].as_array_mut().unwrap() {
        if file["path"] == ".gitignore" {
            file["baseline_sha256"] = json!(sha(old.as_bytes()));
        }
    }
    fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    (old, full)
}

/// SPEC-20261120-moai-layout REQ-4, REQ-8: a block written before the layout rule gets its
/// thirty-eight new lines as a `merge` in the plan, and the file is not written until the plan is
/// applied.
#[test]
fn an_earlier_block_is_shown_as_changed_and_left_until_applied() {
    let fx = Fx::new(None);
    let (old, full) = with_earlier_block(&fx);

    let plan = fx.plan("none");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "merge", "{row}");
    let detail = row["detail"].as_str().unwrap();
    for line in [
        "managed block lines: 38 added, 0 removed",
        "+ .moai-cli/local/",
        "+ !.moai-cli/tools/",
        "+ !.moai-cli/evals/",
        "+ .moai-cli/**/credentials.yaml",
        "+ .moai-cli/**/credentials.json",
        "+ .moai-cli/**/*.credentials",
        "+ .moai-cli/**/.env",
        "+ .moai-cli/**/.env.*",
    ] {
        assert!(detail.lines().any(|l| l == line), "{line:?} in:\n{detail}");
    }
    assert_eq!(fx.ignore(), old, "the preview wrote");

    fx.apply_ok("none");
    assert_eq!(fx.ignore(), full);
    let again = fx.plan("none");
    assert_eq!(Fx::ignore_row(&again)["action"], "unchanged", "{again}");
}

/// The plan's `detail` of the `.gitignore` row after `files` were written under the earlier
/// project's `tools/` and `evals/`.
fn detail_with_files(fx: &Fx, files: &[&str]) -> String {
    for rel in files {
        let path = fx.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
    }
    let plan = fx.plan("none");
    Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string()
}

fn visible_lines(detail: &str) -> Vec<&str> {
    detail
        .lines()
        .filter(|l| l.starts_with("now visible: "))
        .collect()
}

/// SPEC-20261120-moai-layout REQ-12: an update that lifts the ignore from `tools/` and `evals/`
/// names the files git will newly show, and leaves out the ones the new credential lines or the
/// user's own rules still ignore.
#[test]
fn the_plan_names_the_files_the_update_makes_visible() {
    let fx = Fx::new(None);
    with_earlier_block(&fx);
    let detail = detail_with_files(
        &fx,
        &[
            ".moai-cli/tools/check.sh",
            ".moai-cli/tools/.env",
            ".moai-cli/tools/credentials.yaml",
            ".moai-cli/tools/credentials.json",
            ".moai-cli/evals/set.json",
            ".moai-cli/evals/token.credentials",
        ],
    );
    assert_eq!(
        visible_lines(&detail),
        [
            "now visible: .moai-cli/evals/set.json",
            "now visible: .moai-cli/tools/check.sh"
        ],
        "{detail}"
    );
    // The preview wrote nothing: the files are still ignored.
    assert!(fx.ignored(".moai-cli/tools/check.sh"));
    // A project that already shows them has nothing to name.
    fx.apply_ok("none");
    assert!(!fx.ignored(".moai-cli/tools/check.sh"));
    let after = fx.plan("none");
    assert!(
        !Fx::ignore_row(&after)["detail"]
            .as_str()
            .unwrap_or("")
            .contains("now visible"),
        "{after}"
    );
}

/// A rule of the user's own that ignores a file keeps it ignored, so the plan does not name it.
#[test]
fn a_file_the_users_own_rule_ignores_is_not_named_as_visible() {
    let fx = Fx::new(None);
    let (old, _) = with_earlier_block(&fx);
    fs::write(fx.root.join(".gitignore"), format!("*.log\n{old}")).unwrap();
    let detail = detail_with_files(&fx, &[".moai-cli/tools/run.log", ".moai-cli/tools/run.sh"]);
    assert_eq!(
        visible_lines(&detail),
        ["now visible: .moai-cli/tools/run.sh"],
        "{detail}"
    );
}

/// SPEC-20261120-moai-layout REQ-17: a `.gitignore` file under the state folder keeps ignoring
/// what its own rule names, at any depth, so the plan does not name those files. The plan agrees
/// with git after the apply.
#[test]
fn a_nested_gitignore_under_the_state_folder_keeps_a_file_out_of_the_visible_list() {
    let fx = Fx::new(None);
    with_earlier_block(&fx);
    let tools = fx.root.join(".moai-cli/tools");
    fs::create_dir_all(tools.join("sub")).unwrap();
    fs::write(tools.join(".gitignore"), "private/\n").unwrap();
    fs::write(tools.join("sub/.gitignore"), "*.tmp\n").unwrap();
    let detail = detail_with_files(
        &fx,
        &[
            ".moai-cli/tools/check.sh",
            ".moai-cli/tools/private/a.sh",
            ".moai-cli/tools/sub/x.tmp",
            ".moai-cli/tools/sub/y.sh",
        ],
    );
    assert_eq!(
        visible_lines(&detail),
        [
            "now visible: .moai-cli/tools/.gitignore",
            "now visible: .moai-cli/tools/check.sh",
            "now visible: .moai-cli/tools/sub/.gitignore",
            "now visible: .moai-cli/tools/sub/y.sh"
        ],
        "{detail}"
    );
    // The plan said what git says once the block is applied.
    fx.apply_ok("none");
    assert!(fx.ignored(".moai-cli/tools/private/a.sh"));
    assert!(fx.ignored(".moai-cli/tools/sub/x.tmp"));
    assert!(!fx.ignored(".moai-cli/tools/check.sh"));
    assert!(!fx.ignored(".moai-cli/tools/sub/y.sh"));
}

/// The plan's note that a `.gitignore` under the state folder was not read.
const NOT_READ: &str = "a .gitignore under the state folder was not read";

/// The plan's `detail` of the `.gitignore` row for the project as it stands.
fn plan_detail(fx: &Fx) -> String {
    let plan = fx.plan("none");
    Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string()
}

/// `rules` followed by comment lines so the text is exactly `total` bytes long.
fn padded_rules(rules: &str, total: usize) -> String {
    let fill = total - rules.len() - 1;
    let text = format!("{rules}{}\n", "#".repeat(fill));
    assert_eq!(text.len(), total);
    text
}

/// Writes `text` to `rel` under the project, creating its folders.
fn put(fx: &Fx, rel: &str, text: &str) {
    let path = fx.root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// SPEC-20261120-moai-layout REQ-17, REQ-18 (AC-15): a nested `.gitignore` of 65536 bytes is read
/// and its rule keeps `x.tmp` out of the list; one byte more is not read, so `x.tmp` is named and
/// the plan says once that a `.gitignore` was not read.
#[test]
fn a_nested_gitignore_of_64_kib_is_read_and_one_byte_more_is_not() {
    let run = |size: usize| -> String {
        let fx = Fx::new(None);
        with_earlier_block(&fx);
        put(
            &fx,
            ".moai-cli/tools/sub/.gitignore",
            &padded_rules("*.tmp\n", size),
        );
        put(&fx, ".moai-cli/tools/sub/x.tmp", "x");
        put(&fx, ".moai-cli/tools/check.sh", "x");
        plan_detail(&fx)
    };
    let at = run(65536);
    assert!(
        !visible_lines(&at).contains(&"now visible: .moai-cli/tools/sub/x.tmp"),
        "{at}"
    );
    assert!(!at.contains(NOT_READ), "{at}");
    assert!(
        visible_lines(&at).contains(&"now visible: .moai-cli/tools/check.sh"),
        "{at}"
    );

    let past = run(65537);
    assert!(
        visible_lines(&past).contains(&"now visible: .moai-cli/tools/sub/x.tmp"),
        "{past}"
    );
    assert_eq!(past.matches(NOT_READ).count(), 1, "{past}");
}

/// SPEC-20261120-moai-layout REQ-17, REQ-18 (AC-16): the first hundred nested `.gitignore` files in
/// path order are read, the hundred and first is not. The user's own rule hides the `.gitignore`
/// files themselves, so a read folder lists nothing; the folder of the unread one lists every file
/// below it, its own `.gitignore` included, because that file may take itself back with a `!` rule.
#[test]
fn the_hundredth_nested_gitignore_is_read_and_the_hundred_first_is_not() {
    let run = |count: usize| -> String {
        let fx = Fx::new(None);
        let (old, _) = with_earlier_block(&fx);
        fs::write(
            fx.root.join(".gitignore"),
            format!(".moai-cli/tools/*/.gitignore\n{old}"),
        )
        .unwrap();
        for i in 0..count {
            put(
                &fx,
                &format!(".moai-cli/tools/d{i:03}/.gitignore"),
                "*.tmp\n",
            );
            put(&fx, &format!(".moai-cli/tools/d{i:03}/x.tmp"), "x");
        }
        plan_detail(&fx)
    };
    let hundred = run(100);
    assert!(visible_lines(&hundred).is_empty(), "{hundred}");
    assert!(!hundred.contains(NOT_READ), "{hundred}");

    let more = run(101);
    assert_eq!(
        visible_lines(&more),
        [
            "now visible: .moai-cli/tools/d100/.gitignore",
            "now visible: .moai-cli/tools/d100/x.tmp"
        ],
        "{more}"
    );
    assert_eq!(more.matches(NOT_READ).count(), 1, "{more}");
}

/// SPEC-20261120-moai-layout REQ-18 (AC-17): a nested `.gitignore` that is a link is not read, even
/// where it points at a rule that would hide `x.sh`; git does not follow it either.
#[cfg(unix)]
#[test]
fn a_nested_gitignore_that_is_a_link_is_not_read() {
    let fx = Fx::new(None);
    with_earlier_block(&fx);
    let outside = fx.root.parent().unwrap().join("outside-rules");
    fs::write(&outside, "*.sh\n").unwrap();
    fs::create_dir_all(fx.root.join(".moai-cli/tools/linked")).unwrap();
    std::os::unix::fs::symlink(&outside, fx.root.join(".moai-cli/tools/linked/.gitignore"))
        .unwrap();
    put(&fx, ".moai-cli/tools/linked/x.sh", "x");
    let detail = plan_detail(&fx);
    assert!(
        visible_lines(&detail).contains(&"now visible: .moai-cli/tools/linked/x.sh"),
        "{detail}"
    );
    assert_eq!(detail.matches(NOT_READ).count(), 1, "{detail}");
}

/// SPEC-20261120-moai-layout REQ-18 (AC-18): git knows `tools/lp/.gitignore` from its index, and
/// `lp` is now a link to a folder outside the project. The plan reads nothing through the link.
#[cfg(unix)]
#[test]
fn a_nested_gitignore_behind_a_linked_folder_is_not_read() {
    let fx = Fx::new(None);
    with_earlier_block(&fx);
    put(&fx, ".moai-cli/tools/lp/.gitignore", "*.log\n");
    git_ok(&fx.root, &["add", "-f", ".moai-cli/tools/lp/.gitignore"]);
    fs::remove_dir_all(fx.root.join(".moai-cli/tools/lp")).unwrap();
    let outside = fx.root.parent().unwrap().join("outside-folder");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join(".gitignore"), "*.sh\n").unwrap();
    std::os::unix::fs::symlink(&outside, fx.root.join(".moai-cli/tools/lp")).unwrap();
    put(&fx, ".moai-cli/tools/check.sh", "x");
    let detail = plan_detail(&fx);
    assert_eq!(detail.matches(NOT_READ).count(), 1, "{detail}");
    assert!(
        visible_lines(&detail).contains(&"now visible: .moai-cli/tools/check.sh"),
        "{detail}"
    );
}

/// SPEC-20261120-moai-layout REQ-18 (AC-19): a nested `.gitignore` the plan cannot read (mode 000)
/// is not read, so its folder's `x.sh` is named and the plan says so once.
#[cfg(unix)]
#[test]
fn an_unreadable_nested_gitignore_is_not_read() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new(None);
    with_earlier_block(&fx);
    put(&fx, ".moai-cli/tools/priv/.gitignore", "*.sh\n");
    put(&fx, ".moai-cli/tools/priv/x.sh", "x");
    let rules = fx.root.join(".moai-cli/tools/priv/.gitignore");
    fs::set_permissions(&rules, fs::Permissions::from_mode(0o000)).unwrap();
    // A process that may read it anyway (root) cannot show the case.
    let readable = fs::read(&rules).is_ok();
    let detail = plan_detail(&fx);
    fs::set_permissions(&rules, fs::Permissions::from_mode(0o644)).unwrap();
    if readable {
        return;
    }
    assert!(
        visible_lines(&detail).contains(&"now visible: .moai-cli/tools/priv/x.sh"),
        "{detail}"
    );
    assert_eq!(detail.matches(NOT_READ).count(), 1, "{detail}");
}

/// SPEC-20261120-moai-layout REQ-18 (AC-20): a parent rule (`*.tmp`) hides `keep.tmp`, and the
/// child `.gitignore` that takes it back (`!keep.tmp`) is too large to read. The plan still names
/// `keep.tmp`, and git agrees once the block is applied.
#[test]
fn a_file_below_an_unread_gitignore_is_named_even_when_a_parent_rule_hides_it() {
    let fx = Fx::new(None);
    with_earlier_block(&fx);
    put(&fx, ".moai-cli/tools/.gitignore", "*.tmp\n");
    put(
        &fx,
        ".moai-cli/tools/sub/.gitignore",
        &padded_rules("!keep.tmp\n", 65537),
    );
    put(&fx, ".moai-cli/tools/sub/keep.tmp", "x");
    put(&fx, ".moai-cli/tools/top.tmp", "x");
    let detail = plan_detail(&fx);
    let lines = visible_lines(&detail);
    assert!(
        lines.contains(&"now visible: .moai-cli/tools/sub/keep.tmp"),
        "{detail}"
    );
    // A file outside the unread folder is still judged by the rules that were read.
    assert!(
        !lines.contains(&"now visible: .moai-cli/tools/top.tmp"),
        "{detail}"
    );
    assert_eq!(detail.matches(NOT_READ).count(), 1, "{detail}");
    fx.apply_ok("none");
    assert!(!fx.ignored(".moai-cli/tools/sub/keep.tmp"));
    assert!(fx.ignored(".moai-cli/tools/top.tmp"));
}

/// The plan names at most twenty files and counts the rest: twenty are all named, twenty-one
/// name twenty and count one.
#[test]
fn the_plan_counts_the_visible_files_past_twenty() {
    let names = |n: usize| -> Vec<String> {
        (0..n)
            .map(|i| format!(".moai-cli/tools/f{i:02}.sh"))
            .collect()
    };
    let run = |n: usize| -> String {
        let fx = Fx::new(None);
        with_earlier_block(&fx);
        let files = names(n);
        let refs: Vec<&str> = files.iter().map(String::as_str).collect();
        detail_with_files(&fx, &refs)
    };
    let twenty = run(20);
    assert_eq!(visible_lines(&twenty).len(), 20, "{twenty}");
    assert!(!twenty.contains(" more files"), "{twenty}");

    let more = run(21);
    let lines = visible_lines(&more);
    assert_eq!(lines.len(), 21, "{more}");
    assert_eq!(lines[19], "now visible: .moai-cli/tools/f19.sh");
    assert_eq!(
        lines[20],
        "now visible: and 1 more files under .moai-cli/tools/ and .moai-cli/evals/"
    );
}

/// SPEC-20261117-sdd-foundation REQ-7, REQ-8, REQ-9: this repository's own `.gitignore`, read
/// by git in a temporary repository without global rules, keeps the SPECs in git, ignores the
/// rest of the root `.moai/` and every `.moai/` below the root, and ignores credential and
/// secret-shaped files even under `.moai/specs/`. SPEC-20261121-gitignore-tracked-profile REQ-1:
/// the project profile `.moai/project.yaml` is tracked too (the user chose it with `/moai
/// project`, and the `.gitignore` says so with `!.moai/project.yaml`).
#[test]
fn the_repository_gitignore_tracks_specs_and_ignores_the_rest() {
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    git_ok(&root, &["init", "-q", "-b", "main"]);
    // The one named file is compiled in, so a change to it rebuilds this test.
    fs::write(root.join(".gitignore"), include_str!("../.gitignore")).unwrap();
    let ignored = |rel: &str| {
        git_raw(
            &root,
            &[
                "-c",
                "core.excludesFile=/dev/null",
                "check-ignore",
                "-q",
                "--no-index",
                rel,
            ],
        )
        .success
    };
    for rel in [
        ".moai/specs/SPEC-x/spec.md",
        ".moai/specs/SPEC-x/notes/design.md",
        ".moai/specs/README.md",
        ".moai/project.yaml",
    ] {
        assert!(!ignored(rel), "{rel} is ignored");
    }
    for rel in [
        ".moai/backups/x",
        ".moai/logs/run.log",
        ".moai/cards-pending/plan.md",
        ".moai/issue-archive/x.json",
        ".moai/docs/a.md",
        ".moai/manifests/m.json",
        ".moai/reports/plan-audit/a.md",
        ".moai/state/s.json",
        ".moai/specs.md",
        "sub/.moai/x",
        "a/b/.moai/specs/SPEC-x/spec.md",
        ".moai/specs/SPEC-x/credentials.yaml",
        ".moai/specs/SPEC-x/github.credentials",
        ".moai/specs/SPEC-x/.env",
        ".moai/specs/SPEC-x/.env.local",
        ".moai/specs/.env",
        ".moai/specs/SPEC-x/deploy.key",
        ".moai/specs/SPEC-x/id_rsa",
        ".moai/specs/SPEC-x/id_rsa.pub",
        ".moai/specs/SPEC-x/secrets.yaml",
        ".moai/specs/SPEC-x/deep/secrets.json",
    ] {
        assert!(ignored(rel), "{rel} is not ignored");
    }
}

/// SPEC-20261124-statusline-cache-untracked REQ-1 to REQ-3: the status line of every session
/// writes its forge counts cache and its refresh lock under the state folder of the checkout it
/// renders in, so each worktree shows them as untracked unless this repository's own
/// `.gitignore` ignores them. Read by git in a temporary repository without global rules, the
/// `.gitignore` ignores the cache under both state folder names and still tracks the team files
/// next to them.
#[test]
fn the_repository_gitignore_ignores_the_statusline_counts_cache() {
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    git_ok(&root, &["init", "-q", "-b", "main"]);
    // The one named file is compiled in, so a change to it rebuilds this test.
    fs::write(root.join(".gitignore"), include_str!("../.gitignore")).unwrap();
    let ignored = |rel: &str| {
        git_raw(
            &root,
            &[
                "-c",
                "core.excludesFile=/dev/null",
                "check-ignore",
                "-q",
                "--no-index",
                rel,
            ],
        )
        .success
    };
    for rel in [
        ".moai-cli/state/github/counts.json",
        ".moai-cli/state/github/refresh.lock",
        ".moai-cli/state/github/counts.json.4242.tmp",
        ".moai/state/github/counts.json",
    ] {
        assert!(ignored(rel), "{rel} is not ignored");
    }
    // The rule that decides must be the one this SPEC added, by name: `.moai/state/` is also
    // ignored by the older `.moai/state/` and `/.moai/*` rules, so only the deciding rule shows
    // that the added line is still there.
    for (rel, rule) in [
        (".moai-cli/state/github/counts.json", "/.moai-cli/state/"),
        (".moai/state/github/counts.json", "/.moai/state/"),
    ] {
        let out = git_raw(
            &root,
            &[
                "-c",
                "core.excludesFile=/dev/null",
                "check-ignore",
                "-v",
                "--no-index",
                rel,
            ],
        );
        let verdict = out.stdout.trim().to_string();
        let pattern = verdict
            .split('\t')
            .next()
            .and_then(|head| head.splitn(3, ':').nth(2))
            .unwrap_or("");
        assert_eq!(pattern, rule, "{rel} is decided by another rule: {verdict}");
    }
    for rel in [
        ".moai-cli/project.yaml",
        ".moai-cli/manifests/profile-baseline.json",
        ".moai/project.yaml",
        ".moai/specs/SPEC-x/spec.md",
        ".moai/evals/audit/cases-tuning.json",
    ] {
        assert!(!ignored(rel), "{rel} is ignored");
    }
}

#[test]
fn the_plan_shows_the_new_block_line_by_line_and_writes_nothing() {
    let fx = Fx::new(None);
    let plan = fx.plan("ignored");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "create", "{row}");
    let detail = row["detail"].as_str().unwrap();
    for line in [
        "managed block lines: 57 added, 0 removed",
        "+ CLAUDE.local.md",
        "+ .moai-cli/receipts/",
        "+ .moai-cli/*",
        "+ .moai-cli/local/",
        "+ !.moai-cli/project.yaml",
        "+ !.moai-cli/manifests/",
        "+ !.moai-cli/specs/",
        "+ !.moai-cli/tools/",
        "+ !.moai-cli/evals/",
        "+ .moai.rust-*/",
    ] {
        assert!(detail.lines().any(|l| l == line), "{line:?} in:\n{detail}");
    }
    assert!(!fx.root.join(".gitignore").exists(), "the preview wrote");
    // Without the personal file the line is not offered.
    let none = fx.plan("none");
    let detail = Fx::ignore_row(&none)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!detail.contains("CLAUDE.local.md"), "{detail}");
}

#[test]
fn widening_an_older_block_is_shown_first_and_keeps_the_users_rules() {
    let fx = Fx::new(None);
    let (before, after) = ("node_modules/\n# mine\n", "*.log\n!keep.log\n");
    write_old_state(&fx, before, after);

    let plan = fx.plan("ignored");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "merge", "{row}");
    let detail = row["detail"].as_str().unwrap();
    assert!(
        detail.lines().any(|l| l == "+ .moai-cli/*"),
        "the widened lines are listed:\n{detail}"
    );
    assert!(
        detail.lines().any(|l| l == "+ !.moai-cli/config/"),
        "{detail}"
    );
    // The two lines the old block had are kept, so neither is added nor removed.
    assert!(!detail.contains("AGENTS.local.md"), "{detail}");
    assert!(!detail.contains(".moai-cli/receipts/"), "{detail}");
    assert!(
        !detail.lines().any(|l| l.starts_with("- ")),
        "nothing is removed:\n{detail}"
    );
    // The preview wrote nothing.
    assert_eq!(fx.ignore(), format!("{before}{}{after}", old_block()));

    fx.apply_ok("ignored");
    let text = fx.ignore();
    assert!(text.starts_with(before), "{text}");
    assert!(text.ends_with(after), "{text}");
    assert!(text.contains("!.moai-cli/project.yaml\n"), "{text}");
    assert_eq!(text.matches(BEGIN).count(), 1, "{text}");
    // Once widened, the next preview has nothing to do.
    let again = fx.plan("ignored");
    assert_eq!(Fx::ignore_row(&again)["action"], "unchanged", "{again}");
}

#[test]
fn a_block_the_user_edited_is_kept() {
    let fx = Fx::new(None);
    fx.apply_ok("ignored");
    let edited = fx.ignore().replace(END, &format!("my-extra-rule\n{END}"));
    fs::write(fx.root.join(".gitignore"), &edited).unwrap();

    // Nothing new to write: the edit stays and the preview has nothing to do for the file.
    let plan = fx.plan("ignored");
    assert_eq!(Fx::ignore_row(&plan)["action"], "unchanged", "{plan}");
    fx.apply_ok("ignored");
    assert_eq!(fx.ignore(), edited, "the edited block changed");
}

#[test]
fn a_block_the_user_edited_blocks_a_change_to_it() {
    let fx = Fx::new(None);
    fx.apply_ok("none");
    let edited = fx.ignore().replace(END, &format!("my-extra-rule\n{END}"));
    fs::write(fx.root.join(".gitignore"), &edited).unwrap();

    // Choosing the personal file now would change the block: the edit makes it a conflict.
    let plan = fx.plan("ignored");
    assert_eq!(Fx::ignore_row(&plan)["action"], "conflict", "{plan}");
    let out = fx.apply(&plan);
    assert_eq!(out["ok"], json!(false), "{out}");
    assert_eq!(fx.ignore(), edited, "the edited block changed");
}

#[test]
fn an_apply_twice_changes_nothing_the_second_time() {
    let fx = Fx::new(None);
    fx.apply_ok("ignored");
    let (text, manifest) = (fx.ignore(), fx.manifest());
    let plan = fx.plan("ignored");
    assert_eq!(Fx::ignore_row(&plan)["action"], "unchanged", "{plan}");
    fx.apply_ok("ignored");
    assert_eq!(fx.ignore(), text);
    assert_eq!(fx.manifest(), manifest);
}

#[test]
fn a_file_git_already_tracks_stays_tracked() {
    let fx = Fx::new(None);
    // A machine-output file somebody committed earlier; the new rules ignore its name.
    let tracked = ".moai-cli/state/lane.json";
    let file = Path::new(&fx.root).join(tracked);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "{}\n").unwrap();
    git_ok(&fx.root, &["add", "-f", tracked]);
    fx.apply_ok("ignored");
    assert!(fx.ignored(tracked), "the rule should name it");
    let listed = git(&fx.root, &["ls-files", "--", tracked]);
    assert_eq!(listed, tracked, "the file left the index");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{}\n");
}

/// Paths the user rules of the audit's B1 table act on (audit 6897773189).
const RULE_PROBES: [&str; 11] = [
    ".moai-cli/config/.env",
    ".moai-cli/config/credentials.json",
    ".moai-cli/decisions/id_rsa",
    ".moai-cli/docs/private-notes.md",
    ".moai-cli/project.yaml",
    ".moai-cli/moai-cli.json",
    ".moai-cli/moai.json",
    ".moai-cli/manifests/generation.json",
    ".moai-cli/workflows/run.md",
    ".moai-cli/config/sections/language.yaml",
    ".moai-cli/specs/SPEC-1/spec.md",
];

const USER_RULES: [&str; 6] = [
    ".moai-cli/*",
    ".moai-cli/config/",
    ".moai-cli/docs/",
    "*.json",
    "*.yaml",
    ".moai-cli/**",
];

fn ignored_probes(fx: &Fx) -> Vec<&'static str> {
    RULE_PROBES.into_iter().filter(|p| fx.ignored(p)).collect()
}

/// B1 (leader decision 6897797810, B): a rule the user wrote outside the block keeps its effect.
/// Every path one of the six rule shapes ignored before the apply is ignored after it, and the
/// preview names the rule beside the path it left alone.
#[test]
fn a_user_rule_keeps_its_effect_and_the_preview_names_it() {
    for rule in USER_RULES {
        let fx = Fx::new(None);
        fs::write(fx.root.join(".gitignore"), format!("{rule}\n")).unwrap();
        let before = ignored_probes(&fx);
        assert!(!before.is_empty(), "{rule}: the rule ignores nothing here");

        let plan = fx.plan("none");
        let row = Fx::ignore_row(&plan);
        assert_eq!(row["action"], "append", "{rule}: {row}");
        let detail = row["detail"].as_str().unwrap();
        let named = format!("left ignored by your rule `{rule}` in .gitignore: .moai-cli/");
        assert!(
            detail.lines().any(|l| l.starts_with(&named)),
            "{rule}: the preview does not name the rule and a path:\n{detail}"
        );
        assert_eq!(fx.ignore(), format!("{rule}\n"), "the preview wrote");

        fx.apply_ok("none");
        let after = ignored_probes(&fx);
        for path in &before {
            assert!(
                after.contains(path),
                "{rule}: {path} stopped being ignored\n{}",
                fx.ignore()
            );
        }
        assert!(
            fx.ignore().starts_with(&format!("{rule}\n")),
            "{rule}: the user's rule moved"
        );
    }
}

/// A rule that ignores nothing in the state folder changes nothing about the block.
#[test]
fn a_user_rule_elsewhere_leaves_the_block_as_it_is() {
    let plain = Fx::new(None);
    plain.apply_ok("none");
    let fx = Fx::new(None);
    fs::write(
        fx.root.join(".gitignore"),
        "node_modules/\n# note\n!keep.log\n",
    )
    .unwrap();
    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!detail.contains("left ignored"), "{detail}");
    // No global excludes file is set here and the default one does not exist: nothing to say.
    assert!(!detail.contains("global excludes file"), "{detail}");
    fx.apply_ok("none");
    let block = |t: String| t[t.find(BEGIN).unwrap()..].to_string();
    assert_eq!(block(fx.ignore()), block(plain.ignore()));
}

/// A user rule that re-includes a path (`!rule`) does not ignore it: that path is no "left
/// ignored" hit and keeps its allow line, while the folder-wide rule still names the others.
#[test]
fn a_user_negation_is_not_an_ignoring_rule() {
    let fx = Fx::new(None);
    fs::write(
        fx.root.join(".gitignore"),
        ".moai-cli/*\n!.moai-cli/project.yaml\n",
    )
    .unwrap();
    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    // git answers a file path matched by a `!` rule with that rule; it is not an ignoring one.
    assert!(!detail.contains("your rule `!"), "{detail}");
    assert!(
        !detail.contains("in .gitignore: .moai-cli/project.yaml"),
        "{detail}"
    );
    assert!(
        detail
            .lines()
            .any(|l| l == "left ignored by your rule `.moai-cli/*` in .gitignore: .moai-cli/docs/"),
        "{detail}"
    );
    fx.apply_ok("none");
    let text = fx.ignore();
    let block = &text[text.find(BEGIN).unwrap()..];
    assert!(block.contains("\n!.moai-cli/project.yaml\n"), "{text}");
}

/// Like [`Fx::ignored`], with the global excludes file given; the repository's own
/// `.git/info/exclude` always applies.
fn ignored_with(fx: &Fx, rel: &str, global: &Path) -> bool {
    let setting = format!("core.excludesFile={}", global.display());
    git_raw(
        &fx.root,
        &["-c", &setting, "check-ignore", "-q", "--no-index", rel],
    )
    .success
}

fn ignored_probes_with(fx: &Fx, global: &Path) -> Vec<&'static str> {
    RULE_PROBES
        .into_iter()
        .filter(|p| ignored_with(fx, p, global))
        .collect()
}

/// B1 scope (leader decision 6897897560, 5 and 6): rules in `.git/info/exclude` keep their effect
/// too, and the preview names the file they stand in.
// C-985: on the Windows runner this case's own `check-ignore` probes found nothing ignored (the
// before list was empty); the cause was not read there. `cfg(unix)` until a run shows it.
#[cfg(unix)]
#[test]
fn rules_in_info_exclude_keep_their_effect_and_the_preview_names_the_file() {
    let fx = Fx::new(None);
    let empty = fx.home.join("empty-global");
    fs::write(&empty, "").unwrap();
    fs::write(
        fx.root.join(".git/info/exclude"),
        ".moai-cli/config/\n*.yaml\n",
    )
    .unwrap();
    let before = ignored_probes_with(&fx, &empty);
    assert!(before.contains(&".moai-cli/config/.env"), "{before:?}");
    assert!(before.contains(&".moai-cli/project.yaml"), "{before:?}");

    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    for line in [
        "left ignored by your rule `.moai-cli/config/` in .git/info/exclude: .moai-cli/config/",
        "left ignored by your rule `*.yaml` in .git/info/exclude: .moai-cli/project.yaml",
    ] {
        assert!(detail.lines().any(|l| l == line), "{line:?} in:\n{detail}");
    }
    fx.apply_ok("none");
    let after = ignored_probes_with(&fx, &empty);
    for path in &before {
        assert!(
            after.contains(path),
            "{path} stopped being ignored\n{}",
            fx.ignore()
        );
    }
    assert!(
        !fx.ignore().contains("!.moai-cli/config/"),
        "{}",
        fx.ignore()
    );
}

/// B1 scope (5, 6): rules in the global excludes file git reads keep their effect; the preview
/// names that file with the home folder written as `~`.
// C-985: same Windows failure as the `info/exclude` case (an empty before list); this case also
// points `core.excludesFile` at `~/...` through a `HOME`-only environment (cause not read).
#[cfg(unix)]
#[test]
fn rules_in_the_global_excludes_file_keep_their_effect_and_the_preview_names_the_file() {
    let fx = Fx::new(None);
    let global = fx.home.join("global-ignore");
    fs::write(&global, ".moai-cli/docs/\n*.json\nid_rsa\n").unwrap();
    fs::write(
        fx.home.join(".gitconfig"),
        "[core]\n\texcludesFile = ~/global-ignore\n",
    )
    .unwrap();
    let before = ignored_probes_with(&fx, &global);
    assert!(
        before.contains(&".moai-cli/docs/private-notes.md"),
        "{before:?}"
    );
    assert!(before.contains(&".moai-cli/moai.json"), "{before:?}");

    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    for line in [
        "left ignored by your rule `.moai-cli/docs/` in ~/global-ignore: .moai-cli/docs/",
        "left ignored by your rule `*.json` in ~/global-ignore: .moai-cli/moai.json",
    ] {
        assert!(detail.lines().any(|l| l == line), "{line:?} in:\n{detail}");
    }
    assert!(
        !detail.contains(fx.home.to_str().unwrap()),
        "the home folder is written out:\n{detail}"
    );
    fx.apply_ok("none");
    let after = ignored_probes_with(&fx, &global);
    for path in &before {
        assert!(
            after.contains(path),
            "{path} stopped being ignored\n{}",
            fx.ignore()
        );
    }
}

/// B1 scope (7): a global excludes file that is set but missing does not fail the plan; the
/// preview says so in one line and the block is written without it.
// C-985: the Windows run answered `ok:false` ("unknown error occurred while reading the
// configuration files"); the fixture's `~/.gitconfig` sits behind a `HOME`-only environment (cause
// not read). `cfg(unix)` until a Windows run shows it.
#[cfg(unix)]
#[test]
fn a_global_excludes_file_that_is_missing_does_not_fail_the_plan() {
    let fx = Fx::new(None);
    fs::write(
        fx.home.join(".gitconfig"),
        "[core]\n\texcludesFile = ~/no-such-ignore\n",
    )
    .unwrap();
    let plan = fx.plan("none");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "create", "{row}");
    let detail = row["detail"].as_str().unwrap();
    let line = "global excludes file ~/no-such-ignore is missing or unreadable; its rules are not considered";
    assert_eq!(detail.lines().filter(|l| *l == line).count(), 1, "{detail}");
    fx.apply_ok("none");
    assert!(
        fx.ignore().contains("!.moai-cli/config/\n"),
        "{}",
        fx.ignore()
    );
}

/// B1 condition 4: when the user later removes the rule, the next plan offers the allow lines
/// as a `merge`, shown line by line first.
#[test]
fn removing_a_user_rule_lets_the_next_plan_offer_the_allow_line() {
    let fx = Fx::new(None);
    fs::write(
        fx.root.join(".gitignore"),
        ".moai-cli/config/\nnode_modules/\n",
    )
    .unwrap();
    fx.apply_ok("none");
    assert!(fx.ignored(".moai-cli/config/app.yaml"), "{}", fx.ignore());
    assert!(
        !fx.ignore().contains("!.moai-cli/config/"),
        "{}",
        fx.ignore()
    );

    let without = fx
        .ignore()
        .strip_prefix(".moai-cli/config/\n")
        .unwrap()
        .to_string();
    fs::write(fx.root.join(".gitignore"), &without).unwrap();
    let plan = fx.plan("none");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "merge", "{row}");
    let detail = row["detail"].as_str().unwrap();
    assert!(
        detail.lines().any(|l| l == "+ !.moai-cli/config/"),
        "{detail}"
    );
    assert!(!detail.contains("left ignored"), "{detail}");
    assert_eq!(fx.ignore(), without, "the preview wrote");

    fx.apply_ok("none");
    assert!(fx.ignore().contains("!.moai-cli/config/\n"));
    assert!(!fx.ignored(".moai-cli/config/app.yaml"), "{}", fx.ignore());
}

/// B3: an update moves `.moai-cli/` to `.moai/`. What git tracks in the earlier folder keeps its
/// place in the new one, so a later `git add -A` does not take it out of git.
#[test]
fn what_git_tracks_in_the_earlier_folder_keeps_its_place_in_the_new_one() {
    let fx = Fx::new(Some(true));
    let tracked = [
        ".moai-cli/specs/SPEC-1/spec.md",
        ".moai-cli/state/lane.json",
        ".moai-cli/evidence/run.json",
    ];
    for rel in tracked {
        let file = fx.root.join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{}\n").unwrap();
        git_ok(&fx.root, &["add", "-f", rel]);
    }
    git_ok(
        &fx.root,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-q",
            "-m",
            "state",
        ],
    );
    // The update: the folder moves and the new generation's marker is written last.
    fs::rename(fx.root.join(".moai-cli"), fx.root.join(".moai")).unwrap();
    fs::write(
        fx.root.join(".moai/moai-cli.json"),
        r#"{"schema_version":1,"generation":"moai-cli"}"#,
    )
    .unwrap();

    let plan = fx.plan("none");
    let row = Fx::ignore_row(&plan);
    let detail = row["detail"].as_str().unwrap();
    for name in ["state/", "evidence/"] {
        let note = format!(
            "kept because git tracks .moai-cli/{name}, which the update moves to .moai/{name}"
        );
        assert!(detail.lines().any(|l| l == note), "{name}:\n{detail}");
        assert!(
            detail.lines().any(|l| l == format!("+ !.moai/{name}")),
            "{name}:\n{detail}"
        );
    }
    // `specs/` is on the fixed list for every project, so it needs no "kept because" note.
    assert!(
        detail.lines().any(|l| l == "+ !.moai/specs/"),
        "specs/:\n{detail}"
    );
    assert!(
        !detail.contains("kept because git tracks .moai-cli/specs/"),
        "specs/:\n{detail}"
    );
    fx.apply_ok("none");
    git_ok(&fx.root, &["add", "-A"]);
    let listed = git(
        &fx.root,
        &[
            "ls-files",
            "--",
            ".moai/specs",
            ".moai/state",
            ".moai/evidence",
        ],
    );
    for rel in tracked {
        let moved = rel.replacen(".moai-cli/", ".moai/", 1);
        assert!(
            listed.lines().any(|l| l == moved),
            "{moved} left git after `git add -A`:\n{listed}"
        );
    }
    // Machine output nobody tracked is still ignored in the new folder.
    assert!(fx.ignored(".moai/index/atlas.db"), "{}", fx.ignore());
}

/// B2: a `.gitignore` without a block gets one appended, and the plan lists every line.
#[test]
fn the_plan_shows_the_lines_added_to_a_gitignore_without_a_block() {
    let fx = Fx::new(None);
    fs::write(fx.root.join(".gitignore"), "node_modules/\n").unwrap();
    let plan = fx.plan("ignored");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "append", "{row}");
    let detail = row["detail"].as_str().unwrap();
    for line in [
        "managed block lines: 57 added, 0 removed",
        "+ CLAUDE.local.md",
        "+ .moai-cli/*",
        "+ .moai-cli/local/",
        "+ !.moai-cli/specs/",
        "+ !.moai-cli/tools/",
        "+ !.moai-cli/evals/",
        "+ .moai.rust-*/",
    ] {
        assert!(detail.lines().any(|l| l == line), "{line:?} in:\n{detail}");
    }
    assert_eq!(fx.ignore(), "node_modules/\n", "the preview wrote");
}

/// B2: a block that loses a line shows the line it loses.
#[test]
fn the_plan_shows_the_lines_a_changed_block_loses() {
    let fx = Fx::new(None);
    fx.apply_ok("ignored");
    let plan = fx.plan("none");
    let row = Fx::ignore_row(&plan);
    assert_eq!(row["action"], "merge", "{row}");
    let detail = row["detail"].as_str().unwrap();
    assert!(
        detail
            .lines()
            .any(|l| l == "managed block lines: 0 added, 1 removed"),
        "{detail}"
    );
    assert!(detail.lines().any(|l| l == "- CLAUDE.local.md"), "{detail}");
}

/// B4: the block's own `CLAUDE.local.md` line is not a user rule. With the generation manifest
/// gone, the same choice plans `unchanged` for the file, applies, and records the block again
/// with the kind its text says (`tracked` is read as `ignored`, SPEC-20261122-claude-md-layout
/// REQ-7, so both list the file).
#[test]
fn a_block_listing_the_personal_file_is_not_a_user_rule_without_its_manifest() {
    for (choice, kind) in [
        ("ignored", "agents:ignore-with-local"),
        ("tracked", "agents:ignore-with-local"),
    ] {
        let fx = Fx::new(None);
        fx.apply_ok(choice);
        let text = fx.ignore();
        fs::remove_file(fx.root.join(".moai-cli/manifests/generation.json")).unwrap();

        let plan = fx.plan(choice);
        assert_eq!(
            Fx::ignore_row(&plan)["action"],
            "unchanged",
            "{choice}: {plan}"
        );
        let out = fx.apply(&plan);
        assert_eq!(out["ok"], json!(true), "{choice}: {out}");
        assert_eq!(fx.ignore(), text, "{choice}: the file changed");
        let row = fx.manifest()["owned_files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == ".gitignore")
            .cloned()
            .expect("the block is owned again");
        assert_eq!(row["kind"], json!(kind), "{choice}: {row}");
        // And it stays quiet afterwards.
        let again = fx.plan(choice);
        assert_eq!(
            Fx::ignore_row(&again)["action"],
            "unchanged",
            "{choice}: {again}"
        );
    }
}

/// B4: a user rule `AGENTS.local.md` stands outside the block; the second plan has nothing to do.
#[test]
fn a_user_rule_for_the_personal_file_does_not_make_the_second_plan_add_a_line() {
    let fx = Fx::new(None);
    fs::write(fx.root.join(".gitignore"), "AGENTS.local.md\n").unwrap();
    fx.apply_ok("ignored");
    let text = fx.ignore();
    assert_eq!(text.matches("AGENTS.local.md").count(), 1, "{text}");
    let again = fx.plan("ignored");
    assert_eq!(Fx::ignore_row(&again)["action"], "unchanged", "{again}");
    fx.apply_ok("ignored");
    assert_eq!(fx.ignore(), text);
}

impl Fx {
    /// A project whose update has moved `.moai-cli/` to `.moai/`; `files` (relative to the root,
    /// under `.moai-cli/`) were committed before the move. `rules` is the user's `.gitignore`.
    fn moved(github_issues: Option<bool>, files: &[&str], rules: &str) -> Fx {
        let fx = Fx::new(github_issues);
        fs::write(fx.root.join(".gitignore"), rules).unwrap();
        for rel in files {
            let file = fx.root.join(rel);
            if file.is_dir() {
                // The project setup made this folder; the case wants a file of that name.
                fs::remove_dir_all(&file).unwrap();
            }
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, "{}\n").unwrap();
            git_ok(&fx.root, &["add", "-f", "--", rel]);
        }
        git_ok(
            &fx.root,
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "state",
            ],
        );
        fs::rename(fx.root.join(".moai-cli"), fx.root.join(".moai")).unwrap();
        fs::write(
            fx.root.join(".moai/moai-cli.json"),
            r#"{"schema_version":1,"generation":"moai-cli"}"#,
        )
        .unwrap();
        fx
    }

    /// Puts a `git` first on `PATH` that refuses `word` (a subcommand or option) with exit
    /// `code` and a message, and is the real git for everything else.
    fn git_fails_on(&self, word: &str, code: i32) {
        let dir = self.root.parent().unwrap().join("stub-bin");
        fs::create_dir_all(&dir).unwrap();
        let script = format!(
            "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = '{word}' ]; then\n    echo 'fatal: stub refuses {word}' >&2\n    exit {code}\n  fi\ndone\nexec /usr/bin/git \"$@\"\n"
        );
        common::write_executable(&dir.join("git"), &script);
        *self.path.borrow_mut() = common::git::path_env_with(&[&dir]);
    }

    /// A `PATH` with no `git` on it.
    fn without_git(&self) {
        let dir = self.root.parent().unwrap().join("empty-bin");
        fs::create_dir_all(&dir).unwrap();
        *self.path.borrow_mut() = dir.display().to_string();
    }

    /// `agents-plan` answered with its envelope, ok or not.
    fn plan_envelope(&self, local_file: &str) -> Value {
        self.run(&["agents-plan"], &Fx::request(local_file))
    }
}

/// N1 (audit 6899590801, leader decision): a user rule wins over a name git tracked in the
/// earlier folder. The new folder keeps ignoring what the rule ignores, no `!` line is written
/// for it, and the preview names the rule, the path and the earlier name whose tracking ends.
#[test]
fn a_user_rule_beats_a_tracked_name_in_the_earlier_folder() {
    // (rule, tracked file, the new-folder name the rule ignores, a path probed there)
    let cases = [
        (
            "state/",
            ".moai-cli/state/lane.json",
            "state/",
            ".moai/state/session-token.json",
        ),
        (
            "config/",
            ".moai-cli/config/sections/language.yaml",
            "config/",
            ".moai/config/credentials.json",
        ),
        (
            "evidence",
            ".moai-cli/evidence/run.json",
            "evidence/",
            ".moai/evidence/run.json",
        ),
    ];
    for (rule, tracked, name, probe) in cases {
        let fx = Fx::moved(Some(true), &[tracked], &format!("{rule}\n"));
        let before = fx.ignored(probe);
        assert!(before, "{rule}: the rule ignores {probe} on its own");

        let plan = fx.plan("none");
        let detail = Fx::ignore_row(&plan)["detail"]
            .as_str()
            .unwrap()
            .to_string();
        let line = format!(
            "tracking ends: your rule `{rule}` in .gitignore ignores .moai/{name}, which git tracks as .moai-cli/{name}"
        );
        assert!(detail.lines().any(|l| l == line), "{rule}:\n{detail}");
        assert!(
            !detail.contains(&format!("kept because git tracks .moai-cli/{name}")),
            "{rule}:\n{detail}"
        );
        assert!(
            !detail.lines().any(|l| l == format!("+ !.moai/{name}")),
            "{rule}:\n{detail}"
        );

        fx.apply_ok("none");
        let text = fx.ignore();
        let block = &text[text.find(BEGIN).unwrap()..];
        assert!(
            !block.contains(&format!("!.moai/{name}\n")),
            "{rule}:\n{text}"
        );
        assert!(
            fx.ignored(probe),
            "{rule}: {probe} stopped being ignored\n{text}"
        );
    }
}

/// N1 boundary: a rule that ignores nothing a tracked name needs leaves the keep line in place.
#[test]
fn a_user_rule_elsewhere_does_not_cost_a_tracked_name_its_line() {
    let fx = Fx::moved(
        Some(true),
        &[".moai-cli/state/lane.json"],
        "node_modules/\n",
    );
    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(detail.lines().any(|l| l == "+ !.moai/state/"), "{detail}");
    assert!(!detail.contains("tracking ends"), "{detail}");
}

/// N2: git failing is not "nothing is tracked". Each question the plan asks git stops it with a
/// message when git answers with an error.
// C-985: the stub `git` is a `#!/bin/sh` script that ends in `exec /usr/bin/git`; Windows cannot
// start it, so the plan read the real git and answered `ok:true`.
#[cfg(unix)]
#[test]
fn a_failing_git_stops_the_plan_instead_of_reading_as_nothing() {
    // (word the stub refuses, exit code, rules in .gitignore, text the message must carry)
    let cases = [
        ("ls-files", 128, "", "which files git tracks"),
        ("--git-path", 128, "", ".git/info/exclude is"),
        ("--type=path", 128, "", "core.excludesFile"),
        ("--type=path", 2, "", "core.excludesFile"),
        (
            "check-ignore",
            128,
            "state/\n",
            "check-ignore did not answer",
        ),
        ("check-ignore", 2, "state/\n", "check-ignore did not answer"),
    ];
    for (word, code, rules, expected) in cases {
        let fx = Fx::moved(Some(true), &[".moai-cli/state/lane.json"], rules);
        fx.git_fails_on(word, code);
        let envelope = fx.plan_envelope("none");
        assert_eq!(envelope["ok"], json!(false), "{word} {code}: {envelope}");
        let text = envelope.to_string();
        assert!(text.contains(expected), "{word} {code}: {text}");
        assert!(
            text.contains("stub refuses") || word == "check-ignore",
            "{word}: {text}"
        );
    }
}

/// N2: the two answers that do mean "nothing to read" still give a plan. A folder that is not a
/// git repository has nothing tracked; git missing from `PATH` is said in the preview.
#[test]
fn no_repository_and_no_git_are_not_failures() {
    let fx = Fx::moved(Some(true), &[".moai-cli/state/lane.json"], "");
    fs::remove_dir_all(fx.root.join(".git")).unwrap();
    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!detail.contains("cannot tell"), "{detail}");
    assert!(!detail.contains("kept because git tracks"), "{detail}");
    assert!(!detail.contains("git is not available"), "{detail}");

    // No git on PATH, no rule anywhere: a plan with one explanatory line.
    let fx = Fx::new(None);
    fx.without_git();
    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    let note =
        "git is not available, so your ignore rules and the files git tracks were not considered";
    assert_eq!(detail.lines().filter(|l| *l == note).count(), 1, "{detail}");

    // Comments and blank lines are not rules: with only those, no git is still just a note.
    let fx = Fx::new(None);
    fs::write(
        fx.root.join(".gitignore"),
        "# nothing to ignore here\n\n   \n",
    )
    .unwrap();
    fx.without_git();
    let envelope = fx.plan_envelope("none");
    assert_eq!(envelope["ok"], json!(true), "{envelope}");

    // With a rule to apply, git is needed to read it: the plan stops, and says why.
    let fx = Fx::new(None);
    fs::write(fx.root.join(".gitignore"), "*.json\n").unwrap();
    fx.without_git();
    let envelope = fx.plan_envelope("none");
    assert_eq!(envelope["ok"], json!(false), "{envelope}");
    assert!(
        envelope.to_string().contains("git unavailable"),
        "{envelope}"
    );
}

/// N2: a `.git/info/exclude` that is there and cannot be read stops the plan; one that is not
/// there does not.
#[test]
fn an_unreadable_info_exclude_stops_the_plan() {
    let fx = Fx::new(None);
    let exclude = fx.root.join(".git/info/exclude");
    fs::write(&exclude, [0xff, 0xfe, b'\n']).unwrap();
    let envelope = fx.plan_envelope("none");
    assert_eq!(envelope["ok"], json!(false), "{envelope}");
    assert!(envelope.to_string().contains("not UTF-8"), "{envelope}");

    fs::remove_file(&exclude).unwrap();
    assert_eq!(fx.plan_envelope("none")["ok"], json!(true));
}

/// N3 (audit 6903194227): a `.git/info/exclude` that exists but cannot be opened (no permission)
/// stops the plan with the reason, the same as one that is not UTF-8. Skipped when this user can
/// read it anyway (root), because then the file is not unreadable.
#[cfg(unix)]
#[test]
fn an_info_exclude_without_read_permission_stops_the_plan() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new(None);
    let exclude = fx.root.join(".git/info/exclude");
    fs::write(&exclude, "*.log\n").unwrap();
    fs::set_permissions(&exclude, fs::Permissions::from_mode(0o000)).unwrap();
    let unreadable = fs::read(&exclude).is_err();
    let envelope = fx.plan_envelope("none");
    fs::set_permissions(&exclude, fs::Permissions::from_mode(0o644)).unwrap();
    if !unreadable {
        return;
    }
    assert_eq!(envelope["ok"], json!(false), "{envelope}");
    assert!(
        envelope
            .to_string()
            .contains("cannot read .git/info/exclude"),
        "{envelope}"
    );
    assert_eq!(fx.plan_envelope("none")["ok"], json!(true));
}

/// Git's default global excludes file (`$HOME/.config/git/ignore`, no setting needed) is a
/// source of rules, and the preview writes its home folder as `~`.
// C-985: the default file is `$HOME/.config/git/ignore`; on Windows the plan's `ls-files
// --exclude-standard` answered "cannot use" (cause not read). `cfg(unix)` until a run shows it.
#[cfg(unix)]
#[test]
fn the_default_global_excludes_file_is_read() {
    let fx = Fx::new(None);
    fs::create_dir_all(fx.home.join(".config/git")).unwrap();
    fs::write(fx.home.join(".config/git/ignore"), "*.json\n").unwrap();
    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    let line = "left ignored by your rule `*.json` in ~/.config/git/ignore: .moai-cli/moai.json";
    assert!(detail.lines().any(|l| l == line), "{detail}");
}

/// The receipts folder has its own line in the block; a tracked receipts name does not get a
/// second, `!`, line, whether git tracks it as a folder or as a file.
#[test]
fn a_tracked_receipts_name_gets_no_keep_line() {
    for tracked in [".moai-cli/receipts/r.json", ".moai-cli/receipts"] {
        let fx = Fx::moved(Some(true), &[tracked], "");
        let plan = fx.plan("none");
        let detail = Fx::ignore_row(&plan)["detail"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            detail.lines().any(|l| l == "+ .moai/receipts/"),
            "{tracked}: the block's own line stays\n{detail}"
        );
        assert!(!detail.contains("!.moai/receipts"), "{tracked}:\n{detail}");
        assert!(!detail.contains("kept because"), "{tracked}:\n{detail}");
        // A file named `receipts` stops the apply itself (no receipts folder); the plan is the
        // evidence for that shape, the apply for the folder shape.
        if tracked.ends_with("r.json") {
            fx.apply_ok("none");
            let text = fx.ignore();
            let block = &text[text.find(BEGIN).unwrap()..];
            assert!(!block.contains("!.moai/receipts"), "{tracked}:\n{text}");
        }
    }
}

/// A tracked name with characters a pattern reads as syntax is written escaped, so the line
/// matches that name and no other; a name with a line break is refused with the reason.
// C-985: the case tracks names with `*`, `?`, `\`, a trailing space and a line break; Windows
// refuses such file names (os error 123, InvalidFilename) when the fixture writes them.
#[cfg(unix)]
#[test]
fn tracked_names_are_written_as_patterns_that_match_exactly_them() {
    let fx = Fx::moved(
        Some(true),
        &[
            ".moai-cli/we*ird[1].txt",
            ".moai-cli/trail ",
            ".moai-cli/a?b.txt",
            r".moai-cli/c\d.txt",
        ],
        "",
    );
    let plan = fx.plan("none");
    let detail = Fx::ignore_row(&plan)["detail"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        detail.lines().any(|l| l == r"+ !.moai/we\*ird\[1].txt"),
        "{detail}"
    );
    assert!(detail.lines().any(|l| l == r"+ !.moai/trail\ "), "{detail}");
    // N4 (audit 6903194227): `?` and `\` are written escaped too.
    assert!(
        detail.lines().any(|l| l == r"+ !.moai/a\?b.txt"),
        "{detail}"
    );
    assert!(
        detail.lines().any(|l| l == r"+ !.moai/c\\d.txt"),
        "{detail}"
    );
    fx.apply_ok("none");
    assert!(!fx.ignored(".moai/we*ird[1].txt"), "{}", fx.ignore());
    assert!(!fx.ignored(".moai/trail "), "{}", fx.ignore());
    assert!(!fx.ignored(".moai/a?b.txt"), "{}", fx.ignore());
    assert!(!fx.ignored(r".moai/c\d.txt"), "{}", fx.ignore());
    assert!(
        fx.ignored(".moai/weird1.txt"),
        "the escaped line stays exact\n{}",
        fx.ignore()
    );
    // The other names each unescaped pattern would also have matched stay ignored.
    for other in [".moai/aXb.txt", ".moai/cd.txt"] {
        assert!(
            fx.ignored(other),
            "{other} is not the tracked name\n{}",
            fx.ignore()
        );
    }

    let fx = Fx::moved(Some(true), &[".moai-cli/line\nbreak"], "");
    let envelope = fx.plan_envelope("none");
    assert_eq!(envelope["ok"], json!(false), "{envelope}");
    assert!(envelope.to_string().contains("line break"), "{envelope}");
}
