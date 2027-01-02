//! SPEC-20261215-launcher-no-default-autocompact: `moai cc|glm -l` and `-a` pass the host an
//! auto-compact window (`--autocompact <tokens>`) only when the user gives `--autocompact`; with no
//! option they pass none, and a profile key `work_flow.leader_autocompact` that an earlier moai
//! wrote is read and ignored. A GLM launch writes a given window as
//! `CLAUDE_CODE_AUTO_COMPACT_WINDOW`, because the host lets that variable win over the flag.
//! Every case runs in a temporary git project with a temporary HOME and a dry run; no real host is
//! started.
#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const TOKEN: &str = "dummy-token-for-tests";

/// The profile of this repository, the shape every real project profile has.
fn repo_profile() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(moai_cli::PROJECT_STATE_DIR)
        .join("project.yaml");
    fs::read_to_string(path).unwrap()
}

struct Fixture {
    _root: tempfile::TempDir,
    project: PathBuf,
    home: tempfile::TempDir,
}

impl Fixture {
    /// A temporary git project; `window` is a value the profile still holds under `work_flow.leader_autocompact`, none
    /// when `None`, and the profile is not written at all when `profile` is false.
    fn new(profile: bool, window: Option<Value>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("myproj");
        fs::create_dir_all(&project).unwrap();
        assert!(common::git::command()
            .args(["init", "-q", "-b", "NeXT"])
            .current_dir(&project)
            .status()
            .unwrap()
            .success());
        if profile {
            let mut file: Value = serde_json::from_str(&repo_profile()).unwrap();
            let work_flow = file["work_flow"].as_object_mut().unwrap();
            work_flow.remove("leader_autocompact");
            if let Some(w) = window {
                work_flow.insert("leader_autocompact".into(), w);
            }
            let path = project
                .join(moai_cli::PROJECT_STATE_DIR)
                .join("project.yaml");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        }
        Fixture {
            _root: root,
            project,
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.args(args)
            .current_dir(&self.project)
            .clean_env()
            .env("HOME", self.home.path())
            .env("ANTHROPIC_AUTH_TOKEN", TOKEN)
            .env("PATH", common::git::path_env_with(&[]));
        cmd
    }

    /// `--dry-run`: the composed command as JSON.
    fn dry(&self, args: &[&str]) -> (i32, Value, String) {
        self.dry_with(args, &[])
    }

    fn dry_with(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, Value, String) {
        let mut all = args.to_vec();
        all.push("--dry-run");
        let mut cmd = self.command(&all);
        cmd.envs(env.iter().copied());
        let out = cmd.output().unwrap();
        let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        (out.status.code().unwrap_or(-1), v, text(&out))
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn argv(v: &Value) -> Vec<String> {
    serde_json::from_value(v["argv"].clone()).unwrap()
}

fn value_after(argv: &[String], flag: &str) -> Option<String> {
    argv.iter()
        .position(|a| a == flag)
        .map(|i| argv[i + 1].clone())
}

fn notes(v: &Value) -> Vec<String> {
    serde_json::from_value(v["notes"].clone()).unwrap_or_default()
}

/// The pair list of the inline `--settings` object of a GLM launch.
fn settings_window(argv: &[String]) -> Option<String> {
    let object: Value = serde_json::from_str(&value_after(argv, "--settings")?).ok()?;
    object["env"]["CLAUDE_CODE_AUTO_COMPACT_WINDOW"]
        .as_str()
        .map(str::to_string)
}

fn has_flag(v: &Value) -> bool {
    argv(v).contains(&"--autocompact".to_string())
}

/// AC-1 (REQ-1, REQ-5): with no option a launch passes no window on `cc` and `glm`, for a leader, a
/// lane and no role, with and without a profile that still holds a window; the GLM base
/// environment is the same for all of them.
#[test]
fn no_default_window() {
    for f in [
        Fixture::new(true, Some(json!("400k"))),
        Fixture::new(true, None),
        Fixture::new(false, None),
    ] {
        for host in ["cc", "glm"] {
            for role in [&["-l"][..], &["-a"][..], &[][..]] {
                let mut args = vec![host];
                args.extend_from_slice(role);
                let (code, v, said) = f.dry(&args);
                assert_eq!(code, 0, "{args:?}: {said}");
                assert!(!has_flag(&v), "{args:?}: {:?}", argv(&v));
                if host == "glm" {
                    assert_eq!(
                        settings_window(&argv(&v)).as_deref(),
                        Some("1000000"),
                        "{args:?}: the constant stays"
                    );
                }
            }
        }
    }
}

/// AC-2 (REQ-2, REQ-4): the option reaches the host as its token count for a leader and a lane; on
/// `glm` it is also the variable in the inline settings; without a role it is ignored with a note.
#[test]
fn option_is_passed() {
    let f = Fixture::new(true, Some(json!("400k")));
    for role in ["-l", "-a"] {
        for (written, count) in [("600k", "600000"), ("1M", "1000000"), ("250000", "250000")] {
            let (code, v, said) = f.dry(&["cc", role, "--autocompact", written]);
            assert_eq!(code, 0, "{role} {written}: {said}");
            assert_eq!(
                value_after(&argv(&v), "--autocompact").as_deref(),
                Some(count)
            );
        }
        let (code, v, said) = f.dry(&["glm", role, "--autocompact", "400k"]);
        assert_eq!(code, 0, "{said}");
        let a = argv(&v);
        assert_eq!(value_after(&a, "--autocompact").as_deref(), Some("400000"));
        assert_eq!(settings_window(&a).as_deref(), Some("400000"));
    }
    let (code, v, said) = f.dry(&["cc", "--autocompact", "200k"]);
    assert_eq!(code, 0, "{said}");
    assert!(!has_flag(&v));
    assert!(
        notes(&v)
            .iter()
            .any(|n| n.contains("--autocompact is ignored")),
        "{:?}",
        notes(&v)
    );
    let pairs = moai_cli::session::glm_env(Some(400_000), None);
    assert!(pairs
        .iter()
        .any(|(k, v)| *k == "CLAUDE_CODE_AUTO_COMPACT_WINDOW" && v == "400000"));
    assert_eq!(pairs.len(), moai_cli::session::glm_env(None, None).len());
}

/// AC-3 (REQ-2): a resumed launch with a role and the option carries the window; with no option it
/// carries none; a resume without a role carries none.
#[test]
fn resume() {
    let f = Fixture::new(true, Some(json!("400k")));
    let (code, v, said) = f.dry(&["cc", "-l", "-r", "some-session", "--autocompact", "600k"]);
    assert_eq!(code, 0, "{said}");
    let a = argv(&v);
    assert_eq!(value_after(&a, "--autocompact").as_deref(), Some("600000"));
    assert_eq!(value_after(&a, "--resume").as_deref(), Some("some-session"));
    for args in [
        &["cc", "-l", "-r", "some-session"][..],
        &["cc", "-r", "some-session"][..],
    ] {
        let (code, v, said) = f.dry(args);
        assert_eq!(code, 0, "{said}");
        assert!(!has_flag(&v), "{args:?}");
    }
}

/// AC-4 (REQ-3): the accepted forms and the refused ones, by the option; a refusal names the option
/// and the range and never a profile key.
#[test]
fn value_forms() {
    let f = Fixture::new(true, None);
    for (written, count) in [
        ("100k", "100000"),
        ("400k", "400000"),
        ("400K", "400000"),
        ("1M", "1000000"),
        ("1m", "1000000"),
        ("1000000", "1000000"),
    ] {
        let (code, v, said) = f.dry(&["cc", "-l", "--autocompact", written]);
        assert_eq!(code, 0, "{written}: {said}");
        assert_eq!(
            value_after(&argv(&v), "--autocompact").as_deref(),
            Some(count),
            "{written}"
        );
    }
    for bad in [
        "99k", "99999", "1100k", "2M", "abc", "", "1.5M", "k", "-400k", "400 k",
    ] {
        let option = format!("--autocompact={bad}");
        let (code, _, said) = f.dry(&["cc", "-l", &option]);
        assert_ne!(code, 0, "{bad:?} is refused");
        assert!(said.contains("--autocompact"), "{bad:?}: {said}");
        assert!(said.contains("100000 to 1000000"), "{said}");
        assert!(!said.contains("leader_autocompact"), "{said}");
    }
}

/// AC-5 (REQ-6, REQ-7): a profile that still holds the key, of any JSON type, is read by the reader
/// and by a launch without failure, and the launch carries no window.
#[test]
fn profile_key_ignored() {
    for held in [
        json!("400k"),
        json!("sentinel-word"),
        json!("99k"),
        json!(400000),
        json!(true),
        json!(["400k"]),
    ] {
        let f = Fixture::new(true, Some(held.clone()));
        let (profile, _) = moai_cli::profile::read_profile(&f.project)
            .unwrap_or_else(|e| panic!("{held}: the profile must read: {e}"));
        assert_eq!(
            profile.work_flow.unwrap().leader_autocompact,
            Some(held.clone())
        );
        for host in ["cc", "glm"] {
            for role in ["-l", "-a"] {
                let (code, v, said) = f.dry(&[host, role]);
                assert_eq!(code, 0, "{host} {role} {held}: {said}");
                assert!(!has_flag(&v), "{host} {role} {held}");
            }
        }
    }
}

/// AC-6 (REQ-8): the profile serializer writes no key of its own; a profile without it stays
/// without it and a held key is kept as the user has it.
#[test]
fn profile_key_not_written() {
    let g = Fixture::new(true, None);
    let (profile, _) = moai_cli::profile::read_profile(&g.project).unwrap();
    let written = serde_json::to_value(profile.work_flow.unwrap()).unwrap();
    assert!(written.get("leader_autocompact").is_none(), "{written}");
    let f = Fixture::new(true, Some(json!("600k")));
    let (profile, _) = moai_cli::profile::read_profile(&f.project).unwrap();
    let kept = serde_json::to_value(profile.work_flow.unwrap()).unwrap();
    assert_eq!(kept["leader_autocompact"], json!("600k"));
}

/// AC-6 (REQ-9, kept): on `cc` an exported window variable is named in a note when the launch
/// passes a window, and left as it is; `glm` writes the variable itself and says nothing.
#[test]
fn ambient_variable_note_on_cc_only() {
    let f = Fixture::new(true, None);
    let ambient = [("CLAUDE_CODE_AUTO_COMPACT_WINDOW", "200000")];
    let (code, v, said) = f.dry_with(&["cc", "-l", "--autocompact", "400k"], &ambient);
    assert_eq!(code, 0, "{said}");
    assert!(
        notes(&v)
            .iter()
            .any(|n| n.contains("CLAUDE_CODE_AUTO_COMPACT_WINDOW is set in this environment")),
        "{:?}",
        notes(&v)
    );
    let (_, v, _) = f.dry(&["cc", "-l", "--autocompact", "400k"]);
    assert!(!notes(&v)
        .iter()
        .any(|n| n.contains("is set in this environment")));
    let (_, v, _) = f.dry_with(&["cc", "-l"], &ambient);
    assert!(!notes(&v)
        .iter()
        .any(|n| n.contains("is set in this environment")));
    let (_, v, _) = f.dry_with(&["glm", "-l", "--autocompact", "400k"], &ambient);
    assert!(!notes(&v)
        .iter()
        .any(|n| n.contains("is set in this environment")));
}

/// AC-9 (REQ-1, REQ-2, REQ-5): the dangerous path in a throwaway: the real binary composes a Claude
/// and a GLM leader launch from a temporary project and HOME that still holds the key, with and
/// without the option, and the answers agree.
#[test]
fn throwaway() {
    let f = Fixture::new(true, Some(json!("800k")));
    let (c1, cc, s1) = f.dry(&["cc", "-l"]);
    let (c2, glm, s2) = f.dry(&["glm", "-l"]);
    assert_eq!((c1, c2), (0, 0), "{s1}{s2}");
    assert!(!has_flag(&cc) && !has_flag(&glm));
    let (c3, cc, s3) = f.dry(&["cc", "-l", "--autocompact", "500k"]);
    let (c4, glm, s4) = f.dry(&["glm", "-l", "--autocompact", "500k"]);
    assert_eq!((c3, c4), (0, 0), "{s3}{s4}");
    let (a_cc, a_glm) = (argv(&cc), argv(&glm));
    assert_eq!(
        value_after(&a_cc, "--autocompact").as_deref(),
        Some("500000")
    );
    assert_eq!(
        value_after(&a_glm, "--autocompact").as_deref(),
        Some("500000")
    );
    assert_eq!(settings_window(&a_glm).as_deref(), Some("500000"));
    assert!(value_after(&a_cc, "--settings").is_none());
}
