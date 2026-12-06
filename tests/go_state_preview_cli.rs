//! #2936 R-fix R-A (PLAN 6880040242, R1 and R6 of the real run 6879901297): before the Go
//! files move, the preview says what this generation puts in their place (`counterparts`)
//! and what the move leaves behind (`after_move`: folders that end up empty, include or
//! ignore lines that name a moved path, the settings wiring that goes with the settings
//! file). Output styles are compared by their frontmatter name, without case (O-6).
//!
//! Every case builds a temporary project with an empty temporary HOME. A preview leaves the
//! whole tree byte for byte as it was (AC-8).

// check-affected: every-source-change
#![cfg(unix)]

mod common;
#[path = "common/go_project_real_run.rs"]
mod go_project_real_run;

use go_project_real_run::{action, go_state_preview, item, step_in, GoFx};
use serde_json::{json, Value};

/// `worktree_include::LIMIT`: a larger include or ignore list is not read.
const LIST_LIMIT: usize = 1024 * 1024;

/// A Go project with one file of each kind the real run moved, `.claude/settings.json` not
/// yet written.
fn go_fx() -> GoFx {
    let mut fx = GoFx::new();
    for n in ["handle-a", "handle-b", "handle-c"] {
        fx.deployed(
            &format!(".claude/hooks/moai/{n}.sh"),
            &format!("#!/bin/sh\necho {n}\n"),
        );
    }
    fx.deployed(
        ".claude/output-styles/moai/moai.md",
        "---\nname: MoAI\n---\nbody\n",
    );
    fx.deployed(
        ".claude/output-styles/moai/moai-easy.md",
        "---\nname: MoAI-Easy\n---\nbody\n",
    );
    fx.deployed(".claude/workflows/w1.md", "# w1\n");
    fx.deployed(".claude/commands/moai/x.md", "# x\n");
    fx.deployed(".claude/rules/r.md", "# r\n");
    fx.deployed(".claude/loop.md", "# loop\n");
    fx
}

/// A settings file whose hooks run the named scripts, with an optional output style and
/// deny rules.
fn settings_body(scripts: &[&str], style: Option<&str>, deny: &[&str]) -> String {
    let handlers: Vec<Value> = scripts
        .iter()
        .map(|s| json!({"type": "command", "command": format!("bash .claude/hooks/moai/{s}")}))
        .collect();
    let mut v = json!({
        "hooks": {"PreToolUse": [{"matcher": "*", "hooks": handlers}]},
        "permissions": {"deny": deny},
    });
    if let Some(s) = style {
        v["outputStyle"] = json!(s);
    }
    v.to_string()
}

fn counterpart<'a>(plan: &'a Value, kind: &str) -> &'a Value {
    plan["counterparts"]
        .as_array()
        .unwrap_or_else(|| panic!("no counterparts: {plan}"))
        .iter()
        .find(|r| r["kind"] == kind)
        .unwrap_or_else(|| panic!("no counterpart row for {kind}: {}", plan["counterparts"]))
}

fn empty_folders(plan: &Value) -> Vec<String> {
    plan["after_move"]["empty_folders"]
        .as_array()
        .unwrap_or_else(|| panic!("no after_move: {plan}"))
        .iter()
        .map(|f| f.as_str().unwrap().to_string())
        .collect()
}

// ---- AC-1, AC-2: the counterpart of each moved kind ----

#[test]
fn every_moved_kind_gets_a_counterpart_row() {
    let fx = go_fx();
    fx.manifest();
    fx.write(
        ".claude/settings.json",
        &settings_body(&["handle-a.sh"], None, &[]),
    );
    let plan = fx.plan();
    assert_eq!(
        plan["kinds"],
        json!({"command": 1, "hook": 2, "loop": 1, "output_style": 2, "rule": 1, "workflow": 1}),
        "{plan}"
    );
    assert_eq!(
        item(&plan, ".claude/hooks/moai/handle-b.sh")["kind"],
        "hook"
    );
    assert_eq!(item(&plan, ".claude/loop.md")["kind"], "loop");
    for (kind, moved, text) in [
        ("hook", 2, "reinstalled by hooks"),
        ("output_style", 2, "user layer after moai update"),
        ("workflow", 1, "no counterpart \u{2014} will be gone"),
        ("command", 1, "no counterpart \u{2014} will be gone"),
        ("rule", 1, "no counterpart \u{2014} will be gone"),
        ("loop", 1, "no counterpart \u{2014} will be gone"),
    ] {
        let row = counterpart(&plan, kind);
        assert_eq!(row["moved"], json!(moved), "{kind}: {row}");
        assert_eq!(row["counterpart"], json!(text), "{kind}: {row}");
    }
    assert_eq!(
        plan["counterparts"].as_array().unwrap().len(),
        6,
        "one row per moved kind and no other: {}",
        plan["counterparts"]
    );
}

#[test]
fn an_output_style_name_resolves_only_from_home() {
    let fx = go_fx();
    fx.manifest();
    let plan = fx.plan();
    let note = counterpart(&plan, "output_style")["note"].as_str().unwrap();
    assert!(
        note.contains("resolves from HOME's output-styles only"),
        "{note}"
    );
}

const GONE: &str = "no counterpart \u{2014} will be gone";

/// Two Go hook scripts, both recorded, and a settings file recorded or not.
fn hook_fx(settings: &str, recorded: bool) -> GoFx {
    let mut fx = GoFx::new();
    for n in ["handle-a", "handle-b"] {
        fx.deployed(
            &format!(".claude/hooks/moai/{n}.sh"),
            &format!("#!/bin/sh\necho {n}\n"),
        );
    }
    if recorded {
        fx.deployed(".claude/settings.json", settings);
        fx.manifest();
    } else {
        fx.manifest();
        fx.write(".claude/settings.json", settings);
    }
    fx
}

