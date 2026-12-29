use serde::{Deserialize, Serialize};
use sqlx::{MySqlConnection, Row};

use crate::db::DbPool;
use crate::error::AppError;
use crate::utils::like_contains_pattern;

// ─── Contributor model ────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContributorModel {
    pub id: u64,
    pub name: String,
    pub biography: Option<String>,
    pub version: i32,
}

impl std::fmt::Display for ContributorModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

impl ContributorModel {
    /// Names of the live contributors among `ids`.
    pub async fn live_names_in(
        conn: &mut MySqlConnection,
        ids: &[u64],
    ) -> Result<std::collections::HashMap<u64, String>, AppError> {
        if ids.is_empty() {
            return Ok(Default::default());
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!("SELECT id, name FROM contributors WHERE id IN ({placeholders}) AND deleted_at IS NULL");
        let mut q = sqlx::query_as::<_, (u64, String)>(sqlx::AssertSqlSafe(sql));
        for id in ids {
            q = q.bind(id);
        }
        Ok(q.fetch_all(conn).await?.into_iter().collect())
    }

    pub async fn find_by_id(pool: &DbPool, id: u64) -> Result<Option<ContributorModel>, AppError> {
        tracing::debug!(id = id, "Looking up contributor by ID");

        let row = sqlx::query(
            "SELECT id, name, biography, version FROM contributors WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;

        match row {
            Some(r) => Ok(Some(ContributorModel {
                id: r.try_get("id")?,
                name: r.try_get("name")?,
                biography: r.try_get("biography")?,
                version: r.try_get("version")?,
            })),
            None => Ok(None),
        }
    }

    pub async fn find_by_name_exact(
        pool: &DbPool,
        name: &str,
    ) -> Result<Option<ContributorModel>, AppError> {
        let mut conn = pool.acquire().await?;
        Self::find_by_name_exact_in(&mut conn, name).await
    }

    /// [`Self::find_by_name_exact`] on the given connection (story 11-18:
    /// inside a proposal acceptance). The comparison uses the column's
    /// collation (case- and accent-insensitive); the oldest match wins.
    pub async fn find_by_name_exact_in(
        conn: &mut MySqlConnection,
        name: &str,
    ) -> Result<Option<ContributorModel>, AppError> {
        let row = sqlx::query(
            "SELECT id, name, biography, version FROM contributors \
             WHERE name = ? AND deleted_at IS NULL ORDER BY id LIMIT 1",
        )
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;

        match row {
            Some(r) => Ok(Some(ContributorModel {
                id: r.try_get("id")?,
                name: r.try_get("name")?,
                biography: r.try_get("biography")?,
                version: r.try_get("version")?,
            })),
            None => Ok(None),
        }
    }

    /// Story 19-3 (#541, D5) — the live contributor named `name` (column
    /// collation, as [`Self::find_by_name_exact_in`]), created when there is
    /// none. Race-free through `uq_contributors_live_name`: a concurrent
    /// insert of the same name waits for the winner's uncommitted key, then
    /// resolves to it (`ON DUPLICATE KEY UPDATE id = LAST_INSERT_ID(id)`
    /// touches no column, so `updated_at` / `version` do not move), or
    /// inserts if the winner rolled back. The row is then read by primary
    /// key under a share lock: a current read, so inside a transaction whose
    /// snapshot predates the winner's commit it still finds the row (one
    /// table, one primary key — Rule #22). `name` is already validated and
    /// trimmed by the caller.
    pub async fn find_or_create_in(
        conn: &mut MySqlConnection,
        name: &str,
    ) -> Result<ContributorModel, AppError> {
        // Story 22-4 (#722 item 2): the plain name read may see a contributor
        // trashed meanwhile (an older snapshot, a delete racing it): re-read
        // it by primary key, share-locked, and create when it is gone.
        // The re-read checks the name too: a contributor renamed meanwhile
        // is not this name's.
        if let Some(existing) = Self::find_by_name_exact_in(conn, name).await?
            && let Some(live) = Self::live_locked_in(conn, existing.id, Some(name)).await?
        {
            return Ok(live);
        }

        // Story 22-4 (review): on an autocommit connection the row the
        // upsert matched may be trashed before the read below; it then left
        // the live-name key, so a second upsert creates the name.
        for _ in 0..2 {
            let done = sqlx::query(
                "INSERT INTO contributors (name) VALUES (?) \
                 ON DUPLICATE KEY UPDATE id = LAST_INSERT_ID(id)",
            )
            .bind(name)
            .execute(&mut *conn)
            .await?;
            let id = done.last_insert_id();
            tracing::debug!(name = %name, id, "Contributor found or created");
            if let Some(live) = Self::live_locked_in(conn, id, None).await? {
                return Ok(live);
            }
        }
        Err(AppError::Internal(format!(
            "contributor {name:?} vanished twice after find-or-create"
        )))
    }

    /// The live contributor `id` (still named `name` when given, column
    /// collation), share-locked by primary key (Rule #22).
    pub(crate) async fn live_locked_in(
        conn: &mut MySqlConnection,
        id: u64,
        name: Option<&str>,
    ) -> Result<Option<ContributorModel>, AppError> {
        let row = sqlx::query(
            "SELECT id, name, biography, version FROM contributors \
             WHERE id = ? AND deleted_at IS NULL AND (? IS NULL OR name = ?) \
             LOCK IN SHARE MODE",
        )
        .bind(id)
        .bind(name)
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        match row {
            Some(row) => Ok(Some(ContributorModel {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                biography: row.try_get("biography")?,
                version: row.try_get("version")?,
            })),
            None => Ok(None),
        }
    }

    pub async fn search_by_name(
        pool: &DbPool,
        query: &str,
        limit: u32,
    ) -> Result<Vec<ContributorModel>, AppError> {
        tracing::debug!(query = %query, "Searching contributors by name");

        let pattern = like_contains_pattern(query);
        let rows: Vec<(u64, String, Option<String>, i32)> = sqlx::query_as(
            "SELECT id, name, biography, version FROM contributors WHERE name LIKE ? AND deleted_at IS NULL ORDER BY name LIMIT ?",
        )
        .bind(&pattern)
        .bind(limit)
        .fetch_all(pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|(id, name, biography, version)| ContributorModel {
                id,
                name,
                biography,
                version,
            })
            .collect())
    }

    /// Story 11-7 — one page of live contributors whose name contains
    /// `query` (all of them when `query` is empty), sorted by name, each
    /// with the number of live titles it is attached to (any role,
    /// counted once). Page size `DEFAULT_PAGE_SIZE`.
    pub async fn search_paged(
        pool: &DbPool,
        query: &str,
        page: u32,
    ) -> Result<crate::models::PaginatedList<ContributorSearchRow>, AppError> {
        use crate::models::DEFAULT_PAGE_SIZE;

        let pattern = like_contains_pattern(query.trim());
        let offset = page.saturating_sub(1).saturating_mul(DEFAULT_PAGE_SIZE);

        let (total,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM contributors WHERE name LIKE ? AND deleted_at IS NULL",
        )
        .bind(&pattern)
        .fetch_one(pool)
        .await?;

        let rows: Vec<(u64, String, i64)> = sqlx::query_as(
            r#"SELECT c.id, c.name, COUNT(DISTINCT t.id) AS title_count
               FROM contributors c
               LEFT JOIN title_contributors tc
                 ON tc.contributor_id = c.id AND tc.deleted_at IS NULL
               LEFT JOIN titles t
                 ON t.id = tc.title_id AND t.deleted_at IS NULL
               WHERE c.name LIKE ? AND c.deleted_at IS NULL
               GROUP BY c.id, c.name
               ORDER BY c.name ASC, c.id ASC
               LIMIT ? OFFSET ?"#,
        )
        .bind(&pattern)
        .bind(DEFAULT_PAGE_SIZE)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        let items = rows
            .into_iter()
            .map(|(id, name, title_count)| ContributorSearchRow {
                id,
                name,
                title_count: u64::try_from(title_count).unwrap_or(0),
            })
            .collect();
        Ok(crate::models::PaginatedList::new(
            items,
            page,
            u64::try_from(total).unwrap_or(0),
            None,
            None,
            None,
        ))
    }

    /// Rename / re-describe a live contributor.
    ///
    /// Story 19-3 (D6): a name another live contributor holds is refused
    /// (`uq_contributors_live_name`, error 1062) → `Ok(NameTaken)`. A rename
    /// that changes the name (column collation) also resets
    /// `legacy_duplicate_slot` to 0 — assigned before `name`, since MariaDB
    /// evaluates a single-table `SET` left to right — so a legacy duplicate
    /// cannot be renamed onto a live name unrefused; a case-only fix keeps
    /// its slot.
    pub async fn update(
        pool: &DbPool,
        id: u64,
        name: &str,
        biography: Option<&str>,
    ) -> Result<ContributorUpdate, AppError> {
        let mut conn = pool.acquire().await?;
        Self::update_in(&mut conn, id, name, biography).await
    }

    /// [`Self::update`] on the given connection (story 23-4). Bumps the
    /// version: a merge page shown before the change is refused.
    pub async fn update_in(
        conn: &mut MySqlConnection,
        id: u64,
        name: &str,
        biography: Option<&str>,
    ) -> Result<ContributorUpdate, AppError> {
        tracing::info!(id = id, name = %name, "Updating contributor");

        let result = sqlx::query(
            "UPDATE contributors \
             SET legacy_duplicate_slot = IF(name = ?, legacy_duplicate_slot, 0), \
                 name = ?, biography = ?, version = version + 1 \
             WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(name)
        .bind(name)
        .bind(biography)
        .bind(id)
        .execute(&mut *conn)
        .await;

        match result {
            Ok(done) if done.rows_affected() == 0 => Ok(ContributorUpdate::NotFound),
            Ok(_) => Ok(ContributorUpdate::Updated),
            Err(e) if crate::db::is_duplicate_entry(&e) => Ok(ContributorUpdate::NameTaken),
            Err(e) => Err(e.into()),
        }
    }

    pub async fn count_title_associations_in(conn: &mut sqlx::MySqlConnection, id: u64) -> Result<u64, AppError> {
        let row: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM title_contributors WHERE contributor_id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;

        Ok(row.0 as u64)
    }

    /// Load a contributor with all their title associations (for contributor detail page).
    pub async fn find_by_id_with_titles(
        pool: &DbPool,
        id: u64,
    ) -> Result<Option<(ContributorModel, Vec<ContributorTitleRow>)>, AppError> {
        let contributor = ContributorModel::find_by_id(pool, id).await?;
        match contributor {
            Some(c) => {
                let rows: Vec<(u64, String, String, String)> = sqlx::query_as(
                    r#"SELECT t.id, t.title, t.media_type, cr.name
                       FROM title_contributors tc
                       JOIN titles t ON tc.title_id = t.id
                       JOIN contributor_roles cr ON tc.role_id = cr.id
                       WHERE tc.contributor_id = ?
                         AND tc.deleted_at IS NULL
                         AND t.deleted_at IS NULL
                         AND cr.deleted_at IS NULL
                       ORDER BY t.title ASC"#,
                )
                .bind(id)
                .fetch_all(pool)
                .await?;

                let titles = rows
                    .into_iter()
                    .map(
                        |(title_id, title, media_type, role_name)| ContributorTitleRow {
                            title_id,
                            title,
                            media_type,
                            role_name,
                        },
                    )
                    .collect();

                Ok(Some((c, titles)))
            }
            None => Ok(None),
        }
    }
}

/// What [`ContributorModel::update`] did (story 19-3, D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContributorUpdate {
    Updated,
    /// No live contributor has this id.
    NotFound,
    /// Another live contributor already has this name.
    NameTaken,
}

/// Row returned from contributor detail page query (title + role).
#[derive(Debug, Clone)]
pub struct ContributorTitleRow {
    pub title_id: u64,
    pub title: String,
    pub media_type: String,
    pub role_name: String,
}

/// Story 11-7 — one row of [`ContributorModel::search_paged`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContributorSearchRow {
    pub id: u64,
    pub name: String,
    /// Live titles this contributor is attached to (any role).
    pub title_count: u64,
}

