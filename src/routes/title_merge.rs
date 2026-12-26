//! Story 23-5 (#591) — compare two titles before a merge (administrators, D3).
//!
//! - `GET /title/{id}/merge` — a search field for the duplicate, then
//!   (`?duplicate=<id>`) both records side by side, a choice for each field
//!   that differs (D2, D20) and what moves to the kept title (D11). A pair
//!   that is never merged (D5, D12) shows the reason and no choice.
//! - `GET /title/{id}/merge/search` — the search field's answers, by name,
//!   ISBN or `#<id>`, without the kept title.
//!
//! Nothing is written: the merge itself is story 23-6.

use askama::Template;
use axum::extract::{OriginalUri, Path, Query, State};
use axum::response::Html;
use axum::{Extension, Json};

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::locale::Locale;
use crate::models::contributor::TitleContributorModel;
use crate::models::title::TitleModel;
use crate::models::volume_move::{self, MoveCandidate};
use crate::routes::contributor_merge::{MergePageQuery, SearchQuery};
use crate::routes::merge_view::{FieldView, MergeSearch};
use crate::routes::volume_move::{bounded_query, candidate_display};
use crate::services::title_id_search::parse_title_id;
use crate::services::title_merge::{self, Comparison, MovingVolume, Record, Refusal};

fn t(key: &str, loc: &str) -> String {
    rust_i18n::t!(key, locale = loc).to_string()
}

/// One heading and its lines under "Moved to the kept title".
pub struct MovingGroup {
    pub id: &'static str,
    pub heading: String,
    pub lines: Vec<String>,
}

pub struct CompareView {
    pub kept_heading: String,
    pub duplicate_heading: String,
    pub choose_values: String,
    pub empty_value: String,
    pub refusal: Option<String>,
    pub fields: Vec<FieldView>,
    pub will_move: String,
    pub moving: Vec<MovingGroup>,
}

#[derive(Template)]
#[template(path = "pages/title_merge.html")]
pub struct TitleMergeTemplate {
    pub base: crate::utils::BaseContextFields,
    pub title_name: String,
    pub heading: String,
    /// The kept title's page.
    pub base_url: String,
    pub search: MergeSearch,
    pub cancel_label: String,
    pub compare: Option<CompareView>,
}

fn media_label(media_type: &str, loc: &str) -> String {
    t(&format!("title.media_types.{media_type}"), loc)
}

fn refusal_text(refusal: Refusal, c: &Comparison, loc: &str) -> String {
    match refusal {
        Refusal::Code(code) => rust_i18n::t!("merge.refused_code", locale = loc, code = code),
        Refusal::Media => rust_i18n::t!(
            "merge.refused_media",
            locale = loc,
            a = media_label(&c.kept.title.media_type, loc),
            b = media_label(&c.duplicate.title.media_type, loc)
        ),
    }
    .to_string()
}

fn people(list: &[TitleContributorModel]) -> String {
    list.iter().map(|c| format!("{} ({})", c.contributor_name, c.role_name)).collect::<Vec<_>>().join("\n")
}

