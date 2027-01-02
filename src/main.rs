use clap::{error::ErrorKind, Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use moai_cli::{contract, session_launch, SessionRequest};
use std::{
    io::{self, Read},
    path::PathBuf,
    process::ExitCode,
};

mod auto_update;
mod hook_entry;
mod hook_latency;
mod ops;

/// Where a 06-C command reads its claim record: the local journal, or a record file that must
/// agree with the Issue claim comment it names (the file is input, not an authority).
#[derive(Args)]
struct RecordSource {
    /// The 16-hex task key of a record in the local claim journal.
    #[arg(long)]
    task: Option<String>,
    /// A ClaimRecord JSON file (a claim relayed outside the local journal).
    #[arg(long)]
    record: Option<PathBuf>,
    /// The Issue claim comment as JSON (`id`, `body`); required with --record.
    #[arg(long)]
    claim_comment: Option<PathBuf>,
}

impl RecordSource {
    fn load(&self, project: &std::path::Path) -> Result<moai_cli::claim::ClaimRecord, String> {
        moai_cli::worktree::load_record(
            project,
            self.task.as_deref(),
            self.record.as_deref(),
            self.claim_comment.as_deref(),
        )
    }
}

#[derive(Parser)]
#[command(
    // `--version` prints `<name> <version>`: the first line is `moai <ver> (rust)`, the build
    // signature other tools compare. Readers accept the earlier `moai-cli <ver> (rust)` too
    // (`bin_names` same-build check, install generation, release check, skill text).
    name = "moai",
    // One `main` serves both binary names (`moai`, `moai-cli`; #2790 R1). Usage and help name
    // `moai` whichever name ran (#2812 W3), so the two binaries print the same text.
    bin_name = "moai",
    version = moai_cli::VERSION_SIGNATURE,
    // Card C-67 S1: `--version` adds a second line naming the kind of build (local or
    // unnumbered); `-V` and every reader of the first line see the signature alone.
    long_version = moai_cli::LONG_VERSION,
    about = "MoAI RC internal execution tool",
    args_conflicts_with_subcommands = true
)]
struct Cli {
    /// Color on a terminal: auto, always (even with NO_COLOR or TERM=dumb) or never; put it before the command.
    #[arg(
        long,
        value_enum,
        value_name = "WHEN",
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true
    )]
    color: moai_cli::ui::ColorFlag,
    #[command(flatten)]
    launch: LaunchOpts,
    #[command(subcommand)]
    command: Option<Command>,
}

/// A leading `--color <WHEN>` or `--color=<WHEN>` with a valid value (#2799 ③): the choice and
/// how many words it takes. Anything else is left to clap, which reports it.
fn leading_color(argv: &[String]) -> Option<(moai_cli::ui::ColorFlag, usize)> {
    use clap::ValueEnum;
    let parse = |v: &str| moai_cli::ui::ColorFlag::from_str(v, false).ok();
    let first = argv.get(1)?;
    if first == "--color" {
        return parse(argv.get(2)?).map(|c| (c, 2));
    }
    first
        .strip_prefix("--color=")
        .and_then(parse)
        .map(|c| (c, 1))
}

/// The command line with a leading `--color` taken out, so every place that reads the
/// command word from position 1 (hook mode, `help --all`, the usage and error frames) reads
/// the same word with or without it.
fn command_argv() -> &'static [String] {
    static ARGV: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    ARGV.get_or_init(|| without_leading_color(without_reexec_flag(std::env::args().collect())))
}

/// The word the v3 updater puts first when it starts the binary it just installed
/// (`moai --moai-reexeced update …`); the rest of the line is the command as given
/// (SPEC-20261207-upgrade-path-v3 REQ-5).
const REEXEC_FLAG: &str = "--moai-reexeced";

fn without_reexec_flag(mut argv: Vec<String>) -> Vec<String> {
    if argv.get(1).is_some_and(|w| w == REEXEC_FLAG) {
        argv.remove(1);
    }
    argv
}

fn without_leading_color(mut argv: Vec<String>) -> Vec<String> {
    if let Some((_, words)) = leading_color(&argv) {
        argv.drain(1..1 + words);
    }
    argv
}

/// Options of `moai cc|glm` (00-F #2028).
#[derive(Args)]
struct LaunchOpts {
    /// Start the coordination window: session `leader-<project name>`, the permission bypass
    /// (`--dangerously-skip-permissions`) unless `--permissions` is given, and the first input
    /// `/moai leader`.
    #[arg(short = 'l', long)]
    leader: bool,
    /// Start a lane: session `agent-<english name>` (a name chosen at random among the names of
    /// the launcher's list that no other session on this machine holds; a numbered one such as
    /// `agent-<english name>-2` when no listed name is free),
    /// the permission bypass unless `--permissions` is given, and the first input `/moai agent`.
    #[arg(short = 'a', long)]
    agent: bool,
    /// Session name (none by default; `-l` names it `leader-<project name>`, `-a` takes a name chosen
    /// at random among the free `agent-<english name>`, or a numbered `agent-<english name>-2` when
    /// none is free; with a role flag this name replaces those and is held on this machine the same way).
    /// `-n` is the short form of `--name`; when one run spells a name with both spellings, both
    /// must spell the same one.
    // The two spellings are collected as occurrences and collapsed by `collapsed_session_name`,
    // because clap's default `Set` action would silently keep the last value.
    #[arg(
        id = "name",
        short = 'n',
        long = "name",
        value_name = "NAME",
        action = clap::ArgAction::Append
    )]
    name_occurrences: Vec<String>,
    /// The one session name the launch reads, collapsed from `name_occurrences` at the top of
    /// `launch` (SPEC-20261210-launcher-name-ownership REQ-2); no parsed argument fills it.
    #[arg(skip)]
    name: Option<String>,
    /// Main model (default `opus`).
    #[arg(long)]
    model: Option<String>,
    /// Auto-compact window of a `-l` or `-a` launch (a token count from 100000 to 1000000, or like
    /// `400k` or `1M`); without it `cc` passes no window and the host chooses, while `glm`
    /// passes 1000000 (`CLAUDE_CODE_AUTO_COMPACT_WINDOW`) on every launch. A launch without a
    /// role ignores the option.
    #[arg(long, value_name = "SIZE")]
    autocompact: Option<String>,
    /// Effort (default `medium` on `cc` and `glm`).
    #[arg(long)]
    effort: Option<String>,
    /// Use a named glm key for this launch: with a project binding of several names
    /// (`moai key-use glm glm-1,glm-2`) each new launch picks uniformly at random among the
    /// keys with the fewest live sessions on this machine, and a running session keeps its key
    /// for its whole life. `--key NAME` runs this one launch on exactly that named key and
    /// ignores the bound list; the value is read from the vault, never printed. `cc` (claude
    /// host) refuses this flag: named keys are a glm feature. An `ANTHROPIC_AUTH_TOKEN` in the
    /// environment wins over `--key` and the bound list. A glm launch also sets, as defaults, a
    /// retry watchdog with a 30-minute wait and a cap of 4 concurrent agents; a non-empty value
    /// already in the shell is kept, and a value in a settings file's `env` block wins over both.
    /// A 429 `[1302]` is transient and the watchdog retries it;
    /// `[1308]` or `[1310]` means that key's usage is used up and retrying does not clear it, so
    /// bind the other keys and relaunch. Sessions started before this update count as zero until
    /// relaunched.
    #[arg(long, value_name = "NAME")]
    key: Option<String>,
    /// Advisor model on Claude hosts (fable|opus|sonnet or a full claude-* id); `opus` when the
    /// model is left out. None by default, also with `-a`; the user setting `launcher.advisor` can
    /// turn it on. May bill to usage credits.
    #[arg(long, value_name = "MODEL", num_args = 0..=1, default_missing_value = "opus")]
    advisor: Option<String>,
    /// Pass no `--advisor` even when the user setting `launcher.advisor` turns it on.
    #[arg(long)]
    no_advisor: bool,
    /// Keep permission prompts: no permission flag at all (Claude hosts), so the host starts in the
    /// mode its own settings choose. Without it a launch starts in the mode of its host: `cc` in
    /// auto mode (`--permission-mode auto`), `glm` in the bypass
    /// (`--dangerously-skip-permissions`); the user setting `launcher.role_access` sets `auto`,
    /// `full` or `prompt` for every launch without a role flag (`glm` never uses auto mode, and
    /// `-l`/`-a` start in the bypass whatever it holds).
    #[arg(long)]
    permissions: bool,
    /// Continue an existing conversation instead of opening a new one: `-r <id>` (or `--resume
    /// <id>`) resumes that session by its id or name, bare `-r`/`--resume` opens the host's
    /// session picker. The mode, effort, key helper and permission flags of a new launch stay
    /// the same, the session keeps its name, and no first input is sent: the conversation
    /// already holds the role mode. With `-a`, give `--name` unless the value is the lane's
    /// `agent-` name: no new name is picked. Refused with `--continue`.
    #[arg(short = 'r', long, value_name = "ID", num_args = 0..=1)]
    resume: Option<Option<String>>,
    /// Continue the most recent conversation in the current directory (`--continue`). Same
    /// rules as `--resume`; refused with `--resume`.
    #[arg(short = 'c', long = "continue", id = "continue")]
    continue_conversation: bool,
    /// Map every model alias (opus, sonnet, haiku, fable) to this launch's model, so a
    /// subagent that declares `model: opus` runs the same model as the lane (GitHub #3263).
    /// The model is `--model`, else the saved launcher model, else the role default. `moai cc`
    /// refuses it: aliases are a glm feature. Saved for every launch with `moai update` as
    /// `launcher.glm_alias_model`.
    #[arg(long)]
    alias_model: bool,
    /// Print the composed command as JSON instead of starting the host.
    #[arg(long, visible_alias = "print-command")]
    dry_run: bool,
    /// Print the JSON result even on a terminal (a pipe or a file always gets it; #3004 P9).
    #[arg(long, hide = true)]
    json: bool,
}

