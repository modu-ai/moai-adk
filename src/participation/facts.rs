//! The environment block of an issue draft (SPEC-20261213-issue-environment-block).
//!
//! [`gather`] reads the machine and [`render`] turns what was read into the thirteen lines, so a
//! fixture pins the format and every rule. A value of the block is a build constant, a word from
//! a list in this file, a dotted number, a hex commit or a `ll`/`ll-RR` language tag: [`render`]
//! writes nothing else of what was read, so no path, user name, host name, URL, project name or
//! environment value can appear. What cannot be read is `unknown`; a probe says why.

use crate::claude::VersionProbe;
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

/// How long one version command may take (REQ-6).
const PROBE_LIMIT: Duration = Duration::from_secs(5);
/// A longer answer is no version.
const OUTPUT_LIMIT: usize = 4096;
/// The most read of a file that names the platform.
const FILE_LIMIT: u64 = 64 * 1024;
/// The verdict words of [`crate::state_root::classify`].
const VERDICTS: [&str; 9] = [
    "none",
    "empty",
    "unknown",
    "refuse",
    "rust",
    "rust-first",
    "mixed",
    "go",
    "interrupted",
];
const SHELLS: [&str; 14] = [
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "ksh",
    "tcsh",
    "csh",
    "nu",
    "pwsh",
    "powershell",
    "cmd",
    "elvish",
    "xonsh",
];
const DISTRIBUTIONS: [&str; 22] = [
    "almalinux",
    "alpine",
    "amzn",
    "arch",
    "centos",
    "debian",
    "elementary",
    "fedora",
    "gentoo",
    "kali",
    "linuxmint",
    "manjaro",
    "nixos",
    "ol",
    "opensuse-leap",
    "opensuse-tumbleweed",
    "pop",
    "raspbian",
    "rhel",
    "rocky",
    "ubuntu",
    "void",
];

/// The keys of the block, in the order of its lines (REQ-2).
pub const KEYS: [&str; 13] = [
    "moai version",
    "OS",
    "Build",
    "Install",
    "Shell",
    "git",
    "Claude Code",
    "API endpoint",
    "PATH moai",
    "v3 traces",
    "Earlier state folder",
    "Project",
    "Language",
];
/// The languages the shipped detection catalog names; any other one is only counted.
const LANGUAGES: [&str; 14] = [
    "c",
    "cpp",
    "csharp",
    "go",
    "java",
    "javascript",
    "kotlin",
    "lua",
    "php",
    "python",
    "ruby",
    "rust",
    "swift",
    "typescript",
];

/// What a version probe answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    Output(String),
    NotFound,
    Unreadable,
    Timeout,
}

/// The source of the operating system's version on this platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum System {
    /// The text of `SystemVersion.plist`.
    Mac(Option<String>),
    /// The texts of `os-release` and of `/proc/sys/kernel/osrelease`.
    Linux {
        release: Option<String>,
        kernel: Option<String>,
    },
    /// What `cmd /c ver` printed.
    Windows(Probe),
    Other,
}

/// What the project folder holds of the previous generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectTraces {
    pub verdict: String,
    /// Go-generation hook entries in its settings; `None` when the settings cannot be read.
    pub hooks: Option<usize>,
}

/// What the project profile says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileRead {
    None,
    Unreadable,
    Read {
        languages: Vec<String>,
        flow: Option<String>,
    },
}

/// What was read, before any rule of the block.
#[derive(Clone, Debug)]
pub struct Observed {
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub system: System,
    pub build_note: &'static str,
    pub build_commit: Option<&'static str>,
    /// The canonical path of this executable.
    pub exe: Option<PathBuf>,
    /// The canonical HOME folder.
    pub home: Option<PathBuf>,
    pub cargo_home: Option<PathBuf>,
    pub shell: Option<String>,
    pub git: Probe,
    pub claude: Probe,
    pub base_url: Option<String>,
    /// The generation word of the first `moai` on PATH.
    pub path_moai: Option<String>,
    pub home_verdict: Option<String>,
    /// `None` when there is no project folder.
    pub project_traces: Option<ProjectTraces>,
    pub earlier: Option<bool>,
    pub profile: ProfileRead,
    pub recorded_language: Option<String>,
    pub locale: Option<String>,
}

