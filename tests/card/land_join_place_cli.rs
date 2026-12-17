//! SPEC-20261210-land-join-private-worktree: the private worktree of the join checks (the
//! stale-base join of `card land` and the wide check of `card land-batch`) is made outside the
//! primary checkout, in a per-run folder under the system temp, and the join tree's own
//! dependencies are installed at its root before the check; the logs, the slot log and the kept
//! failed-detail folder stay under `<project>/target/land-batch/`, the refusals name the kept
//! folder, and the cleanup removes the workshop and nothing else.
//!
//! A throwaway repository (the primary checkout stand-in, carrying an old untracked
//! `node_modules`), a throwaway HOME, a folder passed as the child's TMPDIR that stands for the
//! system temp, and shell scripts as the check and install programs: no real bun, npm, pnpm or
//! yarn runs and no network is touched. The probe script walks up from where it runs, reads the
//! first `node_modules` it meets and exits 0 on a fresh marker, 3 on a stale one — so every test
//! sees which tree the module resolution of the check lands in.
#![cfg(unix)]

use crate::common;
use common::home::TempHome;
use moai_cli::ledger;
use moai_cli::spec_doc;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_AUD: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
/// The worktree key the fixture commits are signed with.
const WORKTREE_KEY: &str = "0123456789ab";
/// The draft SPEC every fixture card names; the join commits are named for it.
const SPEC: &str = "SPEC-20261210-join-place";
/// The one scan of the fixture table: its scope covers the `notes/` prefix only, so the app
/// folders and lockfiles the fixture heads add ask for no scan.
const SCAN: &str = "{\"id\": \"notes-rule\", \"always\": true, \"tests\": [\"tests/notes.rs::notes_rule\"], \"checks\": [\"cargo test --offline --locked --test notes notes_rule\"], \"rules\": [\"tests/notes.rs\"], \"scope\": [{\"prefix\": \"notes/\", \"suffixes\": [\".md\"]}], \"rejects\": \"a note the rule refuses\"}";

/// The check program of every join run (the seams `MOAI_TEST_LAND_CHECK` and
/// `MOAI_TEST_LAND_BATCH_CHECK` name it): it logs where it ran and which `node_modules` the
/// upward walk first met, and exits 3 only on a stale marker. No marker at all is a pass.
const PROBE: &str = r#"#!/bin/sh
dir=$(pwd)
hit=none
marker=none
while :; do
  if [ -d "$dir/node_modules" ]; then
    hit=$dir
    if [ -e "$dir/node_modules/fresh-marker.txt" ]; then marker=fresh; break; fi
    if [ -e "$dir/node_modules/stale-marker.txt" ]; then marker=stale; break; fi
  fi
  if [ "$dir" = / ]; then break; fi
  dir=$(dirname "$dir")
done
echo "check $1 pwd=$(pwd) hit=$hit marker=$marker" >> "$PROBE_LOG"
if [ "$marker" = stale ]; then exit 3; fi
exit 0
"#;

/// The install program the `MOAI_TEST_LAND_INSTALL` seam names instead of the real tool: it
/// writes the join tree's own dependencies at its working folder, the workshop root.
const INSTALL_OK: &str = r#"#!/bin/sh
echo "install pwd=$(pwd)" >> "$INSTALL_LOG"
mkdir -p node_modules
echo fresh > node_modules/fresh-marker.txt
exit 0
"#;

/// An install program that fails, the way a broken tool run does.
const INSTALL_FAIL: &str = r#"#!/bin/sh
exit 7
"#;

/// A check program that fails after leaving the log folder a failed run keeps, the way the wide
/// check's own step logs are kept for the operator.
const FAIL_KEEPING_LOGS: &str = r#"#!/bin/sh
LAST="${1#*..}"
H=$(printf %s "$LAST" | cut -c1-12)
mkdir -p "target/check-affected-$H"
echo "        FAIL [   0.1s] demo::case" > "target/check-affected-$H/06-test.log"
echo "check $1 pwd=$(pwd)" >> "$PROBE_LOG"
exit 3
"#;

/// A check program that litters its working folder the way a real check does: a plain folder, a
/// build output and two links (one that points outside, one that dangles). The cleanup must take
/// the whole folder and stop at its edge.
const WORKSHOP_JUNK: &str = r#"#!/bin/sh
mkdir -p plain/nested target/out
echo y > plain/nested/f.txt
echo x > target/out/a.bin
ln -s "$OUTSIDE_FILE" link-file
ln -s /nonexistent/dangling dangling-link
echo "junk pwd=$(pwd)" >> "$PROBE_LOG"
exit 0
"#;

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

