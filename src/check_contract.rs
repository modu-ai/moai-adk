//! The project check contract (SPEC-20261231-project-check-contract): what a project declares
//! about its structure and its checks, and the options every runner of those checks is given.
//! A profile with no `structure` key has no contract, and every caller then behaves as before
//! (REQ-16).

use crate::profile::{portable_id, Profile};
use crate::project_ci::{command_ok, CheckEntry, DeclaredCheck};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The most packages one contract declares.
pub const PACKAGES_MAX: usize = 256;
/// The most entries one list of the contract holds.
pub const LIST_MAX: usize = 256;
/// The longest path or glob of the contract, in bytes.
pub const PATH_BYTES: usize = 512;
/// The longest language name, in bytes.
const LANGUAGE_BYTES: usize = 80;

/// The stage a check is first needed at; a later stage includes the earlier ones (REQ-24).
#[derive(
    Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    #[default]
    Change,
    Landing,
    Release,
    Full,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Single,
    Monorepo,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    App,
    Package,
}

/// What a check spreads over: its command runs once per package folder.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Each {
    Package,
}

/// When a pass of a check may not be cited again: `never` for a check that reads state outside
/// the code.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Evidence {
    Never,
}

/// The profile's `structure` key.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    pub layout: Layout,
    pub packages: Vec<Package>,
    /// Paths every check reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<String>,
    /// Globs of paths that no check reads unless something names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_effect: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Tool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub id: String,
    /// The package folder, relative to the project; `.` is the repository root.
    pub path: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manager: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    /// Paths the package reads without depending on their owner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_reads: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deploy: Option<String>,
}

/// A tool whose version is part of every fingerprint.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub id: String,
    /// The command that prints the version.
    pub version: String,
}

/// A project's contract: its structure and the checks declared with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    pub structure: Structure,
    pub checks: Vec<DeclaredCheck>,
}

impl Contract {
    /// The contract of `profile`; `None` without a `structure` key.
    pub fn from_profile(profile: &Profile) -> Option<Contract> {
        Some(Contract {
            structure: profile.structure.clone()?,
            checks: profile.checks.clone().unwrap_or_default(),
        })
    }
}

/// What one run of declared checks does. Every caller says it: nothing here is guessed from
/// how the run was started (REQ-24, REQ-25).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunOpts {
    /// The checks of this stage and of the earlier ones run.
    pub up_to: Stage,
    /// A recorded pass of the same fingerprint may answer for a check.
    pub read_records: bool,
    /// `quick` runs in place of `command` where a check declares one.
    pub use_quick: bool,
}

impl RunOpts {
    /// Every declared check with its `command`, no record read.
    pub const EVERY: RunOpts = RunOpts {
        up_to: Stage::Full,
        read_records: false,
        use_quick: false,
    };
}

/// A key of an object and the name a refusal of its value carries.
type Keys = &'static [(&'static str, &'static str)];

const STRUCTURE: Keys = &[
    ("layout", "structure.layout"),
    ("packages", "structure.packages"),
    ("shared", "structure.shared"),
    ("no_effect", "structure.no_effect"),
    ("tools", "structure.tools"),
];
const PACKAGE: Keys = &[
    ("id", "structure.packages.id"),
    ("path", "structure.packages.path"),
    ("kind", "structure.packages.kind"),
    ("languages", "structure.packages.languages"),
    ("manager", "structure.packages.manager"),
    ("depends_on", "structure.packages.depends_on"),
    ("also_reads", "structure.packages.also_reads"),
    ("artifacts", "structure.packages.artifacts"),
    ("deploy", "structure.packages.deploy"),
];
const TOOL: Keys = &[
    ("id", "structure.tools.id"),
    ("version", "structure.tools.version"),
];
const CHECK: Keys = &[
    ("id", "checks"),
    ("command", "checks"),
    ("each", "checks.each"),
    ("inputs", "checks.inputs"),
    ("stage", "checks.stage"),
    ("evidence", "checks.evidence"),
    ("quick", "checks.quick"),
];

/// The field of the profile key `key` (`structure` or `checks`) whose value does not have the
/// shape of the contract; `None` when the shape is right, or for any other key. It repeats no
/// text of the value.
pub(crate) fn misshapen(key: &str, value: &Value) -> Option<&'static str> {
    if value.is_null() {
        return None;
    }
    match key {
        "structure" => {
            let smallest = json!({"layout": "single", "packages": []});
            misshapen_object::<Structure>(value, &smallest, STRUCTURE, "structure").map(|name| {
                match name {
                    "structure.packages" => misshapen_list::<Package>(
                        &value["packages"],
                        &json!({"id": "a", "path": ".", "kind": "app"}),
                        PACKAGE,
                        name,
                    )
                    .unwrap_or(name),
                    "structure.tools" => misshapen_list::<Tool>(
                        &value["tools"],
                        &json!({"id": "a", "version": "a"}),
                        TOOL,
                        name,
                    )
                    .unwrap_or(name),
                    _ => name,
                }
            })
        }
        "checks" => misshapen_list::<DeclaredCheck>(
            value,
            &json!({"id": "a", "command": "a"}),
            CHECK,
            "checks",
        ),
        _ => None,
    }
}

