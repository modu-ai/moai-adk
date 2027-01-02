//! `card` (#3070): the project's local cards. One word, one action each; the logic is
//! `moai_cli::card::command`, `dispatch` and `work` (card C-53: the work and finish path), and
//! `spec_link` for `card spec` (SDD-4).

use std::path::PathBuf;

/// Work with the project's local cards
///
/// `moai card <action>` reads and writes the cards of the project's local ledger (#3068, #3070).
/// Every action's help starts with what it does to the ledger: `Reads the ledger only.` or
/// `Writes the ledger.` None of them creates the ledger file; that is `ledger-register-apply`.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum OrchestrateAction {
    /// Reads the ledger only. Print the plan of one round; nothing is sent, started or landed
    ///
    /// Reads the ledger only. Prints `window`, `lanes`, `actions` (`clear`, `dispatch`, `audit`,
    /// `blocked`, each with a stable `key`), `land_queue`, `superseded`
    /// (passed heads that are no longer their card's current head, with no `card land` line),
    /// `attention` and `host`. Two plans of
    /// an unchanged ledger and registry are equal. `--agents-json` reads a file in the shape of
    /// `claude agents --json`; without it the host is `not_read`. A project without a ledger has
    /// an empty plan (`ledger: "absent"`, exit 0) and nothing is created.
    ///
    /// Examples:{n}  moai card orchestrate plan --project .
    Plan {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// A file in the shape of `claude agents --json` (a JSON array); never run for you.
        #[arg(long)]
        agents_json: Option<PathBuf>,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
}

