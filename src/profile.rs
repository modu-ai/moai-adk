//! Project profile (`.moai-cli/project.yaml`) and its key-level reconfigure delta
//! (Issue #1995, 03-A).
//!
//! Schema v2 keeps the seven v1 keys and adds `interview_revision` and `decisions`,
//! each bounded. Their texts run through the same portable filter as the v1 values, except a
//! decision value, whose own screen lets a command hold "/". A plan
//! decides per key with a baseline/current/desired three-way table. The baseline is
//! the profile `project-apply` last wrote, recorded in
//! `.moai-cli/manifests/profile-baseline.json`; the generation manifest records only
//! the digest, and updating it stays 03-C's job. A file without a recoverable baseline
//! is treated as user-edited throughout: any key except the MoAI-owned
//! `schema_version` lands on a conflict when the input would change it, and nothing is
//! written. General YAML (comments, anchors, block style) keeps the v1
//! behaviour: edits are refused with "existing YAML requires preservation review"
//! until the lossless-editing HOLD is decided.

use crate::digest;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;
/// The largest file [`read`] accepts, in bytes. Every skill package file is read through it
/// (`package_digest`: install, update, `package-inspect`), so it bounds each package file too.
pub const LIMIT: u64 = 65536;
/// `decisions` stays small by design (a few interview outcomes, not a transcript).
const DECISION_ITEM_LIMIT: usize = 32;
const DECISION_STRING_LIMIT: usize = 256;
const REVISION_LIMIT: usize = 128;
/// Keys owned by the profile schema, as `(key, additive)`: the delta covers exactly these, in
/// this order, and `read_profile` keeps exactly these. An additive key (added after the first
/// profile release) absent from desired, current and baseline is left out of the delta, so a
/// profile without it plans exactly as before the key existed. A length-free slice, so two
/// branches that each add a key merge without a silent length clash (PR #2044). Adding a key
/// touches this table, the `Profile` field and `validate` (#2254).
const PROFILE_KEYS: &[(&str, bool)] = &[
    ("schema_version", false),
    ("project_id", false),
    ("purpose", false),
    ("tools", false),
    ("development_methods", false),
    ("hosts", false),
    ("package_pin", false),
    ("interview_revision", false),
    ("decisions", false),
    ("github_issues", true),
    ("leader", true),
    ("context_max_bytes", true),
    ("archive_grace_days", true),
    ("stale_draft_days", true),
    ("lease_sweep_hours", true),
    ("lease_sweep_in_round", true),
    ("language", true),
    ("detected", true),
    ("scopes", true),
    ("versioning", true),
    ("work_flow", true),
    ("lane_run", true),
    ("remote_copy", true),
    ("test_paths", true),
    ("ci", true),
    ("structure", true),
    ("checks", true),
    ("shared_files", true),
    ("forbidden_paths", true),
    ("resources", true),
];

fn managed_keys() -> impl Iterator<Item = &'static str> {
    PROFILE_KEYS.iter().map(|&(key, _)| key)
}

/// Leader supervision settings (rc.2 A3 #2161/#2162, user decision D-2 2026-11-09).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LeaderSettings {
    /// Seconds between leader PR checks. A user-chosen value (default 300 when absent),
    /// not a measured one; the tick itself never sleeps — scheduling is the caller's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr_check_interval_secs: Option<u64>,
    /// Seconds between the leader's re-evaluations of all active work (SPEC-20270101-leader-contract
    /// REQ-9); the leader texts use ten minutes when it is absent. A moai released before this key
    /// refuses a profile that names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round_interval_secs: Option<u64>,
}

/// One interview decision recorded under `decisions` (REQ-03A-01). `source` says where
/// the value came from: `repo` (repository convention), `user` (stated in the
/// interview) or `default` (MoAI fallback the user accepted).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DecisionRecord {
    pub id: String,
    pub topic: String,
    pub value: String,
    pub source: String,
    pub scope: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub schema_version: u32,
    /// The project's fixed id (#3009 S1, decision A 6889383420): the name the HOME store is
    /// keyed by. A request that leaves it out (or empty) gets the file's existing id, or for a
    /// profile that does not exist yet a random one from [`crate::project_id::new_id`]; [`plan`]
    /// fills it in, so a plan and its apply always carry the same id. An existing id, such as
    /// `demo`, is never replaced.
    #[serde(default)]
    pub project_id: String,
    pub purpose: String,
    pub tools: Vec<String>,
    pub development_methods: Vec<String>,
    pub hosts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_pin: Option<String>,
    /// Interview revision label linking the profile to one interview run; 03-C's
    /// generation apply surfaces it in the generation manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interview_revision: Option<String>,
    /// Interview decisions 03-B consumes as its candidate-selection basis. Bounded and
    /// portable-filtered; the interview transcript itself never enters the profile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decisions: Vec<DecisionRecord>,
    /// The project chose GitHub Issues, so `github-plan` generates the GitHub templates
    /// when its request carries no explicit flag (Issue #2106, REQ-08B-04). Absent means
    /// no choice was recorded; a profile written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_issues: Option<bool>,
    /// Leader supervision settings (#2162). Absent means the default interval; a profile
    /// written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader: Option<LeaderSettings>,
    /// Byte budget `context-bundle` uses when a request names no `max_bytes` (#2184,
    /// REQ-C8-01). Absent means the built-in 256 KiB default; a profile written before this
    /// key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_max_bytes: Option<u64>,
    /// SPEC auto-archive inactivity window in days (#2187, REQ-D1-01). Absent means
    /// the built-in 90-day default (design §12, Go-inherited); a profile written
    /// before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive_grace_days: Option<u64>,
    /// How many days a `draft` card may sit before `moai card next` lists it as stale
    /// (SPEC-20261124-card-fold-stale). Absent means 14; 0 is refused. A profile written before
    /// this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale_draft_days: Option<u64>,
    /// How many hours a lease may be over before `moai card sweep` returns its card to
    /// `ready` (SPEC-20261124-ended-lease-sweep). Absent means 24; 0 is refused. A profile
    /// written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_sweep_hours: Option<u64>,
    /// Whether `moai leader-round` sweeps ended leases each round (SPEC-20261124-leader-round-lease-sweep).
    /// Absent means true; `false` makes the round list the cards a sweep would return and write
    /// nothing. A profile written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_sweep_in_round: Option<bool>,
    /// Writing language per item (#2293): item id → language code, both checked against the
    /// tables in `crate::language`. Absent means no choice was recorded; a profile written
    /// before this key reads unchanged and the managed section renders as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<crate::language::LanguageSettings>,
    /// Project facts `project-detect` found (#2496): new or existing, manifests, languages,
    /// language servers, MCP server names and databases. Absent means detection never ran; a
    /// profile written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected: Option<crate::project_detect::Detected>,
    /// Worktree scopes (#3010): named lists of repository folders, an allow list that a later
    /// piece reads (the scoped install preview; rc.2 does no sparse checkout, user decision
    /// 6892968564). Absent means no scope was declared and a worktree is the whole
    /// repository, as before; a profile written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<Vec<crate::scopes::ScopeEntry>>,
    /// The versioning scheme the project's releases follow (card C-69): `semver`, `headver`,
    /// `calver` or `custom`, with the CalVer format or the HeadVer head when chosen. Absent
    /// means the interview recorded no choice; a profile written before this key reads
    /// unchanged and the managed section renders as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versioning: Option<crate::versioning::VersioningSettings>,
    /// The git work flow the project follows (card C-70):
    /// `github-flow` (the recommended default), `next-flow` (MoAI's own; old name `m-flow`),
    /// `trunk-based` or `git-flow`, with the integration branch when it was named. Absent
    /// means the interview recorded no choice; a profile written before this key reads
    /// unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_flow: Option<WorkFlowSettings>,
    /// The pick of running a lane non-stop or one card at a time (SPEC-20261122-nonstop-lane
    /// D-2): the project's `default` and a value per lane. Absent means nobody picked; a
    /// profile written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane_run: Option<LaneRunSettings>,
    /// Whether the landing's remote copy is on: the leader turns it on only after a preview
    /// and the user's yes (decision of 2026-11-22); absent or false means the copy pushes
    /// nothing. A bool needs no validator beyond its type: a non-boolean value fails the
    /// read, and the key is listed in [`PROFILE_KEYS`] so it is a managed key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_copy: Option<bool>,
    /// The project's own test paths beside the per-language table of `crate::tdd`
    /// (SPEC-20261117-green-test-lock D-4): relative folders or files, at most
    /// [`crate::tdd::MAX_DECLARED`]. Absent means none were declared; a profile written before
    /// this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_paths: Option<Vec<String>>,
    /// The saved answers of the plain CI questions (SPEC-20261122-project-ci-design): what the
    /// project is, which systems its users run, whether and where it deploys, public or
    /// private with the monthly budget, and how strict the checks are. Absent means the
    /// interview recorded none; a profile written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci: Option<crate::project_ci::CiAnswers>,
    /// The project's packages and what its checks read
    /// (SPEC-20261231-project-check-contract), see [`crate::check_contract::Structure`]. Absent
    /// means the project has no check contract; a profile written before this key reads
    /// unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<crate::check_contract::Structure>,
    /// The check commands the project declares, in the order they run: the one list the
    /// generated workflow and the project's local check both read. Absent means none were
    /// declared; a profile written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<Vec<crate::project_ci::DeclaredCheck>>,
    /// Files many cards edit by a line (SPEC-20261124-shared-files-profile): relative paths or
    /// globs, at most [`SHARED_FILES_MAX`]. `card take` and `card scope` do not reserve them
    /// whole and point at `card line-lease` instead. Absent means none were declared; a profile
    /// written before this key reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_files: Option<Vec<String>>,
    /// Paths the project closes to tool calls (SPEC-20261130-forbidden-path-hook), see
    /// [`ForbiddenPaths`]. Absent means no path is closed; a profile written before this key
    /// reads unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forbidden_paths: Option<ForbiddenPaths>,
    /// The project's own limits on the heavy slots of the machine it runs on
    /// (SPEC-20261128-resource-defaults REQ-14), see [`ResourceSettings`]. Absent means the
    /// project sets none; a profile written before this key reads unchanged. The shape (an
    /// object, one whole-number field, no other field) is checked by the type, and `read_profile`
    /// names the key when the type refuses a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resources: Option<ResourceSettings>,
}

/// The `forbidden_paths` key (SPEC-20261130-forbidden-path-hook REQ-1): the path patterns and
/// what a call that touches one gets. `mode` is one of [`FORBIDDEN_PATHS_MODES`]; no mode means
/// `observe`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ForbiddenPaths {
    pub patterns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

/// The two words of `forbidden_paths.mode`: `observe` records the call and lets it through,
/// `enforce` refuses it.
pub const FORBIDDEN_PATHS_MODES: &[&str] = &["observe", "enforce"];

/// The most patterns `forbidden_paths` may list.
const FORBIDDEN_PATHS_MAX: usize = 64;

/// The longest `forbidden_paths` pattern, in characters.
const FORBIDDEN_PATTERN_MAX: usize = 512;

/// REQ-2 of SPEC-20261130-forbidden-path-hook: at least one pattern, each non-empty and relative
/// (no leading `/`, `~` or `!`) without `**`, a `..` segment or a control character, within
/// both limits, and a known mode word. A failure names the key and no value.
pub(crate) fn validate_forbidden_paths(list: &ForbiddenPaths) -> Result<()> {
    let pattern_ok = |p: &String| {
        !p.is_empty()
            && p.chars().count() <= FORBIDDEN_PATTERN_MAX
            && !p.starts_with(['/', '~', '!'])
            && !p.contains("**")
            && !p.split('/').any(|segment| segment == "..")
            && !p.chars().any(char::is_control)
    };
    let mode_ok = list
        .mode
        .as_deref()
        .is_none_or(|m| FORBIDDEN_PATHS_MODES.contains(&m));
    let count_ok = (1..=FORBIDDEN_PATHS_MAX).contains(&list.patterns.len());
    if count_ok && mode_ok && list.patterns.iter().all(pattern_ok) {
        Ok(())
    } else {
        Err(refused("forbidden_paths"))
    }
}

/// The `resources` key (SPEC-20261128-resource-defaults REQ-14, D-6): the project's own limits on
/// the heavy slots of the machine it runs on. `max_slots` is the most slots the project may hold
/// at once, a whole number that fits in 32 bits; no value means no cap. A project can only narrow
/// what the machine allows with it: the slot hold takes the smaller of its own range and this
/// value and never raises either end. 0 is accepted here and left to the slot code, which leaves
/// the range alone and says why. The object refuses unknown fields, so a mistyped name is caught
/// instead of read as no cap, and only a JSON object is read: a derived `Deserialize` would also
/// take a list (`[2]`) as the fields in order, so [`ResourceSettings`] reads through
/// [`ResourceSettingsShape`] after it has checked for an object.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct ResourceSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_slots: Option<u32>,
}

/// The shape [`ResourceSettings`] is read from once the value is known to be an object: the same
/// field and no other.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceSettingsShape {
    #[serde(default)]
    max_slots: Option<u32>,
}

impl<'de> Deserialize<'de> for ResourceSettings {
    /// Reads an object and nothing else. A failure names no value: the reason is one of two fixed
    /// sentences.
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        if !value.is_object() {
            return Err(<D::Error as serde::de::Error>::custom(
                "resources must be an object",
            ));
        }
        let shape: ResourceSettingsShape = serde_json::from_value(value)
            .map_err(|_| <D::Error as serde::de::Error>::custom("invalid resources object"))?;
        Ok(ResourceSettings {
            max_slots: shape.max_slots,
        })
    }
}

impl Profile {
    /// The project's cap on its heavy slots (`resources.max_slots`), or `None` when the profile
    /// sets none. A project may only narrow the machine's slots with it, never widen them: the
    /// caller takes the smaller of its own range and this value. 0 comes back as `Some(0)`; what
    /// 0 means is the slot code's to say.
    pub fn resources_max_slots(&self) -> Option<u32> {
        self.resources.as_ref().and_then(|r| r.max_slots)
    }
}

/// [`Profile::resources_max_slots`] for the profile of the project at `root`: `Ok(None)` when the
/// project has no profile file or its profile sets no cap, `Ok(Some(n))` for the value (0
/// included), and the reason when a profile that is there cannot be read.
pub fn project_resources_max_slots(root: &Path) -> Result<Option<u32>> {
    match read_profile(root) {
        Ok((profile, _)) => Ok(profile.resources_max_slots()),
        Err(why) if why == PROFILE_MISSING => Ok(None),
        Err(why) => Err(why),
    }
}

/// The most entries `shared_files` may list: the limit of one reservation's scope.
pub const SHARED_FILES_MAX: usize = 64;

/// The longest `shared_files` entry, in characters: the limit of one scope pattern.
const SHARED_FILES_ENTRY_MAX: usize = 512;

/// `shared_files` as `card add --scope` reads a scope entry, plus what a stored list needs: no
/// padding (the reader does not trim), no comma and no line or bidi separator. A failure names
/// no value.
fn validate_shared_files(files: &[String]) -> Result<()> {
    let bad = || refused("shared_files");
    if files.len() > SHARED_FILES_MAX {
        return Err(bad());
    }
    let clean = crate::card::input::validate_scope(files).map_err(|_| bad())?;
    let is_separator = |c: char| matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let ok = clean.iter().zip(files).all(|(clean, raw)| {
        clean == raw
            && raw.chars().count() <= SHARED_FILES_ENTRY_MAX
            && !raw.contains(',')
            && !raw.chars().any(is_separator)
    });
    if ok {
        Ok(())
    } else {
        Err(bad())
    }
}

/// The flows the `work_flow` key names (card C-70), next-flow first: the local flow's
/// name is NeXT-Flow (SPEC-20261122-next-flow) and `m-flow` is its old value, still read.
pub const WORK_FLOWS: &[&str] = &[
    "next-flow",
    "m-flow",
    "github-flow",
    "trunk-based",
    "git-flow",
];

/// Whether a `work_flow` value names the local flow (NeXT-Flow), under its current or its
/// old value (SPEC-20261122-next-flow): both select the same flow.
pub fn is_local_flow(name: &str) -> bool {
    matches!(name, "next-flow" | "m-flow")
}

/// The one old-name line of the flow rename (SPEC-20261122-next-flow REQ-2): a profile whose
/// value is still `m-flow` is read as the same flow and named once, nowhere rewritten.
pub fn old_flow_notice(flow: &str) -> Option<&'static str> {
    (flow == "m-flow")
        .then_some("m-flow is the old name of the NeXT-Flow flow; both values select the same flow")
}

/// The name a person reads for a `work_flow` value: the local flow is NeXT-Flow under its
/// current and its old value, and every other value is shown as it is. Texts that name the
/// flow call this instead of printing the stored value.
pub fn flow_display_name(flow: &str) -> &str {
    if is_local_flow(flow) {
        "NeXT-Flow"
    } else {
        flow
    }
}

/// REQ-1 of SPEC-20261209-next-flow-rename: a previewed profile that still carries the old
/// value `m-flow` is planned and applied as `next-flow`, so one apply writes the current
/// value while both values keep selecting the same flow.
pub fn migrate_flow(flow: &str) -> String {
    if flow == "m-flow" {
        "next-flow".to_string()
    } else {
        flow.to_string()
    }
}

/// REQ-1 of SPEC-20261209-next-flow-rename: a stored work flow that still carries the old
/// value `m-flow` and a preview that rewrites it to `next-flow` is the migration itself,
/// never a user edit — whatever the baseline holds, the apply writes the migrated value.
fn flow_migration(current: Option<&Value>, desired: Option<&Value>) -> bool {
    fn flow(v: Option<&Value>) -> Option<&str> {
        v.and_then(|x| x.get("flow")).and_then(Value::as_str)
    }
    flow(current) == Some("m-flow") && flow(desired) == Some("next-flow")
}