/// `moai cc|glm [options] [PROMPT]`: a plain host session; no role is guessed (Issue #2053).
#[derive(Args)]
struct HostLaunch {
    #[command(flatten)]
    launch: LaunchOpts,
    /// Extra first-prompt text (no host takes it: a Claude host is told it was not passed). Not
    /// allowed with `-l` or `-a`: those hand the host the first input themselves.
    prompt: Option<String>,
}
#[derive(Subcommand)]
enum Command {
    /// The one-file operations under `src/ops/` (#2617): add a file there, not a variant here.
    #[command(flatten)]
    Op(ops::Ops),
    /// Revert the files one apply published
    ///
    /// Revert exactly the files one apply request published, from its receipt
    /// (Issue #1989, 01-B). Files changed since the apply are skipped, never overwritten.
    ApplyRecover {
        project: PathBuf,
        /// Receipt id printed by the apply result (`receipt` field) or the file stem
        /// under `<PROJECT>/.moai-cli/receipts/`.
        #[arg(long)]
        receipt: String,
        #[arg(long)]
        permission_reference: String,
        /// Confirm a recovery that changes HOME files. It takes the token of the blocked
        /// answer, and is passed only after the listed files were shown to the user.
        #[arg(long, value_name = "TOKEN")]
        confirm_home: Option<String>,
    },
    /// Build the code map index
    ///
    /// Build an incremental-index generation (C6 #2182): scan the tracked files, stage an
    /// immutable manifest directory, and publish it with an atomic pointer swap. A failed
    /// build keeps the previous generation and marks partial (REQ-C6-01).
    IndexBuild { project: PathBuf },
    /// Preview moving MoAI state into the home layout
    ///
    /// P09 opt-in home layout (#2175): measure the receipt/outbox/claim stores and bind
    /// a move plan to `~/.moai/projects/<project_id>/`. Writes nothing.
    LayoutPlan { project: PathBuf },
    /// Copy MoAI state into a previewed home layout
    ///
    /// Execute a confirmed layout plan: copy without deleting the originals, verify the
    /// copy, then switch the pointer (`layout.json`). The default stays project-side.
    LayoutApply {
        project: PathBuf,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
    },
    /// Preview migrating Go MoAI data on a test HOME
    ///
    /// Go MoAI migration preview (#2016) on a prepared synthetic HOME only: typed request
    /// on stdin (`hosts`, `mode`, `go_release`, `selections`); shows ownership, the
    /// update-conflict preview and the plan digest. Writes nothing.
    MigratePlan {
        /// Synthetic home: a temporary directory carrying `.moai-synthetic-home`.
        home: PathBuf,
    },
    /// Apply a previewed Go MoAI migration
    ///
    /// Apply a previewed migration (#2016): the exact plan on stdin must equal a fresh
    /// recompute and `--plan-digest`. Backs up, then copies only the selected owned files
    /// to `.moai-cli/imports/`; the Go source is kept.
    MigrateApply {
        home: PathBuf,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
    },
    /// Preview undoing one migration apply
    ///
    /// Read-only recovery plan for one migration apply (#2016), from its backup manifest.
    MigrateRecoveryPlan {
        home: PathBuf,
        /// The apply's backup id (its plan digest).
        #[arg(long)]
        backup: String,
    },
    /// Remove the imports one migration apply made
    ///
    /// Remove only the imports one migration apply published (#2016); changed files are
    /// kept. The recovery plan travels on stdin and must match a fresh recompute.
    MigrateRecover {
        home: PathBuf,
        #[arg(long)]
        backup: String,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
    },
    /// Claim a task with one Issue comment
    ///
    /// Claim a task (06-A #2005): typed JSON request on stdin; posts exactly one claim
    /// comment (⑤) behind the same-host journal serialization (①) and records the record.
    ClaimAcquire { project: PathBuf },
    /// Run a heavy command in a machine-wide slot
    ///
    /// Wait for one of N machine-wide heavy-run slots, run COMMAND holding it, and exit with
    /// COMMAND's code (#2677). Same folder and lock as the removed `tools/heavy_check_slot.py`; while
    /// waiting and when COMMAND ends it prints the load averages and free disk space. The machine's
    /// limits come from `limits.json` in the slot folder (defaults 3 slots, 50 GB, 80 % swap on
    /// Linux, 10 % memory free on macOS); a flag only tightens them (#2930). A run that passes
    /// its time limit (`--time-limit`, default 3600 s; 0 disables) is ended with its process
    /// group — TERM, then KILL — and the wrapper exits 124. A slot whose recorded holder was
    /// killed is taken back by the next caller, which ends the dead holder's leftover
    /// processes and process group first. Unix only.
    HeavySlotAcquire {
        /// Slot count; only a value below `limits.json`'s (default 3) takes effect.
        #[arg(long)]
        max: Option<usize>,
        /// The caller's name, shown by `heavy-slot-status`.
        #[arg(long)]
        name: String,
        /// Slot folder (default `${XDG_CACHE_HOME:-~/.cache}/moai/heavy-slots`).
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Take the slot from the short-run folder beside the main one (`<dir>-short`), so a
        /// short run does not queue behind long ones; that folder has two slots at most
        /// (SPEC-20261205-heavy-slot-guards REQ-5, D-4).
        #[arg(long)]
        short: bool,
        /// End the command and its process group (TERM, then KILL) after this many seconds
        /// and exit 124. Default 3600 (1 h); 0 disables.
        #[arg(long, value_name = "SECONDS")]
        time_limit: Option<u64>,
        /// Start nothing (exit 75) while the working folder's file system has less free space,
        /// in decimal GB; only a value above `limits.json`'s (default 50) takes effect.
        #[arg(long)]
        min_free_gb: Option<u64>,
        /// Start nothing (exit 75) while swap use is above this percent (Linux; macOS is
        /// judged on memory pressure); only a value below `limits.json`'s (default 80) takes
        /// effect.
        #[arg(long)]
        max_swap_pct: Option<u64>,
        /// macOS: start nothing (exit 75) while the memory free percentage
        /// (`kern.memorystatus_level`) is below this; only a value above `limits.json`'s
        /// (default 10) takes effect. Critical memory pressure always refuses.
        #[arg(long)]
        min_mem_free_pct: Option<u64>,
        /// The heavy command and its arguments, after `--`.
        #[arg(last = true)]
        command: Vec<String>,
    },
    /// List the heavy-run slots held now
    ///
    /// List the heavy-run slots held now, the slot paths refused, and the machine's load and
    /// free disk space (#2677). Reads only.
    HeavySlotStatus {
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Run the smoke harness in a temporary world
    ///
    /// Boots the built binary (default: $CARGO_TARGET_DIR/debug/moai, else target/debug/moai)
    /// in an empty temporary HOME and a temporary git project, prints one trace line per step
    /// and ends with `smoke: <area> pass|fail steps=<n> ...` (exit 0 / 1; 2 = usage). It never
    /// reads or writes the real HOME. Details: tools/smoke/run.sh.
    Smoke {
        /// install | update | project | launcher | all
        area: String,
        /// The moai binary under test
        #[arg(long, value_name = "PATH")]
        bin: Option<PathBuf>,
        /// The checkout holding skills/ and agents/
        #[arg(long, value_name = "ROOT")]
        repo: Option<PathBuf>,
        /// Keep the temporary root
        #[arg(long)]
        keep: bool,
    },
    /// List the open cards a lane may take
    ///
    /// List the open cards a lane may take (#2675): typed JSON `{schema_version, owner, repo}`
    /// on stdin; GET only. Every open Issue lands in one bucket (free, expired, unjudged,
    /// reserved, claimed, held, epics, blocked); `startable_count` (= `free_count`) counts only
    /// the work a lane can start now, so expired claims and cards whose text says HOLD without
    /// a hold label are listed apart; an empty result says `free_count: 0` (#2973).
    QueueFree { project: PathBuf },
    /// Read the merge train from the leader's comment
    ///
    /// Read the merge train in a pinned leader Issue comment; GET only, no local store.
    QueueQuery { project: PathBuf },
    /// Run one leader supervision tick
    ///
    /// Leader supervision tick (rc.2 A3 #2162): typed JSON request on stdin; GET-only read
    /// of open PRs, reports only what changed since the last tick, drafts assignee hints.
    LeaderTick { project: PathBuf },
    /// Record a dispatch revision
    ///
    /// Record a dispatch revision over durable S1 messages (typed JSON stdin).
    DispatchRecord {
        project: PathBuf,
        #[arg(long)]
        permission_reference: String,
    },
    /// Record a dispatch acknowledgement and decision
    ///
    /// Record received ACK and explicit accepted/deferred/rejected decision, separately.
    DispatchAck {
        project: PathBuf,
        #[arg(long)]
        permission_reference: String,
    },
    /// Record that an accepted dispatch has started
    ///
    /// Record the receiver's separate start packet for an accepted, current dispatch
    /// revision (typed JSON stdin); not ownership, a claim or completion.
    DispatchStart {
        project: PathBuf,
        #[arg(long)]
        permission_reference: String,
    },
    /// Check dispatch revisions and late acknowledgements
    ///
    /// Observe dispatch revisions, decisions and the five-minute ACK alert (GET only).
    /// Never authorizes a claim or an audit gate.
    DispatchCheck,
    /// Publish a durable message
    ///
    /// Publish a durable message from typed JSON on stdin; queued is not receiver ACK
    /// or business acceptance.
    MessageRecord {
        project: PathBuf,
        #[arg(long)]
        permission_reference: String,
    },
    /// Publish a receiver acknowledgement
    ///
    /// Publish an explicit receiver ACK from typed JSON on stdin; not business acceptance
    /// or completion.
    MessageAck {
        project: PathBuf,
        #[arg(long)]
        permission_reference: String,
    },
    /// Reconcile local messages with the remote
    ///
    /// Reconcile messages from typed JSON on stdin: remote GET only, with local
    /// reconciliation writes; never publishes messages or ACKs.
    MessageReconcile { project: PathBuf },
    /// Check that a worktree is safe to leave
    ///
    /// Lane handoff gate (rc.2 A10 #2264): typed JSON request on stdin; read-only
    /// verification that the worktree is safe to exit — status clean, HEAD ==
    /// observed remote == PR head, claim trailers on lane-authored non-merge commits, leader report
    /// record present, no publish_unknown outbox effects. A failed status blocks
    /// the exit (kind blocked, exit 1) with a preservation note.
    LaneHandoffCheck { project: PathBuf },
    /// Show the status table of the named lanes
    ///
    /// Lane status table (rc.2 A11 #2265): typed JSON request on stdin; GET-only read of the
    /// named Issues, their open PRs and the local worktrees; writes nothing.
    LaneStatus { project: PathBuf },
    /// Check claim ownership before a commit or push
    ///
    /// Re-verify claim ownership before a commit or push (rc.2 A9 #2255); GET only. Typed
    /// request on stdin, the same request as flags (`--issue N --comment ID --lane NAME`,
    /// #2838), or `--hook` with a host PreToolUse input (refusal exits 2).
    ClaimVerify {
        project: PathBuf,
        #[arg(long, conflicts_with = "issue")]
        hook: bool,
        /// Issue number of the claim; with it, the request comes from flags, not stdin.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..), requires_all = ["comment", "lane"])]
        issue: Option<i64>,
        /// Id of your claim comment on the Issue.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..), requires = "issue")]
        comment: Option<i64>,
        /// Your session name, as written in the claim line (`session=`).
        #[arg(long, requires = "issue")]
        lane: Option<String>,
        /// OWNER/REPO; default: the project's `origin` remote on GitHub.
        #[arg(long, requires = "issue")]
        repo: Option<String>,
        /// GitHub login whose claim lines count (repeatable); default: any author.
        #[arg(long = "allowed-author", requires = "issue")]
        allowed_author: Vec<String>,
    },
    /// Link a claim to the worktree you work in
    ///
    /// Point your active claim record at the worktree and branch you really work in (#3030),
    /// so `claim-verify --hook` guards your commits there: run it after you made a worktree
    /// or renamed the branch following the claim. Path and branch are read from git, never
    /// typed. It checks your ownership against the claim comment first (GET only), changes
    /// only the record's worktree, and writes nothing when the record already says the same.
    ClaimLink {
        /// A folder of the clone whose journal holds the claim (run it inside the new worktree).
        project: PathBuf,
        /// Issue number of the claim.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        issue: i64,
        /// Id of your claim comment on the Issue.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        comment: i64,
        /// Your session name, as written in the claim line (`session=`).
        #[arg(long)]
        lane: String,
        /// OWNER/REPO; default: the project's `origin` remote on GitHub.
        #[arg(long)]
        repo: Option<String>,
        /// The folder to link; default: the project folder.
        #[arg(long)]
        worktree: Option<PathBuf>,
    },
    /// Show the current claim record of a task
    ///
    /// Read the current claim record of a task key; byte-identical when repeated.
    ClaimShow {
        project: PathBuf,
        /// The 16-hex task key an acquire returned.
        #[arg(long)]
        task: String,
    },
    /// Close the active claim as cancelled
    ///
    /// Close the active claim as `cancelled`; the epoch must match the current record.
    ClaimRelease {
        project: PathBuf,
        #[arg(long)]
        task: String,
        #[arg(long)]
        epoch: u64,
        /// Recorded in the release effect.
        #[arg(long)]
        reason: Option<String>,
    },
    /// Hand a claim to another session
    ///
    /// Explicit leader handoff (06-B #2006): liveness probe, worktree evidence, close as
    /// `handed_off`; an alive or indeterminate owner needs --force-explicit.
    ClaimHandoff {
        project: PathBuf,
        /// The 16-hex task key an acquire returned.
        #[arg(long)]
        task: String,
        /// The epoch the request saw; a mismatch is a `stale_request` refusal (REQ-06B-01).
        #[arg(long = "from-epoch")]
        from_epoch: u64,
        #[arg(long)]
        reason: String,
        /// Override the alive/indeterminate gate; the reason stays required.
        #[arg(long = "force-explicit")]
        force_explicit: bool,
        /// This host's id; the liveness probe runs only for a local-process owner whose
        /// host_id matches.
        #[arg(long)]
        host_id: Option<String>,
    },
    /// Record an external write before it is sent
    ///
    /// Record an external-write intent before it is sent (REQ-06B-06); payload JSON on
    /// stdin gives the intent digest. A stale epoch is fenced (REQ-06B-08).
    EffectIntend {
        project: PathBuf,
        #[arg(long)]
        task: String,
        /// The epoch the caller believes it is publishing under.
        #[arg(long)]
        epoch: u64,
        /// Operation word (portable name, 07-B format).
        #[arg(long)]
        operation: String,
        #[arg(long = "project-id")]
        project_id: String,
        #[arg(long = "local-id")]
        local_id: String,
        #[arg(long)]
        attempt: u32,
        /// The publish kind, e.g. comment_post or pr_create.
        #[arg(long)]
        kind: String,
    },
    /// Confirm or mark uncertain an intended write
    ///
    /// Confirm an intended effect after the write returned, or mark it uncertain.
    EffectConfirm {
        project: PathBuf,
        #[arg(long)]
        task: String,
        #[arg(long = "operation-id")]
        operation_id: String,
        /// What the remote returned (empty allowed for uncertain).
        #[arg(long = "response-id", default_value = "")]
        response_id: String,
        /// The observed outcome; `uncertain` marks the interrupted case.
        #[arg(long = "observed-state")]
        observed_state: String,
    },
    /// Reconcile uncertain writes with the remote
    ///
    /// Reconcile uncertain effects against the remote by their stable marker (GET only,
    /// never re-creates). `--remote-probe` replaces the built-in comment lookup (tests).
    EffectsReconcile {
        project: PathBuf,
        #[arg(long)]
        task: String,
        /// Probe command: exit 0 + `{"remote_id":...}` found, 4 absent, 5 + seconds
        /// rate limited.
        #[arg(long = "remote-probe")]
        remote_probe: Option<String>,
    },
    /// Check the open pull requests against the WIP cap
    ///
    /// Flow control (A13 #2279): WIP cap check over the open pull requests of the
    /// repository — the assignment-refusal signal (the refusal itself is the
    /// leader's act). GET-only.
    FlowWipCheck {
        /// GitHub owner (e.g. modu-ai).
        #[arg(long)]
        owner: String,
        /// GitHub repository name.
        #[arg(long)]
        repo: String,
        /// The lane account whose open PRs are counted (author login).
        #[arg(long)]
        lane: String,
        /// Lane open-PR cap (user-specified default 2, not a measured baseline).
        #[arg(long, default_value_t = moai_cli::flow::DEFAULT_LANE_CAP)]
        lane_cap: u64,
        /// Total open-PR cap (user-specified default 8, not a measured baseline).
        #[arg(long, default_value_t = moai_cli::flow::DEFAULT_TOTAL_CAP)]
        total_cap: u64,
    },
    /// Preview the managed Claude Code settings keys
    ///
    /// Preview a three-way merge of the managed keys (`outputStyle`, `statusLine`, `permissions`, `env`, `model`) on stdin
    /// into PROJECT/.claude/settings.json (#2239); other keys are refused. Writes nothing.
    ClaudeSettingsPlan {
        project: PathBuf,
        /// `project` (default): .claude/settings.json. `local`: .claude/settings.local.json, the
        /// file Claude Code also reads for sessions in a linked worktree (#2581).
        #[arg(long, default_value = "project")]
        scope: String,
        /// Keys the request does not name keep the value MoAI owns, so setting one key never
        /// drops another (card C-70).
        #[arg(long)]
        keep_owned: bool,
    },
    /// Write previewed Claude Code settings keys
    ///
    /// Apply a previewed settings merge: same stdin, the preview's digest and a permission
    /// reference. Writes the project settings file and its receipt only; home is refused.
    ClaudeSettingsApply {
        project: PathBuf,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
        /// The scope the plan was made for (#2581); the digest binds it.
        #[arg(long, default_value = "project")]
        scope: String,
        /// The `confirm_token` a conflict plan offered (#2383): after the user confirms, keep
        /// the existing file in `.moai-cli/settings-backups/` and replace the conflicting keys.
        #[arg(long)]
        confirm_replace: Option<String>,
        /// The same `--keep-owned` the plan used; the digest binds the merged request.
        #[arg(long)]
        keep_owned: bool,
    },
    /// Preview the MoAI hook set for one host
    ///
    /// Preview the MoAI hook set for one host in PROJECT (rc.2 I1 #2238); writes nothing.
    HooksPlan {
        project: PathBuf,
        /// `claude` (.claude/settings.json `hooks`).
        #[arg(long)]
        host: String,
    },
    /// Write a previewed hook set
    ///
    /// Write a previewed hook set and its receipt; requires the plan digest.
    HooksApply {
        project: PathBuf,
        #[arg(long)]
        host: String,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
    },
    /// Answer a removed lane Stop hook
    ///
    /// The lane Stop hook was removed with its host. A hook an earlier release wrote still calls
    /// this command: it prints one line on standard error saying so, nothing on standard output,
    /// exits 0 and writes nothing. The flags are accepted and ignored, and standard input is not
    /// read.
    LaneStopHook {
        /// A lane name an old hook passes; ignored.
        #[arg(long)]
        lane: Option<String>,
        /// An `OWNER/REPO` an old hook passes; ignored.
        #[arg(long)]
        repo: Option<String>,
        /// A snapshot file an old hook may pass; ignored.
        #[arg(long)]
        snapshot: Option<PathBuf>,
    },
    /// Undo the hook set one update applied
    ///
    /// Undo the hook layer one confirmed `update` applied in PROJECT (#2853), from its receipt:
    /// a host's files get their earlier bytes back only while all of them still hold what the
    /// update wrote; a host changed since is skipped and named.
    HooksRevert {
        /// The project the update ran in.
        project: PathBuf,
        /// The receipt id the update printed under `hooks_result.receipt`.
        #[arg(long)]
        receipt: String,
        /// Caller-supplied permission reference (recorded; not an authorization verifier).
        #[arg(long)]
        permission_reference: String,
    },
    /// Run one MoAI hook duty for a host
    ///
    /// Hook engine (#2391): run one MoAI hook duty for a host and print the host's native
    /// answer; reads the host's hook JSON on stdin, no network.
    HookDispatch {
        /// `claude`. A removed host (`codex`, `omp`) gets one line on standard error and exit 0.
        #[arg(long)]
        host: String,
        /// `session-check`, `tool-preflight`, `tool-observe`, `turn-validation` or
        /// `edit-diagnostics` (Claude Code only, opt-in).
        #[arg(long)]
        event: String,
    },
    /// Preview the branch and worktree of a claim
    ///
    /// Plan the branch and worktree of a claim (06-C #2007). Writes nothing.
    WorktreePlan {
        project: PathBuf,
        #[command(flatten)]
        source: RecordSource,
        /// Branch prefix (HOLD: no default; the user decides it).
        #[arg(long)]
        branch_prefix: String,
        /// Worktree path; default `<project>/.claude/worktrees/<project>-<issue>-<logical_key>`.
        /// Refused inside a Cargo build folder (#2930 R-3).
        #[arg(long)]
        path: Option<PathBuf>,
    },
    /// Create the previewed worktree of a claim
    ///
    /// Create the planned worktree with `git worktree add --lock -b` (06-C #2007); answers
    /// `decision: conflict` and creates nothing when the branch, path or task already has a
    /// worktree. It never forces; to adopt an existing worktree, run `moai claim-link`.
    WorktreeApply {
        project: PathBuf,
        #[command(flatten)]
        source: RecordSource,
        #[arg(long)]
        branch_prefix: String,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        plan_digest: String,
        /// Test seam (WT-5): the free-space floor in bytes instead of the decided 30 GiB.
        #[arg(long, hide = true, default_value_t = moai_cli::worktree::DISK_FLOOR_BYTES)]
        disk_floor_bytes: u64,
        /// Test seam (WT-5): the project-total warning line in bytes instead of 40 GiB.
        #[arg(long, hide = true, default_value_t = moai_cli::worktree::PROJECT_WARN_BYTES)]
        warn_total_bytes: u64,
    },
    /// Show the code map
    ///
    /// Code Map query (C9 #2185): read-only — the published generation's map records
    /// (file and tag nodes, `annotated_by` edges, missing coverage) of the requested paths
    /// or directory prefixes; `unavailable` when no index records can be read.
    AtlasMap { project: PathBuf },
    /// Walk the code graph from a symbol
    ///
    /// Code Graph query (C9 #2185): read-only — a bounded-hop walk over the same
    /// generation's map and graph records from the given node ids; `unavailable` when no
    /// index records can be read.
    AtlasGraph { project: PathBuf },
    /// Search paths, symbols and text
    ///
    /// Non-vector-first search (C7 #2183): read-only — exact paths first, then literal
    /// matches over the published index generation (or the tracked files), each result with
    /// a source citation; the typed-edge step is reported unavailable (#2408).
    Search { project: PathBuf },
    /// Check a write scope (--task records it)
    ///
    /// write_scope overlap of a claim against the other active claims (06-C #2007). Given
    /// `--task`, a conflict is written to that claim's record in the journal (`blocked`; an
    /// integration order is recorded as an effect), and the answer names the command that
    /// closes a blocked record again. `--read-only` computes the same verdict and writes
    /// nothing (#3048).
    ScopeCheck {
        project: PathBuf,
        #[command(flatten)]
        source: RecordSource,
        /// The task the leader orders first (task key, logical key or `#<issue>`).
        #[arg(long)]
        integration_order: Option<String>,
        /// Only look: write nothing to the journal, also with `--task`.
        #[arg(long)]
        read_only: bool,
    },
    /// Print the stored provider key for Claude Code
    ///
    /// Print the key of the project's vault entry, else the shared one, as the one thing on
    /// stdout (SPEC-20261122-glm-profile): the command Claude Code runs as `apiKeyHelper`.
    /// Raw text, not the envelope. Only to a stdout that is not a terminal; a terminal, a
    /// missing entry or a blocked entry prints nothing on stdout, one plain line on stderr
    /// and exits 1. Never the key's length or a fingerprint.
    KeyHelper {
        /// The provider whose key is printed (`glm`).
        provider: String,
    },
    /// Print a lane's cargo folders
    ///
    /// Print a lane's build environment as shell lines (#2841): `unset CARGO_TARGET_DIR`, so
    /// cargo builds in this worktree's own `target/` and nothing is made under HOME, and a
    /// prepared `CARGO_HOME` (the lane's own, else the shared one, else unset). Use it as
    /// `e=$(moai lane-env --lane NAME) && eval "$e"`. Raw text, not the envelope; a refusal
    /// prints nothing on stdout and exits 1, a usage error exits 2.
    LaneEnv {
        /// The lane name, as in the claim line (`session=`).
        #[arg(long)]
        lane: String,
        /// Absolute folder that holds the lane's cargo homes (default `/tmp`, on Windows the
        /// system temporary folder).
        #[arg(long)]
        base: Option<PathBuf>,
    },
    /// Check a pull request body's Self-Audit section
    ///
    /// Check a PR body's Self-Audit section (#2708, formerly tools/check_pr_self_audit.py):
    /// the body from --file or stdin; prints one line, `self-audit: pass (…)` (exit 0) or
    /// `self-audit: blocked missing=…` (exit 1); a usage error exits 2. Raw text, not the
    /// envelope, so the result and exit code are the ones the Python checker gave.
    PrSelfAuditCheck {
        /// Also require the `## 독립 review` section of a re-audit (#2388).
        #[arg(long)]
        reaudit: bool,
        /// Read the PR body from this file (UTF-8) instead of stdin.
        #[arg(long, value_name = "BODY.md")]
        file: Option<PathBuf>,
    },
    /// Judge a pull request against the protected check list
    ///
    /// Ported from tools/check_guard.py (SPEC-20261210-rust-check-guard): the verdict
    /// JSON on stdout is raw, not the envelope, and the exit codes are the guard's own —
    /// 0 pass, 1 fail or fail-safe, 2 usage — so the CI job's contract is the Python
    /// checker's, byte for byte. The protected list comes from the base checkout's copy;
    /// the job builds this binary from the same commit.
    CheckGuard {
        /// The base checkout's protected_checks.json
        #[arg(long, value_name = "LIST.json")]
        list: Option<PathBuf>,
        /// Changed paths, one per line (old and new names)
        #[arg(long, value_name = "FILES.txt")]
        files: Option<PathBuf>,
        /// The pull request body text
        #[arg(long, value_name = "BODY.md")]
        body: Option<PathBuf>,
        /// Markdown summary path (the check-run summary)
        #[arg(long, value_name = "SUMMARY.md")]
        summary: Option<PathBuf>,
        /// PR number, for the label
        #[arg(long, value_name = "N")]
        pr: Option<String>,
        /// owner/name, for the label
        #[arg(long, value_name = "OWNER/NAME")]
        repo: Option<String>,
        /// Label name; give --pr and --repo with it
        #[arg(long, value_name = "LABEL")]
        label: Option<String>,
    },
    /// Render the Claude Code status line
    ///
    /// Render the Claude Code status line from the session JSON on stdin (#2350). The one
    /// operation that prints raw text instead of the JSON envelope: Claude Code shows the
    /// command's stdout as is. Always exits 0.
    Statusline {
        /// Test seam (#2350 leader decision): the render budget in milliseconds instead of
        /// the Go 800 ms. Hidden; Claude Code runs `statusline` without options. The golden
        /// test passes a large value so a git call slowed by machine load still lands; `0`
        /// is an already expired budget (no git call is started).
        #[arg(long, hide = true, value_name = "MS")]
        render_budget_ms: Option<u64>,
        /// Test seam (#2756): the current time in Unix seconds for the prompt cache timer,
        /// so goldens do not depend on the wall clock. Hidden; Claude Code never passes it.
        #[arg(long, hide = true, value_name = "SECS")]
        now_unix: Option<i64>,
        /// #2588: the detached counts refresh a render starts. Hidden; asks `gh` for the
        /// open Issue and PR counts of `--board-root` and rewrites its cache.
        #[arg(long, hide = true, requires = "board_root")]
        refresh_counts: bool,
        #[arg(long, hide = true, value_name = "DIR")]
        board_root: Option<PathBuf>,
    },
    /// Record a pull request's acknowledgement
    ///
    /// Record the PR's ACK (06-C #2007, REQ-06C-11): confirm the `pr_create` intent and, once
    /// it is confirmed, move the claim record to `pr_ready`.
    PrConfirm {
        project: PathBuf,
        #[arg(long)]
        task: String,
        #[arg(long = "operation-id")]
        operation_id: String,
        /// What the remote returned, e.g. the PR number (empty allowed for uncertain).
        #[arg(long = "response-id", default_value = "")]
        response_id: String,
        /// The observed outcome, e.g. `opened`; `uncertain` marks a lost answer.
        #[arg(long = "observed-state")]
        observed_state: String,
    },
    /// Render the pull request body of a claim
    ///
    /// Render the PR body of a claim (06-C #2007): Refs, exact SHAs, receipts, op marker.
    PrBodyRender {
        project: PathBuf,
        #[command(flatten)]
        source: RecordSource,
        /// JSON array of VERIFY receipts (05-C #2003); `[]` renders not_run.
        #[arg(long)]
        receipts: PathBuf,
        #[arg(long)]
        base_sha: String,
        #[arg(long)]
        base_branch: String,
        #[arg(long)]
        default_branch: String,
        /// Accepted and warned about; closing keywords are never rendered.
        #[arg(long)]
        allow_close: bool,
        #[arg(long)]
        not_run: Vec<String>,
        #[arg(long)]
        review_link: Option<String>,
        /// Extra bullet for the remaining-gap section (repeatable).
        #[arg(long)]
        gap: Vec<String>,
        /// Which PR of this claim epoch the body is for (#2329). 1 (default) keeps the
        /// original marker; N >= 2 gives a further PR its own operation and marker.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=999))]
        pr_seq: u32,
        /// Render the release pull request body instead of a claim PR body: no claim
        /// record is read, the facts come from the arguments (SPEC-20261216-release-
        /// procedure-cleanup REQ-4).
        #[arg(long)]
        release: bool,
        /// The release branch the candidate head sits on (required with --release).
        #[arg(long)]
        release_branch: Option<String>,
        /// The audit-tier line the audit gate parses: 0, 1 or 2 (required with --release).
        #[arg(long)]
        audit_tier: Option<u8>,
        /// One check of the release run as `name=exit` (with --release, repeatable).
        #[arg(long = "check")]
        release_checks: Vec<String>,
        /// The operation marker comment, e.g.
        /// `<!-- moai-op pr_create:<id>:<task>:<epoch> -->` (required with --release).
        #[arg(long)]
        marker: Option<String>,
    },
    /// Preview syncing the project's GitHub labels
    ///
    /// Plan a project's label sync from `.github/moai/labels.yml` (#2434 decision 40): typed
    /// request `{schema_version, owner, repo}` on stdin; GET only, never deletes.
    LabelsPlan { project: PathBuf },
    /// Preview an independent audit clone
    ///
    /// Read-only plan of an independent audit clone (WT-3, #2380): the single-branch,
    /// no-checkout clone commands for an exact PR head and where the evidence is kept. Runs
    /// nothing, no network.
    AuditClonePlan {
        project: PathBuf,
        #[arg(long)]
        pr: u64,
        /// The exact head commit (40 lowercase hex).
        #[arg(long)]
        head: String,
        #[arg(long)]
        head_branch: String,
        #[arg(long)]
        base_branch: String,
        /// Default: the project's `origin` URL.
        #[arg(long)]
        repo_url: Option<String>,
        /// Folder for the clone (default `/tmp`).
        #[arg(long)]
        tmp_root: Option<PathBuf>,
    },
    /// Add rows to the user decision log
    ///
    /// Add rows (stdin) after the last row of the user-decisions log's single table (#2403).
    /// The log must equal HEAD in the worktree and index, and HEAD the given base; existing
    /// rows are never edited or removed. Preview by default; `--apply` writes. Rows go to the
    /// end of the table, so read the log by its time column, not by row order. The remote is
    /// not checked (`remote_checked: false`): fetch the tip first and pass it as `base`.
    DecisionAppend {
        project: PathBuf,
        /// Repository-relative path of the log, e.g. `docs/decisions-2026-11-08.md`.
        #[arg(long)]
        log: PathBuf,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        permission_reference: Option<String>,
    },
    /// Reserve the audit of one pull request head
    ///
    /// Reserve the independent audit of one exact PR head (rc.2 #2403 item 1): typed JSON
    /// `{schema_version, owner, repo, pr, head, lane}` on stdin. Reads the PR, its commits and
    /// comments (GET); refuses a stale head or an author lane; posts at most one
    /// `moai-audit-claim` comment, then re-reads. The lowest reservation id on the head wins
    /// (user decision #2403 c6784520362). Start the audit only when `outcome` is `reserved`.
    AuditClaim,
    /// Install or update the MoAI skill and agents
    ///
    /// Update the skill from the package installed with this binary (#2522): previews like
    /// update-plan and writes nothing unless confirmed — in a terminal it asks once; elsewhere
    /// pass the preview's digest with --confirm. HOME comes from the environment. On a
    /// terminal it shows what it checked, what changes and what to do next instead of the JSON
    /// envelope (#2894); a pipe gets the envelope unchanged.
    Update {
        /// The `plan_digest` of the preview being confirmed; applies only if it still matches.
        #[arg(long, value_name = "PLAN_DIGEST")]
        confirm: Option<String>,
        /// The preview's `cleanup.confirm_token` (#2872): archive the Go leftovers it lists.
        /// Without --confirm the rest stays a preview.
        #[arg(long, value_name = "TOKEN")]
        confirm_cleanup: Option<String>,
        /// The preview's `home.confirm_token` (#2871): move the Go generation's `~/.moai` items
        /// it lists to `~/.moai-go-retired/<UTC>/`. Without --confirm the rest stays a preview;
        /// not combinable with --confirm-cleanup.
        #[arg(long, value_name = "TOKEN")]
        confirm_home: Option<String>,
        /// The preview's `tidy.digest` (SPEC-20261128-home-tidy-update-step): run the tidy plan
        /// items named with --tidy-pick; files are archived before removal and `tidy-restore`
        /// puts an archive back. An item changed in the last 24 hours is held and cannot be
        /// picked. Without --confirm the rest stays a preview; not combinable with
        /// --confirm-cleanup or --confirm-home.
        #[arg(long, value_name = "DIGEST")]
        confirm_tidy: Option<String>,
        /// The path of one item of the preview's `tidy.items` to run. Repeatable; applied
        /// together with --confirm-tidy, never alone.
        #[arg(long, value_name = "PATH")]
        tidy_pick: Vec<String>,
        /// The preview's `switch.confirm_token`: replace the name-switch script
        /// `<state home>/path/moai` with a link to this build's `bin/moai` in its version
        /// folder, after saving the old script next to it as `moai.before-<UTC>`. Without
        /// --confirm the rest stays a preview.
        #[arg(long, value_name = "TOKEN")]
        confirm_switch: Option<String>,
        /// The preview's `git_hooks.confirm_token` (SPEC-20261121-go-path-removal): retire the
        /// Go-generation git hooks of the project and install the Rust hooks. Without --confirm
        /// the rest stays a preview.
        #[arg(long, value_name = "TOKEN")]
        confirm_git_hooks: Option<String>,
        /// The preview's `plan.hosts[].conflict_replace.confirm_token`: copy the files of that host that are
        /// in conflict into `<state home>/backups/<UTC>-<host>-conflict/` and then write the package
        /// bytes over them. Repeatable; applied together with --confirm, never alone.
        #[arg(long, value_name = "TOKEN")]
        confirm_conflict_replace: Vec<String>,
        /// The preview's `plan.hosts[].backup_then_replace.confirm_token` (card C-948): back up the
        /// whole unmanaged `moai` skill folder of that host into `<state home>/backups/<UTC>-<host>/`
        /// and then write the package over it. Repeatable; applied together with --confirm, never
        /// alone.
        #[arg(long, value_name = "TOKEN")]
        confirm_backup_replace: Vec<String>,
        /// The preview's `go_aside.confirm_token`: when the first `moai` on PATH is the Go
        /// edition, send SIGTERM once to the processes that run that file (never any other
        /// signal), wait up to 10 seconds and rename the file to `moai.v3-backup-<UTC>` in its
        /// own folder. Runs alone (not combinable with another confirming flag); a plain yes at
        /// the question never applies it.
        #[arg(long, value_name = "TOKEN")]
        confirm_go_aside: Option<String>,
        /// Put back the old name-switch script saved as `moai.before-<STAMP>` by an earlier
        /// --confirm-switch; runs alone (not combinable with a --confirm flag), nothing else changes.
        #[arg(long, value_name = "STAMP")]
        revert_switch: Option<String>,
        /// Go back to this older build over a newer installed version (blocked otherwise); the
        /// preview warns per host, and the confirm needs this flag again.
        #[arg(long)]
        allow_older: bool,
        /// Print the JSON envelope on a terminal too, instead of the screens.
        #[arg(long)]
        json: bool,
    },
    /// Install a newer binary release in the background
    ///
    /// The once-a-day check a `moai` run or a status line refresh schedules
    /// (SPEC-20261204-auto-install-update): reads the installed binary's release channel,
    /// fetches the channel's newest release metadata, downloads the release's binary asset,
    /// verifies its checksum asset, expands the bytes into the versions folder and swaps the
    /// bin link atomically. Every failure stays quiet and nothing is printed. A scheduled run
    /// passes no flag; `--base-url` is the seam a test points at a local release server.
    #[command(hide = true)]
    AutoUpdateCheck {
        /// Release source base URL override (the test seam; the default names the GitHub
        /// releases API of this repository).
        #[arg(long, hide = true, value_name = "URL")]
        base_url: Option<String>,
    },
    /// Check that this binary has its package beside it
    ///
    /// What the auto-update runs on a binary it has just written, before it switches the link
    /// (SPEC-20261207-upgrade-path-v3): the package this binary carries is laid out in its
    /// version folder when a target is missing, and the folder is read back. Exits 0 only when
    /// `skills/moai` and `agents` sit beside the binary. Prints nothing.
    #[command(hide = true)]
    PackageEnsure,
    /// Scan the staged additions for secret shapes
    ///
    /// What the managed `pre-commit` git hook runs after its whitespace check
    /// (SPEC-20261217-hook-security-cleanup): the added lines of `git diff --cached` are judged
    /// by the access-token shapes and the private-key block header of the live write guard.
    /// Observe mode: a file with a match gets one stderr line with its name and the match
    /// count, no matched byte is ever printed, stdout stays empty and the exit code is 0.
    #[command(hide = true)]
    PreCommitScan,
    /// Preview moving the Go-era .moai folder
    ///
    /// Read-only preview of the Go-generation state in PROJECT (#2561): which files the Go
    /// manifest proves tool-made and unchanged, and why every other one stays. Writes nothing.
    GoStatePlan {
        /// Project root carrying the Go `.moai/manifest.json`.
        project: PathBuf,
        /// An earlier-root entry whose name also stands in `.moai/` beside the team's kept
        /// names: move it into the backup area instead of leaving it (repeat for more). The
        /// picks are part of the plan digest.
        #[arg(long = "set-aside", value_name = "ENTRY")]
        set_aside: Vec<String>,
        /// Local settings that name `.moai/` keep the Go folder: plan to back the file up,
        /// point those names at the Go backup folder and move the folder.
        #[arg(long)]
        rewrite_local_references: bool,
    },
    /// Move a previewed Go-era .moai folder
    ///
    /// Carry out a confirmed go-state preview (#2561, #2696): the Go `.moai/` becomes
    /// `.moai-backup` (or `.moai-backup-<UTC>`), a new `.moai/` takes the earlier `.moai-cli`
    /// product state and the marker last; a Go folder that stays keeps the #2561 stage-2 file
    /// moves. Applies only when a fresh preview has the given digest; never overwrites.
    GoStateApply {
        project: PathBuf,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
        /// The `--set-aside` picks the confirmed preview was made with; other picks make the
        /// digest stale.
        #[arg(long = "set-aside", value_name = "ENTRY")]
        set_aside: Vec<String>,
        /// The confirmed preview was made with this pick, which writes the local settings.
        #[arg(long)]
        rewrite_local_references: bool,
    },
    /// Preview undoing a Go-era folder move
    ///
    /// Read-only: what reverting one go-state apply would do (#2561 stage 2).
    GoStateRevertPlan {
        project: PathBuf,
        /// The apply's backup stamp (`YYYYMMDDTHHMMSSZ`).
        #[arg(long)]
        backup: String,
    },
    /// Undo a Go-era folder move
    ///
    /// Undo one go-state apply (#2561, #2696): the new `.moai/` is set aside as
    /// `.moai.rust-<UTC>` and the Go backup becomes `.moai` again. A move made beside the kept
    /// names of an existing `.moai/` has no Go backup: its entries go back to the earlier root
    /// and that `.moai/` stays with every name it held, nothing set aside. Nothing is written when
    /// anything came back at an original path or a backup changed: that refuses the revert
    /// before anything is written. If a write stops part-way, that is recorded; run the
    /// revert again to continue.
    GoStateRevert {
        project: PathBuf,
        #[arg(long)]
        backup: String,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
    },
    /// Move the chosen Go-generation leftovers to a backup
    ///
    /// Moves the files of the chosen bundles of a previewed go-residue step into
    /// `.moai/backups/<UTC>/go-residue/<same path>` and deletes nothing: the proven bundle
    /// (`--bundle proven`, files byte-identical to the manifest) and each `--pick <path>` of a
    /// changed file. Applies only when a fresh preview has the given digest; refuses a path
    /// that is absolute, holds `..` or passes through a link, and saves a receipt before it
    /// moves the first file.
    GoResidueApply {
        project: PathBuf,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
        /// Move the byte-proven files; the only value is `proven`.
        #[arg(long, value_name = "NAME", value_parser = ["proven"])]
        bundle: Option<String>,
        /// A changed Go file to move too (repeat for more).
        #[arg(long = "pick", value_name = "PATH")]
        pick: Vec<String>,
    },
    /// Put a go-residue move back
    ///
    /// Restores the files of one go-residue apply from its receipt: a file goes back only
    /// when its original place is empty and the backup copy still has the recorded sha256;
    /// any other item is reported as a conflict and both sides stay as they are.
    GoResidueRevert {
        project: PathBuf,
        /// The apply's receipt stamp (`YYYYMMDDTHHMMSSZ`).
        #[arg(long)]
        receipt: String,
        #[arg(long)]
        permission_reference: String,
    },
    /// Preview what update writes to host copies
    ///
    /// Read-only UPDATE preview over every host projection (04-B #1999; the command name
    /// is P06 HOLD). HOME is the user home root; STAGE is the package directory to apply.
    /// This is the low-level step under `update`: to update MoAI run `update` (it previews
    /// with the installed package and asks once), and to preview a project's own files run
    /// `project-update-plan`. Use this command only when you hold both a home folder and a
    /// staged package.
    UpdatePlan {
        /// User home root whose `.moai` and host projections are inspected.
        home: PathBuf,
        /// Package directory carrying SKILL.md (staged new state).
        stage: PathBuf,
    },
    /// Apply a previewed update host by host
    ///
    /// Apply a previewed UPDATE host by host (04-B #1999; pending→committed receipts).
    /// The previewed plan travels on stdin and must match a fresh recompute.
    UpdateApply {
        home: PathBuf,
        stage: PathBuf,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
        /// Confirm one host's backup-then-replace of an unmanaged `moai` skill folder
        /// with the `confirm_token` its plan previews (#2483); repeatable.
        #[arg(long, value_name = "TOKEN")]
        confirm_backup_replace: Vec<String>,
    },
    /// Preview recovering hosts an update left pending
    ///
    /// Read-only recovery plan for UPDATE hosts left `pending` (04-C #2000; names P06 HOLD).
    RecoveryPlan {
        /// User home root whose `.moai` host receipts and projections are read.
        home: PathBuf,
    },
    /// Revert one update's changes on pending hosts
    ///
    /// Revert only this request's changes on pending hosts (04-C #2000). The previewed
    /// plan travels on stdin and must match a fresh recompute.
    RecoveryApply {
        home: PathBuf,
        #[arg(long)]
        plan_digest: String,
        #[arg(long)]
        permission_reference: String,
    },
    /// Start a Claude Code session
    ///
    /// Claude Code session launcher: `cc`. `-l` starts the coordination window and `-a` a lane,
    /// named `leader-<project name>` and `agent-<english name>` (no other session on this machine
    /// holds the name; `agent-<english name>-2` when no listed name is free), in the permission
    /// bypass with the first input `/moai leader` or `/moai agent`. Without a role flag the session is plain
    /// and `--name` names it; the role is then entered inside it with `/moai agent` or
    /// `/moai leader`.
    Cc(HostLaunch),
    /// Start a Claude Code session on z.ai GLM
    ///
    /// Claude Code on z.ai GLM: `glm` (needs ANTHROPIC_AUTH_TOKEN in the environment or a key file).
    /// `-l` starts the coordination window and `-a` a lane, named `leader-<project name>` and
    /// `agent-<english name>` (no other session on this machine holds the name;
    /// `agent-<english name>-2` when no listed name is free), in the permission
    /// bypass with the first input `/moai leader` or
    /// `/moai agent`. Without a role flag the session is plain and `--name` names it; the role
    /// is then entered inside it with `/moai agent` or `/moai leader`.
    Glm(HostLaunch),
    /// Start a Claude Code session (legacy form)
    ///
    /// Legacy Claude-only launcher kept for compatibility; prefer `cc|glm`.
    Session {
        /// leader | agent
        #[arg(long, default_value = "agent")]
        role: String,
        #[arg(long, default_value = "claude")]
        host: String,
        /// Session display name, e.g. leader or agent-3 (passed as `--name`). `-n` is the short
        /// form of `--name`; when one run spells a name with both spellings, both must spell the
        /// same one (SPEC-20261210-launcher-name-ownership REQ-2).
        #[arg(
            short = 'n',
            long = "name",
            value_name = "NAME",
            action = clap::ArgAction::Append,
            required = true
        )]
        name: Vec<String>,
        #[arg(long, default_value = "opus")]
        model: String,
        #[arg(long, default_value = "medium")]
        effort: String,
        /// Advisor model for hard reasoning (fable|opus|sonnet or full id); omit to disable.
        #[arg(long)]
        advisor: Option<String>,
        #[arg(long, default_value = "claude")]
        claude_bin: String,
        /// Print the composed command as JSON instead of starting the host.
        #[arg(long)]
        dry_run: bool,
    },
}
fn input<T: serde::de::DeserializeOwned>() -> Result<T, String> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|_| "stdin read failed")?;
    if bytes.len() > 65536 {
        return Err("input exceeds 64 KiB".into());
    }
    moai_cli::contract::typed_json(&bytes)
}
/// Upper bound on a typed plan fed back to its `*-apply` (#2349). A plan grows with the
/// files it covers (about 330 bytes per file per host), so the 64 KiB request bound cut
/// `update-apply` off near 99 files. 16 MiB matches the package walk's byte bound
/// (`update::WALK_BYTES`); the plan is never trusted for its size, since every apply checks
/// it against `--plan-digest`.
const PLAN_INPUT_LIMIT: usize = 16 * 1024 * 1024;
fn plan_input<T: serde::de::DeserializeOwned>() -> Result<T, String> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(PLAN_INPUT_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "stdin read failed")?;
    if bytes.len() > PLAN_INPUT_LIMIT {
        return Err("plan input exceeds 16 MiB".into());
    }
    moai_cli::contract::typed_json(&bytes)
}