fn places(record: &Record, loc: &str) -> String {
    record
        .series
        .iter()
        .map(|s| format!("{} · {}", s.series_name, s.tome_label(loc)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text fields in the order of the edit form: the form's name, the
/// label's key, the value.
fn values(r: &Record, loc: &str) -> Vec<(&'static str, &'static str, String)> {
    let text = |v: &Option<String>| v.clone().unwrap_or_default();
    let number = |v: Option<i32>| v.map(|n| n.to_string()).unwrap_or_default();
    let m: &TitleModel = &r.title;
    vec![
        ("title", "metadata.field.title", m.title.clone()),
        ("subtitle", "metadata.field.subtitle", text(&m.subtitle)),
        ("original_title", "metadata.field.original_title", text(&m.original_title)),
        (
            "statement_of_responsibility",
            "metadata.field.statement_of_responsibility",
            text(&m.statement_of_responsibility),
        ),
        ("media_type", "title.form.media_type", media_label(&m.media_type, loc)),
        ("genre", "metadata.field.genre", r.genre_name.clone()),
        ("language", "metadata.field.language", m.language.clone()),
        ("isbn", "metadata.field.isbn", text(&m.isbn)),
        ("issn", "metadata.field.issn", text(&m.issn)),
        ("upc", "metadata.field.upc", text(&m.upc)),
        ("publisher", "metadata.field.publisher", text(&m.publisher)),
        (
            "publication_date",
            "metadata.field.publication_date",
            m.publication_date.map(|d| crate::utils::format_date_localized(d, loc)).unwrap_or_default(),
        ),
        ("edition_statement", "metadata.field.edition_statement", text(&m.edition_statement)),
        // One field: a number means nothing without its collection.
        (
            "collection",
            "metadata.field.collection",
            format!("{} {}", text(&m.collection_title), text(&m.collection_number)).trim().to_string(),
        ),
        ("dewey_code", "metadata.field.dewey_code", text(&m.dewey_code)),
        ("page_count", "metadata.field.page_count", number(m.page_count)),
        ("track_count", "metadata.field.track_count", number(m.track_count)),
        ("total_duration", "metadata.field.total_duration", number(m.total_duration)),
        ("age_rating", "metadata.field.age_rating", text(&m.age_rating)),
        ("issue_number", "metadata.field.issue_number", number(m.issue_number)),
        ("description", "metadata.field.description", text(&m.description)),
        ("general_note", "metadata.field.general_note", text(&m.general_note)),
    ]
}

fn field_views(c: &Comparison, loc: &str) -> Vec<FieldView> {
    let mut fields: Vec<FieldView> = values(&c.kept, loc)
        .into_iter()
        .zip(values(&c.duplicate, loc))
        .map(|((field, label, kept), (_, _, duplicate))| FieldView::text(field, t(label, loc), &kept, &duplicate))
        .collect();

    let mut contributors = FieldView::text(
        "contributors",
        t("title_detail.contributors", loc),
        &people(&c.kept.contributors),
        &people(&c.duplicate.contributors),
    );
    contributors.choice = !c.same_contributors();
    contributors.both = c.both_contributors().then(|| t("merge.contributors_both", loc));
    fields.insert(1, contributors);

    let address = |r: &Record| r.title.cover_image_url.clone().unwrap_or_default();
    let mut cover =
        FieldView::text("cover", t("proposals.kind_cover", loc), &address(&c.kept), &address(&c.duplicate));
    cover.image_alt = Some(crate::utils::cover_alt(loc, &c.kept.title.title));
    fields.push(cover);

    // Shown only: the kept title's own places stay, others move (D11).
    let mut series =
        FieldView::text("series", t("nav.series", loc), &places(&c.kept, loc), &places(&c.duplicate, loc));
    series.choice = false;
    fields.push(series);

    // Empty on both sides says nothing.
    fields.retain(|f| !(f.kept.is_empty() && f.duplicate.is_empty()));
    if c.refusal.is_some() {
        for f in &mut fields {
            f.choice = false;
            f.both = None;
        }
    }
    fields
}

fn volume_line(v: &MovingVolume, loc: &str) -> String {
    let mut parts = vec![v.label.clone()];
    parts.extend(v.location.clone());
    parts.extend(v.borrower.as_ref().map(|b| format!("{}{b}", t("volume.on_loan_to_prefix", loc))));
    parts.join(" — ")
}

fn compare_view(c: &Comparison, loc: &str) -> CompareView {
    let mut moving = Vec::new();
    if c.refusal.is_none() {
        moving = vec![
            MovingGroup {
                id: "volumes",
                heading: t("title_detail.volumes", loc),
                lines: c.volumes.iter().map(|v| volume_line(v, loc)).collect(),
            },
            MovingGroup {
                id: "series",
                heading: t("nav.series", loc),
                lines: c.series.iter().map(|s| format!("{} · {}", s.series_name, s.tome_label(loc))).collect(),
            },
            MovingGroup { id: "labels", heading: t("labels.heading", loc), lines: c.labels.clone() },
        ];
        moving.retain(|g| !g.lines.is_empty());
    }
    CompareView {
        kept_heading: format!("{} — #{}", t("merge.kept", loc), c.kept.title.id),
        duplicate_heading: format!("{} — #{}", t("merge.absorbed", loc), c.duplicate.title.id),
        choose_values: t("merge.choose_values", loc),
        empty_value: t("merge.empty_value", loc),
        refusal: c.refusal.map(|r| refusal_text(r, c, loc)),
        fields: field_views(c, loc),
        will_move: t("merge.will_move", loc),
        moving,
    }
}

pub async fn merge_page(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    Path(id): Path<u64>,
    Query(query): Query<MergePageQuery>,
) -> Result<Html<String>, AppError> {
    let loc = locale.0;
    session.require_role_with_return(Role::Admin, &format!("/title/{id}/merge"), loc)?;
    let title = TitleModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(t("error.not_found", loc)))?;
    let compare = match query.duplicate.as_deref().and_then(|d| d.trim().parse().ok()) {
        Some(duplicate) => title_merge::compare(&state.pool, id, duplicate).await?,
        None => None,
    };
    let template = TitleMergeTemplate {
        base: crate::utils::base_context(&session, loc, "title", &uri, state.page_settings()),
        title_name: title.title,
        heading: t("merge.action", loc),
        base_url: format!("/title/{id}"),
        search: MergeSearch {
            label: t("merge.title_search", loc),
            choose: t("merge.title_choose", loc),
            refused: query.duplicate.is_some() && compare.is_none(),
            continue_label: t("pagination.next", loc),
        },
        cancel_label: t("common.cancel", loc),
        compare: compare.as_ref().map(|c| compare_view(c, loc)),
    };
    template.render().map(Html).map_err(|_| AppError::TemplateRenderFailed { template: "title_merge" })
}

/// Duplicates often share name and author: the option ends with the number.
fn option_name(c: &MoveCandidate) -> String {
    match &c.isbn {
        Some(isbn) => format!("{} — {isbn} — #{}", candidate_display(c), c.id),
        None => format!("{} — #{}", candidate_display(c), c.id),
    }
}

pub async fn merge_search(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    session.require_role_with_return(Role::Admin, &format!("/title/{id}/merge"), locale.0)?;
    let q = bounded_query(query.q.trim());
    let found: Vec<MoveCandidate> = match parse_title_id(q) {
        Some(other) if other != id => volume_move::find_candidate(&state.pool, other).await?.into_iter().collect(),
        Some(_) => Vec::new(),
        None if q.chars().count() < 2 => Vec::new(),
        None => volume_move::search_candidates(&state.pool, q, id).await?,
    };
    Ok(Json(found.iter().map(|c| serde_json::json!({"id": c.id, "name": option_name(c)})).collect()))
}
