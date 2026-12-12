//! `project-detect` for the `/moai project` route (Issue #2496; user decisions 16 = B and 17 =
//! all three, #1975 comment 6815357071), through the binary in temporary folders only:
//! new/existing detection (AC-2), LSP·MCP·DB facts recorded in `project.yaml` with no MCP
//! configuration created and no secret leaked (AC-3), and `index-build` suggested but not run
//! (AC-4).

mod common;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;
const PROFILE: &str = ".moai-cli/project.yaml";
const TOKEN: &str = "fixture-token-value-not-real-7f3a";

fn run(args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(EXE)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    match pipe.write_all(stdin) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("stdin write failed: {e}"),
    }
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn ok(out: &Output) -> Value {
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn p(root: &TempDir) -> &str {
    root.path().to_str().unwrap()
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn detect(root: &TempDir) -> Value {
    ok(&run(&["project-detect", p(root)], b""))
}

/// Every path below `root` with its bytes, so a test can show nothing was created or changed.
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            // Spelled with `/` on every platform: the callers match `/` prefixes and keys.
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .display()
                .to_string()
                .replace('\\', "/");
            let kind = fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_dir() {
                out.insert(format!("{rel}/"), Vec::new());
                walk(&path, base, out);
            } else if kind.is_file() {
                out.insert(rel, fs::read(&path).unwrap());
            } else {
                out.insert(format!("{rel}@"), Vec::new());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn with_profile() -> TempDir {
    let root = TempDir::new().unwrap();
    let profile = json!({"schema_version":2,"project_id":"demo","purpose":"Build a small editor","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude"]});
    let mut bytes = serde_json::to_vec_pretty(&profile).unwrap();
    bytes.push(b'\n');
    write(root.path(), PROFILE, std::str::from_utf8(&bytes).unwrap());
    root
}

fn plan_apply(root: &TempDir, profile: &Value) -> Value {
    let plan = ok(&run(
        &["project-plan", p(root)],
        profile.to_string().as_bytes(),
    ));
    ok(&run(
        &[
            "project-apply",
            p(root),
            "--plan-digest",
            plan["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        plan.to_string().as_bytes(),
    ));
    plan
}

/// AC-2: an empty folder and a folder a first launch initialized (#2481) are new; a manifest
/// or a code file makes a folder existing, with the language and its language server.
#[test]
fn new_and_existing_folders_are_told_apart() {
    let empty = TempDir::new().unwrap();
    let d = detect(&empty)["detected"].clone();
    assert_eq!(d["project_kind"], "new");
    assert_eq!(d["languages"], json!([]));

    let initialized = with_profile();
    fs::create_dir(initialized.path().join(".git")).unwrap();
    write(initialized.path(), "AGENTS.md", "# demo\n");
    write(
        initialized.path(),
        ".moai-cli/workflows/moai/read.md",
        "# READ\n",
    );
    write(
        initialized.path(),
        "target/debug/build.rs",
        "fn main() {}\n",
    );
    assert_eq!(detect(&initialized)["detected"]["project_kind"], "new");

    let manifest = TempDir::new().unwrap();
    write(manifest.path(), "Cargo.toml", "[package]\nname = \"x\"\n");
    let d = detect(&manifest)["detected"].clone();
    assert_eq!(d["project_kind"], "existing");
    assert_eq!(d["manifests"], json!(["Cargo.toml"]));
    assert_eq!(d["languages"], json!(["rust"]));
    assert_eq!(d["lsp"], json!(["rust-analyzer"]));

    let code = TempDir::new().unwrap();
    write(code.path(), "app/main.py", "print(1)\n");
    let d = detect(&code)["detected"].clone();
    assert_eq!(d["project_kind"], "existing");
    assert_eq!(d["languages"], json!(["python"]));
    assert_eq!(d["lsp"], json!(["pyright"]));
}

/// SPEC-20261204-browser-support: the browser question fires only for a web frontend. A
/// package.json whose dependencies name React, Next, Vite or a similar frontend framework sets
/// `web_frontend`; a manifest without one does not.
#[test]
fn a_web_frontend_is_detected_from_the_package_manifest() {
    let react = TempDir::new().unwrap();
    write(
        react.path(),
        "package.json",
        r#"{"name":"site","dependencies":{"react":"^19.0.0"}}"#,
    );
    let d = detect(&react)["detected"].clone();
    assert_eq!(d["web_frontend"], json!(true));

    let next = TempDir::new().unwrap();
    write(
        next.path(),
        "package.json",
        r#"{"name":"app","dependencies":{"next":"^15.0.0","react-dom":"^19.0.0"}}"#,
    );
    assert_eq!(detect(&next)["detected"]["web_frontend"], json!(true));

    let vite = TempDir::new().unwrap();
    write(
        vite.path(),
        "package.json",
        r#"{"name":"lab","devDependencies":{"vite":"^6.0.0"}}"#,
    );
    assert_eq!(detect(&vite)["detected"]["web_frontend"], json!(true));

    let cli = TempDir::new().unwrap();
    write(
        cli.path(),
        "package.json",
        r#"{"name":"tool","dependencies":{"commander":"^12.0.0"}}"#,
    );
    let d = detect(&cli)["detected"].clone();
    // False is left out of the serialized bytes, so the field is absent rather than false.
    assert_eq!(d.get("web_frontend"), None, "no frontend framework: {d}");

    // A profile that carries a read detected value with `web_frontend` plans as before: the
    // field is part of the typed detected value, not an extra.
    let root = with_profile();
    let profile = json!({
        "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
        "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
        "detected": {"project_kind": "new", "manifests": [], "languages": [], "lsp": [],
                     "mcp_servers": [], "databases": [], "web_frontend": true}
    });
    let plan = ok(&run(
        &["project-plan", p(&root)],
        profile.to_string().as_bytes(),
    ));
    assert_eq!(
        plan["profile"]["detected"]["web_frontend"],
        json!(true),
        "{}",
        String::from_utf8_lossy(&plan.to_string().into_bytes())
    );
}

/// Symbolic links are never followed: a linked manifest or a linked code folder counts for
/// nothing.
#[cfg(unix)]
#[test]
fn symbolic_links_are_not_followed() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "Cargo.toml", "[package]\nname = \"x\"\n");
    write(outside.path(), "src/lib.rs", "pub fn f() {}\n");
    let root = TempDir::new().unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("Cargo.toml"),
        root.path().join("Cargo.toml"),
    )
    .unwrap();
    std::os::unix::fs::symlink(outside.path().join("src"), root.path().join("src")).unwrap();
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["project_kind"], "new", "{d}");
}

