//! The non-interactive surface of `install/install.sh`, ported from the Python
//! `tests/install_script_test.py` that this change deleted
//! (SPEC-20261202-internal-docs-private REQ-11, AC-10, D-8).
//!
//! Every run uses a temporary HOME and a fake GitHub release served from `file://`: an Atom
//! feed, a REST release list, per-tag archives in the cargo-dist shape plus `.sha256`, and a
//! fake `moai` that answers `install-inspect`, `--version` and `language-set` (and, for the
//! skill step, `update`). Nothing reaches the network, the real HOME or the real PATH.
//!
//! The Python original pinned the earlier binary naming (`moai-cli-v` tags, `moai-cli`
//! archives, hard-linked `bin/moai-cli`, a `moai-cli` command link); the tree's installer now
//! places `moai-adk-v` tags, a `moai-<triple>.tar.xz` asset, a single `bin/moai` and one
//! `moai` link (SPEC-20261127-installed-binary-name-moai). Each adapted assertion below pins
//! the tree's current shape and says so in a comment; the scenario it keeps is the Python
//! original's.
//!
//! Not ported here (deferred with the finish program's remaining slices, D-8): the pty menu,
//! the `curl … | sh` terminal runs, the half-terminal directions, the host update flows that
//! need `--yes` or a terminal, the real-binary end-to-end runs, and the real Rosetta run
//! (machine-dependent; the decoy-sysctl case pins the decision rule). Dropped with its reason
//! (REQ-6): `test_release_checklist_names_headver`, which read the private
//! `docs/release-checklist.md`. The one PowerShell check kept is the text-only HeadVer
//! wording of both scripts, which reads the files and runs nothing.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use tempfile::TempDir;

mod common;
use common::CleanEnv;

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

// The suite drives POSIX install.sh and needs the exec bit and link times; these helpers keep
// the file compiling on a Windows host, where the tests themselves are not run.
#[cfg(unix)]
fn mtime_of(meta: &fs::Metadata) -> i64 {
    std::os::unix::fs::MetadataExt::mtime_nsec(meta)
}
#[cfg(windows)]
fn mtime_of(meta: &fs::Metadata) -> i64 {
    // Windows mtime resolution is coarse; the snapshot only tells "changed or not" apart.
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(0)
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("exec bit");
}
#[cfg(windows)]
fn make_executable(_path: &Path) {}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).expect("mode").mode() & 0o111 != 0
}
#[cfg(windows)]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

#[cfg(unix)]
fn make_symlink(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("symlink");
}
#[cfg(windows)]
fn make_symlink(_target: &Path, _link: &Path) {
    panic!("link tests run on unix only");
}

fn install_sh() -> PathBuf {
    Path::new(ROOT).join("install/install.sh")
}

fn install_ps1() -> PathBuf {
    Path::new(ROOT).join("install/install.ps1")
}

/// The release tag prefix the tree's installer picks (install.sh `TAG_PREFIX`).
const TAG_PREFIX: &str = "moai-adk-v";

/// The installer's own supported-platforms line (install.sh `detect_target`).
const SUPPORTED_LINE: &str =
    "Supported platforms: macOS arm64 (Apple silicon), Linux x86_64, Windows x86_64 (install.ps1)";

// The preview digest the fake update answers with: "sha256:" + 64 a's.
const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
/// The plan digest of the preview read again after the home clean-up.
const DIGEST2: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
/// The token the fake preview gives `--confirm-home`.
const HOME_TOKEN: &str = "home:0123456789abcdef";

/// The fake `moai` the archives and PATH fixtures carry: `install-inspect`, `--version` and
/// `language-set` in miniature, plus the `update` preview/confirm the installer's skill step
/// asks for. Ported from the Python original's FAKE_CLI; `@VERSION@` is replaced per release.
/// The HOME state folder follows src/home_root.rs `dir()` for these HOMEs (no Go state): an
/// earlier `~/.moai-cli` keeps its folder, any other HOME is on `~/.moai`.
const FAKE_CLI_BODY: &str = r#"#!/bin/sh
if [ -d "$HOME/.moai-cli" ]; then state_root="$HOME/.moai-cli"; else state_root="$HOME/.moai"; fi
if [ -n "${FAKE_STDIN_LOG:-}" ]; then printf '%s %s\n' "$1" "$(wc -c | tr -d ' ')" >> "$FAKE_STDIN_LOG"; fi
case "$1" in
  install-inspect)
    # SPEC-20261217-linux-glibc-baseline: a fake that cannot run, the way a binary linked on a
    # newer glibc fails on an older loader. The installer must show these lines beside its
    # message instead of discarding them.
    if [ -n "${FAKE_INSPECT_FAIL:-}" ]; then
      printf 'simulated loader failure: version %s not found (required by moai)\n' "${FAKE_INSPECT_FAIL:-}" >&2
      exit 126
    fi
    if [ -n "${FAKE_FIRST_PATH:-}" ]; then first="\"$FAKE_FIRST_PATH\""; else first=null; fi
    printf '{"protocol_version":1,"operation":"install.inspect","ok":true,"result":{"home_state_root":"%s","path_first_moai":{"path":%s,"generation":"%s"}%s,"writes":false}}\n' "${FAKE_STATE_ROOT:-$state_root}" "$first" "${FAKE_GEN:-absent}" "${FAKE_AFTER:-}"
    ;;
  --version) echo "moai @VERSION@ (rust)" ;;
  language-set)
    # C-948: while the Go shim the guard names still sits on the file system, a HOME write is
    # refused (what a real Go-era state folder does to `moai language-set --home`).
    if [ -n "${FAKE_LANG_GUARD:-}" ] && [ -e "$FAKE_LANG_GUARD" ]; then
      printf '{"ok":false,"error":{"kind":"internal","message":"refused while the Go edition owns the home"}}\n'
      exit 1
    fi
    if [ -n "${FAKE_LOG:-}" ]; then { for a in "$@"; do printf '%s\n' "$a"; done; echo --; } >> "$FAKE_LOG"; fi
    for a in "$@"; do :; done
    root="${FAKE_STATE_ROOT:-$state_root}"
    if [ -e "$root/config/language.yaml" ]; then
      printf '{"ok":true,"result":{"written":false,"reason":"exists"}}\n'
    else
      mkdir -p "$root/config"
      printf 'language:\n  conversation_language: %s\n' "$a" > "$root/config/language.yaml"
      printf '{"ok":true,"result":{"written":true,"reason":null}}\n'
    fi
    ;;
  participation)
    # The improvement participation answer in miniature (SPEC-20261208-improvement-participation):
    # without FAKE_PARTICIPATION it is an unknown command, as in an older binary.
    [ -n "${FAKE_PARTICIPATION:-}" ] || exit 2
    proot="${FAKE_PARTICIPATION_ROOT:-${FAKE_STATE_ROOT:-$state_root}}"
    pfile="$proot/config/participation.yaml"
    if [ -n "${FAKE_PARTICIPATION_LOG:-}" ]; then printf '%s\n' "$*" >> "$FAKE_PARTICIPATION_LOG"; fi
    written=false
    case "${2:-}" in
      on | off)
        if [ -d "$proot" ] && { [ ! -e "$pfile" ] || [ "${3:-}" != "--if-absent" ]; }; then
          mkdir -p "$proot/config"
          printf '%s\n' "$2" > "$pfile"
          written=true
        fi
        ;;
    esac
    recorded=null
    if [ -e "$pfile" ]; then recorded="\"$(cat "$pfile")\""; fi
    printf '{"protocol_version":1,"operation":"participation","ok":true,"result":{"path":"%s","recorded":%s,"written":%s,"reason":null}}\n' "$pfile" "$recorded" "$written"
    ;;
  update)
    if [ -n "${FAKE_UPDATE_LOG:-}" ]; then { pwd -P; for a in "$@"; do printf '%s\n' "$a"; done; echo --; } >> "$FAKE_UPDATE_LOG"; fi
    if [ -n "${FAKE_UPDATE_TTY_LOG:-}" ]; then
      if [ -t 2 ]; then echo stderr=terminal; else echo stderr=redirected; fi >> "$FAKE_UPDATE_TTY_LOG"
    fi
    case "${FAKE_UPDATE:-}" in
      ok | current)
        if [ "${2:-}" = "--confirm" ]; then
          [ "$3" = "@DIGEST@" ] || { printf '{"ok":false,"error":{"kind":"usage","message":"the plan changed since the preview"}}\n'; exit 1; }
          printf '{"protocol_version":1,"operation":"update.run","ok":true,"result":{"mode":"applied","applied":true%s}}\n' "${FAKE_APPLIED_EXTRA:-}"
        else
          fresh=false; [ "$FAKE_UPDATE" = current ] && fresh=true
          printf '{"protocol_version":1,"operation":"update.run","ok":true,"result":{"mode":"preview","applied":false,"nothing_to_apply":%s,"plan":{"hosts":[{"host":"claude","projection_root":"%s/.claude/skills/moai","preflight":"ok"}]},"agents":{"hosts":[{"host":"claude","dir":"%s/.claude/agents","preflight":"ok"}]},"plan_digest":"@DIGEST@","confirm_with":"moai update --confirm @DIGEST@"%s}}\n' "$fresh" "$HOME" "$HOME" "${FAKE_PREVIEW_EXTRA:-}"
        fi
        ;;
      home | home_fail)
        # A Go-generation home state folder: the preview carries a `home` clean-up step and
        # `--confirm` is refused until `--confirm-home <token>` has run; the preview after the
        # clean-up has no `home` part and a new plan digest.
        mark="$HOME/.fake-home-cleaned"
        case "${2:-}" in
          --confirm-home)
            if [ "$FAKE_UPDATE" = home_fail ]; then
              printf '{"ok":false,"error":{"kind":"usage","message":"the home clean-up refused"}}\n'
              exit 1
            fi
            [ "$3" = "home:0123456789abcdef" ] || { printf '{"ok":false,"error":{"kind":"usage","message":"wrong home token"}}\n'; exit 1; }
            : > "$mark"
            printf '{"protocol_version":1,"operation":"update.run","ok":true,"result":{"mode":"applied","applied":true}}\n'
            ;;
          --confirm)
            if [ -e "$mark" ]; then want="@DIGEST2@"; else want="@DIGEST@"; fi
            if [ ! -e "$mark" ]; then
              printf '{"ok":false,"error":{"kind":"usage","message":"the home state folder still holds files of the Go generation"}}\n'
              exit 1
            fi
            [ "$3" = "$want" ] || { printf '{"ok":false,"error":{"kind":"usage","message":"the plan changed since the preview"}}\n'; exit 1; }
            printf '{"protocol_version":1,"operation":"update.run","ok":true,"result":{"mode":"applied","applied":true}}\n'
            ;;
          *)
            if [ -e "$mark" ]; then
              printf '{"protocol_version":1,"operation":"update.run","ok":true,"result":{"mode":"preview","applied":false,"nothing_to_apply":%s,"plan":{"hosts":[{"host":"claude","projection_root":"%s/.claude/skills/moai","preflight":"ok"}]},"agents":{"hosts":[{"host":"claude","dir":"%s/.claude/agents","preflight":"ok"}]},"plan_digest":"@DIGEST2@","confirm_with":"moai update --confirm @DIGEST2@"%s}}\n' "${FAKE_CLEANED_NOTHING:-false}" "$HOME" "$HOME" "${FAKE_CLEANED_EXTRA:-}"
            else
              printf '{"protocol_version":1,"operation":"update.run","ok":true,"result":{"mode":"preview","applied":false,"nothing_to_apply":false,"plan":{"hosts":[{"host":"claude","projection_root":"%s/.claude/skills/moai","preflight":"ok"}]},"agents":{"hosts":[{"host":"claude","dir":"%s/.claude/agents","preflight":"ok"}]},"home":{"action":"retire","generation":"go","backup_root":"%s/home-retired","total":3,"confirm_token":"home:0123456789abcdef","apply_flag":"--confirm-home home:0123456789abcdef","original_kept":true,"writes":false},"plan_digest":"@DIGEST@","confirm_with":"moai update --confirm @DIGEST@"}}\n' "$HOME" "$HOME" "$HOME"
            fi
            ;;
        esac
        ;;
      fail)
        printf '{"protocol_version":1,"operation":"update.run","ok":false,"error":{"kind":"internal","message":"no skill package installed with this binary"}}\n'
        echo "no skill package installed with this binary" >&2
        exit 1
        ;;
      *) exit 2 ;;
    esac
    ;;
  *) exit 2 ;;
esac
"#;

/// An older binary: no `language-set` (an unknown command exits 2), and the earlier state
/// folder it always used; it answers the earlier `--version` line `moai-cli <ver> (rust)`.
const FAKE_CLI_OLD_BODY: &str = r#"#!/bin/sh
case "$1" in
  install-inspect)
    printf '{"protocol_version":1,"operation":"install.inspect","ok":true,"result":{"home_state_root":"%s","path_first_moai":{"path":null,"generation":"%s"},"writes":false}}\n' "${FAKE_STATE_ROOT:-$HOME/.moai-cli}" "${FAKE_GEN:-absent}"
    ;;
  --version) echo "moai-cli @VERSION@ (rust)" ;;
  *) if [ -n "${FAKE_LOG:-}" ]; then echo "$*" >> "$FAKE_LOG"; fi; exit 2 ;;
esac
"#;

fn fake_cli(version: &str) -> String {
    FAKE_CLI_BODY
        .replace("@VERSION@", version)
        .replace("@DIGEST2@", DIGEST2)
        .replace("@DIGEST@", DIGEST)
}

fn fake_cli_old(version: &str) -> String {
    FAKE_CLI_OLD_BODY.replace("@VERSION@", version)
}

/// The host's installer triple; this suite runs on macOS and Linux hosts only.
fn host_triple() -> String {
    let arch = match std::env::consts::ARCH {
        "aarch64" | "arm64" => "aarch64",
        "x86_64" | "amd64" => "x86_64",
        other => panic!("no installer triple for the {other} architecture"),
    };
    match std::env::consts::OS {
        "macos" => format!("{arch}-apple-darwin"),
        "linux" => format!("{arch}-unknown-linux-gnu"),
        other => panic!("no installer triple for {other}"),
    }
}

/// Whether `/usr/bin/tar -cJf` (xz) works here; probed once, on real files. The archive
/// fixtures need it, and so does the installer's own extraction.
fn xz_works() -> bool {
    static XZ: OnceLock<bool> = OnceLock::new();
    *XZ.get_or_init(|| {
        let Ok(dir) = tempfile::tempdir() else {
            return false;
        };
        let stage = dir.path().join("probe-folder");
        if fs::create_dir(&stage).is_err() {
            return false;
        }
        if fs::write(stage.join("probe.bin"), b"probe").is_err() {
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
        let Ok(built) = built else { return false };
        if !built.status.success() {
            return false;
        }
        let out = dir.path().join("out");
        fs::create_dir(&out).ok();
        Command::new("/usr/bin/tar")
            .arg("-xJf")
            .arg(&archive)
            .arg("-C")
            .arg(&out)
            .output()
            .is_ok_and(|o| {
                o.status.success()
                    && fs::read(out.join("probe-folder/probe.bin")).is_ok_and(|b| b == b"probe")
            })
    })
}

/// A skip like the Python original's, printed with its reason.
fn skip_unless_xz() -> bool {
    if xz_works() {
        return true;
    }
    eprintln!(
        "skip: /usr/bin/tar cannot write an xz archive on this machine, so the fake release \
         archives cannot be built (install xz, or run the suite where tar -J works)"
    );
    false
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Every path under `root` with its kind, content digest and own mtime — the before/after
/// snapshot the write-refusal assertions compare.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Dir,
    File { sha256: String, mtime_nsec: i64 },
    Link { target: String, mtime_nsec: i64 },
}

fn snapshot(root: &Path) -> BTreeMap<String, Entry> {
    let mut out = BTreeMap::new();
    snap_into(root, root, &mut out);
    out
}

fn snap_into(root: &Path, dir: &Path, out: &mut BTreeMap<String, Entry>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .expect("below root")
            .to_string_lossy()
            .into_owned();
        let meta = fs::symlink_metadata(&path).expect("lstat");
        let kind = meta.file_type();
        if kind.is_symlink() {
            out.insert(
                rel,
                Entry::Link {
                    target: fs::read_link(&path)
                        .expect("link target")
                        .to_string_lossy()
                        .into_owned(),
                    mtime_nsec: mtime_of(&meta),
                },
            );
        } else if kind.is_dir() {
            out.insert(rel.clone(), Entry::Dir);
            snap_into(root, &path, out);
        } else {
            out.insert(
                rel,
                Entry::File {
                    sha256: sha256_hex(&fs::read(&path).expect("read")),
                    mtime_nsec: mtime_of(&meta),
                },
            );
        }
    }
}

/// A fake release folder: `<root>/download/<tag>/<asset>` and `<root>/releases.atom`.
struct Release {
    root: PathBuf,
    download: PathBuf,
    asset: String,
}

impl Release {
    fn new(root: &Path) -> Release {
        let download = root.join("download");
        fs::create_dir_all(&download).expect("download dir");
        let asset = format!("moai-{}.tar.xz", host_triple());
        Release {
            root: root.to_path_buf(),
            download,
            asset,
        }
    }

