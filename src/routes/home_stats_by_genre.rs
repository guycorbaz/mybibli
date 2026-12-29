//! The "By genre" section of the home page: the donut's slices, its legend
//! and the JSON its script reads (split out of `home.rs`, #780).

use crate::utils::is_singular;

/// One row of the "By genre" dashboard section.
///
/// Originally a `<progress>` bar row (story 9-3); reshaped in CR #265 to
/// a donut-slice row. The `<progress>`-driving `value` + `max` were
/// dropped — Chart.js handles the variable-width visualization from
/// `count` and the donut's `total`. `color` is the palette assignment
/// the legend dots + Chart.js share so both surfaces stay in sync.
pub struct StatsByGenreRow {
    pub id: u64,
    pub name: String,
    pub count: i64,
    pub count_label: String,   // pre-translated, e.g. "12 titles" / "12 titres"
    pub percent_label: String, // locale-formatted, e.g. "33.3%" / "33,3 %"
    pub color: String,         // palette color shared with Chart.js
}

/// "Other" aggregate slice for genres below the 5% threshold (CR #265).
///
/// Roll-up of every genre whose share of the active catalog is strictly
/// less than 5%. The donut renders this as a single stone-gray slice,
/// the legend lists "Other (N genres) — X%", and a `<details>` block
/// below the chart shows the rolled-up genres by name for transparency.
pub struct StatsByGenreOther {
    pub count: i64,
    pub count_label: String,
    pub percent_label: String,
    pub other_label: String,      // localized "Other" / "Autres"
    pub other_heading: String,    // localized "Less than 5% of the catalog" / "Moins de 5%..."
    pub color: String,            // fixed stone gray
    pub rolled_up: Vec<StatsByGenreOtherEntry>,
}

/// One row inside the `<details>` list of rolled-up small genres.
pub struct StatsByGenreOtherEntry {
    pub id: u64,
    pub name: String,
    pub count_label: String,
}

/// Composite donut payload — visible slices, optional "Other" bucket,
/// the JSON blob the client-side script reads, and the pre-built aria
/// summary for the `<canvas>`.
pub struct StatsByGenreDonut {
    pub visible: Vec<StatsByGenreRow>,
    pub other: Option<StatsByGenreOther>,
    pub total: i64,
    pub total_label: String,
    /// Pre-translated section sub-heading rendered in the chart center.
    pub center_caption: String,
    pub aria_summary: String,
    /// JSON-serialized payload consumed by `home-stats-donut.js`.
    /// Stored as a single String so the template can stamp it into a
    /// `data-stats-json="…"` attribute on the canvas wrapper.
    pub data_json: String,
}

impl StatsByGenreDonut {
    /// `true` when there's at least one slice (visible or rolled-up Other).
    /// Used by the template to hide the entire section when the catalog
    /// has no titles yet.
    pub fn has_data(&self) -> bool {
        !self.visible.is_empty() || self.other.is_some()
    }
}

/// CR #265 — 5% threshold for the donut's "Other" bucket. Strictly less
/// than this fraction goes into Other; exactly equal or greater gets its
/// own visible slice.
const STATS_BY_GENRE_OTHER_THRESHOLD_PERCENT: f64 = 5.0;

/// CR #265 — palette assigned to visible donut slices in their sorted
/// order (descending count). 8 entries cover the typical home dashboard
/// — when more visible slices exist than colors, indices wrap modulo
/// `PALETTE.len()`. Picked for distinguishability under both light and
/// dark Tailwind themes; values match the `-500` stop of each Tailwind
/// hue so legend dots blend with the surrounding UI.
const STATS_BY_GENRE_PALETTE: &[&str] = &[
    "#6366f1", // indigo-500
    "#ec4899", // pink-500
    "#10b981", // emerald-500
    "#f59e0b", // amber-500
    "#3b82f6", // blue-500
    "#8b5cf6", // violet-500
    "#ef4444", // red-500
    "#14b8a6", // teal-500
];

/// Fixed gray for the "Other" slice — kept outside the rotating palette
/// so it stays visually distinct from the named genres.
const STATS_BY_GENRE_OTHER_COLOR: &str = "#a8a29e"; // stone-400