/// #2496 pre-audit B1/B2: no read leaves the project — a symlinked middle folder (`prisma`), a
/// symlinked file (`Cargo.toml`, `.mcp.json`, `requirements.txt`) and a symlink
/// loop all count for nothing, while the same files in real folders are found.
#[cfg(unix)]
#[test]
fn symlinked_folders_and_files_never_lead_outside() {
    use std::os::unix::fs::symlink;
    let outside = TempDir::new().unwrap();
    let o = outside.path();
    write(
        o,
        "prisma/schema.prisma",
        "datasource db {\n  provider = \"mysql\"\n}\n",
    );
    write(
        o,
        "Cargo.toml",
        "[package]\nname = \"x\"\n\n[dependencies]\nrusqlite = \"0.31\"\n",
    );
    write(
        o,
        "mcp.json",
        &json!({"mcpServers": {"leaked2": {}}}).to_string(),
    );
    write(o, "requirements.txt", "psycopg\n");

    let root = TempDir::new().unwrap();
    let r = root.path();
    symlink(o.join("prisma"), r.join("prisma")).unwrap();
    symlink(o.join("Cargo.toml"), r.join("Cargo.toml")).unwrap();
    symlink(o.join("mcp.json"), r.join(".mcp.json")).unwrap();
    symlink(o.join("requirements.txt"), r.join("requirements.txt")).unwrap();
    fs::create_dir(r.join("a")).unwrap();
    symlink("..", r.join("a").join("up")).unwrap();
    symlink(".", r.join("loop")).unwrap();
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["databases"], json!([]), "{d}");
    assert_eq!(d["mcp_servers"], json!([]), "{d}");
    assert_eq!(d["manifests"], json!([]), "{d}");
    assert_eq!(d["project_kind"], "new", "{d}");

    // Positive control: the same files inside the project are found.
    let real = TempDir::new().unwrap();
    for rel in ["prisma/schema.prisma", "Cargo.toml", "requirements.txt"] {
        write(real.path(), rel, &fs::read_to_string(o.join(rel)).unwrap());
    }
    write(
        real.path(),
        ".mcp.json",
        &fs::read_to_string(o.join("mcp.json")).unwrap(),
    );
    let d = detect(&real)["detected"].clone();
    assert_eq!(
        d["databases"],
        json!(["mysql", "postgres", "sqlite"]),
        "{d}"
    );
    assert_eq!(d["mcp_servers"], json!(["leaked2"]), "{d}");
}

/// AC-3: MCP server names and database kinds are recorded in `project.yaml`; MCP files are
/// read for names only — no token reaches the output or the profile, the files stay byte
/// for byte, and no MCP configuration is created.
#[test]
fn detected_facts_are_recorded_without_mcp_writes_or_secrets() {
    let root = with_profile();
    write(
        root.path(),
        ".mcp.json",
        &json!({"mcpServers": {"github": {"command": "npx", "env": {"GITHUB_TOKEN": TOKEN}}}})
            .to_string(),
    );
    write(
        root.path(),
        "Cargo.toml",
        "[package]\nname = \"x\"\n\n[dependencies]\nrusqlite = \"0.31\"\ntokio-postgres = \"0.7\"\n",
    );
    write(
        root.path(),
        "package.json",
        &json!({"dependencies": {"mongoose": "8"}, "devDependencies": {"left-pad": "1"}})
            .to_string(),
    );
    write(
        root.path(),
        "prisma/schema.prisma",
        "datasource db {\n  provider = \"mysql\"\n  url = env(\"DATABASE_URL\")\n}\n",
    );
    let before = tree(root.path());
    let out = run(&["project-detect", p(&root)], b"");
    assert!(!String::from_utf8_lossy(&out.stdout).contains(TOKEN));
    assert!(!String::from_utf8_lossy(&out.stderr).contains(TOKEN));
    let result = ok(&out);
    assert_eq!(tree(root.path()), before, "project-detect writes nothing");
    let d = &result["detected"];
    assert_eq!(d["mcp_servers"], json!(["github"]));
    assert_eq!(
        d["databases"],
        json!(["mongodb", "mysql", "postgres", "sqlite"])
    );
    assert_eq!(d["languages"], json!(["javascript", "rust"]));
    assert_eq!(result["profile_written"], json!(false));

    let plan = plan_apply(&root, &result["profile"]);
    assert_eq!(plan["delta"]["added"], json!(["detected"]));
    let yaml = fs::read_to_string(root.path().join(PROFILE)).unwrap();
    assert!(!yaml.contains(TOKEN));
    let stored: Value = serde_json::from_str(&yaml).unwrap();
    assert_eq!(&stored["detected"], d);
    // The MCP files are unchanged and no new MCP configuration exists.
    assert_eq!(
        fs::read(root.path().join(".mcp.json")).unwrap(),
        before[".mcp.json"]
    );
    let after = tree(root.path());
    let added: Vec<&String> = after.keys().filter(|k| !before.contains_key(*k)).collect();
    assert!(
        added.iter().all(|k| k.starts_with(".moai-cli/")),
        "only MoAI state is written by project-apply: {added:?}"
    );
    assert!(!added.iter().any(|k| k.contains("mcp")), "{added:?}");

    // A re-run on the same files plans `unchanged`.
    let again = detect(&root);
    let replan = ok(&run(
        &["project-plan", p(&root)],
        again["profile"].to_string().as_bytes(),
    ));
    assert_eq!(replan["action"], json!("unchanged"));
}

/// AC-4: `index-build` is suggested in `next_actions` and never run — detection leaves the
/// folder exactly as it was, so no index exists afterwards.
#[test]
fn index_build_is_suggested_but_not_run() {
    let root = with_profile();
    write(root.path(), "src/lib.rs", "pub fn f() {}\n");
    let before = tree(root.path());
    let result = detect(&root);
    assert_eq!(tree(root.path()), before);
    let actions = result["next_actions"].to_string();
    assert!(actions.contains("moai index-build"), "{actions}");
    assert!(actions.contains("after the user agrees"), "{actions}");
    assert!(!root.path().join(".moai-cli/index").exists());
}

