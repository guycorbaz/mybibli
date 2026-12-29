//! CR #443 — management labels applied to titles and volumes.
//!
//! Follows the story 8-4 reference-data shape (list / find / create / rename /
//! soft-delete / usage-count, transparent reactivation on name reuse) with one
//! structural difference that runs through every method here: a label is
//! many-to-many over TWO entity kinds from one shared vocabulary.
//!
//! The consequence worth stating up front, because getting it wrong is silent:
//! **usage is the sum of both join tables**. A label attached only to volumes
//! must still refuse deletion. A count that looked at `title_labels` alone
//! would happily delete a label a librarian is actively using on their shelves.

use sqlx::Row;

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::{
    CONFLICT_NAME_TAKEN, CreateOutcome, DEFAULT_PAGE_SIZE, DeleteOutcome, PaginatedList,
};
use crate::services::locking::check_update_result;

#[derive(Debug, Clone)]
pub struct LabelModel {
    pub id: u64,
    pub name: String,
    pub color: Option<String>,
    pub version: i32,
}

/// Usage of one label, split by entity kind.
///
/// Kept split rather than summed because the two numbers answer different
/// questions: the total gates deletion, while the breakdown is what the
/// `/labels` page shows ("À vérifier — 3 titres, 7 volumes"). Summing early
/// would force the page to query again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LabelUsage {
    pub titles: i64,
    pub volumes: i64,
}

impl LabelUsage {
    pub fn total(&self) -> i64 {
        self.titles + self.volumes
    }

    pub fn is_unused(&self) -> bool {
        self.total() == 0
    }
}

impl std::fmt::Display for LabelModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

impl LabelModel {
    fn from_row(r: &sqlx::mysql::MySqlRow) -> Result<LabelModel, AppError> {
        Ok(LabelModel {
            id: r.try_get("id")?,
            name: r.try_get("name")?,
            color: r.try_get("color")?,
            version: r.try_get("version")?,
        })
    }

    pub async fn list_all(pool: &DbPool) -> Result<Vec<LabelModel>, AppError> {
        let mut conn = pool.acquire().await?;
        Self::list_all_in(&mut conn).await
    }

    /// Story 13-9 — [`Self::list_all`] on the caller's connection.
    pub async fn list_all_in(
        conn: &mut sqlx::MySqlConnection,
    ) -> Result<Vec<LabelModel>, AppError> {
        let rows = sqlx::query(
            "SELECT id, name, color, version FROM labels WHERE deleted_at IS NULL ORDER BY name",
        )
        .fetch_all(&mut *conn)
        .await?;
        rows.iter().map(Self::from_row).collect()
    }

    pub async fn find_by_id(pool: &DbPool, id: u64) -> Result<Option<LabelModel>, AppError> {
        let row = sqlx::query(
            "SELECT id, name, color, version FROM labels WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;
        match row {
            Some(r) => Ok(Some(Self::from_row(&r)?)),
            None => Ok(None),
        }
    }

    /// Insert a label. On UNIQUE collision with a soft-deleted row, reactivate
    /// it and report `Reactivated` — same contract as the other four
    /// taxonomies, so an admin who re-creates a deleted label gets it back
    /// rather than an error they cannot act on.
    pub async fn create(
        pool: &DbPool,
        name: &str,
        color: Option<&str>,
    ) -> Result<CreateOutcome, AppError> {
        match sqlx::query("INSERT INTO labels (name, color) VALUES (?, ?)")
            .bind(name)
            .bind(color)
            .execute(pool)
            .await
        {
            Ok(res) => Ok(CreateOutcome::Created(res.last_insert_id())),
            Err(sqlx::Error::Database(db_err)) if db_err.code().as_deref() == Some("23000") => {
                let existing: Option<(u64, i32)> = sqlx::query_as(
                    "SELECT id, version FROM labels WHERE name = ? AND deleted_at IS NOT NULL LIMIT 1",
                )
                .bind(name)
                .fetch_optional(pool)
                .await?;

                match existing {
                    Some((id, version)) => {
                        // Restore the colour too: reactivating with the old
                        // colour would silently ignore what the admin just
                        // typed in the create form.
                        let res = sqlx::query(
                            "UPDATE labels SET deleted_at = NULL, color = ?, version = version + 1 \
                             WHERE id = ? AND version = ?",
                        )
                        .bind(color)
                        .bind(id)
                        .bind(version)
                        .execute(pool)
                        .await?;
                        if res.rows_affected() == 1 {
                            Ok(CreateOutcome::Reactivated(id))
                        } else {
                            Err(AppError::Conflict(CONFLICT_NAME_TAKEN.to_string()))
                        }
                    }
                    None => Err(AppError::Conflict(CONFLICT_NAME_TAKEN.to_string())),
                }
            }
            Err(other) => Err(AppError::from(other)),
        }
    }

    pub async fn rename(
        pool: &DbPool,
        id: u64,
        version: i32,
        new_name: &str,
        new_color: Option<&str>,
    ) -> Result<(), AppError> {
        let res = sqlx::query(
            "UPDATE labels SET name = ?, color = ?, version = version + 1 \
             WHERE id = ? AND version = ? AND deleted_at IS NULL",
        )
        .bind(new_name)
        .bind(new_color)
        .bind(id)
        .bind(version)
        .execute(pool)
        .await
        .map_err(|err| match &err {
            sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23000") => {
                AppError::Conflict(CONFLICT_NAME_TAKEN.to_string())
            }
            _ => AppError::from(err),
        })?;
        check_update_result(res.rows_affected(), "label")
    }

