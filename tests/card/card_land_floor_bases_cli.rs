//! SPEC-20261130-land-floor-merge-bases: the landing floor when one merge base does not show what
//! the landing writes.
//!
//! The floor path is under `src/gate`, so a head that changes it is tier 2 and a PASS with no
//! receipt cannot land it. Every commit is dated after the fixture's first commit, so the order
//! git sorts merge bases by is the order each history states.

use super::*;

const FLOOR: &str = "src/gate_fixture.rs";

/// The committer time, in seconds, the dated commits of a history start at: after `c0`.
const BASE: u64 = 2_000_000_000;

/// A commit with the tree of `tree_of` on `parents`, committed `step` seconds after [`BASE`]; no
/// ref moves.
fn commit_at(w: &World, tree_of: &str, parents: &[&str], step: u64) -> String {
    let tree = git(&w.project, &["rev-parse", &format!("{tree_of}^{{tree}}")]);
    let message = signed("the lane change", S_A);
    let date = format!("{} +0000", BASE + step);
    let mut cmd = common::git::command();
    cmd.arg("-C")
        .arg(&w.project)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(["commit-tree", &tree, "-m", &message])
        .env("GIT_COMMITTER_DATE", &date)
        .env("GIT_AUTHOR_DATE", &date);
    for parent in parents {
        cmd.args(["-p", parent]);
    }
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "git commit-tree");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A commit whose tree is the one of `parent` with `path` set to `content`.
fn with_file(w: &World, parent: &str, path: &str, content: &str) -> String {
    let msg = signed("the lane change", S_A);
    put_on(&w.project, parent, path, content, &msg)
}

/// The commit a landing of `head` onto `tip` makes: their clean merge, tip first.
fn join(w: &World, tip: &str, head: &str) -> String {
    let tree = git(&w.project, &["merge-tree", "--write-tree", tip, head]);
    let message = signed("join the head", S_LEAD);
    git(
        &w.project,
        &["commit-tree", &tree, "-p", tip, "-p", head, "-m", &message],
    )
}

fn set_integ(w: &World, tip: &str) {
    git(&w.project, &["update-ref", "refs/heads/integ", tip]);
}

/// A tier 0 PASS of `head` that cites no receipt: [`World::pass`] with the receipt taken out.
fn pass_without_receipt(w: &World, card: &str, head: &str) {
    let mut payload = w.verdict(head, "pass", 0);
    payload["receipt"] = Value::Null;
    w.verdict_row(card, &payload);
}

fn file_on_integ(w: &World, path: &str) -> String {
    git(&w.project, &["show", &format!("{}:{path}", w.integ())])
}

