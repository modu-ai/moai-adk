//! One pass over each test body for every text the selection rules ask about
//! (SPEC-20261222-selection-single-pass REQ-3 to REQ-5): an Aho-Corasick automaton built with the
//! standard library alone, then lookups. A needle outside the set is searched in place and
//! counted, so the set decides the speed of a selection and never its answer.

use super::{TestFile, EVERY_SOURCE_LINE, WHEN_CHANGED};
use std::collections::{BTreeMap, BTreeSet};

/// The work a selection does, counted in test builds so that a repeated search shows.
#[derive(Clone, Copy)]
enum Work {
    /// A body walked by the automaton.
    Scanned,
    /// A body searched in place for a needle outside the set.
    Direct,
    /// The marker lines of a body read.
    Parsed,
    /// A body's text handed to a line or boundary check.
    Handed,
}

#[cfg(test)]
thread_local! {
    static COUNTS: std::cell::Cell<[usize; 4]> = const { std::cell::Cell::new([0; 4]) };
}

fn tally(work: Work) {
    #[cfg(test)]
    COUNTS.with(|counts| {
        let mut now = counts.get();
        now[work as usize] += 1;
        counts.set(now);
    });
    #[cfg(not(test))]
    let _ = work;
}

/// The marker for "no child" while the trie is built, and for "no needle" at a state.
const NONE: u32 = u32::MAX;

/// A full transition table over byte classes: one step per byte of a body.
struct Automaton {
    /// The class of each byte; `0` for a byte no needle holds.
    class: [usize; 256],
    width: usize,
    /// `state * width + class` to the next state; state `0` is the root.
    next: Vec<u32>,
    /// The needle that ends at each state, or [`NONE`].
    ends: Vec<u32>,
    /// The nearest state whose path is a proper suffix of this one and ends a needle; `0` none.
    link: Vec<u32>,
    /// Whether the state or its suffix chain ends a needle.
    reports: Vec<bool>,
}

impl Automaton {
    /// `needles` holds no empty text; the position of a needle is its id.
    fn new(needles: &[&str]) -> Automaton {
        let mut class = [0usize; 256];
        let mut width = 1;
        for byte in needles.iter().flat_map(|n| n.bytes()) {
            if class[usize::from(byte)] == 0 {
                class[usize::from(byte)] = width;
                width += 1;
            }
        }
        let mut next = vec![NONE; width];
        let mut ends = vec![NONE];
        for (id, needle) in needles.iter().enumerate() {
            let mut state = 0;
            for byte in needle.bytes() {
                let slot = state * width + class[usize::from(byte)];
                if next[slot] == NONE {
                    next[slot] = ends.len() as u32;
                    ends.push(NONE);
                    next.resize(ends.len() * width, NONE);
                }
                state = next[slot] as usize;
            }
            ends[state] = id as u32;
        }
        // Breadth first: a state's suffix state is shorter, so its row is complete already.
        let mut fail = vec![0u32; ends.len()];
        let mut link = vec![0u32; ends.len()];
        let mut reports = vec![false; ends.len()];
        let mut queue = std::collections::VecDeque::new();
        for child in next.iter_mut().take(width) {
            if *child == NONE {
                *child = 0;
            } else {
                queue.push_back(*child as usize);
            }
        }
        while let Some(state) = queue.pop_front() {
            let suffix = fail[state] as usize;
            link[state] = if suffix != 0 && ends[suffix] != NONE {
                suffix as u32
            } else {
                link[suffix]
            };
            reports[state] = ends[state] != NONE || link[state] != 0;
            for c in 0..width {
                let slot = state * width + c;
                let via_suffix = next[suffix * width + c];
                if next[slot] == NONE {
                    next[slot] = via_suffix;
                } else {
                    fail[next[slot] as usize] = via_suffix;
                    queue.push_back(next[slot] as usize);
                }
            }
        }
        Automaton {
            class,
            width,
            next,
            ends,
            link,
            reports,
        }
    }

    /// Sets in `hits` the bit of every needle `text` holds. `seen` marks the states already
    /// reported for this body with `stamp`, so a frequent needle is recorded once.
    fn scan(&self, text: &str, stamp: usize, seen: &mut [usize], hits: &mut [u64]) {
        tally(Work::Scanned);
        let bytes = text.as_bytes();
        let (mut state, mut at) = (0usize, 0usize);
        // An index loop: a debug build calls an iterator once per byte.
        while at < bytes.len() {
            state = self.next[state * self.width + self.class[bytes[at] as usize]] as usize;
            if self.reports[state] && seen[state] != stamp {
                let mut end = state;
                while end != 0 && seen[end] != stamp {
                    seen[end] = stamp;
                    let id = self.ends[end];
                    if id != NONE {
                        hits[id as usize / 64] |= 1 << (id % 64);
                    }
                    end = self.link[end] as usize;
                }
            }
            at += 1;
        }
    }
}

