//! Story 23-14 — changing a password ends the sessions opened with the old
//! one. The model's own cases are in `src/models/user.rs`; here, the admin
//! form and the interleaving with a sign-in.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use mybibli::db::DbPool;
use mybibli::routes::build_router;
use tower::ServiceExt;

use crate::common::state::state_with_pool;
use crate::common::web::{Browser, seed_admin, seed_librarian};

async fn user_id(pool: &DbPool, username: &str) -> u64 {
    sqlx::query_scalar("SELECT id FROM users WHERE username = ?")
        .bind(username)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn live_sessions(pool: &DbPool, username: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE u.username = ? AND s.deleted_at IS NULL",
    )
    .bind(username)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn the_admin_form_keeps_only_the_session_in_use(pool: DbPool) {
    seed_admin(&pool, "pwc_admin").await;
    seed_librarian(&pool, "pwc_lib").await;
    let router = build_router(state_with_pool(pool.clone()));
    let in_use = Browser::login(&router, "pwc_admin").await;
    let elsewhere = Browser::login(&router, "pwc_admin").await;
    let librarian = Browser::login(&router, "pwc_lib").await;

    // The administrator's own password: this browser stays, the other goes.
    let id = user_id(&pool, "pwc_admin").await;
    let (status, body) = in_use
        .post_form(
            &router,
            &format!("/admin/users/{id}"),
            &format!("_csrf_token={}&username=pwc_admin&role=admin&password=a-new-password&version=1", in_use.csrf),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(in_use.get(&router, "/admin").await.0, StatusCode::OK);
    assert_ne!(elsewhere.get(&router, "/admin").await.0, StatusCode::OK);
    assert_eq!(live_sessions(&pool, "pwc_lib").await, 1, "another user is left alone");

    // Someone else's password: all of their sessions go.
    let id = user_id(&pool, "pwc_lib").await;
    let (status, body) = in_use
        .post_form(
            &router,
            &format!("/admin/users/{id}"),
            &format!("_csrf_token={}&username=pwc_lib&role=librarian&password=a-new-password&version=1", in_use.csrf),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(live_sessions(&pool, "pwc_lib").await, 0);
    assert_ne!(librarian.get(&router, "/borrowers").await.0, StatusCode::OK);
    assert_eq!(in_use.get(&router, "/admin").await.0, StatusCode::OK);
}

/// A sign-in that checked the old password while the change was being
/// written waits for it, then is refused.
#[sqlx::test(migrations = "./migrations")]
async fn a_sign_in_with_the_old_password_does_not_outlive_the_change(pool: DbPool) {
    seed_librarian(&pool, "pwc_race").await;
    let router = build_router(state_with_pool(pool.clone()));

    let mut change = pool.begin().await.unwrap();
    sqlx::query("UPDATE users SET password_hash = 'another' WHERE username = 'pwc_race'")
        .execute(&mut *change)
        .await
        .unwrap();
    let sign_in = tokio::spawn(
        router.oneshot(
            Request::post("/login")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from("username=pwc_race&password=librarian"))
                .unwrap(),
        ),
    );
    let mut waits = false;
    for _ in 0..200 {
        waits = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM information_schema.PROCESSLIST \
             WHERE DB = DATABASE() AND INFO LIKE 'INSERT INTO sessions%'",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
            > 0;
        if waits {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(waits, "the sign-in waits for the change");
    change.commit().await.unwrap();

    let answer = sign_in.await.unwrap().unwrap();
    assert_ne!(answer.status(), StatusCode::SEE_OTHER, "the sign-in is refused");
    assert_eq!(live_sessions(&pool, "pwc_race").await, 0);
}
