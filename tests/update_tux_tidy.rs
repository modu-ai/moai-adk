//! SPEC-20261128-home-tidy-update-step revision 2 (REQ-12 to REQ-18): the terminal screens of
//! `moai update` show the tidy preview, the pick command, the result of the tidy step and the
//! command that restores its archive.
//!
//! Every result is made by the real binary in a temporary HOME and drawn by the screen functions;
//! a few states a run cannot be made to produce are edits of such a result. The real HOME is never
//! touched.
#![cfg(unix)]

mod common;
use common::{home::TempHome, pty::Terminal, CleanEnv};

use moai_cli::ui::{visible, Painter};
use moai_cli::ui_text::Lang;
use moai_cli::update_tux::{question, screen, Asked, View};
use serde_json::{json, Value};
use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};
use tempfile::TempDir;

/// The folder under HOME the operations tidy, named once through the product's constant.
const MOAI: &str = moai_cli::home_root::MOAI_DIR;
const LANGS: [Lang; 2] = [Lang::En, Lang::Ko];
/// Wide enough that no sentence wraps: a content assertion is not about layout.
const WIDE: usize = 1_000;
/// A candidate whose name alone is wider than a 40 cell screen.
const LONG: &str = "tmp-a-candidate-with-a-name-far-longer-than-forty-cells-of-screen";

// ------------------------------------------------------------------------------- fixtures

/// A package outside HOME and a temporary HOME.
struct Up {
    package: TempDir,
    exe: PathBuf,
    _temp: TempHome,
    home: PathBuf,
    moai: PathBuf,
}

/// The package (both names of the binary, no agent sources, a three-file skill) and a HOME of
/// this generation with nothing to tidy yet.
fn bare() -> Up {
    let package = TempDir::new().unwrap();
    let folder = fs::canonicalize(package.path()).unwrap().join("versions/a");
    fs::create_dir_all(folder.join("bin")).unwrap();
    fs::create_dir_all(folder.join("agents")).unwrap();
    let cli = folder.join("bin/moai-cli");
    common::copy_executable(Path::new(common::MOAI_BIN), &cli);
    let exe = folder.join("bin/moai");
    fs::hard_link(&cli, &exe).unwrap();
    let pkg = folder.join("skills/moai");
    for (rel, body) in [
        (
            "SKILL.md",
            "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody v1\n",
        ),
        ("workflows/update.md", "# UPDATE\nv1\n"),
        ("references/routes.json", "{\"routes\":1}\n"),
    ] {
        let p = pkg.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
    let temp = TempHome::new();
    temp.make_rust_generation();
    let home = fs::canonicalize(temp.path()).unwrap();
    let moai = home.join(MOAI);
    Up {
        package,
        exe,
        _temp: temp,
        home,
        moai,
    }
}

fn put(p: &Path, bytes: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

/// Gives `p` and everything under it an age of three days (children first, so a folder keeps it).
fn age(p: &Path) {
    if fs::symlink_metadata(p).unwrap().is_dir() {
        for e in fs::read_dir(p).unwrap() {
            age(&e.unwrap().path());
        }
    }
    let t = SystemTime::now() - Duration::from_secs(3 * 86_400);
    // A write handle cannot open a directory on Unix and a read handle cannot set the time on
    // Windows, so each side takes the handle its platform opens.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS lets Windows open a directory.
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::File::options()
            .write(true)
            .custom_flags(BACKUP_SEMANTICS)
            .open(p)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }
    #[cfg(not(windows))]
    {
        fs::File::open(p).unwrap().set_modified(t).unwrap();
    }
}

/// A HOME with the candidates `files` (a folder with one file of that many bytes) and `empty`
/// (an empty folder), all old enough to be picked.
fn home_with(files: &[(&str, usize)], empty: &[&str]) -> Up {
    let up = bare();
    for (name, bytes) in files {
        put(&up.moai.join(name).join("f"), *bytes);
    }
    for name in empty {
        fs::create_dir_all(up.moai.join(name)).unwrap();
    }
    age(&up.moai);
    up
}

/// The usual HOME: two folders to archive and one empty folder to delete.
fn ready() -> Up {
    home_with(&[("tmp-alpha", 64), ("tmp-beta", 32)], &["rescue"])
}

/// Three folders to archive, one to delete, two held (one of each action) and more kept entries
/// than that. The four numbers differ, so their order on the row can be told.
fn counted_home() -> Up {
    let up = home_with(
        &[("tmp-alpha", 64), ("tmp-beta", 32), ("tmp-gamma", 16)],
        &["rescue"],
    );
    for name in ["backups", "releases", "db", "kept-unlisted"] {
        put(&up.moai.join(name).join("f"), 9);
    }
    // The kept entries are old too: a recent kept entry would be marked held as well.
    age(&up.moai);
    put(&up.moai.join("tmp-held-full/f"), 48);
    fs::create_dir_all(up.moai.join("tmp-held-empty")).unwrap();
    up
}

/// A ready HOME where one candidate holds a secret-named file the apply skips.
fn skipping_home() -> Up {
    let up = bare();
    put(&up.moai.join("tmp-alpha/f"), 64);
    put(&up.moai.join("tmp-locked/deep/.env"), 5);
    age(&up.moai);
    fs::set_permissions(
        up.moai.join("tmp-locked/deep/.env"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    up
}

// ------------------------------------------------------------------------------- running

fn command(up: &Up, args: &[&str]) -> Value {
    let mut cmd = Command::new(&up.exe);
    cmd.arg("update")
        .args(args)
        .arg("--json")
        .clean_env()
        .env("PATH", common::git::path_env())
        .env("HOME", &up.home)
        .env("LC_ALL", "C")
        .current_dir(&up.home);
    let out = common::pty::output_within(&mut cmd, None);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0), "fixture: {args:?}: {said}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(v["ok"], Value::Bool(true), "fixture: {args:?}: {said}");
    v["result"].clone()
}

fn preview(up: &Up) -> Value {
    let p = command(up, &[]);
    assert!(p["tidy"].is_object(), "fixture: no tidy key: {p}");
    p
}

/// The flags of a run that applies `paths`, after the layer when `confirm`.
fn run_args(up: &Up, confirm: bool, paths: &[&str]) -> Vec<String> {
    let p = preview(up);
    let mut args = Vec::new();
    if confirm {
        args.push("--confirm".to_string());
        args.push(p["plan_digest"].as_str().unwrap().to_string());
    }
    args.push("--confirm-tidy".to_string());
    args.push(p["tidy"]["digest"].as_str().unwrap().to_string());
    for path in paths {
        args.push("--tidy-pick".to_string());
        args.push((*path).to_string());
    }
    args
}

/// The result of a run that applied `paths`.
fn picked(up: &Up, confirm: bool, paths: &[&str]) -> Value {
    let args = run_args(up, confirm, paths);
    let r = command(up, &args.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(r["tidy_result"].is_object(), "fixture: {r}");
    let mode = if confirm { "applied" } else { "preview" };
    assert_eq!(r["mode"], mode, "fixture: {r}");
    r
}

/// The result of `--confirm` alone.
fn layer_applied(up: &Up) -> Value {
    let p = command(up, &[]);
    command(up, &["--confirm", p["plan_digest"].as_str().unwrap()])
}

/// A `--confirm` run whose tidy step ends in an error: `archive` is a link out of HOME, which
/// leaves the plan and its digest as they were.
fn errored() -> (Up, Value) {
    let up = ready();
    let elsewhere = fs::canonicalize(up.package.path())
        .unwrap()
        .join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, up.moai.join("archive")).unwrap();
    let r = picked(&up, true, &["tmp-alpha"]);
    assert_eq!(r["tidy_result"]["state"], "error", "fixture: {r}");
    (up, r)
}

// ------------------------------------------------------------------------------- drawing

fn view_at(up: &Up, lang: Lang, width: usize) -> View {
    View {
        painter: Painter {
            color: false,
            unicode: true,
            lang,
        },
        width,
        home: up.home.display().to_string(),
        project: None,
    }
}

fn view(up: &Up, lang: Lang) -> View {
    view_at(up, lang, WIDE)
}

/// The end screen of a scripted run.
fn drawn(up: &Up, result: &Value, lang: Lang) -> String {
    screen(result, Asked::NotAsked, &view(up, lang))
}

/// The end screens of a run that applied no tidy item, a declined question among them.
fn end_screens(result: &Value, view: &View) -> Vec<(Asked, String)> {
    [Asked::NotAsked, Asked::No, Asked::Stale]
        .into_iter()
        .map(|a| (a, screen(result, a, view)))
        .collect()
}

/// Some single line of `out` holds every one of `parts`.
fn assert_line(out: &str, parts: &[&str]) {
    assert!(
        out.lines().any(|l| parts.iter().all(|p| l.contains(p))),
        "no line holds {parts:?}:\n{out}"
    );
}

/// The check row labelled `tidy`: its mark and the text after the label.
fn tidy_row(out: &str) -> (&str, &str) {
    out.lines()
        .find_map(|l| {
            let (mark, rest) = l.trim_start().split_once(' ')?;
            let text = rest.strip_prefix("tidy ")?;
            Some((mark, text))
        })
        .unwrap_or_else(|| panic!("no check row labelled tidy:\n{out}"))
}

/// The digit runs of `text`.
fn numbers(text: &str) -> Vec<usize> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

fn items(v: &Value) -> &[Value] {
    v["items"].as_array().map_or(&[], |a| a)
}

fn string(v: &Value) -> &str {
    v.as_str()
        .unwrap_or_else(|| panic!("fixture: not a string: {v}"))
}

fn held_words(lang: Lang) -> &'static str {
    if lang == Lang::Ko {
        "24시간 안에 바뀜"
    } else {
        "changed in the last 24 hours"
    }
}

/// The screen word of a candidate's action. The JSON keeps the English value; a Korean screen
/// shows the Korean word (SPEC-20261225-update-screen-language REQ-1).
fn action_word(lang: Lang, action: &str) -> &'static str {
    let (en, ko) = match action {
        "archive" => ("archive", "보관"),
        "delete" => ("delete", "삭제"),
        other => panic!("fixture: unknown action {other}"),
    };
    if lang == Lang::Ko {
        ko
    } else {
        en
    }
}

