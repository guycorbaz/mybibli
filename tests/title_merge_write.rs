//! Story 23-6 (#591) — the merge of two titles: what moves, what is chosen,
//! and the interleavings of the story file (I1 … I12, Rule #22).

use std::path::Path;
use std::time::Duration;

use axum::http::StatusCode;
use mybibli::db::DbPool;
use mybibli::error::AppError;
use mybibli::metadata::provider::MetadataResult;
use mybibli::models::contributor::TitleContributorModel;
use mybibli::models::title::TitleModel;
use mybibli::services::acceptance::AcceptOutcome;
use mybibli::services::cover_consistency::Actor;
use mybibli::services::loans::LoanService;
use mybibli::services::maintenance::{Maintenance, scoped};
use mybibli::services::title::TitleService;
use mybibli::services::title_merge::{MergeOutcome, MergeRequest, Merged, Refusal, compare, merge, parse_choices};
use mybibli::services::volume::VolumeService;
use mybibli::tasks::metadata_fetch::{do_update, store_fetched_cover};

use crate::common::state::{StateExt, state_with_pool};
use crate::common::web::{Browser, seed_admin, seed_librarian};
use crate::title_merge::{insert, pair, title};

async fn actor(pool: &DbPool) -> Actor {
    let user_id = sqlx::query_scalar("SELECT MIN(id) FROM users").fetch_one(pool).await.unwrap();
    Actor { user_id, username: "admin".into(), role: "admin".into() }
}

async fn stored(pool: &DbPool, id: u64) -> TitleModel {
    TitleModel::find_by_id(pool, id).await.unwrap().expect("a live title")
}

/// The merge as the page would post it now.
async fn request(pool: &DbPool, kept: u64, duplicate: u64, choices: &[(&str, &str)]) -> MergeRequest {
    MergeRequest {
        kept_id: kept,
        kept_version: stored(pool, kept).await.version,
        duplicate_id: duplicate,
        duplicate_version: stored(pool, duplicate).await.version,
        shown: compare(pool, kept, duplicate).await.unwrap().unwrap().shown_state(),
        choices: parse_choices(choices.iter().copied()).unwrap(),
        proposal: None,
    }
}

async fn run(pool: &DbPool, request: MergeRequest) -> MergeOutcome {
    merge(pool, Path::new("/nonexistent"), request, actor(pool).await).await.unwrap()
}

fn merged(outcome: MergeOutcome) -> Merged {
    match outcome {
        MergeOutcome::Merged(m) => m,
        other => panic!("{other:?}"),
    }
}

async fn count(pool: &DbPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"))
}

async fn live_volumes(pool: &DbPool, title: u64) -> Vec<String> {
    sqlx::query_scalar("SELECT label FROM volumes WHERE title_id = ? AND deleted_at IS NULL ORDER BY label")
        .bind(title)
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn credited(pool: &DbPool, title: u64) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT c.name FROM title_contributors tc JOIN contributors c ON c.id = tc.contributor_id \
         WHERE tc.title_id = ? AND tc.deleted_at IS NULL ORDER BY c.name",
    )
    .bind(title)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn audits(pool: &DbPool) -> i64 {
    count(pool, "SELECT COUNT(*) FROM admin_audit WHERE action = 'title_merge'").await
}

