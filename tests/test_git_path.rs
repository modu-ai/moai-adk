// A test run resolves real git directly, not the xcrun shim `/usr/bin/git`.
// The nextest setup script `tools/test_git_path.sh` runs once per run, puts a folder holding
// only the real git first on PATH (through `$NEXTEST_ENV`), and this test reads the same PATH
// the test processes get. Without that wiring the first `git` on PATH is still the shim and
// the assertion below names it — that is the RED this file was written for.
//
// The script replaces the shim only. A run whose first git is another one keeps that git: the
// developer folder's git can be far older than it (release run 48007376563 ran 12023 macOS
// tests on such a git instead of the runner's own, and 20 of them failed).
//
// On Linux and Windows the body is empty (the work is compiled in only for macOS), so those
// platforms keep today's behaviour whatever this file holds.
mod common;
#[test]
fn tests_resolve_git_without_the_xcrun_shim() {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;

        let path = std::env::var("PATH").expect("PATH must be set in the test environment");
        let first_git = std::env::split_paths(&path)
            .find_map(|dir| {
                let candidate = dir.join("git");
                let meta = std::fs::metadata(&candidate).ok()?;
                (meta.is_file() && meta.permissions().mode() & 0o111 != 0).then_some(candidate)
            })
            .expect("no executable git found on PATH");
        assert_ne!(
            first_git,
            std::path::PathBuf::from("/usr/bin/git"),
            "the first git on PATH is still the xcrun shim /usr/bin/git (PATH = {path:?}); \
             the setup script tools/test_git_path.sh did not put the real git first"
        );
    }
}

/// The setup script itself, run from a copy so that its link folder stays in a temporary folder.
#[cfg(target_os = "macos")]
mod setup_script {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    const SCRIPT: &str = include_str!("../tools/test_git_path.sh");

    struct Run {
        /// What the script appended to `$NEXTEST_ENV`.
        exported: String,
        /// The `PATH` the script was given.
        path: String,
        /// The git the fake `xcrun -f git` answers.
        developer_git: PathBuf,
        root: PathBuf,
        _tmp: tempfile::TempDir,
    }

    fn executable(path: &Path, body: &str) {
        std::fs::write(path, body).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Runs the script with a front folder ahead of the system folders. The front folder holds
    /// a fake `xcrun` and, with `own_git`, a `git` of its own.
    fn run(own_git: bool) -> Run {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        for folder in ["front", "developer", "tools"] {
            std::fs::create_dir(root.join(folder)).unwrap();
        }
        let developer_git = root.join("developer/git");
        executable(&developer_git, "#!/bin/sh\nexit 0\n");
        executable(
            &root.join("front/xcrun"),
            &format!("#!/bin/sh\necho '{}'\n", developer_git.display()),
        );
        if own_git {
            executable(&root.join("front/git"), "#!/bin/sh\nexit 0\n");
        }
        let script = root.join("tools/test_git_path.sh");
        std::fs::write(&script, SCRIPT).unwrap();
        let env_file = root.join("nextest.env");
        std::fs::write(&env_file, "").unwrap();
        let path = crate::common::git::path_env_with(&[&root.join("front")]);
        let out = Command::new("/bin/sh")
            .arg(&script)
            .env("PATH", &path)
            .env("NEXTEST_ENV", &env_file)
            .stdin(Stdio::null())
            .output()
            .expect("run the setup script");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Run {
            exported: std::fs::read_to_string(&env_file).unwrap(),
            path,
            developer_git,
            root,
            _tmp: tmp,
        }
    }

    #[test]
    fn a_git_ahead_of_the_shim_is_kept() {
        let run = run(true);
        assert_eq!(run.exported, "", "the run's own git was replaced");
        assert!(!run.root.join("target").exists());
    }

    #[test]
    fn the_shim_gives_way_to_the_developer_folder_git() {
        let run = run(false);
        let folder = run.root.join("target/.nextest-git-bin");
        assert_eq!(
            run.exported,
            format!("PATH={}:{}\n", folder.display(), run.path)
        );
        assert_eq!(
            std::fs::read_link(folder.join("git")).unwrap(),
            run.developer_git
        );
    }
}