/// Without a profile the facts are still reported, and the step says how to get a profile.
#[test]
fn a_folder_without_a_profile_gets_the_facts_and_no_profile() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "go.mod",
        "module example.com/x\n\nrequire github.com/lib/pq v1.10.9\n",
    );
    let result = detect(&root);
    assert_eq!(result["profile"], Value::Null);
    assert_eq!(result["detected"]["databases"], json!(["postgres"]));
    assert_eq!(result["detected"]["lsp"], json!(["gopls"]));
    assert!(result["next_actions"]
        .to_string()
        .contains("create the profile first"));
}

/// A hand-edited `detected` that `project-detect` would never write is refused.
#[test]
fn a_malformed_detected_value_is_refused() {
    let root = with_profile();
    let mut profile: Value =
        serde_json::from_slice(&fs::read(root.path().join(PROFILE)).unwrap()).unwrap();
    for bad in [
        json!({"project_kind": "maybe", "manifests": [], "languages": [], "lsp": [], "mcp_servers": [], "databases": []}),
        json!({"project_kind": "new", "manifests": [], "languages": ["rust", "go"], "lsp": [], "mcp_servers": [], "databases": []}),
        json!({"project_kind": "new", "manifests": [], "languages": [], "lsp": [], "mcp_servers": ["../x"], "databases": []}),
        json!({"project_kind": "new", "manifests": [], "languages": [], "lsp": [], "mcp_servers": [], "databases": [], "extra": 1}),
    ] {
        profile["detected"] = bad.clone();
        let out = run(&["project-plan", p(&root)], profile.to_string().as_bytes());
        assert!(!out.status.success(), "{bad}");
    }
}

/// #2535 AC-2 (item 2) before C-61 read manifests and databases at the root only; C-61 opens
/// the manifest list to nested paths (listed by their path, a root manifest by its name), while
/// dependency databases and compose images stay at the root: a nested manifest's bytes are
/// never read. The root control shows the same dependency is found when it sits at the root.
#[test]
fn nested_manifests_are_listed_but_databases_stay_at_the_root() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "web/package.json",
        r#"{"dependencies":{"pg":"8"}}"#,
    );
    write(root.path(), "web/index.js", "console.log(1)\n");
    write(
        root.path(),
        "docker-compose.yml",
        "services:\n  db:\n    image: postgres:16\n",
    );
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["project_kind"], "existing");
    assert_eq!(d["manifests"], json!(["web/package.json"]), "{d}");
    assert_eq!(d["languages"], json!(["javascript"]));
    assert_eq!(d["databases"], json!([]));

    write(
        root.path(),
        "package.json",
        r#"{"dependencies":{"pg":"8"}}"#,
    );
    let d = detect(&root)["detected"].clone();
    assert_eq!(
        d["manifests"],
        json!(["package.json", "web/package.json"]),
        "{d}"
    );
    assert_eq!(d["databases"], json!(["postgres"]));
}

/// #2535 AC-2 (item 4): `project_kind` speaks of code only. A folder holding nothing but a
/// Prisma schema and an MCP configuration is `new`, and its database and server names are still
/// recorded as configuration facts.
#[test]
fn a_configuration_only_folder_is_new_with_its_facts() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "prisma/schema.prisma",
        "datasource db {\n  provider = \"postgresql\"\n  url = env(\"DATABASE_URL\")\n}\n",
    );
    write(
        root.path(),
        ".mcp.json",
        &json!({"mcpServers": {"docs": {"command": "x"}}}).to_string(),
    );
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["project_kind"], "new");
    assert_eq!(d["manifests"], json!([]));
    assert_eq!(d["languages"], json!([]));
    assert_eq!(d["databases"], json!(["postgres"]));
    assert_eq!(d["mcp_servers"], json!(["docs"]));
}

/// #2535 AC-1 (item 1): `project-apply` takes the plan output's `result` object on stdin. The
/// whole response envelope is refused and writes nothing; the `result` object applies.
#[test]
fn project_apply_takes_the_plan_result_not_the_envelope() {
    let root = with_profile();
    let profile = detect(&root)["profile"].clone();
    let out = run(&["project-plan", p(&root)], profile.to_string().as_bytes());
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(envelope["ok"], json!(true), "{envelope}");
    let digest = envelope["result"]["plan_digest"]
        .as_str()
        .unwrap()
        .to_string();
    let apply = |stdin: &Value| {
        run(
            &[
                "project-apply",
                p(&root),
                "--plan-digest",
                &digest,
                "--permission-reference",
                "fixture-approved",
            ],
            stdin.to_string().as_bytes(),
        )
    };
    let before = tree(root.path());
    let refused = apply(&envelope);
    assert!(!refused.status.success());
    let v: Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(v["error"]["message"], json!("invalid typed JSON input"));
    assert_eq!(tree(root.path()), before, "a refused apply writes nothing");
    let applied = ok(&apply(&envelope["result"]));
    assert_eq!(applied["state"], json!("updated"));
}

/// #2535 item 7 (leader host observation 6826590481): a profile with no baseline holds every
/// changed key as a conflict, so an interview answer that changes `purpose` cannot apply. The
/// documented two steps get past it without a hand edit: apply the detected facts with every
/// existing value kept (that writes the baseline), then plan the answer again.
#[test]
fn a_profile_without_a_baseline_takes_the_answers_in_two_steps() {
    let root = with_profile();
    let baseline = root
        .path()
        .join(".moai-cli/manifests/profile-baseline.json");
    assert!(!baseline.exists());
    let facts = detect(&root)["profile"].clone();
    let mut answered = facts.clone();
    answered["purpose"] = json!("MoAI-ADK, an agentic development kit");

    let before = tree(root.path());
    let held = ok(&run(
        &["project-plan", p(&root)],
        answered.to_string().as_bytes(),
    ));
    assert_eq!(held["action"], json!("conflict"), "{held}");
    assert_eq!(held["delta"]["conflict"], json!(["purpose"]), "{held}");
    assert_eq!(tree(root.path()), before, "planning writes nothing");

    let first = plan_apply(&root, &facts);
    assert_eq!(first["action"], json!("update"), "{first}");
    assert!(first["delta"]["conflict"].as_array().unwrap().is_empty());
    assert!(baseline.is_file(), "the first apply writes the baseline");

    let second = plan_apply(&root, &answered);
    assert_eq!(second["action"], json!("update"), "{second}");
    assert_eq!(second["delta"]["changed"], json!(["purpose"]), "{second}");
    let written: Value =
        serde_json::from_slice(&fs::read(root.path().join(PROFILE)).unwrap()).unwrap();
    assert_eq!(written["purpose"], answered["purpose"]);
}

