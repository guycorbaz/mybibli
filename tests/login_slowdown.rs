//! #830 — repeated login failures are held back; the right password never is.
//! The counts are process-wide: every case uses its own account name.

use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use mybibli::db::DbPool;
use mybibli::routes::build_router;
use tower::ServiceExt;

use crate::common::state::state_with_pool;
use crate::common::web::seed_admin;

async fn log_in(router: &Router, name: &str, password: &str) -> (StatusCode, String, Duration) {
    let start = Instant::now();
    let res = router
        .clone()
        .oneshot(
            Request::post("/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, "lang=en")
                .body(Body::from(format!("username={name}&password={password}")))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let body = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8_lossy(&body).into_owned(), start.elapsed())
}

const SLOWED: &str = "After several failed attempts";

#[sqlx::test(migrations = "./migrations")]
async fn failures_are_held_back_and_the_right_password_is_not(pool: DbPool) {
    seed_admin(&pool, "slow_anna").await;
    let router = build_router(state_with_pool(pool.clone()));
    for _ in 0..3 {
        let (status, body, _) = log_in(&router, "slow_anna", "wrong").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("Invalid username or password.") && !body.contains(SLOWED), "{body}");
    }
    let (_, body, took) = log_in(&router, "slow_anna", "wrong").await;
    assert!(body.contains(SLOWED), "{body}");
    assert!(took >= Duration::from_secs(1), "{took:?}");
    let (_, _, took) = log_in(&router, "slow_anna", "wrong").await;
    assert!(took >= Duration::from_secs(2), "{took:?}");

    // The next failure would wait 4 s: a right password, sent while a
    // failure is being held back, does not.
    let held = tokio::spawn({
        let router = router.clone();
        async move { log_in(&router, "slow_anna", "wrong").await }
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (status, _, took) = log_in(&router, "slow_anna", "librarian").await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(took < Duration::from_secs(3), "{took:?}");
    assert!(!held.is_finished(), "the failure is still held back");
    held.abort();

    // The success forgot the account's failures.
    let (_, body, _) = log_in(&router, "slow_anna", "wrong").await;
    assert!(!body.contains(SLOWED), "{body}");
}

/// An unknown name is counted like a known one: the wait tells nothing.
#[sqlx::test(migrations = "./migrations")]
async fn an_unknown_name_is_held_back_too(pool: DbPool) {
    let router = build_router(state_with_pool(pool));
    for _ in 0..3 {
        log_in(&router, "slow_nobody", "wrong").await;
    }
    let (_, body, took) = log_in(&router, "slow_nobody", "wrong").await;
    assert!(body.contains(SLOWED), "{body}");
    assert!(took >= Duration::from_secs(1), "{took:?}");
}
