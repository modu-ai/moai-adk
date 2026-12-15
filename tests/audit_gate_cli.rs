//! SPEC-20261117-audit-gate AC-1/AC-2: `audit-gate` decides from a recorded input on stdin (no
//! network) whether a PR head has the audit its tier needs, and `--require-pass` turns anything
//! but `pass` into a failed run, the CI job's exit code.

mod common;

// The workflow-step test runs the gate under a unix shell with /usr/bin/jq (decision 137 B);
// its helpers are gated with it.
#[cfg(unix)]
use common::CleanEnv;
use serde_json::{json, Value};
#[cfg(unix)]
use std::fs;
use std::process::{Command, Output, Stdio};

const H: &str = "1111111111111111111111111111111111111111";
const OLD: &str = "2222222222222222222222222222222222222222";
const B: &str = "3333333333333333333333333333333333333333";

/// A documentation path of the fixture, built at run time so the docs-path scan of
/// `tools/ci_scope.py` does not read it as a repository document.
fn doc() -> String {
    format!("{}/n.md", "docs")
}

fn run(input: &Value, extra: &[&str]) -> Output {
    let home = tempfile::TempDir::new().unwrap();
    let mut child = Command::new(crate::common::MOAI_BIN)
        .arg("audit-gate")
        .args(extra)
        .env("HOME", home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, input.to_string().as_bytes());
    child.wait_with_output().unwrap()
}

fn decide(input: &Value) -> Value {
    let out = run(input, &[]);
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["ok"], json!(true), "{v}");
    v["result"].clone()
}

fn verdict(id: u64, head: &str, word: &str, lane: &str) -> Value {
    json!({"id": id, "author_association": "MEMBER",
           "body": format!("AUDIT #9 (x) head {head} base {B} — verdict: {word}\n\n감사: {lane}\n")})
}

fn input(tier: u8, files: &[String], sessions: &[&str], comments: Vec<Value>) -> Value {
    let messages: Vec<String> = sessions
        .iter()
        .map(|s| format!("feat: x\n\nMoai-Spec: SPEC-1\nMoai-Session: {s}\n"))
        .collect();
    json!({"schema_version": 1, "pr": 9, "head": H,
           "body": format!("audit-tier: {tier} reason\n\nbody"),
           "files": files, "commit_messages": messages, "comments": comments})
}

#[test]
fn each_tier_reads_the_verdicts_it_needs() {
    let docs = vec![doc()];
    let src = vec!["src/a.rs".to_string()];
    // Tier 0: no verdict is a pass; a posted FAIL stops it until the same auditor passes.
    assert_eq!(decide(&input(0, &docs, &[], vec![]))["state"], "pass");
    let fail = verdict(5, OLD, "FAIL", "agent-7");
    let r = decide(&input(0, &docs, &[], vec![fail.clone()]));
    assert_eq!(
        (r["state"].clone(), r["rule"].clone()),
        (json!("fail"), json!("open-fail"))
    );
    let cleared = vec![fail.clone(), verdict(6, H, "PASS", "agent-7")];
    assert_eq!(decide(&input(0, &docs, &[], cleared))["state"], "pass");
    let other = vec![fail, verdict(6, H, "PASS", "agent-8")];
    assert_eq!(decide(&input(0, &docs, &[], other))["state"], "fail");
    // Audit B2: a PASS posted before the FAIL (ids 200 then 300, same auditor) clears nothing.
    let earlier = vec![
        verdict(200, H, "PASS", "agent-7"),
        verdict(300, H, "FAIL", "agent-7"),
    ];
    let r = decide(&input(0, &docs, &[], earlier));
    assert_eq!(
        (r["state"].clone(), r["rule"].clone()),
        (json!("fail"), json!("open-fail")),
        "{r}"
    );

    // Tier 1 and 2: a PASS on exactly this head by a lane that wrote no commit.
    for tier in [1, 2] {
        let pass = vec![verdict(5, H, "PASS", "agent-7")];
        let r = decide(&input(tier, &src, &["agent-1"], pass.clone()));
        assert_eq!(r["state"], "pass", "{r}");
        assert_eq!(r["tier"], json!(tier));
        assert_eq!(r["cites_run_checked"], json!(false));
        let r = decide(&input(tier, &src, &["agent-7"], pass.clone()));
        assert_eq!(r["state"], "missing", "{r}");
        let r = decide(&input(tier, &src, &[], pass));
        assert_eq!(r["rule"], "authors", "{r}");
        let r = decide(&input(
            tier,
            &src,
            &["agent-1"],
            vec![verdict(5, OLD, "PASS", "agent-7")],
        ));
        assert_eq!(r["rule"], "pass-on-head", "{r}");
    }
    // A `.github/` path is tier 2 whatever the body says.
    let r = decide(&input(0, &[".github/workflows/x.yml".into()], &[], vec![]));
    assert_eq!(
        (r["state"].clone(), r["tier"].clone()),
        (json!("missing"), json!(2))
    );
}