    /// Usage across BOTH join tables. Soft-deleted links and soft-deleted
    /// parents do not count: a label attached only to trashed titles is free
    /// to delete, matching story 8-4 AC#4 for the other taxonomies.
    pub async fn count_usage(pool: &DbPool, id: u64) -> Result<LabelUsage, AppError> {
        let titles: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM title_labels tl \
             JOIN titles t ON t.id = tl.title_id AND t.deleted_at IS NULL \
             WHERE tl.label_id = ? AND tl.deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;

        let volumes: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM volume_labels vl \
             JOIN volumes v ON v.id = vl.volume_id AND v.deleted_at IS NULL \
             WHERE vl.label_id = ? AND vl.deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;

        Ok(LabelUsage {
            titles: titles.0,
            volumes: volumes.0,
        })
    }

    /// Atomic count-and-delete, mirroring `GenreModel::delete_if_unused`:
    /// `SELECT … FOR UPDATE` locks the label row so a concurrent attach blocks
    /// on the FK lookup until commit, closing the TOCTOU window a
    /// count-then-delete pair would leave open. Both join tables are counted
    /// inside the same transaction.
    pub async fn delete_if_unused(
        pool: &DbPool,
        id: u64,
        version: i32,
    ) -> Result<DeleteOutcome, AppError> {
        let mut tx = pool.begin().await?;

        let locked = sqlx::query(
            "SELECT id FROM labels WHERE id = ? AND version = ? AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(id)
        .bind(version)
        .fetch_optional(&mut *tx)
        .await?;
        if locked.is_none() {
            tx.rollback().await?;
            return Err(AppError::Conflict(
                rust_i18n::t!("error.conflict", locale = crate::i18n::current_locale(), entity = "label").to_string(),
            ));
        }

        let titles: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM title_labels tl \
             JOIN titles t ON t.id = tl.title_id AND t.deleted_at IS NULL \
             WHERE tl.label_id = ? AND tl.deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        let volumes: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM volume_labels vl \
             JOIN volumes v ON v.id = vl.volume_id AND v.deleted_at IS NULL \
             WHERE vl.label_id = ? AND vl.deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

        let usage = LabelUsage {
            titles: titles.0,
            volumes: volumes.0,
        };
        if !usage.is_unused() {
            tx.rollback().await?;
            return Ok(DeleteOutcome::InUse(usage.total()));
        }

        let res = sqlx::query(
            "UPDATE labels SET deleted_at = NOW(), version = version + 1 \
             WHERE id = ? AND version = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .bind(version)
        .execute(&mut *tx)
        .await?;
        check_update_result(res.rows_affected(), "label")?;

        tx.commit().await?;
        Ok(DeleteOutcome::Deleted)
    }
}

/// Which entity a label is being attached to.
///
/// The two join tables are structurally identical, so the alternative was
/// four near-duplicate methods. This keeps one implementation and makes the
/// asymmetry impossible: every attach/detach/list path handles both kinds or
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelTarget {
    Title(u64),
    Volume(u64),
}

impl LabelTarget {
    fn table(self) -> &'static str {
        match self {
            LabelTarget::Title(_) => "title_labels",
            LabelTarget::Volume(_) => "volume_labels",
        }
    }

    fn fk_column(self) -> &'static str {
        match self {
            LabelTarget::Title(_) => "title_id",
            LabelTarget::Volume(_) => "volume_id",
        }
    }

