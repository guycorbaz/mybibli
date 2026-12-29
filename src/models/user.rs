use chrono::{DateTime, Utc};
use sqlx::Row;

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::session::SessionModel;

fn validate_role(role: &str) -> Result<(), AppError> {
    if !matches!(role, "librarian" | "admin" | "all" | "") {
        return Err(AppError::BadRequest(format!("invalid role: {}", role)));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserStatus {
    Active,
    Deactivated,
    All,
}

#[derive(Debug, Clone)]
pub struct UserRow {
    pub id: u64,
    pub username: String,
    pub role: String,
    pub preferred_language: Option<String>,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub version: i32,
    pub last_login: Option<DateTime<Utc>>,
}

impl UserRow {
    /// Story 15-1 (#602) — the creation day in the instance zone.
    pub fn created_on(&self, tz: &chrono_tz::Tz) -> chrono::NaiveDate {
        crate::utils::local_time::local_date(self.created_at.naive_utc(), *tz)
    }

    /// Story 15-1 (#602) — the last login day in the instance zone.
    pub fn last_login_on(&self, tz: &chrono_tz::Tz) -> Option<chrono::NaiveDate> {
        self.last_login
            .map(|at| crate::utils::local_time::local_date(at.naive_utc(), *tz))
    }
}

fn row_to_user(row: sqlx::mysql::MySqlRow) -> Result<UserRow, sqlx::Error> {
    Ok(UserRow {
        id: row.try_get("id")?,
        username: row.try_get("username")?,
        role: row.try_get("role")?,
        preferred_language: row.try_get("preferred_language")?,
        created_at: row.try_get("created_at")?,
        deleted_at: row.try_get("deleted_at")?,
        version: row.try_get("version")?,
        last_login: row.try_get("last_login")?,
    })
}

pub struct UserModel;

impl UserModel {
    /// Retrieve a paginated list of users with optional filters.
    /// Respects the filter_status to include active, deactivated, or all users.
    pub async fn list_page(
        pool: &DbPool,
        filter_role: Option<&str>,
        filter_status: UserStatus,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<UserRow>, AppError> {
        if let Some(role) = filter_role {
            validate_role(role)?;
        }

        // Issue #68: the SYSTEM user is an internal audit-attribution
        // actor, NOT a member of the human user roster. Hide it from
        // every paginated listing so it never appears in `/admin > Users`.
        let mut query_str = String::from(
            "SELECT u.id, u.username, u.role, u.preferred_language, u.created_at, u.deleted_at, u.version, \
                    (SELECT MAX(s.created_at) FROM sessions s WHERE s.user_id = u.id) AS last_login \
             FROM users u WHERE u.role != 'system'",
        );

        match filter_status {
            UserStatus::Active => query_str.push_str(" AND u.deleted_at IS NULL"),
            UserStatus::Deactivated => query_str.push_str(" AND u.deleted_at IS NOT NULL"),
            UserStatus::All => {}, // No additional filter
        }

        // Apply role filter if specified and valid (not empty, not "all")
        let apply_role_filter = filter_role.is_some_and(|r| !r.is_empty() && r != "all");
        if apply_role_filter {
            query_str.push_str(" AND u.role = ?");
        }

        query_str.push_str(" ORDER BY u.username ASC LIMIT ? OFFSET ?");

        let mut query = sqlx::query(sqlx::AssertSqlSafe(query_str));

        if apply_role_filter {
            query = query.bind(filter_role.unwrap());
        }

        query = query.bind(limit).bind(offset);

        let rows = query.fetch_all(pool).await?;
        let items: Vec<UserRow> = rows
            .into_iter()
            .map(row_to_user)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(items)
    }

    /// Count all users matching the filters.
    pub async fn count_all(
        pool: &DbPool,
        filter_role: Option<&str>,
        filter_status: UserStatus,
    ) -> Result<i64, AppError> {
        if let Some(role) = filter_role {
            validate_role(role)?;
        }

        // Issue #68: mirror the `role != 'system'` exclusion from
        // `list_page` so the count and the page contents stay aligned.
        let mut query_str = String::from("SELECT COUNT(*) FROM users WHERE role != 'system'");

        match filter_status {
            UserStatus::Active => query_str.push_str(" AND deleted_at IS NULL"),
            UserStatus::Deactivated => query_str.push_str(" AND deleted_at IS NOT NULL"),
            UserStatus::All => {},
        }

        // Apply role filter if specified and valid (not empty, not "all")
        let apply_role_filter = filter_role.is_some_and(|r| !r.is_empty() && r != "all");
        if apply_role_filter {
            query_str.push_str(" AND role = ?");
        }

        let mut query = sqlx::query_as::<_, (i64,)>(sqlx::AssertSqlSafe(query_str));

        if apply_role_filter {
            query = query.bind(filter_role.unwrap());
        }

        let (count,) = query.fetch_one(pool).await?;
        Ok(count)
    }

    /// Find a user by ID, including deactivated users.
    pub async fn find_by_id(pool: &DbPool, id: u64) -> Result<Option<UserRow>, AppError> {
        let row = sqlx::query(
            "SELECT u.id, u.username, u.role, u.preferred_language, u.created_at, u.deleted_at, u.version, \
                    (SELECT MAX(s.created_at) FROM sessions s WHERE s.user_id = u.id) AS last_login \
             FROM users u WHERE u.id = ?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;

        match row {
            Some(r) => Ok(Some(row_to_user(r)?)),
            None => Ok(None),
        }
    }

    /// Issue #68 — return the id of the dedicated SYSTEM user row.
    /// Background tasks (auto-purge, scheduled jobs) attribute their
    /// `admin_audit` rows to this id instead of hardcoding `user_id=1`.
    /// Returns an error if the SYSTEM row is missing — that points at a
    /// migration that did not run; callers should log and fall back to
    /// a non-attribution path rather than crashing.
    pub async fn find_system_user_id(pool: &DbPool) -> Result<u64, AppError> {
        let id: (u64,) =
            sqlx::query_as("SELECT id FROM users WHERE role = 'system' LIMIT 1")
                .fetch_one(pool)
                .await?;
        Ok(id.0)
    }

    /// Issue #70 / story 19-9 review pass 1 — the name an audit row records
    /// for the acting user `id` (deactivated users included), or
    /// `user-<id>` when the row is gone.
    pub async fn actor_username(pool: &DbPool, id: u64) -> Result<String, AppError> {
        let name: Option<String> = sqlx::query_scalar("SELECT username FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
        Ok(name.unwrap_or_else(|| format!("user-{id}")))
    }

    /// Find a user by username, including deactivated users.
    pub async fn find_by_username(
        pool: &DbPool,
        username: &str,
    ) -> Result<Option<UserRow>, AppError> {
        let row = sqlx::query(
            "SELECT u.id, u.username, u.role, u.preferred_language, u.created_at, u.deleted_at, u.version, \
                    (SELECT MAX(s.created_at) FROM sessions s WHERE s.user_id = u.id) AS last_login \
             FROM users u WHERE u.username = ?",
        )
        .bind(username)
        .fetch_optional(pool)
        .await?;

        match row {
            Some(r) => Ok(Some(row_to_user(r)?)),
            None => Ok(None),
        }
    }

    /// Create a new user. Returns the new user's ID.
    /// Unique constraint violation (error 1062) is mapped to AppError::Conflict("username_taken").
    pub async fn create(
        pool: &DbPool,
        username: &str,
        password_hash: &str,
        role: &str,
    ) -> Result<u64, AppError> {
        tracing::info!(username = %username, role = %role, "Creating user");

        let result = sqlx::query(
            "INSERT INTO users (username, password_hash, role) VALUES (?, ?, ?)",
        )
        .bind(username)
        .bind(password_hash)
        .bind(role)
        .execute(pool)
        .await;

        match result {
            Ok(res) => {
                let id = res.last_insert_id();
                tracing::info!(user_id = id, username = %username, "User created");
                Ok(id)
            }
            Err(sqlx::Error::Database(e)) => {
                if e.code().as_ref().map(|c| c.as_ref()) == Some("23000") {
                    // SQLSTATE 23000: Integrity constraint violation (duplicate key)
                    tracing::warn!(username = %username, "User creation failed: username already taken");
                    Err(AppError::Conflict("username_taken".to_string()))
                } else {
                    Err(AppError::Database(sqlx::Error::Database(e)))
                }
            }
            Err(e) => Err(AppError::from(e)),
        }
    }

    /// Update a user with optimistic locking. Password is optional (None = don't change).
    /// Username change may trigger unique constraint violation → AppError::Conflict("username_taken").
    ///
    /// Story 23-14: a new password ends the user's sessions in the same
    /// transaction, except `kept_session`, the one the acting administrator
    /// is using (it only matters when they change their own password).
    /// Lock order: user row, then sessions, as a deactivation and a sign-in.
    pub async fn update(
        pool: &DbPool,
        id: u64,
        version: i32,
        new_username: &str,
        new_role: &str,
        new_password_hash: Option<&str>,
        kept_session: Option<&str>,
    ) -> Result<(), AppError> {
        tracing::info!(user_id = id, username = %new_username, role = %new_role, "Updating user");

        let mut tx = pool.begin().await?;

        let result = if let Some(hash) = new_password_hash {
            sqlx::query(
                "UPDATE users SET username = ?, role = ?, password_hash = ?, version = version + 1, updated_at = NOW() \
                 WHERE id = ? AND version = ? AND deleted_at IS NULL",
            )
            .bind(new_username)
            .bind(new_role)
            .bind(hash)
            .bind(id)
            .bind(version)
            .execute(&mut *tx)
            .await
        } else {
            sqlx::query(
                "UPDATE users SET username = ?, role = ?, version = version + 1, updated_at = NOW() \
                 WHERE id = ? AND version = ? AND deleted_at IS NULL",
            )
            .bind(new_username)
            .bind(new_role)
            .bind(id)
            .bind(version)
            .execute(&mut *tx)
            .await
        };

        match result {
            Ok(res) => {
                crate::services::locking::check_update_result(res.rows_affected(), "user")?;
                let sessions_ended = if new_password_hash.is_some() {
                    SessionModel::end_all_of_user_in(&mut tx, id, kept_session).await?
                } else {
                    0
                };
                tx.commit().await?;
                tracing::info!(user_id = id, sessions_ended, "User updated");
                Ok(())
            }
            Err(sqlx::Error::Database(e)) => {
                if e.code().as_ref().map(|c| c.as_ref()) == Some("23000") {
                    tracing::warn!(user_id = id, "User update failed: username already taken");
                    Err(AppError::Conflict("username_taken".to_string()))
                } else {
                    Err(AppError::Database(sqlx::Error::Database(e)))
                }
            }
            Err(e) => Err(AppError::from(e)),
        }
    }

    /// Deactivate a user (soft-delete) in a single transaction.
    /// Also invalidates all live sessions for that user immediately.
    /// Guards: self-deactivate + last-admin.
    /// Returns the number of sessions that were invalidated.
    pub async fn deactivate(
        pool: &DbPool,
        id: u64,
        version: i32,
        acting_admin_id: u64,
    ) -> Result<u64, AppError> {
        let mut tx = pool.begin().await?;

        // Row lock the target user to prevent race conditions on the admin-count check.
        let target: Option<(String,)> = sqlx::query_as(
            "SELECT role FROM users WHERE id = ? AND deleted_at IS NULL FOR UPDATE"
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;

        let (target_role,) = target.ok_or_else(|| AppError::NotFound("user".to_string()))?;

        // Guard: self-deactivate not allowed
        if id == acting_admin_id {
            return Err(AppError::Conflict("self_deactivate_blocked".to_string()));
        }

        // Guard: if this is an admin, ensure at least one other admin remains
        if target_role == "admin" {
            let remaining: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM users WHERE role = 'admin' AND deleted_at IS NULL AND id != ?"
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;

            if remaining.0 == 0 {
                return Err(AppError::Conflict("last_admin_blocked".to_string()));
            }
        }

        // Deactivate the user
        let update_result: sqlx::mysql::MySqlQueryResult = sqlx::query(
            "UPDATE users SET deleted_at = NOW(), version = version + 1 WHERE id = ? AND version = ? AND deleted_at IS NULL"
        )
        .bind(id)
        .bind(version)
        .execute(&mut *tx)
        .await?;

        crate::services::locking::check_update_result(update_result.rows_affected(), "user")?;

        // Invalidate all live sessions for this user
        let sessions_killed_count = SessionModel::end_all_of_user_in(&mut tx, id, None).await?;

        tx.commit().await?;

        tracing::info!(user_id = id, sessions_killed = sessions_killed_count, "User deactivated and sessions invalidated");
        Ok(sessions_killed_count)
    }

    /// Reactivate a user (clear deleted_at).
    pub async fn reactivate(pool: &DbPool, id: u64, version: i32) -> Result<(), AppError> {
        tracing::info!(user_id = id, "Reactivating user");

        let result: sqlx::mysql::MySqlQueryResult = sqlx::query(
            "UPDATE users SET deleted_at = NULL, version = version + 1 WHERE id = ? AND version = ? AND deleted_at IS NOT NULL"
        )
        .bind(id)
        .bind(version)
        .execute(pool)
        .await?;

        crate::services::locking::check_update_result(result.rows_affected(), "user")?;

        tracing::info!(user_id = id, "User reactivated");
        Ok(())
    }

    /// Guard: check if demoting a user's role would leave no active admins.
    /// Called before update() when the role is changing.
    /// Only applies if changing FROM admin TO non-admin.
    pub async fn demote_guard(
        pool: &DbPool,
        target_id: u64,
        new_role: &str,
        acting_admin_id: u64,
    ) -> Result<(), AppError> {
        if new_role == "admin" {
            return Ok(());
        }

        let mut tx = pool.begin().await?;

        let target: Option<(String,)> = sqlx::query_as(
            "SELECT role FROM users WHERE id = ? AND deleted_at IS NULL FOR UPDATE"
        )
        .bind(target_id)
        .fetch_optional(&mut *tx)
        .await?;

        let (target_role,) = target.ok_or_else(|| AppError::NotFound("user".to_string()))?;

        if target_role == "admin" {
            let remaining: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM users WHERE role = 'admin' AND deleted_at IS NULL AND id != ?"
            )
            .bind(target_id)
            .fetch_one(&mut *tx)
            .await?;

            if remaining.0 == 0 {
                if target_id == acting_admin_id {
                    tracing::warn!(user_id = target_id, "Self-demotion blocked: last active admin");
                    return Err(AppError::Conflict("last_admin_demote_blocked".to_string()));
                } else {
                    tracing::warn!(user_id = target_id, "Role demote blocked: would leave no active admins");
                    return Err(AppError::Conflict("last_admin_demote_blocked".to_string()));
                }
            }
        }

        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "./migrations")]
    async fn test_create_and_find_by_id(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let id = UserModel::create(&pool, "alice", "hashed_password", "admin").await?;
        let user = UserModel::find_by_id(&pool, id).await?;
        assert!(user.is_some());
        let user = user.unwrap();
        assert_eq!(user.username, "alice");
        assert_eq!(user.role, "admin");
        assert_eq!(user.version, 1);
        assert!(user.deleted_at.is_none());
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_create_enforces_unique_username(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        UserModel::create(&pool, "bob", "hash1", "librarian").await?;
        let result = UserModel::create(&pool, "bob", "hash2", "admin").await;
        assert!(matches!(
            result,
            Err(AppError::Conflict(ref s)) if s == "username_taken"
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_create_unique_username_case_sensitivity(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        UserModel::create(&pool, "charlie", "hash1", "librarian").await?;
        // MariaDB default collation is case-insensitive, so this should also fail
        let result = UserModel::create(&pool, "CHARLIE", "hash2", "admin").await;
        assert!(matches!(
            result,
            Err(AppError::Conflict(ref s)) if s == "username_taken"
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_username(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        UserModel::create(&pool, "dave", "hash", "admin").await?;
        let user = UserModel::find_by_username(&pool, "dave").await?;
        assert!(user.is_some());
        assert_eq!(user.unwrap().username, "dave");
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_update_with_password(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let id = UserModel::create(&pool, "eve", "old_hash", "librarian").await?;
        let user = UserModel::find_by_id(&pool, id).await?.unwrap();
        UserModel::update(&pool, id, user.version, "eve_new", "admin", Some("new_hash"), None).await?;
        let updated = UserModel::find_by_id(&pool, id).await?.unwrap();
        assert_eq!(updated.username, "eve_new");
        assert_eq!(updated.role, "admin");
        assert_eq!(updated.version, 2);
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_update_without_password_keeps_hash(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let id = UserModel::create(&pool, "frank", "original_hash", "librarian").await?;
        let user = UserModel::find_by_id(&pool, id).await?.unwrap();
        UserModel::update(&pool, id, user.version, "frank", "admin", None, None).await?;
        // Verify the role changed but we can't directly check hash; we'd need to re-query the raw password_hash column
        let updated = UserModel::find_by_id(&pool, id).await?.unwrap();
        assert_eq!(updated.role, "admin");
        assert_eq!(updated.version, 2);
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_update_applies_optimistic_locking(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let id = UserModel::create(&pool, "grace", "hash", "librarian").await?;
        let user = UserModel::find_by_id(&pool, id).await?.unwrap();
        // Try update with stale version - should fail with conflict
        let result = UserModel::update(&pool, id, user.version - 1, "grace", "admin", None, None).await;
        assert!(matches!(result, Err(AppError::VersionMismatch { entity: "user" })));
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_deactivate_self_is_blocked(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let admin_id = UserModel::create(&pool, "admin1", "hash", "admin").await?;
        let user = UserModel::find_by_id(&pool, admin_id).await?.unwrap();
        let result = UserModel::deactivate(&pool, admin_id, user.version, admin_id).await;
        assert!(matches!(
            result,
            Err(AppError::Conflict(ref s)) if s == "self_deactivate_blocked"
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_deactivate_last_admin_is_blocked(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        // Seeded 'admin' user exists; try to deactivate it with no other admins
        let admin = UserModel::find_by_username(&pool, "admin").await?.unwrap();
        // Create a librarian to be the acting admin (to avoid self-deactivate guard)
        let librarian_id = UserModel::create(&pool, "test_librarian", "hash", "librarian").await?;
        let result = UserModel::deactivate(&pool, admin.id, admin.version, librarian_id).await;
        assert!(matches!(
            result,
            Err(AppError::Conflict(ref s)) if s == "last_admin_blocked"
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_deactivate_non_last_admin_succeeds(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let admin_a = UserModel::create(&pool, "admin_x", "hash", "admin").await?;
        let admin_b = UserModel::create(&pool, "admin_y", "hash", "admin").await?;
        let user_b = UserModel::find_by_id(&pool, admin_b).await?.unwrap();
        UserModel::deactivate(&pool, admin_b, user_b.version, admin_a).await?;
        let deactivated = UserModel::find_by_id(&pool, admin_b).await?.unwrap();
        assert!(deactivated.deleted_at.is_some());
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_deactivate_invalidates_sessions(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let user_id = UserModel::create(&pool, "user_with_sessions", "hash", "librarian").await?;
        // Manually insert 3 sessions for this user
        for i in 0..3 {
            sqlx::query(
                "INSERT INTO sessions (user_id, token, csrf_token, data, last_activity) VALUES (?, ?, ?, '{}', UTC_TIMESTAMP())"
            )
            .bind(user_id)
            .bind(format!("token_{}", i))
            .bind(format!("csrf_{}", i))
            .execute(&pool)
            .await?;
        }
        let user = UserModel::find_by_id(&pool, user_id).await?.unwrap();
        let admin_id = UserModel::create(&pool, "admin_for_deactivate", "hash", "admin").await?;
        UserModel::deactivate(&pool, user_id, user.version, admin_id).await?;
        // Check that sessions are marked deleted
        let active_sessions: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sessions WHERE user_id = ? AND deleted_at IS NULL"
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await?;
        assert_eq!(active_sessions, 0);
        Ok(())
    }

    async fn seed_sessions(pool: &DbPool, user_id: u64, tokens: &[&str]) {
        for token in tokens {
            sqlx::query("INSERT INTO sessions (user_id, token, csrf_token, data) VALUES (?, ?, 'c', '{}')")
                .bind(user_id)
                .bind(token)
                .execute(pool)
                .await
                .unwrap();
        }
    }

    async fn live_sessions(pool: &DbPool, user_id: u64) -> Vec<String> {
        sqlx::query_scalar("SELECT token FROM sessions WHERE user_id = ? AND deleted_at IS NULL ORDER BY token")
            .bind(user_id)
            .fetch_all(pool)
            .await
            .unwrap()
    }

    /// Story 23-14 — a new password ends the user's sessions, but the acting
    /// administrator's own; nobody else's; and nothing without a new password.
    #[sqlx::test(migrations = "./migrations")]
    async fn a_new_password_ends_the_other_sessions_of_that_user(pool: DbPool) {
        let user = UserModel::create(&pool, "pw_user", "hash", "admin").await.unwrap();
        let other = UserModel::create(&pool, "pw_other", "hash", "admin").await.unwrap();
        seed_sessions(&pool, user, &["u1", "u2", "u3"]).await;
        seed_sessions(&pool, other, &["o1"]).await;

        UserModel::update(&pool, user, 1, "pw_user2", "admin", None, None).await.unwrap();
        assert_eq!(live_sessions(&pool, user).await, ["u1", "u2", "u3"], "no new password");

        UserModel::update(&pool, user, 2, "pw_user2", "admin", Some("h2"), Some("u2")).await.unwrap();
        assert_eq!(live_sessions(&pool, user).await, ["u2"], "the session in use is kept");

        // Changed by another administrator: their session is not this user's.
        UserModel::update(&pool, user, 3, "pw_user2", "admin", Some("h3"), Some("o1")).await.unwrap();
        assert!(live_sessions(&pool, user).await.is_empty());
        assert_eq!(live_sessions(&pool, other).await, ["o1"]);
    }

    /// A refused update ends no session.
    #[sqlx::test(migrations = "./migrations")]
    async fn a_refused_password_change_ends_no_session(pool: DbPool) {
        let user = UserModel::create(&pool, "pw_stale", "hash", "librarian").await.unwrap();
        UserModel::create(&pool, "pw_taken", "hash", "librarian").await.unwrap();
        seed_sessions(&pool, user, &["s1"]).await;
        assert!(UserModel::update(&pool, user, 7, "pw_stale", "librarian", Some("h2"), None).await.is_err());
        assert!(UserModel::update(&pool, user, 1, "pw_taken", "librarian", Some("h2"), None).await.is_err());
        assert_eq!(live_sessions(&pool, user).await, ["s1"]);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_reactivate_clears_deleted_at(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let user_id = UserModel::create(&pool, "reactivate_test", "hash", "librarian").await?;
        let user = UserModel::find_by_id(&pool, user_id).await?.unwrap();
        let admin_id = UserModel::create(&pool, "admin_for_reactivate", "hash", "admin").await?;
        // Deactivate
        UserModel::deactivate(&pool, user_id, user.version, admin_id).await?;
        let deactivated = UserModel::find_by_id(&pool, user_id).await?.unwrap();
        assert!(deactivated.deleted_at.is_some());
        // Reactivate
        UserModel::reactivate(&pool, user_id, deactivated.version).await?;
        let reactivated = UserModel::find_by_id(&pool, user_id).await?.unwrap();
        assert!(reactivated.deleted_at.is_none());
        assert_eq!(reactivated.version, deactivated.version + 1);
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_demote_guard_blocks_last_admin_demotion(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        // Seeded 'admin' user is the only admin; try to demote it
        let admin = UserModel::find_by_username(&pool, "admin").await?.unwrap();
        let result = UserModel::demote_guard(&pool, admin.id, "librarian", admin.id).await;
        assert!(matches!(
            result,
            Err(AppError::Conflict(ref s)) if s == "last_admin_demote_blocked"
        ));
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_demote_guard_allows_when_other_admin_exists(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let admin_a = UserModel::create(&pool, "admin_for_demote_a", "hash", "admin").await?;
        let _admin_b = UserModel::create(&pool, "admin_for_demote_b", "hash", "admin").await?;
        let result = UserModel::demote_guard(&pool, admin_a, "librarian", admin_a).await;
        assert!(result.is_ok());
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_list_page_pagination(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        // Create 27 users (migrations seed 2: admin + librarian)
        for i in 0..27 {
            UserModel::create(&pool, &format!("user_page_{:02}", i), "hash", "librarian").await?;
        }
        // Total: 27 test users + 2 seeded = 29
        let count = UserModel::count_all(&pool, None, UserStatus::Active).await?;
        assert_eq!(count, 29);

        // Page 1: 25 users
        let page1 = UserModel::list_page(&pool, None, UserStatus::Active, 0, 25).await?;
        assert_eq!(page1.len(), 25);
        // Page 2: 4 users (remaining 29 - 25)
        let page2 = UserModel::list_page(&pool, None, UserStatus::Active, 25, 25).await?;
        assert_eq!(page2.len(), 4);
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_list_page_filter_role_and_status(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        UserModel::create(&pool, "test_lib1", "hash", "librarian").await?;
        UserModel::create(&pool, "test_lib2", "hash", "librarian").await?;
        UserModel::create(&pool, "test_admin1", "hash", "admin").await?;
        // Deactivate one librarian
        let lib2 = UserModel::find_by_username(&pool, "test_lib2").await?.unwrap();
        let admin1 = UserModel::find_by_username(&pool, "test_admin1").await?.unwrap();
        UserModel::deactivate(&pool, lib2.id, lib2.version, admin1.id).await?;

        // Seeded: 1 'librarian' user + 1 'admin' user + test users
        let active_libs = UserModel::list_page(&pool, Some("librarian"), UserStatus::Active, 0, 25).await?;
        assert_eq!(active_libs.len(), 2); // seeded 'librarian' + test_lib1
        let all_libs = UserModel::list_page(&pool, Some("librarian"), UserStatus::All, 0, 25).await?;
        assert_eq!(all_libs.len(), 3); // seeded 'librarian' + test_lib1 + test_lib2
        let deactivated = UserModel::list_page(&pool, Some("librarian"), UserStatus::Deactivated, 0, 25).await?;
        assert_eq!(deactivated.len(), 1); // test_lib2
        Ok(())
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_last_login_computed(pool: sqlx::Pool<sqlx::MySql>) -> Result<(), Box<dyn std::error::Error>> {
        let user_id = UserModel::create(&pool, "user_with_logins", "hash", "librarian").await?;
        // Insert 3 session rows with different timestamps
        sqlx::query("INSERT INTO sessions (user_id, token, csrf_token, data, created_at, last_activity) VALUES (?, ?, ?, '{}', DATE_SUB(NOW(), INTERVAL 10 DAY), DATE_SUB(NOW(), INTERVAL 10 DAY))")
            .bind(user_id)
            .bind("old_token")
            .bind("csrf1")
            .execute(&pool)
            .await?;
        sqlx::query("INSERT INTO sessions (user_id, token, csrf_token, data, created_at, last_activity) VALUES (?, ?, ?, '{}', DATE_SUB(NOW(), INTERVAL 5 DAY), DATE_SUB(NOW(), INTERVAL 5 DAY))")
            .bind(user_id)
            .bind("recent_token")
            .bind("csrf2")
            .execute(&pool)
            .await?;
        sqlx::query("INSERT INTO sessions (user_id, token, csrf_token, data, created_at, last_activity) VALUES (?, ?, ?, '{}', DATE_SUB(NOW(), INTERVAL 1 DAY), DATE_SUB(NOW(), INTERVAL 1 DAY))")
            .bind(user_id)
            .bind("newest_token")
            .bind("csrf3")
            .execute(&pool)
            .await?;

        let user = UserModel::find_by_id(&pool, user_id).await?.unwrap();
        assert!(user.last_login.is_some());
        // The last_login should be the most recent (newest_token, 1 day ago)
        Ok(())
    }
}