/// Everything of the duplicate follows; the kept title's values stay, and
/// the choices are marked as made by hand.
#[sqlx::test(migrations = "./migrations")]
async fn everything_of_the_duplicate_follows_the_kept_title(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let moving = count(&pool, "SELECT CAST(id AS SIGNED) FROM series WHERE name = 'Moving series'").await;
    let shared = count(&pool, "SELECT CAST(id AS SIGNED) FROM series WHERE name = 'Shared series'").await;
    // Two settled tomes: one on the place that moves, one on the duplicate's
    // place in the shared series, which the kept title does not hold.
    let settled = insert(&pool, &format!("INSERT INTO series_expected_tomes (series_id, position, title, settled_title_id) VALUES ({moving}, 3, 'Tome', {duplicate})")).await;
    let gap = insert(&pool, &format!("INSERT INTO series_expected_tomes (series_id, position, title, settled_title_id) VALUES ({shared}, 4, 'Tome', {duplicate})")).await;
    insert(&pool, &format!("INSERT INTO metadata_fetch_retries (title_id, attempts, next_attempt_at) VALUES ({duplicate}, 1, NOW())")).await;
    let key = insert_key(&pool).await;
    let proposal = pending_cover(&pool, key, duplicate).await;
    let other = pending_cover(&pool, key, kept).await;

    let choices = [("title", "kept"), ("media_type", "duplicate"), ("isbn", "duplicate"), ("publisher", "kept"), ("contributors", "both")];
    let m = merged(run(&pool, request(&pool, kept, duplicate, &choices).await).await);
    assert_eq!((m.kept_name.as_str(), m.duplicate_name.as_str(), m.cover_failed), ("Le <Phare>", "Le phare", false));

    let t = stored(&pool, kept).await;
    assert_eq!((t.title.as_str(), t.media_type.as_str(), t.publisher.as_deref()), ("Le <Phare>", "bd", Some("Dupuis")));
    assert_eq!(t.isbn.as_deref(), Some("9782070360246"));
    assert_eq!(t.parsed_manually_edited_fields(), ["contributors", "isbn", "media_type", "publisher", "title"]);
    assert_eq!(credited(&pool, kept).await, ["Kept Author", "Other Author"]);

    assert!(TitleModel::find_by_id(&pool, duplicate).await.unwrap().is_none(), "in the Trash");
    assert_eq!(live_volumes(&pool, kept).await, ["V7001"]);
    assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM volumes WHERE title_id = {duplicate}")).await, 0, "the volume in the Trash too");
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM loans WHERE returned_at IS NULL AND deleted_at IS NULL").await, 1);
    let places: Vec<(i64, i32)> = sqlx::query_as(
        "SELECT CAST(series_id AS SIGNED), position_number FROM title_series WHERE title_id = ? AND deleted_at IS NULL ORDER BY series_id",
    )
    .bind(kept)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(places, [(shared, 3), (moving, 3)]);
    let settled_by = |tome: u64| format!("SELECT CAST(settled_title_id AS SIGNED) FROM series_expected_tomes WHERE id = {tome}");
    assert_eq!(count(&pool, &settled_by(settled)).await, kept as i64);
    assert_eq!(count(&pool, &settled_by(gap)).await, duplicate as i64, "reads as a gap: its title is in the Trash");
    assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM title_labels WHERE title_id = {kept} AND deleted_at IS NULL")).await, 2);
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM metadata_fetch_retries WHERE deleted_at IS NULL").await, 0);
    let status = |id: u64| format!("SELECT COUNT(*) FROM proposals WHERE id = {id} AND status = 'pending'");
    assert_eq!(count(&pool, &status(proposal)).await, 0, "I8: outdated");
    assert_eq!(count(&pool, &status(other)).await, 1, "the kept title's follow the usual rules");
    assert_eq!(audits(&pool).await, 1);
}

async fn insert_key(pool: &DbPool) -> u64 {
    insert(pool, "INSERT INTO api_keys (label, key_hash, key_prefix, scope) VALUES ('tm', 'h', 'mybibli_pr_x', 'propose')").await
}

async fn proposal(pool: &DbPool, key: u64, kind: &str, title: u64, values: &str) -> u64 {
    let p = insert(pool, &format!("INSERT INTO proposals (kind, api_key_id, sources) VALUES ('{kind}', {key}, '[]')")).await;
    insert(pool, &format!("INSERT INTO proposal_items (proposal_id, target_table, target_id, target_version, proposed_values) VALUES ({p}, 'titles', {title}, 1, '{values}')")).await;
    p
}

