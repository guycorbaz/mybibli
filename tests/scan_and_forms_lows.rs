//! Story 21-8 — the Lows of the epic 17 reviews (scan and forms): a
//! lowercase L-code is that L-code (#661 item 1, D12), the loan form takes a
//! lowercase V-code (#661 item 3), the catalog scan answers in the request
//! locale (#661 item 5, #669 item 9), a written ISBN with a wrong check digit
//! reaches the checksum refusal (#669 item 8), the API answers an empty page
//! past a `#<id>` hit (#667, D13), the wish list refuses a separator-only
//! ISBN (#669 item 12).
//!
//! Run locally:
//!     SQLX_OFFLINE=true DATABASE_URL='mysql://root:root_test@localhost:3307/mybibli_rust_test' \
//!         cargo test --test integration scan_and_forms_lows::

use crate::common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::mcp::{add_volume, router, seed_key, seed_title};
use common::web::{Browser, body_string, seed_admin};
use mybibli::db::DbPool;
use mybibli::models::api_key::ApiKeyScope;
use mybibli::models::session::SessionModel;
use mybibli::utils::url_encode;
use tower::ServiceExt;

/// A logged-in browser whose user reads `lang`, plus the router.
async fn setup(pool: &DbPool, lang: &str) -> (axum::Router, Browser) {
    seed_admin(pool, "lows_admin").await;
    sqlx::query("UPDATE users SET preferred_language = ? WHERE username = 'lows_admin'")
        .bind(lang)
        .execute(pool)
        .await
        .unwrap();
    let router = router(pool);
    let browser = Browser::login(&router, "lows_admin").await;
    (router, browser)
}

async fn seed_location(pool: &DbPool, label: &str) -> u64 {
    sqlx::query("INSERT INTO storage_locations (label, name, node_type, parent_id) VALUES (?, ?, 'Room', NULL)")
        .bind(label)
        .bind(format!("Room {label}"))
        .execute(pool)
        .await
        .unwrap()
        .last_insert_id()
}

async fn scan(router: &axum::Router, browser: &Browser, code: &str) -> (StatusCode, String) {
    browser
        .post_form(router, "/catalog/scan", &format!("code={}", url_encode(code)))
        .await
}

async fn title_count(pool: &DbPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM titles WHERE deleted_at IS NULL")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn a_lowercase_lcode_activates_that_location(pool: DbPool) {
    let (router, browser) = setup(&pool, "en").await;
    let location = seed_location(&pool, "L0821").await;

    let (status, body) = scan(&router, &browser, "l0821").await;

    assert_eq!(status, StatusCode::OK);
    assert!(!body.contains("not recognized"), "not code_unsupported: {body}");
    assert!(body.contains("Room L0821"), "the location is named: {body}");
    let active = SessionModel::get_active_location(&pool, &browser.cookie).await.unwrap();
    assert_eq!(active, Some(location));
}

#[sqlx::test(migrations = "./migrations")]
async fn the_home_scan_opens_a_location_from_a_lowercase_lcode(pool: DbPool) {
    let (router, browser) = setup(&pool, "en").await;
    let location = seed_location(&pool, "L0822").await;

    let res = browser.send(&router, "GET", "/scan?code=l0822", "", true).await;

    assert_eq!(res.status(), StatusCode::OK);
    let target = res
        .headers()
        .get("hx-redirect")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let _ = body_string(res).await;
    assert_eq!(target.as_deref(), Some(format!("/location/{location}").as_str()));
}

#[sqlx::test(migrations = "./migrations")]
async fn a_prefixed_isbn_with_a_wrong_check_digit_gets_the_checksum_refusal(pool: DbPool) {
    let (router, browser) = setup(&pool, "en").await;
    for code in ["ISBN 978-2-07-036024-7", "978-2-07-036024-7", "ISBN 2-07-036024-0"] {
        let (status, body) = scan(&router, &browser, code).await;
        assert_eq!(status, StatusCode::OK, "{code}");
        assert!(body.contains("the check digit does not match"), "{code}: {body}");
        assert!(!body.contains("not recognized"), "{code}: {body}");
    }
    assert_eq!(title_count(&pool).await, 0, "nothing created");
}

