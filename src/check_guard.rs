//! `check-guard` (C-97, SPEC-20261119-check-guard; ported from tools/check_guard.py by
//! SPEC-20261210-rust-check-guard): a pull request cannot weaken the checks that judge it.
//!
//! Reads the protected check paths from the JSON list the caller names with `--list` —
//! always the BASE checkout's copy, which `.github/workflows/check-guard.yml` hands over
//! after checking out `github.event.pull_request.base.sha`, so a PR can never read or
//! weaken the list it is judged by. The pull request's changed paths arrive as one file,
//! one path per line, with rename old names (`previous_filename`) and deletions already
//! included.
//!
//! The verdict rides stdout as the bare JSON line the Python checker printed (the raw
//! command, not an envelope op — the CI job consumes the exit code and the summary
//! file), and a Markdown summary goes to the `--summary` file. Exits 0 (pass) or 1
//! (fail or fail-safe); option errors are usage, exit 2 (#3223 B1 contract). Fail-safe
//! mirrors tools/ci_scope.py: a broken list, an unreadable file list or body never
//! passes.
//!
//! Enforcement (SPEC D1): protected paths changed + the body declaring exactly
//! `audit-tier: 2` passes; a missing or lower declaration fails with `declare
//! audit-tier: 2`. The `self-modifying check` label is evidence, not enforcement: its
//! `gh` calls go through the runner seam, and a label failure is recorded without
//! flipping the verdict.

use std::path::{Path, PathBuf};

pub const LABEL_DESCRIPTION: &str =
    "changes a protected check path; judged by the base branch list";

/// The `gh` seam the tests replace (no network in tests): one invocation's arguments in,
/// its exit code and combined stdout+stderr out.
pub type GhRunner<'a> = &'a dyn Fn(&[String]) -> (i32, String);

/// The command's options, exactly the Python checker's argument set.
pub struct Options {
    /// The base checkout's protected_checks.json.
    pub list: PathBuf,
    /// Changed paths, one per line (old and new names).
    pub files: PathBuf,
    /// The pull request body text.
    pub body: PathBuf,
    /// Markdown summary path (the check-run summary); optional.
    pub summary: Option<PathBuf>,
    /// PR number, for the label; optional.
    pub pr: Option<String>,
    /// owner/name, for the label; optional.
    pub repo: Option<String>,
    /// Label name; given with `--pr` and `--repo`; optional.
    pub label: Option<String>,
}

/// The verdict object, the Python checker's JSON fields in its order.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Verdict {
    /// `pass` or `fail`.
    pub verdict: String,
    /// Whether any protected path changed.
    pub protected: bool,
    /// The changed paths that matched a protected entry, first occurrence first.
    pub protected_paths: Vec<String>,
    /// The `audit-tier:` the body declares, or `null`.
    pub declared_tier: Option<u8>,
    /// The reasons the summary also carries.
    pub reasons: Vec<String>,
    /// `attempted`, `failed` or `skipped`.
    pub label: String,
    /// `gh`'s own words when the label failed.
    pub label_detail: Option<String>,
}

/// What one run leaves for the caller: the bare JSON line for stdout (nothing on a
/// fail-safe — the Python checker printed nothing there either), the optional summary
/// write, the optional usage line, and the exit code.
pub struct Outcome {
    /// The bare JSON verdict line, absent on a fail-safe or a usage error.
    pub stdout: Option<String>,
    /// The summary write: path and text. A write failure changes nothing — the stdout
    /// verdict stays authoritative.
    pub summary: Option<(PathBuf, String)>,
    /// The usage line a usage error prints on stdout.
    pub usage: Option<String>,
    /// 0 on pass, 1 on fail or fail-safe, 2 on usage.
    pub exit: i32,
}

/// The `audit-tier:` the body declares, with the line grammar the Python checker used:
/// among the first 10 lines the first starting with `audit-tier:` decides; it must read
/// `audit-tier: ` + 0/1/2 followed by end of line or a space. Anything else is `None`.
/// The marker is `audit-tier` only — narrower than `gate::parse_body_tier`, which also
/// reads `review-tier:` for the merge gate; the CI guard judges the CI declaration.
fn declared_tier(body: Option<&str>) -> Option<u8> {
    let body = body?;
    for raw in body.lines().take(10) {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if !line.starts_with("audit-tier:") {
            continue;
        }
        let rest = line.strip_prefix("audit-tier: ").unwrap_or("");
        let mut chars = rest.chars();
        let tier = match chars.next()? {
            '0' => 0,
            '1' => 1,
            '2' => 2,
            _ => return None,
        };
        return matches!(chars.next(), None | Some(' ')).then_some(tier);
    }
    None
}