/// #2561: Go-generation project state is reported as a fact, read only, beside `detected`
/// (never inside it, so the profile and its digest do not change). Only when `.moai/` is a
/// real folder does the step suggest the read-only `go-state-plan` preview, and only to run
/// after the user agrees; nothing is moved or created by detection.
#[test]
fn go_generation_state_is_reported_and_its_preview_only_suggested() {
    // No `.moai/`: absent, no Go-folder step. (`with_profile` keeps the profile in the earlier
    // `.moai-cli/`, so the earlier-root move is suggested instead — #2696 C4a.)
    let root = with_profile();
    let result = detect(&root);
    assert_eq!(
        result["go_state"],
        json!({"moai_dir": "absent", "go_manifest": false}),
        "{result}"
    );
    let actions = result["next_actions"].to_string();
    assert!(!actions.contains("Go-generation .moai/ found"), "{actions}");
    assert!(
        actions.contains("still in the earlier .moai-cli/"),
        "{actions}"
    );
    assert!(result["detected"].get("go_state").is_none(), "{result}");

    // A Go `.moai/` with its manifest: reported, and the preview is suggested after consent.
    let root = with_profile();
    write(
        root.path(),
        ".moai/manifest.json",
        "{\"version\":\"1.0.0\",\"files\":{}}\n",
    );
    write(root.path(), ".moai/specs/SPEC-1/spec.md", "# spec\n");
    let before = tree(root.path());
    let result = detect(&root);
    assert_eq!(tree(root.path()), before, "detection wrote nothing");
    assert_eq!(
        result["go_state"],
        json!({"moai_dir": "folder", "go_manifest": true}),
        "{result}"
    );
    let actions = result["next_actions"].to_string();
    assert!(actions.contains("moai go-state-plan"), "{actions}");
    assert!(actions.contains("after the user agrees"), "{actions}");
    assert!(result["profile"].get("go_state").is_none(), "{result}");

    // A `.moai/` without a manifest is still a folder fact, with go_manifest false.
    let root = with_profile();
    write(root.path(), ".moai/config/x.yaml", "a: 1\n");
    let result = detect(&root);
    assert_eq!(
        result["go_state"],
        json!({"moai_dir": "folder", "go_manifest": false}),
        "{result}"
    );
}

/// #2725 S2a: `project-detect` says whose `.moai/` this is (`state_root.generation`) beside
/// the facts, writes nothing, and names the earlier `.moai-cli` root while it is in use.
#[test]
fn the_state_root_generation_is_reported_and_nothing_is_written() {
    let cases: [(&[(&str, &str)], &str); 5] = [
        (&[], "none"),
        (
            &[(
                ".moai/manifest.json",
                "{\"version\":\"1.0.0\",\"files\":{}}\n",
            )],
            "go",
        ),
        (
            &[(
                ".moai/moai-cli.json",
                "{\"schema_version\":1,\"generation\":\"moai-cli\"}",
            )],
            "rust",
        ),
        (
            &[
                (
                    ".moai/moai-cli.json",
                    "{\"schema_version\":1,\"generation\":\"moai-cli\"}",
                ),
                (".moai/config/config.yaml", "x: 1\n"),
            ],
            "mixed",
        ),
        (&[(".moai/notes.md", "mine\n")], "unknown"),
    ];
    for (files, want) in cases {
        let root = with_profile();
        for (rel, text) in files {
            write(root.path(), rel, text);
        }
        let before = tree(root.path());
        let result = detect(&root);
        assert_eq!(
            tree(root.path()),
            before,
            "detection wrote nothing ({want})"
        );
        let state = &result["state_root"];
        assert_eq!(state["generation"], json!(want), "{result}");
        // `with_profile` keeps its profile in the earlier root.
        assert_eq!(state["legacy_root"], json!(".moai-cli"), "{result}");
        assert!(result["detected"].get("state_root").is_none(), "{result}");
        assert!(result["profile"].get("state_root").is_none(), "{result}");
        // #2696: the Go-state step follows the verdict, not the folder kind (a `rust`
        // `.moai/` is a folder too).
        let actions = result["next_actions"].to_string();
        // `with_profile` keeps its profile in the earlier root, so `none` is offered the move
        // into a new `.moai/` too (#2696 C4a).
        assert_eq!(
            actions.contains("moai go-state-plan"),
            want == "go" || want == "none",
            "{want}: {actions}"
        );
        assert_eq!(
            actions.contains("still in the earlier .moai-cli/"),
            want == "none",
            "{want}: {actions}"
        );
    }
    // #2696: a stopped move points at the revert preview and nothing else.
    let root = with_profile();
    write(root.path(), ".moai-backup/manifest.json", "{}");
    let result = detect(&root);
    assert_eq!(result["state_root"]["generation"], json!("interrupted"));
    let actions = result["next_actions"].to_string();
    assert!(actions.contains("moai go-state-revert-plan"), "{actions}");
    assert!(!actions.contains("moai go-state-plan"), "{actions}");
    // The PROJECT workflow moves nothing on the verdicts that leave the choice to the user.
    let workflow = include_str!("../skills/moai/workflows/project.md");
    assert!(workflow.contains(
        "When `generation` is `mixed`, `unknown`, `empty` or `refuse`, move nothing in step 2: show its `reason` and ask as a selection whether to go on with the interview (recommended) or stop here."
    ));
    assert!(workflow
        .contains("2. **Earlier-generation state (when `state_root.generation` is `go`, or `none` with `legacy_root`).**"));
    // A half-finished move stops the PROJECT route before the interview and before any apply.
    let stop = "When `generation` is `interrupted`, a move stopped midway: stop this route here, before the interview and before any apply, show its `reason`, say in one line that `/moai update` finishes or takes back that move, and write nothing.";
    assert_eq!(
        workflow.matches(stop).count(),
        1,
        "project.md must stop on an interrupted move, in one sentence said once"
    );
    let apply = workflow
        .find("\n4. **Plan and apply.**")
        .expect("project.md has the plan and apply step");
    assert!(
        workflow.find(stop).expect("the stop sentence") < apply,
        "the interrupted stop comes before the plan and apply step"
    );
    assert!(
        !workflow.contains("`interrupted` is handled in step 2"),
        "step 2 handles no interrupted move any more"
    );
}

