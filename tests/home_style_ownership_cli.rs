//! SPEC-20261122-output-style-moai-easy: the shipped style text (named MoAI-Easy then, MoAI-Style
//! since SPEC-20261127-output-style-moai-style) names only Claude Code, and
//! the installer takes a style file that equals the current render or an earlier shipped render
//! as MoAI's own while a real user edit stays a conflict. Against a temporary HOME only.
//!
//! The earlier renders are kept as fixtures (`tests/fixtures/home-style/render-1.md` to
//! `render-10.md`), rebuilt from the commits of the text history; their sha256 are the ones of
//! the SPEC decision D-4, for the fifth of SPEC-20261123-progress-board-flow-icons, for the
//! sixth of SPEC-20261122-statusline-limits-left (the one icon set), for the seventh, the
//! text before SPEC-20261124-card-flow-icons (D-8 there), for the eighth, the text before
//! SPEC-20261127-output-style-moai-style (the last one named MoAI-Easy), for the ninth,
//! the text whose progress board still listed done lines, for the tenth, the text before
//! SPEC-20261202-flow-icons (the user's re-picked flow icons), and for the eleventh, the text
//! before the wording principles left for the rules template
//! (SPEC-20261204-plain-terms-source).
//!
//! `ac10_` and `ac11_` below belong to SPEC-20261127-output-style-moai-style: the shipped text
//! holds a language-independent wording principle and a polish step and no word list, and the
//! translationese pairs live in an eval fixture outside the skill package.

mod common;
use moai_cli::home_style::{apply, plan, render_style_file, revert, Plan, SOURCE};
use std::fs;
use std::path::{Path, PathBuf};

const PERM: &str = "test-permission";
const STYLE: &str = ".claude/output-styles/MoAI-Style.md";
/// The record of what MoAI last wrote, below the state folder the resolver names for this HOME
/// (never a folder name written out here).
fn record_file(home: &Path) -> PathBuf {
    moai_cli::home_root::path(home)
        .join("home-style")
        .join("claude.json")
}
const RENDERS: [&str; 12] = [
    "render-1.md",
    "render-2.md",
    "render-3.md",
    "render-4.md",
    "render-5.md",
    "render-6.md",
    "render-7.md",
    "render-8.md",
    "render-9.md",
    "render-10.md",
    "render-11.md",
    "render-12.md",
];

fn package() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai")
}

fn fixture(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/home-style")
            .join(name),
    )
    .unwrap()
}

fn temp_home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    // The real path without the Windows verbatim `\\?\` prefix: the product plans and reports
    // the plain spelling (C-986), so a HOME in the verbatim one never prefixes its targets.
    let path = PathBuf::from(common::git::plain(
        fs::canonicalize(dir.path()).unwrap().to_str().unwrap(),
    ));
    (dir, path)
}

fn src() -> String {
    fs::read_to_string(package().join(SOURCE)).unwrap()
}

fn write(home: &Path, rel: &str, bytes: &str) {
    write_at(&home.join(rel), bytes);
}

fn write_at(p: &Path, bytes: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

fn record_naming(text: &str) -> String {
    format!(
        "{{\n  \"schema_version\": 1,\n  \"owned_sha256\": \"{}\"\n}}\n",
        moai_cli::digest(text.as_bytes())
    )
}

fn style_action(p: &Plan) -> String {
    p.targets
        .iter()
        .find(|t| t.kind == "style_file")
        .map(|t| t.action.clone())
        .unwrap()
}

/// A temporary package holding only what a plan reads: `SKILL.md` and the style source.
fn temp_package(source: &str) -> tempfile::TempDir {
    let pkg = tempfile::tempdir().unwrap();
    fs::write(pkg.path().join("SKILL.md"), "package\n").unwrap();
    let p = pkg.path().join(SOURCE);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, source).unwrap();
    pkg
}

