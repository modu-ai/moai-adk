//! `tools/ci-install-ripgrep.sh` run with fake commands, fake archives and a fake runner folder.
//!
//! The script copy gets the digests of the fake archives; the committed pins are never
//! overridden by a production switch. Retries are proven bounded by counting, not by a
//! wall-clock limit (#2469 follow-up): every fake command start counts, and start number
//! `TOOL_START_BUDGET + 1` kills the run's own process group.

#![cfg(unix)]

mod common;

use common::CleanEnv as _;
use std::{
    fs,
    os::unix::{
        fs::{symlink, PermissionsExt as _},
        process::{CommandExt as _, ExitStatusExt as _},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tempfile::TempDir;

/// The longest legitimate run (apt install failure) is 4 attempts x 6 starts + 3 sleeps + 7
/// fallback starts = 34, pinned by `the_longest_legitimate_run_stays_inside_the_budget`.
const TOOL_START_BUDGET: usize = 40;

/// Last resort for a pure-shell spin that starts no fake command; never a performance limit.
const HANG_GUARD: Duration = Duration::from_secs(300);

const X86: &str = "x86_64-unknown-linux-musl";
const ARM: &str = "aarch64-unknown-linux-gnu";
const PINS: [(&str, &str); 2] = [
    (
        X86,
        "4cf9f2741e6c465ffdb7c26f38056a59e2a2544b51f7cc128ef28337eeae4d8e",
    ),
    (
        ARM,
        "c827481c4ff4ea10c9dc7a4022c8de5db34a5737cb74484d62eb94a95841ab2f",
    ),
];

const FAKES: [&str; 11] = [
    "sudo",
    "timeout",
    "apt-get",
    "sleep",
    "uname",
    "curl",
    "sha256sum",
    "mktemp",
    "tar",
    "install",
    "mkdir",
];

const GOOD_RG: &str = "#!/bin/bash\necho \"ripgrep 14.1.1\"\n";

/// One script behind every fake command name. The real tools are reached only through `real`.
const DRIVER: &str = r##"#!/bin/bash
root="$FIXTURE_ROOT"
cmd="${0##*/}"
real() { local PATH=/usr/bin:/bin; "$@"; }
die() { echo "fake $cmd: $*" >&2; exit 97; }
under_runner() { case "$1" in "$root/runner/"*) ;; *) die "outside the runner folder: $1" ;; esac; }
{ printf '%s' "$cmd"; [ $# -eq 0 ] || printf '\t%s' "$@"; printf '\n'; } >> "$root/calls"
printf . >> "$root/starts"
if [ "$(real wc -c < "$root/starts")" -gt "$FIXTURE_TOOL_BUDGET" ]; then
  echo "$cmd" > "$root/budget-exceeded"
  # Only an isolated process group is killed; never the test runner's own.
  if [ "$(real ps -o pgid= -p $$ | real tr -d ' ')" != "$FIXTURE_RUNNER_PGRP" ]; then kill -KILL 0; fi
  exit 125
fi
mode="${FIXTURE_APT_MODE:-update_failure}"
case "$cmd" in
  sudo) [ "$1" = -n ] || die "$*"; shift; exec "$@" ;;
  timeout)
    [ "$1 $2" = "--kill-after=5s 45s" ] || die "$*"
    [ "$mode" != timeout ] || exit 124
    shift 2; exec "$@" ;;
  apt-get)
    case " $* " in *" Acquire::Retries=0 "*) ;; *) die "$*" ;; esac
    case " $* " in
      *" update "*)
        case " $* " in *" --error-on=any "*) ;; *) die "$*" ;; esac
        n=0; [ ! -f "$root/updates" ] || read -r n < "$root/updates"
        n=$((n + 1)); echo "$n" > "$root/updates"
        if [ "$mode" = update_failure ] || { [ "$mode" = eventual ] && [ "$n" -lt 3 ]; }; then exit 100; fi
        exit 0 ;;
    esac
    case "$*" in *"install --yes ripgrep") ;; *) die "$*" ;; esac
    [ "$mode" != install_failure ] || exit 100
    printf '#!/bin/bash\necho "ripgrep 14.1.1"\n' > "$root/bin/rg"
    real chmod 755 "$root/bin/rg" ;;
  mktemp)
    [ $# -eq 2 ] && [ "$1" = -d ] && [ "$2" = "$root/runner/moai-ripgrep.XXXXXX" ] || die "$*"
    real mktemp -d "$2" ;;
  tar)
    [ $# -eq 5 ] && [ "$1" = -xzf ] && [ "$3" = -C ] || die "$*"
    case "$4" in "$root/runner/"*) ;; *) die "$*" ;; esac
    case "$5" in
      ripgrep-14.1.1-x86_64-unknown-linux-musl/rg|ripgrep-14.1.1-aarch64-unknown-linux-gnu/rg) ;;
      *) die "$*" ;;
    esac
    real tar "$@" ;;
  mkdir) [ $# -eq 1 ] || die "$*"; under_runner "$1"; real mkdir "$1" ;;
  install)
    [ $# -eq 4 ] && [ "$1 $2" = "-m 0755" ] || die "$*"
    under_runner "$3"; under_runner "$4"
    real cp "$3" "$4"; real chmod 755 "$4" ;;
  sleep) ;;
  uname) [ "$*" = -m ] || die "$*"; echo "${FIXTURE_ARCH:-x86_64}" ;;
  curl)
    [ -z "${FIXTURE_CURL_FAIL:-}" ] || exit 22
    [ "$1" = --disable ] || die "$*"
    case " $* " in *" --fail "*) ;; *) die "$*" ;; esac
    case " $* " in *" --location "*) ;; *) die "$*" ;; esac
    url="${!#}"
    arch=x86_64-unknown-linux-musl
    case "$url" in *aarch64*) arch=aarch64-unknown-linux-gnu ;; esac
    [ "$url" = "https://github.com/BurntSushi/ripgrep/releases/download/14.1.1/ripgrep-14.1.1-$arch.tar.gz" ] || die "$url"
    while [ $# -gt 1 ] && [ "$1" != --output ]; do shift; done
    real cp "$root/$arch.tar.gz" "$2" ;;
  sha256sum)
    read -r expected name
    [ "$name" = archive.tar.gz ] || die "$name"
    if [ -x /usr/bin/shasum ]; then got=$(real shasum -a 256 "$name"); else got=$(real sha256sum "$name"); fi
    [ "${got%% *}" = "$expected" ] ;;
  *) die "unexpected command" ;;
