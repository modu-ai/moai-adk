//! The `site` step of `check affected` (SPEC-20261212-site-build-in-card-check): a range that
//! changes `docs-site/` or an installer script the site serves is checked by building the site the
//! way its host does (`npm ci`, `npm run build`, the Node major `docs-site/package.json` requires).
//!
//! When the `node` on PATH is of another major, an installed nvm version of the wanted one is used
//! (SPEC-20261215-check-affected-site-node24). The step is a failure, never a `not_run`, when
//! neither gives that major: a check that cannot build the site must not read as a PASS for a
//! range that can break it.

use super::Step;
use std::path::Path;

/// The label of the step, in the plan, the summary and the log name.
pub(super) const LABEL: &str = "site";

/// The Node major the site needs when `docs-site/package.json` names none.
const DEFAULT_NODE_MAJOR: u32 = 24;

/// The folder the step builds, from the top folder of the checkout.
const FOLDER: &str = "docs-site";

/// Whether a changed path (a deleted one included) can change what the site build says: the site
/// itself, and the two installer scripts it copies into its output (`docs-site/astro.config.mjs`).
fn site_path(path: &str) -> bool {
    path.starts_with("docs-site/") || path == "install/install.sh" || path == "install/install.ps1"
}

/// Puts the `site` step before `test` when the range changes a site path and the checked tree
/// holds a site to build (REQ-1, REQ-2). It only reads.
pub(super) fn plan(planned: &mut Vec<Step>, facts: &super::Facts) {
    plan_for(planned, &facts.root, &facts.changed);
}

fn plan_for(planned: &mut Vec<Step>, root: &Path, changed: &[String]) {
    if !changed.iter().any(|p| site_path(p)) {
        return;
    }
    // A tree with no site (the folder removed by the range) has nothing to build.
    if !root.join(FOLDER).join("package.json").is_file() {
        return;
    }
    let step = Step {
        label: LABEL.to_string(),
        program: "sh".to_string(),
        args: vec!["-c".to_string(), script(node_major(root))],
        heavy: true,
        env: Vec::new(),
        report: None,
    };
    let at = planned
        .iter()
        .position(|s| s.label == "test")
        .unwrap_or(planned.len());
    planned.insert(at, step);
}

/// The first number of `engines.node` of `docs-site/package.json` of the checked tree (`^24` reads
/// 24); 24 when the file or the key is missing or names no number (REQ-5).
fn node_major(root: &Path) -> u32 {
    std::fs::read_to_string(root.join(FOLDER).join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|doc| doc["engines"]["node"].as_str().map(str::to_string))
        .and_then(|range| first_number(&range))
        .unwrap_or(DEFAULT_NODE_MAJOR)
}

fn first_number(text: &str) -> Option<u32> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// When the `node` on PATH is not of the wanted major, puts the `bin` folder of the highest nvm
/// version of that major first on PATH (SPEC-20261215-check-affected-site-node24 REQ-1). Only
/// shell builtins, so it needs nothing from the PATH it is about to change.
const FIND_NVM_NODE: &str = r#"from=
case "$have" in
  v$want.*) ;;
  *)
    nvm=${NVM_DIR:-${HOME:+$HOME/.nvm}}
    best= top=-1 last=-1
    for dir in ${nvm:+"$nvm"/versions/node/v$want.*/bin}; do
      [ -x "$dir/node" ] && [ -x "$dir/npm" ] || continue
      rest=${dir%/bin}
      rest=${rest##*/v$want.}
      case "$rest" in *[!0-9.]* | .* | *. | *.*.*) continue ;; *.*) ;; *) continue ;; esac
      minor=${rest%.*} patch=${rest#*.}
      if [ "$minor" -gt "$top" ] || { [ "$minor" -eq "$top" ] && [ "$patch" -gt "$last" ]; }; then
        best=$dir top=$minor last=$patch
      fi
    done
    if [ -n "$best" ]; then
      found=$("$best/node" --version 2>&1)
      case "$found" in
        v$want.*) PATH="$best:$PATH"; export PATH; have=$found; from=" (nvm: $best)" ;;
      esac
    fi
    ;;
esac
"#;

/// The shell text of the step. Every way it can not build the site ends non-zero with its reason
/// on stderr (the log): no site folder, no Node of the major on PATH or in nvm, a failing
/// `npm ci` or `npm run build` (REQ-3, REQ-4). Only the major number, a `u32`, is put into the
/// text.
fn script(major: u32) -> String {
    format!(
        r#"cd {FOLDER} || {{ echo "site: {FOLDER}/ is not in this tree" >&2; exit 1; }}
want={major}
missing=
have=$(node --version 2>&1) || missing=$have have=
{FIND_NVM_NODE}case "$have" in
  v$want.*) ;;
  '') echo "site: Node is not found (docs-site needs Node $want): $missing" >&2; exit 1 ;;
  *) echo "site: Node $have found, docs-site needs Node $want" >&2; exit 1 ;;
