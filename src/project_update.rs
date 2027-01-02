//! `project-update-plan` (#2936 S1): one read-only preview of the project update, grouped into
//! the three phases of the user's UPDATE flow (#2936 comment 6876720048): `backup` (the
//! Go-generation state moves aside), `install` (this generation's managed files), `merge`
//! (the text of `AGENTS.local.md` comes back into `AGENTS.md`, #2936 R10; the user's earlier
//! `settings.json` values come back into the new one, #2936 R8; the other backed-up
//! instructions are a later slice).
//!
//! Every step calls an existing plan in this process — `go_state::plan`, `profile::plan`,
//! `generation::generation_plan`, `claude::settings_plan_in`, `github_templates::github_plan`
//! — and prints the apply command that plan's own writer takes, as a word list starting with
//! `moai` whose one placeholder is `<permission-reference>`. Nothing is written here. One
//! step's error makes that step `blocked` and the others still run.

use crate::agents_local_merge;
use crate::claude::{self, SettingsScope};
use crate::claude_settings_merge;
use crate::generation::{self, GenerationRequest};
use crate::github_templates::{self, GithubRequest};
use crate::project_ci_plan::{self, CiRequest};
use crate::{
    go_settings_clean, go_state, home_workdir, profile, project_detect, project_hosts,
    reports_move, state_root, status_line, Profile,
};
use serde_json::{json, Map, Value};
use std::{fs, path::Path};

pub mod claude_md;
/// The choice steps the user declined (SPEC-20261125-update-declined-steps).
pub mod declined;
pub mod guide;
/// The keep-project-files choice a held generation step offers.
pub mod keep;
/// What earlier generations leave behind, each with an archive action or a keep reason.
pub mod leftovers;
/// The archive apply of the leftovers and its revert.
pub mod leftovers_archive;

type Result<T> = std::result::Result<T, String>;

/// The one placeholder a printed command carries.
pub const PERMISSION_PLACEHOLDER: &str = "<permission-reference>";
/// The second placeholder, printed only by a step whose plan carries a warning that needs the
/// user's explicit yes (the personal-file merge over an `AGENTS.md` Claude Code would stop
/// reading): the confirmation token of that plan.
pub const CONFIRM_PLACEHOLDER: &str = "<warning-confirmation>";
/// Why an install step waits when the project has no profile (Q5: never created here).
pub const NO_PROFILE: &str = "run /moai project";
/// Why every install step waits while the backup phase has a move to make: its preview
/// would be stale after the move.
pub const AFTER_BACKUP: &str = "re-run after the backup phase";
/// Why the generation step waits while the profile step is `ready`: the generation plan
/// binds the profile bytes, so its digest is stale once the profile changes.
pub const AFTER_PROFILE: &str = "re-run after the profile apply";
/// Why the hooks step waits while the settings step has a write to make (#3028 audit B1).
pub const AFTER_SETTINGS: &str = "re-run after the claude-settings apply";
/// Why the go-state step waits while the go-settings step has a write to make (#2936 L2a): that
/// write changes what the go-state plan reads from `.claude/settings.json`, so a digest made
/// before it would be stale.
pub const AFTER_GO_SETTINGS: &str = "re-run after the go-settings apply";
/// Why the go-state step waits while the reports step has files to move (C-126): that move
/// changes what the go-state plan lists under the report folders, so a digest made before it
/// would be stale.
pub const AFTER_REPORTS: &str = "re-run after the reports apply";
/// Why the `claude-md` step waits while the go-settings step has a command or the go-state step
/// has a move to make: those two rewrite settings and move the Go state files, so the instruction
/// files are read after them. No other backup step holds it.
pub const AFTER_GO_BACKUP: &str = "re-run after the go-settings and go-state backup steps";

const BACKUP_REASON: &str = "the Go-generation .moai/ and the earlier .moai-cli/ state, the \
     Go tool files under .claude/ and .agents/, settings and instruction files \
     (go-state-plan); .codex files are classified in the preview and nothing under .codex \
     moves yet (#2936 S1c-2)";
const INSTALL_REASON: &str = "profile, project harness (CLAUDE.md managed section and generated \
     files), Claude Code settings, Claude Code hooks, GitHub templates; the retired-hosts step \
     only lists the files of the retired Codex and OMP hosts and leaves them as they are";
/// Why the merge step waits while the generation step has files to write: the merge reads and
/// writes `AGENTS.md`, whose bytes that step's digest binds.
pub const AFTER_INSTALL: &str = "re-run after the install phase";

/// The steps each waiting reason stands behind (SPEC-20261125-update-next-say-ask-chain): the
/// plan reads a waiting step's `behind` from this one table, by its reason and, where the same
/// reason has another meaning for one step, by its name too. A reason without a row here reads
/// as a step that waits for nothing. Only the steps of the table that can run in this preview are
/// named by the plan.
const BEHIND: [(&str, Option<&str>, &[&str]); 8] = [
    (AFTER_BACKUP, None, &["go-settings", "go-state", "reports"]),
    (
        AFTER_GO_BACKUP,
        None,
        &["go-settings", "go-state", "reports"],
    ),
    (AFTER_PROFILE, None, &["profile"]),
    (AFTER_SETTINGS, None, &["claude-settings"]),
    (AFTER_GO_SETTINGS, None, &["go-settings"]),
    (AFTER_REPORTS, None, &["reports"]),
    // The settings merge reads the settings file the install writes; every other merge step
    // reads `AGENTS.md`, which the generation step writes.
    (
        AFTER_INSTALL,
        Some("claude-settings-merge"),
        &["claude-settings"],
    ),
    (AFTER_INSTALL, None, &["generation"]),
];

const MERGE_REASON: &str = "a Go-generation CLAUDE.md is replaced by a new one or left, as the \
     user picks (claude-md); AGENTS.md and AGENTS.local.md move into CLAUDE.md and \
     CLAUDE.local.md or are left, and once their text is there the user may delete the \
     originals, as the user picks (agents-picks); the text of \
     AGENTS.local.md alone merges into CLAUDE.local.md (#2936 R10); the user's earlier \
     settings.json values merge back into the new one (#2936 R8); other backed-up instructions \
     are a later slice (#2936 S1f)";

/// Step states from least to most severe; a phase takes its worst step's state. `optional` is a
/// step that offers a choice nobody has to make (deleting the originals once their text is
/// copied): it prints the choice and the command and counts as nothing to do.
/// `skip_in_use` (a file a running session reads, #2936 S2b) is reserved: this slice never
/// emits it.
const SEVERITY: [&str; 7] = [
    "unchanged",
    "skip",
    "optional",
    "ready",
    "needs_decision",
    "conflict",
    "blocked",
];

/// The generation manifest kinds whose request is not recorded, so a plan from the stored
/// state cannot rebuild them (Q1 A, #2936).
const UNREBUILDABLE: [&str; 3] = [
    "generation:native-role:",
    "generation:project-skill:",
    "generation:skill-projection:",
];

struct Step {
    name: &'static str,
    state: &'static str,
    reason: String,
    preview: Value,
    plan_digest: Option<String>,
    /// The printed command and its stdin; only a step that can be applied carries one.
    apply: Option<(Vec<String>, Value)>,
}

impl Step {
    fn waiting(name: &'static str, state: &'static str, reason: &str) -> Step {
        Step {
            name,
            state,
            reason: reason.into(),
            preview: Value::Null,
            plan_digest: None,
            apply: None,
        }
    }

    /// The steps this blocked step waits behind (see [`BEHIND`]); empty for any other step.
    fn behind(&self) -> &'static [&'static str] {
        if self.state != "blocked" {
            return &[];
        }
        BEHIND
            .iter()
            .find(|(reason, only, _)| {
                *reason == self.reason && only.is_none_or(|name| name == self.name)
            })
            .map_or(&[], |(_, _, behind)| behind)
    }

    /// Whether the printed command of the step needs the user's confirmation word.
    fn needs_confirmation(&self) -> bool {
        self.apply
            .as_ref()
            .is_some_and(|(argv, _)| confirms(argv.iter().map(String::as_str)))
    }

    /// The choices the step prints.
    fn choices(&self) -> &[Value] {
        self.preview["choices"]
            .as_array()
            .map_or(&[], Vec::as_slice)
    }

    /// The `next` of the step, from what it prints (see [`guide::next_of`]).
    fn next(&self) -> &'static str {
        guide::next_of(
            self.state,
            self.apply.is_some(),
            self.needs_confirmation(),
            !self.choices().is_empty(),
            !self.behind().is_empty(),
        )
    }

    /// The id of the recommended choice of a step that asks, when that choice prints its own
    /// command and the command needs no confirmation word: only such a choice can be run by the
    /// plan's one question.
    fn pick(&self) -> Option<String> {
        self.choices()
            .iter()
            .find(|c| {
                c["recommended"] == json!(true)
                    && c["apply"].is_object()
                    && !confirms(
                        c["apply"]["argv"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str),
                    )
            })
            .and_then(|c| c["id"].as_str().map(String::from))
    }

    /// The sentence for a person (see [`guide::say`]).
    fn say(&self) -> String {
        let declined = self.preview["declined"] == json!(true);
        guide::say(self.name, self.state, self.next(), declined)
    }

    /// What the plan's one question needs to know about the step.
    fn fact(&self) -> guide::Fact {
        let next = self.next();
        guide::Fact {
            step: self.name,
            next,
            say: self.say(),
            pick: if next == "ask" { self.pick() } else { None },
            behind: self.behind(),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "step": self.name,
            "state": self.state,
            "reason": self.reason,
            "preview": self.preview,
            "plan_digest": self.plan_digest,
            "apply": self.apply.as_ref().map(|(argv, stdin)| json!({"argv": argv, "stdin": stdin})),
            "next": self.next(),
            "say": self.say(),
            "decline": match &self.preview["decline"] {
                d if d.is_object() => d.clone(),
                _ => Value::Null,
            },
        })
    }
}

/// Whether a printed command carries a word that needs the user's explicit yes.
fn confirms<'a>(mut argv: impl Iterator<Item = &'a str>) -> bool {
    argv.any(|word| word == CONFIRM_PLACEHOLDER || word == "--confirm-replace")
}

/// A step's error becomes that step's `blocked` state; the plan goes on.
fn or_blocked(name: &'static str, r: Result<Step>) -> Step {
    r.unwrap_or_else(|e| Step::waiting(name, "blocked", &e))
}

fn worst(steps: &[Step]) -> &'static str {
    steps
        .iter()
        .map(|s| s.state)
        .max_by_key(|s| SEVERITY.iter().position(|x| x == s))
        .unwrap_or("unchanged")
}

/// `moai <op> <project> --plan-digest <digest> --permission-reference <permission-reference>`.
fn argv(op: &str, project: &str, digest: &str) -> Vec<String> {
    [
        "moai",
        op,
        project,
        "--plan-digest",
        digest,
        "--permission-reference",
        PERMISSION_PLACEHOLDER,
    ]
    .map(String::from)
    .to_vec()
}

fn encode<T: serde::Serialize>(v: &T) -> Result<Value> {
    serde_json::to_value(v).map_err(|_| "encode failed".to_string())
}

/// #2936 L2a: the `go-settings` step, the backup phase's first. The Go tool's `.moai/` references
/// in `.claude/settings.json` (a status line that runs `.moai/status_line.sh`, `plansDirectory`)
/// hold the Go `.moai/` folder in place; `go-settings-apply` removes exactly the values the Go
/// tool wrote, after backing the file up and showing the Rust launcher is the Rust build.
///
/// - `ready`: Go-made keys to clean; the printed command is `go-settings-apply`.
/// - `unchanged`: no Go-made key (values the user changed are named under `kept` and stay).
/// - `skip`: the Go manifest proves the whole file the earlier generation's, so it moves with
///   the go-state step into the backup and its keys are not cleaned apart.
/// - `needs_decision`: held, the Rust launcher could not be shown; nothing is written and the
///   reason says what to check. `blocked`: the plan cannot be made.
fn go_settings_step(
    root: &Path,
    shown: &str,
    go_state: Option<&go_state::GoStatePlan>,
) -> Result<Step> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let plan = go_settings_clean::plan(root, home.as_deref())?;
    let digest = plan["plan_digest"].as_str().map(String::from);
    let moves_itself = go_state.is_some_and(|p| {
        p.items
            .iter()
            .any(|i| i.path == ".claude/settings.json" && i.action == "move")
    });
    let (state, reason) = match plan["action"].as_str() {
        Some("replace") if moves_itself => (
            "skip",
            "the Go manifest proves .claude/settings.json the earlier generation's: it moves \
             into the backup with the go-state step, so its keys are not cleaned apart"
                .to_string(),
        ),
        Some("replace") => (
            "ready",
            "Go-made .moai/ references in .claude/settings.json to clean (a backup is kept)"
                .to_string(),
        ),
        Some("none") => (
            "unchanged",
            "no value the Go tool wrote names .moai/ in .claude/settings.json".to_string(),
        ),
        Some("held") => (
            "needs_decision",
            format!(
                "{}; {}",
                plan["reason"]
                    .as_str()
                    .unwrap_or("the Rust launcher is not shown"),
                plan["next"].as_str().unwrap_or("nothing was written")
            ),
        ),
        _ => (
            "blocked",
            format!("the clean-up is blocked: {}", plan["blocks"]),
        ),
    };
    let apply = match (&digest, state) {
        (Some(d), "ready") => Some((argv("go-settings-apply", shown, d), Value::Null)),
        _ => None,
    };
    // C-863: the one file the apply replaces (its backup copy lives in the receipt).
    let files: Vec<Value> = match (state, plan["settings"].as_str()) {
        ("ready", Some(path)) => vec![json!({"path": path, "action": "update"})],
        _ => Vec::new(),
    };
    Ok(Step {
        name: "go-settings",
        state,
        reason,
        preview: json!({
            "files": files,
            "action": plan["action"],
            "go_keys": plan["go_keys"],
            "kept": plan["kept"],
            "kept_note": plan.get("kept_note"),
            "launcher": plan["launcher"],
            "plans_files": plan["plans_files"],
            "local_settings": plan["local_settings"],
            "blocks": plan["blocks"],
        }),
        plan_digest: digest,
        apply,
    })
}

/// The most `files` rows a step preview lists one by one (C-863).
const FILE_ROWS_CAP: usize = 60;

/// `rows` as they are while there are at most [`FILE_ROWS_CAP`] of them. Above that, rows of one
/// action under one folder become one row for that folder, cut as deep as keeps the list within
/// the cap: such a row has `partial: true` and `files`, the number of rows it stands for, and the
/// returned sentence says so. A row path with no folder above it stays on its own, so a list of
/// more than the cap of those is not cut further.
fn bounded_rows(rows: Vec<Value>) -> (Vec<Value>, Option<String>) {
    if rows.len() <= FILE_ROWS_CAP {
        return (rows, None);
    }
    let path = |row: &Value| row["path"].as_str().unwrap_or_default().to_string();
    let deepest = rows
        .iter()
        .map(|r| path(r).split('/').count())
        .max()
        .unwrap_or(1);
    // No folder to cut at: the rows stay as they are.
    if deepest <= 1 {
        return (rows, None);
    }
    let mut folded: Vec<(String, Value, Vec<&Value>)> = Vec::new();
    for depth in (1..deepest).rev() {
        folded.clear();
        let mut at = std::collections::HashMap::<(String, String), usize>::new();
        for row in &rows {
            let full = path(row);
            let parts: Vec<&str> = full.split('/').collect();
            let folder = if parts.len() > depth {
                parts[..depth].join("/")
            } else {
                full.clone()
            };
            let action = row["action"].clone();
            let i = *at
                .entry((action.to_string(), folder.clone()))
                .or_insert_with(|| {
                    folded.push((folder, action, Vec::new()));
                    folded.len() - 1
                });
            folded[i].2.push(row);
        }
        if folded.len() <= FILE_ROWS_CAP {
            break;
        }
    }
    let total = rows.len();
    let out: Vec<Value> = folded
        .into_iter()
        .map(|(folder, action, members)| match members[..] {
            [only] => only.clone(),
            _ => json!({
                "path": folder, "action": action, "partial": true, "files": members.len(),
            }),
        })
        .collect();
    let said = format!(
        "{total} file rows are shown as {} rows; a row with `partial` names a folder and stands \
         for the `files` rows of this step under it, not for everything in that folder",
        out.len()
    );
    (out, Some(said))
}

