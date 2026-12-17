//! The triage of a failed join check (SPEC-20261211-land-batch-triage): when the check of a set
//! of heads fails, the batch asks the failing tests which head caused them before it halves the
//! set and runs the whole delta again.
//!
//! 1. The failing tests are sorted: a test whose own output names the machine (the disk floor of
//!    `audit-prep`) is no verdict on any head ([`check::machine_failures`]). A run whose failures
//!    are all of that kind stops the batch (`check_environment`) and drops nobody (REQ-2).
//! 2. The test binaries of the head failures are run, and only those, on the join of each head
//!    alone: a head that fails one of the join's failing tests alone is dropped with
//!    `check_failed_alone` (REQ-4, REQ-6).
//! 3. A test that no head fails alone fails only together: the same binaries run on the join of
//!    each pair of the remaining heads, and the later head of the leader's order of a failing pair
//!    is dropped with `check_failed_together` (REQ-7).
//! 4. Nothing named, a probe that cannot run, a log that does not name its tests: the rule that
//!    holds today (the one-head estimate from the files of the failing tests, else halving)
//!    goes on, and the answer says why (REQ-5, REQ-8, REQ-9).
//!
//! A probe runs the targets of the failing tests only, so it is evidence for a drop and never
//! for a landing: the heads that are left land only after the join check of the delta rule
//! (REQ-10, D-5). The probes run one after another in the batch's private worktree, which each
//! probe moves to its join so that the build folder carries over: a nested run shares the slot of
//! the batch (`heavy_slot` REQ-5), so a second worktree would add a cold build and no capacity.

use super::{check, join, Checker, Item};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

type Test = (String, String);

/// What the triage found.
pub(super) enum Outcome {
    /// A probe met the machine, not a head: the batch stops and drops nobody.
    Environment { why: String, record: Value },
    /// Heads the probes dropped, each with its reason; the rest of the set is checked again.
    Named {
        drops: Vec<(Item, String)>,
        record: Value,
    },
    /// No head was named: today's rule goes on. `record` says why.
    Fallback { record: Value },
    /// Every head fails the same tests alone, and nothing else fails: the cause is the tip or
    /// the join, not a head, so nobody is dropped and the batch stops
    /// (SPEC-20261214-land-gate-precompile REQ-11).
    Everywhere { tests: Vec<Test>, record: Value },
}

/// The names of tests as the answer shows them: `<binary> <test>`, at most [`SHOWN`].
pub(super) fn show(tests: &[Test]) -> Vec<String> {
    tests
        .iter()
        .take(SHOWN)
        .map(|(b, t)| format!("{b} {t}"))
        .chain((tests.len() > SHOWN).then(|| format!("... {} more", tests.len() - SHOWN)))
        .collect()
}

const SHOWN: usize = 12;

