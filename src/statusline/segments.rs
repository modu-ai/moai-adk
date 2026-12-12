//! Pure segment computations ported from the Go statusline (moai-adk-go 4fa2aa9db2,
//! `internal/statusline`): no environment, no files, no clock. Each function names the Go
//! function it reproduces; integer arithmetic truncates the way Go `int` division does.

use super::input::SubagentTask;

/// Auto-compact trigger used to scale the context percentage (memory.go `defaultAutoCompactPct`).
pub const DEFAULT_AUTO_COMPACT_PCT: i64 = 85;
const DEFAULT_CONTEXT_WINDOW: i64 = 200_000;
// internal/config handoff band constants.
const HANDOFF_SOFT_LARGE_PCT: f64 = 50.0;
const HANDOFF_SOFT_STANDARD_PCT: f64 = 90.0;
const HANDOFF_LARGE_WINDOW_CUTOFF: i64 = 500_000;
const HANDOFF_HARD_CEILING_CAP_PCT: i64 = 95;
const HANDOFF_HARD_CEILING_MARGIN_PCT: i64 = 10;

/// `ShortenModelName` (metrics.go): `claude-opus-4-1-20250805` → `Opus 4.1`.
pub fn shorten_model_name(model: &str) -> String {
    if model.is_empty() {
        return String::new();
    }
    let Some(rest) = model.strip_prefix("claude-") else {
        return model.strip_suffix("[1m]").unwrap_or(model).to_string();
    };
    let mut name = rest.to_string();
    let mut parts: Vec<String> = name.split('-').map(str::to_string).collect();
    if parts.len() > 1 {
        let last = &parts[parts.len() - 1];
        if last.len() == 8 && last.parse::<i64>().is_ok() {
            name = parts[..parts.len() - 1].join("-");
            parts = name.split('-').map(str::to_string).collect();
        }
    }
    let title = |p: &str| -> String {
        let mut chars = p.chars();
        match chars.next() {
            Some(first) => {
                first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
            }
            None => String::new(),
        }
    };
    let mut model_name = String::new();
    let mut version: Vec<String> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let lower = part.to_lowercase();
        if lower == "sonnet" || lower == "opus" || lower == "haiku" {
            model_name = title(part);
            version = parts[..i].to_vec();
            version.extend_from_slice(&parts[i + 1..]);
            break;
        }
    }
    if model_name.is_empty() && !parts.is_empty() {
        model_name = title(&parts[0]);
        version = parts[1..].to_vec();
    }
    let version = version.join(".");
    if version.is_empty() {
        model_name
    } else {
        format!("{model_name} {version}")
    }
}

/// A context-window reading in tokens (`MemoryData`), as [`handoff_stage`] measures it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub tokens_used: i64,
    pub token_budget: i64,
    pub context_window_size: i64,
    pub available: bool,
}

/// What [`context_percent`] reads from `context_window`; `None` when the object is absent.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContextReading {
    pub used_percentage: Option<f64>,
    pub context_window_size: i64,
    pub used: i64,
    pub total: i64,
    /// input + cache creation + cache read, when `current_usage` is present.
    pub current_usage_tokens: Option<i64>,
}

/// The `CW` percentage (SPEC-20261122-statusline-limits REQ-2, D-1): `used_percentage` as the
/// host gives it, which counts against the auto-compact window since Claude Code 2.1.336 (C-1033);
/// when it is null, the input tokens of `current_usage` over the window size, else `used` over
/// `total` of an older host — rescaled by nothing. `size_override` is the window the fallback
/// counts against when this line can see it: the statusline size override, the
/// `CLAUDE_CODE_AUTO_COMPACT_WINDOW` window or the GLM table (0 = none, then the host's
/// `context_window_size`). `None` when the window names none of them, so the line says `CW n/a`,
/// never a guessed zero.
pub fn context_percent(cw: Option<ContextReading>, size_override: i64) -> Option<f64> {
    let cw = cw?;
    if let Some(pct) = cw.used_percentage {
        return Some(pct);
    }
    let mut size = cw.context_window_size;
    if size <= 0 {
        size = cw.total;
    }
    if size <= 0 {
        size = DEFAULT_CONTEXT_WINDOW;
    }
    if size_override > 0 {
        size = size_override;
    }
    if let Some(tokens) = cw.current_usage_tokens {
        return Some(tokens as f64 * 100.0 / size as f64);
    }
    (cw.total > 0).then(|| cw.used as f64 * 100.0 / cw.total as f64)
}

