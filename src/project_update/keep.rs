//! The `keep-project-files` choice of a held generation step: when the generation manifest
//! records a build older than this one, `project-update-plan` offers that choice on the held
//! step and prints this module's argv for it. At this stage the module holds only the
//! operation word and the printed argv.
//!
//! @cc:later the `project-update-keep` command that settles the choice is a later slice; this
//! module carries no operation of its own yet.

use super::PERMISSION_PLACEHOLDER;

/// The subcommand that will record the keep choice.
pub const OPERATION_WORD: &str = "project-update-keep";

/// `moai project-update-keep <project> --permission-reference <permission-reference>`.
pub fn keep_argv(shown: &str) -> Vec<String> {
    [
        "moai",
        OPERATION_WORD,
        shown,
        "--permission-reference",
        PERMISSION_PLACEHOLDER,
    ]
    .map(String::from)
    .to_vec()
}
