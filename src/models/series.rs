use std::fmt;
use std::str::FromStr;

use sqlx::Row;

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::{DEFAULT_PAGE_SIZE, PaginatedList};

/// Series type: open (ongoing) or closed (fixed total).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesType {
    Open,
    Closed,
}

impl fmt::Display for SeriesType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SeriesType::Open => write!(f, "open"),
            SeriesType::Closed => write!(f, "closed"),
        }
    }
}

impl FromStr for SeriesType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "open" => Ok(SeriesType::Open),
            "closed" => Ok(SeriesType::Closed),
            _ => Err(format!("Unknown series type: {s}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SeriesModel {
    pub id: u64,
    pub name: String,
    pub description: Option<String>,
    pub series_type: SeriesType,
    pub total_volume_count: Option<i32>,
    pub version: i32,
}

impl fmt::Display for SeriesModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)
    }
}

/// The columns `row_to_series` reads, as the head of a `SELECT` (story
/// 18-4 review, DRY): every full-row read of `series` starts with it, so
/// a column added to the mapping is added to every query at once.
macro_rules! series_select {
    () => {
        "SELECT id, name, description, series_type, total_volume_count, version FROM series "
    };
}

fn row_to_series(row: sqlx::mysql::MySqlRow) -> Result<SeriesModel, sqlx::Error> {
    let type_str: String = row.try_get("series_type")?;
    let series_type = type_str.parse::<SeriesType>().unwrap_or_else(|_| {
        tracing::warn!(series_type = %type_str, "Invalid series_type in database, defaulting to Open");
        SeriesType::Open
    });

    Ok(SeriesModel {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        series_type,
        total_volume_count: row.try_get("total_volume_count")?,
        version: row.try_get("version")?,
    })
}

/// The positions a series holds, per series: distinct `position_number`
/// values above 0 of live assignments of live titles (story 9-6 rule,
/// code-review patches P2 + P4) — and, for a closed series with a
/// total, at most that total (story 11-8 review: a position above the
/// total, left behind when the total shrinks or an open series is
/// closed, fills no slot and must not hide a gap). A `LEFT JOIN`
/// aliased `filled` with column `owned_count`, shared by
/// [`SeriesModel::count_with_gaps`], [`SeriesModel::list_with_gaps`]
/// and [`SeriesModel::list_summaries`] so the dashboard and the MCP
/// tools count gaps the same way; `services::series::series_gaps`
/// applies the same rule in Rust.
macro_rules! filled_positions_join {
    () => {
        "LEFT JOIN ( \
           SELECT ts.series_id, COUNT(DISTINCT ts.position_number) AS owned_count \
           FROM title_series ts \
           INNER JOIN titles t ON ts.title_id = t.id AND t.deleted_at IS NULL \
           INNER JOIN series sx ON sx.id = ts.series_id \
           WHERE ts.deleted_at IS NULL \
             AND ts.position_number > 0 \
             AND (sx.series_type <> 'closed' \
                  OR sx.total_volume_count IS NULL \
                  OR sx.total_volume_count <= 0 \
                  OR ts.position_number <= sx.total_volume_count) \
           GROUP BY ts.series_id \
         ) filled ON filled.series_id = s.id"
    };
}

/// The "series has gaps" predicate on `series s` joined with
/// [`filled_positions_join!`]: a closed series with a total above the
/// positions it holds. Shared by the dashboard queries and
/// `list_summaries(gaps_only)`.
macro_rules! has_gaps_predicate {
    () => {
        "s.series_type = 'closed' \
         AND s.total_volume_count IS NOT NULL \
         AND s.total_volume_count > 0 \
         AND s.total_volume_count > COALESCE(filled.owned_count, 0)"
    };
}

impl SeriesModel {
    pub async fn active_find_by_id(
        pool: &DbPool,
        id: u64,
    ) -> Result<Option<SeriesModel>, AppError> {
        let mut conn = pool.acquire().await?;
        Self::active_find_by_id_in(&mut conn, id).await
    }