/// `usagePercent`: truncated, capped at 100, 0 for an empty budget.
pub fn usage_percent(used: i64, total: i64) -> i64 {
    if total <= 0 {
        return 0;
    }
    (used.saturating_mul(100) / total).min(100)
}

/// `cacheHitPercent`: read / (read + creation), omitted when creation ≤ 0.
pub fn cache_hit_percent(read: i64, creation: i64) -> Option<i64> {
    if creation <= 0 {
        return None;
    }
    let denom = read.saturating_add(creation);
    if denom <= 0 {
        return None;
    }
    Some((read.saturating_mul(100) / denom).min(100))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoffStage {
    None,
    Soft,
    Hard,
}

/// `handoffGuideStage` with `hardCeilingPct` / `softThresholdPct` (renderer.go).
pub fn handoff_stage(memory: &Memory, auto_compact: i64) -> HandoffStage {
    let size = memory.context_window_size;
    if size <= 0 {
        return HandoffStage::None;
    }
    let raw = memory.tokens_used as f64 * 100.0 / size as f64;
    let soft = if size >= HANDOFF_LARGE_WINDOW_CUTOFF {
        HANDOFF_SOFT_LARGE_PCT
    } else {
        HANDOFF_SOFT_STANDARD_PCT
    };
    let ceil = (auto_compact + HANDOFF_HARD_CEILING_MARGIN_PCT).min(HANDOFF_HARD_CEILING_CAP_PCT);
    let hard = if (ceil as f64) < soft {
        soft
    } else {
        ceil as f64
    };
    if raw >= hard {
        HandoffStage::Hard
    } else if raw >= soft {
        HandoffStage::Soft
    } else {
        HandoffStage::None
    }
}

/// `getAutoCompactThreshold`: an override in 1..=100, else the default.
pub fn auto_compact_threshold(override_value: Option<&str>) -> i64 {
    override_value
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0 && *v <= 100)
        .unwrap_or(DEFAULT_AUTO_COMPACT_PCT)
}

/// `renderSessionTime`: `⏳ Xm`, `⏳ Xh Ym`, `⏳ Xd Yh`; empty for 0.
pub fn session_time(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let minutes = ms / 60_000;
    let hours = minutes / 60;
    if hours >= 24 {
        format!("⏳ {}d {}h", hours / 24, hours % 24)
    } else if hours >= 1 {
        format!("⏳ {}h {}m", hours, minutes % 60)
    } else {
        format!("⏳ {minutes}m")
    }
}

/// The git facts of the status line. [`parse_porcelain`] reads them from `git status
/// --porcelain` (manager.go); a render then sets `ahead` and `behind` to the counts of the local
/// integration ref against its upstream (revision 2 of SPEC-20261122-statusline-where).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitStatus {
    pub branch: String,
    /// The short HEAD SHA when the branch name is empty (detached HEAD,
    /// SPEC-20261121-statusline-detached); empty otherwise.
    pub head_sha: String,
    pub staged: i64,
    pub modified: i64,
    pub untracked: i64,
    /// The changed files, each once: a file staged and changed again counts as one, and an
    /// untracked folder is one entry, as git lists it.
    pub changed: i64,
    pub behind: i64,
    pub ahead: i64,
    /// The upstream of the integration branch was found, so `ahead` and `behind` are a real
    /// count (a zero included, C-727); `false` when no upstream is known and the render must
    /// stay silent about the distance.
    pub distance_known: bool,
}

/// `Status` line parsing plus `parseStatusBranchHeader` (manager.go).
pub fn parse_porcelain(out: &str) -> GitStatus {
    let mut status = GitStatus::default();
    for line in out.split('\n') {
        if let Some(header) = line.strip_prefix("## ") {
            let (branch, ahead, behind) = parse_branch_header(header);
            status.branch = branch;
            status.ahead = ahead;
            status.behind = behind;
            continue;
        }
        let bytes = line.as_bytes();
        if bytes.len() < 3 {
            continue;
        }
        status.changed += 1;
        let (x, y) = (bytes[0], bytes[1]);
        if x == b'?' && y == b'?' {
            status.untracked += 1;
            continue;
        }
        if x != b' ' && x != b'?' {
            status.staged += 1;
        }
        if y == b'M' || y == b'D' {
            status.modified += 1;
        }
    }
    status
}

