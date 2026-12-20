//! Characterization of `card land`, `card land-batch` and `card land-sync`
//! (SPEC-20261129-landing-engine-boundary AC-1, AC-2): what they answer, what they record and
//! which git commands they run, pinned before the git calls move behind one module. Only what a
//! child process shows is pinned, never the source layout. Every test runs on a temporary HOME
//! and a throwaway repository whose integration branch is `integ`.
//!
//! The git calls are compared with golden files under `tests/fixtures/land_boundary/`; a run with
//! `MOAI_LAND_BOUNDARY_WRITE=1` writes them instead.
#![cfg(unix)]

// check-affected: when-changed tests/fixtures/land_boundary/land_batch_git_calls.txt
// check-affected: when-changed tests/fixtures/land_boundary/land_git_calls.txt
// check-affected: when-changed tests/fixtures/land_boundary/land_sync_git_calls.txt
// check-affected: when-changed tests/fixtures/land_boundary/shared_git_calls.txt
use crate::common;
use common::home::TempHome;
use moai_cli::ledger;
use moai_cli::spec_doc::{self, Options};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const WORKTREE_KEY: &str = "0123456789ab";
/// A SPEC older than the Docs check, a SPEC the Docs check reads and the approved SPEC of a sync.
const PLAIN_SPEC: &str = "SPEC-20261124-boundary-plain";
const DOCS_SPEC: &str = "SPEC-20261130-boundary-docs";
const SYNC_SPEC: &str = "SPEC-20261117-boundary-sync";
const SCAN: &str = "{\"id\": \"notes-rule\", \"always\": true, \"tests\": [\"tests/notes.rs::notes_rule\"], \"checks\": [\"cargo test --offline --locked --test notes notes_rule\"], \"rules\": [\"tests/notes.rs\"], \"scope\": [{\"prefix\": \"notes/\", \"suffixes\": [\".md\"]}], \"rejects\": \"a note the rule refuses\"}";
const FIXED_DATE: &str = "2026-11-01T00:00:00 +0000";
/// The check program of a batch: fails where the checkout holds `notes/poison.md`.
const BATCH_CHECK: &str = "#!/bin/sh\nif [ -e notes/poison.md ]; then exit 3; fi\nexit 0\n";
const RED_CHECK: &str = "#!/bin/sh\nexit 3\n";
const NO_PROGRAM: &str = "git could not run: No such file or directory (os error 2)";
// @cc:careful these goldens pin the recorded calls, the workshop location included
// (SPEC-20261210-land-join-private-worktree): a change that moves the git calls again must pass
// through the card that owns the move, never by writing them again on the way.
const GOLDEN_DIR: &str = "tests/fixtures/land_boundary";

fn git(dir: &Path, args: &[&str]) -> String {
    common::git::git(dir, args)
}

fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
}

fn said(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {}", said(out)))
}

fn result(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{}", said(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// The kind and the whole message of a refusal.
fn refusal(out: &Output) -> (String, String) {
    assert_eq!(out.status.code(), Some(1), "{}", said(out));
    let v = envelope(out);
    assert_eq!(v["ok"], json!(false), "{v}");
    (
        v["error"]["kind"].as_str().unwrap().to_string(),
        v["error"]["message"].as_str().unwrap().to_string(),
    )
}

fn pair(kind: &str, message: impl Into<String>) -> (String, String) {
    (kind.to_string(), message.into())
}

/// Every object key of `v` as a path; array elements carry their index.
fn key_paths(v: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(map) => {
            for (key, value) in map {
                let at = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                key_paths(value, &at, out);
                out.insert(at);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                key_paths(item, &format!("{prefix}[{i}]"), out);
            }
        }
        _ => {}
    }
}

fn keys(v: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    key_paths(v, "", &mut out);
    out
}

/// The exact key set of `v`: `want` lists every key path, separated by white space.
fn assert_keys(v: &Value, want: &str) {
    let want: BTreeSet<String> = want.split_whitespace().map(String::from).collect();
    assert_eq!(keys(v), want, "{v}");
}

/// What the remote copy step adds to the answer of a landing that moved the branch.
const REMOTE_COPY_KEYS: &str = "remote_copy remote_copy.at remote_copy.branch remote_copy.by \
    remote_copy.preview remote_copy.preview.behind_by remote_copy.preview.branch \
    remote_copy.preview.ci remote_copy.preview.remote remote_copy.pushed remote_copy.ref \
    remote_copy.remote remote_copy.remote_tip remote_copy.state remote_copy.tip remote_copy.why";

const LAND_KEYS: &str = "action audited_head branch by card_id cleanup cleanup.applied \
    cleanup.error cleanup.integration_ref cleanup.not_a_worktree cleanup.plan_digest \
    cleanup.queue cleanup.queue.gone cleanup.queue.still_there cleanup.sweep \
    cleanup.sweep.error cleanup.sweep.trim_bytes cleanup.sweep.trim_files \
    cleanup.sweep.worktrees cleanup.trigger cleanup.worktrees \
    cleanup_outbox cleanup_outbox.elapsed_ms cleanup_outbox.error cleanup_outbox.requests \
    cleanup_outbox.requests[0].attempt \
    cleanup_outbox.requests[0].branches cleanup_outbox.requests[0].card_id \
    cleanup_outbox.requests[0].cleanup cleanup_outbox.requests[0].cleanup.applied \
    cleanup_outbox.requests[0].cleanup.error cleanup_outbox.requests[0].cleanup.integration_ref \
    cleanup_outbox.requests[0].cleanup.not_a_worktree \
    cleanup_outbox.requests[0].cleanup.plan_digest cleanup_outbox.requests[0].cleanup.queue \
    cleanup_outbox.requests[0].cleanup.queue.gone \
    cleanup_outbox.requests[0].cleanup.queue.still_there \
    cleanup_outbox.requests[0].cleanup.sweep cleanup_outbox.requests[0].cleanup.sweep.error \
    cleanup_outbox.requests[0].cleanup.sweep.trim_bytes \
    cleanup_outbox.requests[0].cleanup.sweep.trim_files \
    cleanup_outbox.requests[0].cleanup.sweep.worktrees \
    cleanup_outbox.requests[0].cleanup.trigger cleanup_outbox.requests[0].cleanup.worktrees \
    cleanup_outbox.requests[0].queue cleanup_outbox.requests[0].request \
    cleanup_outbox.requests[0].status cleanup_outbox.requests[0].worktrees \
    cleanup_outbox.requests[0].worktrees[0].detail cleanup_outbox.requests[0].worktrees[0].path \
    cleanup_outbox.requests[0].worktrees[0].reasons \
    cleanup_outbox.requests[0].worktrees[0].status cleanup_outbox.sweep_runs closed closed_at \
    events from from_tip head met \
    met[0].evidence met[0].seq moved name open_criteria previous previous.generation \
    previous.holder previous.lease_until previous.status profile_disagrees project_id released \
    reservation_release reservation_release.error reservation_release.reason \
    reservation_release.released rev \
    scans scans.missing scans.required scans.required[0].checks scans.required[0].covered \
    scans.required[0].id scans.required[0].step scans.would_refuse scans.would_refuse.code \
    scans.would_refuse.why session state to_tip variants verdict verdict.event verdict.lander \
    verdict.reviewer verdict.tier worktree_follow worktree_follow.from \
    worktree_follow.kept_changes worktree_follow.note worktree_follow.status worktree_follow.to \
    worktree_follow.worktree writes";