esac
"##;

fn executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn hex(bytes: &[u8]) -> String {
    moai_cli::digest(bytes)
        .trim_start_matches("sha256:")
        .to_string()
}

struct Run {
    code: Option<i32>,
    signal: Option<i32>,
    stdout: String,
    stderr: String,
    budget_exceeded: bool,
}

struct Fixture {
    _tmp: TempDir,
    root: PathBuf,
    script: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        for folder in ["bin", "runner"] {
            fs::create_dir(root.join(folder)).unwrap();
        }
        fs::write(root.join("github-path"), "").unwrap();
        for name in FAKES {
            executable(&root.join("bin").join(name), DRIVER);
        }
        // Only the shell is native, so no file tool brings a host dependency with it.
        symlink("/bin/bash", root.join("bin/bash")).unwrap();
        let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/ci-install-ripgrep.sh");
        let mut source = fs::read_to_string(committed).unwrap();
        let script = root.join("installer.sh");
        for (arch, pin) in PINS {
            let digest = pack(&root, arch, GOOD_RG);
            assert_eq!(source.matches(pin).count(), 1, "pin of {arch}");
            source = source.replace(pin, &digest);
        }
        fs::write(&script, source).unwrap();
        Self {
            _tmp: tmp,
            root,
            script,
        }
    }

    /// Replaces the `rg` inside both archives and keeps the script's digests matching.
    fn payload(&self, first_output: &str, exit: i32) {
        let quoted = first_output.replace('\'', "'\\''");
        let body = format!("#!/bin/bash\nprintf '%s\\n' '{quoted}'\nexit {exit}\n");
        for (arch, _) in PINS {
            let old = self.archive_digest(arch);
            let new = pack(&self.root, arch, &body);
            self.edit(&old, &new);
        }
    }

    fn archive_digest(&self, arch: &str) -> String {
        hex(&fs::read(self.root.join(format!("{arch}.tar.gz"))).unwrap())
    }

    fn edit(&self, from: &str, to: &str) {
        let source = fs::read_to_string(&self.script).unwrap();
        assert_eq!(source.matches(from).count(), 1, "{from}");
        fs::write(&self.script, source.replace(from, to)).unwrap();
    }

    /// Runs bash with `args` in a process group of its own.
    fn bash(&self, args: &[&str], extra: &[(&str, &str)]) -> Run {
        for name in ["starts", "budget-exceeded"] {
            let _ = fs::remove_file(self.root.join(name));
        }
        // SAFETY: getpgrp(2) has no arguments and cannot fail.
        let runner_group = unsafe { libc::getpgrp() };
        let out = self.root.join("stdout");
        let err = self.root.join("stderr");
        let mut child = Command::new("/bin/bash")
            .args(args)
            .clean_env()
            .env("PATH", self.root.join("bin"))
            .env("HOME", &self.root)
            .env("RUNNER_OS", "Linux")
            .env("RUNNER_TEMP", self.root.join("runner"))
            .env("GITHUB_PATH", self.root.join("github-path"))
            .env("FIXTURE_ROOT", &self.root)
            .env("FIXTURE_TOOL_BUDGET", TOOL_START_BUDGET.to_string())
            .env("FIXTURE_RUNNER_PGRP", runner_group.to_string())
            .envs(extra.iter().copied())
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(fs::File::create(&out).unwrap())
            .stderr(fs::File::create(&err).unwrap())
            .process_group(0)
            .spawn()
            .unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > HANG_GUARD {
                // SAFETY: kill(2) on the process group this test created for the child.
                unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
                let _ = child.wait();
                panic!("hang guard: a spin that starts no fake command");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        Run {
            code: status.code(),
            signal: status.signal(),
            stdout: fs::read_to_string(out).unwrap(),
            stderr: fs::read_to_string(err).unwrap(),
            budget_exceeded: self.root.join("budget-exceeded").exists(),
        }
    }

    fn install(&self, extra: &[(&str, &str)]) -> Run {
        let run = self.bash(&[self.script.to_str().unwrap()], extra);
        assert!(
            !run.budget_exceeded,
            "more than {TOOL_START_BUDGET} fake command starts (unbounded retry?): {}",
            run.stdout
        );
        run
    }

    /// The arguments of every call of one fake, in order.
    fn calls(&self, name: &str) -> Vec<Vec<String>> {
        let text = fs::read_to_string(self.root.join("calls")).unwrap_or_default();
        text.lines()
            .filter_map(|line| {
                let mut words = line.split('\t');
                (words.next() == Some(name)).then(|| words.map(str::to_string).collect())
            })
            .collect()
    }

    fn sleeps(&self) -> Vec<String> {
        self.calls("sleep").into_iter().flatten().collect()
    }

    fn published(&self) -> String {
        fs::read_to_string(self.root.join("github-path")).unwrap()
    }
}

