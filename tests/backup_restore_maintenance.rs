//! Story 19-8 (#657, D8, AC6) — maintenance while a restore runs: what a
//! page, an HTMX request, the API, `/health` and `/static` get; a request
//! already running is waited for; the scheduled metadata retry skips.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use common::web::{Browser, body_string, seed_admin};
use mybibli::db::DbPool;
use mybibli::services::maintenance::Maintenance;
use tower::ServiceExt;

fn app(state: mybibli::AppState) -> axum::Router {
    mybibli::routes::build_router_with_mcp(state, mybibli::mcp::McpConfig::default())
}

async fn send(app: &axum::Router, req: Request<Body>) -> axum::response::Response {
    app.clone().oneshot(req).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn while_active_every_request_gets_the_maintenance_answer(pool: DbPool) {
    let state = common::mcp::state_with_pool(pool.clone());
    let app = app(state.clone());
    seed_admin(&pool, "maint_admin").await;
    let admin = Browser::login(&app, "maint_admin").await;
    let sessions_before = session_rows(&pool).await;
    let guard = state.backup.maintenance.begin(Duration::from_secs(1)).await.unwrap();

    // A page: 503, Retry-After, the standalone page in the cookie's locale.
    let res = send(
        &app,
        Request::get("/").header("cookie", "lang=en").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(res.headers().get("retry-after").unwrap(), "60");
    assert!(res.headers().get("content-security-policy").is_some(), "CSP still wraps it");
    let page = body_string(res).await;
    assert!(page.contains("<title>Maintenance — mybibli</title>"), "{page}");
    assert!(page.contains("mybibli is restoring a backup. This takes a minute or two"));
    assert!(!page.contains("<script"), "no script on the page");

    // Accept-Language when there is no cookie.
    let res = send(
        &app,
        Request::get("/catalog").header("accept-language", "fr-CH,fr;q=0.9").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(body_string(res).await.contains("mybibli restaure une sauvegarde."));

    // HTMX: the same text as an error FeedbackEntry, retargeted.
    let res = admin.send(&app, "POST", "/admin/backups", "", true).await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(res.headers().get("hx-retarget").unwrap(), "#feedback-list");
    assert_eq!(res.headers().get("retry-after").unwrap(), "60");
    let body = body_string(res).await;
    assert!(body.contains("feedback-entry"), "{body}");
    assert!(body.contains("restaure une sauvegarde") || body.contains("restoring a backup"), "{body}");

    // The API: JSON (agent-facing English).
    let res = send(&app, Request::get("/api/v1/titles").body(Body::empty()).unwrap()).await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    let json: serde_json::Value = serde_json::from_str(&body_string(res).await).unwrap();
    assert_eq!(json["error"], "maintenance");
    assert_eq!(json["message"], "mybibli is restoring a backup; try again in a minute.");

    // Covers are refused too (being replaced); /health and /static pass.
    let res = send(&app, Request::get("/covers/1.jpg").body(Body::empty()).unwrap()).await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    let res = send(&app, Request::get("/health").body(Body::empty()).unwrap()).await;
    assert_eq!(res.status(), StatusCode::OK);
    let res = send(&app, Request::get("/static/js/modal.js").body(Body::empty()).unwrap()).await;
    assert_eq!(res.status(), StatusCode::OK, "static files are served");

    // A Pattern A modal Confirm: no retarget, so modal.js puts the text in
    // the dialog's error region (review pass 1).
    let res = send(
        &app,
        Request::post("/admin/backups/restore/mybibli-0123456789abcdef-20261126T080000Z.tar.gz")
            .header("HX-Request", "true")
            .header("X-Modal-Confirm", "true")
            .header("cookie", "lang=de")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(res.headers().get("hx-retarget").is_none(), "no retarget inside a modal");
    assert!(res.headers().get("hx-reswap").is_none());
    let body = body_string(res).await;
    assert!(body.contains("mybibli stellt eine Sicherung wieder her."), "{body}");
    assert!(body.contains(r#"aria-label="Schließen""#), "the button too is in German: {body}");

    // No session row was created (nor touched) by any refused request.
    assert_eq!(session_rows(&pool).await, sessions_before, "the refused requests wrote no session row");
    drop(guard);
    let res = send(&app, Request::get("/health").body(Body::empty()).unwrap()).await;
    assert_eq!(res.status(), StatusCode::OK);
    let (status, _) = admin.get(&app, "/").await;
    assert_eq!(status, StatusCode::OK, "served again once the restore ended");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_stuck_restore_names_the_safety_backup_to_restore_by_hand(pool: DbPool) {
    let state = common::mcp::state_with_pool(pool.clone());
    let app = app(state.clone());
    let guard = state.backup.maintenance.begin(Duration::from_secs(1)).await.unwrap();
    state.backup.maintenance.mark_stuck("mybibli-0123456789abcdef-20261126T080000Z.tar.gz", None);
    drop(guard);
    let res = send(
        &app,
        Request::get("/").header("cookie", "lang=en").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    let page = body_string(res).await;
    assert!(page.contains("restore the backup mybibli-0123456789abcdef-20261126T080000Z.tar.gz by hand"), "{page}");
}

/// Story 22-3 (#740): the restore text after a panic in the cache reloads
/// says a restart is enough, never "restore the safety backup".
#[sqlx::test(migrations = "./migrations")]
async fn a_restart_needed_restore_says_restart_not_restore(pool: DbPool) {
    let state = common::mcp::state_with_pool(pool.clone());
    let app = app(state.clone());
    let guard = state.backup.maintenance.begin(Duration::from_secs(1)).await.unwrap();
    state.backup.maintenance.mark_restart_needed(None);
    drop(guard);
    assert!(state.backup.maintenance.is_active(), "maintenance stays on until a restart");
    let res = send(
        &app,
        Request::get("/").header("cookie", "lang=en").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    let page = body_string(res).await;
    assert!(page.contains("Do not restore the safety backup: restart mybibli"), "{page}");
}

/// Story 22-3 (#740, item 3): the restore POST holds an admission through
/// the layers inside the maintenance one; a restore's drain waits for it
/// until the handler releases it.
#[sqlx::test(migrations = "./migrations")]
async fn the_restore_post_is_admitted_until_its_handler_releases_it(pool: DbPool) {
    use mybibli::middleware::maintenance::RestoreAdmission;
    let mut state = common::mcp::state_with_pool(pool.clone());
    state.backup.maintenance = Arc::new(Maintenance::with_drain(Duration::from_secs(10)));
    let m = state.backup.maintenance.clone();
    let router = axum::Router::new()
        .route(
            "/admin/backups/restore/{name}",
            axum::routing::post(move |axum::Extension(admission): axum::Extension<RestoreAdmission>| {
                let m = m.clone();
                async move {
                    assert!(admission.is_held(), "admitted by the maintenance layer");
                    // A drain started now waits for this request...
                    let mm = m.clone();
                    let begin = tokio::spawn(async move { mm.begin(Duration::from_secs(5)).await });
                    tokio::time::timeout(Duration::from_secs(5), async {
                        while !m.is_active() {
                            tokio::task::yield_now().await;
                        }
                    })
                    .await
                    .unwrap();
                    // Long enough for an unblocked drain to finish.
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    assert!(!begin.is_finished(), "the drain waits for the admitted POST");
                    // ... and goes through once the handler released it.
                    admission.release();
                    let guard = tokio::time::timeout(Duration::from_secs(5), begin)
                        .await
                        .unwrap()
                        .unwrap()
                        .expect("drained after the release");
                    drop(guard);
                    "ok"
                }
            }),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            mybibli::middleware::maintenance::maintenance_middleware,
        ))
        .with_state(state.clone());
    let res = router
        .oneshot(
            Request::post("/admin/backups/restore/mybibli-0123456789abcdef-20261126T080000Z.tar.gz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!state.backup.maintenance.is_active());
}

/// Story 22-3 (review pass 3): on the real router the restore route gets
/// its admission — a backup name absent from the folder is the ordinary
/// refusal, not the internal error a missing admission answers.
#[sqlx::test(migrations = "./migrations")]
async fn the_real_restore_route_receives_its_admission(pool: DbPool) {
    seed_admin(&pool, "restore_admission_admin").await;
    let state = common::mcp::state_with_pool(pool.clone());
    let app = app(state.clone());
    let admin = Browser::login(&app, "restore_admission_admin").await;
    let res = admin
        .send(
            &app,
            "POST",
            "/admin/backups/restore/mybibli-0123456789abcdef-20261126T080000Z.tar.gz",
            "",
            true,
        )
        .await;
    assert_eq!(res.status(), StatusCode::CONFLICT, "the ordinary refusal");
    assert!(!state.backup.maintenance.is_active());
    assert!(state.backup.maintenance.enter().is_some(), "no admission left behind");
}

/// A handler that runs until told to stop, behind the maintenance layer.
#[sqlx::test(migrations = "./migrations")]
async fn a_request_started_before_is_waited_for(pool: DbPool) {
    let mut state = common::mcp::state_with_pool(pool.clone());
    state.backup.maintenance = Arc::new(Maintenance::with_drain(Duration::from_secs(10)));
    let release = Arc::new(tokio::sync::Notify::new());
    let started = Arc::new(tokio::sync::Notify::new());
    let (r, s) = (release.clone(), started.clone());
    let slow = axum::Router::new()
        .route(
            "/slow",
            get(move || {
                let (r, s) = (r.clone(), s.clone());
                async move {
                    s.notify_one();
                    r.notified().await;
                    "done"
                }
            }),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            mybibli::middleware::maintenance::maintenance_middleware,
        ))
        .with_state(state.clone());

    let request = tokio::spawn({
        let slow = slow.clone();
        async move { slow.oneshot(Request::get("/slow").body(Body::empty()).unwrap()).await.unwrap() }
    });
    started.notified().await;
    let m = state.backup.maintenance.clone();
    let begin = tokio::spawn(async move { m.begin_default().await });
    // The restore waits: maintenance is on, new requests are refused.
    tokio::time::timeout(Duration::from_secs(5), async {
        while !state.backup.maintenance.is_active() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let refused = slow.clone().oneshot(Request::get("/slow").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(!begin.is_finished(), "the running request is waited for");
    release.notify_one();
    let res = request.await.unwrap();
    assert_eq!(res.status(), StatusCode::OK, "the running request ended normally");
    let guard = tokio::time::timeout(Duration::from_secs(5), begin)
        .await
        .unwrap()
        .unwrap()
        .expect("drained");
    drop(guard);
    assert!(!state.backup.maintenance.is_active());
}

#[sqlx::test(migrations = "./migrations")]
async fn the_scheduled_metadata_retry_skips_while_active(pool: DbPool) {
    let state = common::mcp::state_with_pool(pool.clone());
    let title_id = sqlx::query(
        "INSERT INTO titles (title, media_type, genre_id) VALUES ('Maintenance retry', 'book', (SELECT MIN(id) FROM genres))",
    )
    .execute(&pool)
    .await
    .unwrap()
    .last_insert_id();
    sqlx::query("INSERT INTO metadata_fetch_retries (title_id, attempts, next_attempt_at) VALUES (?, 1, '2020-01-01 00:00:00')")
        .bind(title_id)
        .execute(&pool)
        .await
        .unwrap();
    let guard = state.backup.maintenance.begin(Duration::from_secs(1)).await.unwrap();
    let stats = mybibli::tasks::metadata_retry::tick(&state).await.unwrap();
    assert_eq!(stats, Default::default(), "nothing looked up, nothing written");
    let (attempts, version): (i32, i32) = sqlx::query_as(
        "SELECT attempts, version FROM metadata_fetch_retries WHERE title_id = ?",
    )
    .bind(title_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((attempts, version), (1, 1), "the queue row is untouched");
    drop(guard);
}

async fn session_rows(pool: &DbPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM sessions").fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn no_scheduled_backup_runs_while_a_restore_does(pool: DbPool) {
    let f = common::backup::Folders::new();
    let mut state = common::mcp::state_with_pool(pool.clone());
    state.backup = f.config();
    state.settings.write().unwrap().backup_interval_hours = 1;
    let guard = state.backup.maintenance.begin(Duration::from_secs(1)).await.unwrap();
    let run = mybibli::tasks::backup_scheduler::run_check(&state, chrono::Utc::now()).await;
    assert_eq!(run, mybibli::tasks::backup_scheduler::CheckRun::Busy);
    assert!(common::backup::names_in(&f.backups()).is_empty(), "nothing written");
    drop(guard);
    let run = mybibli::tasks::backup_scheduler::run_check(&state, chrono::Utc::now()).await;
    assert!(matches!(run, mybibli::tasks::backup_scheduler::CheckRun::Written(_)), "{run:?}");
}
