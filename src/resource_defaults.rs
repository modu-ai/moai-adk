//! Resource defaults for `/moai project` (SPEC-20261128-resource-defaults, step 1): read what
//! this machine has, and turn those readings into recommended heavy-run settings.
//!
//! Two parts, both free of side effects:
//!
//! - [`read_host`] reads the logical CPUs, the performance and efficiency core counts (macOS
//!   only), the installed memory and the free disk of a folder's file system. Every value is an
//!   `Option`, so "could not read" is never mistaken for a number.
//! - [`plan`] is a pure function from a [`PlanInput`] to a [`Plan`]: for the slot count, the
//!   test threads, the disk floor and the lane count, one [`Recommendation`] each with its value,
//!   basis, [`Label`] and the environment variable that currently overrides it.
//!
//! Only values read from the machine are [`Label::Measured`]; every recommendation is an
//! [`Label::UnverifiedEstimate`], because the formulas were measured on one machine only (D-11).

use crate::heavy_slot;
use serde::Serialize;
use std::path::Path;

/// How far a number can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    /// Read from this machine.
    Measured,
    /// A recommendation: no measurement backs it on other machines.
    UnverifiedEstimate,
}

impl Label {
    /// The word shown to the user and written to JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Label::Measured => "measured",
            Label::UnverifiedEstimate => "unverified_estimate",
        }
    }
}

/// What the machine tells. `None` is "could not read", never zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct HostReading {
    pub logical_cpus: Option<u64>,
    /// macOS only, when `hw.nperflevels` says the CPU has two kinds of core.
    pub performance_cores: Option<u64>,
    /// macOS only, as `performance_cores`.
    pub efficiency_cores: Option<u64>,
    /// Installed memory in whole GB (10^9 bytes, rounded down), as the `auto` slot count reads it.
    pub memory_gb: Option<u64>,
    /// Free space of the project folder's file system in whole GB (10^9 bytes, rounded down), so
    /// that `free < 50` here is the same test as the floor's byte comparison.
    pub free_disk_gb: Option<u64>,
}

/// One row of the measured part of a preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HostRow {
    pub name: &'static str,
    pub value: Option<u64>,
    pub unit: &'static str,
    pub label: Label,
}

/// The slot-count setting the machine file has now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotLimit {
    /// `"max": "auto"`.
    Auto,
    /// `"max": <n>`.
    Fixed(usize),
    /// No file, or a file without `max`: the built-in default applies.
    Unset,
}

/// Everything [`plan`] needs; nothing is read from the system inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanInput {
    pub host: HostReading,
    /// The disk floor in force, in GB: the limits file's `min_free_gb`, else the built-in 50.
    pub disk_floor_gb: u64,
    pub slot_limit: SlotLimit,
    /// Whether this system can run heavy slots at all (not on Windows).
    pub heavy_slots_supported: bool,
    /// Names of the environment variables that are set to a non-empty value.
    pub env_set: Vec<String>,
}

/// One recommended setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Recommendation {
    /// What would be written or shown: `auto`, or a number as text.
    pub value: String,
    /// The number the value comes to on this machine (for `auto`, the slots it gives); `None`
    /// where there is none.
    pub number: Option<u64>,
    /// One short sentence.
    pub basis: String,
    pub label: Label,
    /// The environment variable that currently overrides this setting, if one is set.
    pub overridden_by: Option<String>,
}

/// The four recommendations of a preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub slots: Recommendation,
    pub test_threads: Recommendation,
    pub disk_floor: Recommendation,
    pub lanes: Recommendation,
    /// The variable that overrides cargo's build jobs, when set; build jobs are no entry of a
    /// preview, but a caller who set it should know the slot share does not reach cargo.
    pub build_jobs_overridden_by: Option<String>,
    /// False on a system without heavy slots: the preview then has no apply step.
    pub apply_offered: bool,
    /// Why there is no apply step; `None` when one is offered.
    pub explanation: Option<String>,
}

/// The variables that override the test threads, nextest's first (the order `check affected` asks).
pub const TEST_THREAD_VARS: [&str; 2] = ["NEXTEST_TEST_THREADS", "RUST_TEST_THREADS"];
/// The variable that overrides cargo's build jobs.
pub const BUILD_JOBS_VAR: &str = "CARGO_BUILD_JOBS";

/// The names among those a preview reports that are set to a non-empty value in this process.
pub fn env_set_here() -> Vec<String> {
    TEST_THREAD_VARS
        .iter()
        .chain(std::iter::once(&BUILD_JOBS_VAR))
        .filter(|n| std::env::var_os(n).is_some_and(|v| !v.is_empty()))
        .map(|n| (*n).to_string())
        .collect()
}

/// Whether this system runs heavy slots: they need `flock`, so not Windows.
pub fn heavy_slots_supported() -> bool {
    #[cfg(debug_assertions)]
    if injected_host().is_some_and(|i| i.no_heavy_slots) {
        return false;
    }
    cfg!(unix)
}

/// The disk floor and the slot-count setting a limits file gives (`None`: no file).
pub fn limits_state(file: Option<&heavy_slot::LimitsFile>) -> (u64, SlotLimit) {
    let floor = file
        .and_then(|f| f.min_free_gb)
        .unwrap_or(heavy_slot::DEFAULT_LIMITS.min_free_gb);
    let slots = match file {
        Some(f) if f.auto => SlotLimit::Auto,
        Some(f) => f.max.map_or(SlotLimit::Unset, SlotLimit::Fixed),
        None => SlotLimit::Unset,
    };
    (floor, slots)
}

/// The measured rows of a preview.
pub fn host_rows(host: &HostReading) -> Vec<HostRow> {
    let row = |name, value, unit| HostRow {
        name,
        value,
        unit,
        label: Label::Measured,
    };
    vec![
        row("logical_cpus", host.logical_cpus, "cpus"),
        row("performance_cores", host.performance_cores, "cores"),
        row("efficiency_cores", host.efficiency_cores, "cores"),
        row("memory_gb", host.memory_gb, "GB"),
        row("free_disk_gb", host.free_disk_gb, "GB"),
    ]
}

/// The first of `names` that is among the variables set.
fn overriding(env_set: &[String], names: &[&str]) -> Option<String> {
    names
        .iter()
        .find(|n| env_set.iter().any(|s| s == *n))
        .map(|n| (*n).to_string())
}

/// What could not be read among the CPU count and the memory size, as a clause; `None` when
/// both were read.
fn unreadable_reason(host: &HostReading) -> Option<&'static str> {
    match (host.logical_cpus, host.memory_gb) {
        (Some(_), Some(_)) => None,
        (None, Some(_)) => Some("could not read the CPU count"),
        (Some(_), None) => Some("could not read the memory size"),
        (None, None) => Some("could not read the CPU count and the memory size"),
    }
}

/// The recommendations for `input`.
pub fn plan(input: &PlanInput) -> Plan {
    let host = &input.host;
    let estimate = |value: String, number, basis: String, overridden_by| Recommendation {
        value,
        number,
        basis,
        label: Label::UnverifiedEstimate,
        overridden_by,
    };
    let reason = unreadable_reason(host);
    // What `auto` gives: known only when both the CPUs and the memory were read.
    let auto = match (host.logical_cpus, host.memory_gb) {
        (Some(cpus), Some(mem)) => Some(heavy_slot::auto_slots(cpus, Some(mem)) as u64),
        _ => None,
    };

    let slots = if !input.heavy_slots_supported {
        estimate(
            "none".into(),
            None,
            "this system has no heavy slots, so there is no slot count to set".into(),
            None,
        )
    } else if let (Some(n), None) = (auto, reason) {
        let file = match input.slot_limit {
            SlotLimit::Auto => "the limits file is already `auto`".to_string(),
            SlotLimit::Fixed(m) => format!("the limits file's max is {m}"),
            SlotLimit::Unset => format!(
                "the limits file has no max, so the built-in {} applies",
                heavy_slot::DEFAULT_MAX
            ),
        };
        estimate(
            "auto".into(),
            Some(n),
            format!(
                "`auto` gives min(CPUs / {}, memory GB / {}) kept from 1 to {} = {n} slots here; {file}",
                heavy_slot::AUTO_CORES_PER_RUN,
                heavy_slot::AUTO_GB_PER_RUN,
                heavy_slot::AUTO_MAX_SLOTS
            ),
            None,
        )
    } else {
        estimate(
            "1".into(),
            Some(1),
            format!(
                "{}, so 1 slot is proposed in place of `auto`",
                reason.unwrap_or("could not read the machine")
            ),
            None,
        )
    };

    let cap = heavy_slot::DEFAULT_TEST_THREADS as u64;
    let (threads, threads_basis) = match host.logical_cpus {
        Some(cpus) => (
            cap.min(cpus),
            format!("the smaller of {cap} and the {cpus} logical CPUs"),
        ),
        None => (
            cap,
            format!("could not read the CPU count, so the fixed {cap} that runs today stays"),
        ),
    };
    let test_threads = estimate(
        threads.to_string(),
        Some(threads),
        threads_basis,
        overriding(&input.env_set, &TEST_THREAD_VARS),
    );

    let floor = input.disk_floor_gb;
    let disk_floor = estimate(
        floor.to_string(),
        Some(floor),
        "the floor now in force (the limits file's min_free_gb, else the built-in default); the tool never lowers it".into(),
        None,
    );

    let warn = heavy_slot::WARN_FREE_GB;
    let (lane_count, lane_basis) = match (auto, reason) {
        (Some(n), None) => match host.free_disk_gb {
            None => (1, "the free disk could not be read, so 1 lane".to_string()),
            Some(free) if free < floor => (
                1,
                format!("the free disk, {free} GB, is under the {floor} GB floor, so 1 lane"),
            ),
            Some(free) if free < warn => (
                n.min(2),
                format!("the free disk, {free} GB, is under {warn} GB, so at most 2 lanes"),
            ),
            Some(_) => (
                n,
                format!(
                    "as many lanes as `auto` gives slots ({n}); one lane runs one check at a time"
                ),
            ),
        },
        _ => (
            1,
            format!(
                "{}, so 1 lane is proposed in place of as many as `auto` gives slots",
                reason.unwrap_or("could not read the machine")
            ),
        ),
    };
    let lanes = estimate(lane_count.to_string(), Some(lane_count), lane_basis, None);

    let explanation = (!input.heavy_slots_supported).then(|| {
        "this system has no heavy slots (they need flock, which it does not provide), so the preview offers no apply step".to_string()
    });
    Plan {
        slots,
        test_threads,
        disk_floor,
        lanes,
        build_jobs_overridden_by: overriding(&input.env_set, &[BUILD_JOBS_VAR]),
        apply_offered: input.heavy_slots_supported,
        explanation,
    }
}

/// The performance and efficiency core counts: both `None` unless there are exactly two
/// performance levels, level 0 being the performance cores and level 1 the efficiency cores.
/// `level_cpus(n)` reads `hw.perflevel<n>.logicalcpu`.
pub fn core_kinds(
    nperflevels: Option<u64>,
    level_cpus: impl Fn(u64) -> Option<u64>,
) -> (Option<u64>, Option<u64>) {
    match nperflevels {
        Some(2) => (level_cpus(0), level_cpus(1)),
        _ => (None, None),
    }
}

/// Read this machine. Reads only: no file or folder is made or changed. `folder` is the project
/// folder whose file system's free space is read. A debug build with [`TEST_HOST_VAR`] set
/// returns the injected machine instead.
pub fn read_host(folder: &Path) -> HostReading {
    #[cfg(debug_assertions)]
    if let Some(injected) = injected_host() {
        return injected.host;
    }
    let (performance_cores, efficiency_cores) = sys::core_kinds();
    HostReading {
        logical_cpus: std::thread::available_parallelism()
            .ok()
            .map(|n| n.get() as u64),
        performance_cores,
        efficiency_cores,
        memory_gb: sys::total_memory_gb(),
        free_disk_gb: sys::free_gb(folder),
    }
}

/// The variable a debug build reads in place of the system (never read in a release build).
#[cfg(debug_assertions)]
pub const TEST_HOST_VAR: &str = "MOAI_TEST_HOST";

/// What [`TEST_HOST_VAR`] says.
#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InjectedHost {
    pub host: HostReading,
    pub no_heavy_slots: bool,
}

