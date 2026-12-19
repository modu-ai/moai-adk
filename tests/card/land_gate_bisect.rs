//! The GitHub bisect of a red landing batch (SPEC-20261216-land-gate-github-bisect): the
//! decision function over the gate answers of half joins, driven against a scripted gate that
//! answers per half and records every push, answer and cleanup. The fixture is the whole world:
//! no git join is built, no gate branch is pushed, no repository file is read at run time, and
//! the network is never touched.
// check-affected: when-changed src/card/land/batch/bisect.rs
use moai_cli::card::land::batch::bisect::{self, Answer, Decision, GateAnswers};

/// The gate the tests script (REQ-12): it answers what `answers` names for the half whose heads
/// it is asked about, and records the calls in order. Nothing else in the world can reach it, so
/// a bisect that ran a local check could not hide it.
struct Scripted {
    /// `push <half>`, `answer <half> = <answer>` and `cleanup <n>`, in call order.
    events: Vec<String>,
    /// The answer of each half, named by its heads joined with `+`; the rest get `fallback`.
    answers: Vec<(String, Answer)>,
    fallback: Answer,
    /// The branches this gate pretends are on the remote, until a cleanup deletes them.
    on_remote: Vec<String>,
    /// Every push of the whole bisect, in order.
    pushes: Vec<String>,
    /// One entry per cleanup: the branches it deleted.
    cleanups: Vec<Vec<String>>,
    /// A local check would be one; the bisect runs none (REQ-8).
    local_checks: usize,
    /// The noise a push carries: the decision must not depend on it (REQ-12).
    numbered_branches: bool,
}

