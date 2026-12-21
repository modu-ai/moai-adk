//! Windows PowerShell 5.1 runs of `install/install.ps1` for the two stops that GitHub #3269
//! reports (SPEC-20261221-install-ps51-menu-verbatim): the language menu that ends at `2)`, and
//! the verbatim `\\?\` prefix on `home_state_root`.
//!
//! The file compiles on Windows only. Every test runs `powershell.exe` (Windows PowerShell 5.1,
//! which ships with the operating system, so the existing Windows jobs need no new step) and
//! asserts that the host is version 5, so a run that falls to `pwsh` fails instead of passing
//! for the wrong reason. A runner without `powershell.exe` fails too: nothing here skips.
//!
//! The installs use a temporary HOME and a release served from `file://`: a zip that holds the
//! `moai.exe` this test build runs, and its `.sha256`. Nothing reaches the network, the real HOME
//! or the User PATH (the installer never edits it).
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// The `moai.exe` built for this test run.
const EXE: &str = env!("CARGO_BIN_EXE_moai");

/// Windows PowerShell 5.1 by its absolute path: the folder of `pwsh` is never searched.
fn powershell_51() -> PathBuf {
    let root = std::env::var_os("SystemRoot").expect("SystemRoot is set on Windows");
    let path = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    assert!(
        path.is_file(),
        "Windows PowerShell 5.1 is not at {path:?}: these tests do not skip"
    );
    path
}

/// The version `powershell.exe` reports, printed so the test output shows which host ran, and
/// required to be Windows PowerShell 5.1: `pwsh` (7) or any other answer fails the test.
fn assert_windows_powershell_51(version: Option<&str>, context: &str) {
    let version = version.unwrap_or_else(|| panic!("no PSVersion line in the output:\n{context}"));
    println!("powershell.exe PSVersion = {version}");
    assert!(
        version.starts_with("5.1"),
        "not Windows PowerShell 5.1 (PSVersion {version}):\n{context}"
    );
}

/// `$PSVersionTable.PSVersion` of the `powershell.exe` that runs the installer.
fn powershell_version() -> String {
    let out = Command::new(powershell_51())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$PSVersionTable.PSVersion.ToString()",
        ])
        .output()
        .expect("powershell.exe runs");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}
/// A PATH that holds the system folders only, so no `claude`, `moai` or `pwsh` of the machine is
/// found by the installer.
fn system_path() -> String {
    let root = std::env::var("SystemRoot").expect("SystemRoot is set on Windows");
    format!(r"{root}\System32;{root}\System32\WindowsPowerShell\v1.0")
}

/// A PowerShell program (ASCII only) that checks the host is version 5, loads the named functions
/// of `install.ps1` by their syntax tree and then runs `body`.
fn harness(functions: &[&str], body: &str) -> String {
    let names = functions
        .iter()
        .map(|name| format!("'{name}'"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        r#"
$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion.Major -ne 5) {{ throw ('not Windows PowerShell 5: ' + $PSVersionTable.PSVersion) }}
Write-Output ('version|' + $PSVersionTable.PSVersion.ToString())
$tokens = $null
$errs = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($env:INSTALL_PS1, [ref]$tokens, [ref]$errs)
if ($errs.Count -gt 0) {{ throw ('install.ps1 does not parse: ' + $errs[0].Message) }}
foreach ($name in @({names})) {{
    $fn = $ast.Find({{ param($a) ($a -is [System.Management.Automation.Language.FunctionDefinitionAst]) -and ($a.Name -eq $name) }}, $true)
    if ($null -eq $fn) {{ throw ('install.ps1 has no function ' + $name) }}
    Invoke-Expression $fn.Extent.Text
}}
function Get-Hex([string]$Text) {{ return (($Text.ToCharArray() | ForEach-Object {{ '{{0:X4}}' -f [int]$_ }}) -join ' ') }}
{body}
"#
    )
}

/// Runs a harness under Windows PowerShell 5.1 with `stdin` as the terminal input.
fn run_harness(program: &str, stdin: &str) -> Output {
    use std::io::Write;
    let dir = TempDir::new().expect("temp dir");
    let file = dir.path().join("harness.ps1");
    fs::write(&file, program).expect("write the harness");
    let mut child = Command::new(powershell_51())
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg("& ([scriptblock]::Create([System.IO.File]::ReadAllText($env:INSTALL_HARNESS)))")
        .env("INSTALL_PS1", Path::new(ROOT).join("install/install.ps1"))
        .env("INSTALL_HARNESS", &file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("powershell.exe starts");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes())
        .expect("write stdin");
    child.wait_with_output().expect("powershell.exe ends")
}

