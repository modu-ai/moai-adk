//! SPEC-20261128-instruction-file-languages: the instruction files the generator writes (the
//! `CLAUDE.md` managed block, the `REVIEW.md` section with its heading, the `CLAUDE.local.md`
//! first text) exist in every code of `language::CODES`; the `en` and `ko` bytes are the ones the
//! tip wrote; the first launch uses the installed conversation language. Every run uses a
//! temporary HOME and a temporary project, and no real host starts.
#![cfg(unix)]

mod common;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

fn run(home: &Path, args: &[&str], input: Option<&Value>) -> Output {
    let mut command = Command::new(crate::common::MOAI_BIN);
    command
        .args(args)
        .env("HOME", home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    if let Some(input) = input {
        stdin.write_all(input.to_string().as_bytes()).unwrap();
    }
    drop(stdin);
    child.wait_with_output().unwrap()
}

fn answer(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn result(out: &Output) -> Value {
    let v = answer(out);
    assert_eq!(v["ok"], true, "{v}");
    v["result"].clone()
}

fn decision(id: &str, value: &str) -> Value {
    json!({"id": id, "topic": id, "value": value, "source": "user", "scope": "project"})
}

/// A project whose profile sets every row the managed block can show: the writing languages, the
/// versioning line, the work flow and the review answers.
fn project(language: &str) -> TempDir {
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join("skills/moai/workflows")).unwrap();
    fs::create_dir_all(root.path().join(".moai-cli")).unwrap();
    let profile = json!({"schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
    "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
    "interview_revision": "r1",
    "language": {"user_chat": language, "instruction_files": language, "commit_messages": "en"},
    "versioning": {"scheme": "headver", "head": 4},
    "work_flow": {"flow": "m-flow", "integration_branch": "NeXT"},
    "decisions": [
        decision("review_blocks", "a change without a test"),
        decision("protected", "the billing module"),
    ]});
    let mut bytes = serde_json::to_vec_pretty(&profile).unwrap();
    bytes.push(b'\n');
    fs::write(root.path().join(".moai-cli/project.yaml"), bytes).unwrap();
    root
}

fn request(language: &str) -> Value {
    json!({"protocol_version": 1, "language": language,
        "workflow_reference": "skills/moai/workflows/", "local_file": "ignored",
        "picks": ["personal-file"]})
}

fn plan(root: &Path, language: &str) -> Output {
    let home = TempDir::new().unwrap();
    run(
        home.path(),
        &["agents-plan", root.to_str().unwrap()],
        Some(&request(language)),
    )
}

/// The three generated files of a project in `language`: `CLAUDE.md`, `REVIEW.md` and
/// `CLAUDE.local.md`.
fn generated(language: &str) -> (String, String, String) {
    let root = project(language);
    let planned = result(&plan(root.path(), language));
    let home = TempDir::new().unwrap();
    let applied = run(
        home.path(),
        &[
            "agents-apply",
            root.path().to_str().unwrap(),
            "--plan-digest",
            planned["plan_digest"].as_str().unwrap(),
            "--permission-reference",
            "fixture-approved",
        ],
        Some(&planned),
    );
    result(&applied);
    let read = |name: &str| fs::read_to_string(root.path().join(name)).unwrap();
    (
        read("CLAUDE.md"),
        read("REVIEW.md"),
        read("CLAUDE.local.md"),
    )
}

/// The three files of one language as one text, each under its own marker line.
fn all_files(language: &str) -> String {
    let (claude, review, local) = generated(language);
    format!(
        "=== CLAUDE.md ===\n{claude}=== REVIEW.md ===\n{review}=== CLAUDE.local.md ===\n{local}"
    )
}

/// The bytes the tip wrote for `en` (recorded from the tip before any change of this SPEC).
const EN_FILES: &str = "=== CLAUDE.md ===\n# demo\n\n<!-- moai:managed:begin id=moai-workflow -->\n## MoAI project facts (managed block)\n\nProject `demo` · tools: Rust.\nChecks: `moai check affected`.\nWriting language: Conversation with the user: English (`en`); Commit messages: English (`en`); Instruction files (CLAUDE.md, CLAUDE.local.md, rules): English (`en`); everything else English.\nReply to the user and ask questions in English.\nVersioning: HeadVer (development {head}.{yearweek}.{build}-dev, release {head}.{release week}.{serial from 0}, release branch release/v{head}.{yearweek}.{n}), head 4.\nWork flow: NeXT-Flow (integration branch `NeXT`).\nSPECs: `.moai-cli/specs/` · cards: `moai card list`.\nNew project scripts go in `.moai-cli/tools/` (create it when it is missing).\n<!-- moai:managed:end id=moai-workflow -->\n=== REVIEW.md ===\n# Review instructions\n\n<!-- moai:managed:begin id=moai-review -->\n## Project review rules (managed section)\n\nFrom the `/moai project` interview. Rules written outside this section are never touched by MoAI.\n\n- Always stop in review: a change without a test\n- Never change without asking first: the billing module\n<!-- moai:managed:end id=moai-review -->\n=== CLAUDE.local.md ===\n# Personal supplement\n\nResponse language: English\n\n<!-- Personal file Claude Code loads next to CLAUDE.md. Keep secrets out; never share it in the repo. -->\n";
/// The bytes the tip wrote for `ko` (recorded from the tip before any change of this SPEC).
const KO_FILES: &str = "=== CLAUDE.md ===\n# demo\n\n<!-- moai:managed:begin id=moai-workflow -->\n## MoAI 프로젝트 사실 (관리 구간)\n\n프로젝트 `demo` · 도구: Rust.\n검사: `moai check affected`.\n작성 언어: 사용자 대화: 한국어 (`ko`); 커밋 메시지: 영어 (`en`); 지침 파일(CLAUDE.md, CLAUDE.local.md, 규칙): 한국어 (`ko`); 그 밖은 영어.\n사용자에게는 한국어로 답하고 질문하세요.\n버전 규칙: HeadVer (development {head}.{yearweek}.{build}-dev, release {head}.{release week}.{serial from 0}, release branch release/v{head}.{yearweek}.{n}), head 4.\n작업 흐름: NeXT-Flow (통합 브랜치 `NeXT`).\nSPEC: `.moai-cli/specs/` · 카드: `moai card list`.\n새 프로젝트 스크립트는 `.moai-cli/tools/`에 두세요(없으면 그때 만드세요).\n<!-- moai:managed:end id=moai-workflow -->\n=== REVIEW.md ===\n# 검토 지침\n\n<!-- moai:managed:begin id=moai-review -->\n## 프로젝트 리뷰 규칙 (관리 구간)\n\n`/moai project` 인터뷰 답이다. 이 구간 밖에 적은 규칙은 MoAI가 건드리지 않는다.\n\n- 리뷰에서 항상 막는다: a change without a test\n- 먼저 묻지 않고 바꾸지 않는다: the billing module\n<!-- moai:managed:end id=moai-review -->\n=== CLAUDE.local.md ===\n# 개인 작업 보충\n\n응답 언어: 한국어\n\n<!-- Claude Code가 CLAUDE.md 옆에서 함께 읽는 개인 파일. 비밀값을 넣지 않으며 repo에 공유하지 않는다. -->\n";

/// AC-3 (REQ-4): the `en` and `ko` files are the bytes the tip wrote.
#[test]
fn ac3_en_and_ko_files_keep_the_bytes_of_the_tip() {
    let en = all_files("en");
    assert_eq!(en, EN_FILES, "{en}");
    let ko = all_files("ko");
    assert_eq!(ko, KO_FILES, "{ko}");
}

/// AC-1 (REQ-1): a request in `ja` or `zh` is accepted, one in another language is refused with
/// the words of today.
#[test]
fn ac1_the_agents_request_takes_every_supported_code_and_refuses_another() {
    let root = project("en");
    for language in ["en", "ko", "ja", "zh"] {
        let out = plan(root.path(), language);
        assert_eq!(answer(&out)["ok"], true, "{language}");
    }
    let refused = answer(&plan(root.path(), "fr"));
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("invalid agents request; no values were logged"),
        "{refused}"
    );
}