/// The name of the first key `T` refuses in `value`, found by putting that one value into
/// `smallest`; `whole` for a value that is no object or holds an unknown key.
fn misshapen_object<T: DeserializeOwned>(
    value: &Value,
    smallest: &Value,
    keys: Keys,
    whole: &'static str,
) -> Option<&'static str> {
    if T::deserialize(value).is_ok() {
        return None;
    }
    let Some(map) = value.as_object() else {
        return Some(whole);
    };
    if !map.keys().all(|k| keys.iter().any(|(key, _)| key == k)) {
        return Some(whole);
    }
    let bad = keys.iter().find(|(key, _)| {
        let mut probe = smallest.clone();
        match map.get(*key) {
            Some(value) => probe[*key] = value.clone(),
            None => {
                probe.as_object_mut().expect("an object").remove(*key);
            }
        }
        T::deserialize(&probe).is_err()
    });
    Some(bad.map_or(whole, |(_, name)| name))
}

/// [`misshapen_object`] over the entries of a list.
fn misshapen_list<T: DeserializeOwned>(
    value: &Value,
    smallest: &Value,
    keys: Keys,
    whole: &'static str,
) -> Option<&'static str> {
    match value.as_array() {
        None => Some(whole),
        Some(list) => list
            .iter()
            .find_map(|entry| misshapen_object::<T>(entry, smallest, keys, whole)),
    }
}

/// True for a path or glob that stays inside the project, written from its root.
fn inside(path: &str) -> bool {
    let walk = path.strip_suffix('/').unwrap_or(path);
    path.len() <= PATH_BYTES
        && path == path.trim()
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        // A drive letter, and git's pathspec magic.
        && !path.starts_with(':')
        && path.as_bytes().get(1) != Some(&b':')
        && walk.split('/').all(|part| !matches!(part, "" | "." | ".."))
        && !crate::secret_shaped(path)
}

fn all_inside(paths: &[String]) -> bool {
    paths.len() <= LIST_MAX && paths.iter().all(|p| inside(p))
}

fn language_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LANGUAGE_BYTES
        && !name.chars().any(char::is_control)
        && !crate::secret_shaped(name)
}

/// True for the ids of a list when each is a portable id and none repeats.
fn distinct_ids<'a>(mut ids: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = std::collections::HashSet::new();
    ids.all(|id| portable_id(id) && seen.insert(id))
}

/// True when following `depends_on` from some package comes back to it.
fn has_cycle(packages: &[Package]) -> bool {
    let mut left: Vec<&Package> = packages.iter().collect();
    loop {
        let before = left.len();
        let ids: std::collections::HashSet<&str> = left.iter().map(|p| p.id.as_str()).collect();
        // Take away every package whose dependencies are all taken away already.
        left.retain(|p| p.depends_on.iter().any(|d| ids.contains(d.as_str())));
        if left.len() == before {
            return before != 0;
        }
    }
}

/// The rules the types cannot hold. The error is the name of the refused field.
pub(crate) fn validate(
    structure: Option<&Structure>,
    checks: &[DeclaredCheck],
) -> Result<(), &'static str> {
    if let Some(s) = structure {
        validate_structure(s)?;
    }
    let packages = structure.map_or(&[][..], |s| &s.packages);
    let declared = |name: &str| packages.iter().any(|p| p.id == name);
    for check in checks {
        if let Some(inputs) = &check.inputs {
            // An entry that is no package id is a path.
            if inputs.is_empty() || !all_inside(inputs) {
                return Err("checks.inputs");
            }
        }
        if check.quick.as_deref().is_some_and(|c| !command_ok(c)) {
            return Err("checks.quick");
        }
        if check.each.is_some() {
            let spreads = match &check.inputs {
                Some(inputs) => inputs.iter().any(|i| declared(i)),
                None => !packages.is_empty(),
            };
            if !spreads {
                return Err("checks.each");
            }
        }
    }
    Ok(())
}

fn validate_structure(s: &Structure) -> Result<(), &'static str> {
    let refuse = |ok: bool, name: &'static str| if ok { Ok(()) } else { Err(name) };
    refuse(s.packages.len() <= PACKAGES_MAX, "structure.packages")?;
    // Every id first: `depends_on` is read against them.
    refuse(
        distinct_ids(s.packages.iter().map(|p| p.id.as_str())),
        "structure.packages.id",
    )?;
    for p in &s.packages {
        let folder = p.path == "." || (inside(&p.path) && !p.path.contains(['*', '?', '[']));
        refuse(folder, "structure.packages.path")?;
        refuse(
            p.languages.len() <= LIST_MAX && p.languages.iter().all(|l| language_ok(l)),
            "structure.packages.languages",
        )?;
        refuse(
            p.manager.as_deref().is_none_or(portable_id),
            "structure.packages.manager",
        )?;
        refuse(
            p.depends_on.len() <= LIST_MAX
                && p.depends_on
                    .iter()
                    .all(|d| s.packages.iter().any(|other| &other.id == d)),
            "structure.packages.depends_on",
        )?;
        refuse(all_inside(&p.also_reads), "structure.packages.also_reads")?;
        refuse(all_inside(&p.artifacts), "structure.packages.artifacts")?;
        refuse(
            p.deploy.as_deref().is_none_or(portable_id),
            "structure.packages.deploy",
        )?;
    }
    refuse(!has_cycle(&s.packages), "structure.packages.depends_on")?;
    refuse(all_inside(&s.shared), "structure.shared")?;
    refuse(all_inside(&s.no_effect), "structure.no_effect")?;
    refuse(s.tools.len() <= LIST_MAX, "structure.tools")?;
    refuse(
        distinct_ids(s.tools.iter().map(|t| t.id.as_str())),
        "structure.tools.id",
    )?;
    refuse(
        s.tools.iter().all(|t| command_ok(&t.version)),
        "structure.tools.version",
    )
}

// ---- The engine: what each declared check reads, its digest and its pass records ----

/// The tracked files of a commit: path to mode and object id.
type Tree = BTreeMap<String, (String, String)>;

fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    let out = cmd
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|_| "git did not run".to_string())?;
    if !out.status.success() {
        return Err(format!("git {} failed", args[0]));
    }
    Ok(out.stdout)
}

fn read_tree(root: &Path, commit: &str) -> Result<Tree, String> {
    let out = git_bytes(root, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    let mut tree = Tree::new();
    for row in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let row = String::from_utf8_lossy(row);
        let (head, path) = row.split_once('\t').ok_or("unreadable tree row")?;
        let mut words = head.split(' ');
        let (mode, oid) = (words.next(), words.nth(1));
        match (mode, oid) {
            (Some(mode), Some(oid)) => tree.insert(path.to_string(), (mode.into(), oid.into())),
            _ => return Err("unreadable tree row".into()),
        };
    }
    Ok(tree)
}

/// The paths the checkout holds that are not what `HEAD` holds, files git neither tracks nor
/// ignores included.
fn uncommitted(root: &Path, own: &str) -> Result<Vec<String>, String> {
    let out = git_bytes(
        root,
        &[
            "status",
            "--porcelain",
            "-z",
            "--no-renames",
            "--untracked-files=all",
        ],
    )?;
    Ok(out
        .split(|b| *b == 0)
        .filter(|r| r.len() > 3)
        .map(|r| String::from_utf8_lossy(&r[3..]).into_owned())
        // The run's own output folders are no input of any check.
        .filter(|p| !p.starts_with("target/check-affected-") && (own.is_empty() || !under(p, own)))
        .collect())
}

fn trimmed(folder: &str) -> &str {
    folder.strip_suffix('/').unwrap_or(folder)
}

/// True when `path` is `folder` or lies in it; `.` holds every path.
fn under(path: &str, folder: &str) -> bool {
    let folder = trimmed(folder);
    folder == "."
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// True when the declared path or glob `entry` names `path`.
fn names(entry: &str, path: &str) -> bool {
    under(path, entry)
        || crate::worktree_include::glob_match(trimmed(entry).as_bytes(), path.as_bytes())
}

/// What one instance of a check reads (REQ-5).
struct Reads {
    /// Every tracked path.
    whole: bool,
    /// The folders of the packages it reads.
    folders: Vec<String>,
    /// The paths and globs that name an input.
    named: Vec<String>,
    /// The folders of every package below the repository root.
    packages: Vec<String>,
    no_effect: Vec<String>,
}

impl Reads {
    fn of(s: &Structure, check: &DeclaredCheck, package: Option<&Package>) -> Reads {
        let find = |id: &str| s.packages.iter().find(|p| p.id == id);
        let mut named = s.shared.clone();
        let mut wanted: Vec<&Package> = Vec::new();
        let mut whole = false;
        match (package, &check.inputs) {
            (Some(p), _) => wanted.push(p),
            (None, Some(inputs)) => {
                for input in inputs {
                    match find(input) {
                        Some(p) => wanted.push(p),
                        None => named.push(input.clone()),
                    }
                }
            }
            (None, None) => whole = true,
        }
        whole |= wanted.iter().any(|p| p.path == ".");
        // A root package's dependencies are read by every check.
        wanted.extend(s.packages.iter().filter(|p| p.path == "."));
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut folders = Vec::new();
        while let Some(p) = wanted.pop() {
            if !seen.insert(p.id.as_str()) {
                continue;
            }
            if p.path != "." {
                folders.push(p.path.clone());
            }
            named.extend(p.also_reads.iter().cloned());
            wanted.extend(p.depends_on.iter().filter_map(|d| find(d)));
        }
        // The root package's own folder is the whole tree, which only its own checks read.
        Reads {
            whole,
            folders,
            named,
            packages: s
                .packages
                .iter()
                .filter(|p| p.path != ".")
                .map(|p| p.path.clone())
                .collect(),
            no_effect: s.no_effect.clone(),
        }
    }

    fn holds(&self, path: &str) -> bool {
        let named = || self.named.iter().any(|n| names(n, path));
        let outside = !self.packages.iter().any(|f| under(path, f));
        if outside && self.no_effect.iter().any(|n| names(n, path)) {
            return named();
        }
        self.whole || outside || self.folders.iter().any(|f| under(path, f)) || named()
    }
}

/// The newest completed run of one digest, as it is stored.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PassRecord {
    pub check: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    pub fingerprint: String,
    pub head: String,
    pub exit: i32,
    pub secs: u64,
    /// Seconds since the Unix epoch at the end of the run.
    pub at: u64,
    pub log: String,
    pub command: String,
    pub tools: BTreeMap<String, String>,
    /// Path, mode and object id of every input.
    pub inputs: Vec<(String, String, String)>,
}

/// What a store answers for a key.
pub enum Found {
    Nothing,
    /// A record is there and does not read.
    Damaged,
    Record(Box<PassRecord>),
}

/// Where pass records are kept. A landing adds its own check of the ledger row (REQ-21).
pub trait PassRecords {
    /// The newest run of `fingerprint`.
    fn find(&self, fingerprint: &str) -> Found;
    /// The newest run of this check and package, of any digest.
    fn newest(&self, check: &str, package: Option<&str>) -> Found;
    /// Removes the stored run of `fingerprint`, so nothing cites it while it runs again.
    fn revoke(&self, fingerprint: &str) -> Result<(), String>;
    /// Keeps `record` and a copy of the log at `log`.
    fn write(&self, record: &PassRecord, log: &Path) -> Result<(), String>;
}

/// The records of one project under HOME: `projects/<id>/check-records`. They outlive the
/// worktree that wrote them.
pub struct HomeRecords {
    home_root: PathBuf,
    dir: PathBuf,
}

