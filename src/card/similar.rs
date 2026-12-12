//! The similar-open-card screen of `card add` (user order 2026-12-07: when a card like the new one
//! is already open, the add must not issue a second one). The rule sentence "look for a card
//! first" was missed several times, so the command looks itself.
//!
//! The screen compares the new card with every open card (the ledger's own open definition,
//! `ledger::close::OPEN_CARD_WHERE`: not `done`, not withdrawn or folded) by words, write scope
//! and card numbers, and names the cards that look alike. It reads text only; it never decides
//! that two cards are the same: the caller either updates the card named or says in
//! `--differs-from` and `--differs-because` why the new one is different, and that reason stays on
//! the `card.add` event.

use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet};

/// The weighted word overlap of two titles at which the cards look alike.
pub const TITLE_ALIKE: f64 = 0.6;
/// The weighted word overlap of title and body together at which the cards look alike.
pub const TEXT_ALIKE: f64 = 0.4;
/// The least word overlap (title or title and body) that a shared write-scope path or a named
/// card number needs beside it: the path or the number alone says nothing.
pub const SUPPORT: f64 = 0.2;
/// The fewest distinct words the title of each of two cards needs before they are compared at
/// all: `work` or `fixture card` says too little to call two cards alike, and fixture ledgers of
/// tests title their cards that way. A card whose title has one or two words is never compared,
/// whatever its body says, and never makes another card look like it.
pub const MIN_WORDS: usize = 3;
/// The most candidates one refusal lists, the likeliest first.
const MAX_LISTED: usize = 5;
/// The longest `--differs-because` text, in characters (the card title limit).
pub const REASON_MAX_CHARS: usize = 300;

/// An open card as the screen reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenCard {
    pub id: i64,
    pub state: String,
    pub title: String,
    pub body: String,
    pub scope: Vec<String>,
}

/// The card `card add` is about to write.
pub struct Draft<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub scope: &'a [String],
}

/// An open card that looks like the draft, with the reasons it was named.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: i64,
    pub state: String,
    pub title: String,
    /// `title`, `words`, `scope` or `mentions`, in that order.
    pub signals: Vec<&'static str>,
    score: f64,
}

/// What the caller said about cards it knows look alike (`--differs-from`, `--differs-because`).
pub struct Differs<'a> {
    pub from: &'a [String],
    pub because: Option<&'a str>,
}

/// The same, checked: the cards the caller names and the reason it gave.
pub struct Named {
    pub ids: Vec<i64>,
    pub because: Option<String>,
}

impl Named {
    /// What the `card.add` event records, `None` when the caller said nothing.
    pub fn payload(&self) -> Option<serde_json::Value> {
        let because = self.because.as_ref()?;
        let from: Vec<String> = self
            .ids
            .iter()
            .map(|id| super::input::card_name(*id))
            .collect();
        Some(serde_json::json!({"differs_from": from, "differs_because": because}))
    }
}

impl Differs<'_> {
    /// Checks the options before the ledger is opened: every `--differs-from` is a card number
    /// (`C-12`), each goes with a reason, and the reason is one plain line of 1 to
    /// [`REASON_MAX_CHARS`] characters.
    pub fn check(&self) -> Result<Named, String> {
        let because = self.because.map(str::trim).filter(|b| !b.is_empty());
        if self.from.is_empty() {
            if self.because.is_some() {
                return Err(
                    "card add refused: --differs-because goes with --differs-from <card>"
                        .to_string(),
                );
            }
            return Ok(Named {
                ids: Vec::new(),
                because: None,
            });
        }
        let Some(because) = because else {
            return Err(
                "card add refused: --differs-from needs --differs-because \"<why this card is \
                 not the one named>\""
                    .to_string(),
            );
        };
        if because.chars().count() > REASON_MAX_CHARS || because.chars().any(char::is_control) {
            return Err(format!(
                "card add refused: --differs-because must be one line of at most \
                 {REASON_MAX_CHARS} characters"
            ));
        }
        if let Some(why) = super::note_terms::refusal(because) {
            return Err(format!("card add refused: {why}"));
        }
        let mut ids = Vec::new();
        for given in self.from {
            match super::input::parse_ref(given) {
                Ok(super::input::CardRef::Id(id)) => {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                _ => {
                    return Err(format!(
                        "card add refused: --differs-from `{given}` is not a card name (C-<number>)"
                    ))
                }
            }
        }
        Ok(Named {
            ids,
            because: Some(because.to_string()),
        })
    }
}

