//! The GLM profile through the real binary (SPEC-20261122-glm-profile, AC-1): `moai glm
//! --dry-run` answers the argv of a GLM lane with one inline `--settings` JSON object that
//! holds the launcher's GLM pair list and the key-helper command, and no credential value. A
//! claude lane gets none. Every case uses a temporary HOME, a temporary working directory and a
//! synthetic key made at run time; the real home and the real vault are never read.
#![cfg(unix)]

mod common;
use common::CleanEnv;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = crate::common::MOAI_BIN;

/// A temporary HOME and, inside it, a working directory that is not a git work tree.
fn home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::TempDir::new().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir(home.join("work")).unwrap();
    (dir, home)
}

fn bin(home: &Path) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(home.join("work"))
        .env("HOME", home)
        .env("GIT_CEILING_DIRECTORIES", home)
        .env_remove("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env_remove("Z_AI_API_KEY");
    cmd
}

/// Stores `key` in the shared vault folder with the binary's own `key-set`.
fn store(home: &Path, key: &str) {
    let mut child = bin(home)
        .args(["key-set", "glm", "--shared"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(key.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "key-set failed");
}

/// `(stdout JSON, all output)` of `<host> --name settings-test --dry-run`.
fn dry(home: &Path, host: &str, key: &str) -> (Value, String) {
    let out = bin(home)
        .args([host, "--name", "settings-test", "--dry-run"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let text = format!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(!text.contains(key), "key text in the launcher output");
    assert!(out.status.success(), "{host} dry run failed: {text}");
    (serde_json::from_str(&stdout).unwrap(), text)
}

/// Every file under `dir` with its bytes, to compare before and after.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, &mut out);
    out
}

fn argv(answer: &Value) -> Vec<String> {
    answer["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn ac1_a_glm_lane_gets_one_settings_object_with_the_pair_list_and_the_helper() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-ac1", std::process::id());
    store(&home, &key);
    let before = snapshot(&home);

    let (answer, text) = dry(&home, "glm", &key);
    let argv = argv(&answer);
    let at: Vec<usize> = argv
        .iter()
        .enumerate()
        .filter(|(_, a)| a.as_str() == "--settings")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(at.len(), 1, "one --settings: {argv:?}");
    let object: Value = serde_json::from_str(&argv[at[0] + 1]).unwrap();
    let object = object.as_object().unwrap();
    let mut names: Vec<&str> = object.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["apiKeyHelper", "env"], "{object:?}");

    // The env block is the launcher's pair list, names and values, and nothing else.
    let env: BTreeMap<String, String> = object["env"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
        .collect();
    let pairs: BTreeMap<String, String> = moai_cli::session::GLM_ENV
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    assert_eq!(env, pairs);

    // The helper is the running binary's absolute path plus `key-helper glm`.
    let helper = object["apiKeyHelper"].as_str().unwrap();
    let path = helper.strip_suffix(" key-helper glm").expect(helper);
    let path = path.trim_matches('\'');
    assert!(Path::new(path).is_absolute(), "{helper}");
    assert_eq!(
        fs::canonicalize(path).unwrap(),
        fs::canonicalize(BIN).unwrap(),
        "{helper}"
    );

    // No credential value anywhere, and the dry run wrote nothing under HOME.
    assert!(!text.contains(&key));
    assert_eq!(snapshot(&home), before, "the dry run changed files");
    assert!(!home.join(".claude").exists(), "a config folder was made");
}

/// One request the local listener received: its header lines, lower-cased names kept as sent.
fn read_headers(stream: &mut std::net::TcpStream) -> String {
    use std::io::Read;
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut seen = Vec::new();
    let mut chunk = [0u8; 4096];
    while !seen.windows(4).any(|w| w == b"\r\n\r\n") && seen.len() < 64 * 1024 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => seen.extend_from_slice(&chunk[..n]),
        }
    }
    let text = String::from_utf8_lossy(&seen).to_string();
    text.split("\r\n\r\n").next().unwrap_or("").to_string()
}

/// Plan 5 of SPEC-20261122-glm-profile (open question Q3): does the installed `claude` run an
/// `apiKeyHelper` given through inline `--settings`, with a stdout the helper accepts? It runs
/// the real `moai key-helper` under a temporary HOME with a fake key, and every request goes to
/// a listener on this machine: no GLM request and no Anthropic request is made. The key reaching
/// the listener proves the helper ran and its stdout was not a terminal (it refuses one).
#[test]
#[ignore = "runs the installed claude once (Plan 5 of SPEC-20261122-glm-profile)"]
fn plan5_the_installed_claude_sends_the_key_of_an_inline_api_key_helper() {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    let (_d, home) = home();
    let key = format!("moai-test-key-{}-plan5", std::process::id());
    store(&home, &key);

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let done = Arc::new(AtomicBool::new(false));
    let server = {
        let (seen, done) = (seen.clone(), done.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                seen.lock().unwrap().push(read_headers(&mut stream));
                let body = r#"{"type":"error","error":{"type":"invalid_request_error","message":"probe"}}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 400 Bad Request\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        })
    };

    let pairs = [("ANTHROPIC_BASE_URL", url.as_str())];
    let shell = moai_cli::glm_settings::Shell::Posix;
    let settings = moai_cli::glm_settings::argument(&pairs, Path::new(BIN), shell);
    let mut cmd = Command::new("claude");
    cmd.clean_env()
        .args(["--settings", &settings, "--model", "claude-haiku-4-5"])
        .args(["-p", "hello", "--max-turns", "1"])
        .current_dir(home.join("work"))
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", &home)
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .env("GIT_CEILING_DIRECTORIES", &home)
        .env("ANTHROPIC_BASE_URL", &url)
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .env("CLAUDE_CODE_MAX_RETRIES", "0")
        .env("DISABLE_AUTOUPDATER", "1")
        .env("DISABLE_TELEMETRY", "1")
        .env("DISABLE_ERROR_REPORTING", "1");
    let out = common::pty::output_within_limit(&mut cmd, None, std::time::Duration::from_secs(90));
    done.store(true, Ordering::SeqCst);
    server.join().unwrap();

    let requests = seen.lock().unwrap().clone();
    let carried: Vec<&str> = requests
        .iter()
        .flat_map(|r| r.lines())
        .filter(|line| line.contains(&key))
        .map(|line| line.split(':').next().unwrap_or(""))
        .collect();
    println!(
        "plan5: exit={:?} requests={} headers_with_key={carried:?}",
        out.status.code(),
        requests.len()
    );
    println!(
        "plan5 stdout: {}",
        String::from_utf8_lossy(&out.stdout).trim()
    );
    println!(
        "plan5 stderr: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    assert!(
        !requests.is_empty(),
        "claude sent no request to the listener"
    );
    assert!(
        !carried.is_empty(),
        "no request carried the helper's key: the helper was not used"
    );
}

/// The headers of every request one `claude -p` run sends to a listener on this machine, with
/// `extra` added to its environment and, when asked, the inline settings object whose helper is
/// `exe`. The run's own output is printed; the environment holds fake credentials only.
fn headers_claude_sends(
    home: &Path,
    extra: &[(&str, &str)],
    with_helper: bool,
    exe: &Path,
) -> Vec<String> {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let done = Arc::new(AtomicBool::new(false));
    let server = {
        let (seen, done) = (seen.clone(), done.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                seen.lock().unwrap().push(read_headers(&mut stream));
                let body = r#"{"type":"error","error":{"type":"invalid_request_error","message":"probe"}}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 400 Bad Request\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        })
    };

    let pairs = [("ANTHROPIC_BASE_URL", url.as_str())];
    let shell = moai_cli::glm_settings::Shell::Posix;
    let settings = moai_cli::glm_settings::argument(&pairs, exe, shell);
    let mut cmd = Command::new("claude");
    cmd.clean_env();
    if with_helper {
        cmd.args(["--settings", &settings]);
    }
    cmd.args([
        "--model",
        "claude-haiku-4-5",
        "-p",
        "hello",
        "--max-turns",
        "1",
    ])
    .current_dir(home.join("work"))
    .env("PATH", std::env::var_os("PATH").unwrap_or_default())
    .env("HOME", home)
    .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
    .env("GIT_CEILING_DIRECTORIES", home)
    .env("ANTHROPIC_BASE_URL", &url)
    .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
    .env("CLAUDE_CODE_MAX_RETRIES", "0")
    .env("DISABLE_AUTOUPDATER", "1")
    .env("DISABLE_TELEMETRY", "1")
    .env("DISABLE_ERROR_REPORTING", "1")
    .envs(extra.iter().copied());
    let out = common::pty::output_within_limit(&mut cmd, None, std::time::Duration::from_secs(90));
    done.store(true, Ordering::SeqCst);
    server.join().unwrap();
    println!(
        "claude exit={:?} stdout={:?} stderr={:?}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).trim(),
        String::from_utf8_lossy(&out.stderr).trim()
    );
    let requests = seen.lock().unwrap().clone();
    requests
}

/// A caller who only exported a token, with an empty vault, still gets the helper in
/// `--settings`, and that helper exits non-zero. Does the failure stop the token from being
/// used? A fake token, an empty temporary vault and a listener on this machine.
#[test]
#[ignore = "runs the installed claude (SPEC-20261122-glm-profile: env token, failing helper)"]
fn plan5_a_failing_helper_leaves_the_exported_token_in_use() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, home) = home();
    let token = format!("moai-test-key-{}-envtoken", std::process::id());
    let path = std::env::var("PATH").unwrap_or_default();

    // The premise: with no key in the vault the helper fails and prints nothing.
    let env = common::pty::env_with(
        &[
            ("HOME", home.to_str().unwrap()),
            ("GIT_CEILING_DIRECTORIES", home.to_str().unwrap()),
            ("PATH", path.as_str()),
        ],
        &[],
    );
    let alone = common::pty::piped(BIN, &home.join("work"), &env, &["key-helper", "glm"]);
    assert!(
        matches!(alone.code, Some(code) if code != 0),
        "the helper must fail with an empty vault: {:?}",
        alone.code
    );
    assert!(alone.stdout.is_empty(), "the helper printed on stdout");

    // A wrapper that records that claude ran the helper, then runs the real one.
    let ran = home.join("helper-ran");
    let wrapper = home.join("helper-wrapper");
    let script = format!(
        "#!/bin/sh\necho ran >> '{}'\nexec '{BIN}' \"$@\"\n",
        ran.display()
    );
    fs::write(&wrapper, script).unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();

    let extra = [("ANTHROPIC_AUTH_TOKEN", token.as_str())];
    let requests = headers_claude_sends(&home, &extra, true, &wrapper);
    // Header names only: a value from any other source must not reach the output.
    let carried: Vec<String> = requests
        .iter()
        .flat_map(|r| r.lines())
        .filter(|line| line.contains(&token))
        .map(|line| line.split(':').next().unwrap_or("").to_lowercase())
        .collect();
    let runs = fs::read_to_string(&ran).map_or(0, |text| text.lines().count());
    println!(
        "plan5 env token, failing helper: requests={} token_in={carried:?} helper_runs={runs}",
        requests.len()
    );
    assert!(
        !requests.is_empty(),
        "the failing helper stopped the request"
    );
    assert!(
        carried.iter().any(|name| name == "authorization"),
        "the exported token was not used: {carried:?}"
    );
}

/// What the lane's `claude` sends when the caller exported an `ANTHROPIC_API_KEY`: today (the
/// launcher also sets `ANTHROPIC_AUTH_TOKEN`) and after REQ-2 removes it for a vault key. Fake
/// keys, a listener on this machine, nothing is asserted: it records which value arrives.
#[test]
#[ignore = "runs the installed claude (Plan 5 of SPEC-20261122-glm-profile)"]
fn plan5_which_key_arrives_when_the_caller_exported_an_api_key() {
    let (_d, home) = home();
    let vault = format!("moai-test-key-{}-vault", std::process::id());
    let own = format!("moai-test-key-{}-callers-anthropic", std::process::id());
    store(&home, &vault);
    for (case, extra, with_helper) in [
        (
            "today: token and api key in the environment",
            vec![
                ("ANTHROPIC_AUTH_TOKEN", vault.as_str()),
                ("ANTHROPIC_API_KEY", own.as_str()),
            ],
            false,
        ),
        (
            "after REQ-2: helper, api key in the environment",
            vec![("ANTHROPIC_API_KEY", own.as_str())],
            true,
        ),
    ] {
        let requests = headers_claude_sends(&home, &extra, with_helper, Path::new(BIN));
        let names = |key: &str| -> Vec<String> {
            requests
                .iter()
                .flat_map(|r| r.lines())
                .filter(|l| l.contains(key))
                .map(|l| l.split(':').next().unwrap_or("").to_string())
                .collect()
        };
        println!(
            "plan5 {case}: requests={} vault_key_in={:?} callers_api_key_in={:?}",
            requests.len(),
            names(&vault),
            names(&own)
        );
    }
}

/// A stub `claude` first on PATH that records the environment the launcher gave the lane.
struct Stub {
    dir: tempfile::TempDir,
}

impl Stub {
    fn new() -> Stub {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::TempDir::new().unwrap();
        let seen = dir.path().join("lane-env");
        let path = dir.path().join("claude");
        fs::write(&path, format!("#!/bin/sh\nenv > '{}'\n", seen.display())).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Stub { dir }
    }

    /// Starts a GLM lane and returns the environment the stub received.
    fn lane_env(&self, home: &Path, extra: &[(&str, &str)]) -> BTreeMap<String, String> {
        self.host_env("glm", home, extra)
    }

    /// Starts `moai <word>` and returns the environment the stub received.
    fn host_env(
        &self,
        word: &str,
        home: &Path,
        extra: &[(&str, &str)],
    ) -> BTreeMap<String, String> {
        let mut cmd = Command::new(BIN);
        cmd.args([word])
            .current_dir(home.join("work"))
            .clean_env()
            .env("HOME", home)
            .env("GIT_CEILING_DIRECTORIES", home)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.dir.path().display()),
            )
            .envs(extra.iter().copied());
        let out =
            common::pty::output_within_limit(&mut cmd, None, std::time::Duration::from_secs(60));
        assert!(
            out.status.success(),
            "the launch failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        fs::read_to_string(self.dir.path().join("lane-env"))
            .expect("the stub was started")
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }
}

