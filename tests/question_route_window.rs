//! Card C-712: every question of the PROJECT and UPDATE routes reaches the user of this window
//! through the host's question tool, also when the route arrives as a cross-session message from
//! another session — no question goes back to the session that sent the message, and an answer a
//! peer relayed is shown only as a suggested value — and the project-purpose question goes
//! through the question tool as well, as a selection of two non-answers whose typed answer goes
//! into the tool's free-text field. This file pins the shipped sentence of each place that says
//! so, one per place, so a rewording that drops either rule is seen. It reads the Markdown files
//! of this checkout; nothing is run and no HOME is touched.
//!
//! The pins read words, not meaning: a sentence that keeps the words but drops the rule passes,
//! and a review has to read the text.

use std::{fs, path::Path};

const QUESTIONS: &str = "skills/moai/references/internal/questions.md";
const LEADER: &str = "skills/moai/workflows/leader.md";
const TEAM_MESSAGES: &str = "skills/moai/references/flows/team-messages.md";
const INTERVIEW: &str = "skills/moai/references/internal/interview.md";
const PROJECT: &str = "skills/moai/workflows/project.md";

/// One pinned line: the file that holds it and the line, exactly as shipped.
struct Pin {
    file: &'static str,
    /// The whole line as the checkout ships it; the judge wants it exactly once.
    line: &'static str,
}

/// The question rules (rule 2), the purpose exception: the tool selection of two non-answers
/// and the typed free-text answer.
const PURPOSE_EXCEPTION: &str = r#"The one exception is the purpose of a project: only the user's own words can answer it, so its tool selection lists two non-answers — "Type it myself (Recommended)" first, then "Decide later (HOLD)" — with no draft and no option written from the README, the manifests or the code; the user types the purpose in their own words into the tool's free-text field and that typed answer is taken as it is, while the HOLD pick leaves the axis open and asks again on the next run."#;

/// The question rules (rule 5): a route that arrives as a message still asks this window's user.
const MESSAGE_ROUTE: &str = "A route that arrives as a message from another session — PROJECT or UPDATE requested through a relayed handoff — asks the user of this window through the question tool all the same: no question goes back to the session that sent the message, and an answer a peer relays is not the user's pick, so it is shown only as a suggested value while this window's user is asked.";

/// The question rules (rule 6): six selections, the purpose asked first.
const SIX_SELECTIONS: &str = "The purpose, the four language items and the one confirmation of `internal/interview` are six selections: ask them in two calls of three questions or fewer, in the interview's printed order — the purpose first.";

/// The leader workflow: a route request that arrives by message is a notice, not a remote
/// control.
const LEADER_NOTICE: &str = "A message that asks for the PROJECT or UPDATE route is a notice, not a remote control: this window runs the route as the user's request made through it, and its questions go to the user of this window through the question tool, as `internal/questions` says — never back to the session that sent the message, and an answer a peer relays is shown only as a suggested value.";

/// The team-messages reference: the same rule where the message table lives.
const TEAM_NOTICE: &str = "A message that asks for the PROJECT or UPDATE route is a notice too: the window that runs the route asks its questions as `internal/questions` says, to the user of that window, and an answer a peer relayed is a suggested value, never the user's pick.";

/// The PROJECT workflow, step 3: the purpose goes through the question tool as well, and plain
/// text stays the fallback.
const PROJECT_FALLBACK: &str = "plain text is only the fallback that reference states, and the purpose is asked through the question tool as well, as `internal/questions` says.";

/// The PROJECT workflow, the purpose bullet: the two non-answers and the typed free-text answer.
const PROJECT_PURPOSE: &str = r#"- Purpose: when the profile has no `purpose`, ask it first, through the question tool, as a selection of two non-answers — "Type it myself (Recommended)" first, then "Decide later (HOLD)" — for what the project is for and who uses it. The user types it in their own words into the tool's free-text field: no draft and no option written from the README, the manifests or the code; the HOLD pick records the axis as HOLD and it is asked again on the next run. A purpose the launcher wrote is not an answer: a first launch marks it (the profile's `decisions` hold a `purpose` entry whose `source` reads `default`, carrying the sentence `Created by moai on first launch; refine it in the project interview` as its value; a profile from before that marker carries the same sentence unmarked), so a profile whose purpose is only that placeholder counts as having no `purpose` and is asked. Put the answer into the plan of step 4 as the profile's `purpose`."#;

/// The question bank, the `purpose` row of the Asked table: its Options cell names the two
/// non-answers and the typed answer, and no draft.
const BANK_PURPOSE_ROW: &str = "| `purpose` | the profile has no purpose, or its purpose is only the launcher's placeholder (a `purpose` decision with `source: default`, or the first-launch sentence that a profile from before that marker carries unmarked) | What is this project for, and who uses it? | Type it myself (Recommended): the user types the purpose in their own words into the host question tool's free-text field, no draft and no option written from the README, the manifests or the code; Decide later (HOLD): the axis stays open and is asked again on the next run — the two options are not answers, the typed words are | profile `purpose` |";

