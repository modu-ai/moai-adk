//! The model stage of `moai update` (SPEC-20261118-update-model-pick, card C-47 slice 3).
//!
//! On a person's terminal the stage asks, with a saved model, whether to keep it, and otherwise
//! the tool pick and one model and effort for the leader and for the agent of each picked tool
//! (`model_effort_questions`), shows what would change and writes the choice as the
//! `launcher.models.<tool>.leader` and `.agent` entries to the user launcher settings file through
//! the digest-bound apply. In every other run
//! [`report`] lists the model and effort each tool would use. Neither function quotes
//! saved text: a message names a key path or a fixed reason.

use crate::key_vault;
use crate::model_effort_questions::{self as questions, Change, Outcome, Plan};
use crate::model_effort_settings::{self as settings, Choice, TOOLS};
use crate::screen_text::{self as tr, ScreenLang};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

/// The permission reference of the receipt: the person answered yes to the save question.
const PERMISSION: &str = "user-pick:update-models";
/// The prefix of the receipt ids of this write.
const RECEIPT_PREFIX: &str = "models-";
/// A receipt larger than this is not written (the reader of receipts stops at 65536 bytes).
const RECEIPT_MAX_BYTES: usize = 60_000;

fn sha(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// The user launcher settings file: `config/launcher.yaml` under the state folder of the home,
/// the file `session.rs` reads.
pub fn settings_path(home: &Path) -> PathBuf {
    crate::home_root::path(home).join("config/launcher.yaml")
}

/// The tools whose folder exists: `claude` for the Claude Code folder, which is `CLAUDE_CONFIG_DIR`
/// when the process environment relocates it and `~/.claude` otherwise. A link or a file of that
/// name is not a folder.
pub fn installed_tools(home: &Path) -> Vec<&'static str> {
    // The real resolver: the variable counts only when `home` is the account's own home.
    let claude = crate::host_home::resolve(crate::host_home::Host::Claude, home)
        .unwrap_or_else(|_| home.join(".claude"));
    tools_in(claude)
}

/// [`installed_tools`] with the account home and the environment given (tests pass a map). The
/// Claude Code folder is the one the host home resolver gives for `home`; when the resolver
/// refuses the variable the answer is the `.claude` folder of `home`.
pub fn installed_tools_with(
    home: &Path,
    account: Option<&Path>,
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Vec<&'static str> {
    let claude = crate::host_home::resolve_with(crate::host_home::Host::Claude, home, account, get)
        .unwrap_or_else(|_| home.join(".claude"));
    tools_in(claude)
}

/// `claude` when `folder` is a real folder.
fn tools_in(folder: PathBuf) -> Vec<&'static str> {
    [("claude", folder)]
        .into_iter()
        .filter(|(_, folder)| fs::symlink_metadata(folder).is_ok_and(|m| m.file_type().is_dir()))
        .map(|(tool, _)| tool)
        .collect()
}

fn error(message: &str) -> Value {
    json!({"state": "error", "message": message})
}

/// The model and effort each tool and role would use: the saved value when the support table
/// lists it, else the default, with the source, and the saved entries outside the table by key
/// path. An unusable settings file is the state `error`.
pub fn report(home: &Path) -> Value {
    let launcher = match questions::read_launcher(&settings_path(home)) {
        Ok(launcher) => launcher,
        Err(message) => return error(&message),
    };
    let unsupported = match settings::unsupported_entries(&launcher) {
        Ok(entries) => entries,
        Err(message) => return error(&message),
    };
    let mut values = Vec::new();
    let mut role_entries = Vec::new();
    for tool in TOOLS {
        // The leader's value: only a supported entry counts; a launch with none saved starts
        // with the launcher default of its host.
        let saved = settings::role_choice(&launcher, tool, "leader");
        let source = if saved.is_some() { "saved" } else { "default" };
        let choice = saved.unwrap_or_else(|| settings::launcher_default(host_of(tool)));
        values.push(json!({
            "tool": tool,
            "model": choice.model,
            "effort": choice.effort,
            "source": source,
        }));
        role_entries.extend(settings::role_entry_paths(&launcher, tool));
    }
    json!({
        "state": "ok",
        "values": values,
        "unsupported": unsupported,
        "role_entries": role_entries,
    })
}

