//! The profile side of the project check contract
//! (SPEC-20261231-project-check-contract REQ-1, AC-1): the `structure` key and the contract
//! fields of a declared check round-trip, and every malformed value is refused by the name of
//! its field. The profile is read in a temporary folder; nothing runs.

use moai_cli::profile::read_profile;
use serde_json::{json, Value};
use std::fs;
use tempfile::TempDir;

fn structure() -> Value {
    json!({
        "layout": "monorepo",
        "packages": [
            {"id": "web", "path": "apps/web", "kind": "app", "languages": ["typescript"],
             "manager": "pnpm", "depends_on": ["ui"], "also_reads": ["contracts/api.json"],
             "artifacts": ["apps/web/dist"], "deploy": "web-prod"},
            {"id": "ui", "path": "packages/ui", "kind": "package", "languages": ["typescript"],
             "manager": "pnpm", "depends_on": []}
        ],
        "shared": ["pnpm-lock.yaml", "package.json"],
        "no_effect": ["docs/**", "*.md"],
        "tools": [{"id": "node", "version": "node --version"}]
    })
}

fn checks() -> Value {
    json!([
        {"id": "unit", "command": "pnpm test", "each": "package", "stage": "change",
         "quick": "pnpm vitest run --changed"},
        {"id": "e2e", "command": "pnpm e2e", "inputs": ["web"], "stage": "landing"},
        {"id": "audit", "command": "pnpm audit", "stage": "release", "evidence": "never"},
        {"id": "load", "command": "pnpm load", "stage": "full"}
    ])
}

fn profile(structure: Option<&Value>, checks: &Value) -> Value {
    let mut value = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small tool",
        "tools": ["Node"], "development_methods": ["TDD"], "hosts": ["claude"],
        "checks": checks
    });
    if let Some(structure) = structure {
        value["structure"] = structure.clone();
    }
    value
}

/// What reading `value` as the profile of a fresh folder answers, as JSON again.
fn read(value: &Value) -> Result<Value, String> {
    let root = TempDir::new().unwrap();
    let path = root
        .path()
        .join(moai_cli::state_root::rel(root.path(), "project.yaml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    let (profile, _) = read_profile(root.path()).map_err(|e| e.to_string())?;
    Ok(serde_json::to_value(profile).unwrap())
}

#[test]
fn a_profile_with_every_contract_field_round_trips() {
    let read = read(&profile(Some(&structure()), &checks())).unwrap();
    assert_eq!(read["checks"], checks());
    let mut expected = structure();
    // An empty list is left out when the profile is written again.
    expected["packages"][1]
        .as_object_mut()
        .unwrap()
        .remove("depends_on");
    assert_eq!(read["structure"], expected);
}

#[test]
fn a_root_package_is_declared_with_a_dot() {
    let mut s = structure();
    s["packages"][0]["path"] = json!(".");
    let read = read(&profile(Some(&s), &checks())).unwrap();
    assert_eq!(read["structure"]["packages"][0]["path"], ".");
}

/// Each case changes one value of the full profile; the refusal names that field.
#[test]
fn each_malformed_field_is_refused_by_its_name() {
    type Change = (&'static str, fn(&mut Value, &mut Value));
    let cases: &[Change] = &[
        ("structure", |s, _| s["surprise"] = json!(1)),
        ("structure.layout", |s, _| s["layout"] = json!("pile")),
        ("structure.packages", |s, _| {
            s["packages"][0]["surprise"] = json!(1)
        }),
        ("structure.packages.id", |s, _| {
            s["packages"][0]["id"] = json!("Web App")
        }),
        ("structure.packages.id", |s, _| {
            s["packages"][1]["id"] = json!("web")
        }),
        ("structure.packages.path", |s, _| {
            s["packages"][0]["path"] = json!("../web")
        }),
        ("structure.packages.path", |s, _| {
            s["packages"][0]["path"] = json!("/srv/web")
        }),
        ("structure.packages.path", |s, _| {
            s["packages"][0]["path"] = json!("apps/*")
        }),
        ("structure.packages", |s, _| {
            let one = s["packages"][1].clone();
            s["packages"] = (0..257)
                .map(|n| {
                    let mut p = one.clone();
                    p["id"] = json!(format!("p{n}"));
                    p
                })
                .collect();
        }),
        ("structure.shared", |s, _| {
            s["shared"] = json!(["a".repeat(513)])
        }),
        ("structure.packages.kind", |s, _| {
            s["packages"][0]["kind"] = json!("lib")
        }),
        ("structure.packages.languages", |s, _| {
            s["packages"][0]["languages"] = json!([1])
        }),
        ("structure.packages.manager", |s, _| {
            s["packages"][0]["manager"] = json!("p npm")
        }),
        ("structure.packages.depends_on", |s, _| {
            s["packages"][0]["depends_on"] = json!(["api"])
        }),
        ("structure.packages.depends_on", |s, _| {
            s["packages"][1]["depends_on"] = json!(["web"])
        }),
        ("structure.packages.depends_on", |s, _| {
            s["packages"][0]["depends_on"] = json!(["web"])
        }),
        ("structure.packages.also_reads", |s, _| {
            s["packages"][0]["also_reads"] = json!(["../a"])
        }),
        ("structure.packages.artifacts", |s, _| {
            s["packages"][0]["artifacts"] = json!(["/abs"])
        }),
        ("structure.packages.deploy", |s, _| {
            s["packages"][0]["deploy"] = json!("Web Prod")
        }),
        ("structure.shared", |s, _| s["shared"] = json!(["../lock"])),
        ("structure.no_effect", |s, _| {
            s["no_effect"] = json!(["/docs"])
        }),
        ("structure.tools.id", |s, _| {
            s["tools"] = json!([{"id": "No de", "version": "node -v"}])
        }),
        (
            "structure.tools.id",
            |s, _| {
                s["tools"] = json!([{"id": "node", "version": "a"}, {"id": "node", "version": "b"}])
            },
        ),
        ("structure.tools.version", |s, _| {
            s["tools"][0]["version"] = json!("node\n-v")
        }),
        ("checks.each", |_, c| c[0]["each"] = json!("file")),
        ("checks.inputs", |_, c| c[1]["inputs"] = json!(["../web"])),
        ("checks.inputs", |_, c| c[1]["inputs"] = json!([])),
        ("checks.stage", |_, c| c[1]["stage"] = json!("later")),
        ("checks.evidence", |_, c| c[2]["evidence"] = json!("always")),
        ("checks.quick", |_, c| c[0]["quick"] = json!("")),
        // Names no declared package, so it spreads to none.
        ("checks.each", |_, c| {
            c[0]["inputs"] = json!(["scripts/lint.sh"])
        }),
    ];
    let mut wrong = Vec::new();
    for (field, change) in cases {
        let (mut s, mut c) = (structure(), checks());
        change(&mut s, &mut c);
        let answer = read(&profile(Some(&s), &c));
        let named = format!("profile field {field};");
        if !answer.as_ref().err().is_some_and(|e| e.contains(&named)) {
            wrong.push(format!("{field}: {s} {c} -> {:?}", answer.err()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_each_package_check_without_a_structure_is_refused() {
    let error = read(&profile(None, &checks())).unwrap_err();
    assert!(error.contains("profile field checks.each;"), "{error}");
}

#[test]
fn a_profile_without_the_contract_reads_as_before() {
    let plain = json!([{"id": "test", "command": "cargo test"}]);
    let read = read(&profile(None, &plain)).unwrap();
    assert_eq!(read["checks"], plain);
    assert!(read.get("structure").is_none(), "{read}");
}