/// The `work_flow` key: one of [`WORK_FLOWS`] and, when named, the integration branch every
/// card branch starts from.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkFlowSettings {
    pub flow: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration_branch: Option<String>,
    /// How `card land` treats the audit verdict (SPEC-20261123-landing-reads-verdict, REQ-22):
    /// one of [`LAND_VERDICT_MODES`]; no key means `observe`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_verdict: Option<String>,
    /// The cards a live lane may have in work and in review
    /// (SPEC-20261125-landing-moves-checkout REQ-3): the limit is this number times the live
    /// registered lanes; no key means 2 and 0 turns the limit off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wip_limit: Option<u32>,
    /// The local branches `card land-sync` may merge into the integration branch
    /// (SPEC-20261125-land-sync-merge REQ-2): at most [`SYNC_SOURCES_LIMIT`] valid branch names,
    /// no duplicate and not the integration branch; no key means an empty list, which refuses
    /// every source. `WorkFlowSettings` refuses unknown fields (`deny_unknown_fields`), so an
    /// installed moai older than this field refuses a profile that holds the key: set the value
    /// only after the installed binary is updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_sources: Option<Vec<String>>,
    /// Whether a landing refuses code whose SPEC lacks its `## Docs` section or inbox file
    /// (SPEC-20261128-docs-capture REQ-10, REQ-11): one of [`DOCS_GATE_MODES`]; no key means
    /// `observe`. As with `sync_sources`, an installed moai older than this field refuses a
    /// profile that holds the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_gate: Option<String>,
    /// How many landings after the last full-set PASS record run the whole check set again
    /// (SPEC-20261210-land-delta REQ-4, user decision 197): no key means 5. As with
    /// `sync_sources`, an installed moai older than this field refuses a profile that holds
    /// the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_set_every: Option<u32>,
    /// The most lines (added plus deleted) a card's range may change before `card submit` words a
    /// size warning (SPEC-20261215-card-size-cap REQ-5, REQ-6): at least 1; no key means 300. As
    /// with `full_set_every`, an installed moai older than this field refuses a profile that holds
    /// the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_size_cap: Option<u32>,
    /// Where a lane's card check runs (SPEC-20261210-card-check-actions REQ-7, D-5): one of
    /// [`CARD_CHECK_MODES`]; no key means `local`, the local `moai check affected --card`.
    /// As with `docs_gate`, an installed moai older than this field refuses a profile that
    /// holds the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_check: Option<String>,
    /// Where a landing's wide check of a join runs (SPEC-20261212-land-gate-ci REQ-1, REQ-2): one
    /// of [`LAND_GATE_MODES`]; no key means `actions`, the gate on GitHub with the local check as
    /// its fallback. As with `card_check`, an installed moai older than this field refuses a
    /// profile that holds the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_gate: Option<String>,
    /// Where a p0 head's landing takes its gate answer from (SPEC-20261217-release-rehearsal
    /// REQ-16, REQ-22): one of [`P0_FAST_PATH_MODES`]; no key means `off`. As with `card_check`,
    /// an installed moai older than this field refuses a profile that holds the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p0_fast_path: Option<String>,
    /// The guard mode the project declares for the integration branch
    /// (SPEC-20261213-integration-guard-modes REQ-15); no key means `enforce`. As with
    /// `card_check`, an installed moai older than this field refuses a profile that holds the
    /// key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<GuardSettings>,
    /// The line a project declares to refuse Python commands in its sessions
    /// (SPEC-20261218-python-hook-guard REQ-1, D-1): one line of 1 to
    /// [`DENY_PYTHON_MAX_CHARS`] characters without a control character, shown as the reason of
    /// the Bash boundary hook's `no-python` denial; no key means the hook judges as before. As
    /// with `card_check`, an installed moai older than this field refuses a profile that holds
    /// the key: declare it only after the installed binary is updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deny_python: Option<String>,
    /// Whether the project's integration branch is one developer's own `next/<name>` branch whose
    /// landed work goes to the default branch by pull request (SPEC-20261218-project-team-mode
    /// REQ-5, REQ-6); no key means solo. Held as a JSON value so a value of another type is
    /// refused with the `invalid work_flow setting` reason of this file, not the reader's generic
    /// one; [`validate`] accepts a boolean only. As with `card_check`, an installed moai older
    /// than this field refuses a profile that holds the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_mode: Option<serde_json::Value>,
    /// A key an earlier moai wrote (`work_flow.leader_autocompact`); the launcher no longer reads
    /// it (SPEC-20261215-launcher-no-default-autocompact D-1). The field stays so a profile that
    /// still holds the key reads without failure; it takes any JSON value and nothing writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader_autocompact: Option<serde_json::Value>,
}

/// The `work_flow.guard` key: the declared mode, one of [`GUARD_MODES`], and for `allow` the
/// committer emails whose fast-forwards pass. It is a declaration only: the reference guard reads
/// the mode record that `card guard-mode --apply` writes, never the profile.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GuardSettings {
    pub mode: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub committers: Vec<String>,
}

/// What is wrong with `work_flow.guard`, as words that follow the key name, or `None` when it is
/// acceptable. The words never carry a value that was read.
fn guard_problem(guard: &GuardSettings) -> Option<String> {
    if !GUARD_MODES.contains(&guard.mode.as_str()) {
        return Some(format!("mode must be {}", GUARD_MODES.join(" or ")));
    }
    committers_problem(&guard.mode, &guard.committers)
}

impl WorkFlowSettings {
    /// The branches of `sync_sources`; empty when the key is absent.
    pub fn sync_sources(&self) -> &[String] {
        self.sync_sources.as_deref().unwrap_or(&[])
    }
}

/// The most branches `work_flow.sync_sources` may list.
pub const SYNC_SOURCES_LIMIT: usize = 8;

/// What is wrong with `work_flow.sync_sources`, as words that follow the key name, or `None`
/// when the list is acceptable. The words never carry a value that was read.
fn sync_sources_problem(w: &WorkFlowSettings) -> Option<String> {
    let list = w.sync_sources();
    if list.len() > SYNC_SOURCES_LIMIT {
        return Some(format!("must list at most {SYNC_SOURCES_LIMIT} branches"));
    }
    if !list.iter().all(|b| branch_name(b)) {
        return Some("must list only valid branch names".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    if !list.iter().all(|b| seen.insert(b.as_str())) {
        return Some("must not list a branch twice".into());
    }
    if list
        .iter()
        .any(|b| w.integration_branch.as_deref() == Some(b.as_str()))
    {
        return Some("must not list the integration branch".into());
    }
    None
}

/// The two words of `work_flow.land_verdict`: `observe` reports the refusal a landing would get
/// and lands, `enforce` refuses.
pub const LAND_VERDICT_MODES: &[&str] = &["observe", "enforce"];

/// The two words of `work_flow.docs_gate`: `observe` reports the refusal the Docs check would
/// give and lands, `enforce` refuses.
pub const DOCS_GATE_MODES: &[&str] = &["observe", "enforce"];

/// The two words of `work_flow.card_check`: `local` runs the lane's card check on this
/// computer, `actions` runs it on GitHub Actions through `moai card ci-check`.
pub const CARD_CHECK_MODES: &[&str] = &["local", "actions"];

/// The longest `work_flow.deny_python` line, in characters (SPEC-20261218-python-hook-guard REQ-1).
pub const DENY_PYTHON_MAX_CHARS: usize = 200;

/// The two words of `work_flow.land_gate`: `actions` runs the wide check of a landing's join on
/// GitHub Actions (with the local check as the fallback), `local` always runs it on this computer.
pub const LAND_GATE_MODES: &[&str] = &["actions", "local"];

/// The two words of `work_flow.p0_fast_path`: `off` (the default) keeps the land gate as the only
/// gate answer, `rehearsal` lets `card land --p0-rehearsal` take a green rehearsal run of the join
/// as the gate answer of one p0 head.
pub const P0_FAST_PATH_MODES: &[&str] = &["off", "rehearsal"];

/// The three words of `work_flow.guard.mode`, and of the mode record.
pub const GUARD_MODES: &[&str] = &["enforce", "warn", "allow"];

/// The most committers `work_flow.guard` lists.
pub const GUARD_COMMITTERS_LIMIT: usize = 64;

/// What is wrong with a committer list of the mode `mode`, or `None`: the profile key and the
/// mode record take the same list.
pub(crate) fn committers_problem(mode: &str, committers: &[String]) -> Option<String> {
    if committers.len() > GUARD_COMMITTERS_LIMIT {
        return Some(format!("lists at most {GUARD_COMMITTERS_LIMIT} committers"));
    }
    if !committers.iter().all(|c| committer_email(c)) {
        return Some("committers must be email addresses".into());
    }
    if mode == "allow" && committers.is_empty() {
        return Some("allow needs at least one committer".into());
    }
    None
}

/// A committer email: at most 254 bytes, no white space, control character or angle bracket, with
/// text on both sides of an `@`.
fn committer_email(s: &str) -> bool {
    s.len() <= 254
        && !s
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>'))
        && s.split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty())
}

/// The two values of a lane-run pick (SPEC-20261122-nonstop-lane).
pub const LANE_RUNS: &[&str] = &["nonstop", "single"];

/// The `lane_run` key: the project's pick and the picks of named lanes, each one of
/// [`LANE_RUNS`], lanes named by the rule of `session-register`
/// ([`crate::lane_registry::valid_name`]); a lane's own value comes before the project's.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LaneRunSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub lanes: std::collections::BTreeMap<String, String>,
}

/// A branch name git takes, kept to a portable subset: 1 to 100 bytes of ASCII letters, digits
/// and `. - _ /`; no leading `-`, `.` or `/`; no trailing `/` or `.`; no `..`, `//` or `/.`;
/// no `/` component ending in `.lock`; not `HEAD` (as `git check-ref-format --branch` rules).
pub(crate) fn branch_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s != "HEAD"
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'/'))
        && !s.starts_with(['-', '.', '/'])
        && !s.ends_with(['/', '.'])
        && !s.split('/').any(|part| part.ends_with(".lock"))
        && !["..", "//", "/."].iter().any(|x| s.contains(x))
}

/// What a first launch writes into `tools` and `development_methods` until the project
/// interview replaces it (`launcher_init::default_profile`).
const UNSPECIFIED: &str = "unspecified";

impl Profile {
    /// Whether this is still the placeholder a first launch writes (#2936 R3): `tools` and
    /// `development_methods` are both exactly `["unspecified"]` and no decision came from the
    /// user or the repository. One answered axis or one such decision makes it an interviewed
    /// profile.
    pub fn is_placeholder(&self) -> bool {
        let unspecified = |v: &[String]| v.len() == 1 && v[0] == UNSPECIFIED;
        unspecified(&self.tools)
            && unspecified(&self.development_methods)
            && self.decisions.iter().all(|d| d.source == "default")
    }
}

/// The refusal for a placeholder profile (#2936 R3); its prefix maps to the `blocked` kind and
/// the message names the way out, so no second `next:` line is added.
pub fn placeholder_refusal() -> String {
    "profile blocked: the project profile is still the placeholder a first launch writes \
     (tools and development methods unspecified, no interview answer); run `/moai project` \
     to answer the interview, then plan again"
        .into()
}

/// Refuses a project whose profile is still the placeholder (#2936 R3). A missing or unreadable
/// profile passes: the command that follows reports that itself, as before.
pub fn require_interviewed(root: &Path) -> Result<()> {
    match read_profile(root) {
        Ok((profile, _)) if profile.is_placeholder() => Err(placeholder_refusal()),
        _ => Ok(()),
    }
}

/// Key-level reconfigure delta of a plan (REQ-03A-02). Keys are sorted in every list so
/// the plan digest is order-stable; every managed key lands in exactly one list (except
/// `github_issues` and `leader` while absent everywhere, which land in none), and
/// conflict keys (REQ-03A-03) appear only in `conflict`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Delta {
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default)]
    pub changed: Vec<String>,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub unchanged: Vec<String>,
    #[serde(default)]
    pub conflict: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub protocol_version: u32,
    pub profile: Profile,
    pub expected_sha256: Option<String>,
    pub target_binding: String,
    /// create | update | unchanged | conflict
    pub action: String,
    pub delta: Delta,
    /// Managed keys whose value in the current file differs from the baseline the last
    /// `project-apply` recorded, sorted (#2590). A hand edit after an apply shows here even
    /// when the input agrees with the baseline and `action` stays `unchanged` (the edit is
    /// kept, never overwritten). Empty — and left out of the JSON — without a baseline or a
    /// file, or when the file still matches the baseline.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drift: Vec<String>,
    /// The recorded `detected.manifests` entries that applying this plan's `detected` key
    /// would leave out, sorted (SPEC-20261124-project-detect-monorepo REQ-9). Empty — and left
    /// out of the JSON and of the digest — when nothing recorded drops, so a plan that drops
    /// nothing keeps the bytes and the digest it had before this field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped_manifests: Vec<String>,
    pub plan_digest: String,
}

/// What `project-apply` last wrote, read back as the reconfigure baseline. Anything
/// unreadable, foreign or malformed means "no baseline": the three-way table then
/// treats every key as user-edited, and the plan lands on a conservative conflict.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BaselineRecord {
    schema_version: u32,
    profile_digest: String,
    profile: Value,
}

fn valid_digest(s: &str) -> bool {
    s.len() == 71
        && s.starts_with("sha256:")
        && s[7..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn portable(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    !s.trim().is_empty()
        && s.len() <= 2048
        && !s.chars().any(char::is_control)
        && !["/", "\\", "~/", ":\\"].iter().any(|x| lower.contains(x))
        // Card C-90: `sk-` only at the start of a word, so `task-based` is ordinary text.
        && !crate::secret_shaped(s)
}
pub(crate) fn portable_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn bounded_decision_string(s: &str) -> bool {
    !s.is_empty() && s.len() <= DECISION_STRING_LIMIT && portable(s)
}

/// The screen of a decision value, which may be a command such as `go test ./...`: a "/" is
/// taken inside a relative path only. A blank or over-long value, a control character, a
/// backslash, a secret shape, a home path (by tilde or by a home variable) and a password before
/// an "@" in a word that goes on to a path are refused. Every other profile text keeps
/// [`portable`].
fn command_value(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    !s.trim().is_empty()
        && s.len() <= DECISION_STRING_LIMIT
        && !s.chars().any(char::is_control)
        && !s.contains('\\')
        && !crate::secret_shaped(s)
        && crate::redact::redact_outgoing(s).1 == 0
        // The outgoing screen reads a key shape at the start of a word only, so it also reads
        // each piece between "/" and "=" (`x/<key>`, `--key=<key>`).
        && s.split(['/', '=']).all(|piece| crate::redact::redact_outgoing(piece).1 == 0)
        && !lower.contains("~/")
        // A word ends where a shell ends it, at ASCII white space.
        && !lower
            .split_ascii_whitespace()
            .any(|word| home_variable_path(word) || password_before_at(word))
        && relative_paths_only(s)
}

/// The variables that hold the home folder or a part of its path, in lower case.
const HOME_VARIABLES: [&str; 4] = ["home", "userprofile", "homedrive", "homepath"];

/// Whether the lower-case `word` builds a path on a home variable: `$name` or `${name` that does
/// not start a longer variable name, with a "/" later in the word (`$home.d/x`, `${home}$x/y`).
fn home_variable_path(word: &str) -> bool {
    word.match_indices('$').any(|(at, _)| {
        let name = &word[at + 1..];
        let name = name.strip_prefix('{').unwrap_or(name);
        HOME_VARIABLES.iter().any(|variable| {
            name.strip_prefix(variable).is_some_and(|rest| {
                !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    && rest.contains('/')
            })
        })
    })
}

/// Whether `word` holds a password before an "@" and goes on to a path (`user:pw@host/db`): the
/// text before the "@", counted from the word start or the last "/", has a ":" with at least one
/// character on each side, and a "/" follows the "@".
fn password_before_at(word: &str) -> bool {
    word.match_indices('@').any(|(at, _)| {
        let login = word[..at].rsplit('/').next().unwrap_or_default().as_bytes();
        login.len() > 2 && login[1..login.len() - 1].contains(&b':') && word[at + 1..].contains('/')
    })
}

/// A character of a relative path. Only ASCII counts, so no invisible letter passes as one.
fn name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'*' | b'/')
}

/// Whether `rest` starts with a "~" path: a "~", any user-name characters, then a "/".
fn tilde_path(rest: &[u8]) -> bool {
    rest.strip_prefix(b"~").is_some_and(|user| {
        user.iter()
            .find(|&&b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'+' | b'-')))
            == Some(&b'/')
    })
}

/// Whether every "/" of `s` directly follows a name character, no "~" path starts a word and no
/// flag is glued to a "/" or to a "~" path (`-I/usr/include`). A word starts at the start of `s`
/// and after any character that is no name character.
fn relative_paths_only(s: &str) -> bool {
    let bytes = s.as_bytes();
    (0..bytes.len()).all(|i| {
        let inside = i > 0 && name_byte(bytes[i - 1]);
        match bytes[i] {
            b'/' => inside,
            b'~' => inside || !tilde_path(&bytes[i..]),
            b'-' if !inside => {
                let after = bytes[i..]
                    .iter()
                    .position(|&b| !(b.is_ascii_alphanumeric() || b == b'-'))
                    .map_or(&[][..], |end| &bytes[i + end..]);
                !after.starts_with(b"/") && !tilde_path(after)
            }
            _ => true,
        }
    })
}

/// The refusal of the profile screen: it names the field and repeats no value.
fn refused(field: &str) -> String {
    format!("invalid or nonportable profile field {field}; no values were logged")
}

/// The first part of a decision record the screen refuses, as `decisions[<id>].<part>`. A record
/// whose id may not be shown (no portable id, or one a secret screen matches) is named by its
/// position, counted from 0.
fn refused_decision(index: usize, d: &DecisionRecord) -> Option<String> {
    let source_known = ["repo", "user", "default"].contains(&d.source.as_str());
    let (part, _) = [
        ("id", portable_id(&d.id)),
        ("topic", bounded_decision_string(&d.topic)),
        ("value", command_value(&d.value)),
        ("source", source_known),
        ("scope", bounded_decision_string(&d.scope)),
    ]
    .into_iter()
    .find(|(_, ok)| !ok)?;
    let shown = portable_id(&d.id)
        && !crate::secret_shaped(&d.id)
        && crate::redact::redact_outgoing(&d.id).1 == 0;
    let name = if shown {
        d.id.clone()
    } else {
        format!("#{index}")
    };
    Some(format!("decisions[{name}].{part}"))
}

/// The refusal for an input that does not read as a [`Profile`]. It names the first key of
/// [`PROFILE_KEYS`] that is missing or has the wrong type, found by reading the smallest profile
/// with that one key as the input has it. An input that is no object, holds an unknown key (the
/// user's own word) or has no key to blame gets the sentence without a field. No text of the
/// input or of the parser is repeated.
pub fn input_refusal(input: &Value) -> String {
    let smallest = json!({
        "schema_version": 2, "purpose": "", "tools": [], "development_methods": [], "hosts": []
    });
    input
        .as_object()
        .filter(|map| map.keys().all(|k| managed_keys().any(|m| m == k.as_str())))
        .and_then(|map| {
            let key = managed_keys().find(|&key| {
                let mut probe = smallest.clone();
                match map.get(key) {
                    Some(value) => probe[key] = value.clone(),
                    None => {
                        probe.as_object_mut().expect("an object").remove(key);
                    }
                }
                Profile::deserialize(&probe).is_err()
            })?;
            let finer = map
                .get(key)
                .and_then(|v| crate::check_contract::misshapen(key, v));
            Some(finer.unwrap_or(key))
        })
        .map_or_else(
            || "invalid or nonportable profile; no values were logged".into(),
            refused,
        )
}

