//! #810 — a title whose source or form names no language takes the instance
//! default language, never a constant.

use mybibli::models::media_type::{CodeType, MediaType};
use mybibli::services::search::{SearchOutcome, SearchService};
use mybibli::services::title::TitleService;
use sqlx::MySqlPool;

async fn set_default_language(pool: &MySqlPool, language: &str) {
    let done = sqlx::query("UPDATE settings SET setting_value = ? WHERE setting_key = 'default_language'")
        .bind(language)
        .execute(pool)
        .await
        .expect("setting saved");
    assert_eq!(done.rows_affected(), 1, "the setting row exists");
}

async fn stored_language(pool: &MySqlPool, id: u64) -> String {
    sqlx::query_scalar("SELECT language FROM titles WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("title read")
}

#[sqlx::test(migrations = "./migrations")]
async fn a_scanned_title_takes_the_default_language(pool: MySqlPool) {
    set_default_language(&pool, "en").await;

    let (by_isbn, _) = TitleService::create_from_isbn(&pool, "9780134685991", None, "fr")
        .await
        .expect("created");
    assert_eq!(stored_language(&pool, by_isbn.id).await, "en");

    let (by_code, _) = TitleService::create_from_code(
        &pool,
        "036000291452",
        MediaType::Cd,
        CodeType::Upc,
        None,
        "fr",
    )
    .await
    .expect("created");
    assert_eq!(stored_language(&pool, by_code.id).await, "en");

    // Read on each use: a change applies to the next title.
    set_default_language(&pool, "de").await;
    let (next, _) = TitleService::create_from_isbn(&pool, "9782205001211", None, "fr")
        .await
        .expect("created");
    assert_eq!(stored_language(&pool, next.id).await, "de");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_blank_form_language_takes_the_default_one(pool: MySqlPool) {
    set_default_language(&pool, "it").await;
    for blank in ["", "  "] {
        assert_eq!(TitleService::language_or_default(&pool, blank).await.expect("read"), "it");
    }
    assert_eq!(TitleService::language_or_default(&pool, " en ").await.expect("read"), "en");
}

/// The "French to check" list: each row differs from a suspect by one fact.
#[sqlx::test(migrations = "./migrations")]
async fn french_to_check_lists_only_unconfirmed_french(pool: MySqlPool) {
    let genre: u64 = sqlx::query_scalar("SELECT CAST(MIN(id) AS SIGNED) FROM genres")
        .fetch_one(&pool)
        .await
        .map(|id: i64| id as u64)
        .expect("a seeded genre");
    let rows: [(&str, &str, Option<&str>, Option<&str>, Option<&str>); 11] = [
        ("suspect open library", "fr", Some("open_library"), Some("9780134685991"), None),
        ("suspect no source", "fr", None, None, None),
        ("suspect other field edited", "fr", Some("open_library"), None, Some(r#"["title"]"#)),
        ("english", "en", Some("open_library"), Some("9780134685991"), None),
        ("set by hand", "fr", Some("open_library"), None, Some(r#"["language","title"]"#)),
        ("google", "fr", Some("google_books"), None, None),
        ("bnf", "fr", Some("BnF"), None, None),
        ("loc", "fr", Some("Library of Congress"), None, None),
        ("french isbn", "fr", Some("open_library"), Some("9782070360246"), None),
        ("french isbn 979", "fr", None, Some("9791032305560"), None),
        ("trashed", "fr", None, None, None),
    ];
    for (title, language, source, isbn, edited) in rows {
        sqlx::query(
            "INSERT INTO titles (title, language, metadata_source, isbn, manually_edited_fields, \
             media_type, genre_id, deleted_at) \
             VALUES (?, ?, ?, ?, ?, 'book', ?, IF(? = 'trashed', NOW(), NULL))",
        )
        .bind(title)
        .bind(language)
        .bind(source)
        .bind(isbn)
        .bind(edited)
        .bind(genre)
        .bind(title)
        .execute(&pool)
        .await
        .expect("seeded");
    }

    let outcome = SearchService::search(
        &pool, "", None, None, &None, &None, 1, false, false, true, None,
    )
    .await
    .expect("search");
    let SearchOutcome::Results(found) = outcome else {
        panic!("a list is expected");
    };
    let mut titles: Vec<&str> = found.items.iter().map(|i| i.title.as_str()).collect();
    titles.sort_unstable();
    assert_eq!(
        titles,
        ["suspect no source", "suspect open library", "suspect other field edited"]
    );
    assert_eq!(found.total_items, 3);
}