/// Hexadecimal code units back to text.
fn decode(hex: &str) -> String {
    hex.split_whitespace()
        .map(|unit| {
            char::from_u32(u32::from_str_radix(unit, 16).expect("hex unit"))
                .expect("a scalar value")
        })
        .collect()
}

/// The value of the first `key|value` line of the harness output.
fn field<'a>(stdout: &'a str, key: &str) -> Option<&'a str> {
    stdout
        .lines()
        .filter_map(|line| line.split_once('|'))
        .find(|(k, _)| *k == key)
        .map(|(_, value)| value.trim_end())
}

/// REQ-2: with the answer `answer` at a terminal, the menu prints its four choices (the three
/// native names by code point) and returns `expected`, under Windows PowerShell 5.1.
fn menu_returns(answer: &str, expected: &str) {
    let program = harness(
        &[
            "Read-Answer",
            "Print-Info",
            "Print-Warning",
            "Read-LanguageChoice",
        ],
        r#"
$printed = & { $r = Read-LanguageChoice 'en'; Write-Output ('RESULT:' + $r) } 6>&1 | ForEach-Object { [string]$_ }
$code = ($printed | Where-Object { $_ -like 'RESULT:*' } | Select-Object -Last 1)
Write-Output ('result|' + $code.Substring(7))
Write-Output ('menu|' + (Get-Hex (($printed | Where-Object { $_ -notlike 'RESULT:*' }) -join "`n")))
"#,
    );
    let out = run_harness(&program, &format!("{answer}\n"));
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "the menu run failed:\n{stdout}\n{stderr}"
    );
    assert_windows_powershell_51(field(&stdout, "version"), &stdout);
    assert_eq!(
        field(&stdout, "result"),
        Some(expected),
        "answer {answer}:\n{stdout}\n{stderr}"
    );
    let menu = decode(field(&stdout, "menu").expect("a menu line"));
    for line in [
        "  1) English",
        "  2) \u{D55C}\u{AD6D}\u{C5B4}",
        "  3) \u{65E5}\u{672C}\u{8A9E}",
        "  4) \u{4E2D}\u{6587}",
    ] {
        assert!(menu.contains(line), "the menu lacks `{line}`:\n{menu}");
    }
}

#[test]
fn language_menu_returns_ko_for_2_under_windows_powershell_5_1() {
    menu_returns("2", "ko");
}

#[test]
fn language_menu_returns_ja_for_3_under_windows_powershell_5_1() {
    menu_returns("3", "ja");
}

#[test]
fn language_menu_returns_zh_for_4_under_windows_powershell_5_1() {
    menu_returns("4", "zh");
}

/// REQ-5 under Windows PowerShell 5.1 (the stand-in for a binary that still answers a prefixed
/// `home_state_root`: no fake `moai.exe` can be built here): both prefix forms are taken off, a
/// path without one stays as it is.
#[test]
fn verbatim_prefix_is_stripped_under_windows_powershell_5_1() {
    let program = harness(
        &["Remove-VerbatimPrefix"],
        r#"
foreach ($case in @('\\?\C:\Users\me', '\\?\UNC\srv\share\me', 'C:\Users\me', '\\srv\share\me')) {
    Write-Output ('strip|' + $case + '|' + (Remove-VerbatimPrefix $case))
}
"#,
    );
    let out = run_harness(&program, "");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_windows_powershell_51(field(&stdout, "version"), &stdout);
    let cases: Vec<(&str, &str)> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("strip|"))
        .map(|rest| rest.trim_end().split_once('|').expect("input|output"))
        .collect();
    assert_eq!(
        cases,
        vec![
            (r"\\?\C:\Users\me", r"C:\Users\me"),
            (r"\\?\UNC\srv\share\me", r"\\srv\share\me"),
            (r"C:\Users\me", r"C:\Users\me"),
            (r"\\srv\share\me", r"\\srv\share\me"),
        ]
    );
}

/// A temporary HOME and the project folder the binary runs in.
struct World {
    _tmp: TempDir,
    home: PathBuf,
    proj: PathBuf,
}