/// The hosts a profile may list (SPEC-20261118-profile-host-omp); one more entry than these is a
/// duplicate or an unknown name.
pub const KNOWN_HOSTS: [&str; 3] = ["claude", "codex", "omp"];

/// Accepts both schema versions so v1 files stay readable (fields default); a plan
/// input must be v2, which `plan` checks separately (REQ-03A-08).
fn validate(p: &Profile) -> Result<()> {
    if p.leader
        .as_ref()
        .is_some_and(|l| l.pr_check_interval_secs == Some(0))
    {
        return Err("leader pr_check_interval_secs must be a positive number".into());
    }
    if let Some(leader) = &p.leader {
        // A block that names neither key was refused before the round interval existed, too.
        if leader.pr_check_interval_secs.is_none() && leader.round_interval_secs.is_none() {
            return Err(refused("leader"));
        }
        if leader.round_interval_secs == Some(0) {
            return Err(refused("leader.round_interval_secs"));
        }
    }
    if let Some(language) = &p.language {
        crate::language::validate(language)?;
    }
    if let Some(detected) = &p.detected {
        crate::project_detect::validate(detected)?;
    }
    if let Some(scopes) = &p.scopes {
        crate::scopes::validate(scopes)?;
    }
    if let Some(w) = &p.work_flow {
        if !WORK_FLOWS.contains(&w.flow.as_str())
            || w.integration_branch
                .as_deref()
                .is_some_and(|b| !branch_name(b))
        {
            return Err("invalid work_flow setting; no values were logged".into());
        }
        // The reason names the key and the two words, never the value that was read.
        if w.land_verdict
            .as_deref()
            .is_some_and(|m| !LAND_VERDICT_MODES.contains(&m))
        {
            return Err(format!(
                "invalid work_flow setting: land_verdict must be {}; no values were logged",
                LAND_VERDICT_MODES.join(" or ")
            ));
        }
        if w.docs_gate
            .as_deref()
            .is_some_and(|m| !DOCS_GATE_MODES.contains(&m))
        {
            return Err(format!(
                "invalid work_flow setting: docs_gate must be {}; no values were logged",
                DOCS_GATE_MODES.join(" or ")
            ));
        }
        if w.card_check
            .as_deref()
            .is_some_and(|m| !CARD_CHECK_MODES.contains(&m))
        {
            return Err(format!(
                "invalid work_flow setting: card_check must be {}; no values were logged",
                CARD_CHECK_MODES.join(" or ")
            ));
        }
        // The reason names the key and the two words, never the value that was read.
        if w.team_mode.as_ref().is_some_and(|v| !v.is_boolean()) {
            return Err(
                "invalid work_flow setting: team_mode must be true or false; no values were logged"
                    .into(),
            );
        }
        if w.land_gate
            .as_deref()
            .is_some_and(|m| !LAND_GATE_MODES.contains(&m))
        {
            return Err(format!(
                "invalid work_flow setting: land_gate must be {}; no values were logged",
                LAND_GATE_MODES.join(" or ")
            ));
        }
        if w.p0_fast_path
            .as_deref()
            .is_some_and(|m| !P0_FAST_PATH_MODES.contains(&m))
        {
            return Err(format!(
                "invalid work_flow setting: p0_fast_path must be {}; no values were logged",
                P0_FAST_PATH_MODES.join(" or ")
            ));
        }
        if let Some(why) = sync_sources_problem(w) {
            return Err(format!(
                "invalid work_flow setting: sync_sources {why}; no values were logged"
            ));
        }
        if w.card_size_cap == Some(0) {
            return Err(
                "invalid work_flow setting: card_size_cap is at least 1; no values were logged"
                    .into(),
            );
        }
        if w.full_set_every == Some(0) {
            return Err(
                "invalid work_flow setting: full_set_every is at least 1; no values were logged"
                    .into(),
            );
        }
        if w.deny_python.as_deref().is_some_and(|t| {
            t.is_empty()
                || t.chars().count() > DENY_PYTHON_MAX_CHARS
                || t.chars().any(char::is_control)
        }) {
            return Err(format!(
                "invalid work_flow setting: deny_python is one line of 1 to {DENY_PYTHON_MAX_CHARS} characters without a control character; no values were logged"
            ));
        }
        if let Some(why) = w.guard.as_ref().and_then(guard_problem) {
            return Err(format!(
                "invalid work_flow setting: guard {why}; no values were logged"
            ));
        }
    }
    if let Some(r) = &p.lane_run {
        let pick = |v: &String| LANE_RUNS.contains(&v.as_str());
        if !r.default.as_ref().is_none_or(pick)
            || !r
                .lanes
                .iter()
                .all(|(lane, v)| crate::lane_registry::valid_name(lane) && pick(v))
        {
            return Err("invalid lane_run setting; no values were logged".into());
        }
    }
    if let Some(versioning) = &p.versioning {
        crate::versioning::validate(versioning)?;
        // The format is plain profile text: no path, no secret shape.
        if versioning.format.as_ref().is_some_and(|f| !portable(f)) {
            return Err(refused("versioning.format"));
        }
    }
    if let Some(paths) = &p.test_paths {
        crate::tdd::validate_declared(paths)?;
    }
    if let Some(answers) = &p.ci {
        crate::project_ci::validate_answers(answers)?;
    }
    if let Some(checks) = &p.checks {
        crate::project_ci::validate_checks(&crate::project_ci::entries(checks))?;
    }
    crate::check_contract::validate(
        p.structure.as_ref(),
        p.checks.as_deref().unwrap_or_default(),
    )
    .map_err(refused)?;
    if let Some(files) = &p.shared_files {
        validate_shared_files(files)?;
    }
    if let Some(list) = &p.forbidden_paths {
        validate_forbidden_paths(list)?;
    }
    let texts = |v: &[String]| !v.is_empty() && v.len() <= 32 && v.iter().all(|s| portable(s));
    let hosts_ok = !p.hosts.is_empty()
        && p.hosts.len() <= KNOWN_HOSTS.len()
        && p.hosts.iter().all(|s| KNOWN_HOSTS.contains(&s.as_str()));
    let revision_ok = p
        .interview_revision
        .as_ref()
        .is_none_or(|s| portable(s) && s.len() <= REVISION_LIMIT);
    // In the order of [`PROFILE_KEYS`]: the first refused key is the one named.
    let keys = [
        ("schema_version", matches!(p.schema_version, 1 | 2)),
        ("project_id", portable_id(&p.project_id)),
        ("purpose", portable(&p.purpose)),
        ("tools", texts(&p.tools)),
        ("development_methods", texts(&p.development_methods)),
        ("hosts", hosts_ok),
        (
            "package_pin",
            p.package_pin.as_ref().is_none_or(|s| valid_digest(s)),
        ),
        ("interview_revision", revision_ok),
        ("decisions", p.decisions.len() <= DECISION_ITEM_LIMIT),
    ];
    if let Some((key, _)) = keys.iter().find(|(_, ok)| !ok) {
        return Err(refused(key));
    }
    let mut records = p.decisions.iter().enumerate();
    if let Some(field) = records.find_map(|(i, d)| refused_decision(i, d)) {
        return Err(refused(&field));
    }
    for (key, number) in [
        ("context_max_bytes", p.context_max_bytes),
        ("archive_grace_days", p.archive_grace_days),
        ("stale_draft_days", p.stale_draft_days),
        ("lease_sweep_hours", p.lease_sweep_hours),
    ] {
        if number == Some(0) {
            return Err(refused(key));
        }
    }
    Ok(())
}

/// Resolves a path under `.moai-cli/` and refuses symlinks on the state directory or
/// the path itself.
fn state_path(root: &Path, rel: &str) -> Result<PathBuf> {
    let root = crate::apply::canonical_plain(root).map_err(|_| "project directory unavailable")?;
    if !root.is_dir() {
        return Err("project must be a directory".into());
    }
    let dir = crate::state_root::path(&root, "");
    let full = dir.join(rel);
    for path in [&dir, &full] {
        match crate::apply::retrying_transient(|| fs::symlink_metadata(path)) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err("symlink target refused".into())
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(crate::apply::metadata_unavailable(&e, path)),
        }
    }
    Ok(full)
}
fn target(root: &Path) -> Result<PathBuf> {
    state_path(root, "project.yaml")
}

/// The words `read_profile` fails with when the project has no profile file at all.
pub const PROFILE_MISSING: &str = "project profile missing";

/// The folder (`.moai` or `.moai-cli`) whose `project.yaml` a READER opens
/// (SPEC-20261121-mixed-profile-read). A writer follows the read in a mixed layout (the delta
/// audit's B4): `project-apply` updates the newer profile and the older one is left untouched,
/// so what a write changes is what every reader then sees. A reader takes the newer layout's
/// profile when both `.moai/project.yaml` and `.moai-cli/project.yaml` are regular files
/// (neither the file nor the `.moai` folder a link) and the layout is not yet `rust` (its
/// marker may be missing, e.g. a worktree where the marker is ignored by git); otherwise the
/// layout's own folder, exactly as before.
fn read_dir(root: &Path) -> Result<&'static str> {
    let root = crate::apply::canonical_plain(root).map_err(|_| "project directory unavailable")?;
    let own = crate::state_root::dir(&root);
    let regular = |dir: &str| {
        let folder = root.join(dir);
        fs::symlink_metadata(&folder).is_ok_and(|m| m.file_type().is_dir())
            && fs::symlink_metadata(folder.join("project.yaml"))
                .is_ok_and(|m| m.file_type().is_file())
    };
    if own != crate::state_root::MOAI_DIR
        && regular(crate::state_root::MOAI_DIR)
        && regular(crate::state_root::EARLIER_PROJECT_DIR)
    {
        Ok(crate::state_root::MOAI_DIR)
    } else {
        Ok(own)
    }
}

/// The project-relative path of the profile a reader opens, for messages (`.moai/project.yaml`).
pub fn read_rel(root: &Path) -> String {
    format!(
        "{}/project.yaml",
        read_dir(root).unwrap_or(crate::state_root::EARLIER_PROJECT_DIR)
    )
}

/// The files `project-apply` writes for `p`, in order, as (project-relative path, `create` or
/// `update`): the marker of a new project, the profile and the profile baseline. The run's own
/// receipt is not listed (its name carries the request id), and a plan that is `unchanged` or a
/// conflict writes none of these. The apply asks for HOME confirmation over this list and the
/// `profile` step of `project-update-plan` previews it, so the two cannot differ (C-733).
pub fn planned_writes(root: &Path, p: &Plan) -> Vec<(String, &'static str)> {
    if !matches!(p.action.as_str(), "create" | "update") {
        return Vec::new();
    }
    let put = |rel: String| {
        let action = if fs::symlink_metadata(root.join(&rel)).is_ok() {
            "update"
        } else {
            "create"
        };
        (rel, action)
    };
    let mut out = Vec::new();
    if p.action == "create" && crate::state_root::is_new_project(root) {
        out.push(put(crate::state_root::rel(
            root,
            crate::state_root::RUST_MARKER,
        )));
    }
    out.push(put(if p.action == "create" {
        crate::state_root::rel(root, "project.yaml")
    } else {
        read_rel(root)
    }));
    out.push(put(crate::state_root::rel(
        root,
        "manifests/profile-baseline.json",
    )));
    out
}

fn read_target(root: &Path) -> Result<PathBuf> {
    // `target` keeps the symlink and directory refusals of the layout's own folder.
    let own = target(root)?;
    let dir = read_dir(root)?;
    if dir == crate::state_root::MOAI_DIR && crate::state_root::dir(root) != dir {
        Ok(crate::apply::canonical_plain(root)
            .map_err(|_| "project directory unavailable")?
            .join(dir)
            .join("project.yaml"))
    } else {
        Ok(own)
    }
}

/// Whether a reader — and, since the delta audit's B4, a writer — picks the newer `.moai`
/// profile: both profiles are regular files and the layout is not `rust` (the mixed branch of
/// [`read_dir`]). Recovery uses it to keep exactly the profile path a mixed-layout apply wrote
/// (src/apply.rs).
pub fn reads_newer_profile(root: &Path) -> bool {
    crate::state_root::dir(root) != crate::state_root::MOAI_DIR
        && read_dir(root).is_ok_and(|d| d == crate::state_root::MOAI_DIR)
}

/// The bytes of the profile a reader opens ([`read_target`]): `Ok(None)` when the chosen file
/// is not there. The existence checks of readers that only want to know whether a profile is
/// there use this, so they look at the folder that is actually read (the delta audit's N2).
pub fn chosen_profile(root: &Path) -> Result<Option<Vec<u8>>> {
    profile_bytes(root)
}

/// The bytes at [`read_target`], with the read's own errors named by the file (`target read
/// failed` and `target metadata unavailable` said neither before — the delta audit's R2).
fn profile_bytes(root: &Path) -> Result<Option<Vec<u8>>> {
    read(&read_target(root)?).map_err(|e| format!("{}: {e}", read_rel(root)))
}