/// The screen word of a result item's state, as `action_word`.
fn state_word(lang: Lang, state: &str) -> &'static str {
    let (en, ko) = match state {
        "archived" => ("archived", "보관 완료"),
        "deleted" => ("deleted", "삭제 완료"),
        "skipped" => ("skipped", "건너뜀"),
        "kept" => ("kept", "유지"),
        "failed" => ("failed", "실패"),
        "partly_removed" => ("partly_removed", "일부만 삭제"),
        other => panic!("fixture: unknown state {other}"),
    };
    if lang == Lang::Ko {
        ko
    } else {
        en
    }
}

/// The reason a result row shows: a Korean screen says moai's fixed reason of a skipped item,
/// and every other reason stays as the result has it. `secret_name` is the one these homes make.
fn reason_word(lang: Lang, state: &str, reason: &str) -> String {
    match reason.strip_prefix("secret_name: ") {
        Some(path) if lang == Lang::Ko && state == "skipped" => {
            format!("비밀 값이 들어 있을 수 있는 이름이에요: {path}")
        }
        _ => reason.to_string(),
    }
}

/// A row of a Korean screen holds none of the English words its JSON values are.
fn assert_no_english_word(out: &str, lang: Lang, path: &str, english: &str) {
    if lang == Lang::Ko {
        let shown = format!(" · {english}");
        assert!(
            !out.lines().any(|l| l.contains(path) && l.contains(&shown)),
            "{lang:?}: `{english}` left on the row of {path}:\n{out}"
        );
    }
}

fn up_to_date(lang: Lang) -> &'static str {
    if lang == Lang::Ko {
        "모두 최신이에요"
    } else {
        "Everything is up to date"
    }
}

/// The three end states of the tidy step, in the order committed, partial, error.
fn states(lang: Lang) -> [&'static str; 3] {
    if lang == Lang::Ko {
        ["tidy 완료", "tidy 일부만 완료", "tidy 실패"]
    } else {
        ["Tidy done", "Tidy partly done", "Tidy did not finish"]
    }
}

const COMMITTED: usize = 0;
const PARTIAL: usize = 1;
const ERROR: usize = 2;

