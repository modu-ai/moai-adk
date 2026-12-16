//! The git runners of the landing boundary (SPEC-20261129-landing-engine-boundary): the program
//! lookup, the argument prefix, the environment scrub, standard input and the run-failure text.

use std::path::Path;
use std::process::{Command, Output, Stdio};

/// One read-only git command in `project`.
pub(crate) fn git(project: &Path, args: &[&str]) -> Result<Output, String> {
    // `MOAI_GIT_BIN` names the git program for a runner whose child carries no `PATH`.
    let program = std::env::var("MOAI_GIT_BIN").unwrap_or_else(|_| "git".to_string());
    let mut cmd = Command::new(program);
    crate::identity::scrub_git_env(&mut cmd);
    cmd.arg("--no-optional-locks")
        .arg("-C")
        .arg(project)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git could not run: {e}"))
}

/// One git command in `project` that reaches a remote and never asks for a credential: the
/// terminal and askpass prompts are off, and ssh runs in batch mode unless the repository or the
/// environment names its own ssh command.
pub(super) fn git_no_prompt(project: &Path, args: &[&str]) -> Result<Output, String> {
    let program = std::env::var("MOAI_GIT_BIN").unwrap_or_else(|_| "git".to_string());
    let own_ssh = std::env::var_os("GIT_SSH_COMMAND").is_some()
        || std::env::var_os("GIT_SSH").is_some()
        || git(project, &["config", "--get", "core.sshCommand"])
            .is_ok_and(|out| out.status.success());
    let mut cmd = Command::new(program);
    crate::identity::scrub_git_env(&mut cmd);
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "")
        .env("GCM_INTERACTIVE", "never");
    if !own_ssh {
        cmd.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    cmd.arg("--no-optional-locks")
        .args(["-c", "core.askPass="])
        .arg("-C")
        .arg(project)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git could not run: {e}"))
}

/// One read-only git command in `project` that reads `input` on its standard input.
pub(super) fn git_with_stdin(project: &Path, args: &[&str], input: &str) -> Result<Output, String> {
    use std::io::Write;
    let program = std::env::var("MOAI_GIT_BIN").unwrap_or_else(|_| "git".to_string());
    let mut cmd = Command::new(program);
    crate::identity::scrub_git_env(&mut cmd);
    let mut child = cmd
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(project)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git could not run: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A write error means git has exited; its status says why.
        let _ = stdin.write_all(input.as_bytes());
    }
    child
        .wait_with_output()
        .map_err(|e| format!("git could not run: {e}"))
}

/// The stdout of one git command, or `git <first argument> failed: <stderr>`.
pub(crate) fn git_text(project: &Path, args: &[&str]) -> Result<String, String> {
    let out = git(project, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}
