//! What open cards change in common, and whether their heads merge
//! (SPEC-20261209-card-overlap-merge-tree).
//!
//! `card review` gives a card's write scope back, so the overlaps of a take and a scope (the
//! reservations of other cards) never name a card that waits for its review or its landing, though
//! its branch holds the files it changed. This module reads those files from the branches instead:
//! the files each open card (`active` or `review`) changed since its merge base with the
//! integration branch, the files two cards both changed, and the merge judgment of each pair by
//! `git merge-tree --write-tree`. The judgment is advice: nothing here refuses a take, a scope or a
//! landing (SPEC D-2).
//!
//! The command writes no ref, no ledger row, no index and no work tree. `git merge-tree` creates
//! unreferenced tree objects, as the join of a batch does; `git gc` removes them.

use super::command::ABSENT_HINT;
use super::dispatch::checked_scope;
use super::input;
use super::landed;
use super::take_scope;
use super::timeline::WAIT;
use crate::landcore;
use crate::ledger::{self, LedgerError};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

fn refused(why: impl std::fmt::Display) -> String {
    format!("card overlap refused: {why}")
}

fn db(e: rusqlite::Error) -> String {
    LedgerError::from(e).to_string()
}

/// What `card overlap` was given.
pub struct OverlapRequest<'a> {
    /// The paths of a card that has not started: the open cards that changed files they cover.
    /// Empty for the overlap of the open cards among themselves.
    pub paths: &'a [String],
}

/// One card that is `active` or in `review`, with the branch its live reservation names.
#[derive(Debug, Clone)]
struct OpenCard {
    card_id: i64,
    state: String,
    branch: Option<String>,
    /// The time of its newest `card.review` event.
    review_at: Option<i64>,
}

/// The cards in `active` or `review` with the branch of the reservation that holds each now (the
/// statuses of `reservation::ACTIVE_STATUSES`), in card order.
const OPEN_CARDS_SQL: &str = "SELECT c.card_id, c.state, r.branch, \
    (SELECT max(e.at) FROM event e WHERE e.card_id = c.card_id AND e.kind = 'card.review') \
    FROM card c LEFT JOIN reservation r ON r.card_id = c.card_id \
    AND r.status IN ('held','expired_candidate','held_for_review') \
    WHERE c.state IN ('active','review') ORDER BY c.card_id";

fn open_cards(conn: &Connection) -> Result<Vec<OpenCard>> {
    let mut stmt = conn.prepare(OPEN_CARDS_SQL).map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(OpenCard {
                card_id: r.get(0)?,
                state: r.get(1)?,
                branch: r.get(2)?,
                review_at: r.get(3)?,
            })
        })
        .map_err(db)?;
    rows.collect::<std::result::Result<Vec<_>, _>>().map_err(db)
}

/// What a card's branch holds.
#[derive(Debug, Clone)]
enum Reading {
    /// The commit of the branch and the files it changed since its merge base with the tip.
    Read { head: String, files: Vec<String> },
    /// Why the branch could not be read (REQ-2).
    Unjudged(String),
}

/// The head of `branch` and the files it changed since its merge base with `tip` (REQ-1).
fn read_branch(project: &Path, tip: &str, branch: &str) -> Reading {
    let full = match landed::branch_ref(branch) {
        Ok(full) => full,
        Err(why) => return Reading::Unjudged(why),
    };
    let head = match landcore::verify(project, &format!("{full}^{{commit}}")) {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Ok(_) => return Reading::Unjudged(format!("the branch {branch} does not exist")),
        Err(why) => return Reading::Unjudged(why),
    };
    read_head(project, tip, &head, &format!("the branch {branch}"))
}

