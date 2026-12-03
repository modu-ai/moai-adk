//! Collects the internal operations under `src/ops/` into one generated registry (#2617,
//! #2388 AC-2). Each `src/ops/<word>.rs` (the file name is the subcommand with `-` as `_`)
//! declares `pub struct Args` (clap `Args`), `pub const OPERATION: &str` and
//! `pub fn run(args: Args) -> Result<serde_json::Value, String>`. A new operation is one new
//! file there: no shared line in `src/main.rs` or a shared document list changes, so two
//! branches that each add an operation merge without a conflict.

use std::{env, fs, path::Path};

// `version` (the earlier `+local.<n>` form) is not used here.
#[allow(dead_code)]
#[path = "src/local_build.rs"]
mod local_build;

// `compare` and `is_newer` are the library's.
#[allow(dead_code)]
#[path = "src/headver.rs"]
mod headver;

// `resolve` and the caller env are shared with the library (SPEC-20261203-build-commit-metadata).
#[allow(dead_code)]
#[path = "src/build_commit.rs"]
mod build_commit;

/// `MOAI_BUILD_VERSION` and `MOAI_BUILD_NOTE` for `crate::BUILD_VERSION` and
/// `crate::BUILD_NOTE` (card C-67 S1): HeadVer `{head}.{yearweek}.{build}` from the `HEADVER`
/// file, the UTC build date (`SOURCE_DATE_EPOCH` when it is set, else the clock) and
/// `MOAI_LOCAL_BUILD` for a local build or `MOAI_BUILD_NUMBER` for a CI build (0 when neither
/// is set). A missing or malformed head file, a malformed build number, both numbers at once
/// or a malformed `SOURCE_DATE_EPOCH` stops the build.
fn build_version() {
    println!("cargo:rerun-if-env-changed={}", local_build::ENV);
    println!("cargo:rerun-if-env-changed={}", local_build::CI_ENV);
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    // SPEC-20261203-build-commit-metadata: a caller-set commit re-runs the script; the tracked
    // HEAD file is watched for a changed commit (a linked worktree's real HEAD file sits at the
    // path its `.git` file names, so this one stays absent — the SPEC Risks accept the stale
    // value until the next full script run).
    println!("cargo:rerun-if-env-changed={}", build_commit::CALLER_ENV);
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/local_build.rs");
    println!("cargo:rerun-if-changed=src/headver.rs");
    println!("cargo:rerun-if-changed=src/build_commit.rs");
    println!("cargo:rerun-if-changed={}", headver::HEAD_FILE);
    let package = env::var("CARGO_PKG_VERSION").expect("package version");
    let raw = env::var(local_build::ENV).ok();
    let local = local_build::number(raw.as_deref()).unwrap_or_else(|reason| panic!("{reason}"));
    // SPEC-20261117-headver-ci-number: a CI build's number (the run number, first attempt only).
    let raw_ci = env::var(local_build::CI_ENV).ok();
    let ci = local_build::number_of(local_build::CI_ENV, raw_ci.as_deref())
        .unwrap_or_else(|reason| panic!("{reason}"));
    let root = env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    let head = fs::read_to_string(Path::new(&root).join(headver::HEAD_FILE)).ok();
    let now = match env::var("SOURCE_DATE_EPOCH") {
        Ok(s) => s.parse::<i64>().unwrap_or_else(|_| {
            panic!("SOURCE_DATE_EPOCH={s:?} refused: whole seconds since 1970-01-01 UTC")
        }),
        Err(_) => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock after 1970")
            .as_secs() as i64,
    };
    // SPEC-20261125-headver-weekly-release: `MOAI_RELEASE_VERSION` makes a release build (no
    // suffix, its serial counts from 0 in the release week); without it every build is `-dev`.
    println!("cargo:rerun-if-env-changed={}", local_build::RELEASE_ENV);
    let release = env::var(local_build::RELEASE_ENV)
        .ok()
        .filter(|raw| !raw.is_empty());
    let built = match release {
        Some(release) => {
            headver::release_build(head.as_deref(), now, &release, local, ci, &package)
        }
        None => headver::build_numbered(head.as_deref(), now, local, ci, &package),
    };
    match built {
        Ok(build) => {
            // SPEC-20261203-build-commit-metadata (D-2, D-5): the caller's commit (CI) wins,
            // else the sources' HEAD; a build that cannot name one records none. A recorded
            // commit rides the build note's end (`--version`'s second line is its only
            // whole-note reader, and install-inspect and the status line read the first
            // line), so the version string and HeadVer stay untouched.
            let caller = env::var(build_commit::CALLER_ENV)
                .ok()
                .filter(|value| !value.is_empty());
            let commit = build_commit::resolve(caller.as_deref(), Path::new(&root));
            let note = match &commit {
                Some(commit) => {
                    println!("cargo:rustc-env={}={}", build_commit::CALLER_ENV, commit);
                    format!("{}, commit {commit}", build.note)
                }
                None => build.note,
            };
            println!("cargo:rustc-env=MOAI_BUILD_VERSION={}", build.version);
            println!("cargo:rustc-env=MOAI_BUILD_NOTE={note}");
        }
        Err(reason) => panic!("{reason}"),
    }
}