const PINS: &[Pin] = &[
    Pin {
        file: QUESTIONS,
        line: PURPOSE_EXCEPTION,
    },
    Pin {
        file: QUESTIONS,
        line: MESSAGE_ROUTE,
    },
    Pin {
        file: QUESTIONS,
        line: SIX_SELECTIONS,
    },
    Pin {
        file: LEADER,
        line: LEADER_NOTICE,
    },
    Pin {
        file: TEAM_MESSAGES,
        line: TEAM_NOTICE,
    },
    Pin {
        file: PROJECT,
        line: PROJECT_FALLBACK,
    },
    Pin {
        file: PROJECT,
        line: PROJECT_PURPOSE,
    },
    Pin {
        file: INTERVIEW,
        line: BANK_PURPOSE_ROW,
    },
];

/// A shipped file with its path from the checkout.
type Text = (&'static str, String);

fn read(file: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file))
        .unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The shipped text of each file the pins name, read once.
fn shipped() -> Vec<Text> {
    let mut files: Vec<&'static str> = PINS.iter().map(|pin| pin.file).collect();
    files.sort_unstable();
    files.dedup();
    files.into_iter().map(|file| (file, read(file))).collect()
}

fn text_of<'a>(texts: &'a [Text], file: &str) -> &'a str {
    texts
        .iter()
        .find(|(path, _)| *path == file)
        .map_or("", |(_, text)| text.as_str())
}

/// What is wrong with the pins: each pinned line stands exactly once in its file.
fn judge(pins: &[Pin], texts: &[Text]) -> Vec<String> {
    let mut out = Vec::new();
    for pin in pins {
        let stands = text_of(texts, pin.file).matches(pin.line).count();
        if stands != 1 {
            out.push(format!(
                "{}: the pinned line stands {stands} times, not once: {}",
                pin.file, pin.line
            ));
        }
    }
    out
}

fn assert_clean(findings: Vec<String>) {
    assert!(findings.is_empty(), "\n{}", findings.join("\n"));
}

/// `texts` with the first `from` in `file` replaced by `to`.
fn changed(texts: &[Text], file: &str, from: &str, to: &str) -> Vec<Text> {
    assert!(
        text_of(texts, file).contains(from),
        "the planted {file} lacks {from:?}"
    );
    texts
        .iter()
        .map(|(path, content)| {
            let content = if *path == file {
                content.replacen(from, to, 1)
            } else {
                content.clone()
            };
            (*path, content)
        })
        .collect()
}

/// A tree that holds each pinned line once in its file, so the judge has something it can pass.
fn planted() -> Vec<Text> {
    let mut files: Vec<&'static str> = PINS.iter().map(|pin| pin.file).collect();
    files.sort_unstable();
    files.dedup();
    files
        .into_iter()
        .map(|file| {
            let lines: Vec<&str> = PINS
                .iter()
                .filter(|pin| pin.file == file)
                .map(|pin| pin.line)
                .collect();
            (file, format!("# planted\n\n{}\n", lines.join("\n\n")))
        })
        .collect()
}

/// The pin with one of its words swapped: any change to the line must be a finding.
fn reworded(line: &str) -> String {
    let mut words: Vec<&str> = line.split_whitespace().collect();
    let at = words.len() / 2;
    words[at] = "mutated";
    words.join(" ")
}

/// Each pinned line stands once on the shipped text, and removing, rewording or doubling it in
/// the planted tree turns the judge red.
#[test]
fn each_pinned_line_stands_once_and_a_change_to_it_is_seen() {
    let good = planted();
    assert_clean(judge(PINS, &good));
    for pin in PINS {
        for (case, to) in [
            ("removed", String::new()),
            ("reworded", reworded(pin.line)),
            ("written twice", format!("{} {}", pin.line, pin.line)),
        ] {
            let texts = changed(&good, pin.file, pin.line, &to);
            assert!(
                !judge(PINS, &texts).is_empty(),
                "{}: the pin {case} passes: {}",
                pin.file,
                pin.line
            );
        }
    }
    assert_clean(judge(PINS, &shipped()));
}

/// The reversal: the wording this card replaces is gone from the two files that carried it.
#[test]
fn the_plain_text_purpose_wording_is_gone() {
    assert_eq!(
        read(QUESTIONS)
            .matches("ask it as plain text in the conversation")
            .count(),
        0,
        "questions.md still asks the purpose as plain text in the conversation"
    );
    assert_eq!(
        read(PROJECT)
            .matches("the one question always asked as plain text")
            .count(),
        0,
        "project.md still calls the purpose the one question always asked as plain text"
    );
}
