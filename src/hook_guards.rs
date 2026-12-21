//! tool-preflight guards, #2391 stage 5: the minimal set that keeps everyday development safe
//! without the Go hooks (Issue #2391 classification 6771810987, corrected in 6772429210).
//!
//! Every rule below is a deny with no override, so each one is limited to damage that cannot be
//! undone and is pinned by allowed look-alikes in its tests. Stage 6 adds a separate
//! confirmation class ([`bash_confirm`], decision B2 = A): `git reset --hard`, a forced
//! `git clean` and a force push to another branch are asked about on Claude Code; a deny
//! anywhere on the line always wins over a confirmation. The stage-5 reasons are fixed strings;
//! the command text, paths and file contents are never echoed (A8 is the exception by design:
//! its sentence names the shared path so it can carry the `card line-lease` command for it,
//! and the engine log's reason stays unset for a sentence it builds at run time).
//!
//! - A1 `rm` aimed at `/`, the home directory, a top-level directory, a bare `*`/`.`/`..`, or a
//!   `.git` directory (Go issue #1658). `node_modules` is not included: it can be regenerated.
//! - A2 irreversible commands: a force push to `main`/`master`, a force delete of the
//!   `main`/`master` branch, `mkfs*`, `dd` onto a device, a fork bomb, and a database client
//!   running `DROP DATABASE`, `DROP SCHEMA` or `TRUNCATE TABLE`. The integration branch of this
//!   repository is not covered (a recorded gap; widening it is configuration, not a constant).
//! - A3 `git commit` that skips the repository's hooks: the long bypass option or a unique
//!   abbreviation of it (nine characters or more), `-n` in a short-option cluster before any
//!   option that takes a value (`-uno`, `-m n` and `--message -n` are values, not options), or
//!   `core.hooksPath` set on git's own arguments (`-c`, `-c<key>=`, `--config-env`), any key
//!   case. Measured against git 2.54.0 with a failing pre-commit hook in a fixture repository.
//! - A4 file writes, wherever they land: inside a `.git` directory, into credential directories
//!   (`.ssh`, `.aws`, `.azure`, `.kube`, `.gnupg`, gcloud's configuration), onto a private-key
//!   file named `id_rsa`/`id_ed25519`/`id_ecdsa`/`id_dsa`, or content that carries a private-key
//!   block or an access token (the shapes of `TOKEN_SHAPES`: GitHub, GitLab, Slack, AWS, Google
//!   and OpenAI-style, each with a prefix and a minimum length, SPEC-20261120-secret-token-shapes;
//!   the OpenAI project, service and admin keys and the Anthropic keys,
//!   SPEC-20261120-secret-project-keys).
//!   A file extension alone (`.pem`, `.key`) decides nothing: public
//!   certificates and test fixtures use them too. Writes outside the project are not refused
//!   here (decision pending: the hook cannot see a session's extra directories).
//! - A5 SPEC before code (card C-86, user decision 2026-11-17 "권고 말고 강제",
//!   SPEC-20261117-spec-before-code): on a SPEC work branch `spec/<slug>-<yyyymmdd>` (the older
//!   `spec/<yyyymmdd>-<slug>` is read too, SPEC-20261119-spec-branch-name-first), a file
//!   write inside the work tree but outside `.moai/specs/` waits until
//!   `.moai/specs/SPEC-<yyyymmdd>-<slug>/spec.md` exists and its frontmatter names that id.
//!   Writing under `.moai/specs/` is always allowed, so the SPEC itself is the way out. Paths
//!   are judged after `..` and symbolic links are resolved, each in the work tree that holds
//!   it (the nearest `.git` above the written path, C-86 audit N2), whatever the session's
//!   folder; a path in no work tree, or in a work tree without a `.moai` folder at its root
//!   (not a MoAI project, #3176 audit N2), is not this rule's. One call that writes the SPEC
//!   and code together waits while the SPEC is not on disk. Shell redirections are not seen
//!   (the A4 gap).
//! - A6 the GREEN test lock (card C-86, SPEC-20261117-green-test-lock): while a work tree's
//!   TDD record (`<git-dir>/moai/tdd.json`, written by `moai tdd red`) is GREEN or REFACTOR, a
//!   write to a test path its RED commit changed, or a new file on a test path, is refused
//!   ([`crate::tdd::lock_refusal`]). Each written path is judged by the record of the work
//!   tree that holds it (as A5), whatever the session's folder (#3177 audit N1). Files only, no
//!   program; no record locks nothing. Runs after A5.
//! - A7 no report is committed (SPEC-20261126-reports-staged-guard, [`reports_commit_guard`]):
//!   a `git commit` that would take an added or changed file under the `reports` folder of a
//!   root state folder is refused on every branch. It asks git what the commit would take, in
//!   read-only queries; a query git cannot answer adds no refusal.
//! - A8 a shared file is written only under a live line lease (SPEC-20261202-shared-file-
//!   line-lease-guard, [`shared_file_guard`]): a Write/Edit/MultiEdit/NotebookEdit target that
//!   overlaps a `shared_files` entry of the project profile is refused with the `card
//!   line-lease` command for the path, unless the session's own held reservation with a live
//!   lease covers it. The profile is read first and the ledger is opened only on an overlap;
//!   an unreadable profile, project id or ledger allows. A path outside the session's work
//!   tree is not judged. The Bash side (REQ-3): a `git add`/`git commit` that would take the
//!   changed shared file is refused the same way, allowed when this session's reservation
//!   holds the path live or the line wraps a `card line-lease` invocation whose `--path`
//!   names the path. A shared file a shell writes in place (`sed -i`, `tee`, a redirection)
//!   is not judged, and a wrapper the reader cannot parse is judged only as its bare words
//!   read (`capabilities` names both).
//!
//! Known gaps (allowed, not refused): shell redirections (`>`, `tee`) into protected paths; a
//! force push with no refspec while `main` is checked out (the branch is not read here); a
//! `--mirror` or `--all` push; deleting `main`/`master` on a remote (`--delete`, `:main`);
//! `core.hooksPath` set through `GIT_CONFIG_*` environment variables or a config file; input
//! past the 4 MiB stdin bound is an engine error and not checked at all (decision D1).

use crate::hook_bash_boundary::{Item, Word};
use crate::spec_take::spec_branch::{self, Resolved};
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

const RM_TARGET: &str =
    "MoAI tool-preflight: rm aimed at the root, the home directory, a top-level directory, a bare wildcard or dot, or a .git directory is refused.";
const FORCE_PUSH: &str = "MoAI tool-preflight: a force push to main or master is refused.";
const BRANCH_DELETE: &str =
    "MoAI tool-preflight: force-deleting the main or master branch is refused.";
const DEVICE: &str =
    "MoAI tool-preflight: formatting a filesystem or writing raw data onto a device is refused.";
const FORK_BOMB: &str = "MoAI tool-preflight: a fork bomb is refused.";
const DATABASE: &str =
    "MoAI tool-preflight: dropping a database or schema, or truncating a table, is refused.";
const HOOK_BYPASS: &str =
    "MoAI tool-preflight: a commit that skips the repository's commit hooks is refused.";
const PROTECTED_PATH: &str =
    "MoAI tool-preflight: writing inside a .git directory, a credential directory or a private-key file is refused.";
const SECRET_CONTENT: &str =
    "MoAI tool-preflight: writing a private key or an access token into a file is refused.";

const PROTECTED_BRANCHES: &[&str] = &["main", "master"];
const DB_CLIENTS: &[&str] = &["psql", "mysql", "mariadb", "sqlite3", "cockroach"];
const DB_STATEMENTS: &[&str] = &["drop database", "drop schema", "truncate table"];
const CREDENTIAL_DIRS: &[&str] = &[".ssh", ".aws", ".azure", ".kube", ".gnupg"];
const KEY_FILES: &[&str] = &["id_rsa", "id_ed25519", "id_ecdsa", "id_dsa"];
/// `git commit` short options that take a value (`-m msg`, `-F file`, `-C rev`, `-c rev`,
/// `-t file`); after one of them the rest of a cluster is that value, not more options.
const COMMIT_VALUE_OPTS: &[char] = &['m', 'F', 'C', 'c', 't'];
/// `git commit` short options whose value can only be attached (`-uno`, `-S<keyid>`): the rest
/// of the cluster is that value, and the next word is not consumed. Measured with git 2.54.0:
/// `-uno` and `-unormal` run the pre-commit hook.
const COMMIT_ATTACHED_OPTS: &[char] = &['u', 'S'];
/// `git commit` long options that take the next word as their value unless written `--x=v`.
const COMMIT_LONG_VALUE_OPTS: &[&str] = &[
    "--message",
    "--file",
    "--author",
    "--date",
    "--reuse-message",
    "--reedit-message",
    "--fixup",
    "--squash",
    "--template",
    "--cleanup",
    "--trailer",
    "--pathspec-from-file",
];
/// The hook-bypass long option, assembled so this file never holds it as one literal. Git
/// accepts a unique abbreviation; with git 2.54.0 the shortest one that skips the hook is
/// nine characters (shorter ones are ambiguous with `--no-verbose`).
fn bypass_flag() -> String {
    format!("--no-{}", "verify")
}
const BYPASS_MIN_PREFIX: usize = 9;

/// The reason a Bash command line is refused, or `None`.
pub fn bash_guard(command: &str) -> Option<&'static str> {
    // A fork bomb defines a function made of punctuation, which the word splitter does not
    // keep, so it is read from text: outside quotes, in the line and in every script the line
    // hands to a shell or `eval`. Quoted data stays data (pre-audit H5-B4); a quoted script
    // that runs is read again (re-audit regression, `sh -c '…'` / `eval '…'`).
    let bomb = |text: &str| {
        let bare = unquoted(text);
        bare.contains(":(){") || bare.contains(": () {")
    };
    if crate::claim_verify::executed_scripts(command)
        .iter()
        .any(|s| bomb(s))
    {
        return Some(FORK_BOMB);
    }
    for (name, args) in crate::claim_verify::shell_commands(command) {
        let reason = match name.as_str() {
            "rm" => rm_guard(&args),
            "git" => git_guard(&args),
            "dd" => args
                .iter()
                .any(|a| is_device_target(a.strip_prefix("of=").unwrap_or("")))
                .then_some(DEVICE),
            n if n.starts_with("mkfs") => Some(DEVICE),
            // A statement inside an SQL string literal is data, not a statement (H5-B5).
            n if DB_CLIENTS.contains(&n) => args
                .iter()
                .any(|a| {
                    let lower = outside_sql_literals(a).to_ascii_lowercase();
                    DB_STATEMENTS.iter().any(|s| lower.contains(s))
                })
                .then_some(DATABASE),
            _ => None,
        };
        if reason.is_some() {
            return reason;
        }
    }
    None
}

/// The shell text with single- and double-quoted spans removed (backslash escapes kept as is).
fn unquoted(text: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '\\') => {
                out.push(c);
                out.extend(chars.next());
            }
            (None, '\'' | '"') => quote = Some(c),
            (None, _) => out.push(c),
            (Some('"'), '\\') => {
                chars.next();
            }
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
        }
    }
    out
}

/// An SQL argument with its single-quoted string literals removed (`''` inside a literal
/// closes and reopens it, which removes the same text).
fn outside_sql_literals(sql: &str) -> String {
    let mut out = String::new();
    let mut in_literal = false;
    for c in sql.chars() {
        if c == '\'' {
            in_literal = !in_literal;
        } else if !in_literal {
            out.push(c);
        }
    }
    out
}

fn is_device_target(path: &str) -> bool {
    path.starts_with("/dev/")
        && !matches!(
            path,
            "/dev/null" | "/dev/zero" | "/dev/stdout" | "/dev/stderr" | "/dev/tty"
        )
}

/// Every argument is checked as a possible target: no dangerous target starts with `-`, so
/// option words (and `--`) can never match and need no separate parsing.
fn rm_guard(args: &[String]) -> Option<&'static str> {
    args.iter()
        .any(|a| is_dangerous_rm_target(a))
        .then_some(RM_TARGET)
}

fn is_dangerous_rm_target(target: &str) -> bool {
    let t = target.trim_end_matches('/');
    let t = if t.is_empty() && target.starts_with('/') {
        "/"
    } else {
        t
    };
    if matches!(
        t,
        "/" | "/*" | "~" | "~/*" | "$HOME" | "${HOME}" | "$HOME/*" | "${HOME}/*" | "*" | "." | ".."
    ) {
        return true;
    }
    // A top-level directory such as `/usr` or `/Users`.
    if let Some(rest) = t.strip_prefix('/') {
        if !rest.is_empty() && !rest.contains('/') {
            return true;
        }
    }
    // A `.git` directory anywhere.
    t == ".git" || t.ends_with("/.git")
}

/// Each subcommand the line may run — an alias defined on the same line resolved to its verb
/// and the words it carries (pre-audit H5-B7, the same reading as the claim check).
fn git_guard(args: &[String]) -> Option<&'static str> {
    for sub in crate::claim_verify::git_subcommands(args) {
        let rest = &sub.rest;
        let reason = match sub.verb.as_str() {
            "push" => force_push_to_protected(rest).then_some(FORCE_PUSH),
            "branch" => force_delete_protected(rest).then_some(BRANCH_DELETE),
            "commit" => {
                (skips_hooks(rest) || overrides_hooks_path(&sub.global)).then_some(HOOK_BYPASS)
            }
            _ => None,
        };
        if reason.is_some() {
            return reason;
        }
    }
    None
}

const CONFIRM_RESET: &str =
    "MoAI tool-preflight: `git reset --hard` discards uncommitted changes; confirm it.";
const CONFIRM_CLEAN: &str =
    "MoAI tool-preflight: a forced `git clean` deletes untracked files; confirm it.";
pub const CONFIRM_FORCE_PUSH: &str =
    "MoAI tool-preflight: a force push rewrites the remote branch; confirm it.";
/// SPEC-20261201-force-push-confirm-text REQ-2: the sentence for a forced push that names a
/// deletion ([`push_deletes`]); another ref on the line may be rewritten.
pub const CONFIRM_FORCE_DELETE: &str = "MoAI tool-preflight: this forced push deletes a branch or tag on the remote (any other ref it names may be rewritten); confirm it.";
/// The refusal that takes the place of [`CONFIRM_FORCE_PUSH`] in a session that skips permission
/// prompts: the same sentence, then the way to confirm (SPEC-20261201-force-push-confirm-text
/// REQ-1).
const REFUSE_FORCE_PUSH: &str = "MoAI tool-preflight: a force push rewrites the remote branch; confirm it. This session skips permission prompts and cannot confirm it: the user confirms it in a session with permission prompts.";
/// [`REFUSE_FORCE_PUSH`] for [`CONFIRM_FORCE_DELETE`].
const REFUSE_FORCE_DELETE: &str = "MoAI tool-preflight: this forced push deletes a branch or tag on the remote (any other ref it names may be rewritten); confirm it. This session skips permission prompts and cannot confirm it: the user confirms it in a session with permission prompts.";

/// The refusal for a confirmation sentence of a forced push in a session that skips permission
/// prompts, where nobody can answer a question; `None` for every other sentence. Each sentence
/// [`bash_confirm_at`] gives for a forced push has its refusal here, so a forced push that is
/// asked about is refused there.
pub fn bypass_refusal(reason: &str) -> Option<&'static str> {
    match reason {
        CONFIRM_FORCE_PUSH => Some(REFUSE_FORCE_PUSH),
        CONFIRM_FORCE_DELETE => Some(REFUSE_FORCE_DELETE),
        _ => None,
    }
}

/// The confirmation class (decision B2 = A, Issue #2389 c6774899518 row 25): commands that
/// discard work but are ordinary in development, so they are asked about (Claude) rather than
/// refused. Read with the same parser, aliases, short-option clusters and long-option prefix
/// rule ([`long_opt`]) as the deny guards.
/// Only consulted when no deny applies to the line.
/// One line gets one sentence: that of its first forced push wherever the push sits
/// (SPEC-20261201-force-push-anywhere-on-line REQ-1), else that of the first command asked
/// about.
pub fn bash_confirm(command: &str) -> Option<&'static str> {
    bash_confirm_at(command, None)
}

/// [`bash_confirm`] with the folder the command runs in, which lets a forced push to a remote
/// *name* be judged by that remote's push URL, and a written local path by the `insteadOf`
/// settings that could rewrite it (SPEC-20261125-preflight-safe-force-push). Without a folder
/// a forced push to anything but a create-only lease is asked about.
pub fn bash_confirm_at(command: &str, cwd: Option<&Path>) -> Option<&'static str> {
    let commands = crate::claim_verify::shell_commands(command);
    // A remote name is read in the folder the line runs in, which only a line that is one plain
    // `git` command can name: a `cd`, an assignment or a pipe may move the push elsewhere.
    let lone_git = commands.len() == 1 && command.trim_start().starts_with("git ");
    let lookup_dir = cwd.filter(|_| lone_git);
    let mut first = None;
    for (name, args) in commands {
        if name != "git" {
            continue;
        }
        for sub in crate::claim_verify::git_subcommands(&args) {
            let rest = &sub.rest;
            let reason = match sub.verb.as_str() {
                // `--hard` or a prefix git takes for it (`--h` too: no other reset option
                // starts with `h`; measured with git 2.54.0).
                "reset" => rest
                    .iter()
                    .take_while(|a| *a != "--")
                    .any(|a| long_opt(a, "hard", RESET_LONG))
                    .then_some(CONFIRM_RESET),
                "clean" => {
                    let letters = short_letters(rest, &['e']);
                    let has = |w: &str| rest.iter().any(|a| long_opt(a, w, CLEAN_LONG));
                    let forced = letters.contains(&'f') || has("force");
                    let dry = letters.contains(&'n') || has("dry-run");
                    (forced && !dry).then_some(CONFIRM_CLEAN)
                }
                // A force push that the deny guard did not refuse: another branch, or no
                // refspec at all (the current branch is not read here).
                "push" => {
                    let forced_flag = short_letters(rest, &['o']).contains(&'f')
                        || rest.iter().any(|a| push_force_option(a));
                    let plus = push_positionals(rest)
                        .iter()
                        .skip(1)
                        .any(|s| s.starts_with('+'));
                    // Two forced pushes overwrite nothing a person could lose: a lease that
                    // can only create a ref (when no setting can force the push around it),
                    // and a push to a remote on this computer.
                    let create_only = create_only_lease_push(rest)
                        && !push_settings_may_force(&sub.global, lookup_dir);
                    ((forced_flag || plus)
                        && !create_only
                        && !remote_is_on_this_computer(rest, &sub.global, lookup_dir))
                    .then_some(if push_deletes(rest) {
                        CONFIRM_FORCE_DELETE
                    } else {
                        CONFIRM_FORCE_PUSH
                    })
                }
                _ => None,
            };
            // A sentence with a refusal is a forced push's: it answers for the whole line,
            // so that a session that skips permission prompts refuses the line.
            if reason.and_then(bypass_refusal).is_some() {
                return reason;
            }
            first = first.or(reason);
        }
    }
    first
}

/// SPEC-20261201-force-push-confirm-text REQ-2: the push names a deletion: `--delete` (or a
/// prefix git reads as it) or `-d`, or a refspec with an empty source and a ref (`:<ref>`,
/// `+:<ref>`). A lone `:` pushes the matching branches and deletes nothing; `--prune` and
/// `--mirror` may delete refs the line does not name and are not read here.
fn push_deletes(rest: &[String]) -> bool {
    short_letters(rest, &['o']).contains(&'d')
        || rest
            .iter()
            .take_while(|a| *a != "--")
            .any(|a| long_opt(a, "delete", PUSH_LONG))
        || push_positionals(rest).iter().skip(1).any(|spec| {
            spec.trim_start_matches('+')
                .strip_prefix(':')
                .is_some_and(|dst| !dst.is_empty())
        })
}

/// Whether `arg` is `--force-with-lease=<ref>:` (the option, or a prefix git reads as it):
/// a non-empty ref and an empty expected value, which only lets the push create that ref
/// (git 2.54: a ref that exists answers `stale info`).
fn is_create_only_lease(arg: &str) -> bool {
    if !long_opt(arg, "force-with-lease", PUSH_LONG) {
        return false;
    }
    arg.split_once('=')
        .and_then(|(_, value)| value.split_once(':'))
        .is_some_and(|(name, expect)| !name.is_empty() && expect.is_empty())
}

/// SPEC-20261125-preflight-safe-force-push REQ-1: every force marker of the push is a
/// create-only lease, and nothing on the line widens what the push touches (`--mirror`,
/// `--all`, `--branches`, `--prune`, `--delete`, `-d`) or forces by itself (`-f`, `--force`,
/// `--force-if-includes`, a `+` refspec). At least one such lease must be there, and the line
/// must name the remote and at least one refspec (see the comment on the check). It reads the
/// line only; the caller also asks [`push_settings_may_force`].
fn create_only_lease_push(rest: &[String]) -> bool {
    let letters = short_letters(rest, &['o']);
    if letters.contains(&'f') || letters.contains(&'d') {
        return false;
    }
    const WIDENING: [&str; 5] = ["mirror", "all", "branches", "prune", "delete"];
    if rest
        .iter()
        .any(|a| WIDENING.iter().any(|w| long_opt(a, w, PUSH_LONG)))
    {
        return false;
    }
    // A push with no refspec on the line is pushed by git's settings (`remote.<name>.push`,
    // `remote.<name>.mirror`, `push.default`), so the remote and at least one refspec must both
    // be written. A refspec written as one word still meets those settings when it is
    // forced there; [`push_settings_may_force`] covers that, the caller asks for it.
    let positionals = push_positionals(rest);
    if positionals.len() < 2 {
        return false;
    }
    if positionals.iter().skip(1).any(|s| s.starts_with('+')) {
        return false;
    }
    let mut lease = false;
    for a in rest.iter().take_while(|a| *a != "--") {
        if push_force_option(a) {
            if !is_create_only_lease(a) {
                return false;
            }
            lease = true;
        }
    }
    lease
}

/// Whether a path or `file://` URL names a place on this computer: `/…` (not `//…`), `./…`,
/// `../…`, `file:///…` and `file://localhost/…`, and on Windows a drive path (`C:\…`, `C:/…`)
/// in its plain or verbatim (`\\?\C:\…`) spelling. A `~`, a share (`\\host\share`, also
/// verbatim), a `host:path` and every network scheme are not read as local.
fn is_local_url(url: &str) -> bool {
    is_local_url_on(url, cfg!(windows))
}

/// [`is_local_url`] for a platform given as an argument, so every platform's reading is tested
/// everywhere (SPEC-20261210-windows-hook-verdicts REQ-1). A drive path is read only where
/// `windows` is true: elsewhere git reads `C:/x` as a network `host:path`, so the question
/// about it stays. The word is normalized with the shared helper of the receipt checks before
/// the test ([`plain_path_word`]), so the verbatim spelling is the plain one; a share stays a
/// network place whatever its spelling.
pub fn is_local_url_on(url: &str, windows: bool) -> bool {
    if let Some(rest) = url.strip_prefix("file://") {
        return rest.starts_with('/') && !rest.starts_with("//") || rest.starts_with("localhost/");
    }
    if (url.starts_with('/') && !url.starts_with("//"))
        || url.starts_with("./")
        || url.starts_with("../")
    {
        return true;
    }
    windows && is_drive_path(&plain_path_word(url, true))
}

/// Whether `path` is a Windows drive path: one ASCII letter, `:` and a separator (`C:\x`,
/// `C:/x`). `C:x` is relative to a drive's own folder and names no place of its own.
fn is_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\')
}

/// A command word with the Windows verbatim prefix removed (`\\?\C:\x` as `C:\x`,
/// `\\?\UNC\srv\sh` as `\\srv\sh`), through the one helper the receipt checks use, when
/// `windows` says the platform has that prefix; every other word, and every word elsewhere, is
/// as written (SPEC-20261210-windows-hook-verdicts REQ-2). The two spellings of one place so
/// reach the same verdict.
pub fn plain_path_word(word: &str, windows: bool) -> std::borrow::Cow<'_, str> {
    if windows {
        crate::install::plain_windows_path(word)
    } else {
        std::borrow::Cow::Borrowed(word)
    }
}

/// A lexical path split at its first component that holds a wildcard (`*`, `?`, `[`): the fixed
/// part before it and the components from it on. Only a name can be a pattern; the root and a
/// Windows drive or verbatim prefix (`\\?\C:`, whose `?` is no wildcard) always stay in the
/// fixed part (SPEC-20261210-windows-hook-verdicts REQ-2).
pub fn split_glob_path(lexical: &Path) -> (PathBuf, Vec<String>) {
    let mut fixed = PathBuf::new();
    let mut rest: Vec<String> = Vec::new();
    for component in lexical.components() {
        let text = component.as_os_str().to_string_lossy().into_owned();
        let pattern = matches!(component, Component::Normal(_)) && text.contains(['*', '?', '[']);
        if rest.is_empty() && !pattern {
            fixed.push(component.as_os_str());
        } else {
            rest.push(text);
        }
    }
    (fixed, rest)
}

/// A read-only `git -C <dir> <args>` lookup with the inherited git environment scrubbed, stdin
/// closed and stderr dropped; `None` when git cannot be started.
fn git_lookup(dir: &Path, args: &[&str]) -> Option<std::process::Output> {
    let mut cmd = std::process::Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    cmd.arg("-C")
        .arg(dir)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
}

/// Whether a setting could make a `git push` force refs the line does not name as forced:
/// `remote.<name>.push` (a `+` refspec) or `remote.<name>.mirror`. Git applies those to a line
/// that names a ref by one word (`git push origin work`) and to a line with no refspec, and then
/// a lease on that ref does not stop the overwrite (git 2.54, measured with a lease
/// `--force-with-lease=main:` on an existing `main`). So the answer is false only when the line
/// is one plain `git` command (a folder, no option before `push`), the environment does not
/// change which settings git reads, the folder is a repository and no setting of those names
/// exists in any remote; every other case, a lookup that fails included, answers true.
fn push_settings_may_force(global: &[String], dir: Option<&Path>) -> bool {
    let Some(dir) = dir else {
        return true;
    };
    if !global.is_empty()
        || git_env_alters_config(std::env::vars_os().map(|(k, _)| k.to_string_lossy().into_owned()))
    {
        return true;
    }
    if !git_lookup(dir, &["rev-parse", "--git-dir"]).is_some_and(|o| o.status.success()) {
        return true;
    }
    let Some(out) = git_lookup(
        dir,
        &[
            "config",
            "--null",
            "--get-regexp",
            r"^remote\..*\.(push|mirror)$",
        ],
    ) else {
        return true;
    };
    // Exit 1 with no output is "no such setting"; any record, and any other status, is not.
    !(out.status.code() == Some(1) && out.stdout.is_empty())
}

/// Whether a `url.<base>.insteadOf` or `url.<base>.pushInsteadOf` setting that git reads in
/// `dir` begins with `written`, which git would then replace by the setting's `<base>` (it
/// applies both to a URL written on the push line, not only to a remote's). Anything that
/// cannot be read as "no setting begins it" answers true: a folder that is no repository (a
/// bare `git config` there still reads the global files, so the folder is checked first), a
/// spawn failure, an exit status other than 0 or 1, and a record without a value.
fn url_is_rewritten(dir: &Path, written: &str) -> bool {
    let git = |args: &[&str]| git_lookup(dir, args);
    if !git(&["rev-parse", "--git-dir"]).is_some_and(|o| o.status.success()) {
        return true;
    }
    let Some(out) = git(&[
        "config",
        "--null",
        "--get-regexp",
        r"^url\..*\.(push)?insteadof$",
    ]) else {
        return true;
    };
    match out.status.code() {
        // No setting of that name at all.
        Some(1) => !out.stdout.is_empty(),
        // `key\nvalue\0` records.
        Some(0) => String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .filter(|record| !record.is_empty())
            .any(|record| {
                record
                    .split_once('\n')
                    .is_none_or(|(_, value)| written.starts_with(value))
            }),
        _ => true,
    }
}

/// Whether any environment variable name changes which settings or repository git reads:
/// `GIT_CONFIG_COUNT`, `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`,
/// `GIT_CONFIG_NOSYSTEM`, `GIT_CONFIG`, `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` and the
/// numbered `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>`.
fn git_env_alters_config(names: impl Iterator<Item = String>) -> bool {
    const FIXED: [&str; 9] = [
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_SYSTEM",
        "GIT_CONFIG_NOSYSTEM",
        "GIT_CONFIG",
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "GIT_WORK_TREE",
    ];
    names.into_iter().any(|name| {
        FIXED.contains(&name.as_str())
            || name.starts_with("GIT_CONFIG_KEY_")
            || name.starts_with("GIT_CONFIG_VALUE_")
    })
}

/// SPEC-20261125-preflight-safe-force-push REQ-2 and REQ-3: the remote of a `git push` is on
/// this computer. Both kinds of word are judged in `dir` (the folder of a line that is one plain
/// `git` command, with no git option before `push`; no folder answers no). A word that is
/// itself a local path or URL is judged as written, unless a `url.<base>.insteadOf` or
/// `pushInsteadOf` setting begins it ([`url_is_rewritten`]); a remote name is judged by
/// `git remote get-url --push --all`, and every URL it prints must be local. A failed or empty
/// lookup, a network URL or no remote word at all answers no, which the caller turns into a
/// question.
fn remote_is_on_this_computer(rest: &[String], global: &[String], dir: Option<&Path>) -> bool {
    let positionals = push_positionals(rest);
    let Some(remote) = positionals.first() else {
        return false;
    };
    let (Some(dir), true) = (dir, global.is_empty()) else {
        return false;
    };
    // Both lookups run through `scrub_git_env`, which removes `GIT_DIR`, `GIT_COMMON_DIR`,
    // `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_COUNT` and the numbered key/value pairs; the push
    // itself would keep them, so with any of them set the lookup could read other settings
    // than the push does. Such a push is asked about (SPEC non-goal: `GIT_CONFIG_*` is not read).
    if git_env_alters_config(std::env::vars_os().map(|(k, _)| k.to_string_lossy().into_owned())) {
        return false;
    }
    if is_local_url(remote) {
        return !url_is_rewritten(dir, remote);
    }
    let mut cmd = std::process::Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    let Ok(out) = cmd
        .arg("-C")
        .arg(dir)
        .args(["remote", "get-url", "--push", "--all", "--"])
        .arg(remote.as_str())
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let urls: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    out.status.success() && !urls.is_empty() && urls.iter().all(|u| is_local_url(u))
}