/// The files the commit `head` changed since its merge base with `tip`; `what` names the head in
/// the reasons. A head that names no commit is unjudged.
fn read_head(project: &Path, tip: &str, head: &str, what: &str) -> Reading {
    let head = match landcore::verify(project, &format!("{head}^{{commit}}")) {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Ok(_) => return Reading::Unjudged(format!("{what} names no commit")),
        Err(why) => return Reading::Unjudged(why),
    };
    let base = match landcore::merge_base_text(project, tip, &head) {
        Ok(base) => base.trim().to_string(),
        Err(_) => {
            return Reading::Unjudged(format!(
                "{what} has no merge base with the integration branch"
            ))
        }
    };
    match landcore::changed_names(project, &base, &head) {
        Ok(text) => Reading::Read {
            head,
            files: text
                .split('\0')
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect(),
        },
        Err(why) => Reading::Unjudged(why),
    }
}

/// What `git merge-tree --write-tree` says of two commits (REQ-4, REQ-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Merge {
    Clean,
    /// The paths that conflict; empty when git named none.
    Conflict(Vec<String>),
    /// Git ended with a status other than 0 and 1, or could not run.
    Unjudged(String),
}

/// The merge judgment of `first` and `second`: status 0 is clean, 1 is a conflict with the paths
/// of its conflicted file info, any other status is unjudged with git's first line.
pub(crate) fn judge_merge(project: &Path, first: &str, second: &str) -> Merge {
    let out = match landcore::merge_tree_names(project, first, second) {
        Ok(out) => out,
        Err(why) => return Merge::Unjudged(why),
    };
    match out.status.code() {
        Some(0) => Merge::Clean,
        Some(1) => Merge::Conflict(conflict_paths(&String::from_utf8_lossy(&out.stdout))),
        other => {
            let err = String::from_utf8_lossy(&out.stderr);
            let line = err.lines().next().unwrap_or("").trim();
            let status = other.map_or("a signal".to_string(), |c| c.to_string());
            Merge::Unjudged(format!("git merge-tree ended with status {status}: {line}"))
        }
    }
}

/// The paths of a `--name-only` merge-tree answer: the lines after the tree id, up to the first
/// empty line, one file name each (git names a file once however many stages conflict, and quotes
/// a name with unusual characters, which is shown as git printed it).
fn conflict_paths(stdout: &str) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for line in stdout.lines().skip(1) {
        if line.is_empty() {
            break;
        }
        if !paths.iter().any(|p| p == line) {
            paths.push(line.to_string());
        }
    }
    paths
}

/// The files `files` and `others` both hold, sorted.
fn common_files(files: &[String], others: &[String]) -> Vec<String> {
    let mut same: Vec<String> = files
        .iter()
        .filter(|f| others.contains(f))
        .cloned()
        .collect();
    same.sort();
    same.dedup();
    same
}

fn merge_json(merge: &Merge) -> (&'static str, Vec<String>, Option<String>) {
    match merge {
        Merge::Clean => ("clean", Vec::new(), None),
        Merge::Conflict(paths) => ("conflict", paths.clone(), None),
        Merge::Unjudged(why) => ("unjudged", Vec::new(), Some(why.clone())),
    }
}

/// The rank of a state in the landing order: a card in review waits with a fixed head, an active
/// card still moves.
fn rank(state: &str) -> u8 {
    u8::from(state != "review")
}

/// `card overlap [--paths <p>,…]`. Reads only.
pub fn overlap(project: &Path, home: &Path, req: &OverlapRequest<'_>) -> Result<Value> {
    let patterns = if req.paths.is_empty() {
        Vec::new()
    } else {
        checked_scope("overlap", req.paths)?
    };
    let branch = landed::integration_branch(project).map_err(refused)?;
    let tip = landed::tip_of(project, &branch).map_err(refused)?;
    let id = ledger::command::project_id_of(project)?;
    let cards = {
        let ledger = ledger::open::open_read_only_within(home, &id, WAIT).map_err(|e| match e {
            LedgerError::Absent => ABSENT_HINT.to_string(),
            other => other.to_string(),
        })?;
        let tx = ledger.conn().unchecked_transaction().map_err(db)?;
        let cards = open_cards(&tx)?;
        tx.finish().map_err(db)?;
        cards
    };
    let readings: Vec<(OpenCard, Reading)> = cards
        .into_iter()
        .map(|card| {
            let reading = match &card.branch {
                Some(branch) => read_branch(project, &tip, branch),
                None => Reading::Unjudged("the card has no live reservation branch".to_string()),
            };
            (card, reading)
        })
        .collect();
    let shared = take_scope::shared_files(project);
    let mut answer = json!({
        "action": "overlap", "project_id": id, "branch": branch, "tip": tip,
        "cards": cards_json(&readings), "writes": false,
    });
    if !patterns.is_empty() {
        answer["paths"] = json!(patterns);
        answer["matches"] = matches_json(&readings, &patterns);
        return Ok(answer);
    }
    let (pairs, order) = pairs_and_order(project, &readings, &shared);
    answer["pairs"] = json!(pairs);
    answer["order"] = json!(order);
    Ok(answer)
}