/// Every entry under `root` (links not followed): relative path, kind, size, and for a file the
/// bytes and for a link the target. Sorted, so two snapshots compare equal only when nothing
/// under the root was added, removed or changed.
fn snapshot(root: &Path) -> Vec<(String, String, u64, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, String, u64, Vec<u8>)>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let m = fs::symlink_metadata(&p).unwrap();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            if m.file_type().is_symlink() {
                let target = fs::read_link(&p).unwrap().to_string_lossy().into_owned();
                out.push((rel, "link".into(), 0, target.into_bytes()));
            } else if m.is_dir() {
                out.push((rel.clone(), "dir".into(), 0, Vec::new()));
                walk(root, &p, out);
            } else {
                out.push((rel, "file".into(), m.len(), fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// The physical form of a temp folder's path: `pwd` in a shell names resolved folders, and on
/// macOS the system temp is reached through a link (`/var` to `/private/var`), so every path a
/// test compares against the scripts' `pwd` output is canonicalized first.
fn physical(root: &Path) -> PathBuf {
    root.canonicalize().unwrap()
}

struct World {
    home: TempHome,
    project: PathBuf,
    p: String,
    scripts: tempfile::TempDir,
    /// The first commit; `integ` starts on it.
    c0: String,
    /// Environment every `moai` child of the world gets besides its clean one.
    extra_env: RefCell<Vec<(&'static str, OsString)>>,
}

impl World {
    /// A repository with the draft SPEC and a scan table, a registered leader session, and an old
    /// untracked `node_modules` at the root: what the module resolution of an in-checkout check
    /// worktree would reach by walking up, and what an outside workshop must not reach.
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
        // A root `Cargo.toml` makes the fixture a Rust repository, so the wide run plans the
        // (fake) cargo steps of the check instead of the profile's declared checks.
        fs::write(project.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::create_dir_all(project.join("tools")).unwrap();
        fs::write(
            project.join("tools/repo_scans.json"),
            format!("{{\"scans\": [{SCAN}]}}"),
        )
        .unwrap();
        let dir = project.join(spec_doc::SPECS_DIR).join(SPEC);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("spec.md"), spec_text(SPEC)).unwrap();
        git(
            &project,
            &["add", "a.txt", "Cargo.toml", "tools", spec_doc::SPECS_DIR],
        );
        git(&project, &["commit", "-q", "-m", "init"]);
        let c0 = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", "refs/heads/integ", &c0]);
        // The old dependencies of the primary checkout: untracked and excluded, so no worktree
        // of the repository carries them and only a walk that leaves the join tree meets them.
        fs::create_dir_all(project.join("node_modules")).unwrap();
        fs::write(
            project.join("node_modules/stale-marker.txt"),
            "the old dependency\n",
        )
        .unwrap();
        let exclude = project.join(".git/info/exclude");
        let mut ignored = fs::read_to_string(&exclude).unwrap_or_default();
        ignored.push_str("target/\nnode_modules/\n");
        fs::write(&exclude, ignored).unwrap();
        let scripts = tempfile::Builder::new()
            .prefix("moai-test-land-place-")
            .tempdir()
            .unwrap();
        let w = World {
            p: project.to_str().unwrap().to_string(),
            home,
            project,
            scripts,
            c0,
            extra_env: RefCell::new(Vec::new()),
        };
        let out = w.run(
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
        );
        assert_eq!(out.status.code(), Some(0), "{}", said(&out));
        w
    }

    // ---- the moai child ----------------------------------------------------------------------

    /// One `moai` child in the project folder with a clean environment: the git of the machine,
    /// a PATH of system folders only, and `extra` on top.
    fn run(&self, session: Option<&str>, args: &[&str], extra: &[(&str, OsString)]) -> Output {
        let path = std::env::join_paths([
            real_git().parent().unwrap().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ])
        .unwrap();
        let mut cmd = self.home.command(args);
        cmd.current_dir(&self.project)
            .env("MOAI_GIT_BIN", real_git())
            .env("PATH", path);
        for (key, value) in self.extra_env.borrow().iter() {
            cmd.env(key, value);
        }
        for (key, value) in extra {
            cmd.env(key, value);
        }
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.stdin(Stdio::null());
        cmd.output().expect("run moai")
    }

    /// `moai card <args> --project <project>` with the profile written last.
    fn card_by(&self, session: Option<&str>, args: &[&str], extra: &[(&str, OsString)]) -> Output {
        let profile = json!({
            "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
            "development_methods": ["sdd"], "hosts": ["claude"],
            "work_flow": {"flow": "m-flow", "integration_branch": "integ"}
        });
        let cfg = moai_cli::state_root::path(&self.project, "project.yaml");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, profile.to_string()).unwrap();
        let mut all = vec!["card"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--project", &self.p]);
        self.run(session, &all, extra)
    }

    fn card(&self, session: Option<&str>, args: &[&str]) -> Output {
        self.card_by(session, args, &[])
    }

    /// `card land` of a stale head, the internal join, with the seam programs of `extra`.
    fn land(&self, card: &str, head: &str, extra: &[(&str, OsString)]) -> Output {
        self.card_by(
            Some(S_LEAD),
            &["land", card, "--head", head, "--by", "leader"],
            extra,
        )
    }

    /// `card land-batch` of two pairs as the leader session, with the seam programs of `extra`.
    fn batch(&self, pairs: &[(&str, &str)], extra: &[(&str, OsString)]) -> Output {
        let joined: Vec<String> = pairs.iter().map(|(c, h)| format!("{c}={h}")).collect();
        let mut args = vec!["land-batch"];
        args.extend(joined.iter().map(String::as_str));
        args.extend(["--by", "leader"]);
        self.card_by(Some(S_LEAD), &args, extra)
    }

    // ---- the scripts -------------------------------------------------------------------------

    fn script(&self, name: &str, text: &str) -> PathBuf {
        let path = self.scripts.path().join(name);
        common::write_executable(&path, text);
        path
    }

    fn probe_env(&self, log: &Path) -> Vec<(&'static str, OsString)> {
        let probe = self.script("probe.sh", PROBE);
        vec![
            ("MOAI_TEST_LAND_CHECK", probe.clone().into_os_string()),
            ("MOAI_TEST_LAND_BATCH_CHECK", probe.into_os_string()),
            ("PROBE_LOG", log.as_os_str().to_os_string()),
        ]
    }

    fn install_env(&self, program: &Path, log: &Path) -> Vec<(&'static str, OsString)> {
        vec![
            ("MOAI_TEST_LAND_INSTALL", program.as_os_str().to_os_string()),
            ("INSTALL_LOG", log.as_os_str().to_os_string()),
        ]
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

    fn point(&self, branch: &str, commit: &str) {
        git(
            &self.project,
            &["update-ref", &format!("refs/heads/{branch}"), commit],
        );
    }

    /// The commit `integ` points at now.
    fn integ(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/integ"])
    }

    /// A stale head on `c0` that adds `files`, with a card and an independent PASS of the head.
    /// The card is answered as (card, head); `integ` stays where it was, so the head is joined.
    fn stale_join_pair(&self, files: &[(&str, &str)]) -> (String, String) {
        let card = self.review_card("apps/a/", Some(SPEC));
        let head = self.lane(&self.c0, files);
        self.pass(&card, &head);
        (card, head)
    }

    /// Two cards whose lane heads each add their own app file, and `bun.lock` when `lockfile`;
    /// both are passed by the reviewer. The heads stand on `c0`, so the first lands as it is and
    /// the second is joined.
    fn app_heads(&self, lockfile: bool) -> Vec<(String, String)> {
        (0..2)
            .map(|n| {
                let card = self.review_card(&format!("apps/{n}/"), Some(SPEC));
                let mut files: Vec<(String, String)> =
                    vec![(format!("apps/www/main{n}.html"), "w\n".to_string())];
                if lockfile {
                    files.push(("bun.lock".to_string(), "{}\n".to_string()));
                }
                let refs: Vec<(&str, &str)> = files
                    .iter()
                    .map(|(p, c)| (p.as_str(), c.as_str()))
                    .collect();
                let head = self.lane(&self.c0, &refs);
                self.pass(&card, &head);
                (card, head)
            })
            .collect()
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

    /// The state row of the card.
    fn card_state(&self, card: &str) -> String {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        l.conn()
            .query_row(
                "SELECT state FROM card WHERE card_id = ?1",
                [card.trim_start_matches("C-").parse::<i64>().unwrap()],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// A ready card with one criterion the lane recorded met, linked to `spec`, sent to review.
    fn review_card(&self, scope: &str, spec: Option<&str>) -> String {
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
            self.insert_event(
                &name,
                S_LEAD,
                "card.spec",
                json!({"from": null, "to": spec}),
            );
        }
        result(&self.card(None, &["ready", &name]));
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

    /// An independent tier 0 PASS of `head`, recorded the way `card verdict` writes one.
    fn pass(&self, card: &str, head: &str) {
        self.insert_event(
            card,
            S_AUD,
            "card.verdict",
            json!({
                "head": head, "base": self.c0, "verdict": "pass", "tier": 0,
                "evidence": "the fixture's evidence",
                "receipt": {"head": head, "steps": [{"name": "fixture", "exit": 0}]},
                "reviewer": S_AUD,
            }),
        );
    }

    // ---- the wide run's fakes ----------------------------------------------------------------

    /// A fake `cargo` first on the PATH of every `moai` child, so this program's own wide check
    /// runs end to end on the join: only the cargo steps are replaced. The machine numbers are
    /// the debug-only roomy seam, so the real disk and memory never decide the outcome.
    fn fake_cargo(&self) {
        let bin = self.scripts.path().join("fakes");
        fs::create_dir_all(&bin).unwrap();
        let calls = self.scripts.path().join("cargo-calls.log");
        let script = bin.join("cargo");
        fs::write(
            &script,
            "#!/bin/sh\necho \"cargo $*\" >> \"$FAKE_CARGO_CALLS\"\nexit 0\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let git_dir = real_git().parent().unwrap().to_path_buf();
        let path = std::env::join_paths([
            bin,
            git_dir,
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ])
        .unwrap();
        let mut env = self.extra_env.borrow_mut();
        env.push(("PATH", path));
        env.push(("FAKE_CARGO_CALLS", calls.into_os_string()));
        env.push(("MOAI_TEST_MACHINE", "free_gb=1000,swap_pct=0".into()));
    }

    /// Rewrites the fake `cargo`: it still logs its arguments, then runs `body` and exits 0
    /// unless the body ended it.
    fn fake_cargo_doing(&self, body: &str) {
        let script = self.scripts.path().join("fakes").join("cargo");
        fs::write(
            &script,
            format!("#!/bin/sh\necho \"cargo $*\" >> \"$FAKE_CARGO_CALLS\"\n{body}\nexit 0\n"),
        )
        .unwrap();
    }

    /// The default slot folder of this world's HOME, with a limits file of `max` slots and no
    /// machine limit.
    fn slots(&self, max: usize) -> PathBuf {
        let dir = self
            .home
            .path()
            .join(".cache")
            .join("moai")
            .join("heavy-slots");
        fs::create_dir_all(&dir).unwrap();
        let limits = json!({
            "max": max, "min_free_gb": 0, "max_swap_pct": 100, "min_mem_free_pct": 0,
        });
        fs::write(
            dir.join(moai_cli::heavy_slot::LIMITS_FILE),
            limits.to_string(),
        )
        .unwrap();
        dir
    }

    // ---- the answer's rows -------------------------------------------------------------------

    /// The rows a probe, install or junk log holds: (the first word, the working folder, the hit
    /// folder, the marker), one per line. A check row carries the range before the fields; an
    /// install or junk row carries no hit and no marker.
    fn rows(log: &Path) -> Vec<(String, String, String, String)> {
        let text = fs::read_to_string(log).unwrap_or_else(|e| panic!("{}: {e}", log.display()));
        text.lines()
            .map(|l| {
                let parts: Vec<&str> = l.split_whitespace().collect();
                assert!(!parts.is_empty(), "{l}");
                let field = |name: &str| {
                    let marker = format!("{name}=");
                    parts
                        .iter()
                        .find(|p| p.starts_with(&marker))
                        .map(|p| p[marker.len()..].to_string())
                        .unwrap_or_else(|| "none".to_string())
                };
                (
                    parts[0].to_string(),
                    field("pwd"),
                    field("hit"),
                    field("marker"),
                )
            })
            .collect()
    }

    /// The folders under `<project>/target/land-batch/` whose name ends in `-failed`.
    fn kept_folders(&self) -> Vec<String> {
        let base = self.project.join("target").join("land-batch");
        let Ok(entries) = fs::read_dir(&base) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with("-failed"))
            .collect();
        names.sort();
        names
    }
}

fn spec_text(id: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: \"Join place fixture\"\nstatus: draft\nrevision: 1\ncreated: \
         2026-12-10\n---\n\n# Join place fixture\n\n## Intent\n\nLogins fail.\n\n## \
         Requirements\n\n- REQ-1: When a user sends a valid password, the server shall accept \
         the login. · failure: none\n\n## Acceptance\n\n- AC-1 (REQ-1): it logs in · verify: \
         `cargo test --test login`\n\n## Result\n\n- AC-1 (REQ-1): met · evidence: the fixture \
         test\n\n## Scope\n\n- write: `src/login.rs`\n\n## Plan\n\n1. Fix \
         it.\n"
    )
}

// ---- AC-1: the workshop of a wide run is outside, the logs stay in the project -----------------

/// SPEC-20261210-land-join-private-worktree AC-1 (REQ-1, REQ-3): a wide run of the batch makes
/// its private worktree in a per-run folder under the system temp (never under the primary
/// checkout), moves that one folder to each join, removes it when the batch ends, and keeps the
/// run log, the slot log and the kept failed-detail folder under
/// `<project>/target/land-batch/` with today's names.
#[test]
fn workshop_the_wide_run_works_outside_the_checkout_and_keeps_the_logs_in_the_project() {
    let w = World::new();
    w.fake_cargo();
    // The first run fails on the head that carries the poisoned app file, so a failed-detail
    // folder is kept; the halved set and the lone head then run in the same workshop. Every
    // cargo call records the folder it ran in, the way the check's steps answer `pwd`.
    w.fake_cargo_doing(
        "echo \"run pwd=$(pwd)\" >> \"$WORK_LOG\"\nif [ -e apps/www/poison.html ]; then exit 1; fi",
    );
    w.slots(2);
    let cards = [
        w.review_card("apps/0/", Some(SPEC)),
        w.review_card("apps/1/", Some(SPEC)),
    ];
    let heads: Vec<String> = (0..2)
        .map(|n| {
            let files = if n == 1 {
                vec![("apps/www/poison.html", "bad\n")]
            } else {
                vec![("apps/www/main0.html", "ok\n")]
            };
            let head = w.lane(&w.c0, &files);
            w.pass(&cards[n], &head);
            head
        })
        .collect();
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    let work_log = w.scripts.path().join("work.log");
    let extra = vec![
        ("TMPDIR", tmp.clone().into_os_string()),
        ("WORK_LOG", work_log.clone().into_os_string()),
    ];

    let r = result(&w.batch(&[(&cards[0], &heads[0]), (&cards[1], &heads[1])], &extra));

    // One head landed, the poisoned head left with the check's own reason.
    let logs: Vec<String> = r["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|run| {
            let log = PathBuf::from(run["log"].as_str().unwrap_or_else(|| panic!("{run}")));
            fs::read_to_string(log).unwrap_or_default()
        })
        .collect();
    assert_eq!(
        r["landed"].as_array().unwrap().len(),
        1,
        "one head lands: {} {r}",
        logs.join(" | ")
    );
    assert_eq!(r["dropped"].as_array().unwrap().len(), 1, "{r}");
    assert!(r.get("worktree_left").is_none(), "{r}");

    // The run rows: one workshop folder for every run of the batch, under the child's temp and
    // never under the primary checkout.
    let rows: Vec<String> = fs::read_to_string(&work_log)
        .unwrap()
        .lines()
        .map(|l| {
            l.split_whitespace()
                .nth(1)
                .expect("a working folder word")
                .trim_start_matches("pwd=")
                .to_string()
        })
        .collect();
    assert!(!rows.is_empty(), "the fake cargo ran: {}", r);
    for row in &rows {
        assert!(
            Path::new(row).starts_with(&tmp),
            "the workshop is under the system temp: {row}"
        );
        assert!(
            !Path::new(row).starts_with(&w.project),
            "the workshop is outside the primary checkout: {row}"
        );
        assert!(
            !Path::new(row).starts_with(w.project.join("target").join("land-batch")),
            "the workshop is not under target/land-batch: {row}"
        );
    }
    assert!(
        rows.windows(2).all(|pair| pair[0] == pair[1]),
        "one workshop folder for every check: {rows:?}"
    );

    // The logs and the kept folder stay in the project, under today's names.
    let base = w.project.join("target").join("land-batch");
    let first = &r["runs"][0];
    let log = PathBuf::from(first["log"].as_str().unwrap_or_else(|| panic!("{first}")));
    assert!(log.starts_with(&base), "{}", log.display());
    assert!(log.is_file(), "{}", log.display());
    let range = first["range"].as_str().unwrap_or_else(|| panic!("{first}"));
    let join12 = range.split("..").nth(1).unwrap().get(..12).unwrap();
    let slot_log = base.join(format!("{join12}-slot.log"));
    assert!(slot_log.is_file(), "{}", slot_log.display());
    let kept = base.join(format!("{join12}-1-failed"));
    assert!(kept.is_dir(), "{}", kept.display());
    // The kept folder holds the step logs the run wrote (their names carry the plan's step
    // numbers), not the empty shell of a move.
    assert!(
        fs::read_dir(&kept)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.path().extension().is_some_and(|x| x == "log")),
        "{}",
        kept.display()
    );
    // No worktree folder is left under the project's own base, and the workshop folder is gone.
    assert!(
        !fs::read_dir(&base)
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy() == format!("{join12}-1")),
        "the worktree folder of the run stays under target/land-batch"
    );
    assert!(
        !Path::new(&rows[0]).exists(),
        "the workshop folder is removed when the batch ends: {}",
        rows[0]
    );
    let listed = git(&w.project, &["worktree", "list"]);
    assert_eq!(listed.lines().count(), 1, "{listed}");
}

// ---- SPEC-20261214-land-check-environment -------------------------------------------------------

/// The session id `CODEX_THREAD_ID` carries in the tests of the check environment.
const S_CODEX: &str = "eeeeeeee-0000-4000-8000-00000000000e";

/// A check program that records where it ran and which session variables it was given.
const ENV_PROBE: &str = r#"#!/bin/sh
echo "check pwd=$(pwd) session=${CLAUDE_CODE_SESSION_ID-unset} codex=${CODEX_THREAD_ID-unset}" >> "$PROBE_LOG"
exit 0
"#;

/// [`INSTALL_OK`] that records the session variables too.
const ENV_INSTALL: &str = r#"#!/bin/sh
echo "install pwd=$(pwd) session=${CLAUDE_CODE_SESSION_ID-unset} codex=${CODEX_THREAD_ID-unset}" >> "$INSTALL_LOG"
mkdir -p node_modules
echo fresh > node_modules/fresh-marker.txt
exit 0
"#;

impl World {
    /// The world of a project whose root holds no `node_modules`, the way a Rust project does.
    fn without_root_modules() -> Self {
        let w = World::new();
        fs::remove_dir_all(w.project.join("node_modules")).unwrap();
        w
    }

    /// The folder the per-run workshops stand in when the root holds no `node_modules`.
    fn workshops_in_target(&self) -> PathBuf {
        physical(&self.project).join("target").join("land-workshop")
    }

    /// The sessions the ledger's landing rows of `card` name.
    fn landers(&self, card: &str) -> Vec<String> {
        let l = ledger::open_read_only(self.home.path(), "demo").unwrap();
        let mut stmt = l
            .conn()
            .prepare("SELECT actor FROM event WHERE card_id = ?1 AND kind = 'card.landed'")
            .unwrap();
        stmt.query_map(
            [card.trim_start_matches("C-").parse::<i64>().unwrap()],
            |r| r.get(0),
        )
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }
}

/// `pwd` is a tree inside a per-run `moai-land-workshop-` folder of the project's
/// `target/land-workshop/`; the per-run folder is answered.
fn assert_in_the_projects_workshops(w: &World, pwd: &str) -> PathBuf {
    let run = Path::new(pwd).parent().unwrap().to_path_buf();
    assert_eq!(
        run.parent().unwrap(),
        w.workshops_in_target(),
        "the workshop is under <project>/target/land-workshop/: {pwd}"
    );
    assert!(
        run.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("moai-land-workshop-"),
        "{pwd}"
    );
    run
}

/// SPEC-20261214-land-check-environment AC-1 (REQ-1, REQ-6): with no `node_modules` at the root,
/// the check of a single landing runs under `<project>/target/land-workshop/`, and the run removes
/// its own folder and nothing else: a neighbour folder stays, and a link the check left in its
/// tree is not followed out of it.
#[test]
fn land_check_env_a_single_land_checks_under_target_and_removes_only_its_run_folder() {
    let w = World::without_root_modules();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let neighbour = w.workshops_in_target().join("someone-elses");
    fs::create_dir_all(&neighbour).unwrap();
    fs::write(neighbour.join("keep.txt"), "kept\n").unwrap();
    let outside = w.scripts.path().join("outside.txt");
    fs::write(&outside, "untouched\n").unwrap();
    let probe_log = w.scripts.path().join("probe.log");
    let junk = w.script("junk.sh", WORKSHOP_JUNK);
    let extra = vec![
        ("MOAI_TEST_LAND_CHECK", junk.into_os_string()),
        ("PROBE_LOG", probe_log.clone().into_os_string()),
        ("OUTSIDE_FILE", outside.clone().into_os_string()),
    ];
    let before = snapshot(&w.workshops_in_target());

    let out = w.land(&card, &head, &extra);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert_eq!(envelope(&out)["result"]["moved"], json!(true));

    let rows = World::rows(&probe_log);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let run = assert_in_the_projects_workshops(&w, &rows[0].1);
    assert!(!run.exists(), "the run folder stays: {}", run.display());
    assert_eq!(
        snapshot(&w.workshops_in_target()),
        before,
        "only the run's own folder is removed"
    );
    assert_eq!(fs::read_to_string(&outside).unwrap(), "untouched\n");
    let listed = git(&w.project, &["worktree", "list"]);
    assert_eq!(listed.lines().count(), 1, "{listed}");
}

/// SPEC-20261214-land-check-environment AC-1 (REQ-1, REQ-6): the batch's local check and its
/// dependency install run in the same per-run folder under the project's `target/`.
#[test]
fn land_check_env_the_batch_checks_under_target() {
    let w = World::without_root_modules();
    let cards = w.app_heads(true);
    let probe_log = w.scripts.path().join("probe.log");
    let install_log = w.scripts.path().join("install.log");
    let install = w.script("install.sh", INSTALL_OK);
    let mut extra = w.probe_env(&probe_log);
    extra.extend(w.install_env(&install, &install_log));

    let r = result(&w.batch(
        &[(&cards[0].0, &cards[0].1), (&cards[1].0, &cards[1].1)],
        &extra,
    ));

    assert_eq!(r["landed"].as_array().unwrap().len(), 2, "{r}");
    let rows = World::rows(&probe_log);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].3, "fresh", "{rows:?}");
    assert_eq!(World::rows(&install_log)[0].1, rows[0].1);
    let run = assert_in_the_projects_workshops(&w, &rows[0].1);
    assert!(!run.exists(), "the run folder stays: {}", run.display());
}

/// SPEC-20261214-land-check-environment AC-1 (REQ-2): a per-run folder that cannot be made under
/// `target/land-workshop/` refuses the run as `check_not_started`, with the system temp never
/// taken in its place and nothing landed, for the batch and the single landing.
#[test]
fn land_check_env_a_workshop_folder_that_cannot_be_made_under_target_refuses_the_run() {
    let w = World::without_root_modules();
    let cards = w.app_heads(false);
    fs::create_dir_all(w.project.join("target")).unwrap();
    fs::write(w.project.join("target").join("land-workshop"), "a file\n").unwrap();
    let probe_log = w.scripts.path().join("probe.log");
    let extra = w.probe_env(&probe_log);
    let before = w.integ();

    let r = result(&w.batch(
        &[(&cards[0].0, &cards[0].1), (&cards[1].0, &cards[1].1)],
        &extra,
    ));
    assert_eq!(r["stopped"]["code"], json!("check_not_started"), "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");

    let (_, message) = refusal(&w.land(&cards[0].0, &cards[0].1, &extra));
    assert!(message.contains("check_not_started"), "{message}");
    assert!(
        message.contains("the workshop folder cannot be made"),
        "{message}"
    );
    assert_eq!(w.integ(), before, "a refused run moved integ");
    assert!(!probe_log.exists(), "no check ran: {}", probe_log.display());
}

/// SPEC-20261214-land-check-environment AC-2 (REQ-3): with a `node_modules` at the root, the
/// workshop stays under the system temp, outside the primary checkout.
#[test]
fn land_check_env_a_root_node_modules_keeps_the_system_temp() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    let probe_log = w.scripts.path().join("probe.log");
    let mut extra = w.probe_env(&probe_log);
    extra.push(("TMPDIR", tmp.clone().into_os_string()));

    let out = w.land(&card, &head, &extra);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));

    let rows = World::rows(&probe_log);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(Path::new(&rows[0].1).starts_with(&tmp), "{rows:?}");
    assert!(
        !Path::new(&rows[0].1).starts_with(physical(&w.project)),
        "{rows:?}"
    );
    assert!(!w.workshops_in_target().exists());
}

