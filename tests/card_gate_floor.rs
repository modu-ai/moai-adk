//! SPEC-20261212-card-gate-floor: the card code that decides what may land (the hand-in, the
//! READY check result, the verdict, the review and landing route, the reservation and its fence,
//! the guard on the integration branch) is on the tier 2 floor, file by file. A head that
//! changes one of these files is never read as tier 0 or 1 and never lands on its check result.

use moai_cli::gate::{on_floor, tier_of, FloorClass, FLOOR_CLASSES, TIER2_PREFIXES};
use std::fs;
use std::path::{Path, PathBuf};

/// The nineteen prefixes the SPEC adds (D-2), the class each is on the floor for and one file
/// each covers.
const ADDED: &[(&str, FloorClass, &str)] = &[
    ("src/card/guard", FloorClass::Gates, "src/card/guard.rs"),
    (
        "src/card/guard",
        FloorClass::Gates,
        "src/card/guard/repoint.rs",
    ),
    (
        "src/card/ready_receipt",
        FloorClass::Gates,
        "src/card/ready_receipt.rs",
    ),
    ("src/card/submit", FloorClass::Gates, "src/card/submit.rs"),
    ("src/card/verdict", FloorClass::Gates, "src/card/verdict.rs"),
    ("src/card/roles", FloorClass::Gates, "src/card/roles.rs"),
    (
        "src/card/auditor_candidates",
        FloorClass::Gates,
        "src/card/auditor_candidates.rs",
    ),
    ("src/card/work", FloorClass::Gates, "src/card/work.rs"),
    (
        "src/card/dispatch",
        FloorClass::Gates,
        "src/card/dispatch.rs",
    ),
    ("src/card/finish", FloorClass::Gates, "src/card/finish.rs"),
    ("src/card/drift", FloorClass::Gates, "src/card/drift.rs"),
    (
        "src/card/spec_link",
        FloorClass::Gates,
        "src/card/spec_link.rs",
    ),
    (
        "src/card/ci_check",
        FloorClass::Gates,
        "src/card/ci_check.rs",
    ),
    (
        "src/card/ci_check",
        FloorClass::Gates,
        "src/card/ci_check_os.rs",
    ),
    (
        "src/card/early_reclaim",
        FloorClass::Gates,
        "src/card/early_reclaim.rs",
    ),
    ("src/card/adopt", FloorClass::Gates, "src/card/adopt.rs"),
    ("src/card/repair", FloorClass::Gates, "src/card/repair.rs"),
    (
        "src/card/remote_copy",
        FloorClass::Release,
        "src/card/remote_copy.rs",
    ),
    (
        "src/card/cleanup",
        FloorClass::UserFiles,
        "src/card/cleanup.rs",
    ),
    (
        "src/card/follow",
        FloorClass::UserFiles,
        "src/card/follow.rs",
    ),
    (
        "src/card/rescue",
        FloorClass::UserFiles,
        "src/card/rescue.rs",
    ),
];

/// The floor entries of before this change, each with its class (REQ-6). The entry that names
/// the worktree include file is left out: `tests/worktree_include_guard.rs` lets only its own
/// module spell that name.
const EARLIER: &[(&str, FloorClass)] = &[
    ("src/gate", FloorClass::Gates),
    ("src/test_weakening", FloorClass::Gates),
    ("src/ops/gate", FloorClass::Gates),
    ("src/flow.rs", FloorClass::Gates),
    ("src/card/land", FloorClass::Gates),
    ("src/check_guard", FloorClass::Gates),
    ("src/hook", FloorClass::Secrets),
    ("src/ops/hook", FloorClass::Secrets),
    ("src/go_hooks", FloorClass::Secrets),
    ("src/ops/go_hooks", FloorClass::Secrets),
    (".github/", FloorClass::Release),
    ("tools/local_check.sh", FloorClass::Gates),
    ("install", FloorClass::Release),
    ("scripts/install", FloorClass::Release),
    ("src/install", FloorClass::Release),
    ("src/agent_install", FloorClass::Release),
    ("src/update", FloorClass::Release),
    ("src/self_update", FloorClass::Release),
    ("src/home", FloorClass::State),
    ("src/ops/home", FloorClass::State),
    ("src/ops/agents_home", FloorClass::UserFiles),
    ("src/migrat", FloorClass::UserFiles),
    ("src/go_state", FloorClass::State),
    ("src/go_settings", FloorClass::State),
    ("src/ops/go_settings", FloorClass::State),
    ("src/state_root", FloorClass::State),
    ("src/secret", FloorClass::Secrets),
    ("src/vault", FloorClass::Secrets),
    ("src/keys", FloorClass::Secrets),
    ("src/key_vault", FloorClass::Secrets),
    ("src/redact", FloorClass::Secrets),
    ("src/forge/audit_status", FloorClass::Secrets),
    ("src/forge/transport", FloorClass::Secrets),
    ("src/worktree_include", FloorClass::Secrets),
    (".claude/", FloorClass::Secrets),
    (".codex/", FloorClass::Secrets),
    ("tools/ci_scope.py", FloorClass::Gates),
    ("tools/check_guard.py", FloorClass::Gates),
    ("tools/protected_checks.json", FloorClass::Gates),
    ("tools/repo_scans.json", FloorClass::Gates),
    ("tools/self_check.sh", FloorClass::Gates),
    ("tools/review_checklist.json", FloorClass::Gates),
    ("src/audit_gate.rs", FloorClass::Gates),
    ("src/review_names", FloorClass::Gates),
    ("REVIEW.md", FloorClass::Gates),
    ("agents/audit.md", FloorClass::Gates),
    ("skills/moai/workflows/audit.md", FloorClass::Gates),
    ("AGENTS.md", FloorClass::Gates),
    ("CLAUDE.md", FloorClass::Gates),
];