/// Writes `<arch>.tar.gz` holding `ripgrep-14.1.1-<arch>/rg` and returns its digest.
fn pack(root: &Path, arch: &str, rg: &str) -> String {
    let stage = TempDir::new().unwrap();
    let name = format!("ripgrep-14.1.1-{arch}");
    fs::create_dir(stage.path().join(&name)).unwrap();
    executable(&stage.path().join(&name).join("rg"), rg);
    let archive = root.join(format!("{arch}.tar.gz"));
    let status = Command::new("/usr/bin/tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(stage.path())
        .arg(format!("{name}/rg"))
        .env("COPYFILE_DISABLE", "1")
        .status()
        .unwrap();
    assert!(status.success());
    hex(&fs::read(archive).unwrap())
}

#[test]
fn apt_failure_falls_back_after_three_backoff_retries() {
    let fx = Fixture::new();
    let run = fx.install(&[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    for said in [
        "ripgrep 14.1.1",
        "apt attempt 4/4",
        "fallback download",
        "SHA256 verified",
    ] {
        assert!(run.stdout.contains(said), "{said}: {}", run.stdout);
    }
    assert_eq!(fx.calls("apt-get").len(), 4);
    assert_eq!(fx.sleeps(), ["5", "10", "20"]);
    assert_eq!(fx.calls("curl").len(), 1);
    let installed = Path::new(fx.published().trim()).join("rg");
    let check = Command::new(&installed).arg("--version").output().unwrap();
    assert!(check.status.success());
    assert!(String::from_utf8_lossy(&check.stdout).contains("14.1.1"));
}

#[test]
fn the_fallback_uses_each_file_command_once() {
    let fx = Fixture::new();
    assert!(!fx.root.join("bin/gzip").exists());
    let run = fx.install(&[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    for name in ["mktemp", "tar", "mkdir", "install"] {
        assert_eq!(fx.calls(name).len(), 1, "{name}");
    }
    let installed = Path::new(fx.published().trim()).join("rg");
    let mode = fs::metadata(installed).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
}

#[test]
fn an_existing_rg_never_uses_apt_or_the_network() {
    let fx = Fixture::new();
    executable(
        &fx.root.join("bin/rg"),
        "#!/bin/bash\necho \"ripgrep 13.0.0\"\n",
    );
    let run = fx.install(&[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(run.stdout.contains("13.0.0"));
    assert!(fx.calls("apt-get").is_empty() && fx.calls("curl").is_empty());
    assert_eq!(fx.published(), "");
}

#[test]
fn an_existing_broken_rg_is_not_accepted_silently() {
    let fx = Fixture::new();
    executable(&fx.root.join("bin/rg"), "#!/bin/bash\nexit 13\n");
    assert_eq!(fx.install(&[]).code, Some(13));
    assert!(fx.calls("apt-get").is_empty() && fx.calls("curl").is_empty());
}

#[test]
fn a_successful_apt_never_downloads() {
    let fx = Fixture::new();
    let run = fx.install(&[("FIXTURE_APT_MODE", "success")]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(fx.calls("apt-get").len(), 2);
    assert!(fx.sleeps().is_empty() && fx.calls("curl").is_empty());
    assert_eq!(fx.published(), "");
}

#[test]
fn a_transient_apt_failure_recovers_before_the_fallback() {
    let fx = Fixture::new();
    let run = fx.install(&[("FIXTURE_APT_MODE", "eventual")]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(fx.sleeps(), ["5", "10"]);
    assert!(fx.calls("curl").is_empty());
}

#[test]
fn an_install_failure_and_a_timeout_both_reach_the_verified_fallback() {
    for mode in ["install_failure", "timeout"] {
        let fx = Fixture::new();
        let run = fx.install(&[("FIXTURE_APT_MODE", mode)]);
        assert_eq!(run.code, Some(0), "{mode}: {}", run.stderr);
        assert_eq!(fx.calls("curl").len(), 1, "{mode}");
        assert_eq!(fx.sleeps(), ["5", "10", "20"], "{mode}");
        assert!(!fx.published().trim().is_empty(), "{mode}");
    }
}

#[test]
fn arm64_selects_the_arm_asset() {
    let fx = Fixture::new();
    let run = fx.install(&[("FIXTURE_ARCH", "aarch64")]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let curl = fx.calls("curl");
    assert!(curl[0]
        .last()
        .unwrap()
        .contains("aarch64-unknown-linux-gnu.tar.gz"));
}

#[test]
fn a_digest_mismatch_never_extracts_runs_or_publishes() {
    let fx = Fixture::new();
    fx.edit(&fx.archive_digest(X86), &"0".repeat(64));
    let run = fx.install(&[]);
    assert_ne!(run.code, Some(0));
    assert_eq!(fx.published(), "");
    assert!(fx.calls("tar").is_empty() && fx.calls("install").is_empty());
    assert!(!run.stdout.contains("ripgrep 14.1.1\n"), "{}", run.stdout);
    assert!(!run.stdout.contains("SHA256 verified"), "{}", run.stdout);
}

#[test]
fn a_download_failure_publishes_no_path() {
    let fx = Fixture::new();
    let run = fx.install(&[("FIXTURE_CURL_FAIL", "1")]);
    assert_ne!(run.code, Some(0));
    assert!(fx.calls("sha256sum").is_empty());
    assert_eq!(fx.published(), "");
}

#[test]
fn an_unsupported_architecture_never_downloads() {
    let fx = Fixture::new();
    let run = fx.install(&[("FIXTURE_ARCH", "armv7l")]);
    assert_ne!(run.code, Some(0));
    assert!(fx.calls("curl").is_empty());
    assert_eq!(fx.published(), "");
}

#[test]
fn other_hosts_are_refused_before_any_install() {
    for host in ["macOS", "Windows"] {
        let fx = Fixture::new();
        let run = fx.install(&[("RUNNER_OS", host)]);
        assert_ne!(run.code, Some(0), "{host}");
        assert!(
            fx.calls("sudo").is_empty() && fx.calls("curl").is_empty(),
            "{host}"
        );
    }
}

#[test]
fn the_pinned_version_accepts_the_exact_token_and_a_revision_suffix() {
    for text in [
        "ripgrep 14.1.1",
        "ripgrep 14.1.1 (rev 4649aa9)",
        "ripgrep 14.1.1 (rev 4649aa9)\n-SIMD -AVX\nPCRE2 is available",
    ] {
        let fx = Fixture::new();
        fx.payload(text, 0);
        let run = fx.install(&[]);
        assert_eq!(run.code, Some(0), "{text}: {}", run.stderr);
        let first = text.lines().next().unwrap();
        assert!(run.stdout.contains("SHA256 verified"), "{text}");
        assert!(
            run.stdout
                .contains(&format!("ripgrep executable first line: {first}")),
            "{text}"
        );
        assert!(!fx.published().trim().is_empty(), "{text}");
    }
}

#[test]
fn the_pinned_version_rejects_aliases_and_a_wrong_first_line() {
    for text in [
        "ripgrep 14.1.10 (rev x)",
        "ripgrep 14x1x1",
        "ripgrep 14.1.1-dev",
        "ripgrep 14.1.1x",
        "not-ripgrep 14.1.1",
        "wrong first line\nripgrep 14.1.1",
    ] {
        let fx = Fixture::new();
        fx.payload(text, 0);
        let run = fx.install(&[]);
        assert_ne!(run.code, Some(0), "{text}");
        let first = text.lines().next().unwrap();
        assert!(
            run.stdout.contains("SHA256 verified"),
            "{text}: must reach the version gate"
        );
        assert!(
            run.stdout
                .contains(&format!("ripgrep executable first line: {first}")),
            "{text}"
        );
        assert_eq!(fx.published(), "", "{text}");
    }
}

#[test]
fn a_failing_version_command_logs_its_first_line_and_publishes_nothing() {
    let fx = Fixture::new();
    fx.payload("ripgrep 14.1.1 (rev 4649aa9)", 13);
    let run = fx.install(&[]);
    assert_eq!(run.code, Some(13));
    assert!(run
        .stdout
        .contains("ripgrep executable first line: ripgrep 14.1.1 (rev 4649aa9)"));
    assert_eq!(fx.published(), "");
}

#[test]
fn the_budget_allows_start_40_and_kills_start_41() {
    assert_eq!(TOOL_START_BUDGET, 40);
    for (count, killed) in [(40, false), (41, true)] {
        let fx = Fixture::new();
        let script = format!("for ((i=0;i<{count};i++)); do uname -m >/dev/null; done; echo done");
        let run = fx.bash(&["-c", &script], &[]);
        assert_eq!(run.budget_exceeded, killed, "{count}");
        assert_eq!(fx.calls("uname").len(), count);
        if killed {
            assert_eq!(run.signal, Some(libc::SIGKILL), "{}", run.stderr);
            assert!(!run.stdout.contains("done"));
        } else {
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            assert!(run.stdout.contains("done"));
        }
    }
}

#[test]
fn the_budget_counts_each_run_apart() {
    let fx = Fixture::new();
    let script = "for ((i=0;i<30;i++)); do uname -m >/dev/null; done";
    for _ in 0..2 {
        let run = fx.bash(&["-c", script], &[]);
        assert!(!run.budget_exceeded);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
    }
    assert_eq!(fx.calls("uname").len(), 60);
}

#[test]
fn the_longest_legitimate_run_stays_inside_the_budget() {
    let fx = Fixture::new();
    let run = fx.install(&[("FIXTURE_APT_MODE", "install_failure")]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(fs::metadata(fx.root.join("starts")).unwrap().len(), 34);
}

#[test]
fn an_unbounded_retry_loop_is_killed_by_the_budget() {
    let fx = Fixture::new();
    fx.edit("for delay in 0 5 10 20; do", "while delay=5; do");
    let run = fx.bash(&[fx.script.to_str().unwrap()], &[]);
    assert!(run.budget_exceeded);
    assert_eq!(run.signal, Some(libc::SIGKILL), "{}", run.stderr);
    assert!(fx.calls("curl").is_empty());
    assert_eq!(fx.published(), "");
}
