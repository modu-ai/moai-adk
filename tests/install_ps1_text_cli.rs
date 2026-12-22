//! Text and `pwsh` checks of `install/install.ps1` for the two stops that GitHub #3269 reports
//! (SPEC-20261221-install-ps51-menu-verbatim): the language menu that ends at `2)` under
//! Windows PowerShell 5.1, and the verbatim `\\?\` prefix on `home_state_root`.
//!
//! The tests here read the script as text, or run only its small functions under PowerShell 7
//! (`pwsh`); they never run the installer and never touch the network or the real HOME. The
//! Windows PowerShell 5.1 runs are in `install_ps1_windows_cli.rs`, which compiles on Windows
//! only. A test that needs `pwsh` and finds none prints `not_run:` and returns: that is not a
//! pass, and the READY note says whether `pwsh` was there.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn script_text() -> String {
    fs::read_to_string(Path::new(ROOT).join("install/install.ps1"))
        .expect("install.ps1 is readable")
}

/// The first `pwsh` on the test process's own PATH, if any.
fn pwsh() -> Option<PathBuf> {
    let name = if cfg!(windows) { "pwsh.exe" } else { "pwsh" };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// A PowerShell program (ASCII only) that loads the functions of the script by their syntax
/// tree, stubs the one function that reads a terminal, and prints one `key|text` line for each
/// localized text and for each case of `Remove-VerbatimPrefix`. Texts go out as hexadecimal code
/// units, so no console encoding can change them.
const HARNESS: &str = r#"
$ErrorActionPreference = 'Stop'
$tokens = $null
$errs = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($env:INSTALL_PS1, [ref]$tokens, [ref]$errs)
if ($errs.Count -gt 0) { throw ('install.ps1 does not parse: ' + $errs[0].Message) }
$loaded = @{}
foreach ($name in @('Read-LanguageChoice', 'Get-ParticipationQuestion', 'Write-StarNotice', 'Remove-VerbatimPrefix')) {
    $fn = $ast.Find({ param($a) ($a -is [System.Management.Automation.Language.FunctionDefinitionAst]) -and ($a.Name -eq $name) }, $true)
    if ($null -ne $fn) { Invoke-Expression $fn.Extent.Text; $loaded[$name] = $true }
}
function Read-Answer([string]$Prompt) { return '' }
$RepoUrl = 'REPO'
function Get-Hex([string]$Text) { return (($Text.ToCharArray() | ForEach-Object { '{0:X4}' -f [int]$_ }) -join ' ') }
foreach ($code in @('en', 'ko', 'ja', 'zh')) {
    Write-Output ('question-' + $code + '|' + (Get-Hex (Get-ParticipationQuestion $code)))
    $star = & { Write-StarNotice $code } 6>&1 | ForEach-Object { [string]$_ }
    Write-Output ('star-' + $code + '|' + (Get-Hex ($star -join "`n")))
}
$menu = & { $null = Read-LanguageChoice 'en' } 6>&1 | ForEach-Object { [string]$_ }
Write-Output ('menu|' + (Get-Hex ($menu -join "`n")))
if ($loaded.ContainsKey('Remove-VerbatimPrefix')) {
    foreach ($case in @('\\?\C:\Users\me', '\\?\UNC\srv\share\me', 'C:\Users\me', '/home/me', '\\srv\share\me')) {
        Write-Output ('strip|' + $case + '|' + (Remove-VerbatimPrefix $case))
    }
}
else {
    Write-Output 'strip-missing|Remove-VerbatimPrefix is not defined in install.ps1'
}
"#;

/// The harness output as `(key, rest)` pairs, or `None` (after printing `not_run:`) without `pwsh`.
fn run_harness() -> Option<Vec<(String, String)>> {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return None;
    };
    let dir = TempDir::new().expect("temp dir");
    let harness = dir.path().join("harness.ps1");
    fs::write(&harness, HARNESS).expect("write the harness");
    let out = Command::new(pwsh)
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg("& ([scriptblock]::Create([System.IO.File]::ReadAllText($env:INSTALL_HARNESS)))")
        .env("INSTALL_PS1", Path::new(ROOT).join("install/install.ps1"))
        .env("INSTALL_HARNESS", &harness)
        // PowerShell writes a cache and a profile folder under HOME: give it its own.
        .env("HOME", dir.path())
        .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
        .env("POWERSHELL_UPDATECHECK", "Off")
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .output()
        .expect("pwsh runs");
    assert!(
        out.status.success(),
        "the harness failed under pwsh:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).expect("ASCII output");
    Some(
        text.lines()
            .filter_map(|line| line.split_once('|'))
            .map(|(key, rest)| (key.to_string(), rest.to_string()))
            .collect(),
    )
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

/// The localized texts of the script as the script printed them before this change, read from the
/// script of the revision before it under `pwsh` 7 (where the four-argument `Concat` works).
/// `REPO` stands for the repository address the harness gives `$RepoUrl`. A change of one code
/// point in any of them fails `localized_texts_keep_their_code_points`.
const GOLDEN: &[(&str, &str)] = &[
    ("question-en", "Take part in improving MoAI?\nWhen moai fails inside, it shows you a masked issue draft and asks each time before sending it.\nNothing is sent now, and `moai participation off` turns this off. [Y/n] "),
    ("star-en", "Read the official documentation:\nhttps://adk.mo.ai.kr\nIf you like moai-adk, please give it a star on GitHub.\nREPO"),
    ("question-ko", "사용자 개선 참여에 동의할까요?\nmoai 안에서 오류가 나면 가린 이슈 초안을 보여 드리고, 보낼지 그때마다 다시 물어요.\n지금은 아무것도 보내지 않고, `moai participation off`로 언제든 끌 수 있어요. [Y/n] "),
    ("star-ko", "공식 문서는 여기에서 볼 수 있어요.\nhttps://adk.mo.ai.kr\nmoai-adk가 마음에 드셨다면 GitHub star를 눌러 주세요.\nREPO"),
    ("question-ja", "ユーザー改善プログラムに参加しますか？\nmoai の内部でエラーが起きると、伏せ字にした Issue の下書きを表示し、送るかどうかをその都度たずねます。\n今は何も送信しません。`moai participation off` でいつでもやめられます。 [Y/n] "),
    ("star-ja", "公式ドキュメントはこちらです。\nhttps://adk.mo.ai.kr\nmoai-adk が気に入ったら、GitHub でスターをお願いします。\nREPO"),
    ("question-zh", "是否参与用户改进计划？\n当 moai 内部出错时，会显示隐去敏感内容的 Issue 草稿，并且每次发送前都会再问您。\n现在不会发送任何内容，随时可用 `moai participation off` 关闭。 [Y/n] "),
    ("star-zh", "官方文档在这里：\nhttps://adk.mo.ai.kr\n如果您喜欢 moai-adk，请在 GitHub 上为它点个 Star。\nREPO"),
    ("menu", "\nWhich language should the model use when it talks with you?\n  1) English\n  2) 한국어\n  3) 日本語\n  4) 中文"),
];

/// REQ-1: no multi-part text is built with a `Concat` call. Windows PowerShell 5.1 picks an
/// overload of the four-argument call that does not take it, so the menu stops at `2)`; one rule
/// (`-join` over an array) is checked for all of them. PowerShell names are case-insensitive.
#[test]
fn no_string_concat_call_remains_in_install_ps1() {
    let script = script_text().to_ascii_lowercase();
    let calls = script.matches("::concat").count();
    assert_eq!(
        calls, 0,
        "{calls} Concat call(s) remain in install/install.ps1"
    );
}

/// REQ-3, REQ-2: every localized text, and the language menu with its four choices, is made of
/// the same code points as before the change.
#[test]
fn localized_texts_keep_their_code_points() {
    let Some(lines) = run_harness() else { return };
    for (key, text) in GOLDEN {
        let (_, hex) = lines
            .iter()
            .find(|(k, _)| k == key)
            .unwrap_or_else(|| panic!("the harness printed no `{key}` line"));
        let got = decode(hex);
        assert_eq!(&got, text, "the code points of `{key}` changed");
    }
    assert_eq!(
        lines
            .iter()
            .filter(|(k, _)| k != "strip" && k != "strip-missing")
            .count(),
        GOLDEN.len(),
        "the harness printed a text that has no golden value"
    );
}

/// REQ-5: the script reads `home_state_root` through one function that takes off both verbatim
/// prefixes, and uses that value for every later path.
#[test]
fn script_strips_the_verbatim_state_prefix_before_use() {
    let script = script_text();
    let read = script
        .lines()
        .find(|line| line.contains("$stateHome =") && line.contains("home_state_root"))
        .expect("the line that reads home_state_root");
    assert!(
        read.contains("Remove-VerbatimPrefix"),
        "home_state_root is used as it is: {read}"
    );
    let body_start = script
        .find("function Remove-VerbatimPrefix")
        .expect("a function Remove-VerbatimPrefix");
    let body = &script[body_start..];
    let body = &body[..body.find("\n}\n").expect("the function ends")];
    assert!(
        body.contains(r"'\\?\UNC\'"),
        "the UNC prefix is not handled:\n{body}"
    );
    assert!(
        body.contains(r"'\\?\'"),
        "the drive prefix is not handled:\n{body}"
    );
}

/// REQ-5 at run time under `pwsh`: both forms lose the prefix (the UNC form keeps its two
/// leading backslashes), and a path without one stays as it is.
#[test]
fn remove_verbatim_prefix_strips_both_forms_and_keeps_other_paths() {
    let Some(lines) = run_harness() else { return };
    let strip: Vec<(&str, &str)> = lines
        .iter()
        .filter(|(k, _)| k == "strip" || k == "strip-missing")
        .map(|(k, rest)| (k.as_str(), rest.as_str()))
        .collect();
    assert!(
        strip.iter().all(|(k, _)| *k == "strip"),
        "install.ps1 has no Remove-VerbatimPrefix: {strip:?}"
    );
    let cases: Vec<(&str, &str)> = strip
        .iter()
        .map(|(_, rest)| rest.split_once('|').expect("input|output"))
        .collect();
    assert_eq!(
        cases,
        vec![
            (r"\\?\C:\Users\me", r"C:\Users\me"),
            (r"\\?\UNC\srv\share\me", r"\\srv\share\me"),
            (r"C:\Users\me", r"C:\Users\me"),
            ("/home/me", "/home/me"),
            (r"\\srv\share\me", r"\\srv\share\me"),
        ]
    );
}