fn world() -> World {
    let tmp = TempDir::new().expect("temp dir");
    let home = tmp.path().join("home");
    let proj = tmp.path().join("proj");
    fs::create_dir_all(&home).expect("home");
    fs::create_dir_all(&proj).expect("proj");
    World {
        _tmp: tmp,
        home,
        proj,
    }
}

/// REQ-4 with the real binary: the answer names the state folder without `\\?\`.
#[test]
fn install_inspect_home_state_root_has_no_verbatim_prefix() {
    let w = world();
    let out = Command::new(EXE)
        .args(["install-inspect", "--json"])
        .env("HOME", &w.home)
        .env("USERPROFILE", &w.home)
        .env("PATH", system_path())
        .current_dir(&w.proj)
        .stdin(Stdio::null())
        .output()
        .expect("install-inspect runs");
    let envelope: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("an envelope on stdout");
    assert_eq!(envelope["ok"], serde_json::json!(true), "{envelope}");
    let root = envelope["result"]["home_state_root"]
        .as_str()
        .expect("home_state_root is text");
    assert!(!root.starts_with(r"\\?\"), "verbatim prefix kept: {root}");
    assert!(
        root.ends_with(moai_cli::home_root::MOAI_DIR),
        "unexpected state folder: {root}"
    );
}

/// `file://` address of a local path, in the form Windows PowerShell reads (`file:///C:/…`).
fn file_url(path: &Path) -> String {
    format!("file:///{}", path.display().to_string().replace('\\', "/"))
}

/// A release `version` served from a folder: `moai-x86_64-pc-windows-msvc.zip` holding this build's
/// `moai.exe`, and the `.sha256` beside it. Returns the download base address.
fn serve_release(root: &Path, version: &str) -> String {
    let stage = root.join("stage");
    fs::create_dir_all(&stage).expect("stage");
    fs::copy(EXE, stage.join("moai.exe")).expect("copy moai.exe");
    let tag_dir = root.join("download").join(format!("moai-adk-v{version}"));
    fs::create_dir_all(&tag_dir).expect("tag folder");
    let name = "moai-x86_64-pc-windows-msvc.zip";
    let zip = tag_dir.join(name);
    let made = Command::new(powershell_51())
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg("Compress-Archive -LiteralPath $env:SRC -DestinationPath $env:DST -Force")
        .env("SRC", stage.join("moai.exe"))
        .env("DST", &zip)
        .output()
        .expect("Compress-Archive runs");
    assert!(
        made.status.success() && zip.is_file(),
        "the zip was not made: {}",
        String::from_utf8_lossy(&made.stderr)
    );
    let digest = Sha256::digest(fs::read(&zip).expect("read the zip"));
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    fs::write(
        tag_dir.join(format!("{name}.sha256")),
        format!("{hex}  {name}\n"),
    )
    .expect("sha256");
    file_url(&root.join("download"))
}

/// REQ-7 with the real binary: `install.ps1` runs to the end under Windows PowerShell 5.1 with a
/// temporary HOME and a local release, and puts `moai.exe` in the version folder.
#[test]
fn full_install_succeeds_under_windows_powershell_5_1() {
    let w = world();
    let release = w._tmp.path().join("release");
    let version = powershell_version();
    assert_windows_powershell_51(Some(&version), "the version probe before the install");
    let base = serve_release(&release, "1.2.3");
    let out = Command::new(powershell_51())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(Path::new(ROOT).join("install/install.ps1"))
        .args(["--version", "1.2.3", "--language", "en", "--yes"])
        .env("HOME", &w.home)
        .env("USERPROFILE", &w.home)
        .env("PATH", system_path())
        .env("CI", "1")
        .env("MOAI_RELEASE_BASE", &base)
        .env(
            "MOAI_RELEASE_FEED",
            file_url(&release.join("releases.atom")),
        )
        .env("MOAI_RELEASE_API", file_url(&release.join("releases.json")))
        .current_dir(&w.proj)
        .stdin(Stdio::null())
        .output()
        .expect("install.ps1 runs");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        !stdout.contains("ArgumentNullException") && !stderr.contains("ArgumentNullException"),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    let installed = w
        .home
        .join(moai_cli::home_root::MOAI_DIR)
        .join("versions")
        .join("1.2.3")
        .join("bin")
        .join("moai.exe");
    assert!(installed.is_file(), "{installed:?} is missing:\n{stdout}");
}