/// Parse the injected machine: `cpus=<n>,mem_gb=<n>,free_gb=<n>,perf=<n>,eff=<n>` and the bare
/// word `no_heavy_slots`. A missing or unparseable field is "could not read".
#[cfg(debug_assertions)]
pub fn parse_injected_host(text: &str) -> InjectedHost {
    let mut out = InjectedHost::default();
    for part in text.trim().split(',') {
        let part = part.trim();
        if part == "no_heavy_slots" {
            out.no_heavy_slots = true;
            continue;
        }
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let n = value.trim().parse::<u64>().ok();
        match key.trim() {
            "cpus" => out.host.logical_cpus = n,
            "mem_gb" => out.host.memory_gb = n,
            "free_gb" => out.host.free_disk_gb = n,
            "perf" => out.host.performance_cores = n,
            "eff" => out.host.efficiency_cores = n,
            _ => {}
        }
    }
    out
}

/// The machine a debug build is told to have, or `None` when [`TEST_HOST_VAR`] is unset and in
/// every release build, which never reads it.
#[cfg(debug_assertions)]
fn injected_host() -> Option<InjectedHost> {
    std::env::var(TEST_HOST_VAR)
        .ok()
        .map(|text| parse_injected_host(&text))
}

/// The settings a preview can choose; the keys of the files they are saved in.
pub const KEY_SLOTS: &str = "max";
pub const KEY_DISK_FLOOR: &str = "min_free_gb";
pub const KEY_TEST_THREADS: &str = "test_threads";
/// The file beside `limits.json` that holds the test threads only.
pub const RESOURCES_FILE: &str = "resources.json";

/// The slot count a caller chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotsChoice {
    Auto,
    Fixed(u64),
}

/// What the caller chose: the recommended values or their own numbers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    pub slots: Option<SlotsChoice>,
    pub min_free_gb: Option<u64>,
    pub test_threads: Option<u64>,
    /// Keys that may replace a value already in the file.
    pub replace: Vec<String>,
}

impl Choice {
    /// No key is chosen.
    pub fn is_empty(&self) -> bool {
        self.slots.is_none() && self.min_free_gb.is_none() && self.test_threads.is_none()
    }

    /// The recommended values of a preview; empty where the system has no heavy slots.
    pub fn recommended(plan: &Plan) -> Choice {
        if !plan.apply_offered {
            return Choice::default();
        }
        let slots = match plan.slots.value.as_str() {
            "auto" => Some(SlotsChoice::Auto),
            other => other.parse().ok().map(SlotsChoice::Fixed),
        };
        Choice {
            slots,
            min_free_gb: plan.disk_floor.number,
            test_threads: plan.test_threads.number,
            replace: Vec::new(),
        }
    }

    /// `auto` or a whole number from 1.
    pub fn parse_slots(text: &str) -> Result<SlotsChoice, String> {
        if text == "auto" {
            return Ok(SlotsChoice::Auto);
        }
        match text.parse::<u64>() {
            Ok(n) if n >= 1 => Ok(SlotsChoice::Fixed(n)),
            _ => Err(format!(
                "the slot count must be `auto` or a whole number from 1, not `{text}`"
            )),
        }
    }

    /// The choice is well formed: numbers from 1 (a disk floor of 0 is a number the apply
    /// judges), `replace` names only chosen keys.
    pub fn check(&self) -> Result<(), String> {
        if self.slots == Some(SlotsChoice::Fixed(0)) {
            return Err("the slot count must be `auto` or a whole number from 1".into());
        }
        if self.test_threads == Some(0) {
            return Err("the test threads must be a whole number from 1".into());
        }
        let chosen = |key: &str| match key {
            KEY_SLOTS => self.slots.is_some(),
            KEY_DISK_FLOOR => self.min_free_gb.is_some(),
            _ => self.test_threads.is_some(),
        };
        for key in &self.replace {
            if ![KEY_SLOTS, KEY_DISK_FLOOR, KEY_TEST_THREADS].contains(&key.as_str()) {
                return Err(format!(
                    "`--replace {key}`: the keys are {KEY_SLOTS}, {KEY_DISK_FLOOR} and {KEY_TEST_THREADS}"
                ));
            }
            if !chosen(key) {
                return Err(format!(
                    "`--replace {key}` names a key that is not chosen in this request"
                ));
            }
        }
        Ok(())
    }
}

/// A file a preview may read, as it is on disk now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileView {
    Absent,
    Plain {
        bytes: Vec<u8>,
        object: serde_json::Map<String, serde_json::Value>,
    },
    /// Not a plain file, unreadable, too large, or not a JSON object; the text says why.
    Unusable(String),
}

/// Read one settings file without following a link and without creating anything.
pub fn read_json_file(path: &Path) -> FileView {
    use std::io::Read;
    let unusable = |why: String| FileView::Unusable(format!("{}: {why}", path.display()));
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileView::Absent,
        Err(e) => return unusable(e.to_string()),
    };
    if !meta.file_type().is_file() {
        return unusable("not a plain file (symlink, FIFO, device or folder)".into());
    }
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = match open.open(path) {
        Ok(f) => f,
        Err(e) => return unusable(e.to_string()),
    };
    let mut bytes = Vec::new();
    if let Err(e) = file.take(JSON_FILE_MAX_BYTES + 1).read_to_end(&mut bytes) {
        return unusable(e.to_string());
    }
    if bytes.len() as u64 > JSON_FILE_MAX_BYTES {
        return unusable(format!("larger than {JSON_FILE_MAX_BYTES} bytes"));
    }
    match serde_json::from_slice::<serde_json::Value>(&bytes) {
        Ok(serde_json::Value::Object(object)) => FileView::Plain { bytes, object },
        Ok(_) => unusable("not a JSON object".into()),
        Err(e) => unusable(e.to_string()),
    }
}

/// The largest settings file read, as the slot code reads `limits.json`; a bigger one is
/// refused, not cut.
const JSON_FILE_MAX_BYTES: u64 = 4096;

/// What `resources.json` says about the test threads to the heavy run tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedThreads {
    /// A saved whole number from 1.
    Saved(usize),
    /// No file, or a file with no `test_threads` (or a null one): nothing is saved, and nothing
    /// is said about it.
    Absent,
    /// The file is there but cannot be used; the text says why. The tools run as they did
    /// without the file and say that it was not used.
    Unusable(String),
}

/// The saved test threads of an already read `resources.json` at `path`. Pure: the keys it does
/// not know are ignored, and only `test_threads` is looked at.
pub fn saved_test_threads_in(path: &Path, view: &FileView) -> SavedThreads {
    let object = match view {
        FileView::Absent => return SavedThreads::Absent,
        FileView::Unusable(why) => return SavedThreads::Unusable(why.clone()),
        FileView::Plain { object, .. } => object,
    };
    let Some(value) = object.get(KEY_TEST_THREADS).filter(|v| !v.is_null()) else {
        return SavedThreads::Absent;
    };
    match value
        .as_u64()
        .filter(|n| *n >= 1)
        .and_then(|n| usize::try_from(n).ok())
    {
        Some(n) => SavedThreads::Saved(n),
        None => SavedThreads::Unusable(format!(
            "{}: {KEY_TEST_THREADS} must be a whole number from 1, not {value}",
            path.display()
        )),
    }
}

/// The saved test threads of the slot folder `folder`: `<folder>/resources.json`, read without
/// following a link and without creating anything.
pub fn saved_test_threads(folder: &Path) -> SavedThreads {
    let path = folder.join(RESOURCES_FILE);
    saved_test_threads_in(&path, &read_json_file(&path))
}

/// The one line a tool prints on stderr when `resources.json` cannot be used.
pub fn not_used_line(why: &str) -> String {
    format!("heavy-slot: {RESOURCES_FILE} was not used and the test threads stay as before ({why})")
}

/// Whether the caller set a test thread variable: nextest's or libtest's, non-empty. `get` is
/// the environment lookup. A caller's variable always wins over a saved value.
pub fn test_thread_var_set(get: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    TEST_THREAD_VARS
        .iter()
        .any(|name| get(name).is_some_and(|v| !v.is_empty()))
}

/// What an apply decides for one chosen key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The key is not in the file: it would be added.
    Write,
    /// The key is in the file with another value and `--replace` names it.
    Replace,
    /// The value in force is the chosen one: nothing to write.
    Same,
    /// The key is in the file with another value and `--replace` does not name it.
    KeepExisting,
    /// The request is refused.
    Refused,
}

/// One chosen key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyChange {
    pub key: &'static str,
    pub file: &'static str,
    pub path: String,
    /// The value in the file now; `None` when the key is not there.
    pub old: Option<serde_json::Value>,
    /// The value in force now (the file's, else the built-in).
    pub in_force: serde_json::Value,
    pub new: serde_json::Value,
    pub action: Action,
    pub reason: String,
}

/// One file an apply would put in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedWrite {
    pub path: std::path::PathBuf,
    pub bytes: Vec<u8>,
    pub replaces_existing: bool,
}

/// Whether `limits.json` of the earlier folder would be carried into a new file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CarryOver {
    pub earlier_path: Option<std::path::PathBuf>,
    pub would_carry: bool,
    pub keys: Vec<String>,
}

/// The files an apply reads, with where they are and what they hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyInputs {
    pub limits_path: std::path::PathBuf,
    /// The earlier folder's file, when the slot folder is the default one.
    pub earlier_path: Option<std::path::PathBuf>,
    pub resources_path: std::path::PathBuf,
    pub limits: FileView,
    pub earlier: FileView,
    pub resources: FileView,
}

/// What an apply would write for a choice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplyPlan {
    pub changes: Vec<KeyChange>,
    pub writes: Vec<PlannedWrite>,
    pub carry_over: CarryOver,
    /// Why nothing would be written; empty when the request stands.
    pub refusals: Vec<String>,
}

impl ApplyPlan {
    /// Something would be written and nothing refuses it.
    pub fn would_write(&self) -> bool {
        self.refusals.is_empty() && !self.writes.is_empty()
    }
}