const LAND_AGAIN_KEYS: &str =
    "action already_done by card_id closed head moved name project_id state writes";

const BATCH_KEYS: &str = "action branch checks_run dropped dropped[0].card dropped[0].head \
    dropped[0].reason dropped[1].card dropped[1].head dropped[1].reason landings_until_full landed \
    landed[0].candidate landed[0].card landed[0].closed landed[0].head landed[0].moved \
    landed[1].candidate landed[1].card landed[1].closed landed[1].head landed[1].moved not_run \
    ran receipts_refused receipts_used reused runs \
    runs[0].cards runs[0].exit runs[0].log runs[0].logs runs[0].logs_note runs[0].ran \
    runs[0].range runs[0].reused runs[0].scans_covered runs[1].cards runs[1].exit runs[1].log \
    runs[1].ran runs[1].range runs[1].reused runs[1].scans_covered runs[2].cards runs[2].exit \
    runs[2].log runs[2].logs runs[2].logs_note runs[2].ran runs[2].range runs[2].reused \
    runs[2].scans_covered stopped writes";

/// A moved sync and an already done one; only the moved one has the remote copy and a run.
const SYNC_KEYS: &str = "action already_synced branch closed_previous from from_tip merge moved \
    profile_disagrees rev_list_count runs spec to_tip variants worktree_follow \
    worktree_follow.from worktree_follow.kept_changes worktree_follow.note \
    worktree_follow.status worktree_follow.to worktree_follow.worktree writes";

const SYNC_RUN_KEYS: &str = "runs[0].exit runs[0].log runs[0].range runs[0].scans_covered";

/// The events of one closing landing.
const LANDING_EVENTS: [&str; 7] = [
    "card.land_started: branch by head tip verdict verdict.event verdict.lander \
     verdict.reviewer verdict.tier",
    "card.landed: by generation head no_code note report tip verdict verdict.event \
     verdict.lander verdict.reviewer verdict.tier via",
    "card.finish: by closed_at from head met met[0].evidence met[0].seq note previous \
     previous.generation previous.holder previous.lease_until released report session tip via",
    "cleanup.requested: branches head via worktrees",
    "cleanup.started: attempt holder lease_until request",
    "cleanup.step: attempt detail kind reasons request status target",
    "cleanup.result: attempt request status",
];

const SYNC_EVENTS: [&str; 2] = [
    "card.sync_started: branch by from from_tip merge old_tip spec",
    "card.synced: branch by from from_tip merge old_tip spec",
];

const NO_EVENTS: [&str; 0] = [];

fn spec_text(id: &str, created: &str, approved: bool, docs: Option<&str>) -> String {
    let docs = docs.map_or(String::new(), |d| format!("## Docs\n\n{d}\n\n"));
    let body = format!(
        "## Intent\n\nLogins fail.\n\n{docs}## Requirements\n\n- REQ-1: When a user sends a valid \
         password, the server shall accept the login. · failure: none\n\n## Acceptance\n\n- AC-1 \
         (REQ-1): it logs in · verify: `cargo test --test login`\n\n## Result\n\n- AC-1 (REQ-1): \
         met · evidence: the fixture test\n\n## Scope\n\n- write: \
         `src/login.rs`\n\n## Plan\n\n1. Fix it.\n"
    );
    let front = |status: &str, extra: &str| {
        format!(
            "---\nid: {id}\ntitle: \"Boundary fixture\"\nstatus: {status}\nrevision: 1\n\
             created: {created}\n{extra}---\n\n# Boundary fixture\n\n"
        )
    };
    if !approved {
        return format!("{}{body}", front("draft", ""));
    }
    let draft = spec_doc::parse(
        &format!("{}{body}", front("draft", "")),
        &Options::default(),
    );
    let digest = draft.digest.expect("a draft has a digest");
    let approval = format!(
        "approval:\n  by: user\n  at: {created}\n  basis: test selection\n  digest: {digest}\n"
    );
    format!("{}{body}", front("approved", &approval))
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    scripts: tempfile::TempDir,
    /// The fixed temp folder every `moai` child of this world gets as `TMPDIR`, so no child
    /// writes to the machine's own temp.
    child_tmp: PathBuf,
    /// The first commit; `integ` starts on it.
    c0: String,
}

