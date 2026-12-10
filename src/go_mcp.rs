//! The v3 `moai mcp-server` entry in `.mcp.json` and `~/.claude.json`, and the byte-preserving
//! cut that removes it (SPEC-20261210-v3-mcp-entries, step 1).
//!
//! The Go generation left `mcpServers.moai = {"command":"moai","args":["mcp-server"]}` in a
//! project's `.mcp.json` and, when the user picked the user scope, in `~/.claude.json`. The
//! v4 binary has no `mcp-server` command, so that entry can only fail to start.
//!
//! Steps 1 and 2 hold the part that reads and writes nothing:
//!
//! - [`is_v3_shape`] recognises exactly the value the Go tool wrote;
//! - `cut_member` removes one member of a nested object by its byte range, so every other byte
//!   of the file (indentation, line endings, the other servers) stays as it was; the repository
//!   has no such cut, and re-encoding the file (as `go_settings_clean` does) would rewrite them;
//! - `proven` accepts a cut only when the result, parsed again, is the original value minus that
//!   one member and no object repeats a key;
//! - [`plan`] reads one target file and answers what a retire would do (`retire`, `none` or
//!   `held`) without writing anything.
//!
//! A file the scanner does not fully understand (a comment, a BOM, trailing bytes, an unclosed
//! object, nesting beyond [`MAX_DEPTH`]) is refused with `None`, never guessed at.

use crate::Result;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The server name the v3 tool registered under `mcpServers`.
pub const ENTRY: &str = "moai";

/// The deepest nesting (objects and arrays together, the top-level object being level 1) the
/// scanner accepts.
const MAX_DEPTH: usize = 128;

/// One member of a JSON object: its decoded key and the byte range of `"key": value`.
struct Member {
    key: String,
    /// Index of the opening quote of the key.
    start: usize,
    /// Index just past the value, without any whitespace after it.
    end: usize,
}

/// The index of the first byte at or after `i` that is not JSON whitespace.
fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while matches!(b.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        i += 1;
    }
    i
}

/// Scans the string whose opening quote is at `i`. Returns the index just past the closing
/// quote and the decoded text. `serde_json` decodes it, so escapes, control characters and
/// invalid UTF-8 are judged by the same rules as the parse that proves the cut.
fn scan_string(b: &[u8], i: usize) -> Option<(usize, String)> {
    if b.get(i) != Some(&b'"') {
        return None;
    }
    let mut j = i + 1;
    loop {
        match b.get(j)? {
            b'"' => break,
            // An escape takes the next byte whatever it is, so `\"` and `\\` never end the string.
            b'\\' => j += 2,
            _ => j += 1,
        }
    }
    let end = j + 1;
    let text = serde_json::from_slice::<String>(&b[i..end]).ok()?;
    Some((end, text))
}

/// Skips the value that starts at `i`; `depth` is the nesting level a container here would have.
/// Returns the index just past it.
fn skip_value(b: &[u8], i: usize, depth: usize) -> Option<usize> {
    match b.get(i)? {
        b'"' => scan_string(b, i).map(|(end, _)| end),
        b'{' => scan_object(b, i, depth).map(|(_, close)| close + 1),
        b'[' => skip_array(b, i, depth),
        b't' => b[i..].starts_with(b"true").then_some(i + 4),
        b'f' => b[i..].starts_with(b"false").then_some(i + 5),
        b'n' => b[i..].starts_with(b"null").then_some(i + 4),
        b'-' | b'0'..=b'9' => {
            let mut j = i;
            while matches!(
                b.get(j),
                Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
            ) {
                j += 1;
            }
            serde_json::from_slice::<serde_json::Number>(&b[i..j])
                .is_ok()
                .then_some(j)
        }
        _ => None,
    }
}

/// Skips the array that opens at `open`; `depth` is its nesting level.
fn skip_array(b: &[u8], open: usize, depth: usize) -> Option<usize> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut i = skip_ws(b, open + 1);
    if b.get(i) == Some(&b']') {
        return Some(i + 1);
    }
    loop {
        i = skip_value(b, skip_ws(b, i), depth + 1)?;
        i = skip_ws(b, i);
        match b.get(i)? {
            b',' => i += 1,
            b']' => return Some(i + 1),
            _ => return None,
        }
    }
}

/// Scans the object that opens at `open`; `depth` is its nesting level (the top-level object is
/// 1). Returns its members in file order and the index of its closing brace.
fn scan_object(b: &[u8], open: usize, depth: usize) -> Option<(Vec<Member>, usize)> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut members = Vec::new();
    let mut i = skip_ws(b, open + 1);
    if b.get(i) == Some(&b'}') {
        return Some((members, i));
    }
    loop {
        i = skip_ws(b, i);
        let start = i;
        let (key_end, key) = scan_string(b, start)?;
        i = skip_ws(b, key_end);
        if b.get(i) != Some(&b':') {
            return None;
        }
        i = skip_ws(b, i + 1);
        let end = skip_value(b, i, depth + 1)?;
        members.push(Member { key, start, end });
        i = skip_ws(b, end);
        match b.get(i)? {
            b',' => i += 1,
            b'}' => return Some((members, i)),
            _ => return None,
        }
    }
}

/// The members of the one object that `b` holds: the index of its `{`, the members in order and
/// the index of its `}`. Anything else (a BOM or comment before it, trailing bytes after it, an
/// unclosed object, nesting beyond [`MAX_DEPTH`]) is `None`.
fn top_level_members(b: &[u8]) -> Option<(usize, Vec<Member>, usize)> {
    let open = skip_ws(b, 0);
    if b.get(open) != Some(&b'{') {
        return None;
    }
    let (members, close) = scan_object(b, open, 1)?;
    if skip_ws(b, close + 1) != b.len() {
        return None;
    }
    Some((open, members, close))
}

/// The index where the value of `m` starts (past the key, the colon and the blanks).
fn value_start(b: &[u8], m: &Member) -> Option<usize> {
    let (key_end, _) = scan_string(b, m.start)?;
    let colon = skip_ws(b, key_end);
    if b.get(colon) != Some(&b':') {
        return None;
    }
    Some(skip_ws(b, colon + 1))
}

/// `b` without the member that `path` names, every other byte unchanged. `path` walks nested
/// objects from the top-level one; its last key is the member that goes.
///
/// - a member with a successor loses `[its key, the next key)`: itself, its comma and the blanks
///   up to the next key, so the next member keeps its own indentation;
/// - the last member of several loses `[end of the previous member, its own end)`: the comma
///   before it and the blanks through it, so the closing brace keeps its own indentation;
/// - the only member loses everything between the braces, leaving `{}`.
///
/// `None` when the file is not fully understood (see [`top_level_members`]), when the path is
/// empty or missing, when an object on the path is not an object, or when any key on the path is
/// repeated in its object.
pub(crate) fn cut_member(b: &[u8], path: &[&str]) -> Option<Vec<u8>> {
    let (mut open, mut members, mut close) = top_level_members(b)?;
    for (n, key) in path.iter().enumerate() {
        let hits: Vec<usize> = (0..members.len())
            .filter(|&i| members[i].key == *key)
            .collect();
        let [idx] = hits[..] else {
            return None;
        };
        if n + 1 == path.len() {
            let (from, to) = if members.len() == 1 {
                (open + 1, close)
            } else if idx + 1 < members.len() {
                (members[idx].start, members[idx + 1].start)
            } else {
                (members[idx - 1].end, members[idx].end)
            };
            let mut out = Vec::with_capacity(b.len() - (to - from));
            out.extend_from_slice(&b[..from]);
            out.extend_from_slice(&b[to..]);
            return Some(out);
        }
        let start = value_start(b, &members[idx])?;
        if b.get(start) != Some(&b'{') {
            return None;
        }
        let (inner, inner_close) = scan_object(b, start, n + 2)?;
        open = start;
        members = inner;
        close = inner_close;
    }
    None
}

/// Whether `v` is exactly the value the v3 tool wrote for its server: an object with the keys
/// `command` (`"moai"`) and `args` (`["mcp-server"]`) and no other key, in either key order.
pub fn is_v3_shape(v: &Value) -> bool {
    v.as_object().is_some_and(|o| {
        o.len() == 2
            && o.get("command").and_then(Value::as_str) == Some("moai")
            && o.get("args")
                .and_then(Value::as_array)
                .is_some_and(|a| a.len() == 1 && a[0].as_str() == Some("mcp-server"))
    })
}

/// Whether `after` is `before` with the one member `mcpServers.moai` removed: both parse as
/// objects, neither repeats a key at any level, and `after`'s value equals `before`'s value
/// minus that member. A `before` that has no such member proves nothing and is refused.
/// Object equality ignores member order, so the proof does too; the byte layout is the cut's
/// own contract, tested literally.
pub(crate) fn proven(before: &[u8], after: &[u8]) -> bool {
    if crate::go_settings_clean::repeats_a_key(before)
        || crate::go_settings_clean::repeats_a_key(after)
    {
        return false;
    }
    let (Ok(mut expected), Ok(got)) = (
        serde_json::from_slice::<Value>(before),
        serde_json::from_slice::<Value>(after),
    ) else {
        return false;
    };
    if !expected.is_object() || !got.is_object() {
        return false;
    }
    let removed = expected
        .get_mut("mcpServers")
        .and_then(Value::as_object_mut)
        .and_then(|servers| servers.shift_remove(ENTRY));
    removed.is_some() && expected == got
}

/// The largest file the plan reads; a bigger one is held, never read in part.
pub const FILE_LIMIT: u64 = 16 * 1024 * 1024;

/// Which file a plan is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Target {
    /// `<project>/.mcp.json`
    Project,
    /// `<home>/.claude.json`
    User,
}

impl Target {
    /// The word the plan, the receipt and the command line use.
    pub fn name(self) -> &'static str {
        match self {
            Target::Project => "project",
            Target::User => "user",
        }
    }

    /// The file name under the project folder (`Project`) or the home folder (`User`).
    pub fn file(self) -> &'static str {
        match self {
            Target::Project => ".mcp.json",
            Target::User => ".claude.json",
        }
    }
}

/// What reading the target file found.
enum Read {
    Missing,
    /// The file is not read; the text says why, as the plan's `reason`.
    Refused(&'static str),
    Bytes(Vec<u8>),
}

/// Reads `path` whole, never through a link and never past [`FILE_LIMIT`].
fn read_target(path: &Path) -> Read {
    use std::io::Read as _;
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Read::Missing,
        Err(_) => return Read::Refused("cannot be read"),
    };
    if meta.file_type().is_symlink() {
        return Read::Refused("is a link");
    }
    if !meta.is_file() {
        return Read::Refused("is not a regular file");
    }
    if meta.len() > FILE_LIMIT {
        return Read::Refused("is larger than 16 MiB");
    }
    // The read is bounded as well, so a file that grew after the check above is held, not read.
    let mut bytes = Vec::new();
    let read =
        std::fs::File::open(path).and_then(|f| f.take(FILE_LIMIT + 1).read_to_end(&mut bytes));
    match read {
        Ok(_) if bytes.len() as u64 > FILE_LIMIT => Read::Refused("is larger than 16 MiB"),
        Ok(_) => Read::Bytes(bytes),
        Err(_) => Read::Refused("cannot be read"),
    }
}

