//! The bisect of a red landing batch over the GitHub gate's answers
//! (SPEC-20261216-land-gate-github-bisect). The decision lives here as a pure function over a
//! [`GateAnswers`] provider (D-1): the set each round splits, the answers it waits for and the
//! round it stops on depend on nothing but the gate answers (REQ-12), so the tests script the
//! provider and the real one in the batch wraps the GitHub attempts.
//!
//! One round (REQ-1): the set is split once into two halves in landing order, both halves are
//! pushed before either answer is awaited (D-2), both answers are read, and every branch pushed
//! is deleted before the next round (REQ-10). Exactly one red half continues the bisect with
//! that half (REQ-3); a set of one head is the culprit, which the caller drops and whose rest
//! re-joins in the same batch run (REQ-4, REQ-5). Both halves red means no head owns the
//! failure: the set goes to the local path without a drop (REQ-6, D-3). A half that gives no
//! decided answer — an unanswered run, or a push that got no answer, a join that does not
//! compile being never pushed (D-6) — hands the whole set to the local path (REQ-7, D-4). Both
//! halves green under a red parent contradict the parent's answer: the round counts and the
//! same set is asked again, until the round cap hands the set to the local path (REQ-9, D-5).
//! No local check runs for a verdict (REQ-8): the only local work is the provider's precompile
//! before a push and its cleanup.

/// The most rounds a bisect runs before it hands the set to the local path (REQ-9, D-5): the
/// log2 of the batch's eight-head maximum is 3, and the cap stops an anomalous answer too.
pub const ROUND_CAP: usize = 6;

/// What one half's gate answer is (REQ-2): only a Green or Red verdict decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Green,
    Red,
    /// No decided answer: the run was unanswered or unusable, or the half was never pushed.
    Undecided,
}

/// What the bisect decides for the batch (REQ-3 to REQ-7, REQ-9).
#[derive(Clone, Debug, PartialEq)]
pub enum Decision<T> {
    /// One head is the culprit: the caller drops it through the `card.gate_red` record and
    /// re-joins `land` — the original set without it, in landing order — in the same batch run
    /// (REQ-4, REQ-5).
    Culprit { drop: T, why: String, land: Vec<T> },
    /// No single culprit: the whole original set goes to the existing local path unchanged
    /// (REQ-6, REQ-7, REQ-9), and `why` says what the bisect saw.
    Local { why: String },
}

/// The gate the bisect asks. The driver calls the methods in a fixed order per round: `push`
/// for each half in split order, then `answer` for each half in the same order, then `cleanup`.
/// No local check runs for a verdict (REQ-8): `push` precompiles the join it pushes, `cleanup`
/// deletes the branches, and nothing else runs here. `cleanup` runs after every round, so no
/// branch a push left survives into the next round or out of the bisect (REQ-10).
pub trait GateAnswers<T> {
    /// Builds and pushes the half's join branch, or reuses the branch that is on the remote.
    /// `Err` names why no run can answer for this half — a join that does not compile is never
    /// pushed (D-6) — and the driver treats it as an undecided half (REQ-7).
    fn push(&mut self, half: &[T]) -> std::result::Result<(), String>;
    /// The gate answer of the half whose `push` returned `Ok`, asked in push order (D-2).
    fn answer(&mut self, half: &[T]) -> Answer;
    /// Deletes every branch pushed so far, before the batch goes on (REQ-10).
    fn cleanup(&mut self);
}

/// Runs the bisect over `heads` — in landing order — against `gate` (REQ-1 to REQ-9).
pub fn decide<T: Clone>(heads: &[T], gate: &mut dyn GateAnswers<T>) -> Decision<T> {
    let original: Vec<T> = heads.to_vec();
    // The set as positions in `original`, so the split never needs an ordering bound on T.
    let mut set: Vec<usize> = (0..original.len()).collect();
    let mut rounds = 0usize;
    loop {
        if set.len() <= 1 {
            if set.is_empty() {
                return Decision::Local {
                    why: "the batch set holds no head for the bisect".to_string(),
                };
            }
            let mut land = original.clone();
            land.remove(set[0]);
            return Decision::Culprit {
                drop: original[set[0]].clone(),
                why: "check_failed_bisect: the GitHub gate answered red on every join that \
                      keeps this head"
                    .to_string(),
                land,
            };
        }
        rounds += 1;
        if rounds > ROUND_CAP {
            // No branch is on the remote here: cleanup ran after every round, so the bisect
            // hands the set over as it is (REQ-10).
            return Decision::Local {
                why: format!(
                    "the GitHub bisect spent its {ROUND_CAP} rounds on answers that name no \
                     single head: the local path decides"
                ),
            };
        }
        let mid = set.len().div_ceil(2);
        let (first_set, second_set) = (&set[..mid], &set[mid..]);
        let half = |idx: &[usize]| idx.iter().map(|&i| original[i].clone()).collect::<Vec<_>>();
        let (first_half, second_half) = (half(first_set), half(second_set));
        // Both halves are pushed before either answer is awaited (D-2); a half that got no
        // answer ends the bisect, as an undecided half does (REQ-7).
        if gate.push(&first_half).is_err() || gate.push(&second_half).is_err() {
            gate.cleanup();
            return Decision::Local {
                why: "a half join of the GitHub bisect got no answer, so no culprit can be \
                      named: the local path decides"
                    .to_string(),
            };
        }
        let (first, second) = (gate.answer(&first_half), gate.answer(&second_half));
        // Every branch pushed is deleted before the bisect goes on (REQ-10).
        gate.cleanup();
        let narrowed = match (first, second) {
            (Answer::Red, Answer::Green) => Some(first_set.to_vec()),
            (Answer::Green, Answer::Red) => Some(second_set.to_vec()),
            (Answer::Red, Answer::Red) => {
                return Decision::Local {
                    why: "both halves of the GitHub bisect ended red, so the cause is not one \
                          head: the local path decides without a drop"
                        .to_string(),
                }
            }
            (Answer::Undecided, _) | (_, Answer::Undecided) => {
                return Decision::Local {
                    why: "a half of the GitHub bisect gave no decided answer: the local path \
                          decides"
                        .to_string(),
                }
            }
            // Both green under a red parent contradict the parent's answer: the same set is
            // asked again, and the cap above ends such an anomaly (REQ-9, D-5).
            (Answer::Green, Answer::Green) => None,
        };
        if let Some(next) = narrowed {
            set = next;
        }
    }
}