impl World {
    /// A repository with the three SPECs and a scan table, and a registered leader session.
    fn new() -> Self {
        let home = TempHome::new();
        let project = home.project("demo");
        ledger::register(home.path(), "demo").unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        git(&project, &["config", "user.name", "fixture"]);
        git(
            &project,
            &["config", "user.email", "fixture@example.invalid"],
        );
        fs::write(project.join("a.txt"), "a\n").unwrap();
        fs::write(project.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::create_dir_all(project.join("tools")).unwrap();
        fs::write(
            project.join("tools/repo_scans.json"),
            format!("{{\"scans\": [{SCAN}]}}"),
        )
        .unwrap();
        for (id, text) in [
            (PLAIN_SPEC, spec_text(PLAIN_SPEC, "2026-11-24", false, None)),
            (
                DOCS_SPEC,
                spec_text(
                    DOCS_SPEC,
                    "2026-11-30",
                    false,
                    Some("A valid password logs in again."),
                ),
            ),
            (SYNC_SPEC, spec_text(SYNC_SPEC, "2026-11-17", true, None)),
        ] {
            let dir = project.join(spec_doc::SPECS_DIR).join(id);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("spec.md"), text).unwrap();
        }
        git(
            &project,
            &["add", "a.txt", "Cargo.toml", "tools", spec_doc::SPECS_DIR],
        );
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        let scripts = tempfile::Builder::new()
            .prefix("moai-test-boundary-")
            .tempdir()
            .unwrap();
        fs::create_dir_all(scripts.path().join("fakes")).unwrap();
        common::write_executable(&scripts.path().join("fakes/cargo"), "#!/bin/sh\nexit 0\n");
        // The child's temp: an existing fixed folder of this world.
        let child_tmp = scripts.path().join("child-tmp");
        fs::create_dir_all(&child_tmp).unwrap();
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            scripts,
            child_tmp,
            c0,
        };
        w.write_recorder();
        let out = w.run(
            &real_git(),
            Some(S_LEAD),
            &[
                "session-register",
                &w.p,
                "--name",
                "leader",
                "--mode",
                "leader",
            ],
            &[],
            None,
        );
        assert_eq!(out.status.code(), Some(0), "{}", said(&out));
        w
    }

    // ---- the moai child ----------------------------------------------------------------------

    /// One `moai` child in the project folder. It gets a planted numbered git config key (inert
    /// without a count) and fixed commit dates, so commits made from the same input are the same.
    fn run(
        &self,
        git_bin: &Path,
        session: Option<&str>,
        args: &[&str],
        extra: &[(&str, OsString)],
        stdin: Option<&str>,
    ) -> Output {
        let path = std::env::join_paths([
            self.scripts.path().join("fakes"),
            real_git().parent().unwrap().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ])
        .unwrap();
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project)
            .env("MOAI_GIT_BIN", git_bin)
            .env("PATH", path)
            .env("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0")
            .env("TMPDIR", &self.child_tmp)
            // Not `C`, so a recorded `C` can only come from the command's own scrub.
            .env("LC_ALL", "en_US.UTF-8")
            .env("GIT_CONFIG_KEY_0", "moai.boundary.planted")
            .env("GIT_AUTHOR_DATE", FIXED_DATE)
            .env("GIT_COMMITTER_DATE", FIXED_DATE);
        for (key, value) in extra {
            cmd.env(key, value);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        let Some(text) = stdin else {
            cmd.stdin(Stdio::null());
            return cmd.output().expect("run moai");
        };
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("run moai");
        common::feed_stdin(&mut child, text.as_bytes());
        child.wait_with_output().expect("run moai")
    }

    /// `moai card <args> --project <project>` with the profile written last.
    fn card_by(
        &self,
        git_bin: &Path,
        session: Option<&str>,
        args: &[&str],
        extra: &[(&str, OsString)],
        stdin: Option<&str>,
    ) -> Output {
        let profile = json!({
            "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
            "development_methods": ["sdd"], "hosts": ["claude"],
            "work_flow": {
                "flow": "m-flow", "integration_branch": "integ", "sync_sources": ["hotfix"]
            }
        });
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile.to_string()).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        // `card next` takes the project as its argument, the others as an option.
        if args.first() != Some(&"next") {
            all.push("--project");
        }
        all.push(&self.p);
        self.run(git_bin, session, &all, extra, stdin)
    }

    /// A card command with the real git: for setup and for answers.
    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_by(&real_git(), session, args, &[], None)
    }

    fn land(&self, session: Option<&str>, card: &str, head: &str) -> Output {
        self.card(session, &["land", card, "--head", head, "--by", "leader"])
    }

    fn batch_env(&self) -> Vec<(&'static str, OsString)> {
        let check = self.script("batch-check.sh", BATCH_CHECK);
        vec![("MOAI_TEST_LAND_BATCH_CHECK", check.into_os_string())]
    }

    fn red_sync_env(&self) -> Vec<(&'static str, OsString)> {
        let check = self.script("red-check.sh", RED_CHECK);
        vec![("MOAI_TEST_LAND_SYNC_CHECK", check.into_os_string())]
    }

    fn script(&self, name: &str, text: &str) -> PathBuf {
        let path = self.scripts.path().join(name);
        common::write_executable(&path, text);
        path
    }

    /// A git that runs the real one until a call holds `word`: that call renames the script away
    /// first, so the next call cannot start a program.
    fn vanishing_git(&self, word: &str) -> PathBuf {
        let git = real_git();
        self.script(
            "vanishing-git.sh",
            &format!(
                "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = '{word}' ]; then /bin/mv \"$0\" \"$0.gone\"; fi\ndone\nexec '{}' \"$@\"\n",
                git.display()
            ),
        )
    }

    // ---- the recording git -------------------------------------------------------------------

    fn recorder(&self) -> PathBuf {
        self.scripts.path().join("recording-git.sh")
    }

    fn calls_log(&self) -> PathBuf {
        self.scripts.path().join("calls.log")
    }

    fn stdin_log(&self) -> PathBuf {
        self.scripts.path().join("stdin.log")
    }

    /// Each record is NUL separated: the argument count, whether the planted key arrived, the
    /// value of LC_ALL, then the arguments. A `--batch-check` call also keeps its standard input.
    fn write_recorder(&self) {
        let script = format!(
            "#!/bin/sh\nk=absent\nif [ -n \"${{GIT_CONFIG_KEY_0+set}}\" ]; then k=present; fi\nprintf '%s\\0' \"$#\" \"planted=$k\" \"LC_ALL=${{LC_ALL-<unset>}}\" \"$@\" >> '{log}'\nfor a in \"$@\"; do\n  if [ \"$a\" = --batch-check ]; then /usr/bin/tee -a '{stdin}' | '{git}' \"$@\"; exit $?; fi\ndone\nexec '{git}' \"$@\"\n",
            log = self.calls_log().display(),
            stdin = self.stdin_log().display(),
            git = real_git().display(),
        );
        common::write_executable(&self.recorder(), &script);
    }

    /// The control of the goldens' `planted=absent`: a key that does arrive is recorded.
    fn assert_recorder_sees_the_planted_key(&self) {
        let _ = fs::remove_file(self.calls_log());
        let out = self
            .home
            .command_for(self.recorder(), &["--version"])
            .env("GIT_CONFIG_KEY_0", "moai.boundary.planted")
            .env("LC_ALL", "POSIX")
            .output()
            .expect("run the recording git");
        assert!(out.status.success(), "{}", said(&out));
        assert_eq!(
            fs::read(self.calls_log()).unwrap(),
            b"1\0planted=present\0LC_ALL=POSIX\0--version\0"
        );
    }

    /// Runs one card command with the recording git; answers the output and its git calls.
    fn recorded(
        &self,
        session: Option<&str>,
        args: &[&str],
        extra: &[(&str, OsString)],
        stdin: Option<&str>,
    ) -> (Output, Vec<Vec<String>>) {
        let _ = fs::remove_file(self.calls_log());
        let _ = fs::remove_file(self.stdin_log());
        let out = self.card_by(&self.recorder(), session, args, extra, stdin);
        let raw = fs::read(self.calls_log()).unwrap_or_default();
        let mut fields = raw.split(|b| *b == 0).map(String::from_utf8_lossy);
        let mut calls = Vec::new();
        while let Some(count) = fields.next().filter(|c| !c.is_empty()) {
            let count: usize = count.parse().expect("an argument count");
            let call: Vec<String> = (0..count + 2)
                .map(|_| fields.next().expect("a whole record").into_owned())
                .collect();
            calls.push(call);
        }
        assert!(!calls.is_empty(), "no git call recorded: {}", said(&out));
        (out, calls)
    }

    fn linked(&self) -> PathBuf {
        self.scripts.path().join("linked")
    }

    /// The machine-bound texts of this world and what stands for them, longest first.
    fn replacements(&self) -> Vec<(String, &'static str)> {
        let canon = |p: &Path| p.canonicalize().unwrap();
        let mut list = Vec::new();
        for (path, name) in [
            (self.project.clone(), "<project>"),
            (self.home.path().to_path_buf(), "<home>"),
            (self.scripts.path().to_path_buf(), "<scripts>"),
        ] {
            list.push((canon(&path).display().to_string(), name));
            list.push((path.display().to_string(), name));
        }
        let linked = canon(self.scripts.path()).join("linked");
        list.push((linked.display().to_string(), "<linked>"));
        list.push((self.linked().display().to_string(), "<linked>"));
        list.sort_by_key(|(text, _)| std::cmp::Reverse(text.len()));
        let key = moai_cli::trailers::worktree_key(&self.project).expect("a worktree key");
        list.insert(0, (key, "<worktree-key>"));
        list
    }

    /// `text` with paths replaced and every commit or tree id numbered in order of appearance.
    fn normalized(&self, texts: &[String]) -> Vec<String> {
        let replacements = self.replacements();
        // The fixture's root holds no `node_modules`, so the workshop of a join check is made
        // under the project's own `target/` (SPEC-20261214-land-check-environment REQ-1).
        let root = self
            .project
            .join("target")
            .join("land-workshop")
            .display()
            .to_string();
        let plain: Vec<String> = texts
            .iter()
            // The workshop folder of a run before the exact replacements: its name is only the
            // child's to know, so the whole folder becomes the goldens' `<workshop>` while the
            // raw path is still on the table.
            .map(|t| workshop_replaced(t, &root))
            .map(|t| {
                replacements
                    .iter()
                    .fold(t, |t, (from, to)| t.replace(from.as_str(), to))
            })
            .collect();
        number_ids(&plain)
    }

    /// The calls of one scenario, one JSON array per line. `stdin` lines follow the calls and
    /// share their numbering.
    fn rendered(&self, name: &str, calls: &[Vec<String>], stdin: &[String]) -> String {
        let mut all: Vec<Vec<String>> = calls.to_vec();
        all.extend(stdin.iter().map(|l| vec!["stdin".to_string(), l.clone()]));
        let lengths: Vec<usize> = all.iter().map(Vec::len).collect();
        let flat: Vec<String> = all.into_iter().flatten().collect();
        let mut flat = self.normalized(&flat).into_iter();
        let mut text = format!("# {name}\n");
        for length in lengths {
            let line: Vec<String> = flat.by_ref().take(length).collect();
            text.push_str(&serde_json::to_string(&line).unwrap());
            text.push('\n');
        }
        text
    }

    // ---- git and ledger fixtures -------------------------------------------------------------

    /// A commit on `parent` that writes `files`, signed by the lane session; no ref moves.
    fn lane(&self, parent: &str, files: &[(&str, &str)]) -> String {
        let blob_file = self.scripts.path().join("blob");
        let index = self.scripts.path().join("index");
        let with_index = |args: &[&str]| -> String {
            let out = common::git::command()
                .current_dir(&self.project)
                .args(args)
                .env("GIT_INDEX_FILE", &index)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        with_index(&["read-tree", parent]);
        for (path, content) in files {
            fs::write(&blob_file, content).unwrap();
            let blob = git(
                &self.project,
                &["hash-object", "-w", blob_file.to_str().unwrap()],
            );
            let entry = format!("100644,{blob},{path}");
            with_index(&["update-index", "--add", "--cacheinfo", &entry]);
        }
        let tree = with_index(&["write-tree"]);
        fs::remove_file(&index).unwrap();
        let message = format!("a change\n\nMoai-Session: {S_A}:{WORKTREE_KEY}");
        git(
            &self.project,
            &["commit-tree", &tree, "-p", parent, "-m", &message],
        )
    }

    /// A merge commit of `first` and `second` that holds the tree of `tree_of`.
    fn merge_commit(&self, tree_of: &str, first: &str, second: &str) -> String {
        let tree = format!("{tree_of}^{{tree}}");
        let message = format!("a merge\n\nMoai-Session: {S_LEAD}:{WORKTREE_KEY}");
        git(
            &self.project,
            &[
                "commit-tree",
                &tree,
                "-p",
                first,
                "-p",
                second,
                "-m",
                &message,
            ],
        )
    }

    fn point(&self, branch: &str, commit: &str) {
        let reference = format!("refs/heads/{branch}");
        git(&self.project, &["update-ref", &reference, commit]);
    }

    /// `integ` checked out in a linked worktree; answers its folder.
    fn check_out_integ(&self) -> PathBuf {
        let linked = self.linked();
        git(
            &self.project,
            &["worktree", "add", "-q", linked.to_str().unwrap(), "integ"],
        );
        linked
    }

    fn insert_event(&self, card: &str, actor: &str, kind: &str, payload: Value) {
        let conn =
            Connection::open(ledger::ledger_path(self.home.path(), "demo").unwrap()).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM event", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, ?4, ?5)",
            rusqlite::params![
                format!("test-{kind}-{rows}"),
                actor,
                card.trim_start_matches("C-").parse::<i64>().unwrap(),
                kind,
                payload.to_string()
            ],
        )
        .unwrap();
    }

    /// A ready card with one criterion, linked to `spec`.
    fn ready_card(&self, scope: &str, spec: Option<&str>) -> String {
        let added = result(&self.card(
            None,
            &[
                "add",
                "--title",
                "fixture card",
                "--kind",
                "task",
                "--scope",
                scope,
                "--ac",
                "one",
            ],
        ));
        let name = added["name"].as_str().unwrap().to_string();
        if let Some(spec) = spec {
            let link = json!({"from": null, "to": spec});
            self.insert_event(&name, S_LEAD, "card.spec", link);
        }
        result(&self.card(None, &["ready", &name]));
        name
    }

    /// [`World::ready_card`] taken by the lane and sent to review, its criterion still open.
    fn review_card_open(&self, scope: &str, spec: Option<&str>) -> String {
        let name = self.ready_card(scope, spec);
        result(&self.card(Some(S_A), &["take", &name]));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        name
    }

    /// [`World::review_card_open`] with the criterion recorded met by the lane before the review
    /// (a landing never does it, C-833).
    fn review_card(&self, scope: &str, spec: Option<&str>) -> String {
        let name = self.ready_card(scope, spec);
        result(&self.card(Some(S_A), &["take", &name]));
        result(&self.card(
            Some(S_A),
            &[
                "criterion",
                &name,
                "1",
                "--generation",
                "1",
                "--met",
                "--evidence",
                "the lane's receipt",
            ],
        ));
        result(&self.card(Some(S_A), &["review", &name, "--generation", "1"]));
        name
    }

    /// An independent PASS of `head`; `receipt` adds a check receipt of the head.
    fn pass(&self, card: &str, head: &str, receipt: bool) {
        let receipt = if receipt {
            json!({"head": head, "steps": [{"name": "scan:notes-rule", "exit": 0}]})
        } else {
            Value::Null
        };
        let verdict = json!({
            "head": head, "base": self.c0, "verdict": "pass", "tier": 0,
            "evidence": "the fixture's evidence", "receipt": receipt, "reviewer": S_AUD,
        });
        self.insert_event(card, S_AUD, "card.verdict", verdict);
    }

    fn last_event(&self) -> i64 {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row("SELECT COALESCE(max(event_id), 0) FROM event", [], |r| {
                r.get(0)
            })
            .unwrap()
    }

    /// The events after `since`, oldest first, as `<kind>: <payload key paths>`.
    fn events_after(&self, since: i64) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut st = l
            .conn()
            .prepare("SELECT kind, payload FROM event WHERE event_id > ?1 ORDER BY event_id")
            .unwrap();
        let rows: Vec<(String, String)> = st
            .query_map([since], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        rows.into_iter()
            .map(|(kind, payload)| {
                let payload: Value = serde_json::from_str(&payload).unwrap();
                let list: Vec<String> = keys(&payload).into_iter().collect();
                format!("{kind}: {}", list.join(" "))
            })
            .collect()
    }
}

