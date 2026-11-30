//! SPEC-20261130-forbidden-path-hook: the path judgment of `tool-preflight`. It matches the
//! `forbidden_paths` patterns of the project profile against the paths a `Read`, `Grep`, `Glob`
//! or `Bash` call names as text. Bash text is split by the lexer of [`crate::hook_bash_boundary`]
//! and read behind the wrappers of its table (D-2); its judgments are not used here.
//!
//! Not read: the value of an expansion (a word that holds one is matched as its literal text
//! only), what a shell glob or brace list expands to, here-documents and here-strings, a script
//! file, and a path inside a longer word such as interpreter code.
//!
//! It reads the file system (the profile, the checkout and links) and nothing else: no process,
//! no network, no environment variable and no write (REQ-20). The caller passes in what it needs
//! and writes the log lines.

use crate::hook_bash_boundary::{
    basename, lex, peel, split_assign, wrap_spec, Cmd, Item, Word, MAX_BYTES, MAX_DEPTH,
    RESERVED_BEFORE_COMMAND, SHELLS,
};
use crate::profile::{ForbiddenPaths, FORBIDDEN_PATHS_MODES};
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The deny of a call that names a closed path (REQ-16, D-6): fixed text, no byte of the
/// command, a path or a pattern.
pub const FORBIDDEN_PATH: &str = "moai-paths/forbidden-path: this call names a path that this project closes to tool calls (forbidden_paths in its MoAI project profile). Run it again without that path, and name only the paths the work needs.";

/// The fixed reason of the `config_error` line a list that is not valid leaves (REQ-5).
pub const BAD_LIST: &str = "forbidden_paths in the project profile is not a valid list";

/// The rule a `would_block` line names (REQ-17).
pub const RULE: &str = "forbidden_paths";

/// What a call was found to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// It names a path a pattern matches.
    ForbiddenPath,
}

impl Class {
    pub fn word(self) -> &'static str {
        match self {
            Class::ForbiddenPath => "forbidden-path",
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            Class::ForbiddenPath => FORBIDDEN_PATH,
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
        Ok(list) if valid(&list) => Listed::List(list),
        _ => Listed::Invalid,
    }
}

/// Whether a finding is refused; any other mode, and no mode, only records it (REQ-17).
pub fn enforced(list: &ForbiddenPaths) -> bool {
    list.mode.as_deref() == Some("enforce")
}

// @cc:careful: these are the REQ-2 rules of `validate_forbidden_paths` in `src/profile.rs`, which
// is private; a rule changed there is changed here too.
fn valid(list: &ForbiddenPaths) -> bool {
    let pattern_ok = |p: &String| {
        !p.is_empty()
            && p.chars().count() <= 512
            && !p.starts_with(['/', '~', '!'])
            && !p.contains("**")
            && !p.split('/').any(|segment| segment == "..")
            && !p.chars().any(char::is_control)
    };
    let mode = list.mode.as_deref();
    (1..=64).contains(&list.patterns.len())
        && mode.is_none_or(|m| FORBIDDEN_PATHS_MODES.contains(&m))
        && list.patterns.iter().all(pattern_ok)
}

/// The finding of one hook input, or `None`. `project` is the folder the list was read from and
/// `process_cwd` the hook's working folder, used when the input has no absolute `cwd`.
pub fn judge(
    input: &Value,
    list: &ForbiddenPaths,
    project: &Path,
    process_cwd: &Path,
) -> Option<Class> {
    let tool = input["tool_name"].as_str()?;
    let judge = Judge::new(input, list, project, process_cwd);
    let found = if tool == "Bash" {
        let command = input["tool_input"]["command"].as_str()?;
        command.len() <= MAX_BYTES && judge.script(command, 0)
    } else {
        judge.fields(tool, &input["tool_input"])
    };
    found.then_some(Class::ForbiddenPath)
}

/// A pattern as its `/`-separated segments.
type Pattern = Vec<Vec<char>>;

struct Judge {
    patterns: Vec<Pattern>,
    /// The folder relative paths of the call are resolved against.
    cwd: PathBuf,
    /// The session checkout, links resolved (REQ-7).
    checkout: PathBuf,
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

impl Judge {
    fn new(input: &Value, list: &ForbiddenPaths, project: &Path, process_cwd: &Path) -> Judge {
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
        }
    }

    /// Whether the segments of `path` hold a pattern: below the checkout for an absolute path
    /// inside it, all of them otherwise (REQ-6, REQ-7).
    fn matches(&self, path: &Path) -> bool {
        let judged = if path.is_absolute() {
            below_checkout(path, &self.checkout).unwrap_or(path)
        } else {
            path
        };
        let names = segments(&judged.to_string_lossy());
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
            || glob.is_some_and(|g| self.names(g, Some(&base)))
    }

    /// The commands of one shell text. A text that cannot be split, or lies deeper than the
    /// boundary reads, gives no finding (REQ-11).
    fn script(&self, source: &str, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let script = lex(source);
        !script.unsupported
            && script
                .items
                .iter()
                .any(|item| matches!(item, Item::Cmd(cmd) if self.command(cmd, depth)))
    }

    /// One command: its words and redirection targets, the commands of its substitutions and of
    /// a shell string it runs (REQ-10).
    fn command(&self, cmd: &Cmd, depth: usize) -> bool {
        let named = cmd.words.iter().chain(&cmd.redirs);
        named.clone().any(|w| self.word(w))
            || named
                .chain(&cmd.herestr)
                .flat_map(|w| &w.subs)
                .any(|sub| self.script(sub, depth + 1))
            || self.runs(&cmd.words, depth)
    }

    /// The literal text of one word and the part after its first `=`. A word with an expansion
    /// is not resolved on disk: its text is not the path the shell will use (REQ-12, D-9).
    fn word(&self, word: &Word) -> bool {
        let text = word.text();
        let base = (!word.dynamic).then_some(self.cwd.as_path());
        self.names(&text, base)
            || text
                .split_once('=')
                .is_some_and(|(_, value)| self.names(value, base))
    }

    /// The commands of a literal `sh -c` string or `eval` argument that `words` runs, directly or
    /// behind another program. Each step reads a shorter slice and each text lies inside the
    /// command, so the work stays within the depth times the length.
    fn runs(&self, mut words: &[Word], depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let is_runner = |w: &Word| {
            let text = w.text();
            let name = basename(&text);
            name == "eval" || SHELLS.contains(&name)
        };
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
                    return literal && self.script(&joined, depth + 1);
                }
                name if SHELLS.contains(&name) => {
                    return shell_string(args).is_some_and(|s| self.script(&s, depth + 1));
                }
                "find" => return self.exec_commands(args, depth),
                "env" => Some(env_command(args)),
                // The words after `--` are the command these run.
                "moai" | "moai-cli" => args.iter().position(|w| w.text() == "--").map(|i| i + 1),
                name => match wrap_spec(name).map(|spec| peel(&spec, args)) {
                    Some(Ok(i)) => Some(i),
                    // Options that are not read: the first shell or `eval` the words name.
                    Some(Err(_)) => args.iter().position(is_runner),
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
    fn exec_commands(&self, args: &[Word], depth: usize) -> bool {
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
                if self.runs(&args[i..i + length], depth + 1) {
                    return true;
                }
                i += length;
            }
        }
        false
    }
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
