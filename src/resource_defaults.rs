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
/// folder whose file system's free space is read.
pub fn read_host(folder: &Path) -> HostReading {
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
}