fn hex_digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl HomeRecords {
    /// The records of the registered project `project_id`; `None` without a HOME or when the
    /// project's folder does not exist there (only registration makes it).
    pub fn of(project_id: &str) -> Option<HomeRecords> {
        if !portable_id(project_id) {
            return None;
        }
        let home_root = crate::layout::default_home_root()?;
        let project = home_root.join("projects").join(project_id);
        project.is_dir().then(|| HomeRecords {
            dir: project.join("check-records"),
            home_root,
        })
    }

    fn latest(&self, check: &str, package: Option<&str>) -> PathBuf {
        let key = format!("{check}\n{}", package.unwrap_or_default());
        self.dir
            .join("latest")
            .join(format!("{}.json", &hex_digest(key.as_bytes())[..32]))
    }

    fn read(&self, path: &Path) -> Found {
        if crate::layout::refuse_linked_home_path(&self.home_root, path).is_err() {
            return Found::Damaged;
        }
        match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(record) => Found::Record(Box::new(record)),
                Err(_) => Found::Damaged,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Found::Nothing,
            Err(_) => Found::Damaged,
        }
    }

    /// Writes `bytes` to `path` through a temporary file beside it.
    fn put(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        let failed = |_| "check record not written".to_string();
        let parent = path.parent().ok_or("check record not written")?;
        crate::layout::refuse_linked_home_path(&self.home_root, path).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(parent).map_err(failed)?;
        let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
        std::fs::write(&tmp, bytes).map_err(failed)?;
        std::fs::rename(&tmp, path).map_err(failed)
    }
}

impl PassRecords for HomeRecords {
    fn find(&self, fingerprint: &str) -> Found {
        self.read(&self.dir.join(format!("{fingerprint}.json")))
    }

    fn newest(&self, check: &str, package: Option<&str>) -> Found {
        self.read(&self.latest(check, package))
    }

    fn revoke(&self, fingerprint: &str) -> Result<(), String> {
        let path = self.dir.join(format!("{fingerprint}.json"));
        let home = self.home_root.parent().ok_or("home root unavailable")?;
        crate::home_write::check(home).map_err(String::from)?;
        crate::layout::refuse_linked_home_path(&self.home_root, &path)
            .map_err(|e| e.to_string())?;
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err("an earlier pass record could not be removed".to_string())
            }
            _ => Ok(()),
        }
    }

    fn write(&self, record: &PassRecord, log: &Path) -> Result<(), String> {
        let home = self.home_root.parent().ok_or("home root unavailable")?;
        crate::home_write::check(home).map_err(String::from)?;
        let kept = self
            .dir
            .join("logs")
            .join(format!("{}.log", record.fingerprint));
        self.put(&kept, &std::fs::read(log).unwrap_or_default())?;
        let record = PassRecord {
            log: kept.to_string_lossy().into_owned(),
            ..record.clone()
        };
        let bytes = serde_json::to_vec_pretty(&record).map_err(|_| "encode failed")?;
        self.put(
            &self.latest(&record.check, record.package.as_deref()),
            &bytes,
        )?;
        self.put(
            &self.dir.join(format!("{}.json", record.fingerprint)),
            &bytes,
        )
    }
}

/// What a run does with one instance, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Reused(Box<PassRecord>),
    Run(String),
}

/// One instance of a declared check in one run.
pub struct Planned {
    pub check: String,
    pub package: Option<String>,
    /// The folder the command runs in, from the project root.
    pub folder: String,
    /// What this run starts: `command`, or `quick`.
    pub command: String,
    /// True when `command` is the check's `quick`, which leaves no record.
    pub quick: bool,
    pub decision: Decision,
    evidence_never: bool,
    declared: String,
    reads: Reads,
    /// Each reference that widened the inputs, as `file:line -> target`.
    references: Vec<String>,
    /// The first input the reference search could not read.
    unread: Option<String>,
    inputs: Vec<(String, String, String)>,
    fingerprint: String,
    /// The exit of this run, once the instance ran.
    exit: Option<i32>,
}

impl Planned {
    /// The step label: `check:<id>`, or `check:<id>@<package>`.
    pub fn label(&self) -> String {
        match &self.package {
            Some(p) => format!("check:{}@{p}", self.check),
            None => format!("check:{}", self.check),
        }
    }
}

/// The declared checks of one run of a project with a contract.
pub struct Session {
    root: PathBuf,
    head: String,
    /// The folder of the run's own output, from the root; empty when it lies outside.
    own: String,
    opts: RunOpts,
    store: Option<HomeRecords>,
    tools: BTreeMap<String, String>,
    /// The first tool whose version command failed.
    unreadable_tool: Option<String>,
    pub planned: Vec<Planned>,
}

