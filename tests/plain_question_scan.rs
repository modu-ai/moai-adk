//! SPEC-20261202-plain-user-questions: a question to the user is in plain language and carries no
//! identifier, the approval of a SPEC binds the digest in the record of the asking, and the
//! places that ask point to that rule. A second scan holds every shipped sentence that speaks of
//! a digest together with an approval or a SPEC to the list below, so a new instruction that puts
//! such a value into a question is seen. It reads the Markdown files of `skills/` and `agents/`
//! of this checkout; nothing is run and no HOME is touched.
//!
//! The scan reads words, not meaning: an instruction that asks for an identifier without the
//! words it looks for passes, and a review has to read the text.

use std::{fs, io::ErrorKind, path::Path};

/// One instruction text: its path from the checkout, with `/`, and its content.
type Text = (String, String);

/// The shipped instruction folders. The scan fails when it reads no text under one of them.
const FOLDERS: [&str; 2] = ["skills", "agents"];

const DECIDE: &str = "skills/moai/references/internal/decide.md";
const SDD: &str = "skills/moai/references/internal/sdd.md";
const QUESTIONS: &str = "skills/moai/references/internal/questions.md";
const PLAN: &str = "skills/moai/workflows/plan.md";
const LEADER: &str = "skills/moai/workflows/leader.md";
const UPDATE: &str = "skills/moai/workflows/update.md";

/// REQ-1 to REQ-3: the question rule, one list item of the decide reference.
const RULE: [&str; 3] = [
    "A question to the user is in plain language: it says what the change does, what is being chosen and what each choice leads to.",
    "It names the document it asks about by its name, revision and submitter and carries no identifier: no digest or other hash, no commit id, no note id, no requirement or criterion number.",
    "Those go into the record of the decision.",
];

/// The start of the approval item of the SDD reference.
const APPROVAL_ITEM: &str = "6. **Approval.**";

/// REQ-4, REQ-5 and decision D-4: what the approval item adds, in this order on its own line.
const BINDING: [&str; 3] = [
    "The question follows `internal/decide`.",
    "Before asking, write the `approval_digest` that `moai spec show` prints into the record of the asking; after the pick run it again and record the approval only while it still prints that value, else record nothing and ask again about the document as it now is.",
    "That record is a note on the card, or the `## Interview` of the SPEC when there is no card ledger.",
];

/// A place that asks the user and names the decide reference for the wording (REQ-6).
struct Pointer {
    file: &'static str,
    /// The start of the one line that holds the pointer.
    line: &'static str,
    /// The end of the sentence the pointer follows directly, where the place is that exact.
    after: Option<&'static str>,
    sentence: &'static str,
}

const POINTERS: [Pointer; 4] = [
    Pointer {
        file: PLAN,
        line: "5. Confirm scope",
        after: None,
        sentence: "Word the approval question as `internal/decide` says.",
    },
    Pointer {
        file: PLAN,
        line: "3. **Tier 2: SPEC and approval.**",
        after: None,
        sentence: "The question to the user is worded as `internal/decide` says.",
    },
    Pointer {
        file: LEADER,
        line: "A `LANE-BLOCKED kind=decision` note is sorted",
        after: Some("waits for the pick."),
        sentence: "Wording: `internal/decide`.",
    },
    Pointer {
        file: QUESTIONS,
        line: "How a question reaches the user.",
        after: None,
        sentence: "Word every question as `internal/decide` says.",
    },
];

/// A shipped sentence that speaks of a digest and may: the file, the whole sentence and why.
struct Pin {
    file: &'static str,
    sentence: &'static str,
    reason: &'static str,
}

