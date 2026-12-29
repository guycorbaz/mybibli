//! Story 22-1 (#517) — a lookup error while building a search item
//! propagates instead of yielding a silently partial item (empty genre,
//! no author, `volume_count: 0`). Absent data is still not an error.

use mybibli::services::search::{CatalogSearch, SearchOutcome, SearchService};
use mybibli::services::title::TitleService;
use sqlx::MySqlPool;

const ISBN: &str = "9782205001211";
const VCODE: &str = "V2201";

async fn search(
    pool: &MySqlPool,
    query: &str,
) -> Result<SearchOutcome, mybibli::error::AppError> {
    SearchService::search(pool, query, None, None, &None, &None, 1, false, false, false, None).await
}

async fn catalog(
    pool: &MySqlPool,
    query: &str,
) -> Result<Vec<mybibli::models::title::SearchResult>, mybibli::error::AppError> {
    SearchService::search_catalog(
        pool,
        &CatalogSearch {
            query: query.to_string(),
            page: 1,
            ..CatalogSearch::default()
        },
    )
    .await
    .map(|list| list.items)
}

/// A title with an ISBN and one volume labelled [`VCODE`].
async fn seed(pool: &MySqlPool) -> u64 {
    let (title, _) = TitleService::create_from_isbn(pool, ISBN, None, "en")
        .await
        .expect("create title");
    sqlx::query("INSERT INTO volumes (label, title_id, version) VALUES (?, ?, 1)")
        .bind(VCODE)
        .bind(title.id)
        .execute(pool)
        .await
        .expect("insert volume");
    title.id
}

/// Make the lookups that read `table` fail, as a real database failure
/// would: a statement on a missing table errors. The test database is the
/// test's own, and the table is put back afterwards.
async fn without_table(pool: &MySqlPool, table: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!("RENAME TABLE {table} TO {table}_gone")))
        .execute(pool)
        .await
        .expect("rename");
}

async fn restore_table(pool: &MySqlPool, table: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!("RENAME TABLE {table}_gone TO {table}")))
        .execute(pool)
        .await
        .expect("rename back");
}

#[sqlx::test(migrations = "./migrations")]
async fn exact_hits_propagate_a_lookup_error(pool: MySqlPool) {
    let id = seed(&pool).await;
    // The primary-contributor lookup is the only reader of this table on
    // these paths: each `Err` comes from building the item.
    without_table(&pool, "contributor_roles").await;

    assert!(search(&pool, ISBN).await.is_err(), "ISBN arm");
    assert!(search(&pool, VCODE).await.is_err(), "V-code arm");
    assert!(search(&pool, &format!("#{id}")).await.is_err(), "#id arm");
    assert!(catalog(&pool, ISBN).await.is_err(), "agent catalog search");
}

#[sqlx::test(migrations = "./migrations")]
async fn every_lookup_propagates_its_error(pool: MySqlPool) {
    seed(&pool).await;
    // One table per lookup: genre name, primary contributor, volume count,
    // tome memberships. The added dates read `volumes` too, after the
    // count, so no rename makes them fail alone: their `?` is the same
    // pattern, read in review. The ISBN lookup before them reads `titles`
    // only, so each `Err` comes from building the item.
    for table in ["genres", "contributor_roles", "volumes", "title_series"] {
        without_table(&pool, table).await;
        assert!(search(&pool, ISBN).await.is_err(), "{table}: web search");
        assert!(catalog(&pool, ISBN).await.is_err(), "{table}: agent search");
        restore_table(&pool, table).await;
    }
    assert!(search(&pool, ISBN).await.is_ok(), "every table back");
}

#[sqlx::test(migrations = "./migrations")]
async fn absent_data_still_gives_a_full_item(pool: MySqlPool) {
    let id = seed(&pool).await;
    // No credit at all, and the title's genre in the Trash.
    sqlx::query(
        "UPDATE genres SET deleted_at = NOW() WHERE id = (SELECT genre_id FROM titles WHERE id = ?)",
    )
    .bind(id)
    .execute(&pool)
    .await
    .expect("trash genre");

    for q in [ISBN.to_string(), VCODE.to_string(), format!("#{id}")] {
        match search(&pool, &q).await.expect("search") {
            SearchOutcome::Results(list) => {
                assert_eq!(list.items.len(), 1, "{q}");
                let item = &list.items[0];
                assert_eq!(item.id, id);
                assert_eq!(item.genre_name, "", "{q}");
                assert_eq!(item.primary_contributor, None, "{q}");
                assert_eq!(item.volume_count, 1, "{q}");
                assert!(item.tome_positions.is_empty(), "{q}");
                assert!(item.created_at.is_some() && item.last_added_at.is_some(), "{q}");
            }
            SearchOutcome::Redirect(url) => panic!("unexpected redirect to {url}"),
            SearchOutcome::TitleIdMiss(miss) => panic!("unexpected miss {miss:?}"),
        }
    }
    let items = catalog(&pool, ISBN).await.expect("catalog");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].genre_name, "");
    assert_eq!(items[0].primary_contributor, None);
    assert_eq!(items[0].volume_count, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_title_without_volumes_counts_zero(pool: MySqlPool) {
    let (title, _) = TitleService::create_from_isbn(&pool, ISBN, None, "en")
        .await
        .expect("create title");

    for q in [ISBN.to_string(), format!("#{}", title.id)] {
        match search(&pool, &q).await.expect("search") {
            SearchOutcome::Results(list) => {
                assert_eq!(list.items.len(), 1, "{q}");
                assert_eq!(list.items[0].volume_count, 0, "{q}");
            }
            SearchOutcome::Redirect(url) => panic!("unexpected redirect to {url}"),
            SearchOutcome::TitleIdMiss(miss) => panic!("unexpected miss {miss:?}"),
        }
    }
    let items = catalog(&pool, ISBN).await.expect("catalog");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].volume_count, 0);
}
