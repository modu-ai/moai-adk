//! SPEC-20261122-nonstop-lane slice 2: `lane-run show|set|prompt|goal`. The pick of running a lane
//! non-stop or one card at a time lives in the project profile's top-level `lane_run` key
//! (`default` for the project, `lanes` per lane); `set` writes it without asking, `show` reads
//! the lane's value before the project's and names the host facts that turn it into `single`,
//! `prompt` prints the self-paced `/loop` text for a non-stop lane, and `goal` prints a `/goal`
//! condition for one card. The binary runs in a clean environment on temporary projects.
mod common;

use common::CleanEnv;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = "{\"schema_version\": 2, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {\"flow\": \"m-flow\"}}\n";

struct Project {
    _dir: tempfile::TempDir,
    root: PathBuf,
    home: tempfile::TempDir,
}

/// A temporary project whose profile sits in the folder the resolver names for a new project.
fn project() -> Project {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let profile = moai_cli::state_root::path(&root, "project.yaml");
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    fs::write(profile, PROFILE).unwrap();
    Project {
        _dir: dir,
        root,
        home: tempfile::tempdir().unwrap(),
    }
}

impl Project {
    fn profile_path(&self) -> PathBuf {
        self.root.join(moai_cli::profile::read_rel(&self.root))
    }

    fn profile(&self) -> Value {
        serde_json::from_slice(&fs::read(self.profile_path()).unwrap()).unwrap()
    }

    fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, Value) {
        let mut cmd = Command::new(common::MOAI_BIN);
        cmd.clean_env()
            .env("HOME", self.home.path())
            .current_dir(&self.root)
            .arg("lane-run")
            .args(args)
            .args(["--project", self.root.to_str().unwrap()]);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "{args:?}: not JSON: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (out.status.code().unwrap_or(-1), v)
    }

    fn run(&self, args: &[&str]) -> (i32, Value) {
        self.run_env(args, &[])
    }

    /// The result of a call that must succeed.
    fn ok(&self, args: &[&str]) -> Value {
        let (code, v) = self.run(args);
        assert_eq!((code, &v["ok"]), (0, &json!(true)), "{args:?}: {v}");
        v["result"].clone()
    }

    /// A call that must refuse, with the profile file byte-identical afterwards.
    fn refused(&self, args: &[&str]) -> Value {
        let before = fs::read(self.profile_path()).ok();
        let (code, v) = self.run(args);
        assert_ne!(code, 0, "{args:?}: {v}");
        assert_eq!(v["ok"], json!(false), "{args:?}: {v}");
        assert_eq!(fs::read(self.profile_path()).ok(), before, "{args:?}");
        v
    }
}

fn without_lane_run(mut v: Value) -> Value {
    v.as_object_mut().unwrap().remove("lane_run");
    v
}

// ---- pick_ (AC-2: REQ-2, REQ-3)

#[test]
fn pick_is_unset_then_the_project_value_then_the_lane_value_first() {
    let p = project();
    let before = p.profile();
    let shown = p.ok(&["show"]);
    assert_eq!(shown["saved"], json!("unset"), "{shown}");
    assert_eq!(shown["source"], json!("none"), "{shown}");
    assert_eq!(shown["effective"], json!("single"), "{shown}");

    let set = p.ok(&["set", "nonstop"]);
    assert_eq!(set["value"], json!("nonstop"), "{set}");
    let shown = p.ok(&["show"]);
    assert_eq!(
        (&shown["saved"], &shown["source"], &shown["effective"]),
        (&json!("nonstop"), &json!("project"), &json!("nonstop")),
        "{shown}"
    );

    p.ok(&["set", "single", "--lane", "agent-3"]);
    let lane = p.ok(&["show", "--lane", "agent-3"]);
    assert_eq!(
        (&lane["saved"], &lane["source"], &lane["effective"]),
        (&json!("single"), &json!("lane"), &json!("single")),
        "{lane}"
    );
    let other = p.ok(&["show", "--lane", "agent-4"]);
    assert_eq!(
        (&other["saved"], &other["source"]),
        (&json!("nonstop"), &json!("project")),
        "{other}"
    );

    // Nothing but the one key changed, and every other key keeps its place.
    let after = p.profile();
    assert_eq!(
        after["lane_run"],
        json!({"default": "nonstop", "lanes": {"agent-3": "single"}})
    );
    let keys = |v: &Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    assert_eq!(keys(&without_lane_run(after.clone())), keys(&before));
    assert_eq!(without_lane_run(after), before);

    // The profile reader takes the key and keeps it.
    let (profile, _) = moai_cli::profile::read_profile(&p.root).unwrap();
    assert_eq!(
        serde_json::to_value(&profile).unwrap()["lane_run"],
        json!({"default": "nonstop", "lanes": {"agent-3": "single"}})
    );
}