const PINS: &[Pin] = &[
    Pin {
        file: SDD,
        sentence: BINDING[1],
        reason: "the record of the asking and the check after the pick",
    },
    Pin {
        file: SDD,
        sentence: r#"Record it in the frontmatter as `approval: {by: user, at: <YYYY-MM-DD>, basis: "<the selection>", digest: "<the approval_digest moai spec show prints>"}`, and set `status: approved`."#,
        reason: "the form of the approval record",
    },
    Pin {
        file: SDD,
        sentence: "An older record keeps its earlier coverage and stays valid while it matches: the earlier approval digest does not cover `## Decisions`, and the legacy `digest` value does not either but is stricter on the scope entries and the `verify:` commands (`approval_covers` of `moai spec show` names which one a record equals).",
        reason: "what an older approval record covers",
    },
    Pin {
        file: SDD,
        sentence: "An approval stays valid while the approval digest matches: only a change to what the approval digest covers (the requirements, the acceptance criteria with their result texts and verification kinds, the `forbidden:` entries and the lines of `## Decisions`, trailing whitespace and blank lines aside) raises `revision` and needs a new approval, while Plan, Risks, Result, Interview, the front matter, the `write:` and `read-only:` entries and a `verify:` command may change without one.",
        reason: "when an approval stays valid",
    },
    Pin {
        file: PLAN,
        sentence: "A SPEC file as `internal/sdd` says — GEARS requirements, acceptance criteria with their verify commands, the user's recorded approval and its `approval_digest` — and a task order.",
        reason: "the output of PLAN names what the SPEC file records",
    },
    Pin {
        file: PLAN,
        sentence: "Run `moai spec check`, record the user's selection as the approval with the `approval_digest` that `moai spec show` prints, and hand only that approved revision to RUN.",
        reason: "the approval record of the procedure",
    },
    Pin {
        file: PLAN,
        sentence: "A lane files the SPEC's digest and the open choices as a `LANE-BLOCKED kind=decision` note on the card and waits; the approval is the user's selection, and a lane writes the approval line only from the leader's `USER-DECISION` note that names the digest, after the decisions log line and the `approval_digest` of `moai spec show` at the exact head say the same value (`CLAUDE.md`, flow step 3).",
        reason: "the digest goes into a card note, a record",
    },
    Pin {
        file: PLAN,
        sentence: "The recorded approval still covers the SPEC while its digest matches.",
        reason: "resume reads the recorded approval",
    },
    Pin {
        file: PLAN,
        sentence: "A new approval covers the requirements, the acceptance criteria, the `forbidden:` entries and the lines of `## Decisions`, and only a change to those needs another one; a record of an earlier digest keeps its earlier coverage (`internal/sdd` item 6).",
        reason: "what a recorded digest covers",
    },
    Pin {
        file: "skills/moai/references/flows/landing-release.md",
        sentence: "Hand a separate session or subagent the approved SPEC digest, the exact candidate SHA and diff, the check results and the questions to answer.",
        reason: "an audit request to another agent, not a question to the user",
    },
    Pin {
        file: "skills/moai/references/flows/landing-release.md",
        sentence: r#"One JSON object, `schema_version` 1: `task_id`, `attempt`, `base_sha`, `candidate_sha`, `merge_base`, `spec_digest` (or `null` with "unapproved draft"), `audit_verdict_ref`, `local_checks[]` (`argv`, `exit_code`, `started`, `ended`), `ci_checks[]` (`name`, `head_sha`, `merge_sha`, `status`, `conclusion`, or `not_run`), `effects[]` (`kind`, `operation_id`, `status`), `status` (one of the states above)."#,
        reason: "the fields of a machine record",
    },
    Pin {
        file: "skills/moai/workflows/audit.md",
        sentence: "The card, the SPEC it names with its digest, the exact head (40 hex) and the exact base the lane's checks ran on, and the lane's check receipt: the lane's ready note carries them (`flows/next-flow`).",
        reason: "the input of an audit",
    },
    Pin {
        file: "skills/moai/workflows/project.md",
        sentence: "After the user approves it, run `moai project-apply <project> --plan-digest <result.plan_digest> --permission-reference <ref>` with the plan output's `result` object on stdin, not the whole response: the envelope is refused as `invalid typed JSON input`.",
        reason: "a command argument after the pick",
    },
    Pin {
        file: "skills/moai/workflows/project.md",
        sentence: "`generation-plan` previews the per-file three-way judgment from a typed request — whether each file is created, merged as managed content or in conflict, with permission diffs and remote portability — and `generation-apply` publishes the approved files (managed `CLAUDE.md` section, portable workflows, requested native roles, skill projections with attribution) into the project state directory and the host official folders, recording baselines and `workflow_id`/`profile_sha256` in the generation manifest.",
        reason: "a value the generation manifest records",
    },
    Pin {
        file: "skills/moai/workflows/project.md",
        sentence: "Within the approved scope it re-checks the expected hashes, then applies through temp → validate → replace, and the receipt is recorded with the generation manifest.",
        reason: "the apply checks file hashes itself",
    },
    Pin {
        file: "skills/moai/workflows/project.md",
        sentence: "The applied profile's digest matches the approved plan, `detected` matches a fresh `project-detect`, no MCP configuration was created or changed (a .mcp.json entry written for a yes answer to the browser question is the one exception), no index was built without approval, and every unanswered axis is recorded as HOLD, and earlier-generation state, if there is any, was left for `/moai update` and not touched here.",
        reason: "a completion check of the applied profile",
    },
    Pin {
        file: "skills/moai/workflows/run.md",
        sentence: "For the checks: an exact tree, the SPEC and policy digests, and a check inventory.",
        reason: "the input of the checks",
    },
    Pin {
        file: "skills/moai/workflows/sync.md",
        sentence: r#"**Classify differences** between the implementation and the approved SPEC: an *omission* (the SPEC asks for something the candidate lacks: implement it or report it), an *amendment* (the requirement itself has to change: write an amendment record with the original SPEC digest, the change and "re-approval required", and never lower an acceptance criterion quietly), or a *document mismatch* (only the text is behind: diff the managed documents, preserving user edits)."#,
        reason: "the digest goes into an amendment record",
    },
];

