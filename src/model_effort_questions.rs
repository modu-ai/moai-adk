//! The questions behind the model and effort choice (SPEC-20261118-model-effort-questions, card
//! C-47 slice 2a): the tool pick, the model and effort selections of each picked tool and role,
//! the reader of one answer line, a question loop over any reader and writer, the plan of the
//! `launcher.models` key and the digest-bound apply to the launcher settings file given by path.
//!
//! The module resolves no HOME and reads no terminal itself: the caller passes the reader, the
//! writer and the path. Every refusal names a key path or a reason and never quotes an answer
//! line or saved text. The update command, the commands that expose the plan and the apply, and
//! the skill step are slice 2b.
use crate::model_effort_settings::{
    any_model_saved, default_choice, has_flat_entry, launch_default_choice, role_choice,
    split_flat_entry, supported, unsupported_entries, with_choice, Choice, ROLES, TOOLS,
};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::Path;

/// The tools a person can pick, in question order (user decision 2026-11-21: Claude Code and GLM
/// only; Codex support is withdrawn). A pick writes its own tool alone.
pub const TOOL_CHOICES: [&str; 2] = ["claude", "glm"];
/// Bad answers to one question before the loop gives up.
const MAX_TRIES: usize = 3;
/// The launcher settings file is small; a larger one is not read.
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// An answer line with more content bytes than this (newline not counted) is one invalid answer;
/// the rest of the line is dropped.
const MAX_LINE_BYTES: u64 = 4096;

/// Whether a question takes one option or several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    One,
    Many,
}

/// One option: the value that is saved and the text shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QOption {
    pub value: String,
    pub label: String,
}

/// A question: `defaults` are indexes into `options`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub id: String,
    pub prompt: String,
    pub kind: Kind,
    pub options: Vec<QOption>,
    pub defaults: Vec<usize>,
}

fn tool_label(tool: &str) -> &'static str {
    match tool {
        "claude" => "Claude",
        "glm" => "GLM",
        _ => "",
    }
}

fn option(value: &str, label: &str) -> QOption {
    QOption {
        value: value.to_string(),
        label: label.to_string(),
    }
}

/// Which tools to set up. The default is the installed tools the caller passes.
pub fn tool_question(installed: &[&str]) -> Question {
    Question {
        id: "tools".into(),
        prompt: "Which coding tools do you want to set up?".into(),
        kind: Kind::Many,
        options: TOOL_CHOICES
            .iter()
            .map(|tool| option(tool, tool_label(tool)))
            .collect(),
        defaults: TOOL_CHOICES
            .iter()
            .enumerate()
            .filter(|(_, tool)| installed.contains(tool))
            .map(|(index, _)| index)
            .collect(),
    }
}

/// What the questions offer first when nothing is saved: [`launch_default_choice`], the model
/// and effort a plain launch with nothing saved runs (SPEC-20261121-model-defaults-one-table
/// REQ-10 to REQ-12; a launch has no role, SPEC-20261124-launcher-retire-role-flags).
fn table_default(tool: &str) -> Option<Choice> {
    launch_default_choice(tool)
}

/// The model of a tool: the default first, then the rest of the table in order.
pub fn model_question(tool: &str) -> Option<Question> {
    model_question_with(tool, None)
}

/// [`model_question`] where a saved supported choice is the default instead of the table default,
/// so that Enter keeps what the person saved earlier.
pub fn model_question_with(tool: &str, saved: Option<&Choice>) -> Option<Question> {
    let default = match saved {
        Some(choice) => choice.clone(),
        None => table_default(tool)?,
    };
    let rows = supported(tool)?;
    let mut options = vec![option(&default.model, &default.model)];
    options.extend(
        rows.iter()
            .filter(|row| row.id != default.model)
            .map(|row| option(row.id, row.id)),
    );
    Some(Question {
        id: format!("{tool}.model"),
        prompt: format!("{}: which model?", tool_label(tool)),
        kind: Kind::One,
        options,
        defaults: vec![0],
    })
}

/// The effort of a model for a tool: the efforts that model offers in table order. The default is
/// the table default when the model offers it, else `high`, else the first.
pub fn effort_question(tool: &str, model: &str) -> Option<Question> {
    effort_question_with(tool, model, None)
}

/// [`effort_question`] where the saved effort is the default when the saved model is the model
/// asked about and still offers it.
pub fn effort_question_with(tool: &str, model: &str, saved: Option<&Choice>) -> Option<Question> {
    let preferred = match saved {
        Some(choice) if choice.model == model => choice.effort.clone(),
        _ => table_default(tool)?.effort,
    };
    let row = supported(tool)?.iter().find(|row| row.id == model)?;
    let position = |name: &str| row.efforts.iter().position(|e| *e == name);
    let default = position(&preferred)
        .or_else(|| position("high"))
        .unwrap_or(0);
    Some(Question {
        id: format!("{tool}.effort"),
        prompt: format!("{}: which effort for that model?", tool_label(tool)),
        kind: Kind::One,
        options: row.efforts.iter().map(|e| option(e, e)).collect(),
        defaults: vec![default],
    })
}