    /// Story 20-3 — [`Self::active_find_by_id`] on a connection (the
    /// series edit re-reads its row inside its transaction).
    pub async fn active_find_by_id_in(
        conn: &mut sqlx::MySqlConnection,
        id: u64,
    ) -> Result<Option<SeriesModel>, AppError> {
        let row = sqlx::query(
            concat!(series_select!(), "WHERE id = ? AND deleted_at IS NULL"),
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;

        match row {
            Some(r) => Ok(Some(row_to_series(r)?)),
            None => Ok(None),
        }
    }

    pub async fn active_list(
        pool: &DbPool,
        page: u32,
    ) -> Result<PaginatedList<SeriesModel>, AppError> {
        let offset = (page.saturating_sub(1)) * DEFAULT_PAGE_SIZE;

        let count_row: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM series WHERE deleted_at IS NULL")
                .fetch_one(pool)
                .await?;

        let rows = sqlx::query(
            concat!(
                series_select!(),
                "WHERE deleted_at IS NULL ORDER BY name ASC LIMIT ? OFFSET ?"
            ),
        )
        .bind(DEFAULT_PAGE_SIZE)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        let items: Vec<SeriesModel> = rows
            .into_iter()
            .map(row_to_series)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(PaginatedList::new(
            items,
            page,
            count_row.0 as u64,
            None,
            None,
            None,
        ))
    }

    /// Every live series, ordered by name then id, unpaginated (#599,
    /// story 18-4): the `/api/v1/series` reference list, like the genres
    /// and locations endpoints. `active_list` stays the paginated read
    /// behind the `/series` page.
    pub async fn list_active_all(pool: &DbPool) -> Result<Vec<SeriesModel>, AppError> {
        let rows = sqlx::query(
            concat!(
                series_select!(),
                "WHERE deleted_at IS NULL ORDER BY name ASC, id ASC"
            ),
        )
        .fetch_all(pool)
        .await?;
        let items = rows
            .into_iter()
            .map(row_to_series)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(items)
    }

    /// Whether the library holds at least one live series (story 22-6:
    /// the title page's assign form shows only then).
    pub async fn any_live(pool: &DbPool) -> Result<bool, AppError> {
        let (any,): (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM series WHERE deleted_at IS NULL)",
        )
        .fetch_one(pool)
        .await?;
        Ok(any)
    }