#[test]
fn a_rename_of_a_tier_2_path_is_judged_by_its_old_name() {
    // The collector folds previous_filename into files (the recorded-transport fixture in
    // src/audit_gate.rs proves the folding); this pins the judgment the CLI then makes:
    // a tier 2 rule file renamed under docs/ stays tier 2 whatever the body declares.
    // Built at run time so the CI scope's docs-path scan does not read the fixture's new
    // name as a reference to a repository document (the file does not exist).
    let new_name = format!("{}/local-check.md", "docs");
    let files = vec![new_name, "tools/local_check.sh".to_string()];
    let r = decide(&input(
        0,
        &files,
        &["agent-1"],
        vec![verdict(5, H, "PASS", "agent-7")],
    ));
    assert_eq!(r["tier"], json!(2), "{r}");
    assert_eq!(r["state"], "pass", "{r}");
}

#[test]
fn a_comment_by_a_non_member_is_not_read() {
    let mut forged = verdict(5, H, "PASS", "agent-7");
    forged["author_association"] = json!("NONE");
    let r = decide(&input(1, &["src/a.rs".into()], &["agent-1"], vec![forged]));
    assert_eq!(r["state"], "missing", "{r}");
    let mut forged_fail = verdict(5, H, "FAIL", "agent-7");
    forged_fail["author_association"] = json!("CONTRIBUTOR");
    assert_eq!(
        decide(&input(0, &[doc()], &[], vec![forged_fail]))["state"],
        "pass"
    );
}

#[test]
fn require_pass_fails_the_run_unless_it_passes() {
    let src = vec!["src/a.rs".to_string()];
    let ok = run(
        &input(
            1,
            &src,
            &["agent-1"],
            vec![verdict(5, H, "PASS", "agent-7")],
        ),
        &["--require-pass"],
    );
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let missing = run(&input(1, &src, &["agent-1"], vec![]), &["--require-pass"]);
    assert_eq!(missing.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&missing.stdout).unwrap();
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(v.to_string().contains("audit gate missing"), "{v}");
    // A malformed input is refused, not passed.
    let bad = run(&json!({"schema_version": 1}), &["--require-pass"]);
    assert_eq!(bad.status.code(), Some(1));
    let r = decide(&json!({"schema_version": 2, "pr": 9, "head": H, "body": "", "comments": []}));
    assert_eq!(r["state"], "fail", "{r}");
}

/// Card C-95 (SPEC-20261119-leader-auditor-verdict) AC-2: the pass and fail decisions name the
/// comment that decided them, and the CI workflow posts the `moai/audit` commit status itself —
/// `statuses: write`, success on pass, failure otherwise, on the head the job judged.
#[test]
fn the_result_names_the_comment_and_the_workflow_posts_the_status() {
    let src = vec!["src/a.rs".to_string()];
    let r = decide(&input(
        1,
        &src,
        &["agent-1"],
        vec![verdict(5, H, "PASS", "agent-7")],
    ));
    assert_eq!(r["comment"], json!(5), "{r}");
    let r = decide(&input(
        0,
        &[doc()],
        &[],
        vec![verdict(6, OLD, "FAIL", "agent-7")],
    ));
    assert_eq!(r["comment"], json!(6), "{r}");
    let r = decide(&input(0, &[doc()], &[], vec![]));
    assert!(r["comment"].is_null(), "{r}");
    let yaml = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/audit-gate.yml"),
    )
    .unwrap();
    for pin in [
        "statuses: write",
        "statuses/$PR_HEAD",
        "moai/audit",
        "-f state=",
    ] {
        assert!(yaml.contains(pin), "audit-gate.yml lacks {pin:?}");
    }
}

/// One run of the Audit gate step: the gate's answer and exit, then the one status the step has
/// to post (state, comment anchor of the target URL, description) and the step's exit code.
#[cfg(unix)]
struct Scenario {
    name: &'static str,
    /// What the gate prints, as bytes: an answer that is not UTF-8 text is a case too.
    envelope: &'static [u8],
    gate_exit: i32,
    state: &'static str,
    anchor: &'static str,
    description: &'static str,
    code: i32,
}

#[cfg(unix)]
const PASS: &str = r#"{"ok":true,"result":{"state":"pass","comment":6822993459}}"#;

#[cfg(unix)]
fn posts(name: &'static str, envelope: &'static str, anchor: &'static str) -> Scenario {
    Scenario {
        name,
        envelope: envelope.as_bytes(),
        gate_exit: 0,
        state: "success",
        anchor,
        description: "audit gate pass",
        code: 0,
    }
}

