use askama::Template;
use axum::Extension;
use axum::extract::{OriginalUri, Query, State};
use axum::http::header;
use axum::response::{Html, IntoResponse};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::HxRequest;
use crate::middleware::locale::Locale;
use crate::models::PaginatedList;
use crate::models::genre::GenreModel;
use crate::models::title::SearchResult;
use crate::models::volume_state::VolumeStateModel;
use crate::routes::home_indicators::{
    IndicatorFilter, IndicatorTag, build_indicator_tags, parse_indicator_filter,
};
use crate::routes::home_stats_by_genre::{StatsByGenreDonut, build_stats_by_genre_donut};
use crate::services::search::{SearchOutcome, SearchService};
use crate::services::title::TitleService;
use crate::utils::{base_context, is_singular, url_encode};

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub filter: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    pub page: Option<u32>,
    /// Story 13-7 (#586) — `YYYY-MM-DD`; see `home_added_since`.
    pub added_since: Option<String>,
}

#[derive(Template)]
#[template(path = "pages/home.html")]
pub struct HomeTemplate {
    pub base: crate::utils::BaseContextFields,
    /// Story 15-1 (#602) — the instance zone of the browse "Added" dates.
    pub time_zone: chrono_tz::Tz,
    pub subtitle: String,
    pub search_placeholder: String,
    pub searching_announcement: String,
    pub scanning_announcement: String,
    pub scan_failed_fallback: String,
    pub query: String,
    pub query_encoded: String,
    pub active_filter: String,
    /// Story 13-7 (#586) — the "added since" filter + "Added" column.
    pub added_since: super::home_added_since::AddedSinceControl,
    pub current_sort: String,
    pub current_dir: String,
    /// CR #367 — pre-rendered `#saved-searches-list` fragment for the
    /// home search-bar dropdown. Built by `saved_searches::render_list_html`.
    pub saved_searches_html: String,
    pub genres: Vec<GenreModel>,
    pub volume_states: Vec<VolumeStateModel>,
    pub results: Option<PaginatedList<SearchResult>>,
    pub search_empty_heading: String,
    pub search_empty_body: String,
    pub search_empty_cta: String,
    pub search_empty_cta_url: String,
    /// Story 17-5 (#653) — the empty state explains a `#<id>` miss,
    /// whatever the filters.
    pub title_id_miss: bool,
    pub filter_empty_heading: String,
    pub filter_empty_body: String,
    pub pagination_previous: String,
    pub pagination_next: String,
    pub pagination_aria_label: String,
    pub remove_filter_aria: String,
    // #374 — i18n the filter-chip aria-labels (previously hardcoded
    // English on 8 home.html positions). The chip aria pattern is
    // `{{ active_filter }}{{ name }}{{ press_to_remove }}` for the
    // active state and `{{ filter_by }}{{ name }}` for the link state.
    pub aria_active_filter: String,
    pub aria_filter_by: String,
    pub aria_press_to_remove: String,
    // Fix #205: label for the dedicated "uncategorized" filter chip
    // (titles whose genre is the default genre — story 22-2). Localized.
    pub label_uncategorized: String,
    pub col_title: String,
    pub col_contributor: String,
    pub col_genre: String,
    pub col_volumes: String,
    // CR #250 — Dewey column header on the new home list-view table.
    pub col_dewey: String,
    pub connection_lost: String,
    pub label_no_cover: String,
    // Issue #108 — short "vol" badge label on title cards, shared with the
    // title_card.html partial and the HTMX search fragment.
    pub volume_short_label: String,
    pub metadata_error_count: u64,
    pub label_metadata_errors: String,
    // CR #242: wishlist counter on the home dashboard (UX-DR4 zero-count
    // rule: chip hidden when count == 0).
    pub wishlist_count: i64,
    pub label_wishlist_counter: String,
    // Fix #112: when a stale `?filter=genre:N` (pointing at a soft-deleted
    // genre) is silently cleared by the handler, render a localized notice
    // above #browse-results so the user understands why their filter chip
    // is gone and they're seeing the full catalog instead of an empty list.
    pub stale_genre_filter: bool,
    pub stale_genre_filter_label: String,
    pub browse_list_label: String,
    pub browse_grid_label: String,
    pub browse_mode_label: String,
    pub browse_sort_label: String,
    pub home_search_help: crate::utils::TooltipData,
    // "Collection at a glance" card (story 9-1)
    pub glance_heading: String,
    pub glance_titles_label: String,
    pub glance_volumes_label: String,
    pub glance_active_loans_label: String,
    pub glance_signin_hint: String,
    pub loans_link_visible: bool,
    // "Recent additions" section (story 9-2)
    pub recent_additions: Vec<crate::models::title::SearchResult>,
    pub recent_additions_heading: String,
    pub recent_additions_empty: String,
    // "By genre" section (story 9-3, reshaped in CR #265 to a donut).
    // Section hidden entirely when `stats_by_genre.has_data()` is false.
    pub stats_by_genre: StatsByGenreDonut,
    pub stats_by_genre_heading: String,
    // "What needs attention" section (story 9-4). Anonymous users get
    // an empty Vec and the section is hidden by `{% if %}`.
    pub attention_heading: String,
    pub indicator_tags: Vec<IndicatorTag>,
    // When true, the home page swaps `#recent-additions` for
    // `#unshelved-list` in the same DOM position (AC6 mutual exclusion).
    pub unshelved_filter_active: bool,
    pub unshelved_volumes: Vec<crate::models::volume::UnshelvedVolumeRow>,
    pub unshelved_heading: String,
    pub unshelved_empty_label: String,
    // "Overdue loans" indicator (story 9-5). 3-way mutual exclusion
    // with #recent-additions and #unshelved-list — at most one slot
    // renders at a time.
    pub overdue_filter_active: bool,
    pub overdue_loans: Vec<crate::models::loan::LoanWithDetails>,
    pub overdue_heading: String,
    pub overdue_empty_label: String,
    pub overdue_threshold_days: i64,
    pub days_label: String,
    pub overdue_badge_label: String,
    // "Series with gaps" indicator (story 9-6). 4-way mutual exclusion
    // with #recent-additions, #unshelved-list, #overdue-list. Unlike
    // unshelved + overdue, the gaps filter is anonymous-allowed (FR65 +
    // FR95 — series browsing is anonymous-permitted), so
    // `gaps_filter_active` is NOT role-gated. The TAG itself is still
    // hidden from anonymous via the count-zero rule.
    pub gaps_filter_active: bool,
    pub gaps_series: Vec<crate::models::series::SeriesWithGap>,
    pub gaps_heading: String,
    pub gaps_empty_label: String,
    pub gaps_missing_label: String,
    // "Recent cataloged" + "Recent returns" indicators (story 9-7).
    // 6-way mutual exclusion with the 4 other list-section slots.
    // Both are Librarian-only — symmetric role gating (NOT the 9-6
    // Gaps anonymous-allowed asymmetry).
    pub recent_cataloged_filter_active: bool,
    pub recent_cataloged_titles: Vec<crate::models::title::SearchResult>,
    pub recent_cataloged_heading: String,
    pub recent_cataloged_empty_label: String,
    pub recent_returns_filter_active: bool,
    pub recent_returns: Vec<crate::models::loan::LoanWithDetails>,
    pub recent_returns_heading: String,
    pub recent_returns_empty_label: String,
    // CR #243 — opt-in "Library estimated value" indicator. Renders
    // a tiny link card to `/stats/value` showing the total per
    // currency. `show_value_indicator` is the gate (admin setting
    // `show_value_indicators` AND at least one valued volume exists);
    // when false the section is hidden.
    pub show_value_indicator: bool,
    pub value_indicator_label: String,
    pub value_indicator_amount: String,
    pub value_indicator_cta: String,
    // CR #237 — shelf-audit "Volumes à contrôler" indicator. Visible
    // to Librarian+ when at least one volume carries the flag.
    pub show_audit_indicator: bool,
    pub audit_indicator_label: String,
    pub audit_indicator_count: i64,
    pub audit_indicator_cta: String,
    // CR #279 — "Titles without any volume" filter chip. Librarian+
    // only (Anonymous shouldn't see catalog-cleanup affordances).
    // `show_no_volumes_chip` is the gate (role-derived in the handler);
    // `no_volumes_filter_active` toggles between the link variant and
    // the active-with-remove variant (mirrors the Uncategorized chip).
    pub show_no_volumes_chip: bool,
    pub no_volumes_filter_active: bool,
    pub label_no_volumes: String,
    // CR #355 — "Titles without a cover" filter chip. Librarian+ only
    // (discovery path to the manual-upload safety net for the FR/CH/DE
    // tech-publisher titles no free provider indexes). Same shape as the
    // no_volumes chip.
    pub show_no_cover_chip: bool,
    pub no_cover_filter_active: bool,
    pub label_no_cover_filter: String,
    // #810 — "French to check" filter chip, Librarian+ only.
    pub show_french_to_check_chip: bool,
    pub french_to_check_filter_active: bool,
    pub label_french_to_check: String,
}