// ─── Title-contributor junction ───────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TitleContributorModel {
    pub id: u64,
    pub title_id: u64,
    pub contributor_id: u64,
    pub role_id: u64,
    pub contributor_name: String,
    pub role_name: String,
}

impl TitleContributorModel {
    pub async fn find_by_title(
        pool: &DbPool,
        title_id: u64,
    ) -> Result<Vec<TitleContributorModel>, AppError> {
        tracing::debug!(title_id = title_id, "Finding contributors for title");

        let rows: Vec<(u64, u64, u64, u64, String, String)> = sqlx::query_as(
            r#"SELECT tc.id, tc.title_id, tc.contributor_id, tc.role_id, c.name, cr.name
               FROM title_contributors tc
               JOIN contributors c ON tc.contributor_id = c.id
               JOIN contributor_roles cr ON tc.role_id = cr.id
               WHERE tc.title_id = ?
                 AND tc.deleted_at IS NULL
                 AND c.deleted_at IS NULL
                 AND cr.deleted_at IS NULL
               ORDER BY tc.id ASC"#,
        )
        .bind(title_id)
        .fetch_all(pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(
                |(id, title_id, contributor_id, role_id, contributor_name, role_name)| {
                    TitleContributorModel {
                        id,
                        title_id,
                        contributor_id,
                        role_id,
                        contributor_name,
                        role_name,
                    }
                },
            )
            .collect())
    }

