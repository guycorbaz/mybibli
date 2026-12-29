//! #853 — the scheduled purge deletes a title with everything a scan and the
//! librarian attached to it, and one title that cannot go blocks no other.

use mybibli::db::DbPool;
use mybibli::error::AppError;
use mybibli::services::auto_purge::AutoPurgeService;
use mybibli::services::trash::TrashService;

async fn insert(pool: &DbPool, sql: &str) -> u64 {
    sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await.unwrap_or_else(|e| panic!("{sql}: {e}")).last_insert_id()
}

async fn title(pool: &DbPool, name: &str, days: u32) -> u64 {
    insert(
        pool,
        &format!(
            "INSERT INTO titles (title, media_type, genre_id, deleted_at) \
             VALUES ('{name}', 'book', 1, NOW() - INTERVAL {days} DAY)"
        ),
    )
    .await
}

async fn count(pool: &DbPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(pool).await.unwrap()
}

/// The links a title keeps while it is in the Trash.
async fn attach_everything(pool: &DbPool, id: u64) {
    let who = insert(pool, &format!("INSERT INTO contributors (name) VALUES ('C{id}')")).await;
    let series = insert(pool, &format!("INSERT INTO series (name) VALUES ('S{id}')")).await;
    let label = insert(pool, &format!("INSERT INTO labels (name) VALUES ('L{id}')")).await;
    for sql in [
        format!("INSERT INTO title_contributors (title_id, contributor_id, role_id) VALUES ({id}, {who}, (SELECT MIN(id) FROM contributor_roles))"),
        format!("INSERT INTO title_series (title_id, series_id, position_number) VALUES ({id}, {series}, 1)"),
        format!("INSERT INTO title_labels (title_id, label_id) VALUES ({id}, {label})"),
        format!("INSERT INTO pending_metadata_updates (title_id, session_token) VALUES ({id}, 's')"),
    ] {
        insert(pool, &sql).await;
    }
}

const LINKS: [&str; 4] =
    ["title_contributors", "title_series", "title_labels", "pending_metadata_updates"];

#[sqlx::test(migrations = "./migrations")]
async fn a_title_goes_with_its_links_and_only_after_30_days(pool: DbPool) {
    let old = title(&pool, "old", 31).await;
    let recent = title(&pool, "recent", 29).await;
    attach_everything(&pool, old).await;
    attach_everything(&pool, recent).await;

    let stats = AutoPurgeService::run_purge(&pool, None).await.unwrap();

    assert!(stats.errors.is_empty(), "{:?}", stats.errors);
    assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM titles WHERE id = {old}")).await, 0);
    assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM titles WHERE id = {recent}")).await, 1);
    for table in LINKS {
        assert_eq!(stats.per_table[table], 1, "{table}");
        let kept = format!("SELECT COUNT(*) FROM {table} WHERE title_id = {recent}");
        assert_eq!(count(&pool, &kept).await, 1, "{table}: a title still in the Trash keeps it");
    }
}

/// `sql` inserts a row put in the Trash 40 days ago (`{ago}`).
async fn trashed(pool: &DbPool, sql: &str) -> u64 {
    insert(pool, &sql.replace("{ago}", "NOW() - INTERVAL 40 DAY")).await
}

async fn volume(pool: &DbPool, title: u64, label: &str, deleted_at: &str) -> u64 {
    let id = insert(
        pool,
        &format!("INSERT INTO volumes (title_id, label, deleted_at) VALUES ({title}, '{label}', {deleted_at})"),
    )
    .await;
    let tag = insert(pool, &format!("INSERT INTO labels (name) VALUES ('of {label}')")).await;
    insert(pool, &format!("INSERT INTO volume_labels (volume_id, label_id) VALUES ({id}, {tag})")).await;
    id
}

async fn ids(pool: &DbPool, table: &str) -> Vec<u64> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT id FROM {table} WHERE deleted_at IS NOT NULL ORDER BY id")))
        .fetch_all(pool)
        .await
        .unwrap()
}

const OLD: &str = "NOW() - INTERVAL 40 DAY";

/// A returned loan stays on record: all it points to stays too, with its
/// links, and the other expired rows are purged all the same.
#[sqlx::test(migrations = "./migrations")]
async fn a_loan_on_record_keeps_its_own_and_blocks_no_other(pool: DbPool) {
    let lent = title(&pool, "lent", 40).await;
    let free = title(&pool, "free", 40).await;
    attach_everything(&pool, lent).await;
    let lent_volume = volume(&pool, lent, "V9001", OLD).await;
    volume(&pool, free, "V9002", OLD).await;
    let borrower = trashed(&pool, "INSERT INTO borrowers (name, deleted_at) VALUES ('B', {ago})").await;
    trashed(&pool, "INSERT INTO borrowers (name, deleted_at) VALUES ('never lent to', {ago})").await;
    insert(
        &pool,
        &format!("INSERT INTO loans (volume_id, borrower_id, returned_at) VALUES ({lent_volume}, {borrower}, NOW())"),
    )
    .await;

    let stats = AutoPurgeService::run_purge(&pool, None).await.unwrap();

    assert!(stats.errors.is_empty(), "{:?}", stats.errors);
    assert_eq!(ids(&pool, "titles").await, vec![lent]);
    assert_eq!(ids(&pool, "volumes").await, vec![lent_volume]);
    assert_eq!(ids(&pool, "borrowers").await, vec![borrower]);
    assert_eq!(stats.rows_kept, 3);
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM loans").await, 1);
    for table in LINKS.into_iter().chain(["volume_labels"]) {
        assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM {table}")).await, 1, "{table}");
    }
}