/// In a mixed layout both profiles belong to one check: each must read and parse (a failure is
/// named `{folder}/project.yaml: reason`) and both must name the same `project_id` — anything
/// else refuses the read, naming both files and both ids (the delta audit's N3). One profile,
/// or two that agree, is fine; a rust layout owns `.moai` outright and has no twin to check.
fn mixed_layout_ids(root: &Path) -> Result<()> {
    let root = crate::apply::canonical_plain(root).map_err(|_| "project directory unavailable")?;
    // A rust layout owns `.moai` outright: the earlier folder is legacy data, not a twin, and
    // the check lives only where both files exist (the mixed branch of `read_dir`).
    if crate::state_root::dir(&root) == crate::state_root::MOAI_DIR {
        return Ok(());
    }
    let regular = |dir: &str| {
        let folder = root.join(dir);
        fs::symlink_metadata(&folder).is_ok_and(|m| m.file_type().is_dir())
            && fs::symlink_metadata(folder.join("project.yaml"))
                .is_ok_and(|m| m.file_type().is_file())
    };
    if !(regular(crate::state_root::MOAI_DIR) && regular(crate::state_root::EARLIER_PROJECT_DIR)) {
        return Ok(());
    }
    let mut ids: Vec<(&'static str, String)> = Vec::new();
    for name in [
        crate::state_root::MOAI_DIR,
        crate::state_root::EARLIER_PROJECT_DIR,
    ] {
        let path = root.join(name).join("project.yaml");
        let bytes = read(&path)
            .map_err(|e| format!("{name}/project.yaml: {e}"))?
            .ok_or_else(|| format!("{name}/project.yaml: {PROFILE_MISSING}"))?;
        let id = crate::project_id::of_profile_bytes(&bytes)
            .map_err(|e| format!("{name}/project.yaml: {e}"))?;
        ids.push((name, id));
    }
    match ids.as_slice() {
        [(a_name, a), (b_name, b)] if a != b => Err(format!(
            "the two profiles name different projects: {a_name}/project.yaml has `{a}`, \
             {b_name}/project.yaml has `{b}`"
        )),
        _ => Ok(()),
    }
}
fn baseline_path(root: &Path) -> Result<PathBuf> {
    state_path(root, "manifests/profile-baseline.json")
}
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match crate::apply::retrying_transient(|| fs::metadata(path)) {
        Ok(m) if !m.is_file() || m.len() > LIMIT => {
            Err("target is not a bounded regular file".into())
        }
        Ok(_) => fs::read(path)
            .map(Some)
            .map_err(|_| "target read failed".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(crate::apply::metadata_unavailable(&e, path)),
    }
}
fn read_baseline(root: &Path) -> Result<Option<Value>> {
    let Ok(Some(bytes)) = read(&baseline_path(root)?) else {
        return Ok(None);
    };
    let Ok(record) = serde_json::from_slice::<BaselineRecord>(&bytes) else {
        return Ok(None);
    };
    if record.schema_version != 1
        || !valid_digest(&record.profile_digest)
        || !record.profile.is_object()
    {
        return Ok(None);
    }
    Ok(Some(record.profile))
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum KeyDecision {
    KeepCurrent,
    Apply,
    Conflict,
}

/// The baseline/current/desired table from `agents.rs decide()`. The 01-B refactor
/// (#1989) landed a shared `apply::decide`, but it compares digests; this table keeps
/// the same semantics for JSON key values, mirrored on purpose. Missing values are
/// distinct from present values, and drift away from the baseline is never overwritten
/// (REQ-03A-03).
fn decide(
    baseline: Option<&Value>,
    current: Option<&Value>,
    desired: Option<&Value>,
) -> KeyDecision {
    if current == desired || desired == baseline {
        KeyDecision::KeepCurrent
    } else if current == baseline {
        KeyDecision::Apply
    } else {
        KeyDecision::Conflict
    }
}

/// Whether the saved `hosts` still hold a retired host and the desired list is exactly the saved
/// one without it: such a key is MoAI-owned state moving off a retired host, never a user edit.
fn retired_hosts_update(active: &[&str], current: Option<&Value>, desired: Option<&Value>) -> bool {
    let names = |v: Option<&Value>| -> Option<Vec<String>> {
        v?.as_array()?
            .iter()
            .map(|h| h.as_str().map(str::to_string))
            .collect()
    };
    let (Some(saved), Some(wanted)) = (names(current), names(desired)) else {
        return false;
    };
    let mut filtered = saved.clone();
    crate::retired_hosts::retire_hosts(&mut filtered, active);
    filtered != saved && filtered == wanted
}

fn compute_delta(
    active: &[&str],
    baseline: Option<&Value>,
    current: Option<&Value>,
    desired: &Value,
) -> Delta {
    let empty = Map::new();
    let desired_map = desired.as_object().unwrap_or(&empty);
    let current_map = current.and_then(Value::as_object);
    let baseline_map = baseline.and_then(Value::as_object);
    let mut delta = Delta::default();
    for &(key, additive) in PROFILE_KEYS {
        let d = desired_map.get(key);
        let c = current_map.and_then(|m| m.get(key));
        let b = baseline_map.and_then(|m| m.get(key));
        // An additive key absent from desired, current and baseline is left out of the delta.
        if additive && d.is_none() && c.is_none() && b.is_none() {
            continue;
        }
        // schema_version is MoAI-owned schema state, never user content (leader decision
        // on the #2052 audit): a v1 file upgrades to v2 even without a baseline. The
        // machine-recorded `detected` key applies without a baseline too (C-1064 REQ-7:
        // a fresh worktree has no baseline file and detected facts are project_detect's,
        // never user content), while every other user-owned key keeps the conservative
        // no-baseline conflict.
        let decision = if key == "schema_version" {
            if c == d {
                KeyDecision::KeepCurrent
            } else {
                KeyDecision::Apply
            }
        } else if (key == "hosts" && retired_hosts_update(active, c, d))
            || (key == "work_flow" && flow_migration(c, d))
            || (key == "detected" && baseline.is_none() && c != d)
        {
            KeyDecision::Apply
        } else {
            decide(b, c, d)
        };
        match decision {
            KeyDecision::KeepCurrent => delta.unchanged.push(key.into()),
            KeyDecision::Apply => match (c.is_some(), d.is_some()) {
                (false, true) => delta.added.push(key.into()),
                (true, false) => delta.removed.push(key.into()),
                _ => delta.changed.push(key.into()),
            },
            KeyDecision::Conflict => delta.conflict.push(key.into()),
        }
    }
    for list in [
        &mut delta.added,
        &mut delta.changed,
        &mut delta.removed,
        &mut delta.unchanged,
        &mut delta.conflict,
    ] {
        list.sort();
    }
    delta
}

/// Managed keys where the current file and the baseline disagree (#2590). Needs both: with
/// no baseline every key is already treated as user-edited, and with no file there is
/// nothing to drift. An additive key absent from both is skipped like in the delta.
fn compute_drift(baseline: Option<&Value>, current: Option<&Value>) -> Vec<String> {
    let (Some(b), Some(c)) = (
        baseline.and_then(Value::as_object),
        current.and_then(Value::as_object),
    ) else {
        return Vec::new();
    };
    let mut drift: Vec<String> = managed_keys()
        .filter(|key| b.get(*key) != c.get(*key))
        .map(String::from)
        .collect();
    drift.sort();
    drift
}

fn plan_digest(p: &Plan) -> String {
    let base = (
        p.protocol_version,
        &p.profile,
        &p.expected_sha256,
        &p.target_binding,
        &p.action,
        &p.delta,
        &p.drift,
    );
    // The dropped list joins the digest only when it is not empty (REQ-10): a plan that drops
    // nothing keeps its earlier digest, and one that drops something cannot lose the list.
    let bytes = if p.dropped_manifests.is_empty() {
        serde_json::to_vec(&base)
    } else {
        serde_json::to_vec(&(base, &p.dropped_manifests))
    };
    digest(&bytes.expect("typed plan"))
}

/// The recorded `detected.manifests` entries that applying the plan's `detected` key leaves
/// out, sorted (REQ-9). Only a key the plan applies (`changed` or `removed`) can drop anything:
/// a hand-edited key is a conflict that is kept, and an unchanged key keeps its list.
fn dropped_manifests(delta: &Delta, current: Option<&Value>, desired: &Value) -> Vec<String> {
    if !delta
        .changed
        .iter()
        .chain(&delta.removed)
        .any(|key| key == "detected")
    {
        return Vec::new();
    }
    let listed = |v: Option<&Value>| -> Vec<String> {
        v.and_then(|v| v.get("detected"))
            .and_then(|d| d.get("manifests"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str().map(String::from))
            .collect()
    };
    let kept = listed(Some(desired));
    let mut dropped: Vec<String> = listed(current)
        .into_iter()
        .filter(|m| !kept.contains(m))
        .collect();
    dropped.sort();
    dropped.dedup();
    dropped
}
pub fn plan(root: &Path, profile: Profile) -> Result<Plan> {
    plan_in(&KNOWN_HOSTS, root, profile)
}

/// [`plan`] for a place whose active hosts are `active`: retired hosts in the input are filtered
/// like a read, and a saved profile that still holds one gets the filtered `hosts` as an update.
pub fn plan_in(active: &[&str], root: &Path, mut profile: Profile) -> Result<Plan> {
    crate::retired_hosts::retire_hosts(&mut profile.hosts, active);
    if let Some(wf) = profile.work_flow.as_mut() {
        wf.flow = migrate_flow(&wf.flow);
    }
    if profile.project_id.is_empty() {
        profile.project_id = match existing_project_id(root)? {
            Some(id) => id,
            None => crate::project_id::new_id()?,
        };
    }
    // C-715: a profile that carries no `detected` (the interview answers alone) is planned
    // with the facts `project_detect::detect` finds, so the one apply writes them and the
    // next `project-update-plan` reads the profile step `unchanged` instead of `ready`
    // again. A profile that already carries `detected` is kept exactly as given.
    // `@cc:careful` the fill runs for every `plan_in` caller (the first-launch default
    // profile included). A detection failure leaves `detected` unset and the plan goes on
    // (C-726): detection is a best-effort enrichment, never a plan blocker — a symlinked
    // project root (the HOME-link first run) refuses detection on purpose, and failing the
    // whole plan there would keep `project-plan` from ever reaching the HOME confirmation.
    if profile.detected.is_none() {
        profile.detected = crate::project_detect::detect(root).ok();
    }
    validate(&profile)?;
    if profile.schema_version != 2 {
        return Err(refused("schema_version"));
    }
    let old = profile_bytes(root)?;
    let current = match &old {
        None => None,
        Some(bytes) => {
            // JSON is a YAML 1.2 subset. General YAML and comments are preserved by refusing edits (REQ-03A-04).
            let value: Value = serde_json::from_slice(bytes)
                .map_err(|_| "existing YAML requires preservation review")?;
            if !value.is_object() {
                return Err("invalid profile object".into());
            }
            Some(value)
        }
    };
    let baseline = read_baseline(root)?;
    let desired = serde_json::to_value(&profile).expect("typed profile");
    let delta = compute_delta(active, baseline.as_ref(), current.as_ref(), &desired);
    let drift = compute_drift(baseline.as_ref(), current.as_ref());
    let dropped_manifests = dropped_manifests(&delta, current.as_ref(), &desired);
    let action = if !delta.conflict.is_empty() {
        "conflict"
    } else if old.is_none() {
        "create"
    } else if delta.added.is_empty() && delta.changed.is_empty() && delta.removed.is_empty() {
        "unchanged"
    } else {
        "update"
    };
    let binding = digest(
        read_target(root)?
            .to_str()
            .ok_or("non UTF-8 project path")?
            .as_bytes(),
    );
    let mut p = Plan {
        protocol_version: 1,
        profile,
        target_binding: binding,
        expected_sha256: old.as_deref().map(digest),
        action: action.into(),
        delta,
        drift,
        dropped_manifests,
        plan_digest: String::new(),
    };
    p.plan_digest = plan_digest(&p);
    Ok(p)
}

/// C-105 slice 2 (SPEC-20261119-plan-remote-branch): whether the profile's integration
/// branch exists on the project's remote, and how far it sits behind the remote's default
/// branch. Called by the `project-plan` entry only — `project-update-plan` shares `plan()`
/// but must not run `git ls-remote` (a network call) in its preview (audit B4). A name that
/// must never reach git as an argument (leading `-`, whitespace, `..`, over 100 bytes,
/// `HEAD`) is refused without running any git command (the profile validation refuses it
/// first — this is the second layer for internal callers); a repository or a remote that is
/// missing answers `None` (the plan output stays as it was); a git failure becomes an
/// `unavailable` warning and the plan still succeeds. The remote check never prompts on
/// the terminal (`GIT_TERMINAL_PROMPT=0`) and never waits forever: the wait is bounded
/// (audit B6) and the child's process group is killed when it lapses; tests shrink the
/// bound with `MOAI_GIT_TIMEOUT_SECS`, the same injection shape as `MOAI_FORGE_GH_BIN`.
/// Only fixed words and verified 40-hex
/// SHAs travel as git arguments — the branch name never does.
pub fn plan_work_flow_remote(root: &Path, work_flow: Option<&WorkFlowSettings>) -> Option<Value> {
    let branch = work_flow?.integration_branch.as_deref()?;
    if !branch_name(branch) {
        return Some(json!({
            "on_remote": false,
            "warnings": [format!(
                "refused: the integration branch is not a safe branch name; no git command ran for it"
            )],
        }));
    }
    let git = |args: &[&str]| -> std::result::Result<String, String> {
        let timeout = std::env::var("MOAI_GIT_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(10);
        let mut cmd = Command::new(crate::program::resolve("git"));
        crate::identity::scrub_git_env(&mut cmd);
        // Its own process group, so everything a remote check starts can be ended with it.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let mut child = cmd
            .env("GIT_TERMINAL_PROMPT", "0")
            .arg("-C")
            .arg(root)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run git: {e}"))?;
        // Readers hand their bytes over a channel, so a full pipe cannot deadlock the wait.
        let drain = |pipe: Option<Box<dyn Read + Send>>| {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                if let Some(mut p) = pipe {
                    let _ = p.read_to_end(&mut buf);
                }
                let _ = tx.send(buf);
            });
            rx
        };
        let stdout = drain(
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
        );
        let stderr = drain(
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
        );
        let deadline = Instant::now() + Duration::from_secs(timeout);
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) if Instant::now() >= deadline => {
                    // The group goes with it, so an ssh or helper the remote check started
                    // cannot outlive the timeout holding the pipes.
                    #[cfg(unix)]
                    {
                        let _ = Command::new("kill")
                            .args(["-KILL", "--", &format!("-{}", child.id())])
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("timed out after {timeout}s"));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => return Err("git wait failed".to_string()),
            }
        };
        let grace = Duration::from_millis(500);
        let out = stdout.recv_timeout(grace).unwrap_or_default();
        let err_out = stderr.recv_timeout(grace).unwrap_or_default();
        let Some(s) = status else {
            return Err("git wait failed".to_string());
        };
        if s.success() {
            Ok(String::from_utf8_lossy(&out).into_owned())
        } else {
            Err(String::from_utf8_lossy(&err_out).trim().to_string())
        }
    };
    // REQ-5: nothing to check without a repository and a remote.
    let has_remote = git(&["remote"])
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if !has_remote {
        return None;
    }
    let ls = match git(&["ls-remote", "--symref", "origin"]) {
        Ok(s) => s,
        Err(e) => {
            return Some(json!({
                "on_remote": false,
                "warnings": [format!("unavailable: git ls-remote failed: {e}")],
            }))
        }
    };
    let is_sha = |s: &str| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let mut on_remote = false;
    let mut default_target: Option<String> = None;
    let mut default_sha: Option<&str> = None;
    let mut branch_sha: Option<&str> = None;
    for line in ls.lines() {
        // `--symref` prints the symref first, as `ref: <target>\tHEAD`; the ref lines follow
        // as `<sha>\t<ref>`.
        let Some((value, r)) = line.split_once('\t') else {
            continue;
        };
        if r == "HEAD" {
            // The symref line (`ref: <target>\tHEAD`) names the default branch; the plain
            // `HEAD` sha line after it carries no target and must not reset ours.
            if let Some(target) = value.strip_prefix("ref: ") {
                default_target = Some(target.to_string());
            }
        } else if r == format!("refs/heads/{branch}") && is_sha(value) {
            on_remote = true;
            branch_sha = Some(value);
        } else if default_target.as_deref() == Some(r) && is_sha(value) {
            default_sha = Some(value);
        }
    }
    let mut warnings: Vec<String> = Vec::new();
    if on_remote {
        // Audit B1: a measurement that cannot run is a warning, never silence — a stale
        // local clone (the objects missing) used to read as a healthy branch.
        if let (Some(b), Some(d)) = (branch_sha, default_sha) {
            match git(&["rev-list", "--count", &format!("{b}..{d}")]) {
                Ok(count) => match count.trim().parse::<u64>() {
                    Ok(n) if n > 0 => warnings.push(format!(
                        "behind: {branch} is {n} commits behind the remote default branch"
                    )),
                    Ok(_) => {}
                    Err(_) => warnings.push(
                        "unavailable: could not read the behind count from git rev-list output"
                            .to_string(),
                    ),
                },
                Err(e) => warnings.push(format!(
                    "unavailable: could not measure how far {branch} is behind: {e}"
                )),
            }
        }
    } else {
        warnings.push(format!(
            "missing: {branch} does not exist on the remote the branches go to"
        ));
    }
    Some(json!({"on_remote": on_remote, "warnings": warnings}))
}

/// Rebuilds the profile object for an `update`: applied keys take the desired value,
/// user-preserved keys and unknown user keys stay byte-for-byte as they are.
/// `serde_json` runs with `preserve_order` (Issue #1992, leader RC1 decision H1 = B),
/// so existing keys keep their file order and keys `delta.added` appends them at the
/// end of the object.
fn splice_update(current: &[u8], desired: &Value, delta: &Delta) -> Result<Vec<u8>> {
    let mut value: Value = serde_json::from_slice(current)
        .map_err(|_| "existing YAML requires preservation review")?;
    let map = value.as_object_mut().ok_or("invalid profile object")?;
    let desired_map = desired.as_object().ok_or("invalid profile object")?;
    for key in delta.added.iter().chain(&delta.changed) {
        let v = desired_map.get(key).ok_or("invalid profile object")?;
        map.insert(key.clone(), v.clone());
    }
    for key in &delta.removed {
        map.remove(key);
    }
    let mut out = serde_json::to_vec_pretty(&value).map_err(|_| "encode failed")?;
    out.push(b'\n');
    Ok(out)
}

/// Publishes `after` through the 01-B apply engine (#2071): a replace when the plan saw
/// bytes, an exclusive create when it saw none. The plan's bytes are checked here first,
/// so a change since the preview keeps its stale-plan message; the engine re-checks after
/// staging.
fn write_replace(path: &Path, before: Option<&[u8]>, after: &[u8]) -> Result<()> {
    if read(path)?.as_deref() != before {
        return Err("target changed since plan; re-preview required".into());
    }
    match before {
        Some(_) => crate::apply::publish_replace(path, before, after),
        None => crate::apply::publish_exclusive(path, after),
    }
}

fn write_baseline(
    root: &Path,
    bytes: &[u8],
    profile_value: &Value,
) -> Result<(Option<String>, String)> {
    let record = json!({
        "schema_version": 1,
        "profile_digest": digest(bytes),
        "profile": profile_value,
    });
    let mut out = serde_json::to_vec_pretty(&record).map_err(|_| "encode failed")?;
    out.push(b'\n');
    let path = baseline_path(root)?;
    fs::create_dir_all(path.parent().expect("baseline parent"))
        .map_err(|_| "project state directory unavailable")?;
    let before = read(&path)?;
    let before_digest = before.as_deref().map(digest);
    write_replace(&path, before.as_deref(), &out)?;
    Ok((before_digest, digest(&out)))
}

pub fn apply(root: &Path, p: Plan, confirmed: &str, permission: &str) -> Result<Value> {
    apply_in(&KNOWN_HOSTS, root, p, confirmed, permission)
}

/// [`apply`] for a place whose active hosts are `active`.
pub fn apply_in(
    active: &[&str],
    root: &Path,
    p: Plan,
    confirmed: &str,
    permission: &str,
) -> Result<Value> {
    apply_in_asking(
        active,
        root,
        p,
        confirmed,
        permission,
        crate::apply::HomeAsk::Never,
    )
}

/// [`apply`] for the command `project-apply`: a HOME file among its writes waits for the
/// confirmation (SPEC-20261202-home-root-apply-confirm).
pub fn apply_asking(
    root: &Path,
    p: Plan,
    confirmed: &str,
    permission: &str,
    ask: crate::apply::HomeAsk,
) -> Result<Value> {
    apply_in_asking(&KNOWN_HOSTS, root, p, confirmed, permission, ask)
}

