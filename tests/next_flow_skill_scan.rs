//! SPEC-20261122-next-flow-skills-agents, text slice A (AC-1, AC-2, AC-5): the `/moai` skill
//! package has eight routes (nine since SPEC-20261124-moai-leader-route, ten since
//! SPEC-20261121-self-improvement-loop), `/moai work` takes a card through the whole flow, and the retired
//! SETUP, VERIFY and OPTIMIZE routes leave their rules in PROJECT, RUN and UPDATE. Text slice B
//! (AC-3): one flow reference and one audit contract, each within its byte budget. Text slice C
//! (AC-4): the shipped texts name no retired host, mode, gate or tool, and the points of the
//! slice B audit hold: the pull-request era's verdict and reservation became card notes. The
//! repair of the slice C audit adds the pins of its findings (`refs_` and `scrub_` tests).
//!
//! The tests read the skill files of this checkout; nothing is run and no HOME is touched. The
//! planted-copy tests write only into a temporary folder.

use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn package() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai")
}

fn read(rel: &str) -> String {
    fs::read_to_string(package().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn routes() -> Value {
    serde_json::from_str(&read("references/routes.json")).expect("routes.json is JSON")
}

fn route_keys() -> Vec<String> {
    let mut keys: Vec<String> = routes()["routes"]
        .as_object()
        .expect("routes.json has a `routes` object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

/// REQ-1 of SPEC-20261124-moai-leader-route (it changes the parent's eight to nine) and
/// SPEC-20261121-self-improvement-loop AC-34 (it adds IMPROVE): the ten routes, sorted.
const ROUTES: [&str; 10] = [
    "AGENT", "AUDIT", "IMPROVE", "LEADER", "PLAN", "PROJECT", "READ", "RUN", "SYNC", "UPDATE",
];

/// REQ-2, the files text slices A, B and C and Plan step 6 remove. Slice B adds
/// `references/internal/review.md` (absorbed into the audit contract), slice C
/// `references/internal/build-folder.md` (its rule, rewritten, is part of RUN's "Check-run
/// rules"), and Plan step 6 `references/rule-history.md` (moved to `docs/rule-history.md`).
const REMOVED: [&str; 9] = [
    "workflows/mode-agent.md",
    "workflows/mode-leader.md",
    "workflows/setup.md",
    "workflows/verify.md",
    "workflows/optimize.md",
    "references/adapters/herdr.md",
    "references/internal/review.md",
    "references/internal/build-folder.md",
    "references/rule-history.md",
];

/// D-14: the build rule RUN's "Check-run rules" held when the build-folder reference left the
/// package, and that `internal/build-slots` holds since SPEC-20261125-run-sync-procedure-receipt
/// (sections "Worktrees and build folders" and "Cleanup"; the sentences were reworded when they
/// moved): worktrees under `.claude/worktrees`, each building into its own folder, fixed slots
/// warmed by a clone of the seed's build folder, and removal when the work lands.
const BUILD_RULE: [&str; 8] = [
    "`.claude/worktrees/<name>`",
    "the build tool's default folder inside it",
    "for cargo, its own `target/`",
    "Leave `CARGO_TARGET_DIR` unset or point it at that folder",
    "`cp -c -R -p seed/target <slot>/target`",
    "After the card lands, a lane removes its own merged card worktree",
    "an audit worktree goes when its verdict is posted",
    "Delete from inside the worktree by relative path, never through an absolute or home path",
];

/// The lander's landing and release reference, where the lander's part of SYNC went
/// (SPEC-20261125-run-sync-procedure-receipt).
const LANDING_RELEASE: &str = "references/flows/landing-release.md";

/// REQ-5 and REQ-6: the byte budget of the flow reference and of the audit contract. The audit
/// contract grew from 6 KiB to 8 KiB in SPEC-20261125-audit-text-facts: it is now the one home of
/// the verdict line form and of what `moai card verdict` and `moai card land` do with a verdict.
const REF_LIMIT: usize = 8192;

/// The flow reference's own budget, 8 KiB: raised from 6 KiB to 7 KiB by
/// SPEC-20261123-lane-completion-handshake for the completion-message section, and to 8 KiB by
/// its audit repair, after the guard-mutant line joined the file.
const FLOW_REF_LIMIT: usize = 8192;

/// REQ-5: the flow reference and the meaning it alone explains.
const FLOW_REF: &str = "references/flows/next-flow.md";
const MEANING: &str = "New · engineering · eXperience · Together";
const FLOW_LINE: &str = "Work in parallel. Land once.";

/// REQ-5: the four technical rules, each with the letter of the name it must not be spelled as.
const RULES: [(char, &str); 4] = [
    ('n', "no tip chase"),
    ('e', "evidence before landing"),
    ('x', "exactly-once landing"),
    ('t', "a guarded tip"),
];

/// REQ-5: the condition the push sentence names.
const PUSH_CONDITION: &str = "only when the user has turned the remote copy on";

/// REQ-6: the audit contract.
const AUDIT_REF: &str = "references/audit.md";

/// Slice B audit N6: the one wording for a finding that lacks its file or its line.
const NO_FILE_LINE: &str =
    "A finding that does not name both a file and a line in the head counts as no finding";

/// Slice B audit N1: the pull-request era's verdict comment and audit reservation line. The flow
/// has no pull request between a lane and the integration branch, so no shipped text names them.
const PR_ERA: [&str; 2] = ["AUDIT #", "moai-audit-claim"];

/// REQ-4: the mode spellings SKILL.md no longer names.
const MODE_SPELLINGS: [&str; 5] = [
    "--mode-agent",
    "--mode-leader",
    "--autonomy",
    "MODE-AGENT",
    "MODE-LEADER",
];

/// REQ-4: the one sentence of SKILL.md that makes a dash option plain request text. It names
/// no retired flag (REQ-8).
const DASH_SENTENCE: &str =
    "A word of the request that is not a route, a dash option included, is request text and picks no route.";

/// REQ-3: the sentence of SKILL.md that picks AGENT by the leading word (the word is `agent` since
/// SPEC-20261125-agent-team-session-names REQ-15; `work` is no route word).
const AGENT_SENTENCE: &str =
    "A request whose first word after the skill name is `agent` picks AGENT";

/// SPEC-20261124-moai-leader-route REQ-2: the part of the same SKILL.md sentence that picks
/// LEADER by the leading word.
const LEADER_SENTENCE: &str = "one whose first word is `leader` picks LEADER";

/// REQ-3: the WORK procedure's step keys, in order.
/// C-493: a lane takes, makes its worktree, hands plan, impl and docs to the base agents in turn,
/// submits, sends its completion message and waits; it audits and lands nothing.
const WORK_STEPS: [&str; 8] = [
    "take", "worktree", "plan", "impl", "docs", "submit", "message", "wait",
];

/// The mode spellings `text` holds, in the order of `MODE_SPELLINGS`.
fn mode_spellings(text: &str) -> Vec<&'static str> {
    MODE_SPELLINGS
        .iter()
        .copied()
        .filter(|s| text.contains(s))
        .collect()
}

/// The body of the `## <name>` section of `text`, up to the next `## ` heading.
fn section<'a>(text: &'a str, name: &str) -> &'a str {
    let head = format!("\n## {name}\n");
    let at = text
        .find(&head)
        .unwrap_or_else(|| panic!("no `## {name}` section"));
    let body = &text[at + head.len()..];
    &body[..body.find("\n## ").unwrap_or(body.len())]
}

/// The numbered steps of a procedure written as `N. **key** — …`: (number, key) per step.
fn step_keys(procedure: &str) -> Vec<(usize, String)> {
    procedure
        .lines()
        .filter_map(|line| {
            let (number, rest) = line.split_once(". **")?;
            let number: usize = number.parse().ok()?;
            let (key, after) = rest.split_once("** — ")?;
            (!after.is_empty()).then(|| (number, key.to_string()))
        })
        .collect()
}

/// Every shipped text: the files under `skills/moai/` and `agents/`, as (repository path, text).
fn shipped_texts() -> Vec<(String, String)> {
    shipped_texts_under(Path::new(env!("CARGO_MANIFEST_DIR")))
}

/// The shipped texts of the tree at `root` (this checkout, or a copy of it in a test).
fn shipped_texts_under(root: &Path) -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    for top in ["skills/moai", "agents"] {
        walk(&root.join(top), &mut files);
    }
    files.sort();
    files
        .into_iter()
        .map(|p| {
            // Always spelled with `/`, as the exception list and the hit lines write it.
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let text = fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"));
            (rel, text)
        })
        .collect()
}

/// The (letter, rule) pairs `text` spells as the letters of the name: a rule with its letter set
/// before it (`N = no tip chase`, `- **T**: a guarded tip`) or marked inside it
/// (`e**X**actly-once landing`).
fn letter_spellings(text: &str) -> Vec<(char, &'static str)> {
    let separators = |c: char| c.is_whitespace() || "=:—–-*`_()→,.".contains(c);
    let mut hits = Vec::new();
    for line in text.lines() {
        let lower = line.to_lowercase();
        let bare: String = lower
            .chars()
            .filter(|c| !matches!(c, '*' | '`' | '_'))
            .collect();
        for (letter, rule) in RULES {
            // The rule without its article, so `T = guarded tip` is found as well.
            let core = rule.strip_prefix("a ").unwrap_or(rule);
            let before = lower.match_indices(core).any(|(at, _)| {
                let mut head = lower[..at].trim_end_matches(separators);
                if let Some(rest) = head.strip_suffix(" a") {
                    head = rest.trim_end_matches(separators);
                }
                let mut tail = head.chars().rev();
                tail.next() == Some(letter) && !tail.next().is_some_and(char::is_alphanumeric)
            });
            let inside = bare.contains(core) && !lower.contains(core);
            if before || inside {
                hits.push((letter, rule));
            }
        }
    }
    hits
}

/// AC-4: the shipped texts the scrub scans leave out, each with its reason. The rule history
/// left the package in Plan step 6 (`docs/rule-history.md`), so it is no longer shipped.
const SCRUB_EXCEPTIONS: [&str; 2] = [
    // Another card holds the interview question bank until it lands; its lines stay as they are.
    "skills/moai/references/internal/interview.md",
    // The manifest's origin reasons record where each file came from: history, not instructions.
    "skills/moai/references/source-manifest.json",
];

/// REQ-8: words no shipped text names, matched without regard to case: the retired hosts
/// (Codex in any spelling, OMP's skill command), the resident leader and its mode flags, the
/// pull-request audit gate (its job, its status and the merge and branch update it guarded), the
/// merge train and its numbers, and the repository's own harness agents; and the audit rule the
/// tier lines replaced (SPEC-20261123-audit-rule-text AC-4), "fresh-clone reproduction".
const REQ8_WORDS: [&str; 21] = [
    "fresh-clone reproduction",
    "codex",
    "$moai",
    "/skill:moai",
    "resident leader",
    "leader mode",
    "mode-agent",
    "mode-leader",
    "--autonomy",
    "/moai -a ",
    "/moai -l ",
    "merge train",
    "merge-train",
    "audit gate",
    "audit-gate",
    "moai/audit",
    "gh pr merge",
    "update-branch",
    "train number",
    "prj-reviewer",
    "prj-local-check",
];

/// REQ-8: OMP as a word of its own, without regard to case.
const REQ8_WHOLE_WORDS: [&str; 1] = ["omp"];

/// REQ-8: the older instruction files. A line may name them only as the older files moai moves
/// away from, which it says with the word in `OLDER`; CLAUDE.md is the instruction file.
const AGENTS_FILES: [&str; 2] = ["AGENTS.md", "AGENTS.local.md"];
const OLDER: &str = "older";

/// REQ-9: the tools and options Claude Code no longer has, matched as written.
const REQ9_WORDS: [&str; 7] = [
    "TodoWrite",
    "TaskOutput",
    "BashOutput",
    "agents wizard",
    "`/agents`",
    "`resume`",
    "`mode`",
];

/// REQ-9: the Grep and Glob tools as words of their own; a shipped text never assumes them.
const REQ9_WHOLE_WORDS: [&str; 2] = ["Grep", "Glob"];

/// D-10: TaskCreate is named only as a tool used when the host offers it.
const TASK_CREATE: &str = "TaskCreate";
const OFFERED: &str = "offer";

/// Whether `word` stands in `line` with no letter, digit or `_` on either side.
fn has_whole_word(line: &str, word: &str) -> bool {
    let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    line.match_indices(word).any(|(at, w)| {
        edge(line[..at].chars().next_back()) && edge(line[at + w.len()..].chars().next())
    })
}

/// The REQ-8 hits of one text: (line number, word).
fn req8_hits(text: &str) -> Vec<(usize, &'static str)> {
    let mut hits = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let lower = line.to_lowercase();
        for word in REQ8_WORDS {
            if lower.contains(word) {
                hits.push((number + 1, word));
            }
        }
        for word in REQ8_WHOLE_WORDS {
            if has_whole_word(&lower, word) {
                hits.push((number + 1, word));
            }
        }
        for file in AGENTS_FILES {
            if has_whole_word(line, file) && !has_whole_word(&lower, OLDER) {
                hits.push((number + 1, file));
            }
        }
    }
    hits
}

/// The REQ-9 hits of one text at repository path `path`: (line number, what was found).
fn req9_hits(path: &str, text: &str) -> Vec<(usize, &'static str)> {
    let mut hits = Vec::new();
    let mut in_frontmatter = path.starts_with("skills/") && text.starts_with("---\n");
    for (number, line) in text.lines().enumerate() {
        if number > 0 && line == "---" {
            in_frontmatter = false;
        }
        for word in REQ9_WORDS {
            if line.contains(word) {
                hits.push((number + 1, word));
            }
        }
        for word in REQ9_WHOLE_WORDS {
            if has_whole_word(line, word) {
                hits.push((number + 1, word));
            }
        }
        if line.trim_start().starts_with("!`") {
            hits.push((number + 1, "shell-injection block"));
        }
        if in_frontmatter && number > 0 && line.starts_with("model:") {
            hits.push((number + 1, "model key"));
        }
        if line.contains(TASK_CREATE) && !line.contains(OFFERED) {
            hits.push((number + 1, TASK_CREATE));
        }
    }
    hits
}

/// `path:line: word` for each hit of `scan` in the shipped texts under `root`, the exceptions
/// left out.
fn scrub_scan(root: &Path, scan: fn(&str, &str) -> Vec<(usize, &'static str)>) -> Vec<String> {
    shipped_texts_under(root)
        .into_iter()
        .filter(|(path, _)| !SCRUB_EXCEPTIONS.contains(&path.as_str()))
        .flat_map(|(path, text)| {
            scan(&path, &text)
                .into_iter()
                .map(move |(line, word)| format!("{path}:{line}: {word}"))
        })
        .collect()
}

/// A copy of this checkout's shipped texts in a fresh temporary folder.
fn shipped_copy() -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    for (path, text) in shipped_texts() {
        let to = copy.path().join(&path);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(&to, text).unwrap();
    }
    copy
}

