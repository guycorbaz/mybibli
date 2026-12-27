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
use crate::routes::merge_view::{FieldView, ImageAlts, MergeSearch};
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

/// The places in series, else the detected tome number (a hint: 23.6 leaves
/// the kept title's as it is).
fn places(record: &Record, loc: &str) -> String {
    if let Some(n) = record.detected_tome {
        return crate::services::tome::detected_label(n, loc);
    }
    record
        .series
        .iter()
        .map(|s| format!("{} · {}", s.series_name, s.tome_label(loc)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text fields, the main ones first: the form's name, the label's key, the
/// value. The title is taken apart without `..`: a column added later does not
/// compile until the comparison shows it.
fn values(r: &Record, loc: &str) -> Vec<(&'static str, &'static str, String)> {
    let text = |v: &Option<String>| v.clone().unwrap_or_default();
    let number = |v: &Option<i32>| v.map(|n| n.to_string()).unwrap_or_default();
    let TitleModel {
        title,
        original_title,
        subtitle,
        statement_of_responsibility,
        description,
        general_note,
        language,
        media_type,
        publication_date,
        publisher,
        edition_statement,
        collection_title,
        collection_number,
        isbn,
        issn,
        upc,
        dewey_code,
        page_count,
        track_count,
        total_duration,
        age_rating,
        issue_number,
        // Shown apart: the cover is an image, the genre has a name.
        cover_image_url: _,
        genre_id: _,
        // Not values of the book.
        id: _,
        manually_edited_fields: _,
        version: _,
    } = &r.title;
    let published = publication_date.map(|d| crate::utils::format_date_localized(d, loc)).unwrap_or_default();
    // One field: a number means nothing without its collection.
    let collection = format!("{} {}", text(collection_title), text(collection_number)).trim().to_string();
    let responsibility = text(statement_of_responsibility);
    vec![
        ("title", "metadata.field.title", title.clone()),
        ("subtitle", "metadata.field.subtitle", text(subtitle)),
        ("original_title", "metadata.field.original_title", text(original_title)),
        ("statement_of_responsibility", "metadata.field.statement_of_responsibility", responsibility),
        ("media_type", "title.form.media_type", media_label(media_type, loc)),
        ("genre", "metadata.field.genre", r.genre_name.clone()),
        ("language", "metadata.field.language", language.clone()),
        ("isbn", "metadata.field.isbn", text(isbn)),
        ("issn", "metadata.field.issn", text(issn)),
        ("upc", "metadata.field.upc", text(upc)),
        ("publisher", "metadata.field.publisher", text(publisher)),
        ("publication_date", "metadata.field.publication_date", published),
        ("edition_statement", "metadata.field.edition_statement", text(edition_statement)),
        ("collection", "metadata.field.collection", collection),
        ("dewey_code", "metadata.field.dewey_code", text(dewey_code)),
        ("page_count", "metadata.field.page_count", number(page_count)),
        ("track_count", "metadata.field.track_count", number(track_count)),
        ("total_duration", "metadata.field.total_duration", number(total_duration)),
        ("age_rating", "metadata.field.age_rating", text(age_rating)),
        ("issue_number", "metadata.field.issue_number", number(issue_number)),
        ("description", "metadata.field.description", text(description)),
        ("general_note", "metadata.field.general_note", text(general_note)),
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
    cover.image_alts = Some(ImageAlts {
        kept: crate::utils::cover_alt(loc, &c.kept.title.title),
        duplicate: crate::utils::cover_alt(loc, &c.duplicate.title.title),
    });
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
            MovingGroup { id: "labels", heading: t("labels.page_heading", loc), lines: c.labels.clone() },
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Two records that differ everywhere: every field is a line with a
    /// choice, each cover has its own title's name, the hint is shown.
    #[test]
    fn every_field_that_differs_is_a_choice() {
        let record = |n: i32| {
            let s = format!("v{n}");
            let title: TitleModel = serde_json::from_value(serde_json::json!({
                "id": n, "version": 1, "genre_id": n, "title": s, "language": s,
                "media_type": if n == 1 { "book" } else { "bd" }, "original_title": s, "subtitle": s,
                "statement_of_responsibility": s, "description": s, "general_note": s, "publisher": s,
                "publication_date": format!("200{n}-01-01"), "edition_statement": s, "collection_title": s,
                "collection_number": s, "isbn": s, "issn": s, "upc": s, "cover_image_url": s,
                "dewey_code": s, "page_count": n, "track_count": n, "total_duration": n, "age_rating": s,
                "issue_number": n
            }))
            .unwrap();
            Record { title, genre_name: s, contributors: vec![], series: vec![], detected_tome: Some(n) }
        };
        let c = Comparison {
            kept: record(1),
            duplicate: record(2),
            refusal: None,
            volumes: vec![],
            series: vec![],
            labels: vec![],
        };
        let fields = field_views(&c, "en");
        // 22 text fields, the cover, the series.
        assert_eq!(fields.len(), 24);
        for f in &fields {
            assert!(!f.kept.is_empty() && f.kept != f.duplicate, "{}", f.field);
            assert_eq!(f.choice, f.field != "series", "{}", f.field);
            assert!(!f.label.contains('.'), "{}", f.label);
        }
        let of = |name: &str| fields.iter().find(|f| f.field == name).unwrap();
        assert_eq!(of("collection").kept, "v1 v1");
        assert_eq!(of("series").duplicate, "Volume 2 (detected)");
        let alts = of("cover").image_alts.as_ref().unwrap();
        assert_eq!((alts.kept.as_str(), alts.duplicate.as_str()), ("Cover of v1", "Cover of v2"));
    }
}
