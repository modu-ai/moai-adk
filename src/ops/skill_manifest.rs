//! `skill-manifest` (SPEC-20261129-skill-manifest-command): the check and the rewrite of the
//! skill source manifest. The logic is `moai_cli::skill_manifest`.

use std::path::PathBuf;

/// Check or rewrite the skill package's source manifest
///
/// `skills/moai/references/source-manifest.json` pairs every file under `skills/moai/` with its
/// sha256 and a hand-written `origin`. `check` answers whether the manifest is the text `write`
/// would produce; `write` produces it: every sha256 recomputed from the file on disk, `files` in
/// sorted key order, the entry of a file that is gone dropped, every other key in place.
///
/// While a merge left the manifest unmerged or with conflict markers, both read the two sides and
/// join them three-way. While the git index holds the manifest unmerged, its versions are read
/// and the file's own text is not, so a hand edit counts only after `git add`.
///
/// A choice a person makes is never made: an `origin` that differs between the sides, a file with
/// no entry, a key written twice, conflict markers left in a skill file, a link or a file that is
/// not a regular file is an error that names it, and nothing is written.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Reads only. Answer whether the manifest matches the package files
    ///
    /// Reads only: the package files, the manifest and, in a merge, the git index. `result` is
    /// `PASS` or `FAIL` with the files whose sha256 `changed` and the entries to be `dropped`;
    /// `FAIL` exits 1.
    Check {
        /// The repository root (default: the current folder).
        #[arg(long, default_value = ".")]
        dir: PathBuf,
    },
    /// Writes files. Recompute the manifest hashes and sort its entries
    ///
    /// Writes files: the manifest only, replaced in one rename that keeps its mode, and only
    /// when its text changes (`written`).
    Write {
        /// The repository root (default: the current folder).
        #[arg(long, default_value = ".")]
        dir: PathBuf,
    },
}

pub const OPERATION: &str = "skill.manifest";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    match args.action {
        Action::Check { dir } => moai_cli::skill_manifest::check(&dir),
        Action::Write { dir } => moai_cli::skill_manifest::write(&dir),
    }
}