/// The official warning of Claude Code's documentation about the permission bypass, quoted in
/// the bypass choice (SPEC-20261211-first-run-choices REQ-3).
pub const BYPASS_WARNING: &str = "Isolated containers and VMs only";

/// The values of `launcher.role_access` the question saves (`prompt` is never asked).
pub const ACCESS_CHOICES: [&str; 2] = ["auto", "full"];

/// The permission mode of a plain `moai cc`: auto mode by default, the bypass as the other
/// choice, each with one line on what it lets pass without asking, the official warning for the
/// bypass, and a note on the account or key each host uses, that `moai glm` always starts in the
/// bypass and that the role runs keep the bypass (SPEC-20261211-first-run-choices REQ-1 to
/// REQ-4, REQ-12).
pub fn access_question() -> Question {
    Question {
        id: "role_access".into(),
        prompt: "Permission mode of a plain `moai cc`.\n\
                 `moai cc` uses the account of your Claude Code login; `moai glm` uses the GLM key \
                 saved by moai and always starts in the permission bypass, whatever you pick here. \
                 The role runs (-l, -a) also keep starting in the permission bypass.\n\
                 In which permission mode should `moai cc` start?"
            .into(),
        kind: Kind::One,
        options: vec![
            option(
                "auto",
                "Auto mode (recommended): most actions run without asking; a classifier model \
                 blocks risky ones such as curl|bash, production deploys, force pushes and secret writes",
            ),
            option(
                "full",
                &format!(
                    "Permission bypass: every tool call runs without asking and nothing blocks a \
                     risky one; Claude Code's documentation says \"{BYPASS_WARNING}\""
                ),
            ),
        ],
        defaults: vec![0],
    }
}

/// What one answer line means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Values(Vec<String>),
    Invalid,
    Cancelled,
}

/// Reads one answer line. `None` is the end of input. An empty line is the default, numbers are
/// 1-based options separated by commas or blanks; a single choice takes exactly one. The line is
/// never copied into the result.
pub fn read_answer(question: &Question, line: Option<&str>) -> Answer {
    let Some(line) = line else {
        return Answer::Cancelled;
    };
    let tokens: Vec<&str> = line
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|token| !token.is_empty())
        .collect();
    let mut chosen: Vec<usize> = if tokens.is_empty() {
        question.defaults.clone()
    } else {
        let mut numbers = Vec::new();
        for token in tokens {
            if !token.bytes().all(|b| b.is_ascii_digit()) {
                return Answer::Invalid;
            }
            match token.parse::<usize>() {
                Ok(n) if (1..=question.options.len()).contains(&n) => {
                    if !numbers.contains(&(n - 1)) {
                        numbers.push(n - 1);
                    }
                }
                _ => return Answer::Invalid,
            }
        }
        numbers
    };
    if question.kind == Kind::One && chosen.len() != 1 {
        return Answer::Invalid;
    }
    chosen.sort_unstable();
    Answer::Values(
        chosen
            .into_iter()
            .map(|i| question.options[i].value.clone())
            .collect(),
    )
}

/// The value a role question offers first: what a launch of that role takes now (its role entry,
/// else for the leader the flat entry), else the role's default.
fn offered(launcher: &Map<String, Value>, tool: &str, role: &str) -> Option<Choice> {
    role_choice(launcher, tool, role).or_else(|| match role {
        "leader" => table_default(tool),
        _ => default_choice(tool, role),
    })
}

/// A tool question asked for one role: the role is in the id and the prompt.
fn for_role(mut question: Question, tool: &str, role: &str) -> Question {
    let label = tool_label(tool);
    question.id = question.id.replacen(tool, &format!("{tool}.{role}"), 1);
    question.prompt = question
        .prompt
        .replacen(label, &format!("{label} ({role})"), 1);
    question
}

/// Keep the saved model settings or ask the model questions again. The default is keep.
pub fn keep_question() -> Question {
    Question {
        id: "models.keep".into(),
        prompt: "Keep these model settings, or set them again?".into(),
        kind: Kind::One,
        options: vec![
            option("keep", "Keep them"),
            option("again", "Set them again"),
        ],
        defaults: vec![0],
    }
}

/// The leader and agent values of each tool, and the saved entries a launch would refuse.
fn show_saved<W: Write>(out: &mut W, launcher: &Map<String, Value>) -> io::Result<()> {
    writeln!(out, "Model settings in use now:")?;
    for tool in TOOLS {
        for role in ROLES {
            let source = match role_choice(launcher, tool, role) {
                Some(_) => "saved",
                None => "default",
            };
            if let Some(choice) = offered(launcher, tool, role) {
                writeln!(
                    out,
                    "  {tool} {role}: {} {} ({source})",
                    choice.model, choice.effort
                )?;
            }
        }
    }
    // A broken structure is refused by the plan; here there is then nothing to list.
    for path in unsupported_entries(launcher).unwrap_or_default() {
        writeln!(out, "  saved but not supported: {path}")?;
    }
    Ok(())
}

