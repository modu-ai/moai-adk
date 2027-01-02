//! The background binary auto-update (SPEC-20261204-auto-install-update), driven through the
//! real binary: the hidden `auto-update-check` subcommand runs the check path directly (no
//! spawn involved), against a release server that is a local listener this test controls and
//! a temporary HOME. The real user state folder is never read or written: every run carries
//! a temporary HOME and a clean environment, and the release server serves only this test's
//! own bytes. AC-1 is the install and its failure cases; AC-2 is the notice, the status
//! line mark and the off states.

#![cfg(unix)]

mod common;

use common::home::TempHome;
use serde_json::json;
use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// The launcher name inside a version folder's `bin/` (bin_names).
fn launcher() -> String {
    format!("moai{}", std::env::consts::EXE_SUFFIX)
}

/// The binary asset name the release flow attaches (D-2): `moai-<os>-<arch>` plus the
/// executable suffix, from `std::env::consts` — the same rule the check reads.
fn binary_asset_name() -> String {
    format!(
        "moai-{}-{}{}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::consts::EXE_SUFFIX
    )
}

/// The bytes of a fake release binary (a runnable shell script). The check runs the written
/// binary once as `package-ensure` before it switches the link (SPEC-20261207-upgrade-path-v3
/// REQ-6): this fake answers that call the way a good build does, by laying out the package
/// folders beside itself, and prints its version for any other call.
fn release_bytes(version: &str) -> Vec<u8> {
    format!(
        "#!/bin/sh\nif [ \"$1\" = package-ensure ]; then\n  d=\"$(dirname \"$0\")/..\"\n  \
         mkdir -p \"$d/skills/moai\" \"$d/agents\" || exit 1\n  \
         echo ok > \"$d/skills/moai/SKILL.md\"\n  exit 0\nfi\necho {version}\n"
    )
    .into_bytes()
}

/// The checksum file one `sha256sum` line makes for `bytes`.
fn checksum_line(bytes: &[u8]) -> String {
    let hex = moai_cli::digest(bytes);
    format!(
        "{}  {}\n",
        hex.strip_prefix("sha256:").unwrap(),
        binary_asset_name()
    )
}

/// One release of the fake release feed: its tag (`moai-adk-v<version>`), whether it is a
/// pre-release, and its assets — `(name, bytes)` pairs, where an asset without bytes is
/// named in the metadata but answers 404 (a missing asset).
struct FeedRelease {
    version: String,
    prerelease: bool,
    assets: Vec<(String, Option<Vec<u8>>)>,
}

impl FeedRelease {
    /// The platform's binary and checksum assets, served bytes given (the checksum file is
    /// the true `sha256sum` line of `binary_bytes`).
    fn binary(version: &str, binary_bytes: Vec<u8>) -> FeedRelease {
        let name = binary_asset_name();
        FeedRelease {
            version: version.to_string(),
            prerelease: false,
            assets: vec![
                (name.clone(), Some(binary_bytes.clone())),
                (
                    format!("{name}.sha256"),
                    Some(checksum_line(&binary_bytes).into_bytes()),
                ),
            ],
        }
    }
}

/// A local release server: a listener thread that answers GET `/releases` with the feed's
/// metadata and GET `/assets/<name>` with the named asset's bytes, and records every
/// request path it saw. Dropped when the value goes.
struct Server {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
    done: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    /// Serves `releases` as the whole feed; the metadata's asset URLs point back at this
    /// listener, absolute, the way the GitHub releases API names them.
    fn serve(releases: Vec<FeedRelease>) -> Server {
        Server::serve_at(releases, None)
    }