fn cards_json(readings: &[(OpenCard, Reading)]) -> Value {
    Value::Array(
        readings
            .iter()
            .map(|(card, reading)| {
                let mut entry = json!({
                    "card": input::card_name(card.card_id),
                    "state": card.state,
                    "branch": card.branch,
                });
                match reading {
                    Reading::Read { head, files } => {
                        entry["head"] = json!(head);
                        entry["changed"] = json!(files);
                    }
                    Reading::Unjudged(why) => entry["unjudged"] = json!(why),
                }
                entry
            })
            .collect(),
    )
}

/// The open cards with the files their branch changed that `patterns` cover (REQ-7).
fn matches_json(readings: &[(OpenCard, Reading)], patterns: &[String]) -> Value {
    let mut out = Vec::new();
    for (card, reading) in readings {
        let Reading::Read { files, .. } = reading else {
            continue;
        };
        let covered: Vec<&String> = files
            .iter()
            .filter(|f| patterns.iter().any(|p| crate::scope::overlap(p, f)))
            .collect();
        if !covered.is_empty() {
            out.push(json!({
                "card": input::card_name(card.card_id), "state": card.state, "files": covered,
            }));
        }
    }
    Value::Array(out)
}

/// The pairs of open cards that changed a file in common or that conflict or could not be judged,
/// and the landing order of the cards in them (REQ-3, REQ-4, REQ-6).
fn pairs_and_order(
    project: &Path,
    readings: &[(OpenCard, Reading)],
    shared: &[String],
) -> (Vec<Value>, Vec<Value>) {
    let mut pairs = Vec::new();
    // The card numbers in a pair, and for each later card the earlier cards it pairs with.
    let mut paired: Vec<(i64, i64)> = Vec::new();
    for (i, (a, ra)) in readings.iter().enumerate() {
        for (b, rb) in &readings[i + 1..] {
            let (
                Reading::Read {
                    head: ha,
                    files: fa,
                },
                Reading::Read {
                    head: hb,
                    files: fb,
                },
            ) = (ra, rb)
            else {
                continue;
            };
            let same = common_files(fa, fb);
            let merge = judge_merge(project, ha, hb);
            if same.is_empty() && matches!(merge, Merge::Clean | Merge::Unjudged(_)) {
                continue;
            }
            let marked: Vec<&String> = same
                .iter()
                .filter(|f| take_scope::shared_overlap(shared, f).is_some())
                .collect();
            let (word, paths, why) = merge_json(&merge);
            let mut entry = json!({
                "a": input::card_name(a.card_id), "b": input::card_name(b.card_id),
                "same": same, "shared": marked, "merge": word,
            });
            if word == "conflict" {
                entry["conflict_paths"] = json!(paths);
            }
            if let Some(why) = why {
                entry["reason"] = json!(why);
            }
            pairs.push(entry);
            paired.push((a.card_id, b.card_id));
        }
    }
    let mut ordered: Vec<&OpenCard> = readings
        .iter()
        .map(|(card, _)| card)
        .filter(|card| {
            paired
                .iter()
                .any(|(x, y)| *x == card.card_id || *y == card.card_id)
        })
        .collect();
    ordered.sort_by_key(|c| (rank(&c.state), c.review_at.unwrap_or(i64::MAX), c.card_id));
    let mut order = Vec::new();
    for (at, card) in ordered.iter().enumerate() {
        let after: Vec<String> = ordered[..at]
            .iter()
            .filter(|earlier| {
                paired.iter().any(|(x, y)| {
                    (*x == card.card_id && *y == earlier.card_id)
                        || (*y == card.card_id && *x == earlier.card_id)
                })
            })
            .map(|earlier| input::card_name(earlier.card_id))
            .collect();
        order.push(json!({
            "card": input::card_name(card.card_id), "state": card.state, "land_after": after,
        }));
    }
    (pairs, order)
}

