//! #696 — requests that cannot use a session leave no row in `sessions`,
//! and an unrouted path answers 404 before CSRF. Story 21-7 (#699, #702,
//! #703): a cookie naming no row is treated like no cookie, and an
//! anonymous row is stored only by an answer that carries its CSRF token.
//!
//! The whole router runs (`tower::oneshot`), so the session resolver, the
//! CSRF layer and the fallback are exercised in their real order.

use crate::common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use mybibli::db::DbPool;
use tower::ServiceExt;

use common::mcp::router;
use common::web::{Browser, body_string, seed_admin};

async fn session_rows(pool: &DbPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Send `method path` without any cookie; status, `Set-Cookie: session=`
/// presence and body.
async fn send(pool: &DbPool, method: &str, path: &str, body: &str) -> (StatusCode, bool, String) {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = router(pool).oneshot(req).await.unwrap();
    let status = res.status();
    let sets_cookie = res
        .headers()
        .get_all(axum::http::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.starts_with("session="));
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, sets_cookie, String::from_utf8_lossy(&bytes).to_string())
}

#[sqlx::test(migrations = "./migrations")]
async fn post_mcp_answers_404_naming_the_endpoint_without_a_session_row(pool: DbPool) {
    let before = session_rows(&pool).await;
    let (status, sets_cookie, body) =
        send(&pool, "POST", "/mcp", r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("/api/mcp"), "{body}");
    assert!(!sets_cookie);
    assert_eq!(session_rows(&pool).await, before);
}

#[sqlx::test(migrations = "./migrations")]
async fn unrouted_and_api_requests_persist_no_session(pool: DbPool) {
    let before = session_rows(&pool).await;
    for (method, path, expected) in [
        ("GET", "/does-not-exist", StatusCode::NOT_FOUND),
        ("POST", "/does-not-exist", StatusCode::NOT_FOUND),
        ("DELETE", "/does-not-exist/42", StatusCode::NOT_FOUND),
        ("GET", "/api/v1/titles", StatusCode::UNAUTHORIZED),
        ("POST", "/api/mcp", StatusCode::UNAUTHORIZED),
    ] {
        let (status, sets_cookie, body) = send(&pool, method, path, "").await;
        assert_eq!(status, expected, "{method} {path}: {body}");
        assert!(!sets_cookie, "{method} {path} set a session cookie");
    }
    assert_eq!(session_rows(&pool).await, before);
}

/// Also what a browser meets once its session cookie expired (Max-Age):
/// the same refusal as before #696 — HTMX gets the 403 "session expired,
/// reload" entry (the page stays), a plain anonymous form the 303 to
/// `/login` — but no row and no cookie.
#[sqlx::test(migrations = "./migrations")]
async fn a_cookieless_post_to_a_route_is_refused_without_a_session_row(pool: DbPool) {
    let before = session_rows(&pool).await;
    let req = Request::post("/catalog/scan")
        .header("hx-request", "true")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from("code=9782070360246"))
        .unwrap();
    let res = router(&pool).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(res.headers().get("hx-trigger").unwrap(), "csrf-rejected");
    assert_eq!(res.headers().get("cache-control").unwrap(), "no-store");
    assert!(res.headers().get(axum::http::header::SET_COOKIE).is_none());

    let req = Request::post("/catalog/scan")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from("code=9782070360246"))
        .unwrap();
    let res = router(&pool).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(res.headers().get("location").unwrap(), "/login");
    assert_eq!(session_rows(&pool).await, before);
}

/// Two `session=` cookies (anti-shadowing): neither can be picked, so the
/// request runs unstored like a cookieless one (story 21-7, D8) — refused
/// with no row and no cookie. (Before 21-7 the resolver minted a row and a
/// cookie here, then CSRF refused anyway.)
#[sqlx::test(migrations = "./migrations")]
async fn two_session_cookies_are_refused_like_a_cookieless_request(pool: DbPool) {
    let before = session_rows(&pool).await;
    let req = Request::post("/catalog/scan")
        .header("cookie", "session=aaa; session=bbb")
        .header("hx-request", "true")
        .body(Body::from("code=9782070360246"))
        .unwrap();
    let res = router(&pool).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(res.headers().get("hx-trigger").unwrap(), "csrf-rejected");
    assert!(res.headers().get(axum::http::header::SET_COOKIE).is_none());
    assert_eq!(session_rows(&pool).await, before);
}