/// What a plan found and, for a retire, the bytes the apply would write.
pub(crate) struct Planned {
    pub(crate) json: Value,
    pub(crate) path: PathBuf,
    pub(crate) before: Option<Vec<u8>>,
    pub(crate) after: Option<Vec<u8>>,
}

/// What the file's bytes say.
struct Verdict {
    action: &'static str,
    reason: &'static str,
    /// A `moai` entry that is not the v3 value is there.
    other_moai: bool,
    /// The cut that the proof accepted; only for a retire.
    after: Option<Vec<u8>>,
}

impl Verdict {
    fn new(action: &'static str, reason: &'static str) -> Verdict {
        Verdict {
            action,
            reason,
            other_moai: false,
            after: None,
        }
    }
}

/// Test seam: `MOAI_TEST_FAULT=go_mcp_bad_cut` makes the planned cut drop one byte too many, so
/// that the proof refuses it. Debug builds only.
fn fault_bad_cut() -> bool {
    #[cfg(debug_assertions)]
    if std::env::var("MOAI_TEST_FAULT").as_deref() == Ok("go_mcp_bad_cut") {
        return true;
    }
    false
}

/// Judges the bytes of a target file that was read.
fn judge(bytes: &[u8], bad_cut: bool) -> Verdict {
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(bytes) else {
        return Verdict::new("held", "is not a JSON object");
    };
    if crate::go_settings_clean::repeats_a_key(bytes) {
        return Verdict::new("held", "repeats a key");
    }
    let Some(entry) = top
        .get("mcpServers")
        .and_then(Value::as_object)
        .and_then(|servers| servers.get(ENTRY))
    else {
        return Verdict::new("none", "no moai entry");
    };
    if !is_v3_shape(entry) {
        return Verdict {
            other_moai: true,
            ..Verdict::new("none", "the moai entry is not the v3 value")
        };
    }
    let unproven = Verdict::new("held", "the cut could not be proven");
    let Some(mut after) = cut_member(bytes, &["mcpServers", ENTRY]) else {
        return unproven;
    };
    if bad_cut {
        // Drop the last closing brace: the result no longer parses.
        if let Some(at) = after.iter().rposition(|&c| c == b'}') {
            after.remove(at);
        }
    }
    if !proven(bytes, &after) {
        return unproven;
    }
    Verdict {
        after: Some(after),
        ..Verdict::new("retire", "the moai entry is the v3 value")
    }
}

/// The plan for the file `base.join(target.file())`. `base` is the canonical project folder
/// (`Project`) or the home folder (`User`). `bad_cut` is the test seam (see [`fault_bad_cut`]).
fn plan_inner_with(target: Target, base: &Path, bad_cut: bool) -> Result<Planned> {
    let path = base.join(target.file());
    let (verdict, before) = match read_target(&path) {
        Read::Missing => {
            let reason = match target {
                Target::Project => "no .mcp.json",
                Target::User => "no .claude.json",
            };
            (Verdict::new("none", reason), None)
        }
        Read::Refused(why) => (Verdict::new("held", why), None),
        Read::Bytes(bytes) => (judge(&bytes, bad_cut), Some(bytes)),
    };
    let file_sha256 = before.as_deref().map(crate::digest);
    let result_sha256 = verdict.after.as_deref().map(crate::digest);
    let bound = json!({
        "target": target.name(),
        "file_sha256": file_sha256,
        "action": verdict.action,
        "result_sha256": result_sha256,
    });
    let plan_digest = crate::digest(&serde_json::to_vec(&bound).map_err(|_| "encode failed")?);
    // The file and the name only, never the entry's value.
    let others: Vec<Value> = if verdict.other_moai {
        vec![json!({"file": target.file(), "name": ENTRY})]
    } else {
        Vec::new()
    };
    let next_actions: Vec<String> = match (verdict.action, target) {
        ("retire", Target::Project) => vec![String::from(
            "run `moai go-mcp-apply --target project --plan-digest <plan_digest> \
             --permission-reference <ref> <project>` after the user confirmed",
        )],
        ("retire", Target::User) => vec![String::from(
            "run `moai go-mcp-apply --target user --plan-digest <plan_digest> \
             --permission-reference <ref>` after the user confirmed",
        )],
        _ => Vec::new(),
    };
    let mut json = json!({
        "target": target.name(),
        "path": path.display().to_string(),
        "action": verdict.action,
        "reason": verdict.reason,
        "others": others,
        "file_sha256": file_sha256,
        "result_sha256": result_sha256,
        "plan_digest": plan_digest,
        "writes": false,
    });
    if target == Target::User {
        json["notice"] = json!(
            "close open Claude Code sessions before applying: a running session rewrites this \
             file and can bring the entry back"
        );
    }
    json["next_actions"] = json!(next_actions);
    Ok(Planned {
        json,
        path,
        before,
        after: verdict.after,
    })
}

fn plan_inner(target: Target, base: &Path) -> Result<Planned> {
    plan_inner_with(target, base, fault_bad_cut())
}

/// What retiring the v3 `moai` entry from the target file would do. Reads only.
///
/// `action` is `retire` (the entry is exactly the v3 value and the cut is proven), `none` (no
/// file, no `moai` entry, or an entry that is the user's own) or `held` (the file cannot be
/// edited safely; `reason` says why). `Project` reads `<project>/.mcp.json`; `User` reads
/// `<home>/.claude.json` and needs `home`. The project folder is not required to differ from
/// the home folder, unlike `hooks::project_root`.
pub fn plan(target: Target, project: &Path, home: Option<&Path>) -> Result<Value> {
    let base = base_of(target, project, home)?;
    plan_inner(target, &base).map(|p| p.json)
}

/// The `go_mcp` part of the `moai update` preview (SPEC-20261210-v3-mcp-entries REQ-9, D-3): what
/// `<home>/.claude.json` holds of the v3 `moai` entry and, for a `retire` only, the printed
/// command that retires it. Reads only, never reads the project and never fails the preview.
///
/// The part is shown only when the file is a regular file that parses as JSON and holds a
/// `mcpServers.moai` member of any shape (as the project's `go-mcp` step is): `None` for a missing
/// file, a link, a file that is not JSON and a file without the member, so most previews keep the
/// shape they had. A plan that cannot be made at all (the home folder is unavailable) becomes a
/// `held` part with the reason. The part is no input of the update plan or its digest.
pub fn update_part(home: &Path) -> Option<Value> {
    let file = Target::User.file();
    let planned = match base_of(Target::User, Path::new("."), Some(home))
        .and_then(|base| plan_inner(Target::User, &base))
    {
        Ok(planned) => planned,
        Err(reason) => {
            return Some(json!({
                "file": file,
                "action": "held",
                "reason": reason,
                "others": [],
                "plan_digest": Value::Null,
                "writes": false,
            }));
        }
    };
    let holds_a_moai_member = planned
        .before
        .as_deref()
        .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
        .is_some_and(|v| v["mcpServers"].get(ENTRY).is_some());
    if !holds_a_moai_member {
        return None;
    }
    let plan = &planned.json;
    let mut part = json!({
        "file": file,
        "action": plan["action"],
        "reason": plan["reason"],
        "others": plan["others"],
        "plan_digest": plan["plan_digest"],
        "writes": false,
        "notice": plan["notice"],
    });
    if let (Some("retire"), Some(digest)) = (plan["action"].as_str(), plan["plan_digest"].as_str())
    {
        part["command"] = json!(format!(
            "moai go-mcp-apply --target user --plan-digest {digest} \
             --permission-reference <permission-reference>"
        ));
    }
    Some(part)
}

/// The canonical folder the target file lies in: the project folder (`Project`) or the home
/// folder (`User`). A folder that is missing or not a folder is refused.
fn base_of(target: Target, project: &Path, home: Option<&Path>) -> Result<PathBuf> {
    Ok(match target {
        Target::Project => project
            .canonicalize()
            .ok()
            .filter(|p| p.is_dir())
            .ok_or("project directory unavailable")?,
        Target::User => {
            let home = home.ok_or("HOME is not set; pass --home")?;
            home.canonicalize()
                .ok()
                .filter(|p| p.is_dir())
                .ok_or("home directory unavailable")?
        }
    })
}

// ---- apply and revert (step 3) ----

/// The record of one retire. It holds digests and the caller's permission reference, never a
/// byte of the file (the original bytes are the backup next to it).
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    schema_version: u32,
    id: String,
    /// `project` or `user`.
    target: String,
    plan_digest: String,
    permission_reference: String,
    /// `pending`, `applied`, `rolled_back` or `reverted`.
    status: String,
    before_sha256: String,
    after_sha256: Option<String>,
}

/// The backup and the receipt may hold or point at a token: owner-only.
const PRIVATE_FILE: u32 = 0o600;

const PERMISSION_NEEDED: &str = "permission reference required; nothing was written";

/// Where one receipt lies: its folder, the receipt file and the backup of the original bytes.
struct Place {
    id: String,
    dir: PathBuf,
    receipt: PathBuf,
    backup: PathBuf,
}

/// The folder that holds every receipt of `target`: the backup area of the project's state
/// folder, or the receipt area of the home state folder (SPEC D-5).
fn receipts_parent(target: Target, base: &Path) -> PathBuf {
    match target {
        Target::Project => crate::state_root::path(base, "backups"),
        Target::User => crate::home_root::path(base).join("receipts"),
    }
}

/// The place of receipt `id`. A project receipt is named by its UTC stamp, as the backups of
/// `go-residue` are; a user receipt by `go-mcp-<nanos>-<n>`.
fn place_of(target: Target, base: &Path, id: &str) -> Place {
    let dir = receipts_parent(target, base).join(id);
    let (receipt, backup) = match target {
        Target::Project => (
            dir.join("go-mcp-receipt.json"),
            dir.join("go-mcp").join(".mcp.json"),
        ),
        Target::User => (
            dir.join("receipt.json"),
            dir.join("before").join("claude.json"),
        ),
    };
    Place {
        id: id.to_string(),
        dir,
        receipt,
        backup,
    }
}

/// Whether `id` has the shape of a receipt id of `target`; nothing else is joined to a path.
fn id_ok(target: Target, id: &str) -> bool {
    match target {
        Target::Project => crate::state_root::utc_stamp(id),
        Target::User => {
            id.starts_with("go-mcp-")
                && id.len() <= 64
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        }
    }
}

/// Creates `path`, failing when it exists, with mode 0700 on unix.
fn create_new_private_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700);
        builder.create(path)
    }
    #[cfg(not(unix))]
    {
        std::fs::DirBuilder::new().create(path)
    }
}