/// The route cells of the chain table, one list per row.
fn chain_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Request") && !l.starts_with("| ---"))
        .map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split('|').map(str::trim).collect();
            assert_eq!(cells.len(), 4, "a chain row has four cells: {l}");
            cells[1].split(", ").map(str::to_string).collect()
        })
        .collect()
}

#[test]
fn routes_table_names_exactly_the_ten_routes() {
    assert_eq!(route_keys(), ROUTES, "the route table");
}

#[test]
fn routes_every_reference_is_a_shipped_file() {
    let routes = routes();
    for key in route_keys() {
        let want = format!("../workflows/{}.md", key.to_lowercase());
        assert_eq!(
            routes["routes"][&key]["reference"],
            Value::String(want.clone()),
            "{key}"
        );
        let rel = want.strip_prefix("../").unwrap();
        assert!(package().join(rel).is_file(), "{key}: {rel} is not shipped");
    }
}

#[test]
fn routes_removed_files_are_gone() {
    let left: Vec<&str> = REMOVED
        .iter()
        .copied()
        .filter(|rel| package().join(rel).exists())
        .collect();
    assert!(left.is_empty(), "still in the package: {left:?}");
}

#[test]
fn routes_skill_entry_names_no_mode_flag() {
    // The checker finds a planted spelling, so an empty result below means none is there.
    assert_eq!(
        mode_spellings("pick `/moai --mode-agent` or MODE-LEADER"),
        ["--mode-agent", "MODE-LEADER"]
    );
    assert_eq!(
        mode_spellings(&read("SKILL.md")),
        Vec::<&str>::new(),
        "SKILL.md"
    );
    let modes: Vec<String> = route_keys()
        .into_iter()
        .filter(|k| k.starts_with("MODE-"))
        .collect();
    assert!(modes.is_empty(), "mode routes: {modes:?}");
}

#[test]
fn routes_dash_options_are_plain_text() {
    assert_eq!(
        read("SKILL.md").matches(DASH_SENTENCE).count(),
        1,
        "SKILL.md holds the dash-option sentence once"
    );
}

#[test]
fn routes_chain_table_uses_only_table_routes() {
    let rows = chain_rows(&read("references/chains/index.md"));
    assert!(!rows.is_empty(), "the chain table has rows");
    for row in &rows {
        for route in row {
            assert!(
                ROUTES.contains(&route.as_str()),
                "the chain table names {route}"
            );
        }
    }
    assert!(
        rows.iter().any(|r| r.iter().any(|route| route == "AGENT")),
        "the chain table has an AGENT row"
    );
    // SPEC-20261124-moai-leader-route REQ-11: one LEADER row.
    assert_eq!(
        rows.iter()
            .filter(|r| r.iter().any(|route| route == "LEADER"))
            .count(),
        1,
        "the chain table has exactly one LEADER row"
    );
}

#[test]
fn routes_leader_is_picked_by_the_leading_word() {
    let skill = read("SKILL.md");
    assert!(
        skill.contains("`/moai leader`"),
        "SKILL.md names `/moai leader`"
    );
    assert!(
        skill.contains(LEADER_SENTENCE),
        "SKILL.md lacks {LEADER_SENTENCE:?}"
    );
    assert!(
        skill.contains(AGENT_SENTENCE),
        "the sentence that picks AGENT stays in SKILL.md"
    );
}

#[test]
fn work_steps_run_in_order() {
    let work = read("workflows/agent.md");
    let steps = step_keys(section(&work, "Procedure"));
    let numbers: Vec<usize> = steps.iter().map(|(n, _)| *n).collect();
    let keys: Vec<&str> = steps.iter().map(|(_, k)| k.as_str()).collect();
    assert_eq!(keys, WORK_STEPS, "the AGENT steps");
    assert_eq!(numbers, (1..=WORK_STEPS.len()).collect::<Vec<_>>());
}

#[test]
fn work_takes_with_card_next_and_submits_with_card_submit() {
    let work = read("workflows/agent.md");
    for command in [
        "`moai card next`",
        "`moai card take",
        "`moai card check <card> --generation <g> --path <p>`",
        "`moai card submit <card> --generation <g>`",
        "`moai check affected --card <base>..<head>`",
        "`moai card review <card> --generation <g>`",
    ] {
        assert!(work.contains(command), "agent.md lacks {command}");
    }
    // C-493: a lane audits and lands nothing, so no step lands a head.
    assert!(
        !work.contains("moai card land"),
        "agent.md tells a lane to land a head"
    );
}

#[test]
fn work_waits_and_goes_back_until_no_card_is_left() {
    let work = read("workflows/agent.md");
    let wait = section(&work, "Procedure")
        .lines()
        .find(|l| l.contains(". **wait** — "))
        .expect("agent.md has a wait step");
    assert!(
        wait.contains("until no card is left"),
        "the wait step: {wait}"
    );
}

#[test]
fn work_decision_becomes_a_blocked_note_on_the_card() {
    let work = read("workflows/agent.md");
    for phrase in [
        "`LANE-BLOCKED kind=decision",
        "as a note on the card",
        "never a question to the user",
    ] {
        assert!(work.contains(phrase), "agent.md lacks {phrase:?}");
    }
    for tool in ["AskUserQuestion", "request_user_input", "question tool"] {
        assert!(!work.contains(tool), "agent.md names {tool}");
    }
}

/// SPEC-20261124-lane-worktree-exit REQ-1 and REQ-2 (revision 2): the five sentences of the
/// paragraph that leaves the card's worktree after the hand-back, in the order of
/// `docs/lane-rules.md` (clean tree, note, `ExitWorktree(keep)`, `LANE-DONE` as the last line).
/// Each is compared whole, so a mutant that drops one word of one sentence fails the test.
const WORK_EXIT_SENTENCES: [&str; 5] = [
    "Before you write the READY, REPAIRED or blocked note, read `git status --short` in the worktree: it must print nothing, so commit what is uncommitted first and the head the note names holds it.",
    "After a READY or REPAIRED note you make no commit, because the note names the head its checks ran on.",
    "After the note, giving the card back and the message to the leader (when one is sent), leave the card's worktree with `ExitWorktree(keep)`, and never remove the worktree or move out of it with a shell `cd`.",
    "Write `LANE-DONE` as the last line of the turn, after that tool call.",
    "The next card starts outside every card worktree: enter the worktree the leader made with `EnterWorktree` and its `path`, or leave the current one first before you make a new one.",
];

/// SPEC-20261124-lane-worktree-exit REQ-3: the one sentence of "Exceptions and Permissions" that
/// keeps a session that works a card from opening a selection prompt. It names no host tool
/// (REQ-4; `work_decision_becomes_a_blocked_note_on_the_card` forbids the names).
const WORK_NO_PROMPT_SENTENCE: &str =
    "A session that works a card never opens a selection prompt for the person; whatever it needs decided goes in that note.";

#[test]
fn work_leaves_the_card_worktree_after_the_hand_back() {
    let work = read("workflows/agent.md");
    for sentence in WORK_EXIT_SENTENCES {
        assert!(work.contains(sentence), "agent.md lacks {sentence:?}");
    }
    // One paragraph, the sentences in order.
    let paragraph = work
        .split("\n\n")
        .find(|p| p.contains(WORK_EXIT_SENTENCES[0]))
        .expect("a paragraph holds the exit sentence");
    let at: Vec<usize> = WORK_EXIT_SENTENCES
        .iter()
        .map(|s| paragraph.find(s).unwrap_or(usize::MAX))
        .collect();
    assert!(
        at.windows(2).all(|w| w[0] < w[1]),
        "the exit sentences are not in one paragraph in order: {at:?}"
    );
    // It stands after the hand-back paragraph and before the exceptions.
    let hand_back = work
        .find("When a card is handed back, write the READY")
        .expect("agent.md has the hand-back paragraph");
    let exit = work.find(WORK_EXIT_SENTENCES[0]).unwrap();
    let exceptions = work
        .find("\n## Exceptions and Permissions\n")
        .expect("agent.md has the exceptions section");
    assert!(
        hand_back < exit && exit < exceptions,
        "the exit paragraph is out of place: {hand_back} {exit} {exceptions}"
    );
    assert!(
        !work.contains("ExitWorktree(remove)"),
        "agent.md tells a lane to remove a worktree"
    );
}

#[test]
fn work_asks_by_note_and_never_by_a_selection_prompt() {
    let work = read("workflows/agent.md");
    let exceptions = section(&work, "Exceptions and Permissions");
    assert!(
        exceptions.contains(WORK_NO_PROMPT_SENTENCE),
        "the exceptions lack {WORK_NO_PROMPT_SENTENCE:?}"
    );
    assert!(
        exceptions.contains("`LANE-BLOCKED kind=decision"),
        "the exceptions no longer name the blocked note"
    );
}

#[test]
fn work_is_picked_by_the_leading_word() {
    let skill = read("SKILL.md");
    assert!(
        skill.contains("`/moai agent`"),
        "SKILL.md names `/moai agent`"
    );
    assert!(
        !skill.contains("`/moai work`"),
        "SKILL.md still names `/moai work`"
    );
    assert!(
        skill.contains(AGENT_SENTENCE),
        "SKILL.md lacks {AGENT_SENTENCE:?}"
    );
}

/// SPEC-20261127-waiting-card-lease REQ-3: the one sentence that tells a lane to renew its held
/// card before it waits, and to renew rather than reclaim a lease of its own that ended. The AGENT
/// route carries it whole.
const WORK_RENEW_SENTENCE: &str = "Before you wait for the leader's answer or for another card's landing, run `moai card renew <card> --generation <g> --lease-secs 86400`; when your own lease has already ended, run the same command instead of `moai card reclaim`, which counts against the three-reclaim limit.";

#[test]
fn work_renews_before_waiting() {
    let work = read("workflows/agent.md");
    assert!(
        work.contains(WORK_RENEW_SENTENCE),
        "agent.md lacks {WORK_RENEW_SENTENCE:?}"
    );
}

#[test]
fn absorb_project_carries_the_setup_steps() {
    let project = read("workflows/project.md");
    for phrase in [
        "record the first work item with `moai card add`",
        "creating it is a write under the real HOME",
        "run `moai ledger-register-apply` only after its own pick in a selection",
        "Allowed initial local commit",
        "it never implies push or Issue publication",
        "existing commit is never amended",
    ] {
        assert!(project.contains(phrase), "project.md lacks {phrase:?}");
    }
}

#[test]
fn absorb_project_asks_the_four_languages_every_run() {
    let project = read("workflows/project.md");
    for phrase in [
        "the conversation language, the document language, the commit message language and the instruction file language",
        "is the suggested value, not a reason to skip the question",
    ] {
        assert!(project.contains(phrase), "project.md lacks {phrase:?}");
    }
}

#[test]
fn absorb_update_carries_a_leftover_preview_that_deletes_nothing() {
    let update = read("workflows/update.md");
    for phrase in [
        "`moai optimize-plan",
        "deletes, moves and writes nothing",
        "Deleting is a `guarded` choice",
    ] {
        assert!(update.contains(phrase), "update.md lacks {phrase:?}");
    }
}

/// The line of the `update.md` procedure that starts step `n` as `n. **`.
fn update_step(text: &str, n: usize) -> &str {
    let start = format!("{n}. **");
    text.lines()
        .find(|line| line.starts_with(&start))
        .unwrap_or_else(|| panic!("update.md has no step {n}"))
}

/// What steps 2 and 5 of `update.md` must say about the picks for the older instruction files:
/// the binary refuses `import`, offers `move` and `leave`, then `remove-originals` as an
/// optional step, and an `optional` step does not keep the project from reading as up to date.
fn update_picks_problems(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let ask = update_step(text, 2);
    if ask.contains("`import`") {
        problems.push("step 2 offers `import`, which the binary refuses".to_string());
    }
    for want in ["`move`", "`leave`", "`remove-originals`", "optional"] {
        if !ask.contains(want) {
            problems.push(format!("step 2 lacks {want:?}"));
        }
    }
    if !update_step(text, 5).contains("`optional`") {
        problems.push("step 5 does not count an `optional` step as nothing to do".to_string());
    }
    problems
}

#[test]
fn absorb_update_picks_are_move_leave_and_an_optional_remove_originals() {
    let problems = update_picks_problems(&read("workflows/update.md"));
    assert!(problems.is_empty(), "update.md: {problems:?}");
}

#[test]
fn absorb_update_picks_check_reads_what_it_says() {
    let old = "2. **Ask.** `move` (x), `import` (y) or `leave` (z).\n5. **Re-run and report.** a `skip` counts as nothing to do.";
    assert_eq!(update_picks_problems(old).len(), 4, "{old}");
    let good = "2. **Ask.** `move` or `leave`; later the optional step `remove-originals`.\n5. **Re-run and report.** a `skip` or an `optional` step counts as nothing to do.";
    assert_eq!(update_picks_problems(good), Vec::<String>::new(), "{good}");
}

/// RUN carried the retired VERIFY route's sections: "Check-run rules", "Lane worktrees and build
/// cache", "Change-specific rules" and "Shell and helper rules". SPEC-20261125-run-sync-
/// procedure-receipt (D-5) cut `run.md` to a procedure and moved the sections into references
/// that RUN's steps name: the check and test rules into `internal/check-rules`, the slots, build
/// folders, cleanup and cache into `internal/build-slots`, and the two rule sections and the
/// host worktree guard table into `internal/shell-guards`. Each stands once in its new file and
/// `run.md` holds none of the four old headings.
#[test]
fn absorb_run_carries_the_verify_sections() {
    let run = read("workflows/run.md");
    for name in [
        "Check-run rules",
        "Lane worktrees and build cache",
        "Change-specific rules",
        "Shell and helper rules",
    ] {
        assert_eq!(
            run.matches(&format!("\n## {name}\n")).count(),
            0,
            "run.md holds `## {name}` again: its rules belong in a reference"
        );
    }
    for (file, names) in [
        (
            "references/internal/check-rules.md",
            &["Who runs which check", "Citing a remote run", "Tests"][..],
        ),
        (
            "references/internal/build-slots.md",
            &[
                "Slots",
                "Limits",
                "Worktrees and build folders",
                "Cleanup",
                "Build cache",
            ][..],
        ),
        (
            "references/internal/shell-guards.md",
            &[
                "Change-specific rules",
                "Shell and helper rules",
                "Host worktree guard",
            ][..],
        ),
    ] {
        let text = read(file);
        for name in names {
            assert_eq!(
                text.matches(&format!("\n## {name}\n")).count(),
                1,
                "{file} holds `## {name}` once"
            );
        }
        // Every one of them is named by RUN, which is how a reader finds it.
        let entry = file
            .strip_prefix("references/")
            .and_then(|f| f.strip_suffix(".md"))
            .unwrap();
        assert!(
            run.contains(&format!("`{entry}`")),
            "run.md does not name `{entry}`"
        );
    }
}

