pub mod admin;
pub mod admin_api_keys;
pub mod admin_backups;
pub mod admin_backups_restore;
pub mod admin_covers;
pub mod admin_genre_default;
pub mod admin_health_backup;
pub mod admin_health_watch;
pub mod audit;
pub mod stats;
pub mod title_lifecycle;
pub mod admin_labels;
pub mod entity_labels;
pub mod admin_reference_data;
pub mod admin_skills;
pub mod admin_system;
pub mod admin_system_backups;
pub mod admin_system_proposals;
pub mod admin_system_time_zone;
pub mod admin_trash_tomes;
pub mod admin_users;
pub mod api_v1;
pub mod auth;
pub mod borrowers;
pub mod api_cover_uploads;
pub mod catalog;
pub mod catalog_code;
pub mod catalog_contributors;
pub mod catalog_title_form;
pub mod catalog_volumes;
pub mod catalog_undo;
pub mod catalog_existing_label;
pub mod catalog_isbn_banners;
pub mod catalog_issue;
pub mod vcode_volume;
pub mod title_volume_add;
pub mod contributor_merge;
pub mod contributors;
pub mod home;
pub mod home_added_since;
pub mod home_indicators;
pub mod saved_searches;
pub mod home_scan;
pub mod home_stats_by_genre;
mod home_search_fragment;
#[cfg(test)]
mod home_fold_tests;
#[cfg(test)]
mod home_indicator_tests;
#[cfg(test)]
mod home_tests;
#[cfg(test)]
mod modal_tests;
#[cfg(test)]
mod nav_sticky_tests;
#[cfg(test)]
mod status_message_tests;
#[cfg(test)]
mod volume_detail_tests;
pub mod labels_page;
pub mod loans;
pub mod proposal_edit;
pub mod proposals;
pub mod locations;
pub mod merge_view;
pub mod not_found;
pub mod series;
pub mod series_expected_tomes;
pub mod setup;
pub mod titles;
pub mod title_cover_upload;
pub mod title_merge;
pub mod title_metadata_confirm;
pub mod title_series_assign;
pub mod title_series_create;
pub mod title_tome;
pub mod volume_move;
pub mod wishlist;

use axum::Router;
use tower_http::services::ServeDir;

/// CR #136 — build a 200 OK response carrying an inline "already
/// deleted by another session" feedback fragment + HX-Retarget so the
/// HTMX swap lands in the caller's chosen feedback slot (rather than
/// the `AppError::NotFound` default `#feedback-list`, which the
/// borrower / contributor / loan detail pages do not declare).
///
/// `retarget` must be a valid CSS selector for HTMX — typically
/// `"#borrower-feedback"`, `"#contributor-feedback"`, or the
/// `?target=` resolution on the return-loan modal handler.
pub(crate) fn build_already_deleted_response(
    locale: &'static str,
    retarget: &str,
) -> axum::response::Response {
    build_already_deleted_response_with(locale, retarget, "innerHTML", "")
}

/// The "already deleted by another session" FeedbackEntry, in `locale`.
pub(crate) fn already_deleted_entry_html(locale: &'static str) -> String {
    let title =
        rust_i18n::t!("error.already_deleted_by_another_session", locale = locale).to_string();
    crate::utils::feedback_html("error", &title, "")
}

/// [`build_already_deleted_response`] with the swap style and extra markup
/// after the entry (story 19-1: `afterbegin` into the shared
/// `#feedback-list`, which must not lose its entries, plus an OOB removal
/// of the stale row). `extra_html` must be server-built, HTML-safe markup.
pub(crate) fn build_already_deleted_response_with(
    locale: &'static str,
    retarget: &str,
    reswap: &'static str,
    extra_html: &str,
) -> axum::response::Response {
    use axum::http::{HeaderValue, StatusCode};
    use axum::response::{Html, IntoResponse};

    let mut html = already_deleted_entry_html(locale);
    html.push_str(extra_html);
    let mut response: axum::response::Response = (StatusCode::OK, Html(html)).into_response();
    let headers = response.headers_mut();
    if let Ok(v) = HeaderValue::from_str(retarget) {
        headers.insert("HX-Retarget", v);
    }
    headers.insert("HX-Reswap", HeaderValue::from_static(reswap));
    response
}

use crate::AppState;
use crate::middleware::auth::session_resolve_middleware;
use crate::middleware::csp::apply_csp_layer;
use crate::middleware::csrf::csrf_middleware;
use crate::middleware::locale::locale_resolve_middleware;
use crate::middleware::modal_confirm_retarget_guard::modal_confirm_retarget_guard;
use crate::middleware::non_htmx_error_wrapper::non_htmx_error_wrapper;
use crate::middleware::pending_updates::pending_updates_middleware;
use crate::middleware::setup_gate::setup_gate_middleware;

pub fn build_router(state: AppState) -> Router {
    build_router_with_mcp(state, crate::mcp::McpConfig::from_env())
}

