//! SPEC-20270102-non-rust-fixture-flow: one card's whole flow on a Node, a Python and a Go
//! project with the built `moai`: profile, card, `worktree-new`, commit, declared check, hand-in,
//! landing and cleanup. Every project and HOME is temporary. The sources are files of the
//! language, but no node, python or go program runs and nothing is installed: the declared check
//! is a `git grep` over the fixture source, and stubs of the language tools on `PATH` record any
//! call. A failure names the language and the flow step.
//!
//! One step does not work today for such a project unless its `.gitignore` names `target/`: the
//! cleanup after the landing. One test below shows that behaviour; card C-759 owns it.
// The declared checks are `sh -c` commands, and C-977 found them failing on the Windows runner.
#![cfg(unix)]

mod common;

use common::home::TempHome;
use moai_cli::ledger;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LANE: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const AUDITOR: &str = "cccccccc-0000-4000-8000-00000000000c";
const LEADER: &str = "dddddddd-0000-4000-8000-00000000000d";
const BRANCH: &str = "feature/add-double";
const WORKTREE: &str = "lane-a";
/// The one declared check and the step it becomes.
const CHECK_ID: &str = "test";
const CHECK_STEP: &str = "check:test";

/// One fixture project. The declared check looks for `needle` in `source`, so `good` passes it and
/// `bad` fails it.
struct Lang {
    name: &'static str,
    /// The files of the first commit besides the profile, `.gitignore` and `source`.
    files: &'static [(&'static str, &'static str)],
    /// What a project of the language usually ignores.
    gitignore: &'static str,
    source: &'static str,
    base: &'static str,
    good: &'static str,
    bad: &'static str,
    needle: &'static str,
    /// What the landing runs to install the root lockfile's dependencies, when there is one.
    install: Option<&'static str>,
}

const NODE: Lang = Lang {
    name: "node",
    files: &[
        (
            "package.json",
            "{\"name\": \"demo\", \"version\": \"1.0.0\", \"type\": \"module\"}\n",
        ),
        (
            "package-lock.json",
            "{\"name\": \"demo\", \"lockfileVersion\": 3, \"packages\": {}}\n",
        ),
    ],
    gitignore: "node_modules/\n",
    source: "src/add.js",
    base: "export function add(a, b) {\n  return a + b;\n}\n",
    good: "export function add(a, b) {\n  return a + b;\n}\n\nexport function double(a) {\n  return add(a, a);\n}\n",
    bad: "export function add(a, b) {\n  return a - b;\n}\n",
    needle: "return a + b;",
    install: Some("ci"),
};

