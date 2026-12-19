//! SPEC-20261209-release-install-archives: the `build` job of `.github/workflows/release.yml`
//! packs, for every target, the archive `install/install.sh` and `install/install.ps1` download
//! (`moai-<triple>.tar.xz`, `moai-<triple>.zip` on Windows) with its `<archive>.sha256`, and keeps
//! both as the artifact `install-<target>`.
//!
//! The tests read the workflow when they run (never `include_str!`), take the script of a step out
//! of it by the step's `- name:` line, and run that script under `bash -eo pipefail` in a
//! temporary folder on a fake `moai`, with a temporary HOME. Nothing reaches the network, the real
//! HOME or the installed `moai`. The names of the tests start with the prefix their acceptance
//! criterion filters on: `pack_` (AC-1), `guard_` (AC-2), `pins_` (AC-3), `v3_` (AC-4), `install_`
//! (AC-6); `wording_` keeps the new step free of the words the publish-nothing tests ban.
//!
//! Windows itself is not run here: the Windows branch runs only where `pwsh` is on PATH, and a
//! Mac or Linux `pwsh` is not a Windows runner.

use std::fs;
use std::path::Path;

#[cfg(unix)]
mod common;

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const WORKFLOW: &str = ".github/workflows/release-build.yml";
/// The new step, and the v3 step that stays as it is.
const INSTALLER_STEP: &str = "Installer archive and its checksum";
const V3_STEP: &str = "v3 archive and its checksum line";
/// The release version the fake binary and the install run use (only the unix tests run them).
#[cfg(unix)]
const VERSION: &str = "4.2650.0";

/// The workflow as checked in, read when the test runs.
fn workflow_text() -> String {
    let path = Path::new(ROOT).join(WORKFLOW);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The line index of the step whose `- name:` line is `step`.
fn step_start(lines: &[&str], step: &str) -> usize {
    let header = format!("- name: {step}");
    lines
        .iter()
        .position(|l| l.trim() == header)
        .unwrap_or_else(|| panic!("no step named {step:?}"))
}

/// The block that starts at `start`: that line, then every blank line and every line indented
/// deeper than it. A comment or a step at the same indentation ends the block.
fn block_at<'a>(lines: &[&'a str], start: usize) -> Vec<&'a str> {
    let indent = indent_of(lines[start]);
    let mut out = vec![lines[start]];
    for line in &lines[start + 1..] {
        if !line.trim().is_empty() && indent_of(line) <= indent {
            break;
        }
        out.push(line);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out
}