/// AC-1 (REQ-1, REQ-2, REQ-3): the shipped text.
#[test]
fn the_shipped_source_names_only_claude_code_and_keeps_the_picked_sections() {
    let s = src();
    for word in ["Codex", "every coding tool", "Claude Code, Codex"] {
        assert!(!s.contains(word), "{word}");
    }
    for item in [
        "## Voice",
        "## Rhythm",
        "## Size",
        "## Banner",
        "## Progress board",
        "## Format",
        "four steps",
        "Understand",
        "Never call something done without evidence",
        "A simple question gets a short plain answer",
        "`<emoji> MoAI 🗿 <label> ─…`",
        "46 `─`",
        "▓▓▓▓▓▓░░░░",
    ] {
        assert!(s.contains(item), "{item}");
    }
    // The star marker and the old banner wording are gone.
    assert!(!s.contains('★'), "a star marker is left");
    assert!(!s.contains("MoAI-Easy ★"));
}

/// The progress board is the one progress display (SPEC-20261123-progress-board-flow-icons)
/// and uses the one icon set of the status line and the lane reports
/// (SPEC-20261124-card-flow-icons): the section holds a sample line for each open icon of the
/// table `moai_cli::statusline::icons`, the flow from a card to do to done, what stands beside
/// the flow, the line order with what needs the user first and the failed last, the bar that
/// counts done over total, and the turn-end rule; it withdraws the host's task list and leaves
/// the choice to no other file.
#[test]
fn the_progress_board_is_the_one_progress_display_with_flow_icons() {
    use moai_cli::statusline::icons;
    let s = src();
    let start = s.find("## Progress board").unwrap();
    let end = start + s[start..].find("## Format").unwrap();
    let section = &s[start..end];
    let order = icons::BOARD_ORDER;
    let open = order[2..8].join(" ");
    for item in [
        "The board is the one progress display".to_string(),
        "never use the host's task-list tool for progress".to_string(),
        "One icon set serves this board, the status line and the lane reports".to_string(),
        "Icons follow the flow of one piece of work".to_string(),
        "Order the lines so the eye lands on what matters".to_string(),
        format!("first what needs the user ({}, {})", order[0], order[1]),
        format!("then from nearest to done ({open})"),
        format!("and {} last", order[8]),
        "the bar counts done over total from real counts".to_string(),
        "When a turn ends while background work (subagents, shells, monitors) is still running, end it with this board.".to_string(),
    ] {
        assert!(section.contains(&item), "{item}");
    }
    // The nine open icons, each with the line of its own the table builds, in the sample's order.
    let mut at = 0;
    for line in icons::board_lines() {
        let found = section[at..]
            .find(&line)
            .unwrap_or_else(|| panic!("the sample board has no `{line}` line after byte {at}"));
        at += found + line.len();
    }
    // The flow is spelled once, from a card to do to done, and what stands beside it once.
    assert_eq!(section.matches(&icons::flow_sentence()).count(), 1);
    assert_eq!(section.matches(&icons::beside_sentence()).count(), 1);
    // The icons that left the set are nowhere in the style.
    for gone in icons::RETIRED {
        assert!(!s.contains(gone), "{gone} left the icon set");
    }
    let board_icons = icons::BOARD_ORDER;
    // Exactly one space between an icon (or its bracket) and its text: after an icon comes its
    // bracket, a comma, a closing parenthesis, or one space and then no second one.
    for icon in board_icons {
        for (i, _) in section.match_indices(icon) {
            let after = &section[i + icon.len()..];
            let after = after.strip_prefix(']').unwrap_or(after);
            if after.starts_with(',') || after.starts_with(')') {
                continue;
            }
            assert!(
                after.starts_with(' '),
                "{icon}: `{}`",
                &after[..after.len().min(12)]
            );
            assert!(
                !after[1..].starts_with(' '),
                "{icon}: more than one space before its text"
            );
        }
    }
    // The board no longer defers to another file, and the style names no task tool to use.
    assert!(!section.contains("rules/moai/flow.md"));
    for word in ["TaskCreate", "TaskUpdate", "TaskList", "TaskGet"] {
        assert!(!section.contains(word), "{word}");
    }
}