/// An answer the step cannot read as a decision: failure, and no comment anchor.
#[cfg(unix)]
fn unread(name: &'static str, envelope: &'static str, gate_exit: i32) -> Scenario {
    Scenario {
        name,
        envelope: envelope.as_bytes(),
        gate_exit,
        state: "failure",
        anchor: "",
        description: "audit gate error",
        code: 1,
    }
}

/// Card C-95 audit B2 (tier 2): the status-posting step is executed, not grepped. The literal
/// `run:` block of the Audit gate step runs under bash with a stub `gh` that records what it
/// posts, a stub gate binary that answers per scenario and the real `/usr/bin/jq` that reads the
/// envelope. pass posts `success` and exits 0; fail and missing post `failure` and exit 1; a
/// gate error posts `failure` too and exits 1 (audit N1 — an earlier success must not survive a
/// broken gate run). SPEC-20261130-ci-python-removal: no Python is called, and an answer that is
/// not exactly one JSON document with `ok: true` and a state is a failure.
// Needs /usr/bin/jq, the program the workflow step reads the gate's answer with; decision 137 B.
#[cfg(unix)]
#[test]
fn the_workflow_step_posts_the_status_the_gate_decides() {
    assert!(
        std::path::Path::new("/usr/bin/jq").is_file(),
        "this test needs /usr/bin/jq, the program the step reads the gate's answer with"
    );
    let yaml = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/audit-gate.yml"),
    )
    .unwrap();
    let step_at = yaml
        .find("- name: Audit gate")
        .expect("the Audit gate step");
    let run_at = yaml[step_at..].find("run: |").expect("the run block") + step_at;
    let block: Vec<&str> = yaml[run_at + "run: |".len()..]
        .lines()
        .skip(1)
        .take_while(|l| l.starts_with("          ") || l.trim().is_empty())
        .map(|l| l.strip_prefix("          ").unwrap_or(l))
        .collect();
    let block = block.join("\n");
    assert!(
        block.contains("statuses/$PR_HEAD"),
        "the wrong block: {block}"
    );

    let scenarios = [
        posts("pass", PASS, "#issuecomment-6822993459"),
        Scenario {
            name: "fail",
            envelope: br#"{"ok":true,"result":{"state":"fail","comment":6}}"#,
            gate_exit: 1,
            state: "failure",
            anchor: "#issuecomment-6",
            description: "audit gate fail",
            code: 1,
        },
        Scenario {
            name: "missing",
            envelope: br#"{"ok":true,"result":{"state":"missing","comment":null}}"#,
            gate_exit: 1,
            state: "failure",
            anchor: "",
            description: "audit gate missing",
            code: 1,
        },
        posts(
            "comment zero",
            r#"{"ok":true,"result":{"state":"pass","comment":0}}"#,
            "",
        ),
        posts(
            "comment empty",
            r#"{"ok":true,"result":{"state":"pass","comment":""}}"#,
            "",
        ),
        posts("no comment", r#"{"ok":true,"result":{"state":"pass"}}"#, ""),
        unread(
            "error envelope",
            r#"{"ok":false,"error":{"message":"boom"}}"#,
            1,
        ),
        unread(
            "not ok with a pass",
            r#"{"ok":false,"result":{"state":"pass","comment":5}}"#,
            0,
        ),
        unread(
            "ok as text",
            r#"{"ok":"true","result":{"state":"pass"}}"#,
            0,
        ),
        unread("no state", r#"{"ok":true,"result":{}}"#, 0),
        unread("null state", r#"{"ok":true,"result":{"state":null}}"#, 0),
        unread("result is text", r#"{"ok":true,"result":"pass"}"#, 0),
        // Tier-2 audit B1: a crashed gate under the runner's `-e` used to stop the step before
        // any status was posted, leaving an older success standing.
        unread("crash", "not json at all", 101),
        unread("empty answer", "", 0),
        // `jq` without `-s` prints the first document's value even when more follows.
        unread(
            "trailing garbage",
            r#"{"ok":true,"result":{"state":"pass","comment":5}}garbage"#,
            0,
        ),
        unread(
            "two documents",
            "{\"ok\":true,\"result\":{\"state\":\"pass\"}}\n{\"ok\":true,\"result\":{\"state\":\"pass\"}}",
            0,
        ),
        // `jq` alone reads a pass out of each of the three answers below.
        unread(
            "a NUL byte and more after the answer",
            "{\"ok\":true,\"result\":{\"state\":\"pass\",\"comment\":5}}\0garbage",
            0,
        ),
        unread(
            "a byte order mark",
            "\u{feff}{\"ok\":true,\"result\":{\"state\":\"pass\",\"comment\":5}}",
            0,
        ),
        Scenario {
            envelope: b"{\"ok\":true,\"result\":{\"state\":\"pass\",\"note\":\"\xff\"}}",
            ..unread("bytes that are not UTF-8", "", 0)
        },
    ];
    for Scenario {
        name,
        envelope,
        gate_exit,
        state,
        anchor,
        description,
        code,
    } in scenarios
    {
        let tmp = tempfile::TempDir::new().unwrap();
        let bin = tmp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        // Re-audit B1: the envelope file lives in the runner's temp folder and is removed at the
        // end. The test owns both temp folders the block may use, and the stub gh lists the
        // runner's one at the moment it posts, so a file made anywhere else (a fixed `/tmp`
        // path, the user's own temp folder) or left behind fails the asserts below.
        let runner_temp = tmp.path().join("runner-temp");
        let tmpdir = tmp.path().join("tmpdir");
        fs::create_dir_all(&runner_temp).unwrap();
        fs::create_dir_all(&tmpdir).unwrap();
        // SPEC-20261124-cleanup-leftovers REQ-16: the step's shell runs in a HOME of its own that
        // must stay empty.
        let step_home = tmp.path().join("home");
        fs::create_dir_all(&step_home).unwrap();
        // SPEC-20261130-ci-python-removal: a Python that is first on PATH, records that it was
        // asked and fails.
        let python_called = tmp.path().join("python-called");
        for interpreter in ["python", "python3"] {
            common::write_executable(
                &bin.join(interpreter),
                &format!("#!/bin/sh\n: > \"{}\"\nexit 99\n", python_called.display()),
            );
        }
        common::write_executable(
            &bin.join("gh"),
            &format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done >> \"{}\"\nls \"$RUNNER_TEMP\" >> \"{}\"\n",
                bin.join("gh-args.txt").display(),
                bin.join("runner-temp-at-post.txt").display()
            ),
        );
        let target = tmp.path().join("target/debug");
        fs::create_dir_all(&target).unwrap();
        let envelope_file = tmp.path().join("envelope.json");
        fs::write(&envelope_file, envelope).unwrap();
        common::write_executable(
            &target.join("moai"),
            &format!(
                "#!/bin/sh\ncat \"{}\"\nexit {gate_exit}\n",
                envelope_file.display()
            ),
        );
        // The runner's `shell: bash` is `bash --noprofile --norc -eo pipefail`: the block must
        // survive the gate's non-zero exit under those flags (tier-2 audit B1).
        let script = tmp.path().join("step.sh");
        fs::write(&script, format!("#!/bin/bash\n{block}\n")).unwrap();
        let out = std::process::Command::new("/bin/bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail"])
            .arg(&script)
            .clean_env()
            .env("PATH", common::git::path_env_with(&[&bin]))
            .env("GH_TOKEN", "fixture-token")
            .env("PR_NUMBER", "9")
            .env("PR_HEAD", H)
            .env("REPO", "o/r")
            .env("RUNNER_TEMP", &runner_temp)
            .env("TMPDIR", &tmpdir)
            .env("HOME", &step_home)
            .current_dir(tmp.path())
            .output()
            .expect("run the step block");
        let at_post = fs::read_to_string(bin.join("runner-temp-at-post.txt")).unwrap_or_default();
        assert!(
            at_post.lines().any(|l| l.starts_with("audit-gate.")),
            "{name}: the envelope was not made in RUNNER_TEMP: {at_post:?}"
        );
        // Listed with `ls -A`, as the stub gh lists RUNNER_TEMP: this test walks only its own
        // temporary folders, and the repository-scan table is for tests that walk the tree.
        for dir in [&runner_temp, &tmpdir, &step_home] {
            let listing = std::process::Command::new("ls")
                .arg("-A")
                .arg(dir)
                .output()
                .expect("list the temporary folder");
            // A listing that failed (no such folder, not runnable) has an empty stdout too and
            // must not read as "nothing left".
            assert!(
                listing.status.success(),
                "{name}: ls {} failed: {}",
                dir.display(),
                String::from_utf8_lossy(&listing.stderr)
            );
            assert!(
                listing.stdout.is_empty(),
                "{name}: left in {}: {}",
                dir.display(),
                String::from_utf8_lossy(&listing.stdout)
            );
        }
        // The whole post, argument by argument: exactly one status, on the judged head.
        let recorded = fs::read_to_string(bin.join("gh-args.txt")).unwrap_or_default();
        let want = format!(
            "api\n-X\nPOST\nrepos/o/r/statuses/{H}\n-f\nstate={state}\n-f\ncontext=moai/audit\n-f\ntarget_url=https://github.com/o/r/pull/9{anchor}\n-f\ndescription={description}\n"
        );
        assert_eq!(recorded, want, "{name}");
        assert_eq!(
            out.status.code(),
            Some(code),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!python_called.exists(), "{name}: the step called Python");
    }
}

/// SPEC-20261125-release-audit-summary AC-5 (REQ-11 to REQ-14): a release summary comment of a
/// member decides the gate through the command, with the merge base the input carries. The
/// summary names landings and sessions only by id, and the gate reads it without a commit list.
#[test]
fn a_release_summary_comment_decides_the_gate() {
    use moai_cli::release_audit_summary::{self as summary, Kind, Line, Summary, Verdict};

    const MB: &str = "4444444444444444444444444444444444444444";
    const S_AUTH: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
    const S_REV: &str = "cccccccc-0000-4000-8000-00000000000c";

    let pass = |excluded: Vec<usize>| {
        Kind::Pass(vec![Verdict {
            card: 1,
            head: "abcdef012345".into(),
            tier: 0,
            reviewer: 1,
            excluded,
            event: 7,
        }])
    };
    // Two landings from `base` to `H`: the first one passes, the second is `second`.
    let comment = |id: u64, base: &str, second: Kind, association: &str| -> Value {
        let first = "5".repeat(40);
        let s = Summary {
            head: H.into(),
            base: base.into(),
            fork: None,
            sessions: vec![S_AUTH.into(), S_REV.into()],
            lines: vec![
                Line {
                    sha: first.clone(),
                    parent: base[..12].into(),
                    kind: pass(vec![0]),
                },
                Line {
                    sha: H.into(),
                    parent: first[..12].into(),
                    kind: second,
                },
            ],
        };
        json!({"id": id, "author_association": association,
               "body": summary::comment(&s).unwrap()})
    };
    // A release PR: no file list and no commit list, so tier 2 and unknown authors.
    let release = |comments: Vec<Value>, merge_base: Option<&str>| -> Value {
        let mut v = json!({"schema_version": 1, "pr": 9, "head": H,
                           "body": "audit-tier: 2 release\n\nbody", "comments": comments});
        if let Some(b) = merge_base {
            v["release_base"] = json!(b);
        }
        v
    };

    // A complete summary of a non-author auditor passes, and `--require-pass` exits 0.
    let good = comment(41, MB, pass(vec![0]), "MEMBER");
    let r = decide(&release(vec![good.clone()], Some(MB)));
    assert_eq!(r["state"], "pass", "{r}");
    assert_eq!(r["rule"], "release-summary", "{r}");
    assert_eq!(r["tier"], json!(2), "{r}");
    assert_eq!(r["comment"], json!(41), "{r}");
    let ok = run(&release(vec![good.clone()], Some(MB)), &["--require-pass"]);
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );

    // Without the merge base, or with another one, the summary does not match the PR.
    for merge_base in [None, Some(H)] {
        let r = decide(&release(vec![good.clone()], merge_base));
        assert_eq!(
            (r["state"].clone(), r["rule"].clone()),
            (json!("missing"), json!("summary-base")),
            "{merge_base:?}: {r}"
        );
    }

    // A landing with no verdict is missing, by name, and the job's exit code is 1.
    let none = Kind::None {
        cards: vec![3],
        title: "a direct commit".into(),
    };
    let gap = release(vec![comment(41, MB, none, "MEMBER")], Some(MB));
    let r = decide(&gap);
    assert_eq!(
        (r["state"].clone(), r["rule"].clone()),
        (json!("missing"), json!("summary-landings")),
        "{r}"
    );
    assert!(r["reason"].as_str().unwrap().contains(&H[..12]), "{r}");
    let out = run(&gap, &["--require-pass"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("audit gate missing"));

    // An auditor that is among the excluded sessions is no pass.
    let own = comment(41, MB, pass(vec![0, 1]), "MEMBER");
    let r = decide(&release(vec![own], Some(MB)));
    assert_eq!(r["rule"], "summary-landings", "{r}");

    // A FAIL line fails the gate; a non-member's summary is not read at all.
    let fail = Kind::Fail {
        why: "late_fail".into(),
        cards: vec![2],
        title: "a late FAIL".into(),
    };
    let r = decide(&release(
        vec![comment(41, MB, fail.clone(), "MEMBER")],
        Some(MB),
    ));
    assert_eq!(
        (r["state"].clone(), r["rule"].clone()),
        (json!("fail"), json!("summary-fail")),
        "{r}"
    );
    let r = decide(&release(vec![comment(41, MB, fail, "NONE")], Some(MB)));
    assert_eq!(r["rule"], "pass-on-head", "{r}");
    let r = decide(&release(
        vec![comment(41, MB, pass(vec![0]), "NONE")],
        Some(MB),
    ));
    assert_eq!(r["rule"], "pass-on-head", "{r}");

    // A merge base that is no string is a malformed input, refused, not ignored.
    let mut bad = release(vec![good], Some(MB));
    bad["release_base"] = json!(5);
    assert_eq!(run(&bad, &[]).status.code(), Some(1));
}

/// SPEC-20261126-release-summary-parts AC-6 (REQ-10, REQ-14): a release summary in two parts
/// decides the gate through the command: both parts pass and `--require-pass` exits 0, a part
/// that is not posted is `missing`, another merge base is `missing`, a FAIL line fails.
#[test]
fn a_release_summary_part_set_decides_the_gate() {
    use moai_cli::release_audit_summary::{
        self as summary, Kind, Line, PartInfo, Summary, Verdict,
    };

    const MB: &str = "4444444444444444444444444444444444444444";
    const S_AUTH: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
    const S_REV: &str = "cccccccc-0000-4000-8000-00000000000c";

    let pass = || {
        Kind::Pass(vec![Verdict {
            card: 1,
            head: "abcdef012345".into(),
            tier: 0,
            reviewer: 1,
            excluded: vec![0],
            event: 7,
        }])
    };
    // Three landings from `MB` to `H`: the first two in part 1, the last one in part 2.
    let (a, b) = ("5".repeat(40), "6".repeat(40));
    let parts = |last: Kind| -> Vec<(Summary, PartInfo)> {
        let part = |lines: Vec<Line>, index: usize, from: &str| {
            let to = lines.last().unwrap().sha.clone();
            (
                Summary {
                    head: H.into(),
                    base: MB.into(),
                    fork: None,
                    sessions: vec![S_AUTH.into(), S_REV.into()],
                    lines,
                },
                PartInfo {
                    index,
                    of: 2,
                    set: "0".repeat(64),
                    from: from.into(),
                    to,
                },
            )
        };
        let line = |sha: &str, parent: &str, kind: Kind| Line {
            sha: sha.into(),
            parent: parent[..12].into(),
            kind,
        };
        let mut parts = vec![
            part(vec![line(&a, MB, pass()), line(&b, &a, pass())], 1, MB),
            part(vec![line(H, &b, last)], 2, &b),
        ];
        let set = summary::set_id(&parts);
        for (_, info) in &mut parts {
            info.set = set.clone();
        }
        parts
    };
    let comments = |parts: &[(Summary, PartInfo)], ids: &[u64]| -> Vec<Value> {
        parts
            .iter()
            .zip(ids)
            .map(|((s, info), id)| {
                json!({"id": id, "author_association": "MEMBER",
                       "body": summary::part_comment(s, info).unwrap()})
            })
            .collect()
    };
    let release = |comments: Vec<Value>, merge_base: &str| -> Value {
        json!({"schema_version": 1, "pr": 9, "head": H, "release_base": merge_base,
               "body": "audit-tier: 2 release\n\nbody", "comments": comments})
    };
    let verdict_of = |r: &Value| (r["state"].clone(), r["rule"].clone());

    // Both parts, posted in reverse order: pass, comment of part 1, exit 0.
    let good = parts(pass());
    let mut posted = comments(&good, &[41, 42]);
    posted.reverse();
    let r = decide(&release(posted.clone(), MB));
    assert_eq!(
        verdict_of(&r),
        (json!("pass"), json!("release-summary")),
        "{r}"
    );
    assert_eq!(r["comment"], json!(41), "{r}");
    assert_eq!(r["pre_counted"], json!(0), "{r}");
    let ok = run(&release(posted, MB), &["--require-pass"]);
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );

    // Part 2 is not posted: missing, by name, and the job's exit code is 1.
    let one = comments(&good, &[41, 42])[..1].to_vec();
    let gap = release(one, MB);
    let r = decide(&gap);
    assert_eq!(
        verdict_of(&r),
        (json!("missing"), json!("summary-parts")),
        "{r}"
    );
    assert!(r["reason"].as_str().unwrap().contains("part(s) 2"), "{r}");
    assert_eq!(run(&gap, &["--require-pass"]).status.code(), Some(1));

    // Another merge base does not match the PR.
    let r = decide(&release(comments(&good, &[41, 42]), H));
    assert_eq!(
        verdict_of(&r),
        (json!("missing"), json!("summary-base")),
        "{r}"
    );

    // A FAIL line in the last part fails the gate.
    let fail = Kind::Fail {
        why: "late_fail".into(),
        cards: vec![2],
        title: "a late FAIL".into(),
    };
    let r = decide(&release(comments(&parts(fail), &[41, 42]), MB));
    assert_eq!(
        verdict_of(&r),
        (json!("fail"), json!("summary-fail")),
        "{r}"
    );
    assert_eq!(r["comment"], json!(42), "{r}");
}

