//! Issue #2677 (AC-1, AC-2): a machine-wide limit on concurrent heavy runs — the product port
//! of the repository tool `tools/heavy_check_slot.py` (#2491), which was removed with the
//! repository's Python tools; the folder, file names and lock stay the ones it used.
//!
//! `heavy-slot-acquire [--max N] --name LANE [--dir DIR] -- COMMAND…` waits for one of N slots,
//! runs COMMAND and returns COMMAND's exit code (128 + the signal number when it ends on a
//! signal; 124 when the run passes `--time-limit` and is ended with its process group). A
//! slot is a file `slot-<i>` with an exclusive `flock` (std `File::try_lock`); the
//! open file is handed to COMMAND, so a nested caller in COMMAND can reuse the slot. The
//! holder unlocks the slot when the holder ends (SPEC-20261125-heavy-slot-release-on-exit):
//! `flock(LOCK_UN)` on the holder's own open file description frees the slot for every
//! descriptor that shares it, so a child or descendant of COMMAND that outlives it (a
//! background process, a test child) and still has the file open no longer keeps the slot. A
//! caller that only reuses an inherited slot never unlocks the outer holder's slot. A holder
//! killed by SIGKILL cannot unlock, and its slot file is never edited or deleted by hand:
//! the next caller that could take the slot ends the dead holder's leftover run for it and
//! then takes the slot back. The processes ended are the ones that have the slot file open
//! (`holders`) and the run's recorded process group (`pgid`, the group the command led —
//! TERM, then KILL after a short grace), which reaches members that hold no descriptor; a
//! descendant that escaped the group with `setsid` is not covered. When the sources cannot
//! say who has the file open (`unavailable` — which is not "nobody"), nothing is ended and
//! the caller keeps waiting. A nested caller that still runs under a SIGKILLed outer holder
//! is ended with the rest: the whole run belongs to the dead holder, and its slot is taken
//! back with it. `status` then lists the slot with the wrapper's recorded pid,
//! which is dead. Each `held` entry of `status` says so (`alive`: true, false, or null when
//! the record names no process); for a dead pid it also lists the processes that have the slot
//! file open (`holders`, `pid` and `comm`, from `/proc` or `lsof`; `unavailable` with
//! `holders` null is not "nobody"), carries one `warning` line naming the slot, the dead pid
//! and those processes, and the same line is in the top-level `warnings` array (empty when no
//! slot has one). That is the list of processes with the file open, not a proof of who owns
//! the lock. The Python twin has no `alive` or `holders`. A waiter holds `waiting/<ns>-<pid>-<max>` (its own `--max` last), and
//! its place is its rank among live waiters by name. Waiters start in arrival order
//! (SPEC-20261122-check-affected-one-slot REQ-4): every caller first creates and locks its own
//! waiting file. On each look it lists the free slots of the whole folder (the machine's slot
//! count of `limits.json`; the `--short` folder has none and uses the caller's `--max`, at most
//! [`SHORT_MAX_SLOTS`]), lowest first, and
//! gives away one of them to every live (locked) waiter that arrived earlier and can use one of
//! those left — the highest it can use, which is the slot that waiter takes itself; a waiting file
//! without a `<max>` (the Python twin, an older build) can use any slot. The `<max>` of a waiting
//! file is the end of the range its caller may take: with two or more slots on the machine, the
//! top slot is kept for the landing (`check affected --full` of the registered leader, and the
//! wide check of `card land-batch`), so the `<max>` of any other caller stops one slot short of
//! the machine's count and that caller never takes the top slot, not even when it is the only
//! free one; `--short` keeps nothing back (SPEC-20261206-slot-share REQ-5, REQ-6). The caller
//! takes the highest slot of its range that is still left, or waits when none is
//! (SPEC-20261206-slot-share REQ-4: a
//! caller fills its range from the top, so a caller with a narrower `--max` keeps its low slots
//! beside a wide one, REQ-3): so a caller never passes an earlier waiter that
//! can use the same slot, and never waits for a free slot of its own that no earlier waiter can
//! use (a narrower waiter queued ahead keeps no wider caller off a slot it cannot take itself).
//! One caller queues at the front: [`hold_ordered`] with `front` writes the stamp of its waiting
//! file in microseconds instead of nanoseconds, so the name sorts ahead of every other waiting
//! file and the caller starts before them (SPEC-20261126-leader-slot-front; `check affected
//! --full` run by the registered leader session). Front callers keep their arrival order among
//! themselves; nothing else about the order, the slots or the limits changes.
//! An unlocked waiting file is a dead waiter and is not counted. A caller that asks for a slot
//! first removes the waiting files of callers that are gone: plain files named like a waiter's
//! own whose pid is not alive and which no process holds locked (SPEC-20261123-heavy-slot-leftover
//! REQ-3); `status` only counts them (`stale_waiting`). The `waiting` folder must be a real
//! folder of the slot folder: it is opened once without following a symlink, and every look at
//! it and every removal in it goes through that descriptor (`openat`, `unlinkat`), so a link in
//! its place is refused (exit 125, nothing created, listed or removed behind it) and `status`
//! counts zero (REQ-5). Build jobs and test threads come from one function,
//! `heavy_slot::parallelism` (SPEC-20261206-slot-share REQ-12), which every heavy command uses:
//! the build jobs are the cores shared out over the slots, at least 2, and the test threads are 4.
//! Every command the wrapper starts gets
//! `CARGO_BUILD_JOBS` = those build jobs for the `--max` slots, unless
//! the caller or an outer holder already set a non-empty one; `status` prints that cap
//! (`build_jobs_cap`) for the slot count of `limits.json` (or the default), the most slots any
//! caller can use, so it is the lowest cap a caller gets: one that asks for fewer slots with a
//! smaller `--max` gets the larger share of the CPUs. A
//! process started under a held slot finds `MOAI_HEAVY_SLOT_FD=<fd>:<slot path>`
//! ([`SLOT_FD_ENV`]); asking for a slot in the same folder, it reuses that slot without queueing
//! only when the path names `slot-<digits>` in that folder, the descriptor is open on that very
//! file, someone holds the slot, and an exclusive non-blocking `flock` on the descriptor succeeds
//! — a `flock` belongs to the open file description, so that last step succeeds only for the
//! holder's own description handed down to this process, never for the slot file opened anew
//! (REQ-5). While waiting, and in the one exit line every started COMMAND gets on stderr
//! (`heavy-slot: <name> exited <code>; …`, 0 included), the load averages and the
//! free disk space of the working folder are printed (AC-2); where macOS answers, the space is
//! printed as two values, free now and that plus what macOS can reclaim, and only the first is
//! judged (C-1193). A run that passes its time
//! limit (`--time-limit`, [`DEFAULT_TIME_LIMIT`] seconds; 0 switches it off) is ended with
//! its whole process group — TERM, then KILL after a short grace — and the wrapper exits
//! [`TIMED_OUT`]; the exit line then says `exited 124 (time limit <n>s)`. A machine below `--min-free-gb`
//! free or above `--max-swap-pct` swap use starts nothing and exits 75 with the measured
//! values (leader's numbers 50 GB and 80 %, Issue #2677 comment 6850581277), judged before
//! queueing and again after a wait. On macOS (card C-88) memory is judged on the kernel's
//! memory pressure instead of swap, since macOS keeps pages swapped long after the pressure
//! drops (measured 2026-11-17: swap 99 % used at pressure level 2 with 37 % free): a run is
//! refused at `kern.memorystatus_vm_pressure_level` 4 (critical) or with
//! `kern.memorystatus_level` (the "System-wide memory free percentage" `memory_pressure`
//! prints) below `--min-mem-free-pct` (default 10); swap is then shown in the refusal for
//! information only. Linux keeps the swap rule and has no memory-free limit. A run that does start with under 100 GB free
//! ([`WARN_FREE_GB`]) first prints one warning line on stderr (#2930 item 6). A waiter whose parent process ended leaves the queue and
//! exits 125 without running COMMAND, so no orphan waits on for hours.
//!
//! Saved test threads (SPEC-20261128-resource-defaults): when `resources.json` beside
//! `limits.json` holds `test_threads` (a whole number from 1) and the caller set neither
//! `NEXTEST_TEST_THREADS` nor `RUST_TEST_THREADS`, the command gets both set to that value, the
//! way it gets `CARGO_BUILD_JOBS`, an inherited slot included; a `--short` run reads the main
//! folder's file. Keys of the file that are not known are ignored. A file that cannot be read or
//! used, a link, or a number that is not from 1 leaves the command as it was and prints one line
//! that says the file was not used; a missing file prints nothing. `parallelism` is not asked.
//!
//! When the profile of the project's main checkout sets `resources.max_slots`, a run that is
//! neither the landing nor a `--short` run offers the smaller of its own range and that value
//! ([`narrowed_offer`]), so it never takes a slot above it and its build jobs stay those of its
//! own `--max`; a value of 0 or a profile that cannot be read leaves the range as it is and
//! prints one line that says why, and a missing profile or a profile without the key prints
//! nothing.
//!
//! A slot or queue path that is a symlink, FIFO, device, folder or hard link is refused before
//! anything is written: acquire exits 125 without running COMMAND (`status` lists it under
//! `refused`). The default folder is `${XDG_CACHE_HOME:-~/.cache}/moai/heavy-slots`; builds from
//! before the name change used `…/moai-cli/heavy-slots`, whose `limits.json` is read while the
//! default folder has none and whose held slots `status` shows (`earlier_folder`).
//! Unix only; elsewhere both operations refuse.
//!
//! #2930 R-2: the machine's limits live in one file beside the slots, `<folder>/limits.json`
//! (`max`, `min_free_gb`, `max_swap_pct`, `min_mem_free_pct`; defaults 3, 50, 80, 10). The
//! machine's slot count is `max` of `limits.json` (default 3), in that one place
//! (SPEC-20261206-slot-share REQ-1); a caller's `--max` can only narrow it. A
//! caller's flag wins only when it is stricter. A limits file that is not a plain file of at most 4096 bytes holding only
//! those keys, or that sets `max` 0, is refused: acquire exits 125 without running COMMAND.
//!
//! The CPU rule (SPEC-20261126-heavy-slot-cpu-free): a caller that could take a slot waits while
//! the CPU free percentage is below `min_cpu_free_pct` of `limits.json` (default 0, which
//! switches the rule off; a value above 100, a negative number or a text is refused like `max`
//! 0). An earlier build refuses a file that holds this key, so write it only once every build
//! that reads the folder knows it. The rule is
//! a wait, not a refusal like low disk or memory (exit 75). The percentage is the idle share of
//! the CPU ticks between two readings at least 100 ms apart, so it is the load of now and not an
//! average since boot; a machine that gives no reading never makes a caller wait, and a slot
//! inherited from an outer holder is not judged again. The caller prints
//! `waiting for CPU headroom; cpu free <n>% is below <limit>% (<cores> cores)` when the wait
//! starts and again every 30 seconds while it lasts. The wait has a cap of 300 seconds: after
//! that COMMAND starts anyway, and the slot line says that the cap ended the wait. A caller that
//! waited ends its slot line and its exit line with `waited <n>s for CPU headroom` (the seconds
//! spent held back by the CPU rule, rounded up); a caller that did not wait gets no waiting
//! text. Whether the rule is on or off, the slot line of a slot this caller took names the
//! reading when the machine gives one, before any wait text: `cpu free <n>% (limit <m>%)` or
//! `cpu free <n>% (rule off)`.
//! `status` reports `cpu_free_pct` (`null` when the machine gives no reading), `cpu_cores`,
//! `min_cpu_free_pct` and `heavy_runs` (every held slot, one held by a dead pid included).
//!
//! The automatic slot count and the load rule (card C-854): `"max": "auto"` in `limits.json`
//! gives the machine `min(cores / 4, memory GB / 8)` slots, at least 1 and at most 8
//! ([`auto_slots`]; a machine that does not tell its memory is judged on its cores), so the
//! number follows the machine and not a hand-written count. The key `max_load_pct` (0 to 1000,
//! 0 is off) holds back a caller that could take a slot while the 1-minute load average is over
//! `cores * max_load_pct / 100`: the caller keeps its place and waits with the CPU rule's line
//! (`waiting for CPU headroom; load <n> is above <limit> (<pct>% of <cores> cores)`), cap and
//! `waited <n>s for CPU headroom` accounting, and runs already holding a slot are never touched.
//! With `"max": "auto"` the threshold is 150 unless the file names one; with a number or without
//! `max` the rule is off unless the file names `max_load_pct`, and the count stays `max` or 3. A
//! caller's `--max` still only narrows. An earlier build refuses a file with `"auto"` or
//! `max_load_pct` (exit 125), so write them once every build that reads the folder knows them.
//! `status` adds `slots_auto`, `slots_reason` (how the count came about), `max_load_pct`,
//! `load_1m`, `load_limit` (`null` when the rule is off or the machine gives no load),
//! `allowed_now` (the slot count, or the number of runs holding a slot while the load is over the
//! limit, when nobody new starts) and `allowed_reason`.
//!
//! The process rule (SPEC-20261217-check-tool-rules REQ-5..REQ-7): while the calling user's live
//! process count reaches `limit * max_proc_pct / 100` of the user's process limit
//! (`kern.maxprocperuid`, macOS), a new slot refuses like the disk and memory rules — a refusal,
//! not a wait (exit 75), judged before queueing and again after a wait. The key `max_proc_pct`
//! (0 to 100, 0 is off) is the file's alone; without it the rule is off, and an OS that gives no
//! readings (Linux today) keeps it off. A refusal names the measured count and the limit, and no
//! command starts.
//!
//! Card C-790: every entry of `waiting` also has `reason_kind` and `wait_reason`, one line each,
//! for what that run waits for: `ready`, `cpu`, `load` (the 1-minute average only; the 5- and
//! 15-minute ones are never read), `project_cap`, `queue`, `own_max` or `slots_held`; both are
//! `null` when the limits file cannot be used. The entry's `reason` stays the waiter's place in
//! the queue. The one default slot count is `DEFAULT_MAX`, used only when the folder has no
//! `limits.json`; a flag never raises it.
//!
//! Card C-841 (the follow-up of C-803): a caller whose environment lost [`SLOT_FD_ENV`] but that a
//! slot's holder started, anywhere below its command, still reuses that slot without queueing
//! (`kind` `inherited`, no descriptor handed on): [`is_ancestor`] climbs the parents of the caller
//! up to the pid the held slot's record names (a live pid, held now), at most [`ANCESTOR_STEPS`]
//! steps; a caller outside that tree queues as before. A caller that has queued [`LONG_WAIT_SECS`]
//! prints one line naming the slot held the longest (name, slot, hold seconds, pid, the program's
//! own name, never its arguments; [`long_wait_line`]) and prints it again each time as long
//! passes. `status` marks a slot held [`STALLED_AFTER_SECS`] or more `stalled` and lists the
//! callers in the queue (`waiting`: `pid`, `wait_secs`, `max`). A run from the `--short` folder
//! ends at [`SHORT_TIME_LIMIT`] (15 minutes) at the latest, also when it asked for no limit or a
//! longer one ([`run_limit`]).
//!
//! The project key (SPEC-20261206-slot-share REQ-7, REQ-8, D-8): a holder that runs inside a git
//! repository records `project` in its slot record and in the content of its waiting file
//! (`{"project":"<key>","landing":<bool>}`), where the key is the main checkout's folder name and
//! the first 12 hex digits of the sha256 of its full path ([`project_key`]). A caller outside a
//! git repository has no key: the record has no `project` and the note an empty one. A reader
//! takes an empty or unreadable waiting file as "no key, not the landing" ([`parse_queue_note`]);
//! the file's name and an older build's reading of it do not change. `status` reports
//! `machine_max`, `reserved_slot`, `project_cap` and the `project` of every held slot.
//!
//! The project cap (SPEC-20261206-slot-share REQ-9 to REQ-11, D-2, D-5, D-7): at most
//! [`project_cap`] runs of one project (half of the machine's slot count, rounded up) hold slots
//! at once. On each look a caller counts, read only, the held slots whose record names its
//! project; a record without a key (an older build, a caller outside a git repository) and a
//! record whose recorded holder is dead count for nobody. A caller at the cap takes no slot, keeps
//! its place and its waiting file, and prints one line that names the project cap; it starts when
//! a slot of its project frees. The landing is never held back by the cap but counts toward it,
//! a caller without a key is neither counted nor capped, and a count of 0 (the `--short` folder)
//! applies no cap. An earlier waiter that its own project cap holds back is passed over when the
//! free slots are given out, so it does not keep a free slot from a later waiter of another
//! project; waiters of one project keep their arrival order, and an earlier waiter of the same
//! project that is given a slot counts as one more run of it. Two callers of one project that
//! look at the same moment can take the cap's last slot together, so a project may briefly hold
//! one more than the cap (D-7).
//!
//! The queue order by card priority: a caller outside the landing queues by the priority of the
//! card its checkout is reserved for (p0 first, then p1 and p2, then callers without a card
//! priority) and by arrival inside one priority; the landing keeps its place ahead of all. Only
//! the first digits of the waiting file's name carry the rank, so every reader keeps sorting the
//! names as text. A waiter that has queued for the age cap (`AGE_CAP_SECS`) takes the
//! p0 place and keeps its first arrival, so a long wait never starves a low priority. The
//! priority only orders the waiters: slot counts, the load rules and the project cap never read
//! it. `status` lists `priority`, `card`, `reason` and `aged` for each waiter in `waiting`.

use serde_json::Value;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// The wrapper's own refusal, apart from COMMAND's codes (like env(1) and timeout(1)).
pub const REFUSED: u8 = 125;
/// Usage errors (bad `--max`, no command, unsupported platform).
pub const USAGE: u8 = 2;
/// The machine is too short of disk or memory to start a heavy run now: the
/// wrapper's own "try again later" code (sysexits `EX_TEMPFAIL`), apart from COMMAND's codes.
pub const BUSY: u8 = 75;
/// COMMAND was still running when this caller's time limit passed and was ended with its
/// whole process group (TERM, then KILL after a short grace): the code of GNU `timeout(1)`,
/// the precedent [`REFUSED`] cites too. The exit line says `exited 124 (time limit <n>s)`.
pub const TIMED_OUT: u8 = 124;
/// The time limit of a held run without `--time-limit`, in seconds: one hour. `--time-limit 0`
/// switches the limit off (today's unbounded wait).
pub const DEFAULT_TIME_LIMIT: u64 = 3600;

/// Where a new heavy run is not started (#2677, item 3 of the leader's measurement record,
/// comment 6850581277: "남은 공간 < 50 GB 또는 swap 사용 > 80% 면 새 빌드·시험을 시작하지 않고
/// 이유를 출력"). Only `limits.json` beside the slots can loosen them; a caller's flag only
/// tightens (#2930 R-2, [`effective`]).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Free space (decimal GB, 10^9 bytes) the working folder's file system must keep.
    pub min_free_gb: u64,
    /// Highest swap use, in percent of the swap size, at which a run still starts. Linux
    /// only: macOS is judged on memory pressure (card C-88).
    pub max_swap_pct: u64,
    /// Lowest memory free percentage (`kern.memorystatus_level`) at which a run still starts.
    /// macOS only (card C-88).
    pub min_mem_free_pct: u64,
    /// Lowest CPU free percentage at which a caller takes a slot at once; below it the caller
    /// waits (at most [`CPU_WAIT_CAP`]). 0 switches the rule off.
    pub min_cpu_free_pct: u64,
    /// The 1-minute load average, in percent of the logical CPUs, above which a caller that could
    /// take a slot waits (card C-854; the wait is the CPU rule's, capped by [`CPU_WAIT_CAP`]). 0
    /// switches the rule off.
    pub max_load_pct: u64,
    /// The share of the user's process limit (`kern.maxprocperuid`) at or above which a new slot
    /// refuses (SPEC-20261217-check-tool-rules REQ-5..REQ-7). 0 switches the rule off, and so
    /// does an OS that gives no readings; the rule is the file's alone, like
    /// [`Limits::min_cpu_free_pct`].
    pub max_proc_pct: u64,
    /// The machine-wide slot count: `max` of `limits.json`, or the default. It is the width of
    /// the slot folder, apart from the `max` a caller names (the range that caller may use).
    /// From 2 up, the top slot is kept for the landing ([`offered_range`]); 0 keeps nothing
    /// back, as for the `--short` folder (SPEC-20261206-slot-share REQ-5, REQ-6).
    pub machine_max: usize,
}

/// The leader's numbers (comment 6850581277); `min_mem_free_pct` 10 is card C-88's. The CPU
/// rule is off until a limits file names a value (SPEC-20261126-heavy-slot-cpu-free D-7).
pub const DEFAULT_LIMITS: Limits = Limits {
    min_free_gb: 50,
    max_swap_pct: 80,
    min_mem_free_pct: 10,
    min_cpu_free_pct: 0,
    max_load_pct: 0,
    max_proc_pct: 0,
    machine_max: DEFAULT_MAX,
};

/// The longest a caller waits for CPU headroom; after it COMMAND starts anyway.
pub const CPU_WAIT_CAP: std::time::Duration = std::time::Duration::from_secs(300);

/// `kern.memorystatus_vm_pressure_level` values: 1 normal, 2 warn, 4 critical (the
/// `DISPATCH_MEMORYPRESSURE_*` levels). A run is refused from this level on (card C-88).
pub const CRITICAL_PRESSURE_LEVEL: u64 = 4;

/// The slot count when neither the limits file nor the caller names one (#2930 R-2).
pub const DEFAULT_MAX: usize = 3;

/// `"max": "auto"` (card C-854): one slot for every this many logical CPUs ...
pub const AUTO_CORES_PER_RUN: u64 = 4;
/// ... and one for every this many GB of memory, whichever gives fewer, ...
pub const AUTO_GB_PER_RUN: u64 = 8;
/// ... and never more than this many slots.
pub const AUTO_MAX_SLOTS: usize = 8;
/// The load threshold of an `auto` machine, in percent of the logical CPUs, when `limits.json`
/// has no `max_load_pct`: above it (the 1-minute load average over `cores * pct / 100`) a caller
/// that could take a slot waits. A numeric `max` keeps the rule off unless the file names it.
pub const AUTO_LOAD_PCT: u64 = 150;
/// The largest `max_load_pct` a limits file may name (ten times the CPUs); 0 is off.
pub const MAX_LOAD_PCT_LIMIT: u64 = 1000;
/// The largest `max_proc_pct` a limits file may name, in percent of the user's process limit;
/// 0 is off.
pub const MAX_PROC_PCT_LIMIT: u64 = 100;

/// The slot count `"max": "auto"` gives a machine of `cores` logical CPUs and `mem_gb` GB of
/// memory: `min(cores / 4, mem_gb / 8)` kept between 1 and [`AUTO_MAX_SLOTS`]. A machine that
/// does not tell its memory is judged on its CPUs alone.
pub fn auto_slots(cores: u64, mem_gb: Option<u64>) -> usize {
    let by_cpu = cores / AUTO_CORES_PER_RUN;
    let by_mem = mem_gb.map_or(u64::MAX, |g| g / AUTO_GB_PER_RUN);
    usize::try_from(by_cpu.min(by_mem))
        .unwrap_or(AUTO_MAX_SLOTS)
        .clamp(1, AUTO_MAX_SLOTS)
}

/// The machine's logical CPUs and memory in whole GB, as the `auto` slot count reads them: the
/// numbers a debug build is injected with (`cpu_cores`, `mem_gb` of [`injected_machine`]),
/// otherwise the system's.
fn machine_size() -> (u64, Option<u64>) {
    let injected = injected_machine();
    let cores = injected
        .as_ref()
        .and_then(|m| m.cpu_cores)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()) as u64);
    let mem_gb = match &injected {
        Some(m) => m.mem_gb,
        None => sys::total_memory_gb(),
    };
    (cores, mem_gb)
}

/// The 1-minute load average: the injected one in a debug build that has a machine (`load1`,
/// none without the key), otherwise the system's.
#[cfg(unix)]
fn load_1m() -> Option<f64> {
    match injected_machine() {
        Some(m) => m.load1,
        None => sys::load().map(|l| l[0]),
    }
}

/// The machine's logical CPUs and its 1-minute load average, as the `auto` slot count reads them
/// (a debug build can inject both with `MOAI_TEST_MACHINE`); the load is `None` when it cannot be
/// read. `card take` sizes its work-in-progress limit from these (SPEC-20261215-capacity-wip-limit).
#[cfg(unix)]
pub fn cores_and_load() -> (u64, Option<f64>) {
    (machine_size().0, load_1m())
}

/// Without a load average there is no reading.
#[cfg(not(unix))]
pub fn cores_and_load() -> (u64, Option<f64>) {
    (machine_size().0, None)
}

/// The load a machine of `cores` CPUs may carry at `pct` percent; `None` when the rule is off.
pub fn load_limit(cores: u64, pct: u64) -> Option<f64> {
    (pct > 0).then(|| cores as f64 * pct as f64 / 100.0)
}

/// Whether the 1-minute load average `load1` is over `limit` (a reading and a limit both
/// present); no reading never holds a caller back.
pub fn load_is_over(load1: Option<f64>, limit: Option<f64>) -> bool {
    matches!((load1, limit), (Some(l), Some(m)) if l > m)
}

/// The machine's limits, beside the slots: `<slot folder>/limits.json` (#2930 R-2, D-a).
pub const LIMITS_FILE: &str = "limits.json";

/// The variable a command run under a held slot finds: `<fd>:<slot path>`, the inherited open
/// slot file and where it is. A nested caller in the same folder reuses that slot (REQ-5).
pub const SLOT_FD_ENV: &str = "MOAI_HEAVY_SLOT_FD";

/// The test threads of the `test` step: the one source of the number. The slots' `limits.json`
/// does not carry it, and it does not depend on the cores or the slot count.
pub const DEFAULT_TEST_THREADS: usize = 4;

/// The parallelism of a heavy command: cargo's build jobs and the test threads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parallelism {
    /// The `CARGO_BUILD_JOBS` value: the cores shared out over the slots, at least 2.
    pub build_jobs: usize,
    /// The test-thread cap of the `test` step.
    pub test_threads: usize,
}

/// The only place that computes the build jobs and the test threads (SPEC-20261206-slot-share
/// REQ-12): `cores` shared out over `slots` (a count of 0 counts as 1), at least 2, and the
/// fixed test-thread cap. `check affected`, `check fast`, `audit-prep` and a command run under a
/// held slot all take their numbers from here, so they give the same ones.
pub fn parallelism(cores: usize, slots: usize) -> Parallelism {
    Parallelism {
        build_jobs: (cores / slots.max(1)).max(2),
        test_threads: DEFAULT_TEST_THREADS,
    }
}

/// `parallelism` for this machine's logical CPUs: what a caller that has no core count of its own
/// asks for.
pub fn parallelism_here(slots: usize) -> Parallelism {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    parallelism(cores, slots)
}

/// The slots a caller may take (SPEC-20261206-slot-share REQ-5, REQ-6): `0..max`, the range the
/// caller named, less the top slot of the machine when the machine has two or more slots
/// (`machine_max`) and the caller is not the landing (`front`). The top slot is kept for the
/// landing, so a lane never takes it, not even when it is the only free one. A `machine_max` of 0
/// (the `--short` folder) or 1 keeps nothing back. A caller's own `max` is never raised: a
/// landing that asked for fewer slots keeps that range.
pub fn offered_range(machine_max: usize, max: usize, front: bool) -> std::ops::Range<usize> {
    let end = if !front && machine_max >= 2 {
        max.min(machine_max - 1)
    } else {
        max
    };
    0..end
}

/// The slots a hold offers once the project's own cap is applied
/// (SPEC-20261128-resource-defaults REQ-14, REQ-15): `offered` narrowed to the smaller of its own
/// end and the `resources.max_slots` of the profile in `main_checkout`, never widened. A landing
/// (`front`) and a `--short` run (`short`) are never narrowed, and their profile is not read. A
/// value of 0, or a profile that is there and cannot be read, leaves `offered` as it is and
/// comes back with the one line that says why; a missing profile, a profile without the key and a
/// caller outside a repository (`main_checkout` is `None`) leave it as it is without a line. The
/// build jobs of a run come from the caller's own `--max` ([`build_jobs_cap`]), which this never
/// touches, so narrowing cannot raise them.
pub fn narrowed_offer(
    offered: std::ops::Range<usize>,
    front: bool,
    short: bool,
    main_checkout: Option<&Path>,
) -> (std::ops::Range<usize>, Option<String>) {
    if front || short {
        return (offered, None);
    }
    let Some(main) = main_checkout else {
        return (offered, None);
    };
    let unused = |why: String| {
        let line = format!(
            "heavy-slot: resources.max_slots of the project profile was not used: {why}; the slot range stays as it is"
        );
        // One line, whatever the reason carries.
        line.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace(" exited ", " ended ")
    };
    match crate::profile::project_resources_max_slots(main) {
        Ok(None) => (offered, None),
        Ok(Some(0)) => (offered, Some(unused("it is 0".to_string()))),
        Ok(Some(cap)) => {
            let cap = usize::try_from(cap).unwrap_or(usize::MAX);
            (offered.start..offered.end.min(cap), None)
        }
        Err(why) => (offered, Some(unused(why))),
    }
}

/// The settings line a slot run records (SPEC-20261128-resource-defaults REQ-16, AC-10): one
/// line on the channel the taken line went to, naming the slot count, the project cap, the
/// disk floor, the test threads and the build jobs the run applies, each with the source that
/// decided it. `max` and `limits` are the effective values the caller resolved, so a tighter
/// `--max` and a looser `--min-free-gb` are already in them; `folder` is the slot folder the
/// run took its slot from and `short` is [`resources_folder`]'s argument, so the named
/// `resources.json` is the one the run reads; `main` is the project's main checkout for the cap
/// ([`narrowed_offer`] reads the same profile), `None` outside a repository. A source that
/// cannot be told is `unknown` and the run goes on. The documented taken line stays byte for
/// byte as it was: this line is a separate one after it.
/// @cc:proves SPEC-20261128-resource-defaults AC-10 — the `res_ac10_` tests of
/// tests/heavy_resources_cli.rs pin this line byte for byte at the four sites.
pub fn settings_line(
    folder: &Path,
    short: bool,
    max: usize,
    limits: &Limits,
    main: Option<&Path>,
) -> String {
    // The slot count and the floor the file (or the default) gives, so the line can name which
    // side won: a value below the base is the caller's own, else the file's or the default's.
    let file = read_limits_file(folder).ok().flatten();
    let (base_max, base_limits, _) = effective(file.as_ref(), None, None, None, None);
    let slots_source = if max < base_max {
        "--max"
    } else if file.is_some() {
        LIMITS_FILE
    } else {
        "default"
    };
    let floor_source = if limits.min_free_gb > base_limits.min_free_gb {
        "--min-free-gb"
    } else if file.as_ref().is_some_and(|f| f.min_free_gb.is_some()) {
        LIMITS_FILE
    } else {
        "default"
    };
    // The project cap: a value the hold applies is the profile's; 0, a missing key, a missing
    // or unreadable profile and no repository leave the cap untold (`unknown`).
    let (cap, cap_source) = match main.map(crate::profile::project_resources_max_slots) {
        Some(Ok(Some(n))) if n > 0 => (n.to_string(), "profile"),
        _ => ("none".to_string(), "unknown"),
    };
    // The test threads exactly as the run applies them: a variable the caller set wins and is
    // named (nextest's first), else the saved value, else the default.
    use crate::resource_defaults::{self as saved, SavedThreads};
    let (threads, threads_source) = if saved::test_thread_var_set(|k| std::env::var_os(k)) {
        // The first variable the caller set (nextest's first): its value and its name.
        saved::TEST_THREAD_VARS
            .iter()
            .find_map(|name| {
                std::env::var_os(name)
                    .filter(|v| !v.is_empty())
                    .map(|v| (v.to_string_lossy().into_owned(), *name))
            })
            .unwrap_or((String::new(), saved::TEST_THREAD_VARS[0]))
    } else {
        match saved::saved_test_threads(&resources_folder(folder, short)) {
            SavedThreads::Saved(n) => (n.to_string(), "resources.json"),
            SavedThreads::Absent | SavedThreads::Unusable(_) => {
                (DEFAULT_TEST_THREADS.to_string(), "default")
            }
        }
    };
    // The build jobs the command gets: a `CARGO_BUILD_JOBS` that holds a value the slot share
    // does not give is the caller's own and is named; the value an outer holder injects is
    // exactly that share, so a holder under one names the slot rule too.
    let share = build_jobs_cap(max).to_string();
    let (jobs, jobs_source) =
        match std::env::var_os(saved::BUILD_JOBS_VAR).filter(|v| !v.is_empty()) {
            Some(v) if v.to_string_lossy().into_owned() != share => {
                (v.to_string_lossy().into_owned(), saved::BUILD_JOBS_VAR)
            }
            _ => (share, "slot-derived"),
        };
    // A value that carries the words of an exit line prints without them: the same squeeze as
    // [`narrowed_offer`]'s unused line, on every value this line names.
    let said = |value: &str| {
        value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace(" exited ", " ended ")
    };
    format!(
        "heavy-slot: settings slots={} ({}) cap={} ({}) floor={}GB ({}) test-threads={} ({}) build-jobs={} ({})",
        said(&max.to_string()),
        slots_source,
        said(&cap),
        cap_source,
        said(&limits.min_free_gb.to_string()),
        floor_source,
        said(&threads),
        threads_source,
        said(&jobs),
        jobs_source,
    )
}

/// The slot kept for the landing (SPEC-20261206-slot-share REQ-5): the top slot, `machine_max - 1`,
/// when the machine has two or more slots; `None` for one slot or for 0 (the `--short` folder),
/// where nothing is kept back. [`offered_range`] is the rule a hold follows; this is the value
/// `heavy-slot-status` reports (`reserved_slot`).
pub fn reserved_slot(machine_max: usize) -> Option<usize> {
    if machine_max >= 2 {
        Some(machine_max - 1)
    } else {
        None
    }
}

/// The most heavy runs one project may have at once (SPEC-20261206-slot-share REQ-9, D-2): half
/// of the machine's slot count, rounded up (3 slots give 2, 5 give 3, 1 gives 1). A count of 0
/// (the `--short` folder) gives 0: that folder's runs are not counted against a project (D-5), so
/// no caller applies the cap there. `heavy-slot-status` reports it as `project_cap`.
pub fn project_cap(machine_max: usize) -> usize {
    machine_max.div_ceil(2)
}

/// How many hex digits of the path hash a project key keeps (SPEC-20261206-slot-share REQ-7).
const PROJECT_HASH_DIGITS: usize = 12;

/// The project key of the main checkout at `main_checkout` (SPEC-20261206-slot-share REQ-7, D-8):
/// its folder name, a dash, and the first 12 hex digits of the sha256 of its full path, for
/// example `moai-adk-3fa9c1d2e4b5`. The same path always gives the same key and two checkouts
/// that share a folder name give different ones. A path without a folder name (a root) is named
/// `project`.
pub fn project_key_of(main_checkout: &Path) -> String {
    use sha2::{Digest, Sha256};
    let name = main_checkout
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "project".to_string());
    let digest = format!(
        "{:x}",
        Sha256::digest(main_checkout.to_string_lossy().as_bytes())
    );
    format!("{name}-{}", &digest[..PROJECT_HASH_DIGITS])
}

/// The project key of the caller whose working folder is `cwd`, or `None` when `cwd` is not in a
/// git repository or git cannot say (SPEC-20261206-slot-share REQ-7, REQ-8, D-8). The project is
/// the main checkout, the first entry of `git worktree list`, so every worktree of one repository
/// and every folder inside it give the same key. It reads only (one `git worktree list`, with the
/// environment scrubbed like every other git call of the crate) and writes nothing; a caller asks
/// it once per run.
pub fn project_key(cwd: &Path) -> Option<String> {
    Some(project_key_of(&project_main(cwd)?))
}

/// The main checkout of the repository `cwd` is in, the folder [`project_key`] names the project
/// by, or `None` when `cwd` is not in a git repository or git cannot say. The project's own
/// settings are read there too ([`narrowed_offer`]).
pub fn project_main(cwd: &Path) -> Option<PathBuf> {
    crate::lane_env::worktrees(cwd).ok()?.into_iter().next()
}

/// What a waiting file says about its waiter (SPEC-20261206-slot-share REQ-7): the project key and
/// whether the waiter is the landing. The file keeps its name `<stamp>-<pid>-<max>` and only its
/// content is new, so a build that does not read the content is not affected.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueueNote {
    /// The waiter's project key; `None` for a caller outside a git repository, an empty note or
    /// a note that cannot be read.
    pub project: Option<String>,
    /// Whether the waiter queued as the landing (the registered leader's wide check).
    pub landing: bool,
}

/// The content a waiter writes into its own waiting file: one JSON line with `project` (the key,
/// or an empty text without one) and `landing`.
pub fn queue_note(project: Option<&str>, landing: bool) -> String {
    format!(
        "{}\n",
        serde_json::json!({"project": project.unwrap_or(""), "landing": landing})
    )
}

/// The note a waiting file holds. An empty file (the waiter may still be writing, or it is an
/// older build or the Python twin), text that is not a JSON object, and a field of the wrong
/// type all read as "no key, not the landing", never as an error.
pub fn parse_queue_note(bytes: &[u8]) -> QueueNote {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return QueueNote::default();
    };
    QueueNote {
        project: value
            .get("project")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
            .map(str::to_string),
        landing: value
            .get("landing")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

/// The `CARGO_BUILD_JOBS` every command started under a slot gets when the caller set none: the
/// logical CPUs shared out over the `slots`, at least 2 (SPEC-20261123-heavy-slot-leftover REQ-1;
/// the rule of `check affected`, so both give the same number).
pub fn build_jobs_cap(slots: usize) -> usize {
    parallelism_here(slots).build_jobs
}

/// The folder whose `resources.json` a run reads: the folder the run took its slot from, or for
/// a `--short` run (`short`) the main folder beside it, the one `limits.json` stays in.
pub fn resources_folder(folder: &Path, short: bool) -> PathBuf {
    let name = folder.file_name().and_then(|n| n.to_str());
    match name
        .and_then(|n| n.strip_suffix("-short"))
        .filter(|_| short)
    {
        Some(main) => folder.with_file_name(main),
        None => folder.to_path_buf(),
    }
}

/// The arrival stamp a waiting file starts with (SPEC-20261126-leader-slot-front REQ-3): the time
/// in nanoseconds, or in microseconds for the front place of a confirmed leader's wide check. A
/// waiting file keeps its three-part name `<20 digits>-<pid>-<max>` and is ordered as text, so a
/// microsecond stamp (16 digits, zero padded to 20) sorts ahead of every nanosecond one, in a
/// build without this change too; two front stamps keep their arrival order.
#[cfg(unix)]
fn waiting_stamp(front: bool, ns: u128) -> u128 {
    if front {
        ns / 1_000
    } else {
        ns
    }
}

/// The class of a waiting file, in the two digits after `00` at the start of its 20-digit arrival
/// part. The landing keeps `0000` and its microsecond stamp, a card priority p0 to p2 takes
/// `0010` to `0030` and the arrival in microseconds, and a waiter without a rank keeps the
/// nanosecond stamp, which starts `01`. Names sort as plain text, so a smaller class is served
/// first and a class keeps the arrival order inside it. The digits 01 to 09 stay free for a
/// later explicit mark. The units digit of a class is the size band (0 to 9, [`size_band`]) of a
/// ranked waiter: p0 takes `10` to `19`, p1 `20` to `29` and p2 `30` to `39`, so inside a class a
/// smaller band is served first and the largest band of a class still sorts ahead of the next
/// class (SPEC-20261219-queue-size-order). The landing and an unranked waiter carry no band.
#[cfg(unix)]
const CLASS_LANDING: u8 = 0;
/// The class of a card with priority p0.
#[cfg(unix)]
const CLASS_P0: u8 = 10;
/// The class of a card with priority p1.
#[cfg(unix)]
const CLASS_P1: u8 = 20;
/// The class of a card with priority p2.
#[cfg(unix)]
const CLASS_P2: u8 = 30;
/// The largest class value a ranked name carries: p2 in its largest size band.
#[cfg(unix)]
const RANKED_CLASS_MAX: u8 = CLASS_P2 + 9;

/// The size band of a waiter whose test-target count is not known (SPEC-20261219-queue-size-order
/// REQ-2): the last band of its class.
#[cfg(unix)]
const BAND_UNKNOWN: u8 = 9;

/// The lower edges of size bands 1 to 8, in planned test targets: band `i` starts at
/// `BAND_EDGES[i - 1]`, band 0 is everything below the first edge, and band 8 is everything from
/// the last edge up. Band 9 is kept for [`BAND_UNKNOWN`], so no measured count reaches it. The
/// edges are the 1/9 quantiles of the `targets=` word of 400 `check-affected-*/summary.txt` files
/// under the worktrees, read on 2026-12-19 (min 0, 10th percentile 17, median 154, 90th
/// percentile 321, 95th percentile 409, max 706), rounded to tens: the quantiles were 18, 33, 79,
/// 121, 173, 209, 248 and 294. With these edges the 400 runs fall into bands 0 to 8 as 61, 38,
/// 37, 39, 36, 56, 47, 41 and 45, so each band holds a similar share of the runs and the
/// smallest runs are served first. The edges are a constant, not a `limits.json` key, because an
/// older build refuses an unknown key.
#[cfg(unix)]
const BAND_EDGES: [usize; 8] = [20, 40, 80, 120, 170, 210, 250, 300];

/// The size band a planned test-target count gives: the number of [`BAND_EDGES`] it reaches
/// (0 to 8), or [`BAND_UNKNOWN`] when there is no count (SPEC-20261219-queue-size-order REQ-1,
/// REQ-2).
#[cfg(unix)]
fn size_band(targets: Option<usize>) -> u8 {
    match targets {
        None => BAND_UNKNOWN,
        Some(n) => BAND_EDGES.iter().filter(|edge| n >= **edge).count() as u8,
    }
}

thread_local! {
    /// The planned test-target count of the next slot request of this thread, set by
    /// [`announce_targets`] and read once by [`request_targets`].
    static ANNOUNCED_TARGETS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Tells the heavy-slot queue how many test targets the next slot request of this thread plans
/// (SPEC-20261219-queue-size-order REQ-1): `check affected` calls it right before it asks for
/// the slot. The count serves that one request; a later request that announces none queues in
/// the largest size band.
pub fn announce_targets(targets: usize) {
    ANNOUNCED_TARGETS.with(|c| c.set(Some(targets)));
}

/// The count announced for this thread's request, taken: a second call finds none.
#[cfg(unix)]
fn take_targets() -> Option<usize> {
    ANNOUNCED_TARGETS.with(std::cell::Cell::take)
}

/// The test-target count of this slot request: the one the caller announced, else the one an
/// injected machine of a debug build gives (`targets`); `None` when neither is there. The
/// announced count is taken either way, so it never reaches a later request.
#[cfg(unix)]
fn request_targets() -> Option<usize> {
    take_targets().or_else(|| injected_machine().and_then(|m| m.targets))
}

/// The class value a waiter of class `class` (p0 to p2) and size band `band` (0 to 9) queues
/// with: the class plus the band, which is the units digit of the class digits of its name. Any
/// other class (the landing) keeps its value and takes no band; a band above 9 is band 9.
#[cfg(unix)]
fn class_with_band(class: u8, band: u8) -> u8 {
    match class {
        CLASS_P0 | CLASS_P1 | CLASS_P2 => class + band.min(BAND_UNKNOWN),
        other => other,
    }
}

/// The size band a waiting file name carries: the units digit of its class digits. `None` for the
/// landing, an unranked name and any name [`waiter_class`] does not read.
#[cfg(unix)]
fn waiter_band(name: &str) -> Option<u8> {
    waiter_class(name).filter(|c| *c != CLASS_LANDING)?;
    name.get(3..4)?.parse().ok()
}

/// One more than the largest arrival, in microseconds, that fits the sixteen digits after the
/// class (10^16). A later arrival, which no clock gives for thousands of years, keeps the
/// unranked name.
#[cfg(unix)]
const ARRIVAL_US_LIMIT: u128 = 10_000_000_000_000_000;

/// How long a waiter with a lower priority, or none, waits before it takes the p0 place, in
/// seconds. The value stays 600: twice the longest queue wait measured over seven days of
/// landing checks (301 s; median 0 s, 90th percentile 143 s, 115 records, read from the batch-log
/// time records through `moai flow-measure --hours 168` on 2026-12-11), and equal to the long-wait
/// line, so every normal queue turn ends before it and only an abnormal wait ages. A check run
/// holds a slot for a median of 1439 s (90th percentile 2578 s, 114 records). These are
/// landing-check waits, a lower bound for a lane's wait, because the landing queues ahead of
/// lanes. The value is a constant, not a `limits.json` key, because an older build refuses an
/// unknown key. A debug build can inject another value (`age_cap_secs` of `MOAI_TEST_MACHINE`,
/// read through [`age_cap_secs`]).
#[cfg(unix)]
const AGE_CAP_SECS: u64 = 600;

/// The class a card priority label gives: `p0`, `p1` and `p2` rank; `p3`, anything else and an
/// empty label do not.
#[cfg(unix)]
fn priority_class(label: &str) -> Option<u8> {
    match label {
        "p0" => Some(CLASS_P0),
        "p1" => Some(CLASS_P1),
        "p2" => Some(CLASS_P2),
        _ => None,
    }
}

/// The label `status` shows for a class: `landing`, `p0`, `p1` or `p2`; none for any other.
#[cfg(unix)]
fn class_label(class: u8) -> Option<&'static str> {
    match class {
        CLASS_LANDING => Some("landing"),
        CLASS_P0 => Some("p0"),
        CLASS_P1 => Some("p1"),
        CLASS_P2 => Some("p2"),
        _ => None,
    }
}

/// The arrival part of a waiting file name for a waiter that arrived at `ns` (nanoseconds since
/// the epoch), and the name `<arrival>-<pid>-<end>`. The landing (`front`) keeps its microsecond
/// stamp, whatever its class; a card priority (`class` p0 to p2) puts its class and the arrival
/// in microseconds in front of the rest, so it sorts ahead of every unranked name and keeps the
/// arrival order inside its class; anything else keeps today's nanosecond name. A `class` that
/// carries a size band ([`class_with_band`]: 10 to 39) sorts by the band inside its class; a bare
/// class value is band 0.
#[cfg(unix)]
fn waiting_name(front: bool, class: Option<u8>, ns: u128, pid: u32, end: usize) -> String {
    let us = ns / 1_000;
    let stamp = match class {
        _ if front => waiting_stamp(true, ns),
        Some(c @ CLASS_P0..=RANKED_CLASS_MAX) if us < ARRIVAL_US_LIMIT => {
            u128::from(c) * ARRIVAL_US_LIMIT + us
        }
        _ => waiting_stamp(false, ns),
    };
    format!("{stamp:020}-{pid}-{end}")
}

/// The class a waiting file name carries: the landing (`0000`), p0, p1 or p2; `None` for an
/// unranked name (nanosecond stamp) and for any name that is not 20 digits first or whose class
/// digits are none of these. The size band in the units digit of a ranked class (10 to 19 is p0,
/// 20 to 29 is p1, 30 to 39 is p2) is not part of the class; [`waiter_band`] reads it.
#[cfg(unix)]
fn waiter_class(name: &str) -> Option<u8> {
    let first = name.split('-').next()?;
    if first.len() != 20 || !first.bytes().all(|b| b.is_ascii_digit()) || !first.starts_with("00") {
        return None;
    }
    match first[2..4].parse::<u8>().ok()? {
        CLASS_LANDING => Some(CLASS_LANDING),
        c @ CLASS_P0..=RANKED_CLASS_MAX => Some(c - c % 10),
        _ => None,
    }
}

/// The name of a waiting file `name` once its waiter takes the p0 place: the p0 class, the
/// waiter's own first arrival `arrival_us` (microseconds) and its own pid and end. `None` when
/// the name is not `<20 digits>-<pid>-<end>`, when the waiter is the landing or already in the p0
/// place with size band 0, and when the arrival does not fit sixteen digits. The waiter passes the
/// newer p0 waiters of band 0 and every unranked one and stays behind an older p0 waiter of band
/// 0. The new name has size band 0 whatever band the old one had, so a big check that waited the
/// age cap, a p0 one included, is not held back by smaller ones
/// (SPEC-20261219-queue-size-order REQ-6).
#[cfg(unix)]
fn aged_name(name: &str, arrival_us: u128) -> Option<String> {
    let in_place = match waiter_class(name) {
        Some(CLASS_LANDING) => true,
        Some(CLASS_P0) => waiter_band(name) == Some(0),
        _ => false,
    };
    if arrival_us >= ARRIVAL_US_LIMIT || in_place {
        return None;
    }
    let (first, rest) = name.split_once('-')?;
    let mut tail = rest.split('-');
    let (pid, end) = (tail.next()?, tail.next()?);
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if first.len() != 20 || !digits(first) || !digits(pid) || !digits(end) || tail.next().is_some()
    {
        return None;
    }
    let stamp = u128::from(CLASS_P0) * ARRIVAL_US_LIMIT + arrival_us;
    Some(format!("{stamp:020}-{pid}-{end}"))
}

/// Whether a waiter of `class` that has waited `waited_secs` takes the p0 place now: it has
/// waited at least `cap` seconds, and it is neither the landing nor p0 already.
#[cfg(unix)]
fn should_age(class: Option<u8>, waited_secs: u64, cap: u64) -> bool {
    waited_secs >= cap && !matches!(class, Some(c) if c <= CLASS_P0)
}

/// [`should_age`] for the waiting file `name`: also true for a p0 waiter in a size band above 0,
/// which takes band 0 of the p0 place once it has waited the cap.
#[cfg(unix)]
fn should_age_name(name: &str, waited_secs: u64, cap: u64) -> bool {
    should_age(waiter_class(name), waited_secs, cap)
        || (waited_secs >= cap
            && waiter_class(name) == Some(CLASS_P0)
            && waiter_band(name).is_some_and(|b| b > 0))
}

/// The card a ranked caller queues for: its name (`C-<number>`) and the class its priority gives.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct CardRank {
    /// The card's name, `C-<number>`.
    card: String,
    /// The class of the card's priority: [`CLASS_P0`], [`CLASS_P1`] or [`CLASS_P2`].
    class: u8,
}

/// One reservation of the ledger that a card choice reads: the card, its priority label and the
/// worktree the reservation names.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct CardRow {
    card: i64,
    priority: String,
    worktree: PathBuf,
}

/// The number in a priority label (`p0` is 0); a label that is not `p<digits>` sorts last.
#[cfg(unix)]
fn priority_number(label: &str) -> u8 {
    label
        .strip_prefix('p')
        .and_then(|n| n.parse::<u8>().ok())
        .unwrap_or(u8::MAX)
}

/// The rank of the caller whose worktree is `worktree`, from the reservation `rows`: among the
/// rows whose stored worktree is the same folder (each is resolved, so a link, a trailing dot or
/// a spelling through another path still matches; a path that cannot be resolved matches
/// nothing), the lowest priority number, then the lowest card number. `None` when no row matches,
/// when `worktree` cannot be resolved, and when the best card has no rank (p3, or a label that
/// cannot be read). Reads the file system only to resolve paths.
#[cfg(unix)]
fn pick_card_rank(rows: &[CardRow], worktree: &Path) -> Option<CardRank> {
    let root = std::fs::canonicalize(worktree).ok()?;
    let best = rows
        .iter()
        .filter(|r| std::fs::canonicalize(&r.worktree).is_ok_and(|p| p == root))
        .min_by_key(|r| (priority_number(&r.priority), r.card))?;
    Some(CardRank {
        card: format!("C-{}", best.card),
        class: priority_class(&best.priority)?,
    })
}

/// How long the card lookup waits for a ledger that another process is writing to, at most: a
/// caller that cannot read its rank in this time queues unranked.
#[cfg(unix)]
const RANK_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

/// The cap after which a waiter takes the p0 place, for the machine `m` of a debug build (`None`
/// in every release build and without `MOAI_TEST_MACHINE`): its `age_cap_secs`, else
/// [`AGE_CAP_SECS`].
#[cfg(unix)]
fn age_cap_of(m: Option<&Machine>) -> u64 {
    m.and_then(|m| m.age_cap_secs).unwrap_or(AGE_CAP_SECS)
}

/// The cap after which a waiter takes the p0 place, in seconds: [`AGE_CAP_SECS`], or the number a
/// debug build is injected with (`age_cap_secs` of `MOAI_TEST_MACHINE`).
#[cfg(unix)]
fn age_cap_secs() -> u64 {
    age_cap_of(injected_machine().as_ref())
}

/// The rank of the card `card` with the priority label `priority`, as an injected machine gives
/// it: both must be there, the card non-empty and the priority one of p0 to p2.
#[cfg(unix)]
fn rank_from_keys(card: Option<&str>, priority: Option<&str>) -> Option<CardRank> {
    let card = card.filter(|c| !c.is_empty())?;
    Some(CardRank {
        card: card.to_string(),
        class: priority_class(priority?)?,
    })
}

/// What an injected machine says about the caller's rank: `None` when it asks for the real ledger
/// lookup (`rank_from=ledger`), otherwise `Some` of the rank its `card` and `priority` keys give
/// (a machine without them gives `Some(None)`: no rank, and the ledger is never read).
#[cfg(unix)]
fn machine_rank(m: &Machine) -> Option<Option<CardRank>> {
    (!m.rank_from_ledger).then(|| rank_from_keys(m.card.as_deref(), m.priority.as_deref()))
}

/// The reservations of the ledger that name a worktree: held ones (`held`, `held_for_review`,
/// `expired_candidate`) of a card that is active or in review.
#[cfg(unix)]
fn card_rows(conn: &rusqlite::Connection) -> rusqlite::Result<Vec<CardRow>> {
    let mut stmt = conn.prepare(
        "SELECT c.card_id, c.priority, r.worktree \
         FROM reservation r JOIN card c ON c.card_id = r.card_id \
         WHERE r.status IN ('held', 'held_for_review', 'expired_candidate') \
           AND c.state IN ('active', 'review') AND r.worktree IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(CardRow {
            card: row.get(0)?,
            priority: row.get(1)?,
            worktree: PathBuf::from(row.get::<_, String>(2)?),
        })
    })?;
    rows.collect()
}

/// The rank of the checkout `root` in the ledger of the project `project_id` under `home`: opens
/// the ledger read-only for at most [`RANK_WAIT`], reads the reservations and picks the card
/// ([`pick_card_rank`]). Any failure is no rank.
#[cfg(unix)]
fn rank_in_ledger(home: &Path, project_id: &str, root: &Path) -> Option<CardRank> {
    let ledger = crate::ledger::open::open_read_only_within(home, project_id, RANK_WAIT).ok()?;
    let rows = card_rows(ledger.conn()).ok()?;
    pick_card_rank(&rows, root)
}

/// The rank of the checkout `root`: its project's id from the profile, then [`rank_in_ledger`].
/// A checkout without a profile has no rank.
#[cfg(unix)]
fn rank_of_checkout(home: &Path, root: &Path) -> Option<CardRank> {
    let project_id = crate::project_id::read(root).ok()??;
    rank_in_ledger(home, &project_id, root)
}

/// The rank of the caller that runs in `cwd`, or `None` when it has none. A debug build with
/// `MOAI_TEST_MACHINE` never reads the ledger: the rank comes from the machine's `card` and
/// `priority` keys ([`machine_rank`]) unless it says `rank_from=ledger`. Otherwise the checkout
/// that holds `cwd` is looked up in the ledger of its project under the user's home. Every
/// failure (no git, no profile, no ledger, a busy ledger, an unreadable one) is no rank, never an
/// error, and the lookup waits at most [`RANK_WAIT`] for the ledger.
#[cfg(unix)]
fn card_rank(cwd: &Path) -> Option<CardRank> {
    if let Some(rank) = injected_machine().as_ref().and_then(machine_rank) {
        return rank;
    }
    let root = crate::lane_env::worktree_root(cwd).ok()?;
    let home = crate::ledger::command::resolve_home(None).ok()?;
    rank_of_checkout(&home, &root)
}

/// What a waiting file's note says about the card behind its waiter: the card's name and the
/// class of its priority. Either is `None` when the note has none (an unranked waiter, the
/// landing, a key of the wrong type).
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct RankNote {
    card: Option<String>,
    class: Option<u8>,
}

/// [`queue_note`], with the card and its priority label added when the caller has a rank. Without
/// a rank, and for a class that is no card priority, the bytes are exactly those of
/// [`queue_note`]; a reader that knows nothing of the rank reads the project and the landing
/// flag as it always did.
#[cfg(unix)]
fn queue_note_ranked(project: Option<&str>, landing: bool, rank: Option<&CardRank>) -> String {
    let Some((rank, label)) = rank.and_then(|r| class_label(r.class).map(|l| (r, l))) else {
        return queue_note(project, landing);
    };
    if rank.class == CLASS_LANDING {
        return queue_note(project, landing);
    }
    format!(
        "{}\n",
        serde_json::json!({
            "project": project.unwrap_or(""),
            "landing": landing,
            "card": rank.card,
            "priority": label,
        })
    )
}

/// The rank a note holds. `None` for a note that cannot be read (empty, not JSON, not an
/// object): its waiter may still be writing it. A readable note without a rank gives a
/// [`RankNote`] with no card and no class.
#[cfg(unix)]
fn parse_rank_note(bytes: &[u8]) -> Option<RankNote> {
    let value = serde_json::from_slice::<Value>(bytes).ok()?;
    value.as_object()?;
    Some(RankNote {
        card: value
            .get("card")
            .and_then(Value::as_str)
            .filter(|c| !c.is_empty())
            .map(str::to_string),
        class: value
            .get("priority")
            .and_then(Value::as_str)
            .and_then(priority_class),
    })
}

/// What `status` tells of one waiter: its priority label (`landing`, `p0` to `p2`, none for an
/// unranked one), the reason for its place in a sentence, and whether it was moved up. The
/// priority comes from the name, which is right even when the note is empty; the card comes from
/// the note. A waiter is moved up when its name says p0 and its note says another priority or
/// none; a note that cannot be read (`None`) never says so.
#[cfg(unix)]
fn waiter_view(name: &str, note: Option<&RankNote>) -> (Option<&'static str>, String, bool) {
    let class = waiter_class(name);
    let priority = class.and_then(class_label);
    let aged = class == Some(CLASS_P0) && note.is_some_and(|n| n.class != Some(CLASS_P0));
    let card = note.and_then(|n| n.card.as_deref());
    let reason = if class == Some(CLASS_LANDING) {
        "queued as the landing, ahead of every other waiter".to_string()
    } else if aged {
        let who = card.unwrap_or("this waiter");
        let was = match note.and_then(|n| n.class).and_then(class_label) {
            Some(label) => format!("priority {label}"),
            None => "no card priority".to_string(),
        };
        format!(
            "{who} had {was} and waited past the age cap; it queues in the p0 place and keeps its arrival order"
        )
    } else if let Some(label) = priority {
        let who = card.unwrap_or("its card");
        format!(
            "{who} has priority {label}: it queues ahead of lower priorities and in arrival order within its own"
        )
    } else {
        "no card priority: it queues in arrival order behind every ranked waiter".to_string()
    };
    (priority, reason, aged)
}

/// The pid a waiting file names (`<digits>-<pid>` or `<digits>-<pid>-<max>`); `None` for any
/// other name, a pid outside `1..=i32::MAX`, or empty parts. A name that is not a waiter's own
/// is never cleaned up.
#[cfg(unix)]
fn waiter_pid(name: &str) -> Option<i64> {
    let parts: Vec<&str> = name.split('-').collect();
    if !(2..=3).contains(&parts.len())
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    parts[1]
        .parse::<i64>()
        .ok()
        .filter(|p| (1..=i64::from(i32::MAX)).contains(p))
}

/// How many parents [`is_ancestor`] climbs before it gives up: a process tree this deep, or a
/// parent chain that loops, is no tree to reuse a slot from.
#[cfg(unix)]
const ANCESTOR_STEPS: usize = 64;

/// Whether `ancestor` is a proper ancestor of `start`: climbing the parents `parent_of` answers,
/// from `start` upward, reaches it within [`ANCESTOR_STEPS`] steps. A parent that cannot be read,
/// pid 1 and a pid below it end the climb with `false`; `start` is never its own ancestor (card
/// C-841, the process-tree reuse of a held slot).
#[cfg(unix)]
pub fn is_ancestor(ancestor: i64, start: i64, parent_of: impl Fn(i64) -> Option<i64>) -> bool {
    let mut at = start;
    for _ in 0..ANCESTOR_STEPS {
        match parent_of(at) {
            Some(p) if p == ancestor => return true,
            Some(p) if p > 1 => at = p,
            _ => return false,
        }
    }
    false
}

/// A caller that has queued this many seconds says who holds the slots it waits for, and says it
/// again each time as long passes (card C-841, C-803 criterion 3).
#[cfg(unix)]
pub const LONG_WAIT_SECS: u64 = 600;

/// A slot whose holder has held it this many seconds is marked `stalled` in `status`: a candidate
/// for a look, never proof (the holder may be a long check that is working).
pub const STALLED_AFTER_SECS: u64 = 1800;

/// The `phase` of a slot record whose holder runs a check command under the slot
/// (SPEC-20261218-batch-slot-idle-release REQ-4). A holder with no check to run gives the slot
/// back, so no other phase is written.
#[cfg(unix)]
pub const PHASE_CHECKING: &str = "checking";

/// The longest a run from the `--short` folder lasts, in seconds (user pick 2026-12-05, card C-841,
/// C-803 criterion 7): 15 minutes. A short run is the kind that does not queue behind the long
/// checks, so it must stay short.
pub const SHORT_TIME_LIMIT: u64 = 900;

/// The most slots the `--short` folder gives at once (SPEC-20261205-heavy-slot-guards D-4: one or
/// two). A caller's `--max` or the limits file may name fewer, never more.
pub const SHORT_MAX_SLOTS: usize = 2;

/// The cap of a `--short` run in seconds: [`SHORT_TIME_LIMIT`], or the number a debug build is
/// injected with (`short_limit_secs` of `MOAI_TEST_MACHINE`).
#[cfg(unix)]
fn short_limit_secs() -> u64 {
    injected_machine()
        .and_then(|m| m.short_limit_secs)
        .unwrap_or(SHORT_TIME_LIMIT)
}

/// The time limit a command runs under: what the caller asked for (`None` is
/// [`DEFAULT_TIME_LIMIT`], an explicit zero is no limit), and, for a run from the `--short`
/// folder (`cap` is its cap), never more than `cap`: a short run asked to be unlimited or longer
/// still ends at the cap. A zero result means no limit.
pub fn run_limit(
    requested: Option<std::time::Duration>,
    cap: Option<std::time::Duration>,
) -> std::time::Duration {
    let asked = requested.unwrap_or(std::time::Duration::from_secs(DEFAULT_TIME_LIMIT));
    match cap {
        Some(cap) if asked.is_zero() || asked > cap => cap,
        _ => asked,
    }
}

/// The seconds after which a queued caller says who holds the slots: [`LONG_WAIT_SECS`], or the
/// number a debug build is injected with (`long_wait_secs` of `MOAI_TEST_MACHINE`).
#[cfg(unix)]
fn long_wait_secs() -> u64 {
    injected_machine()
        .and_then(|m| m.long_wait_secs)
        .unwrap_or(LONG_WAIT_SECS)
}

/// The seconds a waiting file `name` has waited at `now_ns` (nanoseconds since the epoch), from
/// the arrival stamp its name starts with: nanoseconds, or microseconds for the front place
/// ([`waiting_stamp`]; a stamp below 10^17 is the microsecond one). A name with a card priority
/// class ([`waiter_class`]: p0 to p2) holds its arrival in microseconds in its last sixteen
/// digits, which an aged waiter keeps from its first arrival. `None` when the name does not
/// start with digits.
#[cfg(unix)]
pub fn waiter_wait_secs(name: &str, now_ns: u128) -> Option<u64> {
    let first = name.split('-').next()?;
    if first.is_empty() || !first.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let arrived_ns = if matches!(waiter_class(name), Some(CLASS_P0 | CLASS_P1 | CLASS_P2)) {
        first[4..].parse::<u128>().ok()?.saturating_mul(1_000)
    } else {
        let stamp: u128 = first.parse().ok()?;
        if stamp >= 100_000_000_000_000_000 {
            stamp
        } else {
            stamp.saturating_mul(1_000)
        }
    };
    u64::try_from(now_ns.saturating_sub(arrived_ns) / 1_000_000_000).ok()
}

/// The line a caller that has waited `waited` seconds prints about the slot held the longest:
/// `heavy-slot: waited <n>s for a slot; the longest holder is <name> in slot <i>, held <m>s
/// (pid <p>, <program>)`, and `; it may be stalled` once that hold passes
/// [`STALLED_AFTER_SECS`]. `entry` is a held slot's `status` entry. Only the program's own name
/// is told, never its arguments (they may hold a token), like the dead-holder warning of
/// `status`. `None` when the entry lacks a name, a slot, a pid or a hold time.
pub fn long_wait_line(waited: u64, entry: &Value) -> Option<String> {
    let name = entry["name"].as_str()?;
    let slot = entry["slot"].as_u64()?;
    let held = entry["held_secs"].as_u64()?;
    let pid = entry["pid"].as_i64()?;
    let program = entry["command"][0]
        .as_str()
        .and_then(|c| c.rsplit('/').next())
        .filter(|c| !c.is_empty())
        .unwrap_or("?");
    let stalled = if held >= STALLED_AFTER_SECS {
        "; it may be stalled"
    } else {
        ""
    };
    Some(format!(
        "heavy-slot: waited {waited}s for a slot; the longest holder is {name} in slot {slot}, held {held}s (pid {pid}, {program}){stalled}"
    ))
}

/// The largest limits file read; a bigger one is refused, not cut.
const LIMITS_FILE_MAX_BYTES: u64 = 4096;

/// `limits.json`: every key optional, any other key refused.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitsFile {
    pub max: Option<usize>,
    pub min_free_gb: Option<u64>,
    pub max_swap_pct: Option<u64>,
    pub min_mem_free_pct: Option<u64>,
    pub min_cpu_free_pct: Option<u64>,
    /// 0 to [`MAX_LOAD_PCT_LIMIT`]; 0 switches the load rule off (card C-854).
    pub max_load_pct: Option<u64>,
    /// 0 to [`MAX_PROC_PCT_LIMIT`]; 0 switches the process rule off
    /// (SPEC-20261217-check-tool-rules REQ-7).
    pub max_proc_pct: Option<u64>,
    /// `"max": "auto"` was written: the slot count comes from the machine ([`auto_slots`]).
    /// Never read from the file under this name: [`read_limits_in`] sets it.
    #[serde(skip)]
    pub auto: bool,
}

impl LimitsFile {
    /// The machine's slot count this file gives: the machine-sized count for `"max": "auto"`,
    /// else `max`, else [`DEFAULT_MAX`].
    pub fn slots(&self) -> usize {
        if self.auto {
            let (cores, mem_gb) = machine_size();
            auto_slots(cores, mem_gb)
        } else {
            self.max.unwrap_or(DEFAULT_MAX)
        }
    }

    /// The load threshold in percent of the CPUs: the file's, else [`AUTO_LOAD_PCT`] for an
    /// `auto` machine, else 0 (off).
    pub fn load_pct(&self) -> u64 {
        self.max_load_pct
            .unwrap_or(if self.auto { AUTO_LOAD_PCT } else { 0 })
    }
}

/// The limits file in `folder`: `None` when there is none. A path that is not a plain file
/// (a symlink, even to a valid file, or a folder), a file over 4096 bytes, JSON that does not
/// parse, an unknown key or `max` 0 is an error — the caller runs nothing. For the default
/// folder without a file of its own, the earlier folder's file is read by the same rules.
pub fn read_limits_file(folder: &Path) -> Result<Option<LimitsFile>> {
    match read_limits_in(folder)? {
        Some(f) => Ok(Some(f)),
        None => match earlier_dir(folder) {
            Some(earlier) => read_limits_in(&earlier),
            None => Ok(None),
        },
    }
}

fn read_limits_in(folder: &Path) -> Result<Option<LimitsFile>> {
    use std::io::Read;
    let path = folder.join(LIMITS_FILE);
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if !meta.file_type().is_file() {
        return Err(format!(
            "{}: not a plain file (symlink, FIFO, device or folder)",
            path.display()
        ));
    }
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = o
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(LIMITS_FILE_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() as u64 > LIMITS_FILE_MAX_BYTES {
        return Err(format!(
            "{}: larger than {LIMITS_FILE_MAX_BYTES} bytes",
            path.display()
        ));
    }
    // An object only: serde would also read a struct from a JSON array.
    let mut value: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if !value.is_object() {
        return Err(format!("{}: not a JSON object", path.display()));
    }
    // `"max": "auto"` (card C-854): taken out of the value before serde reads `max` as a number,
    // and remembered. Any other text stays and is refused by serde as before.
    let auto = value
        .get("max")
        .and_then(Value::as_str)
        .is_some_and(|s| s == "auto");
    if auto {
        if let Some(o) = value.as_object_mut() {
            o.remove("max");
        }
    }
    if let Some(v) = value.get("max_load_pct").filter(|v| !v.is_null()) {
        if v.as_u64().is_none_or(|p| p > MAX_LOAD_PCT_LIMIT) {
            return Err(format!(
                "{}: max_load_pct must be a whole number from 0 to {MAX_LOAD_PCT_LIMIT} (0 switches the rule off), not {v}",
                path.display()
            ));
        }
    }
    if let Some(v) = value.get("max_proc_pct").filter(|v| !v.is_null()) {
        if v.as_u64().is_none_or(|p| p > MAX_PROC_PCT_LIMIT) {
            return Err(format!(
                "{}: max_proc_pct must be a whole number from 0 to {MAX_PROC_PCT_LIMIT} (0 switches the rule off), not {v}",
                path.display()
            ));
        }
    }
    // Read from the value before serde sees it, so the refusal names the key: a negative
    // number, a text or a fraction would otherwise only say "expected u64".
    // `null` means the key is not set, as for every other key.
    if let Some(v) = value.get("min_cpu_free_pct").filter(|v| !v.is_null()) {
        if v.as_u64().is_none_or(|p| p > 100) {
            return Err(format!(
                "{}: min_cpu_free_pct must be a whole number from 0 to 100 (0 switches the rule off), not {v}",
                path.display()
            ));
        }
    }
    let mut file: LimitsFile =
        serde_json::from_value(value).map_err(|e| format!("{}: {e}", path.display()))?;
    file.auto = auto;
    if file.max == Some(0) {
        return Err(format!("{}: max must be at least 1", path.display()));
    }
    Ok(Some(file))
}

/// The limits a run uses: the stricter of the file (or the defaults) and the caller's flags —
/// a flag only tightens (#2930 D-b), so no caller turns a limit off. Also one note per caller
/// value that a stricter file or default overrode.
pub fn effective(
    file: Option<&LimitsFile>,
    caller_max: Option<usize>,
    caller_free: Option<u64>,
    caller_swap: Option<u64>,
    caller_mem_free: Option<u64>,
) -> (usize, Limits, Vec<String>) {
    let base_max = file.map_or(DEFAULT_MAX, LimitsFile::slots);
    let base_free = file
        .and_then(|f| f.min_free_gb)
        .unwrap_or(DEFAULT_LIMITS.min_free_gb);
    let base_swap = file
        .and_then(|f| f.max_swap_pct)
        .unwrap_or(DEFAULT_LIMITS.max_swap_pct);
    let base_mem_free = file
        .and_then(|f| f.min_mem_free_pct)
        .unwrap_or(DEFAULT_LIMITS.min_mem_free_pct);
    // No caller flag for the CPU rule: the machine's file is the one place that sets it.
    let min_cpu_free_pct = file
        .and_then(|f| f.min_cpu_free_pct)
        .unwrap_or(DEFAULT_LIMITS.min_cpu_free_pct);
    // The load rule, likewise the file's alone: its own value, else on for an `auto` machine.
    let max_load_pct = file.map_or(DEFAULT_LIMITS.max_load_pct, LimitsFile::load_pct);
    // The process rule, likewise the file's alone: no caller flag turns it on or off.
    let max_proc_pct = file
        .and_then(|f| f.max_proc_pct)
        .unwrap_or(DEFAULT_LIMITS.max_proc_pct);
    let source = if file.is_some() {
        LIMITS_FILE
    } else {
        "the default"
    };
    let mut notes = Vec::new();
    let mut note = |flag: &str, given: String, used: String| {
        notes.push(format!(
            "heavy-slot: {flag} {given} is looser than {source} ({used}); using {used}"
        ));
    };
    let max = match caller_max {
        Some(c) if c > base_max => {
            note("--max", c.to_string(), base_max.to_string());
            base_max
        }
        Some(c) => c,
        None => base_max,
    };
    let min_free_gb = match caller_free {
        Some(c) if c < base_free => {
            note("--min-free-gb", c.to_string(), base_free.to_string());
            base_free
        }
        Some(c) => c,
        None => base_free,
    };
    let max_swap_pct = match caller_swap {
        Some(c) if c > base_swap => {
            note("--max-swap-pct", c.to_string(), base_swap.to_string());
            base_swap
        }
        Some(c) => c,
        None => base_swap,
    };
    let min_mem_free_pct = match caller_mem_free {
        Some(c) if c < base_mem_free => {
            note(
                "--min-mem-free-pct",
                c.to_string(),
                base_mem_free.to_string(),
            );
            base_mem_free
        }
        Some(c) => c,
        None => base_mem_free,
    };
    (
        max,
        Limits {
            min_free_gb,
            max_swap_pct,
            min_mem_free_pct,
            min_cpu_free_pct,
            max_load_pct,
            max_proc_pct,
            // The machine's own count, whatever range the caller narrowed itself to.
            machine_max: base_max,
        },
        notes,
    )
}

/// The limits `heavy-slot-acquire` uses in `folder`: its limits file read and the caller's
/// values applied by [`effective`]. An unusable limits file is an error — the caller runs nothing
/// and exits [`REFUSED`].
pub fn resolve(
    folder: &Path,
    caller_max: Option<usize>,
    caller_free: Option<u64>,
    caller_swap: Option<u64>,
    caller_mem_free: Option<u64>,
) -> Result<(usize, Limits, Vec<String>)> {
    let file = read_limits_file(folder)?;
    Ok(effective(
        file.as_ref(),
        caller_max,
        caller_free,
        caller_swap,
        caller_mem_free,
    ))
}

/// The memory readings of a machine that reports memory pressure (macOS, card C-88); each part
/// is `None` when the system does not give it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Memory {
    /// `kern.memorystatus_vm_pressure_level`: 1 normal, 2 warn, 4 critical.
    pub pressure_level: Option<u64>,
    /// `kern.memorystatus_level`: the free percentage `memory_pressure` prints.
    pub free_pct: Option<u64>,
}

/// What the limits are judged on: free bytes, swap percent, the memory readings of a machine
/// that has them (`None` on Linux, which is judged on swap) and the calling user's process
/// count and limit (SPEC-20261217-check-tool-rules REQ-5; `None` where the system gives none).
struct Machine {
    free: Option<u64>,
    /// The injected reclaimable bytes (`reclaim_gb`), for [`machine_line`] alone; never set from
    /// the real machine and never judged.
    reclaim: Option<u64>,
    swap: Option<u64>,
    memory: Option<Memory>,
    /// The calling user's live process count (`procs`), or `None` where the system gives none.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    procs: Option<u64>,
    /// The calling user's process limit (`proc_limit`), or `None` likewise.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    proc_limit: Option<u64>,
    /// The injected CPU free percentage (`cpu_free_pct`); never set from the real machine, whose
    /// CPU is read by [`CpuGauge`] over two readings.
    #[cfg_attr(not(unix), allow(dead_code))]
    cpu_free_pct: Option<u64>,
    /// The injected CPU count (`cpu_cores`).
    #[cfg_attr(not(unix), allow(dead_code))]
    cpu_cores: Option<u64>,
    /// The injected memory in whole GB (`mem_gb`), for the `auto` slot count.
    mem_gb: Option<u64>,
    /// The injected 1-minute load average (`load1`); a machine injected without it gives none.
    #[cfg_attr(not(unix), allow(dead_code))]
    load1: Option<f64>,
    /// The injected seconds after which a queued caller says who holds the slots
    /// (`long_wait_secs`), in place of [`LONG_WAIT_SECS`].
    #[cfg_attr(not(unix), allow(dead_code))]
    long_wait_secs: Option<u64>,
    /// The injected cap of a `--short` run in seconds (`short_limit_secs`), in place of
    /// [`SHORT_TIME_LIMIT`].
    #[cfg_attr(not(unix), allow(dead_code))]
    short_limit_secs: Option<u64>,
    /// The injected card name (`card`, `C-12`): with `priority` it is the caller's rank when the
    /// machine is injected, and the ledger is not read ([`machine_rank`]).
    #[cfg_attr(not(unix), allow(dead_code))]
    card: Option<String>,
    /// The injected priority label of that card (`priority`, `p0` to `p3`).
    #[cfg_attr(not(unix), allow(dead_code))]
    priority: Option<String>,
    /// Whether the injected machine still wants the real ledger lookup (`rank_from=ledger`).
    #[cfg_attr(not(unix), allow(dead_code))]
    rank_from_ledger: bool,
    /// The injected seconds after which a waiter takes the p0 place (`age_cap_secs`), in place
    /// of [`AGE_CAP_SECS`].
    #[cfg_attr(not(unix), allow(dead_code))]
    age_cap_secs: Option<u64>,
    /// The injected planned test-target count (`targets`), read when the caller announced none
    /// ([`request_targets`]); a debug-build seam for the size band of the queue name.
    #[cfg_attr(not(unix), allow(dead_code))]
    targets: Option<usize>,
}

/// The machine a debug build is told to have: `MOAI_TEST_MACHINE`, or `None` when it is unset
/// and in every release build, which never reads it. The value is
/// `free_gb=<n>,swap_pct=<n>[,pressure=<n>,mem_free_pct=<n>][,cpu_free_pct=<0..100>,cpu_cores=<n>]`
/// (or `@<file>` holding that text, read on every call so a test can change the machine during
/// a wait); a `pressure` or `mem_free_pct` key makes it a machine with memory readings (macOS). A
/// machine that is injected without a `cpu_free_pct` key gives no CPU reading at all. The keys
/// `card=<C-n>` and `priority=<p0..p3>` give the caller's card rank in place of the ledger,
/// `rank_from=ledger` asks for the real ledger lookup after all, and `age_cap_secs=<n>` sets the
/// age cap. `reclaim_gb=<n>` is the second disk value macOS would give ([`machine_line`]).
fn injected_machine() -> Option<Machine> {
    #[cfg(debug_assertions)]
    if let Ok(mut s) = std::env::var("MOAI_TEST_MACHINE") {
        if let Some(file) = s.strip_prefix('@') {
            s = std::fs::read_to_string(file).unwrap_or_default();
        }
        return Some(parse_machine(&s));
    }
    None
}

/// The machine a `MOAI_TEST_MACHINE` text describes. A key that is unknown, has no value or whose
/// value does not parse leaves its field empty.
#[cfg(any(debug_assertions, test))]
fn parse_machine(text: &str) -> Machine {
    let mut m = Machine {
        free: None,
        reclaim: None,
        swap: None,
        memory: None,
        procs: None,
        proc_limit: None,
        cpu_free_pct: None,
        cpu_cores: None,
        mem_gb: None,
        load1: None,
        long_wait_secs: None,
        short_limit_secs: None,
        card: None,
        priority: None,
        rank_from_ledger: false,
        age_cap_secs: None,
        targets: None,
    };
    for part in text.trim().split(',') {
        match part.split_once('=') {
            Some(("free_gb", v)) => m.free = v.parse::<u64>().ok().map(|g| g * 1_000_000_000),
            Some(("reclaim_gb", v)) => m.reclaim = v.parse::<u64>().ok().map(|g| g * 1_000_000_000),
            Some(("swap_pct", v)) => m.swap = v.parse().ok(),
            Some(("pressure", v)) => {
                m.memory.get_or_insert_with(Memory::default).pressure_level = v.parse().ok()
            }
            Some(("mem_free_pct", v)) => {
                m.memory.get_or_insert_with(Memory::default).free_pct = v.parse().ok()
            }
            Some(("cpu_free_pct", v)) => m.cpu_free_pct = v.parse().ok(),
            Some(("cpu_cores", v)) => m.cpu_cores = v.parse().ok(),
            Some(("procs", v)) => m.procs = v.parse().ok(),
            Some(("proc_limit", v)) => m.proc_limit = v.parse().ok(),
            Some(("mem_gb", v)) => m.mem_gb = v.parse().ok(),
            Some(("load1", v)) => m.load1 = v.parse().ok(),
            Some(("long_wait_secs", v)) => m.long_wait_secs = v.parse().ok(),
            Some(("short_limit_secs", v)) => m.short_limit_secs = v.parse().ok(),
            Some(("card", v)) => m.card = Some(v.to_string()),
            Some(("priority", v)) => m.priority = Some(v.to_string()),
            Some(("rank_from", v)) => m.rank_from_ledger = v == "ledger",
            Some(("age_cap_secs", v)) => m.age_cap_secs = v.parse().ok(),
            Some(("targets", v)) => m.targets = v.parse().ok(),
            _ => {}
        }
    }
    m
}

/// The machine now: the injected one in a debug build that has one ([`injected_machine`]),
/// otherwise the system's readings.
fn measured(folder: &Path) -> Machine {
    if let Some(m) = injected_machine() {
        return m;
    }
    let procs = sys::procs();
    Machine {
        free: sys::free_bytes(folder),
        reclaim: None,
        swap: sys::swap_pct(),
        memory: sys::memory(),
        procs: procs.map(|(p, _)| p),
        proc_limit: procs.map(|(_, l)| l),
        cpu_free_pct: None,
        cpu_cores: None,
        mem_gb: None,
        load1: None,
        long_wait_secs: None,
        short_limit_secs: None,
        card: None,
        priority: None,
        rank_from_ledger: false,
        age_cap_secs: None,
        targets: None,
    }
}

/// SPEC-20261217-check-tool-rules: the injected `procs` and `proc_limit` keys reach the machine
/// the refusal rule reads.
#[cfg(any(debug_assertions, test))]
#[test]
fn injected_process_keys_reach_the_machine() {
    let m = parse_machine("free_gb=100,procs=391,proc_limit=400");
    assert_eq!(m.procs, Some(391));
    assert_eq!(m.proc_limit, Some(400));
    let m = parse_machine("free_gb=100");
    assert_eq!(m.procs, None);
    assert_eq!(m.proc_limit, None);
}

/// SPEC-20261217-check-tool-rules REQ-5, REQ-6: the readings behind [`sys::procs`] are the
/// calling user's live process count and the user's process limit. On macOS the count is
/// cross-checked against the process table `ps` lists for the same user, which pins the entry
/// size the answer's length is divided by; on an OS without the readings the answer is `None`,
/// which keeps the rule off there (REQ-6).
#[test]
fn the_process_readings_match_the_process_table() {
    #[cfg(target_os = "macos")]
    {
        let (procs, limit) = sys::procs().expect("macOS gives the process readings");
        assert!(procs > 0, "no processes counted for this user: {procs}");
        assert!(
            limit >= procs,
            "the limit {limit} is under the count {procs}"
        );
        let out = std::process::Command::new("ps")
            .args(["-U", &unsafe { libc::getuid() }.to_string(), "-o", "pid="])
            .output()
            .expect("ps runs");
        assert!(out.status.success(), "ps failed");
        let listed = String::from_utf8_lossy(&out.stdout).lines().count();
        // The two reads are milliseconds apart, so the sets differ by a process or two at
        // most; a wrong entry size would bend the count by more than the window.
        let close = (procs as i64 - listed as i64).abs() <= 3
            && (procs as f64 / listed.max(1) as f64 - 1.0).abs() < 0.01;
        assert!(
            close,
            "the count {procs} does not match the process table's {listed} for this user"
        );
    }
    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(
            sys::procs(),
            None,
            "an OS without readings answers None, keeping the rule off (REQ-6)"
        );
    }
}

/// One CPU tick reading as a pair `(idle, total)`, wrapping at 32 bits: the macOS counters
/// are 32 bits wide and wrap, and a difference over a short pause is far below 2^31, so the
/// wrapped difference is the true one.
#[cfg(unix)]
type Ticks = (u32, u32);

/// The share of the CPU that was idle between two tick readings, in whole percent (rounded
/// down), or `None` when the readings give no usable difference: no tick passed, or the total
/// went backwards (a difference above 2^31 cannot be a wrapped short pause).
#[cfg(unix)]
fn cpu_free_pct(prev: Ticks, next: Ticks) -> Option<u64> {
    let total = next.1.wrapping_sub(prev.1);
    let idle = next.0.wrapping_sub(prev.0);
    if total == 0 || total > i32::MAX as u32 {
        return None;
    }
    Some(u64::from(idle.min(total)) * 100 / u64::from(total))
}

/// The `(idle, total)` ticks of the first `cpu ` line of a `/proc/stat` text: idle counts the
/// idle and iowait fields, total the first eight fields (user, nice, system, idle, iowait, irq,
/// softirq, steal; guest time is already inside user). `None` when there is no such line or a
/// field is not a number. Cut to 32 bits like [`Ticks`].
#[cfg(all(unix, any(target_os = "linux", test)))]
fn parse_proc_stat(text: &str) -> Option<Ticks> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let fields = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(|f| f.parse::<u64>().ok())
        .collect::<Option<Vec<u64>>>()?;
    if fields.len() < 4 {
        return None;
    }
    let idle = fields[3].wrapping_add(fields.get(4).copied().unwrap_or(0));
    let total = fields.iter().fold(0u64, |a, f| a.wrapping_add(*f));
    Some((idle as u32, total as u32))
}

/// What a caller does at one look when it could take a slot: [`CpuStep::Wait`] for CPU
/// headroom or [`CpuStep::Run`] (take the slot).
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CpuStep {
    Run,
    Wait,
}

/// Wait while the CPU is `low` and the time already spent held back is under [`CPU_WAIT_CAP`];
/// at the cap the caller starts anyway.
#[cfg(unix)]
fn cpu_wait_decision(low: bool, waited: std::time::Duration) -> CpuStep {
    if low && waited < CPU_WAIT_CAP {
        CpuStep::Wait
    } else {
        CpuStep::Run
    }
}

/// The CPU readings a caller has taken for the CPU rule: `Some((free, cores))` of a debug build
/// that was given a machine ([`injected_machine`]; `free` is `None` without a `cpu_free_pct`
/// key), `None` when the real machine is read.
#[cfg(unix)]
fn cpu_injected() -> Option<(Option<u64>, Option<u64>)> {
    injected_machine().map(|m| (m.cpu_free_pct, m.cpu_cores))
}

/// The logical CPUs, the same count `build_jobs_cap` shares out.
#[cfg(unix)]
fn logical_cpus() -> u64 {
    std::thread::available_parallelism().map_or(1, |n| n.get()) as u64
}

/// The CPU count the CPU rule and the status report: the injected one, else the logical CPUs.
#[cfg(unix)]
fn cpu_cores() -> u64 {
    cpu_injected()
        .and_then(|(_, cores)| cores)
        .unwrap_or_else(logical_cpus)
}

/// The shortest time between the two tick readings a CPU percentage is made of.
#[cfg(unix)]
const CPU_SAMPLE_GAP: std::time::Duration = std::time::Duration::from_millis(100);

/// How long the first look reads again while the system hands out the same ticks, before the
/// reading counts as one the machine does not give.
#[cfg(unix)]
const CPU_FIRST_SAMPLE_BOUND: std::time::Duration = std::time::Duration::from_secs(2);

/// Reads the CPU free percentage turn by turn: every reading is the idle share of the ticks
/// since the last reading that differed, at least [`CPU_SAMPLE_GAP`] apart. macOS hands the
/// same counters to calls that follow each other closely, so an unchanged reading is no new
/// sample: the last percentage holds. A debug build that was given a machine reads that machine
/// instead (and takes no tick reading).
#[cfg(unix)]
struct CpuGauge {
    last: Option<(Ticks, std::time::Instant)>,
    pct: Option<u64>,
}

#[cfg(unix)]
impl CpuGauge {
    /// A gauge with its first tick reading taken now (none for an injected machine, or when the
    /// system gives none).
    fn new() -> CpuGauge {
        let last = if cpu_injected().is_some() {
            None
        } else {
            sys::cpu_ticks().map(|t| (t, std::time::Instant::now()))
        };
        CpuGauge { last, pct: None }
    }

    /// The CPU free percentage now; `None` when the machine gives no reading (never a reason
    /// to wait). The look waits out the rest of [`CPU_SAMPLE_GAP`] when the reading before it
    /// is younger. Until there is a first percentage it reads again, for at most
    /// [`CPU_FIRST_SAMPLE_BOUND`].
    fn read(&mut self) -> Option<u64> {
        if let Some((free, _)) = cpu_injected() {
            return free;
        }
        if self.last.is_none() {
            self.take(sys::cpu_ticks()?, std::time::Instant::now());
        }
        let start = std::time::Instant::now();
        loop {
            let age = self.last.map_or(CPU_SAMPLE_GAP, |(_, at)| at.elapsed());
            if age < CPU_SAMPLE_GAP {
                std::thread::sleep(CPU_SAMPLE_GAP - age);
            }
            let pct = self.take(sys::cpu_ticks()?, std::time::Instant::now());
            if pct.is_some() || start.elapsed() >= CPU_FIRST_SAMPLE_BOUND {
                return pct;
            }
            std::thread::sleep(CPU_SAMPLE_GAP);
        }
    }

    /// Adds the tick reading `now`, taken at `at`, and answers the percentage that holds after
    /// it. A reading equal to the one before it leaves the base and the percentage as they are;
    /// one that gives no usable difference keeps the percentage and becomes the base.
    fn take(&mut self, now: Ticks, at: std::time::Instant) -> Option<u64> {
        let Some((before, _)) = self.last else {
            self.last = Some((now, at));
            return self.pct;
        };
        if now != before {
            self.last = Some((now, at));
            self.pct = cpu_free_pct(before, now).or(self.pct);
        }
        self.pct
    }
}

/// Why a heavy run must not start now, or `None`. A value the system does not give is not a
/// reason to refuse (it is shown as `unknown` elsewhere). A machine with memory readings
/// (macOS) is judged on them and its swap is only shown; one without them (Linux) on swap.
/// The user's process headroom (`max_proc_pct`, SPEC-20261217-check-tool-rules REQ-5..REQ-7)
/// joins the same refusal frame when the file names the key and the system gives the readings.
pub fn over_limits(folder: &Path, limits: Limits) -> Option<String> {
    // The CPU readings are not part of these limits: low CPU is a wait ([`sys::hold`]), not a
    // refusal.
    let Machine {
        free,
        swap,
        memory,
        procs,
        proc_limit,
        ..
    } = measured(folder);
    let mut why = Vec::new();
    if let Some(b) = free {
        if b < limits.min_free_gb.saturating_mul(1_000_000_000) {
            why.push(format!(
                "disk free {:.1} GB at {} is below {} GB",
                b as f64 / 1e9,
                folder.display(),
                limits.min_free_gb
            ));
        }
    }
    match memory {
        Some(mem) => {
            if let Some(l) = mem.pressure_level {
                if l >= CRITICAL_PRESSURE_LEVEL {
                    why.push(format!(
                        "memory pressure level {l} is at the critical level {CRITICAL_PRESSURE_LEVEL}"
                    ));
                }
            }
            if let Some(p) = mem.free_pct {
                if p < limits.min_mem_free_pct {
                    why.push(format!(
                        "memory free {p}% is below {}%",
                        limits.min_mem_free_pct
                    ));
                }
            }
            if let (false, Some(p)) = (why.is_empty(), swap) {
                why.push(format!("swap use {p}% (shown only; not a limit on macOS)"));
            }
        }
        None => {
            if let Some(p) = swap {
                if p > limits.max_swap_pct {
                    why.push(format!("swap use {p}% is above {}%", limits.max_swap_pct));
                }
            }
        }
    }
    // The user's process headroom: a slot that would start at or over the `max_proc_pct` share
    // of the user's process limit refuses with the measured count and the limit named. The key
    // absent (REQ-7) and the readings missing (REQ-6) both keep the rule off.
    if limits.max_proc_pct > 0 {
        if let (Some(p), Some(l)) = (procs, proc_limit) {
            let bar = l.saturating_mul(limits.max_proc_pct) / 100;
            if p >= bar {
                why.push(format!(
                    "user processes {p} of the limit {l} reach the max_proc_pct {}% line of {bar}",
                    limits.max_proc_pct
                ));
            }
        }
    }
    (!why.is_empty()).then(|| why.join("; "))
}

/// #2930 item 6: free space (decimal GB, like the floor) under which a run that does start
/// still gets one warning line on stderr. The refusal is the floor (`min_free_gb`, default
/// 50); this mark only tells the lane the disk is getting short before the refusal comes.
pub const WARN_FREE_GB: u64 = 100;

/// The warning for a run that starts with `free` bytes left, or `None` when the system gives
/// no value or there are [`WARN_FREE_GB`] GB or more. `floor_gb` is the effective floor.
pub fn low_space_line(free: Option<u64>, floor_gb: u64, folder: &Path) -> Option<String> {
    let b = free.filter(|&b| b < WARN_FREE_GB.saturating_mul(1_000_000_000))?;
    Some(format!(
        "free disk space is under {WARN_FREE_GB} GB (disk free {:.1} GB at {}); the floor is {floor_gb} GB",
        b as f64 / 1e9,
        folder.display()
    ))
}

/// Where a wrapped command runs, for [`build_folder_note`]: its working folder, the worktree
/// that holds it, every worktree of the repository (real paths) and the retired home build root
/// `<HOME>/.moai/build` when the home is known, both with its links resolved (`home_build`) and
/// as it is written (`home_build_named`). Nothing is read from or made under that root.
#[derive(Debug, Clone)]
pub struct Here {
    pub cwd: PathBuf,
    pub worktree: PathBuf,
    pub worktrees: Vec<PathBuf>,
    pub home_build: Option<PathBuf>,
    pub home_build_named: Option<PathBuf>,
}

impl Here {
    /// `None` outside a git worktree: nothing to compare with. `home` and `userprofile` are the
    /// `HOME` and `USERPROFILE` values (the shared rule of `lane_env::home_dir`: USERPROFILE
    /// stands in on Windows when HOME is unset); without a usable home only the retired home
    /// build root is not recognised.
    pub fn of(
        cwd: &Path,
        home: Option<&std::ffi::OsStr>,
        userprofile: Option<&std::ffi::OsStr>,
    ) -> Option<Here> {
        let named = crate::lane_env::home_dir(home, userprofile, cfg!(windows))
            .ok()
            .map(|h| crate::hook_config::normalize(&h.join(".moai").join("build")));
        Some(Here {
            cwd: cwd.to_path_buf(),
            worktree: crate::lane_env::worktree_root(cwd).ok()?,
            worktrees: crate::lane_env::worktrees(cwd).ok()?,
            home_build: named.as_deref().map(settled),
            home_build_named: named,
        })
    }
}

/// The wrapped command is `cargo` (by its file name, so a full path counts).
pub fn wraps_cargo(command: &[String]) -> bool {
    command
        .first()
        .and_then(|p| Path::new(p).file_name())
        .is_some_and(|n| n == "cargo")
}

/// `path` with its longest existing part made real, the rest appended as written.
fn settled(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = path;
    loop {
        if let Ok(mut real) = std::fs::canonicalize(at) {
            real.extend(rest.iter().rev());
            return real;
        }
        match (at.file_name(), at.parent()) {
            (Some(n), Some(parent)) => {
                rest.push(n);
                at = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// #2879 D3, revised for the build rule of 2026-11-22 (a worktree builds in its own `target/`,
/// `CARGO_TARGET_DIR` unset): when the wrapped command is `cargo` and its `CARGO_TARGET_DIR`
/// names the retired per-lane `moai-rc-target-*` folder, a folder under the retired home build
/// root `<HOME>/.moai/build` (this worktree's own old folder included) or a folder inside another
/// worktree, a one-line warning for stderr. A warning, not a refusal; nothing is made anywhere.
/// `None` when the name is no lane name, `here` is unknown, the value is unset or empty, or the
/// folder is inside this worktree or in no place named above.
pub fn build_folder_note(
    name: &str,
    command: &[String],
    target_dir: Option<&std::ffi::OsStr>,
    here: Option<&Here>,
) -> Option<String> {
    if !wraps_cargo(command) || crate::lane_env::check_lane(name).is_err() {
        return None;
    }
    let here = here?;
    // The value as written (`.` and `..` applied, no link followed) and with its links
    // resolved: a link inside the retired home build root may lead out of it, and a link
    // above it may lead into it, so the root is looked for in both.
    let written = here.cwd.join(target_dir.filter(|t| !t.is_empty())?);
    let named = crate::hook_config::normalize(&written);
    let t = settled(&written);
    let holder = here
        .worktrees
        .iter()
        .filter(|w| t.starts_with(w))
        .max_by_key(|w| w.components().count())
        .filter(|w| **w != here.worktree);
    let mut shown = &t;
    let why = if t
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with("moai-rc-target-"))
    {
        "the retired per-lane folder every worktree of the lane shared".to_string()
    } else if let Some(root) = here.home_build.as_ref().filter(|r| t.starts_with(r)) {
        format!("inside the retired home build root {}", root.display())
    } else if let Some(root) = here
        .home_build_named
        .as_ref()
        .filter(|r| named.starts_with(r))
    {
        shown = &named;
        format!("inside the retired home build root {}", root.display())
    } else if let Some(w) = holder {
        format!("inside the worktree {}", w.display())
    } else {
        return None;
    };
    Some(format!(
        "heavy-slot: CARGO_TARGET_DIR {} is {why}; this worktree builds in its own target/ ({}): unset CARGO_TARGET_DIR (`moai lane-env --lane {name}` prints that)",
        shown.display(),
        here.worktree.join("target").display()
    ))
}

/// `${XDG_CACHE_HOME:-$HOME/.cache}`, the user's cache folder.
fn cache_dir() -> Result<PathBuf> {
    Ok(
        match std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
            Some(x) => PathBuf::from(x),
            None => {
                PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".cache")
            }
        },
    )
}

/// `${XDG_CACHE_HOME:-$HOME/.cache}/moai/heavy-slots`, the folder the removed Python tool used.
pub fn default_dir() -> Result<PathBuf> {
    Ok(cache_dir()?.join("moai").join("heavy-slots"))
}

/// Whether the command builds a release profile (REQ-7/D-6 of
/// SPEC-20261205-heavy-slot-guards): the `--release` and `-r` flags, or a `--profile release`
/// / `--profile=release` in either spelling — a `dist` profile inherits release, so it is a
/// release build too. Never called with an empty command.
pub fn is_release_build(command: &[String]) -> bool {
    let mut args = command[1..].iter();
    while let Some(a) = args.next() {
        if a == "--release" || a == "-r" || a == "--profile=release" || a == "--profile=dist" {
            return true;
        }
        if a == "--profile" {
            let value = args.next().map(|v| v.as_str()).unwrap_or("");
            if value == "release" || value == "dist" {
                return true;
            }
        }
    }
    false
}

/// The `sccache` on this process's PATH, for the automatic build cache of the slots
/// (SPEC-20261205-heavy-slot-guards REQ-7): the first `sccache` file on it, or `None` when the
/// machine has none — the child then runs exactly as before, quietly.
pub fn sccache_on_path() -> Option<std::ffi::OsString> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("sccache"))
        .find(|p| p.is_file())
        .map(|p| p.into_os_string())
}

/// The folder of the builds from before the name change, `<cache>/moai-cli/heavy-slots`, when
/// `folder` is the default folder: only then does the earlier folder matter. It is read, never
/// written, moved or made (SPEC-20261121-moai-name D-10, D-11).
pub fn earlier_dir(folder: &Path) -> Option<PathBuf> {
    if default_dir().ok().as_deref() != Some(folder) {
        return None;
    }
    Some(cache_dir().ok()?.join("moai-cli").join("heavy-slots"))
}

/// `load 1.23/0.98/0.75; disk free 41.2 GiB at <folder>` — what is known of the machine now.
/// A value the system does not give is shown as `unknown`. Where macOS gives a second reading
/// the disk part shows both ([`disk_text`]).
pub fn machine_line(folder: &Path) -> String {
    let load = sys::load()
        .map(|l| format!("{:.2}/{:.2}/{:.2}", l[0], l[1], l[2]))
        .unwrap_or_else(|| "unknown".into());
    let (free, reclaim) = match injected_machine() {
        Some(m) => (m.free, m.reclaim),
        None => (sys::free_bytes(folder), reclaimable_bytes(folder)),
    };
    let disk = disk_text(free, reclaim);
    format!("load {load}; disk free {disk} at {}", folder.display())
}

/// The disk part of [`machine_line`] (C-1193). With a usable second value both are in decimal
/// GB, like the floor. Without one — no reading, 0, or less than what is free now — it is the
/// one value in GiB.
fn disk_text(free: Option<u64>, reclaim: Option<u64>) -> String {
    let Some(free) = free else {
        return "unknown".into();
    };
    match reclaim.filter(|&r| r > 0 && r >= free) {
        Some(r) => format!(
            "{:.1} GB ({:.1} GB with what macOS can reclaim)",
            free as f64 / 1e9,
            r as f64 / 1e9
        ),
        None => format!("{:.1} GiB", free as f64 / (1u64 << 30) as f64),
    }
}

/// The space `folder`'s volume would have free once macOS reclaims what it may on its own (the
/// Finder's "Available"), in bytes; `None` when the system gives no usable answer. It is shown
/// only: no limit is judged on it (C-1193). CoreFoundation is called directly, so no package is
/// added for the one key.
#[cfg(target_os = "macos")]
fn reclaimable_bytes(folder: &Path) -> Option<u64> {
    use std::ffi::c_void;
    use std::os::unix::ffi::OsStrExt;
    use std::ptr;

    /// `kCFNumberSInt64Type`.
    const SINT64: isize = 4;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFURLVolumeAvailableCapacityForImportantUsageKey: *const c_void;
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: *const c_void,
            buffer: *const u8,
            length: isize,
            is_directory: u8,
        ) -> *const c_void;
        fn CFURLCopyResourcePropertyForKey(
            url: *const c_void,
            key: *const c_void,
            value: *mut c_void,
            error: *mut c_void,
        ) -> u8;
        fn CFNumberGetValue(number: *const c_void, kind: isize, value: *mut c_void) -> u8;
        fn CFRelease(object: *const c_void);
    }

    let path = folder.as_os_str().as_bytes();
    // SAFETY: `path` is `path.len()` readable bytes (with a length no NUL is needed) and a NULL
    // allocator is the default one. The URL returned is ours to release (Create rule).
    let url = unsafe {
        CFURLCreateFromFileSystemRepresentation(ptr::null(), path.as_ptr(), path.len() as isize, 1)
    };
    if url.is_null() {
        return None;
    }
    let mut number: *const c_void = ptr::null();
    // SAFETY: `url` is live, the key is a constant string of the framework, and `number` is a
    // pointer-sized slot the call fills with an object that is ours to release (Copy rule). A
    // NULL error slot asks for no error object.
    let found = unsafe {
        CFURLCopyResourcePropertyForKey(
            url,
            kCFURLVolumeAvailableCapacityForImportantUsageKey,
            (&mut number as *mut *const c_void).cast(),
            ptr::null_mut(),
        )
    };
    // SAFETY: `url` is the object created above, released once and not used again.
    unsafe { CFRelease(url) };
    if found == 0 || number.is_null() {
        return None;
    }
    let mut bytes: i64 = 0;
    // SAFETY: this key's value is a CFNumber, still live, and `bytes` is the i64 SINT64 asks for.
    let read = unsafe { CFNumberGetValue(number, SINT64, (&mut bytes as *mut i64).cast()) };
    // SAFETY: `number` was copied to us above, released once and not used again.
    unsafe { CFRelease(number) };
    u64::try_from(bytes).ok().filter(|&b| read != 0 && b > 0)
}

/// Other systems have no such reading, so their text stays the one-value one.
#[cfg(not(target_os = "macos"))]
fn reclaimable_bytes(_folder: &Path) -> Option<u64> {
    None
}

#[cfg(unix)]
pub use sys::{acquire, hold, hold_ordered, status, Held};

/// The one slot file of this platform: `slot-1` in the folder. `max` names no wider range
/// here — one run at a time is the whole machine's answer (card C-1129).
#[cfg(not(unix))]
use serde_json::json;
#[cfg(not(unix))]
use std::fs;
#[cfg(not(unix))]
use std::fs::File;
#[cfg(not(unix))]
use std::time::Instant;

#[cfg(not(unix))]
fn slot_path(folder: &Path) -> PathBuf {
    folder.join("slot-1")
}

/// Whether someone holds the one slot now: an exclusive try-lock on a fresh open of it fails
/// with `WouldBlock`. A file that cannot be opened is nobody holding it; the probe's own
/// lock, when it lands, ends when the probe file drops.
#[cfg(not(unix))]
fn is_held(path: &Path) -> bool {
    let Ok(file) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
    else {
        return false;
    };
    matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock))
}

/// The slot the process that started this one holds, named in [`SLOT_FD_ENV`] as the slot
/// file's path. The child takes no lock — the parent's lock holds the slot, and a second
/// lock here would wait on it — it only answers that the file is this folder's one slot
/// file and someone holds it now.
#[cfg(not(unix))]
fn inherited(folder: &Path) -> Option<Held> {
    let value = std::env::var_os(SLOT_FD_ENV)?;
    let named = PathBuf::from(value);
    if named.file_name()?.to_str()? != "slot-1" {
        return None;
    }
    let (theirs, ours) = (
        fs::canonicalize(named.parent()?).ok()?,
        fs::canonicalize(folder).ok()?,
    );
    if theirs != ours {
        return None;
    }
    let path = slot_path(folder);
    if !path.is_file() || !is_held(&path) {
        return None;
    }
    Some(Held {
        file: None,
        path: Some(path),
    })
}

/// Locks the one slot file for this process: created when missing, opened without
/// truncating, locked with the standard [`File::try_lock`] — the same call the Unix side
/// uses, and on Windows it is `LockFileEx`. `Ok(None)` is another process holding the slot;
/// an error is a file the folder cannot give.
#[cfg(not(unix))]
fn try_take(folder: &Path) -> std::io::Result<Option<File>> {
    fs::create_dir_all(folder)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(slot_path(folder))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// The pause between two try-locks of a caller that waits for the one slot.
#[cfg(not(unix))]
const WIN_POLL: std::time::Duration = std::time::Duration::from_millis(200);

/// The slot number this platform answers with: the one slot file.
#[cfg(not(unix))]
const WIN_SLOT: usize = 1;

/// `moai heavy-slot-status` on this platform: the same JSON envelope the Unix side answers,
/// with what this platform can read. A held slot names no holder process — there is no
/// record and no process-table read here — so its `holders` is null with `holders_source`
/// `unavailable`, which is "unknown", never "nobody". The load fields are null: this
/// platform gives no load average, and no load rule runs.
#[cfg(not(unix))]
pub fn status(folder: &Path) -> Result<Value> {
    let limits_read = read_limits_file(folder);
    let (machine_max, min_cpu_free_pct, jobs_cap, reserved, project_cap, slots_reason) =
        match &limits_read {
            Ok(file) => {
                let slots = file.as_ref().map_or(DEFAULT_MAX, |f| f.slots());
                let min_cpu = file
                    .as_ref()
                    .and_then(|f| f.min_cpu_free_pct)
                    .unwrap_or(DEFAULT_LIMITS.min_cpu_free_pct);
                let reason = if file.as_ref().is_some_and(|f| f.max.is_some()) {
                    format!("fixed: max {slots} in limits.json")
                } else {
                    format!("default: {slots}")
                };
                (
                    Some(slots),
                    Some(min_cpu),
                    Some(build_jobs_cap(slots)),
                    reserved_slot(slots),
                    Some(project_cap(slots)),
                    Some(reason),
                )
            }
            Err(_) => (None, None, None, None, None, None),
        };
    let path = slot_path(folder);
    let held_now = path.is_file() && is_held(&path);
    let held = if held_now {
        vec![json!({
            "slot": WIN_SLOT,
            "holders": Value::Null,
            "holders_source": "unavailable",
        })]
    } else {
        Vec::new()
    };
    Ok(json!({
        "folder": folder.display().to_string(),
        "heavy_runs": held.len(),
        "held": held,
        "warnings": [],
        "refused": [],
        "build_jobs_cap": jobs_cap,
        "cpu_free_pct": Value::Null,
        "cpu_cores": Value::Null,
        "min_cpu_free_pct": min_cpu_free_pct,
        "slots_auto": false,
        "slots_reason": slots_reason,
        "max_load_pct": Value::Null,
        "load_1m": Value::Null,
        "load_limit": Value::Null,
        "allowed_now": machine_max,
        "allowed_reason": machine_max.map_or(Value::Null, |_| json!("the slot count")),
        "machine_max": machine_max,
        "reserved_slot": reserved,
        "project_cap": project_cap,
        "stale_waiting": 0,
        "waiting": [],
        "machine": machine_line(folder),
        "writes": false,
    }))
}

/// Whether the variables name a CI service's own runner: GitHub Actions sets `GITHUB_ACTIONS` to
/// `true`. A runner is a machine this one job has to itself, so on a platform with no flock
/// there is nothing to queue behind and `hold_ordered` runs the caller with no slot (card
/// C-1016: the Windows legs of `candidate-os.yml` ended at the flock-unavailable refusal).
/// `get` is the environment lookup, so a test passes its own.
pub fn ci_runner_in(get: impl Fn(&str) -> Option<String>) -> bool {
    get("GITHUB_ACTIONS").is_some_and(|v| v == "true")
}

/// A slot held on this platform: the one slot file this process locked with the standard
/// [`File::try_lock`], the slot the process that started this one holds (named in the
/// environment, locked by nobody here), or the lock-less stand-in a CI runner gets (see
/// [`ci_runner_in`]). The lock ends when the file is dropped.
#[cfg(not(unix))]
pub struct Held {
    /// The slot file this process locked; `None` for an inherited slot (the parent's lock
    /// holds the slot) and for the CI stand-in.
    file: Option<File>,
    /// The slot file's path; `None` only for the CI stand-in.
    path: Option<PathBuf>,
}

#[cfg(not(unix))]
impl Held {
    pub fn slot(&self) -> usize {
        if self.path.is_some() {
            WIN_SLOT
        } else {
            0
        }
    }
    pub fn inherited(&self) -> bool {
        self.file.is_none() && self.path.is_some()
    }
    /// How the caller got the slot: `acquired`, `inherited`, or `none` (the CI stand-in).
    pub fn kind(&self) -> &'static str {
        match (&self.file, &self.path) {
            (Some(_), _) => "acquired",
            (None, Some(_)) => "inherited",
            (None, None) => "none",
        }
    }
    pub fn cpu_waited_secs(&self) -> Option<u64> {
        None
    }
    /// The seconds this caller spent in a slot queue; always `None` here — this platform
    /// keeps no queue (card C-1129: one run at a time, no run order).
    pub fn slot_waited_secs(&self) -> Option<u64> {
        None
    }
    pub fn is_short(&self) -> bool {
        false
    }
    /// Whether a lock of this process holds the slot; an inherited slot is held by the
    /// parent's.
    pub fn has_descriptor(&self) -> bool {
        self.file.is_some()
    }
    pub fn taken_line(&self, name: &str) -> String {
        match (&self.file, &self.path) {
            (Some(_), _) => format!("heavy-slot: slot {WIN_SLOT} taken by {name}"),
            (None, Some(_)) => {
                format!("heavy-slot: {name} reuses slot {WIN_SLOT} it inherited")
            }
            (None, None) => {
                format!(
                    "heavy-slot: {name} holds no slot (a CI runner on a platform with no flock)"
                )
            }
        }
    }
    /// The [`SLOT_FD_ENV`] value for a child: the slot file's path. A child takes no lock; it
    /// answers only that someone holds the file ([`inherited`]).
    pub fn env_value(&self) -> std::ffi::OsString {
        self.path
            .as_ref()
            .map_or_else(std::ffi::OsString::new, |p| p.clone().into_os_string())
    }
}

#[cfg(not(unix))]
pub fn hold(
    folder: &Path,
    max: usize,
    name: &str,
    command: &[String],
    limits: Limits,
    progress: &mut dyn std::io::Write,
) -> std::result::Result<Held, u8> {
    hold_ordered(folder, max, name, command, limits, progress, false)
}

/// Waits for the one slot and returns it held, or seats a CI runner with no slot (card
/// C-1016, unchanged). The slot the parent holds is inherited and never queues; every other
/// caller retries its try-lock every [`WIN_POLL`] until the holder ends — this platform
/// keeps no queue records and no run order, so the next try-lock to land wins. Nothing
/// judges the machine here: the readings this platform does not give would refuse nothing.
#[cfg(not(unix))]
pub fn hold_ordered(
    folder: &Path,
    _max: usize,
    name: &str,
    _command: &[String],
    _limits: Limits,
    progress: &mut dyn std::io::Write,
    _front: bool,
) -> std::result::Result<Held, u8> {
    if ci_runner_in(|key| std::env::var(key).ok()) {
        let _ = writeln!(
            progress,
            "heavy-slot: {name} runs with no slot: this platform has no flock, and a CI runner has no other run to queue behind"
        );
        return Ok(Held {
            file: None,
            path: None,
        });
    }
    if let Some(held) = inherited(folder) {
        return Ok(held);
    }
    let began = Instant::now();
    let mut announced = false;
    loop {
        match try_take(folder) {
            Ok(Some(file)) => {
                let waited = began.elapsed().as_secs();
                if waited > 0 || announced {
                    let _ = writeln!(
                        progress,
                        "heavy-slot: {name} took the only slot of this platform after waiting {waited}s"
                    );
                }
                return Ok(Held {
                    file: Some(file),
                    path: Some(slot_path(folder)),
                });
            }
            Ok(None) => {
                if !announced {
                    let _ = writeln!(
                        progress,
                        "heavy-slot: {name} waits for the only slot of this platform (one run at a time)"
                    );
                    announced = true;
                }
                std::thread::sleep(WIN_POLL);
            }
            Err(e) => {
                eprintln!(
                    "heavy-slot: the slot file {} cannot be used: {e}",
                    slot_path(folder).display()
                );
                return Err(REFUSED);
            }
        }
    }
}

/// Takes the slot ([`hold`]), announces it, and runs COMMAND under it. This platform keeps
/// no time limit and no process group — the wrapper's exit code is the command's own exit
/// code, or 127 when the command cannot start.
#[cfg(not(unix))]
pub fn acquire(
    folder: &Path,
    max: usize,
    name: &str,
    command: &[String],
    limits: Limits,
    _time_limit: Option<std::time::Duration>,
) -> u8 {
    if max < 1 || command.is_empty() {
        eprintln!("heavy-slot: acquire needs --max >= 1 and a command after --");
        return USAGE;
    }
    let held = match hold(folder, max, name, command, limits, &mut std::io::stdout()) {
        Ok(h) => h,
        Err(code) => return code,
    };
    eprintln!("{}", held.taken_line(name));
    let cwd = std::env::current_dir().unwrap_or_else(|_| folder.to_path_buf());
    eprintln!(
        "{}",
        settings_line(
            folder,
            held.is_short(),
            max,
            &limits,
            project_main(&cwd).as_deref(),
        )
    );
    let mut cmd = std::process::Command::new(&command[0]);
    cmd.args(&command[1..]);
    // A child that asks for a slot finds the parent's in the environment (the slot file's
    // path), so the checks a `card land` child runs start without waiting for the parent.
    cmd.env(SLOT_FD_ENV, held.env_value());
    match cmd.status() {
        Ok(s) => s.code().map_or(1, |c| c as u8),
        Err(_) => 127,
    }
}

#[cfg(not(unix))]
mod sys {
    use std::path::Path;
    pub fn load() -> Option<[f64; 3]> {
        None
    }
    pub fn free_bytes(_folder: &Path) -> Option<u64> {
        None
    }
    pub fn swap_pct() -> Option<u64> {
        None
    }
    pub fn memory() -> Option<super::Memory> {
        None
    }
    pub fn total_memory_gb() -> Option<u64> {
        None
    }
    /// An OS whose readings the rule does not read today keeps it off (REQ-6); a Windows count
    /// and limit can be added behind this door when a card asks for them.
    pub fn procs() -> Option<(u64, u64)> {
        None
    }
}

// The host readings `resource_defaults` shares with the slot code: opened for it, the module
// itself stays private to this file.
#[cfg(not(unix))]
pub(crate) use sys::{free_bytes, total_memory_gb};

/// The Windows slot contract (card C-1129): the tests compile everywhere and run only on
/// Windows — the GitHub landing gate's Windows leg is their first runner. The children of the
/// first two tests are real processes: this test binary re-invoked for one role
/// ([`slot_child_mode`]), the way the parent that holds the slot and the child that waits for
/// it actually run.
#[cfg(all(windows, test))]
mod windows_tests {
    use super::{hold_ordered, is_held, DEFAULT_LIMITS, SLOT_FD_ENV};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;
    use tempfile::TempDir;

    /// The env key that turns a re-invocation of this test binary into one child role.
    const CHILD_ROLE: &str = "MOAI_WIN_SLOT_CHILD_ROLE";
    /// The env key that tells a child which slot folder to work in.
    const CHILD_DIR: &str = "MOAI_WIN_SLOT_DIR";

    /// The full test path of [`slot_child_mode`]. `--exact` matches the whole path and nothing
    /// shorter: a bare `slot_child_mode` runs no test at all and the child exits 0 having done
    /// nothing, which is what failed the first Windows run of these tests (landing gate
    /// 49983114832).
    const CHILD_TEST: &str = "heavy_slot::windows_tests::slot_child_mode";

    /// Re-invokes this test binary for `role`: one exact test filter, so the child process
    /// runs only [`slot_child_mode`] and exits when its role is done. `extra` rides on the
    /// inherited environment, except `GITHUB_ACTIONS`: on the landing gate's runner it is
    /// `true`, and `hold_ordered` then seats the caller with no slot at all (the CI stand-in,
    /// card C-1016), so a child that kept it would never lock or inherit anything — which
    /// failed the second Windows run of these tests (landing gate 50073535417). The child's
    /// stderr goes to `<role>.err` in `dir`; [`child_said`] reads it for a failure message.
    fn spawn_child(
        role: &str,
        dir: &Path,
        extra: &[(&str, &std::ffi::OsStr)],
    ) -> std::process::Child {
        let exe = std::env::current_exe().unwrap();
        let err = std::fs::File::create(dir.join(format!("{role}.err"))).unwrap();
        let mut cmd = Command::new(exe);
        cmd.args([CHILD_TEST, "--exact", "--nocapture"])
            .env(CHILD_ROLE, role)
            .env(CHILD_DIR, dir)
            .env_remove("GITHUB_ACTIONS")
            .stdout(std::process::Stdio::null())
            .stderr(err);
        for (key, value) in extra {
            cmd.env(key, value);
        }
        cmd.spawn().unwrap()
    }

    /// What the `role` child wrote to its stderr, for the failure message of its parent test.
    fn child_said(dir: &Path, role: &str) -> String {
        std::fs::read_to_string(dir.join(format!("{role}.err")))
            .unwrap_or_else(|e| format!("(no stderr file: {e})"))
    }

    /// The child filter names this module's test by its whole path: the path of this module
    /// without the crate name, then `slot_child_mode`. A filter that names no test would make
    /// every child a silent no-op that exits 0.
    #[test]
    fn the_child_filter_names_the_child_test_by_its_full_path() {
        let (_crate_name, module) = module_path!().split_once("::").unwrap();
        assert_eq!(CHILD_TEST, format!("{module}::slot_child_mode"));
    }

    /// The child roles: `hold` takes the slot and keeps it until the parent writes
    /// `release.txt`; `run` marks `started.txt`, waits for the slot, saves what it announced,
    /// and takes it; `inherit` finds the parent's slot in the environment and reuses it
    /// without a second lock. Without a role the test is a no-op — a normal run of the suite
    /// does nothing here.
    #[test]
    fn slot_child_mode() {
        let Ok(role) = std::env::var(CHILD_ROLE) else {
            return;
        };
        let dir = PathBuf::from(std::env::var(CHILD_DIR).unwrap());
        match role.as_str() {
            "hold" => {
                let mut sink = Vec::new();
                let held =
                    hold_ordered(&dir, 1, "first", &[], DEFAULT_LIMITS, &mut sink, false).unwrap();
                let began = std::time::Instant::now();
                while !dir.join("release.txt").is_file()
                    && began.elapsed() < Duration::from_secs(30)
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
                drop(held);
            }
            "run" => {
                std::fs::write(dir.join("started.txt"), "started").unwrap();
                let mut sink = Vec::new();
                let held =
                    hold_ordered(&dir, 1, "second", &[], DEFAULT_LIMITS, &mut sink, false).unwrap();
                let text = String::from_utf8_lossy(&sink).into_owned();
                std::fs::write(dir.join("waited.txt"), text).unwrap();
                drop(held);
            }
            "inherit" => {
                let mut sink = Vec::new();
                let held =
                    hold_ordered(&dir, 1, "child", &[], DEFAULT_LIMITS, &mut sink, false).unwrap();
                assert!(
                    held.inherited(),
                    "the child must reuse the parent's slot, not lock its own"
                );
                let text = String::from_utf8_lossy(&sink).into_owned();
                std::fs::write(dir.join("inherited.txt"), text).unwrap();
                drop(held);
            }
            _ => {}
        }
    }

    /// REQ-1, REQ-2: the first caller holds the slot; the second waits, announces the wait,
    /// and takes the slot once the holder ends. Both children exit 0.
    #[test]
    fn a_second_caller_waits_for_the_holder_then_runs() {
        let dir = TempDir::new().unwrap();
        let mut first = spawn_child("hold", dir.path(), &[]);
        let slot = dir.path().join("slot-1");
        let began = std::time::Instant::now();
        while !is_held(&slot) {
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "the hold child never took the slot; it said: {}",
                child_said(dir.path(), "hold")
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut second = spawn_child("run", dir.path(), &[]);
        // The holder keeps the slot until `release.txt` exists, so the waiter has tried and
        // failed at least once: wait for its start mark, give its 200 ms retry loop time to
        // announce the wait, then release.
        let began = std::time::Instant::now();
        while !dir.path().join("started.txt").is_file() {
            assert!(
                began.elapsed() < Duration::from_secs(30),
                "the waiting child never started; it said: {}",
                child_said(dir.path(), "run")
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(800));
        std::fs::write(dir.path().join("release.txt"), "release").unwrap();
        let held = first.wait().unwrap();
        let waiter = second.wait().unwrap();
        assert_eq!(
            held.code(),
            Some(0),
            "the hold child failed; it said: {}",
            child_said(dir.path(), "hold")
        );
        assert_eq!(
            waiter.code(),
            Some(0),
            "the waiting child failed; it said: {}",
            child_said(dir.path(), "run")
        );
        let said = std::fs::read_to_string(dir.path().join("waited.txt"))
            .expect("the waiter never saved what it announced");
        assert!(
            said.contains("waits for the only slot"),
            "the waiter did not announce a wait: {said}"
        );
        assert!(
            said.contains("took the only slot"),
            "the waiter did not take the slot after the holder ended: {said}"
        );
    }

    /// REQ-3, REQ-4: a child that names the held slot in its environment reuses it at once —
    /// no wait, no second lock.
    #[test]
    fn a_child_with_the_slot_in_its_environment_runs_at_once() {
        let dir = TempDir::new().unwrap();
        std::fs::create_dir_all(dir.path()).unwrap();
        let slot = dir.path().join("slot-1");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&slot)
            .unwrap();
        file.try_lock().unwrap();
        let mut child = spawn_child("inherit", dir.path(), &[(SLOT_FD_ENV, slot.as_os_str())]);
        let code = child.wait().unwrap();
        assert_eq!(
            code.code(),
            Some(0),
            "the inheriting child failed; it said: {}",
            child_said(dir.path(), "inherit")
        );
        assert!(
            dir.path().join("inherited.txt").is_file(),
            "the child did not inherit the slot; it said: {}",
            child_said(dir.path(), "inherit")
        );
        drop(file);
    }

    /// REQ-6: `status` answers JSON; the held slot's entry names no holder process —
    /// `holders` null with `holders_source` `unavailable`, never an empty list.
    #[test]
    fn status_answers_json_and_names_no_holder_process() {
        let dir = TempDir::new().unwrap();
        let empty = super::status(dir.path()).unwrap();
        assert_eq!(empty["heavy_runs"], serde_json::json!(0), "{empty}");
        let slot = dir.path().join("slot-1");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&slot)
            .unwrap();
        file.try_lock().unwrap();
        let held = super::status(dir.path()).unwrap();
        assert_eq!(held["heavy_runs"], serde_json::json!(1), "{held}");
        assert_eq!(
            held["held"][0]["holders"],
            serde_json::Value::Null,
            "{held}"
        );
        assert_eq!(
            held["held"][0]["holders_source"],
            serde_json::json!("unavailable"),
            "{held}"
        );
        drop(file);
    }
}

#[cfg(unix)]
mod sys {
    use super::{
        cpu_cores, cpu_wait_decision, load_1m, load_is_over, load_limit, logical_cpus,
        low_space_line, machine_line, measured, over_limits, CpuGauge, CpuStep, Limits, Path,
        PathBuf, Result, Value, BUSY, CPU_WAIT_CAP, DEFAULT_LIMITS, REFUSED, USAGE,
    };
    use serde_json::json;
    use std::collections::HashMap;
    use std::fs::{self, File, OpenOptions, TryLockError};
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::os::unix::io::AsRawFd;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    const POLL: Duration = Duration::from_millis(200);
    /// How often the line "waiting for CPU headroom" is printed again while the wait lasts.
    const CPU_SAY_EVERY: Duration = Duration::from_secs(30);
    const FORWARDED: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];
    /// The grace a group gets between its TERM and its KILL — at the time limit of a held
    /// run and on a dead holder's take-back — so its members can end themselves cleanly.
    const GROUP_TERM_GRACE: Duration = Duration::from_secs(2);
    /// The pause between takes-back tried on one slot: a dead holder's processes are
    /// signalled once and then given time to end, not chased every look.
    const RECLAIM_RETRY: Duration = Duration::from_secs(5);

    pub fn load() -> Option<[f64; 3]> {
        let mut l = [0f64; 3];
        // SAFETY: getloadavg writes at most `nelem` doubles into the buffer it is given.
        let n = unsafe { libc::getloadavg(l.as_mut_ptr(), 3) };
        (n == 3).then_some(l)
    }

    /// The `host_port` of this process: `mach_host_self` is deprecated in the locked `libc`
    /// (its note points to the `mach2` crate, which this crate does not depend on), and it is
    /// the call that names the host for `host_statistics`. It is made once; every call adds a
    /// reference to the port.
    #[cfg(target_os = "macos")]
    fn host_port() -> libc::mach_port_t {
        static HOST: std::sync::OnceLock<libc::mach_port_t> = std::sync::OnceLock::new();
        *HOST.get_or_init(|| {
            // SAFETY: mach_host_self takes no argument and returns the host port name.
            #[allow(deprecated)]
            unsafe {
                libc::mach_host_self()
            }
        })
    }

    /// The CPU ticks since boot as `(idle, total)`, or `None` when the system gives none. macOS:
    /// `host_statistics` with `HOST_CPU_LOAD_INFO`, four 32-bit counters (user, system, idle,
    /// nice) that wrap, so the total wraps too. One reading is only an average since boot; the
    /// free percentage is made of two ([`super::CpuGauge`]).
    #[cfg(target_os = "macos")]
    pub fn cpu_ticks() -> Option<super::Ticks> {
        // SAFETY: host_statistics fills at most `count` integers of the zeroed struct, and
        // `count` is the size the flavour asks for.
        let mut info: libc::host_cpu_load_info = unsafe { std::mem::zeroed() };
        let mut count: libc::mach_msg_type_number_t = libc::HOST_CPU_LOAD_INFO_COUNT;
        let rc = unsafe {
            libc::host_statistics(
                host_port(),
                libc::HOST_CPU_LOAD_INFO,
                (&mut info as *mut libc::host_cpu_load_info).cast(),
                &mut count,
            )
        };
        if rc != 0 {
            return None;
        }
        let idle = info.cpu_ticks[libc::CPU_STATE_IDLE as usize];
        let total = info.cpu_ticks.iter().fold(0u32, |a, t| a.wrapping_add(*t));
        Some((idle, total))
    }

    /// Linux: the first `cpu ` line of `/proc/stat`.
    #[cfg(target_os = "linux")]
    pub fn cpu_ticks() -> Option<super::Ticks> {
        super::parse_proc_stat(&fs::read_to_string("/proc/stat").ok()?)
    }

    /// Other Unix systems give no CPU reading, so the CPU rule never makes a caller wait.
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    pub fn cpu_ticks() -> Option<super::Ticks> {
        None
    }

    pub fn free_bytes(folder: &Path) -> Option<u64> {
        let c = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
        // SAFETY: statvfs fills the zeroed struct for a NUL-terminated path.
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::statvfs(c.as_ptr(), &mut s) };
        #[allow(clippy::unnecessary_cast)]
        (rc == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }

    /// Swap in use, in percent of the swap size (0 when there is no swap). macOS: the
    /// `vm.swapusage` sysctl; Linux: `SwapTotal`/`SwapFree` of `/proc/meminfo`.
    #[cfg(target_os = "macos")]
    pub fn swap_pct() -> Option<u64> {
        // SAFETY: sysctlbyname fills at most `len` bytes of the zeroed struct.
        let mut u: libc::xsw_usage = unsafe { std::mem::zeroed() };
        let mut len = std::mem::size_of::<libc::xsw_usage>();
        let rc = unsafe {
            libc::sysctlbyname(
                c"vm.swapusage".as_ptr(),
                (&mut u as *mut libc::xsw_usage).cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if rc != 0 {
            return None;
        }
        Some(if u.xsu_total == 0 {
            0
        } else {
            u.xsu_used.saturating_mul(100) / u.xsu_total
        })
    }

    /// macOS memory readings (card C-88), both by `sysctlbyname`, no child process:
    /// `kern.memorystatus_vm_pressure_level` and `kern.memorystatus_level`, the "System-wide
    /// memory free percentage" that `memory_pressure` prints (on 2026-11-17 the pressure level
    /// read 2, and `kern.memorystatus_level` and `memory_pressure -Q` both read 37).
    #[cfg(target_os = "macos")]
    pub fn memory() -> Option<super::Memory> {
        fn int(name: &std::ffi::CStr) -> Option<u64> {
            let mut v: libc::c_int = 0;
            let mut len = std::mem::size_of::<libc::c_int>();
            // SAFETY: sysctlbyname writes at most `len` bytes into the int it is given.
            let rc = unsafe {
                libc::sysctlbyname(
                    name.as_ptr(),
                    (&mut v as *mut libc::c_int).cast(),
                    &mut len,
                    std::ptr::null_mut(),
                    0,
                )
            };
            if rc != 0 || len != std::mem::size_of::<libc::c_int>() {
                return None;
            }
            u64::try_from(v).ok()
        }
        Some(super::Memory {
            pressure_level: int(c"kern.memorystatus_vm_pressure_level"),
            free_pct: int(c"kern.memorystatus_level"),
        })
    }

    /// Linux is judged on swap (card C-88 leaves it unchanged).
    #[cfg(not(target_os = "macos"))]
    pub fn memory() -> Option<super::Memory> {
        None
    }

    /// The installed memory in whole GB (10^9 bytes, rounded down), for the `auto` slot count
    /// (card C-854): macOS `hw.memsize`, Linux `MemTotal` of `/proc/meminfo`; `None` when the
    /// system does not give it.
    #[cfg(target_os = "macos")]
    pub fn total_memory_gb() -> Option<u64> {
        let mut bytes: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        // SAFETY: sysctlbyname writes at most `len` bytes into the u64 it is given.
        let rc = unsafe {
            libc::sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&mut bytes as *mut u64).cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        (rc == 0 && len == std::mem::size_of::<u64>()).then_some(bytes / 1_000_000_000)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn total_memory_gb() -> Option<u64> {
        let text = fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = text
            .lines()
            .find_map(|l| l.strip_prefix("MemTotal:"))
            .and_then(|r| r.trim().trim_end_matches("kB").trim().parse().ok())?;
        Some(kb.saturating_mul(1024) / 1_000_000_000)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn swap_pct() -> Option<u64> {
        let text = fs::read_to_string("/proc/meminfo").ok()?;
        let field = |name: &str| -> Option<u64> {
            text.lines()
                .find_map(|l| l.strip_prefix(name))
                .and_then(|r| r.trim().trim_end_matches("kB").trim().parse().ok())
        };
        let (total, free) = (field("SwapTotal:")?, field("SwapFree:")?);
        Some(if total == 0 {
            0
        } else {
            total.saturating_sub(free).saturating_mul(100) / total
        })
    }

    /// The calling user's live process count and the user's process limit, no child process
    /// (SPEC-20261217-check-tool-rules REQ-5, REQ-6): the limit `kern.maxprocperuid` by
    /// `sysctlbyname` (the pattern [`sys::memory`] uses) and the count through `sysctl` with the
    /// `KERN_PROC_RUID` filter — the kernel accounts the per-user limit on the real uid, and the
    /// answer is a whole number of fixed-size entries, so the length alone counts them and no
    /// struct layout is read. `None` on an OS without the readings, whose rule then stays off.
    #[cfg(target_os = "macos")]
    pub fn procs() -> Option<(u64, u64)> {
        /// One `kern.proc` entry (`struct kinfo_proc`, darwin 64-bit) in bytes; the guard test
        /// `the_process_readings_match_the_process_table` pins it against the process table.
        const KINFO_PROC_SIZE: libc::size_t = 648;
        fn int_by_name(name: &std::ffi::CStr) -> Option<libc::c_int> {
            let mut v: libc::c_int = 0;
            let mut len = std::mem::size_of::<libc::c_int>();
            // SAFETY: sysctlbyname writes at most `len` bytes into the int it is given.
            let rc = unsafe {
                libc::sysctlbyname(
                    name.as_ptr(),
                    (&mut v as *mut libc::c_int).cast(),
                    &mut len,
                    std::ptr::null_mut(),
                    0,
                )
            };
            (rc == 0 && len == std::mem::size_of::<libc::c_int>()).then_some(v)
        }
        let limit = u64::try_from(int_by_name(c"kern.maxprocperuid")?).ok()?;
        // The user's entries of the kernel process list: sized by the first call, read into a
        // buffer, counted by length. The list can grow between the calls, so a second, wider
        // read is tried once.
        let uid = unsafe { libc::getuid() };
        // The name argument of `sysctl` is `*mut c_int` on this OS, so the mib goes through a
        // mutable binding; the kernel only reads it.
        let mut mib = [
            libc::CTL_KERN,
            libc::KERN_PROC,
            libc::KERN_PROC_RUID,
            uid as libc::c_int,
        ];
        let mut len: libc::size_t = 0;
        // SAFETY: the first call only asks for the size the list needs.
        let rc = unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                mib.len() as u32,
                std::ptr::null_mut(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if rc != 0 || len == 0 || !len.is_multiple_of(KINFO_PROC_SIZE) {
            return None;
        }
        let mut buf = vec![0u8; len];
        // SAFETY: sysctl writes at most `len` bytes into the buffer it is given.
        let rc = unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                mib.len() as u32,
                buf.as_mut_ptr().cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if rc == 0 && len.is_multiple_of(KINFO_PROC_SIZE) {
            Some((u64::try_from(len / KINFO_PROC_SIZE).ok()?, limit))
        } else {
            None
        }
    }

    /// An OS whose readings the rule does not read today keeps it off (REQ-6); a Linux count
    /// and limit can be added behind this door when a card asks for them.
    #[cfg(not(target_os = "macos"))]
    pub fn procs() -> Option<(u64, u64)> {
        None
    }

    fn busy(name: &str, why: &str, cwd: &Path) -> u8 {
        eprintln!(
            "heavy-slot: {name} not started — {why}; {}; COMMAND did not run, try again later",
            machine_line(cwd)
        );
        BUSY
    }

    fn parent() -> libc::pid_t {
        // SAFETY: getppid has no failure mode.
        unsafe { libc::getppid() }
    }

    /// Why a path cannot be a slot or queue file.
    enum Open {
        NotPlain(PathBuf),
        /// The waiting path is not a real folder of the slot folder (a symlink, a file).
        NotFolder(PathBuf),
        Io(String),
    }

    /// Why [`WaitDir::rename`] moved nothing.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[allow(dead_code)] // the hold step keeps the old name on any error; the unit tests read it
    pub(super) enum RenameError {
        /// A name that is not the name of one entry of the folder.
        Name,
        /// Nothing is under the old name any more.
        Gone,
        /// The old name is no longer the file the waiter holds: a link, a folder, a file with more
        /// than one link, or another file.
        Replaced,
        /// The new name is taken.
        Taken,
        /// Any other failure of the file system.
        Io(std::io::ErrorKind),
    }

    /// The `waiting` folder, opened once without following a symlink. Every look at it and every
    /// removal in it goes through this descriptor (`openat`, `unlinkat`), so a link put in the
    /// place of the folder afterwards cannot lead any of them to another folder.
    struct WaitDir {
        dir: File,
        path: PathBuf,
    }

    impl WaitDir {
        /// The folder at `path`, which must be a real folder; with `create` a missing one is made
        /// (mode 0700). A symlink — to a folder or nowhere — or a file there is
        /// [`Open::NotFolder`]; nothing behind a link is created.
        fn open(path: &Path, create: bool) -> std::result::Result<WaitDir, Open> {
            if create {
                use std::os::unix::fs::DirBuilderExt;
                if let Err(e) = fs::DirBuilder::new().mode(0o700).create(path) {
                    if e.kind() != std::io::ErrorKind::AlreadyExists {
                        return Err(Open::Io(format!(
                            "creating {} failed ({e})",
                            path.display()
                        )));
                    }
                }
            }
            let dir = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(path)
                .map_err(|e| match fs::symlink_metadata(path) {
                    Ok(m) if !m.is_dir() => Open::NotFolder(path.into()),
                    _ => Open::Io(format!("{}: {e}", path.display())),
                })?;
            Ok(WaitDir {
                dir,
                path: path.into(),
            })
        }

        fn display(&self, name: &str) -> PathBuf {
            self.path.join(name)
        }

        /// The names in the folder, read through the descriptor.
        fn names(&self) -> Vec<String> {
            // SAFETY: fdopendir takes ownership of the duplicate; closedir releases it. The
            // duplicate shares the offset of the original, so the stream is rewound first.
            unsafe {
                let fd = libc::dup(self.dir.as_raw_fd());
                if fd < 0 {
                    return Vec::new();
                }
                let d = libc::fdopendir(fd);
                if d.is_null() {
                    libc::close(fd);
                    return Vec::new();
                }
                libc::rewinddir(d);
                let mut out = Vec::new();
                loop {
                    let e = libc::readdir(d);
                    if e.is_null() {
                        break;
                    }
                    let n = std::ffi::CStr::from_ptr((*e).d_name.as_ptr());
                    let n = n.to_string_lossy().into_owned();
                    if n != "." && n != ".." {
                        out.push(n);
                    }
                }
                libc::closedir(d);
                out
            }
        }

        /// `name` as the name of one entry of this folder: no slash, no NUL, not `.` or `..`.
        fn entry(&self, name: &str) -> Option<std::ffi::CString> {
            if name.is_empty() || name == "." || name == ".." || name.contains('/') {
                return None;
            }
            std::ffi::CString::new(name).ok()
        }

        /// Whether the entry `name` is gone from this folder (a missing name, not any other
        /// failure), looked up through the descriptor without following a link.
        fn is_missing(&self, name: &str) -> bool {
            let Some(c) = self.entry(name) else {
                return false;
            };
            // SAFETY: a zeroed stat the call fills in, on a descriptor this struct owns.
            let r = unsafe {
                let mut st: libc::stat = std::mem::zeroed();
                libc::fstatat(
                    self.dir.as_raw_fd(),
                    c.as_ptr(),
                    &mut st,
                    libc::AT_SYMLINK_NOFOLLOW,
                )
            };
            r != 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::NotFound
        }

        /// Removes the entry `name` of this folder. `unlinkat` without `AT_REMOVEDIR` removes a
        /// symlink itself and never what it points to, and never a folder.
        fn remove(&self, name: &str) -> std::io::Result<()> {
            let c = self
                .entry(name)
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
            // SAFETY: unlinkat on a descriptor this struct owns and a NUL-terminated name.
            let r = unsafe { libc::unlinkat(self.dir.as_raw_fd(), c.as_ptr(), 0) };
            if r == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        }

        /// Renames the entry `from` of this folder to `to` when the entry under `from` is the very
        /// file the waiter holds open (`held`: the same device and inode), and never over an entry
        /// that is there already. The lock of the waiter belongs to the open file, so it goes with
        /// the file to its new name. Both names are looked up through the folder's descriptor, and
        /// a link under `from` is refused, never followed. The look at `from` and the rename are
        /// two calls: a file put under `from` between them would be moved instead. Only the waiter
        /// itself writes names into this folder, and the cleanup of dead waiters only removes them.
        fn rename(
            &self,
            from: &str,
            to: &str,
            held: &File,
        ) -> std::result::Result<(), RenameError> {
            let (Some(old), Some(new)) = (self.entry(from), self.entry(to)) else {
                return Err(RenameError::Name);
            };
            let seen = match open_plain_in(self, from, false, false) {
                Ok(f) => f,
                Err(Open::NotPlain(_)) => return Err(RenameError::Replaced),
                Err(_) if self.is_missing(from) => return Err(RenameError::Gone),
                Err(_) => return Err(RenameError::Io(std::io::ErrorKind::Other)),
            };
            let (seen, own) = match (seen.metadata(), held.metadata()) {
                (Ok(seen), Ok(own)) => (seen, own),
                (Err(e), _) | (_, Err(e)) => return Err(RenameError::Io(e.kind())),
            };
            if (seen.dev(), seen.ino()) != (own.dev(), own.ino()) {
                return Err(RenameError::Replaced);
            }
            match self.rename_without_replacing(&old, &new) {
                Ok(()) => Ok(()),
                Err(e) => match e.raw_os_error() {
                    Some(libc::EEXIST) => Err(RenameError::Taken),
                    Some(libc::ENOENT) => Err(RenameError::Gone),
                    // The system or the file system does not know the no-replace flag: look at
                    // the new name first, then rename.
                    Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP) => {
                        self.rename_after_look(&old, &new, to)
                    }
                    _ => Err(RenameError::Io(e.kind())),
                },
            }
        }

        /// `renameat` of `old` to `new` within this folder that fails with `EEXIST` instead of
        /// replacing an entry (`renameat2` with `RENAME_NOREPLACE`).
        #[cfg(target_os = "linux")]
        fn rename_without_replacing(
            &self,
            old: &std::ffi::CStr,
            new: &std::ffi::CStr,
        ) -> std::io::Result<()> {
            let fd = self.dir.as_raw_fd();
            // SAFETY: renameat2 on a descriptor this struct owns and two NUL-terminated names.
            let r = unsafe {
                libc::renameat2(fd, old.as_ptr(), fd, new.as_ptr(), libc::RENAME_NOREPLACE)
            };
            if r == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        }

        /// The same on macOS: `renameatx_np` with `RENAME_EXCL`.
        #[cfg(target_os = "macos")]
        fn rename_without_replacing(
            &self,
            old: &std::ffi::CStr,
            new: &std::ffi::CStr,
        ) -> std::io::Result<()> {
            let fd = self.dir.as_raw_fd();
            // SAFETY: renameatx_np on a descriptor this struct owns and two NUL-terminated names.
            let r = unsafe {
                libc::renameatx_np(fd, old.as_ptr(), fd, new.as_ptr(), libc::RENAME_EXCL)
            };
            if r == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        }

        /// A system with no no-replace rename: `ENOSYS`, so the caller looks first.
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        fn rename_without_replacing(
            &self,
            _old: &std::ffi::CStr,
            _new: &std::ffi::CStr,
        ) -> std::io::Result<()> {
            Err(std::io::Error::from_raw_os_error(libc::ENOSYS))
        }

        /// `renameat` of `old` to `new` within this folder after a look at `to`: refused as taken
        /// when anything, a link included, is there.
        fn rename_after_look(
            &self,
            old: &std::ffi::CStr,
            new: &std::ffi::CStr,
            to: &str,
        ) -> std::result::Result<(), RenameError> {
            if !self.is_missing(to) {
                return Err(RenameError::Taken);
            }
            let fd = self.dir.as_raw_fd();
            // SAFETY: renameat on a descriptor this struct owns and two NUL-terminated names.
            let r = unsafe { libc::renameat(fd, old.as_ptr(), fd, new.as_ptr()) };
            if r == 0 {
                return Ok(());
            }
            let e = std::io::Error::last_os_error();
            Err(match e.raw_os_error() {
                Some(libc::ENOENT) => RenameError::Gone,
                _ => RenameError::Io(e.kind()),
            })
        }
    }

    /// Opens `path` without following a symlink and only as a regular file with one link;
    /// `O_NONBLOCK` keeps a FIFO from blocking the open itself (cleared after the checks).
    fn open_plain(path: &Path, create: bool, exclusive: bool) -> std::result::Result<File, Open> {
        let mut o = OpenOptions::new();
        o.read(true).write(true).mode(0o600);
        o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        if exclusive {
            o.create_new(true);
        } else if create {
            o.create(true);
        }
        let file = match o.open(path) {
            Ok(f) => f,
            Err(e) => {
                return Err(match fs::symlink_metadata(path) {
                    Ok(m) if !m.file_type().is_file() => Open::NotPlain(path.into()),
                    _ => Open::Io(format!("{}: {e}", path.display())),
                })
            }
        };
        plain_checked(file, path)
    }

    /// [`open_plain`] for the entry `name` of the waiting folder, through its descriptor: the
    /// name is looked up in the folder that was opened, never along a path.
    fn open_plain_in(
        w: &WaitDir,
        name: &str,
        create: bool,
        exclusive: bool,
    ) -> std::result::Result<File, Open> {
        let path = w.display(name);
        let Some(c) = w.entry(name) else {
            return Err(Open::Io(format!(
                "{}: not a name of one entry",
                path.display()
            )));
        };
        let mut flags = libc::O_RDWR | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC;
        if exclusive {
            flags |= libc::O_CREAT | libc::O_EXCL;
        } else if create {
            flags |= libc::O_CREAT;
        }
        // SAFETY: openat on the descriptor `w` owns and a NUL-terminated name.
        let fd =
            unsafe { libc::openat(w.dir.as_raw_fd(), c.as_ptr(), flags, 0o600 as libc::c_uint) };
        if fd < 0 {
            let e = std::io::Error::last_os_error();
            // SAFETY: a zeroed stat the call fills in; a link is not followed.
            let not_regular = unsafe {
                let mut st: libc::stat = std::mem::zeroed();
                libc::fstatat(
                    w.dir.as_raw_fd(),
                    c.as_ptr(),
                    &mut st,
                    libc::AT_SYMLINK_NOFOLLOW,
                ) == 0
                    && st.st_mode & libc::S_IFMT != libc::S_IFREG
            };
            return Err(if not_regular {
                Open::NotPlain(path)
            } else {
                Open::Io(format!("{}: {e}", path.display()))
            });
        }
        // SAFETY: a descriptor just returned by openat and owned by nobody else.
        let file = unsafe { std::os::unix::io::FromRawFd::from_raw_fd(fd) };
        plain_checked(file, &path)
    }

    /// The opened `file` when it is a regular file with one link, switched to blocking mode.
    fn plain_checked(file: File, path: &Path) -> std::result::Result<File, Open> {
        let m = file
            .metadata()
            .map_err(|e| Open::Io(format!("{}: {e}", path.display())))?;
        if !m.file_type().is_file() || m.nlink() != 1 {
            return Err(Open::NotPlain(path.into()));
        }
        let fd = file.as_raw_fd();
        // SAFETY: plain fcntl flag calls on a descriptor this function owns.
        unsafe {
            let fl = libc::fcntl(fd, libc::F_GETFL);
            if fl >= 0 {
                libc::fcntl(fd, libc::F_SETFL, fl & !libc::O_NONBLOCK);
            }
        }
        Ok(file)
    }

    /// The file locked exclusively, or `None` when another process holds it.
    fn try_exclusive(
        path: &Path,
        exclusive_create: bool,
    ) -> std::result::Result<Option<File>, Open> {
        let f = open_plain(path, true, exclusive_create)?;
        match f.try_lock() {
            Ok(()) => Ok(Some(f)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(Open::Io(format!("{}: {e}", path.display()))),
        }
    }

    /// Whether another process holds `path` (a shared try-lock that fails means held).
    fn is_held(path: &Path) -> std::result::Result<bool, Open> {
        held_by_other(open_plain(path, false, false)?, path)
    }

    /// [`is_held`] for the entry `name` of the waiting folder.
    fn is_held_in(w: &WaitDir, name: &str) -> std::result::Result<bool, Open> {
        held_by_other(open_plain_in(w, name, false, false)?, &w.display(name))
    }

    /// [`WaitDir::rename`] for the unit tests of `priority_tests`, which cannot name the private
    /// `WaitDir`: the folder `waiting` is opened as the waiter opens it.
    #[cfg(test)]
    pub(super) fn rename_for_test(
        waiting: &Path,
        from: &str,
        to: &str,
        held: &File,
    ) -> std::result::Result<(), RenameError> {
        let w = WaitDir::open(waiting, false)
            .map_err(|_| RenameError::Io(std::io::ErrorKind::Other))?;
        w.rename(from, to, held)
    }

    /// [`is_held_in`] for the unit tests of `priority_tests`: `Some(true)` when another open file
    /// holds the lock of the entry, `None` when the entry cannot be opened as a wait file.
    #[cfg(test)]
    pub(super) fn is_held_for_test(waiting: &Path, name: &str) -> Option<bool> {
        let w = WaitDir::open(waiting, false).ok()?;
        is_held_in(&w, name).ok()
    }

    fn held_by_other(f: File, path: &Path) -> std::result::Result<bool, Open> {
        match f.try_lock_shared() {
            Ok(()) => Ok(false),
            Err(TryLockError::WouldBlock) => Ok(true),
            Err(TryLockError::Error(e)) => Err(Open::Io(format!("{}: {e}", path.display()))),
        }
    }

    /// The highest of `slots` (ascending) this caller can lock, with its index: a wide caller
    /// fills a range from the top, so a caller with a narrower range keeps its low slots
    /// (SPEC-20261206-slot-share REQ-3, REQ-4).
    fn take_one(
        folder: &Path,
        slots: &[usize],
    ) -> std::result::Result<Option<(usize, File)>, Open> {
        for &i in slots.iter().rev() {
            if let Some(f) = try_exclusive(&folder.join(format!("slot-{i}")), false)? {
                return Ok(Some((i, f)));
            }
        }
        Ok(None)
    }

    /// [`take_one`] for the unit tests of `share_tests`, which cannot name the private `Open`.
    #[cfg(test)]
    pub(super) fn take_one_for_test(folder: &Path, slots: &[usize]) -> Option<(usize, File)> {
        take_one(folder, slots).ok().flatten()
    }

    /// A process of a dead holder's run to end so its slot can be taken back: one pid that
    /// has the slot file open, or the whole recorded process group (which reaches members
    /// that hold no descriptor).
    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum Target {
        /// A pid the holder lookup found with the slot file open (already without this
        /// caller); it gets SIGKILL at once.
        Pid(i64),
        /// The group `-pgid` of the recorded run: TERM first, KILL after [`GROUP_TERM_GRACE`].
        Group(i64),
    }

    /// The take-back targets for a slot whose recorded holder is dead — pure, so the tests
    /// pin every rule. Empty unless [`alive_of`] says the holder is solidly dead. The pids
    /// are the holder lookup's answer (every one of them has this slot file open, so they
    /// descend from the dead run); `holders_source` `unavailable` reaches here as an empty
    /// slice, and a caller must pass no targets on at all then — "unavailable" is not
    /// "nobody". A `pgid` of the record joins when it is a real group (2..=i32::MAX, not
    /// this caller's own, `kill(-pgid, 0)` answers), and a group that no longer exists or
    /// was never recorded is simply not added.
    pub(super) fn reclaim_targets(record: &Value, holder_pids: &[i64]) -> Vec<Target> {
        if alive_of(record) != Some(false) {
            return Vec::new();
        }
        let mut targets: Vec<Target> = holder_pids
            .iter()
            .copied()
            .filter(|p| (1..=i64::from(i32::MAX)).contains(p))
            .map(Target::Pid)
            .collect();
        if let Some(pgid) = record.get("pgid").and_then(Value::as_i64) {
            let mine = i64::from(unsafe { libc::getpgrp() });
            if (2..=i64::from(i32::MAX)).contains(&pgid) && pgid != mine {
                // SAFETY: signal 0 only probes whether the group still exists.
                if unsafe { libc::kill(-(pgid as libc::pid_t), 0) } == 0 {
                    targets.push(Target::Group(pgid));
                }
            }
        }
        targets
    }

    /// Ends the leftover processes of one dead holder so the next look can take the slot:
    /// SIGKILL to every pid that has the slot file open, TERM to the recorded group, and —
    /// after [`GROUP_TERM_GRACE`], once a group was signalled — KILL to the group. The kills
    /// then let the slot's last descriptor close; the loop keeps polling and `take_one`
    /// picks the slot up.
    fn reclaim_kill(targets: &[Target]) {
        let groups: Vec<i64> = targets
            .iter()
            .filter_map(|t| match *t {
                Target::Pid(_) => None,
                Target::Group(pgid) => Some(pgid),
            })
            .collect();
        for t in targets {
            match *t {
                Target::Pid(pid) => {
                    // SAFETY: kill(2) to a pid the holder lookup found; ESRCH when it just
                    // ended on its own.
                    unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
                }
                Target::Group(pgid) => {
                    // SAFETY: kill(2) with a negative pid signals the process group; ESRCH
                    // when it is already gone.
                    unsafe { libc::kill(-(pgid as libc::pid_t), libc::SIGTERM) };
                }
            }
        }
        if !groups.is_empty() {
            std::thread::sleep(GROUP_TERM_GRACE);
            for pgid in groups {
                // SAFETY: as above; the group may have ended in the grace.
                unsafe { libc::kill(-(pgid as libc::pid_t), libc::SIGKILL) };
            }
        }
    }

    /// The pause between the two holder lookups of one take-back.
    const HOLDER_CONFIRM_GAP: Duration = Duration::from_millis(300);

    /// The take-back itself, at most once per [`RECLAIM_RETRY`] per slot: a slot of `held`
    /// (the caller's `0..max` that is held right now) whose record names a solidly dead
    /// holder (`alive_of` false) has its leftover run ended through [`reclaim_kill`]. The
    /// holder pids come from a source that read the open files (`/proc` or `lsof`); when the
    /// source answers nothing (`unavailable` is not "nobody") nothing is killed and the
    /// caller keeps waiting. Records without a usable pid or without a dead one are left
    /// alone; a slot whose holder is alive is never touched.
    fn reclaim_held(folder: &Path, held: &[usize], last: &mut HashMap<usize, Instant>, by: &str) {
        reclaim_held_with(
            folder,
            held,
            last,
            by,
            super::holders::find,
            HOLDER_CONFIRM_GAP,
        );
    }

    /// [`reclaim_held`] with the holder lookup and the pause between its two looks passed in.
    /// Having the slot file open is no proof of belonging to the dead holder: another waiter
    /// opens it for a moment at every look, and the slot may pass to a new holder between the
    /// record read and the kill (a record of a holder that ended normally stays in the file until
    /// the next holder writes its own). So only a process listed by two looks `gap` apart is
    /// ended, and only when the record, read again after both looks, is still the one that
    /// named the dead holder. One line says what was ended (`take_back_line`, in the slot
    /// folder's `reclaim.log` and on stderr).
    pub(super) fn reclaim_held_with<F>(
        folder: &Path,
        held: &[usize],
        last: &mut HashMap<usize, Instant>,
        by: &str,
        mut find: F,
        gap: Duration,
    ) where
        F: FnMut(&Path) -> Option<(Vec<super::holders::Holder>, &'static str)>,
    {
        for &i in held {
            if last.get(&i).is_some_and(|t| t.elapsed() < RECLAIM_RETRY) {
                continue;
            }
            let path = folder.join(format!("slot-{i}"));
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Ok(record) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            if !record.is_object() || alive_of(&record) != Some(false) {
                continue;
            }
            // From here this slot has had its attempt, whatever it ends with.
            last.insert(i, Instant::now());
            let Some((first, _)) = find(&path) else {
                continue;
            };
            std::thread::sleep(gap);
            let Some((second, _)) = find(&path) else {
                continue;
            };
            // The slot changed hands (or its record was rewritten) during the looks.
            if fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
                continue;
            }
            let pids: Vec<i64> = first
                .iter()
                .map(|h| h.pid)
                .filter(|p| second.iter().any(|h| h.pid == *p))
                .collect();
            let targets = reclaim_targets(&record, &pids);
            if targets.is_empty() {
                continue;
            }
            let line = take_back_line(i, by, &record, &targets);
            eprintln!("heavy-slot: {line}");
            append_reclaim_log(folder, &line);
            reclaim_kill(&targets);
        }
    }

    /// A name cut and with control characters replaced, so a log line stays one line.
    fn one_line(s: &str) -> String {
        s.chars()
            .map(|c| if c.is_control() { '?' } else { c })
            .take(64)
            .collect()
    }

    /// What one take-back says: who (`by`, this process) ended what on which slot, and whose.
    /// Names and pids only — never the dead holder's command, which can carry secrets.
    fn take_back_line(slot: usize, by: &str, record: &Value, targets: &[Target]) -> String {
        let holder = record.get("name").and_then(Value::as_str).unwrap_or("?");
        let pid = record.get("pid").and_then(Value::as_i64).unwrap_or(0);
        let pids: Vec<String> = targets
            .iter()
            .filter_map(|t| match *t {
                Target::Pid(p) => Some(p.to_string()),
                Target::Group(_) => None,
            })
            .collect();
        let mut line = format!(
            "slot-{slot} by={} by_pid={}: ended what the dead holder {} (recorded pid={pid}) left running; pids=[{}]",
            one_line(by),
            std::process::id(),
            one_line(holder),
            pids.join(",")
        );
        for t in targets {
            if let Target::Group(pgid) = *t {
                line.push_str(&format!(" group={pgid}"));
            }
        }
        line
    }

    /// Appends `line`, with the time, to `<folder>/reclaim.log`: a plain file opened without
    /// following a link. A log that cannot be written never stops the take-back.
    fn append_reclaim_log(folder: &Path, line: &str) {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut o = OpenOptions::new();
        o.append(true).create(true).mode(0o600);
        o.custom_flags(libc::O_NOFOLLOW);
        if let Ok(mut f) = o.open(folder.join("reclaim.log")) {
            let _ = f.write_all(format!("unix={secs} {line}\n").as_bytes());
        }
    }

    /// The slots of `0..width` nobody holds now, lowest first: a slot file that does not exist
    /// yet counts as free. `width` is the whole folder (the machine's slot count, or a wider
    /// `--max`), not the caller's own range. Reads only (a shared try-lock that is let go at
    /// once).
    fn free_slots(folder: &Path, width: usize) -> std::result::Result<Vec<usize>, Open> {
        let mut free = Vec::new();
        for i in 0..width {
            let path = folder.join(format!("slot-{i}"));
            match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => free.push(i),
                _ => {
                    if !is_held(&path)? {
                        free.push(i);
                    }
                }
            }
        }
        Ok(free)
    }

    /// The live waiters (their waiting file is locked) and `me`, oldest first by name. An
    /// unlocked file is a waiter that died: it is not counted (REQ-4). Read once per look.
    fn live_waiters(waiting: &WaitDir, me: &str) -> Vec<String> {
        let mut names = waiting.names();
        names.sort();
        names.retain(|n| n.as_str() == me || matches!(is_held_in(waiting, n), Ok(true)));
        names
    }

    /// The names of the waiting files of callers that are gone: a plain file (opened without
    /// following a link, with one link) named like a waiter's own file, whose pid is not alive
    /// and which no process holds locked. `me` (the caller's own file) is never one. A pid that
    /// cannot be judged, a name of any other shape and a file that cannot be opened as a plain
    /// file are left out, so a mistake keeps a file rather than removing a live waiter's
    /// (SPEC-20261123-heavy-slot-leftover REQ-3). Every look goes through the folder's
    /// descriptor, never along its path.
    fn stale_waiters(waiting: &WaitDir, me: &str) -> Vec<String> {
        let mut found: Vec<String> = waiting
            .names()
            .into_iter()
            .filter(|name| {
                name != me
                    && super::waiter_pid(name)
                        .is_some_and(|pid| crate::home_state::pid_alive(pid) == Some(false))
                    && matches!(is_held_in(waiting, name), Ok(false))
            })
            .collect();
        found.sort();
        found
    }

    /// 1-based place of `me` among `live` (oldest first by name), and their count.
    fn queue_place(live: &[String], me: &str) -> (usize, usize) {
        let place = live
            .iter()
            .position(|n| n.as_str() == me)
            .map_or(1, |p| p + 1);
        (place, live.len().max(1))
    }

    /// The `--max` a waiting file names last (`<ns>-<pid>-<max>`); `None` for a name without one
    /// (the Python twin, an older build), a waiter that can use any slot.
    pub(super) fn waiter_max(name: &str) -> Option<usize> {
        let mut parts = name.split('-');
        let (_ns, _pid, max) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || max.is_empty() || !max.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        max.parse().ok()
    }

    /// The slots `me` may take now, lowest first, without the project cap: [`share_out`] for a
    /// machine with no cap and no waiter notes. Kept for the unit tests of the plain handout.
    #[cfg(test)]
    pub(super) fn my_slots(free: Vec<usize>, live: &[String], me: &str) -> Vec<usize> {
        share_out(free, live, &HashMap::new(), me, &HashMap::new(), 0).left
    }

    /// The live heavy runs of each project: one count per project key over the slot `records` of
    /// the slots held now (SPEC-20261206-slot-share REQ-9, REQ-10). A record whose recorded
    /// holder is solidly dead (`alive_of` false; its leftover run is being taken back) counts for
    /// nobody, and neither does a record without a `project` key (an older build, a caller
    /// outside a git repository, an empty or unreadable record). A landing run counts like any
    /// other. Pure.
    pub(super) fn count_by_project(records: &[Value]) -> HashMap<String, usize> {
        let mut counts = HashMap::new();
        for rec in records {
            if alive_of(rec) == Some(false) {
                continue;
            }
            if let Some(p) = rec
                .get("project")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
            {
                *counts.entry(p.to_string()).or_insert(0) += 1;
            }
        }
        counts
    }

    /// [`count_by_project`] over the slots of `0..width` that are not in `free` (the ones held
    /// now). Reads only: each record is read as it is, and one that cannot be read or parsed (a
    /// holder that is rewriting it) counts for nobody this look.
    fn held_project_counts(folder: &Path, width: usize, free: &[usize]) -> HashMap<String, usize> {
        let records: Vec<Value> = (0..width)
            .filter(|i| !free.contains(i))
            .filter_map(|i| fs::read(folder.join(format!("slot-{i}"))).ok())
            .filter_map(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .collect();
        count_by_project(&records)
    }

    /// The notes of the live waiters that matter to `me`: its own (`mine`, known without reading
    /// a file) and those of the waiters that arrived before it, read from the content of their
    /// waiting files. A file that cannot be opened as a plain file is left out, which reads as
    /// "no key, not the landing" ([`super::parse_queue_note`]). Reads only.
    fn waiter_notes(
        waiting: &WaitDir,
        live: &[String],
        me: &str,
        mine: &super::QueueNote,
    ) -> HashMap<String, super::QueueNote> {
        let mut notes = HashMap::new();
        for name in live {
            if name.as_str() == me {
                notes.insert(name.clone(), mine.clone());
            } else if name.as_str() < me {
                if let Ok(mut f) = open_plain_in(waiting, name, false, false) {
                    let mut bytes = Vec::new();
                    let _ = f.read_to_end(&mut bytes);
                    notes.insert(name.clone(), super::parse_queue_note(&bytes));
                }
            }
        }
        notes
    }

    /// Whether the waiter with `note` is held back by its project's cap right now
    /// (SPEC-20261206-slot-share REQ-9, REQ-10): its project already has `cap` runs in `counts`.
    /// A landing, a waiter without a project key or without a note, and a cap of 0 (the
    /// `--short` folder, D-5) are never held back. Pure.
    pub(super) fn project_blocked(
        note: Option<&super::QueueNote>,
        counts: &HashMap<String, usize>,
        cap: usize,
    ) -> bool {
        let Some(note) = note else {
            return false;
        };
        if cap == 0 || note.landing {
            return false;
        }
        note.project
            .as_deref()
            .is_some_and(|p| counts.get(p).copied().unwrap_or(0) >= cap)
    }

    /// What one look hands to the caller: the slots left once the earlier waiters have theirs,
    /// and whether the caller's own project cap holds it back.
    #[derive(Debug, PartialEq, Eq)]
    pub(super) struct Share {
        /// The `free` slots (ascending) that remain for `me`, whatever its project cap says.
        pub(super) left: Vec<usize>,
        /// The caller's project is at its cap after the earlier waiters took theirs: the caller
        /// takes none of `left` and waits (REQ-9).
        pub(super) blocked: bool,
    }

    /// The slots `me` may take now: its `free` slots (ascending) that remain once every live
    /// waiter of `live` that arrived before it has been given, in arrival order, the highest
    /// remaining slot it can use (below its own `--max`) — the slot it takes itself
    /// ([`take_one`] goes from the top) — and whether its project's cap holds `me` back
    /// (SPEC-20261206-slot-share REQ-4, REQ-9 to REQ-11).
    ///
    /// `held` is the live runs per project (the slots held now) and `cap` the most one project may
    /// have; `notes` the waiting-file notes by waiting-file name. An earlier waiter that its own
    /// project cap holds back right now ([`project_blocked`]) is skipped, so the slot it could
    /// not take stays for a later waiter of another project (REQ-11); an earlier waiter that is
    /// not held back is given its slot and counts as one more run of its project, so a later
    /// waiter of the same project meets the cap in the arrival order (REQ-9). A cap of 0 and
    /// waiters without notes give the plain handout. Pure.
    pub(super) fn share_out(
        mut free: Vec<usize>,
        live: &[String],
        notes: &HashMap<String, super::QueueNote>,
        me: &str,
        held: &HashMap<String, usize>,
        cap: usize,
    ) -> Share {
        let mut counts = held.clone();
        for w in live.iter().filter(|n| n.as_str() < me) {
            if free.is_empty() {
                break;
            }
            let note = notes.get(w.as_str());
            if project_blocked(note, &counts, cap) {
                continue;
            }
            let can = waiter_max(w).unwrap_or(usize::MAX);
            if let Some(i) = free.iter().rposition(|&s| s < can) {
                free.remove(i);
                if let Some(p) = note.and_then(|n| n.project.as_deref()) {
                    *counts.entry(p.to_string()).or_insert(0) += 1;
                }
            }
        }
        let blocked = project_blocked(notes.get(me), &counts, cap);
        Share {
            left: free,
            blocked,
        }
    }

    /// A slot held by this process or inherited from the one that started it. Dropping it lets
    /// this process's hold go; the operating system frees the slot when no process has the file
    /// open any more.
    pub struct Held {
        slot: usize,
        path: PathBuf,
        /// `None` for an inherited slot: the descriptor belongs to the process that took it.
        file: Option<File>,
        fd: libc::c_int,
        /// The CPU free percentage read when this caller took the slot and the limit it was
        /// held against; `None` when the machine gave no reading or the slot is inherited.
        cpu_seen: Option<(u64, u64)>,
        /// The wait for CPU headroom this caller went through; `None` when it did not wait.
        cpu_wait: Option<CpuWaited>,
        /// The seconds this caller spent in the queue before it took the slot; `None` when the
        /// slot came inherited (SPEC-20261205-heavy-slot-guards REQ-1).
        slot_wait: Option<u64>,
        /// How the caller got the slot: `inherited`, `queued`, or `acquired` (REQ-1).
        kind: &'static str,
        /// The caller's project key ([`super::project_key`]), written into the slot record;
        /// `None` outside a git repository and for an inherited slot, whose record is its
        /// owner's (SPEC-20261206-slot-share REQ-7, REQ-8).
        project: Option<String>,
        /// Whether the slot came from the `--short` folder (the limits' `machine_max` is 0 there),
        /// whose runs end at [`super::SHORT_TIME_LIMIT`] at the latest (card C-841, C-803
        /// criterion 7); `false` for an inherited slot, which keeps its owner's limit.
        short: bool,
    }

    /// A wait for CPU headroom that happened: the whole seconds spent held back (rounded up, at
    /// least 1) and whether the cap of [`CPU_WAIT_CAP`] ended it.
    struct CpuWaited {
        secs: u64,
        capped: bool,
    }

    impl Held {
        pub fn slot(&self) -> usize {
            self.slot
        }

        /// The seconds this caller waited for CPU headroom before it took the slot; `None` when
        /// it did not wait.
        pub fn cpu_waited_secs(&self) -> Option<u64> {
            self.cpu_wait.as_ref().map(|w| w.secs)
        }

        /// The seconds this caller spent in the slot queue before it took the slot; `None` when
        /// the slot came inherited (REQ-1).
        pub fn slot_waited_secs(&self) -> Option<u64> {
            self.slot_wait
        }

        /// How this caller got the slot: `inherited`, `queued`, or `acquired` (REQ-1).
        pub fn kind(&self) -> &'static str {
            self.kind
        }

        /// Whether the slot came from the process that started this one (REQ-5).
        pub fn inherited(&self) -> bool {
            self.file.is_none()
        }

        /// The line a caller prints once it has the slot: `heavy-slot: slot <i> taken by <name>`,
        /// or `heavy-slot: <name> reuses slot <i> it inherited`. A CPU reading follows as
        /// `; cpu free <n>% (limit <m>%)`, or `(rule off)` for a limit of 0. A caller that
        /// waited for CPU headroom ends the line with `; waited <n>s for CPU headroom`, with
        /// `; cpu wait ended by the 300 s cap after <n>s` before that when the cap ended it.
        pub fn taken_line(&self, name: &str) -> String {
            let mut line = if self.inherited() {
                format!("heavy-slot: {name} reuses slot {} it inherited", self.slot)
            } else {
                format!("heavy-slot: slot {} taken by {name}", self.slot)
            };
            if let Some((free, limit)) = self.cpu_seen {
                let rule = match limit {
                    0 => "rule off".to_string(),
                    l => format!("limit {l}%"),
                };
                line.push_str(&format!("; cpu free {free}% ({rule})"));
            }
            if let Some(w) = &self.cpu_wait {
                if w.capped {
                    line.push_str(&format!(
                        "; cpu wait ended by the {} s cap after {}s",
                        CPU_WAIT_CAP.as_secs(),
                        w.secs
                    ));
                }
                line.push_str(&format!("; waited {}s for CPU headroom", w.secs));
            }
            line
        }

        /// Whether the slot came from the `--short` folder, so its run is capped at
        /// [`super::short_limit_secs`].
        pub fn is_short(&self) -> bool {
            self.short
        }

        /// Whether there is an open descriptor to hand to a child; a slot found through the process
        /// tree has none (card C-841).
        pub fn has_descriptor(&self) -> bool {
            self.fd >= 0
        }

        /// The [`super::SLOT_FD_ENV`] value for a child: `<fd>:<slot path>`.
        pub fn env_value(&self) -> std::ffi::OsString {
            let mut v = std::ffi::OsString::from(format!("{}:", self.fd));
            v.push(self.path.as_os_str());
            v
        }

        /// Overwrites the slot record that `status` reads; an inherited slot keeps its owner's.
        fn write_record(&mut self, name: &str, command: &[String]) {
            let Some(file) = self.file.as_mut() else {
                return;
            };
            let mut record = slot_record(
                name,
                command,
                self.slot,
                self.slot_wait.unwrap_or(0),
                self.kind,
                self.project.as_deref(),
            );
            // SPEC-20261218-batch-slot-idle-release REQ-4: what the holder does with the slot. A
            // holder takes a slot to run a check command, so the record says `checking`; a holder
            // that has no check to run gives the slot back instead of keeping it. Added here, not
            // in `slot_record`, whose key set earlier readers pin.
            record["phase"] = json!(super::PHASE_CHECKING);
            let _ = file.set_len(0);
            let _ = file.seek(SeekFrom::Start(0));
            let _ = writeln!(file, "{record}");
            // The card of the checkout the holder runs in, when the ledger names one, so that
            // `card status` can link a run whose name is no lane (SPEC-20261215-lane-status-line
            // REQ-4). It is added after the record above: reading the ledger is slow, and the
            // previous holder's record must not stay in a taken slot meanwhile.
            if let Some(rank) = std::env::current_dir()
                .ok()
                .and_then(|cwd| super::card_rank(&cwd))
            {
                self.patch_record("card", json!(rank.card));
            }
        }

        /// Adds the command's process-group id (`pgid`) to the record [`write_record`]
        /// wrote, once the command has started and leads the group: a take-back of this
        /// slot reaches the group even when a member holds no descriptor. Read-modify-write
        /// like `status` reads it; an inherited slot keeps its owner's record.
        fn patch_record_pgid(&mut self, pgid: i64) {
            self.patch_record("pgid", json!(pgid));
        }

        /// Sets one key of the slot record, keeping the rest.
        fn patch_record(&mut self, key: &str, value: Value) {
            let Some(file) = self.file.as_mut() else {
                return;
            };
            let mut record = {
                let mut buf = Vec::new();
                let _ = file.seek(SeekFrom::Start(0));
                if file.read_to_end(&mut buf).is_ok() {
                    serde_json::from_slice::<Value>(&buf)
                        .ok()
                        .filter(Value::is_object)
                        .unwrap_or_else(|| json!({}))
                } else {
                    json!({})
                }
            };
            record[key] = value;
            let _ = file.set_len(0);
            let _ = file.seek(SeekFrom::Start(0));
            let _ = writeln!(file, "{record}");
        }
    }

    /// A holder that took the slot gives it back when it ends: `flock(LOCK_UN)` on its own open
    /// file description unlocks it for every descriptor that shares that description, so a
    /// descendant that outlives the command and still has the descriptor open (a test child, a
    /// background process) no longer keeps the slot. A holder killed by SIGKILL never gets here;
    /// the next caller that could take the slot then ends the dead holder's leftover processes
    /// and takes the slot back (the module doc). An inherited slot (`file` is `None`) belongs
    /// to the outer holder and is never unlocked here.
    impl Drop for Held {
        fn drop(&mut self) {
            if self.file.is_some() {
                // SAFETY: flock(2) on the descriptor this value owns; it is closed after this.
                unsafe { libc::flock(self.fd, libc::LOCK_UN) };
            }
        }
    }

    /// The slot named by [`super::SLOT_FD_ENV`], reused only when all of these hold; anything
    /// else is `None`, and the caller queues as before:
    /// 1. the path names `slot-<digits>` in `folder` itself (the same folder by device and inode,
    ///    so another spelling of its path counts) and that slot file is a plain file;
    /// 2. the descriptor is open on that very file (same device and inode);
    /// 3. someone holds the slot now: a shared try-lock on a fresh open of it fails;
    /// 4. an exclusive non-blocking `flock` on the descriptor succeeds. A `flock` belongs to the
    ///    open file description, so with the slot held (3) this succeeds only when the descriptor
    ///    shares the holder's description — the one the process that took the slot handed down —
    ///    and fails for the slot file opened anew, by this process or any other.
    ///
    /// Step 3 comes first so the check never takes a slot that nobody held. Should the holder let
    /// the slot go between 3 and 4, step 4 takes it on the descriptor's own description, and the
    /// slot still has one holder.
    fn inherited(folder: &Path) -> Option<Held> {
        let value = std::env::var_os(super::SLOT_FD_ENV)?;
        let bytes = value.as_bytes();
        let colon = bytes.iter().position(|&b| b == b':')?;
        let fd: libc::c_int = std::str::from_utf8(&bytes[..colon]).ok()?.parse().ok()?;
        if fd < 0 {
            return None;
        }
        let named = Path::new(std::ffi::OsStr::from_bytes(&bytes[colon + 1..]));
        let file_name = named.file_name()?.to_str()?;
        let digits = file_name.strip_prefix("slot-")?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let slot: usize = digits.parse().ok()?;
        let (theirs, ours) = (
            fs::metadata(named.parent()?).ok()?,
            fs::metadata(folder).ok()?,
        );
        if (theirs.dev(), theirs.ino()) != (ours.dev(), ours.ino()) {
            return None;
        }
        let here = folder.join(file_name);
        let m = fs::symlink_metadata(&here).ok()?;
        if !m.file_type().is_file() {
            return None;
        }
        // SAFETY: fstat fills the zeroed struct for a descriptor number; a closed one fails.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(fd, &mut st) } != 0 {
            return None;
        }
        #[allow(clippy::unnecessary_cast)]
        let same = (st.st_dev as u64, st.st_ino as u64) == (m.dev(), m.ino());
        if !same || !matches!(is_held(&here), Ok(true)) {
            return None;
        }
        // SAFETY: flock(2) on a descriptor number; a closed one fails with EBADF.
        if unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return None;
        }
        Some(Held {
            slot,
            path: here,
            file: None,
            fd,
            cpu_seen: None,
            cpu_wait: None,
            slot_wait: None,
            kind: "inherited",
            project: None,
            short: false,
        })
    }

    /// The parent of process `pid`; `None` when it cannot be read (the process has ended, or the
    /// system does not say). Linux reads `/proc/<pid>/stat`, macOS asks `proc_pidinfo`.
    #[cfg(target_os = "linux")]
    pub(super) fn ppid_of(pid: libc::pid_t) -> Option<libc::pid_t> {
        let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // `pid (name) state ppid ...`: the name may hold spaces and brackets, so the fields are
        // read after its last closing bracket.
        let rest = &text[text.rfind(')')? + 1..];
        rest.split_whitespace().nth(1)?.parse().ok()
    }

    #[cfg(target_os = "macos")]
    pub(super) fn ppid_of(pid: libc::pid_t) -> Option<libc::pid_t> {
        // SAFETY: proc_pidinfo fills at most `size` bytes of the zeroed struct it is given.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let got = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTBSDINFO,
                0,
                (&mut info as *mut libc::proc_bsdinfo).cast(),
                size,
            )
        };
        (got == size).then_some(info.pbi_ppid as libc::pid_t)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub(super) fn ppid_of(_pid: libc::pid_t) -> Option<libc::pid_t> {
        None
    }

    /// A slot held by a process that started this one, found through the process tree when the
    /// descriptor of [`inherited`] did not come down (a clean environment, `env -i`, a closed
    /// descriptor): the slot of `folder` that someone holds now whose record names a live pid
    /// that is a proper ancestor of this process (card C-841, C-803 criterion 1). The caller
    /// reuses it as an inherited slot and never queues behind its own ancestor, which would wait
    /// for the caller to end. Only the process tree counts: a record whose pid is not above this
    /// process, one whose pid has ended, and a slot nobody holds are all left to the queue.
    /// The reused slot has no descriptor (`fd` is -1), so a command under it gets no
    /// [`super::SLOT_FD_ENV`] and a nested caller there finds the slot by this same rule.
    fn ancestor_held(folder: &Path) -> Option<Held> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .ok()?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| {
                n.strip_prefix("slot-")
                    .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            })
            .collect();
        names.sort();
        let me = i64::from(std::process::id());
        for name in names {
            let path = folder.join(&name);
            if !matches!(is_held(&path), Ok(true)) {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Some(record) = serde_json::from_slice::<Value>(&bytes)
                .ok()
                .filter(Value::is_object)
            else {
                continue;
            };
            let Some(holder) = record["pid"].as_i64().filter(|p| *p > 1) else {
                continue;
            };
            if alive_of(&record) != Some(true) {
                continue;
            }
            let climbs = |p: i64| {
                libc::pid_t::try_from(p)
                    .ok()
                    .and_then(ppid_of)
                    .map(i64::from)
            };
            if !super::is_ancestor(holder, me, climbs) {
                continue;
            }
            let slot: usize = name.strip_prefix("slot-")?.parse().ok()?;
            return Some(Held {
                slot,
                path,
                file: None,
                fd: -1,
                cpu_seen: None,
                cpu_wait: None,
                slot_wait: None,
                kind: "inherited",
                project: None,
                short: false,
            });
        }
        None
    }

    /// The descriptor stays open in the children this process starts.
    fn keep_for_children(fd: libc::c_int) {
        // SAFETY: fcntl on a descriptor the caller owns.
        unsafe {
            let fl = libc::fcntl(fd, libc::F_GETFD);
            if fl >= 0 {
                libc::fcntl(fd, libc::F_SETFD, fl & !libc::FD_CLOEXEC);
            }
        }
    }

    fn now_ns() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    }

    /// The slot record a holder writes (`status` reads it): the keys of every earlier build, and
    /// one optional key, `project`, the caller's project key, present only when there is one
    /// (SPEC-20261206-slot-share REQ-7, REQ-8). A reader that does not know the key ignores it, and
    /// a record without it (an older build, a caller outside a git repository) is read as before.
    pub(super) fn slot_record(
        name: &str,
        command: &[String],
        slot: usize,
        wait_secs: u64,
        kind: &str,
        project: Option<&str>,
    ) -> Value {
        let mut record = json!({
            "name": name,
            "command": command,
            "pid": std::process::id(),
            "started_unix": SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            "slot": slot,
            // REQ-1 (SPEC-20261205-heavy-slot-guards): how long the caller queued and
            // which way it got the slot, so the status and the flow measure read the wait.
            "wait_secs": wait_secs,
            "kind": kind,
        });
        if let Some(project) = project {
            record["project"] = json!(project);
        }
        record
    }

    fn refused(p: &Path) -> u8 {
        eprintln!(
            "heavy-slot: refused {}: not a plain file (symlink, FIFO, device, folder or hard link); nothing was written and COMMAND did not run — remove it or pass another --dir",
            p.display()
        );
        REFUSED
    }

    fn refused_folder(p: &Path) -> u8 {
        eprintln!(
            "heavy-slot: refused {}: the waiting folder is not a real folder (a symlink or a file); nothing was written or removed and COMMAND did not run — remove it or pass another --dir",
            p.display()
        );
        REFUSED
    }

    fn io(e: &str) -> u8 {
        eprintln!("heavy-slot: {e}; COMMAND did not run");
        REFUSED
    }

    /// How many times a caller tries the lock of its own fresh waiting file, and the pause
    /// between tries: another waiter's look (a shared try-lock let go at once) can hold it for a
    /// moment, which is no reason to give up.
    const OWN_LOCK_TRIES: u32 = 50;
    const OWN_LOCK_PAUSE: Duration = Duration::from_millis(10);

    /// How many times a waiter tries to move its waiting file to the p0 place once it is due;
    /// the next look tries again after a failed move.
    const AGE_TRIES: u32 = 3;

    /// The exclusive lock of this caller's own fresh waiting file, tried up to `tries` times
    /// `pause` apart while another process holds it for a moment; still held after that, it is
    /// an error.
    pub(super) fn lock_own(
        file: &File,
        path: &Path,
        tries: u32,
        pause: Duration,
    ) -> std::result::Result<(), String> {
        for i in 0..tries {
            match file.try_lock() {
                Ok(()) => return Ok(()),
                Err(TryLockError::WouldBlock) => {
                    if i + 1 < tries {
                        std::thread::sleep(pause);
                    }
                }
                Err(TryLockError::Error(e)) => return Err(format!("{}: {e}", path.display())),
            }
        }
        Err(format!("{}: held by another process", path.display()))
    }

    /// Waits for a slot and returns it held, with its close-on-exec flag cleared so the
    /// children of this process keep it, and its record naming `name` and `command`. A slot
    /// inherited in [`super::SLOT_FD_ENV`] from the process that started this one is reused
    /// without queueing (REQ-5). Otherwise the caller queues in arrival order (REQ-4, the module
    /// doc); the waiting lines go to `progress`, and the caller announces the slot it got
    /// ([`Held::taken_line`]). A machine over `limits` gets [`BUSY`]; a waiter whose parent
    /// ended leaves the queue with [`REFUSED`] — nobody is left to take its result (#2677 items
    /// 3, 4). A caller that could take a slot while the CPU free percentage is below
    /// `limits.min_cpu_free_pct` keeps its place in the queue and waits (the module doc's CPU
    /// rule), at most [`CPU_WAIT_CAP`].
    pub fn hold(
        folder: &Path,
        max: usize,
        name: &str,
        command: &[String],
        limits: Limits,
        progress: &mut dyn Write,
    ) -> std::result::Result<Held, u8> {
        hold_ordered(folder, max, name, command, limits, progress, false)
    }

    /// [`hold`] with the place the caller queues at: `front` writes the arrival stamp of the
    /// waiting file in microseconds ([`super::waiting_stamp`]), so the file sorts ahead of every
    /// waiting file stamped in nanoseconds and the caller starts before them
    /// (SPEC-20261126-leader-slot-front REQ-1 to REQ-3). Callers whose `front` is true keep their
    /// arrival order among themselves. Nothing else differs: the slot count, the limits, the
    /// refusals and the CPU rule are the same for both places (REQ-6).
    pub fn hold_ordered(
        folder: &Path,
        max: usize,
        name: &str,
        command: &[String],
        limits: Limits,
        progress: &mut dyn Write,
        front: bool,
    ) -> std::result::Result<Held, u8> {
        // The planned test-target count of this request, taken first so that it serves this
        // request only, whatever path the call takes. It only picks the size band of the
        // waiting name: the slot count, the limits and the CPU and project rules never read it
        // (SPEC-20261219-queue-size-order REQ-8).
        let targets = super::request_targets();
        if max < 1 {
            eprintln!("heavy-slot: acquire needs --max >= 1 and a command after --");
            return Err(USAGE);
        }
        // The descriptor of an outer holder first, then the outer holder found in the process
        // tree when the descriptor did not come down (card C-841): neither queues.
        if let Some(held) = inherited(folder).or_else(|| ancestor_held(folder)) {
            return Ok(held);
        }
        // The queue wait starts here: the inherited paths above never queue (REQ-1).
        let began = Instant::now();
        // The first CPU reading of the CPU rule; a limit of 0 switches the rule off and takes none.
        let mut gauge = (limits.min_cpu_free_pct > 0).then(CpuGauge::new);
        // The load rule's threshold, once per run (card C-854); `None` when the rule is off.
        let load_cap = load_limit(cpu_cores(), limits.max_load_pct);
        let cwd = std::env::current_dir().unwrap_or_else(|_| folder.to_path_buf());
        if let Some(why) = over_limits(&cwd, limits) {
            return Err(busy(name, &why, &cwd));
        }
        let ppid = parent();
        // The slot folder may be new; `waiting` inside it must be a real folder, opened once
        // without following a link (SPEC-20261123-heavy-slot-leftover REQ-5): every look at it
        // and every removal in it goes through that descriptor.
        if let Err(e) = fs::create_dir_all(folder) {
            return Err(io(&format!("creating {} failed ({e})", folder.display())));
        }
        let waiting = match WaitDir::open(&folder.join("waiting"), true) {
            Ok(w) => w,
            Err(Open::Io(e)) => return Err(io(&e)),
            Err(Open::NotFolder(p)) => return Err(refused_folder(&p)),
            Err(Open::NotPlain(p)) => return Err(refused(&p)),
        };
        // The slots this caller may take, and the width of the folder it looks at: the landing
        // sees the whole machine and a lane never takes the top slot (SPEC-20261206-slot-share
        // REQ-5, REQ-6). The width is never narrower than the caller's own `--max`.
        let width = limits.machine_max.max(max);
        // The caller's project, asked of git once per run (SPEC-20261206-slot-share REQ-7); none
        // outside a git repository (REQ-8). The waiting file and the slot record both carry it.
        let main = super::project_main(&cwd);
        let project = main.as_deref().map(super::project_key_of);
        // The project's own cap on its slots narrows the range of a run that is neither the
        // landing nor a `--short` run (SPEC-20261128-resource-defaults REQ-14, REQ-15); the
        // waiting file below names the narrowed end, so the others see what this caller can use.
        let (offered, cap_line) = super::narrowed_offer(
            super::offered_range(limits.machine_max, max, front),
            front,
            limits.machine_max == 0,
            main.as_deref(),
        );
        if let Some(line) = cap_line {
            eprintln!("{line}");
        }
        // The card the caller queues for, asked once per run; the landing never looks one up. The
        // rank only picks the name, the note and the age step: how many callers run at once, the
        // limits and the project cap do not read it.
        let rank = if front { None } else { super::card_rank(&cwd) };
        let note = super::queue_note_ranked(project.as_deref(), front, rank.as_ref());
        // The most runs this caller's project may have at once (REQ-9); 0 for the `--short`
        // folder, which applies no cap (D-5). A caller without a key and the landing are never
        // held back by it (REQ-8, REQ-10); the caller's own note is read back the way another
        // waiter reads it, so both sides see the same project and landing flag.
        let cap = super::project_cap(limits.machine_max);
        let my_note = super::parse_queue_note(note.as_bytes());
        // Every caller queues first, so one that arrived earlier is never passed (REQ-4); the
        // name ends with the number of slots this caller can use (the end of its offered range),
        // so the others know which slots it can use: a lane's name never covers the top slot.
        // The arrival time is kept: a waiter that takes the p0 place later keeps its own arrival.
        let arrival_ns = now_ns();
        let mut me = super::waiting_name(
            front,
            rank.as_ref()
                .map(|r| super::class_with_band(r.class, super::size_band(targets))),
            arrival_ns,
            std::process::id(),
            offered.end,
        );
        let queue = |name: &str| -> std::result::Result<File, Open> {
            let wait_path = waiting.display(name);
            let mut f = open_plain_in(&waiting, name, true, true)?;
            lock_own(&f, &wait_path, OWN_LOCK_TRIES, OWN_LOCK_PAUSE).map_err(Open::Io)?;
            // The waiter's note, written once the file is locked as its own. A reader that
            // finds the file empty or half written reads "no key, not the landing"
            // ([`super::parse_queue_note`]); a failed write leaves it empty, which is the same.
            let _ = f.write_all(note.as_bytes());
            Ok(f)
        };
        let mut wait_file = match queue(&me) {
            Err(Open::NotPlain(p) | Open::NotFolder(p)) => return Err(refused(&p)),
            Err(Open::Io(e)) => return Err(io(&e)),
            Ok(f) => f,
        };
        // The files of callers that died while waiting are removed once per call; this caller's
        // own file is locked and never among them.
        for stale in stale_waiters(&waiting, &me) {
            let _ = waiting.remove(&stale);
        }
        let mut last = None;
        let mut waited = false;
        // The CPU rule: the time spent held back by it (closed intervals, and the one that is
        // open since `low_since`), when its line was last printed, and whether the cap ended it.
        let mut cpu_waited = Duration::ZERO;
        let mut low_since: Option<Instant> = None;
        let mut cpu_said: Option<Instant> = None;
        let mut cpu_capped = false;
        // The reading of the latest look, for the slot line.
        let mut cpu_free;
        // Per slot, the last take-back tried on a dead holder's slot (`reclaim_held`).
        let mut reclaimed: HashMap<usize, Instant> = HashMap::new();
        // Whether the project cap is what holds this caller back at the latest look (set at every
        // look), and whether its line has been printed for the present stretch of waiting.
        let mut cap_wait;
        let mut cap_said = false;
        // The slots held at the latest look, and when the long-wait line (who holds the slots,
        // after [`super::long_wait_secs`] in the queue) was last printed (card C-841).
        let mut held_now: Vec<usize> = Vec::new();
        let mut long_said: Option<Instant> = None;
        // The age cap, once per run, and how many times the move to the p0 place was tried.
        let cap_age = super::age_cap_secs();
        let mut age_tries = 0u32;
        let taken = loop {
            // Read at every look, so a reading is always the last pause's and not an older one;
            // before the queue is read, since the first reading may wait out the sample gap.
            cpu_free = gauge.as_mut().and_then(CpuGauge::read);
            // One read of the queue per look serves both the turn and the place.
            let live = live_waiters(&waiting, &me);
            let mut cpu_hold = false;
            let look = free_slots(folder, width).map(|free| {
                // The offered slots held right now are the take-back candidates; the free
                // ones are not (one may be handed to an earlier waiter, and a free slot has
                // no dead holder to end).
                let held = offered
                    .clone()
                    .filter(|i| !free.contains(i))
                    .collect::<Vec<usize>>();
                // The runs of every project in the slots held now, and the notes of the
                // earlier waiters, read only when a cap applies (REQ-9, REQ-11).
                let (counts, notes) = if cap > 0 {
                    (
                        held_project_counts(folder, width, &free),
                        waiter_notes(&waiting, &live, &me, &my_note),
                    )
                } else {
                    (HashMap::new(), HashMap::new())
                };
                // The earlier waiters are given their slots out of the whole folder (one that
                // its own project cap holds back is passed over), then this caller keeps only
                // the ones it may take, and none when its own project is at the cap.
                let share = share_out(free, &live, &notes, &me, &counts, cap);
                let usable = share
                    .left
                    .into_iter()
                    .filter(|i| offered.contains(i))
                    .collect::<Vec<usize>>();
                let capped = share.blocked && !usable.is_empty();
                let mine = if share.blocked { Vec::new() } else { usable };
                (mine, held, capped)
            });
            match look {
                Err(e) => break Err(e),
                Ok((mine, held, capped)) => {
                    cap_wait = capped;
                    held_now.clone_from(&held);
                    // The rule only holds back a caller that could take a slot now: time spent
                    // behind other callers is the queue's wait, not the CPU's.
                    let low = cpu_free.filter(|&f| !mine.is_empty() && f < limits.min_cpu_free_pct);
                    // The load rule (card C-854) is one more reason to wait for CPU headroom, with
                    // the same line family, cap and accounting: the 1-minute load average over
                    // the threshold holds back a caller that could take a slot now.
                    let load_now = load_cap.and_then(|_| load_1m());
                    let load_high = !mine.is_empty() && load_is_over(load_now, load_cap);
                    let reason = match (low, load_now) {
                        (Some(f), _) => Some(format!(
                            "cpu free {f}% is below {}% ({} cores)",
                            limits.min_cpu_free_pct,
                            cpu_cores()
                        )),
                        (None, Some(l)) if load_high => Some(format!(
                            "load {l:.2} is above {:.2} ({}% of {} cores)",
                            load_cap.unwrap_or(0.0),
                            limits.max_load_pct,
                            cpu_cores()
                        )),
                        _ => None,
                    };
                    let now = Instant::now();
                    match reason {
                        Some(text) => {
                            let since = *low_since.get_or_insert(now);
                            match cpu_wait_decision(true, cpu_waited + now.duration_since(since)) {
                                CpuStep::Wait => {
                                    cpu_hold = true;
                                    if cpu_said
                                        .is_none_or(|t| now.duration_since(t) >= CPU_SAY_EVERY)
                                    {
                                        let _ = writeln!(
                                            progress,
                                            "heavy-slot: waiting for CPU headroom; {text}"
                                        );
                                        cpu_said = Some(now);
                                    }
                                }
                                CpuStep::Run => cpu_capped = true,
                            }
                        }
                        None => {
                            if let Some(since) = low_since.take() {
                                cpu_waited += now.duration_since(since);
                            }
                            cpu_said = None;
                        }
                    }
                    if !cpu_hold {
                        match take_one(folder, &mine) {
                            Ok(Some(t)) => break Ok(Some(t)),
                            // Nothing of `0..max` is free: a solidly dead holder's slot is
                            // taken back for its dead owner (the module doc), then the loop
                            // keeps polling until the last descriptor is closed.
                            Ok(None) => reclaim_held(folder, &held, &mut reclaimed, name),
                            Err(e) => break Err(e),
                        }
                    }
                }
            }
            if !cpu_hold {
                // The project cap holds this caller although a slot it may take is free: say so
                // once per stretch of waiting, so the wait is not read as a missing slot.
                if cap_wait && !cap_said {
                    let _ = writeln!(
                        progress,
                        "heavy-slot: waiting for the project cap; this project may hold at most {cap} slot(s) at once, and the free slot is left to other projects"
                    );
                }
                cap_said = cap_wait;
                let place = queue_place(&live, &me);
                if last != Some(place) {
                    let _ = writeln!(
                        progress,
                        "heavy-slot: waiting {} of {} for {max} slot(s); {}",
                        place.0,
                        place.1,
                        machine_line(&cwd)
                    );
                    last = Some(place);
                }
                // A long queue says who holds the slots, again each time as long passes, so a
                // stalled holder is seen at the waiter and not only in `status`.
                let queued = began.elapsed().as_secs();
                let every = super::long_wait_secs();
                if queued >= every
                    && long_said.is_none_or(|t| t.elapsed().as_secs() >= every.max(1))
                {
                    if let Some(line) = longest_holder_line(folder, &held_now, queued) {
                        let _ = writeln!(progress, "{line}");
                    }
                    long_said = Some(Instant::now());
                }
            }
            waited = true;
            std::thread::sleep(POLL);
            if parent() != ppid {
                break Ok(None);
            }
            // A waiter that has queued for the age cap takes the p0 place: its own waiting file
            // moves to the p0 class with its first arrival, so it passes the newer p0 waiters
            // and every unranked one and stays behind an older p0 waiter. The landing never
            // moves. A move that fails keeps the old name and is tried again at the next look,
            // three times at most; it is never an error.
            if !front
                && age_tries < AGE_TRIES
                && super::should_age_name(&me, began.elapsed().as_secs(), cap_age)
            {
                match super::aged_name(&me, arrival_ns / 1_000) {
                    Some(new) => {
                        age_tries += 1;
                        if waiting.rename(&me, &new, &wait_file).is_ok() {
                            let _ = writeln!(
                                progress,
                                "heavy-slot: {name} has waited {}s, past the {cap_age}s age cap; it now queues in the p0 place and keeps its arrival order",
                                began.elapsed().as_secs()
                            );
                            me = new;
                        }
                    }
                    // A name that cannot be moved up never will: no more tries.
                    None => age_tries = AGE_TRIES,
                }
            }
            // A waiting file that vanished is made again under the same name: the place
            // stays the one of the arrival.
            if waiting.is_missing(&me) {
                // The assignment lets the old, unlinked file go.
                match queue(&me) {
                    Ok(f) => wait_file = f,
                    Err(e) => break Err(e),
                }
            }
        };
        drop(wait_file);
        let _ = waiting.remove(&me);
        let (slot, file) = match taken {
            Ok(Some(t)) => {
                // The machine may have changed during the wait: judge it again before
                // starting; dropping the slot file frees the slot.
                if waited {
                    if let Some(why) = over_limits(&cwd, limits) {
                        return Err(busy(name, &why, &cwd));
                    }
                }
                t
            }
            Ok(None) => {
                eprintln!(
                    "heavy-slot: {name} left the queue: the process that started it (pid {ppid}) has ended; COMMAND did not run"
                );
                return Err(REFUSED);
            }
            Err(Open::NotPlain(p) | Open::NotFolder(p)) => return Err(refused(&p)),
            Err(Open::Io(e)) => return Err(io(&e)),
        };
        // #2930 item 6: the run starts, but the disk is getting short — stderr only, so
        // stdout and the exit code stay COMMAND's own.
        if let Some(line) = low_space_line(measured(&cwd).free, limits.min_free_gb, &cwd) {
            eprintln!("heavy-slot: {line}");
        }
        let fd = file.as_raw_fd();
        keep_for_children(fd);
        // An absolute path, so a nested caller in another working folder finds the same folder.
        let path = std::env::current_dir()
            .map_or_else(|_| folder.to_path_buf(), |c| c.join(folder))
            .join(format!("slot-{slot}"));
        // The interval the loop left open (the cap ended it) counts too; whole seconds, rounded
        // up, so a caller that was held back at all says at least 1.
        if let Some(since) = low_since.take() {
            cpu_waited += since.elapsed();
        }
        let cpu_wait = (!cpu_waited.is_zero()).then(|| CpuWaited {
            secs: cpu_waited.as_secs() + u64::from(cpu_waited.subsec_nanos() > 0),
            capped: cpu_capped,
        });
        // With the rule off no look read the CPU: one reading now, for the slot line.
        if gauge.is_none() {
            cpu_free = CpuGauge::new().read();
        }
        let mut held = Held {
            slot,
            path,
            file: Some(file),
            fd,
            cpu_seen: cpu_free.map(|f| (f, limits.min_cpu_free_pct)),
            cpu_wait,
            // REQ-1: the seconds in the queue and how the caller got the slot — a wait of
            // zero is an acquisition at once, a wait past it a queued start.
            slot_wait: Some(began.elapsed().as_secs()),
            kind: if waited { "queued" } else { "acquired" },
            project,
            short: limits.machine_max == 0,
        };
        held.write_record(name, command);
        Ok(held)
    }

    /// Waits for a slot ([`hold`], waiting lines on stdout), runs `command` holding it, returns
    /// its exit code or the refusal of [`hold`]. The line that names the slot taken and the exit
    /// line go to stderr, so stdout carries nothing of the wrapper once COMMAND runs.
    /// `time_limit` bounds the run: `None` is [`DEFAULT_TIME_LIMIT`], an explicit zero
    /// switches the limit off, and a run that passes it is ended with its process group and
    /// answered [`TIMED_OUT`].
    pub fn acquire(
        folder: &Path,
        max: usize,
        name: &str,
        command: &[String],
        limits: Limits,
        time_limit: Option<Duration>,
    ) -> u8 {
        if max < 1 || command.is_empty() {
            eprintln!("heavy-slot: acquire needs --max >= 1 and a command after --");
            return USAGE;
        }
        let held = match hold(folder, max, name, command, limits, &mut std::io::stdout()) {
            Ok(h) => h,
            Err(code) => return code,
        };
        eprintln!("{}", held.taken_line(name));
        // SPEC-20261128-resource-defaults REQ-16: the settings line follows the taken line on
        // the same channel (stderr — stdout stays COMMAND's own), taken or inherited alike, and
        // names what `run_holding` below applies.
        let cwd = std::env::current_dir().unwrap_or_else(|_| folder.to_path_buf());
        eprintln!(
            "{}",
            super::settings_line(
                folder,
                held.is_short(),
                max,
                &limits,
                super::project_main(&cwd).as_deref(),
            )
        );
        run_holding(held, name, command, &cwd, folder, max, time_limit)
    }

    /// COMMAND's own code as the wrapper returns it: the exit code, 128 + the signal it
    /// ended on, else 1.
    fn command_code(s: &std::process::ExitStatus) -> u8 {
        s.code()
            .map(|c| c as u8)
            .or_else(|| s.signal().map(|n| (128 + n) as u8))
            .unwrap_or(1)
    }

    /// The run passed its time limit: TERM to its whole group, a [`GROUP_TERM_GRACE`] wait
    /// for the leader to end, then KILL to the group while the leader is still unreaped —
    /// the unreaped zombie owns the group, so a recycled one is never hit (the guard of
    /// `headless_run::poll_unreaped`) — and the final reaping wait. The leader led the
    /// group (it was started with `process_group(0)`), so its pid is the pgid. The answer
    /// is [`super::TIMED_OUT`], `timeout(1)`'s code, whatever ended the leader.
    fn end_at_deadline(child: &mut std::process::Child, pgid: libc::pid_t) -> u8 {
        let group = |sig: libc::c_int| {
            if pgid > 1 {
                // SAFETY: kill(2) with a negative pid signals the process group; failure
                // (the group is already gone) is fine at the deadline.
                unsafe { libc::kill(-pgid, sig) };
            }
        };
        group(libc::SIGTERM);
        let until = Instant::now() + GROUP_TERM_GRACE;
        let mut gone = false;
        while !gone && Instant::now() < until {
            gone = matches!(child.try_wait(), Ok(Some(_)));
            if !gone {
                std::thread::sleep(POLL);
            }
        }
        if !gone {
            group(libc::SIGKILL);
        }
        let _ = child.wait();
        super::TIMED_OUT
    }

    fn run_holding(
        mut held: Held,
        name: &str,
        command: &[String],
        cwd: &Path,
        folder: &Path,
        max: usize,
        time_limit: Option<Duration>,
    ) -> u8 {
        // Forwarded signals are blocked before the command starts, so none lands in a gap
        // where the wrapper dies and leaves the command running; a waiter thread receives them
        // with sigwait and passes them on. The command unblocks them before it execs.
        // SAFETY: signal-set calls on a stack-local set.
        let set = unsafe {
            let mut s: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut s);
            for sig in FORWARDED {
                libc::sigaddset(&mut s, sig);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &s, std::ptr::null_mut());
            s
        };
        // The command inherits the locked file ([`hold`] cleared its close-on-exec flag) and
        // learns where it is, so a nested caller in the same folder reuses the slot (REQ-5).
        let mut cmd = std::process::Command::new(&command[0]);
        cmd.args(&command[1..]);
        // A slot found through the process tree has no descriptor to hand down (`fd` is -1): the
        // variable stays as it is, and a nested caller finds the slot through the tree again.
        if held.has_descriptor() {
            cmd.env(super::SLOT_FD_ENV, held.env_value());
        }
        // A value the caller (or an outer holder) already set stays; otherwise every command
        // under a slot gets the cap, so the slots do not each spawn one rustc per CPU.
        // An empty value is no value: cargo cannot read it, so it gets the cap too.
        if std::env::var_os("CARGO_BUILD_JOBS").is_none_or(|v| v.is_empty()) {
            cmd.env("CARGO_BUILD_JOBS", super::build_jobs_cap(max).to_string());
        }
        // The test threads saved in `resources.json` beside `limits.json` go to the command the
        // same way, and only when the caller set neither test thread variable: a caller's value
        // always wins, so nothing is added next to it. A file that cannot be used changes
        // nothing and is named once on stderr; a missing file is silent. This reads the file
        // itself and never goes through `parallelism`.
        {
            use crate::resource_defaults::{self as saved, SavedThreads};
            match saved::saved_test_threads(&super::resources_folder(folder, held.is_short())) {
                SavedThreads::Saved(n) if !saved::test_thread_var_set(|k| std::env::var_os(k)) => {
                    for var in saved::TEST_THREAD_VARS {
                        cmd.env(var, n.to_string());
                    }
                }
                SavedThreads::Unusable(why) => eprintln!("{}", saved::not_used_line(&why)),
                SavedThreads::Saved(_) | SavedThreads::Absent => {}
            }
        }
        // SPEC-20261205-heavy-slot-guards REQ-7: the test and check builds a slot runs get the
        // build cache automatically (the 2026-11-22 user decision). A release build is not
        // that build — the `--release` and `-r` flags and a release or dist profile all name
        // one (D-6) — a wrapper the caller set is kept as it is, and a machine whose PATH has
        // no sccache runs exactly as before, quietly.
        let wants_cache = command[0] == "cargo"
            && !super::is_release_build(command)
            && std::env::var_os("RUSTC_WRAPPER").is_none_or(|v| v.is_empty());
        if let Some(found) = wants_cache.then(super::sccache_on_path).flatten() {
            cmd.env("RUSTC_WRAPPER", found);
        }
        // The command leads a process group of its own, so the descendants it starts inherit
        // the group: a forwarded signal and the time limit reach them too (the group kill of
        // `headless_run`; `edit_diagnostics` runs its checker the same way). A normal end
        // touches nothing outside the run; the slot record below names the group.
        cmd.process_group(0);
        let unblock = set;
        // SAFETY: pthread_sigmask is async-signal-safe; nothing else runs between fork and exec.
        unsafe {
            cmd.pre_exec(move || {
                libc::pthread_sigmask(libc::SIG_UNBLOCK, &unblock, std::ptr::null_mut());
                Ok(())
            });
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("heavy-slot: {name} could not start {} ({e})", command[0]);
                return 127;
            }
        };
        let pid = child.id() as libc::pid_t;
        // The record names the group the command leads, for `status` and for the take-back
        // of this slot by the next caller when this holder dies (an inherited slot keeps
        // its owner's record, and the group below is this run's own).
        held.patch_record_pgid(i64::from(pid));
        std::thread::spawn(move || loop {
            let mut sig: libc::c_int = 0;
            // SAFETY: sigwait on the set blocked above; the kill goes to the child's whole
            // group (its pid is the pgid), so the descendants it started get it too.
            if unsafe { libc::sigwait(&set, &mut sig) } == 0 && pid > 1 {
                unsafe { libc::kill(-pid, sig) };
            }
        });
        // `None` is the default limit; an explicit 0 waits unbounded, as before the flag.
        // A run from the `--short` folder ends at its cap whatever was asked (card C-841).
        let limit = super::run_limit(
            time_limit,
            held.is_short()
                .then(|| Duration::from_secs(super::short_limit_secs())),
        );
        let deadline = (!limit.is_zero()).then(|| Instant::now() + limit);
        let mut timed_out = false;
        let code = loop {
            match child.try_wait() {
                Ok(Some(s)) => break command_code(&s),
                Ok(None) => {
                    if deadline.is_some_and(|d| Instant::now() >= d) {
                        timed_out = true;
                        break end_at_deadline(&mut child, pid);
                    }
                    std::thread::sleep(POLL);
                }
                Err(_) => break 1,
            }
        };
        let cpu_waited = held.cpu_waited_secs();
        drop(held);
        // Every started command ends with one exit line, 0 included, so a shell waiting for
        // that line ends on success too (SPEC-20261122-heavy-slot-exit-line). A caller that
        // waited for CPU headroom ends it with the seconds it waited; a run ended at its
        // time limit names the limit.
        let waited = cpu_waited
            .map(|s| format!("; waited {s}s for CPU headroom"))
            .unwrap_or_default();
        let reason = if timed_out {
            format!(" (time limit {}s)", limit.as_secs())
        } else {
            String::new()
        };
        eprintln!(
            "heavy-slot: {name} exited {code}{reason}; {}{waited}",
            machine_line(cwd)
        );
        code
    }

    /// Whether the process a slot record names is alive (#3033): `Some(true)` or `Some(false)`
    /// from `kill(pid, 0)`, `None` when the record has no usable pid — missing, not an integer,
    /// 0 or negative (those would signal a process group), or above `i32::MAX`. A live pid is
    /// not proof that it holds the lock: the lock belongs to the open file, and the pid may
    /// have been reused by an unrelated process.
    pub(super) fn alive_of(record: &Value) -> Option<bool> {
        let pid = record.get("pid")?.as_i64()?;
        if !(1..=i64::from(i32::MAX)).contains(&pid) {
            return None;
        }
        crate::home_state::pid_alive(pid)
    }

    /// One `held` entry: the record as read (any JSON object, `{}` when the file holds anything
    /// else) plus `alive`, true/false/null as [`alive_of`] says. When the recorded pid is dead
    /// (`alive` false) the slot is held by someone else, so the entry also lists the processes
    /// that have the slot file open (`holders`, with `holders_source` `proc` or `lsof`), or
    /// `holders` null with `holders_source` `unavailable` when neither source could be read —
    /// "unavailable" is not "nobody".
    fn held_entry(bytes: Option<Vec<u8>>, slot: &Path) -> Value {
        held_entry_with(bytes, slot, super::holders::find)
    }

    /// [`held_entry`] with the holder lookup passed in, so a test can reach the branch where
    /// neither `/proc` nor `lsof` can be read (`find` answers `None`).
    pub(super) fn held_entry_with<F>(bytes: Option<Vec<u8>>, slot: &Path, find: F) -> Value
    where
        F: FnOnce(&Path) -> Option<(Vec<super::holders::Holder>, &'static str)>,
    {
        let mut rec = bytes
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        // REQ-1 (SPEC-20261205-heavy-slot-guards): the seconds the holder has held the slot,
        // so a reader sees a stalled candidate before it parks for hours.
        if let Some(started) = rec["started_unix"].as_u64() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            rec["held_secs"] = json!(now.saturating_sub(started));
        }
        // Card C-841 (C-803 criterion 3): a hold past [`STALLED_AFTER_SECS`] is a stalled
        // candidate; `false` while the hold time is unknown.
        rec["stalled"] = json!(rec["held_secs"]
            .as_u64()
            .is_some_and(|s| s >= super::STALLED_AFTER_SECS));
        // SPEC-20261206-slot-share REQ-8: the project key the holder recorded, a text, or null for
        // a record without one (an older build, a caller outside a git repository) or one whose
        // `project` is not a non-empty text.
        let project = rec
            .get("project")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        rec["project"] = json!(project);
        // SPEC-20261218-batch-slot-idle-release REQ-4, REQ-5: the phase the holder recorded, a
        // text, or null for a record without one (an earlier build), which is read as before.
        let phase = rec
            .get("phase")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        rec["phase"] = json!(phase);
        let alive = alive_of(&rec);
        rec["alive"] = json!(alive);
        if alive == Some(false) {
            let open_by = match find(slot) {
                Some((found, source)) => {
                    rec["holders"] = json!(found
                        .iter()
                        .map(|h| json!({"pid": h.pid, "comm": h.comm}))
                        .collect::<Vec<_>>());
                    rec["holders_source"] = json!(source);
                    if found.is_empty() {
                        "no process found with the file open".to_string()
                    } else {
                        found
                            .iter()
                            .map(|h| format!("{} {}", h.pid, h.comm))
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                }
                None => {
                    rec["holders"] = Value::Null;
                    rec["holders_source"] = json!("unavailable");
                    "holders unavailable".to_string()
                }
            };
            // One line a person reads: the slot, the recorded pid that is gone, and who has the
            // slot file open now (pid and name only, never argv).
            let number = slot
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix("slot-"))
                .unwrap_or("?");
            let pid = rec.get("pid").and_then(Value::as_i64).unwrap_or(0);
            rec["warning"] = json!(format!(
                "slot {number} is held by a process other than its recorded holder (pid {pid} is not running); open by: {open_by}"
            ));
        }
        rec
    }

    /// The line a caller that has queued `waited` seconds prints about the slot among `held`
    /// (slot numbers) that has been held the longest ([`super::long_wait_line`]); `None` when no
    /// held slot has a readable record with a hold time.
    fn longest_holder_line(folder: &Path, held: &[usize], waited: u64) -> Option<String> {
        let entry = held
            .iter()
            .map(|i| {
                let path = folder.join(format!("slot-{i}"));
                held_entry(fs::read(&path).ok(), &path)
            })
            .filter(|e| e["held_secs"].is_u64())
            .max_by_key(|e| e["held_secs"].as_u64())?;
        super::long_wait_line(waited, &entry)
    }

    /// What the waiting file `name` says about the card behind its waiter, read through the
    /// folder's descriptor without following a link; `None` when the file cannot be opened as a
    /// plain file or holds no readable note (the waiter may still be writing it).
    fn rank_note_in(waiting: &WaitDir, name: &str) -> Option<super::RankNote> {
        let mut f = open_plain_in(waiting, name, false, false).ok()?;
        let mut bytes = Vec::new();
        let _ = f.read_to_end(&mut bytes);
        super::parse_rank_note(&bytes)
    }

    /// The live waiters of `folder`, oldest first: `{pid, wait_secs, max, priority, card, reason,
    /// aged}` each, `wait_secs` from the arrival stamp of the waiting file and `max` the end of
    /// the slot range its caller may take (`null` for a name without one). `priority` is the class
    /// of the name (`landing`, `p0` to `p2`; `null` for an unranked waiter), `card` the card its
    /// note names (`null` without one), `size_band` the size band (0 to 9) in the units digit of
    /// the class of a ranked name (`null` for the landing and an unranked waiter), `reason` the
    /// place of the waiter in a sentence and `aged` whether it took the p0 place after the age
    /// cap. With `ctx` each entry also has `reason_kind` and `wait_reason`, what the run waits for
    /// ([`wait_reasons`], card C-790); both are `null` without `ctx` or when the folder cannot be
    /// read for them. A waiting file nobody holds locked
    /// is a dead waiter and is not listed; the folder is read through its descriptor, a link in
    /// its place lists none. Reads only (card C-841, C-803 criterion 6).
    pub(super) fn waiting_entries(folder: &Path, ctx: Option<&ReasonCtx>) -> Vec<Value> {
        let Ok(waiting) = WaitDir::open(&folder.join("waiting"), false) else {
            return Vec::new();
        };
        let now_ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let mut names = waiting.names();
        names.sort();
        names.retain(|n| {
            super::waiter_pid(n).is_some() && matches!(is_held_in(&waiting, n), Ok(true))
        });
        let reasons = ctx.and_then(|c| wait_reasons(folder, &waiting, &names, c));
        names
            .into_iter()
            .filter_map(|n| {
                let pid = super::waiter_pid(&n)?;
                if !matches!(is_held_in(&waiting, &n), Ok(true)) {
                    return None;
                }
                let note = rank_note_in(&waiting, &n);
                let (priority, reason, aged) = super::waiter_view(&n, note.as_ref());
                // What the run waits for (card C-790), next to its place in the queue (`reason`).
                let (wait_kind, wait_reason) = reasons
                    .as_ref()
                    .and_then(|r| r.get(n.as_str()))
                    .map_or((Value::Null, Value::Null), |(k, l)| (json!(k), json!(l)));
                Some(json!({
                    "pid": pid,
                    "wait_secs": super::waiter_wait_secs(&n, now_ns),
                    "max": waiter_max(&n),
                    "priority": priority,
                    "size_band": super::waiter_band(&n),
                    "card": note.and_then(|r| r.card),
                    "reason": reason,
                    "aged": aged,
                    "reason_kind": wait_kind,
                    "wait_reason": wait_reason,
                }))
            })
            .collect()
    }

    /// What `heavy-slot-status` needs to tell a waiter what it waits for (card C-790): the
    /// machine's slot count, the project cap, the 1-minute load reading with its limit and
    /// percentage, and the CPU reading with its floor. The load rule reads the 1-minute average
    /// only; the 5- and 15-minute ones are never looked at.
    pub(super) struct ReasonCtx {
        pub(super) machine_max: usize,
        pub(super) cap: usize,
        pub(super) cores: u64,
        /// `(load now, limit, percent)` while the load is over its limit.
        pub(super) load_over: Option<(f64, f64, u64)>,
        /// `(free percent, floor percent)` while the CPU is below its floor.
        pub(super) cpu_low: Option<(u64, u64)>,
    }

    /// For every live waiter in `names` (oldest first) the reason it is still queued, as `(kind,
    /// one line)`: `ready` (a slot is its to take at the next look), `cpu` or `load` (the machine
    /// holds it back although a slot is its to take), `project_cap` (its project already holds
    /// the cap), `queue` (the free slots go to earlier waiters first), `own_max` (every slot of
    /// its own `--max` is held while the machine has others) or `slots_held` (every slot it may
    /// use is held). It reads the slots, the waiting notes and the slot records the way the
    /// waiting run decides ([`share_out`] over the same free slots, notes and project counts),
    /// and writes nothing; `None` when the folder cannot be read, which leaves the reasons null.
    fn wait_reasons(
        folder: &Path,
        waiting: &WaitDir,
        names: &[String],
        ctx: &ReasonCtx,
    ) -> Option<HashMap<String, (&'static str, String)>> {
        if ctx.machine_max == 0 || names.is_empty() {
            return None;
        }
        let widest = names
            .iter()
            .filter_map(|n| waiter_max(n))
            .max()
            .unwrap_or(0)
            .max(ctx.machine_max);
        let free = free_slots(folder, widest).ok()?;
        let counts = held_project_counts(folder, widest, &free);
        let notes: HashMap<String, super::QueueNote> = names
            .iter()
            .map(|n| {
                let mut bytes = Vec::new();
                if let Ok(mut f) = open_plain_in(waiting, n, false, false) {
                    let _ = f.read_to_end(&mut bytes);
                }
                (n.clone(), super::parse_queue_note(&bytes))
            })
            .collect();
        let machine = ctx.machine_max;
        let mut out = HashMap::new();
        for (ahead, name) in names.iter().enumerate() {
            let landing = notes.get(name).is_some_and(|n| n.landing);
            let lane_end = if !landing && machine >= 2 {
                machine - 1
            } else {
                machine
            };
            let end = waiter_max(name).unwrap_or(lane_end);
            let share = share_out(free.clone(), names, &notes, name, &counts, ctx.cap);
            let usable: Vec<usize> = share.left.iter().copied().filter(|i| *i < end).collect();
            let answer = if !usable.is_empty() {
                if share.blocked {
                    (
                        "project_cap",
                        format!(
                            "its project already holds {} slot(s), the most one project may hold (half of the machine's {machine})",
                            ctx.cap
                        ),
                    )
                } else if let Some((f, floor)) = ctx.cpu_low {
                    (
                        "cpu",
                        format!(
                            "cpu free {f}% is below {floor}% ({} cores); a slot is free for it",
                            ctx.cores
                        ),
                    )
                } else if let Some((l, limit, pct)) = ctx.load_over {
                    (
                        "load",
                        format!(
                            "the 1-minute load {l:.2} is above {limit:.2} ({pct}% of {} cores); a slot is free for it and no new run starts until the load falls",
                            ctx.cores
                        ),
                    )
                } else {
                    (
                        "ready",
                        "a slot is free for it and it starts at its next look".to_string(),
                    )
                }
            } else if free.iter().any(|i| *i < end) {
                (
                    "queue",
                    format!("{ahead} earlier waiter(s) take the free slot(s) first, oldest first"),
                )
            } else if end < lane_end && free.iter().any(|i| *i >= end && *i < lane_end) {
                (
                    "own_max",
                    format!(
                        "its own --max {end} is full: all {end} slot(s) it may use are held while the machine has {machine}"
                    ),
                )
            } else if lane_end < machine && free.contains(&lane_end) {
                (
                    "slots_held",
                    format!(
                        "all {lane_end} slot(s) a lane may use are held; the top slot is kept for the landing"
                    ),
                )
            } else {
                (
                    "slots_held",
                    format!("all {machine} slot(s) of the machine are held"),
                )
            };
            out.insert(name.clone(), answer);
        }
        Some(out)
    }

    /// The slots held now (their records, each with `alive`) and slot paths that are not plain
    /// files, with the CPU readings of the CPU rule (`cpu_free_pct`, `null` when the machine
    /// gives none, `cpu_cores`, `min_cpu_free_pct`) and `heavy_runs`, the number of held slots.
    /// It also gives the machine's slot count (`machine_max`), the slot kept for the landing
    /// (`reserved_slot`, `null` below two slots), the most runs one project may have
    /// (`project_cap`, half of `machine_max` rounded up), and per held slot the `project` key its
    /// holder recorded (`null` when none) — SPEC-20261206-slot-share REQ-13.
    /// Reads only; the CPU free percentage is taken over two readings 100 ms apart, once.
    pub fn status(folder: &Path) -> Result<Value> {
        let free = CpuGauge::new().read();
        status_with(folder, free, cpu_cores())
    }

    fn status_with(folder: &Path, cpu_free: Option<u64>, cores: u64) -> Result<Value> {
        let (mut held, mut refused) = (Vec::new(), Vec::new());
        let mut names: Vec<String> = match fs::read_dir(folder) {
            Err(_) => vec![],
            Ok(r) => r
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("slot-"))
                .collect(),
        };
        names.sort();
        for n in names {
            let p = folder.join(&n);
            match is_held(&p) {
                Ok(true) => held.push(held_entry(fs::read(&p).ok(), &p)),
                Ok(false) => {}
                Err(Open::NotPlain(_) | Open::NotFolder(_)) => refused.push(n),
                Err(Open::Io(e)) => return Err(e),
            }
        }
        // The dead waiting files, counted through the folder's own descriptor; a `waiting` that
        // is a link or a file, or missing, counts zero and nothing behind a link is read.
        let stale_waiting = WaitDir::open(&folder.join("waiting"), false)
            .map_or(0, |w| stale_waiters(&w, "").len());
        // The cap a command under a slot gets, from the slot count of `limits.json` (or the
        // default); `null` when that file cannot be used, since acquire refuses then too.
        // The same slot count is the machine's total (`machine_max`), the slot kept for the landing
        // (`reserved_slot`, `null` below two slots) and the most one project may run
        // (`project_cap`), SPEC-20261206-slot-share REQ-13; all three are `null` when the limits
        // file cannot be used, like the cap.
        let limits_read = super::read_limits_file(folder);
        // The automatic slot count and the load rule (card C-854): whether `"max": "auto"` is on
        // and why the count is what it is, the threshold in percent, the 1-minute load average,
        // the load limit, and the number of runs allowed now (`machine_max`, or the runs that
        // hold a slot while the load is over the limit: nobody new starts until it falls).
        // All `null` (`slots_auto` false) when the limits file cannot be used.
        let load1 = load_1m();
        let (slots_auto, slots_reason, max_load_pct, load_limit_now, allowed_now, allowed_reason) =
            match &limits_read {
                Ok(file) => {
                    let auto = file.as_ref().is_some_and(|f| f.auto);
                    let slots = file.as_ref().map_or(super::DEFAULT_MAX, |f| f.slots());
                    let pct = file
                        .as_ref()
                        .map_or(DEFAULT_LIMITS.max_load_pct, |f| f.load_pct());
                    let reason = if auto {
                        let (c, m) = super::machine_size();
                        match m {
                            Some(g) => format!(
                                "auto: min({c} cores / {}, {g} GB / {}) = {slots} (1 to {})",
                                super::AUTO_CORES_PER_RUN,
                                super::AUTO_GB_PER_RUN,
                                super::AUTO_MAX_SLOTS
                            ),
                            None => format!(
                                "auto: {c} cores / {} = {slots}; memory unknown (1 to {})",
                                super::AUTO_CORES_PER_RUN,
                                super::AUTO_MAX_SLOTS
                            ),
                        }
                    } else if file.as_ref().is_some_and(|f| f.max.is_some()) {
                        format!("fixed: max {slots} in limits.json")
                    } else {
                        format!("default: {slots}")
                    };
                    let limit = load_limit(cores, pct);
                    let over = load_is_over(load1, limit);
                    let (allowed, why) = if over {
                        (
                            held.len(),
                            format!(
                                "load {:.2} is above {:.2} ({pct}% of {cores} cores): no new run starts until it falls",
                                load1.unwrap_or(0.0),
                                limit.unwrap_or(0.0)
                            ),
                        )
                    } else {
                        (slots, "the slot count".to_string())
                    };
                    (
                        json!(auto),
                        json!(reason),
                        json!(pct),
                        json!(limit),
                        json!(allowed),
                        json!(why),
                    )
                }
                Err(_) => (
                    json!(false),
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Null,
                ),
            };
        // The callers in the queue now, how long each has waited and what each waits for (card
        // C-841, C-803 criterion 6, card C-790); a waiting folder that is not a real folder lists
        // none, and a limits file that cannot be used leaves the reasons `null`.
        let reason_ctx = limits_read.as_ref().ok().map(|file| {
            let slots = file.as_ref().map_or(super::DEFAULT_MAX, |f| f.slots());
            let pct = file
                .as_ref()
                .map_or(DEFAULT_LIMITS.max_load_pct, |f| f.load_pct());
            let floor = file
                .as_ref()
                .and_then(|f| f.min_cpu_free_pct)
                .unwrap_or(DEFAULT_LIMITS.min_cpu_free_pct);
            let limit = load_limit(cores, pct);
            ReasonCtx {
                machine_max: slots,
                cap: super::project_cap(slots),
                cores,
                load_over: match (load1, limit) {
                    (Some(l), Some(m)) if load_is_over(load1, limit) => Some((l, m, pct)),
                    _ => None,
                },
                cpu_low: cpu_free.filter(|f| *f < floor).map(|f| (f, floor)),
            }
        });
        let waiting_now = waiting_entries(folder, reason_ctx.as_ref());
        let (build_jobs_cap, min_cpu_free_pct, machine_max, reserved_slot, project_cap) =
            match limits_read {
                Ok(file) => {
                    let slots = file.as_ref().map_or(super::DEFAULT_MAX, |f| f.slots());
                    let min_cpu = file
                        .and_then(|f| f.min_cpu_free_pct)
                        .unwrap_or(DEFAULT_LIMITS.min_cpu_free_pct);
                    (
                        json!({
                            "slots": slots,
                            "cpus": logical_cpus(),
                            "jobs": super::build_jobs_cap(slots),
                        }),
                        json!(min_cpu),
                        json!(slots),
                        json!(super::reserved_slot(slots)),
                        json!(super::project_cap(slots)),
                    )
                }
                Err(_) => (
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Null,
                ),
            };
        // The warning line of every held slot that has one, so a reader finds them in one place.
        let warnings: Vec<Value> = held
            .iter()
            .filter_map(|h| h.get("warning").cloned())
            .collect();
        let mut answer = json!({
            "folder": folder.display().to_string(),
            "heavy_runs": held.len(),
            "held": held,
            "warnings": warnings,
            "refused": refused,
            "build_jobs_cap": build_jobs_cap,
            "cpu_free_pct": cpu_free,
            "cpu_cores": cores,
            "min_cpu_free_pct": min_cpu_free_pct,
            "slots_auto": slots_auto,
            "slots_reason": slots_reason,
            "max_load_pct": max_load_pct,
            "load_1m": load1,
            "load_limit": load_limit_now,
            "allowed_now": allowed_now,
            "allowed_reason": allowed_reason,
            "machine_max": machine_max,
            "reserved_slot": reserved_slot,
            "project_cap": project_cap,
            "stale_waiting": stale_waiting,
            "waiting": waiting_now,
            "machine": machine_line(folder),
            "writes": false,
        });
        // The default folder also shows what an older build still holds in the earlier one
        // (read only); an earlier folder that cannot be read answers `null`.
        if let Some(earlier) = super::earlier_dir(folder) {
            if fs::symlink_metadata(&earlier).is_ok_and(|m| m.is_dir()) {
                answer["earlier_folder"] =
                    status_with(&earlier, cpu_free, cores).unwrap_or(Value::Null);
            }
        }
        Ok(answer)
    }
}

// The same two readings on a Unix system, for `resource_defaults`.
#[cfg(unix)]
pub(crate) use sys::{free_bytes, total_memory_gb};

/// #3033 D2: which processes have a slot file open. This answers "who has this file open",
/// not "who owns the lock": a `flock` belongs to an open file description, and no portable
/// read says which of the processes sharing one it is. A slot whose recorded pid is dead is
/// held through a descendant that inherited the file; the open files show it.
#[cfg(unix)]
mod holders {
    use std::fs;
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// `lsof` that has not answered by now is given up on (the answer is then "unavailable").
    const LSOF_TIMEOUT: Duration = Duration::from_secs(5);
    /// Longest process name kept; names are cut and control characters replaced.
    const MAX_COMM: usize = 64;

    /// A process that has the slot file open. No argv: it can carry secrets.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Holder {
        pub pid: i64,
        pub comm: String,
    }

    fn clean_comm(s: &str) -> String {
        s.trim_end_matches(['\n', '\r'])
            .chars()
            .map(|c| if c.is_control() { '?' } else { c })
            .take(MAX_COMM)
            .collect()
    }

    /// The processes of `lsof -F pc` output: a `p<pid>` line starts a process, its `c<name>` line
    /// names it. A process with an unreadable pid is dropped with its fields; a process listed
    /// twice counts once.
    pub fn parse_lsof(out: &str) -> Vec<Holder> {
        let mut found: Vec<Holder> = Vec::new();
        let mut current: Option<usize> = None;
        for line in out.lines() {
            if let Some(p) = line.strip_prefix('p') {
                current = match p.parse::<i64>() {
                    Ok(pid) if pid > 0 && p.bytes().all(|b| b.is_ascii_digit()) => {
                        match found.iter().position(|h| h.pid == pid) {
                            Some(i) => Some(i),
                            None => {
                                found.push(Holder {
                                    pid,
                                    comm: String::new(),
                                });
                                Some(found.len() - 1)
                            }
                        }
                    }
                    _ => None,
                };
            } else if let Some(c) = line.strip_prefix('c') {
                if let Some(i) = current {
                    if found[i].comm.is_empty() {
                        found[i].comm = clean_comm(c);
                    }
                }
            }
        }
        found
    }

    /// The processes under `proc_root` (a `/proc`) with an open file that is the same file as
    /// `slot` — the same device and inode, so a hard link or another path to it counts and a
    /// path string is never compared. `None` when `slot` cannot be read. A process whose `fd`
    /// folder this user cannot read is not seen.
    pub fn scan_proc(proc_root: &Path, slot: &Path) -> Option<Vec<Holder>> {
        let m = fs::metadata(slot).ok()?;
        let want = (m.dev(), m.ino());
        let mut out = Vec::new();
        for e in fs::read_dir(proc_root).ok()?.flatten() {
            let name = e.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Ok(pid) = name.parse::<i64>() else {
                continue;
            };
            let Ok(fds) = fs::read_dir(e.path().join("fd")) else {
                continue;
            };
            let hit = fds
                .flatten()
                .any(|fd| fs::metadata(fd.path()).is_ok_and(|m| (m.dev(), m.ino()) == want));
            if hit {
                let comm = fs::read_to_string(e.path().join("comm")).unwrap_or_default();
                out.push(Holder {
                    pid,
                    comm: clean_comm(&comm),
                });
            }
        }
        out.sort_by_key(|h| h.pid);
        Some(out)
    }

    /// `lsof -w -F pc -- <slot>`: exit 0 or 1 is an answer (1 with no output means no process has
    /// the file open); another code, a failure to start or no answer within `timeout` is `None`.
    /// `lsof` is the program and its leading arguments (`["lsof"]`; a test passes `["sh",
    /// "<script>"]` so no freshly written file is executed).
    pub fn run_lsof(lsof: &[&str], slot: &Path, timeout: Duration) -> Option<Vec<Holder>> {
        let (program, lead) = lsof.split_first()?;
        let mut child = Command::new(program)
            .args(lead)
            .args(["-w", "-F", "pc", "--"])
            .arg(slot)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) if start.elapsed() < timeout => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        };
        if !matches!(status.code(), Some(0 | 1)) {
            return None;
        }
        let mut text = String::new();
        child.stdout.take()?.read_to_string(&mut text).ok()?;
        Some(parse_lsof(&text))
    }

    /// The holders of `slot` and where they were read: `/proc` when `proc_root` has one
    /// (`proc`), else `lsof` (`lsof`). The calling process is not listed. `None` when neither
    /// source can be read.
    pub fn find_with(
        proc_root: &Path,
        lsof: &[&str],
        slot: &Path,
        timeout: Duration,
    ) -> Option<(Vec<Holder>, &'static str)> {
        let me = i64::from(std::process::id());
        let (mut found, source) = if proc_root.join("self/fd").exists() {
            (scan_proc(proc_root, slot)?, "proc")
        } else {
            (run_lsof(lsof, slot, timeout)?, "lsof")
        };
        found.retain(|h| h.pid != me);
        Some((found, source))
    }

    pub fn find(slot: &Path) -> Option<(Vec<Holder>, &'static str)> {
        find_with(Path::new("/proc"), &["lsof"], slot, LSOF_TIMEOUT)
    }
}

#[cfg(all(test, unix))]
mod holders_tests {
    use super::holders::{find_with, parse_lsof, run_lsof, scan_proc, Holder};
    use std::fs;
    use std::path::Path;
    use std::time::Duration;

    fn h(pid: i64, comm: &str) -> Holder {
        Holder {
            pid,
            comm: comm.into(),
        }
    }

    #[test]
    fn lsof_output_is_parsed() {
        let out = "p123\ncsleep\np456\ncsh\n";
        assert_eq!(parse_lsof(out), vec![h(123, "sleep"), h(456, "sh")]);
        // A process with no name line, a name line before any process, and the same pid twice.
        assert_eq!(
            parse_lsof("cstray\np7\np8\ncx\np7\ncy\n"),
            vec![h(7, "y"), h(8, "x")]
        );
        // An unreadable pid drops that process and its name, not the next one.
        assert_eq!(
            parse_lsof("pabc\ncbad\np-3\ncbad\np0\ncbad\np+5\ncbad\np9\ncok\n"),
            vec![h(9, "ok")]
        );
        assert!(parse_lsof("").is_empty());
        assert!(parse_lsof("f3\nn/some/file\n").is_empty());
        // A name is cut to 64 characters and control characters are replaced.
        let long = format!("p1\nc{}\n", "x".repeat(200));
        assert_eq!(parse_lsof(&long)[0].comm.len(), 64);
        assert_eq!(parse_lsof("p1\ncab\u{1b}[31mc\n")[0].comm, "ab?[31mc");
    }

    /// A fake `/proc`: the processes that have the slot file open are found by device and inode —
    /// also through a hard link under another name — and nothing else is.
    #[test]
    fn holders_from_proc_match_by_inode() {
        let d = tempfile::tempdir().unwrap();
        let slot = d.path().join("slot-0");
        fs::write(&slot, "{}").unwrap();
        let alias = d.path().join("alias");
        fs::hard_link(&slot, &alias).unwrap();
        let other = d.path().join("other");
        fs::write(&other, "x").unwrap();
        let proc = d.path().join("proc");
        let mk = |pid: &str, fds: &[(&str, &Path)], comm: Option<&str>| {
            let fd = proc.join(pid).join("fd");
            fs::create_dir_all(&fd).unwrap();
            for (n, target) in fds {
                std::os::unix::fs::symlink(target, fd.join(n)).unwrap();
            }
            if let Some(c) = comm {
                fs::write(proc.join(pid).join("comm"), c).unwrap();
            }
        };
        mk("self", &[("0", &slot)], Some("me\n")); // not a number: skipped
        mk("100", &[("3", &alias)], Some("sleep\n")); // by hard link
        mk("200", &[("0", &other)], Some("noise\n")); // another file
        mk("300", &[], Some("nofd\n")); // no open file
        mk("400", &[("5", &slot), ("6", &slot)], None); // twice open, no name
        mk("12x", &[("3", &slot)], Some("bad\n")); // not a number: skipped
        fs::create_dir_all(proc.join("500")).unwrap(); // no fd folder
        let got = scan_proc(&proc, &slot).unwrap();
        assert_eq!(got, vec![h(100, "sleep"), h(400, "")]);
        // A slot that cannot be read gives no answer.
        assert!(scan_proc(&proc, &d.path().join("missing")).is_none());
    }

    #[test]
    fn find_prefers_proc_and_leaves_out_the_caller() {
        let d = tempfile::tempdir().unwrap();
        let slot = d.path().join("slot-0");
        fs::write(&slot, "{}").unwrap();
        let proc = d.path().join("proc");
        let me = std::process::id().to_string();
        for pid in [me.as_str(), "77"] {
            let fd = proc.join(pid).join("fd");
            fs::create_dir_all(&fd).unwrap();
            std::os::unix::fs::symlink(&slot, fd.join("3")).unwrap();
        }
        fs::create_dir_all(proc.join("self/fd")).unwrap();
        let (found, source) =
            find_with(&proc, &["/nonexistent/lsof"], &slot, Duration::from_secs(1)).unwrap();
        assert_eq!(source, "proc");
        assert_eq!(found, vec![h(77, "")]);
    }

    /// A stub `lsof` script, run as `sh <script>` (a file just written is never executed, which
    /// would race with a fork in another test thread: ETXTBSY).
    fn stub(dir: &Path, body: &str) -> String {
        let p = dir.join("lsof.sh");
        fs::write(&p, format!("{body}\n")).unwrap();
        p.display().to_string()
    }

    /// `lsof` exit 0 and 1 are answers; any other exit, a missing program and a program that
    /// does not answer in time are "unavailable" (`None`), never an empty list.
    #[test]
    fn lsof_exit_codes_and_silence_are_told_apart() {
        let d = tempfile::tempdir().unwrap();
        let slot = d.path().join("slot-0");
        fs::write(&slot, "{}").unwrap();
        let t = Duration::from_millis(300);
        let run = |body: &str| {
            let script = stub(d.path(), body);
            run_lsof(&["sh", &script], &slot, t)
        };
        assert_eq!(run("printf 'p5\\ncfoo\\n'"), Some(vec![h(5, "foo")]));
        assert_eq!(run("exit 1"), Some(vec![]));
        assert_eq!(
            run("printf 'p6\\ncbar\\n'; exit 1"),
            Some(vec![h(6, "bar")])
        );
        assert_eq!(run("printf 'p5\\ncfoo\\n'; exit 2"), None);
        assert_eq!(run("exec sleep 30"), None);
        assert_eq!(run_lsof(&["/nonexistent/lsof"], &slot, t), None);
        assert_eq!(run_lsof(&[], &slot, t), None);
        // No /proc and no lsof: unavailable.
        let noproc = d.path().join("noproc");
        assert!(find_with(&noproc, &["/nonexistent/lsof"], &slot, t).is_none());
    }
}

/// #3033 D3: the three places that describe the slot say the same thing — a child or descendant
/// that outlives the command keeps the slot, status shows who, and no one edits a slot file.
/// (A fourth place, the Python tool's own text, went with the tool.)
#[cfg(test)]
mod docs_tests {
    #[test]
    fn the_three_descriptions_name_the_leftover_child_and_the_hands_off_rule() {
        let docs = [
            ("src/heavy_slot.rs", include_str!("heavy_slot.rs")),
            (
                // The slot rules moved from `workflows/run.md` into this reference with
                // SPEC-20261125-run-sync-procedure-receipt; RUN step 1 points to it.
                "skills/moai/references/internal/build-slots.md",
                include_str!("../skills/moai/references/internal/build-slots.md"),
            ),
            // The third text, `docs/rust-product-path.md`, went private with
            // SPEC-20261202-internal-docs-private (REQ-6): its assertions are retired, not
            // copied here. @cc:careful: do not re-add it — the AC-4 gate bans docs/ includes.
        ];
        for (name, text) in docs {
            assert!(text.contains("descendant"), "{name}: leftover descendant");
            assert!(
                text.contains("never edited or deleted by hand"),
                "{name}: hands off the slot file"
            );
            assert!(text.contains("`alive`"), "{name}: names alive");
            assert!(text.contains("`holders`"), "{name}: names holders");
        }
    }
}

#[cfg(all(test, unix))]
mod alive_tests {
    use super::holders::Holder;
    use super::sys::{alive_of, held_entry_with};
    use serde_json::{json, Value};
    use std::path::Path;

    /// A pid that was alive a moment ago and has been reaped.
    fn dead_pid() -> i64 {
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = i64::from(child.id());
        child.wait().unwrap();
        pid
    }

    fn entry_for(
        record: &Value,
        find: impl FnOnce(&Path) -> Option<(Vec<Holder>, &'static str)>,
    ) -> Value {
        held_entry_with(
            Some(record.to_string().into_bytes()),
            Path::new("slot-0"),
            find,
        )
    }

    /// #3033 D1: `alive` follows `kill(pid, 0)` for a pid in 1..=i32::MAX and is null for
    /// anything the record cannot name a process by.
    #[test]
    fn the_recorded_pid_decides_alive() {
        let me = i64::from(std::process::id());
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let reaped = i64::from(child.id());
        child.wait().unwrap();
        let cases: Vec<(Value, Option<bool>)> = vec![
            (json!({"pid": me}), Some(true)),
            (json!({"pid": reaped}), Some(false)),
            (json!({"pid": 1}), Some(true)),
            (json!({"pid": i32::MAX}), Some(false)),
            (json!({"pid": 2_147_483_648_i64}), None),
            (json!({"pid": u64::MAX}), None),
            (json!({"pid": 0}), None),
            (json!({"pid": -1}), None),
            (json!({"pid": i64::MIN}), None),
            (json!({"pid": "1"}), None),
            (json!({"pid": 1.5}), None),
            (json!({"pid": null}), None),
            (json!({"pid": [1]}), None),
            (json!({"name": "x"}), None),
            (json!({}), None),
            (json!([1]), None),
            (json!(7), None),
        ];
        for (record, want) in cases {
            assert_eq!(alive_of(&record), want, "{record}");
        }
    }

    /// #3033 B1: a slot whose recorded pid is dead is held through someone else. When neither
    /// `/proc` nor `lsof` can be read the entry says `holders` null and `holders_source`
    /// `unavailable` — never an empty list, which would read as "nobody holds it" and invite a
    /// hand edit of the slot file. The same entry with a source that answered "nobody" is an
    /// empty list from that source, and with an answer it lists the processes.
    #[test]
    fn unreadable_holders_are_unavailable_never_an_empty_list() {
        let record = json!({"pid": dead_pid(), "name": "cargo"});
        let e = entry_for(&record, |_| None);
        assert_eq!(e["alive"], json!(false), "{e}");
        assert!(e["holders"].is_null(), "unavailable is not nobody: {e}");
        assert_eq!(e["holders_source"], json!("unavailable"), "{e}");
        assert_eq!(e["name"], json!("cargo"), "the record is kept: {e}");

        let e = entry_for(&record, |_| Some((vec![], "proc")));
        assert_eq!(e["holders"], json!([]), "{e}");
        assert_eq!(e["holders_source"], json!("proc"), "{e}");

        let e = entry_for(&record, |_| {
            Some((
                vec![Holder {
                    pid: 41,
                    comm: "sleep".into(),
                }],
                "lsof",
            ))
        });
        assert_eq!(e["holders"], json!([{"pid": 41, "comm": "sleep"}]), "{e}");
        assert_eq!(e["holders_source"], json!("lsof"), "{e}");
    }

    /// Only a recorded pid that is dead asks where the file is open: a live pid, a record with no
    /// usable pid and bytes that are not a JSON object never do, and their entries carry neither
    /// `holders` nor `holders_source`.
    #[test]
    fn only_a_dead_pid_asks_for_holders() {
        let me = i64::from(std::process::id());
        let asked = |_: &Path| -> Option<(Vec<Holder>, &'static str)> {
            panic!("the holders were asked for")
        };
        for record in [json!({"pid": me}), json!({"pid": "x"}), json!({})] {
            let e = entry_for(&record, asked);
            assert!(e.get("holders").is_none(), "{record}: {e}");
            assert!(e.get("holders_source").is_none(), "{record}: {e}");
        }
        for bytes in [None, Some(b"not json".to_vec()), Some(b"[1]".to_vec())] {
            let e = held_entry_with(bytes, Path::new("slot-0"), asked);
            assert_eq!(e["alive"], Value::Null, "{e}");
            assert!(e.get("holders").is_none(), "{e}");
        }
    }
}

/// C-778: the take-back targets of a dead holder's slot — the pure rules every kill on the
/// acquire path goes through.
#[cfg(all(test, unix))]
mod reclaim_tests {
    use super::holders::Holder;
    use super::sys::{reclaim_held_with, reclaim_targets, Target};
    use serde_json::json;
    use std::collections::HashMap;
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::time::Duration;

    /// A pid that was alive a moment ago and has been reaped.
    fn dead_pid() -> i64 {
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = i64::from(child.id());
        child.wait().unwrap();
        pid
    }

    #[test]
    fn a_dead_holder_and_holder_pids_give_pid_targets() {
        let record = json!({"pid": dead_pid(), "name": "lane"});
        assert_eq!(
            reclaim_targets(&record, &[41, 42]),
            vec![Target::Pid(41), Target::Pid(42)]
        );
        // A pid out of range is not a kill target.
        assert_eq!(reclaim_targets(&record, &[0, -5, 2_147_483_648]), vec![]);
    }

    #[test]
    fn a_record_without_pgid_targets_the_holder_pids_only() {
        let record = json!({"pid": dead_pid(), "command": ["cargo"]});
        assert_eq!(reclaim_targets(&record, &[7]), vec![Target::Pid(7)]);
    }

    /// A pgid this test's own child leads: a real group that exists and is not ours.
    struct OwnGroup(std::process::Child);
    impl OwnGroup {
        fn pgid(&mut self) -> i64 {
            i64::from(self.0.id())
        }
    }
    impl Drop for OwnGroup {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn a_valid_existing_pgid_adds_the_group_target() {
        let mut g = OwnGroup({
            let mut c = std::process::Command::new("sleep");
            c.arg("30").process_group(0);
            c.spawn().unwrap()
        });
        let pgid = g.pgid();
        let record = json!({"pid": dead_pid(), "pgid": pgid});
        assert_eq!(
            reclaim_targets(&record, &[9]),
            vec![Target::Pid(9), Target::Group(pgid)]
        );
        assert_eq!(reclaim_targets(&record, &[]), vec![Target::Group(pgid)]);
    }

    #[test]
    fn a_gone_or_unusable_pgid_is_not_a_target() {
        let dead = dead_pid();
        // Not a group a kill can name: 0 would mean our own, 1 is init's, negative and
        // beyond a group id are out of range.
        for pgid in [0_i64, 1, -3, 2_147_483_648] {
            let record = json!({"pid": dead, "pgid": pgid});
            assert_eq!(reclaim_targets(&record, &[]), vec![], "pgid {pgid}");
        }
        // A group that no longer exists: one this test ended and reaped.
        let mut child = {
            let mut c = std::process::Command::new("sleep");
            c.arg("30").process_group(0);
            c.spawn().unwrap()
        };
        let pgid = i64::from(child.id());
        let _ = child.kill();
        child.wait().unwrap();
        let record = json!({"pid": dead, "pgid": pgid});
        assert_eq!(
            reclaim_targets(&record, &[]),
            vec![],
            "group {pgid} is gone"
        );
        // Text and a fractional pgid are no group either.
        for pgid in [json!("5"), json!(5.5), json!(null)] {
            let record = json!({"pid": dead, "pgid": pgid});
            assert_eq!(reclaim_targets(&record, &[]), vec![]);
        }
    }

    #[test]
    fn our_own_group_is_never_a_target() {
        let mine = i64::from(unsafe { libc::getpgrp() });
        let record = json!({"pid": dead_pid(), "pgid": mine});
        // The group exists (we live in it), so only the own-group rule keeps it off.
        assert_eq!(reclaim_targets(&record, &[]), vec![]);
    }

    #[test]
    fn a_live_holder_or_a_record_without_pid_targets_nothing() {
        // A live recorded holder: nothing is built, whatever the lookup answered.
        let live = json!({"pid": i64::from(std::process::id())});
        assert_eq!(reclaim_targets(&live, &[41]), vec![]);
        // No usable pid: the same. A caller whose holder source answered `unavailable`
        // passes an empty slice and — this record without a pgid — gets no target at all.
        for record in [json!({}), json!({"name": "lane"}), json!({"pid": "7"})] {
            assert_eq!(reclaim_targets(&record, &[]), vec![]);
        }
    }

    // ---- C-838: the take-back ends only what provably belongs to the dead holder -------------

    /// A child that is ended and reaped when the test lets go of it.
    struct Reap(std::process::Child);
    impl Reap {
        fn pid(&self) -> i64 {
            i64::from(self.0.id())
        }
        fn running(&mut self) -> bool {
            self.0.try_wait().unwrap().is_none()
        }
        /// Whether the child ended within a few seconds.
        fn ended(&mut self) -> bool {
            for _ in 0..200 {
                if !self.running() {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            false
        }
    }
    impl Drop for Reap {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn sleeper(own_group: bool) -> Reap {
        let mut c = std::process::Command::new("sleep");
        c.arg("60");
        if own_group {
            c.process_group(0);
        }
        Reap(c.spawn().unwrap())
    }

    /// `slot-0` of `folder` holds the record of a holder whose pid is dead; `extra` adds keys.
    /// The command carries a secret that must never reach the log.
    fn dead_record(folder: &Path, name: &str, extra: serde_json::Value) -> i64 {
        let pid = dead_pid();
        let mut record = json!({
            "name": name,
            "command": ["secret-tool", "--token=hunter2"],
            "pid": pid,
            "started_unix": 1,
            "slot": 0,
            "wait_secs": 0,
            "kind": "acquired",
        });
        for (k, v) in extra.as_object().into_iter().flatten() {
            record[k] = v.clone();
        }
        std::fs::write(folder.join("slot-0"), format!("{record}\n")).unwrap();
        pid
    }

    /// One take-back look at slot 0 by a caller named `next`, with `find` as the holder lookup.
    fn look(folder: &Path, find: impl FnMut(&Path) -> Option<(Vec<Holder>, &'static str)>) {
        let mut last = HashMap::new();
        reclaim_held_with(
            folder,
            &[0],
            &mut last,
            "next",
            find,
            Duration::from_millis(20),
        );
    }

    fn log_lines(folder: &Path) -> Vec<String> {
        std::fs::read_to_string(folder.join("reclaim.log"))
            .map(|s| s.lines().map(str::to_string).collect())
            .unwrap_or_default()
    }

    /// The leftover of a dead holder, listed by both lookups, is ended; the log gets one line
    /// that says who ended what on whose slot, and carries nothing of the command.
    #[test]
    fn a_leftover_seen_in_both_lookups_is_ended_and_logged_in_one_line() {
        let d = tempfile::tempdir().unwrap();
        let dead = dead_record(d.path(), "holder-lane", json!({}));
        let mut leftover = sleeper(false);
        let l = leftover.pid();
        look(d.path(), |_| {
            Some((
                vec![Holder {
                    pid: l,
                    comm: "sleep".into(),
                }],
                "proc",
            ))
        });
        assert!(leftover.ended(), "the leftover of the dead holder lives");
        let lines = log_lines(d.path());
        assert_eq!(lines.len(), 1, "one line per take-back: {lines:?}");
        let line = &lines[0];
        for want in [
            "slot-0".to_string(),
            "by=next".to_string(),
            "holder-lane".to_string(),
            format!("pid={dead}"),
            format!("{}", leftover.pid()),
        ] {
            assert!(line.contains(&want), "{want} is missing: {line}");
        }
        assert!(
            !line.contains("hunter2") && !line.contains("secret-tool"),
            "the command reached the log: {line}"
        );
    }

    /// A process that only had the slot file open at one of the two lookups (another waiter's
    /// look at the slot, a status read) is not a leftover and is left alone.
    #[test]
    fn a_process_seen_in_one_lookup_only_is_left_alone() {
        let d = tempfile::tempdir().unwrap();
        dead_record(d.path(), "holder-lane", json!({}));
        let mut leftover = sleeper(false);
        let mut passer = sleeper(false);
        let (l, p) = (leftover.pid(), passer.pid());
        let mut calls = 0;
        look(d.path(), |_| {
            calls += 1;
            let mut found = vec![Holder {
                pid: l,
                comm: "sleep".into(),
            }];
            if calls == 1 {
                found.push(Holder {
                    pid: p,
                    comm: "sleep".into(),
                });
            }
            Some((found, "proc"))
        });
        assert!(leftover.ended(), "the leftover seen twice lives");
        assert!(passer.running(), "a process seen once was ended");
        let lines = log_lines(d.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(!lines[0].contains(&format!("{p}")), "{}", lines[0]);
    }

    /// The slot changed hands while the holders were being looked up: the new holder wrote its
    /// own, live record, so what the first look read is stale and nothing is ended.
    #[test]
    fn a_slot_that_changed_hands_during_the_lookup_is_left_alone() {
        let d = tempfile::tempdir().unwrap();
        dead_record(d.path(), "old-lane", json!({}));
        let mut newcomer = sleeper(false);
        let n = newcomer.pid();
        let folder = d.path().to_path_buf();
        look(d.path(), |_| {
            let live = json!({"name": "new-lane", "pid": std::process::id(), "slot": 0});
            std::fs::write(folder.join("slot-0"), format!("{live}\n")).unwrap();
            Some((
                vec![Holder {
                    pid: n,
                    comm: "sleep".into(),
                }],
                "proc",
            ))
        });
        assert!(newcomer.running(), "the new holder was ended");
        assert_eq!(log_lines(d.path()), Vec::<String>::new());
    }

    /// A holder that is alive is never touched, and the holders are not even looked up.
    #[test]
    fn a_live_recorded_holder_is_never_looked_up_or_ended() {
        let d = tempfile::tempdir().unwrap();
        let live = json!({"name": "wrapper", "pid": std::process::id(), "slot": 0});
        std::fs::write(d.path().join("slot-0"), format!("{live}\n")).unwrap();
        let mut run = sleeper(false);
        let r = run.pid();
        let mut calls = 0;
        look(d.path(), |_| {
            calls += 1;
            Some((
                vec![Holder {
                    pid: r,
                    comm: "sleep".into(),
                }],
                "proc",
            ))
        });
        assert_eq!(calls, 0, "the holders of a live holder were looked up");
        assert!(run.running(), "the run of a live holder was ended");
        assert_eq!(log_lines(d.path()), Vec::<String>::new());
    }

    /// A holder lookup that cannot answer is not "nobody": nothing is ended, not even the
    /// recorded group, and nothing is logged.
    #[test]
    fn an_unavailable_lookup_ends_nothing_and_logs_nothing() {
        let d = tempfile::tempdir().unwrap();
        let mut group = sleeper(true);
        dead_record(d.path(), "old-lane", json!({"pgid": group.pid()}));
        look(d.path(), |_| None);
        assert!(group.running(), "the group was ended without a lookup");
        assert_eq!(log_lines(d.path()), Vec::<String>::new());
    }

    /// The recorded group of a dead holder is ended even when no process has the file open, and
    /// the log line names the group.
    #[test]
    fn the_recorded_group_is_ended_and_named_in_the_log() {
        let d = tempfile::tempdir().unwrap();
        let mut group = sleeper(true);
        let pgid = group.pid();
        dead_record(d.path(), "old-lane", json!({"pgid": pgid}));
        look(d.path(), |_| Some((Vec::new(), "proc")));
        assert!(group.ended(), "the recorded group lives");
        let lines = log_lines(d.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains(&format!("group={pgid}")), "{}", lines[0]);
    }
}

/// SPEC-20261122-check-affected-one-slot REQ-4: which free slots a caller may take, with waiters
/// of mixed `--max` ahead of it.
#[cfg(all(test, unix))]
mod queue_tests {
    use super::sys::{lock_own, my_slots, waiter_max};
    use super::waiting_stamp;
    use std::time::{Duration, Instant};

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// SPEC-20261126-leader-slot-front REQ-1 to REQ-3: the front stamp is the time in
    /// microseconds inside the same three-part name, so it sorts ahead of every nanosecond name
    /// (an older build included), keeps its `--max`, and two front stamps keep their arrival order.
    #[test]
    fn a_front_stamp_sorts_ahead_of_every_nanosecond_name_and_keeps_the_name_shape() {
        let ns: u128 = 1_795_747_522_123_456_789;
        assert_eq!(waiting_stamp(false, ns), ns);
        assert_eq!(waiting_stamp(true, ns), 1_795_747_522_123_456);
        let lane = format!("{ns:020}-7-1");
        let front = format!("{:020}-42-3", waiting_stamp(true, ns + 5_000_000));
        let earlier = format!("{:020}-43-2", waiting_stamp(true, ns));
        assert!(front.as_str() < lane.as_str(), "{front} {lane}");
        assert!(earlier.as_str() < front.as_str(), "{earlier} {front}");
        assert_eq!(waiter_max(&front), Some(3));
        // The lane waits behind a front waiter that wants the one free slot, as it does behind
        // any earlier waiter; the front waiter itself is not held back by the lane.
        assert_eq!(
            my_slots(vec![0], &names(&[&front, &lane]), &lane),
            Vec::<usize>::new()
        );
        assert_eq!(my_slots(vec![0], &names(&[&front, &lane]), &front), vec![0]);
    }

    #[test]
    fn a_waiting_name_gives_its_max_or_none() {
        assert_eq!(waiter_max("00000000000000000001-42-3"), Some(3));
        assert_eq!(waiter_max("00000000000000000001-42-0"), Some(0));
        for n in [
            "00000000000000000001-42",
            "00000000000000000001-42-",
            "00000000000000000001-42-x",
            "00000000000000000001-42-3-4",
            "00000000000000000001-42-+3",
            "",
        ] {
            assert_eq!(waiter_max(n), None, "{n}");
        }
    }

    #[test]
    fn earlier_waiters_take_only_the_slots_they_can_use() {
        let me = "00000000000000000005-9-2";
        // Nobody ahead: every free slot is the caller's.
        assert_eq!(my_slots(vec![0, 1], &names(&[me]), me), vec![0, 1]);
        // A narrower waiter ahead (`--max 1`) cannot use slot 1: the caller keeps it.
        let narrow = "00000000000000000001-7-1";
        assert_eq!(my_slots(vec![1], &names(&[narrow, me]), me), vec![1]);
        // With both free, slot 0 is left to the narrower waiter and the caller gets slot 1.
        assert_eq!(my_slots(vec![0, 1], &names(&[narrow, me]), me), vec![1]);
        // A waiter as wide as the caller, or one whose name gives no max, takes the highest
        // (SPEC-20261206-slot-share REQ-4), so with both free the caller is left slot 0.
        for ahead in ["00000000000000000001-7-2", "00000000000000000001-7"] {
            assert_eq!(
                my_slots(vec![1], &names(&[ahead, me]), me),
                Vec::<usize>::new()
            );
            assert_eq!(my_slots(vec![0, 1], &names(&[ahead, me]), me), vec![0]);
        }
        // Waiters that arrived later never count.
        let later = "00000000000000000009-7-2";
        assert_eq!(my_slots(vec![0], &names(&[me, later]), me), vec![0]);
        // Two narrow waiters ahead want one slot between them: the first gets it, the second
        // takes nothing from the caller's slot 1.
        let narrow2 = "00000000000000000002-8-1";
        assert_eq!(
            my_slots(vec![0, 1], &names(&[narrow, narrow2, me]), me),
            vec![1]
        );
        // A waiter that can use no slot (`--max 0`) takes none.
        let zero = "00000000000000000001-7-0";
        assert_eq!(my_slots(vec![0], &names(&[zero, me]), me), vec![0]);
    }

    /// N2 of the audit: the lock of a caller's own fresh waiting file is tried again while
    /// another process holds it for a moment, and given up only after the last try.
    #[test]
    fn the_own_waiting_lock_is_tried_again_and_then_given_up() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("w");
        let mine = std::fs::File::create(&path).unwrap();
        let probe = std::fs::File::open(&path).unwrap();
        probe.lock_shared().unwrap();
        let start = Instant::now();
        let e = lock_own(&mine, &path, 3, Duration::from_millis(20)).unwrap_err();
        assert!(e.ends_with("held by another process"), "{e}");
        assert!(start.elapsed() >= Duration::from_millis(40), "three tries");
        // A probe that lets go during the tries does not stop the lock.
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            drop(probe);
        });
        lock_own(&mine, &path, 50, Duration::from_millis(10)).unwrap();
        t.join().unwrap();
        // One try with nobody in the way is enough.
        let other = d.path().join("v");
        let f = std::fs::File::create(&other).unwrap();
        lock_own(&f, &other, 1, Duration::from_millis(10)).unwrap();
    }
}

#[cfg(test)]
mod limits_tests {
    use super::{effective, LimitsFile, DEFAULT_MAX};

    fn file(max: Option<usize>, free: Option<u64>, swap: Option<u64>) -> LimitsFile {
        LimitsFile {
            max,
            min_free_gb: free,
            max_swap_pct: swap,
            min_mem_free_pct: None,
            min_cpu_free_pct: None,
            ..LimitsFile::default()
        }
    }

    #[test]
    fn no_file_and_no_flags_use_the_defaults() {
        let (max, l, notes) = effective(None, None, None, None, None);
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (DEFAULT_MAX, 50, 80));
        assert_eq!(l.min_mem_free_pct, 10);
        assert_eq!(DEFAULT_MAX, 3);
        assert!(notes.is_empty());
    }

    #[test]
    fn flags_only_tighten() {
        // Looser flags lose to the defaults, each with a note.
        let (max, l, notes) = effective(None, Some(9), Some(0), Some(100), None);
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (3, 50, 80));
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(notes[1].contains("--min-free-gb 0 is looser than the default (50)"));
        // Stricter flags win, silently; equal flags too.
        let (max, l, notes) = effective(None, Some(1), Some(51), Some(79), None);
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (1, 51, 79));
        assert!(notes.is_empty());
        let (max, l, notes) = effective(None, Some(3), Some(50), Some(80), None);
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (3, 50, 80));
        assert!(notes.is_empty());
        // The file replaces the defaults, also in the looser direction.
        let f = file(Some(1), Some(10), Some(95));
        let (max, l, notes) = effective(Some(&f), None, None, None, None);
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (1, 10, 95));
        assert!(notes.is_empty());
        let (max, l, notes) = effective(Some(&f), Some(2), Some(9), Some(96), None);
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (1, 10, 95));
        assert!(notes.iter().all(|n| n.contains("limits.json")), "{notes:?}");
        assert_eq!(notes.len(), 3);
    }

    /// Card C-88: the memory free limit only tightens too — 9 loses to the default 10 with a
    /// note, 10 and 11 are used silently, and the file's value replaces the default both ways.
    #[test]
    fn the_memory_free_flag_only_tightens() {
        let (_, l, notes) = effective(None, None, None, None, Some(9));
        assert_eq!(l.min_mem_free_pct, 10);
        assert_eq!(
            notes,
            ["heavy-slot: --min-mem-free-pct 9 is looser than the default (10); using 10"]
        );
        for c in [10, 11] {
            let (_, l, notes) = effective(None, None, None, None, Some(c));
            assert_eq!(l.min_mem_free_pct, c);
            assert!(notes.is_empty(), "{notes:?}");
        }
        let mut f = file(None, None, None);
        f.min_mem_free_pct = Some(0);
        let (_, l, notes) = effective(Some(&f), None, None, None, None);
        assert_eq!(l.min_mem_free_pct, 0);
        assert!(notes.is_empty());
        f.min_mem_free_pct = Some(20);
        let (_, l, notes) = effective(Some(&f), None, None, None, Some(19));
        assert_eq!(l.min_mem_free_pct, 20);
        assert!(
            notes[0].contains("is looser than limits.json (20)"),
            "{notes:?}"
        );
    }

    #[test]
    fn extreme_values_are_capped_by_the_stricter_side() {
        let (max, l, _) = effective(
            None,
            Some(usize::MAX),
            Some(u64::MAX),
            Some(u64::MAX),
            Some(u64::MAX),
        );
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (3, u64::MAX, 80));
        assert_eq!(l.min_mem_free_pct, u64::MAX);
        let f = file(Some(usize::MAX), Some(u64::MAX), Some(u64::MAX));
        let (max, l, _) = effective(Some(&f), Some(2), Some(0), Some(100), None);
        assert_eq!((max, l.min_free_gb, l.max_swap_pct), (2, u64::MAX, 100));
    }
}

/// Card C-88: the real macOS readings come back, in their ranges (the pressure level is one of
/// the dispatch levels, the free percentage at most 100).
#[cfg(all(test, target_os = "macos"))]
mod memory_tests {
    #[test]
    fn macos_gives_a_pressure_level_and_a_free_percentage() {
        let m = super::sys::memory().expect("macOS has memory readings");
        let level = m
            .pressure_level
            .expect("kern.memorystatus_vm_pressure_level");
        assert!([1, 2, 4].contains(&level), "{level}");
        let free = m.free_pct.expect("kern.memorystatus_level");
        assert!(free <= 100, "{free}");
    }
}

#[cfg(test)]
mod build_folder_tests {
    use super::{build_folder_note, Here};
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    fn cmd(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// Paths under a root that does not exist, so they stay as written. The Windows shape is
    /// drive-lettered, because a leading `/` resolves against the current drive there and gets
    /// rewritten; a drive that carries no such folder keeps the value as written too. Whether
    /// the notes match on Windows is confirmed by the next Windows run (decision 141 trail).
    #[cfg(windows)]
    const R: &str = r"Q:\nonexistent-moai-c82";
    #[cfg(not(windows))]
    const R: &str = "/nonexistent-moai-c82";

    fn here() -> Here {
        Here {
            cwd: PathBuf::from(format!("{R}/r/repo/.claude/worktrees/one")),
            worktree: PathBuf::from(format!("{R}/r/repo/.claude/worktrees/one")),
            worktrees: vec![
                PathBuf::from(format!("{R}/r/repo")),
                PathBuf::from(format!("{R}/r/repo/.claude/worktrees/one")),
                PathBuf::from(format!("{R}/r/two")),
            ],
            home_build: Some(PathBuf::from(format!("{R}/h/.moai/build"))),
            home_build_named: Some(PathBuf::from(format!("{R}/h/.moai/build"))),
        }
    }

    fn note(target: Option<&str>) -> Option<String> {
        let cargo = cmd(&["cargo", "test", "--offline"]);
        build_folder_note("agent-7", &cargo, target.map(OsStr::new), Some(&here()))
    }

    #[test]
    fn own_folders_say_nothing() {
        for t in [
            None,
            Some(""),
            Some("target"),
            Some("target/../target"),
            Some(&*format!("{R}/r/repo/.claude/worktrees/one/target")),
            Some(&*format!("{R}/elsewhere/build")),
        ] {
            assert_eq!(note(t), None, "{t:?}");
        }
    }

    /// N1 of the audit of SPEC-20261123-lane-env-own-target: the retired home build root is
    /// looked for in the value as written as well as in the value with its links resolved. A
    /// root whose links lead elsewhere (`real`) still names the folder written under `<HOME>`,
    /// and the resolved root still names a folder written by its real path.
    #[test]
    fn the_home_build_root_is_matched_as_written_and_as_resolved() {
        let mut h = here();
        h.home_build = Some(PathBuf::from(format!("{R}/real/moai/build")));
        let cargo = cmd(&["cargo", "test"]);
        let note = |t: &str| build_folder_note("agent-7", &cargo, Some(OsStr::new(t)), Some(&h));
        // As written: under `<HOME>/.moai/build`, though the resolved root is elsewhere.
        let written = format!("{R}/h/.moai/build/repo-two");
        let n = note(&written).expect("a value written under the home build root");
        // The note shows the value in the form it matched it in: the normalized spelling,
        // whose separator is the platform's (`normalize` rebuilds the path from components).
        let shown = crate::hook_config::normalize(Path::new(&written))
            .display()
            .to_string();
        assert!(
            n.starts_with(&format!("heavy-slot: CARGO_TARGET_DIR {shown} is ")),
            "{n}"
        );
        assert!(
            n.contains(&format!(
                "inside the retired home build root {R}/h/.moai/build;"
            )),
            "{n}"
        );
        // As resolved: written by the real path of the root.
        let real = format!("{R}/real/moai/build/repo-two");
        let n = note(&real).expect("a value written by the resolved root");
        assert!(n.contains(&format!("{R}/real/moai/build;")), "{n}");
    }

    #[test]
    fn a_retired_or_foreign_folder_is_named() {
        // The note joins the own build folder onto the worktree the way the platform does,
        // and the named roots are spelled as the fixture writes them (`{R}` carries the
        // platform's own drive form on Windows).
        let own = PathBuf::from(format!("{R}/r/repo/.claude/worktrees/one"))
            .join("target")
            .display()
            .to_string();
        for (t, says) in [
            (
                format!("{R}/tmp/moai-rc-target-agent-7"),
                "the retired per-lane folder".to_string(),
            ),
            (
                format!("{R}/tmp/moai-rc-target-x-a2846"),
                "the retired per-lane folder".to_string(),
            ),
            (
                format!("{R}/h/.moai/build/repo-two"),
                format!("inside the retired home build root {R}/h/.moai/build;"),
            ),
            (
                format!("{R}/h/.moai/build/repo-one"),
                "inside the retired home build root".to_string(),
            ),
            (
                format!("{R}/r/repo/target"),
                format!("inside the worktree {R}/r/repo;"),
            ),
            (
                format!("{R}/r/two/target"),
                format!("inside the worktree {R}/r/two;"),
            ),
        ] {
            let n = note(Some(&t)).unwrap_or_else(|| panic!("{t}"));
            assert!(n.contains(says.as_str()), "{n}");
            assert!(
                n.starts_with(&format!("heavy-slot: CARGO_TARGET_DIR {t} is ")),
                "{n}"
            );
            assert!(
                n.contains(&format!("builds in its own target/ ({own})")),
                "{n}"
            );
            assert!(n.contains("unset CARGO_TARGET_DIR"), "{n}");
            assert!(n.contains("moai lane-env --lane agent-7"), "{n}");
        }
        // Without a known home the retired home build root is not recognised.
        let mut no_home = here();
        no_home.home_build = None;
        no_home.home_build_named = None;
        let cargo = cmd(&["cargo", "test"]);
        let t = format!("{R}/h/.moai/build/repo-two");
        assert_eq!(
            build_folder_note("agent-7", &cargo, Some(OsStr::new(&t)), Some(&no_home)),
            None
        );
        // A full path to cargo counts as cargo too.
        let full = cmd(&["/usr/local/bin/cargo", "build"]);
        let t = format!("{R}/r/two/target");
        assert!(build_folder_note("agent-7", &full, Some(OsStr::new(&t)), Some(&here())).is_some());
    }

    #[test]
    fn other_commands_non_lane_names_and_unknown_places_are_left_alone() {
        let t = Some(OsStr::new("/nonexistent-moai-c82/r/two/target"));
        let h = here();
        let py = cmd(&["python3", "-m", "unittest"]);
        assert_eq!(build_folder_note("agent-7", &py, t, Some(&h)), None);
        let cargo = cmd(&["cargo", "test"]);
        assert_eq!(build_folder_note("a b", &cargo, t, Some(&h)), None);
        assert_eq!(build_folder_note("agent-7", &[], t, Some(&h)), None);
        assert_eq!(build_folder_note("agent-7", &cargo, t, None), None);
    }
}

#[cfg(test)]
mod low_space_tests {
    use super::{low_space_line, WARN_FREE_GB};
    use std::path::Path;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn the_warning_mark_is_100_gb() {
        assert_eq!(WARN_FREE_GB, 100);
    }

    /// #2930 item 6: under 100 GB (decimal, like the floor) one line; 100 GB and up, none.
    #[test]
    fn the_edges_are_just_under_and_exactly_100_gb() {
        let f = Path::new("/work");
        for (free, warns) in [
            (Some(99 * GB), true),
            (Some(100 * GB - 1), true),
            (Some(100 * GB), false),
            (Some(101 * GB), false),
            (Some(0), true),
            (None, false),
        ] {
            assert_eq!(low_space_line(free, 50, f).is_some(), warns, "{free:?}");
        }
    }

    #[test]
    fn the_line_names_the_100_gb_mark_the_measured_space_and_the_floor() {
        let line = low_space_line(Some(87_300_000_000), 50, Path::new("/work")).unwrap();
        assert_eq!(
            line,
            "free disk space is under 100 GB (disk free 87.3 GB at /work); the floor is 50 GB"
        );
        assert!(low_space_line(Some(60 * GB), 61, Path::new("/w"))
            .unwrap()
            .ends_with("the floor is 61 GB"));
    }
}

/// C-1193: the disk part of the machine text, and the real macOS reading behind its second
/// value.
#[cfg(test)]
mod disk_text_tests {
    use super::disk_text;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn two_values_share_one_decimal_unit() {
        assert_eq!(
            disk_text(Some(39_700_000_000), Some(120_400_000_000)),
            "39.7 GB (120.4 GB with what macOS can reclaim)"
        );
        assert_eq!(
            disk_text(Some(40 * GB), Some(40 * GB)),
            "40.0 GB (40.0 GB with what macOS can reclaim)"
        );
    }

    /// No reading, 0 and a value under what is free now are all "not known".
    #[test]
    fn no_second_value_keeps_the_current_text() {
        for unusable in [None, Some(0), Some(39_699_999_999)] {
            assert_eq!(
                disk_text(Some(39_700_000_000), unusable),
                "37.0 GiB",
                "{unusable:?}"
            );
        }
        assert_eq!(disk_text(Some(0), Some(0)), "0.0 GiB");
    }

    #[test]
    fn no_free_reading_is_unknown() {
        assert_eq!(disk_text(None, None), "unknown");
        assert_eq!(disk_text(None, Some(120 * GB)), "unknown");
    }

    /// macOS answers a value for a folder that exists and nothing for one that does not. The
    /// printed times are the cost of one reading (`--nocapture` shows them).
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_answers_a_reclaimable_reading_for_a_folder() {
        let d = tempfile::tempdir().unwrap();
        for _ in 0..5 {
            let began = std::time::Instant::now();
            let got = super::reclaimable_bytes(d.path());
            eprintln!("reclaimable_bytes {got:?} in {:?}", began.elapsed());
            assert!(got.is_some_and(|b| b > 0), "{got:?}");
        }
        assert_eq!(super::reclaimable_bytes(&d.path().join("missing")), None);
    }
}

/// The CPU rule's pure parts: the free percentage from two tick readings (a wrapping difference
/// included), the `/proc/stat` text, the limit's default and the decision after a wait.
#[cfg(all(test, unix))]
mod cpu_tests {
    use super::{
        cpu_free_pct, cpu_wait_decision, effective, parse_proc_stat, CpuGauge, CpuStep, LimitsFile,
        CPU_WAIT_CAP, DEFAULT_LIMITS,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn a_look_with_no_new_tick_keeps_the_last_percentage() {
        let at = Instant::now();
        let mut g = CpuGauge {
            last: None,
            pct: None,
        };
        assert_eq!(g.take((0, 0), at), None);
        // The same counters again before any percentage: still none.
        assert_eq!(g.take((0, 0), at), None);
        assert_eq!(g.take((50, 100), at), Some(50));
        // A repeated answer of the system is no new sample.
        assert_eq!(g.take((50, 100), at), Some(50));
        // The next difference is measured from the last reading that changed.
        assert_eq!(g.take((140, 200), at), Some(90));
        // Counters that went backwards give no difference: the percentage holds, and the next
        // one is measured from them.
        assert_eq!(g.take((10, 100), at), Some(90));
        assert_eq!(g.take((30, 200), at), Some(20));
    }

    #[test]
    fn the_free_percentage_is_the_idle_share_of_the_ticks_between_two_readings() {
        assert_eq!(cpu_free_pct((10, 100), (60, 200)), Some(50));
        assert_eq!(cpu_free_pct((10, 100), (110, 200)), Some(100));
        assert_eq!(cpu_free_pct((10, 100), (10, 200)), Some(0));
        // Whole percent, rounded down: 19.9 is 19, so a limit of 20 still waits.
        assert_eq!(cpu_free_pct((0, 0), (199, 1000)), Some(19));
        assert_eq!(cpu_free_pct((0, 0), (200, 1000)), Some(20));
    }

    #[test]
    fn no_passed_tick_and_an_idle_count_above_the_total_give_no_nonsense() {
        assert_eq!(cpu_free_pct((5, 50), (5, 50)), None);
        // More idle ticks than ticks cannot be above 100.
        assert_eq!(cpu_free_pct((0, 0), (300, 100)), Some(100));
    }

    #[test]
    fn a_wrapping_tick_difference_is_read_right() {
        let prev = (u32::MAX - 20, u32::MAX - 30);
        let next = (prev.0.wrapping_add(50), prev.1.wrapping_add(100));
        assert!(next.1 < prev.1 && next.0 < prev.0, "the readings wrapped");
        assert_eq!(cpu_free_pct(prev, next), Some(50));
        // Only the total wrapped: the idle difference is still its own.
        let prev = (1_000, u32::MAX - 49);
        let next = (1_040, prev.1.wrapping_add(100));
        assert!(next.1 < prev.1);
        assert_eq!(cpu_free_pct(prev, next), Some(40));
    }

    #[test]
    fn a_total_that_went_backwards_is_no_reading() {
        // The wrapped difference would be above 2^31: no short pause is that long.
        assert_eq!(cpu_free_pct((0, 1_000), (0, 900)), None);
    }

    const PROC_STAT: &str = "\
cpu  100 20 30 400 50 6 7 8 90 10
cpu0 50 10 15 200 25 3 3 4 45 5
intr 12345
";

    #[test]
    fn proc_stat_counts_idle_and_iowait_as_idle_and_leaves_guest_time_out() {
        // total = user nice system idle iowait irq softirq steal = 100+20+30+400+50+6+7+8
        assert_eq!(parse_proc_stat(PROC_STAT), Some((450, 621)));
    }

    #[test]
    fn proc_stat_without_a_cpu_line_or_with_a_bad_field_is_no_reading() {
        assert_eq!(parse_proc_stat(""), None);
        assert_eq!(parse_proc_stat("cpu0 1 2 3 4\nintr 1\n"), None);
        assert_eq!(parse_proc_stat("cpu  1 2 3\n"), None);
        assert_eq!(parse_proc_stat("cpu  1 2 x 4 5\n"), None);
        // An old kernel gives four fields: idle without iowait.
        assert_eq!(parse_proc_stat("cpu  1 2 3 4\n"), Some((4, 10)));
    }

    #[test]
    fn below_the_limit_under_the_cap_waits_and_at_the_cap_the_caller_starts() {
        assert_eq!(cpu_wait_decision(true, Duration::ZERO), CpuStep::Wait);
        let just_under = CPU_WAIT_CAP - Duration::from_millis(1);
        assert_eq!(cpu_wait_decision(true, just_under), CpuStep::Wait);
        assert_eq!(cpu_wait_decision(true, CPU_WAIT_CAP), CpuStep::Run);
        assert_eq!(
            cpu_wait_decision(true, CPU_WAIT_CAP + Duration::from_secs(1)),
            CpuStep::Run
        );
        // Not low: never a wait, at any waited time.
        assert_eq!(cpu_wait_decision(false, Duration::ZERO), CpuStep::Run);
        assert_eq!(cpu_wait_decision(false, CPU_WAIT_CAP), CpuStep::Run);
        assert_eq!(CPU_WAIT_CAP, Duration::from_secs(300));
    }

    #[test]
    fn the_limit_is_0_without_a_file_and_the_files_value_with_one() {
        let (_, l, notes) = effective(None, None, None, None, None);
        assert_eq!(l.min_cpu_free_pct, 0);
        assert_eq!(DEFAULT_LIMITS.min_cpu_free_pct, 0);
        assert!(notes.is_empty());
        let f = LimitsFile {
            min_cpu_free_pct: Some(30),
            ..LimitsFile::default()
        };
        let limit = |f: &LimitsFile| {
            effective(Some(f), None, None, None, None)
                .1
                .min_cpu_free_pct
        };
        assert_eq!(limit(&f), 30);
        let f = LimitsFile {
            min_cpu_free_pct: Some(0),
            ..LimitsFile::default()
        };
        assert_eq!(limit(&f), 0);
        // A file without the key keeps the default.
        assert_eq!(limit(&LimitsFile::default()), 0);
    }
}

/// SPEC-20261206-slot-share AC-1 and AC-2: the caller's `--max` follows the machine value of
/// `limits.json`, and a slot is taken from the highest number of the caller's range down, so a
/// caller with a narrow range keeps its low slots beside a wide caller.
#[cfg(all(test, unix))]
mod share_tests {
    use super::sys::{
        count_by_project, held_entry_with, my_slots, project_blocked, share_out, slot_record,
        take_one_for_test, Share,
    };
    use super::{
        build_jobs_cap, effective, offered_range, parallelism, parallelism_here, parse_queue_note,
        project_cap, project_key_of, queue_note, reserved_slot, LimitsFile, QueueNote, DEFAULT_MAX,
        DEFAULT_TEST_THREADS, LIMITS_FILE,
    };
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use std::path::Path;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn file_with_max(max: usize) -> LimitsFile {
        LimitsFile {
            max: Some(max),
            ..LimitsFile::default()
        }
    }

    #[test]
    fn share_ac1_a_max_above_the_machine_value_is_cut_to_it_with_one_note() {
        let (max, _, notes) = effective(Some(&file_with_max(3)), Some(4), None, None, None);
        assert_eq!(max, 3);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("--max 4"), "{notes:?}");
        assert!(
            notes[0].contains(&format!("looser than {LIMITS_FILE} (3)")),
            "{notes:?}"
        );
        // A value at or below the machine value is kept and says nothing.
        let (max, _, notes) = effective(Some(&file_with_max(3)), Some(2), None, None, None);
        assert_eq!((max, notes.len()), (2, 0), "{notes:?}");
    }

    #[test]
    fn share_ac1_no_max_uses_the_machine_value_and_says_nothing() {
        let (max, _, notes) = effective(Some(&file_with_max(3)), None, None, None, None);
        assert_eq!((max, notes.len()), (3, 0), "{notes:?}");
        // Without a limits file the machine value is the default.
        let (max, _, notes) = effective(None, None, None, None, None);
        assert_eq!((max, notes.len()), (DEFAULT_MAX, 0), "{notes:?}");
    }

    /// `check fast` asks for no slot count of its own: its options carry no `--max`, so the
    /// machine value applies and no "looser than" note is written.
    #[test]
    fn share_ac1_the_default_options_of_check_fast_ask_for_no_max() {
        let max = crate::check_fast::Options::default().max;
        assert_eq!(format!("{max:?}"), "None");
    }

    #[test]
    fn share_ac2_a_slot_is_taken_from_the_highest_offered_number_down() {
        let d = tempfile::tempdir().unwrap();
        let wide = [0, 1, 2];
        let first = take_one_for_test(d.path(), &wide).unwrap();
        let second = take_one_for_test(d.path(), &wide).unwrap();
        let third = take_one_for_test(d.path(), &wide).unwrap();
        assert_eq!((first.0, second.0, third.0), (2, 1, 0));
        assert!(take_one_for_test(d.path(), &wide).is_none());
        // The slots freed go back in the same order: a released slot is the next one taken.
        drop(second);
        assert_eq!(take_one_for_test(d.path(), &wide).unwrap().0, 1);
    }

    #[test]
    fn share_ac2_a_narrow_range_keeps_its_slot_while_a_wide_caller_holds_one() {
        let d = tempfile::tempdir().unwrap();
        let wide = take_one_for_test(d.path(), &[0, 1, 2]).unwrap();
        assert_eq!(wide.0, 2, "the wide caller took the highest slot");
        let narrow = take_one_for_test(d.path(), &[0]).unwrap();
        assert_eq!(narrow.0, 0, "the narrow caller's own slot was free");
        // Once the narrow range is full it has nothing, as before.
        assert!(take_one_for_test(d.path(), &[0]).is_none());
    }

    #[test]
    fn share_ac2_an_earlier_waiter_is_given_the_highest_slot_it_can_use() {
        let me = "00000000000000000005-9-3";
        let (wide, mid, narrow, no_max) = (
            "00000000000000000001-7-3",
            "00000000000000000001-7-2",
            "00000000000000000001-7-1",
            "00000000000000000001-7",
        );
        // A waiter as wide as the caller takes the highest slot, so the caller keeps the rest.
        assert_eq!(my_slots(vec![0, 1, 2], &names(&[wide, me]), me), vec![0, 1]);
        // A waiter with `--max 2` cannot use slot 2: it takes slot 1.
        assert_eq!(my_slots(vec![0, 1, 2], &names(&[mid, me]), me), vec![0, 2]);
        // A waiter with `--max 1` can use slot 0 only.
        assert_eq!(
            my_slots(vec![0, 1, 2], &names(&[narrow, me]), me),
            vec![1, 2]
        );
        // A name with no max can use any slot: the highest.
        assert_eq!(
            my_slots(vec![0, 1, 2], &names(&[no_max, me]), me),
            vec![0, 1]
        );
        // With slot 2 not free, the same waiter takes the highest that is.
        assert_eq!(my_slots(vec![0, 1], &names(&[wide, me]), me), vec![0]);
        assert_eq!(my_slots(vec![0, 2], &names(&[wide, me]), me), vec![0]);
        // Two earlier wide waiters take the two highest slots in their arrival order.
        let second = "00000000000000000002-8-3";
        assert_eq!(
            my_slots(vec![0, 1, 2], &names(&[wide, second, me]), me),
            vec![0]
        );
    }

    /// AC-3 (REQ-5): with two or more slots on the machine a caller that is not the landing is
    /// offered every slot but the top one; the top slot is `machine_max - 1`.
    #[test]
    fn share_ac3_a_lane_is_offered_every_slot_but_the_top_one() {
        assert_eq!(offered_range(2, 2, false), 0..1);
        assert_eq!(offered_range(3, 3, false), 0..2);
        assert_eq!(offered_range(4, 4, false), 0..3);
        // A narrower `--max` stays narrower; it is never raised to the machine's range.
        assert_eq!(offered_range(3, 2, false), 0..2);
        assert_eq!(offered_range(3, 1, false), 0..1);
        assert_eq!(offered_range(4, 2, false), 0..2);
        // The top slot is in no lane's range, whatever the machine size.
        for machine in 2usize..=8 {
            for max in 1..=machine {
                assert!(
                    !offered_range(machine, max, false).contains(&(machine - 1)),
                    "{machine} slots, --max {max}"
                );
            }
        }
    }

    /// AC-3 (REQ-6): the landing is offered the whole range up to the machine's count, and a
    /// landing that asked for fewer slots keeps the fewer.
    #[test]
    fn share_ac3_the_landing_is_offered_the_top_slot_too() {
        assert_eq!(offered_range(2, 2, true), 0..2);
        assert_eq!(offered_range(3, 3, true), 0..3);
        assert_eq!(offered_range(4, 4, true), 0..4);
        assert_eq!(offered_range(3, 1, true), 0..1);
        for machine in 2usize..=8 {
            assert!(
                offered_range(machine, machine, true).contains(&(machine - 1)),
                "{machine} slots"
            );
        }
    }

    /// AC-3 (REQ-5, last words): with one slot on the machine nothing is reserved, and a count of
    /// 0 (the `--short` folder) keeps nothing back either.
    #[test]
    fn share_ac3_with_one_slot_or_the_short_folder_nothing_is_reserved() {
        assert_eq!(offered_range(1, 1, false), 0..1);
        assert_eq!(offered_range(1, 1, true), 0..1);
        assert_eq!(offered_range(0, 1, false), 0..1);
        assert_eq!(offered_range(0, 3, false), 0..3);
        assert_eq!(offered_range(0, 3, true), 0..3);
    }

    /// AC-3 (REQ-4 beside REQ-5): a slot is still taken from the highest offered number down, so
    /// a lane fills the slots below the top one from the top of its range, and the landing's first
    /// slot is the top one.
    #[test]
    fn share_ac3_the_offered_slots_are_taken_from_the_top_of_the_range_down() {
        let d = tempfile::tempdir().unwrap();
        let lane: Vec<usize> = offered_range(3, 3, false).collect();
        let first = take_one_for_test(d.path(), &lane).unwrap();
        let second = take_one_for_test(d.path(), &lane).unwrap();
        assert_eq!((first.0, second.0), (1, 0));
        assert!(
            take_one_for_test(d.path(), &lane).is_none(),
            "a lane found the reserved slot free"
        );
        // The slot the lanes never take is still free, and the landing takes it first.
        let landing: Vec<usize> = offered_range(3, 3, true).collect();
        assert_eq!(take_one_for_test(d.path(), &landing).unwrap().0, 2);
    }

    /// AC-3: `effective` hands the machine's count on whatever range the caller narrowed itself
    /// to, with the file's value or the default.
    #[test]
    fn share_ac3_effective_carries_the_machine_count_apart_from_the_callers_max() {
        let (max, limits, _) = effective(Some(&file_with_max(3)), Some(1), None, None, None);
        assert_eq!((max, limits.machine_max), (1, 3));
        let (max, limits, _) = effective(Some(&file_with_max(3)), Some(4), None, None, None);
        assert_eq!((max, limits.machine_max), (3, 3));
        let (max, limits, _) = effective(None, None, None, None, None);
        assert_eq!((max, limits.machine_max), (DEFAULT_MAX, DEFAULT_MAX));
    }

    /// REQ-12 / AC-6: the one function gives today's numbers — the build jobs are the cores
    /// shared out over the slots (a count of 0 counts as 1), at least 2, and the test threads
    /// are 4 whatever the cores and the slots are. The rule is written out again here so the
    /// test does not repeat the product's own function.
    #[test]
    fn share_ac6_parallelism_gives_todays_build_jobs_and_four_test_threads() {
        for cores in [1usize, 2, 4, 16, 64] {
            for slots in 0usize..=4 {
                let got = parallelism(cores, slots);
                let want = (cores / slots.max(1)).max(2);
                assert_eq!(got.build_jobs, want, "{cores} cores / {slots} slots");
                assert_eq!(got.test_threads, 4, "{cores} cores / {slots} slots");
            }
        }
        assert_eq!(DEFAULT_TEST_THREADS, 4);
        // The callers that read this machine's cores and the cap under a slot agree with it.
        let here = std::thread::available_parallelism().map_or(1, |n| n.get());
        for slots in 0usize..=4 {
            assert_eq!(
                parallelism_here(slots),
                parallelism(here, slots),
                "{slots} slots"
            );
            assert_eq!(
                build_jobs_cap(slots),
                parallelism(here, slots).build_jobs,
                "{slots} slots"
            );
        }
    }

    /// The saved test threads sit beside `limits.json` in the main folder; the `--short` folder is
    /// the main folder's name plus `-short`, and a run from it reads the main folder's file.
    #[test]
    fn res_ac8_a_short_run_reads_the_main_folders_resources() {
        use super::resources_folder;
        let main = Path::new("/cache/moai/heavy-slots");
        let short = Path::new("/cache/moai/heavy-slots-short");
        assert_eq!(resources_folder(main, false), main);
        assert_eq!(resources_folder(short, true), main);
        // A long run never strips anything, whatever its folder is called.
        assert_eq!(resources_folder(short, false), short);
        // A short run from a folder with no such ending keeps it.
        assert_eq!(resources_folder(main, true), main);
        // Only the ending goes, once.
        let twice = Path::new("/c/a-short-short");
        assert_eq!(resources_folder(twice, true), Path::new("/c/a-short"));
    }

    /// REQ-12 / AC-6: no other file keeps its own copy of the formula. `check affected`,
    /// `check fast` and `audit-prep` neither name the old jobs function nor read the cores
    /// themselves; each asks `heavy_slot` instead. The scanned files are not this one, so the
    /// words below never match their own text.
    #[test]
    fn share_ac6_no_other_file_computes_the_jobs_or_threads() {
        let files = [
            ("src/check_affected.rs", include_str!("check_affected.rs")),
            ("src/check_fast.rs", include_str!("check_fast.rs")),
            ("src/audit_prep.rs", include_str!("audit_prep.rs")),
        ];
        for (name, text) in files {
            for banned in ["default_jobs(", "available_parallelism"] {
                assert!(
                    !text.contains(banned),
                    "{name} computes the parallelism itself ({banned})"
                );
            }
        }
        // Each of them still gets its number from the one function.
        let asks = [
            (
                "src/check_affected.rs",
                include_str!("check_affected.rs"),
                "parallelism_here(",
            ),
            (
                "src/check_fast.rs",
                include_str!("check_fast.rs"),
                "parallelism_here(",
            ),
            (
                "src/audit_prep.rs",
                include_str!("audit_prep.rs"),
                "build_jobs_cap(",
            ),
        ];
        for (name, text, call) in asks {
            assert!(text.contains(call), "{name} does not call {call}");
        }
    }

    /// AC-4 (REQ-7, D-8): a project key is the folder name of the main checkout, a dash, and the
    /// first 12 hex digits of the sha256 of its full path. The rule is written out again here
    /// (the SPEC's words) so the test does not repeat the product's own function.
    #[test]
    fn share_ac4_the_project_key_is_the_folder_name_and_twelve_hex_digits_of_the_path_hash() {
        use sha2::{Digest, Sha256};
        let key = project_key_of(Path::new("/work/moai-adk"));
        let digest = format!("{:x}", Sha256::digest(b"/work/moai-adk"));
        assert_eq!(key, format!("moai-adk-{}", &digest[..12]));
        let (name, hash) = key.rsplit_once('-').unwrap();
        assert_eq!(name, "moai-adk");
        assert_eq!(hash.len(), 12, "{key}");
        assert!(
            hash.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "{key}"
        );
    }

    /// AC-4 (REQ-7): the key is stable for one path, and two checkouts with the same folder name
    /// in different places do not share a key.
    #[test]
    fn share_ac4_the_same_path_gives_the_same_key_and_another_path_another_key() {
        let one = project_key_of(Path::new("/one/moai-adk"));
        assert_eq!(one, project_key_of(Path::new("/one/moai-adk")));
        let two = project_key_of(Path::new("/two/moai-adk"));
        assert_ne!(one, two);
        assert!(one.starts_with("moai-adk-") && two.starts_with("moai-adk-"));
        assert_eq!(one.len(), two.len(), "{one} / {two}");
    }

    /// AC-4: a path with no folder name (the root) still gets a key of the same shape.
    #[test]
    fn share_ac4_a_path_without_a_folder_name_is_named_project() {
        let key = project_key_of(Path::new("/"));
        assert!(key.starts_with("project-"), "{key}");
        assert_eq!(key.len(), "project-".len() + 12, "{key}");
    }

    /// AC-4 (REQ-13): the slot kept for the landing is the top one from two slots up, and the
    /// project cap is half of the machine's count rounded up; both are the numbers `status`
    /// reports. The reserved slot is the one a lane's range leaves out.
    #[test]
    fn share_ac4_the_reserved_slot_and_the_project_cap_follow_the_machine_count() {
        for (machine, reserved, cap) in [
            (0usize, None::<usize>, 0usize),
            (1, None, 1),
            (2, Some(1), 1),
            (3, Some(2), 2),
            (4, Some(3), 2),
            (5, Some(4), 3),
            (8, Some(7), 4),
        ] {
            assert_eq!(reserved_slot(machine), reserved, "{machine} slots");
            assert_eq!(project_cap(machine), cap, "{machine} slots");
        }
        for machine in 2usize..=8 {
            let top = reserved_slot(machine).unwrap();
            assert!(
                !offered_range(machine, machine, false).contains(&top),
                "{machine} slots"
            );
            assert!(
                offered_range(machine, machine, true).contains(&top),
                "{machine} slots"
            );
        }
    }

    /// AC-8 (REQ-7): the note a waiter writes is one JSON line that reads back as the same
    /// project and landing flag; no key is written as an empty text and reads back as none.
    #[test]
    fn share_ac8_a_queue_note_round_trips_the_project_and_the_landing_flag() {
        for (project, landing) in [
            (Some("moai-adk-3fa9c1d2e4b5"), false),
            (Some("p-1"), true),
            (None, false),
            (None, true),
        ] {
            let text = queue_note(project, landing);
            assert!(
                text.ends_with('\n') && !text[..text.len() - 1].contains('\n'),
                "one line: {text:?}"
            );
            assert_eq!(
                parse_queue_note(text.as_bytes()),
                QueueNote {
                    project: project.map(str::to_string),
                    landing,
                },
                "{text:?}"
            );
        }
    }

    /// AC-8 (REQ-7): an empty waiting file (still being written, an older build, the Python
    /// twin), a half-written note, text that is not a JSON object and a field of the wrong type
    /// all read as "no key, not the landing". An empty project text is no key; the landing flag
    /// beside it still counts.
    #[test]
    fn share_ac8_an_empty_or_unreadable_queue_file_is_no_key_and_not_the_landing() {
        let none = QueueNote {
            project: None,
            landing: false,
        };
        assert_eq!(QueueNote::default(), none);
        for text in [
            "",
            "{",
            "not json",
            "[1]",
            "null",
            "7",
            r#"{"project":5,"landing":"yes"}"#,
            r#"{"landing":1}"#,
            r#"{"project":null}"#,
            "{}",
        ] {
            assert_eq!(parse_queue_note(text.as_bytes()), none, "{text:?}");
        }
        let full = queue_note(Some("p-1"), true);
        assert_eq!(
            parse_queue_note(&full.as_bytes()[..full.len() / 2]),
            none,
            "a half-written note"
        );
        assert_eq!(
            parse_queue_note(br#"{"project":"","landing":true}"#),
            QueueNote {
                project: None,
                landing: true,
            }
        );
    }

    /// AC-8 (REQ-7, REQ-8, REQ-14): the slot record keeps every key it had and adds one optional
    /// key, `project`, only when the caller has a key.
    #[test]
    fn share_ac8_the_slot_record_has_the_old_keys_and_a_project_only_when_there_is_one() {
        let command = vec!["cargo".to_string(), "test".to_string()];
        let without = slot_record("lane", &command, 1, 7, "queued", None);
        let mut old: Vec<&str> = without
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        old.sort_unstable();
        assert_eq!(
            old,
            [
                "command",
                "kind",
                "name",
                "pid",
                "slot",
                "started_unix",
                "wait_secs"
            ]
        );
        assert_eq!(without["name"], json!("lane"));
        assert_eq!(without["command"], json!(["cargo", "test"]));
        assert_eq!(without["slot"], json!(1));
        assert_eq!(without["wait_secs"], json!(7));
        assert_eq!(without["kind"], json!("queued"));
        let with = slot_record(
            "lane",
            &command,
            1,
            7,
            "queued",
            Some("moai-adk-3fa9c1d2e4b5"),
        );
        assert_eq!(with["project"], json!("moai-adk-3fa9c1d2e4b5"));
        let mut keys: Vec<&str> = with
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .filter(|k| *k != "project")
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, old, "the other keys are the same");
    }

    /// AC-8 (REQ-8, REQ-13): a held entry of `status` names the project its record carries, and
    /// `null` for a record without one (an older build, a caller outside a repository), for a
    /// `project` that is not a non-empty text, and for bytes that are no record. The record's own
    /// keys stay.
    #[test]
    fn share_ac8_a_held_entry_names_its_project_or_null() {
        let me = i64::from(std::process::id());
        let entry = |record: Value| {
            held_entry_with(
                Some(record.to_string().into_bytes()),
                Path::new("slot-0"),
                |_| None,
            )
        };
        let e = entry(json!({"pid": me, "name": "a", "project": "moai-adk-3fa9c1d2e4b5"}));
        assert_eq!(e["project"], json!("moai-adk-3fa9c1d2e4b5"), "{e}");
        assert_eq!(e["name"], json!("a"), "{e}");
        let e = entry(json!({"pid": me, "name": "a"}));
        assert!(e["project"].is_null(), "{e}");
        assert_eq!(e["name"], json!("a"), "{e}");
        for project in [json!(5), json!(""), json!(null), json!(["x"])] {
            let e = entry(json!({"pid": me, "project": project}));
            assert!(e["project"].is_null(), "{project}: {e}");
        }
        for bytes in [None, Some(b"not json".to_vec()), Some(b"[1]".to_vec())] {
            let e = held_entry_with(bytes, Path::new("slot-0"), |_| None);
            assert!(e["project"].is_null(), "{e}");
        }
    }

    fn note_of(project: Option<&str>, landing: bool) -> QueueNote {
        QueueNote {
            project: project.map(str::to_string),
            landing,
        }
    }

    fn counts_of(pairs: &[(&str, usize)]) -> HashMap<String, usize> {
        pairs.iter().map(|(p, n)| (p.to_string(), *n)).collect()
    }

    fn notes_of(pairs: &[(&str, QueueNote)]) -> HashMap<String, QueueNote> {
        pairs
            .iter()
            .map(|(name, note)| (name.to_string(), note.clone()))
            .collect()
    }

    /// AC-4 (REQ-9, REQ-10, REQ-8): the runs of a project are counted over the records of the held
    /// slots. A record without a key, with an empty or non-text key, one that is no object, and one
    /// whose recorded holder is dead count for nobody; a record with a key and no pid counts
    /// (nothing says its holder is dead); a landing is a record like any other.
    #[test]
    fn share_ac4_the_count_per_project_skips_runs_without_a_key_and_dead_holders() {
        let me = i64::from(std::process::id());
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let dead = i64::from(child.id());
        child.wait().unwrap();
        let records = vec![
            json!({"pid": me, "project": "a-1"}),
            json!({"pid": me, "project": "a-1", "name": "check-affected"}),
            json!({"pid": me, "project": "b-2"}),
            json!({"pid": me}),
            json!({"pid": me, "project": ""}),
            json!({"pid": me, "project": 5}),
            json!({"pid": dead, "project": "a-1"}),
            json!({"project": "c-3"}),
            json!([1]),
            json!(null),
        ];
        let counts = count_by_project(&records);
        assert_eq!(counts.get("a-1"), Some(&2), "{counts:?}");
        assert_eq!(counts.get("b-2"), Some(&1), "{counts:?}");
        assert_eq!(counts.get("c-3"), Some(&1), "{counts:?}");
        assert_eq!(counts.len(), 3, "{counts:?}");
        assert!(count_by_project(&[]).is_empty());
    }

    /// AC-4 (REQ-9): the cap is met at exactly `project_cap` runs: one below passes, the cap and one
    /// above hold the caller back, and an empty count passes. The cap is 1, 2 and 3 for a machine of
    /// 1, 3 and 5 slots.
    #[test]
    fn share_ac4_a_project_is_held_back_at_the_cap_and_not_one_run_below_it() {
        let note = note_of(Some("p-1"), false);
        for (machine, cap) in [(1usize, 1usize), (3, 2), (5, 3)] {
            assert_eq!(project_cap(machine), cap, "{machine} slots");
            let held = |n: usize| counts_of(&[("p-1", n)]);
            assert!(!project_blocked(Some(&note), &held(cap - 1), cap), "{cap}");
            assert!(project_blocked(Some(&note), &held(cap), cap), "{cap}");
            assert!(project_blocked(Some(&note), &held(cap + 1), cap), "{cap}");
            assert!(
                !project_blocked(Some(&note), &HashMap::new(), cap),
                "an empty count holds nobody back"
            );
            // The runs of another project do not hold this one back.
            let other = counts_of(&[("q-2", cap + 5)]);
            assert!(!project_blocked(Some(&note), &other, cap), "{cap}");
        }
    }

    /// AC-4 (REQ-8, REQ-10, D-5): the landing, a caller without a key, a waiter without a note and a
    /// cap of 0 (the `--short` folder, whose runs are not counted) are never held back, however
    /// many runs the counts show.
    #[test]
    fn share_ac4_the_landing_a_run_without_a_key_and_the_short_folder_are_never_held_back() {
        let full = counts_of(&[("p-1", 9)]);
        assert!(!project_blocked(
            Some(&note_of(Some("p-1"), true)),
            &full,
            2
        ));
        assert!(!project_blocked(Some(&note_of(None, false)), &full, 2));
        assert!(!project_blocked(None, &full, 2));
        assert!(!project_blocked(
            Some(&note_of(Some("p-1"), false)),
            &full,
            0
        ));
        assert_eq!(project_cap(0), 0);
        // The same caller with a key and no landing flag is held back at that count.
        assert!(project_blocked(
            Some(&note_of(Some("p-1"), false)),
            &full,
            2
        ));
    }

    /// AC-4 (REQ-9, REQ-10): in the handout a caller whose project is at the cap gets nothing and is
    /// told so; the same caller as the landing, or without a key, keeps the slots it is offered;
    /// with the cap off (0) the plain handout is unchanged.
    #[test]
    fn share_ac4_a_caller_at_the_cap_is_given_no_slot_and_the_landing_is_given_one() {
        let me = "00000000000000000005-9-3";
        let live = names(&[me]);
        let held = counts_of(&[("p-1", 2)]);
        let lane = notes_of(&[(me, note_of(Some("p-1"), false))]);
        assert_eq!(
            share_out(vec![0, 1], &live, &lane, me, &held, 2),
            Share {
                left: vec![0, 1],
                blocked: true
            }
        );
        let landing = notes_of(&[(me, note_of(Some("p-1"), true))]);
        assert_eq!(
            share_out(vec![0, 1], &live, &landing, me, &held, 2),
            Share {
                left: vec![0, 1],
                blocked: false
            }
        );
        let keyless = notes_of(&[(me, note_of(None, false))]);
        assert!(!share_out(vec![0, 1], &live, &keyless, me, &held, 2).blocked);
        assert!(!share_out(vec![0, 1], &live, &lane, me, &held, 0).blocked);
        // One run below the cap the caller is given its slots.
        let below = counts_of(&[("p-1", 1)]);
        assert!(!share_out(vec![0, 1], &live, &lane, me, &below, 2).blocked);
        // No notes at all: the handout is `my_slots` with nothing held back.
        for free in [vec![0], vec![0, 1], vec![1, 2], vec![]] {
            assert_eq!(
                share_out(free.clone(), &live, &HashMap::new(), me, &held, 2),
                Share {
                    left: my_slots(free, &live, me),
                    blocked: false
                }
            );
        }
    }

    /// AC-5 (REQ-11): an earlier waiter whose project is at the cap is passed over, so the free slot
    /// goes to a later waiter of another project. Without the rule (the plain handout) that waiter
    /// would be given the slot and the later one would get none.
    #[test]
    fn share_ac5_an_earlier_waiter_held_by_its_cap_does_not_take_a_slot_from_another_project() {
        let (earlier, me) = ("00000000000000000001-7-3", "00000000000000000005-9-3");
        let live = names(&[earlier, me]);
        let notes = notes_of(&[
            (earlier, note_of(Some("a-1"), false)),
            (me, note_of(Some("b-2"), false)),
        ]);
        let held = counts_of(&[("a-1", 2)]);
        assert_eq!(
            my_slots(vec![2], &live, me),
            Vec::<usize>::new(),
            "the plain handout gives the slot to the earlier waiter"
        );
        assert_eq!(
            share_out(vec![2], &live, &notes, me, &held, 2),
            Share {
                left: vec![2],
                blocked: false
            }
        );
        // A caller of the blocked project itself is still held back, in the same look.
        let same = notes_of(&[
            (earlier, note_of(Some("a-1"), false)),
            (me, note_of(Some("a-1"), false)),
        ]);
        assert!(share_out(vec![2], &live, &same, me, &held, 2).blocked);
        // Below the cap the earlier waiter is not held back and takes the slot as before.
        let below = counts_of(&[("a-1", 1)]);
        assert_eq!(
            share_out(vec![2], &live, &notes, me, &below, 2).left,
            Vec::<usize>::new()
        );
    }

    /// AC-5 (REQ-9, REQ-11): waiters of one project keep their arrival order. An earlier waiter that
    /// is not held back is given its slot and counts as one more run of its project, so a later
    /// waiter of the same project meets the cap while a later waiter of another project does not;
    /// a landing ahead takes a slot, counts, and is never passed over itself.
    #[test]
    fn share_ac5_an_earlier_waiter_given_a_slot_counts_toward_its_project_cap() {
        let (first, me) = ("00000000000000000001-7-4", "00000000000000000005-9-4");
        let live = names(&[first, me]);
        let held = counts_of(&[("a-1", 1)]);
        // The earlier waiter of a-1 (one run, cap 2) takes slot 3; the later one of a-1 is now at
        // the cap, and the later one of b-2 is not.
        let same = notes_of(&[
            (first, note_of(Some("a-1"), false)),
            (me, note_of(Some("a-1"), false)),
        ]);
        assert_eq!(
            share_out(vec![1, 3], &live, &same, me, &held, 2),
            Share {
                left: vec![1],
                blocked: true
            }
        );
        let other = notes_of(&[
            (first, note_of(Some("a-1"), false)),
            (me, note_of(Some("b-2"), false)),
        ]);
        assert_eq!(
            share_out(vec![1, 3], &live, &other, me, &held, 2),
            Share {
                left: vec![1],
                blocked: false
            }
        );
        // An earlier landing of a-1 is given a slot although a-1 is at the cap, and it counts.
        let at_cap = counts_of(&[("a-1", 2)]);
        let landing = notes_of(&[
            (first, note_of(Some("a-1"), true)),
            (me, note_of(Some("a-1"), false)),
        ]);
        assert_eq!(
            share_out(vec![1, 3], &live, &landing, me, &at_cap, 2),
            Share {
                left: vec![1],
                blocked: true
            }
        );
        // An earlier waiter without a key takes its slot and counts for no project.
        let keyless = notes_of(&[
            (first, note_of(None, false)),
            (me, note_of(Some("a-1"), false)),
        ]);
        assert_eq!(
            share_out(vec![1, 3], &live, &keyless, me, &held, 2),
            Share {
                left: vec![1],
                blocked: false
            }
        );
        // With the cap off (0) nothing is passed over and nobody is held back.
        assert_eq!(
            share_out(vec![1, 3], &live, &same, me, &counts_of(&[("a-1", 9)]), 0),
            Share {
                left: vec![1],
                blocked: false
            }
        );
    }

    /// AC-5 (REQ-11): several earlier waiters: the ones held back by their cap are passed over one
    /// by one, the others are given the highest slot they can use in their arrival order. A waiter
    /// that arrived after the caller is not considered at all.
    #[test]
    fn share_ac5_only_the_earlier_waiters_that_the_cap_holds_back_are_passed_over() {
        let (a1, b1, a2, me, late) = (
            "00000000000000000001-7-4",
            "00000000000000000002-7-4",
            "00000000000000000003-7-4",
            "00000000000000000005-9-4",
            "00000000000000000009-7-4",
        );
        let live = names(&[a1, b1, a2, me, late]);
        let notes = notes_of(&[
            (a1, note_of(Some("a-1"), false)),
            (b1, note_of(Some("b-2"), false)),
            (a2, note_of(Some("a-1"), false)),
            (me, note_of(Some("b-2"), false)),
            (late, note_of(Some("c-3"), false)),
        ]);
        // a-1 is at its cap of 3 (machine 5): both a-1 waiters are passed over; b-2's earlier waiter
        // takes slot 3, and the caller keeps slots 0 to 2.
        let held = counts_of(&[("a-1", 3)]);
        assert_eq!(
            share_out(vec![0, 1, 2, 3], &live, &notes, me, &held, 3),
            Share {
                left: vec![0, 1, 2],
                blocked: false
            }
        );
        // With a-1 one below its cap the first a-1 waiter takes slot 3 and the second a-1 waiter
        // is then at the cap and passed over; b-2's earlier waiter takes slot 2.
        let below = counts_of(&[("a-1", 2)]);
        assert_eq!(
            share_out(vec![0, 1, 2, 3], &live, &notes, me, &below, 3),
            Share {
                left: vec![0, 1],
                blocked: false
            }
        );
    }
}

/// Card C-854 criteria 1 to 4: the `auto` slot count from the machine's size, the load rule's
/// threshold and the limits file keys that switch them on.
#[cfg(test)]
mod auto_tests {
    use super::{
        auto_slots, effective, load_is_over, load_limit, read_limits_file, LimitsFile,
        AUTO_LOAD_PCT, AUTO_MAX_SLOTS, DEFAULT_MAX,
    };

    fn read(text: &str) -> Result<Option<LimitsFile>, String> {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(super::LIMITS_FILE), text).unwrap();
        read_limits_file(d.path())
    }

    #[test]
    fn auto_slots_is_the_smaller_of_cores_and_memory_kept_between_one_and_eight() {
        // (cores, memory GB, slots)
        for (cores, mem, want) in [
            (16, Some(128), 4),
            (8, Some(64), 2),
            (4, Some(128), 1),
            (2, Some(128), 1),
            (0, Some(0), 1),
            (64, Some(512), AUTO_MAX_SLOTS),
            (32, Some(16), 2),
            (16, None, 4),
            (0, None, 1),
            (u64::MAX, None, AUTO_MAX_SLOTS),
        ] {
            assert_eq!(auto_slots(cores, mem), want, "{cores} cores, {mem:?} GB");
        }
    }

    #[test]
    fn the_load_limit_is_the_percent_of_the_cores_and_zero_is_off() {
        assert_eq!(load_limit(16, 150), Some(24.0));
        assert_eq!(load_limit(16, 0), None);
        assert!(load_is_over(Some(24.5), Some(24.0)));
        assert!(!load_is_over(Some(24.0), Some(24.0)));
        assert!(!load_is_over(None, Some(24.0)));
        assert!(!load_is_over(Some(99.0), None));
    }

    #[test]
    fn max_auto_is_read_as_the_machine_sized_count_and_turns_the_load_rule_on() {
        let f = read(r#"{"max":"auto"}"#).unwrap().unwrap();
        assert!(f.auto);
        assert_eq!(f.max, None);
        assert_eq!(f.load_pct(), AUTO_LOAD_PCT);
        let (max, limits, notes) = effective(Some(&f), None, None, None, None);
        assert!((1..=AUTO_MAX_SLOTS).contains(&max), "{max}");
        assert_eq!(limits.machine_max, max);
        assert_eq!(limits.max_load_pct, AUTO_LOAD_PCT);
        assert!(notes.is_empty(), "{notes:?}");
        // The file's own value wins over the auto default, and 0 switches the rule off.
        let pct = |text: &str| {
            let f = read(text).unwrap().unwrap();
            effective(Some(&f), None, None, None, None).1.max_load_pct
        };
        assert_eq!(pct(r#"{"max":"auto","max_load_pct":200}"#), 200);
        assert_eq!(pct(r#"{"max":"auto","max_load_pct":0}"#), 0);
    }

    #[test]
    fn a_number_or_no_file_keeps_todays_count_and_the_load_rule_off() {
        let f = read(r#"{"max":2}"#).unwrap().unwrap();
        assert!(!f.auto);
        let (max, limits, _) = effective(Some(&f), None, None, None, None);
        assert_eq!((max, limits.max_load_pct), (2, 0));
        let (max, limits, _) = effective(None, None, None, None, None);
        assert_eq!((max, limits.max_load_pct), (DEFAULT_MAX, 0));
        // Without a `max` key the default stays, with the rule off.
        let f = read(r#"{"min_free_gb":60}"#).unwrap().unwrap();
        let (max, limits, _) = effective(Some(&f), None, None, None, None);
        assert_eq!((max, limits.max_load_pct), (DEFAULT_MAX, 0));
        // An explicit threshold turns the rule on for a numeric `max` too.
        let f = read(r#"{"max":3,"max_load_pct":120}"#).unwrap().unwrap();
        assert_eq!(
            effective(Some(&f), None, None, None, None).1.max_load_pct,
            120
        );
    }

    #[test]
    fn a_flag_still_only_narrows_an_auto_count() {
        let f = read(r#"{"max":"auto"}"#).unwrap().unwrap();
        let (machine, _, _) = effective(Some(&f), None, None, None, None);
        let (max, _, notes) = effective(Some(&f), Some(machine + 1), None, None, None);
        assert_eq!(max, machine);
        assert_eq!(notes.len(), 1, "{notes:?}");
        let (max, _, notes) = effective(Some(&f), Some(1), None, None, None);
        assert_eq!(max, 1);
        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn a_bad_max_text_or_load_value_is_refused_naming_the_key() {
        for text in [
            r#"{"max":"fast"}"#,
            r#"{"max":"AUTO"}"#,
            r#"{"max":"auto "}"#,
        ] {
            let e = read(text).unwrap_err();
            assert!(e.contains("limits.json"), "{text}: {e}");
        }
        for text in [
            r#"{"max_load_pct":1001}"#,
            r#"{"max_load_pct":-1}"#,
            r#"{"max_load_pct":"high"}"#,
            r#"{"max_load_pct":1.5}"#,
        ] {
            let e = read(text).unwrap_err();
            assert!(e.contains("max_load_pct"), "{text}: {e}");
        }
        // The `auto` flag is not a key of the file.
        assert!(read(r#"{"auto":true}"#).is_err());
        // `max_load_pct` null is not set; 1000 is the largest.
        assert!(read(r#"{"max_load_pct":null}"#).is_ok());
        assert!(read(r#"{"max_load_pct":1000}"#).is_ok());
        // `max` 0 is still refused.
        assert!(read(r#"{"max":0}"#).is_err());
    }
}

/// Card C-841 (C-803 criterion 1): the process-tree rule that lets a caller reuse the slot of an
/// ancestor of its own.
#[cfg(all(test, unix))]
mod reentry_tests {
    use super::{is_ancestor, sys};
    use std::collections::HashMap;

    fn parents(pairs: &[(i64, i64)]) -> impl Fn(i64) -> Option<i64> {
        let map: HashMap<i64, i64> = pairs.iter().copied().collect();
        move |p| map.get(&p).copied()
    }

    #[test]
    fn an_ancestor_is_found_up_the_parent_chain_and_a_stranger_is_not() {
        // The parent of each process, from the leaf 500 up to 100.
        let tree = [(500, 400), (400, 300), (300, 200), (200, 100)];
        for (ancestor, want) in [
            (400, true),
            (300, true),
            (100, true),
            (900, false),
            (500, false),
        ] {
            assert_eq!(
                is_ancestor(ancestor, 500, parents(&tree)),
                want,
                "ancestor {ancestor}"
            );
        }
        // A process is not its own ancestor, and a branch that is not above it is no ancestor.
        assert!(!is_ancestor(500, 500, parents(&tree)));
        assert!(!is_ancestor(600, 500, parents(&[(500, 400), (600, 400)])));
    }

    #[test]
    fn the_climb_ends_at_pid_one_at_an_unreadable_parent_and_at_a_loop() {
        // The climb stops at pid 1 without finding a holder above it.
        assert!(!is_ancestor(300, 500, parents(&[(500, 1), (1, 0)])));
        // A parent that cannot be read ends the climb.
        assert!(!is_ancestor(300, 500, parents(&[(500, 400)])));
        // A chain that loops ends after a bounded number of steps, never hangs.
        assert!(!is_ancestor(300, 500, parents(&[(500, 400), (400, 500)])));
        // A chain longer than the bound is not climbed to its end.
        let deep: Vec<(i64, i64)> = (0..200).map(|i| (1000 + i, 1001 + i)).collect();
        assert!(is_ancestor(1010, 1000, parents(&deep)));
        assert!(!is_ancestor(1150, 1000, parents(&deep)));
    }

    /// The system's parent of this very process is the one `getppid` names.
    #[test]
    fn the_parent_of_this_process_is_read_from_the_system() {
        let me = std::process::id() as libc::pid_t;
        // SAFETY: getppid has no failure mode.
        let parent = unsafe { libc::getppid() };
        assert_eq!(sys::ppid_of(me), Some(parent));
        // A pid that is not running has no parent to read.
        assert_eq!(sys::ppid_of(libc::pid_t::MAX), None);
    }
}

/// Card C-841 (C-803 criteria 3, 6 and 7): the long-wait line, the wait of a queued file, the
/// `stalled` mark and the cap of a short run.
#[cfg(test)]
mod follow_up_tests {
    use super::{long_wait_line, run_limit, STALLED_AFTER_SECS};
    use serde_json::json;
    use std::time::Duration;

    #[cfg(unix)]
    #[test]
    fn a_waiting_files_wait_comes_from_its_arrival_stamp() {
        use super::waiter_wait_secs;
        let now_ns: u128 = 1_800_000_000_000_000_000;
        // A nanosecond stamp (19 digits, zero padded to 20) 90 s ago.
        let ns = format!("{:020}-123-3", now_ns - 90_000_000_000);
        assert_eq!(waiter_wait_secs(&ns, now_ns), Some(90));
        // A microsecond stamp of the front place (16 digits, zero padded) 7 s ago.
        let us = format!("{:020}-123-3", now_ns / 1_000 - 7_000_000);
        assert_eq!(waiter_wait_secs(&us, now_ns), Some(7));
        // A stamp in the future waits zero; a name that does not start with digits has none.
        assert_eq!(
            waiter_wait_secs(&format!("{:020}-1", now_ns + 5_000_000_000), now_ns),
            Some(0)
        );
        for bad in ["", "-1-2", "abc-1-2", "x"] {
            assert_eq!(waiter_wait_secs(bad, now_ns), None, "{bad:?}");
        }
    }

    fn entry(held: u64) -> serde_json::Value {
        json!({
            "name": "agent-aaron",
            "slot": 1,
            "pid": 4242,
            "held_secs": held,
            "command": ["/usr/local/bin/cargo", "test", "--token=hunter2"],
        })
    }

    #[test]
    fn the_long_wait_line_names_the_holder_and_never_its_arguments() {
        let line = long_wait_line(612, &entry(95)).unwrap();
        assert_eq!(
            line,
            "heavy-slot: waited 612s for a slot; the longest holder is agent-aaron in slot 1, held 95s (pid 4242, cargo)"
        );
        assert!(
            !line.contains("hunter2") && !line.contains("test"),
            "{line}"
        );
        // A hold past the stalled mark says so.
        let long = long_wait_line(612, &entry(STALLED_AFTER_SECS)).unwrap();
        assert!(long.ends_with("; it may be stalled"), "{long}");
        assert!(!long_wait_line(612, &entry(STALLED_AFTER_SECS - 1))
            .unwrap()
            .contains("stalled"));
        // A record that lacks what the line names gives none, a command that is not a list a "?".
        for key in ["name", "slot", "pid", "held_secs"] {
            let mut e = entry(95);
            e.as_object_mut().unwrap().remove(key);
            assert_eq!(long_wait_line(612, &e), None, "{key}");
        }
        let mut e = entry(95);
        e["command"] = json!("cargo");
        assert!(long_wait_line(612, &e).unwrap().ends_with("(pid 4242, ?)"));
    }

    /// The `stalled` mark of a held slot's `status` entry: false below the mark, true from it,
    /// false while the hold time is unknown.
    #[cfg(unix)]
    #[test]
    fn a_slot_held_long_is_marked_stalled_in_its_status_entry() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let record = |held: u64| {
            serde_json::to_vec(&json!({
                "name": "x",
                "pid": std::process::id(),
                "started_unix": now - held,
                "command": ["cargo"],
            }))
            .unwrap()
        };
        let slot = std::path::Path::new("slot-0");
        for (held, want) in [
            (0, false),
            (STALLED_AFTER_SECS - 5, false),
            (STALLED_AFTER_SECS + 5, true),
        ] {
            let e = super::sys::held_entry_with(Some(record(held)), slot, |_| None);
            assert_eq!(e["stalled"], json!(want), "held {held}");
        }
        let e = super::sys::held_entry_with(Some(br#"{"name":"x"}"#.to_vec()), slot, |_| None);
        assert_eq!(e["stalled"], json!(false), "{e}");
    }

    #[test]
    fn a_short_run_never_runs_past_its_cap_and_other_runs_keep_their_limit() {
        let (s, cap) = (Duration::from_secs, Some(Duration::from_secs(900)));
        // A run that is not short keeps what it asked for: the default, a number, or none.
        assert_eq!(run_limit(None, None), s(3600));
        assert_eq!(run_limit(Some(s(120)), None), s(120));
        assert_eq!(run_limit(Some(s(0)), None), s(0));
        // A short run ends at the cap when it asked for more, for none, or for nothing in particular.
        assert_eq!(run_limit(None, cap), s(900));
        assert_eq!(run_limit(Some(s(0)), cap), s(900));
        assert_eq!(run_limit(Some(s(7200)), cap), s(900));
        // A shorter wish stays.
        assert_eq!(run_limit(Some(s(60)), cap), s(60));
        assert_eq!(run_limit(Some(s(900)), cap), s(900));
    }
}

/// The pure layer of the card priority of a waiting file: the class a priority gives its name,
/// the readers of that name and of the note, the age step and the card choice. No slot folder is
/// touched here; the slot rules read the same three digit-only name parts as before.
#[cfg(all(test, unix))]
mod priority_tests {
    use super::sys::{my_slots, waiter_max};
    use super::{
        age_cap_of, aged_name, card_rows, class_label, machine_rank, parse_machine,
        parse_queue_note, parse_rank_note, pick_card_rank, priority_class, queue_note,
        queue_note_ranked, rank_from_keys, rank_in_ledger, rank_of_checkout, should_age,
        waiter_class, waiter_pid, waiter_view, waiter_wait_secs, waiting_name, waiting_stamp,
        CardRank, CardRow, QueueNote, RankNote, AGE_CAP_SECS, CLASS_LANDING, CLASS_P0, CLASS_P1,
        CLASS_P2,
    };
    use std::path::Path;

    /// A fixed arrival in nanoseconds (19 digits, as the clock gives it today) and one millisecond.
    const T: u128 = 1_795_747_522_123_456_789;
    const MS: u128 = 1_000_000;

    fn ranked(class: u8, at: u128, pid: u32, end: usize) -> String {
        waiting_name(false, Some(class), at, pid, end)
    }

    fn card(id: u32) -> String {
        format!("C-{id}")
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// A p0 waiter that arrived after a lower-priority one still sorts first, a class keeps the
    /// arrival order inside it, and the landing stays ahead of every class.
    #[test]
    fn u1_a_priority_name_sorts_by_class_then_arrival_and_ahead_of_an_unranked_arrival() {
        // The order of the classes and the free digits 01 to 09 are checked at compile time.
        const {
            assert!(CLASS_LANDING < CLASS_P0 && CLASS_P0 < CLASS_P1 && CLASS_P1 < CLASS_P2);
            assert!(CLASS_P0 > 9);
        }
        let unranked = waiting_name(false, None, T, 7, 2);
        let p2 = ranked(CLASS_P2, T + MS, 8, 2);
        let p1 = ranked(CLASS_P1, T + 2 * MS, 9, 2);
        let p0 = ranked(CLASS_P0, T + 3 * MS, 10, 2);
        let p0_later = ranked(CLASS_P0, T + 4 * MS, 11, 2);
        let landing = waiting_name(true, Some(CLASS_P0), T + 5 * MS, 12, 3);
        // The p0 waiter arrived after the unranked one and still sorts ahead of it.
        assert!(p0 < unranked, "{p0} {unranked}");
        let mut order = vec![
            unranked.clone(),
            p2.clone(),
            p1.clone(),
            p0.clone(),
            p0_later.clone(),
            landing.clone(),
        ];
        order.sort();
        assert_eq!(
            order,
            vec![
                landing.clone(),
                p0.clone(),
                p0_later,
                p1.clone(),
                p2.clone(),
                unranked.clone()
            ]
        );
        // The exact shape: class digits, then the arrival in microseconds, then pid and end.
        assert_eq!(p0, format!("0010{:016}-10-2", (T + 3 * MS) / 1_000));
        assert_eq!(p1, format!("0020{:016}-9-2", (T + 2 * MS) / 1_000));
        assert_eq!(p2, format!("0030{:016}-8-2", (T + MS) / 1_000));
        // The unranked name and the landing name are the names of today.
        assert_eq!(unranked, format!("{T:020}-7-2"));
        assert_eq!(
            landing,
            format!("{:020}-12-3", waiting_stamp(true, T + 5 * MS))
        );
        assert!(landing.starts_with("0000"), "{landing}");
        // An arrival too late for sixteen digits, and a class that is no card priority, give
        // the unranked name; the last microsecond that fits still ranks.
        let limit_ns: u128 = 10_000_000_000_000_000_000;
        assert_eq!(
            waiting_name(false, Some(CLASS_P0), limit_ns, 5, 1),
            format!("{limit_ns:020}-5-1")
        );
        assert_eq!(
            waiting_name(false, Some(CLASS_P0), limit_ns - 1_000, 5, 1),
            "00109999999999999999-5-1"
        );
        for class in [CLASS_LANDING, 5, 40] {
            assert_eq!(
                waiting_name(false, Some(class), T, 5, 1),
                format!("{T:020}-5-1"),
                "class {class}"
            );
        }
    }

    /// The labels of the card priorities, the class digits of a name, and what is no class.
    #[test]
    fn u2_a_label_gives_its_class_and_a_name_gives_its_class_back() {
        for (label, want) in [("p0", CLASS_P0), ("p1", CLASS_P1), ("p2", CLASS_P2)] {
            assert_eq!(priority_class(label), Some(want), "{label}");
            assert_eq!(class_label(want), Some(label), "{want}");
        }
        for label in [
            "p3", "p4", "P0", "p", "", "p00", " p0", "0", "landing", "p-1",
        ] {
            assert_eq!(priority_class(label), None, "{label:?}");
        }
        assert_eq!(class_label(CLASS_LANDING), Some("landing"));
        for class in [1, 5, 9, 11, 40, 255] {
            assert_eq!(class_label(class), None, "{class}");
        }
        // The class a name carries.
        assert_eq!(waiter_class(&ranked(CLASS_P0, T, 1, 2)), Some(CLASS_P0));
        assert_eq!(waiter_class(&ranked(CLASS_P1, T, 1, 2)), Some(CLASS_P1));
        assert_eq!(waiter_class(&ranked(CLASS_P2, T, 1, 2)), Some(CLASS_P2));
        assert_eq!(
            waiter_class(&waiting_name(true, None, T, 1, 2)),
            Some(CLASS_LANDING)
        );
        assert_eq!(
            waiter_class("00000000000000000001-42-3"),
            Some(CLASS_LANDING),
            "an older front name"
        );
        assert_eq!(waiter_class(&waiting_name(false, None, T, 1, 2)), None);
        for bad in [
            "",
            "x",
            "-1-2",
            "0010-1-2",
            "0010179574752212345-1-2",
            "001017957475221234567-1-2",
            "00501795747522123456-1-2",
            "00011795747522123456-1-2",
            "0010179574752212345x-1-2",
            "01795747522123456789-1-2",
        ] {
            assert_eq!(waiter_class(bad), None, "{bad:?}");
        }
    }

    /// The note: today's bytes without a rank, two more keys with one, and readers that tell a
    /// readable note without a rank from one that cannot be read.
    #[test]
    fn u3_a_ranked_note_adds_the_card_and_priority_and_an_unranked_note_is_todays_bytes() {
        let key = Some("moai-adk-abc123");
        for landing in [false, true] {
            assert_eq!(
                queue_note_ranked(key, landing, None),
                queue_note(key, landing)
            );
            assert_eq!(
                queue_note_ranked(None, landing, None),
                queue_note(None, landing)
            );
        }
        for class in [CLASS_P0, CLASS_P1, CLASS_P2] {
            let rank = CardRank {
                card: card(12),
                class,
            };
            let note = queue_note_ranked(key, false, Some(&rank));
            assert!(
                note.ends_with('\n') && note.lines().count() == 1,
                "{note:?}"
            );
            // A reader that knows nothing of the rank reads what it always read.
            assert_eq!(
                parse_queue_note(note.as_bytes()),
                QueueNote {
                    project: key.map(str::to_string),
                    landing: false
                }
            );
            assert_eq!(
                parse_rank_note(note.as_bytes()),
                Some(RankNote {
                    card: Some(card(12)),
                    class: Some(class)
                })
            );
        }
        // A class that is no card priority writes no rank.
        for class in [CLASS_LANDING, 5, 40] {
            let rank = CardRank {
                card: card(1),
                class,
            };
            assert_eq!(
                queue_note_ranked(key, false, Some(&rank)),
                queue_note(key, false),
                "class {class}"
            );
        }
        // A readable note with no rank is a note without a card; an unreadable one is none.
        let plain = Some(RankNote {
            card: None,
            class: None,
        });
        assert_eq!(parse_rank_note(queue_note(key, true).as_bytes()), plain);
        assert_eq!(parse_rank_note(br#"{"card":5,"priority":9}"#), plain);
        assert_eq!(parse_rank_note(br#"{"card":"","priority":"p3"}"#), plain);
        assert_eq!(
            parse_rank_note(br#"{"card":"C-3"}"#),
            Some(RankNote {
                card: Some(card(3)),
                class: None
            })
        );
        for bad in [&b""[..], b"  ", b"not json", b"[]", b"7", b"null"] {
            assert_eq!(parse_rank_note(bad), None, "{bad:?}");
        }
    }

    /// What `status` says of a waiter: the priority from the name, the card from the note, and
    /// whether the waiter was moved up.
    #[test]
    fn u3_the_status_view_reads_the_priority_from_the_name_and_the_card_from_the_note() {
        let unranked = waiting_name(false, None, T, 7, 2);
        let landing = waiting_name(true, None, T, 9, 3);
        let note = |id: u32, class: u8| {
            Some(RankNote {
                card: Some(card(id)),
                class: Some(class),
            })
        };
        let plain = Some(RankNote {
            card: None,
            class: None,
        });
        for (class, label, id) in [
            (CLASS_P0, "p0", 12),
            (CLASS_P1, "p1", 13),
            (CLASS_P2, "p2", 14),
        ] {
            let (priority, reason, aged) =
                waiter_view(&ranked(class, T, 8, 2), note(id, class).as_ref());
            assert_eq!(priority, Some(label));
            assert!(reason.contains(&card(id)), "{reason}");
            assert!(reason.contains(label), "{reason}");
            assert!(!aged, "{label}");
        }
        let (priority, reason, aged) = waiter_view(&unranked, plain.as_ref());
        assert_eq!(priority, None);
        assert!(reason.contains("arrival order"), "{reason}");
        assert!(!aged);
        let (priority, reason, aged) = waiter_view(&landing, plain.as_ref());
        assert_eq!(priority, Some("landing"));
        assert!(reason.contains("landing"), "{reason}");
        assert!(!aged);
        // A waiter moved up: the name says p0, the note says what it was.
        let moved = aged_name(&unranked, T / 1_000).unwrap();
        let (priority, reason, aged) = waiter_view(&moved, plain.as_ref());
        assert_eq!(priority, Some("p0"));
        assert!(reason.contains("age cap"), "{reason}");
        assert!(aged);
        let moved = aged_name(&ranked(CLASS_P2, T, 8, 2), T / 1_000).unwrap();
        let (priority, reason, aged) = waiter_view(&moved, note(30, CLASS_P2).as_ref());
        assert_eq!(priority, Some("p0"));
        assert!(
            reason.contains(&card(30)) && reason.contains("p2") && reason.contains("age cap"),
            "{reason}"
        );
        assert!(aged);
        // A note that cannot be read: the priority still comes from the name, no card, not aged.
        let (priority, reason, aged) = waiter_view(&ranked(CLASS_P0, T, 8, 2), None);
        assert_eq!(priority, Some("p0"));
        assert!(!reason.contains("C-"), "{reason}");
        assert!(!aged);
        assert_eq!(waiter_view(&unranked, None).0, None);
    }

    /// The slot rules read the three digit-only parts of a name as before: the pid, the end, the
    /// handout of slots and the text order of the waiters.
    #[test]
    fn u4_a_priority_name_keeps_the_name_shape_so_the_slot_rules_read_it_unchanged() {
        for (name, pid, end) in [
            (ranked(CLASS_P0, T, 41, 2), 41, 2),
            (ranked(CLASS_P1, T, 42, 3), 42, 3),
            (ranked(CLASS_P2, T, 43, 1), 43, 1),
            (
                aged_name(&waiting_name(false, None, T, 44, 2), T / 1_000).unwrap(),
                44,
                2,
            ),
            (waiting_name(false, None, T, 45, 2), 45, 2),
            (waiting_name(true, None, T, 46, 3), 46, 3),
        ] {
            let parts: Vec<&str> = name.split('-').collect();
            assert_eq!(parts.len(), 3, "{name}");
            assert_eq!(parts[0].len(), 20, "{name}");
            assert!(
                parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())),
                "{name}"
            );
            assert_eq!(waiter_pid(&name), Some(i64::from(pid)), "{name}");
            assert_eq!(waiter_max(&name), Some(end), "{name}");
        }
        // The handout works on the text order: a narrow p0 waiter (`--max 1`) that arrived after
        // an unranked one sorts ahead of it, keeps slot 0 for itself and leaves slot 1.
        let narrow_p0 = ranked(CLASS_P0, T + MS, 7, 1);
        let wide = waiting_name(false, None, T, 8, 2);
        assert!(narrow_p0 < wide);
        let live = names(&[&narrow_p0, &wide]);
        assert_eq!(my_slots(vec![0, 1], &live, &wide), vec![1]);
        assert_eq!(my_slots(vec![0], &live, &narrow_p0), vec![0]);
        // The landing stays ahead of a p0 waiter, so it takes the one free slot first.
        let landing = waiting_name(true, Some(CLASS_P0), T + MS, 9, 3);
        let live = names(&[&landing, &narrow_p0]);
        assert_eq!(my_slots(vec![0], &live, &narrow_p0), Vec::<usize>::new());
        assert_eq!(my_slots(vec![0], &live, &landing), vec![0]);
    }

    /// The age step: the class a waiter takes, what stays of its name, who it passes, and when
    /// it is due.
    #[test]
    fn u5_an_aged_waiter_takes_the_p0_class_with_its_own_arrival_pid_and_end() {
        let us = T / 1_000;
        let unranked = waiting_name(false, None, T, 7, 2);
        assert_eq!(aged_name(&unranked, us), Some(ranked(CLASS_P0, T, 7, 2)));
        for class in [CLASS_P1, CLASS_P2] {
            let name = ranked(class, T, 8, 3);
            assert_eq!(aged_name(&name, us), Some(ranked(CLASS_P0, T, 8, 3)));
        }
        // Behind a p0 waiter that arrived earlier, ahead of one that arrived later and of every
        // unranked waiter, an earlier one included.
        let older = ranked(CLASS_P0, T - MS, 20, 2);
        let newer = ranked(CLASS_P0, T + MS, 21, 2);
        let aged = aged_name(&unranked, us).unwrap();
        assert!(older < aged && aged < newer, "{older} {aged} {newer}");
        assert!(aged < waiting_name(false, None, T - 10 * MS, 22, 2));
        // The landing and a p0 waiter are never touched, and a name that is not a waiter's own
        // gives nothing.
        assert_eq!(aged_name(&ranked(CLASS_P0, T, 7, 2), us), None);
        assert_eq!(aged_name(&waiting_name(true, None, T, 7, 2), us), None);
        for bad in [
            "",
            "abc-1-2",
            "01795747522123456789-7",
            "01795747522123456789-7-2-9",
            "01795747522123456789-x-2",
            "1795747522123456789-7-2",
        ] {
            assert_eq!(aged_name(bad, us), None, "{bad:?}");
        }
        // The arrival must fit sixteen digits: the last one does, the next does not.
        let limit_us: u128 = 10_000_000_000_000_000;
        assert_eq!(aged_name(&unranked, limit_us), None);
        assert_eq!(
            aged_name(&unranked, limit_us - 1),
            Some("00109999999999999999-7-2".to_string())
        );
        // Due at the cap and after it, not one second before; never for the landing or p0.
        const { assert!(AGE_CAP_SECS > 0) };
        for class in [None, Some(CLASS_P1), Some(CLASS_P2)] {
            assert!(
                !should_age(class, AGE_CAP_SECS - 1, AGE_CAP_SECS),
                "{class:?}"
            );
            assert!(should_age(class, AGE_CAP_SECS, AGE_CAP_SECS), "{class:?}");
            assert!(
                should_age(class, AGE_CAP_SECS + 1, AGE_CAP_SECS),
                "{class:?}"
            );
        }
        for class in [Some(CLASS_LANDING), Some(CLASS_P0)] {
            assert!(!should_age(class, u64::MAX, AGE_CAP_SECS), "{class:?}");
        }
        assert!(!should_age(None, 1, 2) && should_age(None, 2, 2) && should_age(None, 0, 0));
    }

    /// The wait of a priority name comes from its own arrival, an aged one from its first.
    #[test]
    fn u5_the_wait_of_a_priority_name_comes_from_its_own_arrival() {
        let now_ns: u128 = 1_800_000_000_000_000_000;
        for class in [CLASS_P0, CLASS_P1, CLASS_P2] {
            let name = ranked(class, now_ns - 7_000_000_000, 1, 2);
            assert_eq!(waiter_wait_secs(&name, now_ns), Some(7), "{name}");
        }
        let first = now_ns - 90_000_000_000;
        let moved = aged_name(&waiting_name(false, None, first, 1, 2), first / 1_000).unwrap();
        assert_eq!(waiter_wait_secs(&moved, now_ns), Some(90), "{moved}");
        assert_eq!(
            waiter_wait_secs(&ranked(CLASS_P0, now_ns + 5_000_000_000, 1, 2), now_ns),
            Some(0)
        );
        // The unranked and the front names are read as before.
        let unranked = waiting_name(false, None, now_ns - 3_000_000_000, 1, 2);
        assert_eq!(waiter_wait_secs(&unranked, now_ns), Some(3));
        let front = waiting_name(true, None, now_ns - 4_000_000_000, 1, 2);
        assert_eq!(waiter_wait_secs(&front, now_ns), Some(4));
    }

    /// The card of a worktree: the best priority among the reservations whose worktree is the
    /// root, however its path is spelled.
    #[test]
    fn u7_the_card_of_a_worktree_is_the_best_priority_among_the_reservations_that_name_it() {
        let d = tempfile::tempdir().unwrap();
        let wt = d.path().join("wt");
        let other = d.path().join("other");
        let sub = wt.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&wt, &link).unwrap();
        let row = |card: i64, priority: &str, at: &Path| CardRow {
            card,
            priority: priority.to_string(),
            worktree: at.to_path_buf(),
        };
        let rows = vec![
            row(12, "p2", &wt),
            row(9, "p1", &wt),
            row(7, "p1", &link),
            row(3, "p0", &other),
            row(4, "p0", &sub),
            row(5, "p0", &d.path().join("gone")),
        ];
        let best_p1 = Some(CardRank {
            card: card(7),
            class: CLASS_P1,
        });
        // The lowest card number of the best priority, found through a link; the card of another
        // worktree, of a folder inside it and of a path that is gone are not its card.
        assert_eq!(pick_card_rank(&rows, &wt), best_p1);
        assert_eq!(pick_card_rank(&rows, &link), best_p1);
        let mut more = rows.clone();
        more.push(row(30, "p0", &wt));
        more.push(row(20, "p0", &link));
        assert_eq!(
            pick_card_rank(&more, &wt),
            Some(CardRank {
                card: card(20),
                class: CLASS_P0
            })
        );
        // Nothing to find.
        assert_eq!(pick_card_rank(&rows, &d.path().join("none")), None);
        assert_eq!(pick_card_rank(&rows[3..], &wt), None);
        assert_eq!(pick_card_rank(&[], &wt), None);
        // The best of the reservations decides: a p3 card, and one whose priority cannot be read,
        // gives no rank, and any p0 to p2 reservation passes them.
        for priority in ["p3", "x", ""] {
            assert_eq!(
                pick_card_rank(&[row(1, priority, &wt)], &wt),
                None,
                "{priority:?}"
            );
            assert_eq!(
                pick_card_rank(&[row(1, priority, &wt), row(2, "p2", &wt)], &wt),
                Some(CardRank {
                    card: card(2),
                    class: CLASS_P2
                }),
                "{priority:?}"
            );
        }
    }

    /// The debug keys of the machine text parse into their own fields, and a key that is unknown,
    /// bare or not a number leaves its field empty.
    #[test]
    fn a1_the_rank_keys_of_the_machine_text_parse() {
        let m = parse_machine(
            "free_gb=9,card=C-12,priority=p0,rank_from=ledger,age_cap_secs=2,long_wait_secs=5",
        );
        assert_eq!(m.card.as_deref(), Some("C-12"));
        assert_eq!(m.priority.as_deref(), Some("p0"));
        assert!(m.rank_from_ledger);
        assert_eq!(m.age_cap_secs, Some(2));
        // The keys that were there before still parse beside the new ones.
        assert_eq!(m.long_wait_secs, Some(5));
        assert_eq!(m.free, Some(9_000_000_000));
        let none = parse_machine("");
        assert!(none.card.is_none() && none.priority.is_none() && none.age_cap_secs.is_none());
        assert!(!none.rank_from_ledger);
        for text in [
            "rank_from=other",
            "rank_from=",
            "rank_from",
            "age_cap_secs=x",
            "age_cap_secs=-1",
            "age_cap_secs=",
            "cardx=C-1",
        ] {
            let m = parse_machine(text);
            assert!(
                !m.rank_from_ledger && m.age_cap_secs.is_none() && m.card.is_none(),
                "{text:?}"
            );
        }
    }

    /// The age cap is the constant unless the injected machine names another.
    #[test]
    fn a2_the_age_cap_is_the_constant_unless_the_machine_names_another() {
        assert_eq!(age_cap_of(None), AGE_CAP_SECS);
        assert_eq!(age_cap_of(Some(&parse_machine(""))), AGE_CAP_SECS);
        assert_eq!(
            age_cap_of(Some(&parse_machine("age_cap_secs=x"))),
            AGE_CAP_SECS
        );
        assert_eq!(age_cap_of(Some(&parse_machine("age_cap_secs=2"))), 2);
        assert_eq!(age_cap_of(Some(&parse_machine("age_cap_secs=0"))), 0);
    }

    /// The rank an injected machine gives needs both keys and a priority that ranks.
    #[test]
    fn a3_the_injected_rank_needs_a_card_and_a_priority_that_ranks() {
        let rank = |card: Option<&str>, priority: Option<&str>| rank_from_keys(card, priority);
        for (label, class) in [("p0", CLASS_P0), ("p1", CLASS_P1), ("p2", CLASS_P2)] {
            assert_eq!(
                rank(Some("C-12"), Some(label)),
                Some(CardRank {
                    card: card(12),
                    class
                }),
                "{label}"
            );
        }
        for (c, p) in [
            (Some("C-12"), Some("p3")),
            (Some("C-12"), Some("")),
            (Some("C-12"), Some("P0")),
            (Some("C-12"), None),
            (None, Some("p0")),
            (Some(""), Some("p0")),
            (None, None),
        ] {
            assert_eq!(rank(c, p), None, "{c:?} {p:?}");
        }
    }

    /// An injected machine never reads the ledger: it answers with its keys, also when it has
    /// none, unless it asks for the real lookup.
    #[test]
    fn a4_an_injected_machine_answers_from_its_keys_unless_it_asks_for_the_ledger() {
        assert_eq!(
            machine_rank(&parse_machine("card=C-5,priority=p1")),
            Some(Some(CardRank {
                card: card(5),
                class: CLASS_P1
            }))
        );
        // Other keys only, or a p3 card: the machine answers, and the answer is no rank.
        assert_eq!(machine_rank(&parse_machine("free_gb=9")), Some(None));
        assert_eq!(machine_rank(&parse_machine("")), Some(None));
        assert_eq!(
            machine_rank(&parse_machine("card=C-5,priority=p3")),
            Some(None)
        );
        // `rank_from=ledger` hands the lookup back, whatever the other keys say.
        assert_eq!(
            machine_rank(&parse_machine("card=C-5,priority=p1,rank_from=ledger")),
            None
        );
        assert_eq!(machine_rank(&parse_machine("rank_from=ledger")), None);
    }

    /// A temporary project folder with a profile named `demo`, and a home with its ledger.
    fn project_with_ledger() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(d.path()).unwrap();
        let project = base.join("project");
        let state = project.join(crate::state_root::MOAI_DIR);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(
            state.join("project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
        )
        .unwrap();
        let home = base.join("home");
        std::fs::create_dir_all(&home).unwrap();
        crate::ledger::register(&home, "demo").unwrap();
        (d, project, home)
    }

    /// Adds a ready card with `priority` and `scope` and takes it for the worktree `wt`; it is the
    /// card number `n` of its ledger.
    fn take_card(project: &Path, home: &Path, n: u32, priority: &str, scope: &str, wt: &Path) {
        let scope = vec![scope.to_string()];
        crate::card::command::add(
            project,
            home,
            &crate::card::command::AddRequest {
                title: "t",
                body: "",
                kind: None,
                priority: Some(priority),
                scope: &scope,
                criteria: &["fixture".to_string()],
                by: None,
            },
        )
        .unwrap();
        let id = card(n);
        crate::card::dispatch::ready(project, home, &id, None).unwrap();
        crate::card::dispatch::take(
            project,
            home,
            &id,
            &crate::card::dispatch::TakeRequest {
                holder: "holder",
                lease_secs: Some(3600),
                scope: &[],
                worktree: Some(&wt.to_string_lossy()),
                branch: None,
                require_approved_spec: false,
                running_dir: None,
            },
        )
        .unwrap();
    }

    /// Without a profile or without a ledger the caller has no rank, and nothing is created on
    /// the way.
    #[test]
    fn a5_a_caller_without_a_profile_or_a_ledger_has_no_rank() {
        let d = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(d.path()).unwrap();
        let home = base.join("home");
        let project = base.join("project");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        // No profile.
        assert_eq!(rank_of_checkout(&home, &project), None);
        // A profile and no ledger.
        let state = project.join(crate::state_root::MOAI_DIR);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(
            state.join("project.yaml"),
            "{\"schema_version\":2,\"project_id\":\"demo\"}\n",
        )
        .unwrap();
        assert_eq!(rank_of_checkout(&home, &project), None);
        assert_eq!(rank_in_ledger(&home, "demo", &project), None);
        // A project id that cannot name a folder.
        assert_eq!(rank_in_ledger(&home, "../x", &project), None);
        // The lookup made neither a ledger nor any folder in the home. (`card_rank` itself starts
        // git to find the root, and a process another test forks at that moment holds the slot
        // locks that tests of this file release by closing; the CLI tests run it.)
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
    }

    /// The real lookup: the held reservation of an active card gives the rank of the worktree it
    /// names, the best priority wins, and a released reservation, a p3 card and another worktree
    /// give none.
    #[test]
    fn a6_the_ledger_lookup_reads_the_held_reservations_of_the_worktree() {
        let (_d, project, home) = project_with_ledger();
        let base = project.parent().unwrap().to_path_buf();
        let (wt1, wt2, wt3) = (base.join("wt1"), base.join("wt2"), base.join("wt3"));
        for wt in [&wt1, &wt2, &wt3] {
            std::fs::create_dir_all(wt).unwrap();
        }
        take_card(&project, &home, 1, "p2", "a/", &wt1);
        take_card(&project, &home, 2, "p0", "b/", &wt2);
        take_card(&project, &home, 3, "p3", "c/", &wt3);
        take_card(&project, &home, 4, "p1", "d/", &wt1);
        // A card held for the project folder itself is found through its profile.
        take_card(&project, &home, 5, "p2", "e/", &project);
        assert_eq!(
            rank_of_checkout(&home, &project),
            Some(CardRank {
                card: card(5),
                class: CLASS_P2
            })
        );
        let at = |wt: &Path| rank_in_ledger(&home, "demo", wt);
        // The better of the two cards that hold the first worktree.
        assert_eq!(
            at(&wt1),
            Some(CardRank {
                card: card(4),
                class: CLASS_P1
            })
        );
        assert_eq!(
            at(&wt2),
            Some(CardRank {
                card: card(2),
                class: CLASS_P0
            })
        );
        // A p3 card has no class; a folder no reservation names has no card.
        assert_eq!(at(&wt3), None);
        assert_eq!(at(&base), None);
        // The rows are the held reservations only.
        let ledger = crate::ledger::open::open_read_only(&home, "demo").unwrap();
        let mut rows = card_rows(ledger.conn()).unwrap();
        rows.sort_by_key(|r| r.card);
        assert_eq!(
            rows.iter()
                .map(|r| (r.card, r.priority.as_str()))
                .collect::<Vec<_>>(),
            vec![(1, "p2"), (2, "p0"), (3, "p3"), (4, "p1"), (5, "p2")]
        );
        assert_eq!(rows[1].worktree, wt2);
        drop(ledger);
        // A reservation that is no longer held gives its worktree no rank; the two kinds of
        // hold that wait for the lane still count.
        let path = crate::ledger::location::ledger_path(&home, "demo").unwrap();
        let conn = rusqlite::Connection::open(&path).unwrap();
        let set = |card: i64, status: &str| {
            conn.execute(
                "UPDATE reservation SET status = ?1 WHERE card_id = ?2",
                rusqlite::params![status, card],
            )
            .unwrap();
        };
        set(2, "released");
        assert_eq!(at(&wt2), None);
        set(2, "expired_candidate");
        assert_eq!(at(&wt2).map(|r| r.class), Some(CLASS_P0));
        set(2, "held_for_review");
        assert_eq!(at(&wt2).map(|r| r.class), Some(CLASS_P0));
        set(2, "reclaimed");
        assert_eq!(at(&wt2), None);
    }

    /// A waiting file moves to its new name with its lock, and only while the name still is the
    /// file the waiter holds: not over an entry that is there, not from a link, a folder or
    /// another file, and not from a name that is gone.
    #[test]
    fn u8_a_waiting_file_is_renamed_with_its_lock_and_only_while_it_is_the_held_file() {
        use super::sys::{is_held_for_test, rename_for_test, RenameError};
        use std::fs::{File, OpenOptions};
        let d = tempfile::tempdir().unwrap();
        let waiting = d.path().join("waiting");
        std::fs::create_dir(&waiting).unwrap();
        let path = |name: &str| waiting.join(name);
        let create = |name: &str| -> File {
            OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(path(name))
                .unwrap()
        };
        let rename = |from: &str, to: &str, held: &File| rename_for_test(&waiting, from, to, held);
        let held_at = |name: &str| is_held_for_test(&waiting, name);

        // The lock goes with the file: another open of the new name finds it held, and the old
        // name is gone. (That closing the file frees the name again is not asserted here: a child
        // that another test forks at that moment holds the lock for a while.)
        let mine = create("a");
        mine.try_lock().unwrap();
        assert_eq!(held_at("a"), Some(true));
        assert_eq!(rename("a", "b", &mine), Ok(()));
        assert_eq!(held_at("b"), Some(true));
        assert_eq!(held_at("a"), None);
        assert!(!path("a").exists() && path("b").exists());

        // A name under which another file was put is refused and left alone; the file the
        // waiter holds, found under the name it was moved to, still moves.
        let mine = create("c");
        mine.try_lock().unwrap();
        std::fs::rename(path("c"), path("kept")).unwrap();
        create("c");
        assert_eq!(rename("c", "d", &mine), Err(RenameError::Replaced));
        assert!(path("c").exists() && !path("d").exists());
        assert_eq!(rename("kept", "d", &mine), Ok(()));
        assert_eq!(held_at("d"), Some(true));

        // A link under the old name is refused, also one that points at the held file, and the
        // link stays.
        let mine = create("t");
        std::os::unix::fs::symlink("t", path("s")).unwrap();
        assert_eq!(rename("s", "u", &mine), Err(RenameError::Replaced));
        assert!(std::fs::symlink_metadata(path("s"))
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(!path("u").exists());
        // A dangling link and a folder are no wait file either.
        std::os::unix::fs::symlink("nowhere", path("dangling")).unwrap();
        assert_eq!(rename("dangling", "u", &mine), Err(RenameError::Replaced));
        std::fs::create_dir(path("dir")).unwrap();
        assert_eq!(rename("dir", "u", &mine), Err(RenameError::Replaced));
        assert!(!path("u").exists());

        // A new name that is taken is refused and neither entry is touched.
        let mine = create("e");
        std::fs::write(path("g"), b"x").unwrap();
        assert_eq!(rename("e", "g", &mine), Err(RenameError::Taken));
        assert!(path("e").exists());
        assert_eq!(std::fs::read(path("g")).unwrap(), b"x");
        // A link in the place of the new name counts as taken too.
        std::os::unix::fs::symlink("nowhere", path("h")).unwrap();
        assert_eq!(rename("e", "h", &mine), Err(RenameError::Taken));
        assert!(path("e").exists());

        // A name that is gone, and names that are not one entry of the folder.
        assert_eq!(rename("missing", "z", &mine), Err(RenameError::Gone));
        for (from, to) in [
            ("a/b", "z"),
            ("e", "x/y"),
            ("", "z"),
            ("e", ""),
            ("..", "z"),
        ] {
            assert_eq!(
                rename(from, to, &mine),
                Err(RenameError::Name),
                "{from:?} {to:?}"
            );
        }
        assert!(path("e").exists());

        // A folder that is a link is not opened, so nothing is renamed behind it.
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&waiting, &link).unwrap();
        assert_eq!(
            rename_for_test(&link, "e", "q", &mine),
            Err(RenameError::Io(std::io::ErrorKind::Other))
        );
        assert!(path("e").exists() && !path("q").exists());
    }

    /// The handout follows the text order of the names: a p0 waiter that arrived later is given
    /// the slot before the unranked ones, and an aged waiter keeps its place behind an older p0
    /// waiter and ahead of a newer one and of every unranked waiter.
    #[test]
    fn u6_the_handout_gives_a_late_p0_waiter_the_slot_first_and_an_aged_waiter_its_place() {
        use super::sys::share_out;
        use std::collections::HashMap;
        // The slots each name of `live` is left with, one free slot or two, no project cap.
        let left = |free: Vec<usize>, live: &[&String], me: &String| -> Vec<usize> {
            let mut sorted: Vec<String> = live.iter().map(|n| n.to_string()).collect();
            sorted.sort();
            share_out(free, &sorted, &HashMap::new(), me, &HashMap::new(), 0).left
        };
        let none = Vec::<usize>::new();

        // A p0 waiter that arrived last, two unranked ones that arrived before it.
        let early = waiting_name(false, None, T - 5 * MS, 6, 2);
        let unranked = waiting_name(false, None, T, 7, 2);
        let late_p0 = ranked(CLASS_P0, T + 3 * MS, 8, 2);
        let live = [&early, &unranked, &late_p0];
        assert!(late_p0 < early && early < unranked, "{late_p0} {early}");
        // One free slot: the late p0 waiter takes it, the unranked ones get none.
        assert_eq!(left(vec![0], &live, &late_p0), vec![0]);
        assert_eq!(left(vec![0], &live, &early), none);
        assert_eq!(left(vec![0], &live, &unranked), none);
        // Two free slots: the p0 waiter takes the top one, the earlier unranked one the other.
        assert_eq!(left(vec![0, 1], &live, &late_p0), vec![0, 1]);
        assert_eq!(left(vec![0, 1], &live, &early), vec![0]);
        assert_eq!(left(vec![0, 1], &live, &unranked), none);

        // An unranked waiter that waited past the cap takes the p0 place with its own arrival.
        let aged = aged_name(&unranked, T / 1_000).unwrap();
        let older_p0 = ranked(CLASS_P0, T - MS, 20, 2);
        let newer_p0 = ranked(CLASS_P0, T + MS, 21, 2);
        assert!(older_p0 < aged && aged < newer_p0 && newer_p0 < early);
        // Before it moved up it sat behind the earlier unranked waiter; moved up, it does not.
        assert_eq!(left(vec![0], &[&early, &unranked], &unranked), none);
        assert_eq!(left(vec![0], &[&early, &aged], &aged), vec![0]);
        assert_eq!(left(vec![0], &[&early, &aged], &early), none);
        // Behind an older p0 waiter, which takes the one slot ...
        let live = [&older_p0, &aged, &newer_p0, &early];
        assert_eq!(left(vec![0], &live, &older_p0), vec![0]);
        assert_eq!(left(vec![0], &live, &aged), none);
        // ... and ahead of a newer p0 waiter and of the unranked one: it is next in line.
        assert_eq!(left(vec![0, 1], &live, &aged), vec![0]);
        assert_eq!(left(vec![0, 1], &live, &newer_p0), none);
        assert_eq!(left(vec![0, 1], &live, &early), none);
        assert_eq!(left(vec![0], &[&aged, &newer_p0, &early], &aged), vec![0]);
        assert_eq!(left(vec![0], &[&aged, &newer_p0, &early], &newer_p0), none);
    }

    /// `status` lists each live waiter with the priority its name carries, the card its note
    /// names, the reason for its place and whether it was moved up; a dead waiter and a file that
    /// is no waiter's own are not listed.
    #[test]
    fn s1_the_waiting_list_names_the_priority_card_reason_and_aged_of_each_live_waiter() {
        use super::sys::waiting_entries;
        use serde_json::Value;
        use std::fs::{File, OpenOptions};
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        let waiting = d.path().join("waiting");
        std::fs::create_dir(&waiting).unwrap();
        // The files stay open to the end, so a locked one stays held.
        let mut open: Vec<File> = Vec::new();
        let mut put = |name: &str, note: &str, locked: bool| {
            let mut f = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(waiting.join(name))
                .unwrap();
            f.write_all(note.as_bytes()).unwrap();
            if locked {
                f.try_lock().unwrap();
            }
            open.push(f);
        };
        let key = Some("proj-1");
        let rank = |id: u32, class: u8| CardRank {
            card: card(id),
            class,
        };
        // A p1 card; an unranked waiter moved up; a p2 card moved up; an unranked waiter whose
        // note cannot be read; the landing.
        let p1 = ranked(CLASS_P1, T, 41, 2);
        put(
            &p1,
            &queue_note_ranked(key, false, Some(&rank(12, CLASS_P1))),
            true,
        );
        let moved = aged_name(&waiting_name(false, None, T, 42, 2), T / 1_000).unwrap();
        put(&moved, &queue_note(key, false), true);
        let moved_p2 = aged_name(&ranked(CLASS_P2, T, 43, 2), T / 1_000).unwrap();
        put(
            &moved_p2,
            &queue_note_ranked(key, false, Some(&rank(30, CLASS_P2))),
            true,
        );
        let unranked = waiting_name(false, None, T, 44, 2);
        put(&unranked, "", true);
        let landing = waiting_name(true, None, T, 45, 3);
        put(&landing, &queue_note(None, true), true);
        // Not listed: a waiter that died (its file is not locked), and a name that is no
        // waiter's own.
        put(&ranked(CLASS_P0, T, 46, 2), "", false);
        put("junk", "", true);

        let list = waiting_entries(d.path(), None);
        let pids: Vec<i64> = list.iter().map(|e| e["pid"].as_i64().unwrap()).collect();
        assert_eq!(pids, vec![45, 42, 43, 41, 44], "{list:?}");
        let at = |pid: i64| list.iter().find(|e| e["pid"] == pid).unwrap().clone();
        let reason = |e: &Value| e["reason"].as_str().unwrap().to_string();
        for e in &list {
            assert!(e["wait_secs"].is_u64(), "{e}");
            assert!(e["reason"].is_string() && e["aged"].is_boolean(), "{e}");
        }
        let e = at(45);
        assert_eq!(e["priority"], "landing", "{e}");
        assert!(
            e["card"].is_null() && e["aged"] == false && e["max"] == 3,
            "{e}"
        );
        assert!(reason(&e).contains("landing"), "{e}");
        let e = at(41);
        assert_eq!(
            (&e["priority"], &e["card"]),
            (&Value::from("p1"), &Value::from(card(12)))
        );
        assert!(e["aged"] == false && e["max"] == 2, "{e}");
        assert!(
            reason(&e).contains(&card(12)) && reason(&e).contains("p1"),
            "{e}"
        );
        // Moved up: its name says p0, its note what it was.
        let e = at(42);
        assert_eq!(e["priority"], "p0", "{e}");
        assert!(e["card"].is_null() && e["aged"] == true, "{e}");
        assert!(reason(&e).contains("age cap"), "{e}");
        let e = at(43);
        assert_eq!(
            (&e["priority"], &e["card"]),
            (&Value::from("p0"), &Value::from(card(30)))
        );
        assert!(e["aged"] == true, "{e}");
        assert!(
            reason(&e).contains(&card(30))
                && reason(&e).contains("p2")
                && reason(&e).contains("age cap"),
            "{e}"
        );
        // An empty note: no card, not moved up; no priority in the name: none, and arrival order.
        let e = at(44);
        assert!(
            e["priority"].is_null() && e["card"].is_null() && e["aged"] == false,
            "{e}"
        );
        assert!(reason(&e).contains("arrival order"), "{e}");
    }
}

/// SPEC-20261219-queue-size-order: the size band inside a class of the waiting name.
#[cfg(all(test, unix))]
mod tests {
    use super::sys::{waiter_max, waiting_entries};
    use super::{
        aged_name, announce_targets, class_with_band, parse_machine, queue_note_ranked,
        request_targets, size_band, take_targets, waiter_band, waiter_class, waiter_pid,
        waiter_wait_secs, waiting_name, CardRank, BAND_EDGES, BAND_UNKNOWN, CLASS_LANDING,
        CLASS_P0, CLASS_P1, CLASS_P2,
    };

    /// A fixed arrival in nanoseconds and one millisecond.
    const T: u128 = 1_795_747_522_123_456_789;
    const MS: u128 = 1_000_000;

    /// The name of a ranked waiter of `class` in size band `band`.
    fn banded(class: u8, band: u8, at: u128, pid: u32) -> String {
        waiting_name(false, Some(class_with_band(class, band)), at, pid, 2)
    }

    /// SPEC-20261219-queue-size-order AC-2 (REQ-3, REQ-4, REQ-5, REQ-7): sorted as text, the
    /// names keep landing < p0 < p1 < p2 < unranked whatever the bands, a smaller band goes first
    /// inside a class whatever the arrival, and one band keeps the arrival order.
    #[test]
    fn size_u1_names_sort_by_class_then_band_then_arrival() {
        // The largest band of a class stays below the smallest band of the next class.
        const {
            assert!(CLASS_P0 + 9 < CLASS_P1 && CLASS_P1 + 9 < CLASS_P2 && CLASS_P2 + 9 < 40);
            assert!(CLASS_LANDING + 9 < CLASS_P0);
        }
        let landing = waiting_name(true, Some(class_with_band(CLASS_P0, 0)), T + 9 * MS, 1, 3);
        let unranked = waiting_name(false, None, T, 2, 2);
        // The arrival order is the reverse of the expected queue order: the later the arrival,
        // the earlier the name must sort, so only the class and the band can decide.
        let mut arrival = T + 20 * MS;
        let mut want = vec![landing.clone()];
        let mut mixed = vec![unranked.clone()];
        for (class, bands) in [
            (CLASS_P0, [0u8, 4, 9]),
            (CLASS_P1, [0, 4, 9]),
            (CLASS_P2, [0, 4, 9]),
        ] {
            for band in bands {
                arrival -= MS;
                let name = banded(
                    class,
                    band,
                    arrival,
                    10 + u32::from(class) + u32::from(band),
                );
                want.push(name.clone());
                mixed.push(name);
            }
        }
        want.push(unranked);
        mixed.push(landing);
        mixed.sort();
        assert_eq!(mixed, want);
        // One band keeps the arrival order, and a smaller band passes an earlier arrival.
        let first = banded(CLASS_P1, 3, T, 31);
        let second = banded(CLASS_P1, 3, T + MS, 32);
        let smaller_later = banded(CLASS_P1, 2, T + 5 * MS, 33);
        let mut v = vec![second.clone(), smaller_later.clone(), first.clone()];
        v.sort();
        assert_eq!(v, vec![smaller_later, first, second]);
        // The class readers see the class under every band, and the band reader the band.
        for (class, label) in [(CLASS_P0, "p0"), (CLASS_P1, "p1"), (CLASS_P2, "p2")] {
            for band in 0..=9u8 {
                let name = banded(class, band, T, 7);
                assert_eq!(
                    waiter_class(&name),
                    Some(class),
                    "{label} band {band}: {name}"
                );
                assert_eq!(
                    waiter_band(&name),
                    Some(band),
                    "{label} band {band}: {name}"
                );
            }
        }
        // The landing and an unranked name have no band; a class value outside p0 to p2 plus a
        // band is no class, so it keeps the unranked name.
        assert_eq!(waiter_band(&waiting_name(true, None, T, 8, 3)), None);
        assert_eq!(waiter_band(&waiting_name(false, None, T, 9, 2)), None);
        for odd in [5u8, 40, 49] {
            let name = waiting_name(false, Some(odd), T, 6, 2);
            assert!(name.starts_with("01"), "{odd}: {name}");
        }
        // An aged waiter takes the p0 place with band 0 and its own first arrival, whatever its
        // class and band was; only a p0 waiter in band 0 is already there and never ages.
        let at_us = T / 1_000;
        let want_aged = format!(
            "{:020}-34-2",
            u128::from(CLASS_P0) * super::ARRIVAL_US_LIMIT + at_us
        );
        for (class, band) in [(CLASS_P1, 0u8), (CLASS_P1, 9), (CLASS_P2, 5), (CLASS_P0, 7)] {
            let name = banded(class, band, T + 3 * MS, 34);
            assert_eq!(
                aged_name(&name, at_us),
                Some(want_aged.clone()),
                "{class} {band}"
            );
        }
        assert_eq!(aged_name(&banded(CLASS_P0, 0, T, 34), at_us), None);
        assert_eq!(aged_name(&waiting_name(true, None, T, 35, 3), at_us), None);
    }

    /// SPEC-20261219-queue-size-order AC-3 (REQ-1, REQ-2): the announced count gives the band of
    /// that one request; a missing count gives the largest band; the band edges are exact.
    #[test]
    fn size_u2_an_announced_count_gives_the_band_and_a_missing_one_the_largest() {
        // No count: the largest band, and no measured count reaches it.
        assert_eq!(size_band(None), BAND_UNKNOWN);
        assert_eq!(BAND_UNKNOWN, 9);
        assert!(size_band(Some(usize::MAX)) < BAND_UNKNOWN);
        assert_eq!(size_band(Some(0)), 0);
        // Every edge: the last count below it stays, the count at it moves up one band.
        let mut last = 0;
        for (i, edge) in BAND_EDGES.iter().enumerate() {
            let below = size_band(Some(edge - 1));
            let at = size_band(Some(*edge));
            assert_eq!((below, at), (i as u8, i as u8 + 1), "edge {edge}");
            assert!(*edge > last, "the edges rise: {edge} after {last}");
            last = *edge;
        }
        // One request: the count is read once; a later request without one finds none.
        assert_eq!(take_targets(), None);
        announce_targets(150);
        assert_eq!(request_targets(), Some(150));
        assert_eq!(request_targets(), None);
        announce_targets(3);
        announce_targets(40);
        assert_eq!(take_targets(), Some(40), "the latest announcement stands");
        assert_eq!(take_targets(), None);
        // `check affected` announces the count of its plan right before it asks for the slot, and
        // the `targets=` word of its summary line is the same number (`sel.rust.len()`).
        let source = include_str!("check_affected.rs");
        let announce = source
            .find("crate::heavy_slot::announce_targets(targets);")
            .expect("hold_slot announces the count");
        let ask = source[announce..]
            .find("crate::heavy_slot::hold_ordered(")
            .expect("the slot is asked after the announcement");
        assert!(ask < 400, "the announcement is the line before the request");
        assert!(source.contains("hold_slot(opts, &out, dir, sel.rust.len())"));
        assert!(source.contains("targets: sel.rust.len(),"));
        // A debug build injects the count through the machine; a bad value is no count.
        assert_eq!(parse_machine("free_gb=1,targets=118").targets, Some(118));
        assert_eq!(parse_machine("free_gb=1,targets=x").targets, None);
        assert_eq!(parse_machine("free_gb=1").targets, None);
    }

    /// SPEC-20261219-queue-size-order AC-6 (REQ-9, REQ-10): `status` shows the band read from the
    /// name beside the priority, and a name with a band keeps the three digit-only parts that the
    /// slot rules and the wait reader take.
    #[test]
    fn size_u3_status_shows_the_band_and_the_name_keeps_its_shape() {
        use serde_json::Value;
        use std::fs::OpenOptions;
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        let waiting = d.path().join("waiting");
        std::fs::create_dir(&waiting).unwrap();
        let mut open = Vec::new();
        let mut put = |name: &str, note: &str| {
            let mut f = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(waiting.join(name))
                .unwrap();
            f.write_all(note.as_bytes()).unwrap();
            f.try_lock().unwrap();
            open.push(f);
        };
        let rank = |class: u8| CardRank {
            card: "C-12".to_string(),
            class,
        };
        let p1_band6 = banded(CLASS_P1, 6, T, 51);
        put(
            &p1_band6,
            &queue_note_ranked(None, false, Some(&rank(CLASS_P1))),
        );
        let p0_unknown = banded(CLASS_P0, 9, T + MS, 52);
        put(
            &p0_unknown,
            &queue_note_ranked(None, false, Some(&rank(CLASS_P0))),
        );
        let unranked = waiting_name(false, None, T, 53, 2);
        put(&unranked, "");
        let landing = waiting_name(true, None, T, 54, 3);
        put(&landing, "");
        let list = waiting_entries(d.path(), None);
        let at = |pid: i64| list.iter().find(|e| e["pid"] == pid).unwrap().clone();
        let e = at(51);
        assert_eq!(
            (&e["priority"], &e["size_band"]),
            (&Value::from("p1"), &Value::from(6)),
            "{e}"
        );
        let e = at(52);
        assert_eq!(
            (&e["priority"], &e["size_band"]),
            (&Value::from("p0"), &Value::from(9)),
            "{e}"
        );
        for pid in [53, 54] {
            let e = at(pid);
            assert!(e["size_band"].is_null(), "no band for pid {pid}: {e}");
        }
        // The shape: 20 digits, the pid and the end, and the readers of the slot rules take it.
        for name in [&p1_band6, &p0_unknown] {
            let parts: Vec<&str> = name.split('-').collect();
            assert_eq!(parts.len(), 3, "{name}");
            assert!(
                parts[0].len() == 20 && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
            );
            assert_eq!(waiter_max(name), Some(2), "{name}");
        }
        assert_eq!(waiter_pid(&p1_band6), Some(51));
        // The wait is read from the arrival digits under every band.
        let now = T + 90_000_000_000;
        for band in 0..=9u8 {
            let name = banded(CLASS_P2, band, T, 55);
            assert_eq!(waiter_wait_secs(&name, now), Some(90), "band {band}");
        }
    }
}

/// SPEC-20261218-batch-slot-idle-release REQ-4, REQ-5, REQ-6: the record states the phase of
/// its holder, a record without one reads as before, and a slot whose holder let it go is no
/// held run although the holder's process lives on.
#[cfg(all(test, unix))]
mod phase_tests {
    use super::sys::held_entry_with;
    use super::{hold_ordered, status, Limits, DEFAULT_LIMITS, PHASE_CHECKING};
    use serde_json::Value;
    use std::path::Path;

    const NO_FLOOR: Limits = Limits {
        min_free_gb: 0,
        ..DEFAULT_LIMITS
    };

    #[test]
    fn a_record_states_its_phase_and_an_old_record_without_one_reads_as_before() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("slots");
        let mut sink = std::io::sink();
        let held = hold_ordered(
            &folder,
            2,
            "lane",
            &["true".into()],
            NO_FLOOR,
            &mut sink,
            false,
        )
        .unwrap();
        let answer = status(&folder).unwrap();
        let entry = &answer["held"][0];
        assert_eq!(
            entry["phase"],
            serde_json::json!(PHASE_CHECKING),
            "{answer}"
        );
        assert_eq!(entry["name"], serde_json::json!("lane"), "{answer}");
        drop(held);
        // An earlier build's record has no phase: the key reads null and nothing else changes.
        let old = held_entry_with(
            Some(br#"{"name":"x","pid":1,"started_unix":1,"kind":"queued"}"#.to_vec()),
            Path::new("slot-0"),
            |_| None,
        );
        assert_eq!(old["phase"], Value::Null, "{old}");
        assert_eq!(old["kind"], serde_json::json!("queued"), "{old}");
    }

    #[test]
    fn status_never_counts_an_ended_check_as_held() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("slots");
        let mut sink = std::io::sink();
        let held = hold_ordered(
            &folder,
            2,
            "batch",
            &["true".into()],
            NO_FLOOR,
            &mut sink,
            true,
        )
        .unwrap();
        assert_eq!(status(&folder).unwrap()["heavy_runs"], serde_json::json!(1));
        // The holder's process (this test) lives on, but its check is over and it gave the slot
        // back: the record file still names this live process, and no run is held.
        drop(held);
        let after = status(&folder).unwrap();
        assert_eq!(after["heavy_runs"], serde_json::json!(0), "{after}");
        assert!(after["held"].as_array().unwrap().is_empty(), "{after}");
    }
}