/// The launcher host of a settings tool: `claude` is the host `claude`, `glm` is `glm`.
fn host_of(tool: &str) -> &str {
    tool
}

fn choice_json(choice: &Choice) -> Value {
    json!({"model": choice.model, "effort": choice.effort})
}

fn changes_json(changes: &[Change]) -> Vec<Value> {
    changes
        .iter()
        .map(|c| {
            json!({
                "tool": c.tool,
                "role": c.role,
                "from": c.from.as_ref().map(choice_json),
                "to": choice_json(&c.to),
            })
        })
        .collect()
}

/// Picks that save what is saved and split no flat entry write nothing.
fn unchanged(plan: &Plan) -> bool {
    plan.replaced.is_empty()
        && plan.changes.iter().all(|c| c.from.as_ref() == Some(&c.to))
        && plan
            .access
            .as_ref()
            .is_none_or(|a| a.from.as_deref() == Some(a.to.as_str()))
}

/// The language of the model step's sentences: the run's screen language, English without one.
fn question_lang() -> ScreenLang {
    tr::run_lang().unwrap_or(ScreenLang::En)
}

fn preview<W: Write>(out: &mut W, plan: &Plan, alias: Option<bool>) -> std::io::Result<()> {
    let lang = question_lang();
    let nothing = tr::PREVIEW_NOTHING_SAVED.in_lang(lang);
    writeln!(out, "{}", tr::PREVIEW_HEAD.in_lang(lang))?;
    for c in &plan.changes {
        let from = c
            .from
            .as_ref()
            .map_or(nothing.to_string(), |f| format!("{} {}", f.model, f.effort));
        writeln!(
            out,
            "  {} {}: {from} -> {} {}",
            c.tool, c.role, c.to.model, c.to.effort
        )?;
    }
    if let Some(access) = &plan.access {
        let from = access.from.as_deref().unwrap_or(nothing);
        writeln!(
            out,
            "{}",
            tr::PREVIEW_ACCESS.fill(lang, &[("from", from), ("to", &access.to)])
        )?;
    }
    for path in &plan.replaced {
        writeln!(out, "{}", tr::PREVIEW_SPLIT.fill(lang, &[("path", path)]))?;
    }
    if let Some(pin) = alias {
        let value = if pin {
            tr::PREVIEW_ALIAS_FOLLOW
        } else {
            tr::PREVIEW_ALIAS_DEFAULT
        };
        writeln!(
            out,
            "{}",
            tr::PREVIEW_ALIASES.fill(lang, &[("value", value.in_lang(lang))])
        )?;
    }
    for path in &plan.kept_unsupported {
        writeln!(
            out,
            "{}",
            tr::PREVIEW_UNSUPPORTED_KEPT.fill(lang, &[("path", path)])
        )?;
    }
    write!(out, "{}", tr::PREVIEW_SAVE.in_lang(lang))?;
    out.flush()
}

/// Asks the tool pick and the model questions on `input` and `out`, asks the glm key for a glm
/// pick right there (hidden on a terminal, stored in the key vault, skippable), previews the
/// change and asks once whether to save it. The state is `nothing_picked`, `cancelled`,
/// `unchanged`, `declined`, `applied` (with `changes`) or `error` (with `message`). The launcher
/// settings are not written before a yes, and a refusal of the apply leaves the file as it was;
/// the glm key is stored when it is answered, so a no at the save question keeps it.
pub fn stage<R: BufRead, W: Write>(home: &Path, input: &mut R, out: &mut W) -> Value {
    stage_from(home, input, out, None)
}

