//! `spec` (SDD-2, SPEC-20261117-spec-tooling): the project's SPEC documents under
//! `<project>/.moai/specs/<SPEC-ID>/spec.md`. One word, one action each; the parser and the
//! checks are `moai_cli::spec_doc`. Only `take` (`moai_cli::spec_take`, SDD-7) and `close`
//! (`moai_cli::spec_close`, SDD-8) run a program (git; `gh` with `take --draft-pr`), and only
//! `take --push` and `take --draft-pr` reach the network.

use moai_cli::spec_doc::{self as sd, specs_dir, SpecDoc};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Write, check, list, show, take and close the project's SPECs
///
/// `moai spec <action>` works on `<project>/.moai/specs/<SPEC-ID>/spec.md`, a SPEC id being
/// `SPEC-<yyyymmdd>-<slug>`. `new` writes one new SPEC folder and its `spec.md` and nothing
/// else; `check`, `list` and `show` read only; `take` creates or switches to the SPEC's branch;
/// `close` sets a merged SPEC's status to `completed`.
/// Go-generation SPECs (`SPEC-AUTH-001`) are read, never written. Only `take --push` and
/// `take --draft-pr` reach the network.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Writes one new SPEC. Create a draft SPEC from the built-in template
    ///
    /// Writes one new SPEC. Creates `.moai/specs/SPEC-<date>-<slug>/spec.md` with status `draft`
    /// and revision 1 from the template built into this binary (`--minimal`: Intent,
    /// Requirements, Acceptance, Scope and Plan; otherwise also Non-goals, Risks and Decisions).
    /// Refused when that folder exists. Writes nothing else and prints the file's path.
    ///
    /// Examples:{n}  moai spec new login-fix --title fix-login --minimal --project .
    New {
        /// Lowercase letters and digits in words joined by `-`, at most 48 characters.
        slug: String,
        /// One line, at most 200 characters, without `"` or `\`.
        #[arg(long)]
        title: String,
        /// Use the minimal template.
        #[arg(long)]
        minimal: bool,
        /// The SPEC this one splits from.
        #[arg(long)]
        parent: Option<String>,
        /// The creation date, YYYY-MM-DD (default: today in UTC).
        #[arg(long)]
        date: Option<String>,
        /// The project folder.
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Reads only. Check SPEC files and report problems by code
    ///
    /// Reads only. Checks one SPEC or every SPEC against the format and reports each problem with
    /// a stable code, an error or a warning. Exit 0 only when no SPEC has an error. Runs no
    /// program: a `verify:` command is read, never run. An approved SPEC passes while its
    /// `approval.digest` equals the `approval_digest` that `spec show` prints, the earlier
    /// approval digest or the legacy `digest`; a text that equals none of them is the error
    /// `approval_digest`. A new approval also covers the lines of the `## Decisions` section, so
    /// changing one needs a new approval, while `## Risks` and other uncovered parts need none.
    /// Records of the earlier digests keep their earlier coverage.
    ///
    /// Examples:{n}  moai spec check --all --project .
    Check {
        /// The SPEC id.
        #[arg(conflicts_with = "all", required_unless_present = "all")]
        id: Option<String>,
        /// Check every SPEC folder.
        #[arg(long)]
        all: bool,
        /// Also require status `completed` and every AC `met` or `withdrawn` in `## Result`.
        #[arg(long)]
        closure: bool,
        /// The project folder.
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Reads only. List the project's SPECs with status, title and parent
    ///
    /// Reads only. One row per SPEC folder, in name order: id, status, title, parent and the
    /// number of errors and warnings. A project without SPECs answers an empty list.
    ///
    /// Examples:{n}  moai spec list --project .
    List {
        /// The project folder.
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Reads only. Show one SPEC as JSON
    ///
    /// Reads only. The frontmatter, the sections, every REQ and AC, the scope, two digests and
    /// the findings: `digest` is the legacy content digest an old approval records, and
    /// `approval_digest` is the value a new approval records. A new approval also covers the
    /// lines of the `## Decisions` section, with the requirements, the criteria and the
    /// `forbidden:` entries; `## Risks` and other uncovered parts change without a new one.
    /// Records of the earlier digests keep their earlier coverage, and `approval_covers` says
    /// which the recorded digest equals: `decisions`, `requirements` (the earlier approval
    /// digest, without `## Decisions`), `content` (the legacy `digest`) or null (no record, or
    /// no digest equals it). `local_cards` lists the cards of this machine's ledger that name
    /// the SPEC (`moai card spec`); they are personal and never written to the SPEC. Without a
    /// project profile or a ledger the list is empty and `ledger` says why; the SPEC is shown
    /// all the same.
    ///
    /// Examples:{n}  moai spec show SPEC-20261117-login-fix --project .
    Show {
        /// The SPEC id.
        id: String,
        /// The project folder.
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME whose ledger is read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the branch. Start work on a SPEC on its own branch
    ///
    /// Writes the branch. Checks that the SPEC exists, has the form `SPEC-<yyyymmdd>-<slug>` and
    /// no error, then creates `spec/<slug>-<yyyymmdd>` from the base and switches to it, or
    /// switches to it when it exists (the older `spec/<yyyymmdd>-<slug>` counts, and a SPEC with
    /// both, or a new name that reads as two SPEC ids, is refused). Refused, with nothing
    /// changed, while the work tree has a
    /// change outside the SPEC's own folder or when the branch carries another SPEC's
    /// `Moai-Spec` trailer. `--card` links a card in the local ledger (`moai card spec`). Prints
    /// the next commands (trailers, push, draft pull request) and runs none of them unless
    /// `--push` (and `--draft-pr`, with the remote `origin` only) is given. git runs with the
    /// user's own configuration, so the repository's hooks (`post-checkout`, `pre-push`) and
    /// `core.fsmonitor` run even without `--push`; git never asks for a password, but ssh may
    /// still ask for a key passphrase on the terminal.
    ///
    /// Examples:{n}  moai spec take SPEC-20261117-login-fix --card C-12 --project .
    Take {
        /// The SPEC id.
        id: String,
        /// The branch or commit to start from and to open the pull request against (default:
        /// the base recorded when the branch was created, else the current branch).
        #[arg(long)]
        base: Option<String>,
        /// Link this card (C-number) to the SPEC in the local ledger.
        #[arg(long)]
        card: Option<String>,
        /// The remote for the push.
        #[arg(long, default_value = "origin")]
        remote: String,
        /// Push the branch to the remote (an external write).
        #[arg(long)]
        push: bool,
        /// Also open a draft pull request with `gh` (needs `--push` and the remote `origin`).
        #[arg(long)]
        draft_pr: bool,
        /// The project folder.
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME whose ledger `--card` writes (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the SPEC. Close an approved SPEC whose work is merged
    ///
    /// Writes the SPEC. Checks that the SPEC has status `approved` (a draft waits for the user's
    /// approval) and no error, that its work is merged (its local branch, if any, is reachable
    /// from the base, and a commit reachable from the base carries `Moai-Spec: <id>`), and that
    /// it passes `spec check --closure` once completed. Then `--card` closes the card through
    /// `card done`, with that command's refusals (its reservation is checked first, read only,
    /// as `card done` checks it; an ended lease is no refusal), and the status line becomes `completed`;
    /// nothing else in the file changes. Every refusal changes nothing. Commits and pushes
    /// nothing: the commit command is printed.
    ///
    /// Examples:{n}  moai spec close SPEC-20261117-login-fix --project .
    Close {
        /// The SPEC id.
        id: String,
        /// The branch or commit the work must be merged into (default: the base `spec take`
        /// recorded, else the current branch).
        #[arg(long)]
        base: Option<String>,
        /// Close this card (C-number, naming this SPEC) through `card done`, as this session.
        #[arg(long, requires = "generation")]
        card: Option<String>,
        /// The generation this session holds the card at (`card take` answered it).
        #[arg(long, requires = "card")]
        generation: Option<i64>,
        /// The project folder.
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME whose ledger `--card` writes (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Records the user's approval of one SPEC, or applies the recorded block
    ///
    /// Records the user's approval of one SPEC in one invocation (SPEC-20261210-spec-approve).
    /// Without `--apply` the calling session must be the registered leader (`session-register
    /// --mode leader`). Only in a project that has never had a leader does the session that holds
    /// `--card` record instead: take the card with `card take`, link the SPEC with `card spec`,
    /// and run from the clone of the reservation's worktree; the note, the log row and the answer
    /// (`recorded_by`) say so. A project has had a leader when the clone's session registry holds
    /// a leader entry (live or ended) or a leader lock file (held or not), when a leader
    /// registration left its mark in the project's ledger folder under HOME (every clone shares
    /// it, and a release keeps it), or when the card ledger holds an event or a note signed with
    /// a leader's name. No leader running now is not enough.
    ///
    /// The command then recomputes the SPEC's `approval_digest` from the file as of `--head`,
    /// compares it with `--digest`, and on a match appends one row to the user-decisions log
    /// and writes the `USER-DECISION` note on `--card`; the answer carries the approval block
    /// text and the `--apply` command that inserts it. A digest mismatch, a refused session or
    /// a missing `--decision` refuses and writes nothing; the gate runs first, so a refused
    /// session learns nothing about the digest state. With `--apply` the approval
    /// note is found through the card (the one given, else every card that names the SPEC), the
    /// working tree's digest is compared with the recorded one, and the approval block is
    /// inserted into the SPEC's frontmatter; a second apply changes nothing.
    ///
    /// Examples:{n}  moai spec approve SPEC-20261117-login-fix --apply{n}  moai spec approve SPEC-20261117-login-fix --card C-12 --head <head> --digest <digest> --decision <quote>
    Approve {
        /// The SPEC id.
        id: String,
        /// The card the approval is recorded on (C-number). Required without `--apply`.
        #[arg(long, required_unless_present = "apply")]
        card: Option<String>,
        /// The 40-hex commit the digest was read at. Required without `--apply`.
        #[arg(long, required_unless_present = "apply")]
        head: Option<String>,
        /// The `approval_digest` `spec show` printed for that head. Required without `--apply`.
        #[arg(long, required_unless_present = "apply")]
        digest: Option<String>,
        /// The decision basis, quoted from the user's chat. Required without `--apply`.
        #[arg(long, required_unless_present = "apply")]
        decision: Option<String>,
        /// Insert the recorded approval block into the working-tree SPEC.
        #[arg(long)]
        apply: bool,
        /// The user-decisions log the approval row is appended to, relative to the project root.
        ///
        /// A log that is neither tracked at HEAD nor on disk is created, with its folders and
        /// this table header:
        ///
        /// | Time (KST) | Subject | Decision | Card | Note |
        ///
        /// Plain commits that change only this file keep `--head` valid; a merge commit, or a
        /// log in the project state folder, does not. A new or untracked log under `.git` or
        /// `.claude` is refused.
        #[arg(long, default_value = "docs/decisions-2026-11-08.md")]
        log: PathBuf,
        /// The project folder.
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME whose ledger is written and read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
}

pub const OPERATION: &str = "spec";

pub fn run(args: Args) -> Result<Value, String> {
    match args.action {
        Action::New {
            slug,
            title,
            minimal,
            parent,
            date,
            project,
        } => new(
            &project,
            &slug,
            &title,
            minimal,
            parent.as_deref(),
            date.as_deref(),
        ),
        Action::Check {
            id,
            all: _,
            closure,
            project,
        } => check(&project, id.as_deref(), closure),
        Action::List { project } => list(&project),
        Action::Show { id, project, home } => show(&project, &id, home),
        Action::Take {
            id,
            base,
            card,
            remote,
            push,
            draft_pr,
            project,
            home,
        } => {
            let gh = if draft_pr {
                moai_cli::forge::transport::GhTransport::from_env()
                    .map_err(|e| format!("spec take refused: {e}"))?
                    .bin
            } else {
                "gh".to_string()
            };
            moai_cli::spec_take::take(&moai_cli::spec_take::Request {
                project: &project,
                id: &id,
                base: base.as_deref(),
                remote: &remote,
                card: card.as_deref(),
                home: home.as_deref(),
                push,
                draft_pr,
                gh: &gh,
            })
        }
        Action::Close {
            id,
            base,
            card,
            generation,
            project,
            home,
        } => moai_cli::spec_close::close(&moai_cli::spec_close::Request {
            project: &project,
            id: &id,
            base: base.as_deref(),
            card: card.as_deref(),
            generation,
            home: home.as_deref(),
            get: |name: &str| std::env::var(name).ok(),
        }),
        Action::Approve {
            id,
            card,
            head,
            digest,
            decision,
            apply,
            log,
            project,
            home,
        } => moai_cli::spec::approve::run(&moai_cli::spec::approve::Request {
            project: &project,
            id: &id,
            card: card.as_deref(),
            head: head.as_deref(),
            digest: digest.as_deref(),
            basis: decision.as_deref(),
            log: &log,
            home: home.as_deref(),
            apply,
            session: moai_cli::lane_registry::running_session().as_deref(),
        }),
    }
}

const SPECS: &str = sd::SPECS_DIR;

/// A folder name as it may appear in a message: anything but ASCII letters, digits, `-`, `_`
/// and `.` reads `?`.
fn shown(name: &str) -> String {
    name.chars()
        .take(80)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// A typed SPEC id, refused unless it has a SPEC id's form (so it is safe to echo).
fn typed_id(action: &str, id: &str) -> Result<(), String> {
    if sd::id_form(id).is_none() {
        return Err(format!(
            "spec {action} refused: the id is not SPEC-<yyyymmdd>-<slug> (or a Go-generation \
             SPEC-…-NNN id)"
        ));
    }
    Ok(())
}

fn new(
    project: &Path,
    slug: &str,
    title: &str,
    minimal: bool,
    parent: Option<&str>,
    date: Option<&str>,
) -> Result<Value, String> {
    let refused = |m: String| format!("spec new refused: {m}");
    let today;
    let created = match date {
        Some(d) => d,
        None => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| "system clock is before the Unix epoch".to_string())?
                .as_secs();
            today = moai_cli::hygiene::utc_date(now);
            &today
        }
    };
    let id = sd::new_id(created, slug).map_err(refused)?;
    let text = sd::render(&sd::NewSpec {
        id: &id,
        title,
        created,
        parent,
        minimal,
    })
    .map_err(refused)?;
    let (root, _) = specs_dir(project)?;
    let generation = moai_cli::state_root::classify(&root).generation;
    if matches!(generation, "interrupted" | "refuse") {
        return Err(refused(format!(
            "the project's .moai folder reads `{generation}`; resolve that first (go-state-plan)"
        )));
    }
    let moai = root.join(moai_cli::state_root::MOAI_DIR);
    let specs = moai.join("specs");
    let dir = specs.join(&id);
    let rel = format!("{SPECS}/{id}/{}", sd::SPEC_FILE);
    if fs::symlink_metadata(&dir).is_ok() {
        return Err(format!(
            "conflict in {SPECS}/{id}: the SPEC folder exists; nothing was written"
        ));
    }
    // Only the folders made here are taken back on a failure.
    let mut made: Vec<PathBuf> = Vec::new();
    let result = (|| {
        for d in [&moai, &specs] {
            if fs::symlink_metadata(d).is_err() {
                fs::create_dir(d).map_err(|_| "spec write failed: a folder create failed")?;
                made.push(d.clone());
            }
        }
        fs::create_dir(&dir).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                format!("conflict in {SPECS}/{id}: the SPEC folder exists; nothing was written")
            } else {
                "spec write failed: the SPEC folder create failed".to_string()
            }
        })?;
        made.push(dir.clone());
        // N7: a folder on the way that turned into a link meanwhile is refused before the
        // file is written (the folders made here are taken back).
        for d in [&moai, &specs, &dir] {
            if !fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) {
                return Err(
                    "spec refused: a SPEC folder on the way is a link or not a folder; it is \
                     never followed"
                        .to_string(),
                );
            }
        }
        moai_cli::apply::publish_exclusive(&dir.join(sd::SPEC_FILE), text.as_bytes())
    })();
    if let Err(e) = result {
        for d in made.iter().rev() {
            let _ = fs::remove_dir(d);
        }
        return Err(e);
    }
    Ok(json!({
        "action": "new",
        "id": id,
        "path": rel,
        "status": "draft",
        "revision": 1,
        "form": if minimal { "minimal" } else { "full" },
        "created": created,
        "writes": true,
    }))
}

/// Every entry of `.moai/specs` that is a folder or a link (a link is reported, not entered),
/// in name order. Plain files there are not SPECs and are skipped.
fn folders(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let specs = root.join(SPECS);
    let mut out = Vec::new();
    let entries = fs::read_dir(&specs)
        .map_err(|_| "spec read failed: the SPEC folder could not be listed")?;
    for e in entries {
        let e = e.map_err(|_| "spec read failed: the SPEC folder could not be listed")?;
        let path = e.path();
        let kind = fs::symlink_metadata(&path)
            .map_err(|_| "spec read failed: a SPEC folder could not be examined")?;
        if kind.is_dir() || kind.file_type().is_symlink() {
            out.push((e.file_name().to_string_lossy().into_owned(), path));
        }
    }
    out.sort();
    Ok(out)
}

fn report(name: &str, doc: &SpecDoc) -> Value {
    json!({
        "id": doc.id.clone().unwrap_or_else(|| name.to_string()),
        "path": format!("{SPECS}/{name}/{}", sd::SPEC_FILE),
        "errors": doc.errors(),
        "warnings": doc.warnings(),
        "findings": doc.findings,
    })
}

fn check(project: &Path, id: Option<&str>, closure: bool) -> Result<Value, String> {
    if let Some(id) = id {
        typed_id("check", id)?;
    }
    let (root, present) = specs_dir(project)?;
    let targets: Vec<(String, PathBuf)> = match id {
        Some(id) => {
            let dir = root.join(SPECS).join(id);
            if !present || fs::symlink_metadata(&dir).is_err() {
                return Err(format!("spec not found: {id}"));
            }
            vec![(id.to_string(), dir)]
        }
        None if present => folders(&root)?,
        None => Vec::new(),
    };
    let mut files = Vec::new();
    let (mut errors, mut warnings) = (0, 0);
    let mut listed = Vec::new();
    for (name, dir) in &targets {
        let doc = sd::load(dir, closure);
        errors += doc.errors();
        warnings += doc.warnings();
        for f in doc
            .findings
            .iter()
            .filter(|f| f.severity == sd::Severity::Error)
        {
            let line = f.line.map(|l| format!(":{l}")).unwrap_or_default();
            listed.push(format!("{SPECS}/{}/spec.md{line} {}", shown(name), f.code));
        }
        files.push(report(name, &doc));
    }
    if errors > 0 {
        const SHOWN: usize = 50;
        let more = listed.len().saturating_sub(SHOWN);
        let mut text = listed
            .into_iter()
            .take(SHOWN)
            .collect::<Vec<_>>()
            .join("; ");
        if more > 0 {
            text.push_str(&format!("; and {more} more (spec show <id> lists them)"));
        }
        return Err(format!(
            "spec check refused: {errors} error(s) and {warnings} warning(s) in {} SPEC(s): {text}",
            targets.len()
        ));
    }
    Ok(json!({
        "action": "check",
        "closure": closure,
        "specs": if present { "present" } else { "absent" },
        "count": files.len(),
        "errors": 0,
        "warnings": warnings,
        "files": files,
    }))
}

fn list(project: &Path) -> Result<Value, String> {
    let (root, present) = specs_dir(project)?;
    let mut rows = Vec::new();
    if present {
        for (name, dir) in folders(&root)? {
            let doc = sd::load(&dir, false);
            rows.push(json!({
                "id": doc.id.clone().unwrap_or_else(|| name.clone()),
                "folder": name,
                "status": doc.status,
                "title": doc.title,
                "parent": doc.parent,
                "legacy": doc.id_form == Some(sd::IdForm::Legacy) || doc.status_legacy,
                "errors": doc.errors(),
                "warnings": doc.warnings(),
            }));
        }
    }
    Ok(json!({
        "action": "list",
        "specs": if present { "present" } else { "absent" },
        "count": rows.len(),
        "rows": rows,
    }))
}

fn show(project: &Path, id: &str, home: Option<PathBuf>) -> Result<Value, String> {
    typed_id("show", id)?;
    let doc = sd::find(project, id)?;
    Ok(json!({
        "action": "show",
        "path": format!("{SPECS}/{id}/{}", sd::SPEC_FILE),
        "spec": doc,
        "local_cards": local_cards(project, id, home),
    }))
}

/// The cards of this machine's ledger that name SPEC `id` now (SDD-4): personal, so `local`.
/// No HOME, no project profile, no ledger or a ledger that cannot be read lists no card and
/// says why in `ledger`; it never stops `show`.
fn local_cards(project: &Path, id: &str, home: Option<PathBuf>) -> Value {
    use moai_cli::ledger::{self, command, LedgerError};
    let none = |why: &str| json!({"local": true, "ledger": why, "count": 0, "cards": []});
    let Ok(home) = command::resolve_home(home) else {
        return none("no_home");
    };
    let Ok(project_id) = command::project_id_of(project) else {
        return none("no_project");
    };
    let read = match ledger::open_read_only(&home, &project_id) {
        Ok(l) => moai_cli::card::spec_link::cards_of(l.conn(), id).map_err(LedgerError::from),
        Err(e) => Err(e),
    };
    match read {
        Ok(cards) => {
            json!({"local": true, "ledger": "ready", "count": cards.len(), "cards": cards})
        }
        Err(LedgerError::Absent) => none("absent"),
        Err(e) => none(e.code()),
    }
}
