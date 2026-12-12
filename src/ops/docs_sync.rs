//! `docs-sync` (SPEC-20261201-docs-harness-v4 REQ-5 to REQ-7): the missing and stale translations
//! of the documentation site and the frame of the READMEs. Reads only; the logic is
//! `moai_cli::docs_sync`.

use std::path::PathBuf;

/// Report missing and stale translations
///
/// English pages are the `.md` and `.mdx` files under `docs-site/src/content/docs` outside the
/// folders `ko`, `ja` and `zh`; a translation has the same path under one of those and records in
/// `source_blob` of its front matter the git blob ID of its English source (CRLF read as LF).
/// Each page is fresh, stale, missing, unstamped or orphaned, or skipped with the reason; links
/// are not followed. `README.md`, `README.ko.md`, `README.ja.md` and `README.zh.md` must have the
/// heading levels of `README.md` and link to each other. The answer is `FAIL` with exit code 1
/// unless every page is fresh and the READMEs have no problem. Writes nothing; a project without
/// the content folder is refused.
#[derive(clap::Args)]
pub struct Args {
    /// The project folder.
    #[arg(long, default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "docs.sync";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    moai_cli::docs_sync::check(&args.project)
}