#[test]
fn pick_set_again_changes_only_the_named_value() {
    let p = project();
    p.ok(&["set", "nonstop"]);
    p.ok(&["set", "nonstop", "--lane", "agent-1"]);
    p.ok(&["set", "single"]);
    assert_eq!(
        p.profile()["lane_run"],
        json!({"default": "single", "lanes": {"agent-1": "nonstop"}})
    );
    let shown = p.ok(&["show", "--lane", "agent-1"]);
    assert_eq!(shown["effective"], json!("nonstop"), "{shown}");
}

#[test]
fn pick_refuses_a_wrong_value_a_wrong_lane_and_a_missing_profile_with_nothing_written() {
    let p = project();
    p.refused(&["set", "fast"]);
    p.refused(&["set", "NONSTOP"]);
    p.refused(&["set", "nonstop", "--lane", "../x"]);
    p.refused(&["set", "nonstop", "--lane", ""]);
    p.refused(&["set", "nonstop", "--lane", &"a".repeat(65)]);
    p.refused(&["show", "--lane", "a b"]);
    assert!(p.profile().get("lane_run").is_none());

    // A project without a profile: refused, and no state folder appears.
    let empty = tempfile::tempdir().unwrap();
    let bare = Project {
        root: fs::canonicalize(empty.path()).unwrap(),
        _dir: empty,
        home: tempfile::tempdir().unwrap(),
    };
    let (code, v) = bare.run(&["set", "nonstop"]);
    assert_ne!(code, 0, "{v}");
    let left: Vec<_> = fs::read_dir(&bare.root).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn pick_an_unknown_field_under_lane_run_is_refused_on_read() {
    let p = project();
    let mut v = p.profile();
    v["lane_run"] = json!({"default": "nonstop", "every": "day"});
    fs::write(p.profile_path(), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    assert!(moai_cli::profile::read_profile(&p.root).is_err());
    p.refused(&["show"]);

    v["lane_run"] = json!({"default": "always"});
    fs::write(p.profile_path(), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    p.refused(&["show"]);
}

/// A hand-edited file is checked lane by lane: a lane name `session-register` would refuse, or a
/// lane value that is no pick, makes the whole read refuse, on `show` and on `set`.
#[test]
fn pick_a_bad_lane_name_or_lane_value_in_the_file_is_refused_on_read() {
    let p = project();
    let mut v = p.profile();
    for bad in [
        json!({"default": "nonstop", "lanes": {"a b": "single"}}),
        json!({"default": "nonstop", "lanes": {"../x": "single"}}),
        json!({"lanes": {"agent-1": "always"}}),
        json!({"lanes": {"agent-1": "single", "agent-2": "NONSTOP"}}),
    ] {
        v["lane_run"] = bad.clone();
        fs::write(p.profile_path(), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
        assert!(moai_cli::profile::read_profile(&p.root).is_err(), "{bad}");
        for args in [&["show"][..], &["set", "single", "--lane", "agent-1"][..]] {
            let e = p.refused(args);
            assert_eq!(
                e["error"]["message"],
                json!("invalid lane_run setting; no values were logged"),
                "{bad} {args:?}: {e}"
            );
        }
    }
    // The same lanes, written well, read.
    v["lane_run"] = json!({"default": "nonstop", "lanes": {"agent-1": "single"}});
    fs::write(p.profile_path(), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    assert_eq!(
        p.ok(&["show", "--lane", "agent-1"])["saved"],
        json!("single")
    );
}

/// `lane_run` is an object or absent, by one rule on `show` and on `set`: `null` and any other
/// non-object value are refused, never read as unset or as an empty setting.
#[test]
fn pick_a_null_or_non_object_lane_run_is_refused_on_show_and_on_set() {
    let p = project();
    let mut v = p.profile();
    // The profile reader takes these as unset or empty; lane-run refuses them by its own rule.
    // A string or a number already fails the reader. Either way show and set say the same.
    for (bad, why) in [
        (
            json!(null),
            "invalid lane_run setting; no values were logged",
        ),
        (json!([]), "invalid lane_run setting; no values were logged"),
        (json!("nonstop"), "invalid profile"),
        (json!(1), "invalid profile"),
    ] {
        v["lane_run"] = bad.clone();
        fs::write(p.profile_path(), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
        for args in [
            &["show"][..],
            &["set", "nonstop"][..],
            &["prompt", "--lane", "a"][..],
        ] {
            let e = p.refused(args);
            assert_eq!(e["error"]["message"], json!(why), "{bad} {args:?}: {e}");
        }
    }
}

/// `set` writes through a temporary file, which is made 0600: the profile keeps its own mode.
#[cfg(unix)]
#[test]
fn pick_set_keeps_the_profile_file_mode() {
    use std::os::unix::fs::PermissionsExt;
    let p = project();
    for mode in [0o644, 0o600, 0o664] {
        fs::set_permissions(p.profile_path(), fs::Permissions::from_mode(mode)).unwrap();
        p.ok(&["set", "nonstop"]);
        let now = fs::metadata(p.profile_path()).unwrap().permissions().mode() & 0o777;
        assert_eq!(now, mode, "{mode:o} became {now:o}");
    }
}

// ---- facts_ (AC-5: REQ-9)

fn fact<'a>(shown: &'a Value, name: &str) -> &'a Value {
    shown["facts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == json!(name))
        .unwrap_or_else(|| panic!("no fact {name}: {shown}"))
}

#[test]
fn facts_a_disabled_scheduler_makes_the_pick_single() {
    let p = project();
    p.ok(&["set", "nonstop"]);
    for on in ["1", "true", "TRUE", "yes", "on", "On", " 1 ", "true\n"] {
        let (code, v) = p.run_env(&["show"], &[("CLAUDE_CODE_DISABLE_CRON", on)]);
        assert_eq!(code, 0, "{v}");
        let shown = &v["result"];
        assert_eq!(shown["saved"], json!("nonstop"), "{on}: {shown}");
        assert_eq!(shown["effective"], json!("single"), "{on}: {shown}");
        let f = fact(shown, "CLAUDE_CODE_DISABLE_CRON");
        assert_eq!(
            (&f["read"], &f["blocks"]),
            (&json!(true), &json!(true)),
            "{on}: {f}"
        );
    }
    for off in ["0", "false", "", "no", "off", "2", "enabled"] {
        let (_, v) = p.run_env(&["show"], &[("CLAUDE_CODE_DISABLE_CRON", off)]);
        assert_eq!(v["result"]["effective"], json!("nonstop"), "{off:?}: {v}");
    }
    let shown = p.ok(&["show"]);
    assert_eq!(shown["effective"], json!("nonstop"), "{shown}");
    let f = fact(&shown, "CLAUDE_CODE_DISABLE_CRON");
    assert_eq!(
        (&f["read"], &f["blocks"]),
        (&json!(true), &json!(false)),
        "{f}"
    );
}

#[test]
fn facts_that_moai_cannot_read_are_reported_unread_and_never_block() {
    let p = project();
    p.ok(&["set", "nonstop"]);
    let shown = p.ok(&["show"]);
    for name in ["loop_available", "claude_code_version"] {
        let f = fact(&shown, name);
        assert_eq!(
            (&f["read"], &f["blocks"]),
            (&json!(false), &json!(false)),
            "{f}"
        );
    }
    // The version floors are told as text.
    let floors = shown["floors"].as_str().unwrap();
    assert!(
        floors.contains("2.1.248") && floors.contains("2.1.310"),
        "{floors}"
    );
}

/// SPEC-20261122-nonstop-lane AC-5: each version floor is told with the condition it holds under.
#[test]
fn facts_floors_name_each_version_with_its_condition() {
    let p = project();
    let shown = p.ok(&["show"]);
    assert_once(
        shown["floors"].as_str().unwrap(),
        &[
            "2.1.248 or later for the self-paced loop on Amazon Bedrock, Claude Platform on AWS, \
             Google Cloud's Agent Platform or Microsoft Foundry, or with feature-flag fetching off",
            "2.1.310 or later for Monitor on those providers, or with telemetry or non-essential \
             traffic off",
            "Git Bash on Windows",
            "before 2.1.330 a loop ends after 7 days instead of 30",
        ],
    );
}

// ---- prompt_ (AC-3, AC-4: REQ-4..REQ-8, REQ-12, REQ-14)

/// The prompt of the non-stop lane `agent-7` in a project whose pick is `nonstop`.
fn nonstop_prompt() -> String {
    let p = project();
    p.ok(&["set", "nonstop"]);
    let out = p.ok(&["prompt", "--lane", "agent-7"]);
    out["prompt"].as_str().unwrap().to_string()
}

/// Each phrase stands exactly once in the text, so it pins one rule and no other.
fn assert_once(text: &str, phrases: &[&str]) {
    for phrase in phrases {
        assert_eq!(
            text.matches(phrase).count(),
            1,
            "{phrase:?} does not stand exactly once: {text}"
        );
    }
}

/// No card number, no key-shaped run and no absolute path outside the project.
fn assert_clean(text: &str, root: &Path) {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || "`'\"(),;".contains(c))
        .collect();
    for w in &words {
        let card = w.strip_prefix("C-").or_else(|| w.strip_prefix('#'));
        assert!(
            !card.is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())),
            "card number {w:?} in {text}"
        );
        let run = w
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .count();
        assert!(run < 32 || w.len() != run, "key-shaped {w:?}");
        if w.starts_with('/') || w.starts_with("~/") {
            assert!(
                Path::new(w).starts_with(root),
                "absolute path {w:?} outside the project in {text}"
            );
        }
    }
}

#[test]
fn prompt_for_a_nonstop_lane_names_every_rule_and_nothing_else() {
    let p = project();
    p.ok(&["set", "nonstop"]);
    let out = p.ok(&["prompt", "--lane", "agent-7"]);
    assert_eq!(out["pick"], json!("nonstop"), "{out}");
    let text = out["prompt"].as_str().unwrap();
    for needle in [
        "agent-7",
        "current card",
        "READY",
        "moai card next",
        "moai card show",
        "Monitor",
        "verdict",
        "LANE-BLOCKED",
        "never end a turn",
        "ScheduleWakeup",
        "stop: true",
        "idle",
    ] {
        assert!(text.contains(needle), "{needle:?} missing: {text}");
    }
    assert!(
        !text.starts_with('/'),
        "a plain text, not a command: {text}"
    );
    // The watch is `moai card wait`: `lane-run` has no watch action.
    assert!(!text.contains("lane-run watch"), "{text}");
    assert_clean(text, &p.root);
    // The same lane and pick give the same text.
    assert_eq!(
        p.ok(&["prompt", "--lane", "agent-7"])["prompt"],
        out["prompt"]
    );
}

/// SPEC-20261122-nonstop-lane AC-3 (REQ-4, REQ-14).
#[test]
fn prompt_checks_the_leader_at_every_wake_and_reads_a_lapsed_entry() {
    assert_once(
        &nonstop_prompt(),
        &[
            "Lane agent-7: keep working without stopping, as a self-paced loop with no interval.",
            "Then run `moai session-register --show --name leader`.",
            "held means a leader is registered.",
            "free means there is none, unless this session has already seen a registered leader \
             or received a dispatch: then the entry has lapsed.",
            "On a lapsed entry, any other answer or a failure, take no new card, continue only \
             the cards you hold",
            "write one note that names the answer on the card you worked last.",
        ],
    );
}

/// SPEC-20261211-lane-self-pull (S6): after a hand-back the lane takes the next card on its own,
/// with a leader registered or not, inside the work cap; a pinned (offered) card is accepted.
#[test]
fn prompt_takes_the_next_card_after_a_hand_back_with_or_without_a_leader() {
    let text = nonstop_prompt();
    assert_once(
        &text,
        &[
            "After your READY note, hand the card back and send the one completion message, then \
             take your next card on your own, with a leader registered or not: first run \
             `moai heavy-slot-status`;",
            "Otherwise run `moai card next`; when next_is is offered, run `moai card accept \
             <card> --generation <g>`, else take the card it names; read its body and notes \
             whole.",
        ],
    );
    // The leader-dispatch wait and the never-on-your-own rule are gone.
    assert!(!text.contains("wait for the leader's dispatch"), "{text}");
    assert!(
        !text.contains("never take the next card on your own"),
        "{text}"
    );
}

/// SPEC-20261122-nonstop-lane AC-3 (REQ-16): a wake renews the lane registration first, with the
/// lane's own name, the agent mode and the instance its registration answered.
#[test]
fn prompt_renews_the_lane_registration_before_it_reads_the_leader_entry() {
    let text = nonstop_prompt();
    assert_once(
        &text,
        &[
            "At every wake, first renew your lane registration: `moai session-register . --name \
             agent-7 --mode agent --instance <the instance your registration answered>`;",
            "if you no longer have it, follow the restart rule of the moai agent workflow.",
            "A refused renewal goes into one note; never take another name.",
        ],
    );
    let renew = text.find("first renew your lane registration").unwrap();
    let leader = text
        .find("Then run `moai session-register --show --name leader`")
        .unwrap();
    assert!(
        renew < leader,
        "the renewal comes before the leader check: {text}"
    );
}

/// SPEC-20261122-nonstop-lane AC-3 (REQ-17): a lane with no leader takes no new card while the
/// machine is busy, and the check comes before `moai card next`.
#[test]
fn prompt_takes_no_new_card_while_the_machine_is_busy_and_wakes_again() {
    let text = nonstop_prompt();
    assert_once(
        &text,
        &[
            "while it shows a waiting run or as many held slots as allowed_now, or a bottleneck \
             card is open, or it cannot be read, take no new card and wake again later.",
        ],
    );
    let busy = text.find("`moai heavy-slot-status`").unwrap();
    let next = text.find("Otherwise run `moai card next`").unwrap();
    assert!(busy < next, "the busy check comes before the take: {text}");
    // The status command has no `busy` answer; the prompt names the fields it does have.
    assert!(!text.contains("answers busy"), "{text}");
}

/// SPEC-20261122-nonstop-lane AC-3 (REQ-4): the current card, the verdict and the blocked note.
#[test]
fn prompt_keeps_the_card_puts_a_verdict_first_and_blocks_a_decision_on_the_card() {
    assert_once(
        &nonstop_prompt(),
        &[
            "Keep the current card: if a card is in progress, continue it first.",
            "A verdict or a repair request comes first.",
            "A decision you need goes into a LANE-BLOCKED kind=decision note on its card",
            "do not ask the user from the loop.",
        ],
    );
}

/// SPEC-20261122-nonstop-lane AC-3 (REQ-4).
#[test]
fn prompt_never_ends_a_turn_without_a_card_a_watch_or_a_wake() {
    assert_once(
        &nonstop_prompt(),
        &[
            "never end a turn with neither a card in progress, a watch nor a scheduled wake",
            "call ScheduleWakeup (1200 to 1800 seconds while a Monitor runs, 3600 with nothing \
             to watch).",
        ],
    );
}

/// SPEC-20261122-nonstop-lane AC-3 (REQ-6): both idle rules.
#[test]
fn prompt_idle_rules_end_the_loop_without_a_leader_and_keep_a_wake_with_one() {
    assert_once(
        &nonstop_prompt(),
        &[
            "When there is no card you can work (a card that waits for a decision does not count)",
            "print one idle line (lane agent-7 idle: no card to take) once.",
            "If this session has seen no leader, stop the watch and end the loop with \
             ScheduleWakeup and stop: true.",
            "Otherwise keep one wake pending at 3600 seconds",
            "end the loop only on the leader's session-end notice or the user's word.",
        ],
    );
}

/// SPEC-20261122-nonstop-lane AC-4 (REQ-7, REQ-8): the one watch is `moai card wait`.
#[test]
fn prompt_watches_the_lane_cards_with_card_wait_under_a_monitor() {
    let text = nonstop_prompt();
    assert_once(
        &text,
        &[
            "those `moai card next` lists under mine",
            "each card of `moai card list --state review` whose `moai card show` roles.authors \
             holds the source_session_id that `moai session-current` prints.",
            "Keep a Monitor, with its timeout at 30 minutes, that runs `moai card wait --card \
             <card> --timeout 25m --not-author <your session id>`",
            "one --card for each watched card.",
            "With no card to watch, start no watch.",
            "On a first start, start it and then read each watched card with `moai card show`.",
            "When it ends, start it again with --since set to the highest note_id it returned, \
             or to the mark it answered on a timeout",
            "if it ended with no answer, do a first start again.",
        ],
    );
    assert!(!text.contains("lane-run watch"), "{text}");
}

/// SPEC-20261122-nonstop-lane AC-3 (REQ-11, REQ-12): the ledger rule and the end of the loop.
#[test]
fn prompt_keeps_to_moai_commands_and_says_when_the_loop_ends() {
    assert_once(
        &nonstop_prompt(),
        &[
            "Read and write the ledger only through moai commands.",
            "The loop ends 30 days after it starts (7 days before Claude Code 2.1.330) and is \
             not restored by a resume.",
        ],
    );
}

/// The note beside the prompt says the same end of the loop as the prompt does.
#[test]
fn prompt_answer_note_says_the_loop_ends_30_days_after_it_starts() {
    let p = project();
    p.ok(&["set", "nonstop"]);
    let out = p.ok(&["prompt", "--lane", "agent-7"]);
    let note = out["note"].as_str().unwrap();
    assert_once(
        note,
        &[
            "it ends 30 days after it starts (7 days before Claude Code 2.1.330)",
            "is not restored by a resume",
        ],
    );
    assert!(!note.contains("seven days"), "{note}");
}

#[test]
fn prompt_for_a_single_or_unset_lane_prints_no_loop() {
    let p = project();
    let unset = p.ok(&["prompt", "--lane", "agent-7"]);
    assert_eq!(unset["prompt"], Value::Null, "{unset}");
    assert_eq!(unset["pick"], json!("single"), "{unset}");
    assert_eq!(unset["started"], json!(false), "{unset}");
    p.ok(&["set", "nonstop"]);
    p.ok(&["set", "single", "--lane", "agent-7"]);
    let single = p.ok(&["prompt", "--lane", "agent-7"]);
    assert_eq!(single["prompt"], Value::Null, "{single}");
    assert_eq!(single["pick"], json!("single"), "{single}");
    assert!(
        single["note"]
            .as_str()
            .unwrap()
            .contains("no loop is started"),
        "{single}"
    );
    // A non-stop pick with the scheduler off gives no loop either.
    p.ok(&["set", "nonstop", "--lane", "agent-7"]);
    let (_, v) = p.run_env(
        &["prompt", "--lane", "agent-7"],
        &[("CLAUDE_CODE_DISABLE_CRON", "1")],
    );
    assert_eq!(v["result"]["prompt"], Value::Null, "{v}");
}

#[test]
fn prompt_refuses_a_lane_name_it_does_not_accept() {
    let p = project();
    p.ok(&["set", "nonstop"]);
    for bad in ["", "a b", "../x", "x/y", "a".repeat(65).as_str()] {
        let (code, v) = p.run(&["prompt", "--lane", bad]);
        assert_ne!(code, 0, "{bad:?}: {v}");
        assert_eq!(v["error"]["kind"], json!("invalid_input"), "{bad:?}: {v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap()
                .starts_with("invalid lane name:"),
            "{bad:?}: {v}"
        );
    }
    // A name that looks like an option never reaches the check: the parser refuses it.
    let (code, v) = p.run(&["prompt", "--lane", "-a"]);
    assert_ne!(code, 0, "{v}");
    assert_eq!(v["error"]["kind"], json!("usage"), "{v}");
}

// ---- help_ (AC-7: REQ-12)

/// No card number (`C-<digits>` or `#<digits>`), and no `watch` action of `lane-run` named. The
/// plain word "watch" is allowed: the loop text and prose use it.
fn assert_no_card_number_and_no_watch_action(text: &str, what: &str) {
    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '#')) {
        let card = w.strip_prefix("C-").or_else(|| w.strip_prefix('#'));
        assert!(
            !card.is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit())),
            "card number {w:?} in {what}: {text}"
        );
    }
    for named in ["lane-run watch", "`watch`"] {
        assert!(!text.contains(named), "{named:?} in {what}: {text}");
    }
}