#[test]
fn absorb_entry_names_no_retired_route() {
    for rel in ["SKILL.md", "references/chains/index.md"] {
        let text = read(rel);
        for word in ["SETUP", "VERIFY", "OPTIMIZE", "/moai optimize"] {
            assert!(!text.contains(word), "{rel} names {word}");
        }
    }
}

#[test]
fn refs_flow_reference_holds_each_stated_item() {
    let flow = read(FLOW_REF);
    assert!(
        flow.len() <= FLOW_REF_LIMIT,
        "{FLOW_REF} is {} bytes, over {FLOW_REF_LIMIT}",
        flow.len()
    );
    for phrase in [
        MEANING,
        FLOW_LINE,
        "`.claude/worktrees`",
        "submits two things and nothing else: its head commit and the base its checks ran on",
        "`moai card land <card> --head <40 hex> --by leader`",
        "protection hook",
        "Remote checks never block a landing",
        // Slice B audit N9: the switch by its name and default.
        "the `remote_copy` setting, off by default",
    ] {
        assert!(flow.contains(phrase), "{FLOW_REF} lacks {phrase:?}");
    }
    let lower = flow.to_lowercase();
    for (_, rule) in RULES {
        assert!(lower.contains(rule), "{FLOW_REF} lacks the rule {rule:?}");
    }
}

#[test]
fn refs_meaning_is_in_exactly_one_shipped_text() {
    let holders: Vec<String> = shipped_texts()
        .into_iter()
        .filter(|(_, text)| text.contains(MEANING))
        .map(|(path, _)| path.replace('\\', "/"))
        .collect();
    assert_eq!(holders, [format!("skills/moai/{FLOW_REF}")]);
}

#[test]
fn refs_no_shipped_text_spells_the_rules_as_letters() {
    const NONE: [(char, &str); 0] = [];
    // The checker finds a planted spelling, so an empty result below means none is there.
    assert_eq!(
        letter_spellings("N = no tip chase"),
        [('n', "no tip chase")]
    );
    assert_eq!(
        letter_spellings("- **X** — exactly-once landing"),
        [('x', "exactly-once landing")]
    );
    assert_eq!(
        letter_spellings("e**X**actly-once landing"),
        [('x', "exactly-once landing")]
    );
    assert_eq!(
        letter_spellings("- **T**: a guarded tip"),
        [('t', "a guarded tip")]
    );
    assert_eq!(
        letter_spellings("T = guarded tip"),
        [('t', "a guarded tip")]
    );
    assert_eq!(
        letter_spellings(
            "Four rules: no tip chase, evidence before landing, exactly-once landing and a guarded tip."
        ),
        NONE
    );
    for (path, text) in shipped_texts() {
        assert_eq!(letter_spellings(&text), NONE, "{path}");
    }
}

#[test]
fn refs_push_sentence_names_the_remote_copy() {
    let flow = read(FLOW_REF);
    let pushes: Vec<&str> = flow
        .split(". ")
        .flat_map(|s| s.split('\n'))
        .filter(|s| s.contains("push") && s.contains("fast-forward"))
        .collect();
    assert!(!pushes.is_empty(), "{FLOW_REF} has no push sentence");
    for sentence in pushes {
        assert!(
            sentence.contains(PUSH_CONDITION),
            "the push sentence lacks its condition: {sentence}"
        );
    }
}

#[test]
fn refs_audit_contract_holds_each_stated_item() {
    let audit = read(AUDIT_REF);
    assert!(
        audit.len() <= REF_LIMIT,
        "{AUDIT_REF} is {} bytes, over {REF_LIMIT}",
        audit.len()
    );
    for name in [
        "What the auditor receives",
        "What the auditor returns",
        "Who records the verdict",
    ] {
        assert!(
            !section(&audit, name).trim().is_empty(),
            "{AUDIT_REF}: `## {name}` is empty"
        );
    }
    assert!(
        audit.contains("The author of a change never audits it"),
        "{AUDIT_REF} lacks the author rule"
    );
}

#[test]
fn refs_audit_contract_states_the_five_side_rules() {
    let audit = read(AUDIT_REF);
    for phrase in [
        "A local code review of the `<base>..<head>` range is allowed evidence",
        "never with its `--fix` or `--comment` option",
        "A re-audit goes to the first auditor",
        "A lane's tree-bound check result may be cited",
        "No forked session and no advisor session audits",
        NO_FILE_LINE,
    ] {
        assert!(audit.contains(phrase), "{AUDIT_REF} lacks {phrase:?}");
    }
}

/// Slice B audit N6: a finding with a file but no line was "no finding" in one line and a refused
/// set in another. The contract says it once; the returns line points to it.
#[test]
fn refs_audit_contract_treats_a_finding_without_a_line_one_way() {
    let audit = read(AUDIT_REF);
    assert_eq!(
        audit.matches(NO_FILE_LINE).count(),
        1,
        "{AUDIT_REF} states {NO_FILE_LINE:?} once"
    );
    assert!(
        !audit.contains("names no file and no line"),
        "{AUDIT_REF} keeps the old wording"
    );
    let returns = section(&audit, "What the auditor returns");
    let findings = returns
        .lines()
        .find(|l| l.starts_with("- Its findings"))
        .expect("the returns list has a findings line");
    // The sentence is pinned once, in the side rules (above); the findings line does not repeat it.
    assert!(
        !findings.contains("counts as no finding"),
        "the findings line repeats the side rule: {findings}"
    );
    let side = section(&audit, "Side rules");
    assert!(
        side.lines()
            .any(|l| l.starts_with("- ") && l.contains(NO_FILE_LINE)),
        "the side rules lack the one line that says it: {side}"
    );
}

/// Slice B audit N2: the session that records the verdict is never an author of the head; the
/// contract alone says who takes the recording over, and the chain rules point to it.
#[test]
fn refs_audit_contract_alone_says_who_records_a_verdict_the_parent_wrote() {
    let audit = read(AUDIT_REF);
    let who = section(&audit, "Who records the verdict");
    assert!(
        who.contains("The auditing session records the verdict itself with `moai card verdict "),
        "{AUDIT_REF}: {who}"
    );
    assert!(
        who.contains("The leader never records a verdict for an auditor"),
        "{AUDIT_REF}: {who}"
    );
    let chains = read("references/chains/index.md");
    let rules = chains.split("Rules for every chain:").nth(1).unwrap();
    assert!(
        rules.contains("`references/audit.md`, \"Who records the verdict\""),
        "chains/index.md rules do not point to the contract"
    );
    assert!(
        !rules.contains("the parent session, not the agent, writes the verdict"),
        "chains/index.md rules restate who writes the verdict"
    );
}

/// Slice B audit N1: the AUDIT steps of the pull-request era are card notes now; the RUN
/// lifetime rule starts when the card lands. The verdict line form stands once, in the audit
/// contract (SPEC-20261125-audit-text-facts REQ-2), and the workflow points to it.
#[test]
fn refs_audit_steps_record_on_the_card() {
    let contract = read(AUDIT_REF);
    assert!(
        contract.contains(
            "`AUDIT <card> (<one-line scope>) head <40-hex> base <40-hex> — verdict: PASS|FAIL`"
        ),
        "{AUDIT_REF} lacks the verdict line form"
    );
    let audit = read("workflows/audit.md");
    for phrase in [
        "section \"Who records the verdict\"",
        "The lane's ready note names the tier",
        "reserve the head with one note on the card",
        "only when no other reservation note names the same head",
        "goes on the card as a note with no verdict line",
    ] {
        assert!(audit.contains(phrase), "audit.md lacks {phrase:?}");
    }
    // The worktree's lifetime rule left RUN's "Lane worktrees and build cache" for the cleanup
    // list of `internal/build-slots` (SPEC-20261125-run-sync-procedure-receipt): its words
    // "After the card lands" and "an audit worktree goes when its verdict is posted".
    let run = read("workflows/run.md");
    let slots = section(&read("references/internal/build-slots.md"), "Cleanup").to_string();
    assert!(
        slots.contains("After the card lands, a lane removes its own merged card worktree")
            && slots.contains("an audit worktree goes when its verdict is posted"),
        "build-slots.md: the lifetime rule does not start when the card lands"
    );
    for (file, text) in [("run.md", &run), ("build-slots.md", &slots)] {
        assert!(
            !text.contains("pull request is merged"),
            "{file} waits for a merged pull request"
        );
    }
}