const CONFIRM_MERGE: &str = "MoAI tool-preflight: a pull request is merged through the gate (`moai gate-merge`, or `moai gate-loop`), which checks the CI run, the audit PASS and the head; a direct merge skips those checks. Confirm it.";

/// SPEC-20261119-enforce-merge-confirm: a direct merge of a pull request from a Bash command
/// (`gh pr merge`, a PUT to `…/pulls/<n>/merge` or the GraphQL merge mutations through
/// `gh api`) is asked about in a MoAI project, a work tree with a `.moai` folder at its root.
/// The gate's own merge is the `moai gate-merge` process, whose child `gh api` call no hook
/// sees. Only consulted when no deny applies to the line, like [`bash_confirm`].
pub fn merge_confirm(command: &str, cwd: &Path) -> Option<&'static str> {
    // The shell syntax is read by the one closed rule of [`open_shell_structure`] (the GREEN
    // lock's rule too): structure words, backticks and `$'…'` quoting.
    let merges = crate::claim_verify::shell_commands(&open_shell_structure(command))
        .iter()
        .any(|(name, args)| name == "gh" && gh_merges(args));
    if !merges {
        return None;
    }
    let top = work_tree_top(cwd)?;
    top.join(".moai").is_dir().then_some(CONFIRM_MERGE)
}

/// True when the arguments of a `gh` call merge a pull request: `pr merge`, or `api` with a
/// PUT (`-X PUT`, `-XPUT`, `--method PUT`, `--method=PUT`, any case) to a `…/pulls/…/merge`
/// endpoint, or with a GraphQL merge mutation.
fn gh_merges(args: &[String]) -> bool {
    let words: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    // The subcommand is the first word, or the second after an option's value (`-R owner/repo`,
    // `--hostname host`): words further on (`gh pr comment 5 --body pr merge`) are text.
    let at = |word: &str, i: usize| words.get(i).map(|w| w.as_str()) == Some(word);
    if (at("pr", 0) && at("merge", 1)) || (at("pr", 1) && at("merge", 2)) {
        return true;
    }
    if !(at("api", 0) || at("api", 1)) {
        return false;
    }
    if args
        .iter()
        .any(|a| a.contains("mergePullRequest") || a.contains("enablePullRequestAutoMerge"))
    {
        return true;
    }
    let mut put = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let value = if a == "-X" || a == "--method" {
            it.next().map(String::as_str)
        } else if let Some(v) = a.strip_prefix("--method=") {
            Some(v)
        } else {
            a.strip_prefix("-X")
        };
        if value.is_some_and(|v| v.eq_ignore_ascii_case("put")) {
            put = true;
        }
    }
    // The endpoint without its query string (`…/merge?x=1`).
    put && words.iter().any(|w| {
        let path = w.split('?').next().unwrap_or(w);
        path.contains("/pulls/") && path.trim_end_matches('/').ends_with("/merge")
    })
}

/// The option letters of every short-option cluster (`-vf` → v, f) up to `--`. A letter in
/// `value_opts` takes the rest of its cluster, or the next word when it ends the cluster, as
/// its value (pre-audit H5-B3: git aggregates short options).
fn short_letters(rest: &[String], value_opts: &[char]) -> Vec<char> {
    let mut out = Vec::new();
    let mut skip_next = false;
    for a in rest {
        if skip_next {
            skip_next = false;
            continue;
        }
        if a == "--" {
            break;
        }
        if a.starts_with("--") || !a.starts_with('-') || a.len() < 2 {
            continue;
        }
        for (k, c) in a[1..].char_indices() {
            out.push(c);
            if value_opts.contains(&c) {
                skip_next = k + c.len_utf8() == a.len() - 1;
                break;
            }
        }
    }
    out
}

/// git's long options per subcommand, from `git <cmd> --git-completion-helper-all` (git
/// 2.54.0), without `--` and `=`. git accepts any prefix of a long option that no other one
/// shares, so a guard must read `--force-w` as `--force-with-lease` (re-audit observation
/// 6777666763) and `--dele --forc` as `--delete --force`.
pub(crate) const PUSH_LONG: &[&str] = &[
    "all",
    "atomic",
    "branches",
    "delete",
    "dry-run",
    "exec",
    "follow-tags",
    "force",
    "force-if-includes",
    "force-with-lease",
    "ipv4",
    "ipv6",
    "mirror",
    "no-all",
    "no-atomic",
    "no-branches",
    "no-delete",
    "no-dry-run",
    "no-exec",
    "no-follow-tags",
    "no-force",
    "no-force-if-includes",
    "no-force-with-lease",
    "no-mirror",
    "no-porcelain",
    "no-progress",
    "no-prune",
    "no-push-option",
    "no-quiet",
    "no-receive-pack",
    "no-recurse-submodules",
    "no-repo",
    "no-set-upstream",
    "no-signed",
    "no-tags",
    "no-thin",
    "no-verbose",
    "no-verify",
    "porcelain",
    "progress",
    "prune",
    "push-option",
    "quiet",
    "receive-pack",
    "recurse-submodules",
    "repo",
    "set-upstream",
    "signed",
    "tags",
    "thin",
    "verbose",
    "verify",
];
pub(crate) const BRANCH_LONG: &[&str] = &[
    "abbrev",
    "all",
    "color",
    "column",
    "contains",
    "copy",
    "create-reflog",
    "delete",
    "edit-description",
    "force",
    "format",
    "ignore-case",
    "list",
    "merged",
    "move",
    "no-abbrev",
    "no-color",
    "no-column",
    "no-contains",
    "no-copy",
    "no-create-reflog",
    "no-delete",
    "no-edit-description",
    "no-force",
    "no-format",
    "no-ignore-case",
    "no-list",
    "no-merged",
    "no-move",
    "no-omit-empty",
    "no-points-at",
    "no-quiet",
    "no-recurse-submodules",
    "no-set-upstream",
    "no-set-upstream-to",
    "no-show-current",
    "no-sort",
    "no-track",
    "no-unset-upstream",
    "no-verbose",
    "omit-empty",
    "points-at",
    "quiet",
    "recurse-submodules",
    "remotes",
    "set-upstream",
    "set-upstream-to",
    "show-current",
    "sort",
    "track",
    "unset-upstream",
    "verbose",
    "with",
    "without",
];

pub(crate) const CLEAN_LONG: &[&str] = &[
    "dry-run",
    "exclude",
    "force",
    "interactive",
    "no-dry-run",
    "no-force",
    "no-interactive",
    "no-quiet",
    "quiet",
];
pub(crate) const RESET_LONG: &[&str] = &[
    "auto-advance",
    "hard",
    "intent-to-add",
    "inter-hunk-context",
    "keep",
    "merge",
    "mixed",
    "no-auto-advance",
    "no-intent-to-add",
    "no-patch",
    "no-pathspec-file-nul",
    "no-pathspec-from-file",
    "no-quiet",
    "no-recurse-submodules",
    "no-refresh",
    "patch",
    "pathspec-file-nul",
    "pathspec-from-file",
    "quiet",
    "recurse-submodules",
    "refresh",
    "soft",
    "unified",
];

/// Whether `arg` selects the long option `wanted` among a subcommand's long options `all`,
/// as git's parse-options reads it: the exact name, or a prefix that no other option in
/// `all` (negations included) shares. `--name=value` is read by its name.
pub(crate) fn long_opt(arg: &str, wanted: &str, all: &[&str]) -> bool {
    let Some(body) = arg.strip_prefix("--") else {
        return false;
    };
    let name = body.split('=').next().unwrap_or("");
    if name.is_empty() {
        return false;
    }
    if name == wanted {
        return true;
    }
    let mut hits = all.iter().filter(|o| o.starts_with(name));
    hits.next() == Some(&wanted) && hits.next().is_none()
}

/// Whether `arg` is a force option of `git push`: one git 2.54 reads as `--force`,
/// `--force-with-lease` or `--force-if-includes`, or any prefix of those from `--forc` on.
/// git 2.54 refuses `--forc` and `--force-` as ambiguous, but a git without
/// `--force-if-includes` (before 2.30) takes `--force-` for `--force-with-lease`, so the
/// guards treat the whole family as force (#2417 audit 6778052342, non-blocking note).
pub(crate) fn push_force_option(arg: &str) -> bool {
    const FAMILY: [&str; 3] = ["force", "force-with-lease", "force-if-includes"];
    if FAMILY.iter().any(|w| long_opt(arg, w, PUSH_LONG)) {
        return true;
    }
    let name = arg
        .strip_prefix("--")
        .and_then(|b| b.split('=').next())
        .unwrap_or("");
    name.len() >= 4 && name.starts_with("forc") && FAMILY.iter().any(|w| w.starts_with(name))
}

/// The words that are not options or option values: for `git push`, the remote then the
/// refspecs. `-o` and the long options below take the next word as their value.
fn push_positionals(rest: &[String]) -> Vec<&String> {
    const LONG_VALUE: &[&str] = &["push-option", "repo", "receive-pack", "exec"];
    let mut out = Vec::new();
    let mut skip_next = false;
    let mut options_done = false;
    for a in rest {
        if skip_next {
            skip_next = false;
            continue;
        }
        if !options_done && a == "--" {
            options_done = true;
            continue;
        }
        if !options_done && a.starts_with('-') && a.len() > 1 {
            skip_next = (!a.contains('=') && LONG_VALUE.iter().any(|w| long_opt(a, w, PUSH_LONG)))
                || (!a.starts_with("--")
                    && a.ends_with('o')
                    && a[1..].find('o') == Some(a.len() - 2));
            continue;
        }
        out.push(a);
    }
    out
}

fn branch_of_refspec(spec: &str) -> &str {
    let spec = spec.trim_start_matches('+');
    let dst = spec.rsplit(':').next().unwrap_or(spec);
    dst.strip_prefix("refs/heads/").unwrap_or(dst)
}

fn force_push_to_protected(rest: &[String]) -> bool {
    let force_flag =
        short_letters(rest, &['o']).contains(&'f') || rest.iter().any(|a| push_force_option(a));
    // The first positional word is the remote; the others are refspecs.
    push_positionals(rest).iter().skip(1).any(|spec| {
        let forced = force_flag || spec.starts_with('+');
        forced && PROTECTED_BRANCHES.contains(&branch_of_refspec(spec))
    })
}

/// SPEC-20261210-card-check-actions REQ-3: the refusal for a push by a lane session that is not
/// the one form the lane may push, a plain push of a `candidate/**` branch.
const LANE_PUSH: &str = "MoAI tool-preflight: a lane session may push only a plain `git push origin <ref>:candidate/<name>` (no force, no deletion, no tags, no other option); every other push is the leader's. `moai card ci-check` makes the candidate push itself.";

/// The refusal of a lane's candidate push in a project whose `work_flow.card_check` is not
/// `actions` (SPEC-20261210-card-check-actions REQ-7: the push exception exists only for a
/// project that turned the Actions card check on).
const LANE_PUSH_LOCAL: &str = "MoAI tool-preflight: this project runs the card check locally (`work_flow.card_check` is not `actions` in `.moai/project.yaml`), so a lane session pushes nothing, the candidate branch included; run `moai check affected --card <base>..<head>` instead.";

/// The one branch family a lane may push (SPEC-20261210-card-check-actions D-6).
const LANE_PUSH_PREFIX: &str = "candidate/";

/// Options a lane's candidate push may carry, exactly as written; git reads prefixes of long
/// options, so an abbreviation is not here and is refused with the rest.
const LANE_PUSH_OPTIONS: &[&str] = &[
    "--",
    "--porcelain",
    "--no-follow-tags",
    "-q",
    "--quiet",
    "-v",
    "--verbose",
    "-n",
    "--dry-run",
    "-u",
    "--set-upstream",
];

/// The words one ref name of the candidate push may be written with: no variable, quote,
/// substitution, wildcard or `..` can stand in a name the guard judged by its text.
fn lane_ref_text(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && !name.contains("//")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-'))
}

/// Whether `git <global> push <rest>` is the lane's one allowed push: the remote `origin`, at
/// least one refspec, every refspec `<ref>:candidate/<name>` (or the bare `candidate/<name>`)
/// with a plain source and no `+`, and no option beyond [`LANE_PUSH_OPTIONS`]; the only global
/// options are `-C <path>`, `--no-pager` and `--no-optional-locks`.
fn candidate_only_push(global: &[String], rest: &[String]) -> bool {
    let mut skip = false;
    for g in global {
        if skip {
            skip = false;
            continue;
        }
        match g.as_str() {
            "-C" => skip = true,
            "--no-pager" | "--no-optional-locks" => {}
            _ => return false,
        }
    }
    if skip {
        return false;
    }
    // Every word before `--` that starts with `-` is an option and must be listed; a short
    // cluster (`-qv`) is not, so it is refused rather than guessed at.
    let mut after_dashes = false;
    for a in rest {
        if after_dashes {
            break;
        }
        if a == "--" {
            after_dashes = true;
        } else if a.starts_with('-') && a.len() > 1 && !LANE_PUSH_OPTIONS.contains(&a.as_str()) {
            return false;
        }
    }
    let positionals = push_positionals(rest);
    if positionals.len() < 2 || positionals[0] != "origin" {
        return false;
    }
    positionals.iter().skip(1).all(|spec| {
        // `+<ref>` forces, `:<ref>` deletes; neither is the candidate push.
        let (src, dst) = match spec.split_once(':') {
            Some((s, d)) => (s, d),
            None => (spec.as_str(), spec.as_str()),
        };
        if src.is_empty() || !lane_ref_text(src) || !lane_ref_text(dst) {
            return false;
        }
        let dst = dst.strip_prefix("refs/heads/").unwrap_or(dst);
        dst.strip_prefix(LANE_PUSH_PREFIX).is_some_and(|name| {
            !name.is_empty() && !name.ends_with('/') && !name.ends_with(".lock")
        })
    })
}

/// The refusal for a `git push` on `command` when `is_lane` says the session is a lane and the
/// push is not the candidate push; `None` otherwise. `is_lane` is asked only when the line
/// holds a push, so no other command reads the session registry.
#[cfg(test)]
fn lane_push_verdict(command: &str, is_lane: impl FnOnce() -> bool) -> Option<&'static str> {
    lane_push_verdict_with(command, is_lane, || true)
}

/// [`lane_push_verdict`] with the project's card check setting: `actions_on` is asked only after
/// a lane's push passed the candidate rule, and a project that is not on `actions` refuses it
/// with [`LANE_PUSH_LOCAL`] (REQ-7).
fn lane_push_verdict_with(
    command: &str,
    is_lane: impl FnOnce() -> bool,
    actions_on: impl FnOnce() -> bool,
) -> Option<&'static str> {
    let mut pushes: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for (name, args) in crate::claim_verify::shell_commands(command) {
        if name != "git" {
            continue;
        }
        for sub in crate::claim_verify::git_subcommands(&args) {
            if sub.verb == "push" {
                pushes.push((sub.global, sub.rest));
            }
        }
    }
    if pushes.is_empty() || !is_lane() {
        return None;
    }
    // A lane's push line may not carry git's own config or repository variables: they can
    // rewrite the remote, the refspec or the repository the parser judged.
    if command.contains("GIT_CONFIG") || command.contains("GIT_DIR") {
        return Some(LANE_PUSH);
    }
    if pushes
        .iter()
        .any(|(global, rest)| !candidate_only_push(global, rest))
    {
        return Some(LANE_PUSH);
    }
    (!actions_on()).then_some(LANE_PUSH_LOCAL)
}

/// SPEC-20261210-card-check-actions REQ-3 (D-6): a session that the session registry holds as
/// a lane (an `agent` entry that is live, whatever other entry the same session holds) pushes
/// only a plain `candidate/**` branch; a Bash line with any other push by that session is
/// refused. A session that is no lane and a session with no well-formed id are not judged here
/// (the push rules that stood before this one still apply to them); an unreadable registry or
/// project is judged as a lane's push, never as no lane.
///
/// @cc:careful this rule only narrows what a lane may push; it never allows a push the other
/// push rules refuse. A rule that widened it past `candidate/<name>` (a force marker, a
/// deletion, a tag, a refspec glob or a remote other than `origin`) would hand a lane the
/// leader's push.
pub fn lane_push_guard(command: &str, write_dir: &Path, session_ids: &[String]) -> Option<String> {
    lane_push_verdict_with(
        command,
        || {
            // Fail closed: a push line whose project or registry cannot be read is judged as a
            // lane's push; a session that proves no lane only ever has a readable registry.
            let Some(project) = work_tree_top(write_dir) else {
                return !session_ids.is_empty();
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or_default();
            session_ids
                .iter()
                .any(|id| crate::card::ci_check::lane_entry_live(&project, id, now).unwrap_or(true))
        },
        || {
            // REQ-7: only a project on `actions` lets a lane push the candidate branch; an
            // unreadable project or profile is the default `local`.
            work_tree_top(write_dir).is_some_and(|project| {
                crate::card::ci_check::card_check_setting(
                    crate::card::ci_check::profile_bytes(&project).as_deref(),
                )
                .0
            })
        },
    )
    .map(str::to_string)
}

fn force_delete_protected(rest: &[String]) -> bool {
    let letters = short_letters(rest, &['u']);
    let has = |w: &str| rest.iter().any(|a| long_opt(a, w, BRANCH_LONG));
    let force_delete = letters.contains(&'D')
        || ((letters.contains(&'d') || has("delete")) && (letters.contains(&'f') || has("force")));
    force_delete
        && rest
            .iter()
            .any(|a| PROTECTED_BRANCHES.contains(&a.as_str()))
}

fn skips_hooks(rest: &[String]) -> bool {
    let flag = bypass_flag();
    let mut take_value = false;
    for a in rest {
        if take_value {
            take_value = false;
            continue;
        }
        if a == "--" {
            return false;
        }
        if a.len() >= BYPASS_MIN_PREFIX && flag.starts_with(a.as_str()) {
            return true;
        }
        // A long value option, written out or as a prefix git accepts (`--mess` for
        // `--message`, pre-audit H5-B6). An ambiguous prefix makes git refuse the command, so
        // reading it as a value option can only allow a call that does not run.
        if a.len() >= 3
            && a.starts_with("--")
            && !a.contains('=')
            && COMMIT_LONG_VALUE_OPTS
                .iter()
                .any(|o| o.starts_with(a.as_str()))
        {
            take_value = true;
            continue;
        }
        if a.starts_with("--") || !a.starts_with('-') || a.len() < 2 {
            continue;
        }
        // A short-option cluster: `-n` counts unless a value-taking option came first.
        for (k, c) in a[1..].char_indices() {
            if c == 'n' {
                return true;
            }
            if COMMIT_ATTACHED_OPTS.contains(&c) {
                break;
            }
            if COMMIT_VALUE_OPTS.contains(&c) {
                // `-m` alone takes the next word; `-mtext` holds its value inline.
                take_value = k + c.len_utf8() == a.len() - 1;
                break;
            }
        }
    }
    false
}

/// True when git's own arguments (before the subcommand) set `core.hooksPath` — git reads the
/// key case-insensitively, and pointing it elsewhere skips the repository's hooks (measured
/// with git 2.54.0). Covers `-c key=value`, the attached `-ckey=value` and `--config-env`.
fn overrides_hooks_path(global: &[String]) -> bool {
    let sets = |s: &str| {
        s.split('=')
            .next()
            .is_some_and(|k| k.eq_ignore_ascii_case("core.hooksPath"))
    };
    global.iter().enumerate().any(|(i, a)| {
        (a == "-c" && global.get(i + 1).is_some_and(|v| sets(v)))
            || a.strip_prefix("-c")
                .is_some_and(|v| !v.is_empty() && sets(v))
            || a.strip_prefix("--config-env=").is_some_and(sets)
    })
}

/// The reason a file write is refused, or `None`. `cwd` resolves relative paths.
/// The paths a file-writing tool names and the text it would write; `None` for other tools.
fn write_targets(tool: &str, tool_input: &Value) -> Option<(Vec<String>, Vec<String>)> {
    let mut paths: Vec<String> = Vec::new();
    let mut contents: Vec<String> = Vec::new();
    match tool {
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => {
            for key in ["file_path", "notebook_path"] {
                if let Some(p) = tool_input[key].as_str() {
                    paths.push(p.to_string());
                }
            }
            for key in ["content", "new_string", "new_source"] {
                if let Some(c) = tool_input[key].as_str() {
                    contents.push(c.to_string());
                }
            }
            for edit in tool_input["edits"].as_array().into_iter().flatten() {
                if let Some(c) = edit["new_string"].as_str() {
                    contents.push(c.to_string());
                }
            }
        }
        _ => return None,
    }
    Some((paths, contents))
}

pub fn write_guard(tool: &str, tool_input: &Value, cwd: &Path) -> Option<&'static str> {
    let (paths, contents) = write_targets(tool, tool_input)?;
    if paths.iter().any(|p| is_protected_path(Path::new(p), cwd)) {
        return Some(PROTECTED_PATH);
    }
    if contents.iter().any(|c| carries_secret(c)) {
        return Some(SECRET_CONTENT);
    }
    // A5, then A6 (SPEC-20261117-green-test-lock): the GREEN test lock of this worktree's TDD
    // cycle.
    spec_before_code(&paths, cwd).or_else(|| crate::tdd::lock_refusal(&paths, cwd))
}

/// The session ids the A8 shared-file rule may match a ledger holder with: the hook call's
/// stdin `session_id` first, then the host variables [`crate::session_current::SOURCES`] name,
/// each trimmed and kept only when [`crate::session_current::well_formed`], each once. An id
/// that is absent or not well-formed matches nothing; with none left the rule refuses with the
/// guide instead of allowing (decision D-5 of SPEC-20261202: an unverifiable lease must not
/// open the file).
pub fn session_ids(input: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |raw: Option<String>| {
        let Some(value) = raw else { return };
        let value = value.trim().to_string();
        if crate::session_current::well_formed(&value) && !out.contains(&value) {
            out.push(value);
        }
    };
    push(input["session_id"].as_str().map(str::to_string));
    for name in crate::session_current::SOURCES {
        push(std::env::var(name).ok());
    }
    out
}

/// A8 (SPEC-20261202-shared-file-line-lease-guard REQ-1…REQ-5): the refusal for a file-tool
/// write whose target overlaps a `shared_files` entry of the project profile, and for a Bash
/// `git add`/`git commit` that would take the changed shared file (REQ-3), or `None`. The
/// sentence is built at run time — it names the path and the `card line-lease` command for it
/// — so the engine leaves `fixed_reason` unset. The profile is read first and the ledger is
/// opened only once a taken path overlaps (REQ-4): a project with no `shared_files`, a taken
/// path outside this session's work tree, and any unreadable profile, project id or ledger
/// all allow (REQ-5). A taken path this session's own held reservation with a live lease
/// covers is allowed (REQ-2), and so is a Bash path a `card line-lease` wrapper on the line
/// names in its own `--path` list — the wrapper takes that lease itself before its inner
/// command runs.
pub fn shared_file_guard(
    tool: &str,
    tool_input: &Value,
    write_dir: &Path,
    session_ids: &[String],
) -> Option<String> {
    // One work tree per judgment: this session's own (as A5 judges in the work tree that
    // holds the write). A session outside any git work tree judges nothing here.
    let project = work_tree_top(write_dir)?;
    let project_dir = std::env::var_os("CLAUDE_PROJECT_DIR")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from);
    let profile_root = project_dir.as_deref().unwrap_or(write_dir);
    let shared = crate::card::take_scope::shared_files(profile_root);
    if shared.is_empty() {
        return None;
    }
    // The repo-relative taken paths that overlap a shared entry, in input order; every other
    // path (another work tree's, an outside path) is not this rule's. Each Bash hit carries
    // whether a staged-set-only `git commit` took it (the merge-commit allowance's shape).
    let mut hits: Vec<String> = Vec::new();
    let mut taken_by_commit: Vec<bool> = Vec::new();
    if tool == "Bash" {
        // REQ-3: the paths a `git add`/`git commit` on the line would take. The inner command
        // of a `card line-lease` wrapper is judged like the same command typed bare (as the
        // boundary judges its compounds), and the wrapper's own `--path` list covers what the
        // leases it takes itself will hold, so such a path is allowed before the ledger is
        // opened; an inner command that takes another shared path is not.
        let command = tool_input["command"].as_str()?;
        let script = crate::hook_bash_boundary::lex(command);
        if !script.unsupported {
            let mut leased: Vec<String> = Vec::new();
            for item in &script.items {
                let Item::Cmd(cmd) = item else { continue };
                let (words, own) = match line_lease_wrapper(&cmd.words) {
                    Some((paths, inner)) => (inner, Some(paths)),
                    None => (&cmd.words[..], None),
                };
                leased.extend(own.into_iter().flatten());
                for (rel, staged_only_commit) in git_command_paths(words, write_dir, &project) {
                    if crate::card::take_scope::shared_overlap(&shared, &rel).is_none() {
                        continue;
                    }
                    if leased.iter().any(|p| crate::scope::overlap(&rel, p)) {
                        continue;
                    }
                    taken_by_commit.push(staged_only_commit);
                    hits.push(rel);
                }
            }
        }
    } else {
        let (paths, _) = write_targets(tool, tool_input)?;
        for p in &paths {
            let Some(rel) = resolve_rel(p, write_dir, &project) else {
                continue;
            };
            if crate::card::take_scope::shared_overlap(&shared, &rel).is_some() {
                hits.push(rel);
            }
        }
    }
    if hits.is_empty() {
        return None; // REQ-4: the ledger is not read without an overlap
    }
    // SPEC-20261202-shared-file-guard-merge-commit (REQ-1, D-1): the one commit that brings no
    // new content is allowed before the session and the ledger are read (REQ-4) — a Bash line
    // whose every shared hit is taken by a `git commit` reading only the staged set, in a
    // checkout mid-merge whose source heads all hold every hit staged byte-identical to their
    // committed content. Every other shape — a file-tool write, a `git add` hit, a widened
    // commit reading, no merge, one differing or absent path — falls through to the lease
    // refusal unchanged (REQ-2, REQ-3, D-3).
    // @cc:careful this is the allow path of the shared-file rule: the compare must stay exact
    // (every source head, deletions listed, literal pathspecs) and a widened commit reading
    // (`-a`/`-i`/path words) must keep falling through, or a hand-edited work tree rides the
    // commit on content its index never staged. The three-way arm (SPEC-20261203) proves by
    // equality too: every hit's staged bytes must equal the recomputed
    // `git merge-tree --write-tree` result, so a hand-edited staged line differs and falls
    // through.
    if tool == "Bash"
        && taken_by_commit.iter().all(|&staged_only| staged_only)
        && merge_brings_only_the_staged_content(write_dir, &project, &hits)
    {
        return None;
    }
    // SPEC-20261203-shared-file-three-way-join (REQ-1, D-1): the join commit that carries git's
    // own automatic three-way merge result is allowed the same way, after
    // merge_brings_only_the_staged_content declined — a Bash line whose every shared hit is
    // taken by a staged-set-only `git commit`, in a checkout mid-merge with exactly one source
    // head, whose recomputed `git merge-tree --write-tree` result equals every hit's staged
    // bytes. A conflicted or otherwise failed recomputation, a differing or unstaged hit, a
    // second source head and a head line that is not a 40-digit hex fall through to the lease
    // refusal unchanged (REQ-2, REQ-3, REQ-4, D-2).
    if tool == "Bash"
        && taken_by_commit.iter().all(|&staged_only| staged_only)
        && merge_tree_matches_the_staged_content(write_dir, &project, &hits)
    {
        return None;
    }
    if session_ids.is_empty() {
        return Some(shared_lease_refusal("<card>", "<g>", &hits[0]));
    }
    // The ledger read, only on an overlap; anything unreadable allows (REQ-5).
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(std::path::PathBuf::from)?;
    let Ok(project_id) = crate::ledger::command::project_id_of(profile_root) else {
        return None;
    };
    let Ok(ledger) = crate::ledger::open_read_only(&home, &project_id) else {
        return None;
    };
    // The lease clock is the ledger's own (as `reservation::fence_check` reads it), so a
    // lease that the ledger's writes set is judged against the same clock.
    let Ok(now) = ledger
        .conn()
        .query_row("SELECT unixepoch()", [], |row| row.get::<_, i64>(0))
    else {
        return None;
    };
    let Ok(reservations) = crate::ledger::reservation::current_all(ledger.conn()) else {
        return None;
    };
    // This session's own live held reservation: status `held`, lease not ended, holder one of
    // the session ids the call carries (REQ-2, decision D-3 for the lease rule).
    let live_held = |r: &crate::ledger::reservation::Reservation| {
        r.status == "held"
            && !crate::ledger::reservation::lease_ended(r.lease_until, now)
            && session_ids.contains(&r.holder)
    };
    let own = reservations.iter().find(|r| live_held(r));
    if let Some(reservation) = own {
        let covers =
            |rel: &String| crate::ledger::workflow::covering_pattern(reservation, rel).is_some();
        if hits.iter().any(covers) {
            return None;
        }
    }
    // The card the guide names: the session's own held card when it has one, else the
    // placeholder `card take` refusals use.
    let (card, generation) = own.map_or(("<card>".to_string(), "<g>".to_string()), |r| {
        (format!("C-{}", r.card_id), r.generation.to_string())
    });
    Some(shared_lease_refusal(&card, &generation, &hits[0]))
}

/// The A8 refusal sentence: the shared-file fact, and the `card line-lease` command for the
/// path (`take_scope::line_lease_form`), with the card this session holds when it has one.
fn shared_lease_refusal(card: &str, generation: &str, path: &str) -> String {
    let form = crate::card::take_scope::line_lease_form(card, generation, path);
    format!(
        "MoAI tool-preflight: `{path}` is a shared file (`shared_files` of the project \
         profile); a write of it is refused without a live line lease of this session. Run \
         the write inside `{form}`."
    )
}

/// `raw` made repo-relative the way the file-tool branch reads a target: relative to the
/// session folder, links followed on the longest existing prefix, `..` applied. `None` — and
/// the name dropped — outside `project`.
fn resolve_rel(raw: &str, write_dir: &Path, project: &Path) -> Option<String> {
    let path = Path::new(raw);
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        write_dir.join(path)
    };
    let resolved = crate::hook_config::canonical(&absolute);
    let rel = resolved.strip_prefix(project).ok()?;
    Some(rel.to_string_lossy().into_owned())
}