/// Makes the receipt folder of a new apply: every folder on the way is a real folder (a link is
/// refused) and a new one is private; the last folder is new. Called only after the plan passed,
/// so a `none`, `held` or stale answer creates nothing.
fn new_place(target: Target, base: &Path) -> Result<Place> {
    let parent = receipts_parent(target, base);
    let rel = parent
        .strip_prefix(base)
        .ok()
        .and_then(Path::to_str)
        .ok_or("receipt folder unavailable; nothing was written")?;
    crate::go_state::make_private_dirs(base, rel)
        .map_err(|e| format!("receipt folder unavailable ({e}); nothing was written"))?;
    crate::claude::refuse_symlink_dir(&parent)?;
    match target {
        Target::Project => {
            // The first stamp, from now on, whose folder is new: two applies in one second keep
            // two receipts.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            for i in 0..120 {
                let stamp = crate::baseline::utc_from_epoch(now + i).replace(['-', ':'], "");
                let place = place_of(target, base, &stamp);
                if create_new_private_dir(&place.dir).is_ok() {
                    return Ok(place);
                }
            }
            Err("no free receipt stamp in the next two minutes; nothing was written".into())
        }
        Target::User => {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            for n in 0..16 {
                let place = place_of(target, base, &format!("go-mcp-{nanos}-{n}"));
                if create_new_private_dir(&place.dir).is_ok() {
                    return Ok(place);
                }
            }
            Err("receipt id unavailable; nothing was written".into())
        }
    }
}

/// Writes the receipt: created owner-only the first time, replaced afterwards.
fn save(place: &Place, receipt: &Receipt) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(receipt).map_err(|_| "encode failed")?;
    bytes.push(b'\n');
    match read_target(&place.receipt) {
        Read::Missing => {
            crate::apply::publish_exclusive_mode(&place.receipt, &bytes, Some(PRIVATE_FILE))
        }
        Read::Bytes(old) => crate::apply::publish_replace_limited(
            &place.receipt,
            Some(&old),
            &bytes,
            crate::apply::RECEIPT_LIMIT,
        ),
        Read::Refused(why) => Err(format!("the receipt {why}")),
    }
}

/// Marks a receipt whose apply wrote nothing to the target `rolled_back` (best effort: the
/// reason is the answer either way) and returns the reason.
fn rolled_back(place: &Place, receipt: &mut Receipt, reason: String) -> String {
    receipt.status = "rolled_back".into();
    match save(place, receipt) {
        Ok(()) => reason,
        Err(e) => format!("{reason}; the receipt could not be marked rolled_back ({e})"),
    }
}

/// Retires the v3 `moai` entry from the target file after the user confirmed the plan whose
/// digest is `plan_digest`. The plan is made again first: a stale digest, a `held` plan or a
/// missing permission reference writes nothing, and a `none` plan answers `unchanged`. Before
/// the file is replaced the original bytes are saved as a backup next to a `pending` receipt
/// and both are read back; the file is read once more right before the replace, and a link or
/// other bytes than the plan's stop the apply with the file as it is. The receipt ends
/// `applied`, or `rolled_back` when the file was not written.
pub fn apply(
    target: Target,
    project: &Path,
    home: Option<&Path>,
    plan_digest: &str,
    permission: &str,
) -> Result<Value> {
    #[cfg(debug_assertions)]
    if std::env::var("MOAI_TEST_FAULT").as_deref() == Ok("go_mcp_edit_after_plan") {
        return apply_inner(
            target,
            project,
            home,
            plan_digest,
            permission,
            Some(&append_one_byte),
        );
    }
    apply_inner(target, project, home, plan_digest, permission, None)
}

/// Test seam: `MOAI_TEST_FAULT=go_mcp_edit_after_plan` appends one byte to the target after the
/// fresh plan, as a running Claude Code rewriting its file would. Debug builds only.
#[cfg(debug_assertions)]
fn append_one_byte(path: &Path) {
    use std::io::Write as _;
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(path) {
        let _ = file.write_all(b"\n");
    }
}

/// [`apply`] with the test seam `tamper`, run after the fresh plan and the saved backup and
/// before the last re-check of the target.
fn apply_inner(
    target: Target,
    project: &Path,
    home: Option<&Path>,
    plan_digest: &str,
    permission: &str,
    tamper: Option<&dyn Fn(&Path)>,
) -> Result<Value> {
    if !crate::contract::permission_reference_ok(permission) {
        return Err(PERMISSION_NEEDED.into());
    }
    let base = base_of(target, project, home)?;
    if target == Target::User {
        crate::home_write::check(&base)?;
    }
    let planned = plan_inner(target, &base)?;
    if planned.json["plan_digest"].as_str() != Some(plan_digest) {
        return Err("stale or altered plan; re-preview required".into());
    }
    match planned.json["action"].as_str() {
        Some("retire") => {}
        Some("none") => return Ok(json!({"state": "unchanged", "writes": []})),
        _ => {
            return Err(format!(
                "the plan is held: {}; nothing was written",
                planned.json["reason"].as_str().unwrap_or("not shown")
            ))
        }
    }
    let (Some(before), Some(after)) = (planned.before.as_deref(), planned.after.as_deref()) else {
        return Err("the plan has no file bytes; nothing was written".into());
    };
    let path = planned.path.as_path();
    let file = target.file();

    // The backup and the pending receipt, read back before the target is touched.
    let place = new_place(target, &base)?;
    let keep = place.backup.parent().ok_or("receipt folder unavailable")?;
    create_new_private_dir(keep).map_err(|_| "receipt folder unavailable; nothing was written")?;
    if target == Target::Project {
        // The backup may hold a token: the folder keeps itself out of git.
        crate::apply::publish_exclusive_mode(
            &place.dir.join(".gitignore"),
            b"*\n",
            Some(PRIVATE_FILE),
        )
        .map_err(|_| "receipt .gitignore refused; nothing was written")?;
    }
    crate::apply::publish_exclusive_mode(&place.backup, before, Some(PRIVATE_FILE))
        .map_err(|e| format!("the backup could not be saved ({e}); nothing was written"))?;
    let mut receipt = Receipt {
        schema_version: 1,
        id: place.id.clone(),
        target: target.name().to_string(),
        plan_digest: plan_digest.to_string(),
        permission_reference: permission.to_string(),
        status: "pending".into(),
        before_sha256: crate::digest(before),
        after_sha256: None,
    };
    save(&place, &receipt)
        .map_err(|e| format!("the receipt could not be saved ({e}); nothing was written"))?;
    let backup_ok = matches!(read_target(&place.backup), Read::Bytes(b) if b == before);
    let receipt_ok = std::fs::read(&place.receipt)
        .ok()
        .and_then(|b| serde_json::from_slice::<Receipt>(&b).ok())
        .is_some_and(|r| r.id == receipt.id && r.status == "pending");
    if !(backup_ok && receipt_ok) {
        let why = "the backup or the receipt does not read back; nothing was written";
        return Err(rolled_back(&place, &mut receipt, why.into()));
    }

    if let Some(tamper) = tamper {
        tamper(path);
    }

    // The last look, right before the replace: a link or other bytes stop the apply.
    match read_target(path) {
        Read::Bytes(now) if now == before => {}
        Read::Bytes(_) | Read::Missing => {
            let why = format!("{file} changed since the plan; nothing was written");
            return Err(rolled_back(&place, &mut receipt, why));
        }
        Read::Refused(why) => {
            let why = format!("{file} {why}; nothing was written");
            return Err(rolled_back(&place, &mut receipt, why));
        }
    }
    if let Err(e) = crate::apply::publish_replace_limited(path, Some(before), after, FILE_LIMIT) {
        // A failed replace leaves the file as it was. If our bytes are there after all they go;
        // other bytes are someone else's change and stay.
        let note = match read_target(path) {
            Read::Bytes(now) if now == before => "everything was put back".to_string(),
            Read::Bytes(now) if now == after => {
                match crate::apply::publish_replace_limited(path, Some(after), before, FILE_LIMIT) {
                    Ok(()) => "everything was put back".to_string(),
                    Err(e2) => {
                        return Err(format!(
                            "{file} was not written cleanly ({e}) and could not be put back \
                             ({e2}); the receipt stays pending; compare {file} with the backup \
                             in the receipt folder by hand"
                        ))
                    }
                }
            }
            _ => "the file changed meanwhile and was left as it is".to_string(),
        };
        let why = format!("{file} was not written ({e}); {note}");
        return Err(rolled_back(&place, &mut receipt, why));
    }

    // Both files read back before the receipt says `applied`.
    let landed = matches!(read_target(path), Read::Bytes(b) if b == after);
    let kept = matches!(read_target(&place.backup), Read::Bytes(b) if b == before);
    if !(landed && kept) {
        return Err(format!(
            "{file} was written but it or the backup does not read back; the receipt stays \
             pending; compare {file} with the backup in the receipt folder by hand"
        ));
    }
    receipt.after_sha256 = Some(crate::digest(after));
    receipt.status = "applied".into();
    save(&place, &receipt).map_err(|e| {
        format!(
            "{file} was written but the receipt could not be marked applied ({e}); the receipt \
             stays pending; to undo, put the backup in the receipt folder back by hand"
        )
    })?;
    let undo = match target {
        Target::Project => format!(
            "to undo: moai go-mcp-revert --target project --receipt {} \
             --permission-reference <ref> <project>",
            place.id
        ),
        Target::User => format!(
            "to undo: moai go-mcp-revert --target user --receipt {} --permission-reference <ref>",
            place.id
        ),
    };
    Ok(json!({
        "state": "applied",
        "target": target.name(),
        "removed": [ENTRY],
        "receipt": place.id,
        "host_loaded": "not_run",
        "next_actions": [undo],
    }))
}