    /// [`Server::serve`] with the host part of the asset URLs named by the metadata replaced
    /// by `asset_host` (`0.0.0.0:<port>` still reaches this listener, but is not a loopback
    /// name the update check accepts for a plain `http` URL).
    fn serve_at(releases: Vec<FeedRelease>, asset_host: Option<&dyn Fn(u16) -> String>) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        // The seam names the metadata URL, the way the production default names `.../releases`;
        // the asset URLs are absolute and name the listener's own root.
        let root = format!("http://{addr}");
        let base = format!("{root}/releases");
        let asset_root = asset_host.map_or_else(|| root.clone(), |host| host(addr.port()));
        let url = |name: &str| format!("{asset_root}/assets/{name}");
        let metadata = json!(releases
            .iter()
            .map(|r| {
                json!({
                    "tag_name": format!("moai-adk-v{}", r.version),
                    "prerelease": r.prerelease,
                    "assets": r
                        .assets
                        .iter()
                        .map(|(name, _)| json!({"name": name, "browser_download_url": url(name)}))
                        .collect::<Vec<_>>(),
                })
            })
            .collect::<Vec<_>>());
        let assets: std::collections::HashMap<String, Vec<u8>> = releases
            .into_iter()
            .flat_map(|r| r.assets)
            .filter_map(|(name, bytes)| bytes.map(|b| (name, b)))
            .collect();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let done = Arc::new(AtomicBool::new(false));
        let handle = {
            let (requests, done, assets, metadata) = (
                requests.clone(),
                done.clone(),
                Arc::new(assets),
                Arc::new(metadata.to_string()),
            );
            std::thread::spawn(move || {
                listener.set_nonblocking(true).unwrap();
                while !done.load(Ordering::SeqCst) {
                    let Ok((mut stream, _)) = listener.accept() else {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    };
                    // A socket accepted from a non-blocking listener is non-blocking on macOS:
                    // a body larger than the socket buffer (the real binary of AC-6) would be
                    // cut short by `WouldBlock`, so the stream blocks like a plain one.
                    stream.set_nonblocking(false).unwrap();
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    let path = read_request_path(&mut stream);
                    requests.lock().unwrap().push(path.clone());
                    let (status, body): (&str, Vec<u8>) = if path == "/releases" {
                        ("200 OK", metadata.as_bytes().to_vec())
                    } else if let Some(name) = path.strip_prefix("/assets/") {
                        match assets.get(name) {
                            Some(bytes) => ("200 OK", bytes.clone()),
                            None => ("404 Not Found", Vec::new()),
                        }
                    } else {
                        ("404 Not Found", Vec::new())
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\ncontent-type: application/octet-stream\r\n\
                         content-length: {}\r\nconnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(&body);
                    let _ = stream.flush();
                }
            })
        };
        Server {
            base,
            requests,
            done,
            handle: Some(handle),
        }
    }

