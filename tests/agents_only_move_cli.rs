//! SPEC-20261201-agents-only-move: the pick `move` carries the text of `AGENTS.md` and
//! `AGENTS.local.md` into the CLAUDE files and removes the import lines that point at them, and
//! the local rules folder is left alone. The test names start with `path_` (AC-1), `refuse_`
//! (AC-2), `originals_` (AC-3), `revert_` (AC-4), `preview_` (AC-5), `go_move_` (AC-6),
//! `go_step_` (AC-7), `go_originals_` (AC-8) and `go_hunk_` (AC-9): the verify commands of the
//! SPEC filter on those prefixes.
//!
//! Every case runs the built binary in a temporary git repository with an empty temporary HOME.

#![cfg(unix)]

mod common;
use common::git::git_ok;
use common::CleanEnv;
use moai_cli::agents::AGENTS_SECTION;
use moai_cli::agents_local_merge::{
    BEGIN as LOCAL_BEGIN, END as LOCAL_END, GUIDANCE_BEGIN, GUIDANCE_END,
};
use moai_cli::state_root::{marker_bytes, GO_BACKUP, MOAI_DIR, RUST_MARKER};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

const REF: &str = "fixture-approved";
const PLACEHOLDER: &str = "<permission-reference>";
const AGENTS: &str = "# Team rules\n\nWrite tests first.\n";
const LOCAL: &str = "My own notes\nPrefer tabs.\n";
const RULE: &str = "A local rule file the user keeps.\n";
const CLAUDE_FILES: [&str; 3] = ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"];
const MOVE: &str = "move";
const LEAVE: &str = "leave";
const REMOVE: &str = "remove-originals";
/// How a refusal on a Go-generation file names the step that decides about that file.
const HELD: &str = "claude-md step";
/// Two Go curator marker lines: the first proof of a Go-generation `CLAUDE.md`.
const MARKERS: &str = "<!-- moai:learned-start -->\n<!-- moai:learned-end -->\n";

/// How a fixture's `CLAUDE.md` is proven to be a Go-generation file.
#[derive(Clone, Copy, Debug)]
enum Proof {
    Marker,
    Manifest,
}

const PROOFS: [Proof; 2] = [Proof::Marker, Proof::Manifest];

impl Proof {
    /// The word the `claude-md` preview uses for this proof.
    fn word(self) -> &'static str {
        match self {
            Proof::Marker => "marker",
            Proof::Manifest => "manifest",
        }
    }
}

struct Fx {
    _tmp: TempDir,
    base: PathBuf,
    root: PathBuf,
    home: PathBuf,
}

