//! Story 22-2 (#788) — the default genre is found by its id
//! (`settings.default_genre_id`), never by its seeded French name.

use crate::common::state::state_with_pool;
use crate::common::web::{Browser, seed_admin, seed_librarian};

use axum::http::StatusCode;
use mybibli::routes::build_router;
use mybibli::services::default_genre::{DefaultGenreService, KEY_DEFAULT_GENRE_ID};
use mybibli::services::title::TitleService;
use sqlx::MySqlPool;

async fn genre_count(pool: &MySqlPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM genres")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn setting(pool: &MySqlPool) -> Option<(String, i32)> {
    sqlx::query_as("SELECT setting_value, version FROM settings WHERE setting_key = ?")
        .bind(KEY_DEFAULT_GENRE_ID)
        .fetch_optional(pool)
        .await
        .unwrap()
}

async fn seeded_default_id(pool: &MySqlPool) -> u64 {
    sqlx::query_scalar("SELECT id FROM genres WHERE name = 'Non classé'")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn rename(pool: &MySqlPool, id: u64, name: &str) {
    sqlx::query("UPDATE genres SET name = ?, version = version + 1 WHERE id = ?")
        .bind(name)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
}

async fn new_genre(pool: &MySqlPool, name: &str) -> u64 {
    sqlx::query_scalar("INSERT INTO genres (name) VALUES (?) RETURNING id")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn set_language(pool: &MySqlPool, language: &str) {
    sqlx::query(
        "INSERT INTO settings (setting_key, setting_value, version) VALUES ('default_language', ?, 1) \
         ON DUPLICATE KEY UPDATE setting_value = VALUES(setting_value)",
    )
    .bind(language)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn the_migration_records_the_seeded_genre(pool: MySqlPool) {
    let seeded = seeded_default_id(&pool).await;
    let (value, _) = setting(&pool).await.expect("setting row");
    assert_eq!(value, seeded.to_string());
    assert_eq!(DefaultGenreService::id(&pool).await.unwrap(), seeded);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_renamed_default_keeps_receiving_scanned_titles(pool: MySqlPool) {
    let seeded = seeded_default_id(&pool).await;
    rename(&pool, seeded, "Uncategorized").await;
    let before = genre_count(&pool).await;

    let (title, _) = TitleService::create_from_isbn(&pool, "9782205001211", None, "en")
        .await
        .expect("create title");
    assert_eq!(title.genre_id, seeded);
    // The uncategorized filter and the edit form's empty genre read the same.
    assert_eq!(TitleService::find_default_genre_id(&pool).await.unwrap(), seeded);
    assert_eq!(genre_count(&pool).await, before, "no genre row created");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_trashed_default_is_created_again_in_the_default_language(pool: MySqlPool) {
    let seeded = seeded_default_id(&pool).await;
    set_language(&pool, "en").await;
    sqlx::query("UPDATE genres SET deleted_at = NOW() WHERE id = ?")
        .bind(seeded)
        .execute(&pool)
        .await
        .unwrap();
    let before = genre_count(&pool).await;

    let id = DefaultGenreService::id(&pool).await.unwrap();
    assert_ne!(id, seeded);
    let name: String = sqlx::query_scalar("SELECT name FROM genres WHERE id = ?")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Uncategorized");
    assert_eq!(genre_count(&pool).await, before + 1);
    assert_eq!(setting(&pool).await.unwrap().0, id.to_string());
    assert_eq!(DefaultGenreService::id(&pool).await.unwrap(), id, "stable");
    assert_eq!(genre_count(&pool).await, before + 1, "created once");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_live_genre_with_the_default_name_is_adopted(pool: MySqlPool) {
    set_language(&pool, "en").await;
    sqlx::query("DELETE FROM settings WHERE setting_key = ?")
        .bind(KEY_DEFAULT_GENRE_ID)
        .execute(&pool)
        .await
        .unwrap();
    let existing = new_genre(&pool, "Uncategorized").await;
    let before = genre_count(&pool).await;

    assert_eq!(DefaultGenreService::id(&pool).await.unwrap(), existing);
    assert_eq!(genre_count(&pool).await, before);
    assert_eq!(setting(&pool).await.unwrap().0, existing.to_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unparsable_setting_reads_as_absent(pool: MySqlPool) {
    set_language(&pool, "fr").await;
    let seeded = seeded_default_id(&pool).await;
    sqlx::query("UPDATE settings SET setting_value = 'x1' WHERE setting_key = ?")
        .bind(KEY_DEFAULT_GENRE_ID)
        .execute(&pool)
        .await
        .unwrap();
    // The seeded genre is still live and named "Non classé" (the French
    // default name): it is adopted again, nothing is created.
    let before = genre_count(&pool).await;
    assert_eq!(DefaultGenreService::id(&pool).await.unwrap(), seeded);
    assert_eq!(genre_count(&pool).await, before);
}

// ─── Admin → Reference data → Genres ───────────────────────────────

#[sqlx::test(migrations = "./migrations")]
async fn make_default_moves_the_setting_and_a_stale_version_is_refused(pool: MySqlPool) {
    seed_admin(&pool, "admin22").await;
    let seeded = seeded_default_id(&pool).await;
    let other = new_genre(&pool, "Bandes dessinées 22").await;
    let (_, version) = setting(&pool).await.unwrap();
    let router = build_router(state_with_pool(pool.clone()));
    let admin = Browser::login(&router, "admin22").await;

    let (status, body) = admin
        .post_form(
            &router,
            &format!("/admin/reference-data/genres/{other}/make-default"),
            &format!("setting_version={version}"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("id=\"admin-ref-genres-default-badge\""));
    assert!(body.contains(&format!("admin-ref-genres-make-default-{seeded}")));
    assert!(!body.contains(&format!("admin-ref-genres-make-default-{other}")));
    assert_eq!(DefaultGenreService::id(&pool).await.unwrap(), other);

    // The page still holds the old version: refused, nothing changes.
    let (status, body) = admin
        .post_form(
            &router,
            &format!("/admin/reference-data/genres/{seeded}/make-default"),
            &format!("setting_version={version}"),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(DefaultGenreService::id(&pool).await.unwrap(), other);
}

#[sqlx::test(migrations = "./migrations")]
async fn make_default_is_admin_only(pool: MySqlPool) {
    seed_librarian(&pool, "lib22").await;
    let other = new_genre(&pool, "Poésie 22").await;
    let (_, version) = setting(&pool).await.unwrap();
    let router = build_router(state_with_pool(pool.clone()));
    let librarian = Browser::login(&router, "lib22").await;
    let (status, _) = librarian
        .post_form(
            &router,
            &format!("/admin/reference-data/genres/{other}/make-default"),
            &format!("setting_version={version}"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_ne!(DefaultGenreService::id(&pool).await.unwrap(), other);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_default_genre_cannot_be_deleted_even_unused(pool: MySqlPool) {
    seed_admin(&pool, "admin22d").await;
    let seeded = seeded_default_id(&pool).await;
    let other = new_genre(&pool, "Essais 22").await;
    let router = build_router(state_with_pool(pool.clone()));
    let admin = Browser::login(&router, "admin22d").await;

    let (status, body) = admin
        .get(
            &router,
            &format!("/admin/reference-data/genres/{seeded}/delete-modal?version=1"),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body.contains("default genre") || body.contains("genre par défaut"), "{body}");

    let (status, _) = admin
        .post_form(
            &router,
            &format!("/admin/reference-data/genres/{seeded}/delete"),
            &format!("version=1&_csrf_token={}", admin.csrf),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let live: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM genres WHERE id = ? AND deleted_at IS NULL")
            .bind(seeded)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(live, 1);

    // Another unused genre is still deleted as before.
    let (status, body) = admin
        .post_form(
            &router,
            &format!("/admin/reference-data/genres/{other}/delete"),
            &format!("version=1&_csrf_token={}", admin.csrf),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[sqlx::test(migrations = "./migrations")]
async fn the_home_page_hides_the_default_genre_chip_by_id(pool: MySqlPool) {
    let seeded = seeded_default_id(&pool).await;
    rename(&pool, seeded, "ZzDefaultChip22").await;
    new_genre(&pool, "ZzOtherChip22").await;
    let router = build_router(state_with_pool(pool.clone()));
    let visitor = Browser::anonymous(&router).await;
    let (status, body) = visitor.get(&router, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("ZzOtherChip22"), "an ordinary genre has its chip");
    assert!(!body.contains("ZzDefaultChip22"), "the renamed default has none");

    // The uncategorized filter creates nothing.
    let before = genre_count(&pool).await;
    let (status, _) = visitor.get(&router, "/?filter=uncategorized").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(genre_count(&pool).await, before);
}
