pub mod agent_defs;
pub mod agent_install;
pub mod agents;
pub mod agents_local_merge;
pub mod apply;
pub mod archive;
pub mod atlas_query;
pub mod atlas_tag;
pub mod audit;
pub mod audit_claim;
pub mod audit_clone;
pub mod audit_delta;
pub mod audit_gate;
pub mod audit_prep;
pub mod audit_slot;
pub mod audit_stale;
pub mod banner;
pub mod baseline;
pub mod bin_names;
pub mod branch_gc;
pub mod build_commit;
pub mod build_number;
pub mod bundle;
pub mod card;
pub mod card_times;
pub mod check_affected;
pub mod check_fast;
pub mod check_fix;
pub mod check_flaky;
pub mod check_tree;
pub mod claim;
pub mod claim_cache;
pub mod claim_expired;
pub mod claim_link;
pub mod claim_timeout;
pub mod claim_verify;
pub mod claude;
pub mod claude_settings_merge;
pub mod clone_root;
pub mod close_check;
pub mod code_refs;
pub mod comment_authority;
pub mod context;
pub mod contract;
pub mod decision;
pub mod decision_file;
pub mod decision_log;
pub mod dispatch;
pub mod docs_capture;
pub mod docs_sync;
pub mod edit_diagnostics;
pub mod error_next;
pub mod flake;
pub mod flake_record;
pub mod flow;
pub mod flow_measure;
pub mod forge;
pub mod gate;
pub mod gate_candidate_summary;
pub mod gate_ci_superseded;
pub mod gate_collect;
pub mod gate_loop;
pub mod gate_merge;
pub mod gate_schedule;
pub mod generation;
pub mod git_hooks;
pub mod github_templates;
pub mod glm_settings;
pub mod go_hooks;
pub mod go_residue;
pub mod go_residue_apply;
pub mod go_settings;
pub mod go_settings_clean;
pub mod go_state;
pub mod goal;
pub mod goal_block;
pub mod handoff;
pub mod headless_run;
pub mod headver;
pub mod heavy_slot;
pub mod help;
pub mod home_install;
pub mod home_layout;
pub mod home_retire;
pub mod home_root;
pub mod home_routing;
pub mod home_state;
pub mod home_state_retire;
pub mod home_style;
pub mod home_workdir;
pub mod home_write;
pub mod hook_bash_boundary;
pub mod hook_config;
pub mod hook_engine;
pub mod hook_guards;
pub mod hook_legacy;
pub mod hook_path_boundary;
pub mod hook_write_boundary;
pub mod hooks;
pub mod host_home;
pub mod host_wake;
pub mod hosts;
pub mod hygiene;
pub mod identity;
pub mod index;
pub mod index_records;
pub mod install;
pub mod instruction_text;
pub mod key_prompt;
pub mod key_vault;
pub mod labels_check;
pub(crate) mod landcore;
pub mod lane_duty;
pub mod lane_env;
pub mod lane_handoff;
pub mod lane_idle;
pub mod lane_loop;
pub mod lane_next;
pub mod lane_proposal;
pub mod lane_registry;
pub mod lane_reset;
pub mod lane_state;
pub mod lane_status;
pub mod language;
pub mod launcher_init;
pub mod launcher_terminal;
pub mod layout;
pub mod leader;
pub mod leader_brief;
pub mod leader_pulse;
pub mod leader_round;
pub mod ledger;
pub mod ledger_recover;
pub mod local_build;
pub mod manifest_merge;
pub mod message;
pub mod migrate;
pub mod moai_doctor;
pub mod model_effort_questions;
pub mod model_effort_settings;
pub mod move_journal;
pub mod ontology;
pub mod optimize;
pub mod parity;
pub mod plan;
pub mod pr_link;
pub mod profile;
pub mod progress;
pub mod project_check;
pub mod project_ci;
pub mod project_ci_estimate;
pub mod project_ci_plan;
pub mod project_ci_workflows;
pub mod project_detect;
pub mod project_home;
pub mod project_hosts;
pub mod project_id;
pub mod project_scale;
pub mod project_scale_detect;
pub mod project_skills;
pub mod project_update;
pub mod queue;
pub mod queue_query;
pub mod recovery;
pub mod redact;
pub mod release_audit_summary;
pub mod repo_scans;
pub mod reports_move;
pub mod retired_hosts;
pub mod review;
pub mod review_names;
pub mod run;
pub mod scope;
pub mod scopes;
pub mod search;
pub mod secret_deny;
pub mod self_audit;
pub mod self_update;
pub mod session;
pub mod session_current;
pub mod settings_write;
pub mod shim_check;
pub mod skill_manifest;
pub mod skills_legacy;
pub mod spec;
pub mod spec_close;
pub mod spec_doc;
pub mod spec_links;
pub mod spec_take;
pub mod star_ask;
pub mod startable;
pub mod state_root;
pub mod status_line;
pub mod statusline;
pub mod tdd;
pub mod tidy;
pub mod trailers;
pub mod ui;
pub mod ui_summary;
pub mod ui_text;
pub mod update;
pub mod update_cleanup;
pub mod update_home;
pub mod update_hooks;
pub mod update_keys;
pub mod update_models;
pub mod update_tidy;
pub mod update_tux;
pub mod usage_limit;
pub mod user_assets;
pub mod verify;
pub mod versioning;
pub mod work_flow;
pub mod worktree;
pub mod worktree_cleanup;
pub mod worktree_gc;
pub mod worktree_include;
pub mod worktree_install_plan;
pub mod worktree_move;
pub mod worktree_new;
pub mod worktree_report;
pub mod worktree_slot;
pub use agents::{agents_apply, agents_plan, AgentsPlan, AgentsRequest};
pub use baseline::tree_digest;
pub use profile::{apply, plan, read_profile, DecisionRecord, Delta, Plan, Profile};
pub use session::{launch as session_launch, SessionRequest};