/// One pick: the model and effort of a tool and role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub tool: String,
    pub role: String,
    pub model: String,
    pub effort: String,
}

/// How the question loop ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Picks(Vec<Pick>),
    Cancelled,
}

fn show<W: Write>(out: &mut W, question: &Question) -> io::Result<()> {
    writeln!(out, "{}", question.prompt)?;
    for (index, option) in question.options.iter().enumerate() {
        let mark = if question.defaults.contains(&index) {
            " (default)"
        } else {
            ""
        };
        writeln!(out, "  {}) {}{mark}", index + 1, option.label)?;
    }
    let hint = match question.kind {
        Kind::Many => "Numbers separated by commas, Enter for the default",
        Kind::One => "One number, Enter for the default",
    };
    write!(out, "{hint}: ")?;
    out.flush()
}

/// Reads one line of at most [`MAX_LINE_BYTES`]. `None` is the end of input. A longer line is
/// dropped up to its newline and read as `?`, which no question accepts.
pub fn read_line_bounded<R: BufRead>(input: &mut R) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    let read = (&mut *input)
        .take(MAX_LINE_BYTES + 1)
        .read_until(b'\n', &mut bytes)?;
    if read == 0 {
        return Ok(None);
    }
    if bytes.last() != Some(&b'\n') && read as u64 == MAX_LINE_BYTES + 1 {
        loop {
            let mut rest = Vec::new();
            let more = (&mut *input)
                .take(MAX_LINE_BYTES)
                .read_until(b'\n', &mut rest)?;
            if more == 0 || rest.last() == Some(&b'\n') {
                break;
            }
        }
        return Ok(Some("?".to_string()));
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

/// Asks one question up to [`MAX_TRIES`] times; `None` is cancelled (end of input or too many
/// bad answers).
fn ask<R: BufRead, W: Write>(
    input: &mut R,
    out: &mut W,
    question: &Question,
) -> io::Result<Option<Vec<String>>> {
    for _ in 0..MAX_TRIES {
        show(out, question)?;
        let line = read_line_bounded(input)?;
        match read_answer(question, line.as_deref()) {
            Answer::Values(values) => return Ok(Some(values)),
            Answer::Cancelled => return Ok(None),
            Answer::Invalid => writeln!(out, "That is not one of the numbers above.")?,
        }
    }
    Ok(None)
}

/// Runs the questions: with a saved model the current values and keep or set again first (keep
/// ends with no picks); then the tool pick, then for each picked tool (in option order) one model
/// and one effort for the leader and for the agent. An empty tool pick asks nothing more.
pub fn run<R: BufRead, W: Write>(
    input: &mut R,
    out: &mut W,
    installed: &[&str],
) -> io::Result<Outcome> {
    run_with(input, out, installed, &Map::new())
}

/// [`run`] where the saved supported choices of the launcher object are the defaults of the
/// questions: Enter keeps what the person saved, and only an entry nobody saved gets the default
/// of its role.
pub fn run_with<R: BufRead, W: Write>(
    input: &mut R,
    out: &mut W,
    installed: &[&str],
    launcher: &Map<String, Value>,
) -> io::Result<Outcome> {
    if any_model_saved(launcher) {
        show_saved(out, launcher)?;
        match ask(input, out, &keep_question())? {
            None => return Ok(Outcome::Cancelled),
            Some(answer) if answer[0] == "keep" => return Ok(Outcome::Picks(Vec::new())),
            Some(_) => {}
        }
    }
    let Some(tools) = ask(input, out, &tool_question(installed))? else {
        return Ok(Outcome::Cancelled);
    };
    let mut picks = Vec::new();
    for tool in TOOL_CHOICES
        .iter()
        .filter(|t| tools.iter().any(|p| p.as_str() == **t))
    {
        for role in ROLES {
            let first = offered(launcher, tool, role);
            let Some(models) = model_question_with(tool, first.as_ref()) else {
                continue;
            };
            let Some(model) = ask(input, out, &for_role(models, tool, role))? else {
                return Ok(Outcome::Cancelled);
            };
            let model = model[0].clone();
            let Some(efforts) = effort_question_with(tool, &model, first.as_ref()) else {
                continue;
            };
            let Some(effort) = ask(input, out, &for_role(efforts, tool, role))? else {
                return Ok(Outcome::Cancelled);
            };
            picks.push(Pick {
                tool: (*tool).to_string(),
                role: role.to_string(),
                model,
                effort: effort[0].clone(),
            });
        }
    }
    Ok(Outcome::Picks(picks))
}

/// A saved or new value of one tool in a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub tool: String,
    pub role: String,
    /// The supported value saved before; `None` when nothing or an unsupported value was saved.
    pub from: Option<Choice>,
    pub to: Choice,
}

/// Asks the permission question ([`access_question`]); `None` is cancelled (end of input or too
/// many bad answers), otherwise `auto` or `full`.
pub fn ask_access<R: BufRead, W: Write>(input: &mut R, out: &mut W) -> io::Result<Option<String>> {
    Ok(ask(input, out, &access_question())?.and_then(|values| values.into_iter().next()))
}