/// The plain help text of `lane-run` or of one of its subcommands, from a clean environment.
fn help(sub: Option<&str>) -> String {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(common::MOAI_BIN)
        .clean_env()
        .env("HOME", dir.path())
        .current_dir(dir.path())
        .arg("lane-run")
        .args(sub)
        .arg("--help")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{sub:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// SPEC-20261122-nonstop-lane AC-7.
#[test]
fn help_of_lane_run_and_its_subcommands_names_no_card_number_and_no_watch_action() {
    let top = help(None);
    assert!(top.contains("Usage: moai lane-run "), "{top}");
    assert_no_card_number_and_no_watch_action(&top, "lane-run --help");
    let actions: Vec<&str> = top
        .lines()
        .skip_while(|l| *l != "Commands:")
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert_eq!(actions, ["show", "set", "prompt", "goal", "help"], "{top}");
    for sub in ["show", "set", "prompt", "goal"] {
        let text = help(Some(sub));
        assert!(
            text.contains(&format!("Usage: moai lane-run {sub} ")),
            "{text}"
        );
        assert_no_card_number_and_no_watch_action(&text, sub);
    }
}

/// Runs one example line in the temporary project, with `<card>` replaced by a card name built
/// here, and returns the action the line names. An example holds no `[` or `]`.
fn run_example<'a>(p: &Project, line: &'a str) -> &'a str {
    assert!(!line.contains('[') && !line.contains(']'), "{line}");
    let rest = line
        .strip_prefix("moai lane-run ")
        .unwrap_or_else(|| panic!("not a lane-run example: {line:?}"));
    let card = format!("C-{}", 7);
    let args: Vec<&str> = rest
        .split_whitespace()
        .map(|w| if w == "<card>" { card.as_str() } else { w })
        .collect();
    p.ok(&args);
    rest.split_whitespace().next().unwrap()
}