/// The maximal runs of lower-case hex digits of `text`, as byte ranges.
fn hex_runs(text: &str) -> Vec<(usize, usize)> {
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    let bytes = text.as_bytes();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && hex(bytes[i]) {
            i += 1;
        }
        if i > start {
            runs.push((start, i));
        } else {
            i += 1;
        }
    }
    runs
}

/// Every `root/moai-land-workshop-<name>` folder of `text` becomes `<workshop>`: the run makes
/// the folder under the project's `target/land-workshop/`, and its random name lives only while
/// the run does (SPEC-20261214-land-check-environment REQ-1,
/// SPEC-20261210-land-join-private-worktree REQ-9). The span ends at the next path
/// separator, so the `<join12>-<n>` folder the golden names stays outside the substitution.
fn workshop_replaced(text: &str, root: &str) -> String {
    let mut out = text.to_string();
    let marker = format!("{root}/moai-land-workshop-");
    let mut at = 0;
    while let Some(found) = out[at..].find(&marker) {
        let start = at + found;
        let rest = &out[start + marker.len()..];
        let end = start + marker.len() + rest.find('/').unwrap_or(rest.len());
        out.replace_range(start..end, "<workshop>");
        at = start + "<workshop>".len();
    }
    out
}

/// Numbers each 40-hex id in order of first appearance; a 12-hex prefix of one gets its number.
fn number_ids(texts: &[String]) -> Vec<String> {
    let mut ids: Vec<&str> = Vec::new();
    for text in texts {
        for (start, end) in hex_runs(text) {
            let run = &text[start..end];
            if run.len() == 40 && !ids.contains(&run) {
                ids.push(run);
            }
        }
    }
    texts
        .iter()
        .map(|text| {
            let mut out = text.clone();
            for (start, end) in hex_runs(text).into_iter().rev() {
                let run = &text[start..end];
                let name = match run.len() {
                    40 => ids
                        .iter()
                        .position(|id| *id == run)
                        .map(|n| format!("<id{}>", n + 1)),
                    12 => ids
                        .iter()
                        .position(|id| id.starts_with(run))
                        .map(|n| format!("<id{}:12>", n + 1)),
                    _ => None,
                };
                if let Some(name) = name {
                    out.replace_range(start..end, &name);
                }
            }
            out
        })
        .collect()
}