const DENY_ONLY: &str = "{\"permissions\":{\"deny\":[\"Read(./.env)\"]}}";

/// #2936 F-A: the `hooks` install step replaces Go hook entries and scripts that are LEFT
/// after the move. When the settings file moves with its hook entries and every script moves
/// too, it finds none and installs nothing, so the preview must not promise a reinstall.
#[test]
fn the_hook_counterpart_is_dropped_when_nothing_is_left_for_the_hooks_step() {
    let fx = hook_fx(DENY_ONLY, true);
    let plan = fx.plan();
    assert_eq!(action(&plan, ".claude/settings.json"), "move", "{plan}");
    assert_eq!(action(&plan, ".claude/hooks/moai/handle-a.sh"), "move");
    assert_eq!(action(&plan, ".claude/hooks/moai/handle-b.sh"), "move");
    let row = counterpart(&plan, "hook");
    assert_eq!(row["moved"], json!(2), "{row}");
    assert_eq!(row["counterpart"], json!(GONE), "{row}");
    let note = row["note"].as_str().unwrap();
    assert!(note.contains("hooks-apply"), "{note}");
    assert!(!note.contains("is written into"), "{note}");
}

/// The same drop when the settings file stays but carries no Go hook entry.
#[test]
fn the_hook_counterpart_is_dropped_when_the_staying_settings_have_no_go_entry() {
    let fx = hook_fx(DENY_ONLY, false);
    let plan = fx.plan();
    assert_eq!(action(&plan, ".claude/hooks/moai/handle-a.sh"), "move");
    assert_eq!(counterpart(&plan, "hook")["counterpart"], json!(GONE));
}

/// The kept direction: a script that stays is a Go script for the hooks step to replace.
#[test]
fn the_hook_counterpart_stays_when_a_script_stays() {
    let fx = hook_fx(DENY_ONLY, true);
    fx.write(".claude/hooks/moai/mine.sh", "#!/bin/sh\necho mine\n");
    let plan = fx.plan();
    assert_eq!(action(&plan, ".claude/settings.json"), "move", "{plan}");
    assert_eq!(
        counterpart(&plan, "hook")["counterpart"],
        json!("reinstalled by hooks"),
        "{plan}"
    );
}

/// The kept direction: a staying settings file with a Go hook entry is replaced by the step.
#[test]
fn the_hook_counterpart_stays_when_the_staying_settings_keep_a_go_entry() {
    // The entry names a script by an escaped path, so the plain text match does not keep
    // the script, but the hooks step reads the JSON and sees the Go entry.
    let settings = "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"*\",\"hooks\":[{\"type\":\
                    \"command\",\"command\":\"bash .claude\\/hooks\\/moai\\/handle-a.sh\"}]}]}}";
    let fx = hook_fx(settings, false);
    let plan = fx.plan();
    assert_eq!(action(&plan, ".claude/hooks/moai/handle-a.sh"), "move");
    assert_eq!(
        counterpart(&plan, "hook")["counterpart"],
        json!("reinstalled by hooks"),
        "{plan}"
    );
}

/// The kept direction: a staying settings file that is not a JSON object makes the hooks step
/// refuse, not report `unchanged`, so the preview keeps the reinstall wording even though
/// every script moves (audit mutant A3: that arm treated as "nothing left").
#[test]
fn the_hook_counterpart_stays_when_the_staying_settings_are_not_an_object() {
    for settings in ["not json at all", "[1, 2]"] {
        let fx = hook_fx(settings, false);
        let plan = fx.plan();
        assert_eq!(action(&plan, ".claude/hooks/moai/handle-a.sh"), "move");
        assert_eq!(action(&plan, ".claude/hooks/moai/handle-b.sh"), "move");
        assert_eq!(
            counterpart(&plan, "hook")["counterpart"],
            json!("reinstalled by hooks"),
            "settings {settings:?}: {plan}"
        );
    }
}

/// The kept direction: a hook folder the step cannot list (it holds a sub-folder, which is not
/// a regular file) makes the step refuse, so the preview keeps the reinstall wording even
/// though every recorded script moves (audit mutant A5: that arm treated as "nothing left").
#[test]
fn the_hook_counterpart_stays_when_the_hook_folder_cannot_be_listed() {
    let fx = hook_fx(DENY_ONLY, true);
    fx.write(".claude/hooks/moai/sub/inner.sh", "#!/bin/sh\necho inner\n");
    let plan = fx.plan();
    assert_eq!(
        action(&plan, ".claude/hooks/moai/handle-a.sh"),
        "move",
        "{plan}"
    );
    assert_eq!(
        action(&plan, ".claude/hooks/moai/handle-b.sh"),
        "move",
        "{plan}"
    );
    assert_eq!(
        counterpart(&plan, "hook")["counterpart"],
        json!("reinstalled by hooks"),
        "{plan}"
    );
}

/// The kept direction (#3060 audit B1): an EMPTY settings file that stays is not a JSON object
/// either, so the `hooks` step refuses it and the preview keeps the reinstall wording. A file
/// with only white space is the same; the two used to differ because "" meant "no file".
#[test]
fn the_hook_counterpart_stays_when_the_staying_settings_are_empty() {
    for settings in ["", "\n", "  \t\n"] {
        let fx = hook_fx(settings, false);
        let plan = fx.plan();
        assert_eq!(
            action(&plan, ".claude/hooks/moai/handle-a.sh"),
            "move",
            "{plan}"
        );
        assert_eq!(
            counterpart(&plan, "hook")["counterpart"],
            json!("reinstalled by hooks"),
            "settings {settings:?}: {plan}"
        );
    }
}