/// The one session name the `-n`/`--name` occurrences of a launcher run name
/// (SPEC-20261210-launcher-name-ownership REQ-2): none when neither spelling came, the one name
/// when both spell the same, and a refusal naming the flag pair when they spell two. clap's
/// default `Set` action would silently keep the last value, so both spellings are collected as
/// occurrences and collapsed here.
fn collapsed_session_name(names: &[String]) -> Result<Option<String>, String> {
    match names {
        [] => Ok(None),
        [only] => Ok(Some(only.clone())),
        [first, rest @ ..] if rest.iter().all(|n| n == first) => Ok(Some(first.clone())),
        _ => Err(
            "`-n` and `--name` name two different sessions: give the same name to both, or only one"
                .into(),
        ),
    }
}

/// Builds the session request for the launcher syntax (REQ-00F-01..04): a plain host session
/// with no role (#2053), or, with `-l` or `-a`, a named session in the bypass whose first input
/// is `/moai leader` or `/moai agent` (SPEC-20261125-agent-team-session-names, reversing the
/// retirement of SPEC-20261124-launcher-retire-role-flags). A name comes from `--name`, else from
/// the role flag.
fn launch(
    host: &str,
    mut o: LaunchOpts,
    prompt: Option<String>,
) -> Result<serde_json::Value, String> {
    use moai_cli::session::{launch_settings, AdvisorSource};
    // SPEC-20261210-launcher-name-ownership REQ-2: the `-n` short form and `--name` must spell
    // one name; the refusal happens before anything else reads the name, so a disagreeing run
    // starts nothing.
    o.name = collapsed_session_name(&o.name_occurrences)?;
    // SPEC-20261213-token-saving-rules REQ-1 to REQ-3, REQ-7: a role launch carries an auto-compact
    // window; a launch without a role passes none, and an option it was given is ignored with a
    // note. The option is read (and refused when malformed) first, before a resume renames a
    // registry entry, so a refused value changes nothing.
    let named_window = o
        .autocompact
        .as_deref()
        .map(moai_cli::session::parse_window)
        .transpose()
        .map_err(|why| format!("--autocompact {why}"))?;
    // SPEC-20261210-launcher-name-ownership REQ-10: the name the caller gave themselves, read
    // before any resume handling derives or picks one — only a `--name`/`-n` spelling renames
    // a resumed conversation's registry entry; a lane-shaped resume id and the automatic pick
    // do not.
    let explicit_name = o.name.clone();
    // REQ-12: both role flags, or a PROMPT beside one, are refused before anything starts.
    if o.leader && o.agent {
        return Err("`-l` (--leader) and `-a` (--agent) cannot be used together: start one session for each".into());
    }
    // C-745: a resume continues one conversation — `--resume` and `--continue` pick it in
    // different ways, so giving both is refused before anything starts.
    if o.resume.is_some() && o.continue_conversation {
        return Err("`--resume` (-r) and `--continue` (-c) cannot be used together: each one alone names what to continue".into());
    }
    // SPEC-20270101-leader-contract REQ-1, REQ-3: a leader start or resume is refused outside the
    // primary checkout on the integration branch, before a name is claimed or a file is written.
    if o.leader {
        use moai_cli::leader_round::registration::{check_leader_place, RECOVERY};
        let here = std::env::current_dir()
            .map_err(|_| "the current directory is unreadable".to_string())?;
        check_leader_place(&here)
            .map_err(|why| format!("leader launch refused: {why}. {RECOVERY}"))?;
    }
    // The resume mode the host flag carries. A role flag beside it keeps the whole shape of a new
    // role launch (name, mode, model, effort, notes), all read from `first_input`; the host
    // command alone leaves the first input out of a resumed conversation.
    let resume = o.resume.clone().map(|id| {
        id.map_or(
            moai_cli::session::Resume::Picker,
            moai_cli::session::Resume::Id,
        )
    });
    let mut resume = resume.or(o
        .continue_conversation
        .then_some(moai_cli::session::Resume::Continue));
    let first_input = if o.leader {
        Some(moai_cli::session::FIRST_INPUT_LEADER)
    } else if o.agent {
        Some(moai_cli::session::FIRST_INPUT_AGENT)
    } else {
        None
    };
    if first_input.is_some() && resume.is_none() && prompt.is_some() {
        return Err("a PROMPT cannot be given with `-l` or `-a`: those hand the host the first input themselves, and instructions arrive as a message".into());
    }
    // A resumed lane keeps the name it had (C-745): the launcher never picks one for a
    // conversation that already has a name. A resume value that is a lane name is that name;
    // a session id takes the lane name the session registry records for it (REQ-2,
    // SPEC-20261210-lane-start-many-ended-holders) — only an id no entry names is refused,
    // with the reason. A registry that cannot be read keeps today's refusal (the safe side).
    // The picker and `--continue` still need `--name`: nothing there names the conversation.
    // SPEC-20261212-lane-resume-new-name: set when the name below came from the card ledger or
    // the session registry rather than from the caller, so a name another project owns can move
    // to a new one instead of refusing.
    let mut derived_name = false;
    if let (true, None, Some(resume)) = (o.agent, &o.name, &resume) {
        use moai_cli::session::Resume;
        let cli = if host == "glm" { "glm" } else { "cc" };
        let keeps_name = |id: &str| {
            id.strip_prefix("agent-").is_some_and(|n| !n.is_empty())
                && moai_cli::lane_registry::valid_name(id)
        };
        let refusal: Option<String> = match resume {
            Resume::Id(id) if keeps_name(id) => {
                o.name = Some(id.clone());
                None
            }
            Resume::Id(id) => {
                let here = std::env::current_dir()
                    .map_err(|_| "the current directory is unreadable".to_string())?;
                match moai_cli::lane_registry::name_of_session(&here, id) {
                    Ok(Some(name)) => {
                        o.name = Some(name);
                        derived_name = true;
                        None
                    }
                    // REQ-10 (SPEC-20261210-launcher-name-ownership): an id resume can rename
                    // the conversation's registry entry by naming a different free name; the
                    // picker and `--continue` name no conversation the launcher could look up,
                    // so for them only the recorded name works.
                    Ok(None) => Some(format!(
                        "a resumed lane keeps its own name and no registry entry names session {id}: run `moai {cli} -a -r {id} --name agent-<name>` with the name that conversation had, or another free name to rename its registry entry"
                    )),
                    Err(_) => Some(format!(
                        "a resumed lane keeps its own name and the launcher picks no new one: run `moai {cli} -a -r {id} --name agent-<name>` with the name that conversation had, or another free name to rename its registry entry"
                    )),
                }
            }
            Resume::Picker => Some(format!(
                "a resumed lane keeps its own name and the launcher picks no new one: run `moai {cli} -a -r --name agent-<name>` with the name that conversation had"
            )),
            Resume::Continue => Some(format!(
                "a resumed lane keeps its own name and the launcher picks no new one: run `moai {cli} -a -c --name agent-<name>` with the name that conversation had"
            )),
        };
        if let Some(why) = refusal {
            return Err(why);
        }
    }
    // SPEC-20261209-lane-name-resume: what a `-a` launch reads of the card ledger before it
    // plans a name. REQ-5 (D-3) first: a start in the worktree a finished card (`done`,
    // withdrawn or folded) recorded as its reservation worktree is refused, whatever name or
    // resume option the caller gave. An unreadable ledger refuses nothing: the record is the
    // refusal's proof.
    if o.agent {
        let here = std::env::current_dir()
            .map_err(|_| "the current directory is unreadable".to_string())?;
        if let Some((card, state)) = moai_cli::card::resume_pick::finished_worktree_conflict(&here)
        {
            return Err(format!(
                "cannot start a lane here: {card} ({state}) recorded this folder as its reservation worktree"
            ));
        }
        // REQ-1, REQ-3, REQ-4, REQ-6 (D-1, D-2, D-6): a `-a` launch with no `--name` and no
        // resume option resumes the one qualifying card, plans a fresh name over two or more
        // with one counted notice naming the count, the resume command and the first few
        // cards (never one line per card without a bound), and plans a fresh name when there
        // is none. A ledger or registry that cannot be read skips the pick with one stderr
        // line and plans a fresh name (REQ-2).
        if o.name.is_none() && resume.is_none() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64);
            match moai_cli::card::resume_pick::scan(&here, now) {
                Ok(moai_cli::card::resume_pick::Pick::One(candidate)) => {
                    eprintln!("{}", moai_cli::card::resume_pick::resumed_line(&candidate));
                    o.name = Some(candidate.holder_name);
                    derived_name = true;
                    resume = Some(moai_cli::session::Resume::Id(candidate.holder));
                }
                Ok(moai_cli::card::resume_pick::Pick::Many(candidates)) => {
                    // REQ-1: the ended holders do not block the launch — the fresh name below
                    // plans itself; the notice is the only thing the many adds.
                    let cli = if host == "glm" { "glm" } else { "cc" };
                    eprintln!(
                        "{}",
                        moai_cli::card::resume_pick::many_notice_lines(&candidates, cli)
                    );
                }
                Ok(moai_cli::card::resume_pick::Pick::None) => {}
                Err(why) => {
                    let line = why.lines().next().unwrap_or_default();
                    eprintln!("moai: resume pick skipped: {line}");
                }
            }
        }
    }
    // SPEC-20261127-launcher-session-names: a role flag names the session `leader-<project name>`
    // or `agent-<name>`, and the name is looked up machine-wide without making anything (REQ-5,
    // REQ-8); the claim itself is made further down, after every refusal that takes no lock. A
    // `--name` beside a role flag is looked up the same way (D-3). The name is also refused when
    // its ownership record names another project (SPEC-20261210-launcher-name-ownership REQ-6,
    // REQ-8).
    let mut alternatives: Vec<String> = Vec::new();
    let mut moved_from: Option<moai_cli::session::machine_names::Moved> = None;
    let machine_wide = first_input.is_some();
    if machine_wide {
        use moai_cli::session::machine_names::{
            plan_fixed, plan_lane, plan_resumed, without_holder_names,
        };
        let here = std::env::current_dir()
            .map_err(|_| "the current directory is unreadable".to_string())?;
        let home = moai_cli::home_workdir::home()?;
        let plan = match o.name.take() {
            // SPEC-20261212-lane-resume-new-name REQ-1: a name taken from the ledger or the
            // registry that another project owns, or another launcher holds, moves to a name
            // the lane planner picks; the caller's own `--name` and `-l` keep `plan_fixed`.
            Some(name) if derived_name && o.agent => {
                let (plan, moved) = plan_resumed(&home, &here, &name, || {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs() as i64);
                    let picked = moai_cli::session::agent_candidates(&here, now)?;
                    without_holder_names(&here, picked)
                })?;
                moved_from = moved;
                plan
            }
            Some(name) => plan_fixed(&home, &here, &name)?,
            None if o.leader => {
                plan_fixed(&home, &here, &moai_cli::session::leader_session_name(&here))?
            }
            None => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64);
                let picked = moai_cli::session::agent_candidates(&here, now)?;
                plan_lane(&home, &here, without_holder_names(&here, picked)?)?
            }
        };
        // SPEC-20261210-launcher-name-ownership REQ-10, REQ-11 (AC-5): a `-a` resume that names
        // the conversation with an explicit `--name`/`-n` different from the name its registry
        // entry records renames that entry and resumes under the new name — the card
        // reservation is the ownership, not the name (D-5), so the ledger is untouched. A new
        // name another project owns or a launcher holds refused above in `plan_fixed` without
        // renaming (REQ-11); one another entry of this clone holds, and a name the registry
        // rules refuse, refuse in the rename itself, also without renaming. Only an id resume
        // names a conversation the launcher can look up (the picker and `--continue` do not),
        // a resume no entry records has no recorded name to compare, and the dry run renames
        // nothing, like every write of a launch.
        // SPEC-20261212-lane-resume-new-name REQ-3: a name that moved to a new one renames the
        // registry entry the same way, and says so in its own one line (REQ-4) after the rename
        // succeeded, so a refused rename never claims a resume under the new name; a dry run
        // prints the line and renames nothing (REQ-6).
        if o.agent && !o.dry_run && (explicit_name.is_some() || moved_from.is_some()) {
            if let Some(moai_cli::session::Resume::Id(id)) = &resume {
                if let Ok(recorded) = moai_cli::lane_registry::launcher_trace_of_session(&here, id)
                {
                    if recorded.name != plan.name {
                        moai_cli::lane_registry::rename_session(&here, id, &plan.name)?;
                        if moved_from.is_none() {
                            eprintln!(
                                "moai: renamed {} to {} (the card reservation stays)",
                                recorded.name, plan.name
                            );
                        }
                    }
                }
            }
        }
        if let Some(moved) = &moved_from {
            eprintln!(
                "{}",
                moai_cli::session::machine_names::moved_message(moved, &plan.name)
            );
        }
        // SPEC-20261127-home-write-check D-9: a name that is going to be claimed in a refused HOME
        // refuses the launch here, before the first launch initializes the folder. A preview and
        // a name that takes no lock answer as before.
        if !o.dry_run && moai_cli::lane_registry::valid_name(&plan.name) {
            moai_cli::home_write::check(&home)
                .map_err(|refused| format!("cannot start {}: {refused}", plan.name))?;
        }
        o.name = Some(plan.name);
        alternatives = plan.alternatives;
    }
    // SPEC-20261209-lane-name-resume REQ-9, REQ-10 (D-5): a role launch names its resolved
    // configuration folder in one line before the host starts; one that cannot be resolved
    // names the reason in that line's place, and the launch goes on. A dry run prints the
    // same line (REQ-11), and the resolution writes nothing.
    if first_input.is_some() {
        match moai_cli::home_workdir::home()
            .and_then(|home| moai_cli::host_home::resolve(moai_cli::host_home::Host::Claude, &home))
        {
            Ok(dir) => eprintln!("moai: config folder {}", dir.display()),
            Err(reason) => eprintln!("moai: config folder cannot be resolved: {reason}"),
        }
    }
    // Validate user configuration even for a CLI override. Resolution precedes host
    // composition. No advisor by default (user decision 2026-11-12, #2476), also with `-a` (user
    // decision 2026-11-26): only `--advisor` or the user setting `launcher.advisor`.
    let settings = launch_settings(host, o.permissions, o.advisor.as_deref(), o.no_advisor)?;
    let advisor_note = (host == "claude"
        && settings.advisor.as_ref().map(|(_, s)| *s) == Some(AdvisorSource::UserSetting))
    .then_some("--advisor comes from the user setting launcher.advisor (~/.moai/config/launcher.yaml); --no-advisor turns it off");
    // D-7: a role flag starts in the bypass; `--permissions` keeps the host's own prompts, and the
    // user setting `launcher.role_access` only decides a launch without a role flag. The resume
    // options never enter this choice: a roleless resume (`-r`, `-c`) is a plain launch in the
    // host's own mode, since a bypass through them would be a permission escalation.
    let access = match (first_input.is_some(), o.permissions) {
        (true, false) => moai_cli::session::Access::Full,
        (true, true) => moai_cli::session::Access::Prompt,
        (false, _) => settings.access,
    };
    // SPEC-20261215-launcher-no-default-autocompact: a role launch passes a window only when the
    // user gives `--autocompact`; otherwise the host chooses.
    let window = first_input.and(named_window);
    let window_note = (first_input.is_none() && named_window.is_some())
        .then_some("--autocompact is ignored without -l or -a: a launch with no role leaves the window the host chooses");
    let mut request = SessionRequest {
        role: None,
        host: host.into(),
        name: o.name,
        model: o.model,
        effort: o.effort,
        advisor: settings.advisor.map(|(a, _)| a),
        access,
        prompt,
        first_input: first_input.map(str::to_string),
        resume,
        claude_bin: "claude".into(),
        key: o.key,
        autocompact: window,
        alias_model: o.alias_model,
    };
    // #2481 (user decisions 6810797000, 6810818827): the first launch in a folder that is not a
    // project initializes it (git init, settings, the managed block in CLAUDE.md). Options are
    // composed first, so a launch whose options are refused writes nothing.
    let init = match std::env::current_dir() {
        Ok(here) => {
            moai_cli::session::compose(&request)?;
            moai_cli::launcher_init::prepare(&here, host, o.dry_run)?
        }
        Err(_) => moai_cli::launcher_init::Prepared::default(),
    };
    if let (false, Some(note)) = (o.dry_run, &init.note) {
        eprintln!("{note}");
    }
    // The named live lock (BOARD 03 (가), SPEC-20261120-launcher-liveness REQ-4): a session
    // with a name holds `<name>.live` for as long as its host runs, so the read-only liveness
    // lookup can tell a live launcher from an exited one. Outside a git repository there is no
    // sessions folder: the launch goes on without a lock and the lookup answers unknown.
    // SPEC-20261127-launcher-session-names REQ-4: a role flag's name is claimed machine-wide first
    // (`<HOME>/.moai/session-names/<name>.live`), then in the clone; both are held with the host.
    let mut live_named = None;
    if !o.dry_run {
        if let Some(name) = request.name.clone() {
            // A name the registry rules reject takes no lock: the launch runs exactly as it
            // did before the lock existed, and the liveness lookup answers unknown for it —
            // the same answer as a session started outside a git repository (B2 of the
            // SPEC-20261120-launcher-liveness audit). The dry run of the same name stays
            // what it always was, so preview and run agree.
            if moai_cli::lane_registry::valid_name(&name) {
                let here = std::env::current_dir()
                    .map_err(|_| "session live lock: the current directory is unreadable")?;
                let home = if machine_wide {
                    Some(moai_cli::home_workdir::home()?)
                } else {
                    None
                };
                let (claimed, held) = moai_cli::session::machine_names::hold(
                    &here,
                    home.as_deref(),
                    &name,
                    &alternatives,
                    machine_wide,
                )?;
                request.name = Some(claimed);
                live_named = Some(held);
            }
        }
    }
    // #3004 P9: on a terminal the notes are not printed after the host ends, so what the user
    // must know is said once here, before it starts.
    if !o.dry_run && moai_cli::launcher_terminal::wants_human(o.json) {
        if let Ok(composed) = moai_cli::session::compose(&request) {
            for line in moai_cli::launcher_terminal::startup_lines(&composed) {
                eprintln!("{line}");
            }
        }
    }
    let launched = session_launch(&request, o.dry_run);
    // The host has exited (or never started): the name is free again.
    drop(live_named);
    let mut v = launched?;
    if let Some(notes) = v["notes"].as_array_mut() {
        notes.extend(advisor_note.map(Into::into));
        notes.extend(window_note.map(Into::into));
        notes.extend(init.note.map(Into::into));
    }
    Ok(v)
}

