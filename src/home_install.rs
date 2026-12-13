//! What is left of the earlier HOME mover (#2871 U3, removed by SPEC-20261123-home-state-retire,
//! REQ-24 and REQ-25): the ledger registration check [`registration_blocked`], the listing helper
//! [`names_of`], and the install-id alias reader [`committed_aliases`], which answers an empty
//! table. The commands that moved the earlier state folder into `~/.moai` are gone, and the
//! earlier folder is never read here. Beside them, the rule that knows a v4 install no one has
//! marked yet ([`unmarked_v4_install`], SPEC-20261213-fresh-home-marker).

use crate::home_layout::{lookup, RustUse};
use crate::state_root::{classify_home, regular_file, MOAI_DIR};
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

/// The first-level names under `~/.moai` that this version writes and the HOME table does not
/// list.
// @cc:careful a new first-level name under `~/.moai` belongs in `home_layout::HOME_TABLE` as
// `Writes`, or here; otherwise a HOME with no marker that holds it is refused again.
const WRITTEN_OFF_TABLE: [&str; 4] = ["archive", "build", "edit-diagnostics", "session-names"];

/// How many foreign names the refusal spells out.
const NAMED_AT_MOST: usize = 8;

/// Whether this version writes `moai/<name>`: a HOME table row it writes, a name of
/// [`WRITTEN_OFF_TABLE`], or Finder's `.DS_Store` file, which is no one's state.
fn written_here(moai: &Path, name: &str) -> bool {
    if name == ".DS_Store" {
        return fs::symlink_metadata(moai.join(name)).is_ok_and(|m| m.is_file());
    }
    lookup(name).is_some_and(|e| e.rust == RustUse::Writes)
        || WRITTEN_OFF_TABLE
            .iter()
            .any(|n| name.eq_ignore_ascii_case(n))
}

/// The first-level names under `~/.moai` that this version does not write, sorted, and how many
/// entries have no readable name. Reads only.
pub(crate) fn foreign_names(home: &Path) -> (Vec<String>, usize) {
    let moai = home.join(MOAI_DIR);
    let (mut names, unreadable) = names_of(&moai);
    names.retain(|n| !written_here(&moai, n));
    (names, unreadable)
}

/// Whether some `versions/<v>/bin/moai` under `moai` is a regular file reached without following
/// a link: what every v4 installer leaves.
fn holds_a_version_binary(moai: &Path) -> bool {
    let binary = format!("moai{}", std::env::consts::EXE_SUFFIX);
    names_of(&moai.join("versions"))
        .0
        .iter()
        .any(|v| regular_file(moai, &["versions", v, "bin", &binary]).is_some())
}

/// A v4 install that no command has marked yet (SPEC-20261213-fresh-home-marker REQ-2): the
/// verdict is `unknown`, every first-level name under `~/.moai` can be read and is one this
/// version writes, and a version binary is there. Reads only.
pub fn unmarked_v4_install(home: &Path) -> bool {
    if classify_home(home).generation != "unknown" {
        return false;
    }
    let (foreign, unreadable) = foreign_names(home);
    foreign.is_empty() && unreadable == 0 && holds_a_version_binary(&home.join(MOAI_DIR))
}

/// `name` as the refusal shows it. The installers cut the message out of JSON text, so a quote, a
/// backslash and a control character, which JSON would escape, read as `?`; so does a backtick,
/// which closes the name.
fn printable(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '"' | '\\' | '`' => '?',
            c if c.is_control() => '?',
            c => c,
        })
        .collect()
}

/// The refusal for a folder that holds entries this version does not write: it names those and
/// only those (REQ-5), so that nothing this version made is moved away.
fn foreign_refusal(foreign: &[String], unreadable: usize) -> String {
    let named: Vec<String> = foreign
        .iter()
        .take(NAMED_AT_MOST)
        .map(|n| format!("`{}`", printable(n)))
        .collect();
    let count = foreign.len() + unreadable;
    let rest = count - named.len();
    let more = if rest > 0 {
        format!(" and {rest} more")
    } else {
        String::new()
    };
    format!(
        "~/.moai holds {count} entries this version does not write: {}{more}. It has no \
         generation marker and no finished Go retire on record; keep what this version made there \
         and move the other entries out of ~/.moai (keep `projects`), moving any git worktree \
         inside them with `git worktree move` first and never by hand, and run the command again",
        named.join(", ")
    )
}

/// Whether the ledger registration may write into the HOME's `~/.moai`: an `unknown` folder with
/// no finished Go retire on record is refused (SPEC-20261118-home-install-go-retire, REQ-6),
/// unless it is a v4 install no command has marked yet ([`unmarked_v4_install`]). The ledger's
/// own `projects` folder does not count: a HOME that holds only its ledgers is the ledger's
/// doing, not an unknown owner's. `Some` is the message.
pub fn registration_blocked(home: &Path) -> Option<String> {
    let c = classify_home(home);
    if c.generation != "unknown"
        || crate::home_retire::finished_retire(home).is_some()
        || unmarked_v4_install(home)
    {
        return None;
    }
    let (foreign, unreadable) = foreign_names(home);
    if !foreign.is_empty() {
        return Some(foreign_refusal(&foreign, unreadable));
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
/// `install.rs` and `update.rs` keep compiling.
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