/// The value of the `session=` Set-Cookie of a response, if any.
fn set_session_cookie(res: &axum::response::Response) -> Option<String> {
    res.headers()
        .get_all(axum::http::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|v| v.strip_prefix("session="))
        .map(|v| v.split(';').next().unwrap_or("").to_string())
}

/// The `content` of the page's `<meta name="csrf-token">`.
fn meta_csrf(html: &str) -> String {
    let needle = "name=\"csrf-token\" content=\"";
    let start = html.find(needle).expect("csrf-token meta tag") + needle.len();
    let end = html[start..].find('"').unwrap();
    html[start..start + end].to_string()
}

/// #699 (D8) — a state-changing request whose cookie names no row (bogus,
/// purged, replayed) mints nothing and meets the cookieless refusal: HTMX
/// the 403 "session expired" entry, a plain anonymous form the 303 to
/// `/login`.
#[sqlx::test(migrations = "./migrations")]
async fn a_dead_cookie_post_is_refused_without_a_session_row(pool: DbPool) {
    let before = session_rows(&pool).await;
    let req = Request::post("/catalog/scan")
        .header("cookie", "session=bogus-or-purged-token")
        .header("hx-request", "true")
        .header("x-csrf-token", "whatever-the-page-held")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from("code=9782070360246"))
        .unwrap();
    let res = router(&pool).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(res.headers().get("hx-trigger").unwrap(), "csrf-rejected");
    assert!(res.headers().get(axum::http::header::SET_COOKIE).is_none());
    assert!(res.headers().get("x-csrf-token-rotated").is_none());
    let body = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
    let body = String::from_utf8_lossy(&body);
    assert!(body.contains("Session expired") || body.contains("Session expirée"), "{body}");

    let req = Request::post("/language")
        .header("cookie", "session=bogus-or-purged-token")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from("lang=en&next=%2F&_csrf_token=whatever"))
        .unwrap();
    let res = router(&pool).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(res.headers().get("location").unwrap(), "/login");
    assert!(res.headers().get(axum::http::header::SET_COOKIE).is_none());
    assert_eq!(session_rows(&pool).await, before);
}