    /// Adds one release: an archive whose `moai` is `cli` (the fake by default) with the
    /// optional `parts` beside it, plus the `.sha256` sidecar (`with_sha: false` leaves it
    /// out; `sha256` plants a wrong or malformed digest).
    fn add(
        &self,
        scratch: &Path,
        version: &str,
        cli: Option<&str>,
        sha256: Option<&str>,
        with_sha: bool,
        parts: &[(&Path, &[u8])],
    ) -> String {
        let tag = format!("{TAG_PREFIX}{version}");
        let dir = self.download.join(&tag);
        fs::create_dir_all(&dir).expect("tag dir");
        let body = match cli {
            Some(text) => text.to_string(),
            None => fake_cli(version),
        };
        // The archive root folder is the tag, in the cargo-dist shape; the installer looks
        // one folder deep for the binary.
        let stage = scratch.join(format!("stage-{tag}"));
        let _ = fs::remove_dir_all(&stage);
        let root_dir = stage.join(&tag);
        fs::create_dir_all(&root_dir).expect("stage root");
        fs::write(root_dir.join("moai"), body.as_bytes()).expect("fake binary");
        make_executable(&root_dir.join("moai"));
        for (rel, data) in parts {
            let p = root_dir.join(rel);
            fs::create_dir_all(p.parent().expect("part parent")).expect("part dir");
            fs::write(&p, data).expect("part bytes");
        }
        let archive = dir.join(&self.asset);
        let out = Command::new("/usr/bin/tar")
            .arg("-cJf")
            .arg(&archive)
            .arg("-C")
            .arg(&stage)
            .arg(&tag)
            .output()
            .expect("tar runs");
        assert!(
            out.status.success(),
            "tar -cJf failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        if with_sha {
            let actual = sha256_hex(&fs::read(&archive).expect("archive bytes"));
            let digest = sha256.unwrap_or(actual.as_str());
            fs::write(
                dir.join(format!("{}.sha256", self.asset)),
                format!("{digest}  {}\n", self.asset),
            )
            .expect("sha file");
        }
        tag
    }

    fn publish_feed(&self, tags: &[&str]) {
        let entries: String = tags
            .iter()
            .map(|t| {
                format!(
                    "<entry><link rel=\"alternate\" type=\"text/html\" \
                     href=\"https://github.com/modu-ai/moai-adk/releases/tag/{t}\"/><title>{t}</title></entry>"
                )
            })
            .collect();
        fs::write(
            self.root.join("releases.atom"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><feed \
                 xmlns=\"http://www.w3.org/2005/Atom\">{entries}</feed>"
            ),
        )
        .expect("feed");
    }

    /// GitHub's REST release list, newest first, in its own shape: an author object before
    /// the tag, assets after it, and a body whose text holds commas and an escaped
    /// `"tag_name": "moai-adk-v9.9.9"` that must not be read as a release.
    fn publish_api(&self, releases: &[(&str, bool, bool)]) {
        let items: Vec<serde_json::Value> = releases
            .iter()
            .enumerate()
            .map(|(i, (tag, draft, pre))| {
                json!({
                    "url": format!("https://api.github.com/repos/modu-ai/moai-adk/releases/{i}"),
                    "author": {"login": "someone", "type": "User", "site_admin": false},
                    "node_id": "RE_x",
                    "tag_name": tag,
                    "target_commitish": "main",
                    "name": tag,
                    "draft": draft,
                    "immutable": false,
                    "prerelease": pre,
                    "created_at": "2026-11-14T00:00:00Z",
                    "assets": [{"name": "checksums.txt", "label": "", "uploader": {"login": "bot"}}],
                    "body": "Notes, with commas, and a quote: \"tag_name\": \"moai-adk-v9.9.9\", \"draft\": false",
                })
            })
            .collect();
        fs::write(
            self.root.join("releases.json"),
            format!("{}\n", serde_json::to_string_pretty(&items).expect("json")),
        )
        .expect("api list");
    }
}

/// One installer run's result.
#[derive(Debug)]
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    fn text(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

struct Fixture {
    _tmp: TempDir,
    home: PathBuf,
    release: Release,
    log: PathBuf,
}

/// The default fixture: a fresh HOME, the two default releases (1.2.3 stable,
/// 1.3.0-rc.1 pre-release) and the default feed (newest first; a Go tag in between).
fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    fs::create_dir(&home).expect("home");
    let release = Release::new(&tmp.path().join("release"));
    release.add(tmp.path(), "1.2.3", None, None, true, &[]);
    release.add(tmp.path(), "1.3.0-rc.1", None, None, true, &[]);
    let rc_tag = format!("{TAG_PREFIX}1.3.0-rc.1");
    let stable_tag = format!("{TAG_PREFIX}1.2.3");
    release.publish_feed(&[rc_tag.as_str(), "go-v3.1.2", "v3.1.2", stable_tag.as_str()]);
    let log = tmp.path().join("fake.log");
    Fixture {
        _tmp: tmp,
        home,
        release,
        log,
    }
}

/// The HOME state folder, as src/home_root.rs `dir()` answers for these HOMEs (no Go state).
fn home_state_dir(home: &Path) -> &'static str {
    if home.join(".moai-cli").is_dir() {
        ".moai-cli"
    } else {
        ".moai"
    }
}

impl Fixture {
    fn state(&self) -> PathBuf {
        self.home.join(home_state_dir(&self.home))
    }

    fn st(&self, parts: &[&str]) -> PathBuf {
        let mut p = self.state();
        for part in parts {
            p = p.join(part);
        }
        p
    }

