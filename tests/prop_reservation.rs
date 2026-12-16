//! Reservation state-machine property tests (SPEC-20261119-property-tests): under
//! random interleavings of the state machine in a temporary ledger, no card left in `review`
//! is without a held reservation, a card has at most one live reservation, and a path that two
//! cards' live reservations can both write is reported as an overlap, never refused
//! (SPEC-20261125-card-no-file-locks REQ-1: "the card ledger shall make the reservation and
//! answer each overlap as `overlaps`").
//! The cases share one temporary HOME — each case works only on its own three cards and, at
//! its end, walks them back through the system's own transitions (`reopen` then `release`,
//! an ended lease through `reclaim`), so earlier cases never block a later take — and nothing
//! touches the real HOME.

#[path = "common/prop.rs"]
mod prop;

mod common;

use common::home::TempHome;
use moai_cli::ledger::{self, WriteLedger};
use moai_cli::ledger::{reservation, workflow};
use moai_cli::scope;
use prop::run_property;
use rusqlite::params;

const PROJECT: &str = "prop";

/// Scope patterns drawn from a small alphabet, so collisions (and their overlap reports) happen:
/// `zone-a/**` overlaps `zone-a/sub/**`, and two cards may draw the same zone.
const SCOPES: &[&str] = &[
    "zone-a/**",
    "zone-a/sub/**",
    "zone-b/**",
    "shared/**",
    "src/**",
    "docs/*.md",
];

const SESSIONS: &[&str] = &["s0", "s1", "s2"];

/// The case count of the interleave property. SPEC-20261119's 1000-case floor (`MIN_CASES`)
/// stays for the other suites; user decision 340 lowers this one property after the Windows
/// land gate ran its 1000 cases in 507.5 s, past the 480 s wall ceiling (run 49880533670;
/// C-910's earlier Windows measurement of the same cases: 425.4 s — the two runs sit 19 %
/// apart). 350 cases at the slower gate rate project 177.6 s on Windows, inside half the
/// ceiling (240 s) with room for that spread; the Mac baseline of this change measured the
/// 1000 cases at 5.83 s real / 3.96 s CPU (2026-12-17, load 33.8). The invariants, the seed
/// replay (`PROP_SEED`·`PROP_ONLY`) and the per-case assertions are untouched; the coverage
/// floors below keep their calibrated fractions of the case count.
const INTERLEAVE_CASES: u64 = 350;

struct World {
    /// Kept alive (never read again): the temporary HOME the ledger lives in.
    _home: TempHome,
    w: WriteLedger,
    reader: ledger::ReadLedger,
}

fn setup_world() -> World {
    let home = TempHome::new();
    ledger::register(home.path(), PROJECT).unwrap();
    let w = ledger::open_write(home.path(), PROJECT).unwrap();
    let reader = ledger::open_read_only(home.path(), PROJECT).unwrap();
    World {
        _home: home,
        w,
        reader,
    }
}

fn db_now(w: &mut WriteLedger) -> i64 {
    w.with_write_tx(|_, now| Ok(now)).unwrap()
}

/// Three fresh `ready` cards for one case, in one write transaction.
fn fresh_cards(w: &mut WriteLedger) -> Vec<i64> {
    w.with_write_tx(|tx, now| {
        let mut ids = Vec::new();
        for _ in 0..3 {
            tx.execute(
                "INSERT INTO card (title, state, created_by, created_at, updated_at) \
                 VALUES ('prop', 'ready', 'test', ?1, ?1)",
                params![now],
            )?;
            ids.push(tx.last_insert_rowid());
        }
        Ok(ids)
    })
    .unwrap()
}

/// What one case's invariant check judged: review cards, live pairs of cards, and live pairs
/// whose patterns overlap (each of those must be reported by `reservation::overlaps`).
#[derive(Default, Clone, Copy)]
struct Judged {
    review_checks: u32,
    live_pairs: u32,
    overlap_pairs: u32,
}