/// #2561: a linked `.moai` is reported as a link and never followed (its target's manifest is
/// not read), and no preview is suggested for it.
#[cfg(unix)]
#[test]
fn a_linked_moai_folder_is_reported_not_followed() {
    let root = with_profile();
    let outside = TempDir::new().unwrap();
    write(
        outside.path(),
        "manifest.json",
        "{\"version\":\"1.0.0\",\"files\":{}}\n",
    );
    std::os::unix::fs::symlink(outside.path(), root.path().join(".moai")).unwrap();
    let result = detect(&root);
    assert_eq!(
        result["go_state"],
        json!({"moai_dir": "link", "go_manifest": false}),
        "{result}"
    );
    assert!(!result["next_actions"].to_string().contains("go-state-plan"));

    // A real `.moai/` whose manifest.json is a link: the folder is reported, the linked
    // manifest is not counted as the Go manifest.
    let root = with_profile();
    fs::create_dir_all(root.path().join(".moai")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("manifest.json"),
        root.path().join(".moai/manifest.json"),
    )
    .unwrap();
    let result = detect(&root);
    assert_eq!(
        result["go_state"],
        json!({"moai_dir": "folder", "go_manifest": false}),
        "{result}"
    );
}

/// #2639 (read before asking): build and test command candidates and CI file names are
/// reported beside `detected` — fixed templates chosen by what the root manifests declare,
/// never a script body, never run — so the interview confirms them instead of asking.
#[test]
fn build_and_test_commands_and_ci_files_are_reported_beside_the_facts() {
    let empty = TempDir::new().unwrap();
    assert_eq!(
        detect(&empty)["commands"],
        json!({"build": [], "test": [], "lint": [], "format": [], "ci_files": []})
    );

    let root = TempDir::new().unwrap();
    let r = root.path();
    write(r, "Cargo.toml", "[package]\nname = \"x\"\n");
    write(
        r,
        "package.json",
        &format!(
            r#"{{"scripts": {{"test": "echo {TOKEN}", "build": "tsc"}}, "devDependencies": {{}}}}"#
        ),
    );
    write(r, "pnpm-lock.yaml", "");
    write(r, "go.mod", "module example.com/x\n");
    write(r, "requirements.txt", "pytest==8.0\n");
    write(
        r,
        "Makefile",
        "build:\n\techo\ntest:\n\techo\nlint:\n\techo\n",
    );
    write(r, "pom.xml", "<project/>");
    write(r, "build.gradle", "");
    write(r, "gradlew", "");
    write(r, ".github/workflows/ci.yml", "on: push\n");
    write(r, ".github/workflows/release.yaml", "on: push\n");
    write(r, ".github/workflows/notes.txt", "not a workflow\n");
    let before = tree(r);
    let result = detect(&root);
    assert_eq!(
        result["commands"],
        json!({
            "build": ["./gradlew build", "cargo build", "go build ./...", "make build", "mvn package", "pnpm run build"],
            "test": ["./gradlew test", "cargo test", "go test ./...", "make test", "mvn test", "pnpm test", "pytest"],
            "lint": ["cargo clippy --all-targets -- -D warnings", "go vet ./...", "make lint"],
            "format": ["cargo fmt --check", "test -z \"$(gofmt -l .)\""],
            "ci_files": ["ci.yml", "release.yaml"],
        })
    );
    // A script body never reaches the output, nothing is written, and the profile is unchanged.
    assert!(!result.to_string().contains(TOKEN), "{result}");
    assert_eq!(tree(r), before);
    assert!(result["detected"].get("commands").is_none());

    // The package manager follows the lock file; without one it is npm, and a package.json
    // without the script names no command.
    let npm = TempDir::new().unwrap();
    write(
        npm.path(),
        "package.json",
        r#"{"scripts": {"test": "jest"}}"#,
    );
    assert_eq!(detect(&npm)["commands"]["test"], json!(["npm test"]));
    // Codex review on #2645: Bun's `bun test` is its own runner, so the script is `bun run test`.
    for lock in ["bun.lockb", "bun.lock"] {
        let bun = TempDir::new().unwrap();
        write(
            bun.path(),
            "package.json",
            r#"{"scripts": {"test": "vitest"}}"#,
        );
        write(bun.path(), lock, "");
        assert_eq!(
            detect(&bun)["commands"]["test"],
            json!(["bun run test"]),
            "{lock}"
        );
    }
    // pytest declared only in a dependency group, an optional extra or a Poetry group.
    for pyproject in [
        "[dependency-groups]\ntest = [\"pytest>=8\"]\n",
        "[project]\nname = \"x\"\n[project.optional-dependencies]\ndev = [\"pytest\"]\n",
        "[tool.poetry.group.test.dependencies]\npytest = \"^8\"\n",
        "[tool.poetry.dev-dependencies]\npytest = \"^8\"\n",
    ] {
        let py = TempDir::new().unwrap();
        write(py.path(), "pyproject.toml", pyproject);
        assert_eq!(
            detect(&py)["commands"]["test"],
            json!(["pytest"]),
            "{pyproject}"
        );
    }
    let no_pytest = TempDir::new().unwrap();
    write(
        no_pytest.path(),
        "pyproject.toml",
        "[dependency-groups]\nlint = [\"ruff\"]\n",
    );
    assert_eq!(detect(&no_pytest)["commands"]["test"], json!([]));
    let yarn = TempDir::new().unwrap();
    write(yarn.path(), "package.json", r#"{"scripts": {"lint": "x"}}"#);
    write(yarn.path(), "yarn.lock", "");
    // The `lint` script is now a lint candidate; it still names no build or test command.
    assert_eq!(
        detect(&yarn)["commands"],
        json!({"build": [], "test": [], "lint": ["yarn run lint"], "format": [], "ci_files": []})
    );
}

/// CI design slice A (REQ-4): lint and format command candidates beside build and test, from
/// the same fixed templates, never a script body and never run. A script that formats in place
/// (`format`) is not a check and is never offered; only a script that checks is.
#[test]
fn lint_and_format_candidates_come_from_fixed_templates_and_check_only() {
    // Rust: the two usual tools, with the strict flags the project's own check uses.
    let rust = TempDir::new().unwrap();
    write(rust.path(), "Cargo.toml", "[package]\nname = \"x\"\n");
    let c = detect(&rust)["commands"].clone();
    assert_eq!(
        c["lint"],
        json!(["cargo clippy --all-targets -- -D warnings"])
    );
    assert_eq!(c["format"], json!(["cargo fmt --check"]));

    // Node: only the scripts the manifest declares, through the lock file's package manager.
    for (lock, pm) in [
        ("", "npm"),
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("bun.lockb", "bun"),
    ] {
        let node = TempDir::new().unwrap();
        write(
            node.path(),
            "package.json",
            &format!(
                r#"{{"scripts": {{"lint": "echo {TOKEN}", "format:check": "x", "format": "y"}}}}"#
            ),
        );
        if !lock.is_empty() {
            write(node.path(), lock, "");
        }
        let result = detect(&node);
        let c = &result["commands"];
        assert_eq!(c["lint"], json!([format!("{pm} run lint")]), "{pm}");
        assert_eq!(
            c["format"],
            json!([format!("{pm} run format:check")]),
            "{pm}"
        );
        assert!(!result.to_string().contains(TOKEN), "{result}");
    }
    let in_place = TempDir::new().unwrap();
    write(
        in_place.path(),
        "package.json",
        r#"{"scripts": {"format": "prettier --write ."}}"#,
    );
    assert_eq!(detect(&in_place)["commands"]["format"], json!([]));

    // Go, Python (ruff, black from the dependency files) and a Makefile.
    let go = TempDir::new().unwrap();
    write(go.path(), "go.mod", "module example.com/x\n");
    let c = detect(&go)["commands"].clone();
    assert_eq!(c["lint"], json!(["go vet ./..."]));
    assert_eq!(c["format"], json!(["test -z \"$(gofmt -l .)\""]));
    let py = TempDir::new().unwrap();
    write(py.path(), "requirements.txt", "ruff==0.5\nblack==24.1\n");
    let c = detect(&py)["commands"].clone();
    assert_eq!(c["lint"], json!(["ruff check ."]));
    assert_eq!(
        c["format"],
        json!(["black --check .", "ruff format --check ."])
    );
    let py_group = TempDir::new().unwrap();
    write(
        py_group.path(),
        "pyproject.toml",
        "[dependency-groups]\nlint = [\"ruff>=0.5\"]\n",
    );
    assert_eq!(
        detect(&py_group)["commands"]["lint"],
        json!(["ruff check ."])
    );
    let make = TempDir::new().unwrap();
    write(
        make.path(),
        "Makefile",
        "lint:\n\techo\nformat:\n\techo\nformat-check:\n\techo\n",
    );
    let c = detect(&make)["commands"].clone();
    assert_eq!(c["lint"], json!(["make lint"]));
    assert_eq!(c["format"], json!(["make format-check"]));

    // Nothing declared, nothing offered; and nothing is written.
    let empty = TempDir::new().unwrap();
    let before = tree(empty.path());
    let c = detect(&empty)["commands"].clone();
    assert_eq!(
        (c["lint"].clone(), c["format"].clone()),
        (json!([]), json!([]))
    );
    assert_eq!(tree(empty.path()), before);
}

/// Every candidate the detection offers is a command the profile's declared list accepts, so
/// a confirmed detection can always be saved as it is.
#[test]
fn every_detected_command_is_accepted_as_a_declared_check() {
    let root = TempDir::new().unwrap();
    let r = root.path();
    write(r, "Cargo.toml", "[package]\nname = \"x\"\n");
    write(r, "go.mod", "module example.com/x\n");
    write(r, "requirements.txt", "pytest\nruff\nblack\n");
    write(
        r,
        "package.json",
        r#"{"scripts": {"build": "a", "test": "b", "lint": "c", "format:check": "d"}}"#,
    );
    write(
        r,
        "Makefile",
        "build:\n\techo\ntest:\n\techo\nlint:\n\techo\nformat-check:\n\techo\n",
    );
    let commands = detect(&root)["commands"].clone();
    let mut checks = Vec::new();
    for kind in ["build", "test", "lint", "format"] {
        for (i, command) in commands[kind].as_array().unwrap().iter().enumerate() {
            checks.push(json!({"id": format!("{kind}{i}"), "command": command}));
        }
    }
    assert!(
        checks.len() > 8,
        "the fixture offers many commands: {checks:?}"
    );
    // Every candidate is tried: a plan holds at most 16 checks, so they go in groups of 16.
    for group in checks.chunks(16) {
        let mut profile = json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        profile["checks"] = Value::Array(group.to_vec());
        let out = run(&["project-plan", p(&root)], profile.to_string().as_bytes());
        ok(&out);
    }
}

/// Audit N4 on the CI profile keys: Python tool names count only when a Python file declares
/// them; a Rust or Node dependency that happens to be called `ruff` or `black` offers nothing.
#[test]
fn python_lint_and_format_candidates_need_a_python_declaration() {
    let root = TempDir::new().unwrap();
    let r = root.path();
    write(
        r,
        "Cargo.toml",
        "[package]\nname = \"x\"\n[dependencies]\nruff = \"1\"\nblack = \"1\"\n",
    );
    write(
        r,
        "package.json",
        r#"{"devDependencies": {"ruff": "1", "black": "1"}}"#,
    );
    let c = detect(&root)["commands"].clone();
    for kind in ["lint", "format"] {
        let listed = c[kind].to_string();
        assert!(!listed.contains("ruff"), "{kind}: {listed}");
        assert!(!listed.contains("black"), "{kind}: {listed}");
    }
    // The same names in a Python file still count.
    write(r, "requirements.txt", "ruff==0.5\nblack==24.1\n");
    let c = detect(&root)["commands"].clone();
    assert_eq!(
        c["lint"],
        json!(["cargo clippy --all-targets -- -D warnings", "ruff check ."])
    );
    assert!(c["format"].to_string().contains("black --check ."), "{c}");
}

#[cfg(unix)]
#[test]
fn a_symlinked_workflows_folder_is_not_read() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "workflows/leak.yml", "on: push\n");
    let root = TempDir::new().unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join(".github")).unwrap();
    assert_eq!(detect(&root)["commands"]["ci_files"], json!([]));
    let inner = TempDir::new().unwrap();
    fs::create_dir_all(inner.path().join(".github")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("workflows"),
        inner.path().join(".github/workflows"),
    )
    .unwrap();
    assert_eq!(detect(&inner)["commands"]["ci_files"], json!([]));
}

