//! SPEC-20261130-forbidden-path-hook: the path judgment of `tool-preflight`. It matches the
//! `forbidden_paths` patterns of the project profile against the paths a `Read`, `Grep`, `Glob`
//! or `Bash` call names as text. Bash text is split by the lexer of [`crate::hook_bash_boundary`]
//! and read behind the wrappers of its table (D-2); its judgments are not used here.
//!
//! It also judges where `find`, `du` and a recursive `ls` start: outside the session checkout and
//! the temporary roots of the boundary (D-8), on the way to a closed path, or at a path the text
//! does not hold. A start path is taken from the input's `cwd`, a literal `cd` earlier in the
//! text and the HOME the caller passes in. A closed name anywhere in the call outranks a walk
//! finding; of several walk findings the first one in the text is reported.
//!
//! A `cd` the text does not hold is no finding by itself (values are not followed): a relative
//! start path after it is judged by its text only, for a closed path and for the way to one,
//! never as outside. A start path longer than `START_MAX` gets no walk finding (as REQ-11
//! treats what is not read).
//!
//! SPEC-20261130-forbidden-path-gaps: a Bash word's links are resolved from the call's `cwd` and
//! from the folder a literal `cd` led to, and a `Glob` pattern or `Grep` glob is also matched
//! with its `**` segments read as no folder, alone and below the call's `path`.
//!
//! Not read: the value of an expansion (a word that holds one is matched as its literal text
//! only), what a shell glob or brace list expands to, here-documents and here-strings, a script
//! file, and a path inside a longer word such as interpreter code. A walking command that `xargs`
//! runs is not read, and the folder after `pushd` or `popd` is not followed.
//!
//! It reads the file system (the profile, the checkout and links) and nothing else: no process,
//! no network, no environment variable and no write (REQ-20). The caller passes in what it needs
//! and writes the log lines.

use crate::hook_bash_boundary::{
    basename, command_words, folders_root, lex, peel, resolve, split_assign, wrap_spec, Cmd, Env,
    Item, Word, World, MAX_BYTES, MAX_DEPTH, RESERVED_BEFORE_COMMAND, SHELLS,
};
use crate::profile::ForbiddenPaths;
use serde::Deserialize;
use serde_json::Value;
use std::cell::{Cell, OnceCell};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The longest start path or `cd` target that is judged, in bytes; the bound keeps a long
/// chain of `cd` from growing the work without end.
const START_MAX: usize = 4096;

/// The `du` options whose value may be the next word, by letter and by long name.
const DU_VALUE_LETTERS: &str = "BdtXI";
const DU_VALUE_LONGS: &[&str] = &[
    "--block-size",
    "--max-depth",
    "--threshold",
    "--exclude",
    "--exclude-from",
    "--files0-from",
    "--time-style",
];

/// The deny of a call that names a closed path (REQ-16, D-6): fixed text, no byte of the
/// command, a path or a pattern.
pub const FORBIDDEN_PATH: &str = "moai-paths/forbidden-path: this call names a path that this project closes to tool calls (forbidden_paths in its MoAI project profile). Run it again without that path, and name only the paths the work needs.";

/// The deny of a walking command that starts outside (REQ-13). Fixed text, as above.
pub const OUTSIDE_WALK: &str = "moai-paths/outside-walk: this command walks (find, du or a recursive ls) a folder outside this session's checkout and the temporary folders. Start the walk from a folder inside your own checkout, written literally.";

/// The deny of a walking command that starts on the way to a closed path (REQ-15).
pub const ANCESTOR_WALK: &str = "moai-paths/ancestor-walk: this command walks (find, du or a recursive ls) a folder that leads to a path this project closes to tool calls (forbidden_paths in its MoAI project profile). Start the walk from a folder that does not lead there, such as a narrower one, written literally.";

/// The deny of a walking command whose start path the text does not hold (REQ-12, D-9).
pub const UNREAD_WALK: &str = "moai-paths/unread-walk: the start path of this find, du or recursive ls cannot be read from the command text. Write the start path literally.";