/// `text` when it is `N(.N){0,3}` in ASCII digits.
fn dotted(text: &str) -> Option<&str> {
    let parts: Vec<&str> = text.split('.').collect();
    (parts.len() <= 4
        && parts
            .iter()
            .all(|p| (1..=10).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())))
    .then_some(text)
}

/// The version in the text of `SystemVersion.plist`.
pub fn mac_version(plist: &str) -> Option<String> {
    let (_, after) = plist.split_once("<key>ProductVersion</key>")?;
    let (value, _) = after
        .trim_start()
        .strip_prefix("<string>")?
        .split_once('<')?;
    dotted(value).map(str::to_string)
}

/// The distribution id (a word of a list, `other` for any other) and its version.
pub fn linux_release(text: &str) -> (Option<&'static str>, Option<String>) {
    let field = |name: &str| {
        text.lines().find_map(|line| {
            line.strip_prefix(name)?
                .strip_prefix('=')
                .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\''))
        })
    };
    let id = field("ID").map(|id| known(id, &DISTRIBUTIONS).unwrap_or("other"));
    let version = field("VERSION_ID").and_then(dotted).map(str::to_string);
    (id, version)
}

/// The version in what `cmd /c ver` prints, in any language of Windows.
pub fn windows_version(text: &str) -> Option<String> {
    let (_, after) = text.split_once('[')?;
    let (inside, _) = after.split_once(']')?;
    dotted(inside.split_whitespace().next_back()?).map(str::to_string)
}

/// The word of `list` that equals `value`; the returned text is the list's own.
fn known(value: &str, list: &[&'static str]) -> Option<&'static str> {
    list.iter().copied().find(|word| *word == value)
}

fn reason(probe: &Probe) -> &'static str {
    match probe {
        Probe::NotFound => "unknown (not found)",
        Probe::Timeout => "unknown (timeout)",
        Probe::Unreadable | Probe::Output(_) => "unknown (unreadable)",
    }
}

fn os_line(o: &Observed) -> String {
    let unknown = || "unknown".to_string();
    let version = match &o.system {
        System::Mac(plist) => plist
            .as_deref()
            .and_then(mac_version)
            .unwrap_or_else(unknown),
        System::Windows(probe) => match probe {
            Probe::Output(text) => windows_version(text).unwrap_or_else(|| reason(probe).into()),
            failed => reason(failed).into(),
        },
        System::Linux { release, kernel } => {
            let wsl = kernel.as_deref().is_some_and(|k| {
                let k = k.to_ascii_lowercase();
                k.contains("microsoft") || k.contains("wsl")
            });
            let distribution = match release.as_deref().map(linux_release) {
                Some((id, version)) if id.is_some() || version.is_some() => format!(
                    "{} {}",
                    id.unwrap_or("unknown"),
                    version.unwrap_or_else(unknown)
                ),
                _ => unknown(),
            };
            format!("{}{distribution}", if wsl { "wsl " } else { "" })
        }
        System::Other => unknown(),
    };
    format!("{} {version} {}", o.os, o.arch)
}

fn build_line(o: &Observed) -> String {
    let kind = [
        ("release build ", "release"),
        ("CI build ", "CI"),
        ("local build ", "local"),
        ("unnumbered build ", "unnumbered"),
    ]
    .iter()
    .find(|(start, _)| o.build_note.starts_with(start))
    .map_or("unknown", |(_, word)| word);
    let commit = o
        .build_commit
        .filter(|c| crate::build_commit::well_formed(c))
        .map_or_else(
            || "unknown".to_string(),
            |c| {
                let dirty = if c.ends_with("-dirty") { "+dirty" } else { "" };
                format!("{}{dirty}", &c[..12])
            },
        );
    format!("{kind}, commit {commit}")
}

/// Where the executable sits, never the path itself.
fn install_word(o: &Observed) -> &'static str {
    let Some(bin) = o.exe.as_deref().and_then(Path::parent) else {
        return "unknown";
    };
    let named =
        |dir: Option<&Path>, name: &str| dir.and_then(Path::file_name) == Some(name.as_ref());
    if o.home
        .as_deref()
        .is_some_and(|home| crate::bin_names::versions_dir_of(home, bin).is_some())
    {
        "release-layout"
    } else if o.cargo_home.as_ref().is_some_and(|c| bin == c.join("bin"))
        || o.home.as_ref().is_some_and(|h| bin == h.join(".cargo/bin"))
    {
        "cargo"
    } else if named(bin.parent(), "target") || named(bin.parent().and_then(Path::parent), "target")
    {
        // `target/<profile>/` or `target/<target triple>/<profile>/`.
        "cargo-target"
    } else {
        "other"
    }
}