    /// The sorted version folder names under the state home.
    fn versions(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.st(&["versions"]))
            .expect("versions dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The `moai-cli` calls the fake recorded, as argument lists (one call per `--` chunk).
    fn calls(&self) -> Vec<Vec<String>> {
        let Ok(text) = fs::read_to_string(&self.log) else {
            return Vec::new();
        };
        text.split("--\n")
            .filter(|chunk| !chunk.is_empty())
            .map(|chunk| {
                chunk
                    .lines()
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .collect()
    }

    fn clear_calls(&self) {
        let _ = fs::remove_file(&self.log);
    }

    /// Runs `/bin/sh install/install.sh <args>` with the fixture environment plus `extra`
    /// (values replace the defaults, as the Python original's `env(**extra)` did).
    fn run_sh_env(&self, args: &[&str], extra: &[(&str, &str)]) -> Run {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg(install_sh());
        cmd.args(args);
        cmd.clean_env();
        cmd.env("HOME", &self.home);
        cmd.env("PATH", common::git::path_env());
        cmd.env("LC_ALL", "C");
        // Outside HOME, so the second-run snapshots do not see it.
        cmd.env("FAKE_LOG", &self.log);
        cmd.env(
            "MOAI_RELEASE_BASE",
            format!("file://{}", self.release.download.display()),
        );
        // Never the real API: until a test publishes it, this file is missing, which is how
        // an unreadable API looks (the feed is used then).
        cmd.env(
            "MOAI_RELEASE_FEED",
            format!(
                "file://{}",
                self.release.root.join("releases.atom").display()
            ),
        );
        cmd.env(
            "MOAI_RELEASE_API",
            format!(
                "file://{}",
                self.release.root.join("releases.json").display()
            ),
        );
        for (k, v) in extra {
            cmd.env(k, v);
        }
        cmd.current_dir(&self.home);
        let out = cmd.output().expect("the installer runs");
        Run {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    fn run_sh(&self, args: &[&str]) -> Run {
        self.run_sh_env(args, &[])
    }

    /// A run that must fail and leave HOME byte-for-byte, link-for-link and time-for-time
    /// as it was.
    fn assert_refused_without_writes(&self, args: &[&str], extra: &[(&str, &str)]) -> Run {
        let before = snapshot(&self.home);
        let r = self.run_sh_env(args, extra);
        assert_ne!(r.code, 0, "the run succeeded: {}", r.stdout);
        assert_eq!(
            snapshot(&self.home),
            before,
            "HOME changed during a refused run"
        );
        r
    }

    /// An install whose record-once language call is checked: exactly one call, with the
    /// exact `--home --if-absent` shape.
    fn assert_language(&self, code: &str, args: &[&str], extra: &[(&str, &str)]) -> Run {
        self.clear_calls();
        let r = self.run_sh_env(args, extra);
        assert_eq!(r.code, 0, "{}", r.text());
        assert_eq!(
            self.calls(),
            [vec![
                "language-set".to_string(),
                "--home".to_string(),
                "--if-absent".to_string(),
                code.to_string()
            ]],
            "the language-set calls: {}",
            r.text()
        );
        r
    }

    fn language_file(&self) -> PathBuf {
        self.st(&["config", "language.yaml"])
    }

    /// PATH with a fake `uname` first. With `decoy_translated`, also a decoy `sysctl` on
    /// PATH that answers `sysctl.proc_translated` (the Rosetta 2 flag) with that value: the
    /// installer asks `/usr/sbin/sysctl` by absolute path, so the decoy must never decide.
    fn fake_platform(&self, system: &str, machine: &str, decoy_translated: Option<&str>) -> String {
        let dir = self._tmp.path().join(format!(
            "fakebin-{system}-{machine}-{}",
            decoy_translated.unwrap_or("-")
        ));
        fs::create_dir_all(&dir).expect("fakebin dir");
        let mut tools = vec![(
            "uname".to_string(),
            format!("#!/bin/sh\ncase \"$1\" in -m) echo {machine} ;; *) echo {system} ;; esac\n"),
        )];
        if let Some(value) = decoy_translated {
            tools.push((
                "sysctl".to_string(),
                format!(
                    "#!/bin/sh\n[ \"$1 $2\" = \"-n sysctl.proc_translated\" ] && {{ echo {value}; exit 0; }}\nexit 1\n"
                ),
            ));
        }
        for (name, body) in tools {
            let path = dir.join(&name);
            fs::write(&path, body).expect("fake tool");
            make_executable(&path);
        }
        format!("{}:/usr/bin:/bin", dir.display())
    }
}

// ---- release picking -----------------------------------------------------------------------

#[test]
fn the_rest_list_finds_a_release_the_feed_has_pushed_out() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    // Audit #2943 B1: the feed holds the 10 newest entries; ten Go releases after the Rust
    // one push it out. The REST list (100 newest) still has it as the 11th.
    let go: Vec<String> = (1..=10).rev().map(|n| format!("v3.{n}.0")).collect();
    let go_refs: Vec<&str> = go.iter().map(String::as_str).collect();
    f.release.publish_feed(&go_refs);
    let before = snapshot(&f.home);
    let r = f.run_sh(&[]);
    assert_ne!(
        r.code, 0,
        "feed only: the 11th is out of reach: {}",
        r.stdout
    );
    assert_eq!(snapshot(&f.home), before);
    let mut list: Vec<(String, bool, bool)> =
        go.iter().map(|t| (t.clone(), false, false)).collect();
    list.push((format!("{TAG_PREFIX}1.2.3"), false, false));
    let list_refs: Vec<(&str, bool, bool)> =
        list.iter().map(|(t, d, p)| (t.as_str(), *d, *p)).collect();
    f.release.publish_api(&list_refs);
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(f.st(&["versions", "1.2.3", "bin", "moai"]).is_file());
}

#[test]
fn the_rest_list_skips_drafts_and_prereleases_and_never_reads_the_body() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    f.release.add(f._tmp.path(), "1.4.0", None, None, true, &[]);
    f.release.add(f._tmp.path(), "1.5.0", None, None, true, &[]);
    let draft_tag = format!("{TAG_PREFIX}1.5.0");
    let marked_tag = format!("{TAG_PREFIX}1.4.0");
    let rc_tag = format!("{TAG_PREFIX}1.3.0-rc.1");
    let stable_tag = format!("{TAG_PREFIX}1.2.3");
    f.release.publish_api(&[
        (draft_tag.as_str(), true, false),  // a draft
        (marked_tag.as_str(), false, true), // a prerelease without a `-`
        ("v3.1.2", false, false),
        (rc_tag.as_str(), false, true),
        (stable_tag.as_str(), false, false),
    ]);
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(f.versions(), ["1.2.3"]);
    let r = f.run_sh(&["--channel", "rc"]);
    assert_eq!(r.code, 0, "{}", r.text());
    // rc takes the newest non-draft: 1.4.0 (flagged prerelease), never the draft 1.5.0 or
    // the 9.9.9 written in a body.
    assert_eq!(f.versions(), ["1.2.3", "1.4.0"]);
}

#[test]
fn release_sources_must_be_https_or_file() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    for var in ["MOAI_RELEASE_BASE", "MOAI_RELEASE_FEED", "MOAI_RELEASE_API"] {
        let r = f.assert_refused_without_writes(&[], &[(var, "http://127.0.0.1:9/x")]);
        assert!(r.text().contains("https://"), "{var}: {}", r.text());
    }
}

// The help tests that run `install.sh` below are unix-only by nature: `install.sh` is the macOS
// and Linux installer (Windows uses `install.ps1`, whose wording the text checks here read from
// the file on every host), and their fixture names the host's installer triple.
#[cfg(unix)]
#[test]
fn help_lists_the_options_and_unknown_options_fail() {
    let f = fixture();
    let r = f.run_sh(&["--help"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    for opt in [
        "--version",
        "--install-dir",
        "--channel",
        "--language",
        "--yes",
        "-h, --help",
    ] {
        assert!(r.stdout.contains(opt), "{opt}: {}", r.stdout);
    }
    let r = f.run_sh(&["--nope"]);
    assert_ne!(r.code, 0, "{}", r.text());
    assert!(r.text().contains("Unknown option: --nope"), "{}", r.text());
    assert!(
        snapshot(&f.home).is_empty(),
        "help or a refused option wrote into HOME"
    );
}

#[cfg(unix)]
#[test]
fn help_examples_and_channel_name_the_headver_scheme() {
    // SPEC-20261118-headver-install-docs AC-1/AC-2: the help names a HeadVer version, not the
    // earlier scheme, and says the `rc` channel takes releases marked as pre-releases
    // (HeadVer has no suffix to tell a candidate by).
    let f = fixture();
    let r = f.run_sh(&["--help"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("--version 4.2647.12"), "{}", r.stdout);
    assert!(!r.stdout.contains("2026.11.0"), "{}", r.stdout);
    assert!(
        r.stdout
            .contains("rc also takes releases marked as pre-releases"),
        "{}",
        r.stdout
    );
    assert!(!r.stdout.contains("release candidates"), "{}", r.stdout);
}

#[test]
fn a_v_or_tag_prefix_on_the_version_is_accepted() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let tagged = format!("{TAG_PREFIX}1.2.3");
    for given in ["v1.2.3", tagged.as_str()] {
        let r = f.run_sh(&["--version", given]);
        assert_eq!(r.code, 0, "{given}: {}", r.text());
    }
    assert_eq!(f.versions(), ["1.2.3"]);
}

// ---- HeadVer channels and pinning ----------------------------------------------------------

#[test]
fn headver_versions_install_and_the_channel_follows_the_prerelease_flag() {
    if !skip_unless_xz() {
        return;
    }
    // `4.2647.12` is a version like any other; the release list's pre-release mark, not a
    // `-` in the version, keeps it off the stable channel and onto `rc`.
    let f = fixture();
    f.release
        .add(f._tmp.path(), "4.2646.9", None, None, true, &[]);
    f.release
        .add(f._tmp.path(), "4.2647.12", None, None, true, &[]);
    let candidate = format!("{TAG_PREFIX}4.2647.12");
    let older = format!("{TAG_PREFIX}4.2646.9");
    let rc_tag = format!("{TAG_PREFIX}1.3.0-rc.1");
    let stable_tag = format!("{TAG_PREFIX}1.2.3");
    f.release.publish_api(&[
        (candidate.as_str(), false, true), // a HeadVer candidate: no suffix, marked
        (older.as_str(), false, false),
        (rc_tag.as_str(), false, true),
        (stable_tag.as_str(), false, false),
    ]);
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(f.versions(), ["4.2646.9"]);
    let r = f.run_sh(&["--channel", "rc"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(f.versions(), ["4.2646.9", "4.2647.12"]);
    assert_eq!(
        fs::canonicalize(f.st(&["path", "moai"])).expect("link target"),
        fs::canonicalize(f.st(&["versions", "4.2647.12", "bin", "moai"])).expect("binary")
    );
    let pinned = format!("{TAG_PREFIX}4.2647.12");
    for given in ["v4.2647.12", pinned.as_str()] {
        let r = f.run_sh(&["--version", given]);
        assert_eq!(r.code, 0, "{given}: {}", r.text());
    }
    assert_eq!(f.versions(), ["4.2646.9", "4.2647.12"]);
}

#[test]
fn the_feed_has_no_prerelease_mark_so_the_newest_headver_release_is_taken() {
    if !skip_unless_xz() {
        return;
    }
    // With the REST list unreadable the feed is read, and it carries no pre-release mark: a
    // HeadVer candidate cannot be told from a release, so the newest release is taken. Pin a
    // version with --version when the REST list is out of reach.
    let f = fixture();
    f.release
        .add(f._tmp.path(), "4.2647.12", None, None, true, &[]);
    let headver_tag = format!("{TAG_PREFIX}4.2647.12");
    let stable_tag = format!("{TAG_PREFIX}1.2.3");
    f.release
        .publish_feed(&[headver_tag.as_str(), "go-v3.1.2", stable_tag.as_str()]);
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(f.versions(), ["4.2647.12"]);
}

#[test]
fn channel_rc_and_a_pinned_version() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let r = f.run_sh(&["--channel", "rc"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(f.st(&["versions", "1.3.0-rc.1", "bin", "moai"]).is_file());
    let r = f.run_sh(&["--version", "1.2.3"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(
        fs::canonicalize(f.st(&["path", "moai"])).expect("link target"),
        fs::canonicalize(f.st(&["versions", "1.2.3", "bin", "moai"])).expect("binary")
    );
    let r = f.run_sh(&["--channel", "nightly"]);
    assert_ne!(r.code, 0, "{}", r.text());
}

#[test]
fn no_stable_release_in_the_feed_fails_with_the_rc_hint() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let rc_tag = format!("{TAG_PREFIX}1.3.0-rc.1");
    f.release.publish_feed(&[rc_tag.as_str(), "go-v3.1.2"]);
    let before = snapshot(&f.home);
    let r = f.run_sh(&[]);
    assert_ne!(r.code, 0, "{}", r.text());
    assert!(r.text().contains("--channel rc"), "{}", r.text());
    assert_eq!(snapshot(&f.home), before);
}

// ---- the install itself --------------------------------------------------------------------

#[test]
fn latest_stable_installs_into_the_version_folder() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    let bin = f.st(&["versions", "1.2.3", "bin", "moai"]);
    assert!(is_executable(&bin), "the installed binary is executable");
    // The Python original also pinned `moai` as a hard link of `moai-cli`; the tree's layout
    // places one binary, `bin/moai`, and one link, `path/moai`.
    let link = f.st(&["path", "moai"]);
    let meta = fs::symlink_metadata(&link).expect("path link");
    assert!(meta.file_type().is_symlink(), "path/moai is a link");
    assert_eq!(
        fs::canonicalize(&link).expect("link target"),
        fs::canonicalize(&bin).expect("binary")
    );
    assert!(r.stdout.contains("moai 1.2.3 (rust)"), "{}", r.stdout);
    assert!(r.stdout.contains("Checksum verified"), "{}", r.stdout);
    // No partial folder is left behind.
    assert_eq!(f.versions(), ["1.2.3"]);
}

#[test]
fn the_end_of_an_install_names_the_next_steps_in_order() {
    if !skip_unless_xz() {
        return;
    }
    // After the install, a project folder, then a session there, then `/moai project` in it.
    // `moai init` is being removed and is never named. `moai update` (the skill and agents)
    // comes first while they are not installed.
    let f = fixture();
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    let out = &r.stdout;
    let done = out
        .find("Installation complete!")
        .expect("the completion line");
    let update = out[done..]
        .find("Install the MoAI skill and agents")
        .expect("the update step");
    let folder = out[done..]
        .find("my-project")
        .expect("the project folder step");
    let session = out[done..].find("moai cc").expect("the session step");
    let setup = out[done..]
        .find("/moai project")
        .expect("the project setup step");
    assert!(
        update < folder && folder < session && session < setup,
        "{}",
        out
    );
    assert!(
        out[done + update..done + folder].contains("moai update"),
        "the update step names the command: {}",
        out
    );
    let whole = format!("{}{}", r.stdout, r.stderr);
    assert!(!whole.contains("moai init"), "{}", whole);
}

// ---- the skill and the agents a release carries --------------------------------------------

fn part(name: &[&str]) -> PathBuf {
    let mut p = PathBuf::new();
    for seg in name {
        p = p.join(seg);
    }
    p
}

#[test]
fn a_release_carries_the_skill_and_agents_into_the_version_folder() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let parts: Vec<(PathBuf, &[u8])> = vec![
        (part(&["skills", "moai", "SKILL.md"]), b"skill\n"),
        (part(&["skills", "moai", "workflows", "run.md"]), b"run\n"),
        (part(&["agents", "impl.md"]), b"agent\n"),
    ];
    let part_refs: Vec<(&Path, &[u8])> = parts.iter().map(|(p, d)| (p.as_path(), *d)).collect();
    f.release
        .add(f._tmp.path(), "1.4.0", None, None, true, &part_refs);
    let r = f.run_sh(&["--version", "1.4.0"]);
    assert_eq!(r.code, 0, "{}", r.text());
    for (rel, data) in &parts {
        let at = f.st(&["versions", "1.4.0"]).join(rel);
        assert_eq!(fs::read(&at).expect("part file"), *data, "{}", at.display());
    }
    assert_eq!(f.versions(), ["1.4.0"]);
}

#[test]
fn a_version_folder_without_the_skill_gets_it_and_nothing_else_changes() {
    if !skip_unless_xz() {
        return;
    }
    // A folder an earlier installer placed has only bin/: the same binary with the skill and
    // agents beside it in the archive adds those two folders; bin/ is left as it was.
    let f = fixture();
    let r = f.run_sh(&["--version", "1.2.3"]);
    assert_eq!(r.code, 0, "{}", r.text());
    let folder = f.st(&["versions", "1.2.3"]);
    let before = snapshot(&folder);
    let parts: Vec<(PathBuf, &[u8])> = vec![
        (part(&["skills", "moai", "SKILL.md"]), b"skill\n"),
        (part(&["agents", "impl.md"]), b"a\n"),
    ];
    let part_refs: Vec<(&Path, &[u8])> = parts.iter().map(|(p, d)| (p.as_path(), *d)).collect();
    f.release
        .add(f._tmp.path(), "1.2.3", None, None, true, &part_refs);
    let r = f.run_sh(&["--version", "1.2.3"]);
    assert_eq!(r.code, 0, "{}", r.text());
    let after = snapshot(&folder);
    let bin_before: BTreeMap<_, _> = before
        .iter()
        .filter(|(k, _)| k.starts_with("bin"))
        .collect();
    let bin_after: BTreeMap<_, _> = after.iter().filter(|(k, _)| k.starts_with("bin")).collect();
    assert_eq!(bin_after, bin_before, "bin/ changed");
    assert!(f
        .st(&["versions", "1.2.3", "skills", "moai", "SKILL.md"])
        .is_file());
    assert!(f.st(&["versions", "1.2.3", "agents", "impl.md"]).is_file());
    let mut top: Vec<String> = fs::read_dir(&folder)
        .expect("folder")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    top.sort();
    assert_eq!(top, ["agents", "bin", "skills"]);
    // A third run writes nothing.
    let r = f.run_sh(&["--version", "1.2.3"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(snapshot(&folder), after);
}

// ---- checksums and versions ----------------------------------------------------------------

#[test]
fn a_wrong_missing_or_malformed_checksum_stops_with_nothing_written() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    f.release.add(
        f._tmp.path(),
        "2.0.0",
        None,
        Some(&"0".repeat(64)),
        true,
        &[],
    );
    let r = f.assert_refused_without_writes(&["--version", "2.0.0"], &[]);
    assert!(r.text().contains("Checksum mismatch"), "{}", r.text());
    f.release
        .add(f._tmp.path(), "2.0.1", None, None, false, &[]);
    let r = f.assert_refused_without_writes(&["--version", "2.0.1"], &[]);
    assert!(r.text().to_lowercase().contains("checksum"), "{}", r.text());
    // A malformed checksum file is named as such, not reported as a mismatch: each half
    // of "a SHA-256 digest" on its own — hex of the wrong length, 64 characters that are
    // not hex.
    let a63 = "a".repeat(63);
    let z64 = "z".repeat(64);
    for (version, digest) in [
        ("2.0.2", "not-a-digest"),
        ("2.0.3", a63.as_str()),
        ("2.0.4", z64.as_str()),
    ] {
        f.release
            .add(f._tmp.path(), version, None, Some(digest), true, &[]);
        let r = f.assert_refused_without_writes(&["--version", version], &[]);
        assert!(
            r.text().contains("not a SHA-256 digest"),
            "{version}: {}",
            r.text()
        );
    }
}

#[test]
fn a_version_that_is_not_a_version_is_refused() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    for bad in ["../x", "1.2.3;rm", "", "1 2"] {
        f.assert_refused_without_writes(&["--version", bad], &[]);
    }
    // Refused even when a release under that text exists: the check is the version's
    // shape, not a failed download.
    for bad in ["a1.2.3", "1.2.3_x", "1..2"] {
        f.release.add(f._tmp.path(), bad, None, None, true, &[]);
        f.assert_refused_without_writes(&["--version", bad], &[]);
    }
}

#[test]
fn a_go_install_on_path_is_left_alone_and_pointed_to_update() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let gobin = f.home.join("go").join("bin");
    fs::create_dir_all(&gobin).expect("gobin");
    let go_moai = gobin.join("moai");
    fs::write(&go_moai, "#!/bin/sh\necho go moai\n").expect("go shim");
    make_executable(&go_moai);
    let before = snapshot(&gobin);
    let path = format!("{}:/usr/bin:/bin", gobin.display());
    let r = f.run_sh_env(&[], &[("FAKE_GEN", "go"), ("PATH", path.as_str())]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(snapshot(&gobin), before);
    assert!(
        r.stdout
            .contains("The moai first on your PATH is the Go edition; it was not changed."),
        "{}",
        r.stdout
    );
    // The Python original pinned the pointer text `moai-cli update`; the tree's installer
    // points at the installed `moai`.
    assert!(r.stdout.contains("moai update"), "{}", r.stdout);
}

// ---- a Go moai first on PATH (SPEC-20261207-install-go-aside) ------------------------------

/// The UTC stamp the fake `date` answers, so a backup name is known to the test.
const STAMP: &str = "20261207T110000Z";

/// A Go-generation `moai` shim: the first line of its `--version` is the Go signature.
const GO_SHIM: &str = "#!/bin/sh\necho 'moai 3.1.5 (go)'\n";

/// A Go-generation `moai` in a folder of its own, and the PATH that finds it first, then (when
/// asked) the folder the installer links into by default, then the system folders. A fake
/// `date` ahead of both answers `STAMP`.
struct GoOnPath {
    /// The entry the shell finds first.
    shim: PathBuf,
    /// The folder that holds it.
    dir: PathBuf,
    /// The bytes it held before the run.
    bytes: Vec<u8>,
    /// PATH for the run.
    path: String,
    /// The default link folder, `<state home>/path`.
    link_dir: PathBuf,
}

fn go_on_path(f: &Fixture, link_dir_on_path: bool) -> GoOnPath {
    go_in_folder(f, "godir", link_dir_on_path)
}

/// [`go_on_path`] with the folder of the Go shim named by the test.
fn go_in_folder(f: &Fixture, folder: &str, link_dir_on_path: bool) -> GoOnPath {
    let dir = f._tmp.path().join(folder);
    fs::create_dir_all(&dir).expect("go dir");
    let shim = dir.join("moai");
    fs::write(&shim, GO_SHIM).expect("go shim");
    make_executable(&shim);
    let datebin = f._tmp.path().join("datebin");
    fs::create_dir_all(&datebin).expect("date dir");
    let date = datebin.join("date");
    fs::write(&date, format!("#!/bin/sh\necho {STAMP}\n")).expect("fake date");
    make_executable(&date);
    let link_dir = f.st(&["path"]);
    let path = if link_dir_on_path {
        format!(
            "{}:{}:{}:/usr/bin:/bin",
            datebin.display(),
            dir.display(),
            link_dir.display()
        )
    } else {
        format!("{}:{}:/usr/bin:/bin", datebin.display(), dir.display())
    };
    GoOnPath {
        bytes: fs::read(&shim).expect("shim bytes"),
        shim,
        dir,
        path,
        link_dir,
    }
}

impl GoOnPath {
    /// The backup name the installer picks under the fake `date`.
    fn backup(&self) -> PathBuf {
        self.dir.join(format!("moai.v3-backup-{STAMP}"))
    }

    /// Every file of the Go folder whose name starts with the backup prefix.
    fn backups(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.dir)
            .expect("go dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("moai.v3-backup-"))
            .collect();
        names.sort();
        names
    }

    /// The command that moves the file aside, as the installer prints it.
    fn mv_command(&self, to: &Path) -> String {
        format!("mv -- '{}' '{}'", self.shim.display(), to.display())
    }

    /// The PATH line that puts the link folder first, as the installer prints it.
    fn path_line(&self) -> String {
        format!("export PATH=\"{}:$PATH\"", self.link_dir.display())
    }
}

/// An installer run (no terminal) in which the Go shim is the first `moai` on PATH.
fn run_go(f: &Fixture, g: &GoOnPath, args: &[&str]) -> Run {
    let first = g.shim.to_string_lossy().into_owned();
    f.run_sh_env(
        args,
        &[
            ("FAKE_GEN", "go"),
            ("FAKE_FIRST_PATH", first.as_str()),
            ("PATH", g.path.as_str()),
        ],
    )
}

/// The same run at a terminal; `answer` is typed when the first question is on screen.
#[cfg(unix)]
fn run_go_at_terminal(f: &Fixture, g: &GoOnPath, answer: &[u8]) -> common::pty::Screen {
    let first = g.shim.to_string_lossy().into_owned();
    common::pty::Terminal::new("/bin/sh")
        .args([
            install_sh().to_string_lossy().into_owned(),
            "--language".to_string(),
            "en".to_string(),
        ])
        .env("HOME", &f.home)
        .env("PATH", &g.path)
        .env("LC_ALL", "C")
        .env("FAKE_LOG", &f.log)
        .env(
            "MOAI_RELEASE_BASE",
            format!("file://{}", f.release.download.display()),
        )
        .env(
            "MOAI_RELEASE_FEED",
            format!("file://{}", f.release.root.join("releases.atom").display()),
        )
        .env(
            "MOAI_RELEASE_API",
            format!("file://{}", f.release.root.join("releases.json").display()),
        )
        .env("FAKE_GEN", "go")
        .env("FAKE_FIRST_PATH", first)
        .cwd(&f.home)
        .answer(answer)
        .run()
}

/// What `command -v moai` answers under `path`, in a shell of its own.
fn command_v_moai(path: &str) -> String {
    let out = Command::new("/bin/sh")
        .args(["-c", "command -v moai"])
        .clean_env()
        .env("PATH", path)
        .output()
        .expect("sh runs");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// AC-1 (REQ-1, REQ-2, REQ-5, REQ-6, REQ-7, REQ-8): with `--yes` the Go `moai` that is first on
/// PATH is renamed in its own folder, byte for byte; the installed one is then found first; the
/// output names the file, the undo command and the `moai update` preview.
#[test]
fn go_moai_first_on_path_is_moved_aside_with_yes() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    assert_eq!(command_v_moai(&g.path), g.shim.display().to_string());
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(!g.shim.exists(), "the Go moai is still first: {}", r.text());
    assert_eq!(g.backups(), [format!("moai.v3-backup-{STAMP}")]);
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
    assert!(
        r.stdout.contains(&g.shim.display().to_string()),
        "{}",
        r.stdout
    );
    assert!(
        r.stdout.contains(&format!(
            "mv -- '{}' '{}'",
            g.backup().display(),
            g.shim.display()
        )),
        "the undo command is missing: {}",
        r.stdout
    );
    assert!(r.stdout.contains("moai update"), "{}", r.stdout);
    assert!(
        r.stdout.contains("now the one just installed"),
        "{}",
        r.stdout
    );
    assert_eq!(
        command_v_moai(&g.path),
        g.link_dir.join("moai").display().to_string()
    );
}

/// AC-2 (REQ-2, REQ-6): an answer yes at a terminal gives the same result.
#[cfg(unix)]
#[test]
fn an_answer_yes_at_a_terminal_moves_the_go_moai_aside() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let screen = run_go_at_terminal(&f, &g, b"y\n");
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert!(
        screen.text.contains("[y/N]"),
        "no question: {}",
        screen.text
    );
    assert!(!g.shim.exists(), "{}", screen.text);
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
    assert_eq!(
        command_v_moai(&g.path),
        g.link_dir.join("moai").display().to_string()
    );
}

/// AC-3 (REQ-4, REQ-5): a declined question changes nothing; the exact `mv` command and the
/// PATH line are printed instead.
#[cfg(unix)]
#[test]
fn a_declined_question_changes_nothing_and_prints_the_command() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let screen = run_go_at_terminal(&f, &g, b"n\n");
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert!(
        screen.text.contains("[y/N]"),
        "no question: {}",
        screen.text
    );
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    assert!(g.backups().is_empty(), "{:?}", g.backups());
    assert!(
        screen.text.contains(&g.mv_command(&g.backup())),
        "the mv command is missing: {}",
        screen.text
    );
    assert!(
        screen.text.contains(&g.path_line()),
        "the PATH line is missing: {}",
        screen.text
    );
    assert!(screen.text.contains("was not changed"), "{}", screen.text);
}

/// AC-4 (REQ-4, REQ-5): with no terminal and no `--yes` nothing is asked and nothing is moved.
#[test]
fn no_terminal_and_no_yes_changes_nothing_and_prints_the_command() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let r = run_go(&f, &g, &[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    assert!(g.backups().is_empty(), "{:?}", g.backups());
    assert!(!r.stdout.contains("[y/N]"), "{}", r.stdout);
    assert!(
        r.stdout.contains(&g.mv_command(&g.backup())),
        "the mv command is missing: {}",
        r.stdout
    );
    assert!(r.stdout.contains(&g.path_line()), "{}", r.stdout);
    assert!(r.stdout.contains("was not changed"), "{}", r.stdout);
    assert!(r.stdout.contains("moai update"), "{}", r.stdout);
}

/// AC-5 (REQ-3, REQ-5): a folder the person cannot write to keeps its file even with `--yes`;
/// the command is printed and no `sudo` is used.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_gets_the_command_only() {
    use std::os::unix::fs::PermissionsExt;
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    fs::set_permissions(&g.dir, fs::Permissions::from_mode(0o555)).expect("lock the folder");
    // A user who can write anyway (root) makes this case meaningless: the lock is not one.
    let locked = fs::write(g.dir.join(".probe"), b"x").is_err();
    let r = run_go(&f, &g, &["--yes"]);
    fs::set_permissions(&g.dir, fs::Permissions::from_mode(0o755)).expect("unlock the folder");
    if !locked {
        eprintln!("not_run: this user can write a folder with mode 0555");
        return;
    }
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    assert!(g.backups().is_empty(), "{:?}", g.backups());
    assert!(
        r.stdout.contains(&g.mv_command(&g.backup())),
        "the mv command is missing: {}",
        r.stdout
    );
    assert!(r.stdout.contains("not writable"), "{}", r.stdout);
    assert!(!r.text().contains("sudo"), "{}", r.text());
}

/// AC-5 (REQ-3, REQ-5): a backup name that already exists is never overwritten; nothing moves
/// and the printed command names the next free name.
#[test]
fn an_existing_backup_name_is_never_overwritten() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    fs::write(g.backup(), b"an earlier backup").expect("earlier backup");
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    assert_eq!(
        fs::read(g.backup()).expect("earlier backup"),
        b"an earlier backup"
    );
    assert_eq!(g.backups(), [format!("moai.v3-backup-{STAMP}")]);
    let next = g.dir.join(format!("moai.v3-backup-{STAMP}-2"));
    assert!(
        r.stdout.contains(&g.mv_command(&next)),
        "the mv command is missing: {}",
        r.stdout
    );
    assert!(r.stdout.contains("already exists"), "{}", r.stdout);
}

/// AC-6 (REQ-1, REQ-2): a `moai` that is a link is renamed as a link; the file it leads to
/// stays where it is, and both are named in the output.
#[test]
fn a_go_moai_behind_a_link_moves_the_link_and_keeps_the_file() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let real_dir = f._tmp.path().join("real");
    fs::create_dir_all(&real_dir).expect("real dir");
    let real = real_dir.join("moai");
    fs::write(&real, GO_SHIM).expect("real go moai");
    make_executable(&real);
    fs::remove_file(&g.shim).expect("replace the shim by a link");
    make_symlink(&real, &g.shim);
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(fs::symlink_metadata(&g.shim).is_err(), "{}", r.text());
    let moved = fs::symlink_metadata(g.backup()).expect("the moved link");
    assert!(moved.file_type().is_symlink(), "the link itself moves");
    assert_eq!(fs::read_link(g.backup()).expect("target"), real);
    assert_eq!(fs::read(&real).expect("real file"), g.bytes);
    assert!(
        r.stdout.contains(&real.display().to_string()),
        "{}",
        r.stdout
    );
}

/// AC-7 (REQ-7): when the link folder is not on PATH the installed `moai` is not found after
/// the move, and the exact PATH line is printed instead of a claim that it is first.
#[test]
fn the_path_line_is_shown_when_the_installed_moai_is_not_first() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, false);
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(!g.shim.exists(), "{}", r.text());
    assert!(r.stdout.contains(&g.path_line()), "{}", r.stdout);
    assert!(
        !r.stdout.contains("now the one just installed"),
        "{}",
        r.stdout
    );
}