/// The miss direction next to the one above: no settings file at all gives the hooks step
/// nothing to refuse and nothing to replace, so with every script moved the hooks go away.
#[test]
fn the_hook_counterpart_is_dropped_when_there_is_no_settings_file() {
    let mut fx = GoFx::new();
    for n in ["handle-a", "handle-b"] {
        fx.deployed(
            &format!(".claude/hooks/moai/{n}.sh"),
            &format!("#!/bin/sh\necho {n}\n"),
        );
    }
    fx.manifest();
    let plan = fx.plan();
    assert_eq!(
        action(&plan, ".claude/hooks/moai/handle-a.sh"),
        "move",
        "{plan}"
    );
    assert_eq!(
        counterpart(&plan, "hook")["counterpart"],
        json!(GONE),
        "{plan}"
    );
}

/// The miss direction: a kind with nothing moving gets no row, and a plan that moves nothing
/// has no rows at all.
#[test]
fn a_kind_that_does_not_move_has_no_row() {
    let mut fx = GoFx::new();
    fx.deployed(".claude/workflows/w1.md", "# w1\n");
    fx.manifest();
    let plan = fx.plan();
    let rows = plan["counterparts"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{plan}");
    assert_eq!(rows[0]["kind"], "workflow");

    let empty = GoFx::new();
    empty.write(".claude/keep.md", "x\n");
    let plan = empty.plan();
    assert_eq!(plan["counterparts"], json!([]), "{plan}");
    assert_eq!(plan["kinds"], json!({}), "{plan}");
}

#[test]
fn the_update_preview_carries_the_counterparts_and_the_after_move() {
    let fx = go_fx();
    fx.manifest();
    fx.write(".gitignore", ".claude/loop.md\n");
    let plan = fx.plan();
    let update = fx.update_plan();
    let preview = go_state_preview(&update);
    assert_eq!(preview["counterparts"], plan["counterparts"], "{preview}");
    assert_eq!(preview["after_move"], plan["after_move"], "{preview}");
    assert_eq!(preview["kinds"], plan["kinds"], "{preview}");
    assert_eq!(
        preview["after_move"]["dangling"][0]["file"], ".gitignore",
        "{preview}"
    );
}

// ---- AC-4: only the folders that end up empty ----

#[test]
fn only_the_folders_that_end_up_empty_are_listed() {
    let fx = go_fx();
    fx.manifest();
    // handle-a.sh is named by the settings, so it stays and keeps its folders.
    fx.write(
        ".claude/settings.json",
        &settings_body(&["handle-a.sh"], None, &[]),
    );
    let plan = fx.plan();
    assert_eq!(
        empty_folders(&plan),
        [
            ".claude/commands",
            ".claude/commands/moai",
            ".claude/output-styles",
            ".claude/output-styles/moai",
            ".claude/rules",
            ".claude/workflows",
        ],
        "{plan}"
    );
    assert_eq!(plan["after_move"]["unknown"], json!(false), "{plan}");
}

#[test]
fn when_every_script_moves_the_hook_folders_and_the_claude_folder_are_listed() {
    let fx = go_fx();
    fx.manifest();
    let plan = fx.plan();
    let folders = empty_folders(&plan);
    for f in [".claude/hooks/moai", ".claude/hooks", ".claude"] {
        assert!(folders.contains(&f.to_string()), "{f} in {folders:?}");
    }
}

/// The referenced-script exception at its edge: one script left keeps `hooks/moai`, none left
/// empties it; 22 and 23 referenced of 46 both keep it.
#[test]
fn a_referenced_script_keeps_its_folder() {
    for (referenced, hooks_empty) in [(0usize, true), (1, false), (22, false), (23, false)] {
        let mut fx = GoFx::new();
        let names: Vec<String> = (0..46).map(|i| format!("hook-{i:02}.sh")).collect();
        for n in &names {
            fx.deployed(&format!(".claude/hooks/moai/{n}"), &format!("# {n}\n"));
        }
        fx.manifest();
        let refs: Vec<&str> = names.iter().take(referenced).map(String::as_str).collect();
        fx.write(".claude/settings.json", &settings_body(&refs, None, &[]));
        let plan = fx.plan();
        assert_eq!(
            plan["kinds"]["hook"],
            json!(46 - referenced),
            "{referenced} referenced: {plan}"
        );
        assert_eq!(
            empty_folders(&plan).contains(&".claude/hooks/moai".to_string()),
            hooks_empty,
            "{referenced} referenced: {:?}",
            empty_folders(&plan)
        );
    }
}

/// The walk's limit at its edge (N passes, N+1 is unknown): the entries read here are the 3
/// of `.claude/workflows` and the 2 of `.claude`.
#[test]
fn the_empty_folder_walk_stops_at_its_limit() {
    let mut fx = GoFx::new();
    for n in 1..=3 {
        fx.deployed(&format!(".claude/workflows/w{n}.md"), "# w\n");
    }
    fx.manifest();
    fx.write(".claude/settings.json", "{}\n");
    let at = fx.plan_env(&[("MOAI_TEST_UNRECORDED_LIMIT", "5")]);
    assert_eq!(at["after_move"]["unknown"], json!(false), "N: {at}");
    assert_eq!(empty_folders(&at), [".claude/workflows"], "N: {at}");

    let over = fx.plan_env(&[("MOAI_TEST_UNRECORDED_LIMIT", "4")]);
    assert_eq!(over["after_move"]["unknown"], json!(true), "N+1: {over}");
    // What was settled before the walk stopped is still true; nothing else is listed.
    assert!(
        empty_folders(&over)
            .iter()
            .all(|f| f == ".claude/workflows"),
        "N+1: {over}"
    );
}

// ---- AC-5: include and ignore lines that name a moved path ----

#[test]
fn a_line_that_names_a_moved_path_is_dangling() {
    let fx = go_fx();
    fx.manifest();
    fx.write(
        ".claude/settings.json",
        &settings_body(&["handle-a.sh"], None, &[]),
    );
    fx.write(
        ".worktreeinclude",
        ".claude/workflows/\n.claude/hooks/moai/handle-a.sh\n",
    );
    fx.write(".gitignore", "node_modules/\n.claude/loop.md\n");
    let plan = fx.plan();
    let dangling = plan["after_move"]["dangling"].as_array().unwrap();
    assert_eq!(dangling.len(), 2, "{plan}");
    let by = |file: &str| {
        dangling
            .iter()
            .find(|d| d["file"] == file)
            .unwrap_or_else(|| panic!("no {file} row: {dangling:?}"))
    };
    let (include, ignore) = (by(".worktreeinclude"), by(".gitignore"));
    assert_eq!(include["line"], json!(1), "{include}");
    assert_eq!(include["pattern"], json!(".claude/workflows/"), "{include}");
    assert_eq!(
        include["paths"],
        json!([".claude/workflows/w1.md"]),
        "{include}"
    );
    assert_eq!(ignore["line"], json!(2), "{ignore}");
    assert_eq!(ignore["pattern"], json!(".claude/loop.md"), "{ignore}");
    assert_eq!(plan["after_move"]["unknown"], json!(false), "{plan}");
}

/// The miss direction: lines that select only what stays, or nothing, are not dangling.
#[test]
fn a_line_that_names_what_stays_is_not_dangling() {
    let fx = go_fx();
    fx.manifest();
    fx.write(
        ".claude/settings.json",
        &settings_body(&["handle-a.sh"], None, &[]),
    );
    fx.write(
        ".worktreeinclude",
        ".claude/hooks/moai/handle-a.sh\n.claude/settings.local.json\n",
    );
    fx.write(".gitignore", "node_modules/\n*.log\n");
    let plan = fx.plan();
    assert_eq!(plan["after_move"]["dangling"], json!([]), "{plan}");
}

/// A list of exactly the size limit is read; one byte more is not, and the preview says it
/// does not know.
#[test]
fn the_include_list_is_read_up_to_its_size_limit() {
    let fx = go_fx();
    fx.manifest();
    let list = |len: usize| {
        let head = ".claude/loop.md\n";
        format!("{head}#{}", "x".repeat(len - head.len() - 1))
    };
    fx.write(".worktreeinclude", &list(LIST_LIMIT));
    let at = fx.plan();
    assert_eq!(
        at["after_move"]["dangling"].as_array().unwrap().len(),
        1,
        "N: {at}"
    );
    assert_eq!(at["after_move"]["unknown"], json!(false), "N: {at}");

    fx.write(".worktreeinclude", &list(LIST_LIMIT + 1));
    let over = fx.plan();
    assert_eq!(over["after_move"]["dangling"], json!([]), "N+1: {over}");
    assert_eq!(over["after_move"]["unknown"], json!(true), "N+1: {over}");
}

#[test]
fn the_ignore_list_is_read_up_to_its_size_limit() {
    let fx = go_fx();
    fx.manifest();
    let list = |len: usize| {
        let head = ".claude/loop.md\n";
        format!("{head}#{}", "x".repeat(len - head.len() - 1))
    };
    fx.write(".gitignore", &list(LIST_LIMIT));
    let at = fx.plan();
    assert_eq!(
        at["after_move"]["dangling"][0]["file"], ".gitignore",
        "N: {at}"
    );
    fx.write(".gitignore", &list(LIST_LIMIT + 1));
    let over = fx.plan();
    assert_eq!(over["after_move"]["dangling"], json!([]), "N+1: {over}");
    assert_eq!(over["after_move"]["unknown"], json!(true), "N+1: {over}");
}

/// `worktree_include::HIT_PATHS`: a line names at most this many of its paths; `count` has the
/// full number (audit mutant M32). Written as a literal so a changed constant fails here.
#[test]
fn a_line_names_at_most_five_paths_and_counts_them_all() {
    for (moved, named) in [(4usize, 4usize), (5, 5), (6, 5), (7, 5)] {
        let mut fx = GoFx::new();
        for n in 1..=moved {
            fx.deployed(&format!(".claude/workflows/w{n}.md"), "# w\n");
        }
        fx.manifest();
        fx.write(".gitignore", ".claude/workflows/\n");
        let plan = fx.plan();
        let dangling = plan["after_move"]["dangling"].as_array().unwrap();
        assert_eq!(dangling.len(), 1, "{moved} moved: {plan}");
        let hit = &dangling[0];
        assert_eq!(hit["count"], json!(moved), "{moved} moved: {hit}");
        let paths: Vec<String> = (1..=named)
            .map(|n| format!(".claude/workflows/w{n}.md"))
            .collect();
        assert_eq!(hit["paths"], json!(paths), "{moved} moved: {hit}");
    }
}

// ---- AC-6: the settings wiring that goes with a moved settings file ----

#[test]
fn a_moved_settings_file_reports_the_wiring_that_goes_with_it() {
    let mut fx = go_fx();
    fx.deployed(
        ".claude/settings.json",
        &settings_body(
            &["handle-a.sh", "handle-b.sh"],
            None,
            &["Bash(rm -rf:*)", "Read(./.env)", "Read(./secrets/**)"],
        ),
    );
    fx.manifest();
    let plan = fx.plan();
    assert_eq!(action(&plan, ".claude/settings.json"), "move", "{plan}");
    let wiring = &plan["after_move"]["wiring_lost"];
    assert_eq!(wiring["file"], json!(".claude/settings.json"), "{wiring}");
    assert_eq!(wiring["go_hook_entries"], json!(2), "{wiring}");
    assert_eq!(wiring["deny_rules"], json!(3), "{wiring}");
    assert_eq!(wiring["keys"], json!(["hooks", "permissions"]), "{wiring}");
    assert_eq!(plan["after_move"]["unknown"], json!(false), "{plan}");
}

/// `go_state::MANIFEST_LIMIT`: the largest settings file the preview reads.
const SETTINGS_LIMIT: usize = 16 * 1024 * 1024;

/// A moving settings file, recorded in the manifest, with `body` as its bytes.
fn moving_settings(body: &str) -> (GoFx, Value) {
    let mut fx = go_fx();
    fx.deployed(".claude/settings.json", body);
    fx.manifest();
    let plan = fx.plan();
    assert_eq!(action(&plan, ".claude/settings.json"), "move", "{plan}");
    (fx, plan)
}

/// #2936 F-F: a moving settings file that cannot be read as a JSON object says nothing about
/// its wiring, so the preview says it does not know (`unknown`), not that nothing is lost.
#[test]
fn a_moving_settings_file_that_is_not_json_makes_the_preview_unknown() {
    for body in ["{\"hooks\": ", "not json at all", ""] {
        let (_fx, plan) = moving_settings(body);
        assert_eq!(
            plan["after_move"]["unknown"],
            json!(true),
            "{body:?}: {plan}"
        );
        assert_eq!(
            plan["after_move"]["wiring_lost"],
            Value::Null,
            "{body:?}: {plan}"
        );
    }
}

/// Valid JSON that is not an object has no keys to list; the wiring is still unread, so the
/// preview is unknown too (the field means: the lists may be incomplete).
#[test]
fn a_moving_settings_file_of_the_wrong_shape_makes_the_preview_unknown() {
    for body in ["[]", "[\"hooks\"]", "42", "\"hooks\"", "null"] {
        let (_fx, plan) = moving_settings(body);
        assert_eq!(
            plan["after_move"]["unknown"],
            json!(true),
            "{body:?}: {plan}"
        );
        assert_eq!(
            plan["after_move"]["wiring_lost"],
            Value::Null,
            "{body:?}: {plan}"
        );
    }
}

/// The kept direction: a readable object, even an empty one, is not unknown.
#[test]
fn a_moving_settings_object_is_read_and_not_unknown() {
    for (body, keys) in [("{}", json!([])), ("{\"model\": \"x\"}", json!(["model"]))] {
        let (_fx, plan) = moving_settings(body);
        let wiring = &plan["after_move"]["wiring_lost"];
        assert_eq!(wiring["keys"], keys, "{body:?}: {plan}");
        assert_eq!(
            plan["after_move"]["unknown"],
            json!(false),
            "{body:?}: {plan}"
        );
    }
}

/// Settings that stay are not read for wiring, so garbage in them is not unknown either.
#[test]
fn a_staying_settings_file_that_is_not_json_is_not_unknown() {
    let fx = go_fx();
    fx.manifest();
    fx.write(".claude/settings.json", "not json at all");
    let plan = fx.plan();
    assert_eq!(plan["after_move"]["wiring_lost"], Value::Null, "{plan}");
    assert_eq!(plan["after_move"]["unknown"], json!(false), "{plan}");
}

/// N and N+1 of the read that bounds `wiring_of`: a settings file of exactly the limit is
/// read, and one byte more fails the whole preview (nothing is guessed).
#[test]
fn the_moving_settings_file_is_read_up_to_its_size_limit() {
    let object = |len: usize| {
        let head = "{\"k\":\"";
        let tail = "\"}";
        format!("{head}{}{tail}", "x".repeat(len - head.len() - tail.len()))
    };
    let (fx, plan) = moving_settings(&object(SETTINGS_LIMIT));
    assert_eq!(
        plan["after_move"]["wiring_lost"]["keys"],
        json!(["k"]),
        "N: unknown={}",
        plan["after_move"]["unknown"]
    );
    assert_eq!(plan["after_move"]["unknown"], json!(false), "N");
    fx.write(".claude/settings.json", &object(SETTINGS_LIMIT + 1));
    let over = fx.run(&["go-state-plan", fx.p()]);
    assert_eq!(over["ok"], json!(false), "N+1: {over}");
    assert!(
        over.to_string().contains("not a bounded regular file"),
        "N+1: {over}"
    );
}

/// The miss direction: settings that stay lose nothing.
#[test]
fn settings_that_stay_report_no_lost_wiring() {
    let fx = go_fx();
    fx.manifest();
    fx.write(
        ".claude/settings.json",
        &settings_body(&["handle-a.sh"], None, &["Read(./.env)"]),
    );
    let plan = fx.plan();
    assert!(plan["after_move"].is_object(), "{plan}");
    assert_eq!(plan["after_move"]["wiring_lost"], Value::Null, "{plan}");
}

// ---- AC-7, O-6: output styles compared by name ----

fn style_fx(style: &str, files: &[(&str, &str)]) -> GoFx {
    let mut fx = GoFx::new();
    for (rel, body) in files {
        fx.deployed(rel, body);
    }
    fx.manifest();
    fx.write(
        ".claude/settings.json",
        &settings_body(&[], Some(style), &[]),
    );
    fx
}

#[test]
fn a_style_is_kept_when_its_frontmatter_name_matches_without_case() {
    let fx = style_fx(
        "moai-easy",
        &[
            (
                ".claude/output-styles/moai/custom.md",
                "---\nname: MoAI-Easy\n---\nb\n",
            ),
            (
                ".claude/output-styles/moai/other.md",
                "---\nname: Other\n---\nb\n",
            ),
        ],
    );
    let plan = fx.plan();
    let kept = item(&plan, ".claude/output-styles/moai/custom.md");
    assert_eq!(kept["action"], "leave", "{kept}");
    assert!(
        kept["reason"].as_str().unwrap().contains("outputStyle"),
        "{kept}"
    );
    assert_eq!(action(&plan, ".claude/output-styles/moai/other.md"), "move");
}

#[test]
fn a_style_is_kept_when_its_file_name_matches_without_case() {
    let fx = style_fx(
        "MoAI-Easy",
        &[
            (
                ".claude/output-styles/moai/moai-easy.md",
                "no frontmatter\n",
            ),
            (".claude/output-styles/moai/moai.md", "no frontmatter\n"),
        ],
    );
    let plan = fx.plan();
    assert_eq!(
        action(&plan, ".claude/output-styles/moai/moai-easy.md"),
        "leave"
    );
    assert_eq!(action(&plan, ".claude/output-styles/moai/moai.md"), "move");
}

/// The exact spelling kept working before; it still does.
#[test]
fn a_style_named_exactly_is_kept() {
    let fx = style_fx(
        "moai-easy",
        &[(
            ".claude/output-styles/moai/moai-easy.md",
            "no frontmatter\n",
        )],
    );
    let plan = fx.plan();
    assert_eq!(
        action(&plan, ".claude/output-styles/moai/moai-easy.md"),
        "leave"
    );
}

/// The frontmatter is read from at most its first 16 KiB (audit mutant M30). The style file's
/// name differs from the style the settings name, so only its `name:` line can match. N: the
/// line ends on byte 16384 and is found. N+1: it ends on byte 16385, is cut short, and the
/// file is not kept.
#[test]
fn a_style_name_is_read_from_the_first_16_kib_of_its_frontmatter() {
    const LIMIT: usize = 16 * 1024;
    let file = |end: usize| {
        let (head, name) = ("---\n", "name: MoAI-Easy");
        // One comment line pads the frontmatter so the `name:` line ends on byte `end`.
        let pad = end - head.len() - name.len();
        format!("{head}#{}\n{name}\n---\nbody\n", "x".repeat(pad - 2))
    };
    for (end, kept) in [(LIMIT, true), (LIMIT + 1, false)] {
        let body = file(end);
        let name_end = body.find("name: MoAI-Easy").unwrap() + "name: MoAI-Easy".len();
        assert_eq!(
            name_end, end,
            "the fixture puts the name line where it says"
        );
        let fx = style_fx(
            "moai-easy",
            &[(".claude/output-styles/moai/custom.md", &body)],
        );
        let plan = fx.plan();
        let want = if kept { "leave" } else { "move" };
        assert_eq!(
            action(&plan, ".claude/output-styles/moai/custom.md"),
            want,
            "name ends on byte {end}: {plan}"
        );
    }
}

// ---- AC-8: the new fields are preview-only, not part of the digest ----

/// S-DIGEST (#2936 plan 6887264857 §3): preview-only data is not bound. A dangling ignore
/// line lives in `after_move`, which the apply never acts on, so a line added between the
/// preview and the apply shows in the fresh preview but keeps the confirmed digest valid.
/// (Before S-DIGEST the whole preview was hashed and this was refused.)
#[test]
fn a_new_dangling_line_shows_in_the_preview_but_keeps_the_plan_digest() {
    let fx = go_fx();
    fx.manifest();
    let before = fx.plan();
    fx.write(".gitignore", ".claude/loop.md\n");
    let after = fx.plan();
    assert_ne!(
        before["after_move"]["dangling"], after["after_move"]["dangling"],
        "the new line shows in the preview: {after}"
    );
    assert_eq!(before["plan_digest"], after["plan_digest"], "{after}");
    let applied = fx.apply(before["plan_digest"].as_str().unwrap());
    assert_eq!(applied["ok"], json!(true), "{applied}");
    assert_eq!(applied["result"]["state"], json!("committed"), "{applied}");
}

// ---- AC-11, O-2: an emptied skill mirror folder is warned about and kept ----

#[test]
fn an_emptied_agents_skills_folder_is_warned_about_and_kept_by_the_apply() {
    let mut fx = GoFx::new();
    fx.deployed(".claude/skills/moai-a/SKILL.md", "# a\n");
    fx.manifest();
    fx.link(".agents/skills/moai-a", "../../.claude/skills/moai-a");
    let plan = fx.plan();
    assert_eq!(action(&plan, ".agents/skills/moai-a"), "move", "{plan}");
    let folders = empty_folders(&plan);
    assert!(
        folders.contains(&".agents/skills".to_string()),
        "{folders:?}"
    );
    let warned = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .find(|w| w.contains(".agents/skills"))
        .unwrap_or_else(|| panic!("no warning about .agents/skills: {}", plan["warnings"]));
    assert!(warned.contains("the apply deletes no folder"), "{warned}");

    let applied = fx.apply(plan["plan_digest"].as_str().unwrap());
    assert_eq!(applied["ok"], json!(true), "{applied}");
    let left = fx.root.join(".agents/skills");
    assert!(left.is_dir(), "the apply deleted a folder");
    assert_eq!(std::fs::read_dir(&left).unwrap().count(), 0);
}

/// The miss direction: a mirror folder that keeps something is not warned about.
#[test]
fn a_skills_folder_that_keeps_something_is_not_warned_about() {
    let mut fx = GoFx::new();
    fx.deployed(".claude/skills/moai-a/SKILL.md", "# a\n");
    fx.manifest();
    fx.link(".agents/skills/moai-a", "../../.claude/skills/moai-a");
    fx.write(".agents/skills/mine/SKILL.md", "mine\n");
    let plan = fx.plan();
    assert!(!empty_folders(&plan).contains(&".agents/skills".to_string()));
    assert!(
        !plan["warnings"]
            .to_string()
            .contains("the apply deletes no folder"),
        "{}",
        plan["warnings"]
    );
}

// ---- #2936 S0 (F6, F16, F24): the preview says what the move does with the Go folder ----

/// Where the new `.moai/` keeps the dated backup; the apply fills in `<UTC>`.
const BACKUP_AREA: &str = ".moai/backups/<UTC>";

/// A Go project that only has files under `.moai/`: no `.claude/` file can move on its own, so
/// the `.moai/` item alone decides what the plan does.
fn folder_only_fx() -> GoFx {
    let mut fx = GoFx::new();
    fx.deployed(".moai/config/sections/a.yaml", "a: 1\n");
    fx.manifest();
    fx
}

/// The preview `project-update-plan` embeds carries the same three fields as the plan.
fn assert_embedded(fx: &GoFx, plan: &Value) {
    let update = fx.update_plan();
    let preview = go_state_preview(&update);
    for key in ["layout", "go_backup", "backup_to"] {
        assert_eq!(preview[key], plan[key], "{key}: {preview}");
    }
}

#[test]
fn layout_folder_moves_names_the_go_backup_and_the_backup_area() {
    let fx = go_fx();
    fx.manifest();
    let plan = fx.plan();
    assert_eq!(plan["layout"], json!("folder_moves"), "{plan}");
    assert_eq!(plan["go_backup"], json!(".moai-backup"), "{plan}");
    assert_eq!(plan["backup_to"], json!(BACKUP_AREA), "{plan}");
    assert_embedded(&fx, &plan);
    let update = fx.update_plan();
    assert_eq!(step_in(&update, 0, "go-state")["state"], "needs_decision");
}

#[test]
fn layout_folder_stays_when_the_settings_name_the_folder() {
    let fx = folder_only_fx();
    fx.write(
        ".claude/settings.json",
        "{\"statusLine\": \".moai/status.sh\"}\n",
    );
    let plan = fx.plan();
    assert_eq!(plan["layout"], json!("folder_stays"), "{plan}");
    assert_eq!(action(&plan, ".moai"), "leave", "{plan}");
    // Nothing moves, so there is no Go backup name and no backup area, not an empty string.
    assert_eq!(plan["go_backup"], Value::Null, "{plan}");
    assert_eq!(plan["backup_to"], Value::Null, "{plan}");
    assert_embedded(&fx, &plan);
    // F24: no step waits on a confirmation, no command is printed.
    let update = fx.update_plan();
    let step = step_in(&update, 0, "go-state");
    assert_ne!(step["state"], "needs_decision", "{step}");
    assert_eq!(step["apply"], Value::Null, "{step}");
}

/// The nested-only case: the one thing in the way is a checkout inside `.moai/`.
#[test]
fn layout_folder_stays_for_a_nested_checkout_and_the_reason_says_so() {
    let fx = folder_only_fx();
    fx.write(".moai/nested/.git/HEAD", "ref: refs/heads/main\n");
    let plan = fx.plan();
    assert_eq!(plan["layout"], json!("folder_stays"), "{plan}");
    assert_eq!(plan["go_backup"], Value::Null, "{plan}");
    assert_eq!(plan["backup_to"], Value::Null, "{plan}");
    let reason = item(&plan, ".moai")["reason"].as_str().unwrap();
    assert!(reason.starts_with("1 nested checkout(s)"), "{reason}");
    assert!(
        reason.contains("the .moai/ folder stays where it is and is not moved into a backup"),
        "{reason}"
    );
    assert_embedded(&fx, &plan);
}

/// The edge of F24: a staying folder with one proven `.claude/` file to move still makes a
/// backup, and the plan names where; with no such file it names none.
#[test]
fn a_staying_folder_names_a_backup_only_when_a_file_moves() {
    let mut fx = GoFx::new();
    fx.deployed(".moai/config/sections/a.yaml", "a: 1\n");
    fx.deployed(".claude/workflows/w1.md", "# w1\n");
    fx.manifest();
    fx.write(
        ".claude/settings.json",
        "{\"statusLine\": \".moai/status.sh\"}\n",
    );
    let one = fx.plan();
    assert_eq!(one["layout"], json!("folder_stays"), "N=1: {one}");
    assert_eq!(
        action(&one, ".claude/workflows/w1.md"),
        "move",
        "N=1: {one}"
    );
    assert_eq!(one["go_backup"], Value::Null, "N=1: {one}");
    // The state folder in use is not `.moai/`: that folder is the one that stays.
    assert_eq!(
        one["backup_to"],
        json!(format!(
            "{}/backups/<UTC>",
            moai_cli::state_root::EARLIER_PROJECT_DIR
        )),
        "N=1: {one}"
    );
    assert_embedded(&fx, &one);

    std::fs::remove_file(fx.root.join(".claude/workflows/w1.md")).unwrap();
    let zero = fx.plan();
    assert_eq!(zero["layout"], json!("folder_stays"), "N=0: {zero}");
    assert_eq!(zero["backup_to"], Value::Null, "N=0: {zero}");
}

#[test]
fn layout_legacy_into_new_moves_the_earlier_root_into_a_new_moai() {
    let fx = GoFx::new();
    fx.write(
        &format!(
            "{}/specs/SPEC-1/spec.md",
            moai_cli::state_root::EARLIER_PROJECT_DIR
        ),
        "# spec\n",
    );
    let plan = fx.plan();
    assert_eq!(plan["layout"], json!("legacy_into_new"), "{plan}");
    // No Go folder is renamed, so there is no Go backup name; the receipt area is in the new
    // `.moai/`.
    assert_eq!(plan["go_backup"], Value::Null, "{plan}");
    assert_eq!(plan["backup_to"], json!(BACKUP_AREA), "{plan}");
    assert_embedded(&fx, &plan);
}

#[test]
fn layout_nothing_has_no_go_backup_and_no_backup_area() {
    let fx = GoFx::new();
    fx.write(".claude/keep.md", "x\n");
    let plan = fx.plan();
    assert_eq!(plan["layout"], json!("nothing"), "{plan}");
    assert_eq!(plan["go_backup"], Value::Null, "{plan}");
    assert_eq!(plan["backup_to"], Value::Null, "{plan}");
    assert_embedded(&fx, &plan);
    let update = fx.update_plan();
    let step = step_in(&update, 0, "go-state");
    assert_eq!(step["state"], "unchanged", "{step}");
    assert_eq!(step["apply"], Value::Null, "{step}");
}

/// After the apply the Go folder is gone from the project (only its backup is left), so the
/// same project reads `nothing`.
#[test]
fn after_the_apply_the_same_project_reads_nothing() {
    let fx = go_fx();
    fx.manifest();
    let plan = fx.plan();
    assert_eq!(plan["layout"], json!("folder_moves"), "{plan}");
    let applied = fx.apply(plan["plan_digest"].as_str().unwrap());
    assert_eq!(applied["ok"], json!(true), "{applied}");
    let again = fx.plan();
    assert_eq!(again["layout"], json!("nothing"), "{again}");
    assert_eq!(again["go_backup"], Value::Null, "{again}");
    assert_eq!(again["backup_to"], Value::Null, "{again}");
}

// ---- #2936 S-CYCLE: the preview names the settings that move and what they free ----

/// AC 8: before the user answers, the preview says which settings move, which files that
/// frees, and what wiring goes with them, by count: never a deny rule, a command or a value.
#[test]
fn the_preview_names_the_settings_that_move_and_what_they_free() {
    let mut fx = GoFx::new();
    fx.real_run_cycle_shape(Some("MoAI-Easy"), None);
    let plan = fx.plan();
    assert_eq!(action(&plan, ".claude/settings.json"), "move", "{plan}");
    let wiring = &plan["after_move"]["wiring_lost"];
    assert_eq!(wiring["file"], json!(".claude/settings.json"), "{wiring}");
    assert_eq!(wiring["go_hook_entries"], json!(23), "{wiring}");
    assert_eq!(wiring["deny_rules"], json!(2), "{wiring}");
    assert_eq!(
        wiring["keys"],
        json!(["hooks", "outputStyle", "permissions", "statusLine"]),
        "{wiring}"
    );
    let sm = &plan["settings_move"];
    assert_eq!(sm["freed"].as_array().unwrap().len(), 24, "{sm}");
    assert_eq!(sm["folder_freed"], json!(true), "{sm}");
    let warning = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .find(|w| w.contains("moves into the backup"))
        .unwrap_or_else(|| panic!("no settings warning: {}", plan["warnings"]));
    for count in [
        "23 Go hook entries",
        "2 deny rules",
        "24 file(s)",
        "a status line",
    ] {
        assert!(warning.contains(count), "{count}: {warning}");
    }
    for step in ["claude-settings", "hooks", "claude-settings-merge"] {
        assert!(warning.contains(step), "{step}: {warning}");
    }
    // The same preview inside project-update-plan.
    let update = fx.update_plan();
    assert_eq!(
        go_state_preview(&update)["settings_move"],
        plan["settings_move"]
    );
    for (what, text) in [("plan", plan.to_string()), ("update", update.to_string())] {
        for forbidden in ["Read(./.env)", "Read(./secrets/**)", "$CLAUDE_PROJECT_DIR"] {
            assert!(!text.contains(forbidden), "{what} prints {forbidden}");
        }
    }
}

/// AC 9: a project the rule does not touch previews as before (no `settings_move`, no
/// `freed_by`); when it fires, a settings edit after the preview makes the confirmed digest
/// stale and the apply writes nothing.
#[test]
fn the_digest_changes_only_when_the_rule_fires() {
    let fx = go_fx();
    fx.manifest();
    fx.write(
        ".claude/settings.json",
        &settings_body(&["handle-a.sh"], None, &["Read(./.env)"]),
    );
    let plan = fx.plan();
    assert!(plan.get("settings_move").is_none(), "{plan}");
    assert!(!plan.to_string().contains("freed_by"), "{plan}");

    let mut fx = GoFx::new();
    fx.real_run_cycle_shape(Some("MoAI-Easy"), None);
    let plan = fx.plan();
    assert_eq!(
        fx.plan()["plan_digest"],
        plan["plan_digest"],
        "deterministic"
    );
    let text = std::fs::read_to_string(fx.root.join(".claude/settings.json")).unwrap();
    fx.write(".claude/settings.json", &format!("{text}\n"));
    let before = fx.tree();
    let v = fx.apply(plan["plan_digest"].as_str().unwrap());
    assert_eq!(v["ok"], json!(false), "{v}");
    assert_eq!(v["error"]["kind"], json!("stale_plan"), "{v}");
    assert_eq!(fx.tree(), before, "nothing written");
}