/// Whether a Markdown line starts a block of its own, and the text of the line without its list
/// marker.
fn block_line(line: &str) -> (bool, &str) {
    if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return (true, item);
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        let rest = line[digits..].trim_start_matches(|c: char| c.is_ascii_lowercase());
        if let Some(item) = rest.strip_prefix(". ") {
            return (true, item);
        }
    }
    (false, line)
}

/// The blocks of a Markdown text, each with its whitespace collapsed. A blank line, a list item, a
/// heading, a table row, a code fence and a rule line each end the block before them; a heading, a
/// table row, a fence and a rule line are blocks of one line. A re-wrapped paragraph or list item
/// reads the same.
fn blocks(text: &str) -> Vec<String> {
    fn end(open: &mut Vec<String>, out: &mut Vec<String>) {
        if !open.is_empty() {
            out.push(open.join(" "));
            open.clear();
        }
    }
    let (mut out, mut open) = (Vec::new(), Vec::new());
    for line in text.lines() {
        let line = line.trim();
        let alone = ["#", "|", "```", "---"]
            .iter()
            .any(|mark| line.starts_with(mark));
        let (starts, body) = block_line(line);
        if line.is_empty() || starts || alone {
            end(&mut open, &mut out);
        }
        open.extend(body.split_whitespace().map(str::to_string));
        if alone {
            end(&mut open, &mut out);
        }
    }
    end(&mut open, &mut out);
    out
}