/// [`stage`] with the process's own HOME as the command edge read it, which decides the
/// environment of the git children of the glm key step (SPEC-20261124-identity-home-arg REQ-36).
pub fn stage_from<R: BufRead, W: Write>(
    home: &Path,
    input: &mut R,
    out: &mut W,
    process_home: Option<&Path>,
) -> Value {
    // The hidden prompt needs the person's terminal on stdin and on stderr, where it asks.
    let hidden = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    stage_with_from(home, input, out, hidden, process_home)
}

/// [`stage`] with the hidden key prompt chosen by the caller: `false` reads the glm key as one
/// line of `input` and never touches a terminal, which is what a test that drives the stage
/// needs.
pub fn stage_with<R: BufRead, W: Write>(
    home: &Path,
    input: &mut R,
    out: &mut W,
    hidden: bool,
) -> Value {
    stage_with_from(home, input, out, hidden, None)
}

/// [`stage_with`] with the process's own HOME (see [`stage_from`]).
pub fn stage_with_from<R: BufRead, W: Write>(
    home: &Path,
    input: &mut R,
    out: &mut W,
    hidden: bool,
    process_home: Option<&Path>,
) -> Value {
    // The one write check of HOME comes first: a refused HOME gets no question and no write.
    if let Err(refused) = crate::home_write::check(home) {
        return error(&refused.to_string());
    }
    let path = settings_path(home);
    // The saved choices are the defaults of the questions; an unusable file ends the stage here.
    let launcher = match questions::read_launcher(&path) {
        Ok(launcher) => launcher,
        Err(message) => return error(&message),
    };
    let installed = installed_tools(home);
    let picks = match questions::run_with(input, out, &installed, &launcher) {
        Ok(Outcome::Picks(picks)) => picks,
        Ok(Outcome::Cancelled) => return json!({"state": "cancelled"}),
        Err(_) => return error("the answers could not be read"),
    };
    // The permission question is asked once: while `launcher.role_access` is absent, and only
    // when the Claude Code host is installed (SPEC-20261211-first-run-choices REQ-5, REQ-8).
    let ask_access = questions::access_unanswered(&launcher) && installed.contains(&"claude");
    if picks.is_empty() && !ask_access {
        return json!({"state": "nothing_picked"});
    }
    if let Err(message) =
        questions::glm_key_step_from(input, out, home, &picks, hidden, process_home)
    {
        return error(&message.to_string());
    }
    let access = if ask_access {
        match questions::ask_access(input, out) {
            Ok(Some(access)) => Some(access),
            Ok(None) => return json!({"state": "cancelled"}),
            Err(_) => return error("the answers could not be read"),
        }
    } else {
        None
    };
    // The glm alias pin is one question when the pick includes glm
    // (SPEC-20261217-glm-alias-model REQ-7): the answer joins the digest-bound plan, an
    // empty answer keeps what is saved, and a pick without glm asks nothing.
    let alias_saved = launcher.get("glm_alias_model").and_then(Value::as_bool);
    let mut alias = alias_saved;
    let mut alias_asked = false;
    if picks.iter().any(|p| p.tool == "glm") {
        alias_asked = true;
        match ask_alias_pin(input, out, alias_saved) {
            Ok(AliasAnswer::Set(pin)) => alias = Some(pin),
            Ok(AliasAnswer::Keep) => alias = alias_saved,
            Ok(AliasAnswer::Cancelled) => return json!({"state": "cancelled"}),
            Err(_) => return error("the answers could not be read"),
        }
    }
    let plan = match questions::plan_file_with_alias(&path, &picks, access.as_deref(), alias) {
        Ok(plan) => plan,
        Err(message) => return error(&message),
    };
    if unchanged(&plan) && alias == alias_saved {
        return json!({"state": "unchanged", "unsupported": plan.kept_unsupported});
    }
    if preview(out, &plan, alias_asked.then_some(alias).flatten()).is_err() {
        return error("the preview could not be written");
    }
    let answer = match questions::read_line_bounded(input) {
        Ok(Some(line)) => line,
        Ok(None) => String::new(),
        Err(_) => return error("the answer could not be read"),
    };
    let _ = writeln!(out);
    if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        return json!({"state": "declined", "changes": changes_json(&plan.changes), "access": plan.access.as_ref().map(|a| &a.to), "replaced": plan.replaced, "unsupported": plan.kept_unsupported});
    }
    save(home, &path, &picks, &plan, alias)
}