/// No shipped skill text tells a session to show progress in the host's task list, with one
/// exception (SPEC-20261215-lane-foreground REQ-8 and REQ-9): a lane shows its card steps
/// there. The board section of the style names the list once, to withdraw it for all other
/// progress, and the agent route holds the one paragraph about card steps. The files are
/// listed, not walked, so a new file is a deliberate addition here.
#[test]
fn no_other_shipped_skill_text_points_progress_to_the_task_list() {
    let files = [
        "SKILL.md",
        "references/audit.md",
        "references/flows/next-flow.md",
        "references/home/routing.md",
        "workflows/audit.md",
        "workflows/plan.md",
        "workflows/project.md",
        "workflows/read.md",
        "workflows/run.md",
        "workflows/sync.md",
        "workflows/update.md",
        "workflows/agent.md",
    ];
    // The one paragraph that may name the list; it is taken out of the agent route before the
    // words are looked for, so any second mention there still fails.
    const CARD_STEPS: &str = "Show each card's steps on the host's task list, where the host offers `TaskCreate` and `TaskUpdate`: at the take, create one task each for take, implement, check, READY and LANE-DONE, and mark each when it starts and when it ends.";
    for file in files {
        let mut text = fs::read_to_string(package().join(file)).unwrap();
        if file == "workflows/agent.md" {
            assert_eq!(text.matches(CARD_STEPS).count(), 1, "{file}");
            text = text.replace(CARD_STEPS, "");
        }
        let text = text.to_lowercase();
        for word in [
            "task list",
            "task-list",
            "tasklist",
            "taskcreate",
            "taskupdate",
        ] {
            assert!(!text.contains(word), "{file} names `{word}`");
        }
    }
    let style = src();
    assert_eq!(
        style.matches("task-list").count(),
        1,
        "the style names the task list once, to withdraw it"
    );
    assert!(
        style.contains("with one exception: that list shows a lane's card steps (take, implement, check, READY, LANE-DONE)."),
        "the one exception is the lane's card steps"
    );
}

/// AC-3 (REQ-4): the description is the one of the SPEC, with no double quote inside.
#[test]
fn the_rendered_description_has_no_double_quote_and_names_the_banner() {
    let out = render_style_file(&src());
    let line = out
        .lines()
        .find(|l| l.starts_with("description: "))
        .unwrap();
    assert_eq!(
        line,
        "description: \"Plain words, four steps (understand, plan, do, check), evidence before done, MoAI 🗿 banners and a progress board.\""
    );
    assert!(!line["description: \"".len()..line.len() - 1].contains('"'));
}

/// The sha256 of the earlier renders, kept in the SPEC (D-4) and, for the tenth, in the
/// approval history of SPEC-20261202-flow-icons, match the fixtures.
#[test]
fn the_fixtures_are_the_earlier_renders_of_the_spec() {
    let want: [&str; 12] = [
        "93e53607dd194da86abfbe7ea993303fff1d17af1a1a1ae6868788938ed785d2",
        "d4e1851a65eb0ed21d16de888925dc6ae8a7bcebcae45973e1b8cce884d75e67",
        "690c534220f9bb1614e27d608e56306da973e2fe7b53e2bc1a4d42d7d2b9c65e",
        "a31d966b0486f501839121832eb6a99d3fc718996b22a901e9e17884a0ab369e",
        "80e189d27dd7be365724bbba2f38f1eddb3c0e96801da4caf82535ce80181a65",
        "5f6b5fd1d93f3b0a4553ba74df113bba99bb018ca819120e1a25926fe242d006",
        "8468a4c95c48ab62975d13bac3041e60a393b2ba368f36c09544ef96df810847",
        "0c66f9d0662a8a2d6bb7aa73f6e2c623c33d43d27fe800abc51a230ae35389f3",
        "0fe1ffc214757da192091abf5954c02db7fc139ff35e7a0a06450c946640f935",
        "4956255b681ab842697f9a6a6300ce28eb4df8270106d84eb0201ad6b393a5e7",
        "4dca32a4018689b20544c1444118c135092fec36b65fe8a90e6b27f54a82611f",
        "6b651b93c0cedc1ac729a7164b7fab12584e852ef040ba36a9e201d09ce65f05",
    ];
    assert_eq!(want.len(), RENDERS.len());
    for (name, sha) in RENDERS.iter().zip(want) {
        assert_eq!(
            moai_cli::digest(fixture(name).as_bytes()),
            format!("sha256:{sha}"),
            "{name}"
        );
    }
}

/// The sha256 of the render of the shipped text today. A change of the template or of the
/// frontmatter makes this test fail until the outgoing render is appended to
/// `EARLIER_RENDERS` and this constant names the new one (AC-7, REQ-8).
const CURRENT_RENDER_SHA256: &str =
    "7383ce57db857fe588a34d8cb1e814d9a560c9848d885e812fd4fe5a86581ca7";

