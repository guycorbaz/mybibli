//! Story 8-8 setup wizard integration tests.
//!
//! Drives the whole router through `tower::oneshot` against a fresh
//! `#[sqlx::test]` database so every middleware (CSP → SetupGate →
//! SessionResolve → Locale → CSRF → handler) runs end-to-end.
//!
//! These tests need a live MariaDB on port 3307 (per CLAUDE.md
//! "DB-backed integration tests"). To run them locally:
//!
//! ```bash
//! docker compose -f tests/docker-compose.rust-test.yml up -d
//! SQLX_OFFLINE=true \
//!     DATABASE_URL='mysql://root:root_test@localhost:3307/mybibli_rust_test' \
//!     cargo test --test setup_wizard
//! ```

use crate::common::state::{StateExt, state_with_pool};
use crate::common::web::{Browser, get_anonymous, seed_admin, seed_librarian};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use mybibli::db::DbPool;
use mybibli::middleware::setup_gate::{force_set_active, SetupGateState};
use tower::ServiceExt;

/// Every test in this file starts with the wizard ACTIVE — it exercises
/// the wizard flow, so flipping the cache once at the state is shorter
/// than calling `force_set_active` per test (#697: `with_setup_gate`).
const WIZARD_ACTIVE: SetupGateState = SetupGateState {
    active: true,
    bypass_via_env: false,
};

fn app(state: mybibli::AppState) -> axum::Router {
    mybibli::routes::build_router(state)
}

/// Soft-delete the dev_librarian user that the seed migration plants on
/// every fresh DB. The wizard predicate is `active_admin_count == 0`,
/// so a librarian alone keeps the gate firing — but we still want to
/// start each test from a known-clean state.
async fn ensure_no_admin(pool: &DbPool) {
    sqlx::query("UPDATE users SET deleted_at = NOW() WHERE role = 'admin'")
        .execute(pool)
        .await
        .unwrap();
}

/// Return the (cookie, csrf_token) tuple for an anonymous browser. The
/// session-resolve middleware mints both on the first request hit.
///
/// The caller passes its `&DbPool` explicitly because the
/// `#[sqlx::test]` macro provisions a throwaway database per test
/// (e.g. `_sqlx_test_<random>`), and we need to query THAT database
/// for the session row — NOT the base `DATABASE_URL` schema. The
/// previous `pool_from_router_state(router)` helper short-circuited
/// to `DATABASE_URL`, which has no `sessions` table after sqlx-cli
/// drops it post-prepare; it 1146'd as soon as the wizard tests
/// landed in the CI db-integration allowlist.
async fn anonymous_session(router: &axum::Router, pool: &DbPool) -> (String, String) {
    let res = router
        .clone()
        .oneshot(Request::get("/setup").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK, "GET /setup should render");

    let cookie = res
        .headers()
        .get_all(axum::http::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|s| s.starts_with("session="))
        .expect("session cookie minted")
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let session_token = cookie.trim_start_matches("session=").to_string();
    let session_token = percent_encoding::percent_decode_str(&session_token)
        .decode_utf8_lossy()
        .into_owned();
    let csrf_token: (String,) =
        sqlx::query_as("SELECT csrf_token FROM sessions WHERE token = ?")
            .bind(&session_token)
            .fetch_one(pool)
            .await
            .unwrap();
    (cookie, csrf_token.0)
}

/// AC1 — gate middleware redirects every non-whitelisted route to
/// `/setup` while the wizard is active.
#[sqlx::test(migrations = "./migrations")]
async fn gate_redirects_to_setup_when_active(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool).with_setup_gate(WIZARD_ACTIVE));

    for path in ["/", "/catalog", "/login", "/admin"] {
        let res = router
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            res.status(),
            StatusCode::SEE_OTHER,
            "GET {path} should 303 to /setup while wizard active"
        );
        assert_eq!(
            res.headers().get("location").unwrap(),
            "/setup",
            "GET {path} should redirect to /setup"
        );
    }
}

