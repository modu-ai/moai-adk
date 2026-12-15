//! SPEC-20261215-check-selection-floor: the files that decide what `check affected` runs and how
//! it judges are on the tier 2 floor, so a head that narrows the check or softens its result is
//! never read as tier 0 or 1.

use moai_cli::gate::{on_floor, tier_of, FloorClass, FLOOR_CLASSES, TIER2_PREFIXES};

/// The six prefixes the SPEC adds (D-1), each with the files it must cover.
const ADDED: &[(&str, &[&str])] = &[
    (
        "src/check_affected",
        &[
            "src/check_affected.rs",
            "src/check_affected/site.rs",
            "src/check_affected/tmp.rs",
            "src/check_affected/windows.rs",
        ],
    ),
    ("src/check_flaky", &["src/check_flaky.rs"]),
    ("src/check_fast", &["src/check_fast.rs"]),
    ("src/repo_scans", &["src/repo_scans.rs"]),
    ("src/ops/check.rs", &["src/ops/check.rs"]),
    (".config/nextest.toml", &[".config/nextest.toml"]),
];

/// Neighbours the SPEC leaves off the floor (D-2).
const STAYS_OFF: &[&str] = &[
    "src/check_fix.rs",
    "src/check_tree.rs",
    "src/ops/check_tree.rs",
    "tests/areas.toml",
];

#[test]
fn the_check_selection_files_are_on_the_floor_as_gates() {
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
fn the_neighbours_that_change_no_verdict_stay_off_the_floor() {
    for file in STAYS_OFF {
        assert!(!on_floor(file), "`{file}` stays off the floor");
    }
}