/// SPEC-20261214-land-check-environment AC-2 (REQ-3): the entry at the root is what counts, a
/// link included, whether or not it leads anywhere.
#[test]
fn land_check_env_a_node_modules_link_keeps_the_system_temp() {
    let w = World::without_root_modules();
    std::os::unix::fs::symlink("/nonexistent/modules", w.project.join("node_modules")).unwrap();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    let probe_log = w.scripts.path().join("probe.log");
    let mut extra = w.probe_env(&probe_log);
    extra.push(("TMPDIR", tmp.clone().into_os_string()));

    let out = w.land(&card, &head, &extra);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));

    let rows = World::rows(&probe_log);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(Path::new(&rows[0].1).starts_with(&tmp), "{rows:?}");
    assert!(!w.workshops_in_target().exists());
}

/// SPEC-20261214-land-check-environment AC-3 (REQ-4, REQ-5): the dependency install and the check
/// program of a landing see neither session variable, and the landing is still recorded under the
/// caller's session.
#[test]
fn land_check_env_the_install_and_the_check_program_see_no_session() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n"), ("bun.lock", "{}\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let probe_log = w.scripts.path().join("probe.log");
    let install_log = w.scripts.path().join("install.log");
    let check = w.script("env-probe.sh", ENV_PROBE);
    let install = w.script("env-install.sh", ENV_INSTALL);
    let mut extra = w.install_env(&install, &install_log);
    extra.push(("MOAI_TEST_LAND_CHECK", check.into_os_string()));
    extra.push(("PROBE_LOG", probe_log.clone().into_os_string()));
    extra.push(("CODEX_THREAD_ID", S_CODEX.into()));

    let out = w.land(&card, &head, &extra);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));

    for (step, log) in [("install", &install_log), ("check", &probe_log)] {
        let text = fs::read_to_string(log).unwrap();
        assert_eq!(text.lines().count(), 1, "{step}: {text}");
        assert!(
            text.trim_end().ends_with("session=unset codex=unset"),
            "the {step} saw a session: {text}"
        );
    }
    assert_eq!(w.landers(&card), [S_LEAD], "the landing lost its session");
    let message = git(&w.project, &["log", "-1", "--format=%B", "integ"]);
    assert!(
        message.contains(&format!("Moai-Session: {S_LEAD}:")),
        "{message}"
    );
}