/// SPEC-20261122-nonstop-lane AC-7: `goal --help` gives an example that runs.
#[test]
fn help_of_goal_shows_an_example_that_runs() {
    let text = help(Some("goal"));
    let examples: Vec<String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("moai lane-run "))
        .map(|rest| format!("moai lane-run {rest}"))
        .collect();
    assert_eq!(examples, ["moai lane-run goal --card <card>"], "{text}");
    assert_eq!(run_example(&project(), &examples[0]), "goal");
}

// ---- goal_ (AC-6: REQ-10)

#[test]
fn goal_text_names_the_card_end_state_check_and_turns_within_the_limit() {
    let p = project();
    let out = p.ok(&["goal", "--card", "C-999999", "--turns", "200"]);
    let text = out["condition"].as_str().unwrap();
    assert!(text.chars().count() <= 4000, "{}", text.len());
    for needle in ["C-999999", "READY", "head", "base", "git", "200 turns"] {
        assert!(text.contains(needle), "{needle:?} missing: {text}");
    }
    assert_eq!(out["started"], json!(false), "{out}");
    assert_eq!(out["max_chars"], json!(4000), "{out}");
    // The default turn limit is printed too.
    let plain = p.ok(&["goal", "--card", "C-12"]);
    assert!(
        plain["condition"].as_str().unwrap().contains(" turns"),
        "{plain}"
    );
}

