//! Story 22-7 (#789 part 2, D8) — creating a series from the title page:
//! `GET /title/{id}/series/create` (the modal) and
//! `POST /title/{id}/series/create` (the creation, its refusals).
//!
//! Every assertion reads only the series a test names, under a prefix
//! unique to the test.

use crate::common::state::state_with_pool;
use crate::common::web::{Browser, body_string, get_anonymous, seed_librarian};

use axum::http::StatusCode;
use mybibli::routes::build_router;
use sqlx::MySqlPool;

async fn live_series_named(pool: &MySqlPool, name: &str) -> Vec<(u64, String, i32)> {
    sqlx::query_as::<_, (u64, String, Option<i32>)>(
        "SELECT id, series_type, total_volume_count FROM series \
         WHERE name = ? AND deleted_at IS NULL",
    )
    .bind(name)
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|(id, t, total)| (id, t, total.unwrap_or(0)))
    .collect()
}

async fn librarian(pool: &MySqlPool, user: &str) -> (axum::Router, Browser) {
    seed_librarian(pool, user).await;
    let router = build_router(state_with_pool(pool.clone()));
    let browser = Browser::login(&router, user).await;
    (router, browser)
}

async fn insert_title(pool: &MySqlPool, title: &str, deleted: bool) -> u64 {
    sqlx::query(
        "INSERT INTO titles (title, language, media_type, genre_id, deleted_at) \
         VALUES (?, 'fr', 'book', (SELECT MIN(id) FROM genres), IF(?, NOW(), NULL))",
    )
    .bind(title)
    .bind(deleted)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

/// An HTMX GET (the modal is fetched by `htmx.ajax`).
async fn htmx_get(router: &axum::Router, browser: &Browser, path: &str) -> (StatusCode, String) {
    let res = browser.send(router, "GET", path, "", true).await;
    let status = res.status();
    (status, body_string(res).await)
}

fn form_body(browser: &Browser, fields: &str) -> String {
    format!("_csrf_token={}&{fields}", browser.csrf)
}

#[sqlx::test(migrations = "./migrations")]
async fn the_modal_prefills_the_typed_name_escaped(pool: MySqlPool) {
    let (router, browser) = librarian(&pool, "tsc_modal").await;
    let t = insert_title(&pool, "TSC modal", false).await;
    let (status, html) = htmx_get(
        &router,
        &browser,
        &format!("/title/{t}/series/create?name=%20TSC%20%3Cb%3EQuote%22%20"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("data-modal-lock-while-busy"), "{html}");
    assert!(html.contains(r#"<dialog open aria-modal="true""#), "{html}");
    assert!(html.contains(&format!(r#"hx-post="/title/{t}/series/create""#)), "{html}");
    assert!(html.contains(r##"hx-target="#modal-slot""##), "{html}");
    assert!(html.contains(r#"value="TSC &#60;b&#62;Quote&#34;""#)
        || html.contains(r#"value="TSC &lt;b&gt;Quote&quot;""#), "{html}");
    assert!(!html.contains("<b>Quote"), "escaped: {html}");
    // The name field opens with the focus, before Cancel (D-22-7-2).
    let name_field = html.find(r#"id="series-name""#).unwrap();
    let focus = html.find("data-modal-default-focus").unwrap();
    assert!(focus > name_field && focus < html.find("data-modal-cancel").unwrap(), "{html}");
    for field in [r#"id="series-description""#, r#"id="series-type""#, r#"id="series-total""#] {
        assert!(html.contains(field), "{field}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn the_modal_and_the_creation_refuse_an_anonymous_visitor(pool: MySqlPool) {
    let router = build_router(state_with_pool(pool.clone()));
    let res = get_anonymous(&router, "/title/1/series/create?name=TSC%20Anon").await;
    assert_ne!(res.status(), StatusCode::OK);
    assert!(!body_string(res).await.contains("series-name"));

    let anon = Browser::anonymous(&router).await;
    let res = anon
        .send(
            &router,
            "POST",
            "/title/1/series/create",
            &form_body(&anon, "name=TSC+Anon&series_type=open"),
            true,
        )
        .await;
    assert_ne!(res.status(), StatusCode::OK);
    assert!(live_series_named(&pool, "TSC Anon").await.is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn a_created_series_closes_the_modal_and_reaches_the_combobox(pool: MySqlPool) {
    let (router, browser) = librarian(&pool, "tsc_ok").await;
    let t = insert_title(&pool, "TSC ok", false).await;
    let res = browser
        .send(
            &router,
            "POST",
            &format!("/title/{t}/series/create"),
            &form_body(&browser, "name=TSC+Ast%C3%A9rix&series_type=closed&total_volume_count=12&description=x"),
            true,
        )
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let trigger = res
        .headers()
        .get("hx-trigger-after-swap")
        .expect("HX-Trigger-After-Swap")
        .to_str()
        .unwrap()
        .to_string();
    assert_eq!(res.headers().get("hx-reswap").unwrap(), "none");
    let body = body_string(res).await;

    let created = live_series_named(&pool, "TSC Astérix").await;
    assert_eq!(created.len(), 1, "{created:?}");
    let (id, series_type, total) = created[0].clone();
    assert_eq!((series_type.as_str(), total), ("closed", 12));
    assert_eq!(
        trigger,
        format!(r#"{{"series-created":{{"id":{id},"name":"TSC Ast\u00e9rix"}},"modal-close":null}}"#)
    );
    assert!(body.contains(r#"id="feedback-list""#), "{body}");
    assert!(
        body.contains("“TSC Astérix”") || body.contains("« TSC Astérix »"),
        "the created_on_title entry: {body}"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn each_refusal_reopens_the_modal_with_the_typed_values(pool: MySqlPool) {
    let (router, browser) = librarian(&pool, "tsc_refused").await;
    let t = insert_title(&pool, "TSC refused", false).await;
    sqlx::query("INSERT INTO series (name, version) VALUES ('TSC Taken', 1)")
        .execute(&pool)
        .await
        .unwrap();

    // (fields, refused field id, a typed value kept)
    let cases = [
        ("name=++&series_type=open&description=kept+desc", "series-name-error", "kept desc"),
        ("name=tsc+taken&series_type=open", "series-name-error", r#"value="tsc taken""#),
        ("name=TSC+Closed&series_type=closed", "series-total-error", r#"value="TSC Closed""#),
        ("name=TSC+Zero&series_type=closed&total_volume_count=0", "series-total-error", r#"value="TSC Zero""#),
    ];
    for (fields, error_id, kept) in cases {
        let res = browser
            .send(&router, "POST", &format!("/title/{t}/series/create"), &form_body(&browser, fields), true)
            .await;
        assert_eq!(res.status(), StatusCode::OK, "{fields}");
        assert!(res.headers().get("hx-trigger-after-swap").is_none(), "{fields}");
        let html = body_string(res).await;
        assert!(html.contains(r#"<dialog open aria-modal="true""#), "{fields}: {html}");
        assert!(html.contains(&format!(r#"id="{error_id}""#)), "{fields}: {html}");
        assert!(html.contains(kept), "{fields}: {html}");
        // The refused field carries the focus, not the name by default.
        let field = if error_id == "series-name-error" { "series-name" } else { "series-total" };
        let at = html.find(&format!(r#"id="{field}""#)).unwrap();
        let focus = html.find("data-modal-default-focus").unwrap();
        assert!(focus > at && focus < at + 600, "{fields}: focus on {field}");
        if field == "series-total" {
            assert!(html.find(r#"id="series-name""#).unwrap() < at);
        }
    }
    for name in ["TSC Closed", "TSC Zero"] {
        assert!(live_series_named(&pool, name).await.is_empty(), "{name}");
    }
    assert_eq!(live_series_named(&pool, "TSC Taken").await.len(), 1);
}

/// D8 — the title page offers the series field even when the library has
/// no live series (the create option is then the way to the first one).
#[sqlx::test(migrations = "./migrations")]
async fn the_series_field_shows_without_any_series(pool: MySqlPool) {
    sqlx::query("UPDATE series SET deleted_at = NOW() WHERE deleted_at IS NULL")
        .execute(&pool)
        .await
        .unwrap();
    let title_id = sqlx::query(
        "INSERT INTO titles (title, language, media_type, genre_id) \
         VALUES ('TSC empty library', 'fr', 'book', (SELECT MIN(id) FROM genres))",
    )
    .execute(&pool)
    .await
    .unwrap()
    .last_insert_id();
    let (router, browser) = librarian(&pool, "tsc_empty").await;
    let (status, html) = browser.get(&router, &format!("/title/{title_id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains(r#"id="assign-series""#), "{html}");
    assert!(
        html.contains(&format!(r#"data-autocomplete-create-url="/title/{title_id}/series/create""#)),
        "{html}"
    );
}

/// Review pass 1: the routes belong to a live title; the modal is a
/// fragment, so a direct visit goes to the title page.
#[sqlx::test(migrations = "./migrations")]
async fn a_missing_or_trashed_title_and_a_direct_visit_are_answered(pool: MySqlPool) {
    let (router, browser) = librarian(&pool, "tsc_title").await;
    let live = insert_title(&pool, "TSC live", false).await;
    let trashed = insert_title(&pool, "TSC trashed", true).await;
    for t in [trashed, 999_999] {
        let (status, _) = htmx_get(&router, &browser, &format!("/title/{t}/series/create?name=x")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "GET {t}");
        let res = browser
            .send(
                &router,
                "POST",
                &format!("/title/{t}/series/create"),
                &form_body(&browser, "name=TSC+Orphan&series_type=open"),
                true,
            )
            .await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "POST {t}");
    }
    assert!(live_series_named(&pool, "TSC Orphan").await.is_empty());

    let res = browser
        .send(&router, "GET", &format!("/title/{live}/series/create?name=x"), "", false)
        .await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(res.headers().get("location").unwrap(), &format!("/title/{live}"));
}