fn shell_word(shell: Option<&str>) -> &'static str {
    let name = shell
        .and_then(|s| s.rsplit(['/', '\\']).next())
        .map(|n| n.strip_suffix(".exe").unwrap_or(n))
        .filter(|n| !n.is_empty());
    match name {
        None => "unknown",
        Some(name) => known(name, &SHELLS).unwrap_or("other"),
    }
}

fn git_version(probe: &Probe) -> String {
    let number = match probe {
        Probe::Output(text) => text.strip_prefix("git version ").and_then(|rest| {
            let end = rest
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(rest.len());
            dotted(rest[..end].trim_end_matches('.'))
        }),
        _ => None,
    };
    number.map_or_else(|| reason(probe).to_string(), str::to_string)
}

fn claude_line(probe: &Probe) -> String {
    let number = match probe {
        Probe::Output(text) => dotted(text),
        _ => None,
    };
    number.map_or_else(|| reason(probe).to_string(), str::to_string)
}

/// `default`, `z.ai` or `other`; the address itself is never written.
fn endpoint_word(url: Option<&str>) -> &'static str {
    let Some(url) = url.filter(|u| !u.is_empty()) else {
        return "default";
    };
    let authority = url
        .split_once("://")
        .map_or("", |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host == "api.anthropic.com" {
        "default"
    } else if host == "z.ai" || host.ends_with(".z.ai") {
        "z.ai"
    } else {
        "other"
    }
}

fn path_moai_word(generation: Option<&str>) -> &'static str {
    match generation {
        Some("rust") => "rust",
        Some("go") => "go",
        Some("not_probed") => "not probed",
        Some("absent") => "none",
        _ => "unknown",
    }
}

fn traces_line(o: &Observed) -> String {
    let verdict = |v: &str| known(v, &VERDICTS).unwrap_or("unknown");
    let home = o.home_verdict.as_deref().map_or("unknown", verdict);
    let (project, hooks) = match &o.project_traces {
        None => ("n/a", "n/a".to_string()),
        Some(traces) => (
            verdict(&traces.verdict),
            traces
                .hooks
                .map_or_else(|| "unknown".to_string(), |n| n.to_string()),
        ),
    };
    format!("home {home}, project {project}, project hooks {hooks}")
}

fn project_line(profile: &ProfileRead) -> String {
    let (languages, flow) = match profile {
        ProfileRead::None => return "none".into(),
        ProfileRead::Unreadable => return "unreadable".into(),
        ProfileRead::Read { languages, flow } => (languages, flow),
    };
    let mut names: Vec<String> = Vec::new();
    let mut other = 0usize;
    for language in languages {
        match known(language, &LANGUAGES) {
            Some(word) => names.push(word.to_string()),
            None => other += 1,
        }
    }
    if other > 0 {
        names.push(format!("other {other}"));
    }
    if names.is_empty() {
        names.push("none".into());
    }
    let flow = match flow {
        None => "none",
        Some(flow) => known(flow, crate::profile::WORK_FLOWS).unwrap_or("unknown"),
    };
    format!("languages {}; flow {flow}", names.join(", "))
}

/// `value` as `ll` or `ll-RR`; a POSIX locale's encoding and modifier are cut first.
fn language_tag(value: &str) -> Option<String> {
    let tag = value.split(['.', '@']).next().unwrap_or("");
    let mut parts = tag.split(['-', '_']);
    let letters = |part: &str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic());
    let language = parts.next().filter(|p| letters(p))?.to_ascii_lowercase();
    match (parts.next(), parts.next()) {
        (None, _) => Some(language),
        (Some(region), None) if letters(region) => {
            Some(format!("{language}-{}", region.to_ascii_uppercase()))
        }
        _ => None,
    }
}