/// The step named `step`, as its lines.
fn step_block(text: &str, step: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = step_start(&lines, step);
    block_at(&lines, start)
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// The step right after the one named `step`, as its lines: the first line that is neither blank
/// nor a comment must start it.
fn next_step_block(text: &str, step: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = step_start(&lines, step);
    let end = start + block_at(&lines, start).len();
    let next = (end..lines.len())
        .find(|&i| !lines[i].trim().is_empty() && !lines[i].trim_start().starts_with('#'))
        .unwrap_or_else(|| panic!("nothing follows the step {step:?}"));
    block_at(&lines, next)
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// The `run: |` script of the step named `step`, without its indentation.
fn step_script(text: &str, step: &str) -> String {
    let block = step_block(text, step);
    let run = block
        .iter()
        .position(|l| l.trim() == "run: |")
        .unwrap_or_else(|| panic!("step {step:?} has no run block"));
    let first = &block[run + 1];
    let indent = indent_of(first);
    let mut out = String::new();
    for line in &block[run + 1..] {
        if line.trim().is_empty() {
            out.push('\n');
        } else {
            out.push_str(&line[indent..]);
            out.push('\n');
        }
    }
    out
}

/// The three targets of the build matrix: the logical target, the installer triple and the
/// archive extension. The triples are the ones the two install scripts spell.
const TARGETS: [(&str, &str, &str); 3] = [
    ("linux-x86_64", "x86_64-unknown-linux-gnu", "tar.xz"),
    ("macos-arm64", "aarch64-apple-darwin", "tar.xz"),
    ("windows-x86_64", "x86_64-pc-windows-msvc", "zip"),
];

/// Words no non-comment text of the release workflow may hold (the publish-nothing tests of
/// `tests/card/release_branch_version.rs`, `release_suite.rs` and `release_ci_v4.rs`).
const BANNED: [&str; 17] = [
    "write",
    "gh release",
    "gh api",
    "gh pr",
    "git tag",
    "git push",
    "git remote",
    "curl ",
    "GITHUB_TOKEN",
    "secrets.",
    "id-token",
    "attest",
    "prerelease",
    "pre-release",
    "release/rc",
    "moai-cli",
    "make_latest",
];

// ---- pins_ (AC-3) ----------------------------------------------------------------------------

/// The line of the step `step` in `lines`, and the position of the upload block after it.
fn line_of(lines: &[&str], text: &str) -> usize {
    lines
        .iter()
        .position(|l| l.trim() == text)
        .unwrap_or_else(|| panic!("no line {text:?}"))
}

#[test]
fn pins_the_target_triples_and_the_asset_names() {
    let text = workflow_text();
    let script = step_script(&text, INSTALLER_STEP);
    for (target, triple, ext) in TARGETS {
        let want = format!("{target}) triple={triple}; ext={ext} ;;");
        assert!(
            script.lines().any(|l| l.trim() == want),
            "the case of the installer step lacks {want:?}:\n{script}"
        );
    }
    for text in [
        "case \"$TARGET\" in",
        "name=\"moai-${triple}.${ext}\"",
        "*) fail \"no installer archive name for the target ${TARGET}\" ;;",
    ] {
        assert!(
            script.lines().any(|l| l.trim() == text),
            "the installer step lacks {text:?}:\n{script}"
        );
    }
    // The names are the ones the install scripts download.
    let sh = fs::read_to_string(Path::new(ROOT).join("install/install.sh")).unwrap();
    let ps1 = fs::read_to_string(Path::new(ROOT).join("install/install.ps1")).unwrap();
    assert!(sh.contains("asset=\"moai-$TARGET.tar.xz\""));
    assert!(ps1.contains("$asset = \"moai-$target.$ext\""));
    for (_, triple, _) in TARGETS {
        assert!(
            sh.contains(triple) || ps1.contains(triple),
            "no install script spells the triple {triple}"
        );
    }
}

#[test]
fn pins_the_step_takes_its_values_through_env_and_adds_no_shell() {
    let text = workflow_text();
    let block = step_block(&text, INSTALLER_STEP);
    let trimmed: Vec<&str> = block.iter().map(|l| l.trim()).collect();
    for want in [
        "id: installer",
        "env:",
        "TARGET: ${{ matrix.target }}",
        "EXE: ${{ matrix.exe }}",
        "run: |",
    ] {
        assert!(
            trimmed.contains(&want),
            "the step lacks {want:?}: {block:?}"
        );
    }
    assert!(
        !trimmed.iter().any(|l| l.starts_with("shell:")),
        "the step sets its own shell: {block:?}"
    );
    let script = step_script(&text, INSTALLER_STEP);
    assert!(!script.contains("${{"), "an expression inside the script");
}

#[test]
fn pins_the_upload_names_the_installer_artifact_after_the_v3_upload() {
    let text = workflow_text();
    let upload = next_step_block(&text, INSTALLER_STEP);
    let trimmed: Vec<&str> = upload.iter().map(|l| l.trim()).collect();
    // The same pinned upload line the other uploads use.
    let all: Vec<&str> = text.lines().collect();
    let uses: Vec<&str> = all
        .iter()
        .map(|l| l.trim())
        .filter(|l| l.starts_with("- uses: actions/upload-artifact@"))
        .collect();
    // The build job uploads the binary for the verification jobs (SPEC-20261217-release-rehearsal),
    // the v3 and installer archives and the checksum file make the other three.
    assert_eq!(uses.len(), 4, "uploads: {uses:?}");
    assert!(uses.iter().all(|l| *l == uses[0]), "pins differ: {uses:?}");
    assert_eq!(trimmed[0], uses[0], "the new upload is not the pinned one");
    for want in [
        "name: ${{ inputs.artifact_prefix }}install-${{ matrix.target }}",
        "path: dist-install/",
        "if-no-files-found: error",
        "retention-days: 7",
    ] {
        assert!(
            trimmed.contains(&want),
            "the upload lacks {want:?}: {upload:?}"
        );
    }
    assert_eq!(
        trimmed.len(),
        6,
        "the upload holds more than `with:` and its five keys"
    );
    // Order: v3 step, v3 upload, installer step, installer upload, then the v3-checksums job.
    let v3 = step_start(&all, V3_STEP);
    let v3_upload = v3 + block_at(&all, v3).len();
    let v3_upload = (v3_upload..all.len())
        .find(|&i| {
            all[i]
                .trim()
                .starts_with("- uses: actions/upload-artifact@")
        })
        .unwrap();
    let installer = step_start(&all, INSTALLER_STEP);
    let installer_upload = installer + step_block(&text, INSTALLER_STEP).len();
    let installer_upload = (installer_upload..all.len())
        .find(|&i| {
            all[i]
                .trim()
                .starts_with("- uses: actions/upload-artifact@")
        })
        .unwrap();
    let checksums_job = line_of(&all, "v3-checksums:");
    assert!(
        v3 < v3_upload
            && v3_upload < installer
            && installer < installer_upload
            && installer_upload < checksums_job,
        "order: {v3} {v3_upload} {installer} {installer_upload} {checksums_job}"
    );
}

// ---- wording_ --------------------------------------------------------------------------------

#[test]
fn wording_the_new_step_and_upload_hold_no_banned_word() {
    let text = workflow_text();
    let mut block = step_block(&text, INSTALLER_STEP);
    block.extend(next_step_block(&text, INSTALLER_STEP));
    let code: String = block
        .iter()
        .filter(|l| !l.trim_start().starts_with('#'))
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    for word in BANNED {
        assert!(!code.contains(word), "the new step holds {word:?}:\n{code}");
    }
    assert!(code.is_ascii(), "the new step is not ASCII:\n{code}");
    let script = step_script(&text, INSTALLER_STEP);
    for word in ["upload-artifact", "${{"] {
        assert!(!script.contains(word), "the script holds {word:?}");
    }
}

// ---- v3_ (AC-4): the text ---------------------------------------------------------------------

/// The v3 step and its upload as they stand in `release.yml` at the base commit of this change.
const V3_BLOCK: &str = r##"      - name: v3 archive and its checksum line
        id: v3
        env:
          VERSION: ${{ inputs.version }}
          TARGET: ${{ matrix.target }}
          EXE: ${{ matrix.exe }}
          BIN_DIR: ${{ matrix.bin_dir }}
        run: |
          chmod +x "target/${BIN_DIR}/${EXE}"
          fail() { echo "$1" >&2; exit 1; }

          case "$TARGET" in
            linux-x86_64) goos=linux; goarch=amd64; ext=tar.gz ;;
            macos-arm64) goos=darwin; goarch=arm64; ext=tar.gz ;;
            windows-x86_64) goos=windows; goarch=amd64; ext=zip ;;
            *) fail "no v3 archive name for the target ${TARGET}" ;;
          esac
          name="moai-adk_${VERSION}_${goos}_${goarch}.${ext}"
          mkdir -p dist-v3/stage
          cp "target/${BIN_DIR}/${EXE}" dist-v3/stage/
          cp -R skills agents dist-v3/stage/
          if [ "$ext" = tar.gz ]; then
            tar -C dist-v3/stage -czf "dist-v3/${name}" .
          else
            pwsh -NoProfile -Command "Compress-Archive -Path 'dist-v3/stage/*' -DestinationPath 'dist-v3/${name}'"
          fi
          [ -s "dist-v3/${name}" ] || fail "dist-v3/${name} is missing or empty"
          if command -v sha256sum >/dev/null 2>&1; then
            hex="$(sha256sum "dist-v3/${name}" | cut -d ' ' -f 1)"
          else
            hex="$(shasum -a 256 "dist-v3/${name}" | cut -d ' ' -f 1)"
          fi
          [ "${#hex}" = 64 ] || fail "the checksum of ${name} is not 64 hex digits"
          printf '%s  %s\n' "$hex" "$name" > "dist-v3/checksum-${TARGET}.txt"
          rm -rf dist-v3/stage
          echo "archive=${name}" >> "$GITHUB_OUTPUT"
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: ${{ inputs.artifact_prefix }}v3-${{ matrix.target }}
          path: dist-v3/
          if-no-files-found: error
          retention-days: 7"##;