/// Exactly one line names the end state `want`, and no line names another.
fn assert_state(out: &str, lang: Lang, want: usize) {
    for (i, words) in states(lang).into_iter().enumerate() {
        let lines = out.lines().filter(|l| l.contains(words)).count();
        assert_eq!(
            lines,
            usize::from(i == want),
            "{lang:?}: lines with `{words}`:\n{out}"
        );
    }
}

/// One line per picked item with its path, its state and, when it has one, its reason.
fn assert_item_lines(out: &str, lang: Lang, result: &Value) {
    let done = items(&result["tidy_result"]);
    assert!(!done.is_empty(), "fixture: {result}");
    for i in done {
        let (path, state) = (string(&i["path"]), string(&i["state"]));
        let mut parts = vec![path, state_word(lang, state)];
        let reason = i["reason"].as_str().map(|r| reason_word(lang, state, r));
        parts.extend(reason.as_deref());
        assert_line(out, &parts);
        assert_no_english_word(out, lang, path, state);
    }
}

/// `revert.tidy` with the real home folder.
fn restore_command(up: &Up, result: &Value) -> String {
    string(&result["revert"]["tidy"]).replace("<HOME>", up.home.to_str().unwrap())
}

fn assert_restore_once(up: &Up, result: &Value, out: &str) {
    let command = restore_command(up, result);
    assert_eq!(
        out.matches(&command).count(),
        1,
        "`{command}` exactly once:\n{out}"
    );
    assert_eq!(out.matches("tidy-restore").count(), 1, "{out}");
}

/// The package here sits outside the version folders, so every confirmed run holds the command
/// names and ends partly applied for that alone: no head could be told from another. Takes that one
/// hold out of a real result and calls the run complete only when nothing else is held, remaining
/// or not matching, as the record does.
fn without_layout_hold(result: &Value) -> Value {
    let mut r = result.clone();
    assert_eq!(
        r["bin_names_result"]["state"], "outside_layout",
        "fixture: {r}"
    );
    r["bin_names_result"] = json!({"state": "unchanged"});
    let run = &mut r["run"];
    run["held"]
        .as_array_mut()
        .unwrap_or_else(|| panic!("fixture: no run.held"))
        .retain(|p| p != "bin_names");
    let empty = |list: &Value| list.as_array().is_some_and(|a| a.is_empty());
    if empty(&run["held"]) && empty(&run["remaining"]) && run["files_not_matching"] == 0 {
        run["status"] = json!("complete");
    }
    r
}

/// The head of an end screen of a confirmed run: the first unindented line before its ` — `
/// total. Only for a result without a tidy step, whose screen has no other such line.
fn headline(out: &str) -> &str {
    out.lines()
        .filter(|l| !l.starts_with(' '))
        .find_map(|l| l.split_once(" — ").map(|(head, _)| head))
        .unwrap_or_else(|| panic!("fixture: no headline:\n{out}"))
}

/// The two heads a confirmed run can end with, taken from the screen itself: done from a clean
/// run, partly applied from the same result with a git hook step that failed.
fn heads(lang: Lang) -> (String, String) {
    let up = ready();
    let mut clean = without_layout_hold(&layer_applied(&up));
    assert_eq!(clean["run"]["status"], "complete", "fixture: {clean}");
    let done = headline(&drawn(&up, &clean, lang)).to_string();
    clean["git_hooks_result"] = json!({"state": "failed", "message": "m"});
    let partly = headline(&drawn(&up, &clean, lang)).to_string();
    assert_ne!(done, partly, "fixture: {lang:?}");
    (done, partly)
}

/// The run ends with the head `want` and its total, and not with the head `other`.
fn assert_head(out: &str, want: &str, other: &str) {
    let starts = |head: &str| {
        let head = format!("{head} — ");
        out.lines().any(|l| l.starts_with(&head))
    };
    assert!(starts(want), "no `{want}` headline:\n{out}");
    assert!(!starts(other), "a `{other}` headline:\n{out}");
}

// ------------------------------------------------------------------------- screen_preview_