/// The sentences of one block: it is cut after a word that ends in `.`, `?` or `!`, with the marks
/// that close a quote, a bracket, a code span or bold text going with the sentence. `e.g.`,
/// `i.e.` and a word with no letter or digit (a quoted dot) cut nothing.
fn cut(block: &str) -> Vec<String> {
    let (mut out, mut open) = (Vec::new(), Vec::new());
    for word in block.split_whitespace() {
        open.push(word);
        let bare = word.trim_end_matches(['*', '"', '\'', ')', ']', '`']);
        if bare.ends_with(['.', '?', '!'])
            && bare.chars().any(char::is_alphanumeric)
            && !bare.ends_with("e.g.")
            && !bare.ends_with("i.e.")
        {
            out.push(open.join(" "));
            open.clear();
        }
    }
    if !open.is_empty() {
        out.push(open.join(" "));
    }
    out
}

/// Every sentence of a Markdown text.
fn sentences(text: &str) -> Vec<String> {
    blocks(text).iter().flat_map(|block| cut(block)).collect()
}

fn count(text: &str, sentence: &str) -> usize {
    sentences(text).iter().filter(|s| *s == sentence).count()
}

fn text_of<'a>(texts: &'a [Text], file: &str) -> &'a str {
    texts
        .iter()
        .find(|(path, _)| path == file)
        .map_or("", |(_, text)| text.as_str())
}

/// The sentences of each line of `text` that starts with `start`.
fn lines_of(text: &str, start: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|line| line.trim_start().starts_with(start))
        .map(sentences)
        .collect()
}

/// What is wrong with the question rule: each of its sentences stands once in all the texts, and
/// one block of the decide reference is exactly the rule.
fn judge_rule(texts: &[Text]) -> Vec<String> {
    let mut findings = Vec::new();
    for sentence in RULE {
        let all: usize = texts.iter().map(|(_, text)| count(text, sentence)).sum();
        if all != 1 {
            findings.push(format!(
                "the rule sentence stands {all} times, not once: {sentence}"
            ));
        }
    }
    let whole = blocks(text_of(texts, DECIDE))
        .iter()
        .filter(|block| cut(block) == RULE)
        .count();
    if whole != 1 {
        findings.push(format!(
            "{DECIDE}: {whole} blocks are exactly the question rule, not one"
        ));
    }
    findings
}

/// What is wrong with the approval binding: its sentences follow each other on the one
/// approval item line of the SDD reference and stand nowhere else.
fn judge_binding(texts: &[Text]) -> Vec<String> {
    let mut findings = Vec::new();
    let items = lines_of(text_of(texts, SDD), APPROVAL_ITEM);
    let bound = items.len() == 1 && items[0].windows(BINDING.len()).any(|run| run == BINDING);
    if !bound {
        findings.push(format!(
            "{SDD}: the one line that starts `{APPROVAL_ITEM}` does not hold the binding: {}",
            BINDING.join(" ")
        ));
    }
    for sentence in BINDING {
        let all: usize = texts.iter().map(|(_, text)| count(text, sentence)).sum();
        if all != 1 {
            findings.push(format!(
                "the binding sentence stands {all} times, not once: {sentence}"
            ));
        }
    }
    findings
}

/// What is wrong with the pointers: each stands once in its file, on its line.
fn judge_pointers(texts: &[Text]) -> Vec<String> {
    let mut findings = Vec::new();
    for pointer in &POINTERS {
        let Pointer {
            file,
            line,
            after,
            sentence,
        } = pointer;
        let text = text_of(texts, file);
        let all = count(text, sentence);
        if all != 1 {
            findings.push(format!(
                "{file}: the pointer stands {all} times, not once: {sentence}"
            ));
        }
        let lines = lines_of(text, line);
        let placed = lines.len() == 1
            && lines[0].iter().enumerate().any(|(at, found)| {
                found == sentence
                    && after.is_none_or(|end| at > 0 && lines[0][at - 1].ends_with(end))
            });
        if !placed {
            findings.push(format!(
                "{file}: the line that starts `{line}` does not hold the pointer in its place: {sentence}"
            ));
        }
    }
    findings
}

