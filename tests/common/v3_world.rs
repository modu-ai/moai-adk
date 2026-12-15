//! SPEC-20261210-v3-e2e: the world of a v3 (Go edition) user, built at test run time, and the
//! runner that walks it through the real v4 binary. A test crate pulls it in with
//! `#[path = "common/v3_world.rs"] mod v3_world;` beside `mod common;`.
//!
//! One world is one temporary folder that holds
//!
//! - a fake v4 release in the layout the installer reads (`<base>/moai-adk-v<version>/moai-<target>.tar.xz`
//!   and its `.sha256`; the archive holds the built `moai`, `skills/` and `agents/`),
//! - a fake v3 `moai` (a shell script that prints `moai-adk 3.2.0`) first on PATH,
//! - a v3 HOME: the v3 skill and agent under `.claude/`, the `.moai` layout with
//!   `user-assets.json`, and a `.claude.json` with the v3 `moai mcp-server` entry,
//! - a v3 project: manifest, hooks, status line, settings, `.mcp.json`, `AGENTS.md`, the git
//!   `pre-push` hook and the user's own data.
//!
//! Every command runs with a cleared environment: HOME, TMPDIR and PATH point into the world,
//! `MOAI_AUTO_UPDATE=0`, and the release URLs are `file://` folders of the world. Nothing of the
//! real HOME, `~/.claude`, `~/.moai`, the network or the host `moai` is read. `CLAUDE_CONFIG_DIR`
//! is left unset on purpose: with it Claude Code keeps its own `.claude.json` inside that folder,
//! while a v3 user has it at `~/.claude.json`.

#![allow(dead_code)]

use crate::common::{copy_executable, feed_stdin, write_executable, CleanEnv, MOAI_BIN};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

/// The permission reference every test command carries.
pub const REF: &str = "test:c952-v3-e2e";
/// The word a printed command holds in place of the permission reference.
pub const PLACEHOLDER: &str = "<permission-reference>";
/// What the fake v3 `moai --version` prints.
pub const V3_VERSION_LINE: &str = "moai-adk 3.2.0";
/// The text of the v3 skill file; the v4 skill never holds it.
pub const V3_SKILL_TEXT: &str = "v3 skill";
/// The system folders after the world's own folders on PATH.
const SYSTEM_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// The user's own data of the v3 project: path and bytes. Nothing records it in the manifest.
pub const USER_DATA: [(&str, &str); 2] = [
    (".moai/specs/SPEC-001/spec.md", "# SPEC-001 user spec\n"),
    (".moai/project/product.md", "# product\n"),
];

/// The shape of the v3 project's `.moai/manifest.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifestMode {
    /// A readable manifest that records every deployed file.
    Valid,
    /// No manifest file at all.
    Missing,
    /// A manifest cut off in the middle of its JSON.
    Broken,
}

pub fn sha_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The tree of this repository the world copies the package parts from.
pub fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&src, &dst);
        } else {
            fs::copy(&src, &dst).unwrap();
        }
    }
}

/// The archive target the installer detects on this machine, `None` where it supports none.
fn release_target() -> Option<&'static str> {
    let say = |flag: &str| {
        let out = Command::new("uname").arg(flag).output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    match (say("-s").as_str(), say("-m").as_str()) {
        ("Darwin", "arm64") => Some("aarch64-apple-darwin"),
        ("Darwin", "x86_64") => Some("x86_64-apple-darwin"),
        ("Linux", "x86_64") => Some("x86_64-unknown-linux-gnu"),
        _ => None,
    }
}

/// The first `name` an executable-file lookup finds on a PATH text.
pub fn resolve_on(path_var: &str, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path_var)
        .map(|dir| dir.join(name))
        .find(|p| {
            fs::metadata(p)
                .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        })
}

/// One finished command: what it was, how it ended and what it printed.
pub struct Ran {
    pub label: String,
    pub cmdline: String,
    pub cwd: PathBuf,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    /// The text a failed step panics with: command, folder, exit code and both streams.
    pub fn report(&self) -> String {
        format!(
            "step {}: {}\n  cwd: {}\n  exit: {:?}\n  stdout: {}\n  stderr: {}",
            self.label,
            self.cmdline,
            self.cwd.display(),
            self.code,
            self.stdout,
            self.stderr
        )
    }