/// What the alias pin question read (SPEC-20261217-glm-alias-model REQ-7). The three states are
/// distinct: an empty answer keeps what is saved (an absent key stays absent), an explicit
/// answer sets the pin, and an end of input cancels the stage.
enum AliasAnswer {
    Cancelled,
    Keep,
    Set(bool),
}

/// The glm alias pin question: asked once when the picks include glm. `saved` is the value the
/// launcher file holds; the empty answer keeps it, so a person who never saved a value and
/// answers without typing keeps the default table (기본값 끔).
fn ask_alias_pin<R: BufRead, W: Write>(
    input: &mut R,
    out: &mut W,
    saved: Option<bool>,
) -> std::io::Result<AliasAnswer> {
    let question = match saved {
        Some(true) => tr::ALIAS_KEEP_PINNED,
        _ => tr::ALIAS_PIN,
    };
    write!(out, "{}", question.in_lang(question_lang()))?;
    out.flush()?;
    let line = match questions::read_line_bounded(input) {
        Ok(Some(line)) => line,
        Ok(None) => return Ok(AliasAnswer::Cancelled),
        Err(_) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "unreadable",
            ));
        }
    };
    let _ = writeln!(out);
    match line.trim().to_ascii_lowercase().as_str() {
        "" => Ok(AliasAnswer::Keep),
        "y" | "yes" => Ok(AliasAnswer::Set(true)),
        "n" | "no" => Ok(AliasAnswer::Set(false)),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "not y or n",
        )),
    }
}

/// The save after a yes: the receipt first (the text before the write, the hashes before and
/// after), then the digest-bound apply, then a read back against the promised hash. No receipt
/// means no write. `alias` is the glm alias pin the stage asked, `None` for a stage that asked
/// nothing or a `config models` write that carries no alias answer.
fn save(
    home: &Path,
    path: &Path,
    picks: &[questions::Pick],
    plan: &Plan,
    alias: Option<bool>,
) -> Value {
    let before = match questions::read_text(path) {
        Ok(text) => text,
        Err(message) => return error(&message),
    };
    let after = match questions::after_text(path, plan) {
        Ok(text) => text,
        Err(message) => return error(&message),
    };
    // A plan that leaves the launcher object as it is writes nothing (the apply keeps the file).
    if questions::read_launcher(path).is_ok_and(|launcher| launcher == plan.after) {
        return json!({"state": "unchanged", "unsupported": plan.kept_unsupported});
    }
    let unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let id = format!("{RECEIPT_PREFIX}{unix_ms}-{}", std::process::id());
    let receipt = json!({
        "schema_version": 1,
        "operation": "update.models",
        "path": path.display().to_string(),
        "before_text": before,
        "before_sha256": before.as_deref().map(sha),
        "after_sha256": sha(&after),
        "permission_reference": PERMISSION,
        "unix_ms": unix_ms,
    });
    if receipt.to_string().len() > RECEIPT_MAX_BYTES {
        return error("the launcher settings are too large to keep a receipt (60000 bytes); nothing was changed");
    }
    if key_vault::write_home_receipt(home, &id, &receipt).is_err() {
        return error("the receipt could not be written; nothing was changed");
    }
    let access = plan.access.as_ref().map(|a| a.to.as_str());
    let done = match questions::apply_with_alias_access(path, picks, access, alias, &plan.digest) {
        Ok(done) => done,
        // The receipt is already kept: name it, because the file may or may not have changed.
        Err(message) => return json!({"state": "error", "receipt": id, "message": message}),
    };
    if file_has_hash(path, &sha(&after)) {
        json!({
            "state": "applied",
            "receipt": id,
            "changes": changes_json(&done.changes),
            "access": done.access.as_ref().map(|a| &a.to),
            "replaced": done.replaced,
            "unsupported": done.kept_unsupported,
        })
    } else {
        json!({
            "state": "error",
            "receipt": id,
            "message": "the settings file differs from what the receipt promised; check the file",
        })
    }
}

