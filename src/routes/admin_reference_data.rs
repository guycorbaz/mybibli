//! Admin → Reference data CRUD (story 8-4).
//!
//! Houses the 4 sub-section CRUD handlers (Genres, Volume States,
//! Contributor Roles, Location Node Types) plus the panel renderer the
//! admin shell calls when the active tab is `AdminTab::ReferenceData`.
//!
//! Lives in its own module because Foundation Rule #12 caps source files
//! at 2000 lines and `routes/admin.rs` is already at 1500+. Every POST
//! handler here is automatically CSRF-protected (8-2 middleware) and
//! every handler's first line is `session.require_role_with_return(Role::Admin, …, locale.0)?`.

use askama::Template;
use axum::Extension;
use axum::extract::{Form, OriginalUri, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::{HtmxResponse, HxRequest, OobUpdate};
use crate::middleware::locale::Locale;
use crate::models::contributor_role::ContributorRoleModel;
use crate::models::genre::{GenreDeleteOutcome, GenreModel};
use crate::models::location_node_type::LocationNodeTypeModel;
use crate::models::volume_state::VolumeStateModel;
use crate::models::{CONFLICT_NAME_TAKEN, CreateOutcome, DeleteOutcome};
use crate::services::default_genre::{DefaultGenre, DefaultGenreService};
use crate::utils::feedback_html;

/// Storage_locations.node_type column is VARCHAR(50). Renaming a node type
/// to a longer name would fail the cascade UPDATE with a Data-too-long DB
/// error after the type-row UPDATE succeeded — opaque to the admin and
/// rolled back via transaction. Story 8-4 P3 validates the length up-front
/// in the handler so the rename cannot start.
const NODE_TYPE_CASCADE_NAME_MAX_LEN: usize = 50;

/// Lower bound for any URL `?version=` query string. The DB default for the
/// shared `version` column is `1` and only ever increments — values below 1
/// indicate a malformed/spoofed request. Story 8-4 P5.
const MIN_VALID_VERSION: i32 = 1;

pub(crate) fn require_valid_version(version: i32, loc: &'static str) -> Result<(), AppError> {
    if version < MIN_VALID_VERSION {
        return Err(AppError::BadRequest(
            rust_i18n::t!("error.reference_data.invalid_version", locale = loc).to_string(),
        ));
    }
    Ok(())
}

// ─── Form structs ──────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct CreateRefForm {
    pub name: String,
    pub _csrf_token: String,
}

#[derive(Deserialize)]
pub struct CreateVolumeStateForm {
    pub name: String,
    pub is_loanable: Option<String>,
    pub _csrf_token: String,
}

#[derive(Deserialize)]
pub struct RenameRefForm {
    pub name: String,
    pub version: i32,
    pub _csrf_token: String,
}

#[derive(Deserialize)]
pub struct DeleteRefForm {
    pub version: i32,
    pub _csrf_token: String,
}

#[derive(Deserialize)]
pub struct LoanableToggleForm {
    pub is_loanable: Option<String>,
    pub version: i32,
    pub _csrf_token: String,
    pub force: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VersionQuery {
    pub version: i32,
}

// ─── Display structs ───────────────────────────────────────────────

#[derive(Debug, Clone)]
pub(crate) struct RefRowDisplay {
    id: u64,
    name: String,
    version: i32,
    is_loanable: bool,
    loanable_label: String,
    usage_count: i64,
    usage_chip: String,
    edit_aria: String,
    delete_aria: String,
    /// Story 22-2 (#788) — genres only: the default-genre badge or the
    /// "Make default" action. Empty for the other sections.
    genre_default: GenreDefaultDisplay,
}

/// Story 22-2 (#788) — what a genre row shows about the default genre.
#[derive(Debug, Clone, Default)]
pub(crate) struct GenreDefaultDisplay {
    /// Genres section row: true once filled (the other sections leave it).
    shown: bool,
    is_default: bool,
    badge: String,
    make_label: String,
    make_aria: String,
    /// `settings.version` of `default_genre_id`, posted by "Make default".
    setting_version: i32,
}

#[derive(Debug, Clone)]
struct LoanSampleDisplay {
    label: String,
    borrower_name: String,
    loaned_at: String,
}

// ─── Template structs ──────────────────────────────────────────────

#[derive(Template)]
#[template(path = "fragments/admin_reference_data_panel.html")]
struct AdminReferenceDataPanel {
    csrf_token: String,
    panel_heading: String,
    section_genres: String,
    section_volume_states: String,
    section_contributor_roles: String,
    section_node_types: String,
    /// CR #443 — fifth section. Its list HTML is produced by
    /// `routes::admin_labels`, which owns the label handlers.
    section_labels: String,
    btn_add_genre: String,
    btn_add_state: String,
    btn_add_role: String,
    btn_add_node_type: String,
    btn_add_label: String,
    btn_save: String,
    btn_cancel: String,
    loanable_label: String,
    genres_list_html: String,
    volume_states_list_html: String,
    roles_list_html: String,
    node_types_list_html: String,
    labels_list_html: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_genres_list.html")]
struct AdminRefGenresList {
    entries: Vec<RefRowDisplay>,
    empty_state: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_volume_states_list.html")]
struct AdminRefVolumeStatesList {
    entries: Vec<RefRowDisplay>,
    empty_state: String,
    csrf_token: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_roles_list.html")]
struct AdminRefRolesList {
    entries: Vec<RefRowDisplay>,
    empty_state: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_node_types_list.html")]
struct AdminRefNodeTypesList {
    entries: Vec<RefRowDisplay>,
    empty_state: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_genre_row.html")]
struct AdminRefGenreRow {
    entry: RefRowDisplay,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_volume_state_row.html")]
struct AdminRefVolumeStateRow {
    entry: RefRowDisplay,
    csrf_token: String,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_role_row.html")]
struct AdminRefRoleRow {
    entry: RefRowDisplay,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_node_type_row.html")]
struct AdminRefNodeTypeRow {
    entry: RefRowDisplay,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_delete_modal.html")]
struct AdminRefDeleteModal {
    csrf_token: String,
    modal_heading: String,
    modal_body: String,
    btn_delete: String,
    btn_cancel: String,
    delete_endpoint: String,
    list_target: String,
    version: i32,
}

#[derive(Template)]
#[template(path = "fragments/admin_ref_loanable_warning_modal.html")]
struct AdminRefLoanableWarningModal {
    csrf_token: String,
    warning_heading: String,
    warning_body: String,
    sample_heading: String,
    btn_apply_anyway: String,
    btn_cancel: String,
    confirm_endpoint: String,
    row_target: String,
    row_revert_endpoint: String,
    version: i32,
    sample_loans: Vec<LoanSampleDisplay>,
}

// ─── Section identifier (for shared helpers) ───────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Genres,
    VolumeStates,
    ContributorRoles,
    NodeTypes,
    /// CR #443 — the fifth taxonomy. Shares the delete-modal and in-use
    /// refusal wording with the other four; only its usage count differs
    /// (summed across two join tables), and that lives in `LabelModel`.
    Labels,
}

impl Section {
    fn url_segment(self) -> &'static str {
        match self {
            Section::Genres => "genres",
            Section::VolumeStates => "volume-states",
            Section::ContributorRoles => "contributor-roles",
            Section::NodeTypes => "node-types",
            Section::Labels => "labels",
        }
    }

