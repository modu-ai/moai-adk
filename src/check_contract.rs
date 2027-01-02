//! The project check contract (SPEC-20261231-project-check-contract): what a project declares
//! about its structure and its checks, and the options every runner of those checks is given.
//! A profile with no `structure` key has no contract, and every caller then behaves as before
//! (REQ-16).

use crate::profile::{portable_id, Profile};
use crate::project_ci::{command_ok, DeclaredCheck};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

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