#[test]
fn goal_refuses_a_wrong_card_or_turn_limit() {
    let p = project();
    for (args, why) in [
        (vec!["goal", "--card", "12"], "invalid card name"),
        (vec!["goal", "--card", "C-0"], "invalid card name"),
        (vec!["goal", "--card", "C-012"], "invalid card name"),
        (vec!["goal", "--card", "C-1234567"], "invalid card name"),
        (
            vec!["goal", "--card", "C-12", "--turns", "0"],
            "invalid turn limit",
        ),
        (
            vec!["goal", "--card", "C-12", "--turns", "201"],
            "invalid turn limit",
        ),
    ] {
        let (code, v) = p.run(&args);
        assert_ne!(code, 0, "{args:?}: {v}");
        assert_eq!(v["error"]["kind"], json!("invalid_input"), "{args:?}: {v}");
        assert!(
            v["error"]["message"].as_str().unwrap().starts_with(why),
            "{args:?}: {v}"
        );
    }
}

// ---- skill_text_ and the plan round trip (SPEC-20261122-nonstop-lane slice S2: AC-1, AC-2)

fn workflow(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("skills/moai/workflows")
        .join(format!("{name}.md"));
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The rest of the line that holds `marker`: each paragraph and bullet of a workflow is one line.
fn passage(text: &str, marker: &str) -> String {
    let start = text
        .find(marker)
        .unwrap_or_else(|| panic!("no passage starting with {marker:?}"));
    let rest = &text[start..];
    let end = rest.find('\n').unwrap_or(rest.len());
    rest[..end].to_string()
}

fn assert_holds(passage: &str, what: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            passage.contains(needle),
            "{what} does not say {needle:?}:\n{passage}"
        );
    }
}

