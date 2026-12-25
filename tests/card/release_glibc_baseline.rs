//! SPEC-20261217-linux-glibc-baseline: the release build's glibc baseline. The static half
//! pins the Linux leg of `.github/workflows/release-build.yml`, the build set that `release.yml`
//! and the rehearsal call (SPEC-20261217-release-rehearsal) (the 2.17 cargo-zigbuild command with
//! pinned tools, the version-ceiling step, the baseline-container step, the unchanged
//! macOS/Windows legs and asset names) and the captured stderr of `install/install.sh` and
//! `install/install.ps1` beside their kept `/dev/null` stdin. The dynamic half runs only on a
//! GitHub Linux runner (`CI` set, docker present): the binary built the current way refuses
//! inside the baseline container with the loader's own line printed, and the zigbuild-built
//! binary reads at or below the 2.17 ceiling and prints its version in the same container.
//! No process here touches a real repository or the user's state; the container runs on the
//! runner only (never locally — the user forbids local Docker).

// check-affected: when-changed .github/workflows/release.yml
// check-affected: when-changed .github/workflows/release-build.yml
// check-affected: when-changed install/install.sh
// check-affected: when-changed install/install.ps1

use crate::common::CleanEnv;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const RELEASE: &str = ".github/workflows/release-build.yml";
const INSTALL_SH: &str = "install/install.sh";
const INSTALL_PS1: &str = "install/install.ps1";

const ZIG_VERSION: &str = "0.17.0";
const ZIG_SHA256: &str = "1cbe9df9f27e6b78d14ccbca43b6703a404ef79ef1c463de901d7f088d4e2026";
const ZGB_VERSION: &str = "0.25.0";
const TARGET_GLIBC: &str = "x86_64-unknown-linux-gnu.2.17";
const BASELINE: &str = "2.17";
const CONTAINER: &str =
    "centos:centos7.9.2009@sha256:be65f488b7764ad3638f236b7b515b3678369a5124c47b8d32916d6487418ea4";

