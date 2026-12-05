//! Admin page shell + Health tab + Trash.
//!
//! One entry point (`GET /admin`) with eight tabs, all shipped:
//!   - Health        → this module
//!   - Users         → `admin_users.rs`
//!   - Reference     → `admin_reference_data.rs` + `admin_labels.rs`
//!   - System        → `admin_system.rs`
//!   - Trash         → this module (view, restore, permanent delete)
//!   - API keys      → `admin_api_keys.rs`
//!   - Skills        → `admin_skills.rs` (story 15-2)
//!   - Backups       → `admin_backups.rs` (story 19-6)
//!
//! Middleware order follows AR16 — admin routes live at the top level
//! alongside the non-catalog routes so they skip `pending_updates_middleware`
//! (catalog-only). Each handler's first line is `require_role(Role::Admin)?`.

use std::sync::Arc;

use askama::Template;
use axum::Extension;
use axum::extract::{Form, OriginalUri, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::metadata::registry::ProviderRegistry;
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::{HtmxResponse, HxRequest, OobUpdate};
use crate::middleware::locale::Locale;
use crate::routes::admin_users::{UsersFilters, render_users_panel};
use crate::utils::feedback_html;
use crate::services::admin_health;
use crate::tasks::provider_health::{ProviderHealthMap, ProviderStatus};

// ─── Tab resolution ─────────────────────────────────────────────

/// One of the five admin tabs. Invalid / missing query values fall back to
/// `Health` — the landing tab — so a deep link to `/admin?tab=../../etc/passwd`
/// cannot throw an error and cannot escape the allowed-values set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminTab {
    Health,
    Users,
    ReferenceData,
    Trash,
    System,
    ApiKeys,
    /// Story 15-2 (#614) — MCP skills.
    Skills,
    /// Story 19-6 (#657) — backups.
    Backups,
}

impl AdminTab {
    /// Resolve a query-string tab name. Empty / unknown → Health.
    pub fn from_query_str(s: Option<&str>) -> Self {
        match s.unwrap_or("") {
            "health" => AdminTab::Health,
            "users" => AdminTab::Users,
            "reference_data" => AdminTab::ReferenceData,
            "trash" => AdminTab::Trash,
            "system" => AdminTab::System,
            "api_keys" => AdminTab::ApiKeys,
            "skills" => AdminTab::Skills,
            "backups" => AdminTab::Backups,
            _ => AdminTab::Health,
        }
    }