    fn list_target(self) -> &'static str {
        match self {
            Section::Genres => "#admin-ref-genres-list",
            Section::VolumeStates => "#admin-ref-volume-states-list",
            Section::ContributorRoles => "#admin-ref-roles-list",
            Section::NodeTypes => "#admin-ref-node-types-list",
            Section::Labels => "#admin-ref-labels-list",
        }
    }

    fn entity_label_key(self) -> &'static str {
        match self {
            Section::Genres => "admin.reference_data.entity_genre",
            Section::VolumeStates => "admin.reference_data.entity_state",
            Section::ContributorRoles => "admin.reference_data.entity_role",
            Section::NodeTypes => "admin.reference_data.entity_node_type",
            Section::Labels => "admin.reference_data.entity_label",
        }
    }

    fn plural_label_key(self) -> &'static str {
        match self {
            Section::Genres => "admin.reference_data.plural_genre",
            Section::VolumeStates => "admin.reference_data.plural_state",
            Section::ContributorRoles => "admin.reference_data.plural_role",
            Section::NodeTypes => "admin.reference_data.plural_node_type",
            Section::Labels => "admin.reference_data.plural_label",
        }
    }
}

// ─── Validation helpers ────────────────────────────────────────────

/// Story 8-4 P17: reject names that consist of (or contain) invisible /
/// directional Unicode codepoints. Without this check, two reference rows
/// with visually identical names but different invisible content can
/// coexist, defeating the UNIQUE constraint UX.
///
/// Blocklist focuses on the well-known troublemakers:
/// * U+200B-200D, U+2060, U+FEFF — zero-width joiners / no-break spaces
/// * U+202A-202E, U+2066-2069  — bidirectional control / overrides (RTL/LTR)
fn contains_invisible_unicode(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c,
            '\u{200B}'..='\u{200D}'
                | '\u{2060}'
                | '\u{FEFF}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        ) || c.is_control()
    })
}

pub(crate) fn validate_name(name: &str, loc: &'static str) -> Result<String, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::BadRequest(
            rust_i18n::t!("error.reference_data.name_empty", locale = loc).to_string(),
        ));
    }
    if trimmed.chars().count() > 255 {
        return Err(AppError::BadRequest(
            rust_i18n::t!("error.reference_data.name_too_long", locale = loc).to_string(),
        ));
    }
    if contains_invisible_unicode(trimmed) {
        return Err(AppError::BadRequest(
            rust_i18n::t!("error.reference_data.name_invalid_chars", locale = loc).to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn checkbox_to_bool(v: &Option<String>) -> bool {
    matches!(v.as_deref(), Some(s) if !s.is_empty() && s != "off" && s != "false")
}

/// Translate the `Conflict(CONFLICT_NAME_TAKEN)` marker returned by the
/// model layer into a user-facing localized message. Other AppErrors pass
/// through unchanged. Story 8-4 P13 — checks against the typed
/// `CONFLICT_NAME_TAKEN` constant from `models::mod` so a future model that
/// drops or reworks the marker is caught at compile time (the constant has
/// a single point of definition).
pub(crate) fn map_create_or_rename_conflict(err: AppError, loc: &'static str, name: &str) -> AppError {
    match err {
        AppError::Conflict(msg) if msg == CONFLICT_NAME_TAKEN => AppError::Conflict(
            rust_i18n::t!("error.reference_data.name_taken", locale = loc, name = name)
                .to_string(),
        ),
        _ => err,
    }
}

// ─── Display builders ──────────────────────────────────────────────

fn make_row(
    id: u64,
    name: &str,
    version: i32,
    is_loanable: bool,
    usage_count: i64,
    loc: &'static str,
    with_loanable_label: bool,
) -> RefRowDisplay {
    // Story 8-4 P10: only compute the localized "Loanable" label when the
    // row's section actually uses it (volume_states_row.html). Genres,
    // roles and node_types rows ignore the field — saving one i18n lookup
    // per row for those three sections.
    let loanable_label = if with_loanable_label {
        rust_i18n::t!("admin.reference_data.loanable_label", locale = loc).to_string()
    } else {
        String::new()
    };
    RefRowDisplay {
        id,
        name: name.to_string(),
        version,
        is_loanable,
        loanable_label,
        usage_count,
        usage_chip: rust_i18n::t!(
            "admin.reference_data.usage_count_chip",
            locale = loc,
            count = usage_count
        )
        .to_string(),
        edit_aria: rust_i18n::t!(
            "admin.reference_data.edit_aria",
            locale = loc,
            name = name
        )
        .to_string(),
        delete_aria: rust_i18n::t!(
            "admin.reference_data.delete_aria",
            locale = loc,
            name = name
        )
        .to_string(),
        genre_default: GenreDefaultDisplay::default(),
    }
}

/// Story 22-2 (#788) — fill a genre row's default-genre part.
fn with_genre_default(
    mut row: RefRowDisplay,
    default: &DefaultGenre,
    loc: &'static str,
) -> RefRowDisplay {
    let is_default = row.id == default.id;
    row.genre_default = GenreDefaultDisplay {
        shown: true,
        is_default,
        badge: rust_i18n::t!("admin.reference_data.genre_default_badge", locale = loc).to_string(),
        make_label: rust_i18n::t!("admin.reference_data.genre_make_default", locale = loc)
            .to_string(),
        make_aria: rust_i18n::t!(
            "admin.reference_data.genre_make_default_aria",
            locale = loc,
            name = row.name.as_str()
        )
        .to_string(),
        setting_version: default.setting_version,
    };
    row
}

/// Story 22-2 (#788) — the recorded default genre, recovering it first
/// when the setting names no live genre, so the panel always shows one.
pub(crate) async fn current_default_genre(
    pool: &crate::db::DbPool,
) -> Result<DefaultGenre, AppError> {
    if let Some(recorded) = DefaultGenreService::recorded(pool).await? {
        return Ok(recorded);
    }
    DefaultGenreService::id(pool).await?;
    DefaultGenreService::recorded(pool)
        .await?
        .ok_or_else(|| AppError::Internal("default genre not recorded".to_string()))
}

/// Story 22-2 (#788, D4) — the default genre is never deleted.
pub(crate) fn default_genre_delete_refused(loc: &'static str, name: &str) -> AppError {
    AppError::Conflict(
        rust_i18n::t!(
            "admin.reference_data.genre_default_delete_refused",
            locale = loc,
            name = name
        )
        .to_string(),
    )
}

pub(crate) async fn build_genre_rows(
    pool: &crate::db::DbPool,
    loc: &'static str,
) -> Result<Vec<RefRowDisplay>, AppError> {
    let default = current_default_genre(pool).await?;
    let entries = GenreModel::list_all(pool).await?;
    let mut rows = Vec::with_capacity(entries.len());
    for e in entries {
        let usage = GenreModel::count_usage(pool, e.id).await?;
        let row = make_row(e.id, &e.name, e.version, false, usage, loc, false);
        rows.push(with_genre_default(row, &default, loc));
    }
    Ok(rows)
}

async fn build_volume_state_rows(
    pool: &crate::db::DbPool,
    loc: &'static str,
) -> Result<Vec<RefRowDisplay>, AppError> {
    let entries = VolumeStateModel::list_all(pool).await?;
    let mut rows = Vec::with_capacity(entries.len());
    for e in entries {
        let usage = VolumeStateModel::count_usage(pool, e.id).await?;
        rows.push(make_row(e.id, &e.name, e.version, e.is_loanable, usage, loc, true));
    }
    Ok(rows)
}

async fn build_role_rows(
    pool: &crate::db::DbPool,
    loc: &'static str,
) -> Result<Vec<RefRowDisplay>, AppError> {
    let entries = ContributorRoleModel::list_all(pool).await?;
    let mut rows = Vec::with_capacity(entries.len());
    for e in entries {
        let usage = ContributorRoleModel::count_usage(pool, e.id).await?;
        rows.push(make_row(e.id, &e.name, e.version, false, usage, loc, false));
    }
    Ok(rows)
}

async fn build_node_type_rows(
    pool: &crate::db::DbPool,
    loc: &'static str,
) -> Result<Vec<RefRowDisplay>, AppError> {
    let entries = LocationNodeTypeModel::list_all(pool).await?;
    let mut rows = Vec::with_capacity(entries.len());
    for e in entries {
        let usage = LocationNodeTypeModel::count_usage(pool, e.id).await?;
        rows.push(make_row(e.id, &e.name, e.version, false, usage, loc, false));
    }
    Ok(rows)
}

pub(crate) fn render_genres_list(entries: Vec<RefRowDisplay>, loc: &'static str) -> Result<String, AppError> {
    AdminRefGenresList {
        entries,
        empty_state: rust_i18n::t!("admin.reference_data.empty_state", locale = loc).to_string(),
    }
    .render()
    .map_err(|_| AppError::Internal("genres list render failed".to_string()))
}

fn render_volume_states_list(entries: Vec<RefRowDisplay>, csrf: &str, loc: &'static str) -> Result<String, AppError> {
    AdminRefVolumeStatesList {
        entries,
        empty_state: rust_i18n::t!("admin.reference_data.empty_state", locale = loc).to_string(),
        csrf_token: csrf.to_string(),
    }
    .render()
    .map_err(|_| AppError::Internal("volume states list render failed".to_string()))
}

fn render_roles_list(entries: Vec<RefRowDisplay>, loc: &'static str) -> Result<String, AppError> {
    AdminRefRolesList {
        entries,
        empty_state: rust_i18n::t!("admin.reference_data.empty_state", locale = loc).to_string(),
    }
    .render()
    .map_err(|_| AppError::Internal("roles list render failed".to_string()))
}

fn render_node_types_list(entries: Vec<RefRowDisplay>, loc: &'static str) -> Result<String, AppError> {
    AdminRefNodeTypesList {
        entries,
        empty_state: rust_i18n::t!("admin.reference_data.empty_state", locale = loc).to_string(),
    }
    .render()
    .map_err(|_| AppError::Internal("node types list render failed".to_string()))
}

// ─── Public panel renderer (called by admin.rs render_panel) ──────

pub async fn render_panel_html(
    state: &AppState,
    loc: &'static str,
    session: &Session,
) -> Result<String, AppError> {
    let pool = &state.pool;
    let csrf = session.csrf_token.clone();

    let genre_rows = build_genre_rows(pool, loc).await?;
    let volume_state_rows = build_volume_state_rows(pool, loc).await?;
    let role_rows = build_role_rows(pool, loc).await?;
    let node_type_rows = build_node_type_rows(pool, loc).await?;

    let genres_list_html = render_genres_list(genre_rows, loc)?;
    let volume_states_list_html = render_volume_states_list(volume_state_rows, &csrf, loc)?;
    let roles_list_html = render_roles_list(role_rows, loc)?;
    let node_types_list_html = render_node_types_list(node_type_rows, loc)?;
    // CR #443 — rendered by the labels module, which owns the two-count usage
    // chip; this panel only places the section.
    let labels_list_html = crate::routes::admin_labels::render_section_html(state, loc).await?;

    let panel = AdminReferenceDataPanel {
        csrf_token: csrf,
        panel_heading: rust_i18n::t!("admin.reference_data.panel_heading", locale = loc).to_string(),
        section_genres: rust_i18n::t!("admin.reference_data.section_genres", locale = loc)
            .to_string(),
        section_volume_states: rust_i18n::t!(
            "admin.reference_data.section_volume_states",
            locale = loc
        )
        .to_string(),
        section_contributor_roles: rust_i18n::t!(
            "admin.reference_data.section_contributor_roles",
            locale = loc
        )
        .to_string(),
        section_node_types: rust_i18n::t!(
            "admin.reference_data.section_node_types",
            locale = loc
        )
        .to_string(),
        section_labels: rust_i18n::t!("admin.reference_data.section_labels", locale = loc)
            .to_string(),
        btn_add_genre: rust_i18n::t!("admin.reference_data.btn_add_genre", locale = loc)
            .to_string(),
        btn_add_state: rust_i18n::t!("admin.reference_data.btn_add_state", locale = loc)
            .to_string(),
        btn_add_role: rust_i18n::t!("admin.reference_data.btn_add_role", locale = loc).to_string(),
        btn_add_node_type: rust_i18n::t!(
            "admin.reference_data.btn_add_node_type",
            locale = loc
        )
        .to_string(),
        btn_add_label: rust_i18n::t!("admin.reference_data.btn_add_label", locale = loc)
            .to_string(),
        btn_save: rust_i18n::t!("admin.reference_data.btn_save", locale = loc).to_string(),
        btn_cancel: rust_i18n::t!("admin.reference_data.btn_cancel", locale = loc).to_string(),
        loanable_label: rust_i18n::t!("admin.reference_data.loanable_label", locale = loc)
            .to_string(),
        genres_list_html,
        volume_states_list_html,
        roles_list_html,
        node_types_list_html,
        labels_list_html,
    };
    panel
        .render()
        .map_err(|_| AppError::Internal("admin reference data panel render failed".to_string()))
}

// ─── Panel route (HTMX swap or full page via admin.rs render_admin) ─

pub async fn admin_reference_data_panel(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    HxRequest(is_htmx): HxRequest,
) -> Result<Response, AppError> {
    let return_path = uri
        .path_and_query()
        .map(|pq| pq.as_str().to_string())
        .unwrap_or_else(|| "/admin?tab=reference_data".to_string());
    session.require_role_with_return(Role::Admin, &return_path, locale.0)?;

    // The /admin/reference-data URL is hit by the admin tab bar (HTMX swap
    // into #admin-shell) and direct page navigation. Sub-section forms POST
    // to /admin/reference-data/<segment> instead, so there's no panel-only
    // HTMX swap on this URL. Route both paths through `render_admin` —
    // is_htmx=true returns just the shell HTML (tabs + panel), is_htmx=false
    // returns the full page wrapping the shell. Same root cause as story
    // 8-7 hit on /admin/trash.
    crate::routes::admin::render_admin_for_reference_data(
        &state, &session, locale.0, &uri, is_htmx,
    )
    .await
}

// ─── Helpers — render row + feedback as HtmxResponse ───────────────

pub(crate) fn success_feedback(loc: &'static str, key: &str, name: &str) -> String {
    let msg = rust_i18n::t!(key, locale = loc, name = name).to_string();
    feedback_html("success", &msg, "")
}

fn success_feedback_with_count(loc: &'static str, key: &str, name: &str, count: u64) -> String {
    let msg = rust_i18n::t!(key, locale = loc, name = name, count = count).to_string();
    feedback_html("success", &msg, "")
}

// ─── Genres CRUD ───────────────────────────────────────────────────

pub async fn genres_section(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let entries = build_genre_rows(&state.pool, loc).await?;
    let html = render_genres_list(entries, loc)?;
    Ok(Html(html))
}

pub async fn genres_create(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Form(form): Form<CreateRefForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    let outcome = GenreModel::create(&state.pool, &name)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;
    let feedback = match outcome {
        CreateOutcome::Created(_) => success_feedback(loc, "success.reference_data.created", &name),
        CreateOutcome::Reactivated(_) => {
            success_feedback(loc, "success.reference_data.reactivated", &name)
        }
    };
    let entries = build_genre_rows(&state.pool, loc).await?;
    let list_html = render_genres_list(entries, loc)?;
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn genres_rename(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<RenameRefForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    GenreModel::rename(&state.pool, id, form.version, &name)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;
    let row = GenreModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("genre".to_string()))?;
    let usage = GenreModel::count_usage(&state.pool, id).await?;
    let default = current_default_genre(&state.pool).await?;
    let entry = with_genre_default(
        make_row(row.id, &row.name, row.version, false, usage, loc, false),
        &default,
        loc,
    );
    let row_html = AdminRefGenreRow { entry }
        .render()
        .map_err(|_| AppError::Internal("genre row render failed".to_string()))?;
    let feedback = success_feedback(loc, "success.reference_data.renamed", &name);
    Ok(HtmxResponse {
        main: row_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn genres_delete_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Query(q): Query<VersionQuery>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    require_valid_version(q.version, loc)?;
    let row = GenreModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("genre".to_string()))?;
    if current_default_genre(&state.pool).await?.id == id {
        return Err(default_genre_delete_refused(loc, &row.name));
    }
    let html = render_delete_modal(
        Section::Genres,
        loc,
        &session.csrf_token,
        id,
        &row.name,
        q.version,
    )?;
    Ok(Html(html))
}

pub async fn genres_delete(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<DeleteRefForm>,
) -> Result<axum::response::Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let row = GenreModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("genre".to_string()))?;
    // Records the default first when it was missing, so the check inside
    // `delete_if_unused` (under the genre's row lock) sees it.
    current_default_genre(&state.pool).await?;
    match GenreModel::delete_if_unused(&state.pool, id, form.version).await? {
        GenreDeleteOutcome::InUse(usage) => {
            return Err(in_use_conflict(loc, Section::Genres, usage));
        }
        GenreDeleteOutcome::IsDefault => {
            return Err(default_genre_delete_refused(loc, &row.name));
        }
        GenreDeleteOutcome::Deleted => {}
    }

    // Render fresh list + close modal via OOB (admin-modal-slot cleared).
    // polish-1 AC2 layered on top: ALSO emit `HX-Trigger: modal-close` so
    // the new inline-form.js listener participates in the close path. The
    // OOB swap stays as belt-and-suspenders — both mechanisms target
    // `#admin-modal-slot.innerHTML = ""` and `innerHTML = ""` is
    // idempotent if the slot is already empty.
    let entries = build_genre_rows(&state.pool, loc).await?;
    let list_html = render_genres_list(entries, loc)?;
    let feedback = success_feedback(loc, "success.reference_data.deleted", &row.name);
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![
            OobUpdate { swap_mode: Default::default(),
                target: "feedback-list".to_string(),
                content: feedback,
            },
            OobUpdate { swap_mode: Default::default(),
                target: "admin-modal-slot".to_string(),
                content: String::new(),
            },
        ],
    }
    .into_response_with_hx_trigger("modal-close"))
}

// ─── Volume States CRUD ────────────────────────────────────────────

pub async fn volume_states_section(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let entries = build_volume_state_rows(&state.pool, loc).await?;
    let html = render_volume_states_list(entries, &session.csrf_token, loc)?;
    Ok(Html(html))
}

pub async fn volume_states_create(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Form(form): Form<CreateVolumeStateForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    let is_loanable = checkbox_to_bool(&form.is_loanable);
    let outcome = VolumeStateModel::create(&state.pool, &name, is_loanable)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;
    let feedback = match outcome {
        CreateOutcome::Created(_) => success_feedback(loc, "success.reference_data.created", &name),
        CreateOutcome::Reactivated(_) => {
            success_feedback(loc, "success.reference_data.reactivated", &name)
        }
    };
    let entries = build_volume_state_rows(&state.pool, loc).await?;
    let list_html = render_volume_states_list(entries, &session.csrf_token, loc)?;
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn volume_states_rename(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<RenameRefForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    VolumeStateModel::rename(&state.pool, id, form.version, &name)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;
    let row = VolumeStateModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("volume_state".to_string()))?;
    let usage = VolumeStateModel::count_usage(&state.pool, id).await?;
    let entry = make_row(row.id, &row.name, row.version, row.is_loanable, usage, loc, true);
    let row_html = AdminRefVolumeStateRow {
        entry,
        csrf_token: session.csrf_token.clone(),
    }
    .render()
    .map_err(|_| AppError::Internal("volume state row render failed".to_string()))?;
    let feedback = success_feedback(loc, "success.reference_data.renamed", &name);
    Ok(HtmxResponse {
        main: row_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn volume_states_delete_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Query(q): Query<VersionQuery>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    require_valid_version(q.version, loc)?;
    let row = VolumeStateModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("volume_state".to_string()))?;
    let html = render_delete_modal(
        Section::VolumeStates,
        loc,
        &session.csrf_token,
        id,
        &row.name,
        q.version,
    )?;
    Ok(Html(html))
}

pub async fn volume_states_delete(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<DeleteRefForm>,
) -> Result<axum::response::Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let row = VolumeStateModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("volume_state".to_string()))?;
    match VolumeStateModel::delete_if_unused(&state.pool, id, form.version).await? {
        DeleteOutcome::InUse(usage) => {
            return Err(in_use_conflict(loc, Section::VolumeStates, usage));
        }
        DeleteOutcome::Deleted => {}
    }
    let entries = build_volume_state_rows(&state.pool, loc).await?;
    let list_html = render_volume_states_list(entries, &session.csrf_token, loc)?;
    let feedback = success_feedback(loc, "success.reference_data.deleted", &row.name);
    // polish-1 AC2: HX-Trigger: modal-close + existing OOB (belt-and-
    // suspenders, see genres_delete comment for rationale).
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![
            OobUpdate { swap_mode: Default::default(),
                target: "feedback-list".to_string(),
                content: feedback,
            },
            OobUpdate { swap_mode: Default::default(),
                target: "admin-modal-slot".to_string(),
                content: String::new(),
            },
        ],
    }
    .into_response_with_hx_trigger("modal-close"))
}