/// Whether the permission question is still open: `launcher.role_access` is absent (a saved
/// value, also one the question does not offer, counts as answered).
pub fn access_unanswered(launcher: &Map<String, Value>) -> bool {
    !launcher.contains_key("role_access")
}

/// The saved `launcher.role_access` before and after a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessChange {
    /// The saved value; `None` when nothing was saved.
    pub from: Option<String>,
    pub to: String,
}

/// What a set of picks would do to the launcher object.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub changes: Vec<Change>,
    /// The permission mode the plan saves, when the plan carries one.
    pub access: Option<AccessChange>,
    /// Key paths of the flat entries the write turns into `leader` and `agent` entries
    /// (SPEC-20261215-config-models REQ-12).
    pub replaced: Vec<String>,
    /// Key paths of saved entries outside the support table that the picks leave unchanged.
    pub kept_unsupported: Vec<String>,
    pub after: Map<String, Value>,
    /// SHA-256 over the sorted content before, the sorted picks and the sorted content after.
    pub digest: String,
}

/// Key order is not meaningful, so the digest is taken over a sorted rendering.
fn canon(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let body: Vec<String> = keys
                .into_iter()
                .map(|k| format!("{}:{}", Value::String(k.clone()), canon(&map[k])))
                .collect();
            format!("{{{}}}", body.join(","))
        }
        Value::Array(items) => {
            let body: Vec<String> = items.iter().map(canon).collect();
            format!("[{}]", body.join(","))
        }
        other => other.to_string(),
    }
}

/// Plans the picks on a launcher object. Refuses a structurally broken `launcher.models` and a
/// pick the support table does not accept; the input is not changed.
pub fn plan(launcher: &Map<String, Value>, picks: &[Pick]) -> Result<Plan, String> {
    plan_with_access(launcher, picks, None)
}

/// [`plan`] that also saves `access` as `launcher.role_access` (`auto` or `full`). Any other
/// value is refused, and so is a saved `role_access` that is not text: the plan never replaces
/// a value it does not understand.
pub fn plan_with_access(
    launcher: &Map<String, Value>,
    picks: &[Pick],
    access: Option<&str>,
) -> Result<Plan, String> {
    plan_with_alias(launcher, picks, access, None)
}

/// [`plan_with_access`] that also saves the glm alias pin as `launcher.glm_alias_model`
/// (SPEC-20261217-glm-alias-model REQ-7): `Some` turns the key on or off and joins the digest,
/// `None` writes no key.
pub fn plan_with_alias(
    launcher: &Map<String, Value>,
    picks: &[Pick],
    access: Option<&str>,
    alias: Option<bool>,
) -> Result<Plan, String> {
    let unsupported = unsupported_entries(launcher)?;
    let mut after = launcher.clone();
    let access_change = match access {
        None => None,
        Some(to) if ACCESS_CHOICES.contains(&to) => {
            let from = match launcher.get("role_access") {
                None => None,
                Some(Value::String(saved)) => Some(saved.clone()),
                Some(_) => {
                    return Err("launcher.role_access must be auto, full or prompt".into());
                }
            };
            after.insert("role_access".into(), Value::String(to.to_string()));
            Some(AccessChange {
                from,
                to: to.to_string(),
            })
        }
        Some(_) => return Err("the permission mode must be auto or full".into()),
    };
    let mut changes = Vec::new();
    let mut replaced = Vec::new();
    for pick in picks {
        // A pick writes its own tool and role alone; the first pick of a tool with a flat entry
        // turns that entry into role entries.
        let flat = format!("launcher.models.{}", pick.tool);
        if has_flat_entry(&after, &pick.tool) {
            after = split_flat_entry(&after, &pick.tool)?;
            replaced.push(flat);
        }
        after = with_choice(&after, &pick.tool, &pick.role, &pick.model, &pick.effort)?;
        changes.push(Change {
            tool: pick.tool.clone(),
            role: pick.role.clone(),
            from: role_choice(launcher, &pick.tool, &pick.role),
            to: Choice {
                model: pick.model.clone(),
                effort: pick.effort.clone(),
            },
        });
    }
    if let Some(pin) = alias {
        after.insert("glm_alias_model".into(), Value::Bool(pin));
    }
    // The paths the write settles: each picked role entry and each flat entry it splits.
    let written = |path: &String| {
        replaced.contains(path)
            || picks
                .iter()
                .any(|p| *path == format!("launcher.models.{}.{}", p.tool, p.role))
    };
    let kept_unsupported = unsupported
        .into_iter()
        .filter(|path| !written(path))
        .collect();
    let mut sorted: Vec<[&str; 4]> = picks
        .iter()
        .map(|p| [&*p.tool, &*p.role, &*p.model, &*p.effort])
        .collect();
    sorted.sort_unstable();
    let mut text = format!(
        "{}\n{:?}\n{}",
        canon(&Value::Object(launcher.clone())),
        sorted,
        canon(&Value::Object(after.clone()))
    );
    // A plan without a permission mode keeps the digest it always had.
    if let Some(change) = &access_change {
        text.push_str(&format!("\naccess:{}", change.to));
    }
    // The alias answer joins the digest, so a preview and an apply that disagree on it refuse
    // (SPEC-20261217-glm-alias-model REQ-7).
    if let Some(pin) = alias {
        text.push_str(&format!("\nalias:{pin}"));
    }
    Ok(Plan {
        changes,
        access: access_change,
        replaced,
        kept_unsupported,
        after,
        digest: format!("{:x}", Sha256::digest(text.as_bytes())),
    })
}