/// Slice B audit N1: no shipped text names the verdict comment or the reservation line of the
/// pull-request era.
#[test]
fn scrub_shipped_texts_name_no_pull_request_verdict_or_claim() {
    let hits: Vec<String> = shipped_texts()
        .into_iter()
        .filter(|(path, _)| !SCRUB_EXCEPTIONS.contains(&path.as_str()))
        .flat_map(|(path, text)| {
            text.lines()
                .enumerate()
                .flat_map(|(number, line)| {
                    PR_ERA
                        .iter()
                        .filter(|word| line.contains(*word))
                        .map(|word| format!("{path}:{}: {word}", number + 1))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        hits.is_empty(),
        "pull-request era lines:\n{}",
        hits.join("\n")
    );
}

/// Slice B audit N3: where a route starts work, the flow reference is named by its entry — in
/// SKILL.md (whose one package path stays the route table), in AGENT's input, and in the AGENT row
/// of the chain table beside `internal/git-safety`, each entry of that cell a package file under
/// `references/`.
#[test]
fn refs_route_start_names_the_flow_reference() {
    let entry = FLOW_REF
        .strip_prefix("references/")
        .and_then(|e| e.strip_suffix(".md"))
        .unwrap();
    assert!(
        read("SKILL.md").contains(&format!("`{entry}`")),
        "SKILL.md does not name {entry}"
    );
    let work = read("workflows/agent.md");
    assert!(
        section(&work, "Input").contains(&format!("`{entry}`")),
        "agent.md's input does not name {entry}"
    );
    let chains = read("references/chains/index.md");
    let row = chains
        .lines()
        .find(|l| l.starts_with("| Work through the cards |"))
        .expect("the chain table has the AGENT row");
    let cells: Vec<&str> = row.trim_matches('|').split('|').map(str::trim).collect();
    let reads: Vec<&str> = cells[3].split(", ").collect();
    for want in ["internal/git-safety", entry] {
        assert!(reads.contains(&want), "the AGENT row lacks {want}: {row}");
    }
    for r in reads {
        assert!(
            package().join(format!("references/{r}.md")).is_file(),
            "the AGENT row names {r}, which is no package file"
        );
    }
}

/// Slice B audit N11: the flows folder holds the flow reference and, since
/// SPEC-20261125-agent-team-session-names REQ-19 and REQ-23, the message table beside it; since
/// SPEC-20261125-run-sync-procedure-receipt it also holds the lander's landing and release
/// reference, where the lander's part of SYNC went; since SPEC-20261213-ended-holder-cards it
/// holds the leader's ended-holder reference as well.
#[test]
fn refs_flows_folder_holds_exactly_the_flow_and_the_message_table() {
    let folder = package().join(Path::new(FLOW_REF).parent().unwrap());
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let want = Path::new(FLOW_REF)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        names,
        [
            "ended-holders.md".to_string(),
            "landing-release.md".to_string(),
            want,
            "team-messages.md".to_string()
        ]
    );
}

/// Slice B audit N11: both references of slice B begin, after their title, with the line that
/// says when to read them.
#[test]
fn refs_new_references_begin_with_when_to_read() {
    for rel in [FLOW_REF, AUDIT_REF] {
        let text = read(rel);
        let lines: Vec<&str> = text.lines().take(3).collect();
        assert!(
            lines.len() == 3
                && lines[0].starts_with("# ")
                && lines[1].is_empty()
                && lines[2].starts_with("When to read: "),
            "{rel} does not begin with a \"When to read:\" line: {lines:?}"
        );
    }
}

#[test]
fn refs_audit_contract_points_to_the_check_run_rules() {
    // RUN's "Check-run rules" became `internal/check-rules` (SPEC-20261125-run-sync-procedure-
    // receipt), the one place that says who runs which check and when a remote run may be cited.
    let audit = read(AUDIT_REF);
    assert!(
        audit.contains("`internal/check-rules`"),
        "{AUDIT_REF} does not point to the check rules"
    );
    // The check rules' own words stay there.
    for restated in ["Citation conditions", "| Role and change |", "head_sha"] {
        assert!(
            !audit.contains(restated),
            "{AUDIT_REF} restates {restated:?}"
        );
    }
}

/// The build rule lives in `internal/build-slots`, which RUN step 1 names (SPEC-20261125-run-
/// sync-procedure-receipt moved it out of RUN's "Check-run rules"): the sections "Worktrees and
/// build folders" and "Cleanup" together hold `BUILD_RULE`.
#[test]
fn refs_run_check_run_rules_hold_the_build_rule() {
    let run = read("workflows/run.md");
    let slots = read("references/internal/build-slots.md");
    let rules = format!(
        "{}\n{}",
        section(&slots, "Worktrees and build folders"),
        section(&slots, "Cleanup")
    );
    for phrase in BUILD_RULE {
        assert!(
            rules.contains(phrase),
            "build-slots.md \"Worktrees and build folders\" and \"Cleanup\" lack {phrase:?}"
        );
    }
    // The retired rule's home build folder is not the rule any more.
    let home_build = format!("~/{}/build", moai_cli::state_root::MOAI_DIR);
    assert!(
        !rules.contains(&home_build),
        "build-slots.md names {home_build}"
    );
    // Slice C audit B1, revised by SPEC-20261123-lane-env-own-target: `moai lane-env` only
    // unsets `CARGO_TARGET_DIR` and points the cargo home at a prepared cache (it makes no
    // build folder under the home), so neither RUN nor its build reference names a lane-env
    // step: the worktree's own `target/` needs none.
    for (file, text) in [("run.md", &run), ("build-slots.md", &slots)] {
        for step in ["lane-env", "eval \"$(moai lane-env", "eval \"$e\""] {
            assert!(!text.contains(step), "{file} names {step:?}");
        }
    }
    // Slice C audit N-g: the build output goes by relative path, the worktree itself through
    // the one removal command: a read-only plan (`--worktree <path>` plans only that worktree),
    // then the apply command with the plan's digest (both flags are in `--help`), in the build
    // rule and in AUDIT's cleanup alike.
    for phrase in [
        "`--worktree <path>` (repeatable) plans only that worktree",
        "`moai worktree-gc-apply <project> --integration-ref <ref> --plan-digest <digest> --permission-reference <ref>`",
    ] {
        assert!(
            rules.contains(phrase),
            "build-slots.md \"Cleanup\" does not name how the worktree itself is removed: {phrase:?}"
        );
    }
    assert!(
        !read("workflows/audit.md").contains("after the user confirms"),
        "audit.md removes an audit worktree another way"
    );
}

/// Slice C audit B2: SYNC lands a card through the flow — the lane only commits, the lander lands
/// once after a recorded verdict — and keeps the pull request for a release. The references the
/// plan's step 5 names no longer tie a SPEC to a pull request or read a lane's merge state.
/// SPEC-20261125-run-sync-procedure-receipt split SYNC: the lane's part stays in `sync.md`
/// ("A lane only commits"), the lander's landing and release part is `flows/landing-release`.
#[test]
fn refs_sync_lands_a_card_through_the_flow() {
    let sync = read("workflows/sync.md");
    let landing = read(LANDING_RELEASE);
    assert!(
        sync.contains("A lane only commits"),
        "sync.md lacks \"A lane only commits\""
    );
    assert!(
        sync.contains("`flows/landing-release`"),
        "sync.md does not point to the landing and release reference"
    );
    for phrase in [
        "A lane only commits",
        "`moai card land <card> --head <40 hex> --by leader`",
        "after a passing verdict is recorded on the card",
        "A release pull request is the only pull request",
    ] {
        assert!(
            landing.contains(phrase),
            "landing-release.md lacks {phrase:?}"
        );
    }
    for retired in [
        "M-Flow",
        "MERGE-READY",
        "redoes step 2",
        "Pre-stacking",
        "Docs-only insertion",
        "pushes it; gets the independent audit",
    ] {
        assert!(!sync.contains(retired), "sync.md keeps {retired:?}");
        assert!(
            !landing.contains(retired),
            "landing-release.md keeps {retired:?}"
        );
    }
    let sdd = read("references/internal/sdd.md");
    assert!(
        !sdd.contains("= one pull request"),
        "sdd.md ties a SPEC to a pull request"
    );
    let safety = read("references/internal/git-safety.md");
    assert!(
        !safety.contains("the pull request's merge state"),
        "git-safety.md reads a lane's pull request"
    );
}

/// SPEC-20261214-release-finish-command REQ-26: the release reference names the command that
/// records the remote `main` after a release, each refusal and what to do, and the hand join is gone.
#[test]
fn refs_release_record_names_release_finish() {
    let landing = read(LANDING_RELEASE);
    for phrase in [
        "`moai card release-finish --head <40 hex of the release head> --by leader`",
        "it runs no check and takes no second review",
        "The command never pushes `main`",
        "A refusal leaves both local branches where they were",
        "`origin` cannot be read or the fetch fails",
        "`main` is not a two-parent merge of that head",
        "its tree differs from the head's tree",
        "The release head is not inside the integration tip",
        "would change a file",
        "it has a case variant",
        "is checked out in a worktree",
        "The same call finishes what an earlier one left",
    ] {
        assert!(
            landing.contains(phrase),
            "landing-release.md lacks {phrase:?}"
        );
    }
    for retired in ["git merge --no-ff --no-commit origin/main", "open question"] {
        assert!(
            !landing.contains(retired),
            "landing-release.md keeps {retired:?}"
        );
    }
}

/// Slice C audit B3: AUDIT does not send its reader to SYNC for how a verdict reaches
/// integration; its own verdict note and the audit contract say it.
#[test]
fn refs_audit_sends_no_reader_to_sync_for_integration() {
    let audit = read("workflows/audit.md");
    let both: Vec<&str> = audit
        .lines()
        .filter(|l| l.contains("SYNC") && l.contains("integration"))
        .collect();
    assert!(both.is_empty(), "audit.md: {both:?}");
    assert!(!audit.contains("procedure steps 7 and 8"), "audit.md");
}

/// Slice C audit N-e: the line below a verdict's first line has one form, the auditor's
/// `Moai-Session` value, in AUDIT, the trailer reference and the chain rules; no shipped text
/// claims a tool that compares it on a card (the card verdict reader takes the first line only).
#[test]
fn refs_the_verdict_names_its_auditor_one_way() {
    // The example verdict note lives in the audit contract's "Who records the verdict" section
    // (SPEC-20261125-audit-text-facts REQ-2).
    let contract = read(AUDIT_REF);
    let step = &contract[contract
        .find("## Who records the verdict")
        .expect("a Who records the verdict section")..];
    let example = &step[step.find("```text\n").expect("an example") + 8..];
    let second = example.lines().nth(1).unwrap_or_default().trim();
    assert!(second.starts_with("Moai-Session: "), "{second}");
    for rel in [
        "workflows/audit.md",
        "references/internal/commit-trailers.md",
        "references/chains/index.md",
    ] {
        let text = read(rel);
        assert!(
            !text.contains("auditor: agent-"),
            "{rel} teaches `auditor:`"
        );
        assert!(
            !text.contains("author check"),
            "{rel} names an author check"
        );
    }
    assert!(
        read("references/internal/commit-trailers.md")
            .contains("the line below the verdict's first line is `Moai-Session: <value>`"),
        "commit-trailers.md lacks the second line's form"
    );
}

/// D-19: REQ-8 keeps the retired second host's name out of the texts, so the tier 2 list names
/// its dot folder by where it sits, once.
const SECOND_HOST_FOLDER: &str = "the retired second host's dot folder";

/// D-19 again: a shipped text names no repository-only `tools/` script, so the tier 2 list names
/// the code's prefixes that start with `tools/` by what they are, once.
const REPO_TOOLS_STAND_IN: &str = "the repository's own check tools";

/// Where the tier 2 list of the audit contract opens and where its sentence ends.
const TIER2_LIST_OPEN: &str = "sets the floor to tier 2: ";
const TIER2_LIST_CLOSE: &str = ". This is the list the tier code reads";

/// What is wrong with the tier 2 list of the audit contract's "Audit tiers" section against
/// `src/gate.rs` `TIER2_PREFIXES`: an entry the code has and the list lacks, an entry the list
/// has and the code lacks, an entry written twice, a stand-in for the retired second host's
/// folder that is not there exactly once, a stand-in for the repository's `tools/` prefixes that
/// is not there exactly once, or a backticked `tools/` entry. The list's entries are its
/// backticked paths and the first stand-in, which stands for the code's one prefix that names
/// that host; the second stands for every code prefix that starts with `tools/`, so the entries
/// compared with the code are the code's prefixes without those.
fn tier2_list_problems(tiers: &str) -> Vec<String> {
    let Some(start) = tiers
        .find(TIER2_LIST_OPEN)
        .map(|at| at + TIER2_LIST_OPEN.len())
    else {
        return vec![format!("no {TIER2_LIST_OPEN:?}")];
    };
    let Some(len) = tiers[start..].find(TIER2_LIST_CLOSE) else {
        return vec![format!("no {TIER2_LIST_CLOSE:?}")];
    };
    let list = &tiers[start..start + len];
    let host = moai_cli::gate::TIER2_PREFIXES
        .iter()
        .find(|p| p.contains("codex"))
        .expect("the code names the retired second host's folder");
    let (repo_tools, code_prefixes): (Vec<&str>, Vec<&str>) = moai_cli::gate::TIER2_PREFIXES
        .iter()
        .partition(|p| p.starts_with("tools/"));
    assert!(
        !repo_tools.is_empty(),
        "the code has no `tools/` prefix, so {REPO_TOOLS_STAND_IN:?} would stand for nothing"
    );
    let stand_ins = list.matches(SECOND_HOST_FOLDER).count();
    let mut problems = Vec::new();
    if stand_ins != 1 {
        problems.push(format!("{SECOND_HOST_FOLDER:?} stands {stand_ins} times"));
    }
    let tools_stand_ins = list.matches(REPO_TOOLS_STAND_IN).count();
    if tools_stand_ins != 1 {
        problems.push(format!(
            "{REPO_TOOLS_STAND_IN:?} stands {tools_stand_ins} times"
        ));
    }
    let mut entries: Vec<String> = Vec::new();
    for entry in list.split('`').skip(1).step_by(2) {
        if entry.starts_with("tools/") {
            problems.push(format!("lists a tools/ entry by name: `{entry}`"));
        } else {
            entries.push(entry.to_string());
        }
    }
    entries.extend((0..stand_ins).map(|_| host.to_string()));
    for prefix in &code_prefixes {
        if !entries.iter().any(|e| e == prefix) {
            problems.push(format!("lacks `{prefix}`"));
        }
    }
    let mut seen: Vec<&str> = Vec::new();
    for entry in &entries {
        if !code_prefixes.contains(&entry.as_str()) {
            problems.push(format!("has `{entry}`, which the code lacks"));
        } else if seen.contains(&entry.as_str()) {
            problems.push(format!("has `{entry}` twice"));
        }
        seen.push(entry);
    }
    problems
}

/// Follow-up F4 of the slice C verdict: the tier 2 list check fails on an entry the code lacks
/// as well as on one the list lacks, and keeps exactly one stand-in for the retired second
/// host's dot folder and exactly one for the repository's `tools/` prefixes, with no `tools/`
/// entry named.
#[test]
fn refs_audit_tier_list_check_fails_on_an_extra_entry() {
    let contract = read(AUDIT_REF);
    let tiers = section(&contract, "Audit tiers");
    assert!(
        tier2_list_problems(tiers).is_empty(),
        "the real list has a problem"
    );
    let extra = tiers.replacen("`CLAUDE.md`", "`CLAUDE.md`, `src/extra`", 1);
    assert_ne!(extra, tiers, "the planted entry went in");
    assert!(
        !tier2_list_problems(&extra).is_empty(),
        "an entry the code lacks passes"
    );
    let twice = tiers.replacen(
        SECOND_HOST_FOLDER,
        &format!("{SECOND_HOST_FOLDER}, {SECOND_HOST_FOLDER}"),
        1,
    );
    assert!(
        !tier2_list_problems(&twice).is_empty(),
        "a second stand-in for the retired host's folder passes"
    );
    let missing = tiers.replacen("`REVIEW.md`, ", "", 1);
    assert_ne!(missing, tiers, "the entry was taken out");
    assert!(
        !tier2_list_problems(&missing).is_empty(),
        "a missing entry passes"
    );
    let tools_twice = tiers.replacen(
        REPO_TOOLS_STAND_IN,
        &format!("{REPO_TOOLS_STAND_IN}, {REPO_TOOLS_STAND_IN}"),
        1,
    );
    assert_ne!(tools_twice, tiers, "the second tools stand-in went in");
    assert!(
        !tier2_list_problems(&tools_twice).is_empty(),
        "a second stand-in for the repository's tools passes"
    );
    let tools_missing = tiers.replacen(REPO_TOOLS_STAND_IN, "the rest", 1);
    assert_ne!(tools_missing, tiers, "the tools stand-in was taken out");
    assert!(
        !tier2_list_problems(&tools_missing).is_empty(),
        "a missing stand-in for the repository's tools passes"
    );
    let named = tiers.replacen(REPO_TOOLS_STAND_IN, "`tools/local_check.sh`", 1);
    assert_ne!(named, tiers, "the tools entry went in by name");
    assert!(
        !tier2_list_problems(&named).is_empty(),
        "a tools/ entry named in backticks passes"
    );
}

/// The words of a pull request: the words themselves, GitHub's event name and `PR` as a word.
fn names_a_pull_request(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("pull request") || lower.contains("pull_request") || has_whole_word(text, "PR")
}

/// Follow-up F2 of the slice C verdict: the lane-era words SYNC keeps out of every passage that
/// is not about the release pull request (a lane pushes nothing; a card lands, it is not merged).
const LANE_ERA: [&str; 3] = ["PR body", "will be pushed", "after the merge"];

/// The passages of a workflow text: a heading, a paragraph, or a numbered step with the lines
/// indented below it.
fn passages(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let step = line
            .split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if line.trim().is_empty() {
            open = false;
        } else if !open || step || line.starts_with('#') {
            out.push(line.to_string());
            open = true;
        } else if let Some(last) = out.last_mut() {
            last.push('\n');
            last.push_str(line);
        }
    }
    out
}

/// The bold title of a numbered step (`5. **Landing and the release pull request.** …`), or
/// nothing for a passage that is not one.
fn step_title(passage: &str) -> &str {
    passage
        .split_once(". **")
        .filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        .and_then(|(_, rest)| rest.split_once("**"))
        .map_or("", |(title, _)| title)
}

/// The sentences of `text` that name a pull request or a lane-era word and are not about the
/// release pull request: neither the sentence nor the title of its step names it.
fn pull_request_outside_a_release(text: &str) -> Vec<String> {
    const RELEASE: &str = "release pull request";
    let mut hits = Vec::new();
    for passage in passages(text) {
        if step_title(&passage).to_lowercase().contains(RELEASE) {
            continue;
        }
        for sentence in passage.split(". ").flat_map(|s| s.split('\n')) {
            let named =
                names_a_pull_request(sentence) || LANE_ERA.iter().any(|w| sentence.contains(w));
            if named && !sentence.to_lowercase().contains(RELEASE) {
                hits.push(sentence.chars().take(100).collect());
            }
        }
    }
    hits
}

#[test]
fn refs_sync_names_a_pull_request_only_for_a_release() {
    // The checker reads what it says: a planted sentence is found, a release sentence or a step
    // whose title names the release pull request is not, and `PR` counts only as a word.
    assert_eq!(
        passages("# T\n\na\nb\n\n1. x\n   - y\n2. z\n"),
        ["# T", "a\nb", "1. x\n   - y", "2. z"]
    );
    assert_eq!(
        pull_request_outside_a_release(
            "1. **Gate.** Open a PR. The release pull request merges.\n\
             2. **Release pull request merge.** The pull request merges.\n"
        ),
        ["**Gate.** Open a PR"]
    );
    assert_eq!(
        pull_request_outside_a_release("A step after the merge. A PRESS kit.\n"),
        ["A step after the merge"]
    );
    // SYNC's lander part is `flows/landing-release.md` since SPEC-20261125-run-sync-procedure-
    // receipt: the scan covers both files.
    let hits = pull_request_outside_a_release(&read("workflows/sync.md"));
    assert!(hits.is_empty(), "sync.md: {hits:#?}");
    let hits = pull_request_outside_a_release(&read(LANDING_RELEASE));
    assert!(hits.is_empty(), "landing-release.md: {hits:#?}");
}

/// Follow-up F3 of the slice C verdict: SYNC's work ledger is the card ledger AGENT reads.
#[test]
fn refs_sync_work_ledger_is_the_card_ledger() {
    let sync = read("workflows/sync.md");
    assert!(
        read("workflows/agent.md").contains("The project's card ledger"),
        "agent.md no longer reads the card ledger"
    );
    assert!(
        sync.contains("The work ledger is the project's card ledger"),
        "sync.md does not name the card ledger"
    );
    assert!(
        !sync.contains("forge Issues only"),
        "sync.md keeps the forge Issues ledger"
    );
}

/// Slice C audit N-b, N-c, N-d and N-f: the tier paragraph names the ready note's form, points
/// to the audit contract's list of the code's tier 2 prefixes, and says that a tier stated in a
/// verdict's scope is read. Who audits each class is the contract's four tier lines now
/// (SPEC-20261123-audit-rule-text D-6), which the paragraph points to instead of restating.
#[test]
fn refs_audit_tiers_match_the_code_floor() {
    let audit = read("workflows/audit.md");
    let tier = audit
        .lines()
        .find(|l| l.contains("**Audit tier.**"))
        .expect("an Audit tier step");
    for phrase in [
        "`audit-tier: 0|1|2 <reason>`",
        "the four tier lines of the audit contract",
        "the tier 2 prefixes the audit contract lists (its section \"Audit tiers\")",
    ] {
        assert!(tier.contains(phrase), "the tier step lacks {phrase:?}");
    }
    // A workflow names no package path (`product_cli`), so the list lives in the contract.
    let contract = read(AUDIT_REF);
    let problems = tier2_list_problems(section(&contract, "Audit tiers"));
    assert!(problems.is_empty(), "the tier 2 list: {problems:#?}");
    // The verdict line form, and so the sentence about the tier in its scope, is the contract's
    // alone (SPEC-20261125-audit-text-facts REQ-2).
    let note = section(&contract, "Who records the verdict");
    assert!(
        note.contains("`tier <N>` in its scope is read"),
        "the verdict note does not say the stated tier is read"
    );
}

/// Slice C audit N-h: the block AUDIT hands its agent names `head` in the one list.
#[test]
fn refs_audit_agent_block_names_the_head_once() {
    let audit = read("workflows/audit.md");
    let block = audit
        .lines()
        .find(|l| l.contains("Give it one block"))
        .expect("the block line");
    assert!(block.contains("`head`"), "{block}");
    assert!(!audit.contains("Its block also carries `head`"), "audit.md");
}

#[test]
fn refs_no_shipped_text_names_the_removed_build_folder_reference() {
    let naming: Vec<String> = shipped_texts()
        .into_iter()
        .filter(|(_, text)| text.contains("internal/build-folder"))
        .map(|(path, _)| path)
        .collect();
    assert!(
        naming.is_empty(),
        "still name internal/build-folder: {naming:?}"
    );
}

#[test]
fn scrub_shipped_texts_name_no_retired_host_mode_or_gate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let hits = scrub_scan(root, |_, text| req8_hits(text));
    assert!(hits.is_empty(), "REQ-8 words:\n{}", hits.join("\n"));
}

