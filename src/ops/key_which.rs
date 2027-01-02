//! `key-which` (SPEC-20261201-glm-key-modes): the source `moai glm` would take its key from in
//! the current folder, by name only. For a project bound to a bundle of names it also shows
//! the candidates with their live counts and the picking scheme
//! (SPEC-20261226-glm-key-random-share). It records nothing.

use serde_json::json;

/// Say which key a launch takes and what a bound bundle shares
///
/// Report the source `moai glm` would take the key from here, with the name for a named key,
/// or the reason it would stop. For a bound bundle the answer carries the candidates with
/// their live counts and the scheme: a launch picks at random one of the names with the
/// fewest live sessions on this machine. The key itself is never shown and nothing is
/// recorded.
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
        // A bundle has no one source: the launch picks at start (REQ-16).
        Ok(source) => (source, None),
        Err(b) => (None, Some(b)),
    };
    // REQ-9 (SPEC-20261202-key-cli-usability): when the variable is the source, the launcher
    // never reads the vault, so the pick it bypasses is one more read — the same one the
    // launcher's own vault step makes (home(), then read_here_from with the process HOME as
    // the command edge reads it; the library's environment_home reader is crate-private, so
    // the edge reads HOME itself and passes it down, like every `_from` entry point).
    // Nothing stored, a refused read and an unreadable HOME all answer null, and the pick is
    // a source name and a bound name only, never a value.
    let mut without_variable = match source.as_ref() {
        Some(moai_cli::session::KeySource::Env) => {
            let pick = match moai_cli::key_vault::home() {
                Ok(home) => {
                    let process_home = std::env::var_os("HOME").map(std::path::PathBuf::from);
                    moai_cli::key_vault::read_here_from(
                        &home,
                        &args.provider,
                        process_home.as_deref(),
                    )
                    .ok()
                    .flatten()
                }
                Err(_) => None,
            };
            Some(match pick {
                Some((_, scope)) => {
                    let bound = scope.key_name().map(str::to_owned);
                    json!({
                        "source": moai_cli::session::KeySource::Vault(scope).name(),
                        "name": bound,
                    })
                }
                None => serde_json::Value::Null,
            })
        }
        _ => None,
    };
    // The moved-folder warning (REQ-3, REQ-4 of SPEC-20261202-key-cli-usability) rides beside
    // the answer only when the read went through; a stopped read answers its refusal alone.
    let warning = if blocked.is_none() {
        moai_cli::key_vault::moved_folder_warning(&args.provider)
    } else {
        None
    };
    // REQ-16, REQ-17 (SPEC-20261226-glm-key-random-share): a bound bundle shows the
    // candidates with their live counts and the scheme in place of one named source, read
    // without recording anything. A single-name binding keeps today's shape.
    let bundle_display = if blocked.is_none() {
        moai_cli::key_vault::home().ok().and_then(|home| {
            let process_home = std::env::var_os("HOME").map(std::path::PathBuf::from);
            let project = std::env::current_dir()
                .ok()
                .and_then(|dir| {
                    moai_cli::key_vault::project_scope_in_from(
                        &dir,
                        Some(&home),
                        process_home.as_deref(),
                    )
                    .ok()
                })
                .flatten();
            match project {
                Some(moai_cli::key_vault::Scope::Project(folder)) => {
                    moai_cli::key_vault::binding_names(&home, &folder)
                        .ok()
                        .flatten()
                        .filter(|names| names.len() > 1)
                        .and_then(|names| {
                            let items: Vec<&str> = names.iter().map(String::as_str).collect();
                            moai_cli::key_vault::peek_live(&home, &folder, &items).ok()
                        })
                }
                _ => None,
            }
        })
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
    if let Some(peek) = bundle_display {
        answer["candidates"] = peek["candidates"].clone();
        answer["scheme"] = peek["scheme"].clone();
        // Under the variable the bypassed pick of a bundle is no one name either.
        if without_variable.is_some() {
            without_variable = Some(json!({"source": null, "name": null}));
        }
    }
    // Only a bypassed pick or a warning adds its field, so a healthy answer keeps today's
    // shape byte for byte.
    if let Some(pick) = without_variable {
        answer["without_variable"] = pick;
    }
    if let Some(warning) = warning {
        answer["moved_folder_warning"] = json!(warning);
    }
    Ok(answer)
}
