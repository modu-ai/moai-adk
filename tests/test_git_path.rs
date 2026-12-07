// A test run resolves real git directly, not the xcrun shim `/usr/bin/git`.
// The nextest setup script `tools/test_git_path.sh` runs once per run, puts a folder holding
// only the real git first on PATH (through `$NEXTEST_ENV`), and this test reads the same PATH
// the test processes get. Without that wiring the first `git` on PATH is still the shim and
// the assertion below names it — that is the RED this file was written for.
//
// On Linux and Windows the body returns immediately, so those platforms
// keep today's behaviour whatever this file holds; the macOS-only work is compiled in only
// for macOS.
#[test]
fn tests_resolve_git_without_the_xcrun_shim() {
    #[cfg(not(target_os = "macos"))]
    {
        return;
    }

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