/// Whether a sentence names the approval digest, or names a digest or a hash together with an
/// approval or a SPEC. Words are runs of letters and digits, so `spec_digest` names both and
/// `inspect` names no SPEC.
fn speaks_of_a_bound_digest(sentence: &str) -> bool {
    let low = sentence.to_lowercase();
    if low.contains("approval_digest") || low.contains("approval digest") {
        return true;
    }
    let words: Vec<&str> = low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let digest = words.iter().any(|word| {
        ["digest", "hash", "sha256"]
            .iter()
            .any(|stem| word.contains(stem))
    });
    let approval = words
        .iter()
        .any(|word| word.contains("approv") || *word == "spec" || *word == "specs");
    digest && approval
}

/// The `(file, sentence)` pairs that speak of a bound digest and that `pins` does not hold.
fn unheld(texts: &[Text], pins: &[Pin]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (path, text) in texts {
        for sentence in sentences(text) {
            if speaks_of_a_bound_digest(&sentence)
                && !pins
                    .iter()
                    .any(|pin| pin.file == path && pin.sentence == sentence)
            {
                out.push((path.clone(), sentence));
            }
        }
    }
    out
}

/// The findings of the closed list: a folder with no text, a sentence the list does not hold and
/// an entry of the list that no sentence of its file matches.
fn judge_inventory(texts: &[Text], pins: &[Pin]) -> Vec<String> {
    let mut findings = Vec::new();
    for folder in FOLDERS {
        let under = format!("{folder}/");
        if !texts.iter().any(|(path, _)| path.starts_with(&under)) {
            findings.push(format!("no instruction text was read under {under}"));
        }
    }
    findings.extend(unheld(texts, pins).into_iter().map(|(file, sentence)| {
        format!("{file}: a sentence about a digest that the list of this test does not hold: {sentence}")
    }));
    for pin in pins {
        let matched = speaks_of_a_bound_digest(pin.sentence)
            && count(text_of(texts, pin.file), pin.sentence) > 0;
        if !matched {
            findings.push(format!(
                "{}: a listed sentence matches nothing ({}): {}",
                pin.file, pin.reason, pin.sentence
            ));
        }
    }
    findings
}

/// Every `*.md` file below `dir`, with its path from `root`. A link is not followed; a missing
/// folder holds no text, which the inventory reports.
fn walk(root: &Path, dir: &Path, out: &mut Vec<Text>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return,
        Err(e) => panic!("{}: {e}", dir.display()),
    };
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        let path = entry.path();
        let kind = entry
            .file_type()
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if kind.is_dir() {
            walk(root, &path, out);
        } else if kind.is_file() && path.extension().is_some_and(|e| e == "md") {
            let text =
                fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let rel = path.strip_prefix(root).expect("a path below the root");
            out.push((rel.to_string_lossy().replace('\\', "/"), text));
        }
    }
}

/// The shipped instruction texts of this checkout.
fn shipped() -> Vec<Text> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for folder in FOLDERS {
        walk(root, &root.join(folder), &mut out);
    }
    out.sort();
    out
}

fn assert_clean(findings: Vec<String>) {
    assert!(findings.is_empty(), "\n{}", findings.join("\n"));
}

fn text(file: &str, content: String) -> Text {
    (file.to_string(), content)
}

/// A small tree that holds the rule, the binding and the pointers where they belong.
fn planted() -> Vec<Text> {
    let [step, tier, leader, questions] = &POINTERS;
    vec![
        text(
            DECIDE,
            format!(
                "Rules for every case:\n\n- Another rule.\n- {}\n",
                RULE.join(" ")
            ),
        ),
        text(
            SDD,
            format!(
                "5. **Open questions.** Keep them.\n{APPROVAL_ITEM} Only a pick approves. {}\n7. **Commands.** None.\n",
                BINDING.join(" ")
            ),
        ),
        text(
            PLAN,
            format!(
                "{} and cost. {}\n\n{} Write the SPEC. {}\n",
                step.line, step.sentence, tier.line, tier.sentence
            ),
        ),
        text(
            LEADER,
            format!(
                "{} here, and what goes to the user waits for the pick. {} A timer comes later.\n",
                leader.line, leader.sentence
            ),
        ),
        text(
            QUESTIONS,
            format!(
                "{} It holds for every question. {}\n",
                questions.line, questions.sentence
            ),
        ),
    ]
}

