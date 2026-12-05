//! Story 21-2 (#744, #756; D2, D3) — the purge takes the cover files with
//! it, and a backup archives only the covers of titles its snapshot knows.
//!
//! - Scheduled purge (`auto_purge_scheduler::run_once`), startup purge
//!   (`run_purge` with the backup config, as `main.rs` calls it) and the
//!   Trash's permanent delete (through the route) remove `<id>.jpg` of the
//!   titles they hard-delete, after the commit, own shape only.
//! - A batch that fails (rolled back) keeps the file; a held backup guard
//!   keeps every file and counts them `covers_skipped`.
//! - D3: a cover whose id is above the snapshot's `MAX(titles.id)` is left
//!   out of the archive.

use crate::common;

use std::path::Path;

use axum::http::StatusCode;
use common::backup::{Folders, read_members};
use common::web::{Browser, seed_admin};
use mybibli::db::DbPool;
use mybibli::services::auto_purge::AutoPurgeService;
use mybibli::services::purge_covers::CoverRemoval;

/// A title soft-deleted `days` ago; returns its id.
async fn trashed_title(pool: &DbPool, name: &str, days: i64) -> u64 {
    sqlx::query(
        "INSERT INTO titles (title, media_type, genre_id, deleted_at) \
         VALUES (?, 'book', (SELECT MIN(id) FROM genres), NOW() - INTERVAL ? DAY)",
    )
    .bind(name)
    .bind(days)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

fn write_cover(dir: &Path, id: u64) {
    std::fs::write(dir.join(format!("{id}.jpg")), b"\xff\xd8jpeg").unwrap();
}

fn has_cover(dir: &Path, id: u64) -> bool {
    dir.join(format!("{id}.jpg")).symlink_metadata().is_ok()
}

async fn row_exists(pool: &DbPool, id: u64) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM titles WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
        == 1
}

