//! `moai card stats --ended-holders` (SPEC-20261213-ended-holder-cards REQ-1 to REQ-14, REQ-21):
//! the cards of an ended holder, one kind each, with the evidence and the next step.
//!
//! This module (`card_wip_limit/ended_holders.rs`) is a child of `card_wip_limit`, so it reuses that
//! file's world: the lanes of the registry, a holder whose launcher left, hand-back notes and
//! verdicts. Every command runs against a temporary HOME and temporary git repositories; the real
//! home folder and the real session registry are never read or written.
#![cfg(unix)]

use super::*;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// The commits the fixtures name. `base` is the first commit, `integ` holds `landed` and ends at
/// `tip`; `clean`, `other` and `clean_two` add one file each on `base`, `conflict` changes the file
/// `integ` changes, and `orphan` shares no history with anything.
struct Repo {
    base: String,
    landed: String,
    tip: String,
    clean: String,
    clean_two: String,
    other: String,
    conflict: String,
    orphan: String,
}

fn head_of(w: &World) -> String {
    common::git::git(&w.project, &["rev-parse", "HEAD"])
}

/// Commits `file` with `text` on the checked-out branch and gives the new head.
fn commit_file(w: &World, file: &str, text: &str) -> String {
    fs::write(w.project.join(file), text).unwrap();
    git_in(&w.project, &["add", file]);
    git_in(&w.project, &["commit", "-q", "-m", file]);
    head_of(w)
}

/// A branch from `base` with one commit; the checkout goes back to `main`.
fn branch_from(w: &World, base: &str, branch: &str, file: &str, text: &str) -> String {
    git_in(&w.project, &["checkout", "-q", "-b", branch, base]);
    let head = commit_file(w, file, text);
    git_in(&w.project, &["checkout", "-q", "main"]);
    head
}

/// The repository of the fixtures. `integration` builds the `integ` branch; without it the profile
/// names a branch that does not exist.
fn repo(w: &World, integration: bool) -> Repo {
    let base = head_of(w);
    git_in(&w.project, &["checkout", "-q", "-b", "integ-work", &base]);
    let landed = commit_file(w, "landed.txt", "landed\n");
    let tip = commit_file(w, "a.txt", "tip\n");
    git_in(&w.project, &["checkout", "-q", "main"]);
    if integration {
        git_in(&w.project, &["branch", "integ", &tip]);
    }
    let clean = branch_from(w, &base, "h/clean", "c1.txt", "c1\n");
    let clean_two = branch_from(w, &base, "h/clean-two", "c2.txt", "c2\n");
    let other = branch_from(w, &base, "h/other", "c3.txt", "c3\n");
    let conflict = branch_from(w, &base, "h/conflict", "a.txt", "conflict\n");
    let tree = common::git::git(&w.project, &["rev-parse", &format!("{base}^{{tree}}")]);
    let orphan = common::git::git(
        &w.project,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit-tree",
            &tree,
            "-m",
            "orphan",
        ],
    );
    Repo {
        base,
        landed,
        tip,
        clean,
        clean_two,
        other,
        conflict,
        orphan,
    }
}

/// The [`Commits`] a verdict call names: only the base is read by it.
fn commits_of(r: &Repo) -> Commits {
    Commits {
        base: r.base.clone(),
        a: r.clean.clone(),
        b: r.other.clone(),
    }
}

/// A world with no work limit, the repository and the lane `agent-1` (session 1).
fn lane_world(integration: bool) -> (World, Repo) {
    let w = world(Some(0));
    let r = repo(&w, integration);
    w.lane("agent-1", &sid(1));
    (w, r)
}

/// A card taken by session 1, handed back with `head` and sent to review, then judged by the
/// reviewer session 7 with `word` when one is given.
fn reviewed(w: &World, r: &Repo, scope: &str, head: &str, word: Option<&str>) -> String {
    let card = handed_back(w, scope, head);
    if let Some(word) = word {
        verdict(w, &commits_of(r), 7, &card, head, word);
    }
    card
}

/// A worktree of the project on a new branch `branch`, outside the project folder.
fn add_worktree(w: &World, name: &str, branch: &str) -> PathBuf {
    let dir = w.home.path().join(name);
    git_in(
        &w.project,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            branch,
            dir.to_str().unwrap(),
            "main",
        ],
    );
    dir
}

/// A card taken by session `n` with the worktree and branch recorded.
fn taken_in(w: &World, n: u64, scope: &str, dir: &Path, branch: &str) -> String {
    let card = w.ready_card(scope);
    result(&w.card(
        Some(&sid(n)),
        &[
            "take",
            &card,
            "--worktree",
            dir.to_str().unwrap(),
            "--branch",
            branch,
        ],
    ));
    card
}

/// `card stats` with `args`, with the test seam that keeps a runner's own unreadable process from
/// deciding the process check.
fn stats_with(w: &World, args: &[&str]) -> Value {
    let mut all = vec!["card", "stats"];
    all.extend_from_slice(args);
    all.extend_from_slice(&["--project", w.project.to_str().unwrap()]);
    let out = w
        .home
        .command(&all)
        .current_dir(&w.project)
        .env("MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE", "1")
        .stdin(Stdio::null())
        .output()
        .expect("run moai");
    result(&out)
}

fn report(w: &World) -> Value {
    stats_with(w, &["--ended-holders"])
}

fn listed(got: &Value) -> &Vec<Value> {
    got["ended_holders"]["cards"]
        .as_array()
        .unwrap_or_else(|| panic!("no `ended_holders.cards` list: {got}"))
}

fn entry<'a>(got: &'a Value, card: &str) -> &'a Value {
    let found: Vec<&Value> = listed(got)
        .iter()
        .filter(|c| c["card"].as_str() == Some(card))
        .collect();
    assert_eq!(found.len(), 1, "{card} is listed exactly once: {got}");
    found[0]
}

fn kind_of<'a>(got: &'a Value, card: &str) -> &'a str {
    entry(got, card)["kind"].as_str().unwrap()
}

fn text<'a>(value: &'a Value, what: &str) -> &'a str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("{what} is no text: {value}"))
}