/// The bytes of the settings file, `None` when it is absent. The entry is checked by `lstat` before
/// it is opened, so a link, a folder or a special file is never read, and a file over one MiB is
/// refused.
fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("launcher settings cannot be read".into()),
        Ok(meta) if !meta.file_type().is_file() => {
            return Err("launcher settings must be a regular file".into())
        }
        Ok(meta) if meta.len() > MAX_FILE_BYTES => {
            return Err("launcher settings are larger than one MiB".into())
        }
        Ok(_) => {}
    }
    let bytes = fs::read(path).map_err(|_| "launcher settings cannot be read".to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("launcher settings are larger than one MiB".into());
    }
    Ok(Some(bytes))
}

/// The text of the settings file, `None` when it is absent (same rules as a plan reads it).
pub fn read_text(path: &Path) -> Result<Option<String>, String> {
    read_bytes(path)?
        .map(|bytes| {
            String::from_utf8(bytes).map_err(|_| "launcher settings must be UTF-8 text".to_string())
        })
        .transpose()
}

/// The root object of the launcher settings file; an absent file is an empty object. The entry is
/// checked by `lstat` before it is opened, so a link, a folder or a special file is never read.
fn read_root(path: &Path) -> Result<Map<String, Value>, String> {
    let Some(bytes) = read_bytes(path)? else {
        return Ok(Map::new());
    };
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(root)) => Ok(root),
        Ok(_) => Err("launcher settings must be an object".into()),
        Err(_) => Err("launcher settings must use valid JSON-subset syntax".into()),
    }
}

/// The `launcher` object of the settings file (empty when the file or the key is absent), read
/// by the same rules as a plan: a link, a folder, a special file or more than one MiB is refused.
pub fn read_launcher(path: &Path) -> Result<Map<String, Value>, String> {
    launcher_of(&read_root(path)?)
}

fn launcher_of(root: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    match root.get("launcher") {
        None => Ok(Map::new()),
        Some(Value::Object(launcher)) => Ok(launcher.clone()),
        Some(_) => Err("launcher settings launcher must be an object".into()),
    }
}

/// The preview: plans the picks on the file at `path` and writes nothing.
pub fn plan_file(path: &Path, picks: &[Pick]) -> Result<Plan, String> {
    plan_file_with_access(path, picks, None)
}

/// [`plan_file`] that also saves the permission mode ([`plan_with_access`]).
pub fn plan_file_with_access(
    path: &Path,
    picks: &[Pick],
    access: Option<&str>,
) -> Result<Plan, String> {
    plan_with_access(&launcher_of(&read_root(path)?)?, picks, access)
}

/// [`plan_file_with_access`] with the glm alias pin of the stage (REQ-7): `Some` writes or
/// clears `launcher.glm_alias_model`, `None` leaves the key as it is.
pub fn plan_file_with_alias(
    path: &Path,
    picks: &[Pick],
    access: Option<&str>,
    alias: Option<bool>,
) -> Result<Plan, String> {
    plan_with_alias(&launcher_of(&read_root(path)?)?, picks, access, alias)
}

/// Distinguishes the temporary files of one process.
static TEMP_SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Writes `root` next to `path` and renames it over `path`: the mode of an existing file is kept,
/// a new file is private to the owner.
fn write_atomic(path: &Path, root: &Map<String, Value>) -> Result<(), String> {
    write_text(path, &render_root(root)?)
}

/// The text a write of `root` puts into the file: pretty JSON and one newline.
pub fn render_root(root: &Map<String, Value>) -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(&Value::Object(root.clone()))
        .map_err(|_| "launcher settings cannot be written".to_string())?;
    text.push('\n');
    Ok(text)
}

/// The text of the file after the apply of `plan` on the file now at `path`: the other root keys
/// as they are, the launcher object of the plan.
pub fn after_text(path: &Path, plan: &Plan) -> Result<String, String> {
    let mut next = read_root(path)?;
    next.insert("launcher".to_string(), Value::Object(plan.after.clone()));
    render_root(&next)
}

/// Removes the settings file when it is a regular file (never a link, folder or special file) and
/// its folder is not a link: a link there would carry the removal to a file outside the home
/// (C-47 slice 5 audit B1, the same check as [`write_text`]).
pub fn remove_settings(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if fs::symlink_metadata(parent).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err("the folder of the launcher settings must not be a link".into());
        }
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => {
            fs::remove_file(path).map_err(|_| "launcher settings cannot be removed".to_string())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err("launcher settings must be a regular file".into()),
    }
}