    pub fn id(self) -> u64 {
        match self {
            LabelTarget::Title(id) | LabelTarget::Volume(id) => id,
        }
    }
}

impl LabelModel {
    /// Attach a label, or bring back a previously detached link.
    ///
    /// Detaching soft-deletes the row, and the composite UNIQUE covers
    /// soft-deleted rows too — so a plain INSERT on re-attach hits a
    /// constraint violation the user cannot act on ("already attached", when
    /// visibly it is not). Same reactivation contract as `create`.
    ///
    /// Idempotent on an already-live link: re-attaching what is already
    /// attached is a no-op rather than an error, because the UI can emit a
    /// duplicate request on a double click and the user's intent is satisfied
    /// either way.
    pub async fn attach(pool: &DbPool, target: LabelTarget, label_id: u64) -> Result<(), AppError> {
        let mut conn = pool.acquire().await?;
        Self::attach_in(&mut conn, target, label_id).await
    }

    /// Story 13-9 — [`Self::attach`] on the caller's connection (an
    /// accepted label proposal attaches inside its decision transaction).
    ///
    /// One upsert on the composite UNIQUE: a new link is inserted, a
    /// detached one brought back (`version` bumped), a live one left as
    /// it is. No read-then-write, so no locking read on the join table
    /// (lock-scope rule, epic 12 retro A1): a new link takes only an
    /// insert-intention lock, which never conflicts with another insert;
    /// bringing back (or finding) an existing link takes a next-key X lock
    /// on that one index record, so an insert into the gap just before it
    /// may wait briefly for the commit — a wait, never a deadlock (this
    /// transaction takes no further lock on the join table). An attach
    /// that raced in is simply absorbed.
    pub async fn attach_in(
        conn: &mut sqlx::MySqlConnection,
        target: LabelTarget,
        label_id: u64,
    ) -> Result<(), AppError> {
        let table = target.table();
        let fk = target.fk_column();
        // `version` is assigned before `deleted_at`: MariaDB evaluates the
        // assignments left to right, so it still sees the old `deleted_at`.
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {table} ({fk}, label_id) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE \
                 version = IF(deleted_at IS NULL, version, version + 1), \
                 deleted_at = NULL"
        )))
        .bind(target.id())
        .bind(label_id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Story 13-9 — a live label by id on the caller's connection. With
    /// `lock`, a share lock (`LOCK IN SHARE MODE`) keeps it from being
    /// renamed or deleted until the transaction ends.
    pub async fn find_by_id_in(
        conn: &mut sqlx::MySqlConnection,
        id: u64,
        lock: bool,
    ) -> Result<Option<LabelModel>, AppError> {
        let lock = if lock { " LOCK IN SHARE MODE" } else { "" };
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT id, name, color, version FROM labels WHERE id = ? AND deleted_at IS NULL{lock}"
        )))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        row.as_ref().map(Self::from_row).transpose()
    }

    /// Story 13-9 — the live label named exactly `name` (byte for byte:
    /// case and accents count), on the caller's connection. Plain read.
    pub async fn find_by_exact_name_in(
        conn: &mut sqlx::MySqlConnection,
        name: &str,
    ) -> Result<Option<LabelModel>, AppError> {
        let row = sqlx::query(
            "SELECT id, name, color, version FROM labels \
             WHERE CAST(name AS BINARY) = CAST(? AS BINARY) AND deleted_at IS NULL \
             ORDER BY id LIMIT 1",
        )
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        row.as_ref().map(Self::from_row).transpose()
    }

    /// Story 13-9 — whether `label_id` is live on `target` (plain read).
    pub async fn is_attached_in(
        conn: &mut sqlx::MySqlConnection,
        target: LabelTarget,
        label_id: u64,
    ) -> Result<bool, AppError> {
        let table = target.table();
        let fk = target.fk_column();
        let found: Option<u64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT id FROM {table} WHERE {fk} = ? AND label_id = ? AND deleted_at IS NULL LIMIT 1"
        )))
        .bind(target.id())
        .bind(label_id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found.is_some())
    }

    /// Story 13-9 — the live labels of each of `volume_ids` (alphabetical),
    /// in one query; volumes without a label are absent.
    pub async fn list_for_volumes(
        pool: &DbPool,
        volume_ids: &[u64],
    ) -> Result<std::collections::HashMap<u64, Vec<LabelModel>>, AppError> {
        let mut out: std::collections::HashMap<u64, Vec<LabelModel>> =
            std::collections::HashMap::new();
        if volume_ids.is_empty() {
            return Ok(out);
        }
        let placeholders = vec!["?"; volume_ids.len()].join(", ");
        let sql = format!(
            "SELECT vl.volume_id, l.id, l.name, l.color, l.version FROM volume_labels vl \
             JOIN labels l ON l.id = vl.label_id AND l.deleted_at IS NULL \
             WHERE vl.volume_id IN ({placeholders}) AND vl.deleted_at IS NULL \
             ORDER BY l.name"
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for id in volume_ids {
            q = q.bind(id);
        }
        for r in q.fetch_all(pool).await? {
            let volume_id: u64 = r.try_get("volume_id")?;
            out.entry(volume_id).or_default().push(Self::from_row(&r)?);
        }
        Ok(out)
    }

    /// Detach by soft-deleting the link. Silent when nothing was attached:
    /// the caller asked for the label to be gone, and it is.
    pub async fn detach(pool: &DbPool, target: LabelTarget, label_id: u64) -> Result<(), AppError> {
        let table = target.table();
        let fk = target.fk_column();
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {table} SET deleted_at = NOW(), version = version + 1 \
             WHERE {fk} = ? AND label_id = ? AND deleted_at IS NULL"
        )))
        .bind(target.id())
        .bind(label_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Labels currently on one entity, alphabetical.
    pub async fn list_for(pool: &DbPool, target: LabelTarget) -> Result<Vec<LabelModel>, AppError> {
        let table = target.table();
        let fk = target.fk_column();
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT l.id, l.name, l.color, l.version FROM {table} j \
             JOIN labels l ON l.id = j.label_id AND l.deleted_at IS NULL \
             WHERE j.{fk} = ? AND j.deleted_at IS NULL ORDER BY l.name"
        )))
        .bind(target.id())
        .fetch_all(pool)
        .await?;
        rows.iter().map(Self::from_row).collect()
    }
}