/// REQ-7, REQ-8: the invariants for one case's cards, read-only: a review card keeps a held
/// reservation; a card has at most one live reservation (SPEC-20261125-card-no-file-locks REQ-6
/// keeps "a card is held by one reservation" while REQ-1 and REQ-2 allow overlapping scopes);
/// and for every pair of live reservations of two cards whose patterns can both write a path,
/// `reservation::overlaps` names the other card, both patterns and its holder (the `overlaps`
/// warning of a take). Returns what it judged — the audit of the first version (B1) showed a
/// checker that never runs is green and worthless.
fn assert_invariants(world: &mut World, cards: &[i64]) -> Judged {
    let conn = world.reader.conn();
    let now = db_now(&mut world.w);
    let mut live: Vec<reservation::Reservation> = Vec::new();
    let mut judged = Judged::default();
    for card in cards {
        let active: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM reservation WHERE card_id = ?1 \
                 AND status IN ('held', 'expired_candidate', 'held_for_review')",
                [card],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            active <= 1,
            "card {card} holds {active} active reservations"
        );
        let (state, _): (String, i64) = conn
            .query_row(
                "SELECT state, generation FROM card WHERE card_id = ?1",
                [card],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        let current = reservation::current(conn, *card).unwrap();
        if state == "review" {
            judged.review_checks += 1;
            let _held = current
                .as_ref()
                .filter(|r| r.status == "held" || r.status == "held_for_review")
                .unwrap_or_else(|| {
                    panic!("card {card} is left in review without a held reservation")
                });
        }
        if let Some(r) = current.filter(|r| r.lease_until > now) {
            live.push(r);
        }
    }
    for (i, a) in live.iter().enumerate() {
        for b in live.iter().skip(i + 1) {
            if a.card_id == b.card_id {
                continue;
            }
            judged.live_pairs += 1;
            // What a take of `a`'s card would be told about `b`'s card, asked now.
            let told = reservation::overlaps(conn, now, a.card_id, &a.write_scope).unwrap();
            for m in &a.write_scope {
                for t in &b.write_scope {
                    if !scope::card_overlap(m, t) {
                        continue;
                    }
                    judged.overlap_pairs += 1;
                    assert!(
                        told.iter().any(|o| o.other_card == b.card_id
                            && &o.mine == m
                            && &o.theirs == t
                            && o.holder == b.holder),
                        "live reservations of cards {} and {} both cover a path ({m} vs {t}) \
                         and the overlap is not reported: {told:?}",
                        a.card_id,
                        b.card_id
                    );
                }
            }
        }
    }
    judged
}

/// How many of each transition the run actually achieved — the audit of the first version
/// (B1) showed a driver can be green while exercising almost nothing, so the counts are
/// asserted against floors the run must clear.
#[derive(Default, Debug)]
struct Coverage {
    reserve: u32,
    renew: u32,
    release: u32,
    review: u32,
    reopen: u32,
    handoff: u32,
    reclaim: u32,
    aged: u32,
    review_checks: u32,
    live_pairs: u32,
    overlap_pairs: u32,
}

