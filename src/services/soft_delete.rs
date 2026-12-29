use crate::db::DbPool;
use crate::error::AppError;

/// Allowed table names for soft-delete operations (whitelist prevents SQL injection).
///
/// Story 8-1 promoted this from private to `pub` so the Admin → Health tab's
/// Trash badge can enumerate exactly the same set used by `SoftDeleteService::soft_delete`.
/// Zero drift between "what can be soft-deleted" and "what counts as trash."
/// Whitelist extension (loans, genres, volume_states, contributor_roles,
/// location_node_types) is owned by story 8-5 (Trash view + restore), which
/// will add matching `deleted_at` column migrations.
pub const ALLOWED_TABLES: &[&str] = &[
    "titles",
    "volumes",
    "contributors",
    "storage_locations",
    "borrowers",
    "series",
    // Issue #69: deactivated users are soft-deleted into this table.
    // Adding `users` here activates the pre-existing self-delete and
    // last-active-admin guards in `admin_trash_permanent_delete` —
    // they were unreachable before because the handler delegated to
    // `TrashService::permanent_delete` which rejected `users` outright.
    "users",
    // Story 15-2 (#614): a deleted MCP skill goes to the Trash, restorable
    // for 30 days. No child rows; its name column is `name`.
    "mcp_skills",
];

// v1.5.1 fix #284 — `api_keys` is NOT in this whitelist on purpose.
// The Trash panel's UNION query expects a `name` column on every
// whitelisted table (api_keys uses `label`), and conceptually a
// deleted API key isn't restorable: the plaintext is gone forever.
// The admin → API keys panel does its own soft-delete via a direct
// UPDATE statement on the row, bypassing `SoftDeleteService`.

pub struct SoftDeleteService;

impl SoftDeleteService {
    /// Soft-delete an entity by setting `deleted_at = NOW()`.
    /// Table name is validated against a whitelist to prevent SQL injection.
    pub async fn soft_delete(pool: &DbPool, table: &str, id: u64) -> Result<(), AppError> {
        let mut conn = pool.acquire().await?;
        Self::soft_delete_in(&mut conn, table, id).await
    }

    /// [`Self::soft_delete`] on the given connection, so a caller can run
    /// it inside its own transaction (story 13-8: the title delete).
    pub async fn soft_delete_in(
        conn: &mut sqlx::MySqlConnection,
        table: &str,
        id: u64,
    ) -> Result<(), AppError> {
        if !ALLOWED_TABLES.contains(&table) {
            return Err(AppError::BadRequest(format!(
                "Invalid entity type: {table}"
            )));
        }

        let query_str = format!(
            "UPDATE {} SET deleted_at = NOW() WHERE id = ? AND deleted_at IS NULL",
            table
        );

        let result = sqlx::query(sqlx::AssertSqlSafe(query_str)).bind(id).execute(&mut *conn).await?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound(
                rust_i18n::t!("error.not_found", locale = crate::i18n::current_locale()).to_string(),
            ));
        }

        tracing::info!(table = %table, id = id, "Entity soft-deleted");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allowed_tables() {
        assert!(ALLOWED_TABLES.contains(&"titles"));
        assert!(ALLOWED_TABLES.contains(&"volumes"));
        assert!(ALLOWED_TABLES.contains(&"contributors"));
        assert!(ALLOWED_TABLES.contains(&"storage_locations"));
        assert!(ALLOWED_TABLES.contains(&"borrowers"));
        assert!(ALLOWED_TABLES.contains(&"series"));
        // Issue #69 — deactivated users are soft-deleted into Trash.
        assert!(ALLOWED_TABLES.contains(&"users"));
        // Story 15-2 — trashed MCP skills.
        assert!(ALLOWED_TABLES.contains(&"mcp_skills"));
    }

    #[test]
    fn test_disallowed_table_rejected() {
        // Cannot test async without DB, but verify the whitelist check logic.
        // Both `sessions` and `settings` are deliberately out — sessions are
        // hard-deleted in the deactivate flow, and `settings` is a K/V row
        // not an entity row.
        assert!(!ALLOWED_TABLES.contains(&"sessions"));
        assert!(!ALLOWED_TABLES.contains(&"settings"));
        assert!(!ALLOWED_TABLES.contains(&"DROP TABLE titles; --"));
    }

    #[test]
    fn test_sql_injection_in_table_name() {
        // Verify injection attempts fail whitelist
        assert!(!ALLOWED_TABLES.contains(&"titles; DROP TABLE users"));
        assert!(!ALLOWED_TABLES.contains(&"' OR 1=1 --"));
    }
}