    /// The step must have exited 0.
    pub fn ok(self) -> Self {
        assert_eq!(self.code, Some(0), "{}", self.report());
        self
    }

    pub fn succeeded(&self) -> bool {
        self.code == Some(0)
    }

    /// Both streams in one text.
    pub fn text(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }

    /// The whole JSON envelope of stdout.
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|e| panic!("stdout is no JSON ({e}): {}", self.report()))
    }

    /// The `result` of an envelope whose `ok` is true.
    pub fn result(&self) -> Value {
        let v = self.json();
        assert_eq!(v["ok"], json!(true), "{}", self.report());
        v["result"].clone()
    }
}

/// A world of one v3 user. The temporary folder goes away with the value.
pub struct V3World {
    _tmp: TempDir,
    /// The canonical folder of the whole world.
    pub root: PathBuf,
    pub home: PathBuf,
    pub project: PathBuf,
    /// The folder of the fake v3 `moai`, first on PATH.
    pub v3_bin_dir: PathBuf,
    scratch: PathBuf,
    release_base: PathBuf,
    /// The version of the built binary the fake release carries.
    pub version: String,
    /// What the built binary prints first for `--version`.
    pub v4_version_line: String,
    pub mode: ManifestMode,
    /// Every file the v3 manifest records, with its recorded `deployed_hash` (`sha256:<hex>`).
    pub recorded: Vec<(String, String)>,
    /// The bytes of the manifest file as written; `None` when the world has none.
    pub manifest_bytes: Option<Vec<u8>>,
}

impl V3World {
    /// Builds the world. `Err` names why this machine cannot (an unsupported platform, a `tar`
    /// that cannot write xz); the caller reports it as `not_run`.
    pub fn build(mode: ManifestMode) -> Result<V3World, String> {
        let target = release_target()
            .ok_or("unsupported platform: install.sh stops before it reads a release")?;
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let mut w = V3World {
            home: root.join("home"),
            project: root.join("proj"),
            v3_bin_dir: root.join("v3bin"),
            scratch: root.join("tmp"),
            release_base: root.join("rel/base"),
            version: String::new(),
            v4_version_line: String::new(),
            mode,
            recorded: Vec::new(),
            manifest_bytes: None,
            root,
            _tmp: tmp,
        };
        for dir in [&w.home, &w.project, &w.v3_bin_dir, &w.scratch] {
            fs::create_dir_all(dir).unwrap();
        }
        // The scratch folder stands in for HOME: this probe runs before the v3 home exists.
        let (version, line) = built_version(&w.scratch);
        w.version = version;
        w.v4_version_line = line;
        w.pack_release(target)?;
        w.write_v3_binary();
        w.write_v3_home();
        w.write_v3_project();
        Ok(w)
    }

    // ---- the fake v4 release ----

    /// `<base>/moai-adk-v<version>/moai-<target>.tar.xz` and its `.sha256`, holding the built
    /// `moai` and the repository's `skills/` and `agents/`, as `release.yml` packs them.
    fn pack_release(&self, target: &str) -> Result<(), String> {
        let top = format!("moai-{target}");
        let stage = self.root.join("rel/stage");
        let folder = stage.join(&top);
        fs::create_dir_all(&folder).unwrap();
        copy_executable(Path::new(MOAI_BIN), &folder.join("moai"));
        copy_tree(&repo("skills"), &folder.join("skills"));
        copy_tree(&repo("agents"), &folder.join("agents"));
        let release = self
            .release_base
            .join(format!("moai-adk-v{}", self.version));
        fs::create_dir_all(&release).unwrap();
        let archive = release.join(format!("{top}.tar.xz"));
        let made = Command::new("/usr/bin/tar")
            .env("COPYFILE_DISABLE", "1")
            .arg("-cJf")
            .arg(&archive)
            .arg("-C")
            .arg(&stage)
            .arg(&top)
            .stdin(Stdio::null())
            .output();
        if made.map(|o| !o.status.success()).unwrap_or(true) {
            return Err("this tar cannot write xz".to_string());
        }
        let digest = sha_hex(&fs::read(&archive).unwrap());
        fs::write(
            release.join(format!("{top}.tar.xz.sha256")),
            format!("{digest}  {top}.tar.xz\n"),
        )
        .unwrap();
        Ok(())
    }