/// AC-7 (REQ-8): the list holds 64 hex digits each, all different, equal to the fixtures in
/// order, and never the current render, which is pinned here.
#[test]
fn the_earlier_renders_are_pinned_and_never_hold_the_current_one() {
    let list = moai_cli::home_style::EARLIER_RENDERS;
    // An empty list would pass every check below; it must name every fixture.
    assert_eq!(
        list.len(),
        RENDERS.len(),
        "the list and the fixtures differ in length"
    );
    assert!(!list.is_empty());
    for entry in list {
        assert_eq!(entry.len(), 64, "{entry}");
        assert!(entry
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    }
    let mut sorted = list.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), list.len(), "two entries are the same text");
    for (entry, name) in list.iter().zip(RENDERS) {
        assert_eq!(
            moai_cli::digest(fixture(name).as_bytes()),
            format!("sha256:{entry}"),
            "{name}"
        );
    }
    let current = moai_cli::digest(render_style_file(&src()).as_bytes());
    assert_eq!(
        current,
        format!("sha256:{CURRENT_RENDER_SHA256}"),
        "the render of the shipped text changed: append the outgoing render to EARLIER_RENDERS \
         (with a fixture), then pin the new one here"
    );
    assert!(!list.contains(&CURRENT_RENDER_SHA256));
}

/// AC-4 (REQ-5): a file equal to the current render is taken as owned although the record names
/// an earlier text or no text; the bytes stay and the record follows, so the next template
/// change updates it.
#[test]
fn a_style_file_equal_to_the_current_text_is_taken_as_owned() {
    let current = render_style_file(&src());
    for record in [
        Some(fixture("render-1.md")),
        Some(fixture("render-3.md")),
        None,
    ] {
        let (_t, home) = temp_home();
        write(&home, STYLE, &current);
        if let Some(r) = &record {
            write_at(&record_file(&home), &record_naming(r));
        }
        let p = plan(&home, &package()).unwrap();
        assert_eq!(style_action(&p), "merge", "record {:?}", record.is_some());
        apply(&home, &package(), &p.plan_digest, PERM).unwrap();
        assert_eq!(fs::read_to_string(home.join(STYLE)).unwrap(), current);
        assert_eq!(
            fs::read_to_string(record_file(&home)).unwrap(),
            record_naming(&current)
        );
        // Owned now: a changed template is an update, never a conflict.
        let next = temp_package(&format!("{}One more line.\n", src()));
        let p = plan(&home, next.path()).unwrap();
        assert_eq!(style_action(&p), "merge");
        // And an unchanged template leaves it alone.
        let p = plan(&home, &package()).unwrap();
        assert_eq!(style_action(&p), "unchanged");
    }
}

/// AC-5 (REQ-6): a file equal to any earlier shipped render is updated to the current one.
#[test]
fn a_style_file_equal_to_an_earlier_shipped_text_is_updated() {
    let current = render_style_file(&src());
    for name in RENDERS {
        for record in [None, Some("render-1.md")] {
            let (_t, home) = temp_home();
            write(&home, STYLE, &fixture(name));
            if let Some(r) = record {
                write_at(&record_file(&home), &record_naming(&fixture(r)));
            }
            let p = plan(&home, &package()).unwrap();
            assert_eq!(style_action(&p), "merge", "{name} {record:?}");
            apply(&home, &package(), &p.plan_digest, PERM).unwrap();
            assert_eq!(
                fs::read_to_string(home.join(STYLE)).unwrap(),
                current,
                "{name} {record:?}"
            );
        }
    }
}

/// AC-6 (REQ-7): a user edit on top of the current render, an earlier render or the text the
/// record names stays a conflict and keeps every byte.
#[test]
fn a_real_user_edit_stays_a_conflict_on_every_known_text() {
    let mut bases = vec![render_style_file(&src())];
    bases.extend(RENDERS.iter().map(|n| fixture(n)));
    for base in bases {
        let (_t, home) = temp_home();
        let edited = format!("{base}my own line\n");
        write(&home, STYLE, &edited);
        write_at(&record_file(&home), &record_naming(&base));
        let p = plan(&home, &package()).unwrap();
        assert_eq!(style_action(&p), "conflict");
        apply(&home, &package(), &p.plan_digest, PERM).unwrap();
        assert_eq!(fs::read_to_string(home.join(STYLE)).unwrap(), edited);
    }
    // A text that is none of them, with no record, is a conflict too.
    let (_t, home) = temp_home();
    write(&home, STYLE, "---\nname: MoAI-Style\n---\n\nmy own style\n");
    let p = plan(&home, &package()).unwrap();
    assert_eq!(style_action(&p), "conflict");
}