fn names(answer: &Value, field: &str) -> Vec<String> {
    answer[field]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn ac2_a_vault_key_gives_the_lane_no_auth_token() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-ac2v", std::process::id());
    store(&home, &key);

    let env = Stub::new().lane_env(&home, &[]);
    assert!(
        !env.contains_key("ANTHROPIC_AUTH_TOKEN"),
        "the token would outrank the helper"
    );
    // Q1, as approved: the MCP name still carries the vault value.
    assert_eq!(env.get("Z_AI_API_KEY"), Some(&key));
    assert_eq!(
        env.get("ANTHROPIC_BASE_URL").map(String::as_str),
        Some("https://api.z.ai/api/anthropic")
    );

    // A caller's empty variable is not left for the lane either.
    let env = Stub::new().lane_env(&home, &[("ANTHROPIC_AUTH_TOKEN", "")]);
    assert!(!env.contains_key("ANTHROPIC_AUTH_TOKEN"), "empty left over");

    let (answer, _) = dry(&home, "glm", &key);
    assert!(
        !names(&answer, "env_keys").contains(&"ANTHROPIC_AUTH_TOKEN".to_string()),
        "{answer}"
    );
    assert!(names(&answer, "env_keys").contains(&"Z_AI_API_KEY".to_string()));
    assert!(
        !answer["notes"]
            .to_string()
            .contains("outranks the apiKeyHelper"),
        "nothing outranks the helper here: {answer}"
    );
}