/// The fields every listed card carries (REQ-7).
#[track_caller]
fn assert_common_fields(got: &Value, card: &str, holder: &str, proof: &str) {
    let e = entry(got, card);
    assert_eq!(e["holder"], json!(holder), "{e}");
    assert_eq!(e["ended"]["proof"], json!(proof), "{e}");
    assert!(e["evidence"].is_object(), "{e}");
    assert!(!text(&e["next"], "next").is_empty(), "{e}");
}

/// AC-1 (REQ-2, REQ-7): one card of each kind, held by a lane whose launcher left, is listed once
/// with the evidence of its kind.
#[test]
fn ac1_every_kind_is_listed_once_with_its_evidence() {
    let (w, r) = lane_world(true);
    let decision = reviewed(&w, &r, "src/decision/", &r.clean_two, None);
    note_by(
        &w,
        &decision,
        "comment",
        "agent-1",
        "LANE-BLOCKED kind=decision which one?",
    );
    let failed = reviewed(&w, &r, "src/fail/", &r.other, Some("fail"));
    let landed = reviewed(&w, &r, "src/landed/", &r.landed, Some("pass"));
    let rejoin = reviewed(&w, &r, "src/rejoin/", &r.conflict, Some("pass"));
    let waiting = reviewed(&w, &r, "src/waiting/", &r.clean, Some("pass"));
    let audit = reviewed(&w, &r, "src/audit/", &r.clean_two, None);
    let dir = add_worktree(&w, "wt-active", "card/active");
    let active = taken_in(&w, 1, "src/active/", &dir, "card/active");
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    assert_eq!(listed(&got).len(), 7, "{got}");
    assert_eq!(got["ended_holders"]["count"], json!(7), "{got}");
    assert_eq!(got["ended_holders"]["alive"], json!(0), "{got}");
    assert_eq!(got["ended_holders"]["unjudged"], json!([]), "{got}");
    for card in [
        &decision, &failed, &landed, &rejoin, &waiting, &audit, &active,
    ] {
        assert_common_fields(&got, card, &sid(1), "launcher_exited");
        assert_eq!(
            entry(&got, card)["reservation"]["generation"],
            json!(1),
            "{got}"
        );
    }

    let e = entry(&got, &decision);
    assert_eq!(e["kind"], json!("needs_decision"), "{e}");
    assert_eq!(e["head"], json!(r.clean_two), "{e}");
    assert!(
        e["evidence"]["decision"]["note_id"].as_i64().is_some(),
        "{e}"
    );
    assert_eq!(
        e["evidence"]["decision"]["line"],
        json!("LANE-BLOCKED kind=decision which one?"),
        "{e}"
    );
    assert!(
        e["evidence"]["decision"]["age_secs"].as_i64().is_some(),
        "{e}"
    );

    let e = entry(&got, &failed);
    assert_eq!(e["kind"], json!("fail"), "{e}");
    assert_eq!(e["head"], json!(r.other), "{e}");
    assert_eq!(e["evidence"]["reviewer"], json!(sid(7)), "{e}");
    assert_eq!(e["evidence"]["fail_count"], json!(1), "{e}");
    assert_eq!(e["evidence"]["landed"], json!(false), "{e}");
    assert!(e["evidence"]["verdict_event"].as_i64().is_some(), "{e}");

    let e = entry(&got, &landed);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    assert_eq!(e["head"], json!(r.landed), "{e}");
    assert_eq!(e["evidence"]["keep_open"], json!(false), "{e}");
    assert!(!text(&e["evidence"]["how"], "how").is_empty(), "{e}");
    assert_eq!(
        e["evidence"]["open_criteria"],
        json!([{"seq": 1, "text": "one", "verify": "", "waits_for": "unstated"}]),
        "{e}"
    );
    assert!(text(&e["next"], "next").contains("card finish"), "{e}");
    assert!(text(&e["next"], "next").contains(&r.landed), "{e}");

    let e = entry(&got, &rejoin);
    assert_eq!(e["kind"], json!("needs_rejoin"), "{e}");
    assert_eq!(e["head"], json!(r.conflict), "{e}");
    assert_eq!(e["evidence"]["tip"], json!(r.tip), "{e}");
    assert_eq!(e["evidence"]["conflicts"], json!(["a.txt"]), "{e}");

    let e = entry(&got, &waiting);
    assert_eq!(e["kind"], json!("pass_unlanded"), "{e}");
    assert_eq!(e["head"], json!(r.clean), "{e}");
    assert!(e["evidence"]["verdict_event"].as_i64().is_some(), "{e}");
    assert!(
        text(&e["next"], "next").contains("card land-queue --by leader"),
        "{e}"
    );

    let e = entry(&got, &audit);
    assert_eq!(e["kind"], json!("awaiting_audit"), "{e}");
    assert_eq!(e["head"], json!(r.clean_two), "{e}");
    assert_eq!(e["evidence"]["ready_head"], json!(r.clean_two), "{e}");
    assert_eq!(e["evidence"]["assigned_auditor"], Value::Null, "{e}");

    let e = entry(&got, &active);
    assert_eq!(e["kind"], json!("active_abandoned"), "{e}");
    assert_eq!(e["state"], json!("active"), "{e}");
    assert_eq!(e["evidence"]["branch"], json!("card/active"), "{e}");
    assert_eq!(e["evidence"]["branch_head"], json!(r.base), "{e}");
    assert_eq!(e["evidence"]["uncommitted"], json!(0), "{e}");
    assert_eq!(
        e["evidence"]["takeover"]["state"],
        json!("reclaimable"),
        "{e}"
    );
}