/// The Go `moai` sits in the very folder the new link goes to: it is moved aside first, so the
/// link of the installed `moai` takes its place.
#[test]
fn a_go_moai_in_the_link_folder_is_replaced_by_the_new_link() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, false);
    let dir = g.dir.to_string_lossy().into_owned();
    let r = run_go(&f, &g, &["--yes", "--install-dir", dir.as_str()]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
    let link = fs::read_link(&g.shim).expect("the new link");
    assert!(link.ends_with("versions/1.2.3/bin/moai"), "{link:?}");
    assert!(
        r.stdout.contains("now the one just installed"),
        "{}",
        r.stdout
    );
}

/// REQ-5, D-3: the file the binary names must be the `moai` this shell finds first as well. When
/// they differ nothing is moved, even with `--yes`, and the file the shell finds is left alone.
#[test]
fn a_file_that_is_not_the_moai_the_shell_finds_first_is_not_moved() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let other_dir = f._tmp.path().join("other");
    fs::create_dir_all(&other_dir).expect("other dir");
    let other = other_dir.join("moai");
    fs::write(&other, GO_SHIM).expect("other shim");
    make_executable(&other);
    let named = other.to_string_lossy().into_owned();
    let r = f.run_sh_env(
        &["--yes"],
        &[
            ("FAKE_GEN", "go"),
            ("FAKE_FIRST_PATH", named.as_str()),
            ("PATH", g.path.as_str()),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the first moai"), g.bytes);
    assert_eq!(
        fs::read(&other).expect("the named file"),
        GO_SHIM.as_bytes()
    );
    assert!(g.backups().is_empty(), "{:?}", g.backups());
    let moved = fs::read_dir(&other_dir)
        .expect("other dir")
        .flatten()
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("moai.v3-backup-")
        });
    assert!(!moved, "the named file was moved: {}", r.text());
    assert!(r.stdout.contains("was not changed"), "{}", r.stdout);
    assert!(!r.stdout.contains("Move it aside"), "{}", r.stdout);
}

/// REQ-5: a path with a quote in it would break the command that is printed, so it is never
/// offered: nothing is moved and the old one-line warning stays.
#[test]
fn a_path_with_a_quote_is_not_moved() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_in_folder(&f, "go'dir", true);
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    assert!(g.backups().is_empty(), "{:?}", g.backups());
    assert!(r.stdout.contains("was not changed"), "{}", r.stdout);
    assert!(!r.stdout.contains("mv -- '"), "{}", r.stdout);
}

/// D-3: the generation of another candidate never names a file to move. The first `moai` is
/// this generation's here and a Go one is listed after it: the Go one is not even looked for.
#[test]
fn a_go_candidate_behind_a_rust_first_moai_names_nothing_to_move() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let first = g.shim.to_string_lossy().into_owned();
    let r = f.run_sh_env(
        &["--yes"],
        &[
            ("FAKE_GEN", "rust"),
            ("FAKE_FIRST_PATH", first.as_str()),
            ("PATH", g.path.as_str()),
            (
                "FAKE_AFTER",
                r#","moai_candidates":{"items":[{"path":"/elsewhere/moai","generation":"go"}]}"#,
            ),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the first moai"), g.bytes);
    assert!(g.backups().is_empty(), "{:?}", g.backups());
    assert!(!r.stdout.contains("Move it aside"), "{}", r.stdout);
}

/// The first `pwsh` on the test process's own PATH, if any: PowerShell runs `install.ps1` on
/// macOS and Linux too, with the same `.tar.xz` archive.
#[cfg(unix)]
fn pwsh() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("pwsh"))
        .find(|p| p.is_file())
}

/// An `install.ps1` run under `pwsh` with the same environment as `run_sh_env` and the Go shim
/// first on PATH. This is PowerShell on this host, not Windows: no Windows result follows.
#[cfg(unix)]
fn run_ps1_go(f: &Fixture, g: &GoOnPath, pwsh: &Path, args: &[&str]) -> Run {
    let mut cmd = Command::new(pwsh);
    cmd.args(["-NoProfile", "-NonInteractive", "-File"]);
    cmd.arg(install_ps1());
    cmd.args(args);
    cmd.clean_env();
    cmd.env("HOME", &f.home);
    cmd.env("PATH", &g.path);
    cmd.env("LC_ALL", "C");
    cmd.env("FAKE_LOG", &f.log);
    cmd.env(
        "MOAI_RELEASE_BASE",
        format!("file://{}", f.release.download.display()),
    );
    cmd.env(
        "MOAI_RELEASE_FEED",
        format!("file://{}", f.release.root.join("releases.atom").display()),
    );
    cmd.env(
        "MOAI_RELEASE_API",
        format!("file://{}", f.release.root.join("releases.json").display()),
    );
    cmd.env("FAKE_GEN", "go");
    cmd.env("FAKE_FIRST_PATH", &g.shim);
    cmd.current_dir(&f.home);
    let out = cmd.output().expect("pwsh runs");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// REQ-9 under `pwsh` (not Windows): with `-yes` the Go `moai` that is first on PATH is renamed
/// in its folder, byte for byte, and the installed one is then first.
#[cfg(unix)]
#[test]
fn the_ps1_installer_moves_a_go_moai_aside_under_pwsh_with_yes() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let r = run_ps1_go(&f, &g, &pwsh, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(!g.shim.exists(), "the Go moai is still first: {}", r.text());
    let backups = g.backups();
    assert_eq!(backups.len(), 1, "{backups:?}: {}", r.text());
    assert_eq!(fs::read(g.dir.join(&backups[0])).expect("backup"), g.bytes);
    assert!(
        r.stdout.contains("now the one just installed"),
        "{}",
        r.text()
    );
    assert!(r.stdout.contains("Move-Item -LiteralPath"), "{}", r.text());
}

/// The same run without `--yes` and without a terminal changes nothing and prints the command.
#[cfg(unix)]
#[test]
fn the_ps1_installer_changes_nothing_under_pwsh_without_yes() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    let r = run_ps1_go(&f, &g, &pwsh, &[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    assert!(g.backups().is_empty(), "{:?}", g.backups());
    assert!(r.stdout.contains("was not changed"), "{}", r.text());
    assert!(r.stdout.contains("Move-Item -LiteralPath"), "{}", r.text());
    assert!(!r.stdout.contains("[y/N]"), "{}", r.text());
}

/// C-948 (the fourth criterion): with a Go `moai` first on PATH — a Go-era home — the install
/// records the conversation language without the "could not record" warning: the recording
/// runs after `finish` moved the Go file aside, when the home no longer refuses a write.
#[test]
fn the_language_is_recorded_after_the_go_file_moved_aside() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let g = go_on_path(&f, true);
    // The Go shim doubles as the guard: the fake language-set refuses while it still
    // exists — what a real Go-era state folder does to a HOME write.
    let first = g.shim.to_string_lossy().into_owned();
    let guard = g.shim.to_string_lossy().into_owned();
    let r = f.run_sh_env(
        &["--yes", "--language", "en"],
        &[
            ("FAKE_GEN", "go"),
            ("FAKE_FIRST_PATH", first.as_str()),
            ("FAKE_LANG_GUARD", guard.as_str()),
            ("PATH", g.path.as_str()),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(
        !g.shim.exists(),
        "the Go moai moved aside: {:?}",
        g.backups()
    );
    assert!(
        f.language_file().exists(),
        "the language is recorded once the Go file is gone: {}",
        r.text()
    );
    assert!(
        !r.stdout.contains("Could not record"),
        "no could-not-record warning: {}",
        r.stdout
    );
}

/// AC-8 (REQ-9): the PowerShell installer carries the same flow and the same name rule. This
/// reads the file only; no Windows result is claimed (not_verified).
#[test]
fn the_ps1_installer_has_the_same_go_aside_flow_in_text() {
    let ps1 = fs::read_to_string(install_ps1()).expect("install.ps1");
    for needle in [
        "moai.v3-backup-",
        "Move-Item",
        "Read-Answer",
        "[y/N]",
        "was not changed",
        "now the one just installed",
        "already exists",
        "not writable",
    ] {
        assert!(ps1.contains(needle), "install.ps1 lacks {needle:?}");
    }
    assert!(ps1.contains("$Exe"), "the backup keeps the .exe extension");
    for (name, text) in [
        ("install.ps1", ps1),
        (
            "install.sh",
            fs::read_to_string(install_sh()).expect("install.sh"),
        ),
    ] {
        assert!(
            !text.to_lowercase().contains("sudo"),
            "{name} must never run sudo"
        );
    }
}

#[test]
fn a_second_run_writes_nothing_and_other_bytes_are_refused() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    assert_eq!(f.run_sh(&["--version", "1.2.3"]).code, 0);
    let before = snapshot(&f.home);
    let r = f.run_sh(&["--version", "1.2.3"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(r.stdout.contains("already installed"), "{}", r.stdout);
    assert_eq!(snapshot(&f.home), before);
    // The same version with other bytes is never written over the installed one.
    let other = format!("{}# other\n", fake_cli("1.2.3"));
    f.release.add(
        f._tmp.path(),
        "1.2.3",
        Some(other.as_str()),
        None,
        true,
        &[],
    );
    let r = f.assert_refused_without_writes(&["--version", "1.2.3"], &[]);
    assert!(
        r.text().to_lowercase().contains("different"),
        "{}",
        r.text()
    );
}

#[test]
fn the_state_folder_comes_from_the_binary() {
    if !skip_unless_xz() {
        return;
    }
    // A folder neither default names, so the install can only have found it through the binary.
    let f = fixture();
    let target = f._tmp.path().join("state-named-by-the-binary");
    let root = target.to_string_lossy().into_owned();
    let r = f.run_sh_env(
        &["--version", "1.2.3"],
        &[("FAKE_STATE_ROOT", root.as_str())],
    );
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(target
        .join("versions")
        .join("1.2.3")
        .join("bin")
        .join("moai")
        .is_file());
    for default in [".moai-cli", ".moai"] {
        assert!(!f.home.join(default).exists(), "{default} was created");
    }
    // A state folder the binary names that is not an absolute path is refused.
    f.assert_refused_without_writes(
        &["--version", "1.2.3"],
        &[("FAKE_STATE_ROOT", "relative/dir")],
    );
}

// ---- the command links ---------------------------------------------------------------------

#[test]
fn install_dir_holds_the_command_links() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let dir = f.home.join("tools");
    let dir_s = dir.to_string_lossy().into_owned();
    let r = f.run_sh(&["--install-dir", dir_s.as_str()]);
    assert_eq!(r.code, 0, "{}", r.text());
    // The tree's installer links only `moai` (a `moai-cli` link an earlier install left is
    // never touched); the Python original pinned both links.
    let link = dir.join("moai");
    assert!(fs::symlink_metadata(&link)
        .expect("moai link")
        .file_type()
        .is_symlink());
    assert!(!dir.join("moai-cli").exists(), "no moai-cli link is made");
    assert!(
        !f.st(&["path"]).exists(),
        "the default link folder is not made"
    );
}

#[test]
fn a_command_file_that_is_not_a_link_is_left_alone() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let path_dir = f.st(&["path"]);
    fs::create_dir_all(&path_dir).expect("path dir");
    let shim = path_dir.join("moai");
    fs::write(&shim, "#!/bin/sh\n# someone's shim\n").expect("shim");
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(
        fs::read_to_string(&shim).expect("shim"),
        "#!/bin/sh\n# someone's shim\n",
        "the shim was replaced"
    );
    assert!(r.stdout.contains("left as it is"), "{}", r.stdout);
}

#[test]
fn a_link_to_something_else_is_left_alone() {
    if !skip_unless_xz() {
        return;
    }
    // Codex review P1 on #2943: a `moai` link in --install-dir that points to the Go
    // edition is someone else's, not a link to replace. The "own link is switched" half of
    // the Python original lives now at the state path link, pinned by
    // `channel_rc_and_a_pinned_version`.
    let f = fixture();
    let dir = f.home.join("go").join("bin");
    fs::create_dir_all(&dir).expect("go bin");
    let go = dir.join("moai.go");
    fs::write(&go, "#!/bin/sh\necho go\n").expect("go shim");
    let link = dir.join("moai");
    make_symlink(&go, &link);
    let dir_s = dir.to_string_lossy().into_owned();
    let r = f.run_sh(&["--install-dir", dir_s.as_str()]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read_link(&link).expect("still the go link"), go);
    assert!(r.stdout.contains("left as it is"), "{}", r.stdout);
    // No temporary link name is left behind.
    let dots: Vec<String> = fs::read_dir(&dir)
        .expect("dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect();
    assert!(dots.is_empty(), "temporary link names left: {dots:?}");
}

// ---- the conversation language -------------------------------------------------------------

#[test]
fn the_language_flag_is_recorded_with_the_exact_call() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let r = f.assert_language("ko", &["--language", "ko"], &[]);
    assert!(
        r.stdout.contains("Conversation language recorded: ko"),
        "{}",
        r.stdout
    );
    assert_eq!(
        fs::read_to_string(f.language_file()).expect("language file"),
        "language:\n  conversation_language: ko\n"
    );
    // The call is made after the commands are installed and linked, by the installed binary.
    assert!(fs::symlink_metadata(f.st(&["path", "moai"]))
        .expect("path link")
        .file_type()
        .is_symlink());
}

#[test]
fn the_language_comes_from_the_flag_then_the_environment_then_the_locale() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    f.assert_language("ja", &[], &[("MOAI_LANGUAGE", "ja")]);
    fs::remove_dir_all(f.state()).expect("state removed");
    // The flag beats the environment variable, which beats the locale.
    f.assert_language(
        "zh",
        &["--language", "zh"],
        &[("MOAI_LANGUAGE", "ja"), ("LC_ALL", "ko_KR.UTF-8")],
    );
    fs::remove_dir_all(f.state()).expect("state removed");
    f.assert_language(
        "ja",
        &[],
        &[("MOAI_LANGUAGE", "ja"), ("LC_ALL", "ko_KR.UTF-8")],
    );
    fs::remove_dir_all(f.state()).expect("state removed");
    // One code list everywhere: a well-shaped code outside the four is refused by the
    // script itself, before anything is downloaded or written, whatever the path.
    for (args, extra) in [
        (vec!["--language", "KO"], vec![]),
        (vec!["--language", "pt-BR"], vec![]),
        (vec![], vec![("MOAI_LANGUAGE", "es-419")]),
    ] {
        f.clear_calls();
        let r = f.assert_refused_without_writes(&args, &extra);
        assert!(r.text().contains("Not a language code"), "{}", r.text());
        assert!(f.calls().is_empty(), "the binary was never run");
    }
}

#[test]
fn the_locale_is_read_from_lc_all_then_lc_messages_then_lang() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let cases: Vec<([(&str, &str); 3], &str)> = vec![
        (
            [
                ("LC_ALL", "ko_KR.UTF-8"),
                ("LC_MESSAGES", "ja_JP.UTF-8"),
                ("LANG", "zh_CN.UTF-8"),
            ],
            "ko",
        ),
        (
            [
                ("LC_ALL", ""),
                ("LC_MESSAGES", "ja_JP.UTF-8"),
                ("LANG", "zh_CN.UTF-8"),
            ],
            "ja",
        ),
        (
            [("LC_ALL", ""), ("LC_MESSAGES", ""), ("LANG", "zh_CN.UTF-8")],
            "zh",
        ),
        (
            [
                ("LC_ALL", ""),
                ("LC_MESSAGES", "--absent--"),
                ("LANG", "en_US.UTF-8@euro"),
            ],
            "en",
        ),
        // C and POSIX are no language: English. The first locale variable that is set decides.
        (
            [
                ("LC_ALL", "C"),
                ("LC_MESSAGES", "--absent--"),
                ("LANG", "ko_KR.UTF-8"),
            ],
            "en",
        ),
        (
            [
                ("LC_ALL", ""),
                ("LC_MESSAGES", "POSIX"),
                ("LANG", "ko_KR.UTF-8"),
            ],
            "en",
        ),
        (
            [
                ("LC_ALL", "C.UTF-8"),
                ("LC_MESSAGES", "--absent--"),
                ("LANG", "--absent--"),
            ],
            "en",
        ),
        // Not a language code: English.
        (
            [
                ("LC_ALL", "toolong_XX"),
                ("LC_MESSAGES", "--absent--"),
                ("LANG", "--absent--"),
            ],
            "en",
        ),
        (
            [
                ("LC_ALL", ""),
                ("LC_MESSAGES", "--absent--"),
                ("LANG", "--absent--"),
            ],
            "en",
        ),
    ];
    for (env, want) in cases {
        let _ = fs::remove_dir_all(f.state());
        let mut extra: Vec<(&str, &str)> = env.to_vec();
        extra.retain(|(_, v)| *v != "--absent--");
        f.assert_language(want, &[], &extra);
    }
}