#[test]
fn scrub_shipped_texts_name_no_retired_tool() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let hits = scrub_scan(root, req9_hits);
    assert!(hits.is_empty(), "REQ-9 tools:\n{}", hits.join("\n"));
}

#[test]
fn scrub_finds_a_word_planted_in_a_copy() {
    let planted = "skills/moai/workflows/agent.md";
    for (word, scan) in [
        (
            "Run it as `$moai work` in Codex CLI.",
            (|_: &str, text: &str| req8_hits(text)) as fn(&str, &str) -> Vec<(usize, &'static str)>,
        ),
        ("Keep the list with TodoWrite.", req9_hits),
    ] {
        let copy = shipped_copy();
        let before = scrub_scan(copy.path(), scan);
        let file = copy.path().join(planted);
        let mut text = fs::read_to_string(&file).unwrap();
        let line = text.lines().count() + 1;
        text.push_str(word);
        text.push('\n');
        fs::write(&file, text).unwrap();
        let after = scrub_scan(copy.path(), scan);
        let new: Vec<&String> = after.iter().filter(|h| !before.contains(h)).collect();
        assert!(!new.is_empty(), "the scan missed {word:?}");
        for hit in new {
            assert!(
                hit.starts_with(&format!("{planted}:{line}: ")),
                "{word:?}: {hit}"
            );
        }
        // The same word in an excepted file is left out.
        let excepted = copy.path().join(SCRUB_EXCEPTIONS[0]);
        let mut text = fs::read_to_string(&excepted).unwrap();
        text.push_str(word);
        fs::write(&excepted, text).unwrap();
        assert_eq!(scrub_scan(copy.path(), scan).len(), after.len(), "{word:?}");
    }
}

#[test]
fn scrub_line_checks_read_what_they_say() {
    const NONE: [(usize, &str); 0] = [];
    // REQ-8: each spelling is found; a word inside another word is not OMP.
    assert_eq!(req8_hits("ask the OMP host"), [(1, "omp")]);
    assert_eq!(req8_hits("a compact table"), NONE);
    assert_eq!(req8_hits("x\nCODEX_HOME"), [(2, "codex")]);
    assert_eq!(req8_hits("the MODE-AGENT workflow"), [(1, "mode-agent")]);
    // Slice C audit B2: the pull-request gate's job, status, merge, branch update and train.
    assert_eq!(
        req8_hits("re-run the Audit-Gate job, then post `moai/audit`"),
        [(1, "audit-gate"), (1, "moai/audit")]
    );
    assert_eq!(
        req8_hits("`gh pr update-branch`, then `gh pr merge --auto`"),
        [(1, "gh pr merge"), (1, "update-branch")]
    );
    assert_eq!(req8_hits("without a Train Number"), [(1, "train number")]);
    assert_eq!(req8_hits("the audit of a merge, on the train"), NONE);
    // REQ-8: AGENTS.md is named only as the older file.
    assert_eq!(
        req8_hits("read the project's AGENTS.md"),
        [(1, "AGENTS.md")]
    );
    // `older` is a word of its own: the `older` inside `folder` is no exception.
    assert_eq!(
        req8_hits("the state folder and the AGENTS.md section"),
        [(1, "AGENTS.md")]
    );
    assert_eq!(
        req8_hits("moves the older `AGENTS.md` and `AGENTS.local.md` into `CLAUDE.md`"),
        NONE
    );
    // REQ-9: tools as written, Grep and Glob as words, the shell-injection line, a skill's model
    // key, and TaskCreate only where the host offers it.
    assert_eq!(req9_hits("agents/x.md", "use the Grep tool"), [(1, "Grep")]);
    assert_eq!(req9_hits("agents/x.md", "a Globber, `grep -rn`"), NONE);
    assert_eq!(
        req9_hits("skills/moai/SKILL.md", "  !`git status`"),
        [(1, "shell-injection block")]
    );
    assert_eq!(
        req9_hits(
            "skills/moai/SKILL.md",
            "---\nname: moai\nmodel: opus\n---\nmodel: text\n"
        ),
        [(3, "model key")]
    );
    assert_eq!(req9_hits("agents/x.md", "---\nmodel: opus\n---\n"), NONE);
    assert_eq!(
        req9_hits("agents/x.md", "keep a TaskCreate list"),
        [(1, "TaskCreate")]
    );
    assert_eq!(
        req9_hits(
            "agents/x.md",
            "keep the task list current if the TaskCreate tool is offered"
        ),
        NONE
    );
}

#[test]
fn step_keys_and_sections_read_what_they_say() {
    let procedure =
        "1. **take** — a\n   - 2. **no** — nested\n2. **plan** — b\n3. **x**: no dash\n";
    assert_eq!(
        step_keys(procedure),
        [(1, "take".to_string()), (2, "plan".to_string())]
    );
    let text = "# T\n\n## Procedure\n\n1. **take** — a\n\n## Next\n\nz\n";
    assert_eq!(section(text, "Procedure"), "\n1. **take** — a\n");
}

// SPEC-20261123-audit-rule-text: one audit rule text. The audit contract writes the four tier
// lines once; the audit agent, the RUN workflow and the lander's brief carry them word for word.

/// How each of the four tier lines starts, in the order the contract writes them.
const TIER_LINE_STARTS: [&str; 4] = [
    "- docs-only (tier",
    "- test-only (tier",
    "- code (tier",
    "- high-risk (tier",
];

/// A shipped file of this checkout by repository path (the agent folder is outside the skill
/// package that `read` reads).
fn repo_text(rel: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The lines of `text` that start a tier line, in file order.
fn tier_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| TIER_LINE_STARTS.iter().any(|s| l.starts_with(s)))
        .map(str::to_string)
        .collect()
}

/// AC-1 (REQ-1 to REQ-4, REQ-11): the lines of the contract's "Audit tiers" section stand only
/// there. The AUDIT workflow no longer carries the lines: its "Base agents" section points to the
/// contract (SPEC-20261125-audit-text-facts REQ-2), and the brief to `moai-audit` quotes them
/// from there. RUN's "Check-run rules" carried a copy too; SPEC-20261125-run-sync-procedure-
/// receipt REQ-5 removed it: neither `run.md` nor `internal/check-rules` holds a tier line, and
/// the check rules say where the tier lines stand.
/// SPEC-20261125-base-agent-contract REQ-5 and REQ-14: the audit agent states the four tiers once,
/// as the rows of one table, so it holds none of the four bullet lines; the table is pinned line
/// by line in `refs_audit_agent_tier_table_is_exact` and its rows are read by their key words in
/// `refs_audit_tier_lines_keep_their_key_words`.
#[test]
fn refs_audit_tier_lines_match_in_every_text() {
    let contract = read(AUDIT_REF);
    let source = tier_lines(section(&contract, "Audit tiers"));
    assert_eq!(
        source.len(),
        4,
        "the contract's Audit tiers section holds four tier lines"
    );
    for (line, start) in source.iter().zip(TIER_LINE_STARTS) {
        assert!(line.starts_with(start), "{line:?} is out of order");
    }
    let run = read("workflows/run.md");
    let rules = read("references/internal/check-rules.md");
    let agent = repo_text("agents/audit.md");
    for (name, text) in [
        ("workflows/run.md", &run),
        ("internal/check-rules.md", &rules),
        ("agents/audit.md", &agent),
    ] {
        assert_eq!(
            tier_lines(text),
            Vec::<String>::new(),
            "{name} holds a tier line again; the lines stand in the audit contract (the audit agent holds them as a table)"
        );
    }
    assert!(
        rules.contains(
            "The tier line of a head and the floor list of paths stand only in the audit contract's section \"Audit tiers\"."
        ),
        "internal/check-rules.md does not say where the tier lines stand"
    );
    // The check reads what it says: a bullet tier line planted in a text is found.
    for line in &source {
        assert_eq!(
            tier_lines(&format!("{agent}\n{line}\n")),
            vec![line.clone()],
            "a planted tier line is not found"
        );
    }
}

/// AC-2 (REQ-5): the audit agent's front matter no longer sets `isolation: worktree`; the key is
/// required, so it says `none`. The implementation agent sets none either (C-493): it works in
/// the worktree its parent works in instead of making a second one that builds from nothing.
#[test]
fn refs_audit_agent_sets_no_isolation() {
    let front = |text: &str| {
        text.strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .map(|(front, _)| front.to_string())
            .expect("an agent file starts with front matter")
    };
    let audit = front(&repo_text("agents/audit.md"));
    assert!(
        !audit.lines().any(|l| l == "isolation: worktree"),
        "agents/audit.md still sets isolation: worktree"
    );
    assert!(
        audit.lines().any(|l| l == "isolation: none"),
        "agents/audit.md front matter lacks the required `isolation: none`"
    );
    let imp = front(&repo_text("agents/impl.md"));
    assert!(
        imp.lines().any(|l| l == "isolation: none"),
        "agents/impl.md front matter lacks the required `isolation: none`"
    );
    assert!(
        !imp.lines().any(|l| l == "isolation: worktree"),
        "agents/impl.md still sets isolation: worktree"
    );
}

/// AC-3 (REQ-6, REQ-12): the audit agent's first step reads the worktree its brief names in
/// `scope`, stops `blocked` when it is missing or its HEAD differs from `head`, and no longer
/// says that a separate worktree may start from the default branch.
#[test]
fn refs_audit_agent_reads_the_given_worktree() {
    let agent = repo_text("agents/audit.md");
    let steps = section(&agent, "Steps");
    let first = steps
        .lines()
        .find(|l| l.starts_with("1. "))
        .expect("the agent has a first step");
    for phrase in [
        "the audit worktree named in `scope`",
        "`git -C <worktree> rev-parse HEAD`",
        "equals `head`",
        "`RESULT audit blocked`",
        "without reading the parent's checkout",
    ] {
        assert!(
            first.contains(phrase),
            "the first step lacks {phrase:?}: {first}"
        );
    }
    assert!(
        !agent.contains("A separate worktree may start from the default branch"),
        "agents/audit.md still says a separate worktree starts from the default branch"
    );
}

/// AC-4 (REQ-7, REQ-8): the Auditor row names the tier lines in place of fresh-clone
/// reproduction and the full check set; the heavy-check paragraph states the slot rule of
/// `moai heavy-slot-acquire` in place of one full build per machine. The word list of the
/// scrub (`REQ8_WORDS`) keeps "fresh-clone reproduction" out of every shipped text.
///
/// Both moved into references with SPEC-20261125-run-sync-procedure-receipt: the Auditor row is
/// a row of `internal/check-rules` ("Who runs which check"), which names the head's tier line
/// ("what the tier line of the head says") where RUN said "the tier lines below", and the heavy
/// check paragraph is the slot list of `internal/build-slots` ("Slots", "Limits").
#[test]
fn refs_run_auditor_row_names_the_tiers() {
    let rules = read("references/internal/check-rules.md");
    let row = rules
        .lines()
        .find(|l| l.starts_with("| Auditor: the audited head changes code"))
        .expect("an Auditor row");
    for gone in ["fresh-clone reproduction", "the full check set"] {
        assert!(
            !row.contains(gone),
            "the Auditor row still holds {gone:?}: {row}"
        );
    }
    assert!(
        row.contains("what the tier line of the head says"),
        "the Auditor row does not name the head's tier line: {row}"
    );
    let slots = read("references/internal/build-slots.md");
    let heavy = slots
        .lines()
        .find(|l| l.starts_with("- At most as many heavy runs execute at a time"))
        .expect("the heavy-run bullet of the slot list");
    assert!(
        !slots.contains("at most one full build"),
        "the slot list keeps one build per machine"
    );
    assert!(
        heavy.contains(
            "At most as many heavy runs execute at a time as `moai heavy-slot-acquire` has slots"
        ),
        "the heavy-run bullet lacks the slot rule: {heavy}"
    );
    assert!(
        section(&slots, "Slots").contains("`limits.json`"),
        "the slot list does not say where the slot count comes from"
    );
    assert!(
        REQ8_WORDS.contains(&"fresh-clone reproduction"),
        "the scrub word list lacks \"fresh-clone reproduction\""
    );
}

