# MoAI-ADK installer (Rust edition) for PowerShell — served at https://adk.mo.ai.kr/install.ps1.
#
#   irm https://adk.mo.ai.kr/install.ps1 | iex
#
# Same contract as install.sh: download the release archive for this machine
# (`moai-<target>`), verify its SHA-256 before anything is written (a missing, malformed or
# different checksum stops the install), and place its binary in the version folder the binary
# itself names (`moai install-inspect` -> `home_state_root`):
#
#   <state home>\versions\<version>\bin\moai.exe   (a regular file; no bin\moai-cli.exe is made)
#   <link dir>\moai.exe                            (default <state home>\path)
#
# The archive's `moai` is the binary; an archive that holds only an earlier `moai-cli` is copied
# under the name `moai`, and an archive with neither stops before anything is written
# (SPEC-20261127-installed-binary-name-moai). A `moai-cli` that an earlier install left is never
# changed or removed.
#
# The User PATH and shell profiles are never edited. A Go-edition `moai` that is first on PATH is
# shown and asked about once (--yes answers); on a yes it is renamed in its own folder to
# `moai.v3-backup-<UTC>.exe`, never deleted, and otherwise left as it is while the script prints
# the exact `Move-Item` command and what to run next (SPEC-20261207-install-go-aside). Requires
# PowerShell 5.1 or later; on macOS and Linux `pwsh` runs the same flow with the `.tar.xz` archive.
#
# The language of the conversation with the model comes from --language, else
# MOAI_LANGUAGE, else (at a terminal) a numbered menu, else the locale, else English. After the
# commands are linked the script runs `moai language-set --home --if-absent <code>` once;
# that records only when nothing is recorded yet, so a reinstall never overwrites an earlier
# choice, and a moai without it only costs a warning. Everything this script prints stays
# English whatever the language, except the four-line documentation and star notice that ends
# a finished install at a terminal (SPEC-20261208-star-notice): it speaks that language.
#
# A release archive carries the skill package and the base agents beside the binary (`skills\`,
# `agents\`); they go into the version folder next to `bin\`, where `moai update` reads them
# (SPEC-20261117-installer-skill-agents). Into the host (Claude Code) they go only
# through the product's own preview and confirmed apply, `moai update --json` and then
# `moai update --confirm <plan_digest> --json`: this script copies nothing into a host
# folder. It shows the folders the preview names, asks once at a terminal (--yes answers for a
# run without one) and then names the next steps for each host it found.

$ErrorActionPreference = "Stop"
# PowerShell's progress bar (a download, a copy, a removal) is redrawn on a terminal and leaves its
# text between the installer's lines and after the last one; the installer prints its own lines,
# so the notice that ends a finished install is the last text on the screen.
$ProgressPreference = "SilentlyContinue"

$RepoUrl = "https://github.com/modu-ai/moai-adk"
$ReleaseBase = if ($env:MOAI_RELEASE_BASE) { $env:MOAI_RELEASE_BASE } else { "$RepoUrl/releases/download" }
$ReleaseFeed = if ($env:MOAI_RELEASE_FEED) { $env:MOAI_RELEASE_FEED } else { "$RepoUrl/releases.atom" }
$ReleaseApi = if ($env:MOAI_RELEASE_API) { $env:MOAI_RELEASE_API } else { "https://api.github.com/repos/modu-ai/moai-adk/releases?per_page=100" }
$TagPrefix = "moai-adk-v"
$IsWin = ($IsWindows -or ($null -eq $IsWindows -and $env:OS -eq "Windows_NT"))
$Exe = if ($IsWin) { ".exe" } else { "" }

function Print-Info { Write-Host "[INFO] " -ForegroundColor Cyan -NoNewline; Write-Host $args }
function Print-Success { Write-Host "[SUCCESS] " -ForegroundColor Green -NoNewline; Write-Host $args }
function Print-Warning { Write-Host "[WARNING] " -ForegroundColor Yellow -NoNewline; Write-Host $args }
function Print-Error { Write-Host "[ERROR] " -ForegroundColor Red -NoNewline; Write-Host $args }