/// Sorts the failing tests of the failed run whose text is `text`, and finds the heads of `set`
/// that caused them. `tip` is the tip the set was joined on; `number` numbers the probe logs.
#[allow(clippy::too_many_arguments)]
pub(super) fn triage(
    checker: &mut Checker<'_>,
    project: &Path,
    session: Option<&str>,
    branch: &str,
    check_cmd: Option<&Path>,
    tip: &str,
    set: &[Item],
    text: &str,
    number: usize,
) -> Outcome {
    let began = Instant::now();
    let failed = check::failed_tests(text);
    let machine = check::machine_failures(text, &failed);
    let heads: Vec<Test> = failed
        .iter()
        .filter(|t| !machine.contains(t))
        .cloned()
        .collect();
    let mut record = json!({
        "failed": show(&failed),
        "machine": show(&machine),
        "probes": [],
    });
    let finish = |record: &mut Value, began: Instant| {
        record["seconds"] = json!(began.elapsed().as_secs());
    };
    // The batch stopped already when every failure named the machine (REQ-2); what is left here
    // is a head failure or a log that names no test.
    let fallback = |mut record: Value, why: String| {
        finish(&mut record, began);
        record["fallback"] = json!(why);
        Outcome::Fallback { record }
    };
    if heads.is_empty() {
        return fallback(record, "the log names no failing test".to_string());
    }
    if heads.len() > MAX_FAILED {
        return fallback(
            record,
            format!("{} failing tests: the failure is wide", heads.len()),
        );
    }
    let Some(targets) = check::probe_targets(&heads) else {
        return fallback(
            record,
            "a failing test belongs to a test binary the probe cannot name".to_string(),
        );
    };
    let mut seq = number * 100;
    let mut probes: Vec<Value> = Vec::new();

    // REQ-4: each head alone.
    let mut alone: Vec<(usize, Vec<Test>)> = Vec::new();
    for (n, item) in set.iter().enumerate() {
        seq += 1;
        match probe(
            checker,
            project,
            session,
            branch,
            check_cmd,
            tip,
            &[item],
            &targets,
            seq,
        ) {
            Err(why) => {
                record["probes"] = json!(probes);
                return fallback(record, format!("probe of {} cannot run: {why}", item.name));
            }
            Ok(p) => {
                let hit: Vec<Test> = heads
                    .iter()
                    .filter(|t| p.failed.contains(t))
                    .cloned()
                    .collect();
                probes.push(json!({
                    "heads": [item.name], "exit": p.exit, "failed": show(&p.failed),
                    "machine": show(&p.machine),
                }));
                if p.exit != 0 && p.failed.is_empty() && !p.machine.is_empty() {
                    // The probe itself met the machine: no verdict on the head it ran.
                    record["probes"] = json!(probes);
                    finish(&mut record, began);
                    record["stopped"] = json!("check_environment");
                    return Outcome::Environment {
                        why: format!(
                            "the probe of {} says `{}`: the machine, not a head, failed it, so no \
                             head is dropped and nothing landed",
                            item.name,
                            check::MACHINE_TEXT
                        ),
                        record,
                    };
                }
                if !hit.is_empty() {
                    alone.push((n, hit));
                }
            }
        }
    }
    // REQ-11, REQ-12: a test that every head of the set fails alone is no head's: it is left out
    // of the heads' reasons and of the pair stage, and where nothing else fails the batch stops.
    let shared: Vec<Test> = if set.len() >= 2 {
        heads
            .iter()
            .filter(|t| {
                (0..set.len()).all(|n| alone.iter().any(|(m, hit)| *m == n && hit.contains(*t)))
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    // REQ-2 (SPEC-20261216-landing-ledger-rules): every head fails the same non-empty tests on
    // its own join while the join still fails more than that set. The shared failure follows the
    // set, and the residue is what fails only together: no probe names a head for the stop, so
    // the batch stops with `check_environment` and drops nobody. Where the shared set exhausts
    // the join's failures the stop stays `check_failed_everywhere` (below,
    // SPEC-20261214-land-gate-precompile REQ-12).
    // @cc:careful `shared` names a test only when every head of the set fails it alone, so a
    // non-empty `shared` means `alone` holds one hit per head and every hit holds `shared`;
    // equal lengths mean the solo sets are identical, not merely overlapping. This check reads
    // the raw hits and must stay ahead of the strip, which erases them.
    if !shared.is_empty()
        && shared.len() < heads.len()
        && alone.iter().all(|(_, hit)| hit.len() == shared.len())
    {
        record["probes"] = json!(probes);
        finish(&mut record, began);
        record["shared"] = json!(show(&shared));
        record["stopped"] = json!("check_environment");
        return Outcome::Environment {
            why: format!(
                "every head of the set fails the same tests on its own join ({}), and the join \
                 holds {} failing test{} beyond that shared set: the shared failure follows the \
                 set, not a head, so no head is dropped and nothing landed; fix the failing \
                 tests, then run the batch again",
                show(&shared).join(", "),
                heads.len() - shared.len(),
                if heads.len() - shared.len() == 1 {
                    ""
                } else {
                    "s"
                },
            ),
            record,
        };
    }
    for (_, hit) in alone.iter_mut() {
        hit.retain(|t| !shared.contains(t));
    }
    alone.retain(|(_, hit)| !hit.is_empty());
    if !shared.is_empty() && shared.len() == heads.len() {
        record["probes"] = json!(probes);
        finish(&mut record, began);
        record["shared"] = json!(show(&shared));
        record["stopped"] = json!("check_failed_everywhere");
        return Outcome::Everywhere {
            tests: shared,
            record,
        };
    }
    let mut drops: Vec<(Item, String)> = Vec::new();
    let mut dropped: BTreeSet<usize> = BTreeSet::new();
    let mut explained: BTreeSet<Test> = shared.iter().cloned().collect();
    for (n, hit) in &alone {
        dropped.insert(*n);
        explained.extend(hit.iter().cloned());
        drops.push((
            set[*n].clone(),
            format!(
                "check_failed_alone: {} failed on the join of this head alone",
                show(hit).join(", ")
            ),
        ));
    }

    // REQ-7: what no head fails alone fails only together.
    let together: Vec<Test> = heads
        .iter()
        .filter(|t| !explained.contains(*t))
        .cloned()
        .collect();
    if !together.is_empty() {
        let left: Vec<usize> = (0..set.len()).filter(|n| !dropped.contains(n)).collect();
        if let Some(pair_targets) = check::probe_targets(&together) {
            'pairs: for (b, &later) in left.iter().enumerate().skip(1) {
                for &earlier in &left[..b] {
                    if dropped.contains(&earlier) || dropped.contains(&later) {
                        continue;
                    }
                    seq += 1;
                    match probe(
                        checker,
                        project,
                        session,
                        branch,
                        check_cmd,
                        tip,
                        &[&set[earlier], &set[later]],
                        &pair_targets,
                        seq,
                    ) {
                        Err(why) => {
                            record["probes"] = json!(probes);
                            return fallback_named(
                                record,
                                drops,
                                began,
                                format!("probe of a pair cannot run: {why}"),
                            );
                        }
                        Ok(p) => {
                            let hit: Vec<Test> = together
                                .iter()
                                .filter(|t| p.failed.contains(t))
                                .cloned()
                                .collect();
                            probes.push(json!({
                                "heads": [set[earlier].name, set[later].name],
                                "exit": p.exit, "failed": show(&p.failed),
                                "machine": show(&p.machine),
                            }));
                            if !hit.is_empty() {
                                dropped.insert(later);
                                drops.push((
                                    set[later].clone(),
                                    format!(
                                        "check_failed_together: {} failed on the join of this \
                                         head with {} and on neither head alone",
                                        show(&hit).join(", "),
                                        set[earlier].name
                                    ),
                                ));
                                continue 'pairs;
                            }
                        }
                    }
                }
            }
        }
    }
    record["probes"] = json!(probes);
    finish(&mut record, began);
    if drops.is_empty() {
        return fallback(
            record,
            "no probe failed a failing test of the join".to_string(),
        );
    }
    record["dropped"] = json!(drops
        .iter()
        .map(|(i, _)| i.name.clone())
        .collect::<Vec<_>>());
    Outcome::Named { drops, record }
}

/// A pair probe that cannot run after some heads were already named alone: those drops stand,
/// the rest of the set is checked again, and the answer says why the pairs were not probed.
fn fallback_named(
    mut record: Value,
    drops: Vec<(Item, String)>,
    began: Instant,
    why: String,
) -> Outcome {
    record["seconds"] = json!(began.elapsed().as_secs());
    record["fallback"] = json!(why);
    if drops.is_empty() {
        return Outcome::Fallback { record };
    }
    record["dropped"] = json!(drops
        .iter()
        .map(|(i, _)| i.name.clone())
        .collect::<Vec<_>>());
    Outcome::Named { drops, record }
}

/// The most failing tests the triage reads: a log that fails more says the failure is wide.
const MAX_FAILED: usize = 64;

/// One probe: the result of the test binaries on the join of the given heads.
struct Probed {
    exit: i32,
    /// The failing tests that are head failures.
    failed: Vec<Test>,
    /// The failing tests whose output names the machine.
    machine: Vec<Test>,
}

/// Runs `targets` on the join of `items` (in the order given) onto `tip`, in the private worktree
/// of the batch.
#[allow(clippy::too_many_arguments)]
fn probe(
    checker: &mut Checker<'_>,
    project: &Path,
    session: Option<&str>,
    branch: &str,
    check_cmd: Option<&Path>,
    tip: &str,
    items: &[&Item],
    targets: &BTreeSet<String>,
    seq: usize,
) -> Result<Probed, String> {
    let owned: Vec<Item> = items.iter().map(|i| (*i).clone()).collect();
    let (cands, bad) = join(project, session, branch, tip, &owned)?;
    if let Some((item, why)) = bad.first() {
        return Err(format!("{} cannot be joined: {why}", item.name));
    }
    if cands.is_empty() {
        return Err("nothing to join".to_string());
    }
    // The probe runs on the end of the chain that moves the tip, as the batch's own check does: a
    // head the tip already holds never ends it (SPEC-20261213-land-queue-tip-only REQ-6).
    let commit = super::chain_end(project, tip, &cands);
    let run = checker.probe(check_cmd, tip, &commit, seq, targets)?;
    let failed_all = check::failed_tests(&run.text);
    let machine = check::machine_failures(&run.text, &failed_all);
    let failed = failed_all
        .iter()
        .filter(|t| !machine.contains(t))
        .cloned()
        .collect();
    Ok(Probed {
        exit: run.exit,
        failed,
        machine,
    })
}