/// Compares `text` with the golden file `name`, or writes it when the write variable is `1`.
fn golden(name: &str, text: &str) {
    let path = Path::new(GOLDEN_DIR).join(name);
    if std::env::var_os("MOAI_LAND_BOUNDARY_WRITE").is_some_and(|v| v == "1") {
        fs::create_dir_all(GOLDEN_DIR).unwrap();
        fs::write(&path, text).unwrap();
        return;
    }
    let want = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "no golden {} ({e}); write it with MOAI_LAND_BOUNDARY_WRITE=1",
            path.display()
        )
    });
    if want == text {
        return;
    }
    let (want_lines, got_lines): (Vec<&str>, Vec<&str>) =
        (want.lines().collect(), text.lines().collect());
    let at = (0..want_lines.len().max(got_lines.len()))
        .find(|&i| want_lines.get(i) != got_lines.get(i))
        .unwrap_or(0);
    panic!(
        "git calls differ from {} at line {}:\n golden: {:?}\n    got: {:?}\n({} golden lines, {} got)",
        path.display(),
        at + 1,
        want_lines.get(at),
        got_lines.get(at),
        want_lines.len(),
        got_lines.len()
    );
}

// ---- shared scenarios -------------------------------------------------------------------------

/// Four heads on the first commit while `integ` moved on, so every head needs a join: a card with
/// no SPEC, two good ones and one the check refuses.
struct Batch {
    w: World,
    tip: String,
    cards: Vec<(String, String)>,
    args: Vec<String>,
}

fn batch_world() -> Batch {
    let w = World::new();
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let cards: Vec<(String, String)> = [
        // A tier 2 floor path: a head with no SPEC that changes one is still dropped.
        ("apps/0/", None, "src/gate_fixture.rs"),
        ("apps/1/", Some(PLAIN_SPEC), "notes/1.md"),
        ("apps/2/", Some(PLAIN_SPEC), "notes/2.md"),
        ("apps/3/", Some(PLAIN_SPEC), "notes/poison.md"),
    ]
    .into_iter()
    .map(|(scope, spec, path)| {
        let card = w.review_card(scope, spec);
        let head = w.lane(&w.c0, &[(path, "x\n")]);
        w.pass(&card, &head, false);
        (card, head)
    })
    .collect();
    let mut args = vec!["land-batch".to_string()];
    args.extend(cards.iter().map(|(c, h)| format!("{c}={h}")));
    args.extend(["--by".to_string(), "leader".to_string()]);
    Batch {
        w,
        tip,
        cards,
        args,
    }
}

/// `integ` and `hotfix` each with a commit of their own on the first one: (tip, source tip).
fn diverge(w: &World) -> (String, String) {
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    let source = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.point("integ", &tip);
    w.point("hotfix", &source);
    (tip, source)
}

const SYNC: [&str; 6] = ["land-sync", "hotfix", "--spec", SYNC_SPEC, "--by", "leader"];

fn strs(list: &[String]) -> Vec<&str> {
    list.iter().map(String::as_str).collect()
}

// ---- refusals (AC-1) --------------------------------------------------------------------------