/// SPEC-20261126-release-summary-parts AC-8 (REQ-10, REQ-14, REQ-22 to REQ-25): a release summary
/// in two parts with a `PRE` line decides the gate through the command: the `PRE` line counts
/// before the cutoff and the result says how many, a `PRE` line at the cutoff is a landing
/// without a verdict, a part that is not posted is `missing` and a wrong `pre` count is `fail`.
#[test]
fn a_pre_line_set_decides_the_gate() {
    use moai_cli::release_audit_summary::{
        self as summary, Kind, Line, PartInfo, Summary, Verdict, PRE_CUTOFF_UNIX,
    };

    const MB: &str = "4444444444444444444444444444444444444444";
    const S_AUTH: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
    const S_REV: &str = "cccccccc-0000-4000-8000-00000000000c";

    let pass = Kind::Pass(vec![Verdict {
        card: 1,
        head: "abcdef012345".into(),
        tier: 0,
        reviewer: 1,
        excluded: vec![0],
        event: 7,
    }]);
    let pre = |t: u64| Kind::Pre {
        t,
        cards: vec![2],
        title: "an early direct commit".into(),
    };
    // Three landings from `MB` to `H`, the first two in part 1 and the last in part 2.
    let (a, b) = ("5".repeat(40), "6".repeat(40));
    let parts = |first: Kind| -> Vec<(Summary, PartInfo)> {
        let part = |lines: Vec<Line>, index: usize, from: &str| {
            let to = lines.last().unwrap().sha.clone();
            (
                Summary {
                    head: H.into(),
                    base: MB.into(),
                    fork: None,
                    sessions: vec![S_AUTH.into(), S_REV.into()],
                    lines,
                },
                PartInfo {
                    index,
                    of: 2,
                    set: "0".repeat(64),
                    from: from.into(),
                    to,
                },
            )
        };
        let line = |sha: &str, parent: &str, kind: Kind| Line {
            sha: sha.into(),
            parent: parent[..12].into(),
            kind,
        };
        let mut parts = vec![
            part(vec![line(&a, MB, first), line(&b, &a, pass.clone())], 1, MB),
            part(vec![line(H, &b, pass.clone())], 2, &b),
        ];
        let set = summary::set_id(&parts);
        for (_, info) in &mut parts {
            info.set = set.clone();
        }
        parts
    };
    let comments = |parts: &[(Summary, PartInfo)], ids: &[u64]| -> Vec<Value> {
        parts
            .iter()
            .zip(ids)
            .map(|((s, info), id)| {
                json!({"id": id, "author_association": "MEMBER",
                       "body": summary::part_comment(s, info).unwrap()})
            })
            .collect()
    };
    let release = |comments: Vec<Value>| -> Value {
        json!({"schema_version": 1, "pr": 9, "head": H, "release_base": MB,
               "body": "audit-tier: 2 release\n\nbody", "comments": comments})
    };

    // Before the cutoff the `PRE` line counts, and the result names the count.
    let early = parts(pre(PRE_CUTOFF_UNIX - 1));
    let r = decide(&release(comments(&early, &[41, 42])));
    assert_eq!(r["state"], "pass", "{r}");
    assert_eq!(r["rule"], "release-summary", "{r}");
    assert_eq!(r["comment"], json!(41), "{r}");
    assert_eq!(r["pre_counted"], json!(1), "{r}");
    let ok = run(&release(comments(&early, &[41, 42])), &["--require-pass"]);
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );

    // At the cutoff it is a landing with no verdict, by name.
    let late = parts(pre(PRE_CUTOFF_UNIX));
    let r = decide(&release(comments(&late, &[41, 42])));
    assert_eq!(
        (r["state"].clone(), r["rule"].clone()),
        (json!("missing"), json!("summary-landings")),
        "{r}"
    );
    assert!(r["reason"].as_str().unwrap().contains(&a[..12]), "{r}");

    // Part 2 is not posted: missing at every tier.
    let one = comments(&early, &[41, 42])[..1].to_vec();
    let r = decide(&release(one));
    assert_eq!(
        (r["state"].clone(), r["rule"].clone()),
        (json!("missing"), json!("summary-parts")),
        "{r}"
    );
    assert!(r["reason"].as_str().unwrap().contains("part(s) 2"), "{r}");

    // A `pre` count that is wrong or 0 is a comment that does not read.
    for wrong in [" pre=2", " pre=0"] {
        let mut broken = comments(&early, &[41, 42]);
        let text = broken[0]["body"]
            .as_str()
            .unwrap()
            .replacen(" pre=1", wrong, 1);
        broken[0]["body"] = json!(text);
        let r = decide(&release(broken));
        assert_eq!(
            (r["state"].clone(), r["rule"].clone()),
            (json!("fail"), json!("summary-malformed")),
            "{wrong}: {r}"
        );
    }
}