pub async fn volume_states_loanable_toggle(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<LoanableToggleForm>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let new_loanable = checkbox_to_bool(&form.is_loanable);
    // Story 8-4 P33 (D2-b): the `force` field on the toggle form is intentionally
    // ignored. Server-side enforcement: when T→F + active>0, the ONLY way to
    // proceed is via the dedicated `/loanable/confirm` endpoint, which re-queries
    // the DB. A spoofed `force=true` here can no longer bypass the active-loan
    // check.
    let _ = form.force;

    let row = VolumeStateModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("volume_state".to_string()))?;

    if row.is_loanable && !new_loanable {
        let active = VolumeStateModel::count_active_loans_for_state(&state.pool, id).await?;
        if active > 0 {
            let samples = sample_active_loans(&state.pool, id, 5, state.time_zone()).await?;
            // Story 8-4 P2: pass `row.version` (DB-authoritative) so the
            // modal carries the current version even if the form's was
            // somehow racing with another edit.
            let modal_html = render_loanable_warning_modal(
                loc,
                &session.csrf_token,
                id,
                &row.name,
                row.version,
                active,
                samples,
            )?;
            // Story 8-4 P6: retarget the modal to `#admin-modal-slot` so it
            // mounts in the global slot rather than overwriting the row's
            // HTML in `#admin-ref-volume-states-row-{id}`.
            let mut response = (StatusCode::OK, Html(modal_html)).into_response();
            let headers = response.headers_mut();
            headers.insert(
                "HX-Retarget",
                axum::http::HeaderValue::from_static("#admin-modal-slot"),
            );
            headers.insert(
                "HX-Reswap",
                axum::http::HeaderValue::from_static("innerHTML"),
            );
            return Ok(response);
        }
    }

    apply_loanable_toggle(
        &state.pool,
        &session,
        loc,
        id,
        form.version,
        new_loanable,
        false,
    )
    .await
}

