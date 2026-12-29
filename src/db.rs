use std::time::Duration;

use sqlx::Executor;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions};

/// Type alias for the database connection pool.
pub type DbPool = MySqlPool;

/// Story 19-8 (T3) — the one migrator of the binary: boot runs it, and a
/// restore runs it after loading a backup (an older backup is brought up to
/// date). Its versions also tell a restore which backup levels it knows.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// The newest migration this binary knows.
pub fn newest_known_migration() -> Option<i64> {
    MIGRATOR.iter().filter(|m| !m.migration_type.is_down_migration()).map(|m| m.version).max()
}

/// Whether `version` is a migration of this binary.
pub fn is_known_migration(version: i64) -> bool {
    MIGRATOR
        .iter()
        .any(|m| m.version == version && !m.migration_type.is_down_migration())
}

/// Story 17-6 review — a duplicate entry exactly (MySQL error 1062), not
/// the whole 23000 class (foreign key, NOT NULL, CHECK…). Shared since
/// story 19-3 (contributor names).
pub fn is_duplicate_entry(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .and_then(|db| db.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>())
        .is_some_and(|db| db.number() == 1062)
}

/// What a log may say of an error met while loading stored data (story
/// 23-14): the server's own text quotes values, so only its number and
/// SQLSTATE are given.
pub fn error_without_values(err: &sqlx::Error) -> String {
    let Some(db) = err.as_database_error() else {
        return err.to_string();
    };
    let number = db.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>().map(|e| e.number());
    format!("server error {} ({})", number.unwrap_or_default(), db.code().unwrap_or_default())
}

/// The connection collation sqlx set by itself before 0.9; now the server
/// would choose (`utf8mb4_general_ci` on MariaDB), which compares some
/// letters differently (`ß` / `ss`, `œ` / `oe`).
const CONNECTION_COLLATION: &str = "utf8mb4_unicode_ci";

/// `database_url` as connection options; a `collation` or another `charset` it
/// names is kept. `#[sqlx::test]` pools do not come through here: they have the
/// server's default collation.
fn connect_options(database_url: &str) -> Result<MySqlConnectOptions, sqlx::Error> {
    let options: MySqlConnectOptions = database_url.parse()?;
    Ok(if options.get_collation().is_some() || options.get_charset() != "utf8mb4" {
        options
    } else {
        options.collation(CONNECTION_COLLATION)
    })
}

/// Create a database connection pool from the given URL.
/// The URL must include `?charset=utf8mb4` for proper Unicode support.
///
/// R3-N15: every new connection runs `SET time_zone = '+00:00'` so the
/// session's interpretation of `NOW()` and `TIMESTAMP` reads matches the
/// `chrono::Utc::now().naive_utc()` baseline used by application code
/// (notably the auto-purge `NOW() - INTERVAL 30 DAY` filter and the trash
/// panel's `days_remaining` calculation). Without this hook, a server
/// configured with a non-UTC `default-time-zone` would let `deleted_at`
/// reads and Rust-side comparisons drift by the local offset.
pub async fn create_pool(database_url: &str) -> Result<DbPool, sqlx::Error> {
    let options = connect_options(database_url)?;
    MySqlPoolOptions::new()
        // Fix #312: bump max connections from sqlx default 10 → 20.
        // The default was too tight for the realistic shape of this app:
        // HTTP request handlers + 3 always-on background tasks
        // (anonymous_session_purge, auto_purge_scheduler,
        // provider_health) + occasional bursts of per-title DB hits
        // during the admin bulk-cover-refetch loop + concurrent admin
        // UI HTMX polling on the progress indicator. On the user's prod
        // NAS, one title in a 64-title bulk-refetch saw a 30 s pool
        // acquire timeout (= sqlx default) — the wait happened with no
        // single hot-spot holding connections; it was the sum of all
        // sources pinging the pool simultaneously. 20 is a conservative
        // headroom that handles single-tenant household / small-
        // association load without rebooting the question every release.
        // The matching MariaDB-side floor is `max_connections=151` in
        // MariaDB 10.x default, well above our ceiling.
        .max_connections(20)
        // #21 (DB hardening): make the acquire + idle timeouts explicit
        // rather than silently inheriting sqlx defaults, so the pool's
        // failure and recycling behaviour is documented at the call site.
        //   * acquire_timeout(30s): a handler waiting on a saturated pool
        //     fails fast with a clear pool-timeout error instead of hanging
        //     the request indefinitely. 30s deliberately matches the prior
        //     sqlx default, so fix #312's max_connections bump stays the
        //     load lever — this change is documentation, not a tuning shift.
        //   * idle_timeout(10min): a NAS that idles overnight reclaims idle
        //     connections instead of holding 20 handles open against a
        //     MariaDB that may itself drop them (its own `wait_timeout`),
        //     which would otherwise surface as a stale-connection error on
        //     the next request after a quiet period.
        .acquire_timeout(Duration::from_secs(30))
        .idle_timeout(Duration::from_secs(600))
        .after_connect(|conn, _meta| {
            Box::pin(async move {
                conn.execute("SET time_zone = '+00:00'").await?;
                Ok(())
            })
        })
        .connect_with(options)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_migrator_knows_its_newest_level() {
        let newest = newest_known_migration().expect("migrations are embedded");
        assert!(is_known_migration(newest));
        assert!(!is_known_migration(newest + 1));
        assert!(newest >= 20261126100000, "{newest}");
    }

    #[test]
    fn the_connection_collation_is_ours_unless_the_url_names_one() {
        let of = |url: &str| connect_options(url).unwrap().get_collation().map(str::to_string);
        assert_eq!(of("mysql://u:p@db/x").as_deref(), Some("utf8mb4_unicode_ci"));
        assert_eq!(of("mysql://u:p@db/x?charset=utf8mb4").as_deref(), Some("utf8mb4_unicode_ci"));
        assert_eq!(of("mysql://u:p@db/x?collation=utf8mb4_bin").as_deref(), Some("utf8mb4_bin"));
        assert_eq!(of("mysql://u:p@db/x?charset=latin1"), None);
    }

    /// What the pool really sets on its connections.
    #[sqlx::test(migrations = false)]
    async fn a_pool_connection_compares_as_before(pool: DbPool) {
        let (name,): (String,) = sqlx::query_as("SELECT DATABASE()").fetch_one(&pool).await.unwrap();
        let mut url = std::env::var("DATABASE_URL").unwrap();
        url.truncate(url.rfind('/').unwrap() + 1);
        let ours = create_pool(&format!("{url}{name}")).await.unwrap();
        let (collation, zone): (String, String) =
            sqlx::query_as("SELECT @@collation_connection, @@time_zone").fetch_one(&ours).await.unwrap();
        assert_eq!((collation.as_str(), zone.as_str()), ("utf8mb4_unicode_ci", "+00:00"));
        ours.close().await;
    }

    #[tokio::test]
    async fn test_create_pool_with_invalid_url_returns_error() {
        let result = create_pool("mysql://invalid:invalid@localhost:99999/nonexistent").await;
        assert!(result.is_err());
    }

    /// R3-N15 smoke: confirm the wrapped `create_pool` still reports an
    /// error on an unreachable host. The `after_connect` hook only runs
    /// AFTER the TCP handshake succeeds, so this exercises the same
    /// "fail before hook" path as the original `MySqlPool::connect`.
    #[tokio::test]
    async fn test_create_pool_after_connect_hook_does_not_break_error_path() {
        let result = create_pool("mysql://invalid:invalid@127.0.0.1:1/nonexistent").await;
        assert!(result.is_err());
    }
}