/// A needle resolved once, asked of many bodies.
pub(super) struct Needle<'n> {
    text: &'n str,
    id: Option<usize>,
}

/// The marker lines of one body.
#[derive(Default)]
struct Marks<'a> {
    every_source: bool,
    declared: BTreeSet<&'a str>,
}

/// The bodies of one selection call and what each holds.
pub(super) struct Found<'a> {
    tests: &'a [TestFile],
    ids: BTreeMap<String, usize>,
    /// The `u64` words of one body's row in `hits`.
    words: usize,
    hits: Vec<u64>,
    marks: Vec<Marks<'a>>,
}

impl<'a> Found<'a> {
    /// Walks every body once for `needles` and the two marker lines, and reads each body's
    /// markers once.
    pub(super) fn new(tests: &'a [TestFile], needles: &BTreeSet<String>) -> Found<'a> {
        let mut all: BTreeSet<&str> = needles.iter().map(String::as_str).collect();
        all.extend([EVERY_SOURCE_LINE, WHEN_CHANGED]);
        // Every text holds the empty needle; the automaton takes the others.
        let empty = all.remove("");
        let mut list: Vec<&str> = all.into_iter().collect();
        let automaton = Automaton::new(&list);
        let mut ids: BTreeMap<String, usize> = list
            .iter()
            .enumerate()
            .map(|(id, n)| (n.to_string(), id))
            .collect();
        if empty {
            ids.insert(String::new(), list.len());
            list.push("");
        }
        let words = list.len().div_ceil(64);
        let mut hits = vec![0u64; words * tests.len()];
        let mut seen = vec![0usize; automaton.ends.len()];
        for (row, test) in tests.iter().enumerate() {
            let bits = &mut hits[row * words..(row + 1) * words];
            automaton.scan(&test.text, row + 1, &mut seen, bits);
            if empty {
                let id = list.len() - 1;
                bits[id / 64] |= 1 << (id % 64);
            }
        }
        let mut found = Found {
            tests,
            ids,
            words,
            hits,
            marks: Vec::new(),
        };
        let every = found.needle(EVERY_SOURCE_LINE);
        let when = found.needle(WHEN_CHANGED);
        let marks: Vec<Marks<'a>> = found
            .bodies()
            .map(|body| {
                tally(Work::Parsed);
                let text = body.file.text.as_str();
                Marks {
                    every_source: body.has(&every) && text.lines().any(|l| l == EVERY_SOURCE_LINE),
                    declared: if body.has(&when) {
                        text.lines()
                            .filter_map(|l| l.strip_prefix(WHEN_CHANGED))
                            .collect()
                    } else {
                        BTreeSet::new()
                    },
                }
            })
            .collect();
        found.marks = marks;
        found
    }

    /// The files the bodies were read from, in the order of [`Found::bodies`].
    pub(super) fn tests(&self) -> &'a [TestFile] {
        self.tests
    }

    pub(super) fn needle<'n>(&self, text: &'n str) -> Needle<'n> {
        Needle {
            text,
            id: self.ids.get(text).copied(),
        }
    }

    pub(super) fn bodies(&self) -> impl Iterator<Item = Body<'_, 'a>> {
        self.tests.iter().enumerate().map(move |(row, file)| Body {
            found: self,
            row,
            file,
        })
    }
}

/// One test file and what the pass found in it.
pub(super) struct Body<'f, 'a> {
    found: &'f Found<'a>,
    row: usize,
    /// The file's facts: its name, modules and area. Its text is asked through this type.
    pub(super) file: &'a TestFile,
}

