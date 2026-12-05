//! Story 21-2 (#744, D2) — a hard-deleted title takes its cover file with it.
//!
//! The three paths that hard-delete titles (the scheduled purge, the
//! startup purge, the Trash's permanent delete) call [`remove_covers`] /
//! [`remove_cover`] with the purged ids, **after** the commit that removed
//! the rows (a rollback removes nothing).
//!
//! - **Own shape only (Rule #20).** The only path ever touched is
//!   `<COVERS_DIR>/<id>.jpg` for a purged id (`own_cover_id` round-trips
//!   the name), removed only when `symlink_metadata` says it is a regular
//!   file: never a link, a directory, `.staging/` or any other name.
//! - **Never during a backup.** The backup guard is tried (`try_lock`):
//!   held → nothing is removed in this run, every file is counted
//!   `skipped` with one `info` line; the cover check of story 19-9 lists
//!   those files afterwards.
//! - **Never once a restore started:** each chunk asks
//!   `maintenance::write_permit()` first; refused → the rest is `skipped`.
//! - A file already absent is no error (the title had no cover); a failed
//!   removal logs one `warn` and is counted `failed` — it never fails the
//!   purge.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::services::cover_consistency::own_cover_id;

/// Ids handled per blocking task (one write permit each).
const CHUNK: usize = 200;

/// What a removal needs: the covers folder and the backup guard.
#[derive(Clone, Debug)]
pub struct CoverRemoval {
    pub covers_dir: PathBuf,
    pub guard: Arc<tokio::sync::Mutex<()>>,
}

impl CoverRemoval {
    pub fn new(covers_dir: PathBuf, guard: Arc<tokio::sync::Mutex<()>>) -> Self {
        CoverRemoval { covers_dir, guard }
    }

    /// The folder and guard of the backup configuration.
    pub fn of_backup(backup: &crate::services::backup::BackupConfig) -> Self {
        CoverRemoval::new(backup.covers_dir.clone(), backup.guard.clone())
    }
}

/// What happened to one title's cover file (`cover_file` of the Trash's
/// audit row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverFileOutcome {
    /// The regular file `<id>.jpg` was removed.
    Removed,
    /// No regular file `<id>.jpg` (absent, or a link / directory left alone).
    None,
    /// Not tried: the backup guard was held, or a restore started.
    Skipped,
    /// The removal failed (logged).
    Failed,
}

impl CoverFileOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            CoverFileOutcome::Removed => "removed",
            CoverFileOutcome::None => "none",
            CoverFileOutcome::Skipped => "skipped",
            CoverFileOutcome::Failed => "failed",
        }
    }
}

/// The purge's counts (`covers_removed`, `covers_skipped`, `covers_failed`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CoverCounts {
    pub removed: u64,
    pub skipped: u64,
    pub failed: u64,
}

impl CoverCounts {
    pub fn add(&mut self, outcome: CoverFileOutcome) {
        match outcome {
            CoverFileOutcome::Removed => self.removed += 1,
            CoverFileOutcome::Skipped => self.skipped += 1,
            CoverFileOutcome::Failed => self.failed += 1,
            CoverFileOutcome::None => {}
        }
    }

    pub fn merge(&mut self, other: CoverCounts) {
        self.removed += other.removed;
        self.skipped += other.skipped;
        self.failed += other.failed;
    }
}

/// The path of the own cover file of `id`, `None` for an id no cover can
/// have (0). The name round-trips through `own_cover_id` (Rule #20).
pub fn own_cover_path(dir: &Path, id: u64) -> Option<PathBuf> {
    let name = format!("{id}.jpg");
    (own_cover_id(&name) == Some(id)).then(|| dir.join(name))
}

/// Remove the own cover file of `id` if it is a regular file (blocking).
pub fn remove_own_cover(dir: &Path, id: u64) -> CoverFileOutcome {
    let Some(path) = own_cover_path(dir, id) else {
        return CoverFileOutcome::None;
    };
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_file() => match std::fs::remove_file(&path) {
            Ok(()) => CoverFileOutcome::Removed,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => CoverFileOutcome::None,
            Err(e) => {
                tracing::warn!(error = %e, file = %format!("{id}.jpg"), "Purge: the cover file of a purged title could not be removed");
                CoverFileOutcome::Failed
            }
        },
        // A link or a directory with the name: never touched.
        Ok(_) => CoverFileOutcome::None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => CoverFileOutcome::None,
        Err(e) => {
            tracing::warn!(error = %e, file = %format!("{id}.jpg"), "Purge: the cover file of a purged title could not be read");
            CoverFileOutcome::Failed
        }
    }
}