/// SPEC-20261214-land-check-environment AC-3 (REQ-4, REQ-5): the steps of this program's own wide
/// run see neither session variable, and the heads still land under the caller's session.
#[test]
fn land_check_env_the_steps_of_the_wide_run_see_no_session() {
    let w = World::new();
    w.fake_cargo();
    w.fake_cargo_doing(
        "echo \"step session=${CLAUDE_CODE_SESSION_ID-unset} codex=${CODEX_THREAD_ID-unset}\" >> \"$WORK_LOG\"",
    );
    w.slots(2);
    let cards = w.app_heads(false);
    let work_log = w.scripts.path().join("work.log");
    let extra = vec![
        ("WORK_LOG", work_log.clone().into_os_string()),
        ("CODEX_THREAD_ID", S_CODEX.into()),
    ];

    let r = result(&w.batch(
        &[(&cards[0].0, &cards[0].1), (&cards[1].0, &cards[1].1)],
        &extra,
    ));

    assert_eq!(r["landed"].as_array().unwrap().len(), 2, "{r}");
    let text = fs::read_to_string(&work_log).unwrap();
    assert!(!text.is_empty(), "the fake cargo never ran: {r}");
    for line in text.lines() {
        assert_eq!(line, "step session=unset codex=unset", "{text}");
    }
    for (card, _) in &cards {
        assert_eq!(w.landers(card), [S_LEAD], "{card} lost its session");
    }
}