/// [`build_router`] with an explicit MCP configuration (story 11-6).
/// Tests use it to pin allowed hosts/origins without touching the
/// process environment.
pub fn build_router_with_mcp(state: AppState, mcp_config: crate::mcp::McpConfig) -> Router {
    let pool = state.pool.clone();

    // Catalog routes with PendingUpdates middleware for async metadata delivery
    let catalog_routes = Router::new()
        .route("/catalog", axum::routing::get(catalog::catalog_page))
        .route("/catalog/scan", axum::routing::post(catalog::handle_scan))
        .route(
            "/catalog/undo",
            axum::routing::post(catalog_undo::handle_undo),
        )
        .route(
            "/catalog/scan-with-type",
            axum::routing::post(catalog::handle_scan_with_type),
        )
        .route(
            "/catalog/scan-issue",
            axum::routing::post(catalog_issue::handle_scan_issue),
        )
        .route(
            "/catalog/title/new",
            axum::routing::get(catalog_title_form::title_form_page),
        )
        .route("/catalog/title", axum::routing::post(catalog_title_form::create_title))
        .route(
            "/catalog/title/fields/{media_type}",
            axum::routing::get(catalog_title_form::type_specific_fields),
        )
        .route(
            "/catalog/contributors/form",
            axum::routing::get(catalog_contributors::contributor_form_page),
        )
        // Fix #318 — title-detail-page entry point for the "Add
        // contributor" form. Same template as the catalog flow but
        // sources title_id from the URL path rather than the
        // session's current_title_id.
        .route(
            "/title/{id}/contributor-form",
            axum::routing::get(catalog_contributors::contributor_form_for_title),
        )
        .route(
            "/catalog/contributors/search",
            axum::routing::get(catalog_contributors::contributor_search),
        )
        .route(
            "/catalog/contributors/add",
            axum::routing::post(catalog_contributors::add_contributor),
        )
        .route(
            "/catalog/contributors/remove",
            axum::routing::post(catalog_contributors::remove_contributor),
        )
        .route(
            "/catalog/contributors/update",
            axum::routing::post(catalog_contributors::update_contributor),
        )
        .route(
            "/catalog/contributors/{id}",
            axum::routing::delete(catalog_contributors::delete_contributor),
        )
        .route(
            "/catalog/title/{id}",
            axum::routing::delete(catalog::delete_title),
        )
        .route(
            "/catalog/volume/{id}",
            axum::routing::delete(catalog_volumes::delete_volume),
        )
        // The last layer added runs first: the pool must be there when
        // `pending_updates_middleware` reads it.
        .layer(axum::middleware::from_fn(pending_updates_middleware))
        .layer(axum::Extension(pool));

    // CSP + hardening headers — wrapped outermost so EVERY response (incl.
    // /static/*, /covers/*, /health, redirects, 4xx/5xx) carries the
    // headers. Per AR16: Logging → Auth → [Handler] → PendingUpdates → CSP.
    // Read mode once at startup (AR26 — no dotenvy).
    let report_only = crate::config::csp_report_only();
    let app = Router::new()
        .route("/", axum::routing::get(home::home))
        .route("/scan", axum::routing::get(home_scan::handle_home_scan))
        .route(
            "/login",
            axum::routing::get(auth::login_page).post(auth::login),
        )
        // Logout is POST-only (story 8-2). GET /logout returns 405 so a
        // cross-origin `<img src="/logout">` or mistyped anchor cannot
        // end a session without a CSRF-bound submission.
        .route("/logout", axum::routing::post(auth::logout))
        .route("/language", axum::routing::post(auth::change_language))
        .route(
            "/session/keepalive",
            axum::routing::post(catalog::session_keepalive),
        )
        .route(
            "/debug/session-timeout",
            axum::routing::post(catalog::debug_set_session_timeout),
        )
        .route(
            "/debug/seed-overdue-loan",
            axum::routing::post(loans::debug_seed_overdue_loan),
        )
        .merge(catalog_routes)
        // Detail pages
        .route(
            "/title/{id}",
            axum::routing::get(titles::title_detail)
                .post(titles::update_title)
                .delete(title_lifecycle::delete_title),
        )
        .route(
            "/title/{id}/volumes",
            axum::routing::post(title_volume_add::add_volume),
        )
        .route(
            "/title/{id}/delete-modal",
            axum::routing::get(title_lifecycle::delete_title_modal),
        )
        .route(
            "/title/{id}/edit",
            axum::routing::get(titles::title_edit_form),
        )
        .route(
            "/title/{id}/metadata",
            axum::routing::get(titles::title_metadata_fragment),
        )
        .route(
            "/title/{id}/redownload",
            axum::routing::post(title_metadata_confirm::redownload_metadata),
        )
        .route(
            "/title/{id}/cover/upload-modal",
            axum::routing::get(title_cover_upload::cover_upload_modal),
        )
        .route(
            "/title/{id}/cover",
            axum::routing::post(title_cover_upload::upload_cover).layer(
                axum::extract::DefaultBodyLimit::max(title_cover_upload::MAX_UPLOAD_BODY_BYTES),
            ),
        )
        .route(
            "/title/{id}/confirm-metadata",
            axum::routing::post(title_metadata_confirm::confirm_metadata),
        )
        .route(
            "/title/{id}/series",
            axum::routing::post(title_series_assign::assign_to_series),
        )
        .route(
            "/title/{id}/series/create",
            axum::routing::get(title_series_create::create_series_modal)
                .post(title_series_create::create_series_from_title),
        )
        .route(
            "/title/{id}/series/{assignment_id}/remove",
            axum::routing::post(title_series_assign::unassign_from_series),
        )
        .route(
            "/title/{id}/series-remove",
            axum::routing::post(title_series_assign::unassign_omnibus_from_series),
        )
        .route(
            "/title/{id}/series/{assignment_id}/position",
            axum::routing::post(title_tome::change_position),
        )
        .route(
            "/contributor/{id}",
            axum::routing::get(contributors::contributor_detail),
        )
        .route(
            "/contributor/{id}/delete-modal",
            axum::routing::get(contributors::delete_modal),
        )
        // Story 23-5 (#591): compare two titles, administrators only.
        .route("/title/{id}/merge", axum::routing::get(title_merge::merge_page).post(title_merge::merge_submit))
        .route("/title/{id}/merge/modal", axum::routing::get(title_merge::merge_modal))
        .route("/title/{id}/merge/search", axum::routing::get(title_merge::merge_search))
        // Story 23-4 (#591): merge a duplicate, administrators only.
        .route(
            "/contributor/{id}/merge",
            axum::routing::get(contributor_merge::merge_page).post(contributor_merge::merge_submit),
        )
        .route(
            "/contributor/{id}/merge/search",
            axum::routing::get(contributor_merge::merge_search),
        )
        .route(
            "/contributor/{id}/merge/modal",
            axum::routing::get(contributor_merge::merge_modal),
        )
        .route(
            "/contributor/{id}/remembered-names/forget",
            axum::routing::post(contributor_merge::forget_name),
        )
        .route(
            "/volume/{id}",
            axum::routing::get(catalog_volumes::volume_detail).delete(catalog_volumes::delete_volume),
        )
        .route(
            "/volume/{id}/edit",
            axum::routing::get(catalog_volumes::volume_edit_page),
        )
        .route(
            "/volume/{id}/update",
            axum::routing::post(catalog_volumes::update_volume),
        )
        // CR #209: per-volume table delete flow on /title/:id uses
        // /volume/{id}/delete-modal for the UX-DR8 confirmation
        // fragment, then DELETE /volume/{id} for the destructive
        // action (HX-Redirect to /title/:id on success).
        .route(
            "/volume/{id}/delete-modal",
            axum::routing::get(catalog_volumes::delete_volume_modal),
        )
        // Story 13-8 (#580) — move a volume to another title (UX-DR8
        // Pattern A modal with a title picker, then the optimistic move).
        .route(
            "/volume/{id}/move-modal",
            axum::routing::get(volume_move::move_modal),
        )
        .route(
            "/volume/{id}/move/candidates",
            axum::routing::get(volume_move::move_candidates),
        )
        .route(
            "/volume/{id}/move/selection",
            axum::routing::get(volume_move::move_selection),
        )
        .route(
            "/volume/{id}/move",
            axum::routing::post(volume_move::move_volume),
        )
        // Series routes
        .route(
            "/series",
            axum::routing::get(series::series_list_page).post(series::create_series),
        )
        .route(
            "/series/new",
            axum::routing::get(series::create_series_form),
        )
        .route(
            "/series/search",
            axum::routing::get(series::series_search),
        )
        .route(
            "/series/{id}",
            axum::routing::get(series::series_detail_page)
                .post(series::update_series)
                .delete(series::delete_series),
        )
        .route(
            "/series/{id}/delete-modal",
            axum::routing::get(series::delete_modal),
        )
        .route(
            "/series/{id}/edit",
            axum::routing::get(series::edit_series_form),
        )
        // Story 11-11 — expected tomes (FR142, FR147, UX-DR34).
        .route(
            "/series/{id}/expected-tomes",
            axum::routing::post(series_expected_tomes::create),
        )
        .route(
            "/series/{id}/expected-tomes/new",
            axum::routing::get(series_expected_tomes::new_form),
        )
        .route(
            "/series/{id}/expected-tomes/{tome_id}",
            axum::routing::post(series_expected_tomes::update),
        )
        .route(
            "/series/{id}/expected-tomes/{tome_id}/edit",
            axum::routing::get(series_expected_tomes::edit_form),
        )
        .route(
            "/series/{id}/expected-tomes/{tome_id}/delete-modal",
            axum::routing::get(series_expected_tomes::delete_modal),
        )
        .route(
            "/series/{id}/expected-tomes/{tome_id}/delete",
            axum::routing::post(series_expected_tomes::delete),
        )
        .route(
            "/series/{id}/expected-tomes/{tome_id}/wishlist",
            axum::routing::post(series_expected_tomes::add_to_wishlist),
        )
        // Borrower routes
        .route(
            "/borrowers",
            axum::routing::get(borrowers::borrowers_page).post(borrowers::create_borrower),
        )
        .route(
            "/borrowers/search",
            axum::routing::get(borrowers::borrower_search),
        )
        .route(
            "/borrower/{id}",
            axum::routing::get(borrowers::borrower_detail)
                .post(borrowers::update_borrower)
                .delete(borrowers::delete_borrower),
        )
        .route(
            "/borrower/{id}/edit",
            axum::routing::get(borrowers::edit_borrower_page),
        )
        .route(
            "/borrower/{id}/delete-modal",
            axum::routing::get(borrowers::delete_modal),
        )
        // CR #242 — Wish list routes
        .route(
            "/wishlist",
            axum::routing::get(wishlist::wishlist_page).post(wishlist::wishlist_create),
        )
        .route(
            "/wishlist/new",
            axum::routing::get(wishlist::wishlist_new_page),
        )
        .route(
            "/wishlist/preview-isbn",
            axum::routing::post(wishlist::wishlist_preview_isbn),
        )
        .route(
            "/wishlist/print",
            axum::routing::get(wishlist::wishlist_print),
        )
        // CR #266 — server-rendered PDF export.
        .route(
            "/wishlist/export.pdf",
            axum::routing::get(wishlist::wishlist_export_pdf),
        )
        // CR #243 — collection valuation breakdown page (Librarian+).
        .route(
            "/stats/value",
            axum::routing::get(stats::stats_value_page),
        )
        // CR #237 — shelf-audit workflow (Librarian+).
        .route("/audit", axum::routing::get(audit::audit_list_page))
        .route(
            "/audit/clear-all",
            axum::routing::post(audit::clear_all_audit),
        )
        .route(
            "/volume/{id}/mark-audit",
            axum::routing::post(audit::mark_volume_audit),
        )
        .route(
            "/volume/{id}/clear-audit",
            axum::routing::post(audit::clear_volume_audit),
        )
        .route(
            "/location/{id}/mark-audit",
            axum::routing::post(audit::mark_location_audit),
        )
        .route(
            "/wishlist/{id}",
            axum::routing::get(wishlist::wishlist_detail).delete(wishlist::wishlist_delete),
        )
        .route(
            "/wishlist/{id}/delete-modal",
            axum::routing::get(wishlist::wishlist_delete_modal),
        )
        // Story 11-16 — the proposals page (Librarian+): list, detail,
        // staged cover, rejection through the UX-DR8 modal.
        .route("/proposals", axum::routing::get(proposals::proposals_page))
        .route(
            "/proposals/{id}",
            axum::routing::get(proposals::proposal_detail_page),
        )
        .route(
            "/proposals/{id}/cover",
            axum::routing::get(proposals::staged_cover),
        )
        .route(
            "/proposals/{id}/reject-modal",
            axum::routing::get(proposals::reject_modal),
        )
        .route(
            "/proposals/{id}/reject",
            axum::routing::post(proposals::reject),
        )
        // Story 11-17 — accept a series proposal (UX-DR8 modal).
        .route(
            "/proposals/{id}/accept-modal",
            axum::routing::get(proposals::accept_modal),
        )
        .route(
            "/proposals/{id}/accept",
            axum::routing::post(proposals::accept),
        )
        // Story 11-19 — edit / remove a pending proposal's lines.
        .route(
            "/proposals/{id}/items/{item_id}",
            axum::routing::post(proposal_edit::edit_line),
        )
        .route(
            "/proposals/{id}/items/{item_id}/remove-modal",
            axum::routing::get(proposal_edit::remove_modal),
        )
        .route(
            "/proposals/{id}/items/{item_id}/remove",
            axum::routing::post(proposal_edit::remove_line),
        )
        // CR #367 — saved searches (Librarian+). Run path is just a link
        // to `/?q=...`; these routes cover create + rename/delete modals.
        .route(
            "/saved-searches",
            axum::routing::post(saved_searches::create),
        )
        .route(
            "/saved-searches/{id}/rename-modal",
            axum::routing::get(saved_searches::rename_modal),
        )
        .route(
            "/saved-searches/{id}/rename",
            axum::routing::post(saved_searches::rename),
        )
        .route(
            "/saved-searches/{id}/delete-modal",
            axum::routing::get(saved_searches::delete_modal),
        )
        .route(
            "/saved-searches/{id}/delete",
            axum::routing::post(saved_searches::delete),
        )
        // CR #241 — JSON HTTP API under /api/v1/* (API-key auth).
        // CSRF middleware short-circuits on `/api/*` (see csrf.rs).
        .route(
            "/api/v1/titles",
            axum::routing::get(api_v1::list_titles),
        )
        .route(
            "/api/v1/titles/{id}",
            axum::routing::get(api_v1::get_title).patch(api_v1::patch_title),
        )
        .route(
            "/api/v1/genres",
            axum::routing::get(api_v1::list_genres),
        )
        .route(
            "/api/v1/locations",
            axum::routing::get(api_v1::list_locations),
        )
        .route(
            "/api/v1/series",
            axum::routing::get(api_v1::list_series_endpoint),
        )
        // Story 16-4 (#587) — a cover file for `propose_cover`, propose key.
        .merge(api_cover_uploads::router())
        // Story 11-6 — MCP endpoint `/api/mcp` (propose key; CSRF
        // short-circuits on `/api/*`, AR28). See `src/mcp/mod.rs`.
        .merge(crate::mcp::router(state.clone(), &mcp_config))
        .route(
            "/api/v1/dewey/{prefix}",
            axum::routing::get(api_v1::list_titles_by_dewey_prefix),
        )
        // Loan routes
        .route(
            "/loans",
            axum::routing::get(loans::loans_page).post(loans::create_loan),
        )
        .route("/loans/scan", axum::routing::get(loans::scan_on_loans))
        .route(
            "/loans/{id}/return-modal",
            axum::routing::get(loans::return_modal_handler),
        )
        .route(
            "/loans/{id}/return",
            axum::routing::post(loans::return_loan_handler),
        )
        .route(
            "/location/{id}",
            axum::routing::get(locations::location_detail),
        )
        // Location management
        .route(
            "/locations",
            axum::routing::get(locations::locations_page).post(locations::create_location),
        )
        .route(
            "/locations/next-lcode",
            axum::routing::get(locations::next_lcode),
        )
        .route(
            "/locations/{id}/edit",
            axum::routing::get(locations::edit_location_page),
        )
        .route(
            "/locations/{id}",
            axum::routing::post(locations::update_location).delete(locations::delete_location),
        )
        .route(
            "/locations/{id}/delete-modal",
            axum::routing::get(locations::delete_modal),
        )
        // Admin (story 8-1) — 5-tab shell. Every handler's first line is
        // `require_role(Role::Admin)?`; librarians → 403, anonymous → 303
        // → /login?next=%2Fadmin. Routes live at the top level (not under
        // the catalog sub-router) so they skip `pending_updates_middleware`.
        .route("/admin", axum::routing::get(admin::admin_page))
        .route("/admin/health", axum::routing::get(admin::admin_health_panel))
        .route(
            "/admin/health/bulk-cover-refetch",
            axum::routing::post(admin::admin_bulk_cover_refetch),
        )
        .route(
            "/admin/health/bulk-metadata-backfill",
            axum::routing::post(admin::admin_bulk_metadata_backfill),
        )
        .route("/admin/users", axum::routing::get(admin_users::admin_users_panel).post(admin_users::admin_users_create))
        .route("/admin/users/new", axum::routing::get(admin_users::admin_users_create_form))
        .route("/admin/users/{id}/edit", axum::routing::get(admin_users::admin_users_edit_form))
        .route("/admin/users/{id}", axum::routing::post(admin_users::admin_users_update))
        .route("/admin/users/{id}/deactivate", axum::routing::post(admin_users::admin_users_deactivate))
        .route(
            "/admin/users/{id}/deactivate-modal",
            axum::routing::get(admin_users::admin_users_deactivate_modal),
        )
        .route("/admin/users/{id}/reactivate", axum::routing::post(admin_users::admin_users_reactivate))
        // Admin → Reference data CRUD (story 8-4). 20 routes across 4
        // sub-sections (genres, volume_states, contributor_roles, node_types):
        // 1 panel + 4 sections × (list / create / rename / delete-modal /
        // delete) + volume_states extras (loanable / loanable-confirm / row).
        // All Admin-gated, all CSRF-protected via the 8-2 middleware.
        .route(
            "/admin/reference-data",
            axum::routing::get(admin_reference_data::admin_reference_data_panel),
        )
        // Genres
        .route(
            "/admin/reference-data/genres",
            axum::routing::get(admin_reference_data::genres_section)
                .post(admin_reference_data::genres_create),
        )
        .route(
            "/admin/reference-data/genres/{id}/rename",
            axum::routing::post(admin_reference_data::genres_rename),
        )
        .route(
            "/admin/reference-data/genres/{id}/delete-modal",
            axum::routing::get(admin_reference_data::genres_delete_modal),
        )
        .route(
            "/admin/reference-data/genres/{id}/delete",
            axum::routing::post(admin_reference_data::genres_delete),
        )
        // Story 22-2 (#788) — record another genre as the default genre.
        .route(
            "/admin/reference-data/genres/{id}/make-default",
            axum::routing::post(admin_genre_default::genres_make_default),
        )
        // Labels index + drill-down (CR #443 tranche 3). Librarian+.
        .route("/labels", axum::routing::get(labels_page::labels_index))
        .route("/labels/{id}", axum::routing::get(labels_page::label_detail))
        // Label attach/detach on entities (CR #443 tranche 2). Librarian+;
        // the handlers enforce it, and the detail pages do not even load
        // labels for an anonymous visitor.
        .route(
            "/title/{id}/labels/attach",
            axum::routing::post(entity_labels::title_labels_attach),
        )
        .route(
            "/title/{id}/labels/{label_id}/detach",
            axum::routing::post(entity_labels::title_labels_detach),
        )
        .route(
            "/volume/{id}/labels/attach",
            axum::routing::post(entity_labels::volume_labels_attach),
        )
        .route(
            "/volume/{id}/labels/{label_id}/detach",
            axum::routing::post(entity_labels::volume_labels_detach),
        )
        // Labels (CR #443) — fifth taxonomy, handlers in their own module
        // because admin_reference_data.rs is already near the Rule 12 ceiling.
        .route(
            "/admin/reference-data/labels",
            axum::routing::get(admin_labels::labels_section).post(admin_labels::labels_create),
        )
        .route(
            "/admin/reference-data/labels/{id}/rename",
            axum::routing::post(admin_labels::labels_rename),
        )
        .route(
            "/admin/reference-data/labels/{id}/delete-modal",
            axum::routing::get(admin_labels::labels_delete_modal),
        )
        .route(
            "/admin/reference-data/labels/{id}/delete",
            axum::routing::post(admin_labels::labels_delete),
        )
        // Volume States
        .route(
            "/admin/reference-data/volume-states",
            axum::routing::get(admin_reference_data::volume_states_section)
                .post(admin_reference_data::volume_states_create),
        )
        .route(
            "/admin/reference-data/volume-states/{id}/rename",
            axum::routing::post(admin_reference_data::volume_states_rename),
        )
        .route(
            "/admin/reference-data/volume-states/{id}/delete-modal",
            axum::routing::get(admin_reference_data::volume_states_delete_modal),
        )
        .route(
            "/admin/reference-data/volume-states/{id}/delete",
            axum::routing::post(admin_reference_data::volume_states_delete),
        )
        .route(
            "/admin/reference-data/volume-states/{id}/loanable",
            axum::routing::post(admin_reference_data::volume_states_loanable_toggle),
        )
        .route(
            "/admin/reference-data/volume-states/{id}/loanable/confirm",
            axum::routing::post(admin_reference_data::volume_states_loanable_confirm),
        )
        .route(
            "/admin/reference-data/volume-states/{id}/row",
            axum::routing::get(admin_reference_data::volume_states_row_view),
        )
        // Contributor Roles
        .route(
            "/admin/reference-data/contributor-roles",
            axum::routing::get(admin_reference_data::roles_section)
                .post(admin_reference_data::roles_create),
        )
        .route(
            "/admin/reference-data/contributor-roles/{id}/rename",
            axum::routing::post(admin_reference_data::roles_rename),
        )
        .route(
            "/admin/reference-data/contributor-roles/{id}/delete-modal",
            axum::routing::get(admin_reference_data::roles_delete_modal),
        )
        .route(
            "/admin/reference-data/contributor-roles/{id}/delete",
            axum::routing::post(admin_reference_data::roles_delete),
        )
        // Location Node Types
        .route(
            "/admin/reference-data/node-types",
            axum::routing::get(admin_reference_data::node_types_section)
                .post(admin_reference_data::node_types_create),
        )
        .route(
            "/admin/reference-data/node-types/{id}/rename",
            axum::routing::post(admin_reference_data::node_types_rename),
        )
        .route(
            "/admin/reference-data/node-types/{id}/delete-modal",
            axum::routing::get(admin_reference_data::node_types_delete_modal),
        )
        .route(
            "/admin/reference-data/node-types/{id}/delete",
            axum::routing::post(admin_reference_data::node_types_delete),
        )
        .route("/admin/trash", axum::routing::get(admin::admin_trash_panel))
        .route("/admin/trash/{table}/{id}/permanent-delete", axum::routing::get(admin::admin_trash_permanent_delete_confirm).post(admin::admin_trash_permanent_delete))
        // Issue #478: the panel's Restore button rendered this URL from
        // story 8-6 on, but the route was never registered — every click
        // 404'd, and HTMX does not swap a 4xx, so nothing happened at all.
        // POST rather than GET so the CSRF layer (story 8-2) covers it.
        .route("/admin/trash/{table}/{id}/restore", axum::routing::post(admin::admin_trash_restore))
        // Admin → System settings (story 8-5). 4 routes — 1 GET panel + 3
        // POST per-form saves. All Admin-gated, all CSRF-protected via the
        // 8-2 middleware (none added to CSRF_EXEMPT_ROUTES).
        .route("/admin/system", axum::routing::get(admin_system::admin_system_panel))
        .route(
            "/admin/system/loans",
            axum::routing::post(admin_system::save_loans_settings),
        )
        .route(
            "/admin/system/providers",
            axum::routing::post(admin_system::save_provider_keys),
        )
        .route(
            "/admin/system/language",
            axum::routing::post(admin_system::save_language_settings),
        )
        // v1.5.1 fix #283 — Library valuation section save endpoint.
        .route(
            "/admin/system/valuation",
            axum::routing::post(admin_system::save_library_valuation_settings),
        )
        // v1.7.1 fix #308 — Logging section save endpoint. Closes the
        // v1.7.0 #301 gap (runtime log-level admin UI).
        .route(
            "/admin/system/log-level",
            axum::routing::post(admin_system::save_log_level),
        )
        // v1.7.9 fix #334 — Metadata-chain + provider-health timeouts
        // save endpoint. Surfaced inside the existing System / Metadata
        // Providers section. Both timeouts hot-reload (chain reads per
        // fetch, provider_health task reads per ping round).
        .route(
            "/admin/system/timeouts",
            axum::routing::post(admin_system::save_metadata_timeouts),
        )
        // CR #396 — per-provider metadata-timeout overrides save
        // endpoint. One field pair per registered provider; empty
        // value = use the scalar default from /admin/system/timeouts.
        .route(
            "/admin/system/provider-timeouts",
            axum::routing::post(admin_system::save_provider_timeouts),
        )
        // Issue #418 — Sessions section save endpoint (inactivity
        // timeout, hours). Hot-reloads: the resolver middleware reads
        // the cached value per request for expiry + cookie Max-Age.
        .route(
            "/admin/system/sessions",
            axum::routing::post(admin_system::save_sessions_settings),
        )
        // Story 11-15 (AR30) — Proposals section: resubmission delay
        // for rejected agent proposals (days). Read by each filing.
        .route(
            "/admin/system/proposals",
            axum::routing::post(admin_system_proposals::save_proposals_settings),
        )
        .route(
            "/admin/system/purchase-thresholds",
            axum::routing::post(admin_system_proposals::save_purchase_thresholds),
        )
        // Story 15-1 (#602) — instance time zone (IANA name). Hot-
        // reloads through the AppSettings cache.
        .route(
            "/admin/system/time-zone",
            axum::routing::post(admin_system_time_zone::save_time_zone_settings),
        )
        // Story 19-7 (#657, D1) — automatic backup interval, read by the
        // backup scheduler at each wake.
        .route(
            "/admin/system/backups",
            axum::routing::post(admin_system_backups::save_backups_settings),
        )
        // CR #241 — Admin → API keys (v1.4.0). 4 routes: 1 GET panel +
        // 1 POST create + 1 GET revoke-modal + 1 POST revoke. All
        // Admin-gated. CSRF-protected via the 8-2 middleware.
        .route(
            "/admin/api-keys",
            axum::routing::get(admin_api_keys::admin_api_keys_panel)
                .post(admin_api_keys::admin_api_keys_create),
        )
        .route(
            "/admin/api-keys/{id}/revoke-modal",
            axum::routing::get(admin_api_keys::admin_api_keys_revoke_modal),
        )
        .route(
            "/admin/api-keys/{id}/revoke",
            axum::routing::post(admin_api_keys::admin_api_keys_revoke),
        )
        // v1.5.1 fix #284 — hard-delete a (revoked) API key.
        .route(
            "/admin/api-keys/{id}/delete-modal",
            axum::routing::get(admin_api_keys::admin_api_keys_delete_modal),
        )
        .route(
            "/admin/api-keys/{id}",
            axum::routing::delete(admin_api_keys::admin_api_keys_delete),
        )
        // Story 15-2 (#614) — Admin → Skills (MCP skills). All
        // Admin-gated; CSRF-protected by the 8-2 middleware.
        .route(
            "/admin/skills",
            axum::routing::get(admin_skills::admin_skills_panel)
                .post(admin_skills::admin_skills_create),
        )
        .route(
            "/admin/skills/new",
            axum::routing::get(admin_skills::admin_skills_new_form),
        )
        .route(
            "/admin/skills/{id}",
            axum::routing::post(admin_skills::admin_skills_update),
        )
        .route(
            "/admin/skills/{id}/edit",
            axum::routing::get(admin_skills::admin_skills_edit_form),
        )
        .route(
            "/admin/skills/{id}/active",
            axum::routing::post(admin_skills::admin_skills_set_active),
        )
        .route(
            "/admin/skills/{id}/delete-modal",
            axum::routing::get(admin_skills::admin_skills_delete_modal),
        )
        .route(
            "/admin/skills/{id}/delete",
            axum::routing::post(admin_skills::admin_skills_delete),
        )
        // Story 19-6 (#657) — Admin → Backups: the tab and "Back up now".
        // Admin-gated; the POST is CSRF-protected by the 8-2 middleware.
        .route(
            "/admin/backups",
            axum::routing::get(admin_backups::admin_backups_panel)
                .post(admin_backups::admin_backups_run),
        )
        // Story 19-8 (#657, T8) — the restore modal (D5 checks) and the
        // restore. Admin-gated; the POST is CSRF-protected and is the one
        // route the maintenance layer admits without a read guard.
        .route(
            "/admin/backups/restore/{name}",
            axum::routing::get(admin_backups_restore::restore_modal)
                .post(admin_backups_restore::restore_run),
        )
        // Story 19-9 (#658): the cover check and its repair.
        .route("/admin/covers/check", axum::routing::post(admin_covers::check_covers))
        .route("/admin/covers/repair/confirm", axum::routing::post(admin_covers::repair_modal))
        .route("/admin/covers/repair", axum::routing::post(admin_covers::repair_covers))
        // Story 8-8 — first-launch setup wizard. Whitelisted by the
        // setup-gate middleware (so this is reachable on a fresh install
        // even though every other route 303s to /setup); each handler
        // self-gates on the wizard predicate so a stale / hostile POST
        // can't mutate `users` or `settings` once the wizard is done.
        .route("/setup", axum::routing::get(setup::setup_page))
        .route("/setup/step-1", axum::routing::post(setup::step_1_submit))
        .route("/setup/step-2", axum::routing::post(setup::step_2_submit))
        .route("/setup/step-3", axum::routing::post(setup::step_3_submit))
        .route("/setup/complete", axum::routing::post(setup::complete_submit))
        .route("/health", axum::routing::get(health_check))
        .nest_service("/static", ServeDir::new("static"))
        // Story 11-14 (#522): the cover staging area lives in
        // `covers/.staging`; no dot-segment is ever served.
        .nest_service(
            "/covers",
            Router::new()
                .fallback_service(ServeDir::new(&state.covers_dir))
                .layer(axum::middleware::from_fn(deny_hidden_cover_paths)),
        )
        // Logo assets (SVG icon + horizontal wordmark in light/dark + PNG
        // multi-size + favicon.ico). Lives in `docs/mybibli-logo/` (the
        // source-of-truth dir, with README explaining colors / file role
        // / HTML snippets). Served at /logo/{svg,png,...} so HTML can
        // reference `/logo/svg/mybibli-icon.svg` etc. The Dockerfile
        // copies this directory into the runtime image.
        .nest_service("/logo", ServeDir::new("docs/mybibli-logo"))
        // Layer stack (axum applies layers bottom-up; at request time
        // the request hits the OUTERMOST layer first):
        //
        //   CSP  →  Session-resolve  →  Locale  →  ModalConfirmRetargetGuard
        //   →  CSRF  →  [handler / PendingUpdates on catalog routes]
        //
        //   * Session-resolve must run before CSRF so the CSRF middleware
        //     sees a populated `Session` extension (a stored one, or the
        //     unstored anonymous session of a visitor without a usable
        //     cookie — story 21-7: its row is written after the handler,
        //     only if the answer carries its CSRF token).
        //   * Story 21-7: no compression or body-wrapping (streaming) layer
        //     may sit inside the session resolver — it reads the answer's
        //     bytes to find the token, and an unsized or encoded body would
        //     hand out a token it never stored.
        //   * Locale runs after session-resolve so the CSRF rejection
        //     body can be localized via the cached session's
        //     preferred_language (Pattern A in story 7-3 still works).
        //   * polish-1 AC4.b: ModalConfirmRetargetGuard sits OUTSIDE
        //     CSRF so it sees the CSRF middleware's response headers
        //     on token-drift 403. The Guard reads `X-Modal-Confirm`
        //     from the request and strips `HX-Retarget`/`HX-Reswap`
        //     from the response — EXCEPT when the response carries
        //     `HX-Trigger: csrf-rejected` (whitelist, so story 8-2's
        //     CSRF rejection UX stays intact for modal Confirms).
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            csrf_middleware,
        ))
        // polish-1 AC4.b — wraps CSRF + handler, so it sees CSRF's
        // response on token-drift 403. No state dep → plain `from_fn`.
        .layer(axum::middleware::from_fn(modal_confirm_retarget_guard))
        // CR #216 / #26: wrap HTML error fragments in a minimal HTML5 shell
        // when the request was a direct browser navigation (no HX-Request),
        // so 4xx/5xx surfaces aren't a styleless fragment on a blank page.
        // Layered outside the modal-confirm guard so it sees the final body
        // after retarget-strip already ran.
        .layer(axum::middleware::from_fn(non_htmx_error_wrapper))
        // Locale middleware runs on every request (before the state-consuming
        // `.with_state(state)` call) so handlers can read `Extension<Locale>`
        // without per-route wiring. Registered here after route mounting —
        // axum applies layers bottom-up, so this wraps the whole router.
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            locale_resolve_middleware,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            session_resolve_middleware,
        ))
        // Story 8-8: setup-wizard gate. Sits OUTERMOST among the
        // application middlewares (only CSP — applied below — wraps
        // around it). Layer order at request time is therefore:
        //
        //   CSP → SetupGate → SessionResolve → Locale → CSRF → handler
        //
        // SetupGate runs before SessionResolve because the gate doesn't
        // need a populated `Session` extension — it only reads the cached
        // `(admin_count == 0) AND (setup_completed_at IS NONE)` boolean.
        // Whitelisted paths (`/static/*`, `/covers/*`, `/health`,
        // `/setup*`) flow straight through; everything else 303s to
        // `/setup` while the wizard is active.
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            setup_gate_middleware,
        ))
        // Story 19-8 (#657, D8, T6): maintenance while a restore runs —
        // outermost after CSP (`CSP → Maintenance → SetupGate → …`): 503
        // for everything but `/static/*` and `/health`; otherwise each
        // request holds the maintenance gate's read guard, which the
        // restore waits for (drain) before touching anything.
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::maintenance::maintenance_middleware,
        ))
        // #696 — set AFTER the layers above, so an unrouted request runs
        // none of them: no session row, no CSRF rejection hiding the 404,
        // no setup-wizard redirect. (axum applies `Router::layer` only to
        // what is already registered; testing for a missing `MatchedPath`
        // instead would also open CSRF on any future `nest_service` mount.)
        .fallback(not_found::fallback)
        .with_state(state);

    apply_csp_layer(app, report_only)
}