/// The plan for `choice` over the files in `inputs`. Pure: nothing is read or written here.
pub fn build_apply_plan(choice: &Choice, inputs: &ApplyInputs) -> ApplyPlan {
    use serde_json::Value;
    let mut plan = ApplyPlan {
        carry_over: CarryOver {
            earlier_path: inputs.earlier_path.clone(),
            ..CarryOver::default()
        },
        ..ApplyPlan::default()
    };
    let limits_chosen = choice.slots.is_some() || choice.min_free_gb.is_some();
    let threads_chosen = choice.test_threads.is_some();

    // The file the limits in force come from: the slot folder's, else the earlier folder's.
    let mut carrying = false;
    let base = match (&inputs.limits, &inputs.earlier) {
        (FileView::Plain { object, .. }, _) => object.clone(),
        (FileView::Absent, FileView::Plain { object, .. }) => {
            carrying = true;
            object.clone()
        }
        (FileView::Absent, FileView::Absent) => serde_json::Map::new(),
        (FileView::Unusable(why), _) | (FileView::Absent, FileView::Unusable(why)) => {
            if limits_chosen {
                plan.refusals.push(format!(
                    "a file this request would use cannot be used: {why}"
                ));
            }
            serde_json::Map::new()
        }
    };
    let resources = match &inputs.resources {
        FileView::Plain { object, .. } => object.clone(),
        FileView::Absent => serde_json::Map::new(),
        FileView::Unusable(why) => {
            if threads_chosen {
                plan.refusals.push(format!(
                    "a file this request would use cannot be used: {why}"
                ));
            }
            serde_json::Map::new()
        }
    };
    if !plan.refusals.is_empty() {
        return plan;
    }
    // A value in the file that is not a whole number from 1 is a file the heavy run tools
    // cannot use either; the request is refused, not repaired.
    let stored = |map: &serde_json::Map<String, Value>, key: &str| match map.get(key) {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.clone()),
    };
    if threads_chosen {
        if let Some(v) = stored(&resources, KEY_TEST_THREADS) {
            if v.as_u64().is_none_or(|n| n == 0) {
                plan.refusals.push(format!(
                    "{}: {KEY_TEST_THREADS} is {v}, not a whole number from 1",
                    inputs.resources_path.display()
                ));
                return plan;
            }
        }
    }

    let decide = |key: &'static str,
                  file: &'static str,
                  path: &Path,
                  old: Option<Value>,
                  in_force: Value,
                  new: Value|
     -> KeyChange {
        let named = choice.replace.iter().any(|r| r == key);
        let (action, reason) = if key == KEY_DISK_FLOOR
            && new
                .as_u64()
                .zip(in_force.as_u64())
                .is_some_and(|(n, f)| n < f)
        {
            (
                Action::Refused,
                format!("{new} GB lowers the disk floor in force ({in_force} GB); the tool never lowers it"),
            )
        } else if new == in_force {
            (Action::Same, "already the value in force".to_string())
        } else if let Some(old) = &old {
            if named {
                (
                    Action::Replace,
                    format!("`--replace {key}` names it; the file has {old}"),
                )
            } else {
                (
                    Action::KeepExisting,
                    format!("the file has {old}; `--replace {key}` would change it"),
                )
            }
        } else {
            (Action::Write, "the key is not in the file".to_string())
        };
        KeyChange {
            key,
            file,
            path: path.display().to_string(),
            old,
            in_force,
            new,
            action,
            reason,
        }
    };

    if let Some(slots) = &choice.slots {
        let old = stored(&base, KEY_SLOTS);
        let in_force = old
            .clone()
            .unwrap_or_else(|| Value::from(heavy_slot::DEFAULT_MAX));
        let new = match slots {
            SlotsChoice::Auto => Value::from("auto"),
            SlotsChoice::Fixed(n) => Value::from(*n),
        };
        plan.changes.push(decide(
            KEY_SLOTS,
            heavy_slot::LIMITS_FILE,
            &inputs.limits_path,
            old,
            in_force,
            new,
        ));
    }
    if let Some(floor) = choice.min_free_gb {
        let old = stored(&base, KEY_DISK_FLOOR);
        let in_force = old
            .clone()
            .filter(|v| v.is_u64())
            .unwrap_or_else(|| Value::from(heavy_slot::DEFAULT_LIMITS.min_free_gb));
        plan.changes.push(decide(
            KEY_DISK_FLOOR,
            heavy_slot::LIMITS_FILE,
            &inputs.limits_path,
            old,
            in_force,
            Value::from(floor),
        ));
    }
    if let Some(threads) = choice.test_threads {
        let old = stored(&resources, KEY_TEST_THREADS);
        let in_force = old
            .clone()
            .unwrap_or_else(|| Value::from(heavy_slot::DEFAULT_TEST_THREADS as u64));
        plan.changes.push(decide(
            KEY_TEST_THREADS,
            RESOURCES_FILE,
            &inputs.resources_path,
            old,
            in_force,
            Value::from(threads),
        ));
    }

    for c in &plan.changes {
        if c.action == Action::Refused {
            plan.refusals.push(format!("{}: {}", c.key, c.reason));
        }
    }
    if !plan.refusals.is_empty() {
        return plan;
    }

    let applied = |file: &str| {
        plan.changes
            .iter()
            .filter(|c| c.file == file && matches!(c.action, Action::Write | Action::Replace))
            .map(|c| (c.key, c.new.clone()))
            .collect::<Vec<_>>()
    };
    let file_bytes = |map: serde_json::Map<String, Value>| {
        let mut bytes = serde_json::to_vec_pretty(&Value::Object(map)).unwrap_or_default();
        bytes.push(b'\n');
        bytes
    };
    let limits_applied = applied(heavy_slot::LIMITS_FILE);
    let resources_applied = applied(RESOURCES_FILE);
    if !limits_applied.is_empty() {
        let mut map = base.clone();
        for (key, value) in limits_applied {
            map.insert(key.to_string(), value);
        }
        if carrying {
            plan.carry_over.would_carry = true;
            plan.carry_over.keys = base.keys().cloned().collect();
        }
        plan.writes.push(PlannedWrite {
            path: inputs.limits_path.clone(),
            bytes: file_bytes(map),
            replaces_existing: matches!(inputs.limits, FileView::Plain { .. }),
        });
    }
    if !resources_applied.is_empty() {
        let mut map = resources.clone();
        for (key, value) in resources_applied {
            map.insert(key.to_string(), value);
        }
        plan.writes.push(PlannedWrite {
            path: inputs.resources_path.clone(),
            bytes: file_bytes(map),
            replaces_existing: matches!(inputs.resources, FileView::Plain { .. }),
        });
    }
    plan
}

/// The digest of a plan: the choice, where each file that is read was read and its bytes now,
/// and the bytes to be written. Never a value that changes from run to run (free disk, load).
/// `None` when the plan refuses.
pub fn plan_digest(choice: &Choice, inputs: &ApplyInputs, plan: &ApplyPlan) -> Option<String> {
    if !plan.refusals.is_empty() {
        return None;
    }
    let slots = match &choice.slots {
        None => "-".to_string(),
        Some(SlotsChoice::Auto) => "auto".to_string(),
        Some(SlotsChoice::Fixed(n)) => n.to_string(),
    };
    let number = |v: Option<u64>| v.map_or("-".to_string(), |n| n.to_string());
    let mut replace = choice.replace.clone();
    replace.sort();
    let mut text = format!(
        "moai-resource-plan/v1\nchoice {KEY_SLOTS}={slots} {KEY_DISK_FLOOR}={} {KEY_TEST_THREADS}={} replace={}\n",
        number(choice.min_free_gb),
        number(choice.test_threads),
        replace.join(",")
    );
    let read = |text: &mut String, role: &str, path: &Path, view: &FileView| {
        let state = match view {
            FileView::Absent => "absent".to_string(),
            FileView::Plain { bytes, .. } => crate::digest(bytes),
            FileView::Unusable(_) => "unusable".to_string(),
        };
        text.push_str(&format!("read {role} {} {state}\n", path.display()));
    };
    if choice.slots.is_some() || choice.min_free_gb.is_some() {
        read(&mut text, "limits", &inputs.limits_path, &inputs.limits);
        if let (FileView::Absent, Some(earlier)) = (&inputs.limits, &inputs.earlier_path) {
            read(&mut text, "earlier_limits", earlier, &inputs.earlier);
        }
    }
    if choice.test_threads.is_some() {
        read(
            &mut text,
            "resources",
            &inputs.resources_path,
            &inputs.resources,
        );
    }
    for w in &plan.writes {
        text.push_str(&format!(
            "write {} {}\n",
            w.path.display(),
            crate::digest(&w.bytes)
        ));
    }
    Some(crate::digest(text.as_bytes()))
}

/// Everything a preview and an apply read the same way: the slot folder, the settings files as
/// they are now, what the heavy runs make of the limits file, and the recommendations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gathered {
    pub dir: std::path::PathBuf,
    pub inputs: ApplyInputs,
    /// Why the heavy runs refuse the limits file (or the earlier folder's, while the slot folder
    /// has none); `None` when they accept it.
    pub problem: Option<String>,
    /// The earlier folder's file was looked at: the slot folder has no `limits.json` of its own
    /// and an earlier folder exists for it.
    pub earlier_read: bool,
    pub plan: Plan,
}

/// Read the settings files and this machine for a project folder. Reads only.
pub fn gather(project: &Path) -> Result<Gathered, String> {
    let dir = heavy_slot::default_dir()?;
    let limits_path = dir.join(heavy_slot::LIMITS_FILE);
    let earlier_path = heavy_slot::earlier_dir(&dir).map(|d| d.join(heavy_slot::LIMITS_FILE));
    let resources_path = dir.join(RESOURCES_FILE);

    // The files, read as they are now; the earlier folder's only while the slot folder has none.
    let mut limits = read_json_file(&limits_path);
    let mut earlier = match (&limits, &earlier_path) {
        (FileView::Absent, Some(p)) => read_json_file(p),
        _ => FileView::Absent,
    };
    let earlier_read = matches!(limits, FileView::Absent) && earlier_path.is_some();
    // What the heavy runs would make of the limits file: a file they refuse is unusable here too.
    let (limits_file, problem) = match heavy_slot::read_limits_file(&dir) {
        Ok(f) => (f, None),
        Err(e) => (None, Some(e)),
    };
    if let Some(why) = &problem {
        if earlier_read {
            earlier = FileView::Unusable(why.clone());
        } else {
            limits = FileView::Unusable(why.clone());
        }
    }
    let resources = read_json_file(&resources_path);

    let host = read_host(project);
    let (disk_floor_gb, slot_limit) = limits_state(limits_file.as_ref());
    let plan = plan(&PlanInput {
        host,
        disk_floor_gb,
        slot_limit,
        heavy_slots_supported: heavy_slots_supported(),
        env_set: env_set_here(),
    });
    Ok(Gathered {
        dir,
        inputs: ApplyInputs {
            limits_path,
            earlier_path,
            resources_path,
            limits,
            earlier,
            resources,
        },
        problem,
        earlier_read,
        plan,
    })
}

impl Choice {
    /// The choice the flags make: `None` when they choose nothing and name nothing to replace.
    /// A choice that cannot work is the error.
    pub fn from_flags(
        recommended: bool,
        slots: Option<&str>,
        min_free_gb: Option<u64>,
        test_threads: Option<u64>,
        replace: &[String],
        plan: &Plan,
    ) -> Result<Option<Choice>, String> {
        let named = slots.is_some()
            || min_free_gb.is_some()
            || test_threads.is_some()
            || !replace.is_empty();
        if !recommended && !named {
            return Ok(None);
        }
        let mut choice = if recommended {
            Choice::recommended(plan)
        } else {
            Choice {
                slots: slots.map(Choice::parse_slots).transpose()?,
                min_free_gb,
                test_threads,
                replace: Vec::new(),
            }
        };
        choice.replace = replace.to_vec();
        choice.check()?;
        Ok(Some(choice))
    }
}

/// One file an apply put in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenFile {
    pub path: std::path::PathBuf,
    /// The file did not exist before.
    pub created: bool,
    /// Where the old bytes were kept; `None` for a new file.
    pub backup: Option<std::path::PathBuf>,
}

/// The names of the files an apply may write, as the files a plan read.
fn read_as<'a>(path: &Path, inputs: &'a ApplyInputs) -> Option<&'a FileView> {
    if path == inputs.limits_path {
        Some(&inputs.limits)
    } else if path == inputs.resources_path {
        Some(&inputs.resources)
    } else {
        None
    }
}

