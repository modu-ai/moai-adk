//! SPEC-20261208-improvement-participation: the recorded answer, and what a panic does for a
//! participating user at a terminal. Every case runs the built binary with a temporary HOME and
//! a fake `gh`; the real HOME is never read or written and nothing leaves the machine. The panic
//! comes from `MOAI_TEST_PANIC`, a file holding the message, which only a debug build reads.

#![cfg(unix)]

mod common;

use common::pty::{Screen, Terminal};
use common::CleanEnv as _;
use moai_cli::participation::checked_block;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::SystemTime,
};
use tempfile::TempDir;

const EXE: &str = common::MOAI_BIN;
const NEW_ISSUE: &str = "https://github.com/modu-ai/moai-adk/issues/new";
const FILE: &str = "config/participation.yaml";

const FAKE_GH: &str = r#"#!/bin/sh
dir=${0%/*}
printf '%s\n' "$*" >> "$dir/calls"
if [ "$1" = auth ]; then
    if [ -f "$dir/signed-out" ]; then exit 1; fi
    exit 0
fi
if [ "$1 $2" = "issue create" ]; then
    printf 'GH_REPO=%s GH_HOST=%s\n' "${GH_REPO-unset}" "${GH_HOST-unset}" > "$dir/env"
    cat > "$dir/body"
    if [ -f "$dir/slow" ]; then exec sleep 30; fi
    if [ -f "$dir/fail" ]; then exit 1; fi
    echo "https://github.com/modu-ai/moai-adk/issues/1"
fi
"#;

struct World {
    _dir: TempDir,
    home: PathBuf,
    project: PathBuf,
    gh: PathBuf,
}

impl World {
    fn new() -> World {
        let dir = TempDir::new().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let home = root.join("quincyhome");
        let project = root.join("Acme-Secret-Project");
        let gh = root.join("fake-bin");
        for p in [&home, &project, &gh] {
            fs::create_dir(p).unwrap();
        }
        fs::create_dir(moai_cli::home_root::path(&home)).unwrap();
        let exe = gh.join("gh");
        fs::write(&exe, FAKE_GH).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        World {
            _dir: dir,
            home,
            project,
            gh,
        }
    }

    fn state_file(&self) -> PathBuf {
        moai_cli::home_root::path(&self.home).join(FILE)
    }

    fn path_with_gh(&self) -> String {
        common::git::path_env_with(&[&self.gh])
    }

    /// `moai <args>` with pipes, as a script runs it.
    fn call(&self, args: &[&str]) -> (i32, Value, String) {
        let out = Command::new(EXE)
            .args(args)
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", common::git::path_env())
            .current_dir(&self.project)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn join(&self) {
        let (code, json, err) = self.call(&["participation", "on"]);
        assert_eq!(code, 0, "{json} {err}");
    }

    /// A panicking `moai <args>` at a terminal, with `message` as the panic text.
    fn terminal(&self, message: &str, args: &[&str]) -> Terminal {
        let file = self.gh.join("panic-message");
        fs::write(&file, message).unwrap();
        Terminal::new(EXE)
            .args(args)
            .cwd(&self.project)
            .env("HOME", &self.home)
            .env("PATH", self.path_with_gh())
            .env("MOAI_LANG", "en")
            .env("MOAI_TEST_PANIC", &file)
    }

    fn panic(&self, message: &str, answer: &str) -> Screen {
        self.terminal(message, &["card", "note"])
            .answer(answer)
            .run()
    }

    fn gh_calls(&self) -> Vec<String> {
        fs::read_to_string(self.gh.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn creates(&self) -> usize {
        self.gh_calls()
            .iter()
            .filter(|c| c.starts_with("issue create"))
            .count()
    }

    fn flag(&self, name: &str) {
        fs::write(self.gh.join(name), "").unwrap();
    }
}

/// The part of a screen from the draft on; today's panic message is above it.
fn draft_part(screen: &Screen) -> &str {
    let at = screen
        .text
        .find("Title: ")
        .unwrap_or_else(|| panic!("no draft on screen:\n{}", screen.text));
    &screen.text[at..]
}

fn no_draft(w: &World, screen: &Screen, case: &str) {
    assert_eq!(screen.code, Some(101), "{case}: {}", screen.text);
    assert!(
        screen.text.contains("a plain failure"),
        "{case}: {}",
        screen.text
    );
    for unwanted in ["Title: ", "[y/N]", NEW_ISSUE] {
        assert!(!screen.text.contains(unwanted), "{case}: {}", screen.text);
    }
    assert_eq!(w.gh_calls(), Vec::<String>::new(), "{case}");
}

// --- consent (AC-4) ----------------------------------------------------------------------

#[test]
fn consent_is_recorded_shown_and_changed() {
    let w = World::new();
    let (code, json, err) = w.call(&["participation"]);
    assert_eq!(code, 0, "{json} {err}");
    assert_eq!(json["result"]["recorded"], Value::Null, "{json}");
    assert!(!w.state_file().exists(), "a status read writes nothing");

    for (word, recorded) in [("on", "on"), ("off", "off"), ("on", "on")] {
        let (code, json, err) = w.call(&["participation", word]);
        assert_eq!(code, 0, "{json} {err}");
        assert_eq!(json["result"]["written"], true, "{json}");
        let (_, json, _) = w.call(&["participation"]);
        assert_eq!(json["result"]["recorded"], recorded, "{json}");
    }
}

#[test]
fn consent_if_absent_keeps_a_recorded_answer() {
    let w = World::new();
    let (_, json, _) = w.call(&["participation", "off", "--if-absent"]);
    assert_eq!(json["result"]["written"], true, "{json}");
    let before = fs::read(w.state_file()).unwrap();
    let (code, json, _) = w.call(&["participation", "on", "--if-absent"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["result"]["written"], false, "{json}");
    assert_eq!(json["result"]["reason"], "exists", "{json}");
    assert_eq!(fs::read(w.state_file()).unwrap(), before);
}

#[test]
fn consent_creates_no_home_state_folder() {
    let w = World::new();
    fs::remove_dir(moai_cli::home_root::path(&w.home)).unwrap();
    let (code, json, err) = w.call(&["participation", "on"]);
    assert_eq!(code, 0, "{json} {err}");
    assert_eq!(json["result"]["written"], false, "{json}");
    assert_eq!(json["result"]["reason"], "no_home_state", "{json}");
    assert!(!moai_cli::home_root::path(&w.home).exists());
}

#[test]
fn consent_file_that_is_a_link_a_folder_or_broken_is_never_written() {
    for kind in ["link", "folder", "broken"] {
        let w = World::new();
        let file = w.state_file();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let target = w.home.join("elsewhere");
        match kind {
            "link" => {
                fs::write(&target, r#"{"participation":{"enabled":true}}"#).unwrap();
                symlink(&target, &file).unwrap();
            }
            "folder" => fs::create_dir(&file).unwrap(),
            _ => fs::write(&file, "not json").unwrap(),
        }
        let (code, json, _) = w.call(&["participation", "on"]);
        assert_eq!(code, 1, "{kind}: {json}");
        let (_, json, _) = w.call(&["participation"]);
        assert_eq!(json["result"]["recorded"], Value::Null, "{kind}: {json}");
        if kind == "broken" {
            assert_eq!(fs::read_to_string(&file).unwrap(), "not json");
        }
        no_draft(&w, &w.panic("a plain failure", "y\n"), kind);
    }
}

// --- silence (AC-5) ----------------------------------------------------------------------

#[test]
fn silent_without_a_recorded_yes() {
    let w = World::new();
    no_draft(&w, &w.panic("a plain failure", "y\n"), "no answer recorded");
    assert!(!w.state_file().exists());
    w.call(&["participation", "off"]);
    let before = fs::read(w.state_file()).unwrap();
    no_draft(&w, &w.panic("a plain failure", "y\n"), "recorded no");
    assert_eq!(fs::read(w.state_file()).unwrap(), before);
}

#[test]
fn silent_when_the_run_is_not_interactive() {
    let w = World::new();
    w.join();
    let before = fs::read(w.state_file()).unwrap();
    let args = ["card", "note"];
    let run = |t: Terminal| t.answer("y\n").run();
    let term = || w.terminal("a plain failure", &args);

    let piped_in = run(term().stdin_not_a_terminal());
    no_draft(&w, &piped_in, "stdin is not a terminal");

    let piped_err = term().stderr_not_a_terminal().answer("y\n").run();
    assert_eq!(piped_err.code, Some(101));
    assert!(
        !piped_err.stderr.contains("Title: "),
        "{}",
        piped_err.stderr
    );
    assert_eq!(w.gh_calls(), Vec::<String>::new());

    for (name, value) in [
        ("CI", "true"),
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_CHILD_SESSION", "1"),
        ("MOAI_OUTPUT", "quiet"),
    ] {
        no_draft(&w, &run(term().env(name, value)), name);
    }
    no_draft(
        &w,
        &run(w.terminal("a plain failure", &["card", "list", "--json"])),
        "--json",
    );
    no_draft(
        &w,
        &run(w.terminal("a plain failure", &["hook-dispatch"])),
        "hook",
    );
    assert_eq!(fs::read(w.state_file()).unwrap(), before);
}

// --- the draft (AC-6) ---------------------------------------------------------------------

#[test]
fn draft_holds_no_path_value_secret_name_or_argument() {
    let w = World::new();
    w.join();
    // Built at run time, so no token-shaped text sits in the repository.
    let prefix = moai_cli::redact::secret_shapes()
        .into_iter()
        .find(|s| s.starts_with("gh"))
        .unwrap();
    let token = format!("{prefix}abcdefghijklmnopqrstuvwx");
    let message = format!(
        "failed in Acme-Secret-Project for zelda-user quincyhome with env hunter2value \
         token {token} mail someone@example.org value \"Private Customer\" key=topsecret \
         at /Users/zelda/Secret Client/notes.md\nsecond-line-never-shown"
    );
    let screen = w
        .terminal(&message, &["card", "note", "C-1", "--body", "ARGVALUE123"])
        .env("USER", "zelda-user")
        .env("MY_SETTING", "hunter2value")
        .answer("n\n")
        .run();
    let draft = draft_part(&screen);
    for secret in [
        "Acme-Secret-Project",
        "zelda",
        "quincyhome",
        "hunter2value",
        token.as_str(),
        "someone@example.org",
        "Private Customer",
        "topsecret",
        "Secret Client",
        "notes.md",
        "second-line-never-shown",
        "ARGVALUE123",
        "C-1",
    ] {
        assert!(!draft.contains(secret), "{secret} is in:\n{draft}");
    }
    assert!(draft.contains("\nCommand: card note\n"), "{draft}");
    assert!(
        draft.contains("\nLocation: src/participation.rs:"),
        "{draft}"
    );
    assert!(draft.contains("\nmoai version: "), "{draft}");
    assert!(draft.contains("\nOS: "), "{draft}");
    assert!(draft.contains("\nError: failed in "), "{draft}");
}

#[test]
fn draft_error_line_is_at_most_300_characters() {
    let w = World::new();
    w.join();
    let screen = w.panic(&"word ".repeat(200), "n\n");
    let line = draft_part(&screen)
        .lines()
        .find_map(|l| l.strip_prefix("Error: "))
        .unwrap();
    assert!(line.chars().count() <= 300, "{}", line.chars().count());
}

// --- sending (AC-7) -----------------------------------------------------------------------

#[test]
fn send_only_on_yes() {
    for answer in ["n\n", "\n", "nope\n"] {
        let w = World::new();
        w.join();
        let screen = w.panic("a plain failure", answer);
        assert_eq!(screen.code, Some(101), "{}", screen.text);
        assert!(screen.text.contains("[y/N] "), "{}", screen.text);
        assert!(
            screen
                .text
                .contains("public repository github.com/modu-ai/moai-adk"),
            "{}",
            screen.text
        );
        assert_eq!(w.creates(), 0, "{answer:?}: {:?}", w.gh_calls());
    }
}

#[test]
fn send_runs_gh_once_with_the_shown_body() {
    let w = World::new();
    w.join();
    let screen = w
        .terminal("a plain failure", &["card", "note"])
        .env("GH_REPO", "someone/else")
        .env("GH_HOST", "example.org")
        .answer("y\n")
        .run();
    assert_eq!(screen.code, Some(101), "{}", screen.text);
    assert_eq!(w.creates(), 1, "{:?}", w.gh_calls());
    let create = w
        .gh_calls()
        .into_iter()
        .find(|c| c.starts_with("issue create"))
        .unwrap();
    assert!(
        create.contains("--repo github.com/modu-ai/moai-adk"),
        "{create}"
    );
    assert!(create.contains("--body-file -"), "{create}");
    assert_eq!(
        fs::read_to_string(w.gh.join("env")).unwrap(),
        "GH_REPO=unset GH_HOST=unset\n"
    );
    let body = fs::read_to_string(w.gh.join("body")).unwrap();
    assert!(body.starts_with("moai version: "), "{body}");
    assert!(
        draft_part(&screen).contains(&body),
        "{body}\n{}",
        screen.text
    );
    assert!(
        screen
            .text
            .contains("https://github.com/modu-ai/moai-adk/issues/1"),
        "{}",
        screen.text
    );
}

// --- what goes wrong (AC-8) ---------------------------------------------------------------

#[test]
fn failure_without_gh_or_signed_out_shows_the_address_and_asks_nothing() {
    for case in ["missing", "signed-out"] {
        let w = World::new();
        w.join();
        if case == "missing" {
            fs::remove_file(w.gh.join("gh")).unwrap();
        } else {
            w.flag("signed-out");
        }
        let screen = w
            .terminal("a plain failure", &["card", "note"])
            .env("PATH", w.gh.display().to_string())
            .run();
        assert_eq!(screen.code, Some(101), "{case}: {}", screen.text);
        assert!(draft_part(&screen).contains(NEW_ISSUE), "{}", screen.text);
        assert!(!screen.text.contains("[y/N]"), "{case}: {}", screen.text);
        assert_eq!(w.creates(), 0, "{case}");
    }
}

#[test]
fn failure_of_gh_is_reported_and_not_retried() {
    for case in ["fail", "slow"] {
        let w = World::new();
        w.join();
        w.flag(case);
        let screen = w
            .terminal("a plain failure", &["card", "note"])
            .env("MOAI_TEST_GH_TIMEOUT_MS", "2000")
            .answer("y\n")
            .run();
        assert_eq!(screen.code, Some(101), "{case}: {}", screen.text);
        assert!(
            screen.text.contains("may not have been created"),
            "{case}: {}",
            screen.text
        );
        assert!(screen.text.contains(NEW_ISSUE), "{case}: {}", screen.text);
        assert_eq!(w.creates(), 1, "{case}: {:?}", w.gh_calls());
    }
}

#[test]
fn failure_already_shown_is_not_shown_again() {
    let w = World::new();
    w.join();
    draft_part(&w.panic("a plain failure", "n\n"));
    let again = w.panic("a plain failure", "y\n");
    assert_eq!(again.code, Some(101), "{}", again.text);
    assert!(!again.text.contains("Title: "), "{}", again.text);
    assert_eq!(w.creates(), 0, "{:?}", w.gh_calls());
    // Another failure is still offered.
    draft_part(&w.panic("a different failure", "n\n"));
    let (_, json, _) = w.call(&["participation"]);
    assert_eq!(json["result"]["recorded"], "on", "{json}");
}

#[test]
fn failure_of_a_draft_that_cannot_be_recorded_keeps_the_exit_code() {
    let w = World::new();
    w.join();
    let config = w.state_file().parent().unwrap().to_path_buf();
    fs::set_permissions(&config, fs::Permissions::from_mode(0o500)).unwrap();
    let screen = w.panic("a plain failure", "n\n");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(screen.code, Some(101), "{}", screen.text);
    assert_eq!(w.creates(), 0);
}

// --- the environment block (SPEC-20261213-issue-environment-block) --------------------------

use moai_cli::participation::facts::{self, Observed, Probe, ProfileRead, ProjectTraces, System};

/// A fake tool in the fake folder that records its call with the shell's own redirection.
fn tool(w: &World, name: &str, body: &str) {
    let exe = w.gh.join(name);
    let script = format!(
        "#!/bin/sh\ndir=${{0%/*}}\nprintf '%s %s\\n' {name} \"$*\" >> \"$dir/probes\"\n{body}\n"
    );
    fs::write(&exe, script).unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
}

fn probes(w: &World) -> Vec<String> {
    fs::read_to_string(w.gh.join("probes"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// The environment block of the draft on `screen`.
fn block_of(screen: &Screen) -> &str {
    let draft = draft_part(screen);
    let start = draft
        .find("moai version: ")
        .unwrap_or_else(|| panic!("no block:\n{draft}"));
    let end = draft
        .find("\n\nCommand: ")
        .unwrap_or_else(|| panic!("no blank line before the command:\n{draft}"));
    &draft[start..end]
}

fn value<'a>(block: &'a str, key: &str) -> &'a str {
    let prefix = format!("{key}: ");
    block
        .lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("no `{key}` line in:\n{block}"))
}

fn keys(block: &str) -> Vec<&str> {
    block
        .lines()
        .map(|l| l.split_once(": ").map_or(l, |(key, _)| key))
        .collect()
}

/// A token-shaped text built at run time, so none sits in the repository.
fn token() -> String {
    let prefix = moai_cli::redact::secret_shapes()
        .into_iter()
        .find(|s| s.starts_with("gh"))
        .unwrap();
    format!("{prefix}abcdefghijklmnopqrstuvwx")
}

/// What must appear nowhere in a block that was built from planted input.
fn assert_nothing_planted(text: &str, token: &str) {
    for planted in [
        "zelda",
        "Zelda",
        "quincyhome",
        "Acme-Secret-Project",
        "Secret Client",
        "/Users",
        "/home",
        "tokensecret",
        "example",
        ":8443",
        token,
    ] {
        assert!(!text.contains(planted), "{planted} is in:\n{text}");
    }
}

/// AC-2 (REQ-3, REQ-4): a user name, HOME, a project name, a token and paths planted in the
/// profile, the settings, the recorded language, the locale, SHELL, the API address and the
/// tools' own output stay out of the block.
#[test]
fn issue_block_leaks_nothing_planted_in_what_moai_reads() {
    let w = World::new();
    w.join();
    let token = token();
    fs::create_dir(w.project.join(".git")).unwrap();
    let moai = w.project.join(moai_cli::state_root::MOAI_DIR);
    fs::create_dir(&moai).unwrap();
    let profile = serde_json::json!({
        "schema_version": 1,
        "project_id": "zelda-project",
        "purpose": "Zelda private purpose",
        "tools": ["rust"],
        "development_methods": ["sdd"],
        "hosts": ["claude"],
        "detected": {
            "project_kind": "existing",
            "manifests": [],
            "languages": ["Acme-Secret-Project", token, "rust", "zelda-user"],
            "lsp": [],
            "mcp_servers": [],
            "databases": [],
        },
        "work_flow": {"flow": "next-flow", "integration_branch": "zelda-branch"},
    });
    fs::write(moai.join("project.yaml"), profile.to_string()).unwrap();
    let claude = w.project.join(".claude");
    fs::create_dir(&claude).unwrap();
    fs::write(
        claude.join("settings.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":".claude/hooks/moai/zelda.sh"}]}]}}"#,
    )
    .unwrap();
    fs::write(
        w.state_file().parent().unwrap().join("language.yaml"),
        "language:\n  conversation_language: ko-zelda\n",
    )
    .unwrap();
    tool(
        &w,
        "git",
        &format!("echo \"git version 2.50.1 (zelda /Users/zelda/Secret Client {token})\""),
    );
    tool(
        &w,
        "claude",
        "echo \"2.1.346 (Claude Code) zelda /Users/zelda\"",
    );
    tool(&w, "moai", "echo \"moai /Users/zelda/Secret (rust)\"");

    let screen = w
        .terminal("a plain failure", &["card", "note"])
        .env("USER", "zelda-user")
        .env("SHELL", "/Users/zelda/Secret Client/bin/zelda-shell")
        .env(
            "ANTHROPIC_BASE_URL",
            "https://zelda:tokensecret@zelda.example:8443/Users/zelda",
        )
        .env("LANG", "zelda_ZZ.UTF-8@quincyhome")
        .env("CARGO_HOME", "/Users/zelda/.cargo")
        .answer("n\n")
        .run();
    let block = block_of(&screen);
    assert_nothing_planted(draft_part(&screen), &token);
    assert_eq!(keys(block), facts::KEYS, "{block}");
    assert_eq!(value(block, "Shell"), "other", "{block}");
    assert_eq!(value(block, "git"), "2.50.1", "{block}");
    assert_eq!(value(block, "Claude Code"), "2.1.346", "{block}");
    assert_eq!(value(block, "API endpoint"), "other", "{block}");
    assert_eq!(value(block, "PATH moai"), "go", "{block}");
    assert!(
        value(block, "v3 traces").ends_with("project none, project hooks 1"),
        "{block}"
    );
    assert_eq!(value(block, "Earlier state folder"), "absent", "{block}");
    assert_eq!(
        value(block, "Project"),
        "languages rust, other 3; flow next-flow",
        "{block}"
    );
    assert_eq!(value(block, "Language"), "unknown", "{block}");
}

/// AC-2: the sources this platform cannot plant (the OS release files) and every other field,
/// given straight to the renderer.
#[test]
fn issue_block_leaks_nothing_from_any_observed_field() {
    let token = token();
    let planted = "zelda /Users/zelda Acme-Secret-Project quincyhome tokensecret";
    let observed = Observed {
        version: "4.2650.1",
        os: "linux",
        arch: "x86_64",
        system: System::Linux {
            release: Some(format!(
                "ID=zelda\nVERSION_ID=\"/home/zelda\"\nNAME=\"{planted}\"\nHOSTNAME=example\n"
            )),
            kernel: Some(format!("{planted} microsoft")),
        },
        build_note: "local build 5 (MOAI_LOCAL_BUILD)",
        build_commit: None,
        exe: Some("/home/quincyhome/zelda/moai".into()),
        home: Some("/home/quincyhome".into()),
        cargo_home: Some("/home/zelda/.cargo".into()),
        shell: Some(format!("/home/zelda/{token}")),
        git: Probe::Output(format!("git version {planted} {token}")),
        claude: Probe::Output(token.clone()),
        base_url: Some(format!("https://{token}.zelda.example:8443/zelda")),
        path_moai: Some(planted.into()),
        home_verdict: Some(planted.into()),
        project_traces: Some(ProjectTraces {
            verdict: planted.into(),
            hooks: Some(2),
        }),
        earlier: Some(true),
        profile: ProfileRead::Read {
            languages: vec![planted.into(), token.clone()],
            flow: Some(planted.into()),
        },
        recorded_language: Some(planted.into()),
        locale: Some(planted.into()),
    };
    let block = facts::render(&observed);
    assert_nothing_planted(&block, &token);
    assert_eq!(keys(&block), facts::KEYS, "{block}");
    assert_eq!(value(&block, "OS"), "linux wsl other unknown x86_64");
}

/// AC-3 (REQ-5, REQ-6, REQ-7): a tool that is missing, fails, prints something else or hangs
/// gives `unknown` with its reason, and no value is guessed.
#[test]
fn issue_block_unknown_for_a_missing_failing_odd_or_hung_tool() {
    for case in ["missing", "failing", "odd", "hung"] {
        let w = World::new();
        w.join();
        let want = match case {
            "missing" => "unknown (not found)",
            "failing" => {
                tool(&w, "git", "echo 'git version 2.50.1'; exit 1");
                tool(&w, "claude", "echo '2.1.346 (Claude Code)'; exit 1");
                "unknown (unreadable)"
            }
            "odd" => {
                tool(&w, "git", "echo 'git version latest'");
                tool(&w, "claude", "echo 'Claude Code'");
                "unknown (unreadable)"
            }
            _ => {
                // git leaves a child of its own behind: the whole group has to be stopped.
                tool(
                    &w,
                    "git",
                    "/bin/sleep 30 &\necho $! > \"$dir/grandchild\"\nwait\necho 'git version 2.50.1'",
                );
                tool(&w, "claude", "/bin/sleep 30\necho '2.1.346 (Claude Code)'");
                "unknown (timeout)"
            }
        };
        let path = if case == "missing" {
            w.gh.display().to_string()
        } else {
            w.path_with_gh()
        };
        let screen = w
            .terminal("a plain failure", &["card", "note"])
            .env("PATH", path)
            .answer("n\n")
            .run();
        assert_eq!(screen.code, Some(101), "{case}: {}", screen.text);
        let block = block_of(&screen);
        assert_eq!(value(block, "git"), want, "{case}: {block}");
        assert_eq!(value(block, "Claude Code"), want, "{case}: {block}");
        assert_eq!(keys(block), facts::KEYS, "{case}: {block}");
        if case == "missing" {
            assert_eq!(value(block, "PATH moai"), "none", "{block}");
        }
        if case == "hung" {
            let pid = fs::read_to_string(w.gh.join("grandchild")).unwrap();
            assert!(process_ends(pid.trim()), "{pid} outlived its probe");
        }
    }
}

/// Whether the process `pid` is gone within two seconds.
fn process_ends(pid: &str) -> bool {
    (0..100).any(|_| {
        let gone = !Command::new("/bin/kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        if !gone {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        gone
    })
}

/// AC-3: with no HOME, project folder or profile nothing is filled in from elsewhere.
#[test]
fn issue_block_unknown_without_a_home() {
    let observed = Observed {
        version: "4.2650.1",
        os: "macos",
        arch: "aarch64",
        system: System::Mac(None),
        build_note: "unnumbered build",
        build_commit: None,
        exe: None,
        home: None,
        cargo_home: None,
        shell: None,
        git: Probe::NotFound,
        claude: Probe::NotFound,
        base_url: None,
        path_moai: None,
        home_verdict: None,
        project_traces: None,
        earlier: None,
        profile: ProfileRead::None,
        recorded_language: None,
        locale: None,
    };
    let block = facts::render(&observed);
    for (key, want) in [
        ("OS", "macos unknown aarch64"),
        ("Install", "unknown"),
        ("Shell", "unknown"),
        ("v3 traces", "home unknown, project n/a, project hooks n/a"),
        ("Earlier state folder", "unknown"),
        ("Project", "none"),
        ("Language", "unknown"),
    ] {
        assert_eq!(value(&block, key), want, "{block}");
    }
}

/// AC-4 (REQ-8): no tool is started for a panic that shows no draft.
#[test]
fn issue_block_quiet_when_no_draft_is_shown() {
    let w = World::new();
    tool(&w, "git", "echo 'git version 2.50.1'");
    tool(&w, "claude", "echo '2.1.346 (Claude Code)'");
    tool(&w, "moai", "echo 'moai 1.0 (rust)'");
    let term = || w.terminal("a plain failure", &["card", "note"]);
    no_draft(&w, &term().answer("y\n").run(), "no answer recorded");
    w.call(&["participation", "off"]);
    no_draft(&w, &term().answer("y\n").run(), "recorded no");
    w.join();
    let piped = term().stdin_not_a_terminal().answer("y\n").run();
    no_draft(&w, &piped, "stdin is not a terminal");
    let piped = term().stderr_not_a_terminal().answer("y\n").run();
    assert!(!piped.stderr.contains("Title: "), "{}", piped.stderr);
    no_draft(&w, &term().env("CI", "true").run(), "CI");
    assert_eq!(probes(&w), Vec::<String>::new());
}

/// AC-4 (REQ-8, REQ-9): the same failure is not asked again when the environment changed, and
/// nothing is gathered for it.
#[test]
fn issue_block_quiet_for_a_failure_already_shown_in_another_environment() {
    let w = World::new();
    w.join();
    tool(&w, "git", "echo 'git version 2.50.1'");
    tool(&w, "claude", "echo '2.1.346 (Claude Code)'");
    let first = w.panic("a plain failure", "n\n");
    assert_eq!(value(block_of(&first), "git"), "2.50.1");
    let called = probes(&w);
    for tool in ["git --version", "claude --version"] {
        assert!(called.iter().any(|c| c == tool), "{tool}: {called:?}");
    }
    fs::remove_file(w.gh.join("probes")).unwrap();

    tool(&w, "git", "echo 'git version 9.9.9'");
    let again = w
        .terminal("a plain failure", &["card", "note"])
        .env("SHELL", "/bin/fish")
        .env("ANTHROPIC_BASE_URL", "https://api.z.ai/api/anthropic")
        .answer("y\n")
        .run();
    assert_eq!(again.code, Some(101), "{}", again.text);
    assert!(!again.text.contains("Title: "), "{}", again.text);
    assert_eq!(probes(&w), Vec::<String>::new());
    assert_eq!(w.creates(), 0, "{:?}", w.gh_calls());
}

// --- `moai doctor --issue-info` (SPEC-20261213-issue-environment-block AC-5) ----------------

const ISSUE_INFO: [&str; 2] = ["doctor", "--issue-info"];

/// Variables the block reads, set alike for the draft, the pipe and the terminal.
const BLOCK_ENV: [(&str, &str); 3] = [
    ("SHELL", "/bin/zsh"),
    ("ANTHROPIC_BASE_URL", "https://api.z.ai/api/anthropic"),
    ("LANG", "ja_JP.UTF-8"),
];

fn issue_info_piped(w: &World, env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(EXE);
    command
        .args(ISSUE_INFO)
        .clean_env()
        .env("HOME", &w.home)
        .env("PATH", w.path_with_gh())
        .current_dir(&w.project)
        .stdin(Stdio::null());
    for (name, value) in env {
        command.env(name, value);
    }
    command.output().unwrap()
}

fn issue_info_terminal(w: &World, env: &[(&str, &str)]) -> Screen {
    let mut terminal = Terminal::new(EXE)
        .args(ISSUE_INFO)
        .cwd(&w.project)
        .env("HOME", &w.home)
        .env("PATH", w.path_with_gh());
    for (name, value) in env {
        terminal = terminal.env(name, value);
    }
    terminal.run()
}

/// Every entry below `root` with its modification time and, for a file, its bytes, so a file
/// that was made, changed or removed again shows.
fn tree(root: &Path) -> BTreeMap<PathBuf, (SystemTime, Vec<u8>)> {
    let mut seen = BTreeMap::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(path) = left.pop() {
        let meta = fs::symlink_metadata(&path).unwrap();
        let mut bytes = Vec::new();
        if meta.is_dir() {
            left.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if meta.is_file() {
            bytes = fs::read(&path).unwrap();
        }
        seen.insert(path, (meta.modified().unwrap(), bytes));
    }
    seen
}

/// AC-5 (REQ-10, REQ-13): the command prints the draft's block byte for byte and nothing else,
/// on a pipe and at a terminal, and offers nothing to `gh`.
#[test]
fn issue_info_is_the_block_of_the_draft_on_a_pipe_and_at_a_terminal() {
    let w = World::new();
    w.join();
    fs::create_dir(w.project.join(".git")).unwrap();
    tool(&w, "git", "echo 'git version 2.50.1'");
    tool(&w, "claude", "echo '2.1.346 (Claude Code)'");
    tool(&w, "moai", "echo 'moai 1.0 (rust)'");
    let mut drafted = w.terminal("a plain failure", &["card", "note"]);
    for (name, value) in BLOCK_ENV {
        drafted = drafted.env(name, value);
    }
    drafted.answer("y\n").run();
    let body = fs::read_to_string(w.gh.join("body")).unwrap();
    let (block, _) = body.split_once("\nCommand: ").expect("the failure's lines");
    assert_eq!(value(block, "git"), "2.50.1", "{block}");
    assert_eq!(value(block, "API endpoint"), "z.ai", "{block}");
    assert_eq!(value(block, "Language"), "ja-JP", "{block}");
    let calls = w.gh_calls();

    let piped = issue_info_piped(&w, &BLOCK_ENV);
    let stderr = String::from_utf8_lossy(&piped.stderr);
    assert_eq!(piped.status.code(), Some(0), "{stderr}");
    assert_eq!(String::from_utf8_lossy(&piped.stdout), block, "{stderr}");
    assert_eq!(piped.stdout, block.as_bytes());
    assert_eq!(stderr, "");

    let screen = issue_info_terminal(&w, &BLOCK_ENV);
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert_eq!(screen.text, block);
    assert_eq!(w.gh_calls(), calls);
}

/// AC-5 (REQ-12): nothing below HOME or the project changes, with a state folder and without
/// one. The planted notice of an installed update is one an ordinary command prints: the
/// block is answered before that step, where the once-a-day update check is scheduled too.
#[test]
fn issue_info_writes_no_file() {
    for state in ["with a state folder", "without one"] {
        let w = World::new();
        fs::create_dir(w.project.join(".git")).unwrap();
        if state == "with a state folder" {
            w.join();
            let pending = moai_cli::update::installed_pending_file(&w.home);
            fs::create_dir_all(pending.parent().unwrap()).unwrap();
            let schema = moai_cli::update::AUTO_UPDATE_PENDING_SCHEMA;
            let marker = format!(r#"{{"schema_version":{schema},"version":"4.2650.0"}}"#);
            fs::write(pending, marker).unwrap();
            let (_, _, err) = w.call(&["participation"]);
            assert!(err.contains("4.2650.0"), "the notice is planted: {err}");
        } else {
            fs::remove_dir(moai_cli::home_root::path(&w.home)).unwrap();
        }
        let before = (tree(&w.home), tree(&w.project));

        let piped = issue_info_piped(&w, &[]);
        let stderr = String::from_utf8_lossy(&piped.stderr);
        assert_eq!(piped.status.code(), Some(0), "{state}: {stderr}");
        assert!(piped.stdout.starts_with(b"moai version: "), "{state}");
        assert_eq!(stderr, "", "{state}");
        let screen = issue_info_terminal(&w, &[]);
        assert_eq!(screen.code, Some(0), "{state}: {}", screen.text);

        assert_eq!((tree(&w.home), tree(&w.project)), before, "{state}");
    }
}

/// AC-5 (REQ-11): a HOME path in the block refuses the whole block. No absolute path can be in
/// a block, whose values come from lists, so the planted HOME is a text the block does hold.
#[test]
fn issue_info_refuses_the_command_when_the_block_holds_the_home_path() {
    for home in ["moai version", "Earlier state folder"] {
        let w = World::new();
        let env = [("HOME", home)];
        let piped = issue_info_piped(&w, &env);
        let stderr = String::from_utf8_lossy(&piped.stderr);
        assert_eq!(piped.status.code(), Some(1), "{home}: {stderr}");
        assert_eq!(String::from_utf8_lossy(&piped.stdout), "", "{home}");
        assert!(stderr.contains("not printed"), "{home}: {stderr}");
        let screen = issue_info_terminal(&w, &env);
        assert_eq!(screen.code, Some(1), "{home}: {}", screen.text);
        for key in facts::KEYS {
            let line = format!("{key}: ");
            assert!(!stderr.contains(&line), "{home}: {stderr}");
            assert!(!screen.text.contains(&line), "{home}: {}", screen.text);
        }
    }
}

/// AC-5 (REQ-11): a secret shape or the HOME path refuses, and the reason quotes neither. The
/// renderer writes no secret shape, so the check is given planted lines.
#[test]
fn issue_info_refuses_a_block_with_a_secret_shape_or_the_home_path() {
    let token = token();
    let home = Path::new("/home/someone");
    let clean = "moai version: 4.2650.1\nv3 traces: home none, project n/a, project hooks n/a\n";
    assert_eq!(
        checked_block(clean.to_string(), Some(home)),
        Ok(clean.to_string())
    );
    // A HOME of one character names no one and would match `n/a`.
    assert_eq!(
        checked_block(clean.to_string(), Some(Path::new("/"))),
        Ok(clean.to_string())
    );
    for (planted, with_home) in [
        (token.as_str(), Some(home)),
        ("password=abc", Some(home)),
        ("/home/someone/bin", Some(home)),
        (token.as_str(), None),
    ] {
        let block = format!("{clean}Shell: {planted}\n");
        let reason = checked_block(block, with_home).expect_err(planted);
        for part in [planted, "moai version", "v3 traces"] {
            assert!(!reason.contains(part), "{part} is in: {reason}");
        }
    }
}

/// AC-3 (REQ-2, REQ-3, REQ-8, REQ-26, REQ-27): the end of `moai update` at a terminal asks the
/// participation question once, just before the closing notice, and records what the answer
/// means. The release layout is a temporary HOME where one scripted `--confirm` applied
/// everything, so the next `moai update` ends "all up to date".
mod update {
    use super::{common, FILE};
    use common::pty::{Screen, Terminal};
    use common::CleanEnv as _;
    use serde_json::Value;
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
    };
    use tempfile::TempDir;

    const QUESTION_EN: &str = "Take part in improving MoAI?";
    const QUESTION_KO: &str = "사용자 개선 참여에 동의할까요?";
    const DOCS: &str = "Read the official documentation:";

    struct Installed {
        _tmp: TempDir,
        home: PathBuf,
        exe: PathBuf,
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let target = to.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copy_tree(&e.path(), &target);
            } else {
                fs::copy(e.path(), target).unwrap();
            }
        }
    }

    fn piped(fx: &Installed, args: &[&str]) -> Value {
        let mut cmd = Command::new(&fx.exe);
        cmd.args(args)
            .clean_env()
            .env("PATH", common::git::path_env())
            .env("HOME", &fx.home)
            .env("LC_ALL", "C")
            .current_dir(&fx.home);
        let out = common::pty::output_within(&mut cmd, None);
        let v: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| panic!("no envelope: {}", String::from_utf8_lossy(&out.stdout)));
        assert_eq!(v["ok"], true, "{v}");
        v["result"].clone()
    }

    fn release_layout() -> Installed {
        let tmp = TempDir::new().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap().join("home");
        fs::create_dir_all(&home).unwrap();
        let version = moai_cli::home_root::path(&home).join("versions/a");
        fs::create_dir_all(version.join("bin")).unwrap();
        let cli = version.join("bin/moai-cli");
        common::copy_executable(Path::new(common::MOAI_BIN), &cli);
        let exe = version.join("bin/moai");
        fs::hard_link(&cli, &exe).unwrap();
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        copy_tree(&repo.join("skills/moai"), &version.join("skills/moai"));
        copy_tree(&repo.join("agents"), &version.join("agents"));
        Installed {
            _tmp: tmp,
            home,
            exe,
        }
    }

    /// A release layout where `moai update` ends "all up to date", and no answer is recorded.
    fn installed() -> Installed {
        let fx = release_layout();
        let preview = piped(&fx, &["update", "--json"]);
        let digest = preview["plan_digest"].as_str().unwrap().to_string();
        let applied = piped(&fx, &["update", "--confirm", &digest, "--json"]);
        let applied_at = std::time::SystemTime::now();
        assert_eq!(applied["mode"], "applied", "{applied}");
        // A saved model setting leaves one model question, keep or set again, between the rows and
        // the participation question.
        let launcher = moai_cli::update_models::settings_path(&fx.home);
        fs::create_dir_all(launcher.parent().unwrap()).unwrap();
        fs::write(
            &launcher,
            r#"{"launcher":{"role_access":"prompt","models":{"claude":{"model":"claude-opus-5-5","effort":"high"}}}}"#,
        )
        .unwrap();
        // Receipts carry second-resolution timestamps.
        common::wait_second_after(applied_at);
        assert!(
            !recorded_file(&fx).exists(),
            "fixture: nothing recorded yet"
        );
        fx
    }

    fn recorded_file(fx: &Installed) -> PathBuf {
        moai_cli::home_root::path(&fx.home).join(FILE)
    }

    fn recorded(fx: &Installed) -> Option<String> {
        fs::read_to_string(recorded_file(fx)).ok()
    }

    /// `moai <args>` a person watches: every stream at a terminal, no colour, wide.
    fn watched(fx: &Installed, args: &[&str], env: &[(&str, &str)]) -> Terminal {
        let mut t = Terminal::new(&fx.exe)
            .args(args)
            .env("PATH", common::git::path_env())
            .env("HOME", &fx.home)
            .env("NO_COLOR", "1")
            .env("COLUMNS", "200")
            .cwd(&fx.home);
        if !env.iter().any(|(k, _)| *k == "LC_ALL") {
            t = t.env("LC_ALL", "C");
        }
        for (k, v) in env {
            t = t.env(*k, *v);
        }
        t
    }

    /// [`watched`] `update` on a fixture with a saved model setting. The first line typed, Enter,
    /// answers the keep question and `answer` follows it. The terminal helper types only at a
    /// `[y/N]` or `[Y/n]` tail and the keep question has neither, so a shell prints one first and
    /// the input waits in the terminal until the questions read it.
    fn kept(fx: &Installed, env: &[(&str, &str)], answer: &[u8]) -> Screen {
        let mut t = Terminal::new("/bin/sh")
            .args([
                "-c",
                "printf '[y/N] '; exec \"$0\" update",
                fx.exe.to_str().unwrap(),
            ])
            .env("PATH", common::git::path_env())
            .env("HOME", &fx.home)
            .env("LC_ALL", "C")
            .env("NO_COLOR", "1")
            .env("COLUMNS", "200")
            .cwd(&fx.home);
        for (k, v) in env {
            t = t.env(*k, *v);
        }
        t.answer([b"\n".as_slice(), answer].concat()).run()
    }

    fn position(screen: &Screen, needle: &str) -> usize {
        screen
            .text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} is not on the screen:\n{}", screen.text))
    }

    /// The question comes once, after the rows and before the notice; Enter, `y` and `yes` in any
    /// case record on, every other answer records off, and the end of input records nothing.
    #[test]
    fn update_asks_once_before_the_notice_and_records_the_answer() {
        let cases: [(&[u8], Option<&str>); 8] = [
            (b"\n", Some("on")),
            (b"y\n", Some("on")),
            (b"YES\n", Some("on")),
            (b"  Yes  \n", Some("on")),
            (b"n\n", Some("off")),
            (b"no\n", Some("off")),
            (b"maybe\n", Some("off")),
            (b"\x04", None),
        ];
        // The cases share nothing (each builds its own fixture in its own temporary HOME), so
        // they run side by side; every assertion stays inside its own case thread.
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for (answer, want) in cases {
                handles.push((
                    answer,
                    s.spawn(move || {
                        let fx = installed();
                        let screen = kept(&fx, &[], answer);
                        let case = format!("answer {answer:?}");
                        assert_eq!(screen.code, Some(0), "{case}: {}", screen.text);
                        assert_eq!(screen.text.matches(QUESTION_EN).count(), 1, "{case}");
                        assert!(
                            position(&screen, QUESTION_EN) < position(&screen, DOCS),
                            "{case}: the question comes before the notice:\n{}",
                            screen.text
                        );
                        match (want, recorded(&fx)) {
                            (Some(word), Some(file)) => assert!(
                                file.contains(&format!("\"enabled\":{}", word == "on")),
                                "{case}: {file}"
                            ),
                            (None, None) => {}
                            (want, got) => {
                                panic!("{case}: wanted {want:?}, the file holds {got:?}")
                            }
                        }
                        // The question is asked once: the next run has an answer, or asks again
                        // after EOF.
                        if want.is_some() {
                            let again = kept(&fx, &[], b"");
                            assert!(!again.text.contains(QUESTION_EN), "{case}: {}", again.text);
                        }
                    }),
                ));
            }
            let mut failed = Vec::new();
            for (answer, h) in handles {
                if let Err(payload) = h.join() {
                    let detail = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                        .unwrap_or_else(|| "a panic without a string payload".to_string());
                    failed.push(format!("answer {answer:?}: {detail}"));
                }
            }
            assert!(
                failed.is_empty(),
                "{} failing answer case(s):\n{}",
                failed.len(),
                failed.join("\n")
            );
        });
    }

    /// REQ-26: the question and the notice speak the language the notice settled.
    #[test]
    fn update_asks_in_the_language_of_the_notice() {
        let fx = installed();
        let screen = kept(&fx, &[("MOAI_LANG", "ko")], b"\n");
        assert!(
            position(&screen, QUESTION_KO) < position(&screen, "공식 문서는"),
            "{}",
            screen.text
        );
        assert!(!screen.text.contains(QUESTION_EN), "{}", screen.text);
    }

    /// One no-person case: its name, the update arguments, the extra environment and
    /// whether standard input is not a terminal.
    type SilentCase = (
        &'static str,
        &'static [&'static str],
        Vec<(&'static str, &'static str)>,
        bool,
    );

    /// REQ-3, REQ-8, REQ-10: nothing is asked and nothing is written when an answer is there,
    /// when the run is no person's, or when the update did not end finished.
    #[test]
    fn update_asks_nothing_when_it_must_not() {
        // The units share nothing (each builds its own fixture in its own temporary HOME), so
        // they run side by side; every assertion stays inside its own unit thread.
        std::thread::scope(|s| {
            // An answer is already recorded: it stays and no question is asked.
            let recorded_stays = s.spawn(|| {
                let fx = installed();
                piped(&fx, &["participation", "off"]);
                let screen = kept(&fx, &[], b"");
                assert!(!screen.text.contains(QUESTION_EN), "{}", screen.text);
                assert!(screen.text.contains(DOCS), "{}", screen.text);
                assert!(recorded(&fx).unwrap().contains("\"enabled\":false"));
            });
            // Runs that are no person's, each in a HOME with no answer of its own.
            let silent: [SilentCase; 6] = [
                ("pipe", &["update"], vec![], true),
                ("--json", &["update", "--json"], vec![], false),
                ("quiet", &["update"], vec![("MOAI_OUTPUT", "quiet")], false),
                ("CI", &["update"], vec![("CI", "1")], false),
                ("CLAUDECODE", &["update"], vec![("CLAUDECODE", "1")], false),
                (
                    "agent child",
                    &["update"],
                    vec![("CLAUDE_CODE_CHILD_SESSION", "1")],
                    false,
                ),
            ];
            let mut handles = vec![("recorded answer stays", recorded_stays)];
            for (case, args, env, no_terminal_stdin) in silent {
                handles.push((
                    case,
                    s.spawn(move || {
                        let fx = installed();
                        // These three runs sit on a terminal, so the model step still asks its
                        // keep question there (SPEC-20261215-config-models D-4); Enter answers
                        // it, and the participation question stays unasked.
                        let screen = if matches!(case, "CI" | "CLAUDECODE" | "agent child") {
                            kept(&fx, &env, b"")
                        } else {
                            let mut t = watched(&fx, args, &env);
                            if no_terminal_stdin {
                                t = t.stdin_not_a_terminal();
                            }
                            t.run()
                        };
                        assert_eq!(screen.code, Some(0), "{case}: {}", screen.text);
                        assert!(
                            !screen.text.contains(QUESTION_EN),
                            "{case}: {}",
                            screen.text
                        );
                        assert_eq!(recorded(&fx), None, "{case}");
                    }),
                ));
            }
            // A run that ends with a question left to the person is not finished: an apply answered
            // with no ends without the notice and without the participation question.
            let unfinished = s.spawn(|| {
                let fx = release_layout();
                let screen = watched(&fx, &["update"], &[]).answer(b"n\n").run();
                assert!(!screen.text.contains(QUESTION_EN), "{}", screen.text);
                assert!(!screen.text.contains(DOCS), "{}", screen.text);
                assert_eq!(recorded(&fx), None);
            });
            handles.push(("unfinished apply", unfinished));

            let mut failed = Vec::new();
            for (case, h) in handles {
                if let Err(payload) = h.join() {
                    let detail = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                        .unwrap_or_else(|| "a panic without a string payload".to_string());
                    failed.push(format!("{case}: {detail}"));
                }
            }
            assert!(
                failed.is_empty(),
                "{} failing unit(s):\n{}",
                failed.len(),
                failed.join("\n")
            );
        });
    }
}
