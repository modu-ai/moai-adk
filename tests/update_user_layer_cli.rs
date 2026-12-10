//! #2638: `moai-cli update` installs the user layer — the skill copies, the base agents and the
//! routing section of the global instruction files — from the real `skills/moai` package placed
//! beside a copy of the binary, inside a temporary HOME. The real HOME is never touched.

#![cfg(unix)]

mod common;
use common::CleanEnv;

use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
use tempfile::TempDir;

const EXE: &str = crate::common::MOAI_BIN;

fn package() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let dest = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_tree(&p, &dest);
        } else {
            fs::copy(&p, &dest).unwrap();
        }
    }
}

/// A temporary HOME whose state folder holds `versions/a/bin/moai-cli`, the real package beside
/// it and the agent sources in `agents/` next to `skills/` (#2721).
fn setup() -> (TempDir, PathBuf, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let home = root.join("home");
    let folder = moai_cli::home_root::path(&home).join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    let exe = folder.join("bin/moai-cli");
    common::copy_executable(Path::new(EXE), &exe);
    let pkg = folder.join("skills/moai");
    copy_tree(&package(), &pkg);
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("agents"),
        &folder.join("agents"),
    );
    (tmp, home, exe, pkg)
}

/// #2721 AC-3: an install from a package that still carried the agent sources inside the skill
/// (`references/agents/`) moves to the new layout. The base agents are found by name, so they
/// stay unchanged; the five old skill-tree files, installed by us and untouched since, are
/// planned as `remove` (SPEC-20261207-update-output D-4: a confirmed update moves them into the
/// backup folder, a preview moves nothing) — no host loads an agent from a skill folder.
#[test]
fn an_install_with_agents_inside_the_skill_moves_to_the_new_layout() {
    let (_t, home, exe, pkg) = setup();
    let old = pkg.join("references/agents");
    copy_tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join("agents"), &old);
    let p = result(&run(&exe, &home, &["update"]));
    let top = p["plan_digest"].as_str().unwrap().to_string();
    let r = result(&run(&exe, &home, &["update", "--confirm", &top]));
    assert_eq!(r["agents_result"]["state"], json!("applied"), "{r}");
    let copied = skill_dir(&home, "claude").join("references/agents/impl.md");
    assert!(copied.is_file());
    // The next release ships the sources only beside the skill.
    fs::remove_dir_all(&old).unwrap();
    let p = result(&run(&exe, &home, &["update"]));
    for host in p["agents"]["hosts"].as_array().unwrap() {
        for f in host["files"].as_array().unwrap() {
            assert_eq!(f["action"], json!("unchanged"), "{f}");
        }
    }
    let claude = p["plan"]["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["host"] == json!("claude"))
        .unwrap();
    let stale: Vec<&str> = claude["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            f["path"]
                .as_str()
                .unwrap()
                .starts_with("references/agents/")
        })
        .map(|f| f["action"].as_str().unwrap())
        .collect();
    assert_eq!(stale, ["remove"; 5], "{p}");
    assert!(copied.is_file(), "a preview deletes nothing");
}