/// [`apply_in`] with the treatment of the HOME files it writes.
pub fn apply_in_asking(
    active: &[&str],
    root: &Path,
    p: Plan,
    confirmed: &str,
    permission: &str,
    ask: crate::apply::HomeAsk,
) -> Result<Value> {
    // Caller authorization remains host-owned; this reference is not an authorization verifier.
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    let current_plan = plan_in(active, root, p.profile.clone())?;
    if p.protocol_version != 1
        || confirmed != p.plan_digest
        || plan_digest(&p) != p.plan_digest
        || current_plan.plan_digest != p.plan_digest
    {
        return Err("stale or altered plan; re-preview required".into());
    }
    // SPEC-20261127-home-write-check REQ-32: asked before the first change, so a refused HOME
    // behind a switched receipt store leaves the project as it was.
    crate::apply::check_switched_receipts(root)?;
    // The receipt of a create or an update goes to the store the new profile names, which the
    // profile on disk may not name yet.
    if matches!(p.action.as_str(), "create" | "update") {
        crate::apply::check_switched_receipts_of_id(&p.profile.project_id)?;
    }
    // SPEC-20261202-home-root-apply-confirm: the files this run writes, asked before the first
    // change. A refused conflict is answered below as before; its receipt is the one write that
    // waits for the confirmation.
    let home_asked = {
        let mut writes: Vec<_> = planned_writes(root, &p)
            .into_iter()
            .map(|(rel, action)| {
                let action = if action == "update" {
                    "replace"
                } else {
                    "create"
                };
                crate::apply::HomeWrite::at(root, action, &rel)
            })
            .collect();
        let asked = crate::apply::HomeWrite::receipt(root).and_then(|receipt| {
            writes.push(receipt);
            crate::apply::confirm_home_writes(
                root,
                "project-apply",
                p.plan_digest.as_bytes(),
                &writes,
                ask,
            )
        });
        if p.action != "conflict" {
            asked.clone()?;
        }
        asked
    };
    // #2696 C2b: the first profile of a project with no state makes `.moai/` and its marker
    // first, so the paths below and every later writer resolve to `.moai`.
    if p.action == "create" {
        crate::state_root::adopt_new(root, "project-apply")?;
    }
    // Writes follow reads in a mixed layout (the delta audit's B4): the receipt names the
    // profile that was actually written.
    let target_rel = read_rel(root);
    let baseline_rel = crate::state_root::rel(root, "manifests/profile-baseline.json");
    if p.action == "conflict" {
        // REQ-03A-03: the user-edited keys are named, never their values; nothing is
        // written. REQ-01B-01 mirrored: the refused outcome is recorded so 04-C recovery
        // tooling can see why nothing was applied.
        let request_id = crate::apply::new_request_id("project.apply", &p.plan_digest);
        let mut receipt = crate::apply::Receipt::new(&request_id, "project.apply", root);
        receipt.entry(
            &target_rel,
            "conflict",
            p.expected_sha256.as_deref(),
            None,
            false,
            Some(format!(
                "user-edited keys ({}) preserved",
                p.delta.conflict.join(", ")
            )),
        );
        receipt.status = "refused".into();
        let mut message = format!(
            "conflict in project.yaml: user-edited keys ({}) preserved; nothing applied",
            p.delta.conflict.join(", ")
        );
        // A HOME receipt that was not confirmed is not written; the answer stays the conflict.
        if home_asked.is_ok() {
            if let Err(e) = receipt.save(root) {
                message.push_str(&format!("; receipt not recorded: {e}"));
            }
        }
        return Err(message);
    }
    let request_id = crate::apply::new_request_id("project.apply", &p.plan_digest);
    let mut receipt = crate::apply::Receipt::new(&request_id, "project.apply", root);
    if p.action == "unchanged" {
        // REQ-01B-10: a re-run writes nothing; the receipt records zero publishes.
        let bytes = profile_bytes(root)?.unwrap_or_default();
        receipt.entry(
            &target_rel,
            "unchanged",
            Some(&digest(&bytes)),
            Some(&digest(&bytes)),
            false,
            None,
        );
        receipt.status = "complete".into();
        receipt
            .save(root)
            .map_err(|e| format!("receipt not recorded: {e}"))?;
        return Ok(json!({
            "state": "unchanged",
            "profile_digest": digest(&bytes),
            "interview_revision": p.profile.interview_revision,
            "host_verified": false,
            "receipt": request_id
        }));
    }
    let desired = serde_json::to_value(&p.profile).expect("typed profile");
    let (bytes, state) = match p.action.as_str() {
        "create" => {
            let mut bytes = serde_json::to_vec_pretty(&p.profile).expect("typed profile");
            bytes.push(b'\n');
            (bytes, "created")
        }
        "update" => {
            // REQ-03A-05: replace only when the file still hashes to the plan's expectation.
            let current =
                profile_bytes(root)?.ok_or("stale or altered plan; re-preview required")?;
            if Some(digest(&current)) != p.expected_sha256 {
                return Err("stale or altered plan; re-preview required".into());
            }
            (splice_update(&current, &desired, &p.delta)?, "updated")
        }
        _ => return Err("unknown plan action; re-preview required".into()),
    };
    let path = read_target(root)?;
    fs::create_dir_all(path.parent().expect("target parent"))
        .map_err(|_| "project state directory unavailable")?;
    let path = read_target(root)?;
    let before = read(&path).map_err(|e| format!("{}: {e}", read_rel(root)))?;
    let before_digest = before.as_deref().map(digest);
    // REQ-01B-08: keep the before bytes before publishing so recovery can restore
    // content; a created file needs no backup (recovery removes it).
    if let Some(b) = before.as_deref() {
        if let Err(e) = crate::apply::save_before_bytes(root, &request_id, &target_rel, b) {
            receipt.entry(
                &target_rel,
                &p.action,
                before_digest.as_deref(),
                None,
                false,
                Some(e.clone()),
            );
            receipt.status = "partial".into();
            let message = format!("backup of {target_rel} before publish failed: {e}");
            return Err(match receipt.save(root) {
                Ok(()) => message,
                Err(se) => format!("{message}; receipt not recorded: {se}"),
            });
        }
    }
    if let Err(e) = write_replace(&path, before.as_deref(), &bytes) {
        receipt.entry(
            &target_rel,
            &p.action,
            before_digest.as_deref(),
            None,
            false,
            Some(e.clone()),
        );
        receipt.status = "partial".into();
        return Err(match receipt.save(root) {
            Ok(()) => e,
            Err(se) => format!("{e}; receipt not recorded: {se}"),
        });
    }
    receipt.entry(
        &target_rel,
        &p.action,
        before_digest.as_deref(),
        Some(&digest(&bytes)),
        true,
        None,
    );
    // The baseline record lives under manifests/ and coexists with the 01-B receipt
    // store under receipts/. REQ-01B-08 mirrored for the record itself: a replaced
    // baseline keeps its before bytes, so recovery restores the whole pre-update state
    // instead of stopping halfway between project.yaml and the baseline.
    let baseline_before_bytes = read(&baseline_path(root)?).ok().flatten();
    if let Some(b) = baseline_before_bytes.as_deref() {
        if let Err(e) = crate::apply::save_before_bytes(root, &request_id, &baseline_rel, b) {
            receipt.entry(&baseline_rel, "replace", None, None, false, Some(e.clone()));
            receipt.status = "partial".into();
            let message = format!(
                "partial apply: applied [project.yaml]; failed at {baseline_rel} backup: {e}"
            );
            return Err(match receipt.save(root) {
                Ok(()) => message,
                Err(se) => format!("{message}; receipt not recorded: {se}"),
            });
        }
    }
    match write_baseline(root, &bytes, &desired) {
        Ok((baseline_before_digest, after_baseline)) => {
            receipt.entry(
                &baseline_rel,
                if baseline_before_digest.is_some() {
                    "replace"
                } else {
                    "create"
                },
                baseline_before_digest.as_deref(),
                Some(&after_baseline),
                true,
                None,
            );
            receipt.status = "complete".into();
        }
        Err(e) => {
            receipt.entry(&baseline_rel, "create", None, None, false, Some(e.clone()));
            receipt.status = "partial".into();
            let message =
                format!("partial apply: applied [project.yaml]; failed at {baseline_rel}: {e}");
            return Err(match receipt.save(root) {
                Ok(()) => message,
                Err(se) => format!("{message}; receipt not recorded: {se}"),
            });
        }
    }
    if let Err(e) = receipt.save(root) {
        return Err(format!(
            "published {target_rel} but its receipt was not recorded: {e}"
        ));
    }
    Ok(json!({
        "state": state,
        "profile_digest": digest(&bytes),
        "interview_revision": p.profile.interview_revision,
        "host_verified": false,
        "receipt": request_id,
        "next_actions": [format!(
            "update profile_sha256 and interview_revision in {} through the 03-C generation apply; project.apply does not write the manifest",
            crate::state_root::rel(root, "manifests/generation.json")
        )]
    }))
}

/// The `project_id` of the profile file that is already there: `Ok(None)` when the project
/// has no profile, an error when it has one that is not a JSON object with a usable
/// `project_id` (the file is left alone). Reads only.
pub(crate) fn existing_project_id(root: &Path) -> Result<Option<String>> {
    mixed_layout_ids(root)?;
    match profile_bytes(root)? {
        None => Ok(None),
        Some(bytes) => crate::project_id::of_profile_bytes(&bytes)
            .map(Some)
            .map_err(|e| format!("{}: {e}", read_rel(root))),
    }
}

/// Reads the existing profile, keeping only known keys. Unknown user keys are left in the
/// file untouched; the raw bytes are returned so callers can bind to the exact revision.
pub fn read_profile(root: &Path) -> Result<(Profile, Vec<u8>)> {
    read_profile_in(&KNOWN_HOSTS, root)
}

/// The integration branch the profile under `root` names, `None` when it names none
/// (SPEC-20270101-leader-contract REQ-3, REQ-4). Only `work_flow.flow` and
/// `work_flow.integration_branch` are read, so a partial profile answers `None` instead of
/// refusing; a profile that cannot be read or is not JSON is an error. `.moai/project.yaml` comes
/// first: without the untracked generation marker the state folder resolves elsewhere.
pub fn named_integration_branch(root: &Path) -> Result<Option<String>> {
    let tracked = root.join(crate::state_root::MOAI_DIR).join("project.yaml");
    let Some(bytes) = (match read(&tracked)? {
        Some(bytes) => Some(bytes),
        None => profile_bytes(root)?,
    }) else {
        return Ok(None);
    };
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| {
        format!(
            "{}: existing YAML requires preservation review",
            read_rel(root)
        )
    })?;
    let work = value.get("work_flow");
    if !work
        .and_then(|w| w.get("flow"))
        .and_then(Value::as_str)
        .is_some_and(is_local_flow)
    {
        return Ok(None);
    }
    match work.and_then(|w| w.get("integration_branch")) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(branch)) => Ok(Some(branch.clone())),
        Some(_) => Err(refused("work_flow.integration_branch")),
    }
}

