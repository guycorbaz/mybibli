//! #812 — the boot repair of the language codes stored before v1.31.2.

use mybibli::db::DbPool;
use mybibli::services::language_repair::repair_language_codes_once;

async fn title(pool: &DbPool, language: &str, source: Option<&str>, edited: Option<&str>) -> u64 {
    sqlx::query(
        "INSERT INTO titles (title, language, genre_id, media_type, metadata_source, \
                             manually_edited_fields, updated_at) \
         VALUES ('T', ?, (SELECT MIN(id) FROM genres WHERE deleted_at IS NULL), 'book', ?, ?, \
                 '2026-01-01 00:00:00')",
    )
    .bind(language)
    .bind(source)
    .bind(edited)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

async fn language(pool: &DbPool, id: u64) -> String {
    sqlx::query_scalar("SELECT language FROM titles WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn listed_codes_are_rewritten_once(pool: DbPool) {
    let bnf = title(&pool, "fre", Some("bnf"), None).await;
    let trashed = title(&pool, "dut", Some("open_library"), Some("[\"title\"]")).await;
    sqlx::query("UPDATE titles SET deleted_at = NOW(), updated_at = updated_at WHERE id = ?")
        .bind(trashed)
        .execute(&pool)
        .await
        .unwrap();
    let by_hand = title(&pool, "fre", Some("bnf"), Some("[\"language\"]")).await;
    // Added before v1.15.0: no source was recorded.
    let no_source = title(&pool, "fre", None, None).await;
    let unlisted = title(&pool, "frm", Some("bnf"), None).await;
    let several = title(&pool, "mul", Some("bnf"), None).await;
    let short = title(&pool, "en", Some("google_books"), None).await;

    // The startup step runs it.
    mybibli::services::startup::prepare_database(&pool).await.expect("prepare database");
    for (id, expected) in [
        (bnf, "fr"),
        (trashed, "nl"),
        (by_hand, "fre"),
        (no_source, "fr"),
        (unlisted, "frm"),
        (several, "mul"),
        (short, "en"),
    ] {
        assert_eq!(language(&pool, id).await, expected);
    }
    let untouched: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM titles WHERE version = 1 AND updated_at = '2026-01-01 00:00:00'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(untouched, 7, "not an edit");

    // Once per database: a code stored later is the librarian's.
    let later = title(&pool, "fre", Some("bnf"), None).await;
    assert_eq!(repair_language_codes_once(&pool).await.unwrap(), None);
    assert_eq!(language(&pool, later).await, "fre");
}