pub async fn volume_states_loanable_confirm(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<LoanableToggleForm>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let new_loanable = checkbox_to_bool(&form.is_loanable);

    // Story 8-4 P11: re-query active loans at apply time. The warning the
    // admin saw may have been stale (loans returned / new loans created
    // between the warning render and this confirm). Log the divergence for
    // forensics; don't block the apply since the admin's intent is explicit.
    if !new_loanable {
        let active_now =
            VolumeStateModel::count_active_loans_for_state(&state.pool, id).await?;
        tracing::info!(
            state_id = id,
            active_loans_at_apply = active_now,
            new_loanable = new_loanable,
            "loanable toggle confirmed"
        );
    }

    apply_loanable_toggle(
        &state.pool,
        &session,
        loc,
        id,
        form.version,
        new_loanable,
        true,
    )
    .await
}

async fn apply_loanable_toggle(
    pool: &crate::db::DbPool,
    session: &Session,
    loc: &'static str,
    id: u64,
    version: i32,
    new_loanable: bool,
    close_modal: bool,
) -> Result<Response, AppError> {
    VolumeStateModel::set_loanable(pool, id, version, new_loanable).await?;
    let row = VolumeStateModel::find_by_id(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("volume_state".to_string()))?;
    let usage = VolumeStateModel::count_usage(pool, id).await?;
    let entry = make_row(row.id, &row.name, row.version, row.is_loanable, usage, loc, true);
    let row_html = AdminRefVolumeStateRow {
        entry,
        csrf_token: session.csrf_token.clone(),
    }
    .render()
    .map_err(|_| AppError::Internal("volume state row render failed".to_string()))?;
    let feedback_key = if new_loanable {
        "success.reference_data.loanable_on"
    } else {
        "success.reference_data.loanable_off"
    };
    let feedback = success_feedback(loc, feedback_key, &row.name);
    let mut oob = vec![OobUpdate { swap_mode: Default::default(),
        target: "feedback-list".to_string(),
        content: feedback,
    }];
    if close_modal {
        oob.push(OobUpdate { swap_mode: Default::default(),
            target: "admin-modal-slot".to_string(),
            content: String::new(),
        });
    }
    let response = HtmxResponse {
        main: row_html,
        oob,
    };
    // polish-1 AC2: when this call originated from the loanable-warning
    // modal Confirm (close_modal == true), also fire `HX-Trigger:
    // modal-close` so the new inline-form.js listener participates in
    // the close path (belt-and-suspenders with the OOB above). When
    // called from the inline toggle (close_modal == false, no modal
    // is open), the trigger is unnecessary — return the bare response.
    if close_modal {
        Ok(response.into_response_with_hx_trigger("modal-close"))
    } else {
        Ok(response.into_response())
    }
}