esac
echo "site: Node $have$from, npm ci, npm run build in {FOLDER}/"
npm ci || exit $?
npm run build
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(label: &str, heavy: bool) -> Step {
        super::super::step(label, "true", &[], heavy)
    }

    fn labels(planned: &[Step]) -> Vec<&str> {
        planned.iter().map(|s| s.label.as_str()).collect()
    }

    fn paths(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn tree(package_json: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("a temp folder");
        if let Some(text) = package_json {
            std::fs::create_dir_all(dir.path().join(FOLDER)).expect("the site folder");
            std::fs::write(dir.path().join(FOLDER).join("package.json"), text)
                .expect("package.json");
        }
        dir
    }

    const SITE: &str = r#"{"name":"x","engines":{"node":"^24"}}"#;

    /// AC-1 (REQ-1): each site path puts a heavy `site` step before `test`.
    #[test]
    fn a_site_path_plans_a_heavy_site_step_before_test() {
        let dir = tree(Some(SITE));
        for changed in [
            "docs-site/astro.config.mjs",
            "docs-site/src/content/docs/a.md",
            "install/install.sh",
            "install/install.ps1",
        ] {
            let mut planned = vec![step("fmt", false), step("clippy", true), step("test", true)];
            plan_for(&mut planned, dir.path(), &paths(&[changed, "src/lib.rs"]));
            assert_eq!(
                labels(&planned),
                ["fmt", "clippy", "site", "test"],
                "{changed}"
            );
            let site = &planned[2];
            assert!(site.heavy && site.report.is_none(), "{changed}");
            assert_eq!(site.program, "sh");
            assert_eq!(site.args[0], "-c");
        }
        // A plan with no test step (a range with no Rust path) takes it at the end.
        let mut no_test = vec![step("fmt", false)];
        plan_for(&mut no_test, dir.path(), &paths(&["docs-site/a.md"]));
        assert_eq!(labels(&no_test), ["fmt", "site"]);
    }

    /// AC-1 (REQ-2): a range with no site path, and a tree with no site, leave the plan as it was.
    #[test]
    fn a_range_with_no_site_path_leaves_the_plan_as_it_was() {
        let dir = tree(Some(SITE));
        for changed in [
            "src/lib.rs",
            "docs/site.md",
            "install/other.sh",
            "my-docs-site/a.md",
            "README.md",
        ] {
            let mut planned = vec![step("fmt", false), step("test", true)];
            plan_for(&mut planned, dir.path(), &paths(&[changed]));
            assert_eq!(labels(&planned), ["fmt", "test"], "{changed}");
        }
        let bare = tree(None);
        let mut planned = vec![step("fmt", false), step("test", true)];
        plan_for(&mut planned, bare.path(), &paths(&["docs-site/a.md"]));
        assert_eq!(labels(&planned), ["fmt", "test"], "a tree with no site");
    }

    /// AC-3 (REQ-5): the required major is the first number of `engines.node`, 24 without one.
    #[test]
    fn the_node_major_is_read_from_the_site_engines() {
        let major = |text: Option<&str>| node_major(tree(text).path());
        assert_eq!(major(Some(r#"{"engines":{"node":"^24"}}"#)), 24);
        assert_eq!(major(Some(r#"{"engines":{"node":">=22 <25"}}"#)), 22);
        assert_eq!(major(Some(r#"{"engines":{"node":"20.x"}}"#)), 20);
        assert_eq!(major(Some(r#"{"engines":{}}"#)), 24);
        assert_eq!(major(Some(r#"{"engines":{"node":"latest"}}"#)), 24);
        assert_eq!(major(Some("not json")), 24);
        assert_eq!(major(None), 24);
        assert!(script(22).contains("want=22"));
    }

    #[cfg(unix)]
    mod run {
        use super::*;
        use std::os::unix::fs::PermissionsExt as _;

        fn write_exe(dir: &Path, name: &str, body: &str) {
            let path = dir.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("a stand-in");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .expect("executable");
        }

        /// A checkout with a site, and a folder of stand-in programs `node` and `npm`.
        struct World {
            root: tempfile::TempDir,
            bin: tempfile::TempDir,
        }

        impl World {
            fn new(node: Option<&str>, npm_ci: i32, npm_build: i32) -> World {
                let root = tree(Some(SITE));
                let bin = tempfile::tempdir().expect("a stand-in folder");
                if let Some(version) = node {
                    write_exe(bin.path(), "node", &format!("echo {version}"));
                }
                let calls = root.path().join("calls.txt");
                write_exe(
                    bin.path(),
                    "npm",
                    &format!(
                        "echo \"$*\" >> {calls}\ncase \"$1\" in ci) exit {npm_ci} ;; run) exit {npm_build} ;; esac\nexit 9",
                        calls = calls.display()
                    ),
                );
                World { root, bin }
            }

            /// Runs the step script as the run does: `sh -c <script>` in the checkout, with only the
            /// stand-ins on the PATH and no nvm of the host. Answers the exit code, the stderr text
            /// and the npm calls.
            fn run(&self) -> (i32, String, String) {
                let (code, _, err, calls) = self.run_with(&[]);
                (code, err, calls)
            }

            /// `run`, with extra variables, answering stdout as well.
            fn run_with(&self, env: &[(&str, &Path)]) -> (i32, String, String, String) {
                let mut cmd = std::process::Command::new("/bin/sh");
                cmd.args(["-c", &script(24)])
                    .current_dir(self.root.path())
                    .env("PATH", self.bin.path())
                    .env("HOME", self.root.path())
                    .env_remove("NVM_DIR");
                for (key, value) in env {
                    cmd.env(key, value);
                }
                let out = cmd.output().expect("sh starts");
                let calls =
                    std::fs::read_to_string(self.root.path().join("calls.txt")).unwrap_or_default();
                (
                    out.status.code().unwrap_or(-1),
                    String::from_utf8_lossy(&out.stdout).into_owned(),
                    String::from_utf8_lossy(&out.stderr).into_owned(),
                    calls,
                )
            }
        }

        /// A folder of an nvm version under `nvm`, with a `node` and an `npm` that records which
        /// version ran it.
        fn nvm_version(nvm: &Path, version: &str, root: &Path) -> std::path::PathBuf {
            let bin = nvm.join("versions/node").join(version).join("bin");
            std::fs::create_dir_all(&bin).expect("an nvm version");
            write_exe(&bin, "node", &format!("echo {version}"));
            let calls = root.join("calls.txt");
            write_exe(
                &bin,
                "npm",
                &format!("echo \"{version} $*\" >> \"{}\"", calls.display()),
            );
            bin
        }

        /// SPEC-20261215-check-affected-site-node24 AC-1 (REQ-1, REQ-4): with a PATH `node` of
        /// another major, or none, the highest nvm version of the major builds, and is logged.
        #[test]
        fn a_wrong_or_missing_path_node_takes_the_highest_nvm_version() {
            for path_node in [Some("v22.14.0"), None] {
                let world = World::new(path_node, 9, 9);
                let nvm = tempfile::Builder::new()
                    .prefix("nvm with space ")
                    .tempdir()
                    .expect("an nvm folder");
                nvm_version(nvm.path(), "v24.2.0", world.root.path());
                let best = nvm_version(nvm.path(), "v24.10.1", world.root.path());
                nvm_version(nvm.path(), "v24.9.9", world.root.path());
                nvm_version(nvm.path(), "v25.0.0", world.root.path());
                let (code, out, err, calls) = world.run_with(&[("NVM_DIR", nvm.path())]);
                assert_eq!(code, 0, "{path_node:?}: {err}");
                assert_eq!(calls, "v24.10.1 ci\nv24.10.1 run build\n");
                let line = format!("site: Node v24.10.1 (nvm: {})", best.display());
                assert!(out.contains(&line), "{out}");
            }
        }

        /// AC-1 (REQ-1): without `NVM_DIR` the versions are looked for under `$HOME/.nvm`.
        #[test]
        fn without_nvm_dir_the_home_nvm_folder_is_used() {
            let world = World::new(Some("v22.14.0"), 9, 9);
            let home = tempfile::tempdir().expect("a HOME");
            nvm_version(&home.path().join(".nvm"), "v24.2.0", world.root.path());
            let (code, _, err, calls) = world.run_with(&[("HOME", home.path())]);
            assert_eq!(code, 0, "{err}");
            assert_eq!(calls, "v24.2.0 ci\nv24.2.0 run build\n");
        }

        /// AC-2 (REQ-2): a PATH `node` of the major is kept.
        #[test]
        fn a_path_node_of_the_major_is_kept() {
            let world = World::new(Some("v24.1.0"), 0, 0);
            let nvm = tempfile::tempdir().expect("an nvm folder");
            nvm_version(nvm.path(), "v24.10.1", world.root.path());
            let (code, _, err, calls) = world.run_with(&[("NVM_DIR", nvm.path())]);
            assert_eq!(code, 0, "{err}");
            assert_eq!(calls, "ci\nrun build\n");
        }

        /// AC-3 (REQ-3): no usable nvm version of the major fails with the reason and runs no npm.
        #[test]
        fn no_usable_nvm_version_fails_and_builds_nothing() {
            for defect in [
                "other major",
                "no npm",
                "dead node",
                "lying node",
                "no folder",
            ] {
                let nvm = tempfile::tempdir().expect("an nvm folder");
                let world = World::new(Some("v22.14.0"), 0, 0);
                let root = world.root.path();
                let dir = match defect {
                    "other major" => {
                        nvm_version(nvm.path(), "v22.14.0", root);
                        nvm.path().to_path_buf()
                    }
                    "no folder" => nvm.path().join("not-there"),
                    _ => {
                        break_version(&nvm_version(nvm.path(), "v24.5.0", root), defect);
                        nvm.path().to_path_buf()
                    }
                };
                let (code, _, err, calls) = world.run_with(&[("NVM_DIR", &dir)]);
                assert_eq!(code, 1, "{defect}: {err}");
                assert!(
                    err.contains("site: Node v22.14.0 found, docs-site needs Node 24"),
                    "{defect}: {err}"
                );
                assert_eq!(calls, "", "{defect}");
            }
        }

        /// AC-3 (REQ-1): a higher version that can not run is passed over for a lower one that can.
        #[test]
        fn a_broken_higher_nvm_version_is_passed_over() {
            for defect in ["no npm", "dead node"] {
                let nvm = tempfile::tempdir().expect("an nvm folder");
                let world = World::new(Some("v22.14.0"), 9, 9);
                nvm_version(nvm.path(), "v24.2.0", world.root.path());
                break_version(
                    &nvm_version(nvm.path(), "v24.5.0", world.root.path()),
                    defect,
                );
                let (code, _, err, calls) = world.run_with(&[("NVM_DIR", nvm.path())]);
                assert_eq!(code, 0, "{defect}: {err}");
                assert_eq!(calls, "v24.2.0 ci\nv24.2.0 run build\n", "{defect}");
            }
        }

        fn break_version(bin: &Path, defect: &str) {
            match defect {
                "no npm" => std::fs::remove_file(bin.join("npm")).expect("no npm"),
                "dead node" => std::fs::set_permissions(
                    bin.join("node"),
                    std::fs::Permissions::from_mode(0o644),
                )
                .expect("not executable"),
                "lying node" => write_exe(bin, "node", "echo v22.0.0"),
                other => panic!("unknown defect {other}"),
            }
        }

        /// AC-2 (REQ-3): Node 24 and passing npm: exit 0, `npm ci` then `npm run build`, in the site.
        #[test]
        fn node_24_and_a_passing_build_exit_zero_after_ci_then_build() {
            let (code, err, calls) = World::new(Some("v24.1.0"), 0, 0).run();
            assert_eq!((code, err.as_str()), (0, ""), "{err}");
            assert_eq!(calls, "ci\nrun build\n");
        }

        /// AC-2 (REQ-4): no Node, and Node of another major, fail with the reason and build nothing.
        #[test]
        fn a_missing_or_wrong_node_fails_with_its_reason_and_builds_nothing() {
            let (code, err, calls) = World::new(None, 0, 0).run();
            assert_ne!(code, 0);
            assert!(err.contains("site: Node is not found"), "{err}");
            assert_eq!(calls, "");
            for wrong in ["v22.12.0", "v25.0.0", "v2.4.1"] {
                let (code, err, calls) = World::new(Some(wrong), 0, 0).run();
                assert_ne!(code, 0, "{wrong}");
                assert!(
                    err.contains(&format!(
                        "site: Node {wrong} found, docs-site needs Node 24"
                    )),
                    "{err}"
                );
                assert_eq!(calls, "", "{wrong}");
            }
        }

        /// AC-2 / AC-5 (REQ-3): a failing `npm ci` stops before the build, and a failing build
        /// fails the step; a build exit code that is swallowed makes the second half fail.
        #[test]
        fn a_failing_install_or_build_fails_the_step() {
            let (code, _, calls) = World::new(Some("v24.0.0"), 3, 0).run();
            assert_eq!(code, 3);
            assert_eq!(calls, "ci\n", "no build after a failed install");
            let (code, _, calls) = World::new(Some("v24.0.0"), 0, 7).run();
            assert_eq!(code, 7, "the build's own exit code");
            assert_eq!(calls, "ci\nrun build\n");
        }

        /// REQ-4: a tree with no site folder fails with the reason (the plan never plans it, but
        /// the script does not read as a PASS if it is run anyway).
        #[test]
        fn a_missing_site_folder_fails() {
            let root = tempfile::tempdir().expect("a temp folder");
            let out = std::process::Command::new("/bin/sh")
                .args(["-c", &script(24)])
                .current_dir(root.path())
                .output()
                .expect("sh starts");
            assert_ne!(out.status.code(), Some(0));
            assert!(String::from_utf8_lossy(&out.stderr).contains("docs-site/ is not in this tree"));
        }
    }
}