/// The repo-relative paths a readable `git add`/`git commit` on `words` would take, judged
/// like the same command typed bare (as [`crate::hook_bash_boundary`] judges the inner
/// command of a `card line-lease` compound). Each path carries whether a `git commit` whose
/// every reading takes only the staged set ([`commit_takes_only_the_staged_set`]) took it —
/// the only commit shape the merge-commit allowance of [`shared_file_guard`] may judge by its
/// staged content; a `git add` path and a widened commit reading carry `false` and are never
/// judged there. Any other command takes nothing this rule reads: a shared file a shell
/// writes in place is not judged (named in `capabilities`).
fn git_command_paths(words: &[Word], write_dir: &Path, project: &Path) -> Vec<(String, bool)> {
    let Some((head, rest)) = words.split_first() else {
        return Vec::new();
    };
    if unreadable_word(head) || head.text() != "git" {
        return Vec::new();
    }
    let Some((sub, args)) = rest.split_first() else {
        return Vec::new();
    };
    if unreadable_word(sub) {
        return Vec::new();
    }
    let args: Vec<String> = args.iter().map(Word::text).collect();
    match sub.text().as_str() {
        "add" => add_taken_paths(&args, write_dir, project)
            .into_iter()
            .map(|rel| (rel, false))
            .collect(),
        "commit" => {
            let staged_only = commit_takes_only_the_staged_set(&args);
            commit_taken_paths(&args, write_dir)
                .into_iter()
                .map(|rel| (rel, staged_only))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Whether every reading of these `git commit` arguments takes its paths from the staged set
/// alone: no reading carries `-a`/`--all`, `-i`/`--include` or a path word — the three shapes
/// [`commit_taken_paths`] widens with the work tree's changed files by. A commit of such a
/// shape can hold work-tree content its index never staged, so the merge-commit allowance
/// ([`shared_file_guard`]) must not judge it by the staged content alone and lets it fall
/// through to the lease refusal.
// @cc:later this predicate must stay in step with the widening shapes `commit_taken_paths`
// reads (its `all`/`include`/`paths` branches); they are paired on purpose, so a change there
// re-reads this one.
fn commit_takes_only_the_staged_set(args: &[String]) -> bool {
    read_git_args(
        args,
        COMMIT_VALUE_OPTS,
        COMMIT_ATTACHED_OPTS,
        COMMIT_LONG_VALUE_OPTS,
    )
    .iter()
    .all(|reading| {
        !reading.letters.contains(&'a')
            && !reading.long.iter().any(|a| names_widening(a, "--all"))
            && !reading.letters.contains(&'i')
            && !reading.long.iter().any(|a| names_widening(a, "--include"))
            && reading.paths.is_empty()
    })
}

/// The repo-relative paths a `git add` with these arguments would stage, as the reports
/// refusal reads the same arguments ([`read_git_args`]): the path words, and the work tree's
/// changed files when `-A`/`-u` names no path of its own. A dry run stages nothing. An
/// untracked file at a taken path is not read: the shared entries name tracked files.
fn add_taken_paths(args: &[String], write_dir: &Path, project: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for reading in read_git_args(args, &[], &[], &["--pathspec-from-file", "--chmod"]) {
        if reading.letters.contains(&'n') || reading.long.iter().any(|a| names_long(a, "--dry-run"))
        {
            continue;
        }
        let mut paths = reading.paths.clone();
        if paths.iter().all(|p| is_forcing_expansion(p))
            && (reading.letters.contains(&'A')
                || reading.letters.contains(&'u')
                || reading
                    .long
                    .iter()
                    .any(|a| names_widening(a, "--no-ignore-removal"))
                || reading.long.iter().any(|a| names_widening(a, "--all"))
                || reading.long.iter().any(|a| names_widening(a, "--update")))
        {
            // `-A`/`-u` with no path word of its own: the whole work tree's changed files.
            out.extend(changed_names(write_dir, &[]));
            continue;
        }
        out.extend(
            paths
                .drain(..)
                .filter_map(|raw| resolve_rel(&raw, write_dir, project)),
        );
    }
    out
}

/// The root-relative paths a `git commit` with these arguments would take, as the reports
/// refusal reads the same arguments ([`read_git_args`]): the staged set, widened by `-a`/`-i`
/// with the work tree's changed files; the words naming paths are asked of git itself, which
/// resolves them against the folder the command runs in ([`reports_git`]'s `-C`).
fn commit_taken_paths(args: &[String], write_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for reading in read_git_args(
        args,
        COMMIT_VALUE_OPTS,
        COMMIT_ATTACHED_OPTS,
        COMMIT_LONG_VALUE_OPTS,
    ) {
        let all = reading.letters.contains(&'a')
            || reading.long.iter().any(|a| names_widening(a, "--all"));
        let include = reading.letters.contains(&'i')
            || reading.long.iter().any(|a| names_widening(a, "--include"));
        let paths = reading.paths.as_slice();
        if all {
            out.extend(staged_names(write_dir, &[]));
            out.extend(changed_names(write_dir, &[]));
        } else if include {
            out.extend(staged_names(write_dir, &[]));
            if !paths.is_empty() {
                out.extend(changed_names(write_dir, paths));
            }
        } else if paths.is_empty() {
            out.extend(staged_names(write_dir, &[]));
        } else {
            out.extend(staged_names(write_dir, paths));
            out.extend(changed_names(write_dir, paths));
        }
    }
    out
}

/// The staged changes other than deletions, as root-relative names — the reports refusal's
/// [`STAGED_CHANGES`] query ([`reports_git`], read-only). A query git cannot answer lists
/// none.
fn staged_names(dir: &Path, paths: &[String]) -> Vec<String> {
    query_output(dir, STAGED_CHANGES, paths, &[])
        .map(|out| {
            out.split(|b| *b == 0)
                .filter(|e| !e.is_empty())
                .map(|e| String::from_utf8_lossy(e).into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// The tracked files whose work tree side holds a change other than deletion, as
/// root-relative names — the reports refusal's [`WORKTREE_CHANGES`] query through
/// [`content_overrides`], so no filter or hook the repository's configuration names runs and
/// no index is written. A query git cannot answer lists none.
fn changed_names(dir: &Path, paths: &[String]) -> Vec<String> {
    content_overrides(dir)
        .and_then(|overrides| query_output(dir, WORKTREE_CHANGES, paths, &overrides))
        .map(|out| {
            out.split(|b| *b == 0)
                .filter_map(changed_in_work_tree)
                .map(|p| String::from_utf8_lossy(p).into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// SPEC-20261202-shared-file-guard-merge-commit (REQ-1, D-1): whether the checkout at `top`
/// holds an in-progress merge and every one of `paths` is staged byte-identical to every
/// source head's committed content. The heads are the `MERGE_HEAD` lines of the git folder
/// ([`merge_head_names`]); each head must then list no queried path through
/// [`HEAD_VS_STAGED`] — an added, changed or deleted staged path alike, so a path the head
/// does not hold (it lists as an addition) and a staged deletion of a path it does hold are
/// differences too. A checkout that is not mid-merge, a head line that is not a 40-digit hex,
/// and any difference refuse the allowance (REQ-2). The queries run in `dir`, the folder the
/// commit command runs in ([`staged_names`]' reading).
fn merge_brings_only_the_staged_content(dir: &Path, top: &Path, paths: &[String]) -> bool {
    let Some(heads) = merge_head_names(top) else {
        return false;
    };
    !heads.is_empty()
        && heads.iter().all(|head| {
            let mut query = HEAD_VS_STAGED.to_vec();
            query.push(head);
            !lists_any_of_the_paths(dir, &query, paths)
        })
}

/// SPEC-20261203-shared-file-three-way-join (REQ-1, REQ-2, REQ-4, D-1): whether the checkout at
/// `top` is mid-merge with exactly one source head and every one of `paths` is staged
/// byte-identical to the automatic three-way merge git computes for the two heads. The merge is
/// recomputed without touching the work tree or the index — `git merge-tree --write-tree` under
/// [`QUERY_SETTINGS`] and literal pathspecs, run in `dir` like
/// [`merge_brings_only_the_staged_content`]'s queries — and a recomputation that cannot run or
/// exits non-zero (a conflicted merge among these) refuses the allowance (REQ-2). On success the
/// written tree id is the first output line, and the blob of each path in that tree must equal
/// the path's staged bytes (`git cat-file -p` from the stage-0 index entry, in `dir`; a path
/// with no staged entry alike) — byte equality is the whole proof, so a hand-edited staged line
/// differs and falls through to the lease refusal (REQ-2, D-1). A second source head, or a
/// [`merge_head_names`] line that is not a 40-digit hex, refuses before the recomputation is
/// attempted (REQ-4).
fn merge_tree_matches_the_staged_content(dir: &Path, top: &Path, paths: &[String]) -> bool {
    let Some(heads) = merge_head_names(top) else {
        return false;
    };
    // REQ-4: an octopus, an empty merge state or a malformed head line refuses before any
    // recomputation is attempted.
    let [merge_head] = heads.as_slice() else {
        return false;
    };
    let Some(head) = head_sha(top) else {
        return false;
    };
    let merge_query = [
        "--literal-pathspecs",
        "merge-tree",
        "--write-tree",
        head.as_str(),
        merge_head.as_str(),
    ];
    // The recomputation touches neither the work tree nor the index (`--no-optional-locks` of
    // [`QUERY_SETTINGS`]); a non-zero exit names conflicts and is no proof (REQ-2).
    let Some(out) = reports_git(dir, &merge_query, &[]) else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    fn as_oid(bytes: &[u8]) -> Option<&str> {
        std::str::from_utf8(bytes)
            .ok()
            .filter(|name| name.len() == 40 && name.bytes().all(|b| b.is_ascii_hexdigit()))
    }
    // The written tree id is the first output line; a further line would name conflicts.
    let Some(line_end) = out.stdout.iter().position(|b| *b == b'\n') else {
        return false;
    };
    let Some(tree) = as_oid(&out.stdout[..line_end]) else {
        return false;
    };
    let blob = |rev: &str| {
        let blob_query = ["--literal-pathspecs", "cat-file", "-p", rev];
        reports_git(dir, &blob_query, &[])
            .filter(|result| result.status.success())
            .map(|result| result.stdout)
    };
    paths.iter().all(|path| {
        let staged = format!(":{path}");
        let in_tree = format!("{tree}:{path}");
        blob(&in_tree).is_some_and(|tree_bytes| blob(&staged) == Some(tree_bytes))
    })
}

/// The source heads of the in-progress merge of the work tree at `top`: one per non-empty
/// `MERGE_HEAD` line of the git folder ([`git_folder`], file system only — no process and no
/// index write, as [`head_sha`] reads its refs), each trimmed to 40 hex digits like
/// [`head_sha`]'s own check. `None` — and the allowance refused — when the checkout is not
/// mid-merge, the file is unreadable, or a line is not a head shape. An octopus names one
/// line per head, and [`merge_brings_only_the_staged_content`] requires every head to agree.
fn merge_head_names(top: &Path) -> Option<Vec<String>> {
    let text = read_regular(&git_folder(top)?.join("MERGE_HEAD"), GIT_SMALL_FILE_LIMIT)?;
    let as_sha = |line: &str| {
        let sha = line.trim();
        (sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sha.to_string())
    };
    let mut heads = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        heads.push(as_sha(line)?);
    }
    Some(heads)
}

/// Whether the git `query`, run for exactly `paths`, lists one of them: a `-z` entry compared
/// against the exact bytes of the queried names. A query git cannot answer lists none.
fn lists_any_of_the_paths(dir: &Path, query: &[&str], paths: &[String]) -> bool {
    query_output(dir, query, paths, &[]).is_some_and(|out| {
        out.split(|b| *b == 0)
            .any(|entry| paths.iter().any(|path| path.as_bytes() == entry))
    })
}

/// The `--path` list and the inner words of a `card line-lease` wrapper the command text
/// fixes: `(moai | moai-cli) card line-lease … --path <path> … -- <inner command>`, read with
/// the token shapes [`crate::hook_bash_boundary`] reads its line-lease compounds by — the
/// command word, the subcommand operands and the first literal `--` all literal. A form the
/// reader cannot parse answers `None`, and the line is then judged only as its bare words
/// read: the leases such a wrapper takes itself still hold while its command runs (named in
/// `capabilities`).
// @cc:careful this is the allow path of the shared-file rule: a matched wrapper lets its line
// through on the text alone, so every word it reads must be literal, and an unmatched wrapper
// must never take the inner command's judgment away from the bare-words reading of the line.
fn line_lease_wrapper(words: &[Word]) -> Option<(Vec<String>, &[Word])> {
    let (head, rest) = words.split_first()?;
    if unreadable_word(head) || !matches!(head.text().as_str(), "moai" | "moai-cli") {
        return None;
    }
    let dashes = rest
        .iter()
        .position(|w| !unreadable_word(w) && w.text() == "--")?;
    let own = &rest[..dashes];
    // The subcommand operands, as the boundary reads them: `card`, then `line-lease`.
    let mut operands = own.iter().filter(|w| !option_word(w));
    if operands.next().is_none_or(|w| w.text() != "card") {
        return None;
    }
    if operands.next().is_none_or(|w| w.text() != "line-lease") {
        return None;
    }
    // The wrapper's own paths: every literal `--path` value before the `--`, one per option,
    // as `card line-lease` reads them. A value an expansion decides matches nothing; a glob
    // value is a lease pattern and is kept as the pattern it is.
    let mut leased = Vec::new();
    let mut i = 0;
    while i < own.len() {
        let text = own[i].text();
        if let Some(value) = text.strip_prefix("--path=") {
            if own[i].dynamic {
                return None;
            }
            leased.push(value.to_string());
        } else if text == "--path" {
            let value = own.get(i + 1)?;
            if value.dynamic {
                return None;
            }
            leased.push(value.text());
            i += 1;
        } else if own[i].dynamic {
            return None;
        }
        i += 1;
    }
    if leased.is_empty() {
        // The CLI refuses a lease without a path and never runs the inner command, so a
        // wrapper without one names nothing this rule allows.
        return None;
    }
    Some((leased, &rest[dashes + 1..]))
}

/// A command word the text does not fix: an expansion or substitution, a glob character, a
/// brace list, or a first `=` (a command word in some shells) — the shapes
/// [`crate::hook_bash_boundary`] calls unreadable, mirrored here (its helper is private).
fn unreadable_word(w: &Word) -> bool {
    if w.dynamic {
        return true;
    }
    w.chars
        .iter()
        .any(|&(c, bare)| bare && matches!(c, '*' | '?' | '[' | '{'))
        || w.chars.first() == Some(&('=', true))
}

/// A readable option word, as the boundary's private `Word::is_option` reads one: a dash
/// first (quoted or not, the program sees the same), and not a lone dash.
fn option_word(w: &Word) -> bool {
    !w.dynamic && w.chars.len() > 1 && w.chars[0].0 == '-'
}

/// The words of `args` that name paths: everything that does not start with `-`, and every
/// word after a `--`. An option's value (`mv -t DIR`) is kept as a path too; asking the lock
/// about one more path never allows a call.
fn path_words(args: &[String]) -> Vec<&String> {
    let mut after_dashes = false;
    let mut out = Vec::new();
    for word in args {
        if after_dashes || !word.starts_with('-') {
            out.push(word);
        } else if word == "--" {
            after_dashes = true;
        }
    }
    out
}

/// `word` with each `{a,b}` group spelled out, as a shell does before it looks for files
/// (`tests/{a,b}.rs` → `tests/a.rs`, `tests/b.rs`). A group without a comma (`${HOME}`) stays
/// as it is. At most 256 words come back; a word past that limit is left out of the list, so
/// a line with that many alternatives is not read in full (named in `capabilities`).
fn expand_braces(word: &str) -> Vec<String> {
    fn go(word: &str, depth: u8, out: &mut Vec<String>) {
        if out.len() >= 256 {
            return;
        }
        let Some(open) = word.find('{') else {
            out.push(word.to_string());
            return;
        };
        let mut level = 0usize;
        let mut commas = Vec::new();
        let mut close = None;
        for (i, c) in word[open..].char_indices() {
            match c {
                '{' => level += 1,
                '}' => {
                    level -= 1;
                    if level == 0 {
                        close = Some(open + i);
                        break;
                    }
                }
                ',' if level == 1 => commas.push(open + i),
                _ => {}
            }
        }
        let Some(close) = close.filter(|_| !commas.is_empty() && depth < 4) else {
            out.push(word.to_string());
            return;
        };
        let (head, tail) = (&word[..open], &word[close + 1..]);
        let mut start = open + 1;
        for end in commas.into_iter().chain([close]) {
            go(
                &format!("{head}{}{tail}", &word[start..end]),
                depth + 1,
                out,
            );
            start = end + 1;
        }
    }
    let mut out = Vec::new();
    go(word, 0, &mut out);
    out
}

/// True when `text` matches the shell pattern `pat` (`*`, `?`, `[set]`, `[!set]`, ranges)
/// within one path segment: no `/` is crossed by a wildcard because the caller matches
/// segment by segment.
fn glob_match(pat: &[char], text: &[char]) -> bool {
    match pat.first() {
        None => text.is_empty(),
        Some('*') => (0..=text.len()).any(|i| glob_match(&pat[1..], &text[i..])),
        Some('?') => !text.is_empty() && glob_match(&pat[1..], &text[1..]),
        Some('[') => {
            // `[` closes at the first `]` after at least one member; without one it is plain.
            let close = pat
                .iter()
                .skip(2)
                .position(|c| *c == ']')
                .map(|i| i + 2)
                .filter(|_| !text.is_empty());
            let Some(close) = close else {
                return text.first() == Some(&'[') && glob_match(&pat[1..], &text[1..]);
            };
            let set = &pat[1..close];
            let (negated, set) = match set.first() {
                Some('!') | Some('^') => (true, &set[1..]),
                _ => (false, set),
            };
            let c = text[0];
            let mut hit = false;
            let mut i = 0;
            while i < set.len() {
                if i + 2 < set.len() && set[i + 1] == '-' {
                    hit |= set[i] <= c && c <= set[i + 2];
                    i += 3;
                } else {
                    hit |= set[i] == c;
                    i += 1;
                }
            }
            hit != negated && glob_match(&pat[close + 1..], &text[1..])
        }
        Some(c) => text.first() == Some(c) && glob_match(&pat[1..], &text[1..]),
    }
}

/// The work tree (its resolved top) and TDD record holding `resolved`, when the record is in
/// GREEN or REFACTOR.
fn green_record(resolved: &Path) -> Option<(PathBuf, crate::tdd::Record)> {
    let top = crate::tdd::work_tree_top(resolved)?;
    let record = crate::tdd::git_dir(&top).and_then(|g| crate::tdd::read_record(&g))?;
    Some((top, record))
}

/// The locked test files (absolute) inside `word` when it names a folder that exists: removing
/// or moving the folder removes or moves them.
fn locked_inside(word: &str, cwd: &Path) -> Vec<String> {
    let resolved = crate::hook_config::canonical(&cwd.join(word));
    if !resolved.is_dir() {
        return Vec::new();
    }
    let Some((top, record)) = green_record(&resolved) else {
        // A folder above the work tree holds the whole tree: the record is the cwd's.
        return match green_record(&crate::hook_config::canonical(cwd)) {
            Some((top, record)) if top.starts_with(&resolved) => record
                .locked
                .iter()
                .map(|l| top.join(l).to_string_lossy().into_owned())
                .collect(),
            _ => Vec::new(),
        };
    };
    let Ok(rel) = resolved.strip_prefix(&top) else {
        return Vec::new();
    };
    let rel = rel.to_string_lossy().replace('\\', "/");
    record
        .locked
        .iter()
        .filter(|l| rel.is_empty() || l.starts_with(&format!("{rel}/")))
        .map(|l| top.join(l).to_string_lossy().into_owned())
        .collect()
}

/// The locked test files (absolute) the glob `word` names or holds, matched segment by segment
/// against the start of each path in the record's list; the folder part before the first
/// wildcard is resolved like any path.
fn locked_matching(word: &str, cwd: &Path) -> Vec<String> {
    let lexical = crate::hook_config::normalize(&cwd.join(word));
    // The first wildcard name splits the path; a root or a drive or verbatim prefix never does.
    let (fixed, rest) = split_glob_path(&lexical);
    let resolved = crate::hook_config::canonical(&fixed);
    let Some((top, record)) = green_record(&resolved) else {
        return Vec::new();
    };
    let Ok(rel) = resolved.strip_prefix(&top) else {
        return Vec::new();
    };
    let mut segments: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    segments.extend(rest);
    record
        .locked
        .iter()
        .filter(|locked| {
            // The pattern may stop at a folder (`t*` names `tests`): it then names every locked
            // file inside that folder, like a folder word does ([`locked_inside`]).
            let parts: Vec<&str> = locked.split('/').collect();
            segments.len() <= parts.len()
                && segments.iter().zip(&parts).all(|(p, t)| {
                    let (p, t): (Vec<char>, Vec<char>) = (p.chars().collect(), t.chars().collect());
                    glob_match(&p, &t)
                })
        })
        .map(|l| top.join(l).to_string_lossy().into_owned())
        .collect()
}

/// Shell words that open or close a compound statement; read as a command separator.
/// The command word finder `command_index` (src/claim_verify.rs) reads the same closed list for its reserved-word skip.
pub(crate) const STRUCTURE_WORDS: [&str; 12] = [
    "!", "{", "}", "if", "then", "elif", "else", "fi", "while", "until", "do", "done",
];

/// The closed rule for what the Bash lock reads of the shell's own syntax (SPEC REQ-10, REQ-11):
///
/// 1. A backtick pair becomes `$( … )`.
/// 2. A word is a run of characters between boundaries; the boundaries are white space, `;`,
///    `&`, `|`, `(`, `)`, `'` and `"`. A word that equals one of [`STRUCTURE_WORDS`] becomes
///    `;`, so a command behind it is read as a command of its own, also inside a `sh -c` or
///    `eval` script, which the command reading opens one level deep.
/// 3. A `$` written right before an opening `'` or `"` is dropped: ANSI-C (`$'…'`) and locale
///    (`$"…"`) quoting read as plain quoting. Escape sequences inside `$'…'` are not decoded.
///
/// A structure word is changed wherever it stands as a whole word, inside quotes too, which
/// there stays inside its quotes and so makes no command; as an unquoted argument it refuses
/// (`echo do rm …`), a named false refusal. Everything else about the shell stays unread and is
/// named in `capabilities`.
fn open_shell_structure(command: &str) -> String {
    let ticks = command.matches('`').count();
    let mut text = String::with_capacity(command.len() + 8);
    let mut inside = false;
    for c in command.chars() {
        if c == '`' && ticks.is_multiple_of(2) {
            text.push_str(if inside { ")" } else { "$(" });
            inside = !inside;
        } else {
            text.push(c);
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        out.push_str(if STRUCTURE_WORDS.contains(&word.as_str()) {
            ";"
        } else {
            word.as_str()
        });
        word.clear();
    };
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' && quote != Some('\'') {
            // The escaped character is part of the word, never a boundary.
            word.push(c);
            if let Some(next) = chars.next() {
                word.push(next);
            }
            continue;
        }
        let is_quote = c == '\'' || c == '"';
        if !(c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')') || is_quote) {
            word.push(c);
            continue;
        }
        if is_quote && quote.is_none() && word.ends_with('$') {
            word.pop();
        }
        flush(&mut word, &mut out);
        out.push(c);
        if is_quote {
            quote = match quote {
                None => Some(c),
                Some(open) if open == c => None,
                other => other,
            };
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A6 for Bash (SPEC-20261119-enforce-spec-hooks REQ-1…REQ-4, REQ-8, REQ-9): why a command
/// line is refused while this worktree's TDD cycle locks a test, or `None`. Only `rm`,
/// `unlink`, `git rm`, `mv` and `git mv` are read (also as `busybox rm`, under `git -C dir`,
/// and behind the shell structure [`open_shell_structure`] opens up). Each word is read as it
/// is written, and again spelled the way the shell does first: `{a,b}` groups
/// opened, and `*`, `?` and `[..]` matched against the record's locked files. A folder that
/// exists and holds a locked file, or holds the whole work tree, counts as that file. A
/// removal's target that does not exist is left out: removing nothing changes no test, and
/// the lock's rule against a new test file must not refuse it. Every path of a move counts,
/// the destination too.
///
/// Not read (the engine's `capabilities` names each): redirections, `tee`, `sed -i`, scripts,
/// variables (`rm $F`), `xargs`, `find -exec` and `find -delete`, extended globs (`@(..)`),
/// `~`, braces past 256 alternatives or 4 levels, escape sequences inside `$'..'`, `coproc`,
/// the other writers (`cp`, `truncate`, `dd of=`, `install`, `ln -f`, `rsync --delete`,
/// `git checkout --`, `git restore`, `git stash`, `git apply`), and a command run after a
/// `cd`. The shell syntax that is read is the closed rule of [`open_shell_structure`].
pub fn bash_lock_guard(command: &str, cwd: &Path) -> Option<&'static str> {
    let mut paths: Vec<String> = Vec::new();
    let mut collect = |words: Vec<String>, removal: bool| {
        for word in words {
            // The word as written (the tokenizer has already removed quotes and backslashes; a
            // quoted Windows verbatim spelling `\\?\C:\…` is read as its plain path, REQ-2 of
            // SPEC-20261210-windows-hook-verdicts), then each spelling its braces open to.
            let word = plain_path_word(&word, cfg!(windows)).into_owned();
            let mut spellings = vec![word.clone()];
            for spelled in expand_braces(&word) {
                if !spellings.contains(&spelled) {
                    spellings.push(spelled);
                }
            }
            for spelled in spellings {
                if spelled.contains(['*', '?', '[']) {
                    paths.extend(locked_matching(&spelled, cwd));
                }
                if removal && std::fs::symlink_metadata(cwd.join(&spelled)).is_err() {
                    continue;
                }
                paths.extend(locked_inside(&spelled, cwd));
                paths.push(spelled);
            }
        }
    };
    let words_of = |args: &[String]| path_words(args).into_iter().cloned().collect::<Vec<_>>();
    let opened = open_shell_structure(command);
    for (name, args) in crate::claim_verify::shell_commands(&opened) {
        let (name, args) = match name.as_str() {
            "busybox" | "toybox" if !args.is_empty() => (args[0].clone(), args[1..].to_vec()),
            _ => (name, args),
        };
        match name.as_str() {
            "rm" | "unlink" => collect(words_of(&args), true),
            "mv" => collect(words_of(&args), false),
            "git" => {
                for sub in crate::claim_verify::git_subcommands(&args) {
                    let removal = match sub.verb.as_str() {
                        "rm" => true,
                        "mv" => false,
                        _ => continue,
                    };
                    let dir = git_dir_of(&sub.global, cwd);
                    let words = words_of(&sub.rest);
                    if dir == cwd {
                        collect(words, removal);
                    } else {
                        let rebased = words
                            .iter()
                            .map(|w| dir.join(w).to_string_lossy().into_owned())
                            .collect();
                        collect(rebased, removal);
                    }
                }
            }
            _ => {}
        }
    }
    if paths.is_empty() {
        return None;
    }
    crate::tdd::lock_refusal(&paths, cwd)
}

const SPEC_FIRST: &str = "MoAI tool-preflight: on a SPEC work branch (spec/<slug>-<yyyymmdd>; the older spec/<yyyymmdd>-<slug> is still read), files outside .moai/specs/ are written only after the branch's SPEC exists; write .moai/specs/SPEC-<yyyymmdd>-<slug>/spec.md first (`moai spec new`; when the branch date is not today, `moai spec new --date YYYY-MM-DD`); a SPEC whose id differs from the branch name is linked by a `branch:` line in its frontmatter that names this branch (status draft or approved).";

/// Refusal for a branch name that reads as two SPEC ids with no SPEC folder of exactly one of
/// them (SPEC-20261119-spec-branch-name-first REQ-5). A fixed string: the branch name is input
/// and is not echoed.
const SPEC_TWO_IDS: &str = "MoAI tool-preflight: this SPEC work branch name reads as two SPEC ids (read name first as spec/<slug>-<yyyymmdd> or date first as spec/<yyyymmdd>-<slug>, and with or without a trailing repair suffix -r<N>, it gives different ids), so files outside .moai/specs/ are refused; create the branch with `moai spec take` (it names it spec/<slug>-<yyyymmdd> and refuses a name that reads two ways), or make the SPEC folder of only the intended id under .moai/specs/.";

/// The branch HEAD names in the work tree at `top`, read from the file system: `.git` is the
/// git folder, or a file `gitdir: <folder>` for a linked worktree. `None` when detached or
/// unreadable.
fn work_tree_branch(top: &Path) -> Option<String> {
    let dir = git_folder(top)?;
    let head = read_regular(&dir.join("HEAD"), GIT_SMALL_FILE_LIMIT)?;
    head.trim()
        .strip_prefix("ref: refs/heads/")
        .map(str::to_string)
}

/// The git folder of the work tree at `top`: `.git` itself, or the folder a linked worktree's
/// `.git` file (`gitdir: <folder>`) names. File system only.
fn git_folder(top: &Path) -> Option<PathBuf> {
    let git = top.join(".git");
    if git.is_dir() {
        return Some(git);
    }
    let pointer = read_regular(&git, GIT_SMALL_FILE_LIMIT)?;
    let target = PathBuf::from(pointer.trim().strip_prefix("gitdir:")?.trim());
    Some(if target.is_absolute() {
        target
    } else {
        top.join(target)
    })
}

/// The commit the branch HEAD names points at, in the work tree at `top`, read from the file
/// system only (no git process; SPEC-20261119-enforce-ac-verify-recorded D-2): `HEAD`, then the
/// branch's ref file, then `packed-refs`. A linked worktree keeps its branches in the common
/// folder its git folder names (`commondir`). `None` when HEAD is detached or any step is
/// unreadable, or the answer is not 40 hex digits.
fn head_sha(top: &Path) -> Option<String> {
    let dir = git_folder(top)?;
    let branch = work_tree_branch(top)?;
    let name = format!("refs/heads/{branch}");
    // A file that is there but cannot be read within its bound (too large, not a regular file)
    // ends the lookup: it is not read as if it were absent.
    let present = |path: &Path| std::fs::symlink_metadata(path).is_ok();
    let commondir = dir.join("commondir");
    let common = match read_regular(&commondir, GIT_SMALL_FILE_LIMIT) {
        Some(text) => {
            let path = PathBuf::from(text.trim());
            if path.is_absolute() {
                path
            } else {
                dir.join(path)
            }
        }
        None if present(&commondir) => return None,
        None => dir.clone(),
    };
    let as_sha = |text: &str| {
        let sha = text.trim();
        (sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sha.to_string())
    };
    for folder in [&dir, &common] {
        let file = folder.join(&name);
        match read_regular(&file, GIT_SMALL_FILE_LIMIT) {
            Some(text) => return as_sha(&text),
            None if present(&file) => return None,
            None => {}
        }
    }
    let packed = read_regular(&common.join("packed-refs"), PACKED_REFS_LIMIT)?;
    packed.lines().find_map(|line| {
        let (sha, reference) = line.split_once(' ')?;
        (reference.trim() == name).then(|| as_sha(sha)).flatten()
    })
}

/// The small git files (`HEAD`, a ref file, `commondir`, a `.git` pointer) are read up to this
/// size, and `packed-refs` up to [`PACKED_REFS_LIMIT`]; a larger file is not read
/// (SPEC-20261119-ac-verify-recorded-limits REQ-6).
const GIT_SMALL_FILE_LIMIT: u64 = 4096;
const PACKED_REFS_LIMIT: u64 = 8 * 1024 * 1024;

/// Opens `path` for reading without waiting: on unix a FIFO opens at once (`O_NONBLOCK`).
pub(crate) fn open_for_reading(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    options.open(path)
}

/// The text of the regular file at `path` when it is at most `limit` bytes (`limit` reads, one
/// more does not); `None` for a missing file, a directory, a FIFO, a larger file and a file that
/// is not UTF-8. The kind and the size come from the opened handle and the read stops at
/// `limit + 1` bytes, so a file swapped or grown after the open cannot make the read wait or
/// long. Stop and the hooks call this, and they must never wait on a path the work tree names.
fn read_regular(path: &Path, limit: u64) -> Option<String> {
    use std::io::Read;
    let file = open_for_reading(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut text = String::new();
    file.take(limit + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= limit).then_some(text)
}

/// One runnable `verify:` command of a SPEC criterion: the AC id, the command's position in the
/// criterion's `verify:` value and the command with its white space collapsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyCommand {
    pub ac: String,
    pub position: usize,
    pub command: String,
}

/// The SPEC of the SPEC work branch checked out in a work tree, and its commit
/// (SPEC-20261119-enforce-ac-verify-recorded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcWork {
    pub spec: String,
    pub head: String,
    pub commands: Vec<VerifyCommand>,
}

/// The characters of a command line with whether each is shell syntax: not inside quotes (the
/// quote characters themselves and an escaped character count as text). The second value says a
/// quote is still open at the end. A backslash escapes the next character outside quotes and in
/// double quotes; single quotes have no escape.
fn shell_chars(text: &str) -> (Vec<(char, bool)>, bool) {
    let mut out = Vec::with_capacity(text.len());
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some('\'') => {
                out.push((c, false));
                if c == '\'' {
                    quote = None;
                }
            }
            Some(_) => {
                out.push((c, false));
                if c == '\\' {
                    if let Some(next) = chars.next() {
                        out.push((next, false));
                    }
                } else if c == '"' {
                    quote = None;
                }
            }
            None => match c {
                '\'' | '"' => {
                    out.push((c, false));
                    quote = Some(c);
                }
                '\\' => {
                    out.push((c, false));
                    if let Some(next) = chars.next() {
                        out.push((next, false));
                    }
                }
                _ => out.push((c, true)),
            },
        }
    }
    (out, quote.is_some())
}

/// `text` folded the way a shell reads it (SPEC-20261119-ac-verify-recorded-limits REQ-3): a run
/// of spaces and tabs outside quotes becomes one space; a newline (it ends a command), a no-break
/// space (it is a letter of a word) and everything inside quotes stay as they are; the ends lose
/// spaces, tabs and newlines (a trailing newline only ends the command), except that an
/// unterminated quote keeps what follows it. The recorder and the SPEC's `verify:` commands are
/// folded by this one function, so they meet on the same text.
pub fn collapse_whitespace(text: &str) -> String {
    let (chars, open) = shell_chars(text);
    let blank = |&(c, syntax): &(char, bool)| syntax && matches!(c, ' ' | '\t');
    let mut folded: Vec<(char, bool)> = Vec::with_capacity(chars.len());
    for item in chars {
        if blank(&item) {
            if folded.last().is_some_and(&blank) {
                continue;
            }
            folded.push((' ', true));
        } else {
            folded.push(item);
        }
    }
    let trimmable = |&(c, syntax): &(char, bool)| syntax && matches!(c, ' ' | '\t' | '\n');
    let start = folded
        .iter()
        .position(|i| !trimmable(i))
        .unwrap_or(folded.len());
    let end = if open {
        folded.len()
    } else {
        folded
            .iter()
            .rposition(|i| !trimmable(i))
            .map_or(start, |p| p + 1)
    };
    folded[start..end.max(start)]
        .iter()
        .map(|&(c, _)| c)
        .collect()
}

/// Whether `command` has an unfilled placeholder: an unquoted `<`, a letter or `_` right after
/// it and a `>` further on with no other shell operator between (the template's
/// `<command that checks it>` and `--spec <id>` are placeholders). A `<` followed by white
/// space, `<` or a digit, a heredoc `<<`, a quoted or escaped `<` and a `<` with no `>` after it
/// are shell syntax. `cmd <in >out` also reads as a placeholder; a SPEC writes redirections with
/// spaces.
fn has_placeholder(command: &str) -> bool {
    let (chars, _) = shell_chars(command);
    for (i, &(c, syntax)) in chars.iter().enumerate() {
        if !(syntax && c == '<') {
            continue;
        }
        if !chars
            .get(i + 1)
            .is_some_and(|&(n, s)| s && (n.is_ascii_alphabetic() || n == '_'))
        {
            continue;
        }
        for &(n, s) in &chars[i + 1..] {
            if s && n == '>' {
                return true;
            }
            if s && matches!(n, '<' | '|' | ';' | '&' | '(' | ')' | '\n' | '$' | '`') {
                break;
            }
        }
    }
    false
}

/// A SPEC file is read up to this size; a larger one is not read.
const AC_SPEC_LIMIT: u64 = 1 << 20;

/// The commands of one `verify:` value: each `` `…` `` span when it holds backticks (the form
/// `` `a`; `b` ``), else the value. A command with an unfilled `<…>` placeholder (see
/// [`has_placeholder`]) is left out, as is an empty one.
fn verify_commands(value: &str) -> Vec<String> {
    let parts: Vec<&str> = if value.contains('`') {
        value.split('`').skip(1).step_by(2).collect()
    } else {
        vec![value]
    };
    parts
        .into_iter()
        .map(collapse_whitespace)
        .filter(|c| !c.is_empty())
        .filter(|c| !has_placeholder(c))
        .collect()
}

/// The branch SPEC of the work tree holding `dir`: the branch must be a SPEC branch in either
/// form (`spec/<slug>-<yyyymmdd>` or the old `spec/<yyyymmdd>-<slug>`, with an optional `-rN`),
/// the SPEC `.moai/specs/SPEC-<yyyymmdd>-<slug>/spec.md` must read (at most 1 MiB), and HEAD's
/// commit must read. Every `verify:` command of its criteria is listed by criterion and position;
/// criteria with `manual:` or `unknown:` and commands with a placeholder are not. `None` when any
/// step cannot be read. File system only, so Stop may call it.
pub fn ac_work(dir: &Path) -> Option<AcWork> {
    let top = work_tree_top(dir)?;
    let branch = work_tree_branch(&top)?;
    // Both branch forms, with or without a repair suffix; a name that reads as two SPECs is
    // settled by the SPEC folder of exactly one reading, else it names no SPEC here.
    let spec = match spec_branch::resolve(&branch, Some(&top.join(".moai").join("specs"))) {
        Resolved::One(id) => id,
        Resolved::NotSpec | Resolved::Ambiguous(_) => return None,
    };
    let head = head_sha(&top)?;
    let path = top.join(".moai/specs").join(&spec).join("spec.md");
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > AC_SPEC_LIMIT {
        return None;
    }
    let text = read_regular(&path, AC_SPEC_LIMIT)?;
    let doc = crate::spec_doc::parse(
        &text,
        &crate::spec_doc::Options {
            folder: Some(spec.clone()),
            closure: false,
        },
    );
    let commands = doc
        .acceptance
        .iter()
        .filter_map(|c| c.verify.as_deref().map(|v| (c, v)))
        .flat_map(|(c, v)| {
            verify_commands(v)
                .into_iter()
                .enumerate()
                .map(|(position, command)| VerifyCommand {
                    ac: c.id.clone(),
                    position,
                    command,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    Some(AcWork {
        spec,
        head,
        commands,
    })
}

/// Whether `spec` is a file whose frontmatter (between the first two `---` lines) has the line
/// `id: <id>`.
fn spec_names(spec: &Path, id: &str) -> bool {
    let Some(text) = read_regular(spec, AC_SPEC_LIMIT) else {
        return false;
    };
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return false;
    }
    let want = format!("id: {id}");
    lines
        .take_while(|l| l.trim_end() != "---")
        .any(|l| l.trim_end() == want)
}

/// A5: the reason a write is refused because its SPEC work branch has no SPEC yet, or `None`.
/// The work tree is the one holding each WRITTEN file — the nearest `.git` (folder or file)
/// above its resolved path — not the one holding the session's folder (C-86 audit N2): a
/// worktree nested in the primary checkout (`.claude/worktrees/<x>`) has its own branch.
fn spec_before_code(paths: &[String], cwd: &Path) -> Option<&'static str> {
    paths.iter().find_map(|p| {
        let path = Path::new(p);
        let absolute = if path.is_absolute() {
            path.to_path_buf()
        } else {
            cwd.join(path)
        };
        let resolved = crate::hook_config::canonical(&absolute);
        let top = work_tree_top(&resolved)?;
        // #3176 audit N2: a work tree without a `.moai` folder at its root is not a MoAI
        // project; its `spec/…` branch is not this rule's.
        if !top.join(".moai").is_dir() {
            return None;
        }
        let specs = top.join(".moai").join("specs");
        let branch = work_tree_branch(&top)?;
        // Both branch forms, with or without a repair suffix; a name that reads two ways is
        // settled by the SPEC folder of exactly one of the readings.
        match spec_branch::resolve(&branch, Some(&specs)) {
            Resolved::NotSpec => None,
            _ if resolved.starts_with(&specs) => None,
            Resolved::One(id) => {
                (!spec_names(&specs.join(&id).join("spec.md"), &id)).then_some(SPEC_FIRST)
            }
            Resolved::Ambiguous(_) => Some(SPEC_TWO_IDS),
        }
    })
}

const OUTSIDE_PROJECT: &str = "MoAI tool-preflight: a write outside the project is refused; add the folder to `allow` under [hooks.outside_project_writes] in ~/.moai/hook-config.toml, or in the older file ~/.moai/config while only that one exists, to permit it.";
const PRIMARY_CHECKOUT: &str = "MoAI tool-preflight: this primary checkout is shared with linked worktrees; switching, resetting, stashing, rebasing, merging or changing its branches is refused (use a worktree; add the exact command to `allow_commands` under [hooks.primary_checkout] in ~/.moai/hook-config.toml, or in the older file ~/.moai/config while only that one exists, to permit it).";
const PROTECTED_BRANCH_COMMIT: &str = "MoAI tool-preflight: this primary checkout is on a branch listed in `deny_commits_on` under [hooks.primary_checkout] in ~/.moai/hook-config.toml, or in the older file ~/.moai/config while only that one exists; a commit, revert or cherry-pick there is refused (commit in a worktree on its own branch).";

/// The folder holding the nearest `.git` (a folder or a file) at or above `dir`, resolved.
/// Found from the file system only: no git process.
fn work_tree_top(dir: &Path) -> Option<PathBuf> {
    let mut d = crate::hook_config::canonical(dir);
    loop {
        if std::fs::symlink_metadata(d.join(".git")).is_ok() {
            return Some(d);
        }
        if !d.pop() {
            return None;
        }
    }
}

/// B9 (opt-in, decision 6779829826): a file-writing tool's path must be inside the project
/// (the work tree holding the session's directory) or under an `allow` folder. Paths are
/// judged after symlinks and `..` are resolved, so a link or a `..` out of the project counts
/// as outside. Outside any git work tree only `allow` remains.
pub fn outside_project_guard(
    tool: &str,
    tool_input: &Value,
    cwd: &Path,
    rule: &crate::hook_config::OutsideRule,
) -> Option<&'static str> {
    let (paths, _) = write_targets(tool, tool_input)?;
    let project = work_tree_top(cwd);
    let outside = |p: &String| {
        let path = Path::new(p);
        let absolute = if path.is_absolute() {
            path.to_path_buf()
        } else {
            cwd.join(path)
        };
        let resolved = crate::hook_config::canonical(&absolute);
        let inside = project
            .as_ref()
            .is_some_and(|top| resolved.starts_with(top))
            || rule
                .allow
                .iter()
                .any(|a| resolved.starts_with(crate::hook_config::canonical(a)));
        !inside
    };
    paths.iter().any(outside).then_some(OUTSIDE_PROJECT)
}

/// Whether a git subcommand changes which commit or branch the work tree holds, or its
/// uncommitted state (B3): `switch`; `checkout` naming a branch or commit (not a path restore
/// after `--`, not a bare `checkout`); every `reset`; `stash` other than `list`/`show`;
/// every `rebase`; every `merge` (#2878 E2); a `git branch` that changes branches.
fn moves_the_checkout(sub: &crate::claim_verify::GitSub) -> bool {
    let rest = &sub.rest;
    match sub.verb.as_str() {
        "switch" | "rebase" | "reset" | "merge" => true,
        "checkout" => !rest.iter().any(|a| a == "--") && !rest.is_empty(),
        "stash" => !matches!(rest.first().map(String::as_str), Some("list" | "show")),
        "branch" => changes_branches(rest),
        _ => false,
    }
}

/// `git branch` arguments that create, delete, rename, copy, force or re-track a branch
/// (#2878 E2, the Go generation's branch guard). Listing forms — no arguments, `--list`,
/// `-a`, `-r`, `-v`, `--contains <c>`, `--merged <c>`, `--show-current` … — change nothing.
fn changes_branches(args: &[String]) -> bool {
    const CHANGING_LONG: &[&str] = &[
        "--delete",
        "--move",
        "--copy",
        "--force",
        "--edit-description",
        "--set-upstream-to",
        "--unset-upstream",
        "--track",
        "--no-track",
        "--create-reflog",
        "--recurse-submodules",
    ];
    // Listing options that take the next word as their value.
    const LIST_WITH_VALUE: &[&str] = &[
        "--contains",
        "--no-contains",
        "--merged",
        "--no-merged",
        "--points-at",
        "--format",
        "--sort",
        "--column",
    ];
    const LIST_ONLY: &[&str] = &[
        "-l",
        "--list",
        "-a",
        "--all",
        "-r",
        "--remotes",
        "-v",
        "-vv",
        "--verbose",
        "--show-current",
        "-i",
        "--ignore-case",
        "--no-column",
        "--color",
        "--no-color",
        "--abbrev",
        "--no-abbrev",
        "-q",
        "--quiet",
    ];
    let mut listing = false;
    let mut positional = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let flag = a.split('=').next().unwrap_or(a);
        if CHANGING_LONG.contains(&flag) || flag.starts_with("--set-upstream") {
            return true;
        }
        if LIST_WITH_VALUE.contains(&flag) {
            listing = true;
            if !a.contains('=') {
                it.next();
            }
            continue;
        }
        if LIST_ONLY.contains(&flag)
            || flag.starts_with("--color=")
            || flag.starts_with("--abbrev=")
        {
            if !matches!(flag, "-q" | "--quiet") {
                listing = true;
            }
            continue;
        }
        if let Some(cluster) = a
            .strip_prefix('-')
            .filter(|c| !c.starts_with('-') && !c.is_empty())
        {
            // A short-option cluster such as `-D`, `-df`, `-Mf`: any changing letter changes.
            if cluster.chars().any(|c| "dDmMcCfut".contains(c)) {
                return true;
            }
            if cluster.chars().any(|c| "lavr".contains(c)) {
                listing = true;
            }
            continue;
        }
        if a.starts_with("--") {
            continue;
        }
        positional = true;
    }
    // `git branch <name> [<start>]` creates a branch; with a listing flag the words are
    // patterns.
    positional && !listing
}

/// The branch a primary checkout's HEAD names (`ref: refs/heads/<b>` in `.git/HEAD`), read
/// from the file system; `None` when detached, missing or unreadable.
fn head_branch(top: &Path) -> Option<String> {
    let head = read_regular(&top.join(".git").join("HEAD"), GIT_SMALL_FILE_LIMIT)?;
    head.trim()
        .strip_prefix("ref: refs/heads/")
        .map(str::to_string)
}

/// Whether a git subcommand makes a new commit on the current branch (#2878 E2): `commit`,
/// `revert` and `cherry-pick` (their `--abort`/`--quit`/`--skip` end an operation without one).
fn makes_a_commit(sub: &crate::claim_verify::GitSub) -> bool {
    matches!(sub.verb.as_str(), "commit" | "revert" | "cherry-pick")
        && !sub
            .rest
            .iter()
            .any(|a| matches!(a.as_str(), "--abort" | "--quit" | "--skip"))
}

/// The directory a git subcommand runs in: `cwd`, changed by each `-C <dir>` before the verb.
fn git_dir_of(global: &[String], cwd: &Path) -> PathBuf {
    let mut dir = cwd.to_path_buf();
    let mut it = global.iter();
    while let Some(a) = it.next() {
        if a == "-C" {
            if let Some(d) = it.next() {
                dir = dir.join(d);
            }
        }
    }
    dir
}

/// A primary worktree (its `.git` is a folder) that has at least one linked worktree.
fn shared_primary(top: &Path) -> bool {
    let git = top.join(".git");
    std::fs::symlink_metadata(&git).is_ok_and(|m| m.is_dir())
        && std::fs::read_dir(git.join("worktrees"))
            .is_ok_and(|mut entries| entries.next().is_some())
}

/// B3 (opt-in, decision 6779829826): in a primary checkout listed in `repos` that has linked
/// worktrees, a git command that switches, resets, stashes, rebases, merges or changes its
/// branches is refused unless the whole command line is in `allow_commands`. In a listed
/// primary checkout whose HEAD is a `deny_commits_on` branch, a commit, revert or cherry-pick
/// is refused too, with or without linked worktrees (#2878 E2). File writes are out of scope.
pub fn primary_checkout_guard(
    command: &str,
    cwd: &Path,
    rule: &crate::hook_config::PrimaryRule,
) -> Option<&'static str> {
    if rule.allow_commands.iter().any(|c| c == command.trim()) {
        return None;
    }
    for (name, args) in crate::claim_verify::shell_commands(command) {
        if name != "git" {
            continue;
        }
        for sub in crate::claim_verify::git_subcommands(&args) {
            let moves = moves_the_checkout(&sub);
            let commits = makes_a_commit(&sub);
            if !moves && !commits {
                continue;
            }
            let Some(top) = work_tree_top(&git_dir_of(&sub.global, cwd)) else {
                continue;
            };
            if !rule.repos.contains(&top) {
                continue;
            }
            if moves && shared_primary(&top) {
                return Some(PRIMARY_CHECKOUT);
            }
            let primary = std::fs::symlink_metadata(top.join(".git")).is_ok_and(|m| m.is_dir());
            if commits
                && primary
                && head_branch(&top).is_some_and(|b| rule.deny_commits_on.contains(&b))
            {
                return Some(PROTECTED_BRANCH_COMMIT);
            }
        }
    }
    None
}

/// Author and committer emails this repository's tests use (#2878 E3). A commit under one of
/// them in a real checkout means a test's identity leaked into git config or the environment.
pub const TEST_IDENTITY_EMAILS: &[&str] = &[
    "t@example.invalid",
    "fixture@example.invalid",
    "test@example.invalid",
    "f@example.invalid",
    "bench@example.invalid",
    "t@example.com",
    "t@t",
];

/// The git verbs that write a commit with an author and a committer (#2878 E3).
const COMMITTING_VERBS: &[&str] = &[
    "commit",
    "merge",
    "cherry-pick",
    "revert",
    "rebase",
    "am",
    "commit-tree",
    "pull",
];

/// The email inside `Name <email>` (or a bare `email`), trimmed and lowercased.
fn email_of(ident: &str) -> Option<String> {
    let inner = match (ident.find('<'), ident.rfind('>')) {
        (Some(a), Some(b)) if a < b => &ident[a + 1..b],
        _ => ident,
    };
    let e = inner.trim().to_ascii_lowercase();
    e.contains('@').then_some(e)
}

/// `git var <name>` in `dir` with the inherited git environment scrubbed, so the probe reads
/// the identity the repository's configuration gives; `None` on any failure.
fn git_ident(dir: &Path, name: &str) -> Option<String> {
    let mut cmd = std::process::Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    let out = cmd
        .arg("-C")
        .arg(dir)
        .args(["var", name])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// #2878 E3 (opt-in, the Go generation's commit-identity guard): a git command that writes a
/// commit is refused when its author or committer email is a test address
/// ([`TEST_IDENTITY_EMAILS`]) or one in `deny_emails`. The email comes from the command itself
/// when it sets one (`--author`, `-c user.email=…`, `GIT_AUTHOR_EMAIL=`/`GIT_COMMITTER_EMAIL=`
/// before `git`), otherwise from `git var GIT_AUTHOR_IDENT`/`GIT_COMMITTER_IDENT` in the
/// folder the command runs in. Anything it cannot read lets the command through (fail-open,
/// like the Go guard); commands inside `sh -c` are not opened.
pub fn commit_identity_guard(
    command: &str,
    cwd: &Path,
    rule: &crate::hook_config::IdentityRule,
) -> Option<String> {
    let denied = |email: &str| {
        TEST_IDENTITY_EMAILS.contains(&email) || rule.deny_emails.iter().any(|d| d == email)
    };
    for (env, name, args) in crate::claim_verify::shell_commands_with_env(command) {
        if name != "git" {
            continue;
        }
        for sub in crate::claim_verify::git_subcommands(&args) {
            if !COMMITTING_VERBS.contains(&sub.verb.as_str()) {
                continue;
            }
            let from_env = |key: &str| {
                env.iter()
                    .find_map(|w| w.strip_prefix(&format!("{key}=")))
                    .and_then(email_of)
            };
            let mut user_email = None;
            let mut g = sub.global.iter();
            while let Some(a) = g.next() {
                let kv = if a == "-c" {
                    g.next().map(String::as_str)
                } else {
                    a.strip_prefix("-c")
                };
                // Config keys ignore case (`USER.EMAIL` is `user.email`); the value is kept.
                if let Some((key, v)) = kv.and_then(|kv| kv.split_once('=')) {
                    if key.eq_ignore_ascii_case("user.email") {
                        user_email = email_of(v);
                    }
                }
            }
            let mut author_flag = None;
            let mut r = sub.rest.iter();
            while let Some(a) = r.next() {
                if a == "--author" {
                    author_flag = r.next().and_then(|v| email_of(v));
                } else if let Some(v) = a.strip_prefix("--author=") {
                    author_flag = email_of(v);
                }
            }
            let dir = git_dir_of(&sub.global, cwd);
            let author = author_flag
                .or_else(|| from_env("GIT_AUTHOR_EMAIL"))
                .or_else(|| user_email.clone())
                .or_else(|| git_ident(&dir, "GIT_AUTHOR_IDENT").and_then(|i| email_of(&i)));
            let committer = from_env("GIT_COMMITTER_EMAIL")
                .or_else(|| user_email.clone())
                .or_else(|| git_ident(&dir, "GIT_COMMITTER_IDENT").and_then(|i| email_of(&i)));
            for (role, email) in [("author", author), ("committer", committer)] {
                if let Some(e) = email.filter(|e| denied(e)) {
                    return Some(format!(
                        "MoAI tool-preflight: the {role} identity <{e}> is a test address; the commit is refused. Fix the identity git would use (git config user.email, or GIT_AUTHOR_EMAIL/GIT_COMMITTER_EMAIL) — a test's identity has leaked into this checkout ([hooks.commit_identity] in ~/.moai/hook-config.toml, or in the older file ~/.moai/config while only that one exists)."
                    ));
                }
            }
        }
    }
    None
}

/// The one sentence of the reports refusal (SPEC-20261126-reports-staged-guard).
const REPORTS_COMMIT: &str = "MoAI tool-preflight: a commit that adds or changes a file under a state folder's reports/ is refused; keep reports in ~/.moai/reports/<project>/ and unstage the file in its own command: `git restore --staged -- <path>` (before the first commit `git rm --cached -- <path>`).";

/// Staged changes other than deletions, as root-relative names. A rename reads as a deletion
/// and an addition, and `diff.relative` changes nothing. No external diff or text conversion
/// runs, and a submodule's work tree is not read (git would run git there, under the
/// submodule's own configuration).
const STAGED_CHANGES: &[&str] = &[
    "diff",
    "--cached",
    "--name-only",
    "-z",
    "--no-renames",
    "--no-relative",
    "--diff-filter=d",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=dirty",
];
/// The work tree query: `<XY> <root-relative path>` entries of tracked files, read by
/// [`changed_in_work_tree`]. `status` compares the content of a file whose times changed, so a
/// change of time alone is not listed (a binary file's either), and under `--no-optional-locks`
/// it keeps that comparison in memory: the index is not rewritten, as `git diff` rewrites it.
/// It compares file content: run it only through [`lists_a_changed_report`].
const WORKTREE_CHANGES: &[&str] = &[
    "status",
    "--porcelain",
    "-z",
    "--untracked-files=no",
    "--no-renames",
    "--ignore-submodules=dirty",
];

/// Whether the staged content of the queried paths differs from a commit's content, the
/// commit named in the query before the `--` ([`merge_brings_only_the_staged_content`]): any
/// listed entry is a difference — an added, changed or deleted path alike, so no
/// `--diff-filter` cuts a staged deletion the way [`STAGED_CHANGES`] does. Literal
/// pathspecs: the queried names are git's own root-relative query output, compared under
/// their exact bytes, with no glob and no pathspec magic.
const HEAD_VS_STAGED: &[&str] = &[
    "--literal-pathspecs",
    "diff",
    "--cached",
    "--name-only",
    "-z",
    "--no-renames",
    "--no-relative",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=dirty",
];

/// The options of every git call of the reports refusal, against the settings that would let a
/// repository's configuration run a program while git answers.
const QUERY_SETTINGS: &[&str] = &[
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.untrackedCache=false",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "protocol.allow=never",
];

/// The shells whose here-document is a script they run.
const HEREDOC_SHELLS: &[&str] = &["bash", "dash", "ksh", "sh", "zsh"];

/// A here-document opened on the line being read.
struct HereDoc {
    delimiter: String,
    cut_tabs: bool,
    /// Part of the delimiter is quoted, so the shell expands nothing in the body.
    quoted: bool,
    /// Where `<<` starts and where the delimiter ends, in the text written out.
    at: usize,
    after: usize,
}

/// One reading of a command line, by [`without_unrun_text`].
struct Prepared {
    /// The line.
    line: String,
    /// What runs beside the line: copies of its substitutions inside double quotes, and the
    /// scripts [`Prepared::take_in`] adds.
    beside: Vec<String>,
    /// Text that may hide a command from the word splitter.
    doubtful: String,
    /// Where each unquoted `$(…)`, `<(…)` or `>(…)` stands in `line`, from its first character
    /// to the one after its `)`.
    unquoted: Vec<(usize, usize)>,
    /// Where each double-quoted word that holds a `$(…)` stands in `line`, from its opening quote
    /// to the one after its closing quote, with the quotes inside the substitution matched, and
    /// each ANSI-C word (`$'…'`), with its quote ended by the first `'` no backslash takes.
    quoted: Vec<(usize, usize)>,
}

/// One open `$(` of [`without_unrun_text`]: the quote around it, the parenthesis depth outside
/// it, where its text starts in the output, and the double-quoted word it stands in.
type OpenSubstitution = (Option<char>, usize, usize, Option<(usize, bool)>);

impl Prepared {
    fn pieces(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.line).chain(&self.beside)
    }

    fn take_in(&mut self, other: Prepared) {
        self.beside.push(other.line);
        self.beside.extend(other.beside);
        self.doubtful.push_str(&other.doubtful);
    }
}

/// `command` prepared for the word splitter, in one of two readings. Both join
/// backslash-newline continuations, and the redirections written with `&` or `|` (`2>&1`, `&>`,
/// `>|`) lose that character, so the splitter does not cut a command there. Quotes are followed
/// across lines, into and out of a `$(…)` inside double quotes. A here-document with no closing
/// line is left as it is.
///
/// The shell runs a `$(…)` or backtick substitution inside double quotes: a copy of each,
/// prepared the same way, goes beside the line. The line itself keeps it as written, so the
/// words of the outer command are read as before.
///
/// - `keep` false: without what a shell does not usually run as words, comments and the bodies
///   of here-documents (a body fed to a shell is read on as commands, its comments removed too).
/// - `keep` true: for text the shell may run all the same. A `#` starts no comment, and every
///   body is read on as commands, except one that is certainly a commit message: the only
///   here-document of its line, with a quoted delimiter that ends the line, after a command
///   [`takes_the_message`] accepts, and with no body kept before it.
///
/// The doubtful text holds each comment this call removes, and every here-document body of a
/// line it reads, whatever the delimiter, unless the body is certainly that commit message.
// With `ansi` an ANSI-C word (`$'…'`) is read as one word and its span goes to `quoted`; without
// it the text is read as a plain quote scanner reads it.
// @cc:careful this prepares the text for the reports refusal only; the word splitting stays
// with `claim_verify::shell_commands`, and the other guards read the command as it came. Neither
// reading is a shell: the first removes text on a guess, so a caller refuses when either does.
fn without_unrun_text(command: &str, keep: bool, ansi: bool) -> Prepared {
    let chars: Vec<char> = command.chars().collect();
    let mut out = String::with_capacity(command.len());
    let mut beside = Vec::new();
    let mut quote: Option<char> = None;
    // One entry per open `$(`: the quote around it, the parenthesis depth outside it, where its
    // text starts in `out`, and the double-quoted word it stands in ([`word_in_quotes`]).
    let mut substitutions: Vec<OpenSubstitution> = Vec::new();
    // The double-quoted word of the current level: where its opening quote is in `out`, and
    // whether a `$(…)` stands in it.
    let mut word_in_quotes: Option<(usize, bool)> = None;
    let mut quoted_words = Vec::new();
    let mut depth = 0usize;
    // The here-documents opened on this line.
    let mut pending: Vec<HereDoc> = Vec::new();
    // A body was read on as commands: no later one is certainly a message.
    let mut kept_body = false;
    let mut doubtful = String::new();
    // Where the bodies already in `doubtful` end, so no body text goes in twice.
    let mut covered = 0;
    // Where the last backtick pair copied into `beside` ends.
    let mut copied = 0;
    let mut unquoted = Vec::new();
    let mut line_start = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if quote == Some('\'') {
            out.push(c);
            if c == '\'' {
                quote = None;
            }
            i += 1;
            continue;
        }
        let bare = quote.is_none();
        match c {
            '\\' => {
                if next != Some('\n') {
                    out.push(c);
                    out.extend(next);
                }
                i += 2;
                continue;
            }
            // An ANSI-C word `$'…'`, in which `\'` does not end the quote. The line keeps it as
            // written, and a reading with the word standing as `_` is made from its span.
            // Not the second half of `$$` (the process id, then a plain quote), and not inside a
            // `${…}` that is still open; `ansi` is false for the reading without ANSI-C words.
            '$' if ansi
                && bare
                && next == Some('\'')
                && dollars_before_are_paired(&chars, i)
                && !inside_open_expansion(&out)
                && ansi_c_end(&chars, i + 2).is_some() =>
            {
                let end = ansi_c_end(&chars, i + 2).unwrap_or(i + 1);
                let start = out.len();
                out.extend(&chars[i..=end]);
                quoted_words.push((start, out.len()));
                i = end + 1;
                continue;
            }
            '\'' if bare => quote = Some('\''),
            '"' => {
                if bare {
                    quote = Some('"');
                    word_in_quotes = Some((out.len(), false));
                } else {
                    quote = None;
                    if let Some((start, true)) = word_in_quotes.take() {
                        // The closing quote is written below.
                        quoted_words.push((start, out.len() + 1));
                    }
                }
            }
            '$' if next == Some('(') => {
                if let Some(word) = word_in_quotes.as_mut() {
                    word.1 = true;
                }
                out.push_str("$(");
                substitutions.push((quote, depth, out.len(), word_in_quotes.take()));
                quote = None;
                depth = 0;
                i += 2;
                continue;
            }
            // The line keeps the backticks and what they hold; a copy goes beside it.
            '`' if quote == Some('"') && i >= copied => {
                if let Some(end) = closing_backtick(&chars, i + 1) {
                    let inner =
                        without_unrun_text(&backtick_script(&chars[i + 1..end]), keep, ansi);
                    beside.push(inner.line);
                    beside.extend(inner.beside);
                    doubtful.push_str(&inner.doubtful);
                    copied = end + 1;
                }
            }
            '(' if bare => depth += 1,
            ')' if bare => {
                if depth > 0 {
                    depth -= 1;
                } else if let Some((around, outer, start, word)) = substitutions.pop() {
                    quote = around;
                    depth = outer;
                    word_in_quotes = word;
                    if around == Some('"') {
                        beside.push(out[start..].to_string());
                    } else {
                        // Both openers are two bytes, and the `)` is written below.
                        unquoted.push((start - 2, out.len() + 1));
                    }
                }
            }
            // A process substitution, read like `$(…)` up to its `)`.
            '<' | '>' if bare && next == Some('(') => {
                out.push(c);
                out.push('(');
                substitutions.push((quote, depth, out.len(), word_in_quotes.take()));
                depth = 0;
                i += 2;
                continue;
            }
            '#' if bare
                && !keep
                && out
                    .chars()
                    .next_back()
                    .is_none_or(|p| p.is_whitespace() || ";&|()".contains(p)) =>
            {
                doubtful.push('\n');
                while i < chars.len() && chars[i] != '\n' {
                    doubtful.push(chars[i]);
                    i += 1;
                }
                continue;
            }
            '>' | '<' if bare && (next == Some('&') || (c == '>' && next == Some('|'))) => {
                out.push(c);
                i += 2;
                continue;
            }
            '&' if bare && next == Some('>') => {
                i += 1;
                continue;
            }
            '<' if bare && next == Some('<') => {
                // `<<<` is a here-string: its word is on this line.
                if chars.get(i + 2) == Some(&'<') {
                    out.push_str("<<<");
                    i += 3;
                    continue;
                }
                let mut j = i + 2;
                let cut_tabs = chars.get(j) == Some(&'-');
                j += usize::from(cut_tabs);
                while matches!(chars.get(j), Some(' ' | '\t')) {
                    j += 1;
                }
                let mut delimiter = String::new();
                let mut quoted = false;
                while let Some(&d) = chars.get(j) {
                    if d.is_whitespace() || ";&|()<>".contains(d) {
                        break;
                    }
                    if matches!(d, '\'' | '"' | '\\') {
                        quoted = true;
                    } else {
                        delimiter.push(d);
                    }
                    j += 1;
                }
                let at = out.len();
                out.extend(&chars[i..j]);
                if !delimiter.is_empty() {
                    pending.push(HereDoc {
                        delimiter,
                        cut_tabs,
                        quoted,
                        at,
                        after: out.len(),
                    });
                }
                i = j;
                continue;
            }
            '\n' if bare => {
                let runs_body = crate::claim_verify::shell_commands(&out[line_start..])
                    .iter()
                    .any(|(name, _)| HEREDOC_SHELLS.contains(&name.as_str()));
                let message = !kept_body
                    && matches!(pending.as_slice(), [doc] if doc.quoted
                        && out[doc.after..].trim().is_empty()
                        && takes_the_message(&out[line_start..doc.at]));
                out.push('\n');
                i += 1;
                if !message {
                    let mut start = i;
                    for doc in &pending {
                        let end = heredoc_end(&chars, start, &doc.delimiter, doc.cut_tabs)
                            .unwrap_or(chars.len());
                        if end > covered {
                            doubtful.push('\n');
                            doubtful.extend(&chars[start.max(covered)..end]);
                            covered = end;
                        }
                        start = end;
                    }
                }
                for doc in pending.drain(..) {
                    let leaves_out = if keep { message } else { !runs_body };
                    let end = heredoc_end(&chars, i, &doc.delimiter, doc.cut_tabs);
                    let Some(end) = end.filter(|_| leaves_out) else {
                        kept_body = true;
                        break;
                    };
                    i = end;
                }
                line_start = out.len();
                continue;
            }
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    Prepared {
        line: out,
        beside,
        doubtful,
        unquoted,
        quoted: quoted_words,
    }
}

/// `text` read so that the words around a substitution stay in one command, which the word
/// splitter would cut at the parentheses of an unquoted one and at the inner quotes of a
/// double-quoted one: the text with each outermost unquoted substitution, each double-quoted
/// word that holds one, and each ANSI-C word (`$'\''` ends early for the splitter), standing as
/// the word `_`. Before and after it come the texts that each
/// unquoted substitution holds, with those inside them standing the same way. What a quoted word
/// holds is judged beside the line already ([`without_unrun_text`]).
fn substitutions_as_words(text: &str, ansi: bool) -> Vec<String> {
    let Prepared {
        line,
        unquoted,
        quoted,
        ..
    } = without_unrun_text(text, true, ansi);
    let mut spans: Vec<(usize, usize)> = unquoted.iter().chain(&quoted).copied().collect();
    spans.sort_unstable();
    let words = |from: usize, to: usize| {
        let mut out = String::new();
        let mut at = from;
        for &(start, end) in &spans {
            if start >= at && end <= to {
                out.push_str(&line[at..start]);
                out.push('_');
                at = end;
            }
        }
        out.push_str(&line[at..to]);
        out
    };
    let held: Vec<String> = unquoted
        .iter()
        .map(|&(start, end)| words(start + 2, end - 1))
        .collect();
    let whole = words(0, line.len());
    held.iter()
        .cloned()
        .chain([whole])
        .chain(held.iter().cloned())
        .collect()
}

/// Whether the `$` at `at` is not the second half of a pair of dollars (`$$`, the process id):
/// the unescaped `$` just before it, paired from the left, leave none over. A `$` that a
/// backslash takes is a plain character and ends the run.
fn dollars_before_are_paired(chars: &[char], at: usize) -> bool {
    let mut run = 0;
    let mut k = at;
    while k > 0 && chars[k - 1] == '$' {
        let slashes = chars[..k - 1]
            .iter()
            .rev()
            .take_while(|&&c| c == '\\')
            .count();
        if slashes % 2 == 1 {
            break;
        }
        run += 1;
        k -= 1;
    }
    run % 2 == 0
}

/// Whether the text read so far ends inside a `${…}` that is still open.
fn inside_open_expansion(out: &str) -> bool {
    out.rfind("${")
        .is_some_and(|open| out.rfind('}').is_none_or(|close| close < open))
}

/// The index of the quote that closes an ANSI-C word (`$'…'`) whose text starts at `from`: the
/// first one no backslash takes.
fn ansi_c_end(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '\'' => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// The index of the backtick that closes a substitution whose text starts at `from`: the first
/// one no backslash takes.
fn closing_backtick(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '`' => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// The command inside backticks that stand in double quotes, without the backslashes the shell
/// removes there: those before `$`, a backtick, `\` and `"`.
fn backtick_script(chars: &[char]) -> String {
    let mut script = String::with_capacity(chars.len());
    let mut chars = chars.iter().copied().peekable();
    while let Some(c) = chars.next() {
        let taken = if c == '\\' {
            chars.next_if(|&next| "$`\\\"".contains(next))
        } else {
            None
        };
        script.push(taken.unwrap_or(c));
    }
    script
}

/// `text` without its line continuations, quote marks and backslashes, so that `g''it` and
/// `c\ommit` read as the shell reads them.
fn without_quote_marks(text: &str) -> String {
    text.replace("\\\n", "").replace(['\'', '"', '\\'], "")
}

/// Whether `text` names both `git` and `commit` ([`without_quote_marks`]).
fn names_a_commit(text: &str) -> bool {
    let plain = without_quote_marks(text);
    plain.contains("git") && plain.contains("commit")
}

/// Whether a word of `command` asks `git add` for ignored files ([`is_force_flag`]), in either
/// of two readings of it. In one a word also ends at the characters of the shell's expansions,
/// so `$'-f'` and `${F:--f}` leave the flag a word of its own. In the other those characters are
/// taken out of the word, so `-A${x}f` stays one cluster. A word that holds both `$` and `-f`
/// counts as well, so `$F-f` and `${F:+-f}` do. The value of a variable is not read.
fn asks_for_force(command: &str) -> bool {
    const EXPANSION: &str = "${}[]:=,#";
    let ends = |c: char| c.is_whitespace() || ";&|()<>`".contains(c);
    let expands = |c: char| EXPANSION.contains(c);
    let plain = without_quote_marks(command);
    plain
        .split(|c: char| ends(c) || expands(c))
        .any(is_force_flag)
        || plain.split(ends).any(|word| {
            word.contains('$') && word.contains("-f") || is_force_flag(&word.replace(expands, ""))
        })
}

/// A cluster of short options that holds `f`, or `--force` cut as short as `--f`.
fn is_force_flag(word: &str) -> bool {
    match word.strip_prefix('-') {
        // Shorter than `names_long` takes: a doubtful word counts here.
        Some(rest) if rest.starts_with('-') => {
            word.len() >= "--f".len() && "--force".starts_with(word)
        }
        Some(letters) => letters.contains('f'),
        None => false,
    }
}

/// Whether `head`, the text of a line before its `<<`, is certainly one `git … commit` command
/// that takes its message from the here-document: with `-F -` (`-F-`, `--file=-`, `--file -`),
/// or as `-m "$(cat ` (`--message`, `--message=`, a cluster of short options ending in `m`).
fn takes_the_message(head: &str) -> bool {
    let head = head.trim();
    let (command, substituted) = match head.strip_suffix("\"$(cat") {
        Some(command) => (command, true),
        None => (head, false),
    };
    // One command that starts with `git`: no second command, expansion, redirection or `#`.
    if command.contains([';', '&', '|', '(', ')', '<', '>', '`', '$', '#', '\n'])
        || command.split_whitespace().next() != Some("git")
    {
        return false;
    }
    let commands = crate::claim_verify::shell_commands(command);
    let [(_, args)] = commands.as_slice() else {
        return false;
    };
    let subcommands = crate::claim_verify::git_subcommands(args);
    let [commit] = subcommands.as_slice() else {
        return false;
    };
    if commit.verb != "commit" {
        return false;
    }
    let rest = &commit.rest;
    if substituted {
        // The substitution is the value of the message option: the last argument.
        command.ends_with("--message=")
            || command.ends_with(char::is_whitespace)
                && rest.last().is_some_and(|a| {
                    a == "--message"
                        || a.starts_with('-') && !a.starts_with("--") && a.ends_with('m')
                })
    } else {
        rest.iter().any(|a| a == "-F-" || a == "--file=-")
            || rest
                .windows(2)
                .any(|w| (w[0] == "-F" || w[0] == "--file") && w[1] == "-")
    }
}

/// Whether `text` ends inside a quote, by the quoting rules of `claim_verify::shell_segments`:
/// the commands from that quote on cannot be told apart.
fn ends_in_open_quote(text: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(open) if c == open => quote = None,
            Some('\'') => {}
            // A backslash takes the next character, outside quotes and inside double quotes.
            _ if c == '\\' => {
                chars.next();
            }
            None if c == '\'' || c == '"' => quote = Some(c),
            _ => {}
        }
    }
    quote.is_some()
}

/// The index after the line that closes the here-document starting at `from`, if one does.
fn heredoc_end(chars: &[char], from: usize, delimiter: &str, cut_tabs: bool) -> Option<usize> {
    let mut start = from;
    while start < chars.len() {
        let end = chars[start..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(chars.len(), |n| start + n);
        let line = chars[start..end]
            .iter()
            .skip_while(|&&c| cut_tabs && c == '\t');
        if line.copied().eq(delimiter.chars()) {
            return Some((end + 1).min(chars.len()));
        }
        start = end + 1;
    }
    None
}

/// The most readings of git arguments that the reports refusal judges for one command line: each
/// add or commit on it has its own reading first, then one cut at each `#` word
/// ([`read_git_args`]). Every reading costs about three git runs, and a line of 600 `#` words
/// made the refusal run for minutes.
const MAX_READINGS: usize = 16;

/// How many readings of one command line are left to judge ([`MAX_READINGS`]), and whether a
/// reading was left out for want of them.
struct ReadingBudget {
    left: std::cell::Cell<usize>,
    cut_off: std::cell::Cell<bool>,
}

impl ReadingBudget {
    fn new() -> Self {
        Self {
            left: std::cell::Cell::new(MAX_READINGS),
            cut_off: std::cell::Cell::new(false),
        }
    }

    /// Takes one reading from the budget; `false`, and the budget is cut off, when none is left.
    fn take(&self) -> bool {
        match self.left.get() {
            0 => {
                self.cut_off.set(true);
                false
            }
            n => {
                self.left.set(n - 1);
                true
            }
        }
    }

    fn is_cut_off(&self) -> bool {
        self.cut_off.get()
    }
}

/// Whether any of the `readings`, judged in order while the budget lasts, holds a report.
fn any_reading_holds_a_report(
    readings: &[GitArgs],
    budget: &ReadingBudget,
    holds: impl Fn(&GitArgs) -> bool,
) -> bool {
    for args in readings {
        if !budget.take() {
            return false;
        }
        if holds(args) {
            return true;
        }
    }
    false
}

/// What the arguments of one git subcommand say to the reports refusal.
#[derive(Clone, Default)]
struct GitArgs {
    letters: Vec<char>,
    long: Vec<String>,
    paths: Vec<String>,
}

/// Reads a git subcommand's arguments into short option letters, long options and path words.
/// The value of an option (`values`, `long_values`; a letter in `attached` only takes the rest
/// of its cluster) is none of them, and neither is a shell redirection or its target.
///
/// The first answer is the list read to its end. A path word that starts with `#`, before or
/// after `--`, may be a quoted file name or, in a script handed to a shell, the start of a
/// comment, so each such word adds an answer: the list cut at it. A caller refuses if any
/// answer does.
fn read_git_args(
    args: &[String],
    values: &[char],
    attached: &[char],
    long_values: &[&str],
) -> Vec<GitArgs> {
    const REDIRECTS: [char; 2] = ['<', '>'];
    // Whether the redirection that starts `text` names its target in the next word.
    let wants_target = |text: &str| {
        let target = text.trim_start_matches(REDIRECTS);
        target.is_empty() || (target == "-" && text.starts_with("<<"))
    };
    let mut read = GitArgs::default();
    let mut cuts = Vec::new();
    let mut skip_next = false;
    let mut only_paths = false;
    for arg in args {
        if std::mem::take(&mut skip_next) {
            continue;
        }
        let operator = arg.trim_start_matches(|c: char| c.is_ascii_digit());
        if operator.starts_with(REDIRECTS) {
            skip_next = wants_target(operator);
            continue;
        }
        if !only_paths && arg.len() > 1 && arg.starts_with('-') && !arg.starts_with("--") {
            for (k, c) in arg[1..].char_indices() {
                if REDIRECTS.contains(&c) {
                    skip_next = wants_target(&arg[1 + k..]);
                    break;
                }
                read.letters.push(c);
                if attached.contains(&c) {
                    break;
                }
                if values.contains(&c) {
                    skip_next = k + c.len_utf8() == arg.len() - 1;
                    break;
                }
            }
            continue;
        }
        if !only_paths && arg.starts_with("--") && arg.contains('=') {
            read.long.push(arg.clone());
            continue;
        }
        // A redirection written onto the word (`path>log`) ends the word.
        let word = match arg.find(REDIRECTS) {
            Some(at) => {
                skip_next = wants_target(&arg[at..]);
                &arg[..at]
            }
            None => arg.as_str(),
        };
        if word.is_empty() {
            continue;
        }
        if !only_paths && word == "--" {
            only_paths = true;
        } else if !only_paths && word.starts_with("--") {
            // As git accepts a prefix of a long option (see `skips_hooks`).
            if word.len() >= 3 && long_values.iter().any(|o| o.starts_with(word)) {
                skip_next = true;
            }
            read.long.push(word.to_string());
        } else {
            if word.starts_with('#') {
                cuts.push(read.clone());
            }
            read.paths.push(word.to_string());
        }
    }
    std::iter::once(read).chain(cuts).collect()
}

/// Whether `arg` is the long option `option` or an abbreviation of at least five characters.
fn names_long(arg: &str, option: &str) -> bool {
    arg.len() >= 5 && option.starts_with(arg)
}

/// [`names_long`] for an option that widens what a command takes, which also counts an
/// abbreviation of three characters (`--f`): git accepts any prefix that no other option shares
/// (`git add -h` of git 2.54.0 lists `--force`, `--all`, `--update` and `--no-ignore-removal`),
/// and a prefix that names two options is an error git stops at, so counting it only refuses a
/// line that would not run. A dry run is never counted so: it would let a real add through.
fn names_widening(arg: &str, option: &str) -> bool {
    arg.len() >= 3 && option.starts_with(arg)
}

/// Whether a root-relative path lies below the `reports` folder of a root state folder, the
/// two folder names compared without regard to ASCII case.
fn is_report_path(path: &[u8]) -> bool {
    use crate::state_root::{EARLIER_PROJECT_DIR, MOAI_DIR};
    let mut parts = path.split(|b| *b == b'/');
    let (Some(state), Some(folder), Some(below)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    [MOAI_DIR, EARLIER_PROJECT_DIR]
        .iter()
        .any(|name| state.eq_ignore_ascii_case(name.as_bytes()))
        && folder.eq_ignore_ascii_case(b"reports")
        && !below.is_empty()
}

/// One git call of the reports refusal in `dir`: [`QUERY_SETTINGS`], no lazy fetch and no
/// transport, and the `overrides` above every configuration file.
// @cc:careful these calls run before the user is asked, in a folder the command names: every
// query of the refusal goes through here and writes nothing (`git diff` of a work tree rewrites
// the index), and one that compares work tree content also needs `content_overrides`.
fn reports_git(
    dir: &Path,
    args: &[&str],
    overrides: &[(String, &str)],
) -> Option<std::process::Output> {
    let mut cmd = std::process::Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    // Set after the scrub, which removes the numbered pairs. A pair carries a name that holds
    // `=`, which `-c` would split.
    cmd.env("GIT_CONFIG_COUNT", overrides.len().to_string());
    for (n, (key, value)) in overrides.iter().enumerate() {
        cmd.env(format!("GIT_CONFIG_KEY_{n}"), key)
            .env(format!("GIT_CONFIG_VALUE_{n}"), value);
    }
    cmd.env("GIT_NO_LAZY_FETCH", "1")
        // Set and empty: no transport, whatever `protocol.<name>.allow` says.
        .env("GIT_ALLOW_PROTOCOL", "")
        .arg("-C")
        .arg(dir)
        .args(QUERY_SETTINGS)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
}

/// The overrides under which a work tree query runs no filter and no hook that the
/// configuration read in `dir` names: each filter driver loses `clean` and `process` and is not
/// required, and each configured hook is disabled. The query writes no index, which is what
/// would run `post-index-change`; a git that wrote it all the same would find the hooks off,
/// those named by `hook.<name>.command` too, which `core.hooksPath` does not reach. `None` when
/// the names cannot be read.
fn content_overrides(dir: &Path) -> Option<Vec<(String, &'static str)>> {
    let query = [
        "config",
        "-z",
        "--name-only",
        "--get-regexp",
        r"^(filter|hook)\.",
    ];
    let out = reports_git(dir, &query, &[])?;
    // Exit 1: no setting has such a name.
    if !matches!(out.status.code(), Some(0 | 1)) {
        return None;
    }
    let mut named = std::collections::BTreeSet::new();
    for key in std::str::from_utf8(&out.stdout).ok()?.split('\0') {
        // `<section>.<name>.<variable>`; the name may hold dots.
        if let Some((section, rest)) = key.split_once('.') {
            if let Some((name, _)) = rest.rsplit_once('.') {
                named.insert((section, name));
            }
        }
    }
    let mut overrides = Vec::new();
    for (section, name) in named {
        let off: &[(&str, &str)] = if section == "filter" {
            &[("clean", ""), ("process", ""), ("required", "false")]
        } else {
            &[("enabled", "false")]
        };
        for &(variable, value) in off {
            overrides.push((format!("{section}.{name}.{variable}"), value));
        }
    }
    Some(overrides)
}

/// What the git `query`, limited to `paths` as seen from `dir`, prints; `None` when git cannot
/// answer it.
fn query_output(
    dir: &Path,
    query: &[&str],
    paths: &[String],
    overrides: &[(String, &str)],
) -> Option<Vec<u8>> {
    let mut args = query.to_vec();
    args.push("--");
    args.extend(paths.iter().map(String::as_str));
    let out = reports_git(dir, &args, overrides)?;
    out.status.success().then_some(out.stdout)
}

/// Whether the git `query`, which prints root-relative names and reads no work tree content,
/// lists a report. A query git cannot answer lists none.
fn lists_a_report(dir: &Path, query: &[&str], paths: &[String]) -> bool {
    query_output(dir, query, paths, &[])
        .is_some_and(|out| out.split(|b| *b == 0).any(is_report_path))
}

/// Whether [`WORKTREE_CHANGES`] lists a report. Without the names to override
/// ([`content_overrides`]) no content is compared and none is listed.
fn lists_a_changed_report(dir: &Path, paths: &[String]) -> bool {
    content_overrides(dir)
        .and_then(|overrides| query_output(dir, WORKTREE_CHANGES, paths, &overrides))
        .is_some_and(|out| {
            out.split(|b| *b == 0)
                .filter_map(changed_in_work_tree)
                .any(is_report_path)
        })
}

/// The path of a `status --porcelain -z` entry (`XY <path>`) whose work tree side holds a change
/// other than a deletion. An unmerged path deleted by the other side (`UD`) is still there.
fn changed_in_work_tree(entry: &[u8]) -> Option<&[u8]> {
    match entry {
        [_, b' ', ..] => None,
        [x, b'D', ..] if *x != b'U' => None,
        [_, _, b' ', path @ ..] => Some(path),
        _ => None,
    }
}

/// Whether a `git add` with these arguments would stage an existing report, in any reading of
/// them ([`read_git_args`]).
fn add_stages_a_report(dir: &Path, rest: &[String], budget: &ReadingBudget) -> bool {
    // Only the words of this add are asked.
    let expanded = rest.iter().any(|word| is_forcing_expansion(word));
    let readings = read_git_args(rest, &[], &[], &["--pathspec-from-file", "--chmod"]);
    any_reading_holds_a_report(&readings, budget, |args| {
        added_reading_holds_a_report(dir, args, expanded)
    })
}

/// Whether `word` holds an expansion that asks `git add` for ignored files
/// ([`asks_for_force`]).
fn is_forcing_expansion(word: &str) -> bool {
    word.contains('$') && asks_for_force(word)
}

/// [`add_stages_a_report`] for one reading of the arguments; `expanded` says that one of them
/// is a forcing expansion ([`is_forcing_expansion`]).
fn added_reading_holds_a_report(dir: &Path, args: &GitArgs, expanded: bool) -> bool {
    let has = |letter: char, option: &str| {
        args.letters.contains(&letter) || args.long.iter().any(|a| names_widening(a, option))
    };
    if args.letters.contains(&'n') || args.long.iter().any(|a| names_long(a, "--dry-run")) {
        return false;
    }
    let update = has('u', "--update");
    let force = expanded || has('f', "--force");
    let every = has('A', "--all") || has('A', "--no-ignore-removal");
    let mut paths = args.paths.clone();
    // No path word, or none but what may be the force option itself.
    if paths.iter().all(|path| is_forcing_expansion(path)) {
        if every || update {
            // The whole work tree, from whatever folder the line runs in.
            paths.push(":/".to_string());
        } else if paths.is_empty() {
            return false;
        }
    }
    if lists_a_changed_report(dir, &paths) {
        return true;
    }
    if update {
        return false;
    }
    let mut untracked = vec!["ls-files", "-z", "--others", "--full-name"];
    if !force {
        untracked.push("--exclude-standard");
    }
    lists_a_report(dir, &untracked, &paths)
}

/// Whether a `git commit` with these arguments would take an added or changed report, in any
/// reading of them ([`read_git_args`]).
fn commit_takes_a_report(dir: &Path, rest: &[String], budget: &ReadingBudget) -> bool {
    let readings = read_git_args(
        rest,
        COMMIT_VALUE_OPTS,
        COMMIT_ATTACHED_OPTS,
        COMMIT_LONG_VALUE_OPTS,
    );
    any_reading_holds_a_report(&readings, budget, |args| {
        committed_reading_takes_a_report(dir, args)
    })
}

/// [`commit_takes_a_report`] for one reading of the arguments.
fn committed_reading_takes_a_report(dir: &Path, args: &GitArgs) -> bool {
    // `--allow-empty` is not a prefix of `--all`, so only a cut of `--all` itself counts.
    let all = args.letters.contains(&'a') || args.long.iter().any(|a| names_widening(a, "--all"));
    let include =
        args.letters.contains(&'i') || args.long.iter().any(|a| names_widening(a, "--include"));
    let paths = args.paths.as_slice();
    let staged = |paths: &[String]| lists_a_report(dir, STAGED_CHANGES, paths);
    let worktree = |paths: &[String]| lists_a_changed_report(dir, paths);
    if all {
        staged(&[]) || worktree(&[])
    } else if include {
        staged(&[]) || (!paths.is_empty() && worktree(paths))
    } else if paths.is_empty() {
        staged(&[])
    } else {
        staged(paths) || worktree(paths)
    }
}

/// SPEC-20261126-reports-staged-guard: why a Bash command line is refused when a `git commit`
/// on it would take an added or changed file under the `reports` folder of a root state folder,
/// read before the line runs, or when an earlier `git add` or `git stage` on the line would
/// stage one. Each git command is judged in the folder its `-C` options name. Deletions pass,
/// and a folder or query git cannot answer for adds no refusal. The engine's `capabilities`
/// names the forms that are not read.
///
/// The line is read twice ([`without_unrun_text`]: unrun text left out, and kept). In each
/// reading, what runs beside the line (substitutions inside double quotes, and the scripts the
/// line hands to a shell or `eval`, prepared the same way) is read before it and after it, so an
/// add on either side is seen. Each reading is judged as written and with its shell structure
/// opened ([`open_shell_structure`]): the opened one finds a command behind `then` or inside
/// backticks, the written one keeps the options after a structure word used as an argument. Both
/// are judged again with each unquoted substitution standing as one word
/// ([`substitutions_as_words`]), so the words after it stay with their command. One refusing
/// reading refuses; equal readings are judged once. At most [`MAX_READINGS`] readings of git
/// arguments are judged for the line; when one is left out and the line names a commit, the
/// session folder is judged as broadly as for the hidden commit below, and forced (`-fA`).
///
/// The preparation also runs without reading `$'…'` as one word, and the readings of both are
/// judged, so a `$` the ANSI-C reading takes wrongly leaves the other reading right.
///
/// A line may also hide a commit from both readings: the doubtful text of either names one
/// ([`names_a_commit`]), or a text of the kept reading ends inside an open quote and names one.
/// Then the session folder is judged as broadly as the guard reads
/// ([`a_hidden_commit_takes_a_report`]).
pub fn reports_commit_guard(command: &str, cwd: &Path) -> Option<&'static str> {
    let mut readings: Vec<Vec<String>> = Vec::new();
    let mut hidden = false;
    // The line is prepared with an ANSI-C word read as one (`$'…'`), and again without that, as
    // a scanner that is wrong about `$` would read it: the readings of both are judged, and the
    // text that hides a commit is taken from the first.
    for ansi in [true, false] {
        let mut parts = [false, true].map(|keep| without_unrun_text(command, keep, ansi));
        let scripts = handed_scripts(&parts);
        for (part, keep) in parts.iter_mut().zip([false, true]) {
            for script in &scripts {
                part.take_in(without_unrun_text(script, keep, ansi));
            }
        }
        for part in &parts {
            let texts: Vec<&String> = part.beside.iter().chain(part.pieces()).collect();
            let written: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
            let opened: Vec<String> = texts
                .iter()
                .map(|text| open_shell_structure(text))
                .collect();
            for reading in [written, opened] {
                let words: Vec<String> = reading
                    .iter()
                    .flat_map(|text| substitutions_as_words(text, ansi))
                    .collect();
                for reading in [reading, words] {
                    if !readings.contains(&reading) {
                        readings.push(reading);
                    }
                }
            }
        }
        if ansi {
            let [stripped, kept] = &parts;
            let doubtful = format!("{}{}", stripped.doubtful, kept.doubtful);
            hidden = names_a_commit(&doubtful)
                || kept
                    .pieces()
                    .any(|text| ends_in_open_quote(text) && names_a_commit(text));
        }
    }
    let budget = ReadingBudget::new();
    let mut takes = readings
        .iter()
        .any(|texts| !budget.is_cut_off() && line_takes_a_report(texts, cwd, &budget));
    // A reading left out for want of budget may have held the commit: when the line names one,
    // the session folder is judged as broadly as for a hidden commit, and forced.
    let cut_off = budget.is_cut_off() && names_a_commit(command);
    takes = takes || ((hidden || cut_off) && a_hidden_commit_takes_a_report(command, cwd, cut_off));
    takes.then_some(REPORTS_COMMIT)
}

/// The scripts that the line of either reading, or a copy beside it, hands to a shell or
/// `eval`, one level deep (`claim_verify::executed_scripts`).
fn handed_scripts(parts: &[Prepared]) -> Vec<String> {
    let mut scripts = Vec::new();
    for piece in parts.iter().flat_map(Prepared::pieces) {
        for text in [piece.clone(), open_shell_structure(piece)] {
            // The first answer is the text itself.
            for script in crate::claim_verify::executed_scripts(&text)
                .into_iter()
                .skip(1)
            {
                if !scripts.contains(&script) {
                    scripts.push(script);
                }
            }
        }
    }
    scripts
}

/// Whether a commit that `command` may hide would take a report in the session folder `cwd`, by
/// all that `git add -A` would stage there (`-fA` when `force` is set or the command
/// [`asks_for_force`]) or all that `git commit -a` would take.
fn a_hidden_commit_takes_a_report(command: &str, cwd: &Path, force: bool) -> bool {
    let add = if force || asks_for_force(command) {
        "-fA"
    } else {
        "-A"
    };
    // Two readings of one word each: the budget of this call alone.
    let budget = ReadingBudget::new();
    add_stages_a_report(cwd, &[add.to_string()], &budget)
        || commit_takes_a_report(cwd, &["-a".to_string()], &budget)
}

/// The command that zsh runs after its precommand modifiers `noglob` and `nocorrect` and the
/// loop word `repeat <count>`, which `claim_verify` does not read through: `name` and `args`
/// with each such prefix taken off. A prefix with nothing after it is left as it is.
fn without_zsh_prefixes(mut name: String, mut args: Vec<String>) -> (String, Vec<String>) {
    loop {
        // The words the prefix takes before the command: none, or the count of `repeat`.
        let own = match name.as_str() {
            "noglob" | "nocorrect" => 0,
            "repeat" => 1,
            _ => return (name, args),
        };
        if args.len() <= own {
            return (name, args);
        }
        name = args[own].clone();
        args.drain(..=own);
    }
}

/// Whether a commit in one reading of a command line, its texts in order, would take a report.
fn line_takes_a_report(texts: &[String], cwd: &Path, budget: &ReadingBudget) -> bool {
    let mut adds: Vec<(PathBuf, Vec<String>)> = Vec::new();
    for (name, args) in texts
        .iter()
        .flat_map(|text| crate::claim_verify::shell_commands(text))
    {
        if budget.is_cut_off() {
            return false;
        }
        let (name, args) = without_zsh_prefixes(name, args);
        if name != "git" {
            continue;
        }
        for sub in crate::claim_verify::git_subcommands(&args) {
            let dir = git_dir_of(&sub.global, cwd);
            match sub.verb.as_str() {
                "add" | "stage" => adds.push((dir, sub.rest)),
                "commit" => {
                    // An add is asked about once, at the first commit after it.
                    let added = adds
                        .drain(..)
                        .any(|(d, rest)| add_stages_a_report(&d, &rest, budget));
                    if added || commit_takes_a_report(&dir, &sub.rest, budget) {
                        return true;
                    }
                }
                _ => {}
            }
        }
    }
    false
}

/// The path as written and as resolved through existing symlinks; either one in a protected
/// place is enough.
fn is_protected_path(path: &Path, cwd: &Path) -> bool {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    is_protected_lexical(&absolute) || is_protected_lexical(&resolve_existing(&absolute))
}

/// Resolves the longest existing prefix through symlinks and appends the rest unchanged.
fn resolve_existing(path: &Path) -> PathBuf {
    let mut existing = path.to_path_buf();
    let mut tail = Vec::new();
    while !existing.exists() {
        match (
            existing.file_name().map(|n| n.to_os_string()),
            existing.parent(),
        ) {
            (Some(name), Some(parent)) => {
                tail.push(name);
                existing = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
    let mut out = std::fs::canonicalize(&existing).unwrap_or(existing);
    for name in tail.into_iter().rev() {
        out.push(name);
    }
    out
}

fn is_protected_lexical(path: &Path) -> bool {
    let parts: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let in_dir = |name: &str| parts.iter().any(|p| p == name);
    if in_dir(".git") || CREDENTIAL_DIRS.iter().any(|d| in_dir(d)) {
        return true;
    }
    if parts
        .windows(2)
        .any(|w| w[0] == ".config" && w[1] == "gcloud")
    {
        return true;
    }
    parts
        .last()
        .is_some_and(|name| KEY_FILES.contains(&name.as_str()))
}

/// One access-token shape (SPEC-20261120-secret-token-shapes): a prefix, how many characters
/// must follow it, which characters count, and whether the prefix counts only at a word start.
/// Compared case-sensitively. A candidate shorter than `min` is not a token, so plain prose that
/// only names a prefix is allowed.
struct TokenShape {
    prefix: &'static str,
    min: usize,
    accepts: fn(char) -> bool,
    /// The prefix counts only at the start of the content or after a character that is not an
    /// ASCII letter or digit (the rule of `crate::secret_shaped`), so `task-based` is not a key.
    word_start: bool,
}

fn alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

fn alnum_underscore(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn alnum_hyphen(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

fn alnum_hyphen_underscore(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn upper_digit(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

/// The shapes a written file may not carry. The two GitHub shapes are the ones this guard always
/// had; the others follow the Go PreToolUse table (`pre_tool.go`) with the length and word-start
/// limits the SPEC explains. Certificates and public keys are deliberately not here.
const TOKEN_SHAPES: &[TokenShape] = &[
    // GitHub personal and fine-grained tokens (the original two).
    TokenShape {
        prefix: "ghp_",
        min: 36,
        accepts: alnum,
        word_start: false,
    },
    TokenShape {
        prefix: "github_pat_",
        min: 22,
        accepts: alnum_underscore,
        word_start: false,
    },
    // GitHub OAuth, GitLab personal access token.
    TokenShape {
        prefix: "gho_",
        min: 36,
        accepts: alnum,
        word_start: false,
    },
    TokenShape {
        prefix: "glpat-",
        min: 20,
        accepts: alnum_hyphen_underscore,
        word_start: false,
    },
    // OpenAI-style key.
    TokenShape {
        prefix: "sk-",
        min: 32,
        accepts: alnum,
        word_start: true,
    },
    // Project, service-account and admin keys of OpenAI and the keys of Anthropic
    // (SPEC-20261120-secret-project-keys): a name and hyphens follow the short prefix, so the
    // alphanumeric run of the shape above ends after four or five characters. Neither vendor
    // publishes a length or a character set; 40 after the prefix is a conservative floor.
    TokenShape {
        prefix: "sk-proj-",
        min: 40,
        accepts: alnum_hyphen_underscore,
        word_start: true,
    },
    TokenShape {
        prefix: "sk-svcacct-",
        min: 40,
        accepts: alnum_hyphen_underscore,
        word_start: true,
    },
    TokenShape {
        prefix: "sk-admin-",
        min: 40,
        accepts: alnum_hyphen_underscore,
        word_start: true,
    },
    TokenShape {
        prefix: "sk-ant-",
        min: 40,
        accepts: alnum_hyphen_underscore,
        word_start: true,
    },
    // Slack: the letter after the three-letter prefix is one of b, a, p, r, s.
    TokenShape {
        prefix: "xoxb-",
        min: 10,
        accepts: alnum_hyphen,
        word_start: true,
    },
    TokenShape {
        prefix: "xoxa-",
        min: 10,
        accepts: alnum_hyphen,
        word_start: true,
    },
    TokenShape {
        prefix: "xoxp-",
        min: 10,
        accepts: alnum_hyphen,
        word_start: true,
    },
    TokenShape {
        prefix: "xoxr-",
        min: 10,
        accepts: alnum_hyphen,
        word_start: true,
    },
    TokenShape {
        prefix: "xoxs-",
        min: 10,
        accepts: alnum_hyphen,
        word_start: true,
    },
    // AWS access key id, long-term and temporary.
    TokenShape {
        prefix: "AKIA",
        min: 16,
        accepts: upper_digit,
        word_start: true,
    },
    TokenShape {
        prefix: "ASIA",
        min: 16,
        accepts: upper_digit,
        word_start: true,
    },
    // Google OAuth access token.
    TokenShape {
        prefix: "ya29.",
        min: 20,
        accepts: alnum_hyphen_underscore,
        word_start: true,
    },
];

fn carries_secret(content: &str) -> bool {
    // Assembled so this file itself never holds the whole marker.
    let begin = concat!("-----", "BEGIN");
    let private = concat!("PRIVATE", " KEY-----");
    if content.contains(begin) && content.contains(private) {
        return true;
    }
    TOKEN_SHAPES.iter().any(|shape| has_token(content, shape))
}

/// True when `shape`'s prefix, at a word start where the shape needs one, is followed by at
/// least `shape.min` accepted characters. A run is counted only up to `min` (REQ-11): a
/// candidate that fails is shorter than `min`, and one that succeeds ends the search, so the
/// scan grows with the content length and never with the length of one run.
fn has_token(content: &str, shape: &TokenShape) -> bool {
    content.match_indices(shape.prefix).any(|(at, _)| {
        let at_word_start = !shape.word_start
            || content[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_ascii_alphanumeric());
        at_word_start
            && content[at + shape.prefix.len()..]
                .chars()
                .take(shape.min)
                .take_while(|c| (shape.accepts)(*c))
                .count()
                == shape.min
    })
}

#[cfg(test)]
mod tests {
    //! Literal cases only; nothing here runs a command. Secret-shaped and hook-bypass
    //! fixtures are assembled at run time so no source line holds them whole.
    use super::*;
    use serde_json::json;

    fn bypass() -> String {
        format!("--no-{}", "verify")
    }

    /// A work tree on `branch` (a `.git` folder with HEAD and the branch ref, no git process)
    /// holding one SPEC folder per id in `specs`, each with one criterion and one command.
    fn ac_tree(branch: &str, specs: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(
            root.join(".git/HEAD"),
            format!("ref: refs/heads/{branch}\n"),
        )
        .unwrap();
        let reference = root.join(".git/refs/heads").join(branch);
        std::fs::create_dir_all(reference.parent().unwrap()).unwrap();
        std::fs::write(reference, "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        for id in specs {
            let folder = root.join(".moai/specs").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(
                folder.join("spec.md"),
                format!(
                    "---\nid: {id}\ntitle: \"demo\"\nstatus: draft\nrevision: 1\ncreated: 2026-11-17\n---\n\n## Acceptance\n\n- AC-1 (REQ-1): it works\n  verify: `cargo test demo`\n"
                ),
            )
            .unwrap();
        }
        dir
    }

    /// Audit of C-112 (note 3228): `ac_work` (C-86 S3) read only the date-first branch form; it
    /// reads both forms and a repair suffix through the shared resolver.
    #[test]
    fn ac_work_reads_both_branch_forms_and_a_repair_suffix() {
        for branch in [
            "spec/demo-20261117",
            "spec/20261117-demo",
            "spec/demo-20261117-r2",
            "spec/20261117-demo-r2",
        ] {
            let dir = ac_tree(branch, &["SPEC-20261117-demo"]);
            let work = ac_work(dir.path()).unwrap_or_else(|| panic!("{branch}: no work read"));
            assert_eq!(work.spec, "SPEC-20261117-demo", "{branch}");
            assert_eq!(work.head, "0123456789abcdef0123456789abcdef01234567");
            assert_eq!(work.commands.len(), 1, "{branch}");
            assert_eq!(work.commands[0].command, "cargo test demo", "{branch}");
        }
    }

    #[test]
    fn ac_work_reads_no_work_for_a_branch_that_names_no_single_spec() {
        // Not a SPEC branch.
        assert!(ac_work(ac_tree("main", &["SPEC-20261117-demo"]).path()).is_none());
        // Reads as two SPEC ids and no folder settles it.
        let two_ways = "spec/20261117-demo-20261118";
        assert!(ac_work(ac_tree(two_ways, &["SPEC-20261117-demo"]).path()).is_none());
        assert!(ac_work(
            ac_tree(
                two_ways,
                &["SPEC-20261117-demo-20261118", "SPEC-20261118-20261117-demo"]
            )
            .path()
        )
        .is_none());
        // Exactly one of the two folders exists: that SPEC is the one.
        let one = ac_tree(two_ways, &["SPEC-20261117-demo-20261118"]);
        assert_eq!(
            ac_work(one.path()).map(|w| w.spec),
            Some("SPEC-20261117-demo-20261118".to_string())
        );
    }

    #[test]
    fn rm_refuses_only_irreversible_targets() {
        for cmd in [
            "rm -rf /",
            "rm -rf /*",
            "rm -rf ~",
            "rm -rf ~/",
            "rm -fr $HOME",
            "rm -rf ${HOME}/*",
            "rm -rf *",
            "rm -rf .",
            "rm -rf ..",
            "rm -rf /usr",
            "rm -rf /Users/",
            "rm -rf .git",
            "rm -rf repo/.git/",
            "rm -rf -- /",
            "sudo rm -rf /",
            "cd x && rm -rf ~",
            "bash -c 'rm -rf /'",
        ] {
            assert_eq!(bash_guard(cmd), Some(RM_TARGET), "{cmd}");
        }
        for cmd in [
            "rm -rf build",
            "rm -rf ./build",
            "rm -rf node_modules",
            "rm -rf /tmp/x",
            "rm -f .gitignore",
            "rm -rf src/.github",
            "echo rm -rf /",
            "grep -n 'rm -rf /' notes.md",
            "rm -- -weird-name",
        ] {
            assert_eq!(bash_guard(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn force_push_and_delete_of_main_or_master_are_refused() {
        for cmd in [
            "git push --force origin main",
            "git push -f origin master",
            "git push origin +main",
            "git push --force-with-lease origin HEAD:main",
            "git push -f origin refs/heads/master",
            "git -C repo push --force origin main",
        ] {
            assert_eq!(bash_guard(cmd), Some(FORCE_PUSH), "{cmd}");
        }
        for cmd in ["git branch -D main", "git branch --delete --force master"] {
            assert_eq!(bash_guard(cmd), Some(BRANCH_DELETE), "{cmd}");
        }
        for cmd in [
            "git push origin main",
            "git push --force origin feature",
            "git push -f origin issue/1-x",
            "git push --force origin v4",
            // The first word is the remote, even when it is spelled like a protected branch.
            "git push --force master feature",
            "git branch -d main",
            "git branch -D feature",
            "git log --force main",
        ] {
            assert_eq!(bash_guard(cmd), None, "{cmd}");
        }
    }

    /// Re-audit observation 6777666763: git takes a unique prefix of a long option (measured
    /// with git 2.54.0: `push --force-w` overwrites, `branch --dele --forc` deletes, `--forc`
    /// and `--force-` are ambiguous for push, `branch --f` is ambiguous with `--format`).
    #[test]
    fn long_option_prefixes_are_read_like_git_reads_them() {
        for cmd in [
            "git push --force-w origin main",
            "git push --force-wi origin main",
            "git push --force-w=main:abc origin main",
            "git push --force-w origin feature:main",
            "git push --force-i origin main",
            "git push --forc origin main",
            "git push --force- origin main",
            "git push --force-wit=main:abc origin main",
        ] {
            assert_eq!(bash_guard(cmd), Some(FORCE_PUSH), "{cmd}");
        }
        for cmd in [
            "git branch --dele --forc main",
            "git branch --d --force master",
            "git branch --delete --forc main",
        ] {
            assert_eq!(bash_guard(cmd), Some(BRANCH_DELETE), "{cmd}");
        }
        for cmd in [
            // Ambiguous for git 2.54 (it refuses them), not for an older git (see
            // `push_force_option`).
            "git branch --d --f main",
            "git branch --delete --fo main",
            // Another option's prefix or a negation.
            "git push --fo origin main",
            "git push --no-force origin main",
            "git branch --d main",
        ] {
            assert_eq!(bash_guard(cmd), None, "{cmd}");
        }
        // A value option's prefix takes the next word: in `--push-o x main`, `x` is the
        // option's value and `main` is the remote, so no refspec names a protected branch.
        assert_eq!(bash_guard("git push --force --push-o x main"), None);
        assert!(long_opt("--force-w", "force-with-lease", PUSH_LONG));
        assert!(!long_opt("--force", "force-with-lease", PUSH_LONG));
        assert!(!long_opt("-f", "force", PUSH_LONG));
        assert!(!long_opt("--", "force", PUSH_LONG));
    }

    /// The option lists are git's own (`--git-completion-helper-all`); when the installed git
    /// answers, its list must equal ours, so a new git option that changes a prefix shows here.
    #[test]
    fn option_lists_match_the_installed_git() {
        // The lists were measured with git 2.54; another version may differ in options that
        // do not matter here, so only that version is compared.
        // Every git spawn runs with a scrubbed environment (#2337, tests/git_env_scrub.rs).
        let git = |args: &[&str]| {
            let mut cmd = std::process::Command::new(crate::program::resolve("git"));
            cmd.args(args);
            crate::identity::scrub_git_env(&mut cmd);
            cmd.output()
        };
        let Ok(version) = git(&["--version"]) else {
            eprintln!("skipped: git not found");
            return;
        };
        if !String::from_utf8_lossy(&version.stdout).starts_with("git version 2.54.") {
            eprintln!("skipped: the lists were measured with git 2.54");
            return;
        }
        for (cmd, ours) in [
            ("push", PUSH_LONG),
            ("branch", BRANCH_LONG),
            ("clean", CLEAN_LONG),
            ("reset", RESET_LONG),
        ] {
            let Ok(out) = git(&[cmd, "--git-completion-helper-all"]) else {
                eprintln!("skipped: git not found");
                return;
            };
            let text = String::from_utf8_lossy(&out.stdout);
            let mut theirs: Vec<&str> = text
                .split_whitespace()
                .filter_map(|w| w.strip_prefix("--"))
                .map(|w| w.trim_end_matches('='))
                .filter(|w| !w.is_empty())
                .collect();
            theirs.sort_unstable();
            theirs.dedup();
            let mut ours = ours.to_vec();
            ours.sort_unstable();
            assert_eq!(theirs, ours, "git {cmd}");
        }
    }

    #[test]
    fn devices_fork_bombs_and_database_drops_are_refused() {
        for cmd in [
            "mkfs.ext4 /dev/sdb1",
            "sudo mkfs -t ext4 /dev/sdc",
            "dd if=img of=/dev/disk2 bs=1m",
        ] {
            assert_eq!(bash_guard(cmd), Some(DEVICE), "{cmd}");
        }
        assert_eq!(bash_guard(":(){ :|:& };:"), Some(FORK_BOMB));
        for cmd in [
            "psql -c 'DROP DATABASE app'",
            "mysql -e \"drop schema s\"",
            "sqlite3 db.sqlite 'TRUNCATE TABLE t'",
        ] {
            assert_eq!(bash_guard(cmd), Some(DATABASE), "{cmd}");
        }
        for cmd in [
            "dd if=/dev/zero of=img bs=1m count=1",
            "dd if=x of=/dev/null",
            "psql -c 'select 1'",
            "echo 'DROP DATABASE app'",
            "cat mkfs-notes.txt",
        ] {
            assert_eq!(bash_guard(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn a_commit_that_skips_hooks_is_refused_only_as_a_commit_option() {
        let flag = bypass();
        for cmd in [
            format!("git commit {flag} -m x"),
            "git commit -n -m x".to_string(),
            "git commit -anm x".to_string(),
            "git commit -nm x".to_string(),
            format!("git -C repo commit {flag}"),
            // Unique abbreviations git accepts (9 and 10 characters, measured with 2.54.0).
            format!("git commit {} -m x", &flag[..9]),
            format!("git commit {} -m x", &flag[..10]),
            // A hooks directory override on git's own arguments, any key case.
            "git -c core.hooksPath=/dev/null commit -m x".to_string(),
            "git -c core.hookspath=/tmp/none commit -m x".to_string(),
            "git -ccore.hooksPath=x commit -m x".to_string(),
            "git --config-env=core.hooksPath=HOOKS commit -m x".to_string(),
        ] {
            assert_eq!(bash_guard(&cmd), Some(HOOK_BYPASS), "{cmd}");
        }
        for cmd in [
            "git commit -m x".to_string(),
            // `n` here is the message text, not an option.
            "git commit -mn".to_string(),
            "git commit -m -n".to_string(),
            "git commit -am x".to_string(),
            format!("git log {flag}"),
            "git push -n origin main".to_string(),
            format!("git commit -m 'skip {flag}'"),
            // Eight characters is ambiguous for git and runs the hook (measured).
            format!("git commit {} -m x", &flag[..8]),
            // `-u` and `-S` hold an attached value: `n` there is not an option (measured:
            // `-uno` and `-unormal` run the hook).
            "git commit -uno -m x".to_string(),
            "git commit -unormal -m x".to_string(),
            "git commit -Snkey -m x".to_string(),
            // A long option's separate value is not an option either.
            "git commit --message -n".to_string(),
            "git commit --author -n -m x".to_string(),
            // Other configuration, or the override on a command that is not a commit.
            "git -c user.name=n commit -m x".to_string(),
            "git -c core.hooksPath=/dev/null log".to_string(),
            "git -c core.hooksPathX=1 commit -m x".to_string(),
        ] {
            assert_eq!(bash_guard(&cmd), None, "{cmd}");
        }
    }

    /// The closed list is exactly these twelve, in this order (SPEC-20261202-shared-shell-words
    /// REQ-2): a word added, removed, reordered or renamed here must fail this test so the two
    /// readers — `open_shell_structure` and `command_index` — cannot drift apart silently.
    #[test]
    fn structure_word_list_is_the_closed_twelve() {
        assert_eq!(
            STRUCTURE_WORDS,
            ["!", "{", "}", "if", "then", "elif", "else", "fi", "while", "until", "do", "done"],
        );
    }

    /// Pre-audit FAIL (#2391 stage 5, pr-4) B2–B7: the literal inputs of the report, each with
    /// its control. Nothing here runs a command.
    #[test]
    fn pre_audit_literals_are_judged_as_git_and_the_shell_read_them() {
        let flag = bypass();
        for (cmd, want) in [
            // B2: `eval` runs its joined arguments as a script.
            ("eval 'rm -rf /'".to_string(), Some(RM_TARGET)),
            ("eval rm -rf /".to_string(), Some(RM_TARGET)),
            ("sh -c 'rm -rf /'".to_string(), Some(RM_TARGET)),
            ("echo 'rm -rf /'".to_string(), None),
            // B3: short options aggregate.
            ("git push -vf origin main".to_string(), Some(FORCE_PUSH)),
            ("git push -fv origin main".to_string(), Some(FORCE_PUSH)),
            ("git branch -df main".to_string(), Some(BRANCH_DELETE)),
            ("git branch -fd main".to_string(), Some(BRANCH_DELETE)),
            ("git push -v origin main".to_string(), None),
            ("git branch -dv main".to_string(), None),
            // `-o` takes a value: `f` inside it is not the force option, and its value is not
            // the remote.
            ("git push -o f origin feature".to_string(), None),
            ("git push -of origin main".to_string(), None),
            (
                "git push -o ci.skip -f origin main".to_string(),
                Some(FORCE_PUSH),
            ),
            // An option value is not the remote: here `main` is the remote, with no refspec.
            ("git push -f --push-option x main".to_string(), None),
            ("git push -f -o x main".to_string(), None),
            // `-u` takes a value for `git branch`.
            ("git branch -uf origin/x -d main".to_string(), None),
            // B4: quoted punctuation is data.
            ("printf '%s' ':(){'".to_string(), None),
            ("echo \":(){ :|:& };:\"".to_string(), None),
            (":(){ :|:& };:".to_string(), Some(FORK_BOMB)),
            // Re-audit: a quoted script that a shell or `eval` runs is code, not data.
            ("sh -c ':(){ :|:& };:'".to_string(), Some(FORK_BOMB)),
            ("bash -c \":(){ :|:& };:\"".to_string(), Some(FORK_BOMB)),
            ("eval ':(){ :|:& };:'".to_string(), Some(FORK_BOMB)),
            ("eval \":(){ :|:& };:\"".to_string(), Some(FORK_BOMB)),
            (
                "cd x && sh -c ': () { :|:& };:'".to_string(),
                Some(FORK_BOMB),
            ),
            // ...while data stays data, also inside a script that runs.
            ("git commit -m ':(){ :|:& };:'".to_string(), None),
            ("sh -c 'echo \":(){\"'".to_string(), None),
            ("sh -c \"printf '%s' ':(){'\"".to_string(), None),
            // B5: a statement inside an SQL string literal is data.
            ("psql -c \"SELECT 'DROP DATABASE app';\"".to_string(), None),
            (
                "psql -c \"SELECT 'it''s'; DROP DATABASE app;\"".to_string(),
                Some(DATABASE),
            ),
            ("psql -c 'DROP DATABASE app'".to_string(), Some(DATABASE)),
            // B6: a unique prefix of a long value option takes the next word.
            ("git commit --mess -n".to_string(), None),
            ("git commit --auth -n -m x".to_string(), None),
            ("git commit --mess x -n".to_string(), Some(HOOK_BYPASS)),
            // B7: an alias defined on the same line, including the words it carries.
            (
                "git -c alias.ci=commit ci -n -m x".to_string(),
                Some(HOOK_BYPASS),
            ),
            (
                "git -calias.ci=commit ci -n -m x".to_string(),
                Some(HOOK_BYPASS),
            ),
            (
                format!("git -c 'alias.ci=commit {flag}' ci -m x"),
                Some(HOOK_BYPASS),
            ),
            (
                "git -c 'alias.pf=push -f' pf origin main".to_string(),
                Some(FORCE_PUSH),
            ),
            (
                "git -c 'alias.nuke=!git branch -D' nuke main".to_string(),
                Some(BRANCH_DELETE),
            ),
            ("git -c alias.ci=commit ci -m x".to_string(), None),
            ("git -c alias.lg=log lg -n 3".to_string(), None),
        ] {
            assert_eq!(bash_guard(&cmd), want, "{cmd}");
        }
    }

    /// Decision B2 = A: the confirmation class, with its look-alikes. Strings only.
    #[test]
    fn the_confirmation_class_is_read_like_git_reads_it() {
        for (cmd, want) in [
            ("git reset --hard", Some(CONFIRM_RESET)),
            ("git reset --hard HEAD~1", Some(CONFIRM_RESET)),
            ("git reset --ha", Some(CONFIRM_RESET)),
            ("git -c 'alias.rh=reset --hard' rh", Some(CONFIRM_RESET)),
            ("git reset --soft HEAD~1", None),
            ("git reset HEAD a.txt", None),
            // git takes `--h` for `--hard` (measured, git 2.54.0).
            ("git reset --h", Some(CONFIRM_RESET)),
            ("git reset --so HEAD~1", None),
            ("git reset -- --hard", None),
            ("git clean -fd", Some(CONFIRM_CLEAN)),
            ("git clean -fdx", Some(CONFIRM_CLEAN)),
            ("git clean --force", Some(CONFIRM_CLEAN)),
            ("git clean -f -e f", Some(CONFIRM_CLEAN)),
            ("git clean --f", Some(CONFIRM_CLEAN)),
            ("git clean --fo -d", Some(CONFIRM_CLEAN)),
            ("git clean --forc", Some(CONFIRM_CLEAN)),
            ("git clean --f --dry", None),
            ("git clean --h", None),
            ("git clean -n", None),
            ("git clean -fn", None),
            ("git clean -fd --dry-run", None),
            ("git clean -ef", None),
            ("git push --force origin feature", Some(CONFIRM_FORCE_PUSH)),
            ("git push -f", Some(CONFIRM_FORCE_PUSH)),
            ("git push origin +feature", Some(CONFIRM_FORCE_PUSH)),
            ("git push --force-with-lease", Some(CONFIRM_FORCE_PUSH)),
            (
                "git push --force-w origin feature",
                Some(CONFIRM_FORCE_PUSH),
            ),
            (
                "git push --force-wi=feature:abc origin feature",
                Some(CONFIRM_FORCE_PUSH),
            ),
            (
                "git push --force-i origin feature",
                Some(CONFIRM_FORCE_PUSH),
            ),
            // Ambiguous for git 2.54, the force family for an older git (`push_force_option`).
            ("git push --forc origin feature", Some(CONFIRM_FORCE_PUSH)),
            ("git push --force- origin feature", Some(CONFIRM_FORCE_PUSH)),
            ("git push origin feature", None),
            ("git push -o f origin feature", None),
            ("git log --hard", None),
            ("echo git reset --hard", None),
        ] {
            assert_eq!(bash_confirm(cmd), want, "{cmd}");
        }
        // Protected branches stay a deny, not a question.
        assert_eq!(bash_guard("git push --force origin main"), Some(FORCE_PUSH));
    }

    /// SPEC-20261125-preflight-safe-force-push REQ-1: a lease that can only create a ref is not
    /// asked about; every other force marker beside it, or a lease with a value, still is.
    #[test]
    fn push_confirm_lease_only_the_create_only_form_is_not_asked() {
        // The folder is a repository whose settings hold no push or mirror setting.
        let (_tmp, repo, _bare) = push_confirm_repo();
        let at = |cmd: &str| bash_confirm_at(cmd, Some(&repo));
        for cmd in [
            "git push --force-with-lease=work: up work",
            "git push --force-w=work: up work",
            "git push --force-with-lease=a: --force-with-lease=b: up a b",
            "git push -u --force-with-lease=work: up work",
        ] {
            assert_eq!(at(cmd), None, "asked: {cmd}");
            // Without a folder the settings cannot be read, so the line is asked about.
            assert_eq!(
                bash_confirm(cmd),
                Some(CONFIRM_FORCE_PUSH),
                "not asked without a folder: {cmd}"
            );
        }
        for cmd in [
            // No refspec on the line: git pushes by `remote.<name>.push`, `remote.<name>.mirror`
            // or `push.default`, and a `+` there forces refs the lease does not cover.
            "git push --force-with-lease=work:",
            "git push --force-with-lease=work: up",
            "git push --force-with-lease=work: -u up",
            "git push --force-with-lease=a: --force-with-lease=b: up",
            "git push --force-with-lease=work:abc up work",
            "git push --force-with-lease=work up work",
            "git push --force-with-lease up work",
            "git push --force-with-lease=:abc up work",
            "git push --force-with-lease=: up work",
            "git push --force-with-lease=a: --force-with-lease=b:c up a b",
            "git push --force-with-lease=work: -f up work",
            "git push --force-with-lease=work: -fu up work",
            "git push --force-with-lease=work: --force up work",
            "git push --force-with-lease=work: --force-if-includes up work",
            "git push --force-with-lease=work: up +work",
            "git push --force-with-lease=work: --mirror up",
            "git push --force-with-lease=work: --all up",
            "git push --force-with-lease=work: --branches up",
            "git push --force-with-lease=work: --prune up",
            "git push --forc=work: up work",
            "git push --no-force-with-lease --force up work",
        ] {
            assert_eq!(
                bash_confirm(cmd),
                Some(CONFIRM_FORCE_PUSH),
                "not asked: {cmd}"
            );
            assert_eq!(at(cmd), Some(CONFIRM_FORCE_PUSH), "not asked at: {cmd}");
        }
        // A delete beside a create-only lease is still asked about, with the delete sentence.
        for cmd in [
            "git push --force-with-lease=work: --delete up work",
            "git push --force-with-lease=work: -d up work",
        ] {
            assert_eq!(
                bash_confirm(cmd),
                Some(CONFIRM_FORCE_DELETE),
                "not asked: {cmd}"
            );
            assert_eq!(at(cmd), Some(CONFIRM_FORCE_DELETE), "not asked at: {cmd}");
        }
        // A force to a protected branch is a deny whatever lease is on the line.
        assert_eq!(
            bash_guard("git push --force-with-lease=main: up main"),
            Some(FORCE_PUSH)
        );
    }

    /// SPEC-20261201-force-push-confirm-text REQ-1 and REQ-2: only a push that names a deletion
    /// gets the delete sentence, and each sentence of a forced push has a refusal that starts
    /// with it and names the way to confirm.
    #[test]
    fn push_confirm_delete_sentence_and_refusals_agree() {
        for (cmd, want) in [
            ("git push -f up :work", CONFIRM_FORCE_DELETE),
            ("git push up +:work", CONFIRM_FORCE_DELETE),
            ("git push -f up :refs/tags/v1", CONFIRM_FORCE_DELETE),
            ("git push -f --delete up work", CONFIRM_FORCE_DELETE),
            ("git push -f --del up work", CONFIRM_FORCE_DELETE),
            ("git push -fd up work", CONFIRM_FORCE_DELETE),
            ("git push up +feature :work", CONFIRM_FORCE_DELETE),
            ("git push -f up :", CONFIRM_FORCE_PUSH),
            ("git push up +:", CONFIRM_FORCE_PUSH),
            ("git push -f up work", CONFIRM_FORCE_PUSH),
            ("git push -f up work:work", CONFIRM_FORCE_PUSH),
            ("git push -f -od up work", CONFIRM_FORCE_PUSH),
            ("git push -f --prune up", CONFIRM_FORCE_PUSH),
            // After `--` the words are the remote and refspecs, so this is a deletion too.
            ("git push -f -- up :work", CONFIRM_FORCE_DELETE),
        ] {
            assert_eq!(bash_confirm(cmd), Some(want), "{cmd}");
        }
        for sentence in [CONFIRM_FORCE_PUSH, CONFIRM_FORCE_DELETE] {
            let refusal = bypass_refusal(sentence).expect("a forced push sentence has a refusal");
            assert!(refusal.starts_with(sentence), "{refusal}");
            assert!(
                refusal.ends_with("the user confirms it in a session with permission prompts."),
                "{refusal}"
            );
        }
        for other in [CONFIRM_RESET, CONFIRM_CLEAN, CONFIRM_MERGE, "anything else"] {
            assert_eq!(bypass_refusal(other), None, "{other}");
        }
    }

    /// Audit repair of SPEC-20261125-preflight-safe-force-push (REQ-1, REQ-3): git applies
    /// `remote.<name>.push` and `remote.<name>.mirror` to a line that names a ref by one word
    /// and then a lease does not stop the overwrite, so the create-only lease line is asked about
    /// whenever such a setting exists or the settings cannot be read as absent.
    #[test]
    fn push_confirm_lease_is_asked_when_settings_can_force() {
        let canonical = "git push --force-with-lease=work: net work";
        let (_tmp, repo, _bare) = push_confirm_repo();
        let at = |cmd: &str| bash_confirm_at(cmd, Some(&repo));
        assert_eq!(at(canonical), None, "asked with no push setting");
        for (key, value) in [
            ("remote.net.push", "+refs/heads/*:refs/heads/*"),
            // Any push or mirror setting is asked about, `+` or not: the guard does not parse it.
            ("remote.net.push", "main:main"),
            ("remote.other.mirror", "true"),
        ] {
            push_confirm_git(&repo, &["config", key, value]);
            for cmd in [
                canonical,
                "git push --force-with-lease=work: net",
                "git push --force-with-lease=work: net work:work",
            ] {
                assert_eq!(at(cmd), Some(CONFIRM_FORCE_PUSH), "{key}={value}: {cmd}");
            }
            push_confirm_git(&repo, &["config", "--unset", key]);
            assert_eq!(at(canonical), None, "still asked after unsetting {key}");
        }
        // Settings that are not a push or mirror setting do not count.
        push_confirm_git(
            &repo,
            &["config", "remote.net.pushurl", "https://x.invalid/y"],
        );
        assert_eq!(at(canonical), None, "asked with only a pushurl");
        // Global options and other commands on the line can change which settings git reads.
        for cmd in [
            "git -c remote.net.push=+refs/heads/*:refs/heads/* push --force-with-lease=work: net work",
            "git -C other push --force-with-lease=work: net work",
            "cd other && git push --force-with-lease=work: net work",
            "FOO=1 git push --force-with-lease=work: net work",
        ] {
            assert_eq!(at(cmd), Some(CONFIRM_FORCE_PUSH), "{cmd}");
        }
        // A folder that is no repository cannot be read, so it is asked about.
        let plain = tempfile::TempDir::new().unwrap();
        assert_eq!(
            bash_confirm_at(canonical, Some(plain.path())),
            Some(CONFIRM_FORCE_PUSH)
        );
    }

    /// Runs git in `dir` with the inherited git environment scrubbed, as every test spawn does.
    fn push_confirm_git(dir: &Path, args: &[&str]) {
        let mut cmd = std::process::Command::new(crate::program::resolve("git"));
        crate::identity::scrub_git_env(&mut cmd);
        let out = cmd.arg("-C").arg(dir).args(args).output().unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// `path` as one shell word the command reader keeps as written: it removes backslashes the
    /// way a POSIX shell does, so a Windows path is spelled plain with forward slashes
    /// (`\\?\C:\x\y` as `C:/x/y`); elsewhere the path is that word already.
    fn push_confirm_shell_path(path: &Path) -> String {
        let text = path.to_str().unwrap();
        if cfg!(windows) {
            text.strip_prefix(r"\\?\")
                .unwrap_or(text)
                .replace('\\', "/")
        } else {
            text.to_string()
        }
    }

    /// The `file://` URL of a shell word (`file:///srv/x.git`, `file:///C:/x/y.git`), with
    /// `host` between the slashes when it is given.
    fn push_confirm_file_url(host: &str, shell_path: &str) -> String {
        if shell_path.starts_with('/') {
            format!("file://{host}{shell_path}")
        } else {
            format!("file://{host}/{shell_path}")
        }
    }

    /// A temporary work tree `repo` with remotes on a bare repository next to it, on the network
    /// and rewritten to the network (`insteadOf`, a push URL), and the absolute path of the bare
    /// repository as a shell word ([`push_confirm_shell_path`]). The remotes that name the bare
    /// repository keep the path as the file system spells it (on Windows the verbatim form).
    fn push_confirm_repo() -> (tempfile::TempDir, PathBuf, String) {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap();
        let (repo, bare) = (root.join("repo"), root.join("bare.git"));
        std::fs::create_dir_all(&repo).unwrap();
        push_confirm_git(&root, &["init", "-q", "--bare", "bare.git"]);
        push_confirm_git(&root, &["init", "-q", "repo"]);
        let spelled = bare.to_str().unwrap().to_string();
        let bare = push_confirm_shell_path(&bare);
        for (name, url) in [
            ("loc", spelled.as_str()),
            ("net", "https://example.invalid/x.git"),
            ("ssh", "git@example.invalid:x.git"),
            ("rewritten", "rewritten-base/x.git"),
            ("pushnet", spelled.as_str()),
        ] {
            push_confirm_git(&repo, &["remote", "add", name, url]);
        }
        push_confirm_git(
            &repo,
            &[
                "config",
                "url.https://example.invalid/.insteadOf",
                "rewritten-base/",
            ],
        );
        push_confirm_git(
            &repo,
            &[
                "config",
                "remote.pushnet.pushurl",
                "https://example.invalid/y.git",
            ],
        );
        (tmp, repo, bare)
    }

    /// REQ-2 and REQ-3: a push to a remote on this computer is not asked about; one that cannot
    /// be judged to be on this computer is.
    #[test]
    fn push_confirm_remote_on_this_computer_is_not_asked() {
        let (_tmp, repo, bare) = push_confirm_repo();
        let at = |cmd: &str| bash_confirm_at(cmd, Some(&repo));
        for cmd in [
            "git push -f loc feature".to_string(),
            "git push --force loc feature".to_string(),
            "git push loc +feature".to_string(),
            "git push --force-with-lease loc feature".to_string(),
            format!("git push -f {bare} feature"),
            "git push -f ../bare.git feature".to_string(),
            "git push -f ./bare.git feature".to_string(),
            format!("git push -f {} feature", push_confirm_file_url("", &bare)),
            format!(
                "git push -f {} feature",
                push_confirm_file_url("localhost", &bare)
            ),
        ] {
            assert_eq!(at(&cmd), None, "asked: {cmd}");
        }
        for cmd in [
            "git push -f net feature",
            "git push -f ssh feature",
            "git push -f nosuch feature",
            "git push -f rewritten feature",
            "git push -f pushnet feature",
            "git push -f https://example.invalid/x.git feature",
            "git push -f ssh://example.invalid/x.git feature",
            "git push -f git://example.invalid/x.git feature",
            "git push -f git@example.invalid:x.git feature",
            "git push -f example.invalid:x.git feature",
            "git push -f file://example.invalid/x.git feature",
            "git push -f //example.invalid/x.git feature",
            "git push -f ~/x.git feature",
            "git push -f C:\\x.git feature",
            "git push -f",
            "git -C other push -f loc feature",
            "git -c remote.loc.url=https://example.invalid/x.git push -f loc feature",
            "cd other && git push -f loc feature",
            "FOO=1 git push -f loc feature",
            "git push -f loc feature | cat",
        ] {
            assert_eq!(at(cmd), Some(CONFIRM_FORCE_PUSH), "not asked: {cmd}");
        }
        // One safe push does not hide a second one that is not.
        assert_eq!(
            at(&format!("git push -f {bare} a; git push -f net b")),
            Some(CONFIRM_FORCE_PUSH)
        );
        // A folder that is no repository cannot resolve a remote name, so it asks; a written path
        // needs the folder too (revision 2: the settings that could rewrite it are read there).
        let nowhere = repo.parent().unwrap();
        assert_eq!(
            bash_confirm_at("git push -f loc feature", Some(nowhere)),
            Some(CONFIRM_FORCE_PUSH)
        );
        assert_eq!(
            bash_confirm("git push -f loc feature"),
            Some(CONFIRM_FORCE_PUSH)
        );
        assert_eq!(
            bash_confirm(&format!("git push -f {bare} feature")),
            Some(CONFIRM_FORCE_PUSH)
        );
        // The deny for a protected branch still wins over a remote on this computer.
        assert_eq!(
            bash_guard(&format!("git push -f {bare} main")),
            Some(FORCE_PUSH)
        );
    }

    /// REQ-3: the environment variables that change which settings git reads are named; ordinary
    /// ones are not.
    #[test]
    fn push_confirm_env_names_that_change_git_settings_are_found() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for name in [
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_PARAMETERS",
            "GIT_CONFIG_GLOBAL",
            "GIT_CONFIG_SYSTEM",
            "GIT_CONFIG_NOSYSTEM",
            "GIT_CONFIG",
            "GIT_DIR",
            "GIT_COMMON_DIR",
            "GIT_WORK_TREE",
            "GIT_CONFIG_KEY_0",
            "GIT_CONFIG_KEY_12",
            "GIT_CONFIG_VALUE_0",
            "GIT_CONFIG_VALUE_12",
        ] {
            assert!(
                git_env_alters_config(names(&["HOME", name, "PATH"]).into_iter()),
                "{name}"
            );
        }
        for list in [
            &["HOME", "PATH", "GIT_AUTHOR_NAME"][..],
            &["GIT_CONFIG_KEY", "GIT_CONFIG_VALUE", "GIT_DIRECTORY"][..],
            &["git_dir"][..],
            &[][..],
        ] {
            assert!(!git_env_alters_config(names(list).into_iter()), "{list:?}");
        }
    }

    /// REQ-2 and REQ-3 (revision 2): git applies `url.<base>.insteadOf` and `pushInsteadOf` to a
    /// path written on the push line too, so a written local path is not asked about only when
    /// the folder is a repository whose settings do not rewrite its beginning.
    #[test]
    fn push_confirm_remote_written_path_is_judged_by_insteadof() {
        let (_tmp, repo, bare) = push_confirm_repo();
        let root = repo.parent().unwrap();
        let prefix = format!("{}/", push_confirm_shell_path(root));
        let cmd = format!("git push -f {bare} feature");
        let at = |c: &str| bash_confirm_at(c, Some(&repo));
        // The repository has an `insteadOf` rule, but not one that begins this path.
        assert_eq!(at(&cmd), None, "asked without a matching rule");
        for key in [
            "url.https://other.invalid/.insteadOf",
            "url.https://other.invalid/.pushInsteadOf",
        ] {
            // A rule whose value is not the beginning of the path does not make it ask: a
            // missing prefix, and a word that is inside the path but not at its start.
            for value in ["/nonexistent-prefix/", "bare.git", "feature"] {
                push_confirm_git(&repo, &["config", key, value]);
                assert_eq!(at(&cmd), None, "{key}={value}: asked");
                push_confirm_git(&repo, &["config", "--unset-all", key]);
            }
            // A rule whose value begins the path asks, whole path or only its first folder.
            // The whole path, its first folder, and its first character (`/`, or a drive letter).
            for value in [prefix.as_str(), bare.as_str(), &bare[..1]] {
                push_confirm_git(&repo, &["config", key, value]);
                assert_eq!(
                    at(&cmd),
                    Some(CONFIRM_FORCE_PUSH),
                    "{key}={value}: not asked"
                );
                push_confirm_git(&repo, &["config", "--unset-all", key]);
            }
            // A relative path is read as written.
            push_confirm_git(&repo, &["config", key, "../"]);
            assert_eq!(
                at("git push -f ../bare.git feature"),
                Some(CONFIRM_FORCE_PUSH),
                "{key}: relative path not asked"
            );
            push_confirm_git(&repo, &["config", "--unset-all", key]);
        }
        // With the rules gone the path is unasked again.
        assert_eq!(at(&cmd), None);
        // No folder, or a folder whose settings cannot be read, asks.
        assert_eq!(bash_confirm(&cmd), Some(CONFIRM_FORCE_PUSH));
        assert_eq!(bash_confirm_at(&cmd, Some(root)), Some(CONFIRM_FORCE_PUSH));
        // A line that is not one plain `git` command stays asked.
        for cmd in [
            format!("cd {} && git push -f {bare} feature", repo.display()),
            format!("FOO=1 git push -f {bare} feature"),
            format!("git -C {} push -f {bare} feature", repo.display()),
        ] {
            assert_eq!(at(&cmd), Some(CONFIRM_FORCE_PUSH), "not asked: {cmd}");
        }
    }

    /// A temporary folder holding `repo/` (with a `.git` folder), `allowed/` and `outside/`.
    fn layout() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::TempDir::new().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        for d in ["repo/.git", "repo/src", "allowed", "outside", "nogit"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        (dir, root)
    }

    fn write(path: &str) -> Value {
        json!({"file_path": path, "content": "x"})
    }

    /// B9 (stage 7): inside the project or under `allow` passes; anything that resolves
    /// outside (absolute, `..`, a `..` through a folder that does not exist, a symlink) is
    /// refused. Outside any work tree only `allow` remains.
    #[test]
    fn writes_outside_the_project_are_refused_when_turned_on() {
        let (_d, root) = layout();
        let repo = root.join("repo");
        let rule = crate::hook_config::OutsideRule {
            allow: vec![root.join("allowed")],
        };
        let out = root.join("outside/x").to_string_lossy().into_owned();
        let allowed = root.join("allowed/x").to_string_lossy().into_owned();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("outside"), repo.join("link")).unwrap();
        let cases = vec![
            ("src/a.rs".to_string(), None),
            (repo.join("src/b.rs").to_string_lossy().into_owned(), None),
            ("new/dir/file".to_string(), None),
            (allowed.clone(), None),
            (out.clone(), Some(OUTSIDE_PROJECT)),
            ("../outside/x".to_string(), Some(OUTSIDE_PROJECT)),
            ("nothere/../../outside/x".to_string(), Some(OUTSIDE_PROJECT)),
            ("../repo-twin/x".to_string(), Some(OUTSIDE_PROJECT)),
        ];
        #[cfg(unix)]
        let mut cases = cases;
        #[cfg(unix)]
        cases.push(("link/x".to_string(), Some(OUTSIDE_PROJECT)));
        for (path, want) in cases {
            assert_eq!(
                outside_project_guard("Write", &write(&path), &repo, &rule),
                want,
                "{path}"
            );
        }
        // Every file-writing tool; other tools (a patch tool included) are not judged.
        let edit = json!({"file_path": out, "new_string": "x"});
        assert_eq!(
            outside_project_guard("Edit", &edit, &repo, &rule),
            Some(OUTSIDE_PROJECT)
        );
        let patch =
            json!({"command": format!("*** Begin Patch\n*** Add File: {out}\n+x\n*** End Patch")});
        assert_eq!(
            outside_project_guard("apply_patch", &patch, &repo, &rule),
            None
        );
        assert_eq!(
            outside_project_guard("Read", &write(&out), &repo, &rule),
            None
        );
        // Outside any work tree: only `allow`.
        let nogit = root.join("nogit");
        assert_eq!(
            outside_project_guard("Write", &write("x"), &nogit, &rule),
            Some(OUTSIDE_PROJECT)
        );
        assert_eq!(
            outside_project_guard("Write", &write(&allowed), &nogit, &rule),
            None
        );
    }

    /// B3 (stage 7): only in a listed primary checkout that has linked worktrees, and only
    /// for commands that move it. Look-alikes and exceptions pass.
    #[test]
    fn a_shared_primary_checkout_is_not_moved_when_turned_on() {
        let (_d, root) = layout();
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git/worktrees/lane-1")).unwrap();
        let rule = crate::hook_config::PrimaryRule {
            repos: vec![repo.clone()],
            allow_commands: vec!["git switch v4".into()],
            deny_commits_on: vec![],
        };
        for (cmd, want) in [
            ("git switch main", Some(PRIMARY_CHECKOUT)),
            ("git checkout main", Some(PRIMARY_CHECKOUT)),
            ("git checkout -b new", Some(PRIMARY_CHECKOUT)),
            ("git reset --soft HEAD~1", Some(PRIMARY_CHECKOUT)),
            ("git reset", Some(PRIMARY_CHECKOUT)),
            ("git stash", Some(PRIMARY_CHECKOUT)),
            ("git stash pop", Some(PRIMARY_CHECKOUT)),
            ("git rebase main", Some(PRIMARY_CHECKOUT)),
            ("cd . && git switch main", Some(PRIMARY_CHECKOUT)),
            ("git checkout -- a.txt", None),
            ("git checkout", None),
            ("git stash list", None),
            ("git stash show", None),
            ("git status", None),
            ("git log --oneline", None),
            ("git switch v4", None),
            ("echo git switch main", None),
        ] {
            assert_eq!(primary_checkout_guard(cmd, &repo, &rule), want, "{cmd}");
        }
        // `-C` names the checkout the command runs in.
        assert_eq!(
            primary_checkout_guard("git -C repo switch main", &root, &rule),
            Some(PRIMARY_CHECKOUT)
        );
        assert_eq!(
            primary_checkout_guard("git switch main", &repo.join("src"), &rule),
            Some(PRIMARY_CHECKOUT)
        );
        // Not listed, or no linked worktree, or a linked worktree itself: not this rule.
        let unlisted = crate::hook_config::PrimaryRule {
            repos: vec![],
            allow_commands: vec![],
            deny_commits_on: vec![],
        };
        assert_eq!(
            primary_checkout_guard("git switch main", &repo, &unlisted),
            None
        );
        std::fs::remove_dir_all(repo.join(".git/worktrees")).unwrap();
        assert_eq!(
            primary_checkout_guard("git switch main", &repo, &rule),
            None
        );
        let linked = root.join("nogit");
        std::fs::write(linked.join(".git"), "gitdir: /elsewhere\n").unwrap();
        let rule2 = crate::hook_config::PrimaryRule {
            repos: vec![linked.clone()],
            allow_commands: vec![],
            deny_commits_on: vec![],
        };
        assert_eq!(
            primary_checkout_guard("git switch main", &linked, &rule2),
            None
        );
    }

    /// #2878 E2 (the Go generation's branch guard): `git merge` and every `git branch` that
    /// changes branches are refused in a shared primary checkout; listing forms pass.
    #[test]
    fn merges_and_branch_changes_are_refused_in_a_shared_primary_checkout() {
        let (_d, root) = layout();
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git/worktrees/lane-1")).unwrap();
        let rule = crate::hook_config::PrimaryRule {
            repos: vec![repo.clone()],
            allow_commands: vec![],
            deny_commits_on: vec![],
        };
        for (cmd, want) in [
            ("git merge feature/x", Some(PRIMARY_CHECKOUT)),
            ("git merge --no-ff lane", Some(PRIMARY_CHECKOUT)),
            ("git merge --abort", Some(PRIMARY_CHECKOUT)),
            ("git branch newbranch", Some(PRIMARY_CHECKOUT)),
            ("git branch newbranch origin/main", Some(PRIMARY_CHECKOUT)),
            ("git branch -d old", Some(PRIMARY_CHECKOUT)),
            ("git branch -D old", Some(PRIMARY_CHECKOUT)),
            ("git branch -df old", Some(PRIMARY_CHECKOUT)),
            ("git branch -m a b", Some(PRIMARY_CHECKOUT)),
            ("git branch -M a b", Some(PRIMARY_CHECKOUT)),
            ("git branch -c a b", Some(PRIMARY_CHECKOUT)),
            ("git branch -f main HEAD~1", Some(PRIMARY_CHECKOUT)),
            ("git branch -u origin/x", Some(PRIMARY_CHECKOUT)),
            (
                "git branch --set-upstream-to=origin/x",
                Some(PRIMARY_CHECKOUT),
            ),
            ("git branch --unset-upstream", Some(PRIMARY_CHECKOUT)),
            ("git branch --delete old", Some(PRIMARY_CHECKOUT)),
            ("git branch --move a b", Some(PRIMARY_CHECKOUT)),
            ("git branch -q quiet-new", Some(PRIMARY_CHECKOUT)),
            ("git branch", None),
            ("git branch -a", None),
            ("git branch -vv", None),
            ("git branch -r", None),
            ("git branch --list 'issue/*'", None),
            ("git branch -l 'issue/*'", None),
            ("git branch --contains HEAD", None),
            ("git branch --merged main", None),
            ("git branch --no-merged=main", None),
            ("git branch --show-current", None),
            ("git branch --format '%(refname)'", None),
            ("git merge-base HEAD main", None),
            ("git merge-tree --write-tree a b", None),
        ] {
            assert_eq!(primary_checkout_guard(cmd, &repo, &rule), want, "{cmd}");
        }
        // A linked worktree is not this rule, whatever the command.
        let linked = root.join("nogit");
        std::fs::write(linked.join(".git"), "gitdir: /elsewhere\n").unwrap();
        let rule2 = crate::hook_config::PrimaryRule {
            repos: vec![linked.clone()],
            allow_commands: vec![],
            deny_commits_on: vec![],
        };
        assert_eq!(primary_checkout_guard("git merge x", &linked, &rule2), None);
    }

    /// #2878 E2 (the Go generation's `deny_commits_on`): in a listed primary checkout whose
    /// HEAD is a protected branch, a new commit, revert or cherry-pick is refused — with or
    /// without linked worktrees; other branches, a detached HEAD and `--abort` pass.
    #[test]
    fn commits_on_a_protected_branch_are_refused_in_the_primary_checkout() {
        let (_d, root) = layout();
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let head = |s: &str| std::fs::write(repo.join(".git/HEAD"), s).unwrap();
        head("ref: refs/heads/main\n");
        let rule = crate::hook_config::PrimaryRule {
            repos: vec![repo.clone()],
            allow_commands: vec!["git commit -m release".into()],
            deny_commits_on: vec!["main".into()],
        };
        for (cmd, want) in [
            ("git commit -m x", Some(PROTECTED_BRANCH_COMMIT)),
            (
                "git commit --amend --no-edit",
                Some(PROTECTED_BRANCH_COMMIT),
            ),
            ("git revert abc123", Some(PROTECTED_BRANCH_COMMIT)),
            ("git cherry-pick abc123", Some(PROTECTED_BRANCH_COMMIT)),
            ("git -C . commit -m x", Some(PROTECTED_BRANCH_COMMIT)),
            ("git cherry-pick --abort", None),
            ("git revert --quit", None),
            ("git commit -m release", None),
            ("git status", None),
        ] {
            assert_eq!(primary_checkout_guard(cmd, &repo, &rule), want, "{cmd}");
        }
        head("ref: refs/heads/issue/1-x\n");
        assert_eq!(
            primary_checkout_guard("git commit -m x", &repo, &rule),
            None
        );
        head("0123456789abcdef0123456789abcdef01234567\n");
        assert_eq!(
            primary_checkout_guard("git commit -m x", &repo, &rule),
            None
        );
        // Without the list, commits are not this rule's business.
        head("ref: refs/heads/main\n");
        let no_list = crate::hook_config::PrimaryRule {
            repos: vec![repo.clone()],
            allow_commands: vec![],
            deny_commits_on: vec![],
        };
        assert_eq!(
            primary_checkout_guard("git commit -m x", &repo, &no_list),
            None
        );
        // Not listed: not this rule.
        let unlisted = crate::hook_config::PrimaryRule {
            repos: vec![],
            allow_commands: vec![],
            deny_commits_on: vec!["main".into()],
        };
        assert_eq!(
            primary_checkout_guard("git commit -m x", &repo, &unlisted),
            None
        );
    }

    /// SPEC-20261201-hook-config-refusal-path AC-6 (first raised by the Codex review of #3019):
    /// each of the three constant denials names the file the loader reads
    /// (`~/.moai/hook-config.toml`), then says that the older file `~/.moai/config` takes the
    /// setting while only that file exists, and every home path (`~/`) it names is under
    /// `~/.moai/`.
    #[test]
    fn the_denials_name_the_hook_config_file() {
        for text in [OUTSIDE_PROJECT, PRIMARY_CHECKOUT, PROTECTED_BRANCH_COMMIT] {
            assert!(
                text.contains(
                    "~/.moai/hook-config.toml, or in the older file ~/.moai/config while only that one exists"
                ),
                "{text}"
            );
            assert_eq!(
                text.matches("~/").count(),
                text.matches("~/.moai/").count(),
                "{text}"
            );
        }
    }

    #[test]
    fn writes_into_git_and_credential_paths_are_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let cwd = dir.path();
        let write =
            |path: &str| write_guard("Write", &json!({"file_path": path, "content": "x"}), cwd);
        for path in [
            ".git/config",
            ".git/hooks/pre-commit",
            "/home/u/.ssh/authorized_keys",
            "~/.ssh/config",
            "/home/u/.aws/credentials",
            "/home/u/.config/gcloud/credentials.db",
            "/home/u/.kube/config",
            "/home/u/.gnupg/pubring.kbx",
            "keys/id_ed25519",
            "/home/u/id_rsa",
        ] {
            assert_eq!(write(path), Some(PROTECTED_PATH), "{path}");
        }
        for path in [
            ".gitignore",
            ".github/workflows/ci.yml",
            "src/git/mod.rs",
            "certs/server.pem",
            "keys/id_ed25519.pub",
            "docs/ssh.md",
            "/tmp/scratch/out.txt",
        ] {
            assert_eq!(write(path), None, "{path}");
        }
        for tool in ["Edit", "MultiEdit"] {
            assert_eq!(
                write_guard(tool, &json!({"file_path": ".git/HEAD"}), cwd),
                Some(PROTECTED_PATH)
            );
        }
        assert_eq!(
            write_guard(
                "NotebookEdit",
                &json!({"notebook_path": ".git/x.ipynb"}),
                cwd
            ),
            Some(PROTECTED_PATH)
        );
        assert_eq!(
            write_guard("Read", &json!({"file_path": ".git/config"}), cwd),
            None
        );
    }

    // Creating the symlink fixture uses the Unix API; the resolution logic itself is portable.
    #[cfg(unix)]
    #[test]
    fn a_symlink_into_a_protected_place_is_followed() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("real/.ssh")).unwrap();
        std::os::unix::fs::symlink(root.join("real/.ssh"), root.join("innocent")).unwrap();
        assert_eq!(
            write_guard("Write", &json!({"file_path": "innocent/config"}), &root),
            Some(PROTECTED_PATH)
        );
    }

    #[test]
    fn private_keys_and_github_tokens_in_content_are_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let cwd = dir.path();
        let key = format!(
            "{}{} RSA {}\nMIIB\n",
            "-----",
            "BEGIN",
            concat!("PRIVATE", " KEY-----")
        );
        let ghp = format!("{}{}", "ghp_", "a".repeat(36));
        let pat = format!("{}{}", "github_pat_", "b_".repeat(11));
        for content in [&key, &ghp, &pat] {
            assert_eq!(
                write_guard(
                    "Write",
                    &json!({"file_path": "a.txt", "content": content}),
                    cwd
                ),
                Some(SECRET_CONTENT)
            );
        }
        assert_eq!(
            write_guard(
                "Edit",
                &json!({"file_path": "a.txt", "new_string": key}),
                cwd
            ),
            Some(SECRET_CONTENT)
        );
        assert_eq!(
            write_guard(
                "MultiEdit",
                &json!({"file_path": "a.txt", "edits": [{"new_string": "ok"}, {"new_string": ghp}]}),
                cwd
            ),
            Some(SECRET_CONTENT)
        );
        let short = format!("{}{}", "ghp_", "a".repeat(35));
        let public = format!("{}{} PUBLIC KEY-----", "-----", "BEGIN");
        for content in [
            short.as_str(),
            public.as_str(),
            "token = env_var",
            "use ghp_ prefix",
        ] {
            assert_eq!(
                write_guard(
                    "Write",
                    &json!({"file_path": "a.txt", "content": content}),
                    cwd
                ),
                None,
                "{content}"
            );
        }
    }

    /// A character the shape accepts, for building a value of a given length.
    fn fill_for(shape: &TokenShape) -> char {
        if (shape.accepts)('a') {
            'a'
        } else {
            'A'
        }
    }

    /// SPEC-20261120-secret-token-shapes AC-6 (REQ-1..REQ-6): each shape at its minimum is a
    /// secret and one character short is not. Values are assembled at run time.
    #[test]
    fn access_token_shapes_end_exactly_at_their_minimum() {
        // The expected table is written out here, not read from TOKEN_SHAPES, so a wrong
        // minimum or word-start flag in the table fails this test instead of agreeing with
        // itself. Columns: prefix, minimum length, needs a word start.
        let expected: [(&str, usize, bool); 17] = [
            ("ghp_", 36, false),
            ("github_pat_", 22, false),
            ("gho_", 36, false),
            ("glpat-", 20, false),
            ("sk-", 32, true),
            // SPEC-20261120-secret-project-keys: the minimum counts after the longer prefix.
            ("sk-proj-", 40, true),
            ("sk-svcacct-", 40, true),
            ("sk-admin-", 40, true),
            ("sk-ant-", 40, true),
            ("xoxb-", 10, true),
            ("xoxa-", 10, true),
            ("xoxp-", 10, true),
            ("xoxr-", 10, true),
            ("xoxs-", 10, true),
            ("AKIA", 16, true),
            ("ASIA", 16, true),
            ("ya29.", 20, true),
        ];
        assert_eq!(TOKEN_SHAPES.len(), expected.len());
        for (prefix, min, word_start) in expected {
            let shape = TOKEN_SHAPES
                .iter()
                .find(|s| s.prefix == prefix)
                .unwrap_or_else(|| panic!("{prefix} is missing from TOKEN_SHAPES"));
            assert_eq!(shape.min, min, "{prefix} minimum");
            assert_eq!(shape.word_start, word_start, "{prefix} word-start flag");
        }
        for shape in TOKEN_SHAPES {
            let fill = fill_for(shape);
            let make = |n: usize| format!("k = \"{}{}\"", shape.prefix, fill.to_string().repeat(n));
            assert!(
                carries_secret(&make(shape.min)),
                "{} at its minimum",
                shape.prefix
            );
            assert!(
                !carries_secret(&make(shape.min - 1)),
                "{} one short",
                shape.prefix
            );
        }
    }

    /// AC-6 (REQ-7): a word-start shape counts at the start of the content and after punctuation,
    /// not inside a longer word; the other shapes count inside a word too.
    #[test]
    fn access_token_prefixes_follow_their_word_start_rule() {
        for shape in TOKEN_SHAPES {
            let body = fill_for(shape).to_string().repeat(shape.min);
            let value = format!("{}{body}", shape.prefix);
            assert!(carries_secret(&value), "{} at the start", shape.prefix);
            assert!(
                carries_secret(&format!("-{value}")),
                "{} after punctuation",
                shape.prefix
            );
            assert_eq!(
                carries_secret(&format!("q{value}")),
                !shape.word_start,
                "{} inside a word",
                shape.prefix
            );
            // The word-start rule looks at ASCII letters and digits only (the rule of
            // `secret_shaped`): a non-ASCII letter before the prefix is not a word, so the
            // value still counts. This pins that direction.
            for lead in ["é", "한", "😀"] {
                assert!(
                    carries_secret(&format!("{lead}{value}")),
                    "{} after {lead}",
                    shape.prefix
                );
            }
        }
        for prose in [
            "a task-based plan with a risk-free rollout",
            "the desk-top flow and mask-wearing rules",
        ] {
            assert!(!carries_secret(prose), "{prose}");
        }
    }

    /// AC-6 (REQ-7, REQ-8): the shapes are case-sensitive, a prefix only named in prose is not a
    /// token, and certificates and public keys stay allowed.
    #[test]
    fn access_token_shapes_are_case_sensitive_and_certificates_stay_allowed() {
        for shape in TOKEN_SHAPES {
            let body = fill_for(shape).to_string().repeat(shape.min);
            let swapped = if shape.prefix.chars().any(|c| c.is_ascii_lowercase()) {
                shape.prefix.to_ascii_uppercase()
            } else {
                shape.prefix.to_ascii_lowercase()
            };
            assert!(
                !carries_secret(&format!("{swapped}{body}")),
                "{} other case",
                shape.prefix
            );
            assert!(
                !carries_secret(&format!("the prefix {} is documented", shape.prefix)),
                "{} in prose",
                shape.prefix
            );
        }
        for kind in ["CERTIFICATE", "PUBLIC KEY"] {
            let block = format!("{}{} {kind}{}", "-----", "BEGIN", "-----");
            assert!(!carries_secret(&block), "{kind}");
        }
    }

    #[test]
    fn a_patch_tool_call_is_not_judged_as_a_file_write() {
        let dir = tempfile::TempDir::new().unwrap();
        let cwd = dir.path();
        // The patch format belonged to the retired Codex adapter: no path of it is read.
        for body in [
            "*** Update File: .git/config\n@@\n-a\n+b",
            "*** Add File: /home/u/.ssh/config\n+Host x",
            "garbage",
        ] {
            let patch = json!({"command": format!("*** Begin Patch\n{body}\n*** End Patch")});
            assert_eq!(write_guard("apply_patch", &patch, cwd), None, "{body}");
        }
        // The Claude file-writing tools are judged as before.
        assert_eq!(
            write_guard(
                "Write",
                &json!({"file_path": ".git/config", "content": "x"}),
                cwd
            ),
            Some(PROTECTED_PATH)
        );
    }

    /// SPEC-20261119-enforce-ac-verify-recorded D-2: HEAD's commit is read from files only: the
    /// branch's ref file, else `packed-refs`; a detached HEAD or a value that is not 40 hex
    /// digits gives `None`.
    #[test]
    fn head_sha_reads_ref_files_and_packed_refs() {
        let tmp = tempfile::TempDir::new().unwrap();
        let top = std::fs::canonicalize(tmp.path()).unwrap();
        let git = top.join(".git");
        std::fs::create_dir_all(git.join("refs/heads/spec")).unwrap();
        std::fs::write(git.join("HEAD"), "ref: refs/heads/spec/20261119-x\n").unwrap();
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        assert_eq!(head_sha(&top), None, "no ref yet");
        std::fs::write(
            git.join("packed-refs"),
            format!("# pack-refs with: peeled\n{b} refs/heads/other\n{a} refs/heads/spec/20261119-x\n^{b}\n"),
        )
        .unwrap();
        assert_eq!(head_sha(&top), Some(a.clone()), "packed-refs");
        std::fs::write(git.join("refs/heads/spec/20261119-x"), format!("{b}\n")).unwrap();
        assert_eq!(head_sha(&top), Some(b.clone()), "a ref file wins");
        for bad in ["", "abc", &"g".repeat(40), &"a".repeat(41)] {
            std::fs::write(git.join("refs/heads/spec/20261119-x"), format!("{bad}\n")).unwrap();
            assert_eq!(head_sha(&top), None, "{bad:?}");
        }
        std::fs::write(git.join("HEAD"), format!("{a}\n")).unwrap();
        assert_eq!(head_sha(&top), None, "detached HEAD");
    }

    /// A linked worktree keeps HEAD in its own git folder and the branch in the common one
    /// (`commondir`), with the pointer absolute or relative.
    #[test]
    fn head_sha_follows_a_linked_worktree_to_the_common_folder() {
        let tmp = tempfile::TempDir::new().unwrap();
        let top = std::fs::canonicalize(tmp.path()).unwrap();
        let main = top.join("main/.git");
        std::fs::create_dir_all(main.join("refs/heads/spec")).unwrap();
        let a = "a".repeat(40);
        std::fs::write(main.join("refs/heads/spec/20261119-x"), format!("{a}\n")).unwrap();
        let linked = main.join("worktrees/wt");
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::write(linked.join("HEAD"), "ref: refs/heads/spec/20261119-x\n").unwrap();
        std::fs::write(linked.join("commondir"), "../..\n").unwrap();
        let wt = top.join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        for pointer in [
            format!("gitdir: {}\n", linked.display()),
            "gitdir: ../main/.git/worktrees/wt\n".to_string(),
        ] {
            std::fs::write(wt.join(".git"), &pointer).unwrap();
            assert_eq!(head_sha(&wt), Some(a.clone()), "{pointer}");
        }
        std::fs::remove_file(linked.join("commondir")).unwrap();
        assert_eq!(
            head_sha(&wt),
            None,
            "without commondir the branch is not here"
        );
    }

    /// A `verify:` value gives one command per backtick span (else the whole value), with its
    /// white space collapsed; an empty one and one with an unfilled `<...>` are left out, while a
    /// lone `<` or `>` (a redirection) is not a placeholder.
    #[test]
    fn verify_commands_split_spans_and_leave_out_placeholders() {
        assert_eq!(verify_commands("cargo test"), vec!["cargo test"]);
        assert_eq!(verify_commands("`a  b`; `c`"), vec!["a b", "c"]);
        assert_eq!(
            verify_commands("`<command that checks it>`"),
            Vec::<String>::new()
        );
        assert_eq!(verify_commands("`a`; `<x>`; `c`"), vec!["a", "c"]);
        assert_eq!(verify_commands("   "), Vec::<String>::new());
        assert_eq!(verify_commands("a < b"), vec!["a < b"]);
        assert_eq!(verify_commands("cargo test 2>&1"), vec!["cargo test 2>&1"]);
        assert_eq!(collapse_whitespace(" a \t b\n"), "a b");
    }

    /// SPEC-20261119-ac-verify-recorded-limits REQ-3 (audit N3): the fold follows the shell where
    /// the shell folds. Runs of spaces and tabs outside quotes become one space; a newline (it
    /// ends a command), a no-break space (it is a letter of a word) and everything inside quotes
    /// stay as they are; only the ends lose white space, and an unterminated quote keeps the rest.
    #[test]
    fn collapse_whitespace_keeps_quotes_newlines_and_no_break_spaces() {
        let same = |text: &str| assert_eq!(collapse_whitespace(text), text, "{text:?}");
        let to = |text: &str, want: &str| assert_eq!(collapse_whitespace(text), want, "{text:?}");
        // What folds.
        to("cargo  test\t--test   one", "cargo test --test one");
        to(" \t cargo test \t", "cargo test");
        to("a \t \t b", "a b");
        // The ends take a newline too: it only ends the command.
        to("cargo test --test one\n", "cargo test --test one");
        to("\n\ncargo test --test one \n", "cargo test --test one");
        // What does not fold: a newline in the middle (two commands), a no-break space.
        same("cargo test\n--test one");
        to("cargo test\n  --test one", "cargo test\n --test one");
        same("cargo test\u{a0}--test one");
        same("cargo test\u{a0} --test one");
        same("cargo test --test\u{a0}");
        same("a\r\nb");
        // Quotes keep every run: single, double, an escaped quote inside double quotes.
        same("echo 'a   b'");
        same("echo \"a   b\"");
        same("echo \"a \\\"  b\"");
        to("echo   'a   b'   \"c   d\"  e", "echo 'a   b' \"c   d\" e");
        same("echo 'it'\"'\"'s   here'");
        // A backslash outside quotes keeps the next character (an escaped space is a letter).
        same("a\\ \\ b");
        same("a\\\nb");
        // An unterminated quote keeps the rest, ends included.
        same("echo \"a   b");
        same("echo 'a  ");
        to("  echo \"a  ", "echo \"a  ");
        // Nothing to fold.
        to("", "");
        to(" \t\n ", "");
        same("a");
    }

    /// REQ-4 (audit N4): a command is a placeholder when an UNQUOTED `<words>` stands in it (the
    /// template's `<command that checks it>` and `--spec <id>` are placeholders). A lone `<` or `>`
    /// (a redirection), a heredoc `<<`, a quoted or backslash-escaped `<x>` and a `<` with no `>`
    /// after it are shell syntax and keep the command.
    #[test]
    fn verify_commands_read_shell_syntax_when_they_judge_a_placeholder() {
        let kept = |value: &str, want: &[&str]| {
            assert_eq!(verify_commands(value), want.to_vec(), "{value:?}")
        };
        let left_out =
            |value: &str| assert_eq!(verify_commands(value), Vec::<String>::new(), "{value:?}");
        // Placeholders.
        left_out("`cargo test --test <name>`");
        left_out("`<command that checks it>`");
        left_out("`moai spec check --spec <id> --project .`");
        left_out("`cargo test 2>&1 | tee <log>`");
        left_out("`cargo test --test <name_1.v2>`");
        kept("`a`; `<x>`; `c`", &["a", "c"]);
        // Shell syntax, not placeholders.
        kept("`cat < in.txt > out.txt`", &["cat < in.txt > out.txt"]);
        kept("`cat <in.txt`", &["cat <in.txt"]);
        kept(
            "`cargo test > out.txt 2>&1`",
            &["cargo test > out.txt 2>&1"],
        );
        kept("`cat <<EOF`", &["cat <<EOF"]);
        kept("`echo a<b`; `c`", &["echo a<b", "c"]);
        // Quoted or escaped.
        kept("`grep -c \"<x>\" file`", &["grep -c \"<x>\" file"]);
        kept("`grep -c '<x>' file`", &["grep -c '<x>' file"]);
        kept("`echo \"<a b>\"`", &["echo \"<a b>\""]);
        kept("`echo \\<x\\>`", &["echo \\<x\\>"]);
        // A quoted placeholder next to a real one: the real one still leaves the command out.
        left_out("`grep \"<x>\" <file>`");
        // The value without backticks is judged the same way.
        left_out("cargo test --test <name>");
        kept("grep -c '<x>' file", &["grep -c '<x>' file"]);
    }

    /// REQ-6 (audit N6): HEAD, the branch's ref file, `commondir`, a `.git` pointer file and
    /// `packed-refs` are read only when they are regular files within a bound (4 KiB for the
    /// small ones, 8 MiB for `packed-refs`; N reads, N + 1 does not) and a FIFO in any of those
    /// places never makes the read wait.
    #[cfg(unix)]
    #[test]
    fn head_sha_reads_regular_files_up_to_a_bound_and_never_waits_on_a_fifo() {
        const SMALL: usize = 4096;
        const PACKED: usize = 8 * 1024 * 1024;
        let sha = "a".repeat(40);
        let name = "spec/20261119-x";
        let padded = |text: &str, total: usize| {
            let mut out = text.to_string();
            out.push_str(&"\n".repeat(total - out.len()));
            out
        };
        // A fresh work tree whose branch is only in `packed-refs` unless a case adds the ref file.
        let tree = || {
            let tmp = tempfile::TempDir::new().unwrap();
            let top = std::fs::canonicalize(tmp.path()).unwrap();
            let git = top.join(".git");
            std::fs::create_dir_all(git.join("refs/heads/spec")).unwrap();
            std::fs::write(git.join("HEAD"), format!("ref: refs/heads/{name}\n")).unwrap();
            (tmp, top, git)
        };
        let sha_line = format!("{sha}\n");
        // HEAD: exactly 4096 bytes reads, 4097 does not.
        let (_t, top, git) = tree();
        std::fs::write(git.join("refs/heads").join(name), &sha_line).unwrap();
        let head = format!("ref: refs/heads/{name}");
        std::fs::write(git.join("HEAD"), padded(&head, SMALL)).unwrap();
        assert_eq!(head_sha(&top), Some(sha.clone()), "HEAD of 4096 bytes");
        std::fs::write(git.join("HEAD"), padded(&head, SMALL + 1)).unwrap();
        assert_eq!(head_sha(&top), None, "HEAD of 4097 bytes");
        // The branch's ref file: 4096 reads; 4097 is not trusted and packed-refs is not asked.
        let (_t, top, git) = tree();
        std::fs::write(
            git.join("packed-refs"),
            format!("{} refs/heads/{name}\n", "b".repeat(40)),
        )
        .unwrap();
        std::fs::write(git.join("refs/heads").join(name), padded(&sha, SMALL)).unwrap();
        assert_eq!(head_sha(&top), Some(sha.clone()), "ref file of 4096 bytes");
        std::fs::write(git.join("refs/heads").join(name), padded(&sha, SMALL + 1)).unwrap();
        assert_eq!(head_sha(&top), None, "ref file of 4097 bytes");
        // packed-refs: exactly 8 MiB reads, one byte more does not.
        let (_t, top, git) = tree();
        let entry = format!("{sha} refs/heads/{name}\n");
        std::fs::write(git.join("packed-refs"), padded(&entry, PACKED)).unwrap();
        assert_eq!(head_sha(&top), Some(sha.clone()), "packed-refs of 8 MiB");
        std::fs::write(git.join("packed-refs"), padded(&entry, PACKED + 1)).unwrap();
        assert_eq!(head_sha(&top), None, "packed-refs of 8 MiB + 1");
        // A `.git` pointer file and a `commondir` of 4096 / 4097 bytes.
        let tmp = tempfile::TempDir::new().unwrap();
        let top = std::fs::canonicalize(tmp.path()).unwrap();
        let main = top.join("main/.git");
        std::fs::create_dir_all(main.join("refs/heads/spec")).unwrap();
        std::fs::write(main.join("refs/heads").join(name), &sha_line).unwrap();
        let linked = main.join("worktrees/wt");
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::write(linked.join("HEAD"), format!("ref: refs/heads/{name}\n")).unwrap();
        let wt = top.join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        let pointer = format!("gitdir: {}", linked.display());
        std::fs::write(linked.join("commondir"), padded("../..", SMALL)).unwrap();
        std::fs::write(wt.join(".git"), padded(&pointer, SMALL)).unwrap();
        assert_eq!(
            head_sha(&wt),
            Some(sha.clone()),
            "pointer and commondir of 4096 bytes"
        );
        std::fs::write(wt.join(".git"), padded(&pointer, SMALL + 1)).unwrap();
        assert_eq!(head_sha(&wt), None, "pointer of 4097 bytes");
        std::fs::write(wt.join(".git"), padded(&pointer, SMALL)).unwrap();
        std::fs::write(linked.join("commondir"), padded("../..", SMALL + 1)).unwrap();
        assert_eq!(head_sha(&wt), None, "commondir of 4097 bytes");

        // A FIFO where a file is read never makes the read wait: each read runs in a thread and
        // must come back in seconds with no answer.
        let mkfifo = |path: &Path| {
            let c = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
            assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0, "{path:?}");
        };
        let answers_without_waiting = |top: &Path, what: &str| {
            let (tx, rx) = std::sync::mpsc::channel();
            let top = top.to_path_buf();
            std::thread::spawn(move || {
                let _ = tx.send(head_sha(&top));
            });
            let got = rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap_or_else(|_| panic!("{what}: head_sha waited on a FIFO"));
            assert_eq!(got, None, "{what}");
        };
        let (_t, top, git) = tree();
        std::fs::remove_file(git.join("HEAD")).unwrap();
        mkfifo(&git.join("HEAD"));
        answers_without_waiting(&top, "HEAD is a FIFO");
        let (_t, top, git) = tree();
        mkfifo(&git.join("refs/heads").join(name));
        answers_without_waiting(&top, "the ref file is a FIFO");
        let (_t, top, git) = tree();
        mkfifo(&git.join("packed-refs"));
        answers_without_waiting(&top, "packed-refs is a FIFO");
        let tmp = tempfile::TempDir::new().unwrap();
        let top = std::fs::canonicalize(tmp.path()).unwrap();
        mkfifo(&top.join(".git"));
        answers_without_waiting(&top, ".git is a FIFO");
        // With the ref file in place, a missing `commondir` would answer; a FIFO there must not.
        let (_t, top, git) = tree();
        std::fs::write(git.join("refs/heads").join(name), &sha_line).unwrap();
        assert_eq!(
            head_sha(&top),
            Some(sha.clone()),
            "no commondir: the ref file answers"
        );
        mkfifo(&git.join("commondir"));
        answers_without_waiting(&top, "commondir is a FIFO");
        // A symlink to a FIFO is a FIFO too.
        let (_t, top, git) = tree();
        std::fs::remove_file(git.join("HEAD")).unwrap();
        mkfifo(&top.join("pipe"));
        std::os::unix::fs::symlink(top.join("pipe"), git.join("HEAD")).unwrap();
        answers_without_waiting(&top, "HEAD is a symlink to a FIFO");
    }

    /// `$$` is the process id and a quote after it is a plain one, so no ANSI-C word starts there,
    /// and none inside an open `${…}`; only an unpaired last `$` before a quote starts one.
    #[test]
    fn an_ansi_c_word_starts_at_an_unpaired_dollar_outside_braces() {
        let spans = |line: &str| without_unrun_text(line, false, true).quoted.len();
        for line in [
            "echo $$'\\'; git commit -m x; echo ''",
            "echo $$'\\'$(git commit -m x)''",
            "echo $$'\\'; echo ' # '; git commit -m x",
            "echo $$$$'\\'; git commit -m x; echo ''",
            "echo ${x:-$'\\''}; git commit -m x",
        ] {
            assert_eq!(spans(line), 0, "{line}");
        }
        for line in [
            "echo $'\\''; git commit -m x; echo \\'",
            "echo $$$'\\''; git commit -m x",
            "echo \\$$'\\''; git commit -m x",
            "echo ${x}$'\\''; git commit -m x",
        ] {
            assert_eq!(spans(line), 1, "{line}");
        }
    }

    // ---- SPEC-20261210-card-check-actions REQ-3: the lane's one push -------------------------

    fn lane_verdict(command: &str) -> Option<&'static str> {
        lane_push_verdict(command, || true)
    }

    /// REQ-7: a lane's candidate push needs the Actions setting; the setting is asked only for a
    /// lane's push that the candidate rule passed, and the other refusals keep their text.
    #[test]
    fn lane_candidate_push_needs_the_actions_setting() {
        let candidate = "git push origin HEAD:candidate/c-1";
        assert_eq!(
            lane_push_verdict_with(candidate, || true, || false),
            Some(LANE_PUSH_LOCAL)
        );
        assert_eq!(lane_push_verdict_with(candidate, || true, || true), None);
        // Not a lane: the setting is never read.
        assert_eq!(
            lane_push_verdict_with(candidate, || false, || panic!("setting read")),
            None
        );
        // Another push stays the candidate rule's refusal, before the setting is read.
        assert_eq!(
            lane_push_verdict_with(
                "git push origin HEAD:NeXT",
                || true,
                || { panic!("setting read") }
            ),
            Some(LANE_PUSH)
        );
        assert!(LANE_PUSH_LOCAL.contains("work_flow.card_check"));
    }

    #[test]
    fn lane_push_allows_the_plain_candidate_push() {
        for line in [
            "git push origin HEAD:candidate/C-960-0123456789ab-from-fedcba098765",
            "git push origin HEAD:refs/heads/candidate/C-960-x",
            "git push --porcelain origin HEAD:candidate/C-960-x",
            "git push -u origin candidate/C-960-x",
            "git push origin candidate/C-960-x",
            "git -C /tmp/work push origin HEAD:candidate/C-960-x",
            "git push --dry-run -v origin HEAD:candidate/a HEAD:candidate/b",
            "git push origin HEAD:candidate/a && git status",
        ] {
            assert_eq!(lane_verdict(line), None, "{line}");
        }
    }

    #[test]
    fn lane_push_refuses_every_other_branch() {
        for line in [
            "git push origin HEAD:NeXT",
            "git push origin NeXT",
            "git push origin HEAD:v4",
            "git push origin HEAD:main",
            "git push origin HEAD:release/v4.2650.0",
            "git push origin HEAD:spec/card-check-actions-20261210",
            "git push origin HEAD",
            "git push origin",
            "git push",
            "git push origin HEAD:candidate/",
            "git push origin HEAD:candidate",
            "git push origin HEAD:xcandidate/a",
            "git push origin HEAD:candidate/a HEAD:NeXT",
            "echo done; git push origin HEAD:NeXT",
            "cd sub && git push origin HEAD:release/v4",
        ] {
            assert_eq!(lane_verdict(line), Some(LANE_PUSH), "{line}");
        }
    }

    #[test]
    fn lane_push_refuses_force_deletion_tags_and_unlisted_options() {
        for line in [
            "git push --force origin HEAD:candidate/a",
            "git push -f origin HEAD:candidate/a",
            "git push --force-with-lease origin HEAD:candidate/a",
            "git push origin +HEAD:candidate/a",
            "git push origin +candidate/a",
            "git push --delete origin candidate/a",
            "git push -d origin candidate/a",
            "git push origin :candidate/a",
            "git push --tags origin HEAD:candidate/a",
            "git push --follow-tags origin HEAD:candidate/a",
            "git push --mirror origin",
            "git push --all origin",
            "git push --prune origin HEAD:candidate/a",
            "git push --no-verify origin HEAD:candidate/a",
            "git push --atomic origin HEAD:candidate/a",
            "git push -qv origin HEAD:candidate/a",
            "git push --porc origin HEAD:candidate/a",
            "git push --receive-pack=evil origin HEAD:candidate/a",
            "git push -o ci.skip origin HEAD:candidate/a",
        ] {
            assert_eq!(lane_verdict(line), Some(LANE_PUSH), "{line}");
        }
    }

    #[test]
    fn lane_push_refuses_other_remotes_globals_and_unreadable_names() {
        for line in [
            "git push upstream HEAD:candidate/a",
            "git push https://example.invalid/r.git HEAD:candidate/a",
            "git push ../other HEAD:candidate/a",
            "git -c push.default=matching push origin HEAD:candidate/a",
            "git --git-dir=/x push origin HEAD:candidate/a",
            "git push origin HEAD:candidate/*",
            "git push origin 'HEAD:candidate/$X'",
            "git push origin HEAD:candidate/a..b",
            "git push origin HEAD:candidate/a//b",
            "git push origin HEAD:candidate/a.lock",
            "git push origin HEAD:candidate/a/",
            "git push origin ^HEAD:candidate/a",
        ] {
            assert_eq!(lane_verdict(line), Some(LANE_PUSH), "{line}");
        }
    }

    #[test]
    fn lane_push_judges_only_lane_sessions_and_only_pushes() {
        // A session that is no lane is not judged by this rule, whatever it pushes.
        assert_eq!(
            lane_push_verdict("git push origin HEAD:NeXT", || false),
            None
        );
        // A line with no push never asks the registry.
        for line in [
            "git status",
            "git commit -m x",
            "echo git push origin HEAD:NeXT",
            "ls",
        ] {
            let got = lane_push_verdict(line, || panic!("the registry was read for {line:?}"));
            assert_eq!(got, None, "{line}");
        }
        // The wrapper finds no lane entry for a session id the registry does not hold.
        let dir = tempfile::tempdir().unwrap();
        let mut init = std::process::Command::new(crate::program::resolve("git"));
        crate::identity::scrub_git_env(&mut init);
        let init = init
            .args(["init", "-q"])
            .arg(dir.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .status()
            .unwrap();
        assert!(init.success());
        let ids = vec!["00000000-0000-4000-8000-000000000000".to_string()];
        assert_eq!(
            lane_push_guard("git push origin HEAD:NeXT", dir.path(), &ids),
            None
        );
        // Fail closed: no readable project under the folder is a lane's push, not no lane.
        let bare = tempfile::tempdir().unwrap();
        assert!(lane_push_guard("git push origin HEAD:NeXT", bare.path(), &ids).is_some());
        // A session with no id is never judged.
        assert_eq!(
            lane_push_guard("git push origin HEAD:NeXT", bare.path(), &[]),
            None
        );
    }

    #[test]
    fn lane_push_refuses_git_config_and_repository_variables() {
        for line in [
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=remote.origin.pushurl GIT_CONFIG_VALUE_0=x git push origin HEAD:candidate/c-1",
            "GIT_DIR=/elsewhere git push origin HEAD:candidate/c-1",
            "GIT_CONFIG_PARAMETERS=\"'push.default=matching'\" git push origin HEAD:candidate/c-1",
        ] {
            assert!(lane_push_verdict(line, || true).is_some(), "{line}");
            assert!(lane_push_verdict(line, || false).is_none(), "{line}");
        }
        assert!(
            lane_push_verdict("git push origin HEAD:candidate/c-1", || true).is_none(),
            "the plain candidate push stays allowed"
        );
    }
}