#[test]
fn a_language_that_is_not_a_code_is_refused_before_anything_is_written() {
    if !skip_unless_xz() {
        return;
    }
    // One code list everywhere: the four conversation codes are the only accepted values,
    // and the shape-only era's well-formed codes are refused like the never-were codes.
    let f = fixture();
    let longest = format!("ko{}-abcde", "-abcdefgh".repeat(3));
    assert_eq!(longest.chars().count(), 35);
    for good in ["en", "ko", "ja", "zh"] {
        let _ = fs::remove_dir_all(f.state());
        f.assert_language(good, &["--language", good], &[]);
    }
    for bad in [
        "",
        "k",
        "abcd",
        "ko-",
        "ko-a",
        "ko-abcdefghi",
        "ko--KR",
        "ko_KR",
        "ko KR",
        "ko;id",
        "$(id)",
        "../ko",
        "한국어",
        "ko\n",
        "ko\nxx",
        "-ko",
        "--home",
        "ko'",
        "ko\"",
        "ko\t",
        "kor",
        "ko-KR",
        "ko-ab",
        "ko-abcdefgh",
        "zh-Hant-TW",
        "KO-kr",
        longest.as_str(),
        "fr",
        "pt-BR",
    ] {
        f.clear_calls();
        let r = f.assert_refused_without_writes(&["--language", bad], &[]);
        assert!(
            r.text().contains("Not a language code"),
            "{bad:?}: {}",
            r.text()
        );
        assert!(f.calls().is_empty(), "the binary was never run for {bad:?}");
    }
    let r = f.assert_refused_without_writes(&["--language"], &[]);
    assert!(
        r.text().contains("--language needs a value"),
        "{}",
        r.text()
    );
    for bad in ["xx!", "ko\n", "abcd"] {
        let r = f.assert_refused_without_writes(&[], &[("MOAI_LANGUAGE", bad)]);
        assert!(
            r.text().contains("Not a language code"),
            "{bad:?}: {}",
            r.text()
        );
    }
    // An empty MOAI_LANGUAGE is no choice at all.
    f.assert_language("en", &[], &[("MOAI_LANGUAGE", "")]);
}

#[test]
fn a_moai_cli_without_language_set_still_installs_with_a_warning() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let old = "1.0.0";
    let old_cli = fake_cli_old(old);
    f.release
        .add(f._tmp.path(), old, Some(old_cli.as_str()), None, true, &[]);
    let r = f.run_sh(&["--version", old, "--language", "ko"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(
        r.stdout
            .contains("Could not record the conversation language (ko)"),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("Installation complete!"), "{}", r.stdout);
    assert!(r.stdout.contains("moai-cli 1.0.0 (rust)"), "{}", r.stdout);
    assert!(fs::symlink_metadata(f.st(&["path", "moai"]))
        .expect("path link")
        .file_type()
        .is_symlink());
    assert!(!f.language_file().exists());
    // The old binary was asked, once, and said no.
    assert_eq!(
        fs::read_to_string(&f.log).expect("call log"),
        "language-set --home --if-absent ko\n"
    );
    // The second run on top of it writes nothing either.
    let before = snapshot(&f.home);
    let r = f.run_sh(&["--version", old, "--language", "ko"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(snapshot(&f.home), before);
}

#[test]
fn a_second_run_writes_nothing_new_and_a_recorded_language_stays() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    assert_eq!(f.run_sh(&["--language", "ko"]).code, 0);
    assert_eq!(
        fs::read_to_string(f.language_file()).expect("language file"),
        "language:\n  conversation_language: ko\n"
    );
    let before = snapshot(&f.home);
    let r = f.run_sh(&["--language", "ja"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(r.stdout.contains("already recorded"), "{}", r.stdout);
    assert_eq!(snapshot(&f.home), before);
    let calls = f.calls();
    assert_eq!(
        calls.last().expect("a call was made"),
        &vec![
            "language-set".to_string(),
            "--home".to_string(),
            "--if-absent".to_string(),
            "ja".to_string()
        ],
        "{calls:?}"
    );
    // A HOME that already had its own value keeps it through a first install.
    fs::remove_dir_all(f.state()).expect("state removed");
    fs::create_dir_all(f.st(&["config"])).expect("config dir");
    fs::write(
        f.language_file(),
        "language:\n  conversation_language: zh\n",
    )
    .expect("zh record");
    assert_eq!(f.run_sh(&["--language", "ko"]).code, 0);
    assert_eq!(
        fs::read_to_string(f.language_file()).expect("language file"),
        "language:\n  conversation_language: zh\n"
    );
}

#[test]
fn the_installers_own_output_stays_english() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let r = f.assert_language("ko", &["--language", "ko"], &[("LC_ALL", "ko_KR.UTF-8")]);
    assert!(
        r.stdout.chars().all(|c| (c as u32) < 128) && r.stderr.chars().all(|c| (c as u32) < 128),
        "non-ASCII in the installer's own output"
    );
}

// ---- supported platforms -------------------------------------------------------------------

#[test]
fn the_three_supported_platforms_are_detected() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    for (system, machine, triple) in [
        ("Darwin", "arm64", "aarch64-apple-darwin"),
        ("Darwin", "aarch64", "aarch64-apple-darwin"),
        ("Linux", "x86_64", "x86_64-unknown-linux-gnu"),
        ("Linux", "amd64", "x86_64-unknown-linux-gnu"),
    ] {
        let path = f.fake_platform(system, machine, None);
        let r = f.run_sh_env(&[], &[("PATH", path.as_str())]);
        let text = r.text();
        assert!(
            text.contains(&format!("Detected platform: {triple}")),
            "{system} {machine}: {text}"
        );
        assert!(!text.contains("Unsupported"), "{system} {machine}: {text}");
    }
}

#[test]
fn an_unsupported_platform_stops_with_the_supported_list_and_writes_nothing() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    for (system, machine, decoy) in [
        ("Darwin", "x86_64", None),      // Intel Mac
        ("Darwin", "x86_64", Some("1")), // a `sysctl` earlier on PATH that claims Rosetta 2
        ("Linux", "aarch64", None),
        ("Linux", "arm64", None),
        ("Linux", "i686", None),
        ("FreeBSD", "amd64", None),
    ] {
        let path = f.fake_platform(system, machine, decoy);
        let r = f.assert_refused_without_writes(&[], &[("PATH", path.as_str())]);
        assert_eq!(r.code, 1, "{system} {machine}: {}", r.text());
        let text = r.text();
        assert!(
            text.contains(&format!("Unsupported platform: {system} {machine}")),
            "{text}"
        );
        assert!(text.contains(SUPPORTED_LINE), "{text}");
        assert!(!text.contains("Detected platform"), "{text}");
        assert!(!text.contains("Downloading"), "{text}");
    }
}

// ---- the script's own form -----------------------------------------------------------------

// Parses the script with /bin/sh -n; decision 137 B.
#[cfg(unix)]
#[test]
fn the_script_parses_as_posix_sh() {
    let r = Command::new("/bin/sh")
        .arg("-n")
        .arg(install_sh())
        .clean_env()
        .output()
        .expect("sh -n runs");
    assert_eq!(
        r.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&r.stderr)
    );
}

#[test]
fn shellcheck_passes() {
    // The Python original skipped when shellcheck is not installed; so does this port. The
    // probe and the run use the ambient environment, as `shutil.which` did.
    let probe = Command::new("shellcheck").arg("--version").output();
    if probe.is_err() || !probe.expect("shellcheck probe").status.success() {
        eprintln!("skip: shellcheck is not installed on this machine");
        return;
    }
    let r = Command::new("shellcheck")
        .args(["-s", "sh"])
        .arg(install_sh())
        .output()
        .expect("shellcheck runs");
    assert_eq!(
        r.status.code(),
        Some(0),
        "{}\n{}",
        String::from_utf8_lossy(&r.stdout),
        String::from_utf8_lossy(&r.stderr)
    );
}

#[test]
fn both_scripts_show_a_headver_example_and_the_prerelease_wording() {
    // SPEC-20261118-headver-install-docs AC-2: both scripts, read as text (no shell, no
    // pwsh), show a HeadVer example and the pre-release wording, and no earlier scheme.
    for path in [install_sh(), install_ps1()] {
        let text = String::from_utf8_lossy(&fs::read(&path).expect("script text")).into_owned();
        let name = path
            .file_name()
            .expect("a file name")
            .to_string_lossy()
            .into_owned();
        assert!(text.contains("--version 4.2647.12"), "{name}");
        assert!(!text.contains("--version 2026.11.0"), "{name}");
        assert!(
            text.contains("rc also takes releases marked as pre-releases"),
            "{name}"
        );
        assert!(!text.contains("rc also takes release candidates"), "{name}");
        // The feed has no pre-release mark: the comment in the script says so for HeadVer.
        assert!(text.contains("HeadVer"), "{name}");
    }
}

// ---- SPEC-20261207-v3-stop-and-update-aside: a Go `moai` that is running ----

/// The fake Go `moai` process. The test binary is copied to `moai` and started with this one
/// test, so the running process is a real executable whose file is the Go `moai` (a script would
/// run as its interpreter, and a copied system binary may not run at all on macOS). Without the
/// environment variable the test is an empty one.
#[test]
fn fake_v3_sleeper() {
    let Ok(ready) = std::env::var("MOAI_FAKE_V3_READY") else {
        return;
    };
    #[cfg(unix)]
    if std::env::var_os("MOAI_FAKE_V3_IGNORE_TERM").is_some() {
        // SAFETY: setting a signal disposition has no memory effect.
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    }
    fs::write(ready, "up").expect("ready file");
    std::thread::sleep(std::time::Duration::from_secs(120));
}

/// A started fake process; dropping it ends it so a failed test leaves nothing running.
#[cfg(unix)]
struct Running(std::process::Child);

#[cfg(unix)]
impl Running {
    fn pid(&self) -> u32 {
        self.0.id()
    }