#[derive(clap::Subcommand)]
enum Action {
    /// Reads the ledger only. List the project's cards, oldest first
    ///
    /// Reads the ledger only. Prints each card's name (`C-12`), title, kind, state, priority and
    /// source. A project without a ledger has no cards (`ledger: "absent"`, exit 0) and nothing is
    /// created.
    ///
    // The examples render through clap's `{n}` marker: the derive merges the lines of one
    // doc-comment paragraph with single spaces and trims each line's leading spaces, so every
    // example must keep its `Examples:{n}  ` and `{n}  ` separators on one source line, and a
    // multi-word option value needs its quotes. @cc:careful
    /// Examples:{n}  moai card list --project .
    List {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// Only cards in this state (`draft`, `ready`, `active`, `review`, `done`, `hold`).
        #[arg(long)]
        state: Option<String>,
        /// Only cards whose title starts with this text (case-sensitive, taken as typed; not empty,
        /// no control character). The flaky rule's cards are `flaky: <test>`: `--title-prefix
        /// "flaky: "`.
        #[arg(long)]
        title_prefix: Option<String>,
        /// Show withdrawn cards too: the default list omits every card a `card.withdraw` event
        /// marks.
        #[arg(long)]
        all: bool,
        /// Also show the landed-unfinished group: the review cards that carry a landed record
        /// and still hold open criteria (SPEC-20261210-landed-reservations REQ-3), as the
        /// `landed_awaiting` array beside the cards.
        #[arg(long)]
        landed_unfinished: bool,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Release the held reservations of every review card that carries a
    /// landed record
    ///
    /// Writes the ledger. One command for the leader (SPEC-20261210-landed-reservations
    /// REQ-8): every review card whose `card.landed` event names a head has its held
    /// reservation released — the landed head is each release's own authority — and the
    /// answer names each released card. A review card without a landed record is refused its
    /// release and untouched. `--by` must be `leader`.
    ///
    /// Examples:{n}  moai card release-landed --by leader
    ReleaseLanded {
        /// Who releases: `leader`.
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Show one card with its criteria, notes and links
    ///
    /// Reads the ledger only. The card is named `C-12` (the ledger's number) or `#3066` (the number
    /// it came from on its code host; refused when more than one card has that number).
    ///
    /// Examples:{n}  moai card show C-12
    Show {
        /// `C-12` or `#3066`.
        card: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Show the events of one card, oldest first
    ///
    /// Reads the ledger only. The ledger is opened read-only with a wait of at most 250
    /// milliseconds, the events are read in one read transaction (at most `--limit`, 1 to 500,
    /// default 50) and the connection is closed before anything is printed, so a reader never
    /// holds a writer's commit. Each event has its time, kind, session, lane name (the author of
    /// the newest note that session wrote on this card, else null) and the plain fields of its
    /// payload; a note event also shows the note's author and first line. The answer names the
    /// current owner, and `next` and `end` are opaque cursors: hand `next` back as `--after` to
    /// read what follows, with no gap and no overlap; `--after` never waits for new events. The
    /// `renew` bookkeeping events are left out unless `--all`; a rejected call (`fence_reject`)
    /// always shows. The card is named `C-12`.
    ///
    /// Examples:{n}  moai card timeline C-12
    Timeline {
        /// `C-12`.
        card: String,
        /// The `next` or `end` of an earlier answer for this card: only the events after it.
        #[arg(long)]
        after: Option<String>,
        /// The most events to read, 1 to 500 (default 50).
        #[arg(long, allow_negative_numbers = true)]
        limit: Option<i64>,
        /// Also show the bookkeeping events (`renew`).
        #[arg(long)]
        all: bool,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Show what a dispatch should know before it starts: commits and
    /// PRs already naming the card, its SPEC folders, and decision notes colliding with the
    /// card's scope or criteria
    ///
    /// Reads the ledger only. Also reads the project's git history (nothing is written, no
    /// network is used): commits of `--integration-ref` (default: the current branch's
    /// upstream) whose subject, body or `Moai-Spec:` trailer names the card, the SPEC the
    /// ledger links to it, the SPEC folders naming it, and every `decision` note sharing a
    /// path with the card's write scope or a phrase from its criteria (card C-96, W3).
    ///
    /// Examples:{n}  moai card precheck C-12
    Precheck {
        /// `C-12` or `#3066`.
        card: String,
        /// The integration ref to scan (default: the current branch's upstream).
        #[arg(long)]
        integration_ref: Option<String>,
        /// Scan at most this many commits (default 500; the report names a cut-short scan).
        #[arg(long)]
        max_commits: Option<usize>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Writes files only inside --out. Export every card to a folder
    ///
    /// Reads the ledger only. Writes files only inside --out. Writes `index.json`, `events.jsonl`
    /// and one `C-<n>.md` per card (title, body, criteria, notes, links) into an empty or new
    /// folder; the same ledger gives the same bytes. Nothing already in the folder is replaced,
    /// and a project without a ledger gets `ledger not found` and no folder.
    ///
    /// The export is private to you (new folder 0700, files 0600; an existing empty folder that
    /// others can open is refused: `chmod 700` it first) and holds what the ledger holds: card
    /// text, criteria, notes, links and every event with its payload, which includes reservation
    /// holders (session ids) and lease times. Look at it before you share it. The folder may not be inside
    /// `<HOME>/.moai`. Links in the parent folders are followed; the real path is printed as `out`.
    ///
    /// Examples:{n}  moai card export --out cards-export
    Export {
        /// The folder to write: new, or empty and closed to other users (its parent must exist).
        #[arg(long)]
        out: PathBuf,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Add a card in the draft state
    ///
    /// Writes the ledger. Stores one `draft` card, its acceptance criteria (numbered from 1 in the
    /// order given) and one `card.add` event in a single transaction. The ledger must already
    /// exist; this action never creates it (`ledger-register-plan`, then `ledger-register-apply`).
    ///
    /// An open card (not `done`, withdrawn or folded) that looks like the new one, by the words of
    /// the title and body, a shared `--scope` path or a card number the text names, refuses the
    /// add and writes nothing: the answer lists the candidates (name, state, title, why). Update
    /// that card instead (`card note`, `card criterion-add`, `card scope`). When the new card is a
    /// different one, add it again with `--differs-from <card>` for every candidate and
    /// `--differs-because "<why>"`; the reason is kept on the `card.add` event.
    ///
    /// Examples:{n}  moai card add --title fix-login --ac login-works --scope src/login.rs
    Add {
        /// The card's title: one line, 1 to 300 characters.
        #[arg(long)]
        title: String,
        /// The card's body (default empty; at most 1 MiB, no NUL).
        #[arg(long, default_value = "")]
        body: String,
        /// `task` (default), `feature`, `fix`, `docs`, `research`, `audit` or `chore`.
        #[arg(long)]
        kind: Option<String>,
        /// `p0` to `p3` (default `p2`).
        #[arg(long)]
        priority: Option<String>,
        /// A path the card may change, relative with `/` (repeat for more).
        #[arg(long = "scope")]
        scope: Vec<String>,
        /// An acceptance criterion, one line (repeat for more; numbered from 1).
        #[arg(long = "ac")]
        criteria: Vec<String>,
        /// The SPEC the card names (`SPEC-<yyyymmdd>-<slug>`). The card and its link are one
        /// write, and a SPEC that already has a card that is not `done` refuses the add unless
        /// `--follow-up`, `--follow-up-of` or `--split-of` is given.
        #[arg(long, value_name = "SPEC_ID")]
        spec: Option<String>,
        /// With `--spec`: a follow-up card of the SPEC. A SPEC may have several open follow-up
        /// cards.
        #[arg(
            long = "follow-up",
            requires = "spec",
            conflicts_with_all = ["split_of", "follow_up_of"]
        )]
        follow_up: bool,
        /// With `--spec`: a follow-up card that names the card it follows; that card must name
        /// the same SPEC.
        #[arg(
            long = "follow-up-of",
            requires = "spec",
            value_name = "CARD",
            conflicts_with = "split_of"
        )]
        follow_up_of: Option<String>,
        /// With `--spec`: the card this one is split from; it must name the same SPEC.
        #[arg(long = "split-of", requires = "spec", value_name = "CARD")]
        split_of: Option<String>,
        /// An open card that looks like this one and is a different card (repeat for more); it
        /// needs `--differs-because`. Name every candidate the refusal lists.
        #[arg(
            long = "differs-from",
            value_name = "CARD",
            requires = "differs_because"
        )]
        differs_from: Vec<String>,
        /// Why the card is different from the ones in `--differs-from`: one line, at most 300
        /// characters; kept on the `card.add` event.
        #[arg(
            long = "differs-because",
            value_name = "TEXT",
            requires = "differs_from"
        )]
        differs_because: Option<String>,
        /// Who adds the card (default `user`).
        #[arg(long)]
        by: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Make a draft card ready to be taken
    ///
    /// Writes the ledger. A `draft` (or `hold`) card becomes `ready`, with one `card.ready` event.
    /// A card with no `open` or `met` criterion is refused and the answer names `card criterion-add`:
    /// such a card could never be closed. A `hold` card that names a SPEC without a relation is
    /// refused with `conflict in spec` while that SPEC has another open card (a card that is
    /// neither `done` nor `hold`): add a new card with `card add --spec <SPEC> --follow-up`, or add
    /// the work to the open card with `card criterion-add`. The ledger must already exist.
    ///
    /// Examples:{n}  moai card ready C-12
    Ready {
        /// `C-12`.
        card: String,
        /// Who does it (default `user`).
        #[arg(long)]
        by: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Set the write scope of a card, or widen a held card's
    ///
    /// Writes the ledger. Replaces the write scope of a `draft` or `ready` card that nobody holds,
    /// with one `card.scope` event that keeps the old scope, the new one and `--by`. `card next`
    /// skips a card without a write scope (`empty_scope`); this is how such a card gets one.
    /// A card that has an active reservation (`active` or `review`) is widened instead, under
    /// the same generation: no release and no retake, and the holder, lease, worktree and branch
    /// stay. A held card's scope only grows: the list must keep every pattern the reservation
    /// has (a list that leaves one out is a `conflict` naming it), and a pattern that another card's reservation also covers
    /// is added all the same and named in `overlaps` (no file lock). `--reason` is
    /// required for a held card; the `card.scope` event records `--by`, the reason, the
    /// generation and the holder; the card's own scope is not changed, so a later `card take`
    /// without `--scope` still reads the old one. `--generation` is the generation the caller
    /// read (`card show`): given, the card's live reservation must be at that generation, else
    /// `conflict` naming the generation it has (or that the card is not held) and nothing is
    /// written; left out, nothing is checked. Each entry is checked as `add --scope` checks it.
    /// An entry that the scope does not hold yet and that overlaps a `shared_files` entry of the
    /// project profile is refused: write that file in short with `card line-lease`.
    /// Any other state is refused (`conflict`) with its state and holder, and nothing is
    /// written.
    ///
    /// Examples:{n}  moai card scope C-12 --scope src/login.rs --by leader --reason "review needs the fixture"
    Scope {
        /// `C-12`.
        card: String,
        /// A path the card may change, relative with `/` (repeat for more; replaces them all, and
        /// for a held card the list must contain the current patterns plus the new ones).
        #[arg(long = "scope", required = true)]
        scope: Vec<String>,
        /// Who sets it, one line (for example `leader`).
        #[arg(long)]
        by: String,
        /// Why, one line of 1 to 500 characters; required to widen a held card.
        #[arg(long)]
        reason: Option<String>,
        /// The generation the card has now (`card show` prints it); a card at another
        /// generation, or one nobody holds, is a `conflict`. Left out, nothing is checked.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        generation: Option<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Take a ready card for a holder
    ///
    /// Writes the ledger. Reserves the card for this session: the next generation, a lease from the database
    /// clock, its write scope and `ready` → `active`. The scope is the given `--scope`, else the
    /// card's own; a card with no scope of its own is filled from the `write:` list of the SPEC
    /// it names (every entry must be a path or a glob, a path named twice is merged), else from
    /// its last reservation, and the filled or given scope is then kept on the card (the answer's
    /// `scope_source` is `given`, `card`, `spec` or `last_reservation`). With no source the take
    /// is refused and names `card take <C-n> --scope <path>` and `card scope <C-n> --scope <path>`.
    /// A `--scope` value is one path: a comma in it is refused.
    /// A path that overlaps a `shared_files` entry of the project profile is never reserved
    /// whole: a given or own scope that holds one is refused, a scope filled from a SPEC or a
    /// last reservation leaves it out and names it in `warnings`; write the file in short with
    /// `card line-lease`.
    /// Refused when the card is not `ready`, is already held, has no `open` or `met` criterion
    /// (the answer names `card criterion-add`). A scope that overlaps another
    /// card's reservation is no reason to refuse: the answer's `overlaps` names it. The answer's `generation` is what `release` and
    /// `handoff` need. The holder is this session's own id (`CLAUDE_CODE_SESSION_ID` or
    /// `CODEX_THREAD_ID`), never typed; a session without one is refused. The answer's `spec`
    /// is the SPEC the card names (`card spec`) and its status; `warnings` names a card that
    /// changes the repository without an approved SPEC, and `--require-approved-spec` refuses
    /// that card instead (`invalid_input`, nothing taken).
    ///
    /// Examples:{n}  moai card take C-12 --scope src/login.rs --worktree lane-wt --branch lane-fix
    Take {
        /// `C-12`.
        card: String,
        /// Lease length in seconds, 60 to 86400 (default 14400).
        #[arg(long)]
        lease_secs: Option<i64>,
        /// A path pattern the holder may write, repeat for more (default: the card's own scope,
        /// else the SPEC's `write:` list, else its last reservation's scope).
        #[arg(long = "scope")]
        scope: Vec<String>,
        /// The worktree the holder works in: an absolute path is recorded as given, a relative
        /// one is resolved against the folder the command runs in and recorded as the absolute
        /// top of the checkout it names (refused when that folder is not the top of one).
        #[arg(long)]
        worktree: Option<String>,
        /// The branch the holder works on.
        #[arg(long)]
        branch: Option<String>,
        /// Refuse, instead of warn, when a card that changes the repository has no approved SPEC.
        #[arg(long)]
        require_approved_spec: bool,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Withdraw a draft, ready, active or review card
    ///
    /// Writes the ledger. Marks the card withdrawn: it moves to `hold`, one `card.withdraw`
    /// event records the reason and the by with the writing session, `card take` refuses it
    /// naming the reason, and the default `card list` hides it (`--all` shows it). The ledger
    /// schema is unchanged: the six state values are pinned by its CHECK, so the marker is the
    /// free event kind, not a new value. A `draft`, `ready`, `active` or `review` card that
    /// nobody holds is withdrawn by anyone. A card whose `held` lease has ended is withdrawn only
    /// with `--by leader`, which ends that reservation as `released` and records who held it; a
    /// live lease, and a reservation that is not `held`, are refused. A legacy `hold` card — no
    /// structured HOLD in force and no `card.withdraw` or `card.fold` event — is closed only
    /// with `--by leader`.
    ///
    /// Examples:{n}  moai card withdraw C-12 --reason "duplicate of C-14" --by leader
    Withdraw {
        /// The card to withdraw (`C-12` or `#3066`).
        card: String,
        /// Why the card is withdrawn (one line, 1..=500 characters).
        #[arg(long)]
        reason: String,
        /// Who withdraws it (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// The HOME to use (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Fold a duplicate card into another
    ///
    /// Writes the ledger. The card moves to `hold`, one `card.fold` event records the card it
    /// folds into, the reason and the by with the writing session, and one `relates` link runs
    /// from the card to the target. Its notes, criteria and links stay readable, `card next`
    /// never offers it, `card take` refuses it naming the target, and the default `card list`
    /// hides it (`--all` shows it). The target must exist and must not be `hold`. The card must
    /// be one `card withdraw` takes, with the same rule for a lapsed lease: only `--by leader`
    /// folds a card whose `held` lease has ended, and that ends the reservation as `released`.
    /// `card ready` takes a folded card back. A legacy `hold` card — no structured HOLD in force
    /// and no `card.withdraw` or `card.fold` event — is closed only with `--by leader`.
    ///
    /// Examples:{n}  moai card fold C-12 --into C-14 --reason "duplicate of C-14" --by leader
    Fold {
        /// The card to fold (`C-12` or `#3066`).
        card: String,
        /// The card it folds into (`C-14`).
        #[arg(long)]
        into: String,
        /// Why the card is folded (one line, 1..=500 characters).
        #[arg(long)]
        reason: String,
        /// Who folds it (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// The HOME to use (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Return the cards whose lease ended long ago to ready
    ///
    /// Writes the ledger. Every `active` card whose `held` lease ended at least the grace period
    /// ago (the profile key `lease_sweep_hours`, 24 hours without it) goes back to `ready`: its
    /// reservation ends as `released`, one `card.sweep` event and one note on the card name the
    /// old holder, generation, lease end, worktree and branch. It is not a reclaim: the card
    /// keeps its generation, uses none of its three reclaims, and its branch, worktree and notes
    /// are not touched. A card inside the grace period, a card in `review`, a reservation that
    /// is not `held` and a lease renewed after the listing are left as they are and listed as
    /// skipped. Only `--by leader` sweeps. Name one card to sweep only it; `--dry-run` lists
    /// and writes nothing.
    ///
    /// Examples:{n}  moai card sweep --by leader --dry-run
    Sweep {
        /// One card to sweep (`C-12`); without it, every card with an ended lease past the grace.
        card: Option<String>,
        /// List the cards that would be swept and the ones left alone, and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Who sweeps; only `leader` is accepted.
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Put a structured HOLD on a draft or ready card
    ///
    /// Writes the ledger. One `card.hold` event records the category (`money`, `legal`,
    /// `external_contract`, `secret`, `real_data` or `other`), the reason and the by with the
    /// writing session; the card keeps its state. `card next` then lists the card as skipped
    /// with the reason `hold`, `card take` refuses it before any reservation or worktree, and
    /// `card show` carries the HOLD. Only a person's `card unhold` lifts it: a note that says
    /// HOLD or lifts it in free text changes nothing. A card that is held, done, withdrawn or
    /// already on HOLD is refused and nothing is written.
    ///
    /// Examples:{n}  moai card hold C-12 --category money --reason "waiting for the user's pick" --by leader
    Hold {
        /// The card (`C-12` or `#3066`).
        card: String,
        /// `money`, `legal`, `external_contract`, `secret`, `real_data` or `other`.
        #[arg(long)]
        category: String,
        /// Why the card is on HOLD (one line, 1..=500 characters).
        #[arg(long)]
        reason: String,
        /// Who sets it (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to use (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Lift the structured HOLD of a card
    ///
    /// Writes the ledger. One `card.unhold` event ends the `card.hold` in force; this command is
    /// the only writer of that event, so run it only when the decision behind the HOLD is made.
    /// A card with no HOLD in force is refused and nothing is written.
    ///
    /// Examples:{n}  moai card unhold C-12 --reason "the pick is made" --by leader
    Unhold {
        /// The card (`C-12` or `#3066`).
        card: String,
        /// Why the HOLD is lifted (one line, 1..=500 characters).
        #[arg(long)]
        reason: String,
        /// Who lifts it (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to use (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Record that a card needs another card done first
    ///
    /// Writes the ledger. One active `blocks` link runs from the needed card to this one and one
    /// `card.prereq` event records the by. `card next` lists this card as skipped with the
    /// reason `prerequisite` naming the cards that are not done, and `card take` refuses it
    /// before any reservation (and again inside the reservation transaction). A second call for
    /// the same pair changes nothing (`created: false`). A card that needs itself, or one the
    /// needed card already needs through any number of cards, is refused and the answer names
    /// the loop. A withdrawn card no longer counts as unfinished; a folded one still does.
    /// `--remove` takes the link back: it becomes `retired` (the row stays), one
    /// `card.prereq_remove` event records the by, and the answer has `removed` (`false` and
    /// nothing written when there is no active link). Adding the pair again makes the same row
    /// active after the loop check.
    ///
    /// Examples:{n}  moai card prereq C-12 --needs C-14 --by leader
    Prereq {
        /// The card that waits (`C-12` or `#3066`).
        card: String,
        /// The card that has to be done first (`C-14`).
        #[arg(long)]
        needs: String,
        /// Who records it (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// Take the link back instead of adding it.
        #[arg(long)]
        remove: bool,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to use (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. List open cards whose text says HOLD but that have no structured HOLD
    ///
    /// Reads the ledger only. Each open card (draft, ready, active or review) with no `card.hold`
    /// in force whose body or a note has the capital word HOLD is listed with the note id (or
    /// the body) and a short quote of the line. The list is a hint: nothing is written and
    /// `card next` and `card take` ignore it. When a candidate is a real HOLD, a person runs
    /// `card hold` for it.
    ///
    /// Examples:{n}  moai card hold-candidates --project .
    HoldCandidates {
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Also reads git objects (nothing is written).
    ///
    /// Reads the ledger only. Also reads git objects (nothing is written). Answers the verdict
    /// `card review` would give for a head, before the card is sent to review or landed:
    /// `refuse` (a tier 2 head whose card names no approved SPEC; `problem` holds the text
    /// `card review` refuses with and `floor_paths` the tier 2 paths), `ok`, or `not_checked`
    /// (the head, the profile or the reservation cannot be read; `reason` says which). All three
    /// exit 0. `warnings` names a `Moai-Spec` trailer that differs from the card's linked SPEC.
    /// Without `--head` the head is the tip of the card's reserved branch; any session may ask.
    ///
    /// Examples:{n}  moai card spec-gate C-12
    SpecGate {
        /// The card to judge (`C-12`).
        card: String,
        /// The commit to judge (40 lowercase hex); default the tip of the reserved branch.
        #[arg(long)]
        head: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Record that this card's head landed on the local integration branch
    ///
    /// Writes the ledger. A `review` card gains one `card.landed` event naming the head and the
    /// by, with the writing session as the actor (NeXT-Flow, SPEC-20261120-card-done-mflow). The
    /// head must be 40 lowercase hex. A `ready` card (sent back after its audit) gains the event
    /// only with `--by leader`, when a verdict of the card names exactly the head, the newest
    /// verdict of every reviewer on it is a PASS and no reviewer held a reservation of the card;
    /// the event then carries `from_state` `ready`. Any other state is refused naming `ready`
    /// and `review`. `card done` then closes the card without a pull request
    /// when the profile's work flow is NeXT-Flow and the head sits inside the profile's
    /// integration branch.
    ///
    /// Examples:{n}  moai card landed C-12 --head <head> --by leader
    Landed {
        /// The card whose head landed (`C-12` or `#3066`).
        card: String,
        /// The head sha that landed (40 lowercase hex).
        #[arg(long)]
        head: String,
        /// Who records the landing (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to use (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Move the open criteria of a landed card to a new card
    ///
    /// Writes the ledger. For a card in `active` or `review` whose `--head` landed on the
    /// integration branch but that still has open criteria: proves and records the landing, takes
    /// the reservation over as this session unless its own live lease holds it (a refused
    /// `card reclaim` stops the command with nothing else changed), adds a new `draft` card that
    /// carries the open criteria (linked `--split-of` when the card names a SPEC), withdraws each
    /// of them on the old card with `moved to C-n`, and closes the old card on the landing. A
    /// card with no met criterion cannot close, so it is withdrawn instead, without a reclaim
    /// and only once its lease ended: its criteria are copied and stay open on the withdrawn
    /// card, and a lease that still runs is refused before anything is written. A card with no
    /// open criterion is refused (use `card finish`). A second run moves only what is still
    /// open, to the card the first run added; it is refused when that card does not carry every
    /// open criterion. Also refused, with no card added: a state other than `active` or
    /// `review`, a held `met` criterion, and a close of the split that would be refused (an
    /// unproven landing, a HOLD, the verdict check of the landing). A `review` card whose reservation is `released` has nothing to reclaim: only
    /// `--by leader` splits it, the old card closes with the moved criteria withdrawn, and
    /// reviewer holds on them do not follow to the new card.
    ///
    /// Examples:{n}  moai card split C-12 --head <head> --by leader
    Split {
        /// The card to split (`C-12`).
        card: String,
        /// The head that landed (40 lowercase hex).
        #[arg(long)]
        head: String,
        /// The new card's title (default: the old card's name and `remaining criteria`).
        #[arg(long)]
        title: Option<String>,
        /// Who splits the card (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Name the auditor of a card in review
    ///
    /// Writes the ledger. One `card.audit_assigned` event for a card in `review` with the
    /// auditor's identity and `--by leader`; only the leader word assigns. Refused (`conflict`)
    /// when the identity holds or ever held a reservation of the card, in any spelling (ASCII
    /// case and a `:<12hex>` worktree suffix are ignored), and when the card is not in review. A
    /// `ready` card takes the assignment only for the reviewer of a PASS verdict of the card
    /// (`conflict` for any other identity); no other state does.
    /// Refused too (`conflict`, reason `commit_author`) when the identity wrote a commit of the
    /// card's READY range (a `Moai-Session` trailer in `base..head`); a range whose authors cannot
    /// be read refuses nothing and the answer carries a `warnings` line instead.
    /// The value resolves through the clone's session registry, by a full session id (hex
    /// digits and dashes, 8 to 64 characters, optionally followed by `:` and 12 hex digits) or
    /// by a lane name such as `agent-4`; a value that resolves to neither refuses, and a short
    /// id is never expanded. Nothing is written then.
    /// `card review` and `card submit` assign the first candidate of `card auditor-candidates` by
    /// themselves (event actor `auto`); this command is for the leader's own pick.
    ///
    /// Examples:{n}  moai card assign C-12 --auditor <session-id> --by leader
    Assign {
        /// The card, `C-12`.
        card: String,
        /// The auditor's identity: a full session id (optionally `:<12hex>`) or a lane name
        /// the registry resolves, one word.
        #[arg(long)]
        auditor: String,
        /// Who assigns: `leader`.
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to use (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. List the lanes that may audit a card, and why the others may not
    ///
    /// Reads the ledger only. The ledger is opened read-only and nothing is written. Prints
    /// `candidates` (a lane, its session and its `open_assigned` count, fewest open reviews first,
    /// then by lane name), `excluded` (each other registered agent lane with the first reason:
    /// `lease_ended`, `no_session_id`, `author`, `commit_author`, `no_ready_range`,
    /// `range_unreadable` or `busy`), the card's READY `range`, and `assigned`, the auditor it has.
    /// A lane is judged by all its sessions: one that ever held the card's reservation (any
    /// generation, status or reclaim) or wrote a commit of the READY range is never a candidate. It
    /// is the same rule `card review` uses to assign an auditor by itself and the one
    /// `card orchestrate plan` lists under `audit`.
    ///
    /// Examples:{n}  moai card auditor-candidates C-12
    #[command(name = "auditor-candidates")]
    AuditCandidates {
        /// The card, `C-12`.
        card: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Answer the instruction and the spawn values of one reviewer teammate
    ///
    /// Reads the ledger, the lane registry and git only; nothing is written and no process is
    /// started. For a session with no leader: the card must be in `review`, its READY range must
    /// have a tier of 0 or 1 (computed from the changed paths here, never read from a note) and no
    /// leader may be registered. The answer carries `instruction`, a fixed-form text for the
    /// teammate (the card's criteria, the SPEC path, the head, the base, the diff command, the
    /// check receipt and the verdict command; no note and no author text), `spawn` (the agent type
    /// `moai-audit`, a name and a model) and `teams.enabled`, read from the
    /// `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` variable, with `teams.how` when it is off. The session
    /// uses the instruction unchanged as the spawn prompt of an agent team teammate; the teammate
    /// is a session of its own and records its verdict with `card verdict` under its own session id
    /// (the author's own verdict is refused as today). A teammate starts with the permission mode
    /// of the session that makes it; the `moai-audit` agent type has no write tools. A refusal
    /// names its reason: `not_in_review`, `no_ready_range`, `leader_registered` or `tier_2`;
    /// `tier_2` points to the leader and agent modes (`moai cc -l`, `moai cc -a`).
    ///
    /// Examples:{n}  moai card review-brief C-12
    #[command(name = "review-brief")]
    ReviewBrief {
        /// The card, `C-12`.
        card: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Link a card to the SPEC it works on, or unlink it
    ///
    /// Writes the ledger. Names the SPEC (`SPEC-<yyyymmdd>-<slug>`) the card works on, with one
    /// `card.spec` event; `--unlink` removes the link. The SPEC must be in the project's
    /// `.moai/specs` and pass `moai spec check` without an error; it is only read, and it never
    /// names the card: the link lives in this machine's ledger. `card next` and `card take` then
    /// print the SPEC's status and warn while a card that changes the repository (any kind but
    /// `research` and `audit`) has no approved SPEC. The same link again writes nothing. Linking a
    /// card that is neither `done` nor `hold` to a SPEC that has another open card is refused with
    /// `conflict in spec`; `--unlink` and the link of a `done` or `hold` card are not. Add a new
    /// card with `card add --spec <SPEC> --follow-up`, or add the work to the open card with `card
    /// criterion-add`.
    ///
    /// Examples:{n}  moai card spec C-12 SPEC-20261216-card-help
    Spec {
        /// `C-12`.
        card: String,
        /// The SPEC id the card works on (`SPEC-<yyyymmdd>-<slug>`).
        #[arg(required_unless_present = "unlink", conflicts_with = "unlink")]
        spec: Option<String>,
        /// Remove the card's link.
        #[arg(long)]
        unlink: bool,
        /// Who does it (default `user`).
        #[arg(long)]
        by: Option<String>,
        /// The generation the card has now (`card show` prints it); a card at another
        /// generation, or one nobody holds, is a `conflict`. Left out, nothing is checked.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        generation: Option<i64>,
        /// The project folder (its profile holds the project id; its `.moai/specs` holds the SPEC).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Give a taken card back
    ///
    /// Writes the ledger. Ends this session's reservation at the given generation; an `active`
    /// card becomes `ready`. A `review` card is refused: `card reopen` it first. A stale generation or a card held by another session is refused
    /// (`conflict`).
    ///
    /// With `--by leader --reason <why>` this is the leader's release of another session's
    /// reservation: only the confirmed leader session (the live registered `leader` entry in
    /// leader mode) may use it. It ends another session's `held` reservation as `released` when
    /// its lease ended or every early proof holds (the launcher exited or, for a holder with no
    /// recorded host process, no host record or registry entry shows the holder; the worktree
    /// holds no uncommitted change or is gone, no process works in it; commits on no remote stay
    /// in the worktree and the answer names them as `kept_commits`); a `review` card goes back through
    /// `active`, and the card
    /// returns to ready. Refusals: `not_leader`, `lease_live` (the first missing proof is named),
    /// `verdict_pass` (a card in `review` with a `pass` verdict is landed with `card land`
    /// instead) and `holder_changed`. No reclaim is counted: a card at the reclaim limit is taken
    /// again with `card take` after the release.
    ///
    /// Examples:{n}  moai card release C-12 --generation 1
    Release {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// Who releases for the holder: `leader`, together with `--reason`.
        #[arg(long, requires = "reason")]
        by: Option<String>,
        /// Why the reservation of the other session is released (with `--by leader`).
        #[arg(long, requires = "by")]
        reason: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Commit what a gone holder left uncommitted
    ///
    /// Writes the ledger. The leader's rescue of the uncommitted work in the worktree of a card
    /// held by another session whose end is shown: the lease ended, or the launcher or the
    /// recorded host process of the holder exited (the proof `release --by leader` reads, without
    /// its word about the worktree). It commits every uncommitted change git sees there, new
    /// files included, tool cache and ignored files left out, as one commit on the reserved branch
    /// in that worktree, with the `Moai-*` trailers and the subject `wip(<SPEC id>): rescued
    /// unfinished work of session <8 hex>`. Nothing is deleted, moved, reset, stashed or checked
    /// out, and nothing is pushed. Refused, with the worktree and the ledger as they were: a
    /// caller that is not the confirmed leader session (`not_leader`), a generation that is not
    /// the current one, a reservation that is not `held` or is the caller's own, a live lease with
    /// no proof of the holder's end (`lease_live`), a worktree on another branch than the reserved
    /// one, one with a merge, rebase, cherry-pick or revert in progress or an unmerged path, one
    /// that a process has as its working folder, and a change that has a credential-shaped name
    /// or an added line shaped like a credential (`secret`; the value is never named). A worktree
    /// with no uncommitted change answers `nothing_to_rescue` and writes nothing. One
    /// `card.rescue` event names the holder, generation, reason, commit and counts; the answer
    /// carries the commit and the one command that takes it back (`undo`). The reclaim or release
    /// that follows hands the commits over as `kept_commits`.
    ///
    /// Examples:{n}  moai card rescue C-12 --generation 3 --by leader --reason "session ended"
    Rescue {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// Who rescues: `leader`.
        #[arg(long)]
        by: String,
        /// Why the work of the other session is committed.
        #[arg(long)]
        reason: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Hand a taken card over to another holder
    ///
    /// Writes the ledger. Ends this session's reservation and gives `--to` the next generation with
    /// the same scope, worktree, branch and lease end; the card stays `active`. The old generation
    /// is stale from then on. Needs a live lease.
    ///
    /// Examples:{n}  moai card handoff C-12 --generation 1 --to <session-id>
    Handoff {
        /// `C-12`.
        card: String,
        /// The generation this session holds.
        #[arg(long)]
        generation: i64,
        /// The session id of the receiving holder (hex digits and `-`, 8 to 64 characters).
        #[arg(long)]
        to: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Take over a card whose reservation has ended
    ///
    /// Writes the ledger. For a card whose holder is gone: the reservation at `--generation` must be
    /// `held` with a lease that has ended. Refusals write nothing and come in four kinds:
    /// `conflict` (a live lease, another generation, a `done` card, a reservation that is not
    /// `held`, or a card nobody holds), `not_found` (no such card), `usage` (exit 2: an option
    /// that is missing or cannot be read, such as no `--generation` or `--generation x`) and
    /// `invalid_input` (exit 1: a value out of range, a blank or longer `--reason`, a `--by` over
    /// 80 characters, a `--lease-secs` outside 60 to 86400, or a `--reason` with a word shaped
    /// like a secret). The reservation
    /// becomes `reclaimed`, and this session gets the next generation with the same scope, worktree
    /// and branch and a new lease; the card keeps its state, notes, criteria and links, so this
    /// session can then close it with `card criterion`, `card pr` and `card done`. To give a card
    /// back instead: a card in `review` is reopened with `card reopen` first, then given back with
    /// `card release` (`release` refuses a card in `review`). One `card.reclaim` event names the old
    /// holder, generation and lease end, the new holder, `--by` and `--reason`. Nothing checks that
    /// the old holder is really gone: say in `--reason` what was found (process ended, pull request
    /// merged, uncommitted work). The old generation is stale from then on. The new holder is this
    /// session's own id, never typed. The new holder continues in the recorded worktree. Once the
    /// lease has ended, commits that sit on no remote-tracking ref do not stop the takeover: the
    /// event and the answer name them as `kept_commits` (the count and up to twenty ids, newest
    /// first). While the lease is still live, such commits stop it (`conflict`, nothing written)
    /// unless the early proof shows the holder gone (its launcher exited and no process works in
    /// the worktree): then they are kept the same way. A reservation that is not `held` stops it.
    /// An uncommitted change in that worktree stops either takeover (`conflict`, nothing
    /// written): commit or give it up first, or let the leader commit it with `card rescue`.
    ///
    /// Examples:{n}  moai card reclaim C-12 --generation 1 --by leader --reason "holder's launcher exited"
    Reclaim {
        /// `C-12`.
        card: String,
        /// The generation the card has now (`card show` prints it).
        #[arg(long)]
        generation: i64,
        /// Who reclaims it, one line of 1 to 80 characters: the actor of the event.
        #[arg(long)]
        by: String,
        /// What was found out about the old holder, one line of 1 to 500 characters.
        #[arg(long)]
        reason: String,
        /// Lease length of the new reservation in seconds, 60 to 86400 (default 14400).
        #[arg(long)]
        lease_secs: Option<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Continue your own card after a /clear or a restart
    ///
    /// Writes the ledger. For the same lane after a `/clear`: the lane runs `session-register
    /// --continue` first, which keeps the old session id in its registry entry, then this command
    /// moves the card's reservation at `--generation` to this session at the next generation, with
    /// the same write scope, worktree and branch and a new lease from the ledger clock. The proofs
    /// are read before anything is written. The same lane (`not_same_lane`): this session's
    /// registry entry lists the holder session among its previous sessions, or else this
    /// session's host process is the one recorded for the holder or was started with
    /// `--resume <holder>`, `--resume=<holder>` or `-r <holder>`, and then no running host record
    /// may name the holder (`holder_registered`). Either way no entry still names the holder
    /// session (`holder_registered`), and the reservation and the running folder name one git
    /// worktree (`other_worktree`; with the registry proof the entry must record a worktree, which
    /// may be another one); each is a `conflict` that names the code. A card that is `done`, a reservation that is not `held` and a generation that is not the
    /// current one are refused with the answer `card reclaim` gives for the same state, and a
    /// reservation that changed holder while the proofs were read is `holder_changed`. Nothing is
    /// written by a refusal. The card keeps its state (also `review`), notes, criteria and links;
    /// one `card.adopt` event names both sessions, both generations, the lane and the `proof`
    /// (`previous-sessions`, `host-process` or `resume-argument`), and the reclaim count of the
    /// card is untouched. The worktree's changes, its processes and the
    /// launcher's lock are not read: the same lane in the same tree has the work. The old
    /// generation is stale from then on, so a session that is still running under the old id is
    /// refused by `card check`. The new holder is this session's own id, never typed.
    ///
    /// Examples:{n}  moai card adopt C-12 --generation 1
    Adopt {
        /// `C-12`.
        card: String,
        /// The generation the card has now (`card show` prints it).
        #[arg(long)]
        generation: i64,
        /// Lease length of the new reservation in seconds, 60 to 86400 (default 14400).
        #[arg(long)]
        lease_secs: Option<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Offer a taken card to one named session
    ///
    /// Writes the ledger. The holder offers the card to the session `--to`: one `card.offer` event
    /// names the holder, the generation, the target, the end of the offer's validity
    /// (`--valid-secs`, 60 to 86400, default 1800) and the optional `--handover` line. The
    /// reservation, the generation and the card's state stay as they are, so the holder owns the
    /// card until the target accepts. A new offer replaces the older one, and `--cancel` voids the
    /// newest offer (`no_offer` when there is none). Fenced like `handoff`: only the holder at the
    /// current generation with a live lease offers, and a refused holder call is recorded as one
    /// `fence_reject`. The reclaim count of the card is untouched.
    ///
    /// Examples:{n}  moai card offer C-12 --generation 1 --to <session-id> --handover "criteria met"
    Offer {
        /// `C-12`.
        card: String,
        /// The generation this session holds.
        #[arg(long)]
        generation: i64,
        /// The session id of the session offered the card (hex digits and `-`, 8 to 64
        /// characters).
        #[arg(long, required_unless_present = "cancel", conflicts_with = "cancel")]
        to: Option<String>,
        /// Void the newest offer instead of making one.
        #[arg(long)]
        cancel: bool,
        /// Seconds the offer stays valid, 60 to 86400 (default 1800).
        #[arg(long, conflicts_with = "cancel")]
        valid_secs: Option<i64>,
        /// One line for the receiver: the work that is kept, the next step, open approvals and
        /// remote requests (1 to 500 characters, kept in the ledger for good).
        #[arg(long, conflicts_with = "cancel")]
        handover: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Accept a card another session offered you
    ///
    /// Writes the ledger. Run by the session the newest offer of the card names, at the offered
    /// `--generation`: one transaction ends the old reservation as `released` and gives this
    /// session the next generation with the same scope, worktree and branch and a new lease, and
    /// writes one `card.accept` event. Refusals write nothing and each names its code in the
    /// answer: the state of the card in the words `card reclaim` uses, `no_offer` (no offer at
    /// that generation), `offer_cancelled`, `not_target` (another session was named),
    /// `offer_expired` and `lease_expired` (the holder's lease ended: the card goes the reclaim
    /// way). A session that is not named can never take a card this way. The new holder is this
    /// session's own id, never typed.
    ///
    /// Examples:{n}  moai card accept C-12 --generation 2
    Accept {
        /// `C-12`.
        card: String,
        /// The generation the offer was made at (the card's current one).
        #[arg(long)]
        generation: i64,
        /// Lease length of the new reservation in seconds, 60 to 86400 (default 14400).
        #[arg(long)]
        lease_secs: Option<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Show the card to work on next
    ///
    /// Reads the ledger only. Prints the cards this session holds (`mine`: generation, lease
    /// end, worktree, branch), then the `ready` cards it could take, by priority and then by
    /// number, then every card it cannot take with the reason (`held` by another session,
    /// `empty_scope`: a card without a write
    /// scope that has no usable SPEC `write:` list or earlier reservation to fill it from, so
    /// `take` refuses it; a card that `take` could fill is listed `ready` with the scope it would
    /// get and its `scope_source`; `no_criteria`: a `ready` card with no criterion that is not
    /// withdrawn, so `take` refuses it, given only when no other reason applies).
    /// `next` names the card to work on now: one this session holds,
    /// else the first `ready` one. Each held and ready card carries its SPEC and that SPEC's
    /// status (`spec`); `warnings` names each card that changes the repository without an
    /// approved SPEC. A project without a ledger has no cards (`ledger: "absent"`, exit 0) and
    /// nothing is created.
    ///
    /// Examples:{n}  moai card next --project .
    Next {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. List the lane notes that still wait for the leader
    ///
    /// Reads the ledger only. A request is a note whose first line starts with `감사 요청` (or is
    /// a `LANE-DONE` line that says `audit requested`: `audit_request`), `LANE-BLOCKED`
    /// (`blocked`), `LANE-READY-INTEGRATION`, `READY ` or `REPAIRED` (`ready_for_integration`),
    /// `DECISION-QUESTION` (`decision_question`), or whose first word is `MERGE-READY`
    /// (`merge_ready`) or `CANDIDATE` (`candidate`). On each card that is not `done`, the newest
    /// request of each family is listed unless the card holds a later note (a larger note id)
    /// written by the leader. Notes imported from a code host are left out. The items come oldest
    /// first with their age in seconds; `LANE-NOTE` progress lines are not requests. A project
    /// without a ledger has nothing waiting (`ledger: "absent"`, exit 0) and nothing is created.
    ///
    /// Examples:{n}  moai card inbox --project .
    Inbox {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// The author name of the leader's notes (default `leader`).
        #[arg(long)]
        leader: Option<String>,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger and the session registry only. Tell what needs a hand: counts and proposals
    ///
    /// Reads the ledger, the session registry and the reservations only, and prints one JSON
    /// object: `open` (cards that are not `done` and not withdrawn or folded, the count `card
    /// list` prints too) and `closed` (withdrawn or folded), `waiting_to_land` (the cards in
    /// review whose current head passed and that the integration branch does not hold yet, with
    /// the oldest age), `landed_open_criteria` (the cards in review whose passed head the
    /// integration branch already holds: landed, with criteria still open; read with one
    /// read-only git question, and empty when the branch cannot be read), `ended_reservations` (cards whose
    /// holder session has ended, with the time the lease runs out), `ended_auditors` (assigned
    /// auditors whose launcher has exited), `decisions` (decision requests nobody answered) and
    /// `proposals`: one for each card that has stayed in its situation longer than that
    /// situation's limit, naming the action and the exact command or the question for the user.
    /// A part that cannot be read is `null` and named in `unread`; the others are still printed.
    /// A project without a ledger prints zero counts (`ledger: "absent"`, exit 0) and nothing is
    /// created.
    ///
    /// `--ended-holders` adds `ended_holders`: each `active` or `review` card whose holder session
    /// has ended (its launcher or host process exited, or its lease ended while nothing shows it
    /// alive), and each landed card in review with open criteria that nobody holds, under one kind:
    /// `needs_decision`, `fail`, `landed_open`, `needs_rejoin`, `pass_unlanded`, `awaiting_audit`
    /// or `active_abandoned`, with the evidence of the kind and the next step. A live holder is only
    /// counted; a holder that is neither alive nor proven ended is under `unjudged`. It reads the
    /// ledger, the session registry, the host's session records and git, and writes nothing. A
    /// registry or ledger that cannot be read leaves `ended_holders` `null` and is named in
    /// `unread`.
    ///
    /// Examples:{n}  moai card stats --ended-holders
    Stats {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// Add the cards of ended holders, each under one kind with its evidence and next step.
        #[arg(long)]
        ended_holders: bool,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Propose what to do with each card `card stats` proposes for
    ///
    /// Reads the ledger only, the project's SPEC files and local git references, and writes
    /// nothing. Each card of the `card stats` proposals gets one proposal, the first that holds:
    /// `waiting_to_land`, `close_satisfied`, `withdraw_criteria`, `close_superseded` or
    /// `continue`, with its evidence and the next step in words. A part of one card's evidence
    /// that cannot be read is named in that card's `unread` and never counts as proof. A project
    /// without a ledger gives an empty list; a ledger that cannot be read is a failure.
    ///
    /// Examples:{n}  moai card triage --project .
    Triage {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Count per period how well the review filters: verdicts, defects found, criteria left open and defects exposed later
    ///
    /// Reads the ledger only and prints one JSON object with a row for each period (`--bucket day`
    /// or `week`, a week from Monday, UTC; `--days` looks back 1 to 3650 days, default 28) and a
    /// `total`. Each row has `verdicts` (pass and fail, the newest verdict of each card, head and
    /// reviewer), `defects` (the blocking and non-blocking defects the verdicts recorded with
    /// `card verdict --defects-blocking N --defects-nonblocking N`, and how many verdicts recorded
    /// none), `findings_first` (the verdicts that said whether the findings were written first),
    /// `landed_open_criteria` (`held_at_landing`: the criteria the verdicts held open at the
    /// landings of the period, exact; `open_now`: the criteria still open today of the cards whose
    /// newest landing is in the period, a snapshot) and `exposed` (the CI and release runs recorded
    /// with `card exposed`, with their defects). A project without a ledger prints zeros (`ledger:
    /// "absent"`, exit 0) and nothing is created.
    ///
    /// Examples:{n}  moai card audit-stats --project . --days 28 --bucket week
    AuditStats {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// How many days to look back, 1 to 3650 (default 28).
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..=3650))]
        days: Option<i64>,
        /// The length of a period: `day` or `week` (default `week`).
        #[arg(long, value_parser = ["day", "week"])]
        bucket: Option<String>,
        /// The time to count back from, in Unix seconds (default: now by the ledger's clock).
        #[arg(long, hide = true)]
        now: Option<i64>,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Record that a CI or release run found defects in a card whose head the review passed
    ///
    /// Writes one `card.exposed` event of the card: the kind of run (`ci` or `release`), the run as
    /// its host names it, how many defects it found (default 1) and the head it judged (default:
    /// the newest passed head of the card). The card needs a PASS verdict, because a defect is
    /// exposed after a pass. The same card, kind and run again writes nothing and answers the first
    /// event. `card audit-stats` counts these events.
    ///
    /// Examples:{n}  moai card exposed C-12 --kind ci --run 50482371002 --defects 1
    Exposed {
        /// The card whose passed work the run found defects in (`C-12`).
        card: String,
        /// The kind of run: `ci` or `release`.
        #[arg(long, value_parser = ["ci", "release"])]
        kind: String,
        /// The run as its host names it, on one line (for example a run number or a tag).
        #[arg(long)]
        run: String,
        /// How many defects the run exposed (default 1).
        #[arg(long, default_value_t = 1)]
        defects: u32,
        /// The head the run judged (40 lowercase hex); default the newest passed head.
        #[arg(long)]
        head: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Answer many cards, the live reservations and notes by number in one call
    ///
    /// Reads the ledger only. Pick at least one of `--card`, `--reservations` and `--note`; the
    /// answer is one JSON object with a `cards`, `reservations` and `notes` list for each asked
    /// for. `--card C-12,C-13` (at most 50, `#n` is refused) gives each card's `head` (the head of
    /// its newest hand-back note while that note belongs to its present work, else null), its
    /// newest `verdict` on any head, its `head_verdict` (the newest verdict on that head), the
    /// count of its criteria by status and its open criteria; `--notes N` (0 to 20, needs
    /// `--card`) adds the headers of its newest N notes with the first line cut to 200
    /// characters. A card with a verdict row that does not read has no verdict and counts it as
    /// `verdicts_unreadable`. `--reservations` lists every reservation that holds a card (held,
    /// expired candidate or held for review) by card, with its session, worktree, branch and
    /// whether its lease has ended. `--note 10436,10437` (at most 10) gives each note whole. A
    /// card or a note that does not exist refuses the call and nothing partial is printed. Text is
    /// shown as stored, as `card show` does. `card land` still decides what may land.
    ///
    /// Examples:{n}  moai card query --card C-12,C-13 --reservations
    Query {
        /// Cards, each `C-12`, comma separated.
        #[arg(
            long = "card",
            value_delimiter = ',',
            required_unless_present_any = ["reservations", "note"]
        )]
        card: Vec<String>,
        /// List every reservation that holds a card.
        #[arg(long)]
        reservations: bool,
        /// Note numbers to show whole, comma separated.
        #[arg(long = "note", value_delimiter = ',', value_name = "ID")]
        note: Vec<i64>,
        /// Also show the headers of the newest N notes of each card, 0 to 20 (needs `--card`).
        #[arg(long, requires = "card", allow_negative_numbers = true)]
        notes: Option<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger and git. The files that open cards changed in common and whether their heads merge
    ///
    /// Reads the ledger and git; changes no ref, no ledger row, no index and no work tree. A card in
    /// review has given its write scope back, so the overlaps of `card take` and `card scope` never
    /// name it; this command reads the files each open card (`active` or `review`) changed on its
    /// branch since the merge base with the integration branch. `cards` lists them (a card whose
    /// branch cannot be read is `unjudged` with the reason), `pairs` lists each pair that changed a
    /// file in common (`same`, with the `shared_files` among them in `shared`) or that conflicts,
    /// judged by `git merge-tree --write-tree` (`merge`: `clean`, `conflict` with `conflict_paths`,
    /// or `unjudged` when git ends with a status other than 0 and 1), and `order` puts a card in
    /// review before an active one, the earlier review first, with `land_after` naming the earlier
    /// cards each later one pairs with. `--paths a.txt,src/` answers instead which open cards
    /// changed files those paths cover (`matches`), for a card that has not started. The answer is
    /// advice: nothing is refused for it.
    ///
    /// Examples:{n}  moai card overlap --paths src/login.rs
    Overlap {
        /// Paths of a card that has not started, comma separated; without them the open cards are
        /// compared among themselves.
        #[arg(long = "paths", value_delimiter = ',', value_name = "PATH")]
        paths: Vec<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. The coordination window's plan of one round
    ///
    /// Reads the ledger only. `moai card orchestrate plan` prints what one round of the
    /// coordination window would do and does none of it: the registry's lanes and whether each is
    /// free, busy or unknown; the cards to dispatch to the free lanes; the lanes to clear; the
    /// heads that need an audit; the audited heads that wait to land; and what waits for the user.
    /// It starts no host program and writes no file.
    ///
    /// Examples:{n}  moai card orchestrate plan
    Orchestrate {
        #[command(subcommand)]
        action: OrchestrateAction,
    },
    /// Reads the ledger only. Wait for the next note on the named cards, or for a timeout
    ///
    /// Reads the ledger only. Fixes a start mark (`--since`, else the largest note id in the
    /// ledger), then reads the ledger every `--every` seconds (default 15, 1 to 300). A poll
    /// keeps the local notes above the mark that are on a named card, or whose first line holds
    /// `all lanes` in any case on a card that is not `done`, and leaves out the notes of each
    /// `--not-author` name. The first poll that keeps any ends the wait with all of them, oldest
    /// first, each with its first line cut to 200 characters (`outcome: "note"`); when the
    /// timeout passes first the answer is `outcome: "timeout"` with the seconds waited. Both exit
    /// 0, and nothing is printed while it waits. `--timeout` must be given: 1 second to 12
    /// hours, written `<n>`, `<n>s`, `<n>m` or `<n>h`. An unknown card, an absent ledger or a
    /// ledger that is refused is refused before the wait, and nothing is created. A poll that
    /// finds the ledger busy counts as a poll that found nothing, and the timeout is counted from
    /// before the first read of the ledger. A wait started in the background with `&` from a
    /// shell that is not interactive ignores SIGINT (Ctrl-C); end it with SIGTERM
    /// (`kill <pid>`). With `--as reviewer` it waits for no note: it ends on the ledger event
    /// that assigns an audit to this session (the one `card submit` writes), whatever the
    /// card, and `--since` is then an event id (`--since 0` lists the assignments still open).
    /// `--as leader` ends on a PASS verdict that joins the landing queue; `--as author` ends on
    /// a verdict or a landing on a card this session held. Neither writes anything.
    ///
    /// Examples:{n}  moai card wait --card C-12 --timeout 5m
    Wait {
        /// A card to watch, `C-<n>` or `#<number>` as `card show` reads it (repeat, or join with
        /// commas). Not with `--as`.
        #[arg(
            long = "card",
            required_unless_present = "role",
            conflicts_with = "role",
            value_delimiter = ','
        )]
        cards: Vec<String>,
        /// Wait as a role for the events that call it, not for notes: `reviewer` (an audit
        /// assigned to this session, the session id from `CLAUDE_CODE_SESSION_ID`), `leader` or `author`.
        #[arg(long = "as", value_parser = moai_cli::card::wait::role_arg)]
        role: Option<String>,
        /// The longest wait: `<n>`, `<n>s`, `<n>m` or `<n>h`, 1 second to 12 hours.
        #[arg(long, value_parser = moai_cli::card::wait::timeout_arg)]
        timeout: u64,
        /// The time between two polls, written as `--timeout` is: 1 to 300 seconds (default 15).
        #[arg(long, value_parser = moai_cli::card::wait::every_arg)]
        every: Option<u64>,
        /// Return only notes with a larger note id (default: the largest note id at the start);
        /// with `--as`, only events with a larger event id.
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        since: Option<i64>,
        /// Leave out the notes this author wrote, for example the lane's own name (repeat for
        /// more). Not with `--as`.
        #[arg(long = "not-author", conflicts_with = "role")]
        not_authors: Vec<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME to read (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads only. One line per registered lane and open card with its stage
    ///
    /// Reads only. Prints the stage of each registered lane and open card, the time in it, the last
    /// measured activity, the wait reason, the next action and the recorded CI run link. A source
    /// that cannot be read gives the stage `unknown` with its name; nothing is written.
    ///
    /// Examples:{n}  moai card status --project .
    Status {
        /// The project folder (its profile holds the project id).
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The project folder as a flag, as most card commands take it; not with the word.
        #[arg(long = "project", value_name = "PROJECT", conflicts_with = "project")]
        project_flag: Option<PathBuf>,
        /// Poll, and print a line only when a lane's stage, wait reason or card changes.
        #[arg(long)]
        watch: bool,
        /// The time between two polls of `--watch` (default 10 s).
        #[arg(long, value_parser = moai_cli::card::wait::every_arg, requires = "watch")]
        every: Option<u64>,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Append a note to a card, the text on stdin
    ///
    /// Writes the ledger. Stores the text read from stdin as one note with one `card.note`
    /// event. Notes are only ever added, never changed or removed, and anyone may add one: a
    /// decision is answered by someone who does not hold the card. The event keeps the id of the
    /// session that wrote the note, whatever `--by` says, and `card show` prints it. When stdin
    /// is a terminal the command refuses at once with a usage error and waits for nothing: give
    /// the text from a file or a heredoc. The text is
    /// at most 1 MiB, with no control character but tabs and line breaks, and no word with the
    /// shape of a secret: `card export` writes notes out. The answer's `ref` names the note.
    ///
    /// A note whose first line starts with `LANE-READY-INTEGRATION`, `REPAIRED` or `READY ` hands
    /// a head back and must read `<marker> <card> head=<40 lowercase hex>`. It is kept only when
    /// a worktree that is at that head holds `target/check-affected-<head12>/summary.txt` with
    /// the `result=PASS` line of a bare or `--card` `moai check affected` run of that head (a
    /// `--lane` run is no check result). Otherwise the note is refused with the way out and nothing is written.
    /// A first line with a blank before the marker is refused the same way, and the `base` of the
    /// receipt's summary line must be an ancestor of that head. A lane's open question goes out
    /// as a `report` note whose first line starts `LANE-BLOCKED kind=decision`; the leader
    /// answers it with a `decision` note, and the user's SPEC approval arrives as a
    /// `USER-DECISION` note naming the approval digest.
    ///
    /// The same notes need exactly one `leftovers:` line in the body: `leftovers: none`, or
    /// `leftovers: <path> | <path>` for what the lane could not remove (a throwaway copy, a
    /// temporary HOME and a `mktemp` folder belong under `<worktree>/target/<name>/` and are
    /// removed by a relative path before READY). Without a readable line the note is refused and
    /// nothing is written. The answer of a kept note adds `shared_checkout_new`: the untracked or
    /// ignored files that appeared in the primary checkout since the card was reserved (nothing
    /// is refused for them yet), or `shared_checkout: "not_checked"` with the reason.
    ///
    /// Examples:{n}  moai card note C-12 --kind report < ready-note.md{n}  moai card note C-12 --kind decision < user-decision.md
    Note {
        /// `C-12`.
        card: String,
        /// `decision`, `report`, `observation` or `comment`.
        #[arg(long)]
        kind: String,
        /// A name for the note, unique on its card (default: a random one).
        #[arg(long = "ref")]
        reference: Option<String>,
        /// Who signs it (default: this session's id, or `user` without one). A `decision`
        /// needs it.
        #[arg(long)]
        by: Option<String>,
        /// The generation the card has now (`card show` prints it); a card at another
        /// generation, or one nobody holds, is a `conflict`. Left out, nothing is checked.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        generation: Option<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Mark an acceptance criterion met or withdrawn
    ///
    /// Writes the ledger. As this session, holding the card at `--generation` with a live lease:
    /// `--met --evidence REF` marks criterion N met, `--withdraw --reason TEXT` withdraws it. A
    /// stale generation or a card held by another session is refused (`conflict`).
    ///
    /// Examples:{n}  moai card criterion C-12 2 --generation 1 --met --evidence "cargo test exit 0"
    Criterion {
        /// `C-12`.
        card: String,
        /// The criterion's number on the card, from 1.
        number: i64,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// The criterion is met; needs `--evidence`.
        #[arg(long, requires = "evidence", conflicts_with_all = ["withdraw", "reason"], required_unless_present = "withdraw")]
        met: bool,
        /// Where the proof is: a command and its result, a run, a commit (one line).
        #[arg(long, requires = "met")]
        evidence: Option<String>,
        /// The criterion no longer applies; needs `--reason`.
        #[arg(long, requires = "reason")]
        withdraw: bool,
        /// Why it is withdrawn (one line).
        #[arg(long, requires = "withdraw")]
        reason: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Add acceptance criteria to a card
    ///
    /// Writes the ledger. Appends each `--ac` text to the card as an open criterion, numbered
    /// after the card's highest (a withdrawn one keeps its number), with one
    /// `card.criterion_add` event that records the session that added them next to `--by` (null
    /// when the caller has no session id): criteria are only added, never changed or removed. In
    /// the answer, `session` is that id and `criteria` is the number of the card's criteria
    /// (withdrawn ones included), not its highest number. It needs no generation and no holder, so
    /// a card nobody holds, such as a migrated Issue card, can be given one; the reservation of a
    /// held card is left as it is; a `done` card is refused.
    ///
    /// Examples:{n}  moai card criterion-add C-12 --ac login-works
    CriterionAdd {
        /// `C-12`.
        card: String,
        /// An acceptance criterion, one line (repeat for more; numbered after the card's last).
        #[arg(long = "ac", required = true)]
        criteria: Vec<String>,
        /// Who adds it (default `user`).
        #[arg(long)]
        by: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Link a pull request and record its state
    ///
    /// Writes the ledger. Reads the pull request's state from the code host (one GET, nothing is
    /// written there) and stores it on the card's link: `open`, `closed`, or `merged` with the
    /// merge commit. Run it again after the merge; `done` needs a merged link. As this session,
    /// holding the card at `--generation`; another session is refused before the host is asked.
    ///
    /// A merged pull request of any other code host is recorded without asking a host:
    /// `--merged-url <url> --merge-commit <sha>` (the two come together, and not with a number).
    /// The merge commit must be a commit of this repository that the profile's integration branch
    /// contains (a squash merge counts; fetch and update the branch first when the merge happened
    /// on the host), else nothing is written. The link is a merged link, so `done` accepts it. The
    /// URL gives the host (`github.com`, `gitlab.com`, else `other`), the project and the number.
    ///
    /// Examples:{n}  moai card pr C-12 42 --generation 1{n}  moai card pr C-12 --generation 1 --merged-url https://dev.azure.com/org/proj/_git/repo/pullrequest/42 --merge-commit 3f2a9c1
    Pr {
        /// `C-12`.
        card: String,
        /// The pull request's number (read from the host; not with `--merged-url`).
        number: Option<u64>,
        /// The merged pull request's `https` URL; recorded from the local repository, no host call.
        #[arg(long)]
        merged_url: Option<String>,
        /// The merge commit of that pull request (4 to 40 hex characters); with `--merged-url`.
        #[arg(long)]
        merge_commit: Option<String>,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// The host project, written `owner/repo`. A card that came from a host project takes
        /// only that project (the default); any other card needs this.
        #[arg(long)]
        repo: Option<String>,
        /// The host: `github` (default: the card's own host, else `github`).
        #[arg(long)]
        from: Option<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Send a taken card to review and give its paths back
    ///
    /// Writes the ledger. An `active` card becomes `review`, with one `card.review` event. As
    /// this session, holding the card at `--generation` with a live lease. Every path of the
    /// reservation that no `--keep` names is given back in the same transaction, so it is free
    /// for any card at once; the answer lists `given_back` and `kept`. A `--keep` path the
    /// reservation does not hold is refused and nothing is written. A card sent back with
    /// `card reopen` widens its scope again with `card scope` and a reason.
    ///
    /// Examples:{n}  moai card review C-12 --generation 1
    Review {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// A path of the reservation to keep for the review (repeat for more); the others are
        /// given back.
        #[arg(long)]
        keep: Vec<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Pushes and waits. Run this card's check on GitHub Actions and leave the receipt locally
    ///
    /// As this session, holding the card at `--generation`, and only when the project setting
    /// `work_flow.card_check` is `actions` (without it the card check runs locally and the local
    /// `moai check affected --card` is the evidence): pushes HEAD to
    /// `candidate/<card>-<head12>-from-<base12>`, a plain push whose branch name carries the
    /// range (the base is `--base`, else the merge base of HEAD and the integration branch), and
    /// waits for the workflow run of that head, at most `--timeout` minutes (default 30). The
    /// run's artifacts are downloaded into `target/check-affected-<head12>/` and its summary line
    /// is written to `summary.txt` there with ` runner=actions-linux` before its `result=` word,
    /// so `card submit` and `card land-batch` read it unchanged. When the run ends the pushed
    /// branch is deleted, pass or fail. When the workflow file is not in the pushed tree, no run
    /// appears within 90 seconds, the run ends without a usable receipt, GitHub cannot be asked,
    /// or the wait passes `--timeout`, the command says so on stderr, deletes the branch and
    /// runs the local `moai check affected --card <base>..<head>` with the session id unset; the
    /// fallback's receipt carries no runner word. A completed run whose receipt says
    /// `result=FAIL` is kept as the FAIL receipt and the command exits non-zero; no PASS is
    /// recorded without a receipt. Only a lane session (the session registry's `agent` mode) may
    /// run it.
    ///
    /// Examples:{n}  moai card ci-check C-12 --generation 1
    CiCheck {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// The longest wait for the workflow run, in minutes (default 30, 1 to 120).
        #[arg(long, value_parser = moai_cli::card::ci_check::timeout_arg)]
        timeout: Option<u64>,
        /// The commit the check range starts from, a 40-hex commit id or a branch name
        /// (default: the merge base of HEAD and the integration branch the profile names).
        #[arg(long)]
        base: Option<String>,
        /// Run the card check on Windows and macOS runners instead of Linux: `win`, `mac` or
        /// `all`. Pushes `candidate/os-<card>-<head12>-from-<base12>`, compares the head's
        /// failing tests with the base's per OS and writes `os-<windows|macos>.txt` into the
        /// receipt folder. The result is evidence only and never the gate receipt; a missing
        /// run is `UNKNOWN`, not a local fallback.
        #[arg(long, value_parser = moai_cli::card::ci_check_os::os_arg)]
        os: Option<moai_cli::card::ci_check_os::OsSelection>,
        /// Run the release rehearsal of HEAD (SPEC-20261217-release-rehearsal): pushes
        /// `candidate/release-dry-<head12>`, waits for the `release-rehearsal.yml` run (the three-OS
        /// check and the release build without numbering, tags or a `ci` check), writes
        /// `target/rehearsal-<head12>/summary.txt` and deletes the branch. Refuses to push while a
        /// run of `release.yml` or `release-rehearsal.yml` is queued or running; a missing answer
        /// prints `rehearsal: UNKNOWN <reason>` and exits non-zero, with no local substitute.
        #[arg(long, conflicts_with = "os")]
        rehearsal: bool,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Hand in a finished card: gates, check result, READY note and review in one
    ///
    /// Writes the ledger, and only after every step before the write passed. As this session,
    /// holding the card at `--generation`: (1) the reserved worktree is clean, its HEAD is the
    /// tip of the reserved branch and no criterion is `open` (mark it with `card criterion`);
    /// (2) the fast gates all run, so one refusal lists every failure: `diff_check`, `fmt`,
    /// `ops_rustfmt`, `tables` and `trailers`; a failing gate starts no long step; (3) a PASS
    /// summary of the same head and base is quoted, otherwise `check affected --card` runs once;
    /// (4) the READY note is written from the check result: first line `LANE-READY-INTEGRATION
    /// <card> head=<40hex>`, base, tier (the floor of the changed paths), check result line, fast-gate
    /// exits, each criterion, the paths outside the reserved scope on one `outside-scope:` line
    /// (never a refusal), the `--mutants` lines and `leftovers: none`; (5) the card goes to
    /// `review` and its paths are given back, as `card review` does. The answer names the head,
    /// the tier and the next card. It writes no verdict and lands nothing. A failing step
    /// leaves the ledger as it was and names the step and its log. A slice of a card whose
    /// other criteria stay open hands in with `--keep-open N,M`: step (1) accepts exactly those
    /// open criteria, the note lists each as `open (kept)` and the card still ends in `review`.
    ///
    /// Examples:{n}  moai card submit C-12 --generation 1
    Submit {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// A file of `guard-mutant: <test> | <code removed> | exit <n>` lines; a tier 2 head
        /// needs it (`guard-mutant: none | <reason>` for no new guard test).
        #[arg(long)]
        mutants: Option<PathBuf>,
        /// The open criteria this hand-in leaves open, as `N,M` (a slice of a card): all of the
        /// open ones must be named, and a number that is no criterion or not open stops the
        /// command before any check. Without it an open criterion is refused.
        #[arg(long, value_delimiter = ',')]
        keep_open: Vec<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Give paths of a held card back
    ///
    /// Writes the ledger. The holder removes the named `--path`s from the reservation of this
    /// `--generation`; a path given back is free for any card at once. A path the reservation
    /// does not hold, a stale generation or another session is refused and no reservation, scope
    /// or card changes (a stale generation or another session leaves the ledger's usual
    /// `fence_reject` event). One `card.scope` event names the paths. A reopened card widens its scope again with
    /// `card scope` and a reason.
    ///
    /// Examples:{n}  moai card give-back C-12 --generation 1 --path src/login.rs
    GiveBack {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// A path of the reservation to give back (repeat for more).
        #[arg(long = "path", required = true)]
        paths: Vec<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Lease a shared file for one command
    ///
    /// Writes the ledger. Adds the named `--path`s to the reservation, runs the command given
    /// after `--` and gives the added paths back in one call: a short lease for a line in a
    /// shared file. Another card's reservation of a path is no reason to wait or refuse; the
    /// `--wait-secs` option is still accepted (at most 600) and is not used.
    /// The command's standard output goes to standard error, so the answer stays one
    /// JSON envelope. A command that exits non-zero or cannot start is refused with its status
    /// named, after the lease gives the paths back. A path given back is free for any card at
    /// once. During a lease the scope cap of 64 counts no shared file of the profile (a path
    /// without `*` that `shared_files` covers); every other path counts, so a full card makes
    /// room for such a path first with `card give-back`.
    /// If this process is killed while the command runs, the leased paths stay in the
    /// reservation until `card give-back` frees them. A reopened card widens its scope again
    /// with `card scope` and a reason.
    ///
    /// Examples:{n}  moai card line-lease C-12 --generation 1 --path src/help.rs -- cargo fmt --all
    LineLease {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// A path to lease (repeat for more).
        #[arg(long = "path", required = true)]
        paths: Vec<String>,
        /// The longest wait for another card's reservation, in seconds.
        #[arg(long)]
        wait_secs: Option<u64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
        /// The command to run while the lease is held, after `--`.
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Writes the ledger. Take a card in review back to active
    ///
    /// Writes the ledger. A `review` card becomes `active` again, with one `card.reopen` event:
    /// the way back when the review found something to repair. As this session, holding the
    /// card at `--generation` with a live lease; the reservation stays.
    ///
    /// Examples:{n}  moai card reopen C-12 --generation 1
    Reopen {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Close a card whose pull request is merged, or whose head landed on
    /// the local integration branch
    ///
    /// Writes the ledger. A `review` card becomes `done` and its reservation ends, when at least
    /// one criterion is met, none is open and a merged pull request is linked (`card pr` after
    /// the merge) — or, when the profile's work flow is NeXT-Flow, the card's `card landed`
    /// head is contained in the profile's integration branch. Anything else is refused with the
    /// rule that is not met. As this session, holding the card at `--generation`.
    ///
    /// Examples:{n}  moai card done C-12 --generation 1
    Done {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Close a ready, active or review card whose landing or report is proven
    ///
    /// Writes the ledger. Closes the card in one transaction: every open criterion is marked met
    /// with its `--met N=REF` (one per open criterion), the card becomes `done` and a reservation
    /// it holds is released, with one `card.landed` and one `card.finish` event naming `--by`.
    /// A card that changes the repository needs a landing: `--head`, else its merged pull request
    /// link, else the head `card landed` recorded, and git must show that head inside the
    /// profile's integration branch (NeXT-Flow). When an open criterion of such a card
    /// has no `--met`, the proven landing is recorded once (one `card.landed` event with the
    /// head, the tip, the generation and `--by`), nothing else changes, and the answer says
    /// `closed` false and lists `open_criteria`. A `research` or `audit` card gives exactly one
    /// of `--evidence-report` (a file under `<HOME>/.moai/reports` or the project folder) or
    /// `--evidence-note` (a report or decision note of the card) and no `--head`, and every open
    /// criterion needs its `--met`. Another session's reservation whose lease has not ended is
    /// refused; your own, or one that has ended, passes. With `--generation N` the call is
    /// refused before any write unless N is the generation of the card's newest reservation (0
    /// for a card that never had one). A card that is already `done` is refused, and when two
    /// calls reach one card at the same time one closes it and the other is refused. Every
    /// refusal writes nothing.
    ///
    /// Examples:{n}  moai card finish C-12 --head <head> --met 1="tests exit 0" --by leader
    Finish {
        /// The card to close (`C-12`).
        card: String,
        /// The head that landed (40 lowercase hex), the commit the card closes on; not for a
        /// research or audit card.
        #[arg(long)]
        head: Option<String>,
        /// One open criterion and its evidence, `N=REF` (repeat for each open criterion; REF is
        /// one line of 1..=500 characters).
        #[arg(long = "met")]
        met: Vec<String>,
        /// Withdraw an open criterion with its reason, `N=REASON` (repeat for each; REASON names
        /// a `USER-DECISION` note of the card by number; leader only, a proven-landed card only).
        /// A reviewer hold on N is released only when a named note has a `withdraw-criteria:`
        /// line listing N and `card note` recorded that note as the leader's. Refused with
        /// nothing written: `--by` other than the leader, `--release-hold` or an evidence
        /// option beside it, a card that changes no repository, a landing git does not prove,
        /// a reason naming no `USER-DECISION` note, a HOLD, a refusing verdict check. This call
        /// closes the card, so every other open criterion needs its `--met N=REF` in it, or
        /// nothing is written.
        #[arg(long = "withdraw")]
        withdraw: Vec<String>,
        /// Release the standing reviewer hold on a criterion, `N=NOTE` (repeat for each; NOTE is
        /// the number of a `USER-DECISION` note of the card that names N; leader only, in the
        /// call that closes the card, not with `--withdraw`).
        #[arg(long = "release-hold")]
        release_hold: Vec<String>,
        /// A report file under `<HOME>/.moai/reports` or the project folder (research and audit
        /// cards only; a relative path is read from the project folder).
        #[arg(long)]
        evidence_report: Option<String>,
        /// The `ref` of a report or decision note of the card (research and audit cards only).
        #[arg(long)]
        evidence_note: Option<String>,
        /// The generation of the card's newest reservation you expect (0 when it never had
        /// one); another number refuses the call before any write. Not checked when absent.
        #[arg(long)]
        generation: Option<i64>,
        /// Who finishes the card (one line, 1..=200 characters).
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger and the integration branch. Move the branch to a candidate commit and close the card
    ///
    /// Writes the ledger and, when the candidate is not inside the tip yet, the profile's
    /// integration branch (NeXT-Flow): one `git update-ref` that moves the branch to
    /// `--head` only while it still points at the tip that was read, then the same close as `card
    /// finish` with `--head` as the landed head. Only `--by leader` lands until the typed verdict
    /// exists. Everything `card finish` would refuse is refused before the branch moves; so is a
    /// candidate that is no commit, a SPEC that fails at the candidate, a candidate that does not
    /// have the tip on its first-parent line (`stale_base`) and a worktree that has the branch
    /// checked out and cannot be brought along: a tracked change, an operation in progress, a
    /// HEAD that is not the tip, a file no commit tracks where the head adds one, a sparse
    /// checkout, a skip-worktree or assume-unchanged entry, a submodule change or a second
    /// worktree on the branch. A `stale_base` candidate is judged for its join
    /// (SPEC-20261209-land-join-shared-files): a conflicting or unjudgeable join is refused with
    /// the judgment named (`join: conflict in <paths>`, `join: unjudged`); a clean join lands in
    /// the same call — the call builds the merge commit (first parent the tip), wide-checks it
    /// in a private worktree and lands it covered by the candidate's PASS; only the registered
    /// leader session joins, and a tip that moved under the join refuses without a second join.
    /// checked out and cannot be brought along: a tracked change, an operation in progress, a
    /// HEAD that is not the tip, a file no commit tracks where the head adds one, a sparse
    /// checkout, a skip-worktree or assume-unchanged entry, a submodule change or a second
    /// worktree on the branch. A worktree that has the branch checked out is brought to the head
    /// right after the move (`git read-tree -m -u`), and the answer's `worktree_follow` says
    /// `followed`, `finished` or `none`. A branch that moved in between is refused as
    /// `tip_moved`. A close or a follow refused after the move leaves the branch moved and says
    /// so; the same call run again skips the move, finishes the worktree and closes. A card
    /// already `done` with the same head answers done and writes nothing.
    ///
    /// The close needs an independent PASS of the exact head (SPEC-20261124-land-closes-card): when
    /// `card verdict` recorded one that the verdict check relies on, the card is done once every
    /// open criterion is named by a `--met`. A verdict never marks a criterion met: an open
    /// criterion that no `--met` names stays open, the landing is only recorded (`card.landed`),
    /// the card stays open and the answer lists `open_criteria`, as `card finish` does. Without
    /// such a PASS the call is refused as `no_pass` in every mode of
    /// `work_flow.land_verdict`. `--keep-open` lands a slice instead: the landing is recorded
    /// (`card.landed` with `keep_open` true), nothing is closed and the answer names the open
    /// criteria; the mode of `land_verdict` still judges the verdict, and `--keep-open` is refused
    /// with a `--met` option or on a card with neither an open criterion nor a hold. A head whose
    /// verdicts hold criteria open (`card verdict --open`) lands as such a slice: no criterion is
    /// marked met, a held one that is met is open again, no `--met` is taken and the answer lists
    /// them under `held`. A rerun of a head the branch already holds also reads the holds of the
    /// head itself and, for a merge, of its second parent. A rerun that closes after a hold was
    /// released judges the verdicts again; it never relies on a PASS that held.
    ///
    /// With `--preflight` the call runs every refusal of the landing up to its first write and
    /// stops: it starts no check, writes no ledger row and moves no ref. A head that would land
    /// answers `would_land: true`; a head that would be refused answers the same refusal, with
    /// the same text, that a landing gives now. A stale head whose join is clean answers
    /// `would_land` naming the join commit it would land (`join`). The landing itself judges
    /// again when it runs.
    ///
    /// Examples:{n}  moai card land C-12 --head <head> --by leader --met 2="receipt exit 0"
    Land {
        /// The card to land (`C-12`).
        card: String,
        /// The candidate commit to land (40 lowercase hex) that has the integration tip on its
        /// first-parent line.
        #[arg(long)]
        head: String,
        /// One open criterion and its evidence, `N=REF`, as for `card finish`.
        #[arg(long = "met")]
        met: Vec<String>,
        /// The generation of the card's newest reservation you expect; not checked when absent.
        #[arg(long)]
        generation: Option<i64>,
        /// Who lands the card: only `leader` is accepted.
        #[arg(long)]
        by: String,
        /// Land a slice: record the landing and close nothing; the answer names the open criteria.
        #[arg(long)]
        keep_open: bool,
        /// Judge the landing only: every refusal up to the first write, no check, nothing written.
        #[arg(long)]
        preflight: bool,
        /// Take a green rehearsal run of the join as the gate answer of this one p0 head
        /// (SPEC-20261217-release-rehearsal): it needs `work_flow.p0_fast_path: rehearsal` in the
        /// profile and a p0 card; any other case asks the land gate as without the flag.
        #[arg(long)]
        p0_rehearsal: bool,
        /// The tree a human resolved for a conflicting merge (SPEC-20261210): give it when the
        /// landing's automatic join is refused as conflicting and the merge was resolved
        /// outside. The call builds the resolution join with commit-tree plumbing, wide-checks
        /// it in a private worktree and refuses until the join holds its own recorded PASS verdict
        /// (`card verdict --head <join>` by a session that did not author the resolution);
        /// then `card land --head <join>` lands it. The resolved tree is made outside this
        /// command with read-tree, hash-object, update-index and write-tree (see the card).
        #[arg(long)]
        resolve_tree: Option<String>,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the integration branch and the ledger. Land 2 to 8 audited heads on one wide check
    ///
    /// `card land-batch C-1=<head> C-2=<head> ... --by leader` joins the heads one after another
    /// onto the integration tip (a head the tip already holds or stands on needs no join), runs
    /// the check once on the last join in a private worktree and, when it passes, lands each head
    /// through the same landing as `card land`, in the order given, each by its own compare-and-
    /// swap. A join candidate is landed with its audited head named, so the verdict of the audited
    /// head covers it. When the check fails on more than one head the first half runs on its own
    /// and the failing head is found by halving; a passing part lands and the rest is checked
    /// again on the new tip, because no result is reused once the tip has moved. A head that cannot
    /// be joined or fails alone is dropped and the others still land. A refusal of the landing
    /// (verdict, scans, a moved tip) stops the batch at that head and the answer lists the heads
    /// not run. The check is the wide `check affected` of this program on the join; a wide run
    /// that passed with a full-selection summary covers the scans of its heads. Only the session
    /// of the live `leader` entry of the lane registry may call it. A tip that moves after a
    /// passing check is joined and checked again, three times at most (`tip_kept_moving`). The
    /// answer has `landed`, `dropped` (with the reason), `not_run`, `runs` (the range, exit, log
    /// and scan cover of each check) and `stopped`.
    ///
    /// A head that leaves before the first check is named on standard error as it leaves
    /// (`drop <card> <short head>: <reason>`), with the reason the answer carries. With
    /// `--preflight` the call joins and judges every head with the refusals of the landing, starts
    /// no check, writes no ledger row and moves no ref, and answers `would_land`, `dropped` (with
    /// the reason) and `unjudged` (a head whose refusal could not be read, with the reason).
    ///
    /// Examples:{n}  moai card land-batch C-12=<head> C-13=<head> --by leader
    LandBatch {
        /// Each `C-n=<head>`: a card and its audited head (40 lowercase hex), 2 to 8 in all.
        #[arg(required = true)]
        pairs: Vec<String>,
        /// Who lands: only `leader` is accepted, from the registered leader session.
        #[arg(long)]
        by: String,
        /// Judge the heads only: every refusal of the landing, no check, nothing written.
        #[arg(long)]
        preflight: bool,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the integration branch and the ledger. Land the heads of the cards in review, grouped
    ///
    /// `card land-queue --by leader` reads the cards in `review`, takes the head of each card's
    /// newest verdict when that verdict is a PASS and no HOLD is in force, orders them by the
    /// time of that PASS, groups them 2 to 8 at a time (as few groups as the cap allows, as even
    /// as possible) and lands each group through `card land-batch`, so the wide check runs once
    /// per group and each head lands by its own compare-and-swap. A head the batch refuses (a
    /// tier 2 head without an independent PASS of that exact head, no check receipt) is left out
    /// and listed in `exceptions` with its card, its head and the reason; it never stops the rest.
    /// A head the integration tip already holds is listed in `landed_open` (its card needs
    /// closing; the queue never closes it) and joins no group; a head that does not join the tip is
    /// listed in `needs_rejoin` with the join's reason, and no check runs for it. A single
    /// qualifying head has no partner and waits
    /// (`waiting`). A head the tip has moved past (stale) is put on the tip first: a clean merge
    /// gets its join as `card rejoin` builds it and is named in `rejoined`; a conflicting one is
    /// named in `needs_resolution` with its paths and the `card rejoin --resolve-tree` call; a
    /// pick whose join waits for its reviewer's PASS joins no group and is named in
    /// `rejoin_waiting`. `--preflight` asks the batch for its own preflight of every group and
    /// writes nothing: no ledger row, no worktree, no process that stays. Only the session of the
    /// live `leader` entry of the lane registry may call it. The answer has `queued`, `groups`
    /// (the answer of each batch), `landed`, `exceptions`, `landed_open`, `needs_rejoin`,
    /// `rejoined`, `needs_resolution`, `rejoin_waiting`, `waiting`, `not_run` and `stopped`.
    ///
    /// Examples:{n}  moai card land-queue --by leader
    LandQueue {
        /// Who lands: only `leader` is accepted, from the registered leader session.
        #[arg(long)]
        by: String,
        /// Judge every group only: the refusals of the landing, no check, nothing written.
        #[arg(long)]
        preflight: bool,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Put a stale head on the integration tip as a join, for review
    ///
    /// `card rejoin <C-n> --head <40hex> --by leader` builds the join of a card's stale head and
    /// the integration tip (the tip is the first parent, the head the second) and keeps it under
    /// `refs/moai/rejoin/<card>/<join12>`. A clean merge needs no tree. A conflicting merge needs
    /// `--resolve-tree <tree>`, the tree of your own resolution; without it the call names the
    /// conflicting paths and writes nothing. It writes one `REJOIN` note (the join, the audited
    /// head, the tip, the kind `clean` or `resolved`, the paths the review covers and the diff
    /// command the reviewer runs) and assigns the reviewer by the rule of `card
    /// auditor-candidates`: a resolved join always, a clean join when it shares a file with what
    /// the tip gained. A head the tip holds or stands on is refused. The same call again reuses
    /// the join. The integration branch never moves; the reviewer records `card verdict --head
    /// <join>`, then the join lands as any head on the tip. `--preflight` answers what it would
    /// build and assign and writes nothing. Only the session of the live `leader` entry of the
    /// lane registry may call it. The answer has `join`, `kind`, `review`, `reviewer`, `reason`,
    /// `paths`, `diff`, `ref`, `reused` and `note_id`.
    ///
    /// Examples:{n}  moai card rejoin C-12 --head <head> --by leader{n}  moai card rejoin C-12 --head <head> --by leader --resolve-tree <tree>
    Rejoin {
        /// The card whose head is stale (`C-12`).
        card: String,
        /// The stale head to put on the tip (40 lowercase hex).
        #[arg(long)]
        head: String,
        /// Who joins: only `leader` is accepted, from the registered leader session.
        #[arg(long)]
        by: String,
        /// The tree of your resolution of a conflicting merge (a tree object of the repository).
        #[arg(long)]
        resolve_tree: Option<String>,
        /// Answer what would be built and assigned; write nothing.
        #[arg(long)]
        preflight: bool,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the integration branch and the ledger. Merge another branch into the integration branch
    ///
    /// `card land-sync <from> --spec <SPEC-ID> --by leader` merges the tip of the local branch
    /// `<from>` onto the integration tip as one merge commit (the tip is the first parent), runs
    /// the wide `check affected` of this program on that commit in a private worktree and, only
    /// after a full-selection PASS, moves the integration branch to it by one compare-and-swap
    /// through the same intent record `card land` writes, so the protection hook is not weakened.
    /// The branch must be listed in `work_flow.sync_sources` of the profile (an empty list refuses
    /// every branch) and `--spec` must name an approved SPEC present at the tip. Only the session of
    /// the live `leader` entry of the lane registry may call it. A tip that is not the one the merge
    /// was built on is refused as `stale_base`; a branch the tip already holds answers
    /// `moved: false`. Two card-less ledger rows (`card.sync_started`, `card.synced`) record the
    /// move so the next landing is not refused as drift. The answer has `moved`, `merge`,
    /// `to_tip`, `rev_list_count` (`git rev-list --count <branch>..<from>` after the move),
    /// `worktree_follow`, `runs` and `remote_copy`.
    ///
    /// Examples:{n}  moai card land-sync release/v4.2650.0 --spec SPEC-20261216-card-help --by leader
    LandSync {
        /// The local branch to merge in (listed in `work_flow.sync_sources`).
        from: String,
        /// The approved SPEC that decided this sync (written as the `Moai-Spec` trailer).
        #[arg(long)]
        spec: String,
        /// Who syncs: only `leader` is accepted, from the registered leader session.
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the integration branch, the local `main` and the ledger. Record the release merge of
    /// `main`
    ///
    /// `card release-finish --head <40 hex> --by leader` runs after the release pull request is
    /// merged. It reads `refs/heads/main` of the remote `origin`, which must be a merge of exactly
    /// two parents whose second is `--head` and whose tree is the tree of `--head`, merges that
    /// commit into the integration branch as one commit that changes no file, moves the branch by
    /// one compare-and-swap through the same intent record `card land` writes, and makes the local
    /// `main` name the commit (created, or fast-forwarded). Only the session of the live `leader`
    /// entry of the lane registry may call it. It refuses, before any write, a release head outside
    /// the integration tip, a local `main` that is a symbolic ref, has a commit `origin/main`
    /// lacks or is checked out, and every other state it cannot prove safe. It runs no check
    /// program and never pushes `main`. A call that stopped part way is finished by the same call
    /// run again. The answer has `main`, `merge`, `to_tip`, `moved`, `local_main`,
    /// `worktree_follow` and `remote_copy`.
    ///
    /// Examples:{n}  moai card release-finish --head <head> --by leader
    ReleaseFinish {
        /// The release head: the second parent of the merged `main`, 40 hex digits.
        #[arg(long)]
        head: String,
        /// Who records the release: only `leader` is accepted, from the registered leader session.
        #[arg(long)]
        by: String,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Record the audit verdict of one exact head as an event of the card
    ///
    /// Writes one `card.verdict` event of the card: the head and the base it was judged against
    /// (40 lowercase hex, commits of this repository, the base an ancestor of the head), `pass`
    /// or `fail`, the tier the reviewer judged (0 to 2), the evidence (one line that passes the
    /// secret screen) and, for a PASS above tier 0, the check result (`--receipt-head` and
    /// `--receipt-step NAME=EXIT` for each step). The reviewer is the session id the host sets;
    /// no option names one. The same call again writes nothing and answers the event it wrote,
    /// unless it changes what a PASS of this reviewer holds on the head now.
    /// `card land` reads these events and lands a head only on an independent PASS of it. The
    /// reviewer also posts the verdict on the card as a note whose first line starts
    /// `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL`.
    /// `--open N` (PASS only, repeatable) holds criterion N open: the landing marks no criterion
    /// met and keeps the card open until the same reviewer records a PASS of that head without
    /// it.
    /// `--defects-blocking N` and `--defects-nonblocking N` (both or neither) record how many
    /// defects the review found, and `--findings-first true|false` whether the findings were
    /// written down before the verdict; `card audit-stats` counts them. A call without them
    /// writes what it always wrote, and a PASS with blocking defects is recorded as given.
    ///
    /// Examples:{n}  moai card verdict C-12 --head <head> --base <base> --verdict pass --tier 0 --evidence <text>
    Verdict {
        /// The card the audit belongs to (`C-12`).
        card: String,
        /// The audited head (40 lowercase hex).
        #[arg(long)]
        head: String,
        /// The base the head was judged against (40 lowercase hex, an ancestor of the head).
        #[arg(long)]
        base: String,
        /// `pass` or `fail`.
        #[arg(long)]
        verdict: String,
        /// The tier the reviewer judged, 0 to 2.
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=2))]
        tier: u8,
        /// What was read and run, on one line.
        #[arg(long)]
        evidence: String,
        /// The head the check result names.
        #[arg(long)]
        receipt_head: Option<String>,
        /// One step of the check result, `NAME=EXIT`; repeat for each step.
        #[arg(long = "receipt-step", requires = "receipt_head")]
        receipt_step: Vec<String>,
        /// A criterion this PASS holds open; repeat for each.
        #[arg(long = "open", value_parser = clap::value_parser!(i64).range(1..))]
        open: Vec<i64>,
        /// How many blocking defects the review found (give with `--defects-nonblocking`).
        #[arg(long = "defects-blocking")]
        defects_blocking: Option<u32>,
        /// How many non-blocking defects the review found (give with `--defects-blocking`).
        #[arg(long = "defects-nonblocking")]
        defects_nonblocking: Option<u32>,
        /// Whether the findings were written down before the verdict: `true` or `false`.
        #[arg(long = "findings-first", value_parser = clap::value_parser!(bool))]
        findings_first: Option<bool>,
        /// The audit worktree this verdict read: the call registers it for the card, the
        /// verdict's own cleanup run decides it, and the registration is then forgotten.
        #[arg(long)]
        worktree: Option<PathBuf>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the git folder and the ledger only with `--restore`. Show where the integration branch stands against the ledger, and put it back
    ///
    /// The plain view writes nothing. `--restore` writes one file, the preview's one-use nonce in
    /// the common git folder, and `--apply` also moves the branch and writes the ledger row. Compares the integration branch's tip
    /// with the ledger: it must be the result commit of the newest successful `card land` of the
    /// branch (or, for a landing that was interrupted, the tip it started from or its target).
    /// `state` is `ok`, `drift` or `no_landing` (the ledger never moved the branch). A commit
    /// added by hand and a branch copied or rewound with `git branch -C` are drift. `--restore`
    /// previews the move back to the recorded commit: the commits it drops and a plan digest bound
    /// to the nonce; nothing moves. With `--apply` the move is made, and only with `--by leader`,
    /// the digest of the latest preview of the same state (a digest is used once) and
    /// `--permission-reference` naming the user's yes: the branch moves under the guard (a restore
    /// intent that names the recorded landing and its ledger row, the one move that may be no
    /// fast-forward) and one `card.tip_restored` row is written.
    ///
    /// Examples:{n}  moai card drift --project .{n}  moai card drift --restore
    Drift {
        /// Preview the move back to the recorded commit.
        #[arg(long)]
        restore: bool,
        /// Make the move of `--restore`; needs `--plan-digest`, `--permission-reference` and `--by`.
        #[arg(long)]
        apply: bool,
        /// The `plan_digest` of a preview of the same state.
        #[arg(long)]
        plan_digest: Option<String>,
        /// The reference of the user's yes (1 to 80 letters, digits or . _ : / -).
        #[arg(long)]
        permission_reference: Option<String>,
        /// Who restores the branch: only `leader` is accepted.
        #[arg(long)]
        by: Option<String>,
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the git folder only with `--apply` or `--revert`. Show a stale guard record and re-point it
    ///
    /// The guard record is the file `moai/integration-branch` in the common git folder. After the
    /// profile's integration branch changes it still names the old branch, so the new branch is
    /// not guarded. The plain view writes nothing: it answers `state` (`stale`, `current`,
    /// `no_record`, `no_profile_branch` or `linked_worktree`) and, for `stale`, a plan digest and
    /// the exact `--apply` command. `--apply` needs `--plan-digest` and `--permission-reference`
    /// naming the user's yes: it rewrites the record under a lock, writes a receipt under
    /// `moai/record-repoint/` and answers the receipt, its stamp and the `--revert` command.
    /// `--revert <stamp>` restores the old bytes only while the record still equals the receipt's
    /// new bytes. The old branch is not guarded after the re-point; the preview says so.
    ///
    /// Examples:{n}  moai card guard-repoint --project .
    GuardRepoint {
        /// Make the re-point; needs `--plan-digest` and `--permission-reference`.
        #[arg(long, conflicts_with = "revert")]
        apply: bool,
        /// Put the old record back from the receipt of this stamp; needs `--permission-reference`.
        #[arg(long)]
        revert: Option<String>,
        /// The `plan_digest` of the preview of the same record.
        #[arg(long)]
        plan_digest: Option<String>,
        /// The reference of the user's yes (1 to 80 letters, digits or . _ : / -).
        #[arg(long)]
        permission_reference: Option<String>,
        /// The project folder (its profile holds the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Writes the git folder only with `--apply`. Show the guard mode of the integration branch and change it
    ///
    /// The mode is `enforce` (the default), `warn` or `allow`. The profile declares it in
    /// `work_flow.guard` (`mode`, and for `allow` the `committers` emails); editing the profile
    /// changes nothing until this command applies it. The plain view writes nothing: it answers
    /// the active mode, the declared one, `state` (`change` or `current`) and, for `change`, a
    /// plan digest and the exact `--apply` command. `--apply` needs `--plan-digest` and
    /// `--permission-reference` naming the user's yes, runs in the primary worktree only and
    /// writes `moai/guard-mode` in the common git folder. `warn` lets every move of the branch
    /// through and says on stderr why `enforce` would refuse it. `allow` lets through a
    /// fast-forward whose new commits were all made by a listed committer, outside an agent
    /// session; a committer email is a label anybody can set, not a sign-in. Case variants and
    /// symbolic aliases of the branch are refused in every mode. In `warn` and `allow` the
    /// landing commands go on from a tip that holds the last landed commit (in `allow`, with
    /// listed committers only). Going back to `enforce` lists the commits no landing brought and
    /// accepts that one tip for the landings.
    ///
    /// Examples:{n}  moai card guard-mode --project .
    GuardMode {
        /// Write the mode record; needs `--plan-digest` and `--permission-reference`.
        #[arg(long)]
        apply: bool,
        /// The `plan_digest` of a preview of the same state.
        #[arg(long)]
        plan_digest: Option<String>,
        /// The reference of the user's yes (1 to 80 letters, digits or . _ : / -).
        #[arg(long)]
        permission_reference: Option<String>,
        /// The project folder (its profile declares the mode).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the git folder only. Guard the integration branch (run by git, never typed)
    ///
    /// Run by the `reference-transaction` hook, never by hand: git runs it with the state of a
    /// reference transaction (`prepared` or `committed`) and the transaction's lines on standard
    /// input. At `prepared` it refuses, with exit 1, every create, move or delete of the
    /// integration branch that the intent record of `card land` (`moai/land-intent` in the common
    /// git folder) does not name exactly, every case variant of the branch's name and every
    /// symbolic alias of it; `pack-refs` and `gc` pass. The branch is the one the record
    /// `moai/integration-branch` names. At `committed` it removes the intent record of a move that
    /// went through. Any other state does nothing. `card guard-mode` can relax the refusals.
    ///
    /// Examples:{n}  moai card guard prepared < transaction-lines.txt
    Guard {
        /// The state git gives the hook: `prepared` or `committed`.
        state: String,
    },
    /// Copies the integration branch to its remote, fast-forward only
    ///
    /// Writes no ledger row and, while the profile key is off, touches no network at all. The
    /// on-demand run of the copy a landing makes: the remote is read first and pushed only
    /// behind or absent, never forced. A copy that could not finish answers pending and is
    /// retried by this command or the next landing; diverged histories and a remote tip this
    /// repository does not know answer hold and move nothing.
    ///
    /// Examples:{n}  moai card remote-copy --project .
    RemoteCopy {
        /// The project folder (its profile holds the project id and the integration branch).
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Writes the ledger. Extend the lease of a taken card
    ///
    /// Writes the ledger. The lease of this session's reservation at `--generation` ends
    /// `--lease-secs` from now, never earlier than it already did. The holder renews its own reservation whether or not the lease has
    /// ended, at the same generation, until another session reclaims it or a sweep returns the card.
    ///
    /// Examples:{n}  moai card renew C-12 --generation 1
    Renew {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// Lease length in seconds from now, 60 to 86400 (default 14400).
        #[arg(long)]
        lease_secs: Option<i64>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Writes the ledger. Correct the branch or worktree a reservation recorded
    ///
    /// Writes the ledger. The holder of a live reservation (this session, at `--generation`, its
    /// lease not ended) sets the recorded `--branch`, `--worktree` or both; one `card.repair`
    /// event names the old value, the new value, `--by` and `--reason`, and nothing else of the
    /// reservation changes. The new worktree is an absolute path to the top of a git checkout
    /// that exists, the new branch a short name git accepts, and `--reason` one line of 1 to 500
    /// characters. Another session's reservation is never repaired; a refusal writes nothing.
    /// `card take` records a relative `--worktree` as the absolute top of the checkout it names,
    /// resolved against the folder the command runs in.
    ///
    /// Examples:{n}  moai card repair C-12 --generation 1 --branch lane-fix --by leader --reason "branch renamed"
    Repair {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// The branch the reservation should record (a short name, no `refs/heads/`).
        #[arg(long, allow_hyphen_values = true)]
        branch: Option<String>,
        /// The worktree the reservation should record: an absolute path to the top of a checkout.
        #[arg(long)]
        worktree: Option<String>,
        /// Who repairs it (one line, 1..=80 characters).
        #[arg(long)]
        by: String,
        /// Why (one line, 1..=500 characters).
        #[arg(long)]
        reason: String,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// Reads the ledger only. Check that this session may write a path
    ///
    /// Reads the ledger only. Exit 0 only when this session holds the card at `--generation`
    /// with a live lease and every `--path` lies under the reservation's write scope. Anything
    /// else is refused (`conflict`). Nothing is recorded. The paths are compared as text:
    /// a symbolic link on disk is not followed. A path outside the scope that overlaps a
    /// `shared_files` entry of the project profile ends the refusal with the `card line-lease`
    /// form for that path.
    ///
    /// Examples:{n}  moai card check C-12 --generation 1 --path src/login.rs
    Check {
        /// `C-12`.
        card: String,
        /// The generation `card take` answered; later writes of the card (`handoff`, `accept`,
        /// `reclaim`, `adopt`) hand out the next one.
        #[arg(long)]
        generation: i64,
        /// A path to write, relative to the repository and written with `/` (repeat for more).
        #[arg(long = "path", required = true)]
        path: Vec<String>,
        /// The project folder (its profile holds the project id).
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// The HOME holding the ledger (default `$HOME`). Tests pass a temporary folder.
        #[arg(long)]
        home: Option<PathBuf>,
    },
}

pub const OPERATION: &str = "card";

/// One environment variable, for the session id (a value that is not UTF-8 reads as absent).
fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// `card criterion-add C-n --ac TEXT… [--by W]`: what is wrong with the request is found before
/// the ledger is opened (the card's name, each text, `--by`), then the ledger appends the
/// criteria in one transaction (`workflow::add_criteria_as`, cards C-108 and C-125). The event and
/// the answer carry the caller's session id as `card.note` does (`null` without one); `--by`
/// stays the author.
fn criterion_add(
    project: &std::path::Path,
    home: &std::path::Path,
    reference: &str,
    entries: &[String],
    by: Option<&str>,
) -> Result<serde_json::Value, String> {
    use moai_cli::card::command as c;
    use moai_cli::card::dispatch as d;
    use moai_cli::card::input::{self, CardRef};
    use moai_cli::ledger::workflow::{self, WorkflowError};
    let refused = |why: String| format!("card criterion-add refused: {why}");
    let card_id = match input::parse_ref(reference).map_err(|e| refused(e.to_string()))? {
        CardRef::Id(n) => n,
        CardRef::SourceNumber(_) => {
            return Err(refused(
                "name the card by its C-number (`card show #N` finds it)".to_string(),
            ))
        }
    };
    let texts = input::criterion_texts(entries).map_err(|e| refused(e.to_string()))?;
    let by = c::actor(by, "criterion-add")?;
    // No session id is not a refusal here: nobody has to hold the card, so the event says `null`.
    let session = d::session_holder("criterion-add", env).ok();
    let (project_id, mut ledger) = c::open_for_write(project, home)?;
    let added = workflow::add_criteria_as(&mut ledger, card_id, &by, session.as_deref(), &texts)
        .map_err(|e| match e {
            WorkflowError::InvalidInput(why) => refused(why),
            other => other.to_string(),
        })?;
    Ok(serde_json::json!({
        "action": "criterion-add", "project_id": project_id,
        "name": input::card_name(card_id), "card_id": card_id,
        "by": by, "session": session, "added": added.added, "criteria": added.total,
        "rev": added.rev, "events": 1, "writes": true,
    }))
}

/// The tests' seam for the check program of `card land-batch` and `card land-queue`: the one place
/// that reads `MOAI_TEST_LAND_BATCH_CHECK`. The command line has no flag for it and a release
/// build does not read the variable at all.
#[cfg_attr(not(debug_assertions), allow(unused_variables))]
fn land_check_seam(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    let check_cmd = env("MOAI_TEST_LAND_BATCH_CHECK").map(PathBuf::from);
    #[cfg(not(debug_assertions))]
    let check_cmd: Option<PathBuf> = None;
    check_cmd
}

/// The tests' seam for the wide check of the internal join of `card land`
/// (SPEC-20261209-land-join-shared-files): the one place that reads `MOAI_TEST_LAND_CHECK`. The
/// command line has no flag for it and a release build does not read the variable at all.
#[cfg_attr(not(debug_assertions), allow(unused_variables))]
fn land_join_check_seam(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    let check_cmd = env("MOAI_TEST_LAND_CHECK").map(PathBuf::from);
    #[cfg(not(debug_assertions))]
    let check_cmd: Option<PathBuf> = None;
    check_cmd
}

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    use moai_cli::card::command as c;
    use moai_cli::card::dispatch as d;
    use moai_cli::card::work as w;
    use moai_cli::ledger::command::resolve_home;
    use moai_cli::ledger::workflow::CriterionChange;
    match args.action {
        Action::List {
            project,
            project_flag,
            state,
            title_prefix,
            all,
            landed_unfinished,
            home,
        } => {
            let home = resolve_home(home)?;
            let project = project_flag.unwrap_or(project);
            let mut listed = c::list_filtered(
                &project,
                &home,
                state.as_deref(),
                title_prefix.as_deref(),
                all,
            )?;
            if landed_unfinished {
                let id = moai_cli::project_id::read(&project)?
                    .ok_or_else(|| "no project profile: no cards".to_string())?;
                let ledger =
                    moai_cli::ledger::open_read_only(&home, &id).map_err(|e| e.to_string())?;
                listed["landed_awaiting"] =
                    serde_json::json!(moai_cli::ledger::workflow::landed_awaiting(ledger.conn())
                        .map_err(|e| e.to_string())?);
            }
            Ok(listed)
        }
        Action::ReleaseLanded {
            by,
            project,
            project_flag,
            home,
        } => {
            if by != moai_cli::ledger::workflow::LEADER_BY {
                return Err(format!(
                    "--by must be `{}`: the landed reservations are the leader's to release",
                    moai_cli::ledger::workflow::LEADER_BY
                ));
            }
            let home = resolve_home(home)?;
            let project = project_flag.unwrap_or(project);
            let id = moai_cli::project_id::read(&project)?
                .ok_or_else(|| "no project profile: no cards".to_string())?;
            moai_cli::ledger::workflow::release_landed(
                &mut moai_cli::ledger::open_write(&home, &id)?,
                &by,
            )
            .map_err(|e| e.to_string())
        }
        Action::Show {
            card,
            project,
            home,
        } => {
            let home = resolve_home(home)?;
            let mut shown = c::show(&project, &home, &card)?;
            shown["roles"] = moai_cli::card::roles::roles_of_shown(&project, &home, &shown)?;
            Ok(shown)
        }
        Action::Timeline {
            card,
            after,
            limit,
            all,
            project,
            home,
        } => moai_cli::card::timeline::timeline(
            &project,
            &resolve_home(home)?,
            d::session_holder("timeline", env).ok().as_deref(),
            &card,
            after.as_deref(),
            limit,
            all,
        ),
        Action::Precheck {
            card,
            integration_ref,
            max_commits,
            project,
            home,
        } => moai_cli::card::precheck::precheck(
            &card,
            integration_ref.as_deref(),
            max_commits,
            &project,
            home.as_deref(),
        )
        .map_err(|r| r.message),
        Action::Export { out, project, home } => c::export(&project, &resolve_home(home)?, &out),
        Action::Add {
            title,
            body,
            kind,
            priority,
            scope,
            criteria,
            spec,
            follow_up,
            follow_up_of,
            split_of,
            differs_from,
            differs_because,
            by,
            project,
            home,
        } => {
            // SPEC-20261205-plain-state-dir REQ-5: the first command that resolves the project
            // state carries the earlier folder into .moai before anything reads it.
            moai_cli::ensure_project_state(&project)
                .map_err(|e| format!("card add refused: {e}"))?;
            let request = c::AddRequest {
                title: &title,
                body: &body,
                kind: kind.as_deref(),
                priority: priority.as_deref(),
                scope: &scope,
                criteria: &criteria,
                by: by.as_deref(),
            };
            let differs = moai_cli::card::similar::Differs {
                from: &differs_from,
                because: differs_because.as_deref(),
            };
            match spec.as_deref() {
                None => c::add_checked(&project, &resolve_home(home)?, &request, &differs),
                Some(spec) => {
                    use moai_cli::card::spec_link::Relation;
                    let relation = match (follow_up, follow_up_of.as_deref(), split_of.as_deref()) {
                        (true, _, _) => Relation::FollowUp,
                        (false, Some(origin), _) => Relation::FollowUpOf(origin),
                        (false, None, Some(origin)) => Relation::SplitOf(origin),
                        (false, None, None) => Relation::Plain,
                    };
                    c::add_with_spec_checked(
                        &project,
                        &resolve_home(home)?,
                        &request,
                        spec,
                        relation,
                        &differs,
                    )
                }
            }
        }
        Action::Ready {
            card,
            by,
            project,
            home,
        } => d::ready(&project, &resolve_home(home)?, &card, by.as_deref()),
        Action::Scope {
            card,
            scope,
            by,
            reason,
            generation,
            project,
            home,
        } => d::scope(
            &project,
            &resolve_home(home)?,
            &card,
            &scope,
            &by,
            reason.as_deref(),
            generation,
        ),
        Action::Withdraw {
            card,
            reason,
            by,
            project,
            project_flag,
            home,
        } => w::withdraw(
            &project_flag.unwrap_or(project),
            &resolve_home(home)?,
            &card,
            &reason,
            &by,
        ),
        Action::Hold {
            card,
            category,
            reason,
            by,
            project,
            home,
        } => w::hold(
            &project,
            &resolve_home(home)?,
            &card,
            &category,
            &reason,
            &by,
        ),
        Action::Unhold {
            card,
            reason,
            by,
            project,
            home,
        } => w::unhold(&project, &resolve_home(home)?, &card, &reason, &by),
        Action::Prereq {
            card,
            needs,
            by,
            remove,
            project,
            home,
        } => w::prereq(&project, &resolve_home(home)?, &card, &needs, &by, remove),
        Action::HoldCandidates { project, home } => {
            moai_cli::card::hold_candidates::candidates(&project, &resolve_home(home)?)
        }
        Action::SpecGate {
            card,
            head,
            project,
            home,
        } => moai_cli::card::spec_link::spec_gate_answer(
            &project,
            &resolve_home(home)?,
            &card,
            head.as_deref(),
        ),
        Action::Fold {
            card,
            into,
            reason,
            by,
            project,
            project_flag,
            home,
        } => w::fold(
            &project_flag.unwrap_or(project),
            &resolve_home(home)?,
            &card,
            &into,
            &reason,
            &by,
        ),
        Action::Sweep {
            card,
            dry_run,
            by,
            project,
            home,
        } => moai_cli::card::sweep::sweep(
            &project,
            &resolve_home(home)?,
            card.as_deref(),
            &by,
            dry_run,
        ),
        Action::Landed {
            card,
            head,
            by,
            project,
            home,
        } => w::landed(&project, &resolve_home(home)?, &card, &head, &by),
        Action::Split {
            card,
            head,
            title,
            by,
            project,
            home,
        } => moai_cli::card::split::split(
            &project,
            &resolve_home(home)?,
            &card,
            &moai_cli::card::split::SplitRequest {
                session: &d::session_holder("split", env)?,
                head: &head,
                by: &by,
                title: title.as_deref(),
            },
        ),
        Action::Take {
            card,
            lease_secs,
            scope,
            worktree,
            branch,
            require_approved_spec,
            project,
            home,
        } => {
            // A relative `--worktree` is recorded as the absolute top of the checkout it names,
            // resolved against the folder the command runs in
            // (SPEC-20261127-reservation-repair REQ-1).
            let running_dir = std::env::current_dir().ok();
            let worktree = worktree
                .as_deref()
                .map(|w| moai_cli::card::repair::absolute_worktree(w, running_dir.as_deref()))
                .transpose()?;
            d::take(
                &project,
                &resolve_home(home)?,
                &card,
                &d::TakeRequest {
                    holder: &d::session_holder("take", env)?,
                    lease_secs,
                    scope: &scope,
                    worktree: worktree.as_deref(),
                    branch: branch.as_deref(),
                    require_approved_spec,
                    running_dir: running_dir.as_deref(),
                },
            )
        }
        Action::Assign {
            card,
            auditor,
            by,
            project,
            home,
        } => moai_cli::card::roles::assign(&project, &resolve_home(home)?, &card, &auditor, &by),
        Action::AuditCandidates {
            card,
            project,
            home,
        } => moai_cli::card::auditor_candidates::candidates(&project, &resolve_home(home)?, &card),
        Action::ReviewBrief {
            card,
            project,
            home,
        } => moai_cli::card::review_brief::brief(
            &project,
            &resolve_home(home)?,
            &card,
            env(moai_cli::card::review_brief::TEAMS_VAR).as_deref(),
        ),
        Action::Spec {
            card,
            spec,
            unlink: _,
            by,
            generation,
            project,
            home,
        } => moai_cli::card::spec_link::link_at(
            &project,
            &resolve_home(home)?,
            &card,
            spec.as_deref(),
            by.as_deref(),
            generation,
        ),
        Action::Release {
            card,
            generation,
            by,
            reason,
            project,
            home,
        } => match (by, reason) {
            (Some(by), Some(reason)) => d::release_by_leader(
                &project,
                &resolve_home(home)?,
                &card,
                generation,
                d::session_holder("release", env).ok().as_deref(),
                &by,
                &reason,
            ),
            _ => d::release(
                &project,
                &resolve_home(home)?,
                &card,
                &d::session_holder("release", env)?,
                generation,
            ),
        },
        Action::Rescue {
            card,
            generation,
            by,
            reason,
            project,
            home,
        } => {
            let session = d::session_holder("rescue", env).ok();
            moai_cli::card::rescue::rescue(
                &project,
                &resolve_home(home)?,
                &card,
                &moai_cli::card::rescue::RescueRequest {
                    generation,
                    session: session.as_deref(),
                    by: &by,
                    reason: &reason,
                },
            )
        }
        Action::Handoff {
            card,
            generation,
            to,
            project,
            home,
        } => d::handoff(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("handoff", env)?,
            generation,
            &to,
        ),
        Action::Reclaim {
            card,
            generation,
            by,
            reason,
            lease_secs,
            project,
            home,
        } => d::reclaim(
            &project,
            &resolve_home(home)?,
            &card,
            &d::ReclaimRequest {
                to_holder: &d::session_holder("reclaim", env)?,
                generation,
                by: &by,
                reason: &reason,
                lease_secs,
                running_dir: std::env::current_dir().ok().as_deref(),
            },
        ),
        Action::Adopt {
            card,
            generation,
            lease_secs,
            project,
            home,
        } => {
            let running_dir = std::env::current_dir().map_err(|e| {
                format!("card adopt refused: the running folder cannot be read: {e}")
            })?;
            moai_cli::card::adopt::adopt(
                &project,
                &resolve_home(home)?,
                &card,
                &moai_cli::card::adopt::AdoptRequest {
                    to_holder: &d::session_holder("adopt", env)?,
                    generation,
                    lease_secs,
                    running_dir: &running_dir,
                },
            )
        }
        Action::Offer {
            card,
            generation,
            to,
            cancel,
            valid_secs,
            handover,
            project,
            home,
        } => moai_cli::card::offer::offer(
            &project,
            &resolve_home(home)?,
            &card,
            &moai_cli::card::offer::OfferRequest {
                holder: &d::session_holder("offer", env)?,
                generation,
                to: to.as_deref(),
                cancel,
                valid_secs,
                handover: handover.as_deref(),
            },
        ),
        Action::Accept {
            card,
            generation,
            lease_secs,
            project,
            home,
        } => {
            let accepter = d::session_holder("accept", env)?;
            // SPEC-20270101-leader-contract REQ-6: the confirmed leader accepts no card.
            d::refuse_leader(&project, "accept", &accepter)?;
            moai_cli::card::offer::accept(
                &project,
                &resolve_home(home)?,
                &card,
                &moai_cli::card::offer::AcceptRequest {
                    accepter: &accepter,
                    generation,
                    lease_secs,
                },
            )
        }
        Action::Next {
            project,
            project_flag,
            home,
        } => w::next(
            &project_flag.unwrap_or(project),
            &resolve_home(home)?,
            d::session_holder("next", env).ok().as_deref(),
        ),
        Action::Inbox {
            project,
            project_flag,
            leader,
            home,
        } => moai_cli::card::inbox::inbox(
            &project_flag.unwrap_or(project),
            &resolve_home(home)?,
            leader.as_deref(),
        ),
        Action::Stats {
            project,
            project_flag,
            ended_holders,
            home,
        } => {
            let read = if ended_holders {
                moai_cli::card::stats::stats_with_ended_holders
            } else {
                moai_cli::card::stats::stats
            };
            read(&project_flag.unwrap_or(project), &resolve_home(home)?)
        }
        Action::Triage {
            project,
            project_flag,
            home,
        } => moai_cli::card::triage::triage(&project_flag.unwrap_or(project), &resolve_home(home)?),
        Action::AuditStats {
            project,
            project_flag,
            days,
            bucket,
            now,
            home,
        } => moai_cli::card::audit_stats::audit_stats(
            &project_flag.unwrap_or(project),
            &resolve_home(home)?,
            &moai_cli::card::audit_stats::parse_request(days, bucket.as_deref(), now)?,
        ),
        Action::Exposed {
            card,
            kind,
            run,
            defects,
            head,
            project,
            home,
        } => {
            let session = d::session_holder("exposed", env).ok();
            moai_cli::card::audit_stats::record_exposed(
                &project,
                &resolve_home(home)?,
                &card,
                &moai_cli::card::audit_stats::ExposedRequest {
                    session: session.as_deref(),
                    kind: &kind,
                    run: &run,
                    defects,
                    head: head.as_deref(),
                },
            )
        }
        Action::Query {
            card,
            reservations,
            note,
            notes,
            project,
            home,
        } => moai_cli::card::query::query(
            &project,
            &resolve_home(home)?,
            &moai_cli::card::query::QueryRequest {
                cards: &card,
                reservations,
                note_ids: &note,
                notes,
            },
        ),
        Action::Overlap {
            paths,
            project,
            home,
        } => moai_cli::card::overlap::overlap(
            &project,
            &resolve_home(home)?,
            &moai_cli::card::overlap::OverlapRequest { paths: &paths },
        ),
        Action::Orchestrate {
            action:
                OrchestrateAction::Plan {
                    project,
                    project_flag,
                    agents_json,
                    home,
                },
        } => moai_cli::card::orchestrate::plan(
            &project_flag.unwrap_or(project),
            &resolve_home(home)?,
            agents_json.as_deref(),
        ),
        Action::Status {
            project,
            project_flag,
            watch,
            every,
            home,
        } => {
            let project = project_flag.unwrap_or(project);
            let home = resolve_home(home)?;
            if watch {
                moai_cli::card::status::watch(
                    &project,
                    &home,
                    every.unwrap_or(10),
                    &mut std::io::stdout(),
                )?;
                Ok(serde_json::json!({"action": "status", "writes": false}))
            } else {
                moai_cli::card::status::status(&project, &home)
            }
        }
        Action::Wait {
            cards,
            role,
            timeout,
            every,
            since,
            not_authors,
            project,
            home,
        } => moai_cli::card::wait::wait(
            &project,
            &resolve_home(home)?,
            &moai_cli::card::wait::WaitRequest {
                cards: &cards,
                timeout_secs: timeout,
                every_secs: every.unwrap_or(moai_cli::card::wait::EVERY_DEFAULT_SECS),
                since,
                not_authors: &not_authors,
                role: role.as_deref(),
            },
        ),
        Action::Note {
            card,
            kind,
            reference,
            by,
            generation,
            project,
            home,
        } => {
            // Standard input on a terminal: nobody types the text there, so refuse at once
            // instead of waiting for it (SPEC-20261126-card-note-tty-stdin).
            if std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                return Err(
                    "card note refused: standard input is a terminal; give the note \
                            text from a file or a heredoc, for example `moai card note <card> \
                            --kind <kind> < note.md`"
                        .to_string(),
                );
            }
            let home = resolve_home(home)?;
            // The one action that reads standard input (the help rule in `src/main.rs` reads
            // this arm).
            let text = w::read_note_text(std::io::stdin().lock())?;
            w::note_at(
                &project,
                &home,
                &card,
                &w::NoteRequest {
                    kind: &kind,
                    text: &text,
                    reference: reference.as_deref(),
                    by: by.as_deref(),
                    session: d::session_holder("note", env).ok().as_deref(),
                },
                generation,
            )
        }
        Action::Criterion {
            card,
            number,
            generation,
            met: _,
            evidence,
            withdraw: _,
            reason,
            project,
            home,
        } => {
            let change = match (&evidence, &reason) {
                (Some(evidence), None) => CriterionChange::Met { evidence },
                (None, Some(reason)) => CriterionChange::Withdrawn { reason },
                _ => return Err(
                    "card criterion refused: give --met --evidence REF or --withdraw --reason TEXT"
                        .to_string(),
                ),
            };
            w::criterion(
                &project,
                &resolve_home(home)?,
                &card,
                &d::session_holder("criterion", env)?,
                generation,
                number,
                change,
            )
        }
        Action::CriterionAdd {
            card,
            criteria,
            by,
            project,
            home,
        } => criterion_add(
            &project,
            &resolve_home(home)?,
            &card,
            &criteria,
            by.as_deref(),
        ),
        Action::Pr {
            card,
            number,
            merged_url,
            merge_commit,
            generation,
            repo,
            from,
            project,
            home,
        } => {
            let home = resolve_home(home)?;
            let holder = d::session_holder("pr", env)?;
            // The merged record: the local repository is the evidence and no host is asked
            // (SPEC-20261218-card-pr-merged-record REQ-8).
            if merged_url.is_some() || merge_commit.is_some() {
                if number.is_some() {
                    return Err(
                        "card pr refused: --merged-url and --merge-commit are not given with a pull request number"
                            .to_string(),
                    );
                }
                let (Some(url), Some(commit)) = (&merged_url, &merge_commit) else {
                    let missing = if merged_url.is_none() {
                        "--merged-url"
                    } else {
                        "--merge-commit"
                    };
                    return Err(format!(
                        "card pr refused: --merged-url and --merge-commit come together; {missing} is missing"
                    ));
                };
                return w::pr_merged(
                    &project,
                    &home,
                    &card,
                    &w::MergedPrRequest {
                        holder: &holder,
                        generation,
                        url,
                        merge_commit: commit,
                    },
                );
            }
            let Some(number) = number else {
                return Err(
                    "card pr refused: give the pull request number, or --merged-url with --merge-commit"
                        .to_string(),
                );
            };
            let transport = moai_cli::forge::transport::GhTransport::from_env()?;
            let clock = moai_cli::forge::policy::SystemClock;
            let connector = moai_cli::forge::connector::GithubConnector::new(
                &transport,
                &clock,
                moai_cli::forge::Config::default(),
            );
            w::pr(
                &project,
                &home,
                &card,
                &w::PrRequest {
                    holder: &holder,
                    generation,
                    number,
                    from: from.as_deref(),
                    repo: repo.as_deref(),
                },
                &connector,
            )
        }
        Action::Review {
            card,
            generation,
            keep,
            project,
            home,
        } => w::review_keeping(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("review", env)?,
            generation,
            &keep,
        ),
        Action::CiCheck {
            card,
            generation,
            timeout,
            base,
            os,
            rehearsal,
            project,
            home,
        } => {
            // The tests' seam for the fallback's local check program; the command line has no
            // flag for it and a release build does not read the variable at all.
            #[cfg(debug_assertions)]
            let fallback_check = env("MOAI_TEST_CI_CHECK").map(PathBuf::from);
            #[cfg(not(debug_assertions))]
            let fallback_check: Option<PathBuf> = None;
            moai_cli::card::ci_check::run(
                &project,
                &resolve_home(home)?,
                &moai_cli::card::ci_check::CiCheckRequest {
                    card: &card,
                    generation,
                    timeout_minutes: timeout
                        .unwrap_or(moai_cli::card::ci_check::TIMEOUT_DEFAULT_MINS),
                    base: base.as_deref(),
                    check_cmd: fallback_check.as_deref(),
                    os: os.as_ref().map(|s| s.0.as_slice()).unwrap_or(&[]),
                    rehearsal,
                },
            )
        }
        Action::Submit {
            card,
            generation,
            mutants,
            keep_open,
            project,
            home,
        } => {
            // The tests' seam for the long check program; the command line has no flag for it
            // and a release build does not read the variable at all.
            #[cfg(debug_assertions)]
            let submit_check = env("MOAI_TEST_SUBMIT_CHECK").map(PathBuf::from);
            #[cfg(not(debug_assertions))]
            let submit_check: Option<PathBuf> = None;
            moai_cli::card::submit::submit(
                &project,
                &resolve_home(home)?,
                &moai_cli::card::submit::SubmitRequest {
                    card: &card,
                    holder: &d::session_holder("submit", env)?,
                    generation,
                    mutants: mutants.as_deref(),
                    keep_open: &keep_open,
                    check_cmd: submit_check,
                },
            )
        }
        Action::GiveBack {
            card,
            generation,
            paths,
            project,
            home,
        } => w::give_back(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("give-back", env)?,
            generation,
            &paths,
        ),
        Action::LineLease {
            card,
            generation,
            paths,
            wait_secs,
            project,
            home,
            command,
        } => w::line_lease(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("line-lease", env)?,
            generation,
            &paths,
            wait_secs,
            &command,
        ),
        Action::Reopen {
            card,
            generation,
            project,
            home,
        } => w::reopen(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("reopen", env)?,
            generation,
        ),
        Action::Done {
            card,
            generation,
            project,
            home,
        } => w::done(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("done", env)?,
            generation,
        ),
        Action::Finish {
            card,
            head,
            met,
            withdraw,
            release_hold,
            evidence_report,
            evidence_note,
            generation,
            by,
            project,
            home,
        } => {
            // No session id is not a refusal: the call passes the gate only on an ended lease.
            let session = d::session_holder("finish", env).ok();
            let withdraw_pairs = moai_cli::card::finish::parse_withdraw(&withdraw)
                .map_err(|why| format!("card finish refused: {why}"))?;
            let release_pairs = moai_cli::card::finish::parse_release_hold(&release_hold)
                .map_err(|why| format!("card finish refused: {why}"))?;
            moai_cli::card::finish::finish_releasing(
                &project,
                &resolve_home(home)?,
                &card,
                &moai_cli::card::finish::FinishRequest {
                    session: session.as_deref(),
                    head: head.as_deref(),
                    met: &met,
                    evidence_report: evidence_report.as_deref(),
                    evidence_note: evidence_note.as_deref(),
                    generation,
                    by: &by,
                },
                &withdraw_pairs,
                &release_pairs,
            )
        }
        Action::Land {
            card,
            head,
            met,
            generation,
            by,
            keep_open,
            preflight,
            p0_rehearsal,
            resolve_tree,
            project,
            home,
        } => {
            let session = d::session_holder("land", env).ok();
            let check_cmd = land_join_check_seam(env);
            let request = moai_cli::card::land::LandRequest {
                session: session.as_deref(),
                head: &head,
                met: &met,
                generation,
                by: &by,
                keep_open,
                audited: None,
                check_cmd: check_cmd.as_deref(),
                internal_join: true,
                p0_rehearsal,
            };
            let landed = match resolve_tree.as_deref() {
                Some(tree) if preflight => moai_cli::card::land::land_preview_with_resolve_tree(
                    &project,
                    &resolve_home(home)?,
                    &card,
                    &request,
                    Some(tree),
                )?,
                Some(tree) => moai_cli::card::land::land_with_resolve_tree(
                    &project,
                    &resolve_home(home)?,
                    &card,
                    &request,
                    Some(tree),
                )?,
                None if preflight => {
                    // Judged only: nothing is written, so there is no remote copy to make.
                    moai_cli::card::land::land_preview(
                        &project,
                        &resolve_home(home)?,
                        &card,
                        &request,
                    )?
                }
                None => {
                    let mut landed = moai_cli::card::land::land(
                        &project,
                        &resolve_home(home)?,
                        &card,
                        &request,
                    )?;
                    // The remote copy never fails the landing; its state rides in the answer.
                    let copy = moai_cli::card::remote_copy::copy(&project, "land");
                    if let serde_json::Value::Object(map) = &mut landed {
                        map.insert("remote_copy".to_string(), copy.json());
                    }
                    landed
                }
            };
            Ok(landed)
        }
        Action::LandBatch {
            pairs,
            by,
            preflight,
            project,
            home,
        } => {
            let session = d::session_holder("land", env).ok();
            let check_cmd = land_check_seam(env);
            let mut answer = moai_cli::card::land::batch::land_batch(
                &project,
                &resolve_home(home)?,
                &moai_cli::card::land::batch::BatchRequest {
                    session: session.as_deref(),
                    by: &by,
                    pairs: &pairs,
                    check_cmd: check_cmd.as_deref(),
                    preflight,
                },
            )?;
            // One copy for the whole batch, after the last landing.
            if answer["landed"].as_array().is_some_and(|l| !l.is_empty()) {
                let copy = moai_cli::card::remote_copy::copy(&project, "land");
                answer["remote_copy"] = copy.json();
            }
            Ok(answer)
        }
        Action::LandQueue {
            by,
            preflight,
            project,
            home,
        } => {
            let session = d::session_holder("land", env).ok();
            let check_cmd = land_check_seam(env);
            let mut answer = moai_cli::card::land::queue::land_queue(
                &project,
                &resolve_home(home)?,
                &moai_cli::card::land::queue::QueueRequest {
                    session: session.as_deref(),
                    by: &by,
                    preflight,
                    check_cmd: check_cmd.as_deref(),
                },
            )?;
            // One copy for the whole queue, after the last landing.
            if answer["landed"].as_array().is_some_and(|l| !l.is_empty()) {
                let copy = moai_cli::card::remote_copy::copy(&project, "land");
                answer["remote_copy"] = copy.json();
            }
            Ok(answer)
        }
        Action::Rejoin {
            card,
            head,
            by,
            resolve_tree,
            preflight,
            project,
            home,
        } => {
            if by != "leader" {
                return Err(format!(
                    "card rejoin refused: only the leader rejoins a card: give --by leader (got \
                     {by}); nothing was changed"
                ));
            }
            let session = d::session_holder("land", env).ok();
            moai_cli::card::rejoin::rejoin(
                &project,
                &resolve_home(home)?,
                &card,
                &moai_cli::card::rejoin::RejoinRequest {
                    session: session.as_deref(),
                    head: &head,
                    resolve_tree: resolve_tree.as_deref(),
                    preflight,
                },
            )
        }
        Action::LandSync {
            from,
            spec,
            by,
            project,
            home,
        } => {
            let session = d::session_holder("land", env).ok();
            // The tests' seam for the check program; the command line has no flag for it and a
            // release build does not read the variable at all.
            #[cfg(debug_assertions)]
            let check_cmd = env("MOAI_TEST_LAND_SYNC_CHECK").map(PathBuf::from);
            #[cfg(not(debug_assertions))]
            let check_cmd: Option<PathBuf> = None;
            let mut answer = moai_cli::card::land::sync::land_sync(
                &project,
                &resolve_home(home)?,
                &moai_cli::card::land::sync::SyncRequest {
                    session: session.as_deref(),
                    by: &by,
                    from: &from,
                    spec: &spec,
                    check_cmd: check_cmd.as_deref(),
                },
            )?;
            // The remote copy never fails the sync; its state rides in the answer.
            if answer["moved"].as_bool() == Some(true) {
                let copy = moai_cli::card::remote_copy::copy(&project, "land");
                answer["remote_copy"] = copy.json();
            }
            Ok(answer)
        }
        Action::ReleaseFinish {
            head,
            by,
            project,
            home,
        } => {
            let session = d::session_holder("land", env).ok();
            let mut answer = moai_cli::card::land::release_finish::release_finish(
                &project,
                &resolve_home(home)?,
                &moai_cli::card::land::release_finish::Request {
                    session: session.as_deref(),
                    by: &by,
                    head: &head,
                },
            )?;
            // The copy runs even when nothing moved, so an earlier copy that failed is finished;
            // it never fails the command.
            answer["remote_copy"] = moai_cli::card::remote_copy::copy(&project, "land").json();
            Ok(answer)
        }
        Action::Verdict {
            card,
            head,
            base,
            verdict,
            tier,
            evidence,
            receipt_head,
            receipt_step,
            open,
            defects_blocking,
            defects_nonblocking,
            findings_first,
            worktree,
            project,
            home,
        } => {
            let session = d::session_holder("verdict", env).ok();
            let home = resolve_home(home)?;
            let mut answer = moai_cli::card::verdict::verdict(
                &project,
                &home,
                &card,
                &moai_cli::card::verdict::VerdictRequest {
                    session: session.as_deref(),
                    head: &head,
                    base: &base,
                    verdict: &verdict,
                    tier,
                    evidence: &evidence,
                    receipt_head: receipt_head.as_deref(),
                    steps: &receipt_step,
                    open: &open,
                    defects_blocking,
                    defects_nonblocking,
                    findings_first,
                },
            )?;
            // The verdict recorded; the `?` above is REQ-4 (SPEC-20261205-verdict-worktree-cleanup):
            // a refused or failed recording runs nothing of what follows. A repeat verdict
            // (`written` false) cleans too: the run is idempotent, and a kept worktree keeps its
            // own reasons.
            let card_id = answer["card_id"]
                .as_i64()
                .ok_or("the verdict answer names no card id")?;
            let registration =
                moai_cli::worktree_cleanup::audit_registration_path(&project, card_id);
            if let Some(named) = &worktree {
                let absolute = if named.is_absolute() {
                    named.clone()
                } else {
                    std::env::current_dir()
                        .map_err(|e| {
                            format!(
                                "--worktree {}: no working folder to read it against: {e}",
                                named.display()
                            )
                        })?
                        .join(named)
                };
                if let Some(dir) = registration.parent() {
                    std::fs::create_dir_all(dir)
                        .map_err(|e| format!("{dir:?} could not be created: {e}"))?;
                }
                std::fs::write(
                    &registration,
                    format!(
                        "{}\n",
                        serde_json::json!({"path": absolute.display().to_string()})
                    ),
                )
                .map_err(|e| format!("{registration:?} could not be written: {e}"))?;
            }
            let cleanup = moai_cli::card::cleanup::run_verdict(&project, &home, card_id);
            // Forgetting the registration can only end in keeping the worktree, so it is deleted
            // whatever the cleanup answered (card note 12975, decision 3) — also when no
            // `--worktree` named one, the registration the kit's own creation left is consumed by
            // the verdict that read it.
            let _ = std::fs::remove_file(&registration);
            answer["cleanup"] = cleanup;
            Ok(answer)
        }
        Action::RemoteCopy { project } => Ok(moai_cli::card::remote_copy::entry(&project)),
        Action::Drift {
            restore,
            apply,
            plan_digest,
            permission_reference,
            by,
            project,
            home,
        } => moai_cli::card::drift::drift(
            &project,
            &resolve_home(home)?,
            &moai_cli::card::drift::DriftRequest {
                restore,
                apply,
                plan_digest: plan_digest.as_deref(),
                permission_reference: permission_reference.as_deref(),
                by: by.as_deref(),
            },
        ),
        Action::GuardRepoint {
            apply,
            revert,
            plan_digest,
            permission_reference,
            project,
        } => moai_cli::card::guard::repoint::repoint(
            &project,
            &moai_cli::card::guard::repoint::RepointRequest {
                apply,
                revert: revert.as_deref(),
                plan_digest: plan_digest.as_deref(),
                permission_reference: permission_reference.as_deref(),
            },
        ),
        Action::GuardMode {
            apply,
            plan_digest,
            permission_reference,
            project,
            home,
        } => moai_cli::card::guard::mode::guard_mode(
            &project,
            &resolve_home(home)?,
            &moai_cli::card::guard::mode::ModeRequest {
                apply,
                plan_digest: plan_digest.as_deref(),
                permission_reference: permission_reference.as_deref(),
            },
        ),
        Action::Guard { state } => {
            let mut input = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut input)
                .map_err(|e| format!("card guard refused: cannot read the transaction: {e}"))?;
            moai_cli::card::guard::run(&state, &input)?;
            Ok(serde_json::json!({"action": "guard", "state": state, "allowed": true}))
        }
        Action::Renew {
            card,
            generation,
            lease_secs,
            project,
            home,
        } => w::renew(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("renew", env)?,
            generation,
            lease_secs,
        ),
        Action::Repair {
            card,
            generation,
            branch,
            worktree,
            by,
            reason,
            project,
            home,
        } => moai_cli::card::repair::repair(
            &project,
            &resolve_home(home)?,
            &card,
            &moai_cli::card::repair::RepairRequest {
                holder: &d::session_holder("repair", env)?,
                generation,
                branch: branch.as_deref(),
                worktree: worktree.as_deref(),
                by: &by,
                reason: &reason,
            },
        ),
        Action::Check {
            card,
            generation,
            path,
            project,
            home,
        } => w::check(
            &project,
            &resolve_home(home)?,
            &card,
            &d::session_holder("check", env)?,
            generation,
            &path,
        ),
    }
}
