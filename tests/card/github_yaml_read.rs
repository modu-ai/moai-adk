//! A line-based reader for the YAML shapes the checked GitHub settings, templates and workflows
//! use, without a YAML crate: block mappings and `- ` sequences, `[a, b]`, `{}`, plain,
//! single-quoted (also over several lines) and double-quoted scalars, `|`, `>-` and comments.
//! It is stricter than YAML on purpose: any other shape fails and the message names the line, so
//! a file is never judged from a misread.

/// A read value. Mappings keep the order of the file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Yaml {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Seq(Vec<Yaml>),
    Map(Vec<(String, Yaml)>),
}

impl Yaml {
    pub(crate) fn get(&self, key: &str) -> Option<&Yaml> {
        self.map()?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub(crate) fn str(&self) -> Option<&str> {
        match self {
            Yaml::Str(s) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn seq(&self) -> Option<&[Yaml]> {
        match self {
            Yaml::Seq(items) => Some(items),
            _ => None,
        }
    }

    pub(crate) fn map(&self) -> Option<&[(String, Yaml)]> {
        match self {
            Yaml::Map(entries) => Some(entries),
            _ => None,
        }
    }
}

/// The value of one document, or the first line that is not of a known shape.
pub(crate) fn read(text: &str) -> Result<Yaml, String> {
    let mut reader = Reader {
        lines: text.lines().map(str::to_string).collect(),
        at: 0,
    };
    let Some((first, indent, _)) = reader.peek()? else {
        return Ok(Yaml::Null);
    };
    if indent != 0 {
        return Err(fail(first, "the document starts indented"));
    }
    let value = reader.block(0)?;
    match reader.peek()? {
        None => Ok(value),
        Some((at, _, _)) => Err(fail(at, "a line outside the document structure")),
    }
}

fn fail(index: usize, what: &str) -> String {
    format!("line {}: {what}", index + 1)
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_item(content: &str) -> bool {
    content == "-" || content.starts_with("- ")
}

/// `key: rest` or `key:`; `None` for anything else, such as the scalar `type:fix`.
fn split_key(content: &str) -> Option<(&str, &str)> {
    let colon = content
        .char_indices()
        .find(|&(at, c)| c == ':' && matches!(content[at + 1..].chars().next(), None | Some(' ')))?
        .0;
    let key = &content[..colon];
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
    if key.is_empty() || key.starts_with('-') || !key.chars().all(plain) {
        return None;
    }
    Some((key, content[colon + 1..].trim()))
}

/// What may follow a closed quoted or flow value: nothing, or a comment after a space.
fn only_comment(rest: &str) -> bool {
    rest.trim().is_empty() || (rest.starts_with(' ') && rest.trim_start().starts_with('#'))
}

fn before_comment(value: &str) -> &str {
    value.find(" #").map_or(value, |at| &value[..at]).trim_end()
}

/// The type of a plain scalar. Words and numbers that YAML versions read differently are refused.
fn plain(value: &str, index: usize) -> Result<Yaml, String> {
    if value.contains(": ") || value.ends_with(':') {
        return Err(fail(index, "`: ` inside a plain value"));
    }
    let first = value.chars().next();
    if matches!(
        first,
        Some('&' | '*' | '!' | '%' | '@' | '`' | '?' | ',' | ']' | '}' | '[' | '{' | '|' | '>')
    ) || value.starts_with("- ")
        || value.starts_with(": ")
    {
        return Err(fail(index, "an unsupported value shape"));
    }
    match value {
        "" | "~" | "null" | "Null" | "NULL" => return Ok(Yaml::Null),
        "true" => return Ok(Yaml::Bool(true)),
        "false" => return Ok(Yaml::Bool(false)),
        "True" | "TRUE" | "False" | "FALSE" | "yes" | "Yes" | "YES" | "no" | "No" | "NO" | "on"
        | "On" | "ON" | "off" | "Off" | "OFF" => {
            return Err(fail(index, "an ambiguous boolean word"));
        }
        _ => {}
    }
    let digits = value.strip_prefix(['-', '+']).unwrap_or(value);
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if all_digits(digits) {
        if digits.len() > 1 && digits.starts_with('0') {
            return Err(fail(index, "a number with a leading zero"));
        }
        return value
            .parse()
            .map(Yaml::Int)
            .map_err(|_| fail(index, "a number out of range"));
    }
    if let Some((whole, fraction)) = digits.split_once('.') {
        if all_digits(whole) && (fraction.is_empty() || all_digits(fraction)) {
            return Err(fail(index, "an unquoted decimal number"));
        }
    }
    Ok(Yaml::Str(value.to_string()))
}

/// The text up to the closing `'` (with `''` read as `'`) and what follows it, if it closes here.
fn single_segment(segment: &str) -> (String, Option<&str>) {
    let mut out = String::new();
    let mut chars = segment.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if c != '\'' {
            out.push(c);
        } else if chars.peek().is_some_and(|&(_, next)| next == '\'') {
            out.push('\'');
            chars.next();
        } else {
            return (out, Some(&segment[at + 1..]));
        }
    }
    (out, None)
}

/// A double-quoted scalar after its opening quote: the value and what follows the closing quote.
fn double_quoted(body: &str, index: usize) -> Result<(String, &str), String> {
    let mut out = String::new();
    let mut chars = body.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Ok((out, &body[at + 1..])),
            '\\' => match chars.next().map(|(_, e)| e) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                _ => return Err(fail(index, "an unknown escape")),
            },
            other => out.push(other),
        }
    }
    Err(fail(
        index,
        "a double-quoted value that does not close on its line",
    ))
}