// ---- a fork-based release summary (SPEC-20261215-release-audit-fork-base) ----------------------

const FORK_MB: &str = "4444444444444444444444444444444444444444";
const FORK: &str = "7777777777777777777777777777777777777777";

/// A one-landing summary of `H` whose chain starts at [`FORK`] while its base is [`FORK_MB`]: the
/// text of a summary based at the fork with the header rewritten.
fn fork_summary_text() -> String {
    use moai_cli::release_audit_summary::{self as summary, Kind, Line, Summary, Verdict};
    let s = Summary {
        head: H.into(),
        base: FORK.into(),
        fork: None,
        sessions: vec![
            "aaaaaaaa-0000-4000-8000-00000000000a".into(),
            "cccccccc-0000-4000-8000-00000000000c".into(),
        ],
        lines: vec![Line {
            sha: H.into(),
            parent: FORK[..12].into(),
            kind: Kind::Pass(vec![Verdict {
                card: 1,
                head: "abcdef012345".into(),
                tier: 0,
                reviewer: 1,
                excluded: vec![0],
                event: 7,
            }]),
        }],
    };
    summary::comment(&s).unwrap().replacen(
        &format!("base={FORK}"),
        &format!("base={FORK_MB} fork={FORK}"),
        1,
    )
}

fn fork_input(forks: Option<Vec<&str>>) -> Value {
    let mut v = json!({"schema_version": 1, "pr": 9, "head": H, "release_base": FORK_MB,
        "body": "audit-tier: 2 release\n\nbody",
        "comments": [{"id": 41, "author_association": "MEMBER", "body": fork_summary_text()}]});
    if let Some(forks) = forks {
        v["release_forks"] = json!(forks);
    }
    v
}

