//! `agents-merge-revert` (#2936 R10): undo one `agents-merge-apply`. The logic is
//! `moai_cli::agents_local_merge`.

use std::path::PathBuf;

/// Undo an AGENTS.local.md merge
///
/// Undo one `agents-merge-apply` (#2936 R10) while `CLAUDE.local.md` still holds the bytes the
/// apply wrote: it gets its earlier bytes back, or is removed when the apply created it. The
/// `.gitignore` line the apply added is taken back too, unless that file changed since (it is then
/// kept as it is). The source file and its backup are not touched. A receipt of an earlier
/// generation, which wrote into `AGENTS.md`, still restores `AGENTS.md`.
///
/// A receipt `agents-pick-…` of `agents-merge-apply --pick` is undone part by part in the reverse
/// order of the apply: the import lines a `move` removed, the personal text and its `.gitignore`
/// line, the text of `AGENTS.md`, then the managed block, each where the pick wrote it; a
/// `remove-originals` receipt writes each deleted original back with its bytes and mode. A file
/// that changed after the apply, or that exists again at the path of a deleted original, is named
/// under `kept` and left as it is; the other files still go back.
///
/// The revert of a `move` that removed import lines is refused, writing nothing, while an original
/// that a restored line would import is missing; the refusal names the removal receipt to revert
/// first when there is one.
#[derive(clap::Args)]
pub struct Args {
    /// The receipt id the apply printed (`agents-local-merge-…` or `agents-pick-…`).
    #[arg(long)]
    receipt: String,
    /// The caller's reference for the user's approval.
    #[arg(long)]
    permission_reference: String,
    /// Confirm a write of HOME files. It takes the token of the blocked answer, and is passed
    /// only after the listed files were shown to the user.
    #[arg(long, value_name = "TOKEN")]
    confirm_home: Option<String>,
    /// The project (default: the current folder).
    #[arg(default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "agents_merge.revert";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let ask = moai_cli::apply::HomeAsk::Ask(args.confirm_home.as_deref());
    if args
        .receipt
        .starts_with(moai_cli::agents_local_merge::picks::RECEIPT_PREFIX)
    {
        return moai_cli::agents_local_merge::picks::revert_asking(
            &args.project,
            &args.receipt,
            &args.permission_reference,
            ask,
        );
    }
    moai_cli::agents_local_merge::revert_asking(
        &args.project,
        &args.receipt,
        &args.permission_reference,
        ask,
    )
}