fn receipt_id_ok(id: &str) -> bool {
    id.strip_prefix(RECEIPT_PREFIX).is_some_and(|rest| {
        !rest.is_empty()
            && rest.len() <= 64
            && rest.bytes().all(|b| b.is_ascii_digit() || b == b'-')
    })
}

/// The text before the save that a receipt kept: `Some(Some(text))` for a file that existed,
/// `Some(None)` for a file that was absent, `None` when the receipt is damaged. Both keys must be
/// present: a text with its hash, or two nulls — a key that is missing never reads as "absent".
fn before_of(receipt: &Value) -> Option<Option<&str>> {
    let object = receipt.as_object()?;
    let (text, hash) = (object.get("before_text")?, object.get("before_sha256")?);
    match (text, hash) {
        (Value::Null, Value::Null) => Some(None),
        (Value::String(text), Value::String(hash)) if sha(text) == *hash => Some(Some(text)),
        _ => None,
    }
}

/// Whether the file at `path` is exactly `expected` (`None` = no file).
fn file_is(path: &Path, expected: Option<&str>) -> bool {
    questions::read_text(path).is_ok_and(|now| now.as_deref() == expected)
}

/// Whether the file at `path` hashes to `expected_sha`.
fn file_has_hash(path: &Path, expected_sha: &str) -> bool {
    questions::read_text(path)
        .ok()
        .flatten()
        .is_some_and(|text| sha(&text) == expected_sha)
}

/// Puts the settings file back as the receipt kept it, while the file is still the file the save
/// wrote (its hash equals the receipt's): the text before the write byte for byte, or no file when
/// there was none. A file changed since is left alone (`skipped`, no marker). Nothing is changed
/// when the reference, the id, the receipt or the settings path is not the one that wrote.
pub fn revert(home: &Path, receipt_id: &str, permission: &str) -> Result<Value, String> {
    crate::home_write::check(home)?;
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    if !receipt_id_ok(receipt_id) {
        return Err("invalid models receipt id".into());
    }
    let marker = format!("{receipt_id}.reverted");
    // An unreadable marker reads as "not written": the honest failure then comes from the
    // marker write itself, which names the path and says nothing was changed.
    let marker_written = matches!(key_vault::read_home_receipt(home, &marker), Ok(Some(_)));
    let receipt =
        key_vault::read_home_receipt(home, receipt_id)?.ok_or("models receipt not found")?;
    if receipt["operation"] != json!("update.models") {
        return Err("conflict in models revert: the receipt is not a models receipt".into());
    }
    let path = settings_path(home);
    if receipt["path"] != json!(path.display().to_string()) {
        return Err("conflict in models revert: the receipt names another settings file".into());
    }
    let after_sha = receipt["after_sha256"]
        .as_str()
        .ok_or("invalid models receipt: the fields the revert needs are missing or do not hash")?;
    let before = before_of(&receipt)
        .ok_or("invalid models receipt: the fields the revert needs are missing or do not hash")?;
    let current = questions::read_text(&path)?;
    if current.as_deref().map(sha).as_deref() != Some(after_sha) {
        // A marker without the reverted file is a dead run's window: resume below. A file
        // that no longer matches is either already reverted or changed since — refused.
        if marker_written {
            return Err("models receipt already reverted".into());
        }
        return Ok(json!({
            "state": "skipped",
            "reason": "changed_since_apply",
            "receipt": receipt_id,
            "path": path.display().to_string(),
        }));
    }
    // The marker goes first (SPEC-20261119-models-revert-reporting REQ-1): a failed marker
    // write leaves the settings untouched and retryable, and a run that dies after the
    // marker resumes here through the window check above.
    if !marker_written {
        key_vault::write_home_receipt(
            home,
            &marker,
            &json!({
                "schema_version": 1,
                "operation": "update.models_revert",
                "receipt": receipt_id,
                "permission_reference": permission,
            }),
        )
        .map_err(|e| format!("models revert marker write failed: {e}; nothing was changed"))?;
    }
    let restored = (|| -> std::result::Result<(), String> {
        match before {
            Some(text) => questions::write_text(&path, text)?,
            None => questions::remove_settings(&path)?,
        }
        if !file_is(&path, before) {
            return Err(
                "conflict in models revert: the settings file read back differently after the \
                 revert; check the file"
                    .into(),
            );
        }
        Ok(())
    })();
    restored.inspect_err(|_| {
        // The settings are not back, so the marker must not say they were: best effort
        // removal. A marker that survives this cleanup is a dead run's window, and the
        // marker+hash check above resumes it on the next attempt.
        let _ = std::fs::remove_file(
            crate::home_root::path(home)
                .join("receipts")
                .join(format!("{marker}.json")),
        );
    })?;
    Ok(json!({
        "state": "reverted",
        "receipt": receipt_id,
        "path": path.display().to_string(),
        "file_removed": before.is_none(),
    }))
}

