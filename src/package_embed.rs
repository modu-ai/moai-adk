//! The package a release carries beside its binary, `skills/moai/**` and `agents/**`, embedded
//! in the binary itself (SPEC-20261207-upgrade-path-v3 REQ-1). `build.rs` writes the table from
//! the source tree, so the bytes here are the bytes of the tree this build was made from.
//! [`crate::self_package`] lays them out when a binary lands without its package.

include!(concat!(env!("OUT_DIR"), "/package_files.rs"));

/// The embedded files: (path from the repository root, such as `skills/moai/SKILL.md` or
/// `agents/impl.md`, bytes).
pub fn files() -> &'static [(&'static str, &'static [u8])] {
    PACKAGE_FILES
}