#[sqlx::test(migrations = "./migrations")]
async fn the_catalog_scan_answers_in_the_request_locale(pool: DbPool) {
    let (router, browser) = setup(&pool, "fr").await;

    // The checksum refusal (#669 item 9).
    let (_, body) = scan(&router, &browser, "ISBN 978-2-07-036024-7").await;
    assert!(body.contains("la clé de contrôle ne correspond pas"), "{body}");

    // An unknown L-code (#661 item 5).
    let (_, body) = scan(&router, &browser, "l0823").await;
    assert!(body.contains("Aucun emplacement ne porte l’étiquette L0823"), "French, canonical code: {body}");

    // An existing title (#661 item 5).
    let isbn = "9782070360246";
    let _ = scan(&router, &browser, isbn).await;
    let (_, body) = scan(&router, &browser, isbn).await;
    assert!(body.contains("déjà dans votre catalogue"), "French, not the global English: {body}");
}

#[sqlx::test(migrations = "./migrations")]
async fn the_loan_form_takes_a_lowercase_vcode(pool: DbPool) {
    let (router, browser) = setup(&pool, "en").await;
    let title = seed_title(&pool, "Lows loan").await;
    let volume = add_volume(&pool, title, "V0042", None).await;
    let borrower = sqlx::query("INSERT INTO borrowers (name) VALUES ('Lows borrower')")
        .execute(&pool)
        .await
        .unwrap()
        .last_insert_id();

    let (status, body) = browser
        .post_form(&router, "/loans", &format!("volume_label=v0042&borrower_id={borrower}"))
        .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("V0042"), "canonical label in the answer: {body}");
    let loans: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM loans WHERE volume_id = ? AND borrower_id = ? AND returned_at IS NULL AND deleted_at IS NULL",
    )
    .bind(volume)
    .bind(borrower)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(loans, 1, "the loan is registered");
}

async fn api_titles(router: &axum::Router, key: &str, query: &str) -> serde_json::Value {
    let res = router
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/titles?{query}"))
                .header("authorization", format!("Bearer {key}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    serde_json::from_str(&body_string(res).await).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn the_api_answers_an_empty_page_past_an_id_hit(pool: DbPool) {
    let key = seed_key(&pool, ApiKeyScope::Read).await;
    let router = router(&pool);
    let title = seed_title(&pool, "Lows API").await;

    let first = api_titles(&router, &key, &format!("q=%23{title}")).await;
    assert_eq!(first["items"].as_array().unwrap().len(), 1, "{first}");
    assert_eq!(first["page"], 1);

    let second = api_titles(&router, &key, &format!("q=%23{title}&page=2")).await;
    assert_eq!(second["items"].as_array().unwrap().len(), 0, "{second}");
    assert_eq!(second["page"], 2);
    assert_eq!(second["total_pages"], 1, "{second}");
    assert_eq!(second["total_items"], 1, "{second}");
}

async fn wish_count(pool: &DbPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM wishlist_items WHERE deleted_at IS NULL")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn the_wish_list_refuses_a_separator_only_isbn(pool: DbPool) {
    let (router, browser) = setup(&pool, "en").await;

    let res = browser
        .send(&router, "POST", "/wishlist", "mode=isbn&isbn=---&title=Lows+wish", false)
        .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body = body_string(res).await;
    assert!(body.contains("Not an ISBN"), "{body}");
    assert_eq!(wish_count(&pool).await, 0, "nothing stored");

    // A blank ISBN in ISBN mode stays "no ISBN", as before.
    let res = browser
        .send(&router, "POST", "/wishlist", "mode=isbn&isbn=&title=Lows+wish", false)
        .await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(wish_count(&pool).await, 1);
}

/// Review pass 1 (L1) — shelving the last volume on an organizational
/// L-code is refused in the request locale (`VolumeService::assign_location`).
#[sqlx::test(migrations = "./migrations")]
async fn the_lcode_shelve_refusal_is_in_the_request_locale(pool: DbPool) {
    let (router, browser) = setup(&pool, "fr").await;
    let title = seed_title(&pool, "Lows shelve").await;
    add_volume(&pool, title, "V0043", None).await;
    let location = seed_location(&pool, "L0824").await;
    sqlx::query("UPDATE storage_locations SET is_organizational = TRUE WHERE id = ?")
        .bind(location)
        .execute(&pool)
        .await
        .unwrap();
    SessionModel::set_last_volume_label(&pool, &browser.cookie, "V0043").await.unwrap();

    let (status, body) = scan(&router, &browser, "L0824").await;

    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("est organisationnel"), "French refusal: {body}");
}