    /// Live series whose name contains `query`, as `(id, name)` (story
    /// 22-6, #789): names starting with it first, then the others, each
    /// group by name then id; at most `limit`. Case and accents are
    /// ignored by the `utf8mb4_unicode_ci` collation of `series.name`;
    /// LIKE metacharacters in `query` match themselves. Feeds the title
    /// page's series combobox (`GET /series/search`).
    pub async fn search_by_name(
        pool: &DbPool,
        query: &str,
        limit: u32,
    ) -> Result<Vec<(u64, String)>, AppError> {
        let rows: Vec<(u64, String)> = sqlx::query_as(
            "SELECT id, name FROM series \
             WHERE name LIKE ? AND deleted_at IS NULL \
             ORDER BY (name LIKE ?) DESC, name ASC, id ASC LIMIT ?",
        )
        .bind(crate::utils::like_contains_pattern(query))
        .bind(crate::utils::like_prefix_pattern(query))
        .bind(limit)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn active_find_by_name(
        pool: &DbPool,
        name: &str,
    ) -> Result<Option<SeriesModel>, AppError> {
        let row = sqlx::query(
            concat!(series_select!(), "WHERE name = ? AND deleted_at IS NULL"),
        )
        .bind(name)
        .fetch_optional(pool)
        .await?;

        match row {
            Some(r) => Ok(Some(row_to_series(r)?)),
            None => Ok(None),
        }
    }

    pub async fn create(
        pool: &DbPool,
        name: &str,
        description: Option<&str>,
        series_type: SeriesType,
        total_volume_count: Option<i32>,
    ) -> Result<SeriesModel, AppError> {
        let mut conn = pool.acquire().await?;
        let id =
            Self::create_in(&mut conn, name, description, series_type, total_volume_count).await?;
        drop(conn);
        SeriesModel::active_find_by_id(pool, id)
            .await?
            .ok_or_else(|| AppError::Internal("Failed to retrieve created series".to_string()))
    }

    /// Insert a series on a caller-held connection (story 11-17: proposal
    /// acceptance runs it inside its transaction); returns the new id.
    /// No validation here — callers validate first.
    pub async fn create_in(
        conn: &mut sqlx::MySqlConnection,
        name: &str,
        description: Option<&str>,
        series_type: SeriesType,
        total_volume_count: Option<i32>,
    ) -> Result<u64, AppError> {
        tracing::info!(name = %name, series_type = %series_type, "Creating series");
        let result = sqlx::query(
            "INSERT INTO series (name, description, series_type, total_volume_count) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(name)
        .bind(description)
        .bind(series_type.to_string())
        .bind(total_volume_count)
        .execute(&mut *conn)
        .await?;
        Ok(result.last_insert_id())
    }

    /// Story 20-3 — the hand edit of a series, version-guarded, inside
    /// the caller's transaction (which holds the series row lock). Bumps
    /// `version`; a stale `version` is a `VersionMismatch`.
    pub async fn update_with_locking_in(
        conn: &mut sqlx::MySqlConnection,
        id: u64,
        version: i32,
        name: &str,
        description: Option<&str>,
        series_type: SeriesType,
        total_volume_count: Option<i32>,
    ) -> Result<(), AppError> {
        let result = sqlx::query(
            "UPDATE series SET name = ?, description = ?, series_type = ?, \
             total_volume_count = ?, version = version + 1, updated_at = NOW() \
             WHERE id = ? AND version = ? AND deleted_at IS NULL",
        )
        .bind(name)
        .bind(description)
        .bind(series_type.to_string())
        .bind(total_volume_count)
        .bind(id)
        .bind(version)
        .execute(&mut *conn)
        .await?;

        crate::services::locking::check_update_result(result.rows_affected(), "series")
    }

    /// Story 15-4 — set a live series' name, type and total inside the
    /// caller's transaction (an accepted `series_update`; the caller holds
    /// the series row lock). Bumps `version`; the description is kept.
    pub async fn apply_update_in(
        conn: &mut sqlx::MySqlConnection,
        id: u64,
        name: &str,
        series_type: SeriesType,
        total_volume_count: Option<i32>,
    ) -> Result<(), AppError> {
        let result = sqlx::query(
            "UPDATE series SET name = ?, series_type = ?, total_volume_count = ?, \
             version = version + 1, updated_at = NOW() \
             WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(name)
        .bind(series_type.to_string())
        .bind(total_volume_count)
        .bind(id)
        .execute(&mut *conn)
        .await?;
        crate::services::locking::check_update_result(result.rows_affected(), "series")
    }

    pub async fn soft_delete(pool: &DbPool, id: u64) -> Result<(), AppError> {
        let result =
            sqlx::query("UPDATE series SET deleted_at = NOW() WHERE id = ? AND deleted_at IS NULL")
                .bind(id)
                .execute(pool)
                .await?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound(
                rust_i18n::t!("error.not_found").to_string(),
            ));
        }
        Ok(())
    }

    /// Count active title assignments for this series.
    pub async fn active_count_titles(pool: &DbPool, series_id: u64) -> Result<u64, AppError> {
        let mut conn = pool.acquire().await?;
        Self::active_count_titles_in(&mut conn, series_id).await
    }

    /// Story 20-3 — [`Self::active_count_titles`] on a connection (a plain
    /// read inside the series edit's transaction).
    pub async fn active_count_titles_in(
        conn: &mut sqlx::MySqlConnection,
        series_id: u64,
    ) -> Result<u64, AppError> {
        let row: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM title_series ts \
             JOIN titles t ON ts.title_id = t.id \
             WHERE ts.series_id = ? AND ts.deleted_at IS NULL AND t.deleted_at IS NULL",
        )
        .bind(series_id)
        .fetch_one(&mut *conn)
        .await?;

        Ok(row.0 as u64)
    }