async fn pending_cover(pool: &DbPool, key: u64, title: u64) -> u64 {
    proposal(pool, key, "cover", title, r#"{"line":"cover"}"#).await
}

/// The duplicate's list replaces the kept one; a field without a posted
/// choice keeps the kept title's value and no mark.
#[sqlx::test(migrations = "./migrations")]
async fn the_duplicates_values_and_contributors_may_be_chosen(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let choices = [("title", "duplicate"), ("contributors", "duplicate"), ("publisher", "duplicate")];
    let m = merged(run(&pool, request(&pool, kept, duplicate, &choices).await).await);
    assert_eq!(m.kept_name, "Le phare");
    let t = stored(&pool, kept).await;
    assert_eq!((t.title.as_str(), t.publisher, t.isbn), ("Le phare", None, None));
    assert_eq!(credited(&pool, kept).await, ["Other Author"]);
    assert_eq!(serde_json::from_str::<Vec<String>>(t.manually_edited_fields.as_deref().unwrap()).unwrap(), ["contributors", "publisher", "title"]);
    // The chosen list is the last word: a download adds no author (23-9).
    let metadata = MetadataResult { title: Some("T".into()), authors: vec!["Downloaded".into()], ..Default::default() };
    let before = credited(&pool, kept).await;
    mybibli::tasks::metadata_fetch::update_title_from_metadata(&pool, kept, &metadata).await.unwrap();
    assert_eq!(credited(&pool, kept).await, before);
}

/// A corrected list follows although both are equal and nothing is chosen; a
/// download that read the title before the merge adds no author either.
#[sqlx::test(migrations = "./migrations")]
async fn a_corrected_list_stays_corrected_after_the_merge(pool: DbPool) {
    let kept = title(&pool, "T", "book", None, None).await;
    let duplicate = title(&pool, "T", "book", None, None).await;
    let mark = |id: u64| format!("UPDATE titles SET manually_edited_fields = '[\"contributors\"]', version = version + 1 WHERE id = {id}");
    sqlx::query(sqlx::AssertSqlSafe(mark(duplicate))).execute(&pool).await.unwrap();
    merged(run(&pool, request(&pool, kept, duplicate, &[]).await).await);
    assert_eq!(stored(&pool, kept).await.parsed_manually_edited_fields(), ["contributors"]);
    let metadata = MetadataResult { title: Some("T".into()), authors: vec!["Downloaded".into()], ..Default::default() };
    mybibli::tasks::metadata_fetch::update_title_from_metadata(&pool, kept, &metadata).await.unwrap();
    assert!(credited(&pool, kept).await.is_empty());

    // Marked after the download read the title, before it writes.
    let other = title(&pool, "O", "book", None, None).await;
    let mut held = hold(&pool, format!("SELECT id FROM titles WHERE id = {other} FOR UPDATE")).await;
    let p = pool.clone();
    let mut fetching =
        tokio::spawn(async move { mybibli::tasks::metadata_fetch::update_title_from_metadata(&p, other, &metadata).await });
    waits(&mut fetching, "the download").await;
    sqlx::query(sqlx::AssertSqlSafe(mark(other))).execute(&mut *held).await.unwrap();
    held.commit().await.unwrap();
    fetching.await.unwrap().unwrap();
    assert!(credited(&pool, other).await.is_empty());
}

/// The cover is a file: copied under the kept title's name, or reported (I11).
#[sqlx::test(migrations = "./migrations")]
async fn the_chosen_cover_is_copied_or_reported(pool: DbPool) {
    for file_present in [true, false] {
        let covers = tempfile::tempdir().unwrap();
        let kept = title(&pool, "Cover", "book", None, None).await;
        let duplicate = title(&pool, "Cover", "book", None, None).await;
        for id in [kept, duplicate] {
            sqlx::query("UPDATE titles SET cover_image_url = ? WHERE id = ?")
                .bind(format!("/covers/{id}.jpg"))
                .bind(id)
                .execute(&pool)
                .await
                .unwrap();
        }
        std::fs::write(covers.path().join(format!("{kept}.jpg")), b"kept").unwrap();
        if file_present {
            std::fs::write(covers.path().join(format!("{duplicate}.jpg")), b"duplicate").unwrap();
        }
        let request = request(&pool, kept, duplicate, &[("cover", "duplicate")]).await;
        let m = merged(merge(&pool, covers.path(), request, actor(&pool).await).await.unwrap());
        assert_eq!(m.cover_failed, !file_present);
        let t = stored(&pool, kept).await;
        let (file, marks): (&[u8], &[&str]) = if file_present { (b"duplicate", &["cover_image_url"]) } else { (b"kept", &[]) };
        assert_eq!(std::fs::read(covers.path().join(format!("{kept}.jpg"))).unwrap(), file);
        assert_eq!(t.parsed_manually_edited_fields(), marks);
        let address = t.cover_image_url.unwrap();
        assert_eq!(address.starts_with(&format!("/covers/{kept}.jpg?v=")), file_present, "{address}");
        assert!(address.starts_with(&format!("/covers/{kept}.jpg")), "{address}");
    }
}

/// I5, I7, I9, I12 — a record changed or gone since the page was shown.
#[sqlx::test(migrations = "./migrations")]
async fn a_changed_or_deleted_record_refuses_the_merge(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    // I5: a real background update of the duplicate.
    let shown = request(&pool, kept, duplicate, &[]).await;
    let metadata = MetadataResult { publisher: Some("BnF".into()), ..MetadataResult::default() };
    assert_eq!(do_update(&pool, duplicate, &metadata, &stored(&pool, duplicate).await).await.unwrap(), 1);
    assert_eq!(run(&pool, shown).await, MergeOutcome::Changed);

    // I7, I12: any change of the kept title moves its version.
    let shown = request(&pool, kept, duplicate, &[]).await;
    assert_eq!(do_update(&pool, kept, &metadata, &stored(&pool, kept).await).await.unwrap(), 1);
    assert_eq!(run(&pool, shown).await, MergeOutcome::Changed);

    // I12: the rule itself, under the locks.
    sqlx::query("UPDATE titles SET isbn = '9780134685991' WHERE id = ?").bind(kept).execute(&pool).await.unwrap();
    let forged = request(&pool, kept, duplicate, &[]).await;
    assert_eq!(run(&pool, forged).await, MergeOutcome::Refused(Refusal::Code("ISBN")));
    sqlx::query("UPDATE titles SET isbn = NULL WHERE id = ?").bind(kept).execute(&pool).await.unwrap();

    // I9: the kept title deleted.
    let shown = request(&pool, kept, duplicate, &[]).await;
    TitleService::delete_without_volumes(&pool, kept, "en").await.unwrap();
    assert_eq!(run(&pool, shown).await, MergeOutcome::Changed);
    assert_eq!(live_volumes(&pool, duplicate).await, ["V7001"], "nothing was written");
    assert_eq!(audits(&pool).await, 0);
}

/// Hold a row so that a merge stops after it locked both titles.
async fn hold(pool: &DbPool, sql: String) -> sqlx::Transaction<'static, sqlx::MySql> {
    let mut tx = pool.begin().await.unwrap();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).fetch_all(&mut *tx).await.unwrap();
    assert_eq!(rows.len(), 1, "{sql}");
    tx
}