/// The entries of one waiting head against the other waiting heads (SPEC-20261218-land-overlap-
/// notice REQ-1, REQ-2, REQ-8): one entry per other card whose merge with `own` conflicts, that
/// changed a file `own` changed, or that cannot be judged: `{card, head, same, merge, conflict_paths?,
/// reason?}`. A card that merges cleanly and shares no file is left out. Advice only: nothing here
/// fails, and a head that cannot be read is named `unjudged` with the reason.
pub fn head_pairs(
    project: &Path,
    tip: &str,
    own: (&str, &str),
    others: &[(String, String)],
) -> Vec<Value> {
    let own_reading = read_head(project, tip, own.1, &format!("the head of {}", own.0));
    let mut out = Vec::new();
    for (card, head) in others {
        let unjudged = |why: &str| {
            json!({
                "card": card, "head": head, "same": Vec::<String>::new(),
                "merge": "unjudged", "reason": why,
            })
        };
        let other_reading = read_head(project, tip, head, &format!("the head of {card}"));
        let (own_head, own_files, other_head, other_files) = match (&own_reading, &other_reading) {
            (Reading::Unjudged(why), _) | (_, Reading::Unjudged(why)) => {
                out.push(unjudged(why));
                continue;
            }
            (
                Reading::Read {
                    head: own_head,
                    files: own_files,
                },
                Reading::Read {
                    head: other_head,
                    files: other_files,
                },
            ) => (own_head, own_files, other_head, other_files),
        };
        let same = common_files(own_files, other_files);
        let merge = judge_merge(project, own_head, other_head);
        if same.is_empty() && matches!(merge, Merge::Clean) {
            continue;
        }
        let (word, paths, why) = merge_json(&merge);
        let mut entry = json!({"card": card, "head": head, "same": same, "merge": word});
        if word == "conflict" {
            entry["conflict_paths"] = json!(paths);
        }
        if let Some(why) = why {
            entry["reason"] = json!(why);
        }
        out.push(entry);
    }
    out
}

/// The heads of a queue (card and head, in queue order) that stay and the heads that leave
/// (SPEC-20261218-land-overlap-notice REQ-3 to REQ-5): a head leaves when its merge with a head
/// kept before it conflicts. The indexes of the kept heads come first, then one entry per head
/// left out: `{card, head, reason, land_after, conflict_paths, next}`. A pair that cannot be
/// judged keeps both heads; the batch still judges the join.
pub fn split_conflicting(project: &Path, queue: &[(String, String)]) -> (Vec<usize>, Vec<Value>) {
    let mut kept: Vec<usize> = Vec::new();
    let mut left_out: Vec<Value> = Vec::new();
    for (at, (card, head)) in queue.iter().enumerate() {
        let clash = kept.iter().find_map(|&earlier| {
            let (earlier_card, earlier_head) = &queue[earlier];
            match judge_merge(project, earlier_head, head) {
                // A conflict that names no path is what git answers for a head it cannot read
                // (status 1, empty answer): it is unjudged, so both heads stay.
                Merge::Conflict(paths) if !paths.is_empty() => Some((earlier_card, paths)),
                Merge::Conflict(_) | Merge::Clean | Merge::Unjudged(_) => None,
            }
        });
        let Some((earlier_card, paths)) = clash else {
            kept.push(at);
            continue;
        };
        left_out.push(json!({
            "card": card,
            "head": head,
            "reason": format!("overlap: conflicts with {earlier_card} on {}", paths.join(", ")),
            "land_after": [earlier_card],
            "conflict_paths": paths,
            "next": format!(
                "after {earlier_card} lands, join it with `moai card land {card} --head {head} \
                 --by leader --resolve-tree <tree>`"
            ),
        }));
    }
    (kept, left_out)
}