/// `texts` with `from`, which `file` must hold, replaced by `to`.
fn changed(texts: &[Text], file: &str, from: &str, to: &str) -> Vec<Text> {
    assert!(
        text_of(texts, file).contains(from),
        "the planted {file} lacks {from:?}"
    );
    texts
        .iter()
        .map(|(path, content)| {
            let content = if path == file {
                content.replacen(from, to, 1)
            } else {
                content.clone()
            };
            (path.clone(), content)
        })
        .collect()
}

#[test]
fn the_canonical_question_rule_stands_once_in_the_decide_reference() {
    let good = planted();
    assert_clean(judge_rule(&good));
    // A re-wrapped line reads the same.
    assert_clean(judge_rule(&changed(
        &good,
        DECIDE,
        "what is being chosen",
        "what is\n  being chosen",
    )));
    let rule = RULE.join(" ");
    let item = format!("- {rule}\n");
    for (case, texts) in [
        ("removed", changed(&good, DECIDE, &item, "")),
        ("one sentence removed", changed(&good, DECIDE, RULE[2], "")),
        (
            "reversed",
            changed(
                &good,
                DECIDE,
                "carries no identifier",
                "carries each identifier",
            ),
        ),
        (
            "taken back in the same item",
            changed(&good, DECIDE, &rule, &format!("{rule} None of this holds.")),
        ),
        (
            "written twice",
            changed(&good, DECIDE, &item, &format!("{item}{item}")),
        ),
        (
            "written again elsewhere",
            changed(&good, PLAN, "and cost.", &format!("and cost. {}", RULE[0])),
        ),
    ] {
        assert!(!judge_rule(&texts).is_empty(), "the rule {case} passes");
    }
    assert_clean(judge_rule(&shipped()));
}

#[test]
fn the_approval_item_binds_the_digest_in_the_record_of_the_asking() {
    let good = planted();
    assert_clean(judge_binding(&good));
    let binding = BINDING.join(" ");
    for (case, texts) in [
        ("missing", changed(&good, SDD, &binding, "")),
        (
            "without the record before the asking",
            changed(&good, SDD, "Before asking, write", "After asking, write"),
        ),
        (
            "without the check after the pick",
            changed(
                &good,
                SDD,
                "only while it still prints that value",
                "in every case",
            ),
        ),
        (
            "without the pointer sentence",
            changed(&good, SDD, BINDING[0], ""),
        ),
        (
            "without the place of the record",
            changed(&good, SDD, BINDING[2], ""),
        ),
        (
            "on another line",
            changed(
                &changed(&good, SDD, &format!(" {binding}"), ""),
                SDD,
                "Keep them.",
                &format!("Keep them. {binding}"),
            ),
        ),
        (
            "written twice",
            changed(&good, SDD, &binding, &format!("{binding} {binding}")),
        ),
        (
            "without the approval item",
            changed(&good, SDD, APPROVAL_ITEM, "6. **Consent.**"),
        ),
    ] {
        assert!(
            !judge_binding(&texts).is_empty(),
            "the binding {case} passes"
        );
    }
    assert_clean(judge_binding(&shipped()));
}