/// A title carrying a label, as the `/labels/{id}` page lists it.
#[derive(Debug, Clone)]
pub struct LabelledTitle {
    pub id: u64,
    pub title: String,
    pub contributor: Option<String>,
    pub genre: Option<String>,
    pub cover_image_url: Option<String>,
}

/// A volume carrying a label. Different columns from a title, which is why
/// the drill-down renders two sections rather than one merged table: a shared
/// table would either duplicate columns or flatten to their intersection.
#[derive(Debug, Clone)]
pub struct LabelledVolume {
    pub id: u64,
    pub code: String,
    pub title_id: u64,
    pub title: String,
    /// Story 13-6 — the full location path root → leaf.
    pub location: Option<String>,
    pub state: Option<String>,
}

impl LabelModel {
    /// The whole vocabulary with its usage, for the `/labels` index.
    ///
    /// One query per label would be N+1 on a page whose entire purpose is to
    /// show counts; both counts are aggregated in a single grouped query
    /// instead.
    pub async fn list_all_with_usage(
        pool: &DbPool,
    ) -> Result<Vec<(LabelModel, LabelUsage)>, AppError> {
        let rows = sqlx::query(
            "SELECT l.id, l.name, l.color, l.version, \
                    (SELECT COUNT(*) FROM title_labels tl \
                       JOIN titles t ON t.id = tl.title_id AND t.deleted_at IS NULL \
                      WHERE tl.label_id = l.id AND tl.deleted_at IS NULL) AS title_count, \
                    (SELECT COUNT(*) FROM volume_labels vl \
                       JOIN volumes v ON v.id = vl.volume_id AND v.deleted_at IS NULL \
                      WHERE vl.label_id = l.id AND vl.deleted_at IS NULL) AS volume_count \
             FROM labels l WHERE l.deleted_at IS NULL ORDER BY l.name",
        )
        .fetch_all(pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push((
                Self::from_row(r)?,
                LabelUsage {
                    titles: r.try_get("title_count")?,
                    volumes: r.try_get("volume_count")?,
                },
            ));
        }
        Ok(out)
    }