    /// The signal that ended it, once it has ended within `secs` seconds.
    fn ended_by(&mut self, secs: u64) -> Option<i32> {
        use std::os::unix::process::ExitStatusExt;
        for _ in 0..secs * 10 {
            if let Some(status) = self.0.try_wait().expect("try_wait") {
                return Some(status.signal().unwrap_or(0));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        None
    }

    fn still_running(&mut self) -> bool {
        self.0.try_wait().expect("try_wait").is_none()
    }
}

#[cfg(unix)]
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// [`go_in_folder`] whose `moai` is a copy of this test binary, and the process started from it.
#[cfg(unix)]
fn go_running(f: &Fixture, folder: &str, ignore_term: bool) -> (GoOnPath, Running) {
    let mut g = go_in_folder(f, folder, true);
    fs::remove_file(&g.shim).expect("remove the script shim");
    fs::copy(std::env::current_exe().expect("test exe"), &g.shim).expect("copy the test binary");
    make_executable(&g.shim);
    g.bytes = fs::read(&g.shim).expect("binary bytes");
    let ready = f._tmp.path().join(format!("{folder}-ready"));
    let mut cmd = Command::new(&g.shim);
    cmd.args([
        "--exact",
        "fake_v3_sleeper",
        "--nocapture",
        "--test-threads=1",
    ]);
    cmd.env("MOAI_FAKE_V3_READY", &ready);
    if ignore_term {
        cmd.env("MOAI_FAKE_V3_IGNORE_TERM", "1");
    }
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let child = Running(cmd.spawn().expect("start the fake Go moai"));
    for _ in 0..100 {
        if ready.exists() {
            return (g, child);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("the fake Go moai never reported ready");
}

/// A fake `lsof` first on PATH: `body` is its shell text.
#[cfg(unix)]
fn with_fake_lsof(f: &Fixture, g: &mut GoOnPath, body: &str) {
    let bin = f._tmp.path().join("lsofbin");
    fs::create_dir_all(&bin).expect("lsof dir");
    let lsof = bin.join("lsof");
    fs::write(&lsof, format!("#!/bin/sh\n{body}\n")).expect("fake lsof");
    make_executable(&lsof);
    g.path = format!("{}:{}", bin.display(), g.path);
}

/// AC-1 (REQ-1, REQ-2, REQ-3): `--yes` names the pid, ends the process with SIGTERM and moves
/// the file aside, bytes unchanged.
#[cfg(unix)]
#[test]
fn a_running_go_moai_is_stopped_with_term_and_moved_aside() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let (g, mut v3) = go_running(&f, "godir", false);
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(
        r.stdout.contains(&format!("pid {}", v3.pid())),
        "the pid is not named: {}",
        r.text()
    );
    assert_eq!(v3.ended_by(5), Some(15), "{}", r.text());
    assert!(!g.shim.exists(), "{}", r.text());
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
}

/// AC-2 (REQ-2): an answer yes at a terminal gives the same result, and the question names
/// the pid.
#[cfg(unix)]
#[test]
fn an_answer_yes_stops_the_running_go_moai_and_moves_it() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let (g, mut v3) = go_running(&f, "godir", false);
    let screen = run_go_at_terminal(&f, &g, b"y\n");
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert!(
        screen.text.contains(&format!("pid {}", v3.pid())),
        "{}",
        screen.text
    );
    assert_eq!(v3.ended_by(5), Some(15), "{}", screen.text);
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
}

/// AC-3 (REQ-7): no yes, no signal: a declined question and a run with nobody to ask leave the
/// process running and the file where it is.
#[cfg(unix)]
#[test]
fn no_consent_leaves_the_running_go_moai_alone() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let (g, mut v3) = go_running(&f, "godir", false);
    let r = run_go(&f, &g, &[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(v3.still_running(), "{}", r.text());
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    let screen = run_go_at_terminal(&f, &g, b"n\n");
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert!(v3.still_running(), "{}", screen.text);
    assert_eq!(fs::read(&g.shim).expect("the Go moai"), g.bytes);
    assert!(g.backups().is_empty(), "{:?}", g.backups());
}

/// AC-4 (REQ-3, REQ-6): a process that ignores SIGTERM is still there after ten seconds; the
/// installer sends nothing else, names its pid and still moves the file.
#[cfg(unix)]
#[test]
fn a_process_that_ignores_term_is_listed_and_never_killed() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let (g, mut v3) = go_running(&f, "godir", true);
    let started = std::time::Instant::now();
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(started.elapsed().as_secs() >= 10, "it did not wait");
    assert!(v3.still_running(), "{}", r.text());
    assert!(
        r.stdout.contains(&format!("still running: {}", v3.pid())),
        "{}",
        r.text()
    );
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
}

/// AC-5 (REQ-4): only the process of that file gets the signal: a `moai` of another folder and an
/// unrelated process go on.
#[cfg(unix)]
#[test]
fn only_the_process_of_that_file_gets_the_signal() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let (other, mut other_v3) = go_running(&f, "otherdir", false);
    let mut bystander = Running(
        Command::new("/bin/sleep")
            .arg("120")
            .spawn()
            .expect("sleep starts"),
    );
    let (g, mut v3) = go_running(&f, "godir", false);
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(v3.ended_by(5), Some(15), "{}", r.text());
    assert!(other_v3.still_running(), "{}", r.text());
    assert!(bystander.still_running(), "{}", r.text());
    assert!(other.shim.exists());
    // The list itself names only that file's process, not only the re-check before the signal.
    assert!(
        r.stdout.contains(&format!("pid {}", v3.pid())),
        "{}",
        r.text()
    );
    // A pid is named when `pid <n>` is not followed by another digit (123 is not 1234).
    let names = |pid: u32| {
        let key = format!("pid {pid}");
        r.stdout.match_indices(&key).any(|(at, _)| {
            !r.stdout[at + key.len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
        })
    };
    for stranger in [other_v3.pid(), bystander.pid()] {
        assert!(
            !names(stranger),
            "the list names pid {stranger}: {}",
            r.text()
        );
    }
}

/// AC-6 (REQ-5): a pid that is another program when the signal is due is skipped. A fake `lsof`
/// lists a plain `sleep` as the Go moai's process, then says its executable is something else.
#[cfg(unix)]
#[test]
fn a_pid_that_changed_program_is_skipped() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let mut g = go_in_folder(&f, "godir", true);
    let mut other = Running(
        Command::new("/bin/sleep")
            .arg("120")
            .spawn()
            .expect("sleep starts"),
    );
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    with_fake_lsof(
        &f,
        &mut g,
        &format!(
            "case \"$*\" in *' -p '*) printf 'n/bin/sleep\\n' ;; *) printf 'p{}\\nR1\\nu{}\\nftxt\\n' ;; esac",
            other.pid(),
            uid
        ),
    );
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(other.still_running(), "{}", r.text());
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
}

/// AC-7 (REQ-8): a process list that cannot be read is said so; the file is still moved, and
/// no signal is sent.
#[cfg(unix)]
#[test]
fn an_unreadable_process_list_moves_without_a_signal() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let (mut g, mut v3) = go_running(&f, "godir", false);
    with_fake_lsof(&f, &mut g, "echo 'lsof: broken' >&2\nexit 2");
    let r = run_go(&f, &g, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(
        r.text().contains("could not list the processes"),
        "{}",
        r.text()
    );
    assert!(v3.still_running(), "{}", r.text());
    assert_eq!(fs::read(g.backup()).expect("backup"), g.bytes);
}

/// AC-8 (REQ-9): under `pwsh` (not Windows) the PowerShell installer names the pid and the
/// `Stop-Process` command, ends nothing and still moves the file.
#[cfg(unix)]
#[test]
fn the_ps1_installer_lists_pids_and_ends_nothing() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let (mut g, mut v3) = go_running(&f, "godir", false);
    // `Get-Process` reports the real path of a program (`/private/var/...` on macOS), so the
    // folders are given to PowerShell by their real names.
    let tmp = f._tmp.path().to_string_lossy().into_owned();
    let real = fs::canonicalize(f._tmp.path())
        .expect("real tmp")
        .to_string_lossy()
        .into_owned();
    let swap = |p: &Path| PathBuf::from(p.to_string_lossy().replacen(&tmp, &real, 1));
    g.shim = swap(&g.shim);
    g.dir = swap(&g.dir);
    g.link_dir = swap(&g.link_dir);
    g.path = g.path.replace(&tmp, &real);
    let r = run_ps1_go(&f, &g, &pwsh, &["--yes"]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(
        r.stdout.contains(&format!("pid {}", v3.pid())),
        "{}",
        r.text()
    );
    assert!(r.stdout.contains("Stop-Process -Id"), "{}", r.text());
    assert!(v3.still_running(), "{}", r.text());
    // PowerShell stamps the backup with its own clock, not the fake `date` of the shell tests.
    let backups = g.backups();
    assert_eq!(backups.len(), 1, "{}", r.text());
    assert_eq!(
        fs::read(g.dir.join(&backups[0])).expect("backup"),
        g.bytes,
        "{}",
        r.text()
    );
    let text = fs::read_to_string(install_ps1()).expect("install.ps1");
    assert!(!text.contains("Stop-Process -Force"), "a forced stop");
    assert!(!text.contains("-Force -Id"), "a forced stop");
}

// ---------------------------------------------------------------------------------------------
// SPEC-20261207-v3-stop-and-update-aside revision 3, REQ-14 to REQ-18: the preview's home
// clean-up step is shown in the question about the skill and the agents and applied first.
// ---------------------------------------------------------------------------------------------

/// The `moai update` calls the fake logged, one entry per call, without the working folder.
fn update_calls(log: &Path) -> Vec<Vec<String>> {
    let text = fs::read_to_string(log).unwrap_or_default();
    text.split("\n--\n")
        .filter(|block| !block.trim().is_empty())
        .map(|block| block.lines().skip(1).map(str::to_string).collect())
        .collect()
}

fn calls_of(args: &[&[&str]]) -> Vec<Vec<String>> {
    args.iter()
        .map(|a| a.iter().map(|s| s.to_string()).collect())
        .collect()
}

/// A fixture whose HOME has a Claude Code folder, so the skill step runs, and the log the
/// fake `moai update` writes.
fn home_fixture() -> (Fixture, PathBuf) {
    let f = fixture();
    fs::create_dir_all(f.home.join(".claude")).expect("claude folder");
    let log = f._tmp.path().join("update.log");
    (f, log)
}

/// AC-14 (REQ-14, REQ-15): with `--yes` the question names the clean-up and its backup folder,
/// `--confirm-home` runs first, the preview is read again and the new digest is confirmed.
#[test]
fn a_home_cleanup_step_is_confirmed_before_the_plan() {
    if !skip_unless_xz() {
        return;
    }
    let (f, log) = home_fixture();
    let r = f.run_sh_env(
        &["--language", "en", "--yes"],
        &[
            ("FAKE_UPDATE", "home"),
            ("FAKE_UPDATE_LOG", log.to_str().expect("utf8")),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.text());
    let backup = format!("{}/home-retired", f.home.display());
    assert!(r.stdout.contains(&backup), "{}", r.text());
    assert!(
        r.stdout.contains("Installed the MoAI skill and agents"),
        "{}",
        r.text()
    );
    assert_eq!(
        update_calls(&log),
        calls_of(&[
            &["update", "--json"],
            &["update", "--confirm-home", HOME_TOKEN, "--json"],
            &["update", "--json"],
            &["update", "--confirm", DIGEST2, "--json"],
        ]),
        "{}",
        r.text()
    );
}

/// AC-15 (REQ-15): a `y` at a terminal gives the same order.
#[cfg(unix)]
#[test]
fn an_answer_yes_confirms_the_home_cleanup_first() {
    if !skip_unless_xz() {
        return;
    }
    let (f, log) = home_fixture();
    let screen = home_at_terminal(&f, &log, b"y\n");
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert!(screen.text.contains("home-retired"), "{}", screen.text);
    assert_eq!(
        update_calls(&log),
        calls_of(&[
            &["update", "--json"],
            &["update", "--confirm-home", HOME_TOKEN, "--json"],
            &["update", "--json"],
            &["update", "--confirm", DIGEST2, "--json"],
        ]),
        "{}",
        screen.text
    );
}

/// AC-16 (REQ-16): a clean-up that fails stops before the plan, says so and names the commands.
#[test]
fn a_failed_home_cleanup_stops_before_the_plan() {
    if !skip_unless_xz() {
        return;
    }
    let (f, log) = home_fixture();
    let r = f.run_sh_env(
        &["--language", "en", "--yes"],
        &[
            ("FAKE_UPDATE", "home_fail"),
            ("FAKE_UPDATE_LOG", log.to_str().expect("utf8")),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(
        update_calls(&log),
        calls_of(&[
            &["update", "--json"],
            &["update", "--confirm-home", HOME_TOKEN, "--json"],
        ]),
        "{}",
        r.text()
    );
    assert!(
        r.stdout.contains("the home clean-up refused"),
        "{}",
        r.text()
    );
    assert!(r.stdout.contains("moai update"), "{}", r.text());
    assert!(!f.home.join(".fake-home-cleaned").exists());
}

/// AC-17 (REQ-17): no yes at all (no terminal and no `--yes`, and a `n` at a terminal) calls
/// neither `--confirm-home` nor `--confirm`, and prints both commands.
#[cfg(unix)]
#[test]
fn no_consent_leaves_home_alone_and_prints_both_commands() {
    if !skip_unless_xz() {
        return;
    }
    let (f, log) = home_fixture();
    let r = f.run_sh_env(
        &["--language", "en"],
        &[
            ("FAKE_UPDATE", "home"),
            ("FAKE_UPDATE_LOG", log.to_str().expect("utf8")),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(
        update_calls(&log),
        calls_of(&[&["update", "--json"]]),
        "{}",
        r.text()
    );
    assert!(
        r.stdout.contains("moai update --confirm-home"),
        "{}",
        r.text()
    );
    assert!(!f.home.join(".fake-home-cleaned").exists());
    let (f2, log2) = home_fixture();
    let screen = home_at_terminal(&f2, &log2, b"n\n");
    assert_eq!(screen.code, Some(0), "{}", screen.text);
    assert_eq!(
        update_calls(&log2),
        calls_of(&[&["update", "--json"]]),
        "{}",
        screen.text
    );
    assert!(
        screen.text.contains("moai update --confirm-home"),
        "{}",
        screen.text
    );
    assert!(!f2.home.join(".fake-home-cleaned").exists());
}

/// A run at a terminal with the fake `moai update` that has a home clean-up step.
#[cfg(unix)]
fn home_at_terminal(f: &Fixture, log: &Path, answer: &[u8]) -> common::pty::Screen {
    common::pty::Terminal::new("/bin/sh")
        .args([
            install_sh().to_string_lossy().into_owned(),
            "--language".to_string(),
            "en".to_string(),
        ])
        .env("HOME", &f.home)
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .env("FAKE_LOG", &f.log)
        .env("FAKE_UPDATE", "home")
        .env("FAKE_UPDATE_LOG", log)
        .env(
            "MOAI_RELEASE_BASE",
            format!("file://{}", f.release.download.display()),
        )
        .env(
            "MOAI_RELEASE_FEED",
            format!("file://{}", f.release.root.join("releases.atom").display()),
        )
        .env(
            "MOAI_RELEASE_API",
            format!("file://{}", f.release.root.join("releases.json").display()),
        )
        .cwd(&f.home)
        .answer(answer)
        .run()
}

/// AC-18 (REQ-18): `install.ps1` has the same order and the same words; checked in text and
/// under `pwsh` on this host (not Windows: no Windows result follows).
#[cfg(unix)]
#[test]
fn the_ps1_installer_confirms_the_home_cleanup_first() {
    let text = fs::read_to_string(install_ps1()).expect("install.ps1");
    assert!(
        text.contains("--confirm-home"),
        "no --confirm-home in install.ps1"
    );
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH, text check only");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    let (f, log) = home_fixture();
    let mut cmd = Command::new(&pwsh);
    cmd.args(["-NoProfile", "-NonInteractive", "-File"]);
    cmd.arg(install_ps1());
    cmd.args(["--language", "en", "--yes"]);
    cmd.clean_env();
    cmd.env("HOME", &f.home);
    cmd.env("PATH", common::git::path_env());
    cmd.env("LC_ALL", "C");
    cmd.env("FAKE_LOG", &f.log);
    cmd.env("FAKE_UPDATE", "home");
    cmd.env("FAKE_UPDATE_LOG", &log);
    cmd.env(
        "MOAI_RELEASE_BASE",
        format!("file://{}", f.release.download.display()),
    );
    cmd.env(
        "MOAI_RELEASE_FEED",
        format!("file://{}", f.release.root.join("releases.atom").display()),
    );
    cmd.env(
        "MOAI_RELEASE_API",
        format!("file://{}", f.release.root.join("releases.json").display()),
    );
    cmd.current_dir(&f.home);
    let out = cmd.output().expect("pwsh runs");
    let shown = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0), "{shown}");
    assert!(shown.contains("home-retired"), "{shown}");
    assert_eq!(
        update_calls(&log),
        calls_of(&[
            &["update", "--json"],
            &["update", "--confirm-home", HOME_TOKEN, "--json"],
            &["update", "--json"],
            &["update", "--confirm", DIGEST2, "--json"],
        ]),
        "{shown}"
    );
}

// ---------------------------------------------------------------------------------------------
// SPEC-20261208-star-notice: a finished install at a terminal ends with the documentation and
// the star request. The terminal runs need a pseudo terminal, so they run on unix only; the
// `pwsh` runs are PowerShell on this host, not Windows.
// ---------------------------------------------------------------------------------------------

/// The four lines of the notice for a language code, as the SPEC's Docs table words them.
#[cfg(unix)]
fn notice_lines(code: &str) -> [&'static str; 4] {
    let (docs, star) = match code {
        "ko" => (
            "공식 문서는 여기에서 볼 수 있어요.",
            "moai-adk가 마음에 드셨다면 GitHub star를 눌러 주세요.",
        ),
        "ja" => (
            "公式ドキュメントはこちらです。",
            "moai-adk が気に入ったら、GitHub でスターをお願いします。",
        ),
        "zh" => (
            "官方文档在这里：",
            "如果您喜欢 moai-adk，请在 GitHub 上为它点个 Star。",
        ),
        _ => (
            "Read the official documentation:",
            "If you like moai-adk, please give it a star on GitHub.",
        ),
    };
    [
        docs,
        "https://adk.mo.ai.kr",
        star,
        "https://github.com/modu-ai/moai-adk",
    ]
}

/// `text` without a terminal's escape sequences (colors, and what PowerShell sends of its own).
#[cfg(unix)]
fn without_escapes(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                for c in chars.by_ref() {
                    if c == '\u{7}' || c == '\\' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The screen's last four lines are the notice in `code`, and no repository documentation line
/// is shown.
#[cfg(unix)]
fn assert_notice(code: &str, screen: &str) {
    let shown = without_escapes(screen);
    let lines: Vec<&str> = shown.trim_end().lines().collect();
    assert_eq!(
        lines[lines.len().saturating_sub(4)..],
        notice_lines(code),
        "{shown}"
    );
    assert!(!shown.contains("Documentation:"), "{shown}");
}

/// No line of the notice in any language, and today's repository line still ends the output.
#[cfg(unix)]
fn assert_no_notice(case: &str, output: &str) {
    let shown = without_escapes(output);
    for code in ["en", "ko", "ja", "zh"] {
        let [docs, docs_url, star, _] = notice_lines(code);
        for line in [docs, docs_url, star] {
            assert!(!shown.contains(line), "{case}: {line:?} in {shown}");
        }
    }
    assert!(
        shown
            .trim_end()
            .ends_with("Documentation: https://github.com/modu-ai/moai-adk"),
        "{case}: {shown}"
    );
}

/// The environment of an installer run, as `run_sh_env` sets it, with a PATH of the system
/// folders unless `extra` names another.
#[cfg(unix)]
fn install_env(f: &Fixture, extra: &[(&str, &str)]) -> common::pty::Env {
    let release = |name: &str| format!("file://{}", f.release.root.join(name).display());
    let download = format!("file://{}", f.release.download.display());
    let home = f.home.to_string_lossy().into_owned();
    let log = f.log.to_string_lossy().into_owned();
    let (feed, api) = (release("releases.atom"), release("releases.json"));
    common::pty::env_with(
        &[
            ("HOME", home.as_str()),
            ("PATH", common::git::path_env().as_str()),
            ("LC_ALL", "C"),
            ("FAKE_LOG", log.as_str()),
            ("MOAI_RELEASE_BASE", download.as_str()),
            ("MOAI_RELEASE_FEED", feed.as_str()),
            ("MOAI_RELEASE_API", api.as_str()),
        ],
        extra,
    )
}

/// The program and the leading arguments that start an installer: `install.sh` under `sh`, or
/// `install.ps1` under the `pwsh` given.
#[cfg(unix)]
fn installer(pwsh: Option<&Path>) -> (PathBuf, Vec<String>) {
    match pwsh {
        None => (
            PathBuf::from("/bin/sh"),
            vec![install_sh().to_string_lossy().into_owned()],
        ),
        Some(p) => (
            p.to_path_buf(),
            vec![
                "-NoProfile".to_string(),
                "-File".to_string(),
                install_ps1().to_string_lossy().into_owned(),
            ],
        ),
    }
}

/// An installer run that a person watches at a terminal.
#[cfg(unix)]
fn terminal_install(
    f: &Fixture,
    pwsh: Option<&Path>,
    args: &[&str],
    extra: &[(&str, &str)],
) -> common::pty::Terminal {
    let (program, lead) = installer(pwsh);
    let mut t = common::pty::Terminal::new(program)
        .args(lead)
        .args(args)
        .cwd(&f.home);
    for (k, v) in install_env(f, extra) {
        t = t.env(k, v);
    }
    t
}

/// The screen of a terminal run that ended well.
#[cfg(unix)]
fn screen_of(t: common::pty::Terminal) -> String {
    let s = t.run();
    assert_eq!(s.code, Some(0), "{}", s.text);
    s.text
}

/// An installer run whose output is a pipe.
#[cfg(unix)]
fn piped_install(
    f: &Fixture,
    pwsh: Option<&Path>,
    args: &[&str],
    extra: &[(&str, &str)],
) -> String {
    let (program, lead) = installer(pwsh);
    let mut all: Vec<&str> = lead.iter().map(String::as_str).collect();
    all.extend_from_slice(args);
    let seen = common::pty::piped(program, &f.home, &install_env(f, extra), &all);
    assert_eq!(seen.code, Some(0), "{}{}", seen.stdout, seen.stderr);
    seen.stdout
}

/// A run in which a Go `moai` is first on PATH at a terminal.
#[cfg(unix)]
fn go_terminal_install(f: &Fixture, g: &GoOnPath, pwsh: Option<&Path>) -> String {
    let first = g.shim.to_string_lossy().into_owned();
    screen_of(terminal_install(
        f,
        pwsh,
        &["--language", "en", "--yes"],
        &[
            ("FAKE_UPDATE", "ok"),
            ("FAKE_GEN", "go"),
            ("FAKE_FIRST_PATH", first.as_str()),
            ("PATH", g.path.as_str()),
        ],
    ))
}

/// A preview that leaves a file in conflict, as `result.routing.hosts[].section.action`.
#[cfg(unix)]
const PREVIEW_CONFLICT: &str = r#","routing":{"hosts":[{"section":{"action":"conflict"}}]}"#;
/// A preview with a folder the plan could not take.
#[cfg(unix)]
const PREVIEW_BLOCKED: &str = r#","routing":{"hosts":[{"preflight":"blocked"}]}"#;
/// An applied answer whose run record is complete, and one that left a part undone.
#[cfg(unix)]
const RUN_COMPLETE: &str = r#","run":{"schema_version":1,"status":"complete","held":[]}"#;
#[cfg(unix)]
const RUN_PARTIAL: &str = r#","run":{"schema_version":1,"status":"partial","held":["agents"]}"#;

/// AC-1, AC-3: every way a finished install can end well at a terminal ends with the notice.
#[cfg(unix)]
fn finished_installs_end_with_the_notice(pwsh: Option<&Path>) {
    let args = ["--language", "en", "--yes"];
    for (case, extra) in [
        ("installed now", vec![("FAKE_UPDATE", "ok")]),
        ("already up to date", vec![("FAKE_UPDATE", "current")]),
        (
            "a complete run record",
            vec![("FAKE_UPDATE", "ok"), ("FAKE_APPLIED_EXTRA", RUN_COMPLETE)],
        ),
        ("after the home clean-up", vec![("FAKE_UPDATE", "home")]),
    ] {
        let (f, _) = home_fixture();
        eprintln!("case: {case}");
        assert_notice("en", &screen_of(terminal_install(&f, pwsh, &args, &extra)));
    }
    // A Go `moai` that was moved aside leaves no command waiting.
    let (f, _) = home_fixture();
    let g = go_fixture(&f, pwsh);
    let shown = go_terminal_install(&f, &g, pwsh);
    assert!(!g.shim.exists(), "the Go moai was not moved: {shown}");
    assert_notice("en", &shown);
}

/// A Go `moai` first on PATH in a folder of the fixture; for PowerShell the paths carry the real
/// names of the folders, which it compares.
#[cfg(unix)]
fn go_fixture(f: &Fixture, pwsh: Option<&Path>) -> GoOnPath {
    let mut g = go_on_path(f, true);
    if pwsh.is_some() {
        let tmp = f._tmp.path().to_string_lossy().into_owned();
        let real = fs::canonicalize(f._tmp.path())
            .expect("real tmp")
            .to_string_lossy()
            .into_owned();
        let swap = |p: &Path| PathBuf::from(p.to_string_lossy().replacen(&tmp, &real, 1));
        g.shim = swap(&g.shim);
        g.dir = swap(&g.dir);
        g.path = g.path.replace(&tmp, &real);
    }
    g
}

/// AC-2, AC-3: a run that is piped, refused, failed, without Claude Code, with something left in
/// conflict or undone, or with a Go `moai` left in place shows no notice.
#[cfg(unix)]
fn unfinished_installs_show_no_notice(pwsh: Option<&Path>) {
    let args = ["--language", "en", "--yes"];
    let (f, _) = home_fixture();
    assert_no_notice(
        "piped output",
        &piped_install(&f, pwsh, &args, &[("FAKE_UPDATE", "ok")]),
    );
    for (case, extra) in [
        ("the skill install failed", vec![("FAKE_UPDATE", "fail")]),
        (
            "the home clean-up failed",
            vec![("FAKE_UPDATE", "home_fail")],
        ),
        (
            "a conflict stays beside what was written",
            vec![
                ("FAKE_UPDATE", "ok"),
                ("FAKE_PREVIEW_EXTRA", PREVIEW_CONFLICT),
            ],
        ),
        (
            "nothing to apply, but a conflict stays",
            vec![
                ("FAKE_UPDATE", "current"),
                ("FAKE_PREVIEW_EXTRA", PREVIEW_CONFLICT),
            ],
        ),
        (
            "a folder is blocked",
            vec![
                ("FAKE_UPDATE", "current"),
                ("FAKE_PREVIEW_EXTRA", PREVIEW_BLOCKED),
            ],
        ),
        (
            "a part was left undone",
            vec![("FAKE_UPDATE", "ok"), ("FAKE_APPLIED_EXTRA", RUN_PARTIAL)],
        ),
        // A Go moai whose file cannot be named stays where it is.
        (
            "a Go moai left in place",
            vec![("FAKE_UPDATE", "ok"), ("FAKE_GEN", "go")],
        ),
    ] {
        let (f, _) = home_fixture();
        assert_no_notice(case, &screen_of(terminal_install(&f, pwsh, &args, &extra)));
    }
    // A Go `moai` in a folder the person cannot write to is asked about and stays where it is,
    // with the command to move it printed: a command is waiting, so there is no notice.
    {
        use std::os::unix::fs::PermissionsExt;
        let (f, _) = home_fixture();
        let g = go_fixture(&f, pwsh);
        fs::set_permissions(&g.dir, fs::Permissions::from_mode(0o555)).expect("lock the folder");
        // A user who can write anyway (root) makes this case meaningless: the lock is not one.
        let locked = fs::write(g.dir.join(".probe"), b"x").is_err();
        let shown = go_terminal_install(&f, &g, pwsh);
        fs::set_permissions(&g.dir, fs::Permissions::from_mode(0o755)).expect("unlock the folder");
        if locked {
            assert!(g.shim.exists(), "the Go moai was moved: {shown}");
            assert_no_notice("a Go moai in a folder that cannot be written", &shown);
        } else {
            eprintln!("not_run: this user can write a folder with mode 0555");
        }
    }
    // No Claude Code: no `claude` command and no folder of it.
    let f = fixture();
    assert_no_notice(
        "no Claude Code",
        &screen_of(terminal_install(&f, pwsh, &args, &[("FAKE_UPDATE", "ok")])),
    );
}

#[cfg(unix)]
#[test]
fn star_notice_ends_a_finished_install_at_a_terminal() {
    if !skip_unless_xz() {
        return;
    }
    finished_installs_end_with_the_notice(None);
    // `curl ... | sh`: standard input is the pipe, the person still reads the output.
    let (f, _) = home_fixture();
    let t = terminal_install(
        &f,
        None,
        &["--language", "en", "--yes"],
        &[("FAKE_UPDATE", "ok")],
    );
    assert_notice("en", &screen_of(t.stdin_not_a_terminal()));
}

#[cfg(unix)]
#[test]
fn star_notice_is_absent_when_the_install_is_not_finished_for_a_person() {
    if !skip_unless_xz() {
        return;
    }
    unfinished_installs_show_no_notice(None);
    let (f, log) = home_fixture();
    let t = terminal_install(
        &f,
        None,
        &["--language", "en"],
        &[
            ("FAKE_UPDATE", "ok"),
            ("FAKE_UPDATE_LOG", log.to_str().expect("utf8")),
        ],
    );
    assert_no_notice("answered no", &screen_of(t.answer(b"n\n")));
    assert_eq!(update_calls(&log), calls_of(&[&["update", "--json"]]));
}

#[cfg(unix)]
#[test]
fn star_notice_ps1_ends_a_finished_install_at_a_terminal() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    finished_installs_end_with_the_notice(Some(&pwsh));
}

/// Answers `n` to the one question of an `install.ps1` run at a terminal. Its prompt ends with
/// `[y/N]: `, which `common::pty::Terminal` does not take for a question.
#[cfg(unix)]
fn ps1_answered_no(f: &Fixture, pwsh: &Path, extra: &[(&str, &str)]) -> String {
    use std::io::{Read, Write};
    let (master, slave) = common::pty::open_pty();
    let (program, lead) = installer(Some(pwsh));
    let mut cmd = Command::new(program);
    cmd.args(lead).args(["--language", "en"]).clean_env();
    for (k, v) in install_env(f, extra) {
        cmd.env(k, v);
    }
    cmd.current_dir(&f.home)
        .stdin(slave.try_clone().expect("stdin"))
        .stdout(slave.try_clone().expect("stdout"))
        .stderr(slave);
    let mut child = cmd.spawn().expect("pwsh runs");
    drop(cmd);
    let mut reader = fs::File::from(master);
    let mut writer = reader.try_clone().expect("pty writer");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n @ 1..) = reader.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut seen = Vec::new();
    let mut answered = false;
    let end = std::time::Instant::now() + common::pty::LIMIT * 2;
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(bytes) => seen.extend(bytes),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if child.try_wait().expect("wait").is_some() {
                    break;
                }
            }
        }
        if !answered && without_escapes(&String::from_utf8_lossy(&seen)).ends_with("[y/N]: ") {
            writer.write_all(b"n\r").expect("answer");
            answered = true;
        }
        if std::time::Instant::now() > end {
            let _ = child.kill();
            panic!("still running: {}", String::from_utf8_lossy(&seen));
        }
    }
    let status = child.wait().expect("wait");
    let shown = String::from_utf8_lossy(&seen).replace("\r\n", "\n");
    assert!(answered, "no question: {shown}");
    assert_eq!(status.code(), Some(0), "{shown}");
    shown
}

#[cfg(unix)]
#[test]
fn star_notice_ps1_is_absent_when_the_install_is_not_finished_for_a_person() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    unfinished_installs_show_no_notice(Some(&pwsh));
    let (f, log) = home_fixture();
    let shown = ps1_answered_no(
        &f,
        &pwsh,
        &[
            ("FAKE_UPDATE", "ok"),
            ("FAKE_UPDATE_LOG", log.to_str().expect("utf8")),
        ],
    );
    assert_no_notice("answered no", &shown);
    assert_eq!(update_calls(&log), calls_of(&[&["update", "--json"]]));
}