/// An error on one title rolls back that title only, links included.
#[sqlx::test(migrations = "./migrations")]
async fn an_error_on_one_title_stops_no_other(pool: DbPool) {
    let before = title(&pool, "before", 40).await;
    let bad = title(&pool, "bad", 40).await;
    attach_everything(&pool, bad).await;
    title(&pool, "after", 40).await;
    sqlx::raw_sql(
        "CREATE TRIGGER refuse_bad BEFORE DELETE ON titles FOR EACH ROW \
         IF OLD.title = 'bad' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'refused'; END IF",
    )
    .execute(&pool)
    .await
    .unwrap();

    let stats = AutoPurgeService::run_purge(&pool, None).await.unwrap();

    assert_eq!(ids(&pool, "titles").await, vec![bad], "title {before} is purged");
    assert_eq!((stats.errors.len(), stats.tables_errored, stats.rows_kept), (1, 1, 0));
    for table in LINKS {
        assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM {table}")).await, 1, "{table}");
    }
}

/// A run is bounded; the next one takes the rest.
#[sqlx::test(migrations = "./migrations")]
async fn a_large_backlog_goes_in_several_runs(pool: DbPool) {
    let rows = vec!["('bulk', 'book', 1, NOW() - INTERVAL 40 DAY)"; 1001].join(", ");
    insert(&pool, &format!("INSERT INTO titles (title, media_type, genre_id, deleted_at) VALUES {rows}")).await;
    let first = AutoPurgeService::run_purge(&pool, None).await.unwrap();
    assert_eq!((first.per_table["titles"], first.tables_capped), (1000, 1));
    let second = AutoPurgeService::run_purge(&pool, None).await.unwrap();
    assert_eq!((second.per_table["titles"], second.tables_capped), (1, 0));
}

/// An expired volume goes, its live title keeps everything.
#[sqlx::test(migrations = "./migrations")]
async fn a_purged_volume_leaves_its_live_title_alone(pool: DbPool) {
    let id = insert(&pool, "INSERT INTO titles (title, media_type, genre_id) VALUES ('live', 'book', 1)").await;
    attach_everything(&pool, id).await;
    volume(&pool, id, "V9003", OLD).await;
    let kept = volume(&pool, id, "V9004", "NULL").await;

    let stats = AutoPurgeService::run_purge(&pool, None).await.unwrap();

    assert!(stats.errors.is_empty(), "{:?}", stats.errors);
    assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM titles WHERE id = {id}")).await, 1);
    let volumes: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM volumes").fetch_all(&pool).await.unwrap();
    assert_eq!(volumes, vec![kept]);
    for table in LINKS.into_iter().chain(["volume_labels"]) {
        assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM {table}")).await, 1, "{table}");
    }
}

// ─── "Delete permanently" ──────────────────────────────────────────

#[sqlx::test(migrations = "./migrations")]
async fn delete_permanently_clears_the_labels_too(pool: DbPool) {
    let id = title(&pool, "labelled", 1).await;
    attach_everything(&pool, id).await;
    volume(&pool, id, "V9005", "NOW()").await;
    TrashService::permanent_delete(&pool, "titles", id, 1).await.unwrap();
    for table in LINKS.into_iter().chain(["volume_labels", "volumes"]) {
        assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM {table}")).await, 0, "{table}");
    }
}

/// A volume restored alone, or lent once, is never deleted with its title.
#[sqlx::test(migrations = "./migrations")]
async fn delete_permanently_refuses_a_title_whose_volume_is_used(pool: DbPool) {
    let restored = title(&pool, "restored copy", 1).await;
    volume(&pool, restored, "V9006", "NULL").await;
    let lent = title(&pool, "lent copy", 1).await;
    let lent_volume = volume(&pool, lent, "V9007", "NOW()").await;
    let borrower = insert(&pool, "INSERT INTO borrowers (name) VALUES ('B')").await;
    insert(
        &pool,
        &format!("INSERT INTO loans (volume_id, borrower_id, returned_at) VALUES ({lent_volume}, {borrower}, NOW())"),
    )
    .await;
    // English or French, as the default locale of the process decides.
    let (in_use, loan) = (["in use", "en service"], ["a loan", "un prêt"]);
    for (table, id, why) in
        [("titles", restored, in_use), ("titles", lent, loan), ("volumes", lent_volume, loan)]
    {
        match TrashService::permanent_delete(&pool, table, id, 1).await {
            Err(AppError::Conflict(msg)) => {
                assert!(why.iter().any(|w| msg.contains(w)), "{table} {id}: {msg}")
            }
            other => panic!("{table} {id}: {:?}", other.map(|_| ())),
        }
    }
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM volumes").await, 2);
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM volume_labels").await, 2);
}