/// AC-3 (REQ-4, REQ-5): a `fork=` summary counts only when the input records that fork as an
/// ancestor of the merge base.
#[test]
fn a_fork_summary_counts_only_with_a_verified_fork() {
    let r = decide(&fork_input(Some(vec![FORK])));
    assert_eq!(
        (r["state"].clone(), r["rule"].clone()),
        (json!("pass"), json!("release-summary")),
        "{r}"
    );
    for forks in [None, Some(vec![]), Some(vec![FORK_MB])] {
        let r = decide(&fork_input(forks.clone()));
        assert_eq!(
            (r["state"].clone(), r["rule"].clone()),
            (json!("missing"), json!("summary-fork")),
            "{forks:?}: {r}"
        );
        assert!(r["reason"].as_str().unwrap().contains(&FORK[..12]), "{r}");
    }
}

/// AC-3 (REQ-4, REQ-5): the collector asks GitHub compare `merge_base...fork` once and records the
/// fork only for `behind` or `identical`.
#[test]
fn the_collector_records_a_fork_only_when_compare_says_it_is_an_ancestor() {
    use moai_cli::forge::transport::{Exchange, HttpRequest, HttpResponse, RecordedTransport};
    let api = "https://api.github.com/repos/o/r";
    let base = "8888888888888888888888888888888888888888";
    let ex = |url: String, body: Value| Exchange {
        request: HttpRequest::new("GET", url),
        response: HttpResponse::new(200).with_body(body),
    };
    let comment =
        |id: u64| json!({"id": id, "author_association": "MEMBER", "body": fork_summary_text()});
    for (status, verified) in [
        (Some("behind"), true),
        (Some("identical"), true),
        (Some("ahead"), false),
        (Some("diverged"), false),
        (None, false),
    ] {
        let mut all = vec![
            ex(
                format!("{api}/pulls/9"),
                json!({"head": {"sha": H}, "base": {"sha": base},
                       "body": "audit-tier: 2", "commits": 1}),
            ),
            ex(
                format!("{api}/pulls/9/files?per_page=100"),
                json!([{"filename": "src/a.rs"}]),
            ),
            ex(format!("{api}/pulls/9/commits?per_page=100"), json!([])),
            ex(
                format!("{api}/issues/9/comments?per_page=100"),
                json!([comment(41), comment(42)]),
            ),
            ex(
                format!("{api}/compare/{base}...{H}?per_page=1"),
                json!({"merge_base_commit": {"sha": FORK_MB}}),
            ),
        ];
        if let Some(status) = status {
            all.push(ex(
                format!("{api}/compare/{FORK_MB}...{FORK}?per_page=1"),
                json!({"status": status}),
            ));
        }
        let t = RecordedTransport::new(all);
        let input = moai_cli::audit_gate::collect("o", "r", 9, None, &t).unwrap();
        assert_eq!(t.remaining(), 0, "{status:?}");
        let compares = t
            .sent
            .borrow()
            .iter()
            .filter(|r| r.url.contains(&format!("...{FORK}?")))
            .count();
        assert_eq!(compares, 1, "{status:?}: one compare per distinct fork");
        let want: Vec<String> = if verified { vec![FORK.into()] } else { vec![] };
        assert_eq!(input.release_forks, want, "{status:?}");
        let r = moai_cli::audit_gate::decide(&input);
        assert_eq!(
            r["state"],
            if verified { "pass" } else { "missing" },
            "{status:?}: {r}"
        );
    }
}