impl<'a> Body<'_, 'a> {
    /// Whether the text holds the needle.
    pub(super) fn has(&self, needle: &Needle<'_>) -> bool {
        match needle.id {
            Some(id) => {
                self.found.hits[self.row * self.found.words + id / 64] >> (id % 64) & 1 == 1
            }
            None => {
                tally(Work::Direct);
                self.file.text.contains(needle.text)
            }
        }
    }

    /// The text for a line or boundary check, only when the lookups before it hold.
    pub(super) fn text_if(&self, holds: bool) -> Option<&'a str> {
        holds.then(|| {
            tally(Work::Handed);
            self.file.text.as_str()
        })
    }

    /// Whether a whole line of the text is the every-source-change marker.
    pub(super) fn marked_every_source(&self) -> bool {
        self.found
            .marks
            .get(self.row)
            .is_some_and(|m| m.every_source)
    }

    /// Whether a whole when-changed line of the text names `path`.
    pub(super) fn declares(&self, path: &str) -> bool {
        self.found
            .marks
            .get(self.row)
            .is_some_and(|m| m.declared.contains(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, text: &str) -> TestFile {
        TestFile {
            name: name.to_string(),
            text: text.to_string(),
            ..TestFile::default()
        }
    }

    fn set(needles: &[&str]) -> BTreeSet<String> {
        needles.iter().map(|n| n.to_string()).collect()
    }

    fn agrees(texts: &[&str], needles: &[&str]) {
        let tests: Vec<TestFile> = texts.iter().map(|t| file("t", t)).collect();
        let found = Found::new(&tests, &set(needles));
        for (body, text) in found.bodies().zip(texts) {
            for needle in needles {
                assert_eq!(
                    body.has(&found.needle(needle)),
                    text.contains(needle),
                    "needle {needle:?} in {text:?}"
                );
            }
        }
    }

    /// AC-1: the pass answers as `str::contains`, on hand-picked edges and on 10,000 seeded
    /// cases over a small alphabet.
    #[test]
    fn needles_answer_the_same_as_str_contains() {
        let texts = [
            "",
            "a",
            "abcabd",
            "ushers",
            "src/card/land.rs and card::land",
            "한글 테스트 파일",
            "끝에 있는 검색어",
            "aaaaaaaaab",
        ];
        agrees(
            &texts,
            &[
                "",
                "a",
                "abc",
                "abd",
                "cabd",
                "he",
                "she",
                "his",
                "hers",
                "us",
                "src/",
                "src/card/land.rs",
                "card::land",
                "land",
                "한",
                "한글",
                "테스트",
                "검색어",
                "aaab",
                "a text much longer than every body that it is asked of, to the end",
            ],
        );
        let alphabet = ['a', 'b', 'c', ':', '/', '한', '글', '\n'];
        let mut seed: u64 = 0x2026_1222;
        let mut draw = move |bound: u64| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % bound
        };
        let mut word = |longest: u64| -> String {
            let len = draw(longest + 1);
            (0..len)
                .map(|_| alphabet[draw(alphabet.len() as u64) as usize])
                .collect()
        };
        for _ in 0..1_000 {
            let text = word(60);
            let needles: Vec<String> = (0..10).map(|_| word(5)).collect();
            let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
            agrees(&[&text], &needles);
        }
    }

    /// The markers read once answer as the line rules they replace: a whole line, whatever its
    /// ending, and nothing for a marker behind other text or a path that only starts one.
    #[test]
    fn marks_read_once_answer_as_the_line_rules() {
        let paths = ["a.md", "b.md", "a.md ", "a", ""];
        let parts = [
            EVERY_SOURCE_LINE,
            WHEN_CHANGED,
            "a.md",
            "b.md",
            "a",
            " ",
            "//",
            "\"",
            "\n",
            "\r\n",
        ];
        let mut texts: Vec<String> = vec![
            format!("{WHEN_CHANGED}a.md\n{WHEN_CHANGED}b.md\n"),
            format!("{WHEN_CHANGED}a.md\r\n{EVERY_SOURCE_LINE}\r\n"),
            format!("// {WHEN_CHANGED}a.md\n// {EVERY_SOURCE_LINE}"),
            format!("let s = \"{WHEN_CHANGED}a.md\";\n    {EVERY_SOURCE_LINE}"),
            format!("{EVERY_SOURCE_LINE} \n{WHEN_CHANGED}a.md "),
            format!("x\n{EVERY_SOURCE_LINE}"),
        ];
        let mut seed = 7u64;
        for _ in 0..2000 {
            let mut text = String::new();
            for _ in 0..8 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                text.push_str(parts[(seed >> 33) as usize % parts.len()]);
            }
            texts.push(text);
        }
        let tests: Vec<TestFile> = texts.iter().map(|t| file("t", t)).collect();
        let found = Found::new(&tests, &BTreeSet::new());
        let (mut declared, mut marked) = (0, 0);
        for (body, text) in found.bodies().zip(&texts) {
            let every = text.lines().any(|l| l == EVERY_SOURCE_LINE);
            marked += usize::from(every);
            assert_eq!(body.marked_every_source(), every, "{text:?}");
            for path in paths {
                let line = text
                    .lines()
                    .any(|l| l.strip_prefix(WHEN_CHANGED) == Some(path));
                declared += usize::from(line);
                assert_eq!(body.declares(path), line, "{path:?} in {text:?}");
            }
        }
        // The cases hold both answers of both rules.
        assert!(declared > 10 && marked > 10, "{declared} {marked}");
    }

    /// AC-2: a card request that widens to the full set walks each body once, searches none in
    /// place, reads each body's markers once and hands a text on only where a lookup held.
    #[test]
    fn selection_scans_each_body_once() {
        let mut tests = vec![
            file("marked", "// check-affected: every-source-change\n"),
            file(
                "declared",
                "// check-affected: when-changed docs/guide.md\n",
            ),
            file("tool_runner", "run(\"tools/x.sh\")\n"),
            file("card_land_cli", "use moai::card::{land, other};\n"),
            file(
                "pins_wording",
                "assert_eq!(out, \"the printed landing line\");\n",
            ),
            file(
                "package_reader",
                "package(\"references/flows/next-flow.md\")\n",
            ),
            file("helper_user", "mod common;\nuse common::helper;\n"),
            file("plain", "nothing here\n"),
        ];
        tests[6].modules = vec!["common".to_string()];
        let changed: Vec<String> = [
            "docs/guide.md",
            "skills/moai/references/flows/next-flow.md",
            "src/card/land.rs",
            "src/state_root.rs",
            "tests/common/helper.rs",
            "tools/x.sh",
        ]
        .map(String::from)
        .to_vec();
        let literals = BTreeMap::from([(
            "src/card/land.rs".to_string(),
            set(&["the printed landing line"]),
        )]);
        COUNTS.with(|c| c.set([0; 4]));
        let chosen = crate::check_affected::choose_with_registry(
            "moai",
            crate::check_affected::Pick::Card,
            &changed,
            &tests,
            &literals,
            None,
            None,
            None,
            "linux",
        );
        let [scanned, direct, parsed, handed] = COUNTS.with(|c| c.get());
        assert_eq!(
            (scanned, direct, parsed),
            (tests.len(), 0, tests.len()),
            "scanned, direct, parsed"
        );
        assert_eq!(handed, 11, "bodies handed to a line or boundary check");
        assert_eq!(chosen.pick, crate::check_affected::Pick::Full);
        assert_eq!(
            chosen.selection.rust,
            set(&[
                "card_land_cli",
                "declared",
                "helper_user",
                "marked",
                "package_reader",
                "tool_runner",
            ])
        );
    }

    /// AC-3: the selection rules ask a body through [`Found`] and never read its text.
    #[test]
    fn selection_rules_search_bodies_only_through_the_needle_set() {
        let source = include_str!("../check_affected.rs");
        let code = source.split("\nmod tests {").next().unwrap();
        // The functions that check test sources themselves; none of them selects a test by a
        // changed path.
        let allowed = [
            "note_commands",
            "scan_violations",
            "table_violations_judging",
        ];
        let mut function = "";
        let mut readers = BTreeSet::new();
        for line in code.lines() {
            if let Some((_, rest)) = line
                .split_once("fn ")
                .filter(|(head, _)| matches!(*head, "" | "pub " | "pub(crate) "))
            {
                function = rest.split(['(', '<']).next().unwrap_or(rest);
            }
            if line.trim_start().starts_with("//") {
                continue;
            }
            let reads_text = line.match_indices(".text").any(|(at, found)| {
                !line[at + found.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
            });
            if reads_text {
                readers.insert(function);
            }
        }
        assert!(readers.contains("note_commands"), "{readers:?}");
        let offenders: Vec<&&str> = readers.iter().filter(|f| !allowed.contains(*f)).collect();
        assert!(offenders.is_empty(), "read a body's text: {offenders:?}");
    }

    /// AC-4: a needle the set left out is answered in place and counted.
    #[test]
    fn a_needle_outside_the_set_is_answered_and_counted() {
        let tests = [file("t", "one two")];
        let found = Found::new(&tests, &set(&["one"]));
        let body = found.bodies().next().unwrap();
        COUNTS.with(|c| c.set([0; 4]));
        assert!(body.has(&found.needle("one")));
        assert_eq!(COUNTS.with(|c| c.get())[Work::Direct as usize], 0);
        assert!(body.has(&found.needle("two")));
        assert!(!body.has(&found.needle("three")));
        assert_eq!(COUNTS.with(|c| c.get())[Work::Direct as usize], 2);
    }
}