/// REQ-7: a landed card whose reservation lease has not ended says from when, the lease end,
/// another session can reclaim it and finish it without a reclaim; once the lease ended it names
/// no time.
#[test]
fn ac1_a_landed_card_with_a_live_lease_names_the_time_it_opens() {
    let (w, r) = lane_world(true);
    let landed = reviewed(&w, &r, "src/landed/", &r.landed, Some("pass"));
    launcher_left_behind(&w, "agent-1");
    let until: i64 = 4_102_444_800;
    sql(
        &w,
        &format!(
            "UPDATE reservation SET lease_until = {until} WHERE card_id = {}",
            card_id(&landed)
        ),
    );

    let got = report(&w);
    let e = entry(&got, &landed);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    assert_eq!(e["evidence"]["wait_until"], json!(until), "{e}");
    let next = text(&e["next"], "next");
    let at = moai_cli::forge::policy::format_utc(until);
    assert!(next.contains(&at), "{e}");
    assert!(next.contains("card reclaim"), "{e}");
    assert!(next.contains("needs no reclaim"), "{e}");
    assert!(next.contains("card finish"), "{e}");

    end_lease(&w, &landed);
    let got = report(&w);
    let e = entry(&got, &landed);
    assert_eq!(e["evidence"]["wait_until"], Value::Null, "{e}");
    let next = text(&e["next"], "next");
    assert!(next.contains("card finish"), "{e}");
    assert!(!next.contains("card reclaim"), "{e}");
}

/// Sets the reservation lease of `card` far in the future.
fn long_lease(w: &World, card: &str) {
    sql(
        w,
        &format!(
            "UPDATE reservation SET lease_until = 4102444800 WHERE card_id = {}",
            card_id(card)
        ),
    );
}

/// `card reclaim` of generation 1 by the lane session 2, with the test seam of [`stats_with`].
fn reclaim_by_another(w: &World, card: &str) -> std::process::Output {
    w.home
        .command(&[
            "card",
            "reclaim",
            card,
            "--generation",
            "1",
            "--by",
            "agent-2",
            "--reason",
            "holder session ended",
            "--project",
            w.project.to_str().unwrap(),
        ])
        .current_dir(&w.project)
        .env(SESSION_VAR, sid(2))
        .env("MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE", "1")
        .stdin(Stdio::null())
        .output()
        .expect("run moai")
}

/// REQ-7: what the next step of a landed card says about a live lease is what the commands do.
/// The printed `card finish` closes the card as the leader; another session is refused both that
/// finish and a reclaim while the holder is not proven gone; a holder proven gone is reclaimed
/// inside the lease.
#[test]
fn ac1_the_printed_finish_and_reclaim_rules_hold_while_the_lease_runs() {
    let (w, r) = lane_world(true);
    // The printed finish runs as the leader: `card finish --by leader` is accepted only from
    // the session of the registry's live leader entry
    // (SPEC-20261217-session-registry-cleanup REQ-1).
    w.leader("leader-demo", &sid(9));
    // A card with no recorded worktree is judged on the project folder, so keep it clean and
    // pushed: the refusal under test is the lease, not the profile the fixture rewrote.
    git_in(&w.project, &["commit", "-q", "-a", "-m", "profile"]);
    git_in(&w.project, &["checkout", "-q", "integ-work"]);
    git_in(&w.project, &["merge", "-q", "--no-edit", "main"]);
    // The close asks the verdict check, which needs a landed commit that names its author.
    fs::write(w.project.join("authored.txt"), "work\n").unwrap();
    git_in(&w.project, &["add", "authored.txt"]);
    let trailer = format!("Moai-Session: {}", sid(1));
    git_in(
        &w.project,
        &["commit", "-q", "-m", "authored", "-m", &trailer],
    );
    let authored = head_of(&w);
    git_in(&w.project, &["checkout", "-q", "main"]);
    git_in(&w.project, &["branch", "-f", "integ", &authored]);

    let landed = reviewed(&w, &r, "src/landed/", &authored, Some("pass"));
    let dir = add_worktree(&w, "wt-proven", "card/proven");
    let proven = taken_in(&w, 1, "src/proven/", &dir, "card/proven");
    hand_back(&w, &proven, &r.landed);
    lane_step(&w, "review", &proven, "1");
    launcher_left_behind(&w, "agent-1");
    long_lease(&w, &landed);
    long_lease(&w, &proven);

    let got = report(&w);
    let next = text(&entry(&got, &landed)["next"], "next");
    let printed = next.split(';').next().unwrap();
    assert!(printed.starts_with("moai card finish "), "{next}");
    // The placeholder is one a shell refuses, so a pasted command records no evidence by itself.
    assert!(printed.contains("--met 1=<ref>"), "{next}");
    let finish: Vec<String> = printed
        .split_whitespace()
        .skip(2)
        .map(|a| a.replace("1=<ref>", "1=checked"))
        .collect();
    let as_lane: Vec<&str> = finish
        .iter()
        .map(|a| if a == "leader" { "agent-2" } else { a })
        .collect();
    let (_, message) = refusal(&w.card(Some(&sid(2)), &as_lane));
    assert!(
        message.contains("finish needs your own or an ended lease"),
        "{message}"
    );
    // This card's recorded worktree is the project folder, where the reclaim itself runs, so its
    // holder is never proven gone.
    let (_, message) = refusal(&reclaim_by_another(&w, &landed));
    assert!(message.contains("lease is held for the audit"), "{message}");

    let as_leader: Vec<&str> = finish.iter().map(String::as_str).collect();
    let done = result(&w.card(Some(&sid(9)), &as_leader));
    assert_eq!(done["state"], json!("done"), "{done}");
    assert_eq!(done["released"], json!(true), "{done}");

    // A clean worktree of a holder whose launcher left is the proof that lets a reclaim in early.
    result(&reclaim_by_another(&w, &proven));
}