pub async fn volume_states_row_view(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let row = VolumeStateModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("volume_state".to_string()))?;
    let usage = VolumeStateModel::count_usage(&state.pool, id).await?;
    let entry = make_row(row.id, &row.name, row.version, row.is_loanable, usage, loc, true);
    let html = AdminRefVolumeStateRow {
        entry,
        csrf_token: session.csrf_token.clone(),
    }
    .render()
    .map_err(|_| AppError::Internal("volume state row render failed".to_string()))?;
    Ok(Html(html))
}

// ─── Contributor Roles CRUD ────────────────────────────────────────

pub async fn roles_section(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let entries = build_role_rows(&state.pool, loc).await?;
    let html = render_roles_list(entries, loc)?;
    Ok(Html(html))
}

pub async fn roles_create(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Form(form): Form<CreateRefForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    let outcome = ContributorRoleModel::create(&state.pool, &name)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;
    let feedback = match outcome {
        CreateOutcome::Created(_) => success_feedback(loc, "success.reference_data.created", &name),
        CreateOutcome::Reactivated(_) => {
            success_feedback(loc, "success.reference_data.reactivated", &name)
        }
    };
    let entries = build_role_rows(&state.pool, loc).await?;
    let list_html = render_roles_list(entries, loc)?;
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn roles_rename(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<RenameRefForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    ContributorRoleModel::rename(&state.pool, id, form.version, &name)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;
    let row = ContributorRoleModel::get(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("contributor_role".to_string()))?;
    let usage = ContributorRoleModel::count_usage(&state.pool, id).await?;
    let entry = make_row(row.id, &row.name, row.version, false, usage, loc, false);
    let row_html = AdminRefRoleRow { entry }
        .render()
        .map_err(|_| AppError::Internal("role row render failed".to_string()))?;
    let feedback = success_feedback(loc, "success.reference_data.renamed", &name);
    Ok(HtmxResponse {
        main: row_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn roles_delete_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Query(q): Query<VersionQuery>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    require_valid_version(q.version, loc)?;
    let row = ContributorRoleModel::get(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("contributor_role".to_string()))?;
    let html = render_delete_modal(
        Section::ContributorRoles,
        loc,
        &session.csrf_token,
        id,
        &row.name,
        q.version,
    )?;
    Ok(Html(html))
}

pub async fn roles_delete(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<DeleteRefForm>,
) -> Result<axum::response::Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let row = ContributorRoleModel::get(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("contributor_role".to_string()))?;
    match ContributorRoleModel::delete_if_unused(&state.pool, id, form.version).await? {
        DeleteOutcome::InUse(usage) => {
            return Err(in_use_conflict(loc, Section::ContributorRoles, usage));
        }
        DeleteOutcome::Deleted => {}
    }
    let entries = build_role_rows(&state.pool, loc).await?;
    let list_html = render_roles_list(entries, loc)?;
    let feedback = success_feedback(loc, "success.reference_data.deleted", &row.name);
    // polish-1 AC2: HX-Trigger: modal-close + existing OOB (belt-and-
    // suspenders, see genres_delete comment for rationale).
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![
            OobUpdate { swap_mode: Default::default(),
                target: "feedback-list".to_string(),
                content: feedback,
            },
            OobUpdate { swap_mode: Default::default(),
                target: "admin-modal-slot".to_string(),
                content: String::new(),
            },
        ],
    }
    .into_response_with_hx_trigger("modal-close"))
}