/// SPEC-20261210-land-join-private-worktree AC-1 (REQ-2): a workshop folder that cannot be made
/// under the system temp refuses the run as `check_not_started`, with nothing landed and the
/// branch where it was.
#[test]
fn workshop_a_workshop_folder_that_cannot_be_made_refuses_the_run() {
    let w = World::new();
    let cards = w.app_heads(false);
    let probe_log = w.scripts.path().join("probe.log");
    let mut extra = w.probe_env(&probe_log);
    // A temp folder that does not exist: the workshop cannot be made under it.
    extra.push((
        "TMPDIR",
        w.scripts.path().join("no-such-temp").into_os_string(),
    ));
    let before = w.integ();

    let r = result(&w.batch(
        &[(&cards[0].0, &cards[0].1), (&cards[1].0, &cards[1].1)],
        &extra,
    ));

    assert_eq!(r["stopped"]["code"], json!("check_not_started"), "{r}");
    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(w.integ(), before, "the refused run moved integ");
    assert!(!probe_log.exists(), "no check ran: {}", probe_log.display());
}

// ---- AC-2: the resolution ends at the workshop's own dependencies -------------------------------

/// SPEC-20261210-land-join-private-worktree AC-2 (REQ-5, REQ-7): the join check passes on the
/// workshop's own dependencies — the upward walk's first `node_modules` is the workshop root,
/// where the install step of the placement ran — and the install ran once for the placement,
/// not once per check.
#[test]
fn resolution_the_join_check_resolves_the_workshops_own_dependencies() {
    let w = World::new();
    let cards = w.app_heads(true);
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    let probe_log = w.scripts.path().join("probe.log");
    let install_log = w.scripts.path().join("install.log");
    let install = w.script("install.sh", INSTALL_OK);
    let mut extra = w.probe_env(&probe_log);
    extra.extend(w.install_env(&install, &install_log));
    extra.push(("TMPDIR", tmp.clone().into_os_string()));

    let r = result(&w.batch(
        &[(&cards[0].0, &cards[0].1), (&cards[1].0, &cards[1].1)],
        &extra,
    ));

    assert_eq!(
        r["landed"].as_array().unwrap().len(),
        2,
        "both heads land on the workshop's own dependencies: {r}"
    );
    let rows = World::rows(&probe_log);
    assert_eq!(rows.len(), 1, "one check run: {rows:?}");
    let (kind, pwd, hit, marker) = &rows[0];
    assert_eq!(kind, "check", "{rows:?}");
    assert_eq!(marker, "fresh", "the workshop's own marker: {rows:?}");
    assert_eq!(
        hit, pwd,
        "the first node_modules is at the tree root: {rows:?}"
    );
    assert!(
        Path::new(pwd).starts_with(&tmp),
        "the resolution ends inside the workshop, under the system temp: {pwd}"
    );
    let installed = World::rows(&install_log);
    assert_eq!(
        installed.len(),
        1,
        "one install for the one placement, not one per check: {installed:?}"
    );
    assert_eq!(&installed[0].1, pwd, "the install ran at the workshop root");
}