/// Remove the cover files of the purged `ids` (after their commit). Never
/// fails: every id ends in one count (or none, when it had no file).
pub async fn remove_covers(removal: &CoverRemoval, ids: &[u64]) -> CoverCounts {
    let mut counts = CoverCounts::default();
    if ids.is_empty() {
        return counts;
    }
    let Ok(_held) = removal.guard.try_lock() else {
        counts.skipped = ids.len() as u64;
        tracing::info!(
            skipped = counts.skipped,
            "Purge: a backup or a restore is running; the cover files of the purged titles are left for the cover check"
        );
        return counts;
    };
    for (n, chunk) in ids.chunks(CHUNK).enumerate() {
        let Some(_permit) = crate::services::maintenance::write_permit() else {
            let left = (ids.len() - n * CHUNK) as u64;
            counts.skipped += left;
            tracing::info!(skipped = left, "Purge: a restore is starting; the cover files left are for the cover check");
            break;
        };
        let dir = removal.covers_dir.clone();
        let chunk = chunk.to_vec();
        let size = chunk.len() as u64;
        match tokio::task::spawn_blocking(move || {
            let mut c = CoverCounts::default();
            for id in chunk {
                c.add(remove_own_cover(&dir, id));
            }
            c
        })
        .await
        {
            Ok(c) => counts.merge(c),
            Err(e) => {
                tracing::warn!(error = %e, files = size, "Purge: the cover removal task ended abnormally");
                counts.failed += size;
            }
        }
    }
    if counts.removed + counts.failed > 0 {
        tracing::info!(
            removed = counts.removed,
            failed = counts.failed,
            "Purge: cover files of purged titles removed"
        );
    }
    counts
}

/// One title's cover file (the Trash's permanent delete).
pub async fn remove_cover(removal: &CoverRemoval, id: u64) -> CoverFileOutcome {
    let c = remove_covers(removal, &[id]).await;
    if c.removed > 0 {
        CoverFileOutcome::Removed
    } else if c.skipped > 0 {
        CoverFileOutcome::Skipped
    } else if c.failed > 0 {
        CoverFileOutcome::Failed
    } else {
        CoverFileOutcome::None
    }
}

/// The Trash's permanent delete (AC5): a title's cover file, `None` for
/// any other table (no file touched).
pub async fn after_permanent_delete(
    backup: &crate::services::backup::BackupConfig,
    table: &str,
    id: u64,
) -> Option<CoverFileOutcome> {
    if table != "titles" {
        return None;
    }
    Some(remove_cover(&CoverRemoval::of_backup(backup), id).await)
}

/// The audit details of a permanent delete, with `cover_file` for a title.
pub fn with_cover_file(mut details: serde_json::Value, cover_file: Option<CoverFileOutcome>) -> serde_json::Value {
    if let Some(outcome) = cover_file {
        details["cover_file"] = serde_json::Value::String(outcome.as_str().to_string());
    }
    details
}

#[cfg(test)]
mod tests {
    use super::*;

    fn removal(dir: &Path) -> CoverRemoval {
        CoverRemoval::new(dir.to_path_buf(), Arc::new(tokio::sync::Mutex::new(())))
    }

    #[test]
    fn only_the_own_name_of_a_real_id_is_a_path() {
        let d = Path::new("/c");
        assert_eq!(own_cover_path(d, 42), Some(PathBuf::from("/c/42.jpg")));
        assert_eq!(own_cover_path(d, 0), None);
    }