// ─── Location Node Types CRUD ──────────────────────────────────────

pub async fn node_types_section(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let entries = build_node_type_rows(&state.pool, loc).await?;
    let html = render_node_types_list(entries, loc)?;
    Ok(Html(html))
}

pub async fn node_types_create(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Form(form): Form<CreateRefForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    let outcome = LocationNodeTypeModel::create(&state.pool, &name)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;
    let feedback = match outcome {
        CreateOutcome::Created(_) => success_feedback(loc, "success.reference_data.created", &name),
        CreateOutcome::Reactivated(_) => {
            success_feedback(loc, "success.reference_data.reactivated", &name)
        }
    };
    let entries = build_node_type_rows(&state.pool, loc).await?;
    let list_html = render_node_types_list(entries, loc)?;
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn node_types_rename(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<RenameRefForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let name = validate_name(&form.name, loc)?;
    // Story 8-4 P3: storage_locations.node_type is VARCHAR(50). Reject
    // longer names up-front so the cascade can never fail mid-transaction
    // with an opaque "Data too long for column" DB error.
    if name.chars().count() > NODE_TYPE_CASCADE_NAME_MAX_LEN {
        return Err(AppError::BadRequest(
            rust_i18n::t!(
                "error.reference_data.node_type_name_too_long_for_cascade",
                locale = loc,
                max = NODE_TYPE_CASCADE_NAME_MAX_LEN
            )
            .to_string(),
        ));
    }

    let cascade_rows = LocationNodeTypeModel::rename(&state.pool, id, form.version, &name)
        .await
        .map_err(|err| map_create_or_rename_conflict(err, loc, &name))?;

    tracing::info!(
        node_type_id = id,
        new_name = %name,
        cascade_rows = cascade_rows,
        "Renamed location_node_type"
    );

    let row = LocationNodeTypeModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("location_node_type".to_string()))?;
    let usage = LocationNodeTypeModel::count_usage(&state.pool, id).await?;
    let entry = make_row(row.id, &row.name, row.version, false, usage, loc, false);
    let row_html = AdminRefNodeTypeRow { entry }
        .render()
        .map_err(|_| AppError::Internal("node type row render failed".to_string()))?;

    // Story 8-4 P16: split singular/plural i18n keys instead of carrying
    // the awkward "(s)" parenthetical. `_one` reads "1 location updated";
    // `_other` reads "N locations updated"; cascade=0 falls through to the
    // plain "renamed" message (no cascade count).
    let feedback = match cascade_rows {
        0 => success_feedback(loc, "success.reference_data.renamed", &name),
        1 => success_feedback_with_count(
            loc,
            "success.reference_data.node_type_renamed_cascaded_one",
            &name,
            1,
        ),
        _ => success_feedback_with_count(
            loc,
            "success.reference_data.node_type_renamed_cascaded_other",
            &name,
            cascade_rows,
        ),
    };

    Ok(HtmxResponse {
        main: row_html,
        oob: vec![OobUpdate { swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}

pub async fn node_types_delete_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Query(q): Query<VersionQuery>,
) -> Result<Html<String>, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    require_valid_version(q.version, loc)?;
    let row = LocationNodeTypeModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("location_node_type".to_string()))?;
    let html = render_delete_modal(
        Section::NodeTypes,
        loc,
        &session.csrf_token,
        id,
        &row.name,
        q.version,
    )?;
    Ok(Html(html))
}

pub async fn node_types_delete(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<DeleteRefForm>,
) -> Result<axum::response::Response, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    let row = LocationNodeTypeModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("location_node_type".to_string()))?;
    match LocationNodeTypeModel::delete_if_unused(&state.pool, id, form.version).await? {
        DeleteOutcome::InUse(usage) => {
            return Err(in_use_conflict(loc, Section::NodeTypes, usage));
        }
        DeleteOutcome::Deleted => {}
    }
    let entries = build_node_type_rows(&state.pool, loc).await?;
    let list_html = render_node_types_list(entries, loc)?;
    let feedback = success_feedback(loc, "success.reference_data.deleted", &row.name);
    // polish-1 AC2: HX-Trigger: modal-close + existing OOB (belt-and-
    // suspenders, see genres_delete comment for rationale).
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![
            OobUpdate { swap_mode: Default::default(),
                target: "feedback-list".to_string(),
                content: feedback,
            },
            OobUpdate { swap_mode: Default::default(),
                target: "admin-modal-slot".to_string(),
                content: String::new(),
            },
        ],
    }
    .into_response_with_hx_trigger("modal-close"))
}