pub async fn home(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    HxRequest(is_htmx): HxRequest,
    Query(params): Query<SearchParams>,
) -> Result<impl IntoResponse, AppError> {
    // Fix #112: `params.filter` is shadowed mutable so we can clear a stale
    // `?filter=genre:N` (genre soft-deleted between page render and click)
    // before it propagates into the search SQL and into the chip rendering
    // — without this, the user sees an empty list with no explanation.
    let mut params = params;
    let loc = locale.0;
    let pool = &state.pool;
    let mut query = params.q.unwrap_or_default();
    let page = params.page.unwrap_or(1).max(1);

    // Indicator filter precedence (stories 9-4..9-7, AC7 single-active-
    // filter). `active_indicator_filter` drives the TAG (Librarian-only
    // for ALL variants — see `role_gated_indicator_filter` doc-comment +
    // CI catch 2026-05-03 PR #121). The 9-6 Gaps anonymous-allowed
    // asymmetry lives in `gaps_filter_active` below (computed from
    // raw `parsed_indicator`, NOT role-gated).
    let parsed_indicator = parse_indicator_filter(&params.filter);
    let active_indicator_filter =
        crate::routes::home_indicators::role_gated_indicator_filter(parsed_indicator, &session.role);
    // Precedence clearing keys on parsed_indicator (role-blind, NOT
    // active_indicator_filter). For Anonymous + ?filter=gaps&q=foo the
    // role-gate strips active to None, but gaps_filter_active still
    // swaps in #gaps-list — without the role-blind clear the search
    // path co-renders #browse-results alongside (AC5/AC6 violation,
    // CI catch 2026-05-03 PR #121).
    if parsed_indicator.is_some() && (!query.is_empty() || params.sort.is_some()) {
        tracing::warn!(
            filter = ?params.filter,
            query = %query,
            "Indicator filter is parsed; ignoring concurrent ?q= / ?sort= per single-active-filter contract"
        );
    }

    // Parse legacy filter (genre:N / state:foo) — but skip when an
    // indicator filter is parsed (any role) so it doesn't double-fire
    // downstream.
    //
    // Fix #205: `?filter=uncategorized` shows only titles whose genre is
    // the default genre. Story 22-2 (#788): that genre is found by its id
    // (`services::default_genre`), whatever its name; it is resolved at
    // handler time and treated like an ordinary genre filter downstream.
    // `parse_filter` itself stays pure / non-async / DB-free.
    let mut stale_genre_filter = false;
    // CR #279 — `?filter=no_volumes` short-circuit. Same handler-level
    // alias shape as `uncategorized` (#205): bypass `parse_filter`,
    // hand the SearchService a flag instead of a magic genre id. Only
    // Librarian+ — Anonymous shouldn't see catalog-cleanup affordances.
    let no_volumes_filter_active = params.filter.as_deref() == Some("no_volumes")
        && session.role >= crate::middleware::auth::Role::Librarian;
    // CR #355 — `?filter=no_cover` short-circuit, same shape as no_volumes.
    let no_cover_filter_active = params.filter.as_deref() == Some("no_cover")
        && session.role >= crate::middleware::auth::Role::Librarian;
    // #810 — `?filter=french_to_check` short-circuit, same shape.
    let french_to_check_filter_active = params.filter.as_deref() == Some("french_to_check")
        && session.role >= crate::middleware::auth::Role::Librarian;
    let (genre_id, volume_state) = if parsed_indicator.is_some()
        || no_volumes_filter_active
        || no_cover_filter_active
        || french_to_check_filter_active
    {
        (None, None)
    } else if params.filter.as_deref() == Some("uncategorized") {
        let default_genre_id = TitleService::find_default_genre_id(pool).await?;
        (Some(default_genre_id), None)
    } else {
        let (gid, vs) = parse_filter(&params.filter);
        // Fix #112: validate that the resolved genre id still references an
        // active (non-soft-deleted) row. Stale URLs (old browser tab, a
        // ?filter=genre:7 link clicked after admin soft-deleted genre 7)
        // used to fall straight through to SearchService::search and return
        // an empty list with no UI explanation. Now we drop the filter,
        // surface a localized notice above the results, and render the
        // full catalog instead.
        if let Some(g) = gid
            && GenreModel::find_by_id(pool, g).await?.is_none()
        {
            tracing::info!(
                genre_id = g,
                "stale genre filter — soft-deleted or never existed; clearing"
            );
            stale_genre_filter = true;
            params.filter = None;
            (None, vs)
        } else {
            (gid, vs)
        }
    };

    // Perform search/browse when either a query is typed OR a filter pill is active.
    // Filter-only requests (e.g. clicking the "BD" genre pill with empty query) must
    // still populate results — without this, HTMX would swap an empty results block
    // and render the full layout into `#browse-results`, duplicating the page.
    // When an indicator filter is PARSED (any role, including Anonymous + Gaps),
    // the search/legacy-filter path is skipped entirely (AC7); the dashboard
    // surfaces drive the response instead.
    if parsed_indicator.is_some() {
        query = String::new();
    }
    // Story 13-7 (#586) — ignored under an indicator filter (AC7 contract).
    let added_since_date = super::home_added_since::parse_param(
        params.added_since.as_deref(),
        parsed_indicator.is_some(),
    );
    let has_filter = (params.filter.is_some() && parsed_indicator.is_none())
        || added_since_date.is_some();
    // Story 17-5 (#653) — `#<id>` naming no live title.
    let mut title_id_miss = None;
    let (mut results, redirect) = if !query.trim().is_empty() || has_filter {
        let outcome = SearchService::search(
            pool,
            &query,
            genre_id,
            volume_state,
            &params.sort,
            &params.dir,
            page,
            no_volumes_filter_active,
            no_cover_filter_active,
            french_to_check_filter_active,
            super::home_added_since::lower_bound(added_since_date, state.time_zone()),
        )
        .await?;

        match outcome {
            SearchOutcome::Results(r) => (Some(r), None),
            SearchOutcome::Redirect(url) => (None, Some(url)),
            SearchOutcome::TitleIdMiss(miss) => {
                // The Trash is staff business: below Librarian a trashed
                // id reads as unknown (no listing of deleted ids).
                title_id_miss = Some(crate::services::title_id_search::TitleIdMiss {
                    in_trash: miss.in_trash && session.role >= Role::Librarian,
                    ..miss
                });
                (Some(PaginatedList::new(vec![], 1, 0, None, None, None)), None)
            }
        }
    } else {
        (None, None)
    };
    // Fix #107: paginated search results may carry orphan-genre titles
    // (LEFT JOIN keeps them in). Substitute the locale-aware placeholder
    // before the template renders `{{ item.genre_name }}`.
    if let Some(ref mut paginated) = results {
        resolve_genre_placeholder(&mut paginated.items, loc);
    }

    // Handle L-code redirect (HTMX-aware)
    if let Some(url) = redirect {
        if is_htmx {
            // HX-Redirect tells HTMX to do a full-page navigation
            return Ok((
                axum::http::StatusCode::OK,
                [(
                    axum::http::header::HeaderName::from_static("hx-redirect"),
                    url,
                )],
            )
                .into_response());
        } else {
            return Ok((axum::http::StatusCode::FOUND, [(header::LOCATION, url)]).into_response());
        }
    }

    // Load genres and volume states for filter tags.
    //
    // Fix #314: the default genre has no chip of its own — the dedicated
    // `?filter=uncategorized` chip (Fix #205) is the one-click affordance
    // for it. Story 22-2 (#788): it is hidden by id, so a renamed default
    // never shows up as an ordinary genre.
    // A failed recovery only shows the default's chip; it never takes the
    // whole home page down (the error is logged).
    let default_genre_id = TitleService::find_default_genre_id(pool)
        .await
        .inspect_err(|e| tracing::warn!(error = %e, "Default genre unavailable for the chip list"))
        .ok();
    let genres: Vec<GenreModel> = GenreModel::list_active(pool)
        .await?
        .into_iter()
        .filter(|g| Some(g.id) != default_genre_id)
        .collect();
    let volume_states = VolumeStateModel::list_active(pool).await?;

    if is_htmx && (!query.trim().is_empty() || has_filter) {
        // Return search results fragment + pagination OOB. Covers both the
        // typed-query path and the filter-pill path (e.g. clicking "BD").
        // Extracted into `home_search_fragment` module per Foundation Rule
        // #12 (story 9-15 code-review patch P2 — keep home.rs under 2000 LOC).
        let html = super::home_search_fragment::render_search_fragment(
            &results,
            &query,
            &params.filter,
            &params.sort,
            &params.dir,
            added_since_date,
            title_id_miss,
            &session,
            loc,
            state.time_zone(),
        );
        return Ok(Html(html).into_response());
    }

    // "What needs attention" indicator data (stories 9-4..9-7).
    // Anonymous skips count queries (AC2 no-leak); list queries run
    // only when the indicator filter is active. Soft-degrade with
    // tracing::warn! on DB failure — page MUST NOT 500. Story 9-7
    // uniformized the soft-degrade pattern with `.unwrap_or_else`
    // across all 5 indicators.
    let unshelved_count: i64 = if session.role >= Role::Librarian {
        crate::models::volume::VolumeModel::count_unshelved(pool)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "count_unshelved failed; rendering 0 (tag hidden)");
                0
            })
    } else {
        0
    };
    let unshelved_filter_active =
        session.role >= Role::Librarian && active_indicator_filter == Some(IndicatorFilter::Unshelved);
    let unshelved_volumes: Vec<crate::models::volume::UnshelvedVolumeRow> =
        if unshelved_filter_active {
            crate::models::volume::VolumeModel::list_unshelved(pool, 100)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!(error = %e, "list_unshelved failed; rendering empty list");
                    Vec::new()
                })
        } else {
            Vec::new()
        };

    // Story 9-5 — Overdue loans indicator. Threshold read once via the
    // AppState accessor (lock-and-clone, no guard held across .await).
    let overdue_threshold = state.overdue_threshold_days();
    // Story 15-1 (#602): one "today" in the instance zone for every day
    // count of the page.
    let clock = state.local_clock();
    let overdue_count: i64 = if session.role >= Role::Librarian {
        crate::models::loan::LoanModel::count_overdue(pool, overdue_threshold, &clock)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "count_overdue failed; rendering 0 (tag hidden)");
                0
            })
    } else {
        0
    };
    let overdue_filter_active =
        session.role >= Role::Librarian && active_indicator_filter == Some(IndicatorFilter::Overdue);
    let overdue_loans: Vec<crate::models::loan::LoanWithDetails> = if overdue_filter_active {
        crate::models::loan::LoanModel::list_overdue(pool, overdue_threshold, 100, &clock)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "list_overdue failed; rendering empty list");
                Vec::new()
            })
    } else {
        Vec::new()
    };

    // Story 9-6 — Series with gaps. AC2 ASYMMETRY: gaps_filter_active
    // computed from raw parsed_indicator (NOT role-gated) so Anonymous
    // can hit /?filter=gaps. The tag still hides for Anonymous because
    // count is forced to 0 + #what-needs-attention is Librarian-only.
    let gaps_count: i64 = if session.role >= Role::Librarian {
        crate::models::series::SeriesModel::count_with_gaps(pool)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "count_with_gaps failed; rendering 0 (tag hidden)");
                0
            })
    } else {
        0
    };
    let gaps_filter_active = parsed_indicator == Some(IndicatorFilter::Gaps);
    let gaps_series: Vec<crate::models::series::SeriesWithGap> = if gaps_filter_active {
        crate::models::series::SeriesModel::list_with_gaps(pool, 100)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "list_with_gaps failed; rendering empty list");
                Vec::new()
            })
    } else {
        Vec::new()
    };

    // Story 9-7 — Recent cataloged + Recent returns. Symmetric
    // Librarian-only role gating + soft-degrade. Hardcoded window
    // (AC7 spec freeze). 6-way mutual exclusion in home.html.
    let recent_days = crate::routes::home_indicators::RECENT_ACTIVITY_DAYS;
    let recent_cataloged_count: i64 = if session.role >= Role::Librarian {
        crate::models::title::TitleModel::count_recent_cataloged(pool, recent_days)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "count_recent_cataloged failed; rendering 0 (tag hidden)");
                0
            })
    } else {
        0
    };
    let recent_cataloged_filter_active = session.role >= Role::Librarian
        && active_indicator_filter == Some(IndicatorFilter::RecentCataloged);
    let mut recent_cataloged_titles: Vec<crate::models::title::SearchResult> =
        if recent_cataloged_filter_active {
            crate::models::title::TitleModel::list_recent_cataloged(pool, recent_days, 100)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!(error = %e, "list_recent_cataloged failed; rendering empty list");
                    Vec::new()
                })
        } else {
            Vec::new()
        };
    resolve_genre_placeholder(&mut recent_cataloged_titles, loc);

    let recent_returns_count: i64 = if session.role >= Role::Librarian {
        crate::models::loan::LoanModel::count_recent_returns(pool, recent_days)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "count_recent_returns failed; rendering 0 (tag hidden)");
                0
            })
    } else {
        0
    };
    let recent_returns_filter_active = session.role >= Role::Librarian
        && active_indicator_filter == Some(IndicatorFilter::RecentReturns);
    let recent_returns: Vec<crate::models::loan::LoanWithDetails> = if recent_returns_filter_active
    {
        crate::models::loan::LoanModel::list_recent_returns(pool, recent_days, 100, &clock)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "list_recent_returns failed; rendering empty list");
                Vec::new()
            })
    } else {
        Vec::new()
    };

    let mut indicator_tags = build_indicator_tags(
        unshelved_count,
        overdue_count,
        gaps_count,
        recent_cataloged_count,
        recent_returns_count,
        active_indicator_filter,
        loc,
    );
    indicator_tags.extend(super::home_indicators::pending_proposals_tag(session.pending_proposals, loc));

    // "Collection at a glance" card — three counts in a single SQL round-trip (story 9-1).
    // Soft-degrade on DB error: a transient lock or timeout MUST NOT take down the
    // public landing page. Mirrors the existing `metadata_error_count` pattern below.
    let glance = match crate::services::dashboard::collection_glance(pool).await {
        Ok(g) => g,
        Err(e) => {
            tracing::warn!(error = %e, "collection_glance failed; rendering 0/0/0 card");
            crate::services::dashboard::CollectionGlance::default()
        }
    };
    let loans_link_visible = session.role >= Role::Librarian;

    // "Recent additions" section — up to 10 most recent active titles in a
    // single enriched round-trip (story 9-2). Soft-degrade on DB error
    // mirrors the glance pattern above: warn and fall back to an empty list
    // so the home page never 500s on a transient query failure.
    let mut recent_additions = match crate::models::title::TitleModel::list_recent_active(pool, 10).await {
        Ok(items) => items,
        Err(e) => {
            tracing::warn!(error = %e, "list_recent_active failed; rendering empty section");
            Vec::new()
        }
    };
    resolve_genre_placeholder(&mut recent_additions, loc);

    // "By genre" section — single GROUP BY round-trip (story 9-3). Same
    // soft-degrade pattern: a transient DB hiccup yields an empty Vec,
    // which the template renders as a hidden section per AC4.
    let stats_rows = match crate::services::dashboard::stats_by_genre(pool).await {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, "stats_by_genre failed; rendering empty section");
            Vec::new()
        }
    };
    // Fix #111: pass the FULL active-title count from collection_glance as
    // the denominator, not the sum of displayed genre rows. If the orphan-
    // FK state ever materializes (defense-in-depth — story 8-4's guard
    // currently prevents it), per-row percentages still reflect the true
    // catalog share. The displayed total may sum to <100% in that case;
    // the invisible delta is the orphan-genre titles.
    let stats_by_genre = build_stats_by_genre_donut(stats_rows, loc, glance.titles);

    // CR #243 — opt-in "Library estimated value" indicator. Off by
    // default (admin setting `show_value_indicators=false`); when
    // toggled on, we fire the cheap per-currency aggregation and
    // surface the total of the dominant currency. Mixed-currency
    // catalogs see the top row only — the full /stats/value page
    // lists every currency.
    // CR #237 — count of volumes currently flagged "À contrôler".
    // Librarian+ only — Anonymous never sees the audit surface. A
    // zero-count user gets the indicator hidden so the home dashboard
    // stays clean for users who don't audit.
    let audit_indicator_count = if session.role >= crate::middleware::auth::Role::Librarian {
        crate::services::volume_audit::VolumeAuditService::count_under_audit(pool)
            .await
            .unwrap_or(0)
    } else {
        0
    };
    let show_audit_indicator = audit_indicator_count > 0;

    let (show_value_indicator, value_indicator_amount) = if state.show_value_indicators() {
        match crate::models::volume::VolumeModel::value_totals_by_currency(pool).await {
            Ok(rows) if !rows.is_empty() => {
                let top = &rows[0];
                let amount = if loc == "fr" {
                    format!("{} {:.2}", top.currency, top.total_current_value).replace('.', ",")
                } else {
                    format!("{} {:.2}", top.currency, top.total_current_value)
                };
                (true, amount)
            }
            Ok(_) => (false, String::new()),
            Err(e) => {
                tracing::warn!(error = %e, "value_totals_by_currency failed; hiding indicator");
                (false, String::new())
            }
        }
    } else {
        (false, String::new())
    };

    // Choose `_one` vs `_other` for each count. Inline if/else so the macro receives
    // a literal key (matching the project's i18n audit at `src/i18n/audit.rs`),
    // while preserving correct EN/FR plural grammar.
    //
    // CLDR rule for French: counts of 0 AND 1 both map to the singular form
    // ("0 titre", not "0 titres"). English: only 1 → singular. The `is_singular`
    // helper encodes this locale-conditional behavior.
    let glance_titles_label = if is_singular(loc, glance.titles) {
        rust_i18n::t!("dashboard.glance.titles_one", locale = loc, count = glance.titles)
            .to_string()
    } else {
        rust_i18n::t!(
            "dashboard.glance.titles_other",
            locale = loc,
            count = glance.titles
        )
        .to_string()
    };
    let glance_volumes_label = if is_singular(loc, glance.volumes) {
        rust_i18n::t!(
            "dashboard.glance.volumes_one",
            locale = loc,
            count = glance.volumes
        )
        .to_string()
    } else {
        rust_i18n::t!(
            "dashboard.glance.volumes_other",
            locale = loc,
            count = glance.volumes
        )
        .to_string()
    };
    let glance_active_loans_label = if is_singular(loc, glance.active_loans) {
        rust_i18n::t!(
            "dashboard.glance.active_loans_one",
            locale = loc,
            count = glance.active_loans
        )
        .to_string()
    } else {
        rust_i18n::t!(
            "dashboard.glance.active_loans_other",
            locale = loc,
            count = glance.active_loans
        )
        .to_string()
    };

    // Count titles with failed metadata (for librarian dashboard badge).
    // Issue #104: a transient DB error here previously rendered the badge
    // as "0 titles with errors" silently. We still fall back to 0 (the
    // badge is best-effort), but warn so the failure is observable.
    let metadata_error_count: u64 = if session.role == Role::Librarian {
        match sqlx::query_scalar::<_, i64>(
            // A failure already shown on the catalog page (its row is then
            // soft-deleted) still counts, as long as the title is called by
            // its code: neither a later lookup nor a person has named it.
            "SELECT COUNT(DISTINCT p.title_id) FROM pending_metadata_updates p \
             JOIN titles t ON t.id = p.title_id AND t.deleted_at IS NULL \
             WHERE p.status = 'failed' AND t.title IN (t.isbn, t.upc, t.issn)"
        )
        .fetch_one(pool)
        .await
        {
            Ok(n) => n as u64,
            Err(e) => {
                tracing::warn!(error = %e, "metadata_error_count query failed; rendering badge as 0");
                0
            }
        }
    } else {
        0
    };

    // CR #367 — pre-render the saved-searches control (toggle + dropdown +
    // save-form + list). Librarian+ only, so the cheap indexed query is
    // skipped for anonymous browsers. The save-form's hidden inputs carry the
    // current browse state (q/filter/sort/dir).
    let saved_searches_html = if session.role >= Role::Librarian {
        let cur_filter = params.filter.clone().unwrap_or_default();
        let cur_sort = results
            .as_ref()
            .and_then(|r| r.sort.clone())
            .unwrap_or_else(|| "title".to_string());
        let cur_dir = results
            .as_ref()
            .and_then(|r| r.dir.clone())
            .unwrap_or_else(|| "asc".to_string());
        crate::routes::saved_searches::render_control_html(
            pool,
            loc,
            &session.csrf_token,
            &query,
            &cur_filter,
            &cur_sort,
            &cur_dir,
            added_since_date.is_some(),
        )
        .await?
    } else {
        String::new()
    };

    let base = base_context(&session, loc, "home", &uri, state.page_settings());
    let empty_copy = super::home_search_fragment::empty_copy(&query, title_id_miss, loc);
    let template = HomeTemplate {
        base,
        time_zone: state.time_zone(),
        saved_searches_html,
        subtitle: rust_i18n::t!("home.subtitle", locale = loc).to_string(),
        search_placeholder: rust_i18n::t!("home.search_placeholder", locale = loc).to_string(),
        searching_announcement: rust_i18n::t!("home.searching_announcement", locale = loc).to_string(),
        scanning_announcement: rust_i18n::t!("home.scanning_announcement", locale = loc).to_string(),
        scan_failed_fallback: rust_i18n::t!("home.scan_failed_fallback", locale = loc).to_string(),
        query_encoded: url_encode(&query),
        active_filter: params.filter.clone().unwrap_or_default(),
        added_since: super::home_added_since::AddedSinceControl::new(
            added_since_date,
            params.filter.as_deref(),
            loc,
        ),
        current_sort: results
            .as_ref()
            .and_then(|r| r.sort.clone())
            .unwrap_or_else(|| "title".to_string()),
        current_dir: results
            .as_ref()
            .and_then(|r| r.dir.clone())
            .unwrap_or_else(|| "asc".to_string()),
        genres,
        volume_states,
        results,
        search_empty_heading: empty_copy.heading,
        search_empty_body: empty_copy.body_html,
        search_empty_cta: empty_copy.cta_label,
        search_empty_cta_url: empty_copy.cta_url,
        title_id_miss: title_id_miss.is_some(),
        query,
        filter_empty_heading: rust_i18n::t!("empty.filter_heading", locale = loc).to_string(),
        filter_empty_body: rust_i18n::t!("empty.filter_body", locale = loc).to_string(),
        pagination_previous: rust_i18n::t!("pagination.previous", locale = loc).to_string(),
        pagination_next: rust_i18n::t!("pagination.next", locale = loc).to_string(),
        pagination_aria_label: rust_i18n::t!("pagination.aria_label", locale = loc).to_string(),
        remove_filter_aria: rust_i18n::t!("home.remove_filter_aria", locale = loc).to_string(),
        aria_active_filter: rust_i18n::t!("home.aria.active_filter", locale = loc).to_string(),
        aria_filter_by: rust_i18n::t!("home.aria.filter_by", locale = loc).to_string(),
        aria_press_to_remove: rust_i18n::t!("home.aria.press_to_remove", locale = loc).to_string(),
        label_uncategorized: rust_i18n::t!("home.filter.uncategorized", locale = loc).to_string(),
        col_title: rust_i18n::t!("search.col.title", locale = loc).to_string(),
        col_contributor: rust_i18n::t!("search.col.contributor", locale = loc).to_string(),
        col_genre: rust_i18n::t!("search.col.genre", locale = loc).to_string(),
        col_volumes: rust_i18n::t!("search.col.volumes", locale = loc).to_string(),
        col_dewey: rust_i18n::t!("search.col.dewey", locale = loc).to_string(),
        connection_lost: rust_i18n::t!("search.connection_lost", locale = loc).to_string(),
        label_no_cover: rust_i18n::t!("cover.no_cover", locale = loc).to_string(),
        volume_short_label: rust_i18n::t!("volume.short_label", locale = loc).to_string(),
        metadata_error_count,
        label_metadata_errors: rust_i18n::t!(
            "dashboard.metadata_errors",
            locale = loc,
            count = metadata_error_count
        )
        .to_string(),
        wishlist_count: crate::models::wishlist::WishlistItemModel::count_active(pool)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "wishlist count failed; rendering chip as hidden");
                0
            }),
        label_wishlist_counter: rust_i18n::t!("wishlist.home_counter_label", locale = loc).to_string(),
        stale_genre_filter,
        stale_genre_filter_label: rust_i18n::t!(
            "home.genre_filter_no_longer_exists",
            locale = loc
        )
        .to_string(),
        browse_list_label: rust_i18n::t!("browse.list_view", locale = loc).to_string(),
        browse_grid_label: rust_i18n::t!("browse.grid_view", locale = loc).to_string(),
        browse_mode_label: rust_i18n::t!("browse.display_mode", locale = loc).to_string(),
        browse_sort_label: rust_i18n::t!("browse.sort_by", locale = loc).to_string(),
        home_search_help: crate::utils::TooltipData::placeholder_only(
            "tip-home-search-text",
            &rust_i18n::t!("help.home.search_field_text", locale = loc),
        ),
        glance_heading: rust_i18n::t!("dashboard.glance.heading", locale = loc).to_string(),
        glance_titles_label,
        glance_volumes_label,
        glance_active_loans_label,
        glance_signin_hint: rust_i18n::t!("dashboard.glance.signin_to_view_loans", locale = loc)
            .to_string(),
        loans_link_visible,
        recent_additions,
        recent_additions_heading: rust_i18n::t!(
            "dashboard.recent_additions.heading",
            locale = loc
        )
        .to_string(),
        recent_additions_empty: rust_i18n::t!(
            "dashboard.recent_additions.empty_state",
            locale = loc
        )
        .to_string(),
        stats_by_genre,
        stats_by_genre_heading: rust_i18n::t!("dashboard.stats_by_genre.heading", locale = loc)
            .to_string(),
        attention_heading: rust_i18n::t!("dashboard.attention.heading", locale = loc).to_string(),
        indicator_tags,
        unshelved_filter_active,
        unshelved_volumes,
        unshelved_heading: rust_i18n::t!("dashboard.attention.unshelved_label", locale = loc)
            .to_string(),
        unshelved_empty_label: rust_i18n::t!("dashboard.attention.unshelved_empty", locale = loc)
            .to_string(),
        overdue_filter_active,
        overdue_loans,
        overdue_heading: rust_i18n::t!("dashboard.attention.overdue_heading", locale = loc)
            .to_string(),
        overdue_empty_label: rust_i18n::t!("dashboard.attention.overdue_empty", locale = loc)
            .to_string(),
        overdue_threshold_days: overdue_threshold as i64,
        days_label: rust_i18n::t!("loan.days", locale = loc).to_string(),
        overdue_badge_label: rust_i18n::t!("loan.overdue", locale = loc).to_string(),
        gaps_filter_active,
        gaps_series,
        gaps_heading: rust_i18n::t!("dashboard.attention.gaps_heading", locale = loc).to_string(),
        gaps_empty_label: rust_i18n::t!("dashboard.attention.gaps_empty", locale = loc).to_string(),
        gaps_missing_label: rust_i18n::t!("series.gap_count", locale = loc).to_string(),
        recent_cataloged_filter_active,
        recent_cataloged_titles,
        recent_cataloged_heading: rust_i18n::t!("dashboard.attention.recent_cataloged_heading", locale = loc).to_string(),
        recent_cataloged_empty_label: rust_i18n::t!("dashboard.attention.recent_cataloged_empty", locale = loc).to_string(),
        recent_returns_filter_active,
        recent_returns,
        recent_returns_heading: rust_i18n::t!("dashboard.attention.recent_returns_heading", locale = loc).to_string(),
        recent_returns_empty_label: rust_i18n::t!("dashboard.attention.recent_returns_empty", locale = loc).to_string(),
        show_value_indicator,
        value_indicator_label: rust_i18n::t!("dashboard.value_indicator.label", locale = loc)
            .to_string(),
        value_indicator_amount,
        value_indicator_cta: rust_i18n::t!("dashboard.value_indicator.cta", locale = loc)
            .to_string(),
        show_audit_indicator,
        audit_indicator_label: rust_i18n::t!("dashboard.audit_indicator.label", locale = loc)
            .to_string(),
        audit_indicator_count,
        audit_indicator_cta: rust_i18n::t!("dashboard.audit_indicator.cta", locale = loc)
            .to_string(),
        show_no_volumes_chip: session.role >= crate::middleware::auth::Role::Librarian,
        no_volumes_filter_active,
        label_no_volumes: rust_i18n::t!("home.filter.no_volumes", locale = loc).to_string(),
        show_no_cover_chip: session.role >= crate::middleware::auth::Role::Librarian,
        no_cover_filter_active,
        label_no_cover_filter: rust_i18n::t!("home.filter.no_cover", locale = loc).to_string(),
        show_french_to_check_chip: session.role >= crate::middleware::auth::Role::Librarian,
        french_to_check_filter_active,
        label_french_to_check: rust_i18n::t!("home.filter.french_to_check", locale = loc).to_string(),
    };
    match template.render() {
        Ok(html) => Ok(Html(html).into_response()),
        Err(_) => Err(AppError::TemplateRenderFailed { template: "home" }),
    }
}