/// REQ-7: a card landed by a merged pull request link alone names the landed commit where the
/// profile has an integration branch, and says the finish is refused while the lease runs where
/// it has none.
#[test]
fn ac1_a_landing_by_a_pull_request_link_alone_claims_no_finish_inside_the_lease() {
    let (w, _r) = lane_world(true);
    // The refused finish of this test runs past the leader gate: the gate needs the live
    // leader entry of the calling session
    // (SPEC-20261217-session-registry-cleanup REQ-1) for the lease refusal to be reached.
    w.leader("leader-demo", &sid(9));
    let card = w.ready_card("src/pr/");
    result(&w.take(&sid(1), &card));
    lane_step(&w, "review", &card, "1");
    sql(
        &w,
        &format!(
            "INSERT INTO card_link (from_card, kind, target_host, target_project, target_number, \
             pr_state, merge_ref, state, created_at, updated_at) VALUES ({}, 'pr', 'github', \
             'o/r', 1, 'merged', 'merge', 'active', 0, 0)",
            card_id(&card)
        ),
    );
    launcher_left_behind(&w, "agent-1");
    long_lease(&w, &card);

    let got = report(&w);
    let e = entry(&got, &card);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    assert_eq!(e["head"], Value::Null, "{e}");
    let next = text(&e["next"], "next");
    assert!(next.contains("--head <landed commit>"), "{e}");
    assert!(next.contains("needs no reclaim"), "{e}");

    let cfg = moai_cli::state_root::path(&w.project, "project.yaml");
    let profile = fs::read_to_string(&cfg).unwrap();
    let without = profile.replace(", \"integration_branch\": \"integ\"", "");
    assert_ne!(without, profile);
    fs::write(&cfg, without).unwrap();
    let got = report(&w);
    let e = entry(&got, &card);
    let next = text(&e["next"], "next");
    assert!(!next.contains("--head"), "{e}");
    assert!(!next.contains("needs no reclaim"), "{e}");
    assert!(next.contains("alone is refused"), "{e}");
    let (_, message) = refusal(&w.card(
        Some(&sid(9)),
        &["finish", &card, "--met", "1=checked", "--by", "leader"],
    ));
    assert!(
        message.contains("finish needs your own or an ended lease"),
        "{message}"
    );
}

/// REQ-10: a containment test git cannot make is named as unchecked, and a passed head is not
/// called a commit this repository does not have.
#[test]
fn ac4_a_containment_test_that_fails_is_named_as_unchecked() {
    let (w, r) = lane_world(true);
    let passed = reviewed(&w, &r, "src/passed/", &r.clean, Some("pass"));
    let tree = common::git::git(&w.project, &["rev-parse", &format!("{}^{{tree}}", r.base)]);
    let file = w.home.path().join("broken-commit");
    fs::write(
        &file,
        format!(
            "tree {tree}\nparent {}\nauthor f <f@example.invalid> 0 +0000\n\
             committer f <f@example.invalid> 0 +0000\n\nbroken\n",
            "1".repeat(40)
        ),
    )
    .unwrap();
    let broken = common::git::git(
        &w.project,
        &["hash-object", "-t", "commit", "-w", file.to_str().unwrap()],
    );
    reviewed(&w, &r, "src/broken/", &broken, None);
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    assert!(
        got["ended_holders"]["git_unchecked"].as_str().is_some(),
        "{got}"
    );
    assert_eq!(kind_of(&got, &passed), "pass_unlanded", "{got}");
    assert!(
        text(
            &entry(&got, &passed)["evidence"]["merge_unjudged"],
            "merge_unjudged"
        )
        .contains("unchecked"),
        "{got}"
    );
}

/// AC-2 (REQ-1, REQ-8): a live holder is only counted; a holder that is not proven ended is
/// `unjudged` while its lease runs and ended once its lease ended; a recorded host process that
/// exited is a proof of its own.
#[test]
fn ac2_alive_holders_are_counted_and_unproven_ones_are_unjudged() {
    let (w, r) = lane_world(true);
    let live = reviewed(&w, &r, "src/live/", &r.clean, None);
    let _lock = hold_lock(&w, "agent-1");

    w.lane("agent-2", &sid(2));
    let unjudged = w.ready_card("src/unjudged/");
    result(&w.take(&sid(2), &unjudged));
    let lease_over = w.ready_card("src/lease-over/");
    result(&w.take(&sid(2), &lease_over));
    end_lease(&w, &lease_over);

    w.lane("agent-3", &sid(3));
    let host = w.ready_card("src/host/");
    result(&w.take(&sid(3), &host));
    w.expire("agent-3");
    let mut child = Command::new("true").spawn().expect("start true");
    let pid = child.id();
    child.wait().expect("wait for true");
    sql(
        &w,
        &format!(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (lower(hex(randomblob(16))), unixepoch(), '{holder}', {card}, 'renew', \
             '{{\"generation\":1,\"holder\":\"{holder}\",\
             \"host_process\":{{\"pid\":{pid},\"start\":\"Thu Jan  1 00:00:00 1970\"}}}}')",
            holder = sid(3),
            card = card_id(&host),
        ),
    );

    let got = report(&w);
    assert!(
        listed(&got).iter().all(|c| c["card"] != json!(live)),
        "a live holder is not listed: {got}"
    );
    assert_eq!(got["ended_holders"]["alive"], json!(1), "{got}");
    let waiting = got["ended_holders"]["unjudged"]
        .as_array()
        .unwrap_or_else(|| panic!("no `unjudged` list: {got}"));
    assert_eq!(waiting.len(), 1, "{got}");
    assert_eq!(waiting[0]["card"], json!(unjudged), "{got}");
    assert_eq!(waiting[0]["holder"], json!(sid(2)), "{got}");
    assert!(
        text(&waiting[0]["reason"], "reason").contains(".live"),
        "{got}"
    );
    assert_eq!(listed(&got).len(), 2, "{got}");
    assert_common_fields(&got, &lease_over, &sid(2), "lease_ended");
    assert_common_fields(&got, &host, &sid(3), "host_exited");
    assert_eq!(
        entry(&got, &host)["ended"]["host_process"]["pid"],
        json!(pid),
        "{got}"
    );
}