// ─── Modal renderers ───────────────────────────────────────────────

pub(crate) fn render_delete_modal(
    section: Section,
    loc: &'static str,
    csrf: &str,
    id: u64,
    item_name: &str,
    version: i32,
) -> Result<String, AppError> {
    let entity = rust_i18n::t!(section.entity_label_key(), locale = loc).to_string();
    let modal = AdminRefDeleteModal {
        csrf_token: csrf.to_string(),
        modal_heading: rust_i18n::t!(
            "admin.reference_data.delete_modal_heading",
            locale = loc,
            entity = &entity
        )
        .to_string(),
        modal_body: rust_i18n::t!(
            "admin.reference_data.delete_modal_body",
            locale = loc,
            name = item_name
        )
        .to_string(),
        btn_delete: rust_i18n::t!("admin.reference_data.btn_delete", locale = loc).to_string(),
        btn_cancel: rust_i18n::t!("admin.reference_data.btn_cancel", locale = loc).to_string(),
        delete_endpoint: format!("/admin/reference-data/{}/{}/delete", section.url_segment(), id),
        list_target: section.list_target().to_string(),
        version,
    };
    modal
        .render()
        .map_err(|_| AppError::Internal("delete modal render failed".to_string()))
}

fn render_loanable_warning_modal(
    loc: &'static str,
    csrf: &str,
    id: u64,
    name: &str,
    version: i32,
    active_count: i64,
    sample_loans: Vec<LoanSampleDisplay>,
) -> Result<String, AppError> {
    let modal = AdminRefLoanableWarningModal {
        csrf_token: csrf.to_string(),
        warning_heading: rust_i18n::t!(
            "admin.reference_data.loanable_warning_heading",
            locale = loc,
            count = active_count
        )
        .to_string(),
        warning_body: rust_i18n::t!(
            "admin.reference_data.loanable_warning_body",
            locale = loc,
            name = name,
            count = active_count
        )
        .to_string(),
        sample_heading: rust_i18n::t!(
            "admin.reference_data.loanable_warning_sample_heading",
            locale = loc
        )
        .to_string(),
        btn_apply_anyway: rust_i18n::t!(
            "admin.reference_data.btn_apply_anyway",
            locale = loc
        )
        .to_string(),
        btn_cancel: rust_i18n::t!("admin.reference_data.btn_cancel", locale = loc).to_string(),
        confirm_endpoint: format!("/admin/reference-data/volume-states/{}/loanable/confirm", id),
        row_target: format!("#admin-ref-volume-states-row-{}", id),
        row_revert_endpoint: format!("/admin/reference-data/volume-states/{}/row", id),
        version,
        sample_loans,
    };
    modal
        .render()
        .map_err(|_| AppError::Internal("loanable warning modal render failed".to_string()))
}

