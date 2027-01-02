//! SPEC-20261125-agent-team-session-names (user decision 2026-11-25, reversing D-1 of
//! SPEC-20261124-launcher-retire-role-flags): `moai cc|glm -l|--leader` and `-a|--agent` start a
//! named session in the permission bypass and hand the host the first input `/moai leader` or
//! `/moai agent`. Every case runs in a temporary git project with a temporary HOME; no real host
//! is started (a stub `claude` records its arguments). The advisor tests are the `advisor_` ones
//! (SPEC-20261126-lane-advisor-opt-in: `-a` passes no advisor unless `--advisor` or the user
//! setting asks for one).
//!
//! SPEC-20261125-agent-names-bible replaces the first-free-name pick of `-a` with a pick at
//! random among the free names of a list of 48 Biblical names; its tests are the `bible_` ones.
#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const TOKEN: &str = "dummy-token-for-tests";

/// A temporary git project folder named `name`, and the temporary HOME the launcher sees.
struct Fixture {
    _root: tempfile::TempDir,
    project: PathBuf,
    home: tempfile::TempDir,
    stub: tempfile::TempDir,
    args_file: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join(name);
        fs::create_dir_all(&project).unwrap();
        assert!(common::git::command()
            .args(["init", "-q"])
            .current_dir(&project)
            .status()
            .unwrap()
            .success());
        let stub = tempfile::tempdir().unwrap();
        let args_file = stub.path().join("host-args");
        let script = format!(
            "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\n",
            args_file.display()
        );
        let path = stub.path().join("claude");
        fs::write(&path, script).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        Fixture {
            _root: root,
            project,
            home: tempfile::tempdir().unwrap(),
            stub,
            args_file,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.args(args)
            .current_dir(&self.project)
            .clean_env()
            .env("HOME", self.home.path())
            .env("ANTHROPIC_AUTH_TOKEN", TOKEN)
            .env("PATH", common::git::path_env_with(&[self.stub.path()]));
        cmd
    }

    /// `--dry-run`: the composed command as JSON.
    fn dry(&self, args: &[&str]) -> (i32, Value, String) {
        let mut all = args.to_vec();
        all.push("--dry-run");
        let out = self.command(&all).output().unwrap();
        let v = without_settings(serde_json::from_slice(&out.stdout).unwrap_or(Value::Null));
        (out.status.code().unwrap_or(-1), v, text(&out))
    }

    /// A real launch against the stub host; the arguments the stub received, if it ran.
    fn run(&self, args: &[&str]) -> (Output, Option<Vec<String>>) {
        let out = self.command(args).output().unwrap();
        let seen = fs::read_to_string(&self.args_file)
            .ok()
            .map(|s| s.lines().map(str::to_string).collect());
        (out, seen)
    }

    fn sessions(&self) -> PathBuf {
        moai_cli::session::agent_seq_dir(&self.project).unwrap()
    }

    /// Holds the live lock of `name` for as long as the returned file lives.
    fn hold(&self, name: &str) -> fs::File {
        moai_cli::session::lock_named_live(&self.sessions(), name).unwrap()
    }
}