/// AC-5 (REQ-9, REQ-10): the lander's brief names the receipt rule and the merged-tree rule.
#[test]
fn refs_audit_brief_names_receipt_and_merged_tree() {
    let audit = read("workflows/audit.md");
    let brief = section(&audit, "Base agents");
    for phrase in [
        "A ready note whose check result has a non-zero step is not ready",
        "Only the lander runs the merged tree, and only when the tip moved and the changed files overlap",
    ] {
        assert!(brief.contains(phrase), "the lander's brief lacks {phrase:?}");
    }
}

/// AC-7 (REQ-13): the AUDIT tier step separates what the tools judge from what is a rule for the
/// sessions. It no longer says that `moai card land` reads no verdict: it does read the recorded
/// verdict and refuses a head with no independent PASS (SPEC-20261125-audit-text-facts REQ-3).
#[test]
fn refs_audit_tier_step_names_tool_and_session_parts() {
    let audit = read("workflows/audit.md");
    let tier = audit
        .lines()
        .find(|l| l.contains("**Audit tier.**"))
        .expect("an Audit tier step");
    for phrase in [
        "What the tools judge: the floor of the changed paths (`tier_of`) and the tier a PASS note states (`moai bundle check`, `audit_tier_low`)",
        "Who audits each class is a rule for the sessions, which no tool checks",
        "`moai card land` itself checks that an independent PASS of the head is recorded",
    ] {
        assert!(tier.contains(phrase), "the tier step lacks {phrase:?}");
    }
}

// SPEC-20261123-audit-scope-worktree-text: the audit agent works in the audit worktree named in
// `scope`, and no text gives it a worktree of its own.

/// The first line of `text` that starts with `start`; the test fails naming the file otherwise.
fn line_starting<'a>(name: &str, text: &'a str, start: &str) -> &'a str {
    text.lines()
        .find(|l| l.starts_with(start))
        .unwrap_or_else(|| panic!("{name}: no line starts with {start:?}"))
}

/// The words `phrases` that `line` lacks.
fn lacking<'a>(line: &str, phrases: &[&'a str]) -> Vec<&'a str> {
    phrases
        .iter()
        .copied()
        .filter(|p| !line.contains(p))
        .collect()
}

/// AC-1 (REQ-1 to REQ-4): the cleanup rule of the audit agent, of the AUDIT workflow and of the
/// RUN workflow, the agent's verification line and its first step name the audit worktree in
/// `scope` (RUN: the worktree the agent works in) and never "own worktree".
#[test]
fn refs_audit_cleanup_names_the_scope_worktree() {
    let agent = repo_text("agents/audit.md");
    let audit = read("workflows/audit.md");
    let run = read("workflows/run.md");
    let lines = [
        (
            "agents/audit.md, Cleanup",
            line_starting("agents/audit.md", &agent, "- Cleanup:"),
            vec![
                "delete nothing in `target/`",
                "in the audit worktree named in `scope`",
                "stays there for the next check to reuse",
                "`worktree-gc` trims it after the card has landed or been given back",
            ],
        ),
        (
            "agents/audit.md, Verification",
            line_starting("agents/audit.md", &agent, "- Nothing in `target/`"),
            vec!["was deleted: the `Cleanup` section says `none`"],
        ),
        (
            "agents/audit.md, first step",
            line_starting("agents/audit.md", &agent, "1. Work only in"),
            vec![
                "the audit worktree named in `scope`",
                "run every command there",
                "from inside it or with `git -C <worktree>`",
            ],
        ),
        (
            "workflows/audit.md, Cleanup",
            line_starting("workflows/audit.md", &audit, "- Cleanup:"),
            vec![
                "in the audit worktree named in `scope`",
                "deletes nothing in `target/`",
                "`worktree-gc` trims it after the card has landed or been given back",
            ],
        ),
        (
            "workflows/run.md, Cleanup",
            line_starting("workflows/run.md", &run, "- Cleanup:"),
            vec![
                "in the worktree it works in",
                "deletes nothing in `target/`",
                "`worktree-gc` trims it after the card has landed or been given back",
            ],
        ),
    ];
    for (name, line, phrases) in lines {
        assert!(!line.contains("own worktree"), "{name}: {line}");
        let missing = lacking(line, &phrases);
        assert!(missing.is_empty(), "{name} lacks {missing:?}: {line}");
    }
}

/// AC-2 (REQ-3): the AUDIT `Isolation:` line says the agent sets none, reads the audit worktree in
/// `scope`, runs every command inside it, ends `blocked` on a missing worktree or another HEAD,
/// and that the implementation agent works in the lane's worktree.
#[test]
fn refs_audit_isolation_line_is_pinned() {
    let audit = read("workflows/audit.md");
    let line = line_starting("workflows/audit.md", &audit, "- Isolation:");
    let phrases = [
        "the audit agent sets none of its own",
        "It reads the audit worktree in `scope`",
        "runs every command inside it",
        "its shell starts in the lander's folder",
        "ends `blocked` when that worktree is missing or its HEAD is not `head`",
        "The implementation agent works in the lane's worktree (RUN workflow)",
    ];
    let missing = lacking(line, &phrases);
    assert!(missing.is_empty(), "the Isolation line lacks {missing:?}");
}

/// AC-3 (REQ-5): the update step and the `.worktreeinclude` module comment no longer say
/// `moai-audit` runs in a worktree Claude Code makes; they say the lander makes the audit worktree
/// with plain git.
#[test]
fn refs_no_text_says_the_audit_agent_has_an_isolated_worktree() {
    let update = read("workflows/update.md");
    let module = repo_text("src/worktree_include.rs");
    for (name, text) in [
        ("workflows/update.md", update.as_str()),
        ("src/worktree_include.rs", module.as_str()),
    ] {
        assert!(
            !text.contains("`moai-impl` and `moai-audit`"),
            "{name} still puts moai-audit beside moai-impl"
        );
        assert!(
            text.contains("plain git"),
            "{name} does not say the audit worktree is made with plain git"
        );
    }
}

/// What is wrong with the four tier lines of `text`: a line missing a key word. The key words are
/// what each class means; the four texts being equal does not protect them when all four change.
/// `lead` is how a tier line starts: `- ` for the contract's and RUN's bullets, `| ` for a row of
/// the audit agent's table (SPEC-20261125-base-agent-contract REQ-5).
fn tier_key_word_problems(text: &str, lead: &str) -> Vec<String> {
    const KEY_WORDS: [(&str, &[&str]); 4] = [
        (
            "- docs-only (tier",
            &["only documents or SPEC text change", "nothing is built"],
        ),
        (
            "- test-only (tier",
            &[
                "tier 0, tier 1 when a tool changes",
                "only tests or test tools change",
                "the auditor gives it a light audit",
                "reads the change and the lane's check result and runs nothing",
            ],
        ),
        (
            "- code (tier",
            &[
                "product code or skill text changes",
                "a session that wrote none of it gives a light audit",
                "cites the lane's check result instead of running the head again",
                "runs no mutant",
            ],
        ),
        (
            "- high-risk (tier",
            &[
                "a changed path starts with a prefix of the floor list",
                "a session that wrote none of it gives the full audit",
                "the code steps plus the boundary, security and data-loss checks",
                "the lane's guard-mutant lines read",
                "at most two named test modules run",
            ],
        ),
    ];
    let mut problems = Vec::new();
    for (start, words) in KEY_WORDS {
        let start = start.replacen("- ", lead, 1);
        let start = start.as_str();
        match text.lines().find(|l| l.starts_with(start)) {
            None => problems.push(format!("no line starts with {start:?}")),
            Some(line) => {
                for word in lacking(line, words) {
                    problems.push(format!("{start:?} lacks {word:?}"));
                }
            }
        }
    }
    problems
}

/// The tier table of `agents/audit.md`, exactly: the header, the separator and the four rows
/// (SPEC-20261125-base-agent-contract REQ-5). The key words above are found by "contains", so a
/// clause that reverses a rule and is added to a row (the author may audit when no other session
/// is free) would pass them; the table is pinned line by line instead.
const AGENT_TIER_TABLE: [&str; 6] = [
    "| Tier | Changed paths | Runs | Cites | Who audits, and what the verdict then needs |",
    "| --- | --- | --- | --- | --- |",
    "| docs-only (tier 0) | only documents or SPEC text change | nothing is built | no receipt | the auditor records a PASS without a check result |",
    "| test-only (tier 0, tier 1 when a tool changes) | only tests or test tools change | nothing | the lane's receipt | the auditor gives it a light audit: it reads the change and the lane's check result and runs nothing |",
    "| code (tier 1) | product code or skill text changes | runs no mutant | cites the lane's check result instead of running the head again | a session that wrote none of it gives a light audit |",
    "| high-risk (tier 2) | a changed path starts with a prefix of the floor list | the code steps plus the boundary, security and data-loss checks of this contract, and at most two named test modules run | the lane's guard-mutant lines read | a session that wrote none of it gives the full audit |",
];

/// What is wrong with the audit agent's tier table: a line that is not exactly the pinned one, or
/// a row after the table.
fn agent_tier_table_problems(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(first) = lines.iter().position(|l| l.starts_with("| Tier |")) else {
        return vec!["no table starts with the header".to_string()];
    };
    let mut problems = Vec::new();
    for (k, want) in AGENT_TIER_TABLE.iter().enumerate() {
        if lines.get(first + k) != Some(want) {
            problems.push(format!(
                "table line {k} is not exactly {want:?}: {:?}",
                lines.get(first + k)
            ));
        }
    }
    if lines
        .get(first + AGENT_TIER_TABLE.len())
        .is_some_and(|l| l.starts_with('|'))
    {
        problems.push("a row follows the table".to_string());
    }
    problems
}

/// The audit agent's tier table is exactly the pinned one, and a clause added to the end of any
/// row, a changed word, a missing row and an extra row are each found (guard mutants: the first
/// is the one the audit planted, "or the author when no other session is free").
#[test]
fn refs_audit_agent_tier_table_is_exact() {
    let agent = repo_text("agents/audit.md");
    let problems = agent_tier_table_problems(&agent);
    assert!(problems.is_empty(), "agents/audit.md: {problems:#?}");
    const CLAUSE: &str = ", or the author when no other session is free";
    for want in &AGENT_TIER_TABLE[2..] {
        let longer = format!("{}{CLAUSE} |", want.trim_end_matches(" |"));
        let mutants = [
            ("a clause added", agent.replacen(want, &longer, 1)),
            (
                "a word changed",
                agent.replacen(want, &want.replacen("audit", "check", 1), 1),
            ),
            ("a row missing", agent.replacen(&format!("{want}\n"), "", 1)),
        ];
        for (name, mutant) in mutants {
            assert!(
                mutant != agent,
                "{name}: the mutant did not change the text"
            );
            assert!(
                !agent_tier_table_problems(&mutant).is_empty(),
                "{name}: the table passes for {want}"
            );
        }
    }
    let extra = agent.replacen(
        AGENT_TIER_TABLE[5],
        &format!(
            "{}\n| extra (tier 9) | a | b | c | d |",
            AGENT_TIER_TABLE[5]
        ),
        1,
    );
    assert!(extra != agent, "the extra row did not change the text");
    assert!(
        !agent_tier_table_problems(&extra).is_empty(),
        "a row added after the table passes"
    );
}