/// The stale_base refusal keeps its kind and its join judgment for a conflicting or unjudgeable
/// head, and a clean stale head is no refusal any more: one call lands the join it builds,
/// covered by the head's PASS (SPEC-20261209-land-join-shared-files AC-3, AC-7). The clean clause
/// runs through the seam check program as the registered leader session.
#[test]
fn card_land_boundary_land_stale_base_keeps_its_kind_and_text() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    // A conflicting head: both sides add notes/x.md with different content.
    let tip = w.lane(&w.c0, &[("notes/x.md", "one\ntwo\nthree\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/x.md", "one\nRIGHT\nthree\n")]);
    let (kind, message) = refusal(&w.land(None, &card, &head));
    assert_eq!(kind, "conflict");
    assert!(message.contains("stale_base"), "{message}");
    assert!(
        message.contains("(join: conflict in notes/x.md)"),
        "{message}"
    );
    // A git that refuses merge-tree the way an old git does (usage error, status 129).
    let old = w.script(
        "old-git.sh",
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = merge-tree ]; then\n    echo 'usage: \
             git merge-tree <base-tree> <branch1> <branch2>' >&2\n    exit 129\n  fi\ndone\nexec \
             '{}' \"$@\"\n",
            real_git().display()
        ),
    );
    let (kind, message) = refusal(&w.card_by(
        &old,
        None,
        &["land", &card, "--head", &head, "--by", "leader"],
        &[],
        None,
    ));
    assert_eq!(kind, "conflict");
    assert!(message.contains("(join: unjudged"), "{message}");
    assert!(message.contains("129"), "{message}");
    // A clean stale head: the command lands the join it builds in one call.
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head, false);
    let check = w.script("land-check.sh", "#!/bin/sh\nexit 0\n");
    let r = result(&w.card_by(
        &real_git(),
        Some(S_LEAD),
        &["land", &card, "--head", &head, "--by", "leader"],
        &[("MOAI_TEST_LAND_CHECK", check.into_os_string())],
        None,
    ));
    assert_eq!(&r["moved"], &json!(true), "{r}");
    assert_eq!(&r["closed"], &json!(true), "{r}");
    let join = r["join"]
        .as_str()
        .expect("the answer names the join commit");
    assert_eq!(git(&w.project, &["rev-parse", "refs/heads/integ"]), join);
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^1")]),
        tip,
        "the join's first parent is the tip"
    );
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^2")]),
        head,
        "the join's second parent is the head"
    );
}

/// AC-1: the procedure the stale_base guidance names is the one that passes — a merge whose
/// FIRST parent is the integration tip moves the branch and closes the card.
#[test]
fn card_land_boundary_the_stale_guidance_form_passes() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    let join = w.merge_commit(&head, &tip, &head);
    w.pass(&card, &join, false);

    let r = result(&w.land(None, &card, &join));
    assert_eq!(
        (&r["moved"], &r["closed"]),
        (&json!(true), &json!(true)),
        "{r}"
    );
}

#[test]
fn card_land_boundary_land_no_pass_keeps_its_kind_and_text() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    assert_eq!(
        refusal(&w.land(None, &card, &head)),
        pair(
            "invalid_input",
            "card land refused: no_pass: a landing that closes the card needs an independent PASS \
             of this exact head recorded by `card verdict` (the card has no verdict record (a \
             session that audited the head records one with `card verdict`; the text of a note is \
             not read)); land a slice with --keep-open instead; nothing was changed"
        )
    );
}

#[test]
fn card_land_boundary_batch_drop_reasons_keep_their_text() {
    let b = batch_world();
    let args = strs(&b.args);
    let r = result(&b.w.card_by(&real_git(), Some(S_LEAD), &args, &b.w.batch_env(), None));
    assert_eq!(
        r["dropped"],
        json!([
            {
                "card": b.cards[0].0, "head": b.cards[0].1,
                "reason": "no_spec: the head changes tier 2 floor paths (src/gate_fixture.rs): a SPEC approval is needed for its join",
            },
            {
                "card": b.cards[3].0, "head": b.cards[3].1,
                "reason": "check_failed: the check exited 3 on the join of this head alone",
            },
        ]),
        "{r}"
    );
}

#[test]
fn card_land_boundary_sync_check_failed_keeps_its_kind_and_text() {
    let w = World::new();
    diverge(&w);
    let (kind, message) =
        refusal(&w.card_by(&real_git(), Some(S_LEAD), &SYNC, &w.red_sync_env(), None));
    assert_eq!(kind, "io");
    assert_eq!(
        w.normalized(&[message])[0],
        "card land-sync refused: check_failed: the wide check exited 3 on the merge <id1>; its \
         log is <project>/target/land-batch/<id1:12>-1.log; nothing was changed"
    );
}

// ---- success answers and ledger events (AC-1) -------------------------------------------------

#[test]
fn card_land_boundary_land_success_keys_and_events() {
    let w = World::new();
    // The criterion stays open and the call names it, so the answer carries the `met` entry.
    let card = w.review_card_open("apps/a/", None);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head, false);

    let since = w.last_event();
    let r = result(&w.card(
        None,
        &[
            "land",
            &card,
            "--head",
            &head,
            "--by",
            "leader",
            "--met",
            "1=the lane's receipt",
        ],
    ));
    assert_eq!(
        (&r["moved"], &r["closed"]),
        (&json!(true), &json!(true)),
        "{r}"
    );
    assert_keys(&r, &format!("{LAND_KEYS} {REMOTE_COPY_KEYS}"));
    assert_eq!(w.events_after(since), LANDING_EVENTS);

    let since = w.last_event();
    let again = result(&w.land(None, &card, &head));
    assert_eq!(again["already_done"], json!(true), "{again}");
    assert_keys(&again, &format!("{LAND_AGAIN_KEYS} {REMOTE_COPY_KEYS}"));
    assert_eq!(w.events_after(since), NO_EVENTS);
}

#[test]
fn card_land_boundary_batch_success_keys_and_events() {
    let b = batch_world();
    let args = strs(&b.args);
    let since = b.w.last_event();
    let r = result(&b.w.card_by(&real_git(), Some(S_LEAD), &args, &b.w.batch_env(), None));
    assert_eq!(r["landed"].as_array().unwrap().len(), 2, "{r}");
    assert_keys(&r, &format!("{BATCH_KEYS} {REMOTE_COPY_KEYS}"));
    // The batch names no criterion: the lane recorded each one before the review, so the close
    // event carries an empty `met` (C-833).
    let mut closed_met_free = LANDING_EVENTS;
    closed_met_free[2] = "card.finish: by closed_at from head met note previous \
     previous.generation previous.holder previous.lease_until released report session tip via";
    // One `card.land_check` event per check run (SPEC-20261214-land-gate-precompile REQ-6): the
    // join of three heads, the join of two after one head dropped, and the last single head.
    let check3 = "card.land_check: cards cards[0].card cards[0].head cards[1].card cards[1].head \
     cards[2].card cards[2].head result signatures via";
    let check2 = "card.land_check: cards cards[0].card cards[0].head cards[1].card cards[1].head \
     result signatures via";
    let check1 = "card.land_check: cards cards[0].card cards[0].head result signatures via";
    assert_eq!(
        b.w.events_after(since),
        [
            vec![check3, check2],
            closed_met_free.to_vec(),
            closed_met_free.to_vec(),
            vec![check1]
        ]
        .concat()
    );
}