/// Writes `text` next to `path` and renames it over `path` (the rules of [`write_atomic`]).
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "launcher settings path has no folder".to_string())?;
    if fs::symlink_metadata(parent).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("the folder of the launcher settings must not be a link".into());
    }
    #[cfg(unix)]
    let mode = {
        use std::os::unix::fs::PermissionsExt;
        fs::symlink_metadata(path)
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or(0o600)
    };
    // The reader refuses a file over the limit, so a file that would grow past it is not written.
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err("launcher settings would be larger than one MiB; nothing was changed".into());
    }
    fs::create_dir_all(parent)
        .map_err(|_| "launcher settings folder cannot be created".to_string())?;
    // A name no other writer uses; a file that exists under it is never opened or removed.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let serial = TEMP_SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp = parent.join(format!(
        ".launcher.tmp-{}-{stamp}-{serial}",
        std::process::id()
    ));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    // Only a file this call created is ever removed.
    let mut file = options
        .open(&temp)
        .map_err(|_| "launcher settings cannot be written; nothing was changed".to_string())?;
    let written = (|| -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(mode))?;
        }
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    if written.and_then(|()| fs::rename(&temp, path)).is_err() {
        let _ = fs::remove_file(&temp);
        return Err("launcher settings cannot be written; nothing was changed".into());
    }
    Ok(())
}

/// The apply: plans again from the file and the picks, writes only when the digest equals the
/// preview's, keeps every other root key, and reads the result back.
pub fn apply(path: &Path, picks: &[Pick], digest: &str) -> Result<Plan, String> {
    apply_with_access(path, picks, None, digest)
}

/// [`apply`] for a plan that also saves the permission mode ([`plan_with_access`]).
pub fn apply_with_access(
    path: &Path,
    picks: &[Pick],
    access: Option<&str>,
    digest: &str,
) -> Result<Plan, String> {
    apply_with_alias_access(path, picks, access, None, digest)
}

/// [`apply_with_access`] for a plan that also saves the glm alias pin (REQ-7): the re-planned
/// digest covers the alias, so a preview and an apply that disagree on it refuse.
pub fn apply_with_alias_access(
    path: &Path,
    picks: &[Pick],
    access: Option<&str>,
    alias: Option<bool>,
    digest: &str,
) -> Result<Plan, String> {
    let root = read_root(path)?;
    let current = launcher_of(&root)?;
    let planned = plan_with_alias(&current, picks, access, alias)?;
    if planned.digest != digest {
        return Err(
            "the launcher settings or the picks changed since the preview; preview again, nothing was written"
                .into(),
        );
    }
    // Nothing to change: the file is left as it is, byte for byte, and an absent file stays absent.
    if planned.after == current {
        return Ok(planned);
    }
    let mut next = root;
    next.insert("launcher".to_string(), Value::Object(planned.after.clone()));
    write_atomic(path, &next)?;
    if read_root(path)? != next {
        return Err(
            "launcher settings were replaced but read back differently than written; check the file"
                .into(),
        );
    }
    Ok(planned)
}

/// The model step's glm key question (SPEC-20261121-glm-key-at-pick): when the picks name glm,
/// the key is asked right here, before the launcher record. With `hidden` (the caller checked
/// that stdin and stderr are terminals) the value is read through the hidden prompt and never
/// echoed; otherwise it is one line of `input`, and nothing here touches a terminal. The value
/// goes to the key vault under `home` the way the key set command stores it and appears in no
/// output. An empty answer skips — the pick stays, and the first glm run keeps asking for the
/// key. A key the launcher would already find (this project's, then the shared one) is kept
/// unless the answer names a new one. The key is stored when it is answered, so a later no at
/// the launcher save question leaves it in the vault.
///
/// The scope is the one `key_vault::project_scope_in` answers for the current directory with
/// `home` as the HOME (SPEC-20261124-glm-key-scope). Outside a git work tree there is no project
/// folder: the key is looked up and stored in the shared scope, and the question says that every
/// project shares it. When the workspace identity does not resolve, or the current directory
/// cannot be read, nothing is asked or written: one line says so, because the launcher does not
/// fall back to the shared key there either.
pub fn glm_key_step<R: BufRead, W: Write>(
    input: &mut R,
    out: &mut W,
    home: &Path,
    picks: &[Pick],
    hidden: bool,
) -> io::Result<()> {
    glm_key_step_from(input, out, home, picks, hidden, None)
}

/// [`glm_key_step`] with the process's own HOME as the command edge read it, which decides the
/// environment of the git children (SPEC-20261124-identity-home-arg REQ-36).
pub fn glm_key_step_from<R: BufRead, W: Write>(
    input: &mut R,
    out: &mut W,
    home: &Path,
    picks: &[Pick],
    hidden: bool,
    process_home: Option<&Path>,
) -> io::Result<()> {
    let cwd = std::env::current_dir().ok();
    glm_key_step_in(
        cwd.as_deref(),
        input,
        out,
        home,
        picks,
        hidden,
        process_home,
    )
}

