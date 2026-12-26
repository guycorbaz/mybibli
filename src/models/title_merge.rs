//! Story 23-6 (#591) — SQL of the title merge. Every write is by primary
//! key, or on the unique key of one title's row (Rule #22). The lists are
//! plain reads: the service takes them once both titles are locked, and an
//! insert naming a locked title waits for its foreign key.

use sqlx::MySqlConnection;

use crate::db::DbPool;
use crate::error::AppError;

/// One place of a title in a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct PlaceRow {
    pub series_id: u64,
    pub position_number: i32,
    pub is_omnibus: bool,
}

/// A live expected tome settled by a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct SettledTomeRow {
    pub id: u64,
    pub series_id: u64,
    pub position: i32,
}

/// A live credit on a title, as its page lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct TitleCreditRow {
    pub id: u64,
    pub contributor_id: u64,
    pub role_id: u64,
}

pub struct TitleMergeModel;

impl TitleMergeModel {
    /// The series a title has a place in, read before the merge's locks.
    pub async fn series_ids(pool: &DbPool, title_id: u64) -> Result<Vec<u64>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT DISTINCT series_id FROM title_series \
             WHERE title_id = ? AND deleted_at IS NULL ORDER BY series_id",
        )
        .bind(title_id)
        .fetch_all(pool)
        .await?)
    }

    pub async fn places_in(conn: &mut MySqlConnection, title_id: u64) -> Result<Vec<PlaceRow>, AppError> {
        Ok(sqlx::query_as(
            "SELECT series_id, position_number, is_omnibus FROM title_series \
             WHERE title_id = ? AND deleted_at IS NULL ORDER BY series_id, position_number",
        )
        .bind(title_id)
        .fetch_all(&mut *conn)
        .await?)
    }

    pub async fn settled_tomes_in(
        conn: &mut MySqlConnection,
        title_id: u64,
    ) -> Result<Vec<SettledTomeRow>, AppError> {
        Ok(sqlx::query_as(
            "SELECT id, series_id, position FROM series_expected_tomes \
             WHERE settled_title_id = ? AND deleted_at IS NULL ORDER BY id",
        )
        .bind(title_id)
        .fetch_all(&mut *conn)
        .await?)
    }

    /// Every volume of a title, with whether it is live. Those in the Trash
    /// follow too (deliberate exception to `deleted_at IS NULL`): restored
    /// later, a volume must not come back on a title in the Trash.
    pub async fn volumes_in(conn: &mut MySqlConnection, title_id: u64) -> Result<Vec<(u64, bool)>, AppError> {
        let rows: Vec<(u64, i64)> = sqlx::query_as(
            "SELECT id, CAST(deleted_at IS NULL AS SIGNED) FROM volumes WHERE title_id = ? ORDER BY id",
        )
        .bind(title_id)
        .fetch_all(&mut *conn)
        .await?;
        Ok(rows.into_iter().map(|(id, live)| (id, live != 0)).collect())
    }

    /// Give a volume to `to`, unless it left `from` meanwhile.
    pub async fn move_volume_in(conn: &mut MySqlConnection, id: u64, from: u64, to: u64) -> Result<bool, AppError> {
        let done = sqlx::query(
            "UPDATE volumes SET title_id = ?, version = version + 1, updated_at = NOW() \
             WHERE id = ? AND title_id = ?",
        )
        .bind(to)
        .bind(id)
        .bind(from)
        .execute(&mut *conn)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn label_ids_in(conn: &mut MySqlConnection, title_id: u64) -> Result<Vec<u64>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT tl.label_id FROM title_labels tl \
             JOIN labels l ON l.id = tl.label_id AND l.deleted_at IS NULL \
             WHERE tl.title_id = ? AND tl.deleted_at IS NULL ORDER BY tl.label_id",
        )
        .bind(title_id)
        .fetch_all(&mut *conn)
        .await?)
    }

    pub async fn credits_in(conn: &mut MySqlConnection, title_id: u64) -> Result<Vec<TitleCreditRow>, AppError> {
        Ok(sqlx::query_as(
            "SELECT tc.id, tc.contributor_id, tc.role_id FROM title_contributors tc \
             JOIN contributors c ON c.id = tc.contributor_id AND c.deleted_at IS NULL \
             JOIN contributor_roles r ON r.id = tc.role_id AND r.deleted_at IS NULL \
             WHERE tc.title_id = ? AND tc.deleted_at IS NULL ORDER BY tc.id",
        )
        .bind(title_id)
        .fetch_all(&mut *conn)
        .await?)
    }

    /// Every credit row of two titles, removed ones included, read before the
    /// merge's locks; each is then locked by primary key.
    pub async fn credit_ids(pool: &DbPool, a: u64, b: u64) -> Result<Vec<u64>, AppError> {
        Ok(sqlx::query_scalar("SELECT id FROM title_contributors WHERE title_id IN (?, ?) ORDER BY id")
            .bind(a)
            .bind(b)
            .fetch_all(pool)
            .await?)
    }

    /// Credit a contributor on a title, bringing back a removed credit.
    pub async fn add_credit_in(
        conn: &mut MySqlConnection,
        title_id: u64,
        contributor_id: u64,
        role_id: u64,
    ) -> Result<(), AppError> {
        // `version` first: the assignments run left to right.
        sqlx::query(
            "INSERT INTO title_contributors (title_id, contributor_id, role_id) VALUES (?, ?, ?) \
             ON DUPLICATE KEY UPDATE version = IF(deleted_at IS NULL, version, version + 1), deleted_at = NULL",
        )
        .bind(title_id)
        .bind(contributor_id)
        .bind(role_id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Copy the stored value of `columns` (names from the code, never from a
    /// request) from one title to the other, both already locked, and record
    /// the fields set by hand. Bumps the version even without a column.
    pub async fn copy_columns_in(
        conn: &mut MySqlConnection,
        to: u64,
        from: u64,
        columns: &[&'static str],
        manually_edited: Option<&str>,
    ) -> Result<(), AppError> {
        let sets: String = columns.iter().map(|c| format!("k.{c} = d.{c}, ")).collect();
        sqlx::query(&format!(
            "UPDATE titles k JOIN titles d ON d.id = ? \
             SET {sets}k.manually_edited_fields = ?, k.version = k.version + 1, k.updated_at = NOW() \
             WHERE k.id = ? AND k.deleted_at IS NULL"
        ))
        .bind(from)
        .bind(manually_edited)
        .bind(to)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Close the metadata retry of a title: it needs no lookup any more.
    pub async fn close_retry_in(conn: &mut MySqlConnection, title_id: u64) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE metadata_fetch_retries SET deleted_at = NOW(), version = version + 1 \
             WHERE title_id = ? AND deleted_at IS NULL",
        )
        .bind(title_id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// The pending proposals with a line on a title, from the target index.
    pub async fn pending_proposals(pool: &DbPool, title_id: u64) -> Result<Vec<u64>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT DISTINCT p.id FROM proposal_items i FORCE INDEX (idx_proposal_items_target) \
             STRAIGHT_JOIN proposals p ON p.id = i.proposal_id \
             WHERE i.target_table = 'titles' AND i.target_id = ? AND i.deleted_at IS NULL \
               AND p.status = 'pending' AND p.deleted_at IS NULL ORDER BY p.id",
        )
        .bind(title_id)
        .fetch_all(pool)
        .await?)
    }
}