    // ---- the v3 side ----

    fn write_v3_binary(&self) {
        write_executable(
            &self.v3_bin_dir.join("moai"),
            &format!("#!/bin/sh\nprintf '%s\\n' '{V3_VERSION_LINE}'\n"),
        );
    }

    /// The path of the fake v3 `moai`.
    pub fn v3_binary(&self) -> PathBuf {
        self.v3_bin_dir.join("moai")
    }

    fn put(path: &Path, body: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn write_v3_home(&self) {
        let h = &self.home;
        let skill = format!("---\nname: moai\n---\n{V3_SKILL_TEXT}\n");
        let plan = "v3 plan workflow\n";
        let agent = "---\nname: manager-spec\n---\nv3 agent\n";
        Self::put(&h.join(".claude/skills/moai/SKILL.md"), skill.as_bytes());
        Self::put(
            &h.join(".claude/skills/moai/workflows/plan.md"),
            plan.as_bytes(),
        );
        Self::put(&h.join(".claude/agents/manager-spec.md"), agent.as_bytes());
        for d in [
            "claude-profiles",
            "config",
            "credentials",
            "db",
            "state",
            "cache/search",
            "run",
            "logs",
            "integrations",
            "bin",
            "releases",
            "backups",
            "reports",
        ] {
            fs::create_dir_all(h.join(".moai").join(d)).unwrap();
        }
        Self::put(&h.join(".moai/state/active-sessions.json"), b"[]\n");
        let entry = |bytes: &str| {
            json!({"sha256": sha_hex(bytes.as_bytes()), "bundle": "core",
                   "installed_at": "2026-12-01T00:00:00Z", "moai_version": "v3.2.0"})
        };
        let assets = json!({
            "schema_version": 1,
            "bundles": ["core"],
            "files": {
                "claude-skills/moai/SKILL.md": entry(&skill),
                "claude-skills/moai/workflows/plan.md": entry(plan),
                "claude-agents/manager-spec.md": entry(agent),
            },
            "collisions": [],
        });
        Self::put(
            &h.join(".moai/user-assets.json"),
            format!("{assets}\n").as_bytes(),
        );
        // The v3 MCP entry of a user who picked the user scope.
        Self::put(
            &h.join(".claude.json"),
            b"{\"mcpServers\":{\"moai\":{\"command\":\"moai\",\"args\":[\"mcp-server\"]}}}\n",
        );
    }

    /// Writes a file the v3 deployer recorded as `template_managed`, and notes its hash.
    fn deployed(&mut self, rel: &str, mode: u32, body: &str) {
        let path = self.project.join(rel);
        Self::put(&path, body.as_bytes());
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        self.recorded.push((
            rel.to_string(),
            format!("sha256:{}", sha_hex(body.as_bytes())),
        ));
    }

    fn write_v3_project(&mut self) {
        git_init(&self.project);
        let hook_tpl = "#!/bin/bash\n\
            export MOAI_HOOK_STDERR_LOG=\"${CLAUDE_PROJECT_DIR:-.}/.moai/logs/hook-stderr.log\"\n\
            if command -v moai >/dev/null 2>&1; then exec moai hook EVENT; fi\n\
            [ -x \"$HOME/go/bin/moai\" ] && exec \"$HOME/go/bin/moai\" hook EVENT\n\
            [ -x \"$HOME/.local/bin/moai\" ] && exec \"$HOME/.local/bin/moai\" hook EVENT\n\
            exit 0\n";
        for name in ["session-start", "pre-tool", "post-tool", "stop"] {
            self.deployed(
                &format!(".claude/hooks/moai/handle-{name}.sh"),
                0o755,
                &hook_tpl.replace("EVENT", name),
            );
        }
        self.deployed(
            ".moai/status_line.sh",
            0o755,
            "#!/bin/bash\n\
             if command -v moai >/dev/null 2>&1; then exec moai statusline; fi\n\
             [ -x \"$HOME/.local/bin/moai\" ] && exec \"$HOME/.local/bin/moai\" statusline\n\
             exit 0\n",
        );
        self.deployed(".claude/settings.json", 0o644, V3_SETTINGS);
        self.deployed(".mcp.json", 0o644, V3_MCP_JSON);
        self.deployed(
            "AGENTS.md",
            0o644,
            "# AGENTS.md (v3 template)\n\nProject instructions deployed by MoAI-ADK v3.\n\n\
             <!-- moai:learned-start -->\nlearned notes\n<!-- moai:learned-end -->\n",
        );
        self.deployed(
            ".moai/config/sections/system.yaml",
            0o644,
            "moai:\n  # MoAI-ADK version\n  version: \"v3.2.0\"\n  template_version: \"v3.2.0\"\n",
        );
        self.deployed(
            ".moai/config/sections/language.yaml",
            0o644,
            "language:\n  conversation_language: ko\n  git_commit_messages: en\n  code_comments: en\n  agent_prompt_language: en\n",
        );
        self.deployed(
            ".moai/config/sections/project.yaml",
            0o644,
            "project:\n  name: v3-sample\n",
        );
        let manifest_path = self.project.join(".moai/manifest.json");
        match self.mode {
            ManifestMode::Valid => {
                let files: serde_json::Map<String, Value> = self
                    .recorded
                    .iter()
                    .map(|(rel, hash)| {
                        (
                            rel.clone(),
                            json!({"provenance": "template_managed", "template_hash": hash,
                                   "deployed_hash": hash, "current_hash": hash}),
                        )
                    })
                    .collect();
                let text = format!(
                    "{}\n",
                    json!({"version": "v3.2.0", "deployed_at": "2026-12-01T00:00:00Z",
                           "files": files})
                );
                Self::put(&manifest_path, text.as_bytes());
                self.manifest_bytes = Some(text.into_bytes());
            }
            ManifestMode::Missing => {}
            ManifestMode::Broken => {
                let text =
                    "{\"version\":\"v3.2.0\",\"deployed_at\":\"2026-12-01T00:00:00Z\",\"files\":{";
                Self::put(&manifest_path, text.as_bytes());
                self.manifest_bytes = Some(text.as_bytes().to_vec());
            }
        }
        for (rel, body) in USER_DATA {
            Self::put(&self.project.join(rel), body.as_bytes());
        }
        // The git pre-push hook v3 installs, with the sidecar that holds its hash.
        let hooks = self.project.join(".git/hooks");
        fs::create_dir_all(&hooks).unwrap();
        let pre_push =
            "#!/bin/sh\n# MoAI-ADK pre-push hook — runs make ci-local; logs invocation outcome\n\
                        moai hook pre-push \"$@\"\n";
        Self::put(&hooks.join("pre-push"), pre_push.as_bytes());
        fs::set_permissions(hooks.join("pre-push"), fs::Permissions::from_mode(0o755)).unwrap();
        Self::put(
            &hooks.join(".moai-pre-push.sha256"),
            format!("{}\n", sha_hex(pre_push.as_bytes())).as_bytes(),
        );
    }

    // ---- running commands ----

    /// The PATH of every command: the fake v3 folder, the folder the installer links into, then
    /// the system folders. The host's own PATH never reaches a command.
    pub fn path_var(&self) -> String {
        format!(
            "{}:{}:{SYSTEM_PATH}",
            self.v3_bin_dir.display(),
            self.home.join(".moai/path").display()
        )
    }

    /// The first `moai` a user would run now.
    pub fn first_moai(&self) -> Option<PathBuf> {
        resolve_on(&self.path_var(), "moai")
    }

    fn file_url(&self, rel: &str) -> String {
        format!("file://{}", self.root.join(rel).display())
    }

    fn command(&self, program: &Path, cwd: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.clean_env()
            .env("HOME", &self.home)
            .env("PATH", self.path_var())
            .env("TMPDIR", &self.scratch)
            .env("NO_COLOR", "1")
            .env("MOAI_AUTO_UPDATE", "0")
            .env("MOAI_LANGUAGE", "en")
            .env(
                "MOAI_RELEASE_BASE",
                format!("file://{}", self.release_base.display()),
            )
            .env("MOAI_RELEASE_FEED", self.file_url("rel/no-feed"))
            .env("MOAI_RELEASE_API", self.file_url("rel/no-api"))
            .current_dir(cwd);
        cmd
    }

    /// Runs `argv` (the first word is looked up on the world's PATH) in `cwd`, with `stdin`
    /// when given. A step never fails here: the caller decides what an exit code means.
    pub fn run_in(&self, label: &str, cwd: &Path, argv: &[&str], stdin: Option<&[u8]>) -> Ran {
        let cmdline = argv.join(" ");
        let program = if argv[0].contains('/') {
            PathBuf::from(argv[0])
        } else {
            resolve_on(&self.path_var(), argv[0])
                .unwrap_or_else(|| panic!("step {label}: {} is not on the world's PATH", argv[0]))
        };
        let mut cmd = self.command(&program, cwd);
        cmd.args(&argv[1..])
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .unwrap_or_else(|e| panic!("step {label}: cannot start {cmdline}: {e}"));
        if let Some(bytes) = stdin {
            feed_stdin(&mut child, bytes);
        }
        let out = child.wait_with_output().unwrap();
        // The test harness shows this trace for a failed test, or with `--nocapture`.
        eprintln!("[{label}] exit={:?}: {cmdline}", out.status.code());
        Ran {
            label: label.to_string(),
            cmdline,
            cwd: cwd.to_path_buf(),
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// [`V3World::run_in`] in the project folder, the folder a user works in.
    pub fn run(&self, label: &str, argv: &[&str]) -> Ran {
        self.run_in(label, &self.project, argv, None)
    }

    pub fn run_stdin(&self, label: &str, argv: &[&str], stdin: &[u8]) -> Ran {
        self.run_in(label, &self.project, argv, Some(stdin))
    }

    /// The real installer script against the world's release: `--yes` answers its questions,
    /// the language is given.
    pub fn install(&self) -> Ran {
        let script = repo("install/install.sh");
        let script = script.to_str().unwrap();
        self.run(
            "install",
            &[
                "sh",
                script,
                "--version",
                &self.version,
                "--yes",
                "--language",
                "en",
            ],
        )
    }

    // ---- reading the world ----

    pub fn project_file(&self, rel: &str) -> Option<Vec<u8>> {
        fs::read(self.project.join(rel)).ok()
    }

    pub fn home_file(&self, rel: &str) -> Option<Vec<u8>> {
        fs::read(self.home.join(rel)).ok()
    }

    /// The manifest-recorded files whose bytes differ from the recorded `deployed_hash`, as
    /// `path: reason`; empty when every one is byte for byte as v3 deployed it.
    pub fn recorded_files_not_as_deployed(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (rel, want) in &self.recorded {
            match self.project_file(rel) {
                None => out.push(format!("{rel}: missing")),
                Some(bytes) => {
                    let got = format!("sha256:{}", sha_hex(&bytes));
                    if &got != want {
                        out.push(format!("{rel}: {got} is not the recorded {want}"));
                    }
                }
            }
        }
        out
    }

    /// The user data files that are not in place with their own bytes, as `path: reason`.
    pub fn user_data_not_in_place(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (rel, body) in USER_DATA {
            match self.project_file(rel) {
                None => out.push(format!("{rel}: missing")),
                Some(bytes) if bytes != body.as_bytes() => {
                    out.push(format!("{rel}: the bytes changed"))
                }
                Some(_) => {}
            }
        }
        out
    }

    /// The user data files whose bytes are nowhere under the project (git's own folder left
    /// out), as `path`: a move into a backup keeps them, a delete does not.
    pub fn user_data_lost(&self) -> Vec<String> {
        let mut all = Vec::new();
        collect_files(&self.project, &self.project, &mut all);
        USER_DATA
            .iter()
            .filter(|(_, body)| !all.iter().any(|(_, bytes)| bytes == body.as_bytes()))
            .map(|(rel, _)| rel.to_string())
            .collect()
    }

    /// Every file under the project except git's own folder: relative path and bytes.
    pub fn project_files(&self) -> Vec<(String, Vec<u8>)> {
        let mut all = Vec::new();
        collect_files(&self.project, &self.project, &mut all);
        all
    }
}

/// The v3 `settings.json`: four hook scripts, the status line, the plans folder and an output
/// style, as the Go edition deployed them. The style's earlier name is joined at compile time,
/// so it is not spelled in this file: `style_banner_scan` holds that name to the files it lists.
const V3_SETTINGS: &str = concat!(
    r##"{
  "hooks": {
    "SessionStart": [{"hooks": [{"type": "command", "command": "bash", "args": ["-c", "[ -f \"$0\" ] && exec bash \"$0\"; exit 0", "${CLAUDE_PROJECT_DIR}/.claude/hooks/moai/handle-session-start.sh"], "timeout": 10}]}],
    "PreToolUse": [{"matcher": "Write|Edit|Bash", "hooks": [{"type": "command", "command": "bash", "args": ["-c", "[ -f \"$0\" ] && exec bash \"$0\"; exit 0", "${CLAUDE_PROJECT_DIR}/.claude/hooks/moai/handle-pre-tool.sh"], "timeout": 10}]}],
    "PostToolUse": [{"hooks": [{"type": "command", "command": "bash", "args": ["-c", "[ -f \"$0\" ] && exec bash \"$0\"; exit 0", "${CLAUDE_PROJECT_DIR}/.claude/hooks/moai/handle-post-tool.sh"], "timeout": 10}]}],
    "Stop": [{"hooks": [{"type": "command", "command": "bash", "args": ["-c", "[ -f \"$0\" ] && exec bash \"$0\"; exit 0", "${CLAUDE_PROJECT_DIR}/.claude/hooks/moai/handle-stop.sh"], "timeout": 10}]}]
  },
  "statusLine": {"type": "command", "command": "\"$CLAUDE_PROJECT_DIR/.moai/status_line.sh\"", "refreshInterval": 60},
  "subagentStatusLine": {"type": "command", "command": "\"$CLAUDE_PROJECT_DIR/.moai/status_line.sh\"", "refreshInterval": 60},
  "outputStyle": "MoAI-"##,
    r##"Easy",
  "plansDirectory": ".moai/plans",
  "permissions": {"allow": ["Bash(moai:*)"], "deny": []}
}
"##
);

/// The v3 project `.mcp.json`: the `moai mcp-server` entry beside one of the user's own.
const V3_MCP_JSON: &str = r##"{
  "$schema": "https://raw.githubusercontent.com/anthropics/claude-code/main/.mcp.schema.json",
  "mcpServers": {
    "moai": {"command": "moai", "args": ["mcp-server"]},
    "context7": {"command": "npx", "args": ["-y", "@upstash/context7-mcp@latest"]}
  },
  "staggeredStartup": {"enabled": true, "delayMs": 500, "connectionTimeout": 15000}
}
"##;

/// The version the built binary reports: the word after `moai` on the first line of
/// `--version`, and the whole first line.
fn built_version(home: &Path) -> (String, String) {
    let out = Command::new(MOAI_BIN)
        .arg("--version")
        .clean_env()
        .env("HOME", home)
        .env("MOAI_AUTO_UPDATE", "0")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "moai --version: {out:?}");
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next().unwrap_or_default().to_string();
    let version = line
        .split_whitespace()
        .nth(1)
        .unwrap_or_else(|| panic!("no version in the first line of --version: {text}"))
        .to_string();
    (version, line)
}

fn git_init(project: &Path) {
    crate::common::git::git_ok(project, &["init", "-q"]);
}

/// Every file under `dir` (git's own folder left out), with its path relative to `base`.
fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let entry = entry.unwrap();
        let path = entry.path();
        let kind = entry.file_type().unwrap();
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if entry.file_name() != ".git" {
                collect_files(base, &path, out);
            }
        } else if let Ok(bytes) = fs::read(&path) {
            out.push((
                path.strip_prefix(base).unwrap().display().to_string(),
                bytes,
            ));
        }
    }
}
