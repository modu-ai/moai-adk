//! SPEC-20261212-card-gate-floor: the card code that decides what may land (the hand-in, the
//! READY check result, the verdict, the review and landing route, the reservation and its fence,
//! the guard on the integration branch) is on the tier 2 floor, file by file. A head that
//! changes one of these files is never read as tier 0 or 1 and never lands on its check result.
//! The walk over `src/card` that names every file is the unit test `every_src_card_file` of
//! `src/gate.rs`, beside the list of the files that stay off the floor.

use moai_cli::gate::{on_floor, tier_of, FloorClass, FLOOR_CLASSES, TIER2_PREFIXES};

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