$script:TmpDir = $null
$script:StageDir = $null
$script:PartTmp = $null
function Remove-Temp {
    foreach ($d in @($script:PartTmp, $script:StageDir, $script:TmpDir)) {
        if ($d -and (Test-Path -LiteralPath $d)) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
function Fail([string]$Message) {
    Print-Error $Message
    Remove-Temp
    exit 1
}

function Show-Usage {
    Write-Host "Usage: install.ps1 [OPTIONS]"
    Write-Host ""
    Write-Host "Options:"
    Write-Host "  --version VERSION     Install a specific version, for example 4.2647.12 (default: latest)"
    Write-Host "  --install-dir DIR     Put the moai command in DIR (default: <state home>\path)"
    Write-Host "  --channel CHANNEL     stable (default) or rc: rc also takes releases marked as pre-releases"
    Write-Host "  --language CODE       Language of your conversation with the model, for example en, ko, ja or"
    Write-Host "                        zh (default: asked at a terminal, else MOAI_LANGUAGE, else your locale,"
    Write-Host "                        else en). MoAI's own messages stay English, except the documentation"
    Write-Host "                        and star notice that ends a finished install."
    Write-Host "  --yes                 Answer yes to the questions: install the MoAI skill and agents into the"
    Write-Host "                        hosts found (the preview is still shown) and rename a Go edition moai"
    Write-Host "                        that is first on your PATH to moai.v3-backup-<UTC> in its own folder;"
    Write-Host "                        without a terminal and without --yes nothing is written into your home"
    Write-Host "                        folder's host settings and the Go moai is left as it is; --yes never"
    Write-Host "                        asks the improvement participation question, which is asked once at"
    Write-Host "                        a terminal when no answer is recorded (moai participation shows it)"
    Write-Host "  -h, --help           Show this help message"
    Write-Host ""
    Write-Host "Examples:"
    Write-Host '  irm https://adk.mo.ai.kr/install.ps1 | iex'
    Write-Host '  & ([scriptblock]::Create((irm https://adk.mo.ai.kr/install.ps1))) --version 4.2647.12'
    Write-Host '  & ([scriptblock]::Create((irm https://adk.mo.ai.kr/install.ps1))) --channel rc'
    Write-Host '  & ([scriptblock]::Create((irm https://adk.mo.ai.kr/install.ps1))) --language ko'
}

# A version is SemVer-shaped text only: it becomes part of a URL and a folder name. A HeadVer
# version (`4.2647.12`, `{head}.{yearweek}.{build}`) is one; so is `2026.11.0-rc.1` of the earlier
# scheme.
function Test-Version([string]$V) {
    return ($V -match '^[0-9][0-9A-Za-z.+-]*$') -and ($V -notmatch '\.\.')
}

# The conversation language is one of the four codes the language module holds:
# en, ko, ja and zh, the same list the install menu offers and moai accepts. Anything else —
# a well-shaped code like fr or pt-BR included — is refused here, so nothing outside the list
# reaches the binary or the recorded file.
function Test-Language([string]$V) {
    return (($V -ceq "en") -or ($V -ceq "ko") -or ($V -ceq "ja") -or ($V -ceq "zh"))
}

# The language of the first of LC_ALL, LC_MESSAGES, LANG that is set (`ko_KR.UTF-8` -> ko), else
# the culture of the session (Windows); as written, or "" when it is C, POSIX, invariant or no code.
function Get-LocaleLanguage {
    foreach ($name in @("LC_ALL", "LC_MESSAGES", "LANG")) {
        $loc = [Environment]::GetEnvironmentVariable($name)
        if (-not $loc) { continue }
        $part = ($loc -split '[_.@]')[0]
        if (($part -in "C", "POSIX") -or -not (Test-Language $part)) { return "" }
        return $part
    }
    try { $part = (Get-Culture).TwoLetterISOLanguageName } catch { return "" }
    if ($part -and $part -ne "iv" -and (Test-Language $part)) { return $part }
    return ""
}

# One line from the terminal after the prompt text. [Console]::In.ReadLine() gives $null when the
# input is closed, and a null answer takes the default. Read-Host would end the whole host there,
# and the install with it, on Linux. Whether Ctrl-D closes the input depends on the host: press
# Enter to take the default.
function Read-Answer([string]$Prompt) {
    Write-Host "${Prompt}: " -NoNewline
    try { $line = [Console]::In.ReadLine() } catch { $line = $null }
    if ($null -eq $line) { Write-Host "" }
    return $line
}

# Asks for the language at a terminal. A wrong answer is asked again, three answers at most, then
# the default is used; an empty answer or the end of input takes the default too.
function Read-LanguageChoice([string]$Default) {
    Write-Host ""
    Write-Host "Which language should the model use when it talks with you?"
    Write-Host "  1) English"
    Write-Host (-join @("  2) ", [char]0xD55C, [char]0xAD6D, [char]0xC5B4))
    Write-Host (-join @("  3) ", [char]0x65E5, [char]0x672C, [char]0x8A9E))
    Write-Host (-join @("  4) ", [char]0x4E2D, [char]0x6587))
    $known = @{ "1" = "en"; "2" = "ko"; "3" = "ja"; "4" = "zh" }
    for ($try = 0; $try -lt 3; $try++) {
        $answer = Read-Answer "Choose 1-4 [default: $Default]"
        if ($null -eq $answer) { break }
        $answer = $answer.Trim()
        if ($answer -eq "") { return $Default }
        if ($known.ContainsKey($answer)) { return $known[$answer] }
        Print-Warning "Please type a number from 1 to 4."
    }
    Print-Info "Using $Default."
    return $Default
}

# The supported platforms (SPEC-20261117-supported-platforms): macOS on
# Apple silicon, Linux x86_64 and Windows x86_64. Anything else stops before a download or a write.
$SupportedPlatforms = "macOS arm64 (Apple silicon), Linux x86_64, Windows x86_64"

# Windows: the triple for the architecture Windows reports, or $null when it is not supported.
# A 32-bit PowerShell on 64-bit x86 Windows reports x86 (the Go installer's 64-bit OS check).
function Get-WindowsTarget([string]$Arch, [bool]$Is64BitOs) {
    if ($Arch -eq "x86" -and $Is64BitOs) { $Arch = "AMD64" }
    switch -Exact ($Arch.ToUpper()) {
        "AMD64" { return "x86_64-pc-windows-msvc" }
        "X64" { return "x86_64-pc-windows-msvc" }
    }
    return $null
}

# macOS and Linux (pwsh): the triple for `uname -s` / `uname -m`, or $null when not supported.
# An x86_64 shell under Rosetta 2 on Apple silicon ($Translated "1") runs on an arm64 machine.
function Get-UnixTarget([string]$Os, [string]$Machine, [string]$Translated) {
    if ($Os -eq "Darwin" -and $Machine -eq "x86_64" -and $Translated -eq "1") { $Machine = "arm64" }
    if ($Os -eq "Darwin" -and $Machine -in "arm64", "aarch64") { return "aarch64-apple-darwin" }
    if ($Os -eq "Linux" -and $Machine -in "x86_64", "amd64") { return "x86_64-unknown-linux-gnu" }
    return $null
}

# Windows architecture detection keeps the Go installer's layers (env vars, 64-bit OS check).
function Get-Target {
    if ($IsWin) {
        $arch = if ($env:ARCHITEW6432) { $env:ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
        $t = Get-WindowsTarget "$arch" ([Environment]::Is64BitOperatingSystem)
        $what = "Windows $arch"
    }
    else {
        $os = (& uname -s).Trim()
        $machine = (& uname -m).Trim()
        $translated = ""
        # The system's own sysctl, by absolute path: a `sysctl` earlier on PATH is not asked.
        if ($os -eq "Darwin" -and $machine -eq "x86_64") {
            try { $translated = "$(& /usr/sbin/sysctl -n sysctl.proc_translated 2>$null)".Trim() } catch { $translated = "" }
        }
        $t = Get-UnixTarget $os $machine $translated
        $what = "$os $machine"
    }
    if (-not $t) {
        Print-Info "Supported platforms: $SupportedPlatforms"
        Fail "Unsupported platform: $what"
    }
    Print-Success "Detected platform: $t"
    return $t
}

# Invoke-WebRequest does not read file:// URLs; tests serve a fake release from a folder.
function Get-Url([string]$Url, [string]$OutFile) {
    if ($Url.StartsWith("file://")) {
        Copy-Item -LiteralPath ([Uri]$Url).LocalPath -Destination $OutFile
        return
    }
    if (-not $IsWin -or $PSVersionTable.PSVersion.Major -ge 6) {
        Invoke-WebRequest -Uri $Url -OutFile $OutFile -UseBasicParsing -TimeoutSec 300
    }
    else {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -Uri $Url -OutFile $OutFile -UseBasicParsing -TimeoutSec 300
    }
}

# The state folder that `moai install-inspect` names may begin with the Windows verbatim prefix
# (`\\?\C:\Users\me`, or `\\?\UNC\server\share` for a network folder) when the moai that answers is
# an earlier build. The prefix is taken off before the path is used: `\\?\C:\x` becomes `C:\x`
# and `\\?\UNC\server\share` becomes `\\server\share`. Any other path is returned as it is.
function Remove-VerbatimPrefix([string]$Path) {
    if ($Path.StartsWith('\\?\UNC\', [System.StringComparison]::Ordinal)) { return ('\\' + $Path.Substring(8)) }
    if ($Path.StartsWith('\\?\', [System.StringComparison]::Ordinal)) { return $Path.Substring(4) }
    return $Path
}

# The first candidate (newest first) that is a moai-adk-v<version> release for the channel. A
# pre-release is told by the release's own mark; a `-` in the version marks one of the earlier
# scheme only, because a HeadVer version has no suffix. The feed has no mark, so a HeadVer
# pre-release cannot be told there and the newest tag is taken (docs/release-checklist.md).
function Select-Version($Candidates, [string]$Channel) {
    foreach ($c in $Candidates) {
        $tag = [string]$c.tag
        if (-not $tag.StartsWith($TagPrefix) -or $c.draft) { continue }
        $v = $tag.Substring($TagPrefix.Length)
        if (-not (Test-Version $v)) { continue }
        if ($Channel -ne "rc" -and ($c.prerelease -or $v.Contains("-"))) { continue }
        return $v
    }
    return $null
}

# The newest moai-adk-v<version> release. /releases/latest is the Go edition's (Rust final
# releases are published with --latest=false). First the REST list (100 newest, with the draft
# and prerelease fields); when it cannot be read (no network to the API, or the
# unauthenticated limit is spent), the releases feed, which holds only the 10 newest entries.
function Get-LatestVersion([string]$Channel) {
    $v = $null
    $api = Join-Path $script:TmpDir "releases.json"
    try {
        Get-Url $ReleaseApi $api
        $list = Get-Content -LiteralPath $api -Raw | ConvertFrom-Json
        $v = Select-Version ($list | ForEach-Object { @{ tag = $_.tag_name; draft = [bool]$_.draft; prerelease = [bool]$_.prerelease } }) $Channel
    }
    catch { $v = $null }
    if (-not $v) {
        $feed = Join-Path $script:TmpDir "releases.atom"
        try { Get-Url $ReleaseFeed $feed }
        catch {
            Print-Info "You can install a specific version: install.ps1 --version <version>"
            Fail "Could not read the release list from GitHub"
        }
        $text = Get-Content -LiteralPath $feed -Raw
        $tags = [regex]::Matches($text, "/releases/tag/($([regex]::Escape($TagPrefix))[^""/?#<]+)") |
            ForEach-Object { @{ tag = $_.Groups[1].Value; draft = $false; prerelease = $false } }
        $v = Select-Version $tags $Channel
    }
    if ($v) {
        Print-Success "Latest version ($Channel): $v"
        return $v
    }
    if ($Channel -eq "stable") { Print-Info "No stable release yet. For a release candidate: install.ps1 --channel rc" }
    Fail "No $TagPrefix* release found for channel $Channel"
}

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLower()
}

# Copies the release parts the archive carries beside the binary (`skills`, `agents`) into the
# version folder, each under a temporary name renamed into place. A part the folder already has,
# or one the archive does not carry (an older release), is left alone. Returns the parts added.
function Add-ReleaseParts([string]$ArchiveRoot, [string]$Folder) {
    $added = @()
    foreach ($part in @("skills", "agents")) {
        $src = Get-Item -LiteralPath (Join-Path $ArchiveRoot $part) -Force -ErrorAction SilentlyContinue
        if (-not $src -or -not $src.PSIsContainer -or $src.LinkType) { continue }
        if (Get-Item -LiteralPath (Join-Path $Folder $part) -Force -ErrorAction SilentlyContinue) { continue }
        $tmp = Join-Path $Folder ".$part.install-$PID"
        $script:PartTmp = $tmp
        try { Copy-Item -LiteralPath $src.FullName -Destination $tmp -Recurse }
        catch { Fail "Could not copy $part into ${Folder}: $_" }
        Move-Item -LiteralPath $tmp -Destination (Join-Path $Folder $part)
        $script:PartTmp = $null
        $added += "$part"
    }
    return $added
}

# The hosts this machine has: the host's command on PATH, or its folder in HOME.
function Get-Hosts {
    $found = @()
    foreach ($h in @("claude")) {
        if ((Get-Command $h -CommandType Application -ErrorAction SilentlyContinue) -or
            (Test-Path -LiteralPath (Join-Path $env:HOME ".$h") -PathType Container)) { $found += $h }
    }
    return $found
}

# Runs `moai update` with these arguments from the version folder (so the hooks of the project
# the user stands in are not part of the plan). Returns the exit code, the parsed envelope ($null
# for an answer that is not JSON) and the first error line.
function Invoke-Update([string]$Cli, [string]$Folder, [string[]]$UpdateArgs) {
    $err = Join-Path $script:TmpDir "update.err"
    Push-Location -LiteralPath $Folder
    try {
        $raw = (& $Cli update @UpdateArgs 2>$err | Out-String)
        $code = $LASTEXITCODE
    }
    catch { $raw = ""; $code = 1 }
    finally { Pop-Location }
    $parsed = $null
    try { $parsed = $raw | ConvertFrom-Json } catch { $parsed = $null }
    $first = (Get-Content -LiteralPath $err -TotalCount 1 -ErrorAction SilentlyContinue)
    return [pscustomobject]@{ Code = $code; Json = $parsed; Err = "$first" }
}

# A failed `moai update`: the binary stays installed, and the product's own message is shown.
function Write-UpdateFailed($Answer) {
    $msg = ""
    if ($Answer -and $Answer.Json -and $Answer.Json.error) { $msg = [string]$Answer.Json.error.message }
    if (-not $msg -and $Answer) { $msg = $Answer.Err }
    if (-not $msg) { $msg = "moai update did not succeed" }
    Print-Warning "The MoAI skill and agents were not installed: $msg"
    Print-Info "The moai command is installed; try again later with: moai update"
}

# Set when the install leaves something for the person: a file in conflict, a folder the plan
# could not take, a part undone, or a Go edition moai that stays where it is. The closing notice
# is for an install with nothing left to do (SPEC-20261208-star-notice REQ-4).
$script:NoticeHold = $false

# What the last preview says keeps the card ledger from being registered in this HOME, if
# anything (SPEC-20261213-fresh-home-marker REQ-8); Main prints it once, near the end.
$script:HomeNotReady = ""

# A preview or an applied answer that still names a conflict or a folder it could not take.
function Set-NoticeHold($Result) {
    $text = ($Result | ConvertTo-Json -Depth 30 -Compress)
    if ($text -match '"action":"conflict"' -or $text -match '"status":"conflict"' -or $text -match '"preflight":"blocked"') { $script:NoticeHold = $true }
}

# A blocked host is not "up to date" (SPEC-20261213-install-blocked-second-branch REQ-3, REQ-4):
# when the preview names one, this names what is blocked, why, and the exact command that
# finishes it, never a success line, and returns $true; otherwise it prints nothing and
# returns $false.
function Write-BlockedHost([string]$Cli, $Result) {
    $text = ($Result | ConvertTo-Json -Depth 30 -Compress)
    if ($text -notmatch '"preflight":"blocked"') { return $false }
    Print-Error "Your MoAI skill folder belongs to an earlier (Go-era) installation; moai update left that host blocked and wrote nothing there."
    if ($text -match '"blocked_reason":"([^"]*)"') { Write-Host "  reason: $($Matches[1])" }
    $token = ""
    if ($text -match '"apply_flag":"--confirm-backup-replace ([^"]*)"') { $token = $Matches[1] }
    $digest = [string]$Result.plan_digest
    if ($token -and $digest -match '^sha256:[0-9a-f]{64}$') {
        Print-Info "To finish this host yourself, run:"
        Write-Host "  & `"$Cli`" update --confirm $digest --confirm-backup-replace $token"
        Write-Host "  (the old folder moves to a dated backup under ~/.moai/backups first; nothing is deleted)"
    }
    return $true
}

# Installs the skill and the agents into the hosts found, through the product's preview and
# confirmed apply. Returns $true when they are installed and up to date.
function Install-Skill([string]$Cli, [string]$Folder, $Hosts, [bool]$Yes) {
    Write-Host ""
    if (-not $Hosts) {
        Print-Warning "No Claude Code found (no claude command, no ~/.claude)."
        Print-Info "Install it, then install the MoAI skill and agents with: moai update"
        return $false
    }
    Print-Info "Previewing the MoAI skill and agents for your hosts (writes nothing):"
    $preview = Invoke-Update $Cli $Folder @("--json")
    if ($preview.Code -ne 0 -or -not $preview.Json -or $preview.Json.ok -ne $true) { Write-UpdateFailed $preview; return $false }
    $result = $preview.Json.result
    Set-NoticeHold $result
    $script:HomeNotReady = [string]$result.home_not_ready
    # The preview's home clean-up step (SPEC-20261207-v3-stop-and-update-aside REQ-14): a Go
    # generation home state folder is moved to a dated backup by `--confirm-home <token>`, and
    # `moai update` writes nothing else until that is done.
    $homeToken = ""
    $homeBackup = ""
    if ($result.home -and "$($result.home.apply_flag)" -match '^--confirm-home (\S+)$') {
        $homeToken = $Matches[1]
        $homeBackup = [string]$result.home.backup_root
    }
    if ($result.nothing_to_apply -eq $true -and -not $homeToken) {
        if (Write-BlockedHost $Cli $result) { return $false }
        Print-Success "The MoAI skill and agents are already installed and up to date"
        return $true
    }
    $digest = [string]$result.plan_digest
    if ($digest -notmatch '^sha256:[0-9a-f]{64}$' -and -not $homeToken) {
        Write-UpdateFailed ([pscustomobject]@{ Json = $null; Err = "the preview named no plan to confirm" })
        return $false
    }
    foreach ($h in @($result.plan.hosts)) { if ($h.projection_root) { Write-Host "  skill:  $($h.projection_root)" } }
    foreach ($h in @($result.agents.hosts)) { if ($h.dir) { Write-Host "  agents: $($h.dir)" } }
    Write-Host "  and MoAI's sections in those hosts' settings files (moai update lists every file)"
    if ($homeToken) {
        Print-Warning "Your home state folder still holds files of the Go edition; moai update writes nothing else until they are moved."
        $where = if ($homeBackup) { $homeBackup } else { "a dated backup folder" }
        Write-Host "  home:   the Go files move to $where (nothing is deleted)"
    }
    $byHand = {
        if ($homeToken) {
            Print-Info "To do it yourself, run these two commands, one after the other:"
            Write-Host "  moai update --confirm-home $homeToken"
            Write-Host "  moai update"
        }
    }
    if ($Yes) { Print-Info "--yes: installing them" }
    elseif (-not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected) {
        $ask = if ($homeToken) { "Move the Go home files aside and install them now? [y/N]" } else { "Install them now? [y/N]" }
        $answer = Read-Answer $ask
        if ("$answer".Trim() -notin "y", "yes") {
            Print-Info "Nothing was written to your home folder. Install them later with: moai update"
            & $byHand
            return $false
        }
    }
    else {
        Print-Info "Nothing was written to your home folder (no terminal to ask at). Install them with: moai update (or run this installer with --yes)"
        & $byHand
        return $false
    }
    if ($homeToken) {
        $cleaned = Invoke-Update $Cli $Folder @("--confirm-home", $homeToken, "--json")
        if ($cleaned.Code -ne 0 -or -not $cleaned.Json -or $cleaned.Json.ok -ne $true) {
            Write-UpdateFailed $cleaned
            Print-Info "Nothing else was changed. Run these two commands, one after the other:"
            Write-Host "  moai update --confirm-home $homeToken"
            Write-Host "  moai update"
            return $false
        }
        Print-Success "Moved the Go files in your home state folder to $(if ($homeBackup) { $homeBackup } else { 'the backup folder' })"
        $preview = Invoke-Update $Cli $Folder @("--json")
        if ($preview.Code -ne 0 -or -not $preview.Json -or $preview.Json.ok -ne $true) { Write-UpdateFailed $preview; return $false }
        Set-NoticeHold $preview.Json.result
        $script:HomeNotReady = [string]$preview.Json.result.home_not_ready
        if ($preview.Json.result.nothing_to_apply -eq $true) {
            if (Write-BlockedHost $Cli $preview.Json.result) { return $false }
            Print-Success "The MoAI skill and agents are already installed and up to date"
            return $true
        }
        $digest = [string]$preview.Json.result.plan_digest
        if ($digest -notmatch '^sha256:[0-9a-f]{64}$') {
            Write-UpdateFailed ([pscustomobject]@{ Json = $null; Err = "the preview after the home clean-up named no plan to confirm" })
            Print-Info "The home clean-up is done; install them with: moai update"
            return $false
        }
    }
    $applied = Invoke-Update $Cli $Folder @("--confirm", $digest, "--json")
    if ($applied.Code -ne 0 -or -not $applied.Json -or $applied.Json.ok -ne $true -or $applied.Json.result.applied -ne $true) {
        Write-UpdateFailed $applied
        return $false
    }
    Print-Success "Installed the MoAI skill and agents"
    Set-NoticeHold $applied.Json.result
    # The run record has the last word: anything but a complete run leaves a part undone.
    $record = $applied.Json.result.run
    if ($record -and "$($record.status)" -ne "complete") { $script:NoticeHold = $true }
    return $true
}

# Whether a file can be created in $Dir: a file of a name no one has is made and removed again.
function Test-Writable([string]$Dir) {
    $probe = Join-Path $Dir (".moai-write-check-" + [System.Guid]::NewGuid().ToString("N"))
    try {
        [System.IO.File]::WriteAllText($probe, "")
        Remove-Item -LiteralPath $probe -Force
        return $true
    }
    catch { return $false }
}

# The Go edition's moai first on PATH (SPEC-20261207-install-go-aside): shown, asked about once,
# and, on a yes, renamed to moai.v3-backup-<UTC> in its own folder: never deleted, its bytes
# never changed. A no, no terminal to ask at without --yes, a folder the person cannot write to
# and a backup name already taken change nothing and print the exact Move-Item command. This
# script never raises its rights. Returns $true when the caller must print the PATH hint (the
# installed moai is not the first on PATH), and runs $RelinkCommands after a move, since the Go
# moai may have sat in the folder the new command is linked into. Windows results are not verified from a Mac (the same text runs under pwsh there).
# The processes whose program is the Go moai file (a link is followed to the file), without this
# process and its parents. Ids is the list and Listed is false when the processes could not be
# read. Windows has no polite stop signal, so this installer only names them (it ends nothing).
function Get-GoProcesses([string]$GoPath, $Item) {
    $result = @{ Ids = @(); Listed = $true }
    try {
        $real = $GoPath
        if ($Item.LinkType) {
            try { $target = $Item.ResolveLinkTarget($true); if ($target) { $real = $target.FullName } } catch { }
        }
        $skip = @($PID)
        try {
            $me = Get-Process -Id $PID -ErrorAction Stop
            while ($me.Parent) { $skip += $me.Parent.Id; $me = $me.Parent }
        }
        catch { }
        $ids = @()
        foreach ($proc in (Get-Process -ErrorAction Stop)) {
            $procPath = $null
            try { $procPath = $proc.Path } catch { }
            if ($procPath -and [string]::Equals($procPath, $real, [System.StringComparison]::OrdinalIgnoreCase) -and ($skip -notcontains $proc.Id)) {
                $ids += $proc.Id
            }
        }
        $result.Ids = $ids
    }
    catch { $result.Listed = $false }
    return $result
}

function Invoke-GoAside([string]$GoPath, [string]$Cli, [string]$LinkDir, [bool]$Yes, [scriptblock]$RelinkCommands) {
    Write-Host ""
    $item = $null
    if ($GoPath -and [System.IO.Path]::IsPathRooted($GoPath) -and -not $GoPath.Contains("'") -and $GoPath -notmatch "[\r\n]") {
        $item = Get-Item -LiteralPath $GoPath -Force -ErrorAction SilentlyContinue
    }
    $here = Get-Command moai -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $item -or -not $here -or -not [string]::Equals([string]$here.Source, $GoPath, [System.StringComparison]::OrdinalIgnoreCase)) {
        Print-Warning "The moai first on your PATH is the Go edition; it was not changed."
        Print-Info "Preview what moving to the Rust edition changes (writes nothing):"
        Write-Host "  $Cli update"
        $script:NoticeHold = $true
        return $false
    }
    $dir = Split-Path -Parent $GoPath
    $stamp = (Get-Date).ToUniversalTime().ToString("yyyyMMdd'T'HHmmss'Z'")
    $base = Join-Path $dir "moai.v3-backup-$stamp"
    $backup = "$base$Exe"
    $firstName = $backup
    $n = 2
    while (Test-Path -LiteralPath $backup) { $backup = "$base-$n$Exe"; $n++ }
    Print-Warning "The moai first on your PATH is the Go edition (v3):"
    Write-Host "  $GoPath"
    if ($item.LinkType) { Write-Host "  a link to: $($item.Target)" }
    $consent = $false
    $running = $null
    $sep = [System.IO.Path]::PathSeparator
    if (-not (Test-Writable $dir)) {
        Print-Warning "$dir is not writable by you, so it cannot be moved from here."
    }
    elseif ($backup -ne $firstName) {
        Print-Warning "$firstName already exists; it is never overwritten."
    }
    else {
        $running = Get-GoProcesses $GoPath $item
        if (-not $running.Listed) {
            Print-Warning "This installer could not list the processes that run it (the move itself does not need that)."
        }
        elseif ($running.Ids.Count -gt 0) {
            $pidText = ($running.Ids | ForEach-Object { "pid $_" }) -join ", "
            Print-Warning "It is running now: $pidText. This installer ends no process on Windows; renaming a running file works, and they go on running from the moved file."
        }
        Print-Info "Move it aside so the moai you just installed is found instead? It is only renamed in its own folder, never deleted:"
        Write-Host "  $GoPath -> $backup"
        if (-not ("$sep$env:PATH$sep".Contains("$sep$LinkDir$sep"))) {
            Print-Warning "$LinkDir is not on your PATH: after the move, moai is not found until you add it (the line is shown below)."
        }
        if ($Yes) { $consent = $true; Print-Info "--yes: moving it aside" }
        elseif (-not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected) {
            $answer = Read-Answer "Move it aside now? [y/N]"
            if ("$answer".Trim() -in "y", "yes") { $consent = $true }
        }
        else { Print-Info "No terminal to ask at, so nothing was moved (run this installer with --yes to move it)." }
    }
    if ($running -and $running.Ids.Count -gt 0) {
        Print-Info "To end them yourself (Stop-Process ends a process at once; Windows has no polite stop):"
        Write-Host "  Stop-Process -Id $($running.Ids -join ',')"
    }
    $moved = $false
    if ($consent) {
        try {
            Move-Item -LiteralPath $GoPath -Destination $backup -ErrorAction Stop
            $moved = $true
            Print-Success "Moved aside, nothing was deleted: $GoPath -> $backup"
            Print-Info "To undo it:"
            Write-Host "  Move-Item -LiteralPath '$backup' -Destination '$GoPath'"
        }
        catch { Print-Warning "Could not move it: $($_.Exception.Message)" }
    }
    $shown = $false
    if ($moved) {
        $null = & $RelinkCommands
        $first = Get-Command moai -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        $mine = Join-Path $LinkDir "moai$Exe"
        if ($first -and [string]::Equals([string]$first.Source, $mine, [System.StringComparison]::OrdinalIgnoreCase)) {
            Print-Success "The moai first on your PATH is now the one just installed: $($first.Source)"
        }
        else { $shown = $true }
    }
    else {
        Print-Info "The Go edition's moai was not changed. To move it aside yourself:"
        Write-Host "  Move-Item -LiteralPath '$GoPath' -Destination '$backup'"
        if (-not (Test-Writable $dir)) { Print-Info "Run it as a user who can write to $dir." }
        $shown = $true
        $script:NoticeHold = $true
    }
    Print-Info "Preview what moving to the Rust edition changes (writes nothing):"
    Write-Host "  $Cli update"
    return $shown
}

# Names the moai the PATH actually runs when it is not the binary this install linked
# (SPEC-20261217-install-update-cleanup REQ-5): the link this script maintains and the command the shell finds can
# differ (an earlier dev-build install kept first on PATH, say). Read only: nothing on
# the PATH is moved or edited.
function Warn-PathFirstMoai([string]$Cli, [string]$Link) {
    $first = Get-Command moai -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $first) {
        Write-Host ""
        Print-Warning "Nothing on your PATH provides a moai command; this install linked $Link"
        return
    }
    $resolved = $first.Source
    for ($i = 0; $i -lt 20 -and $resolved; $i++) {
        $item = Get-Item -LiteralPath $resolved -Force -ErrorAction SilentlyContinue
        if (-not $item -or "$($item.LinkType)" -ne 'SymbolicLink') { break }
        $t = $item.Target
        if ($t -is [array]) { $t = $t[0] }
        if (-not $t) { break }
        if (-not [System.IO.Path]::IsPathRooted($t)) { $t = Join-Path (Split-Path -Parent $resolved) $t }
        $resolved = $t
    }
    if ($resolved -and ($resolved -ne $Cli)) {
        Write-Host ""
        Print-Warning "The moai your PATH runs is $($first.Source) (it leads to $resolved), not the one this install linked ($Link -> $Cli); the old version keeps running until your PATH finds the link first"
    }
}

function Main {
    param($Arguments)

    $Version = ""
    $InstallDir = $env:MOAI_INSTALL_DIR
    $Channel = "stable"
    $Language = ""
    $Yes = $false
    for ($i = 0; $i -lt $Arguments.Count; $i++) {
        $arg = $Arguments[$i]
        if ($arg -in "--version", "-version") {
            if ($i + 1 -ge $Arguments.Count) { Fail "--version needs a value" }
            $given = [string]$Arguments[++$i]
            # `v4.2650.0` and the tag `moai-adk-v4.2650.0` name the same version.
            $Version = $given
            if ($Version.StartsWith($TagPrefix)) { $Version = $Version.Substring($TagPrefix.Length) }
            if ($Version.StartsWith("v")) { $Version = $Version.Substring(1) }
            if (-not (Test-Version $Version)) { Fail "Not a version: '$given'" }
        }
        elseif ($arg -in "--install-dir", "-install-dir") {
            if ($i + 1 -ge $Arguments.Count) { Fail "--install-dir needs a value" }
            $InstallDir = [string]$Arguments[++$i]
        }
        elseif ($arg -in "--channel", "-channel") {
            if ($i + 1 -ge $Arguments.Count) { Fail "--channel needs a value" }
            $Channel = [string]$Arguments[++$i]
            if ($Channel -notin "stable", "rc") { Fail "Unknown channel: $Channel (stable or rc)" }
        }
        elseif ($arg -in "--language", "-language") {
            if ($i + 1 -ge $Arguments.Count) { Fail "--language needs a value" }
            $given = [string]$Arguments[++$i]
            if (-not (Test-Language $given)) { Fail "Not a language code: '$given' (for example en, ko, ja, zh)" }
            $Language = $given
        }
        elseif ($arg -in "--yes", "-yes") { $Yes = $true }
        elseif ($arg -in "-h", "--help", "-help") {
            Show-Usage
            exit 0
        }
        else {
            Print-Error "Unknown option: $arg"
            Write-Host "Use --help for usage information"
            exit 1
        }
    }

    # Releases are read over https only (file:// for the tests): the checksum comes from the
    # same place as the archive, so a plain-http source would make the check meaningless.
    foreach ($url in @($ReleaseBase, $ReleaseFeed, $ReleaseApi)) {
        if (-not ($url.StartsWith("https://") -or $url.StartsWith("file://"))) {
            Fail "Release sources must be https:// (or file://): $url"
        }
    }

    Write-Host ""
    Write-Host "MoAI-ADK installer (Rust edition)"
    Write-Host ""
    # The language of the conversation, settled before anything is downloaded or written:
    # --language, else MOAI_LANGUAGE, else the menu at a terminal, else the locale, else en.
    if (-not $Language -and $env:MOAI_LANGUAGE) {
        if (-not (Test-Language $env:MOAI_LANGUAGE)) { Fail "Not a language code: '$($env:MOAI_LANGUAGE)' (for example en, ko, ja, zh)" }
        $Language = $env:MOAI_LANGUAGE
    }
    if (-not $Language) {
        $Language = Get-LocaleLanguage
        if (-not $Language) { $Language = "en" }
        if (-not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected) { $Language = Read-LanguageChoice $Language }
    }
    $target = Get-Target
    $script:TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) "moai-install-$([System.Guid]::NewGuid().ToString())"
    New-Item -ItemType Directory -Path $script:TmpDir -Force | Out-Null

    if (-not $Version) { $Version = Get-LatestVersion $Channel }
    else { Print-Info "Installing version: $Version" }

    # Download and verify: nothing outside the temporary folder is written before this passes.
    $ext = if ($IsWin) { "zip" } else { "tar.xz" }
    $asset = "moai-$target.$ext"
    $url = "$ReleaseBase/$TagPrefix$Version/$asset"
    $archive = Join-Path $script:TmpDir $asset
    Print-Info "Downloading from: $url"
    try { Get-Url $url $archive } catch { Fail "Download failed: $_" }
    try { Get-Url "$url.sha256" "$archive.sha256" }
    catch { Fail "Could not download the checksum $asset.sha256: nothing is installed without it" }
    $expected = ((Get-Content -LiteralPath "$archive.sha256" -TotalCount 1) -split '\s+')[0].ToLower()
    if ($expected -notmatch '^[0-9a-f]{64}$') { Fail "The checksum file is not a SHA-256 digest: nothing is installed" }
    $actual = Get-Sha256 $archive
    if ($expected -ne $actual) {
        Print-Error "Expected: $expected"
        Print-Error "Actual:   $actual"
        Fail "Checksum mismatch!"
    }
    Print-Success "Checksum verified"

    $x = Join-Path $script:TmpDir "x"
    New-Item -ItemType Directory -Path $x | Out-Null
    try {
        if ($IsWin) { Expand-Archive -LiteralPath $archive -DestinationPath $x -Force }
        else { & tar -xJf $archive -C $x; if ($LASTEXITCODE -ne 0) { throw "tar exit $LASTEXITCODE" } }
    }
    catch { Fail "Failed to extract the archive: $_" }
    # The archive's `moai` is the binary; an archive that holds only the earlier `moai-cli` is
    # placed under the name `moai`. Nothing is written outside the temporary folder before this.
    $newBin = Get-ChildItem -LiteralPath $x -Recurse -Depth 1 -File -Filter "moai$Exe" | Select-Object -First 1
    if (-not $newBin) {
        $newBin = Get-ChildItem -LiteralPath $x -Recurse -Depth 1 -File -Filter "moai-cli$Exe" | Select-Object -First 1
    }
    if (-not $newBin) { Fail "The archive holds neither moai$Exe nor moai-cli${Exe}: nothing is installed" }
    $newBin = $newBin.FullName
    if (-not $IsWin) { & chmod 755 $newBin }

    # Ask the downloaded binary where its state lives and what `moai` on PATH is (read only).
    # moai reads HOME; Windows often has only USERPROFILE. The failure output is captured, not
    # discarded (SPEC-20261217-linux-glibc-baseline REQ-7): when the binary cannot run, the
    # loader's or kernel's own lines are shown beside the message.
    if (-not $env:HOME -and $env:USERPROFILE) { $env:HOME = $env:USERPROFILE }
    $inspectErr = Join-Path ([System.IO.Path]::GetTempPath()) ("moai-inspect-" + [guid]::NewGuid().ToString("N") + ".err")
    try {
        $inspect = (& $newBin install-inspect 2>$inspectErr | Out-String) | ConvertFrom-Json
    }
    catch {
        $detail = if (Test-Path -LiteralPath $inspectErr) { ((Get-Content -LiteralPath $inspectErr -TotalCount 5) -join "`n") } else { "" }
        if ($detail) {
            Fail ("The downloaded moai does not run on this machine:`n" + $detail)
        }
        Fail "The downloaded moai does not run on this machine"
    }
    finally {
        if (Test-Path -LiteralPath $inspectErr) { Remove-Item -LiteralPath $inspectErr -ErrorAction SilentlyContinue }
    }
    $stateHome = Remove-VerbatimPrefix ([string]$inspect.result.home_state_root)
    if (-not $stateHome -or -not [System.IO.Path]::IsPathRooted($stateHome)) {
        Fail "The downloaded moai did not name an absolute state folder: nothing is installed"
    }
    $goOnPath = ("$($inspect.result.path_first_moai.generation)" -eq "go")
    # The path comes from that same object, so another candidate being Go never names the file to
    # move (SPEC-20261207-install-go-aside).
    $goPath = if ($goOnPath) { [string]$inspect.result.path_first_moai.path } else { "" }

    # Place: a new version folder is staged beside its final name and renamed into place; an
    # existing one is kept when it holds these bytes and refused otherwise.
    $versions = Join-Path $stateHome "versions"
    $dest = Join-Path $versions $Version
    $destMoai = Join-Path (Join-Path $dest "bin") "moai$Exe"
    if (Test-Path -LiteralPath $dest) {
        if ((Test-Path -LiteralPath $destMoai -PathType Leaf) -and ((Get-Sha256 $destMoai) -eq (Get-Sha256 $newBin))) {
            Print-Success "$Version is already installed: $dest"
            # A folder an earlier installer placed holds bin only: add what this archive carries.
            $added = @(Add-ReleaseParts (Split-Path -Parent $newBin) $dest)
            if ($added.Count -gt 0) { Print-Success "Added to ${dest}: $($added -join ', ')" }
        }
        else {
            Print-Error "$dest already exists with different contents; it is left as it is."
            Fail "Remove or rename that folder yourself if you want this download in its place"
        }
    }
    else {
        New-Item -ItemType Directory -Path $versions -Force | Out-Null
        $script:StageDir = Join-Path $versions ".install-$Version.$([System.Guid]::NewGuid().ToString('N'))"
        $stageBin = Join-Path $script:StageDir "bin"
        New-Item -ItemType Directory -Path $stageBin -Force | Out-Null
        Copy-Item -LiteralPath $newBin -Destination (Join-Path $stageBin "moai$Exe")
        if (-not $IsWin) { & chmod 755 (Join-Path $stageBin "moai$Exe") }
        $added = @(Add-ReleaseParts (Split-Path -Parent $newBin) $script:StageDir)
        Move-Item -LiteralPath $script:StageDir -Destination $dest
        $script:StageDir = $null
        Print-Success "Installed to: $(Join-Path $dest 'bin')"
        if ($added.Count -gt 0) { Print-Success "With the release parts: $($added -join ', ')" }
    }

    # The commands: links (copies on Windows, where a symbolic link needs extra rights) in the
    # link folder. A file there that this installer did not make is left as it is.
    $linkDir = if ($InstallDir) { $InstallDir } else { Join-Path $stateHome "path" }
    New-Item -ItemType Directory -Path $linkDir -Force | Out-Null
    $versionsPrefix = (Join-Path $stateHome "versions") + [System.IO.Path]::DirectorySeparatorChar
    # The command `moai` only; a `moai-cli` an earlier install left is never touched. It is a
    # block of its own so that it can run again after a Go `moai` was moved out of this folder.
    $linkCommands = {
        foreach ($name in @("moai$Exe")) {
            $link = Join-Path $linkDir $name
            $src = Join-Path (Join-Path $dest "bin") $name
            $item = Get-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue
            $tmp = Join-Path $linkDir ".$name.install-$PID"
            if ($IsWin) {
                if ($item) {
                    $have = Get-Sha256 $link
                    if ($have -eq (Get-Sha256 $src)) { continue }
                    # A copy of a version this installer placed is its own and is replaced on an
                    # upgrade; any other file is someone else's.
                    $owned = Get-ChildItem -LiteralPath (Join-Path $stateHome "versions") -Directory -ErrorAction SilentlyContinue |
                        Where-Object { $f = Join-Path (Join-Path $_.FullName "bin") $name; (Test-Path -LiteralPath $f) -and ((Get-Sha256 $f) -eq $have) }
                    if (-not $owned) { Print-Warning "$link is not a copy this installer placed; left as it is"; continue }
                }
                Copy-Item -LiteralPath $src -Destination $tmp
                Move-Item -LiteralPath $tmp -Destination $link -Force
                Print-Success "Copied: $link"
                continue
            }
            if ($item -and -not $item.LinkType) { Print-Warning "$link is not a link made by this installer; left as it is"; continue }
            if ($item) {
                $current = "$($item.Target)"
                if ($current -eq $src) { continue }
                # Only a link into a version folder this installer placed is replaced; a link to the
                # Go edition's moai, say, is someone else's.
                if (-not $current.StartsWith($versionsPrefix)) {
                    Print-Warning "$link points to $current, not a version this installer placed; left as it is"
                    continue
                }
            }
            # Made under a temporary name and renamed over the old link, so moai never goes missing.
            New-Item -ItemType SymbolicLink -Path $tmp -Target $src | Out-Null
            Move-Item -LiteralPath $tmp -Destination $link -Force
            Print-Success "Linked: $link -> $src"
        }
    }
    & $linkCommands

    # The earlier command folder, `<state home>\bin` (SPEC-20261214-install-old-bin-link): an
    # earlier install put the command there and users keep it first on PATH, so a link (a copy
    # on Windows) to an older version hides the one just installed. Only a link into a version
    # folder, or a copy of a `bin\moai` of one, is moved; any other file is the user's and stays,
    # and nothing is created when the name is absent.
    $earlierBin = Join-Path $stateHome "bin"
    $earlierKept = $false
    foreach ($name in @("moai$Exe")) {
        $earlier = Join-Path $earlierBin $name
        $src = Join-Path (Join-Path $dest "bin") $name
        $item = Get-Item -LiteralPath $earlier -Force -ErrorAction SilentlyContinue
        if (-not $item) { continue }
        $tmp = Join-Path $earlierBin ".$name.install-$PID"
        if ($IsWin) {
            $have = Get-Sha256 $earlier
            if ($have -eq (Get-Sha256 $src)) { continue }
            $owned = Get-ChildItem -LiteralPath (Join-Path $stateHome "versions") -Directory -ErrorAction SilentlyContinue |
                Where-Object { $f = Join-Path (Join-Path $_.FullName "bin") $name; (Test-Path -LiteralPath $f) -and ((Get-Sha256 $f) -eq $have) }
            if (-not $owned) { Print-Warning "$earlier is not a copy this installer placed; left as it is"; $earlierKept = $true; continue }
        }
        else {
            if (-not $item.LinkType) { Print-Warning "$earlier is not a link made by this installer; left as it is"; $earlierKept = $true; continue }
            $current = "$($item.Target)"
            if ($current -eq $src) { continue }
            if (-not $current.StartsWith($versionsPrefix)) {
                Print-Warning "$earlier points to $current, not a version this installer placed; left as it is"
                $earlierKept = $true
                continue
            }
        }
        # Made under a temporary name and renamed over the old one, so moai never goes missing.
        try {
            if ($IsWin) { Copy-Item -LiteralPath $src -Destination $tmp }
            else { New-Item -ItemType SymbolicLink -Path $tmp -Target $src | Out-Null }
            Move-Item -LiteralPath $tmp -Destination $earlier -Force
            Print-Success "Linked: $earlier -> $src"
        }
        catch {
            Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
            Print-Warning "Could not update the earlier command folder entry $earlier; it was not changed. To make it yourself:"
            if ($IsWin) { Write-Host "  Copy-Item -LiteralPath '$src' -Destination '$earlier' -Force" }
            else { Write-Host "  ln -sf -- '$src' '$earlier'" }
        }
    }

    # Record the language once, with the installed moai. It passes the record-once mode
    # (--if-absent), so a value that is already recorded is never overwritten: only an explicit
    # `moai language-set --home <code>` replaces it. A moai that has no language-set (an
    # older pinned version) or refuses the code costs a warning, not the install.
    $cli = Join-Path (Join-Path $dest "bin") "moai$Exe"
    $recorded = $null
    try {
        $answer = (& $cli language-set --home --if-absent $Language 2>$null | Out-String)
        if ($LASTEXITCODE -eq 0) { $recorded = $answer | ConvertFrom-Json }
    }
    catch { $recorded = $null }
    if (-not $recorded) {
        Print-Warning "Could not record the conversation language ($Language): this moai has no language-set or does not accept the code. The install is complete."
    }
    elseif ($recorded.result.written -eq $true) { Print-Success "Conversation language recorded: $Language" }
    elseif ("$($recorded.result.reason)" -eq "exists") { Print-Info "A conversation language is already recorded; left as it is" }
    elseif ("$($recorded.result.reason)" -eq "no_home_state") { Print-Info "No MoAI state folder in your home yet; the conversation language was not recorded" }
    else { Print-Warning "The conversation language answer was not understood; it may not be recorded." }

    $hosts = @(Get-Hosts)
    $skillReady = Install-Skill $cli $dest $hosts $Yes

    Remove-Temp
    Write-Host (& $cli --version | Out-String).Trim()
    $needPathHint = $false
    if ($goOnPath) { $needPathHint = [bool](Invoke-GoAside $goPath $cli $linkDir $Yes $linkCommands) }
    else { Warn-PathFirstMoai $cli (Join-Path $linkDir "moai$Exe") }
    $sep = [System.IO.Path]::PathSeparator
    $linkDirOnPath = "$sep$env:PATH$sep".Contains("$sep$linkDir$sep")
    # An earlier command folder entry that was left as it is makes another moai the first one.
    if ($earlierKept -and $linkDirOnPath) {
        $firstMoai = Get-Command moai -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($firstMoai -and ($firstMoai.Source -ne (Join-Path $linkDir "moai$Exe"))) { $needPathHint = $true }
    }
    if ($needPathHint -or -not $linkDirOnPath) {
        Write-Host ""
        if ($linkDirOnPath) { Print-Info "$linkDir is on your PATH but another moai comes first. Put it first (this installer does not edit PATH):" }
        else { Print-Info "$linkDir is not on your PATH. Add it (this installer does not edit PATH):" }
        if ($IsWin) { Write-Host "  [Environment]::SetEnvironmentVariable('Path', '$linkDir;' + [Environment]::GetEnvironmentVariable('Path', 'User'), 'User')" }
        else { Write-Host "  export PATH=""$linkDir`:`$PATH""" }
    }
    Write-Host ""
    Print-Success "Installation complete!"
    Write-Host ""
    Print-Info "Next steps:"
    $n = 1
    if (-not $skillReady) {
        Write-Host "  $n. Install the MoAI skill and agents (shows what it writes, then asks): moai update"
        $n++
    }
    Write-Host "  $n. Make a project folder and enter it: New-Item -ItemType Directory my-project; Set-Location my-project"
    $n++
    Write-Host "  $n. Start a session there, then set the project up inside it:"
    $entries = if ($hosts.Count -gt 0) { $hosts } else { @("claude") }
    foreach ($h in $entries) {
        switch ($h) {
            "claude" { Write-Host "     Claude Code: moai cc (or moai glm; -l leader, -a agent), then /moai project" }
        }
    }
    Write-Host ""
    if ($script:HomeNotReady) {
        Print-Warning $script:HomeNotReady
        Write-Host ""
    }
    Ask-Participation $cli $Language $Yes
    # The notice only for a finished install with nothing left to do at a terminal: the skill and
    # agents are installed or up to date and the output is not redirected (REQ-2, REQ-4, REQ-5).
    if ($skillReady -and -not $script:NoticeHold -and -not [Console]::IsOutputRedirected) { Write-StarNotice $Language }
    else { Print-Info "Documentation: $RepoUrl" }
}

# The improvement participation question in the language this run settled: the same sentences
# `moai update` asks (SPEC-20261208-improvement-participation REQ-1). The words are built from
# character codes so that this file stays ASCII.
function Get-ParticipationQuestion([string]$Code) {
    switch ($Code) {
        "ko" {
            $lines = @(
                (-join @([char]0xC0AC, [char]0xC6A9, [char]0xC790, ' ', [char]0xAC1C, [char]0xC120, ' ', [char]0xCC38, [char]0xC5EC, [char]0xC5D0, ' ', [char]0xB3D9, [char]0xC758, [char]0xD560, [char]0xAE4C, [char]0xC694, '?')),
                (-join @('moai ', [char]0xC548, [char]0xC5D0, [char]0xC11C, ' ', [char]0xC624, [char]0xB958, [char]0xAC00, ' ', [char]0xB098, [char]0xBA74, ' ', [char]0xAC00, [char]0xB9B0, ' ', [char]0xC774, [char]0xC288, ' ', [char]0xCD08, [char]0xC548, [char]0xC744, ' ', [char]0xBCF4, [char]0xC5EC, ' ', [char]0xB4DC, [char]0xB9AC, [char]0xACE0, ', ', [char]0xBCF4, [char]0xB0BC, [char]0xC9C0, ' ', [char]0xADF8, [char]0xB54C, [char]0xB9C8, [char]0xB2E4, ' ', [char]0xB2E4, [char]0xC2DC, ' ', [char]0xBB3C, [char]0xC5B4, [char]0xC694, '.')),
                (-join @([char]0xC9C0, [char]0xAE08, [char]0xC740, ' ', [char]0xC544, [char]0xBB34, [char]0xAC83, [char]0xB3C4, ' ', [char]0xBCF4, [char]0xB0B4, [char]0xC9C0, ' ', [char]0xC54A, [char]0xACE0, ', `moai participation off`', [char]0xB85C, ' ', [char]0xC5B8, [char]0xC81C, [char]0xB4E0, ' ', [char]0xB04C, ' ', [char]0xC218, ' ', [char]0xC788, [char]0xC5B4, [char]0xC694, '. [Y/n]'))
            )
        }
        "ja" {
            $lines = @(
                (-join @([char]0x30E6, [char]0x30FC, [char]0x30B6, [char]0x30FC, [char]0x6539, [char]0x5584, [char]0x30D7, [char]0x30ED, [char]0x30B0, [char]0x30E9, [char]0x30E0, [char]0x306B, [char]0x53C2, [char]0x52A0, [char]0x3057, [char]0x307E, [char]0x3059, [char]0x304B, [char]0xFF1F)),
                (-join @('moai ', [char]0x306E, [char]0x5185, [char]0x90E8, [char]0x3067, [char]0x30A8, [char]0x30E9, [char]0x30FC, [char]0x304C, [char]0x8D77, [char]0x304D, [char]0x308B, [char]0x3068, [char]0x3001, [char]0x4F0F, [char]0x305B, [char]0x5B57, [char]0x306B, [char]0x3057, [char]0x305F, ' Issue ', [char]0x306E, [char]0x4E0B, [char]0x66F8, [char]0x304D, [char]0x3092, [char]0x8868, [char]0x793A, [char]0x3057, [char]0x3001, [char]0x9001, [char]0x308B, [char]0x304B, [char]0x3069, [char]0x3046, [char]0x304B, [char]0x3092, [char]0x305D, [char]0x306E, [char]0x90FD, [char]0x5EA6, [char]0x305F, [char]0x305A, [char]0x306D, [char]0x307E, [char]0x3059, [char]0x3002)),
                (-join @([char]0x4ECA, [char]0x306F, [char]0x4F55, [char]0x3082, [char]0x9001, [char]0x4FE1, [char]0x3057, [char]0x307E, [char]0x305B, [char]0x3093, [char]0x3002, '`moai participation off` ', [char]0x3067, [char]0x3044, [char]0x3064, [char]0x3067, [char]0x3082, [char]0x3084, [char]0x3081, [char]0x3089, [char]0x308C, [char]0x307E, [char]0x3059, [char]0x3002, ' [Y/n]'))
            )
        }
        "zh" {
            $lines = @(
                (-join @([char]0x662F, [char]0x5426, [char]0x53C2, [char]0x4E0E, [char]0x7528, [char]0x6237, [char]0x6539, [char]0x8FDB, [char]0x8BA1, [char]0x5212, [char]0xFF1F)),
                (-join @([char]0x5F53, ' moai ', [char]0x5185, [char]0x90E8, [char]0x51FA, [char]0x9519, [char]0x65F6, [char]0xFF0C, [char]0x4F1A, [char]0x663E, [char]0x793A, [char]0x9690, [char]0x53BB, [char]0x654F, [char]0x611F, [char]0x5185, [char]0x5BB9, [char]0x7684, ' Issue ', [char]0x8349, [char]0x7A3F, [char]0xFF0C, [char]0x5E76, [char]0x4E14, [char]0x6BCF, [char]0x6B21, [char]0x53D1, [char]0x9001, [char]0x524D, [char]0x90FD, [char]0x4F1A, [char]0x518D, [char]0x95EE, [char]0x60A8, [char]0x3002)),
                (-join @([char]0x73B0, [char]0x5728, [char]0x4E0D, [char]0x4F1A, [char]0x53D1, [char]0x9001, [char]0x4EFB, [char]0x4F55, [char]0x5185, [char]0x5BB9, [char]0xFF0C, [char]0x968F, [char]0x65F6, [char]0x53EF, [char]0x7528, ' `moai participation off` ', [char]0x5173, [char]0x95ED, [char]0x3002, ' [Y/n]'))
            )
        }
        default {
            $lines = @(
                'Take part in improving MoAI?',
                'When moai fails inside, it shows you a masked issue draft and asks each time before sending it.',
                'Nothing is sent now, and `moai participation off` turns this off. [Y/n]'
            )
        }
    }
    return ($lines -join "`n") + " "
}

# Asks the participation question once, before the closing notice (REQ-1, REQ-3, REQ-7, REQ-26,
# REQ-27): only at a terminal, never with -Yes, never in a CI or agent session, only when the
# installed moai knows the command, no answer is recorded and the home state folder is there to
# hold one. An empty line, y or yes in any case records on, every other line records off, and
# the end of input records nothing. A failure to record is not an install failure.
function Ask-Participation([string]$Cli, [string]$Code, [bool]$Yes) {
    if ($Yes) { return }
    if ($env:CI -or $env:CLAUDECODE -or $env:CLAUDE_CODE_CHILD_SESSION) { return }
    if ([Console]::IsInputRedirected -or [Console]::IsOutputRedirected) { return }
    try {
        $text = (& $Cli participation 2>$null | Out-String)
        if ($LASTEXITCODE -ne 0) { return }
        $state = $text | ConvertFrom-Json
    }
    catch { return }
    if ($null -ne $state.result.recorded) { return }
    $file = "$($state.result.path)"
    if (-not $file) { return }
    if (-not (Test-Path -LiteralPath (Split-Path -Parent (Split-Path -Parent $file)) -PathType Container)) { return }
    Write-Host ""
    Write-Host (Get-ParticipationQuestion $Code) -NoNewline
    try { $line = [Console]::In.ReadLine() } catch { $line = $null }
    if ($null -eq $line) { Write-Host ""; return }
    $word = if ("$line".Trim().ToLowerInvariant() -in "", "y", "yes") { "on" } else { "off" }
    try { & $Cli participation $word --if-absent *> $null } catch { }
    Write-Host ""
}

# The notice in the conversation language this run settled: a sentence that points to the
# documentation, its address, a sentence that asks for a GitHub star and the repository
# address. The only text of this script that is not English (REQ-7, REQ-10). The words are
# built from character codes so that this file stays ASCII.
function Write-StarNotice([string]$Code) {
    switch ($Code) {
        "ko" {
            $docs = (-join @([char]0xACF5, [char]0xC2DD, " ", [char]0xBB38, [char]0xC11C, [char]0xB294, " ", [char]0xC5EC, [char]0xAE30, [char]0xC5D0, [char]0xC11C, " ", [char]0xBCFC, " ", [char]0xC218, " ", [char]0xC788, [char]0xC5B4, [char]0xC694, "."))
            $star = (-join @("moai-adk", [char]0xAC00, " ", [char]0xB9C8, [char]0xC74C, [char]0xC5D0, " ", [char]0xB4DC, [char]0xC168, [char]0xB2E4, [char]0xBA74, " GitHub star", [char]0xB97C, " ", [char]0xB20C, [char]0xB7EC, " ", [char]0xC8FC, [char]0xC138, [char]0xC694, "."))
        }
        "ja" {
            $docs = (-join @([char]0x516C, [char]0x5F0F, [char]0x30C9, [char]0x30AD, [char]0x30E5, [char]0x30E1, [char]0x30F3, [char]0x30C8, [char]0x306F, [char]0x3053, [char]0x3061, [char]0x3089, [char]0x3067, [char]0x3059, [char]0x3002))
            $star = (-join @("moai-adk ", [char]0x304C, [char]0x6C17, [char]0x306B, [char]0x5165, [char]0x3063, [char]0x305F, [char]0x3089, [char]0x3001, "GitHub ", [char]0x3067, [char]0x30B9, [char]0x30BF, [char]0x30FC, [char]0x3092, [char]0x304A, [char]0x9858, [char]0x3044, [char]0x3057, [char]0x307E, [char]0x3059, [char]0x3002))
        }
        "zh" {
            $docs = (-join @([char]0x5B98, [char]0x65B9, [char]0x6587, [char]0x6863, [char]0x5728, [char]0x8FD9, [char]0x91CC, [char]0xFF1A))
            $star = (-join @([char]0x5982, [char]0x679C, [char]0x60A8, [char]0x559C, [char]0x6B22, " moai-adk", [char]0xFF0C, [char]0x8BF7, [char]0x5728, " GitHub ", [char]0x4E0A, [char]0x4E3A, [char]0x5B83, [char]0x70B9, [char]0x4E2A, " Star", [char]0x3002))
        }
        default {
            $docs = "Read the official documentation:"
            $star = "If you like moai-adk, please give it a star on GitHub."
        }
    }
    Write-Host $docs
    Write-Host "https://adk.mo.ai.kr"
    Write-Host $star
    Write-Host $RepoUrl
}

Main -Arguments $args