// SPEC-20261128-home-tidy-update-step AC-8
#[test]
fn screen_preview_check_row_holds_the_four_counts() {
    let up = counted_home();
    let p = preview(&up);
    assert_eq!(p["nothing_to_apply"], false, "fixture: {p}");
    let all = items(&p["tidy"]);
    let count = |action: &str, held: bool| {
        all.iter()
            .filter(|i| i["action"] == action && i["held"].is_string() == held)
            .count()
    };
    let archive = count("archive", false);
    let delete = count("delete", false);
    let held = count("archive", true) + count("delete", true);
    // SPEC-20261204-update-progress-tidy REQ-5: the preview summarizes the kept items per
    // folder, one row with the folder's count; the kept total is the sum of those counts.
    let kept: usize = all
        .iter()
        .filter(|i| i["action"] == "keep")
        .map(|i| i["count"].as_u64().unwrap_or(1) as usize)
        .sum();
    // Four numbers that are there and differ, so their order can be told.
    let mut distinct = vec![archive, delete, held, kept];
    distinct.sort_unstable();
    distinct.dedup();
    assert!(
        distinct.len() == 4 && distinct[0] > 0,
        "fixture: {archive}, {delete}, {held}, {kept}: {p}"
    );
    assert_eq!(count("keep", true), 0, "fixture: a kept item is held: {p}");
    for lang in LANGS {
        let v = view(&up, lang);
        for out in [question(&p, &v), screen(&p, Asked::NotAsked, &v)] {
            let (mark, text) = tidy_row(&out);
            // Information: neither the warning mark nor the error mark.
            assert!(!["!", "✗"].contains(&mark), "{lang:?}: {mark}: {out}");
            let mut found = numbers(text).into_iter();
            for want in [archive, delete, held, kept] {
                assert!(
                    found.any(|n| n == want),
                    "{lang:?}: archive, delete, held, kept = {archive}, {delete}, {held}, {kept} \
                     in that order: {text}"
                );
            }
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-8
#[test]
fn screen_preview_end_screens_list_each_candidate_and_the_whole_pick_command() {
    let up = counted_home();
    let p = preview(&up);
    let command = string(&p["tidy"]["confirm_with"]);
    for lang in LANGS {
        for (asked, out) in end_screens(&p, &view_at(&up, lang, 100)) {
            for i in items(&p["tidy"]).iter().filter(|i| i["action"] != "keep") {
                let path = string(&i["path"]);
                let size = format!("{} B", i["bytes"].as_u64().unwrap());
                let action = string(&i["action"]);
                let word = action_word(lang, action);
                let line = out
                    .lines()
                    .find(|l| l.contains(path) && l.contains(word) && l.contains(&size))
                    .unwrap_or_else(|| {
                        panic!("{lang:?} {asked:?}: no line for {path} with {size}:\n{out}")
                    });
                assert_no_english_word(&out, lang, path, action);
                assert_eq!(
                    line.contains(held_words(lang)),
                    i["held"].is_string(),
                    "{lang:?} {asked:?}: {line}"
                );
            }
            assert!(
                !out.contains("kept-unlisted"),
                "{lang:?} {asked:?}: a kept item is listed:\n{out}"
            );
            assert!(
                out.contains(command),
                "{lang:?} {asked:?}: `{command}` whole:\n{out}"
            );
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-8
#[test]
fn screen_preview_with_every_candidate_held_lists_them_and_shows_no_command() {
    let up = bare();
    put(&up.moai.join("tmp-held-full/f"), 48);
    fs::create_dir_all(up.moai.join("tmp-held-empty")).unwrap();
    let p = preview(&up);
    assert!(
        items(&p["tidy"])
            .iter()
            .filter(|i| i["action"] != "keep")
            .all(|i| i["held"].is_string()),
        "fixture: {p}"
    );
    for lang in LANGS {
        for (asked, out) in end_screens(&p, &view_at(&up, lang, 100)) {
            for (path, action, size) in [
                ("tmp-held-full", "archive", "48 B"),
                ("tmp-held-empty", "delete", "0 B"),
            ] {
                assert_line(
                    &out,
                    &[path, action_word(lang, action), size, held_words(lang)],
                );
                assert_no_english_word(&out, lang, path, action);
            }
            assert!(
                !out.contains("--confirm-tidy"),
                "{lang:?} {asked:?}: a command with nothing to pick:\n{out}"
            );
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-8
#[test]
fn screen_preview_up_to_date_screen_stays_up_to_date_and_still_lists() {
    let up = ready();
    layer_applied(&up);
    let p = preview(&up);
    assert_eq!(p["nothing_to_apply"], true, "fixture: {p}");
    let mut without = p.clone();
    without.as_object_mut().unwrap().remove("tidy");
    let command = string(&p["tidy"]["confirm_with"]);
    for lang in LANGS {
        let before = drawn(&up, &without, lang);
        assert!(before.contains(up_to_date(lang)), "fixture: {before}");
        let out = drawn(&up, &p, lang);
        assert!(out.contains(up_to_date(lang)), "{lang:?}: {out}");
        for (path, action, size) in [
            ("tmp-alpha", "archive", "64 B"),
            ("rescue", "delete", "0 B"),
        ] {
            assert_line(&out, &[path, action_word(lang, action), size]);
            assert_no_english_word(&out, lang, path, action);
        }
        assert!(out.contains(command), "{lang:?}: {out}");
    }
}

// SPEC-20261128-home-tidy-update-step AC-8
#[test]
fn screen_preview_at_width_40_cuts_no_path_and_no_command() {
    let up = home_with(&[(LONG, 64)], &[]);
    let p = preview(&up);
    let command = string(&p["tidy"]["confirm_with"]);
    for lang in LANGS {
        for (asked, out) in end_screens(&p, &view_at(&up, lang, 40)) {
            assert!(
                out.lines().any(|l| l.contains(LONG)),
                "{lang:?} {asked:?}: the path is cut or missing:\n{out}"
            );
            assert!(
                out.lines().any(|l| l.contains(command)),
                "{lang:?} {asked:?}: the command is cut or missing:\n{out}"
            );
        }
    }
}

// SPEC-20261208-star-notice AC-4 (REQ-4): the pick command is a step still to confirm, so the
// up-to-date screen that names it ends with no notice; once the pick ran, it does.
#[test]
fn star_notice_waits_for_the_pick_of_the_tidy_step() {
    const DOCS_URL: &str = "https://adk.mo.ai.kr";
    let up = ready();
    layer_applied(&up);
    let p = preview(&up);
    let mut without = p.clone();
    without.as_object_mut().unwrap().remove("tidy");
    moai_cli::update_tux::set_notice_language(Some("en"));
    for lang in LANGS {
        let clean = drawn(&up, &without, lang);
        assert!(clean.contains(DOCS_URL), "fixture: {clean}");
        let waiting = drawn(&up, &p, lang);
        assert!(!waiting.contains(DOCS_URL), "{lang:?}: {waiting}");
    }
    let r = picked(&up, false, &["tmp-alpha", "tmp-beta", "rescue"]);
    assert_eq!(r["tidy_result"]["state"], "committed", "fixture: {r}");
    for lang in LANGS {
        let out = drawn(&up, &r, lang);
        assert!(out.contains(DOCS_URL), "{lang:?}: {out}");
    }
}

// -------------------------------------------------------------------------- screen_result_

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_without_confirm_shows_state_items_and_the_restore_command_once() {
    let up = ready();
    let r = picked(&up, false, &["tmp-alpha", "rescue"]);
    assert_eq!(r["tidy_result"]["state"], "committed", "fixture: {r}");
    for lang in LANGS {
        let out = drawn(&up, &r, lang);
        assert_state(&out, lang, COMMITTED);
        assert_item_lines(&out, lang, &r);
        assert_restore_once(&up, &r, &out);
        assert!(
            !out.contains("--confirm-tidy"),
            "{lang:?}: the old pick command:\n{out}"
        );
    }
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_with_confirm_shows_state_items_and_keeps_the_done_headline() {
    let up = ready();
    let r = without_layout_hold(&picked(&up, true, &["tmp-alpha", "rescue"]));
    assert_eq!(r["tidy_result"]["state"], "committed", "fixture: {r}");
    for lang in LANGS {
        let (done, partly) = heads(lang);
        let out = drawn(&up, &r, lang);
        assert_head(&out, &done, &partly);
        assert_state(&out, lang, COMMITTED);
        assert_item_lines(&out, lang, &r);
        assert_restore_once(&up, &r, &out);
        assert!(!out.contains("--confirm-tidy"), "{lang:?}: {out}");
    }
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_alone_on_an_up_to_date_home_still_shows_the_result() {
    let up = ready();
    layer_applied(&up);
    let r = picked(&up, false, &["tmp-alpha"]);
    assert_eq!(r["nothing_to_apply"], true, "fixture: {r}");
    for lang in LANGS {
        let out = drawn(&up, &r, lang);
        assert_state(&out, lang, COMMITTED);
        assert_item_lines(&out, lang, &r);
        assert_restore_once(&up, &r, &out);
        assert!(!out.contains("--confirm-tidy"), "{lang:?}: {out}");
    }
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_skipped_item_shows_its_reason_and_confirm_ends_partly_applied() {
    for confirm in [true, false] {
        let up = skipping_home();
        let mut r = picked(&up, confirm, &["tmp-alpha", "tmp-locked"]);
        if confirm {
            r = without_layout_hold(&r);
        }
        assert_eq!(r["tidy_result"]["state"], "partial", "fixture: {r}");
        assert!(
            items(&r["tidy_result"])
                .iter()
                .any(|i| i["state"] == "skipped" && i["reason"].is_string()),
            "fixture: {r}"
        );
        for lang in LANGS {
            let out = drawn(&up, &r, lang);
            if confirm {
                let (done, partly) = heads(lang);
                assert_head(&out, &partly, &done);
            }
            assert_state(&out, lang, PARTIAL);
            assert_item_lines(&out, lang, &r);
            assert_restore_once(&up, &r, &out);
            assert!(!out.contains("--confirm-tidy"), "{lang:?}: {out}");
        }
    }
}

// SPEC-20261225-update-screen-language REQ-6, REQ-7
#[test]
fn screen_result_says_a_fixed_skip_reason_in_the_screen_language() {
    // Edits of a real result: one run cannot produce every reason.
    let up = skipping_home();
    let real = picked(&up, false, &["tmp-locked"]);
    let path = string(&real["tidy_result"]["items"][0]["path"]).to_string();
    for (state, reason, ko) in [
        ("skipped", "in_use", "이전 Go 버전 세션이 실행 중이에요"),
        (
            "skipped",
            "in_use_unknown",
            "이전 Go 버전이 실행 중인지 확인할 수 없어요",
        ),
        (
            "skipped",
            "receipt_not_written",
            "실행 기록을 쓰지 못했어요",
        ),
        (
            "skipped",
            "secret_name: a/.env",
            "비밀 값이 들어 있을 수 있는 이름이에요: a/.env",
        ),
        ("skipped", "link: a/l", "링크예요: a/l"),
        (
            "skipped",
            "special_file: a/s is not a folder",
            "폴더가 아니에요: a/s",
        ),
        ("skipped", "special_file: a/s", "일반 파일이 아니에요: a/s"),
        (
            "skipped",
            "over_limit: the walk stopped at a/b",
            "상한을 넘어 a/b 경로에서 확인을 멈췄어요",
        ),
        (
            "skipped",
            "unsafe_path: ../a",
            "안전하지 않은 경로예요: ../a",
        ),
        ("kept", "not_empty: a/d", "폴더가 비어 있지 않아요: a/d"),
        // An error, an unknown value and the reason of a failed item stay as written.
        (
            "skipped",
            "unreadable: a/f: permission denied",
            "unreadable: a/f: permission denied",
        ),
        ("skipped", "some_new_code", "some_new_code"),
        ("failed", "receipt_not_written", "receipt_not_written"),
        ("partly_removed", "not_empty: a/d", "not_empty: a/d"),
    ] {
        let mut r = real.clone();
        r["tidy_result"]["items"][0]["state"] = json!(state);
        r["tidy_result"]["items"][0]["reason"] = json!(reason);
        for (lang, shown) in [(Lang::Ko, ko), (Lang::En, reason)] {
            let out = drawn(&up, &r, lang);
            assert_line(&out, &[&path, state_word(lang, state), shown]);
            if shown != reason {
                assert!(!out.contains(reason), "{lang:?}: `{reason}` left:\n{out}");
            }
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_error_shows_the_message_and_ends_partly_applied() {
    let (up, r) = errored();
    let r = without_layout_hold(&r);
    let message = string(&r["tidy_result"]["message"]);
    for lang in LANGS {
        let (done, partly) = heads(lang);
        let out = drawn(&up, &r, lang);
        assert_head(&out, &partly, &done);
        assert_state(&out, lang, ERROR);
        assert!(
            out.contains(&*visible(message)),
            "{lang:?}: `{message}`:\n{out}"
        );
        assert!(!out.contains("tidy-restore"), "{lang:?}: {out}");
        assert!(!out.contains("--confirm-tidy"), "{lang:?}: {out}");
    }
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_says_a_receipt_not_written_and_why_an_item_is_partly_in_place() {
    // Edits of a real result: no run can be made to produce these two states.
    let receipt_lines = |out: &str| out.lines().filter(|l| l.contains("receipt")).count();
    for confirm in [true, false] {
        let up = ready();
        let mut written = picked(&up, confirm, &["tmp-alpha"]);
        let mut r = written.clone();
        r["tidy_result"]["state"] = json!("partial");
        r["tidy_result"]["receipt"] = json!("not_written");
        r["tidy_result"]["items"][0]["state"] = json!("partly_removed");
        r["tidy_result"]["items"][0]["reason"] = json!("source_changed:tmp-alpha/f");
        if confirm {
            // The record has to say the same as the edited step: the product builds it again.
            r["run"] = moai_cli::update::run_receipt::build(&up.home, &r);
            r = without_layout_hold(&r);
            written = without_layout_hold(&written);
        }
        for lang in LANGS {
            let out = drawn(&up, &r, lang);
            if confirm {
                let (done, partly) = heads(lang);
                assert_head(&out, &partly, &done);
            }
            assert_state(&out, lang, PARTIAL);
            assert_item_lines(&out, lang, &r);
            assert!(
                receipt_lines(&out) > receipt_lines(&drawn(&up, &written, lang)),
                "{lang:?} confirm {confirm}: no line says the receipt was not written:\n{out}"
            );
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_with_nothing_archived_names_no_restore_command() {
    for confirm in [false, true] {
        let up = ready();
        let r = picked(&up, confirm, &["rescue"]);
        assert!(r["revert"]["tidy"].is_null(), "fixture: {r}");
        for lang in LANGS {
            let out = drawn(&up, &r, lang);
            assert_state(&out, lang, COMMITTED);
            assert_item_lines(&out, lang, &r);
            assert!(!out.contains("tidy-restore"), "{lang:?}: {out}");
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_at_width_40_cuts_no_path_and_no_command() {
    for confirm in [false, true] {
        let up = home_with(&[(LONG, 64)], &[]);
        let r = picked(&up, confirm, &[LONG]);
        let command = restore_command(&up, &r);
        for lang in LANGS {
            let out = screen(&r, Asked::NotAsked, &view_at(&up, lang, 40));
            assert!(
                out.lines().any(|l| l.contains(LONG)),
                "{lang:?} confirm {confirm}: the path is cut or missing:\n{out}"
            );
            assert!(
                out.lines().any(|l| l.contains(&command)),
                "{lang:?} confirm {confirm}: the command is cut or missing:\n{out}"
            );
        }
    }
}

/// The `tidy` entries of `run.parts`.
fn tidy_parts(run: &Value) -> usize {
    run["parts"]
        .as_array()
        .unwrap_or_else(|| panic!("no run.parts: {run}"))
        .iter()
        .filter(|p| p["part"] == "tidy")
        .count()
}

fn names_tidy(list: &Value) -> bool {
    list.as_array()
        .is_some_and(|a| a.iter().any(|p| p == "tidy"))
}

// SPEC-20261128-home-tidy-update-step AC-9 (D-8)
#[test]
fn screen_result_run_record_has_a_done_tidy_part_when_committed() {
    let clean = layer_applied(&ready());
    assert_eq!(tidy_parts(&clean["run"]), 0, "a run without picks: {clean}");
    let up = ready();
    let r = picked(&up, true, &["tmp-alpha"]);
    assert_eq!(r["tidy_result"]["state"], "committed", "fixture: {r}");
    let run = &r["run"];
    assert_eq!(tidy_parts(run), 1, "no tidy part: {run}");
    assert!(!names_tidy(&run["remaining"]), "{run}");
    assert!(!names_tidy(&run["held"]), "{run}");
    assert_eq!(run["status"], clean["run"]["status"], "{run}");
}

// SPEC-20261128-home-tidy-update-step AC-9 (D-8)
#[test]
fn screen_result_run_record_leaves_tidy_remaining_when_not_committed() {
    let skipping = skipping_home();
    let partial = picked(&skipping, true, &["tmp-alpha", "tmp-locked"]);
    assert_eq!(
        partial["tidy_result"]["state"], "partial",
        "fixture: {partial}"
    );
    let (_up, error) = errored();
    for r in [&partial, &error] {
        let run = &r["run"];
        assert_eq!(tidy_parts(run), 1, "no tidy part: {run}");
        assert_eq!(run["status"], "partial", "{run}");
        assert!(names_tidy(&run["remaining"]), "{run}");
    }
    // `not_written` under `receipt` says no receipt was written: it is never one. The record is
    // built here from an edited result with no skill files in it, so nothing is read from disk.
    let mut edited = partial.clone();
    edited["result"] = Value::Null;
    edited["tidy_result"]["receipt"] = json!("not_written");
    let run = moai_cli::update::run_receipt::build(&skipping.home, &edited);
    assert!(names_tidy(&run["remaining"]), "{run}");
    assert!(
        run["not_compared"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|p| p["receipt"] != "not_written"),
        "{run}"
    );
}

/// `moai update ARGS` on a person's terminal with the screens on; returns what it showed.
fn terminal(up: &Up, args: &[String]) -> String {
    let shown = Terminal::new(&up.exe)
        .args(["update"])
        .args(args)
        .env("PATH", common::git::path_env())
        .env("HOME", &up.home)
        .env("LC_ALL", "C")
        .env("TERM", "xterm-256color")
        .env("NO_COLOR", "1")
        .env("COLUMNS", "200")
        .cwd(&up.home)
        .run();
    assert_eq!(shown.code, Some(0), "{}", shown.text);
    assert!(
        !shown.text.contains("\"protocol_version\""),
        "fixture: no screens: {}",
        shown.text
    );
    shown.text
}

fn assert_terminal_run(confirm: bool) {
    let pick = "tmp-tidy-alpha";
    let up = home_with(&[(pick, 64)], &[]);
    let out = terminal(&up, &run_args(&up, confirm, &[pick]));
    assert!(!up.moai.join(pick).exists(), "fixture: not archived: {out}");
    let stamps: Vec<String> = fs::read_dir(up.moai.join("archive"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(stamps.len(), 1, "fixture: {stamps:?}");
    let command = moai_cli::update_tidy::revert(
        &json!({"archive": stamps[0], "items": [{"archive_item": "i"}]}),
    )
    .unwrap();
    let revert = json!({"revert": {"tidy": command}});
    assert_restore_once(&up, &revert, &out);
    assert!(out.contains(pick), "the picked path: {out}");
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_on_a_terminal_without_confirm_shows_the_restore_command_and_the_pick() {
    assert_terminal_run(false);
}

// SPEC-20261128-home-tidy-update-step AC-9
#[test]
fn screen_result_on_a_terminal_with_confirm_shows_the_restore_command_and_the_pick() {
    assert_terminal_run(true);
}

// ---------------------------------------------------------------------------- screen_text_

/// A name with an escape sequence and a newline; the text after the newline is `second`.
fn hostile(second: &str) -> String {
    format!("tmp-\u{1b}[31mred\n{second}")
}

/// No control byte of the text reaches the terminal and its newline starts no line.
fn assert_shown_not_sent(out: &str, text: &str, second: &str) {
    assert!(
        !out.contains('\u{1b}'),
        "an escape byte reaches the output: {out:?}"
    );
    assert!(
        !out.lines().any(|l| l.trim_start().starts_with(second)),
        "a newline of the text starts a line:\n{out}"
    );
    assert!(
        out.contains(&*visible(text)),
        "`{}` is not shown:\n{out}",
        visible(text)
    );
}

// SPEC-20261128-home-tidy-update-step AC-10
#[test]
fn screen_text_preview_shows_the_control_characters_of_a_name() {
    // An edit of a real preview, so the name and the reason are exactly these.
    let up = ready();
    let mut p = preview(&up);
    let name = hostile("SECONDNAME");
    let item = p["tidy"]["items"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|i| i["action"] == "archive")
        .unwrap();
    item["path"] = json!(name);
    item["reason"] = json!(hostile("SECONDREASON"));
    for lang in LANGS {
        for (_, out) in end_screens(&p, &view(&up, lang)) {
            assert!(
                !out.lines()
                    .any(|l| l.trim_start().starts_with("SECONDREASON")),
                "{lang:?}: {out}"
            );
            assert_shown_not_sent(&out, &name, "SECONDNAME");
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-10
#[test]
fn screen_text_result_shows_the_control_characters_of_path_reason_and_message() {
    for confirm in [false, true] {
        let up = skipping_home();
        let real = picked(&up, confirm, &["tmp-locked"]);
        let (name, reason, message) = (
            hostile("SECONDNAME"),
            hostile("SECONDREASON"),
            hostile("SECONDMESSAGE"),
        );
        let mut skipped = real.clone();
        skipped["tidy_result"]["items"][0]["path"] = json!(name);
        skipped["tidy_result"]["items"][0]["reason"] = json!(reason);
        let mut failed = real.clone();
        failed["tidy_result"] = json!({"state": "error", "message": message});
        for lang in LANGS {
            let out = drawn(&up, &skipped, lang);
            assert_shown_not_sent(&out, &name, "SECONDNAME");
            assert_shown_not_sent(&out, &reason, "SECONDREASON");
            let out = drawn(&up, &failed, lang);
            assert_shown_not_sent(&out, &message, "SECONDMESSAGE");
        }
    }
}

// ----------------------------------------------------------------------- screen_unchanged_

/// Every screen of a result that has neither `tidy` nor `tidy_result`.
fn assert_no_tidy_text(up: &Up, result: &Value) {
    assert!(
        result.get("tidy").is_none() && result.get("tidy_result").is_none(),
        "fixture: {result}"
    );
    for lang in LANGS {
        let v = view(up, lang);
        let mut screens = vec![question(result, &v)];
        screens.extend(end_screens(result, &v).into_iter().map(|(_, out)| out));
        for out in screens {
            let lower = out.to_lowercase();
            assert!(!lower.contains("tidy"), "{lang:?}: {out}");
            assert!(!out.contains("24시간 안에 바뀜"), "{lang:?}: {out}");
            assert!(!out.contains(held_words(Lang::En)), "{lang:?}: {out}");
        }
    }
}

// SPEC-20261128-home-tidy-update-step AC-11
#[test]
fn screen_unchanged_preview_without_a_candidate_says_nothing_of_tidy() {
    let up = bare();
    put(&up.moai.join("backups/b.tar"), 9);
    age(&up.moai);
    let before = command(&up, &[]);
    assert_eq!(before["nothing_to_apply"], false, "fixture: {before}");
    assert_no_tidy_text(&up, &before);
    layer_applied(&up);
    let latest = command(&up, &[]);
    assert_eq!(latest["nothing_to_apply"], true, "fixture: {latest}");
    assert_no_tidy_text(&up, &latest);
}

// SPEC-20261128-home-tidy-update-step AC-11
#[test]
fn screen_unchanged_applied_run_without_picks_says_nothing_of_tidy() {
    // The HOME has candidates: only a pick makes an applied result speak of them.
    let up = ready();
    let r = layer_applied(&up);
    assert_eq!(r["mode"], "applied", "fixture: {r}");
    assert_no_tidy_text(&up, &r);
}

// ------------------------------------------------------------------------ inventory_scan_

/// One entry of the inventory JSON, by name.
fn scan_entry(inv: &Value, name: &str) -> Value {
    inv["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == json!(name))
        .unwrap_or_else(|| panic!("no `{name}` entry: {inv}"))
        .clone()
}

/// An archive candidate: one old report and the thresholds that make every report one.
fn candidate_options(entry_limit: usize) -> moai_cli::tidy::Options {
    moai_cli::tidy::Options::new(
        &[
            "reports.max_mib=0".to_string(),
            "reports.archive_after_days=0".to_string(),
        ],
        Vec::new(),
        entry_limit,
        moai_cli::tidy::DEFAULT_TIME_LIMIT_SECS,
    )
    .unwrap()
}

/// SPEC-20261204-update-progress-tidy AC-2 (REQ-3, REQ-4): a non-candidate top-level entry
/// (`build`, not a candidate kind) is visited at its top level only — its direct entries are
/// stat'ed, the deeper ones are never read — while a candidate kind (`reports`) is walked in
/// full; nothing is over the limit, so the plan is not partial.
#[test]
fn the_scan_visits_a_non_candidate_top_level_entry_at_its_top_level_only() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path();
    let moai = home.join(MOAI);
    // `build` holds a direct file and a deeper one: descending would count two files.
    fs::create_dir_all(moai.join("build/inner")).unwrap();
    fs::write(moai.join("build/top-file"), b"t").unwrap();
    fs::write(moai.join("build/inner/deep-file"), b"d").unwrap();
    fs::create_dir_all(moai.join("reports/p")).unwrap();
    fs::write(moai.join("reports/p/day-0001.md"), b"report").unwrap();
    let opts = candidate_options(moai_cli::tidy::DEFAULT_ENTRY_LIMIT);

    let inv = moai_cli::tidy::run_inventory(home, &opts).unwrap();
    let build = scan_entry(&inv, "build");
    assert_eq!(
        build["files"], 1,
        "the deep file was read; only the direct entries may be: {build}"
    );
    assert_eq!(build["over_limit"], false, "{build}");
    let reports = scan_entry(&inv, "reports");
    assert_eq!(
        reports["files"], 1,
        "a candidate kind is walked in full: {reports}"
    );

    // No limit was hit, so the plan is not partial.
    let plan = moai_cli::tidy::run_plan(home, &opts).unwrap();
    assert_eq!(plan["partial"], json!(false), "{plan}");
}

/// SPEC-20261204-update-progress-tidy AC-2 (REQ-3): the scan visits the top-level entries
/// with the candidate kinds first; the inventory lists the entries in that visit order.
///
/// @cc:later: EXPECTED_RED on the base, which visits the entries alphabetically: `build`
/// comes first and the 30-second budget dies in it before `reports` is reached.
#[test]
fn the_scan_visits_the_candidate_kinds_before_the_rest() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path();
    let moai = home.join(MOAI);
    fs::create_dir_all(moai.join("build")).unwrap();
    fs::create_dir_all(moai.join("reports/p")).unwrap();
    fs::create_dir_all(moai.join("receipts/x")).unwrap();
    let opts = candidate_options(moai_cli::tidy::DEFAULT_ENTRY_LIMIT);
    let inv = moai_cli::tidy::run_inventory(home, &opts).unwrap();
    let names: Vec<String> = inv["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["name"].as_str().map(str::to_string))
        .collect();
    let at = |name: &str| {
        names
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no {name}: {names:?}"))
    };
    // The candidate kinds come before the big non-candidate folder.
    for kind in ["reports", "receipts"] {
        assert!(
            at(kind) < at("build"),
            "`{kind}` must come before `build`: {names:?}"
        );
    }
}

/// SPEC-20261204-update-progress-tidy AC-2 (REQ-4): a scan the limit stopped marks its plan
/// partial — the reached candidates stay listed, so the plan is never an empty list that
/// passes a subset off as the whole result. The walk stops through the same flag the time
/// limit sets (`over`); the entry limit reaches it in a test without a wall clock.
///
/// @cc:later: EXPECTED_RED on the base, whose plan carries no partial mark at all.
#[test]
fn a_plan_whose_scan_hits_its_limit_is_marked_partial() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path();
    let moai = home.join(MOAI);
    // More direct files than the entry limit allows.
    fs::create_dir_all(moai.join("build")).unwrap();
    for i in 0..40 {
        fs::write(moai.join(format!("build/f-{i:03}")), b"x").unwrap();
    }
    fs::create_dir_all(moai.join("reports/p")).unwrap();
    fs::write(moai.join("reports/p/day-0001.md"), b"report").unwrap();
    age(&moai.join("reports/p/day-0001.md"));

    let opts = candidate_options(30);
    let plan = moai_cli::tidy::run_plan(home, &opts).unwrap();
    let archive: Vec<String> = plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"].as_str() == Some("archive"))
        .filter_map(|i| i["path"].as_str().map(str::to_string))
        .collect();
    assert!(
        archive.iter().any(|p| p.starts_with("reports/")),
        "the reports candidate stays listed beside the limit: {plan}"
    );
    assert_eq!(plan["partial"], json!(true), "{plan}");
    // SPEC-20261207-update-tidy-stable REQ-3, REQ-6: no digest, and `tidy-apply` refuses the
    // partial walk before anything moves, whatever digest it is given.
    assert!(plan["digest"].is_null(), "{plan}");
    let picks = ["reports/p/day-0001.md".to_string()];
    for confirm in [moai_cli::digest(b""), "sha256:anything".to_string()] {
        let request = moai_cli::tidy::apply::Request {
            picks: &picks,
            confirm: &confirm,
            permission: "tidy-stable test pick",
        };
        let refused = moai_cli::tidy::apply::apply(home, &opts, &request).unwrap_err();
        assert!(refused.contains("partial"), "{refused}");
        assert!(refused.contains("nothing applied"), "{refused}");
    }
    assert!(moai.join("reports/p/day-0001.md").exists());
}

// SPEC-20261207-update-tidy-stable AC-5 (REQ-5): a partial plan has no digest and no confirm
// command, so the candidates it did reach are listed with the reason instead of a pick command.
#[test]
fn screen_preview_a_partial_plan_says_why_it_has_no_confirm_command() {
    let up = ready();
    let mut p = preview(&up);
    p["tidy"]["partial"] = json!(true);
    p["tidy"]["digest"] = json!(null);
    p["tidy"].as_object_mut().unwrap().remove("confirm_with");
    for lang in LANGS {
        let reason = if lang == Lang::Ko {
            "확인할 수 없어요"
        } else {
            "cannot be confirmed"
        };
        let out = drawn(&up, &p, lang);
        assert!(out.contains(reason), "{lang:?}: no reason line:\n{out}");
        assert!(
            !out.contains("--confirm-tidy"),
            "{lang:?}: a pick command for a partial plan:\n{out}"
        );
    }
}

// SPEC-20261204-update-progress-tidy AC-2 (REQ-4): the tidy row names a partial scan in both
// languages, also when every reached item is a keep and no candidate exists — the screen
// never reports the reached subset as the whole state folder.
#[test]
fn screen_preview_a_partial_plan_is_named_on_the_tidy_row() {
    let up = ready();
    let mut p = preview(&up);
    p["tidy"]["partial"] = json!(true);
    for lang in LANGS {
        let words = if lang == Lang::Ko {
            "일부만 훑었어요"
        } else {
            "partly scanned"
        };
        let out = drawn(&up, &p, lang);
        let (mark, text) = tidy_row(&out);
        assert!(!["!", "✗"].contains(&mark), "{lang:?}: {mark}: {out}");
        assert!(text.contains(words), "{lang:?}: {text:?}");

        // The user-facing half of REQ-4: a partial scan whose reached items are all keeps
        // still has a tidy key (the preview shows it), so the row exists on the up-to-date
        // screen too — with no candidate rows and no pick command, only the counts and the
        // partial word.
        let mut keeps = preview(&up);
        keeps["nothing_to_apply"] = json!(true);
        keeps.as_object_mut().unwrap().insert(
            "tidy".into(),
            json!({
                "items": [{"action": "keep", "folder": "", "count": 3, "bytes": 9}],
                "digest": string(&p["tidy"]["digest"]),
                "confirm_with": string(&p["tidy"]["confirm_with"]),
                "partial": true,
            }),
        );
        let out = drawn(&up, &keeps, lang);
        let (_, text) = tidy_row(&out);
        assert!(text.contains(words), "{lang:?}: {text:?}");
        assert!(
            text.contains("3") || text.contains("3개"),
            "{lang:?}: {text:?}"
        );
        assert!(
            !out.contains("--confirm-tidy"),
            "{lang:?}: a pick command with no candidate:\n{out}"
        );
        assert!(
            !out.contains("tmp-alpha"),
            "{lang:?}: a candidate of the real plan listed:\n{out}"
        );
    }
}