/// The output of a tool's version command, `None` when it fails or prints nothing.
fn tool_version(root: &Path, command: &str) -> Option<String> {
    let out = Command::new(crate::program::resolve("sh"))
        .args(["-c", command])
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

impl Session {
    /// The instances of `contract` at `head`, which the checkout at `root` is at, each with
    /// what this run does with it.
    pub fn open(
        root: &Path,
        head: &str,
        own: &str,
        project_id: &str,
        contract: &Contract,
        opts: RunOpts,
    ) -> Result<Session, String> {
        let tree = read_tree(root, head)?;
        let sources = Sources::read(root, head, &tree);
        let mut tools = BTreeMap::new();
        let mut unreadable_tool = None;
        for tool in &contract.structure.tools {
            match tool_version(root, &tool.version) {
                Some(version) => {
                    tools.insert(tool.id.clone(), version);
                }
                None => {
                    unreadable_tool.get_or_insert_with(|| tool.id.clone());
                }
            }
        }
        let mut session = Session {
            root: root.to_path_buf(),
            head: head.to_string(),
            own: own.to_string(),
            opts,
            store: HomeRecords::of(project_id),
            tools,
            unreadable_tool,
            planned: Vec::new(),
        };
        let s = &contract.structure;
        for check in &contract.checks {
            if check.stage.unwrap_or_default() > opts.up_to {
                continue;
            }
            let spread: Vec<Option<&Package>> = match (check.each, &check.inputs) {
                (None, _) => vec![None],
                (Some(Each::Package), None) => s.packages.iter().map(Some).collect(),
                (Some(Each::Package), Some(inputs)) => s
                    .packages
                    .iter()
                    .filter(|p| inputs.contains(&p.id))
                    .map(Some)
                    .collect(),
            };
            for package in spread {
                let planned = session.instance(s, check, package, &tree, &sources)?;
                session.planned.push(planned);
            }
        }
        for i in 0..session.planned.len() {
            session.decide(i);
        }
        Ok(session)
    }

    fn instance(
        &self,
        s: &Structure,
        check: &DeclaredCheck,
        package: Option<&Package>,
        tree: &Tree,
        sources: &Result<Sources, String>,
    ) -> Result<Planned, String> {
        let mut reads = Reads::of(s, check, package);
        let (references, unread) = match sources {
            Ok(sources) => {
                let folder = package.map_or(".", |p| trimmed(&p.path));
                let mut from = vec![folder];
                from.extend(
                    s.packages
                        .iter()
                        .filter(|p| check.inputs.iter().flatten().any(|i| *i == p.id))
                        .map(|p| trimmed(&p.path)),
                );
                let commands: Vec<&str> = std::iter::once(check.command.as_str())
                    .chain(check.quick.as_deref())
                    .collect();
                follow(s, tree, sources, &mut reads, &commands, &from)
            }
            Err(why) => (Vec::new(), Some(why.clone())),
        };
        let inputs: Vec<(String, String, String)> = tree
            .iter()
            .filter(|(path, _)| reads.holds(path))
            .map(|(path, (mode, oid))| (path.clone(), mode.clone(), oid.clone()))
            .collect();
        let declared = serde_json::to_string(&(check, package)).map_err(|_| "encode failed")?;
        let text = serde_json::to_vec(&(
            "moai-check-1",
            &declared,
            &self.tools,
            std::env::consts::OS,
            std::env::consts::ARCH,
            &inputs,
        ))
        .map_err(|_| "encode failed")?;
        let quick = self.opts.use_quick && check.quick.is_some();
        Ok(Planned {
            check: check.id.clone(),
            package: package.map(|p| p.id.clone()),
            folder: package.map_or(".", |p| trimmed(&p.path)).to_string(),
            command: match (&check.quick, quick) {
                (Some(q), true) => q.clone(),
                _ => check.command.clone(),
            },
            quick,
            decision: Decision::Run(String::new()),
            evidence_never: check.evidence == Some(Evidence::Never),
            declared,
            reads,
            references,
            unread,
            inputs,
            fingerprint: hex_digest(&text),
            exit: None,
        })
    }

    /// The first uncommitted path among the inputs of instance `i`.
    fn dirty(&self, i: usize) -> Result<Option<String>, String> {
        let reads = &self.planned[i].reads;
        Ok(uncommitted(&self.root, &self.own)?
            .into_iter()
            .find(|p| reads.holds(p)))
    }

    /// Why no record answers for instance `i`, or the record that does (REQ-6, REQ-7).
    fn lookup(&self, i: usize) -> Decision {
        let p = &self.planned[i];
        let run = |reason: &str| Decision::Run(reason.to_string());
        if p.evidence_never {
            return run("evidence never");
        }
        if let Some(tool) = &self.unreadable_tool {
            return Decision::Run(format!("tool version unreadable: {tool}"));
        }
        if let Some(path) = &p.unread {
            return Decision::Run(format!("cannot read {path}"));
        }
        match self.dirty(i) {
            Ok(None) => {}
            Ok(Some(path)) => return Decision::Run(format!("uncommitted input: {path}")),
            Err(e) => return Decision::Run(e),
        }
        if !self.opts.read_records {
            return run("this run reads no record");
        }
        let Some(store) = &self.store else {
            return run("no record store: the project is not registered under HOME");
        };
        match store.find(&p.fingerprint) {
            Found::Damaged => run("record unreadable"),
            Found::Record(r) if r.fingerprint != p.fingerprint => run("record unreadable"),
            Found::Record(r) if r.exit != 0 => run("the newest run failed"),
            Found::Record(r) if !Path::new(&r.log).is_file() => run("the record's log is gone"),
            Found::Record(r) => Decision::Reused(r),
            Found::Nothing => match store.newest(&p.check, p.package.as_deref()) {
                Found::Nothing => run("no record"),
                Found::Damaged => run("record unreadable"),
                Found::Record(last) => Decision::Run(self.difference(i, &last)),
            },
        }
    }

    /// What instance `i` holds that the run `last` did not.
    fn difference(&self, i: usize, last: &PassRecord) -> String {
        let p = &self.planned[i];
        if last.fingerprint == p.fingerprint {
            return "the last run of these inputs did not finish".to_string();
        }
        if let Some(id) = self
            .tools
            .iter()
            .find(|(id, version)| last.tools.get(*id) != Some(*version))
            .map(|(id, _)| id)
        {
            return format!("tool {id} changed");
        }
        let now: BTreeSet<&(String, String, String)> = p.inputs.iter().collect();
        let then: BTreeSet<&(String, String, String)> = last.inputs.iter().collect();
        match now.symmetric_difference(&then).map(|(path, ..)| path).min() {
            Some(path) => format!("changed: {path}"),
            None => "the check's declaration changed".to_string(),
        }
    }

    fn decide(&mut self, i: usize) {
        self.planned[i].decision = self.lookup(i);
    }

    /// Asks the records again just before instance `i` would start: another run may have
    /// passed it while this one waited for its work slot (REQ-6). True when it has to run, and
    /// then the stored run of its inputs is removed first: a run that fails, is killed or
    /// cannot be recorded leaves no pass to cite (REQ-10).
    pub fn start(&mut self, i: usize) -> Result<bool, String> {
        self.decide(i);
        let p = &self.planned[i];
        if matches!(p.decision, Decision::Reused(_)) {
            return Ok(false);
        }
        if let Some(store) = &self.store {
            store.revoke(&p.fingerprint)?;
        }
        Ok(true)
    }

    /// True when a pass of instance `i` may be kept: a run of `command` over committed inputs
    /// that did not change under it (REQ-10).
    fn keeps(&self, i: usize) -> Result<bool, String> {
        let moved = git_bytes(&self.root, &["rev-parse", "HEAD"])?;
        Ok(!self.planned[i].quick
            && self.unreadable_tool.is_none()
            && self.planned[i].unread.is_none()
            && String::from_utf8_lossy(&moved).trim() == self.head
            && self.dirty(i)?.is_none())
    }

    /// Takes the end of instance `i`'s command. A failure is recorded whatever the run was
    /// over; a pass only when [`Session::keeps`] allows it.
    pub fn finished(&mut self, i: usize, exit: i32, secs: u64, log: &Path) -> Result<(), String> {
        self.planned[i].exit = Some(exit);
        if self.planned[i].evidence_never || (exit == 0 && !self.keeps(i)?) {
            return Ok(());
        }
        let p = &self.planned[i];
        let Some(store) = &self.store else {
            return Ok(());
        };
        let record = PassRecord {
            check: p.check.clone(),
            package: p.package.clone(),
            fingerprint: p.fingerprint.clone(),
            head: self.head.clone(),
            exit,
            secs,
            at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            log: String::new(),
            command: p.declared.clone(),
            tools: self.tools.clone(),
            inputs: p.inputs.clone(),
        };
        store.write(&record, log)
    }

    /// `result.contract`: one entry per instance with `ran`, `reused`, `failed` or `not_run`.
    pub fn answer(&self) -> Vec<Value> {
        self.planned
            .iter()
            .map(|p| {
                let mut entry = json!({"check": p.check});
                if let Some(package) = &p.package {
                    entry["package"] = json!(package);
                }
                match (&p.decision, p.exit) {
                    (Decision::Reused(r), _) => {
                        entry["outcome"] = json!("reused");
                        entry["head"] = json!(r.head);
                        entry["at"] = json!(r.at);
                        entry["log"] = json!(r.log);
                    }
                    // A command that is not there gave no verdict of its own (REQ-9).
                    (Decision::Run(_), Some(127)) => {
                        entry["outcome"] = json!("not_run");
                        entry["reason"] = json!("command not found");
                    }
                    (Decision::Run(reason), exit) => {
                        entry["outcome"] = json!(match exit {
                            Some(0) => "ran",
                            Some(_) => "failed",
                            None => "not_run",
                        });
                        entry["reason"] = json!(reason);
                    }
                }
                if !p.references.is_empty() {
                    entry["references"] = json!(p.references);
                }
                entry
            })
            .collect()
    }
}

impl Session {
    /// The instance whose step carries `label`.
    pub fn index(&self, label: &str) -> Option<usize> {
        self.planned.iter().position(|p| p.label() == label)
    }

    /// The instances this run starts, as the entries its check steps are built from: the id is
    /// the step label without `check:`, and an instance of a package runs in its folder.
    pub fn to_run(&self) -> Vec<CheckEntry> {
        self.planned
            .iter()
            .filter(|p| matches!(p.decision, Decision::Run(_)))
            .map(|p| CheckEntry {
                id: p.label()["check:".len()..].to_string(),
                command: if p.folder == "." {
                    p.command.clone()
                } else {
                    // A newline, so a command that ends in a comment or `&` keeps its shape.
                    format!(
                        "cd -- '{}' || exit 125\n{}",
                        p.folder.replace('\'', "'\\''"),
                        p.command
                    )
                },
            })
            .collect()
    }
}

/// What the reference search reads from the candidate commit (REQ-19, REQ-20).
struct Sources {
    /// The lines that hold `../`, by path.
    lines: BTreeMap<String, Vec<(u64, String)>>,
    /// The target of each symbolic link that could be read.
    links: BTreeMap<String, String>,
    /// The paths whose object is not in the repository.
    absent: BTreeSet<String>,
}

const LINK_MODE: &str = "120000";
const SUBMODULE_MODE: &str = "160000";

/// `git` with `input` on its stdin: the exit code and stdout.
fn git_fed(root: &Path, args: &[&str], input: Vec<u8>) -> Result<(Option<i32>, Vec<u8>), String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    let mut child = cmd
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| "git did not run".to_string())?;
    let mut stdin = child.stdin.take().ok_or("git has no stdin")?;
    // Written beside the read, so neither side waits on a full pipe.
    let writer = std::thread::spawn(move || std::io::Write::write_all(&mut stdin, &input));
    let out = child
        .wait_with_output()
        .map_err(|_| "git did not finish".to_string())?;
    // A command that reads no input may end before the write does.
    let _ = writer.join();
    Ok((out.status.code(), out.stdout))
}