    /// Story 9-6 — count active closed series whose distinct filled
    /// positions count is strictly less than `total_volume_count`. Open
    /// series and closed-with-NULL/zero-total are excluded.
    ///
    /// Single round-trip over the shared `filled_positions_join!`
    /// derived table; `COUNT(DISTINCT position_number)` de-dupes the same-position-different-titles
    /// edge case AND collapses BD omnibus rows (multiple title_series
    /// rows for the same title_id at distinct positions still count as
    /// distinct slots).
    ///
    /// Code-review patches (2026-05-03):
    /// - **P2:** `INNER JOIN titles t ON ts.title_id = t.id AND
    ///   t.deleted_at IS NULL` so a position whose title is soft-deleted
    ///   no longer counts as filled — locks symmetry with
    ///   `active_count_titles`.
    /// - **P4:** `AND ts.position_number > 0` excludes data-error rows
    ///   at position 0 / negative from silently filling slot 0 (the
    ///   slot-numbering convention is positions 1..total).
    /// - **Story 11-8 review:** a position above the total of a closed
    ///   series fills no slot either.
    pub async fn count_with_gaps(pool: &DbPool) -> Result<i64, AppError> {
        let row: (i64,) = sqlx::query_as(concat!(
            "SELECT COUNT(*) FROM series s ",
            filled_positions_join!(),
            " WHERE s.deleted_at IS NULL AND ",
            has_gaps_predicate!(),
        ))
        .fetch_one(pool)
        .await?;

        Ok(row.0)
    }

    /// Story 9-6 — list active closed series with at least one gap,
    /// ordered by gap_count DESC then name ASC. LIMIT bound by caller.
    /// Same exclusion rules as `count_with_gaps` (including the P2 +
    /// P4 code-review patches). Uses a LEFT JOIN against a derived
    /// table that aggregates `COUNT(DISTINCT position_number)` once per
    /// series — single round-trip, no N+1.
    pub async fn list_with_gaps(
        pool: &DbPool,
        limit: u32,
    ) -> Result<Vec<SeriesWithGap>, AppError> {
        let rows: Vec<SeriesWithGap> = sqlx::query_as(concat!(
            "SELECT \
               s.id, s.name, s.total_volume_count, \
               COALESCE(filled.owned_count, 0) AS owned_count \
             FROM series s ",
            filled_positions_join!(),
            " WHERE s.deleted_at IS NULL AND ",
            has_gaps_predicate!(),
            " ORDER BY (s.total_volume_count - COALESCE(filled.owned_count, 0)) DESC, s.name ASC \
             LIMIT ?",
        ))
        .bind(limit)
        .fetch_all(pool)
        .await?;

        Ok(rows)
    }