/// AC-1 (REQ-8): the generation request takes the same codes.
#[test]
fn ac1_the_generation_request_takes_every_supported_code_and_refuses_another() {
    let root = project("en");
    let generation = |language: &str| {
        let home = TempDir::new().unwrap();
        answer(&run(
            home.path(),
            &["generation-plan", root.path().to_str().unwrap()],
            Some(&json!({"protocol_version": 1, "language": language,
                "workflow_reference": ".moai-cli/workflows/demo/", "local_file": "none",
                "workflow_id": "demo", "native_roles": [], "skill_projections": [],
                "project_skills": [], "picks": []})),
        ))
    };
    for language in ["en", "ko", "ja", "zh"] {
        let v = generation(language);
        assert_eq!(v["ok"], true, "{language}: {v}");
    }
    let refused = generation("fr");
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("invalid generation request; no values were logged"),
        "{refused}"
    );
}

/// AC-2 (REQ-2, REQ-3): each language's files hold that language's headings and no heading of
/// another language, and the language rows are written in it.
#[test]
fn ac2_each_language_writes_its_own_texts() {
    // (code, CLAUDE.md heading, REVIEW.md heading, CLAUDE.local.md heading, versioning label,
    // writing label)
    let table = [
        (
            "en",
            "## MoAI project facts (managed block)",
            "# Review instructions",
            "# Personal supplement",
            "Versioning: HeadVer",
            "Writing language: ",
        ),
        (
            "ko",
            "## MoAI 프로젝트 사실 (관리 구간)",
            "# 검토 지침",
            "# 개인 작업 보충",
            "버전 규칙: HeadVer",
            "작성 언어: ",
        ),
        (
            "ja",
            "## MoAI プロジェクト情報(管理ブロック)",
            "# レビュー方針",
            "# 個人用の補足",
            "バージョン規則: HeadVer",
            "作成言語: ",
        ),
        (
            "zh",
            "## MoAI 项目信息（受管区块）",
            "# 评审说明",
            "# 个人补充",
            "版本规则：HeadVer",
            "写作语言：",
        ),
    ];
    for (code, claude_head, review_head, local_head, versioning, writing) in table {
        let (claude, review, local) = generated(code);
        assert!(claude.contains(claude_head), "{code}: {claude}");
        assert!(review.starts_with(review_head), "{code}: {review}");
        assert!(local.starts_with(local_head), "{code}: {local}");
        assert!(claude.contains(versioning), "{code}: {claude}");
        assert!(claude.contains(writing), "{code}: {claude}");
        for (other, other_claude, other_review, other_local, _, _) in table {
            if other == code {
                continue;
            }
            assert!(
                !claude.contains(other_claude),
                "{code} has {other}: {claude}"
            );
            assert!(
                !review.contains(other_review),
                "{code} has {other}: {review}"
            );
            assert!(!local.contains(other_local), "{code} has {other}: {local}");
        }
    }
}

