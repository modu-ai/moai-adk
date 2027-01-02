//! `key-status` (#2393): whether a provider's vault entry exists, is safe and decrypts; never
//! the value. Moved out of `src/main.rs` unchanged (#2834 R3). When the project is bound to a
//! bundle of names, the answer names the list, the candidates with their live counts and the
//! picking scheme, read without recording anything (SPEC-20261226-glm-key-random-share).

/// Check a key without showing it
///
/// Whether a provider's entry (current project, `--shared`, or the named glm key of
/// `--name`) exists, is safe and decrypts (#2393). Never the value, its length or a
/// fingerprint. When the project is bound to a bundle of names, the answer names the bound
/// list, the candidates with their live counts and the scheme: each new launch picks at
/// random one of the names with the fewest live sessions on this machine, and a running
/// session never switches its key; the peek records nothing.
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
    // A project bound to one name names it and points at `moai key-which glm` (REQ-7 of
    // SPEC-20261202-key-cli-usability). No record, an unreadable record, `--name` and
    // `--shared` answer exactly as before (REQ-8).
    // @cc:careful the unreadable-record refusal is dropped here on purpose: the key reads and
    // the launcher already refuse it, and this answer keeps its old shape.
    if let moai_cli::key_vault::Scope::Project(folder) = &scope {
        if let Ok(Some(names)) = moai_cli::key_vault::binding_names(&home, folder) {
            // A bundle of two or more names shows the list, the candidates with their live
            // counts and the picking scheme, and names no one key, read without recording
            // anything (REQ-16, REQ-17 of SPEC-20261226-glm-key-random-share); a single-name
            // binding answers as before. The turn record is not read here any more (REQ-10).
            if names.len() > 1 {
                let items: Vec<&str> = names.iter().map(String::as_str).collect();
                // @cc:careful the one-line shape is the vault's private `refusal` (code,
                // reason, next): if that format changes, this line changes with it.
                let peek = moai_cli::key_vault::peek_live(&home, folder, &items)
                    .map_err(|b| format!("{}: {} (next: {})", b.code, b.reason, b.next))?;
                answer["names"] = serde_json::json!(names);
                answer["candidates"] = peek["candidates"].clone();
                answer["scheme"] = peek["scheme"].clone();
            } else {
                answer["name"] = serde_json::Value::String(names[0].clone());
                answer["next"] = serde_json::Value::String(
                    "moai key-which glm says which key a launch from this folder takes".into(),
                );
            }
        }
    }
    Ok(answer)
}
