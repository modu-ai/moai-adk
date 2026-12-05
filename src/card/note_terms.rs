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

#[cfg(test)]
mod tests {
    use super::refusal;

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
}
