//! SPEC-20261122-bin-test-false: the unit tests of `src/main.rs` are built and run once.
//! Since SPEC-20261129-retire-moai-cli-name the one binary is `moai`, built from `src/main.rs`,
//! so that one target must stay a test target. A second target that loads `main.rs` would build
//! and run the same tests again; `test = false` on the one target would leave them unrun.

use std::fs;
use toml_edit::DocumentMut;

fn bin_tables() -> Vec<(String, Option<String>, Option<bool>)> {
    let text = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
        .expect("Cargo.toml reads");
    let doc: DocumentMut = text.parse().expect("Cargo.toml parses");
    doc["bin"]
        .as_array_of_tables()
        .expect("Cargo.toml has [[bin]] tables")
        .iter()
        .map(|t| {
            let name = t["name"].as_str().expect("a [[bin]] name").to_string();
            let path = t
                .get("path")
                .map(|v| v.as_str().expect("path is a string").to_string());
            let test = t
                .get("test")
                .map(|v| v.as_bool().expect("test is a boolean"));
            (name, path, test)
        })
        .collect()
}

#[test]
fn the_one_moai_binary_runs_the_main_rs_tests_once() {
    let bins = bin_tables();
    let [(name, path, test)] = bins.as_slice() else {
        panic!("exactly one [[bin]] must build the main.rs tests: {bins:?}");
    };
    assert_eq!(name, "moai");
    assert_eq!(path.as_deref(), Some("src/main.rs"));
    assert_ne!(
        *test,
        Some(false),
        "[[bin]] moai must stay a test target: it runs the main.rs tests"
    );
}
