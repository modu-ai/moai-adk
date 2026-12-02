//! The statusline limits line (SPEC-20261121-statusline-detached, whose "numbers only, no bar"
//! decision SPEC-20261123-statusline-order-bars REQ-3 replaces): the renderer draws the ten-cell
//! bar, carries no card numbers in `render.rs` comments and no color-gradient leftovers. The
//! files are read with `include_str!`.

mod common;

use common::home::TempHome;
use std::io::Write;
use std::process::Stdio;

/// The other statusline test files, read as text (this file is left out: it must name the
/// words it forbids).
const SIBLING_TESTS: [(&str, &str); 6] = [
    ("statusline_cards.rs", include_str!("statusline_cards.rs")),
    (
        "statusline_counts_refresh.rs",
        include_str!("statusline_counts_refresh.rs"),
    ),
    (
        "statusline_git_env.rs",
        include_str!("statusline_git_env.rs"),
    ),
    (
        "statusline_home_state.rs",
        include_str!("statusline_home_state.rs"),
    ),
    (
        "statusline_tag_order.rs",
        include_str!("statusline_tag_order.rs"),
    ),
    (
        "statusline_worktree_label.rs",
        include_str!("statusline_worktree_label.rs"),
    ),
];

const RENDER: &str = include_str!("../src/statusline/render.rs");
const SEGMENTS: &str = include_str!("../src/statusline/segments.rs");

/// A card number in the shape `C-<digits>` or `card <digits>` / `card #<digits>`.
fn card_numbers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let bytes: Vec<char> = text.chars().collect();
    for i in 0..bytes.len() {
        let before_ok = i == 0 || !bytes[i - 1].is_alphanumeric();
        if bytes[i] == 'C' && before_ok && bytes.get(i + 1) == Some(&'-') {
            let digits: String = bytes[i + 2..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                found.push(format!("C-{digits}"));
            }
        }
    }
    for (line_no, line) in text.lines().enumerate() {
        let lower = line.to_ascii_lowercase();
        for (at, _) in lower.match_indices("card ") {
            let rest = lower[at + 5..].trim_start_matches('#');
            if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                found.push(format!("card <n> on line {}", line_no + 1));
            }
        }
    }
    found
}

#[test]
fn the_renderer_draws_the_bar_and_carries_no_color_gradient_and_no_card_numbers() {
    // The bar is drawn by the limits line of the renderer: a ten-cell width and the two glyphs.
    for needle in ["const BAR_WIDTH: i64 = 10;", "'█'", "'░'"] {
        assert!(
            RENDER.contains(needle),
            "render.rs does not hold `{needle}`"
        );
    }
    // The segment readers draw nothing, and neither file brings the color gradient back: a bar
    // has the base color for its filled cells and the muted color for the empty ones (D-3).
    for mark in ['█', '░'] {
        assert!(!SEGMENTS.contains(mark), "segments.rs holds `{mark}`");
    }
    for (name, text) in [("render.rs", RENDER), ("segments.rs", SEGMENTS)] {
        for phrase in ["gradient", "CTX bar", "context bar", "stops"] {
            assert!(!text.contains(phrase), "{name} still holds `{phrase}`");
        }
    }
    let numbers = card_numbers(RENDER);
    assert!(
        numbers.is_empty(),
        "render.rs names a card number: {numbers:?}"
    );
}

/// The sibling test files pin the bar: the limits-line forms of the cards tests hold the glyphs of
/// the bar, and the renderer's own tests carry the named acceptance tests of
/// SPEC-20261123-statusline-order-bars.
#[test]
fn the_statusline_tests_pin_the_bar() {
    let cards = SIBLING_TESTS
        .iter()
        .find(|(name, _)| *name == "statusline_cards.rs")
        .map(|(_, text)| *text)
        .unwrap();
    for mark in ['█', '░'] {
        assert!(cards.contains(mark), "statusline_cards.rs lacks `{mark}`");
    }
    for name in [
        "fn the_bar_has_ten_cells_and_changes_at_each_tenth",
        "fn the_row_shows_what_is_used_of_each_window",
        "fn unknown_windows_and_the_hide_list_stay_as_they_were",
        "fn the_colored_bar_has_the_plain_text",
        "fn the_versions_open_the_flow_line_and_my_card_closes_it",
        "fn every_form_is_exactly_its_string_and_changes_at_its_boundary",
    ] {
        assert!(RENDER.contains(name), "render.rs lacks `{name}`");
    }
}

/// One plain render as Claude Code runs it, from an empty HOME: the session's JSON on stdin
/// with the given `context_window`. The exit code must be 0. Returns stdout.
fn render_plain(context_window: serde_json::Value) -> String {
    let home = TempHome::new();
    let project = home.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    let stdin = serde_json::json!({
        "cwd": project,
        "model": {"display_name": "Opus"},
        "workspace": {"current_dir": project, "project_dir": project},
        "context_window": context_window,
    })
    .to_string();
    let mut cmd = home.command(&["statusline", "--render-budget-ms", "3600000"]);
    cmd.current_dir(&project)
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_context_window_with_a_null_percentage_says_ctx_n_a() {
    let unknown = [
        serde_json::json!({"context_window_size": 200000, "used_percentage": null}),
        serde_json::json!({"context_window_size": 200000}),
        serde_json::json!({}),
    ];
    for window in unknown {
        let out = render_plain(window.clone());
        let line = out
            .lines()
            .find(|l| l.contains("CW"))
            .unwrap_or_else(|| panic!("no CW in the render of {window}: {out}"));
        assert!(line.contains("CW n/a"), "{window} gave `{line}`");
        assert!(!line.contains("0%"), "{window} gave `{line}`");
        assert!(
            !line.contains("🔋") && !line.contains("🪫"),
            "{window} gave an icon: `{line}`"
        );
    }
    // The edge that stays a number: a percentage of zero is a real reading.
    let out = render_plain(serde_json::json!({
        "context_window_size": 200000,
        "used_percentage": 0
    }));
    assert!(
        out.contains("🔋 CW ░░░░░░░░░░ 0%"),
        "a real zero gave: {out}"
    );
}
