//! Story 23-6 (#591) — the merge of two titles: what moves, what is chosen,
//! and the interleavings of the story file (I1 … I12, Rule #22).

use std::path::Path;
use std::time::Duration;

use axum::http::StatusCode;
use mybibli::db::DbPool;
use mybibli::error::AppError;
use mybibli::metadata::provider::MetadataResult;
use mybibli::models::title::TitleModel;
use mybibli::services::cover_consistency::Actor;
use mybibli::services::loans::LoanService;
use mybibli::services::title::TitleService;
use mybibli::services::title_merge::{MergeOutcome, MergeRequest, Merged, Refusal, merge, parse_choices};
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
        choices: parse_choices(choices.iter().copied()).unwrap(),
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
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"))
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
    assert_eq!(t.parsed_manually_edited_fields(), ["isbn", "media_type", "publisher", "title"]);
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

async fn pending_cover(pool: &DbPool, key: u64, title: u64) -> u64 {
    let p = insert(pool, &format!("INSERT INTO proposals (kind, api_key_id, sources) VALUES ('cover', {key}, '[]')")).await;
    insert(pool, &format!("INSERT INTO proposal_items (proposal_id, target_table, target_id, target_version, proposed_values) VALUES ({p}, 'titles', {title}, 1, '{{\"line\":\"cover\"}}')")).await;
    p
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
    assert_eq!(serde_json::from_str::<Vec<String>>(t.manually_edited_fields.as_deref().unwrap()).unwrap(), ["publisher", "title"]);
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
    let rows = sqlx::query(&sql).fetch_all(&mut *tx).await.unwrap();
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

#[sqlx::test(migrations = "./migrations")]
async fn an_administrator_confirms_and_merges(pool: DbPool) {
    seed_admin(&pool, "tm_admin").await;
    seed_librarian(&pool, "tm_librarian").await;
    sqlx::query("UPDATE users SET preferred_language = 'en'").execute(&pool).await.unwrap();
    let (kept, duplicate) = pair(&pool).await;
    let covers = tempfile::tempdir().unwrap();
    let router = mybibli::routes::build_router(state_with_pool(pool.clone()).with_covers_dir(covers.path()));
    let (page, r) = (format!("/title/{kept}/merge"), request(&pool, kept, duplicate, &[]).await);
    let form = format!("duplicate={duplicate}&kept_version={}&duplicate_version={}", r.kept_version, r.duplicate_version);

    let librarian = Browser::login(&router, "tm_librarian").await;
    assert_eq!(librarian.post_form(&router, &page, &form).await.0, StatusCode::FORBIDDEN);

    let admin = Browser::login(&router, "tm_admin").await;
    let shown = admin.get(&router, &format!("{page}?duplicate={duplicate}")).await.1;
    assert!(shown.contains(r#"id="merge-submit""#));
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
