//! `key-which` (SPEC-20261201-glm-key-modes): the source `moai glm` would take its key from in
//! the current folder, by name only. It reads and writes nothing else.

use serde_json::json;

/// Say which glm key a launch from this folder uses
///
/// Report the source `moai glm` would take the key from here, with the name for a named key,
/// or the reason it would stop. The key itself is never shown.
///
/// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then
/// the project's entry, then the shared one.
#[derive(clap::Args)]
pub struct Args {
    /// The provider of the key; only `glm` is answered.
    provider: String,
}

pub const OPERATION: &str = "key.which";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    moai_cli::key_vault::check_named_provider(&args.provider)?;
    // A launch that would stop is an answer here, not a failure of this command.
    let (source, blocked) = match moai_cli::session::glm_key_source() {
        Ok(source) => (Some(source), None),
        Err(b) => (None, Some(b)),
    };
    // The moved-folder warning (REQ-3, REQ-4 of SPEC-20261202-key-cli-usability) rides beside
    // the answer only when the read went through; a stopped read answers its refusal alone.
    let warning = if blocked.is_none() {
        moai_cli::key_vault::moved_folder_warning(&args.provider)
    } else {
        None
    };
    let mut answer = json!({
        "provider": args.provider,
        "source": source.as_ref().map(|s| s.name()),
        "name": source.as_ref().and_then(|s| s.key_name()),
        "blocked": blocked.map(|b| b.to_json()),
        "value_shown": false,
    });
    // Only a warning adds the field, so a healthy answer keeps today's shape byte for byte.
    if let Some(warning) = warning {
        answer["moved_folder_warning"] = json!(warning);
    }
    Ok(answer)
}