/// AC-6: the notice speaks the conversation language the run settled, from `--language` or from
/// `MOAI_LANGUAGE`, also when HOME already records another one.
#[cfg(unix)]
fn the_notice_speaks_the_settled_language(pwsh: Option<&Path>) {
    for code in ["ko", "ja", "zh", "en"] {
        let (f, _) = home_fixture();
        let t = terminal_install(
            &f,
            pwsh,
            &["--language", code, "--yes"],
            &[("FAKE_UPDATE", "ok")],
        );
        assert_notice(code, &screen_of(t));
    }
    let (f, _) = home_fixture();
    fs::create_dir_all(f.language_file().parent().expect("config folder")).expect("config");
    fs::write(
        f.language_file(),
        "language:\n  conversation_language: ko\n",
    )
    .expect("recorded");
    let t = terminal_install(
        &f,
        pwsh,
        &["--yes"],
        &[("FAKE_UPDATE", "ok"), ("MOAI_LANGUAGE", "ja")],
    );
    assert_notice("ja", &screen_of(t));
}

#[cfg(unix)]
#[test]
fn star_notice_language_sh() {
    if !skip_unless_xz() {
        return;
    }
    the_notice_speaks_the_settled_language(None);
}

#[cfg(unix)]
#[test]
fn star_notice_language_ps1() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    the_notice_speaks_the_settled_language(Some(&pwsh));
}

/// The one exception to "MoAI's own messages stay English" is named where that is promised, and
/// the code of `install.ps1` stays ASCII.
#[cfg(unix)]
#[test]
fn star_notice_is_named_in_the_help_as_the_exception_to_english() {
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let sentence = "MoAI's own messages stay English, except the documentation and star notice \
                    that ends a finished install.";
    let f = fixture();
    let r = f.run_sh(&["--help"]);
    assert!(flat(&r.stdout).contains(sentence), "{}", r.stdout);
    let ps1 = fs::read_to_string(install_ps1()).expect("install.ps1");
    let usage: String = ps1
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("Write-Host \"")
                .and_then(|l| l.strip_suffix('"'))
        })
        .collect::<Vec<_>>()
        .join(" ");
    assert!(flat(&usage).contains(sentence), "{usage}");
    for line in ps1.lines().filter(|l| !l.trim_start().starts_with('#')) {
        assert!(line.is_ascii(), "non-ASCII code in install.ps1: {line}");
    }
}

// --- the improvement participation question (SPEC-20261208-improvement-participation) -----------

#[cfg(unix)]
const ASK_EN: &str = "Take part in improving MoAI?";
#[cfg(unix)]
const ASK_KO: &str = "사용자 개선 참여에 동의할까요?";

/// The answer the fake `moai participation` recorded, if any.
#[cfg(unix)]
fn participation_recorded(f: &Fixture) -> Option<String> {
    fs::read_to_string(f.st(&["config", "participation.yaml"]))
        .ok()
        .map(|s| s.trim().to_string())
}

/// What the fake `moai participation` was called with, one call per line.
#[cfg(unix)]
fn participation_calls(f: &Fixture) -> Vec<String> {
    fs::read_to_string(f._tmp.path().join("participation.log"))
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// The environment of a finished, up-to-date install whose `moai` knows `participation`.
#[cfg(unix)]
fn participation_env<'a>(f: &Fixture, more: &[(&'a str, &'a str)]) -> Vec<(String, String)> {
    let log = f._tmp.path().join("participation.log");
    let mut env = vec![
        ("FAKE_UPDATE".to_string(), "current".to_string()),
        ("FAKE_PARTICIPATION".to_string(), "1".to_string()),
        (
            "FAKE_PARTICIPATION_LOG".to_string(),
            log.to_string_lossy().into_owned(),
        ),
    ];
    env.extend(more.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    env
}

#[cfg(unix)]
fn participation_run(
    f: &Fixture,
    pwsh: Option<&Path>,
    args: &[&str],
    more: &[(&str, &str)],
) -> common::pty::Terminal {
    let env = participation_env(f, more);
    let pairs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    terminal_install(f, pwsh, args, &pairs)
}

/// AC-1, AC-2 (REQ-1, REQ-3, REQ-26, REQ-27): the install ends by asking once, before the
/// notice; Enter, `y` and `yes` in any case record on, every other answer records off and the
/// end of input records nothing.
#[cfg(unix)]
fn participation_is_asked_and_recorded(pwsh: Option<&Path>) {
    for (answer, want) in [
        (&b"\n"[..], Some("on")),
        (b"y\n", Some("on")),
        (b"YES\n", Some("on")),
        (b"  Yes  \n", Some("on")),
        (b"n\n", Some("off")),
        (b"no\n", Some("off")),
        (b"maybe\n", Some("off")),
        (b"\x04", None),
    ] {
        // Ctrl-D closes the input only where the host closes it: install.ps1 says so itself (the
        // note above `Read-Answer`), and pwsh on Linux keeps waiting at the question, so the case
        // hung until the pty helper killed it at three limits of wall. The end-of-input rule is
        // still run by the sh installer on every machine and by pwsh on macOS.
        if answer == b"\x04".as_slice() && pwsh.is_some() && cfg!(target_os = "linux") {
            eprintln!("not_run: Ctrl-D at the question under pwsh on Linux (the host does not close the input)");
            continue;
        }
        // The case is named on stderr first: the pty helper's own panic does not say which it ran.
        eprintln!("participation answer {answer:?}");
        let (f, _) = home_fixture();
        let case = format!("answer {answer:?}");
        let screen = without_escapes(&screen_of(
            participation_run(&f, pwsh, &["--language", "en"], &[]).answer(answer),
        ));
        assert_eq!(screen.matches(ASK_EN).count(), 1, "{case}: {screen}");
        let asked = screen.find(ASK_EN).expect("question");
        let docs = screen
            .find("Read the official documentation:")
            .expect("notice");
        assert!(asked < docs, "{case}: the question comes first:\n{screen}");
        assert_notice("en", &screen);
        assert_eq!(participation_recorded(&f).as_deref(), want, "{case}");
        let written = want.map(|w| format!("participation {w} --if-absent"));
        let mut calls = vec!["participation".to_string()];
        calls.extend(written);
        assert_eq!(participation_calls(&f), calls, "{case}");
        // An answer is asked for once; the end of input leaves the question for the next run.
        if want.is_some() {
            let again = without_escapes(&screen_of(participation_run(
                &f,
                pwsh,
                &["--language", "en"],
                &[],
            )));
            assert!(!again.contains(ASK_EN), "{case}: {again}");
            assert_notice("en", &again);
        }
    }
    // The question speaks the language the run settled.
    let (f, _) = home_fixture();
    let screen = without_escapes(&screen_of(
        participation_run(&f, pwsh, &["--language", "ko"], &[]).answer(b"\n"),
    ));
    assert!(!screen.contains(ASK_EN), "{screen}");
    let asked = screen.find(ASK_KO).expect("question in Korean");
    assert!(
        asked < screen.find("공식 문서는").expect("notice"),
        "{screen}"
    );
}

/// AC-1, AC-2 (REQ-3, REQ-7, REQ-8): no question and no write with `--yes`, on a pipe, without a
/// terminal to ask at, in a CI or agent session, when an answer is recorded, when the installed
/// `moai` has no such command and when HOME has no state folder to hold the answer.
#[cfg(unix)]
fn participation_is_not_asked_when_it_must_not(pwsh: Option<&Path>) {
    let (f, _) = home_fixture();
    let shown = screen_of(participation_run(
        &f,
        pwsh,
        &["--language", "en", "--yes"],
        &[],
    ));
    assert!(!shown.contains(ASK_EN), "--yes: {shown}");
    assert_eq!(participation_calls(&f), Vec::<String>::new(), "--yes");
    assert_eq!(participation_recorded(&f), None, "--yes");

    let (f, _) = home_fixture();
    let env = participation_env(&f, &[]);
    let pairs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let shown = piped_install(&f, pwsh, &["--language", "en"], &pairs);
    assert!(!shown.contains(ASK_EN), "pipe: {shown}");
    assert_eq!(participation_calls(&f), Vec::<String>::new(), "pipe");

    let (f, _) = home_fixture();
    let shown =
        screen_of(participation_run(&f, pwsh, &["--language", "en"], &[]).stdin_not_a_terminal());
    assert!(!shown.contains(ASK_EN), "no terminal to ask at: {shown}");
    assert_eq!(participation_calls(&f), Vec::<String>::new(), "no terminal");

    for (name, value) in [
        ("CI", "1"),
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_CHILD_SESSION", "1"),
    ] {
        let (f, _) = home_fixture();
        let shown = screen_of(participation_run(
            &f,
            pwsh,
            &["--language", "en"],
            &[(name, value)],
        ));
        assert!(!shown.contains(ASK_EN), "{name}: {shown}");
        assert_eq!(participation_calls(&f), Vec::<String>::new(), "{name}");
        assert_eq!(participation_recorded(&f), None, "{name}");
    }

    // An older `moai` with no `participation`: nothing is asked and the install still ends well.
    let (f, _) = home_fixture();
    let shown = screen_of(terminal_install(
        &f,
        pwsh,
        &["--language", "en"],
        &[("FAKE_UPDATE", "current")],
    ));
    assert!(!shown.contains(ASK_EN), "older moai: {shown}");
    assert_notice("en", &shown);

    // No state folder to hold the answer: the question would record nothing, so it is not asked.
    let (f, _) = home_fixture();
    let nowhere = f._tmp.path().join("nowhere");
    let nowhere = nowhere.to_string_lossy().into_owned();
    let shown = screen_of(participation_run(
        &f,
        pwsh,
        &["--language", "en"],
        &[("FAKE_PARTICIPATION_ROOT", nowhere.as_str())],
    ));
    assert!(!shown.contains(ASK_EN), "no state folder: {shown}");
    assert_eq!(
        participation_calls(&f),
        ["participation"],
        "no state folder"
    );
}

#[cfg(unix)]
#[test]
fn participation_is_asked_and_recorded_sh() {
    if !skip_unless_xz() {
        return;
    }
    participation_is_asked_and_recorded(None);
}

#[cfg(unix)]
#[test]
fn participation_is_not_asked_when_it_must_not_sh() {
    if !skip_unless_xz() {
        return;
    }
    participation_is_not_asked_when_it_must_not(None);
}

#[cfg(unix)]
#[test]
fn participation_ps1_is_asked_and_recorded() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    participation_is_asked_and_recorded(Some(&pwsh));
}

#[cfg(unix)]
#[test]
fn participation_ps1_is_not_asked_when_it_must_not() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    participation_is_not_asked_when_it_must_not(Some(&pwsh));
}

/// REQ-7 is stated where a person reads it: the help of both scripts says `--yes` never asks.
#[cfg(unix)]
#[test]
fn participation_is_named_in_the_help_beside_yes() {
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let f = fixture();
    let r = f.run_sh(&["--help"]);
    let sentence = "--yes never asks the improvement participation question";
    assert!(flat(&r.stdout).contains(sentence), "{}", r.stdout);
    let ps1 = fs::read_to_string(install_ps1()).expect("install.ps1");
    let usage: String = ps1
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("Write-Host \"")
                .and_then(|l| l.strip_suffix('"'))
        })
        .collect::<Vec<_>>()
        .join(" ");
    assert!(flat(&usage).contains(sentence), "{usage}");
}

// ---- a fresh install and the card ledger (SPEC-20261213-fresh-home-marker) ------------------

/// The installed command run the way a person runs it, in the fixture HOME.
#[cfg(unix)]
fn run_installed(f: &Fixture, cli: &Path, args: &[&str]) -> serde_json::Value {
    let out = Command::new(cli)
        .args(args)
        .clean_env()
        .env("HOME", &f.home)
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .current_dir(&f.home)
        .output()
        .expect("the installed moai runs");
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}