async fn waits<T>(task: &mut tokio::task::JoinHandle<T>, what: &str) {
    assert!(tokio::time::timeout(Duration::from_millis(300), task).await.is_err(), "{what} waits");
}

/// I1, I2 — a volume added before the merge moves; one added during it is
/// refused, never left on a title in the Trash.
#[sqlx::test(migrations = "./migrations")]
async fn a_volume_added_around_the_merge_is_never_lost(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let shown = request(&pool, kept, duplicate, &[]).await;
    VolumeService::create_volume_in(&pool, "V7003", duplicate, "en").await.unwrap();
    let held = hold(&pool, "SELECT id FROM volumes WHERE label = 'V7001' FOR UPDATE".into()).await;
    let (p, who) = (pool.clone(), actor(&pool).await);
    let mut merging = tokio::spawn(async move { merge(&p, Path::new("/nonexistent"), shown, who).await });
    waits(&mut merging, "the merge").await;
    let p = pool.clone();
    let mut adding = tokio::spawn(async move { VolumeService::create_volume_in(&p, "V7004", duplicate, "en").await });
    waits(&mut adding, "the add").await;
    held.commit().await.unwrap();
    merged(merging.await.unwrap().unwrap());
    assert!(matches!(adding.await.unwrap(), Err(AppError::NotFound(_))));
    assert_eq!(live_volumes(&pool, kept).await, ["V7001", "V7003"]);
    assert_eq!(live_volumes(&pool, duplicate).await, Vec::<String>::new());
}

/// I3, I4 — a loan and a return begun while the merge runs.
#[sqlx::test(migrations = "./migrations")]
async fn a_loan_or_a_return_during_the_merge_stays_on_its_volume(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let free = insert(&pool, &format!("INSERT INTO volumes (title_id, label) VALUES ({duplicate}, 'V7005')")).await;
    let borrower: u64 = sqlx::query_scalar("SELECT id FROM borrowers").fetch_one(&pool).await.unwrap();
    let loan: u64 = sqlx::query_scalar("SELECT id FROM loans").fetch_one(&pool).await.unwrap();
    // The merge moves both volumes, then stops on the label it adds.
    let held = hold(&pool, "SELECT id FROM labels WHERE name = 'Moving label' FOR UPDATE".into()).await;
    let shown = request(&pool, kept, duplicate, &[]).await;
    let (p, who) = (pool.clone(), actor(&pool).await);
    let mut merging = tokio::spawn(async move { merge(&p, Path::new("/nonexistent"), shown, who).await });
    waits(&mut merging, "the merge").await;
    let p = pool.clone();
    let mut lending = tokio::spawn(async move { LoanService::register_loan(&p, free, borrower).await });
    let p = pool.clone();
    let mut returning = tokio::spawn(async move { LoanService::return_loan(&p, loan).await });
    waits(&mut lending, "the loan").await;
    waits(&mut returning, "the return").await;
    held.commit().await.unwrap();
    merged(merging.await.unwrap().unwrap());
    lending.await.unwrap().unwrap();
    returning.await.unwrap().unwrap();
    assert_eq!(live_volumes(&pool, kept).await, ["V7001", "V7005"]);
    let active: Vec<u64> = sqlx::query_scalar("SELECT volume_id FROM loans WHERE returned_at IS NULL AND deleted_at IS NULL")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(active, [free]);
}

/// I6 — a fetch of the duplicate that ends after the merge writes nothing.
#[sqlx::test(migrations = "./migrations")]
async fn a_fetch_ending_after_the_merge_writes_nothing(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let snapshot = stored(&pool, duplicate).await;
    merged(run(&pool, request(&pool, kept, duplicate, &[]).await).await);
    let after = stored(&pool, kept).await.version;
    let covers = tempfile::tempdir().unwrap();
    let metadata = MetadataResult { publisher: Some("BnF".into()), ..MetadataResult::default() };
    assert_eq!(do_update(&pool, duplicate, &metadata, &snapshot).await.unwrap(), 0);
    assert!(!store_fetched_cover(&pool, duplicate, covers.path(), b"jpeg").await.unwrap());
    assert_eq!(std::fs::read_dir(covers.path()).unwrap().count(), 0);
    assert_eq!(stored(&pool, kept).await.version, after);
}