impl Fx {
    /// A git repository with nothing in it.
    fn bare() -> Fx {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (root, home) = (base.join("project"), base.join("home"));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&home).unwrap();
        git_ok(&root, &["init", "-q", "-b", "main"]);
        Fx {
            _tmp: tmp,
            base,
            root,
            home,
        }
    }

    /// A project that is no Go generation: the files, then a settled profile and generation,
    /// then one local rule file.
    fn new(files: &[(&str, &str)]) -> Fx {
        let fx = Fx::bare();
        for (rel, body) in files {
            fx.write(rel, body);
        }
        fx.ready();
        fx.write(&fx.rule_rel(), RULE);
        fx
    }

    /// A project whose root `CLAUDE.md` is a Go-generation file by `proof`. `claude` is its text
    /// (the marker proof adds the two marker lines after it). No generation has run, so a
    /// generation writer that ran later would create files. `.gitignore` already holds every
    /// line a merge or an apply would add.
    fn go(proof: Proof, claude: &str, agents: &str, local: &str) -> Fx {
        let fx = Fx::bare();
        fx.write(
            &format!("{MOAI_DIR}/{RUST_MARKER}"),
            marker_bytes("fixture", &[]),
        );
        let profile = json!({
            "schema_version": 2, "project_id": "zq-demo", "purpose": "zq purpose",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        });
        fx.write(&format!("{MOAI_DIR}/project.yaml"), profile.to_string());
        let state = moai_cli::state_root::dir(&fx.root);
        fx.write(
            ".gitignore",
            format!("AGENTS.local.md\nCLAUDE.local.md\n{state}/backups/\n{state}/receipts/\n"),
        );
        for name in ["user.yaml", "language.yaml"] {
            fx.write(&format!("{state}/config/sections/{name}"), "zq: 1\n");
        }
        match proof {
            Proof::Marker => fx.write("CLAUDE.md", format!("{claude}{MARKERS}")),
            Proof::Manifest => {
                // The Go template is the first version in git and the one the manifest records.
                let template = go_body("");
                let hash = moai_cli::digest(template.as_bytes());
                let manifest = json!({
                    "version": "v3.2.1-rc.6", "deployed_at": "2026-11-01T00:00:00Z",
                    "files": {"CLAUDE.md": {
                        "provenance": "template_managed", "template_hash": hash,
                        "deployed_hash": hash, "current_hash": hash,
                    }},
                });
                fx.write(&format!("{GO_BACKUP}/manifest.json"), manifest.to_string());
                fx.write("CLAUDE.md", template);
                git_ok(&fx.root, &["add", "-f", "--", "CLAUDE.md"]);
                git_ok(
                    &fx.root,
                    &[
                        "-c",
                        "user.name=fixture",
                        "-c",
                        "user.email=fixture@example.invalid",
                        "-c",
                        "commit.gpgsign=false",
                        "commit",
                        "-q",
                        "-m",
                        "fixture",
                    ],
                );
                fx.write("CLAUDE.md", claude);
            }
        }
        fx.write("AGENTS.md", agents);
        fx.write("AGENTS.local.md", local);
        fx.write(&fx.rule_rel(), RULE);
        fx
    }

    fn p(&self) -> &str {
        self.root.to_str().unwrap()
    }

    fn state(&self) -> &'static str {
        moai_cli::state_root::dir(&self.root)
    }

    fn rule_rel(&self) -> String {
        format!("{}/docs/local-rules/a.md", self.state())
    }

    fn write(&self, rel: &str, body: impl AsRef<[u8]>) {
        let path = self.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn append(&self, rel: &str, more: &str) {
        let held = self.opt(rel).unwrap_or_default();
        self.write(rel, format!("{held}{more}"));
    }

    /// The text of a file of the project, `None` when there is none.
    fn opt(&self, rel: &str) -> Option<String> {
        fs::read_to_string(self.root.join(rel)).ok()
    }

    fn read(&self, rel: &str) -> String {
        self.opt(rel).unwrap_or_else(|| panic!("no file {rel}"))
    }

    /// Puts a link to `target` at `rel`, replacing the file that is there.
    fn link(&self, rel: &str, target: &Path) {
        let path = self.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        if fs::symlink_metadata(&path).is_ok() {
            fs::remove_file(&path).unwrap();
        }
        symlink(target, path).unwrap();
    }

    fn chmod(&self, rel: &str, mode: u32) {
        fs::set_permissions(self.root.join(rel), fs::Permissions::from_mode(mode)).unwrap();
    }

    /// The project without `.git`, by path. `all` includes the folders and the receipt store (a
    /// refusal writes nothing at all); without it only files and links outside the receipt store
    /// are listed (a revert keeps its receipts).
    fn tree(&self, all: bool) -> BTreeMap<String, Vec<u8>> {
        let receipts = format!("{}/receipts", self.state());
        let mut out = BTreeMap::new();
        let mut folders = vec![self.root.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                let rel = path.strip_prefix(&self.root).unwrap().to_str().unwrap();
                if rel == ".git" || (!all && rel == receipts) {
                    continue;
                }
                let meta = fs::symlink_metadata(&path).unwrap();
                if meta.file_type().is_symlink() {
                    let target = fs::read_link(&path).unwrap();
                    out.insert(
                        rel.to_string(),
                        format!("link:{}", target.display()).into_bytes(),
                    );
                } else if meta.is_dir() {
                    if all {
                        out.insert(format!("{rel}/"), Vec::new());
                    }
                    folders.push(path);
                } else {
                    out.insert(rel.to_string(), fs::read(&path).unwrap());
                }
            }
        }
        out
    }

    /// Every file of the receipt store with its bytes and unix mode.
    fn receipt_files(&self) -> Vec<(PathBuf, Vec<u8>, u32)> {
        let mut out = Vec::new();
        let mut folders = vec![self.root.join(self.state()).join("receipts")];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                let meta = fs::symlink_metadata(&path).unwrap();
                if meta.is_dir() {
                    folders.push(path);
                } else {
                    let bytes = fs::read(&path).unwrap();
                    out.push((path, bytes, meta.permissions().mode() & 0o777));
                }
            }
        }
        out
    }

    /// The envelope of one run; the child's HOME is this fixture's.
    fn exec(&self, args: &[&str], stdin: &[u8]) -> Value {
        let mut child = Command::new(common::MOAI_BIN)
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

    /// A fixture command that must succeed; its `result`.
    fn call(&self, args: &[&str], stdin: &[u8]) -> Value {
        let v = self.exec(args, stdin);
        assert_eq!(v["ok"], json!(true), "fixture command {args:?}: {v}");
        v["result"].clone()
    }

    /// Applies a project profile and runs the generation step when it has a write.
    fn ready(&self) {
        let detect = self.call(&["project-detect", self.p()], b"");
        let profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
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
        let generation = self.step("generation");
        if generation["state"] == "ready" {
            let argv: Vec<&str> = generation["apply"]["argv"]
                .as_array()
                .unwrap()
                .iter()
                .skip(1)
                .map(|w| w.as_str().unwrap())
                .map(|w| if w == PLACEHOLDER { REF } else { w })
                .collect();
            self.call(
                &argv,
                &serde_json::to_vec(&generation["apply"]["stdin"]).unwrap(),
            );
        }
    }

    /// One step of a fresh update preview.
    fn step(&self, name: &str) -> Value {
        let plan = self.call(&["project-update-plan", self.p()], b"");
        plan["phases"]
            .as_array()
            .unwrap_or_else(|| panic!("no phases: {plan}"))
            .iter()
            .flat_map(|p| p["steps"].as_array().into_iter().flatten())
            .find(|s| s["step"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("no step {name}: {plan}"))
    }

    /// `agents-merge-plan --pick <pick>`: the whole envelope.
    fn pick_plan(&self, pick: &str) -> Value {
        self.exec(&["agents-merge-plan", self.p(), "--pick", pick], b"")
    }

    fn pick_apply(&self, pick: &str, digest: &str, permission: &str) -> Value {
        self.exec(
            &[
                "agents-merge-apply",
                self.p(),
                "--pick",
                pick,
                "--plan-digest",
                digest,
                "--permission-reference",
                permission,
            ],
            b"",
        )
    }

    /// The plain personal-file merge, which must write.
    fn merge_personal(&self) {
        let plan = self.call(&["agents-merge-plan", self.p()], b"");
        let digest = plan["plan_digest"].as_str().unwrap();
        let out = self.call(
            &[
                "agents-merge-apply",
                self.p(),
                "--plan-digest",
                digest,
                "--permission-reference",
                REF,
            ],
            b"",
        );
        assert_eq!(out["state"], "applied", "fixture merge: {out}");
    }

    fn revert(&self, receipt: &str) -> Value {
        self.exec(
            &[
                "agents-merge-revert",
                self.p(),
                "--receipt",
                receipt,
                "--permission-reference",
                REF,
            ],
            b"",
        )
    }

    /// The pick's preview must be ready; its digest.
    #[track_caller]
    fn ready_digest(&self, case: &str, pick: &str) -> String {
        let plan = self.pick_plan(pick);
        assert_eq!(
            plan["result"]["state"], "ready",
            "[{case}] the pick {pick} is not ready: {plan}"
        );
        plan["result"]["plan_digest"].as_str().unwrap().to_string()
    }

    /// Previews and applies the pick, which must write; the receipt id.
    #[track_caller]
    fn applied(&self, case: &str, pick: &str) -> String {
        let digest = self.ready_digest(case, pick);
        let out = self.pick_apply(pick, &digest, REF);
        assert_eq!(out["ok"], json!(true), "[{case}] {pick}: {out}");
        assert_eq!(out["result"]["state"], "applied", "[{case}] {pick}: {out}");
        out["result"]["receipt"].as_str().unwrap().to_string()
    }

    /// Reverts the receipt, which must put everything back.
    #[track_caller]
    fn reverted(&self, case: &str, receipt: &str) {
        let out = self.revert(receipt);
        assert_eq!(out["ok"], json!(true), "[{case}] revert: {out}");
        assert_eq!(out["result"]["state"], "reverted", "[{case}] revert: {out}");
        assert_eq!(out["result"]["kept"], json!([]), "[{case}] revert: {out}");
    }

    /// The preview of `move` is blocked, names one of `files` (and the line, when given), its
    /// apply is refused and names the file too, and nothing at all is written.
    #[track_caller]
    fn move_is_blocked(&self, case: &str, files: &[&str], line: Option<usize>) {
        let before = self.tree(true);
        let plan = self.pick_plan(MOVE);
        assert_eq!(
            plan["result"]["state"], "blocked",
            "[{case}] move is not blocked: {plan}"
        );
        let said = format!("{} {}", plan["result"]["reason"], plan["result"]["blocked"]);
        assert!(
            files.iter().any(|f| said.contains(f)),
            "[{case}] none of {files:?} is named: {said}"
        );
        if let Some(line) = line {
            assert!(
                self.names_number(&said, line),
                "[{case}] line {line} is not named: {said}"
            );
        }
        let digest = plan["result"]["plan_digest"].as_str().unwrap();
        let out = self.pick_apply(MOVE, digest, REF);
        assert_eq!(out["ok"], json!(false), "[{case}] apply: {out}");
        assert!(
            files.iter().any(|f| out.to_string().contains(f)),
            "[{case}] the refusal names none of {files:?}: {out}"
        );
        assert_eq!(
            self.tree(true),
            before,
            "[{case}] a refused move wrote something"
        );
    }

    /// Whether `number` stands as a word of its own in `text`, the project path aside.
    fn names_number(&self, text: &str, number: usize) -> bool {
        let number = number.to_string();
        text.replace(self.p(), "")
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word == number)
    }

    /// The `claude-md` step asks, with both choices, and still proves the Go file by `proof`.
    #[track_caller]
    fn asks_replace_or_leave(&self, case: &str, proof: Proof) {
        let step = self.step("claude-md");
        assert_eq!(step["state"], "needs_decision", "[{case}] {step}");
        assert_eq!(
            step["preview"]["go_claude_md"],
            proof.word(),
            "[{case}] {step}"
        );
        let ids = choice_ids(&step);
        for id in ["replace", LEAVE] {
            assert!(
                ids.iter().any(|i| i == id),
                "[{case}] no choice {id}: {step}"
            );
        }
    }
}