impl Sources {
    fn read(root: &Path, head: &str, tree: &Tree) -> Result<Sources, String> {
        let oids: String = tree
            .values()
            .filter(|(mode, _)| mode != SUBMODULE_MODE)
            .map(|(_, oid)| format!("{oid}\n"))
            .collect();
        let (code, out) = git_fed(root, &["cat-file", "--batch-check"], oids.into_bytes())?;
        if code != Some(0) {
            return Err("git cat-file failed".into());
        }
        // `git grep` ends with 0 over an absent object, so absence is asked for here.
        let gone: BTreeSet<String> = String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|l| l.strip_suffix(" missing"))
            .map(str::to_string)
            .collect();
        let mut absent: BTreeSet<String> = tree
            .iter()
            .filter(|(_, (_, oid))| gone.contains(oid))
            .map(|(path, _)| path.clone())
            .collect();
        let mut links = BTreeMap::new();
        for (path, (mode, oid)) in tree {
            if mode != LINK_MODE || absent.contains(path) {
                continue;
            }
            match git_bytes(root, &["cat-file", "blob", oid]).map(String::from_utf8) {
                Ok(Ok(target)) => {
                    links.insert(path.clone(), target);
                }
                _ => {
                    absent.insert(path.clone());
                }
            }
        }
        let (code, out) = git_fed(
            root,
            &[
                "grep",
                "-z",
                "-n",
                "-a",
                "-F",
                "--full-name",
                "--no-color",
                "--no-column",
                "--no-recurse-submodules",
                "-e",
                "../",
                head,
            ],
            Vec::new(),
        )?;
        // 1 is "no line matches".
        if !matches!(code, Some(0 | 1)) {
            return Err("git grep failed".into());
        }
        let mut lines: BTreeMap<String, Vec<(u64, String)>> = BTreeMap::new();
        let mut rest = out.as_slice();
        while !rest.is_empty() {
            let mut field = |end: u8| -> Result<String, String> {
                let at = rest
                    .iter()
                    .position(|b| *b == end)
                    .ok_or("unreadable grep row")?;
                let text = String::from_utf8_lossy(&rest[..at]).into_owned();
                rest = &rest[at + 1..];
                Ok(text)
            };
            let (name, number, text) = (field(0)?, field(0)?, field(b'\n')?);
            let path = name
                .strip_prefix(head)
                .and_then(|n| n.strip_prefix(':'))
                .ok_or("unreadable grep row")?;
            let number = number.parse().map_err(|_| "unreadable grep row")?;
            lines
                .entry(path.to_string())
                .or_default()
                .push((number, text));
        }
        Ok(Sources {
            lines,
            links,
            absent,
        })
    }
}