/// A GLM lane's argv carries one inline `--settings` object (SPEC-20261122-glm-profile). These
/// tests judge the rest of the command, so the pair is taken out of the answer's argv.
fn without_settings(mut v: Value) -> Value {
    if let Some(argv) = v["argv"].as_array_mut() {
        if let Some(at) = argv.iter().position(|a| a == "--settings") {
            argv.drain(at..=at + 1);
        }
    }
    v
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

/// AC-1 (SPEC-20261127-launcher-session-names REQ-3): `-l` and `--leader` name the
/// session `leader-<project name>`, start in the bypass and hand `/moai leader` as the last
/// argument; `--name` replaces the name; `glm` takes the same flags with its own effort.
#[test]
fn ac1_leader_names_the_session_bypasses_and_hands_the_first_input() {
    let f = Fixture::new("myproj");
    for flag in ["-l", "--leader"] {
        let (code, v, said) = f.dry(&["cc", flag]);
        assert_eq!(code, 0, "{flag}: {said}");
        assert_eq!(
            argv(&v),
            [
                "claude",
                "--name",
                "leader-myproj",
                "--model",
                "opus",
                "--effort",
                "medium",
                "--dangerously-skip-permissions",
                "/moai leader"
            ],
            "{flag}"
        );
        assert_eq!(v["name"], "leader-myproj", "{flag}");
    }
    let (code, v, said) = f.dry(&["glm", "-l"]);
    assert_eq!(code, 0, "{said}");
    let a = argv(&v);
    assert_eq!(value_after(&a, "--name").as_deref(), Some("leader-myproj"));
    assert_eq!(value_after(&a, "--effort").as_deref(), Some("medium"));
    assert!(
        a.contains(&"--dangerously-skip-permissions".to_string()),
        "{a:?}"
    );
    assert_eq!(a.last().map(String::as_str), Some("/moai leader"));
    // `--name` is used as given, after the registry's name check.
    let (code, v, said) = f.dry(&["cc", "-l", "--name", "boss-1"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(value_after(&argv(&v), "--name").as_deref(), Some("boss-1"));
    let (code, _, said) = f.dry(&["cc", "-l", "--name", "bad name"]);
    assert_ne!(code, 0, "a name the check refuses stays refused: {said}");
}

/// AC-1 (REQ-4, decisions D-2 and D-3): the project name is the `project_id` of the profile when
/// it is a name a person chose, the folder name of the primary checkout when the id is of the
/// random 26-character form (never the folder of a worktree), reduced to the registry's
/// characters, and short enough that the longest session name fits the registry's 64 characters.
#[test]
fn ac1_the_project_name_comes_from_the_profile_else_the_folder() {
    let f = Fixture::new("some folder.name");
    let (code, v, said) = f.dry(&["cc", "-l"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(v["name"], "leader-some-folder.name", "{said}");
    let state = f.project.join(moai_cli::PROJECT_STATE_DIR);
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("project.yaml"),
        "{\"project_id\": \"demo-id\"}\n",
    )
    .unwrap();
    let (code, v, said) = f.dry(&["cc", "-l"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(v["name"], "leader-demo-id", "{said}");
    let (code, v, said) = f.dry(&["cc", "-a"]);
    assert_eq!(code, 0, "{said}");
    let agent_name = v["name"].as_str().unwrap_or_default().to_string();
    let tail = agent_name
        .strip_prefix("agent-")
        .unwrap_or_else(|| panic!("not `agent-<name>`: {said}"));
    assert!(
        moai_cli::session::AGENT_NAMES.contains(&tail),
        "{tail} is not a name of the list: {said}"
    );
    // A random-form id names no project to a person: the folder name is used.
    fs::write(
        state.join("project.yaml"),
        "{\"project_id\": \"abcdefghijklmnopqrstuvwxyz\"}\n",
    )
    .unwrap();
    assert!(moai_cli::project_id::is_random_form(
        "abcdefghijklmnopqrstuvwxyz"
    ));
    let (code, v, said) = f.dry(&["cc", "-l"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(v["name"], "leader-some-folder.name", "{said}");
    // The longest session name stays within the registry's 64 characters: only the leader name
    // carries the project name now, after `leader-`.
    let long = Fixture::new(&"p".repeat(80));
    for (flag, head) in [("-l", "leader-"), ("-a", "agent-")] {
        let (code, v, said) = long.dry(&["cc", flag]);
        assert_eq!(code, 0, "{said}");
        let name = v["name"].as_str().unwrap().to_string();
        assert!(name.starts_with(head), "{name}");
        assert!(moai_cli::lane_registry::valid_name(&name), "{name}");
    }
    let project = moai_cli::session::project_name(&long.project);
    assert!(
        "leader-".len() + project.len() <= moai_cli::lane_registry::MAX_NAME_LEN,
        "{project}"
    );
    assert!(
        project.len() > 50,
        "the project name is cut only as far as the leader name needs: {project}"
    );
}

/// AC-1 (REQ-4, decision D-2): a worktree of the project gets the project's name, not the
/// folder name of the worktree. A leader does not start there (SPEC-20270101-leader-contract
/// REQ-1): the refusal starts no host.
#[test]
fn ac1_a_worktree_uses_the_primary_checkouts_name() {
    let f = Fixture::new("wtproj");
    let git = |args: &[&str]| {
        assert!(common::git::command()
            .args(args)
            .current_dir(&f.project)
            .status()
            .unwrap()
            .success());
    };
    git(&["config", "user.email", "t@example.invalid"]);
    git(&["config", "user.name", "t"]);
    git(&["commit", "-q", "--allow-empty", "-m", "init"]);
    let wt = f._root.path().join("card-worktree-name");
    git(&["worktree", "add", "-q", wt.to_str().unwrap()]);
    assert_eq!(moai_cli::session::project_name(&wt), "wtproj");
    let out = f
        .command(&["cc", "-l", "--dry-run"])
        .current_dir(&wt)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("linked worktree"), "{}", text(&out));
}

/// AC-2 (REQ-15): a held live lock of `leader-<project name>` refuses the launch and starts no
/// host; once it is free the host starts and receives the first input.
#[test]
fn ac2_a_held_leader_lock_refuses_the_launch() {
    let f = Fixture::new("lockproj");
    let held = f.hold("leader-lockproj");
    let (out, seen) = f.run(&["cc", "-l"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("leader-lockproj"), "{}", text(&out));
    assert!(seen.is_none(), "the host started: {seen:?}");
    drop(held);
    let (out, seen) = f.run(&["cc", "-l"]);
    assert!(out.status.success(), "{}", text(&out));
    let seen = seen.expect("the host ran");
    assert_eq!(
        seen.last().map(String::as_str),
        Some("/moai leader"),
        "{seen:?}"
    );
    assert!(seen.contains(&"leader-lockproj".to_string()), "{seen:?}");
}

/// The list of SPEC-20261125-agent-names-bible D-1, written out here on purpose: the test pins the
/// decided list literally (R-4), so a change of the list changes this test with it.
const BIBLE_NAMES: [&str; 48] = [
    "adam",
    "eve",
    "noah",
    "abraham",
    "sarah",
    "isaac",
    "rebekah",
    "jacob",
    "rachel",
    "leah",
    "joseph",
    "moses",
    "aaron",
    "miriam",
    "joshua",
    "deborah",
    "gideon",
    "samson",
    "ruth",
    "naomi",
    "boaz",
    "hannah",
    "samuel",
    "david",
    "saul",
    "solomon",
    "elijah",
    "elisha",
    "isaiah",
    "jeremiah",
    "ezekiel",
    "daniel",
    "esther",
    "jonah",
    "mary",
    "martha",
    "lazarus",
    "peter",
    "andrew",
    "james",
    "john",
    "thomas",
    "matthew",
    "luke",
    "paul",
    "timothy",
    "lydia",
    "priscilla",
];

/// The clock the registry's leases are measured on, in seconds.
fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Gives `name` a registry entry with a running lease, the way a started session does.
fn register_running(f: &Fixture, name: &str) {
    let registered = Command::new(common::MOAI_BIN)
        .args(["session-register", "--name", name])
        .args(["--mode", "agent"])
        .arg(&f.project)
        .clean_env()
        .env("HOME", f.home.path())
        .env("PATH", common::git::path_env())
        .output()
        .unwrap();
    assert!(registered.status.success(), "{}", text(&registered));
}

/// AC-1 (REQ-1, REQ-5): the list is pinned literally (48 names, lowercase ASCII, no duplicate, none
/// over 9 characters) and the project name keeps room for `leader-`, so every `agent-<name>` and
/// the longest `leader-<project name>` pass the registry's name check within its 64 characters
/// (SPEC-20261127-launcher-session-names REQ-1, REQ-3).
#[test]
fn bible_ac1_the_list_is_pinned_and_every_name_fits_the_registry() {
    let names = &moai_cli::session::AGENT_NAMES[..];
    assert_eq!(names, &BIBLE_NAMES[..], "the list of D-1, in this order");
    assert_eq!(names.len(), 48);
    for n in names {
        assert!(
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase()),
            "{n} is not lowercase ASCII letters"
        );
        assert!(n.len() <= 9, "{n} is longer than 9 characters");
    }
    let unique: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "no name twice");
    // The longest project name the launcher allows still leaves room for `leader-`.
    let long = Fixture::new(&"p".repeat(80));
    let project = moai_cli::session::project_name(&long.project);
    assert_eq!(
        project.len(),
        moai_cli::lane_registry::MAX_NAME_LEN - "leader-".len(),
        "{project}"
    );
    let leader = format!("leader-{project}");
    assert!(
        moai_cli::lane_registry::valid_name(&leader),
        "the registry refuses {leader}"
    );
    assert!(
        leader.len() <= 64,
        "{leader} is {} characters long",
        leader.len()
    );
    for n in names {
        let full = format!("agent-{n}");
        assert!(
            moai_cli::lane_registry::valid_name(&full),
            "the registry refuses {full}"
        );
    }
}

/// AC-2 (REQ-2, REQ-3): with an injected seed the pick reaches exactly the free names, in list
/// order (`seed % free.len()` indexes the free names), and never a name whose live lock is held or
/// whose registry entry has a running lease.
#[test]
fn bible_ac2_the_seeded_pick_reaches_exactly_the_free_names() {
    let names = moai_cli::session::AGENT_NAMES;
    let f = Fixture::new("seedproj");
    let prefix = moai_cli::session::agent_prefix(&f.project);
    let now = now_secs();
    // Every name free: seeds 0..48 reach all 48 names, and the seed indexes the list.
    let mut reached = std::collections::BTreeSet::new();
    for seed in 0..names.len() as u64 {
        let got = moai_cli::session::pick_agent_name_seeded(&f.project, now, seed).unwrap();
        assert_eq!(
            got,
            format!("{prefix}{}", names[seed as usize]),
            "seed {seed}"
        );
        reached.insert(got);
    }
    let all: std::collections::BTreeSet<String> =
        names.iter().map(|n| format!("{prefix}{n}")).collect();
    assert_eq!(reached, all, "the seeds reach every name");
    let wrapped = moai_cli::session::pick_agent_name_seeded(&f.project, now, 48 + 5).unwrap();
    assert_eq!(wrapped, format!("{prefix}{}", names[5]), "the seed wraps");
    // Some names held by a live lock, some by a registry entry with a running lease.
    let locked = [0usize, 7, 8, 47];
    let registered = [1usize, 20, 33];
    let _held: Vec<fs::File> = locked
        .iter()
        .map(|&i| f.hold(&format!("{prefix}{}", names[i])))
        .collect();
    for &i in &registered {
        register_running(&f, &format!("{prefix}{}", names[i]));
    }
    let free: Vec<String> = (0..names.len())
        .filter(|i| !locked.contains(i) && !registered.contains(i))
        .map(|i| format!("{prefix}{}", names[i]))
        .collect();
    assert_eq!(free.len(), 48 - 7);
    let mut seeds: Vec<u64> = (0..2 * free.len() as u64).collect();
    seeds.extend([u64::MAX, u64::MAX - 1, 1 << 40]);
    let mut reached = std::collections::BTreeSet::new();
    for seed in seeds {
        let got = moai_cli::session::pick_agent_name_seeded(&f.project, now, seed).unwrap();
        assert_eq!(
            got,
            free[(seed % free.len() as u64) as usize],
            "seed {seed}"
        );
        reached.insert(got);
    }
    let want: std::collections::BTreeSet<String> = free.iter().cloned().collect();
    assert_eq!(reached, want, "the seeds reach exactly the free names");
}

/// AC-2 (REQ-3): with 47 names held, `moai cc -a --dry-run` prints the one free name.
#[test]
fn bible_ac2_the_binary_takes_the_one_free_name() {
    let f = Fixture::new("onefree");
    let names = moai_cli::session::AGENT_NAMES;
    let free = 29;
    let _held: Vec<fs::File> = names
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != free)
        .map(|(_, n)| f.hold(&format!("agent-{n}")))
        .collect();
    let (code, v, said) = f.dry(&["cc", "-a"]);
    assert_eq!(code, 0, "{said}");
    let want = format!("agent-{}", names[free]);
    assert_eq!(v["name"], want, "{said}");
    assert_eq!(value_after(&argv(&v), "--name"), Some(want), "{said}");
}

/// AC-2 (REQ-2): twenty unseeded picks in one process give at least two different names, so the
/// pick is not the first free name every time.
#[test]
fn bible_ac2_unseeded_picks_vary() {
    let f = Fixture::new("variedproj");
    let now = now_secs();
    let picked: std::collections::BTreeSet<String> = (0..20)
        .map(|_| moai_cli::session::pick_agent_name(&f.project, now).unwrap())
        .collect();
    assert!(picked.len() >= 2, "20 picks gave one name only: {picked:?}");
    let prefix = moai_cli::session::agent_prefix(&f.project);
    for name in &picked {
        let tail = name.strip_prefix(prefix.as_str()).unwrap_or(name.as_str());
        assert!(moai_cli::session::AGENT_NAMES.contains(&tail), "{name}");
    }
}

/// AC-3 (REQ-4): with every listed name held, `-a` starts on a numbered name of the second round.
#[test]
fn bible_ac3_a_used_up_list_starts_on_a_numbered_name() {
    let f = Fixture::new("numberedproj");
    let held: Vec<fs::File> = moai_cli::session::AGENT_NAMES
        .iter()
        .map(|n| f.hold(&format!("agent-{n}")))
        .collect();
    let (code, v, said) = f.dry(&["cc", "-a"]);
    assert_eq!(code, 0, "{said}");
    let picked = v["name"].as_str().unwrap_or_default().to_string();
    let listed = picked
        .strip_prefix("agent-")
        .and_then(|rest| rest.strip_suffix("-2"));
    assert!(
        listed.is_some_and(|n| moai_cli::session::AGENT_NAMES.contains(&n)),
        "{said}"
    );
    assert_eq!(value_after(&argv(&v), "--name"), Some(picked), "{said}");
    let (out, seen) = f.run(&["cc", "-a"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(seen.is_some(), "the host did not start: {}", text(&out));
    drop(held);
}

/// AC-3 (REQ-4): with every name the launcher can give taken, the listed ones held here and the
/// numbered ones owned by another project, `-a` is refused with one message that names `--name`
/// and starts no host; `--name` still works then.
#[test]
fn bible_ac3_a_used_up_list_refuses_and_names_the_name_option() {
    let f = Fixture::new("fullproj");
    let held: Vec<fs::File> = moai_cli::session::AGENT_NAMES
        .iter()
        .map(|n| f.hold(&format!("agent-{n}")))
        .collect();
    let owners = moai_cli::session::machine_names::folder(f.home.path());
    fs::create_dir_all(&owners).unwrap();
    for k in 2..=moai_cli::session::LAST_SUFFIX {
        for n in moai_cli::session::AGENT_NAMES {
            fs::write(
                owners.join(format!("agent-{n}-{k}.owner")),
                "project=elsewhere-project\ntime=1\n",
            )
            .unwrap();
        }
    }
    let (code, _, said) = f.dry(&["cc", "-a"]);
    assert_ne!(code, 0, "{said}");
    assert!(said.contains("--name"), "{said}");
    let (out, seen) = f.run(&["cc", "-a"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("--name"), "{}", text(&out));
    assert!(seen.is_none(), "the host started: {seen:?}");
    let (code, v, said) = f.dry(&["cc", "-a", "--name", "extra"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(v["name"], "extra");
    drop(held);
}

/// AC-4 (REQ-6): `--name` with `-a` is used as given and no name is chosen from the list.
#[test]
fn bible_ac4_name_is_used_as_given() {
    let f = Fixture::new("agentproj");
    let (code, v, said) = f.dry(&["cc", "-a", "--name", "scout"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(v["name"], "scout", "{said}");
    assert_eq!(value_after(&argv(&v), "--name").as_deref(), Some("scout"));
}

/// AC-3 (REQ-6, REQ-11): `-l` and `-a` start in the bypass on both hosts and `--permissions`
/// keeps the host's own prompts; a launch without a role flag is unchanged.
#[test]
fn ac3_role_flags_bypass_and_permissions_keeps_the_prompts() {
    let f = Fixture::new("accessproj");
    for host in ["cc", "glm"] {
        for flag in ["-l", "-a"] {
            let (code, v, said) = f.dry(&[host, flag]);
            assert_eq!(code, 0, "{host} {flag}: {said}");
            let a = argv(&v);
            assert!(
                a.contains(&"--dangerously-skip-permissions".to_string()),
                "{a:?}"
            );
            assert!(!a.contains(&"--permission-mode".to_string()), "{a:?}");
            let (code, v, said) = f.dry(&[host, flag, "--permissions"]);
            assert_eq!(code, 0, "{host} {flag} --permissions: {said}");
            let a = argv(&v);
            assert!(
                !a.contains(&"--dangerously-skip-permissions".to_string()),
                "{a:?}"
            );
            assert!(!a.contains(&"--permission-mode".to_string()), "{a:?}");
        }
    }
    // Without a role flag: no name, no first input; `cc` in auto mode, `glm` in the bypass.
    let (_, v, _) = f.dry(&["cc"]);
    assert_eq!(
        argv(&v),
        [
            "claude",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--permission-mode",
            "auto"
        ]
    );
    let (_, v, _) = f.dry(&["glm"]);
    assert_eq!(
        argv(&v),
        [
            "claude",
            "--model",
            "opus",
            "--effort",
            "medium",
            "--dangerously-skip-permissions"
        ]
    );
}

/// AC-3 (REQ-12): `-l` with `-a`, or a PROMPT with a role flag, is refused with one message and
/// starts no host.
#[test]
fn ac3_a_role_flag_pair_or_a_prompt_with_one_is_refused() {
    let f = Fixture::new("refuseproj");
    for args in [
        &["cc", "-l", "-a"][..],
        &["cc", "--leader", "--agent"][..],
        &["glm", "-a", "-l"][..],
        &["cc", "-l", "do the thing"][..],
        &["cc", "-a", "do the thing"][..],
    ] {
        let (out, seen) = f.run(args);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {}", text(&out));
        assert!(seen.is_none(), "{args:?} started the host: {seen:?}");
        let said = text(&out);
        assert!(
            said.contains("-l") && said.contains("-a"),
            "{args:?}: {said}"
        );
        assert!(
            !said.contains("retired"),
            "{args:?} still says retired: {said}"
        );
    }
}

/// AC-4 (REQ-7, REQ-8): `-l` hands `/moai leader` and `-a` hands `/moai agent` as the host's
/// last argument, one argument each, in a real launch too.
#[test]
fn ac4_the_first_input_is_the_last_host_argument() {
    let f = Fixture::new("inputproj");
    for (flag, input) in [("-l", "/moai leader"), ("-a", "/moai agent")] {
        let (_, v, said) = f.dry(&["cc", flag]);
        let a = argv(&v);
        assert_eq!(a.last().map(String::as_str), Some(input), "{said}");
        assert_eq!(a.iter().filter(|x| x.as_str() == input).count(), 1, "{a:?}");
        let (out, seen) = f.run(&["cc", flag]);
        assert!(out.status.success(), "{flag}: {}", text(&out));
        let seen = seen.expect("the host ran");
        assert_eq!(seen.last().map(String::as_str), Some(input), "{seen:?}");
        let _ = fs::remove_file(&f.args_file);
    }
    // Without a role flag the host gets no first input.
    let (_, v, _) = f.dry(&["cc"]);
    assert!(!argv(&v).iter().any(|a| a.starts_with("/moai")));
}

/// AC-6 (REQ-13): no live text calls the role flags retired and the launcher no longer refuses
/// them. The help text names them with what each does.
#[test]
fn ac6_the_launcher_help_names_the_four_flags() {
    let home = tempfile::tempdir().unwrap();
    for args in [&["cc", "--help"][..], &["glm", "--help"][..]] {
        let out = Command::new(common::MOAI_BIN)
            .args(args)
            .clean_env()
            .env("HOME", home.path())
            .output()
            .unwrap();
        let said = text(&out);
        for want in ["-l, --leader", "-a, --agent"] {
            assert!(said.contains(want), "{args:?} lacks {want}: {said}");
        }
        assert!(!said.contains("retired"), "{args:?}: {said}");
    }
}

/// AC-1 (SPEC-20261210-launcher-name-ownership REQ-1, REQ-2): `-n` is the short form of
/// `--name` on both launchers and plans the same session name.
#[test]
fn ac1_short_n_names_the_same_session_as_the_long_form() {
    let f = Fixture::new("shortnproj");
    for host in ["cc", "glm"] {
        let (code, short, said) = f.dry(&[host, "-n", "agent-probe-check"]);
        assert_eq!(code, 0, "{host} -n: {said}");
        let (code, long, said) = f.dry(&[host, "--name", "agent-probe-check"]);
        assert_eq!(code, 0, "{host} --name: {said}");
        assert_eq!(
            short["name"], long["name"],
            "{host}: the short form plans the same session name"
        );
        assert_eq!(short["name"], "agent-probe-check", "{host}");
        assert!(
            pair(&argv(&short), "--name", "agent-probe-check"),
            "{host}: the host still receives `--name`: {short}"
        );
    }
    // REQ-1 names the legacy `session` command too: its `-n` names the same session.
    let (code, v, said) = f.dry(&["session", "-n", "agent-probe-check"]);
    assert_eq!(code, 0, "legacy session -n: {said}");
    assert_eq!(v["name"], "agent-probe-check", "{said}");
    assert!(
        pair(&argv(&v), "--name", "agent-probe-check"),
        "the host still receives `--name`: {v}"
    );
}

/// AC-1 (REQ-2): `-n` and `--name` carrying two different names in one run are refused before
/// anything starts, with one line naming both spellings.
#[test]
fn ac1_short_n_and_long_name_disagreeing_are_refused_in_one_line() {
    let f = Fixture::new("shortdisagree");
    let (code, _, said) = f.dry(&["cc", "-n", "agent-a", "--name", "agent-b"]);
    assert_ne!(
        code, 0,
        "a disagreement of the two spellings is refused: {said}"
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 1, "one refusal line: {said:?}");
    assert!(lines[0].contains("`-n`"), "the short form is named: {said}");
    assert!(
        lines[0].contains("`--name`"),
        "the long form is named: {said}"
    );
}

/// AC-1 (REQ-2): `-n` and `--name` spelling the same name in one run are accepted, and the
/// launch plans that name once.
#[test]
fn ac1_short_n_and_long_name_spelling_one_name_are_accepted() {
    let f = Fixture::new("shortagree");
    let (code, v, said) = f.dry(&["cc", "-n", "agent-a", "--name", "agent-a"]);
    assert_eq!(code, 0, "equal spellings are accepted: {said}");
    assert_eq!(v["name"], "agent-a", "{said}");
    let a = argv(&v);
    assert_eq!(
        a.iter().filter(|x| x.as_str() == "--name").count(),
        1,
        "one `--name` reaches the host: {a:?}"
    );
    assert!(pair(&a, "--name", "agent-a"), "{a:?}");
}

impl Fixture {
    /// Writes the user launcher settings file the launcher reads from the temporary HOME.
    fn user_launcher(&self, text: &str) {
        let dir = moai_cli::home_root::path(self.home.path()).join("config");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("launcher.yaml"), text).unwrap();
    }
}

fn pair(argv: &[String], flag: &str, value: &str) -> bool {
    argv.windows(2).any(|w| w[0] == flag && w[1] == value)
}

/// SPEC-20261126-lane-advisor-opt-in AC-1 and AC-4 (user decision 2026-11-26): `-a` passes no
/// advisor unless it is asked for, whatever the main model, and its note says how to ask.
#[test]
fn advisor_agent_launch_passes_none_unless_asked() {
    let f = Fixture::new("advproj");
    for args in [
        &["cc", "-a"][..],
        &["cc", "-a", "--model", "fable"][..],
        &["cc", "-a", "--no-advisor"][..],
        &["cc", "-l"][..],
        &["cc"][..],
        &["glm", "-a"][..],
        &["glm", "-l"][..],
    ] {
        let (code, v, said) = f.dry(args);
        assert_eq!(code, 0, "{args:?}: {said}");
        assert!(
            !argv(&v).contains(&"--advisor".to_string()),
            "{args:?} passed an advisor: {said}"
        );
        // No note about an advisor that was passed, or about a default that was left out.
        let notes = v["notes"].to_string();
        assert!(!notes.contains("usage credits"), "{args:?}: {said}");
        assert!(
            !notes.contains("ranks below the main model"),
            "{args:?}: {said}"
        );
    }
    let (_, v, said) = f.dry(&["cc", "-a"]);
    assert!(
        v["notes"]
            .to_string()
            .contains("no advisor unless --advisor [model]"),
        "{said}"
    );
    f.user_launcher(r#"{"launcher":{"advisor":"none"}}"#);
    let (_, v, said) = f.dry(&["cc", "-a"]);
    assert!(!argv(&v).contains(&"--advisor".to_string()), "{said}");
}

/// AC-2 and AC-4: `--advisor` without a model means `opus` wherever it stands, a given model
/// stays, and a main model that ranks above `opus` refuses the launch before a host starts.
#[test]
fn advisor_option_without_a_model_means_opus() {
    let f = Fixture::new("bareproj");
    for args in [
        &["cc", "-a", "--advisor"][..],
        &["cc", "-a", "--advisor", "--name", "mine"][..],
        &["cc", "--advisor", "-a"][..],
        &["cc", "-l", "--advisor"][..],
        &["cc", "--advisor"][..],
    ] {
        let (code, v, said) = f.dry(args);
        assert_eq!(code, 0, "{args:?}: {said}");
        assert!(pair(&argv(&v), "--advisor", "opus"), "{args:?}: {said}");
        assert!(
            v["notes"].to_string().contains("usage credits"),
            "{args:?}: {said}"
        );
    }
    let (_, v, said) = f.dry(&["cc", "-a", "--advisor", "fable"]);
    assert!(pair(&argv(&v), "--advisor", "fable"), "{said}");
    let (out, seen) = f.run(&["cc", "-a", "--model", "fable", "--advisor"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains("advisor must rank at or above"),
        "{}",
        text(&out)
    );
    assert_eq!(seen, None, "a host started");
}

/// AC-4: the launcher help says the model of `--advisor` may be left out.
#[test]
fn advisor_help_says_the_model_may_be_left_out() {
    let f = Fixture::new("helpproj");
    for host in ["cc", "glm"] {
        let said = text(&f.command(&[host, "--help"]).output().unwrap());
        assert!(said.contains("--advisor [<MODEL>]"), "{host}: {said}");
    }
}

/// AC-5 (REQ-28, D-12): `-a` starts the host with the saved agent choice, else the agent row of
/// the default table of its host; `--model` and `--effort` win; `-l` and a launch without a role
/// flag keep their model and effort.
#[test]
fn ac5_agent_model_and_effort_come_from_the_agent_row() {
    let f = Fixture::new("modelproj");
    let (_, v, said) = f.dry(&["cc", "-a"]);
    let a = argv(&v);
    assert!(
        pair(&a, "--model", "claude-sonnet-5-5") && pair(&a, "--effort", "high"),
        "{said}"
    );
    let (_, v, said) = f.dry(&["glm", "-a"]);
    let a = argv(&v);
    assert!(
        pair(&a, "--model", "glm-5.3-flash") && pair(&a, "--effort", "max"),
        "{said}"
    );
    // The options win, each over its own half.
    let (_, v, said) = f.dry(&["cc", "-a", "--model", "opus"]);
    let a = argv(&v);
    assert!(
        pair(&a, "--model", "opus") && pair(&a, "--effort", "high"),
        "{said}"
    );
    let (_, v, said) = f.dry(&["cc", "-a", "--effort", "low"]);
    let a = argv(&v);
    assert!(
        pair(&a, "--model", "claude-sonnet-5-5") && pair(&a, "--effort", "low"),
        "{said}"
    );
    // A choice saved for the agent role is the one `-a` takes.
    f.user_launcher(
        r#"{"launcher":{"models":{"claude":{"agent":{"model":"claude-opus-5-5","effort":"medium"}}}}}"#,
    );
    let (_, v, said) = f.dry(&["cc", "-a"]);
    let a = argv(&v);
    assert!(
        pair(&a, "--model", "claude-opus-5-5") && pair(&a, "--effort", "medium"),
        "{said}"
    );
    // `-l` and a launch without a role flag do not read the agent entry.
    for args in [&["cc", "-l"][..], &["cc"][..]] {
        let (_, v, said) = f.dry(args);
        let a = argv(&v);
        assert!(
            pair(&a, "--model", "opus") && pair(&a, "--effort", "medium"),
            "{args:?}: {said}"
        );
    }
}

/// The text of a repository file with every run of whitespace turned into one space, so a phrase
/// the help goldens wrap over several lines still matches.
fn flat_repo_text(path: &str) -> String {
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let raw = fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()));
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first `len` characters of `text` from byte offset `from`.
fn window(text: &str, from: usize, len: usize) -> String {
    text[from..].chars().take(len).collect()
}

/// Phrases of the old first-free-name pick that no live text may keep.
const OLD_PICK_PHRASES: [&str; 5] = [
    "first free name",
    "first free `",
    "첫 빈 이름",
    "비어 있는 첫 이름",
    "첫 이름",
];

/// AC-5 (REQ-7): each help golden says next to the `-a, --agent` description that the name is
/// chosen at random, and none of them keeps the first-free-name wording.
#[test]
fn bible_ac5_help_says_the_name_is_chosen_at_random() {
    for golden in ["all.txt", "all-dumb.txt", "all-80.txt", "all-60.txt"] {
        let path = format!("tests/fixtures/help/{golden}");
        let flat = flat_repo_text(&path);
        let at: Vec<usize> = flat.match_indices("-a, --agent").map(|(i, _)| i).collect();
        assert!(!at.is_empty(), "{path} has no `-a, --agent` entry");
        for i in at {
            let near = window(&flat, i, 900);
            assert!(
                near.contains("random"),
                "{path}: the `-a, --agent` entry does not say `random`: {near}"
            );
        }
        for old in OLD_PICK_PHRASES {
            assert!(!flat.contains(old), "{path} still says `{old}`");
        }
    }
}

/// SPEC-20261209-lane-name-resume AC-9 (REQ-9, REQ-10, REQ-11): a role launch prints one line
/// naming the resolved configuration folder before the host starts, prints the reason in that
/// line's place when the folder cannot be resolved and goes on, and a dry run prints the same
/// plan — the resume pick and the configuration-folder line included — while making no folder,
/// no file, no lock, and starting no host.
/// Card C-1104 (decision log 342): every `glm` shape — plain, `-l`, `-a` — lists
/// `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS` in its host env list, and no `cc` shape does.
#[test]
fn only_glm_launch_shapes_list_the_host_env() {
    let f = Fixture::new("envproj");
    for (host, passes) in [("cc", false), ("glm", true)] {
        for flags in [&[][..], &["-l"], &["-a"]] {
            let args = [&[host][..], flags].concat();
            let (code, v, said) = f.dry(&args);
            assert_eq!(code, 0, "{args:?}: {said}");
            assert_eq!(
                v["env_keys"]
                    .as_array()
                    .unwrap()
                    .contains(&serde_json::json!("CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS")),
                passes,
                "{args:?}: {}",
                v["env_keys"]
            );
        }
    }
}

/// The value of the variable each started host process saw, for one real launch per shape.
/// `caller` is what the launching environment carries; `None` removes it.
fn host_env_seen(project: &str, host: &str, caller: Option<&str>) -> Vec<String> {
    let f = Fixture::new(project);
    // The stub claude is rewritten for this test only: it records the one env value the
    // host process actually saw.
    let env_file = f.stub.path().join("host-env");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"${{CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS-unset}}\" >> '{}'\nexit 0\n",
        env_file.display()
    );
    let path = f.stub.path().join("claude");
    fs::write(&path, script).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    for flags in [&[][..], &["-l"], &["-a"]] {
        let args = [&[host][..], flags].concat();
        let mut cmd = f.command(&args);
        match caller {
            Some(value) => cmd.env("CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS", value),
            None => cmd.env_remove("CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS"),
        };
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", text(&out));
    }
    let seen = fs::read_to_string(&env_file).unwrap();
    seen.lines().map(str::to_string).collect()
}

/// Card C-1104: a real `cc` launch adds no value of its own.
#[test]
fn the_real_cc_launch_adds_no_host_env_value() {
    assert_eq!(host_env_seen("envnoneproj", "cc", None), ["unset"; 3]);
}

/// Card C-1104: a real `cc` launch leaves the caller's own value untouched.
#[test]
fn the_real_cc_launch_keeps_the_callers_host_env_value() {
    assert_eq!(host_env_seen("envkeepproj", "cc", Some("0")), ["0"; 3]);
}

/// Card C-938 (REQ-1), kept for `glm` by card C-1104: the launcher's `1` overrides the
/// caller's `0`.
#[test]
fn the_real_glm_launch_overrides_the_callers_host_env_value() {
    assert_eq!(host_env_seen("envoverproj", "glm", Some("0")), ["1"; 3]);
}

mod config_folder {
    use super::*;

    /// The environment variable that names the holder session to the `card` commands.
    const HOLDER: &str = "CLAUDE_CODE_SESSION_ID";
    /// The project id of the dry-run fixture's ledger.
    const PROJECT_ID: &str = "config-folder-demo";
    /// What the stub host prints, so the merged terminal text tells the host's output from
    /// the launcher's lines. Only the macOS-only terminal tests read it, so the constant
    /// carries their cfg — Linux clippy counts it dead_code otherwise (C-969).
    #[cfg(target_os = "macos")]
    const MARK: &str = "STUB-HOST-RAN";

    /// The resolved configuration folder of the fixture HOME: the relocation variable does
    /// not count for a temporary HOME (`host_home::resolve`), so the folder is the default
    /// under it.
    fn folder(f: &Fixture) -> String {
        f.home.path().join(".claude").display().to_string()
    }

    /// The unique configuration folder the folder-line tests pin: an absolute
    /// `CLAUDE_CONFIG_DIR` beside `MOAI_ACCOUNT_HOME` naming the temporary HOME, so the
    /// resolved folder is a path no other line of a launch names (the init note names the
    /// HOME's own `.claude`, never this folder).
    fn pinned_folder(f: &Fixture) -> PathBuf {
        f._root.path().join("config-folder-line-pin")
    }

    /// The launcher command with the caller's configuration folder pinned to [`pinned_folder`].
    fn command_with_pinned_folder(f: &Fixture, args: &[&str]) -> Command {
        let mut cmd = f.command(args);
        cmd.env("MOAI_ACCOUNT_HOME", f.home.path())
            .env("CLAUDE_CONFIG_DIR", pinned_folder(f));
        cmd
    }

    /// A well-formed host session id for `n`.
    fn sid(n: u64) -> String {
        format!("{n:08x}-0000-4000-8000-{n:012x}")
    }

    /// Every path under `dir` with its size, sorted; a folder carries its entry count, so
    /// what the command under test created, changed or removed shows.
    fn snapshot(dir: &std::path::Path) -> Vec<(String, u64)> {
        fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, u64)>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for e in entries.flatten() {
                let p = e.path();
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                match fs::symlink_metadata(&p) {
                    Ok(m) if m.is_dir() => {
                        let count = fs::read_dir(&p).map(|d| d.count() as u64).unwrap_or(0);
                        out.push((format!("{rel}/"), count));
                        walk(root, &p, out);
                    }
                    Ok(m) => out.push((rel, m.len())),
                    Err(_) => out.push((rel, u64::MAX)),
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    /// Builds the one qualifying fixture in `f`'s project: a profile, a registered ledger,
    /// the card `C-1` held by `sid(1)`, and the holder's launcher ended under the registry
    /// name `agent-priscilla` (lock file present, unlocked, lease still running).
    fn qualifying_holder(f: &Fixture) {
        let state = f.project.join(moai_cli::PROJECT_STATE_DIR);
        fs::create_dir_all(&state).unwrap();
        fs::write(
            state.join("project.yaml"),
            format!("{{\"schema_version\":2,\"project_id\":\"{PROJECT_ID}\"}}\n"),
        )
        .unwrap();
        moai_cli::ledger::register(f.home.path(), PROJECT_ID).unwrap();
        let card = |session: Option<&str>, args: &[&str]| {
            let mut all = vec!["card"];
            all.extend_from_slice(args);
            all.extend_from_slice(&["--project", f.project.to_str().unwrap()]);
            let mut cmd = Command::new(common::MOAI_BIN);
            cmd.args(&all)
                .current_dir(&f._root)
                .clean_env()
                .env("HOME", f.home.path())
                .env("PATH", common::git::path_env())
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env_remove(HOLDER);
            if let Some(s) = session {
                cmd.env(HOLDER, s);
            }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{}", text(&out));
            let v: Value = serde_json::from_slice(&out.stdout).unwrap();
            v["result"].clone()
        };
        let added = card(
            None,
            &[
                "add", "--title", "t", "--scope", "tests/", "--ac", "fixture",
            ],
        );
        let name = added["name"].as_str().unwrap().to_string();
        card(None, &["ready", &name]);
        card(Some(&sid(1)), &["take", &name]);
        let reg = Command::new(common::MOAI_BIN)
            .arg("session-register")
            .arg(&f.project)
            .args(["--name", "agent-priscilla"])
            .current_dir(&f._root)
            .clean_env()
            .env("HOME", f.home.path())
            .env("PATH", common::git::path_env())
            .env(HOLDER, sid(1))
            .output()
            .unwrap();
        assert!(reg.status.success(), "{}", text(&reg));
        fs::write(f.sessions().join("agent-priscilla.live"), b"").unwrap();
    }

    /// AC-9 (REQ-9, D-5): `-l` and `-a` each print one stderr line with the resolved
    /// configuration folder before the host starts. The folder is pinned, so only the folder
    /// line itself can name it.
    #[test]
    fn a_role_launch_prints_the_resolved_config_folder() {
        let f = Fixture::new("folderproj");
        for flag in ["-l", "-a"] {
            let out = command_with_pinned_folder(&f, &["cc", flag])
                .output()
                .unwrap();
            assert!(out.status.success(), "{flag}: {}", text(&out));
            let seen = fs::read_to_string(&f.args_file)
                .ok()
                .map(|s| s.lines().map(str::to_string).collect::<Vec<_>>());
            assert!(seen.is_some(), "{flag}: the host ran");
            let stderr = String::from_utf8_lossy(&out.stderr);
            let pin = pinned_folder(&f).display().to_string();
            let lines: Vec<&str> = stderr
                .lines()
                .filter(|l| l.starts_with("moai: config folder "))
                .collect();
            assert_eq!(
                lines.len(),
                1,
                "one stderr line names the resolved folder: {stderr:?}"
            );
            assert!(
                lines[0].contains(&pin),
                "the folder line names the pin: {stderr:?}"
            );
        }
    }

    /// AC-9 (REQ-9): the folder line comes before the host's own output — the launcher
    /// prints it before the host starts. On a pseudo terminal both arrive in one stream, in
    /// order (macOS only, the way `tests/launcher_terminal_output.rs` runs its terminal
    /// tests).
    #[cfg(target_os = "macos")]
    #[test]
    fn the_folder_line_is_printed_before_the_host_starts() {
        let f = Fixture::new("orderproj");
        // A stub that prints a mark of its own, so the order in the merged stream is readable.
        let stub = f.stub.path().join("claude");
        fs::write(
            &stub,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\necho {MARK}\n",
                f.args_file.display()
            ),
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut cmd = Command::new("/usr/bin/script");
        cmd.args(["-q", "/dev/null", common::MOAI_BIN, "cc", "-l"])
            .current_dir(&f.project)
            .clean_env()
            .env("HOME", f.home.path())
            .env("ANTHROPIC_AUTH_TOKEN", TOKEN)
            .env("MOAI_ACCOUNT_HOME", f.home.path())
            .env("CLAUDE_CONFIG_DIR", pinned_folder(&f))
            .env("PATH", common::git::path_env_with(&[f.stub.path()]))
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        let out = cmd.output().unwrap();
        let merged = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        let pin = pinned_folder(&f).display().to_string();
        let at = merged
            .find(&pin)
            .unwrap_or_else(|| panic!("the folder line is printed: {merged}"));
        let mark = merged
            .find(MARK)
            .unwrap_or_else(|| panic!("the host ran: {merged}"));
        assert!(at < mark, "the folder line comes first: {merged}");
    }

    /// AC-9 (REQ-10): a configuration folder that cannot be resolved prints the reason in the
    /// line's place, and the line itself stops nothing: the launch goes on to its own checks,
    /// which answer as they did before — an empty or relative `CLAUDE_CONFIG_DIR` is refused
    /// by the user-scope settings gate, the refusal it already gave before this change.
    #[test]
    fn an_unresolvable_folder_prints_the_reason_and_todays_refusal_stands() {
        let f = Fixture::new("unresolvableproj");
        let mut cmd = f.command(&["cc", "-l"]);
        // Beside `MOAI_ACCOUNT_HOME` naming the temporary HOME, a relative
        // `CLAUDE_CONFIG_DIR` is refused by the resolver (`host_home::variable_dir`) and
        // by the settings gate after it.
        cmd.env("MOAI_ACCOUNT_HOME", f.home.path())
            .env("CLAUDE_CONFIG_DIR", "claude-config-relative");
        let out = cmd.output().unwrap();
        assert_ne!(out.status.code(), Some(0), "{}", text(&out));
        let stderr = String::from_utf8_lossy(&out.stderr);
        let reason = stderr
            .lines()
            .find(|l| l.starts_with("moai: config folder cannot be resolved"))
            .unwrap_or_else(|| panic!("the line names the reason: {stderr:?}"));
        assert!(
            reason.contains("CLAUDE_CONFIG_DIR"),
            "the reason names the variable: {reason}"
        );
        assert!(
            !reason.contains(&folder(&f)),
            "no folder is named where the reason stands: {stderr:?}"
        );
        assert!(
            stderr.contains("user-scope claude settings refused"),
            "the refusal is today's settings gate, not the line: {stderr:?}"
        );
    }

    /// `--dry-run` with the pinned configuration folder: the composed plan as JSON on stdout,
    /// the launcher's stderr beside it.
    fn dry_pinned(f: &Fixture, args: &[&str]) -> (i32, Value, String) {
        let mut all = args.to_vec();
        all.push("--dry-run");
        let out = command_with_pinned_folder(f, &all).output().unwrap();
        let v = without_settings(serde_json::from_slice(&out.stdout).unwrap_or(Value::Null));
        (
            out.status.code().unwrap_or(-1),
            v,
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// AC-9 (REQ-11): the dry run prints the same plan — the resume pick and the
    /// configuration-folder line included — while making no folder, no file, no lock, and
    /// starting no host.
    #[test]
    fn a_dry_run_prints_the_plan_and_makes_nothing() {
        let f = Fixture::new("dryplanproj");
        qualifying_holder(&f);
        // Every launcher name is locked except `agent-noah`, so today's fresh pick has
        // exactly one name and can never land on the holder's name by chance.
        let _locked: Vec<fs::File> = moai_cli::session::AGENT_NAMES
            .iter()
            .map(|n| format!("agent-{n}"))
            .filter(|name| name != "agent-noah" && name != "agent-priscilla")
            .map(|name| moai_cli::session::lock_named_live(&f.sessions(), &name).unwrap())
            .collect();
        let sessions = f.sessions();
        let home_before = snapshot(f.home.path());
        let sessions_before = snapshot(&sessions);
        let (code, v, stderr) = dry_pinned(&f, &["cc", "-a"]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(
            v["name"], "agent-priscilla",
            "the plan resumes the holder: {stderr}"
        );
        let a = argv(&v);
        let at = a
            .iter()
            .position(|x| x == "--resume")
            .unwrap_or_else(|| panic!("no --resume in the plan: {stderr}"));
        assert_eq!(a[at + 1], sid(1), "the holder session id: {stderr}");
        let pin = pinned_folder(&f).display().to_string();
        assert!(
            stderr.contains(&pin),
            "the folder line is in the plan: {stderr:?}"
        );
        let lines: Vec<&str> = stderr
            .lines()
            .filter(|l| l.contains("agent-priscilla"))
            .collect();
        assert_eq!(
            lines.len(),
            1,
            "one stderr line names the resume: {stderr:?}"
        );
        let line = lines[0];
        assert!(line.contains("C-1"), "the card is named: {line}");
        assert!(line.contains("active"), "the state is named: {line}");
        assert!(
            !f.args_file.exists(),
            "no host started: {}",
            fs::read_to_string(&f.args_file).unwrap_or_default()
        );
        assert_eq!(
            home_before,
            snapshot(f.home.path()),
            "the dry run wrote nothing into the HOME"
        );
        assert_eq!(
            sessions_before,
            snapshot(&sessions),
            "the dry run wrote nothing into the registry"
        );
        let machine_wide = moai_cli::session::machine_names::folder(f.home.path());
        assert!(
            !machine_wide.exists(),
            "the dry run took no machine-wide lock: {}",
            machine_wide.display()
        );
    }
}