/// AC1 — whitelisted paths flow through unchanged.
#[sqlx::test(migrations = "./migrations")]
async fn gate_lets_whitelisted_paths_through(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool).with_setup_gate(WIZARD_ACTIVE));

    let res = router
        .clone()
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let res = router
        .clone()
        .oneshot(Request::get("/setup").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

/// AC2 — GET /setup renders the Step 1 panel on a pristine DB.
#[sqlx::test(migrations = "./migrations")]
async fn get_setup_renders_step_1_when_no_admin(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool).with_setup_gate(WIZARD_ACTIVE));

    let res = router
        .clone()
        .oneshot(Request::get("/setup").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), 32 * 1024)
        .await
        .unwrap();
    let html = String::from_utf8_lossy(&body);
    assert!(
        html.contains("autocomplete=\"username\""),
        "Step 1 admin panel should include the username field"
    );
    assert!(
        html.contains("name=\"_csrf_token\""),
        "Form must include CSRF token input"
    );
}

/// AC4 + AC13 — Step 1 single-flight admin creation. After a successful
/// POST, the predicate flips, the cache invalidates, and the resolver
/// lands the next GET on Step 2.
#[sqlx::test(migrations = "./migrations")]
async fn step_1_creates_admin_and_resolver_advances(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool.clone()).with_setup_gate(WIZARD_ACTIVE));

    let (cookie, csrf) = anonymous_session(&router, &pool).await;
    let body = format!(
        "_csrf_token={csrf}&username=wizard_admin&password=wizard_pass_8chars&_back=0"
    );
    let res = router
        .clone()
        .oneshot(
            Request::post("/setup/step-1")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", &cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER, "Step 1 should 303");
    assert_eq!(res.headers().get("location").unwrap(), "/setup");

    // Admin row should exist exactly once.
    let count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users \
         WHERE role = 'admin' AND active = TRUE AND deleted_at IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count.0, 1, "exactly one admin row after Step 1");

    let username: (String,) = sqlx::query_as(
        "SELECT username FROM users \
         WHERE role = 'admin' AND deleted_at IS NULL LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(username.0, "wizard_admin");
}

/// AC4 — short password is rejected and re-renders Step 1 with a 400.
#[sqlx::test(migrations = "./migrations")]
async fn step_1_rejects_short_password(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool.clone()).with_setup_gate(WIZARD_ACTIVE));

    let (cookie, csrf) = anonymous_session(&router, &pool).await;
    let body = format!("_csrf_token={csrf}&username=wizard_admin&password=short&_back=0");
    let res = router
        .clone()
        .oneshot(
            Request::post("/setup/step-1")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", &cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // `ensure_no_admin` soft-deletes the seeded admin (sets `deleted_at`)
    // rather than hard-deleting, so the count must filter on
    // `deleted_at IS NULL` — otherwise the seed admin row makes this
    // count 1 even though the wizard's predicate sees zero ACTIVE admins.
    let count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users WHERE role = 'admin' AND deleted_at IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count.0, 0, "no active admin row after rejected Step 1");
}

/// CR #96 — AC13 concurrent first-launch race. Two browsers race
/// through Step 1 with the SAME username: the settings-row lock and the
/// COUNT behind it, then the `uq_users_username` constraint, leave exactly
/// one admin row. Different names:
/// `two_browsers_never_create_two_administrators`.
///
/// `#[sqlx::test]` provisions a multi-connection pool (default 10),
/// so `tokio::spawn` × 2 against `router.clone()` exercises true
/// concurrent execution.
#[sqlx::test(migrations = "./migrations")]
async fn step_1_concurrent_same_username_produces_one_admin(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool.clone()).with_setup_gate(WIZARD_ACTIVE));

    // Each "browser" needs its own anonymous session + CSRF — the
    // sessions are minted sequentially because session-resolve
    // middleware writes to `sessions` and we want both rows landed
    // before the race begins.
    let (cookie_a, csrf_a) = anonymous_session(&router, &pool).await;
    let (cookie_b, csrf_b) = anonymous_session(&router, &pool).await;
    assert_ne!(cookie_a, cookie_b, "browsers must hold distinct sessions");

    let body_a = format!(
        "_csrf_token={csrf_a}&username=race_admin&password=race_pass_8chars&_back=0"
    );
    let body_b = format!(
        "_csrf_token={csrf_b}&username=race_admin&password=race_pass_8chars&_back=0"
    );

    let router_a = router.clone();
    let router_b = router.clone();
    let handle_a = tokio::spawn(async move {
        router_a
            .oneshot(
                Request::post("/setup/step-1")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("cookie", &cookie_a)
                    .body(Body::from(body_a))
                    .unwrap(),
            )
            .await
            .unwrap()
    });
    let handle_b = tokio::spawn(async move {
        router_b
            .oneshot(
                Request::post("/setup/step-1")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("cookie", &cookie_b)
                    .body(Body::from(body_b))
                    .unwrap(),
            )
            .await
            .unwrap()
    });
    let (res_a, res_b) = (handle_a.await.unwrap(), handle_b.await.unwrap());

    // Exactly ONE 303 winner. The other is either:
    //   - 409 from `username_taken` when both txs raced past the COUNT
    //     and the UNIQUE caught the second INSERT, OR
    //   - 303 from `admin_already_created` when the second tx began
    //     AFTER the first committed (count = 1 → ROLLBACK + flash).
    // We tolerate both loser shapes; what matters is the row count.
    let statuses = [res_a.status(), res_b.status()];
    let count_303 = statuses.iter().filter(|s| **s == StatusCode::SEE_OTHER).count();
    let count_409 = statuses.iter().filter(|s| **s == StatusCode::CONFLICT).count();
    assert!(
        count_303 >= 1,
        "at least one Step 1 POST must be the 303 winner; got {statuses:?}"
    );
    assert_eq!(
        count_303 + count_409,
        2,
        "both responses must be 303 or 409; got {statuses:?}"
    );

    // The AC13 invariant: regardless of which loser shape fired,
    // exactly ONE active admin row exists.
    let count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users \
         WHERE role = 'admin' AND active = TRUE AND deleted_at IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        count.0, 1,
        "AC13: exactly one admin row after concurrent Step 1 race"
    );
}

