//! What is left of the earlier HOME mover (#2871 U3, removed by SPEC-20261123-home-state-retire,
//! REQ-24 and REQ-25): the ledger registration check [`registration_blocked`], the listing helper
//! [`names_of`], and the install-id alias reader [`committed_aliases`], which answers an empty
//! table. The commands that moved the earlier state folder into `~/.moai` are gone, and the
//! earlier folder is never read here.

use crate::state_root::{classify_home, MOAI_DIR};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The journal `kind` of an install, kept so that a receipt or journal an earlier build wrote
/// under this kind still parses.
pub const KIND: &str = "home-install";

/// The names under `dir`, sorted; `unreadable` counts names that are not UTF-8 and entries the
/// listing could not read. A folder that cannot be listed at all gives nothing here.
pub(crate) fn names_of(dir: &Path) -> (Vec<String>, usize) {
    let mut names = Vec::new();
    let mut unreadable = 0;
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd {
            match e.map(|e| e.file_name().into_string()) {
                Ok(Ok(n)) => names.push(n),
                Ok(Err(_)) | Err(_) => unreadable += 1,
            }
        }
    }
    names.sort();
    (names, unreadable)
}

/// Whether the ledger registration may write into the HOME's `~/.moai`: an `unknown` folder with
/// no finished Go retire on record is refused (SPEC-20261118-home-install-go-retire, REQ-6). The
/// ledger's own `projects` folder does not count: a HOME that holds only its ledgers is the
/// ledger's doing, not an unknown owner's. `Some` is the message.
pub fn registration_blocked(home: &Path) -> Option<String> {
    let c = classify_home(home);
    if c.generation != "unknown" || crate::home_retire::finished_retire(home).is_some() {
        return None;
    }
    let (names, unreadable) = names_of(&home.join(MOAI_DIR));
    let others = names
        .iter()
        .filter(|n| !n.eq_ignore_ascii_case("projects"))
        .count()
        + unreadable;
    (others > 0).then(|| {
        format!(
            "~/.moai holds {others} entries other than the ledger folder but no generation marker \
             and no finished Go retire on record; move the other entries out of ~/.moai (keep \
             `projects`), moving each git worktree under `worktrees/` with `git worktree move` \
             first and never by hand, and run the command again"
        )
    })
}

/// R5 (#2871 U3b): old install id to new install id. The table is intentionally empty
/// (SPEC-20261123-home-state-retire, REQ-25).
///
/// It once came from the `committed` install journals under the earlier state folder, so that a
/// receipt written under an install id from before a version folder moved was found again. The
/// earlier folder is never read any more: this opens no path under `home` at all, and a receipt
/// left under an earlier install id is not inherited. The first `update` of a build at its new
/// place writes a new receipt under its own id. The signature stays so that the callers in
/// `install.rs`, `update.rs` and `update/extra_skill.rs` keep compiling.
pub fn committed_aliases(_home: &Path) -> BTreeMap<String, String> {
    BTreeMap::new()
}

/// The earlier install ids that `new_id` replaced, sorted. Always empty, since
/// [`committed_aliases`] is.
pub fn earlier_ids_of(home: &Path, new_id: &str) -> Vec<String> {
    committed_aliases(home)
        .into_iter()
        .filter(|(_, new)| new == new_id)
        .map(|(old, _)| old)
        .collect()
}
