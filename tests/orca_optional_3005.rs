//! #3005 AC-7 and AC-8: Orca is optional for every workflow. These tests read the checked-in
//! tree: the `moai` tool itself never runs `orca`, the word `orca` stays in the two mode
//! workflows and the Orca adapter, every Orca command in a mode sits next to its "without
//! Orca" rule, and the adapter table has a row for every route with one of three words.
//! (Registered in `tools/repo_scans.json` as `orca-stays-optional`.)
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn rel(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

fn files_under(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            files_under(&path, exts, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e))
        {
            out.push(path);
        }
    }
}

fn read(relative: &str) -> String {
    fs::read_to_string(root().join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

/// The body of a `## <title>` section, up to the next `## ` heading.
fn section<'a>(text: &'a str, title: &str) -> &'a str {
    let head = format!("\n## {title}\n");
    let start = text
        .find(&head)
        .unwrap_or_else(|| panic!("a `## {title}` section"))
        + head.len();
    let body = &text[start..];
    &body[..body.find("\n## ").unwrap_or(body.len())]
}

fn mentions_orca(text: &str) -> bool {
    text.to_lowercase().contains("orca")
}

/// The files of `src/` that may say "orca": Orca's own hook entries that a Go-state
/// migration reads (`go_hooks.rs`), a status line command in a settings fixture
/// (`claude.rs`), and the leader round's description of the screen it is given
/// (`leader_round.rs`, `ops/leader_round.rs`). None of those starts the program; the one file
/// that does is `lane_send.rs` (`ProcessOrca`, see its entry below), which the rows for
/// `lane-screen` and `lane-send` of C-120 add.
const SRC_ORCA_FILES: [&str; 18] = [
    // The scan group of `check affected` (SPEC-20261206-test-split) lists this test's binary by
    // name; the file starts no program.
    "src/check_affected.rs",
    "src/claude.rs",
    "src/go_hooks.rs",
    // The `session_cwd` example of `lane-safe-to-reset` names the source `orca` (#3015 C1); the
    // text is an example the command reads, and nothing there runs the program.
    "src/lane_reset.rs",
    // `lane-screen` (C-120 slice A) reads one screen from standard input; the word is the
    // `orca:screen` source value and the doc comment on the Orca answer it parses. Neither file
    // starts a program.
    "src/lane_screen.rs",
    "src/ops/lane_screen.rs",
    // `lane-send` (C-120 slice B) is the one command here that starts the program, and only when
    // a user runs `lane-send` (or `lane-screen --scan`): `ProcessOrca` takes the program name from
    // `MOAI_ORCA_BIN` (default `orca`) as a variable, so `nothing_in_src_runs_orca` still holds,
    // and only those two commands call it (`lane-screen --scan` reaches it through
    // `ops/lane_screen.rs`, which names no program). `lane_status.rs` only registers the module and names the
    // `orca terminal send` it guards in a doc comment.
    "src/lane_send.rs",
    "src/lane_status.rs",
    // `lane-limit-resume` (SPEC-20261129-lane-limit-resume) reads the terminal list and screens
    // through `ProcessOrca` only when a user runs it; it calls no `terminal send`
    // (`lane_limit_resume_cli` records every call the fake receives).
    "src/ops/lane_limit_resume.rs",
    "src/ops/lane_send.rs",
    // `leader-pulse` (#3015 C5) builds the `orca terminal send` argument list and prints it; it
    // never starts the program (`leader_pulse_cli` puts a recording `orca` first on PATH).
    "src/leader_pulse.rs",
    "src/leader_round.rs",
    "src/ops/lane_safe_to_reset.rs",
    "src/ops/leader_pulse.rs",
    "src/ops/leader_round.rs",
    // The status line hands its stdin to the wrapper script Orca installs
    // (`~/.orca/agent-hooks/claude-statusline.sh`, SPEC-20261122-statusline-limits D-6) when
    // that file and the hook variables exist; it starts that script, never the program.
    "src/statusline/mod.rs",
    "src/statusline/orca.rs",
    "src/statusline/state.rs",
];

/// The only place in the skill package and the agent files that names Orca. The research agent
/// no longer lists the adapter among the documents it reads, since its body never uses it
/// (SPEC-20261125-base-agent-contract D-4), and is checked below to name Orca nowhere.
/// The two mode files left with their routes (SPEC-20261122-next-flow-skills-agents REQ-2), and
/// the rule history, which quotes their sentences word for word, left the package for
/// `docs/rule-history.md` (the same SPEC's Plan step 6).
const PACKAGE_ORCA_FILES: [&str; 1] = ["skills/moai/references/adapters/orca.md"];

fn src_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    files_under(&root().join("src"), &["rs"], &mut files);
    assert!(files.len() > 50, "src walk found {} files", files.len());
    files
}

#[test]
fn nothing_in_src_runs_orca() {
    let mut spawns = Vec::new();
    for file in src_files() {
        let text = fs::read_to_string(&file).unwrap();
        for (at, _) in text.match_indices("Command::new(") {
            let call: String = text[at..].chars().take(120).collect();
            let call = call.split(')').next().unwrap_or("");
            if mentions_orca(call) {
                spawns.push(format!("{}: {call})", rel(&file)));
            }
        }
    }
    assert!(
        spawns.is_empty(),
        "a command of the tool starts orca (Orca stays optional, #3005 AC-8): {spawns:#?}"
    );
}