fn repo_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn repo_text(relative: &str) -> String {
    fs::read_to_string(repo_path(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

/// The step of `name` in the build job, from the step's `- name: <name>` line to the next
/// `- ` at the same indent, with the step's own indentation kept.
fn build_step(text: &str, name: &str) -> String {
    let marker = format!("- name: {name}");
    let from = text
        .find(&marker)
        .unwrap_or_else(|| panic!("release-build.yml holds no step named {name:?}"));
    let rest = &text[from..];
    let first_line = rest.find('\n').map_or(rest.len(), |i| i + 1);
    let body = &rest[first_line..];
    let end = body.find("\n      - ").map_or(body.len(), |i| i + 1);
    rest[..first_line + end].to_string()
}

// ---- the static half ---------------------------------------------------------------------------

/// REQ-1: the Linux leg links for the 2.17 target with the pinned tools, and macOS/Windows
/// keep the plain build (REQ-8's byte-identical legs).
#[test]
fn the_linux_leg_builds_for_glibc_2_17_with_pinned_tools() {
    let text = repo_text(RELEASE);
    let build = build_step(&text, "Build");
    assert!(
        build.contains(&format!(
            "linux-x86_64) cargo zigbuild --release --locked --target {TARGET_GLIBC} ;;"
        )),
        "the Linux leg no longer builds for {TARGET_GLIBC}:\n{build}"
    );
    assert!(
        build.contains("*) cargo build --release --locked ;;"),
        "the macOS/Windows legs left the plain release build:\n{build}"
    );
    let zig = build_step(&text, "Zig (pinned)");
    for want in [
        "uses: mlugg/setup-zig@d1434d08867e3ee9daa34448df10607b98908d29".to_string(),
        // The input of mlugg/setup-zig@v2.2.1 is `version`; an unknown `zig-version` input is
        // dropped with a warning and the pin never applies (release run 50014984519).
        format!("version: \"{ZIG_VERSION}\""),
    ] {
        assert!(
            zig.contains(want.as_str()),
            "the pinned zig step lost {want:?}:\n{zig}"
        );
    }
    assert!(
        !zig.contains("zig-version"),
        "the pinned zig step passes the unknown input zig-version:\n{zig}"
    );
    let zgb = build_step(&text, "cargo-zigbuild (pinned)");
    for want in [
        format!("ZGB_VERSION: {ZGB_VERSION}"),
        "cargo install --locked --version \"${ZGB_VERSION}\" cargo-zigbuild".to_string(),
        // The renameat2 syscall polyfill: the 2.17 stubs lack the glibc 2.28 symbol
        // rustix references (observed on the runner: ld.lld undefined symbol renameat2).
        "renameat2-polyfill".to_string(),
        // A C function over glibc's syscall(), optimized and unsanitized, that refers to
        // nothing else (SPEC-20261225-linux-renameat2-shim REQ-1 and REQ-2).
        "return (int)syscall(316, olddirfd, oldpath, newdirfd, newpath, flags);".to_string(),
        "zig cc -target x86_64-linux-gnu.2.17 -O2 -fno-sanitize=all".to_string(),
        "undefined=\"$(nm -u \"$obj\")\"".to_string(),
        "grep -vx syscall".to_string(),
        "[ -z \"$others\" ] || fail".to_string(),
        "RUSTFLAGS=-Clink-arg=$obj".to_string(),
        // cargo-zigbuild 0.25.0 answers `--version` only as its own binary; the cargo
        // subcommand form exits 2 with "unexpected argument '--version'" (run 50014984519).
        "\n          cargo-zigbuild --version\n".to_string(),
    ] {
        assert!(
            zgb.contains(want.as_str()),
            "the pinned cargo-zigbuild step lost {want:?}:\n{zgb}"
        );
    }
    assert!(
        !zgb.contains("cargo zigbuild --version"),
        "the pinned cargo-zigbuild step asks the subcommand form for its version:\n{zgb}"
    );
    // The hand-written stub had no return (GitHub #3279).
    assert!(
        !zgb.contains("__asm__"),
        "the renameat2 polyfill is assembly again:\n{zgb}"
    );
}

/// REQ-2 and REQ-3: the ceiling reads every version requirement of the Linux binary with
/// readelf and fails above the baseline; the digest-pinned container must run `--version`.
#[test]
fn the_ceiling_and_container_checks_are_failure_conditions() {
    let text = repo_text(RELEASE);
    let ceiling = build_step(&text, "glibc version ceiling");
    for want in [
        "readelf -W --version-info --dyn-syms".to_string(),
        format!("BASELINE: \"{BASELINE}\""),
        "sort -uV".to_string(),
        "is above the".to_string(),
        // The comparison runs on bare numbers: `GLIBC_2.17` sorts above `2.17`, so the
        // prefixed value failed an equal requirement (release run 50033511508).
        "need=\"${max#GLIBC_}\"".to_string(),
        "printf '%s\\n%s\\n' \"$need\" \"$BASELINE\" | sort -V".to_string(),
        "[ \"$lowest\" = \"$need\" ]".to_string(),
    ] {
        assert!(
            ceiling.contains(want.as_str()),
            "the ceiling step lost {want:?}:\n{ceiling}"
        );
    }
    for gone in [
        "printf '%s\\n%s\\n' \"$max\" \"$BASELINE\"",
        "[ \"$lowest\" = \"$max\" ]",
    ] {
        assert!(
            !ceiling.contains(gone),
            "the ceiling step compares the GLIBC_-prefixed value again ({gone:?}):\n{ceiling}"
        );
    }
    let container = build_step(&text, "baseline container run");
    for want in [
        format!("IMAGE: {CONTAINER}"),
        "docker pull --quiet \"$IMAGE\"".to_string(),
        "docker run --rm -v".to_string(),
        "/mnt/moai --version".to_string(),
        "did not run in the baseline container".to_string(),
    ] {
        assert!(
            container.contains(want.as_str()),
            "the container step lost {want:?}:\n{container}"
        );
    }
    // The pull comes before the run: a pull inside `docker run` prints its progress on stderr,
    // which the run's `2>&1` would read as the first line of the version output.
    let pull = container.find("docker pull --quiet").expect("pull");
    let run = container.find("docker run --rm -v").expect("run");
    assert!(
        pull < run,
        "the image is pulled after the run:\n{container}"
    );
}

/// SPEC-20261225-linux-renameat2-shim REQ-3 to REQ-7: the shipped binary moves a throwaway
/// HOME's Go items and puts them back, on the runner and in the baseline container, and the
/// renameat2 object it links is called directly. A failure of either environment fails the job.
#[test]
fn the_home_clean_up_runs_the_shipped_binary_on_the_runner_and_in_the_container() {
    let text = repo_text(RELEASE);
    let zgb = build_step(&text, "cargo-zigbuild (pinned)");
    assert!(
        zgb.contains("-O2 \"${RUNNER_TEMP}/renameat2-check.c\" \"$obj\""),
        "the check program is no longer linked with the shipped object:\n{zgb}"
    );
    assert!(
        text.contains("target/${{ matrix.bin_dir }}/renameat2-check\n"),
        "the check program no longer travels with the binary"
    );
    let step = build_step(&text, "home clean-up with the shipped binary");
    for want in [
        format!("IMAGE: {CONTAINER}"),
        "bash \"$script\" \"$path\" \"$check\" || host=$?".to_string(),
        "bash /mnt/home-check.sh /mnt/moai /mnt/renameat2-check || box=$?".to_string(),
        "[ \"$host\" = 0 ] && [ \"$box\" = 0 ]".to_string(),
        "run update --confirm-home \"$token\"".to_string(),
        "run home-retire-revert --stamp \"$stamp\"".to_string(),
        "has '\"state\":\"applied\"'".to_string(),
        "[ \"$after\" != \"$before\" ]".to_string(),
        "move-journal-20260101T000000Z.json.tmp".to_string(),
        "revert_conflict:destination_exists".to_string(),
        "'-1 EEXIST '*".to_string(),
        "'-1 ENOENT '*".to_string(),
    ] {
        assert!(
            step.contains(want.as_str()),
            "the home clean-up step lost {want:?}:\n{step}"
        );
    }
}

/// SPEC-20261217-ci-speed REQ-8: the 314 s Docker test stays out of the nextest check legs
/// (`#[ignore]`, run on request), and the one container run of a release is the `build` job's
/// `baseline container run` step, which must stay in place or nothing runs the container.
#[test]
fn the_docker_test_is_ignored_and_the_build_job_keeps_the_container_run() {
    let source = repo_text("tests/card/release_glibc_baseline.rs");
    // `rfind`: this test names the function in a string above the function itself.
    let at = source
        .rfind("fn the_current_build_refuses_and_the_zigbuild_build_runs_in_the_baseline_container")
        .expect("the Docker test is in this file");
    let before = &source[..at];
    let attrs = before.rsplit("\n\n").next().expect("a block before the fn");
    assert!(
        attrs.contains("#[ignore"),
        "the Docker test lost its #[ignore] and runs in every Linux check leg again:\n{attrs}"
    );
    let text = repo_text(RELEASE);
    let container = build_step(&text, "baseline container run");
    assert!(
        container.contains("docker run --rm -v"),
        "the build job no longer runs the container:\n{container}"
    );
}

/// REQ-8: every step that reads the binary reads `target/${BIN_DIR}/${EXE}` — the old
/// `target/release/${EXE}` path, which the Linux leg no longer fills, is gone from the build
/// job — and the matrix pins the Linux dir while macOS/Windows keep `release`.
#[test]
fn the_binary_path_goes_through_bin_dir_and_the_legs_keep_theirs() {
    let text = repo_text(RELEASE);
    // Each of the six steps that read the binary (ceiling, container, home clean-up, version
    // check, v3 archive, installer archive) makes the downloaded file executable and then reads
    // it, both through target/${BIN_DIR}/${EXE}: two mentions each.
    assert_eq!(
        text.matches("target/${BIN_DIR}/${EXE}").count(),
        12,
        "the ceiling, container, home clean-up, verify, v3 and installer steps each read \
         target/${{BIN_DIR}}/${{EXE}}:\n{text}"
    );
    assert!(
        !text.contains("target/release/${EXE}"),
        "a build-job step still reads the Linux-empty target/release path:\n{text}"
    );
    let matrix = text
        .rsplit_once("matrix:")
        .expect("the build job has a matrix")
        .1;
    for want in [
        "bin_dir: x86_64-unknown-linux-gnu/release",
        "bin_dir: release",
    ] {
        assert!(matrix.contains(want), "the matrix lost {want:?}:\n{matrix}");
    }
    let installer = build_step(&text, "Installer archive and its checksum");
    assert!(
        installer.contains("linux-x86_64) triple=x86_64-unknown-linux-gnu; ext=tar.xz ;;"),
        "the installer archive's Linux triple changed:\n{installer}"
    );
    assert!(
        installer.contains("name=\"moai-${triple}.${ext}\""),
        "the installer archive name is no longer moai-${{triple}}.${{ext}}:\n{installer}"
    );
}

/// REQ-5 and REQ-6: install.sh captures the inspect invocation's stderr and shows its lines
/// beside the message, with standard input held at /dev/null; install.ps1 captures it too.
#[test]
fn install_scripts_show_the_real_failure_lines_and_keep_stdin_null() {
    let sh = repo_text(INSTALL_SH);
    assert!(
        sh.contains("out=$(\"$NEW_BIN\" install-inspect </dev/null 2>\"$INSPECT_ERR\")"),
        "install.sh's inspect lost the captured stderr or the /dev/null stdin:\n{}",
        head(&sh[sh.find("inspect() {").expect("inspect()")..], 600)
    );
    assert!(
        sh.contains(
            "The downloaded moai does not run on this machine:\n$(head -n 5 \"$INSPECT_ERR\")"
        ),
        "install.sh's failure message no longer shows the captured lines"
    );
    assert!(
        sh.contains("INSPECT_ERR=\"\""),
        "install.sh lost the inspect stderr file in its cleanup set"
    );
    let ps1 = repo_text(INSTALL_PS1);
    assert!(
        ps1.contains("install-inspect 2>$inspectErr"),
        "install.ps1's inspect no longer captures stderr:\n{}",
        head(
            &ps1[ps1
                .find("install-inspect")
                .expect("install-inspect")
                .saturating_sub(200)..],
            600
        )
    );
    assert!(
        ps1.contains("does not run on this machine:`n")
            && ps1.contains("Get-Content -LiteralPath $inspectErr -TotalCount 5"),
        "install.ps1's failure message no longer shows the captured lines"
    );
}

/// The first `n` characters of `text`, cut at a character boundary (panic messages quote
/// slices of real files).
fn head(text: &str, n: usize) -> &str {
    let mut end = n.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

// ---- the dynamic half (GitHub Linux runner only) -----------------------------------------------

/// Whether this machine may run the container half: the user forbids local Docker, so only a
/// GitHub Linux runner (`CI` set) with a working `docker` qualifies.
fn runner_with_docker() -> bool {
    if std::env::consts::OS != "linux" || std::env::var_os("CI").is_none() {
        return false;
    }
    Command::new("docker")
        .args(["info", "--format", "ok"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Appends one observation line into the card check's receipt folder
/// (`target/check-affected-*/`), so the run's artifact carries the loader's refusal line and
/// the container's answer — nextest hides passing tests' output, and this line is card
/// criterion 1's and 2's evidence. Silent when no receipt folder exists (a local run).
fn record_observation(line: &str) {
    let root = repo_path("target");
    let Ok(read) = fs::read_dir(&root) else {
        return;
    };
    let folder = read
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("check-affected-")
        })
        .filter(|e| e.path().is_dir())
        .map(|e| e.path())
        .last();
    let Some(folder) = folder else {
        return;
    };
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("glibc-baseline-observation.txt"))
    {
        let _ = writeln!(f, "{line}");
    }
}

/// The highest glibc version requirement `readelf` reads from `binary`, the same parse the
/// release workflow's ceiling step makes.
fn glibc_ceiling(binary: &Path) -> String {
    let out = Command::new("readelf")
        .args(["-W", "--version-info", "--dyn-syms"])
        .arg(binary)
        .output()
        .expect("readelf runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let mut found: Vec<String> = text
        .split_whitespace()
        .filter(|w| w.starts_with("GLIBC_"))
        .map(str::to_string)
        .collect();
    found.sort();
    found.dedup();
    found.sort_by_key(|a| nat_version(a));
    found
        .last()
        .cloned()
        .expect("the binary names glibc versions")
}

/// `GLIBC_2.17` sorts as (2, [17]), so 2.17 is above 2.9.
fn nat_version(name: &str) -> (u64, Vec<u64>) {
    let rest = name.trim_start_matches("GLIBC_");
    let mut parts = rest.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    (major, parts.collect())
}

/// AC-1 and AC-2 (REQ-1, REQ-3, REQ-4): on the runner, the current-way-built `moai` refuses in
/// the baseline container — the loader's refusal line is printed for the card note — and the
/// zigbuild-built `moai` reads at or below the ceiling and prints its version there.
///
/// Ignored by default (SPEC-20261217-ci-speed REQ-8): it builds twice and took 314.5 s inside
/// the Linux check leg `p2of2`. The release `build` job reads the same property on the shipped
/// binary (the ceiling step and the `baseline container run` step), so a check leg no longer
/// runs it. Run it on a runner with docker: `cargo nextest run --test card --run-ignored only
/// release_glibc_baseline`.
#[test]
#[ignore = "runs in the release build job's container step; run with --run-ignored only"]
fn the_current_build_refuses_and_the_zigbuild_build_runs_in_the_baseline_container() {
    if !runner_with_docker() {
        eprintln!(
            "skip: the container half runs on a GitHub Linux runner with docker only \
             (CI set); local Docker is forbidden"
        );
        return;
    }
    let run = |binary: &str, bind: &str| -> (bool, String) {
        let out = Command::new("docker")
            .args(["run", "--rm", "-v", bind, CONTAINER, binary, "--version"])
            .output()
            .expect("docker runs");
        let mut text = String::from_utf8_lossy(&out.stderr).to_string();
        if text.is_empty() {
            text = String::from_utf8_lossy(&out.stdout).to_string();
        }
        (out.status.success(), text)
    };

    // RED (REQ-8's RED path, card criterion 1): the debug binary the card check itself built
    // links on this ubuntu-24.04 runner, so it carries the runner's glibc version
    // requirements. In the 2.17 container the loader refuses before main.
    let exe = env!("CARGO_BIN_EXE_moai");
    let bind = format!("{}:/mnt/moai:ro", exe);
    let (ok, text) = run("/mnt/moai", &bind);
    assert!(
        !ok,
        "the current-way binary unexpectedly ran in the container: {text}"
    );
    let refusal_line = text
        .lines()
        .find(|l| l.contains("not found") && l.contains("required by"))
        .expect("the loader's refusal line")
        .to_string();
    eprintln!("RED loader line: {refusal_line}");
    record_observation(&format!("RED loader line: {refusal_line}"));
    assert!(
        refusal_line.contains("GLIBC_2."),
        "the refusal line names a glibc version: {refusal_line}"
    );

    // GREEN (REQ-1, REQ-3, card criterion 2): the pinned tools build the same workspace for
    // the 2.17 target (the default profile — D-5), the ceiling reads at or below 2.17
    // (REQ-2), and the container prints the version.
    let scratch = tempfile::TempDir::new().expect("the zig scratch folder");
    let zig_dir = scratch.path().to_path_buf();
    let tar = zig_dir.join(format!("zig-x86_64-linux-{ZIG_VERSION}.tar.xz"));
    let dl = Command::new("curl")
        .args([
            "--proto",
            "=https",
            "--tlsv1.2",
            "-fsSL",
            "--retry",
            "3",
            "-o",
        ])
        .arg(&tar)
        .arg(format!(
            "https://ziglang.org/download/{ZIG_VERSION}/zig-x86_64-linux-{ZIG_VERSION}.tar.xz"
        ))
        .output()
        .expect("curl runs");
    assert!(
        dl.status.success(),
        "the zig download failed: {}",
        String::from_utf8_lossy(&dl.stderr)
    );
    let sum = Command::new("sha256sum")
        .arg(&tar)
        .output()
        .expect("sha256sum runs");
    let hex = String::from_utf8_lossy(&sum.stdout)
        .split_whitespace()
        .next()
        .expect("hex")
        .to_string();
    assert_eq!(hex, ZIG_SHA256, "the zig tarball checksum mismatched");
    let extract = Command::new("tar")
        .args(["-xJf"])
        .arg(&tar)
        .arg("-C")
        .arg(&zig_dir)
        .output()
        .expect("tar runs");
    assert!(extract.status.success(), "the zig extract failed");
    let zig_bin = zig_dir.join(format!("zig-x86_64-linux-{ZIG_VERSION}"));
    let cargo = crate::common::cargo::cargo_path();
    // renameat2 polyfill (the release workflow's cargo-zigbuild step carries the same
    // stub): rustix references the glibc 2.28 symbol and the 2.17 stubs lack it, so the
    // link needs the stub over glibc's syscall() before the build.
    let polyfill_c = zig_dir.join("renameat2-polyfill.c");
    fs::write(
        &polyfill_c,
        "#define _GNU_SOURCE\n#include <unistd.h>\n\nint renameat2(int olddirfd, const char *oldpath, int newdirfd, const char *newpath,\n              unsigned int flags)\n{\n    return (int)syscall(316, olddirfd, oldpath, newdirfd, newpath, flags);\n}\n",
    )
    .expect("the polyfill source");
    let polyfill_o = zig_dir.join("renameat2-polyfill.o");
    // The check hands the test a private HOME and its home guard fails any test that
    // writes into it. zig keeps its global cache under XDG_CACHE_HOME, else $HOME/.cache/zig,
    // so every zig and zigbuild child below gets this scratch cache folder instead.
    let cache_dir = zig_dir.join("cache");
    let cc = Command::new(zig_bin.join("zig"))
        .args([
            "cc",
            "-target",
            "x86_64-linux-gnu.2.17",
            "-O2",
            "-fno-sanitize=all",
            "-c",
        ])
        .arg(&polyfill_c)
        .arg("-o")
        .arg(&polyfill_o)
        .env("XDG_CACHE_HOME", &cache_dir)
        .output()
        .expect("zig cc runs");
    assert!(
        cc.status.success(),
        "the renameat2 polyfill could not be compiled: {}",
        String::from_utf8_lossy(&cc.stderr)
    );
    let install = crate::common::cargo::cargo_at(&cargo)
        .args([
            "install",
            "--locked",
            "--version",
            ZGB_VERSION,
            "cargo-zigbuild",
        ])
        .output()
        .expect("cargo install runs");
    assert!(
        install.status.success(),
        "cargo install cargo-zigbuild failed: {}",
        String::from_utf8_lossy(&install.stderr)
    );
    // cargo-zigbuild lands in the cargo home's bin (the runner's CARGO_HOME is not $HOME);
    // the child's environment is cleared only through the common helper (the env-hygiene
    // scan of tests/cargo_env_developer_dir.rs), then carries HOME and a PATH that puts the
    // cargo home, the pinned zig and the caller's PATH in order.
    let home = PathBuf::from(std::env::var("HOME").expect("HOME on the runner"));
    let cargo_home = PathBuf::from(
        std::env::var("CARGO_HOME").unwrap_or_else(|_| home.join(".cargo").display().to_string()),
    );
    let cargo_bin = cargo_home.join("bin");
    let manifest = repo_path("Cargo.toml");
    // The zigbuild child's wrapper cache goes under the same scratch XDG_CACHE_HOME,
    // not $HOME/.cache/cargo-zigbuild.
    let mut build = crate::common::cargo::cargo_at(&cargo);
    build
        .args([
            "zigbuild",
            "--locked",
            "--offline",
            "--target",
            TARGET_GLIBC,
            "--manifest-path",
        ])
        .arg(&manifest)
        .clean_env()
        .env("HOME", &home)
        .env("CARGO_HOME", &cargo_home)
        .env("RUSTFLAGS", format!("-Clink-arg={}", polyfill_o.display()))
        .env("XDG_CACHE_HOME", &cache_dir)
        .env(
            "PATH",
            format!(
                "{}:{}:{}",
                cargo_bin.display(),
                zig_bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        );
    // The runner's rustup keeps its toolchains in a custom RUSTUP_HOME; a cleared
    // environment leaves the rustup shim with no default toolchain to choose. The shim
    // resolved to stable without the cwd's override file, so the toolchain is pinned
    // explicitly from rust-toolchain.toml — the target/ artifacts were built by that rustc.
    if let Ok(rustup_home) = std::env::var("RUSTUP_HOME") {
        build.env("RUSTUP_HOME", rustup_home);
    }
    let channel = repo_text("rust-toolchain.toml")
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("channel = \"")
                .map(|rest| rest.trim_end_matches('"').to_string())
        })
        .expect("rust-toolchain.toml pins a channel");
    build.env("RUSTUP_TOOLCHAIN", channel);
    let built = build.output().expect("cargo zigbuild runs");
    assert!(
        built.status.success(),
        "cargo zigbuild failed: {}{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    // cargo-zigbuild builds under the plain triple's directory: the .2.17 suffix is a
    // link-time choice (which glibc stubs to link), not a cargo target directory.
    let built_bin = repo_path("target/x86_64-unknown-linux-gnu/debug/moai");
    assert!(built_bin.exists(), "the zigbuild binary is missing");
    let ceiling = glibc_ceiling(&built_bin);
    eprintln!("GREEN ceiling: {ceiling}");
    record_observation(&format!("GREEN ceiling: {ceiling}"));
    let top = ceiling.rsplit_once('_').expect("GLIBC_").1.to_string();
    assert!(
        version_le(&top, BASELINE),
        "the zigbuild binary's highest glibc requirement {ceiling} is above {BASELINE}"
    );
    let bind = format!("{}:/mnt/moai:ro", built_bin.display());
    let (ok, text) = run("/mnt/moai", &bind);
    assert!(
        ok,
        "the zigbuild binary did not run in the container: {text}"
    );
    let first = text.lines().next().expect("a version line").to_string();
    eprintln!("GREEN container printed: {first}");
    record_observation(&format!("GREEN container printed: {first}"));
    assert!(
        first.starts_with("moai ") || first.starts_with("moai-cli "),
        "the container printed '{first}', expected a moai version line"
    );
}

/// `a <= b` for dotted version strings, numerically.
fn version_le(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parse(a), parse(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x < y;
        }
    }
    true
}