/// #2721: a release folder with a symlink or a file where `agents/` belongs is refused with the
/// path named; nothing is written. A folder without `agents/` gets the agents the binary carries
/// (SPEC-20261207-upgrade-path-v3 REQ-2), so a missing folder is no longer an error there.
#[test]
fn a_release_without_a_real_agent_folder_is_refused() {
    let (_t, home, exe, pkg) = setup();
    let agents = pkg.parent().unwrap().parent().unwrap().join("agents");
    fs::remove_dir_all(&agents).unwrap();
    let out = run(&exe, &home, &["update"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(agents.join("impl.md").is_file(), "the agents were unpacked");
    fs::remove_dir_all(&agents).unwrap();
    let before = state(&home);
    std::os::unix::fs::symlink(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("agents"),
        &agents,
    )
    .unwrap();
    let out = run(&exe, &home, &["update"]);
    assert!(!out.status.success());
    // Refused before anything is unpacked or read, with the path named.
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains(&format!("{}", agents.display()))
            && text.contains("is a link or not a folder"),
        "{text}"
    );
    // A file in its place is refused the same way.
    fs::remove_file(&agents).unwrap();
    fs::write(&agents, "x").unwrap();
    let out = run(&exe, &home, &["update"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains(&format!("{}", agents.display()))
            && text.contains("is a link or not a folder"),
        "{text}"
    );
    assert_eq!(state(&home), before);
}

fn run(exe: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new(exe)
        .args(args)
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", home)
        .env("LC_ALL", "C")
        .current_dir(home)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn result(out: &Output) -> Value {
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

/// Every file under HOME except the version folder, with its bytes.
fn state(home: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(dir: &Path, skip: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for e in entries {
            let p = e.unwrap().path();
            if p.starts_with(skip) {
                continue;
            }
            if p.is_dir() {
                walk(&p, skip, out);
            } else {
                out.push((p.clone(), fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(
        home,
        &moai_cli::home_root::path(home).join("versions"),
        &mut out,
    );
    out.sort();
    out
}

fn agents_dir(home: &Path, host: &str) -> PathBuf {
    assert_eq!(host, "claude", "the home update writes Claude only");
    home.join(".claude/agents/moai")
}

fn skill_dir(home: &Path, agent_host: &str) -> PathBuf {
    assert_eq!(agent_host, "claude", "the home update writes Claude only");
    home.join(".claude/skills/moai")
}

#[test]
fn update_previews_and_installs_the_whole_user_layer_then_has_nothing_to_apply() {
    let (_t, home, exe, _) = setup();
    let before = state(&home);
    let p = result(&run(&exe, &home, &["update"]));
    assert_eq!(state(&home), before, "a preview writes nothing");
    assert_eq!(p["nothing_to_apply"], json!(false), "{p}");
    let top = p["plan_digest"].as_str().unwrap();
    assert_eq!(
        p["confirm_with"],
        json!(format!("moai update --confirm {top}"))
    );
    assert_eq!(p["agents"]["hosts"].as_array().unwrap().len(), 1, "{p}");
    assert_eq!(p["routing"]["hosts"].as_array().unwrap().len(), 1, "{p}");
    // #2875: the style file and the default style, both Claude's.
    assert_eq!(p["style"]["targets"].as_array().unwrap().len(), 2, "{p}");
    // SPEC-20261122-output-style-install-checks: the style write brings the `/status` pointer,
    // in its own `notices` list and never among the skipped writes.
    let status = |list: &Value| {
        list.as_array()
            .unwrap()
            .iter()
            .filter(|n| n["reason"].as_str().is_some_and(|r| r.contains("/status")))
            .count()
    };
    assert_eq!(status(&p["notices"]), 1, "{p}");
    assert_eq!(status(&p["skipped"]), 0, "{p}");
    // A part's own digest is not a confirmation of the whole layer.
    for part in ["plan", "agents", "routing", "style"] {
        let d = p[part]["plan_digest"].as_str().unwrap();
        assert_ne!(d, top);
        let out = run(&exe, &home, &["update", "--confirm", d]);
        assert!(!out.status.success(), "{part}");
        assert_eq!(state(&home), before, "a refused confirm writes nothing");
    }
    let r = result(&run(&exe, &home, &["update", "--confirm", top]));
    assert_eq!(r["applied"], json!(true), "{r}");
    assert_eq!(r["agents_result"]["state"], json!("applied"), "{r}");
    assert_eq!(r["routing_result"]["state"], json!("applied"), "{r}");
    assert_eq!(r["style_result"]["state"], json!("applied"), "{r}");
    assert_eq!(
        status(&r["notices"]),
        1,
        "the result keeps the pointer: {r}"
    );
    assert!(r["revert"]["style"]
        .as_str()
        .unwrap()
        .starts_with("moai home-style-revert"));
    assert!(r["revert"]["agents"]
        .as_str()
        .unwrap()
        .starts_with("moai agents-home-revert"));
    assert!(r["revert"]["routing"]
        .as_str()
        .unwrap()
        .starts_with("moai home-routing-revert"));
    // #2936 E1: the commands are only safe last applied first (style, then routing, then agents):
    // reverting routing first is skipped as changed since the apply. The envelope says so.
    assert_eq!(
        r["revert_order"],
        json!(["style", "routing", "agents"]),
        "{r}"
    );
    // The routing file carries the section and the flow rule file sits beside it; the user's
    // `CLAUDE.md` is not touched, and no Codex or shared-agents file is made.
    assert!(fs::read_to_string(home.join(".claude/rules/moai.md"))
        .unwrap()
        .contains("(/moai)"));
    assert!(home.join(".claude/rules/moai-flow.md").is_file());
    assert!(!home.join(".claude/CLAUDE.md").exists());
    for gone in [".codex", ".agents", ".omp"] {
        assert!(!home.join(gone).exists(), "{gone} was made");
    }
    // #2875: MoAI-Style is Claude Code's default style (named MoAI-Easy before
    // SPEC-20261127-output-style-moai-style).
    assert!(home.join(".claude/output-styles/MoAI-Style.md").is_file());
    assert!(!home.join(".claude/output-styles/MoAI-Easy.md").exists());
    let settings: serde_json::Value =
        serde_json::from_slice(&fs::read(home.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(settings["outputStyle"], json!("MoAI-Style"));
    // Every `references/…` path an installed agent names exists in the skill copy it reads.
    let mut checked = 0;
    let host = "claude";
    let dir = agents_dir(&home, host);
    let files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), 5, "{host}: {files:?}");
    for f in files {
        let text = fs::read_to_string(&f).unwrap();
        for part in text.split('`').filter(|s| s.starts_with("references/")) {
            assert!(
                skill_dir(&home, host).join(part).is_file(),
                "{host} {}: {part}",
                f.display()
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no references checked");
    // A second run has nothing left to do.
    let again = result(&run(&exe, &home, &["update"]));
    assert_eq!(again["nothing_to_apply"], json!(true), "{again}");
    // Each part counts on its own: with only the section (then only the agents) reverted, the
    // preview still has something to apply.
    let h = home.to_str().unwrap();
    for (op, part) in [
        ("home-routing-revert", "routing_result"),
        ("agents-home-revert", "agents_result"),
        ("home-style-revert", "style_result"),
    ] {
        let receipt = r[part]["receipt"].as_str().unwrap();
        result(&run(
            &exe,
            &home,
            &[
                op,
                h,
                "--receipt",
                receipt,
                "--permission-reference",
                "fixture",
            ],
        ));
        let p = result(&run(&exe, &home, &["update"]));
        assert_eq!(p["nothing_to_apply"], json!(false), "{op}: {p}");
        // Put the part back, so the next case misses only its own part.
        let top = p["plan_digest"].as_str().unwrap();
        result(&run(&exe, &home, &["update", "--confirm", top]));
        let full = result(&run(&exe, &home, &["update"]));
        assert_eq!(full["nothing_to_apply"], json!(true), "{op}: {full}");
    }
}

/// AC-9 (REQ-1, REQ-2, REQ-4, REQ-11, REQ-22) of SPEC-20261127-output-style-moai-style: `moai
/// update` in a HOME an earlier build installed the style into (the old file, `outputStyle` of the
/// earlier name) previews the move, the screen counts the retired file and the replaced value as
/// changes, `--confirm` moves them, a second run has nothing left, and the revert command of the
/// receipt gives the old file and the old value back. Everything runs in a temporary HOME with
/// the cleared environment of `run`.
#[test]
fn ac9_update_moves_an_old_style_through_preview_confirm_and_revert() {
    let (_t, home, exe, _) = setup();
    let old = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/home-style/render-8.md"),
    )
    .unwrap();
    let settings_before = "{\n  \"a\": 1,\n  \"outputStyle\": \"MoAI-Easy\"\n}\n";
    let old_file = home.join(".claude/output-styles/MoAI-Easy.md");
    let settings_file = home.join(".claude/settings.json");
    fs::create_dir_all(old_file.parent().unwrap()).unwrap();
    fs::write(&old_file, &old).unwrap();
    fs::write(&settings_file, settings_before).unwrap();

    let before = state(&home);
    let p = result(&run(&exe, &home, &["update"]));
    assert_eq!(state(&home), before, "a preview writes nothing");
    let action = |p: &Value, kind: &str| -> String {
        p["style"]["targets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["kind"] == kind)
            .map(|t| t["action"].as_str().unwrap().to_string())
            .unwrap_or_default()
    };
    assert_eq!(action(&p, "style_file"), "create", "{p}");
    assert_eq!(action(&p, "setting"), "replace", "{p}");
    assert_eq!(action(&p, "old_style_file"), "retire", "{p}");

    // The screen counts the retired file and the replaced value as changes, never as skipped.
    let view = moai_cli::update_tux::View {
        painter: moai_cli::ui::Painter {
            color: false,
            unicode: true,
            lang: moai_cli::ui_text::Lang::En,
        },
        width: 100,
        home: home.to_str().unwrap().into(),
        project: None,
    };
    let screen = moai_cli::update_tux::question(&p, &view);
    let line = screen
        .lines()
        .find(|l| l.contains("output style"))
        .unwrap_or_else(|| panic!("no output style row: {screen}"));
    assert!(!line.contains("skipped"), "{line}");
    assert!(screen.contains("MoAI-Easy.md"), "{screen}");

    let top = p["plan_digest"].as_str().unwrap();
    let r = result(&run(&exe, &home, &["update", "--confirm", top]));
    assert_eq!(r["style_result"]["state"], json!("applied"), "{r}");
    assert!(!old_file.exists(), "the old file is moved away");
    assert!(home.join(".claude/output-styles/MoAI-Style.md").is_file());
    assert_eq!(
        fs::read_to_string(&settings_file).unwrap(),
        settings_before.replace("\"MoAI-Easy\"", "\"MoAI-Style\"")
    );
    let again = result(&run(&exe, &home, &["update"]));
    assert_eq!(again["nothing_to_apply"], json!(true), "{again}");
    assert_eq!(action(&again, "old_style_file"), "", "{again}");

    // The receipt's revert command gives the old file and the old value back.
    let id = r["style_result"]["receipt"].as_str().unwrap();
    let h = home.to_str().unwrap();
    let reverted = result(&run(
        &exe,
        &home,
        &[
            "home-style-revert",
            h,
            "--receipt",
            id,
            "--permission-reference",
            "test-permission",
        ],
    ));
    assert_eq!(reverted["state"], json!("reverted"), "{reverted}");
    assert_eq!(fs::read_to_string(&old_file).unwrap(), old);
    assert_eq!(fs::read_to_string(&settings_file).unwrap(), settings_before);
    assert!(!home.join(".claude/output-styles/MoAI-Style.md").exists());
}

/// #2936 E1 (U1): the printed `revert_order` is the order that really takes the user layer back.
/// The user's own instruction files and agent start as they were, byte for byte, once style,
/// routing and agents are reverted in that order with the printed commands; the commands are run
/// as printed, `<HOME>` and `<reference>` filled in.
#[test]
fn the_printed_revert_order_gives_back_the_users_own_files_byte_for_byte() {
    let (_t, home, exe, _) = setup();
    let mine = [
        (".claude/CLAUDE.md", "# My Claude notes\n"),
        (".claude/settings.json", "{\"theme\":\"dark\"}\n"),
        (".claude/agents/my-own.md", "---\nname: my-own\n---\nmine\n"),
    ];
    for (rel, text) in mine {
        let path = home.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let p = result(&run(&exe, &home, &["update"]));
    let top = p["plan_digest"].as_str().unwrap();
    let r = result(&run(&exe, &home, &["update", "--confirm", top]));
    assert_eq!(r["applied"], json!(true), "{r}");
    for (rel, text) in mine {
        // The layer wrote into `settings.json` and beside the others: the routing text is its own
        // file now, so the user's `CLAUDE.md` is left as it was.
        let now = fs::read_to_string(home.join(rel)).unwrap();
        if rel == ".claude/settings.json" {
            assert_ne!(now, text, "{rel} was not touched by the apply");
        } else {
            assert_eq!(now, text, "{rel} was touched by the apply");
        }
    }
    let order: Vec<String> = r["revert_order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(order, ["style", "routing", "agents"], "{r}");
    let h = home.to_str().unwrap();
    for step in &order {
        let printed = r["revert"][step.as_str()].as_str().unwrap();
        let words: Vec<String> = printed
            .split_whitespace()
            .skip(1)
            .map(|w| match w {
                "<HOME>" => h.to_string(),
                "<reference>" => "fixture".to_string(),
                other => other.to_string(),
            })
            .collect();
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let out = result(&run(&exe, &home, &args));
        assert_ne!(out["state"], json!("conflict"), "{step}: {out}");
        assert_ne!(out["retryable"], json!(false), "{step}: {out}");
    }
    for (rel, text) in mine {
        assert_eq!(
            fs::read_to_string(home.join(rel)).unwrap(),
            text,
            "{rel} is not as the user had it"
        );
    }
    let left: Vec<String> = fs::read_dir(home.join(".claude/agents"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["my-own.md"], "only the user's own agent remains");
}

/// Skills already current (installed through `update-plan`/`update-apply`), agents and section
/// missing: `update` still has something to apply and installs only those two parts.
#[test]
fn current_skills_with_missing_agents_still_have_something_to_apply() {
    let (_t, home, exe, pkg) = setup();
    let (h, p) = (home.to_str().unwrap(), pkg.to_str().unwrap());
    let plan = result(&run(&exe, &home, &["update-plan", h, p]));
    let digest = plan["plan_digest"].as_str().unwrap().to_string();
    let mut child = Command::new(&exe)
        .args([
            "update-apply",
            h,
            p,
            "--plan-digest",
            &digest,
            "--permission-reference",
            "fixture-approved",
        ])
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write as _;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(plan.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(result(&out)["status"], json!("applied"));
    let p = result(&run(&exe, &home, &["update"]));
    for h in p["plan"]["hosts"].as_array().unwrap() {
        assert!(
            h["files"]
                .as_array()
                .unwrap()
                .iter()
                .all(|f| f["action"] == json!("unchanged")),
            "{h}"
        );
    }
    assert_eq!(p["nothing_to_apply"], json!(false), "{p}");
    let top = p["plan_digest"].as_str().unwrap().to_string();
    let r = result(&run(&exe, &home, &["update", "--confirm", &top]));
    assert_eq!(r["applied"], json!(true), "{r}");
    assert_eq!(r["agents_result"]["state"], json!("applied"), "{r}");
    assert!(home.join(".claude/rules/moai.md").is_file());
}

#[test]
fn a_blocked_skill_copy_gets_no_agents_and_no_section() {
    let (_t, home, exe, _) = setup();
    // A skill this tool did not install blocks the Claude copy (`~/.claude/skills/moai`).
    let foreign = home.join(".claude/skills/moai");
    fs::create_dir_all(&foreign).unwrap();
    fs::write(
        foreign.join("SKILL.md"),
        "---\nname: moai\ndescription: someone else's\n---\n",
    )
    .unwrap();
    let p = result(&run(&exe, &home, &["update"]));
    let hosts = |part: &str| -> Vec<String> {
        p[part]["hosts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["host"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(hosts("agents").is_empty(), "{p}");
    assert!(hosts("routing").is_empty(), "{p}");
    let skipped: Vec<String> = p["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            format!(
                "{}:{}",
                s["part"].as_str().unwrap(),
                s["host"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        skipped,
        ["agents:claude", "routing:claude", "style:claude"],
        "{p}"
    );
    assert!(p["style"]["targets"].as_array().unwrap().is_empty(), "{p}");
    // The other parts still go in; the foreign skill and the agents and section stay out.
    let top = p["plan_digest"].as_str().unwrap().to_string();
    let r = result(&run(&exe, &home, &["update", "--confirm", &top]));
    assert_eq!(r["applied"], json!(true), "{r}");
    assert!(!agents_dir(&home, "claude").exists());
    assert!(!home.join(".claude/rules/moai.md").exists());
    assert_eq!(
        fs::read_to_string(foreign.join("SKILL.md")).unwrap(),
        "---\nname: moai\ndescription: someone else's\n---\n"
    );
}

/// #2872 stage 2: Go leftovers a cleanup plan archives — a Go `~/.moai` (no live session) whose
/// user-asset manifest proves the sibling skill `~/.claude/skills/moai-proven/`.
fn go_leftovers(home: &Path) {
    use sha2::{Digest, Sha256};
    let sha = |b: &[u8]| format!("{:x}", Sha256::digest(b));
    let put = |rel: &str, body: &str| {
        let p = home.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    };
    put(".moai/state/active-sessions.json", "[]");
    put(".claude/skills/moai-proven/SKILL.md", "proven\n");
    put(".claude/skills/moai-proven/refs/x.md", "x\n");
    // Keys are `<slug>/<path>`, joined at run time: a literal `…-skills/<path>` reads as a
    // repository skill path to tests/skill_references_test.py.
    let slug = "claude-skills";
    let mut files = serde_json::Map::new();
    for (rel, body) in [
        ("moai-proven/SKILL.md", "proven\n"),
        ("moai-proven/refs/x.md", "x\n"),
    ] {
        files.insert(
            format!("{slug}/{rel}"),
            json!({"sha256": sha(body.as_bytes()), "bundle": "core"}),
        );
    }
    put(
        ".moai/user-assets.json",
        &json!({"schema_version": 1, "bundles": {}, "files": files, "collisions": []}).to_string(),
    );
}

const PREVIEW_KEYS: [&str; 15] = [
    "mode",
    "applied",
    "nothing_to_apply",
    "package",
    "agents_dir",
    "plan_digest",
    "plan",
    "agents",
    "routing",
    "style",
    "bin_names",
    "hooks",
    "skipped",
    "notices",
    "confirm_with",
];

fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

fn refused(out: &Output) -> String {
    assert!(!out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v["error"]["message"].as_str().unwrap().to_string()
}

/// SPEC-20261125-update-installed-from-link AC-2: the preview names the version of the folder
/// that the execution link under HOME points to, and carries no `installed_version` key without a
/// link. The state folder comes from the product's own resolver, never from a literal name.
#[test]
fn the_preview_names_the_version_the_execution_link_points_to() {
    let (_t, home, exe, _) = setup();
    let without = result(&run(&exe, &home, &["update"]));
    assert!(without.get("installed_version").is_none(), "{without}");
    assert_eq!(keys(&without), PREVIEW_KEYS, "{without}");

    let state_dir = moai_cli::home_root::path(&home);
    let target = state_dir.join("versions/4.2648.26/bin/moai");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"fixture build\n").unwrap();
    let link = state_dir.join("path/moai");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();

    let with = result(&run(&exe, &home, &["update"]));
    assert_eq!(with["installed_version"], json!("4.2648.26"), "{with}");
    assert_eq!(
        with["plan_digest"], without["plan_digest"],
        "the value is outside the digest"
    );

    fs::remove_file(&link).unwrap();
    let gone = result(&run(&exe, &home, &["update"]));
    assert!(gone.get("installed_version").is_none(), "{gone}");
}

/// #2872 stage 2: with nothing to archive the preview is exactly what it was — no `cleanup`
/// key — and a cleanup token is refused before anything is written.
#[test]
fn without_go_leftovers_the_preview_has_no_cleanup_and_a_token_is_refused() {
    let (_t, home, exe, _) = setup();
    let before = state(&home);
    let p = result(&run(&exe, &home, &["update"]));
    assert_eq!(keys(&p), PREVIEW_KEYS, "{p}");
    let e = refused(&run(
        &exe,
        &home,
        &["update", "--confirm-cleanup", "cleanup:0000000000000000"],
    ));
    assert!(e.contains("cleanup token"), "{e}");
    assert_eq!(state(&home), before, "a refused cleanup writes nothing");
}

/// #2872 stage 2: Go leftovers show a cleanup preview with its token; the cleanup is not part
/// of `plan_digest`, and `--confirm <digest>` applies the layer but moves nothing.
#[test]
fn go_leftovers_are_previewed_outside_the_digest_and_a_confirm_stops_and_moves_none() {
    let (_t, home, exe, _) = setup();
    let plain = result(&run(&exe, &home, &["update"]));
    go_leftovers(&home);
    let p = result(&run(&exe, &home, &["update"]));
    assert_eq!(
        p["plan_digest"], plain["plan_digest"],
        "cleanup is in the digest"
    );
    let mut with: Vec<&str> = PREVIEW_KEYS.to_vec();
    with.push("cleanup");
    // #2871 U2b: a Go registry file makes this a Go HOME, so the home part is previewed too —
    // beside the cleanup, outside the digest, and (this narrow PATH hides `lsof`) with nothing
    // offered.
    with.push("home");
    assert_eq!(keys(&p), with, "{p}");
    let token = p["cleanup"]["confirm_token"].as_str().unwrap();
    assert!(token.starts_with("cleanup:"), "{p}");
    assert_eq!(p["cleanup"]["counts"]["archive"], json!(1), "{p}");
    assert_eq!(p["cleanup"]["writes"], json!(false));
    // The Go files make this HOME refused for writes (SPEC-20261127-home-write-check): the
    // confirmed update stops as a whole, the layer and the clean-up with it.
    let before = state(&home);
    let top = p["plan_digest"].as_str().unwrap();
    let out = run(&exe, &home, &["update", "--confirm", top]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .is_some_and(|m| m.starts_with("Nothing was written.")),
        "{v}"
    );
    assert_eq!(state(&home), before, "the refused update wrote something");
    assert!(home.join(".claude/skills/moai-proven/SKILL.md").is_file());
    assert!(!moai_cli::home_root::path(&home).join("cleanup").exists());
}

/// The home part, run by its operations: it retires the Go asset list and registry, and after it
/// the write check takes the HOME, so the clean-up can run (SPEC-20261127-home-write-check).
fn retire_go_items(exe: &Path, home: &Path) {
    let h = home.to_str().unwrap();
    let now = "2026-11-13T00:00:00Z";
    let plan = result(&run(
        exe,
        home,
        &["home-retire-plan", "--home", h, "--now", now],
    ));
    let digest = plan["plan_digest"].as_str().unwrap();
    result(&run(
        exe,
        home,
        &[
            "home-retire-apply",
            "--home",
            h,
            "--now",
            now,
            "--plan-digest",
            digest,
            "--permission-reference",
            "fixture",
        ],
    ));
    assert!(!home.join(".moai/user-assets.json").exists());
}

/// #2872 stage 2: a wrong or stale cleanup token is refused before any write, with or without
/// `--confirm`; the right one alone archives the leftovers while the layer stays a preview, and
/// `cleanup-revert` puts the bytes back.
#[test]
fn the_cleanup_token_alone_archives_and_cleanup_revert_restores() {
    let (_t, home, exe, _) = setup();
    go_leftovers(&home);
    retire_go_items(&exe, &home);
    let p = result(&run(&exe, &home, &["update"]));
    let token = p["cleanup"]["confirm_token"].as_str().unwrap().to_string();
    let top = p["plan_digest"].as_str().unwrap().to_string();
    let before = state(&home);
    let wrong = "cleanup:0000000000000000";
    for args in [
        vec!["update", "--confirm-cleanup", wrong],
        vec!["update", "--confirm", &top, "--confirm-cleanup", wrong],
    ] {
        let e = refused(&run(&exe, &home, &args));
        assert!(e.contains("cleanup token"), "{args:?}: {e}");
        assert_eq!(
            state(&home),
            before,
            "{args:?}: a refused token writes nothing"
        );
    }
    let r = result(&run(&exe, &home, &["update", "--confirm-cleanup", &token]));
    assert_eq!(r["mode"], json!("preview"), "{r}");
    assert_eq!(r["applied"], json!(false), "{r}");
    assert!(
        !home.join(".claude/skills/moai").exists(),
        "the layer stays a preview"
    );
    assert_eq!(r["cleanup_result"]["state"], json!("committed"), "{r}");
    assert_eq!(r["cleanup_result"]["moved"], json!(1), "{r}");
    let stamp = r["cleanup_result"]["stamp"].as_str().unwrap();
    assert_eq!(
        r["revert"]["cleanup"],
        json!(format!("moai cleanup-revert-plan <HOME> --stamp {stamp}"))
    );
    // The cleanup's revert is in the list the agent and the screen follow (AUDIT #3133 B2).
    assert_eq!(r["revert_order"], json!(["cleanup"]), "{r}");
    let archive = home.join(".moai/cleanup").join(stamp);
    assert!(archive.join("receipt.json").is_file());
    assert_eq!(
        fs::read(archive.join(".claude/skills/moai-proven/refs/x.md")).unwrap(),
        b"x\n"
    );
    assert!(!home.join(".claude/skills/moai-proven").exists());
    // The same token again is stale: nothing is left to archive.
    let after = state(&home);
    refused(&run(&exe, &home, &["update", "--confirm-cleanup", &token]));
    assert_eq!(state(&home), after);
    let h = home.to_str().unwrap();
    result(&run(
        &exe,
        &home,
        &["cleanup-revert-plan", h, "--stamp", stamp],
    ));
    let rv = result(&run(
        &exe,
        &home,
        &[
            "cleanup-revert",
            h,
            "--stamp",
            stamp,
            "--permission-reference",
            "fixture",
        ],
    ));
    assert_eq!(rv["state"], json!("reverted"), "{rv}");
    assert_eq!(
        fs::read(home.join(".claude/skills/moai-proven/SKILL.md")).unwrap(),
        b"proven\n"
    );
    assert_eq!(
        fs::read(home.join(".claude/skills/moai-proven/refs/x.md")).unwrap(),
        b"x\n"
    );
}

/// #2872 stage 2, changed by SPEC-20261127-home-write-check: `--confirm` and `--confirm-cleanup`
/// together stop as a whole on a HOME that still holds Go files; nothing is applied or archived.
/// The way out is the home part first, then the clean-up token, as tested above.
#[test]
fn confirm_with_the_cleanup_token_stops_as_a_whole_on_a_go_home() {
    let (_t, home, exe, _) = setup();
    go_leftovers(&home);
    let p = result(&run(&exe, &home, &["update"]));
    let token = p["cleanup"]["confirm_token"].as_str().unwrap();
    let top = p["plan_digest"].as_str().unwrap();
    let before = state(&home);
    let out = run(
        &exe,
        &home,
        &["update", "--confirm", top, "--confirm-cleanup", token],
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .is_some_and(|m| m.starts_with("Nothing was written.")),
        "{v}"
    );
    assert_eq!(state(&home), before, "the refused update wrote something");
    assert!(home.join(".claude/skills/moai-proven").exists());
    assert!(!home.join(".claude/skills/moai/SKILL.md").exists());
}

#[test]
fn a_package_changed_after_the_preview_is_refused_with_nothing_written() {
    let (_t, home, exe, pkg) = setup();
    let p = result(&run(&exe, &home, &["update"]));
    let top = p["plan_digest"].as_str().unwrap().to_string();
    let src = pkg.join("references/home/routing.md");
    let text = fs::read_to_string(&src).unwrap();
    fs::write(&src, text.replace("before asking", "before you ask")).unwrap();
    let before = state(&home);
    let out = run(&exe, &home, &["update", "--confirm", &top]);
    assert!(!out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        v["error"]["message"].as_str().unwrap().contains("stale"),
        "{v}"
    );
    assert_eq!(state(&home), before, "nothing was written");
}

/// SPEC-20261122-claude-md-home-routing REQ-5 and REQ-8, through the real `moai update`: the
/// preview writes nothing, the confirm writes the rules files and leaves the earlier
/// `moai-routing` block of the user's `CLAUDE.md` byte for byte, and only the separate pick
/// (`--remove-old-block` of the home routing commands) removes exactly that block.
#[test]
fn update_confirm_never_removes_the_old_block_only_its_own_pick_does() {
    let (_t, home, exe, pkg) = setup();
    let block = "<!-- moai:managed:begin id=moai-routing -->\n## MoAI\n\nold text (/moai)\n\
                 <!-- moai:managed:end id=moai-routing -->\n";
    let text = format!("# Mine\n\nKeep this.\n\n{block}\nAfter.\n");
    let claude_md = home.join(".claude/CLAUDE.md");
    fs::create_dir_all(claude_md.parent().unwrap()).unwrap();
    fs::write(&claude_md, &text).unwrap();
    let state_file = moai_cli::home_root::path(&home).join("home-routing/claude.json");
    fs::create_dir_all(state_file.parent().unwrap()).unwrap();
    fs::write(
        &state_file,
        json!({"schema_version": 1, "block_sha256": moai_cli::digest(block.as_bytes())})
            .to_string(),
    )
    .unwrap();
    let old_block_action = |p: &Value| -> Value {
        p["routing"]["hosts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h["host"] == json!("claude"))
            .unwrap()["old_block"]["action"]
            .clone()
    };
    // The preview names the earlier block as waiting for the rules file and writes nothing.
    let before = state(&home);
    let p = result(&run(&exe, &home, &["update"]));
    assert_eq!(old_block_action(&p), json!("waiting"), "{p}");
    assert_eq!(state(&home), before, "a preview writes nothing");
    assert!(!home.join(".claude/rules/moai.md").exists());
    // The confirm writes the rules files; the user's file is untouched.
    let top = p["plan_digest"].as_str().unwrap().to_string();
    let r = result(&run(&exe, &home, &["update", "--confirm", &top]));
    assert_eq!(r["routing_result"]["state"], json!("applied"), "{r}");
    assert!(home.join(".claude/rules/moai.md").is_file());
    assert!(home.join(".claude/rules/moai-flow.md").is_file());
    assert_eq!(fs::read_to_string(&claude_md).unwrap(), text);
    // With the rules file in place the block is only offered; a second confirm still keeps it.
    let p = result(&run(&exe, &home, &["update"]));
    assert_eq!(old_block_action(&p), json!("offered"), "{p}");
    if p["nothing_to_apply"] == json!(false) {
        let top = p["plan_digest"].as_str().unwrap();
        result(&run(&exe, &home, &["update", "--confirm", top]));
    }
    assert_eq!(fs::read_to_string(&claude_md).unwrap(), text);
    // The separate pick removes exactly the block and nothing else.
    let h = home.to_str().unwrap();
    let pkg = pkg.to_str().unwrap();
    let plan = result(&run(
        &exe,
        &home,
        &["home-routing-plan", h, pkg, "--remove-old-block"],
    ));
    let digest = plan["plan_digest"].as_str().unwrap();
    let applied = result(&run(
        &exe,
        &home,
        &[
            "home-routing-apply",
            h,
            pkg,
            "--plan-digest",
            digest,
            "--permission-reference",
            "test-permission",
            "--remove-old-block",
        ],
    ));
    assert_eq!(applied["state"], json!("applied"), "{applied}");
    assert_eq!(
        fs::read_to_string(&claude_md).unwrap(),
        text.replacen(block, "", 1)
    );
}