/// One protected entry against one path: `/**` is a folder prefix (checked first — it
/// contains `*`), an entry with `*` is a whole-path glob (a `*` matches any run of
/// characters, `/` included, the way Python's fnmatchcase translated it), the rest are
/// exact names.
fn entry_matches(entry: &str, path: &str) -> bool {
    if let Some(prefix) = entry.strip_suffix("/**") {
        return path.starts_with(prefix);
    }
    if entry.contains('*') {
        return glob_match(entry, path);
    }
    path == entry
}

/// `fnmatch.fnmatchcase` for patterns whose only wildcard is `*`: the parts around the
/// stars must appear in order — first as a prefix, last as a suffix, the middle ones in
/// order between them.
fn glob_match(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
        return false;
    };
    let mut at = match text.strip_prefix(first) {
        Some(rest) => rest,
        None => return false,
    };
    if parts.len() == 1 {
        return at.is_empty();
    }
    for middle in &parts[1..parts.len() - 1] {
        match at.find(middle) {
            Some(pos) => at = &at[pos + middle.len()..],
            None => return false,
        }
    }
    at.ends_with(last)
}

/// The protected entries, or `None` when the list is missing or broken (fail safe).
fn load_list(path: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let data: serde_json::Value = serde_json::from_str(&text).ok()?;
    let entries = data.get("protected")?;
    let entries = entries.as_array()?;
    if entries
        .iter()
        .all(|e| e.as_str().is_some_and(|s| !s.is_empty()))
    {
        Some(
            entries
                .iter()
                .map(|e| e.as_str().unwrap_or_default().to_string())
                .collect(),
        )
    } else {
        None
    }
}

/// The changed paths, or the reason they are unusable (fail safe on empty, unreadable
/// or control-character input). Empty lines are ignored: the workflow's jq step lets an
/// absent `previous_filename` through as nothing.
fn load_paths(path: &Path) -> Result<Vec<String>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|_| "the file list could not be read".to_string())?;
    let paths: Vec<String> = text
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    if paths.is_empty() {
        return Err("the file list is empty".into());
    }
    for line in &paths {
        // The Python checker refused code points below 32 and 127; a C1 byte (128..159)
        // stays allowed, so the refusal set is exactly the same.
        if line.chars().any(|ch| {
            let code = ch as u32;
            code < 32 || code == 127
        }) {
            return Err("a changed path is not readable text; failing safe".into());
        }
    }
    Ok(paths)
}