/// Operation name of an internal command (01-C #1990); `None` for the launchers, which are
/// developer tools outside the envelope contract. Exhaustive on purpose (#2254, REQ-D8-01):
/// a `Command` variant without an arm here does not compile, where the old word table only
/// panicked at run time. Put a new arm at its alphabetical place, not at the end.
fn operation(command: &Command) -> Option<&'static str> {
    use Command::*;
    Some(match command {
        // Not envelope operations: the launchers, the smoke harness, and the raw-text
        // statusline (#2350).
        Cc(_)
        | Glm(_)
        | Session { .. }
        | Statusline { .. }
        | KeyHelper { .. }
        | LaneEnv { .. }
        | Smoke { .. }
        | PrSelfAuditCheck { .. } => return None,
        Op(op) => op.operation(),
        ApplyRecover { .. } => "apply.recover",
        AuditClaim => "audit.claim",
        AuditClonePlan { .. } => "audit.clone.plan",
        CheckGuard { .. } => "check.guard",
        ClaimAcquire { .. } => "claim.acquire",
        ClaimHandoff { .. } => "claim.handoff",
        ClaimLink { .. } => "claim.link",
        ClaimRelease { .. } => "claim.release",
        ClaimShow { .. } => "claim.show",
        ClaimVerify { .. } => "claim.verify",
        ClaudeSettingsApply { .. } => "claude.settings_apply",
        ClaudeSettingsPlan { .. } => "claude.settings_plan",
        DecisionAppend { .. } => "decision.append",
        EffectConfirm { .. } => "effect.confirm",
        EffectIntend { .. } => "effect.intend",
        EffectsReconcile { .. } => "effects.reconcile",
        FlowWipCheck { .. } => "flow.wip_check",
        HookDispatch { .. } => "hook.dispatch",
        HooksApply { .. } => "hooks.apply",
        HooksPlan { .. } => "hooks.plan",
        HooksRevert { .. } => "hooks.revert",
        IndexBuild { .. } => "index.build",
        LabelsPlan { .. } => "labels.plan",
        LaneHandoffCheck { .. } => "lane_handoff.check",
        LaneStatus { .. } => "lane.status",
        LaneStopHook { .. } => "lane.stop_hook",
        LayoutApply { .. } => "layout.apply",
        LayoutPlan { .. } => "layout.plan",
        LeaderTick { .. } => "leader.tick",
        DispatchRecord { .. } => "dispatch.record",
        DispatchAck { .. } => "dispatch.ack",
        DispatchStart { .. } => "dispatch.start",
        DispatchCheck => "dispatch.check",
        MessageAck { .. } => "message.ack",
        MessageReconcile { .. } => "message.reconcile",
        MessageRecord { .. } => "message.record",
        MigrateApply { .. } => "migrate.apply",
        MigratePlan { .. } => "migrate.plan",
        MigrateRecover { .. } => "migrate.recover",
        MigrateRecoveryPlan { .. } => "migrate.recovery_plan",
        PrBodyRender { .. } => "pr.body.render",
        PrConfirm { .. } => "pr.confirm",
        HeavySlotAcquire { .. } => "heavy_slot.acquire",
        HeavySlotStatus { .. } => "heavy_slot.status",
        QueueFree { .. } => "queue.free",
        QueueQuery { .. } => "queue.query",
        RecoveryApply { .. } => "recovery.apply",
        RecoveryPlan { .. } => "recovery.plan",
        ScopeCheck { .. } => "scope.check",
        Search { .. } => "search.query",
        AtlasMap { .. } => "atlas.map",
        AtlasGraph { .. } => "atlas.graph",
        Update { .. } => "update.run",
        AutoUpdateCheck { .. } => "auto_update.check",
        PackageEnsure => "package.ensure",
        PreCommitScan => "pre_commit.scan",
        UpdateApply { .. } => "update.apply",
        GoStatePlan { .. } => "go_state.plan",
        GoStateApply { .. } => "go_state.apply",
        GoStateRevertPlan { .. } => "go_state.revert_plan",
        GoStateRevert { .. } => "go_state.revert",
        GoResidueApply { .. } => "go_residue.apply",
        GoResidueRevert { .. } => "go_residue.revert",
        UpdatePlan { .. } => "update.plan",
        WorktreeApply { .. } => "worktree.apply",
        WorktreePlan { .. } => "worktree.plan",
    })
}

/// Operation of a subcommand word when the command line did not parse (`usage_error`): the
/// word's subcommand is parsed once with each required argument filled in, so the name
/// still comes from `operation` alone. A word that names no internal operation is `None`.
fn operation_of(word: &str) -> Option<&'static str> {
    let cli = Cli::command();
    let sub = cli.get_subcommands().find(|s| s.get_name() == word)?;
    let mut argv = vec!["moai-cli".to_string(), word.to_string()];
    push_required(&mut argv, sub);
    // A word with actions (`card list`): one operation, so any one action names it.
    if let Some(action) = sub.get_subcommands().find(|s| s.get_name() != "help") {
        argv.push(action.get_name().to_string());
        push_required(&mut argv, action);
    }
    operation(Cli::try_parse_from(argv).ok()?.command.as_ref()?)
}

/// Appends a value for each required argument of `command`, in the order clap lists them.
fn push_required(argv: &mut Vec<String>, command: &clap::Command) {
    for arg in command.get_arguments().filter(|a| a.is_required_set()) {
        let value = arg
            .get_possible_values()
            .first()
            .map_or_else(|| "1".to_string(), |v| v.get_name().to_string());
        if let Some(long) = arg.get_long() {
            argv.push(format!("--{long}"));
        }
        argv.push(value);
    }
}

/// #3004 P9: whether the launcher prints plain text instead of the JSON envelope (stdout is a
/// terminal and `--json` was not given). The legacy `session` command keeps the envelope.
fn launcher_is_human(cli: &Cli) -> bool {
    let json = match &cli.command {
        None => cli.launch.json,
        Some(Command::Cc(h) | Command::Glm(h)) => h.launch.json,
        Some(_) => return false,
    };
    moai_cli::launcher_terminal::wants_human(json)
}

/// Launcher paths (`cc|glm`, `session`): plain JSON or a plain error line.
fn run_launcher(cli: Cli) -> Result<serde_json::Value, String> {
    let Some(command) = cli.command else {
        // Bare no-argument run: the banner rides stdout for humans only
        // (Issue #2363); the usage error contract below is unchanged.
        moai_cli::banner::maybe_print_banner();
        return Err("usage: moai cc|glm | moai <command>; see --help".into());
    };
    match command {
        Command::Cc(h) => launch("claude", h.launch, h.prompt),
        Command::Glm(h) => launch("glm", h.launch, h.prompt),
        Command::Session {
            role,
            host,
            name,
            model,
            effort,
            advisor,
            claude_bin,
            dry_run,
        } => {
            // Legacy behaviour (REQ-00F-06): Claude only, no permission skip.
            if host != "claude" {
                return Err(format!(
                    "host {host} is not available on `session`; use `moai cc|glm`"
                ));
            }
            // SPEC-20261210-launcher-name-ownership REQ-2: `-n` is the short form here too, and
            // the two spellings of one run must spell one name. The field is required, so the
            // collapse always names one.
            let name = collapsed_session_name(&name)?.expect("`session` requires `--name`");
            session_launch(
                &SessionRequest {
                    role: Some(role),
                    host,
                    name: Some(name),
                    model: Some(model),
                    effort: Some(effort),
                    advisor,
                    access: moai_cli::session::Access::Prompt,
                    prompt: None,
                    first_input: None,
                    resume: None,
                    claude_bin,
                    key: None,
                    autocompact: None,
                    alias_model: false,
                },
                dry_run,
            )
        }
        _ => unreachable!("internal operations run through run_internal"),
    }
}

/// Internal operations; `main` wraps the result in the envelope.
/// Journal-writing operations and message operations return typed errors directly;
/// the remaining operations keep the classified `String` fallback.
/// Commands that may run longer than two seconds and print static progress lines on a stderr
/// terminal (#2806, design #2799 D2 §5). The `wait`, `gate-loop`, `gate-check` and
/// `labels-check` operations install the same sink in their own files. `update` runs one too
/// (SPEC-20261204-update-progress-tidy REQ-1): a preview takes about half a minute and said
/// nothing until it ended.
fn shows_progress(command: &Command) -> bool {
    matches!(
        command,
        Command::IndexBuild { .. }
            | Command::LabelsPlan { .. }
            | Command::QueueFree { .. }
            | Command::LeaderTick { .. }
            | Command::LaneStatus { .. }
            | Command::FlowWipCheck { .. }
            | Command::DispatchCheck
            | Command::Update { .. }
    )
}