/// I10 — two administrators merge the same pair, each the other way round.
#[sqlx::test(migrations = "./migrations")]
async fn of_two_opposite_merges_one_is_refused(pool: DbPool) {
    let (a, b) = pair(&pool).await;
    insert(&pool, &format!("INSERT INTO volumes (title_id, label) VALUES ({a}, 'V7006')")).await;
    let (one, other) = (request(&pool, a, b, &[]).await, request(&pool, b, a, &[]).await);
    let (one, other) = tokio::join!(run(&pool, one), run(&pool, other));
    let kept = match (&one, &other) {
        (MergeOutcome::Merged(_), MergeOutcome::Changed) => a,
        (MergeOutcome::Changed, MergeOutcome::Merged(_)) => b,
        both => panic!("{both:?}"),
    };
    assert_eq!(live_volumes(&pool, kept).await, ["V7001", "V7006"]);
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM titles WHERE deleted_at IS NULL").await, 1);
    assert_eq!(audits(&pool).await, 1);
}

/// I13 — what has a choice but moves no version: a credit added or removed by
/// hand, the author a fetch credits, the cover it stores.
#[sqlx::test(migrations = "./migrations")]
async fn a_credit_or_a_cover_changed_since_the_page_refuses_the_merge(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let versions = (stored(&pool, kept).await.version, stored(&pool, duplicate).await.version);
    let (person, role): (u64, u64) = sqlx::query_as("SELECT contributor_id, role_id FROM title_contributors WHERE title_id = ?")
        .bind(duplicate)
        .fetch_one(&pool)
        .await
        .unwrap();
    // Added by hand (the background author goes through the same table).
    let shown = request(&pool, kept, duplicate, &[("contributors", "duplicate")]).await;
    TitleContributorModel::add_to_title(&pool, kept, person, role).await.unwrap();
    assert_eq!(run(&pool, shown).await, MergeOutcome::Changed);
    // Removed by hand.
    let shown = request(&pool, kept, duplicate, &[]).await;
    let credit: u64 = sqlx::query_scalar("SELECT id FROM title_contributors WHERE title_id = ? AND contributor_id = ?")
        .bind(kept)
        .bind(person)
        .fetch_one(&pool)
        .await
        .unwrap();
    TitleContributorModel::remove_from_title(&pool, credit).await.unwrap();
    assert_eq!(run(&pool, shown).await, MergeOutcome::Changed);
    // The duplicate's cover arrives.
    let covers = tempfile::tempdir().unwrap();
    let shown = request(&pool, kept, duplicate, &[]).await;
    assert!(store_fetched_cover(&pool, duplicate, covers.path(), b"jpeg").await.unwrap());
    assert_eq!(run(&pool, shown).await, MergeOutcome::Changed);

    assert_eq!((stored(&pool, kept).await.version, stored(&pool, duplicate).await.version), versions);
    assert_eq!(credited(&pool, kept).await, ["Kept Author"]);
    merged(run(&pool, request(&pool, kept, duplicate, &[]).await).await);
}

/// I14 — a credit removed during the merge waits: it is not brought back.
#[sqlx::test(migrations = "./migrations")]
async fn a_credit_removed_during_the_merge_stays_removed(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let own: u64 = sqlx::query_scalar("SELECT id FROM title_contributors WHERE title_id = ?").bind(kept).fetch_one(&pool).await.unwrap();
    let held = hold(&pool, "SELECT id FROM labels WHERE name = 'Moving label' FOR UPDATE".into()).await;
    let shown = request(&pool, kept, duplicate, &[("contributors", "both")]).await;
    let (p, who) = (pool.clone(), actor(&pool).await);
    let mut merging = tokio::spawn(async move { merge(&p, Path::new("/nonexistent"), shown, who).await });
    waits(&mut merging, "the merge").await;
    let p = pool.clone();
    let mut removing = tokio::spawn(async move { TitleContributorModel::remove_from_title(&p, own).await });
    waits(&mut removing, "the removal").await;
    held.commit().await.unwrap();
    merged(merging.await.unwrap().unwrap());
    removing.await.unwrap().unwrap();
    assert_eq!(credited(&pool, kept).await, ["Other Author"]);
}