/// AC-1: after `install.sh` on an empty HOME the ledger can be registered at once. The release's
/// `moai` runs this build, so `install-inspect` and the registration are the product's own
/// against the layout the installer really makes.
#[cfg(unix)]
#[test]
fn a_fresh_install_can_register_the_ledger() {
    if !skip_unless_xz() {
        return;
    }
    let real = format!("#!/bin/sh\nexec '{}' \"$@\"\n", common::MOAI_BIN);
    for own_folder in [false, true] {
        let f = fixture();
        f.release
            .add(f._tmp.path(), "4.2650.0", Some(&real), None, true, &[]);
        let elsewhere = f._tmp.path().join("commands");
        let folder = elsewhere.to_string_lossy().into_owned();
        let mut args = vec!["--version", "4.2650.0", "--language", "en", "--yes"];
        if own_folder {
            args.extend(["--install-dir", folder.as_str()]);
        }
        let r = f.run_sh(&args);
        assert_eq!(r.code, 0, "{}", r.text());
        let cli = if own_folder {
            elsewhere.join("moai")
        } else {
            f.st(&["path", "moai"])
        };

        let project = f._tmp.path().join("project");
        let state = project.join(moai_cli::PROJECT_STATE_DIR);
        fs::create_dir_all(&state).expect("project state");
        fs::write(
            state.join("project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
        )
        .expect("profile");
        let project = project.to_string_lossy().into_owned();
        let plan = run_installed(&f, &cli, &["ledger-register-plan", &project]);
        assert_eq!(plan["result"]["action"], json!("register"), "{plan}");
        let digest = plan["result"]["plan_digest"].as_str().expect("digest");
        let applied = run_installed(
            &f,
            &cli,
            &[
                "ledger-register-apply",
                &project,
                "--plan-digest",
                digest,
                "--permission-reference",
                "user approved in the fixture",
            ],
        );
        assert_eq!(applied["ok"], json!(true), "{applied}");
        assert!(
            f.st(&["projects", "demo"]).is_dir(),
            "no ledger folder: {applied}"
        );
    }
}

/// The `home_not_ready` text of a preview; the backticks must reach the screen as text.
#[cfg(unix)]
const NOT_READY: &str = "~/state holds 1 entries this version does not write: `cache`.";

/// AC-9: a preview that says the HOME is not ready ends the install with that one warning line,
/// whether or not anything is to apply; without the field there is no such line.
#[cfg(unix)]
fn a_home_that_is_not_ready_prints_the_line_with(pwsh: Option<&Path>) {
    let field = format!(",\"home_not_ready\":\"{NOT_READY}\"");
    let field = field.as_str();
    let yes: &[&str] = &["--language", "en", "--yes"];
    let unasked: &[&str] = &["--language", "en"];
    for (case, args, extra, lines) in [
        (
            "installed now",
            yes,
            vec![("FAKE_UPDATE", "ok"), ("FAKE_PREVIEW_EXTRA", field)],
            1,
        ),
        (
            "nothing to apply",
            yes,
            vec![("FAKE_UPDATE", "current"), ("FAKE_PREVIEW_EXTRA", field)],
            1,
        ),
        (
            "nobody to ask",
            unasked,
            vec![("FAKE_UPDATE", "ok"), ("FAKE_PREVIEW_EXTRA", field)],
            1,
        ),
        (
            "read again after the home clean-up",
            yes,
            vec![("FAKE_UPDATE", "home"), ("FAKE_CLEANED_EXTRA", field)],
            1,
        ),
        ("a ready HOME", yes, vec![("FAKE_UPDATE", "ok")], 0),
    ] {
        let f = fixture();
        fs::create_dir(f.home.join(".claude")).expect("claude folder");
        let out = piped_install(&f, pwsh, args, &extra);
        let shown: Vec<&str> = out.lines().filter(|l| l.contains(NOT_READY)).collect();
        assert_eq!(shown.len(), lines, "{case}: {out}");
        assert!(
            shown.iter().all(|l| l.contains("[WARNING]")),
            "{case}: {out}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_home_that_is_not_ready_prints_the_line() {
    if !skip_unless_xz() {
        return;
    }
    a_home_that_is_not_ready_prints_the_line_with(None);
}

#[cfg(unix)]
#[test]
fn a_home_that_is_not_ready_prints_the_line_under_pwsh() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    a_home_that_is_not_ready_prints_the_line_with(Some(&pwsh));
}

/// A preview whose Claude host is blocked by a folder the plan may not take, with the reason and
/// the guided command's token, as `moai update --json` prints them.
#[cfg(unix)]
const BLOCKED_FIELD: &str = concat!(
    ",\"routing\":{\"hosts\":[{\"preflight\":\"blocked\",",
    "\"blocked_reason\":\"the folder is not managed here; use backup-then-replace\",",
    "\"apply_flag\":\"--confirm-backup-replace backup-replace:claude:0123456789abcdef\"}]}"
);
#[cfg(unix)]
const UP_TO_DATE: &str = "already installed and up to date";

/// AC-1 to AC-5: a preview with nothing to apply and a blocked host ends with the reason and the
/// finishing command and never with the up-to-date line, on the first read and on the read after
/// the home clean-up; the same previews without a blocked host still end with that line.
#[cfg(unix)]
fn a_blocked_host_is_not_reported_up_to_date_with(pwsh: Option<&Path>) {
    let args: &[&str] = &["--language", "en", "--yes"];
    for (case, digest, extra, blocked) in [
        (
            "first read",
            DIGEST,
            vec![
                ("FAKE_UPDATE", "current"),
                ("FAKE_PREVIEW_EXTRA", BLOCKED_FIELD),
            ],
            true,
        ),
        (
            "read after the home clean-up",
            DIGEST2,
            vec![
                ("FAKE_UPDATE", "home"),
                ("FAKE_CLEANED_NOTHING", "true"),
                ("FAKE_CLEANED_EXTRA", BLOCKED_FIELD),
            ],
            true,
        ),
        (
            "first read, nothing blocked",
            DIGEST,
            vec![("FAKE_UPDATE", "current")],
            false,
        ),
        (
            "read after the home clean-up, nothing blocked",
            DIGEST2,
            vec![("FAKE_UPDATE", "home"), ("FAKE_CLEANED_NOTHING", "true")],
            false,
        ),
    ] {
        let f = fixture();
        fs::create_dir(f.home.join(".claude")).expect("claude folder");
        let out = piped_install(&f, pwsh, args, &extra);
        if blocked {
            assert!(!out.contains(UP_TO_DATE), "{case}: {out}");
            assert!(
                out.contains("backup-then-replace"),
                "{case}: the reason: {out}"
            );
            let command = format!(
                "--confirm {digest} --confirm-backup-replace backup-replace:claude:0123456789abcdef"
            );
            assert!(out.contains(&command), "{case}: the command: {out}");
        } else {
            assert!(out.contains(UP_TO_DATE), "{case}: {out}");
            assert!(!out.contains("--confirm-backup-replace"), "{case}: {out}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_blocked_host_is_not_reported_up_to_date() {
    if !skip_unless_xz() {
        return;
    }
    a_blocked_host_is_not_reported_up_to_date_with(None);
}

#[cfg(unix)]
#[test]
fn a_blocked_host_is_not_reported_up_to_date_under_pwsh() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    a_blocked_host_is_not_reported_up_to_date_with(Some(&pwsh));
}

// ---- the earlier command folder: <state home>/bin/moai ---------------------------------------
// SPEC-20261214-install-old-bin-link: an earlier install put the command link at
// `<state home>/bin/moai`; users keep that folder first on PATH, so the link must follow the
// version this install places (a MoAI link), and anything else there is left as it is.

/// A HOME an earlier install made: `<state>/versions/<old>/bin/moai` (a fake `moai <old>`) and the
/// earlier command link `<state>/bin/moai` to it. Returns the earlier link.
#[cfg(unix)]
fn earlier_layout(f: &Fixture, old: &str) -> PathBuf {
    let old_bin = f.st(&["versions", old, "bin"]);
    fs::create_dir_all(&old_bin).expect("old version folder");
    let old_moai = old_bin.join("moai");
    fs::write(&old_moai, fake_cli(old)).expect("old moai");
    make_executable(&old_moai);
    let earlier = f.st(&["bin", "moai"]);
    fs::create_dir_all(earlier.parent().expect("bin folder")).expect("earlier bin folder");
    make_symlink(&old_moai, &earlier);
    earlier
}

/// An install run whose PATH puts `first_dir` before the usual folders.
#[cfg(unix)]
fn run_with_first(f: &Fixture, first_dir: &Path) -> Run {
    let path = format!("{}:{}", first_dir.display(), common::git::path_env());
    f.run_sh_env(&[], &[("PATH", path.as_str())])
}

/// `<file> --version`, the first line.
#[cfg(unix)]
fn version_line_of(file: &Path) -> String {
    let out = Command::new(file).arg("--version").output().expect("runs");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_string()
}

/// AC-1 (REQ-1, REQ-7): a link of an earlier install to an older version is moved to the version
/// just installed; the user's own link to it follows; nothing else of the earlier install is
/// touched.
#[cfg(unix)]
#[test]
fn an_earlier_bin_link_to_an_older_version_is_moved_to_the_new_one() {
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let earlier = earlier_layout(&f, "1.0.0");
    let old_moai = f.st(&["versions", "1.0.0", "bin", "moai"]);
    let old_bytes = fs::read(&old_moai).expect("old bytes");
    let user_link = f.home.join(".local").join("bin").join("moai");
    fs::create_dir_all(user_link.parent().expect("local bin")).expect("local bin folder");
    make_symlink(&earlier, &user_link);
    assert_eq!(version_line_of(&earlier), "moai 1.0.0 (rust)");

    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    let new_moai = f.st(&["versions", "1.2.3", "bin", "moai"]);
    assert_eq!(fs::read_link(&earlier).expect("earlier link"), new_moai);
    assert_eq!(
        version_line_of(&earlier),
        "moai 1.2.3 (rust)",
        "{}",
        r.text()
    );
    // The user's own link still leads to the earlier link, and so to the new version.
    assert_eq!(fs::read_link(&user_link).expect("user link"), earlier);
    assert_eq!(version_line_of(&user_link), "moai 1.2.3 (rust)");
    // The older version folder and the new link folder are as they were.
    assert_eq!(fs::read(&old_moai).expect("old moai"), old_bytes);
    assert_eq!(
        fs::read_link(f.st(&["path", "moai"])).expect("path link"),
        new_moai
    );
    assert!(
        r.stdout.contains(&format!("Linked: {}", earlier.display())),
        "{}",
        r.stdout
    );
    // The temporary link name is gone.
    let names: Vec<String> = fs::read_dir(f.st(&["bin"]))
        .expect("bin folder")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["moai"], "{names:?}");
}

/// AC-2 (REQ-3, REQ-4): a link that already leads to the new version, and a folder that holds
/// no `moai` at all, are left exactly as they are; the folder is never made.
#[cfg(unix)]
#[test]
fn an_earlier_bin_link_that_is_current_or_absent_changes_nothing() {
    if !skip_unless_xz() {
        return;
    }
    // Absent: no earlier folder is made.
    let f = fixture();
    let r = f.run_sh(&[]);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(
        fs::symlink_metadata(f.st(&["bin"])).is_err(),
        "the earlier bin folder was made"
    );
    // Nothing there also means nothing said about it: no warning and no command to run.
    let earlier_text = f.st(&["bin", "moai"]).display().to_string();
    assert!(!r.text().contains(&earlier_text), "{}", r.text());
    assert!(!r.text().contains("earlier command link"), "{}", r.text());
    // Current: the link already leads to the version a second install places.
    let earlier = f.st(&["bin", "moai"]);
    fs::create_dir_all(earlier.parent().expect("bin folder")).expect("bin folder");
    make_symlink(&f.st(&["versions", "1.2.3", "bin", "moai"]), &earlier);
    let before = snapshot(&f.st(&["bin"]));
    let again = f.run_sh(&[]);
    assert_eq!(again.code, 0, "{}", again.text());
    assert_eq!(snapshot(&f.st(&["bin"])), before, "{}", again.text());
    assert!(!again.text().contains(&earlier_text), "{}", again.text());
}

/// AC-3 (REQ-5, REQ-6, REQ-7): a regular file, and a link that leaves the version folders, are
/// the user's: bytes and target stay, the output says what the entry is and shows the PATH line.
#[cfg(unix)]
#[test]
fn an_earlier_bin_file_that_is_not_ours_is_left_with_the_path_line() {
    if !skip_unless_xz() {
        return;
    }
    for case in ["file", "foreign_link"] {
        let f = fixture();
        let earlier = f.st(&["bin", "moai"]);
        fs::create_dir_all(earlier.parent().expect("bin folder")).expect("bin folder");
        let other = f._tmp.path().join("elsewhere");
        fs::create_dir_all(&other).expect("other folder");
        let other_moai = other.join("moai");
        fs::write(&other_moai, "#!/bin/sh\necho user moai\n").expect("user moai");
        make_executable(&other_moai);
        if case == "file" {
            fs::write(&earlier, "#!/bin/sh\necho user moai\n").expect("user file");
            make_executable(&earlier);
        } else {
            make_symlink(&other_moai, &earlier);
        }
        let before = snapshot(&f.st(&["bin"]));
        let r = run_with_first(&f, &f.st(&["bin"]));
        assert_eq!(r.code, 0, "{case}: {}", r.text());
        assert_eq!(snapshot(&f.st(&["bin"])), before, "{case}: {}", r.text());
        assert!(
            r.stdout.contains("left as it is") && r.stdout.contains(&earlier.display().to_string()),
            "{case}: {}",
            r.stdout
        );
        let line = format!("export PATH=\"{}:$PATH\"", f.st(&["path"]).display());
        assert!(
            r.stdout.contains(&line),
            "{case}: the PATH line: {}",
            r.stdout
        );
    }
}

/// AC-4 (REQ-2): a folder that cannot be written leaves the link and prints the command that
/// makes it; the install itself still succeeds.
#[cfg(unix)]
#[test]
fn an_unwritable_earlier_bin_folder_gets_the_command_only() {
    use std::os::unix::fs::PermissionsExt;
    if !skip_unless_xz() {
        return;
    }
    let f = fixture();
    let earlier = earlier_layout(&f, "1.0.0");
    let folder = f.st(&["bin"]);
    let old_target = fs::read_link(&earlier).expect("earlier link");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).expect("lock the folder");
    let locked = fs::write(folder.join(".probe"), b"x").is_err();
    let r = f.run_sh(&[]);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).expect("unlock the folder");
    if !locked {
        eprintln!("not_run: this user can write a folder with mode 0555");
        return;
    }
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(fs::read_link(&earlier).expect("earlier link"), old_target);
    let command = format!(
        "ln -sf -- '{}' '{}'",
        f.st(&["versions", "1.2.3", "bin", "moai"]).display(),
        earlier.display()
    );
    assert!(r.stdout.contains(&command), "the command: {}", r.stdout);
    assert!(!r.text().contains("sudo"), "{}", r.text());
}

/// AC-5 (REQ-8): the PowerShell installer carries the same step, in text only (no Windows run).
#[test]
fn the_ps1_installer_has_the_earlier_bin_step_in_text() {
    let ps1 = fs::read_to_string(install_ps1()).expect("install.ps1");
    for needle in [
        "$earlierBin",
        "earlier command folder",
        "not a version this installer placed",
        "left as it is",
        "Move-Item",
    ] {
        assert!(ps1.contains(needle), "install.ps1 lacks {needle:?}");
    }
    assert!(
        ps1.contains("Join-Path $stateHome \"bin\""),
        "the earlier folder is <state home>\\bin"
    );
}

/// REQ-8 under `pwsh` (this host, not Windows): the PowerShell installer moves a link of an
/// earlier install to the new version and leaves a user file in the same place as it is.
#[cfg(unix)]
#[test]
fn the_ps1_installer_moves_an_earlier_bin_link_under_pwsh() {
    let Some(pwsh) = pwsh() else {
        eprintln!("not_run: no pwsh on PATH");
        return;
    };
    if !skip_unless_xz() {
        return;
    }
    let ps1 = |f: &Fixture| {
        let g = go_on_path(f, true);
        let mut run = run_ps1_go(f, &g, &pwsh, &[]);
        // `run_ps1_go` names the Go shim as the first moai; this case has none, so read the
        // run as it ended and let the test body judge the folder.
        run.stdout = run.stdout.replace("\r\n", "\n");
        run
    };
    // A link to an older version follows the install.
    let f = fixture();
    let earlier = earlier_layout(&f, "1.0.0");
    let r = ps1(&f);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(
        fs::read_link(&earlier).expect("earlier link"),
        f.st(&["versions", "1.2.3", "bin", "moai"]),
        "{}",
        r.text()
    );
    // A user file in that place is left with its bytes.
    let f = fixture();
    let earlier = f.st(&["bin", "moai"]);
    fs::create_dir_all(earlier.parent().expect("bin folder")).expect("bin folder");
    fs::write(&earlier, "#!/bin/sh\necho user moai\n").expect("user file");
    let before = snapshot(&f.st(&["bin"]));
    let r = ps1(&f);
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(snapshot(&f.st(&["bin"])), before, "{}", r.text());
    assert!(r.text().contains("left as it is"), "{}", r.text());
}

/// SPEC-20261217-linux-glibc-baseline REQ-5 and REQ-6: when the downloaded `moai` cannot run,
/// the failure shows the captured stderr lines beside the message, and the invocation it
/// reports ran with standard input from /dev/null (SPEC-20261118-installer-stdin-null).
#[cfg(unix)]
#[test]
fn inspect_failure_shows_the_real_error_lines_with_stdin_null() {
    let f = fixture();
    let r = f.assert_refused_without_writes(
        &[],
        &[
            ("FAKE_INSPECT_FAIL", "GLIBC_2.34"),
            ("FAKE_STDIN_LOG", f.log.to_str().expect("log path")),
        ],
    );
    assert!(
        r.stderr
            .contains("The downloaded moai does not run on this machine:"),
        "{}",
        r.text()
    );
    assert!(
        r.stderr
            .contains("simulated loader failure: version GLIBC_2.34 not found (required by moai)"),
        "{}",
        r.text()
    );
    // The invocation the failure reports read no standard input: the fake logs the byte count
    // of what it was handed, and /dev/null is 0 bytes.
    assert_eq!(
        fs::read_to_string(&f.log).expect("the fake ran"),
        "install-inspect 0\n",
        "the inspect invocation read a non-empty standard input"
    );
}