/// AC-4 (REQ-6): each tier line keeps its key words in the contract and in the two copies; a key
/// word removed from the high-risk line is found. The docs-only line's key words leave out the
/// old "the lander reads the change and lands it" (false: `moai card land` needs a recorded PASS
/// for every head, SPEC-20261125-audit-text-facts D-1), which the copies may still carry. The
/// AUDIT workflow's "Base agents" section points to the contract instead of carrying the lines.
/// RUN's copy is gone (SPEC-20261125-run-sync-procedure-receipt REQ-5); that no tier line is
/// left in `run.md` or `internal/check-rules` is pinned by `refs_audit_tier_lines_match_in_every_text`.
#[test]
fn refs_audit_tier_lines_keep_their_key_words() {
    let contract = read(AUDIT_REF);
    let agent = repo_text("agents/audit.md");
    // The audit agent states the tiers as the rows of one table (`| `), the contract as bullets.
    for (name, text, lead) in [
        (
            "references/audit.md",
            section(&contract, "Audit tiers"),
            "- ",
        ),
        ("agents/audit.md", agent.as_str(), "| "),
    ] {
        let problems = tier_key_word_problems(text, lead);
        assert!(problems.is_empty(), "{name}: {problems:#?}");
        // The mutant drops the word from the tier line itself: another line of the text may
        // hold the same words (the Auditor row of RUN does).
        for (class, word) in [
            ("high-risk (tier", "data-loss"),
            ("high-risk (tier", "wrote none of it gives the full audit"),
            ("code (tier", "runs no mutant"),
            ("high-risk (tier", "at most two named test modules run"),
        ] {
            let start = format!("{lead}{class}");
            let mutant = text
                .lines()
                .map(|l| {
                    if l.starts_with(&start) {
                        l.replacen(word, "", 1)
                    } else {
                        l.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                !tier_key_word_problems(&mutant, lead).is_empty(),
                "{name}: dropping {word:?} from {start:?} passes"
            );
        }
    }
}

/// SPEC-20261123-land-repo-scans AC-10 (REQ-12): the flow reference tells the session that briefs
/// an audit which scan tests to run, where, and how the receipt names them, in one bullet, and
/// stays inside its byte budget.
#[test]
fn land_scans_the_flow_names_repo_scans_the_merge_tree_and_the_receipt_step() {
    let flow = read(FLOW_REF);
    let bullet = flow
        .lines()
        .find(|l| l.contains("moai repo-scans"))
        .unwrap_or_else(|| panic!("{FLOW_REF} names no `moai repo-scans`"));
    for part in [
        "audit brief",
        "--refs <tip> <head>",
        "merge tree",
        "`scan:<id>`",
        "check-result step",
        "moai card land",
    ] {
        assert!(
            bullet.to_lowercase().contains(&part.to_lowercase()),
            "the repo-scans bullet lacks {part:?}: {bullet}"
        );
    }
    assert!(
        flow.len() <= FLOW_REF_LIMIT,
        "{FLOW_REF} is {} bytes, over {FLOW_REF_LIMIT}",
        flow.len()
    );
}

/// What the repo-scans bullet of the flow reference lacks of its cargo-only reading: only the
/// `cargo` checks of the picked scans run, and a Python line is left out, as the landing command
/// itself reads the table (SPEC-20261123-land-repo-scans D-7).
fn repo_scans_cargo_only_problems(flow: &str) -> Vec<String> {
    let Some(bullet) = flow.lines().find(|l| l.contains("moai repo-scans")) else {
        return vec![format!("{FLOW_REF} names no `moai repo-scans`")];
    };
    // One phrase, read whole from the word before it to the word after it, so that `never run
    // only` and `not leaving out` (every word kept, the meaning reversed) are not the sentence.
    [
        "picks; run only their `cargo` checks on the merge tree, leaving out a Python line, and record each",
    ]
    .iter()
    .filter(|part| !bullet.contains(**part))
    .map(|part| format!("the repo-scans bullet lacks {part:?}: {bullet}"))
    .collect()
}

/// SPEC-20261123-doc-sentence-pins AC-2 (REQ-3): the repo-scans bullet tells the session that
/// briefs an audit to run only the `cargo` checks of the picked scans and to leave out a Python
/// line, and the flow reference stays inside its byte budget.
#[test]
fn land_scans_the_flow_runs_cargo_checks_only() {
    let flow = read(FLOW_REF);
    let problems = repo_scans_cargo_only_problems(&flow);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        flow.len() <= FLOW_REF_LIMIT,
        "{FLOW_REF} is {} bytes, over {FLOW_REF_LIMIT}",
        flow.len()
    );
}

/// SPEC-20261123-doc-sentence-pins AC-2 (REQ-4): the bullet without the cargo-only words, without
/// the Python line, or without the bullet is a problem; each mutant really changes the text.
#[test]
fn land_scans_the_flow_cargo_only_mutants_are_caught() {
    let flow = read(FLOW_REF);
    let bullet = flow
        .lines()
        .find(|l| l.contains("moai repo-scans"))
        .unwrap_or_else(|| panic!("{FLOW_REF} names no `moai repo-scans`"))
        .to_string();
    let without = |word: &str| bullet.replace(word, "");
    let mutants = [
        (
            "cargo words removed",
            flow.replace(&bullet, &without("only their `cargo` checks")),
        ),
        (
            "python line removed",
            flow.replace(&bullet, &without("Python line")),
        ),
        ("bullet removed", flow.replace(&bullet, "")),
        (
            "run-only negated with its words kept",
            flow.replace(
                &bullet,
                &bullet.replace("picks; run only", "picks; never run only"),
            ),
        ),
        (
            "Python line kept with its words kept",
            flow.replace(
                &bullet,
                &bullet.replace("leaving out a Python line", "not leaving out a Python line"),
            ),
        ),
        (
            "meaning reversed",
            flow.replace(
                &bullet,
                &bullet
                    .replace(
                        "run only their `cargo` checks",
                        "run all their checks, not only their `cargo` checks",
                    )
                    .replace("leaving out a Python line", "including a Python line"),
            ),
        ),
    ];
    for (name, mutant) in mutants {
        assert!(mutant != flow, "{name}: the mutant did not change the text");
        assert!(
            !repo_scans_cargo_only_problems(&mutant).is_empty(),
            "{name}: the pin passes without the sentence"
        );
    }
}

/// AC-5 (REQ-7): the texts that carry the tier lines without the list say where the floor list is.
/// The AUDIT workflow carries no tier line any more, so it points to the contract's section
/// "Audit tiers" in its tier step instead (SPEC-20261125-audit-text-facts REQ-2). RUN's copy of
/// the tier lines left with SPEC-20261125-run-sync-procedure-receipt REQ-5; `internal/check-rules`
/// says the tier line and the floor list stand only in that section.
#[test]
fn refs_audit_floor_list_is_pointed_to() {
    let rules = read("references/internal/check-rules.md");
    let audit = read("workflows/audit.md");
    let agent = repo_text("agents/audit.md");
    let pointer =
        "the floor list of paths stand only in the audit contract's section \"Audit tiers\"";
    assert!(
        rules.contains(pointer),
        "internal/check-rules.md lacks the floor-list pointer"
    );
    assert!(
        audit
            .contains("the tier 2 prefixes the audit contract lists (its section \"Audit tiers\")"),
        "workflows/audit.md lacks the floor-list pointer"
    );
    assert!(
        agent.contains("The floor list of paths is in the contract's section \"Audit tiers\""),
        "agents/audit.md lacks the floor-list pointer"
    );
}

// SPEC-20261123-self-check-rust-only: two items of the self-check list say that tests are Rust
// only and that only the cargo checks of the repo-scans list are run, and the audit-brief bullet
// of the flow reference names the scan tests and records each as a step of the PASS receipt. Each
// sentence is pinned whole, and a text that keeps its words and reverses its meaning fails.

const SELF_CHECK: &str = "references/internal/self-check.md";

/// The byte size of the flow reference on the tip that carries the pointer to the message table
/// (SPEC-20261125-agent-team-session-names REQ-23: 8041 bytes before the pointer line, and
/// `FLOW_REF_LIMIT` stays the budget); the restored meanings fit inside it. Raised to 8153 by
/// SPEC-20261127-guard-repoint-followups, which added the `guard-repoint` bullet to "Landing" and
/// trimmed other lines to keep `FLOW_REF_LIMIT`. Raised to 8191 by SPEC-20261210-land-delta,
/// which reworded the wide-set bullet to the decision 197 rule and trimmed the line to keep
/// `FLOW_REF_LIMIT`.
const FLOW_REF_TIP_BYTES: usize = 8191;

/// The first line of `text` that holds `marker`, a list item found by its first words so that a
/// renumbered list does not break the pin.
fn item_holding<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    text.lines().find(|l| l.contains(marker))
}

/// What item 3 of the self-check list (`Receipt:`; the item was `Whole binaries:` until
/// SPEC-20261125-run-sync-procedure-receipt made the receipt of RUN step 7 the set before READY)
/// gets wrong: it must say that the set before READY is that receipt and no other, that tests are
/// Rust only, and name no Python test.
fn self_check_tests_item_problems(text: &str) -> Vec<String> {
    let Some(item) = item_holding(text, "Check result:") else {
        return vec![format!("{SELF_CHECK} has no `Check result:` item")];
    };
    let lower = item.to_lowercase();
    let mut problems: Vec<String> = ["python", "unittest"]
        .iter()
        .filter(|word| lower.contains(**word))
        .map(|word| format!("item 3 names {word:?}: {item}"))
        .collect();
    // The sentence is read whole, from `The set before READY` to the end of the item, so a word
    // changed or added anywhere in it, or after it, is not the sentence (revision 3).
    // The sentence before it ends with `. `, so a word put in front of the first word fails too.
    if !item.ends_with(&format!(". {SELF_CHECK_ITEM3_TAIL}")) {
        problems.push(format!(
            "item 3 does not end with {SELF_CHECK_ITEM3_TAIL:?}: {item}"
        ));
    }
    problems
}

/// Item 3 of the self-check list from `The set before READY` to the end of its line. The
/// whole-binaries run and the table checks that the older sentence listed are retired
/// (SPEC-20261125-run-sync-procedure-receipt D-5): the receipt of RUN step 7 is the set.
const SELF_CHECK_ITEM3_TAIL: &str = "The set before READY is that check result and no other. Tests are Rust only. Write each command with its exit code in the READY note, and read every failing CI leg before you repair it.";

/// Item 5 of the self-check list from its repo-scans command to the end of its line. The word
/// Python left the item with the same SPEC; the flow reference's audit-brief bullet keeps its own.
const SELF_CHECK_ITEM5_TAIL: &str = "`moai repo-scans --refs <tip> HEAD` lists the repo-wide scans the change set needs; run only their `cargo` checks, as `moai card land` asks for cargo checks only.";

/// The audit-brief bullet of the flow reference, the whole line.
const FLOW_AUDIT_BRIEF_BULLET: &str = "- Audit brief: name the scan tests `moai repo-scans --refs <tip> <head>` picks; run only their `cargo` checks on the merge tree, leaving out a Python line, and record each as a check-result step `scan:<id>` of the PASS for `moai card land`.";

/// What item 5 (`Files tests read:`) gets wrong: the repo-scans command must be named and its
/// list read as cargo checks only. The item is read whole from its command to the end of its
/// line, so that `never run only …` and a word after it are not the sentence.
fn self_check_repo_scans_item_problems(text: &str) -> Vec<String> {
    let Some(item) = item_holding(text, "Files tests read:") else {
        return vec![format!("{SELF_CHECK} has no `Files tests read:` item")];
    };
    // Read whole from the command to the end of the item (revision 3), not as two phrases.
    // The clause before it ends with `; `, so a word put in front of the command fails too.
    if item.ends_with(&format!("; {SELF_CHECK_ITEM5_TAIL}")) {
        Vec::new()
    } else {
        vec![format!(
            "item 5 does not end with {SELF_CHECK_ITEM5_TAIL:?}: {item}"
        )]
    }
}

/// SPEC-20261123-self-check-rust-only AC-1 (REQ-1): the tests item of the self-check list says
/// that tests are Rust only and names no Python test.
#[test]
fn self_check_tests_item_names_no_python_test() {
    let problems = self_check_tests_item_problems(&read(SELF_CHECK));
    assert!(problems.is_empty(), "{problems:?}");
}

/// SPEC-20261123-self-check-rust-only AC-2 (REQ-2): the files item runs only the cargo checks of
/// the repo-scans list and leaves out its Python lines.
#[test]
fn self_check_repo_scans_item_runs_cargo_checks_only() {
    let problems = self_check_repo_scans_item_problems(&read(SELF_CHECK));
    assert!(problems.is_empty(), "{problems:?}");
}

/// SPEC-20261123-self-check-rust-only AC-3 (REQ-3): each item with its words kept and its
/// meaning reversed, or with the sentence removed, is a problem; each mutant really changes the
/// text.
#[test]
fn self_check_pins_reject_reversed_sentences() {
    let text = read(SELF_CHECK);
    let item3 = item_holding(&text, "Check result:")
        .unwrap_or_else(|| panic!("{SELF_CHECK} has no `Receipt:` item"))
        .to_string();
    let item5 = item_holding(&text, "Files tests read:")
        .unwrap_or_else(|| panic!("{SELF_CHECK} has no `Files tests read:` item"))
        .to_string();
    let item3_mutants = [
        (
            "Rust-only sentence reversed",
            item3.replace("Tests are Rust only", "Tests are not Rust only"),
        ),
        (
            "Rust-only sentence removed",
            item3.replace("Tests are Rust only", ""),
        ),
        (
            "Python tests asked for again",
            format!("{item3} Also run the Python tests of the area."),
        ),
        (
            "receipt sentence removed",
            item3.replace(
                "The set before READY is that check result and no other.",
                "",
            ),
        ),
        (
            "receipt widened with its words kept",
            item3.replace(
                "that check result and no other",
                "that check result and others",
            ),
        ),
        (
            "Rust-only sentence disowned with its words kept",
            item3.replace(
                "and no other. Tests are Rust only.",
                "and no other. Never assume Tests are Rust only.",
            ),
        ),
    ];
    for (name, mutant) in item3_mutants {
        assert!(mutant != item3, "{name}: the mutant did not change item 3");
        assert!(
            !self_check_tests_item_problems(&text.replace(&item3, &mutant)).is_empty(),
            "{name}: the pin passes without the sentence"
        );
    }
    let item5_mutants = [
        (
            "meaning reversed",
            item5.replace(
                "run only their `cargo` checks",
                "run all their checks, not only their `cargo` checks",
            ),
        ),
        (
            "landing command disowned",
            item5.replace("as `moai card land` asks", "as `moai card land` never asks"),
        ),
        (
            "sentence negated",
            item5.replace("needs; run only", "needs; never run only"),
        ),
        (
            "clause removed",
            item5.replace("run only their `cargo` checks, ", ""),
        ),
    ];
    for (name, mutant) in item5_mutants {
        assert!(mutant != item5, "{name}: the mutant did not change item 5");
        assert!(
            !self_check_repo_scans_item_problems(&text.replace(&item5, &mutant)).is_empty(),
            "{name}: the pin passes without the sentence"
        );
    }
}

/// What the audit-brief bullet of the flow reference lacks of its restored meanings, beside the
/// cargo-only reading: the brief names the scan tests the command picks, and each is recorded as a
/// check-result step of the PASS. The whole line is read, so `never name`, `never record` and a word
/// after the phrases are not the sentence.
fn flow_scan_receipt_problems(flow: &str) -> Vec<String> {
    let mut problems = repo_scans_cargo_only_problems(flow);
    let Some(bullet) = flow.lines().find(|l| l.contains("moai repo-scans")) else {
        return problems;
    };
    // The bullet is read whole, the line from its dash to its full stop (revision 3).
    if bullet != FLOW_AUDIT_BRIEF_BULLET {
        problems.push(format!(
            "the audit-brief bullet is not {FLOW_AUDIT_BRIEF_BULLET:?}: {bullet}"
        ));
    }
    problems
}

/// SPEC-20261123-self-check-rust-only AC-6 (REQ-5, REQ-6): the audit-brief bullet names the scan
/// tests and records each as a check-result step of the PASS, and the flow reference stays at the size
/// the integration tip has.
#[test]
fn land_scans_the_flow_names_the_scan_tests_and_the_pass_receipt_step() {
    let flow = read(FLOW_REF);
    let problems = flow_scan_receipt_problems(&flow);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        flow.len() <= FLOW_REF_TIP_BYTES,
        "{FLOW_REF} is {} bytes, over {FLOW_REF_TIP_BYTES}",
        flow.len()
    );
}

/// SPEC-20261127-guard-repoint-followups AC-7 (REQ-7): the "Landing" section tells when to run
/// `moai card guard-repoint` (the `guard_record_stale` answer field of a landing, which RC1 only
/// reports), how (the preview, then `--apply` with `--plan-digest` and `--permission-reference`,
/// `--revert`), who applies it, and that the old branch is unguarded afterwards; the section is
/// found by its heading so a paragraph put elsewhere does not count.
#[test]
fn guard_repoint_is_told_in_the_landing_section() {
    let flow = read(FLOW_REF);
    let landing = flow
        .split("\n## ")
        .find(|part| part.starts_with("Landing\n"))
        .unwrap_or_else(|| panic!("{FLOW_REF} has no `## Landing` section"));
    for phrase in [
        "moai card guard-repoint",
        "guard_record_stale",
        "--apply",
        "--plan-digest",
        "--permission-reference",
        "--revert",
        "the leader",
        "unguarded",
    ] {
        assert!(
            landing.contains(phrase),
            "the Landing section of {FLOW_REF} lacks {phrase:?}"
        );
    }
    assert!(
        flow.len() <= FLOW_REF_LIMIT,
        "{FLOW_REF} is {} bytes, over {FLOW_REF_LIMIT}",
        flow.len()
    );
}