#[test]
fn card_land_boundary_sync_success_keys_and_events() {
    let w = World::new();
    diverge(&w);
    let since = w.last_event();
    let r = result(&w.card(Some(S_LEAD), &SYNC));
    assert_eq!(r["moved"], json!(true), "{r}");
    assert_keys(
        &r,
        &format!("{SYNC_KEYS} {SYNC_RUN_KEYS} {REMOTE_COPY_KEYS}"),
    );
    assert_eq!(w.events_after(since), SYNC_EVENTS);

    let since = w.last_event();
    let again = result(&w.card(Some(S_LEAD), &SYNC));
    assert_eq!(again["already_synced"], json!(true), "{again}");
    assert_keys(&again, SYNC_KEYS);
    assert_eq!(w.events_after(since), NO_EVENTS);
}

// ---- the git program that cannot start --------------------------------------------------------

#[test]
fn card_land_boundary_land_with_a_missing_git_keeps_its_text() {
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    let missing = w.scripts.path().join("no-such-git");
    let args = ["land", &card, "--head", &head, "--by", "leader"];
    assert_eq!(
        refusal(&w.card_by(&missing, None, &args, &[], None)),
        pair(
            "invalid_input",
            format!("card land refused: {NO_PROGRAM}; nothing was changed")
        )
    );
}

#[test]
fn card_land_boundary_batch_with_a_missing_git_keeps_its_text() {
    let b = batch_world();
    let args = strs(&b.args);
    let env = b.w.batch_env();
    let missing = b.w.scripts.path().join("no-such-git");
    assert_eq!(
        refusal(&b.w.card_by(&missing, Some(S_LEAD), &args, &env, None)),
        pair(
            "invalid_input",
            format!("card land-batch refused: {NO_PROGRAM}; nothing was changed")
        )
    );
    // The program disappears during the first join, so the `commit-tree` that follows fails.
    let vanishing = b.w.vanishing_git("merge-tree");
    assert_eq!(
        refusal(&b.w.card_by(&vanishing, Some(S_LEAD), &args, &env, None)),
        pair(
            "internal",
            format!(
                "join_failed: the merge commit of {} cannot be made: {NO_PROGRAM}",
                b.cards[1].0
            )
        )
    );
}

#[test]
fn card_land_boundary_sync_with_a_missing_git_keeps_its_text() {
    let w = World::new();
    diverge(&w);
    let missing = w.scripts.path().join("no-such-git");
    // The first git call is the source lookup, which does not pass git's own text on.
    assert_eq!(
        refusal(&w.card_by(&missing, Some(S_LEAD), &SYNC, &[], None)),
        pair(
            "invalid_input",
            "card land-sync refused: `hotfix` is not a local branch (refs/heads/hotfix names no \
             commit): a tag or a remote-tracking name is no source; nothing was changed"
        )
    );
    let vanishing = w.vanishing_git("merge-tree");
    assert_eq!(
        refusal(&w.card_by(&vanishing, Some(S_LEAD), &SYNC, &[], None)),
        pair(
            "invalid_input",
            format!(
                "card land-sync refused: join_failed: the merge commit cannot be made: \
                 {NO_PROGRAM}; nothing was changed"
            )
        )
    );
}

// ---- the git calls (AC-2) ---------------------------------------------------------------------

#[test]
fn card_land_boundary_git_calls_of_land() {
    let mut text = String::new();
    let land = |w: &World, session: Option<&str>, card: &str, head: &str, keep: bool| {
        let mut args = vec!["land", card, "--head", head, "--by", "leader"];
        if keep {
            args.push("--keep-open");
        }
        w.recorded(session, &args, &[], None)
    };

    // A stale head whose join is clean: the command builds the join, wide-checks it in a private
    // worktree through the seam check program and lands it as the registered leader
    // (SPEC-20261209-land-join-shared-files); a session that is not the leader's is refused
    // before the join is built.
    let w = World::new();
    w.assert_recorder_sees_the_planted_key();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    let (out, calls) = land(&w, None, &card, &head, false);
    assert!(
        refusal(&out)
            .1
            .contains("only the registered leader session"),
        "{}",
        said(&out)
    );
    text.push_str(&w.rendered(
        "refusal: the internal join needs the leader session",
        &calls,
        &[],
    ));
    w.pass(&card, &head, false);
    let check = w.script("land-join-check.sh", "#!/bin/sh\nexit 0\n");
    let (out, calls) = w.recorded(
        Some(S_LEAD),
        &["land", &card, "--head", &head, "--by", "leader"],
        &[("MOAI_TEST_LAND_CHECK", check.into_os_string())],
        None,
    );
    let r = result(&out);
    assert_eq!(&r["moved"], &json!(true), "{}", said(&out));
    assert_eq!(&r["closed"], &json!(true), "{r}");
    let join = r["join"].as_str().unwrap_or_default().to_string();
    assert_eq!(git(&w.project, &["rev-parse", "refs/heads/integ"]), join);
    assert_eq!(
        git(&w.project, &["rev-parse", &format!("{join}^1")]),
        tip,
        "the join's first parent is the tip"
    );
    text.push_str(&w.rendered("success: the internal join of a stale head", &calls, &[]));

    // A dated SPEC, a head that changes the scan table, `integ` checked out in a worktree.
    let w = World::new();
    let card = w.review_card("apps/a/", Some(DOCS_SPEC));
    let made = w.run(
        &real_git(),
        None,
        &["docs-inbox", DOCS_SPEC, "--project", &w.p],
        &[],
        None,
    );
    result(&made);
    let inbox = moai_cli::docs_capture::inbox_path(DOCS_SPEC);
    let page = fs::read_to_string(w.project.join(&inbox)).unwrap();
    let second = SCAN.replace("notes-rule", "second-rule");
    let table = format!("{{\"scans\": [{SCAN}, {second}]}}");
    let head = w.lane(
        &w.c0,
        &[
            ("tools/repo_scans.json", &table),
            ("notes/x.md", "x\n"),
            (&inbox, &page),
        ],
    );
    w.pass(&card, &head, true);
    let linked = w.check_out_integ();
    // Someone else's edit the move leaves alone, and an empty folder where it adds a file.
    fs::write(linked.join("a.txt"), "edited\n").unwrap();
    fs::create_dir_all(linked.join("notes/x.md")).unwrap();
    let (out, calls) = land(&w, Some(S_LEAD), &card, &head, false);
    let r = result(&out);
    assert_eq!(
        (&r["moved"], &r["closed"]),
        (&json!(true), &json!(true)),
        "{r}"
    );
    assert_eq!(r["worktree_follow"]["status"], "followed", "{r}");
    assert_eq!(r["worktree_follow"]["kept_changes"], 1, "{r}");
    text.push_str(&w.rendered(
        "success: followed worktree, dated SPEC, scan table",
        &calls,
        &[],
    ));
    let (out, calls) = land(&w, Some(S_LEAD), &card, &head, false);
    assert_eq!(result(&out)["already_done"], json!(true));
    text.push_str(&w.rendered("rerun of the same call", &calls, &[]));

    // A slice, then the same call with the worktree left on the old tip.
    let w = World::new();
    let card = w.review_card_open("apps/a/", None);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head, false);
    let linked = w.check_out_integ();
    let (out, calls) = land(&w, None, &card, &head, true);
    let r = result(&out);
    assert_eq!(r["worktree_follow"]["status"], "followed", "{r}");
    text.push_str(&w.rendered("slice: --keep-open", &calls, &[]));
    git(&linked, &["read-tree", "-m", "-u", &head, &w.c0]);
    fs::write(linked.join("a.txt"), "edited\n").unwrap();
    let (out, calls) = land(&w, None, &card, &head, true);
    let r = result(&out);
    assert_eq!(r["worktree_follow"]["status"], "finished", "{r}");
    text.push_str(&w.rendered("rerun of the slice: the worktree is behind", &calls, &[]));

    // A join that holds more than the merge of its parents, then the clean join.
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head, false);
    let both = w.lane(&tip, &[("notes/h.md", "h\n")]);
    let join = w.merge_commit(&both, &tip, &head);
    let more = w.lane(&both, &[("notes/extra.md", "e\n")]);
    let unclean = w.merge_commit(&more, &tip, &head);
    let (out, calls) = land(&w, Some(S_LEAD), &card, &unclean, false);
    assert!(
        refusal(&out).1.contains("not the clean merge"),
        "{}",
        said(&out)
    );
    text.push_str(&w.rendered("refusal: a join with more than the merge", &calls, &[]));
    let (out, calls) = land(&w, Some(S_LEAD), &card, &join, false);
    let r = result(&out);
    assert_eq!(r["audited_head"], json!(head), "{r}");
    text.push_str(&w.rendered("success: an audited join head", &calls, &[]));

    golden("land_git_calls.txt", &text);
}