/// The items of a one-line `[…]` after its `[`: plain or quoted scalars, no nesting.
fn flow_sequence(body: &str, index: usize) -> Result<Yaml, String> {
    let mut items = Vec::new();
    let mut rest = body.trim_start();
    if let Some(after) = rest.strip_prefix(']') {
        return closed(Yaml::Seq(items), after, index);
    }
    loop {
        let (item, after) = if let Some(quoted) = rest.strip_prefix('"') {
            let (value, after) = double_quoted(quoted, index)?;
            (Yaml::Str(value), after)
        } else if let Some(quoted) = rest.strip_prefix('\'') {
            let (value, after) = single_segment(quoted);
            let after = after.ok_or_else(|| fail(index, "an unterminated quote"))?;
            (Yaml::Str(value), after)
        } else {
            let end = rest
                .find([',', ']'])
                .ok_or_else(|| fail(index, "a `[` list that does not close on its line"))?;
            let word = rest[..end].trim();
            if word.is_empty() || word.contains(['[', '{', '}', '#', '"', '\'']) {
                return Err(fail(index, "an unsupported list item"));
            }
            (plain(word, index)?, &rest[end..])
        };
        items.push(item);
        let after = after.trim_start();
        if let Some(next) = after.strip_prefix(',') {
            rest = next.trim_start();
        } else if let Some(tail) = after.strip_prefix(']') {
            return closed(Yaml::Seq(items), tail, index);
        } else {
            return Err(fail(index, "a `[` list that does not close on its line"));
        }
    }
}

fn closed(value: Yaml, rest: &str, index: usize) -> Result<Yaml, String> {
    if only_comment(rest) {
        Ok(value)
    } else {
        Err(fail(index, "text after a closed value"))
    }
}

struct Reader {
    lines: Vec<String>,
    at: usize,
}

impl Reader {
    /// The next line that is neither blank nor a comment: its index, indent and content.
    fn peek(&self) -> Result<Option<(usize, usize, String)>, String> {
        for (index, line) in self.lines.iter().enumerate().skip(self.at) {
            let content = line.trim();
            if content.is_empty() || content.starts_with('#') {
                continue;
            }
            if line.contains('\t') {
                return Err(fail(index, "a tab"));
            }
            return Ok(Some((index, indent_of(line), content.to_string())));
        }
        Ok(None)
    }

    fn block(&mut self, indent: usize) -> Result<Yaml, String> {
        match self.peek()? {
            Some((_, _, content)) if is_item(&content) => self.sequence(indent),
            _ => self.mapping(indent),
        }
    }