/// Story 11-14 — 404 for any `/covers` path naming a dot-segment (the
/// cover staging area `covers/.staging`, temporary files), raw or
/// percent-encoded; see `services::cover_staging::is_hidden_path`.
async fn deny_hidden_cover_paths(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if crate::services::cover_staging::is_hidden_path(request.uri().path()) {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    next.run(request).await
}

/// Liveness + DB-readiness probe (#21). Returns `200 "ok"` only when a
/// `SELECT 1` against the pool succeeds; `503 "db unavailable"` otherwise.
/// Promoting `/health` from a bare process-alive stub to a DB-readiness
/// check lets the deployment's external monitor distinguish a live process
/// from one that has lost its database — the relevant failure mode on the
/// single-tenant NAS where app and MariaDB are separate containers.
async fn health_check(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> axum::response::Response {
    health_response(db_is_healthy(&state.pool).await)
}

/// #735 — the header naming the build `/health` answers from: the stamp
/// compiled in (`MYBIBLI_BUILD_SHA`, `"unknown"` when absent). Read by
/// `scripts/e2e-reset.sh` to check that the stack serves the code it built.
pub(crate) const BUILD_HEADER: &str = "x-mybibli-build";

/// The `/health` answer for a readiness verdict. The body and status are
/// read by outside probes and stay exactly `200 "ok"` / `503 "db
/// unavailable"`; the build stamp travels in [`BUILD_HEADER`] on both.
fn health_response(healthy: bool) -> axum::response::Response {
    use axum::http::{HeaderValue, StatusCode};
    use axum::response::IntoResponse;

    let mut response = if healthy {
        (StatusCode::OK, "ok").into_response()
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "db unavailable").into_response()
    };
    // The stamp is hex, dashes and "unknown"; a value a header cannot carry
    // (never produced by our scripts) degrades to "unknown", never a panic.
    let stamp = HeaderValue::from_str(crate::build_identity().commit)
        .unwrap_or_else(|_| HeaderValue::from_static("unknown"));
    response.headers_mut().insert(BUILD_HEADER, stamp);
    response
}

/// Run a cheap `SELECT 1` to confirm the pool can reach the database.
/// Extracted so the readiness decision is unit-testable against a
/// deliberately-unreachable lazy pool without standing up a full router.
async fn db_is_healthy(pool: &crate::db::DbPool) -> bool {
    sqlx::query("SELECT 1").execute(pool).await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #21 (DB hardening): the `/health` probe now reports DB readiness, not
    /// just process liveness. A pool that cannot reach its database must make
    /// `db_is_healthy` return `false` (the handler maps that to `503`). We
    /// exercise the failure path against a lazy pool pointed at an
    /// unreachable address — `connect_lazy` never blocks at construction, and
    /// the first `SELECT 1` fails fast with a connection-refused error, so the
    /// test needs no live database and stays in the default `cargo test` run.
    /// The happy path (`200 "ok"` against a real MariaDB) is covered by the
    /// E2E suite, which runs the binary against a live database.
    #[tokio::test]
    async fn db_is_healthy_returns_false_on_unreachable_db() {
        // Short acquire_timeout so the test fails fast: sqlx retries the
        // connection within the acquire window, so the pool default (30s)
        // would otherwise stall this unit test for the full timeout.
        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(300))
            .connect_lazy("mysql://invalid:invalid@127.0.0.1:1/nonexistent")
            .expect("connect_lazy builds a pool without connecting");
        assert!(!db_is_healthy(&pool).await);
    }

    async fn body_text(response: axum::response::Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .expect("health body is small");
        String::from_utf8(bytes.to_vec()).expect("health body is UTF-8")
    }

    /// #735 — a healthy answer keeps its probe-facing body and status and
    /// names the build it was served from.
    #[tokio::test]
    async fn health_ok_names_the_build_and_keeps_its_body() {
        let response = health_response(true);
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        assert_eq!(
            response.headers().get(BUILD_HEADER).unwrap(),
            crate::build_identity().commit
        );
        assert_eq!(body_text(response).await, "ok");
    }

    /// #735 — the 503 answer carries the stamp too, so a reset script can
    /// tell which build is failing to reach its database.
    #[tokio::test]
    async fn health_unavailable_names_the_build_and_keeps_its_body() {
        let response = health_response(false);
        assert_eq!(
            response.status(),
            axum::http::StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            response.headers().get(BUILD_HEADER).unwrap(),
            crate::build_identity().commit
        );
        assert_eq!(body_text(response).await, "db unavailable");
    }
}
