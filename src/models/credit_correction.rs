//! Story 23-9 (#589) — SQL of the credit corrections proposed by an agent.
//! Every lock names one table and one primary key (Rule #22).

use sqlx::MySqlConnection;

use crate::error::AppError;

pub struct CreditCorrectionModel;

impl CreditCorrectionModel {
    /// Share-lock a contributor; whether it is live.
    pub async fn share_contributor_in(conn: &mut MySqlConnection, id: u64) -> Result<bool, AppError> {
        let row: Option<u64> = sqlx::query_scalar(
            "SELECT id FROM contributors WHERE id = ? AND deleted_at IS NULL LOCK IN SHARE MODE",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(row.is_some())
    }

    /// Lock a credit; its `(title, contributor, role)` when it is live.
    pub async fn lock_live_credit_in(
        conn: &mut MySqlConnection,
        id: u64,
    ) -> Result<Option<(u64, u64, u64)>, AppError> {
        Ok(sqlx::query_as(
            "SELECT title_id, contributor_id, role_id FROM title_contributors \
             WHERE id = ? AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?)
    }

    /// Remove a locked credit (soft delete, like the title page).
    pub async fn remove_in(conn: &mut MySqlConnection, id: u64) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE title_contributors SET deleted_at = NOW(), version = version + 1 \
             WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }
}
