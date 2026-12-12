//! `key-status` (#2393): whether a provider's vault entry exists, is safe and decrypts; never
//! the value. Moved out of `src/main.rs` unchanged (#2834 R3). When the project is bound to a
//! bundle of names, the answer names the list and the next pick, read without advancing it
//! (SPEC-20261209-glm-key-rotation).

/// Check a key without showing it
///
/// Whether a provider's entry (current project, `--shared`, or the named glm key of
/// `--name`) exists, is safe and decrypts (#2393). Never the value, its length or a
/// fingerprint. When the project is bound to a bundle of names, the answer names the bound
/// list and the next pick: each new launch takes the next name of the bundle, and a running
/// session never switches its key; the peek advances nothing.
///
/// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then
/// the project's entry, then the shared one.
#[derive(clap::Args)]
pub struct Args {
    provider: String,
    /// The key every project uses (`~/.moai/vault/_shared/`).
    #[arg(long)]
    shared: bool,
    /// The named glm key to check, one a project picks with `moai key-use glm <name>`.
    /// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project,
    /// then the project's entry, then the shared one.
    #[arg(long, value_name = "NAME", conflicts_with = "shared")]
    name: Option<String>,
}

pub const OPERATION: &str = "key.status";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let scope =
        moai_cli::key_vault::command_scope(&args.provider, args.name.as_deref(), args.shared)?;
    let home = moai_cli::key_vault::home()?;
    let mut answer = moai_cli::key_vault::status(&home, &scope, &args.provider)?;
    // A bound project names its key and points at `moai key-which glm` (REQ-7 of
    // SPEC-20261202-key-cli-usability). No record, an unreadable record, `--name` and
    // `--shared` answer exactly as before (REQ-8).
    // @cc:careful the unreadable-record refusal is dropped here on purpose: the key reads and
    // the launcher already refuse it, and this answer keeps its old shape.
    if let moai_cli::key_vault::Scope::Project(folder) = &scope {
        if let Ok(Some(names)) = moai_cli::key_vault::binding_names(&home, folder) {
            answer["name"] = serde_json::Value::String(names[0].clone());
            // A bundle of two or more names also shows the list and the pick the next launch
            // would take, read without advancing the turn record (REQ-15 of
            // SPEC-20261209-glm-key-rotation); a single-name binding answers as before.
            if names.len() > 1 {
                let items: Vec<&str> = names.iter().map(String::as_str).collect();
                // @cc:careful the one-line shape is the vault's private `refusal` (code,
                // reason, next): if that format changes, this line changes with it.
                let next = moai_cli::key_vault::peek_turn(&home, folder, &items)
                    .map_err(|b| format!("{}: {} (next: {})", b.code, b.reason, b.next))?;
                answer["names"] = serde_json::json!(names);
                answer["next"] = serde_json::Value::String(next);
            } else {
                answer["next"] = serde_json::Value::String(
                    "moai key-which glm says which key a launch from this folder takes".into(),
                );
            }
        }
    }
    Ok(answer)
}
