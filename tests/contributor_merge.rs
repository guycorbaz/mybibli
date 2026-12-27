//! Story 23-4 (#591) — merge two contributors: what moves, what is
//! remembered, who may do it, and the interleavings of the story file.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::http::StatusCode;
use mybibli::db::DbPool;
use mybibli::metadata::provider::{MetadataError, MetadataProvider, MetadataResult};
use mybibli::metadata::registry::ProviderRegistry;
use mybibli::models::contributor_merge::RememberedNameModel;
use mybibli::models::media_type::{CodeType, MediaType};
use mybibli::services::contributor::ContributorService;
use mybibli::error::AppError;
use mybibli::services::contributor_merge::{MergeOutcome, MergeRequest, Side};
use mybibli::services::cover_consistency::Actor;

use crate::common::state::state_with_pool;
use crate::common::web::{Browser, body_string, seed_admin, seed_librarian};

async fn contributor(pool: &DbPool, name: &str, biography: Option<&str>) -> u64 {
    sqlx::query("INSERT INTO contributors (name, biography) VALUES (?, ?)")
        .bind(name)
        .bind(biography)
        .execute(pool)
        .await
        .unwrap()
        .last_insert_id()
}

async fn title(pool: &DbPool, name: &str) -> u64 {
    sqlx::query(
        "INSERT INTO titles (title, media_type, genre_id) \
         VALUES (?, 'bd', (SELECT MIN(id) FROM genres WHERE deleted_at IS NULL))",
    )
    .bind(name)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

async fn role(pool: &DbPool, name: &str) -> u64 {
    sqlx::query_scalar("SELECT id FROM contributor_roles WHERE name = ?").bind(name).fetch_one(pool).await.unwrap()
}

async fn credit(pool: &DbPool, title: u64, contributor: u64, role: u64, live: bool) -> u64 {
    sqlx::query(
        "INSERT INTO title_contributors (title_id, contributor_id, role_id, deleted_at) \
         VALUES (?, ?, ?, IF(?, NULL, NOW()))",
    )
    .bind(title)
    .bind(contributor)
    .bind(role)
    .bind(live)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

/// Live credits of a contributor: `(title, role)`, sorted.
async fn credits(pool: &DbPool, contributor: u64) -> Vec<(u64, u64)> {
    sqlx::query_as(
        "SELECT title_id, role_id FROM title_contributors \
         WHERE contributor_id = ? AND deleted_at IS NULL ORDER BY title_id, role_id",
    )
    .bind(contributor)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn is_live(pool: &DbPool, id: u64) -> bool {
    sqlx::query_scalar("SELECT deleted_at IS NULL FROM contributors WHERE id = ?").bind(id).fetch_one(pool).await.unwrap()
}

async fn admin_id(pool: &DbPool) -> u64 {
    sqlx::query_scalar("SELECT MIN(id) FROM users WHERE role = 'admin'").fetch_one(pool).await.unwrap()
}

async fn merge(pool: &DbPool, request: MergeRequest, user_id: u64) -> Result<MergeOutcome, AppError> {
    let actor = Actor { user_id, username: "the_admin".into(), role: "admin".into() };
    mybibli::services::contributor_merge::merge(pool, request, &actor).await
}

fn request(kept: u64, duplicate: u64) -> MergeRequest {
    MergeRequest {
        kept_id: kept,
        kept_version: 1,
        duplicate_id: duplicate,
        duplicate_version: 1,
        name: Side::Kept,
        biography: Side::Kept,
        remember: true,
        proposal: None,
    }
}

async fn resolve(pool: &DbPool, name: &str) -> u64 {
    let mut conn = pool.acquire().await.unwrap();
    ContributorService::resolve_source_name_in(&mut conn, name).await.unwrap().id
}

#[sqlx::test(migrations = "./migrations")]
async fn credits_move_without_doubling_and_the_name_is_remembered(pool: DbPool) {
    let kept = contributor(&pool, "Pierre Seron", None).await;
    let duplicate = contributor(&pool, "Seron,", Some("Belgian author")).await;
    let (author, artist) = (role(&pool, "Auteur").await, role(&pool, "Illustrateur").await);
    let (moved, both, revived, trashed) = (
        title(&pool, "Moved").await,
        title(&pool, "Both").await,
        title(&pool, "Revived").await,
        title(&pool, "In the Trash").await,
    );
    credit(&pool, moved, duplicate, author, true).await;
    credit(&pool, both, duplicate, author, true).await;
    credit(&pool, both, duplicate, artist, true).await;
    credit(&pool, both, kept, author, true).await;
    credit(&pool, revived, duplicate, author, true).await;
    credit(&pool, revived, kept, author, false).await;
    credit(&pool, trashed, duplicate, author, true).await;
    sqlx::query("UPDATE titles SET deleted_at = NOW() WHERE id = ?").bind(trashed).execute(&pool).await.unwrap();

    let admin = admin_id(&pool).await;
    let outcome =
        merge(&pool, MergeRequest { biography: Side::Duplicate, ..request(kept, duplicate) }, admin).await.unwrap();
    let MergeOutcome::Merged(merged) = outcome else { panic!("{outcome:?}") };
    assert_eq!((merged.credits_moved, merged.credits_doubled), (3, 2));

    let mut expected = vec![(moved, author), (both, author), (both, artist), (revived, author), (trashed, author)];
    expected.sort();
    assert_eq!(credits(&pool, kept).await, expected);
    assert!(credits(&pool, duplicate).await.is_empty());
    assert!(is_live(&pool, kept).await && !is_live(&pool, duplicate).await);
    let (name, biography): (String, Option<String>) =
        sqlx::query_as("SELECT name, biography FROM contributors WHERE id = ?").bind(kept).fetch_one(&pool).await.unwrap();
    assert_eq!((name.as_str(), biography.as_deref()), ("Pierre Seron", Some("Belgian author")));

    let audit: (i64, i64) = sqlx::query_as(
        "SELECT CAST(entity_id AS SIGNED), CAST(user_id AS SIGNED) FROM admin_audit WHERE action = 'contributor_merge'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit, (kept as i64, admin as i64));
    let details: String = sqlx::query_scalar(
        "SELECT CAST(details AS CHAR) FROM admin_audit WHERE action = 'contributor_merge'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(details.contains("the_admin"), "{details}");

    // A source gives the old name (any case): the kept contributor. A hand
    // entry of that name is a new contributor, which sources then find.
    assert_eq!(resolve(&pool, "SERON,").await, kept);
    let namesake = ContributorService::find_or_create(&pool, "Seron,").await.unwrap().id;
    assert!(namesake != kept && namesake != duplicate);
    assert_eq!(resolve(&pool, "Seron,").await, namesake);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_duplicates_name_may_be_kept_and_its_remembered_names_follow(pool: DbPool) {
    let first = contributor(&pool, "Seron,", None).await;
    let kept = contributor(&pool, "P. Seron", None).await;
    let full = contributor(&pool, "Pierre Seron", None).await;
    let admin = admin_id(&pool).await;
    // "Seron," into "Pierre Seron", then "Pierre Seron" into "P. Seron",
    // whose record stays with the name of the duplicate.
    assert!(matches!(merge(&pool, request(full, first), admin).await.unwrap(), MergeOutcome::Merged(_)));
    let outcome = merge(&pool, MergeRequest { name: Side::Duplicate, ..request(kept, full) }, admin).await.unwrap();
    let MergeOutcome::Merged(merged) = outcome else { panic!("{outcome:?}") };
    assert_eq!((merged.kept_name.as_str(), merged.gone_name.as_str()), ("Pierre Seron", "P. Seron"));
    assert_eq!(merged.remembered.as_deref(), Some("P. Seron"));
    assert_eq!(RememberedNameModel::list(&pool, kept).await.unwrap(), ["P. Seron", "Seron"]);
    for name in ["Seron,", "P. Seron", "Pierre Seron"] {
        assert_eq!(resolve(&pool, name).await, kept, "{name}");
    }
}

/// "Seron," into "Seron": sources give the kept name itself.
#[sqlx::test(migrations = "./migrations")]
async fn a_name_the_sources_no_longer_give_is_not_remembered(pool: DbPool) {
    let kept = contributor(&pool, "Seron", None).await;
    let duplicate = contributor(&pool, "Seron,", None).await;
    let admin = admin_id(&pool).await;
    let MergeOutcome::Merged(merged) = merge(&pool, request(kept, duplicate), admin).await.unwrap() else {
        panic!("not merged")
    };
    assert_eq!(merged.remembered, None);
    assert!(RememberedNameModel::list(&pool, kept).await.unwrap().is_empty());
    assert_eq!(resolve(&pool, "Seron").await, kept);
    // The agent may still send the comma: no duplicate comes back.
    assert_eq!(resolve(&pool, "Seron,").await, kept);
}

/// A live namesake comes before a remembered name, with the comma too.
#[sqlx::test(migrations = "./migrations")]
async fn a_live_namesake_wins_over_the_remembered_name(pool: DbPool) {
    let kept = contributor(&pool, "Pierre Seron", None).await;
    let duplicate = contributor(&pool, "Seron,", None).await;
    let admin = admin_id(&pool).await;
    merge(&pool, request(kept, duplicate), admin).await.unwrap();
    let namesake = contributor(&pool, "Seron", None).await;
    assert_eq!(resolve(&pool, "Seron").await, namesake);
    assert_eq!(resolve(&pool, "Seron,").await, namesake);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unticked_box_remembers_nothing(pool: DbPool) {
    let kept = contributor(&pool, "Kept", None).await;
    let duplicate = contributor(&pool, "Other", None).await;
    let admin = admin_id(&pool).await;
    merge(&pool, MergeRequest { remember: false, ..request(kept, duplicate) }, admin).await.unwrap();
    assert!(RememberedNameModel::list(&pool, kept).await.unwrap().is_empty());
    assert_ne!(resolve(&pool, "Other").await, kept);
}

/// A remembered name of a contributor now in the Trash is not credited to it.
#[sqlx::test(migrations = "./migrations")]
async fn a_kept_contributor_in_the_trash_is_never_credited(pool: DbPool) {
    let kept = contributor(&pool, "Kept", None).await;
    let duplicate = contributor(&pool, "Other", None).await;
    let admin = admin_id(&pool).await;
    merge(&pool, request(kept, duplicate), admin).await.unwrap();
    sqlx::query("UPDATE contributors SET deleted_at = NOW() WHERE id = ?").bind(kept).execute(&pool).await.unwrap();
    assert_ne!(resolve(&pool, "Other").await, kept);
}

struct SeronSource;

#[async_trait]
impl MetadataProvider for SeronSource {
    fn name(&self) -> &str {
        "bnf"
    }
    fn supports_media_type(&self, _: &MediaType) -> bool {
        true
    }
    async fn lookup_by_isbn(&self, _: &str) -> Result<Option<MetadataResult>, MetadataError> {
        Ok(Some(MetadataResult {
            title: Some("Les Petits Hommes".to_string()),
            authors: vec!["Seron,".to_string()],
            // Unreachable on purpose: no real cover service is asked.
            cover_url: Some("http://127.0.0.1:1/cover.jpg".to_string()),
            ..MetadataResult::default()
        }))
    }
}

/// D4 — the next scan whose source gives the merged name credits the kept
/// contributor, and creates nobody.
#[sqlx::test(migrations = "./migrations")]
async fn a_scan_naming_the_merged_contributor_credits_the_kept_one(pool: DbPool) {
    let kept = contributor(&pool, "Pierre Seron", None).await;
    let duplicate = contributor(&pool, "Seron,", None).await;
    let admin = admin_id(&pool).await;
    merge(&pool, request(kept, duplicate), admin).await.unwrap();
    let scanned = title(&pool, "9782800100005").await;
    let mut registry = ProviderRegistry::new();
    registry.register(Box::new(SeronSource));
    let state = state_with_pool(pool.clone());
    sqlx::query("UPDATE titles SET isbn = title WHERE id = ?").bind(scanned).execute(&pool).await.unwrap();
    mybibli::tasks::metadata_fetch::fetch_metadata_chain(
        pool.clone(),
        scanned,
        "9782800100005".to_string(),
        CodeType::Isbn,
        MediaType::Bd,
        Arc::new(registry),
        5,
        state.metadata_chain_provider_timeouts(),
        state.cover_client.clone(),
        std::env::temp_dir(),
        false,
    )
    .await;
    assert_eq!(credits(&pool, kept).await.iter().map(|c| c.0).collect::<Vec<_>>(), [scanned]);
    let people: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contributors WHERE deleted_at IS NULL")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(people, 1);
}

// ─── Interleavings ────────────────────────────────────────────────

#[sqlx::test(migrations = "./migrations")]
async fn a_rename_or_a_deletion_since_the_page_refuses_the_merge(pool: DbPool) {
    let kept = contributor(&pool, "Kept", None).await;
    let duplicate = contributor(&pool, "Other", None).await;
    let admin = admin_id(&pool).await;
    ContributorService::update_details(&pool, duplicate, "Another person", None, "en").await.unwrap();
    assert_eq!(merge(&pool, request(kept, duplicate), admin).await.unwrap(), MergeOutcome::Changed);
    ContributorService::delete_contributor(&pool, duplicate).await.unwrap();
    let request = MergeRequest { duplicate_version: 2, ..request(kept, duplicate) };
    assert_eq!(merge(&pool, request, admin).await.unwrap(), MergeOutcome::Changed);
    assert!(is_live(&pool, kept).await);
    let audits: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_audit WHERE action = 'contributor_merge'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audits, 0);
}

/// The kept contributor deleted while the merge moves credits to it: the
/// deletion waits, then sees them and is refused.
#[sqlx::test(migrations = "./migrations")]
async fn a_deletion_during_the_merge_sees_the_moved_credits(pool: DbPool) {
    let kept = contributor(&pool, "Kept", None).await;
    let duplicate = contributor(&pool, "Other", None).await;
    let title = title(&pool, "Moved").await;
    let author = role(&pool, "Auteur").await;
    let credit = credit(&pool, title, duplicate, author, true).await;
    let mut merging = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM contributors WHERE id = ? FOR UPDATE").bind(kept).execute(&mut *merging).await.unwrap();
    let p = pool.clone();
    let mut deleting = tokio::spawn(async move { ContributorService::delete_contributor(&p, kept).await });
    assert!(tokio::time::timeout(Duration::from_millis(300), &mut deleting).await.is_err(), "the deletion waits");
    sqlx::query("UPDATE title_contributors SET contributor_id = ? WHERE id = ?")
        .bind(kept)
        .bind(credit)
        .execute(&mut *merging)
        .await
        .unwrap();
    merging.commit().await.unwrap();
    assert!(matches!(deleting.await.unwrap(), Err(AppError::Conflict(_))));
    assert!(is_live(&pool, kept).await);
}

/// The purge deletes the kept contributor's old removed credit while the
/// merge is about to make it live: the duplicate's credit is moved instead.
#[sqlx::test(migrations = "./migrations")]
async fn a_credit_purged_during_the_merge_is_not_lost(pool: DbPool) {
    let kept = contributor(&pool, "Kept", None).await;
    let duplicate = contributor(&pool, "Other", None).await;
    let title = title(&pool, "Shared").await;
    let author = role(&pool, "Auteur").await;
    let old = credit(&pool, title, kept, author, false).await;
    credit(&pool, title, duplicate, author, true).await;
    let admin = admin_id(&pool).await;
    let mut purge = pool.begin().await.unwrap();
    sqlx::query("DELETE FROM title_contributors WHERE id = ?").bind(old).execute(&mut *purge).await.unwrap();
    let p = pool.clone();
    let mut merging = tokio::spawn(async move { merge(&p, request(kept, duplicate), admin).await });
    assert!(tokio::time::timeout(Duration::from_millis(300), &mut merging).await.is_err(), "the merge waits");
    purge.commit().await.unwrap();
    assert!(matches!(merging.await.unwrap().unwrap(), MergeOutcome::Merged(_)));
    assert_eq!(credits(&pool, kept).await, [(title, author)]);
}

/// Several adds at once on titles whose credits are neighbours in the index.
#[sqlx::test(migrations = "./migrations")]
async fn adds_side_by_side_all_succeed(pool: DbPool) {
    let author = role(&pool, "Auteur").await;
    for round in 0..5 {
        let mut adds = Vec::new();
        for n in 0..4 {
            let title = title(&pool, &format!("T{round}-{n}")).await;
            let p = pool.clone();
            adds.push(tokio::spawn(async move {
                ContributorService::add_to_title(&p, title, &format!("Author {round}-{n}"), author).await
            }));
        }
        for add in adds {
            add.await.unwrap().unwrap();
        }
    }
}

/// A scan that found the duplicate just before the merge: the merge waits
/// for its credit, and takes it along.
#[sqlx::test(migrations = "./migrations")]
async fn a_credit_being_written_to_the_duplicate_moves_with_it(pool: DbPool) {
    let kept = contributor(&pool, "Pierre Seron", None).await;
    let duplicate = contributor(&pool, "Seron,", None).await;
    let (title, author) = (title(&pool, "Scanned").await, role(&pool, "Auteur").await);
    let admin = admin_id(&pool).await;

    let mut scan = pool.begin().await.unwrap();
    assert_eq!(ContributorService::resolve_source_name_in(&mut scan, "Seron,").await.unwrap().id, duplicate);
    let p = pool.clone();
    let mut merging = tokio::spawn(async move { merge(&p, request(kept, duplicate), admin).await });
    assert!(
        tokio::time::timeout(Duration::from_millis(300), &mut merging).await.is_err(),
        "the merge waits for the scan"
    );
    sqlx::query("INSERT INTO title_contributors (title_id, contributor_id, role_id) VALUES (?, ?, ?)")
        .bind(title)
        .bind(duplicate)
        .bind(author)
        .execute(&mut *scan)
        .await
        .unwrap();
    scan.commit().await.unwrap();
    assert!(matches!(merging.await.unwrap().unwrap(), MergeOutcome::Merged(_)));
    assert_eq!(credits(&pool, kept).await, [(title, author)]);
}

/// A transaction older than the merge still reads the name as remembered.
#[sqlx::test(migrations = "./migrations")]
async fn a_scan_begun_before_the_merge_credits_the_kept_contributor(pool: DbPool) {
    let kept = contributor(&pool, "Pierre Seron", None).await;
    let duplicate = contributor(&pool, "Seron,", None).await;
    let admin = admin_id(&pool).await;
    let mut scan = pool.begin().await.unwrap();
    let _: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contributors").fetch_one(&mut *scan).await.unwrap();
    merge(&pool, request(kept, duplicate), admin).await.unwrap();
    let found = ContributorService::resolve_source_name_in(&mut scan, "Seron,").await.unwrap();
    assert_eq!(found.id, kept);
    scan.commit().await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn of_two_opposite_merges_one_is_refused(pool: DbPool) {
    let a = contributor(&pool, "A", None).await;
    let b = contributor(&pool, "B", None).await;
    let admin = admin_id(&pool).await;
    let (one, two) = tokio::join!(merge(&pool, request(a, b), admin), merge(&pool, request(b, a), admin));
    let outcomes = [one.unwrap(), two.unwrap()];
    assert_eq!(outcomes.iter().filter(|o| matches!(o, MergeOutcome::Merged(_))).count(), 1, "{outcomes:?}");
    assert_eq!(outcomes.iter().filter(|o| **o == MergeOutcome::Changed).count(), 1, "{outcomes:?}");
    assert!(is_live(&pool, a).await != is_live(&pool, b).await);
}

/// A metadata acceptance locks the title's credits, then the contributor;
/// the merge does the reverse. The merge, the lighter one, is the victim:
/// it runs again once the acceptance is done.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_deadlocked_by_an_acceptance_runs_again(pool: DbPool) {
    let kept = contributor(&pool, "Kept", None).await;
    let duplicate = contributor(&pool, "Other", None).await;
    let shared = title(&pool, "Shared").await;
    let author = role(&pool, "Auteur").await;
    let its_credit = credit(&pool, shared, duplicate, author, true).await;
    let admin = admin_id(&pool).await;
    let mut accepting = pool.begin().await.unwrap();
    for n in 0..50 {
        sqlx::query("INSERT INTO contributors (name) VALUES (?)")
            .bind(format!("Weight {n}"))
            .execute(&mut *accepting)
            .await
            .unwrap();
    }
    sqlx::query("SELECT id FROM title_contributors WHERE id = ? FOR UPDATE")
        .bind(its_credit)
        .execute(&mut *accepting)
        .await
        .unwrap();
    let p = pool.clone();
    let mut merging = tokio::spawn(async move { merge(&p, request(kept, duplicate), admin).await });
    assert!(tokio::time::timeout(Duration::from_millis(300), &mut merging).await.is_err(), "the merge waits");
    sqlx::query("SELECT id FROM contributors WHERE id = ? LOCK IN SHARE MODE")
        .bind(duplicate)
        .execute(&mut *accepting)
        .await
        .expect("the acceptance is not the victim");
    accepting.commit().await.unwrap();
    assert!(matches!(merging.await.unwrap().unwrap(), MergeOutcome::Merged(_)));
    assert_eq!(credits(&pool, kept).await, [(shared, author)]);
}

/// Rule #22 — a merge locks its two contributors, no other.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_does_not_lock_another_contributor(pool: DbPool) {
    let kept = contributor(&pool, "Kept", None).await;
    let between = contributor(&pool, "Lone", None).await;
    let duplicate = contributor(&pool, "Other", None).await;
    let title = title(&pool, "Shared").await;
    let author = role(&pool, "Auteur").await;
    let its_credit = credit(&pool, title, between, author, true).await;
    credit(&pool, title, duplicate, author, true).await;
    let admin = admin_id(&pool).await;
    let mut other = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM contributors WHERE id = ? FOR UPDATE").bind(between).execute(&mut *other).await.unwrap();
    // Its credit on the shared title, being changed as well.
    sqlx::query("UPDATE title_contributors SET version = version + 1 WHERE id = ?")
        .bind(its_credit)
        .execute(&mut *other)
        .await
        .unwrap();
    let outcome = tokio::time::timeout(Duration::from_secs(5), merge(&pool, request(kept, duplicate), admin))
        .await
        .expect("the merge does not wait for another contributor")
        .unwrap();
    assert!(matches!(outcome, MergeOutcome::Merged(_)));
    other.rollback().await.unwrap();
}

// ─── The pages ────────────────────────────────────────────────────

#[sqlx::test(migrations = "./migrations")]
async fn only_an_administrator_sees_and_merges(pool: DbPool) {
    seed_admin(&pool, "merge_admin").await;
    seed_librarian(&pool, "merge_librarian").await;
    sqlx::query("UPDATE users SET preferred_language = 'en'").execute(&pool).await.unwrap();
    let router = mybibli::routes::build_router(state_with_pool(pool.clone()));
    let kept = contributor(&pool, "Pierre Seron", None).await;
    let duplicate = contributor(&pool, "Seron,", Some("Belgian author")).await;
    let body = format!(
        "duplicate={duplicate}&kept_version=1&duplicate_version=1&name=kept&biography=duplicate&remember=1"
    );
    let page = format!("/contributor/{kept}");

    let librarian = Browser::login(&router, "merge_librarian").await;
    let (_, html) = librarian.get(&router, &page).await;
    assert!(!html.contains("contributor-merge"));
    assert_eq!(librarian.get(&router, &format!("{page}/merge?duplicate={duplicate}")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(librarian.get(&router, &format!("{page}/merge/search?q=Ser")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(librarian.post_form(&router, &format!("{page}/merge"), &body).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        librarian.post_form(&router, &format!("{page}/remembered-names/forget"), "name=x").await.0,
        StatusCode::FORBIDDEN
    );

    let admin = Browser::login(&router, "merge_admin").await;
    let (_, html) = admin.get(&router, &page).await;
    assert!(html.contains(r#"id="contributor-merge""#));
    let (_, found) = admin.get(&router, &format!("{page}/merge/search?q=Seron")).await;
    assert!(found.contains("Seron,") && !found.contains("Pierre"), "the kept contributor is left out: {found}");
    // Itself, or nobody: the search again, with the message.
    for wrong in [kept.to_string(), "999999".into(), String::new()] {
        let (status, html) = admin.get(&router, &format!("{page}/merge?duplicate={wrong}")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("Choose a contributor from the list.") && html.contains("aria-invalid"), "{wrong}");
    }
    let (_, html) = admin.get(&router, &format!("{page}/merge?duplicate={duplicate}")).await;
    assert!(html.contains("Belgian author") && html.contains(r#"id="merge-remember""#));

    let modal = admin.send(&router, "GET", &format!("{page}/merge/modal?{body}"), "", true).await;
    assert_eq!(modal.status(), StatusCode::OK);
    let modal = body_string(modal).await;
    assert!(modal.contains("Merge “Seron,” into “Pierre Seron”?") && modal.contains("Make a backup first") && modal.contains(r#"name="biography" value="duplicate""#));

    let other_way = body.replace("name=kept", "name=duplicate");
    let modal = admin.send(&router, "GET", &format!("{page}/merge/modal?{other_way}"), "", true).await;
    assert!(body_string(modal).await.contains("Merge “Pierre Seron” into “Seron,”?"));
    let (status, done) = admin.post_form(&router, &format!("{page}/merge"), &body).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert!(done.contains("merge-done-link"));
    // Confirmed twice: refused, nothing more happens.
    let (status, again) = admin.post_form(&router, &format!("{page}/merge"), &body).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(again.contains("Nothing was merged"));

    let (_, html) = librarian.get(&router, &page).await;
    assert!(html.contains("remembered-names") && !html.contains("remembered-names/forget"));
    let answer = admin
        .send(&router, "POST", &format!("{page}/remembered-names/forget"), "name=Seron", false)
        .await;
    assert_eq!(answer.status(), StatusCode::SEE_OTHER);
    assert!(RememberedNameModel::list(&pool, kept).await.unwrap().is_empty());
}
