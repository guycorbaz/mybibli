//! Story 11-6 — the title detail document.
//!
//! One JSON shape for a title with its contributors, volumes and series
//! assignments, served by `GET /api/v1/titles/{id}` (and the PATCH
//! response) and by the MCP `get_title` tool. Moved here from
//! `routes/api_v1.rs` so the MCP layer reaches it through `services/`
//! (AR27) instead of a route module.
//!
//! The DTOs are deliberately separate from the DB models so the
//! contract evolves independently of the schema. Soft-deleted rows never
//! appear: every model call below filters `deleted_at IS NULL`.

use serde::Serialize;

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::contributor::TitleContributorModel;
use crate::models::date_added::{DatedTable, find_timestamps};
use crate::models::genre::GenreModel;
use crate::models::label::{LabelModel, LabelTarget};
use crate::models::series::TitleSeriesModel;
use crate::models::title::TitleModel;
use crate::models::proposal::ProposalModel;
use crate::models::volume::VolumeModel;
use crate::models::volume_value::{VolumeValueModel, VolumeValueState};
use crate::services::proposal_history::rfc3339_utc;

#[derive(Debug, Serialize)]
pub struct TitleDetail {
    pub id: u64,
    pub title: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub language: String,
    pub media_type: String,
    pub isbn: Option<String>,
    pub issn: Option<String>,
    pub upc: Option<String>,
    pub publisher: Option<String>,
    pub publication_date: Option<String>, // ISO 8601 (YYYY-MM-DD)
    pub cover_image_url: Option<String>,
    pub genre_id: u64,
    pub genre_name: Option<String>,
    pub dewey_code: Option<String>,
    pub page_count: Option<i32>,
    pub track_count: Option<i32>,
    pub total_duration: Option<i32>,
    pub age_rating: Option<String>,
    pub issue_number: Option<i32>,
    pub contributors: Vec<TitleDetailContributor>,
    pub volumes: Vec<TitleDetailVolume>,
    pub series: Vec<TitleDetailSeries>,
    pub version: i32,
    /// Story 13-7 (#586) — when the title was entered and last changed
    /// (ISO 8601, UTC). `updated_at` moves on any change to the row,
    /// including a background metadata refresh.
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TitleDetailContributor {
    pub id: u64,
    /// Story 23-9 — this person in this role on this title.
    pub credit_id: u64,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct TitleDetailVolume {
    pub id: u64,
    pub label: String,
    pub location_name: Option<String>,
    pub location_label: Option<String>,
    /// Story 13-6 — the full location path root → leaf
    /// ("Maison → Salon → Étagère 3"); `location_name` stays the leaf.
    pub location_path: Option<String>,
    pub condition_name: Option<String>,
    /// Story 13-7 (#586) — when the volume was entered (ISO 8601, UTC).
    pub created_at: Option<String>,
    /// Story 13-9 (#581) — the labels the volume carries. Filled for the
    /// MCP `get_title` only; absent from the `/api/v1` document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<LabelRef>>,
    /// Story 15-5 (D8) — the edition note and amounts. Filled for the MCP
    /// `get_title` only; absent from the `/api/v1` document.
    #[serde(flatten)]
    pub value: Option<AgentVolumeValue>,
}

/// Story 15-5 — an amount as an agent reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AmountDoc {
    pub amount: f64,
    pub currency: Option<String>,
}

/// Story 15-5 — a current value with its date (ISO 8601 UTC).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValueDoc {
    pub amount: f64,
    pub currency: Option<String>,
    pub updated_at: Option<String>,
}

/// Story 15-5 — what an agent estimating a volume reads besides its
/// condition (`condition_name`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgentVolumeValue {
    pub edition_comment: Option<String>,
    pub purchase_price: Option<AmountDoc>,
    pub current_value: Option<ValueDoc>,
}