/// [`read_profile`] for a place whose active hosts are `active`: retired hosts leave `hosts`, and
/// a list they emptied reads as `["claude"]` (the file is not changed by a read).
pub fn read_profile_in(active: &[&str], root: &Path) -> Result<(Profile, Vec<u8>)> {
    mixed_layout_ids(root)?;
    let bytes = profile_bytes(root)?.ok_or(PROFILE_MISSING)?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| {
        format!(
            "{}: existing YAML requires preservation review",
            read_rel(root)
        )
    })?;
    let map = value
        .as_object()
        .ok_or_else(|| format!("{}: invalid profile object", read_rel(root)))?;
    if map.get("package_pin").is_some_and(Value::is_null) {
        return Err("explicit null pin is invalid".into());
    }
    // REQ-2 of SPEC-20261130-forbidden-path-hook: a shape the type refuses (another field, no
    // `patterns`) names the key on a read too, not only a refused value.
    if let Some(value) = map.get("forbidden_paths") {
        Option::<ForbiddenPaths>::deserialize(value).map_err(|_| refused("forbidden_paths"))?;
    }
    // REQ-14 of SPEC-20261128-resource-defaults: a `resources` object the type refuses (a
    // `max_slots` that is not a whole number, another field) names the key on a read, never a
    // value.
    if let Some(value) = map.get("resources") {
        Option::<ResourceSettings>::deserialize(value).map_err(|_| refused("resources"))?;
    }
    let filtered: serde_json::Map<String, Value> = map
        .iter()
        .filter(|(k, _)| managed_keys().any(|m| m == k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    // A value of the check contract with the wrong shape is refused by the name of its field.
    for key in ["structure", "checks"] {
        if let Some(name) = map
            .get(key)
            .and_then(|v| crate::check_contract::misshapen(key, v))
        {
            return Err(refused(name));
        }
    }
    let mut profile: Profile =
        serde_json::from_value(Value::Object(filtered)).map_err(|_| "invalid profile")?;
    crate::retired_hosts::retire_hosts(&mut profile.hosts, active);
    validate(&profile)?;
    Ok((profile, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, value: &str, source: &str) -> DecisionRecord {
        DecisionRecord {
            id: id.into(),
            topic: "tools".into(),
            value: value.into(),
            source: source.into(),
            scope: "project".into(),
        }
    }

    fn v2() -> Profile {
        Profile {
            schema_version: 2,
            project_id: "demo".into(),
            purpose: "Build a small editor".into(),
            tools: vec!["Rust".into()],
            development_methods: vec!["TDD".into()],
            hosts: vec!["claude".into()],
            package_pin: None,
            interview_revision: Some("r1".into()),
            decisions: vec![record("d1", "Rust", "user")],
            github_issues: None,
            leader: None,
            context_max_bytes: None,
            archive_grace_days: None,
            stale_draft_days: None,
            lease_sweep_hours: None,
            lease_sweep_in_round: None,
            language: None,
            detected: None,
            scopes: None,
            versioning: None,
            work_flow: None,
            lane_run: None,
            remote_copy: None,
            test_paths: None,
            ci: None,
            structure: None,
            checks: None,
            shared_files: None,
            forbidden_paths: None,
            resources: None,
        }
    }

    fn with_hosts(hosts: &[&str]) -> Profile {
        Profile {
            hosts: hosts.iter().map(|h| h.to_string()).collect(),
            ..v2()
        }
    }

    /// SPEC-20261118-profile-host-omp AC-1: the three known hosts validate, alone or together.
    #[test]
    fn three_hosts_with_omp_validate() {
        for hosts in [
            &["omp"][..],
            &["claude", "omp"],
            &["claude", "codex"],
            &["claude", "codex", "omp"],
        ] {
            assert!(
                validate(&with_hosts(hosts)).is_ok(),
                "{hosts:?} was refused"
            );
        }
    }

    /// SPEC-20261118-profile-host-omp AC-1: the boundary is three (N/N+1), and a host other
    /// than the three known ones is refused at any count.
    #[test]
    fn four_hosts_and_unknown_hosts_are_refused() {
        for hosts in [
            &["claude", "codex", "omp", "claude"][..],
            &["claude", "codex", "omp", "kiro"],
            &["claude", "codex", "zcode"],
            &["zcode"],
            &["OMP"],
            &[],
        ] {
            assert!(validate(&with_hosts(hosts)).is_err(), "{hosts:?} passed");
        }
    }

    /// `PROFILE_KEYS` lists exactly the `Profile` fields, and the additive ones are exactly
    /// the fields a v2 profile may omit (#2254: the table replaced three hand-kept lists).
    #[test]
    fn profile_keys_match_the_profile_fields() {
        let full = Profile {
            package_pin: Some("pin".into()),
            github_issues: Some(true),
            leader: Some(LeaderSettings {
                pr_check_interval_secs: Some(300),
                round_interval_secs: Some(600),
            }),
            context_max_bytes: Some(1),
            archive_grace_days: Some(7),
            stale_draft_days: Some(14),
            lease_sweep_hours: Some(24),
            lease_sweep_in_round: Some(false),
            language: Some([("code_comments".to_string(), "en".to_string())].into()),
            detected: Some(crate::project_detect::Detected {
                project_kind: "new".into(),
                ..Default::default()
            }),
            scopes: Some(vec![crate::scopes::ScopeEntry {
                name: "web".into(),
                paths: vec!["apps/web".into()],
            }]),
            versioning: Some(crate::versioning::VersioningSettings {
                scheme: "headver".into(),
                format: None,
                head: Some(3),
            }),
            work_flow: Some(WorkFlowSettings {
                flow: "m-flow".into(),
                integration_branch: Some("main".into()),
                land_verdict: None,
                wip_limit: None,
                sync_sources: None,
                docs_gate: None,
                full_set_every: None,
                card_size_cap: None,
                card_check: None,
                land_gate: None,
                p0_fast_path: None,
                guard: None,
                deny_python: None,
                team_mode: None,
                leader_autocompact: None,
            }),
            lane_run: Some(LaneRunSettings {
                default: Some("nonstop".into()),
                lanes: [("agent-1".to_string(), "single".to_string())].into(),
            }),
            remote_copy: Some(true),
            test_paths: Some(vec!["qa/".into()]),
            ci: Some(crate::project_ci::CiAnswers {
                kind: "cli".into(),
                systems: vec!["linux".into()],
                deploy: crate::project_ci::CiDeploy {
                    enabled: false,
                    target: None,
                },
                visibility: "public".into(),
                monthly_budget_usd: None,
                macos_price_ack: None,
                dependabot: None,
                strict: "report".into(),
            }),
            structure: Some(crate::check_contract::Structure {
                layout: crate::check_contract::Layout::Single,
                packages: Vec::new(),
                shared: Vec::new(),
                no_effect: Vec::new(),
                tools: Vec::new(),
            }),
            checks: Some(vec![crate::project_ci::DeclaredCheck {
                id: "test".into(),
                command: "cargo test".into(),
                ..Default::default()
            }]),
            shared_files: Some(vec!["src/lib.rs".into()]),
            forbidden_paths: Some(ForbiddenPaths {
                patterns: vec!["target/migration-reports".into()],
                mode: Some("observe".into()),
            }),
            resources: Some(ResourceSettings { max_slots: Some(2) }),
            ..v2()
        };
        let fields: Vec<String> = serde_json::to_value(&full)
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        let mut keys: Vec<String> = managed_keys().map(String::from).collect();
        let mut sorted = fields.clone();
        sorted.sort();
        keys.sort();
        assert_eq!(keys, sorted);
        let additive: Vec<&str> = PROFILE_KEYS
            .iter()
            .filter(|(_, a)| *a)
            .map(|(k, _)| *k)
            .collect();
        assert_eq!(
            additive,
            [
                "github_issues",
                "leader",
                "context_max_bytes",
                "archive_grace_days",
                "stale_draft_days",
                "lease_sweep_hours",
                "lease_sweep_in_round",
                "language",
                "detected",
                "scopes",
                "versioning",
                "work_flow",
                "lane_run",
                "remote_copy",
                "test_paths",
                "ci",
                "structure",
                "checks",
                "shared_files",
                "forbidden_paths",
                "resources"
            ]
        );
    }

    /// #3010: `scopes` is additive and validated by `validate` and by `read_profile` on a
    /// hand-edited file; an absent key plans exactly as before the key existed.
    #[test]
    fn scopes_key_is_additive_and_validated() {
        let base = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "p",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        let listed = |d: &Delta| {
            [&d.added, &d.changed, &d.removed, &d.unchanged, &d.conflict]
                .iter()
                .any(|l| l.contains(&"scopes".to_string()))
        };
        assert!(!listed(&compute_delta(
            &KNOWN_HOSTS,
            Some(&base),
            Some(&base),
            &base
        )));
        let mut desired = base.clone();
        desired["scopes"] = serde_json::json!([{"name": "web", "paths": ["apps/web"]}]);
        assert_eq!(
            compute_delta(&KNOWN_HOSTS, Some(&base), Some(&base), &desired).added,
            vec!["scopes"]
        );
        let with = |name: &str, paths: &[&str]| Profile {
            scopes: Some(vec![crate::scopes::ScopeEntry {
                name: name.into(),
                paths: paths.iter().map(|p| p.to_string()).collect(),
            }]),
            ..v2()
        };
        assert!(validate(&with("web", &["apps/web", "packages/ui"])).is_ok());
        assert!(validate(&with("web", &["../up"])).is_err());
        assert!(validate(&with("Web", &["apps/web"])).is_err());
        assert!(validate(&with("web", &[])).is_err());
        assert!(validate(&Profile {
            scopes: Some(Vec::new()),
            ..v2()
        })
        .is_err());

        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (bad, why) in [
            (json!([{"name": "web", "paths": ["/abs"]}]), "absolute path"),
            (
                json!([{"name": "web", "paths": ["a"], "x": 1}]),
                "unknown field",
            ),
            (json!([{"name": "web"}]), "missing paths"),
            (json!({"web": ["a"]}), "wrong shape"),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["scopes"] = bad;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            assert!(read_profile(tmp.path()).is_err(), "{why}");
        }
        let mut file = serde_json::to_value(v2()).unwrap();
        file["scopes"] = json!([{"name": "web", "paths": ["apps/web"]}]);
        fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(profile.scopes.unwrap()[0].paths, ["apps/web"]);
    }

    /// AC-1 (SPEC-20261124-shared-files-profile REQ-1, REQ-2): `shared_files` is additive and
    /// validated by `read_profile` on a hand-edited file; an absent key plans exactly as before
    /// and reads as no key.
    #[test]
    fn shared_files_key_is_additive_and_validated() {
        let base = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "p",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        let listed = |d: &Delta| {
            [&d.added, &d.changed, &d.removed, &d.unchanged, &d.conflict]
                .iter()
                .any(|l| l.contains(&"shared_files".to_string()))
        };
        assert!(!listed(&compute_delta(
            &KNOWN_HOSTS,
            Some(&base),
            Some(&base),
            &base
        )));
        let mut desired = base.clone();
        desired["shared_files"] = serde_json::json!(["src/lib.rs"]);
        assert_eq!(
            compute_delta(&KNOWN_HOSTS, Some(&base), Some(&base), &desired).added,
            vec!["shared_files"]
        );

        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let many = |n: usize| -> Vec<String> { (0..n).map(|i| format!("src/f{i}.rs")).collect() };
        let read_with = |list: Value| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["shared_files"] = list;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            read_profile(tmp.path())
        };
        for (bad, why) in [
            (json!("src/lib.rs"), "a string, not a list"),
            (json!(["/abs"]), "absolute path"),
            (json!(["../up"]), "leaves the project"),
            (json!(["a,b"]), "a comma"),
            (json!(["a\u{2028}b"]), "a line separator"),
            (json!([" src/lib.rs"]), "a padded entry"),
            (json!(["a", "a"]), "a repeated entry"),
            (json!([""]), "an empty entry"),
            (json!([1]), "not a string"),
            (json!(many(65)), "65 entries"),
            (json!(["x".repeat(513)]), "an entry of 513 characters"),
        ] {
            assert!(read_with(bad).is_err(), "{why}");
        }
        for good in [
            json!(["src/lib.rs", "tests/fixtures/help/*.txt"]),
            json!(many(64)),
            json!([]),
        ] {
            let (profile, _) = read_with(good.clone()).unwrap();
            assert_eq!(
                serde_json::to_value(&profile).unwrap()["shared_files"],
                good
            );
        }
        // A profile written before the key reads unchanged.
        fs::write(&path, serde_json::to_vec(&v2()).unwrap()).unwrap();
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert!(serde_json::to_value(&profile)
            .unwrap()
            .get("shared_files")
            .is_none());
    }

    /// C-69: `versioning` is additive and validated by `read_profile` on a hand-edited file; an
    /// absent key plans exactly as before the key existed and an older profile still loads.
    #[test]
    fn versioning_key_is_additive_and_validated() {
        let base = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "p",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        let listed = |d: &Delta| {
            [&d.added, &d.changed, &d.removed, &d.unchanged, &d.conflict]
                .iter()
                .any(|l| l.contains(&"versioning".to_string()))
        };
        assert!(!listed(&compute_delta(
            &KNOWN_HOSTS,
            Some(&base),
            Some(&base),
            &base
        )));
        let mut desired = base.clone();
        desired["versioning"] = serde_json::json!({"scheme": "calver", "format": "YYYY.0M.MICRO"});
        assert_eq!(
            compute_delta(&KNOWN_HOSTS, Some(&base), Some(&base), &desired).added,
            vec!["versioning"]
        );

        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (bad, why) in [
            (json!({"scheme": "romantic"}), "unknown scheme"),
            (json!({"scheme": "SemVer"}), "scheme names are lower-case"),
            (
                json!({"scheme": "semver", "head": 1}),
                "head without HeadVer",
            ),
            (
                json!({"scheme": "headver", "format": "YYYY.0M"}),
                "format without CalVer or custom",
            ),
            (
                json!({"scheme": "calver", "format": "YYYY"}),
                "one-token format",
            ),
            (json!({"scheme": "semver", "x": 1}), "unknown field"),
            (json!({"format": "YYYY.0M"}), "no scheme"),
            (json!("semver"), "wrong shape"),
            (json!(["semver"]), "an array, not an object"),
            (
                json!({"scheme": "headver", "head": 10000}),
                "head over 9999",
            ),
            (
                json!({"scheme": "custom", "format": "run `id` first"}),
                "a backtick in the custom text",
            ),
            (
                json!({"scheme": "calver", "format": "YYYY.0M.0M"}),
                "a CalVer token twice",
            ),
            (json!({"scheme": "headver", "head": -1}), "negative head"),
            (json!({"scheme": "headver", "head": "3"}), "head as text"),
            (
                json!({"scheme": "custom", "format": "see docs/VERSIONS.md"}),
                "a path in the custom text",
            ),
            // C-71 audit N2: `\` is refused like `/`, as the refusal lists say.
            (
                json!({"scheme": "custom", "format": "see docs\\VERSIONS.md"}),
                "a backslash path in the custom text",
            ),
            (
                json!({"scheme": "custom", "format": "a \\ b"}),
                "a lone backslash in the custom text",
            ),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["versioning"] = bad;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            assert!(read_profile(tmp.path()).is_err(), "{why}");
        }
        for good in [
            json!({"scheme": "semver"}),
            json!({"scheme": "headver", "head": 3}),
            json!({"scheme": "headver", "head": 0}),
            json!({"scheme": "calver", "format": "YYYY.0M.MICRO"}),
            json!({"scheme": "custom", "format": "release train letter plus build number"}),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["versioning"] = good.clone();
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            let (profile, _) = read_profile(tmp.path()).unwrap();
            assert_eq!(serde_json::to_value(&profile).unwrap()["versioning"], good);
        }
        // A profile written before the key existed loads and does not gain it.
        fs::write(&path, serde_json::to_vec(&v2()).unwrap()).unwrap();
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert!(serde_json::to_value(&profile)
            .unwrap()
            .get("versioning")
            .is_none());
    }

    /// Card C-70 AC-2: `work_flow` is additive and validated by `read_profile` on a hand-edited
    /// file: one of the four flows, and an integration branch name git takes; an older profile
    /// still loads without it.
    #[test]
    fn work_flow_key_is_additive_and_validated() {
        let base = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "p",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        let mut desired = base.clone();
        desired["work_flow"] = json!({"flow": "m-flow", "integration_branch": "main"});
        assert_eq!(
            compute_delta(&KNOWN_HOSTS, Some(&base), Some(&base), &desired).added,
            vec!["work_flow"]
        );
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (bad, why) in [
            (json!({"flow": "gitlab-flow"}), "unknown flow"),
            (json!({"flow": "M-Flow"}), "flow names are lower-case"),
            (json!({"integration_branch": "main"}), "no flow"),
            (json!({"flow": "m-flow", "x": 1}), "unknown field"),
            (json!("m-flow"), "wrong shape"),
            (
                json!({"flow": "m-flow", "integration_branch": ""}),
                "empty branch",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "a..b"}),
                "`..`",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "-x"}),
                "leading dash",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "a b"}),
                "a space",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "x.lock"}),
                "`.lock`",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "a/"}),
                "trailing slash",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "b".repeat(101)}),
                "101 bytes",
            ),
            // Audit B2: `git check-ref-format --branch` refuses `.lock` at the end of any
            // `/` component, and `HEAD` as a branch name.
            (
                json!({"flow": "m-flow", "integration_branch": "x.lock/y"}),
                "`.lock` ending the first component",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "a/b.lock/c"}),
                "`.lock` ending a middle component",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "HEAD"}),
                "HEAD",
            ),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = bad;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            assert!(read_profile(tmp.path()).is_err(), "{why}");
        }
        for good in [
            json!({"flow": "m-flow", "integration_branch": "v4"}),
            json!({"flow": "m-flow"}),
            json!({"flow": "github-flow", "integration_branch": "main"}),
            json!({"flow": "trunk-based", "integration_branch": "trunk"}),
            json!({"flow": "git-flow", "integration_branch": "release/next"}),
            json!({"flow": "m-flow", "integration_branch": "b".repeat(100)}),
            // The N+1 side of the audit B2 edges: one letter off is a branch git takes.
            json!({"flow": "m-flow", "integration_branch": "x.loc/y"}),
            json!({"flow": "m-flow", "integration_branch": "a/b.locks/c"}),
            json!({"flow": "m-flow", "integration_branch": "HEADS"}),
            json!({"flow": "m-flow", "integration_branch": "release/HEAD"}),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = good.clone();
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            let (profile, _) = read_profile(tmp.path()).unwrap();
            assert_eq!(serde_json::to_value(&profile).unwrap()["work_flow"], good);
        }
        fs::write(&path, serde_json::to_vec(&v2()).unwrap()).unwrap();
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert!(serde_json::to_value(&profile)
            .unwrap()
            .get("work_flow")
            .is_none());
    }

    /// SPEC-20261123-landing-reads-verdict REQ-22 and REQ-23: `work_flow.land_verdict` is
    /// `observe` or `enforce`, loads from a hand-edited file and is kept when the profile is
    /// written back; another word is refused as an invalid work_flow setting.
    #[test]
    fn docs_gate_key_is_validated() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = |word: &str| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] =
                json!({"flow": "m-flow", "integration_branch": "main", "docs_gate": word});
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        };
        for word in ["observe", "enforce"] {
            write(word);
            let (profile, _) = read_profile(tmp.path()).unwrap();
            assert_eq!(profile.work_flow.unwrap().docs_gate.as_deref(), Some(word));
        }
        write("sentinel-word");
        let why = read_profile(tmp.path()).err().map(|e| e.to_string());
        let why = why.expect("an unknown word is refused");
        assert!(
            why.contains("docs_gate") && why.contains("observe or enforce"),
            "{why}"
        );
        assert!(!why.contains("sentinel"), "{why}");
    }

    /// SPEC-20261218-python-hook-guard REQ-1, REQ-2: `deny_python` is one line of 1 to 200
    /// characters; a profile without the key reads as no setting, and an empty, a too long or a
    /// control-character text is refused with a message that does not hold the value.
    #[test]
    fn deny_python_key_is_validated() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = |work: serde_json::Value| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = work;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        };
        write(json!({"flow": "next-flow", "integration_branch": "NeXT"}));
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(profile.work_flow.unwrap().deny_python, None);
        for good in ["No Python".to_string(), "x".repeat(DENY_PYTHON_MAX_CHARS)] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "deny_python": good}));
            let (profile, _) = read_profile(tmp.path()).unwrap();
            let w = profile.work_flow.unwrap();
            assert_eq!(w.deny_python.as_deref(), Some(good.as_str()));
            let kept = serde_json::to_value(&w).unwrap();
            assert_eq!(kept["deny_python"], json!(good), "kept when written back");
        }
        for bad in [
            String::new(),
            "y".repeat(DENY_PYTHON_MAX_CHARS + 1),
            "two\nlines".to_string(),
            "tab\there".to_string(),
        ] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "deny_python": bad}));
            let why = read_profile(tmp.path()).unwrap_err().to_string();
            assert!(why.contains("deny_python"), "{why}");
            assert!(!why.contains("lines") && !why.contains("yyyy"), "{why}");
        }
    }

    /// SPEC-20261210-card-check-actions REQ-7, D-5: `card_check` is `local` or `actions`, loads
    /// from a hand-edited file and is kept when the profile is written back; a profile without
    /// the key reads as no setting (the local default) and another word is refused.
    #[test]
    fn card_check_key_is_validated() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = |work: serde_json::Value| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = work;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        };
        write(json!({"flow": "next-flow", "integration_branch": "NeXT"}));
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(
            profile.work_flow.unwrap().card_check,
            None,
            "no key is the local default"
        );
        for word in ["local", "actions"] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "card_check": word}));
            let (profile, _) = read_profile(tmp.path()).unwrap();
            let w = profile.work_flow.unwrap();
            assert_eq!(w.card_check.as_deref(), Some(word));
            let kept = serde_json::to_value(&w).unwrap();
            assert_eq!(kept["card_check"], json!(word), "kept when written back");
        }
        for bad in ["sentinel-word", "Actions", "actions "] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "card_check": bad}));
            let why = read_profile(tmp.path()).err().map(|e| e.to_string());
            let why = why.expect("another word is refused");
            assert!(
                why.contains("card_check") && why.contains("local or actions"),
                "{why}"
            );
            assert!(!why.contains("sentinel"), "{why}");
        }
    }

    /// SPEC-20261212-land-gate-ci REQ-1, REQ-2: `land_gate` is `actions` or `local`, loads from a
    /// hand-edited file and is kept when the profile is written back; a profile without the key
    /// reads as no setting (the `actions` default) and another word is refused.
    #[test]
    fn card_size_cap() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = |work: serde_json::Value| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = work;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        };
        write(json!({"flow": "next-flow", "integration_branch": "NeXT"}));
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(profile.work_flow.unwrap().card_size_cap, None);
        write(json!({"flow": "next-flow", "integration_branch": "NeXT", "card_size_cap": 5}));
        let (profile, _) = read_profile(tmp.path()).unwrap();
        let w = profile.work_flow.unwrap();
        assert_eq!(w.card_size_cap, Some(5));
        assert_eq!(serde_json::to_value(&w).unwrap()["card_size_cap"], json!(5));
        write(json!({"flow": "next-flow", "integration_branch": "NeXT", "card_size_cap": 0}));
        let why = read_profile(tmp.path())
            .err()
            .map(|e| e.to_string())
            .expect("0 is refused");
        assert!(why.contains("card_size_cap"), "{why}");
    }

    #[test]
    fn land_gate_key_is_validated() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = |work: serde_json::Value| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = work;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        };
        write(json!({"flow": "next-flow", "integration_branch": "NeXT"}));
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(
            profile.work_flow.unwrap().land_gate,
            None,
            "no key is the default"
        );
        for word in ["actions", "local"] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "land_gate": word}));
            let (profile, _) = read_profile(tmp.path()).unwrap();
            let w = profile.work_flow.unwrap();
            assert_eq!(w.land_gate.as_deref(), Some(word));
            let kept = serde_json::to_value(&w).unwrap();
            assert_eq!(kept["land_gate"], json!(word), "kept when written back");
        }
        for bad in ["sentinel-word", "Actions", "actions "] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "land_gate": bad}));
            let why = read_profile(tmp.path()).err().map(|e| e.to_string());
            let why = why.expect("another word is refused");
            assert!(
                why.contains("land_gate") && why.contains("actions or local"),
                "{why}"
            );
            assert!(!why.contains("sentinel"), "{why}");
        }
    }

    /// SPEC-20261217-release-rehearsal REQ-22: `p0_fast_path` is `off` or `rehearsal`, no key is
    /// `off`, and another word is refused without being logged.
    #[test]
    fn p0_fast_path_key_is_validated_and_defaults_to_off() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = |work: serde_json::Value| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = work;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        };
        write(json!({"flow": "next-flow", "integration_branch": "NeXT"}));
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(
            profile.work_flow.unwrap().p0_fast_path,
            None,
            "no key is the default, which reads as off"
        );
        for word in ["off", "rehearsal"] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "p0_fast_path": word}));
            let (profile, _) = read_profile(tmp.path()).unwrap();
            let w = profile.work_flow.unwrap();
            assert_eq!(w.p0_fast_path.as_deref(), Some(word));
            let kept = serde_json::to_value(&w).unwrap();
            assert_eq!(kept["p0_fast_path"], json!(word), "kept when written back");
        }
        for bad in ["sentinel-word", "Rehearsal", "rehearsal ", "on"] {
            write(json!({"flow": "next-flow", "integration_branch": "NeXT", "p0_fast_path": bad}));
            let why = read_profile(tmp.path()).err().map(|e| e.to_string());
            let why = why.expect("another word is refused");
            assert!(
                why.contains("p0_fast_path") && why.contains("off or rehearsal"),
                "{why}"
            );
            assert!(!why.contains("sentinel"), "{why}");
        }
    }

    /// SPEC-20261215-launcher-no-default-autocompact REQ-7, REQ-8, D-1: a profile that still holds
    /// `leader_autocompact` of any JSON type is read without failure and the key is ignored.
    #[test]
    fn leader_autocompact_key_is_read_and_ignored() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = |work: serde_json::Value| {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = work;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        };
        write(json!({"flow": "next-flow", "integration_branch": "NeXT"}));
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(profile.work_flow.unwrap().leader_autocompact, None);
        for held in [
            json!("400k"),
            json!("sentinel-word"),
            json!(400000),
            json!(true),
            json!(["400k"]),
        ] {
            write(
                json!({"flow": "next-flow", "integration_branch": "NeXT", "leader_autocompact": held}),
            );
            let (profile, _) = read_profile(tmp.path())
                .unwrap_or_else(|e| panic!("a held key must read: {held}: {e}"));
            assert_eq!(profile.work_flow.unwrap().leader_autocompact, Some(held));
        }
    }

    /// SPEC-20261218-project-team-mode REQ-5, REQ-6, AC-4: `team_mode` reads as a boolean and
    /// every other value is refused with the key named and the value never echoed.
    #[test]
    fn team_mode_key() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        for held in [true, false] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = json!({
                "flow": "next-flow", "integration_branch": "next/ada", "team_mode": held,
            });
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            let (profile, _) = read_profile(tmp.path()).unwrap();
            let kept = serde_json::to_value(&profile).unwrap();
            assert_eq!(kept["work_flow"]["team_mode"], json!(held));
        }
        for bad in [
            json!("yes"),
            json!("true"),
            json!(1),
            json!(["sentinel-word-not-echoed"]),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] = json!({
                "flow": "next-flow", "integration_branch": "next/ada", "team_mode": bad,
            });
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            let why = read_profile(tmp.path()).err().map(|e| e.to_string());
            let why = why.unwrap_or_else(|| panic!("{bad} must be refused"));
            assert!(
                why.contains("invalid work_flow setting") && why.contains("team_mode"),
                "the reason names the key: {why}"
            );
            assert!(!why.contains("sentinel-word-not-echoed"), "{why}");
        }
    }

    #[test]
    fn land_verdict_key_is_validated() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        for word in ["observe", "enforce"] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] =
                json!({"flow": "m-flow", "integration_branch": "main", "land_verdict": word});
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            let (profile, _) = read_profile(tmp.path()).unwrap();
            let kept = serde_json::to_value(&profile).unwrap();
            assert_eq!(kept["work_flow"]["land_verdict"], json!(word));
            assert_eq!(
                profile.work_flow.unwrap().land_verdict.as_deref(),
                Some(word)
            );
        }
        for bad in [
            json!("Enforce"),
            json!("block"),
            json!(""),
            json!(true),
            json!(1),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["work_flow"] =
                json!({"flow": "m-flow", "integration_branch": "main", "land_verdict": bad});
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            let why = read_profile(tmp.path()).err().map(|e| e.to_string());
            let why = why.unwrap_or_else(|| panic!("{bad} must be refused"));
            // A wrong word names the key and both words and never echoes the value; a value of
            // another type fails in the reader's own type check, whose reason is generic.
            if bad.is_string() {
                assert!(
                    why.contains("work_flow")
                        && why.contains("land_verdict")
                        && why.contains("observe or enforce"),
                    "the reason must name the key and the words: {why}"
                );
            }
        }
        let mut file = serde_json::to_value(v2()).unwrap();
        file["work_flow"] = json!({
            "flow": "m-flow", "integration_branch": "main",
            "land_verdict": "sentinel-word-not-echoed"
        });
        fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        let why = read_profile(tmp.path()).err().map(|e| e.to_string());
        assert!(
            why.is_some_and(|w| !w.contains("sentinel-word-not-echoed")),
            "the refused value must not appear in the reason"
        );
        let mut file = serde_json::to_value(v2()).unwrap();
        file["work_flow"] = json!({"flow": "m-flow", "integration_branch": "main"});
        fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        let (profile, _) = read_profile(tmp.path()).unwrap();
        assert_eq!(profile.work_flow.as_ref().unwrap().land_verdict, None);
        assert!(serde_json::to_value(&profile).unwrap()["work_flow"]
            .get("land_verdict")
            .is_none());
    }

    /// A temporary project whose profile holds `work_flow`, read back by `read_profile`.
    fn read_with_work_flow(work_flow: Value) -> Result<(Profile, Vec<u8>)> {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = serde_json::to_value(v2()).unwrap();
        file["work_flow"] = work_flow;
        fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        read_profile(tmp.path())
    }

    /// SPEC-20261213-integration-guard-modes AC-9 (REQ-15): `work_flow.guard` takes the three
    /// modes and committer emails; an unknown field or mode, an entry that is no email, too many
    /// entries and `allow` with no committer are refused, and no refusal repeats a value.
    #[test]
    fn guard_key_is_validated() {
        let with = |guard: Value| {
            read_with_work_flow(
                json!({"flow": "next-flow", "integration_branch": "NeXT", "guard": guard}),
            )
        };
        let emails = |n: usize| -> Vec<String> {
            (0..n).map(|i| format!("tool{i}@example.invalid")).collect()
        };
        // The longest accepted email: 254 bytes with `@example.invalid` at the end.
        let longest = format!("{}@example.invalid", "a".repeat(254 - 16));
        let too_long = format!("a{longest}");
        assert_eq!((longest.len(), too_long.len()), (254, 255));
        for good in [
            json!({"mode": "enforce"}),
            json!({"mode": "warn"}),
            json!({"mode": "allow", "committers": ["codex@example.invalid"]}),
            json!({"mode": "allow", "committers": emails(64)}),
            json!({"mode": "allow", "committers": [longest]}),
        ] {
            let (profile, _) = with(good.clone()).unwrap_or_else(|why| panic!("{good}: {why}"));
            assert_eq!(
                serde_json::to_value(&profile).unwrap()["work_flow"]["guard"],
                good
            );
        }
        // No key means no `guard` in what is written back.
        let (profile, _) =
            read_with_work_flow(json!({"flow": "next-flow", "integration_branch": "NeXT"}))
                .unwrap();
        assert!(serde_json::to_value(&profile).unwrap()["work_flow"]
            .get("guard")
            .is_none());

        let secret = "sentinel-guard-value";
        let mut bad = vec![
            json!({"mode": secret}),
            json!({"mode": "Warn"}),
            json!({"mode": ""}),
            json!({}),
            json!({ "committers": ["codex@example.invalid"] }),
            json!({"mode": "warn", secret: true}),
            json!({"mode": "allow"}),
            json!({"mode": "allow", "committers": []}),
            json!({"mode": "allow", "committers": emails(65)}),
            json!(secret),
        ];
        for entry in [
            "",
            secret,
            "@example.invalid",
            "sentinel-guard-value@",
            "sentinel-guard-value @example.invalid",
            "<sentinel-guard-value@example.invalid>",
            "sentinel-guard-value@example.invalid\n",
            "sentinel-guard-value\u{1}@example.invalid",
            too_long.as_str(),
        ] {
            for mode in ["warn", "allow"] {
                bad.push(json!({"mode": mode, "committers": [entry]}));
                bad.push(json!({
                    "mode": mode, "committers": ["codex@example.invalid", entry]
                }));
            }
        }
        for case in bad {
            let why = with(case.clone())
                .err()
                .unwrap_or_else(|| panic!("{case} must be refused"));
            assert!(
                !why.contains(secret) && !why.contains("example.invalid"),
                "{case}: the reason must not repeat a value: {why}"
            );
        }
    }

    /// SPEC-20261125-land-sync-merge REQ-2 and AC-7: a missing `sync_sources` key is an empty
    /// list, whether or not the integration branch is set, and the key is not written back.
    #[test]
    fn sync_sources_absent_is_an_empty_list() {
        for work_flow in [
            json!({"flow": "m-flow", "integration_branch": "main"}),
            json!({"flow": "m-flow"}),
        ] {
            let (profile, _) = read_with_work_flow(work_flow).unwrap();
            let w = profile.work_flow.as_ref().unwrap();
            assert_eq!(w.sync_sources, None);
            assert!(w.sync_sources().is_empty());
            assert!(serde_json::to_value(&profile).unwrap()["work_flow"]
                .get("sync_sources")
                .is_none());
        }
        let parsed: WorkFlowSettings = serde_json::from_value(json!({"flow": "m-flow"})).unwrap();
        assert_eq!(parsed.sync_sources(), &[] as &[String]);
    }

    /// SPEC-20261125-land-sync-merge REQ-2 and AC-7: a valid list is accepted by the parser and
    /// the validator, read back in order through the accessor and kept when the profile is
    /// written back; the limit is 8 (N passes, N+1 is refused below), and an empty list passes.
    #[test]
    fn sync_sources_valid_list_round_trips() {
        let eight: Vec<String> = (1..=SYNC_SOURCES_LIMIT)
            .map(|n| format!("spec/sync-{n}"))
            .collect();
        for (work_flow, expected) in [
            (
                json!({"flow": "m-flow", "integration_branch": "main",
                       "sync_sources": ["sync-a", "release/next", "v4"]}),
                vec!["sync-a", "release/next", "v4"],
            ),
            // The key does not need the integration branch.
            (
                json!({"flow": "m-flow", "sync_sources": ["sync-a"]}),
                vec!["sync-a"],
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "main", "sync_sources": []}),
                vec![],
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "main", "sync_sources": eight}),
                eight.iter().map(String::as_str).collect(),
            ),
        ] {
            let (profile, _) = read_with_work_flow(work_flow.clone()).unwrap();
            let w = profile.work_flow.as_ref().unwrap();
            assert_eq!(w.sync_sources(), expected.as_slice());
            assert_eq!(
                serde_json::to_value(&profile).unwrap()["work_flow"]["sync_sources"],
                work_flow["sync_sources"]
            );
            let parsed: WorkFlowSettings = serde_json::from_value(work_flow).unwrap();
            assert_eq!(&parsed, w);
        }
    }

    /// SPEC-20261125-land-sync-merge REQ-2 and AC-7: more than 8 entries, a duplicate, an
    /// invalid branch name and the integration branch itself are each refused, with a reason
    /// that names `sync_sources` and never echoes the value that was read.
    #[test]
    fn sync_sources_refusals_name_the_key() {
        let nine: Vec<String> = (1..=SYNC_SOURCES_LIMIT + 1)
            .map(|n| format!("sync-{n}"))
            .collect();
        let mut refused = vec![
            (
                json!({"flow": "m-flow", "integration_branch": "main", "sync_sources": nine}),
                "nine entries",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "main",
                       "sync_sources": ["sync-a", "sync-b", "sync-a"]}),
                "a duplicate",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "main",
                       "sync_sources": ["main"]}),
                "the integration branch",
            ),
            (
                json!({"flow": "m-flow", "integration_branch": "main",
                       "sync_sources": ["sync-a", "main"]}),
                "the integration branch among others",
            ),
        ];
        for bad in [
            "",
            "a..b",
            "-x",
            "a b",
            "x.lock",
            "a/",
            "HEAD",
            "refs/tags/v1 ",
            "sentinel-name-not-echoed~1",
        ] {
            refused.push((
                json!({"flow": "m-flow", "integration_branch": "main",
                       "sync_sources": ["sync-a", bad]}),
                "an invalid name",
            ));
        }
        for (work_flow, why_case) in refused {
            let why = read_with_work_flow(work_flow)
                .err()
                .unwrap_or_else(|| panic!("{why_case} must be refused"));
            assert!(
                why.contains("sync_sources"),
                "{why_case}: the reason must name the key: {why}"
            );
            assert!(
                !why.contains("sentinel-name-not-echoed"),
                "{why_case}: the reason must not echo a value: {why}"
            );
        }
    }

    /// AC-1 (#2293): `language` is additive, and an unknown item or an unsupported code is
    /// refused by `validate` and by `read_profile` on a hand-edited file.
    #[test]
    fn language_key_is_additive_and_validated() {
        let base = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "p",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        let all = |d: &Delta| {
            [&d.added, &d.changed, &d.removed, &d.unchanged, &d.conflict]
                .iter()
                .any(|l| l.contains(&"language".to_string()))
        };
        assert!(!all(&compute_delta(
            &KNOWN_HOSTS,
            Some(&base),
            Some(&base),
            &base
        )));
        let mut desired = base.clone();
        desired["language"] = serde_json::json!({"code_comments": "en"});
        assert_eq!(
            compute_delta(&KNOWN_HOSTS, Some(&base), Some(&base), &desired).added,
            vec!["language"]
        );
        let with = |pairs: &[(&str, &str)]| Profile {
            language: Some(
                pairs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            ),
            ..v2()
        };
        assert!(validate(&with(&[("code_comments", "ko")])).is_ok());
        assert!(validate(&with(&[("code_coments", "ko")])).is_err());
        assert!(validate(&with(&[("code_comments", "kr")])).is_err());
        assert!(validate(&with(&[])).is_err());

        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (bad, _) in [
            (
                json!({"code_comments": "en", "emoji": "en"}),
                "unknown item",
            ),
            (json!({"code_comments": "english"}), "unsupported code"),
            (json!({"code_comments": 1}), "non-string code"),
        ] {
            let mut file = serde_json::to_value(v2()).unwrap();
            file["language"] = bad;
            fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
            assert!(read_profile(tmp.path()).is_err());
        }
    }

    /// A temporary project whose profile file holds exactly `bytes`.
    fn project_holding(bytes: &[u8]) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        tmp
    }

    /// [`read_profile`] of a temporary project whose profile file holds exactly `bytes`.
    fn read_file_holding(bytes: &[u8]) -> Result<(Profile, Vec<u8>)> {
        let tmp = project_holding(bytes);
        read_profile(tmp.path())
    }

    /// [`read_file_holding`] for the plain profile plus a `resources` key.
    fn read_with_resources(resources: Value) -> Result<(Profile, Vec<u8>)> {
        let mut file = serde_json::to_value(v2()).unwrap();
        file["resources"] = resources;
        read_file_holding(&serde_json::to_vec(&file).unwrap())
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14): the `resources.max_slots` key is a managed
    /// key and is read; 0 and the last whole number that fits are accepted by the profile.
    #[test]
    fn res_ac9_key_is_read() {
        assert!(PROFILE_KEYS.contains(&("resources", true)));
        for (resources, expected) in [
            (json!({"max_slots": 2}), Some(2)),
            (json!({"max_slots": 1}), Some(1)),
            (json!({"max_slots": 0}), Some(0)),
            (json!({"max_slots": u32::MAX}), Some(u32::MAX)),
            (json!({}), None),
        ] {
            let (profile, _) = read_with_resources(resources.clone()).unwrap();
            assert!(profile.resources.is_some(), "{resources}");
            assert_eq!(profile.resources_max_slots(), expected, "{resources}");
            assert!(validate(&profile).is_ok(), "{resources}");
        }
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14): no key, or an object with no limit, is no
    /// cap; a project with no profile file is no cap either.
    #[test]
    fn res_ac9_missing_key_is_none() {
        let plain = serde_json::to_vec(&v2()).unwrap();
        let (profile, _) = read_file_holding(&plain).unwrap();
        assert_eq!(profile.resources, None);
        assert_eq!(profile.resources_max_slots(), None);
        let (empty, _) = read_with_resources(json!({})).unwrap();
        assert_eq!(empty.resources_max_slots(), None);
        let bare = tempfile::tempdir().unwrap();
        assert_eq!(project_resources_max_slots(bare.path()), Ok(None));
        let older = project_holding(&plain);
        assert_eq!(project_resources_max_slots(older.path()), Ok(None));
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14, REQ-15): a `max_slots` that is not a whole
    /// number that fits in 32 bits, and a `resources` that is not an object, are refused on a read
    /// and on a plan input, with a reason that names the key and no value.
    #[test]
    fn res_ac9_a_value_that_is_not_a_whole_number_is_refused() {
        let past_the_limit = u64::from(u32::MAX) + 1;
        let plan_input = |resources: Value| {
            json!({
                "schema_version": 2, "purpose": "p", "tools": ["Rust"],
                "development_methods": ["TDD"], "hosts": ["claude"], "resources": resources
            })
        };
        for (bad, why) in [
            (json!({"max_slots": "sentinel-not-echoed"}), "text"),
            (json!({"max_slots": "2"}), "a number written as text"),
            (json!({"max_slots": 2.5}), "a fraction"),
            (json!({"max_slots": -1}), "a negative number"),
            (json!({"max_slots": true}), "a boolean"),
            (json!({"max_slots": [2]}), "a list"),
            (json!({"max_slots": {"n": 2}}), "an object"),
            (
                json!({"max_slots": past_the_limit}),
                "one past the last that fits",
            ),
            (json!("2"), "the key as text"),
            (json!(2), "the key as a number"),
            (json!([2]), "the key as a list"),
        ] {
            let refusal = read_with_resources(bad.clone())
                .err()
                .unwrap_or_else(|| panic!("{why} must be refused"));
            assert_eq!(refusal, refused("resources"), "{why}");
            assert!(!refusal.contains("sentinel"), "{why}");
            let input = plan_input(bad);
            assert!(Profile::deserialize(&input).is_err(), "{why}");
            assert_eq!(input_refusal(&input), refused("resources"), "{why}");
        }
        // The same input with a whole number reads as a profile.
        let good = Profile::deserialize(&plan_input(json!({"max_slots": 2}))).unwrap();
        assert_eq!(good.resources_max_slots(), Some(2));
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14): the object denies unknown fields, so a typo
    /// is an error and never a silent "no cap".
    #[test]
    fn res_ac9_an_unknown_field_inside_resources_is_refused() {
        for (bad, why) in [
            (
                json!({"max_slots": 2, "max_slot": 3}),
                "a mistyped name beside a good one",
            ),
            (json!({"max_slot": 2}), "a mistyped name alone"),
            (json!({"slots": 2}), "another name"),
            (
                json!({"max_slots": 2, "min_slots": 1}),
                "a field that does not exist",
            ),
        ] {
            let refusal = read_with_resources(bad.clone())
                .err()
                .unwrap_or_else(|| panic!("{why} must be refused"));
            assert_eq!(refusal, refused("resources"), "{why}");
            assert!(
                serde_json::from_value::<ResourceSettings>(bad).is_err(),
                "{why}"
            );
        }
        assert!(serde_json::from_value::<ResourceSettings>(json!({"max_slots": 2})).is_ok());
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14): only a JSON object is read as `resources`.
    /// A list is refused even when it holds the field's value in order, as are a text, a number
    /// and a boolean; null is the key left out, as for every other optional key.
    #[test]
    fn res_ac9_only_an_object_is_read_as_resources() {
        for (bad, why) in [
            (json!([2]), "a list holding the value"),
            (json!([]), "an empty list"),
            (json!([{"max_slots": 2}]), "a list holding the object"),
            (json!([null]), "a list holding null"),
            (json!("sentinel-not-echoed"), "text"),
            (json!(2), "a number"),
            (json!(true), "a boolean"),
        ] {
            assert!(
                serde_json::from_value::<ResourceSettings>(bad.clone()).is_err(),
                "{why}"
            );
            assert!(
                serde_json::from_value::<Option<ResourceSettings>>(bad.clone()).is_err(),
                "{why}"
            );
            let refusal = read_with_resources(bad)
                .err()
                .unwrap_or_else(|| panic!("{why} must be refused"));
            assert_eq!(refusal, refused("resources"), "{why}");
            assert!(!refusal.contains("sentinel"), "{why}");
        }
        let left_out = serde_json::from_value::<Option<ResourceSettings>>(Value::Null);
        assert_eq!(left_out.unwrap(), None);
        let (profile, _) = read_with_resources(Value::Null).unwrap();
        assert_eq!(profile.resources, None);
        // An object still reads and writes back as it was.
        let read: ResourceSettings = serde_json::from_value(json!({"max_slots": 2})).unwrap();
        assert_eq!(read, ResourceSettings { max_slots: Some(2) });
        assert_eq!(
            serde_json::to_value(&read).unwrap(),
            json!({"max_slots": 2})
        );
        // The reason of a refused value names no value.
        let wrong = json!({"max_slots": "sentinel-not-echoed"});
        let error = serde_json::from_value::<ResourceSettings>(wrong).unwrap_err();
        assert!(!error.to_string().contains("sentinel"), "{error}");
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14): the key survives a read followed by a write.
    /// A profile that holds it plans back as unchanged and the update keeps it where it was; a
    /// profile written before the key gains it at the end of the object and nothing else moves.
    #[test]
    fn res_ac9_key_survives_a_read_followed_by_a_write() {
        let mut file = serde_json::to_value(v2()).unwrap();
        file["resources"] = json!({"max_slots": 3});
        let mut bytes = serde_json::to_vec_pretty(&file).unwrap();
        bytes.push(b'\n');
        let (profile, raw) = read_file_holding(&bytes).unwrap();
        assert_eq!(raw, bytes);
        assert_eq!(profile.resources_max_slots(), Some(3));
        let current: Value = serde_json::from_slice(&bytes).unwrap();
        let desired = serde_json::to_value(&profile).unwrap();
        assert_eq!(desired["resources"], json!({"max_slots": 3}));
        let delta = compute_delta(&KNOWN_HOSTS, Some(&current), Some(&current), &desired);
        assert!(
            delta.unchanged.contains(&"resources".to_string()),
            "{delta:?}"
        );
        assert!(
            delta.added.is_empty()
                && delta.changed.is_empty()
                && delta.removed.is_empty()
                && delta.conflict.is_empty(),
            "{delta:?}"
        );
        assert_eq!(splice_update(&bytes, &desired, &delta).unwrap(), bytes);

        let mut older = serde_json::to_vec_pretty(&v2()).unwrap();
        older.push(b'\n');
        let before: Value = serde_json::from_slice(&older).unwrap();
        let wanted = Profile {
            resources: Some(ResourceSettings { max_slots: Some(3) }),
            ..v2()
        };
        let desired = serde_json::to_value(&wanted).unwrap();
        let delta = compute_delta(&KNOWN_HOSTS, Some(&before), Some(&before), &desired);
        assert_eq!(delta.added, vec!["resources"]);
        assert!(
            delta.changed.is_empty() && delta.removed.is_empty() && delta.conflict.is_empty(),
            "{delta:?}"
        );
        let spliced = splice_update(&older, &desired, &delta).unwrap();
        let after: Value = serde_json::from_slice(&spliced).unwrap();
        let old_keys: Vec<&String> = before.as_object().unwrap().keys().collect();
        let new_keys: Vec<&String> = after.as_object().unwrap().keys().collect();
        assert_eq!(new_keys.len(), old_keys.len() + 1);
        assert_eq!(&new_keys[..old_keys.len()], old_keys.as_slice());
        assert_eq!(new_keys.last().map(|k| k.as_str()), Some("resources"));
        for key in &old_keys {
            assert_eq!(after[key.as_str()], before[key.as_str()], "{key}");
        }
        assert_eq!(after["resources"], json!({"max_slots": 3}));
        let (reread, _) = read_file_holding(&spliced).unwrap();
        assert_eq!(reread.resources_max_slots(), Some(3));
        // A first write of the whole profile carries the key too.
        let created = serde_json::to_vec_pretty(&wanted).unwrap();
        assert!(String::from_utf8(created)
            .unwrap()
            .contains("\"max_slots\": 3"));
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14): a profile written before the key reads and
    /// writes as before, byte for byte, through the same read, delta and update path, and the key
    /// is in no list of the delta.
    #[test]
    fn res_ac9_an_older_profile_is_unchanged_byte_for_byte() {
        let mut bytes = serde_json::to_vec_pretty(&v2()).unwrap();
        bytes.push(b'\n');
        let (profile, raw) = read_file_holding(&bytes).unwrap();
        assert_eq!(raw, bytes);
        assert_eq!(profile.resources, None);
        let current: Value = serde_json::from_slice(&bytes).unwrap();
        let desired = serde_json::to_value(&profile).unwrap();
        assert!(desired.get("resources").is_none());
        let delta = compute_delta(&KNOWN_HOSTS, Some(&current), Some(&current), &desired);
        for list in [
            &delta.added,
            &delta.changed,
            &delta.removed,
            &delta.unchanged,
            &delta.conflict,
        ] {
            assert!(!list.contains(&"resources".to_string()), "{delta:?}");
        }
        assert!(
            delta.added.is_empty()
                && delta.changed.is_empty()
                && delta.removed.is_empty()
                && delta.conflict.is_empty(),
            "{delta:?}"
        );
        // The update path hands back the very bytes it was given, and a first write of the same
        // profile makes them too.
        assert_eq!(splice_update(&bytes, &desired, &delta).unwrap(), bytes);
        let mut created = serde_json::to_vec_pretty(&profile).unwrap();
        created.push(b'\n');
        assert_eq!(created, bytes);
    }

    /// SPEC-20261128-resource-defaults AC-9 (REQ-14, REQ-15): the accessor and the project function
    /// give the cap, 0 included; a profile that exists and cannot be read gives the reason.
    #[test]
    fn res_ac9_the_accessor_and_the_project_function_give_the_cap() {
        let with = |resources: Option<ResourceSettings>| Profile { resources, ..v2() };
        assert_eq!(with(None).resources_max_slots(), None);
        assert_eq!(
            with(Some(ResourceSettings::default())).resources_max_slots(),
            None
        );
        let two = ResourceSettings { max_slots: Some(2) };
        assert_eq!(with(Some(two)).resources_max_slots(), Some(2));
        let zero = ResourceSettings { max_slots: Some(0) };
        assert_eq!(with(Some(zero.clone())).resources_max_slots(), Some(0));
        assert!(validate(&with(Some(zero))).is_ok());

        let mut file = serde_json::to_value(v2()).unwrap();
        file["resources"] = json!({"max_slots": 2});
        let capped = project_holding(&serde_json::to_vec(&file).unwrap());
        assert_eq!(project_resources_max_slots(capped.path()), Ok(Some(2)));
        file["resources"] = json!({"max_slots": 0});
        let none_allowed = project_holding(&serde_json::to_vec(&file).unwrap());
        assert_eq!(
            project_resources_max_slots(none_allowed.path()),
            Ok(Some(0))
        );
        file["resources"] = json!({"max_slots": "sentinel-not-echoed"});
        let wrong = project_holding(&serde_json::to_vec(&file).unwrap());
        let why = project_resources_max_slots(wrong.path()).unwrap_err();
        assert_eq!(why, refused("resources"));
        assert!(!why.contains("sentinel"), "{why}");
        let torn = project_holding(b"not a profile");
        assert!(project_resources_max_slots(torn.path()).is_err());
    }

    /// `read_profile` keeps the `PROFILE_KEYS` and leaves a user's own key out, so the
    /// strict `Profile` still reads a file that carries one.
    #[test]
    fn read_profile_skips_keys_outside_the_table() {
        let tmp = tempfile::tempdir().unwrap();
        let mut file = serde_json::to_value(v2()).unwrap();
        file["my_own_key"] = json!("kept in the file");
        let path = tmp
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join("project.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        let (profile, bytes) = read_profile(tmp.path()).unwrap();
        assert_eq!(profile.project_id, "demo");
        assert!(String::from_utf8(bytes).unwrap().contains("my_own_key"));
    }

    #[test]
    fn key_decisions_mirror_the_agents_table() {
        let v = |s: &str| Value::String(s.into());
        assert_eq!(decide(None, None, Some(&v("new"))), KeyDecision::Apply);
        assert_eq!(
            decide(Some(&v("old")), Some(&v("old")), Some(&v("new"))),
            KeyDecision::Apply
        );
        // A user edit away from the baseline wins over an input that agrees with the baseline.
        assert_eq!(
            decide(Some(&v("old")), Some(&v("user")), Some(&v("old"))),
            KeyDecision::KeepCurrent
        );
        assert_eq!(
            decide(Some(&v("old")), Some(&v("new")), Some(&v("new"))),
            KeyDecision::KeepCurrent
        );
        // Without a baseline every pending change is a conflict (conservative).
        assert_eq!(
            decide(None, Some(&v("user")), Some(&v("new"))),
            KeyDecision::Conflict
        );
        assert_eq!(
            decide(Some(&v("old")), Some(&v("user")), Some(&v("new"))),
            KeyDecision::Conflict
        );
        assert_eq!(
            decide(Some(&v("old")), None, Some(&v("new"))),
            KeyDecision::Conflict
        );
        assert_eq!(
            decide(Some(&v("old")), Some(&v("old")), None),
            KeyDecision::Apply
        );
    }

    /// C-1064 REQ-7, REQ-8 (SPEC-20261217-install-update-cleanup): with no baseline the
    /// machine-recorded `detected` difference applies instead of the conservative conflict
    /// (a fresh worktree has no baseline file and detected facts are project_detect's,
    /// never user content), and every other user-owned key keeps the conflict. With a
    /// baseline the detected key plans through the ordinary table again.
    #[test]
    fn detected_applies_without_a_baseline_and_other_keys_stay_conflict() {
        let current = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "p",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        let mut desired = current.clone();
        desired["detected"] = serde_json::json!({"manifests": ["tools/repo_scans.json"]});
        let delta = compute_delta(&KNOWN_HOSTS, None, Some(&current), &desired);
        // A detected key the current file does not hold yet lands in the added bucket.
        assert_eq!(delta.added, vec!["detected"]);
        assert!(delta.conflict.is_empty(), "{:?}", delta.conflict);
        // A detected value that differs from the current one applies without a baseline too:
        // this is the case the guard decides (the added key above never reaches it).
        let mut held = current.clone();
        held["detected"] = serde_json::json!({"manifests": []});
        let delta = compute_delta(&KNOWN_HOSTS, None, Some(&held), &desired);
        assert_eq!(delta.changed, vec!["detected"]);
        assert!(delta.conflict.is_empty(), "{:?}", delta.conflict);
        // REQ-8: a user-owned key keeps the conservative no-baseline conflict.
        desired["purpose"] = serde_json::json!("q");
        let delta = compute_delta(&KNOWN_HOSTS, None, Some(&current), &desired);
        assert_eq!(delta.added, vec!["detected"]);
        assert_eq!(delta.conflict, vec!["purpose"]);
        // With a baseline the ordinary table decides the detected key as before.
        let mut baseline = current.clone();
        baseline["detected"] = serde_json::json!({"manifests": []});
        let mut later = baseline.clone();
        later["detected"] = serde_json::json!({"manifests": ["tools/repo_scans.json"]});
        let delta = compute_delta(&KNOWN_HOSTS, Some(&baseline), Some(&baseline), &later);
        assert_eq!(delta.changed, vec!["detected"]);
        assert!(delta.conflict.is_empty(), "{:?}", delta.conflict);
    }

    #[test]
    fn v1_and_v2_profiles_validate_but_v1_files_stay_readable() {
        let mut v1 = v2();
        v1.schema_version = 1;
        v1.interview_revision = None;
        v1.decisions = Vec::new();
        assert!(validate(&v1).is_ok());
        assert!(validate(&v2()).is_ok());
        assert!(validate(&Profile {
            schema_version: 3,
            ..v2()
        })
        .is_err());
    }

    /// Card C-90: custom text with `sk-` inside a word is portable; a key shape is not.
    #[test]
    fn sk_inside_a_word_is_portable_text() {
        for ok in [
            "task-based releases",
            "risk-free, desk-top first",
            "YYYY.task-N",
        ] {
            assert!(portable(ok), "{ok}");
        }
        for no in [
            "sk-abc123",
            "uses sk-test-not-real",
            "x token=abc",
            "a ghp_x",
        ] {
            assert!(!portable(no), "{no}");
        }
    }

    #[test]
    fn decision_records_and_revisions_are_bounded_and_portable() {
        let mut many = v2();
        many.decisions = (0..33)
            .map(|i| record(&format!("d{i}"), "Rust", "user"))
            .collect();
        assert!(validate(&many).is_err());
        let mut secret = v2();
        secret.decisions = vec![record("d1", "password=fixture-only", "user")];
        assert!(validate(&secret).is_err());
        let mut source = v2();
        source.decisions = vec![record("d1", "Rust", "maybe")];
        assert!(validate(&source).is_err());
        let mut long = v2();
        long.decisions = vec![record("d1", &"x".repeat(DECISION_STRING_LIMIT + 1), "user")];
        assert!(validate(&long).is_err());
        let mut path = v2();
        path.decisions = vec![record("d1", "/Users/example/private", "user")];
        assert!(validate(&path).is_err());
        let mut revision = v2();
        revision.interview_revision = Some("/Users/example/private".into());
        assert!(validate(&revision).is_err());
    }

    #[test]
    fn delta_lists_are_sorted_and_categorised() {
        let baseline = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a small editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
            "interview_revision": "r0"
        });
        // The user edited purpose and added an unknown key after the baseline was written.
        let current = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "Build a better editor",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"],
            "interview_revision": "r0", "custom": {"user": true}
        });
        let mut desired = baseline.clone();
        desired["tools"] = serde_json::json!(["Python"]);
        desired["interview_revision"] = serde_json::json!("r1");
        let delta = compute_delta(&KNOWN_HOSTS, Some(&baseline), Some(&current), &desired);
        assert!(delta.added.is_empty() && delta.removed.is_empty() && delta.conflict.is_empty());
        assert_eq!(delta.changed, vec!["interview_revision", "tools"]);
        // purpose keeps the user value (desired == baseline), the unknown key is not managed.
        assert!(delta.unchanged.contains(&"purpose".to_string()));
        assert!(!delta.unchanged.contains(&"custom".to_string()));
    }

    /// AC-3 (#2162): `leader` is a managed key with the same additive rule as
    /// `github_issues`, and its interval must be positive.
    #[test]
    fn leader_key_is_managed_additive_and_validated() {
        assert!(PROFILE_KEYS.contains(&("leader", true)));
        let base = serde_json::json!({
            "schema_version": 2, "project_id": "demo", "purpose": "p",
            "tools": ["Rust"], "development_methods": ["TDD"], "hosts": ["claude"]
        });
        let all = |d: &Delta| {
            [&d.added, &d.changed, &d.removed, &d.unchanged, &d.conflict]
                .iter()
                .any(|l| l.contains(&"leader".to_string()))
        };
        // Absent everywhere: in no list, so an old profile plans exactly as before.
        assert!(!all(&compute_delta(
            &KNOWN_HOSTS,
            Some(&base),
            Some(&base),
            &base
        )));
        let mut desired = base.clone();
        desired["leader"] = serde_json::json!({"pr_check_interval_secs": 60});
        let delta = compute_delta(&KNOWN_HOSTS, Some(&base), Some(&base), &desired);
        assert_eq!(delta.added, vec!["leader"]);
        let mut p = v2();
        p.leader = Some(LeaderSettings {
            pr_check_interval_secs: Some(60),
            round_interval_secs: None,
        });
        assert!(validate(&p).is_ok());
        p.leader = Some(LeaderSettings {
            pr_check_interval_secs: Some(0),
            round_interval_secs: None,
        });
        assert_eq!(
            validate(&p).unwrap_err(),
            "leader pr_check_interval_secs must be a positive number"
        );
    }

    /// SPEC-20270101-leader-contract REQ-9: the round interval is optional, a block written
    /// without it keeps its bytes, and zero or an empty block is refused.
    #[test]
    fn leader_round_interval_is_optional_and_never_zero() {
        let read = |text: &str| serde_json::from_str::<LeaderSettings>(text).unwrap();
        for text in [
            r#"{"pr_check_interval_secs":60}"#,
            r#"{"round_interval_secs":600}"#,
            r#"{"pr_check_interval_secs":60,"round_interval_secs":600}"#,
        ] {
            let settings = read(text);
            assert_eq!(serde_json::to_string(&settings).unwrap(), text);
            let mut p = v2();
            p.leader = Some(settings);
            assert!(validate(&p).is_ok(), "{text}");
        }
        for (text, field) in [
            (r#"{"round_interval_secs":0}"#, "leader.round_interval_secs"),
            ("{}", "leader"),
        ] {
            let mut p = v2();
            p.leader = Some(read(text));
            assert_eq!(validate(&p).unwrap_err(), refused(field), "{text}");
        }
    }

    // ---- SPEC-20261121-mixed-profile-read: which profile file a reader opens. ----------------

    const EARLIER: &str = crate::state_root::EARLIER_PROJECT_DIR;
    const MIXED_PLAIN: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"]}"#;
    const MIXED_MFLOW: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": {"flow": "m-flow", "integration_branch": "integ"}}"#;
    const MIXED_BROKEN: &str = r#"{"schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"], "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": {"flow": "bogus-flow"}}"#;

    fn mixed_put(root: &Path, dir: &str, bytes: &str) {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join("project.yaml"), bytes).unwrap();
    }

    fn mixed_flow(root: &Path) -> Option<String> {
        read_profile(root).unwrap().0.work_flow.map(|w| w.flow)
    }

    #[test]
    fn mixed_layout_reads_the_newer_profile_when_both_exist() {
        let t = tempfile::tempdir().unwrap();
        mixed_put(t.path(), EARLIER, MIXED_PLAIN);
        mixed_put(t.path(), ".moai", MIXED_MFLOW);
        assert_eq!(mixed_flow(t.path()).as_deref(), Some("m-flow"));
        assert_eq!(read_rel(t.path()), ".moai/project.yaml");
        assert_eq!(
            existing_project_id(t.path()).unwrap().as_deref(),
            Some("demo")
        );
    }

    #[test]
    fn mixed_layout_keeps_the_layouts_own_folder_when_only_one_profile_exists() {
        let earlier = tempfile::tempdir().unwrap();
        mixed_put(earlier.path(), EARLIER, MIXED_MFLOW);
        assert_eq!(mixed_flow(earlier.path()).as_deref(), Some("m-flow"));
        assert_eq!(read_rel(earlier.path()), format!("{EARLIER}/project.yaml"));

        // Only the newer file, no marker and an earlier folder with no profile: the layout is not
        // `rust`, so the reader still looks where it always did and finds none.
        let newer = tempfile::tempdir().unwrap();
        mixed_put(newer.path(), ".moai", MIXED_MFLOW);
        fs::create_dir(newer.path().join(EARLIER)).unwrap();
        assert_eq!(
            read_profile(newer.path()).unwrap_err(),
            PROFILE_MISSING.to_string()
        );
        assert_eq!(read_rel(newer.path()), format!("{EARLIER}/project.yaml"));

        // The same newer file with no earlier folder at all is a new tree: it resolves to
        // `.moai` and the profile is read there.
        let fresh = tempfile::tempdir().unwrap();
        mixed_put(fresh.path(), ".moai", MIXED_MFLOW);
        assert_eq!(read_rel(fresh.path()), ".moai/project.yaml");
        assert!(read_profile(fresh.path()).is_ok());

        // A `rust` layout (valid marker) reads `.moai`, with or without the earlier file.
        for with_earlier in [false, true] {
            let t = tempfile::tempdir().unwrap();
            mixed_put(t.path(), ".moai", MIXED_MFLOW);
            fs::write(
                t.path().join(".moai").join(crate::state_root::RUST_MARKER),
                crate::state_root::marker_bytes("test", &[]),
            )
            .unwrap();
            if with_earlier {
                mixed_put(t.path(), EARLIER, MIXED_PLAIN);
            }
            assert_eq!(mixed_flow(t.path()).as_deref(), Some("m-flow"));
            assert_eq!(read_rel(t.path()), ".moai/project.yaml");
        }
    }

    #[test]
    fn mixed_layout_newer_profile_that_cannot_be_read_is_no_reason_to_fall_back() {
        let t = tempfile::tempdir().unwrap();
        mixed_put(t.path(), EARLIER, MIXED_MFLOW);
        mixed_put(t.path(), ".moai", MIXED_BROKEN);
        assert!(read_profile(t.path()).is_err());
        assert_eq!(read_rel(t.path()), ".moai/project.yaml");
    }

    #[cfg(unix)]
    #[test]
    fn mixed_layout_a_linked_newer_profile_is_not_chosen() {
        let t = tempfile::tempdir().unwrap();
        mixed_put(t.path(), EARLIER, MIXED_PLAIN);
        fs::create_dir_all(t.path().join(".moai")).unwrap();
        let real = t.path().join("elsewhere.yaml");
        fs::write(&real, MIXED_MFLOW).unwrap();
        std::os::unix::fs::symlink(&real, t.path().join(".moai").join("project.yaml")).unwrap();
        assert_eq!(read_rel(t.path()), format!("{EARLIER}/project.yaml"));
        assert_eq!(mixed_flow(t.path()), None);
    }
}