/// Fix #107: substitute a locale-aware placeholder for the empty
/// `genre_name` marker the model SQL emits when a title's genre row has
/// been soft-deleted (LEFT JOIN + `COALESCE(g.name, '')`). Idempotent —
/// titles with a real genre pass through untouched. Applied to every
/// SearchResult collection that reaches the home template (results,
/// recent_additions, recent_cataloged_titles).
pub(crate) fn resolve_genre_placeholder(items: &mut [SearchResult], loc: &str) {
    let placeholder = rust_i18n::t!("genre.placeholder.deleted", locale = loc).to_string();
    for item in items {
        if item.genre_name.is_empty() {
            item.genre_name = placeholder.clone();
        }
    }
}

fn parse_filter(filter: &Option<String>) -> (Option<u64>, Option<String>) {
    match filter {
        Some(f) if f.starts_with("genre:") => {
            let id = f[6..].parse::<u64>().ok();
            (id, None)
        }
        Some(f) if f.starts_with("state:") => {
            let state = f[6..].to_string();
            (None, Some(state))
        }
        _ => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_filter_genre() {
        let (g, s) = parse_filter(&Some("genre:3".to_string()));
        assert_eq!(g, Some(3));
        assert!(s.is_none());
    }

    /// Fix #205: `parse_filter` MUST stay DB-free / pure. The
    /// `?filter=uncategorized` keyword is resolved at handler level
    /// (one async lookup to find the default-genre id), NOT here. This
    /// sentinel pins the contract — if someone later moves the logic
    /// into `parse_filter`, this test catches it and forces them to
    /// also revisit the caller in `home_search` that currently does
    /// the short-circuit before reaching parse_filter.
    #[test]
    fn test_parse_filter_uncategorized_is_handled_at_handler_level() {
        let (g, s) = parse_filter(&Some("uncategorized".to_string()));
        assert!(
            g.is_none(),
            "parse_filter must not try to resolve the uncategorized keyword"
        );
        assert!(s.is_none(), "no volume-state should be inferred either");
    }

    #[test]
    fn test_parse_filter_state() {
        let (g, s) = parse_filter(&Some("state:unshelved".to_string()));
        assert!(g.is_none());
        assert_eq!(s, Some("unshelved".to_string()));
    }

    #[test]
    fn test_parse_filter_none() {
        let (g, s) = parse_filter(&None);
        assert!(g.is_none());
        assert!(s.is_none());
    }

    #[test]
    fn test_parse_filter_invalid() {
        let (g, s) = parse_filter(&Some("invalid".to_string()));
        assert!(g.is_none());
        assert!(s.is_none());
    }

    // `test_render_search_row` + `test_render_search_row_with_date`
    // moved to `home_search_fragment::tests` (story 9-15 patch P2).
}