    pub async fn add_to_title(
        pool: &DbPool,
        title_id: u64,
        contributor_id: u64,
        role_id: u64,
    ) -> Result<(), AppError> {
        let mut conn = pool.acquire().await?;
        Self::add_to_title_in(&mut conn, title_id, contributor_id, role_id).await
    }

    /// [`Self::add_to_title`] on the given connection. A junction row
    /// soft-deleted earlier (the contributor was removed from the title)
    /// is reactivated rather than inserted: the unique key
    /// `uq_title_contributor_role` ignores `deleted_at`, so an INSERT
    /// would collide with it (#531). A live row still answers
    /// `DUPLICATE_CONTRIBUTOR_ROLE`.
    pub async fn add_to_title_in(
        conn: &mut MySqlConnection,
        title_id: u64,
        contributor_id: u64,
        role_id: u64,
    ) -> Result<(), AppError> {
        tracing::info!(
            title_id = title_id,
            contributor_id = contributor_id,
            role_id = role_id,
            "Adding contributor to title"
        );

        // Story 23-4: the insert goes first. An update of a credit that does
        // not exist would lock the gap where it belongs, and two adds side by
        // side would deadlock on their inserts.
        let result = sqlx::query(
            "INSERT INTO title_contributors (title_id, contributor_id, role_id) VALUES (?, ?, ?)",
        )
        .bind(title_id)
        .bind(contributor_id)
        .bind(role_id)
        .execute(&mut *conn)
        .await;

        match result {
            Ok(_) => Ok(()),
            Err(e) => {
                // Story 22-4: only this credit's key (the acceptance reads
                // the code as "already present").
                if duplicate_on(&e, "uq_title_contributor_role") {
                    // The credit exists: live, or removed and made live again.
                    let reactivated = sqlx::query(
                        "UPDATE title_contributors SET deleted_at = NULL, version = version + 1 \
                         WHERE title_id = ? AND contributor_id = ? AND role_id = ? \
                         AND deleted_at IS NOT NULL",
                    )
                    .bind(title_id)
                    .bind(contributor_id)
                    .bind(role_id)
                    .execute(&mut *conn)
                    .await?
                    .rows_affected();
                    if reactivated == 0 {
                        return Err(AppError::BadRequest("DUPLICATE_CONTRIBUTOR_ROLE".to_string()));
                    }
                    tracing::info!(title_id, contributor_id, role_id, "Removed contributor credit reactivated");
                    Ok(())
                } else {
                    Err(AppError::from(e))
                }
            }
        }
    }