/// Audit B1 on #2645: a workflow file name is a project value, so only recordable names
/// reach the output (no space, at most 80 bytes) and at most 64 of them. Audit N1: a Makefile
/// target names only its own command.
#[test]
fn ci_file_names_are_filtered_and_capped_and_make_targets_stay_apart() {
    let root = TempDir::new().unwrap();
    let r = root.path();
    write(r, ".github/workflows/a b.yml", "on: push\n");
    write(
        r,
        &format!(".github/workflows/{}.yml", "x".repeat(80)),
        "on: push\n",
    );
    write(r, ".github/workflows/ok.yml", "on: push\n");
    assert_eq!(detect(&root)["commands"]["ci_files"], json!(["ok.yml"]));

    let many = TempDir::new().unwrap();
    for i in 0..65 {
        write(
            many.path(),
            &format!(".github/workflows/w{i:02}.yml"),
            "on: push\n",
        );
    }
    let files = detect(&many)["commands"]["ci_files"].clone();
    let files = files.as_array().unwrap();
    assert_eq!(files.len(), 64);
    assert_eq!(files.first().unwrap(), "w00.yml");
    assert_eq!(files.last().unwrap(), "w63.yml");

    let make = TempDir::new().unwrap();
    write(make.path(), "Makefile", "test:\n\techo\n");
    assert_eq!(
        detect(&make)["commands"],
        json!({"build": [], "test": ["make test"], "lint": [], "format": [], "ci_files": []})
    );
}

