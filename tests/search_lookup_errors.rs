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
    SearchService::search(pool, query, None, None, &None, &None, 1, false, false, None).await
}

async fn catalog(pool: &MySqlPool, query: &str) -> Result<usize, mybibli::error::AppError> {
    SearchService::search_catalog(
        pool,
        &CatalogSearch {
            query: query.to_string(),
            page: 1,
            ..CatalogSearch::default()
        },
    )
    .await
    .map(|list| list.items.len())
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

#[sqlx::test(migrations = "./migrations")]
async fn exact_hits_propagate_a_lookup_error(pool: MySqlPool) {
    let id = seed(&pool).await;
    // The primary-contributor lookup joins this table: once it is gone,
    // that lookup fails with a statement error (a real database failure).
    sqlx::query("RENAME TABLE contributor_roles TO contributor_roles_gone")
        .execute(&pool)
        .await
        .expect("rename");

    assert!(search(&pool, ISBN).await.is_err(), "ISBN arm");
    assert!(search(&pool, VCODE).await.is_err(), "V-code arm");
    assert!(search(&pool, &format!("#{id}")).await.is_err(), "#id arm");
    assert!(catalog(&pool, ISBN).await.is_err(), "agent catalog search");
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
            }
            SearchOutcome::Redirect(url) => panic!("unexpected redirect to {url}"),
            SearchOutcome::TitleIdMiss(miss) => panic!("unexpected miss {miss:?}"),
        }
    }
    assert_eq!(catalog(&pool, ISBN).await.expect("catalog"), 1);
}