/// I15 — a volume moved by hand locks the volume, then the title: the reverse
/// of the merge. Whoever loses the deadlock runs again.
#[sqlx::test(migrations = "./migrations")]
async fn a_volume_move_crossing_the_merge_never_fails_on_the_deadlock(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let (volume, version): (u64, i32) = sqlx::query_as("SELECT id, version FROM volumes WHERE label = 'V7001'").fetch_one(&pool).await.unwrap();
    // Both titles locked, the volumes not yet.
    let held = hold(&pool, format!("SELECT id FROM title_contributors WHERE title_id = {duplicate} FOR UPDATE")).await;
    let shown = request(&pool, kept, duplicate, &[]).await;
    let (p, who) = (pool.clone(), actor(&pool).await);
    let mut merging = tokio::spawn(async move { merge(&p, Path::new("/nonexistent"), shown, who).await });
    waits(&mut merging, "the merge").await;
    let p = pool.clone();
    let mut moving = tokio::spawn(async move { VolumeService::move_to_title(&p, volume, version, Some(kept), None, "en").await });
    waits(&mut moving, "the move").await;
    held.commit().await.unwrap();
    merged(merging.await.unwrap().unwrap());
    // Moved first, or refused because the merge had moved it.
    let moved = moving.await.unwrap();
    assert!(matches!(moved, Ok(_) | Err(AppError::Conflict(_))), "{moved:?}");
    assert_eq!(live_volumes(&pool, kept).await, ["V7001"]);
}

/// I16 — a restore started since the request: nothing is written. A restore
/// begun during the merge waits for it.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_and_a_restore_never_cross(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let maintenance = std::sync::Arc::new(Maintenance::new());
    let shown = request(&pool, kept, duplicate, &[]).await;
    let (m, p, r, who) = (maintenance.clone(), pool.clone(), shown.clone(), actor(&pool).await);
    let late = scoped(&maintenance, async move {
        let restore = m.begin(Duration::from_secs(1)).await.unwrap();
        drop(restore);
        merge(&p, Path::new("/nonexistent"), r, who).await
    });
    assert!(matches!(late.await, Err(AppError::Internal(_))));
    assert_eq!(audits(&pool).await, 0);

    let held = hold(&pool, "SELECT id FROM labels WHERE name = 'Moving label' FOR UPDATE".into()).await;
    let (p, who) = (pool.clone(), actor(&pool).await);
    let mut merging = tokio::spawn(scoped(&maintenance, async move { merge(&p, Path::new("/nonexistent"), shown, who).await }));
    waits(&mut merging, "the merge").await;
    // The client leaves: its request ends, the merge goes on.
    merging.abort();
    let _ = merging.await;
    let m = maintenance.clone();
    let mut restoring = tokio::spawn(async move { m.begin(Duration::from_secs(10)).await.is_ok() });
    waits(&mut restoring, "the restore").await;
    assert_eq!(audits(&pool).await, 0);
    held.commit().await.unwrap();
    assert!(restoring.await.unwrap());
    assert_eq!(audits(&pool).await, 1, "the merge ended before the restore began");
}

/// I3 — the other order: the loan has its volume before the merge.
#[sqlx::test(migrations = "./migrations")]
async fn a_loan_begun_before_the_merge_follows_its_volume(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let free = insert(&pool, &format!("INSERT INTO volumes (title_id, label) VALUES ({duplicate}, 'V7005')")).await;
    let borrower: u64 = sqlx::query_scalar("SELECT id FROM borrowers").fetch_one(&pool).await.unwrap();
    // The statements of `LoanService::register_loan`, stopped before its commit.
    let mut lending = pool.begin().await.unwrap();
    sqlx::query("UPDATE volumes SET location_id = NULL WHERE id = ?").bind(free).execute(&mut *lending).await.unwrap();
    sqlx::query("INSERT INTO loans (volume_id, borrower_id) VALUES (?, ?)").bind(free).bind(borrower).execute(&mut *lending).await.unwrap();
    let shown = request(&pool, kept, duplicate, &[]).await;
    let (p, who) = (pool.clone(), actor(&pool).await);
    let mut merging = tokio::spawn(async move { merge(&p, Path::new("/nonexistent"), shown, who).await });
    waits(&mut merging, "the merge").await;
    lending.commit().await.unwrap();
    merged(merging.await.unwrap().unwrap());
    assert_eq!(live_volumes(&pool, kept).await, ["V7001", "V7005"]);
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM loans WHERE returned_at IS NULL AND deleted_at IS NULL").await, 2);
}