/// The tracked files `target` stands for: itself, or every file under it.
fn tracked_under<'a>(tree: &'a Tree, target: &str) -> Vec<&'a str> {
    if target == "." {
        return tree.keys().map(String::as_str).collect();
    }
    if let Some((path, _)) = tree.get_key_value(target) {
        return vec![path.as_str()];
    }
    let folder = format!("{target}/");
    tree.range(folder.clone()..)
        .take_while(|(path, _)| path.starts_with(&folder))
        .map(|(path, _)| path.as_str())
        .collect()
}

/// `relative` as read from `folder`; `Ok(None)` when it leaves the repository. A `..` that steps
/// back out of a symbolic link goes where the link points, not where the text says, so it is an
/// `Err`.
fn resolve_from(tree: &Tree, folder: &str, relative: &str) -> Result<Option<String>, ()> {
    let mut parts: Vec<&str> = folder
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if tree
                    .get(&parts.join("/"))
                    .is_some_and(|(mode, _)| mode == LINK_MODE)
                {
                    return Err(());
                }
                if parts.pop().is_none() {
                    return Ok(None);
                }
            }
            name => parts.push(name),
        }
    }
    Ok(Some(if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }))
}

/// The relative paths a line names: each run of path characters that holds `../`, and each
/// quoted text that does, which may hold a space.
fn relative_paths(line: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let words = line
        .split(|c: char| !(c.is_alphanumeric() || "._-/@+~".contains(c)))
        .chain(
            ['"', '\'', '`']
                .into_iter()
                .flat_map(|q| line.split(q).skip(1).step_by(2)),
        );
    for word in words.filter(|w| w.contains("../")) {
        // A leading `/` is what is left of `${dir}/../x`.
        let word = word.trim_start_matches('/');
        found.insert(word.to_string());
        let last = word.rsplit('/').next().unwrap_or("");
        if word.ends_with('.') && last != ".." && last != "." {
            found.insert(word.trim_end_matches('.').to_string());
        }
    }
    found
}

/// The folder of `path`, `.` at the root.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(folder, _)| folder)
}