#[test]
fn skill_text_project_workflow_asks_the_pick_as_its_own_selection_and_carries_it() {
    let text = workflow("project");
    let pick = passage(&text, "- **Lane-run pick.**");
    assert_holds(
        &pick,
        "the project workflow's lane-run pick",
        &[
            "After `project-apply`",
            "Claude Code host",
            "moai lane-run show",
            "`unset`",
            "its own selection",
            "recommended option first",
            "one card at a time",
            "non-stop",
            "moai lane-run set <nonstop|single>",
            "writes nothing",
            "`single`",
            "an update never asks",
            "`lane_run`",
            "unchanged",
        ],
    );
    assert!(
        !pick.contains("C-"),
        "the pick text names no card number:\n{pick}"
    );
}

#[test]
fn skill_text_agent_workflow_asks_once_before_any_card_only_with_a_person_and_an_unset_pick() {
    let text = workflow("agent");
    let pick = passage(&text, "**Lane-run pick at start.**");
    assert_holds(
        &pick,
        "the agent workflow's lane-run pick",
        &[
            "moai lane-run show",
            "`unset`",
            "before it takes any card",
            "a person at the window",
            "its own input",
            "one selection",
            "recommended option first",
            "as the project's pick",
            "moai lane-run set <nonstop|single>",
            "uncommitted",
            "no answer writes nothing and the lane runs as `single`",
        ],
    );
    // The agent-mode loop rule (REQ-11).
    let run = passage(&text, "**Non-stop loop.**");
    assert_holds(
        &run,
        "the agent workflow's loop rule",
        &[
            "moai lane-run prompt --lane",
            "no loop pending",
            "print the prompt for the person to paste",
            "30 days",
            "after a resume",
            "`single` starts nothing",
        ],
    );
    // The rule for a lane that works a card stays, and names the one exception.
    let rule = passage(
        &text,
        "A session that works a card never opens a selection prompt for the person",
    );
    assert_holds(
        &rule,
        "the exception rule",
        &["except the lane-run selection"],
    );
}