#[test]
fn the_asking_places_point_to_the_question_rule() {
    let good = planted();
    assert_clean(judge_pointers(&good));
    for pointer in &POINTERS {
        let Pointer { file, sentence, .. } = pointer;
        for (case, to) in [
            ("missing", String::new()),
            (
                "changed",
                sentence.replace("`internal/decide`", "`internal/questions`"),
            ),
            ("written twice", format!("{sentence} {sentence}")),
            ("on another line", format!("\n\nElsewhere. {sentence}")),
        ] {
            let texts = changed(&good, file, sentence, &to);
            assert!(
                !judge_pointers(&texts).is_empty(),
                "{file}: the pointer {case} passes: {sentence}"
            );
        }
    }
    // The leader pointer follows its sentence directly.
    let leader = POINTERS[2].sentence;
    let moved = changed(
        &good,
        LEADER,
        &format!("waits for the pick. {leader}"),
        &format!("waits for the pick. Something else. {leader}"),
    );
    assert!(!judge_pointers(&moved).is_empty(), "a moved pointer passes");
    assert_clean(judge_pointers(&shipped()));
}

#[test]
fn a_new_digest_sentence_in_a_shipped_instruction_is_reported() {
    // A file that exists only in this test. The path is put together here because the repository
    // scan of skill references reads every tracked text and refuses a path to a missing file.
    let planted_file = concat!("skills", "/moai/workflows/planted.md");
    for sentence in [
        "Show the `approval_digest` in the question.",
        "Put the SPEC's digest in the option label.",
        "Ask the user to approve the digest `moai spec show` prints.",
        "Name the sha256 of the SPEC in the question.",
        "Do not forget to quote the approval digest when asking.",
    ] {
        for file in [planted_file, "agents/planted.md", SDD] {
            let texts = [text(file, format!("Ask in plain words. {sentence}\n"))];
            let findings = judge_inventory(&texts, PINS);
            assert!(
                findings
                    .iter()
                    .any(|f| f.starts_with(&format!("{file}: a sentence"))
                        && f.ends_with(sentence)),
                "{file}: not reported: {sentence}: {findings:?}"
            );
        }
    }
    let quiet = [
        text(DECIDE, format!("- {}\n", RULE.join(" "))),
        text(SDD, format!("{APPROVAL_ITEM} {}\n", BINDING.join(" "))),
        text(
            UPDATE,
            "Every write goes through a preview the user sees and an apply bound to that preview's digest, through the same commands PROJECT uses; this route adds no writer of its own.\n".to_string(),
        ),
    ];
    assert_eq!(unheld(&quiet, PINS), Vec::<(String, String)>::new());
    // The list holds a sentence for its own file only.
    let copied = [text(planted_file, BINDING[1].to_string())];
    assert_eq!(
        unheld(&copied, PINS),
        [(planted_file.to_string(), BINDING[1].to_string())]
    );
    // An entry that no sentence matches is a finding.
    let pin = [Pin {
        file: planted_file,
        sentence: "The approval digest is gone.",
        reason: "planted",
    }];
    let texts = [text(planted_file, "Nothing is left here.\n".to_string())];
    assert!(judge_inventory(&texts, &pin)
        .iter()
        .any(|f| f.contains("matches nothing") && f.ends_with(pin[0].sentence)));
}

#[test]
fn a_scan_that_reads_no_instruction_file_fails() {
    let skill = text("skills/moai/SKILL.md", "Start here.\n".to_string());
    let agent = text("agents/impl.md", "Make the change.\n".to_string());
    assert_clean(judge_inventory(&[skill.clone(), agent.clone()], &[]));
    for (texts, missing) in [
        (vec![], vec!["skills/", "agents/"]),
        (vec![skill], vec!["agents/"]),
        (vec![agent], vec!["skills/"]),
    ] {
        let expected: Vec<String> = missing
            .iter()
            .map(|folder| format!("no instruction text was read under {folder}"))
            .collect();
        assert_eq!(judge_inventory(&texts, &[]), expected);
    }
}

#[test]
fn the_shipped_instructions_hold_only_the_pinned_digest_sentences() {
    assert_clean(judge_inventory(&shipped(), PINS));
}