/// CR #265 — reshape raw `GenreStat` rows into a donut payload:
/// visible slices (>=5% of `total_active_titles`) plus an optional
/// rolled-up "Other" bucket (strictly <5%). The visible slices keep
/// the rounded-percent contract from #111 (denominator = full active
/// catalog, NOT the row-sum, so orphan-FK rows correctly subtract
/// from the visible total).
///
/// `data_json` carries the same content as the template fields but as
/// a JSON string the `home-stats-donut.js` wrapper reads to instantiate
/// Chart.js without a second server round-trip.
///
/// Defensive: when `total == 0` (shouldn't happen since INNER JOIN
/// excludes empty genres) percent falls back to `0.0` rather than
/// risk a `NaN` from division.
pub(crate) fn build_stats_by_genre_donut(
    rows: Vec<crate::services::dashboard::GenreStat>,
    loc: &str,
    total_active_titles: i64,
) -> StatsByGenreDonut {
    let total: i64 = total_active_titles;
    let count_label_for = |n: i64| -> String {
        if is_singular(loc, n) {
            rust_i18n::t!(
                "dashboard.stats_by_genre.titles_one",
                locale = loc,
                count = n
            )
            .to_string()
        } else {
            rust_i18n::t!(
                "dashboard.stats_by_genre.titles_other",
                locale = loc,
                count = n
            )
            .to_string()
        }
    };

    // Pre-sort by descending count so the palette assignment + legend
    // order are stable.
    let mut sorted = rows;
    sorted.sort_by_key(|r| std::cmp::Reverse(r.title_count));

    let mut visible: Vec<StatsByGenreRow> = Vec::new();
    let mut other_entries: Vec<StatsByGenreOtherEntry> = Vec::new();
    let mut other_count: i64 = 0;

    for r in sorted {
        let percent = if total > 0 {
            ((r.title_count as f64 / total as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        if percent < STATS_BY_GENRE_OTHER_THRESHOLD_PERCENT {
            other_entries.push(StatsByGenreOtherEntry {
                id: r.id,
                name: r.name,
                count_label: count_label_for(r.title_count),
            });
            other_count += r.title_count;
        } else {
            let color = STATS_BY_GENRE_PALETTE
                [visible.len() % STATS_BY_GENRE_PALETTE.len()]
            .to_string();
            visible.push(StatsByGenreRow {
                id: r.id,
                name: r.name,
                count: r.title_count,
                count_label: count_label_for(r.title_count),
                percent_label: crate::utils::format_percent(percent, loc),
                color,
            });
        }
    }

    let other = if other_count > 0 {
        let percent = if total > 0 {
            ((other_count as f64 / total as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        Some(StatsByGenreOther {
            count: other_count,
            count_label: count_label_for(other_count),
            percent_label: crate::utils::format_percent(percent, loc),
            other_label: rust_i18n::t!("dashboard.stats_by_genre.other_label", locale = loc)
                .to_string(),
            other_heading: rust_i18n::t!("dashboard.stats_by_genre.other_heading", locale = loc)
                .to_string(),
            color: STATS_BY_GENRE_OTHER_COLOR.to_string(),
            rolled_up: other_entries,
        })
    } else {
        None
    };

    let total_label = total.to_string();
    let center_caption = rust_i18n::t!(
        "dashboard.stats_by_genre.center_caption",
        locale = loc
    )
    .to_string();

    // Build an aria summary sentence pinning every visible slice + the
    // Other aggregate. Format: "Genre A 48%, Genre B 32%, Other (3) 20%."
    let mut parts: Vec<String> = visible
        .iter()
        .map(|s| format!("{} {}", s.name, s.percent_label))
        .collect();
    if let Some(ref o) = other {
        parts.push(format!(
            "{} ({}) {}",
            o.other_label,
            o.rolled_up.len(),
            o.percent_label
        ));
    }
    let aria_summary = rust_i18n::t!(
        "dashboard.stats_by_genre.aria_summary",
        locale = loc,
        summary = parts.join(", ")
    )
    .to_string();

    // JSON blob for the client-side wrapper. Keep keys short for size.
    let data_json = build_donut_data_json(&visible, other.as_ref(), total);

    StatsByGenreDonut {
        visible,
        other,
        total,
        total_label,
        center_caption,
        aria_summary,
        data_json,
    }
}

fn build_donut_data_json(
    visible: &[StatsByGenreRow],
    other: Option<&StatsByGenreOther>,
    total: i64,
) -> String {
    // Hand-roll the JSON: `serde_json::to_string` would need #[derive]s
    // on every public struct, which leaks Serialize into a presentation
    // surface that has no other reason to wear it. The blob is tiny
    // (max ~512 bytes) and the shape is closed — one place to keep in
    // sync with `static/js/home-stats-donut.js`.
    let mut buf = String::with_capacity(256);
    buf.push_str("{\"slices\":[");
    for (i, s) in visible.iter().enumerate() {
        if i > 0 {
            buf.push(',');
        }
        buf.push_str(&format!(
            r#"{{"id":{id},"name":"{name}","count":{count},"color":"{color}"}}"#,
            id = s.id,
            name = json_escape(&s.name),
            count = s.count,
            color = s.color,
        ));
    }
    buf.push(']');
    if let Some(o) = other {
        buf.push_str(&format!(
            r#","other":{{"label":"{label}","count":{count},"color":"{color}"}}"#,
            label = json_escape(&o.other_label),
            count = o.count,
            color = o.color,
        ));
    }
    buf.push_str(&format!(r#","total":{total}}}"#));
    buf
}

/// Minimal JSON string escape — covers the four chars that would break
/// the embedded `data-stats-json` attribute. Genre names are user
/// content but constrained by the reference-data validation upstream;
/// this guard is belt-and-braces against an `&` or `"` slipping in.
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─── Story 9-3 (CR #265 reshape) — `build_stats_by_genre_donut`
    // direct unit tests. Originally written for the flat
    // `build_stats_by_genre_rows`; reshaped to assert on the donut's
    // `visible` Vec + optional `other` bucket. The i18n-branching,
    // percent-rounding, and total=0 branches are still exercised.

    fn make_genre_stat(id: u64, name: &str, count: i64) -> crate::services::dashboard::GenreStat {
        crate::services::dashboard::GenreStat {
            id,
            name: name.to_string(),
            title_count: count,
        }
    }

    #[test]
    fn build_stats_by_genre_donut_en_singular_for_count_one() {
        let rows = vec![make_genre_stat(1, "Roman", 1)];
        let donut = build_stats_by_genre_donut(rows, "en", 1);
        assert_eq!(donut.visible.len(), 1);
        assert_eq!(donut.visible[0].count_label, "1 title");
    }

    #[test]
    fn build_stats_by_genre_donut_en_plural_for_count_two() {
        let rows = vec![make_genre_stat(1, "Roman", 2)];
        let donut = build_stats_by_genre_donut(rows, "en", 2);
        assert_eq!(donut.visible[0].count_label, "2 titles");
    }

    // (The FR `is_singular("fr", 0)` case used to be re-exercised here
    // through the helper. Under the CR #265 donut shape a 0-count genre
    // at 0% total goes into the Other bucket — and with `other_count == 0`
    // the bucket itself is `None`, so the row vanishes. The CLDR rule
    // still has direct coverage at `is_singular_french_treats_zero_and_one_as_singular`.)

    #[test]
    fn build_stats_by_genre_donut_fr_singular_for_count_one() {
        let rows = vec![make_genre_stat(1, "Roman", 1)];
        let donut = build_stats_by_genre_donut(rows, "fr", 1);
        assert_eq!(donut.visible[0].count_label, "1 titre");
    }

    #[test]
    fn build_stats_by_genre_donut_fr_plural_for_count_many() {
        let rows = vec![make_genre_stat(1, "Roman", 12)];
        let donut = build_stats_by_genre_donut(rows, "fr", 12);
        assert_eq!(donut.visible[0].count_label, "12 titres");
    }

    #[test]
    fn build_stats_by_genre_donut_computes_percent_to_one_decimal() {
        let rows = vec![
            make_genre_stat(1, "A", 3),
            make_genre_stat(2, "B", 2),
            make_genre_stat(3, "C", 1),
        ];
        let donut = build_stats_by_genre_donut(rows, "en", 6);
        // All three are ≥5% (smallest = 16.7%) so nothing rolls into Other.
        assert!(donut.other.is_none());
        assert_eq!(donut.visible.len(), 3);
        assert_eq!(donut.visible[0].percent_label, "50.0%");
        assert_eq!(donut.visible[1].percent_label, "33.3%");
        assert_eq!(donut.visible[2].percent_label, "16.7%");
        assert_eq!(donut.visible[0].count, 3);
        assert_eq!(donut.total, 6);
    }

    #[test]
    fn build_stats_by_genre_donut_fr_percent_uses_comma_and_nbsp() {
        let rows = vec![
            make_genre_stat(1, "A", 3),
            make_genre_stat(2, "B", 2),
            make_genre_stat(3, "C", 1),
        ];
        let donut = build_stats_by_genre_donut(rows, "fr", 6);
        assert_eq!(donut.visible[0].percent_label, "50,0\u{00A0}%");
        assert_eq!(donut.visible[1].percent_label, "33,3\u{00A0}%");
    }

    #[test]
    fn build_stats_by_genre_donut_empty_input_yields_no_data() {
        let donut = build_stats_by_genre_donut(vec![], "en", 0);
        assert!(donut.visible.is_empty());
        assert!(donut.other.is_none());
        assert!(!donut.has_data());
    }

    /// Fix #111: when the catalog has orphan-FK active titles (a genre
    /// has been soft-deleted but titles still reference it), the
    /// displayed rows' percentages must reflect their share of the FULL
    /// active catalog — NOT a renormalized share of the visible rows.
    #[test]
    fn build_stats_by_genre_donut_111_percent_uses_full_catalog_denominator() {
        let rows = vec![
            make_genre_stat(1, "Roman", 12),
            make_genre_stat(2, "BD", 8),
        ];
        let donut = build_stats_by_genre_donut(rows, "en", 25);
        assert_eq!(
            donut.visible[0].percent_label, "48.0%",
            "Roman must reflect 12/25 (true catalog share), not 12/20"
        );
        assert_eq!(
            donut.visible[1].percent_label, "32.0%",
            "BD must reflect 8/25, not 8/20"
        );
        // Sum is 80%, not 100% — the missing 20% is the orphan-FK delta.
        assert_eq!(donut.total, 25);
    }

    // ─── CR #265 — 5% bucketing threshold tests ──────────────────────

    /// Genre at exactly 5.0% gets its own visible slice (boundary is
    /// strictly `<`, NOT `<=`). A genre at 4.9% goes to Other. Locks
    /// the threshold from accidentally shifting to `<=` in a refactor.
    #[test]
    fn build_stats_by_genre_donut_threshold_is_strict_less_than_5_percent() {
        let rows = vec![
            make_genre_stat(1, "Big", 91),
            make_genre_stat(2, "AtThreshold", 5),
            make_genre_stat(3, "Below", 4),
        ];
        let donut = build_stats_by_genre_donut(rows, "en", 100);
        assert_eq!(donut.visible.len(), 2, "Big + AtThreshold are visible");
        assert_eq!(donut.visible[0].name, "Big");
        assert_eq!(donut.visible[1].name, "AtThreshold");
        let other = donut.other.expect("Below 5% rolled into Other");
        assert_eq!(other.count, 4);
        assert_eq!(other.rolled_up.len(), 1);
        assert_eq!(other.rolled_up[0].name, "Below");
    }

    #[test]
    fn build_stats_by_genre_donut_no_other_when_all_visible() {
        let rows = vec![
            make_genre_stat(1, "Roman", 12),
            make_genre_stat(2, "BD", 8),
        ];
        let donut = build_stats_by_genre_donut(rows, "en", 20);
        assert!(donut.other.is_none());
    }

    #[test]
    fn build_stats_by_genre_donut_other_rolls_up_multiple_small_genres() {
        let rows = vec![
            make_genre_stat(1, "Big", 90),
            make_genre_stat(2, "Small1", 4),
            make_genre_stat(3, "Small2", 3),
            make_genre_stat(4, "Small3", 2),
            make_genre_stat(5, "Small4", 1),
        ];
        let donut = build_stats_by_genre_donut(rows, "en", 100);
        assert_eq!(donut.visible.len(), 1);
        let other = donut.other.unwrap();
        assert_eq!(other.count, 10);
        assert_eq!(other.percent_label, "10.0%");
        assert_eq!(other.rolled_up[0].name, "Small1");
        assert_eq!(other.rolled_up[3].name, "Small4");
    }

    /// The 8-color palette wraps modulo its length once visible slices
    /// exceed 8. Locks the modulo expression in case someone clamps it.
    #[test]
    fn build_stats_by_genre_donut_palette_wraps_after_eight_visible() {
        let rows: Vec<_> = (1..=9)
            .map(|i| make_genre_stat(i as u64, &format!("G{i}"), 11))
            .collect();
        let donut = build_stats_by_genre_donut(rows, "en", 99);
        assert_eq!(donut.visible.len(), 9);
        assert_eq!(donut.visible[0].color, donut.visible[8].color);
    }

    /// `data_json` blob — pin the contract `home-stats-donut.js`
    /// consumes. Two visible slices + one Other.
    #[test]
    fn build_stats_by_genre_donut_data_json_shape() {
        let rows = vec![
            make_genre_stat(1, "Big", 91),
            make_genre_stat(2, "Below", 4),
        ];
        let donut = build_stats_by_genre_donut(rows, "en", 95);
        let parsed: serde_json::Value = serde_json::from_str(&donut.data_json)
            .expect("data_json must be valid JSON");
        assert!(parsed["slices"].is_array());
        assert_eq!(parsed["slices"][0]["id"], 1);
        assert_eq!(parsed["slices"][0]["name"], "Big");
        assert!(parsed["other"].is_object());
        assert_eq!(parsed["total"], 95);
    }

    /// JSON escape — genre names containing `"` or `\` must round-trip
    /// through the data attribute.
    #[test]
    fn build_stats_by_genre_donut_json_escape_handles_special_chars() {
        let rows = vec![make_genre_stat(1, r#"Sci-Fi "Hard" \ Other"#, 10)];
        let donut = build_stats_by_genre_donut(rows, "en", 10);
        let parsed: serde_json::Value = serde_json::from_str(&donut.data_json).unwrap();
        assert_eq!(parsed["slices"][0]["name"], r#"Sci-Fi "Hard" \ Other"#);
    }
}