/// Every open card of the ledger, in card order.
pub fn open_cards(conn: &Connection) -> rusqlite::Result<Vec<OpenCard>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT card_id, state, title, body, write_scope FROM card WHERE {} ORDER BY card_id",
        crate::ledger::close::OPEN_CARD_WHERE
    ))?;
    let rows = stmt.query_map([], |r| {
        let scope: String = r.get(4)?;
        Ok(OpenCard {
            id: r.get(0)?,
            state: r.get(1)?,
            title: r.get(2)?,
            body: r.get(3)?,
            // A scope that cannot be read as a list of paths counts as no scope.
            scope: serde_json::from_str(&scope).unwrap_or_default(),
        })
    })?;
    rows.collect()
}

fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

/// The words of a text: letters and digits in runs (so `snake_case` and `a/b` split), lower
/// case, at least 3 characters (2 with a Hangul syllable), never only digits.
fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .filter(|w| {
            let n = w.chars().count();
            n >= 3 || (n >= 2 && w.chars().any(is_hangul))
        })
        .collect()
}

/// The card numbers a text names (`C-12`, the `C` in either case, not inside a longer word).
fn mentioned(text: &str) -> BTreeSet<i64> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = BTreeSet::new();
    let mut i = 0;
    while i + 2 < chars.len() {
        let starts = i == 0 || !chars[i - 1].is_alphanumeric();
        if starts
            && matches!(chars[i], 'C' | 'c')
            && chars[i + 1] == '-'
            && chars[i + 2].is_ascii_digit()
        {
            let mut n: i64 = 0;
            let mut j = i + 2;
            while j < chars.len() && chars[j].is_ascii_digit() {
                n = n
                    .saturating_mul(10)
                    .saturating_add(i64::from(chars[j] as u8 - b'0'));
                j += 1;
            }
            found.insert(n);
            i = j;
        } else {
            i += 1;
        }
    }
    found
}

fn path_meets(x: &str, y: &str) -> bool {
    let (x, y) = (x.trim_start_matches("./"), y.trim_start_matches("./"));
    x == y || (x.ends_with('/') && y.starts_with(x)) || (y.ends_with('/') && x.starts_with(y))
}

fn scopes_meet(a: &[String], b: &[String]) -> bool {
    a.iter().any(|x| b.iter().any(|y| path_meets(x, y)))
}

/// Shared weight over the weight of both sets together; a word that many open cards carry weighs
/// little, so `card` and `add` do not make two cards alike.
fn overlap(a: &BTreeSet<String>, b: &BTreeSet<String>, weight: &BTreeMap<String, f64>) -> f64 {
    let of = |t: &String| weight.get(t).copied().unwrap_or(1.0);
    let shared: f64 = a.intersection(b).map(of).sum();
    let all: f64 = a.union(b).map(of).sum();
    if all == 0.0 {
        0.0
    } else {
        shared / all
    }
}