/// AC-8 (REQ-9): reverting an adoption or a replacement gives back the before bytes and the
/// record as it was (an absent record stays absent).
#[test]
fn reverting_an_adopted_or_replaced_style_file_gives_back_bytes_and_record() {
    let current = render_style_file(&src());
    // Adopt: the file is the current render, the record names an earlier text.
    let (_t, home) = temp_home();
    write(&home, STYLE, &current);
    let before_record = record_naming(&fixture("render-1.md"));
    write_at(&record_file(&home), &before_record);
    let p = plan(&home, &package()).unwrap();
    let id = apply(&home, &package(), &p.plan_digest, PERM).unwrap()["receipt"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        fs::read_to_string(record_file(&home)).unwrap(),
        record_naming(&current)
    );
    revert(&home, &id, PERM).unwrap();
    assert_eq!(fs::read_to_string(home.join(STYLE)).unwrap(), current);
    assert_eq!(
        fs::read_to_string(record_file(&home)).unwrap(),
        before_record
    );
    // Replace: the file is an earlier render and there was no record.
    let (_t, home) = temp_home();
    let earlier = fixture("render-2.md");
    write(&home, STYLE, &earlier);
    let p = plan(&home, &package()).unwrap();
    let id = apply(&home, &package(), &p.plan_digest, PERM).unwrap()["receipt"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(fs::read_to_string(home.join(STYLE)).unwrap(), current);
    revert(&home, &id, PERM).unwrap();
    assert_eq!(fs::read_to_string(home.join(STYLE)).unwrap(), earlier);
    assert!(
        !record_file(&home).exists()
            || !fs::read_to_string(record_file(&home))
                .unwrap()
                .contains(&moai_cli::digest(current.as_bytes())),
        "the record still names the text the revert took away"
    );
}

/// AC-9 (REQ-10): every target is below the HOME and a project folder with its own
/// `.claude/output-styles` is never written.
#[test]
fn the_style_is_never_written_below_a_project_folder() {
    let (_t, home) = temp_home();
    let (_p, project) = home_like_project();
    let before = tree(&project);
    let p = plan(&home, &package()).unwrap();
    for t in &p.targets {
        assert!(
            Path::new(&t.path).starts_with(&home),
            "{} is not below the HOME",
            t.path
        );
        assert!(
            !Path::new(&t.path).starts_with(&project),
            "{} is below the project",
            t.path
        );
    }
    apply(&home, &package(), &p.plan_digest, PERM).unwrap();
    assert_eq!(tree(&project), before);
}

fn home_like_project() -> (tempfile::TempDir, PathBuf) {
    let (t, path) = temp_home();
    write(
        &path,
        ".claude/output-styles/MoAI-Style.md",
        "project own\n",
    );
    write(&path, ".claude/settings.json", "{}\n");
    (t, path)
}

/// A character of the Hangul, kana or CJK ideograph blocks: text in a language other than English.
fn is_native_script(c: char) -> bool {
    matches!(
        c as u32,
        0x1100..=0x11FF | 0x3040..=0x30FF | 0x3130..=0x318F | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7A3
    )
}

fn eval_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(".moai/evals/style")
}

fn eval_json(name: &str) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(eval_root().join(name)).unwrap()).unwrap()
}