/// SPEC-20261210-land-join-private-worktree AC-2 (REQ-5): when the only `node_modules` the walk
/// can reach holds the old marker, the join check fails and the heads leave with its reason —
/// the pass/fail pair of the resolution rule.
#[test]
fn resolution_only_an_ancestors_stale_marker_fails_the_join() {
    let w = World::new();
    let cards = w.app_heads(false);
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    // The ancestor's old dependencies: the only node_modules the walk from the workshop can
    // meet, since the join tree carries none.
    fs::create_dir_all(tmp.join("node_modules")).unwrap();
    fs::write(tmp.join("node_modules/stale-marker.txt"), "old\n").unwrap();
    let probe_log = w.scripts.path().join("probe.log");
    let mut extra = w.probe_env(&probe_log);
    extra.push(("TMPDIR", tmp.clone().into_os_string()));

    let r = result(&w.batch(
        &[(&cards[0].0, &cards[0].1), (&cards[1].0, &cards[1].1)],
        &extra,
    ));

    assert!(
        r["landed"].as_array().unwrap().is_empty(),
        "a check that resolves to the old marker lands nothing: {r}"
    );
    let dropped = r["dropped"].as_array().unwrap();
    assert_eq!(dropped.len(), 2, "{r}");
    for entry in dropped {
        assert!(
            entry["reason"]
                .as_str()
                .unwrap()
                .starts_with("check_failed"),
            "{entry}"
        );
    }
    let rows = World::rows(&probe_log);
    assert!(!rows.is_empty(), "{rows:?}");
    for (kind, _, hit, marker) in &rows {
        assert_eq!(kind, "check", "{rows:?}");
        assert_eq!(marker, "stale", "{rows:?}");
        assert_eq!(
            Path::new(hit),
            tmp,
            "the walk ended at the ancestor's node_modules: {hit}"
        );
    }
}

