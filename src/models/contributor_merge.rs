//! Story 23-4 (#591) — SQL of the contributor merge and of the names
//! remembered for a contributor (`contributor_remembered_names`).

use sqlx::MySqlConnection;

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::contributor::ContributorModel;

/// One contributor as the merge reads it, locked or not.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct MergeRow {
    pub id: u64,
    pub name: String,
    pub biography: Option<String>,
    pub version: i32,
}

/// One credit of the absorbed contributor.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct CreditRow {
    pub id: u64,
    pub title_id: u64,
    pub role_id: u64,
}

pub struct ContributorMergeModel;

impl ContributorMergeModel {
    /// Lock one live contributor by primary key (Rule #22: one table, one
    /// key; the caller goes through the ids in ascending order).
    pub async fn lock_live_in(conn: &mut MySqlConnection, id: u64) -> Result<Option<MergeRow>, AppError> {
        Ok(sqlx::query_as(
            "SELECT id, name, biography, version FROM contributors \
             WHERE id = ? AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?)
    }

    /// Whether `name` is the contributor's own for the library (the column's
    /// collation: case, accents and trailing spaces ignored).
    pub async fn is_named(pool: &DbPool, id: u64, name: &str) -> Result<bool, AppError> {
        let same: Option<bool> = sqlx::query_scalar(
            "SELECT name = ? FROM contributors WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(name)
        .bind(id)
        .fetch_optional(pool)
        .await?;
        Ok(same.unwrap_or(false))
    }

    /// Live titles a contributor is credited on, whatever the role.
    pub async fn title_count(pool: &DbPool, id: u64) -> Result<i64, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT COUNT(DISTINCT t.id) FROM title_contributors tc \
             JOIN titles t ON t.id = tc.title_id AND t.deleted_at IS NULL \
             WHERE tc.contributor_id = ? AND tc.deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(pool)
        .await?)
    }

    /// The live credits of a contributor, those on a title in the Trash
    /// included (deliberate: a restored title must show the kept
    /// contributor). A plain read: with both contributors locked, no credit
    /// naming either can be inserted (its foreign key waits).
    pub async fn live_credits_in(conn: &mut MySqlConnection, id: u64) -> Result<Vec<CreditRow>, AppError> {
        Ok(sqlx::query_as(
            "SELECT id, title_id, role_id FROM title_contributors \
             WHERE contributor_id = ? AND deleted_at IS NULL ORDER BY id",
        )
        .bind(id)
        .fetch_all(&mut *conn)
        .await?)
    }

    /// The credit `(title, contributor, role)`, live or removed: the unique
    /// key ignores `deleted_at`.
    pub async fn credit_in(
        conn: &mut MySqlConnection,
        title_id: u64,
        contributor_id: u64,
        role_id: u64,
    ) -> Result<Option<u64>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM title_contributors \
             WHERE title_id = ? AND contributor_id = ? AND role_id = ?",
        )
        .bind(title_id)
        .bind(contributor_id)
        .bind(role_id)
        .fetch_optional(&mut *conn)
        .await?)
    }

    /// Lock one credit by primary key; whether it is live, `None` once it is
    /// gone (purged).
    pub async fn lock_credit_in(conn: &mut MySqlConnection, credit: u64) -> Result<Option<bool>, AppError> {
        let live: Option<i64> = sqlx::query_scalar(
            "SELECT CAST(deleted_at IS NULL AS SIGNED) FROM title_contributors WHERE id = ? FOR UPDATE",
        )
        .bind(credit)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(live.map(|l| l != 0))
    }

    /// Give a live credit to `contributor_id`.
    pub async fn move_credit_in(conn: &mut MySqlConnection, credit: u64, contributor_id: u64) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE title_contributors SET contributor_id = ?, version = version + 1 \
             WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(contributor_id)
        .bind(credit)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Set a credit live or removed, by primary key.
    pub async fn set_credit_live_in(conn: &mut MySqlConnection, credit: u64, live: bool) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE title_contributors \
             SET deleted_at = IF(?, NULL, COALESCE(deleted_at, NOW())), version = version + 1 \
             WHERE id = ?",
        )
        .bind(live)
        .bind(credit)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Move the absorbed contributor to the Trash (its row is locked).
    pub async fn trash_in(conn: &mut MySqlConnection, id: u64) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE contributors SET deleted_at = NOW(), version = version + 1 \
             WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }
}

/// The names remembered for a contributor (D4, D14).
pub struct RememberedNameModel;

impl RememberedNameModel {
    /// Without a name that a live contributor has: that one is credited.
    pub async fn list(pool: &DbPool, contributor_id: u64) -> Result<Vec<String>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT r.name FROM contributor_remembered_names r \
             LEFT JOIN contributors c ON c.name = r.name AND c.deleted_at IS NULL \
             WHERE r.contributor_id = ? AND c.id IS NULL ORDER BY r.name",
        )
        .bind(contributor_id)
        .fetch_all(pool)
        .await?)
    }

    /// Remember `name` for `contributor_id`, taking it over from another
    /// contributor it was remembered for.
    pub async fn remember_in(conn: &mut MySqlConnection, name: &str, contributor_id: u64) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO contributor_remembered_names (name, contributor_id) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE name = VALUES(name), contributor_id = VALUES(contributor_id)",
        )
        .bind(name)
        .bind(contributor_id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Give every name of `from` to `to`.
    pub async fn move_all_in(conn: &mut MySqlConnection, from: u64, to: u64) -> Result<(), AppError> {
        sqlx::query("UPDATE contributor_remembered_names SET contributor_id = ? WHERE contributor_id = ?")
            .bind(to)
            .bind(from)
            .execute(&mut *conn)
            .await?;
        Ok(())
    }

    /// Forget `name`, only if it is remembered for `contributor_id`.
    pub async fn forget_in(conn: &mut MySqlConnection, contributor_id: u64, name: &str) -> Result<bool, AppError> {
        let done = sqlx::query("DELETE FROM contributor_remembered_names WHERE name = ? AND contributor_id = ?")
            .bind(name)
            .bind(contributor_id)
            .execute(&mut *conn)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    /// The live contributor `name` is remembered for. Both reads are
    /// locking, by primary key: inside a transaction older than a merge's
    /// commit they still see what that merge wrote.
    pub async fn resolve_in(conn: &mut MySqlConnection, name: &str) -> Result<Option<ContributorModel>, AppError> {
        let id: Option<u64> = sqlx::query_scalar(
            "SELECT contributor_id FROM contributor_remembered_names WHERE name = ? LOCK IN SHARE MODE",
        )
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        match id {
            Some(id) => ContributorModel::live_locked_in(conn, id, None).await,
            None => Ok(None),
        }
    }
}
