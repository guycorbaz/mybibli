//! Render tests of the home page and the factories the sibling test modules
//! share (split out of `home.rs`, #780).

#[cfg(test)]
pub(crate) mod tests {
    use askama::Template;

    use crate::routes::home::HomeTemplate;
    use crate::routes::home_indicators::IndicatorTag;
    use crate::routes::home_stats_by_genre::*;
    use crate::utils::is_singular;

    /// Extract the inner HTML of `<section id="<section_id>">…</section>`.
    /// Scopes assertions in render tests to avoid false positives on
    /// same-string occurrences elsewhere on the page.
    pub(crate) fn slice_section<'a>(html: &'a str, section_id: &str) -> &'a str {
        let start_tag = format!(r#"id="{section_id}""#);
        let start = html
            .find(&start_tag)
            .unwrap_or_else(|| panic!("section id={section_id:?} not found in rendered HTML"));
        let after_open = html[start..]
            .find('>')
            .map(|i| start + i + 1)
            .expect("section opening tag must close");
        let end_rel = html[after_open..]
            .find("</section>")
            .unwrap_or_else(|| panic!("section id={section_id:?} must have a closing </section>"));
        &html[after_open..after_open + end_rel]
    }

    /// Backward-compatible shim used by the story 9-1 render tests.
    fn glance_card_slice(html: &str) -> &str {
        slice_section(html, "collection-glance")
    }

    /// Story 9-2 helper — scope assertions to the recent-additions section.
    fn recent_additions_slice(html: &str) -> &str {
        slice_section(html, "recent-additions")
    }

    /// Story 9-3 helper — scope assertions to the stats-by-genre section.
    fn stats_by_genre_slice(html: &str) -> &str {
        slice_section(html, "stats-by-genre")
    }

    /// Story 9-4 helper — scope assertions to the "What needs attention"
    /// indicator section.
    pub(crate) fn attention_section_slice(html: &str) -> &str {
        slice_section(html, "what-needs-attention")
    }

    pub(crate) fn make_test_home_template_with_counts(
        role: &str,
        loans_link_visible: bool,
        titles: i64,
        volumes: i64,
        active_loans: i64,
    ) -> HomeTemplate {
        let titles_label = format!("{titles} titles");
        let volumes_label = format!("{volumes} volumes");
        let active_loans_label = format!("{active_loans} active loans");
        HomeTemplate {
            base: crate::utils::test_base_context(role, "home", crate::config::AppSettings::default().session_timeout_secs),
            time_zone: chrono_tz::UTC,
            saved_searches_html: String::new(),
            home_search_help: crate::utils::TooltipData::placeholder_only(
                "tip-home-search-text",
                "Type to search.",
            ),
            subtitle: "Your personal media library".to_string(),
            search_placeholder: "Search...".to_string(),
            searching_announcement: "Searching…".to_string(),
            scanning_announcement: "Scan detected, processing…".to_string(),
            scan_failed_fallback: "Scan failed. Try again or use the catalog page.".to_string(),
            query: String::new(),
            query_encoded: String::new(),
            active_filter: String::new(),
            added_since: Default::default(),
            current_sort: "title".to_string(),
            current_dir: "asc".to_string(),
            genres: vec![],
            volume_states: vec![],
            results: None,
            search_empty_heading: "No matches".to_string(),
            search_empty_body: "No matches for ''.".to_string(),
            search_empty_cta: "Add this title".to_string(),
            search_empty_cta_url: "/catalog/title/new".to_string(),
            title_id_miss: false,
            filter_empty_heading: "No matches".to_string(),
            filter_empty_body: "Nothing matches this filter.".to_string(),
            pagination_previous: "Previous".to_string(),
            pagination_next: "Next".to_string(),
            pagination_aria_label: "Pagination".to_string(),
            remove_filter_aria: "Remove filter".to_string(),
            aria_active_filter: "Active filter: ".to_string(),
            aria_filter_by: "Filter by: ".to_string(),
            aria_press_to_remove: ". Press to remove filter".to_string(),
            label_uncategorized: "Uncategorized".to_string(),
            col_title: "Title".to_string(),
            col_contributor: "Contributor".to_string(),
            col_genre: "Genre".to_string(),
            col_volumes: "Volumes".to_string(),
            col_dewey: "Dewey".to_string(),
            connection_lost: "Connection lost".to_string(),
            label_no_cover: "No cover available".to_string(),
            volume_short_label: "vol".to_string(),
            metadata_error_count: 0,
            label_metadata_errors: String::new(),
            wishlist_count: 0,
            label_wishlist_counter: "On wish list".to_string(),
            stale_genre_filter: false,
            stale_genre_filter_label: String::new(),
            browse_list_label: "List view".to_string(),
            browse_grid_label: "Grid view".to_string(),
            browse_mode_label: "Display mode".to_string(),
            browse_sort_label: "Sort by".to_string(),
            glance_heading: "Collection at a glance".to_string(),
            glance_titles_label: titles_label,
            glance_volumes_label: volumes_label,
            glance_active_loans_label: active_loans_label,
            glance_signin_hint: "Sign in to view loans".to_string(),
            loans_link_visible,
            recent_additions: Vec::new(),
            recent_additions_heading: "Recent additions".to_string(),
            recent_additions_empty: "No recent additions yet — start cataloging!".to_string(),
            stats_by_genre: StatsByGenreDonut {
                visible: Vec::new(),
                other: None,
                total: 0,
                total_label: "0".to_string(),
                center_caption: "titles".to_string(),
                aria_summary: String::new(),
                data_json: "{\"slices\":[],\"total\":0}".to_string(),
            },
            stats_by_genre_heading: "By genre".to_string(),
            attention_heading: "What needs attention".to_string(),
            indicator_tags: Vec::new(),
            unshelved_filter_active: false,
            unshelved_volumes: Vec::new(),
            unshelved_heading: "Unshelved volumes".to_string(),
            unshelved_empty_label: "No unshelved volumes".to_string(),
            overdue_filter_active: false,
            overdue_loans: Vec::new(),
            overdue_heading: "Overdue loans".to_string(),
            overdue_empty_label: "No overdue loans — well done!".to_string(),
            overdue_threshold_days: 30,
            days_label: "days".to_string(),
            overdue_badge_label: "Overdue".to_string(),
            gaps_filter_active: false,
            gaps_series: Vec::new(),
            gaps_heading: "Series with gaps".to_string(),
            gaps_empty_label: "No incomplete series — your collection is whole!".to_string(),
            gaps_missing_label: "Missing".to_string(),
            recent_cataloged_filter_active: false,
            recent_cataloged_titles: Vec::new(),
            recent_cataloged_heading: "Recently cataloged (last 7 days)".to_string(),
            recent_cataloged_empty_label: "No recent additions in the last 7 days — nothing new to catalog yet".to_string(),
            recent_returns_filter_active: false,
            recent_returns: Vec::new(),
            recent_returns_heading: "Recently returned (last 7 days)".to_string(),
            recent_returns_empty_label: "No recent returns in the last 7 days — quiet week!".to_string(),
            show_value_indicator: false,
            value_indicator_label: "Library estimated value".to_string(),
            value_indicator_amount: String::new(),
            value_indicator_cta: "See breakdown".to_string(),
            show_audit_indicator: false,
            audit_indicator_label: "Volumes to check".to_string(),
            audit_indicator_count: 0,
            audit_indicator_cta: "Open audit".to_string(),
            show_no_volumes_chip: false,
            no_volumes_filter_active: false,
            label_no_volumes: "Titles without volumes".to_string(),
            show_no_cover_chip: false,
            no_cover_filter_active: false,
            label_no_cover_filter: "Titles without cover".to_string(),
            show_french_to_check_chip: false,
            french_to_check_filter_active: false,
            label_french_to_check: "French to check".to_string(),
        }
    }

    fn make_test_home_template(role: &str, loans_link_visible: bool) -> HomeTemplate {
        make_test_home_template_with_counts(role, loans_link_visible, 5, 8, 2)
    }

    /// Story 9-2 — build a template with a populated `recent_additions` list.
    /// Reuses the counts factory so glance-card assertions stay possible too.
    fn make_test_home_template_with_recent(
        role: &str,
        recent: Vec<crate::models::title::SearchResult>,
    ) -> HomeTemplate {
        let mut t = make_test_home_template_with_counts(role, false, 5, 8, 2);
        t.recent_additions = recent;
        t
    }

    fn fake_search_result(id: u64, title: &str) -> crate::models::title::SearchResult {
        crate::models::title::SearchResult {
            id,
            title: title.to_string(),
            subtitle: None,
            media_type: "book".to_string(),
            genre_name: "Roman".to_string(),
            primary_contributor: Some("Test Author".to_string()),
            volume_count: 1,
            cover_image_url: None,
            publication_date: None,
            dewey_code: None,
            created_at: None,
            last_added_at: None,
            tome_positions: Vec::new(),
        }
    }

    fn fake_search_result_full(
        id: u64,
        title: &str,
        contributor: &str,
        year: i32,
        cover_url: &str,
    ) -> crate::models::title::SearchResult {
        crate::models::title::SearchResult {
            id,
            title: title.to_string(),
            subtitle: Some("Le sous-titre".to_string()),
            media_type: "book".to_string(),
            genre_name: "Roman".to_string(),
            primary_contributor: Some(contributor.to_string()),
            volume_count: 1,
            cover_image_url: Some(cover_url.to_string()),
            publication_date: chrono::NaiveDate::from_ymd_opt(year, 6, 15),
            dewey_code: None,
            created_at: None,
            last_added_at: None,
            tome_positions: Vec::new(),
        }
    }

    /// Story 9-3 (CR #265 reshape) — build a HomeTemplate with
    /// `stats_by_genre` from a pre-built Vec of visible slices. Caller
    /// can flip `lang` post-construction for FR-formatting tests.
    fn make_test_home_template_with_stats(
        role: &str,
        stats: Vec<StatsByGenreRow>,
    ) -> HomeTemplate {
        let mut t = make_test_home_template_with_counts(role, false, 5, 8, 2);
        let total: i64 = stats.iter().map(|s| s.count).sum();
        t.stats_by_genre = StatsByGenreDonut {
            visible: stats,
            other: None,
            total,
            total_label: total.to_string(),
            center_caption: "titles".to_string(),
            aria_summary: "Catalog by genre".to_string(),
            data_json: format!(r#"{{"slices":[],"total":{}}}"#, total),
        };
        t.stats_by_genre_heading = "By genre".to_string();
        t
    }

    /// Story 9-3 (CR #265 reshape) — deterministic donut-slice factory.
    /// `color` defaults to indigo-500 so callers don't need to spell it
    /// out unless the test specifically wants palette-rotation behavior.
    fn fake_genre_stat_row(
        id: u64,
        name: &str,
        count_label: &str,
        percent_label: &str,
        count: i64,
    ) -> StatsByGenreRow {
        StatsByGenreRow {
            id,
            name: name.to_string(),
            count,
            count_label: count_label.to_string(),
            percent_label: percent_label.to_string(),
            color: "#6366f1".to_string(),
        }
    }

    /// Story 9-4 — build a HomeTemplate with indicator data. Caller
    /// controls all 9-4 surfaces directly so tests don't coordinate
    /// with the SQL → handler pipeline.
    pub(crate) fn make_test_home_template_with_indicators(
        role: &str,
        indicator_tags: Vec<IndicatorTag>,
        unshelved_filter_active: bool,
        unshelved_volumes: Vec<crate::models::volume::UnshelvedVolumeRow>,
    ) -> HomeTemplate {
        let mut t = make_test_home_template_with_counts(role, false, 5, 8, 2);
        t.indicator_tags = indicator_tags;
        t.unshelved_filter_active = unshelved_filter_active;
        t.unshelved_volumes = unshelved_volumes;
        t
    }

    pub(crate) fn fake_indicator_tag(label: &str, count: u64, filter_name: &str, is_active: bool) -> IndicatorTag {
        IndicatorTag {
            label: label.to_string(),
            count,
            filter_name: filter_name.to_string(),
            href: format!("/?filter={filter_name}"),
            is_active,
            clear_aria_label: format!("Clear filter: {label}"),
        }
    }

    pub(crate) fn fake_unshelved_row(volume_id: u64, label: &str, title_id: u64, title: &str, author: &str) -> crate::models::volume::UnshelvedVolumeRow {
        crate::models::volume::UnshelvedVolumeRow {
            id: volume_id,
            label: label.to_string(),
            title_id,
            title: title.to_string(),
            primary_contributor: Some(author.to_string()),
            media_type: "book".to_string(),
        }
    }

    /// Story 9-5 — deterministic LoanWithDetails factory for handler
    /// render tests. Sentinel `loaned_at` is never surfaced; only
    /// duration_days drives the row coloring.
    pub(crate) fn fake_loan_with_details(
        borrower_id: u64,
        borrower_name: &str,
        volume_label: &str,
        title_name: &str,
        duration_days: i64,
    ) -> crate::models::loan::LoanWithDetails {
        crate::models::loan::LoanWithDetails {
            id: 1,
            volume_id: 1,
            borrower_id,
            borrower_name: borrower_name.to_string(),
            volume_label: volume_label.to_string(),
            title_name: title_name.to_string(),
            loaned_on: chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            loaned_at: chrono::NaiveDate::from_ymd_opt(2026, 1, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            duration_days,
        }
    }

    #[test]
    fn test_home_template_renders() {
        let template = make_test_home_template("anonymous", false);
        let rendered = template.render().unwrap();
        assert!(rendered.contains("mybibli"));
        assert!(rendered.contains("search-field"));
        assert!(rendered.contains("browse-results"));
    }

    /// Story 9-1 AC5 + AC8c: anonymous render contains the glance card,
    /// shows the three counts, NEVER leaks `href="/loans"`, and the
    /// aria-describedby + sr-only sign-in hint coexist (linkage check).
    #[test]
    fn home_anonymous_renders_glance_no_loans_link() {
        let template = make_test_home_template("anonymous", false);
        let html = template.render().expect("render");

        // Card header
        assert!(html.contains("id=\"collection-glance\""), "card section is present");
        assert!(html.contains("Collection at a glance"), "heading rendered");
        assert!(html.contains("aria-labelledby=\"glance-heading\""), "section labelledby set");
        assert!(html.contains("id=\"glance-heading\""), "heading id present (labelledby target)");

        // Three counts visible
        assert!(html.contains("5 titles"), "titles label rendered");
        assert!(html.contains("8 volumes"), "volumes label rendered");
        assert!(html.contains("2 active loans"), "active loans label rendered");

        // CRITICAL: no anonymous loan link leak
        assert!(
            !html.contains("href=\"/loans\""),
            "anonymous render must not contain href=\"/loans\" — got:\n{}",
            // Trim noise to keep the failure message readable when something regresses
            html.lines()
                .filter(|l| l.contains("loan"))
                .collect::<Vec<_>>()
                .join("\n")
        );

        // Aria linkage (AC8c iii): the aria-describedby reference and the
        // span carrying its target id BOTH exist, AND the target carries
        // the sr-only class and the sign-in hint text.
        assert!(
            html.contains("aria-describedby=\"glance-loans-hint\""),
            "anonymous render must wire aria-describedby on the loan-count span"
        );
        assert!(
            html.contains("id=\"glance-loans-hint\""),
            "anonymous render must include the aria-describedby target span"
        );
        assert!(html.contains("sr-only"), "hint span must be screen-reader-only");
        assert!(
            html.contains("Sign in to view loans"),
            "hint span must carry the sign-in i18n text"
        );
    }

    /// Story 9-1 AC8d: librarian render exposes the /loans link AND
    /// does NOT contain the orphan aria-describedby reference.
    ///
    /// Assertions are scoped to the glance card slice — the nav bar also
    /// renders `href="/loans"` for librarian/admin roles, so a global
    /// `html.contains` would silently pass even if the card itself regressed.
    #[test]
    fn home_librarian_renders_glance_with_loans_link() {
        let template = make_test_home_template("librarian", true);
        let html = template.render().expect("render");
        let card = glance_card_slice(&html);

        assert!(
            card.contains("href=\"/loans\""),
            "librarian render must link the glance loan count to /loans (scoped to the card slice, not the nav bar)"
        );
        assert!(
            card.contains("2 active loans"),
            "loan label still rendered inside the card link"
        );

        // No orphan aria-describedby reference (the hint span is only emitted
        // for anonymous users; emitting it for librarian would be dead markup).
        assert!(
            !card.contains("aria-describedby=\"glance-loans-hint\""),
            "librarian render must not carry the anonymous-only aria-describedby reference"
        );
        assert!(
            !card.contains("id=\"glance-loans-hint\""),
            "librarian render must not emit the orphan hint span"
        );
    }

    /// Story 9-1 AC3 regression guard: the card MUST render even when every
    /// count is zero. A future regression that adds `{% if count > 0 %}`
    /// inside the template would slip past the other render tests (which
    /// hardcode 5/8/2). This test pins the no-hide invariant.
    #[test]
    fn home_renders_glance_with_all_zero_counts() {
        let template =
            make_test_home_template_with_counts("anonymous", false, 0, 0, 0);
        let html = template.render().expect("render");
        let card = glance_card_slice(&html);

        // The card structure is intact even with zeros.
        assert!(html.contains("id=\"collection-glance\""), "card section present");
        assert!(html.contains("Collection at a glance"), "heading rendered");

        // Each zero-count label still appears inside the card. We assert on
        // the card slice (not the whole HTML) so a stray "0 titles" elsewhere
        // wouldn't mask a missing card.
        assert!(card.contains("0 titles"), "0-titles label rendered inside the card");
        assert!(card.contains("0 volumes"), "0-volumes label rendered inside the card");
        assert!(
            card.contains("0 active loans"),
            "0-active-loans label rendered inside the card"
        );

        // Anonymous + zero loans still produces the aria-describedby hint
        // (the no-link path) — verifies the {% if loans_link_visible %} branch
        // is evaluated on visibility, not on count.
        assert!(
            card.contains("aria-describedby=\"glance-loans-hint\""),
            "anonymous + zero loans still emits the sign-in hint reference"
        );
    }

    /// Story 9-2 — Recent additions section renders one `<article>` per item
    /// in input order, scoped to the section to avoid false positives from
    /// the browse-results loop that may render the same markup.
    #[test]
    fn home_renders_recent_additions_with_three_items() {
        let recent = vec![
            fake_search_result(1, "Title One"),
            fake_search_result(2, "Title Two"),
            fake_search_result(3, "Title Three"),
        ];
        let template = make_test_home_template_with_recent("anonymous", recent);
        let html = template.render().expect("render");
        let section = recent_additions_slice(&html);

        // Exactly 3 article cards inside the section.
        let card_count = section.matches("class=\"title-card group\"").count();
        assert_eq!(
            card_count, 3,
            "expected 3 <article class=\"title-card group\"> blocks inside #recent-additions, got {card_count}"
        );

        // Each title appears in input order.
        let pos_one = section.find("Title One").expect("Title One missing");
        let pos_two = section.find("Title Two").expect("Title Two missing");
        let pos_three = section.find("Title Three").expect("Title Three missing");
        assert!(
            pos_one < pos_two && pos_two < pos_three,
            "items must appear in input order; got positions {pos_one}, {pos_two}, {pos_three}"
        );

        // Each card links to /title/:id with the right ID.
        assert!(section.contains("href=\"/title/1\""));
        assert!(section.contains("href=\"/title/2\""));
        assert!(section.contains("href=\"/title/3\""));

        // Empty-state text must NOT appear when items are present.
        assert!(
            !section.contains("No recent additions yet"),
            "empty-state text leaked into a populated section"
        );
    }

    /// Story 9-2 — the section MUST render even when the catalog is empty.
    /// AC5 mandates an inline empty-state instead of hiding the section.
    ///
    /// Assertions are scoped to the section slice wherever possible — only
    /// the `id="recent-additions"` substring lives in the opening tag (which
    /// is OUTSIDE the slice) and must be checked on the whole HTML.
    #[test]
    fn home_renders_recent_additions_empty_state() {
        let template = make_test_home_template_with_recent("anonymous", Vec::new());
        let html = template.render().expect("render");
        let section = recent_additions_slice(&html);

        // Opening tag — only assertion that legitimately runs on the whole HTML
        // (the slice helper returns content INSIDE the section).
        assert!(html.contains("id=\"recent-additions\""), "section is rendered");

        // Heading lives inside the section — assert ON the slice so a structural
        // break (early-closed section) would fail this test.
        assert!(
            section.contains("Recent additions"),
            "section heading must be inside #recent-additions"
        );

        // No <article> elements inside the section.
        assert!(
            !section.contains("class=\"title-card group\""),
            "empty list must not emit any article cards"
        );

        // The empty-state copy is present with the convention's `py-12` padding
        // (matches home.html browse-results empty, locations.html, series_list.html).
        assert!(
            section.contains("No recent additions yet"),
            "empty-state copy missing"
        );
        assert!(
            section.contains("py-12"),
            "empty-state must use py-12 padding (project convention)"
        );
    }

    /// Issue #109 — exercise the `{% if let Some(d) = item.publication_date %}`
    /// branch in the recent-additions card template. The lean factory leaves
    /// all three optionals `None`; without this test a future change that
    /// broke the `Some(d)` rendering (wrong format string, missing escape)
    /// would slip past the existing render tests.
    #[test]
    fn home_renders_recent_additions_with_full_metadata() {
        let recent = vec![fake_search_result_full(
            42,
            "Pleine métadonnée",
            "J. Dupont",
            2024,
            "/covers/cache/full-title.jpg",
        )];
        let template = make_test_home_template_with_recent("anonymous", recent);
        let html = template.render().expect("render");
        let section = recent_additions_slice(&html);

        // publication_date Some-branch — `· YYYY` separator appears in the meta line.
        assert!(
            section.contains("· 2024"),
            "publication_date Some-branch must render the `· YYYY` separator"
        );

        // cover_image_url Some-branch — the URL ends up in the rendered HTML
        // (the cover macro emits an <img src="..."> when the URL is non-empty).
        assert!(
            section.contains("/covers/cache/full-title.jpg"),
            "cover_image_url Some-branch must propagate the URL into the markup"
        );

        // primary_contributor Some-branch — name appears (already covered by
        // the lean factory, but re-asserted here to keep the test self-contained).
        assert!(
            section.contains("J. Dupont"),
            "primary_contributor Some-branch must render the name"
        );
    }

    /// Story 9-2 AC1 regression guard — `#collection-glance` (story 9-1) must
    /// render BEFORE `#recent-additions` (story 9-2) in document order. This
    /// invariant was violated in the first implementation pass and caught
    /// in manual smoke testing; this test prevents the same regression
    /// recurring silently.
    #[test]
    fn home_renders_glance_above_recent_additions() {
        let template = make_test_home_template_with_recent(
            "anonymous",
            vec![fake_search_result(1, "Test Title")],
        );
        let html = template.render().expect("render");

        let glance_pos = html
            .find("id=\"collection-glance\"")
            .expect("collection-glance section must be rendered");
        let recent_pos = html
            .find("id=\"recent-additions\"")
            .expect("recent-additions section must be rendered");

        assert!(
            glance_pos < recent_pos,
            "AC1: collection-glance ({glance_pos}) must appear before recent-additions ({recent_pos}) in document order"
        );
    }

    #[test]
    fn is_singular_french_treats_zero_and_one_as_singular() {
        // CLDR: French maps 0 and 1 to the singular form.
        assert!(is_singular("fr", 0), "FR: 0 → singular");
        assert!(is_singular("fr", 1), "FR: 1 → singular");
        assert!(!is_singular("fr", 2), "FR: 2 → plural");
        assert!(!is_singular("fr", 100), "FR: 100 → plural");
    }

    #[test]
    fn is_singular_english_treats_only_one_as_singular() {
        assert!(!is_singular("en", 0), "EN: 0 → plural");
        assert!(is_singular("en", 1), "EN: 1 → singular");
        assert!(!is_singular("en", 2), "EN: 2 → plural");
    }

    #[test]
    fn is_singular_unknown_locale_falls_back_to_english_rule() {
        assert!(!is_singular("de", 0), "unknown locale: 0 → plural (EN fallback)");
        assert!(is_singular("de", 1), "unknown locale: 1 → singular");
    }

    // ─── Story 9-3 — Stats by genre render tests ──────────────────────

    /// AC10d — populated case. Section appears with three rows in input
    /// order; each row carries the genre name, count label, and EN
    /// percentage label. Assertions are scoped to the `#stats-by-genre`
    /// slice so a same-string match elsewhere on the page (e.g., a genre
    /// name in the filter pills) cannot mask a regression.
    #[test]
    fn home_renders_stats_by_genre_with_three_rows() {
        let stats = vec![
            fake_genre_stat_row(1, "Roman", "12 titles", "60.0%", 12),
            fake_genre_stat_row(2, "BD", "5 titles", "25.0%", 5),
            fake_genre_stat_row(3, "Essai", "3 titles", "15.0%", 3),
        ];
        let template = make_test_home_template_with_stats("anonymous", stats);
        let html = template.render().expect("render");
        let slice = stats_by_genre_slice(&html);

        // Section + heading visible.
        assert!(slice.contains("id=\"stats-by-genre-heading\""));
        assert!(slice.contains("By genre"));

        // Each row contributes its name, count, and percentage to the slice.
        for (name, count, pct, link) in [
            ("Roman", "12 titles", "60.0%", "/?filter=genre:1"),
            ("BD", "5 titles", "25.0%", "/?filter=genre:2"),
            ("Essai", "3 titles", "15.0%", "/?filter=genre:3"),
        ] {
            assert!(slice.contains(name), "row for {name} must appear in slice");
            assert!(slice.contains(count), "count {count} for {name} must appear");
            assert!(slice.contains(pct), "percent {pct} for {name} must appear");
            assert!(
                slice.contains(&format!("href=\"{link}\"")),
                "row link {link} for {name} must point at /?filter=genre:<id>"
            );
        }

        // CR #265: donut canvas + legend dots replace the <progress> bars.
        // Locks the new DOM shape: a <canvas> wrapped in a div carrying
        // data-stats-json, and SVG legend dots with fill="..." (CSP-clean
        // alternative to inline style="background-color:...").
        assert!(
            slice.contains("id=\"stats-by-genre-canvas\""),
            "donut canvas must render under #stats-by-genre"
        );
        assert!(
            slice.contains("data-stats-json="),
            "canvas wrapper carries the JSON payload Chart.js consumes"
        );
        assert!(
            slice.contains("<svg"),
            "legend dots are inline SVGs with fill attribute"
        );
        assert!(
            !slice.contains("<progress"),
            "<progress> bars belong to the old shape and must not regress"
        );

        // Document order inside the slice — Roman before BD before Essai.
        let pos_roman = slice.find("Roman").expect("Roman row position");
        let pos_bd = slice.find("BD").expect("BD row position");
        let pos_essai = slice.find("Essai").expect("Essai row position");
        assert!(pos_roman < pos_bd && pos_bd < pos_essai);
    }

    /// AC4 — empty Vec means the entire `<section id="stats-by-genre">` is
    /// NOT emitted. A future regression that wraps the section in
    /// `{% if true %}` would slip past the populated test; only this one
    /// catches it.
    #[test]
    fn home_renders_stats_by_genre_empty_section_hidden() {
        let template = make_test_home_template_with_stats("anonymous", vec![]);
        let html = template.render().expect("render");

        assert!(
            !html.contains("id=\"stats-by-genre\""),
            "empty stats_by_genre Vec must hide the section entirely (AC4)"
        );
        assert!(
            !html.contains("id=\"stats-by-genre-heading\""),
            "empty stats_by_genre Vec must not emit the heading either"
        );
    }

    /// AC10f — `#recent-additions` (story 9-2) must render BEFORE
    /// `#stats-by-genre` (story 9-3) in document order. Mirrors the 9-2
    /// review-fix `home_renders_glance_above_recent_additions` invariant
    /// and prevents the same kind of silent template re-ordering.
    #[test]
    fn home_renders_recent_additions_above_stats_by_genre() {
        let mut template = make_test_home_template_with_stats(
            "anonymous",
            vec![fake_genre_stat_row(1, "Roman", "1 title", "100.0%", 1)],
        );
        // Force `recent_additions` to be non-empty so the section renders.
        template.recent_additions = vec![fake_search_result(42, "Sample Title")];
        let html = template.render().expect("render");

        let recent_pos = html
            .find("id=\"recent-additions\"")
            .expect("recent-additions section must be rendered");
        let stats_pos = html
            .find("id=\"stats-by-genre\"")
            .expect("stats-by-genre section must be rendered");
        assert!(
            recent_pos < stats_pos,
            "AC1: recent-additions ({recent_pos}) must appear before stats-by-genre ({stats_pos})"
        );
    }

    /// AC7 — the rendered `#stats-by-genre` slice is byte-identical for
    /// anonymous and librarian roles. No role-gated columns, no
    /// conditional markup. If a future story adds e.g. an admin-only
    /// "delete genre" affordance to a row, this test will fail and force
    /// the dev to either lift it out of the section or branch in the
    /// handler (not in SQL — keeping the model role-agnostic per AC7).
    #[test]
    fn home_stats_by_genre_byte_identical_for_anonymous_and_librarian() {
        let stats = || {
            vec![
                fake_genre_stat_row(1, "Roman", "12 titles", "60.0%", 12),
                fake_genre_stat_row(2, "BD", "5 titles", "25.0%", 5),
            ]
        };
        let html_anon = make_test_home_template_with_stats("anonymous", stats())
            .render()
            .expect("render anon");
        let html_lib = make_test_home_template_with_stats("librarian", stats())
            .render()
            .expect("render librarian");

        assert_eq!(
            stats_by_genre_slice(&html_anon),
            stats_by_genre_slice(&html_lib),
            "AC7: stats-by-genre slice must be identical across roles"
        );
    }

    /// AC9 — French formatting uses comma decimal separator + NBSP before
    /// `%`. The test feeds pre-formatted FR labels through the template;
    /// `format_percent` itself is unit-tested in `src/utils.rs`. The
    /// invariants checked here: (a) the FR percent string makes it into
    /// the rendered HTML unaltered, (b) the EN-style `33.3%` does NOT
    /// leak (catches a future "let's strip diacritics for safety"
    /// refactor that would silently break FR typography).
    #[test]
    fn home_renders_stats_by_genre_french_uses_nbsp_and_comma() {
        let stats = vec![
            fake_genre_stat_row(1, "Roman", "12 titres", "60,0\u{00A0}%", 12),
            fake_genre_stat_row(2, "BD", "8 titres", "40,0\u{00A0}%", 8),
        ];
        let mut template = make_test_home_template_with_stats("anonymous", stats);
        template.base.lang = "fr".to_string();
        template.stats_by_genre_heading = "Par genre".to_string();
        let html = template.render().expect("render");
        let slice = stats_by_genre_slice(&html);

        // FR percentages with comma + NBSP appear verbatim.
        assert!(
            slice.contains("60,0\u{00A0}%"),
            "expected FR percent '60,0 %' (comma + NBSP) in slice; got:\n{slice}"
        );
        assert!(slice.contains("40,0\u{00A0}%"));
        // EN form must not leak.
        assert!(
            !slice.contains("60.0%"),
            "EN-style '60.0%' must not appear when FR labels are passed"
        );
    }

    /// CR #265: the donut canvas carries an aria-label that summarizes
    /// the chart contents for screen readers (replacing the per-`<progress>`
    /// aria-label of the bar-chart shape). The helper assembles the
    /// summary server-side via `dashboard.stats_by_genre.aria_summary`.
    #[test]
    fn home_donut_canvas_aria_label_is_set() {
        let stats = vec![fake_genre_stat_row(7, "Roman", "12 titles", "60.0%", 12)];
        let template = make_test_home_template_with_stats("anonymous", stats);
        let html = template.render().expect("render");
        let slice = stats_by_genre_slice(&html);
        assert!(
            slice.contains("id=\"stats-by-genre-canvas\""),
            "donut canvas must render; got slice:\n{slice}"
        );
        assert!(
            slice.contains("aria-label="),
            "canvas must carry an aria-label summary; got slice:\n{slice}"
        );
    }

    // ─── Story 9-4 — Handler render tests (AC11d) ─────────────────────

    /// AC2 anonymous-no-leak: `#what-needs-attention` section + the
    /// per-tag id MUST NOT appear in anonymous-rendered HTML. The
    /// handler-side guard zeros out indicator data for anonymous; this
    /// test locks the template-side invariant: empty Vec → section
    /// hidden by `{% if !indicator_tags.is_empty() %}`.
    #[test]
    fn home_anonymous_does_not_render_attention_section() {
        let template = make_test_home_template_with_indicators(
            "anonymous",
            Vec::new(),
            false,
            Vec::new(),
        );
        let html = template.render().expect("render");
        assert!(
            !html.contains("id=\"what-needs-attention\""),
            "anonymous render must not include the indicator section; got HTML containing it"
        );
        assert!(
            !html.contains("id=\"filter-tag-unshelved\""),
            "anonymous render must not include any filter-tag pill"
        );
    }

    /// AC1 + AC3 default-state: librarian sees the section + the
    /// unshelved pill in default (count) state with the correct href.
    #[test]
    fn home_librarian_renders_attention_section_with_unshelved_tag() {
        let tags = vec![fake_indicator_tag("Unshelved volumes", 7, "unshelved", false)];
        let template = make_test_home_template_with_indicators("librarian", tags, false, Vec::new());
        let html = template.render().expect("render");
        let slice = attention_section_slice(&html);

        assert!(slice.contains("id=\"attention-heading\""));
        assert!(slice.contains("id=\"filter-tag-unshelved\""));
        assert!(
            slice.contains("href=\"/?filter=unshelved\""),
            "default state href must navigate to /?filter=unshelved; slice:\n{slice}"
        );
        assert!(
            slice.contains("aria-label=\"Unshelved volumes: 7\""),
            "default state aria-label carries label + count; slice:\n{slice}"
        );
        assert!(slice.contains(">7<"), "count badge value must be visible");
    }

    /// AC3 active-state: when the unshelved filter is active, the pill
    /// renders with `href="/"`, the visible "×" character, and the
    /// clear-action aria-label (NOT the count aria-label).
    #[test]
    fn home_librarian_renders_unshelved_tag_in_active_state_when_filter_active() {
        let tags = vec![fake_indicator_tag("Unshelved volumes", 7, "unshelved", true)];
        let template = make_test_home_template_with_indicators("librarian", tags, true, vec![
            fake_unshelved_row(101, "V8001", 1, "Sample Title", "Sample Author"),
        ]);
        let html = template.render().expect("render");
        let slice = attention_section_slice(&html);

        assert!(slice.contains("id=\"filter-tag-unshelved\""));
        assert!(
            slice.contains("href=\"/\""),
            "active state href must clear the filter (return to /); slice:\n{slice}"
        );
        assert!(slice.contains("&times;"), "active state must show ×");
        assert!(
            slice.contains("aria-label=\"Clear filter: Unshelved volumes\""),
            "active state aria-label must carry the clear-action copy; slice:\n{slice}"
        );
        // And the default-state aria-label must NOT leak.
        assert!(!slice.contains("aria-label=\"Unshelved volumes: 7\""));
    }

    /// AC3 zero-count rule from the template side: empty
    /// `indicator_tags` Vec hides the section even for librarian role.
    /// This is the regression guard a future template edit that drops
    /// the `{% if %}` would trip.
    #[test]
    fn home_librarian_zero_count_hides_attention_section() {
        let template =
            make_test_home_template_with_indicators("librarian", Vec::new(), false, Vec::new());
        let html = template.render().expect("render");
        assert!(
            !html.contains("id=\"what-needs-attention\""),
            "empty indicator_tags Vec must hide the section even for librarian"
        );
    }

    /// AC6 mutual exclusion: when `unshelved_filter_active=true`, the
    /// `#unshelved-list` section appears AND `#recent-additions` MUST
    /// be absent. Mirrors story 9-3's render-time invariant pattern.
    #[test]
    fn home_librarian_unshelved_filter_active_renders_unshelved_list_not_recent_additions() {
        let tags = vec![fake_indicator_tag("Unshelved volumes", 3, "unshelved", true)];
        let template = make_test_home_template_with_indicators(
            "librarian",
            tags,
            true,
            vec![
                fake_unshelved_row(201, "V8101", 1, "Title One", "Author One"),
                fake_unshelved_row(202, "V8102", 2, "Title Two", "Author Two"),
                fake_unshelved_row(203, "V8103", 3, "Title Three", "Author Three"),
            ],
        );
        let html = template.render().expect("render");

        assert!(
            html.contains("id=\"unshelved-list\""),
            "AC6: unshelved-list must be present when filter is active"
        );
        assert!(
            !html.contains("id=\"recent-additions\""),
            "AC6: recent-additions MUST NOT coexist with unshelved-list"
        );
        // Each row carries the V-code, title, and a link to /title/<id>.
        assert!(html.contains("V8101"));
        assert!(html.contains("V8102"));
        assert!(html.contains("Title One"));
        assert!(html.contains("href=\"/title/1\""));
        assert!(html.contains("href=\"/title/2\""));
    }

    // CR #120 — AC5 single-active-filter contract: when `?filter=overdue`
    // (or `?filter=unshelved`) is active, concurrent `?q=X&sort=Y` params
    // are ignored — the indicator-list slot drives the response and the
    // legacy search-fragment branch short-circuits. The handler enforces
    // this by setting `query = String::new()` and `has_filter = false`
    // when an indicator filter is active (see home.rs:376-379), which
    // keeps `results = None`. These tests lock the symptom at the
    // template layer: when `results = None` and the indicator is active,
    // #browse-results renders only its empty shell — no `.browse-table`
    // and no `.title-card` content — and #recent-additions does not
    // coexist with the indicator list. A future handler regression that
    // accidentally populates `results` would fire these.
    #[test]
    fn home_overdue_filter_active_with_concurrent_query_does_not_render_search_results() {
        let mut t = make_test_home_template_with_counts("librarian", true, 10, 20, 5);
        t.overdue_filter_active = true;
        t.overdue_loans = vec![fake_loan_with_details(
            1, "Alice", "V0001", "Sample Title", 35,
        )];
        // Simulate the post-handler state on `?filter=overdue&q=foo&sort=date`:
        // handler cleared query, never ran search → results stays None.
        t.query = String::new();
        t.active_filter = String::new();
        t.results = None;

        let html = t.render().expect("render");

        // Indicator path is the one that wins.
        assert!(
            html.contains("id=\"overdue-list\""),
            "AC5: overdue-list must render when filter is active"
        );
        assert!(html.contains("Alice"));
        assert!(html.contains("V0001"));
        assert!(html.contains("Sample Title"));

        // 3-way mutual exclusion guard.
        assert!(
            !html.contains("id=\"recent-additions\""),
            "AC5: recent-additions MUST NOT coexist with overdue-list"
        );

        // AC5 short-circuit lock: #browse-results stays in the DOM (it's
        // the HTMX swap target), but NO search-content children render.
        assert!(
            html.contains("id=\"browse-results\""),
            "browse-results shell stays in DOM (HTMX target)"
        );
        assert!(
            !html.contains("class=\"browse-table\""),
            "AC5: no .browse-table when overdue filter is active (results=None)"
        );
        assert!(
            !html.contains("class=\"title-card\""),
            "AC5: no .title-card when overdue filter is active (results=None)"
        );
    }

    #[test]
    fn home_unshelved_filter_active_with_concurrent_query_does_not_render_search_results() {
        // Symmetric of the overdue test above — same AC5 contract,
        // unshelved branch.
        let tags = vec![fake_indicator_tag("Unshelved volumes", 1, "unshelved", true)];
        let mut t = make_test_home_template_with_indicators(
            "librarian",
            tags,
            true,
            vec![fake_unshelved_row(101, "V8001", 1, "Sample Title", "Sample Author")],
        );
        t.query = String::new();
        t.active_filter = String::new();
        t.results = None;

        let html = t.render().expect("render");

        assert!(html.contains("id=\"unshelved-list\""));
        assert!(html.contains("V8001"));
        assert!(!html.contains("id=\"recent-additions\""));
        assert!(html.contains("id=\"browse-results\""));
        assert!(
            !html.contains("class=\"browse-table\""),
            "AC5: no .browse-table when unshelved filter is active"
        );
        assert!(
            !html.contains("class=\"title-card\""),
            "AC5: no .title-card when unshelved filter is active"
        );
    }

    /// AC6 defensive empty-state: `unshelved_filter_active=true` AND
    /// `unshelved_volumes.is_empty()` (count > 0 but a race emptied the
    /// list) renders the inline empty-state copy inside `#unshelved-list`,
    /// NOT a hidden section.
    #[test]
    fn home_librarian_unshelved_list_empty_renders_inline_empty_state() {
        let tags = vec![fake_indicator_tag("Unshelved volumes", 1, "unshelved", true)];
        let template =
            make_test_home_template_with_indicators("librarian", tags, true, Vec::new());
        let html = template.render().expect("render");

        assert!(html.contains("id=\"unshelved-list\""));
        assert!(
            html.contains("No unshelved volumes"),
            "empty list must show the inline empty-state copy"
        );
        assert!(!html.contains("id=\"recent-additions\""));
    }

    /// AC11e: FilterTag macro's internal default-state guard. Build a
    /// template where the section is FORCED to render (non-empty
    /// `indicator_tags` Vec containing exactly one tag with count=0
    /// AND is_active=false) and verify the pill itself does NOT
    /// appear — the macro hides it under the "default state with no
    /// items to show" rule (UX-DR4 zero-count).
    ///
    /// Rationale: `build_indicator_tags` already filters zero-count
    /// tags out of the Vec in the default-state path, but the macro's
    /// internal guard is a second defensive layer. A future helper
    /// that skips the filter would still benefit from the macro's
    /// guard. This test locks that contract independently of the helper.
    #[test]
    fn filter_tag_macro_hides_zero_count_pill_even_when_section_renders() {
        let tags = vec![fake_indicator_tag("Unshelved volumes", 0, "unshelved", false)];
        let template = make_test_home_template_with_indicators(
            "librarian",
            tags,
            false,
            Vec::new(),
        );
        let html = template.render().expect("render");

        // Section heading IS rendered (Vec is non-empty, section gate
        // passes), but the pill itself is hidden by the macro guard.
        assert!(
            html.contains("id=\"what-needs-attention\""),
            "section gate is open (Vec non-empty); should render"
        );
        assert!(
            !html.contains("id=\"filter-tag-unshelved\""),
            "macro must hide zero-count default-state pill: AC3 zero-count rule"
        );
    }

    // ─── Code-review follow-ups (2026-05-02) ──────────────────────────

    /// P4 — FilterTag 4-state matrix corner: count=0 × is_active=true.
    /// Per the post-merge UX fix (P1), this state DOES render — the
    /// active-state pill is the user's only visible escape hatch when
    /// they're on `/?filter=unshelved` and the count just dropped to 0.
    /// Without this rendering, a librarian who shelves the last
    /// unshelved volume gets stranded with no ✕ to clear the filter.
    /// This test locks the new contract.
    #[test]
    fn filter_tag_macro_renders_active_pill_even_when_count_is_zero() {
        let tags = vec![fake_indicator_tag("Unshelved volumes", 0, "unshelved", true)];
        let template = make_test_home_template_with_indicators(
            "librarian",
            tags,
            true,
            Vec::new(),
        );
        let html = template.render().expect("render");
        let slice = attention_section_slice(&html);

        // Active pill IS present — even though count is 0.
        assert!(
            slice.contains("id=\"filter-tag-unshelved\""),
            "active-state pill must render even at count=0; got slice:\n{slice}"
        );
        assert!(
            slice.contains("href=\"/\""),
            "active-state pill clears the filter (returns to /); slice:\n{slice}"
        );
        assert!(
            slice.contains("&times;"),
            "active-state pill shows × to escape the filter"
        );
    }

    /// P2 — AC1 placement regression guard. `#what-needs-attention`
    /// MUST appear BEFORE `#collection-glance` in document order
    /// (actionable indicators outrank informational stats for a
    /// librarian). Mirrors the 9-2 review-fix
    /// `home_renders_glance_above_recent_additions` pattern.
    #[test]
    fn home_renders_what_needs_attention_above_collection_glance() {
        let tags = vec![fake_indicator_tag("Unshelved volumes", 3, "unshelved", false)];
        let template =
            make_test_home_template_with_indicators("librarian", tags, false, Vec::new());
        let html = template.render().expect("render");

        let attention_pos = html
            .find("id=\"what-needs-attention\"")
            .expect("attention section must be rendered");
        let glance_pos = html
            .find("id=\"collection-glance\"")
            .expect("collection-glance section must be rendered");
        assert!(
            attention_pos < glance_pos,
            "AC1: what-needs-attention ({attention_pos}) must appear before collection-glance ({glance_pos})"
        );
    }

    // Story 9-5 + 9-6 indicator render tests extracted to
    // `src/routes/home_indicator_tests.rs` per Foundation Rule #12 LOC
    // budget (story 9-6 AC15). Test factory + fake helpers above are
    // marked `pub(crate)` so the sibling module can import them.
}
