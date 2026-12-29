//! #812 — the reads and writes of the boot repair of stored language codes
//! (`services::language_repair`).

use sqlx::MySqlConnection;

use crate::error::AppError;

/// The language was never changed by hand; an unreadable list counts as
/// changed. The recorded source is not asked for: titles added before v1.15.0
/// have none (approved by the project lead on 2026-12-26).
const NOT_CHANGED_BY_HAND_SQL: &str = "(manually_edited_fields IS NULL \
     OR JSON_CONTAINS(manually_edited_fields, '\"language\"') = 0)";

/// The three-letter languages stored, **trashed titles included** (deliberate exception to `deleted_at IS NULL`, as the ISBN
/// repair: a restored title must not bring the old code back).
pub async fn three_letter_codes(conn: &mut MySqlConnection) -> Result<Vec<String>, AppError> {
    let rows: Vec<(String,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT language FROM titles \
         WHERE CHAR_LENGTH(language) = 3 AND {NOT_CHANGED_BY_HAND_SQL}"
    )))
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|(code,)| code).collect())
}

/// Store `new` in place of `old`; the number of titles. A **non-edit write**: the same language under another code, so
/// neither `version` nor `updated_at` moves.
pub async fn replace_code(
    conn: &mut MySqlConnection,
    old: &str,
    new: &str,
) -> Result<u64, AppError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE titles SET language = ?, updated_at = updated_at \
         WHERE language = ? AND {NOT_CHANGED_BY_HAND_SQL}"
    )))
    .bind(new)
    .bind(old)
    .execute(&mut *conn)
    .await?;
    Ok(result.rows_affected())
}