/// AC-10 (REQ-15..19) as reshaped by SPEC-20261204-plain-terms-source REQ-1 and REQ-2: the
/// style text keeps the language line, the verbatim-code line and the no-time-estimates line and
/// carries no wording principle, polish step or gloss rule — those live once, in the rules
/// template install renders into rules/moai.md. No word list here or there: no earlier gloss
/// rule, no per-language example words (the only text of another language is the name of the
/// Korean register), none of the eval pairs.
#[test]
fn ac10_the_style_text_holds_a_principle_and_a_polish_step_and_no_word_list() {
    let s = src();
    // The wording principles left the style text for the rules template (REQ-1).
    for gone in [
        "write the standard wording that working developers of that language and region actually use for software work",
        "never a dictionary rendering of the English word",
        "Polish before sending",
        "reread the reply as a developer who speaks that language",
        "English word order",
        "an awkward passive",
        "a particle or spacing that breaks the orthography of that language",
        "only when the reader may not know it",
        "never coin a native word",
        "plain word (English term)",
        "Plain words first",
        "Translate the labels",
    ] {
        assert!(!s.contains(gone), "the style text still holds {gone}");
    }
    // The rules template is where they live now, exactly once (REQ-2): the wording, the polish
    // and the gloss principles. The verbatim-code line stays in the style text alone.
    let rules = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai/references/home/routing.md"),
    )
    .expect("the rules template");
    for needle in [
        "write the standard wording that working developers of that language and region actually use for software work",
        "never a dictionary rendering of the English word",
        "Polish before sending",
        "reread the reply as a developer who speaks that language",
        "English word order",
        "an awkward passive",
        "a particle or spacing that breaks the orthography of that language",
        "only when the reader may not know it",
        "never coin a native word",
    ] {
        assert!(rules.contains(needle), "the rules template holds {needle}");
    }
    // The style keeps the verbatim-code line and the no-time-estimates line.
    assert!(
        s.contains("Keep code, commands, paths, identifiers and protocol lines exactly as written"),
        "the verbatim-code line stays in the style text"
    );
    assert!(s.contains("No time estimates"), "the order line stays");
    let rest = s.replace("해요체", "");
    if let Some(c) = rest.chars().find(|c| is_native_script(*c)) {
        panic!("a word of another language in the style text: {c}");
    }
    // None of the eval pairs' translationese is in the text.
    for case in eval_json("cases.json").as_array().unwrap() {
        let bad = case["translationese"].as_str().unwrap();
        assert!(!s.contains(bad), "{bad}");
    }
}

/// AC-11 (REQ-20): the translationese pairs live in the style folder of the evals (README, `cases.json`,
/// `controls.json`), every Korean pair has a source note, no other language has a pair, and
/// nothing of it is in the skill package or its manifest.
#[test]
fn ac11_the_translationese_pairs_live_in_an_eval_fixture_outside_the_package() {
    let readme = fs::read_to_string(eval_root().join("README.md")).unwrap();
    assert!(readme.contains("cases.json") && readme.contains("controls.json"));
    let cases = eval_json("cases.json");
    let cases = cases.as_array().unwrap();
    assert!(!cases.is_empty());
    let mut ids = std::collections::BTreeSet::new();
    for c in cases {
        let text = |key: &str| c[key].as_str().filter(|s| !s.trim().is_empty());
        let id = text("id").unwrap_or_else(|| panic!("a case has no id: {c}"));
        assert!(ids.insert(id.to_string()), "{id} is used twice");
        // Only a language whose wording a native speaker or an official source confirmed.
        assert_eq!(text("language"), Some("ko"), "{id}");
        let (bad, good) = (text("translationese").unwrap(), text("polished").unwrap());
        assert_ne!(bad, good, "{id}");
        assert!(text("source").is_some(), "{id} has no source note");
    }
    let controls = eval_json("controls.json");
    let controls = controls.as_array().unwrap();
    assert!(!controls.is_empty());
    for c in controls {
        assert!(c["id"].as_str().is_some_and(|s| !s.is_empty()), "{c}");
        assert!(c["text"].as_str().is_some_and(|s| !s.is_empty()), "{c}");
        assert!(c["why"].as_str().is_some_and(|s| !s.is_empty()), "{c}");
    }
    // Outside the skill package and its manifest.
    assert!(!package().join("evals").exists());
    let manifest = fs::read_to_string(package().join("references/source-manifest.json")).unwrap();
    assert!(!manifest.contains("evals/style") && !manifest.contains("cases.json"));
}

fn tree(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((
                    p.strip_prefix(root).unwrap().display().to_string(),
                    moai_cli::digest(&fs::read(&p).unwrap()),
                ));
            }
        }
    }
    out.sort();
    out
}