    /// Story 11-8 — one page of live series whose name contains `query`
    /// (all when empty), sorted by name then id, each with its held
    /// positions. `gaps_only` keeps the closed series with a total above
    /// the held positions — the [`Self::list_with_gaps`] predicate.
    pub async fn list_summaries(
        pool: &DbPool,
        query: &str,
        gaps_only: bool,
        page: u32,
    ) -> Result<PaginatedList<SeriesSummaryRow>, AppError> {
        // The two variants differ by a fixed predicate (never user text).
        const ALL: &str = "";
        const GAPS: &str = concat!(" AND ", has_gaps_predicate!());
        let gaps = if gaps_only { GAPS } else { ALL };
        let pattern = crate::utils::like_contains_pattern(query.trim());
        let offset = page.saturating_sub(1).saturating_mul(DEFAULT_PAGE_SIZE);

        let count_sql = format!(
            concat!(
                "SELECT COUNT(*) FROM series s ",
                filled_positions_join!(),
                " WHERE s.deleted_at IS NULL AND s.name LIKE ?{}"
            ),
            gaps
        );
        let (total,): (i64,) = sqlx::query_as(&count_sql)
            .bind(&pattern)
            .fetch_one(pool)
            .await?;

        let page_sql = format!(
            concat!(
                "SELECT s.id, s.name, s.series_type, s.total_volume_count, \
                   CAST(COALESCE(filled.owned_count, 0) AS SIGNED) AS owned_count \
                 FROM series s ",
                filled_positions_join!(),
                " WHERE s.deleted_at IS NULL AND s.name LIKE ?{} \
                 ORDER BY s.name ASC, s.id ASC LIMIT ? OFFSET ?"
            ),
            gaps
        );
        let rows = sqlx::query(&page_sql)
            .bind(&pattern)
            .bind(DEFAULT_PAGE_SIZE)
            .bind(offset)
            .fetch_all(pool)
            .await?;

        let items = rows
            .into_iter()
            .map(|r| {
                let type_str: String = r.try_get("series_type")?;
                let owned: i64 = r.try_get("owned_count")?;
                Ok(SeriesSummaryRow {
                    id: r.try_get("id")?,
                    name: r.try_get("name")?,
                    series_type: type_str.parse().unwrap_or_else(|_| {
                        tracing::warn!(series_type = %type_str, "Invalid series_type in database, defaulting to Open");
                        SeriesType::Open
                    }),
                    total_volume_count: r.try_get("total_volume_count")?,
                    owned_count: u64::try_from(owned).unwrap_or(0),
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;

        Ok(PaginatedList::new(
            items,
            page,
            u64::try_from(total).unwrap_or(0),
            None,
            None,
            None,
        ))
    }
}

/// Story 11-8 — one series as the MCP `list_series` tool lists it:
/// identity, type, total and the positions it holds (same rule as
/// [`SeriesModel::list_with_gaps`]).
#[derive(Debug, Clone)]
pub struct SeriesSummaryRow {
    pub id: u64,
    pub name: String,
    pub series_type: SeriesType,
    pub total_volume_count: Option<i32>,
    pub owned_count: u64,
}

/// Story 9-6 — narrow projection for the home-page "Series with gaps"
/// indicator list (`#gaps-list`). Embeds only the columns the dashboard
/// row template needs (`id`, `name`, `total_volume_count`, `owned_count`)
/// — strictly less than `SeriesListRow` (which embeds the full
/// `SeriesModel` for the series-list table page) or the full
/// `SeriesModel` itself. `gap_count()` is computed in Rust from the
/// projected fields; the SQL query's WHERE clause guarantees it is
/// always > 0 in practice, but the saturating math keeps the helper
/// robust for callers that don't pre-filter.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SeriesWithGap {
    pub id: u64,
    pub name: String,
    pub total_volume_count: i32,
    pub owned_count: i64,
}

impl SeriesWithGap {
    pub fn gap_count(&self) -> u64 {
        (self.total_volume_count as i64 - self.owned_count).max(0) as u64
    }
}

// ─── Title-Series Assignment ────────────────────────────

/// A title assigned to a series with position info.
#[derive(Debug, Clone)]
pub struct TitleSeriesRow {
    pub id: u64,
    pub title_id: u64,
    pub series_id: u64,
    pub position_number: i32,
    pub is_omnibus: bool,
    pub title_name: String,
    pub media_type: String,
    /// Fix #235: surfaced so the series-detail page can sort positions
    /// by Dewey, alongside the existing default sort by position number.
    pub dewey_code: Option<String>,
    /// CR #336: card layout on series detail. None ⇒ media-type fallback icon.
    pub cover_image_url: Option<String>,
    /// CR #336: card layout on series detail. Resolved via the same
    /// LIMIT 1 ordered subquery the title-list queries use, so the
    /// "primary contributor" choice stays consistent across surfaces.
    pub primary_contributor: Option<String>,
}

/// A series assignment as seen from a title (for title detail page).
/// For omnibus: position_start..position_end range; for single: position_start only.
#[derive(Debug, Clone)]
pub struct TitleSeriesAssignment {
    pub id: u64,
    pub series_id: u64,
    pub series_name: String,
    pub position_start: i32,
    pub position_end: Option<i32>,
    pub is_omnibus: bool,
    /// Story 13-10 — the row's `version` (the position edit's optimistic
    /// lock); for an omnibus range, the first row's.
    pub version: i32,
}

impl TitleSeriesAssignment {
    /// Story 13-10 (#579) — "Tome N" / "Tomes N–M", localized.
    pub fn tome_label(&self, loc: &str) -> String {
        crate::services::tome::tome_label(self.position_start, self.position_end, loc)
    }
}

/// Story 11-17 — a position of a series held by a live title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldPosition {
    pub title_id: u64,
    pub position: i32,
    pub title: String,
}

pub struct TitleSeriesModel;

impl TitleSeriesModel {
    /// Assign a title to a series at a position. Handles soft-deleted row restoration.
    pub async fn assign(
        pool: &DbPool,
        title_id: u64,
        series_id: u64,
        position_number: i32,
    ) -> Result<u64, AppError> {
        // One transaction (review round 2 L3): the insert and the clear of
        // the detected-tome hint commit together, so a committed assign
        // never reports an error. Retried once on a deadlock (review round
        // 4 L5: the guarded hint write of a concurrent metadata fetch).
        let mut attempt = 1;
        loop {
            let mut tx = pool.begin().await?;
            match Self::assign_in(&mut tx, title_id, series_id, position_number).await {
                Ok(id) => {
                    tx.commit().await?;
                    return Ok(id);
                }
                Err(AppError::Database(e))
                    if attempt == 1 && crate::services::acceptance::is_deadlock(&e) =>
                {
                    drop(tx);
                    attempt += 1;
                    tracing::info!(title_id, series_id, "Series assignment deadlocked; retrying once");
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// [`Self::assign`] on a caller-held connection, so it can run inside
    /// a transaction (story 11-10 auto-settle).
    pub async fn assign_in(
        conn: &mut sqlx::MySqlConnection,
        title_id: u64,
        series_id: u64,
        position_number: i32,
    ) -> Result<u64, AppError> {
        // Check for soft-deleted row with same key — restore it if found
        let existing = sqlx::query(
            "SELECT id FROM title_series \
             WHERE title_id = ? AND series_id = ? AND position_number = ? AND deleted_at IS NOT NULL",
        )
        .bind(title_id)
        .bind(series_id)
        .bind(position_number)
        .fetch_optional(&mut *conn)
        .await?;

        if let Some(row) = existing {
            let id: u64 = row.try_get("id")?;
            sqlx::query(
                "UPDATE title_series SET deleted_at = NULL, is_omnibus = FALSE, version = version + 1 \
                 WHERE id = ?",
            )
            .bind(id)
            .execute(&mut *conn)
            .await?;
            // Story 13-10 — the detected tome hint has served its purpose.
            crate::models::title_tome::TitleTomeModel::clear_detected_tome_in(conn, title_id)
                .await?;
            return Ok(id);
        }

        // Insert new assignment
        let result = sqlx::query(
            "INSERT INTO title_series (title_id, series_id, position_number) VALUES (?, ?, ?)",
        )
        .bind(title_id)
        .bind(series_id)
        .bind(position_number)
        .execute(&mut *conn)
        .await;

        match result {
            Ok(r) => {
                crate::models::title_tome::TitleTomeModel::clear_detected_tome_in(conn, title_id)
                    .await?;
                Ok(r.last_insert_id())
            }
            Err(sqlx::Error::Database(e)) if e.message().contains("Duplicate entry") => {
                Err(AppError::BadRequest(
                    rust_i18n::t!("series.position_taken", position = position_number).to_string(),
                ))
            }
            Err(e) => Err(AppError::Database(e)),
        }
    }

    /// Soft-delete a title-series assignment. Verifies title_id ownership.
    pub async fn unassign(pool: &DbPool, id: u64, title_id: u64) -> Result<(), AppError> {
        let result = sqlx::query(
            "UPDATE title_series SET deleted_at = NOW() \
             WHERE id = ? AND title_id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .bind(title_id)
        .execute(pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound(
                rust_i18n::t!("error.not_found").to_string(),
            ));
        }
        Ok(())
    }

    /// All active title assignments for a series, with title info, ordered by position.
    pub async fn find_by_series(
        pool: &DbPool,
        series_id: u64,
    ) -> Result<Vec<TitleSeriesRow>, AppError> {
        let rows = sqlx::query(
            "SELECT ts.id, ts.title_id, ts.series_id, ts.position_number, ts.is_omnibus, \
             t.title AS title_name, t.media_type, t.dewey_code, t.cover_image_url, \
             (SELECT c.name FROM title_contributors tc \
              JOIN contributors c ON tc.contributor_id = c.id \
              JOIN contributor_roles cr ON tc.role_id = cr.id \
              WHERE tc.title_id = t.id AND tc.deleted_at IS NULL \
                AND c.deleted_at IS NULL AND cr.deleted_at IS NULL \
              ORDER BY CASE WHEN cr.name = 'Auteur' THEN 0 ELSE 1 END, tc.id ASC \
              LIMIT 1) AS primary_contributor \
             FROM title_series ts \
             JOIN titles t ON ts.title_id = t.id \
             WHERE ts.series_id = ? AND ts.deleted_at IS NULL AND t.deleted_at IS NULL \
             ORDER BY ts.position_number ASC",
        )
        .bind(series_id)
        .fetch_all(pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                Ok(TitleSeriesRow {
                    id: r.try_get("id")?,
                    title_id: r.try_get("title_id")?,
                    series_id: r.try_get("series_id")?,
                    position_number: r.try_get("position_number")?,
                    is_omnibus: r.try_get("is_omnibus")?,
                    title_name: r.try_get("title_name")?,
                    media_type: r.try_get("media_type")?,
                    dewey_code: r.try_get("dewey_code")?,
                    cover_image_url: r.try_get("cover_image_url").unwrap_or(None),
                    primary_contributor: r.try_get("primary_contributor").unwrap_or(None),
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(AppError::Database)
    }

    /// All active series assignments for a title, with omnibus rows grouped into ranges.
    pub async fn find_by_title(
        pool: &DbPool,
        title_id: u64,
    ) -> Result<Vec<TitleSeriesAssignment>, AppError> {
        let rows = sqlx::query(
            "SELECT ts.id, ts.series_id, s.name AS series_name, ts.position_number, ts.is_omnibus, \
             ts.version \
             FROM title_series ts \
             JOIN series s ON ts.series_id = s.id \
             WHERE ts.title_id = ? AND ts.deleted_at IS NULL AND s.deleted_at IS NULL \
             ORDER BY s.name ASC, ts.position_number ASC",
        )
        .bind(title_id)
        .fetch_all(pool)
        .await?;

        // Group omnibus rows into ranges
        let mut result: Vec<TitleSeriesAssignment> = Vec::new();
        for row in &rows {
            let id: u64 = row.try_get("id").map_err(AppError::Database)?;
            let series_id: u64 = row.try_get("series_id").map_err(AppError::Database)?;
            let series_name: String = row.try_get("series_name").map_err(AppError::Database)?;
            let pos: i32 = row.try_get("position_number").map_err(AppError::Database)?;
            let is_omnibus: bool = row.try_get("is_omnibus").map_err(AppError::Database)?;
            let version: i32 = row.try_get("version").map_err(AppError::Database)?;

            if is_omnibus {
                // Try to extend the last entry if it's the same omnibus group
                if let Some(last) = result.last_mut()
                    && last.is_omnibus
                    && last.series_id == series_id
                    && last.position_end.unwrap_or(last.position_start) + 1 == pos
                {
                    last.position_end = Some(pos);
                    continue;
                }
                // Start a new omnibus group
                result.push(TitleSeriesAssignment {
                    id,
                    series_id,
                    series_name,
                    position_start: pos,
                    position_end: Some(pos),
                    is_omnibus: true,
                    version,
                });
            } else {
                result.push(TitleSeriesAssignment {
                    id,
                    series_id,
                    series_name,
                    position_start: pos,
                    position_end: None,
                    is_omnibus: false,
                    version,
                });
            }
        }
        Ok(result)
    }

    /// Assign omnibus: create N rows for positions start..=end with is_omnibus=TRUE.
    /// Uses a transaction to ensure all-or-nothing insertion.
    pub async fn assign_omnibus(
        pool: &DbPool,
        title_id: u64,
        series_id: u64,
        start: i32,
        end: i32,
    ) -> Result<(), AppError> {
        let mut tx = pool.begin().await.map_err(AppError::Database)?;
        Self::assign_omnibus_in(&mut tx, title_id, series_id, start, end).await?;
        tx.commit().await.map_err(AppError::Database)?;
        Ok(())
    }

    /// [`Self::assign_omnibus`] on a caller-held transaction (story
    /// 11-17); the caller commits or rolls back.
    pub async fn assign_omnibus_in(
        conn: &mut sqlx::MySqlConnection,
        title_id: u64,
        series_id: u64,
        start: i32,
        end: i32,
    ) -> Result<(), AppError> {
        let tx = conn;
        for pos in start..=end {
            // Check for soft-deleted row first
            let existing = sqlx::query(
                "SELECT id FROM title_series \
                 WHERE title_id = ? AND series_id = ? AND position_number = ? AND deleted_at IS NOT NULL",
            )
            .bind(title_id)
            .bind(series_id)
            .bind(pos)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(row) = existing {
                let id: u64 = row.try_get("id")?;
                sqlx::query(
                    "UPDATE title_series SET deleted_at = NULL, is_omnibus = TRUE, version = version + 1 WHERE id = ?",
                )
                .bind(id)
                .execute(&mut *tx)
                .await?;
            } else {
                let result = sqlx::query(
                    "INSERT INTO title_series (title_id, series_id, position_number, is_omnibus) VALUES (?, ?, ?, TRUE)",
                )
                .bind(title_id)
                .bind(series_id)
                .bind(pos)
                .execute(&mut *tx)
                .await;

                match result {
                    Ok(_) => {}
                    Err(sqlx::Error::Database(e)) if e.message().contains("Duplicate entry") => {
                        // Transaction is automatically rolled back on drop
                        return Err(AppError::BadRequest(
                            rust_i18n::t!("series.position_taken", position = pos).to_string(),
                        ));
                    }
                    Err(e) => return Err(AppError::Database(e)),
                }
            }
        }
        crate::models::title_tome::TitleTomeModel::clear_detected_tome_in(tx, title_id).await?;
        Ok(())
    }

    /// Story 11-17 — the live titles holding positions of a series (one
    /// row per position of an omnibus), by position then title id. A
    /// locking read (`LOCK IN SHARE MODE`): it sees the latest committed
    /// assignments and keeps new ones out of the series until the
    /// caller's transaction ends (a hand assignment takes no series lock).
    pub async fn held_positions_in(
        conn: &mut sqlx::MySqlConnection,
        series_id: u64,
    ) -> Result<Vec<HeldPosition>, AppError> {
        let rows = sqlx::query(
            "SELECT ts.title_id, ts.position_number, CAST(t.title AS CHAR) AS title \
             FROM title_series ts \
             JOIN titles t ON t.id = ts.title_id AND t.deleted_at IS NULL \
             WHERE ts.series_id = ? AND ts.deleted_at IS NULL \
             ORDER BY ts.position_number ASC, ts.title_id ASC LOCK IN SHARE MODE",
        )
        .bind(series_id)
        .fetch_all(&mut *conn)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(HeldPosition {
                    title_id: r.try_get("title_id")?,
                    position: r.try_get("position_number")?,
                    title: r.try_get("title")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(AppError::Database)
    }

    /// Soft-delete ALL assignments for a title in a specific series (for omnibus removal).
    pub async fn unassign_all_for_title_in_series(
        pool: &DbPool,
        title_id: u64,
        series_id: u64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE title_series SET deleted_at = NOW() \
             WHERE title_id = ? AND series_id = ? AND deleted_at IS NULL",
        )
        .bind(title_id)
        .bind(series_id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_series_type_display() {
        assert_eq!(SeriesType::Open.to_string(), "open");
        assert_eq!(SeriesType::Closed.to_string(), "closed");
    }

    #[test]
    fn test_series_type_from_str_roundtrip() {
        for st in [SeriesType::Open, SeriesType::Closed] {
            let s = st.to_string();
            let parsed: SeriesType = s.parse().unwrap();
            assert_eq!(parsed, st);
        }
    }

    #[test]
    fn test_series_type_from_str_case_insensitive() {
        assert_eq!("OPEN".parse::<SeriesType>().unwrap(), SeriesType::Open);
        assert_eq!("Closed".parse::<SeriesType>().unwrap(), SeriesType::Closed);
    }

    #[test]
    fn test_series_type_from_str_unknown() {
        assert!("unknown".parse::<SeriesType>().is_err());
    }

    #[test]
    fn test_series_display() {
        let s = SeriesModel {
            id: 1,
            name: "Les Aventures de Tintin".to_string(),
            description: None,
            series_type: SeriesType::Closed,
            total_volume_count: Some(24),
            version: 1,
        };
        assert_eq!(s.to_string(), "Les Aventures de Tintin");
    }

    #[test]
    fn test_series_gap_count() {
        let s = SeriesModel {
            id: 1,
            name: "Test".to_string(),
            description: None,
            series_type: SeriesType::Closed,
            total_volume_count: Some(10),
            version: 1,
        };
        let owned = 3u64;
        let gap = s.total_volume_count.unwrap_or(0) as u64 - owned;
        assert_eq!(gap, 7);
    }
}