/// AC8 — once `setup_completed_at` is written, GET /setup returns 404.
#[sqlx::test(migrations = "./migrations")]
async fn setup_returns_404_after_completion(pool: DbPool) {
    ensure_no_admin(&pool).await;

    // Manually mark the wizard complete so we can assert the post-state
    // without driving every step.
    sqlx::query(
        "UPDATE settings SET setting_value = '2026-04-29T12:00:00Z', version = version + 1 \
         WHERE setting_key = 'setup_completed_at'",
    )
    .execute(&pool)
    .await
    .unwrap();

    // State carries `active=true`, but the gate refresh would flip it to
    // false. Force-flip via the test helper to mirror what the wizard
    // would have done.
    let state = state_with_pool(pool).with_setup_gate(WIZARD_ACTIVE);
    force_set_active(&state.setup_gate, false);

    let router = app(state);

    let res = router
        .clone()
        .oneshot(Request::get("/setup").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(
        res.status(),
        StatusCode::NOT_FOUND,
        "GET /setup must 404 once wizard is complete"
    );
}

/// AC14 — full happy path: anonymous browser → Step 1 → Step 2 →
/// Step 3 → Step 4 → /setup is 404 → POST /login with the new admin
/// works.
///
/// Story 8-8 review P14. Before this test, `tests/setup_wizard.rs`
/// only validated Step 1's 303 (it never re-GETted /setup to confirm
/// the wizard advanced); review finding P1 (the resolver short-
/// circuited on `admin_count > 0`) was therefore invisible in CI.
#[sqlx::test(migrations = "./migrations")]
async fn full_happy_path_step_1_through_login(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool.clone()).with_setup_gate(WIZARD_ACTIVE));

    // ── Step 1 ────────────────────────────────────────────────────
    let (anon_cookie, anon_csrf) = anonymous_session(&router, &pool).await;
    let body = format!(
        "_csrf_token={anon_csrf}&username=happy_admin&password=happy_pass_42&_back=0"
    );
    let res = router
        .clone()
        .oneshot(
            Request::post("/setup/step-1")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", &anon_cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER, "Step 1 should 303");

    // Capture the new authenticated session cookie minted by Step 1.
    let new_cookie = res
        .headers()
        .get_all(axum::http::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|s| s.starts_with("session="))
        .expect("Step 1 must mint a session cookie")
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let session_token_raw = new_cookie.trim_start_matches("session=");
    let session_token = percent_encoding::percent_decode_str(session_token_raw)
        .decode_utf8_lossy()
        .into_owned();
    let new_csrf: (String,) =
        sqlx::query_as("SELECT csrf_token FROM sessions WHERE token = ?")
            .bind(&session_token)
            .fetch_one(&pool)
            .await
            .unwrap();
    let new_csrf = new_csrf.0;

    // ── GET /setup → Step 2 (provider keys) ──────────────────────
    let res = router
        .clone()
        .oneshot(
            Request::get("/setup")
                .header("cookie", &new_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        res.status(),
        StatusCode::OK,
        "GET /setup after Step 1 must render the next step (P1 regression gate)"
    );
    let html = String::from_utf8_lossy(
        &axum::body::to_bytes(res.into_body(), 64 * 1024).await.unwrap(),
    )
    .into_owned();
    assert!(
        html.contains("name=\"google_books_api_key\""),
        "GET /setup after Step 1 must render Step 2 (provider keys form), not Step 1 — got: {}",
        &html[..html.len().min(400)]
    );

    // ── Step 2 ────────────────────────────────────────────────────
    let body = format!(
        "_csrf_token={new_csrf}&google_books_api_key=test_gb_key&\
         omdb_api_key=&tmdb_api_key=&\
         skip_omdb=1&skip_tmdb=1&_back=0"
    );
    let res = router
        .clone()
        .oneshot(
            Request::post("/setup/step-2")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", &new_cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER, "Step 2 should 303");

    let res = router
        .clone()
        .oneshot(
            Request::get("/setup")
                .header("cookie", &new_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let html = String::from_utf8_lossy(
        &axum::body::to_bytes(res.into_body(), 64 * 1024).await.unwrap(),
    )
    .into_owned();
    assert!(
        html.contains("name=\"default_language\"")
            && html.contains("name=\"overdue_threshold_days\""),
        "GET /setup after Step 2 must render Step 3 (preferences)"
    );

    // ── Step 3 ────────────────────────────────────────────────────
    let body = format!(
        "_csrf_token={new_csrf}&default_language=en&overdue_threshold_days=21&_back=0"
    );
    let res = router
        .clone()
        .oneshot(
            Request::post("/setup/step-3")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", &new_cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER, "Step 3 should 303");

    let res = router
        .clone()
        .oneshot(
            Request::get("/setup")
                .header("cookie", &new_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let html = String::from_utf8_lossy(
        &axum::body::to_bytes(res.into_body(), 64 * 1024).await.unwrap(),
    )
    .into_owned();
    assert!(
        html.contains("happy_admin"),
        "GET /setup after Step 3 must render Step 4 (recap with admin username)"
    );

    // ── Step 4 / Complete ────────────────────────────────────────
    let body = format!("_csrf_token={new_csrf}&_back=0");
    let res = router
        .clone()
        .oneshot(
            Request::post("/setup/complete")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", &new_cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER, "complete should 303");
    assert_eq!(res.headers().get("location").unwrap(), "/catalog");

    // ── Post-completion: GET /setup must 404 ─────────────────────
    let res = router
        .clone()
        .oneshot(
            Request::get("/setup")
                .header("cookie", &new_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        res.status(),
        StatusCode::NOT_FOUND,
        "GET /setup must 404 after the wizard completes"
    );

    // ── Verify settings persisted what Step 2/3 wrote ────────────
    let row: (String,) = sqlx::query_as(
        "SELECT setting_value FROM settings WHERE setting_key = 'google_books_api_key'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, "test_gb_key");
    let row: (String,) = sqlx::query_as(
        "SELECT setting_value FROM settings WHERE setting_key = 'default_language'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, "en");
    let row: (String,) = sqlx::query_as(
        "SELECT setting_value FROM settings WHERE setting_key = 'overdue_loan_threshold_days'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, "21");

    // ── Verify the admin row exists with the right credentials ───
    let row: (String, String) = sqlx::query_as(
        "SELECT username, role FROM users \
         WHERE active = TRUE AND deleted_at IS NULL AND role = 'admin' \
         ORDER BY id ASC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, "happy_admin");
    assert_eq!(row.1, "admin");
}

/// `force_set_active(false)` keeps the gate inactive on subsequent
/// requests (regression for the in-test cache flip).
#[sqlx::test(migrations = "./migrations")]
async fn force_set_active_false_lets_routes_through(pool: DbPool) {
    let state = state_with_pool(pool).with_setup_gate(WIZARD_ACTIVE);
    force_set_active(&state.setup_gate, false);
    let router = app(state);

    let res = router
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    // `/` exists in the router; we only assert the gate doesn't redirect.
    assert_ne!(
        res.status(),
        StatusCode::SEE_OTHER,
        "with gate inactive, GET / should not be redirected to /setup"
    );
}

/// The `value` of the checked language radio on the Step 3 page read with
/// this `Accept-Language`.
async fn checked_language(router: &axum::Router, admin: &Browser, accept_language: &str) -> String {
    let res = router
        .clone()
        .oneshot(
            Request::get("/setup")
                .header("cookie", format!("session={}", admin.cookie))
                .header("accept-language", accept_language)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let html = String::from_utf8(body.to_vec()).unwrap();
    let checked: Vec<&str> = html
        .split("<input")
        .filter_map(|input| input.split('>').next())
        .filter(|tag| tag.contains("name=\"default_language\"") && tag.contains("checked"))
        .collect();
    assert_eq!(checked.len(), 1, "exactly one language is pre-selected: {checked:?}");
    checked[0]
        .split("value=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap()
        .to_string()
}

/// #815 — Step 3 pre-selects the reader's language while `default_language`
/// is the seeded `fr`, and a language somebody saved from then on.
#[sqlx::test(migrations = "./migrations")]
async fn step_3_preselects_the_readers_language(pool: DbPool) {
    // An administrator stands for Step 1, the marker for Step 2.
    seed_admin(&pool, "wizard_admin").await;
    sqlx::query(
        "INSERT INTO settings (setting_key, setting_value) VALUES ('setup_step_2_done', '1') \
         ON DUPLICATE KEY UPDATE setting_value = '1'",
    )
        .execute(&pool)
        .await
        .unwrap();
    // The gate is inactive as soon as an administrator exists.
    let router = app(state_with_pool(pool.clone()));
    let admin = Browser::login(&router, "wizard_admin").await;

    for reader in ["de", "en", "it", "fr"] {
        assert_eq!(checked_language(&router, &admin, reader).await, reader);
    }

    sqlx::query(
        "UPDATE settings SET setting_value = 'it', version = version + 1 \
         WHERE setting_key = 'default_language'",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        checked_language(&router, &admin, "de").await,
        "it",
        "a saved language is not replaced by the reader's"
    );
}

/// What the wizard can write: the administrators, and its settings rows.
async fn wizard_writes(pool: &DbPool) -> (Vec<(String, String, i32)>, Vec<(String, String, i32)>) {
    let admins = sqlx::query_as(
        "SELECT username, password_hash, version FROM users WHERE role = 'admin' ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let settings = sqlx::query_as(
        "SELECT setting_key, setting_value, version FROM settings ORDER BY setting_key",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    (admins, settings)
}

const WIZARD_POSTS: [(&str, &str); 6] = [
    ("/setup/step-1", "username=intruder&password=intruder_pass&_back=0"),
    ("/setup/step-1", "username=intruder&password=&_back=0"),
    ("/setup/step-2", "tmdb_api_key=intruder_key&_back=0"),
    ("/setup/step-2", "_back=1"),
    ("/setup/step-3", "default_language=it&overdue_threshold_days=3&_back=0"),
    ("/setup/complete", "_back=0"),
];

/// Once an administrator exists, an uncompleted wizard answers nobody else:
/// no page, no write. Only the signed-in administrator resumes it.
#[sqlx::test(migrations = "./migrations")]
async fn an_unfinished_wizard_answers_only_the_administrator(pool: DbPool) {
    ensure_no_admin(&pool).await;
    seed_admin(&pool, "owner").await;
    seed_librarian(&pool, "helper").await;
    let router = app(state_with_pool(pool.clone()));
    let before = wizard_writes(&pool).await;

    let res = get_anonymous(&router, "/setup").await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(res.headers()["location"], "/login?next=%2Fsetup");
    let anonymous = Browser::anonymous(&router).await;
    let librarian = Browser::login(&router, "helper").await;
    assert_eq!(librarian.get(&router, "/setup").await.0, StatusCode::FORBIDDEN);

    for (path, form) in WIZARD_POSTS {
        let body = format!("_csrf_token={}&{form}", anonymous.csrf);
        let res = anonymous.send(&router, "POST", path, &body, false).await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER, "anonymous POST {path}");
        assert_eq!(res.headers()["location"], "/login?next=%2Fsetup", "{path}");
        let body = format!("_csrf_token={}&{form}", librarian.csrf);
        let res = librarian.send(&router, "POST", path, &body, false).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "librarian POST {path}");
    }
    assert_eq!(wizard_writes(&pool).await, before, "nothing was written");

    // The administrator resumes where the wizard stopped, and finishes it.
    let owner = Browser::login(&router, "owner").await;
    let (status, html) = owner.get(&router, "/setup").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("name=\"google_books_api_key\""), "Step 2 is shown");
    let body = format!("_csrf_token={}&_back=0", owner.csrf);
    let res = owner.send(&router, "POST", "/setup/complete", &body, false).await;
    assert_eq!(res.headers()["location"], "/catalog");
    assert_eq!(owner.get(&router, "/setup").await.0, StatusCode::NOT_FOUND);
}

/// Two browsers create the first administrator at once, under two names: one
/// account, never rewritten by the browser that lost.
#[sqlx::test(migrations = "./migrations")]
async fn two_browsers_never_create_two_administrators(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool.clone()).with_setup_gate(WIZARD_ACTIVE));
    let mut posts = Vec::new();
    for name in ["first_name", "second_name"] {
        let (cookie, csrf) = anonymous_session(&router, &pool).await;
        let request = Request::post("/setup/step-1")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("cookie", cookie)
            .body(Body::from(format!(
                "_csrf_token={csrf}&username={name}&password=pass_{name}&_back=0"
            )))
            .unwrap();
        posts.push(tokio::spawn(router.clone().oneshot(request)));
    }
    for post in posts {
        assert_eq!(post.await.unwrap().unwrap().status(), StatusCode::SEE_OTHER);
    }
    let versions: Vec<(i32,)> =
        sqlx::query_as("SELECT version FROM users WHERE role = 'admin' AND deleted_at IS NULL")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(versions, [(1,)], "one administrator, as created");
}

/// The same race, step by step: while one creation is not committed the other
/// waits, then refuses. Only that one settings row is locked.
#[sqlx::test(migrations = "./migrations")]
async fn a_second_creation_waits_for_the_first_and_refuses(pool: DbPool) {
    use mybibli::services::setup::create_or_update_admin;
    ensure_no_admin(&pool).await;
    let mut first = pool.begin().await.unwrap();
    sqlx::query("SELECT setting_key FROM settings WHERE setting_key = 'setup_completed_at' FOR UPDATE")
        .execute(&mut *first)
        .await
        .unwrap();
    sqlx::query("INSERT INTO users (username, password_hash, role) VALUES ('first', 'x', 'admin')")
        .execute(&mut *first)
        .await
        .unwrap();

    let second = tokio::spawn({
        let pool = pool.clone();
        async move { create_or_update_admin(&pool, "second", "second_pass").await }
    });
    // Another setting is not locked meanwhile.
    let other = sqlx::query("UPDATE settings SET version = version + 1 WHERE setting_key = 'default_language'")
        .execute(&pool);
    tokio::time::timeout(std::time::Duration::from_secs(5), other)
        .await
        .expect("another settings row must stay writable")
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert!(!second.is_finished(), "the second creation must wait");
    first.commit().await.unwrap();
    let refused = second.await.unwrap().unwrap_err();
    assert!(refused.to_string().contains("admin_already_created"), "{refused}");
}

/// A gate cache left active after the administrator exists (Step 1 stopped
/// before its refresh) must not bounce between `/setup` and `/login`.
#[sqlx::test(migrations = "./migrations")]
async fn a_stale_gate_does_not_keep_the_login_page_away(pool: DbPool) {
    ensure_no_admin(&pool).await;
    seed_admin(&pool, "owner").await;
    let router = app(state_with_pool(pool).with_setup_gate(WIZARD_ACTIVE));
    let res = get_anonymous(&router, "/setup").await;
    assert_eq!(res.headers()["location"], "/login?next=%2Fsetup");
    let res = get_anonymous(&router, "/login?next=%2Fsetup").await;
    assert_eq!(res.status(), StatusCode::OK);
}

/// Before the first administrator, Step 1 is the only write open to a visitor:
/// nobody can close the wizard and leave the instance without an account.
#[sqlx::test(migrations = "./migrations")]
async fn only_step_1_is_open_before_the_first_administrator(pool: DbPool) {
    ensure_no_admin(&pool).await;
    let router = app(state_with_pool(pool.clone()).with_setup_gate(WIZARD_ACTIVE));
    let (cookie, csrf) = anonymous_session(&router, &pool).await;
    let before = wizard_writes(&pool).await;
    for (path, form) in WIZARD_POSTS.iter().filter(|(path, _)| *path != "/setup/step-1") {
        let res = router
            .clone()
            .oneshot(
                Request::post(*path)
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("cookie", &cookie)
                    .body(Body::from(format!("_csrf_token={csrf}&{form}")))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.headers()["location"], "/login?next=%2Fsetup", "{path}");
    }
    assert_eq!(wizard_writes(&pool).await, before, "nothing was written");
}

// ─── Story 23-3 (#819): the starting data ─────────────────────────

async fn names(pool: &DbPool, table: &str) -> Vec<String> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT name FROM {table} WHERE deleted_at IS NULL")))
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Complete the wizard on an instance whose default language is `language`.
async fn complete_in(pool: &DbPool, language: &str) {
    sqlx::query("UPDATE settings SET setting_value = ? WHERE setting_key = 'default_language'")
        .bind(language)
        .execute(pool)
        .await
        .unwrap();
    let state = state_with_pool(pool.clone());
    mybibli::services::admin_system::reload_settings_cache(&state).await.unwrap();
    mybibli::services::setup::complete_setup(&state).await.unwrap();
    let done: String =
        sqlx::query_scalar("SELECT setting_value FROM settings WHERE setting_key = 'setup_completed_at'")
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(!done.is_empty(), "the wizard completes");
}

#[sqlx::test(migrations = "./migrations")]
async fn completing_in_german_names_the_starting_data_and_scans_still_work(pool: DbPool) {
    complete_in(&pool, "de").await;
    for (table, expected) in [
        ("genres", ["Roman", "Krimi", "Nicht zugeordnet"]),
        ("volume_states", ["Neu", "Gut", "Beschädigt"]),
        ("contributor_roles", ["Autor", "Übersetzer", "Kolorist"]),
        ("location_node_types", ["Raum", "Regalboden", "Kiste"]),
    ] {
        let found = names(&pool, table).await;
        for name in expected {
            assert!(found.iter().any(|n| n == name), "{table}: {name} not in {found:?}");
        }
    }
    let loanable: bool = sqlx::query_scalar("SELECT is_loanable FROM volume_states WHERE name = 'Beschädigt'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!loanable, "only the name changes");

    // A scan files into the default genre; the author role keeps its mark.
    let (title, _) = mybibli::services::title::TitleService::create_from_isbn(&pool, "9782070360246", None, "de")
        .await
        .unwrap();
    let genre: String = sqlx::query_scalar("SELECT name FROM genres WHERE id = ?")
        .bind(title.genre_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(genre, "Nicht zugeordnet");
    let primary: String =
        sqlx::query_scalar("SELECT name FROM contributor_roles WHERE is_primary AND deleted_at IS NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(primary, "Autor");

    // The author is shown first, also when credited after the translator.
    for (name, role) in [("Translator first", "Übersetzer"), ("Author last", "Autor")] {
        sqlx::query(
            "INSERT INTO title_contributors (title_id, contributor_id, role_id) \
             VALUES (?, ?, (SELECT id FROM contributor_roles WHERE name = ?))",
        )
        .bind(title.id)
        .bind(
            sqlx::query("INSERT INTO contributors (name) VALUES (?)")
                .bind(name)
                .execute(&pool)
                .await
                .unwrap()
                .last_insert_id(),
        )
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    }
    let shown = mybibli::models::volume_move::find_candidate(&pool, title.id).await.unwrap().unwrap();
    assert_eq!(shown.primary_contributor.as_deref(), Some("Author last"));
}

#[sqlx::test(migrations = "./migrations")]
async fn completing_in_french_names_the_location_types_only(pool: DbPool) {
    let before = names(&pool, "genres").await;
    complete_in(&pool, "fr").await;
    assert_eq!(names(&pool, "genres").await, before);
    let mut types = names(&pool, "location_node_types").await;
    types.sort();
    assert_eq!(types, ["Boîte", "Meuble", "Pièce", "Étagère"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn completing_in_italian_names_the_starting_data(pool: DbPool) {
    complete_in(&pool, "it").await;
    for (table, name) in [
        ("genres", "Non classificato"),
        ("volume_states", "Danneggiato"),
        ("contributor_roles", "Autore"),
        ("location_node_types", "Ripiano"),
    ] {
        assert!(names(&pool, table).await.iter().any(|n| n == name), "{table}: {name}");
    }
}

/// A row that cannot be renamed costs neither the others their name nor the
/// administrator the end of the wizard.
#[sqlx::test(migrations = "./migrations")]
async fn a_failing_rename_stops_neither_the_others_nor_the_wizard(pool: DbPool) {
    // Text protocol: a trigger cannot be created by a prepared statement.
    let mut conn = pool.acquire().await.unwrap();
    sqlx::Executor::execute(
        &mut *conn,
        "CREATE TRIGGER no_rename BEFORE UPDATE ON genres FOR EACH ROW \
         IF OLD.name = 'Policier' THEN SIGNAL SQLSTATE '45000'; END IF",
    )
    .await
    .unwrap();
    drop(conn);
    complete_in(&pool, "de").await;
    let genres = names(&pool, "genres").await;
    assert!(genres.iter().any(|n| n == "Policier") && genres.iter().any(|n| n == "Nicht zugeordnet"), "{genres:?}");
    assert!(names(&pool, "contributor_roles").await.iter().any(|n| n == "Autor"));
}

#[sqlx::test(migrations = "./migrations")]
async fn two_completions_at_once_both_succeed(pool: DbPool) {
    tokio::join!(complete_in(&pool, "de"), complete_in(&pool, "de"));
    let genres = names(&pool, "genres").await;
    assert_eq!(genres.len(), 11);
    assert!(genres.iter().any(|n| n == "Krimi") && !genres.iter().any(|n| n == "Policier"), "{genres:?}");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_renamed_deleted_or_taken_name_is_left_alone(pool: DbPool) {
    for sql in [
        "UPDATE genres SET name = 'Polar' WHERE name = 'Policier'",
        "UPDATE genres SET deleted_at = NOW() WHERE name = 'Revue'",
        // The new names of "Musique" (live) and "Rapport" (in the Trash).
        "INSERT INTO genres (name) VALUES ('Music')",
        "INSERT INTO genres (name, deleted_at) VALUES ('Report', NOW())",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    complete_in(&pool, "en").await;
    let found = names(&pool, "genres").await;
    for name in ["Polar", "Musique", "Music", "Rapport", "Novel", "Uncategorized"] {
        assert!(found.iter().any(|n| n == name), "{name} not in {found:?}");
    }
    for name in ["Crime", "Magazine", "Roman"] {
        assert!(!found.iter().any(|n| n == name), "{name} in {found:?}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_library_in_use_or_a_finished_wizard_keeps_its_names(pool: DbPool) {
    let before = names(&pool, "genres").await;
    // Finished: a second completion changes nothing, whatever the language.
    sqlx::query("UPDATE settings SET setting_value = '2026-04-29T12:00:00Z' WHERE setting_key = 'setup_completed_at'")
        .execute(&pool)
        .await
        .unwrap();
    complete_in(&pool, "de").await;
    assert_eq!(names(&pool, "genres").await, before);

    // Not finished, but a title is there, in the Trash.
    sqlx::query("UPDATE settings SET setting_value = '' WHERE setting_key = 'setup_completed_at'")
        .execute(&pool)
        .await
        .unwrap();
    let (title, _) = mybibli::services::title::TitleService::create_from_isbn(&pool, "9782070360246", None, "en")
        .await
        .unwrap();
    sqlx::query("UPDATE titles SET deleted_at = NOW() WHERE id = ?")
        .bind(title.id)
        .execute(&pool)
        .await
        .unwrap();
    complete_in(&pool, "de").await;
    assert_eq!(names(&pool, "genres").await, before);
}

/// Not finished, no title ever, but a location.
#[sqlx::test(migrations = "./migrations")]
async fn a_library_with_a_location_keeps_its_names(pool: DbPool) {
    let before = names(&pool, "genres").await;
    for sql in [
        "INSERT INTO storage_locations (name, node_type, label) VALUES ('Salon', 'Room', 'L9001')",
        "UPDATE settings SET setting_value = '' WHERE setting_key = 'setup_completed_at'",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    complete_in(&pool, "de").await;
    assert_eq!(names(&pool, "genres").await, before);
}