pub(crate) fn in_use_conflict(loc: &'static str, section: Section, count: i64) -> AppError {
    let singular = rust_i18n::t!(section.entity_label_key(), locale = loc).to_string();
    let plural = rust_i18n::t!(section.plural_label_key(), locale = loc).to_string();
    let msg = rust_i18n::t!(
        "error.reference_data.in_use_no_link",
        locale = loc,
        count = count,
        plural = &plural,
        singular = &singular
    )
    .to_string();
    AppError::Conflict(msg)
}

async fn sample_active_loans(
    pool: &crate::db::DbPool,
    state_id: u64,
    limit: i64,
    tz: chrono_tz::Tz,
) -> Result<Vec<LoanSampleDisplay>, AppError> {
    // Story 8-4 P26: deterministic tiebreaker (`l.id DESC`) so two loans
    // sharing the same `loaned_at` timestamp don't shuffle between renders.
    let rows = sqlx::query(
        "SELECT v.label AS volume_label, b.name AS borrower_name, l.loaned_at \
           FROM loans l \
           JOIN volumes v ON l.volume_id = v.id \
           JOIN borrowers b ON l.borrower_id = b.id \
          WHERE v.condition_state_id = ? \
            AND l.returned_at IS NULL \
            AND l.deleted_at IS NULL \
            AND v.deleted_at IS NULL \
            AND b.deleted_at IS NULL \
          ORDER BY l.loaned_at DESC, l.id DESC \
          LIMIT ?",
    )
    .bind(state_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    use sqlx::Row;
    let mut samples = Vec::with_capacity(rows.len());
    for r in &rows {
        // Story 8-4 P9: propagate decode errors instead of papering over
        // them with `unwrap_or_default()`. `volumes.label`, `borrowers.name`
        // and `loans.loaned_at` are NOT NULL per migrations 20260329000000,
        // so a try_get failure here means the schema actually drifted —
        // surfacing it as 500 is correct.
        let label: String = r.try_get("volume_label")?;
        let borrower: String = r.try_get("borrower_name")?;
        let loaned_at: chrono::NaiveDateTime = r.try_get("loaned_at")?;
        samples.push(LoanSampleDisplay {
            label,
            borrower_name: borrower,
            loaned_at: crate::utils::local_time::format_local_date(loaned_at, tz),
        });
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_name_rejects_empty() {
        assert!(matches!(
            validate_name("   ", "en"),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn test_validate_name_rejects_too_long() {
        let long = "a".repeat(256);
        assert!(matches!(
            validate_name(&long, "en"),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn test_validate_name_trims() {
        assert_eq!(validate_name("  hello  ", "en").unwrap(), "hello");
    }

    #[test]
    fn test_checkbox_to_bool() {
        assert!(checkbox_to_bool(&Some("on".to_string())));
        assert!(checkbox_to_bool(&Some("true".to_string())));
        assert!(!checkbox_to_bool(&None));
        assert!(!checkbox_to_bool(&Some("off".to_string())));
        assert!(!checkbox_to_bool(&Some(String::new())));
    }

    #[test]
    fn test_section_url_segment() {
        assert_eq!(Section::Genres.url_segment(), "genres");
        assert_eq!(Section::VolumeStates.url_segment(), "volume-states");
        assert_eq!(Section::ContributorRoles.url_segment(), "contributor-roles");
        assert_eq!(Section::NodeTypes.url_segment(), "node-types");
    }

    #[test]
    fn test_in_use_conflict_returns_localized_conflict() {
        match in_use_conflict("en", Section::Genres, 3) {
            AppError::Conflict(msg) => {
                assert!(msg.contains("3"));
                assert!(msg.to_lowercase().contains("cannot delete"));
            }
            other => panic!("expected Conflict, got {other:?}"),
        }
    }
}