/// The values `moai config models` prints: each tool's leader and agent model and effort with
/// the source, `saved_role` (its own entry), `saved_flat` (the flat entry, which serves the
/// leader only, D-2 B) or `default`. Nothing is written.
fn models_shown(home: &Path) -> Result<Value, String> {
    let launcher = questions::read_launcher(&settings_path(home))?;
    let unsupported = settings::unsupported_entries(&launcher)?;
    let mut values = Vec::new();
    for tool in TOOLS {
        for role in settings::ROLES {
            let (choice, source) = if let Some(c) = settings::saved_choice(&launcher, tool, role) {
                (Some(c), "saved_role")
            } else if let Some(c) =
                settings::flat_choice(&launcher, tool).filter(|_| role == "leader")
            {
                (Some(c), "saved_flat")
            } else {
                (settings::default_choice(tool, role), "default")
            };
            let choice = choice.ok_or("no default for a supported tool and role")?;
            values.push(json!({
                "tool": tool,
                "role": role,
                "model": choice.model,
                "effort": choice.effort,
                "source": source,
            }));
        }
    }
    Ok(json!({"state": "ok", "values": values, "unsupported": unsupported}))
}

/// One `<model>:<effort>` argument as a pick; the support table judges the pair in the plan.
fn pick_of(tool: &str, role: &str, text: &str) -> Result<questions::Pick, String> {
    match text.rsplit_once(':') {
        Some((model, effort)) if !model.is_empty() && !effort.is_empty() => Ok(questions::Pick {
            tool: tool.to_string(),
            role: role.to_string(),
            model: model.to_string(),
            effort: effort.to_string(),
        }),
        _ => Err(format!("--{role} must be <model>:<effort>")),
    }
}