#[test]
fn ac2_a_caller_exported_token_is_passed_and_named_as_outranking_the_helper() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-ac2e", std::process::id());
    store(&home, &key);
    let own = format!("moai-test-key-{}-ac2e-own", std::process::id());

    let env = Stub::new().lane_env(&home, &[("ANTHROPIC_AUTH_TOKEN", &own)]);
    assert_eq!(env.get("ANTHROPIC_AUTH_TOKEN"), Some(&own));
    assert_eq!(env.get("Z_AI_API_KEY"), Some(&own));

    let out = bin(&home)
        .env("ANTHROPIC_AUTH_TOKEN", &own)
        .env("ANTHROPIC_API_KEY", "moai-test-key-api-not-real")
        .args(["glm", "--dry-run"])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!text.contains(&own) && !text.contains("moai-test-key-api-not-real"));
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    let notes = answer["notes"].to_string();
    assert!(
        notes.contains("ANTHROPIC_AUTH_TOKEN in this environment outranks the apiKeyHelper"),
        "{notes}"
    );
    assert!(notes.contains("ANTHROPIC_API_KEY"), "{notes}");
    assert!(names(&answer, "env_keys").contains(&"ANTHROPIC_AUTH_TOKEN".to_string()));
}

#[test]
fn ac2_an_exported_api_key_is_named_with_a_vault_key() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-ac2a", std::process::id());
    store(&home, &key);
    let out = bin(&home)
        .env("ANTHROPIC_API_KEY", "moai-test-key-api-not-real")
        .args(["glm", "--dry-run"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(!text.contains("moai-test-key-api-not-real"));
    let answer: Value = serde_json::from_str(&text).unwrap();
    let notes = answer["notes"].to_string();
    assert!(
        notes.contains("ANTHROPIC_API_KEY in this environment is not passed to the lane"),
        "{notes}"
    );
    assert!(
        !notes.contains("ANTHROPIC_AUTH_TOKEN in this environment"),
        "{notes}"
    );
}

/// REQ-11: the process of a GLM lane gets no `ANTHROPIC_API_KEY` of the caller, with a vault key
/// and with a token the caller exported. A `claude` lane is left as it is.
#[test]
fn ac7_a_glm_lane_inherits_no_api_key_of_the_caller() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-ac7v", std::process::id());
    store(&home, &key);
    let own = "moai-test-key-api-not-real";
    let token = "moai-test-key-token-not-real";

    for (case, extra) in [
        ("vault key", vec![("ANTHROPIC_API_KEY", own)]),
        (
            "exported token",
            vec![("ANTHROPIC_API_KEY", own), ("ANTHROPIC_AUTH_TOKEN", token)],
        ),
        ("empty variable", vec![("ANTHROPIC_API_KEY", "")]),
    ] {
        let env = Stub::new().lane_env(&home, &extra);
        assert!(env.contains_key("ANTHROPIC_BASE_URL"), "{case}: not a lane");
        assert!(!env.contains_key("ANTHROPIC_API_KEY"), "{case}: inherited");
        assert!(
            !env.values().any(|v| v == own),
            "{case}: under another name"
        );
    }

    let env = Stub::new().host_env("cc", &home, &[("ANTHROPIC_API_KEY", own)]);
    assert!(
        env.get("ANTHROPIC_API_KEY").is_some_and(|v| v == own),
        "a claude lane keeps the caller's variable"
    );

    let out = bin(&home)
        .env("ANTHROPIC_API_KEY", own)
        .args(["glm", "--dry-run"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(!text.contains(own), "the preview names no value");
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert!(
        answer["notes"]
            .to_string()
            .contains("ANTHROPIC_API_KEY in this environment is not passed to the lane"),
        "{answer}"
    );
}

#[test]
fn ac2_no_key_anywhere_stays_key_absent() {
    let (_d, home) = home();
    let out = bin(&home).args(["glm", "--dry-run"]).output().unwrap();
    assert!(!out.status.success());
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("key_absent"), "{text}");
}

#[test]
fn ac1_a_claude_lane_gets_no_settings_object() {
    let (_d, home) = home();
    let key = format!("moai-test-key-{}-claude", std::process::id());
    let (answer, _) = dry(&home, "cc", &key);
    let argv = argv(&answer);
    assert!(
        !argv.iter().any(|a| a == "--settings"),
        "a claude lane stays first-party: {argv:?}"
    );
}
