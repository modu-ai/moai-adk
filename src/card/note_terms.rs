//! The Korean coinage screen of the card texts (SPEC-20261204-plain-terms-source REQ-3): the
//! user's word list lives here and in the tests that pin it, nowhere else (user decision
//! 2026-12-04, C-742 note 12727). A card note, an add body or a criterion that carries one of
//! the banned literal coinages is refused with the replacement word named; English text and
//! protocol lines carry none of them and pass untouched.

/// The banned literal coinages of the user's 2026-11-27 word decision (C-592 note 10530) and of
/// note 12726 (`리시트`), each with the replacement to write instead.
const BANNED: &[(&str, &str)] = &[
    ("영수증", "체크 결과"),
    ("리시트", "체크 결과"),
    ("시험", "테스트"),
    ("착지", "랜딩"),
    ("원장", "레저"),
    ("감사", "리뷰"),
    ("수리", "수정"),
    ("조각", "슬라이스"),
    ("지문", "다이제스트"),
];

/// `Some(refusal)` when the text carries a banned literal coinage: the message names every
/// coinage found with the word to write instead. The 감사 entry names the nuance (an 감사
/// thanks is fine; the audit sense is the coinage).
pub fn refusal(text: &str) -> Option<String> {
    let found: Vec<String> = BANNED
        .iter()
        .filter(|(banned, _)| text.contains(banned))
        .map(|(banned, replacement)| {
            if *banned == "감사" {
                format!("{banned} → {replacement} (audit 뜻일 때; 인사라면 그대로)")
            } else {
                format!("{banned} → {replacement}")
            }
        })
        .collect();
    if found.is_empty() {
        return None;
    }
    Some(format!(
        "the body carries {} literal coinage(s) the user's word list replaces — write the \
         replacement instead: {}",
        found.len(),
        found.join(", ")
    ))
}

/// The rewrite for text a card already holds (C-802): `card submit` copies a criterion's stored
/// evidence or reason into the READY note it writes, and the screen checks that note whole —
/// so text recorded before the word list existed would refuse the submit for a word its author
/// never typed again. Every occurrence of every pair is replaced with the word to write
/// instead, the 감사 nuance included (the screen refuses a thanks too). The caller says in the
/// note that stored text was rewritten; the stored text on the card itself stays as it was.
/// Returns the rewritten text and whether anything changed.
pub fn rewrite(text: &str) -> (String, bool) {
    let mut out = text.to_string();
    let mut changed = false;
    for (banned, replacement) in BANNED {
        if out.contains(banned) {
            out = out.replace(banned, replacement);
            changed = true;
        }
    }
    (out, changed)
}

#[cfg(test)]
mod tests {
    use super::{refusal, rewrite};

    #[test]
    fn a_body_with_coinages_is_refused_with_the_replacements_named() {
        let why = refusal("영수증과 시험을 원장에 적었다").expect("refused");
        assert!(why.contains("체크 결과"), "{why}");
        assert!(why.contains("테스트"), "{why}");
        assert!(why.contains("레저"), "{why}");
    }

    #[test]
    fn a_body_without_coinages_passes() {
        assert!(refusal("the check receipt says PASS").is_none());
        assert!(refusal("감사합니다, 좋은 리뷰였어요").is_some());
    }

    #[test]
    fn a_rewrite_replaces_every_coinage_with_the_word_to_write_instead() {
        let (out, changed) = rewrite("the fixture 영수증 holds 시험을 and 감사합니다");
        assert!(changed, "{out}");
        assert_eq!(out, "the fixture 체크 결과 holds 테스트을 and 리뷰합니다");
    }

    #[test]
    fn a_rewrite_of_clean_text_changes_nothing() {
        let (out, changed) = rewrite("clean English and 체크 결과");
        assert!(!changed, "{out}");
        assert_eq!(out, "clean English and 체크 결과");
    }
}