/// `moai config models` (SPEC-20261215-config-models REQ-9 to REQ-11). No option: the values
/// ([`models_shown`]). `--tool` with `--leader` and/or `--agent`: the named role entries are
/// saved at once through the plan, receipt and digest apply of `moai update` (a flat entry moves
/// as the update does; a role not named keeps its value) and the before and after values and the
/// receipt id are returned. `--ask`: the questions of `moai update`, on a terminal only. Anything
/// the table does not support, a malformed value or `--ask` without a terminal is refused before
/// any write.
pub fn config_models(
    home: &Path,
    tool: Option<&str>,
    leader: Option<&str>,
    agent: Option<&str>,
    ask: bool,
) -> Result<Value, String> {
    if ask {
        if tool.is_some() || leader.is_some() || agent.is_some() {
            return Err("--ask takes no other option".into());
        }
        if !(std::io::stdin().is_terminal() && std::io::stderr().is_terminal()) {
            return Err("--ask needs a terminal".into());
        }
        // SPEC-20261225-update-screen-language REQ-8: the questions speak the screen language,
        // for as long as they are asked; quiet output keeps its bytes (REQ-3). The JSON on
        // stdout stays English.
        let mode = crate::ui_summary::output_mode(std::env::var_os("MOAI_OUTPUT").as_deref());
        if mode != crate::ui_summary::OutputMode::Quiet {
            crate::update_tux::set_run_language(home);
        }
        let stdin = std::io::stdin();
        let asked = stage(home, &mut stdin.lock(), &mut std::io::stderr());
        tr::clear_run_lang();
        return Ok(asked);
    }
    if tool.is_none() && leader.is_none() && agent.is_none() {
        return models_shown(home);
    }
    let tool = tool.ok_or("--leader and --agent need --tool")?;
    if !TOOLS.contains(&tool) {
        return Err(format!("--tool must be one of: {}", TOOLS.join(", ")));
    }
    let mut picks = Vec::new();
    if let Some(text) = leader {
        picks.push(pick_of(tool, "leader", text)?);
    }
    if let Some(text) = agent {
        picks.push(pick_of(tool, "agent", text)?);
    }
    if picks.is_empty() {
        return Err("--tool needs --leader or --agent (or --ask)".into());
    }
    crate::home_write::check(home)?;
    let path = settings_path(home);
    let plan = questions::plan_file(&path, &picks)?;
    if unchanged(&plan) {
        return Ok(json!({"state": "unchanged", "unsupported": plan.kept_unsupported}));
    }
    let done = save(home, &path, &picks, &plan, None);
    if done["state"] == "applied" {
        Ok(done)
    } else {
        Err(done.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(text: Option<&str>) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("launcher.yaml");
        if let Some(text) = text {
            std::fs::write(&path, text).unwrap();
        }
        (dir, path)
    }

    #[test]
    fn the_read_back_after_a_revert_compares_the_whole_file() {
        let (_dir, path) = temp_file(Some("one"));
        assert!(file_is(&path, Some("one")));
        assert!(!file_is(&path, Some("two")), "a different text");
        assert!(!file_is(&path, None), "a file where none was expected");
        let (_dir, absent) = temp_file(None);
        assert!(file_is(&absent, None));
        assert!(
            !file_is(&absent, Some("one")),
            "no file where one was expected"
        );
    }

    #[test]
    fn the_promise_check_after_a_save_compares_the_hash_of_the_file() {
        let (_dir, path) = temp_file(Some("promised"));
        assert!(file_has_hash(&path, &sha("promised")));
        assert!(!file_has_hash(&path, &sha("something else")));
        let (_dir, absent) = temp_file(None);
        assert!(
            !file_has_hash(&absent, &sha("promised")),
            "no file keeps no promise"
        );
    }

    #[test]
    fn a_receipt_reads_back_only_with_both_before_fields() {
        let text = "earlier";
        let good = json!({"before_text": text, "before_sha256": sha(text)});
        assert_eq!(before_of(&good), Some(Some(text)));
        let absent = json!({"before_text": null, "before_sha256": null});
        assert_eq!(before_of(&absent), Some(None));
        for bad in [
            json!({}),
            json!({"before_text": text}),
            json!({"before_sha256": sha(text)}),
            json!({"before_text": null}),
            json!({"before_text": text, "before_sha256": null}),
            json!({"before_text": null, "before_sha256": sha(text)}),
            json!({"before_sha256": null}),
            json!({"before_text": text, "before_sha256": sha("other")}),
            json!({"before_text": 1, "before_sha256": 1}),
            json!("not an object"),
        ] {
            assert_eq!(before_of(&bad), None, "{bad}");
        }
    }
}
