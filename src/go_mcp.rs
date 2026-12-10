//! The v3 `moai mcp-server` entry in `.mcp.json` and `~/.claude.json`, and the byte-preserving
//! cut that removes it (SPEC-20261210-v3-mcp-entries, step 1).
//!
//! The Go generation left `mcpServers.moai = {"command":"moai","args":["mcp-server"]}` in a
//! project's `.mcp.json` and, when the user picked the user scope, in `~/.claude.json`. The
//! v4 binary has no `mcp-server` command, so that entry can only fail to start.
//!
//! This step holds the pure part, which reads and writes nothing:
//!
//! - [`is_v3_shape`] recognises exactly the value the Go tool wrote;
//! - `cut_member` removes one member of a nested object by its byte range, so every other byte
//!   of the file (indentation, line endings, the other servers) stays as it was; the repository
//!   has no such cut, and re-encoding the file (as `go_settings_clean` does) would rewrite them;
//! - `proven` accepts a cut only when the result, parsed again, is the original value minus that
//!   one member and no object repeats a key.
//!
//! A file the scanner does not fully understand (a comment, a BOM, trailing bytes, an unclosed
//! object, nesting beyond [`MAX_DEPTH`]) is refused with `None`, never guessed at.

// Nothing outside the tests calls the cut and the proof yet; step 2 (plan, apply, revert) does.
#![allow(dead_code)] // removed in step 2

use serde_json::Value;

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
}