    /// Story 11-18 — the live `(contributor_id, role_id)` credits of a
    /// title, read `FOR UPDATE` over every junction row of the title
    /// (removed ones included): the next-key locks on
    /// `idx_title_contributors_title` keep a concurrent add for this title
    /// out until the caller's transaction ends.
    pub async fn lock_credits_in(
        conn: &mut MySqlConnection,
        title_id: u64,
    ) -> Result<Vec<(u64, u64)>, AppError> {
        let rows: Vec<(u64, u64, i64)> = sqlx::query_as(
            "SELECT contributor_id, role_id, CAST(deleted_at IS NULL AS SIGNED) \
             FROM title_contributors WHERE title_id = ? FOR UPDATE",
        )
        .bind(title_id)
        .fetch_all(&mut *conn)
        .await?;
        Ok(rows
            .into_iter()
            .filter(|(_, _, live)| *live != 0)
            .map(|(c, r, _)| (c, r))
            .collect())
    }

    pub async fn remove_from_title(pool: &DbPool, id: u64) -> Result<(), AppError> {
        tracing::info!(
            junction_id = id,
            "Removing contributor from title (soft delete)"
        );

        sqlx::query(
            "UPDATE title_contributors SET deleted_at = NOW() WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .execute(pool)
        .await?;

        Ok(())
    }

    pub async fn get_primary_contributor(
        pool: &DbPool,
        title_id: u64,
    ) -> Result<Option<String>, AppError> {
        let row: Option<(String,)> = sqlx::query_as(
            r#"SELECT c.name FROM title_contributors tc
               JOIN contributors c ON tc.contributor_id = c.id
               JOIN contributor_roles cr ON tc.role_id = cr.id
               WHERE tc.title_id = ? AND tc.deleted_at IS NULL AND c.deleted_at IS NULL AND cr.deleted_at IS NULL
               ORDER BY CASE WHEN cr.is_primary THEN 0 ELSE 1 END, tc.id ASC
               LIMIT 1"#,
        )
        .bind(title_id)
        .fetch_optional(pool)
        .await?;

        Ok(row.map(|r| r.0))
    }
}

// ─── Contributor role helper ──────────────────────────────────────
//
// Story 8-4: extracted to `crate::models::contributor_role`. Re-exported
// here so the legacy import paths in `services/contributor.rs` and
// `routes/catalog.rs` (which load the model alongside `ContributorModel`)
// keep compiling without churn.
pub use crate::models::contributor_role::ContributorRoleModel;

/// A duplicate-key error (1062) on the unique key `key`.
fn duplicate_on(e: &sqlx::Error, key: &str) -> bool {
    crate::db::is_duplicate_entry(e) && e.to_string().contains(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_contains_pattern_escapes_metacharacters() {
        assert_eq!(like_contains_pattern("Camus"), "%Camus%");
        assert_eq!(like_contains_pattern(""), "%%");
        assert_eq!(like_contains_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
    }

    #[test]
    fn test_contributor_model_display() {
        let c = ContributorModel {
            id: 1,
            name: "Albert Camus".to_string(),
            biography: Some("French author".to_string()),
            version: 1,
        };
        assert_eq!(c.to_string(), "Albert Camus");
    }

    #[test]
    fn test_contributor_model_no_biography() {
        let c = ContributorModel {
            id: 2,
            name: "Unknown".to_string(),
            biography: None,
            version: 1,
        };
        assert_eq!(c.name, "Unknown");
        assert!(c.biography.is_none());
    }

    #[test]
    fn test_title_contributor_model_construction() {
        let tc = TitleContributorModel {
            id: 1,
            title_id: 42,
            contributor_id: 10,
            role_id: 1,
            contributor_name: "Albert Camus".to_string(),
            role_name: "Auteur".to_string(),
        };
        assert_eq!(tc.contributor_name, "Albert Camus");
        assert_eq!(tc.role_name, "Auteur");
        assert_eq!(tc.title_id, 42);
    }
}