/// #2936 R9 S5a: the folders MoAI writes host files into are not the project's code. The OMP
/// hook module is a `.ts` file; counting it made the detected language drift after an install.
#[test]
fn the_host_folders_are_not_the_projects_code() {
    for dir in [".claude", ".codex", ".omp/extensions"] {
        let root = TempDir::new().unwrap();
        write(root.path(), &format!("{dir}/hook.ts"), "export {};\n");
        let found = detect(&root);
        assert_eq!(
            found["detected"]["languages"],
            json!([]),
            "{dir} was read as project code: {found}"
        );
    }
}

/// moai no longer manages Codex or OMP: detection does not read `.codex/config.toml` for MCP
/// server names and does not walk `.codex` or `.omp` for code. A `.mcp.json` beside them is
/// still read, and a folder holding only those files is `new`.
#[test]
fn codex_folders_are_not_read_or_walked() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        ".codex/config.toml",
        "[mcp_servers.docs]\ncommand = \"docs-server\"\n",
    );
    write(root.path(), ".codex/hooks/run.py", "print('x')\n");
    write(root.path(), ".omp/extensions/hook.ts", "export {};\n");
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["mcp_servers"], json!([]), "{d}");
    assert_eq!(d["languages"], json!([]), "{d}");
    assert_eq!(d["project_kind"], "new", "{d}");

    write(
        root.path(),
        ".mcp.json",
        &json!({"mcpServers": {"github": {"command": "npx"}}}).to_string(),
    );
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["mcp_servers"], json!(["github"]), "{d}");
}

/// C-61 AC-1 (REQ-1, REQ-3, REQ-4): manifests below the root are found and listed by their
/// path (a root manifest by its file name, both in one sorted list); a folder whose only
/// project files are nested manifests is `existing`. Names only: the manifest bodies below the
/// root are junk on purpose — detection never reads them.
#[test]
fn nested_manifests_are_listed_with_their_paths() {
    let root = TempDir::new().unwrap();
    let r = root.path();
    write(r, "Cargo.toml", "[package]\nname = \"x\"\n");
    write(
        r,
        "plugins/moai-atp/package.json",
        "{\"scripts\": {\"build\": \"",
    );
    write(
        r,
        "plugins/moai-atp/server/package.json",
        "{\"dependencies\": {\"pg\": \"8\"",
    );
    write(r, "plugins/moai-atp/tsconfig.json", "{ not json");
    write(r, "plugins/py/requirements.txt", "flask\n");
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["project_kind"], "existing");
    assert_eq!(
        d["manifests"],
        json!([
            "Cargo.toml",
            "plugins/moai-atp/package.json",
            "plugins/moai-atp/server/package.json",
            "plugins/moai-atp/tsconfig.json",
            "plugins/py/requirements.txt",
        ]),
        "{d}"
    );

    let nested_only = TempDir::new().unwrap();
    write(nested_only.path(), "plugins/x/package.json", "{}");
    let d = detect(&nested_only)["detected"].clone();
    assert_eq!(d["project_kind"], "existing", "{d}");
    assert_eq!(d["manifests"], json!(["plugins/x/package.json"]), "{d}");
}

/// C-61 AC-1 (REQ-2): the manifest walk is bounded by `MAX_DEPTH` folder levels — a manifest
/// in a folder at depth 3 is found, one at depth 4 is not (boundary N/N+1 at the limit).
#[test]
fn the_manifest_depth_limit_is_three_folder_levels() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a/b/c/package.json", "{}");
    write(root.path(), "a/b/c/d/package.json", "{}");
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["manifests"], json!(["a/b/c/package.json"]), "{d}");

    let with_root = TempDir::new().unwrap();
    write(with_root.path(), "package.json", "{}");
    write(with_root.path(), "a/b/c/d/package.json", "{}");
    assert_eq!(
        detect(&with_root)["detected"]["manifests"],
        json!(["package.json"])
    );
}