    fn mapping(&mut self, indent: usize) -> Result<Yaml, String> {
        let mut entries: Vec<(String, Yaml)> = Vec::new();
        while let Some((index, found, content)) = self.peek()? {
            if found < indent || (found == indent && is_item(&content)) {
                break;
            }
            if found > indent {
                return Err(fail(index, "unexpected indentation"));
            }
            let (key, rest) =
                split_key(&content).ok_or_else(|| fail(index, "expected `key:` or `- `"))?;
            if entries.iter().any(|(k, _)| k == key) {
                return Err(fail(index, "a repeated key"));
            }
            self.at = index + 1;
            let value = if rest.is_empty() || rest.starts_with('#') {
                self.nested(indent)?
            } else {
                self.value(rest, indent, index)?
            };
            entries.push((key.to_string(), value));
        }
        Ok(Yaml::Map(entries))
    }

    /// The value of a `key:` with nothing after it: a deeper block, a sequence at the key's own
    /// indent, or null.
    fn nested(&mut self, indent: usize) -> Result<Yaml, String> {
        match self.peek()? {
            Some((_, found, _)) if found > indent => self.block(found),
            Some((_, found, content)) if found == indent && is_item(&content) => {
                self.sequence(indent)
            }
            _ => Ok(Yaml::Null),
        }
    }

    fn sequence(&mut self, indent: usize) -> Result<Yaml, String> {
        let mut items = Vec::new();
        while let Some((index, found, content)) = self.peek()? {
            if found < indent || (found == indent && !is_item(&content)) {
                break;
            }
            if found > indent {
                return Err(fail(index, "unexpected indentation"));
            }
            let item = content
                .strip_prefix("- ")
                .filter(|item| !item.starts_with(' ') && !is_item(item))
                .ok_or_else(|| fail(index, "an unsupported sequence item"))?;
            if split_key(item).is_some() {
                // `- key: …` opens a mapping two columns in: read the line as its first entry.
                self.lines[index] = format!("{}{item}", " ".repeat(indent + 2));
                self.at = index;
                items.push(self.mapping(indent + 2)?);
            } else {
                self.at = index + 1;
                items.push(self.value(item, indent, index)?);
            }
        }
        Ok(Yaml::Seq(items))
    }

    /// The value that starts at `rest` on line `index`, inside a node at `indent`.
    fn value(&mut self, rest: &str, indent: usize, index: usize) -> Result<Yaml, String> {
        if let Some(body) = rest.strip_prefix('\'') {
            return self.single_quoted(body, indent, index);
        }
        if let Some(body) = rest.strip_prefix('"') {
            let (value, after) = double_quoted(body, index)?;
            return closed(Yaml::Str(value), after, index);
        }
        if let Some(body) = rest.strip_prefix('[') {
            return flow_sequence(body, index);
        }
        if let Some(after) = rest.strip_prefix("{}") {
            return closed(Yaml::Map(Vec::new()), after, index);
        }
        match before_comment(rest) {
            "|" => self.block_scalar(indent, false),
            ">-" => self.block_scalar(indent, true),
            value => plain(value, index),
        }
    }

    /// A single-quoted scalar, folded over lines as YAML folds it: one line break is a space,
    /// each empty line a newline.
    fn single_quoted(&mut self, body: &str, indent: usize, index: usize) -> Result<Yaml, String> {
        let (mut text, after) = single_segment(body);
        let mut after = after.map(str::to_string);
        let mut empty = 0;
        while after.is_none() {
            let line = self
                .lines
                .get(self.at)
                .ok_or_else(|| fail(index, "an unterminated quote"))?;
            let at = self.at;
            self.at += 1;
            if line.trim().is_empty() {
                empty += 1;
                continue;
            }
            if indent_of(line) <= indent {
                return Err(fail(at, "a quoted line that is not indented"));
            }
            let (segment, rest) = single_segment(line.trim_start());
            text.truncate(text.trim_end().len());
            if empty == 0 {
                text.push(' ');
            } else {
                text.push_str(&"\n".repeat(empty));
            }
            empty = 0;
            text.push_str(&segment);
            after = rest.map(str::to_string);
        }
        closed(Yaml::Str(text), &after.unwrap_or_default(), index)
    }