/// C-126: the `reports` step, the backup phase's last. The report files an earlier generation
/// left under `.moai-cli/reports` and `.moai/reports` that git does not track move to the
/// user-level reports folder; `reports-move-apply` takes the plan back on stdin and makes it
/// again, so a file added, moved or tracked since the preview makes it stale.
///
/// - `ready`: files to move; the printed command is `reports-move-apply`.
/// - `unchanged`: nothing untracked is left in the earlier folders.
/// - `blocked`: the project is not a git repository or git cannot tell what it tracks.
fn reports_step(root: &Path, shown: &str) -> Result<Step> {
    let home = home_workdir::home()?;
    let plan = reports_move::plan(root, &home)?;
    let state = match plan.state.as_str() {
        "ready" => "ready",
        "unchanged" => "unchanged",
        _ => "blocked",
    };
    let reason = match state {
        "ready" => format!(
            "{} untracked report file(s) under the earlier report folders move to {} \
             (tracked files stay; a name already there is kept)",
            plan.moves.len(),
            plan.destination
        ),
        "unchanged" => "no untracked report file is left in the earlier report folders".to_string(),
        _ => plan.reason.clone(),
    };
    let apply = match state {
        "ready" => Some((
            argv("reports-move-apply", shown, &plan.plan_digest),
            encode(&plan)?,
        )),
        _ => None,
    };
    // C-863: every file the apply moves, from the earlier folder to the user-level folder. A
    // destination under HOME reads as `~/...`.
    let mut preview = plan.preview();
    let mut files: Vec<Value> = Vec::new();
    if state == "ready" {
        let place = Path::new(&plan.destination);
        let shown_place = match place.strip_prefix(&home) {
            Ok(rel) => format!("~/{}", rel.display()),
            Err(_) => plan.destination.clone(),
        };
        for m in &plan.moves {
            files.push(json!({"path": m.from, "action": "move"}));
            files.push(json!({"path": format!("{shown_place}/{}", m.to), "action": "create"}));
        }
    }
    let (files, folded) = bounded_rows(files);
    preview["files"] = Value::Array(files);
    if let Some(said) = folded {
        preview["files_folded"] = json!(said);
    }
    Ok(Step {
        name: "reports",
        state,
        reason,
        preview,
        plan_digest: Some(plan.plan_digest.clone()),
        apply,
    })
}