// ---- AC-2: the install step ---------------------------------------------------------------------

/// SPEC-20261210-land-join-private-worktree AC-2 (REQ-5, REQ-7): the join tree holds a lockfile,
/// so its dependencies are installed at the workshop root before the check — the check sees the
/// markers the install wrote, in the folder the install ran in.
#[test]
fn install_the_join_trees_dependencies_are_installed_before_the_check() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n"), ("bun.lock", "{}\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    let probe_log = w.scripts.path().join("probe.log");
    let install_log = w.scripts.path().join("install.log");
    let install = w.script("install.sh", INSTALL_OK);
    let mut extra = w.probe_env(&probe_log);
    extra.extend(w.install_env(&install, &install_log));
    extra.push(("TMPDIR", tmp.clone().into_os_string()));

    let out = w.land(&card, &head, &extra);
    assert_eq!(out.status.code(), Some(0), "the join lands: {}", said(&out));
    let r = envelope(&out)["result"].clone();
    assert_eq!(r["moved"], json!(true), "{r}");

    let installed = World::rows(&install_log);
    assert_eq!(installed.len(), 1, "{installed:?}");
    assert_eq!(installed[0].0, "install", "{installed:?}");
    let rows = World::rows(&probe_log);
    assert_eq!(
        rows.len(),
        1,
        "the check ran once, after the install: {rows:?}"
    );
    assert_eq!(
        rows[0].3, "fresh",
        "the check saw the install's marker: {rows:?}"
    );
    assert_eq!(
        rows[0].1, installed[0].1,
        "the install and the check ran in the same workshop"
    );
    assert!(
        Path::new(&rows[0].1).starts_with(&tmp),
        "the workshop is under the system temp: {}",
        rows[0].1
    );
}

/// SPEC-20261210-land-join-private-worktree AC-2 (REQ-5): a join tree with no lockfile at its
/// root (an app folder only) gets no install step, and the check runs without one.
#[test]
fn install_a_tree_without_a_lockfile_gets_no_install_step() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    let probe_log = w.scripts.path().join("probe.log");
    let install_log = w.scripts.path().join("install.log");
    let mut extra = w.probe_env(&probe_log);
    // The install log is named without the seam: a step that ran would write through a program
    // that does not exist, so the run would refuse — and the empty log proves no step ran.
    extra.push(("INSTALL_LOG", install_log.clone().into_os_string()));
    extra.push(("TMPDIR", tmp.clone().into_os_string()));

    let out = w.land(&card, &head, &extra);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let r = envelope(&out)["result"].clone();
    assert_eq!(r["moved"], json!(true), "{r}");
    assert!(!install_log.exists(), "no install step ran: {r}");
    let rows = World::rows(&probe_log);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].3, "none", "no node_modules anywhere: {rows:?}");
    assert!(
        Path::new(&rows[0].1).starts_with(&tmp),
        "the workshop is under the system temp: {}",
        rows[0].1
    );
}

/// SPEC-20261210-land-join-private-worktree AC-2 (REQ-6): an install program that cannot start
/// refuses the run as `check_not_started` before the check, with nothing landed.
#[test]
fn install_a_missing_install_tool_refuses_before_the_check() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n"), ("bun.lock", "{}\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let probe_log = w.scripts.path().join("probe.log");
    let install_log = w.scripts.path().join("install.log");
    let mut extra = w.probe_env(&probe_log);
    extra.extend(w.install_env(&w.scripts.path().join("no-such-install-tool"), &install_log));
    let state = w.card_state(&card);
    let before = w.integ();

    let (_, message) = refusal(&w.land(&card, &head, &extra));
    assert!(
        message.contains("check_not_started"),
        "the missing install tool refuses the run: {message}"
    );
    assert!(
        message.contains("bun"),
        "the tool the lockfile names is named: {message}"
    );
    assert!(!probe_log.exists(), "no check ran: {message}");
    assert!(!install_log.exists(), "no install ran: {message}");
    assert_eq!(w.integ(), before, "the refused call moved integ");
    assert_eq!(
        w.card_state(&card),
        state,
        "the refused call moved the card"
    );
}

/// SPEC-20261210-land-join-private-worktree AC-2 (REQ-6): an install that exits non-zero refuses
/// the run as `check_not_started`, naming the tool and the exit, before the check.
#[test]
fn install_a_failing_install_refuses_before_the_check() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n"), ("bun.lock", "{}\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let probe_log = w.scripts.path().join("probe.log");
    let install_log = w.scripts.path().join("install.log");
    let install = w.script("install-fail.sh", INSTALL_FAIL);
    let mut extra = w.probe_env(&probe_log);
    extra.extend(w.install_env(&install, &install_log));
    let before = w.integ();

    let (_, message) = refusal(&w.land(&card, &head, &extra));
    assert!(
        message.contains("check_not_started"),
        "the failed install refuses the run: {message}"
    );
    assert!(message.contains("bun"), "the tool is named: {message}");
    assert!(message.contains("7"), "the exit is named: {message}");
    assert!(!probe_log.exists(), "no check ran: {message}");
    assert_eq!(w.integ(), before, "the refused call moved integ");
}

// ---- AC-3: the refusal names the kept failed-detail folder --------------------------------------