/// The fixed reason of the `config_error` line a list that is not valid leaves (REQ-5).
pub const BAD_LIST: &str = "forbidden_paths in the project profile is not a valid list";

/// The rule a `would_block` line names (REQ-17).
pub const RULE: &str = "forbidden_paths";

/// What a call was found to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// It names a path a pattern matches.
    ForbiddenPath,
    /// It walks a folder outside the session checkout and the temporary folders.
    OutsideWalk,
    /// It walks a folder on the way to a closed path.
    AncestorWalk,
    /// It walks from a start path the command text does not hold.
    UnreadWalk,
}

impl Class {
    pub fn word(self) -> &'static str {
        match self {
            Class::ForbiddenPath => "forbidden-path",
            Class::OutsideWalk => "outside-walk",
            Class::AncestorWalk => "ancestor-walk",
            Class::UnreadWalk => "unread-walk",
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            Class::ForbiddenPath => FORBIDDEN_PATH,
            Class::OutsideWalk => OUTSIDE_WALK,
            Class::AncestorWalk => ANCESTOR_WALK,
            Class::UnreadWalk => UNREAD_WALK,
        }
    }
}

/// What the profile of a project says about closed paths.
pub enum Listed {
    /// No list: the key is absent, or the profile cannot be read (REQ-4).
    Nothing,
    /// The key is there and holds no valid list (REQ-5, D-10).
    Invalid,
    List(ForbiddenPaths),
}

/// The tools whose calls name paths this judgment reads (REQ-9, REQ-10).
pub fn judged_tool(tool: &str) -> bool {
    matches!(tool, "Bash" | "Read" | "Grep" | "Glob")
}

/// The list of the project at `project`. Only `forbidden_paths` is judged: another key the
/// profile reader would refuse does not turn the list off.
pub fn read_list(project: &Path) -> Listed {
    let Ok(Some(bytes)) = crate::profile::chosen_profile(project) else {
        return Listed::Nothing;
    };
    let Ok(profile) = serde_json::from_slice::<Value>(&bytes) else {
        return Listed::Nothing;
    };
    let Some(value) = profile.get(RULE) else {
        return Listed::Nothing;
    };
    // `null` is a present key that holds no list, so the type is read without an `Option`.
    match ForbiddenPaths::deserialize(value) {
        Ok(list) if crate::profile::validate_forbidden_paths(&list).is_ok() => Listed::List(list),
        _ => Listed::Invalid,
    }
}

/// Whether a finding is refused; any other mode, and no mode, only records it (REQ-17).
pub fn enforced(list: &ForbiddenPaths) -> bool {
    list.mode.as_deref() == Some("enforce")
}

/// The finding of one hook input, or `None`. `project` is the folder the list was read from,
/// `process_cwd` the hook's working folder, used when the input has no absolute `cwd`, and `home`
/// what `~` and a bare `cd` stand for.
pub fn judge(
    input: &Value,
    list: &ForbiddenPaths,
    project: &Path,
    process_cwd: &Path,
    home: Option<&Path>,
) -> Option<Class> {
    let tool = input["tool_name"].as_str()?;
    let judge = Judge::new(input, list, project, process_cwd, home);
    let found = if tool == "Bash" {
        let command = input["tool_input"]["command"].as_str()?;
        let mut folder = Some(judge.cwd.clone());
        command.len() <= MAX_BYTES && judge.script(command, 0, &mut folder)
    } else {
        judge.fields(tool, &input["tool_input"])
    };
    if found {
        Some(Class::ForbiddenPath)
    } else {
        judge.walked.get()
    }
}

/// A pattern as its `/`-separated segments.
type Pattern = Vec<Vec<char>>;

/// Where the shell of a command text stands; `None` when the text does not hold it.
type Folder = Option<PathBuf>;

/// Where a word of the command text points (REQ-14). A path ends before its first glob segment.
enum Place {
    /// An absolute path; the flag says that a glob was cut off.
    At(PathBuf, bool),
    /// A relative path in a folder the text does not hold.
    Unplaced(PathBuf),
    /// The word holds an expansion, or a `~` that cannot be read (REQ-12).
    Unread,
    /// Longer than `START_MAX`: not judged.
    TooLong,
}

