//! SPEC-20261212-ledger-gate-floor: the ledger transactions (reservation fence, take-over, close,
//! landing record, verdict author rules, card state triggers, ledger replacement), the card
//! command, the write-scope predicate and the git core of a landing are on the tier 2 floor. A
//! head that changes one of these files is never read as tier 0 or 1 and never lands on its
//! check result. The wording of each entry is fixed by what the prefix catches: `src/ops/card.rs`
//! and `src/scope.rs` are spelled out so that `src/ops/card_*.rs` and `src/scopes.rs` stay off.

use moai_cli::gate::{on_floor, tier_of, FloorClass, FLOOR_CLASSES, FLOOR_OUTSIDE, TIER2_PREFIXES};

/// The four prefixes the SPEC adds (D-1, D-2), each with the files it must cover.
const ADDED: &[(&str, &[&str])] = &[
    (
        "src/ledger/",
        &[
            "src/ledger/workflow.rs",
            "src/ledger/reservation.rs",
            "src/ledger/schema.rs",
            "src/ledger/recover.rs",
            "src/ledger/cleanup_outbox.rs",
            // The three files that decide nothing ride on the folder entry (D-1).
            "src/ledger/import.rs",
            "src/ledger/summary.rs",
            // A ledger file added later is on the floor without a new entry.
            "src/ledger/a_file_added_later.rs",
        ],
    ),
    ("src/ops/card.rs", &["src/ops/card.rs"]),
    ("src/scope.rs", &["src/scope.rs"]),
    (
        "src/landcore",
        &[
            "src/landcore/mod.rs",
            "src/landcore/run.rs",
            "src/landcore/worktree.rs",
        ],
    ),
];

/// Files next to the new entries that the spelling of D-3 keeps off the floor.
const STAYS_OFF: &[&str] = &[
    "src/ops/card_import_apply.rs",
    "src/ops/card_import_plan.rs",
    "src/ops/card_summary_apply.rs",
    "src/ops/card_summary_plan.rs",
    "src/ops/card_times.rs",
    "src/scopes.rs",
    "src/ledger_recover.rs",
];

/// The nineteen `src/card` entries of the first SPEC, each with its class (REQ-6).
const CARD_ENTRIES: &[(&str, FloorClass)] = &[
    ("src/card/land", FloorClass::Gates),
    ("src/card/guard", FloorClass::Gates),
    ("src/card/ready_receipt", FloorClass::Gates),
    ("src/card/docs_receipt", FloorClass::Gates),
    ("src/card/submit", FloorClass::Gates),
    ("src/card/verdict", FloorClass::Gates),
    ("src/card/roles", FloorClass::Gates),
    ("src/card/auditor_candidates", FloorClass::Gates),
    ("src/card/work", FloorClass::Gates),
    ("src/card/dispatch", FloorClass::Gates),
    ("src/card/finish", FloorClass::Gates),
    ("src/card/drift", FloorClass::Gates),
    ("src/card/spec_link", FloorClass::Gates),
    ("src/card/ci_check", FloorClass::Gates),
    ("src/card/early_reclaim", FloorClass::Gates),
    ("src/card/adopt", FloorClass::Gates),
    ("src/card/repair", FloorClass::Gates),
    ("src/card/remote_copy", FloorClass::Release),
    ("src/card/cleanup", FloorClass::UserFiles),
    ("src/card/follow", FloorClass::UserFiles),
    ("src/card/rescue", FloorClass::UserFiles),
];

#[test]
fn the_added_ledger_gate_prefixes_are_on_the_floor_as_gates() {
    for (prefix, files) in ADDED {
        let entries: Vec<_> = FLOOR_CLASSES.iter().filter(|(p, _)| p == prefix).collect();
        assert_eq!(
            entries.len(),
            1,
            "`{prefix}` is named once in FLOOR_CLASSES"
        );
        assert_eq!(entries[0].1, FloorClass::Gates, "the class of `{prefix}`");
        assert!(
            TIER2_PREFIXES.contains(prefix),
            "`{prefix}` is a tier 2 prefix"
        );
        for file in *files {
            assert!(on_floor(file), "`{file}` is on the floor");
            assert_eq!(
                tier_of(Some(0), &[(*file).to_string()]),
                2,
                "a head that changes `{file}` is tier 2 whatever tier it states"
            );
        }
    }
}

#[test]
fn the_spelling_of_the_entries_keeps_the_neighbours_off_the_floor() {
    for file in STAYS_OFF {
        assert!(!on_floor(file), "`{file}` stays off the floor");
        assert!(
            tier_of(Some(0), &[(*file).to_string()]) < 2,
            "a head that only changes `{file}` keeps the tier it states"
        );
    }
}

#[test]
fn the_floor_keeps_the_card_entries_and_the_outside_list() {
    for (prefix, class) in CARD_ENTRIES {
        let found = FLOOR_CLASSES.iter().find(|(p, _)| p == prefix);
        assert_eq!(
            found.map(|(_, c)| *c),
            Some(*class),
            "the card entry `{prefix}` is still there with its class"
        );
    }
    assert_eq!(
        FLOOR_OUTSIDE,
        &["src/update_tux.rs"],
        "FLOOR_OUTSIDE is not changed here (REQ-7)"
    );
}