/// The files under `src/card` that stay off the floor, each with why (D-3): they read, advise,
/// word a message or compose commands whose own gates are on the floor, and decide nothing that
/// may land. A file moves onto the floor by one `FLOOR_CLASSES` entry and the removal of its
/// line here.
const OFF: &[(&str, &str)] = &[
    (
        "src/card/base_failures.rs",
        "reads a log and words a message; decides nothing",
    ),
    (
        "src/card/command.rs",
        "the command line shape; every gate it calls is on the floor",
    ),
    ("src/card/export_db.rs", "read-only export"),
    ("src/card/export_dir.rs", "read-only export"),
    ("src/card/export_format.rs", "read-only export"),
    (
        "src/card/hold_candidates.rs",
        "lists candidates; refuses nothing",
    ),
    ("src/card/inbox.rs", "reads notes for a session"),
    ("src/card/input.rs", "parses command input"),
    ("src/card/mod.rs", "module list"),
    ("src/card/note_terms.rs", "a word list for note text"),
    ("src/card/offer.rs", "words an offer"),
    (
        "src/card/orchestrate.rs",
        "reads the ledger to say what comes next",
    ),
    (
        "src/card/overlap.rs",
        "advice about overlapping scopes; nothing refuses",
    ),
    ("src/card/precheck.rs", "reads the state before a take"),
    ("src/card/query.rs", "read-only queries"),
    (
        "src/card/ready_leftovers.rs",
        "the leftovers line of a hand-back note",
    ),
    (
        "src/card/resume_pick.rs",
        "reads which card a session resumes",
    ),
    ("src/card/similar.rs", "finds similar cards; advice"),
    (
        "src/card/split.rs",
        "composes reclaim, withdraw and finish; their gates stay",
    ),
    ("src/card/stale.rs", "reads staleness"),
    ("src/card/stats.rs", "read-only counts"),
    (
        "src/card/sweep.rs",
        "reads input; the rules are in the ledger",
    ),
    (
        "src/card/take_scope.rs",
        "where a take gets its scope; the fence is the dispatch code",
    ),
    ("src/card/timeline.rs", "read-only timeline"),
    ("src/card/wait.rs", "waits for notes; writes nothing"),
    (
        "src/card/wip_limit.rs",
        "a work cap; loosening it lands nothing",
    ),
];

fn rust_files_under(dir: &Path, out: &mut Vec<String>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|e| e.expect("a directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files_under(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let rel = path.strip_prefix(root).expect("under the manifest dir");
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[test]
fn the_added_card_gate_prefixes_are_on_the_floor_with_their_class() {
    for (prefix, class, file) in ADDED {
        let entries: Vec<_> = FLOOR_CLASSES.iter().filter(|(p, _)| p == prefix).collect();
        assert_eq!(
            entries.len(),
            1,
            "`{prefix}` is named once in FLOOR_CLASSES"
        );
        assert_eq!(entries[0].1, *class, "the class of `{prefix}`");
        assert!(
            TIER2_PREFIXES.contains(prefix),
            "`{prefix}` is a tier 2 prefix"
        );
        assert!(on_floor(file), "`{file}` is on the floor");
        assert_eq!(
            tier_of(Some(0), &[(*file).to_string()]),
            2,
            "a head that changes `{file}` is tier 2 whatever tier it states"
        );
    }
}

#[test]
fn the_floor_keeps_every_earlier_entry_with_its_class() {
    for (prefix, class) in EARLIER {
        let found = FLOOR_CLASSES.iter().find(|(p, _)| p == prefix);
        assert_eq!(
            found.map(|(_, c)| *c),
            Some(*class),
            "the earlier floor entry `{prefix}` is still there with its class"
        );
    }
}

#[test]
fn the_card_files_that_stay_off_the_floor_are_named_with_a_reason() {
    for (file, reason) in OFF {
        assert!(!reason.is_empty(), "`{file}` needs a reason");
        assert!(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(file).is_file(),
            "the off list names `{file}`, which does not exist"
        );
        assert!(
            !on_floor(file),
            "`{file}` is on the off list but also on the floor"
        );
    }
}

#[test]
fn every_src_card_file_is_on_the_floor_or_on_the_named_off_list() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files_under(&root.join("src/card"), &mut files);
    assert!(
        files.len() > 40,
        "the folder walk found the card files: {}",
        files.len()
    );
    let unclassified: Vec<&String> = files
        .iter()
        .filter(|f| !on_floor(f) && !OFF.iter().any(|(off, _)| off == &f.as_str()))
        .collect();
    assert!(
        unclassified.is_empty(),
        "these src/card files are on neither the tier 2 floor nor the off list of this test; read \
         what each one writes, deletes, pushes or lets land and put it on one list: {unclassified:?}"
    );
}