/// The thirteen lines of the block, each ending in a line end.
pub fn render(o: &Observed) -> String {
    let language = o
        .recorded_language
        .as_deref()
        .or(o.locale.as_deref())
        .and_then(language_tag)
        .unwrap_or_else(|| "unknown".into());
    let earlier = match o.earlier {
        Some(true) => "present",
        Some(false) => "absent",
        None => "unknown",
    };
    let values = [
        o.version.to_string(),
        os_line(o),
        build_line(o),
        install_word(o).to_string(),
        shell_word(o.shell.as_deref()).to_string(),
        git_version(&o.git),
        claude_line(&o.claude),
        endpoint_word(o.base_url.as_deref()).to_string(),
        path_moai_word(o.path_moai.as_deref()).to_string(),
        traces_line(o),
        earlier.to_string(),
        project_line(&o.profile),
        language,
    ];
    KEYS.iter()
        .zip(values)
        .map(|(key, value)| format!("{key}: {value}\n"))
        .collect()
}

/// Runs a version command within [`PROBE_LIMIT`]. On unix it leads a process group of its own,
/// and the group is stopped when the time is up, so a child it left behind goes with it.
fn run_probe(mut command: Command) -> Probe {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) if e.kind() == ErrorKind::NotFound => return Probe::NotFound,
        Err(_) => return Probe::Unreadable,
    };
    let stdout = child.stdout.take();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = stdout {
            let _ = pipe.take(OUTPUT_LIMIT as u64 + 1).read_to_end(&mut out);
        }
        let _ = tx.send(out);
    });
    let deadline = Instant::now() + PROBE_LIMIT;
    // The output comes first: a launcher may end while its child still holds the pipe.
    let Ok(out) = rx.recv_timeout(PROBE_LIMIT) else {
        crate::claude::stop_process_group(&mut child);
        return Probe::Timeout;
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() && out.len() <= OUTPUT_LIMIT => {
                return String::from_utf8(out).map_or(Probe::Unreadable, Probe::Output)
            }
            Ok(Some(_)) => return Probe::Unreadable,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                crate::claude::stop_process_group(&mut child);
                return Probe::Timeout;
            }
        }
    }
}

fn git_probe() -> Probe {
    let mut command = Command::new("git");
    command.arg("--version");
    crate::identity::scrub_git_env(&mut command);
    run_probe(command)
}

fn claude_probe(path: &str) -> Probe {
    match crate::claude::claude_version() {
        VersionProbe::Found((a, b, c)) => Probe::Output(format!("{a}.{b}.{c}")),
        VersionProbe::TimedOut { .. } => Probe::Timeout,
        VersionProbe::NoVersion if crate::install::resolve_on_path(path, "claude").is_some() => {
            Probe::Unreadable
        }
        VersionProbe::NoVersion => Probe::NotFound,
    }
}

/// A system file that names the platform; it may be a link, as `/etc/os-release` is.
fn system_file(path: &str) -> Option<String> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(FILE_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn system() -> System {
    if cfg!(target_os = "macos") {
        System::Mac(system_file(
            "/System/Library/CoreServices/SystemVersion.plist",
        ))
    } else if cfg!(target_os = "linux") {
        System::Linux {
            release: system_file("/etc/os-release").or_else(|| system_file("/usr/lib/os-release")),
            kernel: system_file("/proc/sys/kernel/osrelease"),
        }
    } else if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/c", "ver"]);
        System::Windows(run_probe(command))
    } else {
        System::Other
    }
}

/// The Go-generation hook entries in the project's settings; `None` when they cannot be read.
/// A link is not followed.
fn go_hook_count(project: &Path) -> Option<usize> {
    let kind = |path: &Path| match fs::symlink_metadata(path) {
        Ok(m) => Some(Some(m)),
        Err(e) if e.kind() == ErrorKind::NotFound => Some(None),
        Err(_) => None,
    };
    let folder = project.join(".claude");
    match kind(&folder)? {
        None => return Some(0),
        Some(m) if !m.is_dir() => return None,
        Some(_) => {}
    }
    let file = folder.join("settings.json");
    match kind(&file)? {
        None => return Some(0),
        Some(m) if !m.is_file() => return None,
        Some(_) => {}
    }
    let bytes = crate::profile::read(&file).ok()??;
    let Value::Object(map) = serde_json::from_slice(&bytes).ok()? else {
        return None;
    };
    Some(
        map.get("hooks")
            .and_then(Value::as_object)
            .map_or(0, |hooks| crate::go_hooks::split(hooks).0.len()),
    )
}

