//! `key-remove` (#2393): removes a provider's vault entry; without `--yes` a preview, and on a
//! terminal one question (#2806). Moved out of `src/main.rs` unchanged (#2834 R3).

use std::io::IsTerminal as _;

/// Remove a provider key from the vault
///
/// Remove a provider's key from the vault (#2393): the current project's entry, the shared
/// one with `--shared`, or the named glm key of `--name`. Without `--yes` it only reports
/// what would be removed. For a named key it also lists the projects bound to the name;
/// their bindings stay. The machine key and any legacy key file are never touched.
///
/// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project, then
/// the project's entry, then the shared one.
#[derive(clap::Args)]
pub struct Args {
    provider: String,
    #[arg(long)]
    yes: bool,
    /// The key every project uses (`~/.moai/vault/_shared/`).
    #[arg(long)]
    shared: bool,
    /// The named glm key to remove. A project bound to it stops until it gets another key.
    /// Pick order: the ANTHROPIC_AUTH_TOKEN variable, then the name bound to this project,
    /// then the project's entry, then the shared one.
    #[arg(long, value_name = "NAME", conflicts_with = "shared")]
    name: Option<String>,
}

pub const OPERATION: &str = "key.remove";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let provider = args.provider;
    let scope = moai_cli::key_vault::command_scope(&provider, args.name.as_deref(), args.shared)?;
    let home = moai_cli::key_vault::home()?;
    // The write check stands before each removal and not first: the preview below writes nothing
    // and answers on every HOME.
    if args.yes {
        moai_cli::home_write::check(&home)?;
        return moai_cli::key_vault::remove(&home, &scope, &provider, true);
    }
    // Without `--yes`: the preview removes nothing. On a terminal (stdin and stderr)
    // with an entry to delete, ask once (#2806, design #2799 D2 §7); elsewhere the
    // preview with its `next:` hint is the answer, byte for byte as before.
    let preview = moai_cli::key_vault::remove(&home, &scope, &provider, false)?;
    let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    if !(terminal && preview["exists"] == serde_json::json!(true)) {
        // The question decline (an entry to delete, no terminal to ask on): the session hint,
        // then the preview with its `next:` hint as before. A missing entry skipped nothing.
        if !terminal && preview["exists"] == serde_json::json!(true) {
            moai_cli::progress::declined_question_hint("the key removal confirmation");
        }
        return Ok(preview);
    }
    use moai_cli::ui_text::Msg;
    // For a named key: the projects bound to it, which the question names before it is answered.
    let bound = preview["bound_projects"]
        .as_array()
        .map(|folders| {
            let folders: Vec<&str> = folders.iter().filter_map(|f| f.as_str()).collect();
            folders.join(", ")
        })
        .filter(|folders| !folders.is_empty());
    let what = |p: &moai_cli::ui::Painter| {
        let mut question = format!(
            "{}\n  {}\n",
            p.text(Msg::KeyRemoveDeletes),
            p.fill(
                Msg::KeyRemoveWhich,
                &[
                    ("provider", provider.as_str()),
                    ("scope", preview["scope"].as_str().unwrap_or("?")),
                    ("path", preview["path"].as_str().unwrap_or("?")),
                ],
            )
        );
        if let Some(folders) = &bound {
            let line = p.fill(Msg::KeyRemoveBound, &[("projects", folders.as_str())]);
            question.push_str(&format!("  {line}\n"));
        }
        question
    };
    if moai_cli::progress::ask_terminal(what, Msg::RemoveIt)? {
        moai_cli::home_write::check(&home)?;
        moai_cli::key_vault::remove(&home, &scope, &provider, true)
    } else {
        let lang = moai_cli::ui::ui_lang(moai_cli::ui::Stream::Stderr);
        eprintln!(
            "{}: {}",
            moai_cli::ui::Token::Info.word_in(lang),
            moai_cli::ui_text::text(Msg::RemoveWithYes, lang)
        );
        Ok(preview)
    }
}