/// The open cards that look like `draft`, the likeliest first (more signals, then a higher word
/// overlap, then the lower card number).
pub fn find(draft: &Draft<'_>, open: &[OpenCard]) -> Vec<Candidate> {
    let draft_text = format!("{} {}", draft.title, draft.body);
    let draft_title = words(draft.title);
    let draft_all = words(&draft_text);
    let draft_numbers = mentioned(&draft_text);
    let all: Vec<BTreeSet<String>> = open
        .iter()
        .map(|c| words(&format!("{} {}", c.title, c.body)))
        .collect();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for set in &all {
        for word in set {
            *seen.entry(word.clone()).or_insert(0) += 1;
        }
    }
    let total = open.len() as f64;
    let weight: BTreeMap<String, f64> = seen
        .into_iter()
        .map(|(word, cards)| (word, (1.0 + total / cards as f64).ln()))
        .collect();
    let mut found: Vec<Candidate> = Vec::new();
    for (card, card_all) in open.iter().zip(&all) {
        let card_title = words(&card.title);
        // A card whose title is too short to say what it is, on either side, is not compared.
        if draft_title.len() < MIN_WORDS || card_title.len() < MIN_WORDS {
            continue;
        }
        let by_title = overlap(&draft_title, &card_title, &weight);
        let by_text = overlap(&draft_all, card_all, &weight);
        let some_text = by_title >= SUPPORT || by_text >= SUPPORT;
        let mut signals = Vec::new();
        if by_title >= TITLE_ALIKE {
            signals.push("title");
        }
        if by_text >= TEXT_ALIKE {
            signals.push("words");
        }
        if some_text && scopes_meet(draft.scope, &card.scope) {
            signals.push("scope");
        }
        if some_text && draft_numbers.contains(&card.id) {
            signals.push("mentions");
        }
        if !signals.is_empty() {
            found.push(Candidate {
                id: card.id,
                state: card.state.clone(),
                title: card.title.clone(),
                signals,
                score: by_title.max(by_text),
            });
        }
    }
    found.sort_by(|a, b| {
        b.signals
            .len()
            .cmp(&a.signals.len())
            .then(b.score.total_cmp(&a.score))
            .then(a.id.cmp(&b.id))
    });
    found
}