/// Whether the bytes of a settings file the heavy run tools can read: a JSON object under the
/// size cap; for `limits.json` only keys the older builds read (they refuse any other key), and
/// for `resources.json` a `test_threads` that is a whole number from 1. `Err` is the reason.
fn check_new_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() as u64 > JSON_FILE_MAX_BYTES {
        return Err(format!("larger than {JSON_FILE_MAX_BYTES} bytes"));
    }
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let Some(object) = value.as_object() else {
        return Err("not a JSON object".into());
    };
    match path.file_name().and_then(|n| n.to_str()) {
        Some(heavy_slot::LIMITS_FILE) => {
            // `"max": "auto"` is the text the readers take out before they read `max`.
            let mut value = value.clone();
            if object.get(KEY_SLOTS).and_then(|v| v.as_str()) == Some("auto") {
                if let Some(o) = value.as_object_mut() {
                    o.remove(KEY_SLOTS);
                }
            }
            let file: heavy_slot::LimitsFile = serde_json::from_value(value)
                .map_err(|e| format!("older builds refuse it: {e}"))?;
            if file.max == Some(0) {
                return Err("max must be at least 1".into());
            }
        }
        Some(RESOURCES_FILE) => {
            if let Some(v) = object.get(KEY_TEST_THREADS).filter(|v| !v.is_null()) {
                if v.as_u64().is_none_or(|n| n == 0) {
                    return Err(format!(
                        "{KEY_TEST_THREADS} must be a whole number from 1, not {v}"
                    ));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// A path next to `path` for a new file: `<name><tag>`, then `<name><tag>-1`, `-2`, ... , made
/// with exclusive create so that an existing file or link is never taken. It holds `bytes` and
/// the given permissions; a failure while writing removes what was made.
fn create_beside(
    path: &Path,
    tag: &str,
    permissions: Option<&std::fs::Permissions>,
    bytes: &[u8],
) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut counter = 0u32;
    loop {
        let suffix = if counter == 0 {
            String::new()
        } else {
            format!("-{counter}")
        };
        let candidate = path.with_file_name(format!("{name}{tag}{suffix}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                let done = (|| {
                    file.write_all(bytes)?;
                    if let Some(p) = permissions {
                        file.set_permissions(p.clone())?;
                    }
                    file.sync_all()
                })();
                return match done {
                    Ok(()) => Ok(candidate),
                    Err(e) => {
                        let _ = std::fs::remove_file(&candidate);
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && counter < 1000 => {
                counter += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

/// One file of a request, checked and ready.
struct Prepared<'a> {
    write: &'a PlannedWrite,
    /// The bytes and permissions of the file it replaces; `None` for a new file.
    old: Option<(Vec<u8>, std::fs::Permissions)>,
    temp: Option<std::path::PathBuf>,
    backup: Option<std::path::PathBuf>,
}

/// Put the planned files in place, or none of them.
///
/// Before the first byte is written, each file is looked at again without following links and
/// must still be what the plan read (else `changed during apply`), its folder must be a real
/// folder, and its new bytes must be readable by the heavy run tools. Then every new content goes
/// into a temporary file beside its target, which is read back and checked; every file that is
/// replaced is first copied to `<name>.bak-<stamp>` (a counter after the stamp keeps an older
/// backup safe); and only then each temporary file is renamed into place. A failure before the
/// first rename removes the temporary files and changes nothing.
pub fn execute_writes(
    writes: &[PlannedWrite],
    inputs: &ApplyInputs,
    stamp: &str,
) -> Result<Vec<WrittenFile>, String> {
    const NOTHING: &str = "nothing was written";
    let mut prepared: Vec<Prepared> = Vec::new();
    for write in writes {
        let shown = write.path.display();
        let Some(expected) = read_as(&write.path, inputs) else {
            return Err(format!(
                "write blocked: {shown} is not a file this request reads; {NOTHING}"
            ));
        };
        let Some(folder) = write.path.parent() else {
            return Err(format!("write blocked: {shown} has no folder; {NOTHING}"));
        };
        match std::fs::symlink_metadata(folder) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!(
                    "write blocked: the folder {} is a link; replace it with a real folder; {NOTHING}",
                    folder.display()
                ));
            }
            Ok(m) if !m.is_dir() => {
                return Err(format!(
                    "write blocked: {} is not a folder; {NOTHING}",
                    folder.display()
                ));
            }
            _ => {}
        }
        let current = read_json_file(&write.path);
        if &current != expected {
            return Err(format!(
                "changed during apply: {shown} is not as it was when the plan was read; re-preview required; {NOTHING}"
            ));
        }
        if let Err(why) = check_new_bytes(&write.path, &write.bytes) {
            return Err(format!(
                "write blocked: the new bytes of {shown} would not be usable ({why}); {NOTHING}"
            ));
        }
        let old = match current {
            FileView::Plain { bytes, .. } => {
                let permissions = std::fs::symlink_metadata(&write.path)
                    .map_err(|e| format!("{shown}: target metadata unavailable ({e}); {NOTHING}"))?
                    .permissions();
                Some((bytes, permissions))
            }
            _ => None,
        };
        prepared.push(Prepared {
            write,
            old,
            temp: None,
            backup: None,
        });
    }

    let remove_temps = |prepared: &[Prepared]| {
        for p in prepared {
            if let Some(t) = &p.temp {
                let _ = std::fs::remove_file(t);
            }
        }
    };
    for p in &prepared {
        if let Some(folder) = p.write.path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| {
                format!(
                    "target directory unavailable: {} ({e}); {NOTHING}",
                    folder.display()
                )
            })?;
        }
    }
    for i in 0..prepared.len() {
        let write = prepared[i].write;
        let permissions = prepared[i].old.as_ref().map(|(_, p)| p.clone());
        let made = create_beside(
            &write.path,
            &format!(".tmp-{}", std::process::id()),
            permissions.as_ref(),
            &write.bytes,
        )
        .map_err(|e| {
            format!(
                "{}: temporary file refused ({e}); {NOTHING}",
                write.path.display()
            )
        });
        let temp = match made {
            Ok(t) => t,
            Err(e) => {
                remove_temps(&prepared);
                return Err(e);
            }
        };
        prepared[i].temp = Some(temp.clone());
        match read_json_file(&temp) {
            FileView::Plain { bytes, .. } if bytes == write.bytes => {}
            other => {
                remove_temps(&prepared);
                return Err(format!(
                    "{}: temporary file check failed ({other:?}); {NOTHING}",
                    write.path.display()
                ));
            }
        }
    }
    for p in &mut prepared {
        let Some((bytes, permissions)) = &p.old else {
            continue;
        };
        match create_beside(
            &p.write.path,
            &format!(".bak-{stamp}"),
            Some(permissions),
            bytes,
        ) {
            Ok(b) => p.backup = Some(b),
            Err(e) => {
                let shown = p.write.path.display().to_string();
                remove_temps(&prepared);
                return Err(format!("{shown}: backup write failed ({e}); {NOTHING}"));
            }
        }
    }

    let mut done = Vec::new();
    for (i, p) in prepared.iter().enumerate() {
        let temp = p.temp.as_ref().expect("a temporary file was made above");
        if let Err(e) = std::fs::rename(temp, &p.write.path) {
            remove_temps(&prepared[i..]);
            let shown = p.write.path.display();
            return Err(if done.is_empty() {
                format!("{shown}: atomic replace failed ({e}); {NOTHING}")
            } else {
                format!(
                    "partial apply: {} of {} files were put in place; {shown}: atomic replace failed ({e}); the backups are listed in the folder",
                    done.len(),
                    prepared.len()
                )
            });
        }
        done.push(WrittenFile {
            path: p.write.path.clone(),
            created: p.old.is_none(),
            backup: p.backup.clone(),
        });
    }
    Ok(done)
}

/// The system readings. Same sources and units as the slot code's own readers in
/// `heavy_slot` (`statvfs` for the free space, `hw.memsize` or `MemTotal` for the memory, in
/// decimal GB rounded down), which are private to that file.
#[cfg(not(unix))]
mod sys {
    use std::path::Path;

    pub fn free_gb(_folder: &Path) -> Option<u64> {
        None
    }
    pub fn total_memory_gb() -> Option<u64> {
        None
    }
    pub fn core_kinds() -> (Option<u64>, Option<u64>) {
        (None, None)
    }
}

#[cfg(unix)]
mod sys {
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    /// Free space for an unprivileged user, in whole GB (10^9 bytes, rounded down).
    pub fn free_gb(folder: &Path) -> Option<u64> {
        let c = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
        // SAFETY: statvfs fills the zeroed struct for a NUL-terminated path.
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::statvfs(c.as_ptr(), &mut s) };
        #[allow(clippy::unnecessary_cast)]
        (rc == 0).then(|| (s.f_bavail as u64).saturating_mul(s.f_frsize as u64) / 1_000_000_000)
    }

    /// The installed memory in whole GB (10^9 bytes, rounded down).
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
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = text
            .lines()
            .find_map(|l| l.strip_prefix("MemTotal:"))
            .and_then(|r| r.trim().trim_end_matches("kB").trim().parse().ok())?;
        Some(kb.saturating_mul(1024) / 1_000_000_000)
    }

    /// One `int` sysctl value, `None` when the key is unknown or not an int.
    #[cfg(target_os = "macos")]
    fn sysctl_int(name: &str) -> Option<u64> {
        let name = std::ffi::CString::new(name).ok()?;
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

    /// macOS: `hw.nperflevels` and `hw.perflevel<n>.logicalcpu`.
    #[cfg(target_os = "macos")]
    pub fn core_kinds() -> (Option<u64>, Option<u64>) {
        super::core_kinds(sysctl_int("hw.nperflevels"), |n| {
            sysctl_int(&format!("hw.perflevel{n}.logicalcpu"))
        })
    }

    /// Other systems do not tell the core kinds.
    #[cfg(not(target_os = "macos"))]
    pub fn core_kinds() -> (Option<u64>, Option<u64>) {
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(cpus: Option<u64>, mem_gb: Option<u64>, free_gb: Option<u64>) -> PlanInput {
        PlanInput {
            host: HostReading {
                logical_cpus: cpus,
                memory_gb: mem_gb,
                free_disk_gb: free_gb,
                ..HostReading::default()
            },
            disk_floor_gb: heavy_slot::DEFAULT_LIMITS.min_free_gb,
            slot_limit: SlotLimit::Unset,
            heavy_slots_supported: true,
            env_set: Vec::new(),
        }
    }

    fn numbers(p: &Plan) -> (Option<u64>, Option<u64>, Option<u64>) {
        (p.slots.number, p.test_threads.number, p.lanes.number)
    }

    #[test]
    fn rd_low_spec_gives_one_slot_two_threads_one_lane() {
        let p = plan(&input(Some(2), Some(8), Some(500)));
        assert_eq!(p.slots.value, "auto");
        assert_eq!(numbers(&p), (Some(1), Some(2), Some(1)));
    }

    #[test]
    fn rd_high_spec_gives_eight_slots_four_threads_eight_lanes() {
        let p = plan(&input(Some(64), Some(512), Some(2000)));
        assert_eq!(numbers(&p), (Some(8), Some(4), Some(8)));
    }

    #[test]
    fn rd_mid_spec_gives_four_slots_four_threads_four_lanes() {
        let p = plan(&input(Some(16), Some(128), Some(1000)));
        assert_eq!(numbers(&p), (Some(4), Some(4), Some(4)));
    }

    #[test]
    fn rd_slots_number_is_what_auto_gives() {
        for (cpus, mem) in [(2, 8), (4, 4), (16, 128), (16, 16), (64, 512), (1, 1)] {
            let p = plan(&input(Some(cpus), Some(mem), Some(1000)));
            assert_eq!(
                p.slots.number,
                Some(heavy_slot::auto_slots(cpus, Some(mem)) as u64),
                "{cpus} cpus {mem} GB"
            );
            assert_eq!(p.slots.value, "auto");
        }
    }

    #[test]
    fn rd_test_threads_are_the_smaller_of_four_and_the_cpus() {
        for (cpus, want) in [(1, 1), (3, 3), (4, 4), (5, 4), (128, 4)] {
            let p = plan(&input(Some(cpus), Some(64), Some(1000)));
            assert_eq!(p.test_threads.number, Some(want), "{cpus} cpus");
            assert_eq!(p.test_threads.value, want.to_string());
        }
    }

    #[test]
    fn rd_lanes_follow_the_four_free_disk_bands() {
        // 16 cores and 128 GB: `auto` gives 4 slots. Floor is 50 GB, the warning mark 100 GB.
        let lanes = |free| plan(&input(Some(16), Some(128), free)).lanes.number;
        assert_eq!(lanes(Some(1000)), Some(4));
        assert_eq!(
            lanes(Some(100)),
            Some(4),
            "100 GB is the last value of the open band"
        );
        assert_eq!(lanes(Some(99)), Some(2), "99 GB is under 100 GB");
        assert_eq!(
            lanes(Some(50)),
            Some(2),
            "50 GB equals the floor, not under it"
        );
        assert_eq!(lanes(Some(49)), Some(1), "49 GB is under the floor");
        assert_eq!(lanes(Some(0)), Some(1));
        assert_eq!(lanes(None), Some(1), "an unreadable disk gives one lane");
    }

    #[test]
    fn rd_the_disk_band_never_raises_the_lanes() {
        // 2 slots by `auto` and 99 GB free: the cap of 2 is not a floor of 2.
        let p = plan(&input(Some(8), Some(64), Some(99)));
        assert_eq!(p.slots.number, Some(2));
        assert_eq!(p.lanes.number, Some(2));
        let p = plan(&input(Some(2), Some(8), Some(99)));
        assert_eq!(p.slots.number, Some(1));
        assert_eq!(p.lanes.number, Some(1));
    }

    #[test]
    fn rd_a_higher_floor_moves_the_lane_bands() {
        let mut i = input(Some(16), Some(128), Some(120));
        i.disk_floor_gb = 150;
        assert_eq!(
            plan(&i).lanes.number,
            Some(1),
            "120 GB is under a 150 GB floor"
        );
    }

    #[test]
    fn rd_disk_floor_is_the_floor_in_force() {
        let mut i = input(Some(16), Some(128), Some(1000));
        i.disk_floor_gb = 80;
        let p = plan(&i);
        assert_eq!(p.disk_floor.value, "80");
        assert_eq!(p.disk_floor.number, Some(80));
        assert!(!p.disk_floor.basis.is_empty());
    }

    #[test]
    fn rd_a_recommendation_is_never_labelled_measured() {
        let inputs = [
            input(Some(2), Some(8), Some(500)),
            input(Some(64), Some(512), Some(2000)),
            input(None, None, None),
            input(Some(16), None, Some(10)),
            PlanInput {
                heavy_slots_supported: false,
                ..input(Some(16), Some(128), Some(1000))
            },
        ];
        for i in &inputs {
            let p = plan(i);
            for (name, r) in [
                ("slots", &p.slots),
                ("test_threads", &p.test_threads),
                ("disk_floor", &p.disk_floor),
                ("lanes", &p.lanes),
            ] {
                assert_eq!(r.label, Label::UnverifiedEstimate, "{name} of {i:?}");
                assert!(!r.basis.is_empty(), "{name} has a basis");
            }
        }
    }

    #[test]
    fn rd_labels_print_as_the_two_words() {
        assert_eq!(Label::Measured.as_str(), "measured");
        assert_eq!(Label::UnverifiedEstimate.as_str(), "unverified_estimate");
        assert_eq!(
            serde_json::to_string(&Label::Measured).unwrap(),
            "\"measured\""
        );
        assert_eq!(
            serde_json::to_string(&Label::UnverifiedEstimate).unwrap(),
            "\"unverified_estimate\""
        );
    }

    #[test]
    fn rd_host_rows_are_measured_and_keep_unreadable_as_none() {
        let host = HostReading {
            logical_cpus: Some(16),
            performance_cores: Some(12),
            efficiency_cores: None,
            memory_gb: Some(128),
            free_disk_gb: None,
        };
        let rows = host_rows(&host);
        assert!(rows.iter().all(|r| r.label == Label::Measured));
        let value = |name: &str| rows.iter().find(|r| r.name == name).map(|r| r.value);
        assert_eq!(value("logical_cpus"), Some(Some(16)));
        assert_eq!(value("performance_cores"), Some(Some(12)));
        assert_eq!(value("efficiency_cores"), Some(None));
        assert_eq!(value("memory_gb"), Some(Some(128)));
        assert_eq!(value("free_disk_gb"), Some(None));
    }

    #[test]
    fn rd_an_override_variable_name_is_reported_only_when_set() {
        let plain = plan(&input(Some(16), Some(128), Some(1000)));
        assert_eq!(plain.test_threads.overridden_by, None);
        assert_eq!(plain.build_jobs_overridden_by, None);
        assert_eq!(plain.slots.overridden_by, None);

        let mut i = input(Some(16), Some(128), Some(1000));
        i.env_set = vec!["RUST_TEST_THREADS".into(), "CARGO_BUILD_JOBS".into()];
        let p = plan(&i);
        assert_eq!(
            p.test_threads.overridden_by.as_deref(),
            Some("RUST_TEST_THREADS")
        );
        assert_eq!(
            p.build_jobs_overridden_by.as_deref(),
            Some("CARGO_BUILD_JOBS")
        );

        i.env_set = vec!["RUST_TEST_THREADS".into(), "NEXTEST_TEST_THREADS".into()];
        assert_eq!(
            plan(&i).test_threads.overridden_by.as_deref(),
            Some("NEXTEST_TEST_THREADS"),
            "nextest's variable is asked first"
        );

        i.env_set = vec!["HOME".into(), "PATH".into()];
        assert_eq!(
            plan(&i).test_threads.overridden_by,
            None,
            "other names do not override"
        );
    }

    #[test]
    fn rd_slot_basis_names_the_setting_in_the_file() {
        let mut i = input(Some(16), Some(128), Some(1000));
        i.slot_limit = SlotLimit::Fixed(2);
        assert!(
            plan(&i).slots.basis.contains("max is 2"),
            "{}",
            plan(&i).slots.basis
        );
        i.slot_limit = SlotLimit::Auto;
        assert!(plan(&i).slots.basis.contains("already `auto`"));
        i.slot_limit = SlotLimit::Unset;
        assert!(plan(&i).slots.basis.contains("no max"));
    }

    #[test]
    fn rd_limits_state_reads_the_floor_and_the_slot_setting() {
        assert_eq!(
            limits_state(None),
            (heavy_slot::DEFAULT_LIMITS.min_free_gb, SlotLimit::Unset)
        );
        let empty = heavy_slot::LimitsFile::default();
        assert_eq!(limits_state(Some(&empty)), (50, SlotLimit::Unset));
        let file = heavy_slot::LimitsFile {
            max: Some(2),
            min_free_gb: Some(80),
            ..heavy_slot::LimitsFile::default()
        };
        assert_eq!(limits_state(Some(&file)), (80, SlotLimit::Fixed(2)));
        let auto = heavy_slot::LimitsFile {
            auto: true,
            ..heavy_slot::LimitsFile::default()
        };
        assert_eq!(limits_state(Some(&auto)), (50, SlotLimit::Auto));
    }

    #[test]
    fn rd_core_kinds_need_exactly_two_levels() {
        let cpus = |n: u64| match n {
            0 => Some(12),
            1 => Some(4),
            _ => None,
        };
        assert_eq!(core_kinds(Some(2), cpus), (Some(12), Some(4)));
        assert_eq!(
            core_kinds(Some(1), cpus),
            (None, None),
            "one kind: nothing to tell apart"
        );
        assert_eq!(core_kinds(Some(3), cpus), (None, None));
        assert_eq!(core_kinds(Some(0), cpus), (None, None));
        assert_eq!(
            core_kinds(None, cpus),
            (None, None),
            "the key is unreadable"
        );
        assert_eq!(
            core_kinds(Some(2), |_| None),
            (None, None),
            "the counts are unreadable"
        );
        assert_eq!(
            core_kinds(Some(2), |n| (n == 0).then_some(8)),
            (Some(8), None),
            "each count stands alone"
        );
    }

    #[test]
    fn rd_read_host_reads_this_machine_and_writes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let host = read_host(d.path());
        assert!(host.logical_cpus.is_some_and(|n| n >= 1), "{host:?}");
        #[cfg(unix)]
        {
            assert!(host.free_disk_gb.is_some(), "{host:?}");
            assert!(host.memory_gb.is_some_and(|g| g >= 1), "{host:?}");
        }
        assert_eq!(
            std::fs::read_dir(d.path()).unwrap().count(),
            0,
            "nothing was created"
        );
        // A folder that does not exist has no free space to read; the other values stand.
        let gone = d.path().join("missing");
        let host = read_host(&gone);
        assert_eq!(host.free_disk_gb, None);
        assert!(host.logical_cpus.is_some());
        assert!(!gone.exists(), "reading made no folder");
    }

    #[test]
    fn res_ac3_unreadable_cpu_gives_one_slot_and_one_lane_with_a_reason() {
        let p = plan(&input(None, Some(128), Some(1000)));
        for (name, r) in [("slots", &p.slots), ("lanes", &p.lanes)] {
            assert_eq!(r.number, Some(1), "{name}");
            assert_eq!(r.value, "1", "{name} is a number, not `auto`");
            assert!(r.basis.contains("could not read"), "{name}: {}", r.basis);
            assert!(r.basis.contains("CPU"), "{name}: {}", r.basis);
        }
    }

    #[test]
    fn res_ac3_unreadable_memory_gives_one_slot_and_one_lane_with_a_reason() {
        let p = plan(&input(Some(64), None, Some(1000)));
        for (name, r) in [("slots", &p.slots), ("lanes", &p.lanes)] {
            assert_eq!(r.number, Some(1), "{name}");
            assert_eq!(r.value, "1", "{name}");
            assert!(r.basis.contains("could not read"), "{name}: {}", r.basis);
            assert!(r.basis.contains("memory"), "{name}: {}", r.basis);
        }
    }

    #[test]
    fn res_ac3_unreadable_cpu_and_memory_name_both_in_the_reason() {
        let p = plan(&input(None, None, None));
        assert_eq!(numbers(&p).0, Some(1));
        assert_eq!(numbers(&p).2, Some(1));
        assert!(p.slots.basis.contains("CPU") && p.slots.basis.contains("memory"));
    }

    #[test]
    fn res_ac3_a_readable_machine_gets_auto_and_no_reason() {
        let p = plan(&input(Some(8), Some(64), Some(1000)));
        assert_eq!(p.slots.value, "auto");
        assert!(
            !p.slots.basis.contains("could not read"),
            "{}",
            p.slots.basis
        );
        assert!(p.explanation.is_none() && p.apply_offered);
    }

    #[test]
    fn res_ac3_a_system_without_heavy_slots_gets_an_explanation_and_no_apply_step() {
        let mut i = input(Some(16), Some(128), Some(1000));
        i.heavy_slots_supported = false;
        let p = plan(&i);
        assert!(!p.apply_offered);
        let why = p.explanation.expect("an explanation");
        assert!(why.contains("heavy slot"), "{why}");
        assert!(
            p.slots.basis.contains("no heavy slots"),
            "{}",
            p.slots.basis
        );
        assert_ne!(
            p.slots.value, "auto",
            "nothing to recommend for the slot count"
        );
    }

    #[test]
    fn res_ac3_a_system_with_heavy_slots_offers_the_apply_step() {
        let p = plan(&input(Some(16), Some(128), Some(1000)));
        assert!(p.apply_offered);
        assert_eq!(p.explanation, None);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn rd_injected_host_reads_each_field() {
        let i = parse_injected_host("cpus=2,mem_gb=8,free_gb=500,perf=1,eff=1");
        assert_eq!(
            i.host,
            HostReading {
                logical_cpus: Some(2),
                performance_cores: Some(1),
                efficiency_cores: Some(1),
                memory_gb: Some(8),
                free_disk_gb: Some(500),
            }
        );
        assert!(!i.no_heavy_slots);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn rd_injected_host_missing_or_bad_field_is_unreadable() {
        let i = parse_injected_host("cpus=4");
        assert_eq!(i.host.logical_cpus, Some(4));
        assert_eq!(i.host.memory_gb, None);
        assert_eq!(i.host.free_disk_gb, None);
        let i = parse_injected_host("cpus=x,mem_gb=-1,free_gb=,unknown=3,junk");
        assert_eq!(i.host, HostReading::default());
        assert_eq!(parse_injected_host("").host, HostReading::default());
    }

    #[cfg(debug_assertions)]
    #[test]
    fn rd_injected_host_has_a_no_heavy_slots_switch() {
        assert!(parse_injected_host("cpus=4,no_heavy_slots").no_heavy_slots);
        assert!(parse_injected_host("no_heavy_slots").no_heavy_slots);
        assert!(!parse_injected_host("cpus=4").no_heavy_slots);
    }

    fn object(json: &str) -> serde_json::Map<String, serde_json::Value> {
        serde_json::from_str::<serde_json::Value>(json)
            .unwrap()
            .as_object()
            .unwrap()
            .clone()
    }

    fn plain(json: &str) -> FileView {
        FileView::Plain {
            bytes: json.as_bytes().to_vec(),
            object: object(json),
        }
    }

    fn files(limits: FileView, earlier: FileView, resources: FileView) -> ApplyInputs {
        ApplyInputs {
            limits_path: "/slots/limits.json".into(),
            earlier_path: Some("/earlier/limits.json".into()),
            resources_path: "/slots/resources.json".into(),
            limits,
            earlier,
            resources,
        }
    }

    fn bare() -> ApplyInputs {
        files(FileView::Absent, FileView::Absent, FileView::Absent)
    }

    fn action_of(p: &ApplyPlan, key: &str) -> Action {
        p.changes
            .iter()
            .find(|c| c.key == key)
            .unwrap_or_else(|| panic!("no change for {key}: {p:?}"))
            .action
    }

    fn written(p: &ApplyPlan, path: &str) -> Option<serde_json::Value> {
        p.writes
            .iter()
            .find(|w| w.path == Path::new(path))
            .map(|w| serde_json::from_slice(&w.bytes).unwrap())
    }

    fn all_three() -> Choice {
        Choice {
            slots: Some(SlotsChoice::Auto),
            min_free_gb: Some(60),
            test_threads: Some(2),
            replace: Vec::new(),
        }
    }

    #[test]
    fn rd_apply_writes_only_the_keys_that_differ_from_the_values_in_force() {
        // In force with no files: max 3 (built-in), min_free_gb 50, test_threads 4.
        let choice = Choice {
            slots: Some(SlotsChoice::Auto),
            min_free_gb: Some(heavy_slot::DEFAULT_LIMITS.min_free_gb),
            test_threads: Some(heavy_slot::DEFAULT_TEST_THREADS as u64),
            replace: Vec::new(),
        };
        let p = build_apply_plan(&choice, &bare());
        assert_eq!(action_of(&p, KEY_SLOTS), Action::Write);
        assert_eq!(action_of(&p, KEY_DISK_FLOOR), Action::Same);
        assert_eq!(action_of(&p, KEY_TEST_THREADS), Action::Same);
        assert_eq!(p.writes.len(), 1, "{p:?}");
        assert_eq!(
            written(&p, "/slots/limits.json"),
            Some(serde_json::json!({"max": "auto"}))
        );
        assert!(p.refusals.is_empty());
        assert!(p.would_write());
    }

    #[test]
    fn rd_apply_a_choice_equal_to_the_values_in_force_writes_nothing() {
        let choice = Choice {
            slots: Some(SlotsChoice::Fixed(heavy_slot::DEFAULT_MAX as u64)),
            ..Choice::default()
        };
        let p = build_apply_plan(&choice, &bare());
        assert_eq!(action_of(&p, KEY_SLOTS), Action::Same);
        assert!(p.writes.is_empty());
        assert!(!p.would_write());
    }

    #[test]
    fn rd_apply_keeps_a_value_in_the_file_unless_replace_names_it() {
        let limits = plain(r#"{"max":2,"min_free_gb":80}"#);
        let mut choice = Choice {
            slots: Some(SlotsChoice::Auto),
            ..Choice::default()
        };
        let p = build_apply_plan(
            &choice,
            &files(limits.clone(), FileView::Absent, FileView::Absent),
        );
        assert_eq!(action_of(&p, KEY_SLOTS), Action::KeepExisting);
        assert!(p.writes.is_empty(), "{p:?}");

        choice.replace = vec![KEY_SLOTS.into()];
        let p = build_apply_plan(&choice, &files(limits, FileView::Absent, FileView::Absent));
        assert_eq!(action_of(&p, KEY_SLOTS), Action::Replace);
        let change = &p.changes[0];
        assert_eq!(change.old, Some(serde_json::json!(2)));
        assert_eq!(change.new, serde_json::json!("auto"));
        let w = &p.writes[0];
        assert!(w.replaces_existing);
        assert_eq!(
            String::from_utf8(w.bytes.clone()).unwrap(),
            "{\n  \"max\": \"auto\",\n  \"min_free_gb\": 80\n}\n",
            "the other key stays and the order stays"
        );
    }

    #[test]
    fn rd_apply_replace_changes_the_named_key_only() {
        let limits = plain(r#"{"max":2,"min_free_gb":80}"#);
        let choice = Choice {
            slots: Some(SlotsChoice::Fixed(4)),
            min_free_gb: Some(90),
            replace: vec![KEY_SLOTS.into()],
            ..Choice::default()
        };
        let p = build_apply_plan(&choice, &files(limits, FileView::Absent, FileView::Absent));
        assert_eq!(action_of(&p, KEY_SLOTS), Action::Replace);
        assert_eq!(action_of(&p, KEY_DISK_FLOOR), Action::KeepExisting);
        assert_eq!(
            written(&p, "/slots/limits.json"),
            Some(serde_json::json!({"max": 4, "min_free_gb": 80}))
        );
    }

    #[test]
    fn rd_apply_refuses_to_lower_the_disk_floor() {
        let limits = plain(r#"{"min_free_gb":80}"#);
        let with = |new, replace: &[&str]| {
            let choice = Choice {
                min_free_gb: Some(new),
                replace: replace.iter().map(|s| s.to_string()).collect(),
                ..Choice::default()
            };
            build_apply_plan(
                &choice,
                &files(limits.clone(), FileView::Absent, FileView::Absent),
            )
        };
        let p = with(79, &[KEY_DISK_FLOOR]);
        assert_eq!(action_of(&p, KEY_DISK_FLOOR), Action::Refused);
        assert!(!p.refusals.is_empty() && p.writes.is_empty(), "{p:?}");
        assert!(p.refusals[0].contains("lower"), "{:?}", p.refusals);
        assert!(!p.would_write());
        assert_eq!(
            action_of(&with(80, &[]), KEY_DISK_FLOOR),
            Action::Same,
            "the floor in force is not lowering"
        );
        assert_eq!(
            action_of(&with(100, &[]), KEY_DISK_FLOOR),
            Action::KeepExisting
        );
        assert_eq!(
            action_of(&with(100, &[KEY_DISK_FLOOR]), KEY_DISK_FLOOR),
            Action::Replace
        );
    }

    #[test]
    fn rd_apply_refuses_to_lower_the_built_in_floor_too() {
        let choice = Choice {
            min_free_gb: Some(heavy_slot::DEFAULT_LIMITS.min_free_gb - 1),
            ..Choice::default()
        };
        let p = build_apply_plan(&choice, &bare());
        assert_eq!(action_of(&p, KEY_DISK_FLOOR), Action::Refused);
        assert!(!p.would_write());
    }

    #[test]
    fn rd_apply_a_refused_key_stops_the_whole_request() {
        let choice = Choice {
            slots: Some(SlotsChoice::Auto),
            min_free_gb: Some(10),
            ..Choice::default()
        };
        let p = build_apply_plan(&choice, &bare());
        assert!(!p.would_write());
        assert!(p.writes.is_empty(), "nothing is written beside a refusal");
    }

    #[test]
    fn rd_apply_carries_every_key_of_the_earlier_file_into_a_new_one() {
        let earlier = plain(r#"{"min_cpu_free_pct":20,"max_load_pct":120,"min_free_gb":70}"#);
        let choice = Choice {
            slots: Some(SlotsChoice::Auto),
            ..Choice::default()
        };
        let p = build_apply_plan(&choice, &files(FileView::Absent, earlier, FileView::Absent));
        assert!(p.carry_over.would_carry, "{p:?}");
        assert_eq!(p.carry_over.keys.len(), 3);
        assert_eq!(
            p.carry_over.earlier_path.as_deref(),
            Some(Path::new("/earlier/limits.json"))
        );
        assert_eq!(
            written(&p, "/slots/limits.json"),
            Some(serde_json::json!({
                "min_cpu_free_pct": 20, "max_load_pct": 120, "min_free_gb": 70, "max": "auto"
            })),
            "every key of the earlier file, then the chosen one"
        );
        assert!(!p.writes[0].replaces_existing, "a new file is made");

        // A carried value is in the file now: the choice keeps it unless `--replace` names it,
        // and a request that changes nothing makes no new file at all.
        let with_max =
            || plain(r#"{"min_cpu_free_pct":20,"max_load_pct":120,"min_free_gb":70,"max":2}"#);
        let p = build_apply_plan(
            &choice,
            &files(FileView::Absent, with_max(), FileView::Absent),
        );
        assert_eq!(action_of(&p, KEY_SLOTS), Action::KeepExisting);
        assert!(p.writes.is_empty() && !p.carry_over.would_carry, "{p:?}");
        let mut choice = choice;
        choice.replace = vec![KEY_SLOTS.into()];
        let p = build_apply_plan(
            &choice,
            &files(
                FileView::Absent,
                plain(r#"{"min_cpu_free_pct":20,"max_load_pct":120,"min_free_gb":70,"max":2}"#),
                FileView::Absent,
            ),
        );
        assert_eq!(
            written(&p, "/slots/limits.json"),
            Some(serde_json::json!({
                "min_cpu_free_pct": 20, "max_load_pct": 120, "min_free_gb": 70, "max": "auto"
            }))
        );
    }

    #[test]
    fn rd_apply_the_earlier_floor_is_the_floor_in_force() {
        // Only the earlier folder has a file: its floor of 70 is in force, so 60 lowers it.
        let earlier = plain(r#"{"min_free_gb":70}"#);
        let choice = Choice {
            min_free_gb: Some(60),
            ..Choice::default()
        };
        let p = build_apply_plan(&choice, &files(FileView::Absent, earlier, FileView::Absent));
        assert_eq!(action_of(&p, KEY_DISK_FLOOR), Action::Refused);
    }

    #[test]
    fn rd_apply_does_not_carry_when_the_slot_folder_has_a_file() {
        let choice = Choice {
            slots: Some(SlotsChoice::Fixed(5)),
            ..Choice::default()
        };
        let p = build_apply_plan(
            &choice,
            &files(
                plain(r#"{"min_free_gb":80}"#),
                plain(r#"{"max_load_pct":120}"#),
                FileView::Absent,
            ),
        );
        assert!(!p.carry_over.would_carry);
        assert_eq!(
            written(&p, "/slots/limits.json"),
            Some(serde_json::json!({"min_free_gb": 80, "max": 5})),
            "the earlier file is not read when the slot folder has its own"
        );
    }

    #[test]
    fn rd_apply_creates_no_limits_file_for_the_test_threads_alone() {
        let choice = Choice {
            test_threads: Some(2),
            ..Choice::default()
        };
        let p = build_apply_plan(
            &choice,
            &files(
                FileView::Absent,
                plain(r#"{"max_load_pct":120}"#),
                FileView::Absent,
            ),
        );
        assert!(
            !p.carry_over.would_carry,
            "no new limits file, so nothing to carry"
        );
        assert_eq!(p.writes.len(), 1);
        assert_eq!(
            written(&p, "/slots/resources.json"),
            Some(serde_json::json!({"test_threads": 2}))
        );
        assert_eq!(written(&p, "/slots/limits.json"), None);
    }

    #[test]
    fn rd_apply_keeps_limits_to_the_keys_older_builds_read() {
        let p = build_apply_plan(&all_three(), &bare());
        let limits = written(&p, "/slots/limits.json").expect("a limits write");
        let keys: Vec<&String> = limits.as_object().unwrap().keys().collect();
        assert_eq!(keys, [KEY_SLOTS, KEY_DISK_FLOOR]);
        assert_eq!(
            written(&p, "/slots/resources.json"),
            Some(serde_json::json!({"test_threads": 2})),
            "the threads are saved only in the resources file"
        );
    }

    #[test]
    fn rd_apply_keeps_the_unknown_keys_of_the_resources_file() {
        let choice = Choice {
            test_threads: Some(2),
            replace: vec![KEY_TEST_THREADS.into()],
            ..Choice::default()
        };
        let p = build_apply_plan(
            &choice,
            &files(
                FileView::Absent,
                FileView::Absent,
                plain(r#"{"later_key":[1],"test_threads":3}"#),
            ),
        );
        assert_eq!(action_of(&p, KEY_TEST_THREADS), Action::Replace);
        assert_eq!(
            written(&p, "/slots/resources.json"),
            Some(serde_json::json!({"later_key": [1], "test_threads": 2}))
        );
    }

    #[test]
    fn rd_apply_refuses_a_file_it_cannot_use() {
        let bad = || FileView::Unusable("not a plain file".into());
        let slots = Choice {
            slots: Some(SlotsChoice::Auto),
            ..Choice::default()
        };
        let threads = Choice {
            test_threads: Some(2),
            ..Choice::default()
        };
        let p = build_apply_plan(&slots, &files(bad(), FileView::Absent, FileView::Absent));
        assert!(!p.would_write() && p.writes.is_empty());
        assert!(
            p.refusals[0].contains("not a plain file"),
            "{:?}",
            p.refusals
        );
        // The earlier file only decides when the slot folder has none (REQ-10).
        let p = build_apply_plan(&slots, &files(FileView::Absent, bad(), FileView::Absent));
        assert!(!p.would_write() && p.writes.is_empty(), "{p:?}");
        assert!(!p.refusals.is_empty());
        let p = build_apply_plan(
            &slots,
            &files(plain(r#"{"max":2}"#), bad(), FileView::Absent),
        );
        assert!(p.refusals.is_empty(), "the earlier file is not read: {p:?}");
        // The resources file is a target only for the test threads.
        let p = build_apply_plan(&threads, &files(FileView::Absent, FileView::Absent, bad()));
        assert!(!p.would_write() && !p.refusals.is_empty());
        let p = build_apply_plan(&slots, &files(FileView::Absent, FileView::Absent, bad()));
        assert!(p.would_write(), "{p:?}");
    }

    #[test]
    fn rd_apply_refuses_a_threads_value_the_file_holds_as_text() {
        let choice = Choice {
            test_threads: Some(2),
            replace: vec![KEY_TEST_THREADS.into()],
            ..Choice::default()
        };
        let p = build_apply_plan(
            &choice,
            &files(
                FileView::Absent,
                FileView::Absent,
                plain(r#"{"test_threads":"four"}"#),
            ),
        );
        assert!(!p.would_write(), "{p:?}");
        assert!(p.refusals[0].contains(KEY_TEST_THREADS), "{:?}", p.refusals);
    }

    #[test]
    fn rd_digest_covers_the_files_the_paths_and_the_bytes_to_write() {
        let choice = all_three();
        let digest_of = |inputs: &ApplyInputs, choice: &Choice| {
            let p = build_apply_plan(choice, inputs);
            plan_digest(choice, inputs, &p).expect("a digest")
        };
        let base = digest_of(&bare(), &choice);
        assert!(base.starts_with("sha256:"), "{base}");
        assert_eq!(base, digest_of(&bare(), &choice), "same input, same digest");

        let mut other_path = bare();
        other_path.limits_path = "/elsewhere/limits.json".into();
        assert_ne!(base, digest_of(&other_path, &choice), "where it was read");

        let mut changed = choice.clone();
        changed.test_threads = Some(3);
        assert_ne!(base, digest_of(&bare(), &changed), "the bytes to write");

        let with_file = files(
            plain(r#"{"max_load_pct":120}"#),
            FileView::Absent,
            FileView::Absent,
        );
        assert_ne!(base, digest_of(&with_file, &choice), "the bytes read now");
        let other_bytes = files(
            plain(r#"{"max_load_pct":130}"#),
            FileView::Absent,
            FileView::Absent,
        );
        assert_ne!(
            digest_of(&with_file, &choice),
            digest_of(&other_bytes, &choice)
        );
        let with_resources = files(FileView::Absent, FileView::Absent, plain(r#"{"x":1}"#));
        assert_ne!(base, digest_of(&with_resources, &choice));
    }

    #[test]
    fn rd_digest_ignores_a_file_the_choice_does_not_touch() {
        let slots = Choice {
            slots: Some(SlotsChoice::Auto),
            ..Choice::default()
        };
        let digest_of = |inputs: &ApplyInputs| {
            let p = build_apply_plan(&slots, inputs);
            plan_digest(&slots, inputs, &p).expect("a digest")
        };
        assert_eq!(
            digest_of(&bare()),
            digest_of(&files(
                FileView::Absent,
                FileView::Absent,
                plain(r#"{"test_threads":3}"#)
            )),
            "the resources file is not read for a slot choice"
        );
    }

    #[test]
    fn rd_digest_is_none_for_a_refusal() {
        let choice = Choice {
            min_free_gb: Some(1),
            ..Choice::default()
        };
        let p = build_apply_plan(&choice, &bare());
        assert_eq!(plan_digest(&choice, &bare(), &p), None);
    }

    #[test]
    fn rd_choice_parses_the_slot_count() {
        assert_eq!(Choice::parse_slots("auto"), Ok(SlotsChoice::Auto));
        assert_eq!(Choice::parse_slots("3"), Ok(SlotsChoice::Fixed(3)));
        for bad in ["0", "-1", "x", "", "Auto", "1.5"] {
            assert!(Choice::parse_slots(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn rd_choice_check_refuses_what_cannot_be_applied() {
        assert!(all_three().check().is_ok());
        assert!(Choice::default().check().is_ok());
        let zero_threads = Choice {
            test_threads: Some(0),
            ..Choice::default()
        };
        assert!(zero_threads.check().is_err());
        let zero_slots = Choice {
            slots: Some(SlotsChoice::Fixed(0)),
            ..Choice::default()
        };
        assert!(zero_slots.check().is_err());
        let unknown = Choice {
            slots: Some(SlotsChoice::Auto),
            replace: vec!["nope".into()],
            ..Choice::default()
        };
        assert!(unknown.check().unwrap_err().contains("nope"));
        let not_chosen = Choice {
            slots: Some(SlotsChoice::Auto),
            replace: vec![KEY_DISK_FLOOR.into()],
            ..Choice::default()
        };
        assert!(
            not_chosen.check().unwrap_err().contains(KEY_DISK_FLOOR),
            "a key that is not chosen cannot be replaced"
        );
    }

    #[test]
    fn rd_choice_recommended_takes_the_recommendations() {
        let p = plan(&input(Some(16), Some(128), Some(1000)));
        let c = Choice::recommended(&p);
        assert_eq!(c.slots, Some(SlotsChoice::Auto));
        assert_eq!(c.test_threads, Some(4));
        assert_eq!(c.min_free_gb, Some(heavy_slot::DEFAULT_LIMITS.min_free_gb));
        assert!(c.replace.is_empty());
        let p = plan(&input(None, Some(128), Some(1000)));
        assert_eq!(
            Choice::recommended(&p).slots,
            Some(SlotsChoice::Fixed(1)),
            "the conservative count is a number, not `auto`"
        );
        let mut unsupported = input(Some(16), Some(128), Some(1000));
        unsupported.heavy_slots_supported = false;
        assert!(Choice::recommended(&plan(&unsupported)).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn rd_read_json_file_tells_absent_plain_and_unusable_apart() {
        let d = tempfile::tempdir().unwrap();
        let at = |n: &str| d.path().join(n);
        assert_eq!(read_json_file(&at("none.json")), FileView::Absent);

        std::fs::write(at("ok.json"), br#"{"max":"auto"}"#).unwrap();
        match read_json_file(&at("ok.json")) {
            FileView::Plain { bytes, object } => {
                assert_eq!(bytes, br#"{"max":"auto"}"#);
                assert_eq!(object["max"], "auto");
            }
            other => panic!("{other:?}"),
        }

        std::os::unix::fs::symlink(at("ok.json"), at("link.json")).unwrap();
        assert!(matches!(
            read_json_file(&at("link.json")),
            FileView::Unusable(_)
        ));
        std::fs::create_dir(at("dir.json")).unwrap();
        assert!(matches!(
            read_json_file(&at("dir.json")),
            FileView::Unusable(_)
        ));
        std::fs::write(at("bad.json"), b"{not json").unwrap();
        assert!(matches!(
            read_json_file(&at("bad.json")),
            FileView::Unusable(_)
        ));
        std::fs::write(at("array.json"), b"[1]").unwrap();
        assert!(matches!(
            read_json_file(&at("array.json")),
            FileView::Unusable(_)
        ));
        std::fs::write(at("big.json"), vec![b' '; 5000]).unwrap();
        assert!(matches!(
            read_json_file(&at("big.json")),
            FileView::Unusable(_)
        ));
        let before = std::fs::read_dir(d.path()).unwrap().count();
        let _ = read_json_file(&at("none.json"));
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), before);
    }

    // The writing side: `execute_writes` puts the planned bytes in place.

    const STAMP: &str = "20261209104533";

    fn names(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(dir)
            .map(|d| {
                d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }

    /// The inputs of a run over real files in `dir`, as `gather` would read them.
    fn real_inputs(dir: &Path) -> ApplyInputs {
        ApplyInputs {
            limits_path: dir.join(heavy_slot::LIMITS_FILE),
            earlier_path: None,
            resources_path: dir.join(RESOURCES_FILE),
            limits: read_json_file(&dir.join(heavy_slot::LIMITS_FILE)),
            earlier: FileView::Absent,
            resources: read_json_file(&dir.join(RESOURCES_FILE)),
        }
    }

    fn put_write(dir: &Path, name: &str, bytes: &[u8]) -> PlannedWrite {
        let path = dir.join(name);
        PlannedWrite {
            replaces_existing: path.exists(),
            path,
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn rd_exec_creates_a_new_file_and_the_missing_folder() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("moai").join("heavy-slots");
        let inputs = real_inputs(&dir);
        let w = put_write(&dir, heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let done = execute_writes(std::slice::from_ref(&w), &inputs, STAMP).unwrap();
        assert_eq!(done.len(), 1);
        assert!(done[0].created);
        assert_eq!(done[0].backup, None);
        assert_eq!(std::fs::read(&w.path).unwrap(), w.bytes);
        assert_eq!(
            names(&dir),
            [heavy_slot::LIMITS_FILE],
            "no temporary file stays"
        );
    }

    #[test]
    fn rd_exec_backs_up_the_old_bytes_and_then_replaces_the_file() {
        let d = tempfile::tempdir().unwrap();
        let old = b"{\"max\":2}";
        std::fs::write(d.path().join(heavy_slot::LIMITS_FILE), old).unwrap();
        let inputs = real_inputs(d.path());
        let w = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let done = execute_writes(std::slice::from_ref(&w), &inputs, STAMP).unwrap();
        assert!(!done[0].created);
        assert_eq!(std::fs::read(&w.path).unwrap(), w.bytes);
        let backup = done[0].backup.clone().expect("a changed file is backed up");
        assert_eq!(std::fs::read(&backup).unwrap(), old);
        assert!(backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(&format!("{}.bak-{STAMP}", heavy_slot::LIMITS_FILE)));
        assert_eq!(names(d.path()).len(), 2, "the file and its backup only");
    }

    #[test]
    fn rd_exec_never_overwrites_an_older_backup() {
        let d = tempfile::tempdir().unwrap();
        let first = format!("{}.bak-{STAMP}", heavy_slot::LIMITS_FILE);
        let second = format!("{first}-1");
        std::fs::write(d.path().join(&first), b"older one").unwrap();
        std::fs::write(d.path().join(&second), b"older two").unwrap();
        std::fs::write(d.path().join(heavy_slot::LIMITS_FILE), b"{\"max\":2}").unwrap();
        let inputs = real_inputs(d.path());
        let w = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": 3}\n");
        let done = execute_writes(&[w], &inputs, STAMP).unwrap();
        let backup = done[0].backup.clone().unwrap();
        assert_eq!(
            backup.file_name().unwrap().to_string_lossy(),
            format!("{first}-2")
        );
        assert_eq!(std::fs::read(d.path().join(&first)).unwrap(), b"older one");
        assert_eq!(std::fs::read(d.path().join(&second)).unwrap(), b"older two");
        assert_eq!(std::fs::read(&backup).unwrap(), b"{\"max\":2}");
    }

    #[test]
    fn rd_exec_refuses_a_file_changed_since_it_was_read() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join(heavy_slot::LIMITS_FILE);
        std::fs::write(&path, b"{\"max\":2}").unwrap();
        let inputs = real_inputs(d.path());
        std::fs::write(&path, b"{\"max\":5}").unwrap();
        let w = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let err = execute_writes(&[w], &inputs, STAMP).unwrap_err();
        assert!(err.contains("changed during apply"), "{err}");
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"max\":5}");
        assert_eq!(names(d.path()), [heavy_slot::LIMITS_FILE]);
    }

    #[test]
    fn rd_exec_refuses_a_file_that_appeared_since_it_was_read() {
        let d = tempfile::tempdir().unwrap();
        let inputs = real_inputs(d.path());
        let path = d.path().join(heavy_slot::LIMITS_FILE);
        std::fs::write(&path, b"{\"max\":5}").unwrap();
        let w = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let err = execute_writes(&[w], &inputs, STAMP).unwrap_err();
        assert!(err.contains("changed during apply"), "{err}");
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"max\":5}");
        assert_eq!(names(d.path()), [heavy_slot::LIMITS_FILE]);
    }

    #[cfg(unix)]
    #[test]
    fn rd_exec_refuses_a_link_that_replaced_the_file_since_it_was_read() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join(heavy_slot::LIMITS_FILE);
        std::fs::write(&path, b"{\"max\":2}").unwrap();
        let inputs = real_inputs(d.path());
        std::fs::remove_file(&path).unwrap();
        std::fs::write(d.path().join("real.json"), b"{\"max\":7}").unwrap();
        std::os::unix::fs::symlink(d.path().join("real.json"), &path).unwrap();
        let w = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let err = execute_writes(&[w], &inputs, STAMP).unwrap_err();
        assert!(err.contains("changed during apply"), "{err}");
        assert_eq!(
            std::fs::read(d.path().join("real.json")).unwrap(),
            b"{\"max\":7}"
        );
        assert!(std::fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(names(d.path()), [heavy_slot::LIMITS_FILE, "real.json"]);
    }

    #[test]
    fn rd_exec_checks_the_new_bytes_and_leaves_no_temporary_file() {
        let big = format!("{{\"max\": 2}}{}", " ".repeat(5000));
        let bad: Vec<(&str, &str, Vec<u8>)> = vec![
            (heavy_slot::LIMITS_FILE, "not json", b"{not json".to_vec()),
            (heavy_slot::LIMITS_FILE, "not an object", b"[1]\n".to_vec()),
            (
                heavy_slot::LIMITS_FILE,
                "over the size cap",
                big.into_bytes(),
            ),
            (
                heavy_slot::LIMITS_FILE,
                "a key older builds refuse",
                b"{\"max\": 2, \"test_threads\": 4}\n".to_vec(),
            ),
            (RESOURCES_FILE, "not json", b"{not json".to_vec()),
            (
                RESOURCES_FILE,
                "threads 0",
                b"{\"test_threads\": 0}\n".to_vec(),
            ),
            (
                RESOURCES_FILE,
                "threads as text",
                b"{\"test_threads\": \"4\"}\n".to_vec(),
            ),
        ];
        for (name, why, bytes) in bad {
            let d = tempfile::tempdir().unwrap();
            let inputs = real_inputs(d.path());
            let w = put_write(d.path(), name, &bytes);
            let err = execute_writes(&[w], &inputs, STAMP).unwrap_err();
            assert!(err.contains("nothing was written"), "{why}: {err}");
            assert!(names(d.path()).is_empty(), "{why}: {:?}", names(d.path()));
        }
        // A key of `resources.json` the readers do not know is fine there.
        let d = tempfile::tempdir().unwrap();
        let inputs = real_inputs(d.path());
        let w = put_write(
            d.path(),
            RESOURCES_FILE,
            b"{\"test_threads\": 2, \"future\": true}\n",
        );
        assert!(execute_writes(&[w], &inputs, STAMP).is_ok());
    }

    #[test]
    fn rd_exec_writes_none_of_two_files_when_the_second_fails_its_check() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(heavy_slot::LIMITS_FILE), b"{\"max\":2}").unwrap();
        let inputs = real_inputs(d.path());
        let good = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let bad = put_write(d.path(), RESOURCES_FILE, b"{\"test_threads\": 0}\n");
        let err = execute_writes(&[good, bad], &inputs, STAMP).unwrap_err();
        assert!(err.contains("nothing was written"), "{err}");
        assert_eq!(
            std::fs::read(d.path().join(heavy_slot::LIMITS_FILE)).unwrap(),
            b"{\"max\":2}"
        );
        assert_eq!(
            names(d.path()),
            [heavy_slot::LIMITS_FILE],
            "no backup, no temporary file"
        );
    }

    #[test]
    fn rd_exec_writes_both_files_of_a_request() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(heavy_slot::LIMITS_FILE), b"{\"max\":2}").unwrap();
        let inputs = real_inputs(d.path());
        let a = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let b = put_write(d.path(), RESOURCES_FILE, b"{\"test_threads\": 3}\n");
        let done = execute_writes(&[a.clone(), b.clone()], &inputs, STAMP).unwrap();
        assert_eq!(done.len(), 2);
        assert_eq!(std::fs::read(&a.path).unwrap(), a.bytes);
        assert_eq!(std::fs::read(&b.path).unwrap(), b.bytes);
        assert!(done[0].backup.is_some() && done[1].backup.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn rd_exec_refuses_a_slot_folder_that_is_a_link() {
        let d = tempfile::tempdir().unwrap();
        let real = d.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let dir = d.path().join("slots");
        std::os::unix::fs::symlink(&real, &dir).unwrap();
        let inputs = real_inputs(&dir);
        let w = put_write(&dir, heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let err = execute_writes(&[w], &inputs, STAMP).unwrap_err();
        assert!(err.contains("link"), "{err}");
        assert!(names(&real).is_empty());
    }

    #[test]
    fn rd_exec_refuses_a_slot_folder_that_is_a_file() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("slots");
        std::fs::write(&dir, b"x").unwrap();
        let inputs = real_inputs(&dir);
        let w = put_write(&dir, heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let err = execute_writes(&[w], &inputs, STAMP).unwrap_err();
        assert!(err.contains("not a folder"), "{err}");
        assert_eq!(std::fs::read(&dir).unwrap(), b"x");
    }

    #[cfg(unix)]
    #[test]
    fn rd_exec_a_folder_without_write_permission_refuses_and_changes_nothing() {
        use std::os::unix::fs::PermissionsExt;
        // SAFETY: geteuid has no arguments and no failure.
        if unsafe { libc::geteuid() } == 0 {
            return; // root ignores the mode bits, so the folder cannot be made unwritable
        }
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join(heavy_slot::LIMITS_FILE);
        std::fs::write(&path, b"{\"max\":2}").unwrap();
        let inputs = real_inputs(d.path());
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
        let w = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let result = execute_writes(&[w], &inputs, STAMP);
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let err = result.unwrap_err();
        assert!(err.contains("temporary file refused"), "{err}");
        assert!(err.contains("nothing was written"), "{err}");
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"max\":2}");
        assert_eq!(names(d.path()), [heavy_slot::LIMITS_FILE]);
    }

    #[test]
    fn rd_exec_refuses_a_path_the_plan_did_not_read() {
        let d = tempfile::tempdir().unwrap();
        let inputs = real_inputs(d.path());
        let w = put_write(d.path(), "other.json", b"{}\n");
        let err = execute_writes(&[w], &inputs, STAMP).unwrap_err();
        assert!(err.contains("not a file this request reads"), "{err}");
        assert!(names(d.path()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn rd_exec_keeps_the_permissions_of_the_file_it_replaces() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join(heavy_slot::LIMITS_FILE);
        std::fs::write(&path, b"{\"max\":2}").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        let inputs = real_inputs(d.path());
        let w = put_write(d.path(), heavy_slot::LIMITS_FILE, b"{\"max\": \"auto\"}\n");
        let done = execute_writes(&[w], &inputs, STAMP).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"max\": \"auto\"}\n");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
        let backup = std::fs::metadata(done[0].backup.as_ref().unwrap()).unwrap();
        assert_eq!(backup.permissions().mode() & 0o777, 0o640);
    }

    #[test]
    fn rd_from_flags_makes_a_choice_only_when_something_is_named() {
        let p = plan(&input(Some(16), Some(128), Some(1000)));
        assert_eq!(
            Choice::from_flags(false, None, None, None, &[], &p),
            Ok(None)
        );
        let rec = Choice::from_flags(true, None, None, None, &[], &p)
            .unwrap()
            .unwrap();
        assert_eq!(rec, Choice::recommended(&p));
        let own = Choice::from_flags(false, Some("2"), None, Some(3), &[], &p)
            .unwrap()
            .unwrap();
        assert_eq!(own.slots, Some(SlotsChoice::Fixed(2)));
        assert_eq!(own.test_threads, Some(3));
        let replace = vec![KEY_SLOTS.to_string()];
        let with = Choice::from_flags(false, Some("auto"), None, None, &replace, &p)
            .unwrap()
            .unwrap();
        assert_eq!(with.replace, replace);
        // Naming only a key to replace, or a key that is not chosen, cannot work.
        assert!(Choice::from_flags(false, None, None, None, &replace, &p).is_err());
        assert!(Choice::from_flags(false, Some("0"), None, None, &[], &p).is_err());
        assert!(Choice::from_flags(false, Some("many"), None, None, &[], &p).is_err());
    }

    fn saved_of(json: &str) -> SavedThreads {
        saved_test_threads_in(Path::new("/slots/resources.json"), &plain(json))
    }

    #[test]
    fn rd_saved_threads_read_a_whole_number_from_one() {
        assert_eq!(saved_of(r#"{"test_threads": 1}"#), SavedThreads::Saved(1));
        assert_eq!(saved_of(r#"{"test_threads": 2}"#), SavedThreads::Saved(2));
        assert_eq!(saved_of(r#"{"test_threads": 64}"#), SavedThreads::Saved(64));
    }

    #[test]
    fn rd_saved_threads_ignore_the_keys_they_do_not_know() {
        assert_eq!(
            saved_of(r#"{"later_key": [1, {"a": null}], "test_threads": 3, "x": "y"}"#),
            SavedThreads::Saved(3)
        );
        // A file of keys the code does not know holds no test threads, and that is no fault.
        assert_eq!(saved_of(r#"{"later_key": 7}"#), SavedThreads::Absent);
        assert_eq!(saved_of("{}"), SavedThreads::Absent);
    }

    #[test]
    fn rd_saved_threads_null_is_not_saved_and_no_file_is_silent() {
        assert_eq!(saved_of(r#"{"test_threads": null}"#), SavedThreads::Absent);
        assert_eq!(
            saved_test_threads_in(Path::new("/slots/resources.json"), &FileView::Absent),
            SavedThreads::Absent
        );
    }

    #[test]
    fn rd_saved_threads_that_are_no_whole_number_from_one_are_unusable() {
        for bad in [
            "0",
            "-1",
            "2.5",
            "4.0",
            "\"4\"",
            "true",
            "[2]",
            "{}",
            "1e3",
            "99999999999999999999",
        ] {
            let got = saved_of(&format!(r#"{{"test_threads": {bad}}}"#));
            match got {
                SavedThreads::Unusable(why) => {
                    assert!(why.contains(KEY_TEST_THREADS), "{bad}: {why}");
                    assert!(why.contains("resources.json"), "{bad}: {why}");
                }
                other => panic!("{bad}: {other:?}"),
            }
        }
    }

    #[test]
    fn rd_saved_threads_unusable_file_keeps_the_reason_it_was_read_with() {
        let view = FileView::Unusable("/slots/resources.json: expected value".into());
        assert_eq!(
            saved_test_threads_in(Path::new("/slots/resources.json"), &view),
            SavedThreads::Unusable("/slots/resources.json: expected value".into())
        );
    }

    #[cfg(unix)]
    #[test]
    fn rd_saved_threads_come_from_the_file_beside_the_limits() {
        let d = tempfile::tempdir().unwrap();
        let at = |n: &str| d.path().join(n);
        assert_eq!(saved_test_threads(d.path()), SavedThreads::Absent);
        assert_eq!(
            std::fs::read_dir(d.path()).unwrap().count(),
            0,
            "reading creates nothing"
        );
        std::fs::write(at(RESOURCES_FILE), br#"{"test_threads": 3}"#).unwrap();
        assert_eq!(saved_test_threads(d.path()), SavedThreads::Saved(3));
        // A broken file, a file too large and a non-object are all unusable, never a number.
        for bytes in [
            &b"{not json"[..],
            &b""[..],
            &b"[3]"[..],
            &b"3"[..],
            &[b' '; 5000][..],
        ] {
            std::fs::write(at(RESOURCES_FILE), bytes).unwrap();
            assert!(
                matches!(saved_test_threads(d.path()), SavedThreads::Unusable(_)),
                "{bytes:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rd_saved_threads_never_follow_a_link_or_read_a_folder() {
        let d = tempfile::tempdir().unwrap();
        let at = |n: &str| d.path().join(n);
        std::fs::write(at("real.json"), br#"{"test_threads": 3}"#).unwrap();
        std::os::unix::fs::symlink(at("real.json"), at(RESOURCES_FILE)).unwrap();
        match saved_test_threads(d.path()) {
            SavedThreads::Unusable(why) => assert!(why.contains("not a plain file"), "{why}"),
            other => panic!("{other:?}"),
        }
        std::fs::remove_file(at(RESOURCES_FILE)).unwrap();
        std::fs::create_dir(at(RESOURCES_FILE)).unwrap();
        assert!(matches!(
            saved_test_threads(d.path()),
            SavedThreads::Unusable(_)
        ));
        // A dangling link is a link too, not an absent file.
        std::fs::remove_dir(at(RESOURCES_FILE)).unwrap();
        std::os::unix::fs::symlink(at("gone.json"), at(RESOURCES_FILE)).unwrap();
        assert!(matches!(
            saved_test_threads(d.path()),
            SavedThreads::Unusable(_)
        ));
    }

    #[test]
    fn rd_not_used_line_names_the_file_and_the_reason_on_one_line() {
        let line = not_used_line("/slots/resources.json: not a JSON object");
        assert!(line.contains(RESOURCES_FILE), "{line}");
        assert!(line.contains("not used"), "{line}");
        assert!(line.contains("not a JSON object"), "{line}");
        assert_eq!(line.lines().count(), 1, "{line}");
        // The slot tools count the words " exited " of their exit lines; this line is not one.
        assert!(!line.contains(" exited "), "{line}");
    }

    #[test]
    fn rd_a_caller_test_thread_variable_is_any_non_empty_one_of_the_two() {
        let env = |k: &str, v: &str| {
            let (k, v) = (k.to_string(), std::ffi::OsString::from(v));
            move |q: &str| (q == k).then(|| v.clone())
        };
        assert!(!test_thread_var_set(|_| None));
        for name in TEST_THREAD_VARS {
            assert!(test_thread_var_set(env(name, "8")), "{name}");
            assert!(test_thread_var_set(env(name, "num-cpus")), "{name}");
            assert!(!test_thread_var_set(env(name, "")), "{name} empty");
        }
        assert!(!test_thread_var_set(env("CARGO_BUILD_JOBS", "8")));
    }
}