struct Judge<'a> {
    patterns: Vec<Pattern>,
    /// The folder relative paths of the call are resolved against.
    cwd: PathBuf,
    /// The session checkout, links resolved (REQ-7).
    checkout: PathBuf,
    input: &'a Value,
    project: &'a Path,
    process_cwd: &'a Path,
    home: Option<&'a Path>,
    /// The temporary roots (D-8), read when the first walk needs them.
    temporary: OnceCell<Vec<PathBuf>>,
    /// The first walk finding of the command text.
    walked: Cell<Option<Class>>,
}

/// The segments of a path or pattern; an empty one and `.` name nothing.
fn segments(text: &str) -> Vec<Vec<char>> {
    text.split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .map(|s| s.chars().collect())
        .collect()
}

/// Whether one segment matches one pattern segment, ASCII letter case aside: `*` is any run of
/// characters, `?` any one. Two cursors and one place to go back to, so no recursion.
fn segment_matches(pattern: &[char], text: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if pattern.get(p) == Some(&'*') {
            star = Some((p, t));
            p += 1;
        } else if pattern
            .get(p)
            .is_some_and(|&c| c == '?' || c.eq_ignore_ascii_case(&text[t]))
        {
            p += 1;
            t += 1;
        } else if let Some((at, from)) = star {
            p = at + 1;
            t = from + 1;
            star = Some((at, t));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

/// The part of the absolute `path` below `root`, when the path lies inside it. The ancestors are
/// resolved from the top, so another spelling of the checkout (`/var` for `/private/var`) is the
/// same checkout and a link inside it that points back up does not hide the segments after the
/// root. A part that climbs with `..` is not inside.
fn below_checkout<'a>(path: &'a Path, root: &Path) -> Option<&'a Path> {
    let mut ancestors: Vec<&Path> = path.ancestors().collect();
    ancestors.reverse();
    for ancestor in ancestors {
        if fs::canonicalize(ancestor).ok()? == root {
            let rest = path.strip_prefix(ancestor).ok()?;
            let climbs = rest.components().any(|c| c == Component::ParentDir);
            return (!climbs).then_some(rest);
        }
    }
    None
}