#[test]
fn v3_step_and_its_upload_keep_their_base_text() {
    let text = workflow_text();
    let mut block = step_block(&text, V3_STEP);
    block.extend(next_step_block(&text, V3_STEP));
    assert_eq!(
        block.join("\n"),
        V3_BLOCK,
        "the v3 step or its upload changed"
    );
}

// ---- the tests that run the step ----------------------------------------------------------------

#[cfg(unix)]
mod run {
    use super::*;
    use crate::common::{write_executable, CleanEnv};
    use sha2::{Digest, Sha256};
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::process::{Command, Output};
    use std::sync::OnceLock;
    use tempfile::TempDir;

    /// The state folder of this generation under `home`, found through the product's resolver so
    /// that no test spells the folder name.
    fn state_root(home: &std::path::Path) -> std::path::PathBuf {
        moai_cli::home_root::path(home)
    }

    /// What a step may find on PATH: the system tools and nothing from the machine's own PATH.
    const SYSTEM_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

    /// The fake `moai` the archive carries: `install-inspect`, `--version` and `language-set` in
    /// miniature, the way `tests/install_script_cli.rs` fakes it (copied, not imported).
    const FAKE_MOAI: &str = r#"#!/bin/sh
state_root="@STATE_ROOT@"
case "$1" in
  install-inspect)
    printf '{"protocol_version":1,"operation":"install.inspect","ok":true,"result":{"home_state_root":"%s","path_first_moai":{"path":null,"generation":"absent"},"writes":false}}\n' "$state_root"
    ;;
  --version) echo "moai @VERSION@ (rust)" ;;
  language-set)
    for a in "$@"; do :; done
    if [ -e "$state_root/config/language.yaml" ]; then
      printf '{"ok":true,"result":{"written":false,"reason":"exists"}}\n'
    else
      mkdir -p "$state_root/config"
      printf 'language:\n  conversation_language: %s\n' "$a" > "$state_root/config/language.yaml"
      printf '{"ok":true,"result":{"written":true,"reason":null}}\n'
    fi
    ;;
  *) exit 2 ;;