/// The `details` of the newest audit row of `action`.
async fn last_audit(pool: &DbPool, action: &str) -> serde_json::Value {
    let raw: String = sqlx::query_scalar(
        "SELECT CAST(details AS CHAR) FROM admin_audit WHERE action = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(action)
    .fetch_one(pool)
    .await
    .unwrap();
    serde_json::from_str(&raw).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn the_scheduled_purge_removes_the_cover_files_of_purged_titles_only(pool: DbPool) {
    let f = Folders::new();
    let covers = f.covers();
    let purged = trashed_title(&pool, "PC purged", 31).await;
    let purged_no_file = trashed_title(&pool, "PC purged without cover", 31).await;
    let purged_link = trashed_title(&pool, "PC purged, a link", 31).await;
    let purged_dir = trashed_title(&pool, "PC purged, a directory", 31).await;
    let recent = trashed_title(&pool, "PC recent", 29).await;
    write_cover(&covers, purged);
    write_cover(&covers, recent);
    std::fs::write(covers.join("target.bin"), b"x").unwrap();
    std::os::unix::fs::symlink(covers.join("target.bin"), covers.join(format!("{purged_link}.jpg"))).unwrap();
    std::fs::create_dir(covers.join(format!("{purged_dir}.jpg"))).unwrap();
    std::fs::create_dir(covers.join(".staging")).unwrap();
    std::fs::write(covers.join(format!(".staging/{purged}.jpg")), b"s").unwrap();
    std::fs::write(covers.join(format!("{purged}.jpg.tmp")), b"t").unwrap();

    let cfg = f.config();
    let removal = CoverRemoval::of_backup(&cfg);
    assert!(mybibli::tasks::auto_purge_scheduler::run_once(&pool, &removal, &cfg.maintenance).await);

    for id in [purged, purged_no_file, purged_link, purged_dir] {
        assert!(!row_exists(&pool, id).await, "title {id} purged");
    }
    assert!(!has_cover(&covers, purged), "the purged title's cover is gone");
    assert!(has_cover(&covers, recent), "a title still in the Trash keeps its cover");
    assert!(has_cover(&covers, purged_link), "a link is never removed");
    assert!(covers.join(format!("{purged_dir}.jpg")).is_dir(), "a directory is never removed");
    assert!(covers.join(format!(".staging/{purged}.jpg")).exists(), "never the staging area");
    assert!(covers.join(format!("{purged}.jpg.tmp")).exists() && covers.join("target.bin").exists());

    let details = last_audit(&pool, "auto_purge").await;
    assert_eq!(details["covers_removed"], 1, "{details}");
    assert_eq!(details["covers_skipped"], 0, "{details}");
    assert_eq!(details["covers_failed"], 0, "{details}");
}

#[sqlx::test(migrations = "./migrations")]
async fn the_startup_purge_removes_the_cover_files_too(pool: DbPool) {
    let f = Folders::new();
    let purged = trashed_title(&pool, "PC startup purged", 40).await;
    write_cover(&f.covers(), purged);
    // As `main.rs` calls it: the backup config's folder and guard.
    let stats = AutoPurgeService::run_purge(&pool, Some(&CoverRemoval::of_backup(&f.config())))
        .await
        .unwrap();
    assert!(stats.errors.is_empty(), "{:?}", stats.errors);
    assert_eq!(stats.covers.removed, 1);
    assert!(!has_cover(&f.covers(), purged));
    // Without a removal (the tests' path) no file is ever touched.
    let other = trashed_title(&pool, "PC no removal", 40).await;
    write_cover(&f.covers(), other);
    let stats = AutoPurgeService::run_purge(&pool, None).await.unwrap();
    assert_eq!(stats.per_table["titles"], 1);
    assert!(has_cover(&f.covers(), other));
}

#[sqlx::test(migrations = "./migrations")]
async fn a_held_backup_guard_keeps_every_file_and_counts_it(pool: DbPool) {
    let f = Folders::new();
    let a = trashed_title(&pool, "PC guarded a", 31).await;
    let b = trashed_title(&pool, "PC guarded b", 31).await;
    write_cover(&f.covers(), a);
    let cfg = f.config();
    let held = cfg.guard.clone().try_lock_owned().unwrap();
    assert!(mybibli::tasks::auto_purge_scheduler::run_once(&pool, &CoverRemoval::of_backup(&cfg), &cfg.maintenance).await);
    drop(held);
    assert!(!row_exists(&pool, a).await && !row_exists(&pool, b).await, "the rows are purged");
    assert!(has_cover(&f.covers(), a), "the file waits for the cover check");
    let details = last_audit(&pool, "auto_purge").await;
    assert_eq!(details["covers_removed"], 0, "{details}");
    assert_eq!(details["covers_skipped"], 2, "{details}");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_failed_batch_keeps_the_file(pool: DbPool) {
    let f = Folders::new();
    let blocked = trashed_title(&pool, "PC blocked", 31).await;
    write_cover(&f.covers(), blocked);
    // A live volume (not purged) keeps the title row: the batch fails on
    // the RESTRICT foreign key and rolls back.
    sqlx::query("INSERT INTO volumes (title_id, label) VALUES (?, 'V9213')")
        .bind(blocked)
        .execute(&pool)
        .await
        .unwrap();
    let stats = AutoPurgeService::run_purge(&pool, Some(&CoverRemoval::of_backup(&f.config())))
        .await
        .unwrap();
    assert!(stats.errors.iter().any(|e| e.contains("titles")), "{:?}", stats.errors);
    assert!(row_exists(&pool, blocked).await, "rolled back");
    assert!(has_cover(&f.covers(), blocked), "a rollback removes nothing");
    assert_eq!(stats.covers.removed, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_trash_permanent_delete_removes_a_title_cover_and_records_it(pool: DbPool) {
    let f = Folders::new();
    let mut state = common::mcp::state_with_pool(pool.clone());
    state.covers_dir = f.covers();
    state.backup = f.config();
    seed_admin(&pool, "pc_admin").await;
    let app = mybibli::routes::build_router_with_mcp(state.clone(), mybibli::mcp::McpConfig::default());
    let admin = Browser::login(&app, "pc_admin").await;

    let with_cover = trashed_title(&pool, "PC trash with cover", 1).await;
    let without = trashed_title(&pool, "PC trash without cover", 1).await;
    write_cover(&f.covers(), with_cover);
    // A series sharing the id: its permanent delete touches no file.
    let series = sqlx::query("INSERT INTO series (id, name, deleted_at) VALUES (?, 'PC series', NOW())")
        .bind(without + 1000)
        .execute(&pool)
        .await
        .unwrap()
        .last_insert_id();
    write_cover(&f.covers(), series);

    let delete = |table: &'static str, id: u64, name: &'static str| {
        let app = app.clone();
        let admin = &admin;
        async move {
            admin
                .post_form(
                    &app,
                    &format!("/admin/trash/{table}/{id}/permanent-delete"),
                    &format!("_csrf_token={}&version=1&confirmed_name={}", admin.csrf, name.replace(' ', "+")),
                )
                .await
        }
    };
    let (status, body) = delete("titles", with_cover, "PC trash with cover").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!row_exists(&pool, with_cover).await);
    assert!(!has_cover(&f.covers(), with_cover), "the title's cover is gone");
    let details = last_audit(&pool, "permanent_delete_from_trash").await;
    assert_eq!(details["cover_file"], "removed", "{details}");

    let (status, body) = delete("titles", without, "PC trash without cover").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(last_audit(&pool, "permanent_delete_from_trash").await["cover_file"], "none");

    let (status, body) = delete("series", series, "PC series").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(has_cover(&f.covers(), series), "another table touches no file");
    assert!(last_audit(&pool, "permanent_delete_from_trash").await.get("cover_file").is_none());

    // Guard held (a backup runs): the row goes, the file stays, "skipped".
    let guarded = trashed_title(&pool, "PC trash guarded", 1).await;
    write_cover(&f.covers(), guarded);
    let held = state.backup.guard.clone().try_lock_owned().unwrap();
    let (status, body) = delete("titles", guarded, "PC trash guarded").await;
    drop(held);
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!row_exists(&pool, guarded).await);
    assert!(has_cover(&f.covers(), guarded));
    assert_eq!(last_audit(&pool, "permanent_delete_from_trash").await["cover_file"], "skipped");

    // A refused delete (stale version) removes nothing.
    let stale = trashed_title(&pool, "PC trash stale", 1).await;
    write_cover(&f.covers(), stale);
    let (status, _) = admin
        .post_form(
            &app,
            &format!("/admin/trash/titles/{stale}/permanent-delete"),
            &format!("_csrf_token={}&version=7&confirmed_name=PC+trash+stale", admin.csrf),
        )
        .await;
    assert_ne!(status, StatusCode::OK);
    assert!(row_exists(&pool, stale).await && has_cover(&f.covers(), stale));
}

#[sqlx::test(migrations = "./migrations")]
async fn a_backup_archives_only_covers_of_titles_its_snapshot_knows(pool: DbPool) {
    let f = Folders::new();
    let live = sqlx::query("INSERT INTO titles (title, media_type, genre_id) VALUES ('PC live', 'book', (SELECT MIN(id) FROM genres))")
        .execute(&pool)
        .await
        .unwrap()
        .last_insert_id();
    // The highest id is a title in the Trash: the dump keeps it, so does
    // the archive.
    let trashed = trashed_title(&pool, "PC trashed", 3).await;
    write_cover(&f.covers(), live);
    write_cover(&f.covers(), trashed);
    // A cover downloaded for a title created after the snapshot.
    write_cover(&f.covers(), trashed + 1);
    write_cover(&f.covers(), trashed + 500);
    let written = mybibli::services::backup::write_backup(&pool, &f.config()).await.expect("backup");
    assert_eq!(written.covers, 2, "{written:?}");
    let members = read_members(&f.backups().join(&written.file_name));
    let names: Vec<&str> = members.iter().map(|(n, _)| n.as_str()).collect();
    let mut want = vec![format!("covers/{live}.jpg"), format!("covers/{trashed}.jpg")];
    want.sort();
    assert_eq!(names[1..names.len() - 1], want.iter().map(String::as_str).collect::<Vec<_>>()[..], "{names:?}");
    // The files stay in the folder for the next backup.
    assert!(has_cover(&f.covers(), trashed + 1));

    // The dump reads the maximum inside its snapshot, Trash included.
    let mut conn = pool.acquire().await.unwrap();
    conn.close_on_drop();
    let stats = mybibli::services::backup::dump::write_dump(&mut conn, &mut std::io::sink()).await.unwrap();
    assert_eq!(stats.max_title_id, Some(trashed));
}

#[sqlx::test(migrations = "./migrations")]
async fn a_library_without_titles_archives_no_cover(pool: DbPool) {
    let f = Folders::new();
    let titles: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM titles").fetch_one(&pool).await.unwrap();
    if titles > 0 {
        return; // a seeded schema: covered by the test above
    }
    write_cover(&f.covers(), 1);
    let written = mybibli::services::backup::write_backup(&pool, &f.config()).await.expect("backup");
    assert_eq!(written.covers, 0);
}