/// AC-4 (REQ-5): the first launch in a folder writes `CLAUDE.md` in the language the install
/// recorded when it is supported, else in English.
#[test]
fn ac4_the_first_launch_uses_the_installed_conversation_language() {
    let stub = TempDir::new().unwrap();
    let host = stub.path().join("claude");
    fs::write(&host, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&host, fs::Permissions::from_mode(0o755)).unwrap();
    let heading = |code: &str| match code {
        "ja" => "## MoAI プロジェクト情報(管理ブロック)",
        "zh" => "## MoAI 项目信息（受管区块）",
        "ko" => "## MoAI 프로젝트 사실 (관리 구간)",
        _ => "## MoAI project facts (managed block)",
    };
    // (the installed language, the language of the written block)
    for (installed, written) in [
        (Some("ja"), "ja"),
        (Some("zh"), "zh"),
        (Some("ko"), "ko"),
        (Some("fr"), "en"),
        (None, "en"),
    ] {
        let home = TempDir::new().unwrap();
        if let Some(code) = installed {
            // The file the installer records; written directly because `set_home` refuses a
            // language MoAI has no name for, and the first launch must still read that as English.
            let config = moai_cli::home_root::path(home.path()).join("config");
            fs::create_dir_all(&config).unwrap();
            fs::write(
                config.join("language.yaml"),
                format!("language:\n  conversation_language: {code}\n"),
            )
            .unwrap();
        }
        let plain = TempDir::new().unwrap();
        let dir = plain.path().join("My Project");
        fs::create_dir(&dir).unwrap();
        let out = Command::new(crate::common::MOAI_BIN)
            .args(["cc", "--name", "lane-1"])
            .current_dir(&dir)
            .env("PATH", format!("{}:/usr/bin:/bin", stub.path().display()))
            .env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .env("ANTHROPIC_AUTH_TOKEN", "moai-test-dummy-not-real")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{installed:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let claude = fs::read_to_string(dir.join("CLAUDE.md")).unwrap();
        assert!(
            claude.contains(heading(written)),
            "{installed:?} expected {written}: {claude}"
        );
        for other in ["en", "ko", "ja", "zh"] {
            if other != written {
                assert!(
                    !claude.contains(heading(other)),
                    "{installed:?} has {other}: {claude}"
                );
            }
        }
    }
}

/// The project of [`project`] with its profile below `.moai/` and the marker the migrated layout
/// carries, so `moai update` plans the generation step instead of asking to move the earlier state.
fn migrated_project(language: &str) -> TempDir {
    let root = project(language);
    fs::create_dir(root.path().join(".moai")).unwrap();
    fs::rename(
        root.path().join(".moai-cli/project.yaml"),
        root.path().join(".moai/project.yaml"),
    )
    .unwrap();
    fs::remove_dir(root.path().join(".moai-cli")).unwrap();
    fs::write(
        root.path().join(".moai/moai-cli.json"),
        r#"{"schema_version":1,"generation":"moai-cli","created_by":"moai-cli test"}"#,
    )
    .unwrap();
    root
}

/// The update plan of the project, from a HOME of its own.
fn update_plan(home: &Path, root: &Path) -> Value {
    let v = answer(&run(
        home,
        &["project-update-plan", root.to_str().unwrap()],
        None,
    ));
    v.get("result").unwrap_or(&v).clone()
}

/// The request language the update plan's generation step would apply with: the profile step is
/// applied as its printed command says, because the generation step waits for it.
fn update_request_language(root: &Path) -> Option<String> {
    let home = TempDir::new().unwrap();
    let first = update_plan(home.path(), root);
    let profile = first["phases"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["steps"].as_array().into_iter().flatten())
        .find(|s| s["step"] == "profile" && s["state"] == "ready");
    if let Some(step) = profile {
        let argv: Vec<String> = step["apply"]["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| {
                w.as_str()
                    .unwrap()
                    .replace("<permission-reference>", "fixture-approved")
            })
            .collect();
        let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
        result(&run(home.path(), &args, Some(&step["apply"]["stdin"])));
    }
    let plan = update_plan(home.path(), root);
    let plan = &plan;
    let found = plan["phases"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["steps"].as_array().into_iter().flatten())
        .find(|s| s["step"] == "generation")
        .and_then(|s| s["apply"]["stdin"]["request"]["language"].as_str())
        .map(str::to_string);
    assert!(found.is_some(), "no generation request in the plan: {plan}");
    found
}

/// AC-5 (REQ-6, REQ-9): `moai update` reads an `instruction_files` of `ja` or `zh` as the request
/// language, and the personal file the generator wrote in any language is recognized as generated
/// while a file with an added line is not.
#[test]
fn ac5_update_reads_every_instruction_language_and_recognizes_the_personal_file() {
    for code in ["en", "ko", "ja", "zh"] {
        let root = migrated_project(code);
        assert_eq!(
            update_request_language(root.path()).as_deref(),
            Some(code),
            "{code}"
        );
        let (_, _, local) = generated(code);
        assert!(
            moai_cli::agents::is_generated_local(local.as_bytes()),
            "{code}: {local}"
        );
        let edited = format!("{local}my own line\n");
        assert!(
            !moai_cli::agents::is_generated_local(edited.as_bytes()),
            "{code}"
        );
    }
}
