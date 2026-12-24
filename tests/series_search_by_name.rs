//! Story 22-6 (#789) — the title page's series combobox: the model
//! search `SeriesModel::search_by_name`, its route `GET /series/search`,
//! and the assign route's refusal of an empty choice.
//!
//! Replaces the story 13-5 tests of `list_all_names` (#576), removed with
//! the `<select>` that read every series.
//!
//! Every assertion reads only the rows a test inserts, under a prefix
//! unique to the test: seeded series, if any, are left alone.

use crate::common::state::state_with_pool;
use crate::common::web::{Browser, get_anonymous, seed_librarian};

use axum::http::StatusCode;
use mybibli::models::series::SeriesModel;
use mybibli::routes::build_router;
use sqlx::MySqlPool;

async fn insert_series(pool: &MySqlPool, name: &str, deleted: bool) -> u64 {
    let sql = if deleted {
        "INSERT INTO series (name, version, deleted_at) VALUES (?, 1, NOW())"
    } else {
        "INSERT INTO series (name, version) VALUES (?, 1)"
    };
    sqlx::query(sql)
        .bind(name)
        .execute(pool)
        .await
        .expect("insert series")
        .last_insert_id()
}

async fn names(pool: &MySqlPool, query: &str, limit: u32) -> Vec<String> {
    SeriesModel::search_by_name(pool, query, limit)
        .await
        .expect("search")
        .into_iter()
        .map(|(_, name)| name)
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn names_starting_with_the_query_come_first(pool: MySqlPool) {
    for name in [
        "SBN The Knights of Qzx",
        "Qzx Knights",
        "SBN Another qzx tale",
        "Qzx Adventures",
        "SBN no match",
    ] {
        insert_series(&pool, name, false).await;
    }
    assert_eq!(
        names(&pool, "qzx", 15).await,
        vec![
            "Qzx Adventures",
            "Qzx Knights",
            "SBN Another qzx tale",
            "SBN The Knights of Qzx",
        ],
        "prefix matches by name, then contains matches by name"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn trashed_series_are_never_returned(pool: MySqlPool) {
    let live = insert_series(&pool, "SBT Wqv live", false).await;
    insert_series(&pool, "SBT Wqv trashed", true).await;
    let found = SeriesModel::search_by_name(&pool, "wqv", 15)
        .await
        .unwrap();
    assert_eq!(found, vec![(live, "SBT Wqv live".to_string())]);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_limit_caps_the_answer(pool: MySqlPool) {
    for i in 1..=20 {
        insert_series(&pool, &format!("SBL Jkv {i:02}"), false).await;
    }
    let found = names(&pool, "SBL Jkv", 15).await;
    assert_eq!(found.len(), 15);
    assert_eq!(found.first().map(String::as_str), Some("SBL Jkv 01"));
    assert_eq!(found.last().map(String::as_str), Some("SBL Jkv 15"));
}

#[sqlx::test(migrations = "./migrations")]
async fn like_metacharacters_match_themselves(pool: MySqlPool) {
    insert_series(&pool, "SBE 100% Zqk", false).await;
    insert_series(&pool, "SBE 1000 Zqk", false).await;
    insert_series(&pool, "SBE a_b Zqk", false).await;
    insert_series(&pool, "SBE axb Zqk", false).await;
    assert_eq!(names(&pool, "100%", 15).await, vec!["SBE 100% Zqk"]);
    assert_eq!(names(&pool, "a_b", 15).await, vec!["SBE a_b Zqk"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn case_and_accents_are_ignored(pool: MySqlPool) {
    insert_series(&pool, "Astérix le Gaulois SBA", false).await;
    assert_eq!(names(&pool, "asterix", 15).await, vec!["Astérix le Gaulois SBA"]);
    assert_eq!(names(&pool, "ASTÉRIX LE", 15).await, vec!["Astérix le Gaulois SBA"]);
    assert_eq!(names(&pool, "gaulois sba", 15).await, vec!["Astérix le Gaulois SBA"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_route_answers_id_and_name_to_a_librarian(pool: MySqlPool) {
    let id = insert_series(&pool, "SBR Route Yxq", false).await;
    seed_librarian(&pool, "sbr_librarian").await;
    let router = build_router(state_with_pool(pool.clone()));
    let browser = Browser::login(&router, "sbr_librarian").await;

    let (status, body) = browser.get(&router, "/series/search?q=yxq").await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).expect("json");
    assert_eq!(json, serde_json::json!([{"id": id, "name": "SBR Route Yxq"}]));

    let too_long = "y".repeat(256);
    for q in ["", "%20%20", "y", too_long.as_str()] {
        let (status, body) = browser
            .get(&router, &format!("/series/search?q={q}"))
            .await;
        assert_eq!(status, StatusCode::OK, "q={q:?}");
        assert_eq!(body, "[]", "q={q:?}");
    }
    let (status, body) = browser.get(&router, "/series/search").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "[]"), "no q");
}

#[sqlx::test(migrations = "./migrations")]
async fn the_route_refuses_an_anonymous_visitor(pool: MySqlPool) {
    insert_series(&pool, "SBR Anon Yxq", false).await;
    let router = build_router(state_with_pool(pool.clone()));
    let res = get_anonymous(&router, "/series/search?q=yxq").await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    let body = crate::common::web::body_string(res).await;
    assert!(!body.contains("SBR Anon Yxq"), "{body}");
}

#[sqlx::test(migrations = "./migrations")]
async fn assigning_without_a_chosen_series_is_refused(pool: MySqlPool) {
    seed_librarian(&pool, "sbr_assign").await;
    let title_id = sqlx::query(
        "INSERT INTO titles (title, language, media_type, genre_id) \
         VALUES ('SBR title', 'fr', 'book', (SELECT MIN(id) FROM genres))",
    )
    .execute(&pool)
    .await
    .unwrap()
    .last_insert_id();
    let router = build_router(state_with_pool(pool.clone()));
    let browser = Browser::login(&router, "sbr_assign").await;
    let csrf = browser.csrf.clone();
    for series_id in ["", "series_id=&", "series_id=abc&"] {
        let body = format!("_csrf_token={csrf}&{series_id}position_number=1");
        let res = browser
            .send(&router, "POST", &format!("/title/{title_id}/series"), &body, false)
            .await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "{series_id:?}");
        let html = crate::common::web::body_string(res).await;
        assert!(
            html.contains("Choose a series from the list.")
                || html.contains("Choisissez une série dans la liste."),
            "{html}"
        );
    }
    let (assigned,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM title_series WHERE title_id = ?")
            .bind(title_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(assigned, 0);
}

/// `any_live` decides whether the title page shows the assign form.
#[sqlx::test(migrations = "./migrations")]
async fn any_live_reads_only_live_series(pool: MySqlPool) {
    sqlx::query("UPDATE series SET deleted_at = NOW() WHERE deleted_at IS NULL")
        .execute(&pool)
        .await
        .expect("retire seeded series");
    insert_series(&pool, "SBY trashed", true).await;
    assert!(!SeriesModel::any_live(&pool).await.unwrap(), "only trashed series");
    insert_series(&pool, "SBY live", false).await;
    assert!(SeriesModel::any_live(&pool).await.unwrap(), "one live series");
}

/// Review pass 2: with `series.name` pinned to `utf8mb4_unicode_ci`, an
/// install whose other name columns follow another default collation must
/// still list, count and search the Trash (its `UNION ALL` mixes them).
#[sqlx::test(migrations = "./migrations")]
async fn the_trash_union_survives_a_different_default_collation(pool: MySqlPool) {
    sqlx::query(
        "ALTER TABLE borrowers MODIFY COLUMN name VARCHAR(255) \
         CHARACTER SET utf8mb4 COLLATE utf8mb4_general_ci NOT NULL",
    )
    .execute(&pool)
    .await
    .expect("another collation on borrowers.name");
    insert_series(&pool, "SBT Trash Qwz series", true).await;
    sqlx::query(
        "INSERT INTO borrowers (name, deleted_at) VALUES ('SBT Trash Qwz borrower', NOW())",
    )
    .execute(&pool)
    .await
    .unwrap();

    use mybibli::models::trash::TrashModel;
    let listed = TrashModel::list_trash(&pool, 1, None, Some("qwz"))
        .await
        .expect("trash list");
    let mut names: Vec<String> = listed.into_iter().map(|e| e.item_name).collect();
    names.sort();
    assert_eq!(names, vec!["SBT Trash Qwz borrower", "SBT Trash Qwz series"]);
    assert_eq!(TrashModel::trash_count(&pool, None, Some("qwz")).await.unwrap(), 2);
    assert!(TrashModel::trash_count(&pool, None, None).await.unwrap() >= 2);
}
