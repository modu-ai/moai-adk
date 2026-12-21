//! `moai card` (#3070). `command` is what `card list | show | add` do with the ledger and
//! `dispatch` what `card ready | take | release | handoff` do; `work` is the rest of a card's
//! life (`card next | note | criterion | pr | review | done | renew | check`, card C-53). The
//! other modules need no ledger connection.
//!
//! `export_format` is the file format of the ledger export: plain values in, bytes out, and
//! the same bytes back in; `export_dir` puts those bytes in a folder and reads them out, under the
//! rules a user's own folder needs. `export_db` reads the ledger's five exported tables into
//! those rows, and `command::export` joins the three for `card export`; restoring from a folder
//! is not here yet. `input` checks what a user types for `card add` and reads a card's name
//! (`C-12`, `#3066`). `spec_link` is the card's link to the SPEC it works on (`card spec`,
//! SDD-4). `inbox` is the leader's read-only list of the lane notes that wait for an answer
//! (`card inbox`, card C-116). `precheck` is the leader's read-only look before readying or
//! dispatching a card (card C-96): already-done on the tip, or colliding with a recorded
//! decision. `finish` is the leader's one-step close of a landed or reported card
//! (`card finish`), and `landed` is what `card next` and `finish` read of git to know a card
//! already landed (SPEC-20261121-card-finish). `wait` is a lane's read-only wait for the next
//! note on its cards or an announcement to all lanes, with a timeout (`card wait`,
//! SPEC-20261122-card-wait). `ready_receipt` is the check `card note` makes before it keeps a
//! `LANE-READY-INTEGRATION` or `REPAIRED` note: the head needs a PASS `check affected` receipt
//! (SPEC-20261124-ready-receipt-gate). `orchestrate` is the coordination window's read-only plan
//! of one round: the lanes, the dispatches, the clears, the audit requests, the landing queue
//! and what waits for the user (`card orchestrate plan`, SPEC-20261124-orchestrate-plan).
//! `query` is the leader's read-only answer about many cards, the live reservations and notes by
//! number in one call (`card query`, SPEC-20261126-card-read-queries). `ended_holders` is the
//! read-only sorting of the cards of an ended holder by what is left to do
//! (`card stats --ended-holders`, SPEC-20261213-ended-holder-cards). `status` is one read-only
//! line per lane and open card with its stage (`card status`, SPEC-20261215-lane-status-line).
//! `rejoin` is the leader's one step that puts a stale head on the new tip as a join, clean or
//! resolved, keeps it under `refs/moai/rejoin/` and assigns the reviewer of the changed lines
//! (`card rejoin`, SPEC-20261219-land-queue-auto-rejoin).

pub mod adopt;
pub mod audit_stats;
pub mod auditor_candidates;
pub mod base_failures;
pub mod ci_check;
pub mod ci_check_os;
pub mod cleanup;
pub mod command;
pub mod dispatch;
pub mod drift;
pub mod early_reclaim;
pub mod ended_holders;
pub mod export_db;
pub mod export_dir;
pub mod export_format;
pub mod finish;
pub mod follow;
pub mod guard;
pub mod health;
pub mod hold_candidates;
pub mod inbox;
pub mod input;
pub mod land;
pub mod landed;
pub mod note_terms;
pub mod offer;
pub mod orchestrate;
pub mod overlap;
pub mod precheck;
pub mod query;
pub mod ready_leftovers;
pub mod ready_receipt;
pub mod ready_receipt_docs;
// Under `land/` so the tier 2 floor prefix `src/card/land` covers it; the path stays `card::rejoin`.
#[path = "land/rejoin.rs"]
pub mod rejoin;
pub mod remote_copy;
pub mod repair;
pub mod rescue;
pub mod resume_pick;
pub mod review_brief;
pub mod roles;
pub mod run_record;
pub mod self_pull;
pub mod similar;
pub mod size_cap;
pub mod spec_link;
pub mod split;
pub mod stale;
pub mod stats;
pub mod status;
pub mod submit;
pub mod sweep;
pub mod take_scope;
pub mod timeline;
pub mod triage;
pub mod verdict;
pub mod wait;
pub mod wip_limit;
pub mod work;