fn run_internal(
    command: Command,
) -> std::result::Result<serde_json::Value, moai_cli::contract::OpError> {
    if shows_progress(&command) {
        moai_cli::progress::install_stderr();
    }
    match command {
        Command::ClaimAcquire { project } => moai_cli::claim::acquire_cli(
            &project,
            input::<moai_cli::claim::ClaimRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::QueueFree { project: _ } => moai_cli::queue::free_cli(
            input::<moai_cli::queue::FreeRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::DispatchRecord {
            project,
            permission_reference,
        } => moai_cli::dispatch::record_cli(
            &project,
            input::<moai_cli::dispatch::RecordRequest>()?,
            &permission_reference,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::DispatchAck {
            project,
            permission_reference,
        } => moai_cli::dispatch::ack_cli(
            &project,
            input::<moai_cli::dispatch::AckRequest>()?,
            &permission_reference,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::DispatchStart {
            project,
            permission_reference,
        } => moai_cli::dispatch::start_cli(
            &project,
            input::<moai_cli::dispatch::StartRequest>()?,
            &permission_reference,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::DispatchCheck => moai_cli::dispatch::check_cli(
            input::<moai_cli::dispatch::CheckRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::MessageRecord {
            project,
            permission_reference,
        } => moai_cli::message::record_cli(
            &project,
            input::<moai_cli::message::RecordRequest>()?,
            &permission_reference,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::MessageAck {
            project,
            permission_reference,
        } => moai_cli::message::ack_cli(
            &project,
            input::<moai_cli::message::AckRequest>()?,
            &permission_reference,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::MessageReconcile { project } => moai_cli::message::reconcile_cli(
            &project,
            input::<moai_cli::message::ReconcileRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::QueueQuery { project } => Ok(moai_cli::queue_query::query_cli(
            &project,
            input::<moai_cli::queue_query::QueueQueryRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        )?),
        Command::ClaimRelease {
            project,
            task,
            epoch,
            reason,
        } => moai_cli::claim::release_cli(
            &project,
            &task,
            epoch,
            reason.as_deref().unwrap_or("unspecified"),
            &moai_cli::forge::policy::SystemClock,
        ),
        // Typed errors: a held journal lock is the `unavailable` answer (#2345, #3030).
        Command::ClaimLink {
            project,
            issue,
            comment,
            lane,
            repo,
            worktree,
        } => moai_cli::claim_link::link_cli(
            &moai_cli::claim_link::LinkRequest {
                project: &project,
                issue,
                comment,
                lane: &lane,
                repo: repo.as_deref(),
                worktree: worktree.as_deref(),
            },
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::ClaimHandoff {
            project,
            task,
            from_epoch,
            reason,
            force_explicit,
            host_id,
        } => moai_cli::handoff::claim_handoff_cli(
            &project,
            &task,
            from_epoch,
            &reason,
            force_explicit,
            host_id.as_deref(),
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::EffectIntend {
            project,
            task,
            epoch,
            operation,
            project_id,
            local_id,
            attempt,
            kind,
        } => moai_cli::handoff::effect_intend_cli(
            &project,
            &task,
            epoch,
            &operation,
            &project_id,
            &local_id,
            attempt,
            &kind,
            input::<serde_json::Value>()?.to_string().as_bytes(),
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::EffectConfirm {
            project,
            task,
            operation_id,
            response_id,
            observed_state,
        } => moai_cli::handoff::effect_confirm_cli(
            &project,
            &task,
            &operation_id,
            &response_id,
            &observed_state,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::EffectsReconcile {
            project,
            task,
            remote_probe,
        } => moai_cli::handoff::effects_reconcile_cli(
            &project,
            &task,
            remote_probe.as_deref(),
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::LayoutApply {
            project,
            plan_digest,
            permission_reference,
        } => moai_cli::layout::apply_cli(&project, &plan_digest, &permission_reference),
        Command::WorktreeApply {
            project,
            source,
            branch_prefix,
            path,
            plan_digest,
            disk_floor_bytes,
            warn_total_bytes,
        } => moai_cli::worktree::apply_and_record(
            &project,
            &source.load(&project)?,
            source.task.is_some(),
            &branch_prefix,
            path.as_deref(),
            moai_cli::home_workdir::home().ok().as_deref(),
            &plan_digest,
            moai_cli::worktree::Capacity {
                floor_bytes: disk_floor_bytes,
                warn_bytes: warn_total_bytes,
            },
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::AtlasMap { project } => serde_json::to_value(moai_cli::atlas_query::atlas_map(
            &project,
            &input::<moai_cli::atlas_query::MapRequest>()?,
        )?)
        .map_err(|_| "encode failed".into()),
        Command::AtlasGraph { project } => {
            serde_json::to_value(moai_cli::atlas_query::atlas_graph(
                &project,
                &input::<moai_cli::atlas_query::GraphRequest>()?,
            )?)
            .map_err(|_| "encode failed".into())
        }
        Command::Search { project } => serde_json::to_value(moai_cli::search::search(
            &project,
            &input::<moai_cli::search::SearchRequest>()?,
        )?)
        .map_err(|_| "encode failed".into()),
        Command::ScopeCheck {
            project,
            source,
            integration_order,
            read_only,
        } => {
            let mine = source.load(&project)?;
            let others = moai_cli::worktree::active_records(&project)?;
            // #2404: the PR state of overlapping handed-off claims, read before the journal
            // lock; with no overlap with a `pr_ready` record the forge is not set up at all.
            let clock = moai_cli::forge::policy::SystemClock;
            let handed_off = if moai_cli::scope::needs_pr_status(&mine, &others) {
                let transport = moai_cli::forge::transport::GhTransport::from_env()?;
                let client = moai_cli::forge::Client::new(
                    &transport,
                    &clock,
                    Default::default(),
                    Default::default(),
                );
                moai_cli::scope::handed_off_status(&mine, &others, &client)
            } else {
                Default::default()
            };
            moai_cli::scope::check_and_record(
                &project,
                &mine,
                source.task.is_some(),
                read_only,
                &others,
                integration_order.as_deref(),
                &handed_off,
                &clock,
            )
        }
        Command::PrConfirm {
            project,
            task,
            operation_id,
            response_id,
            observed_state,
        } => moai_cli::pr_link::confirm_and_record(
            &project,
            &task,
            &operation_id,
            &response_id,
            &observed_state,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::PrBodyRender {
            project,
            source,
            receipts,
            base_sha,
            base_branch,
            default_branch,
            allow_close,
            not_run,
            review_link,
            gap,
            pr_seq,
            release,
            release_branch,
            audit_tier,
            release_checks,
            marker,
        } => {
            if release {
                let _ = (&source, &receipts, &default_branch, &allow_close, &gap);
                let _ = pr_seq;
                let Some(branch) = release_branch.as_deref() else {
                    return Err("--release needs --release-branch".into());
                };
                let Some(tier) = audit_tier else {
                    return Err("--release needs --audit-tier".into());
                };
                let Some(marker) = marker.as_deref() else {
                    return Err("--release needs --marker".into());
                };
                let mut checks = Vec::new();
                for line in &release_checks {
                    let (name, exit) = line
                        .split_once('=')
                        .ok_or_else(|| format!("--check `{line}` must be `name=exit`"))?;
                    checks.push((name.to_string(), exit.to_string()));
                }
                let head = moai_cli::worktree::head(&project)?;
                return Ok(moai_cli::pr_link::render_release(
                    &moai_cli::pr_link::ReleaseRenderInput {
                        base_branch: &base_branch,
                        base_sha: &base_sha,
                        candidate_sha: &head,
                        release_branch: branch,
                        audit_tier: tier,
                        checks: &checks,
                        not_run: &not_run,
                        review_link: review_link.as_deref(),
                        marker,
                    },
                )?);
            }
            let rec = source.load(&project)?;
            let bytes = std::fs::read(&receipts).map_err(|_| "receipts file not found")?;
            let receipts: Vec<moai_cli::run::Receipt> =
                serde_json::from_slice(&bytes).map_err(|_| "invalid receipts file")?;
            let head = moai_cli::worktree::head(&project)?;
            let changes = if moai_cli::worktree::is_sha(&base_sha) {
                moai_cli::worktree::changes(&project, &base_sha)?
            } else {
                Vec::new()
            };
            moai_cli::pr_link::render_and_record(
                &project,
                &rec,
                source.task.is_some(),
                &receipts,
                &moai_cli::pr_link::RenderInput {
                    base_branch: &base_branch,
                    default_branch: &default_branch,
                    base_sha: &base_sha,
                    candidate_sha: &head,
                    allow_close,
                    not_run: &not_run,
                    review_link: review_link.as_deref(),
                    changes: &changes,
                    gaps: &gap,
                    pr_seq,
                },
                &moai_cli::forge::policy::SystemClock,
            )
        }
        other => run_internal_classified(other).map_err(moai_cli::contract::OpError::from),
    }
}

fn run_internal_classified(command: Command) -> Result<serde_json::Value, String> {
    match command {
        Command::Op(op) => op.run(),
        Command::ApplyRecover {
            project,
            receipt,
            permission_reference,
            confirm_home,
        } => moai_cli::apply::recover_confirmed(
            &project,
            &receipt,
            &permission_reference,
            confirm_home.as_deref(),
        ),
        Command::IndexBuild { project } => serde_json::to_value(moai_cli::index::index_build(
            &project,
            &input::<moai_cli::index::IndexBuildRequest>()?,
        )?)
        .map_err(|_| "encode failed".into()),
        Command::LaneHandoffCheck { project } => {
            let mut request = input::<moai_cli::lane_handoff::LaneHandoffRequest>()?;
            // The CLI positional project wins over any stdin value (consistency
            // with every other project-taking op).
            request.project = project.clone();

            let report = moai_cli::lane_handoff::handoff_check(&request)?;
            if report["status"] == serde_json::json!("failed") {
                eprintln!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_default()
                );
                return Err(moai_cli::lane_handoff::blocked_message(&report)
                    .unwrap_or_else(|| "lane handoff blocked".into()));
            }
            Ok(report)
        }
        Command::LaneStatus { project } => moai_cli::lane_status::status_cli(
            &project,
            input::<moai_cli::lane_status::LaneStatusRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::LeaderTick { project } => moai_cli::leader::tick_cli(
            &project,
            input::<moai_cli::leader::TickRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::ClaimVerify {
            project,
            hook,
            issue,
            comment,
            lane,
            repo,
            allowed_author,
        } => {
            let clock = moai_cli::forge::policy::SystemClock;
            if hook {
                // Host hook stdin can carry large tool input; read a bounded prefix.
                let mut bytes = Vec::new();
                let _ = io::stdin().take(4 * 1024 * 1024).read_to_end(&mut bytes);
                // #2348: a command the guard does not check never reaches the transport
                // setup, so a bad `MOAI_FORGE_GH_BIN` cannot turn every Bash call into a
                // refusal. `hook_cli` repeats this check and stays the single decision.
                let input: serde_json::Value =
                    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
                let command = input["tool_input"]["command"].as_str().unwrap_or("");
                if input["tool_name"] != "Bash"
                    || !moai_cli::claim_verify::is_commit_or_push(command)
                {
                    return Ok(serde_json::json!({
                        "allowed": true, "reason": "not a git commit or push"
                    }));
                }
                let transport = moai_cli::forge::transport::GhTransport::from_env()?;
                moai_cli::claim_verify::hook_cli(&project, &bytes, &transport, &clock)
            } else {
                let transport = moai_cli::forge::transport::GhTransport::from_env()?;
                // #2838: with `--issue` the request comes from flags and stdin is not read;
                // clap's `requires` makes `--comment` and `--lane` present with it.
                let request = match (issue, comment, lane) {
                    (Some(issue), Some(comment), Some(lane)) => {
                        moai_cli::claim_verify::request_from_flags(
                            &project,
                            issue,
                            comment,
                            &lane,
                            repo.as_deref(),
                            &allowed_author,
                        )?
                    }
                    _ => input::<moai_cli::claim_verify::VerifyRequest>()?,
                };
                let mut verdict = moai_cli::claim_verify::verify_cli(&request, &transport, &clock)?;
                // #3030: a record that points at another folder gets the command that links
                // this one; the key is absent when there is nothing to say (the hook above
                // never adds it).
                if let Some(hint) = moai_cli::claim_link::mismatch_hint(&project, &request) {
                    verdict["worktree_link"] = hint;
                }
                Ok(verdict)
            }
        }
        Command::ClaimShow { project, task } => moai_cli::claim::show_cli(&project, &task),
        Command::MigratePlan { home } => {
            let request = input::<moai_cli::migrate::PlanRequest>()?;
            moai_cli::migrate::plan_cli(&home, &request)
        }
        Command::MigrateApply {
            home,
            plan_digest,
            permission_reference,
        } => {
            let plan = plan_input::<moai_cli::migrate::Plan>()?;
            moai_cli::migrate::apply_cli(&home, &plan, &plan_digest, &permission_reference)
        }
        Command::MigrateRecoveryPlan { home, backup } => {
            moai_cli::migrate::recovery_plan_cli(&home, &backup)
        }
        Command::MigrateRecover {
            home,
            backup,
            plan_digest,
            permission_reference,
        } => {
            let plan = plan_input::<moai_cli::migrate::RecoveryPlan>()?;
            moai_cli::migrate::recover_cli(
                &home,
                &backup,
                &plan,
                &plan_digest,
                &permission_reference,
            )
        }
        Command::LayoutPlan { project } => moai_cli::layout::plan_cli(&project),
        Command::FlowWipCheck {
            owner,
            repo,
            lane,
            lane_cap,
            total_cap,
        } => {
            let transport = moai_cli::forge::transport::GhTransport::from_env()?;
            let clock = moai_cli::forge::policy::SystemClock;
            let client = moai_cli::forge::Client::new(
                &transport,
                &clock,
                Default::default(),
                Default::default(),
            );
            moai_cli::flow::wip_check_json(&client, &owner, &repo, &lane, lane_cap, total_cap)
        }
        Command::HooksPlan { project, host } => {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let mut out = moai_cli::hooks::plan(&project, &host, home.as_deref())?;
            merge_binary_state(&mut out, &project, home.as_deref());
            // Outside the plan digest: the #2391 hook state from local evidence, read only.
            let path_env = std::env::var("PATH").unwrap_or_default();
            // The `moai` state was probed once above; the status block repeats it.
            let moai = out.get("hook_binary").cloned();
            out["hook_status"] = moai_cli::hooks::status_with(
                &project,
                &host,
                home.as_deref(),
                &path_env,
                moai.as_ref(),
            )?;
            // What the apply gate would say about the `moai` just probed.
            let state = moai
                .as_ref()
                .and_then(|m| m["state"].as_str())
                .unwrap_or("wrong_generation")
                .to_string();
            moai_cli::hook_legacy::annotate(&mut out, &state);
            Ok(out)
        }
        Command::HooksRevert {
            project,
            receipt,
            permission_reference,
        } => moai_cli::update_hooks::revert(&project, &receipt, &permission_reference),
        Command::HooksApply {
            project,
            host,
            plan_digest,
            permission_reference,
        } => {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let path_env = std::env::var("PATH").unwrap_or_default();
            let mut out = moai_cli::update_hooks::apply_direct(
                &project,
                &host,
                home.as_deref(),
                &plan_digest,
                &permission_reference,
                &path_env,
            )?;
            merge_binary_state(&mut out, &project, home.as_deref());
            Ok(out)
        }
        // Printed by `hook_dispatch_main`, which `main` calls before any internal dispatch.
        Command::HookDispatch { .. } => {
            Err("hook-dispatch is answered before internal dispatch".into())
        }
        // Printed by `lane_stop_hook_main`, which `main` calls before any internal dispatch.
        Command::LaneStopHook { .. } => {
            Err("lane-stop-hook is answered before internal dispatch".into())
        }
        // Answered in `main` before internal dispatch (no envelope, the command's exit code).
        Command::HeavySlotAcquire { .. } => {
            Err("heavy-slot-acquire is answered before internal dispatch".into())
        }
        // Answered in `main` before internal dispatch (no envelope, the harness's exit code).
        Command::Smoke { .. } => Err("smoke is answered before internal dispatch".into()),
        Command::HeavySlotStatus { dir } => {
            let dir = match dir {
                Some(d) => d,
                None => moai_cli::heavy_slot::default_dir()?,
            };
            moai_cli::heavy_slot::status(&dir)
        }
        Command::ClaudeSettingsPlan {
            project,
            scope,
            keep_owned,
        } => {
            let scope = moai_cli::claude::SettingsScope::parse(&scope)?;
            let desired = settings_request(&project, &input()?, scope, keep_owned)?;
            // #3004 P4-3: the status line preview and its gate read HOME and PATH, like hooks-plan.
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let path_env = std::env::var("PATH").unwrap_or_default();
            moai_cli::status_line::plan_in(&project, &desired, scope, home.as_deref(), &path_env)
        }
        Command::ClaudeSettingsApply {
            project,
            plan_digest,
            permission_reference,
            scope,
            confirm_replace,
            keep_owned,
        } => {
            let scope = moai_cli::claude::SettingsScope::parse(&scope)?;
            let desired = settings_request(&project, &input()?, scope, keep_owned)?;
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let path_env = std::env::var("PATH").unwrap_or_default();
            moai_cli::status_line::apply_in(
                &project,
                &desired,
                &plan_digest,
                &permission_reference,
                scope,
                confirm_replace.as_deref(),
                home.as_deref(),
                &path_env,
            )
        }
        Command::WorktreePlan {
            project,
            source,
            branch_prefix,
            path,
        } => moai_cli::worktree::plan(
            &project,
            &source.load(&project)?,
            &branch_prefix,
            path.as_deref(),
            moai_cli::home_workdir::home().ok().as_deref(),
        ),
        Command::AuditClonePlan {
            project,
            pr,
            head,
            head_branch,
            base_branch,
            repo_url,
            tmp_root,
        } => {
            // Read once: the HOME this command uses is the process HOME (REQ-36).
            let home = std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(PathBuf::from);
            moai_cli::audit_clone::plan_from(
                &project,
                &moai_cli::audit_clone::Request {
                    pr,
                    head: &head,
                    head_branch: &head_branch,
                    base_branch: &base_branch,
                    repo_url: repo_url.as_deref(),
                    tmp_root: &tmp_root.unwrap_or_else(|| PathBuf::from("/tmp")),
                },
                home.as_deref(),
                home.as_deref(),
            )
        }
        Command::Update {
            confirm,
            confirm_cleanup,
            confirm_home,
            confirm_tidy,
            tidy_pick,
            confirm_switch,
            confirm_git_hooks,
            confirm_conflict_replace,
            confirm_backup_replace,
            confirm_go_aside,
            revert_switch,
            allow_older,
            json: _,
        } => {
            use moai_cli::update_tux::{self as tux, Asked};
            let home = std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(PathBuf::from)
                .ok_or("home directory missing; update requires HOME")?;
            // The shared confirm prompt (#2806): same terminal rule and question as before. With
            // screens on (#2894) the question shows the check and change lists instead of the
            // summary text, and what was answered is kept for the end screen.
            let go_aside_others = confirm.is_some()
                || confirm_cleanup.is_some()
                || confirm_home.is_some()
                || confirm_tidy.is_some()
                || !tidy_pick.is_empty()
                || confirm_switch.is_some()
                || confirm_git_hooks.is_some()
                || !confirm_conflict_replace.is_empty()
                || !confirm_backup_replace.is_empty()
                || revert_switch.is_some();
            let result = if let Some(token) = confirm_go_aside.as_deref() {
                // Runs alone: it stops a process, which no screen question may confirm.
                moai_cli::update::update_command_go_aside(token, go_aside_others)
            } else {
                moai_cli::update::update_command_full(
                    &home,
                    confirm.as_deref(),
                    confirm_cleanup.as_deref(),
                    confirm_home.as_deref(),
                    confirm_switch.as_deref(),
                    confirm_git_hooks.as_deref(),
                    &confirm_conflict_replace,
                    &confirm_backup_replace,
                    confirm_tidy.as_deref(),
                    &tidy_pick,
                    revert_switch.as_deref(),
                    allow_older,
                    Some(&home),
                    |summary, preview| {
                        use moai_cli::ui_text::Msg;
                        if !tux::human() {
                            return moai_cli::progress::ask_terminal(
                                |p| format!("{}\n{summary}", p.text(Msg::UpdatePreview)),
                                Msg::ApplyUpdate,
                            );
                        }
                        let asked = tux::can_ask();
                        // The question screen paints itself (its result text is made visible
                        // inside), so it is written as it is (PR #2908 review 4572504804).
                        let yes = moai_cli::progress::ask_terminal_screen(
                            |p| {
                                let mut view = tux::view_for(moai_cli::ui::Stream::Stderr);
                                view.painter = *p;
                                tux::question(preview, &view)
                            },
                            Msg::ApplyUpdate,
                        )?;
                        tux::set_asked(match (asked, yes) {
                            (false, _) => Asked::NotAsked,
                            (true, true) => Asked::Yes,
                            (true, false) => Asked::No,
                        });
                        Ok(yes)
                    },
                )
            };
            match result {
                // Confirmed on the screen, but the plan or the package moved before the write
                // (the combined digest check, or the package re-read): refused, nothing written,
                // and the person sees the new preview (#2894 U-4). The envelope path keeps its
                // error.
                Err(e)
                    if tux::human()
                        && tux::asked() == Asked::Yes
                        && (e.contains("stale or altered plan") || e.contains("preview again")) =>
                {
                    tux::set_asked(Asked::Stale);
                    moai_cli::update::update_command(
                        &home,
                        None,
                        None,
                        None,
                        allow_older,
                        Some(&home),
                        |_, _| Ok(false),
                    )
                }
                other => other,
            }
        }
        Command::GoStatePlan {
            project,
            set_aside,
            rewrite_local_references,
        } => serde_json::to_value(moai_cli::go_state::plan_picked(
            &project,
            &set_aside,
            rewrite_local_references,
        )?)
        .map_err(|_| "encode failed".into()),
        Command::GoStateApply {
            project,
            plan_digest,
            permission_reference,
            set_aside,
            rewrite_local_references,
        } => serde_json::to_value(moai_cli::go_state::apply_picked(
            &project,
            &plan_digest,
            &permission_reference,
            &set_aside,
            rewrite_local_references,
        )?)
        .map_err(|_| "encode failed".into()),
        Command::GoStateRevertPlan { project, backup } => {
            serde_json::to_value(moai_cli::go_state::revert_plan(&project, &backup)?)
                .map_err(|_| "encode failed".into())
        }
        Command::GoStateRevert {
            project,
            backup,
            plan_digest,
            permission_reference,
        } => serde_json::to_value(moai_cli::go_state::revert(
            &project,
            &backup,
            &plan_digest,
            &permission_reference,
        )?)
        .map_err(|_| "encode failed".into()),
        Command::GoResidueApply {
            project,
            plan_digest,
            permission_reference,
            bundle,
            pick,
        } => moai_cli::go_residue_apply::apply(
            &project,
            &plan_digest,
            &permission_reference,
            bundle.as_deref() == Some("proven"),
            &pick,
        ),
        Command::GoResidueRevert {
            project,
            receipt,
            permission_reference,
        } => moai_cli::go_residue_apply::revert(&project, &receipt, &permission_reference),
        Command::UpdatePlan { home, stage } => {
            let staged = moai_cli::update::stage_package(&stage)?;
            serde_json::to_value(moai_cli::update::plan_update(&home, &staged)?)
                .map_err(|_| "encode failed".into())
        }
        Command::UpdateApply {
            home,
            stage,
            plan_digest,
            permission_reference,
            confirm_backup_replace,
        } => {
            let staged = moai_cli::update::stage_package(&stage)?;
            let plan = plan_input::<moai_cli::update::UpdatePlan>()?;
            moai_cli::update::apply_update(
                &home,
                &staged,
                &plan,
                &plan_digest,
                &permission_reference,
                &confirm_backup_replace,
            )
        }
        Command::RecoveryPlan { home } => {
            serde_json::to_value(moai_cli::recovery::recovery_plan(&home)?)
                .map_err(|_| "encode failed".into())
        }
        Command::RecoveryApply {
            home,
            plan_digest,
            permission_reference,
        } => {
            let plan = plan_input::<moai_cli::recovery::RecoveryPlan>()?;
            moai_cli::recovery::recovery_apply(&home, &plan, &plan_digest, &permission_reference)
        }
        Command::LabelsPlan { project } => moai_cli::forge::labels::labels_plan_cli(
            &project,
            input::<moai_cli::forge::labels::LabelsRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        Command::DecisionAppend {
            project,
            log,
            apply,
            permission_reference,
        } => moai_cli::decision_log::append(
            &project,
            &log,
            &input()?,
            apply,
            permission_reference.as_deref(),
        ),
        Command::AuditClaim => moai_cli::audit_claim::reserve_cli(
            input::<moai_cli::audit_claim::AuditClaimRequest>()?,
            &moai_cli::forge::transport::GhTransport::from_env()?,
            &moai_cli::forge::policy::SystemClock,
        ),
        _ => unreachable!("launchers run through run_launcher"),
    }
}

/// The envelope `operation` of a command line whose first word names no command (#2799 D3
/// decision 1 (a)); no operation ran, so it names the command line itself.
const UNKNOWN_COMMAND_OPERATION: &str = "cli";
const UNKNOWN_COMMAND: &str = "unknown command; see --help";
/// #2935 L3 (user instruction 2026-11-14T12:05Z): `init` is gone; its envelope names the
/// launcher flow that replaces it, and stderr says it in the terminal's language.
const INIT_REMOVED: &str = "moai init was removed; in a project folder run moai cc or moai glm";
/// `moai codex` is gone with the Codex launcher (SPEC-20261121-codex-launcher-and-models-removed):
/// the same shape as [`INIT_REMOVED`], one line, so a person is not shown clap's suggestion of
/// the internal `codex-*` commands.
const CODEX_REMOVED: &str =
    "moai codex was removed: MoAI supports Claude Code and GLM only (moai cc | moai glm)";
/// `moai omp` is gone with the OMP launcher (SPEC-20261122-remove-omp-launcher): the same shape
/// as [`CODEX_REMOVED`].
const OMP_REMOVED: &str =
    "moai omp was removed: MoAI supports Claude Code and GLM only (moai cc | moai glm)";

/// True when clap refused `first` as a subcommand and `first` is a bare word that names no
/// command (nor `help`): `moai no-such-command`. An option, `help <word>` or a known command
/// followed by a wrong word is not this case and keeps its own handling.
fn names_no_command(e: &clap::Error, first: &str) -> bool {
    matches!(e.kind(), ErrorKind::InvalidSubcommand)
        && !first.starts_with('-')
        && first != "help"
        && Cli::command().find_subcommand(first).is_none()
}

/// The fixed text of a usage error that no more exact fixed text names.
const INVALID_LINE: &str = "invalid command line; see --help";

/// The fixed text of a usage error of this kind; it quotes nothing that was typed.
fn usage_message(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::MissingRequiredArgument => "required arguments were not provided; see --help",
        ErrorKind::UnknownArgument => "unexpected argument; see --help",
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => {
            "invalid argument value; see --help"
        }
        _ => INVALID_LINE,
    }
}

/// The fixed usage text of a key operation refused because a required argument is missing:
/// the subcommand's own line plus one example, quoting nothing that was typed. Only the two
/// operations whose bare form a user hits get one; every other operation and every other
/// error kind keeps [`usage_message`]'s generic text.
///
/// @cc:careful: a key operation added later gets no line of its own by itself; add it to
/// this match on purpose, keeping the generic text as the default.
fn key_usage_message(op: &str, kind: ErrorKind) -> Option<&'static str> {
    if !matches!(kind, ErrorKind::MissingRequiredArgument) {
        return None;
    }
    match op {
        "key.use" => Some(
            "usage: moai key-use glm <name> | moai key-use glm --clear\n\
             example: moai key-use glm work",
        ),
        "key.status" => Some(
            "usage: moai key-status glm [--name <name> | --shared]\n\
             example: moai key-status glm",
        ),
        _ => None,
    }
}

/// The one line that replaces clap's text when a refused command line holds a key command word:
/// any other word on it may be a key typed in the wrong place, and clap quotes what was typed
/// (REQ-1 of SPEC-20261201-key-vault-leaks). `None` for help and version output and for a line
/// without such a word, which keep their own text.
fn key_line_refusal(e: &clap::Error) -> Option<&'static str> {
    if matches!(
        e.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            | ErrorKind::DisplayVersion
    ) {
        return None;
    }
    holds_key_command_word(command_argv()).then(|| usage_message(e.kind()))
}

/// True when a word after the program name is the name of a key command.
fn holds_key_command_word(argv: &[String]) -> bool {
    let cli = Cli::command();
    argv.iter()
        .skip(1)
        .any(|w| w.starts_with("key-") && cli.find_subcommand(w).is_some())
}

/// A command-line error on an internal operation becomes a `usage` envelope (exit 2) with a
/// message that echoes no argument; stderr keeps clap's first line for people. Help, version,
/// the launchers and words that name no operation keep clap's own output. A line that holds a
/// key command word gets [`key_line_refusal`]'s text on stderr instead of any line of clap's.
fn usage_error(e: clap::Error) -> ExitCode {
    let words = command_argv();
    let human = errors_are_human(words);
    let first = words.get(1).cloned();
    // #2935 L3-c (audit 6877895608 N3): `help init` names the same flow as `init`;
    // `help codex` and `help omp` print the notices of `codex` and `omp`
    // (SPEC-20261122-remove-omp-launcher REQ-2).
    let help_of = |word: &str| {
        first.as_deref() == Some("help")
            && words.get(2).map(String::as_str) == Some(word)
            && matches!(e.kind(), ErrorKind::InvalidSubcommand)
            && Cli::command().find_subcommand(word).is_none()
    };
    let removed = |word: &str| {
        help_of(word) || (first.as_deref() == Some(word) && names_no_command(&e, word))
    };
    if removed("init") {
        let lang = moai_cli::ui::ui_lang(moai_cli::ui::Stream::Stderr);
        eprintln!(
            "{}",
            moai_cli::ui_text::text(moai_cli::ui_text::Msg::InitRemoved, lang)
        );
        if !human {
            println!(
                "{}",
                contract::failure(
                    UNKNOWN_COMMAND_OPERATION,
                    contract::Kind::Usage,
                    INIT_REMOVED
                )
            );
        }
        return ExitCode::from(2);
    }
    if removed("codex") {
        let lang = moai_cli::ui::ui_lang(moai_cli::ui::Stream::Stderr);
        eprintln!(
            "{}",
            moai_cli::ui_text::text(moai_cli::ui_text::Msg::CodexRemoved, lang)
        );
        if !human {
            println!(
                "{}",
                contract::failure(
                    UNKNOWN_COMMAND_OPERATION,
                    contract::Kind::Usage,
                    CODEX_REMOVED
                )
            );
        }
        return ExitCode::from(2);
    }
    if removed("omp") {
        let lang = moai_cli::ui::ui_lang(moai_cli::ui::Stream::Stderr);
        eprintln!(
            "{}",
            moai_cli::ui_text::text(moai_cli::ui_text::Msg::OmpRemoved, lang)
        );
        if !human {
            println!(
                "{}",
                contract::failure(
                    UNKNOWN_COMMAND_OPERATION,
                    contract::Kind::Usage,
                    OMP_REMOVED
                )
            );
        }
        return ExitCode::from(2);
    }
    if first.as_deref().is_some_and(|w| names_no_command(&e, w)) {
        // #2799 D3 decision 1 (a): an unknown first word is a usage error like any other, so
        // stdout carries the `usage` envelope too. Its message echoes no argument (the word
        // may be anything pasted); stderr and the exit code stay clap's own, byte for byte,
        // except that a key command line gets the fixed text on stderr.
        match key_line_refusal(&e) {
            Some(line) => eprintln!("{line}"),
            None => {
                let _ = e.print();
            }
        }
        if !human {
            println!(
                "{}",
                contract::failure(
                    UNKNOWN_COMMAND_OPERATION,
                    contract::Kind::Usage,
                    UNKNOWN_COMMAND
                )
            );
        }
        return ExitCode::from(2);
    }
    let op = first.and_then(|w| operation_of(&w));
    let Some(op) =
        op.filter(|_| !matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion))
    else {
        if let Some(line) = key_line_refusal(&e) {
            eprintln!("{line}");
            return ExitCode::from(2);
        }
        // Root help carries the logo above clap's help body (Issue #2363);
        // subcommand help and version stay logo-free.
        if matches!(e.kind(), ErrorKind::DisplayHelp) {
            let rest: Vec<String> = command_argv().get(1..).unwrap_or_default().to_vec();
            moai_cli::banner::maybe_print_logo_for(&rest);
        }
        e.exit()
    };
    // A key operation refused for a missing required argument answers with its own fixed
    // usage line and example; every other kind and operation keeps the kind's generic text.
    let message = key_usage_message(op, e.kind()).unwrap_or_else(|| usage_message(e.kind()));
    // A key command's stray argument may be a key typed in the wrong place (#2393 S1 B2), so
    // its stderr carries only the fixed text, never clap's line that quotes the argument. So
    // does another operation's line that holds a key command word.
    if op.starts_with("key.") || key_line_refusal(&e).is_some() {
        if human && moai_cli::ui::stderr_is_terminal() {
            // C-805: the screen answers with the frame — what is wrong, the command's usage
            // line (the operation's own fixed usage and example where it has one, else
            // clap's, which quotes nothing typed), the near option and the way to --help.
            // The words the user typed stay out (REQ-1 of SPEC-20261201-key-vault-leaks);
            // a piped or `--json` run keeps the one fixed line.
            let painter = stderr_painter();
            let word = command_argv().get(1).cloned();
            let near = near_option_line(&e);
            let usage = usage_line(&e);
            let mut detail: Vec<&str> = match key_usage_message(op, e.kind()) {
                Some(fixed) => fixed.lines().collect(),
                None => usage.iter().map(String::as_str).collect(),
            };
            if let Some(n) = &near {
                detail.push(n);
            }
            let next = moai_cli::error_next::next_action_in(
                contract::Kind::Usage,
                painter.lang,
                &program_name(),
                word.as_deref(),
                message,
            );
            eprint!(
                "{}",
                moai_cli::ui::error_frame(
                    &painter,
                    moai_cli::ui_text::text(usage_what(e.kind()), painter.lang),
                    &detail,
                    None,
                    next.as_deref(),
                )
            );
        } else {
            eprintln!("{message}");
        }
    } else {
        let rendered = e.render().to_string();
        let mut lines = rendered.lines();
        let first = lines.next().unwrap_or(message);
        // #2804 (D2 §4): keep clap's list of the missing arguments — names such as
        // `--project <PROJECT>`, never a value the user typed. Other kinds keep one line.
        let detail: Vec<&str> = if matches!(e.kind(), ErrorKind::MissingRequiredArgument) {
            lines.take_while(|l| !l.trim().is_empty()).collect()
        } else {
            Vec::new()
        };
        if moai_cli::ui::stderr_is_terminal() {
            let painter = stderr_painter();
            let word = command_argv().get(1).cloned();
            let next = moai_cli::error_next::next_action_in(
                contract::Kind::Usage,
                painter.lang,
                &program_name(),
                word.as_deref(),
                message,
            );
            // C-805: a person's screen also shows the command's usage line (clap's own, which
            // quotes nothing typed, #3015 C8) and, for an unknown option, the near one clap
            // knows. A piped or `--json` run keeps the frame it had.
            let usage = human.then(|| usage_line(&e)).flatten();
            let near = human.then(|| near_option_line(&e)).flatten();
            let mut shown: Vec<&str> = detail.clone();
            shown.extend(usage.as_deref());
            shown.extend(near.as_deref());
            // S6c (#2825, design 5): an English terminal keeps clap's first line; a Korean one
            // reads our sentence for the kind. Clap's list of missing argument names (`detail`)
            // stays, and nothing the user typed is put in.
            let what = match painter.lang {
                moai_cli::ui_text::Lang::En => first.strip_prefix("error: ").unwrap_or(first),
                lang => moai_cli::ui_text::text(usage_what(e.kind()), lang),
            };
            eprint!(
                "{}",
                moai_cli::ui::error_frame(&painter, what, &shown, None, next.as_deref())
            );
        } else {
            eprintln!("{first}");
            for line in &detail {
                eprintln!("{line}");
            }
            // #3015 C8: a stray argument gets the command's usage line (clap's own, which shows
            // the command's shape and none of the words typed).
            if matches!(e.kind(), ErrorKind::UnknownArgument) {
                if let Some(usage) = usage_line(&e) {
                    eprintln!("{usage}");
                }
            }
        }
    }
    if !human {
        println!("{}", contract::failure(op, contract::Kind::Usage, message));
    }
    ExitCode::from(2)
}

/// C-805: whether an error path speaks to a person — stdout is a terminal and the command line
/// did not ask for `--json`. A line clap refused carries no parsed flag, so the raw arguments
/// are scanned for the exact word `--json`; a word the user typed is only read here, never
/// printed (the key-leak rule of SPEC-20261201-key-vault-leaks).
fn errors_are_human(argv: &[String]) -> bool {
    moai_cli::launcher_terminal::wants_human(argv_asks_json(argv))
}

/// SPEC-20261210-tty-success-text: whether the raw command line asked for `--json` — the exact
/// word anywhere after `argv[0]`, the same scan the error path makes. A typed word is only
/// read here, never printed.
fn argv_asks_json(argv: &[String]) -> bool {
    argv.iter().skip(1).any(|w| w == "--json")
}

/// The near option clap suggests for an unknown option-shaped argument (`--share` typed,
/// `--shared` known): the name comes from clap's own command definition, never from the typed
/// line, so a key command's stray word is never repeated (REQ-1 of SPEC-20261201-key-vault-leaks).
fn suggested_option(e: &clap::Error) -> Option<String> {
    use clap::error::{ContextKind, ContextValue};
    match e.get(ContextKind::SuggestedArg)? {
        ContextValue::String(s) => Some(s.clone()),
        ContextValue::Strings(v) => v.first().cloned(),
        _ => None,
    }
}

/// The near-option sentence in the stderr stream's language, when clap knows one.
fn near_option_line(e: &clap::Error) -> Option<String> {
    let option = suggested_option(e)?;
    let lang = moai_cli::ui::ui_lang(moai_cli::ui::Stream::Stderr);
    Some(moai_cli::ui_text::fill(
        moai_cli::ui_text::Msg::UsageNearOption,
        lang,
        &[("option", &option)],
    ))
}

/// The first line of a usage error's frame in the stream's language, by kind — the mapping the
/// terminal branch of [`usage_error`] and a key command's screen share (S6c, design 5).
fn usage_what(kind: ErrorKind) -> moai_cli::ui_text::Msg {
    use moai_cli::ui_text::Msg;
    match kind {
        ErrorKind::MissingRequiredArgument => Msg::UsageMissingArguments,
        ErrorKind::UnknownArgument => Msg::UsageUnknownArgument,
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => Msg::UsageInvalidValue,
        _ => Msg::UsageOther,
    }
}

/// The command's usage line, read from the usage clap built out of the command definition
/// (`ContextKind::Usage`), never from the rendered error text: that text quotes the stray
/// argument, so an argument holding a newline and `Usage:` could pose as the usage line
/// (#3015 C8 audit B1). Only the first line of that value is used.
fn usage_line(e: &clap::Error) -> Option<String> {
    use clap::error::{ContextKind, ContextValue};
    match e.get(ContextKind::Usage)? {
        ContextValue::StyledStr(usage) => usage
            .to_string()
            .lines()
            .next()
            .filter(|l| l.starts_with("Usage:"))
            .map(str::to_string),
        _ => None,
    }
}

/// The name the error frame's help pointer prints: `moai`, whichever name the user ran
/// (`moai-cli` is an alias; #3004 P1), the same name the help and usage text print.
fn program_name() -> String {
    let argv0 = std::env::args_os().next().unwrap_or_default();
    moai_cli::help::bin_name(&argv0.to_string_lossy()).to_string()
}

/// The desired settings of a `claude-settings-plan` / `-apply` request read from stdin; with
/// `--keep-owned` the keys MoAI owns and the request leaves out are kept (card C-70).
fn settings_request(
    project: &std::path::Path,
    request: &serde_json::Map<String, serde_json::Value>,
    scope: moai_cli::claude::SettingsScope,
    keep_owned: bool,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    if keep_owned {
        moai_cli::claude::user_settings_desired_keep_owned(project, request, scope)
    } else {
        moai_cli::claude::user_settings_desired_in(project, request, scope)
    }
}

/// The painter for the stderr error frame: S2's per-stream color decision (#2803).
fn stderr_painter() -> moai_cli::ui::Painter {
    moai_cli::ui::Painter::for_stream(moai_cli::ui::Stream::Stderr, moai_cli::ui::ColorFlag::Auto)
}

/// The painter for the stdout success text (SPEC-20261210-tty-success-text): the stdout twin
/// of [`stderr_painter`], with the ASCII symbol set. The success screen is the English text
/// the terminal contract pins (`tests/cli_success_terminal.rs` holds every glyph ASCII under
/// every locale — the rule the error frame keeps by carrying no symbol at all), so symbols
/// ride as their ASCII words while color still follows the stream.
// @cc:careful `unicode: false` is on purpose: `Painter::for_stream` alone emits `◆ → ✓` under
// a UTF-8 locale and breaks the all-ASCII terminal contract the success tests pin; switch it
// only together with those tests.
fn stdout_painter() -> moai_cli::ui::Painter {
    let painter = moai_cli::ui::Painter::for_stream(
        moai_cli::ui::Stream::Stdout,
        moai_cli::ui::ColorFlag::Auto,
    );
    moai_cli::ui::Painter {
        unicode: false,
        ..painter
    }
}

/// An operation failure on stderr (card #2804, D2 §4): the error frame with its next step on a
/// terminal; on a pipe the message line exactly as before, so lanes and scripts read the same
/// bytes. The stdout envelope is printed by the caller and never changes here.
fn print_operation_error(kind: contract::Kind, message: &str) {
    if !moai_cli::ui::stderr_is_terminal() {
        eprintln!("{message}");
        return;
    }
    let painter = stderr_painter();
    let word = command_argv().get(1).cloned();
    // S6c (#2825): the labels and the next step in the stream's language; the message itself
    // is the envelope's `error.message` and stays as it is (D3).
    let next = moai_cli::error_next::next_action_in(
        kind,
        painter.lang,
        &program_name(),
        word.as_deref(),
        message,
    );
    eprint!(
        "{}",
        moai_cli::ui::error_frame(&painter, message, &[], None, next.as_deref())
    );
}

/// True when the command line is a generated host hook (#2348): `hook-receipt` or any word
/// run with `--hook`. Read from the raw arguments so a command line that fails to parse is
/// still handled as a hook. Both hosts read a hook's stdout as hook output and its exit 2 as
/// "block", so in hook mode stdout stays empty and only the guard's refusal exits 2.
fn hook_mode_argv(args: &[String]) -> bool {
    args.get(1)
        .is_some_and(|w| w == "hook-receipt" || w == "hook-dispatch" || w == "lane-stop-hook")
        || args.iter().skip(1).any(|a| a == "--hook")
}

/// `hook-dispatch` (#2391): prints exactly the host's native answer — no contract envelope —
/// and exits with the engine's code (0 allow/deny/context, 1 engine error).
fn hook_dispatch_main(host: &str, event: &str) -> ExitCode {
    let mut bytes = Vec::new();
    let _ = io::stdin()
        .take(moai_cli::hook_engine::STDIN_LIMIT)
        .read_to_end(&mut bytes);
    let answer = match std::env::current_dir() {
        Ok(cwd) => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            moai_cli::hook_engine::dispatch(host, event, &bytes, &cwd, now)
        }
        Err(_) => moai_cli::hook_engine::Answer {
            stdout: String::new(),
            stderr: "moai hook-dispatch: engine error: working directory unavailable".into(),
            exit: moai_cli::hook_engine::ENGINE_ERROR_EXIT,
        },
    };
    if !answer.stdout.is_empty() {
        println!("{}", answer.stdout);
    }
    if !answer.stderr.is_empty() {
        eprintln!("{}", answer.stderr);
    }
    ExitCode::from(answer.exit)
}

/// `lane-stop-hook`: the lane Stop hook was removed with its host, so a hook an earlier release
/// wrote gets one line on standard error, nothing on standard output and exit 0: it neither
/// blocks nor fails. Standard input is not read, so a host that leaves it open cannot hold the
/// hook, and no file or folder is written. A closed standard error changes nothing.
fn lane_stop_hook_main() -> ExitCode {
    use std::io::Write as _;
    let _ = writeln!(
        io::stderr(),
        "moai lane-stop-hook: the lane Stop hook was removed; MoAI serves Claude Code only"
    );
    ExitCode::SUCCESS
}

/// Adds the state of the hook binary, the first `moai` on this process's PATH (#2348, #3004),
/// to a hooks-plan / hooks-apply result. The probe gives the found binary no variable of this
/// process: a cleared environment, a `HOME` and working folder that are one new empty temporary
/// folder of the probe's own (removed afterwards), a fixed `PATH`
/// (SPEC-20261201-install-probe-home); `home` travels with the call and the probe ignores it.
fn merge_binary_state(
    out: &mut serde_json::Value,
    project: &std::path::Path,
    home: Option<&std::path::Path>,
) {
    let path_env = std::env::var("PATH").unwrap_or_default();
    if let (Some(out), serde_json::Value::Object(state)) = (
        out.as_object_mut(),
        moai_cli::hooks::binary_state(project, &path_env, home),
    ) {
        out.extend(state);
    }
}

/// Exit code of a hook-mode error that is not the guard's refusal: 1, which both hosts treat
/// as a non-blocking hook error; the reason goes to stderr.
const HOOK_NON_BLOCKING_ERROR: u8 = 1;

/// `pr-self-audit-check` (#2708): the Python checker's text and exit codes. With no `--file`,
/// the body comes from stdin; a terminal on stdin is a usage error, as before.
/// `key-helper` (SPEC-20261122-glm-profile): the key and nothing else on a stdout that is not a
/// terminal, or one plain line on stderr, nothing on stdout and exit 1.
fn key_helper(provider: &str) -> ExitCode {
    use std::io::{IsTerminal as _, Write as _};
    match moai_cli::key_vault::helper_value(provider, std::io::stdout().is_terminal()) {
        Ok(key) => {
            let mut out = std::io::stdout().lock();
            if out
                .write_all(key.as_bytes())
                .and_then(|()| out.flush())
                .is_err()
            {
                eprintln!("key-helper: the key could not be written to stdout");
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        Err(line) => {
            eprintln!("{line}");
            ExitCode::from(1)
        }
    }
}

/// `lane-env` (#2841): the export lines on stdout, or the refusal on stderr with exit 1 and
/// nothing on stdout, so the documented `e=$(…) && eval "$e"` stops and nothing is exported.
fn lane_env(lane: &str, base: Option<&std::path::Path>) -> ExitCode {
    let base = base
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(moai_cli::lane_env::default_base);
    let resolved = std::env::current_dir()
        .map_err(|e| format!("lane-env: no working folder: {e}"))
        .and_then(|cwd| moai_cli::lane_env::resolve(lane, &base, &cwd));
    match resolved {
        Ok(env) => {
            print!("{}", moai_cli::lane_env::render(lane, &env));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

/// `doctor --issue-info`: the block and nothing else on stdout, or one line on stderr, nothing
/// on stdout and exit 1.
fn print_issue_info(answer: Result<String, String>) -> ExitCode {
    use std::io::Write as _;
    let written = answer.and_then(|block| {
        let mut out = std::io::stdout().lock();
        out.write_all(block.as_bytes())
            .and_then(|()| out.flush())
            .map_err(|_| "doctor: the block could not be written to stdout".to_string())
    });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(line) => {
            eprintln!("{line}");
            ExitCode::from(1)
        }
    }
}

/// The missing-required-option usage: one line on stdout, exit 2 (#3223 B1, the Python
/// checker's mirrored usage contract).
fn check_guard_usage() -> ExitCode {
    println!(
        "usage: moai check-guard --list LIST --files FILES --body BODY \
         [--summary PATH] [--pr N --repo OWNER/NAME --label LABEL]"
    );
    ExitCode::from(2)
}

/// Runs the guard and carries its outcome out: the bare JSON verdict line on stdout, the
/// summary write (a failure changes nothing — the stdout verdict stays authoritative),
/// the usage line, and the guard's own exit code. The `gh` runner is the real child
/// process; when `gh` itself cannot start, the label is recorded as failed with the
/// reason and the verdict stands.
fn check_guard_main(opts: moai_cli::check_guard::Options) -> ExitCode {
    let outcome = moai_cli::check_guard::run(&opts, &|args: &[String]| {
        let out = std::process::Command::new("gh").args(args).output();
        match out {
            Ok(o) => (
                o.status.code().unwrap_or(1),
                String::from_utf8_lossy(&o.stdout).into_owned()
                    + &String::from_utf8_lossy(&o.stderr),
            ),
            Err(e) => (1, format!("gh could not start: {e}")),
        }
    });
    if let Some(line) = &outcome.usage {
        println!("{line}");
    }
    if let Some(line) = &outcome.stdout {
        println!("{line}");
    }
    if let Some((path, text)) = &outcome.summary {
        let _ = std::fs::write(path, text);
    }
    ExitCode::from(u8::try_from(outcome.exit).unwrap_or(1))
}

fn pr_self_audit_check(reaudit: bool, file: Option<&std::path::Path>) -> ExitCode {
    use std::io::IsTerminal as _;
    let body = match file {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|_| "body is not UTF-8".to_string()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        },
        None if io::stdin().is_terminal() => {
            eprintln!("usage: moai pr-self-audit-check [--reaudit] [--file BODY.md] < BODY.md");
            return ExitCode::from(2);
        }
        None => {
            let mut bytes = Vec::new();
            io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())
                .and_then(|_| String::from_utf8(bytes).map_err(|_| "body is not UTF-8".into()))
        }
    };
    let body = match body {
        Ok(body) => body,
        Err(e) => {
            eprintln!("pr-self-audit-check: {e}");
            return ExitCode::from(1);
        }
    };
    let result = moai_cli::self_audit::check(&body, reaudit);
    println!("{}", moai_cli::self_audit::render(&result));
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// The first word of a Go-generation hook call (#2790 R0): the Go `moai` ran project hooks as
/// `moai hook <event> [args]` (34 events in the Go templates' `.claude/hooks/moai/*.sh`, which
/// look for `~/go/bin/moai` before PATH).
const GO_HOOK_WORD: &str = "hook";

/// `moai hook <event> …` from a Go-generation project hook (#2790 R0, impact table C1). This
/// build has no `hook` command; answering with clap's usage error would exit 2, which hosts
/// read as "block this tool call". It is a hook call, so it gets hook mode's quiet answer:
/// the host's input on stdin is read and dropped (bounded, never from a terminal), stdout
/// stays empty, one line on stderr says what happened, and the exit is 0 — nothing blocked.
fn go_hook_main(argv: &[String]) -> ExitCode {
    use std::io::IsTerminal as _;
    if !io::stdin().is_terminal() {
        let _ = io::copy(
            &mut io::stdin().take(moai_cli::hook_engine::STDIN_LIMIT),
            &mut io::sink(),
        );
    }
    let event = argv
        .get(2)
        .map(String::as_str)
        .filter(|e| {
            !e.is_empty() && e.len() <= 64 && e.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
        })
        .unwrap_or("?");
    eprintln!(
        "moai: ignored a Go-generation hook call (hook {event}); this Rust build does not run Go hooks, nothing was blocked"
    );
    ExitCode::SUCCESS
}

/// `moai hook …` (SPEC-20261123-hook-entry-skeleton): the three registered hook names go to the
/// new entry (`src/hook_entry.rs`), `latency` to the measuring tool (`src/hook_latency.rs`), and
/// every other name keeps the Go-generation answer above. All paths exit 0 except a usage
/// error of `latency`, which exits 2 (no host runs it as a hook).
fn hook_word_main(argv: &[String]) -> ExitCode {
    match argv.get(2).map(String::as_str) {
        Some("latency") => match hook_latency::run(&argv[3..]) {
            Ok(answer) => {
                println!("{answer}");
                ExitCode::SUCCESS
            }
            Err(message) => {
                // The reason may quote a typed word, which on a key command line may be a key.
                let line = if holds_key_command_word(argv) {
                    INVALID_LINE
                } else {
                    &message
                };
                eprintln!("moai hook latency: {line}");
                ExitCode::from(2)
            }
        },
        Some(name) if hook_entry::is_registered(name) => hook_entry_main(name),
        _ => go_hook_main(argv),
    }
}

/// A registered hook name: stdin is read once (never from a terminal), the answer is printed
/// as it is and the exit is 0.
fn hook_entry_main(name: &str) -> ExitCode {
    use std::io::IsTerminal as _;
    let input = if io::stdin().is_terminal() {
        Vec::new()
    } else {
        hook_entry::read_input(&mut io::stdin())
    };
    let answer = match std::env::current_dir() {
        Ok(cwd) => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            hook_entry::run(name, &input, &cwd, &hook_entry::env(), now)
        }
        Err(_) => hook_entry::Answer::default(),
    };
    if !answer.stdout.is_empty() {
        println!("{}", answer.stdout);
    }
    if !answer.stderr.is_empty() {
        eprint!("{}", answer.stderr);
    }
    ExitCode::SUCCESS
}

/// Entry point of both binaries: `moai-cli` (this file) and `moai` (`src/bin/moai.rs` loads
/// this file as a module and calls this function; #2790 R1).
/// The HOME the environment names, when it names a non-empty one (the `update` command's
/// rule). Reads only.
fn env_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// SPEC-20261207-v3-reexec-self-install: the v3 updater runs `moai --moai-reexeced update` from
/// the old path, outside a version folder. That run settles the binary into the state folder,
/// then continues as the installed binary with the arguments as given (the flag already
/// dropped). `None` when there is nothing to settle and the update goes on as it is.
fn settle_and_continue(argv: &[String]) -> Option<ExitCode> {
    let home = env_home()?;
    let old_path = std::env::args_os()
        .next()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::current_exe().ok())?;
    match moai_cli::self_package::settle(&home, &old_path) {
        Ok(moai_cli::self_package::Settle::NotNeeded) => None,
        Ok(moai_cli::self_package::Settle::Done { new_exe, notes }) => {
            for note in &notes {
                eprintln!("{note}");
            }
            let status = std::process::Command::new(&new_exe)
                .args(&argv[1..])
                .status();
            Some(match status {
                Ok(s) => s
                    .code()
                    .map_or(ExitCode::FAILURE, |c| ExitCode::from(c as u8)),
                Err(e) => {
                    eprintln!("cannot run {}: {e}", new_exe.display());
                    ExitCode::FAILURE
                }
            })
        }
        Err(reason) => {
            eprintln!("{reason}");
            Some(ExitCode::FAILURE)
        }
    }
}

pub(crate) fn main() -> ExitCode {
    // SPEC-20261208-improvement-participation: a panic prints and exits as before; a
    // participating user at a terminal is also offered a masked issue draft.
    moai_cli::participation::guard(run_program, |seen| {
        let args: Vec<String> = std::env::args_os()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let hook = args.get(1).is_some_and(|w| w == GO_HOOK_WORD) || hook_mode_argv(&args);
        moai_cli::participation::offer(
            seen,
            &moai_cli::participation::Run::of_this_process(&args, hook),
            env_home().as_deref(),
            &moai_cli::participation::command_names(&Cli::command(), &args),
        );
    })
}

fn run_program() -> ExitCode {
    let reexeced = std::env::args().nth(1).is_some_and(|w| w == REEXEC_FLAG);
    let argv: Vec<String> = without_reexec_flag(std::env::args().collect());
    if argv.get(1).is_some_and(|w| w == GO_HOOK_WORD) {
        return hook_word_main(&argv);
    }
    // #2799 ③: a leading `--color` is recorded before parsing, so a usage error drawn by the
    // failure paths below follows it too; the word readers see the line without it.
    if let Some((choice, _)) = leading_color(&argv) {
        moai_cli::ui::set_color_choice(choice);
    }
    let words = command_argv();
    let hook_mode = hook_mode_argv(words);
    let bin = moai_cli::help::bin_name(argv.first().map(String::as_str).unwrap_or(""));
    // `help --all` (#2802 S1): every command in its group. clap's `help` takes command names
    // only, so this form is answered before parsing.
    if words.len() == 3 && words[1] == "help" && words[2] == "--all" {
        let mut cmd = moai_cli::help::configure(Cli::command(), bin, moai_cli::BUILD_VERSION, true);
        print!("{}", cmd.render_help());
        return ExitCode::SUCCESS;
    }
    // A leading `--color` with a value clap rejects: clap's own error, which lists the values.
    // (The root's options conflict with a subcommand, so a valid one is parsed out above.)
    if leading_color(&argv).is_none() {
        let take = match argv.get(1).map(String::as_str) {
            Some("--color") => 3,
            Some(w) if w.starts_with("--color=") => 2,
            _ => 0,
        };
        if take > 0 {
            let only: Vec<&String> = argv.iter().take(take).collect();
            if let Err(e) =
                moai_cli::help::configure(Cli::command(), bin, moai_cli::BUILD_VERSION, false)
                    .try_get_matches_from(only)
            {
                return usage_error(e);
            }
        }
    }
    let parsed = moai_cli::help::configure(Cli::command(), bin, moai_cli::BUILD_VERSION, false)
        .try_get_matches_from(words)
        .and_then(|m| Cli::from_arg_matches(&m));
    let cli = match parsed {
        Ok(cli) => cli,
        Err(e) if hook_mode => {
            if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
                e.exit()
            }
            let rendered = e.render().to_string();
            eprintln!(
                "moai hook: {}",
                key_line_refusal(&e)
                    .or_else(|| rendered.lines().next())
                    .unwrap_or("invalid command line")
            );
            return ExitCode::from(HOOK_NON_BLOCKING_ERROR);
        }
        Err(e) => return usage_error(e),
    };
    moai_cli::ui::set_color_choice(cli.color);
    // The scheduled check child (SPEC-20261204-auto-install-update): it runs the check
    // itself, quietly, and never schedules another one and never prints the notice.
    if let Some(Command::AutoUpdateCheck { base_url }) = &cli.command {
        if let Some(home) = env_home() {
            auto_update::run_check(&auto_update::Opts {
                home,
                base_url: base_url.clone(),
                channel_override: None,
            });
        }
        return ExitCode::SUCCESS;
    }
    // The pre-commit hook's secret scan (observe mode): it reads the staged diff only and
    // never fails the commit.
    if let Some(Command::PreCommitScan) = &cli.command {
        return moai_cli::pre_commit_scan::run();
    }
    // The package check the auto-update runs on a binary it has just written: quiet, exit 0 only
    // when the package sits beside the binary.
    if let Some(Command::PackageEnsure) = &cli.command {
        let done = env_home()
            .ok_or_else(|| "HOME is not set".to_string())
            .and_then(|home| moai_cli::self_package::ensure(&home))
            .and_then(|()| moai_cli::update::installed_package_dir())
            .and_then(|_| moai_cli::update::installed_agents_dir());
        return match done {
            Ok(_) => ExitCode::SUCCESS,
            Err(reason) => {
                eprintln!("package-ensure: {reason}");
                ExitCode::FAILURE
            }
        };
    }
    if reexeced && matches!(cli.command, Some(Command::Update { .. })) {
        if let Some(code) = settle_and_continue(&argv) {
            return code;
        }
    }
    if let Some(Command::Statusline {
        refresh_counts: true,
        board_root: Some(root),
        ..
    }) = &cli.command
    {
        moai_cli::statusline::counts::refresh(root);
        return ExitCode::SUCCESS;
    }
    if let Some(Command::Statusline {
        render_budget_ms,
        now_unix,
        ..
    }) = cli.command
    {
        // The status line refresh schedules the once-a-day check too (D-1), before the
        // render, and prints nothing of it.
        if let Some(home) = env_home() {
            auto_update::maybe_schedule(&home);
        }
        let budget = render_budget_ms
            .map(std::time::Duration::from_millis)
            .unwrap_or(moai_cli::statusline::RENDER_BUDGET);
        print!("{}", moai_cli::statusline::run(budget, now_unix));
        return ExitCode::SUCCESS;
    }
    if let Some(Command::PrSelfAuditCheck { reaudit, file }) = &cli.command {
        return pr_self_audit_check(*reaudit, file.as_deref());
    }
    if let Some(Command::CheckGuard {
        list,
        files,
        body,
        summary,
        pr,
        repo,
        label,
    }) = &cli.command
    {
        // The required options are checked here, not in clap: a missing one prints the
        // usage line on stdout (the Python checker mirrored argparse's stderr there,
        // #3223 B1) and exits 2.
        let (Some(list), Some(files), Some(body)) = (list, files, body) else {
            return check_guard_usage();
        };
        return check_guard_main(moai_cli::check_guard::Options {
            list: list.clone(),
            files: files.clone(),
            body: body.clone(),
            summary: summary.clone(),
            pr: pr.clone(),
            repo: repo.clone(),
            label: label.clone(),
        });
    }
    if let Some(Command::KeyHelper { provider }) = &cli.command {
        return key_helper(provider);
    }
    if let Some(Command::LaneEnv { lane, base }) = &cli.command {
        return lane_env(lane, base.as_deref());
    }
    if let Some(Command::Smoke {
        area,
        bin,
        repo,
        keep,
    }) = &cli.command
    {
        // No contract envelope: the harness prints its own trace and exits with its own code
        // (the heavy-slot-acquire shape). Answered before the auto-update block, whose stderr
        // notice would otherwise corrupt the trace.
        let code = moai_cli::smoke::run(area, bin.as_deref(), repo.as_deref(), *keep);
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    // `doctor --issue-info` (SPEC-20261213-issue-environment-block): raw text, no envelope.
    // @cc:careful answered before the auto-update block, which writes (REQ-12).
    if let Some(Command::Op(ops::Ops::Doctor(args))) = &cli.command {
        if let Some(answer) = args.issue_info(env_home().as_deref()) {
            return print_issue_info(answer);
        }
    }
    // SPEC-20261204-auto-install-update (REQ-1, REQ-4): a user-facing run schedules the
    // once-a-day background check without waiting on it, and a version the check installed
    // names itself with the `/moai update` command on the next run, on stderr so the JSON
    // envelope and the screens stay parseable. Hook runs answer a host protocol and get
    // neither.
    if !hook_mode {
        if let Some(home) = env_home() {
            auto_update::maybe_schedule(&home);
            if let Some(version) = moai_cli::update::read_installed_pending(&home) {
                eprintln!("{}", moai_cli::update::installed_notice_line(&version));
            }
        }
    }
    let op = cli.command.as_ref().and_then(operation);
    let Some(op) = op else {
        let human = launcher_is_human(&cli);
        return match run_launcher(cli) {
            Ok(value) => {
                moai_cli::launcher_terminal::report(&value, human);
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("{message}");
                ExitCode::from(1)
            }
        };
    };
    if let Some(Command::HookDispatch { host, event }) = &cli.command {
        return hook_dispatch_main(host, event);
    }
    if let Some(Command::LaneStopHook { .. }) = &cli.command {
        return lane_stop_hook_main();
    }
    if let Some(Command::HeavySlotAcquire {
        max,
        name,
        dir,
        short,
        time_limit,
        min_free_gb,
        max_swap_pct,
        min_mem_free_pct,
        command,
    }) = &cli.command
    {
        // No contract envelope: the wrapped command's own exit code and output (#2677).
        let dir = match dir
            .clone()
            .map(Ok)
            .unwrap_or_else(moai_cli::heavy_slot::default_dir)
        {
            Ok(d) => d,
            Err(e) => {
                eprintln!("heavy-slot: {e}");
                return ExitCode::from(moai_cli::heavy_slot::USAGE);
            }
        };
        // REQ-5 (SPEC-20261205-heavy-slot-guards): a short run takes its slot from the folder
        // beside the main one, so it never queues behind the long runs there; the limits file
        // stays the main folder's. A long run never reaches the short folder — it is the
        // `--short` caller only.
        let slot_dir = if *short {
            let mut name_part = dir
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_default();
            name_part.push("-short");
            let mut short_dir = dir.to_path_buf();
            short_dir.set_file_name(name_part);
            short_dir
        } else {
            dir.clone()
        };
        // #2930 R-2: the machine's limits file beside the slots; a flag only tightens it.
        let file = match moai_cli::heavy_slot::read_limits_file(&dir) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("heavy-slot: refused {e}; nothing was written and COMMAND did not run");
                return ExitCode::from(moai_cli::heavy_slot::REFUSED);
            }
        };
        let (mut max, mut limits, notes) = moai_cli::heavy_slot::effective(
            file.as_ref(),
            *max,
            *min_free_gb,
            *max_swap_pct,
            *min_mem_free_pct,
        );
        // The short folder keeps no slot back for the landing: it is a place of its own, and a
        // small one (D-4), whatever the machine's slot count is.
        if *short {
            limits.machine_max = 0;
            max = max.min(moai_cli::heavy_slot::SHORT_MAX_SLOTS);
        }
        for note in notes {
            eprintln!("{note}");
        }
        // Card C-82 follow-up: git is asked where this runs only when cargo is wrapped.
        let here = moai_cli::heavy_slot::wraps_cargo(command)
            .then(std::env::current_dir)
            .and_then(Result::ok)
            .and_then(|cwd| {
                moai_cli::heavy_slot::Here::of(
                    &cwd,
                    std::env::var_os("HOME").as_deref(),
                    std::env::var_os("USERPROFILE").as_deref(),
                )
            });
        if let Some(note) = moai_cli::heavy_slot::build_folder_note(
            name,
            command,
            std::env::var_os("CARGO_TARGET_DIR").as_deref(),
            here.as_ref(),
        ) {
            eprintln!("{note}");
        }
        // Absent flag: the default limit. `--time-limit 0` stays `Some(0)` and disables the
        // limit; any other value is its seconds.
        return ExitCode::from(moai_cli::heavy_slot::acquire(
            &slot_dir,
            max,
            name,
            command,
            limits,
            time_limit.map(std::time::Duration::from_secs),
        ));
    }
    // A host hook blocks a tool call only on exit 2 (Claude Code and Codex hooks docs); the
    // guard's refusal is the one error that may block. A receipt hook never blocks.
    let guard = matches!(&cli.command, Some(Command::ClaimVerify { hook: true, .. }));
    // #2894 (D3-U): `update` on a terminal without --json shows screens instead of the envelope.
    let screens = match &cli.command {
        Some(Command::Update { json, .. }) => moai_cli::update_tux::wants_screens(*json),
        _ => false,
    };
    moai_cli::update_tux::set_human(screens);
    match run_internal(cli.command.expect("internal operation")) {
        Ok(_) if hook_mode => ExitCode::SUCCESS,
        Ok(result) if screens => {
            let view = moai_cli::update_tux::view_for(moai_cli::ui::Stream::Stdout);
            moai_cli::update_tux::show(&moai_cli::update_tux::screen(
                &result,
                moai_cli::update_tux::asked(),
                &view,
            ));
            // The screen shows what was done and how to undo it; a part left undone exits 1.
            if moai_cli::update::part_left_undone(&result) {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Ok(result) => {
            // A computed delta is evidence, not audit admission; only a pure replay exits 0.
            // A trailer check that found a failing commit keeps its result and exits 1
            // (SPEC-20261117-session-trailer, audit B1). A check affected answer whose `result`
            // is not PASS (FAIL or not_run) exits 1 with the answer printed as before; a
            // `--list` answer has no `result` and exits 0 (SPEC-20261125-check-affected-exit-code).
            // An update that did one confirmed part and could not do a later one prints both and
            // exits 1. A docs sync answer of FAIL exits 1 with the answer printed
            // (SPEC-20261201-docs-harness-v4 REQ-6).
            let exit = if (op == "audit.delta" && result["status"] != "pure_merge")
                || (op == "update.run" && moai_cli::update::part_left_undone(&result))
                || (op == "trailers.check" && result["ok"] == false)
                || (op == "check.affected"
                    && result["result"].as_str().is_some_and(|r| r != "PASS"))
                || (op == "skill.manifest" && result["result"] == "FAIL")
                || (op == "docs.sync" && result["result"] == "FAIL")
            {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            };
            // Human summary on stderr only when stderr is a terminal (#2805). SPEC-20261210-
            // tty-success-text: stdout is human text on a terminal without --json (REQ-1);
            // a pipe, a file or --json keeps the envelope byte for byte (REQ-3), and
            // `MOAI_OUTPUT` bends only the terminal text (D-3).
            moai_cli::ui_summary::maybe_print(op, &result, |name| {
                Cli::command()
                    .get_subcommands()
                    .any(|c| c.get_name() == name)
            });
            if moai_cli::launcher_terminal::wants_human(argv_asks_json(command_argv())) {
                match moai_cli::ui_summary::output_mode(std::env::var_os("MOAI_OUTPUT").as_deref())
                {
                    moai_cli::ui_summary::OutputMode::Quiet => {}
                    mode => {
                        let painter = match mode {
                            moai_cli::ui_summary::OutputMode::Plain => {
                                moai_cli::ui::Painter::plain()
                                    .with_lang(moai_cli::ui::ui_lang(moai_cli::ui::Stream::Stdout))
                            }
                            _ => stdout_painter(),
                        };
                        let columns = moai_cli::ui::width(
                            moai_cli::ui::Stream::Stdout,
                            &moai_cli::ui::Env::from_process(),
                        )
                        .unwrap_or(moai_cli::ui_summary::DEFAULT_WIDTH);
                        let text = moai_cli::ui_text::success_text(op, &result, &painter, columns);
                        println!("{}", text.trim_end());
                    }
                }
            } else {
                println!("{}", contract::success(op, result));
            }
            exit
        }
        Err(e) if hook_mode => {
            eprintln!("{e}");
            ExitCode::from(if guard { 2 } else { HOOK_NON_BLOCKING_ERROR })
        }
        Err(e) if screens => {
            // The error frame on stderr is the screen; no JSON on the terminal (#2894).
            print_operation_error(e.kind, &e.message);
            ExitCode::from(1)
        }
        Err(e) => {
            // #2345: the journal lock-busy error carries its kind from the raise site;
            // every other error was classified at the dispatch boundary. C-805: a refusal
            // speaks to a person on a terminal; the envelope stays for a pipe or --json.
            if !errors_are_human(command_argv()) {
                println!("{}", contract::failure(op, e.kind, &e.message));
            }
            print_operation_error(e.kind, &e.message);
            // `gate-ci-superseded` exits 2 when it wrote no state (SPEC-20261130-ci-python-removal).
            ExitCode::from(if op == "gate.ci_superseded" { 2 } else { 1 })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAUNCHERS: [&str; 3] = ["cc", "glm", "session"];

    /// #2799 ③ C5: a leading valid `--color` is taken out before the word readers look at
    /// position 1; an invalid value, a later `--color` or a bare flag is left for clap.
    #[test]
    fn a_leading_color_flag_is_taken_out_before_the_command_word() {
        use moai_cli::ui::ColorFlag::*;
        let v = |s: &[&str]| s.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        for (line, choice, rest) in [
            (
                &["moai", "--color", "never", "update"][..],
                Some(Never),
                &["moai", "update"][..],
            ),
            (
                &["moai", "--color=always", "hook-receipt"],
                Some(Always),
                &["moai", "hook-receipt"],
            ),
            (
                &["moai", "--color", "auto", "help", "--all"],
                Some(Auto),
                &["moai", "help", "--all"],
            ),
            (
                &["moai", "--color", "bogus", "update"],
                None,
                &["moai", "--color", "bogus", "update"],
            ),
            (
                &["moai", "--color=", "update"],
                None,
                &["moai", "--color=", "update"],
            ),
            (&["moai", "--color"], None, &["moai", "--color"]),
            (
                &["moai", "update", "--color", "never"],
                None,
                &["moai", "update", "--color", "never"],
            ),
            (&["moai"], None, &["moai"]),
        ] {
            assert_eq!(leading_color(&v(line)).map(|(c, _)| c), choice, "{line:?}");
            assert_eq!(without_leading_color(v(line)), v(rest), "{line:?}");
        }
        // Hook mode reads the stripped line: the hook word stays the hook word.
        assert!(hook_mode_argv(&without_leading_color(v(&[
            "moai",
            "--color",
            "never",
            "hook-receipt"
        ]))));
    }

    /// #2812 W3 AC-4, through the path `main` takes (`help::bin_name` + `help::configure`,
    /// #2802 S1; #3004 P1): Windows `moai.exe` and `moai-cli.exe` are judged like `moai` and
    /// `moai-cli` (the `.exe` never shows), help and usage errors name `moai` and are the same
    /// bytes for every name, and `--version` is the same build signature
    /// `moai <ver> (rust)` for every name. Windows paths are written with `/` so the test
    /// reads them the same on every OS.
    #[test]
    fn every_binary_name_renders_the_same_moai_help() {
        let render = |argv0: &'static str, args: &[&str]| -> (&'static str, String) {
            let bin = moai_cli::help::bin_name(argv0);
            let mut argv = vec![argv0];
            argv.extend_from_slice(args);
            // English whatever the terminal running the tests says (audit #2909 N1): this pins
            // the names, not the language.
            let out = match moai_cli::help::configure_in(
                Cli::command(),
                bin,
                moai_cli::BUILD_VERSION,
                false,
                moai_cli::ui_text::Lang::En,
            )
            .try_get_matches_from(argv)
            {
                Ok(_) => String::from("parsed"),
                Err(e) => e.render().to_string(),
            };
            (bin, out)
        };
        let names = [
            ("C:/Users/u/.moai/path/moai.exe", "moai"),
            ("C:/Users/u/.moai/path/moai-cli.exe", "moai"),
            ("/usr/local/bin/moai", "moai"),
            ("moai-cli", "moai"),
            ("/x/renamed-copy", "moai"),
        ];
        for args in [
            &["--help"][..],
            &["no-such-command"][..],
            &["claim-verify", "--help"][..],
            &["--version"][..],
        ] {
            let (_, first) = render(names[0].0, args);
            for (argv0, want) in names {
                let (bin, out) = render(argv0, args);
                assert_eq!(bin, want, "{argv0}");
                assert!(!out.contains(".exe"), "{argv0} {args:?}: {out}");
                if args == ["--version"] {
                    // Card C-67 S1: the signature line, then the line naming the build kind.
                    assert_eq!(
                        out.trim_end(),
                        format!("moai {}", moai_cli::LONG_VERSION),
                        "{argv0}"
                    );
                } else {
                    assert!(
                        out.contains(&format!("Usage: {bin} ")),
                        "{argv0} {args:?}: {out}"
                    );
                    assert!(!out.contains("moai-cli"), "{argv0} {args:?}: {out}");
                    assert_eq!(out, first, "{argv0} {args:?}");
                }
            }
        }
    }
    /// Raw-text subcommands outside the envelope (#2350); documented in interfaces.md.
    const RAW_OUTPUT: [&str; 5] = [
        "statusline",
        "pr-self-audit-check",
        "lane-env",
        "key-helper",
        "smoke",
    ];

    /// Card C-67 S1 (SPEC-20261117-headver-version AC-3): the build version is HeadVer
    /// `{head}.{yearweek}.{build}` — head from `HEADVER`, four yearweek digits, the
    /// `MOAI_LOCAL_BUILD` number or 0 — and `--version` adds a second line that says which kind
    /// of build it is; `-V` keeps the one line.
    #[test]
    fn version_flag_reports_the_headver_build() {
        let local = moai_cli::local_build::number(option_env!("MOAI_LOCAL_BUILD")).unwrap();
        // SPEC-20261117-headver-ci-number: a CI build carries `MOAI_BUILD_NUMBER` instead.
        let ci = moai_cli::local_build::number_of(
            moai_cli::local_build::CI_ENV,
            option_env!("MOAI_BUILD_NUMBER"),
        )
        .unwrap();
        // SPEC-20261125-headver-weekly-release: a release build carries its whole version in
        // `MOAI_RELEASE_VERSION`; every other build ends in `-dev`.
        let release = option_env!("MOAI_RELEASE_VERSION").filter(|v| !v.is_empty());
        let head = moai_cli::headver::parse_head(include_str!("../HEADVER")).unwrap();
        match release {
            Some(version) => assert_eq!(moai_cli::BUILD_VERSION, version),
            None => assert!(
                moai_cli::headver::is_dev(moai_cli::BUILD_VERSION),
                "{}",
                moai_cli::BUILD_VERSION
            ),
        }
        // A development build is `<head>.<yearweek>.<serial>-dev.<build>`; its number after
        // `-dev.` is the build number, and its third number is the `MOAI_DEV_SERIAL` of the build,
        // 0 without one (SPEC-20261212-dev-build-version).
        let dev_serial = moai_cli::local_build::serial(option_env!("MOAI_DEV_SERIAL"))
            .unwrap()
            .unwrap_or(0);
        let (numbers, build) = match moai_cli::BUILD_VERSION.split_once("-dev.") {
            Some((numbers, build)) => (numbers, Some(build)),
            None => (moai_cli::BUILD_VERSION, None),
        };
        let parts: Vec<&str> = numbers.split('.').collect();
        assert_eq!(parts.len(), 3, "{}", moai_cli::BUILD_VERSION);
        assert_eq!(parts[0], head.to_string());
        assert_eq!(parts[1].len(), 4, "{}", moai_cli::BUILD_VERSION);
        match release {
            Some(version) => {
                assert_eq!(parts[2], version.rsplit('.').next().unwrap());
                assert_eq!(build, None, "{}", moai_cli::BUILD_VERSION);
            }
            None => {
                assert_eq!(
                    parts[2],
                    dev_serial.to_string(),
                    "{}",
                    moai_cli::BUILD_VERSION
                );
                assert_eq!(
                    build,
                    Some(local.or(ci).unwrap_or(0).to_string().as_str()),
                    "{}",
                    moai_cli::BUILD_VERSION
                );
            }
        }
        // The earlier scheme's builds read as older.
        assert!(moai_cli::headver::is_newer(
            moai_cli::BUILD_VERSION,
            "2026.11.0-rc.1"
        ));
        // SPEC-20261208-package-version-v4: the second line names the package version, which
        // carries the head alone.
        assert!(
            moai_cli::BUILD_NOTE.contains(&format!("package {head}.0.0")),
            "{}",
            moai_cli::BUILD_NOTE
        );
        // `--version` prints the build version and the generation mark (#2790 R1).
        let signature = format!("{} (rust)", moai_cli::BUILD_VERSION);
        assert_eq!(Cli::command().get_version(), Some(signature.as_str()));
        assert_eq!(moai_cli::VERSION_SIGNATURE, signature);
        let long = format!("{signature}\n{}", moai_cli::BUILD_NOTE);
        assert_eq!(Cli::command().get_long_version(), Some(long.as_str()));
        assert_eq!(moai_cli::LONG_VERSION, long);
        let kind = match (release, local, ci) {
            (Some(version), _, _) => format!(
                "release build {} (MOAI_RELEASE_VERSION), built ",
                version.rsplit('.').next().unwrap()
            ),
            (None, Some(n), _) => format!("local build {n} (MOAI_LOCAL_BUILD), built "),
            (None, None, Some(n)) => format!("CI build {n} (MOAI_BUILD_NUMBER), built "),
            (None, None, None) => {
                "unnumbered build (no MOAI_LOCAL_BUILD or MOAI_BUILD_NUMBER), built ".to_string()
            }
        };
        assert!(
            moai_cli::BUILD_NOTE.starts_with(&kind),
            "{}",
            moai_cli::BUILD_NOTE
        );
    }

    /// Every clap subcommand word names exactly one operation through `operation` (#2254): a
    /// word whose required arguments cannot be filled, or two words with one name, fail here.
    /// `MOAI_DUMP_OPERATIONS=1` prints the `word operation` pairs (the before/after diff).
    #[test]
    fn every_subcommand_word_maps_to_one_operation() {
        let mut seen = std::collections::BTreeMap::new();
        let cli = Cli::command();
        for sub in cli.get_subcommands() {
            let word = sub.get_name();
            if word == "help" {
                continue;
            }
            let op = operation_of(word);
            if LAUNCHERS.contains(&word) {
                assert_eq!(op, None, "{word} is a launcher");
                continue;
            }
            if RAW_OUTPUT.contains(&word) {
                assert_eq!(op, None, "{word} prints raw text, not the envelope");
                continue;
            }
            let op = op.unwrap_or_else(|| panic!("{word} maps to no operation"));
            if let Some(other) = seen.insert(op, word) {
                panic!("{word} and {other} share {op}");
            }
        }
        // Every non-launcher word was counted once: no hand-kept total to bump.
        let words = cli
            .get_subcommands()
            .filter(|s| s.get_name() != "help")
            .count();
        assert_eq!(seen.len() + LAUNCHERS.len() + RAW_OUTPUT.len(), words);
        if std::env::var_os("MOAI_DUMP_OPERATIONS").is_some() {
            let mut pairs: Vec<_> = seen.iter().map(|(op, w)| format!("{w} {op}")).collect();
            pairs.sort();
            println!("{}", pairs.join("\n"));
        }
    }

    #[test]
    fn a_word_that_is_no_subcommand_has_no_operation() {
        for word in ["", "nope", "package", "package.inspect", "--help"] {
            assert_eq!(operation_of(word), None, "{word:?}");
        }
    }
}

#[cfg(test)]
mod help_rules {
    //! #2802 S1 (design #2799 D2 sections 9 and 11): the people-facing help layout and its
    //! static rules. Each rule still in progress has a `*_DONE` list that must equal the set of commands
    //! meeting it exactly, so every later S1 pull request moves names in and none can slip back;
    //! a rule every command meets is checked for all (the one-line about since S1b).
    use super::Cli;
    use clap::{CommandFactory, FromArgMatches};
    use std::collections::BTreeSet;

    fn words() -> Vec<String> {
        Cli::command()
            .get_subcommands()
            // The hidden internal commands (the scheduled check child,
            // SPEC-20261204-auto-install-update) are none of the people's command list; the
            // table rule and its guard below still hold them to their hiding.
            .filter(|s| !s.is_hide_set())
            .map(|s| s.get_name().to_string())
            .filter(|w| w != "help")
            .collect()
    }

    /// D2 section 9: an upper-case verb phrase, no closing period, at most 60 characters, no
    /// Issue number and no backtick.
    fn about_ok(about: &str) -> bool {
        about.chars().count() <= 60
            && about.chars().next().is_some_and(char::is_uppercase)
            && !about.ends_with('.')
            && !about.contains('#')
            && !about.contains('`')
    }

    /// #2824 re-audit B2: the rule itself at its edges. clap drops a doc comment's closing
    /// period, so the period case is reachable only by calling the rule directly.
    #[test]
    fn the_one_line_rule_holds_at_its_edges() {
        let sixty = format!("A{}", "b".repeat(59));
        assert_eq!(sixty.chars().count(), 60);
        assert!(about_ok(&sixty));
        assert!(!about_ok(&format!("{sixty}c")), "61 characters");
        // Characters, not bytes: 60 Hangul syllables are 180 bytes.
        assert!(about_ok(&format!("A{}", "가".repeat(59))));
        assert!(about_ok("Show the installed MoAI binaries"));
        for off in [
            "Show the installed MoAI binaries.",
            "show the installed MoAI binaries",
            "Show the binaries (#2802)",
            "Show the `moai` binaries",
            "",
        ] {
            assert!(!about_ok(off), "{off:?}");
        }
    }

    fn meeting(rule: impl Fn(&clap::Command) -> bool) -> BTreeSet<String> {
        let cli = Cli::command();
        cli.get_subcommands()
            .filter(|s| s.get_name() != "help")
            .filter(|s| rule(s))
            .map(|s| s.get_name().to_string())
            .collect()
    }

    #[test]
    fn help_table_names_every_command_once() {
        let mut listed = Vec::new();
        for g in moai_cli::help::GROUPS {
            listed.extend(g.commands.iter().map(|(w, _)| w.to_string()));
        }
        let unique: BTreeSet<_> = listed.iter().cloned().collect();
        assert_eq!(unique.len(), listed.len(), "a command is listed twice");
        let all: BTreeSet<_> = words().into_iter().collect();
        assert_eq!(unique, all, "the help table and the command list differ");
        // The guard for the hidden ones: a hidden internal command never renders in the
        // help people see (SPEC-20261204-auto-install-update `auto-update-check`).
        let text =
            moai_cli::help::configure(Cli::command(), "moai", moai_cli::BUILD_VERSION, false)
                .render_help()
                .to_string();
        for s in Cli::command().get_subcommands().filter(|s| s.is_hide_set()) {
            assert!(
                !text.contains(s.get_name()),
                "{} is hidden but renders in help",
                s.get_name()
            );
        }
    }

    /// Every command's one-line about follows the rule (#2802 S1b; S1a listed the root 30).
    #[test]
    fn every_one_line_about_follows_the_rule() {
        let ok = meeting(|s| about_ok(&s.get_about().map(|a| a.to_string()).unwrap_or_default()));
        let all: BTreeSet<String> = words().into_iter().collect();
        let off: Vec<_> = all.difference(&ok).collect();
        assert!(off.is_empty(), "abouts off the rule: {off:?}");
    }

    /// Every shown argument and option has a description in the help people see (#2802 S1d;
    /// S1a listed the 50 commands complete at its base).
    #[test]
    fn every_argument_is_described() {
        let cli = configured();
        let mut blank = Vec::new();
        for s in cli.get_subcommands().filter(|s| s.get_name() != "help") {
            for a in s.get_arguments() {
                if a.is_hide_set() || matches!(a.get_id().as_str(), "help" | "version") {
                    continue;
                }
                if a.get_help().is_none() && a.get_long_help().is_none() {
                    blank.push(format!("{} {}", s.get_name(), a.get_id()));
                }
            }
        }
        assert!(
            blank.is_empty(),
            "arguments without a description: {blank:?}"
        );
    }

    /// Every row of the argument tables fills an argument the source leaves blank: a row for a
    /// renamed command or argument, or one a doc comment already covers, fails here.
    #[test]
    fn argument_help_rows_fill_real_blanks() {
        use moai_cli::help::{ARG_HELP, ARG_HELP_FOR};
        let cli = Cli::command();
        let blank = |cmd: &str, id: &str| {
            cli.find_subcommand(cmd).is_some_and(|s| {
                s.get_arguments().any(|a| {
                    a.get_id().as_str() == id
                        && a.get_help().is_none()
                        && a.get_long_help().is_none()
                })
            })
        };
        let mut rows = BTreeSet::new();
        for (cmd, id, text) in ARG_HELP_FOR {
            assert!(rows.insert((cmd, id)), "{cmd} {id} is listed twice");
            assert!(blank(cmd, id), "{cmd} {id} is not a blank argument");
            assert!(
                !text.is_empty() && !text.ends_with('.'),
                "{cmd} {id}: {text:?}"
            );
        }
        for (id, text) in ARG_HELP {
            let used = cli
                .get_subcommands()
                .any(|s| !rows.contains(&(&s.get_name(), id)) && blank(s.get_name(), id));
            assert!(used, "generic {id} fills no blank argument");
            assert!(!text.is_empty() && !text.ends_with('.'), "{id}: {text:?}");
        }
    }

    /// The command as people see it: the layout `main` parses with (examples attached), in
    /// English whatever the terminal running the tests says (audit #2909 N1).
    fn configured() -> clap::Command {
        moai_cli::help::configure_in(
            Cli::command(),
            "moai",
            moai_cli::BUILD_VERSION,
            false,
            moai_cli::ui_text::Lang::En,
        )
    }

    /// S6e-2 (#2825): on a Korean terminal every command of the groups moved so far has a Korean
    /// about, a Korean long about when it has an English one, and a Korean help on every
    /// argument but the help flag — a new argument without its Korean line fails here.
    #[test]
    fn the_moved_groups_read_korean_in_their_help() {
        let hangul = |t: &str| t.chars().any(|c| ('가'..='힣').contains(&c));
        let english = configured();
        let mut korean = moai_cli::help::configure_in(
            Cli::command(),
            "moai",
            moai_cli::BUILD_VERSION,
            false,
            moai_cli::ui_text::Lang::Ko,
        );
        korean.build();
        let mut seen = 0;
        for group in moai_cli::help::KOREAN_GROUPS {
            let g = moai_cli::help::GROUPS
                .iter()
                .find(|g| g.heading == *group)
                .unwrap_or_else(|| panic!("{group}"));
            for (word, _) in g.commands.iter().filter(|(_, root)| *root) {
                let ko = korean.find_subcommand(word).unwrap();
                let en = english.find_subcommand(word).unwrap();
                let about = ko.get_about().map(|a| a.to_string()).unwrap_or_default();
                assert!(hangul(&about), "{word} about: {about:?}");
                if en.get_long_about().is_some() {
                    let long = ko
                        .get_long_about()
                        .map(|a| a.to_string())
                        .unwrap_or_default();
                    assert!(hangul(&long), "{word} long about: {long:?}");
                }
                // A hidden argument (a test seam such as `--now-unix`) shows in no help.
                for arg in ko
                    .get_arguments()
                    .filter(|a| a.get_id() != "help" && !a.is_hide_set())
                {
                    let help = arg.get_help().map(|h| h.to_string()).unwrap_or_default();
                    assert!(hangul(&help), "{word} {}: {help:?}", arg.get_id());
                }
                seen += 1;
            }
            // The slice boundary (mutation P5): the group's commands outside the root list
            // keep their own texts until their slice.
            for (word, _) in g.commands.iter().filter(|(_, root)| !*root) {
                let ko = korean.find_subcommand(word).unwrap();
                let en = english.find_subcommand(word).unwrap();
                assert_eq!(ko.get_about(), en.get_about(), "{word}");
                for arg in ko.get_arguments().filter(|a| a.get_id() != "help") {
                    let help = arg.get_help().map(|h| h.to_string()).unwrap_or_default();
                    assert!(!hangul(&help), "{word} {}: {help:?}", arg.get_id());
                }
            }
        }
        assert!(seen >= 5, "{seen}");
    }

    /// SPEC-20261118-launcher-agent-entry AC-6: the Korean texts of the launchers (unused while
    /// the CLI prints English only, #2825 R1, but kept in step with the English) name the entry
    /// commands of the two roles in the long about of each launcher and no retired spelling. The
    /// launchers have the two role flags again (SPEC-20261125-agent-team-session-names REQ-13).
    #[test]
    fn the_korean_launcher_help_names_the_entry_command() {
        let mut korean = moai_cli::help::configure_in(
            Cli::command(),
            "moai",
            moai_cli::BUILD_VERSION,
            false,
            moai_cli::ui_text::Lang::Ko,
        );
        korean.build();
        let flat = |t: Option<&clap::builder::StyledStr>| {
            let text = t.map(|h| h.to_string()).unwrap_or_default();
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        for host in ["cc", "glm"] {
            let cmd = korean.find_subcommand(host).unwrap();
            for id in ["leader", "agent"] {
                assert!(
                    cmd.get_arguments().any(|a| a.get_id() == id),
                    "{host} lacks the `{id}` argument"
                );
            }
            let about = flat(cmd.get_long_about());
            assert!(!about.contains("--mode-"), "{host} long about: {about}");
            assert!(!about.contains("/moai work"), "{host} long about: {about}");
            for want in [
                "`/moai agent`",
                "`/moai leader`",
                "`--name`",
                "`-l`",
                "`-a`",
            ] {
                assert!(
                    about.contains(want),
                    "{host} long about lacks {want}: {about}"
                );
            }
        }
    }

    /// Every command's `--help` carries an `Examples:` section (#2802 S1c). A hidden
    /// internal command renders no help, so it holds no examples
    /// (SPEC-20261204-auto-install-update).
    #[test]
    fn every_command_has_examples() {
        let cmd = configured();
        let missing: Vec<_> = cmd
            .get_subcommands()
            .filter(|s| !s.is_hide_set())
            .filter(|s| s.get_name() != "help")
            .filter(|s| {
                !s.get_after_long_help()
                    .is_some_and(|t| t.to_string().starts_with("Examples:\n  moai "))
            })
            .map(|s| s.get_name().to_string())
            .collect();
        assert!(missing.is_empty(), "no examples: {missing:?}");
    }

    /// Each example names its own command or that command's pair, holds one to three lines,
    /// and parses with this binary's command line (` < file` is standard input, not an
    /// argument).
    #[test]
    fn every_example_parses() {
        let mut failed = Vec::new();
        for (word, examples) in moai_cli::help::EXAMPLES {
            assert!(
                (1..=3).contains(&examples.len()),
                "{word}: {} examples",
                examples.len()
            );
            for example in *examples {
                // A usage placeholder such as `[PROJECT]` would parse as a value; examples
                // carry real values or `<…>` placeholders only.
                assert!(
                    !example.contains('[') && !example.contains(']'),
                    "{word}: `{example}`"
                );
                let args = example.split(" < ").next().unwrap();
                let argv: Vec<&str> = std::iter::once("moai")
                    .chain(args.split_whitespace())
                    .collect();
                let parsed = configured()
                    .try_get_matches_from(&argv)
                    .map_err(|e| e.kind())
                    .and_then(|m| Cli::from_arg_matches(&m).map_err(|e| e.kind()));
                if let Err(kind) = parsed {
                    failed.push(format!("{word}: `{example}` -> {kind:?}"));
                }
            }
        }
        assert!(
            failed.is_empty(),
            "examples that do not parse:\n{}",
            failed.join("\n")
        );
    }

    /// C-1112 (SPEC-20261216-cli-help-complete), the wording of SPEC-20261226-glm-key-random-share:
    /// the named-key share shows where people read it — the examples of `key-set`, `key-use` and
    /// the launchers, and the `--key` help both launchers render. The examples carry key names
    /// only, never a value (REQ-5).
    #[test]
    fn key_examples_show_the_named_rotation() {
        let examples = |word: &str| {
            moai_cli::help::EXAMPLES
                .iter()
                .find(|(w, _)| *w == word)
                .map(|(_, e)| *e)
                .unwrap_or_else(|| panic!("{word} holds no examples"))
        };
        assert_eq!(
            examples("key-set"),
            &[
                "key-set glm < key.txt",
                "key-set glm --name glm-1 --prompt",
                "key-set glm --name glm-2 --prompt",
            ]
        );
        assert_eq!(
            examples("key-use"),
            &[
                "key-use glm work",
                "key-use glm glm-1,glm-2",
                "key-use glm --clear",
            ]
        );
        assert_eq!(examples("glm"), &["glm", "glm -a", "glm --key glm-2 -a"]);
        assert_eq!(examples("cc"), &["cc", "cc --name lane-1", "cc -r"]);
        let cli = configured();
        for host in ["cc", "glm"] {
            let help = cli
                .find_subcommand(host)
                .unwrap_or_else(|| panic!("{host}"))
                .get_arguments()
                .find(|a| a.get_id().as_str() == "key")
                .unwrap_or_else(|| panic!("{host} holds no --key"))
                .get_help()
                .unwrap()
                .to_string();
            assert!(help.contains("bound list"), "{host}: {help}");
            assert!(help.contains("uniformly at random"), "{host}: {help}");
            assert!(help.contains("running session"), "{host}: {help}");
            assert!(help.contains("refuses"), "{host}: {help}");
        }
    }

    /// #3004 P1 AC-5: every command the root help names — the first steps and the examples —
    /// is a real command of this build, parses with the arguments shown, and is one of the root
    /// commands the list below it shows. A command removed or renamed breaks this test, not a
    /// person's first minute. A step starting with `/` is typed inside the session; the only
    /// one is `/moai project`, which is the skill's route (`skills/moai/SKILL.md`).
    #[test]
    fn the_getting_started_and_example_commands_exist() {
        let tree = Cli::command();
        let mut slash = Vec::new();
        let mut shell = 0;
        for (text, about) in moai_cli::help::GETTING_STARTED
            .iter()
            .chain(moai_cli::help::ROOT_EXAMPLES.iter())
        {
            assert!(!about.is_empty(), "{text}: no description");
            if text.starts_with('/') {
                slash.push(*text);
                continue;
            }
            shell += 1;
            let words: Vec<&str> = text.split_whitespace().collect();
            let word = words[0];
            assert!(
                tree.find_subcommand(word).is_some(),
                "`moai {text}`: `{word}` is no command of this build"
            );
            assert!(
                moai_cli::help::ENGLISH_ROOT.contains(&word),
                "`moai {word}` is not a root command"
            );
            let argv: Vec<&str> = std::iter::once("moai").chain(words).collect();
            let parsed = configured()
                .try_get_matches_from(&argv)
                .map_err(|e| e.kind())
                .and_then(|m| Cli::from_arg_matches(&m).map(|_| ()).map_err(|e| e.kind()));
            assert_eq!(parsed, Ok(()), "`moai {text}` does not parse");
        }
        assert_eq!(slash, ["/moai project"]);
        assert!(shell >= 5, "{shell} shell commands");
    }

    /// Attaching the examples keeps the commands in their declared order (#2839 audit N1).
    #[test]
    fn configure_keeps_the_command_order() {
        let names = |c: &clap::Command| {
            c.get_subcommands()
                .map(|s| s.get_name().to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&configured()), names(&Cli::command()));
    }

    /// Flags that make a command take its input from the terminal instead of standard input
    /// (`key-set --prompt`, card C-54 S1).
    const TERMINAL_INPUT_FLAGS: [&str; 1] = ["--prompt"];

    /// Whether the example carries one of [`TERMINAL_INPUT_FLAGS`]. Such an example must not
    /// have ` < file`: the command refuses a standard input that is not a terminal.
    fn example_reads_terminal(example: &str) -> bool {
        example
            .split_whitespace()
            .any(|word| TERMINAL_INPUT_FLAGS.contains(&word))
    }

    /// The exception to the stdin rule is by flag, as a whole word, and only for a flag the
    /// example's command really has.
    #[test]
    fn a_terminal_input_example_is_told_by_its_flag() {
        for (example, wants) in [
            ("key-set glm --prompt", true),
            ("key-set glm --shared --prompt", true),
            ("key-set glm < key.txt", false),
            ("key-set glm --prompted", false),
            ("key-set prompt", false),
            ("statusline < status.json", false),
        ] {
            assert_eq!(example_reads_terminal(example), wants, "{example}");
        }
        let mut seen = 0;
        for (_, examples) in moai_cli::help::EXAMPLES {
            for example in examples.iter().filter(|e| example_reads_terminal(e)) {
                seen += 1;
                let word = example.split_whitespace().next().unwrap();
                let command = Cli::command();
                let sub = command.find_subcommand(word).unwrap();
                for flag in TERMINAL_INPUT_FLAGS {
                    if example.split_whitespace().any(|w| w == flag) {
                        assert!(
                            sub.get_arguments()
                                .any(|a| a.get_long() == flag.strip_prefix("--")),
                            "`{example}`: {word} has no {flag}"
                        );
                    }
                }
                assert!(!example.contains(" < "), "`{example}` reads the terminal");
            }
        }
        assert!(seen >= 1, "no example shows a terminal input flag");
    }

    /// Commands `main` answers before the internal dispatch; each reads standard input there
    /// (`statusline`, `pr-self-audit-check` and `hook_dispatch_main`).
    const READ_BEFORE_DISPATCH: [&str; 3] = ["hook-dispatch", "pr-self-audit-check", "statusline"];

    /// Source text that reads standard input: a typed request or plan, or `stdin()` used for
    /// more than asking whether it is a terminal.
    fn reads_stdin(text: &str) -> bool {
        text.contains("input::<")
            || text.contains("input()")
            || text.contains("plan_input")
            || text
                .match_indices("stdin()")
                .any(|(i, m)| !text[i + m.len()..].trim_start().starts_with(".is_terminal"))
    }

    /// The match arms `<prefix><Variant>` of `code`: the variant in kebab case and the arm's
    /// first and one-past-last line. An arm runs until the next arm at its indent or a line
    /// indented less.
    fn match_arms(code: &str, prefix: &str) -> Vec<(String, usize, usize)> {
        let lines: Vec<&str> = code.lines().collect();
        let indent = |l: &str| l.len() - l.trim_start().len();
        let kebab = |v: &str| {
            let mut out = String::new();
            for (i, ch) in v.chars().enumerate() {
                if ch.is_uppercase() && i > 0 {
                    out.push('-');
                }
                out.push(ch.to_ascii_lowercase());
            }
            out
        };
        let mut arms = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let Some(rest) = line.trim_start().strip_prefix(prefix) else {
                continue;
            };
            let variant: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
            let after = rest[variant.len()..].trim_start();
            if variant.is_empty() || !["{", "(", "=>"].iter().any(|p| after.starts_with(p)) {
                continue;
            }
            let depth = indent(line);
            let end = (i + 1..lines.len())
                .find(|&j| {
                    let l = lines[j];
                    !l.trim().is_empty()
                        && (indent(l) < depth
                            || (indent(l) == depth && l.trim_start().starts_with(prefix)))
                })
                .unwrap_or(lines.len());
            arms.push((kebab(&variant), i, end));
        }
        arms
    }

    /// What one `src/ops` file says about standard input. A file whose `Action::<Variant>` arms
    /// hold every read is decided per action: `Some(actions that read)`. Any other file that
    /// reads is decided as a whole: `None` (also when a read sits outside the arms, in a helper
    /// function for example, so a read cannot be moved out of sight of the rule). A file that
    /// reads nothing is `Some(empty)`.
    fn ops_file_stdin(text: &str) -> Option<BTreeSet<String>> {
        if !reads_stdin(text) {
            return Some(BTreeSet::new());
        }
        let lines: Vec<&str> = text.lines().collect();
        let mut actions = BTreeSet::new();
        let mut outside = vec![true; lines.len()];
        for (action, start, end) in match_arms(text, "Action::") {
            if reads_stdin(&lines[start..end].join("\n")) {
                actions.insert(action);
                outside[start..end].iter_mut().for_each(|o| *o = false);
            }
        }
        let rest: Vec<&str> = lines
            .iter()
            .zip(&outside)
            .filter_map(|(l, out)| out.then_some(*l))
            .collect();
        (!actions.is_empty() && !reads_stdin(&rest.join("\n"))).then_some(actions)
    }

    /// Actions that git or another program runs and nobody types: they read standard input but
    /// have no help example, because the example slots of a command are for what people type.
    /// `(command word, action, why)`; the stdin rule still checks every example that exists.
    const MACHINE_RUN: [(&str, &str, &str); 1] = [(
        "card",
        "guard",
        "git's reference-transaction hook runs it with the transaction on standard input",
    )];

    /// An operation decided per action, and its actions that read standard input.
    type ActionReads = std::collections::BTreeMap<String, BTreeSet<String>>;

    /// The commands whose handling reads standard input, from the source: each
    /// `Command::<Variant>` match arm before the first test module, and each `src/ops` file.
    /// An operation with nested actions that is decided per action ([`ops_file_stdin`]) is not
    /// in the first set; it is in the second, as `word -> the actions that read`.
    fn commands_reading_stdin() -> (BTreeSet<String>, ActionReads) {
        let source = include_str!("main.rs");
        let code = &source[..source.find("\n#[cfg(test)]").unwrap()];
        let lines: Vec<&str> = code.lines().collect();
        let mut reads = BTreeSet::new();
        for (variant, start, end) in match_arms(code, "Command::") {
            if reads_stdin(&lines[start..end].join("\n")) {
                reads.insert(variant);
            }
        }
        let mut per_action = ActionReads::new();
        let ops = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ops");
        for entry in std::fs::read_dir(ops).unwrap() {
            let path = entry.unwrap().path();
            let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
            if stem == "mod" {
                continue;
            }
            let word = stem.replace('_', "-");
            match ops_file_stdin(&std::fs::read_to_string(&path).unwrap()) {
                None => {
                    reads.insert(word);
                }
                Some(actions) if actions.is_empty() => {}
                Some(actions) => {
                    per_action.insert(word, actions);
                }
            }
        }
        (reads, per_action)
    }

    /// Whether the example's command reads standard input: by its word, or by its word and
    /// action for an operation decided per action.
    fn example_reads_stdin(
        example: &str,
        reads: &BTreeSet<String>,
        per_action: &ActionReads,
    ) -> bool {
        let mut words = example.split_whitespace();
        let word = words.next().unwrap();
        match per_action.get(word) {
            Some(actions) => words.next().is_some_and(|action| actions.contains(action)),
            None => reads.contains(word) || READ_BEFORE_DISPATCH.contains(&word),
        }
    }

    /// An example carries ` < file` exactly when the command it runs reads standard input, so
    /// an example typed as written gets its input (#2839 audit B1: ten typed-request commands
    /// lacked it). One exception: an example with a terminal input flag
    /// ([`example_reads_terminal`]) never carries it.
    #[test]
    fn stdin_examples_match_the_commands_that_read_stdin() {
        let (reads, per_action) = commands_reading_stdin();
        for word in READ_BEFORE_DISPATCH {
            assert!(
                !reads.contains(word),
                "{word} is found by the scan; drop it from the list"
            );
        }
        let mut off = Vec::new();
        let mut shown: BTreeSet<(String, String)> = BTreeSet::new();
        for (_, examples) in moai_cli::help::EXAMPLES {
            for example in *examples {
                if example_reads_terminal(example) {
                    // Read from the terminal, not from standard input: no ` < file`.
                    if example.contains(" < ") {
                        off.push(format!("`{example}` (reads the terminal)"));
                    }
                    continue;
                }
                let wants = example_reads_stdin(example, &reads, &per_action);
                if example.contains(" < ") != wants {
                    off.push(format!("`{example}` (reads stdin: {wants})"));
                }
                let mut words = example.split_whitespace();
                if let (Some(word), Some(action)) = (words.next(), words.next()) {
                    shown.insert((word.to_string(), action.to_string()));
                }
            }
        }
        assert!(
            off.is_empty(),
            "examples off the stdin rule:\n{}",
            off.join("\n")
        );
        // An action that reads standard input has an example that shows it, so the ` < file`
        // form is on the help page of its command.
        // The list holds only actions that really read standard input, each with its reason.
        for (word, action, why) in MACHINE_RUN {
            assert!(
                per_action.get(word).is_some_and(|a| a.contains(action)) && !why.is_empty(),
                "`{word} {action}` is listed as machine-run but does not read standard input"
            );
        }
        for (word, actions) in &per_action {
            for action in actions {
                if MACHINE_RUN.iter().any(|(w, a, _)| w == word && a == action) {
                    continue;
                }
                assert!(
                    shown.contains(&(word.clone(), action.clone())),
                    "`{word} {action}` reads standard input and has no example in help::EXAMPLES"
                );
            }
        }
    }

    /// `card` is decided per action: `note` and `guard` (the hook's transaction) read standard
    /// input, the other actions do not.
    #[test]
    fn card_reads_stdin_for_note_and_guard_only() {
        let (reads, per_action) = commands_reading_stdin();
        assert!(!reads.contains("card"), "card is decided per action");
        let readers: BTreeSet<String> = ["guard".to_string(), "note".to_string()].into();
        assert_eq!(per_action.get("card"), Some(&readers));
        for (example, wants) in [
            ("card note C-1 --kind report --project . < note.md", true),
            ("card guard prepared < transaction.txt", true),
            ("card guard committed", true),
            ("card note C-1 --kind report", true),
            ("card take C-1 --project .", false),
            ("card add --title t", false),
            ("card", false),
            ("labels-apply . < plan.json", true),
            ("statusline < status.json", true),
            ("ledger-status .", false),
        ] {
            assert_eq!(
                example_reads_stdin(example, &reads, &per_action),
                wants,
                "{example}"
            );
        }
    }

    /// The per-action decision cannot be used to hide a read: a read outside the reading arms
    /// (a helper function, another function of the file) makes the whole operation read.
    #[test]
    fn an_ops_file_is_decided_per_action_only_when_every_read_is_in_an_arm() {
        let arms = "fn run(a: Action) {\n    match a {\n        Action::List { x } => list(x),\n        \
                    Action::Note { y } => {\n            let t = read(std::io::stdin().lock());\n            \
                    note(y, t)\n        }\n        Action::LongName => long(),\n    }\n}\n";
        let note: BTreeSet<String> = ["note".to_string()].into();
        assert_eq!(ops_file_stdin(arms), Some(note));
        // The same read moved into a helper: the whole file reads.
        let helper = "fn text() -> T { read(std::io::stdin().lock()) }\nfn run(a: Action) {\n    \
                      match a {\n        Action::List { x } => list(x),\n        \
                      Action::Note { y } => note(y, text()),\n    }\n}\n";
        assert_eq!(ops_file_stdin(helper), None);
        // A read in an arm and one more outside it: still the whole file.
        let both = format!("{arms}fn extra() {{ let _ = std::io::stdin().lock(); }}\n");
        assert_eq!(ops_file_stdin(&both), None);
        // No nested actions: the whole file, as before.
        assert_eq!(
            ops_file_stdin("pub fn run() { let r = plan_input(); }\n"),
            None
        );
        // Nothing read; asking whether stdin is a terminal is not a read.
        assert_eq!(
            ops_file_stdin("fn run() { let t = std::io::stdin().is_terminal(); }\n"),
            Some(BTreeSet::new())
        );
        // Two reading arms are both named, in kebab case.
        let two = "    match a {\n        Action::Note { y } => f(input::<N>()),\n        \
                   Action::LongName => g(plan_input()),\n        Action::List => h(),\n    }\n";
        let names: BTreeSet<String> = ["long-name".to_string(), "note".to_string()].into();
        assert_eq!(ops_file_stdin(two), Some(names));
    }

    /// The grouped list goes into clap's help template, where `{name}` is a tag; no about may
    /// carry one of clap's tags (an unknown `{…}` is printed as it is).
    #[test]
    fn help_text_has_no_template_braces() {
        const TAGS: [&str; 12] = [
            "{name}",
            "{bin}",
            "{version}",
            "{author}",
            "{about}",
            "{usage}",
            "{usage-heading}",
            "{all-args}",
            "{options}",
            "{positionals}",
            "{subcommands}",
            "{after-help}",
        ];
        for s in Cli::command().get_subcommands() {
            let about = s.get_about().map(|a| a.to_string()).unwrap_or_default();
            for tag in TAGS {
                assert!(!about.contains(tag), "{}: {tag}", s.get_name());
            }
        }
    }
}