/// REQ-7: random interleavings; errors are legal refusals and are simply dropped. The world
/// is one temporary ledger for the whole property; each case takes three fresh cards and, at
/// its end, walks them back through the system's own transitions (`reopen` then `release`,
/// an ended lease through `reclaim`), so the next case starts overlap-free without the
/// harness manufacturing a state the state machine itself cannot reach.
#[test]
fn random_interleavings_keep_the_two_invariants() {
    let mut world = setup_world();
    let mut coverage = Coverage::default();
    run_property("reservation interleave", INTERLEAVE_CASES, |rng| {
        let cards = fresh_cards(&mut world.w);
        let scopes: Vec<Vec<String>> = cards
            .iter()
            .map(|_| vec![(*rng.pick(SCOPES)).to_string()])
            .collect();
        for _ in 0..10 {
            let at = rng.below(cards.len() as u64) as usize;
            let card = cards[at];
            let session = *rng.pick(SESSIONS);
            let scope = scopes[at].clone();
            // The fenced calls answer to the CURRENT reservation's holder and generation
            // (the card table can lag a handoff), the way a lane that holds the card knows them.
            let cur = reservation::current(world.reader.conn(), card).unwrap();
            let (holder, gen) = match &cur {
                Some(r) => (r.holder.as_str(), r.generation),
                None => ("", 0),
            };
            match rng.below(9) {
                0 => {
                    if reservation::reserve(&mut world.w, card, session, &scope, 60, None, None)
                        .is_ok()
                    {
                        coverage.reserve += 1;
                    }
                }
                1 => {
                    if reservation::renew(&mut world.w, card, holder, gen, 60).is_ok() {
                        coverage.renew += 1;
                    }
                }
                2 => {
                    if reservation::release(&mut world.w, card, holder, gen).is_ok() {
                        coverage.release += 1;
                    }
                }
                3 => {
                    if workflow::review(&mut world.w, card, holder, gen).is_ok() {
                        coverage.review += 1;
                    }
                }
                4 => {
                    if workflow::reopen(&mut world.w, card, holder, gen).is_ok() {
                        coverage.reopen += 1;
                    }
                }
                5 => {
                    let _ = workflow::done(&mut world.w, card, holder, gen, None);
                }
                6 => {
                    let to = *rng.pick(SESSIONS);
                    if reservation::handoff(&mut world.w, card, holder, gen, to).is_ok() {
                        coverage.handoff += 1;
                    }
                }
                7 => {
                    // Time passes: the lease ages out (the reclaim path's precondition).
                    let _ = world.w.with_write_tx(|tx, _| {
                        tx.execute(
                            "UPDATE reservation SET lease_until = lease_until - 600 \
                             WHERE card_id = ?1",
                            params![card],
                        )?;
                        Ok(())
                    });
                    coverage.aged += 1;
                }
                _ => {
                    if reservation::reclaim(
                        &mut world.w,
                        card,
                        session,
                        gen,
                        "prop",
                        "property case",
                        60,
                    )
                    .is_ok()
                    {
                        coverage.reclaim += 1;
                    }
                }
            }
        }
        let judged = assert_invariants(&mut world, &cards);
        coverage.review_checks += judged.review_checks;
        coverage.live_pairs += judged.live_pairs;
        coverage.overlap_pairs += judged.overlap_pairs;
        // This case's cards go back to `ready` through the system's own transitions, so the
        // next case's takes are not blocked by rows this case left behind. The holder and the
        // generation come from the reservation itself; a review card whose lease has ended is
        // reclaimed first (the system's own way back for it), then released.
        for card in &cards {
            for _ in 0..3 {
                let Some(r) = reservation::current(world.reader.conn(), *card).unwrap() else {
                    break;
                };
                let _ = workflow::reopen(&mut world.w, *card, &r.holder, r.generation);
                if reservation::release(&mut world.w, *card, &r.holder, r.generation).is_ok() {
                    break;
                }
                let reclaimer = *rng.pick(SESSIONS);
                if reservation::reclaim(
                    &mut world.w,
                    *card,
                    reclaimer,
                    r.generation,
                    "prop",
                    "case cleanup",
                    60,
                )
                .is_err()
                {
                    break;
                }
            }
        }
    });
    // The driver must actually exercise the state machine (audit B1): each floor sits far
    // below the observed count of a healthy run, as the same fraction of `INTERLEAVE_CASES`
    // the first 1000-case run pinned (350 cases → 175, 17, 17, 17, 1, 7, 1, 175, 17, 35, 7),
    // so the calibrated margins hold at any case count. A `PROP_ONLY` replay runs one case on
    // purpose, so the floors stand down for it (re-audit N7).
    if std::env::var("PROP_ONLY").is_err() {
        let cases = u32::try_from(INTERLEAVE_CASES).expect("the case count fits u32");
        assert!(coverage.reserve >= cases / 2, "{coverage:?}");
        assert!(coverage.renew >= cases / 20, "{coverage:?}");
        assert!(coverage.release >= cases / 20, "{coverage:?}");
        assert!(coverage.review >= cases / 20, "{coverage:?}");
        assert!(coverage.reopen >= cases / 200, "{coverage:?}");
        assert!(coverage.handoff >= cases / 50, "{coverage:?}");
        assert!(coverage.reclaim >= cases / 200, "{coverage:?}");
        assert!(coverage.aged >= cases / 2, "{coverage:?}");
        assert!(coverage.review_checks >= cases / 20, "{coverage:?}");
        assert!(coverage.live_pairs >= cases / 10, "{coverage:?}");
        assert!(coverage.overlap_pairs >= cases / 50, "{coverage:?}");
    }
}

