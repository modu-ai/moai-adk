//! `docs-stamp` (SPEC-20261201-docs-harness-v4 REQ-8, REQ-9): records in one translated page the
//! blob ID of the English source it was made from. Writes that page only; the logic is
//! `moai_cli::docs_sync`.

use std::path::PathBuf;

/// Record the English source a translation was made from
///
/// PAGE is a translation: a `.md` or `.mdx` file under `docs-site/src/content/docs/ko`, `ja` or
/// `zh`. Its English source has the same path without the language folder. The command writes the
/// git blob ID of that source (CRLF read as LF) into the `source_blob` line of the page's front
/// matter and changes no other byte; a page that records it already is not written. Run it after
/// the translation matches the source: `docs-sync` then reads the page as fresh. A link, a page
/// without front matter, one without an English source and a path that is not a translation are
/// refused with exit code 1, and nothing is written.
#[derive(clap::Args)]
pub struct Args {
    /// The translated page, relative to the project folder.
    page: PathBuf,
    /// The project folder.
    #[arg(long, default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "docs.stamp";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    moai_cli::docs_sync::stamp(&args.project, &args.page)
}