    #[test]
    fn a_regular_file_is_removed_and_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::write(d.join("1.jpg"), b"one").unwrap();
        std::fs::write(d.join("2.jpg"), b"two").unwrap();
        std::os::unix::fs::symlink(d.join("2.jpg"), d.join("3.jpg")).unwrap();
        std::fs::create_dir(d.join("4.jpg")).unwrap();
        std::fs::create_dir(d.join(".staging")).unwrap();
        std::fs::write(d.join(".staging/5.jpg"), b"s").unwrap();
        std::fs::write(d.join("05.jpg"), b"z").unwrap();
        assert_eq!(remove_own_cover(d, 1), CoverFileOutcome::Removed);
        assert!(!d.join("1.jpg").exists());
        assert_eq!(remove_own_cover(d, 1), CoverFileOutcome::None, "already absent");
        assert_eq!(remove_own_cover(d, 3), CoverFileOutcome::None, "a link is left");
        assert!(d.join("3.jpg").symlink_metadata().is_ok() && d.join("2.jpg").exists());
        assert_eq!(remove_own_cover(d, 4), CoverFileOutcome::None, "a directory is left");
        assert!(d.join("4.jpg").is_dir());
        assert_eq!(remove_own_cover(d, 5), CoverFileOutcome::None, "never the staging area");
        assert!(d.join(".staging/5.jpg").exists() && d.join("05.jpg").exists());
    }

    #[test]
    fn outcomes_are_named_and_counted() {
        assert_eq!(CoverFileOutcome::Removed.as_str(), "removed");
        assert_eq!(CoverFileOutcome::None.as_str(), "none");
        assert_eq!(CoverFileOutcome::Skipped.as_str(), "skipped");
        assert_eq!(CoverFileOutcome::Failed.as_str(), "failed");
        let mut c = CoverCounts::default();
        for o in [CoverFileOutcome::Removed, CoverFileOutcome::None, CoverFileOutcome::Skipped, CoverFileOutcome::Failed, CoverFileOutcome::Removed] {
            c.add(o);
        }
        assert_eq!(c, CoverCounts { removed: 2, skipped: 1, failed: 1 });
    }

    #[tokio::test]
    async fn only_a_title_permanent_delete_touches_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::write(d.join("9.jpg"), b"x").unwrap();
        let backup = crate::services::backup::BackupConfig::new(d.join("backups"), d.to_path_buf());
        for table in ["volumes", "series", "contributors", "borrowers", "storage_locations", "mcp_skills"] {
            assert_eq!(after_permanent_delete(&backup, table, 9).await, None, "{table}");
        }
        assert!(d.join("9.jpg").exists());
        let details = with_cover_file(serde_json::json!({"item_name": "x"}), None);
        assert!(details.get("cover_file").is_none());
        let outcome = after_permanent_delete(&backup, "titles", 9).await;
        assert_eq!(outcome, Some(CoverFileOutcome::Removed));
        assert!(!d.join("9.jpg").exists());
        let details = with_cover_file(serde_json::json!({"item_name": "x"}), outcome);
        assert_eq!(details["cover_file"], "removed");
        assert_eq!(details["item_name"], "x");
    }

    #[tokio::test]
    async fn the_purged_files_go_and_the_others_stay() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        for id in [1, 2, 7] {
            std::fs::write(d.join(format!("{id}.jpg")), b"x").unwrap();
        }
        let ids: Vec<u64> = (1..=500).collect::<Vec<_>>().into_iter().filter(|i| *i != 7).collect();
        let c = remove_covers(&removal(d), &ids).await;
        assert_eq!(c, CoverCounts { removed: 2, skipped: 0, failed: 0 });
        assert!(d.join("7.jpg").exists(), "not purged, kept");
        assert_eq!(remove_covers(&removal(d), &[]).await, CoverCounts::default());
    }

    #[tokio::test]
    async fn a_held_backup_guard_skips_every_file() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::write(d.join("1.jpg"), b"x").unwrap();
        let r = removal(d);
        let held = r.guard.clone().try_lock_owned().unwrap();
        let c = remove_covers(&r, &[1, 2]).await;
        assert_eq!(c, CoverCounts { removed: 0, skipped: 2, failed: 0 });
        assert_eq!(remove_cover(&r, 1).await, CoverFileOutcome::Skipped);
        assert!(d.join("1.jpg").exists());
        drop(held);
        assert_eq!(remove_cover(&r, 1).await, CoverFileOutcome::Removed);
        assert_eq!(remove_cover(&r, 1).await, CoverFileOutcome::None);
    }

    #[tokio::test]
    async fn a_started_restore_skips_the_files_left() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::write(d.join("1.jpg"), b"x").unwrap();
        let m = Arc::new(crate::services::maintenance::Maintenance::new());
        let r = removal(d);
        // A scope captured before the restore began: its permit is refused.
        let c = crate::services::maintenance::scoped(&m, async {
            let on = m.begin(std::time::Duration::from_secs(1)).await.unwrap();
            let c = remove_covers(&r, &[1]).await;
            drop(on);
            c
        })
        .await;
        assert_eq!(c, CoverCounts { removed: 0, skipped: 1, failed: 0 });
        assert!(d.join("1.jpg").exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_refused_removal_is_counted_failed() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("covers");
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join("1.jpg"), b"x").unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root ignores the mode: only meaningful as an ordinary user.
        let probe = std::fs::write(d.join("probe"), b"").is_err();
        let c = remove_covers(&removal(&d), &[1]).await;
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        if !probe {
            eprintln!("skipped: running as root, the directory mode does not refuse the removal");
            return;
        }
        assert_eq!(c, CoverCounts { removed: 0, skipped: 0, failed: 1 });
        assert!(d.join("1.jpg").exists());
    }
}