fn load_body(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Create the label if needed, then add it to the PR. Returns (state, detail):
/// `attempted`, `failed` or `skipped`; a failure detail carries gh's own words.
fn attempt_label(runner: GhRunner, opts: &Options) -> (String, Option<String>) {
    let (Some(label), Some(pr), Some(repo)) = (
        opts.label.as_deref(),
        opts.pr.as_deref(),
        opts.repo.as_deref(),
    ) else {
        return ("skipped".into(), None);
    };
    let (code, out) = runner(&[
        "label".into(),
        "create".into(),
        label.into(),
        "--repo".into(),
        repo.into(),
        "--force".into(),
        "--color".into(),
        "D93F0B".into(),
        "--description".into(),
        LABEL_DESCRIPTION.into(),
    ]);
    if code != 0 && !out.contains("already_exists") {
        return ("failed".into(), Some(out.trim().to_string()));
    }
    let (code, out) = runner(&[
        "pr".into(),
        "edit".into(),
        pr.into(),
        "--repo".into(),
        repo.into(),
        "--add-label".into(),
        label.into(),
    ]);
    if code != 0 {
        return ("failed".into(), Some(out.trim().to_string()));
    }
    ("attempted".into(), None)
}

/// The Markdown summary text, skipped when `--summary` is absent (it is optional).
fn summary_text(verdict: &Verdict) -> String {
    let mut lines = vec!["## check-guard".to_string(), String::new()];
    lines.push(format!("verdict: **{}**", verdict.verdict));
    for reason in &verdict.reasons {
        lines.push(format!("- {reason}"));
    }
    if verdict.protected_paths.is_empty() {
        lines.push("- no protected path changed".to_string());
    } else {
        lines.push("- protected paths changed:".to_string());
        for changed in &verdict.protected_paths {
            lines.push(format!("  - `{changed}`"));
        }
    }
    match verdict.declared_tier {
        None => lines.push("- declared tier: none".to_string()),
        Some(tier) => lines.push(format!("- declared tier: {tier}")),
    }
    lines.push(format!("- label `self-modifying check`: {}", verdict.label));
    if let Some(detail) = &verdict.label_detail {
        lines.push(format!("  - gh: {detail}"));
    }
    lines.push(String::new());
    lines.push(
        "A protected-path change needs `audit-tier: 2` in the pull request body's first"
            .to_string(),
    );
    lines.push(
        " ten lines; the list is read from the base branch (SPEC-20261119-check-guard)."
            .to_string(),
    );
    lines.join("\n")
}

/// The fail-safe: no verdict, nothing on stdout, the reason in the summary, exit 1.
fn fail_safe(summary_path: Option<&Path>, reason: &str) -> Outcome {
    let verdict = Verdict {
        verdict: "fail".into(),
        protected: false,
        protected_paths: Vec::new(),
        declared_tier: None,
        reasons: vec![reason.to_string()],
        label: "skipped".into(),
        label_detail: None,
    };
    Outcome {
        stdout: None,
        summary: summary_path.map(|p| (p.to_path_buf(), summary_text(&verdict))),
        usage: None,
        exit: 1,
    }
}

/// One run of the guard, the Python checker's `main` function by function. `runner` is
/// the `gh` seam; the real command wires a child-process runner, the tests a recorder.
pub fn run(opts: &Options, runner: GhRunner) -> Outcome {
    // The label options travel together (the Python checker's usage check, exit 2).
    if opts.pr.is_some() != opts.repo.is_some()
        || (opts.label.is_some() && !(opts.pr.is_some() && opts.repo.is_some()))
    {
        return Outcome {
            stdout: None,
            summary: None,
            usage: Some(
                "usage: --label needs both --pr and --repo (and --repo needs --pr); \
                 nothing was judged"
                    .into(),
            ),
            exit: 2,
        };
    }

    let Some(entries) = load_list(&opts.list) else {
        return fail_safe(
            opts.summary.as_deref(),
            "the protected list could not be read",
        );
    };
    let paths = match load_paths(&opts.files) {
        Ok(paths) => paths,
        Err(reason) => return fail_safe(opts.summary.as_deref(), &reason),
    };
    let Some(body) = load_body(&opts.body) else {
        return fail_safe(
            opts.summary.as_deref(),
            "the pull request body could not be read",
        );
    };

    let mut protected_paths: Vec<String> = Vec::new();
    for path in &paths {
        if entries.iter().any(|e| entry_matches(e, path)) && !protected_paths.contains(path) {
            protected_paths.push(path.clone());
        }
    }
    let declared = declared_tier(Some(body.as_str()));

    let (verdict_word, reasons) = if protected_paths.is_empty() {
        ("pass", vec!["no protected path changed".to_string()])
    } else if declared == Some(2) {
        (
            "pass",
            vec!["protected paths changed and audit-tier: 2 is declared".to_string()],
        )
    } else {
        (
            "fail",
            vec![format!(
                "declare audit-tier: 2 — a protected check path changed and the body {}",
                match declared {
                    None => "declares no audit-tier".to_string(),
                    Some(tier) => format!("declares audit-tier: {tier}"),
                }
            )],
        )
    };

    let (label_state, label_detail) = attempt_label(runner, opts);
    let verdict = Verdict {
        verdict: verdict_word.to_string(),
        protected: !protected_paths.is_empty(),
        protected_paths,
        declared_tier: declared,
        reasons,
        label: label_state,
        label_detail,
    };
    let text = serde_json::to_string(&verdict).expect("the verdict serializes");
    Outcome {
        stdout: Some(text),
        summary: opts
            .summary
            .as_deref()
            .map(|p| (p.to_path_buf(), summary_text(&verdict))),
        usage: None,
        exit: if verdict.verdict == "pass" { 0 } else { 1 },
    }
}