/// C-61 AC-1 (REQ-2, REQ-3): folders the ignore lines exclude are not read — the root
/// `.gitignore`, `.git/info/exclude`, a nested `.gitignore` (its patterns judge paths from its
/// own folder), an unanchored name matching at any depth — and neither are the walk's skip
/// folders. A negation cannot re-include under an excluded folder (git semantics), and a file
/// pattern (`*.cache`) excludes no folder.
#[test]
fn folders_the_ignore_lists_or_the_walk_skip_are_not_read() {
    let root = TempDir::new().unwrap();
    let r = root.path();
    write(r, ".gitignore", "generated/\n*.cache\n!generated/keep\n");
    write(r, ".git/info/exclude", "scratch\n");
    write(r, "generated/package.json", "{}");
    write(r, "generated/keep/package.json", "{}");
    write(r, "plugins/legacy/.gitignore", "**/old\n");
    write(r, "plugins/legacy/old/package.json", "{}");
    write(r, "scratch/package.json", "{}");
    write(r, "other/package.json", "{}");
    write(r, "node_modules/dep/package.json", "{}");
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["manifests"], json!(["other/package.json"]), "{d}");

    // An unanchored name (no `/` in the pattern) excludes the folder at any depth, and a line
    // naming one manifest file excludes that file alone, not its sibling or its folder.
    let deep = TempDir::new().unwrap();
    write(
        deep.path(),
        ".gitignore",
        "generated\nplugins/kept/go.mod\n",
    );
    write(deep.path(), "plugins/generated/package.json", "{}");
    write(deep.path(), "plugins/kept/package.json", "{}");
    write(deep.path(), "plugins/kept/go.mod", "module x\n");
    assert_eq!(
        detect(&deep)["detected"]["manifests"],
        json!(["plugins/kept/package.json"])
    );
}

/// C-61 AC-1 (REQ-2): a symbolic link is never followed, below the root too — a linked folder
/// counts for nothing (#2496 pre-audit B1, now for the manifest walk).
#[cfg(unix)]
#[test]
fn a_linked_nested_folder_is_not_followed() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "package.json", "{}");
    let root = TempDir::new().unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("plugins")).unwrap();
    let d = detect(&root)["detected"].clone();
    assert_eq!(d["manifests"], json!([]), "{d}");
    assert_eq!(d["project_kind"], "new", "{d}");
}

/// C-61 AC-1 (REQ-5): the manifest list is capped like every detected list — at `MAX_ITEMS`
/// (64) entries the sorted set keeps its first 64 (boundary N/N+1 on the cap).
#[test]
fn nested_manifests_are_capped_like_every_list() {
    let root = TempDir::new().unwrap();
    for i in 0..65 {
        write(root.path(), &format!("plugins/p{i:02}/package.json"), "{}");
    }
    let d = detect(&root)["detected"]["manifests"].clone();
    let list = d.as_array().unwrap();
    assert_eq!(list.len(), 64, "{d}");
    assert_eq!(list.first().unwrap(), "plugins/p00/package.json");
    assert_eq!(list.last().unwrap(), "plugins/p63/package.json");
}

/// C-61 AC-2 (REQ-5): detected manifests (nested ones included) feed the tools question: the
/// `tools` fact beside `detected` names each tool a manifest name implies with the paths that
/// imply it, sorted, capped like every list; `detected` itself stays free of it, and no byte
/// read from a manifest (the token in the script body) reaches the output.
#[test]
fn nested_manifests_feed_the_tools_fact() {
    let root = TempDir::new().unwrap();
    let r = root.path();
    write(r, "Cargo.toml", "[package]\nname = \"x\"\n");
    write(
        r,
        "plugins/moai-atp/package.json",
        &format!("{{\"scripts\": {{\"build\": \"echo {TOKEN}\"}}}}"),
    );
    write(r, "plugins/moai-atp/server/package.json", "{}");
    write(r, "plugins/moai-atp/tsconfig.json", "{}");
    write(r, "plugins/py/requirements.txt", "flask\n");
    let result = detect(&root);
    assert_eq!(
        result["tools"],
        json!({
            "cargo": ["Cargo.toml"],
            "node": [
                "plugins/moai-atp/package.json",
                "plugins/moai-atp/server/package.json"
            ],
            "npm": [
                "plugins/moai-atp/package.json",
                "plugins/moai-atp/server/package.json"
            ],
            "python": ["plugins/py/requirements.txt"],
            "typescript": ["plugins/moai-atp/tsconfig.json"],
        }),
        "{result}"
    );
    assert!(result["detected"].get("tools").is_none(), "{result}");
    assert!(!result.to_string().contains(TOKEN), "{result}");
    // Only names were read: the tree is unchanged.
    let before = tree(r);
    detect(&root);
    assert_eq!(tree(r), before);
}

/// SPEC-20261128-run-check-recipe AC-1: a package script or Makefile target named like a run
/// check is listed as a fixed template under `commands.run`; a project without one keeps the old
/// `commands` object, so no `run` key appears.
#[test]
fn run_commands_are_listed_only_when_a_script_or_target_names_one() {
    let npm = TempDir::new().unwrap();
    write(
        npm.path(),
        "package.json",
        r#"{"scripts": {"test": "jest", "test:e2e": "playwright test", "smoke": "node smoke.js", "start": "node ."}}"#,
    );
    write(npm.path(), "pnpm-lock.yaml", "");
    let found = detect(&npm);
    assert_eq!(
        found["commands"]["run"],
        json!(["pnpm run smoke", "pnpm run test:e2e"])
    );
    // A script body never enters the output.
    assert!(!found.to_string().contains("playwright"), "{found}");
    let make = TempDir::new().unwrap();
    write(
        make.path(),
        "Makefile",
        "test:\n\techo\nsmoke:\n\techo\ne2e:\n\techo\nrun:\n\techo\n",
    );
    assert_eq!(
        detect(&make)["commands"]["run"],
        json!(["make e2e", "make smoke"])
    );
    // A plain `start` or `run` is not a check: the object keeps its old shape.
    let plain = TempDir::new().unwrap();
    write(
        plain.path(),
        "package.json",
        r#"{"scripts": {"test": "jest", "start": "node ."}}"#,
    );
    assert_eq!(
        detect(&plain)["commands"],
        json!({"build": [], "test": ["npm test"], "lint": [], "format": [], "ci_files": []})
    );
}
