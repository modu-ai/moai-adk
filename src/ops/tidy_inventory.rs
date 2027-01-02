//! `tidy-inventory` (SPEC-20261124-home-tidy-slice2): list every entry of the home moai folder
//! with a class. Reads only; the logic is `moai_cli::tidy`.

use std::path::PathBuf;

/// List every entry of the home moai folder with its class
///
/// List every top-level entry of `<HOME>/.moai` with its class (`owned_live`, `owned_stale`,
/// `retired_tool`, `other_product`, `unknown` or `protected`), what the HOME name table says it
/// is for, its size, newest change and the reason, and one row per folder kind that grows
/// (reports, logs, evidence, worktrees, build, receipts) with its count, size and the thresholds
/// it passes. Without `--measure`, worktrees, build and the other folders that are no candidate
/// kind are read at their top level only: one with a folder inside has no size (`measured` is
/// false, `bytes` is empty and `seen_bytes` is what was read), and its dates are of what was
/// read (`newest_seen_only`; its kind row has `seen_oldest` and `seen_newest`). The files under
/// `reports` that do not belong there (code, names that look like keys, large run logs, files
/// outside a project folder) are counted with up to five example paths. A key, a credential, a
/// secret folder (the key vault among them), a link or a special file is listed by its own
/// directory data only and never entered, opened or followed.
///
/// Writes nothing.
#[derive(clap::Args)]
pub struct Args {
    /// User home root whose `.moai` folder is inspected.
    home: PathBuf,
    /// Override one threshold, `<kind>.<field>=<value>` (repeat for more), for example
    /// `reports.max_files=500`.
    #[arg(long = "threshold", value_name = "KIND.FIELD=VALUE")]
    threshold: Vec<String>,
    /// Measure this memory index file (`MEMORY.md`): lines, bytes and its share of the host's
    /// load cap (repeat for more). The file is only read.
    #[arg(long = "memory-index", value_name = "PATH")]
    memory_index: Vec<PathBuf>,
    /// Entries visited below one top-level entry before its size is reported as `over_limit`.
    #[arg(long, default_value_t = moai_cli::tidy::DEFAULT_ENTRY_LIMIT)]
    entry_limit: usize,
    /// Seconds the whole run may take before the remaining sizes are reported as `over_limit`.
    #[arg(long, default_value_t = moai_cli::tidy::DEFAULT_TIME_LIMIT_SECS)]
    time_limit_secs: u64,
    /// Walk every folder to its full depth to measure its size. The time limit is then shared
    /// between the entries, and a folder it stops stays unmeasured. Links are not followed.
    #[arg(long)]
    measure: bool,
}

pub const OPERATION: &str = "tidy.inventory";

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    let mut opts = moai_cli::tidy::Options::new(
        &args.threshold,
        args.memory_index,
        args.entry_limit,
        args.time_limit_secs,
    )?;
    opts.measure = args.measure;
    moai_cli::tidy::run_inventory(&args.home, &opts)
}