impl<'a> Judge<'a> {
    fn new(
        input: &'a Value,
        list: &ForbiddenPaths,
        project: &'a Path,
        process_cwd: &'a Path,
        home: Option<&'a Path>,
    ) -> Judge<'a> {
        let cwd = input["cwd"]
            .as_str()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| process_cwd.to_path_buf());
        let resolved = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let here = resolved(&cwd);
        let checkout = here
            .ancestors()
            .find(|dir| fs::symlink_metadata(dir.join(".git")).is_ok())
            .map_or_else(|| resolved(project), Path::to_path_buf);
        let patterns = list
            .patterns
            .iter()
            .map(|p| segments(p))
            // A pattern such as `.` holds no segment and names nothing.
            .filter(|p| !p.is_empty())
            .collect();
        Judge {
            patterns,
            cwd,
            checkout,
            input,
            project,
            process_cwd,
            home: home.filter(|h| h.is_absolute()),
            temporary: OnceCell::new(),
            walked: Cell::new(None),
        }
    }

    /// The segments `path` is judged by: those below the checkout for an absolute path inside
    /// it, all of them otherwise (REQ-7).
    fn judged_segments(&self, path: &Path) -> Vec<Vec<char>> {
        let judged = if path.is_absolute() {
            below_checkout(path, &self.checkout).unwrap_or(path)
        } else {
            path
        };
        segments(&judged.to_string_lossy())
    }

    /// Whether the segments of `path` hold a pattern (REQ-6).
    fn matches(&self, path: &Path) -> bool {
        let names = self.judged_segments(path);
        self.patterns.iter().any(|pattern| {
            names
                .windows(pattern.len())
                .any(|run| run.iter().zip(pattern).all(|(s, p)| segment_matches(p, s)))
        })
    }

    /// One judged path: as written, and, when `base` is given and the path exists there, as its
    /// links resolve (REQ-8).
    fn names(&self, text: &str, base: Option<&Path>) -> bool {
        if text.is_empty() {
            return false;
        }
        self.matches(Path::new(text))
            || base.is_some_and(|base| {
                fs::canonicalize(base.join(text)).is_ok_and(|real| self.matches(&real))
            })
    }

    /// The path fields of `Read`, `Grep` and `Glob` (REQ-9). A missing field and one that is no
    /// string are not matched.
    fn fields(&self, tool: &str, tool_input: &Value) -> bool {
        let field = |name: &str| tool_input[name].as_str();
        let here = Some(self.cwd.as_path());
        let (path, glob) = match tool {
            "Read" => (field("file_path"), None),
            // A `glob` that starts with `!` leaves files out, so it opens nothing.
            "Grep" => (field("path"), field("glob").filter(|g| !g.starts_with('!'))),
            "Glob" => (field("path"), field("pattern")),
            _ => (None, None),
        };
        // A glob is searched from `path`.
        let base = path.map_or_else(|| self.cwd.clone(), |p| self.cwd.join(p));
        path.is_some_and(|p| self.names(p, here))
            || glob.is_some_and(|g| {
                self.names(g, Some(&base)) || self.names_without_deep(g, path, &base)
            })
    }

    /// A glob with each `**` segment read as no folder: alone, as its links resolve below `base`,
    /// and joined below the `path` it is searched from (SPEC-20261130-forbidden-path-gaps REQ-4).
    fn names_without_deep(&self, glob: &str, path: Option<&str>, base: &Path) -> bool {
        let flat = glob
            .split('/')
            .filter(|segment| *segment != "**")
            .collect::<Vec<_>>()
            .join("/");
        self.names(&flat, Some(base))
            || path.is_some_and(|p| self.matches(&Path::new(p).join(&flat)))
    }

    /// Whether `path` ends with a leading run, but not all, of the segments of a pattern, so
    /// that a walk from it reaches what the pattern names (REQ-15).
    fn leads(&self, path: &Path) -> bool {
        let names = self.judged_segments(path);
        self.patterns.iter().any(|pattern| {
            (1..pattern.len().min(names.len() + 1)).any(|run| {
                names[names.len() - run..]
                    .iter()
                    .zip(&pattern[..run])
                    .all(|(s, p)| segment_matches(p, s))
            })
        })
    }

    /// The commands of one shell text, in order, with the folder its shell stands in. A text
    /// that cannot be split, or lies deeper than the boundary reads, gives no finding (REQ-11).
    fn script(&self, source: &str, depth: usize, folder: &mut Folder) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let script = lex(source);
        if script.unsupported {
            return false;
        }
        // The folders to go back to when a subshell ends.
        let mut groups = Vec::new();
        for item in &script.items {
            match item {
                Item::Open => groups.push(folder.clone()),
                Item::Close => {
                    if let Some(saved) = groups.pop() {
                        *folder = saved;
                    }
                }
                Item::Cmd(cmd) => {
                    if self.command(cmd, depth, folder) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// One command: its words and redirection targets, the commands of its substitutions and of
    /// a shell string it runs (REQ-10), and then where it leaves the shell.
    fn command(&self, cmd: &Cmd, depth: usize, folder: &mut Folder) -> bool {
        let named = cmd.words.iter().chain(&cmd.redirs);
        let found = named.clone().any(|w| self.word(w, folder.as_deref()))
            || named
                .chain(&cmd.herestr)
                .flat_map(|w| &w.subs)
                .any(|sub| self.script(sub, depth + 1, &mut folder.clone()))
            || self.runs(&cmd.words, depth, folder);
        self.follow(&cmd.words, folder);
        found
    }

    /// Only a literal `cd` of the shell itself is followed (REQ-14); `pushd` and `popd` leave
    /// the folder unread.
    fn follow(&self, words: &[Word], folder: &mut Folder) {
        let Some((first, args)) = command_words(words).split_first() else {
            return;
        };
        match first.text().as_str() {
            "cd" => *folder = self.cd_target(args, folder.as_deref()),
            "pushd" | "popd" => *folder = None,
            _ => {}
        }
    }

    /// Where `cd ARGS` goes from `folder`: HOME without an operand, `None` for `-`, a glob, two
    /// operands, a path over `START_MAX` or a value the text does not hold.
    fn cd_target(&self, args: &[Word], folder: Option<&Path>) -> Folder {
        let options = args
            .iter()
            .take_while(|w| !w.dynamic && w.text().len() > 1 && w.text().starts_with('-'))
            .count();
        match &args[options..] {
            [] => self.home.map(Path::to_path_buf),
            [word] if word.text() != "-" => match self.place(word, folder) {
                Place::At(path, false) => Some(path),
                _ => None,
            },
            _ => None,
        }
    }

    /// Where a word points from `folder`, `~` being HOME, cut before its first glob segment
    /// (REQ-14). Another user's `~`, and `~` with no HOME, cannot be read.
    fn place(&self, word: &Word, folder: Option<&Path>) -> Place {
        if word.dynamic {
            return Place::Unread;
        }
        let mut chars = word.chars.as_slice();
        let mut path = PathBuf::new();
        let mut placed = true;
        if let [('~', true), rest @ ..] = chars {
            let own = rest.first().is_none_or(|&(c, _)| c == '/');
            let Some(home) = self.home.filter(|_| own) else {
                return Place::Unread;
            };
            path.push(home);
            chars = rest;
        } else if chars.first().is_some_and(|&(c, _)| c == '/') {
            path.push("/");
        } else if let Some(folder) = folder {
            path.push(folder);
        } else {
            placed = false;
        }
        let mut cut = false;
        for segment in chars.split(|&(c, _)| c == '/') {
            cut = segment
                .iter()
                .any(|&(c, bare)| bare && matches!(c, '*' | '?' | '['));
            if cut {
                break;
            }
            if !segment.is_empty() {
                path.push(segment.iter().map(|&(c, _)| c).collect::<String>());
            }
        }
        if path.as_os_str().len() > START_MAX {
            Place::TooLong
        } else if placed {
            Place::At(path, cut)
        } else {
            Place::Unplaced(path)
        }
    }

    /// The start paths of one walking command; none means `.` (REQ-14). `true` when one names a
    /// closed path; a walk finding is only noted.
    fn walk(&self, starts: &[&Word], folder: Option<&Path>) -> bool {
        if starts.is_empty() {
            // `.` in a folder the text does not hold names nothing.
            return folder.is_some_and(|here| self.start(here));
        }
        starts.iter().any(|word| match self.place(word, folder) {
            Place::At(path, _) => self.start(&path),
            Place::Unplaced(text) => self.unplaced(&text),
            Place::Unread => {
                self.note(Class::UnreadWalk);
                false
            }
            Place::TooLong => false,
        })
    }

    /// A relative start path whose folder the text does not hold: only its text is judged, so
    /// it is never taken as outside.
    fn unplaced(&self, text: &Path) -> bool {
        if self.matches(text) {
            return true;
        }
        if self.leads(text) {
            self.note(Class::AncestorWalk);
        }
        false
    }

    /// One placed start path, as written and as its links resolve.
    fn start(&self, written: &Path) -> bool {
        let real = resolve(written, true).unwrap_or_else(|| written.to_path_buf());
        // A start path that holds a whole pattern names a closed path (REQ-15).
        if self.matches(written) || self.matches(&real) {
            return true;
        }
        if self.outside(&real) {
            self.note(Class::OutsideWalk);
        } else if self.leads(written) || self.leads(&real) {
            self.note(Class::AncestorWalk);
        }
        false
    }

    fn note(&self, class: Class) {
        if self.walked.get().is_none() {
            self.walked.set(Some(class));
        }
    }

    /// Whether a resolved path lies outside the session checkout and the temporary roots
    /// (REQ-13, D-8).
    fn outside(&self, real: &Path) -> bool {
        !real.starts_with(&self.checkout)
            && folders_root(real).is_none()
            && !self.temporary().iter().any(|root| real.starts_with(root))
    }

    /// The temporary roots of SPEC-20261123-hook-bash-boundary D-3, the input's `scratchpad_dir`
    /// included, as the boundary builds them; the per-user folder is told by `folders_root`.
    fn temporary(&self) -> &[PathBuf] {
        self.temporary.get_or_init(|| {
            let env = Env {
                project_root: self.project,
                project_dir: None,
                home: None,
                process_cwd: self.process_cwd,
            };
            self.input
                .as_object()
                .map_or_else(Vec::new, |input| World::build(input, &env).roots)
        })
    }

    /// The literal text of one word and the part after its first `=`, with links resolved from
    /// the call's `cwd` and from `folder`, where a literal `cd` led
    /// (SPEC-20261130-forbidden-path-gaps REQ-3). A word with an expansion is not resolved on
    /// disk: its text is not the path the shell will use (REQ-12, D-9).
    fn word(&self, word: &Word, folder: Option<&Path>) -> bool {
        let text = word.text();
        let base = (!word.dynamic).then_some(self.cwd.as_path());
        // @cc:careful: `folder` is a second base, never a replacement for `cwd`: resolving from
        // `folder` alone would drop findings that are reported today (REQ-5, D-1).
        let after = folder.filter(|f| !word.dynamic && *f != self.cwd);
        let named =
            |text: &str| self.names(text, base) || after.is_some_and(|f| self.names(text, Some(f)));
        named(&text) || text.split_once('=').is_some_and(|(_, value)| named(value))
    }

    /// What `words` runs, directly or behind another program: a walking command, and the
    /// commands of a literal `sh -c` string or `eval` argument. Each step reads a shorter slice
    /// and each text lies inside the command, so the work stays within the depth times the
    /// length. An `eval` text moves the shell's folder; any other program keeps its own.
    fn runs(&self, mut words: &[Word], depth: usize, folder: &mut Folder) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let is_runner = |w: &Word| {
            let text = w.text();
            let name = basename(&text);
            name == "eval" || SHELLS.contains(&name)
        };
        let is_walker = |w: &Word| matches!(basename(&w.text()), "find" | "du" | "ls");
        loop {
            let skipped = words
                .iter()
                .take_while(|w| {
                    split_assign(w).is_some()
                        || (!w.dynamic && RESERVED_BEFORE_COMMAND.contains(&w.text().as_str()))
                })
                .count();
            let Some((first, args)) = words[skipped..].split_first() else {
                return false;
            };
            let text = first.text();
            let next = match basename(&text) {
                "eval" => {
                    let literal = args.iter().all(|w| !w.dynamic);
                    let joined = args.iter().map(Word::text).collect::<Vec<_>>().join(" ");
                    return literal && self.script(&joined, depth + 1, folder);
                }
                name if SHELLS.contains(&name) => {
                    return shell_string(args)
                        .is_some_and(|s| self.script(&s, depth + 1, &mut folder.clone()));
                }
                "find" => {
                    return self.walk(&find_starts(args), folder.as_deref())
                        || self.exec_commands(args, depth, folder);
                }
                "du" => {
                    let starts = operands(args, DU_VALUE_LETTERS, DU_VALUE_LONGS);
                    return self.walk(&starts, folder.as_deref());
                }
                "ls" => {
                    return recursive(args)
                        && self.walk(&operands(args, "", &[]), folder.as_deref());
                }
                "env" => Some(env_command(args)),
                // The words after `--` are the command these run.
                "moai" | "moai-cli" => args.iter().position(|w| w.text() == "--").map(|i| i + 1),
                name => match wrap_spec(name).map(|spec| peel(&spec, args)) {
                    Some(Ok(i)) => Some(i),
                    // Options that are not read: the first shell, `eval` or walking command the
                    // words name. `command -v` only names a command, so no walk is looked for.
                    Some(Err(_)) => args
                        .iter()
                        .position(|w| is_runner(w) || (name != "command" && is_walker(w))),
                    None if name == "xargs" => args.iter().position(is_runner),
                    None => None,
                },
            };
            let Some(next) = next else {
                return false;
            };
            words = &args[next.min(args.len())..];
        }
    }

    /// The commands of the `-exec` family of `find`, each up to its `;` or `+`.
    fn exec_commands(&self, args: &[Word], depth: usize, folder: &Folder) -> bool {
        let mut i = 0;
        while i < args.len() {
            let action = matches!(
                args[i].text().as_str(),
                "-exec" | "-execdir" | "-ok" | "-okdir"
            );
            i += 1;
            if action {
                let length = args[i..]
                    .iter()
                    .take_while(|w| !matches!(w.text().as_str(), ";" | "+"))
                    .count();
                if self.runs(&args[i..i + length], depth + 1, &mut folder.clone()) {
                    return true;
                }
                i += length;
            }
        }
        false
    }
}

/// The start paths `find` is given: behind the options in front of them, up to the expression.
/// `-f PATH` (BSD) names one too.
fn find_starts(args: &[Word]) -> Vec<&Word> {
    let mut starts = Vec::new();
    let mut i = 0;
    while let Some(word) = args.get(i) {
        let text = word.text();
        let flags = text
            .strip_prefix('-')
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| "HLPEXdsx".contains(c)));
        if text == "-D" {
            i += 2;
        } else if text == "-f" {
            starts.extend(args.get(i + 1));
            i += 2;
        } else if text == "--" || text.starts_with("-O") || flags {
            i += 1;
        } else {
            break;
        }
    }
    starts.extend(args.iter().skip(i).take_while(|w| {
        let text = w.text();
        w.dynamic || !(text.starts_with('-') || matches!(text.as_str(), "(" | "!" | ","))
    }));
    starts
}