    /// The request paths this server saw so far.
    fn seen(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.done.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// The request line's path of one GET, read until the header block ends. The per-read
/// bound of 5 s keeps one connection from hanging the server; the 30 s deadline keeps a
/// loaded machine from failing the request, because a child process that the scheduler
/// starves can take longer than one read timeout to send its first bytes (the lanes run
/// their cargo under a shared slot queue, and this suite saw exactly that failure).
fn read_request_path(stream: &mut std::net::TcpStream) -> String {
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if seen.windows(4).any(|w| w == b"\r\n\r\n") || seen.len() >= 64 * 1024 {
            break;
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => seen.extend_from_slice(&chunk[..n]),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                if std::time::Instant::now() >= deadline {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&seen);
    text.split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_string()
}

/// A temporary HOME that is this generation's (the marker makes the state folder one the
/// write check accepts), with an installed build `version` the bin link names: the layout
/// `<state>/versions/<version>/bin/<launcher>` and the relative link `<state>/path/<launcher>`.
fn layout(home: &TempHome, version: &str) -> (PathBuf, String) {
    home.make_rust_generation();
    let state = home.state_dir();
    let bin = state.join("versions").join(version).join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let exe = bin.join(launcher());
    common::write_executable(&exe, "#!/bin/sh\nexit 0\n");
    let path_dir = state.join("path");
    std::fs::create_dir_all(&path_dir).unwrap();
    let link = path_dir.join(launcher());
    let target = format!("../versions/{version}/bin/{}", launcher());
    // A second `layout` call on the same HOME re-points the link (the -dev test lays out
    // two builds in a row); a stale link of the earlier call is removed first.
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&target, &link).unwrap();
    (link, target)
}

/// One direct run of the check path: the hidden subcommand with the base URL seam, in the
/// temporary HOME, with a clean environment. Nothing is printed on success.
fn run_check(home: &TempHome, base_url: &str) -> std::process::Output {
    home.command(&["auto-update-check", "--base-url", base_url])
        .output()
        .unwrap()
}

fn assert_quiet_success(out: &std::process::Output) {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stdout.is_empty() && out.stderr.is_empty(),
        "the check stayed quiet, got stdout {:?} stderr {:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The bin link still names `target`, no version folder besides `keep` exists, and no
/// pending marker was written: the installation is exactly as it was.
fn assert_untouched(home: &TempHome, keep: &str, target: &str) {
    let state = home.state_dir();
    let link = state.join("path").join(launcher());
    let points = std::fs::read_link(&link).unwrap_or_else(|e| panic!("{}: {e}", link.display()));
    assert_eq!(points.to_str().unwrap(), target, "the bin link moved");
    let versions = state.join("versions");
    let mut names: Vec<String> = std::fs::read_dir(&versions)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec![keep.to_string()], "a version folder appeared");
    assert!(
        moai_cli::update::read_installed_pending(home.path()).is_none(),
        "a pending marker was written"
    );
}

/// The installed-not-applied state of a newer `version`, without driving the install: the
/// pending marker exactly as the check writes it (schema from the source of truth).
fn write_pending(home: &TempHome, version: &str) {
    let pending = moai_cli::update::installed_pending_file(home.path());
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    std::fs::write(
        &pending,
        json!({
            "schema_version": moai_cli::update::AUTO_UPDATE_PENDING_SCHEMA,
            "version": version,
        })
        .to_string(),
    )
    .unwrap();
}

/// AC-1 (REQ-1, REQ-2, REQ-3): a newer release installs after the checksum verifies — the
/// versions folder holds it, the bin link names it, the previous version stays, and the
/// pending marker names the installed version for the notice.
#[test]
fn a_newer_release_installs_after_its_checksum_verifies() {
    let home = TempHome::new();
    layout(&home, "4.2649.0");
    let bytes = release_bytes("4.2650.0");
    let server = Server::serve(vec![FeedRelease::binary("4.2650.0", bytes.clone())]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    let state = home.state_dir();
    // The new version folder holds the verified bytes.
    let installed = state
        .join("versions")
        .join("4.2650.0")
        .join("bin")
        .join(launcher());
    assert_eq!(
        std::fs::read(&installed).unwrap(),
        bytes,
        "the bytes expanded"
    );
    // The bin link names the new version and the old version stays installed and listed.
    let link = state.join("path").join(launcher());
    assert_eq!(
        std::fs::read_link(&link).unwrap().to_str().unwrap(),
        format!("../versions/4.2650.0/bin/{}", launcher())
    );
    assert!(state
        .join("versions")
        .join("4.2649.0")
        .join("bin")
        .join(launcher())
        .is_file());
    // The pending marker names the installed version; the window marker was written.
    assert_eq!(
        moai_cli::update::read_installed_pending(home.path()).as_deref(),
        Some("4.2650.0")
    );
    let stamp = std::fs::read_to_string(moai_cli::update::last_check_file(home.path())).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(
        stamp.trim().parse::<u64>().unwrap() + 60 > now,
        "the last-check marker names now: {stamp}"
    );
}

/// AC-1 (REQ-2): a checksum mismatch leaves the previous version and the bin link exactly
/// as they were.
#[test]
fn a_checksum_mismatch_leaves_the_previous_version_and_link_untouched() {
    let home = TempHome::new();
    let (_, target) = layout(&home, "4.2649.0");
    let bytes = release_bytes("4.2650.0");
    let wrong = checksum_line(b"not the served bytes");
    let name = binary_asset_name();
    let server = Server::serve(vec![FeedRelease {
        version: "4.2650.0".into(),
        prerelease: false,
        assets: vec![
            (name.clone(), Some(bytes)),
            (format!("{name}.sha256"), Some(wrong.into_bytes())),
        ],
    }]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_untouched(&home, "4.2649.0", &target);
    assert!(
        !home
            .state_dir()
            .join("versions")
            .join("4.2650.0")
            .join("bin")
            .join(launcher())
            .exists(),
        "the mismatched download was not expanded"
    );
}

/// AC-1 (REQ-2): an unverifiable (missing) checksum asset leaves everything untouched.
#[test]
fn a_missing_checksum_asset_leaves_everything_untouched() {
    let home = TempHome::new();
    let (_, target) = layout(&home, "4.2649.0");
    let name = binary_asset_name();
    // The checksum asset is named but serves nothing: its URL answers 404.
    let server = Server::serve(vec![FeedRelease {
        version: "4.2650.0".into(),
        prerelease: false,
        assets: vec![
            (name.clone(), Some(release_bytes("4.2650.0"))),
            (format!("{name}.sha256"), None),
        ],
    }]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_untouched(&home, "4.2649.0", &target);
}

/// AC-1 (REQ-2): a failed binary download leaves everything untouched.
#[test]
fn a_failed_binary_download_leaves_everything_untouched() {
    let home = TempHome::new();
    let (_, target) = layout(&home, "4.2649.0");
    let name = binary_asset_name();
    // The binary asset is named but serves nothing: its URL answers 404.
    let server = Server::serve(vec![FeedRelease {
        version: "4.2650.0".into(),
        prerelease: false,
        assets: vec![
            (name.clone(), None),
            (
                format!("{name}.sha256"),
                Some(checksum_line(&release_bytes("4.2650.0")).into_bytes()),
            ),
        ],
    }]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_untouched(&home, "4.2649.0", &target);
}

/// AC-1 (REQ-1): a check already done within the window runs again only on the next
/// window — the second run reaches no server and changes nothing, and an expired marker
/// lets the check through again.
#[test]
fn the_once_a_day_window_suppresses_the_second_check_until_it_expires() {
    let home = TempHome::new();
    let (_, target) = layout(&home, "4.2649.0");
    // The channel's newest release is the installed one: the check runs, changes nothing,
    // and writes the window marker.
    let server = Server::serve(vec![FeedRelease::binary(
        "4.2649.0",
        release_bytes("4.2649.0"),
    )]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_eq!(
        server.seen(),
        vec!["/releases".to_string()],
        "the first check fetched the metadata"
    );
    assert_untouched(&home, "4.2649.0", &target);
    assert!(moai_cli::update::last_check_file(home.path()).is_file());

    // A second check within the window reaches a server of its own never.
    let second = Server::serve(Vec::new());
    let out = run_check(&home, &second.base);
    assert_quiet_success(&out);
    assert!(second.seen().is_empty(), "the window suppressed the check");

    // A window marker older than a day lets the check through again.
    let yesterday = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - 86_400;
    std::fs::write(
        moai_cli::update::last_check_file(home.path()),
        yesterday.to_string(),
    )
    .unwrap();
    let out = run_check(&home, &second.base);
    assert_quiet_success(&out);
    assert_eq!(
        second.seen(),
        vec!["/releases".to_string()],
        "the window expired"
    );
}

/// AC-2 (REQ-5): the off profile setting makes the check touch nothing on disk and reach
/// nothing on the network.
#[test]
fn the_off_setting_makes_the_check_a_no_op() {
    let home = TempHome::new();
    layout(&home, "4.2649.0");
    let config = home.state_dir().join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("auto-update.yaml"),
        "{\"auto_update\": false}\n",
    )
    .unwrap();
    let server = Server::serve(vec![FeedRelease::binary(
        "4.2650.0",
        release_bytes("4.2650.0"),
    )]);
    let before = home.snapshot();
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert!(
        server.seen().is_empty(),
        "the off setting reached no server"
    );
    assert_eq!(home.snapshot(), before, "the off setting changed the HOME");
}

/// AC-2 (REQ-5): the off environment variable makes the check touch nothing.
#[test]
fn the_off_env_var_makes_the_check_a_no_op() {
    let home = TempHome::new();
    layout(&home, "4.2649.0");
    let server = Server::serve(vec![FeedRelease::binary(
        "4.2650.0",
        release_bytes("4.2650.0"),
    )]);
    let before = home.snapshot();
    let out = home
        .command(&["auto-update-check", "--base-url", &server.base])
        .env("MOAI_AUTO_UPDATE", "0")
        .output()
        .unwrap();
    assert_quiet_success(&out);
    assert!(
        server.seen().is_empty(),
        "the off variable reached no server"
    );
    assert_eq!(home.snapshot(), before, "the off variable changed the HOME");
}

/// AC-2 (REQ-5): a `-dev` running version and a build made with the local build counter
/// are each ignored — nothing is downloaded and nothing on disk changes.
#[test]
fn a_dev_running_version_makes_the_check_a_no_op() {
    let home = TempHome::new();
    let server = Server::serve(vec![FeedRelease::binary(
        "4.2650.0",
        release_bytes("4.2650.0"),
    )]);
    // The installed build is a development build (`-dev`), in the form of
    // SPEC-20261208-headver-build-week and in the earlier one.
    // SPEC-20261212-dev-build-version: a build of the next release number is one too.
    for dev in [
        "4.2650.0-dev+78",
        "4.2649.78-dev",
        "4.2650.1-dev+3",
        "4.2653.0-dev.3",
    ] {
        layout(&home, dev);
        let before = home.snapshot();
        let out = run_check(&home, &server.base);
        assert_quiet_success(&out);
        assert!(server.seen().is_empty(), "{dev} reached no server");
        assert_eq!(home.snapshot(), before, "{dev} changed the HOME");
    }

    // A release-versioned install, but the check runs under the local build counter.
    layout(&home, "4.2649.0");
    let before = home.snapshot();
    let out = home
        .command(&["auto-update-check", "--base-url", &server.base])
        .env("MOAI_LOCAL_BUILD", "5")
        .output()
        .unwrap();
    assert_quiet_success(&out);
    assert!(
        server.seen().is_empty(),
        "the local build counter reached no server"
    );
    assert_eq!(
        home.snapshot(),
        before,
        "the local build counter changed the HOME"
    );
}

/// AC-2 (REQ-2): the channel follows the installed binary's version — a release version
/// takes the newest non-prerelease, a pre-release version the newest prerelease.
#[test]
fn the_channel_follows_the_installed_version() {
    let name = binary_asset_name();
    // A release version installs the newest non-prerelease (4.2650.5, not the rc above it).
    let home = TempHome::new();
    layout(&home, "4.2649.0");
    let picked_bytes = release_bytes("4.2650.5");
    let server = Server::serve(vec![
        FeedRelease {
            version: "4.2651.0".into(),
            prerelease: true,
            assets: vec![(name.clone(), Some(release_bytes("4.2651.0")))],
        },
        FeedRelease {
            version: "4.2650.5".into(),
            prerelease: false,
            assets: vec![
                (name.clone(), Some(picked_bytes.clone())),
                (
                    format!("{name}.sha256"),
                    Some(checksum_line(&picked_bytes).into_bytes()),
                ),
            ],
        },
    ]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert!(
        home.state_dir().join("versions").join("4.2650.5").is_dir(),
        "the release channel took the release"
    );
    assert_eq!(
        moai_cli::update::read_installed_pending(home.path()).as_deref(),
        Some("4.2650.5")
    );

    // A pre-release version installs the newest prerelease, never the plain release.
    let home = TempHome::new();
    layout(&home, "2026.11.0-rc.2");
    let rc_bytes = release_bytes("4.2651.0");
    let server = Server::serve(vec![
        FeedRelease {
            version: "4.2652.0".into(),
            prerelease: false,
            assets: vec![(name.clone(), Some(release_bytes("4.2652.0")))],
        },
        FeedRelease {
            version: "4.2651.0".into(),
            prerelease: true,
            assets: vec![
                (name.clone(), Some(rc_bytes.clone())),
                (
                    format!("{name}.sha256"),
                    Some(checksum_line(&rc_bytes).into_bytes()),
                ),
            ],
        },
    ]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_eq!(
        moai_cli::update::read_installed_pending(home.path()).as_deref(),
        Some("4.2651.0"),
        "the rc channel took the prerelease"
    );
}

/// AC-2 (REQ-4): the next `moai` run prints one line naming the installed version with the
/// `/moai update` command.
#[test]
fn the_next_run_prints_the_installed_version_with_the_update_command() {
    let home = TempHome::new();
    layout(&home, "4.2649.0");
    write_pending(&home, "4.2650.0");
    // Any next run: the envelope command answers on stdout, the notice rides stderr alone.
    let out = home.command(&["heavy-slot-status"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("moai: update 4.2650.0 installed")
            && stderr.contains("apply it with moai update")
            && !stderr.contains("/moai update"),
        "the notice named the version and the terminal command: {stderr:?}"
    );
    assert_eq!(stderr.lines().count(), 1, "one line: {stderr:?}");

    // A `moai update` run clears the pending marker: the guidance was followed.
    let out = home.command(&["update", "--json"]).output().unwrap();
    let _ = out;
    assert!(
        moai_cli::update::read_installed_pending(home.path()).is_none(),
        "the update route cleared the pending marker"
    );
}

/// AC-2 (REQ-4): the status line names the installed version and the `/moai update`
/// command in one line while an installed version waits; without the pending marker the
/// mark stays away.
#[test]
fn the_status_line_names_the_update_command_while_a_version_waits() {
    let home = TempHome::new();
    home.make_rust_generation();
    let work = home.path().join("work/demo");
    std::fs::create_dir_all(&work).unwrap();
    let render = |work: &Path, home: &TempHome| {
        let tmp = tempfile::tempdir().unwrap();
        let stdin = json!({
            "session_id": "this-session",
            "cwd": work,
            "model": {"display_name": "Opus"},
            "workspace": {"current_dir": work, "project_dir": work},
        });
        let mut cmd = home.command(&["statusline", "--render-budget-ms", "3600000"]);
        cmd.current_dir(work)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("TMPDIR", tmp.path())
            .env("NO_COLOR", "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let before = render(&work, &home);
    assert!(
        !before.contains('🙏'),
        "no pending marker, no mark: {before}"
    );

    // The pending marker names the installed version (the check wrote it after its install).
    write_pending(&home, "4.2650.0");
    let out = render(&work, &home);
    assert!(
        out.contains("(🙏 moai update)") && !out.contains("/moai update"),
        "the mark names the command: {out}"
    );
    assert!(
        out.contains("-> 4.2650.0"),
        "the line names the installed version: {out}"
    );
}

/// SPEC-20261207-auto-update-version-guard AC-2 and AC-6 (REQ-2, REQ-7): a release whose tag
/// version is not `<head>.<yearweek>.<build>[-dev]` installs nothing: no folder (the path
/// character ones would reach outside `versions/`), no link move, no marker, and the check
/// asks for the metadata only, never for an asset.
#[test]
fn a_tag_version_that_is_not_headver_writes_nothing() {
    for bad in [
        "4.2650.1/../../x",
        "../4.2650.1",
        "4.2650.1 x",
        "4.2650.1-rc.1",
        "2026.11.0-rc.3",
        "..",
    ] {
        let home = TempHome::new();
        let (_, target) = layout(&home, "4.2649.0");
        let server = Server::serve(vec![FeedRelease::binary(bad, release_bytes("4.2650.1"))]);
        let out = run_check(&home, &server.base);
        assert_quiet_success(&out);
        assert_untouched(&home, "4.2649.0", &target);
        assert!(
            !home.state_dir().join("x").exists(),
            "{bad:?} wrote beside the versions folder"
        );
        assert_eq!(
            server.seen(),
            vec!["/releases".to_string()],
            "{bad:?}: the check asked for an asset of a release it must skip"
        );
    }
}

/// AC-3 (REQ-3): the first candidate is checked like every other. A bad tag listed first is
/// skipped (it used to become the best candidate unread), and the good release behind it
/// installs.
#[test]
fn a_bad_first_candidate_is_skipped_and_the_good_one_installs() {
    let home = TempHome::new();
    layout(&home, "4.2649.0");
    let good = release_bytes("4.2650.0");
    let server = Server::serve(vec![
        FeedRelease::binary("4.2651.0/x", release_bytes("4.2651.0")),
        FeedRelease::binary("4.2650.0", good.clone()),
    ]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_eq!(
        moai_cli::update::read_installed_pending(home.path()).as_deref(),
        Some("4.2650.0"),
        "the good release installed"
    );
    let installed = home
        .state_dir()
        .join("versions")
        .join("4.2650.0")
        .join("bin")
        .join(launcher());
    assert_eq!(std::fs::read(&installed).unwrap(), good);
    let names: Vec<String> = std::fs::read_dir(home.state_dir().join("versions"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names.len(),
        2,
        "only the old and the good folder: {names:?}"
    );
}

/// AC-5 (REQ-6): a base URL that is plain `http` on a host that is not a loopback name is not
/// requested at all (`0.0.0.0` reaches this listener, so a fetch would be seen and installed).
#[test]
fn a_plain_http_base_url_on_another_host_is_not_requested() {
    let home = TempHome::new();
    let (_, target) = layout(&home, "4.2649.0");
    let server = Server::serve(vec![FeedRelease::binary(
        "4.2650.0",
        release_bytes("4.2650.0"),
    )]);
    let other = server.base.replacen("127.0.0.1", "0.0.0.0", 1);
    assert_ne!(
        other, server.base,
        "the base URL names the loopback address"
    );
    let out = run_check(&home, &other);
    assert_quiet_success(&out);
    assert_untouched(&home, "4.2649.0", &target);
    assert!(
        server.seen().is_empty(),
        "the check requested a base URL it must refuse: {:?}",
        server.seen()
    );
}

/// AC-4 and AC-6 (REQ-5, REQ-7): asset URLs that are plain `http` on a host that is not a
/// loopback name are skipped before any request: `0.0.0.0` reaches this very listener, so a
/// check that fetched it would install, and the listener would see an asset request.
#[test]
fn a_plain_http_asset_on_another_host_is_skipped() {
    let home = TempHome::new();
    let (_, target) = layout(&home, "4.2649.0");
    let server = Server::serve_at(
        vec![FeedRelease::binary("4.2650.0", release_bytes("4.2650.0"))],
        Some(&|port| format!("http://0.0.0.0:{port}")),
    );
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_untouched(&home, "4.2649.0", &target);
    assert_eq!(
        server.seen(),
        vec!["/releases".to_string()],
        "the check asked for an asset over plain http on another host"
    );
}

/// AC-6 (REQ-6): a newer release installs bin and package before the link switches, and the
/// next `moai update` from the installed binary goes through. The server hands out this very
/// build, so the written binary really is a moai that carries its package.
#[test]
fn a_newer_release_installs_its_whole_version_before_the_link_switches() {
    let home = TempHome::new();
    layout(&home, "4.2649.0");
    let bytes = std::fs::read(common::MOAI_BIN).unwrap();
    let server = Server::serve(vec![FeedRelease::binary("4.2650.0", bytes)]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    let state = home.state_dir();
    let folder = state.join("versions").join("4.2650.0");
    let link = state.join("path").join(launcher());
    assert_eq!(
        std::fs::read_link(&link).unwrap().to_str().unwrap(),
        format!("../versions/4.2650.0/bin/{}", launcher()),
        "the link names the new version; the server saw {:?}, versions hold {:?}",
        server.seen(),
        TempHome::names_in(&state.join("versions"))
    );
    assert!(
        folder.join("skills/moai/SKILL.md").is_file(),
        "the skills sit beside the binary"
    );
    assert!(
        folder.join("agents").is_dir(),
        "the agents sit beside the binary"
    );
    // The next update, run from the installed binary, passes (a preview, nothing confirmed).
    let installed = folder.join("bin").join(launcher());
    let next = home
        .command_for(&installed, &["update"])
        .env("PATH", common::git::path_env())
        .env("LC_ALL", "C")
        .current_dir(home.path())
        .output()
        .unwrap();
    assert_eq!(
        next.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&next.stdout),
        String::from_utf8_lossy(&next.stderr)
    );
}

/// AC-7 (REQ-7): a written binary whose package check exits 1 leaves the link, the other
/// version folders and the pending marker as they were, and the folder this run created is
/// gone.
#[test]
fn a_failed_package_check_leaves_the_previous_link() {
    let home = TempHome::new();
    let (_, target) = layout(&home, "4.2649.0");
    let server = Server::serve(vec![FeedRelease::binary(
        "4.2650.0",
        b"#!/bin/sh\nexit 1\n".to_vec(),
    )]);
    let out = run_check(&home, &server.base);
    assert_quiet_success(&out);
    assert_untouched(&home, "4.2649.0", &target);
}
