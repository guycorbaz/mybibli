//! Story 22-4 (#722) — the remaining items of the 19-3 review: a
//! find-or-create never links to a contributor trashed meanwhile, the
//! Trash restore and the live-name insert lock what they name, and a
//! contributor name is limited in characters, as its column.

use std::time::Duration;

use mybibli::db::DbPool;
use mybibli::services::contributor::ContributorService;

async fn insert(pool: &DbPool, name: &str) -> u64 {
    sqlx::query("INSERT INTO contributors (name) VALUES (?)")
        .bind(name)
        .execute(pool)
        .await
        .unwrap()
        .last_insert_id()
}

/// Item 2 — the name read sees a contributor whose trashing is not yet
/// committed; the share-locked re-read by primary key waits for it, sees
/// it gone, and the find-or-create creates a new live contributor.
#[sqlx::test(migrations = "./migrations")]
async fn a_find_or_create_never_returns_a_contributor_trashed_meanwhile(pool: DbPool) {
    let old = insert(&pool, "Raymond Macherot").await;
    let mut deleting = pool.begin().await.unwrap();
    sqlx::query("UPDATE contributors SET deleted_at = NOW() WHERE id = ?")
        .bind(old)
        .execute(&mut *deleting)
        .await
        .unwrap();

    let p = pool.clone();
    let mut found =
        tokio::spawn(async move { ContributorService::find_or_create(&p, "Raymond Macherot").await });
    assert!(
        tokio::time::timeout(Duration::from_millis(300), &mut found).await.is_err(),
        "the re-read waits on the row being trashed"
    );
    deleting.commit().await.unwrap();

    let resolved = found.await.unwrap().unwrap();
    assert_ne!(resolved.id, old, "never the trashed contributor");
    let live: Option<u64> =
        sqlx::query_scalar("SELECT id FROM contributors WHERE id = ? AND deleted_at IS NULL")
            .bind(resolved.id)
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert_eq!(live, Some(resolved.id));
}

/// Item 2 (review) — a contributor renamed since the name read is not
/// this name's: the find-or-create creates the name instead.
#[sqlx::test(migrations = "./migrations")]
async fn a_find_or_create_never_returns_a_contributor_renamed_meanwhile(pool: DbPool) {
    let old = insert(&pool, "Maurice Tillieux").await;
    let mut renaming = pool.begin().await.unwrap();
    sqlx::query("UPDATE contributors SET name = 'M. Tillieux' WHERE id = ?")
        .bind(old)
        .execute(&mut *renaming)
        .await
        .unwrap();
    let p = pool.clone();
    let mut found =
        tokio::spawn(async move { ContributorService::find_or_create(&p, "Maurice Tillieux").await });
    assert!(
        tokio::time::timeout(Duration::from_millis(300), &mut found).await.is_err(),
        "the re-read waits on the row being renamed"
    );
    renaming.commit().await.unwrap();
    let resolved = found.await.unwrap().unwrap();
    assert_ne!(resolved.id, old, "never the renamed contributor");
    assert_eq!(resolved.name, "Maurice Tillieux");
}

/// Item 3 (Rule #22) — a Trash restore locks its row by primary key (no
/// range on `idx_*_deleted_at`): a restore of another trashed row of the
/// same table does not wait for it. On `borrowers`, a table with no other
/// unique key (a contributor's restore also writes the live-name key, whose
/// gaps are item 6's).
#[sqlx::test(migrations = "./migrations")]
async fn a_trash_restore_does_not_lock_other_trashed_rows(pool: DbPool) {
    let mut ids = Vec::new();
    for name in ["Restore Lock A", "Restore Lock B", "Restore Lock C"] {
        let id = sqlx::query("INSERT INTO borrowers (name) VALUES (?)")
            .bind(name)
            .execute(&pool)
            .await
            .unwrap()
            .last_insert_id();
        // Trashed at the same instant: one range of the deleted_at index.
        sqlx::query(
            "UPDATE borrowers SET deleted_at = '2026-12-01 10:00:00', version = 2 WHERE id = ?",
        )
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
        ids.push(id);
    }
    let (a, b, c) = (ids[0], ids[1], ids[2]);

    // A restore of `b` (the same statement), uncommitted.
    let mut holding = pool.begin().await.unwrap();
    let held = sqlx::query(
        "UPDATE borrowers FORCE INDEX (PRIMARY) SET deleted_at = NULL, version = version + 1 \
         WHERE id = ? AND deleted_at IS NOT NULL AND version = ?",
    )
    .bind(b)
    .bind(2)
    .execute(&mut *holding)
    .await
    .unwrap();
    assert_eq!(held.rows_affected(), 1);

    for id in [a, c] {
        let restored = tokio::time::timeout(
            Duration::from_secs(5),
            mybibli::services::trash::TrashService::restore(&pool, "borrowers", id, 2),
        )
        .await
        .expect("a restore of another row must not wait for the lock");
        assert!(restored.is_ok(), "{restored:?}");
    }
    holding.rollback().await.unwrap();
}

/// Item 6 (Rule #22) — the live-name insert of a new contributor, held
/// uncommitted, does not block the insert of a name in another gap of the
/// key.
#[sqlx::test(migrations = "./migrations")]
async fn a_new_name_insert_does_not_lock_a_name_in_another_gap(pool: DbPool) {
    for name in ["Aaa Lock", "Mmm Lock", "Zzz Lock"] {
        insert(&pool, name).await;
    }
    let mut holding = pool.begin().await.unwrap();
    ContributorService::find_or_create_in(&mut holding, "Bbb Lock").await.unwrap();

    let far = tokio::time::timeout(
        Duration::from_secs(5),
        ContributorService::find_or_create(&pool, "Ttt Lock"),
    )
    .await
    .expect("an insert in another gap must not wait");
    assert!(far.is_ok(), "{far:?}");
    holding.rollback().await.unwrap();
}

/// Item 4 — the limit is 255 characters, as `contributors.name
/// VARCHAR(255)` (utf8mb4) counts them: 255 accented characters (510
/// bytes) are accepted, 256 refused, and nothing is truncated.
#[sqlx::test(migrations = "./migrations")]
async fn a_contributor_name_is_limited_in_characters(pool: DbPool) {
    let long = "é".repeat(255);
    let created = ContributorService::find_or_create(&pool, &long).await.unwrap();
    assert_eq!(created.name, long, "stored whole");
    let refused = ContributorService::find_or_create(&pool, &"é".repeat(256)).await;
    assert!(
        matches!(refused, Err(mybibli::error::AppError::BadRequest(_))),
        "refused as too long: {refused:?}"
    );
}