    /// Template-facing snake_case name (matches i18n keys + panel ids).
    pub fn as_str(&self) -> &'static str {
        match self {
            AdminTab::Health => "health",
            AdminTab::Users => "users",
            AdminTab::ReferenceData => "reference_data",
            AdminTab::Trash => "trash",
            AdminTab::System => "system",
            AdminTab::ApiKeys => "api_keys",
            AdminTab::Skills => "skills",
            AdminTab::Backups => "backups",
        }
    }

    /// URL-facing path segment. Reference data uses a hyphen to keep URLs
    /// idiomatic while the i18n key keeps an underscore.
    pub fn hx_path(&self) -> &'static str {
        match self {
            AdminTab::Health => "health",
            AdminTab::Users => "users",
            AdminTab::ReferenceData => "reference-data",
            AdminTab::Trash => "trash",
            AdminTab::System => "system",
            AdminTab::ApiKeys => "api-keys",
            AdminTab::Skills => "skills",
            AdminTab::Backups => "backups",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AdminQuery {
    pub tab: Option<String>,
}

// Story 8-3 users query/form structs (UsersQuery, UsersFilters, CreateUserForm,
// UpdateUserForm, DeactivateForm, ReactivateForm) moved to
// src/routes/admin_users.rs (#391 — Foundation Rule #12 split).

// ─── Templates ──────────────────────────────────────────────────

#[derive(Template)]
#[template(path = "pages/admin.html")]
struct AdminPageTemplate {
    // Base-layout context (matches the other page templates).
    base: crate::utils::BaseContextFields,

    // Page-specific.
    admin_page_title: String,
    shell_html: String,
}

#[derive(Template)]
#[template(path = "components/admin_tabs.html")]
struct AdminShellTemplate {
    tabs: Vec<AdminTabItem>,
    tabs_aria: String,
    active_tab_name: &'static str,
    panel_html: String,
}

struct AdminTabItem {
    name: &'static str,
    hx_path: &'static str,
    label: String,
    aria_selected: bool,
    /// 0 means "no badge" — the template hides it.
    badge_count: i64,
    badge_aria: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_health_panel.html")]
struct AdminHealthPanel {
    versions_heading: String,
    app_version_label: String,
    app_version: &'static str,
    db_version_label: String,
    db_version: String,
    // Story 19-6 (#657, D4) — names this library's backups; not editable.
    instance_id_label: String,
    instance_id: String,
    disk_usage_label: String,
    disk_usage_value: String,
    counts_heading: String,
    count_titles_label: String,
    count_titles: i64,
    count_volumes_label: String,
    count_volumes: i64,
    count_contributors_label: String,
    count_contributors: i64,
    count_borrowers_label: String,
    count_borrowers: i64,
    count_active_loans_label: String,
    count_active_loans: i64,
    // Story 19-5 (#708) — "Production watching", rendered by its own
    // fragment (`admin_health_watch.html`).
    watch: crate::routes::admin_health_watch::WatchPanel,
    // Story 19-7 (#657) — backup status (`admin_health_backup.html`).
    backup: crate::routes::admin_health_backup::BackupHealthPanel,
    // #489 — label high-water marks: "V0142 (next: V0143)" per family,
    // or the "none yet" placeholder. Pre-formatted so the template only
    // prints two strings.
    labels_heading: String,
    labels_hint: String,
    last_vcode_label: String,
    last_vcode_value: String,
    last_lcode_label: String,
    last_lcode_value: String,
    providers_heading: String,
    providers: Vec<ProviderHealthRow>,
    // Fix #214: maintenance section — "Re-fetch missing covers".
    // Single-instance: the button is disabled while a fetch is in
    // flight and re-enables when the task completes.
    maintenance_heading: String,
    missing_covers_label: String,
    missing_covers_count: i64,
    bulk_cover_fetch_button_label: String,
    bulk_cover_fetch_can_start: bool,
    bulk_cover_fetch_running: bool,
    bulk_cover_fetch_status_label: String,
    // CR #350 — link to the home "no cover" filter (#355) so an admin whose
    // bulk-refetch left titles uncovered (the FR/CH/DE publisher gap) has a
    // direct path to the manual-upload review list. Shown when count > 0.
    bulk_cover_fetch_review_cta: String,
    // #389 Palier 1 — "Backfill metadata from BnF": re-fetch metadata for
    // every coded title so the new UNIMARC zones populate on existing rows.
    // Shares the cover-refetch status lock (mutual exclusion).
    bulk_metadata_backfill_button_label: String,
    bulk_metadata_backfill_can_start: bool,
}

struct ProviderHealthRow {
    name: String,
    status_label: String,
    status_class: &'static str,
    last_checked_label: String,
}

// Story 8-3 users templates (AdminUsersPanel, AdminUsersFormCreate,
// AdminUsersRow, AdminUsersFormEdit, AdminUserDeactivateModalTemplate) moved
// to src/routes/admin_users.rs (#391 — Foundation Rule #12 split).

// Trash panel (story 8-6 & 8-7)

#[derive(Debug, Deserialize)]
pub struct TrashQuery {
    pub entity_type: Option<String>,
    pub search: Option<String>,
    pub page: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct PermanentDeleteForm {
    pub version: i32,
    pub confirmed_name: String,
    pub _csrf_token: String,
}

struct TrashEntryDisplay {
    id: u64,
    table_name: String,
    item_name: String,
    /// Story 15-1 (#602): `YYYY-MM-DD HH:MM` in the instance zone.
    deleted_at: String,
    version: i32,
    days_remaining: i32,
}

#[derive(Template)]
#[template(path = "fragments/admin_trash_permanent_delete_modal.html")]
struct AdminTrashPermanentDeleteModal {
    /// polish-1 AC1: thin wrapper around `components/modal.html::modal`
    /// macro. Field names now mirror the macro's parameters. Pre-built
    /// `body_html` + `inner_form_html` are stuffed in by the handler.
    title: String,
    body_html: String,
    confirm_label: String,
    cancel_label: String,
    action_url: String,
    csrf_token: String,
    version: i32,
    inner_form_html: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_trash_restore_modal.html")]
struct AdminTrashRestoreModal {
    /// Issue #478 — thin wrapper around the same UX-DR8 macro as the
    /// permanent-delete modal. Shown only on the conflict path; a
    /// conflict-free restore never opens a dialog.
    title: String,
    body_html: String,
    confirm_label: String,
    cancel_label: String,
    action_url: String,
    csrf_token: String,
    version: i32,
}

#[derive(Template)]
#[template(path = "fragments/admin_trash_panel.html")]
struct AdminTrashPanel {
    heading: String,
    pagination_aria: String,
    empty_state: String,
    filter_entity_label: String,
    filter_entity_all: String,
    filter_entity_titles: String,
    filter_entity_volumes: String,
    filter_entity_contributors: String,
    filter_entity_borrowers: String,
    filter_entity_series: String,
    filter_entity_storage_locations: String,
    // Story 15-2 — trashed MCP skills.
    filter_entity_mcp_skills: String,
    search_placeholder: String,
    col_item_name: String,
    col_type: String,
    col_deleted_at: String,
    col_days_remaining: String,
    col_actions: String,
    btn_restore: String,
    btn_delete_permanently: String,
    items: Vec<TrashEntryDisplay>,
    entity_type_filter: String,
    search_query: String,
    current_page: u32,
    total_pages: u32,
}

// Story 8-5: AdminSystemPanel struct moved to src/routes/admin_system.rs
// (Foundation Rule #12 — admin.rs split). The replacement template carries
// real per-section data, not a stub_message.

// ─── Handlers ───────────────────────────────────────────────────

/// `GET /admin` — full page (direct nav) or shell fragment (HTMX).
pub async fn admin_page(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    HxRequest(is_htmx): HxRequest,
    Query(params): Query<AdminQuery>,
) -> Result<Response, AppError> {
    // Preserve the full `?tab=<name>` deep link on Anonymous → /login?next=<encoded>.
    // `OriginalUri` includes the query string (e.g. "/admin?tab=trash") so a
    // post-login bounce lands back on the tab the user originally asked for.
    let return_path = uri
        .path_and_query()
        .map(|pq| pq.as_str().to_string())
        .unwrap_or_else(|| "/admin".to_string());
    session.require_role_with_return(Role::Admin, &return_path, locale.0)?;

    let tab = AdminTab::from_query_str(params.tab.as_deref());
    render_admin(&state, &session, locale.0, &uri, is_htmx, tab, None).await
}

pub async fn admin_health_panel(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    HxRequest(is_htmx): HxRequest,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=health", locale.0)?;
    render_admin(&state, &session, locale.0, &uri, is_htmx, AdminTab::Health, None).await
}

/// Fix #214: admin action — re-trigger the metadata-fetch chain on
/// every title with a missing cover. Single-instance: a second click
/// while one is in flight returns 409. The actual work runs in a
/// detached `tokio::spawn` task — the handler returns immediately
/// with a feedback HTML snippet for HTMX to swap into the Health
/// panel.
pub async fn admin_bulk_cover_refetch(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=health", locale.0)?;
    let pool = &state.pool;
    let loc = locale.0;

    let titles = crate::models::title::TitleModel::list_missing_covers(pool).await?;
    let total = titles.len();

    if total == 0 {
        // Nothing to do — surface a friendly message, don't lock the
        // status, don't audit-log.
        return Ok(crate::utils::feedback_html(
            "info",
            &rust_i18n::t!("admin.health.bulk_cover_fetch.empty", locale = loc),
            "",
        )
        .into_response());
    }

    if crate::services::bulk_cover_fetch::try_start(&state.bulk_cover_fetch, total).is_err() {
        return Err(AppError::Conflict(
            rust_i18n::t!(
                "admin.health.bulk_cover_fetch.already_running",
                locale = loc
            )
            .to_string(),
        ));
    }

    tracing::info!(
        admin_id = session.user_id.unwrap_or(0),
        total = total,
        "Bulk cover-refetch started"
    );

    // Spawn the shared detached BnF worker (#389 factored it out — see
    // `spawn_bulk_bnf_worker`). The `bulk_cover_fetch` status lock has
    // already been armed by `try_start` above.
    spawn_bulk_bnf_worker(&state, titles, "Bulk cover-refetch");

    let message = rust_i18n::t!(
        "admin.health.bulk_cover_fetch.started",
        locale = loc,
        total = total
    )
    .to_string();
    Ok(crate::utils::feedback_html("success", &message, "")
        .into_response())
}

/// #389 Palier 1 — shared detached worker for the two bulk-BnF admin
/// actions (cover-refetch #214 and metadata-backfill #389). Both loop over
/// a [`crate::models::title::MissingCoverTitle`] projection calling
/// [`crate::tasks::metadata_fetch::fetch_metadata_chain_outcome`] with
/// `force_refresh=true`, retry on `Throttled` per the backoff schedule,
/// pace between titles with the admin-configured delay, and report progress
/// into the shared `bulk_cover_fetch` status lock (which the caller has
/// already armed via `try_start`). `log_label` distinguishes the two runs
/// in the tracing stream.
fn spawn_bulk_bnf_worker(
    state: &AppState,
    titles: Vec<crate::models::title::MissingCoverTitle>,
    log_label: &'static str,
) {
    // Clone what the worker needs from AppState (cheap — all Arc-wrapped);
    // no shared mutable references.
    let pool_clone = state.pool.clone();
    let registry_clone = state.registry.clone();
    let http_client_clone = state.http_client.clone();
    let covers_dir_clone = state.covers_dir.clone();
    let status_clone = state.bulk_cover_fetch.clone();
    let timeout_secs = {
        // Snapshot the timeout setting once, outside the loop.
        state
            .settings
            .read()
            .map(|s| s.metadata_fetch_timeout_secs)
            .unwrap_or(30)
    };
    let per_provider_timeouts = state.metadata_chain_provider_timeouts();
    // #419 — inter-title pacing, admin-configurable (was hardcoded
    // 500 ms). Snapshotted once per run; the next run picks up changes.
    let delay_ms = state.bulk_refetch_delay_ms();
    // Story 19-8 (T7): the run captures the maintenance generation; a
    // fetch's writes are dropped once a restore started since (a restore
    // is refused while the run is in progress, R7).
    let maintenance = state.backup.maintenance.clone();

    tokio::spawn(crate::services::maintenance::scoped(&maintenance, async move {
        for title in titles {
            // Fix #311 — force_refresh=true: the whole point of these
            // bulk actions is "try the providers again". Without it the
            // chain short-circuits on the cache hit set at catalog time
            // (often via BnF, which never returns cover URLs in its
            // UNIMARC payload) — and for #389 the point is precisely to
            // re-run the chain so the newly-added UNIMARC zones backfill.
            //
            // #419 — a Throttled outcome (chain empty-handed with a
            // provider answering 429/503) is retried per the
            // THROTTLE_RETRY_BACKOFF schedule (5 s → 20 s → 60 s) so a
            // transient storm doesn't burn the title's only chance
            // for the run. Only throttled titles pay these waits.
            let mut attempts_done = 0usize;
            let outcome = loop {
                let outcome = crate::tasks::metadata_fetch::fetch_metadata_chain_outcome(
                    pool_clone.clone(),
                    title.id,
                    title.code.clone(),
                    title.code_type,
                    title
                        .media_type
                        .parse::<crate::models::media_type::MediaType>()
                        .unwrap_or(crate::models::media_type::MediaType::Book),
                    registry_clone.clone(),
                    timeout_secs,
                    per_provider_timeouts.clone(),
                    http_client_clone.clone(),
                    covers_dir_clone.clone(),
                    true,
                )
                .await;

                attempts_done += 1;
                if outcome != crate::tasks::metadata_fetch::FetchOutcome::Throttled {
                    break outcome;
                }
                match crate::services::bulk_cover_fetch::retry_backoff(attempts_done) {
                    Some(backoff) => {
                        tracing::info!(
                            label = log_label,
                            title_id = title.id,
                            attempt = attempts_done,
                            backoff_secs = backoff.as_secs(),
                            "Bulk metadata task: provider throttled (429/503), backing off before retry"
                        );
                        tokio::time::sleep(backoff).await;
                    }
                    None => break outcome,
                }
            };

            // Story 13-2 — record the title's final outcome (after the in-run
            // retries): still throttled → background retry queue; else dequeued.
            crate::tasks::metadata_retry::note_fetch_outcome(
                &pool_clone,
                title.id,
                outcome,
                log_label,
            )
            .await;
            crate::services::bulk_cover_fetch::record_outcome(&status_clone, outcome);
            crate::services::bulk_cover_fetch::increment_processed(&status_clone);
            // Politeness toward external metadata providers. The
            // chain has its own per-provider rate limiters, but the
            // inter-title gap is what keeps a 100+-title run clear of
            // Google Books' burst throttling (#419 prod evidence).
            if delay_ms > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
            }
        }
        let summary = crate::services::bulk_cover_fetch::snapshot(&status_clone);
        crate::services::bulk_cover_fetch::mark_complete(&status_clone);
        tracing::info!(
            label = log_label,
            recovered = summary.recovered,
            provider_failed = summary.provider_failed,
            not_found = summary.not_found,
            total = summary.total,
            "Bulk metadata task completed"
        );
    }));
}

/// #389 Palier 1 — admin action: re-fetch metadata (force_refresh) for
/// EVERY active title that carries a lookup code, so the six new UNIMARC
/// zones populate on already-cataloged titles. Mirrors
/// [`admin_bulk_cover_refetch`] but targets the broader `list_all_with_code`
/// set (no cover filter). Shares the SAME `bulk_cover_fetch` status lock —
/// the two bulk-BnF operations are mutually exclusive; a second click while
/// one is in flight returns 409. Work runs in a detached `tokio::spawn`;
/// the handler returns immediately with a feedback snippet for HTMX.
pub async fn admin_bulk_metadata_backfill(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=health", locale.0)?;
    let pool = &state.pool;
    let loc = locale.0;

    let titles = crate::models::title::TitleModel::list_all_with_code(pool).await?;
    let total = titles.len();

    if total == 0 {
        // Nothing to do — surface a friendly message, don't lock the
        // status, don't audit-log.
        return Ok(crate::utils::feedback_html(
            "info",
            &rust_i18n::t!("admin.health.bulk_metadata_backfill.empty", locale = loc),
            "",
        )
        .into_response());
    }

    if crate::services::bulk_cover_fetch::try_start(&state.bulk_cover_fetch, total).is_err() {
        return Err(AppError::Conflict(
            rust_i18n::t!(
                "admin.health.bulk_metadata_backfill.already_running",
                locale = loc
            )
            .to_string(),
        ));
    }

    let admin_id = session.user_id.unwrap_or(0);
    tracing::info!(admin_id, total, "Bulk metadata backfill started");

    // Forensic audit trail: who kicked off the backfill and over how many
    // titles. Best-effort — a failed audit insert must NOT abort the run
    // (the status lock is already armed).
    if let Err(e) = crate::models::admin_audit::AdminAuditModel::create(
        &state.pool,
        admin_id,
        "bulk_metadata_backfill",
        None,
        None,
        Some(serde_json::json!({ "total": total })),
    )
    .await
    {
        tracing::warn!(error = %e, "Failed to record bulk_metadata_backfill in admin_audit");
    }

    // Spawn the shared detached BnF worker (force_refresh=true, throttle
    // retry, inter-title delay). The status lock has already been armed.
    spawn_bulk_bnf_worker(&state, titles, "Bulk metadata backfill");

    let message = rust_i18n::t!(
        "admin.health.bulk_metadata_backfill.started",
        locale = loc,
        total = total
    )
    .to_string();
    Ok(crate::utils::feedback_html("success", &message, "")
        .into_response())
}

// Story 8-3 + 9-14 admin users handlers (admin_users_panel,
// admin_users_create_form, validate_username, admin_users_create,
// admin_users_edit_form, admin_users_deactivate_modal, admin_users_update,
// admin_users_deactivate, admin_users_reactivate) moved to
// src/routes/admin_users.rs (#391 — Foundation Rule #12 split).

/// Query for the confirm-modal: `version` is required (drives optimistic
/// locking on POST); the rest are the panel filters threaded through so the
/// post-delete re-render lands on the same view (R3-N1).
#[derive(Debug, Deserialize)]
pub struct PermanentDeleteConfirmQuery {
    pub version: Option<i32>,
    pub entity_type: Option<String>,
    pub search: Option<String>,
    pub page: Option<u32>,
}

/// Query for `POST /admin/trash/{table}/{id}/restore` (issue #478).
/// `version` drives the optimistic lock; `clear_conflicts` marks the
/// second pass, after the admin confirmed the conflict modal; the rest
/// are the panel filters threaded through so the post-restore re-render
/// lands on the same view (same contract as `PermanentDeleteConfirmQuery`).
#[derive(Debug, Deserialize)]
pub struct RestoreQuery {
    pub version: Option<i32>,
    /// Typed as a string, not a `bool`: `serde_urlencoded` accepts only
    /// `true` / `false` for a bool, so a hand-edited `?clear_conflicts=1`
    /// would 400 instead of doing the obvious thing. Parsed through the
    /// strict accept-set the project uses for its flags elsewhere.
    pub clear_conflicts: Option<String>,
    pub entity_type: Option<String>,
    pub search: Option<String>,
    pub page: Option<u32>,
}

pub async fn admin_trash_permanent_delete_confirm(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    axum::extract::Path((table, id)): axum::extract::Path<(String, u64)>,
    Query(params): Query<PermanentDeleteConfirmQuery>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=trash", locale.0)?;
    let loc = locale.0;

    let version = params
        .version
        .ok_or(AppError::BadRequest("Missing or invalid version".to_string()))?;

    // Fetch the trash entry to get the item name
    let entry = crate::models::trash::TrashModel::get_trash_entry(&state.pool, &table, id)
        .await?
        .ok_or(AppError::NotFound("Item not found in trash".to_string()))?;

    // polish-1 AC1: pre-build body_html + inner_form_html so the
    // fragment template is a thin one-call wrapper around the
    // UX-DR8 macro. Item-name and the type-to-confirm instruction
    // strings carry user data → run through html_escape before
    // interpolating (FeedbackEntry helper escapes its inputs, but
    // we're hand-building here so be explicit).
    let item_name_esc = crate::utils::html_escape(&entry.item_name);
    let warning_msg = rust_i18n::t!("admin.trash.delete_permanent_modal_warning", locale = loc).to_string();
    let confirmation_label_msg = rust_i18n::t!("admin.trash.delete_permanent_modal_confirm_label", locale = loc).to_string();
    let confirmation_instruction = rust_i18n::t!(
        "admin.trash.modal_confirmation_instruction",
        locale = loc,
        item_name = &entry.item_name
    )
    .to_string();

    let body_html = format!(
        r##"<p class="text-red-600 dark:text-red-400 font-semibold mb-4 flex items-start gap-2">
    <svg class="w-5 h-5 shrink-0 mt-0.5" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
        <path fill-rule="evenodd" d="M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z" clip-rule="evenodd" />
    </svg>
    <span>{warning}</span>
</p>
<div class="bg-stone-50 dark:bg-stone-800 p-4 rounded-lg mb-4 border border-stone-200 dark:border-stone-700">
    <p class="text-sm text-stone-600 dark:text-stone-400 mb-2">{confirmation_label}</p>
    <p class="font-mono font-bold text-stone-900 dark:text-white break-all">{item_name}</p>
</div>"##,
        warning = crate::utils::html_escape(&warning_msg),
        confirmation_label = crate::utils::html_escape(&confirmation_label_msg),
        item_name = item_name_esc,
    );

    let inner_form_html = format!(
        r##"<div>
    <label for="confirm-name-input" class="text-sm font-semibold mb-1 block">{label}</label>
    <input type="text" id="confirm-name-input" name="confirmed_name" placeholder="{placeholder}" data-confirm-name="{confirm_name}" data-modal-default-focus class="w-full px-3 py-2 border border-stone-300 dark:border-stone-700 rounded-md dark:bg-stone-800 focus:outline-none focus:ring-2 focus:ring-red-600" autocomplete="off">
    <p class="text-xs text-stone-500 dark:text-stone-400 mt-1">{instruction}</p>
</div>"##,
        label = crate::utils::html_escape(&confirmation_label_msg),
        placeholder = item_name_esc,
        confirm_name = item_name_esc,
        instruction = crate::utils::html_escape(&confirmation_instruction),
    );

    // Fix #76 — R3-N14 added `entity_type` validation against
    // `ALLOWED_TABLES` in the panel render handler + model layer.
    // This third entry point (R3-N1 threaded `entity_type` from the
    // URL into the modal's POST template) was left without the same
    // guard, so a garbage `?entity_type=invalid_table` URL parameter
    // got passed through to the modal's POST URL — the model-layer
    // guard then surfaced a confusing "invalid filter" warning on
    // post-modal re-render. Validate here so the modal opens with a
    // clean (cleared) filter and the post-action panel render
    // doesn't have to apologise for the operator's URL typo.
    let entity_type_filter = match params.entity_type {
        Some(s) if !s.is_empty()
            && !crate::services::soft_delete::ALLOWED_TABLES.contains(&s.as_str()) =>
        {
            tracing::warn!(
                entity_type = %s,
                "permanent_delete_confirm received unknown entity_type filter; clearing"
            );
            String::new()
        }
        Some(s) => s,
        None => String::new(),
    };
    let search_query = params.search.unwrap_or_default();
    let current_page = params.page.unwrap_or(1).max(1);
    // Fix #78 — `version` is carried in the form body as a hidden
    // input by the UX-DR8 modal macro (line 45 of
    // `templates/components/modal.html`), where `Form<PermanentDeleteForm>`
    // strictly types it. Duplicating it in the query string was
    // defensive belt-and-suspenders from the R3-N1 introduction but
    // becomes fragility if a future patch broadens TrashQuery to also
    // claim `version`. Keep only filter / page state in the URL.
    let action_url = format!(
        "/admin/trash/{}/{}/permanent-delete?entity_type={}&search={}&page={}",
        crate::utils::html_escape(&table),
        id,
        crate::utils::url_encode(&entity_type_filter),
        crate::utils::url_encode(&search_query),
        current_page,
    );

    let modal = AdminTrashPermanentDeleteModal {
        title: rust_i18n::t!("admin.trash.delete_permanent_modal_title", locale = loc).to_string(),
        body_html,
        confirm_label: rust_i18n::t!("admin.trash.delete_permanent_modal_confirm_button", locale = loc).to_string(),
        cancel_label: rust_i18n::t!("admin.trash.delete_permanent_modal_cancel", locale = loc).to_string(),
        action_url,
        csrf_token: session.csrf_token.clone(),
        version,
        inner_form_html,
    };

    modal.render()
        .map(Html)
        .map_err(|_| AppError::Internal("Modal render failed".to_string()))
}

pub async fn admin_trash_permanent_delete(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    axum::extract::Path((table, id)): axum::extract::Path<(String, u64)>,
    Query(filters): Query<TrashQuery>,
    Form(form): Form<PermanentDeleteForm>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=trash", locale.0)?;
    let loc = locale.0;

    // Patch P20: consolidate user_id resolution. The handler is admin-gated
    // (session.require_role_with_return above) so user_id should always be
    // Some — failing with Unauthorized if the invariant somehow breaks is
    // strictly correct.
    let user_id = session.user_id.ok_or(AppError::Unauthorized)?;

    // Load the trash entry to verify the name matches
    let entry = crate::models::trash::TrashModel::get_trash_entry(&state.pool, &table, id)
        .await?
        .ok_or_else(|| {
            let msg = rust_i18n::t!("admin.trash.delete_permanent_error_not_found", locale = loc).to_string();
            AppError::NotFound(msg)
        })?;

    // Guard: prevent self-deletion of users
    if table == "users" && id == user_id {
        let msg = rust_i18n::t!("admin.users.error_cannot_delete_self", locale = loc).to_string();
        let feedback = feedback_html("error", &msg, "");
        return Ok((StatusCode::FORBIDDEN, Html(feedback)).into_response());
    }

    // Guard: prevent deletion of last active admin (if deleting users)
    if table == "users" {
        let active_admin_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM users WHERE role = 'admin' AND deleted_at IS NULL AND active = TRUE"
        )
        .fetch_one(&state.pool)
        .await?;

        if active_admin_count <= 1 {
            let msg = rust_i18n::t!("admin.users.error_cannot_delete_last_admin", locale = loc).to_string();
            let feedback = feedback_html("error", &msg, "");
            return Ok((StatusCode::FORBIDDEN, Html(feedback)).into_response());
        }
    }

    // Verify user typed the correct item name (with trim for whitespace normalization)
    if form.confirmed_name.trim() != entry.item_name.trim() {
        let msg = rust_i18n::t!("admin.trash.delete_permanent_error_name_mismatch", locale = loc).to_string();
        let feedback = feedback_html("error", &msg, "");
        return Ok((StatusCode::BAD_REQUEST, Html(feedback)).into_response());
    }

    // Perform the permanent delete
    let deleted = crate::services::trash::TrashService::permanent_delete(
        &state.pool,
        &table,
        id,
        form.version,
    ).await?;
    // Story 21-2 (D2): a title takes its cover file with it, after the
    // delete committed (same rules as the purge: own shape, backup guard).
    let cover_file = crate::services::purge_covers::after_permanent_delete(&state.backup, &table, id).await;

    // Issue #70: capture actor identity in the JSON details so
    // attribution survives the admin_audit FK becoming SET NULL —
    // if THIS admin is themselves later hard-deleted, the audit row
    // keeps `user_username` + `user_role` for forensic reconstruction.
    // Look up username from the acting `user_id` (session carries
    // the id + role but not the string username).
    let actor_username = crate::models::user::UserModel::actor_username(&state.pool, user_id).await?;
    let actor_role = session.role.to_string();

    crate::models::admin_audit::AdminAuditModel::create(
        &state.pool,
        user_id,
        "permanent_delete_from_trash",
        Some(&table),
        Some(id),
        Some(crate::services::purge_covers::with_cover_file(
            serde_json::json!({
                "user_username": actor_username,
                "user_role": actor_role,
                "item_name": deleted.item_name,
            }),
            cover_file,
        )),
    )
    .await?;

    let success_msg = rust_i18n::t!("admin.trash.delete_permanent_success", locale = loc, name = &entry.item_name)
        .to_string();
    let feedback = feedback_html("success", &success_msg, "");

    // Patch P12: re-render the panel with the SAME filters/pagination the
    // admin was viewing — previously this hard-reset to page 1 with no
    // filters, dumping the admin out of context after every delete.
    let panel_html = render_trash_panel(&state, loc, &filters).await?;

    // polish-1 AC2: fire `HX-Trigger: modal-close` so static/js/modal.js
    // closes the open trash modal on success. Replaces the
    // pre-polish-1 approach (the legacy fragment's CSS-selector-as-URL
    // hx-delete Cancel that #61 documented as broken). After Phase 5
    // the trash modal is migrated to the UX-DR8 macro in #modal-slot;
    // this trigger then drives modal.js's close() listener.
    Ok(HtmxResponse {
        main: panel_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    }
    .into_response_with_hx_trigger("modal-close"))
}

/// Wrapper used by `admin_reference_data::admin_reference_data_panel`
/// when the request is a direct navigation (not HTMX) — renders the full
/// page with the shell wrapping the new module's panel HTML. Story 8-4
/// keeps the panel-fetching logic out of `admin.rs` (Foundation Rule #12)
/// while reusing the shell infrastructure.
/// Render the Reference Data tab — either as shell-fragment (HTMX tab
/// click into #admin-shell) or as full page (direct nav). The 8-4 panel
/// handler is in `routes/admin_reference_data.rs`; this helper keeps the
/// shell-rendering logic in `admin.rs` so that module remains the single
/// owner of the admin layout (Foundation Rule #12 split).
pub(crate) async fn render_admin_for_reference_data(
    state: &AppState,
    session: &Session,
    loc: &'static str,
    uri: &axum::http::Uri,
    is_htmx: bool,
) -> Result<Response, AppError> {
    render_admin(state, session, loc, uri, is_htmx, AdminTab::ReferenceData, None).await
}

/// Restore a soft-deleted item from the Trash (issue #478).
///
/// The Restore button had been rendering a URL to a route that was never
/// registered, so a click produced a 404 that HTMX does not swap — no
/// restore, no error, nothing. Everything below it already existed:
/// `TrashService::restore`, `detect_restore_conflicts`,
/// `restore_with_conflicts_cleared`, and the `admin.trash.restore_*`
/// locale keys. This handler is the missing wiring.
///
/// **POST, not GET.** The button used to emit `hx-get`. A state-changing
/// GET sits outside the CSRF middleware (story 8-2 guards
/// POST/PUT/PATCH/DELETE only) and is fair game for any prefetcher, so
/// the route is registered as POST and the button posts.
///
/// Two passes when relationships changed while the item sat in the trash:
/// the first returns the conflict modal (retargeted into `#modal-slot`),
/// its Confirm re-posts with `clear_conflicts=1`. A conflict-free restore
/// takes the single-click path.
pub async fn admin_trash_restore(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    axum::extract::Path((table, id)): axum::extract::Path<(String, u64)>,
    Query(params): Query<RestoreQuery>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=trash", locale.0)?;
    let loc = locale.0;

    let version = params
        .version
        .ok_or(AppError::BadRequest("Missing or invalid version".to_string()))?;

    // `get_trash_entry` validates `table` against ALLOWED_TABLES and
    // filters on `deleted_at IS NOT NULL`, so a purged (or already
    // restored) row lands here rather than in the service layer.
    let entry = crate::models::trash::TrashModel::get_trash_entry(&state.pool, &table, id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(
                rust_i18n::t!("admin.trash.restore_error_not_found", locale = loc).to_string(),
            )
        })?;

    let clear_conflicts = matches!(
        params.clear_conflicts.as_deref(),
        Some("1" | "true" | "TRUE")
    );
    let conflicts =
        crate::services::trash::TrashService::detect_restore_conflicts(&state.pool, &table, id)
            .await?;

    if !conflicts.is_empty() && !clear_conflicts {
        // The version in the URL is the one the admin's page carried, not
        // a fresh read: a stale panel must still lose the optimistic lock
        // when the modal's Confirm comes back.
        let action_url = format!(
            "/admin/trash/{}/{}/restore?version={}&clear_conflicts=1&entity_type={}&search={}&page={}",
            crate::utils::html_escape(&table),
            id,
            version,
            crate::utils::url_encode(params.entity_type.as_deref().unwrap_or("")),
            crate::utils::url_encode(params.search.as_deref().unwrap_or("")),
            params.page.unwrap_or(1).max(1),
        );
        let modal_html = render_restore_conflict_modal(
            &session,
            loc,
            &action_url,
            version,
            &entry.item_name,
            &conflicts,
        )?;

        // The click came from the panel's Restore button, whose
        // `hx-target` is `#admin-trash-panel`. Retarget so the dialog
        // lands in the stable `#modal-slot` (polish-1: outside any
        // HTMX-swappable region) instead of replacing the panel with a
        // modal. Not stripped by `ModalConfirmRetargetGuard` — that
        // layer only touches responses to requests carrying
        // `X-Modal-Confirm`, which a panel button never sends.
        let mut response = Html(modal_html).into_response();
        response.headers_mut().insert(
            axum::http::HeaderName::from_static("hx-retarget"),
            axum::http::HeaderValue::from_static("#modal-slot"),
        );
        response.headers_mut().insert(
            axum::http::HeaderName::from_static("hx-reswap"),
            axum::http::HeaderValue::from_static("innerHTML"),
        );
        return Ok(response);
    }

    let restored = if clear_conflicts {
        crate::services::trash::TrashService::restore_with_conflicts_cleared(
            &state.pool,
            &table,
            id,
            version,
        )
        .await
    } else {
        crate::services::trash::TrashService::restore(&state.pool, &table, id, version).await
    };
    // Story 19-3 (D7) — a contributor whose name is live again stays in the
    // Trash. Propagated as a `Conflict`: it lands in `#feedback-list` from
    // the panel's Restore, in the modal's error region from its Confirm.
    let restored = restored.map_err(|e| {
        match crate::services::trash::restore_refusal(&table, &e) {
            Some(crate::services::trash::RestoreRefusal::ContributorNameTaken) => {
                tracing::info!(id, name = %entry.item_name, "Contributor restore refused: name taken");
                AppError::Conflict(
                    rust_i18n::t!(
                        "admin.trash.restore_contributor_name_taken",
                        locale = loc,
                        name = &entry.item_name
                    )
                    .to_string(),
                )
            }
            None => e,
        }
    })?;

    // Forensics, mirroring `permanent_delete_from_trash` — restoring a
    // row is the inverse of purging it and belongs in the same trail.
    // Best-effort on purpose: the restore already committed, so a failed
    // audit INSERT must not turn a successful action into an error page.
    if let Some(user_id) = session.user_id {
        let actor_username = crate::models::user::UserModel::actor_username(&state.pool, user_id)
            .await
            .unwrap_or_else(|_| format!("user-{}", user_id));

        if let Err(e) = crate::models::admin_audit::AdminAuditModel::create(
            &state.pool,
            user_id,
            "restore_from_trash",
            Some(&table),
            Some(id),
            Some(serde_json::json!({
                "user_username": actor_username,
                "user_role": session.role.to_string(),
                "item_name": restored.item_name,
                "conflicts_cleared": clear_conflicts,
            })),
        )
        .await
        {
            tracing::warn!(error = %e, table = %table, id = id, "restore audit entry failed");
        }
    }

    let success_msg =
        rust_i18n::t!("admin.trash.restore_success", locale = loc, name = &restored.item_name)
            .to_string();
    let mut feedback = feedback_html("success", &success_msg, "");
    if table == "titles" {
        // Story 20-3 (D8): the expected tomes at the positions it holds again.
        feedback.push_str(
            &super::admin_trash_tomes::restore_tome_feedback(&state.pool, id, &restored.item_name, loc).await,
        );
    }

    // Re-render with the filters the admin was looking at, exactly as the
    // permanent-delete handler does (patch P12).
    let filters = TrashQuery {
        entity_type: params.entity_type,
        search: params.search,
        page: params.page,
    };
    let panel_html = render_trash_panel(&state, loc, &filters).await?;

    // `HX-Trigger: modal-close` closes the conflict modal on the second
    // pass. Harmless on the single-click path: modal.js only closes when
    // the finished Confirm came from its own slot.
    Ok(HtmxResponse {
        main: panel_html,
        oob: vec![OobUpdate {
            swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    }
    .into_response_with_hx_trigger("modal-close"))
}

/// Build the conflict modal for [`admin_trash_restore`]. Kept separate so
/// the handler reads as one flow. Every interpolated value carrying user
/// data goes through `html_escape` — the macro consumes `body_html` with
/// `|safe` (CSP-clean, no inline script/style).
fn render_restore_conflict_modal(
    session: &Session,
    loc: &'static str,
    action_url: &str,
    version: i32,
    item_name: &str,
    conflicts: &[crate::services::trash::ConflictInfo],
) -> Result<String, AppError> {
    let explanation = rust_i18n::t!("admin.trash.restore_modal_explanation", locale = loc).to_string();
    let conflicts_label = rust_i18n::t!("admin.trash.restore_modal_conflicts", locale = loc).to_string();

    let items = conflicts
        .iter()
        .map(|c| format!("<li>{}</li>", crate::utils::html_escape(&c.description)))
        .collect::<Vec<_>>()
        .join("");

    let body_html = format!(
        r##"<p class="mb-3">{explanation}</p>
<p class="font-mono font-bold text-stone-900 dark:text-white break-all mb-3">{item_name}</p>
<p class="text-sm font-semibold mb-1">{conflicts_label}</p>
<ul class="list-disc list-inside text-sm space-y-1">{items}</ul>"##,
        explanation = crate::utils::html_escape(&explanation),
        item_name = crate::utils::html_escape(item_name),
        conflicts_label = crate::utils::html_escape(&conflicts_label),
        items = items,
    );

    let modal = AdminTrashRestoreModal {
        title: rust_i18n::t!("admin.trash.restore_modal_title", locale = loc).to_string(),
        body_html,
        confirm_label: rust_i18n::t!("admin.trash.restore_modal_clear_conflicts", locale = loc)
            .to_string(),
        cancel_label: rust_i18n::t!("admin.trash.restore_modal_cancel", locale = loc).to_string(),
        action_url: action_url.to_string(),
        csrf_token: session.csrf_token.clone(),
        version,
    };

    modal
        .render()
        .map_err(|_| AppError::Internal("Modal render failed".to_string()))
}

pub async fn admin_trash_panel(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    HxRequest(is_htmx): HxRequest,
    headers: axum::http::HeaderMap,
    Query(query): Query<TrashQuery>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=trash", locale.0)?;

    // The same /admin/trash URL serves two HTMX swap targets:
    //   * `#admin-shell` — emitted by the admin tab bar when the user
    //     clicks the Trash tab. Must return the full shell (tabs + panel)
    //     or the tab bar disappears on swap.
    //   * `#admin-trash-panel` — emitted by the in-panel filter form,
    //     pagination buttons, and restore actions. Must return ONLY the
    //     panel HTML so the swap doesn't end up with shell-in-panel.
    // Detect via the `HX-Target` request header.
    let hx_target = headers
        .get("hx-target")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let panel_only_swap = hx_target == "admin-trash-panel";

    if is_htmx && panel_only_swap {
        let panel_html = render_trash_panel(&state, locale.0, &query).await?;
        Ok((StatusCode::OK, Html(panel_html)).into_response())
    } else {
        // Tab click (HTMX targeting #admin-shell) OR direct page navigation:
        // both render through `render_admin` which wraps the panel in the
        // shell. Filter query parameters are dropped on this path — the
        // tab-click intent is "go to trash with default view" and direct
        // nav `/admin?tab=trash` already lands on a default panel render
        // (admin_page → render_admin), so this matches.
        render_admin(&state, &session, locale.0, &uri, is_htmx, AdminTab::Trash, None).await
    }
}

// Story 8-5: admin_system_panel handler moved to src/routes/admin_system.rs.

/// Story 8-5: render the System Settings tab — either the shell-fragment
/// (HTMX tab swap into #admin-shell) or the full page (direct navigation).
/// Mirrors `render_admin_for_reference_data` (story 8-4) so the tab bar
/// survives the swap.
pub(crate) async fn render_admin_for_system(
    state: &AppState,
    session: &Session,
    loc: &'static str,
    uri: &axum::http::Uri,
    is_htmx: bool,
) -> Result<Response, AppError> {
    render_admin(state, session, loc, uri, is_htmx, AdminTab::System, None).await
}

/// CR #241: render the API-keys tab, mirroring `render_admin_for_system`.
pub(crate) async fn render_admin_for_api_keys(
    state: &AppState,
    session: &Session,
    loc: &'static str,
    uri: &axum::http::Uri,
    is_htmx: bool,
) -> Result<Response, AppError> {
    render_admin(state, session, loc, uri, is_htmx, AdminTab::ApiKeys, None).await
}

// ─── Rendering ──────────────────────────────────────────────────

pub(crate) async fn render_admin(
    state: &AppState,
    session: &Session,
    loc: &'static str,
    uri: &axum::http::Uri,
    is_htmx: bool,
    tab: AdminTab,
    filters: Option<UsersFilters>,
) -> Result<Response, AppError> {
    let pool = &state.pool;

    // Trash badge — always computed so stub panels still show the Trash
    // tab's current count without requiring a round-trip to the real panel.
    let trash_count = admin_health::trash_count(pool).await?;

    let page = filters.as_ref().and_then(|f| f.page);
    let panel_html = render_panel(state, loc, tab, session, page, filters).await?;
    let tabs_html = render_shell(loc, tab, trash_count, panel_html)?;

    if is_htmx {
        return Ok((StatusCode::OK, Html(tabs_html)).into_response());
    }

    let base = crate::utils::base_context(session, loc, "admin", uri, state.page_settings());
    let page = AdminPageTemplate {
        base,
        admin_page_title: rust_i18n::t!("admin.page_title", locale = loc).to_string(),
        shell_html: tabs_html,
    };
    page.render()
        .map(|html| Html(html).into_response())
        .map_err(|_| AppError::Internal("admin page render failed".to_string()))
}

fn render_shell(
    loc: &'static str,
    active: AdminTab,
    trash_count: i64,
    panel_html: String,
) -> Result<String, AppError> {
    let badge_aria = rust_i18n::t!(
        "admin.trash.badge_aria",
        locale = loc,
        count = trash_count
    )
    .to_string();

    let mk = |tab: AdminTab| AdminTabItem {
        name: tab.as_str(),
        hx_path: tab.hx_path(),
        label: match tab {
            AdminTab::Health => rust_i18n::t!("admin.tabs.health", locale = loc).to_string(),
            AdminTab::Users => rust_i18n::t!("admin.tabs.users", locale = loc).to_string(),
            AdminTab::ReferenceData => {
                rust_i18n::t!("admin.tabs.reference_data", locale = loc).to_string()
            }
            AdminTab::Trash => rust_i18n::t!("admin.tabs.trash", locale = loc).to_string(),
            AdminTab::System => rust_i18n::t!("admin.tabs.system", locale = loc).to_string(),
            AdminTab::ApiKeys => {
                rust_i18n::t!("admin.tabs.api_keys", locale = loc).to_string()
            }
            AdminTab::Skills => rust_i18n::t!("admin.tabs.skills", locale = loc).to_string(),
            AdminTab::Backups => rust_i18n::t!("admin.tabs.backups", locale = loc).to_string(),
        },
        aria_selected: tab == active,
        badge_count: if tab == AdminTab::Trash {
            trash_count
        } else {
            0
        },
        badge_aria: if tab == AdminTab::Trash {
            badge_aria.clone()
        } else {
            String::new()
        },
    };

    let shell = AdminShellTemplate {
        tabs: vec![
            mk(AdminTab::Health),
            mk(AdminTab::Users),
            mk(AdminTab::ReferenceData),
            mk(AdminTab::Trash),
            mk(AdminTab::System),
            mk(AdminTab::ApiKeys),
            mk(AdminTab::Skills),
            mk(AdminTab::Backups),
        ],
        tabs_aria: rust_i18n::t!("admin.tabs_aria", locale = loc).to_string(),
        active_tab_name: active.as_str(),
        panel_html,
    };
    shell
        .render()
        .map_err(|_| AppError::Internal("admin shell render failed".to_string()))
}

// Users-panel renderers + pagination clamp (MAX_USERS_PAGE, clamp_users_page,
// render_users_panel, render_user_row) moved to src/routes/admin_users.rs
// (#391). `render_panel` below dispatches AdminTab::Users to the imported
// `render_users_panel`.


async fn render_panel(
    state: &AppState,
    loc: &'static str,
    tab: AdminTab,
    session: &Session,
    page: Option<u32>,
    filters: Option<UsersFilters>,
) -> Result<String, AppError> {
    match tab {
        AdminTab::Health => render_health_panel(state, loc).await,
        AdminTab::Users => render_users_panel(state, loc, session, page, filters).await,
        AdminTab::ReferenceData => {
            crate::routes::admin_reference_data::render_panel_html(state, loc, session).await
        }
        AdminTab::Trash => {
            let trash_query = TrashQuery { entity_type: None, search: None, page: None };
            render_trash_panel(state, loc, &trash_query).await
        }
        AdminTab::System => {
            crate::routes::admin_system::render_panel_html(state, loc, session).await
        }
        AdminTab::ApiKeys => {
            crate::routes::admin_api_keys::render_panel_html(state, loc, session).await
        }
        AdminTab::Skills => {
            crate::routes::admin_skills::render_panel_html(state, loc, session).await
        }
        AdminTab::Backups => crate::routes::admin_backups::render_panel_html(state, loc).await,
    }
}

async fn render_trash_panel(
    state: &AppState,
    loc: &'static str,
    query: &TrashQuery,
) -> Result<String, AppError> {
    let pool = &state.pool;
    let requested_page = query.page.unwrap_or(1).max(1);

    // R3-N14: a non-empty entity_type filter that isn't whitelisted is
    // rejected by the model layer with `AppError::BadRequest`. Catch it
    // here and re-render with the filter cleared — the user sees the full
    // list rather than a hard 400 page (which they couldn't recover from
    // without manually editing the URL).
    let effective_filter = match query.entity_type.as_deref() {
        Some(s) if !s.is_empty()
            && !crate::services::soft_delete::ALLOWED_TABLES.contains(&s) =>
        {
            tracing::warn!(filter = s, "trash panel: invalid entity_type filter cleared");
            None
        }
        other => other,
    };

    let entries = crate::models::trash::TrashModel::list_trash(
        pool,
        requested_page,
        effective_filter,
        query.search.as_deref(),
    )
    .await?;

    // Patch P23: scope the count to the same filters as the entries so the
    // paginator says "page 1 / 1" on a filtered empty result instead of
    // "page 1 / 47" (which then linked to empty pages).
    let total = crate::models::trash::TrashModel::trash_count(
        pool,
        effective_filter,
        query.search.as_deref(),
    )
    .await?;
    let per_page = 25i64;
    let total_pages = if total == 0 { 1 } else { ((total as f64) / (per_page as f64)).ceil() as u32 };

    // R3-N8: if the requested page is now beyond `total_pages` (e.g.,
    // admin just deleted the last item on page 5 of 5), re-fetch the last
    // valid page so the panel doesn't render an empty pagination island
    // beyond the end. `total_pages` is at least 1 from the formula above.
    let page = requested_page.min(total_pages);
    let entries = if page == requested_page {
        entries
    } else {
        crate::models::trash::TrashModel::list_trash(
            pool,
            page,
            effective_filter,
            query.search.as_deref(),
        )
        .await?
    };

    // Patch P22: drop the per-render `SELECT NOW()` round-trip — the DB
    // stores `deleted_at` as `TIMESTAMP` (UTC under the hood), so comparing
    // against `Utc::now().naive_utc()` is consistent with the auto-purge
    // service's `NOW() - INTERVAL 30 DAY` semantics. (`session.rs` uses the
    // same convention.)
    let now = chrono::Utc::now().naive_utc();
    let tz = state.time_zone();

    // Patch P21: ceiling-based days_remaining so a row deleted 29d23h ago is
    // shown as 0 days (about to be purged) rather than truncating to 1 and
    // then surprising the admin when it disappears within the hour.
    let items: Vec<TrashEntryDisplay> = entries
        .into_iter()
        .filter_map(|e| {
            e.deleted_at.map(|deleted_at| {
                let elapsed_secs = (now - deleted_at).num_seconds().max(0);
                // Ceiling division: any partial day rounds up to the next full day elapsed.
                let elapsed_days = (elapsed_secs + 86399) / 86400;
                let days_remaining = (30 - elapsed_days as i32).max(0);
                TrashEntryDisplay {
                    id: e.id,
                    table_name: e.table_name,
                    item_name: e.item_name,
                    deleted_at: crate::utils::local_time::format_local_date_time(deleted_at, tz),
                    version: e.version,
                    days_remaining,
                }
            })
        })
        .collect();

    let panel = AdminTrashPanel {
        heading: rust_i18n::t!("admin.trash.heading", locale = loc).to_string(),
        pagination_aria: rust_i18n::t!("admin.trash.pagination_aria", locale = loc).to_string(),
        empty_state: rust_i18n::t!("admin.trash.empty_state", locale = loc).to_string(),
        filter_entity_label: rust_i18n::t!("admin.trash.filter_entity_label", locale = loc).to_string(),
        filter_entity_all: rust_i18n::t!("admin.trash.filter_entity_all", locale = loc).to_string(),
        filter_entity_titles: rust_i18n::t!("admin.trash.filter_entity_titles", locale = loc).to_string(),
        filter_entity_volumes: rust_i18n::t!("admin.trash.filter_entity_volumes", locale = loc).to_string(),
        filter_entity_contributors: rust_i18n::t!("admin.trash.filter_entity_contributors", locale = loc).to_string(),
        filter_entity_borrowers: rust_i18n::t!("admin.trash.filter_entity_borrowers", locale = loc).to_string(),
        filter_entity_series: rust_i18n::t!("admin.trash.filter_entity_series", locale = loc).to_string(),
        filter_entity_storage_locations: rust_i18n::t!("admin.trash.filter_entity_storage_locations", locale = loc).to_string(),
        filter_entity_mcp_skills: rust_i18n::t!("admin.trash.filter_entity_mcp_skills", locale = loc).to_string(),
        search_placeholder: rust_i18n::t!("admin.trash.search_placeholder", locale = loc).to_string(),
        col_item_name: rust_i18n::t!("admin.trash.col_item_name", locale = loc).to_string(),
        col_type: rust_i18n::t!("admin.trash.col_type", locale = loc).to_string(),
        col_deleted_at: rust_i18n::t!("admin.trash.col_deleted_at", locale = loc).to_string(),
        col_days_remaining: rust_i18n::t!("admin.trash.col_days_remaining", locale = loc).to_string(),
        col_actions: rust_i18n::t!("admin.trash.col_actions", locale = loc).to_string(),
        btn_restore: rust_i18n::t!("admin.trash.btn_restore", locale = loc).to_string(),
        btn_delete_permanently: rust_i18n::t!("admin.trash.btn_delete_permanently", locale = loc).to_string(),
        items,
        // R3-N14: render with the *effective* filter so URL-based pagination
        // links don't propagate an unknown filter value.
        entity_type_filter: effective_filter.unwrap_or("").to_string(),
        search_query: query.search.clone().unwrap_or_default(),
        current_page: page,
        total_pages,
    };

    panel
        .render()
        .map_err(|_| AppError::Internal("admin trash panel render failed".to_string()))
}

async fn render_health_panel(state: &AppState, loc: &'static str) -> Result<String, AppError> {
    let pool = &state.pool;

    let counts = admin_health::entity_counts(pool).await?;
    let db_version = admin_health::mariadb_version(pool, &state.mariadb_version_cache).await;
    let instance_id = crate::services::instance_id::read(pool)
        .await?
        // Created at startup; a failed creation is retried by the next
        // backup. Until then, a dash.
        .unwrap_or_else(|| "—".to_string());

    let disk_usage_value = match admin_health::format_disk_usage(admin_health::disk_usage(
        &state.covers_dir,
    )) {
        Some((used, total, pct)) => rust_i18n::t!(
            "admin.health.disk_usage_format",
            locale = loc,
            used = used,
            total = total,
            pct = pct
        )
        .to_string(),
        None => rust_i18n::t!("admin.health.disk_usage_unknown", locale = loc).to_string(),
    };

    let providers =
        build_provider_rows(&state.registry, &state.provider_health, loc, state.time_zone());

    // #489 — label high-water marks (two MAX() lookups, no cache needed).
    let watermarks = admin_health::label_watermarks(pool).await?;
    let last_vcode_value = format_label_watermark(watermarks.highest_vcode.as_deref(), loc);
    let last_lcode_value = format_label_watermark(watermarks.highest_lcode.as_deref(), loc);

    // Fix #214: maintenance section data — count of titles with no
    // cover + bulk-fetch status. Cheap query (single SELECT COUNT) and
    // a lock-only status read; no extra DB round-trip beyond the count.
    let missing_covers_count = crate::models::title::TitleModel::count_missing_covers(pool).await?;
    // #389 Palier 1: count of coded titles eligible for the metadata
    // backfill (all active titles with a lookup code, cover or not).
    let coded_titles_count = crate::models::title::TitleModel::count_all_with_code(pool).await?;
    let bulk_status =
        crate::services::bulk_cover_fetch::snapshot(&state.bulk_cover_fetch);
    let bulk_cover_fetch_status_label = if bulk_status.running {
        rust_i18n::t!(
            "admin.health.bulk_cover_fetch.running",
            locale = loc,
            processed = bulk_status.processed,
            total = bulk_status.total
        )
        .to_string()
    } else if bulk_status.last_completed_at.is_some() {
        // #419 — completion summary: recovered / provider-failed /
        // not-found, so "run finished with 0 covers because the
        // provider throttled" is distinguishable from "no covers
        // exist for these titles".
        rust_i18n::t!(
            "admin.health.bulk_cover_fetch.last_run",
            locale = loc,
            processed = bulk_status.processed,
            total = bulk_status.total,
            recovered = bulk_status.recovered,
            provider_failed = bulk_status.provider_failed,
            not_found = bulk_status.not_found
        )
        .to_string()
    } else {
        rust_i18n::t!("admin.health.bulk_cover_fetch.idle", locale = loc).to_string()
    };

    let backup = crate::routes::admin_health_backup::current_backup_panel(state, &instance_id, loc).await;
    let panel = AdminHealthPanel {
        versions_heading: rust_i18n::t!("admin.health.versions_heading", locale = loc)
            .to_string(),
        app_version_label: rust_i18n::t!("admin.health.app_version", locale = loc).to_string(),
        app_version: env!("CARGO_PKG_VERSION"),
        db_version_label: rust_i18n::t!("admin.health.db_version", locale = loc).to_string(),
        db_version,
        instance_id_label: rust_i18n::t!("admin.health.instance_id", locale = loc).to_string(),
        instance_id,
        disk_usage_label: rust_i18n::t!("admin.health.disk_usage", locale = loc).to_string(),
        disk_usage_value,
        counts_heading: rust_i18n::t!("admin.health.counts_heading", locale = loc).to_string(),
        count_titles_label: rust_i18n::t!("admin.health.count_titles", locale = loc).to_string(),
        count_titles: counts.titles,
        count_volumes_label: rust_i18n::t!("admin.health.count_volumes", locale = loc).to_string(),
        count_volumes: counts.volumes,
        count_contributors_label: rust_i18n::t!("admin.health.count_contributors", locale = loc)
            .to_string(),
        count_contributors: counts.contributors,
        count_borrowers_label: rust_i18n::t!("admin.health.count_borrowers", locale = loc)
            .to_string(),
        count_borrowers: counts.borrowers,
        count_active_loans_label: rust_i18n::t!("admin.health.count_active_loans", locale = loc)
            .to_string(),
        count_active_loans: counts.active_loans,
        watch: crate::routes::admin_health_watch::current_watch_panel(state.time_zone(), loc),
        backup,
        labels_heading: rust_i18n::t!("admin.health.labels_heading", locale = loc).to_string(),
        labels_hint: rust_i18n::t!("admin.health.labels_hint", locale = loc).to_string(),
        last_vcode_label: rust_i18n::t!("admin.health.last_vcode", locale = loc).to_string(),
        last_vcode_value,
        last_lcode_label: rust_i18n::t!("admin.health.last_lcode", locale = loc).to_string(),
        last_lcode_value,
        providers_heading: rust_i18n::t!("admin.health.providers_heading", locale = loc)
            .to_string(),
        providers,
        maintenance_heading: rust_i18n::t!("admin.health.maintenance_heading", locale = loc)
            .to_string(),
        missing_covers_label: rust_i18n::t!(
            "admin.health.bulk_cover_fetch.missing_covers_label",
            locale = loc
        )
        .to_string(),
        missing_covers_count,
        bulk_cover_fetch_button_label: rust_i18n::t!(
            "admin.health.bulk_cover_fetch.button",
            locale = loc
        )
        .to_string(),
        bulk_cover_fetch_can_start: !bulk_status.running && missing_covers_count > 0,
        bulk_cover_fetch_running: bulk_status.running,
        bulk_cover_fetch_status_label,
        bulk_cover_fetch_review_cta: rust_i18n::t!(
            "admin.health.bulk_cover_fetch.review_cta",
            locale = loc
        )
        .to_string(),
        // #389 Palier 1 — bulk metadata backfill. Shares the same status
        // lock as the cover-refetch, so the button is disabled while EITHER
        // bulk-BnF run is in flight.
        bulk_metadata_backfill_button_label: rust_i18n::t!(
            "admin.health.bulk_metadata_backfill.button",
            locale = loc
        )
        .to_string(),
        bulk_metadata_backfill_can_start: !bulk_status.running && coded_titles_count > 0,
    };

    panel
        .render()
        .map_err(|_| AppError::Internal("admin health panel render failed".to_string()))
}

/// #489 — render one label watermark for the Health tab: `V0142 (next: V0143)`,
/// `V9999 (none left)` when the numeric space is exhausted, or the
/// "none yet" placeholder when the catalog holds no label of that family.
fn format_label_watermark(highest: Option<&str>, loc: &str) -> String {
    match highest {
        None => rust_i18n::t!("admin.health.label_none_yet", locale = loc).to_string(),
        Some(h) => match admin_health::next_label(h) {
            Some(next) => rust_i18n::t!(
                "admin.health.label_with_next",
                locale = loc,
                highest = h,
                next = next
            )
            .to_string(),
            None => rust_i18n::t!("admin.health.label_exhausted", locale = loc, highest = h)
                .to_string(),
        },
    }
}

fn build_provider_rows(
    registry: &Arc<ProviderRegistry>,
    map: &ProviderHealthMap,
    loc: &'static str,
    tz: chrono_tz::Tz,
) -> Vec<ProviderHealthRow> {
    let guard = map.read().ok();
    registry
        .iter()
        .map(|p| {
            let name = p.name().to_string();
            let (status_key, status_class, last_checked_label) = match guard.as_ref() {
                Some(g) => match g.get(&name) {
                    Some(h) => {
                        let (key, class) = match h.status {
                            ProviderStatus::Reachable => {
                                ("admin.health.provider_status_up", "bg-emerald-500")
                            }
                            ProviderStatus::Unreachable => {
                                ("admin.health.provider_status_down", "bg-red-500")
                            }
                            ProviderStatus::NotApplicable => {
                                ("admin.health.provider_status_na", "bg-stone-300")
                            }
                            ProviderStatus::Unknown => {
                                ("admin.health.provider_status_unknown", "bg-stone-300")
                            }
                        };
                        let label = match h.last_checked {
                            Some(ts) => rust_i18n::t!(
                                "admin.health.last_checked",
                                locale = loc,
                                when = crate::utils::local_time::format_local_date_time(ts.naive_utc(), tz)
                            )
                            .to_string(),
                            None => rust_i18n::t!(
                                "admin.health.last_checked_never",
                                locale = loc
                            )
                            .to_string(),
                        };
                        (key, class, label)
                    }
                    None => (
                        "admin.health.provider_status_unknown",
                        "bg-stone-300",
                        rust_i18n::t!("admin.health.last_checked_never", locale = loc).to_string(),
                    ),
                },
                None => (
                    "admin.health.provider_status_unknown",
                    "bg-stone-300",
                    rust_i18n::t!("admin.health.last_checked_never", locale = loc).to_string(),
                ),
            };
            ProviderHealthRow {
                name,
                status_label: rust_i18n::t!(status_key, locale = loc).to_string(),
                status_class,
                last_checked_label,
            }
        })
        .collect()
}

// ─── Tests ──────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::middleware::auth::{Role, Session};

    // ─── Tab resolution ─────────────────────────────────────

    #[test]
    fn test_tab_resolution_valid_names() {
        assert_eq!(
            AdminTab::from_query_str(Some("health")),
            AdminTab::Health
        );
        assert_eq!(
            AdminTab::from_query_str(Some("users")),
            AdminTab::Users
        );
        assert_eq!(
            AdminTab::from_query_str(Some("reference_data")),
            AdminTab::ReferenceData
        );
        assert_eq!(
            AdminTab::from_query_str(Some("trash")),
            AdminTab::Trash
        );
        assert_eq!(
            AdminTab::from_query_str(Some("system")),
            AdminTab::System
        );
        assert_eq!(
            AdminTab::from_query_str(Some("skills")),
            AdminTab::Skills
        );
        assert_eq!(AdminTab::Skills.as_str(), "skills");
        assert_eq!(AdminTab::Skills.hx_path(), "skills");
        assert_eq!(
            AdminTab::from_query_str(Some("backups")),
            AdminTab::Backups
        );
        assert_eq!(AdminTab::Backups.as_str(), "backups");
        assert_eq!(AdminTab::Backups.hx_path(), "backups");
    }

    #[test]
    fn test_tab_resolution_invalid_falls_back_to_health() {
        // Path-traversal attempt must not escape the enum.
        assert_eq!(
            AdminTab::from_query_str(Some("../../etc/passwd")),
            AdminTab::Health
        );
        // Unknown value.
        assert_eq!(
            AdminTab::from_query_str(Some("bogus")),
            AdminTab::Health
        );
        // Case sensitivity — exact match only.
        assert_eq!(
            AdminTab::from_query_str(Some("Health")),
            AdminTab::Health,
            "capitalized input falls through to default (Health)"
        );
    }

    #[test]
    fn test_tab_resolution_missing_falls_back_to_health() {
        assert_eq!(AdminTab::from_query_str(None), AdminTab::Health);
        assert_eq!(AdminTab::from_query_str(Some("")), AdminTab::Health);
    }

    #[test]
    fn test_tab_as_str_and_hx_path_match_url_conventions() {
        // i18n keys use snake_case (`reference_data`); URL paths use
        // hyphens (`reference-data`). Pinning both prevents a silent drift.
        assert_eq!(AdminTab::Health.as_str(), "health");
        assert_eq!(AdminTab::Health.hx_path(), "health");
        assert_eq!(AdminTab::ReferenceData.as_str(), "reference_data");
        assert_eq!(AdminTab::ReferenceData.hx_path(), "reference-data");
        assert_eq!(AdminTab::Trash.as_str(), "trash");
        assert_eq!(AdminTab::Trash.hx_path(), "trash");
    }

    // ─── Role gating — (role, path) → AppError pin ──────────
    //
    // These tests are *intentionally* limited to pinning the mapping between
    // `(role, /admin*)` and the `AppError` variant the handler's guard returns.
    // They do NOT invoke the `admin_page` / `admin_*_panel` handler functions
    // directly — the full request flow is exercised end-to-end by
    // `tests/role_gating.rs::anonymous_admin_redirects_to_login_with_next`,
    // `tests/role_gating.rs::librarian_admin_returns_403_forbidden`, and by
    // `tests/e2e/specs/journeys/admin-smoke.spec.ts`. Keeping this split means
    // the unit tests stay pool-free (fast; no `#[sqlx::test]`) while the
    // integration layer catches any drift in the handler's first-line guard.

    fn make_session(role: Role) -> Session {
        if role == Role::Anonymous {
            Session::anonymous_with_token(String::new())
        } else {
            Session {
                token: Some("t".to_string()),
                user_id: Some(1),
                role,
                csrf_token: String::new(),
                preferred_language: None,
                pending_proposals: None,
            }
        }
    }

    #[test]
    fn test_admin_handler_requires_admin_role_for_librarian() {
        match make_session(Role::Librarian).require_role_with_return(Role::Admin, "/admin", "fr") {
            Err(AppError::Forbidden(_)) => {}
            other => panic!("librarian on /admin: expected Forbidden, got {other:?}"),
        }
    }

    #[test]
    fn test_admin_handler_anonymous_returns_unauthorized_with_return() {
        match make_session(Role::Anonymous).require_role_with_return(Role::Admin, "/admin", "fr") {
            Err(AppError::UnauthorizedWithReturn(next)) => {
                assert_eq!(next, "/admin");
            }
            other => panic!("anonymous on /admin: expected UnauthorizedWithReturn, got {other:?}"),
        }
    }

    #[test]
    fn test_admin_handler_admin_role_passes() {
        assert!(
            make_session(Role::Admin)
                .require_role_with_return(Role::Admin, "/admin", "fr")
                .is_ok()
        );
    }

    // ─── Story 10-4: admin tabs mobile dropdown ─────────────

    /// Build an AdminShellTemplate with all 5 tabs and the named tab
    /// marked active, for use by the rendering tests below.
    fn admin_shell_with_active(active: AdminTab) -> AdminShellTemplate {
        let mk = |tab: AdminTab, label: &str, badge: i64| AdminTabItem {
            name: tab.as_str(),
            hx_path: tab.hx_path(),
            label: label.to_string(),
            aria_selected: tab == active,
            badge_count: badge,
            badge_aria: format!("{} {}", label, badge),
        };
        AdminShellTemplate {
            tabs: vec![
                mk(AdminTab::Health, "Health", 0),
                mk(AdminTab::Users, "Users", 0),
                mk(AdminTab::ReferenceData, "Reference data", 0),
                mk(AdminTab::Trash, "Trash", 3),
                mk(AdminTab::System, "System", 0),
            ],
            tabs_aria: "Admin tabs".to_string(),
            active_tab_name: active.as_str(),
            panel_html: "<p>panel body</p>".to_string(),
        }
    }

    /// Story 10-4 (closes #160): admin_tabs.html must render BOTH the
    /// mobile <select> dropdown (md:hidden) AND the desktop tablist
    /// (hidden md:flex). Both surfaces target the same #admin-shell
    /// endpoint so swap behaviour is identical from either path.
    #[test]
    fn admin_shell_renders_mobile_select_and_desktop_tablist() {
        use askama::Template;
        let html = admin_shell_with_active(AdminTab::Health).render().unwrap();
        // Mobile dropdown surface
        assert!(
            html.contains(r#"id="admin-tab-select""#),
            "mobile <select> must carry the well-known id"
        );
        assert!(
            html.contains(r#"<div class="md:hidden mb-6""#),
            "mobile wrapper must be md:hidden"
        );
        // HTMX wiring (per AC: name=tab, hx-get=/admin, change trigger,
        // push-url so back/forward work)
        assert!(html.contains(r#"name="tab""#));
        assert!(html.contains(r#"hx-get="/admin""#));
        assert!(html.contains(r#"hx-trigger="change""#));
        assert!(html.contains(r##"hx-target="#admin-shell""##));
        assert!(html.contains(r#"hx-push-url="true""#));
        // Desktop tablist surface
        assert!(
            html.contains(r#"class="hidden md:flex"#),
            "desktop tablist must be hidden md:flex"
        );
        assert!(html.contains(r#"role="tablist""#));
    }

    /// The selected tab must be reflected in BOTH the desktop tablist
    /// (aria-selected="true") and the mobile dropdown (`<option ... selected>`).
    #[test]
    fn admin_shell_selected_tab_is_reflected_in_both_surfaces() {
        use askama::Template;
        let html = admin_shell_with_active(AdminTab::Trash).render().unwrap();
        // Desktop: aria-selected="true" on the Trash tab anchor
        assert!(
            html.contains(r#"id="tab-trash""#) && html.contains(r#"aria-selected="true""#),
            "Trash tab anchor must carry aria-selected=true on desktop"
        );
        // Mobile: the Trash option carries `selected`. We pin the exact
        // string so a regression that drops the attribute fails loudly.
        assert!(
            html.contains(r#"<option value="trash" selected>"#),
            "Trash option must carry the `selected` attribute in the mobile dropdown"
        );
        // Badge count surfaces in the option label too (Trash carries 3)
        assert!(
            html.contains("Trash (3)"),
            "option label must include the badge count in parens"
        );
    }
}