/// The key names a `go-settings` step cleans, for another step's reason.
fn go_setting_names(step: &Step) -> String {
    step.preview["go_keys"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|k| k["key"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// The go-state step. While the local settings hold the Go folder
/// (SPEC-20261126-go-local-settings-reference REQ-9) it is the picked preview when that one moves
/// the folder; otherwise it is the plain step, whose reason says why the folder stays and whose
/// command [`plan`] withholds.
fn go_state_step(
    root: &Path,
    shown: &str,
    plan: &go_state::GoStatePlan,
    settings: &Step,
) -> Result<Step> {
    if plan.local_references.is_none() {
        return go_state_preview_step(root, shown, plan, settings);
    }
    let picked = go_state::plan_picked(root, &[], true)?;
    let moves = picked
        .items
        .iter()
        .any(|i| i.path == state_root::MOAI_DIR && i.action == "move");
    if moves {
        let mut step = go_state_preview_step(root, shown, &picked, settings)?;
        // The pick also rewrites the local settings file in place, after its backup copy.
        if let (Some(files), Some(local)) = (
            step.preview["files"].as_array_mut(),
            picked.local_references.as_ref(),
        ) {
            files.push(json!({"path": local.file, "action": "update"}));
        }
        if let Some((words, _)) = &mut step.apply {
            words.push(go_state::REWRITE_PICK.into());
            step.reason = format!(
                "{}; {LOCAL_SETTINGS} holds the Go folder, so this command carries `{}`: it backs \
                 that file up, points its project references at the Go backup folder and moves the \
                 folder (preview.local_references, preview.warnings); a session never edits that \
                 file by hand",
                step.reason,
                go_state::REWRITE_PICK
            );
        }
        return Ok(step);
    }
    let mut step = go_state_preview_step(root, shown, plan, settings)?;
    if let Some((_, reason)) = tied(root, plan, settings, Some(&picked)) {
        step.reason = reason;
    }
    Ok(step)
}

/// Whether the step's command carries the local settings pick.
fn carries_pick(step: &Step) -> bool {
    step.apply
        .as_ref()
        .is_some_and(|(words, _)| words.iter().any(|w| w.as_str() == go_state::REWRITE_PICK))
}

/// REQ-9: while the local settings hold the Go folder, no go-state command without the pick is
/// printed. It runs after the waits behind the other steps were decided, so the step keeps the
/// state it had with that command.
fn picked_command_only(plan: Option<&go_state::GoStatePlan>, mut state: Step) -> Step {
    if plan.is_some_and(|p| p.local_references.is_some()) && !carries_pick(&state) {
        state.apply = None;
    }
    state
}

/// Whether the plain preview moves or copies anything.
fn has_move(plan: &go_state::GoStatePlan) -> bool {
    plan.items.iter().any(|i| i.action == "move")
        || plan.state_moves.iter().any(|m| m.action == "move")
        || plan.root_files.iter().any(|f| f.action != "leave")
        || plan.restores.iter().any(|r| r.action == "copy")
}

/// SPEC-20261126-go-local-settings-reference D-8: the go-state step offers the pick where the
/// plain preview moves nothing. The later steps did not wait there, so they still do not.
fn offers_only_the_pick(plan: Option<&go_state::GoStatePlan>, state: &Step) -> bool {
    plan.is_some_and(|p| !has_move(p)) && carries_pick(state)
}

/// The step over one go-state preview.
fn go_state_preview_step(
    root: &Path,
    shown: &str,
    plan: &go_state::GoStatePlan,
    settings: &Step,
) -> Result<Step> {
    let pending = has_move(plan);
    // #2936 S1b: how many items fall in each class, so the user sees the shape at a glance.
    let mut classes = std::collections::BTreeMap::<&str, u64>::new();
    for i in &plan.items {
        *classes.entry(i.class.as_str()).or_insert(0) += 1;
    }
    let (files, folded) = bounded_rows(if pending {
        go_state_files(root, plan)
    } else {
        Vec::new()
    });
    let mut preview = json!({
        // C-863: what the printed `go-state-apply` moves, copies or creates; none while nothing
        // moves.
        "files": files,
        "classes": classes,
        "kinds": plan.kinds,
        "counterparts": plan.counterparts,
        "after_move": plan.after_move,
        "secrets": plan.secrets,
        "items": plan.items,
        "layout": plan.layout,
        "go_backup": plan.go_backup,
        "backup_to": plan.backup_to,
        "state_moves": plan.state_moves,
        "restores": plan.restores,
        "root_files": plan.root_files,
        "unrecorded": plan.unrecorded,
        "warnings": plan.warnings,
    });
    if let Some(said) = folded {
        preview["files_folded"] = json!(said);
    }
    // #2936 S-CYCLE: which settings move and what that frees; absent when the rule does not fire.
    if let Some(sm) = &plan.settings_move {
        preview["settings_move"] = encode(sm)?;
    }
    // The local settings references that hold the folder, and the values the pick cannot rewrite.
    if let Some(local) = &plan.local_references {
        preview["local_references"] = encode(local)?;
    }
    // #2936 S-AGENTS-STAY U1: the backup area's own `.gitignore` leaves the copies to git (or git
    // cannot tell). The apply would refuse before writing, so no command is offered: the user
    // fixes that file (the update never edits it) and previews again. The install steps wait
    // behind this step like behind any backup step that is still to do.
    if let Some(b) = &plan.backup_ignore {
        preview["backup_ignore"] = encode(b)?;
        let named = if b.examples.is_empty() {
            String::new()
        } else {
            format!(" (for example {})", b.examples.join(", "))
        };
        return Ok(Step {
            name: "go-state",
            state: "needs_decision",
            reason: format!(
                "the earlier generation's state would move into a backup area git may offer for \
                 commit{named}: {}",
                b.reason
            ),
            preview,
            apply: None,
            plan_digest: Some(plan.plan_digest.clone()),
        });
    }
    // SPEC-20261126-tracked-state-move REQ-2, REQ-3: the move would hide tracked state, or git
    // cannot say. The apply would refuse before writing, so no command is offered: the user
    // changes the rules or stops tracking the files, then previews again.
    if let Some(found) = &plan.ignored_tracked {
        preview["ignored_tracked"] = encode(found)?;
        return Ok(Step {
            name: "go-state",
            state: "needs_decision",
            reason: found.reason.clone(),
            preview,
            apply: None,
            plan_digest: Some(plan.plan_digest.clone()),
        });
    }
    // SPEC-20261214-go-state-restore-conflict REQ-1, REQ-2: the apply refuses the whole plan for
    // one restore conflict, so no command is offered: the user moves one of the two files away,
    // then previews again.
    if let Some(reason) = go_state::restore_conflict_reason(root, &plan.restores) {
        return Ok(Step {
            name: "go-state",
            state: "needs_decision",
            reason,
            preview,
            apply: None,
            plan_digest: Some(plan.plan_digest.clone()),
        });
    }
    Ok(if pending {
        Step {
            name: "go-state",
            state: "needs_decision",
            reason: "the earlier generation's state moves aside; ask the user before this move"
                .into(),
            preview,
            apply: Some((
                argv("go-state-apply", shown, &plan.plan_digest),
                Value::Null,
            )),
            plan_digest: Some(plan.plan_digest.clone()),
        }
    } else if let Some((state, reason)) = tied(root, plan, settings, None) {
        Step {
            name: "go-state",
            state,
            reason,
            preview,
            plan_digest: Some(plan.plan_digest.clone()),
            apply: None,
        }
    } else {
        Step {
            name: "go-state",
            state: "unchanged",
            reason: "nothing to move".into(),
            preview,
            plan_digest: Some(plan.plan_digest.clone()),
            apply: None,
        }
    })
}

/// Earlier state that stays where it is although nothing moves (#2953 F1): `go-state-plan`
/// leaves everything for a `state_root` verdict other than `go`/`none`, and for Go or
/// `.moai-cli/` state it cannot move (settings naming `.moai/`, a worktree or nested checkout
/// inside). The user decides; `interrupted` waits for their revert. A Go state with no usable
/// manifest moves on the whole-folder route (SPEC-20261210-v3-no-manifest); when this step
/// still sees no moving plan, its reason names that route (REQ-6).
fn tied(
    root: &Path,
    plan: &go_state::GoStatePlan,
    settings: &Step,
    picked: Option<&go_state::GoStatePlan>,
) -> Option<(&'static str, String)> {
    let state = state_root::classify(root);
    let held = |path: &str| {
        plan.items
            .iter()
            .find(|i| i.path == path && i.action == "leave")
            .map(|i| i.reason.clone())
    };
    match state.generation {
        "interrupted" => Some((
            "needs_decision",
            format!(
                "state_root `interrupted`: {}; show go-state-revert-plan and move nothing else \
                 until the user decides",
                state.reason
            ),
        )),
        "mixed" | "unknown" | "refuse" => Some((
            "blocked",
            format!(
                "state_root `{}`: {}; nothing moves, the user decides outside this route",
                state.generation, state.reason
            ),
        )),
        "go" => {
            let mut why = held(state_root::MOAI_DIR).unwrap_or_else(|| {
                // SPEC-20261210-v3-no-manifest REQ-6: where the dead end answered, the step
                // names the recovery route instead: the preview offers the whole-folder move.
                "no usable Go manifest; the read-only preview `moai go-state-plan` offers the \
                 whole-folder recovery route: the .moai/ moves to the Go backup and a fresh \
                 .moai/ holds the user-data folders copied from it"
                    .into()
            });
            // #2936 L1: name the file and keys that hold the folder, and what to do next.
            // #2936 L2a: the go-settings step above cleans the values the Go tool wrote.
            if why.starts_with("settings reference .moai/") {
                let refs = moai_dir_references(root);
                let local_pick = picked.map(local_pick_next);
                if !refs.is_empty() || local_pick.is_some() {
                    // Values the step leaves: the ones it lists as kept. The local file is only
                    // written by the go-state pick (#2936 L2a, D1 condition 3, with that one
                    // exception); it gets a sentence of its own (#2936 L2b).
                    let yours = settings.preview["kept"]
                        .as_array()
                        .is_some_and(|k| !k.is_empty());
                    let local_keys = refs
                        .iter()
                        .find(|(file, _)| *file == LOCAL_SETTINGS)
                        .map(|(_, keys)| keys.join(", "));
                    let shared_keys = refs.iter().any(|(file, _)| *file != LOCAL_SETTINGS);
                    let mut next = match settings.state {
                        "ready" => format!(
                            "the go-settings step above clears the Go-made keys ({}); apply it \
                             and preview again{}",
                            go_setting_names(settings),
                            if yours {
                                "; the keys it lists as kept are your values: change or remove \
                                 them yourself"
                            } else {
                                ""
                            }
                        ),
                        "needs_decision" => format!(
                            "the go-settings step above could not clear the Go-made keys ({})",
                            settings.reason
                        ),
                        _ if shared_keys => "this update does not change those keys, so change \
                                             or remove them yourself and run the update again"
                            .to_string(),
                        _ => String::new(),
                    };
                    if let Some(sentence) =
                        local_pick.or_else(|| local_keys.as_deref().map(local_settings_next))
                    {
                        if !next.is_empty() {
                            next.push_str("; ");
                        }
                        next.push_str(&sentence);
                    }
                    let held_by = match moai_dir_reference_note(&refs) {
                        note if note.is_empty() => String::new(),
                        note => format!("; held by {note}"),
                    };
                    why = format!("{why}{held_by}; {next}");
                }
            }
            Some(("blocked", format!("the Go-generation .moai/ stays: {why}")))
        }
        // Without a Rust marker `state_root::dir` names the earlier `.moai-cli` folder.
        "none" => held(state_root::dir(root)).map(|r| {
            (
                "blocked",
                format!("the earlier .moai-cli/ state stays: {r}"),
            )
        }),
        _ => None,
    }
}

/// The local settings file, which this update writes only through the go-state pick (#2936 L2a,
/// D1 condition 3; SPEC-20261126-go-local-settings-reference D-3).
const LOCAL_SETTINGS: &str = ".claude/settings.local.json";

/// Why the pick cannot move the folder now: each value the user has to edit, or what else keeps
/// the folder once those references are rewritten.
fn local_pick_next(picked: &go_state::GoStatePlan) -> String {
    let pick = go_state::REWRITE_PICK;
    let blocked = picked
        .local_references
        .as_ref()
        .map(|l| l.blocked.join("; "))
        .unwrap_or_default();
    if !blocked.is_empty() {
        return format!(
            "`{pick}` cannot move the folder yet: {blocked}; then run `moai project-update-plan` \
             again; a session never edits {LOCAL_SETTINGS} by hand"
        );
    }
    let why = picked
        .items
        .iter()
        .find(|i| i.path == state_root::MOAI_DIR)
        .map_or("", |i| i.reason.as_str());
    format!(
        "`{pick}` rewrites {LOCAL_SETTINGS}, but the folder still stays: {why}; once that is \
         resolved, run `moai project-update-plan` again; a session never edits that file by hand"
    )
}

/// #2936 L2b: Go references in the local settings file that do not hold the folder (a name
/// spelled with an escape): which keys (names only), that this update does not edit the file, and
/// the command that follows the user's edit.
fn local_settings_next(keys: &str) -> String {
    format!(
        "this update does not edit {LOCAL_SETTINGS}; edit or remove these keys yourself ({keys}), \
         then run `moai project-update-plan` again"
    )
}

/// #2936 L1: the top-level keys of the project and local settings files whose values name
/// `.moai/`, per file. Key names only: a value is never printed. A file that cannot be read as
/// a settings object is left out (the settings plan already reports that).
fn moai_dir_references(root: &Path) -> Vec<(&'static str, Vec<String>)> {
    let mut out = Vec::new();
    for (scope, file) in [
        (SettingsScope::Project, ".claude/settings.json"),
        (SettingsScope::Local, LOCAL_SETTINGS),
    ] {
        let Ok((_, current)) = claude::scope_view(root, scope) else {
            continue;
        };
        let mut keys: Vec<String> = current
            .iter()
            .filter(|(_, v)| v.to_string().contains(".moai/"))
            .map(|(k, _)| k.clone())
            .collect();
        keys.sort();
        if !keys.is_empty() {
            out.push((file, keys));
        }
    }
    out
}

/// `file (key, key); file (key)` for [`moai_dir_references`].
fn moai_dir_reference_note(refs: &[(&'static str, Vec<String>)]) -> String {
    refs.iter()
        .map(|(file, keys)| format!("{file} ({})", keys.join(", ")))
        .collect::<Vec<_>>()
        .join("; ")
}

fn profile_step(
    root: &Path,
    shown: &str,
    profile: &Profile,
    detected: &Result<project_detect::Detected>,
) -> Result<Step> {
    let mut desired = profile.clone();
    desired.schema_version = 2;
    desired.detected = Some(detected.clone()?);
    let plan = profile::plan(root, desired)?;
    let (state, reason) = match plan.action.as_str() {
        "create" | "update" => ("ready", "the detected facts changed".to_string()),
        "unchanged" => (
            "unchanged",
            "the profile already has the detected facts".to_string(),
        ),
        _ => (
            "conflict",
            "a key changed by hand since the last apply; it is kept".to_string(),
        ),
    };
    // The files `project-apply` writes, from the one list the apply itself asks HOME
    // confirmation over (C-733): a preview that left the baseline out made a card's write scope
    // too small.
    let files: Vec<Value> = profile::planned_writes(root, &plan)
        .into_iter()
        .map(|(path, action)| json!({"path": path, "action": action}))
        .collect();
    let mut preview = json!({
        "action": plan.action,
        "delta": plan.delta,
        "drift": plan.drift,
        "files": files,
    });
    // SPEC-20261124-project-detect-monorepo REQ-11: the recorded manifests the apply would
    // drop are named, so the user sees the loss before the plan digest is confirmed.
    let reason = if plan.dropped_manifests.is_empty() {
        reason
    } else {
        let n = plan.dropped_manifests.len();
        preview["dropped_manifests"] = json!(plan.dropped_manifests);
        format!(
            "{reason}; {n} recorded manifest{} would drop",
            if n == 1 { "" } else { "s" }
        )
    };
    let apply = (state == "ready")
        .then(|| {
            Ok::<_, String>((
                argv("project-apply", shown, &plan.plan_digest),
                encode(&plan)?,
            ))
        })
        .transpose()?;
    Ok(Step {
        name: "profile",
        state,
        reason,
        preview,
        plan_digest: Some(plan.plan_digest),
        apply,
    })
}

/// The personal-file choice as the manifest records it (#2953 F2): an `AGENTS.local.md` seen
/// once with the `.gitignore` section MoAI owns is `ignored`, without it `tracked`, neither
/// is `none`. `Err` when the record cannot tell: the section without the file, or the file
/// without the section while a user rule in `.gitignore` names it (an `ignored` choice
/// records no section then).
///
/// Since #3009 S3b the section is written for every choice (the state-folder allow-list), so
/// "the section is there" no longer means "the personal file is listed". What the section
/// lists is its recorded `kind`; a section recorded before the kind existed listed the file.
fn local_file(root: &Path, manifest: &Value) -> Result<&'static str> {
    // The personal file is recorded under either of its names (`AGENTS.local.md` before Claude
    // Code became the target, `CLAUDE.local.md` after it).
    let is_local = |v: &Value| {
        v.as_str()
            .is_some_and(|name| crate::agents::LOCAL_NAMES.contains(&name))
    };
    let created = manifest["created_once"]
        .as_array()
        .into_iter()
        .flatten()
        .any(is_local)
        // Manifests written before `created_once` recorded the file in owned_files.
        || manifest["owned_files"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|f| is_local(&f["path"]) && f["section_id"].is_null());
    // `Some(listed)` when the section is recorded: whether it lists the personal file.
    let section: Option<bool> = manifest["owned_files"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|f| f["section_id"] == crate::agents::IGNORE_SECTION)
        .map(|f| crate::agents::ignore_kind_lists_local(f["kind"].as_str()));
    let unknown = "the generation manifest does not tell whether CLAUDE.local.md is tracked \
                   or ignored; ask the user and regenerate through /moai project";
    let user_rule_decides = || -> Result<&'static str> {
        let ignore = crate::apply::read_opt(&crate::apply::target(root, ".gitignore")?)?;
        let user_rule = ignore
            .as_deref()
            .and_then(|b| std::str::from_utf8(b).ok())
            .is_some_and(crate::agents::ignore_has_any_local_rule);
        if user_rule {
            Err(unknown.into())
        } else {
            Ok("tracked")
        }
    };
    match (created, section) {
        (true, Some(true)) => Ok("ignored"),
        (false, None) | (false, Some(false)) => Ok("none"),
        (false, Some(true)) => Err(unknown.into()),
        (true, None) | (true, Some(false)) => user_rule_decides(),
    }
}

/// #2936 L2b: a workflow reference recorded while the state lived in the earlier `.moai-cli/`
/// follows the state once it has moved to `.moai/` (the go-state step moves that folder's product
/// state, not the path inside the generation manifest). Without this the generation step waits
/// for a folder that no longer exists ("workflow reference directory missing") and no command
/// ever clears it. A reference elsewhere, or a project whose state has not moved, is as recorded.
fn follow_state_dir(root: &Path, recorded: &str) -> String {
    let earlier = format!("{}/", state_root::EARLIER_PROJECT_DIR);
    match recorded.strip_prefix(&earlier) {
        Some(rest) if state_root::dir(root) == state_root::MOAI_DIR => {
            format!("{}/{rest}", state_root::MOAI_DIR)
        }
        _ => recorded.to_string(),
    }
}

/// The generation request rebuilt from the profile and the manifest's record (#2936 S1).
/// `Err` is a question for the user (the step reads `needs_decision`).
pub(crate) fn generation_request(
    root: &Path,
    profile: &Profile,
    manifest: &Value,
) -> Result<GenerationRequest> {
    let language = profile
        .language
        .as_ref()
        .and_then(|l| l.get("instruction_files"))
        .filter(|code| crate::language::is_code(code))
        .cloned()
        .unwrap_or_else(|| "en".into());
    let workflow_reference = manifest["workflow_reference"]
        .as_str()
        .map(|r| follow_state_dir(root, r))
        .unwrap_or_else(|| format!("{}/workflows/project/", state_root::dir(root)));
    let workflow_id = manifest["workflow_id"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| "project".into());
    // The project agents and skills the last generation apply recorded; a manifest without a
    // record plans none (its owned files are caught before this by `generation_step`).
    let (native_roles, skill_projections, mut project_skills) =
        generation::recorded_request_lists(manifest)?.unwrap_or_default();
    // A recorded verify skill whose run check is gone is no longer requested: the plan removes
    // the file it wrote (an edited one stays as a conflict) instead of refusing the whole step
    // (SPEC-20261128-run-check-recipe REQ-10).
    if generation::run_checks(profile).is_empty() {
        project_skills.retain(|s| s.id != generation::VERIFY_SKILL);
    }
    Ok(GenerationRequest {
        protocol_version: 1,
        language,
        workflow_reference,
        local_file: local_file(root, manifest)?.into(),
        workflow_id,
        native_roles,
        skill_projections,
        project_skills,
        picks: Vec::new(),
    })
}

/// `(section_id, path)` of every owned manifest entry that has a section.
fn owned_entries(manifest: &Value) -> impl Iterator<Item = (&str, &str)> {
    manifest["owned_files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f["section_id"].as_str()?, f["path"].as_str()?)))
}

/// The generation manifest, `Null` when there is none. Read without following a link on the way,
/// like every other manifest read.
fn read_generation_manifest(root: &Path) -> Result<Value> {
    let rel = format!("{}/manifests/generation.json", state_root::dir(root));
    Ok(
        match crate::apply::read_opt(&crate::apply::target(root, &rel)?)? {
            None => Value::Null,
            Some(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| "generation manifest unreadable; inspect before regenerating")?,
        },
    )
}

/// The manifest's owned files whose request the manifest does not record (Q1 A, #2936): a plan
/// from the stored state would drop them (a project skill plans `remove`), so the user decides
/// instead. A manifest that holds a `generation_request` (written by `generation-apply`) records
/// the request, so nothing is unrebuildable and the request is rebuilt from the record.
pub(crate) fn unrebuildable_paths(manifest: &Value) -> Vec<&str> {
    if manifest.get(generation::RECORD_KEY).is_some() {
        return Vec::new();
    }
    owned_entries(manifest)
        .filter(|(section, _)| UNREBUILDABLE.iter().any(|k| section.starts_with(k)))
        .map(|(_, path)| path)
        .collect()
}

/// The generation request the preview plans with, rebuilt from the profile and the manifest, for
/// the picks of `agents-merge-*` (`agents_local_merge::picks`). `Err` says why no request exists:
/// the generation step of the same preview reports the same cause.
pub(crate) fn rebuilt_request(root: &Path) -> Result<GenerationRequest> {
    let (profile, _) = crate::read_profile(root)?;
    if profile.is_placeholder() {
        return Err("the project profile is still the placeholder; run /moai project".into());
    }
    let manifest = read_generation_manifest(root)?;
    if !unrebuildable_paths(&manifest).is_empty() {
        return Err("the generation manifest owns project agent or skill files whose request is not recorded; regenerate them through /moai project".into());
    }
    generation_request(root, &profile, &manifest)
}

fn generation_step(root: &Path, shown: &str, profile: &Profile) -> Result<Step> {
    let manifest = read_generation_manifest(root)?;
    let kept: Vec<String> = unrebuildable_paths(&manifest)
        .into_iter()
        .map(String::from)
        .collect();
    if manifest["project_files_kept"] == json!(true) {
        // The user chose keep-project-files (note 12989): the project agent and skill files
        // stay as they are and the record follows the running build, so no build asks again.
        return Ok(Step {
            name: "generation",
            state: "unchanged",
            reason: "the project agent and skill files are kept".into(),
            preview: json!({"not_rebuilt": kept}),
            plan_digest: None,
            apply: None,
        });
    }
    if !kept.is_empty() {
        return unrecorded_step(root, shown, profile, &manifest, kept);
    }
    // R3 (#2936): a profile that is still the first-launch placeholder cannot generate; the
    // interview comes first, so no apply is printed that `generation-apply` would refuse.
    if profile.is_placeholder() {
        return Ok(Step::waiting(
            "generation",
            "needs_decision",
            "the project profile is still the placeholder a first launch writes; run \
             /moai project to answer the interview before generating",
        ));
    }
    let request = match generation_request(root, profile, &manifest) {
        Ok(r) => r,
        Err(reason) => return Ok(Step::waiting("generation", "needs_decision", &reason)),
    };
    let plan = generation::generation_plan(root, request.clone())?;
    planned_step(root, shown, &request, plan)
}

/// Why a manifest that owns project agent and skill files without a recorded request waits.
const UNRECORDED: &str = "the generation manifest owns project agent or skill files whose request \
                          is not recorded; regenerate them through /moai project";

/// What the choice `keep-project-files` does.
const KEEP_EFFECT: &str = "keep the project agent and skill files the manifest owns and their \
                           manifest lines as they are; the other managed files are still written";

/// The generation step for a manifest that owns project agent or skill files without a recorded
/// request (SPEC-20261127-update-old-manifest-way): the request cannot be rebuilt from the
/// record, so the rest of the generation is planned with the pick `keep-harness`, which leaves
/// those files and their manifest lines as they are.
///
/// - `unchanged`: every row of that plan is current.
/// - `conflict`: a managed part was edited by hand; the choices carry the pick too.
/// - `needs_decision`: there are rows to write; the user picks `keep-project-files`, or
///   regenerates the project files through `/moai project`.
/// - The same state and sentence as before when no such plan can be built.
fn unrecorded_step(
    root: &Path,
    shown: &str,
    profile: &Profile,
    manifest: &Value,
    kept: Vec<String>,
) -> Result<Step> {
    // The mark is on only when the manifest records a build older than this one; a manifest
    // this build wrote, or one with no recorded build, previews as before, with no choice.
    let mark_on = manifest["generator_version"]
        .as_str()
        .is_some_and(|recorded| crate::headver::is_newer(crate::BUILD_VERSION, recorded));
    let held = |kept: &[String]| {
        let mut preview = json!({"not_rebuilt": kept});
        if mark_on {
            preview["choices"] = json!([{
                "id": "keep-project-files",
                "recommended": true,
                "picks": [],
                "effect": KEEP_EFFECT,
                "plan_digest": null,
                "apply": {"argv": keep::keep_argv(shown), "stdin": null},
            }]);
        }
        Step {
            name: "generation",
            state: "needs_decision",
            reason: UNRECORDED.into(),
            preview,
            plan_digest: None,
            apply: None,
        }
    };
    if profile.is_placeholder() {
        return Ok(held(&kept));
    }
    let Ok(mut request) = generation_request(root, profile, manifest) else {
        return Ok(held(&kept));
    };
    request.picks = vec![crate::agents::KEEP_HARNESS.to_string()];
    let Ok(plan) = generation::generation_plan(root, request.clone()) else {
        return Ok(held(&kept));
    };
    let mut step = planned_step(root, shown, &request, plan)?;
    step.preview["not_rebuilt"] = json!(kept);
    if step.state == "ready" {
        let (words, stdin) = step.apply.take().expect("a ready step carries its command");
        step.state = "needs_decision";
        step.reason = UNRECORDED.into();
        step.preview["choices"] = json!([{
            "id": "keep-project-files",
            "recommended": true,
            "picks": request.picks,
            "effect": KEEP_EFFECT,
            "plan_digest": step.plan_digest,
            "apply": {"argv": words, "stdin": stdin},
        }]);
    }
    Ok(step)
}

/// The generation step for a plan that was built: its state, its files and the choices the
/// plan's conflicts allow.
fn planned_step(
    root: &Path,
    shown: &str,
    request: &GenerationRequest,
    plan: generation::GenerationPlan,
) -> Result<Step> {
    let choices = generation_choices(root, shown, request, &plan)?;
    let files: Vec<Value> = plan
        .files
        .iter()
        .map(|f| json!({"path": f.path, "action": f.action, "detail": f.detail}))
        .collect();
    // The row of a Go-generation `CLAUDE.md` reads `skip` in every plan until the `claude-md`
    // step has replaced the file, so it is no file to write.
    let go_file = claude_md::go_claude_md(root).is_some();
    let kept = |path: &str, action: &str| go_file && path == "CLAUDE.md" && action == "skip";
    let (state, reason) = if plan.files.iter().any(|f| f.action == "conflict") {
        ("conflict", "a managed part was edited by hand; it is kept")
    } else if plan
        .files
        .iter()
        .any(|f| f.action != "unchanged" && !kept(&f.path, &f.action))
    {
        ("ready", "managed files to write")
    } else if go_file {
        (
            "unchanged",
            "every managed file this step writes is current; the claude-md step decides about \
             CLAUDE.md",
        )
    } else {
        ("unchanged", "every managed file is current")
    };
    let apply = (state == "ready")
        .then(|| {
            Ok::<_, String>((
                argv("generation-apply", shown, &plan.plan_digest),
                encode(&plan)?,
            ))
        })
        .transpose()?;
    let mut preview =
        json!({"files": files, "warnings": plan.warnings, "host_notes": plan.host_notes});
    // The keys are absent when there is nothing to choose, so a preview without a conflict or
    // a shadowing CLAUDE.md reads as it did before (SPEC-20261119-agents-choices-step REQ-9).
    if !choices.is_empty() {
        preview["choices"] = Value::Array(choices);
    }
    if let Some(shadow) = &plan.claude_shadow {
        preview["claude_shadow"] = encode(shadow)?;
    }
    Ok(Step {
        name: "generation",
        state,
        reason: reason.into(),
        preview,
        plan_digest: Some(plan.plan_digest),
        apply,
    })
}

/// The choices a session can run after the user's pick (SPEC-20261119-agents-choices-step
/// REQ-6..8, card C-57). Each one is the whole request planned again with that choice in
/// `picks`, so its digest and its `generation-apply` command belong to that choice alone.
///
/// - `CLAUDE.md` is a conflict for a missing managed block: `append-managed` (recommended).
/// - Any conflict row at all (SPEC-20261125-update-same-bytes-no-conflict): `skip-conflicts`,
///   which keeps each conflicting file as it is and writes the rest; its effect names those files.
///
/// There is no import choice: the writer owns `CLAUDE.md`, and a project that holds an `AGENTS.md`
/// picks `move` or `leave` in the project questions instead.
///
/// A choice whose own plan still has a conflict row is left out: it could not be applied.
/// Nothing here writes.
fn generation_choices(
    root: &Path,
    shown: &str,
    request: &GenerationRequest,
    plan: &generation::GenerationPlan,
) -> Result<Vec<Value>> {
    let missing_block = plan.files.iter().any(|f| {
        f.path == "CLAUDE.md"
            && f.action == "conflict"
            && f.detail
                .as_deref()
                .is_some_and(|d| d.contains(crate::agents::BLOCK_MISSING))
    });
    // SPEC-20261125-update-same-bytes-no-conflict REQ-7 to REQ-9: any conflict row gets the skip,
    // and its effect names the files it keeps as they are; the append stays for a missing block.
    let kept: Vec<&str> = plan
        .files
        .iter()
        .filter(|f| f.action == "conflict")
        .map(|f| f.path.as_str())
        .collect();
    let skip_effect = format!(
        "keep these files as they are, the other files are still written: {}",
        kept.join(", ")
    );
    let mut sets: Vec<(&str, Vec<&str>, &str)> = Vec::new();
    if missing_block {
        sets.push((
            "append-managed",
            vec!["append-managed"],
            "add the managed section at the end of CLAUDE.md; every other byte stays",
        ));
    }
    if !kept.is_empty() {
        sets.push(("skip-conflicts", vec!["skip-conflicts"], &skip_effect));
    }
    let mut out = Vec::new();
    for (id, picks, effect) in sets {
        let mut picked = request.clone();
        // The picks the request already carries (`keep-harness`) stay with each choice.
        picked.picks = picks
            .iter()
            .map(|p| p.to_string())
            .chain(request.picks.iter().cloned())
            .collect();
        let all_picks = picked.picks.clone();
        let Ok(choice_plan) = generation::generation_plan(root, picked) else {
            continue;
        };
        if choice_plan.files.iter().any(|f| f.action == "conflict") {
            continue;
        }
        out.push(json!({
            "id": id,
            "recommended": id == "append-managed",
            "picks": all_picks,
            "effect": effect,
            "plan_digest": choice_plan.plan_digest,
            "apply": {
                "argv": argv("generation-apply", shown, &choice_plan.plan_digest),
                "stdin": encode(&choice_plan)?,
            },
        }));
    }
    Ok(out)
}

/// Q2 A (#2936): the keys MoAI already owns, without `hooks` (only `hooks-apply` writes
/// that key), are kept as they are; no key is added by default.
fn settings_step(root: &Path, shown: &str) -> Result<Step> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let path_env = std::env::var("PATH").unwrap_or_default();
    settings_step_with(root, shown, home.as_deref(), &path_env)
}

/// [`settings_step`] for a given HOME and PATH.
///
/// #3004 P4-3: the status line is `moai statusline` (`status_line::current`, the same binary
/// name the hooks call). A project with none gets it, and a status line MoAI owns in the form
/// the earlier releases wrote (`moai-cli statusline`) and the file still holds is rewritten to
/// it, both only where [`status_line::gate`] lets it through. When the gate holds, the old
/// status line stays in the printed owned keys (so nothing is rewritten) and the step says why
/// in `status_line_migration`; the hooks step is not touched, its gate is the hook gate's. An
/// edited or foreign status line is never touched and its text is never printed.
fn settings_step_with(
    root: &Path,
    shown: &str,
    home: Option<&Path>,
    path_env: &str,
) -> Result<Step> {
    let mut owned = settings_stdin(claude::owned_settings(root)?);
    let file = claude::current_settings(root)?;
    // SPEC-20261119-hooks-followups (N4): MoAI's record still owns a status line the file no
    // longer has. The plan keeps it removed (the user's edit); the step must not call that
    // "current" without saying so.
    let status_line_removed = owned.contains_key("statusLine") && !file.contains_key("statusLine");
    // #2936 R8 (Q-H1, decision 6880072221): a project that has no status line of its own gets
    // MoAI's. One it has stays as it is, and so does one MoAI wrote before.
    let intent = status_line::intent(owned.get("statusLine"), file.get("statusLine"));
    let verdict = match intent {
        status_line::Intent::Write(kind) => {
            let verdict = status_line::gate(kind, root, home, path_env);
            if verdict.is_ok() {
                owned.insert("statusLine".into(), status_line::current());
            }
            Some(verdict)
        }
        status_line::Intent::Keep(_) => None,
    };
    let desired = claude::user_settings_desired_in(root, &owned, SettingsScope::Project)?;
    let plan = claude::settings_plan_in(root, &desired, SettingsScope::Project)?;
    let mut step = settings_from_plan(shown, &plan, owned);
    // The apply also records which keys MoAI owns (C-733): that file is written with the settings.
    if let Some(files) = step.preview["files"]
        .as_array_mut()
        .filter(|f| !f.is_empty())
    {
        let record = state_root::rel(root, "manifests/claude-settings.json");
        let action = if root.join(&record).exists() {
            "update"
        } else {
            "create"
        };
        files.push(json!({"path": record, "action": action}));
    }
    step.preview["status_line_migration"] = status_line::migration(intent, verdict.as_ref());
    if let Some(Err(held)) = &verdict {
        // With nothing else to write, the hold is the news, not "current".
        if step.state == "unchanged" {
            step.state = "needs_decision";
            step.reason = held.message.clone();
        }
    }
    if status_line_removed && step.state == "unchanged" {
        step.reason = "the status line MoAI wrote was removed from .claude/settings.json by hand \
                       and is not put back; the other MoAI-owned keys are current"
            .into();
        step.preview["status_line_removed"] = json!(true);
    }
    // #2936 L1: "current" must not hide keys that still name the earlier generation's `.moai/`
    // folder: they keep the go-state step waiting, and nothing here changes them yet.
    if step.state == "unchanged" && state_root::classify(root).generation == "go" {
        let refs = moai_dir_references(root);
        if !refs.is_empty() {
            step.reason = format!(
                "{}; still naming .moai/ and holding the Go .moai/ folder (go-state step): {}",
                step.reason,
                moai_dir_reference_note(&refs)
            );
            step.preview["go_references"] = json!(refs
                .iter()
                .map(|(file, keys)| json!({"file": file, "keys": keys}))
                .collect::<Vec<_>>());
        }
    }
    Ok(step)
}

/// The keys a printed settings apply carries on stdin: the owned keys without `hooks`.
fn settings_stdin(mut owned: Map<String, Value>) -> Map<String, Value> {
    owned.remove("hooks");
    owned
}

/// `{path, action}` rows for files an apply writes: `update` for one that exists, else `create`.
fn file_rows(root: &Path, paths: &[String]) -> Vec<Value> {
    paths
        .iter()
        .map(|path| {
            let action = if root.join(path).exists() {
                "update"
            } else {
                "create"
            };
            json!({"path": path, "action": action})
        })
        .collect()
}

/// The files the settings step's apply writes (C-733): the settings file when the plan creates
/// or updates it, nothing for an unchanged file or a conflict.
fn settings_files(plan: &Value) -> Vec<Value> {
    match (plan["action"].as_str(), plan["settings_path"].as_str()) {
        (Some(action @ ("create" | "update")), Some(path)) => {
            vec![json!({"path": path, "action": action})]
        }
        _ => Vec::new(),
    }
}

/// The settings step from its plan; `owned` (without `hooks`) is the printed stdin.
fn settings_from_plan(shown: &str, plan: &Value, owned: Map<String, Value>) -> Step {
    let digest = plan["plan_digest"].as_str().map(String::from);
    let (state, reason) = match plan["action"].as_str() {
        Some("create" | "update") => ("ready", "MoAI-owned keys to restore"),
        Some("unchanged") if owned.is_empty() => (
            "unchanged",
            "MoAI owns no key in this file; the keys it has are left as they are",
        ),
        Some("unchanged") => ("unchanged", "the MoAI-owned keys are current"),
        _ => (
            "conflict",
            "a key MoAI manages was set by the user; nothing is written",
        ),
    };
    // #2383: a conflict the plan offers to replace prints that replacement as its command; it
    // runs only after the user's explicit confirmation (#2953 F6).
    let token = plan["confirm_replace"]["confirm_token"].as_str();
    let (state, reason) = match (state, token) {
        ("conflict", Some(_)) => (
            "needs_decision",
            "a key MoAI manages was set by the user; replacing it needs the user's explicit \
             confirmation (confirm_replace)",
        ),
        _ => (state, reason),
    };
    let apply = match (&digest, state, token) {
        (Some(d), "ready", _) => Some((
            argv("claude-settings-apply", shown, d),
            Value::Object(owned),
        )),
        (Some(d), "needs_decision", Some(t)) => {
            let mut words = argv("claude-settings-apply", shown, d);
            words.extend(["--confirm-replace".to_string(), t.to_string()]);
            Some((words, Value::Object(owned)))
        }
        _ => None,
    };
    Step {
        name: "claude-settings",
        state,
        reason: reason.into(),
        preview: json!({
            "action": plan["action"],
            "settings_path": plan["settings_path"],
            "files": settings_files(plan),
            "conflicts": plan["conflicts"],
            "confirm_replace": plan.get("confirm_replace"),
        }),
        plan_digest: digest,
        apply,
    }
}

/// #2936 R-B (O-1): the Go-generation hook entries in `.claude/settings.json` are replaced by
/// the MoAI hook set with `go-hooks-apply`. `replace` prints that command (`permissions` is
/// not touched), `blocked` (entries of other tools share `hooks`) waits for the user without a
/// command, `none` is `unchanged`. HOME is not read (O-3).
///
/// SPEC-20261119-hooks-followups: where the profile lists `claude`, the hooks plan of the
/// Claude host is consulted even with no Go entry left and no record (leader decision B on N1),
/// so the step's words say what the file holds and name the manual `hooks-plan` command; the
/// step itself stays `unchanged` and prints no command there. Without `claude` in the profile
/// the Go plan alone decides the step.
fn hooks_step(root: &Path, shown: &str, claude: bool) -> Result<Step> {
    let plan = crate::go_hooks::plan(root, None)?;
    let digest = plan["plan_digest"].as_str().map(String::from);
    let names = |key: &str| -> Vec<Value> {
        plan[key]
            .as_array()
            .map(|a| a.iter().filter(|v| !v.is_null()).cloned().collect())
            .unwrap_or_default()
    };
    let mut preview = json!({
        "action": plan["action"],
        "blocks": plan["blocks"],
        "go_entries": names("go_entries"),
        "kept_entries": plan["kept_entries"],
        "added_events": plan["added"].as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()),
        "scripts": names("scripts"),
        "scripts_unreferenced": names("scripts_unreferenced"),
        "scripts_missing": names("scripts_missing"),
    });
    // #2936 S-CYCLE (OQ2 H1): no Go entry is left because the Go settings moved into a backup;
    // the MoAI hook set is then written by the ordinary `hooks-apply` for Claude. C-55: the
    // same holds where MoAI's record says the hook set is installed — the file may not hold it.
    if plan["action"].as_str() == Some("none") {
        if let Some(step) = hooks_after_settings_move(root, shown, &preview, claude)? {
            return Ok(step);
        }
    }
    let (state, reason) = match plan["action"].as_str() {
        Some("replace") => (
            "ready",
            "Go-generation hook entries to replace with the MoAI hook set".to_string(),
        ),
        Some("none") => ("unchanged", "no Go-generation hooks are left".to_string()),
        _ => (
            "needs_decision",
            format!(
                "the replacement is blocked: {}; the user decides outside this route",
                plan["blocks"]
            ),
        ),
    };
    let apply = (state == "ready")
        .then(|| {
            let d = digest.as_deref().ok_or("hooks plan without a digest")?;
            Ok::<_, String>((argv("go-hooks-apply", shown, d), Value::Null))
        })
        .transpose()?;
    // C-863: what `go-hooks-apply` changes. Every Go hook script moves into the receipt's archive
    // with its folder (the receipt aside), then the settings file and MoAI's ownership record
    // are written, the two files `hooks-apply` writes.
    if state == "ready" {
        let moved: Vec<Value> = names("scripts")
            .iter()
            .filter_map(Value::as_str)
            .map(|s| json!({"path": format!("{}/{s}", crate::go_hooks::GO_HOOK_DIR), "action": "move"}))
            .collect();
        let (paths, _) = crate::hooks::written_files(root, "claude")?;
        let mut files = moved;
        files.extend(file_rows(root, &paths));
        preview["files"] = Value::Array(files);
    }
    Ok(Step {
        name: "hooks",
        state,
        reason,
        preview,
        plan_digest: digest,
        apply,
    })
}

/// #2936 S-CYCLE (OQ2 H1): the Go settings moved into a backup (a committed `go-state-apply`
/// whose receipt is not reverted holds them), so the Go hook entries are gone with them and
/// `go-hooks-apply` has nothing to replace, yet the new settings carry no hook set. The step
/// then prints `hooks-apply --host claude`. Without such a receipt (a project that never had
/// Go settings, or a reverted move) it offers nothing: `None`.
///
/// C-55: a project whose ownership record names the MoAI hook set is planned the same way, so
/// a settings file that lost its `hooks` key (the record is not tracked by git, the file is)
/// reads `ready` here and never `unchanged`.
///
/// SPEC-20261119-hooks-followups: with `claude` in the profile's hosts the plan is made in every
/// case (no record, no move either), and the words of the step say what the file holds: a
/// `hooks` key that is not the MoAI set is never "current" (N3), and an unreadable record names
/// its file and the next step (N5). Without a move and without a record the step is `ready` and
/// its apply installs the MoAI hook set — the flip hooks-followups D-2's own Undo cell announced,
/// decided for a project default install (SPEC-20261203-project-hooks-default); the status line
/// half installs through the settings step above it, `preview.configured` reads as `hooks-status`
/// does.
fn hooks_after_settings_move(
    root: &Path,
    shown: &str,
    base: &Value,
    claude: bool,
) -> Result<Option<Step>> {
    let moved = go_state::backed_up_settings(root)?.is_some();
    let recorded = crate::hooks::installed(root, "claude").map_err(|e| record_error(root, &e))?;
    if !claude && !moved && !recorded {
        return Ok(None);
    }
    let plan = crate::hooks::plan(root, "claude", None)?;
    let digest = plan["plan_digest"].as_str().map(String::from);
    let mut preview = base.clone();
    preview["action"] = plan["action"].clone();
    preview["host"] = json!("claude");
    preview["hooks"] = plan["hooks"].clone();
    let offer = moved || recorded;
    let (state, reason): (&'static str, String) = match plan["action"].as_str() {
        Some("create" | "update") if moved => (
            "ready",
            "the Go settings moved into the backup and took their hook entries with them; the \
             MoAI hook set is not in the new settings yet"
                .into(),
        ),
        Some("create" | "update") if recorded => (
            "ready",
            "MoAI's record names the MoAI hook set, but .claude/settings.json does not hold it"
                .into(),
        ),
        Some("create" | "update") => {
            preview["configured"] = json!(hook_status_configured(root));
            (
                "ready",
                format!(
                    "no MoAI hook set is installed in .claude/settings.json (hooks-plan reads \
                     {}); the step's apply installs the MoAI hook set, and the settings step \
                     above it installs the status line",
                    plan["action"].as_str().unwrap_or("update")
                ),
            )
        }
        Some("unchanged") => {
            let (state, reason) = unchanged_hooks(root, &mut preview)?;
            (state, reason.into())
        }
        _ if !offer => (
            "unchanged",
            "the MoAI hook set conflicts with a key the user set in .claude/settings.json (hooks-plan \
             reads conflict); this step prints no command and nothing is written"
                .into(),
        ),
        _ => (
            "conflict",
            "the MoAI hook set conflicts with a key the user set in .claude/settings.json; \
             nothing is written"
                .into(),
        ),
    };
    let apply = match (&digest, state) {
        (Some(d), "ready") => Some((
            [
                "moai",
                "hooks-apply",
                shown,
                "--host",
                "claude",
                "--plan-digest",
                d,
                "--permission-reference",
                PERMISSION_PLACEHOLDER,
            ]
            .map(String::from)
            .to_vec(),
            Value::Null,
        )),
        _ => None,
    };
    // The two files `hooks-apply` writes (C-733), from the list its own revert reads.
    if state == "ready" {
        let (paths, _) = crate::hooks::written_files(root, "claude")?;
        preview["files"] = Value::Array(file_rows(root, &paths));
    }
    Ok(Some(Step {
        name: "hooks",
        state,
        reason,
        preview,
        plan_digest: digest,
        apply,
    }))
}

/// What `hooks-status` reads for the Claude host's `configured` (`yes`, `no`, `drifted`,
/// `legacy_binary`); `drifted` when the status cannot be read.
fn hook_status_configured(root: &Path) -> String {
    crate::hooks::status(root, "claude", None, "")
        .ok()
        .and_then(|s| s["configured"].as_str().map(String::from))
        .unwrap_or_else(|| "drifted".into())
}

/// What a hooks plan that reads `unchanged` means for the `hooks` key the file holds now: the
/// MoAI set is "current" only where the key is that set. An edit of it is kept and said to be
/// one (the status reads `drifted`); an empty key leaves no hook in effect, no command changes
/// a key the user edited, so the step waits for the user and names the way out.
fn unchanged_hooks(root: &Path, preview: &mut Value) -> Result<(&'static str, &'static str)> {
    let held = crate::claude::read_existing(&root.join(".claude/settings.json"))?
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.get("hooks").cloned())
        .unwrap_or(Value::Null);
    if held == Value::Object(crate::hooks::hooks_object("claude")?) {
        return Ok(("unchanged", "the MoAI hook set is current"));
    }
    let empty = held.is_null() || held.as_object().is_some_and(|m| m.is_empty());
    preview["configured"] = json!("drifted");
    preview["hooks_in_effect"] = json!(!empty);
    Ok(if empty {
        (
            "needs_decision",
            "`hooks` in .claude/settings.json is empty, so no hook is in effect, and no moai \
             command changes a key you edited; to get the MoAI hooks back, remove the `hooks` \
             key from the file by hand and plan again",
        )
    } else {
        (
            "unchanged",
            "`hooks` in .claude/settings.json is not the MoAI hook set (your edit is kept and \
             hooks-status reads drifted); no moai command changes it",
        )
    })
}

/// The message of an unreadable ownership record, with its file and the next step (N5): the
/// record is MoAI's own file under the state folder and no command repairs it. A message that is
/// not about the record (the settings file itself) stays as it is.
fn record_error(root: &Path, e: &str) -> String {
    // The claude record is read through the settings state, whose refusals name the cause
    // ("symlink target refused", "target is not a bounded regular file", "target read failed")
    // but not the file, and none of them carries "receipt" — name the record here, like the
    // receipt errors below do (card C-107 slice 2: a refusal names its file).
    let e = if e.starts_with("symlink target refused")
        || e.starts_with("target is not a bounded regular file")
        || e.starts_with("target read failed")
    {
        format!("{e}: the ownership receipt is unreadable")
    } else {
        e.to_string()
    };
    if !e.contains("receipt") {
        return e;
    }
    format!(
        "the ownership record {} cannot be read ({e}); no moai command repairs it: read it, \
         move it aside by hand if it is damaged, and plan again",
        state_root::rel(root, "manifests/claude-settings.json")
    )
}

fn github_step(root: &Path, shown: &str) -> Result<Step> {
    let plan = github_templates::github_plan(
        root,
        GithubRequest {
            protocol_version: 1,
            github_issues: None,
            language: None,
        },
    )?;
    let files: Vec<Value> = plan
        .files
        .iter()
        .map(|f| json!({"path": f.path, "action": f.action, "detail": f.detail}))
        .collect();
    let (state, reason) = if plan.files.is_empty() {
        ("skip", "the project did not opt in to GitHub templates")
    } else if plan.files.iter().any(|f| f.action == "conflict") {
        ("conflict", "a template was edited by hand; it is kept")
    } else if plan
        .files
        .iter()
        .any(|f| f.action != "unchanged" || f.adopt_baseline)
    {
        ("ready", "templates to write or record")
    } else {
        ("unchanged", "every template is current")
    };
    // The apply also records the templates' baselines in their manifest (C-733).
    let mut files = files;
    if state == "ready" {
        files.extend(file_rows(root, &[github_templates::manifest_rel(root)]));
    }
    let apply = (state == "ready")
        .then(|| {
            Ok::<_, String>((
                argv("github-apply", shown, &plan.plan_digest),
                encode(&plan)?,
            ))
        })
        .transpose()?;
    Ok(Step {
        name: "github",
        state,
        reason: reason.into(),
        preview: json!({"files": files, "notes": plan.notes}),
        plan_digest: Some(plan.plan_digest),
        apply,
    })
}

/// `ci` (SPEC-20261122-project-ci-design REQ-6, REQ-7): the CI workflow files of the project's
/// saved answers and declared checks. It is shown only once the profile holds CI answers, right
/// after `github`, and its printed command is `project-ci-apply` with the plan's digest. A file
/// MoAI wrote that the answers no longer produce is listed (`stale`) and kept; it never makes
/// the step `ready` by itself, since only the user's pick removes it.
fn ci_step(root: &Path, shown: &str) -> Result<Step> {
    let request = |language: Option<&str>| CiRequest {
        protocol_version: 1,
        runs_per_month: None,
        language: language.map(String::from),
        remove: Vec::new(),
    };
    let mut plan = project_ci_plan::ci_plan(root, request(None))?;
    // The update asks nothing, so it keeps the language the files were written in: a file that
    // differs from the English rendering and carries Korean comments is planned again in Korean.
    if plan
        .files
        .iter()
        .any(|f| f.action == "merge" && has_korean_text(&root.join(&f.path)))
    {
        plan = project_ci_plan::ci_plan(root, request(Some("ko")))?;
    }
    let mut files: Vec<Value> = plan
        .files
        .iter()
        .map(|f| json!({"path": f.path, "action": f.action, "jobs": f.jobs, "detail": f.detail}))
        .collect();
    let writes = |a: &str| matches!(a, "create" | "merge" | "remove");
    // C-863: the apply also records the CI manifest, when its bytes change (receipts aside).
    let publishes_files = plan
        .files
        .iter()
        .any(|f| writes(&f.action) || f.adopt_baseline)
        && !plan.files.iter().any(|f| f.action == "conflict");
    if publishes_files && project_ci_plan::manifest_changes(root, &plan)? {
        let rel = project_ci_plan::manifest_rel(root);
        files.extend(file_rows(root, &[rel]));
    }
    let (state, reason) = if plan.files.is_empty() {
        ("skip", "nothing is planned; the notes say why")
    } else if plan.files.iter().any(|f| f.action == "conflict") {
        ("conflict", "a workflow file was edited by hand; it is kept")
    } else if plan
        .files
        .iter()
        .any(|f| writes(&f.action) || f.adopt_baseline)
    {
        ("ready", "workflow files to write or record")
    } else if plan.files.iter().any(|f| f.action == "stale") {
        (
            "unchanged",
            "a workflow file is no longer generated and is kept until you pick its removal",
        )
    } else {
        ("unchanged", "every workflow file is current")
    };
    let apply = (state == "ready")
        .then(|| {
            Ok::<_, String>((
                argv("project-ci-apply", shown, &plan.plan_digest),
                encode(&plan)?,
            ))
        })
        .transpose()?;
    Ok(Step {
        name: "ci",
        state,
        reason: reason.into(),
        preview: json!({
            "files": files,
            "notes": plan.notes,
            "estimate": plan.estimate,
            "preserved": plan.preserved,
        }),
        plan_digest: Some(plan.plan_digest),
        apply,
    })
}

/// Whether the regular file at `path` (never a link, at most 256 KiB) holds a Hangul syllable.
/// The file is opened once, without following a link, and the opened file itself is judged, so a
/// link put in the place of the file after any earlier look is never followed.
fn has_korean_text(path: &Path) -> bool {
    use std::io::Read;
    let Ok(file) = open_without_following(path) else {
        return false;
    };
    let regular = file
        .metadata()
        .is_ok_and(|m| m.file_type().is_file() && m.len() <= 256 * 1024);
    let mut text = String::new();
    regular
        && file.take(256 * 1024).read_to_string(&mut text).is_ok()
        && text.chars().any(|c| ('\u{ac00}'..='\u{d7a3}').contains(&c))
}

/// Opens `path` for reading; a link at `path` is refused by the open itself, and a named pipe does
/// not block it.
#[cfg(unix)]
fn open_without_following(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

/// Opens `path` for reading after a look that it is no link; a host without `O_NOFOLLOW` keeps
/// that one look.
#[cfg(not(unix))]
fn open_without_following(path: &Path) -> std::io::Result<std::fs::File> {
    if std::fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(std::io::Error::other("a link is not read"));
    }
    std::fs::File::open(path)
}

/// The install steps that wait for the profile or for the backup phase, in the order they are
/// printed and applied; `hooks` follows `claude-settings` (#2936 R-B). The retired-hosts step
/// is not one of them: it reads no file content, so nothing makes it stale (see [`host_steps`]).
const INSTALL: [&str; 5] = [
    "profile",
    "generation",
    "claude-settings",
    "hooks",
    "github",
];

/// The host steps as this module's steps: the one information step about the retired hosts,
/// which every preview carries after the install steps above.
fn host_steps(root: &Path) -> Vec<Step> {
    project_hosts::steps(root)
        .into_iter()
        .map(|h| Step {
            name: h.name,
            state: h.state,
            reason: h.reason,
            preview: h.preview,
            plan_digest: h.plan_digest,
            apply: h.apply,
        })
        .collect()
}

fn install_steps(
    root: &Path,
    shown: &str,
    detected: &Result<project_detect::Detected>,
) -> Vec<Step> {
    let profile = match crate::read_profile(root) {
        Ok((p, _)) => p,
        Err(e) if e == "project profile missing" => {
            return INSTALL
                .map(|n| Step::waiting(n, "needs_decision", NO_PROFILE))
                .into_iter()
                .collect();
        }
        Err(e) => {
            let mut steps = vec![Step::waiting("profile", "blocked", &e)];
            steps.push(Step::waiting("generation", "blocked", &e));
            steps.push(or_blocked("claude-settings", settings_step(root, shown)));
            steps.push(or_blocked("hooks", hooks_step(root, shown, false)));
            steps.push(or_blocked("github", github_step(root, shown)));
            hooks_after_settings(&mut steps);
            return steps;
        }
    };
    let profile_step = or_blocked("profile", profile_step(root, shown, &profile, detected));
    let generation = if profile_step.state == "ready" {
        Step::waiting("generation", "blocked", AFTER_PROFILE)
    } else {
        or_blocked("generation", generation_step(root, shown, &profile))
    };
    let claude = profile.hosts.iter().any(|h| h == "claude");
    let mut steps = vec![
        profile_step,
        generation,
        or_blocked("claude-settings", settings_step(root, shown)),
        or_blocked("hooks", hooks_step(root, shown, claude)),
        or_blocked("github", github_step(root, shown)),
    ];
    // The `ci` step follows `github` once the profile holds CI answers.
    if profile.ci.is_some() {
        steps.push(or_blocked("ci", ci_step(root, shown)));
    }
    hooks_after_settings(&mut steps);
    steps
}

/// The `hooks` step waits while the `claude-settings` step has a command to run (#3028 audit
/// B1): both rewrite `.claude/settings.json` and the `go-hooks-apply` digest binds that file's
/// bytes, so the second command of one preview would always be refused as a stale plan. The
/// next preview, made after the settings apply, plans the hooks step against the new file.
fn hooks_after_settings(steps: &mut [Step]) {
    let pending = steps
        .iter()
        .any(|s| s.name == "claude-settings" && s.apply.is_some());
    if !pending {
        return;
    }
    if let Some(hooks) = steps
        .iter_mut()
        .find(|s| s.name == "hooks" && s.apply.is_some())
    {
        *hooks = Step::waiting("hooks", "blocked", AFTER_SETTINGS);
    }
}

/// Whether the backup phase still has something to do that makes the later previews stale: the
/// go-state step wants a decision (a move, or a user fix it cannot print), or the go-settings
/// step has a command to run (#2936 L2a). A held go-settings step (`needs_decision` without a
/// command) changes nothing, so it does not count, and neither does a go-state step that only
/// offers the local settings pick (`pick_only`, see [`offers_only_the_pick`]).
fn backup_pending(backup: &[Step], pick_only: bool) -> bool {
    backup.iter().any(|s| match s.name {
        "go-state" => s.state == "needs_decision" && !pick_only,
        "go-settings" => s.apply.is_some(),
        _ => false,
    })
}

/// Whether the `claude-md` step has to wait: the go-settings step has a command, or the go-state
/// step has a move to make, also while that move waits behind the go-settings or `reports` apply
/// (it then prints no command of its own). The `reports` and `go-residue` commands never change
/// what the step reads, so they do not hold it. A go-state step that only offers the local
/// settings pick (`pick_only`) has no move to make and holds nothing.
fn claude_md_waits(backup: &[Step], pick_only: bool) -> bool {
    backup_pending(backup, pick_only)
        || backup.iter().any(|s| {
            s.name == "go-state"
                && !pick_only
                && (s.apply.is_some()
                    || (s.state == "blocked"
                        && (s.reason == AFTER_GO_SETTINGS || s.reason == AFTER_REPORTS)))
        })
}

/// The merge phase (#2936 R10): `AGENTS.local.md` into `AGENTS.md`. It waits while the backup
/// phase has a move to make, and while the generation step has files to write.
fn merge_steps(
    root: &Path,
    shown: &str,
    backup: &[Step],
    pick_only: bool,
    install: &[Step],
) -> Vec<Step> {
    const NAME: &str = "agents-local-merge";
    const SETTINGS: &str = "claude-settings-merge";
    // A project without `AGENTS.md` and `AGENTS.local.md` has no pick to wait for.
    let holds_agents = fs::symlink_metadata(root.join("AGENTS.md")).is_ok()
        || fs::symlink_metadata(root.join("AGENTS.local.md")).is_ok();
    // While `CLAUDE.md` is a Go-generation instruction file the `claude-md` step asks about it,
    // and neither step that writes instruction files runs or waits to run.
    let held = claude_md::go_claude_md(root)
        .is_some()
        .then_some(agents_local_merge::HELD_BY_CLAUDE_MD);
    if backup_pending(backup, pick_only) {
        let mut steps = Vec::new();
        if let Some(reason) = held {
            steps.push(Step::waiting(PICKS, "skip", reason));
            steps.push(Step::waiting(NAME, "skip", reason));
        } else {
            if holds_agents {
                steps.push(Step::waiting(PICKS, "blocked", AFTER_BACKUP));
            } else {
                steps.push(picks_none(root));
            }
            steps.push(Step::waiting(NAME, "blocked", AFTER_BACKUP));
        }
        steps.push(Step::waiting(SETTINGS, "blocked", AFTER_BACKUP));
        return steps;
    }
    let pending = |step: &str| {
        install
            .iter()
            .any(|s| s.name == step && matches!(s.state, "ready" | "needs_decision"))
    };
    let state_of = |step: &str| install.iter().find(|s| s.name == step).map(|s| s.state);
    // The pick plans the generation writer, whose digest binds the profile and every file the
    // generation step is still to write: with either to run, its digest would be stale.
    let picks = if let Some(reason) = held {
        Step::waiting(PICKS, "skip", reason)
    } else if !holds_agents {
        picks_none(root)
    } else if state_of("generation") == Some("ready") {
        Step::waiting(PICKS, "blocked", AFTER_INSTALL)
    } else if state_of("profile") == Some("ready") {
        Step::waiting(PICKS, "blocked", AFTER_PROFILE)
    } else {
        or_blocked(PICKS, agents_picks_step(root, shown))
    };
    // A declined pick still reads as pending below: declining it must not open a new question
    // about the same file, so the merge decision follows the pick as it was before the record.
    let picks_pending = matches!(picks.state, "needs_decision" | "conflict");
    let agents = if let Some(reason) = held {
        Step::waiting(NAME, "skip", reason)
    } else if install
        .iter()
        .any(|s| s.name == "generation" && s.state == "ready")
    {
        Step::waiting(NAME, "blocked", AFTER_INSTALL)
    } else if picks_pending {
        // The text of `AGENTS.local.md` goes into `CLAUDE.local.md` through the pick `move`.
        Step::waiting(NAME, "skip", AFTER_PICKS)
    } else {
        or_blocked(NAME, agents_local_merge_step(root, shown))
    };
    // The settings merge reads the file the install step writes: with something to merge, its
    // digest would be stale before that step ran.
    let settings = or_blocked(
        SETTINGS,
        claude_settings_merge_step(root, shown, pending("claude-settings")),
    );
    // The user's declines (SPEC-20261125-update-declined-steps): a step that would ask and holds
    // the source it was declined for reads `skip`. A record that cannot be read changes nothing.
    let record = declined::read(root).unwrap_or_default();
    let sha_in = |step: &Step, key: &[&str]| {
        let mut v = &step.preview;
        for k in key {
            v = &v[*k];
        }
        v.as_str().map(String::from)
    };
    let picks_sha = declined::picks_source_sha256(root);
    let agents_sha = sha_in(&agents, &["source", "sha256"]);
    let settings_sha = sha_in(&settings, &["backup_sha256"]);
    vec![
        declined::read_step(shown, &record, picks, picks_sha),
        declined::read_step(shown, &record, agents, agents_sha),
        declined::read_step(shown, &record, settings, settings_sha),
    ]
}

/// The step name of the picks for a project that holds `AGENTS.md` or `AGENTS.local.md`.
const PICKS: &str = "agents-picks";
/// Why the personal-file merge skips while a pick is pending.
const AFTER_PICKS: &str =
    "the text of AGENTS.local.md goes into CLAUDE.local.md through the pick `move` of the agents-picks step";

/// No pick is offered, but a project that holds only `.claude/AGENTS.md` is still warned: the
/// first CLAUDE file the generation step writes makes Claude Code stop reading it.
fn picks_none(root: &Path) -> Step {
    let mut step = Step::waiting(
        PICKS,
        "skip",
        "no AGENTS.md and no AGENTS.local.md in this project",
    );
    if let Some(warning) =
        agents_local_merge::hidden_files_warning_except(root, "CLAUDE.md", &["AGENTS.md"])
    {
        step.preview = json!({"offer": "none", "warnings": [warning]});
    }
    step
}

/// The picks `move`, `leave` and `remove-originals` for a project that holds `AGENTS.md` or
/// `AGENTS.local.md` (SPEC-20261122-claude-md-project-picks,
/// SPEC-20261124-claude-md-product-next). Each choice prints the one command
/// that applies it (`agents-merge-apply … --pick <id>`) and its own plan digest; nothing is
/// written here. A pick that would be refused (a link, a file that is not text, a conflict) is not
/// printed as a command and is named under `blocked`.
///
/// - `needs_decision`: the user picks one of the choices (`move` or `leave`), also in a project
///   whose CLAUDE files import an original.
/// - `conflict`: `move` is refused; only `leave` remains.
/// - `optional`: the text is in the CLAUDE files and `remove-originals` is the only choice; the
///   preview still reads as up to date.
/// - `unchanged`: no CLAUDE file imports an original that is there, nothing is left to move and no
///   original can be deleted (`CLAUDE.md` holds the text or names `@AGENTS.md`); nothing is
///   offered.
/// - `skip`: nothing to offer, or no generation request can be built (the generation step says
///   why).
fn agents_picks_step(root: &Path, shown: &str) -> Result<Step> {
    let offer = agents_local_merge::picks::offer(root, || rebuilt_request(root))?;
    let reason = offer["reason"].as_str().unwrap_or_default().to_string();
    match offer["offer"].as_str() {
        Some("picks" | "originals") => {}
        Some("settled") => {
            return Ok(Step {
                name: PICKS,
                state: "unchanged",
                reason,
                preview: json!({"offer": "settled"}),
                plan_digest: None,
                apply: None,
            })
        }
        other => {
            return Ok(Step {
                name: PICKS,
                state: "skip",
                reason: if other == Some("unavailable") {
                    format!("no pick can be planned: {reason}")
                } else {
                    reason
                },
                preview: json!({"offer": other}),
                plan_digest: None,
                apply: None,
            })
        }
    }
    let mut choices = Vec::new();
    let mut blocked = Vec::new();
    for c in offer["choices"].as_array().into_iter().flatten() {
        let (Some(id), Some(digest)) = (c["id"].as_str(), c["plan_digest"].as_str()) else {
            continue;
        };
        if c["state"] != "ready" {
            blocked.push(json!({"id": id, "blocked": c["blocked"]}));
            continue;
        }
        let mut words = argv("agents-merge-apply", shown, digest);
        let at = words.len() - 2;
        words.splice(at..at, ["--pick".to_string(), id.to_string()]);
        choices.push(json!({
            "id": id,
            "recommended": c["recommended"],
            "state": c["state"],
            "effect": c["effect"],
            "plan_digest": digest,
            "writes": c["writes"],
            "deletes": c["deletes"],
            "parts": c["parts"],
            "warnings": c["warnings"],
            "apply": {"argv": words, "stdin": Value::Null},
        }));
    }
    // Every pick that writes is refused when only `leave` is still ready.
    let refused = !blocked.is_empty() && choices.iter().all(|c| c["id"] == "leave");
    let (state, reason) = if offer["offer"] == "originals" {
        ("optional", reason.as_str())
    } else if refused {
        (
            "conflict",
            "every pick that writes is refused for the files named under blocked; only leave remains",
        )
    } else {
        (
            "needs_decision",
            "the project holds AGENTS.md or AGENTS.local.md; the user picks move (recommended) or \
             leave",
        )
    };
    Ok(Step {
        name: PICKS,
        state,
        reason: reason.into(),
        preview: json!({
            "offer": offer["offer"],
            "warnings": offer["warnings"],
            "blocked": blocked,
            "choices": choices,
        }),
        plan_digest: None,
        apply: None,
    })
}

/// The settings merge (#2936 R8): what the user had set in the Go generation's
/// `.claude/settings.json`, read from the copy `go-state-apply` moved into its backup, offered
/// back key by key. The printed command is the ordinary `claude-settings-apply` with the
/// owned keys plus every carriable candidate on stdin, so ownership, the three-way plan and the
/// digest are the ones that file already has; a merge of only some keys is a new
/// `claude-settings-plan` with fewer keys.
fn claude_settings_merge_step(root: &Path, shown: &str, install_pending: bool) -> Result<Step> {
    const NAME: &str = "claude-settings-merge";
    let Some(found) = claude_settings_merge::candidates(root)? else {
        return Ok(Step::waiting(
            NAME,
            "skip",
            "no earlier settings.json was moved into a backup, so there is nothing to merge back",
        ));
    };
    let preview = |extra: Value| {
        json!({
            "backup": found.rel,
            "backup_sha256": found.sha256,
            "candidates": found.rows,
            "commit_notice": "a merged value is written to .claude/settings.json, a file that \
                              is usually committed",
            "plan": extra,
        })
    };
    if found.carry.is_empty() {
        return Ok(Step {
            name: NAME,
            state: "skip",
            reason: "nothing in the earlier settings can be merged back; the file stays in the \
                     backup"
                .into(),
            preview: preview(Value::Null),
            plan_digest: None,
            apply: None,
        });
    }
    if install_pending {
        return Ok(Step {
            name: NAME,
            state: "blocked",
            reason: AFTER_INSTALL.into(),
            preview: preview(Value::Null),
            plan_digest: None,
            apply: None,
        });
    }
    let mut stdin = settings_stdin(claude::owned_settings(root)?);
    for (key, value) in &found.carry {
        stdin.insert(key.clone(), value.clone());
    }
    let desired = claude::user_settings_desired_in(root, &stdin, SettingsScope::Project)?;
    let plan = claude::settings_plan_in(root, &desired, SettingsScope::Project)?;
    let digest = plan["plan_digest"].as_str().map(String::from);
    let (state, reason) = match plan["action"].as_str() {
        Some("create" | "update") => (
            "needs_decision",
            "earlier settings the user had can be merged back; which ones is the user's choice",
        ),
        Some("unchanged") => ("unchanged", "the earlier settings are already in the file"),
        _ => (
            "conflict",
            "a key was changed in the file since MoAI wrote it; nothing is merged",
        ),
    };
    let conflicts: Vec<String> = plan["conflicts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| k.as_str().map(String::from))
        .collect();
    let file = plan["settings_path"]
        .as_str()
        .unwrap_or(".claude/settings.json");
    // REQ-9: a conflict names the keys and the file, and the two ways out.
    let reason = if state == "conflict" && !conflicts.is_empty() {
        format!(
            "{file} holds a different value than the earlier settings for {}; nothing is merged: \
             keep the file's value for them and merge the rest (keep-mine), or skip this step",
            conflicts.join(", ")
        )
    } else {
        reason.to_string()
    };
    let mut pv = preview(json!({
        "action": plan["action"],
        "settings_path": plan["settings_path"],
        "conflicts": plan["conflicts"],
    }));
    // C-863: what `claude-settings-apply` writes with this stdin; only the command the step
    // prints writes anything.
    pv["files"] = Value::Array(if state == "needs_decision" {
        settings_apply_rows(root, &plan)
    } else {
        Vec::new()
    });
    if state == "conflict" && !conflicts.is_empty() {
        let keep = claude::current_settings(root).ok().and_then(|current| {
            let mut mine = stdin.clone();
            for key in &conflicts {
                match current.get(key) {
                    Some(v) => mine.insert(key.clone(), v.clone()),
                    None => mine.remove(key),
                };
            }
            let desired =
                claude::user_settings_desired_in(root, &mine, SettingsScope::Project).ok()?;
            let plan = claude::settings_plan_in(root, &desired, SettingsScope::Project).ok()?;
            keep_mine_choice(root, shown, &conflicts, &plan, mine)
        });
        let declining = declined::decline_object(shown, NAME, &found.sha256, false);
        let skip = json!({
            "id": "skip",
            "effect": declining["effect"],
            "files": declining["files"],
            "apply": {"argv": declined::decline_argv(shown, NAME, &found.sha256), "stdin": Value::Null},
        });
        pv["choices"] = json!(keep.into_iter().chain([skip]).collect::<Vec<_>>());
    }
    let apply = match (&digest, state) {
        (Some(d), "needs_decision") => Some((
            argv("claude-settings-apply", shown, d),
            Value::Object(stdin),
        )),
        _ => None,
    };
    Ok(Step {
        name: NAME,
        state,
        reason,
        preview: pv,
        plan_digest: digest,
        apply,
    })
}

/// The `keep-mine` choice (REQ-11, REQ-12): the settings apply whose stdin leaves each conflicting
/// key at the file's value. `plan` is the plan made with that stdin; with a conflict left, or with
/// nothing to write, there is no such command and the choice is left out.
fn keep_mine_choice(
    root: &Path,
    shown: &str,
    conflicts: &[String],
    plan: &Value,
    stdin: Map<String, Value>,
) -> Option<Value> {
    if !matches!(plan["action"].as_str(), Some("create" | "update")) {
        return None;
    }
    let digest = plan["plan_digest"].as_str()?;
    Some(json!({
        "id": "keep-mine",
        "effect": format!(
            "the file keeps its value for {}; the other earlier settings are merged back, and \
             this step still names the key until you choose skip",
            conflicts.join(", ")
        ),
        "plan_digest": digest,
        "files": settings_apply_rows(root, plan),
        "apply": {"argv": argv("claude-settings-apply", shown, digest), "stdin": Value::Object(stdin)},
    }))
}

/// C-863: the files a `claude-settings-apply` of `plan` writes: the settings file and MoAI's
/// record of the keys it owns (the receipt log aside); nothing when the plan writes nothing.
fn settings_apply_rows(root: &Path, plan: &Value) -> Vec<Value> {
    let mut rows = settings_files(plan);
    if !rows.is_empty() {
        let record = state_root::rel(root, "manifests/claude-settings.json");
        rows.extend(file_rows(root, &[record]));
    }
    rows
}

/// C-863: the files and folders a `go-state-apply` of `plan` moves, copies or creates. A folder
/// row covers every file under it (the Go folder's rename, the dated backup area, whose
/// `<UTC>` is the apply's stamp); the receipt inside the backup area is covered by its row.
fn go_state_files(root: &Path, plan: &go_state::GoStatePlan) -> Vec<Value> {
    let row = |path: &str, action: &str| json!({"path": path, "action": action});
    let mut rows = Vec::new();
    for item in plan.items.iter().filter(|i| i.action == "move") {
        // A folder with an entry that stays is not moved as a whole: the entries that move
        // have rows of their own below.
        let under = format!("{}/", item.path);
        let keeps_an_entry = plan
            .state_moves
            .iter()
            .any(|m| m.action == "leave" && m.from.starts_with(&under));
        if !keeps_an_entry {
            rows.push(row(&item.path, "move"));
        }
    }
    if let Some(backup) = &plan.go_backup {
        rows.push(row(backup, "create"));
    }
    for m in &plan.state_moves {
        match m.action.as_str() {
            "move" => {
                rows.push(row(&m.from, "move"));
                rows.push(row(&m.to, "create"));
            }
            "set-aside" => rows.push(row(&m.from, "move")),
            _ => {}
        }
    }
    for r in plan.restores.iter().filter(|r| r.action == "copy") {
        rows.push(row(&r.to, "create"));
    }
    for f in plan.root_files.iter().filter(|f| f.action == "move") {
        rows.push(row(&f.path, "move"));
    }
    if let Some(area) = &plan.backup_to {
        rows.push(row(area, "create"));
        if let Some((folder, _)) = area.rsplit_once('/') {
            let ignore = format!("{folder}/.gitignore");
            // The apply writes the backup area's `.gitignore` only where there is none.
            if plan.layout == "folder_moves" || !root.join(&ignore).exists() {
                rows.push(row(&ignore, "create"));
            }
        }
    }
    if matches!(plan.layout, "folder_moves" | "legacy_into_new") {
        let marker = format!("{}/{}", state_root::MOAI_DIR, state_root::NEW_MARKER);
        rows.push(row(&marker, "create"));
    }
    rows
}

fn agents_local_merge_step(root: &Path, shown: &str) -> Result<Step> {
    let plan = agents_local_merge::plan(root)?;
    let digest = plan["plan_digest"].as_str().map(String::from);
    let reason = plan["reason"].as_str().unwrap_or_default().to_string();
    let state = match plan["action"].as_str() {
        Some("merge") => "needs_decision",
        Some("unchanged") => "unchanged",
        Some("none") => "skip",
        Some("conflict") => "conflict",
        _ => "blocked",
    };
    // A plan that warns Claude Code would stop reading `AGENTS.md` prints one more placeholder,
    // the confirmation token of that plan; the caller fills it in only after the user said yes
    // to the warning, and the apply refuses without it. It sits before the permission
    // reference, which stays the last word.
    let needs_confirmation = plan["needs_confirmation"].as_bool() == Some(true);
    let apply = match (&digest, state) {
        (Some(d), "needs_decision") => {
            let mut words = argv("agents-merge-apply", shown, d);
            if needs_confirmation {
                let at = words.len() - 2;
                words.splice(
                    at..at,
                    [
                        "--confirm-warnings".to_string(),
                        CONFIRM_PLACEHOLDER.to_string(),
                    ],
                );
            }
            Some((words, Value::Null))
        }
        _ => None,
    };
    // C-863: what the printed `agents-merge-apply` writes: the personal file, and `.gitignore`
    // where the plan adds a line (the receipt folder aside); the source file stays.
    let mut written: Vec<String> = Vec::new();
    if state == "needs_decision" {
        if let Some(path) = plan["target"]["path"].as_str() {
            written.push(path.to_string());
        }
        if plan["gitignore"]["action"] == "add" || plan["gitignore"]["receipts"]["action"] == "add"
        {
            written.push(".gitignore".into());
        }
    }
    Ok(Step {
        name: "agents-local-merge",
        state,
        reason,
        preview: json!({
            "files": file_rows(root, &written),
            "action": plan["action"],
            "source": plan["source"],
            "target": plan["target"],
            "gitignore": plan["gitignore"],
            "body": plan["body"],
            "commit_notice": plan["commit_notice"],
            "warnings": plan["warnings"],
            "needs_confirmation": plan["needs_confirmation"],
            "confirm_token": plan["confirm_token"],
            "line_endings": plan["line_endings"],
            "secret_suspects": plan["secret_suspects"],
        }),
        plan_digest: digest,
        apply,
    })
}

/// #2936 E1 (AUDIT #3117): how to take the update chain back, last applied first. Printed with
/// every preview, because the order is not a matter of taste: `go-state-revert` refuses while the
/// generation step's `CLAUDE.md` is still in place ("revert refused: CLAUDE.md is conflict"), and
/// the generation step's instruction file is a second receipt (`agents_receipt`) that its own undo does
/// not cover. Run in this order the project is back to its start bytes (what the steps added —
/// receipts and `.moai.rust-<UTC>/` — stays). Each id is printed by the apply result of its step.
///
/// While a leftovers archive receipt that is not `reverted` exists under the state folder, the
/// order begins with the leftovers revert (SPEC-20261127-update-leftovers-action REQ-22): an
/// archived Go update lock must be back in the Go backup folder before `go-state-revert` reads
/// that folder's digest. With no such receipt the rows are exactly the ones below.
fn undo_order(root: &Path) -> Value {
    let mut order = undo_order_rows();
    if leftovers_archive::open_receipt_exists(root) {
        if let Some(steps) = order["steps"].as_array_mut() {
            steps.insert(0, leftovers_undo_row());
        }
    }
    order
}

/// The first row of the undo order while a leftovers archive is not reverted.
fn leftovers_undo_row() -> Value {
    json!({"step": "leftovers", "commands": [
        format!(
            "moai {} <PROJECT> --receipt <receipt of the leftovers step> --permission-reference <reference>",
            leftovers_archive::REVERT_OPERATION
        ),
    ], "note": "only while a leftovers apply is not reverted; it puts the archived leftovers back from their backup (a lock archived out of the Go backup folder must be back before go-state-revert reads that folder) and leaves an item as a conflict when its place is taken"})
}

fn undo_order_rows() -> Value {
    json!({
        "rule": "undo the step applied last first; every command needs its own permission reference",
        "steps": [
            {"step": "claude-md", "commands": [
                "moai claude-md-revert <PROJECT> --receipt <receipt of the claude-md step> --permission-reference <reference>",
            ], "note": "only when a claude-md-apply ran (the user picked replace); it puts the moved instruction files back from their backup and keeps a new file changed since as a conflict"},
            {"step": "hooks", "commands": [
                "moai go-hooks-revert --receipt <receipt of the hooks step> --permission-reference <reference> <PROJECT>",
            ], "note": "for a hooks step that ran go-hooks-apply (the Go hook set); a hooks step that ran hooks-apply --host claude over an existing settings file printed its own `revert` (moai hooks-revert <PROJECT> --receipt <id> --permission-reference <reference>), and a first install has nothing to revert"},
            {"step": "generation", "commands": [
                "moai apply-recover --receipt <agents_receipt of the project harness step> --permission-reference <reference> <PROJECT>",
                "moai apply-recover --receipt <receipt of the project harness step> --permission-reference <reference> <PROJECT>",
            ], "note": "the instruction file has a receipt of its own; undo it before the workflow files"},
            {"step": "go-residue", "commands": [
                "moai go-residue-revert <PROJECT> --receipt <receipt of the go-residue step> --permission-reference <reference>",
            ], "note": "only when a go-residue-apply ran (the user picked it); it puts the moved files back from their backup and leaves an item as a conflict when its place is taken"},
            {"step": "go-mcp", "commands": [
                "moai go-mcp-revert --target project --receipt <receipt of the go-mcp step> --permission-reference <reference> <PROJECT>",
            ], "note": "only when a go-mcp-apply ran (the user picked it); it puts the `.mcp.json` entry back, and runs before go-state-revert sets aside the state folder that holds its receipt"},
            {"step": "go-state", "commands": [
                "moai go-state-revert-plan <PROJECT> --backup <backup of the go-state step>",
                "moai go-state-revert --backup <backup of the go-state step> --plan-digest <digest of that plan> --permission-reference <reference> <PROJECT>",
            ], "note": "refused while the project harness step's CLAUDE.md is in place"},
            {"step": "go-settings", "commands": [
                "moai go-settings-revert --receipt <receipt of the go-settings step> --permission-reference <reference> <PROJECT>",
            ]},
        ],
        "stays": "what the commands above do not take away: the receipts under .moai-cli/receipts/, and the Rust state's set-aside folder .moai.rust-<UTC>/; remove those by hand only after reading them, nothing here deletes them",
        "other_steps": "a step not listed (profile, claude-settings, github, the merge steps) prints its own revert or receipt in its apply result",
    })
}

/// The `go-residue` step (SPEC-20261121-go-residue-detect, SPEC-20261125-go-residue-apply):
/// the files the Go generation left behind, proven against the first manifest the survey still
/// finds. Every surveyed item is listed. The step returns one of two states: `optional` while a
/// `go_same` or `go_changed` file is left to move (a file something still reads, or one kept
/// because a reader could not be read, or one git tracks, is not left to move), and `unchanged`
/// otherwise: nothing is surveyed, or what remains is the user's own files, files in use, files
/// git tracks, markers, folders or items another step owns. It never returns `needs_decision`:
/// leaving the files where they are is a valid answer, and `needs_decision` would hold
/// `all_unchanged` false for good. `optional` counts as nothing to do. The reason always gives the
/// number of files in use and the number of readers that could not be read
/// (SPEC-20261126-go-residue-in-use REQ-6), and, when there are some, the number and names of the
/// Go files kept because git tracks them (SPEC-20261214-go-residue-tracked-kept REQ-2).
///
/// The proven bundle has a printed `go-residue-apply` command; a changed file moves only when
/// the user names it with `--pick`, so no command carries one. While another backup step still
/// has a move to make, the command waits: that move would make this plan's digest stale.
fn go_residue_step(root: &Path, shown: &str, others_pending: bool) -> Result<Step> {
    let survey = crate::go_residue::survey(root);
    let found = crate::go_residue_apply::candidates(&survey);
    let proven = found.iter().filter(|c| c.class == "go_same").count();
    let changed: Vec<&str> = found
        .iter()
        .filter(|c| c.class == "go_changed")
        .map(|c| c.path.as_str())
        .collect();
    let proof = survey.proof.clone().unwrap_or_default();
    let digest = crate::go_residue_apply::plan_digest(&proof, &found);
    let others_listed = survey.items.iter().any(|i| i.suggested_action != "keep");
    let apply = (proven > 0 && !others_pending).then(|| {
        let mut words = argv("go-residue-apply", shown, &digest);
        words.extend(["--bundle", "proven"].map(String::from));
        (words, Value::Null)
    });
    let in_use = survey
        .items
        .iter()
        .filter(|i| i.class == "go_in_use")
        .count();
    let unread = survey.unread.len();
    let tracked = crate::go_residue::kept_tracked(&survey);
    let (state, reason) = if survey.items.is_empty() {
        (
            "unchanged",
            "no Go residue is proven by any manifest this survey can find".into(),
        )
    } else if !found.is_empty() {
        let how = if apply.is_some() {
            "the printed command moves the proven files into a backup"
        } else if proven > 0 {
            "the command for the proven files is printed after the earlier backup steps have moved"
        } else {
            "no proven file is left"
        };
        (
            "optional",
            format!(
                "{proven} proven and {} changed Go files the Go generation left behind are proven \
                 by {proof}; {how}; a changed file moves only with `--pick <path>` (confirm with \
                 the plan_digest below), and leaving the files where they are is fine",
                changed.len(),
            ),
        )
    } else if others_listed {
        (
            "unchanged",
            format!(
                "{} surveyed files are listed; none is a Go file to move now (files in use and \
                 files kept for an unread reader stay; markers, earlier-generation folders and \
                 files this step never moves stay where they are)",
                survey.items.len(),
            ),
        )
    } else {
        // A Go file the user committed is not called the user's own.
        let whose = if tracked.is_empty() {
            "the user's own and are kept"
        } else {
            "listed and all are kept in place"
        };
        (
            "unchanged",
            format!(
                "{} surveyed files are {whose}; no Go residue needs a decision",
                survey.items.len(),
            ),
        )
    };
    let reason = if tracked.is_empty() {
        reason
    } else {
        let named = &tracked[..tracked.len().min(crate::go_residue::KEPT_TRACKED_NAMED)];
        format!(
            "{reason}; {} Go files git tracks stay where they are: {}{}",
            tracked.len(),
            named.join(", "),
            if named.len() < tracked.len() {
                " and more (see kept_tracked)"
            } else {
                ""
            },
        )
    };
    let reason = format!(
        "{reason}; {in_use} files in use are kept in place, {unread} readers could not be read{}",
        if unread > 0 {
            " (every Go file stays where it is until they can be read; see unread_readers)"
        } else {
            ""
        }
    );
    let mut preview = crate::go_residue::preview(&survey);
    preview["bundles"] = json!({"proven": proven, "changed": changed});
    // C-863: what the printed `--bundle proven` command moves: each proven file, and the dated
    // backup folder (with its receipt) it moves into.
    let mut files: Vec<Value> = Vec::new();
    if apply.is_some() {
        for c in found.iter().filter(|c| c.class == "go_same") {
            files.push(json!({"path": c.path, "action": "move"}));
        }
        let area = format!("{}/backups/<UTC>", state_root::MOAI_DIR);
        files.push(json!({"path": area, "action": "create"}));
    }
    let (files, folded) = bounded_rows(files);
    preview["files"] = Value::Array(files);
    if let Some(said) = folded {
        preview["files_folded"] = json!(said);
    }
    Ok(Step {
        name: "go-residue",
        state,
        reason,
        preview,
        plan_digest: (!found.is_empty()).then_some(digest),
        apply,
    })
}

/// Whether the project's `.mcp.json` is a regular file, read within the plan's size limit, that
/// parses as JSON and holds a `mcpServers.moai` member of any shape. A missing file, a link, a
/// file that is not JSON and a file with no such member are all `false`: the `go-mcp` step lists
/// only a project that has the member. Reads only; a link is never followed.
fn mcp_json_names_a_moai_server(root: &Path) -> bool {
    use std::io::Read as _;
    let path = root.join(crate::go_mcp::Target::Project.file());
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > crate::go_mcp::FILE_LIMIT {
        return false;
    }
    let mut bytes = Vec::new();
    let read = fs::File::open(&path).and_then(|f| {
        f.take(crate::go_mcp::FILE_LIMIT + 1)
            .read_to_end(&mut bytes)
    });
    if read.is_err() || bytes.len() as u64 > crate::go_mcp::FILE_LIMIT {
        return false;
    }
    serde_json::from_slice::<Value>(&bytes)
        .is_ok_and(|v| v["mcpServers"].get(crate::go_mcp::ENTRY).is_some())
}

/// The `go-mcp` step (SPEC-20261210-v3-mcp-entries REQ-8): the v3 `moai mcp-server` entry in the
/// project's `.mcp.json`, from the library plan `go_mcp::plan`. The step is listed only when
/// `.mcp.json` holds a `mcpServers.moai` member (`None` otherwise, so a project without one
/// keeps the step list it had). It reads `.mcp.json` and writes nothing, and its state is always
/// `optional`: the update never applies it, and leaving the entry is a valid answer.
///
/// Only a `retire` plan prints a command, `go-mcp-apply --target project` with the library
/// plan's own `plan_digest`, and only while no earlier backup step has a command to run (as
/// [`go_residue_step`] does). A `held` file is listed with the reason, and an entry that is not
/// the v3 value by file and name only; neither prints a command or a digest.
fn go_mcp_step(root: &Path, shown: &str, others_pending: bool) -> Result<Option<Step>> {
    if !mcp_json_names_a_moai_server(root) {
        return Ok(None);
    }
    let plan = crate::go_mcp::plan(crate::go_mcp::Target::Project, root, None)?;
    let file = crate::go_mcp::Target::Project.file();
    let retire = plan["action"] == json!("retire");
    let digest = plan["plan_digest"]
        .as_str()
        .filter(|_| retire)
        .map(String::from);
    let apply = digest.as_ref().filter(|_| !others_pending).map(|d| {
        let words = [
            "moai",
            "go-mcp-apply",
            "--target",
            "project",
            "--plan-digest",
            d,
            "--permission-reference",
            PERMISSION_PLACEHOLDER,
            shown,
        ];
        (words.map(String::from).to_vec(), Value::Null)
    });
    let reason = match plan["action"].as_str() {
        Some("retire") if apply.is_some() => format!(
            "{file} holds the v3 `moai mcp-server` entry; the printed command removes that one \
             member after saving a backup, and leaving it is fine"
        ),
        Some("retire") => format!(
            "{file} holds the v3 `moai mcp-server` entry; the command is printed after the \
             earlier backup steps have run"
        ),
        Some("none") => format!(
            "{file} has a `moai` entry that is not the v3 value: it is listed by name only and \
             stays as it is"
        ),
        _ => format!(
            "{file} {}: nothing is written and no command is printed",
            plan["reason"].as_str().unwrap_or("cannot be edited safely")
        ),
    };
    // What the printed command changes: the file, and the dated backup area with its receipt.
    let files: Vec<Value> = if apply.is_some() {
        vec![
            json!({"path": file, "action": "update"}),
            json!({"path": state_root::rel(root, "backups/<UTC>"), "action": "create"}),
        ]
    } else {
        Vec::new()
    };
    Ok(Some(Step {
        name: "go-mcp",
        state: "optional",
        reason,
        preview: json!({
            "file": file,
            "action": plan["action"],
            "reason": plan["reason"],
            "others": plan["others"],
            "file_sha256": plan["file_sha256"],
            "files": files,
        }),
        plan_digest: digest,
        apply,
    }))
}

/// The `claude-md` step, the merge phase's first: a `CLAUDE.md` of the Go generation (see
/// [`claude_md::go_claude_md`]) is replaced by a new one, its text moved into a backup, or left
/// as it is. Nothing here writes, and the step never carries a command of its own: `replace`
/// starts at the `claude-md-plan` preview, which takes the picks and prints the apply, and
/// `leave` records the decline.
///
/// - `unchanged`: the root `CLAUDE.md` is no Go-generation file; nothing more is read.
/// - `blocked`: the go-settings step has a command or the go-state step has a move to make (see
///   [`claude_md_waits`]); the other backup steps, `reports` and `go-residue` included, never hold it.
/// - `needs_decision`: the user picks. `replace` is offered only while the preview prints an apply
///   command; otherwise it is listed under `blocked` with every reason. `leave` is offered only
///   while every file the step would move can be read.
/// - `skip`: the user declined the step for the bytes those files have now.
fn claude_md_step(root: &Path, shown: &str, backup: &[Step], pick_only: bool) -> Result<Step> {
    const NAME: &str = declined::CLAUDE_MD;
    if claude_md::go_claude_md(root).is_none() {
        return Ok(Step::waiting(
            NAME,
            "unchanged",
            "the root CLAUDE.md is not a Go-generation instruction file",
        ));
    }
    if claude_md_waits(backup, pick_only) {
        return Ok(Step::waiting(NAME, "blocked", AFTER_GO_BACKUP));
    }
    let plan = claude_md::plan(root, &[])?;
    let reasons: Vec<&str> = plan["apply_blocked"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let source = claude_md::source_digest(root);
    let mut choices = Vec::new();
    let mut blocked = Vec::new();
    let reason = if reasons.is_empty() {
        choices.push(json!({
            "id": "replace",
            "recommended": true,
            "effect": "move the listed instruction files into a backup and write a new CLAUDE.md \
                       from the project profile; run the plan command, adding --keep \
                       <id>=shared|personal for each hunk to keep, then the apply command it \
                       prints",
            "plan": {"argv": ["moai", "claude-md-plan", shown], "stdin": Value::Null},
        }));
        "the root CLAUDE.md is a Go-generation instruction file; the user picks replace \
         (recommended) or leave"
            .to_string()
    } else {
        blocked.push(json!({"id": "replace", "blocked": reasons}));
        format!(
            "the root CLAUDE.md is a Go-generation instruction file; replace prints no command: {}",
            reasons.join("; ")
        )
    };
    if let Some(sha) = &source {
        let declining = declined::decline_object(shown, NAME, sha, false);
        choices.push(json!({
            "id": "leave",
            "recommended": false,
            "effect": declining["effect"],
            "files": declining["files"],
            "apply": {"argv": declined::decline_argv(shown, NAME, sha), "stdin": Value::Null},
        }));
    }
    // C-863: what the apply `claude-md-plan` prints changes, for every pick: each source moves
    // into the dated backup area (its receipt lives there too), and a new `CLAUDE.md` is written.
    // A pick can add two more files, so the note names them.
    let mut files: Vec<Value> = Vec::new();
    if reasons.is_empty() {
        for source in plan["sources"].as_array().into_iter().flatten() {
            if let Some(path) = source["path"].as_str() {
                files.push(json!({"path": path, "action": "move"}));
            }
        }
        files.push(json!({"path": state_root::rel(root, "backups/<UTC>"), "action": "create"}));
        files.push(json!({"path": "CLAUDE.md", "action": "create"}));
    }
    let step = Step {
        name: NAME,
        state: "needs_decision",
        reason,
        preview: json!({
            "files": files,
            "files_note": "CLAUDE.local.md is also written when a hunk is kept `personal`, and \
                           .gitignore gains a CLAUDE.local.md line where git does not ignore that file",
            "go_claude_md": plan["go_claude_md"],
            "go_manifest": plan["go_manifest"],
            "sources": plan["sources"],
            "refused": plan["refused"],
            "warnings": plan["warnings"],
            "blocked": blocked,
            "choices": choices,
        }),
        plan_digest: None,
        apply: None,
    };
    // A record that cannot be read changes nothing.
    let record = declined::read(root).unwrap_or_default();
    Ok(declined::read_step(shown, &record, step, source))
}

/// The whole preview. Writes nothing.
pub fn plan(project: &Path) -> Result<Value> {
    let root = fs::canonicalize(project).map_err(|_| crate::contract::PROJECT_PATH_UNAVAILABLE)?;
    let shown = root.to_str().ok_or("non UTF-8 project path")?.to_string();
    let detected = project_detect::detect(&root);
    // #2936 L2a: `go-settings` first. Its apply rewrites `.claude/settings.json`, which the
    // go-state plan reads; the go-state step with a command of its own waits until a new
    // preview is made after it.
    let moves = go_state::plan(&root);
    let settings = or_blocked(
        "go-settings",
        go_settings_step(&root, &shown, moves.as_ref().ok()),
    );
    let mut state = match &moves {
        Ok(p) => or_blocked("go-state", go_state_step(&root, &shown, p, &settings)),
        Err(e) => Step::waiting("go-state", "blocked", e),
    };
    if settings.apply.is_some() && state.apply.is_some() {
        state = Step::waiting("go-state", "blocked", AFTER_GO_SETTINGS);
    }
    // C-126: `reports` last. Moving the untracked report files out changes the go-state plan's
    // report listing, so a go-state command waits until a new preview is made after it.
    let reports = or_blocked("reports", reports_step(&root, &shown));
    if reports.apply.is_some() && state.apply.is_some() {
        state = Step::waiting("go-state", "blocked", AFTER_REPORTS);
    }
    // SPEC-20261126-go-local-settings-reference: the final go-state command, before any later
    // reader looks at it.
    let state = picked_command_only(moves.as_ref().ok(), state);
    let pick_only = offers_only_the_pick(moves.as_ref().ok(), &state);
    // The go-residue step runs after the backup previews: it proves the Go files the generation
    // left against the first manifest it finds. It reads `optional` or `unchanged`, so it never
    // holds `all_unchanged` false or the install phase; its command waits while an earlier
    // backup step still has one to run.
    // A go-state move held for a restore conflict is still to make, so they wait behind it too
    // (SPEC-20261214-go-state-restore-conflict REQ-3).
    let others_pending = go_state::previews_restore_conflict(&state.preview["restores"])
        || [&settings, &state, &reports]
            .iter()
            .any(|s| s.apply.is_some());
    let residue = or_blocked("go-residue", go_residue_step(&root, &shown, others_pending));
    let mut backup = vec![settings, state, reports, residue];
    // The `go-mcp` step is the last backup step and is listed only for a `.mcp.json` that holds a
    // `moai` member. It is `optional`, so it holds neither `all_unchanged` nor the install phase.
    match go_mcp_step(&root, &shown, others_pending) {
        Ok(Some(step)) => backup.push(step),
        Ok(None) => {}
        Err(e) => backup.push(Step::waiting("go-mcp", "blocked", &e)),
    }
    // A move still to make: every install preview would be stale after it.
    let mut install: Vec<Step> = if backup_pending(&backup, pick_only) {
        INSTALL
            .map(|n| Step::waiting(n, "blocked", AFTER_BACKUP))
            .into_iter()
            .collect()
    } else {
        install_steps(&root, &shown, &detected)
    };
    // The retired hosts are always in the preview, whatever the profile or the backup phase says.
    install.extend(host_steps(&root));
    let mut merge = merge_steps(&root, &shown, &backup, pick_only, &install);
    // The old instruction files come first in the merge phase, whatever the install steps read;
    // they wait only while a backup step prints a command.
    let instructions = or_blocked(
        declined::CLAUDE_MD,
        claude_md_step(&root, &shown, &backup, pick_only),
    );
    merge.insert(0, instructions);
    // SPEC-20261127-update-leftovers-action: the leftovers of the five kinds, each with an archive
    // action or a keep reason. One that is neither archived nor kept for its current source holds
    // `all_unchanged` false (`CLAUDE.md` is no such kind). A record that cannot be read changes
    // nothing.
    let classified = state_root::classify(&root);
    let record = declined::read(&root).unwrap_or_default();
    let leftovers = leftovers::view(&root, classified.generation, others_pending, &record);
    let open_leftovers = leftovers::open(&leftovers);
    let all_unchanged = backup
        .iter()
        .chain(&install)
        .chain(&merge)
        .all(|s| matches!(s.state, "unchanged" | "skip" | "optional"))
        && open_leftovers.is_empty();
    let phase = |name: &str, reason: &str, steps: &[Step]| {
        json!({
            "phase": name,
            "state": worst(steps),
            "reason": reason,
            "steps": steps.iter().map(Step::to_json).collect::<Vec<_>>(),
        })
    };
    let facts: Vec<guide::Fact> = backup
        .iter()
        .chain(&install)
        .chain(&merge)
        .map(Step::fact)
        .collect();
    let (ask, chain, finish) = guide::overview(&facts, all_unchanged, &open_leftovers);
    Ok(json!({
        "project": shown,
        "detected": detected.ok(),
        "state_root": classified.to_json(),
        "leftovers": leftovers,
        "phases": [
            phase("backup", BACKUP_REASON, &backup),
            phase("install", INSTALL_REASON, &install),
            phase("merge", MERGE_REASON, &merge),
        ],
        "all_unchanged": all_unchanged,
        "undo_order": undo_order(&root),
        "ask": ask,
        "chain": chain,
        "finish": finish,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C-863 gap 4: 60 rows are listed as they are, 61 are folded; every input row is under
    /// exactly one output row of its action, and rows with no folder above them are not cut.
    #[test]
    fn file_rows_are_listed_up_to_sixty_and_folded_above() {
        let make = |n: usize| -> Vec<Value> {
            (0..n)
                .map(|i| {
                    let action = if i % 5 == 0 { "create" } else { "move" };
                    json!({"path": format!("a/b{}/c{i}.md", i % 4), "action": action})
                })
                .collect()
        };
        let (rows, said) = bounded_rows(make(60));
        assert_eq!((rows.len(), said), (60, None));
        assert_eq!(rows, make(60));

        let (rows, said) = bounded_rows(make(61));
        assert!(rows.len() <= 60, "{rows:?}");
        assert!(said.is_some_and(|s| s.starts_with("61 file rows")));
        for input in make(61) {
            let path = input["path"].as_str().unwrap();
            let over = rows
                .iter()
                .filter(|r| {
                    let row = r["path"].as_str().unwrap();
                    r["action"] == input["action"]
                        && (path == row || path.starts_with(&format!("{row}/")))
                })
                .count();
            assert_eq!(over, 1, "{input} in {rows:?}");
        }
        let stood_for: u64 = rows.iter().map(|r| r["files"].as_u64().unwrap_or(1)).sum();
        assert_eq!(stood_for, 61, "{rows:?}");

        let flat: Vec<Value> = (0..61)
            .map(|i| json!({"path": format!("f{i}"), "action": "move"}))
            .collect();
        assert_eq!(bounded_rows(flat.clone()).0, flat);
    }

    /// AUDIT #3117 E2: a workflow reference recorded in the earlier state folder follows the state
    /// to `.moai/` once it has moved, and only then; any other reference is as recorded.
    #[test]
    fn a_workflow_reference_in_the_earlier_state_folder_follows_the_state() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join(state_root::EARLIER_PROJECT_DIR)).unwrap();
        let earlier = format!("{}/workflows/moai/", state_root::EARLIER_PROJECT_DIR);
        let moved = format!("{}/workflows/moai/", state_root::MOAI_DIR);
        // The state has not moved: as recorded.
        assert_eq!(follow_state_dir(root, &earlier), earlier);
        fs::create_dir_all(root.join(state_root::MOAI_DIR)).unwrap();
        fs::write(
            root.join(state_root::MOAI_DIR)
                .join(state_root::RUST_MARKER),
            state_root::marker_bytes("test", &[]),
        )
        .unwrap();
        assert_eq!(follow_state_dir(root, &earlier), moved);
        // Anything that is not that prefix is left alone, look-alikes included.
        for other in [
            format!("{}/workflows/x/", state_root::MOAI_DIR),
            format!("docs/{earlier}"),
            format!("{}x/workflows/", state_root::EARLIER_PROJECT_DIR),
            "workflows/moai/".to_string(),
            state_root::EARLIER_PROJECT_DIR.to_string(),
        ] {
            assert_eq!(follow_state_dir(root, &other), other);
        }
    }

    /// SPEC-20261126-claude-md-fresh-merge REQ-1 with SPEC-20261126-go-local-settings-reference
    /// D-8: a go-state step that only offers the local settings pick moves nothing and holds
    /// nothing, also when it prints a command; with a move to make it holds the `claude-md`
    /// step, and so does a go-settings command, pick or no pick.
    #[test]
    fn a_go_state_step_that_only_offers_the_settings_pick_does_not_hold_claude_md() {
        let command = || Some((vec!["moai".to_string()], Value::Null));
        let state = |apply| Step {
            apply,
            ..Step::waiting("go-state", "needs_decision", "")
        };
        let settings = |apply| Step {
            apply,
            ..Step::waiting("go-settings", "ready", "")
        };
        // The pick: a printed command and no move.
        let pick = [settings(None), state(command())];
        assert!(!claude_md_waits(&pick, true));
        // The same step with a move to make holds the step.
        assert!(claude_md_waits(&pick, false));
        // A go-settings command holds it whatever go-state offers.
        let both = [settings(command()), state(command())];
        assert!(claude_md_waits(&both, true));
        assert!(claude_md_waits(&both, false));
    }

    #[test]
    fn a_phase_takes_its_worst_step() {
        let s = |state| Step::waiting("x", state, "");
        assert_eq!(worst(&[s("unchanged"), s("skip")]), "skip");
        assert_eq!(worst(&[s("ready"), s("blocked"), s("conflict")]), "blocked");
        assert_eq!(worst(&[s("needs_decision"), s("ready")]), "needs_decision");
        assert_eq!(worst(&[]), "unchanged");
    }

    /// #2953 F6: a conflict whose plan offers `confirm_replace` prints that replacement — the
    /// argv with `--confirm-replace <token>` and the owned keys on stdin — as a decision; a
    /// conflict without it prints nothing.
    #[test]
    fn a_replaceable_settings_conflict_prints_the_confirmed_apply() {
        let owned: Map<String, Value> =
            serde_json::from_value(json!({"outputStyle": "Explanatory"})).unwrap();
        let mut plan = json!({
            "action": "conflict", "plan_digest": "sha256:d",
            "settings_path": ".claude/settings.json", "conflicts": ["outputStyle"],
        });
        let kept = settings_from_plan("/p", &plan, owned.clone());
        assert_eq!((kept.state, kept.apply.is_none()), ("conflict", true));

        plan["confirm_replace"] =
            json!({"keys": ["outputStyle"], "confirm_token": "settings-replace:project:t"});
        let step = settings_from_plan("/p", &plan, owned.clone());
        assert_eq!(step.state, "needs_decision");
        let (argv, stdin) = step.apply.expect("a printed command");
        assert_eq!(
            argv,
            [
                "moai",
                "claude-settings-apply",
                "/p",
                "--plan-digest",
                "sha256:d",
                "--permission-reference",
                PERMISSION_PLACEHOLDER,
                "--confirm-replace",
                "settings-replace:project:t",
            ]
        );
        assert_eq!(stdin, Value::Object(owned));
    }

    /// #2953 F5: the printed settings stdin carries the owned keys without `hooks`.
    #[test]
    fn the_settings_stdin_has_no_hooks() {
        let owned: Map<String, Value> =
            serde_json::from_value(json!({"outputStyle": "Explanatory", "hooks": {"Stop": []}}))
                .unwrap();
        assert_eq!(
            Value::Object(settings_stdin(owned)),
            json!({"outputStyle": "Explanatory"})
        );
    }

    /// REQ-12: `keep-mine` is printed only for a plan that still writes something and has no
    /// conflict left; a conflict, no change or no digest leaves the choice out.
    #[test]
    fn keep_mine_is_left_out_unless_its_plan_writes_without_a_conflict() {
        let conflicts = ["statusLine".to_string()];
        let stdin: Map<String, Value> =
            serde_json::from_value(json!({"statusLine": {"command": "mine"}})).unwrap();
        let make =
            |plan: Value| keep_mine_choice(Path::new("/p"), "/p", &conflicts, &plan, stdin.clone());
        for plan in [
            json!({"action": "conflict", "plan_digest": "sha256:d", "conflicts": ["statusLine"]}),
            json!({"action": "unchanged", "plan_digest": "sha256:d"}),
            json!({"action": "update"}),
        ] {
            assert_eq!(make(plan.clone()), None, "{plan}");
        }
        let choice = make(json!({"action": "update", "plan_digest": "sha256:d"})).unwrap();
        assert_eq!(choice["id"], "keep-mine");
        assert_eq!(choice["apply"]["argv"][1], "claude-settings-apply");
        assert_eq!(choice["apply"]["argv"][4], "sha256:d");
        assert_eq!(choice["apply"]["stdin"], json!(stdin));
    }

    /// A link at the path is never read for its language, whatever it points at: the open itself
    /// refuses it, so a link swapped in for a file after an earlier look is not followed either.
    /// The file the link points at, a named pipe and a file over the size limit are each judged
    /// on the opened file.
    #[cfg(unix)]
    #[test]
    fn a_link_to_a_korean_file_is_not_read_for_its_language() {
        let tmp = tempfile::tempdir().unwrap();
        let korean = "# 한국어 주석\nname: ci\n";
        let real = tmp.path().join("real.yml");
        fs::write(&real, korean).unwrap();
        let link = tmp.path().join("link.yml");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(has_korean_text(&real), "the file itself holds Hangul");
        assert!(!has_korean_text(&link), "a link is never followed");
        let english = tmp.path().join("english.yml");
        fs::write(&english, "name: ci\n").unwrap();
        assert!(!has_korean_text(&english));
        let big = tmp.path().join("big.yml");
        fs::write(&big, format!("{}\n{korean}", "a".repeat(256 * 1024))).unwrap();
        assert!(
            !has_korean_text(&big),
            "over the size limit counts as no text"
        );
        assert!(!has_korean_text(&tmp.path().join("missing.yml")));
    }

    #[test]
    fn printed_commands_carry_one_placeholder() {
        let a = argv("go-state-apply", "/p", "sha256:x");
        assert_eq!(a[0], "moai");
        assert_eq!(
            a.iter().filter(|w| w.starts_with('<')).collect::<Vec<_>>(),
            [PERMISSION_PLACEHOLDER]
        );
    }
}