#[test]
fn card_land_boundary_git_calls_of_land_batch() {
    let b = batch_world();
    let args = strs(&b.args);
    let (out, calls) = b.w.recorded(Some(S_LEAD), &args, &b.w.batch_env(), None);
    let r = result(&out);
    assert_eq!(r["landed"].as_array().unwrap().len(), 2, "{r}");
    assert_eq!(r["dropped"].as_array().unwrap().len(), 2, "{r}");
    let integ = git(&b.w.project, &["rev-parse", "refs/heads/integ"]);
    assert_ne!(integ, b.tip);
    for landed in r["landed"].as_array().unwrap() {
        assert_ne!(landed["candidate"], landed["head"], "both heads join: {r}");
    }
    golden(
        "land_batch_git_calls.txt",
        &b.w.rendered("drops and two joined heads", &calls, &[]),
    );
}

#[test]
fn card_land_boundary_git_calls_of_land_sync() {
    let w = World::new();
    diverge(&w);
    w.check_out_integ();
    let mut text = String::new();
    let (out, calls) = w.recorded(Some(S_LEAD), &SYNC, &w.red_sync_env(), None);
    assert!(refusal(&out).1.contains("check_failed"), "{}", said(&out));
    text.push_str(&w.rendered("refusal: check_failed", &calls, &[]));
    let (out, calls) = w.recorded(Some(S_LEAD), &SYNC, &[], None);
    let r = result(&out);
    assert_eq!(r["moved"], json!(true), "{r}");
    assert_eq!(r["worktree_follow"]["status"], "followed", "{r}");
    text.push_str(&w.rendered("success: followed worktree", &calls, &[]));
    let (out, calls) = w.recorded(Some(S_LEAD), &SYNC, &[], None);
    assert_eq!(result(&out)["already_synced"], json!(true));
    text.push_str(&w.rendered("already_synced", &calls, &[]));
    golden("land_sync_git_calls.txt", &text);
}

/// The calls of the landing helpers that other card commands reach: only these shapes are kept,
/// so a change of those commands' own git calls does not move this golden.
fn helper_calls(calls: Vec<Vec<String>>) -> Vec<Vec<String>> {
    calls
        .into_iter()
        .filter(|call| {
            let has = |word: &str| call.iter().any(|a| a == word);
            has("--batch-check")
                || has("--not")
                || call.iter().any(|a| a.starts_with("--max-count="))
                || (has("merge-base") && !has("--is-ancestor"))
                || (has("diff") && call.iter().any(|a| a.contains("..")))
        })
        .collect()
}

#[test]
fn card_land_boundary_git_calls_of_the_shared_helpers() {
    let mut text = String::new();

    // `card next` with a ready card that has a recorded head outside the tip and a SPEC.
    let w = World::new();
    let card = w.ready_card("apps/a/", Some(PLAIN_SPEC));
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.insert_event(&card, S_LEAD, "card.landed", json!({"head": head}));
    let (out, calls) = w.recorded(Some(S_A), &["next"], &[], None);
    let r = result(&out);
    assert_eq!(r["landing"]["checked"], json!(true), "{r}");
    let stdin: Vec<String> = fs::read_to_string(w.stdin_log())
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    text.push_str(&w.rendered("card next", &helper_calls(calls), &stdin));
    // The call that reads its standard input cannot start: the note says so.
    let vanishing = w.vanishing_git("refs/heads/integ^{commit}");
    let r = result(&w.card_by(&vanishing, Some(S_A), &["next"], &[], None));
    assert_eq!(
        r["landing"]["note"],
        json!(format!(
            "git proofs were only partly checked: {NO_PROGRAM}; the proofs found are listed"
        )),
        "{r}"
    );

    // `card drift --restore` (a preview) after the branch was moved by hand.
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    w.pass(&card, &head, false);
    result(&w.land(None, &card, &head));
    let hand = w.lane(&head, &[("notes/hand.md", "m\n")]);
    w.point("integ", &hand);
    let (out, calls) = w.recorded(None, &["drift", "--restore"], &[], None);
    let r = result(&out);
    assert_eq!(r["plan"]["drops_total"], json!(1), "{r}");
    text.push_str(&w.rendered("card drift --restore", &helper_calls(calls), &[]));

    // A hand-back note, which reads the files the head and the tip both changed.
    let w = World::new();
    let card = w.review_card("apps/a/", None);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let head = w.lane(&w.c0, &[("notes/h.md", "h\n")]);
    let linked = w.linked();
    git(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            linked.to_str().unwrap(),
            &head,
        ],
    );
    crate::ready_receipt::write_receipt(&linked, &head, "PASS");
    let note = format!("LANE-READY-INTEGRATION {card} head={head}\nleftovers: none\n");
    let args = ["note", &card, "--kind", "report"];
    let (out, calls) = w.recorded(Some(S_A), &args, &[], Some(&note));
    let r = result(&out);
    assert_eq!(r["tip_overlap"], json!([]), "{r}");
    text.push_str(&w.rendered(
        "card note LANE-READY-INTEGRATION",
        &helper_calls(calls),
        &[],
    ));

    golden("shared_git_calls.txt", &text);
}