/// [`glm_key_step`] for the folder it is given; `None` is a current directory that cannot be
/// read. Tests call this, so no test changes the process's current directory.
fn glm_key_step_in<R: BufRead, W: Write>(
    folder: Option<&Path>,
    input: &mut R,
    out: &mut W,
    home: &Path,
    picks: &[Pick],
    hidden: bool,
    process_home: Option<&Path>,
) -> io::Result<()> {
    if !picks.iter().any(|p| p.tool == "glm") {
        return Ok(());
    }
    let resolved =
        folder.map(|dir| crate::key_vault::project_scope_in_from(dir, Some(home), process_home));
    let Some(Ok(project)) = resolved else {
        writeln!(
            out,
            "The workspace of this folder could not be resolved, so the glm key entry was skipped (once it resolves, run `moai key-set glm --prompt` in the project)."
        )?;
        return Ok(());
    };
    // A binding outranks every entry a typed key would be written to
    // (SPEC-20261201-glm-key-modes REQ-14, REQ-15): the step says what is in use and writes
    // nothing.
    if let Some(crate::key_vault::Scope::Project(folder)) = &project {
        match crate::key_vault::bound_key(home, folder) {
            Ok(None) => {}
            Ok(Some((_, scope))) => {
                writeln!(
                    out,
                    "This project uses the GLM key named {}; change it with `moai key-use glm <name>`.",
                    scope.key_name().unwrap_or_default()
                )?;
                return Ok(());
            }
            Err(b) => {
                writeln!(
                    out,
                    "No glm key was asked for or written: {} (next: {})",
                    b.reason, b.next
                )?;
                return Ok(());
            }
        }
    }
    // What the two questions add when the answer goes to the shared scope.
    let outside_project = project.is_none();
    let (shared_new, shared_kept) = if outside_project {
        (
            " This folder is not inside a project, so the key is shared by every project.",
            " This folder is not inside a project, so the key, old or new, is shared by every project.",
        )
    } else {
        ("", "")
    };
    let scope = project.unwrap_or(crate::key_vault::Scope::Shared);
    // The launcher's order (`key_vault::read`): the project's entry, then the shared one. A
    // project entry that exists but cannot be read (a broken file) ends the search there, as it
    // does for the launcher, and counts as no usable key: the answer then replaces it.
    let read = crate::key_vault::read_entry(home, &scope, "glm");
    // REQ-16: outside a project the answer would replace the key every project uses, so a shared
    // entry that exists and cannot be read is told and asked about first.
    let unreadable_shared = outside_project
        && read.is_err()
        && std::fs::symlink_metadata(crate::key_vault::entry_path(home, &scope, "glm")).is_ok();
    let stored = match read {
        Ok(Some(value)) => crate::key_vault::usable_value(&value),
        Ok(None) => crate::key_vault::read_entry(home, &crate::key_vault::Scope::Shared, "glm")
            .ok()
            .flatten()
            .and_then(|value| crate::key_vault::usable_value(&value)),
        Err(_) => None,
    };
    let replace_question = if unreadable_shared {
        Some("The shared GLM key in the key vault cannot be read. This folder is not inside a project, so the key is shared by every project. Press Enter to leave it as it is, or type n to enter a new one.".to_string())
    } else {
        stored.is_some().then(|| format!("A GLM key is already in the key vault.{shared_kept} Press Enter to keep it, or type n to enter a new one."))
    };
    if let Some(question) = replace_question {
        writeln!(out, "{question}")?;
        let answer = read_line_bounded(input)?;
        let wants_new = answer.as_deref().is_some_and(|a| {
            let word = a.trim();
            word.eq_ignore_ascii_case("n") || word.eq_ignore_ascii_case("new")
        });
        if !wants_new {
            return Ok(());
        }
    } else {
        writeln!(
            out,
            "The glm pick needs a GLM API key.{shared_new} The input is hidden on a terminal and is stored only in the key vault; press Enter to skip."
        )?;
    }
    let value = if hidden {
        // The hidden prompt reads the terminal itself; `input` is not read here, because a
        // read of an empty line buffer would wait for one more line.
        match crate::key_prompt::read_hidden("glm") {
            Ok(value) => Some(value),
            Err(reason) => {
                // An empty answer is the skip the question offers, not a failure to report.
                if reason.starts_with("no usable value") {
                    writeln!(out, "No key was entered; the key entry was skipped.")?;
                } else {
                    writeln!(out, "The key entry was skipped: {reason}")?;
                }
                None
            }
        }
    } else {
        read_line_bounded(input)?.and_then(|line| crate::key_vault::usable_value(line.trim()))
    };
    let Some(value) = value else {
        return Ok(());
    };
    // A refused write is told on the screen and the step goes on, so the model pick and the
    // save question after it are not lost; the first glm run keeps asking for the key.
    if let Err(reason) = crate::key_vault::set(home, &scope, "glm", &value) {
        writeln!(out, "The key could not be stored: {reason}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_vault::project_scope_in;
    use serde_json::json;
    use std::io::Cursor;

    /// SPEC-20261211-first-run-choices AC-1: two choices, an empty answer is auto mode, each
    /// choice has one line, the bypass quotes the official warning, and the host note names the
    /// account or key and that glm always starts in the bypass.
    #[test]
    fn the_permission_question() {
        let q = access_question();
        let values: Vec<&str> = q.options.iter().map(|o| o.value.as_str()).collect();
        assert_eq!(values, ["auto", "full"]);
        assert_eq!(q.defaults, vec![0], "auto mode is the default");
        assert_eq!(
            read_answer(&q, Some("\n")),
            Answer::Values(vec!["auto".into()])
        );
        assert_eq!(
            read_answer(&q, Some("2\n")),
            Answer::Values(vec!["full".into()])
        );
        assert_eq!(read_answer(&q, Some("3\n")), Answer::Invalid);
        for option in &q.options {
            assert_eq!(
                option.label.lines().count(),
                1,
                "one line: {}",
                option.label
            );
        }
        assert!(q.options[1].label.contains(BYPASS_WARNING));
        assert!(!q.options[0].label.contains(BYPASS_WARNING));
        assert!(q.prompt.contains("Claude Code login"), "{}", q.prompt);
        assert!(q.prompt.contains("GLM key"), "{}", q.prompt);
        assert!(q.prompt.contains("always starts in the permission bypass"));
    }

    /// REQ-6, REQ-7: the plan saves `auto` or `full` into `launcher.role_access`, keeps every other
    /// key, refuses another value and a saved value that is not text, and changes the digest.
    #[test]
    fn the_plan_saves_the_permission_mode_only_when_asked() {
        let launcher = Map::new();
        let plain = plan_with_access(&launcher, &[], None).unwrap();
        assert!(plain.access.is_none());
        assert_eq!(plain.digest, plan(&launcher, &[]).unwrap().digest);

        let saved = plan_with_access(&launcher, &[], Some("full")).unwrap();
        assert_eq!(
            saved.access,
            Some(AccessChange {
                from: None,
                to: "full".into()
            })
        );
        assert_eq!(saved.after.get("role_access"), Some(&json!("full")));
        assert_ne!(saved.digest, plain.digest);

        let mut kept = Map::new();
        kept.insert("advisor".into(), json!("fable"));
        let with_other = plan_with_access(&kept, &[], Some("auto")).unwrap();
        assert_eq!(with_other.after.get("advisor"), Some(&json!("fable")));

        assert!(plan_with_access(&launcher, &[], Some("prompt")).is_err());
        let mut odd = Map::new();
        odd.insert("role_access".into(), json!(3));
        assert!(plan_with_access(&odd, &[], Some("auto")).is_err());
    }

    /// REQ-8: the question is open only while `launcher.role_access` is absent.
    #[test]
    fn the_question_is_open_only_while_the_key_is_absent() {
        let mut launcher = Map::new();
        assert!(access_unanswered(&launcher));
        launcher.insert("role_access".into(), json!("prompt"));
        assert!(!access_unanswered(&launcher));
    }

    /// Runs the step for `folder` with a glm pick and one typed line, and checks what a skip
    /// promises: one line naming the key command, the answer line left unread, and nothing
    /// written under the temporary `home` (so nothing in its vault).
    fn assert_skipped(folder: Option<&Path>, home: &Path) {
        let picks = [Pick {
            tool: "glm".into(),
            role: ROLES[0].into(),
            model: "glm-4".into(),
            effort: "high".into(),
        }];
        let mut input = Cursor::new("FAKE-glm-key-that-must-not-be-read\n");
        let mut out = Vec::new();
        glm_key_step_in(folder, &mut input, &mut out, home, &picks, false, None)
            .expect("a skip does not end the model step, so the pick is kept");
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 1, "one line: {text}");
        assert!(text.contains("`moai key-set glm --prompt`"), "{text}");
        assert!(text.contains("could not be resolved"), "{text}");
        // The launcher refuses an unresolved project without reading the shared key.
        assert!(!text.contains("--shared"), "{text}");
        assert_eq!(input.position(), 0, "no answer is read");
        assert_eq!(
            fs::read_dir(home).unwrap().count(),
            0,
            "nothing is written under the home"
        );
    }

    /// SPEC-20261124-glm-key-scope AC-6 (REQ-6): a `.git` file git cannot parse is a git failure
    /// and not "no repository", so the identity does not resolve and the step skips.
    #[test]
    fn glm_key_step_skips_when_the_identity_does_not_resolve() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(".git"), "this is no gitfile\n").unwrap();
        let home = tempfile::tempdir().unwrap();
        let resolved = project_scope_in(folder.path(), Some(home.path()));
        assert!(resolved.is_err(), "the premise of the case: {resolved:?}");
        assert_skipped(Some(folder.path()), home.path());
    }

    /// SPEC-20261124-glm-key-scope REQ-6: an unreadable current directory skips the same way.
    #[test]
    fn glm_key_step_skips_when_the_current_folder_cannot_be_read() {
        let home = tempfile::tempdir().unwrap();
        assert_skipped(None, home.path());
    }
}