fn parse_branch_header(header: &str) -> (String, i64, i64) {
    let mut rest = header.strip_prefix("No commits yet on ").unwrap_or(header);
    let mut ahead = 0;
    let mut behind = 0;
    if let Some(idx) = rest.rfind(" [") {
        if rest.ends_with(']') {
            for part in rest[idx + 2..rest.len() - 1].split(", ") {
                if let Some(value) = part.strip_prefix("ahead ") {
                    if let Ok(n) = value.parse::<i64>() {
                        ahead = n;
                    }
                }
                if let Some(value) = part.strip_prefix("behind ") {
                    if let Ok(n) = value.parse::<i64>() {
                        behind = n;
                    }
                }
            }
            rest = &rest[..idx];
        }
    }
    if let Some(idx) = rest.find("...") {
        rest = &rest[..idx];
    }
    if rest.contains([' ', '\t']) {
        return (String::new(), ahead, behind);
    }
    (rest.to_string(), ahead, behind)
}

/// `renderSubagentOutput`: one `{"id","content"}` line per row with a non-empty id.
pub fn subagent_rows(tasks: &[SubagentTask]) -> String {
    let mut out = String::new();
    for task in tasks {
        let id = task.id.as_deref().unwrap_or("");
        if id.is_empty() {
            continue;
        }
        let row = serde_json::json!({"id": id, "content": subagent_row(task)});
        out.push_str(&go_json(&row));
        out.push('\n');
    }
    out
}