/// The nearest folder at or above `cwd` that is a checkout or holds project state, below HOME.
fn project_folder(cwd: &Path, home: Option<&Path>) -> Option<PathBuf> {
    cwd.ancestors()
        .take_while(|folder| Some(*folder) != home)
        .find(|folder| {
            [
                ".git",
                crate::state_root::MOAI_DIR,
                crate::state_root::EARLIER_PROJECT_DIR,
            ]
            .iter()
            .any(|mark| folder.join(mark).exists())
        })
        .map(Path::to_path_buf)
}

fn profile_read(project: &Path) -> ProfileRead {
    match crate::profile::read_profile(project) {
        Ok((profile, _)) => ProfileRead::Read {
            languages: profile.detected.map(|d| d.languages).unwrap_or_default(),
            flow: profile.work_flow.map(|w| w.flow),
        },
        Err(e) if e == crate::profile::PROFILE_MISSING => ProfileRead::None,
        Err(_) => ProfileRead::Unreadable,
    }
}

/// Reads the machine for one block, with HOME and the current folder as given. Reads only; it
/// starts `git`, `claude` and the first `moai` on PATH for their versions.
pub fn gather(home: Option<&Path>, cwd: Option<&Path>) -> Observed {
    let var = |name: &str| {
        std::env::var_os(name)
            .map(|v| v.to_string_lossy().into_owned())
            .filter(|v| !v.is_empty())
    };
    let canonical = |path: &Path| fs::canonicalize(path).ok();
    let real_home = home.and_then(canonical);
    let cwd = cwd.and_then(canonical);
    let project = cwd
        .as_deref()
        .and_then(|cwd| project_folder(cwd, real_home.as_deref()));
    let path = var("PATH").unwrap_or_default();
    // Outside a project there is no tree to protect; `.git` below the current folder holds no
    // program, so only relative PATH entries stay unprobed there.
    let tree = project
        .clone()
        .unwrap_or_else(|| cwd.unwrap_or_default().join(".git"));
    Observed {
        version: crate::BUILD_VERSION,
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        system: system(),
        build_note: crate::BUILD_NOTE,
        build_commit: crate::build_commit::BUILD_COMMIT,
        exe: std::env::current_exe().ok().and_then(|exe| canonical(&exe)),
        home: real_home,
        cargo_home: var("CARGO_HOME").and_then(|c| canonical(Path::new(&c))),
        shell: var("SHELL"),
        git: git_probe(),
        claude: claude_probe(&path),
        base_url: var("ANTHROPIC_BASE_URL"),
        path_moai: crate::install::moai_on_path_state(&tree, &path, None)["generation"]
            .as_str()
            .map(str::to_string),
        home_verdict: home.map(|h| crate::state_root::classify_home(h).generation.to_string()),
        project_traces: project.as_deref().map(|p| ProjectTraces {
            verdict: crate::state_root::classify(p).generation.to_string(),
            hooks: go_hook_count(p),
        }),
        earlier: home.and_then(|h| {
            // Only presence is reported (D-6); the folder's name stays with `home_root`.
            let [_, folder] = crate::home_root::both_state_dirs(h);
            match fs::symlink_metadata(folder) {
                Ok(_) => Some(true),
                Err(e) if e.kind() == ErrorKind::NotFound => Some(false),
                Err(_) => None,
            }
        }),
        profile: project.as_deref().map_or(ProfileRead::None, profile_read),
        recorded_language: home.and_then(crate::language::home_conversation),
        locale: var("LC_ALL")
            .or_else(|| var("LC_MESSAGES"))
            .or_else(|| var("LANG")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "1c6db3461d4f0c7019b4adb747877dc5648ea758";

    /// The machine of the SPEC's example block.
    fn example() -> Observed {
        Observed {
            version: "4.2650.1",
            os: "macos",
            arch: "aarch64",
            system: System::Mac(Some(
                "<dict>\n\t<key>ProductName</key>\n\t<string>macOS</string>\n\t\
                 <key>ProductVersion</key>\n\t<string>27.2</string>\n</dict>\n"
                    .into(),
            )),
            build_note: "release build 1 (MOAI_RELEASE_VERSION), built 2026-12-13 UTC",
            build_commit: Some(SHA),
            exe: Some("/h/.moai/versions/4.2650.1/bin/moai".into()),
            home: Some("/h".into()),
            cargo_home: None,
            shell: Some("/bin/zsh".into()),
            git: Probe::Output("git version 2.50.1\n".into()),
            claude: Probe::Output("2.1.346".into()),
            base_url: None,
            path_moai: Some("rust".into()),
            home_verdict: Some("none".into()),
            project_traces: Some(ProjectTraces {
                verdict: "none".into(),
                hooks: Some(0),
            }),
            earlier: Some(false),
            profile: ProfileRead::Read {
                languages: vec!["rust".into(), "typescript".into()],
                flow: Some("next-flow".into()),
            },
            recorded_language: Some("ko".into()),
            locale: None,
        }
    }

    fn line(observed: &Observed, key: &str) -> String {
        let block = render(observed);
        let prefix = format!("{key}: ");
        block
            .lines()
            .find_map(|l| l.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("no `{key}` line in:\n{block}"))
            .to_string()
    }

    /// SPEC-20261213-issue-environment-block AC-1: the thirteen lines, in order.
    #[test]
    fn the_block_is_the_thirteen_lines_in_order() {
        let block = render(&example());
        assert_eq!(
            block,
            "moai version: 4.2650.1\n\
             OS: macos 27.2 aarch64\n\
             Build: release, commit 1c6db3461d4f\n\
             Install: release-layout\n\
             Shell: zsh\n\
             git: 2.50.1\n\
             Claude Code: 2.1.346\n\
             API endpoint: default\n\
             PATH moai: rust\n\
             v3 traces: home none, project none, project hooks 0\n\
             Earlier state folder: absent\n\
             Project: languages rust, typescript; flow next-flow\n\
             Language: ko\n"
        );
        let keys: Vec<&str> = block
            .lines()
            .map(|l| l.split_once(": ").expect("key: value").0)
            .collect();
        assert_eq!(keys, KEYS);
    }

    /// AC-1: what cannot be read is `unknown`, and every line stays.
    #[test]
    fn every_line_stays_when_nothing_could_be_read() {
        let observed = Observed {
            version: "4.2650.1",
            os: "linux",
            arch: "x86_64",
            system: System::Linux {
                release: None,
                kernel: None,
            },
            build_note: "something else",
            build_commit: None,
            exe: None,
            home: None,
            cargo_home: None,
            shell: None,
            git: Probe::NotFound,
            claude: Probe::Unreadable,
            base_url: None,
            path_moai: None,
            home_verdict: None,
            project_traces: None,
            earlier: None,
            profile: ProfileRead::Unreadable,
            recorded_language: None,
            locale: None,
        };
        assert_eq!(
            render(&observed),
            "moai version: 4.2650.1\n\
             OS: linux unknown x86_64\n\
             Build: unknown, commit unknown\n\
             Install: unknown\n\
             Shell: unknown\n\
             git: unknown (not found)\n\
             Claude Code: unknown (unreadable)\n\
             API endpoint: default\n\
             PATH moai: unknown\n\
             v3 traces: home unknown, project n/a, project hooks n/a\n\
             Earlier state folder: unknown\n\
             Project: unreadable\n\
             Language: unknown\n"
        );
    }

    /// AC-1: the OS version parsers take dotted numbers only.
    #[test]
    fn os_versions_are_read_from_each_platform_source() {
        let plist = |v: &str| format!("<key>ProductVersion</key>\n  <string>{v}</string>");
        assert_eq!(mac_version(&plist("15.1.2")).as_deref(), Some("15.1.2"));
        assert_eq!(mac_version(&plist("1.2.3.4")).as_deref(), Some("1.2.3.4"));
        for bad in ["1.2.3.4.5", "", "15.x", "/Users/a", "1..2"] {
            assert_eq!(mac_version(&plist(bad)), None, "{bad:?}");
        }
        assert_eq!(mac_version("<string>15.1</string>"), None);

        assert_eq!(
            linux_release("NAME=x\nID=ubuntu\nVERSION_ID=\"24.04\"\n"),
            (Some("ubuntu"), Some("24.04".into()))
        );
        assert_eq!(
            linux_release("ID='zelda-os'\nVERSION_ID=rolling\n"),
            (Some("other"), None)
        );
        assert_eq!(linux_release("PRETTY_NAME=x\n"), (None, None));

        for (text, want) in [
            (
                "\r\nMicrosoft Windows [Version 10.0.22631.4460]\r\n",
                Some("10.0.22631.4460"),
            ),
            ("Microsoft Windows [版本 10.0.19045]", Some("10.0.19045")),
            ("Microsoft Windows [Version zelda]", None),
            ("Microsoft Windows", None),
        ] {
            assert_eq!(windows_version(text).as_deref(), want, "{text:?}");
        }
    }

    /// AC-1: the line of each platform, WSL told by the kernel release.
    #[test]
    fn the_os_line_names_platform_version_and_architecture() {
        let mut o = example();
        o.os = "linux";
        o.arch = "x86_64";
        let release = Some("ID=debian\nVERSION_ID=\"13\"\n".to_string());
        o.system = System::Linux {
            release: release.clone(),
            kernel: Some("6.8.0-45-generic\n".into()),
        };
        assert_eq!(line(&o, "OS"), "linux debian 13 x86_64");
        for kernel in [
            "5.15.153.1-microsoft-standard-WSL2\n",
            "4.4.0-19041-Microsoft\n",
        ] {
            o.system = System::Linux {
                release: release.clone(),
                kernel: Some(kernel.into()),
            };
            assert_eq!(line(&o, "OS"), "linux wsl debian 13 x86_64", "{kernel}");
        }
        o.system = System::Linux {
            release: Some("ID=arch\n".into()),
            kernel: None,
        };
        assert_eq!(line(&o, "OS"), "linux arch unknown x86_64");
        o.os = "windows";
        o.system = System::Windows(Probe::Output(
            "Microsoft Windows [Version 10.0.22631.4460]".into(),
        ));
        assert_eq!(line(&o, "OS"), "windows 10.0.22631.4460 x86_64");
        o.system = System::Windows(Probe::Timeout);
        assert_eq!(line(&o, "OS"), "windows unknown (timeout) x86_64");
        o.os = "freebsd";
        o.system = System::Other;
        assert_eq!(line(&o, "OS"), "freebsd unknown x86_64");
    }

    /// REQ-3: each value of a line is a word of a list, a number or a tag.
    #[test]
    fn each_line_takes_only_the_words_of_its_list() {
        let mut o = example();

        for (note, want) in [
            ("release build 0 (MOAI_RELEASE_VERSION), built", "release"),
            ("CI build 7 (MOAI_BUILD_NUMBER), built", "CI"),
            ("local build 5 (MOAI_LOCAL_BUILD), built", "local"),
            ("unnumbered build (no MOAI_LOCAL_BUILD", "unnumbered"),
        ] {
            o.build_note = note;
            assert_eq!(line(&o, "Build"), format!("{want}, commit 1c6db3461d4f"));
        }
        o.build_commit = Some("1c6db3461d4f0c7019b4adb747877dc5648ea758-dirty");
        assert_eq!(line(&o, "Build"), "unnumbered, commit 1c6db3461d4f+dirty");
        o.build_commit = Some("/Users/zelda");
        assert_eq!(line(&o, "Build"), "unnumbered, commit unknown");

        for (exe, want) in [
            ("/h/.moai/versions/1/bin/moai", "release-layout"),
            ("/h/.cargo/bin/moai", "cargo"),
            ("/c/bin/moai", "cargo"),
            ("/w/target/debug/moai", "cargo-target"),
            (
                "/w/target/x86_64-unknown-linux-gnu/release/moai",
                "cargo-target",
            ),
            ("/usr/local/bin/moai", "other"),
        ] {
            o.cargo_home = Some("/c".into());
            o.exe = Some(exe.into());
            assert_eq!(line(&o, "Install"), want, "{exe}");
        }

        for (shell, want) in [
            ("/usr/local/bin/fish", "fish"),
            (r"C:\Program Files\PowerShell\7\pwsh.exe", "pwsh"),
            ("/home/zelda/bin/zelda-shell", "other"),
            ("", "unknown"),
        ] {
            o.shell = Some(shell.into());
            assert_eq!(line(&o, "Shell"), want, "{shell}");
        }

        for (output, want) in [
            ("git version 2.39.5 (Apple Git-154)\n", "2.39.5"),
            ("git version 2.45.1.windows.1\n", "2.45.1"),
            ("git version zelda\n", "unknown (unreadable)"),
            ("2.50.1\n", "unknown (unreadable)"),
        ] {
            o.git = Probe::Output(output.into());
            assert_eq!(line(&o, "git"), want, "{output:?}");
        }
        o.git = Probe::Timeout;
        assert_eq!(line(&o, "git"), "unknown (timeout)");
        o.claude = Probe::Output("zelda".into());
        assert_eq!(line(&o, "Claude Code"), "unknown (unreadable)");

        for (url, want) in [
            ("", "default"),
            ("https://api.anthropic.com", "default"),
            ("https://api.z.ai/api/anthropic", "z.ai"),
            ("https://zelda:pw@API.Z.AI:443/x", "z.ai"),
            ("https://api.z.ai.zelda.example/x", "other"),
            ("https://zelda.example:8443/api.z.ai", "other"),
            ("zelda", "other"),
        ] {
            o.base_url = Some(url.into());
            assert_eq!(line(&o, "API endpoint"), want, "{url}");
        }

        for (word, want) in [
            ("go", "go"),
            ("unknown", "unknown"),
            ("not_probed", "not probed"),
            ("absent", "none"),
            ("/Users/zelda/moai", "unknown"),
        ] {
            o.path_moai = Some(word.into());
            assert_eq!(line(&o, "PATH moai"), want, "{word}");
        }

        o.home_verdict = Some("rust-first".into());
        o.project_traces = Some(ProjectTraces {
            verdict: "go".into(),
            hooks: Some(7),
        });
        assert_eq!(
            line(&o, "v3 traces"),
            "home rust-first, project go, project hooks 7"
        );
        o.home_verdict = Some("zelda".into());
        o.project_traces = Some(ProjectTraces {
            verdict: "zelda".into(),
            hooks: None,
        });
        assert_eq!(
            line(&o, "v3 traces"),
            "home unknown, project unknown, project hooks unknown"
        );
        o.earlier = Some(true);
        assert_eq!(line(&o, "Earlier state folder"), "present");

        o.profile = ProfileRead::Read {
            languages: vec!["Zelda".into(), "go".into(), "other-one".into()],
            flow: None,
        };
        assert_eq!(line(&o, "Project"), "languages go, other 2; flow none");
        o.profile = ProfileRead::Read {
            languages: vec![],
            flow: Some("zelda".into()),
        };
        assert_eq!(line(&o, "Project"), "languages none; flow unknown");
        o.profile = ProfileRead::None;
        assert_eq!(line(&o, "Project"), "none");

        for (recorded, locale, want) in [
            (Some("KO-kr"), Some("ja_JP.UTF-8"), "ko-KR"),
            (Some("ko-zelda"), Some("ja_JP.UTF-8"), "unknown"),
            (None, Some("ja_JP.UTF-8"), "ja-JP"),
            (None, Some("de_DE@euro"), "de-DE"),
            (None, Some("C"), "unknown"),
            (None, Some("zelda"), "unknown"),
            (None, Some("bob"), "unknown"),
            (None, None, "unknown"),
        ] {
            o.recorded_language = recorded.map(Into::into);
            o.locale = locale.map(Into::into);
            assert_eq!(line(&o, "Language"), want, "{recorded:?} {locale:?}");
        }
    }

    /// The source of truth for the language words is the shipped detection catalog.
    #[test]
    fn the_language_list_holds_every_catalog_language() {
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../project_detect_catalog.json")).unwrap();
        let mut named = std::collections::BTreeSet::new();
        for rows in catalog.as_object().unwrap().values() {
            for row in rows.as_array().into_iter().flatten() {
                if let Some(language) = row["language"].as_str() {
                    named.insert(language.to_string());
                }
            }
        }
        assert_eq!(
            named.iter().map(String::as_str).collect::<Vec<_>>(),
            LANGUAGES
        );
    }

    /// AC-1 (REQ-1, REQ-13): the draft's body is the block, a blank line and the failure.
    #[test]
    fn the_draft_body_is_the_block_a_blank_line_and_the_failure() {
        let block = render(&example());
        let mut draft = super::super::draft("card note", "src/a.rs:1", "x");
        let (title, fingerprint) = (draft.title.clone(), draft.fingerprint.clone());
        super::super::add_block(&mut draft, &block);
        assert_eq!(
            draft.body,
            format!("{block}\nCommand: card note\nLocation: src/a.rs:1\nError: x\n")
        );
        assert_eq!(draft.title, title);
        assert_eq!(draft.title, "moai card note: panic at src/a.rs:1");
        assert_eq!(draft.fingerprint, fingerprint);
        // REQ-9: the command, location and masked error line only.
        assert_eq!(fingerprint, crate::digest(b"card note\nsrc/a.rs:1\nx"));
    }
}