#[test]
fn the_word_orca_stays_in_the_known_src_files() {
    let found: BTreeSet<String> = src_files()
        .into_iter()
        .filter(|f| mentions_orca(&fs::read_to_string(f).unwrap()))
        .map(|f| rel(&f))
        .collect();
    let expected: BTreeSet<String> = SRC_ORCA_FILES.iter().map(|s| s.to_string()).collect();
    assert_eq!(
        found, expected,
        "a src file began or stopped naming orca: if it runs the program, Orca is no longer \
         optional; if it only names it, add it to SRC_ORCA_FILES"
    );
}

#[test]
fn the_word_orca_stays_in_the_two_modes_and_the_adapter() {
    let mut files = Vec::new();
    files_under(
        &root().join("skills/moai"),
        &["md", "json", "yaml", "yml", "toml", "txt", "sh", "py"],
        &mut files,
    );
    files_under(&root().join("agents"), &["md", "yaml", "toml"], &mut files);
    assert!(files.len() > 20, "package walk found {} files", files.len());
    let found: BTreeSet<String> = files
        .into_iter()
        .map(|f| rel(&f))
        // the manifest lists package paths, so it names the adapter's file name
        .filter(|f| f != "skills/moai/references/source-manifest.json")
        .filter(|f| mentions_orca(&fs::read_to_string(root().join(f)).unwrap()))
        .collect();
    let expected: BTreeSet<String> = PACKAGE_ORCA_FILES.iter().map(|s| s.to_string()).collect();
    assert_eq!(
        found, expected,
        "Orca is named outside the two modes and its adapter: a workflow that needs Orca \
         would stop on a machine without it (#3005 AC-8)"
    );
    let research = read("agents/research.md");
    let naming: Vec<&str> = research.lines().filter(|l| mentions_orca(l)).collect();
    assert!(
        naming.is_empty(),
        "agents/research.md names Orca nowhere, not even in its `reads:` line: {naming:?}"
    );
}

// Retired with the MODE-AGENT route (SPEC-20261122-next-flow-skills-agents REQ-2): `every_orca_command_in_a_mode_sits_next_to_its_rule_for_no_orca` checked the Orca lines of the two mode files, which are gone.

#[test]
fn the_adapter_table_has_a_row_for_every_route_with_a_status_word() {
    let routes: serde_json::Value =
        serde_json::from_str(&read("skills/moai/references/routes.json")).unwrap();
    let route_names: BTreeSet<String> = routes["routes"]
        .as_object()
        .expect("routes object")
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        route_names.len(),
        10,
        "the route table counts 10 workflows (the apply/revert slice added IMPROVE to the nine of SPEC-20261124-moai-leader-route REQ-1): {route_names:?}"
    );

    let adapter = read("skills/moai/references/adapters/orca.md");
    let missing = section(&adapter, "When Orca is missing");
    let mut rows = BTreeSet::new();
    for line in missing.lines().filter(|l| l.starts_with("| ")) {
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
        let name = cells[0];
        if name == "Workflow" || name.starts_with("---") {
            continue;
        }
        assert_eq!(cells.len(), 4, "row `{name}` needs 4 cells: {line}");
        for (column, cell) in [("With Orca", cells[1]), ("Without Orca", cells[2])] {
            assert!(
                ["works", "replaced", "unsupported"]
                    .iter()
                    .any(|word| cell.starts_with(word)),
                "row `{name}`, column {column} must start with works, replaced or unsupported: {cell}"
            );
        }
        // An Orca profile moves the settings folder to `CLAUDE_CONFIG_DIR`. The update preview and
        // the skill copy follow that variable, so UPDATE works with Orca and the cell names the
        // variable (SETUP left with its route). The shipped text carries no Issue number.
        if name == "UPDATE" {
            assert!(
                cells[1].starts_with("works")
                    && cells[1].contains("CLAUDE_CONFIG_DIR")
                    && !cells[1].contains('#'),
                "row `{name}`, With Orca must start with works, name CLAUDE_CONFIG_DIR and carry no number: {}",
                cells[1]
            );
        }
        assert!(rows.insert(name.to_string()), "row `{name}` appears twice");
    }
    assert_eq!(
        rows, route_names,
        "the table and routes.json list different workflows"
    );
    // The list itself, not the table: a cell elsewhere must not satisfy these.
    let list = missing
        .lines()
        .find(|l| l.starts_with("Nothing is unsupported with Orca today"))
        .expect("the section has a `Nothing is unsupported with Orca today` paragraph");
    // SPEC-20261122-next-flow-skills-agents REQ-8 retired Codex and OMP: the Codex or OMP
    // leader's periodic run is no longer an unsupported item, and the settled OMP entry
    // spelling, skill folders and lane wake of #3005 P10 and P11 left the paragraph with it.
    assert!(
        list.contains("the settings folder of an Orca profile"),
        "the unsupported list lost the settings folder of an Orca profile"
    );
    assert!(
        !list.contains('#'),
        "the unsupported paragraph carries an Issue number: {list}"
    );
    for gone in ["Codex", "OMP", "/skill:moai"] {
        assert!(
            !list.contains(gone),
            "the paragraph still names `{gone}`: {list}"
        );
    }
}