impl Project {
    /// One of the project-plan or project-apply commands with the given stdin.
    fn project_cmd(&self, args: &[&str], stdin: &[u8]) -> (i32, Value) {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = Command::new(common::MOAI_BIN)
            .clean_env()
            .env("HOME", self.home.path())
            .current_dir(&self.root)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        let _ = pipe.write_all(stdin);
        drop(pipe);
        let out = child.wait_with_output().unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "{args:?}: not JSON: {} / {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (out.status.code().unwrap_or(-1), v)
    }

    /// Plans `input` and applies the plan, as `/moai project` does; returns the plan result.
    fn plan_and_apply(&self, input: &Value) -> Value {
        let root = self.root.to_str().unwrap();
        let (code, planned) =
            self.project_cmd(&["project-plan", root], input.to_string().as_bytes());
        assert_eq!((code, &planned["ok"]), (0, &json!(true)), "plan: {planned}");
        let mut plan = planned["result"].clone();
        if let Some(object) = plan.as_object_mut() {
            object.remove("work_flow_remote");
            object.remove("flow_notice");
        }
        let digest = plan["plan_digest"].as_str().unwrap().to_string();
        let (code, applied) = self.project_cmd(
            &[
                "project-apply",
                root,
                "--plan-digest",
                &digest,
                "--permission-reference",
                "fixture-approved",
            ],
            plan.to_string().as_bytes(),
        );
        assert_eq!(
            (code, &applied["ok"]),
            (0, &json!(true)),
            "apply: {applied}"
        );
        plan
    }
}

