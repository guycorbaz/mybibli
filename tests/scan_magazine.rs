//! #828 — a magazine's barcode (977…) creates its title under the ISSN, and
//! once the ISSN is known the scan asks which issue it is.

use crate::common;

use axum::Router;
use axum::http::StatusCode;
use common::mcp::router;
use common::web::{Browser, seed_admin};
use mybibli::db::DbPool;
use mybibli::metadata::provider::MetadataResult;
use mybibli::models::session::SessionModel;
use mybibli::models::title::TitleModel;
use mybibli::tasks::metadata_fetch::update_title_from_metadata;

// Two issues of one magazine (ISSN 0378-5955): only the variant digits differ.
const ISSUE_1: &str = "9770378595002";
const ISSUE_2: &str = "9770378595019";
const ISSN: &str = "03785955";

async fn scan(app: &Router, who: &Browser, code: &str) -> String {
    let (status, body) = who.post_form(app, "/catalog/scan", &format!("code={code}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn answer(app: &Router, who: &Browser, fields: &str) -> (StatusCode, String) {
    who.post_form(app, "/catalog/scan-issue", fields).await
}

async fn issues(pool: &DbPool) -> Vec<u64> {
    sqlx::query_scalar("SELECT id FROM titles WHERE issn = ? AND deleted_at IS NULL ORDER BY id")
        .bind(ISSN)
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn active(pool: &DbPool, who: &Browser) -> Option<u64> {
    SessionModel::get_current_title_id(pool, &who.cookie).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn the_first_scan_creates_the_magazine_under_its_issn(pool: DbPool) {
    let app = router(&pool);
    seed_admin(&pool, "mg-admin").await;
    let who = Browser::login(&app, "mg-admin").await;

    let body = scan(&app, &who, ISSUE_1).await;
    assert!(body.contains("feedback-skeleton") && body.contains("ISSN 03785955"), "{body}");
    let ids = issues(&pool).await;
    assert_eq!(ids.len(), 1);
    assert_eq!(active(&pool, &who).await, Some(ids[0]));
    let media: String = sqlx::query_scalar("SELECT media_type FROM titles WHERE id = ?")
        .bind(ids[0])
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(media, "magazine");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_known_issn_asks_and_nothing_happens_before_the_answer(pool: DbPool) {
    let app = router(&pool);
    seed_admin(&pool, "mg-admin").await;
    let who = Browser::login(&app, "mg-admin").await;
    scan(&app, &who, ISSUE_1).await;
    let first = issues(&pool).await[0];
    // Another title is active when the second issue is scanned.
    scan(&app, &who, "9782070360246").await;
    assert_ne!(active(&pool, &who).await, Some(first));

    // The same barcode asks too: it does not say which issue it is.
    for code in [ISSUE_1, ISSUE_2] {
        let body = scan(&app, &who, code).await;
        assert!(body.contains("data-issue-question"), "{body}");
        assert_eq!(issues(&pool).await, [first], "nothing created");
        assert_eq!(active(&pool, &who).await, None, "a V-code must not go to the previous title");
    }

    // "One of these": the issue is opened, nothing is created.
    let (status, body) = answer(&app, &who, &format!("code={ISSUE_2}&title_id={first}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(issues(&pool).await, [first]);
    assert_eq!(active(&pool, &who).await, Some(first));

    // "Another issue": a second title, same ISSN, and the active one.
    let (status, body) = answer(&app, &who, &format!("code={ISSUE_2}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("feedback-skeleton"), "{body}");
    let ids = issues(&pool).await;
    assert_eq!(ids.len(), 2);
    assert_eq!(active(&pool, &who).await, Some(ids[1]));
}

#[sqlx::test(migrations = "./migrations")]
async fn an_answer_that_no_longer_holds_opens_nothing(pool: DbPool) {
    let app = router(&pool);
    seed_admin(&pool, "mg-admin").await;
    let who = Browser::login(&app, "mg-admin").await;
    scan(&app, &who, ISSUE_1).await;
    let first = issues(&pool).await[0];
    scan(&app, &who, "9782070360246").await;
    let book = active(&pool, &who).await.unwrap();

    // A title that is not an issue of this magazine.
    let (status, body) = answer(&app, &who, &format!("code={ISSUE_1}&title_id={book}")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("data-feedback-variant=\"warning\""), "{body}");
    // The issue was deleted since the question.
    scan(&app, &who, ISSUE_1).await;
    sqlx::query("UPDATE titles SET deleted_at = NOW() WHERE id = ?")
        .bind(first)
        .execute(&pool)
        .await
        .unwrap();
    let (_, body) = answer(&app, &who, &format!("code={ISSUE_1}&title_id={first}")).await;
    assert!(body.contains("data-feedback-variant=\"warning\""), "{body}");
    assert_eq!(active(&pool, &who).await, None);
    assert!(issues(&pool).await.is_empty());

    // Not a magazine's barcode.
    for code in ["9782070360246", "9770378595001", ""] {
        let (status, _) = answer(&app, &who, &format!("code={code}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{code}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn an_issn_typed_with_its_hyphen_is_found_by_the_scan(pool: DbPool) {
    let app = router(&pool);
    seed_admin(&pool, "mg-admin").await;
    let who = Browser::login(&app, "mg-admin").await;
    let genre: u64 = sqlx::query_scalar("SELECT id FROM genres WHERE deleted_at IS NULL LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (status, body) = who
        .post_form(
            &app,
            "/catalog/title",
            &format!("title=Hearing&media_type=magazine&genre_id={genre}&language=en&issn=0378-5955&issue_number=12"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(issues(&pool).await.len(), 1);
    let body = scan(&app, &who, ISSUE_1).await;
    assert!(body.contains("data-issue-question") && body.contains("Hearing"), "{body}");
}

#[sqlx::test(migrations = "./migrations")]
async fn an_issn_stored_with_a_small_x_can_be_opened(pool: DbPool) {
    let app = router(&pool);
    seed_admin(&pool, "mg-admin").await;
    let who = Browser::login(&app, "mg-admin").await;
    let code = "9772434561006"; // ISSN 2434-561X
    scan(&app, &who, code).await;
    let id = active(&pool, &who).await.unwrap();
    sqlx::query("UPDATE titles SET issn = '2434561x' WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let body = scan(&app, &who, code).await;
    assert!(body.contains("data-issue-question"), "{body}");
    let (_, body) = answer(&app, &who, &format!("code={code}&title_id={id}")).await;
    assert!(!body.contains("data-feedback-variant=\"warning\""), "{body}");
    assert_eq!(active(&pool, &who).await, Some(id));
}

/// The BnF's record describes the magazine: it names a title still called by
/// its ISSN, and never replaces what an issue already has.
#[sqlx::test(migrations = "./migrations")]
async fn a_magazine_record_names_a_new_issue_and_spares_a_named_one(pool: DbPool) {
    let app = router(&pool);
    seed_admin(&pool, "mg-admin").await;
    let who = Browser::login(&app, "mg-admin").await;
    scan(&app, &who, ISSUE_1).await;
    let id = issues(&pool).await[0];
    let record = MetadataResult {
        title: Some("Géo".to_string()),
        subtitle: Some("un nouveau monde".to_string()),
        publisher: Some("Prisma".to_string()),
        language: Some("de".to_string()),
        ..MetadataResult::default()
    };
    update_title_from_metadata(&pool, id, &record).await.unwrap();
    let title = TitleModel::find_by_id(&pool, id).await.unwrap().unwrap();
    assert_eq!((title.title.as_str(), title.language.as_str()), ("Géo", "de"));

    // Named by hand, without the edit form's protection (as "New title" does).
    sqlx::query("UPDATE titles SET title = 'Géo n° 512', publisher = 'Mine', subtitle = NULL, language = 'fr' WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    update_title_from_metadata(&pool, id, &record).await.unwrap();
    let title = TitleModel::find_by_id(&pool, id).await.unwrap().unwrap();
    assert_eq!((title.title.as_str(), title.language.as_str()), ("Géo n° 512", "fr"));
    assert_eq!(title.publisher.as_deref(), Some("Mine"));
    assert_eq!(title.subtitle.as_deref(), Some("un nouveau monde"), "an empty field is filled");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_failed_lookup_names_the_issn(pool: DbPool) {
    let app = router(&pool);
    seed_admin(&pool, "mg-admin").await;
    let who = Browser::login(&app, "mg-admin").await;
    scan(&app, &who, ISSUE_1).await;
    sqlx::query("UPDATE pending_metadata_updates SET status = 'failed', resolved_at = NOW()")
        .execute(&pool)
        .await
        .unwrap();
    // Any HTMX answer of the catalog page carries the result.
    let body = scan(&app, &who, "V0001").await;
    assert!(body.contains("ISSN 03785955") && !body.contains("ISBN"), "{body}");
}