/// I7, I8 — a proposal really accepted: before the merge on the kept title,
/// after it on the absorbed one, should its mark have failed.
#[sqlx::test(migrations = "./migrations")]
async fn an_acceptance_around_the_merge(pool: DbPool) {
    seed_librarian(&pool, "tm_librarian").await;
    let user: u64 = sqlx::query_scalar("SELECT id FROM users WHERE username = 'tm_librarian'").fetch_one(&pool).await.unwrap();
    let (kept, duplicate) = pair(&pool).await;
    let key = insert_key(&pool).await;
    let version = |p: u64| format!("SELECT CAST(version AS SIGNED) FROM proposals WHERE id = {p}");

    let subtitle = proposal(&pool, key, "metadata", kept, r#"{"line":"field","field":"subtitle","current":null,"proposed":"Roman"}"#).await;
    let shown = request(&pool, kept, duplicate, &[]).await;
    let v = count(&pool, &version(subtitle)).await as i32;
    let accepted = mybibli::services::metadata_acceptance::accept(&pool, subtitle, user, v).await.unwrap();
    assert!(matches!(accepted, AcceptOutcome::Accepted(_)), "{accepted:?}");
    assert_eq!(run(&pool, shown).await, MergeOutcome::Changed);

    let label = insert(&pool, "INSERT INTO labels (name) VALUES ('Proposed')").await;
    let attach = proposal(&pool, key, "label_attach", duplicate, &format!(r#"{{"line":"label","label_id":{label},"label_name":"Proposed"}}"#)).await;
    merged(run(&pool, request(&pool, kept, duplicate, &[]).await).await);
    sqlx::query("UPDATE proposals SET status = 'pending', decided_at = NULL WHERE id = ?").bind(attach).execute(&pool).await.unwrap();
    let v = count(&pool, &version(attach)).await as i32;
    let outcome = mybibli::services::label_acceptance::accept(&pool, attach, user, v).await.unwrap();
    assert!(matches!(outcome, AcceptOutcome::Stale(_)), "{outcome:?}");
    assert_eq!(count(&pool, &format!("SELECT COUNT(*) FROM title_labels WHERE label_id = {label}")).await, 0);
}

/// An omnibus keeps its range in the series it moves to.
#[sqlx::test(migrations = "./migrations")]
async fn an_omnibus_place_moves_whole(pool: DbPool) {
    let kept = title(&pool, "Omnibus", "bd", None, None).await;
    let duplicate = title(&pool, "Omnibus", "bd", None, None).await;
    let series = insert(&pool, "INSERT INTO series (name) VALUES ('Range')").await;
    for n in [4, 5, 6] {
        insert(&pool, &format!("INSERT INTO title_series (title_id, series_id, position_number, is_omnibus) VALUES ({duplicate}, {series}, {n}, TRUE)")).await;
    }
    merged(run(&pool, request(&pool, kept, duplicate, &[]).await).await);
    let places: Vec<(i32, bool)> = sqlx::query_as("SELECT position_number, is_omnibus FROM title_series WHERE title_id = ? AND deleted_at IS NULL ORDER BY position_number")
        .bind(kept)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(places, [(4, true), (5, true), (6, true)]);
}

/// Rule #22 — a merge locks its own two titles, no other.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_does_not_lock_another_title(pool: DbPool) {
    let (kept, between) = (title(&pool, "A", "book", None, None).await, title(&pool, "A", "book", None, None).await);
    let duplicate = title(&pool, "A", "book", None, None).await;
    for (t, label) in [(kept, "V7010"), (between, "V7011"), (duplicate, "V7012")] {
        insert(&pool, &format!("INSERT INTO volumes (title_id, label) VALUES ({t}, '{label}')")).await;
    }
    let mut other = pool.begin().await.unwrap();
    sqlx::query("UPDATE titles SET version = version + 1 WHERE id = ?").bind(between).execute(&mut *other).await.unwrap();
    sqlx::query("UPDATE volumes SET version = version + 1 WHERE label = 'V7011'").execute(&mut *other).await.unwrap();
    let shown = request(&pool, kept, duplicate, &[]).await;
    let outcome = tokio::time::timeout(Duration::from_secs(5), run(&pool, shown)).await.expect("no wait on another title");
    merged(outcome);
    other.rollback().await.unwrap();
}

/// Rule #22 — while a merge runs, another title takes a credit at once.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_does_not_lock_the_credits_of_another_title(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let next = title(&pool, "Next", "book", None, None).await;
    let (person, role): (u64, u64) = sqlx::query_as("SELECT contributor_id, role_id FROM title_contributors LIMIT 1").fetch_one(&pool).await.unwrap();
    let held = hold(&pool, "SELECT id FROM labels WHERE name = 'Moving label' FOR UPDATE".into()).await;
    let shown = request(&pool, kept, duplicate, &[]).await;
    let (p, who) = (pool.clone(), actor(&pool).await);
    let mut merging = tokio::spawn(async move { merge(&p, Path::new("/nonexistent"), shown, who).await });
    waits(&mut merging, "the merge").await;
    tokio::time::timeout(Duration::from_secs(5), TitleContributorModel::add_to_title(&pool, next, person, role))
        .await
        .expect("no wait on the merge")
        .unwrap();
    held.commit().await.unwrap();
    merged(merging.await.unwrap().unwrap());
}

/// I17 — a cover uploaded while the title is being changed: the change keeps
/// its marks, and the image shown is the uploaded one.
#[sqlx::test(migrations = "./migrations")]
async fn an_uploaded_cover_keeps_the_marks_made_meanwhile(pool: DbPool) {
    seed_librarian(&pool, "tm_librarian").await;
    let id = title(&pool, "Cover", "book", None, None).await;
    let covers = tempfile::tempdir().unwrap();
    let router = mybibli::routes::build_router(state_with_pool(pool.clone()).with_covers_dir(covers.path()));
    let librarian = Browser::login(&router, "tm_librarian").await;
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(60, 90).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mut body = b"--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"c.png\"\r\n\r\n".to_vec();
    body.extend(png.into_inner());
    body.extend(b"\r\n--B--\r\n");
    let upload = axum::http::Request::post(format!("/title/{id}/cover"))
        .header("content-type", "multipart/form-data; boundary=B")
        .header("cookie", format!("session={}", librarian.cookie))
        .header("X-CSRF-Token", &librarian.csrf)
        .body(axum::body::Body::from(body))
        .unwrap();

    // The merge's own writes: the marks, then its cover file.
    let mut held = hold(&pool, format!("SELECT id FROM titles WHERE id = {id} FOR UPDATE")).await;
    let mut uploading = tokio::spawn(tower::ServiceExt::oneshot(router, upload));
    waits(&mut uploading, "the upload").await;
    let file = covers.path().join(format!("{id}.jpg"));
    assert!(!file.exists(), "nothing written before the lock");
    std::fs::write(&file, b"other").unwrap();
    sqlx::query("UPDATE titles SET manually_edited_fields = '[\"title\"]' WHERE id = ?").bind(id).execute(&mut *held).await.unwrap();
    held.commit().await.unwrap();
    assert_eq!(uploading.await.unwrap().unwrap().status(), StatusCode::SEE_OTHER);
    assert_eq!(stored(&pool, id).await.parsed_manually_edited_fields(), ["cover_image_url", "title"]);
    assert_ne!(std::fs::read(&file).unwrap(), b"other");
}

#[sqlx::test(migrations = "./migrations")]
async fn an_administrator_confirms_and_merges(pool: DbPool) {
    seed_admin(&pool, "tm_admin").await;
    seed_librarian(&pool, "tm_librarian").await;
    sqlx::query("UPDATE users SET preferred_language = 'en'").execute(&pool).await.unwrap();
    let (kept, duplicate) = pair(&pool).await;
    let covers = tempfile::tempdir().unwrap();
    let router = mybibli::routes::build_router(state_with_pool(pool.clone()).with_covers_dir(covers.path()));
    let (page, r) = (format!("/title/{kept}/merge"), request(&pool, kept, duplicate, &[]).await);
    let form = format!("duplicate={duplicate}&kept_version={}&duplicate_version={}&shown={}", r.kept_version, r.duplicate_version, r.shown);

    let librarian = Browser::login(&router, "tm_librarian").await;
    assert_eq!(librarian.post_form(&router, &page, &form).await.0, StatusCode::FORBIDDEN);

    let admin = Browser::login(&router, "tm_admin").await;
    let shown = admin.get(&router, &format!("{page}?duplicate={duplicate}")).await.1;
    assert!(shown.contains(r#"id="merge-submit""#) && shown.contains(&r.shown));
    for bad in ["genre_id=kept", "title=other", "title=both", "deleted_at=kept"] {
        let (status, _) = admin.post_form(&router, &page, &format!("{form}&{bad}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    }
    let answer = admin
        .send(&router, "GET", &format!("{page}/modal?{form}&title=duplicate&contributors=both"), "", true)
        .await;
    let modal = crate::common::web::body_string(answer).await;
    assert!(modal.contains("Le &#60;Phare&#62;") && modal.contains(r#"name="contributors" value="both""#), "{modal}");

    let stale = form.replace(&format!("&kept_version={}", r.kept_version), "&kept_version=99");
    assert_eq!(admin.post_form(&router, &page, &stale).await.0, StatusCode::CONFLICT);
    assert_eq!(live_volumes(&pool, duplicate).await, ["V7001"], "nothing written so far");

    let (status, html) = admin.post_form(&router, &page, &format!("{form}&title=duplicate")).await;
    assert_eq!(status, StatusCode::OK, "{html}");
    assert!(html.contains("merge-done-link") && html.contains(&format!(r#"href="/title/{kept}""#)), "{html}");
    assert_eq!(live_volumes(&pool, kept).await, ["V7001"]);
}
