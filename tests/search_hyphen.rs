//! #811 — a title or an author is found when its hyphenated name is typed as
//! it is written, on the web search and through the agent's.

use mybibli::db::DbPool;
use mybibli::services::search::{SearchOutcome, SearchService};

async fn title(pool: &DbPool, title: &str) -> u64 {
    sqlx::query(
        "INSERT INTO titles (title, language, genre_id, media_type) \
         VALUES (?, 'fr', (SELECT MIN(id) FROM genres WHERE deleted_at IS NULL), 'book')",
    )
    .bind(title)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

async fn credit(pool: &DbPool, title_id: u64, name: &str) {
    let contributor = sqlx::query("INSERT INTO contributors (name) VALUES (?)")
        .bind(name)
        .execute(pool)
        .await
        .unwrap()
        .last_insert_id();
    sqlx::query(
        "INSERT INTO title_contributors (title_id, contributor_id, role_id) \
         VALUES (?, ?, (SELECT MIN(id) FROM contributor_roles WHERE deleted_at IS NULL))",
    )
    .bind(title_id)
    .bind(contributor)
    .execute(pool)
    .await
    .unwrap();
}

async fn found(pool: &DbPool, query: &str) -> Vec<u64> {
    let outcome = SearchService::search(
        pool, query, None, None, &None, &None, 1, false, false, false, None,
    )
    .await
    .unwrap();
    let SearchOutcome::Results(list) = outcome else {
        panic!("{query}: a result list is expected");
    };
    let mut ids: Vec<u64> = list.items.iter().map(|r| r.id).collect();
    ids.sort_unstable();
    ids
}

#[sqlx::test(migrations = "./migrations")]
async fn a_hyphenated_name_is_found_as_typed(pool: DbPool) {
    let paris = title(&pool, "Paris Saint-Germain").await;
    let louis = title(&pool, "Saint Louis").await;
    let germain = title(&pool, "Germain le fou").await;
    let xmen = title(&pool, "X-Men : les origines").await;
    let arc = title(&pool, "L'Arc-en-ciel").await;
    let prince = title(&pool, "Le Petit Prince").await;
    credit(&pool, prince, "Antoine de Saint-Exupéry").await;

    // Both parts are asked for: neither "Saint Louis" nor "Germain le fou".
    assert_eq!(found(&pool, "Saint-Germain").await, [paris]);
    assert_eq!(found(&pool, "saint-germ").await, [paris], "as you type");
    assert_eq!(found(&pool, "X-Men").await, [xmen]);
    assert_eq!(found(&pool, "Arc-en-ciel").await, [arc]);
    assert_eq!(found(&pool, "L'Arc-en-ciel").await, [arc]);
    assert_eq!(found(&pool, "Saint-Exupéry").await, [prince], "an author");
    assert_eq!(found(&pool, "Exupéry").await, [prince]);
    assert!(found(&pool, "Saint-Malo").await.is_empty());

    // Without a hyphen, any of the words, as before.
    assert_eq!(found(&pool, "Saint Germain").await, [paris, louis, germain]);
}