/// SPEC-20261123-self-check-rust-only AC-7 (REQ-7): the bullet without a restored meaning, with
/// its words kept and one meaning reversed, or with the cargo-only reading reversed, is a
/// problem; each mutant really changes the text.
#[test]
fn land_scans_the_flow_scan_receipt_mutants_are_caught() {
    let flow = read(FLOW_REF);
    let bullet = flow
        .lines()
        .find(|l| l.contains("moai repo-scans"))
        .unwrap_or_else(|| panic!("{FLOW_REF} names no `moai repo-scans`"))
        .to_string();
    let mutants = [
        (
            "scan tests not named",
            bullet.replace("name the scan tests ", ""),
        ),
        (
            "naming reversed",
            bullet.replace("name the scan tests", "never name the scan tests"),
        ),
        (
            "recording reversed",
            bullet.replace("and record each", "and never record each"),
        ),
        (
            "receipt step moved off the PASS",
            bullet.replace("of the PASS", "of a failed run"),
        ),
        (
            "cargo-only reading reversed",
            bullet
                .replace(
                    "run only their `cargo` checks",
                    "run all their checks, not only their `cargo` checks",
                )
                .replace("leaving out a Python line", "including a Python line"),
        ),
    ];
    for (name, mutant) in mutants {
        let text = flow.replace(&bullet, &mutant);
        assert!(text != flow, "{name}: the mutant did not change the text");
        assert!(
            !flow_scan_receipt_problems(&text).is_empty(),
            "{name}: the pin passes without the sentence"
        );
    }
}

// SPEC-20261123-self-check-rust-only revision 3: the three pins read their sentence whole to the
// end of its line, so a word changed or added outside the pinned phrase fails them, and a sweep
// shows that no single word of a pinned sentence is left unread.

/// One pinned sentence: the text that holds it, the part of it a pin must read, and the pin.
struct Pinned {
    name: &'static str,
    text: String,
    region: String,
    problems: fn(&str) -> Vec<String>,
}

/// The three pinned sentences as they stand in the shipped texts: item 3 of the self-check list
/// from `The set before READY` to the end of its line, item 5 from its repo-scans command to the
/// end of its line, and the whole audit-brief bullet of the flow reference.
fn pinned_sentences() -> Vec<Pinned> {
    let self_check = read(SELF_CHECK);
    let flow = read(FLOW_REF);
    let tail = |item: &str, from: &str| {
        let at = item
            .find(from)
            .unwrap_or_else(|| panic!("{from:?} is not in {item:?}"));
        item[at..].to_string()
    };
    let item3 = item_holding(&self_check, "Check result:").expect("item 3");
    let item5 = item_holding(&self_check, "Files tests read:").expect("item 5");
    let bullet = flow
        .lines()
        .find(|l| l.contains("moai repo-scans"))
        .expect("the audit-brief bullet");
    vec![
        Pinned {
            name: "item 3",
            region: tail(item3, "The set before READY"),
            text: self_check.clone(),
            problems: self_check_tests_item_problems,
        },
        Pinned {
            name: "item 5",
            region: tail(item5, "`moai repo-scans --refs <tip> HEAD`"),
            text: self_check,
            problems: self_check_repo_scans_item_problems,
        },
        Pinned {
            name: "audit-brief bullet",
            region: bullet.to_string(),
            text: flow.clone(),
            problems: flow_scan_receipt_problems,
        },
    ]
}

/// SPEC-20261123-self-check-rust-only AC-9 (REQ-8): a word changed or added where the pin used to
/// stop reading (after the phrase, or in a word the phrase did not hold) is a problem; each mutant
/// really changes the text.
#[test]
fn pinned_sentences_are_read_to_their_end() {
    let pinned = pinned_sentences();
    let by = |name: &str| pinned.iter().find(|p| p.name == name).expect(name);
    let mutants: Vec<(&str, &str, String)> = vec![
        (
            "item 3",
            "a word after the receipt sentence",
            by("item 3").region.replace(
                "that check result and no other.",
                "that check result left out and no other.",
            ),
        ),
        (
            "item 3",
            "the receipt turned into another one",
            by("item 3")
                .region
                .replace("is that check result", "is another check result"),
        ),
        (
            "item 3",
            "the receipt sentence turned into a never",
            by("item 3")
                .region
                .replace("is that check result", "is never that check result"),
        ),
        (
            "item 3",
            "a sentence added at the end of the item",
            format!("{} Never mind the rest.", by("item 3").region),
        ),
        (
            "item 5",
            "a clause added at the end of the item",
            format!("{} Run the rest by hand.", by("item 5").region),
        ),
        (
            "item 5",
            "the cargo-only ending widened",
            by("item 5")
                .region
                .replace("for cargo checks only", "for cargo checks and more"),
        ),
        (
            "audit-brief bullet",
            "the PASS receipt turned into a never",
            by("audit-brief bullet").region.replace(
                "of the PASS for `moai card land`",
                "of the PASS, never for `moai card land`",
            ),
        ),
        (
            "audit-brief bullet",
            "the merge tree turned into an unmerged one",
            by("audit-brief bullet")
                .region
                .replace("on the merge tree", "on the unmerged tree"),
        ),
    ];
    for (which, what, mutant) in mutants {
        let p = by(which);
        assert!(
            mutant != p.region,
            "{which} / {what}: the mutant did not change the text"
        );
        let text = p.text.replace(&p.region, &mutant);
        assert!(
            !(p.problems)(&text).is_empty(),
            "{which} / {what}: the pin passes without the sentence"
        );
    }
}

/// SPEC-20261123-self-check-rust-only AC-10 (REQ-9): a pinned sentence with any one word deleted,
/// or with `not` put before any one word, is a problem; each mutant really changes the text.
#[test]
fn every_word_of_a_pinned_sentence_is_read() {
    for p in pinned_sentences() {
        assert!(
            (p.problems)(&p.text).is_empty(),
            "{}: the shipped text is already a problem",
            p.name
        );
        let words: Vec<&str> = p.region.split(' ').collect();
        assert!(words.len() > 15, "{}: only {} words", p.name, words.len());
        for (i, word) in words.iter().enumerate() {
            let without = [&words[..i], &words[i + 1..]].concat().join(" ");
            let mut negated = words.clone();
            let marked = format!("not {word}");
            negated[i] = &marked;
            for (how, mutant) in [("deleted", without), ("negated", negated.join(" "))] {
                assert!(
                    mutant != p.region,
                    "{} / word {i} {word:?} {how}: the mutant did not change the text",
                    p.name
                );
                let text = p.text.replace(&p.region, &mutant);
                assert!(
                    !(p.problems)(&text).is_empty(),
                    "{} / word {i} {word:?} {how}: the pin passes without the word",
                    p.name
                );
            }
        }
    }
}

/// SPEC-20261124-worktree-entry-no-prompt REQ-1 to REQ-6: the one paragraph of `agent.md` that
/// says how a lane makes the worktree of a card. Each sentence is compared whole, so a mutant
/// that drops one word of one sentence fails the test that holds it.
const WORKTREE_ENTRY_SENTENCES: [&str; 5] = [
    "Make a card's worktree from outside every card worktree, with an absolute path, in this order.",
    "If you entered a worktree with `EnterWorktree`, leave it with `ExitWorktree(keep)` first, because the host refuses a `git worktree add` into the shared checkout from inside it.",
    "Read the primary checkout's path from the first entry of `git worktree list --porcelain`, then run `git worktree add -b <branch> <primary checkout>/.claude/worktrees/<name> <integration branch>`; never give it a relative path, which git resolves against the folder you stand in and so nests the new worktree inside another one.",
    "Read `git worktree list --porcelain` again and call `EnterWorktree` with that same absolute `path` only when the path is listed and its folder exists; the host asks the person about a path that does not exist, so an unlisted path is fixed at its creation and never entered.",
    "Never make a card worktree with `EnterWorktree` and a `name`: it branches from the remote default branch, not from the integration branch.",
];

/// The paragraph of `agent.md` that holds the first sentence of `WORKTREE_ENTRY_SENTENCES`.
fn worktree_entry_paragraph(work: &str) -> &str {
    work.split("\n\n")
        .find(|p| p.contains(WORKTREE_ENTRY_SENTENCES[0]))
        .expect("agent.md has the card worktree paragraph")
}

/// Positions of `sentences` in `paragraph`, each of which must be present.
fn positions_in(paragraph: &str, sentences: &[&str]) -> Vec<usize> {
    sentences
        .iter()
        .map(|s| {
            paragraph
                .find(s)
                .unwrap_or_else(|| panic!("the card worktree paragraph lacks {s:?}"))
        })
        .collect()
}

/// AC-1 (REQ-1, REQ-2): the paragraph opens the method, gives the create command with an
/// absolute path under the primary checkout and bans a relative path; it stands after the exit
/// paragraph and before the closing paragraph about lane commands.
#[test]
fn worktree_entry_work_creates_by_absolute_path() {
    let work = read("workflows/agent.md");
    let paragraph = worktree_entry_paragraph(&work);
    let at = positions_in(
        paragraph,
        &[WORKTREE_ENTRY_SENTENCES[0], WORKTREE_ENTRY_SENTENCES[2]],
    );
    assert!(
        at[0] < at[1],
        "the opening sentence follows the create sentence: {at:?}"
    );
    let exit = work
        .find(WORK_EXIT_SENTENCES[4])
        .expect("agent.md has the closing sentence of the exit paragraph");
    let entry = work.find(WORKTREE_ENTRY_SENTENCES[0]).unwrap();
    let tail = work
        .find("\nWhere the project offers lane commands")
        .expect("agent.md has the lane commands paragraph");
    assert!(
        exit < entry && entry < tail,
        "the card worktree paragraph is out of place: {exit} {entry} {tail}"
    );
}

/// AC-2 (REQ-3, REQ-4): the read-back of the worktree list comes after the create command and
/// before the entry, and an unlisted path is never entered, with the reason.
#[test]
fn worktree_entry_work_reads_back_before_entering() {
    let work = read("workflows/agent.md");
    let paragraph = worktree_entry_paragraph(&work);
    let at = positions_in(
        paragraph,
        &[WORKTREE_ENTRY_SENTENCES[2], WORKTREE_ENTRY_SENTENCES[3]],
    );
    assert!(
        at[0] < at[1],
        "the read-back precedes the create command: {at:?}"
    );
}

/// AC-3 (REQ-5, REQ-6): the ban on `EnterWorktree` with a `name`, with its reason, ends the
/// paragraph, and leaving the entered worktree comes before the create command.
#[test]
fn worktree_entry_work_bans_name_and_exits_first() {
    let work = read("workflows/agent.md");
    let paragraph = worktree_entry_paragraph(&work);
    let at = positions_in(paragraph, &WORKTREE_ENTRY_SENTENCES);
    assert!(
        at.windows(2).all(|w| w[0] < w[1]),
        "the card worktree sentences are not in order: {at:?}"
    );
    assert!(
        paragraph.ends_with(WORKTREE_ENTRY_SENTENCES[4]),
        "the ban on a name does not end the paragraph"
    );
}

/// AC-4 (REQ-7): the Claude Code row of the git safety reference names the absolute path and
/// points to `agent.md`; it does not spell the create command again.
#[test]
fn worktree_entry_git_safety_points_to_work() {
    let safety = read("references/internal/git-safety.md");
    let row = safety
        .lines()
        .find(|l| l.starts_with("| Claude Code |"))
        .expect("git-safety.md has the Claude Code row");
    for want in [
        "an absolute path",
        "`workflows/agent.md`",
        "never by `name`",
    ] {
        assert!(row.contains(want), "the Claude Code row lacks {want:?}");
    }
    assert!(
        !row.contains("git worktree add -b"),
        "git-safety.md spells the create command again"
    );
}

/// The words every lane text says about how files are written.
const FILE_TOOLS_FIRST: &str = "tracked files and in-scope files with the host's file tools (Write, Edit) from the first write, never with a shell heredoc, `sed -i` or a redirect";

/// SPEC-20261126-file-tools-first AC-1, AC-2: the implementation agent, the documentation agent
/// and the shell guard reference each hold the file-tools line.
#[test]
fn file_tools_first_line_stands_in_the_three_lane_texts() {
    let missing: Vec<&str> = [
        "agents/impl.md",
        "agents/docs.md",
        "skills/moai/references/internal/shell-guards.md",
    ]
    .into_iter()
    .filter(|rel| !repo_text(rel).contains(FILE_TOOLS_FIRST))
    .collect();
    assert!(
        missing.is_empty(),
        "{missing:?} lack the line {FILE_TOOLS_FIRST:?}"
    );
}

/// The words the rule texts say about how a mutant is run.
const MUTANTS_WITHOUT_A_SCRIPT: &str = "Run each mutant without a script: change the code with Edit, run the test with one command, and change the code back with Edit; never use a script that holds `git apply`, `git checkout` or `sed -i`.";

/// SPEC-20261126-file-tools-first AC-4, AC-5: the implementation agent and the shell guard
/// reference each hold the no-script mutant line.
#[test]
fn mutants_without_a_script_line_stands_in_the_two_rule_texts() {
    let missing: Vec<&str> = [
        "agents/impl.md",
        "skills/moai/references/internal/shell-guards.md",
    ]
    .into_iter()
    .filter(|rel| !repo_text(rel).contains(MUTANTS_WITHOUT_A_SCRIPT))
    .collect();
    assert!(
        missing.is_empty(),
        "{missing:?} lack the line {MUTANTS_WITHOUT_A_SCRIPT:?}"
    );
}

/// SPEC-20261219-land-queue-auto-rejoin AC-10: the flow reference names the order of a stale
/// head: `card land-queue`, then `card rejoin`, then the reviewer's `card verdict`, then the
/// landing.
#[test]
fn flow_reference_names_the_rejoin_order() {
    let flow = read(FLOW_REF);
    let queue = flow.find("card land-queue").expect("names card land-queue");
    let rejoin = flow[queue..]
        .find("card rejoin")
        .map(|i| i + queue)
        .expect("names card rejoin after card land-queue");
    let verdict = flow[rejoin..]
        .find("card verdict")
        .map(|i| i + rejoin)
        .expect("names card verdict after card rejoin");
    assert!(flow[verdict..].contains("land"), "the landing follows");
}
