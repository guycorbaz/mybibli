//! Story 15-5 (#564) — a volume's amounts as the value proposals read and
//! write them: integer cents (D2 of the story), never floats.
//!
//! The hand edit (`VolumeModel::update_value`, CR #243) is unchanged; the
//! proposal path writes through [`VolumeValueModel::apply_in`] inside the
//! acceptance transaction.

use sqlx::{MySqlConnection, Row};

use crate::error::AppError;

/// An amount with its currency (ISO 4217 code as stored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amount {
    pub cents: i64,
    pub currency: Option<String>,
}

/// What a value proposal needs to know about a live volume of a live
/// title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeValueState {
    pub id: u64,
    pub title_id: u64,
    pub label: String,
    pub version: i32,
    pub purchase_price: Option<Amount>,
    /// The purchase currency as stored: it may be there without an amount
    /// (#630 item 6).
    pub purchase_currency: Option<String>,
    pub current_value: Option<Amount>,
    pub current_value_updated_at: Option<chrono::NaiveDateTime>,
}

/// Cents as the decimal string a `DECIMAL(10,2)` column takes
/// (`1850` → `"18.50"`; pure — unit tested). Amounts are positive.
pub fn cents_to_decimal(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn amount(cents: Option<i64>, currency: Option<String>) -> Option<Amount> {
    cents.map(|cents| Amount { cents, currency })
}

/// The columns [`state_of`] reads, on the alias `v` of `volumes`.
pub(crate) const STATE_COLUMNS: &str = "v.id, v.title_id, CAST(v.label AS CHAR) AS label, v.version, \
     CAST(ROUND(v.purchase_price * 100) AS SIGNED) AS purchase_cents, \
     CAST(v.purchase_currency AS CHAR) AS purchase_currency, \
     CAST(ROUND(v.current_value * 100) AS SIGNED) AS value_cents, \
     CAST(v.current_value_currency AS CHAR) AS value_currency, \
     CAST(v.current_value_updated_at AS DATETIME) AS value_updated_at";

/// A volume's amounts from a row selecting [`STATE_COLUMNS`].
pub(crate) fn state_of(r: &sqlx::mysql::MySqlRow) -> Result<VolumeValueState, sqlx::Error> {
    let purchase_currency: Option<String> = r.try_get("purchase_currency")?;
    Ok(VolumeValueState {
        id: r.try_get("id")?,
        title_id: r.try_get("title_id")?,
        label: r.try_get("label")?,
        version: r.try_get("version")?,
        purchase_price: amount(r.try_get("purchase_cents")?, purchase_currency.clone()),
        purchase_currency,
        current_value: amount(r.try_get("value_cents")?, r.try_get("value_currency")?),
        current_value_updated_at: r.try_get("value_updated_at")?,
    })
}

pub struct VolumeValueModel;

impl VolumeValueModel {
    /// The volume's amounts; `None` when the volume or its title is
    /// deleted. `for_update` locks the volume row **alone**, by primary
    /// key (acceptance; lock order proposal → items → volume — review
    /// round 1: a locking read joined to `titles` also locked the title
    /// row); the title's liveness is then a plain read, repeated as a
    /// share-locking one (by primary key) only when it finds no live title.
    pub async fn find_in(
        conn: &mut MySqlConnection,
        id: u64,
        for_update: bool,
    ) -> Result<Option<VolumeValueState>, AppError> {
        let sql = format!(
            "SELECT {STATE_COLUMNS} \
             FROM volumes v WHERE v.id = ? AND v.deleted_at IS NULL{}",
            if for_update { " FOR UPDATE" } else { "" }
        );
        let Some(r) = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(id).fetch_optional(&mut *conn).await? else {
            return Ok(None);
        };
        let title_id: u64 = r.try_get("title_id")?;
        let title_live: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM titles WHERE id = ? AND deleted_at IS NULL")
                .bind(title_id)
                .fetch_optional(&mut *conn)
                .await?;
        // #630 item 8 — under the volume's lock, the plain read may still see
        // the snapshot from before a move to a title created since: only a
        // locking read of that one title tells it from a deleted one.
        if title_live.is_none()
            && !(for_update && crate::models::volume_move::title_is_live_in(conn, title_id).await?)
        {
            return Ok(None);
        }
        Ok(Some(state_of(&r)?))
    }

    /// What the review screen shows of a live volume of a live title: its
    /// amounts, its condition name and its edition note (one plain read).
    pub async fn review_facts_in(
        conn: &mut MySqlConnection,
        id: u64,
    ) -> Result<Option<(VolumeValueState, Option<String>, Option<String>)>, AppError> {
        let sql = format!(
            "SELECT {STATE_COLUMNS}, CAST(vs.name AS CHAR) AS condition_name, \
                    CAST(v.edition_comment AS CHAR) AS edition_comment \
             FROM volumes v \
             JOIN titles t ON t.id = v.title_id AND t.deleted_at IS NULL \
             LEFT JOIN volume_states vs ON vs.id = v.condition_state_id AND vs.deleted_at IS NULL \
             WHERE v.id = ? AND v.deleted_at IS NULL"
        );
        let Some(r) = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(id).fetch_optional(&mut *conn).await? else {
            return Ok(None);
        };
        Ok(Some((
            state_of(&r)?,
            r.try_get("condition_name")?,
            r.try_get("edition_comment")?,
        )))
    }

    /// Story 15-5 (D8) — the amounts and edition note of a title's live
    /// volumes, by volume id (the MCP `get_title` read path).
    pub async fn for_title(
        pool: &crate::db::DbPool,
        title_id: u64,
    ) -> Result<std::collections::HashMap<u64, (VolumeValueState, Option<String>)>, AppError> {
        let sql = format!(
            "SELECT {STATE_COLUMNS}, CAST(v.edition_comment AS CHAR) AS edition_comment \
             FROM volumes v WHERE v.title_id = ? AND v.deleted_at IS NULL"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(title_id).fetch_all(pool).await?;
        rows.iter()
            .map(|r| {
                let state = state_of(r)?;
                Ok((state.id, (state, r.try_get("edition_comment")?)))
            })
            .collect()
    }

    /// Write an accepted value, the list price as the purchase price, or
    /// both (story 16-3); a value stamps `current_value_updated_at`. Bumps
    /// `version`. Call with the row locked by [`Self::find_in`]; returns the
    /// rows affected (1, or 0 when the volume is gone).
    pub async fn apply_in(
        conn: &mut MySqlConnection,
        id: u64,
        value: Option<(i64, &str)>,
        purchase: Option<(i64, &str)>,
    ) -> Result<u64, AppError> {
        let mut sets = Vec::new();
        if value.is_some() {
            sets.push(
                "current_value = CAST(? AS DECIMAL(10,2)), current_value_currency = ?, \
                 current_value_updated_at = NOW()",
            );
        }
        if purchase.is_some() {
            sets.push("purchase_price = CAST(? AS DECIMAL(10,2)), purchase_currency = ?");
        }
        if sets.is_empty() {
            return Ok(0);
        }
        let sql = format!(
            "UPDATE volumes SET {}, version = version + 1, updated_at = NOW() \
             WHERE id = ? AND deleted_at IS NULL",
            sets.join(", ")
        );
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
        for (cents, currency) in [value, purchase].into_iter().flatten() {
            query = query.bind(cents_to_decimal(cents)).bind(currency);
        }
        let result = query.bind(id).execute(&mut *conn).await?;
        Ok(result.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cents_read_as_a_two_decimal_string() {
        assert_eq!(cents_to_decimal(1850), "18.50");
        assert_eq!(cents_to_decimal(5), "0.05");
        assert_eq!(cents_to_decimal(100), "1.00");
        assert_eq!(cents_to_decimal(9_999_999_999), "99999999.99");
    }
}