    /// `|` (kept lines, one final newline) or `>-` (lines joined by a space, no final newline).
    fn block_scalar(&mut self, indent: usize, folded: bool) -> Result<Yaml, String> {
        let mut block = None;
        let mut lines: Vec<String> = Vec::new();
        while let Some(line) = self.lines.get(self.at) {
            if line.trim().is_empty() {
                let kept = block.and_then(|b| line.get(b..)).unwrap_or("");
                lines.push(kept.to_string());
                self.at += 1;
                continue;
            }
            let found = indent_of(line);
            if found <= indent {
                break;
            }
            let block = *block.get_or_insert(found);
            if found < block {
                if line.trim_start().starts_with('#') {
                    break;
                }
                return Err(fail(self.at, "a block line left of the block"));
            }
            if folded && found > block {
                return Err(fail(self.at, "a more indented line in a folded block"));
            }
            lines.push(line[block..].to_string());
            self.at += 1;
        }
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        if !folded {
            let mut text = lines.join("\n");
            if !lines.is_empty() {
                text.push('\n');
            }
            return Ok(Yaml::Str(text));
        }
        let mut text = String::new();
        let mut empty = 0;
        let mut started = false;
        for line in &lines {
            if line.is_empty() {
                empty += 1;
                continue;
            }
            if empty > 0 {
                text.push_str(&"\n".repeat(empty));
            } else if started {
                text.push(' ');
            }
            empty = 0;
            started = true;
            text.push_str(line);
        }
        Ok(Yaml::Str(text))
    }
}

fn s(text: &str) -> Yaml {
    Yaml::Str(text.to_string())
}

fn map(entries: &[(&str, Yaml)]) -> Yaml {
    Yaml::Map(
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    )
}

#[test]
fn mappings_and_sequences_nest_by_indentation() {
    let text = "# head\n\
                name: form # trailing\n\
                labels:\n\
                - type:fix\n\
                body:\n\
                - type: input\n  \
                  attributes:\n    \
                    options:\n    \
                    - one\n\
                # between items\n    \
                    - good first issue\n\
                - type: textarea\n\
                links:\n  \
                  - name: docs\n    \
                    url: https://example.invalid/#readme\n\
                empty:\n\
                last: 1\n";
    let value = read(text).unwrap();
    assert_eq!(
        value,
        map(&[
            ("name", s("form")),
            ("labels", Yaml::Seq(vec![s("type:fix")])),
            (
                "body",
                Yaml::Seq(vec![
                    map(&[
                        ("type", s("input")),
                        (
                            "attributes",
                            map(&[("options", Yaml::Seq(vec![s("one"), s("good first issue")]))])
                        ),
                    ]),
                    map(&[("type", s("textarea"))]),
                ])
            ),
            (
                "links",
                Yaml::Seq(vec![map(&[
                    ("name", s("docs")),
                    ("url", s("https://example.invalid/#readme")),
                ])])
            ),
            ("empty", Yaml::Null),
            ("last", Yaml::Int(1)),
        ])
    );
    let keys: Vec<&str> = value
        .map()
        .unwrap()
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(keys, ["name", "labels", "body", "links", "empty", "last"]);
    assert_eq!(value.get("name").and_then(Yaml::str), Some("form"));
    assert_eq!(
        value.get("body").and_then(Yaml::seq).map(<[Yaml]>::len),
        Some(2)
    );
    assert_eq!(value.get("absent"), None);
    assert_eq!(read("# only a comment\n\n").unwrap(), Yaml::Null);
}

#[test]
fn plain_scalars_are_typed_and_quoted_ones_are_text() {
    let text = "a: true\nb: false\nc: 'true'\nd: \"1\"\ne: 30\nf: ~\ng: 5319e7\n\
                h: v2026.11.0\ni: ${{ github.token }}\nj: actions/checkout@0123abc # v7.0.1\n";
    assert_eq!(
        read(text).unwrap(),
        map(&[
            ("a", Yaml::Bool(true)),
            ("b", Yaml::Bool(false)),
            ("c", s("true")),
            ("d", s("1")),
            ("e", Yaml::Int(30)),
            ("f", Yaml::Null),
            ("g", s("5319e7")),
            ("h", s("v2026.11.0")),
            ("i", s("${{ github.token }}")),
            ("j", s("actions/checkout@0123abc")),
        ])
    );
}