use profile::read;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;
/// The version this binary reports, HeadVer `{head}.{yearweek}.{build}` (card C-67 S1, see
/// [`headver`]): `head` from the tracked `HEADVER` file, the ISO week of the UTC build date, and
/// `MOAI_LOCAL_BUILD` (0 for an unnumbered build). `--version`, the status line and update
/// records show and compare it, and it names the build's `versions/<version>/` folder. Set by
/// `build.rs`.
pub const BUILD_VERSION: &str = env!("MOAI_BUILD_VERSION");
/// What `--version` prints after the command name (#2790 R1): the build version and the
/// generation mark `(rust)`, so `moai --version` tells this build from the Go `moai`
/// (`moai version v3…`). Both binary names print the same line, `moai <ver> (rust)`.
pub const VERSION_SIGNATURE: &str = concat!(env!("MOAI_BUILD_VERSION"), " (rust)");
/// What kind of build this is (`local build 5 (MOAI_LOCAL_BUILD)` or `unnumbered build …`),
/// its UTC build date and ISO week, and the package version: the second line of `--version`,
/// which tells a local build from any other. Set by `build.rs` (card C-67 S1).
pub const BUILD_NOTE: &str = env!("MOAI_BUILD_NOTE");
/// `--version`: [`VERSION_SIGNATURE`], then [`BUILD_NOTE`] on a second line. Readers of the
/// version (`install-inspect`, the status line harness) take the first line only; `-V` prints
/// that line alone.
pub const LONG_VERSION: &str = concat!(
    env!("MOAI_BUILD_VERSION"),
    " (rust)\n",
    env!("MOAI_BUILD_NOTE")
);
/// The one spelling of the project state directory (Issue #2725 S1): `project_state!()` is the
/// directory, `project_state!("sub/path")` a path under it, both `&'static str` so constants
/// and tables can use them. Every project-tree path in `src` goes through this macro or
/// [`PROJECT_STATE_DIR`]; the move to `.moai/` (#2725 S2) then changes one place.
#[macro_export]
macro_rules! project_state {
    () => {
        ".moai"
    };
    ($sub:literal) => {
        concat!(".moai/", $sub)
    };
}
/// Paths that keep their own name when the project state moves (#2725 decisions
/// 6854854683, renamed by SPEC-20261205-plain-state-dir): the clone-shared state under the git
/// common dir (D3, now `moai`), the lane worktrees under the primary checkout (D6) and the
/// earlier project root read as a legacy location (D7).
#[macro_export]
macro_rules! fixed_state {
    () => {
        "moai"
    };
    ($sub:literal) => {
        concat!("moai/", $sub)
    };
}
/// Project state directory of the Rust RC. The Go generation keeps `.moai/`; both coexist
/// untouched until the user performs the final rename in a later step.
pub const PROJECT_STATE_DIR: &str = project_state!();
/// Clone-shared state under the git common dir: claims, goal, sessions, run baselines (#2725 D3).
pub const CLONE_STATE_DIR: &str = fixed_state!();
/// Lane worktrees of the primary checkout, relative to it; they stay here until #2723 (#2725 D6).
pub const WORKTREES_DIR: &str = fixed_state!("worktrees");
pub fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// The first command that resolves a project's state carries the earlier `.moai-cli` folder into
/// `.moai` (SPEC-20261205-plain-state-dir REQ-5..7): every entry moves, an entry that exists on
/// both sides stops the move before anything is overwritten (the already-moved entries go back,
/// the answer names both folders and the way to go on), and once every entry moved and read back
/// equal the emptied earlier folder is removed once. A project without the earlier folder is
/// untouched.
pub fn ensure_project_state(project: &std::path::Path) -> Result<()> {
    use std::path::PathBuf;
    let earlier = project.join(".moai-cli");
    let newer = project.join(".moai");
    let earlier = match std::fs::symlink_metadata(&earlier) {
        Ok(m) if m.is_dir() => earlier,
        Ok(_) => {
            return Err(format!(
                "{} is not a folder; nothing moved",
                earlier.display()
            ))
        }
        Err(_) => return Ok(()),
    };
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let go_on = "run the same command again after sorting the two folders out".to_string();
    let mut move_back = |done: &[(PathBuf, PathBuf)]| {
        for (from, to) in done.iter().rev() {
            let _ = std::fs::rename(to, from);
        }
    };
    let mut stack: Vec<PathBuf> = vec![earlier.clone()];
    while let Some(from) = stack.pop() {
        for entry in std::fs::read_dir(&from)
            .map_err(|e| format!("{} could not be read: {e}", from.display()))?
        {
            let entry = entry.map_err(|e| format!("{e}"))?;
            let source = entry.path();
            let rel = source
                .strip_prefix(&earlier)
                .expect("the walk starts at the earlier folder");
            let target = newer.join(rel);
            let target_exists = std::fs::symlink_metadata(&target).is_ok();
            let source_is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if target_exists && source_is_dir {
                stack.push(source.clone());
                continue;
            }
            if target_exists {
                move_back(&moved);
                return Err(format!(
                    "the move stopped: {} exists in both {} and {} with \
                     different bytes; nothing was overwritten. Sort the two out by hand (keep \
                     the one you want in {}), then {}",
                    rel.display(),
                    earlier.display(),
                    newer.display(),
                    newer.display(),
                    go_on
                ));
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("{} could not be made: {e}", parent.display()))?;
            }
            std::fs::rename(&source, &target).map_err(|e| {
                move_back(&moved);
                format!(
                    "moving {} failed: {e}; the already-moved entries went back to {} and \
                     nothing was overwritten. Sort the two folders out, then {}",
                    rel.display(),
                    earlier.display(),
                    go_on
                )
            })?;
            moved.push((source, target));
        }
    }
    for (_, target) in &moved {
        if std::fs::symlink_metadata(target).is_err() {
            move_back(&moved);
            return Err(format!(
                "the moved {} could not be read back; everything went back",
                target.display()
            ));
        }
    }
    std::fs::remove_dir_all(&earlier).map_err(|e| {
        move_back(&moved);
        format!(
            "the emptied {earlier:?} could not be removed: {e}; everything went back and the \
             data is safe in the earlier folder"
        )
    })
}