/// Puts the original bytes of an applied retire back while the target file still holds the bytes
/// the apply wrote. A receipt that is pending, `rolled_back`, `reverted` or unknown, another
/// target's receipt, a changed file or a backup that does not match writes nothing.
pub fn revert(
    target: Target,
    project: &Path,
    home: Option<&Path>,
    receipt: &str,
    permission: &str,
) -> Result<Value> {
    if !crate::contract::permission_reference_ok(permission) {
        return Err(PERMISSION_NEEDED.into());
    }
    let base = base_of(target, project, home)?;
    if target == Target::User {
        crate::home_write::check(&base)?;
    }
    if !id_ok(target, receipt) {
        return Err("unknown receipt id".into());
    }
    let place = place_of(target, &base, receipt);
    let parent = receipts_parent(target, &base);
    let state = parent.parent().unwrap_or(&base).to_path_buf();
    for folder in [&state, &parent, &place.dir] {
        crate::claude::refuse_symlink_dir(folder)?;
    }
    let bytes = match read_target(&place.receipt) {
        Read::Bytes(b) => b,
        Read::Missing => return Err("receipt not found".into()),
        Read::Refused(_) => return Err("receipt is unreadable".into()),
    };
    let mut r: Receipt = serde_json::from_slice(&bytes).map_err(|_| "receipt is unreadable")?;
    if r.id != receipt {
        return Err("receipt is unreadable".into());
    }
    let file = target.file();
    if r.target != target.name() {
        return Err(format!(
            "the receipt belongs to the {} target; nothing was written",
            r.target
        ));
    }
    if r.status == "pending" {
        return Err(format!(
            "the receipt is pending: an apply was interrupted; compare {file} with the backup \
             in the receipt folder by hand; nothing was written"
        ));
    }
    if r.status != "applied" {
        return Err(format!("the receipt is {}; nothing to revert", r.status));
    }
    let after_sha = r.after_sha256.clone().ok_or("receipt is unreadable")?;
    let path = base.join(file);
    let now = match read_target(&path) {
        Read::Bytes(b) if crate::digest(&b) == after_sha => b,
        Read::Bytes(_) => {
            return Err(format!(
                "{file} changed since the apply; nothing was written"
            ))
        }
        Read::Missing => {
            return Err(format!(
                "{file} changed since the apply (it is gone); nothing was written"
            ))
        }
        Read::Refused(why) => return Err(format!("{file} {why}; nothing was written")),
    };
    let old = match read_target(&place.backup) {
        Read::Bytes(b) if crate::digest(&b) == r.before_sha256 => b,
        _ => return Err("the backup does not match the receipt; nothing was written".into()),
    };
    crate::apply::publish_replace_limited(&path, Some(&now), &old, FILE_LIMIT)
        .map_err(|e| format!("{file} was not written ({e}); nothing was changed"))?;
    if !matches!(read_target(&path), Read::Bytes(b) if b == old) {
        return Err(format!(
            "{file} was written but does not read back; the receipt stays applied"
        ));
    }
    r.status = "reverted".into();
    save(&place, &r).map_err(|e| {
        format!("{file} was put back but the receipt could not be marked reverted ({e})")
    })?;
    Ok(json!({"state": "reverted", "receipt": receipt, "target": target.name()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The value the v3 tool wrote, as one line.
    const V3: &str = r#"{"command":"moai","args":["mcp-server"]}"#;

    /// The v3 template's `.mcp.json`, copied byte for byte (`moai` first, `context7` second).
    const TEMPLATE: &str = r#"{
  "$schema": "https://raw.githubusercontent.com/anthropics/claude-code/main/.mcp.schema.json",
  "mcpServers": {
    "moai": {
      "command": "moai",
      "args": ["mcp-server"]
    },
    "context7": {
      "command": "npx",
      "args": ["-y", "@upstash/context7-mcp@latest"]
    }
  },
  "staggeredStartup": {
    "enabled": true,
    "delayMs": 500,
    "connectionTimeout": 15000
  }
}
"#;

    /// The same file after the cut, typed out by hand: the `moai` member, its comma and the
    /// whitespace up to `context7` are gone and nothing else moved.
    const TEMPLATE_AFTER: &str = r#"{
  "$schema": "https://raw.githubusercontent.com/anthropics/claude-code/main/.mcp.schema.json",
  "mcpServers": {
    "context7": {
      "command": "npx",
      "args": ["-y", "@upstash/context7-mcp@latest"]
    }
  },
  "staggeredStartup": {
    "enabled": true,
    "delayMs": 500,
    "connectionTimeout": 15000
  }
}
"#;

    fn cut_str(src: &str) -> Option<String> {
        cut_member(src.as_bytes(), &["mcpServers", ENTRY])
            .map(|v| String::from_utf8(v).expect("a cut of UTF-8 text stays UTF-8"))
    }

    /// The cut equals `expected` byte for byte and the proof accepts it.
    fn assert_cut(src: &str, expected: &str) {
        assert_eq!(cut_str(src).as_deref(), Some(expected), "cut of {src:?}");
        assert!(
            proven(src.as_bytes(), expected.as_bytes()),
            "proof of {src:?}"
        );
    }

    #[test]
    fn cut_first_member_keeps_every_other_byte() {
        assert_cut(TEMPLATE, TEMPLATE_AFTER);
    }

    #[test]
    fn cut_middle_member() {
        let src = "{\n  \"mcpServers\": {\n    \"a\": {\"command\": \"x\"},\n    \"moai\": {\"command\": \"moai\", \"args\": [\"mcp-server\"]},\n    \"z\": [1, 2]\n  }\n}\n";
        let expected =
            "{\n  \"mcpServers\": {\n    \"a\": {\"command\": \"x\"},\n    \"z\": [1, 2]\n  }\n}\n";
        assert_cut(src, expected);
    }

    #[test]
    fn cut_last_member_takes_the_comma_before_it() {
        let src = "{\n  \"mcpServers\": {\n    \"context7\": {\"command\": \"npx\"},\n    \"moai\": {\"command\": \"moai\", \"args\": [\"mcp-server\"]}\n  },\n  \"x\": 1\n}\n";
        // The comma and the line break before `moai` go with it; the closing brace keeps its
        // own indentation.
        let expected =
            "{\n  \"mcpServers\": {\n    \"context7\": {\"command\": \"npx\"}\n  },\n  \"x\": 1\n}\n";
        assert_cut(src, expected);
    }

    #[test]
    fn cut_only_member_leaves_empty_braces() {
        let src = "{\n  \"mcpServers\": {\n    \"moai\": {\"command\": \"moai\", \"args\": [\"mcp-server\"]}\n  },\n  \"x\": 1\n}\n";
        // Nothing is left inside the braces, not even the whitespace that surrounded the
        // member: `{}` is the one result that is valid and carries no stray blank line.
        let expected = "{\n  \"mcpServers\": {},\n  \"x\": 1\n}\n";
        assert_cut(src, expected);
        // The same on one line.
        assert_cut(
            &format!(r#"{{"mcpServers":{{"moai":{V3}}}}}"#),
            r#"{"mcpServers":{}}"#,
        );
    }

    #[test]
    fn cut_handles_crlf_tabs_and_one_line_json() {
        // CRLF line ends and tab indentation, `moai` first.
        let crlf = "{\r\n\t\"mcpServers\": {\r\n\t\t\"moai\": {\"command\":\"moai\",\"args\":[\"mcp-server\"]},\r\n\t\t\"context7\": {\"command\":\"npx\"}\r\n\t}\r\n}\r\n";
        let crlf_after =
            "{\r\n\t\"mcpServers\": {\r\n\t\t\"context7\": {\"command\":\"npx\"}\r\n\t}\r\n}\r\n";
        assert_cut(crlf, crlf_after);
        // CRLF, `moai` last.
        let crlf_last = "{\r\n\t\"mcpServers\": {\r\n\t\t\"context7\": {\"command\":\"npx\"},\r\n\t\t\"moai\": {\"command\":\"moai\",\"args\":[\"mcp-server\"]}\r\n\t}\r\n}\r\n";
        assert_cut(crlf_last, crlf_after);
        // One line, `moai` first and last, with leading and trailing blanks outside the object.
        assert_cut(
            &format!(r#"  {{"mcpServers":{{"moai":{V3},"context7":{{"command":"npx"}}}}}} "#),
            r#"  {"mcpServers":{"context7":{"command":"npx"}}} "#,
        );
        assert_cut(
            &format!(r#"{{"mcpServers":{{"context7":{{"command":"npx"}},"moai":{V3}}}}}"#),
            r#"{"mcpServers":{"context7":{"command":"npx"}}}"#,
        );
    }

    #[test]
    fn cut_finds_the_key_through_an_escape() {
        // `moai` is the key `moai`; a neighbour holds a quote, a brace and a backslash in
        // its strings, which must not end the scan early.
        let src = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server"]},"context7":{"args":["a\"b}","c\\"]}}}"#;
        let expected = r#"{"mcpServers":{"context7":{"args":["a\"b}","c\\"]}}}"#;
        assert_cut(src, expected);
        // The parent key through an escape too.
        assert_cut(
            &format!(r#"{{"mcpServers":{{"moai":{V3}}}}}"#),
            r#"{"mcpServers":{}}"#,
        );
        // Two spellings of one key are a repeated key: refused.
        assert_eq!(
            cut_str(&format!(r#"{{"mcpServers":{{"moai":{V3},"moai":{V3}}}}}"#)),
            None
        );
    }

    #[test]
    fn cut_refuses_comment_bom_and_unclosed() {
        let ok = format!(r#"{{"mcpServers":{{"moai":{V3},"context7":{{"command":"npx"}}}}}}"#);
        // The base text is accepted, so each refusal below comes from its one change.
        assert!(cut_str(&ok).is_some(), "base text must be accepted");

        let refused: Vec<(&str, String)> = vec![
            ("line comment before", format!("// note\n{ok}")),
            ("block comment before", format!("/* c */{ok}")),
            (
                "comment between members",
                format!("{{\"mcpServers\":{{\"moai\":{V3}, // c\n\"context7\":{{}}}}}}"),
            ),
            ("byte order mark", format!("\u{feff}{ok}")),
            ("unclosed object", ok[..ok.len() - 1].to_string()),
            ("unclosed two levels", ok[..ok.len() - 2].to_string()),
            ("trailing garbage", format!("{ok} x")),
            ("two documents", format!("{ok}{ok}")),
            (
                "trailing comma",
                format!(r#"{{"mcpServers":{{"moai":{V3},}}}}"#),
            ),
            ("not an object", "[1]".to_string()),
            ("empty file", String::new()),
            ("unquoted key", format!(r#"{{mcpServers:{{"moai":{V3}}}}}"#)),
            (
                "invalid number",
                format!(r#"{{"a":01,"mcpServers":{{"moai":{V3}}}}}"#),
            ),
            (
                "invalid literal",
                format!(r#"{{"a":tru,"mcpServers":{{"moai":{V3}}}}}"#),
            ),
            (
                "raw line break in a string",
                format!("{{\"a\":\"x\ny\",\"mcpServers\":{{\"moai\":{V3}}}}}"),
            ),
            (
                "repeated moai",
                format!(r#"{{"mcpServers":{{"moai":{V3},"moai":{V3}}}}}"#),
            ),
            (
                "repeated mcpServers",
                format!(r#"{{"mcpServers":{{"a":1}},"mcpServers":{{"moai":{V3}}}}}"#),
            ),
            ("no mcpServers", r#"{"a":1}"#.to_string()),
            ("empty object", "{}".to_string()),
            (
                "mcpServers is an array",
                format!(r#"{{"mcpServers":[{V3}]}}"#),
            ),
            ("mcpServers is null", r#"{"mcpServers":null}"#.to_string()),
            (
                "no moai",
                r#"{"mcpServers":{"context7":{"command":"npx"}}}"#.to_string(),
            ),
        ];
        for (why, text) in &refused {
            assert_eq!(cut_str(text), None, "{why}: {text:?}");
            assert!(!proven(text.as_bytes(), ok.as_bytes()), "proof, {why}");
        }

        // An empty path cuts nothing.
        assert_eq!(cut_member(ok.as_bytes(), &[]), None);

        // The nesting limit at its edge: level 128 passes, level 129 is refused.
        let deep = |levels: usize| {
            format!(
                r#"{{"a":{}{}}}"#,
                "[".repeat(levels - 1),
                "]".repeat(levels - 1)
            )
        };
        assert!(
            top_level_members(deep(MAX_DEPTH).as_bytes()).is_some(),
            "128 levels"
        );
        assert!(
            top_level_members(deep(MAX_DEPTH + 1).as_bytes()).is_none(),
            "129 levels"
        );
    }

    #[test]
    fn shape_accepts_either_key_order_only() {
        // Either key order is the same object.
        let a: Value = serde_json::from_str(r#"{"command":"moai","args":["mcp-server"]}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"args":["mcp-server"],"command":"moai"}"#).unwrap();
        assert!(is_v3_shape(&a), "command first");
        assert!(is_v3_shape(&b), "args first");

        let refused = [
            (
                "env added",
                json!({"command":"moai","args":["mcp-server"],"env":{}}),
            ),
            (
                "type added",
                json!({"command":"moai","args":["mcp-server"],"type":"stdio"}),
            ),
            (
                "extra arg",
                json!({"command":"moai","args":["mcp-server","--x"]}),
            ),
            (
                "arg first extra",
                json!({"command":"moai","args":["--x","mcp-server"]}),
            ),
            (
                "full path command",
                json!({"command":"/usr/bin/moai","args":["mcp-server"]}),
            ),
            (
                "other command",
                json!({"command":"npx","args":["mcp-server"]}),
            ),
            ("no args", json!({"command":"moai"})),
            ("empty args", json!({"command":"moai","args":[]})),
            ("other arg", json!({"command":"moai","args":["serve"]})),
            (
                "args is a string",
                json!({"command":"moai","args":"mcp-server"}),
            ),
            (
                "command is a number",
                json!({"command":1,"args":["mcp-server"]}),
            ),
            ("no command", json!({"args":["mcp-server"]})),
            ("not an object", json!(["moai", "mcp-server"])),
            ("null", json!(null)),
        ];
        for (why, v) in &refused {
            assert!(!is_v3_shape(v), "{why}: {v}");
        }
    }

    #[test]
    fn proof_rejects_a_cut_that_took_another_member() {
        let before = TEMPLATE.as_bytes();
        // The right cut is accepted, so each refusal below comes from its one difference.
        assert!(proven(before, TEMPLATE_AFTER.as_bytes()), "the right cut");

        // `context7` taken instead of `moai`.
        let took_other = TEMPLATE.replace(
            ",\n    \"context7\": {\n      \"command\": \"npx\",\n      \"args\": [\"-y\", \"@upstash/context7-mcp@latest\"]\n    }",
            "",
        );
        assert_ne!(took_other, TEMPLATE, "the probe text must differ");
        assert!(!proven(before, took_other.as_bytes()), "took context7");

        // Both servers gone.
        let took_both = r#"{
  "$schema": "https://raw.githubusercontent.com/anthropics/claude-code/main/.mcp.schema.json",
  "mcpServers": {},
  "staggeredStartup": {
    "enabled": true,
    "delayMs": 500,
    "connectionTimeout": 15000
  }
}
"#;
        assert!(!proven(before, took_both.as_bytes()), "took both");

        // `moai` gone but another value changed.
        let changed = TEMPLATE_AFTER.replace("500", "501");
        assert_ne!(changed, TEMPLATE_AFTER, "the probe text must differ");
        assert!(!proven(before, changed.as_bytes()), "changed a value");

        // Nothing removed, or the result is not JSON, or not an object.
        assert!(!proven(before, before), "unchanged");
        assert!(!proven(before, b"{\"mcpServers\":"), "truncated");
        assert!(!proven(before, b"[]"), "not an object");
        assert!(!proven(b"[]", b"[]"), "before is not an object");

        // A `before` without the entry has nothing to prove a removal of.
        let none = br#"{"mcpServers":{"context7":{}}}"#;
        assert!(!proven(none, none), "no entry in before");

        // Object equality ignores member order, so the proof does too: the same members in
        // another order are still "the original minus the entry". This pins that rule.
        let reordered = r#"{
  "staggeredStartup": {"connectionTimeout": 15000, "enabled": true, "delayMs": 500},
  "mcpServers": {"context7": {"args": ["-y", "@upstash/context7-mcp@latest"], "command": "npx"}},
  "$schema": "https://raw.githubusercontent.com/anthropics/claude-code/main/.mcp.schema.json"
}"#;
        assert!(proven(before, reordered.as_bytes()), "reordered members");
    }

    #[test]
    fn proof_rejects_a_repeated_key() {
        let before = format!(r#"{{"mcpServers":{{"moai":{V3},"context7":{{"a":1}}}}}}"#);
        let after = r#"{"mcpServers":{"context7":{"a":1}}}"#;
        // The clean pair is accepted, so each refusal below comes from its repeated key.
        assert!(proven(before.as_bytes(), after.as_bytes()), "clean pair");

        // A repeated key in `after`: the parsed values are equal (the last one wins), the text
        // is not the original minus one member.
        let after_dup = r#"{"mcpServers":{"context7":{"a":0},"context7":{"a":1}}}"#;
        assert!(
            !proven(before.as_bytes(), after_dup.as_bytes()),
            "repeat in after"
        );

        // A repeated key in `before`, kept as it is in `after`.
        let before_dup = format!(
            r#"{{"mcpServers":{{"moai":{V3},"context7":{{"a":0}},"context7":{{"a":1}}}}}}"#
        );
        assert!(
            !proven(before_dup.as_bytes(), after_dup.as_bytes()),
            "repeat in before and after"
        );
        assert!(
            !proven(before_dup.as_bytes(), after.as_bytes()),
            "repeat in before"
        );

        // A repeat at the top level.
        let top_dup = format!(r#"{{"x":1,"x":2,"mcpServers":{{"moai":{V3}}}}}"#);
        assert!(
            !proven(top_dup.as_bytes(), br#"{"x":1,"x":2,"mcpServers":{}}"#),
            "top-level repeat"
        );
    }

    // ---- plan (step 2): reads, never writes ----

    use std::fs;

    /// A project folder holding `.mcp.json` with `text`.
    fn project_with(text: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".mcp.json"), text).unwrap();
        dir
    }

    fn plan_project(dir: &Path) -> Value {
        plan(Target::Project, dir, None).expect("the plan answers")
    }

    /// A plan answers `action` and `reason`, always carries `writes: false`, and never lists the
    /// file's value.
    fn assert_answer(p: &Value, action: &str, reason: &str, why: &str) {
        assert_eq!(p["action"], json!(action), "{why}: {p}");
        assert_eq!(p["reason"], json!(reason), "{why}: {p}");
        assert_eq!(p["writes"], json!(false), "{why}: {p}");
        assert!(p["others"].is_array(), "{why}: others is an array: {p}");
        assert!(p["next_actions"].is_array(), "{why}: {p}");
    }

    /// Every entry below `root`: relative path, kind and bytes.
    fn snapshot(root: &Path) -> Vec<(String, &'static str, Vec<u8>)> {
        fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, &'static str, Vec<u8>)>) {
            let mut names: Vec<_> = fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            names.sort();
            for p in names {
                let rel = p.strip_prefix(root).unwrap().display().to_string();
                let meta = fs::symlink_metadata(&p).unwrap();
                if meta.is_dir() {
                    out.push((rel, "dir", Vec::new()));
                    walk(root, &p, out);
                } else if meta.file_type().is_symlink() {
                    out.push((rel, "link", Vec::new()));
                } else {
                    out.push((rel, "file", fs::read(&p).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out
    }

    #[test]
    fn plan_retire_for_both_key_orders_and_template_shape() {
        let args_first = r#"{"mcpServers":{"moai":{"args":["mcp-server"],"command":"moai"},"context7":{"command":"npx"}}}"#;
        let args_first_after = r#"{"mcpServers":{"context7":{"command":"npx"}}}"#;
        let cases = [
            ("template, command first", TEMPLATE, TEMPLATE_AFTER),
            ("args first, one line", args_first, args_first_after),
        ];
        for (why, text, expected_after) in cases {
            let dir = project_with(text);
            let p = plan_project(dir.path());
            assert_answer(&p, "retire", "the moai entry is the v3 value", why);
            assert_eq!(p["target"], json!("project"), "{why}");
            assert!(
                p["plan_digest"]
                    .as_str()
                    .is_some_and(|d| d.starts_with("sha256:")),
                "{why}: plan_digest present: {p}"
            );
            assert_eq!(
                p["file_sha256"],
                json!(crate::digest(text.as_bytes())),
                "{why}"
            );
            assert_eq!(
                p["result_sha256"],
                json!(crate::digest(expected_after.as_bytes())),
                "{why}"
            );
            assert_eq!(p["others"], json!([]), "{why}");
            assert!(p.get("notice").is_none(), "{why}: project has no notice");
            let next = p["next_actions"].as_array().unwrap();
            assert_eq!(next.len(), 1, "{why}: {p}");
            assert!(
                next[0]
                    .as_str()
                    .unwrap()
                    .contains("moai go-mcp-apply --target project --plan-digest"),
                "{why}: {p}"
            );
            // The bytes the apply would write are kept, and the file itself is untouched.
            let base = dir.path().canonicalize().unwrap();
            let planned = plan_inner(Target::Project, &base).unwrap();
            assert_eq!(
                planned.after.as_deref(),
                Some(expected_after.as_bytes()),
                "{why}"
            );
            assert_eq!(planned.before.as_deref(), Some(text.as_bytes()), "{why}");
            assert_eq!(planned.path, base.join(".mcp.json"), "{why}");
            assert_eq!(
                fs::read(dir.path().join(".mcp.json")).unwrap(),
                text.as_bytes(),
                "{why}: the file is unchanged on disk"
            );
        }
    }

    #[test]
    fn held_missing_link_not_object_repeated_key_oversize_unprovable() {
        // A missing file is `none`.
        let dir = tempfile::tempdir().unwrap();
        let p = plan_project(dir.path());
        assert_answer(&p, "none", "no .mcp.json", "missing");
        assert_eq!(p["file_sha256"], Value::Null, "missing");

        // A link to a real file is held and never followed.
        #[cfg(unix)]
        {
            let dir = tempfile::tempdir().unwrap();
            let real = dir.path().join("real.json");
            fs::write(&real, TEMPLATE).unwrap();
            std::os::unix::fs::symlink(&real, dir.path().join(".mcp.json")).unwrap();
            let p = plan_project(dir.path());
            assert_answer(&p, "held", "is a link", "link");
            assert_eq!(p["file_sha256"], Value::Null, "link");
            assert!(p["plan_digest"].is_string(), "link");
        }

        // A folder where the file belongs.
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".mcp.json")).unwrap();
        let p = plan_project(dir.path());
        assert_answer(&p, "held", "is not a regular file", "folder");

        // Text that is not a JSON object.
        for (why, text) in [("array", "[1]"), ("empty", ""), ("bom", "\u{feff}{}")] {
            let p = plan_project(project_with(text).path());
            assert_answer(&p, "held", "is not a JSON object", why);
            assert_eq!(
                p["file_sha256"],
                json!(crate::digest(text.as_bytes())),
                "{why}"
            );
        }

        // A repeated key, here the entry itself.
        let repeated = format!(r#"{{"mcpServers":{{"moai":{V3},"moai":{V3}}}}}"#);
        let p = plan_project(project_with(&repeated).path());
        assert_answer(&p, "held", "repeats a key", "repeated key");
        assert_eq!(p["result_sha256"], Value::Null, "repeated key");

        // The size limit at its edge: FILE_LIMIT bytes pass, one more is held unread.
        let padded = |len: u64| {
            let mut text = TEMPLATE.to_string();
            text.push_str(&" ".repeat(len as usize - text.len()));
            text
        };
        let p = plan_project(project_with(&padded(FILE_LIMIT)).path());
        assert_answer(&p, "retire", "the moai entry is the v3 value", "N bytes");
        let over = project_with(&padded(FILE_LIMIT + 1));
        let p = plan_project(over.path());
        assert_answer(&p, "held", "is larger than 16 MiB", "N+1 bytes");
        assert_eq!(p["file_sha256"], Value::Null, "N+1 bytes");

        // A cut that cannot be proven: the seam makes the cut drop one byte too many.
        let dir = project_with(TEMPLATE);
        let base = dir.path().canonicalize().unwrap();
        let planned = plan_inner_with(Target::Project, &base, true).unwrap();
        assert_answer(
            &planned.json,
            "held",
            "the cut could not be proven",
            "unprovable",
        );
        assert!(planned.after.is_none(), "unprovable keeps no result");
        assert_eq!(planned.json["result_sha256"], Value::Null, "unprovable");
        // The same file without the seam retires.
        assert_eq!(plan_project(dir.path())["action"], json!("retire"));

        // The two ways a plan cannot even start.
        assert_eq!(
            plan(Target::User, dir.path(), None),
            Err("HOME is not set; pass --home".to_string())
        );
        let gone = dir.path().join("no-such-folder");
        assert_eq!(
            plan(Target::Project, &gone, None),
            Err("project directory unavailable".to_string())
        );
    }

    #[test]
    fn other_entries_args_differ_env_added_other_name() {
        let differ = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server","--debug"]},"context7":{"command":"npx"}}}"#;
        let env_added = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server"],"env":{"TOKEN":"s3cret"}}}}"#;
        for (why, text) in [("args differ", differ), ("env added", env_added)] {
            let dir = project_with(text);
            let p = plan_project(dir.path());
            assert_answer(&p, "none", "the moai entry is not the v3 value", why);
            // Listed by file and name only.
            assert_eq!(
                p["others"],
                json!([{"file": ".mcp.json", "name": "moai"}]),
                "{why}"
            );
            assert_eq!(p["next_actions"], json!([]), "{why}");
            assert_eq!(p["result_sha256"], Value::Null, "{why}");
            assert_eq!(
                p["file_sha256"],
                json!(crate::digest(text.as_bytes())),
                "{why}"
            );
            let shown = p.to_string();
            for secret in ["mcp-server", "--debug", "TOKEN", "s3cret", "args"] {
                assert!(
                    !shown.contains(secret),
                    "{why}: the plan shows {secret}: {shown}"
                );
            }
            assert_eq!(
                fs::read(dir.path().join(".mcp.json")).unwrap(),
                text.as_bytes()
            );
        }

        // The user file names itself `.claude.json`.
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(".claude.json"), differ).unwrap();
        let p = plan(Target::User, home.path(), Some(home.path())).unwrap();
        assert_answer(&p, "none", "the moai entry is not the v3 value", "user");
        assert_eq!(
            p["others"],
            json!([{"file": ".claude.json", "name": "moai"}])
        );

        // Only another server: nothing to retire and nothing to list.
        let only = r#"{"mcpServers":{"context7":{"command":"npx"}}}"#;
        let p = plan_project(project_with(only).path());
        assert_answer(&p, "none", "no moai entry", "only context7");
        assert_eq!(p["others"], json!([]));
        // No `mcpServers` at all.
        let p = plan_project(project_with(r#"{"a":1}"#).path());
        assert_answer(&p, "none", "no moai entry", "no mcpServers");
    }

    #[test]
    fn plan_writes_nothing_and_digest_changes_with_the_bytes() {
        let dir = project_with(TEMPLATE);
        fs::create_dir(dir.path().join("sub")).unwrap();
        fs::write(dir.path().join("sub/other.txt"), b"keep").unwrap();
        let before = snapshot(dir.path());
        let first = plan_project(dir.path());
        assert_eq!(first["action"], json!("retire"));
        // The same bytes plan to the same digest, wherever the file lies.
        let again = plan_project(project_with(TEMPLATE).path());
        assert_eq!(first["plan_digest"], again["plan_digest"], "same bytes");
        // One changed byte plans to another digest.
        let other = plan_project(project_with(&TEMPLATE.replace("500", "501")).path());
        assert_eq!(other["action"], json!("retire"));
        assert_ne!(first["plan_digest"], other["plan_digest"], "other bytes");
        assert_ne!(first["file_sha256"], other["file_sha256"], "other bytes");
        // The same file read as the user file is bound to its target.
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(".claude.json"), TEMPLATE).unwrap();
        let user = plan(Target::User, dir.path(), Some(home.path())).unwrap();
        assert_eq!(user["file_sha256"], first["file_sha256"]);
        assert_ne!(user["plan_digest"], first["plan_digest"], "target is bound");
        // Neither plan wrote or created anything.
        assert_eq!(snapshot(dir.path()), before, "the tree is unchanged");
        assert_eq!(
            snapshot(home.path()).len(),
            1,
            "only .claude.json is in the home"
        );
    }

    #[test]
    fn plan_user_target_reads_a_file_above_256_kib() {
        let home = tempfile::tempdir().unwrap();
        let padding = "x".repeat(300 * 1024);
        let text = format!(
            "{{\n  \"padding\": \"{padding}\",\n  \"mcpServers\": {{\n    \"moai\": {{\"command\": \"moai\", \"args\": [\"mcp-server\"]}}\n  }}\n}}\n"
        );
        assert!(text.len() > 256 * 1024);
        fs::write(home.path().join(".claude.json"), &text).unwrap();
        let p = plan(Target::User, Path::new("/unused"), Some(home.path())).unwrap();
        assert_answer(
            &p,
            "retire",
            "the moai entry is the v3 value",
            "user, large",
        );
        assert_eq!(p["target"], json!("user"));
        assert!(p["path"].as_str().unwrap().ends_with(".claude.json"), "{p}");
        assert_eq!(p["file_sha256"], json!(crate::digest(text.as_bytes())));
        assert_eq!(
            p["notice"],
            json!("close open Claude Code sessions before applying: a running session rewrites this file and can bring the entry back")
        );
        let next = p["next_actions"][0].as_str().unwrap();
        assert!(next.contains("--target user"), "{next}");
        assert!(!next.contains("<project>"), "{next}");
        assert_eq!(
            fs::read(home.path().join(".claude.json")).unwrap(),
            text.as_bytes()
        );
    }

    // ---- apply and revert (step 3) ----

    /// A permission reference the contract accepts.
    const REF: &str = "test-permission-reference";

    /// The two targets with the folders their plan reads: (project argument, home argument).
    fn args_of(target: Target, dir: &Path) -> (PathBuf, Option<PathBuf>) {
        match target {
            Target::Project => (dir.to_path_buf(), None),
            Target::User => (PathBuf::from("/unused"), Some(dir.to_path_buf())),
        }
    }

    /// A folder holding the target file of `target` with `text`.
    fn folder_with(target: Target, text: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(target.file()), text).unwrap();
        dir
    }

    fn plan_digest_of(target: Target, dir: &Path) -> String {
        let (project, home) = args_of(target, dir);
        plan(target, &project, home.as_deref()).unwrap()["plan_digest"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn apply_in(target: Target, dir: &Path, digest: &str) -> Result<Value> {
        let (project, home) = args_of(target, dir);
        apply(target, &project, home.as_deref(), digest, REF)
    }

    /// A plan and its apply, which must succeed.
    fn apply_ok(target: Target, dir: &Path) -> Value {
        let digest = plan_digest_of(target, dir);
        apply_in(target, dir, &digest).expect("the apply succeeds")
    }

    fn revert_in(target: Target, dir: &Path, id: &str) -> Result<Value> {
        let (project, home) = args_of(target, dir);
        revert(target, &project, home.as_deref(), id, REF)
    }

    /// The receipt file and the backup file of receipt `id`, as the layout of the SPEC (D-5) says.
    fn receipt_files(target: Target, dir: &Path, id: &str) -> (PathBuf, PathBuf) {
        let base = dir.canonicalize().unwrap();
        match target {
            Target::Project => {
                let folder = crate::state_root::path(&base, "backups").join(id);
                (
                    folder.join("go-mcp-receipt.json"),
                    folder.join("go-mcp").join(".mcp.json"),
                )
            }
            Target::User => {
                let folder = crate::home_root::path(&base).join("receipts").join(id);
                (
                    folder.join("receipt.json"),
                    folder.join("before").join("claude.json"),
                )
            }
        }
    }

    /// The id of the one receipt a failed apply left.
    fn only_receipt_id(target: Target, dir: &Path) -> String {
        let base = dir.canonicalize().unwrap();
        let folder = match target {
            Target::Project => crate::state_root::path(&base, "backups"),
            Target::User => crate::home_root::path(&base).join("receipts"),
        };
        let names: Vec<String> = fs::read_dir(&folder)
            .unwrap_or_else(|_| panic!("no receipt folder {}", folder.display()))
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names.len(),
            1,
            "one receipt in {}: {names:?}",
            folder.display()
        );
        names.into_iter().next().unwrap()
    }

    fn receipt_value(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    fn set_receipt_field(path: &Path, key: &str, value: Value) {
        let mut v = receipt_value(path);
        v[key] = value;
        fs::write(path, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    }

    #[cfg(unix)]
    fn mode_of(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn apply_user_file_above_256_kib_leaves_only_the_member_cut() {
        let home = tempfile::tempdir().unwrap();
        let padding = "x".repeat(300 * 1024);
        let before = format!(
            "{{\n  \"padding\": \"{padding}\",\n  \"mcpServers\": {{\n    \"moai\": {{\"command\": \"moai\", \"args\": [\"mcp-server\"]}},\n    \"context7\": {{\"command\": \"npx\"}}\n  }}\n}}\n"
        );
        let expected = format!(
            "{{\n  \"padding\": \"{padding}\",\n  \"mcpServers\": {{\n    \"context7\": {{\"command\": \"npx\"}}\n  }}\n}}\n"
        );
        assert!(
            before.len() > 256 * 1024,
            "the file is above the 256 KiB limit"
        );
        let file = home.path().join(".claude.json");
        fs::write(&file, &before).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        }
        let digest = plan_digest_of(Target::User, home.path());

        let r = apply_ok(Target::User, home.path());
        assert_eq!(fs::read(&file).unwrap(), expected.as_bytes());
        assert_eq!(r["state"], json!("applied"), "{r}");
        assert_eq!(r["target"], json!("user"), "{r}");
        assert_eq!(r["removed"], json!(["moai"]), "{r}");
        assert_eq!(r["host_loaded"], json!("not_run"), "{r}");
        let id = r["receipt"].as_str().unwrap().to_string();
        assert!(id.starts_with("go-mcp-"), "{id}");
        let next = r["next_actions"][0].as_str().unwrap();
        assert!(
            next.contains(&format!("moai go-mcp-revert --target user --receipt {id}")),
            "{next}"
        );

        let (receipt, backup) = receipt_files(Target::User, home.path(), &id);
        assert_eq!(fs::read(&backup).unwrap(), before.as_bytes(), "backup");
        let rv = receipt_value(&receipt);
        assert_eq!(rv["status"], json!("applied"), "{rv}");
        assert_eq!(rv["target"], json!("user"), "{rv}");
        assert_eq!(rv["id"], json!(id), "{rv}");
        assert_eq!(rv["plan_digest"], json!(digest), "{rv}");
        assert_eq!(rv["permission_reference"], json!(REF), "{rv}");
        assert_eq!(rv["before_sha256"], json!(crate::digest(before.as_bytes())));
        assert_eq!(
            rv["after_sha256"],
            json!(crate::digest(expected.as_bytes()))
        );
        // The receipt holds digests only, never a byte of the file.
        assert!(!rv.to_string().contains("context7"), "{rv}");
        #[cfg(unix)]
        {
            assert_eq!(mode_of(&file), 0o600, "the file keeps its mode");
            assert_eq!(mode_of(&backup), 0o600, "backup mode");
            assert_eq!(mode_of(&receipt), 0o600, "receipt mode");
            assert_eq!(mode_of(receipt.parent().unwrap()), 0o700, "receipt folder");
        }
    }

    #[test]
    fn apply_project_backup_holds_the_original_bytes_and_receipt_is_applied() {
        let dir = project_with(TEMPLATE);
        let digest = plan_digest_of(Target::Project, dir.path());
        let r = apply_ok(Target::Project, dir.path());
        assert_eq!(
            fs::read(dir.path().join(".mcp.json")).unwrap(),
            TEMPLATE_AFTER.as_bytes()
        );
        assert_eq!(r["state"], json!("applied"), "{r}");
        assert_eq!(r["target"], json!("project"), "{r}");
        assert_eq!(r["removed"], json!(["moai"]), "{r}");
        let id = r["receipt"].as_str().unwrap().to_string();
        assert!(crate::state_root::utc_stamp(&id), "{id}");
        let next = r["next_actions"][0].as_str().unwrap();
        assert!(
            next.contains(&format!(
                "moai go-mcp-revert --target project --receipt {id}"
            )),
            "{next}"
        );

        let (receipt, backup) = receipt_files(Target::Project, dir.path(), &id);
        assert_eq!(fs::read(&backup).unwrap(), TEMPLATE.as_bytes(), "backup");
        let rv = receipt_value(&receipt);
        assert_eq!(rv["status"], json!("applied"), "{rv}");
        assert_eq!(rv["target"], json!("project"), "{rv}");
        assert_eq!(rv["plan_digest"], json!(digest), "{rv}");
        assert_eq!(
            rv["before_sha256"],
            json!(crate::digest(TEMPLATE.as_bytes()))
        );
        assert_eq!(
            rv["after_sha256"],
            json!(crate::digest(TEMPLATE_AFTER.as_bytes()))
        );
        // The backup may hold a token, so a `.gitignore` of `*` keeps the folder out of git.
        assert_eq!(
            fs::read(receipt.parent().unwrap().join(".gitignore")).unwrap(),
            b"*\n"
        );
        #[cfg(unix)]
        {
            assert_eq!(mode_of(&backup), 0o600, "backup mode");
            assert_eq!(mode_of(&receipt), 0o600, "receipt mode");
            assert_eq!(mode_of(receipt.parent().unwrap()), 0o700, "stamp folder");
        }
        // The folder holds nothing else of this apply: no temporary file is left in the project.
        let names: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            names.iter().all(|n| !n.ends_with(".tmp")),
            "no temporary file: {names:?}"
        );
    }

    #[test]
    fn refused_stale_digest() {
        const STALE: &str = "stale or altered plan; re-preview required";
        for target in [Target::Project, Target::User] {
            // A digest that is none of the plan's.
            let dir = folder_with(target, TEMPLATE);
            let before = snapshot(dir.path());
            assert_eq!(
                apply_in(target, dir.path(), "sha256:0000"),
                Err(STALE.to_string()),
                "{target:?}: wrong digest"
            );
            assert_eq!(snapshot(dir.path()), before, "{target:?}: nothing written");

            // The file changed after the plan, and the new bytes retire as well.
            let digest = plan_digest_of(target, dir.path());
            let other = TEMPLATE.replace("500", "501");
            fs::write(dir.path().join(target.file()), &other).unwrap();
            let before = snapshot(dir.path());
            assert_eq!(
                apply_in(target, dir.path(), &digest),
                Err(STALE.to_string()),
                "{target:?}: file changed after the plan"
            );
            assert_eq!(snapshot(dir.path()), before, "{target:?}: nothing written");
            assert_eq!(
                fs::read(dir.path().join(target.file())).unwrap(),
                other.as_bytes()
            );
        }
    }

    #[test]
    fn refused_permission_reference() {
        const NEEDED: &str = "permission reference required; nothing was written";
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let digest = plan_digest_of(target, dir.path());
            let before = snapshot(dir.path());
            let (project, home) = args_of(target, dir.path());
            for bad in ["", "   ", "null", "placeholder", "line\nbreak"] {
                let e = apply(target, &project, home.as_deref(), &digest, bad).unwrap_err();
                assert!(e.contains(NEEDED), "{target:?}: apply {bad:?}: {e}");
                let e = revert(target, &project, home.as_deref(), "go-mcp-1-0", bad).unwrap_err();
                assert!(e.contains(NEEDED), "{target:?}: revert {bad:?}: {e}");
                assert_eq!(snapshot(dir.path()), before, "{target:?}: {bad:?}");
            }
        }
    }

    #[test]
    fn refused_file_changed_since_plan() {
        let dir = project_with(TEMPLATE);
        let digest = plan_digest_of(Target::Project, dir.path());
        // A byte appended between the fresh plan and the replace.
        let tamper = |path: &Path| {
            let mut bytes = fs::read(path).unwrap();
            bytes.push(b'\n');
            fs::write(path, bytes).unwrap();
        };
        let e = apply_inner(
            Target::Project,
            dir.path(),
            None,
            &digest,
            REF,
            Some(&tamper),
        )
        .unwrap_err();
        assert!(
            e.contains("changed since the plan; nothing was written"),
            "{e}"
        );
        let tampered = format!("{TEMPLATE}\n");
        assert_eq!(
            fs::read(dir.path().join(".mcp.json")).unwrap(),
            tampered.as_bytes(),
            "the changed file stays as it is"
        );
        let id = only_receipt_id(Target::Project, dir.path());
        let (receipt, backup) = receipt_files(Target::Project, dir.path(), &id);
        assert_eq!(receipt_value(&receipt)["status"], json!("rolled_back"));
        assert_eq!(fs::read(backup).unwrap(), TEMPLATE.as_bytes());
        // Nothing was reverted either: there is nothing applied to undo.
        let e = revert_in(Target::Project, dir.path(), &id).unwrap_err();
        assert!(e.contains("rolled_back"), "{e}");
    }

    #[test]
    fn refused_go_generation_home_writes_nothing() {
        let home = tempfile::tempdir().unwrap();
        let base = home.path().canonicalize().unwrap();
        // A HOME whose state folder holds the Go generation's session state, built the way
        // the tests of `home_write` build their Go HOME.
        let state = crate::home_root::path(&base);
        fs::create_dir_all(state.join("state")).unwrap();
        fs::write(state.join("state").join("active-sessions.json"), "[]").unwrap();
        fs::write(home.path().join(".claude.json"), TEMPLATE).unwrap();
        let refused = crate::home_write::check(&base).expect_err("the fixture is a Go HOME");
        assert!(!refused.to_string().is_empty());

        let digest = plan_digest_of(Target::User, home.path());
        let before = snapshot(home.path());
        assert_eq!(
            apply_in(Target::User, home.path(), &digest),
            Err(String::from(refused)),
            "the answer is the HOME write check's"
        );
        assert_eq!(snapshot(home.path()), before, "nothing written");
        assert_eq!(
            fs::read(home.path().join(".claude.json")).unwrap(),
            TEMPLATE.as_bytes()
        );
        // The revert asks the same question.
        let refused = crate::home_write::check(&base).expect_err("the fixture is a Go HOME");
        assert_eq!(
            revert_in(Target::User, home.path(), "go-mcp-1-0"),
            Err(String::from(refused))
        );
        assert_eq!(snapshot(home.path()), before, "revert wrote nothing");
    }

    #[test]
    fn refused_none_and_held_create_no_receipt() {
        let v3_other = r#"{"mcpServers":{"moai":{"command":"moai","args":["mcp-server","--x"]}}}"#;
        let only = r#"{"mcpServers":{"context7":{"command":"npx"}}}"#;
        let unchanged = json!({"state": "unchanged", "writes": []});
        for target in [Target::Project, Target::User] {
            // `none`: no file, no entry, an entry that is not the v3 value.
            let empty = tempfile::tempdir().unwrap();
            let digest = plan_digest_of(target, empty.path());
            assert_eq!(
                apply_in(target, empty.path(), &digest),
                Ok(unchanged.clone())
            );
            assert!(snapshot(empty.path()).is_empty(), "{target:?}: no file");
            for text in [only, v3_other] {
                let dir = folder_with(target, text);
                let before = snapshot(dir.path());
                let digest = plan_digest_of(target, dir.path());
                assert_eq!(
                    apply_in(target, dir.path(), &digest),
                    Ok(unchanged.clone()),
                    "{target:?}: {text}"
                );
                assert_eq!(snapshot(dir.path()), before, "{target:?}: {text}");
            }
            // `held`: the reason is named and nothing is created.
            let repeated = format!(r#"{{"mcpServers":{{"moai":{V3},"moai":{V3}}}}}"#);
            for (text, reason) in [
                (repeated.as_str(), "repeats a key"),
                ("[1]", "is not a JSON object"),
            ] {
                let dir = folder_with(target, text);
                let before = snapshot(dir.path());
                let digest = plan_digest_of(target, dir.path());
                assert_eq!(
                    apply_in(target, dir.path(), &digest),
                    Err(format!("the plan is held: {reason}; nothing was written")),
                    "{target:?}: {text}"
                );
                assert_eq!(snapshot(dir.path()), before, "{target:?}: {text}");
            }
        }
    }

    #[test]
    fn revert_puts_the_original_bytes_back() {
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let digest = plan_digest_of(target, dir.path());
            let file = dir.path().join(target.file());
            let r = apply_ok(target, dir.path());
            let id = r["receipt"].as_str().unwrap().to_string();
            assert_eq!(fs::read(&file).unwrap(), TEMPLATE_AFTER.as_bytes());

            let back = revert_in(target, dir.path(), &id).expect("the revert succeeds");
            assert_eq!(
                back,
                json!({"state": "reverted", "receipt": id, "target": target.name()}),
                "{target:?}"
            );
            assert_eq!(fs::read(&file).unwrap(), TEMPLATE.as_bytes(), "{target:?}");
            let (receipt, backup) = receipt_files(target, dir.path(), &id);
            assert_eq!(receipt_value(&receipt)["status"], json!("reverted"));
            assert_eq!(fs::read(backup).unwrap(), TEMPLATE.as_bytes());
            // The same file plans to the same retire again.
            assert_eq!(plan_digest_of(target, dir.path()), digest, "{target:?}");
            // A second revert has nothing to undo.
            let e = revert_in(target, dir.path(), &id).unwrap_err();
            assert!(
                e.contains("the receipt is reverted; nothing to revert"),
                "{e}"
            );
            assert_eq!(fs::read(&file).unwrap(), TEMPLATE.as_bytes(), "{target:?}");
        }
    }

    #[test]
    fn revert_refused_after_the_file_changed() {
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let id = apply_ok(target, dir.path())["receipt"]
                .as_str()
                .unwrap()
                .to_string();
            let file = dir.path().join(target.file());
            let edited = format!("{TEMPLATE_AFTER}\n");
            fs::write(&file, &edited).unwrap();
            let before = snapshot(dir.path());
            let e = revert_in(target, dir.path(), &id).unwrap_err();
            assert!(
                e.contains("changed since the apply; nothing was written"),
                "{target:?}: {e}"
            );
            assert_eq!(snapshot(dir.path()), before, "{target:?}: nothing written");
            assert_eq!(fs::read(&file).unwrap(), edited.as_bytes());
            let (receipt, _) = receipt_files(target, dir.path(), &id);
            assert_eq!(receipt_value(&receipt)["status"], json!("applied"));
        }
    }

    #[test]
    fn revert_refused_pending_receipt() {
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let id = apply_ok(target, dir.path())["receipt"]
                .as_str()
                .unwrap()
                .to_string();
            let (receipt, _) = receipt_files(target, dir.path(), &id);
            set_receipt_field(&receipt, "status", json!("pending"));
            let before = snapshot(dir.path());
            let e = revert_in(target, dir.path(), &id).unwrap_err();
            assert!(
                e.contains("pending") && e.contains("nothing was written"),
                "{target:?}: {e}"
            );
            assert_eq!(snapshot(dir.path()), before, "{target:?}: nothing written");
            assert_eq!(
                fs::read(dir.path().join(target.file())).unwrap(),
                TEMPLATE_AFTER.as_bytes()
            );
        }
    }

    #[test]
    fn revert_refused_rolled_back_receipt() {
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let id = apply_ok(target, dir.path())["receipt"]
                .as_str()
                .unwrap()
                .to_string();
            let (receipt, _) = receipt_files(target, dir.path(), &id);
            for status in ["rolled_back", "weird"] {
                set_receipt_field(&receipt, "status", json!(status));
                let before = snapshot(dir.path());
                let e = revert_in(target, dir.path(), &id).unwrap_err();
                assert!(
                    e.contains(&format!("the receipt is {status}; nothing to revert")),
                    "{target:?}: {e}"
                );
                assert_eq!(snapshot(dir.path()), before, "{target:?}: {status}");
            }
            // A receipt that does not exist, and a receipt that is not readable.
            let unknown = match target {
                Target::Project => "20200101T000000Z",
                Target::User => "go-mcp-1-0",
            };
            let e = revert_in(target, dir.path(), unknown).unwrap_err();
            assert!(e.contains("receipt not found"), "{target:?}: {e}");
            fs::write(&receipt, b"not json").unwrap();
            let e = revert_in(target, dir.path(), &id).unwrap_err();
            assert!(e.contains("receipt is unreadable"), "{target:?}: {e}");
            assert_eq!(
                fs::read(dir.path().join(target.file())).unwrap(),
                TEMPLATE_AFTER.as_bytes()
            );
        }
    }

    #[test]
    fn revert_refused_a_receipt_of_the_other_target() {
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let id = apply_ok(target, dir.path())["receipt"]
                .as_str()
                .unwrap()
                .to_string();
            let (receipt, _) = receipt_files(target, dir.path(), &id);
            let other = match target {
                Target::Project => Target::User,
                Target::User => Target::Project,
            };
            set_receipt_field(&receipt, "target", json!(other.name()));
            let before = snapshot(dir.path());
            let e = revert_in(target, dir.path(), &id).unwrap_err();
            assert!(
                e.contains(&format!("belongs to the {} target", other.name()))
                    && e.contains("nothing was written"),
                "{target:?}: {e}"
            );
            assert_eq!(snapshot(dir.path()), before, "{target:?}");
        }
        // An id of the other target's shape is no id of this one.
        let dir = folder_with(Target::Project, TEMPLATE);
        let stamp = apply_ok(Target::Project, dir.path())["receipt"]
            .as_str()
            .unwrap()
            .to_string();
        let e = revert_in(Target::User, dir.path(), &stamp).unwrap_err();
        assert!(e.contains("unknown receipt id"), "{e}");
        for bad in ["", "..", "../x", "go-mcp-/../x", "go-mcp-1-0/x"] {
            for target in [Target::Project, Target::User] {
                let e = revert_in(target, dir.path(), bad).unwrap_err();
                assert!(e.contains("unknown receipt id"), "{target:?} {bad:?}: {e}");
            }
        }
        assert_eq!(
            fs::read(dir.path().join(".mcp.json")).unwrap(),
            TEMPLATE_AFTER.as_bytes()
        );
    }

    #[cfg(unix)]
    #[test]
    fn dangerous_link_target_is_never_written_through() {
        use std::os::unix::fs::symlink;
        // A link that is there before the plan: the plan is held and the apply writes nothing.
        for target in [Target::Project, Target::User] {
            let dir = tempfile::tempdir().unwrap();
            let real = dir.path().join("real.json");
            fs::write(&real, TEMPLATE).unwrap();
            symlink(&real, dir.path().join(target.file())).unwrap();
            let digest = plan_digest_of(target, dir.path());
            let before = snapshot(dir.path());
            assert_eq!(
                apply_in(target, dir.path(), &digest),
                Err("the plan is held: is a link; nothing was written".to_string()),
                "{target:?}"
            );
            assert_eq!(snapshot(dir.path()), before, "{target:?}: nothing created");
            assert_eq!(fs::read(&real).unwrap(), TEMPLATE.as_bytes(), "{target:?}");
        }
        // A link swapped in between the fresh plan and the replace.
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let real = dir.path().join("real.json");
            fs::write(&real, TEMPLATE).unwrap();
            let digest = plan_digest_of(target, dir.path());
            let swap = |path: &Path| {
                fs::remove_file(path).unwrap();
                symlink(&real, path).unwrap();
            };
            let (project, home) = args_of(target, dir.path());
            let e = apply_inner(target, &project, home.as_deref(), &digest, REF, Some(&swap))
                .unwrap_err();
            assert!(
                e.contains("is a link") && e.contains("nothing was written"),
                "{target:?}: {e}"
            );
            assert_eq!(fs::read(&real).unwrap(), TEMPLATE.as_bytes(), "{target:?}");
            assert!(
                fs::symlink_metadata(dir.path().join(target.file()))
                    .unwrap()
                    .file_type()
                    .is_symlink(),
                "{target:?}: the link is still a link"
            );
            let id = only_receipt_id(target, dir.path());
            let (receipt, _) = receipt_files(target, dir.path(), &id);
            assert_eq!(receipt_value(&receipt)["status"], json!("rolled_back"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn dangerous_read_only_folder_loses_nothing() {
        use std::os::unix::fs::PermissionsExt;
        /// Gives the folder its write bit back, so the temporary folder can be removed.
        struct Writable(PathBuf);
        impl Drop for Writable {
            fn drop(&mut self) {
                let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
            }
        }
        for target in [Target::Project, Target::User] {
            let dir = folder_with(target, TEMPLATE);
            let base = dir.path().canonicalize().unwrap();
            // The state folder exists and stays writable; the folder around the target is not.
            let state = match target {
                Target::Project => crate::state_root::path(&base, ""),
                Target::User => crate::home_root::path(&base),
            };
            fs::create_dir(&state).unwrap();
            let digest = plan_digest_of(target, dir.path());
            let _writable = Writable(dir.path().to_path_buf());
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
            if fs::File::create(dir.path().join("probe")).is_ok() {
                eprintln!("skipped {target:?}: this process can write into a 0555 folder");
                continue;
            }
            let e = apply_in(target, dir.path(), &digest).unwrap_err();
            assert!(
                e.contains("was not written") && e.contains("everything was put back"),
                "{target:?}: {e}"
            );
            assert_eq!(
                fs::read(dir.path().join(target.file())).unwrap(),
                TEMPLATE.as_bytes(),
                "{target:?}: the file is as it was"
            );
            let id = only_receipt_id(target, dir.path());
            let (receipt, backup) = receipt_files(target, dir.path(), &id);
            assert_eq!(
                receipt_value(&receipt)["status"],
                json!("rolled_back"),
                "{target:?}"
            );
            assert_eq!(fs::read(backup).unwrap(), TEMPLATE.as_bytes());
        }
    }

    #[test]
    fn dangerous_file_changed_during_apply_loses_nothing() {
        // A running Claude Code rewrites `.claude.json` between the plan and the replace.
        let home = home_folder();
        let digest = plan_digest_of(Target::User, home.path());
        let rewritten = format!(r#"{{"tokens":"fresh","mcpServers":{{"moai":{V3}}}}}"#);
        let rewrite = |path: &Path| fs::write(path, &rewritten).unwrap();
        let e = apply_inner(
            Target::User,
            Path::new("/unused"),
            Some(home.path()),
            &digest,
            REF,
            Some(&rewrite),
        )
        .unwrap_err();
        assert!(
            e.contains("changed since the plan; nothing was written"),
            "{e}"
        );
        assert_eq!(
            fs::read(home.path().join(".claude.json")).unwrap(),
            rewritten.as_bytes(),
            "the rewritten file keeps its bytes exactly"
        );
        let id = only_receipt_id(Target::User, home.path());
        let (receipt, backup) = receipt_files(Target::User, home.path(), &id);
        assert_eq!(receipt_value(&receipt)["status"], json!("rolled_back"));
        assert_eq!(fs::read(backup).unwrap(), TEMPLATE.as_bytes());

        // The file removed between the plan and the replace: it stays removed.
        let home = home_folder();
        let digest = plan_digest_of(Target::User, home.path());
        let remove = |path: &Path| fs::remove_file(path).unwrap();
        let e = apply_inner(
            Target::User,
            Path::new("/unused"),
            Some(home.path()),
            &digest,
            REF,
            Some(&remove),
        )
        .unwrap_err();
        assert!(e.contains("nothing was written"), "{e}");
        assert!(
            fs::symlink_metadata(home.path().join(".claude.json")).is_err(),
            "the file is not brought back or created"
        );
        let id = only_receipt_id(Target::User, home.path());
        let (receipt, _) = receipt_files(Target::User, home.path(), &id);
        assert_eq!(receipt_value(&receipt)["status"], json!("rolled_back"));
    }

    /// A temporary HOME whose `.claude.json` is the v3 template.
    fn home_folder() -> tempfile::TempDir {
        folder_with(Target::User, TEMPLATE)
    }

    #[test]
    fn update_part_never_fails_the_preview() {
        // A HOME folder that does not exist becomes a held part with the reason, not an error.
        let gone = tempfile::tempdir().unwrap();
        let missing = gone.path().join("no-such-home");
        let part = update_part(&missing).expect("a held part");
        assert_eq!(part["action"], json!("held"));
        assert_eq!(part["reason"], json!("home directory unavailable"));
        assert_eq!(part["writes"], json!(false));
        assert!(part.get("command").is_none(), "{part}");

        // A HOME without `.claude.json`, or whose file holds no `moai` member, has no part.
        assert!(update_part(gone.path()).is_none());
        let other = folder_with(
            Target::User,
            r#"{"mcpServers":{"context7":{"command":"npx"}}}"#,
        );
        assert!(update_part(other.path()).is_none());

        // The v3 template is a retire with the command, built on the plan's own digest.
        let home = home_folder();
        let digest = plan_digest_of(Target::User, home.path());
        let part = update_part(home.path()).expect("a retire part");
        assert_eq!(part["action"], json!("retire"));
        assert_eq!(part["plan_digest"], json!(digest));
        assert_eq!(
            part["command"],
            json!(format!(
                "moai go-mcp-apply --target user --plan-digest {digest} \
                 --permission-reference <permission-reference>"
            ))
        );
    }
}