#[test]
fn single_quoted_scalars_fold_over_lines() {
    let text = "v: 'first line\n\n\n  second `x: y` # kept\n  third it''s\n\n  - [ ] last'\nw: 1\n";
    assert_eq!(
        read(text).unwrap(),
        map(&[
            (
                "v",
                s("first line\n\nsecond `x: y` # kept third it's\n- [ ] last")
            ),
            ("w", Yaml::Int(1)),
        ])
    );
}

#[test]
fn double_quoted_scalars_read_their_escapes() {
    let text = "v: \"- a: HOLD\\n  - b \\\"q\\\" \\\\ # kept\" # gone\n";
    assert_eq!(
        read(text).unwrap(),
        map(&[("v", s("- a: HOLD\n  - b \"q\" \\ # kept"))])
    );
}

#[test]
fn block_scalars_keep_their_content() {
    let text = "steps:\n  - run: |\n      # not a comment\n      if x; then\n        y\n\n      fi\n\n    group: >-\n      ${{ a\n      && b }}\n\n      c\n    next: 1\n";
    assert_eq!(
        read(text).unwrap(),
        map(&[(
            "steps",
            Yaml::Seq(vec![map(&[
                ("run", s("# not a comment\nif x; then\n  y\n\nfi\n")),
                ("group", s("${{ a && b }}\nc")),
                ("next", Yaml::Int(1)),
            ])])
        )])
    );
}

#[test]
fn flow_collections_are_read() {
    let text = "a: [x, 'y/**', \"z, ]\", 3] # c\nb: []\nc: {}\n";
    assert_eq!(
        read(text).unwrap(),
        map(&[
            (
                "a",
                Yaml::Seq(vec![s("x"), s("y/**"), s("z, ]"), Yaml::Int(3)])
            ),
            ("b", Yaml::Seq(Vec::new())),
            ("c", Yaml::Map(Vec::new())),
        ])
    );
}

#[test]
fn unknown_shapes_fail_and_name_the_line() {
    for (text, line) in [
        ("a: 1\n\tb: 2\n", 2),
        ("---\na: 1\n", 1),
        ("a: &x 1\n", 1),
        ("a: 1\nb: *x\n", 2),
        ("a: !tag x\n", 1),
        ("<<: x\n", 1),
        ("? a\n", 1),
        ("a: {b: 1}\n", 1),
        ("a: [[b]]\n", 1),
        ("a: [b,\n  c]\n", 1),
        ("a: [b,]\n", 1),
        ("a: [b] c\n", 1),
        ("a: 'open\n", 1),
        ("a: 'open\nb: 1'\n", 2),
        ("a: 'x' y\n", 1),
        ("a: \"open\n  closed\"\n", 1),
        ("a: \"\\x41\"\n", 1),
        ("a: |-\n  x\n", 1),
        ("a: >\n  x\n", 1),
        ("a: |\n    x\n  y\n", 3),
        ("a: >-\n  x\n    y\n", 3),
        ("a: first\n  second\n", 2),
        ("a: b: c\n", 1),
        ("a: yes\n", 1),
        ("a: 3.12\n", 1),
        ("a: 007700\n", 1),
        ("a: 1\na: 2\n", 2),
        ("a: 1\n- b\n", 2),
        ("a:\n  - b\n  c: 1\n", 3),
        ("- - a\n", 1),
        ("-\n  a: 1\n", 1),
        ("  a: 1\n", 1),
        ("a: 1\njust words\n", 2),
    ] {
        match read(text) {
            Ok(value) => panic!("{text:?} was read as {value:?}"),
            Err(error) => assert!(
                error.starts_with(&format!("line {line}: ")),
                "{text:?}: {error}"
            ),
        }
    }
}