/// The paths `file` names by a relative reference, with the line of each. `None` when `file`
/// cannot be read.
fn targets(
    s: &Structure,
    tree: &Tree,
    sources: &Sources,
    file: &str,
) -> Option<Vec<(u64, String)>> {
    let submodule = tree
        .get(file)
        .is_some_and(|(mode, _)| mode == SUBMODULE_MODE);
    if submodule || sources.absent.contains(file) {
        return None;
    }
    if tree.get(file).is_some_and(|(mode, _)| mode == LINK_MODE) {
        // A link that leaves the commit names bytes no fingerprint holds.
        let target = sources.links.get(file)?;
        if target.starts_with('/') {
            return None;
        }
        let target = resolve_from(tree, parent(file), target).ok()??;
        let target = through_links(tree, &target);
        return (!tracked_under(tree, &target).is_empty()).then(|| vec![(1, target)]);
    }
    let package = s
        .packages
        .iter()
        .map(|p| trimmed(&p.path))
        .filter(|folder| under(file, folder))
        .max_by_key(|folder| if *folder == "." { 0 } else { folder.len() });
    let mut found = Vec::new();
    for (number, text) in sources.lines.get(file).into_iter().flatten() {
        for relative in relative_paths(text) {
            for folder in std::iter::once(parent(file)).chain(package) {
                if let Some(target) = resolve_from(tree, folder, &relative).ok()? {
                    found.push((*number, through_links(tree, &target)));
                }
            }
        }
    }
    Some(found)
}

/// `target`, or the tracked link or submodule a folder of it is.
fn through_links(tree: &Tree, target: &str) -> String {
    if tree.contains_key(target) {
        return target.to_string();
    }
    let mut prefix = target;
    loop {
        if tree
            .get(prefix)
            .is_some_and(|(mode, _)| mode == LINK_MODE || mode == SUBMODULE_MODE)
        {
            return prefix.to_string();
        }
        match prefix.rsplit_once('/') {
            Some((up, _)) => prefix = up,
            None => return target.to_string(),
        }
    }
}

/// The tracked files a reference to no tracked path stands for: a module path written without
/// its extension, or with the extension a build writes.
fn stand_ins<'a>(tree: &'a Tree, target: &str) -> Vec<&'a str> {
    let named = |stem: &str| {
        let prefix = format!("{stem}.");
        tree.range(prefix.clone()..)
            .take_while(|(path, _)| path.starts_with(&prefix))
            .map(|(path, _)| path.as_str())
            .collect::<Vec<_>>()
    };
    let found = named(target);
    if !found.is_empty() {
        return found;
    }
    let name = target.rsplit('/').next().unwrap_or(target);
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => {
            named(&target[..target.len() - extension.len() - 1])
        }
        _ => Vec::new(),
    }
}

/// The inputs of one instance while its references are followed.
struct Following<'a, 'r> {
    s: &'r Structure,
    tree: &'a Tree,
    reads: &'r mut Reads,
    queue: Vec<&'a str>,
    seen: BTreeSet<&'a str>,
    references: BTreeSet<String>,
}

impl<'a> Following<'a, '_> {
    /// Takes the reference `from` makes to `target`.
    fn take(&mut self, from: &str, target: &str) {
        let mut files = tracked_under(self.tree, target);
        let standing = files.is_empty();
        if standing {
            files = stand_ins(self.tree, target);
        }
        files.retain(|p| !self.reads.holds(p));
        if files.is_empty() {
            return;
        }
        if standing {
            for file in files {
                self.references.insert(format!("{from} -> {file}"));
                self.reads.widen(self.s, file, &[file]);
            }
        } else {
            self.references.insert(format!("{from} -> {target}"));
            self.reads.widen(self.s, target, &files);
        }
        for path in self.tree.keys().map(String::as_str) {
            if self.reads.holds(path) && self.seen.insert(path) {
                self.queue.push(path);
            }
        }
    }
}

/// Widens `reads` by what its files and the `commands` of the check name outside them, until
/// nothing new appears. A command is read from each folder of `from`, where it may run. Returns
/// each such reference as `where -> target`, and the first place that could not be followed.
fn follow(
    s: &Structure,
    tree: &Tree,
    sources: &Sources,
    reads: &mut Reads,
    commands: &[&str],
    from: &[&str],
) -> (Vec<String>, Option<String>) {
    let queue: Vec<&str> = tree
        .keys()
        .map(String::as_str)
        .filter(|p| reads.holds(p))
        .collect();
    let mut following = Following {
        s,
        tree,
        reads,
        seen: queue.iter().copied().collect(),
        queue,
        references: BTreeSet::new(),
    };
    let mut unreadable = BTreeSet::new();
    for relative in commands.iter().flat_map(|c| relative_paths(c)) {
        for folder in from {
            match resolve_from(tree, folder, &relative) {
                Ok(Some(target)) => {
                    following.take("the check's command", &through_links(tree, &target))
                }
                Ok(None) => {}
                Err(()) => {
                    unreadable.insert("the check's command".to_string());
                }
            }
        }
    }
    while let Some(file) = following.queue.pop() {
        let Some(found) = targets(s, tree, sources, file) else {
            unreadable.insert(file.to_string());
            continue;
        };
        for (number, target) in found {
            following.take(&format!("{file}:{number}"), &target);
        }
    }
    (
        following.references.into_iter().collect(),
        unreadable.into_iter().next(),
    )
}

impl Reads {
    /// Adds the referenced `target` and, for each of its files `new`, the package that owns it
    /// with everything that package depends on. The root package owns nothing here.
    fn widen(&mut self, s: &Structure, target: &str, new: &[&str]) {
        self.named.push(target.to_string());
        let mut wanted: Vec<&Package> = new
            .iter()
            .filter_map(|path| {
                s.packages
                    .iter()
                    .filter(|p| p.path != "." && under(path, &p.path))
                    .max_by_key(|p| p.path.len())
            })
            .collect();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        while let Some(p) = wanted.pop() {
            if !seen.insert(p.id.as_str()) {
                continue;
            }
            if p.path != "." {
                self.folders.push(p.path.clone());
            }
            self.named.extend(p.also_reads.iter().cloned());
            wanted.extend(
                p.depends_on
                    .iter()
                    .filter_map(|d| s.packages.iter().find(|p| p.id == *d)),
            );
        }
    }
}