/// C-953 (SPEC-20261210-landed-reservations REQ-4, REQ-5): the landing release — a review
/// card with a held reservation and an open criterion releases the reservation without
/// flipping the state, the criteria and history stay, and a card with no held reservation
/// releases nothing.
#[test]
fn a_landing_releases_the_reservation_and_keeps_the_card_open() {
    let mut world = setup_world();
    let card = fresh_cards(&mut world.w)[0];
    reservation::reserve(
        &mut world.w,
        card,
        "s0",
        &["src/**".to_string()],
        3600,
        Some("/wt"),
        Some("branch"),
    )
    .unwrap();
    world
        .w
        .with_write_tx(|tx, now| {
            tx.execute(
                "UPDATE card SET state = 'review' WHERE card_id = ?1",
                [card],
            )?;
            tx.execute(
                "INSERT INTO card_ac (card_id, seq, text, status, updated_at) \
                 VALUES (?1, 1, 'ci green', 'open', ?2)",
                params![card, now],
            )?;
            Ok(())
        })
        .unwrap();
    // The landing release: the landed head is its own authority — no holder fence, no lease
    // check, the leader that landed the head is the by.
    let released =
        reservation::release_at_landing(&mut world.w, card, "leader", &"a".repeat(40), &[])
            .unwrap();
    let r = released.expect("the held reservation is released");
    assert_eq!(r.status, "released");
    assert_eq!(r.holder, "s0");
    world
        .w
        .with_write_tx(|tx, _| {
            // REQ-5: the card stays `review` with its criterion — no `ready` flip.
            let state: String = tx
                .query_row("SELECT state FROM card WHERE card_id = ?1", [card], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap();
            assert_eq!(state, "review");
            let open: i64 = tx
                .query_row(
                    "SELECT count(*) FROM card_ac WHERE card_id = ?1 AND status = 'open'",
                    [card],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap();
            assert_eq!(open, 1);
            let payload: String = tx
                .query_row(
                    "SELECT payload FROM event WHERE card_id = ?1 AND kind = 'release' \
                     ORDER BY event_id DESC LIMIT 1",
                    [card],
                    |r| r.get::<_, String>(0),
                )
                .unwrap();
            assert!(payload.contains("\"reason\":\"landed\""), "{payload}");
            Ok(())
        })
        .unwrap();
    // Idempotent: a second landing release releases nothing.
    let again = reservation::release_at_landing(&mut world.w, card, "leader", &"a".repeat(40), &[])
        .unwrap();
    assert!(again.is_none(), "nothing left to release: {again:?}");
}

/// C-953 (note 14407, REQ-4's letter): a landing whose PASS verdict holds criteria open
/// keeps the reservation `held` — the lane's work remains — and the lane's criterion
/// marking then succeeds without a fence conflict.
#[test]
fn a_landing_with_verdict_held_criteria_keeps_the_reservation() {
    let mut world = setup_world();
    let card = fresh_cards(&mut world.w)[0];
    reservation::reserve(
        &mut world.w,
        card,
        "s0",
        &["src/**".to_string()],
        3600,
        Some("/wt"),
        Some("branch"),
    )
    .unwrap();
    world
        .w
        .with_write_tx(|tx, now| {
            tx.execute(
                "UPDATE card SET state = 'review' WHERE card_id = ?1",
                [card],
            )?;
            tx.execute(
                "INSERT INTO card_ac (card_id, seq, text, status, updated_at) \
                 VALUES (?1, 1, 'ci green', 'open', ?2), \
                        (?1, 2, 'the lane doc', 'open', ?2)",
                params![card, now],
            )?;
            Ok(())
        })
        .unwrap();
    // The verdict holds criterion 2 open: the lane's work remains.
    let released =
        reservation::release_at_landing(&mut world.w, card, "leader", &"a".repeat(40), &[2])
            .unwrap();
    assert!(
        released.is_none(),
        "the reservation stays held: {released:?}"
    );
    // The lane's criterion marking then succeeds — no fence conflict.
    let marked = workflow::set_criterion(
        &mut world.w,
        card,
        "s0",
        1,
        2,
        workflow::CriterionChange::Met {
            evidence: "the lane doc rewritten",
        },
    )
    .unwrap();
    assert_eq!(marked.status, "met", "{marked:?}");
    // The reservation stays held through it.
    let current = reservation::current(world.w.conn(), card)
        .unwrap()
        .expect("the reservation is still held");
    assert_eq!(current.status, "held");
}