/// `card land` of the join of `head` onto `tip` by the leader: the exit code and the answer.
fn land(w: &World, card: &str, tip: &str, head: &str) -> (Option<i32>, String) {
    let candidate = join(w, tip, head);
    let out = w.card(
        Some(S_LEAD),
        &["land", card, "--head", &candidate, "--by", "leader"],
    );
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

/// The merge bases of `tip` and `head`: there are two, and git names `named` first.
fn assert_two_bases(w: &World, tip: &str, head: &str, named: &str) {
    let all = git(&w.project, &["merge-base", "--all", tip, head]);
    assert_eq!(all.lines().count(), 2, "two merge bases: {all}");
    assert_eq!(git(&w.project, &["merge-base", tip, head]), named);
}

/// A criss-cross history. `a` holds the floor file at `e`; `b1` changes an unrelated file; `b2`
/// changes the floor file to `o`. The tip is the clean merge of `b2` and `b1` (floor file `o`);
/// the head merges `b1` and `b2` and keeps `e`, so landing it takes the floor file back to `e`.
/// With `hidden` git names `b1`, the base whose diff to the head does not show that.
fn criss_cross(w: &World, hidden: bool) -> (String, String) {
    let a = commit_at(w, &with_file(w, &w.c0, FLOOR, "e\n"), &[&w.c0], 1);
    let other = with_file(w, &a, "notes/other.md", "x\n");
    let restored = with_file(w, &a, FLOOR, "o\n");
    let (at1, at2) = if hidden { (20, 10) } else { (10, 20) };
    let b1 = commit_at(w, &other, &[&a], at1);
    let b2 = commit_at(w, &restored, &[&a], at2);
    let merged = with_file(w, &restored, "notes/other.md", "x\n");
    let tip = commit_at(w, &merged, &[&b2, &b1], 30);
    let head = commit_at(w, &with_file(w, &merged, FLOOR, "e\n"), &[&b1, &b2], 40);
    set_integ(w, &tip);
    assert_two_bases(w, &tip, &head, if hidden { &b1 } else { &b2 });
    (tip, head)
}

/// A branch that goes on after an earlier head of it landed. `x` is the lane head, `t1` a tip
/// commit that changes the floor file; the lane merges `t1` into `x`, the leader lands `x` onto
/// `t1`, and the lane then adds one note. The head adds no floor change, yet it has two merge
/// bases with the tip, `t1` and `x`. With `names_t1` git names `t1`.
fn continuation(w: &World, names_t1: bool) -> (String, String) {
    let (at_t1, at_x) = if names_t1 { (20, 10) } else { (10, 20) };
    let t1 = commit_at(w, &with_file(w, &w.c0, FLOOR, "t\n"), &[&w.c0], at_t1);
    let x = commit_at(w, &with_file(w, &w.c0, "notes/x.md", "x\n"), &[&w.c0], at_x);
    let both = with_file(w, &t1, "notes/x.md", "x\n");
    let merged_tip = commit_at(w, &both, &[&x, &t1], 30);
    let tip = commit_at(w, &both, &[&t1, &x], 40);
    let more = with_file(w, &merged_tip, "notes/z.md", "z\n");
    let head = commit_at(w, &more, &[&merged_tip], 50);
    set_integ(w, &tip);
    assert_two_bases(w, &tip, &head, if names_t1 { &t1 } else { &x });
    (tip, head)
}

/// The tip renames a note to the floor path; the head edits the note under its old name. The
/// merge follows the rename, so landing the head edits the floor file.
fn renamed_to_floor(w: &World) -> (String, String) {
    const OLD: &str = "notes/plain.md";
    let lines = "1\n2\n3\n4\n5\n6\n";
    let a = commit_at(w, &with_file(w, &w.c0, OLD, lines), &[&w.c0], 1);
    let both = with_file(w, &a, FLOOR, lines);
    let index = w.project.join(".git/rename-fixture-index");
    let indexed = |args: &[&str]| -> String {
        let out = common::git::command()
            .arg("-C")
            .arg(&w.project)
            .args(args)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    indexed(&["read-tree", &both]);
    indexed(&["update-index", "--force-remove", OLD]);
    let tree = indexed(&["write-tree"]);
    let msg = signed("rename the note", S_A);
    let renamed = git(&w.project, &["commit-tree", &tree, "-m", &msg]);
    let tip = commit_at(w, &renamed, &[&a], 10);
    let edited = with_file(w, &a, OLD, "1\n2\n3\n4\n5\nnew\n");
    let head = commit_at(w, &edited, &[&a], 20);
    set_integ(w, &tip);

    // The fixture's own fact: the merge writes the head's edit into the floor path.
    let candidate = join(w, &tip, &head);
    let written = git(&w.project, &["show", &format!("{candidate}:{FLOOR}")]);
    assert!(written.ends_with("new"), "rename followed: {written}");
    (tip, head)
}

/// A tier 0 PASS with no receipt does not land a head whose landing changes a floor file,
/// whichever merge base git names first.
#[test]
fn card_land_refuses_a_floor_change_one_merge_base_hides() {
    for hidden in [false, true] {
        let w = World::new();
        let card = w.review_card("apps/two/");
        let (tip, head) = criss_cross(&w, hidden);
        pass_without_receipt(&w, &card, &head);
        let (code, answer) = land(&w, &card, &tip, &head);
        assert_ne!(code, Some(0), "hidden={hidden}: {answer}");
        assert!(answer.contains("tier 2"), "hidden={hidden}: {answer}");
        assert_eq!(w.integ(), tip, "hidden={hidden}");
        assert_eq!(file_on_integ(&w, FLOOR), "o", "hidden={hidden}");
        assert_eq!(w.state(&card), "review", "hidden={hidden}");
    }
}

/// `card land-batch` drops that head for the same reason and lands the other one.
#[test]
fn land_batch_drops_a_floor_change_one_merge_base_hides() {
    for hidden in [false, true] {
        let w = World::new();
        let card = w.review_card("apps/two/");
        let named = w.review_card("apps/named/");
        let (_tip, head) = criss_cross(&w, hidden);
        let other = w.lane("notes/named.md", "ok\n");
        pass_without_receipt(&w, &card, &head);
        w.pass(&named, &other);
        let check = w.script("check.sh", CHECK);
        let r = result(&w.batch(&[(&card, &head), (&named, &other)], &check));
        let dropped = r["dropped"].to_string();
        assert!(dropped.contains(&card), "hidden={hidden}: {r}");
        assert!(dropped.contains("tier 2"), "hidden={hidden}: {r}");
        assert_eq!(file_on_integ(&w, FLOOR), "o", "hidden={hidden}");
        assert_eq!(w.state(&card), "review", "hidden={hidden}");
        assert_eq!(w.state(&named), "done", "hidden={hidden}: {r}");
    }
}

/// The same refusal when a rename on the tip carries the head's edit into a floor path.
#[test]
fn card_land_refuses_a_floor_change_a_tip_rename_carries() {
    let w = World::new();
    let card = w.review_card("apps/two/");
    let (tip, head) = renamed_to_floor(&w);
    pass_without_receipt(&w, &card, &head);
    let (code, answer) = land(&w, &card, &tip, &head);
    assert_ne!(code, Some(0), "{answer}");
    assert!(answer.contains("tier 2"), "{answer}");
    assert_eq!(w.integ(), tip);
    assert_eq!(w.state(&card), "review");
}

/// What a batch writes for a head is read from the commit it is joined onto, so a floor change of
/// the head before it does not count for the next one.
#[test]
fn land_batch_does_not_judge_a_head_by_the_head_before_it() {
    let w = World::new();
    let gate = w.review_card("src/");
    let note = w.review_card("apps/named/");
    let floored = w.lane(FLOOR, "g\n");
    let noted = w.lane("notes/named.md", "ok\n");
    w.pass(&gate, &floored);
    pass_without_receipt(&w, &note, &noted);
    let check = w.script("check.sh", CHECK);
    let r = result(&w.batch(&[(&gate, &floored), (&note, &noted)], &check));
    assert!(r["dropped"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(w.state(&gate), "done", "{r}");
    assert_eq!(w.state(&note), "done", "{r}");
}

/// A head that goes on after an earlier one landed has two merge bases and adds no floor change.
/// What the floor answers for it depends on the base git names; both answers are recorded here.
#[test]
fn a_continuation_head_is_judged_by_the_merge_base_git_names() {
    for names_t1 in [true, false] {
        let w = World::new();
        let card = w.review_card("apps/two/");
        let (tip, head) = continuation(&w, names_t1);
        pass_without_receipt(&w, &card, &head);
        let (code, answer) = land(&w, &card, &tip, &head);
        if names_t1 {
            assert_eq!(code, Some(0), "{answer}");
            assert_eq!(w.state(&card), "done");
            assert_eq!(file_on_integ(&w, "notes/z.md"), "z");
        } else {
            assert_ne!(code, Some(0), "{answer}");
            assert!(answer.contains("tier 2"), "{answer}");
            assert_eq!(w.integ(), tip);
        }
        assert_eq!(file_on_integ(&w, FLOOR), "t", "names_t1={names_t1}");
    }
}