/// Go `json.Marshal` escapes `<`, `>` and `&` (and U+2028/U+2029); serde_json does not.
fn go_json(v: &serde_json::Value) -> String {
    let plain = v.to_string();
    let mut out = String::with_capacity(plain.len());
    for c in plain.chars() {
        match c {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

/// `formatSubagentTaskRow`: `⚙ [agentType] name (status) · N tokens`.
fn subagent_row(task: &SubagentTask) -> String {
    let mut row = String::from("⚙ ");
    let badge = sanitize(task.agent_type.as_deref().unwrap_or(""));
    if !badge.is_empty() {
        row.push_str(&format!("[{badge}] "));
    }
    row.push_str(&subagent_display_name(task));
    let status = sanitize(task.status.as_deref().unwrap_or(""));
    if !status.is_empty() {
        row.push_str(&format!(" ({status})"));
    }
    let tokens = task.token_count.unwrap_or(0);
    if tokens > 0 {
        row.push_str(&format!(" · {} tokens", token_count(tokens)));
    }
    row
}

fn subagent_display_name(task: &SubagentTask) -> String {
    for candidate in [&task.name, &task.label, &task.description] {
        let clean = sanitize(candidate.as_deref().unwrap_or(""));
        if !clean.is_empty() {
            return clean;
        }
    }
    format!("#{}", task.id.as_deref().unwrap_or(""))
}

/// `sanitizeSubagentText`: drop C0, DEL and C1 controls.
fn sanitize(s: &str) -> String {
    s.chars()
        .filter(|c| !(*c < '\u{20}' || *c == '\u{7f}' || ('\u{80}'..='\u{9f}').contains(c)))
        .collect()
}

/// `formatTokenCount`: 850 → `850`, 12_300 → `12.3k`, 1_234_567 → `1.2M`.
fn token_count(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_names_shorten_like_go() {
        assert_eq!(shorten_model_name("claude-opus-4-1-20250805"), "Opus 4.1");
        assert_eq!(shorten_model_name("claude-sonnet-5-5"), "Sonnet 5.5");
        assert_eq!(shorten_model_name("claude-3-5-haiku-20241022"), "Haiku 3.5");
        assert_eq!(shorten_model_name("glm-5.3[1m]"), "glm-5.3");
        assert_eq!(shorten_model_name("glm-5.4[1m]"), "glm-5.4");
        assert_eq!(shorten_model_name("claude-fable-5-1"), "Fable 5.1");
    }

    /// SPEC-20261122-statusline-limits D-1 (it replaces the 85 percent auto-compact rescale): the
    /// host's percentage unchanged, and without it the input tokens over the window size, the
    /// size override first, or `used` over `total` of an older host.
    #[test]
    fn the_context_percentage_is_the_hosts_without_a_rescale() {
        let cw = |pct| ContextReading {
            used_percentage: Some(pct),
            context_window_size: 200_000,
            ..Default::default()
        };
        for pct in [8.0, 25.0, 85.0, 93.0, 100.0] {
            assert_eq!(context_percent(Some(cw(pct)), 0), Some(pct));
            assert_eq!(context_percent(Some(cw(pct)), 1_000_000), Some(pct));
        }
        let usage = ContextReading {
            context_window_size: 200_000,
            current_usage_tokens: Some(50_000),
            ..Default::default()
        };
        assert_eq!(context_percent(Some(usage), 0), Some(25.0));
        assert_eq!(context_percent(Some(usage), 1_000_000), Some(5.0));
        let no_size = ContextReading {
            current_usage_tokens: Some(50_000),
            ..Default::default()
        };
        assert_eq!(
            context_percent(Some(no_size), 0),
            Some(25.0),
            "200k by default"
        );
        let older = ContextReading {
            used: 30,
            total: 120,
            ..Default::default()
        };
        assert_eq!(context_percent(Some(older), 0), Some(25.0));
        assert_eq!(context_percent(None, 0), None);
    }

    /// A context window that names a size but gives no percentage and no usage is unknown,
    /// never a reading of zero (REQ-9 of SPEC-20261121-statusline-detached); a real zero stays
    /// a reading.
    #[test]
    fn a_context_window_with_no_percentage_and_no_usage_is_unavailable() {
        let sized = ContextReading {
            context_window_size: 200_000,
            ..Default::default()
        };
        assert_eq!(context_percent(Some(sized), 0), None);
        assert_eq!(context_percent(Some(ContextReading::default()), 0), None);
        let used_without_total = ContextReading {
            used: 5,
            ..Default::default()
        };
        assert_eq!(context_percent(Some(used_without_total), 0), None);
        let zero_percentage = ContextReading {
            used_percentage: Some(0.0),
            context_window_size: 200_000,
            ..Default::default()
        };
        assert_eq!(context_percent(Some(zero_percentage), 0), Some(0.0));
        let zero_usage = ContextReading {
            context_window_size: 200_000,
            current_usage_tokens: Some(0),
            ..Default::default()
        };
        assert_eq!(context_percent(Some(zero_usage), 0), Some(0.0));
    }

    /// Numbers far beyond any real window must not overflow a debug build (REQ-10).
    #[test]
    fn huge_context_numbers_do_not_overflow() {
        let by_usage = ContextReading {
            current_usage_tokens: Some(i64::MAX),
            context_window_size: 1,
            ..Default::default()
        };
        assert!(context_percent(Some(by_usage), 0).is_some_and(f64::is_finite));
        let by_total = ContextReading {
            used: i64::MAX,
            total: i64::MAX,
            ..Default::default()
        };
        assert_eq!(context_percent(Some(by_total), 0), Some(100.0));
        assert_eq!(usage_percent(i64::MAX, 1), 100);
        let hit = cache_hit_percent(i64::MAX, i64::MAX);
        assert!(hit.is_some_and(|p| (0..=100).contains(&p)));
    }

    #[test]
    fn handoff_stage_bands() {
        let m = |used, size| Memory {
            tokens_used: used,
            token_budget: 1,
            context_window_size: size,
            available: true,
        };
        assert_eq!(handoff_stage(&m(179_999, 200_000), 85), HandoffStage::None);
        assert_eq!(handoff_stage(&m(180_000, 200_000), 85), HandoffStage::Soft);
        assert_eq!(handoff_stage(&m(190_000, 200_000), 85), HandoffStage::Hard);
        assert_eq!(
            handoff_stage(&m(500_000, 1_000_000), 85),
            HandoffStage::Soft
        );
        // A degenerate override collapses the hard ceiling onto the soft band.
        assert_eq!(handoff_stage(&m(180_000, 200_000), 20), HandoffStage::Hard);
    }

    /// Literal N / N+1 edges for every handoff limit (#2350).
    #[test]
    fn handoff_limits_at_their_edges() {
        let m = |used, size| Memory {
            tokens_used: used,
            token_budget: 1,
            context_window_size: size,
            available: true,
        };
        // Large-window cutoff 500_000: 50 % is soft only from 500_000 up.
        assert_eq!(handoff_stage(&m(250_000, 499_999), 85), HandoffStage::None);
        assert_eq!(handoff_stage(&m(250_000, 500_000), 85), HandoffStage::Soft);
        // Soft 50 % on a large window, 90 % on a standard one.
        assert_eq!(
            handoff_stage(&m(499_999, 1_000_000), 85),
            HandoffStage::None
        );
        assert_eq!(handoff_stage(&m(179_999, 200_000), 85), HandoffStage::None);
        // Hard ceiling = auto-compact + 10: 84 -> 94 %.
        assert_eq!(handoff_stage(&m(187_999, 200_000), 84), HandoffStage::Soft);
        assert_eq!(handoff_stage(&m(188_000, 200_000), 84), HandoffStage::Hard);
        // Capped at 95 %: 85 and 86 both give 95 %.
        assert_eq!(handoff_stage(&m(189_999, 200_000), 85), HandoffStage::Soft);
        assert_eq!(handoff_stage(&m(190_000, 200_000), 85), HandoffStage::Hard);
        assert_eq!(handoff_stage(&m(189_999, 200_000), 86), HandoffStage::Soft);
        assert_eq!(handoff_stage(&m(190_000, 200_000), 86), HandoffStage::Hard);
    }

    #[test]
    fn auto_compact_override_is_bounded() {
        assert_eq!(auto_compact_threshold(None), 85);
        assert_eq!(auto_compact_threshold(Some("70")), 70);
        assert_eq!(auto_compact_threshold(Some("100")), 100);
        assert_eq!(auto_compact_threshold(Some("101")), 85);
        assert_eq!(auto_compact_threshold(Some("1")), 1);
        assert_eq!(auto_compact_threshold(Some("0")), 85);
        assert_eq!(auto_compact_threshold(Some("x")), 85);
    }

    #[test]
    fn cache_hit_needs_a_fresh_write() {
        assert_eq!(cache_hit_percent(2000, 5000), Some(28));
        assert_eq!(cache_hit_percent(10_000, 0), None);
    }

    #[test]
    fn times_format_like_go() {
        assert_eq!(session_time(45_000), "⏳ 0m");
        assert_eq!(session_time(5_400_000), "⏳ 1h 30m");
        assert_eq!(session_time(90_000_000), "⏳ 1d 1h");
        assert_eq!(session_time(0), "");
    }

    #[test]
    fn porcelain_counts_and_header() {
        let s = parse_porcelain(
            "## main...origin/main [ahead 1, behind 2]\n M a\n?? b\nA  c\nMM d\nR  x -> y\n",
        );
        assert_eq!(s.branch, "main");
        assert_eq!(s.behind, 2);
        assert_eq!((s.staged, s.modified, s.untracked), (3, 2, 1));
        assert_eq!(
            parse_porcelain("## No commits yet on main\n").branch,
            "main"
        );
        assert_eq!(parse_porcelain("## HEAD (no branch)\n").branch, "");
        assert_eq!(
            parse_porcelain("## feat/x...origin/feat/x\n").branch,
            "feat/x"
        );
    }

    /// The ahead count rides the same header the behind count already came from
    /// (SPEC-20261120-statusline-ahead): no new git call, one more field.
    #[test]
    fn ahead_and_behind_parse_together() {
        let s = parse_porcelain("## main...origin/main [ahead 5, behind 2]\n");
        assert_eq!(s.ahead, 5);
        assert_eq!(s.behind, 2);
        assert_eq!(s.branch, "main");
    }

    #[test]
    fn ahead_only_parses_and_behind_stays_zero() {
        let s = parse_porcelain("## feat/x...origin/feat/x [ahead 7]\n");
        assert_eq!(s.ahead, 7);
        assert_eq!(s.behind, 0);
        assert_eq!(s.branch, "feat/x");
    }

    #[test]
    fn behind_only_leaves_ahead_zero() {
        let s = parse_porcelain("## main...origin/main [behind 3]\n");
        assert_eq!(s.ahead, 0);
        assert_eq!(s.behind, 3);
    }

    #[test]
    fn gone_and_missing_upstream_leave_both_zero() {
        let s = parse_porcelain("## main...origin/main [gone]\n");
        assert_eq!((s.ahead, s.behind), (0, 0));
        assert_eq!(s.branch, "main");
        let s = parse_porcelain("## main\n");
        assert_eq!((s.ahead, s.behind), (0, 0));
    }

    #[test]
    fn subagent_rows_skip_empty_ids_and_sanitize() {
        let task = |id: &str, name: Option<&str>| SubagentTask {
            id: Some(id.into()),
            name: name.map(Into::into),
            agent_type: Some("Explore".into()),
            status: Some("running".into()),
            token_count: Some(12_000),
            ..Default::default()
        };
        let out = subagent_rows(&[
            task("t1", Some("ex\u{1b}plorer")),
            task("", Some("x")),
            task("t3", None),
        ]);
        assert_eq!(
            out,
            "{\"id\":\"t1\",\"content\":\"⚙ [Explore] explorer (running) · 12.0k tokens\"}\n\
             {\"id\":\"t3\",\"content\":\"⚙ [Explore] #t3 (running) · 12.0k tokens\"}\n"
        );
        assert_eq!(subagent_rows(&[]), "");
        assert_eq!(token_count(850), "850");
        // Go %.1f rounds the exact binary value half to even: 1.25 → "1.2".
        assert_eq!(token_count(1_250), "1.2k");
        assert_eq!(token_count(1_234_567), "1.2M");
        assert_eq!(
            go_json(&serde_json::json!("<a&b>")),
            "\"\\u003ca\\u0026b\\u003e\""
        );
    }
}