const PYTHON: Lang = Lang {
    name: "python",
    files: &[(
        "pyproject.toml",
        "[project]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    )],
    gitignore: "__pycache__/\n",
    source: "app/calc.py",
    base: "def add(a, b):\n    return a + b\n",
    good: "def add(a, b):\n    return a + b\n\n\ndef double(a):\n    return add(a, a)\n",
    bad: "def add(a, b):\n    return a - b\n",
    needle: "return a + b",
    install: None,
};

const GO: Lang = Lang {
    name: "go",
    files: &[("go.mod", "module example.invalid/demo\n\ngo 1.22\n")],
    gitignore: "bin/\n",
    source: "calc.go",
    base: "package demo\n\nfunc Add(a, b int) int {\n\treturn a + b\n}\n",
    good: "package demo\n\nfunc Add(a, b int) int {\n\treturn a + b\n}\n\nfunc Double(a int) int {\n\treturn Add(a, a)\n}\n",
    bad: "package demo\n\nfunc Add(a, b int) int {\n\treturn a - b\n}\n",
    needle: "return a + b",
    install: None,
};

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// The profile as the interview writes it. `land_gate` is left at its default: a project with no
/// GitHub origin gets no answer from the gate and the landing runs its check here.
fn profile(lang: &Lang) -> String {
    let command = format!("git grep -n -F '{}' -- {}", lang.needle, lang.source);
    json!({
        "schema_version": 2, "project_id": "demo", "purpose": "A small library",
        "tools": [lang.name], "development_methods": ["TDD"], "hosts": ["claude"],
        "work_flow": {"flow": "next-flow", "integration_branch": "main"},
        "checks": [{"id": CHECK_ID, "command": command}],
    })
    .to_string()
}

/// The temporary project, HOME, git config, heavy-slot folder and tool stubs of one flow.
struct World {
    lang: &'static Lang,
    home: TempHome,
    project: PathBuf,
    /// The tip of `main` before the card.
    base: String,
}

/// What one `moai` run answered.
struct Answer {
    code: Option<i32>,
    json: Value,
    said: String,
}

impl World {
    /// `ignore_target` adds `target/` to the project's `.gitignore`: the folder `moai` writes its
    /// check and hand-in records in, which no Node, Python or Go project ignores on its own.
    fn new(lang: &'static Lang, ignore_target: bool) -> Self {
        let home = TempHome::new();
        let root = home.path().to_path_buf();
        put(
            &root.join(".gitconfig"),
            "[user]\n\tname = fixture\n\temail = fixture@example.invalid\n[gc]\n\tauto = 0\n[maintenance]\n\tauto = false\n",
        );
        // The default heavy-slot folder of a child whose HOME is this one.
        put(
            &root.join(".cache/moai/heavy-slots/limits.json"),
            r#"{"max":1,"min_free_gb":0,"max_swap_pct":100,"min_mem_free_pct":0}"#,
        );
        fs::create_dir_all(root.join("tmp")).unwrap();
        fs::create_dir_all(root.join("tools")).unwrap();
        let calls = root.join("tool-calls.log");
        for tool in ["node", "npm", "npx", "python", "python3", "pip", "go"] {
            common::write_executable(
                &root.join("tools").join(tool),
                &format!(
                    "#!/bin/sh\necho \"$0 $*\" >> '{}'\nexit 1\n",
                    calls.display()
                ),
            );
        }
        common::write_executable(
            &root.join("install-stub"),
            &format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\nexit 0\n",
                root.join("install.log").display()
            ),
        );

        let project = root.join("work").join("demo");
        fs::create_dir_all(&project).unwrap();
        let project = fs::canonicalize(project).unwrap();
        ledger::register(home.path(), "demo").unwrap();
        let mut world = World {
            lang,
            home,
            project,
            base: String::new(),
        };
        let dir = world.project.clone();
        world.git(&dir, &["init", "-q", "-b", "main"]);
        put(
            &moai_cli::state_root::path(&dir, "project.yaml"),
            &profile(lang),
        );
        for (rel, text) in lang.files {
            put(&dir.join(rel), text);
        }
        let target = if ignore_target { "target/\n" } else { "" };
        put(
            &dir.join(".gitignore"),
            &format!("{}{target}", lang.gitignore),
        );
        put(&dir.join(lang.source), lang.base);
        world.git(&dir, &["add", "-A"]);
        world.git(&dir, &["commit", "-q", "-m", "init"]);
        world.base = world.git(&dir, &["rev-parse", "HEAD"]);
        world
    }

    /// The head of every assertion message: the language and the flow step.
    fn at(&self, step: &str) -> String {
        format!("[{}] step `{step}`", self.lang.name)
    }

    /// The stubs first, then the system folders, so a language tool that is called is recorded.
    fn path_env(&self) -> String {
        common::git::path_env_with(&[&self.home.path().join("tools")])
    }

    fn git(&self, dir: &Path, args: &[&str]) -> String {
        let out = self
            .home
            .command_for("git", args)
            .env("PATH", self.path_env())
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .current_dir(dir)
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "{}: git {args:?}: {}",
            self.at("fixture git"),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `moai <args>` in `dir` as `session`. The HOME command clears the environment, so nothing of
    /// the caller (its session, its held heavy slot, its git settings) reaches the child. It keeps
    /// two debug switches on: the process table reads empty (the cleanup would otherwise run
    /// `lsof` over the whole machine) and the card limit ignores the machine's load.
    fn moai(&self, dir: &Path, session: &str, args: &[&str]) -> Answer {
        let mut cmd: Command = self.home.command(args);
        cmd.current_dir(dir)
            .env("PATH", self.path_env())
            .env("TMPDIR", self.home.path().join("tmp"))
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("CLAUDE_CODE_SESSION_ID", session)
            // Debug switch: the heavy slot reads these in place of this machine's disk and
            // memory, so a loaded machine cannot refuse the fixture's check.
            .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
            // The HOME command skips the wide check of a landing; this test runs the real one.
            .env_remove(common::LAND_GATE_SWITCH)
            // Debug switch: a landing installs the root lockfile's dependencies before its check.
            // The stub stands for the package manager, so none runs and nothing is downloaded.
            .env(
                "MOAI_TEST_LAND_INSTALL",
                self.home.path().join("install-stub"),
            );
        let out = cmd.output().expect("run moai");
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let said = format!(
            "moai {args:?} exit {:?}\nstdout: {stdout}\nstderr: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        Answer {
            code: out.status.code(),
            json: serde_json::from_str(stdout.lines().next().unwrap_or("")).unwrap_or(Value::Null),
            said,
        }
    }

    /// A `moai` run that must succeed; the answer's `result`.
    fn ok(&self, step: &str, dir: &Path, session: &str, args: &[&str]) -> Value {
        let a = self.moai(dir, session, args);
        assert!(
            a.code == Some(0) && a.json["ok"] == json!(true),
            "{}: {}",
            self.at(step),
            a.said
        );
        a.json["result"].clone()
    }

    /// A card with one criterion and a worktree made by `worktree-new`, taken by the lane.
    fn take_card(&self) -> (String, PathBuf) {
        let main = self.project.clone();
        let made = self.ok(
            "worktree-new",
            &main,
            LANE,
            &["worktree-new", WORKTREE, "--branch", BRANCH],
        );
        let wt = PathBuf::from(made["path"].as_str().unwrap_or_else(|| {
            panic!("{}: no path in {made}", self.at("worktree-new"));
        }));
        assert_eq!(
            wt,
            main.join(".claude/worktrees").join(WORKTREE),
            "{}: {made}",
            self.at("worktree-new")
        );
        let scope = self.lang.source;
        let added = self.ok(
            "card add",
            &main,
            LEADER,
            &[
                "card",
                "add",
                "--title",
                "add double",
                "--kind",
                "task",
                "--scope",
                scope,
                "--ac",
                "add still adds",
            ],
        );
        let card = added["name"]
            .as_str()
            .unwrap_or_else(|| panic!("{}: no name in {added}", self.at("card add")))
            .to_string();
        self.ok("card ready", &main, LEADER, &["card", "ready", &card]);
        self.ok(
            "card take",
            &wt,
            LANE,
            &[
                "card",
                "take",
                &card,
                "--worktree",
                wt.to_str().unwrap(),
                "--branch",
                BRANCH,
            ],
        );
        (card, wt)
    }

    /// Commits `text` as the source file in the card's worktree; returns the head.
    fn commit(&self, wt: &Path, text: &str) -> String {
        put(&wt.join(self.lang.source), text);
        self.git(wt, &["add", self.lang.source]);
        let message =
            format!("add double\n\nMoai-Session: {LANE}:0123456789ab\nMoai-Verified: none");
        self.git(wt, &["commit", "-q", "-m", &message]);
        self.git(wt, &["rev-parse", "HEAD"])
    }

    fn check(&self, wt: &Path, head: &str) -> Answer {
        let range = format!("{}..{head}", self.base);
        self.moai(wt, LANE, &["check", "affected", "--card", &range])
    }

    fn receipt(&self, wt: &Path, head: &str) -> String {
        let file = wt
            .join("target")
            .join(format!("check-affected-{}", &head[..12]))
            .join("summary.txt");
        fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("{}: {}: {e}", self.at("receipt"), file.display()))
    }

    fn mark_met(&self, wt: &Path, card: &str) {
        self.ok(
            "card criterion",
            wt,
            LANE,
            &[
                "card",
                "criterion",
                card,
                "1",
                "--generation",
                "1",
                "--met",
                "--evidence",
                "the declared check",
            ],
        );
    }

    fn card_state(&self, card: &str) -> Value {
        self.ok("card show", &self.project, LEADER, &["card", "show", card])
    }

    fn has_branch(&self) -> bool {
        let name = format!("refs/heads/{BRANCH}");
        !self.git(&self.project, &["for-each-ref", &name]).is_empty()
    }

    fn lists_worktree(&self, wt: &Path) -> bool {
        let line = format!("worktree {}", wt.display());
        self.git(&self.project, &["worktree", "list", "--porcelain"])
            .lines()
            .any(|l| l == line)
    }

    fn tip(&self) -> String {
        self.git(&self.project, &["rev-parse", "refs/heads/main"])
    }

    /// REQ-4: no language tool was called.
    fn assert_no_language_tool(&self) {
        let calls = fs::read_to_string(self.home.path().join("tool-calls.log")).unwrap_or_default();
        assert_eq!(calls, "", "{}", self.at("language tools"));
    }
}

/// Whether a summary line says that the declared check ran, exited 0 and the run passed.
fn passed_the_check(line: &str) -> bool {
    line.starts_with("check-affected ")
        && line.contains(" check=0 ")
        && line.ends_with(" result=PASS")
}

/// The whole flow of one card, from the profile to the cleanup after the landing.
fn whole_flow(lang: &'static Lang, ignore_target: bool) {
    let w = World::new(lang, ignore_target);
    let (card, wt) = w.take_card();
    let head = w.commit(&wt, lang.good);

    // The declared check, run by the card check.
    let a = w.check(&wt, &head);
    let step = w.at("check affected");
    assert_eq!(a.code, Some(0), "{step}: {}", a.said);
    let r = &a.json["result"];
    assert_eq!(r["result"], "PASS", "{step}: {r}");
    assert_eq!(r["stack"], "declared", "{step}: {r}");
    let ran = r["steps"]
        .as_array()
        .and_then(|s| s.iter().find(|s| s["label"] == CHECK_STEP))
        .unwrap_or_else(|| panic!("{step}: the declared check is no step of the run: {r}"));
    assert_eq!(ran["exit"], 0, "{step}: {r}");
    let log = fs::read_to_string(ran["log"].as_str().unwrap()).unwrap();
    assert!(
        log.contains(lang.source) && log.contains(lang.needle),
        "{step}: the step log does not hold the line the check reads: {log}"
    );
    let line = w.receipt(&wt, &head);
    assert!(
        passed_the_check(line.trim_end()),
        "{}: {line}",
        w.at("receipt")
    );

    // The hand-in: the READY note and the review.
    w.mark_met(&wt, &card);
    let s = w.ok(
        "card submit",
        &wt,
        LANE,
        &["card", "submit", &card, "--generation", "1"],
    );
    let step = w.at("card submit");
    assert_eq!(s["head"], json!(head), "{step}: {s}");
    assert_eq!(s["state"], "review", "{step}: {s}");
    assert_eq!(s["receipt"]["reused"], json!(true), "{step}: {s}");
    let shown = w.card_state(&card);
    let ready = format!("LANE-READY-INTEGRATION {card} head={head}");
    assert!(
        shown["notes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|n| n["body"].as_str().is_some_and(|b| b.starts_with(&ready))),
        "{step}: no READY note of the head: {shown}"
    );

    // The landing, on the card-set receipt, with its own run of the declared check.
    let l = w.ok(
        "card land",
        &w.project,
        LEADER,
        &["card", "land", &card, "--head", &head, "--by", "leader"],
    );
    let step = w.at("card land");
    assert_eq!(l["closed"], json!(true), "{step}: {l}");
    let run = &l["runs"][0];
    assert_eq!(run["exit"], 0, "{step}: {l}");
    assert_eq!(
        run["range"],
        json!(format!("{}..{head}", w.base)),
        "{step}: {l}"
    );
    // No GitHub origin: the gate gives no answer and the local check decides.
    assert_eq!(run["gate"]["outcome"], "unanswered", "{step}: {l}");
    // The landing ran in the primary checkout and names its log from there.
    let log = fs::read_to_string(w.project.join(run["log"].as_str().unwrap()))
        .unwrap_or_else(|e| panic!("{step}: the run's log cannot be read ({e}): {l}"));
    assert!(
        log.lines()
            .any(|line| line.contains(&format!(" head={} ", &head[..12])) && passed_the_check(line)),
        "{step}: the landing's log shows no passed run of the declared check: {log}"
    );
    assert_eq!(w.tip(), head, "{}: {l}", w.at("integration branch"));
    assert_eq!(
        fs::read_to_string(w.project.join(lang.source)).unwrap(),
        lang.good,
        "{}: the checkout of the branch did not follow: {l}",
        w.at("integration branch")
    );
    let installed = fs::read_to_string(w.home.path().join("install.log")).unwrap_or_default();
    assert_eq!(
        installed,
        lang.install.map(|a| format!("{a}\n")).unwrap_or_default(),
        "{}: {l}",
        w.at("dependency install of the landing")
    );
    let shown = w.card_state(&card);
    assert_eq!(shown["state"], "done", "{step}: {shown}");

    // The cleanup of the card's worktree and branch.
    let step = w.at("cleanup");
    let tree = &l["cleanup"]["worktrees"][0];
    if ignore_target {
        assert_eq!(tree["status"], "removed", "{step}: {l}");
        assert!(!wt.exists(), "{step}: the folder is still there: {l}");
        assert!(!w.lists_worktree(&wt), "{step}: git still lists it: {l}");
        assert!(!w.has_branch(), "{step}: the branch is still there: {l}");
    } else {
        // Today's behaviour, not the wanted one: the cleanup reads `moai`'s own `target/`
        // records as files that keep the worktree, so the worktree and the branch stay.
        assert_eq!(tree["status"], "not_acted", "{step}: {l}");
        assert_eq!(
            tree["reasons"],
            json!(["untracked_files", "ignored_files_outside_build_output"]),
            "{step}: {l}"
        );
        let records = ["check-affected", "submit"].map(|k| format!("target/{k}-{}", &head[..12]));
        assert_eq!(tree["kept_files"], json!(records), "{step}: {l}");
        assert!(wt.is_dir() && w.lists_worktree(&wt), "{step}: {l}");
        assert!(w.has_branch(), "{step}: {l}");
    }

    w.assert_no_language_tool();
    // The checks took their slot in the temporary HOME, not in the machine's folder.
    assert!(
        fs::read_dir(w.home.path().join(".cache/moai/heavy-slots"))
            .unwrap()
            .count()
            > 1,
        "{}: no slot file in the temporary folder",
        w.at("heavy slot")
    );
}

#[test]
fn a_node_card_goes_from_worktree_to_cleanup() {
    whole_flow(&NODE, true);
}

#[test]
fn a_python_card_goes_from_worktree_to_cleanup() {
    whole_flow(&PYTHON, true);
}

#[test]
fn a_go_card_goes_from_worktree_to_cleanup() {
    whole_flow(&GO, true);
}

/// The step that does not work today for a non-Rust project: `cleanup`. A Rust project ignores
/// `target/`; a Node, Python or Go project does not, and no step of the flow adds the rule. The
/// card still lands, but its worktree and branch are kept. Card C-759 (the project declares which
/// folders may be removed) owns this. When the cleanup is fixed this test fails and `whole_flow`
/// takes the `true` arm for such a project too.
#[test]
fn cleanup_today_keeps_the_worktree_of_a_project_that_does_not_ignore_target() {
    for lang in [&NODE, &PYTHON, &GO] {
        whole_flow(lang, false);
    }
}

/// A head that fails its declared check does not land: the card check fails, the hand-in refuses,
/// and a landing refuses both without a verdict and with a reviewer's PASS that claims the check
/// passed, because the landing runs the check itself.
#[test]
fn a_head_that_fails_the_declared_check_does_not_land() {
    for lang in [&NODE, &PYTHON, &GO] {
        // `target/` ignored: a worktree that stays is not one the cleanup would keep anyway.
        let w = World::new(lang, true);
        let (card, wt) = w.take_card();
        let head = w.commit(&wt, lang.bad);

        let a = w.check(&wt, &head);
        let step = w.at("check affected");
        assert_eq!(a.code, Some(1), "{step}: {}", a.said);
        assert_eq!(a.json["result"]["result"], "FAIL", "{step}: {}", a.said);
        let line = w.receipt(&wt, &head);
        assert!(
            line.trim_end().ends_with(" result=FAIL") && line.contains(" check=1 "),
            "{step}: {line}"
        );

        w.mark_met(&wt, &card);
        let a = w.moai(&wt, LANE, &["card", "submit", &card, "--generation", "1"]);
        let step = w.at("card submit");
        assert_ne!(a.code, Some(0), "{step}: {}", a.said);
        assert!(
            a.said.contains("did not end in result=PASS"),
            "{step}: {}",
            a.said
        );

        // A lane that sends the card to review by hand all the same.
        w.ok(
            "card review",
            &wt,
            LANE,
            &["card", "review", &card, "--generation", "1"],
        );
        let land = ["card", "land", &card, "--head", &head, "--by", "leader"];
        let a = w.moai(&w.project, LEADER, &land);
        let step = w.at("card land without a verdict");
        assert_ne!(a.code, Some(0), "{step}: {}", a.said);
        assert!(a.said.contains("no_pass"), "{step}: {}", a.said);

        w.ok(
            "card verdict",
            &w.project,
            AUDITOR,
            &[
                "card",
                "verdict",
                &card,
                "--head",
                &head,
                "--base",
                &w.base,
                "--verdict",
                "pass",
                "--tier",
                "1",
                "--evidence",
                "a review that claims the check passed",
                "--receipt-head",
                &head,
                "--receipt-step",
                "test=0",
            ],
        );
        let a = w.moai(&w.project, LEADER, &land);
        let step = w.at("card land with a claimed PASS");
        assert_ne!(a.code, Some(0), "{step}: {}", a.said);
        assert!(
            a.said.contains("check_failed: the wide check exited 1"),
            "{step}: {}",
            a.said
        );

        let step = w.at("nothing landed");
        assert_eq!(w.tip(), w.base, "{step}: the branch moved");
        let shown = w.card_state(&card);
        assert_ne!(shown["state"], "done", "{step}: {shown}");
        assert!(wt.is_dir() && w.lists_worktree(&wt), "{step}");
        assert!(w.has_branch(), "{step}");
        w.assert_no_language_tool();
    }
}