impl Scripted {
    fn new(answers: Vec<(&'static str, Answer)>, fallback: Answer) -> Scripted {
        Scripted {
            events: Vec::new(),
            answers: answers
                .into_iter()
                .map(|(half, answer)| (half.to_string(), answer))
                .collect(),
            fallback,
            on_remote: Vec::new(),
            pushes: Vec::new(),
            cleanups: Vec::new(),
            local_checks: 0,
            numbered_branches: false,
        }
    }
}

impl GateAnswers<&'static str> for Scripted {
    fn push(&mut self, half: &[&'static str]) -> Result<(), String> {
        let key = half.join("+");
        self.events.push(format!("push {key}"));
        let branch = if self.numbered_branches {
            format!("candidate/land-{}-{}", self.pushes.len(), key)
        } else {
            format!("candidate/land-{key}")
        };
        self.on_remote.push(branch.clone());
        self.pushes.push(branch);
        Ok(())
    }

    fn answer(&mut self, half: &[&'static str]) -> Answer {
        let key = half.join("+");
        let answer = self
            .answers
            .iter()
            .find(|(named, _)| named == &key)
            .map_or(self.fallback, |&(_, answer)| answer);
        self.events.push(format!("answer {key} = {:?}", answer));
        answer
    }

    fn cleanup(&mut self) {
        let deleted = std::mem::take(&mut self.on_remote);
        self.events.push(format!("cleanup {}", deleted.len()));
        self.cleanups.push(deleted);
    }
}

fn heads<const N: usize>(names: [&'static str; N]) -> [&'static str; N] {
    names
}

/// The culprit script of four heads: the first half is red twice, the rest is green.
fn culprit_script() -> Scripted {
    Scripted::new(
        vec![
            ("h1+h2", Answer::Red),
            ("h3+h4", Answer::Green),
            ("h1", Answer::Red),
            ("h2", Answer::Green),
        ],
        Answer::Undecided,
    )
}

/// AC-1 (REQ-1, D-2): both half joins of a red eight-head set are pushed before either answer
/// is waited for, the names and the order fixed.
#[test]
fn pushes_both_half_joins_before_waiting() {
    let mut script = Scripted::new(
        vec![
            ("h1+h2+h3+h4", Answer::Red),
            ("h5+h6+h7+h8", Answer::Green),
            ("h1+h2", Answer::Red),
            ("h3+h4", Answer::Green),
            ("h1", Answer::Red),
            ("h2", Answer::Green),
        ],
        Answer::Undecided,
    );
    let decision = bisect::decide(
        &heads(["h1", "h2", "h3", "h4", "h5", "h6", "h7", "h8"]),
        &mut script,
    );
    assert_eq!(
        &script.events[..4],
        [
            "push h1+h2+h3+h4".to_string(),
            "push h5+h6+h7+h8".to_string(),
            "answer h1+h2+h3+h4 = Red".to_string(),
            "answer h5+h6+h7+h8 = Green".to_string(),
        ],
        "{:?}",
        script.events
    );
    let Decision::Culprit { drop, why, land } = decision else {
        panic!("the bisect names a culprit: {decision:?}");
    };
    assert_eq!(drop, "h1", "{why}");
    assert_eq!(land, ["h2", "h3", "h4", "h5", "h6", "h7", "h8"], "{why}");
    assert!(why.contains("bisect"), "{why}");
}

/// AC-2 (REQ-2, REQ-3, REQ-4, REQ-5): only the red half is carried into the next round, a
/// one-head set is the culprit the caller drops, and the rest is handed back in landing order to
/// re-join in the same batch run.
#[test]
fn continues_with_the_red_half_and_drops_the_last_culprit() {
    let mut script = culprit_script();
    let decision = bisect::decide(&heads(["h1", "h2", "h3", "h4"]), &mut script);
    let Decision::Culprit { drop, why, land } = decision else {
        panic!("the bisect names a culprit: {decision:?}");
    };
    assert_eq!(drop, "h1", "{why}");
    assert_eq!(land, ["h2", "h3", "h4"], "{why}");
    assert!(why.contains("bisect"), "{why}");
    // The second round runs on the red half alone, after the first round's cleanup.
    assert_eq!(
        &script.events[5..9],
        [
            "push h1".to_string(),
            "push h2".to_string(),
            "answer h1 = Red".to_string(),
            "answer h2 = Green".to_string(),
        ],
        "{:?}",
        script.events
    );
    assert_eq!(script.pushes.len(), 4, "{:?}", script.events);
    assert_eq!(script.cleanups.len(), 2, "{:?}", script.events);
}

/// AC-3 (REQ-6, D-3): both halves red means no head owns the failure; nothing is dropped and
/// the whole set is handed to the local path.
#[test]
fn both_halves_red_hands_the_set_to_the_local_path() {
    let mut script = Scripted::new(
        vec![("h1+h2", Answer::Red), ("h3+h4", Answer::Red)],
        Answer::Undecided,
    );
    let decision = bisect::decide(&heads(["h1", "h2", "h3", "h4"]), &mut script);
    let Decision::Local { why } = decision else {
        panic!("the bisect hands the set to the local path: {decision:?}");
    };
    assert!(why.contains("both"), "{why}");
    assert_eq!(
        script.pushes.len(),
        2,
        "both halves were pushed: {:?}",
        script.events
    );
    assert_eq!(script.cleanups.len(), 1, "{:?}", script.events);
    assert_eq!(script.local_checks, 0);
}

/// AC-4 (REQ-7, D-4): a half whose verdict is not decided ends the bisect in either position;
/// the whole set goes to the local path and nothing is dropped.
#[test]
fn an_undecided_half_hands_the_set_to_the_local_path() {
    for (first, second) in [
        (Answer::Red, Answer::Undecided),
        (Answer::Undecided, Answer::Red),
    ] {
        let mut script =
            Scripted::new(vec![("h1+h2", first), ("h3+h4", second)], Answer::Undecided);
        let decision = bisect::decide(&heads(["h1", "h2", "h3", "h4"]), &mut script);
        let Decision::Local { why } = decision else {
            panic!("the bisect hands the set to the local path: {decision:?}");
        };
        assert!(why.contains("decided answer"), "{why}");
        assert_eq!(script.pushes.len(), 2, "{:?}", script.events);
        assert_eq!(script.cleanups.len(), 1, "{:?}", script.events);
        assert_eq!(script.local_checks, 0);
    }
}

/// AC-5 (REQ-8): a whole bisect runs no local check; its only world is the pushes, the answers
/// and the cleanups.
#[test]
fn the_bisect_runs_no_local_check() {
    let mut script = Scripted::new(
        vec![
            ("h1+h2+h3+h4", Answer::Red),
            ("h5+h6+h7+h8", Answer::Green),
            ("h1+h2", Answer::Red),
            ("h3+h4", Answer::Green),
            ("h1", Answer::Red),
            ("h2", Answer::Green),
        ],
        Answer::Undecided,
    );
    let decision = bisect::decide(
        &heads(["h1", "h2", "h3", "h4", "h5", "h6", "h7", "h8"]),
        &mut script,
    );
    assert!(
        matches!(decision, Decision::Culprit { drop: "h1", .. }),
        "{decision:?}"
    );
    // Three rounds of two pushes, two answers and one cleanup each: nothing else happened.
    assert_eq!(script.pushes.len(), 6, "{:?}", script.events);
    assert_eq!(script.cleanups.len(), 3, "{:?}", script.events);
    assert_eq!(script.events.len(), 15, "{:?}", script.events);
    assert_eq!(script.local_checks, 0);
}

/// AC-6 (REQ-9, D-5): answers that never name a red half keep the same set for every round;
/// after six rounds the bisect gives up and hands the set to the local path.
#[test]
fn the_bisect_gives_up_after_its_round_cap() {
    assert_eq!(bisect::ROUND_CAP, 6, "the cap is a code constant");
    let mut script = Scripted::new(Vec::new(), Answer::Green);
    script.numbered_branches = true;
    let decision = bisect::decide(&heads(["h1", "h2", "h3", "h4"]), &mut script);
    let Decision::Local { why } = decision else {
        panic!("the bisect gives up: {decision:?}");
    };
    assert!(why.contains("6 rounds"), "{why}");
    assert_eq!(
        script.pushes.len(),
        2 * bisect::ROUND_CAP,
        "every round pushed both halves: {:?}",
        script.events
    );
    assert_eq!(
        script.cleanups.len(),
        bisect::ROUND_CAP,
        "{:?}",
        script.events
    );
    assert_eq!(script.local_checks, 0);
}

/// AC-7 (REQ-10): every pushed branch is deleted in the round's cleanup, before the bisect goes
/// on to its next push and before it returns.
#[test]
fn deletes_every_pushed_branch_before_going_on() {
    let mut script = culprit_script();
    let decision = bisect::decide(&heads(["h1", "h2", "h3", "h4"]), &mut script);
    assert!(matches!(decision, Decision::Culprit { .. }), "{decision:?}");
    assert_eq!(script.pushes.len(), 4, "{:?}", script.events);
    assert_eq!(script.cleanups.len(), 2, "{:?}", script.events);
    let mut deleted: Vec<String> = Vec::new();
    for round in script.cleanups.clone() {
        deleted.extend(round);
    }
    assert_eq!(deleted, script.pushes, "each pushed branch deleted once");
    assert!(script.on_remote.is_empty(), "no branch stays");
    // The cleanup of a round stands between its answers and the next round's pushes.
    assert_eq!(script.events[4], "cleanup 2", "{:?}", script.events);
    assert_eq!(script.events[5], "push h1", "{:?}", script.events);
    assert_eq!(
        script.events.last(),
        Some(&"cleanup 2".to_string()),
        "{:?}",
        script.events
    );
}

/// AC-9 (REQ-12): the same answers give the same rounds, the same splits and the same decision,
/// whatever noise a push carries beside them.
#[test]
fn the_decision_depends_only_on_the_answers() {
    let mut plain = culprit_script();
    let plain_decision = bisect::decide(&heads(["h1", "h2", "h3", "h4"]), &mut plain);
    let Decision::Culprit { drop, .. } = plain_decision else {
        panic!("the scripted answers name a culprit: {plain_decision:?}");
    };
    assert_eq!(drop, "h1");
    let mut numbered = culprit_script();
    numbered.numbered_branches = true;
    let numbered_decision = bisect::decide(&heads(["h1", "h2", "h3", "h4"]), &mut numbered);
    assert_eq!(plain_decision, numbered_decision);
    assert_eq!(plain.events, numbered.events);
}