/// Credential-shaped substrings of the conservative profile filter, lower-cased. Shared with
/// the common redaction module (`crate::redact`, 03-B #1996) so both refuse the same shapes;
/// this is not a general secret detector.
pub(crate) const SECRET_SHAPES: [&str; 7] = [
    "sk-",
    "ghp_",
    "github_pat_",
    "-----begin",
    "password=",
    "token=",
    "api_key=",
];

/// True when `s` carries one of [`SECRET_SHAPES`], compared lower-case. `sk-` counts only at the
/// start of a word — first in `s`, or after a character that is not an ASCII letter or digit —
/// so ordinary words such as `task-based`, `risk-free` or `desk-top` are not refused (card
/// C-90); every other shape counts anywhere. `spec::check_text` used this `sk-` rule first
/// (#2001 r26); profile text, scope paths and spec text share it — text a person writes, where a
/// false refusal is the cost. Logs and receipts (`redact::contains_secret_shape`, install
/// receipts) keep counting `sk-` anywhere (C-90 audit B1, N2).
pub(crate) fn secret_shaped(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    SECRET_SHAPES.iter().any(|shape| match *shape {
        "sk-" => lower.match_indices(shape).any(|(i, _)| {
            lower[..i]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_ascii_alphanumeric())
        }),
        _ => lower.contains(shape),
    })
}
// Digest v1: sorted UTF-8 relative file paths and bytes, each framed by a u64 big-endian length.
// Symlinks and special files are rejected. This is content integrity, not publisher trust.
pub fn package_digest(root: &Path) -> Result<String> {
    if fs::symlink_metadata(root)
        .map_err(|_| "package unavailable")?
        .file_type()
        .is_symlink()
    {
        return Err("package symlink refused".into());
    }
    fn walk(
        root: &Path,
        dir: &Path,
        files: &mut Vec<PathBuf>,
        depth: usize,
        entries: &mut usize,
    ) -> Result<()> {
        if depth > 32 {
            return Err("package nesting limit exceeded".into());
        }
        for entry in fs::read_dir(dir).map_err(|_| "package directory unavailable")? {
            *entries += 1;
            if *entries > 8192 {
                return Err("package entry limit exceeded".into());
            }
            let path = entry.map_err(|_| "package entry unavailable")?.path();
            let m = fs::symlink_metadata(&path).map_err(|_| "package metadata unavailable")?;
            if m.file_type().is_symlink() {
                return Err("package symlink refused".into());
            }
            if m.is_dir() {
                walk(root, &path, files, depth + 1, entries)?;
            } else if m.is_file() {
                files.push(
                    path.strip_prefix(root)
                        .map_err(|_| "package path invalid")?
                        .into(),
                );
            } else {
                return Err("package special file refused".into());
            }
            if files.len() > 4096 {
                return Err("package too large".into());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(root, root, &mut files, 0, &mut 0)?;
    files.sort();
    if !files.contains(&PathBuf::from("SKILL.md")) {
        return Err("package SKILL.md missing".into());
    }
    let mut h = Sha256::new();
    h.update(b"moai-package-tree-v1\0");
    let mut total = 0;
    for rel in files {
        let raw = rel.to_str().ok_or("non UTF-8 package path")?;
        if raw.contains('\\') {
            return Err("nonportable package path".into());
        }
        let name = raw.replace('\\', "/");
        let bytes = read(&root.join(&rel))?.ok_or("package file disappeared")?;
        total += bytes.len();
        if total > 16 * 1024 * 1024 {
            return Err("package too large".into());
        }
        h.update((name.len() as u64).to_be_bytes());
        h.update(name.as_bytes());
        h.update((bytes.len() as u64).to_be_bytes());
        h.update(bytes);
    }
    Ok(format!("sha256:{:x}", h.finalize()))
}

pub fn resolve(root: &Path, repo: Option<&Path>, user: Option<&Path>) -> Result<Value> {
    let (profile, _) = read_profile(root)?;
    let (source, path) = if profile.package_pin.is_some() {
        (
            "repo_pin",
            repo.ok_or("explicit pin requires repository package; fallback forbidden")?,
        )
    } else {
        ("user", user.ok_or("user package required without pin")?)
    };
    let actual = package_digest(path)?;
    if profile
        .package_pin
        .as_ref()
        .is_some_and(|pin| pin != &actual)
    {
        return Err("pinned package digest mismatch; fallback forbidden".into());
    }
    Ok(
        json!({"source":source,"digest":actual,"digest_algorithm":"moai-package-tree-v1","host_loaded":false,"publisher_trust":"not_verified"}),
    )
}

#[cfg(test)]
mod state_dir_tests {
    /// Code lines outside this file that spell a `.moai-cli` path as a string literal.
    /// Comments are skipped; a literal counts when it is `".moai-cli"` or starts with
    /// `".moai-cli/` (`.moai-cli-synthetic-home` is another name).
    fn spelled_outside_lib(text: &str) -> Vec<String> {
        text.lines()
            .filter(|l| {
                let t = l.trim_start();
                !(t.starts_with("//") || t.starts_with('*') || t.starts_with("/*"))
            })
            .filter(|l| l.contains("\".moai-cli\"") || l.contains("\".moai-cli/"))
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn project_state_dir_is_spelled_once() {
        // #2725 S1: every `.moai-cli` path in src goes through `project_state!`, `fixed_state!`
        // or the constants built from them; only src/lib.rs spells the name.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let lib = root.join("lib.rs");
        let mut stack = vec![root.clone()];
        let mut found = Vec::new();
        let mut files = 0;
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") && path != lib {
                    // Deliberate spellings of the earlier folder (SPEC-20261205-plain-state-dir):
                    // the migration tests (their subject is the move), the HOME-side mover (it
                    // names the folder it archives) and the unit-test fixtures that create the
                    // earlier folder by name to show nothing is written in it.
                    let rel = path
                        .strip_prefix(&root)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    let deliberate = matches!(
                        rel.as_str(),
                        "path_root_direct_sites.rs"
                            | "home_state_retire.rs"
                            | "state_root.rs"
                            | "apply.rs"
                            | "star_ask.rs"
                            | "home_root.rs"
                            | "project_home.rs"
                            | "usage_limit.rs"
                            | "statusline/state.rs"
                            | "card/early_reclaim.rs"
                    );
                    files += 1;
                    if deliberate {
                        continue;
                    }
                    let text = std::fs::read_to_string(&path).unwrap();
                    for line in spelled_outside_lib(&text) {
                        found.push(format!("{}: {}", path.display(), line.trim()));
                    }
                }
            }
        }
        assert!(files > 100, "the walk saw {files} files; src moved?");
        assert!(
            found.is_empty(),
            "spell these through project_state!/fixed_state!:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn the_spelling_check_sees_literals_and_skips_comments() {
        let cases = [
            ("let p = root.join(\".moai-cli\");", 1),
            ("const M: &str = \".moai-cli/manifests/x.json\";", 1),
            ("    // the old \".moai-cli/receipts\" folder", 0),
            ("/// see `.moai-cli/receipts`", 0),
            (" * \".moai-cli/x\"", 0),
            ("const S: &str = \".moai-cli-synthetic-home\";", 0),
            ("format!(\"{}/x\", crate::PROJECT_STATE_DIR)", 0),
        ];
        for (line, want) in cases {
            assert_eq!(spelled_outside_lib(line).len(), want, "{line}");
        }
        assert_eq!(
            crate::project_state!("manifests/a.json"),
            ".moai/manifests/a.json"
        );
        assert_eq!(crate::PROJECT_STATE_DIR, ".moai");
        assert_eq!(crate::CLONE_STATE_DIR, "moai");
        assert_eq!(crate::WORKTREES_DIR, "moai/worktrees");
    }

    /// Production lines (before the file's first test module) that name the earlier project
    /// root directly instead of asking `state_root`.
    fn earlier_root_uses(text: &str) -> usize {
        text.lines()
            .take_while(|l| !l.starts_with("#[cfg(test)]") && !l.starts_with("#[cfg(all(test"))
            .filter(|l| {
                let t = l.trim_start();
                !(t.starts_with("//") || t.starts_with('*'))
            })
            .filter(|l| l.contains("PROJECT_STATE_DIR") || l.contains("project_state!"))
            .count()
    }

    #[test]
    fn project_state_paths_are_resolved_per_project() {
        // #2725 S2b: production code asks `state_root::{dir, path, rel}` for the project's
        // state folder. These files keep the earlier root on purpose, each for its reason.
        let allowed: &[(&str, usize, &str)] = &[
            (
                "apply.rs",
                1,
                "the earlier receipt store stays out of recovery too",
            ),
            (
                "check_tree.rs",
                1,
                "the check looks at both MoAI folders by name, the earlier one included: a tracked earlier folder is what it warns about (#3009 S3a)",
            ),
            (
                "forge/report.rs",
                1,
                "`render` without a project keeps the earlier spelling",
            ),
            (
                "migrate.rs",
                2,
                "HOME migration rehearsal targets (#2459 HOLD)",
            ),
            (
                "scope.rs",
                1,
                "the shared-interface glob (REQ-06C-06, pinned by worktree_cli)",
            ),
        ];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![root.clone()];
        let mut found = std::collections::BTreeMap::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let rel = path
                        .strip_prefix(&root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    if rel == "lib.rs" || rel == "state_root.rs" {
                        continue;
                    }
                    let n = earlier_root_uses(&std::fs::read_to_string(&path).unwrap());
                    if n > 0 {
                        found.insert(rel, n);
                    }
                }
            }
        }
        let want: std::collections::BTreeMap<String, usize> = allowed
            .iter()
            .map(|(f, n, _)| (f.to_string(), *n))
            .collect();
        assert_eq!(
            found, want,
            "ask crate::state_root::{{dir, path, rel}} instead"
        );
    }
}