/// #699 — the same for a cookie whose row was soft-deleted (logout, purge
/// of a deactivated user's sessions): no row comes back for it.
#[sqlx::test(migrations = "./migrations")]
async fn a_soft_deleted_row_cookie_post_is_refused_without_a_new_row(pool: DbPool) {
    sqlx::query(
        "INSERT INTO sessions (token, user_id, csrf_token, data, last_activity, deleted_at) \
         VALUES ('gone-anon-tok', NULL, 'gone-csrf', '{}', UTC_TIMESTAMP(), UTC_TIMESTAMP())",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = session_rows(&pool).await;
    let req = Request::post("/session/keepalive")
        .header("cookie", "session=gone-anon-tok")
        .header("hx-request", "true")
        .header("x-csrf-token", "gone-csrf")
        .body(Body::empty())
        .unwrap();
    let res = router(&pool).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert!(res.headers().get(axum::http::header::SET_COOKIE).is_none());
    assert_eq!(session_rows(&pool).await, before);
}

/// #703 (D9) — a failed `POST /login`, cookieless or with a dead cookie,
/// answers the login page with a stored row and its cookie, so the page's
/// next form (the language toggle) passes CSRF.
#[sqlx::test(migrations = "./migrations")]
async fn a_failed_login_page_gets_its_row_and_cookie(pool: DbPool) {
    seed_admin(&pool, "failedlogin").await;
    for cookie in [None, Some("session=dead-cookie-token")] {
        let before = session_rows(&pool).await;
        let mut req = Request::post("/login")
            .header("content-type", "application/x-www-form-urlencoded");
        if let Some(c) = cookie {
            req = req.header("cookie", c);
        }
        let res = router(&pool)
            .oneshot(req.body(Body::from("username=failedlogin&password=wrong")).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{cookie:?}");
        let token = set_session_cookie(&res).expect("the login page sets the session cookie");
        let html = body_string(res).await;
        let csrf = meta_csrf(&html);
        assert_eq!(session_rows(&pool).await, before + 1, "{cookie:?}");
        let stored: String = sqlx::query_scalar(
            "SELECT csrf_token FROM sessions WHERE token = ? AND user_id IS NULL AND deleted_at IS NULL",
        )
        .bind(&token)
        .fetch_one(&pool)
        .await
        .expect("the row the cookie names");
        assert_eq!(stored, csrf, "the page embeds the stored token");

        // The page's language toggle now passes CSRF (303 to `next`).
        let res = router(&pool)
            .oneshot(
                Request::post("/language")
                    .header("cookie", format!("session={token}"))
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(format!("lang=en&next=%2Flogin&_csrf_token={csrf}")))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER, "{cookie:?}");
        assert_eq!(res.headers().get("location").unwrap(), "/login", "{cookie:?}");
    }
}

/// A login with a dead cookie still signs in (`POST /login` stays exempt),
/// leaving only the authenticated row.
#[sqlx::test(migrations = "./migrations")]
async fn a_dead_cookie_login_still_signs_in(pool: DbPool) {
    seed_admin(&pool, "deadcookie").await;
    let before = session_rows(&pool).await;
    let res = router(&pool)
        .oneshot(
            Request::post("/login")
                .header("cookie", "session=dead-cookie-token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from("username=deadcookie&password=librarian"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    let token = set_session_cookie(&res).expect("the authenticated cookie");
    assert_eq!(session_rows(&pool).await, before + 1);
    let user: Option<i64> = sqlx::query_scalar(
        "SELECT CAST(user_id AS SIGNED) FROM sessions WHERE token = ? AND deleted_at IS NULL",
    )
    .bind(percent_encoding::percent_decode_str(&token).decode_utf8_lossy().to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(user.is_some(), "the row is the authenticated one");
}

/// #702 (D9) — cookieless GETs whose answer carries no token store
/// nothing: a redirect (a Librarian page for an anonymous visitor) and an
/// error answer (an unknown title).
#[sqlx::test(migrations = "./migrations")]
async fn cookieless_redirects_and_errors_store_no_row(pool: DbPool) {
    let before = session_rows(&pool).await;
    for (path, expected) in [
        ("/borrowers", StatusCode::SEE_OTHER),
        ("/admin", StatusCode::SEE_OTHER),
        ("/title/999999999", StatusCode::NOT_FOUND),
    ] {
        let (status, sets_cookie, body) = send(&pool, "GET", path, "").await;
        assert_eq!(status, expected, "{path}: {body}");
        assert!(!sets_cookie, "{path} set a session cookie");
    }
    assert_eq!(session_rows(&pool).await, before);
}

/// #37 kept — a dead cookie on a page view gets a fresh stored row, its
/// cookie and the rotated token, so a long-lived tab re-syncs.
#[sqlx::test(migrations = "./migrations")]
async fn a_dead_cookie_page_view_gets_a_fresh_row_and_the_rotated_token(pool: DbPool) {
    let before = session_rows(&pool).await;
    let res = router(&pool)
        .oneshot(
            Request::get("/")
                .header("cookie", "session=purged-row-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(set_session_cookie(&res).is_some());
    let rotated = res
        .headers()
        .get("x-csrf-token-rotated")
        .expect("rotated token")
        .to_str()
        .unwrap()
        .to_string();
    let html = body_string(res).await;
    assert_eq!(meta_csrf(&html), rotated);
    assert_eq!(session_rows(&pool).await, before + 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn cookieless_head_and_options_persist_no_session(pool: DbPool) {
    let before = session_rows(&pool).await;
    for method in ["HEAD", "OPTIONS"] {
        let (_, sets_cookie, _) = send(&pool, method, "/catalog", "").await;
        assert!(!sets_cookie, "{method}");
    }
    assert_eq!(session_rows(&pool).await, before);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_cookieless_page_view_still_mints_an_anonymous_session(pool: DbPool) {
    let before = session_rows(&pool).await;
    let (status, sets_cookie, _) = send(&pool, "GET", "/login", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(sets_cookie);
    assert_eq!(session_rows(&pool).await, before + 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_cookieless_login_still_signs_in(pool: DbPool) {
    seed_admin(&pool, "cookieless").await;
    let before = session_rows(&pool).await;
    // `Browser::login` posts `/login` without any cookie, then loads `/`
    // with the session cookie it got.
    let browser = Browser::login(&router(&pool), "cookieless").await;
    assert!(!browser.cookie.is_empty());
    assert!(!browser.csrf.is_empty());
    // Only the authenticated row: no anonymous row for the cookieless POST.
    assert_eq!(session_rows(&pool).await, before + 1);
}