/// The operands of `du` and `ls`: every word that is no option and no value of one. `letters`
/// and `longs` are the options whose value may be the next word.
fn operands<'w>(args: &'w [Word], letters: &str, longs: &[&str]) -> Vec<&'w Word> {
    let mut found = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text();
        if text == "--" && !word.dynamic {
            found.extend(words);
            break;
        }
        if text.len() < 2 || !text.starts_with('-') {
            found.push(word);
            continue;
        }
        let valued = if text.starts_with("--") {
            longs.contains(&text.as_str())
        } else {
            // The value is the next word only when the letter that takes it ends the word.
            text[1..]
                .find(|c| letters.contains(c))
                .is_some_and(|at| at + 2 == text.len())
        };
        // A word with an expansion carries its value with it.
        if valued && !word.dynamic {
            words.next();
        }
    }
    found
}

/// Whether `ls` walks: `--recursive`, or `R` in a short option word, before any `--`.
fn recursive(args: &[Word]) -> bool {
    args.iter()
        .map(Word::text)
        .take_while(|t| t != "--")
        .any(|t| {
            t == "--recursive" || (t.starts_with('-') && !t.starts_with("--") && t.contains('R'))
        })
}

/// Where the command starts in the words after `env`: past its options and assignments.
fn env_command(args: &[Word]) -> usize {
    let mut i = 0;
    while let Some(word) = args.get(i) {
        let text = word.text();
        if matches!(text.as_str(), "-u" | "-C" | "--unset" | "--chdir") {
            i += 2;
        } else if text.starts_with('-') || split_assign(word).is_some() {
            i += 1;
        } else {
            break;
        }
    }
    i
}

/// The `-c` string of a shell started with `args`, when every word up to it is literal.
fn shell_string(args: &[Word]) -> Option<String> {
    let mut command_string = false;
    let mut rest = args.iter();
    while let Some(word) = rest.next() {
        if word.dynamic {
            return None;
        }
        let text = word.text();
        if text == "--" {
            let script = rest.next().filter(|w| command_string && !w.dynamic);
            return script.map(Word::text);
        }
        if text.starts_with("--") {
            if matches!(text.as_str(), "--rcfile" | "--init-file") {
                rest.next();
            }
        } else if text.len() > 1 && text.starts_with(['-', '+']) {
            command_string |= text.starts_with('-') && text.contains('c');
            // `-o` and `-O` take the next word.
            if text.ends_with(['o', 'O']) {
                rest.next();
            }
        } else {
            return command_string.then_some(text);
        }
    }
    None
}