/// The `landing_overlaps` of a take and a scope: each card in review whose branch changed files
/// that `scope` covers, with those files (REQ-9). A card in review whose branch cannot be read is
/// named with the reason. Informational: a failure to read anything gives an empty list, never an
/// error, because the take or the widening it rides on has already succeeded or must not fail.
pub(super) fn landing_overlaps(
    project: &Path,
    conn: &Connection,
    card_id: i64,
    scope: &[String],
) -> Value {
    let Ok(branch) = landed::integration_branch(project) else {
        return json!([]);
    };
    let Ok(tip) = landed::tip_of(project, &branch) else {
        return json!([]);
    };
    let Ok(cards) = open_cards(conn) else {
        return json!([]);
    };
    let mut out = Vec::new();
    for card in cards
        .iter()
        .filter(|c| c.state == "review" && c.card_id != card_id)
    {
        let name = input::card_name(card.card_id);
        let Some(branch) = &card.branch else {
            continue;
        };
        match read_branch(project, &tip, branch) {
            Reading::Read { files, .. } => {
                let covered: Vec<&String> = files
                    .iter()
                    .filter(|f| scope.iter().any(|p| crate::scope::overlap(p, f)))
                    .collect();
                if !covered.is_empty() {
                    out.push(json!({"card": name, "files": covered}));
                }
            }
            Reading::Unjudged(why) => out.push(json!({"card": name, "unjudged": why})),
        }
    }
    Value::Array(out)
}

/// What a head of a batch conflicts with: the reason text `conflict: <name> and <others> both
/// change <paths>` when merging `head` onto `cursor` conflicts in named paths (REQ-10). The others
/// are the earlier heads of the batch (`joined`, name and head) and the integration tip, each
/// named when it changed one of the paths since its merge base with `head` or with the original
/// `tip`. `None` when the judgment is not a conflict with paths, so the caller keeps its own text.
pub(crate) fn conflict_reason(
    project: &Path,
    tip: &str,
    cursor: &str,
    name: &str,
    head: &str,
    joined: &[(&str, &str)],
) -> Option<String> {
    let Merge::Conflict(paths) = judge_merge(project, cursor, head) else {
        return None;
    };
    if paths.is_empty() {
        return None;
    }
    let touches = |from: &str, to: &str| -> bool {
        let Ok(base) = landcore::merge_base_text(project, from, to) else {
            return false;
        };
        landcore::changed_names(project, base.trim(), to)
            .map(|text| text.split('\0').any(|f| paths.iter().any(|p| p == f)))
            .unwrap_or(false)
    };
    let mut others: Vec<String> = joined
        .iter()
        .filter(|(_, other)| touches(tip, other))
        .map(|(other, _)| (*other).to_string())
        .collect();
    if touches(head, tip) {
        others.push("the integration tip".to_string());
    }
    if others.is_empty() {
        others.push("the heads before it".to_string());
    }
    Some(format!(
        "conflict: {name} and {} both change {}",
        others.join(" and "),
        paths.join(", ")
    ))
}

/// The files `head` changed since its merge base with `tip` that the commits the tip gained since
/// that base changed too, sorted and once each (SPEC-20261219-land-queue-auto-rejoin REQ-7, REQ-8):
/// the paths on which a clean join of the two puts a change of the tip next to a change of the
/// head. Empty when the two share no file; an error names why git could not say.
pub(crate) fn tip_shared_files(project: &Path, tip: &str, head: &str) -> Result<Vec<String>> {
    let base = landcore::merge_base_text(project, tip, head)
        .map_err(|why| format!("no merge base of the tip and {head}: {why}"))?
        .trim()
        .to_string();
    let names = |to: &str| -> Result<Vec<String>> {
        let text = landcore::changed_names(project, &base, to)?;
        Ok(text
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect())
    };
    Ok(common_files(&names(head)?, &names(tip)?))
}