/// The refusal for candidates the caller has not named: it lists the likeliest [`MAX_LISTED`]
/// and says both ways on.
pub fn refusal(candidates: &[Candidate], some_named: bool) -> String {
    let mut text = format!(
        "card add refused: {} open card(s) look like this one{}; nothing was written.",
        candidates.len(),
        if some_named {
            " beyond the ones named"
        } else {
            ""
        }
    );
    for c in &candidates[..candidates.len().min(MAX_LISTED)] {
        text.push_str(&format!(
            "\n  {} ({}) {} [{}]",
            super::input::card_name(c.id),
            c.state,
            c.title,
            c.signals.join(", ")
        ));
    }
    text.push_str(
        "\nRead the card and update it instead of adding a second one (`card note`, \
         `card criterion-add`, `card scope`). If this card is a different one, add it again with \
         `--differs-from",
    );
    for c in candidates {
        text.push_str(&format!(" {}", super::input::card_name(c.id)));
    }
    text.push_str(
        " --differs-because \"<why it is different>\"`; the reason stays on the card.add event.",
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: i64, title: &str, body: &str, scope: &[&str]) -> OpenCard {
        OpenCard {
            id,
            state: "ready".to_string(),
            title: title.to_string(),
            body: body.to_string(),
            scope: scope.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn draft<'a>(title: &'a str, body: &'a str, scope: &'a [String]) -> Draft<'a> {
        Draft { title, body, scope }
    }

    fn ids(found: &[Candidate]) -> Vec<i64> {
        found.iter().map(|c| c.id).collect()
    }

    #[test]
    fn words_split_snake_case_paths_and_hangul_and_drop_numbers_and_short_words() {
        let w = words("flaky: a_tools_change in src/card/x.rs 2026 카드 a b");
        let got: Vec<&str> = w.iter().map(String::as_str).collect();
        assert_eq!(got, ["card", "change", "flaky", "src", "tools", "카드"]);
    }

    #[test]
    fn an_open_card_with_the_same_title_is_named() {
        let open = [card(
            12,
            "release CI macOS: tests fail only on the runner",
            "",
            &[],
        )];
        let found = find(
            &draft("release CI macOS: tests fail only on the runner", "x", &[]),
            &open,
        );
        assert_eq!(ids(&found), [12]);
        assert!(found[0].signals.contains(&"title"));
    }

    #[test]
    fn a_reworded_title_with_the_same_outcome_is_named_by_its_words() {
        let open = [
            card(
                12,
                "card add refuses a duplicate of an open card",
                "card add looks for open cards that look alike and refuses to write",
                &[],
            ),
            card(13, "docs gate for the README", "readme release gate", &[]),
        ];
        let found = find(
            &draft(
                "duplicate open card refused by card add",
                "card add looks for open cards that look alike",
                &[],
            ),
            &open,
        );
        assert_eq!(ids(&found), [12]);
    }

    #[test]
    fn a_card_on_another_outcome_is_not_named_even_with_common_words() {
        let open = [
            card(1, "card add refuses a duplicate", "the card ledger", &[]),
            card(2, "card list shows the state", "the card ledger", &[]),
            card(3, "card show prints notes", "the card ledger", &[]),
        ];
        let found = find(
            &draft("card export writes a folder", "the card ledger", &[]),
            &open,
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_shared_scope_path_needs_some_word_overlap_beside_it() {
        let open = [card(
            5,
            "heavy slot floor from the limits file",
            "",
            &["src/heavy_slot.rs"],
        )];
        let scope = vec!["src/heavy_slot.rs".to_string()];
        let alone = find(&draft("unrelated gizmo polishing", "", &scope), &open);
        assert!(alone.is_empty(), "{alone:?}");
        let with_words = find(&draft("heavy slot floor of the machine", "", &scope), &open);
        assert_eq!(ids(&with_words), [5]);
        assert!(with_words[0].signals.contains(&"scope"));
    }

    #[test]
    fn a_directory_scope_meets_a_path_inside_it() {
        assert!(path_meets("src/card/", "src/card/command.rs"));
        assert!(path_meets("src/card/command.rs", "src/card/"));
        assert!(path_meets("./src/a.rs", "src/a.rs"));
        assert!(!path_meets("src/card", "src/card_x.rs"));
        assert!(!path_meets("src/a.rs", "src/b.rs"));
    }

    #[test]
    fn a_named_card_number_needs_some_word_overlap_beside_it() {
        let open = [card(
            860,
            "card add finds an open card that looks alike",
            "",
            &[],
        )];
        let alone = find(
            &draft("something else entirely", "follow-up of C-860", &[]),
            &open,
        );
        assert!(alone.is_empty(), "{alone:?}");
        let with_words = find(
            &draft("card add finds a card", "follow-up of C-860", &[]),
            &open,
        );
        assert_eq!(ids(&with_words), [860]);
        assert!(with_words[0].signals.contains(&"mentions"));
    }

    #[test]
    fn card_numbers_are_read_only_as_whole_names() {
        let n = mentioned("C-12, (c-7) and ABC-9 and C-x and 카드 C-860을 C-");
        assert_eq!(n.into_iter().collect::<Vec<_>>(), [7, 12, 860]);
    }

    #[test]
    fn a_hangul_title_is_compared_by_its_words() {
        let open = [card(
            870,
            "릴리스 CI macOS 테스트 실패와 시간 제한",
            "",
            &[],
        )];
        let found = find(
            &draft("릴리스 CI macOS 테스트 실패와 시간 제한", "", &[]),
            &open,
        );
        assert_eq!(ids(&found), [870]);
        let other = find(&draft("문서 게이트 README", "", &[]), &open);
        assert!(other.is_empty(), "{other:?}");
    }

    #[test]
    fn a_title_of_fewer_than_three_words_is_never_compared() {
        let open = [
            card(1, "fixture card", "", &["src/a.rs"]),
            card(2, "work", "see C-1", &[]),
        ];
        let scope = vec!["src/a.rs".to_string()];
        for title in ["fixture card", "work", "fixture"] {
            let found = find(&draft(title, "see C-1 and C-2", &scope), &open);
            assert!(found.is_empty(), "{title}: {found:?}");
        }
        // Three words make a title worth comparing; a short title is not compared whatever its
        // body says, on the draft side or on the card's side.
        let three = [card(1, "first fixture card", "", &[])];
        assert_eq!(
            ids(&find(&draft("first fixture card", "", &[]), &three)),
            [1]
        );
        let body = "first fixture card with the same words in a long body";
        assert!(find(&draft("t", body, &[]), &three).is_empty());
        let short_card = [card(1, "t", body, &[])];
        assert!(find(&draft("first fixture card", body, &[]), &short_card).is_empty());
    }

    #[test]
    fn flaky_cards_for_different_tests_are_not_alike() {
        let open = [
            card(1, "flaky: a_tools_change_selects_the_tests", "", &[]),
            card(2, "flaky: a_land_boundary_golden_selects", "", &[]),
        ];
        let found = find(
            &draft("flaky: a_ready_home_is_written_as_before", "", &[]),
            &open,
        );
        assert!(found.is_empty(), "{found:?}");
        let same = find(
            &draft("flaky: a_tools_change_selects_the_tests", "", &[]),
            &open,
        );
        assert_eq!(ids(&same), [1]);
    }

    #[test]
    fn no_open_card_means_no_candidate_and_the_refusal_lists_the_likeliest_few() {
        assert!(find(&draft("anything", "", &[]), &[]).is_empty());
        let open: Vec<OpenCard> = (1..=9)
            .map(|n| card(n, "same title words repeated here", "", &[]))
            .collect();
        let found = find(&draft("same title words repeated here", "", &[]), &open);
        assert_eq!(found.len(), 9);
        let text = refusal(&found, false);
        assert!(text.contains("9 open card(s)"), "{text}");
        assert_eq!(text.matches("(ready)").count(), MAX_LISTED, "{text}");
    }

    #[test]
    fn differs_needs_its_pair_and_plain_values() {
        let from = vec!["C-12".to_string(), "c-12".to_string(), "C-3".to_string()];
        let named = Differs {
            from: &from,
            because: Some(" other outcome "),
        }
        .check()
        .unwrap();
        assert_eq!(named.ids, [12, 3]);
        assert_eq!(named.because.as_deref(), Some("other outcome"));
        assert_eq!(
            named.payload().unwrap(),
            serde_json::json!({"differs_from": ["C-12", "C-3"], "differs_because": "other outcome"})
        );
        let none = Differs {
            from: &[],
            because: None,
        }
        .check()
        .unwrap();
        assert!(none.ids.is_empty() && none.payload().is_none());
        for (from, because) in [
            (vec!["C-12".to_string()], None),
            (vec!["C-12".to_string()], Some("  ")),
            (Vec::new(), Some("why")),
            (vec!["#3066".to_string()], Some("why")),
            (vec!["12".to_string()], Some("why")),
            (vec!["C-12".to_string()], Some("two\nlines")),
        ] {
            assert!(
                Differs {
                    from: &from,
                    because
                }
                .check()
                .is_err(),
                "{from:?} {because:?}"
            );
        }
        let long = "x".repeat(REASON_MAX_CHARS + 1);
        assert!(Differs {
            from: &["C-1".to_string()],
            because: Some(&long)
        }
        .check()
        .is_err());
    }

    #[test]
    fn the_refusal_lists_each_candidate_and_both_ways_on() {
        let open = [card(12, "release CI macOS tests", "", &[])];
        let found = find(&draft("release CI macOS tests", "", &[]), &open);
        let text = refusal(&found, false);
        assert!(
            text.contains("C-12 (ready) release CI macOS tests [title"),
            "{text}"
        );
        assert!(text.contains("nothing was written"), "{text}");
        assert!(
            text.contains("--differs-from C-12 --differs-because"),
            "{text}"
        );
        assert!(refusal(&found, true).contains("beyond the ones named"));
    }
}