fn camel(word: &str) -> String {
    word.split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|c| c.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// The `///` lines right above `pub struct Args`, so the subcommand keeps its help text.
fn args_doc(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(at) = lines
        .iter()
        .position(|l| l.trim_start().starts_with("pub struct Args"))
    else {
        return Vec::new();
    };
    let mut doc = Vec::new();
    for line in lines[..at].iter().rev() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("///") {
            doc.push(rest.strip_prefix(' ').unwrap_or(rest).to_string());
        } else if t.starts_with("#[") {
            continue;
        } else {
            break;
        }
    }
    doc.reverse();
    doc
}

/// The user-asset pack assets (SPEC-20261120-user-asset-bundles): walks
/// `templates/bundle-packs/` and emits, as a generated module, the table of embedded files
/// (deploy-relative path to bytes) plus the packs data file. The generator script that
/// produced the folder is not committed; the folder's contents are.
fn bundle_pack_files() {
    let root = env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    let dir = Path::new(&root).join("templates/bundle-packs");
    println!("cargo:rerun-if-changed=templates/bundle-packs");
    let packs_json = dir.join("packs.json");
    assert!(
        packs_json.is_file(),
        "templates/bundle-packs/packs.json is missing; the pack assets were not generated"
    );
    let mut files = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).expect("templates/bundle-packs is readable") {
            let path = entry.expect("templates/bundle-packs entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path != packs_json {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut out =
        String::from("// Generated by build.rs from templates/bundle-packs/. Do not edit.\n\n");
    out.push_str("/// The pack asset files: (path under templates/bundle-packs/, bytes).\n");
    out.push_str("pub static PACK_FILES: &[(&str, &[u8])] = &[\n");
    for path in &files {
        let rel = path
            .strip_prefix(&dir)
            .expect("under templates/bundle-packs")
            .to_string_lossy()
            .into_owned();
        out.push_str(&format!(
            "    ({rel:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/templates/bundle-packs/{rel}\"))),\n"
        ));
    }
    out.push_str("];\n\n");
    out.push_str("/// The packs data (names, descriptions, entries, base names) as JSON text.\n");
    out.push_str(
        "pub static PACKS_JSON: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/templates/bundle-packs/packs.json\"));\n",
    );
    let target = Path::new(&env::var("OUT_DIR").expect("out dir")).join("bundle_pack_files.rs");
    fs::write(target, out).expect("write the pack file table");
}

fn main() {
    build_version();
    bundle_pack_files();
    let root = env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    let dir = Path::new(&root).join("src/ops");
    println!("cargo:rerun-if-changed=src/ops");
    let mut words: Vec<String> = fs::read_dir(&dir)
        .expect("src/ops is readable")
        .map(|e| {
            e.expect("src/ops entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter_map(|name| name.strip_suffix(".rs").map(str::to_string))
        .filter(|word| word != "mod")
        .collect();
    words.sort();
    for word in &words {
        assert!(
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                && !word.starts_with('_')
                && !word.ends_with('_')
                && !word.contains("__"),
            "src/ops/{word}.rs: an operation file name is lowercase words joined by `_`"
        );
        println!("cargo:rerun-if-changed=src/ops/{word}.rs");
    }
    // SPEC-20261122-ops-registry-path-free: the registry holds names and help lines only, never
    // a path, so a build folder filled by another worktree compiles this worktree's operation
    // files; `src/ops/mod.rs` turns the list into modules, the `Ops` enum and its dispatch.
    let mut out = String::from(
        "// Generated by build.rs from the operation files (#2617). Do not edit.\n\
         // Each entry: the file word, the variant name, the help lines.\n\n\
         macro_rules! with_ops {\n    ($m:ident) => {\n        $m! {\n",
    );
    for word in &words {
        let text = fs::read_to_string(dir.join(format!("{word}.rs"))).expect("operation file");
        let doc: Vec<String> = args_doc(&text)
            .iter()
            .map(|line| format!("{line:?}"))
            .collect();
        out.push_str(&format!(
            "            {word} {} [{}]\n",
            camel(word),
            doc.join(", ")
        ));
    }
    out.push_str("        }\n    };\n}\n");
    let target = Path::new(&env::var("OUT_DIR").expect("out dir")).join("ops_registry.rs");
    fs::write(target, out).expect("write the operation registry");
}