/// SPEC-20261210-land-join-private-worktree AC-3 (REQ-8): the refusal of a failed join check
/// names the kept failed-detail folder path beside the log file line, and the folder is there.
#[test]
fn refusal_the_single_land_join_names_the_kept_failed_folder() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let probe_log = w.scripts.path().join("probe.log");
    let check = w.script("fail-keeping-logs.sh", FAIL_KEEPING_LOGS);
    let extra = vec![
        ("MOAI_TEST_LAND_CHECK", check.into_os_string()),
        ("PROBE_LOG", probe_log.into_os_string()),
    ];
    let before = w.integ();

    let (_, message) = refusal(&w.land(&card, &head, &extra));
    assert!(message.contains("check_failed"), "{message}");
    assert!(message.contains("exited 3"), "{message}");
    assert!(
        message.contains("its log is "),
        "the log file line stays: {message}"
    );
    let kept = w.kept_folders();
    assert_eq!(kept.len(), 1, "one folder kept: {kept:?}");
    assert_eq!(
        Path::new(&kept[0]).extension().and_then(|e| e.to_str()),
        None,
        "the name ends in -failed: {kept:?}"
    );
    assert!(
        kept[0].ends_with("-1-failed"),
        "the run's folder name carries the run number: {kept:?}"
    );
    assert!(
        message.contains(&kept[0]),
        "the refusal names the kept folder: {message}"
    );
    assert!(
        message.contains("target/land-batch"),
        "the kept folder stays in the project: {message}"
    );
    let folder = w.project.join("target").join("land-batch").join(&kept[0]);
    assert!(folder.join("06-test.log").is_file(), "{}", folder.display());
    assert_eq!(w.integ(), before, "the refused call moved integ");
}

/// SPEC-20261210-land-join-private-worktree AC-3 (REQ-8): the batch's drop text and the answer's
/// run record name the kept failed-detail folder beside the log file line.
#[test]
fn refusal_the_batch_names_the_kept_failed_folder_in_the_text_and_the_record() {
    let w = World::new();
    let cards = w.app_heads(false);
    let probe_log = w.scripts.path().join("probe.log");
    let check = w.script("fail-keeping-logs.sh", FAIL_KEEPING_LOGS);
    let extra = vec![
        ("MOAI_TEST_LAND_BATCH_CHECK", check.into_os_string()),
        ("PROBE_LOG", probe_log.into_os_string()),
    ];

    let r = result(&w.batch(
        &[(&cards[0].0, &cards[0].1), (&cards[1].0, &cards[1].1)],
        &extra,
    ));

    assert!(r["landed"].as_array().unwrap().is_empty(), "{r}");
    let dropped = r["dropped"].as_array().unwrap();
    assert_eq!(dropped.len(), 2, "{r}");
    for entry in dropped {
        let reason = entry["reason"].as_str().unwrap();
        assert!(reason.starts_with("check_failed"), "{entry}");
        assert!(
            reason.contains("-failed"),
            "the text names the folder: {entry}"
        );
    }
    // Every failed run's record names the folder it kept, and every folder is there.
    let runs = r["runs"].as_array().unwrap();
    assert_eq!(
        runs.len(),
        3,
        "one run for the pair, the halve and the lone head: {r}"
    );
    let named: Vec<String> = runs
        .iter()
        .map(|run| {
            let path = run["logs"].as_str().unwrap_or_else(|| panic!("{run}"));
            assert!(
                Path::new(path).starts_with(w.project.join("target").join("land-batch")),
                "{}",
                path
            );
            assert!(Path::new(path).is_dir(), "{}", path);
            Path::new(path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let kept = w.kept_folders();
    assert_eq!(kept.len(), 3, "{kept:?}");
    let mut sorted = named.clone();
    sorted.sort();
    assert_eq!(sorted, kept, "the records name exactly the kept folders");
}

// ---- AC-4: the cleanup takes the workshop and nothing else --------------------------------------

/// SPEC-20261210-land-join-private-worktree AC-4 (REQ-9): the cleanup of a finished run removes
/// the workshop folder with the plain folders, build outputs and links a real check leaves in it,
/// and nothing outside the workshop changes: the linked file stays, the dangling link's missing
/// target stays missing, and the temp area holds no leftover.
#[test]
fn cleanup_the_removed_workshop_takes_only_its_own_folder() {
    let w = World::new();
    let (card, head) = w.stale_join_pair(&[("apps/www/index.html", "w\n")]);
    let tip = w.lane(&w.c0, &[("notes/tip.md", "t\n")]);
    w.point("integ", &tip);
    let tmp_root = tempfile::Builder::new()
        .prefix("moai-test-land-tmp-")
        .tempdir()
        .unwrap();
    let tmp = physical(tmp_root.path());
    let probe_log = w.scripts.path().join("probe.log");
    let junk = w.script("junk.sh", WORKSHOP_JUNK);
    // The file the workshop's own link points at: outside the workshop, and it must stay.
    let outside = w.scripts.path().join("outside.txt");
    fs::write(&outside, "untouched\n").unwrap();
    let extra = vec![
        ("MOAI_TEST_LAND_CHECK", junk.into_os_string()),
        ("PROBE_LOG", probe_log.clone().into_os_string()),
        ("OUTSIDE_FILE", outside.clone().into_os_string()),
        ("TMPDIR", tmp.clone().into_os_string()),
    ];
    let before = snapshot(tmp_root.path());
    let outside_before = fs::symlink_metadata(&outside).unwrap();

    let out = w.land(&card, &head, &extra);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let r = envelope(&out)["result"].clone();
    assert_eq!(r["moved"], json!(true), "{r}");

    let rows = World::rows(&probe_log);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let workshop = &rows[0].1;
    assert!(
        Path::new(workshop).starts_with(&tmp),
        "the workshop the check littered is under the system temp: {workshop}"
    );
    assert!(
        !Path::new(workshop).exists(),
        "the workshop folder is gone after the run: {workshop}"
    );
    assert_eq!(
        snapshot(tmp_root.path()),
        before,
        "the temp area holds no leftover: {:?}",
        snapshot(tmp_root.path())
            .into_iter()
            .filter(|e| !before.contains(e))
            .collect::<Vec<_>>()
    );
    // The linked file and the rest of the world outside the workshop are unchanged.
    let outside_after = fs::symlink_metadata(&outside).unwrap();
    assert_eq!(
        (outside_before.len(), outside_before.modified().unwrap()),
        (outside_after.len(), outside_after.modified().unwrap()),
        "the linked file is untouched"
    );
    let listed = git(&w.project, &["worktree", "list"]);
    assert_eq!(listed.lines().count(), 1, "{listed}");
}