/// AC-3 (REQ-6): a card that matches more than one kind is given the first of the order.
#[test]
fn ac3_the_first_kind_of_the_fixed_order_wins() {
    let (w, r) = lane_world(true);
    let asked = reviewed(&w, &r, "src/asked/", &r.clean, Some("pass"));
    note_by(
        &w,
        &asked,
        "comment",
        "agent-1",
        "DECISION-QUESTION which one?",
    );
    let held = reviewed(&w, &r, "src/held/", &r.clean_two, Some("pass"));
    sql(
        &w,
        &format!(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (lower(hex(randomblob(16))), unixepoch(), 'by-hand', {}, 'card.hold', \
             '{{\"category\":\"money\",\"reason\":\"wait for the user\",\"by\":\"user\"}}')",
            card_id(&held)
        ),
    );
    let failed_landed = reviewed(&w, &r, "src/fail-landed/", &r.landed, Some("fail"));
    let both = reviewed(&w, &r, "src/both/", &r.tip, Some("pass"));
    let again = reviewed(&w, &r, "src/again/", &r.other, Some("pass"));
    sql(
        &w,
        &format!(
            "UPDATE card SET state = 'active', rev = rev + 1 WHERE card_id = {}",
            card_id(&again)
        ),
    );
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    assert_eq!(kind_of(&got, &asked), "needs_decision", "{got}");
    assert_eq!(kind_of(&got, &held), "needs_decision", "{got}");
    assert_eq!(
        entry(&got, &held)["evidence"]["hold"]["category"],
        json!("money"),
        "{got}"
    );
    assert_eq!(
        entry(&got, &held)["evidence"]["hold"]["reason"],
        json!("wait for the user"),
        "{got}"
    );
    assert_eq!(kind_of(&got, &failed_landed), "fail", "{got}");
    assert_eq!(
        entry(&got, &failed_landed)["evidence"]["landed"],
        json!(true),
        "{got}"
    );
    assert_eq!(kind_of(&got, &both), "landed_open", "{got}");
    assert_eq!(kind_of(&got, &again), "active_abandoned", "{got}");
}

/// AC-4 (REQ-3): a registry or a ledger that cannot be read gives `ended_holders` null and names
/// the unread part.
#[test]
fn ac4_an_unreadable_source_gives_null_and_names_it() {
    let (w, r) = lane_world(true);
    reviewed(&w, &r, "src/one/", &r.clean, None);
    launcher_left_behind(&w, "agent-1");
    let dir = sessions_dir(&w);
    let elsewhere = w.home.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();

    let got = report(&w);
    assert_eq!(got["ended_holders"], Value::Null, "{got}");
    assert!(
        got["unread"]
            .as_array()
            .is_some_and(|u| u.contains(&json!("session_registry"))),
        "{got}"
    );
    assert_eq!(got["open"], json!(1), "the other parts are printed: {got}");

    let (w, r) = lane_world(true);
    reviewed(&w, &r, "src/one/", &r.clean, None);
    launcher_left_behind(&w, "agent-1");
    sql(&w, "DROP TABLE card_ac");
    let got = report(&w);
    assert_eq!(got["ended_holders"], Value::Null, "{got}");
    assert!(
        got["unread"]
            .as_array()
            .is_some_and(|u| u.contains(&json!("ledger"))),
        "{got}"
    );
}

/// AC-4 (REQ-10): with no integration branch the answer names the git test as unchecked and judges
/// landing from the ledger records alone.
#[test]
fn ac4_without_an_integration_branch_the_git_test_is_unchecked() {
    let (w, r) = lane_world(false);
    let recorded = reviewed(&w, &r, "src/recorded/", &r.landed, Some("pass"));
    sql(
        &w,
        &format!(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (lower(hex(randomblob(16))), unixepoch(), 'leader', {}, 'card.landed', \
             '{{\"head\":\"{}\"}}')",
            card_id(&recorded),
            r.landed
        ),
    );
    let waiting = reviewed(&w, &r, "src/waiting/", &r.clean, Some("pass"));
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    assert!(
        text(&got["ended_holders"]["git_unchecked"], "git_unchecked").contains("integ"),
        "{got}"
    );
    assert_eq!(got["ended_holders"]["tip"], Value::Null, "{got}");
    assert_eq!(kind_of(&got, &recorded), "landed_open", "{got}");
    assert!(
        text(&entry(&got, &recorded)["evidence"]["how"], "how").contains("card.landed"),
        "{got}"
    );
    assert_eq!(kind_of(&got, &waiting), "pass_unlanded", "{got}");
}