esac
"#;

    /// The logical target, the installer triple and the Go names of this host, when the host is
    /// one the release builds for and runs here.
    fn host() -> Option<(&'static str, &'static str, &'static str, &'static str)> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("macos", "aarch64") => {
                Some(("macos-arm64", "aarch64-apple-darwin", "darwin", "arm64"))
            }
            ("linux", "x86_64") => {
                Some(("linux-x86_64", "x86_64-unknown-linux-gnu", "linux", "amd64"))
            }
            _ => None,
        }
    }

    fn skip_host() {
        eprintln!(
            "skip: this host ({} {}) is not macos-arm64 or linux-x86_64, so the step cannot run \
             here for its own target",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
    }

    /// Whether `tar -cJf` and `tar -xJf` (xz) work here; probed once, on real files.
    fn xz_works() -> bool {
        static XZ: OnceLock<bool> = OnceLock::new();
        *XZ.get_or_init(|| {
            let Ok(dir) = tempfile::tempdir() else {
                return false;
            };
            let stage = dir.path().join("probe-folder");
            if fs::create_dir(&stage).is_err() || fs::write(stage.join("probe.bin"), b"p").is_err()
            {
                return false;
            }
            let archive = dir.path().join("probe.tar.xz");
            let built = Command::new("/usr/bin/tar")
                .arg("-cJf")
                .arg(&archive)
                .arg("-C")
                .arg(dir.path())
                .arg("probe-folder")
                .output();
            if !built.is_ok_and(|o| o.status.success()) {
                return false;
            }
            Command::new("/usr/bin/tar")
                .arg("-tJf")
                .arg(&archive)
                .output()
                .is_ok_and(|o| o.status.success())
        })
    }

    fn skip_unless_xz() -> bool {
        if xz_works() {
            return true;
        }
        eprintln!(
            "skip: /usr/bin/tar cannot make an xz archive on this machine (install xz, or run \
             where tar -J works)"
        );
        false
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The directory of `pwsh` on the machine's PATH, when there is one.
    fn pwsh_dir() -> Option<PathBuf> {
        std::env::split_paths(&std::env::var_os("PATH")?).find(|d| d.join("pwsh").is_file())
    }

    /// A temporary build folder: `<root>/work` is the folder a step runs in, with the fake binary,
    /// `skills/` and `agents/` as the build leaves them; `<root>/home` is the temporary HOME.
    struct Work {
        _tmp: TempDir,
        root: PathBuf,
        dir: PathBuf,
        home: PathBuf,
        output: PathBuf,
    }

    impl Work {
        fn new() -> Work {
            let tmp = TempDir::new().unwrap();
            let root = fs::canonicalize(tmp.path()).unwrap();
            let work = Work {
                dir: root.join("work"),
                home: root.join("home"),
                output: root.join("github_output"),
                root,
                _tmp: tmp,
            };
            fs::create_dir_all(work.dir.join("target/release")).unwrap();
            fs::create_dir_all(&work.home).unwrap();
            fs::write(&work.output, "").unwrap();
            fs::create_dir_all(work.dir.join("skills/moai")).unwrap();
            fs::write(work.dir.join("skills/moai/SKILL.md"), "skill\n").unwrap();
            fs::create_dir_all(work.dir.join("agents")).unwrap();
            fs::write(work.dir.join("agents/x.md"), "agent\n").unwrap();
            work
        }

        /// The fake binary the build left, named `exe`.
        fn fake_binary(&self, exe: &str) {
            write_executable(
                &self.dir.join("target/release").join(exe),
                &FAKE_MOAI.replace("@VERSION@", VERSION).replace(
                    "@STATE_ROOT@",
                    &state_root(&self.home).display().to_string(),
                ),
            );
        }

        /// Runs the script of `step` under `bash -eo pipefail` in the build folder.
        fn run_step(&self, step: &str, vars: &[(&str, &str)], path: &str) -> Output {
            let script = self.root.join("step.sh");
            fs::write(&script, step_script(&workflow_text(), step)).unwrap();
            let mut cmd = Command::new("/bin/bash");
            cmd.args(["-eo", "pipefail"])
                .arg(&script)
                .current_dir(&self.dir)
                .clean_env()
                .env("PATH", path)
                .env("HOME", &self.home)
                .env("LC_ALL", "C")
                // The matrix `bin_dir` of the mac and windows legs: the stand-in binary sits
                // under `target/release/`.
                .env("BIN_DIR", "release")
                .env("GITHUB_OUTPUT", &self.output);
            for (key, value) in vars {
                cmd.env(key, value);
            }
            cmd.output().unwrap()
        }

        fn run_installer(&self, target: &str, exe: &str, path: &str) -> Output {
            self.run_step(INSTALLER_STEP, &[("TARGET", target), ("EXE", exe)], path)
        }

        fn run_v3(&self, target: &str, exe: &str) -> Output {
            self.run_step(
                V3_STEP,
                &[("VERSION", VERSION), ("TARGET", target), ("EXE", exe)],
                SYSTEM_PATH,
            )
        }

        fn install_dir(&self) -> PathBuf {
            self.dir.join("dist-install")
        }

        /// The names of the files in `dist-install/`.
        fn installed_names(&self) -> Vec<String> {
            let Ok(entries) = fs::read_dir(self.install_dir()) else {
                return Vec::new();
            };
            let mut names: Vec<String> = entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    fn text_of(out: &Output) -> String {
        format!(
            "exit {:?}\n--- stdout\n{}\n--- stderr\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }

    /// The entries `tar -tJf` lists for `archive`.
    fn tar_entries(archive: &Path) -> Vec<String> {
        let out = Command::new("/usr/bin/tar")
            .arg("-tJf")
            .arg(archive)
            .output()
            .unwrap();
        assert!(out.status.success(), "tar -tJf: {}", text_of(&out));
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The `.sha256` file holds one line: the archive's digest, two spaces and its file name.
    fn assert_checksum_file(archive: &Path) {
        let name = archive.file_name().unwrap().to_string_lossy().into_owned();
        let sidecar = archive.with_file_name(format!("{name}.sha256"));
        let hex = sha256_hex(&fs::read(archive).unwrap());
        assert_eq!(
            fs::read_to_string(&sidecar).unwrap(),
            format!("{hex}  {name}\n"),
            "{}",
            sidecar.display()
        );
    }

    // ---- pack_ (AC-1) ----------------------------------------------------------------------

    #[test]
    fn pack_makes_the_tar_xz_and_its_checksum_for_this_host() {
        let Some((target, triple, _, _)) = host() else {
            return skip_host();
        };
        if !skip_unless_xz() {
            return;
        }
        let work = Work::new();
        work.fake_binary("moai");
        let out = work.run_installer(target, "moai", SYSTEM_PATH);
        assert!(out.status.success(), "{}", text_of(&out));

        let name = format!("moai-{triple}.tar.xz");
        let archive = work.install_dir().join(&name);
        assert!(archive.is_file(), "{}", text_of(&out));
        assert_checksum_file(&archive);
        // Nothing else stays in the artifact folder, and the staging folder is gone.
        assert_eq!(
            work.installed_names(),
            [name.clone(), format!("{name}.sha256")]
        );
        assert!(!work.install_dir().join("stage").exists());
        // The log names the tool and its version, and the step output names the asset.
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.lines().any(|l| l.starts_with("tar: ")),
            "no tar version line: {stdout}"
        );
        assert!(
            stdout.lines().any(|l| l.starts_with("xz: ")),
            "no xz line: {stdout}"
        );
        assert_eq!(
            fs::read_to_string(&work.output).unwrap(),
            format!("asset={name}\n")
        );

        // One top folder holds the binary, `skills/` and `agents/`, and no AppleDouble entry.
        let entries = tar_entries(&archive);
        let top = format!("moai-{triple}");
        for want in [
            format!("{top}/moai"),
            format!("{top}/skills/moai/SKILL.md"),
            format!("{top}/agents/x.md"),
        ] {
            assert!(entries.contains(&want), "{want} is not in {entries:?}");
        }
        for entry in &entries {
            assert!(
                entry == &format!("{top}/") || entry.starts_with(&format!("{top}/")),
                "an entry outside the top folder: {entry}"
            );
            assert!(
                !entry.contains("/._") && !entry.starts_with("._"),
                "an AppleDouble entry: {entry}"
            );
        }
        // The binary keeps its executable bit through the archive.
        let extracted = work.root.join("extracted");
        fs::create_dir(&extracted).unwrap();
        let status = Command::new("/usr/bin/tar")
            .arg("-xJf")
            .arg(&archive)
            .arg("-C")
            .arg(&extracted)
            .status()
            .unwrap();
        assert!(status.success());
        let bin = extracted.join(&top).join("moai");
        use std::os::unix::fs::PermissionsExt;
        assert_ne!(fs::metadata(&bin).unwrap().permissions().mode() & 0o111, 0);
        assert_eq!(
            fs::read(&bin).unwrap(),
            fs::read(work.dir.join("target/release/moai")).unwrap()
        );
    }

    /// The entries of a zip: `unzip -Z1` where it exists, else the same listing through `pwsh`.
    fn zip_entries(zip: &Path, pwsh: &Path) -> Vec<String> {
        let unzip = Path::new("/usr/bin/unzip");
        let out = if unzip.is_file() {
            Command::new(unzip).arg("-Z1").arg(zip).output().unwrap()
        } else {
            Command::new(pwsh.join("pwsh"))
                .args(["-NoProfile", "-Command"])
                .arg(
                    "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
                     $z = [IO.Compression.ZipFile]::OpenRead($env:ZIP_PATH); \
                     try { $z.Entries | ForEach-Object { $_.FullName } } finally { $z.Dispose() }",
                )
                .env("ZIP_PATH", zip)
                .output()
                .unwrap()
        };
        assert!(out.status.success(), "{}", text_of(&out));
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim_end_matches('\r').replace('\\', "/"))
            .collect()
    }

    #[test]
    fn pack_makes_the_zip_of_the_windows_branch_where_pwsh_exists() {
        let Some(pwsh) = pwsh_dir() else {
            eprintln!(
                "skip: pwsh is not on PATH, so the Windows branch (Compress-Archive) is not run; \
                 Windows itself is not run by this suite either way"
            );
            return;
        };
        let work = Work::new();
        work.fake_binary("moai.exe");
        let path = format!("{SYSTEM_PATH}:{}", pwsh.display());
        let out = work.run_installer("windows-x86_64", "moai.exe", &path);
        assert!(out.status.success(), "{}", text_of(&out));

        let name = "moai-x86_64-pc-windows-msvc.zip";
        let archive = work.install_dir().join(name);
        assert!(archive.is_file(), "{}", text_of(&out));
        assert_checksum_file(&archive);
        assert_eq!(
            work.installed_names(),
            [name.to_string(), format!("{name}.sha256")]
        );
        assert!(!work.install_dir().join("stage").exists());
        let entries = zip_entries(&archive, &pwsh);
        let top = "moai-x86_64-pc-windows-msvc";
        for want in [
            format!("{top}/moai.exe"),
            format!("{top}/skills/moai/SKILL.md"),
            format!("{top}/agents/x.md"),
        ] {
            assert!(entries.contains(&want), "{want} is not in {entries:?}");
        }
        assert!(entries.iter().all(|e| e.starts_with(&format!("{top}/"))));
        assert_eq!(
            fs::read_to_string(&work.output).unwrap(),
            format!("asset={name}\n")
        );
    }

    // ---- guard_ (AC-2) ---------------------------------------------------------------------

    /// A folder with the fake programs `files` (name, body), first on PATH before the system's.
    fn fake_tools(work: &Work, files: &[(&str, &str)]) -> String {
        let bin = work.root.join("fakebin");
        fs::create_dir_all(&bin).unwrap();
        for (name, body) in files {
            write_executable(&bin.join(name), body);
        }
        format!("{}:{SYSTEM_PATH}", bin.display())
    }

    #[test]
    fn guard_a_tar_that_fails_stops_the_step_with_its_version_and_leaves_no_archive() {
        let work = Work::new();
        work.fake_binary("moai");
        let path = fake_tools(
            &work,
            &[(
                "tar",
                "#!/bin/sh\ncase \"$1\" in --version) echo 'fake-tar 9.9 (test)' ;; esac\nexit 1\n",
            )],
        );
        let out = work.run_installer("linux-x86_64", "moai", &path);
        assert!(!out.status.success(), "{}", text_of(&out));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("xz"), "{}", text_of(&out));
        assert!(
            stderr.contains("fake-tar 9.9 (test)"),
            "the message does not name the tool and its version: {}",
            text_of(&out)
        );
        assert_eq!(
            work.installed_names(),
            Vec::<String>::new(),
            "an archive or checksum is left behind"
        );
        assert!(!work.install_dir().join("stage").exists());
        assert_eq!(fs::read_to_string(&work.output).unwrap(), "");
    }

    #[test]
    fn guard_a_tar_that_cannot_list_the_binary_back_fails_and_leaves_no_archive() {
        let work = Work::new();
        work.fake_binary("moai");
        // It "packs" a file and then lists an archive without the binary entry.
        let fake = r#"#!/bin/sh
case " $* " in
  *" --version "*) echo 'fake-tar 9.9 (test)' ;;
  *" -cJf "*)
    prev=""
    for a in "$@"; do
      if [ "$prev" = "-cJf" ]; then : > "$a"; echo packed > "$a"; fi
      prev="$a"
    done
    ;;
  *" -tJf "*) echo 'moai-x86_64-unknown-linux-gnu/skills/' ;;
esac
exit 0
"#;
        let path = fake_tools(&work, &[("tar", fake)]);
        let out = work.run_installer("linux-x86_64", "moai", &path);
        assert!(!out.status.success(), "{}", text_of(&out));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("fake-tar 9.9 (test)")
                && stderr.contains("moai-x86_64-unknown-linux-gnu/moai"),
            "{}",
            text_of(&out)
        );
        assert_eq!(work.installed_names(), Vec::<String>::new());
        assert_eq!(fs::read_to_string(&work.output).unwrap(), "");
    }

    #[test]
    fn guard_a_digest_that_is_not_64_lowercase_hex_digits_fails_the_step() {
        if !skip_unless_xz() {
            return;
        }
        let cases = [
            ("empty", String::new()),
            ("63 digits", "a".repeat(63)),
            ("65 digits", "a".repeat(65)),
            (
                "64 characters with a non-hex one",
                format!("{}g", "a".repeat(63)),
            ),
            ("64 uppercase digits", "A".repeat(64)),
        ];
        for (what, digest) in cases {
            let work = Work::new();
            work.fake_binary("moai");
            let body = format!("#!/bin/sh\nprintf '%s  %s\\n' '{digest}' \"$1\"\n");
            let body_shasum = format!("#!/bin/sh\nprintf '%s  %s\\n' '{digest}' \"$3\"\n");
            let path = fake_tools(&work, &[("sha256sum", &body), ("shasum", &body_shasum)]);
            let out = work.run_installer("linux-x86_64", "moai", &path);
            assert!(!out.status.success(), "{what}: {}", text_of(&out));
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(stderr.contains("64 hex"), "{what}: {}", text_of(&out));
            assert_eq!(
                work.installed_names(),
                Vec::<String>::new(),
                "{what}: an archive or checksum is left behind"
            );
            assert_eq!(fs::read_to_string(&work.output).unwrap(), "", "{what}");
        }
    }

    /// A folder that holds a link to each of `names` found in the system folders, and nothing
    /// else; `None` when a name in `must` is not found.
    fn link_dir(work: &Work, must: &[&str], optional: &[&str]) -> Option<String> {
        let bin = work.root.join("linked");
        fs::create_dir_all(&bin).unwrap();
        let find = |name: &str| {
            ["/usr/bin", "/bin", "/usr/local/bin", "/opt/homebrew/bin"]
                .iter()
                .map(|d| Path::new(d).join(name))
                .find(|p| p.is_file())
        };
        for name in must.iter().chain(optional) {
            match find(name) {
                Some(real) => std::os::unix::fs::symlink(real, bin.join(name)).unwrap(),
                None if must.contains(name) => return None,
                None => {}
            }
        }
        Some(bin.display().to_string())
    }

    #[test]
    fn guard_without_sha256sum_and_shasum_the_step_fails_and_leaves_no_archive() {
        if !skip_unless_xz() {
            return;
        }
        let work = Work::new();
        work.fake_binary("moai");
        let Some(path) = link_dir(
            &work,
            &[
                "mkdir", "cp", "rm", "tar", "head", "cut", "tr", "grep", "chmod",
            ],
            &["xz"],
        ) else {
            eprintln!("skip: a system tool the step needs is not found, so a PATH without a hash tool cannot be built");
            return;
        };
        // The same PATH with the hash tools proves the folder is enough for the step.
        let ok = work.run_installer("linux-x86_64", "moai", &format!("{path}:{SYSTEM_PATH}"));
        assert!(ok.status.success(), "control run: {}", text_of(&ok));
        fs::remove_dir_all(work.install_dir()).unwrap();
        fs::write(&work.output, "").unwrap();

        let out = work.run_installer("linux-x86_64", "moai", &path);
        assert!(!out.status.success(), "{}", text_of(&out));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("sha256sum") && stderr.contains("shasum"),
            "{}",
            text_of(&out)
        );
        assert_eq!(work.installed_names(), Vec::<String>::new());
        assert_eq!(fs::read_to_string(&work.output).unwrap(), "");
    }

    #[test]
    fn guard_an_unknown_target_stops_the_step() {
        let work = Work::new();
        work.fake_binary("moai");
        let out = work.run_installer("linux-arm64", "moai", SYSTEM_PATH);
        assert!(!out.status.success(), "{}", text_of(&out));
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("linux-arm64"),
            "{}",
            text_of(&out)
        );
        assert_eq!(work.installed_names(), Vec::<String>::new());
    }

    // ---- v3_ (AC-4): what the step does to the v3 folder ------------------------------------

    /// Every file under `dir` with its bytes, keyed by its path below `dir`.
    fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for entry in fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(root, &path, out);
                } else {
                    let rel = path.strip_prefix(root).unwrap().display().to_string();
                    out.insert(rel, fs::read(&path).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(dir, dir, &mut out);
        out
    }

    #[test]
    fn v3_folder_holds_the_same_two_files_before_and_after_the_installer_step() {
        let Some((target, _, goos, goarch)) = host() else {
            return skip_host();
        };
        if !skip_unless_xz() {
            return;
        }
        let work = Work::new();
        work.fake_binary("moai");
        let v3 = work.run_v3(target, "moai");
        assert!(v3.status.success(), "{}", text_of(&v3));
        let before = snapshot(&work.dir.join("dist-v3"));
        let archive = format!("moai-adk_{VERSION}_{goos}_{goarch}.tar.gz");
        let mut want = vec![archive.clone(), format!("checksum-{target}.txt")];
        want.sort();
        assert_eq!(
            before.keys().cloned().collect::<Vec<_>>(),
            want,
            "the v3 folder before the installer step"
        );

        let out = work.run_installer(target, "moai", SYSTEM_PATH);
        assert!(out.status.success(), "{}", text_of(&out));
        assert_eq!(snapshot(&work.dir.join("dist-v3")), before);
        // The installer step added its own files elsewhere, and the step output names both.
        assert!(!work.installed_names().is_empty());
        let output = fs::read_to_string(&work.output).unwrap();
        assert!(output.contains(&format!("archive={archive}\n")), "{output}");
        assert!(output.contains("asset=moai-"), "{output}");
    }

    /// The commit this change builds on: its `release.yml` holds the base text of the build job.
    const BASE: &str = "7d5c012a55c0016899df2bdc0ee8085a4c1059a6";
    /// Where the base text sits at `BASE`; the build job moved to `release-build.yml` (`WORKFLOW`).
    const BASE_WORKFLOW: &str = ".github/workflows/release.yml";
    /// The verify step: SPEC-20261217-release-rehearsal wrapped its branch check in a `KIND` switch,
    /// so its base lines stay as an ordered subsequence of the new step, and the real script runs in
    /// `bin_names_signature_cli`.
    const VERIFY_STEP: &str = "- name: Binaries, tag and release note agree";
    /// The steps SPEC-20261217-linux-glibc-baseline changed or added in the build job.
    const LINUX_BASELINE_STEPS: [&str; 5] = [
        "- name: Build",
        "- name: Zig (pinned)",
        "- name: cargo-zigbuild (pinned)",
        "- name: glibc version ceiling",
        "- name: baseline container run",
    ];

    /// The step blocks of `lines`: a block opens at a line indented six spaces that starts with
    /// `- `, and runs over the blank lines and the lines indented deeper; a comment or a key at
    /// the step indent ends it, and trailing blank lines are dropped.
    fn step_blocks(lines: &[&str]) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = Vec::new();
        let mut open = false;
        for line in lines {
            if line.starts_with("      - ") {
                out.push(vec![line.to_string()]);
                open = true;
            } else if line.trim().is_empty() {
                if open {
                    out.last_mut().unwrap().push(String::new());
                }
            } else if indent_of(line) > 6 && open {
                out.last_mut().unwrap().push(line.to_string());
            } else {
                open = false;
            }
        }
        for block in &mut out {
            while block.last().is_some_and(|l| l.is_empty()) {
                block.pop();
            }
        }
        out
    }

    /// `block` of the reusable build file read as the base text read it: the inputs are the
    /// outputs of `plan` and the branch name, the binary sits in `target/release/`, the artifact
    /// names carry no prefix, and the lines that only the split added (the `BIN_DIR` env line, the
    /// `chmod` of a downloaded binary) are gone.
    fn as_base_text(block: &[String]) -> Vec<String> {
        block
            .iter()
            .filter(|l| l.trim() != "BIN_DIR: ${{ matrix.bin_dir }}")
            .filter(|l| l.trim() != "chmod +x \"target/${BIN_DIR}/${EXE}\"")
            .map(|l| {
                l.replace("target/${BIN_DIR}/", "target/release/")
                    .replace("${{ inputs.artifact_prefix }}", "")
                    .replace("${{ inputs.version }}", "${{ needs.plan.outputs.version }}")
                    .replace("${{ inputs.serial }}", "${{ needs.plan.outputs.serial }}")
                    .replace("${{ inputs.tag }}", "${{ needs.plan.outputs.tag }}")
                    .replace("${{ inputs.sha }}", "${{ needs.plan.outputs.sha }}")
                    .replace("${{ inputs.ref_name }}", "${{ github.ref_name }}")
            })
            .collect()
    }

    /// SPEC-20261217-release-rehearsal moved the build job of `release.yml` into the reusable
    /// `release-build.yml` and split it into jobs, so the steps are compared one by one: each step
    /// of the base build job (the steps the SPECs after the base changed on purpose left out) is
    /// still there with the base text, apart from the renames `as_base_text` undoes. A step body
    /// that a later change edits fails here and is read by the reviewer; comments between steps
    /// are not part of a step.
    #[test]
    fn v3_each_base_step_survives_with_its_base_text() {
        let out = crate::common::git::command()
            .args(["-C", ROOT, "show", &format!("{BASE}:{BASE_WORKFLOW}")])
            .output()
            .unwrap();
        if !out.status.success() {
            eprintln!(
                "skip: the base commit {BASE} is not in this clone, so the workflow cannot be \
                 compared with it ({})",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            return;
        }
        let base_text = String::from_utf8(out.stdout).unwrap();
        let base_lines: Vec<&str> = base_text.lines().collect();
        let job = base_lines.iter().position(|l| *l == "  build:").unwrap();
        let steps = job
            + base_lines[job..]
                .iter()
                .position(|l| *l == "    steps:")
                .expect("the build job has steps");
        // The job ends at the next line indented by exactly two spaces (a job or its comment).
        let end = base_lines[steps + 1..]
            .iter()
            .position(|l| l.starts_with("  ") && !l.starts_with("   ") && !l.trim().is_empty())
            .map_or(base_lines.len(), |n| steps + 1 + n);
        let base_blocks = step_blocks(&base_lines[steps..end]);
        assert_eq!(base_blocks.len(), 6, "the base build job has six steps");

        let text = workflow_text();
        let now_lines: Vec<&str> = text.lines().collect();
        let now_blocks: Vec<Vec<String>> = step_blocks(&now_lines)
            .iter()
            .map(|b| as_base_text(b))
            .collect();
        for base in &base_blocks {
            let first = base[0].trim();
            if LINUX_BASELINE_STEPS.contains(&first) {
                continue;
            }
            if first == VERIFY_STEP {
                let wanted: Vec<&str> = base.iter().map(|l| l.trim()).collect();
                let found = now_blocks
                    .iter()
                    .filter(|b| b[0].trim() == VERIFY_STEP)
                    .any(|b| {
                        let mut have = b.iter().map(|l| l.trim());
                        wanted.iter().all(|w| have.any(|h| h == *w))
                    });
                assert!(
                    found,
                    "a line of the base verify step is gone or moved:\n{base:#?}"
                );
                continue;
            }
            assert!(
                now_blocks.iter().any(|b| b == base),
                "the base step is gone or its text changed:\n{}",
                base.join("\n")
            );
        }
    }

    /// The v3 step and the installer step each sit in a job of their own, once.
    #[test]
    fn v3_and_installer_steps_sit_in_their_own_jobs_once() {
        let text = workflow_text();
        let lines: Vec<&str> = text.lines().collect();
        let job_of = |step: &str| -> String {
            let at = step_start(&lines, step);
            lines[..at]
                .iter()
                .rev()
                .find(|l| {
                    l.starts_with("  ")
                        && !l.starts_with("   ")
                        && !l.trim_start().starts_with('#')
                        && l.trim_end().ends_with(':')
                })
                .map(|l| l.trim().trim_end_matches(':').to_string())
                .expect("a job above the step")
        };
        assert_eq!(job_of(V3_STEP), "v3-archive");
        assert_eq!(job_of(INSTALLER_STEP), "installer-archive");
        for step in [V3_STEP, INSTALLER_STEP] {
            let n = lines
                .iter()
                .filter(|l| l.trim() == format!("- name: {step}"))
                .count();
            assert_eq!(n, 1, "the step {step:?} appears {n} times");
        }
    }

    // ---- install_ (AC-6) -------------------------------------------------------------------

    #[test]
    fn install_sh_installs_the_packed_archive_into_the_version_folder() {
        let Some((target, triple, _, _)) = host() else {
            return skip_host();
        };
        if !skip_unless_xz() {
            return;
        }
        let work = Work::new();
        work.fake_binary("moai");
        let out = work.run_installer(target, "moai", SYSTEM_PATH);
        assert!(out.status.success(), "{}", text_of(&out));

        // The release folder the installer reads: <base>/moai-adk-v<version>/<asset>[.sha256].
        let name = format!("moai-{triple}.tar.xz");
        let release = work
            .root
            .join("download")
            .join(format!("moai-adk-v{VERSION}"));
        fs::create_dir_all(&release).unwrap();
        for file in [name.clone(), format!("{name}.sha256")] {
            fs::copy(work.install_dir().join(&file), release.join(&file)).unwrap();
        }

        let missing = |file: &str| format!("file://{}", work.root.join(file).display());
        let run = Command::new("/bin/sh")
            .arg(Path::new(ROOT).join("install/install.sh"))
            .args(["--version", VERSION])
            .current_dir(&work.home)
            .clean_env()
            .env("HOME", &work.home)
            .env("PATH", common::git::path_env())
            .env("LC_ALL", "C")
            .env(
                "MOAI_RELEASE_BASE",
                format!("file://{}", work.root.join("download").display()),
            )
            .env("MOAI_RELEASE_FEED", missing("releases.atom"))
            .env("MOAI_RELEASE_API", missing("releases.json"))
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(0), "{}", text_of(&run));
        let stdout = String::from_utf8_lossy(&run.stdout);
        assert!(stdout.contains("Checksum verified"), "{}", text_of(&run));
        assert!(
            stdout.contains("With the release parts: skills/ agents/"),
            "{}",
            text_of(&run)
        );

        let folder = state_root(&work.home).join("versions").join(VERSION);
        let bin = folder.join("bin/moai");
        use std::os::unix::fs::PermissionsExt;
        assert_ne!(
            fs::metadata(&bin).unwrap().permissions().mode() & 0o111,
            0,
            "{} is not executable",
            bin.display()
        );
        assert!(folder.join("skills/moai/SKILL.md").is_file());
        assert!(folder.join("agents/x.md").is_file());
        // The installed binary is the one that was packed.
        let version = Command::new(&bin)
            .arg("--version")
            .clean_env()
            .env("HOME", &work.home)
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&version.stdout).trim(),
            format!("moai {VERSION} (rust)")
        );
    }
}