    /// Titles carrying a label, paginated independently of the volumes.
    pub async fn list_titles_for(
        pool: &DbPool,
        label_id: u64,
        page: u32,
    ) -> Result<PaginatedList<LabelledTitle>, AppError> {
        let offset = page.saturating_sub(1) * DEFAULT_PAGE_SIZE;
        let total: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM title_labels tl \
               JOIN titles t ON t.id = tl.title_id AND t.deleted_at IS NULL \
              WHERE tl.label_id = ? AND tl.deleted_at IS NULL",
        )
        .bind(label_id)
        .fetch_one(pool)
        .await?;

        let rows = sqlx::query(
            "SELECT t.id, t.title, t.cover_image_url, \
                    (SELECT g.name FROM genres g WHERE g.id = t.genre_id AND g.deleted_at IS NULL) AS genre, \
                    (SELECT c.name FROM title_contributors tc \
                       JOIN contributors c ON c.id = tc.contributor_id AND c.deleted_at IS NULL \
                       JOIN contributor_roles cr ON cr.id = tc.role_id AND cr.deleted_at IS NULL \
                      WHERE tc.title_id = t.id AND tc.deleted_at IS NULL AND cr.is_primary \
                      LIMIT 1) AS contributor \
             FROM title_labels tl \
               JOIN titles t ON t.id = tl.title_id AND t.deleted_at IS NULL \
             WHERE tl.label_id = ? AND tl.deleted_at IS NULL \
             ORDER BY t.title LIMIT ? OFFSET ?",
        )
        .bind(label_id)
        .bind(DEFAULT_PAGE_SIZE)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        let items = rows
            .iter()
            .map(|r| -> Result<LabelledTitle, AppError> {
                Ok(LabelledTitle {
                    id: r.try_get("id")?,
                    title: r.try_get("title")?,
                    contributor: r.try_get("contributor")?,
                    genre: r.try_get("genre")?,
                    cover_image_url: r.try_get("cover_image_url")?,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(PaginatedList::new(items, page, total.0 as u64, None, None, None))
    }

    /// Volumes carrying a label, paginated independently of the titles.
    pub async fn list_volumes_for(
        pool: &DbPool,
        label_id: u64,
        page: u32,
    ) -> Result<PaginatedList<LabelledVolume>, AppError> {
        let offset = page.saturating_sub(1) * DEFAULT_PAGE_SIZE;
        let total: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM volume_labels vl \
               JOIN volumes v ON v.id = vl.volume_id AND v.deleted_at IS NULL \
              WHERE vl.label_id = ? AND vl.deleted_at IS NULL",
        )
        .bind(label_id)
        .fetch_one(pool)
        .await?;

        let rows = sqlx::query(
            "SELECT v.id, v.label AS code, v.title_id, t.title, \
                    CAST(v.location_id AS SIGNED) AS location_id, \
                    (SELECT vs.name FROM volume_states vs \
                      WHERE vs.id = v.condition_state_id AND vs.deleted_at IS NULL) AS state \
             FROM volume_labels vl \
               JOIN volumes v ON v.id = vl.volume_id AND v.deleted_at IS NULL \
               JOIN titles t ON t.id = v.title_id AND t.deleted_at IS NULL \
             WHERE vl.label_id = ? AND vl.deleted_at IS NULL \
             ORDER BY v.label LIMIT ? OFFSET ?",
        )
        .bind(label_id)
        .bind(DEFAULT_PAGE_SIZE)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        // Story 13-6 — full location paths from one query; a soft-deleted
        // location has no path, so the volume shows none (as before).
        let any_shelved = rows.iter().any(|r| {
            r.try_get::<Option<i64>, _>("location_id")
                .is_ok_and(|id| id.is_some())
        });
        let paths = if any_shelved {
            crate::models::location::LocationModel::all_paths(pool).await?
        } else {
            std::collections::HashMap::new()
        };
        let items = rows
            .iter()
            .map(|r| -> Result<LabelledVolume, AppError> {
                let location_id = r
                    .try_get::<Option<i64>, _>("location_id")?
                    .map(|v| v as u64);
                Ok(LabelledVolume {
                    id: r.try_get("id")?,
                    code: r.try_get("code")?,
                    title_id: r.try_get("title_id")?,
                    title: r.try_get("title")?,
                    location: location_id.and_then(|id| paths.get(&id).cloned()),
                    state: r.try_get("state")?,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(PaginatedList::new(items, page, total.0 as u64, None, None, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_totals_both_entity_kinds() {
        let u = LabelUsage {
            titles: 3,
            volumes: 7,
        };
        assert_eq!(u.total(), 10);
        assert!(!u.is_unused());
    }

    #[test]
    fn a_label_used_only_on_volumes_is_not_unused() {
        // The mistake this whole type exists to prevent: counting titles
        // alone would report 0 and let the delete through, silently removing
        // a label from every volume carrying it.
        let u = LabelUsage {
            titles: 0,
            volumes: 4,
        };
        assert!(!u.is_unused(), "volumes-only usage must still block deletion");
        assert_eq!(u.total(), 4);
    }

    #[test]
    fn a_label_used_only_on_titles_is_not_unused() {
        let u = LabelUsage {
            titles: 2,
            volumes: 0,
        };
        assert!(!u.is_unused());
    }

    #[test]
    fn an_unused_label_is_deletable() {
        assert!(LabelUsage::default().is_unused());
        assert_eq!(LabelUsage::default().total(), 0);
    }

    #[test]
    fn label_displays_as_its_name() {
        let l = LabelModel {
            id: 1,
            name: "À vérifier".to_string(),
            color: Some("amber".to_string()),
            version: 1,
        };
        assert_eq!(l.to_string(), "À vérifier");
    }

    /// Story 13-6 — a labelled volume shows its location as a full path.
    #[sqlx::test(migrations = "./migrations")]
    async fn list_volumes_for_carries_the_full_location_path(pool: sqlx::MySqlPool) {
        let exec = |sql: &'static str| sqlx::query(sql);
        let house = exec("INSERT INTO storage_locations (name, node_type, label) VALUES ('Maison', 'room', 'L0951')")
            .execute(&pool)
            .await
            .unwrap()
            .last_insert_id();
        let shelf = exec("INSERT INTO storage_locations (name, node_type, label, parent_id) VALUES ('Étagère 3', 'room', 'L0952', ?)")
            .bind(house)
            .execute(&pool)
            .await
            .unwrap()
            .last_insert_id();
        let genre: u64 = sqlx::query_scalar("SELECT id FROM genres WHERE deleted_at IS NULL ORDER BY id LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        let title = exec("INSERT INTO titles (title, language, media_type, genre_id) VALUES ('Labelled', 'fr', 'book', ?)")
            .bind(genre)
            .execute(&pool)
            .await
            .unwrap()
            .last_insert_id();
        let vol = exec("INSERT INTO volumes (label, title_id, location_id) VALUES ('V0951', ?, ?)")
            .bind(title)
            .bind(shelf)
            .execute(&pool)
            .await
            .unwrap()
            .last_insert_id();
        let label = exec("INSERT INTO labels (name) VALUES ('Story 13-6')")
            .execute(&pool)
            .await
            .unwrap()
            .last_insert_id();
        exec("INSERT INTO volume_labels (volume_id, label_id) VALUES (?, ?)")
            .bind(vol)
            .bind(label)
            .execute(&pool)
            .await
            .unwrap();

        let got = LabelModel::list_volumes_for(&pool, label, 1).await.unwrap();
        assert_eq!(got.items.len(), 1);
        assert_eq!(got.items[0].location.as_deref(), Some("Maison → Étagère 3"));
    }
}