fn choice_ids(step: &Value) -> Vec<String> {
    step["preview"]["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect()
}

/// A Go template that imports two settings files, followed by `extra`.
fn go_body(extra: &str) -> String {
    format!(
        "# zq-go template\n\n@{MOAI_DIR}/config/sections/user.yaml\n\
         @{MOAI_DIR}/config/sections/language.yaml\n{extra}"
    )
}

/// `line` at line number `number` of a file, filler lines before it.
fn at_line(number: usize, line: &str) -> String {
    format!("{}{line}\n", "filler\n".repeat(number - 1))
}

fn hex(bytes: &[u8]) -> String {
    moai_cli::digest(bytes)
        .trim_start_matches("sha256:")
        .to_string()
}

/// The block a merge writes for the text of `AGENTS.md`.
fn team_block(text: &str) -> String {
    format!(
        "{GUIDANCE_BEGIN}{} -->\n{text}{GUIDANCE_END}\n",
        hex(text.as_bytes())
    )
}

/// The block a merge writes for the text of `AGENTS.local.md`.
fn personal_block(text: &str) -> String {
    format!(
        "{LOCAL_BEGIN}{} -->\n{text}{LOCAL_END}\n",
        hex(text.as_bytes())
    )
}

fn managed_begin() -> String {
    format!("<!-- moai:managed:begin id={AGENTS_SECTION} -->")
}

fn managed_end() -> String {
    format!("<!-- moai:managed:end id={AGENTS_SECTION} -->")
}

/// `text` without each of `lines`, every one of which it must hold (a fixture check).
fn without(text: &str, lines: &[&str]) -> String {
    lines.iter().fold(text.to_string(), |held, line| {
        assert!(held.contains(line), "fixture: no {line:?} in {held:?}");
        held.replacen(line, "", 1)
    })
}

/// `after` keeps every byte of `kept` and adds only `block` at the end. With `managed`, the
/// managed section the move writes into a file that had none may stand before the block.
#[track_caller]
fn assert_added(case: &str, after: &str, kept: &str, block: &str, managed: bool) {
    assert!(
        after.starts_with(kept),
        "[{case}] bytes are lost or an import line stays: {after:?} / {kept:?}"
    );
    let mut added = after[kept.len()..].trim_start_matches('\n');
    if managed && !kept.contains(&managed_begin()) && added.starts_with(&managed_begin()) {
        let end = managed_end();
        let at = added
            .find(&end)
            .unwrap_or_else(|| panic!("[{case}] no end of the managed section: {after:?}"));
        added = added[at + end.len()..].trim_start_matches('\n');
    }
    assert_eq!(added, block, "[{case}] {after:?}");
}

/// A project whose three CLAUDE files each hold import lines of the originals.
fn three_importers() -> Fx {
    Fx::new(&[
        (
            "CLAUDE.md",
            "# Project\n\n@AGENTS.md\n@AGENTS.local.md\nAfter.\n",
        ),
        (".claude/CLAUDE.md", "# Dot\n@../AGENTS.md\nAfter.\n"),
        ("CLAUDE.local.md", "Mine\n@AGENTS.local.md\nAfter.\n"),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", LOCAL),
    ])
}

/// A project that imports one original from `CLAUDE.md` and one from `.claude/CLAUDE.md`.
fn two_importers() -> Fx {
    Fx::new(&[
        ("CLAUDE.md", "# Project\n\n@AGENTS.local.md\n"),
        (".claude/CLAUDE.md", "# Dot\n\n@../AGENTS.md\n"),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", LOCAL),
    ])
}

// --- AC-1: the path ------------------------------------------------------------------------------

#[test]
fn path_move_copies_both_texts_and_removes_only_the_import_lines() {
    struct Case {
        name: &'static str,
        files: &'static [(&'static str, &'static str)],
        /// The CLAUDE file and the whole lines `move` takes out of it.
        removed: (&'static str, &'static [&'static str]),
    }
    let cases = [
        Case {
            name: "both imports, one as a list item",
            files: &[
                (
                    "CLAUDE.md",
                    "# Project\n\nUse tabs.\n- @AGENTS.md\nBetween.\n@./AGENTS.local.md\n\n\
                     Last line.\n",
                ),
                ("AGENTS.md", AGENTS),
                ("AGENTS.local.md", LOCAL),
            ],
            removed: ("CLAUDE.md", &["- @AGENTS.md\n", "@./AGENTS.local.md\n"]),
        },
        Case {
            name: "only the personal import",
            files: &[
                ("CLAUDE.md", "# Project\n\n@AGENTS.local.md\n\nAfter.\n"),
                ("AGENTS.md", AGENTS),
                ("AGENTS.local.md", LOCAL),
            ],
            removed: ("CLAUDE.md", &["@AGENTS.local.md\n"]),
        },
        Case {
            name: "a relative import in .claude/CLAUDE.md",
            files: &[
                (".claude/CLAUDE.md", "# Project\n\n@../AGENTS.md\nAfter.\n"),
                ("AGENTS.md", AGENTS),
            ],
            removed: (".claude/CLAUDE.md", &["@../AGENTS.md\n"]),
        },
    ];
    for case in cases {
        let name = case.name;
        let fx = Fx::new(case.files);
        let has_local = fx.opt("AGENTS.local.md").is_some();
        let before: Vec<Option<String>> = CLAUDE_FILES.iter().map(|f| fx.opt(f)).collect();
        fx.applied(name, MOVE);
        for (rel, held) in CLAUDE_FILES.iter().zip(before) {
            let added = match *rel {
                "CLAUDE.md" => team_block(AGENTS),
                "CLAUDE.local.md" if has_local => personal_block(LOCAL),
                _ => String::new(),
            };
            let existed = held.is_some();
            let mut kept = held.unwrap_or_default();
            if *rel == case.removed.0 {
                kept = without(&kept, case.removed.1);
            }
            if !existed && added.is_empty() {
                assert_eq!(fx.opt(rel), None, "[{name}] {rel} was created");
                continue;
            }
            let after = fx.read(rel);
            if existed {
                // Every other byte stays; what is new stands at the end.
                let case = format!("{name}: {rel}");
                assert_added(&case, &after, &kept, &added, *rel == "CLAUDE.md");
            } else {
                assert!(after.ends_with(&added), "[{name}] {rel}: {after:?}");
            }
        }
        // Each text stands once in the CLAUDE files.
        let all: String = CLAUDE_FILES.iter().filter_map(|f| fx.opt(f)).collect();
        assert_eq!(
            all.matches("Write tests first.").count(),
            1,
            "[{name}] {all}"
        );
        assert_eq!(
            all.matches("Prefer tabs.").count(),
            usize::from(has_local),
            "[{name}] {all}"
        );
        for (rel, body) in case.files {
            if rel.starts_with("AGENTS") {
                assert_eq!(fx.read(rel), *body, "[{name}] {rel} changed");
            }
        }
        assert_eq!(fx.read(&fx.rule_rel()), RULE, "[{name}] local rules");
    }
}

#[test]
fn path_move_does_not_copy_a_text_its_claude_file_already_holds() {
    // Both texts pasted by hand: the two import lines go and nothing is added.
    let name = "pasted by hand";
    let fx = Fx::new(&[
        (
            "CLAUDE.md",
            "# Project\n\n# Team rules\n\nWrite tests first.\n\n@AGENTS.md\n@AGENTS.local.md\n\
             After.\n",
        ),
        (
            "CLAUDE.local.md",
            "Mine.\n\nMy own notes\nPrefer tabs.\nMore.\n",
        ),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", LOCAL),
    ]);
    let (shared, personal) = (fx.read("CLAUDE.md"), fx.read("CLAUDE.local.md"));
    fx.applied(name, MOVE);
    let kept = without(&shared, &["@AGENTS.md\n@AGENTS.local.md\n"]);
    assert_added(name, &fx.read("CLAUDE.md"), &kept, "", true);
    assert_eq!(fx.read("CLAUDE.local.md"), personal, "[{name}]");

    // The personal text merged earlier by the plain merge: it is not merged a second time.
    let name = "merged earlier";
    let fx = Fx::new(&[
        (
            "CLAUDE.md",
            "# Project\n\n@AGENTS.local.md\n@AGENTS.md\nAfter.\n",
        ),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", LOCAL),
    ]);
    fx.merge_personal();
    let (shared, personal) = (fx.read("CLAUDE.md"), fx.read("CLAUDE.local.md"));
    fx.applied(name, MOVE);
    assert_eq!(fx.read("CLAUDE.local.md"), personal, "[{name}]");
    let kept = without(&shared, &["@AGENTS.local.md\n@AGENTS.md\n"]);
    assert_added(
        name,
        &fx.read("CLAUDE.md"),
        &kept,
        &team_block(AGENTS),
        true,
    );
}

// --- AC-2: what is refused -----------------------------------------------------------------------

#[test]
fn refuse_an_import_that_shares_its_line_but_not_one_in_code() {
    const LINE: usize = 171;
    for (name, file, line) in [
        (
            "inside a sentence",
            "CLAUDE.md",
            "Read @AGENTS.md before you start.",
        ),
        (
            "text after it",
            "CLAUDE.local.md",
            "@AGENTS.local.md is mine.",
        ),
        (
            "a list item with text",
            ".claude/CLAUDE.md",
            "- Rules: @../AGENTS.md",
        ),
        // `<root>` stands for the project's absolute path.
        ("an absolute path", "CLAUDE.md", "@<root>/AGENTS.md"),
    ] {
        let fx = Fx::bare();
        fx.write("AGENTS.md", AGENTS);
        fx.write("AGENTS.local.md", LOCAL);
        fx.write(file, at_line(LINE, &line.replace("<root>", fx.p())));
        fx.ready();
        fx.write(&fx.rule_rel(), RULE);
        fx.move_is_blocked(name, &[file], Some(LINE));
    }

    // The same words in code spans and fences are no imports: they stay, byte for byte, and
    // only the real import line goes.
    let name = "words in code";
    let fx = Fx::new(&[
        (
            "CLAUDE.md",
            "# Project\n\nSay `see @AGENTS.md now` or ``@AGENTS.local.md``.\n```\n@AGENTS.md\n\
             ```\n~~~text\nRead @AGENTS.local.md here\n~~~\n@AGENTS.local.md\n",
        ),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", LOCAL),
    ]);
    let before = fx.read("CLAUDE.md");
    let kept = before.replacen("~~~\n@AGENTS.local.md\n", "~~~\n", 1);
    assert_ne!(kept, before, "fixture: no real import line in {before:?}");
    fx.applied(name, MOVE);
    assert_added(
        name,
        &fx.read("CLAUDE.md"),
        &kept,
        &team_block(AGENTS),
        true,
    );
}

#[test]
fn refuse_a_text_the_move_cannot_carry_whole() {
    const LINE: usize = 171;
    // An original that imports an original would carry that import into the CLAUDE file.
    let nested = at_line(LINE, "@AGENTS.local.md");
    let fx = Fx::new(&[
        ("CLAUDE.md", "# Project\n\n@AGENTS.md\n"),
        ("AGENTS.md", &nested),
        ("AGENTS.local.md", LOCAL),
    ]);
    fx.move_is_blocked("AGENTS.md imports", &["AGENTS.md"], Some(LINE));
    let nested = at_line(LINE, "Also read @AGENTS.md");
    let fx = Fx::new(&[
        ("CLAUDE.md", "# Project\n\n@AGENTS.local.md\n"),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", &nested),
    ]);
    fx.move_is_blocked("AGENTS.local.md imports", &["AGENTS.local.md"], Some(LINE));

    // A merged block that is stale or was edited by hand.
    for (name, rel, from, to) in [
        (
            "a stale personal block",
            "AGENTS.local.md",
            "Prefer tabs.",
            "Prefer spaces.",
        ),
        (
            "an edited personal block",
            "CLAUDE.local.md",
            "Prefer tabs.",
            "Prefer spaces.",
        ),
    ] {
        let fx = Fx::new(&[
            ("CLAUDE.md", "# Project\n\n@AGENTS.md\n@AGENTS.local.md\n"),
            ("AGENTS.md", AGENTS),
            ("AGENTS.local.md", LOCAL),
        ]);
        fx.merge_personal();
        let held = fx.read(rel);
        assert!(held.contains(from), "fixture: {held:?}");
        fx.write(rel, held.replace(from, to));
        fx.move_is_blocked(name, &["CLAUDE.local.md", "AGENTS.local.md"], None);
    }
    let claude = format!(
        "# Project\n\n{}\n@AGENTS.md\n",
        team_block("# Team rules\n\nAn older rule.\n")
    );
    let fx = Fx::new(&[("CLAUDE.md", &claude), ("AGENTS.md", AGENTS)]);
    fx.move_is_blocked("a stale team block", &["CLAUDE.md", "AGENTS.md"], None);
}

#[test]
fn refuse_a_stale_digest_or_a_failed_removal_leaving_every_byte() {
    // A file changed after the preview, also one that only loses its import line.
    for changed in [".claude/CLAUDE.md", "CLAUDE.md", "AGENTS.local.md"] {
        let fx = two_importers();
        let digest = fx.ready_digest(changed, MOVE);
        fx.append(changed, "Changed since.\n");
        let before = fx.tree(true);
        let out = fx.pick_apply(MOVE, &digest, REF);
        assert_eq!(out["ok"], json!(false), "[{changed}] {out}");
        assert_eq!(
            fx.tree(true),
            before,
            "[{changed}] a stale apply wrote something"
        );
    }

    // The folder of the second importing file takes no write: what was written before the
    // failure goes back.
    let fx = two_importers();
    let digest = fx.ready_digest("a failed write", MOVE);
    let before = fx.tree(false);
    fx.chmod(".claude", 0o500);
    let out = fx.pick_apply(MOVE, &digest, REF);
    fx.chmod(".claude", 0o755);
    assert_eq!(out["ok"], json!(false), "[a failed write] {out}");
    assert!(
        out.to_string().contains(".claude/CLAUDE.md"),
        "[a failed write] {out}"
    );
    assert_eq!(fx.tree(false), before, "[a failed write] a byte changed");
}

#[test]
fn refuse_links_without_following_them() {
    const OUTSIDE: &str = "zq-outside";
    // A CLAUDE file that is a link out of the project: neither read nor written through.
    for (rel, import) in [
        ("CLAUDE.md", "@AGENTS.md"),
        (".claude/CLAUDE.md", "@../AGENTS.md"),
        ("CLAUDE.local.md", "@AGENTS.local.md"),
    ] {
        let fx = Fx::new(&[
            ("CLAUDE.md", "# Project\n\n@AGENTS.local.md\n"),
            ("AGENTS.md", AGENTS),
            ("AGENTS.local.md", LOCAL),
        ]);
        let outside = fx.base.join("outside.md");
        let held = format!("{OUTSIDE}\n{import}\n");
        fs::write(&outside, &held).unwrap();
        fx.link(rel, &outside);
        let before = fx.tree(true);
        let plan = fx.pick_plan(MOVE);
        assert!(!plan.to_string().contains(OUTSIDE), "[{rel}] {plan}");
        let digest = plan["result"]["plan_digest"].as_str().unwrap_or("sha256:0");
        let out = fx.pick_apply(MOVE, digest, REF);
        assert!(!out.to_string().contains(OUTSIDE), "[{rel}] {out}");
        assert_eq!(fs::read_to_string(&outside).unwrap(), held, "[{rel}]");
        assert_eq!(
            fs::read_link(fx.root.join(rel)).ok(),
            Some(outside),
            "[{rel}] the link was replaced"
        );
        if out["ok"] != json!(true) {
            assert_eq!(fx.tree(true), before, "[{rel}] a refusal wrote something");
        }
    }

    // An original that is a link is not copied, so its import line stays.
    for (rel, import) in [
        ("AGENTS.md", "@AGENTS.md"),
        ("AGENTS.local.md", "@AGENTS.local.md"),
    ] {
        let claude = format!("# Project\n\n{import}\n");
        let fx = Fx::new(&[("CLAUDE.md", &claude), (rel, "A text.\n")]);
        let outside = fx.base.join("outside.md");
        fs::write(&outside, format!("{OUTSIDE}\n")).unwrap();
        fx.link(rel, &outside);
        fx.move_is_blocked(rel, &[rel], None);
        assert_eq!(
            fs::read_to_string(&outside).unwrap(),
            format!("{OUTSIDE}\n"),
            "[{rel}]"
        );
    }
}

// --- AC-3: the originals -------------------------------------------------------------------------

#[test]
fn originals_are_deleted_only_while_no_claude_file_imports_them() {
    // Both texts are whole in their CLAUDE files and nothing imports an original.
    let personal = personal_block(LOCAL);
    let fx = Fx::new(&[
        (
            "CLAUDE.md",
            "# Project\n\n# Team rules\n\nWrite tests first.\n",
        ),
        ("CLAUDE.local.md", &personal),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", LOCAL),
    ]);
    let absolute = format!("@{}/AGENTS.md", fx.p());
    for (rel, line) in [
        ("CLAUDE.md", "@AGENTS.local.md"),
        (".claude/CLAUDE.md", "@../AGENTS.md"),
        (".claude/CLAUDE.md", "@../AGENTS.local.md"),
        ("CLAUDE.local.md", "@AGENTS.local.md"),
        ("CLAUDE.local.md", "@AGENTS.md"),
        ("CLAUDE.md", "See @AGENTS.local.md for mine."),
        ("CLAUDE.md", absolute.as_str()),
    ] {
        let case = format!("{rel}: {line}");
        let earlier = fx.ready_digest(&case, REMOVE);
        let held = fx.opt(rel);
        fx.append(rel, &format!("{line}\n"));
        let before = fx.tree(true);
        let plan = fx.pick_plan(REMOVE);
        assert_ne!(
            plan["result"]["state"], "ready",
            "[{case}] the deletion is offered: {plan}"
        );
        let now = plan["result"]["plan_digest"].as_str().unwrap();
        for digest in [earlier.as_str(), now] {
            let out = fx.pick_apply(REMOVE, digest, REF);
            assert_eq!(out["ok"], json!(false), "[{case}] {out}");
        }
        assert_eq!(fx.tree(true), before, "[{case}] a refusal wrote something");
        match held {
            Some(text) => fx.write(rel, text),
            None => fs::remove_file(fx.root.join(rel)).unwrap(),
        }
    }

    // Without an import: only the previewed digest with a permission reference deletes, and the
    // receipt gives the bytes back.
    let digest = fx.ready_digest("no import", REMOVE);
    let before = fx.tree(true);
    for (bad, permission) in [(digest.as_str(), ""), ("sha256:0", REF)] {
        let out = fx.pick_apply(REMOVE, bad, permission);
        assert_eq!(out["ok"], json!(false), "[{bad} {permission:?}] {out}");
    }
    assert_eq!(fx.tree(true), before, "a refused deletion wrote something");
    let receipt = fx.applied("no import", REMOVE);
    let copies = fx
        .root
        .join(fx.state())
        .join("receipts")
        .join(&receipt)
        .join("originals");
    for (rel, text) in [("AGENTS.md", AGENTS), ("AGENTS.local.md", LOCAL)] {
        assert_eq!(fx.opt(rel), None, "{rel} stayed");
        assert_eq!(fs::read_to_string(copies.join(rel)).unwrap(), text, "{rel}");
    }
    fx.reverted("the removal", &receipt);
    assert_eq!(fx.read("AGENTS.md"), AGENTS);
    assert_eq!(fx.read("AGENTS.local.md"), LOCAL);
}

// --- AC-4: the revert ----------------------------------------------------------------------------

#[test]
fn revert_restores_the_first_bytes_from_owner_only_copies_and_keeps_a_changed_file() {
    let name = "revert";
    let fx = three_importers();
    let first = fx.tree(false);
    let dot = fx.read(".claude/CLAUDE.md");
    let receipt = fx.applied(name, MOVE);
    let dot_after = fx.read(".claude/CLAUDE.md");
    assert_eq!(dot_after, without(&dot, &["@../AGENTS.md\n"]), "[{name}]");
    // Only the removal of its import line writes this file, so these are that part's records.
    let kept = fx.receipt_files();
    assert!(
        kept.iter()
            .any(|(_, bytes, mode)| bytes == dot.as_bytes() && mode & 0o077 == 0),
        "[{name}] no owner-only copy of .claude/CLAUDE.md: {:?}",
        kept.iter().map(|k| (&k.0, k.2)).collect::<Vec<_>>()
    );
    let (before_hash, after_hash) = (hex(dot.as_bytes()), hex(dot_after.as_bytes()));
    assert!(
        kept.iter().any(|(path, bytes, _)| {
            let text = String::from_utf8_lossy(bytes);
            path.ends_with("receipt.json")
                && text.contains(&before_hash)
                && text.contains(&after_hash)
        }),
        "[{name}] no receipt holds both hashes of .claude/CLAUDE.md"
    );
    fx.reverted(name, &receipt);
    assert_eq!(fx.tree(false), first, "[{name}] not the first bytes");

    // A file edited since the move stays and is named; the others go back. `CLAUDE.md` took two
    // writes, which come undone in the reverse order.
    for edited in ["CLAUDE.md", ".claude/CLAUDE.md"] {
        let fx = three_importers();
        let first = fx.tree(false);
        let receipt = fx.applied(edited, MOVE);
        fx.append(edited, "Edited since.\n");
        let held = fx.read(edited);
        let out = fx.revert(&receipt);
        assert_eq!(out["ok"], json!(true), "[{edited}] {out}");
        assert_eq!(out["result"]["state"], "partial", "[{edited}] {out}");
        let names: Vec<&str> = out["result"]["kept"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|k| k["path"].as_str())
            .collect();
        assert!(names.contains(&edited), "[{edited}] it is not named: {out}");
        assert_eq!(fx.read(edited), held, "[{edited}] the edit was lost");
        let rule = fx.rule_rel();
        let others = CLAUDE_FILES
            .into_iter()
            .chain(["AGENTS.md", "AGENTS.local.md", rule.as_str()])
            .filter(|rel| *rel != edited);
        for rel in others {
            assert!(!names.contains(&rel), "[{edited}] {rel} is kept: {out}");
            assert_eq!(
                fx.read(rel).as_bytes(),
                first[rel],
                "[{edited}] {rel} did not go back"
            );
        }
    }
}

#[test]
fn revert_is_refused_while_a_restored_import_would_lack_its_original() {
    let name = "after the removal";
    let fx = three_importers();
    let first = fx.tree(false);
    let moved = fx.applied(name, MOVE);
    let removed = fx.applied(name, REMOVE);
    let before = fx.tree(true);
    let out = fx.revert(&moved);
    assert_eq!(out["ok"], json!(false), "[{name}] {out}");
    assert!(
        out.to_string().contains(&removed),
        "[{name}] the receipt to revert first is not named: {out}"
    );
    assert_eq!(fx.tree(true), before, "[{name}] a refused revert wrote");
    fx.reverted(name, &removed);
    fx.reverted(name, &moved);
    assert_eq!(fx.tree(false), first, "[{name}] not the first bytes");

    let name = "deleted by hand";
    let fx = three_importers();
    let moved = fx.applied(name, MOVE);
    fs::remove_file(fx.root.join("AGENTS.local.md")).unwrap();
    let before = fx.tree(true);
    let out = fx.revert(&moved);
    assert_eq!(out["ok"], json!(false), "[{name}] {out}");
    assert!(
        out.to_string().contains("AGENTS.local.md"),
        "[{name}] {out}"
    );
    assert_eq!(fx.tree(true), before, "[{name}] a refused revert wrote");
}

// --- AC-5: the preview ---------------------------------------------------------------------------

#[test]
fn preview_offers_move_and_leave_and_names_the_lines_move_removes() {
    let claude = format!(
        "{}@AGENTS.md\nfiller\n@AGENTS.local.md\n",
        "filler\n".repeat(170)
    );
    let dot = at_line(287, "@../AGENTS.md");
    let fx = Fx::new(&[
        ("CLAUDE.md", &claude),
        (".claude/CLAUDE.md", &dot),
        ("AGENTS.md", AGENTS),
        ("AGENTS.local.md", LOCAL),
    ]);
    let before = fx.tree(true);
    let step = fx.step("agents-picks");
    assert_eq!(step["state"], "needs_decision", "{step}");
    assert_eq!(choice_ids(&step), [MOVE, LEAVE], "{step}");
    let choice = &step["preview"]["choices"][0];
    assert_eq!(choice["state"], "ready", "{choice}");
    let shown = choice.to_string();
    for file in ["CLAUDE.md", ".claude/CLAUDE.md"] {
        assert!(shown.contains(file), "{file} is not shown: {shown}");
    }
    for line in [171, 173, 287] {
        assert!(
            fx.names_number(&shown, line),
            "line {line} is not shown: {shown}"
        );
    }
    assert_eq!(fx.tree(true), before, "the preview wrote something");
}

// --- AC-6: a Go-generation file ------------------------------------------------------------------

#[test]
fn go_move_removes_the_imports_without_a_block_or_a_generated_file() {
    const IMPORTS: &str = "@AGENTS.md\n@AGENTS.local.md\n";
    for proof in PROOFS {
        let name = format!("{proof:?}");
        let body = go_body(&format!("{IMPORTS}\nzq-tail\n"));
        let fx = Fx::go(proof, &body, AGENTS, LOCAL);

        // Everything but `move` stays held and names the step that decides.
        let plain = fx.call(&["agents-merge-plan", fx.p()], b"");
        assert_eq!(plain["action"], "blocked", "[{name}] {plain}");
        assert!(plain.to_string().contains(HELD), "[{name}] {plain}");
        for pick in [LEAVE, REMOVE] {
            let plan = fx.pick_plan(pick);
            assert_eq!(plan["result"]["state"], "blocked", "[{name}] {plan}");
            assert!(plan.to_string().contains(HELD), "[{name}] {pick}: {plan}");
        }

        let mut expected = fx.tree(false);
        let claude = fx.read("CLAUDE.md");
        fx.applied(&name, MOVE);
        let kept = without(&claude, &[IMPORTS]);
        let after = fx.read("CLAUDE.md");
        assert_added(&name, &after, &kept, &team_block(AGENTS), false);
        assert!(!after.contains(&managed_begin()), "[{name}] {after}");
        // Besides these two files nothing is written: no generated file, and the originals,
        // the local rules and the settings files stand as they were.
        expected.insert("CLAUDE.md".into(), after.into_bytes());
        expected.insert("CLAUDE.local.md".into(), personal_block(LOCAL).into_bytes());
        assert_eq!(fx.tree(false), expected, "[{name}]");
    }
}

#[test]
fn go_move_is_blocked_while_agents_md_holds_the_managed_section() {
    let agents = format!(
        "{AGENTS}\n{}\n## MoAI\nOld.\n{}\n",
        managed_begin(),
        managed_end()
    );
    for proof in PROOFS {
        let body = go_body("@AGENTS.md\n@AGENTS.local.md\n");
        let fx = Fx::go(proof, &body, &agents, LOCAL);
        fx.move_is_blocked(&format!("{proof:?}"), &["AGENTS.md"], None);
    }
}

// --- AC-7: the claude-md step afterwards ---------------------------------------------------------

#[test]
fn go_step_still_asks_replace_or_leave_after_move_undo_and_removal() {
    for proof in PROOFS {
        let body = go_body("@AGENTS.md\n@AGENTS.local.md\n");
        let fx = Fx::go(proof, &body, AGENTS, LOCAL);
        let case = |when: &str| format!("{proof:?} {when}");
        fx.asks_replace_or_leave(&case("before"), proof);
        let moved = fx.applied(&case("move"), MOVE);
        fx.asks_replace_or_leave(&case("after move"), proof);
        fx.reverted(&case("revert"), &moved);
        fx.asks_replace_or_leave(&case("after revert"), proof);
        fx.applied(&case("second move"), MOVE);
        fx.applied(&case("removal"), REMOVE);
        assert_eq!(fx.opt("AGENTS.md"), None);
        fx.asks_replace_or_leave(&case("after removal"), proof);
    }
}

// --- AC-8: the originals of a Go project ---------------------------------------------------------

#[test]
fn go_originals_removal_is_offered_only_without_imports_and_with_whole_text() {
    const PASTED: &str = "# Team rules\n\nWrite tests first.\n";
    for proof in PROOFS {
        // No import, and the team text is not whole: everything stays held.
        let name = format!("{proof:?} no text");
        let fx = Fx::go(proof, &go_body("zq-tail\n"), AGENTS, LOCAL);
        for pick in [MOVE, LEAVE, REMOVE] {
            let plan = fx.pick_plan(pick);
            assert_eq!(plan["result"]["state"], "blocked", "[{name}] {plan}");
            assert!(plan.to_string().contains(HELD), "[{name}] {pick}: {plan}");
        }

        // No import and both texts whole: the deletion alone.
        let name = format!("{proof:?} whole");
        let fx = Fx::go(proof, &go_body(PASTED), AGENTS, LOCAL);
        fx.write("CLAUDE.local.md", LOCAL);
        let digest = fx.ready_digest(&name, REMOVE);
        for pick in [MOVE, LEAVE] {
            let plan = fx.pick_plan(pick);
            assert_eq!(plan["result"]["state"], "blocked", "[{name}] {plan}");
            assert!(plan.to_string().contains(HELD), "[{name}] {pick}: {plan}");
        }
        let before = fx.tree(false);
        let kept = fx.tree(true);
        let out = fx.pick_apply(REMOVE, "sha256:0", REF);
        assert_eq!(out["ok"], json!(false), "[{name}] {out}");
        assert_eq!(fx.tree(true), kept, "[{name}] a stale digest wrote");
        let out = fx.pick_apply(REMOVE, &digest, REF);
        assert_eq!(out["ok"], json!(true), "[{name}] {out}");
        assert_eq!(out["result"]["state"], "applied", "[{name}] {out}");
        let mut expected = before.clone();
        expected.remove("AGENTS.md");
        expected.remove("AGENTS.local.md");
        assert_eq!(fx.tree(false), expected, "[{name}]");
        fx.reverted(&name, out["result"]["receipt"].as_str().unwrap());
        assert_eq!(fx.tree(false), before, "[{name}] not the first bytes");

        // Both texts whole but an import left: `move` is offered, the deletion is not.
        let name = format!("{proof:?} imports left");
        let body = go_body(&format!("{PASTED}@AGENTS.md\n@AGENTS.local.md\n"));
        let fx = Fx::go(proof, &body, AGENTS, LOCAL);
        fx.write("CLAUDE.local.md", LOCAL);
        let plan = fx.pick_plan(REMOVE);
        assert_ne!(plan["result"]["state"], "ready", "[{name}] {plan}");
        fx.ready_digest(&name, MOVE);
    }
}

// --- AC-9: the claude-md preview -----------------------------------------------------------------

/// `claude-md-plan` with every hunk kept as shared; the first element is the plan without picks.
fn claude_md_plans(fx: &Fx) -> (Value, Value) {
    let first = fx.call(&["claude-md-plan", fx.p()], b"");
    let keep: Vec<String> = first["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| format!("{}=shared", h["id"].as_str().unwrap()))
        .collect();
    let mut args = vec!["claude-md-plan", fx.p()];
    for value in &keep {
        args.extend(["--keep", value]);
    }
    let kept = fx.call(&args, b"");
    (first, kept)
}

/// The resulting `CLAUDE.md` of a preview.
fn composed(plan: &Value) -> &Value {
    plan["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["path"] == "CLAUDE.md")
        .unwrap_or_else(|| panic!("no resulting CLAUDE.md: {plan}"))
}

#[test]
fn go_hunk_merge_marker_lines_are_no_project_lines() {
    // What `move` leaves behind: both merged blocks. One more line only mentions a marker.
    let mention = "zq the moai:merged-agents marker is only mentioned here";
    let body = go_body(&format!("{mention}\n\n{}", team_block(AGENTS)));
    let fx = Fx::go(Proof::Manifest, &body, AGENTS, LOCAL);
    fx.write("CLAUDE.local.md", personal_block(LOCAL));
    let (first, kept) = claude_md_plans(&fx);
    for (rel, wanted) in [
        ("CLAUDE.md", vec![mention, "Write tests first."]),
        ("CLAUDE.local.md", vec!["Prefer tabs."]),
    ] {
        let text = fx.read(rel);
        let source = first["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["path"] == rel)
            .unwrap_or_else(|| panic!("no source {rel}: {first}"));
        let counted = source["project_lines"].as_array().unwrap();
        for (i, line) in text.lines().enumerate() {
            let number = json!(i + 1);
            if line.starts_with("<!-- moai:merged-") || line.starts_with("<!-- /moai:merged-") {
                assert!(
                    !counted.contains(&number),
                    "[{rel}] the marker line {number} counts: {source}"
                );
            } else if wanted.contains(&line) {
                assert!(
                    counted.contains(&number),
                    "[{rel}] the line {number} is lost: {source}"
                );
            }
        }
    }
    let text = composed(&kept)["text"].as_str().unwrap();
    assert!(!text.contains("<!-- moai:merged-"), "{text}");
    assert!(!text.contains("<!-- /moai:merged-"), "{text}");
    for line in [mention, "Write tests first.", "Prefer tabs."] {
        assert!(text.contains(line), "{line:?} is lost: {text}");
    }
}

#[test]
fn go_hunk_imports_of_a_deleted_original_are_left_out() {
    let body = go_body("zq-tail\n@docs/zq-notes.md\n\n@AGENTS.md\nsee @./AGENTS.local.md here\n");
    let fx = Fx::go(Proof::Manifest, &body, AGENTS, LOCAL);
    fx.write("CLAUDE.local.md", "zq-mine\n@AGENTS.local.md\n");
    for rel in ["AGENTS.md", "AGENTS.local.md"] {
        fs::remove_file(fx.root.join(rel)).unwrap();
    }
    let (_, kept) = claude_md_plans(&fx);
    let result = composed(&kept);
    let text = result["text"].as_str().unwrap();
    let left = result["left_out"].to_string();
    for (rel, line) in [
        ("CLAUDE.md", "@AGENTS.md"),
        ("CLAUDE.md", "see @./AGENTS.local.md here"),
        ("CLAUDE.local.md", "@AGENTS.local.md"),
    ] {
        assert!(
            !text.lines().any(|l| l == line),
            "[{rel}] the import {line:?} is in the new file: {text}"
        );
        let held = fx.read(rel);
        let number = 1 + held.lines().position(|l| l == line).unwrap();
        assert!(
            left.contains(&format!("\"{rel}:{number}\"")),
            "[{rel}] line {number} is not listed as left out: {left}"
        );
    }
    // An import of any other file is a project line like before.
    for line in ["zq-tail", "@docs/zq-notes.md", "zq-mine"] {
        assert!(text.contains(line), "{line:?} is lost: {text}");
    }
}