/// AC-5 (REQ-4, REQ-9): a landed card in review that holds no reservation is listed as released,
/// with each open criterion, its number, text, verify line and what it waits for. A released card
/// that is not landed, or has no open criterion, is not listed.
#[test]
fn ac5_a_landed_card_without_a_reservation_is_listed_as_released() {
    let (w, r) = lane_world(true);
    let added = result(&w.card(
        None,
        &[
            "add", "--title", "t", "--scope", "src/rel/", "--ac", "one", "--ac", "two", "--ac",
            "three", "--ac", "four",
        ],
    ));
    let card = added["name"].as_str().unwrap().to_string();
    result(&w.card(None, &["ready", &card]));
    result(&w.take(&sid(1), &card));
    hand_back(&w, &card, &r.landed);
    lane_step(&w, "review", &card, "1");
    result(&w.card(
        Some(&sid(7)),
        &[
            "verdict",
            &card,
            "--head",
            &r.landed,
            "--base",
            &r.base,
            "--verdict",
            "pass",
            "--tier",
            "1",
            "--evidence",
            "read the diff",
            "--receipt-head",
            &r.landed,
            "--receipt-step",
            "test=0",
            "--open",
            "1",
        ],
    ));
    note_by(
        &w,
        &card,
        "report",
        "agent-9",
        &format!(
            "AUDIT {card} (x) head {} base {} — verdict: PASS\nAC 2 holds",
            r.landed, r.base
        ),
    );
    sql(
        &w,
        &format!(
            "UPDATE card_ac SET verify = 'cargo test x' WHERE card_id = {id} AND seq = 3; \
             UPDATE reservation SET status = 'released' WHERE card_id = {id}",
            id = card_id(&card)
        ),
    );
    let not_landed = reviewed(&w, &r, "src/not-landed/", &r.clean, Some("pass"));
    let done_criteria = reviewed(&w, &r, "src/met/", &r.tip, Some("pass"));
    sql(
        &w,
        &format!(
            "UPDATE reservation SET status = 'released' WHERE card_id IN ({a}, {b}); \
             UPDATE card_ac SET status = 'met', evidence_ref = 'x' WHERE card_id = {b}",
            a = card_id(&not_landed),
            b = card_id(&done_criteria)
        ),
    );

    let got = report(&w);
    assert_eq!(listed(&got).len(), 1, "{got}");
    let e = entry(&got, &card);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    assert_eq!(e["holder"], json!("released"), "{e}");
    assert_eq!(e["reservation"], Value::Null, "{e}");
    assert_eq!(e["head"], json!(r.landed), "{e}");
    let open = e["evidence"]["open_criteria"]
        .as_array()
        .unwrap_or_else(|| panic!("no open criteria: {e}"));
    let seen: BTreeMap<i64, (&str, &str, &str)> = open
        .iter()
        .map(|c| {
            (
                c["seq"].as_i64().unwrap(),
                (
                    text(&c["text"], "text"),
                    text(&c["verify"], "verify"),
                    text(&c["waits_for"], "waits_for"),
                ),
            )
        })
        .collect();
    assert_eq!(seen.keys().copied().collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert_eq!(seen[&1].0, "one", "{e}");
    assert_eq!(seen[&1].2, format!("verdict_hold({})", sid(7)), "{e}");
    assert!(seen[&2].2.starts_with("audit_note("), "{e}");
    assert_eq!(seen[&3].1, "cargo test x", "{e}");
    assert_eq!(seen[&3].2, "verify_command", "{e}");
    assert_eq!(seen[&4].2, "unstated", "{e}");
}

/// A landed card in review with the criteria `one` and `two` not yet met, whose PASS by the
/// reviewer session 7 holds `held` open.
fn held_and_landed(w: &World, r: &Repo, held: &[&str]) -> String {
    let added = result(&w.card(
        None,
        &[
            "add",
            "--title",
            "t",
            "--scope",
            &format!("src/held-{}/", held.len()),
            "--ac",
            "one",
            "--ac",
            "two",
        ],
    ));
    let card = added["name"].as_str().unwrap().to_string();
    result(&w.card(None, &["ready", &card]));
    result(&w.take(&sid(1), &card));
    hand_back(w, &card, &r.landed);
    lane_step(w, "review", &card, "1");
    let mut args = vec![
        "verdict",
        &card,
        "--head",
        &r.landed,
        "--base",
        &r.base,
        "--verdict",
        "pass",
        "--tier",
        "1",
        "--evidence",
        "read the diff",
        "--receipt-head",
        &r.landed,
        "--receipt-step",
        "test=0",
    ];
    for seq in held {
        args.extend_from_slice(&["--open", seq]);
    }
    result(&w.card(Some(&sid(7)), &args));
    card
}

/// AC-5 (REQ-9, REQ-19): the printed finish names no criterion a reviewer holds, and the text
/// names that reviewer. Running it records the landing and closes nothing.
#[test]
fn ac5_a_held_criterion_is_left_out_of_the_printed_finish() {
    let (w, r) = lane_world(true);
    // The printed finish runs as the leader: the gate needs the live leader entry of the
    // calling session (SPEC-20261217-session-registry-cleanup REQ-1).
    w.leader("leader-demo", &sid(9));
    let card = held_and_landed(&w, &r, &["1"]);
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    let e = entry(&got, &card);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    let next = text(&e["next"], "next");
    let printed = next.split(';').next().unwrap();
    assert!(printed.starts_with("moai card finish "), "{next}");
    assert!(printed.contains("--met 2=<ref>"), "{next}");
    assert!(!next.contains("--met 1="), "{next}");
    assert!(
        next.contains("waiting for that reviewer's newer PASS of the head which omits it"),
        "{next}"
    );
    assert!(
        next.contains(&format!("criterion 1 held by {}", sid(7))),
        "{next}"
    );
    assert!(
        next.contains("closes nothing and marks no criterion met"),
        "{next}"
    );

    // The command as printed, with the evidence filled in: the hold is not closed over.
    let finish: Vec<String> = printed
        .split_whitespace()
        .skip(2)
        .map(|a| a.replace("<ref>", "checked"))
        .collect();
    let finish: Vec<&str> = finish.iter().map(String::as_str).collect();
    let done = result(&w.card(Some(&sid(9)), &finish));
    assert_eq!(done["closed"], json!(false), "{done}");
    let after = report(&w);
    let open = entry(&after, &card)["evidence"]["open_criteria"]
        .as_array()
        .unwrap_or_else(|| panic!("no open criteria: {after}"));
    let seqs: Vec<i64> = open.iter().map(|c| c["seq"].as_i64().unwrap()).collect();
    assert_eq!(seqs, [1, 2], "{after}");
}

/// AC-5 (REQ-9, REQ-19): with every open criterion held there is no finish to run.
#[test]
fn ac5_a_card_with_every_open_criterion_held_prints_no_finish() {
    let (w, r) = lane_world(true);
    let card = held_and_landed(&w, &r, &["1", "2"]);
    launcher_left_behind(&w, "agent-1");
    long_lease(&w, &card);

    let got = report(&w);
    let e = entry(&got, &card);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    let next = text(&e["next"], "next");
    assert!(!next.contains("card finish"), "{next}");
    assert!(!next.contains("--met"), "{next}");
    for seq in [1, 2] {
        assert!(
            next.contains(&format!("criterion {seq} held by {}", sid(7))),
            "{next}"
        );
    }
    assert!(
        next.contains("waiting for that reviewer's newer PASS of the head which omits it"),
        "{next}"
    );
}

/// AC-5 (REQ-9, REQ-19): a chosen head that is a merge also reads the holds on its second parent,
/// as `card land` does: a newer PASS of the merge with nothing open does not lift them.
#[test]
fn ac5_a_hold_on_the_second_parent_of_a_merge_head_is_left_out_of_the_finish() {
    let (w, r) = lane_world(true);
    // The hold of session 7 on criterion 1 sits on `landed`, which the merge takes second.
    let card = held_and_landed(&w, &r, &["1"]);
    git_in(&w.project, &["checkout", "-q", "-b", "h/join", &r.clean]);
    git_in(
        &w.project,
        &["merge", "-q", "--no-ff", "--no-edit", &r.landed],
    );
    let join = head_of(&w);
    git_in(&w.project, &["checkout", "-q", "main"]);
    git_in(&w.project, &["branch", "-f", "integ", &join]);
    verdict(&w, &commits_of(&r), 8, &card, &join, "pass");
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    let e = entry(&got, &card);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    assert_eq!(e["head"], json!(join), "{e}");
    let next = text(&e["next"], "next");
    assert!(!next.contains("--met 1="), "{next}");
    assert!(next.contains("--met 2=<ref>"), "{next}");
    assert!(
        next.contains(&format!("criterion 1 held by {}", sid(7))),
        "{next}"
    );
}

/// The holder, session 1, marks criterion `seq` of `card` met, which a verdict does not stop.
fn mark_met(w: &World, card: &str, seq: &str) {
    result(&w.card(
        Some(&sid(1)),
        &[
            "criterion",
            card,
            seq,
            "--generation",
            "1",
            "--met",
            "--evidence",
            "checked",
        ],
    ));
}

/// The next step of a landed card that a finish would close over the hold of session 7 on
/// criterion 1: no command, and the reviewer named.
#[track_caller]
fn assert_waits_without_a_command(got: &Value, card: &str) {
    let e = entry(got, card);
    assert_eq!(e["kind"], json!("landed_open"), "{e}");
    let next = text(&e["next"], "next");
    assert!(!next.contains("card finish"), "{next}");
    assert!(!next.contains("--met"), "{next}");
    assert!(
        next.contains(&format!("criterion 1 held by {}, marked met", sid(7))),
        "{next}"
    );
    assert!(
        next.contains("waiting for that reviewer's newer PASS of the head which omits it"),
        "{next}"
    );
}

/// AC-5 (REQ-9, REQ-19): a held criterion already marked met is not an open one, so a finish of
/// the other criteria would close the card over the reviewer: no command is printed.
#[test]
fn ac5_a_held_criterion_marked_met_prints_no_finish() {
    let (w, r) = lane_world(true);
    let card = held_and_landed(&w, &r, &["1"]);
    mark_met(&w, &card, "1");
    launcher_left_behind(&w, "agent-1");

    assert_waits_without_a_command(&report(&w), &card);
}

/// AC-5 (REQ-9, REQ-19): the same with no criterion left open, where the finish would need no
/// evidence at all.
#[test]
fn ac5_a_held_card_with_no_open_criterion_prints_no_finish() {
    let (w, r) = lane_world(true);
    let card = held_and_landed(&w, &r, &["1"]);
    mark_met(&w, &card, "1");
    mark_met(&w, &card, "2");
    launcher_left_behind(&w, "agent-1");

    assert_waits_without_a_command(&report(&w), &card);
}

/// AC-6 (REQ-11, REQ-12): a passed head outside the tip is split by the read-only merge judgment:
/// a clean merge stays `pass_unlanded`, a conflict is `needs_rejoin`, and a merge git cannot judge
/// stays `pass_unlanded` with git's reason. A branch that moved past the head is said.
#[test]
fn ac6_a_passed_head_outside_the_tip_is_split_by_its_merge() {
    let (w, r) = lane_world(true);
    let clean = reviewed(&w, &r, "src/clean/", &r.clean, Some("pass"));
    let conflict = reviewed(&w, &r, "src/conflict/", &r.conflict, Some("pass"));
    // A verdict's base must be an ancestor of its head, and the orphan has only itself.
    let orphan = handed_back(&w, "src/orphan/", &r.orphan);
    let alone = Commits {
        base: r.orphan.clone(),
        ..commits_of(&r)
    };
    verdict(&w, &alone, 7, &orphan, &r.orphan, "pass");
    git_in(&w.project, &["branch", "h/moved", &r.other]);
    git_in(&w.project, &["checkout", "-q", "h/moved"]);
    commit_file(&w, "more.txt", "more\n");
    git_in(&w.project, &["checkout", "-q", "main"]);
    let moved = w.ready_card("src/moved/");
    result(&w.card(Some(&sid(1)), &["take", &moved, "--branch", "h/moved"]));
    hand_back(&w, &moved, &r.other);
    lane_step(&w, "review", &moved, "1");
    verdict(&w, &commits_of(&r), 7, &moved, &r.other, "pass");
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    assert_eq!(kind_of(&got, &clean), "pass_unlanded", "{got}");
    assert_eq!(
        entry(&got, &clean)["evidence"]["merge"],
        json!("clean"),
        "{got}"
    );
    assert_eq!(kind_of(&got, &conflict), "needs_rejoin", "{got}");
    assert_eq!(
        entry(&got, &conflict)["evidence"]["conflicts"],
        json!(["a.txt"]),
        "{got}"
    );
    assert_eq!(kind_of(&got, &orphan), "pass_unlanded", "{got}");
    assert!(
        text(
            &entry(&got, &orphan)["evidence"]["merge_unjudged"],
            "merge_unjudged"
        )
        .contains("merge-tree"),
        "{got}"
    );
    assert_eq!(
        entry(&got, &moved)["evidence"]["branch_moved_past_head"],
        json!(true),
        "{got}"
    );
}

/// AC-7 (REQ-13, REQ-14): a clean worktree is reclaimable, a changed one is rescued first, a
/// deleted one is gone, another branch and a spent reclaim allowance block the takeover.
#[test]
fn ac7_an_abandoned_card_reports_its_takeover_state() {
    let (w, _r) = lane_world(true);
    let clean_dir = add_worktree(&w, "wt-clean", "card/clean");
    let dirty_dir = add_worktree(&w, "wt-dirty", "card/dirty");
    let gone_dir = add_worktree(&w, "wt-gone", "card/gone");
    let branch_dir = add_worktree(&w, "wt-branch", "card/branch");
    let spent_dir = add_worktree(&w, "wt-spent", "card/spent");
    let clean = taken_in(&w, 1, "src/clean/", &clean_dir, "card/clean");
    let dirty = taken_in(&w, 1, "src/dirty/", &dirty_dir, "card/dirty");
    let gone = taken_in(&w, 1, "src/gone/", &gone_dir, "card/gone");
    let branch = taken_in(&w, 1, "src/branch/", &branch_dir, "card/branch");
    let spent = taken_in(&w, 1, "src/spent/", &spent_dir, "card/spent");
    let lost_dir = add_worktree(&w, "wt-lost", "card/lost");
    let lost = taken_in(&w, 1, "src/lost/", &lost_dir, "card/lost");
    fs::remove_dir_all(&lost_dir).unwrap();
    git_in(&w.project, &["update-ref", "-d", "refs/heads/card/lost"]);

    fs::write(dirty_dir.join("new.txt"), "work\n").unwrap();
    fs::write(gone_dir.join("kept.txt"), "kept\n").unwrap();
    git_in(&gone_dir, &["add", "kept.txt"]);
    git_in(
        &gone_dir,
        &["commit", "-q", "-m", "work of the lost folder"],
    );
    fs::remove_dir_all(&gone_dir).unwrap();
    git_in(&branch_dir, &["checkout", "-q", "-b", "card/elsewhere"]);
    for _ in 0..3 {
        sql(
            &w,
            &format!(
                "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
                 VALUES (lower(hex(randomblob(16))), unixepoch(), 'leader', {}, 'card.reclaim', \
                 '{{}}')",
                card_id(&spent)
            ),
        );
    }
    launcher_left_behind(&w, "agent-1");

    let got = report(&w);
    let takeover = |card: &str| entry(&got, card)["evidence"]["takeover"].clone();
    for card in [&clean, &dirty, &gone, &branch, &spent] {
        assert_eq!(kind_of(&got, card), "active_abandoned", "{got}");
    }
    assert_eq!(takeover(&clean)["state"], json!("reclaimable"), "{got}");
    assert_eq!(takeover(&dirty)["state"], json!("rescue_first"), "{got}");
    assert_eq!(
        entry(&got, &dirty)["evidence"]["uncommitted"],
        json!(1),
        "{got}"
    );
    assert_eq!(takeover(&gone)["state"], json!("worktree_gone"), "{got}");
    let commits = entry(&got, &gone)["evidence"]["commits_not_in_tip"].to_string();
    assert!(commits.contains("work of the lost folder"), "{got}");
    assert_eq!(takeover(&branch)["state"], json!("blocked"), "{got}");
    assert!(
        text(&takeover(&branch)["reason"], "reason").contains("card/branch"),
        "{got}"
    );
    assert!(
        text(&entry(&got, &branch)["next"], "next")
            .contains("never means deleting drafts or stashes or killing a process"),
        "{got}"
    );
    assert_eq!(takeover(&spent)["state"], json!("blocked"), "{got}");
    assert!(
        text(&takeover(&spent)["reason"], "reason").contains("reclaimed"),
        "{got}"
    );
    // Gone folder and a branch that cannot be read: nothing to make a worktree of.
    assert_eq!(takeover(&lost)["state"], json!("blocked"), "{got}");
    assert!(
        text(&takeover(&lost)["reason"], "reason").contains("card/lost"),
        "{got}"
    );
}

/// Every file below `dir` with its bytes, the git object store and the ledger folder left out.
fn files_of(dir: &Path, skip: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    for item in fs::read_dir(dir).unwrap() {
        let path = item.unwrap().path();
        if path == skip || path.ends_with(".git/objects") {
            continue;
        }
        let meta = fs::symlink_metadata(&path).unwrap();
        if meta.is_dir() {
            files_of(&path, skip, out);
        } else if meta.is_file() {
            out.insert(
                path.to_string_lossy().into_owned(),
                fs::read(&path).unwrap(),
            );
        }
    }
}

/// The rows of the ledger tables a classification could touch, as text.
fn ledger_dump(w: &World) -> Vec<String> {
    let opened = ledger::open_read_only(w.home.path(), "demo").unwrap();
    let conn = opened.conn();
    let mut rows = Vec::new();
    for sql in [
        "SELECT quote(card_id) || quote(state) || quote(rev) || quote(updated_at) FROM card",
        "SELECT quote(reservation_id) || quote(status) || quote(lease_until) || quote(updated_at) \
         FROM reservation",
        "SELECT quote(event_id) || quote(kind) || quote(payload) FROM event",
        "SELECT quote(note_id) || quote(body) FROM card_note",
        "SELECT quote(ac_id) || quote(status) FROM card_ac",
    ] {
        let mut stmt = conn.prepare(sql).unwrap();
        let found = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        rows.extend(found);
    }
    rows
}

/// AC-8 (REQ-5): the command writes no ledger row, ref, index or work tree.
#[test]
fn ac8_the_command_writes_nothing() {
    let (w, r) = lane_world(true);
    reviewed(&w, &r, "src/rejoin/", &r.conflict, Some("pass"));
    reviewed(&w, &r, "src/waiting/", &r.clean, Some("pass"));
    let dir = add_worktree(&w, "wt-active", "card/active");
    taken_in(&w, 1, "src/active/", &dir, "card/active");
    // A file whose time differs from the index makes a plain `git status` refresh the index. The
    // time is fixed in the past: a rewrite within the second of the checkout changes nothing git
    // compares.
    fs::File::options()
        .write(true)
        .open(dir.join("a.txt"))
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
        .unwrap();
    launcher_left_behind(&w, "agent-1");

    let skip = moai_cli::home_root::path(w.home.path());
    let take = || {
        let mut files = BTreeMap::new();
        files_of(w.home.path(), &skip, &mut files);
        let refs = common::git::git(&w.project, &["for-each-ref"]);
        (files, refs, ledger_dump(&w))
    };
    let before = take();
    let got = report(&w);
    assert_eq!(listed(&got).len(), 3, "{got}");
    assert_eq!(got["writes"], json!(false), "{got}");
    let after = take();
    assert_eq!(before.2, after.2, "the ledger rows");
    assert_eq!(before.1, after.1, "the refs");
    let changed: Vec<&String> = before
        .0
        .keys()
        .chain(after.0.keys())
        .filter(|path| before.0.get(*path) != after.0.get(*path))
        .collect();
    assert!(changed.is_empty(), "files changed: {changed:?}");
}

/// AC-11 (REQ-21): without the flag the answer has no new key.
#[test]
fn without_the_flag_the_answer_has_no_ended_holders() {
    let (w, r) = lane_world(true);
    reviewed(&w, &r, "src/one/", &r.clean, None);
    launcher_left_behind(&w, "agent-1");
    let got = stats_with(&w, &[]);
    assert!(got.get("ended_holders").is_none(), "{got}");
}
