//! SPEC-20261213-token-saving-rules: `moai cc|glm -l` and `-a` hand the host an auto-compact
//! window (`--autocompact <tokens>`). A leader takes the option, then `work_flow.leader_autocompact`
//! of the project profile, then 1M; a lane takes the option, then 1M; a launch without a role passes
//! none. A GLM launch also writes the window as `CLAUDE_CODE_AUTO_COMPACT_WINDOW`, because the host
//! lets that variable win over the flag. Every case runs in a temporary git project with a
//! temporary HOME and a dry run; no real host is started.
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
    /// A temporary git project; `window` is the profile's `work_flow.leader_autocompact`, none
    /// when `None`, and the profile is not written at all when `profile` is false.
    fn new(profile: bool, window: Option<&str>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("myproj");
        fs::create_dir_all(&project).unwrap();
        assert!(common::git::command()
            .args(["init", "-q"])
            .current_dir(&project)
            .status()
            .unwrap()
            .success());
        if profile {
            let mut file: Value = serde_json::from_str(&repo_profile()).unwrap();
            let work_flow = file["work_flow"].as_object_mut().unwrap();
            work_flow.remove("leader_autocompact");
            if let Some(w) = window {
                work_flow.insert("leader_autocompact".into(), json!(w));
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

/// AC-1 (REQ-1, REQ-2, REQ-3, REQ-5): a leader with a profile value passes that count; a leader
/// without one passes 1M; a lane passes 1M whatever the profile holds; a launch without a role
/// passes none.
#[test]
fn argv_per_role_follows_the_profile_then_one_million() {
    let with = Fixture::new(true, Some("400k"));
    let (code, v, said) = with.dry(&["cc", "-l"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        value_after(&argv(&v), "--autocompact").as_deref(),
        Some("400000")
    );
    let (_, v, _) = with.dry(&["cc", "-a"]);
    assert_eq!(
        value_after(&argv(&v), "--autocompact").as_deref(),
        Some("1000000"),
        "a lane ignores the leader's profile value"
    );
    let (_, v, _) = with.dry(&["cc"]);
    assert!(
        !argv(&v).contains(&"--autocompact".to_string()),
        "no role, no flag: {:?}",
        argv(&v)
    );
    for fixture in [Fixture::new(true, None), Fixture::new(false, None)] {
        let (code, v, said) = fixture.dry(&["cc", "-l"]);
        assert_eq!(code, 0, "{said}");
        assert_eq!(
            value_after(&argv(&v), "--autocompact").as_deref(),
            Some("1000000"),
            "no profile value means 1M"
        );
    }
}

/// AC-2 (REQ-1, REQ-2): the option wins over the profile for a leader and also changes a lane; the
/// host gets the token count whatever form was written.
#[test]
fn option_wins_over_the_profile_and_changes_a_lane() {
    let f = Fixture::new(true, Some("400k"));
    for (written, count) in [("600k", "600000"), ("1M", "1000000"), ("250000", "250000")] {
        let (code, v, said) = f.dry(&["cc", "-l", "--autocompact", written]);
        assert_eq!(code, 0, "{written}: {said}");
        assert_eq!(
            value_after(&argv(&v), "--autocompact").as_deref(),
            Some(count),
            "{written}"
        );
    }
    let (code, v, said) = f.dry(&["cc", "-a", "--autocompact", "200k"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        value_after(&argv(&v), "--autocompact").as_deref(),
        Some("200000")
    );
    // Without a role the option is read and ignored, and the launch says so.
    let (code, v, said) = f.dry(&["cc", "--autocompact", "200k"]);
    assert_eq!(code, 0, "{said}");
    assert!(!argv(&v).contains(&"--autocompact".to_string()));
    assert!(
        notes(&v)
            .iter()
            .any(|n| n.contains("--autocompact is ignored")),
        "{:?}",
        notes(&v)
    );
}

/// AC-3 (REQ-4): a resumed launch with a role carries the same window as a new launch of that role;
/// a resume without a role carries none.
#[test]
fn resume_keeps_the_window_of_its_role() {
    let f = Fixture::new(true, Some("400k"));
    let (code, v, said) = f.dry(&["cc", "-l", "-r", "some-session"]);
    assert_eq!(code, 0, "{said}");
    let a = argv(&v);
    assert_eq!(value_after(&a, "--autocompact").as_deref(), Some("400000"));
    assert_eq!(value_after(&a, "--resume").as_deref(), Some("some-session"));
    let (code, v, said) = f.dry(&["cc", "-r", "some-session"]);
    assert_eq!(code, 0, "{said}");
    assert!(!argv(&v).contains(&"--autocompact".to_string()));
}

/// AC-4 (REQ-6, REQ-7): the accepted forms and the refused ones, by the option and by the profile.
#[test]
fn value_forms_accepted_and_refused_by_option_and_profile() {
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
        assert!(
            said.contains("100000 to 1000000"),
            "the words name the range: {said}"
        );
    }
    for bad in ["99k", "1100k", "abc", "1.5M"] {
        let g = Fixture::new(true, Some(bad));
        let (code, _, said) = g.dry(&["cc", "-l"]);
        assert_ne!(code, 0, "profile {bad:?} is refused");
        assert!(said.contains("leader_autocompact"), "{bad:?}: {said}");
        assert!(
            !said.contains(&format!("\"{bad}\"")),
            "the value read is not printed: {said}"
        );
    }
    // A lane never reads the leader's key, so a bad profile value does not stop a lane.
    let g = Fixture::new(true, Some("abc"));
    let (_, v, _) = g.dry(&["cc", "-a"]);
    assert_eq!(
        value_after(&argv(&v), "--autocompact").as_deref(),
        Some("1000000")
    );
}

/// AC-4 (REQ-7): a hand-written number or other non-text value of the key is refused by the key's
/// name for a leader and never starts it silently on the default window.
#[test]
fn profile_value_that_is_not_text_is_refused_by_the_key_name() {
    for bad in [json!(400000), json!(true), json!(["400k"])] {
        let f = Fixture::new(true, None);
        let path = f
            .project
            .join(moai_cli::PROJECT_STATE_DIR)
            .join("project.yaml");
        let mut file: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        file["work_flow"]["leader_autocompact"] = bad.clone();
        fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        let (code, _, said) = f.dry(&["cc", "-l"]);
        assert_ne!(code, 0, "profile {bad} is refused");
        assert!(said.contains("leader_autocompact"), "{bad}: {said}");
        assert!(said.contains("100000 to 1000000"), "{bad}: {said}");
    }
}

/// AC-5 (REQ-8): a GLM leader carries the window in the settings object and the flag; a GLM lane
/// 1M; a GLM launch without a role keeps the constant.
#[test]
fn glm_env_carries_the_window_in_settings_and_flag() {
    let f = Fixture::new(true, Some("400k"));
    let (code, v, said) = f.dry(&["glm", "-l"]);
    assert_eq!(code, 0, "{said}");
    let a = argv(&v);
    assert_eq!(value_after(&a, "--autocompact").as_deref(), Some("400000"));
    assert_eq!(settings_window(&a).as_deref(), Some("400000"));
    let keys: Vec<String> = serde_json::from_value(v["env_keys"].clone()).unwrap();
    assert!(
        keys.contains(&"CLAUDE_CODE_AUTO_COMPACT_WINDOW".to_string()),
        "{keys:?}"
    );
    let (_, v, _) = f.dry(&["glm", "-a"]);
    let a = argv(&v);
    assert_eq!(value_after(&a, "--autocompact").as_deref(), Some("1000000"));
    assert_eq!(settings_window(&a).as_deref(), Some("1000000"));
    let (_, v, _) = f.dry(&["glm"]);
    let a = argv(&v);
    assert!(!a.contains(&"--autocompact".to_string()));
    assert_eq!(settings_window(&a).as_deref(), Some("1000000"));
    // The pure function that builds the pair list.
    let pairs = moai_cli::session::glm_env(Some(400_000));
    assert!(pairs
        .iter()
        .any(|(k, v)| *k == "CLAUDE_CODE_AUTO_COMPACT_WINDOW" && v == "400000"));
    assert_eq!(
        pairs.len(),
        moai_cli::session::GLM_ENV.len(),
        "only the value changes"
    );
}

/// AC-6 (REQ-9): on `cc` an exported window variable is named in a note and left as it is; with no
/// variable there is no such note; `glm` writes the variable itself and says nothing.
#[test]
fn ambient_variable_note_on_cc_only() {
    let f = Fixture::new(true, None);
    let ambient = [("CLAUDE_CODE_AUTO_COMPACT_WINDOW", "200000")];
    let (code, v, said) = f.dry_with(&["cc", "-l"], &ambient);
    assert_eq!(code, 0, "{said}");
    assert!(
        notes(&v)
            .iter()
            .any(|n| n.contains("CLAUDE_CODE_AUTO_COMPACT_WINDOW is set in this environment")),
        "{:?}",
        notes(&v)
    );
    let (_, v, _) = f.dry(&["cc", "-l"]);
    assert!(!notes(&v)
        .iter()
        .any(|n| n.contains("is set in this environment")));
    let (_, v, _) = f.dry_with(&["glm", "-l"], &ambient);
    assert!(!notes(&v)
        .iter()
        .any(|n| n.contains("is set in this environment")));
}

/// AC-7 (REQ-10): the key is written and read back unchanged through the profile reader, and a
/// profile without it reads as before.
#[test]
fn profile_key_round_trip_through_the_reader() {
    let f = Fixture::new(true, Some("600k"));
    let (profile, _) = moai_cli::profile::read_profile(&f.project).unwrap();
    assert_eq!(
        profile.work_flow.unwrap().leader_autocompact.as_deref(),
        Some("600k")
    );
    let g = Fixture::new(true, None);
    let (profile, _) = moai_cli::profile::read_profile(&g.project).unwrap();
    assert_eq!(profile.work_flow.unwrap().leader_autocompact, None);
    assert_eq!(
        moai_cli::session::profile_leader_window(&f.project),
        Ok(Some(600_000))
    );
    assert_eq!(
        moai_cli::session::profile_leader_window(&g.project),
        Ok(None)
    );
}

/// AC-10 (REQ-1, REQ-8): the dangerous path in a throwaway: the real binary composes a Claude and a
/// GLM leader launch from a temporary project and HOME, and the answers agree on one window.
#[test]
fn throwaway_leader_launches_agree_on_one_window() {
    let f = Fixture::new(true, Some("800k"));
    let (code_cc, cc, said_cc) = f.dry(&["cc", "-l"]);
    let (code_glm, glm, said_glm) = f.dry(&["glm", "-l"]);
    assert_eq!(code_cc, 0, "{said_cc}");
    assert_eq!(code_glm, 0, "{said_glm}");
    let (a_cc, a_glm) = (argv(&cc), argv(&glm));
    assert_eq!(
        value_after(&a_cc, "--autocompact").as_deref(),
        Some("800000")
    );
    assert_eq!(
        value_after(&a_glm, "--autocompact").as_deref(),
        Some("800000")
    );
    assert_eq!(settings_window(&a_glm).as_deref(), Some("800000"));
    assert!(
        value_after(&a_cc, "--settings").is_none(),
        "cc carries no inline settings"
    );
}