#[test]
fn pick_a_saved_value_stays_through_a_project_plan_and_apply_that_carries_it() {
    let p = project();
    // A first plan and apply creates the profile and the baseline the key rule compares against.
    let first = p.profile();
    fs::remove_file(p.profile_path()).unwrap();
    p.plan_and_apply(&first);
    // The apply adds the detected facts and changes no answer of the input — except the
    // flow value: the preview migrates a stored old value to `next-flow`
    // (SPEC-20261209-next-flow-rename REQ-1), so the apply writes the migrated value.
    let applied = p.profile();
    let mut migrated = first.clone();
    if migrated["work_flow"]["flow"] == json!("m-flow") {
        migrated["work_flow"]["flow"] = json!("next-flow");
    }
    for (key, value) in migrated.as_object().unwrap() {
        assert_eq!(&applied[key], value, "{key}: {applied}");
    }
    p.ok(&["set", "nonstop"]);
    p.ok(&["set", "single", "--lane", "agent-3"]);
    let saved = p.profile();
    let want = json!({"default": "nonstop", "lanes": {"agent-3": "single"}});
    assert_eq!(saved["lane_run"], want, "{saved}");

    // A later `/moai project` run: the input carries the saved key and one changed answer.
    let mut input = saved.clone();
    input["purpose"] = json!("fixture changed");
    let plan = p.plan_and_apply(&input);
    // The plan still lists the key under drift, as the project workflow says: `lane-run set`
    // does not move the baseline. The apply keeps the key either way.
    assert_eq!(plan["drift"], json!(["lane_run"]), "{plan}");
    let after = p.profile();
    assert_eq!(after["lane_run"], want, "the apply kept the pick: {after}");
    assert_eq!(after["purpose"], json!("fixture changed"), "{after}");
    assert_eq!(p.ok(&["show"])["saved"], json!("nonstop"));
}

#[test]
fn pick_a_plan_input_without_the_saved_value_keeps_it_and_reports_drift() {
    let p = project();
    let first = p.profile();
    fs::remove_file(p.profile_path()).unwrap();
    p.plan_and_apply(&first);
    p.ok(&["set", "nonstop"]);
    let mut input = p.profile();
    input.as_object_mut().unwrap().remove("lane_run");
    input["purpose"] = json!("fixture changed");
    let plan = p.plan_and_apply(&input);
    // The key is not removed whether or not the input carries it, so the carried value of the
    // skill text is a rule of the input, not the only thing that keeps the pick.
    assert_eq!(plan["drift"], json!(["lane_run"]), "{plan}");
    assert_eq!(p.profile()["lane_run"], json!({"default": "nonstop"}));
}