/// The join judgment a `stale_base` refusal carries (REQ-11, REQ-12): `join: clean`, `join:
/// conflict in <paths>` or `join: unjudged (<why>)`, from `git merge-tree` of the tip and the
/// head, before any work tree is made.
pub(crate) fn join_note(project: &Path, tip: &str, head: &str) -> String {
    match judge_merge(project, tip, head) {
        Merge::Clean => "join: clean".to_string(),
        Merge::Conflict(paths) if paths.is_empty() => "join: conflict".to_string(),
        Merge::Conflict(paths) => format!("join: conflict in {}", paths.join(", ")),
        Merge::Unjudged(why) => format!("join: unjudged ({why})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-4: a `--name-only` merge-tree answer names each path once and stops at the empty line
    /// before the messages.
    #[test]
    fn conflict_paths_reads_the_names_only_answer() {
        let text = "0123456789abcdef0123456789abcdef01234567\n\
                    src/a.rs\n\
                    src/a.rs\n\
                    docs/has space.md\n\
                    \n\
                    CONFLICT (content): Merge conflict in src/a.rs\n";
        assert_eq!(
            conflict_paths(text),
            vec!["src/a.rs".to_string(), "docs/has space.md".to_string()]
        );
        // A clean answer is the tree id alone.
        assert!(conflict_paths("0123456789abcdef0123456789abcdef01234567\n").is_empty());
        // Nothing past the first empty line is a path.
        assert!(conflict_paths("tree\n\nnot-a-path\n").is_empty());
    }

    /// REQ-3: the files two lists hold, sorted and once.
    #[test]
    fn common_files_are_sorted_and_named_once() {
        let a: Vec<String> = ["z.rs", "a.rs", "a.rs", "only-a"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let b: Vec<String> = ["a.rs", "z.rs", "only-b"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(common_files(&a, &b), vec!["a.rs", "z.rs"]);
        assert!(common_files(&a, &[]).is_empty());
    }

    /// SPEC-20261219-land-queue-auto-rejoin REQ-7, REQ-8: the files a head and the tip both changed
    /// since their merge base, and none when each changed its own file.
    #[test]
    fn tip_shared_files_names_the_files_both_sides_changed() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        let g = |args: &[&str]| -> String {
            let mut all = vec![
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ];
            all.extend_from_slice(args);
            landcore::git_text(p, &all).unwrap().trim().to_string()
        };
        g(&["init", "-q", "-b", "main"]);
        std::fs::write(p.join("shared.txt"), "1\n2\n3\n").unwrap();
        std::fs::write(p.join("own.txt"), "x\n").unwrap();
        g(&["add", "."]);
        g(&["commit", "-q", "-m", "base"]);
        let base = g(&["rev-parse", "HEAD"]);
        g(&["checkout", "-q", "-b", "lane"]);
        std::fs::write(p.join("shared.txt"), "1\n2 lane\n3\n").unwrap();
        std::fs::write(p.join("lane-only.txt"), "y\n").unwrap();
        g(&["add", "."]);
        g(&["commit", "-q", "-m", "lane"]);
        let head = g(&["rev-parse", "HEAD"]);
        g(&["checkout", "-q", "main"]);
        std::fs::write(p.join("shared.txt"), "1\n2\n3 tip\n").unwrap();
        g(&["commit", "-q", "-a", "-m", "tip"]);
        let tip = g(&["rev-parse", "HEAD"]);
        assert_eq!(
            tip_shared_files(p, &tip, &head).unwrap(),
            vec!["shared.txt".to_string()]
        );
        // A tip that only changed another file shares nothing with the head.
        g(&["checkout", "-q", "-b", "other", &base]);
        std::fs::write(p.join("own.txt"), "z\n").unwrap();
        g(&["commit", "-q", "-a", "-m", "other tip"]);
        let other = g(&["rev-parse", "HEAD"]);
        assert!(tip_shared_files(p, &other, &head).unwrap().is_empty());
        // A name that is no commit is an error, not an empty list.
        assert!(tip_shared_files(p, "no-such-rev", &head).is_err());
    }

    /// REQ-6: a card in review ranks before an active card.
    #[test]
    fn a_card_in_review_ranks_before_an_active_card() {
        assert!(rank("review") < rank("active"));
    }
}