impl AgentVolumeValue {
    pub fn of(state: &VolumeValueState, edition_comment: Option<String>) -> Self {
        let amount = |cents: i64| cents as f64 / 100.0;
        AgentVolumeValue {
            edition_comment: edition_comment.filter(|c| !c.trim().is_empty()),
            purchase_price: state.purchase_price.as_ref().map(|a| AmountDoc {
                amount: amount(a.cents),
                currency: a.currency.clone(),
            }),
            current_value: state.current_value.as_ref().map(|a| ValueDoc {
                amount: amount(a.cents),
                currency: a.currency.clone(),
                updated_at: state.current_value_updated_at.map(rfc3339_utc),
            }),
        }
    }
}

/// Story 13-9 — a label as an agent reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LabelRef {
    pub id: u64,
    pub name: String,
}

impl From<LabelModel> for LabelRef {
    fn from(l: LabelModel) -> Self {
        LabelRef {
            id: l.id,
            name: l.name,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TitleDetailSeries {
    pub series_id: u64,
    pub series_name: String,
    pub position: i32,
    pub is_omnibus: bool,
    pub end_position: Option<i32>,
}

/// Assemble the rich [`TitleDetail`] DTO from a `TitleModel`.
/// Shared by the `/api/v1` GET and PATCH handlers — PATCH calls it on the
/// post-update row so the response always mirrors the persisted state.
pub async fn build_title_detail(
    pool: &DbPool,
    title: &TitleModel,
) -> Result<TitleDetail, AppError> {
    let contributors_raw = TitleContributorModel::find_by_title(pool, title.id).await?;
    let volumes_raw = VolumeModel::find_by_title(pool, title.id).await?;
    let series_raw = TitleSeriesModel::find_by_title(pool, title.id).await?;
    // Resolve genre name via the catalog's existing helper (returns
    // empty string for an orphan-FK soft-deleted genre — same shape
    // the home dashboard uses).
    let genre_name_str = GenreModel::find_name_by_id(pool, title.genre_id).await?;
    let timestamps = find_timestamps(pool, DatedTable::Titles, title.id).await?;
    let genre_name = if genre_name_str.is_empty() {
        None
    } else {
        Some(genre_name_str)
    };

    let contributors: Vec<TitleDetailContributor> = contributors_raw
        .into_iter()
        .map(|tc| TitleDetailContributor {
            id: tc.contributor_id,
            credit_id: tc.id,
            name: tc.contributor_name,
            role: tc.role_name,
        })
        .collect();
    let volumes: Vec<TitleDetailVolume> = volumes_raw
        .into_iter()
        .map(|v| TitleDetailVolume {
            id: v.id,
            label: v.label,
            location_name: v.location_name,
            location_label: v.location_label,
            location_path: v.location_path,
            condition_name: v.condition_name,
            created_at: v.created_at.map(rfc3339_utc),
            labels: None,
            value: None,
        })
        .collect();
    let series: Vec<TitleDetailSeries> = series_raw
        .into_iter()
        .map(|sa| TitleDetailSeries {
            series_id: sa.series_id,
            series_name: sa.series_name,
            position: sa.position_start,
            is_omnibus: sa.is_omnibus,
            end_position: sa.position_end,
        })
        .collect();

    Ok(TitleDetail {
        id: title.id,
        title: title.title.clone(),
        subtitle: title.subtitle.clone(),
        description: title.description.clone(),
        language: title.language.clone(),
        media_type: title.media_type.clone(),
        isbn: title.isbn.clone(),
        issn: title.issn.clone(),
        upc: title.upc.clone(),
        publisher: title.publisher.clone(),
        publication_date: title
            .publication_date
            .map(|d| d.format("%Y-%m-%d").to_string()),
        cover_image_url: title.cover_image_url.clone(),
        genre_id: title.genre_id,
        genre_name,
        dewey_code: title.dewey_code.clone(),
        page_count: title.page_count,
        track_count: title.track_count,
        total_duration: title.total_duration,
        age_rating: title.age_rating.clone(),
        issue_number: title.issue_number,
        contributors,
        volumes,
        series,
        version: title.version,
        created_at: timestamps.map(|t| rfc3339_utc(t.created_at)),
        updated_at: timestamps.map(|t| rfc3339_utc(t.updated_at)),
    })
}

/// Load a live (not soft-deleted) title and assemble its detail
/// document; `None` when the id is unknown or soft-deleted.
pub async fn find_title_detail(pool: &DbPool, id: u64) -> Result<Option<TitleDetail>, AppError> {
    let Some(title) = TitleModel::find_by_id(pool, id).await? else {
        return Ok(None);
    };
    build_title_detail(pool, &title).await.map(Some)
}

/// Story 11-7 — the document the MCP `get_title` tool returns: the
/// [`TitleDetail`] fields (flattened, same names) plus what an agent
/// needs before proposing anything. Kept apart from `TitleDetail` so the
/// `/api/v1` contract does not change (D-11-7-2).
#[derive(Debug, Serialize)]
pub struct AgentTitleDetail {
    #[serde(flatten)]
    pub detail: TitleDetail,
    /// Whether the title has a cover image (same predicate as the
    /// "no cover" search filter: NULL or empty = no cover).
    pub has_cover: bool,
    /// Fields the librarian edited by hand; a metadata refresh never
    /// overwrites them.
    pub manually_edited_fields: Vec<String>,
    /// Story 13-10 (#579) — read-only, non-authoritative: the tome number
    /// found in a provider title while the title sits in no series.
    /// Always `null` once it is in one (the positions in `series` are the
    /// authoritative numbers).
    pub detected_tome: Option<i32>,
    /// Story 13-9 (#581) — the labels the title carries (each volume
    /// lists its own in `volumes[].labels`).
    pub labels: Vec<LabelRef>,
    /// Story 15-5 (D8) — the currency a value proposal must use (no
    /// conversion).
    pub default_currency: String,
}

/// Whether a stored cover URL denotes an actual cover.
pub fn has_cover(cover_image_url: Option<&str>) -> bool {
    cover_image_url.is_some_and(|u| !u.trim().is_empty())
}

/// [`find_title_detail`] enriched for an agent; `None` when the id is
/// unknown or soft-deleted.
pub async fn find_agent_title_detail(
    pool: &DbPool,
    id: u64,
) -> Result<Option<AgentTitleDetail>, AppError> {
    let Some(title) = TitleModel::find_by_id(pool, id).await? else {
        return Ok(None);
    };
    let mut detail = build_title_detail(pool, &title).await?;
    let volume_ids: Vec<u64> = detail.volumes.iter().map(|v| v.id).collect();
    let mut volume_labels = LabelModel::list_for_volumes(pool, &volume_ids).await?;
    let mut values = VolumeValueModel::for_title(pool, id).await?;
    for v in &mut detail.volumes {
        v.value = values
            .remove(&v.id)
            .map(|(state, comment)| AgentVolumeValue::of(&state, comment));
        v.labels = Some(
            volume_labels
                .remove(&v.id)
                .unwrap_or_default()
                .into_iter()
                .map(LabelRef::from)
                .collect(),
        );
    }
    let labels = LabelModel::list_for(pool, LabelTarget::Title(id))
        .await?
        .into_iter()
        .map(LabelRef::from)
        .collect();
    let default_currency = {
        let mut conn = pool.acquire().await?;
        crate::services::volume_value_proposals::parse_default_currency(
            ProposalModel::setting_value(&mut conn, "default_currency")
                .await?
                .as_deref(),
        )
    };
    Ok(Some(AgentTitleDetail {
        labels,
        default_currency,
        has_cover: has_cover(title.cover_image_url.as_deref()),
        manually_edited_fields: title.parsed_manually_edited_fields(),
        detected_tome: if detail.series.is_empty() {
            crate::models::title_tome::TitleTomeModel::detected_tome(pool, id).await?
        } else {
            None
        },
        detail,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_cover_requires_a_non_empty_url() {
        assert!(!has_cover(None));
        assert!(!has_cover(Some("")));
        assert!(!has_cover(Some("  ")));
        assert!(has_cover(Some("/covers/12.jpg")));
    }
}
