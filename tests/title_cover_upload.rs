//! Story 23-2 — the answers of the cover upload on the title page: the size
//! refusal in the reader's language, and the way back to the page.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use mybibli::db::DbPool;
use tower::ServiceExt;

use crate::common::state::state_with_pool;
use crate::common::web::{Browser, body_string, seed_librarian};

async fn upload(router: &axum::Router, browser: &Browser, title: u64, image: &[u8], htmx: bool) -> axum::response::Response {
    let mut body = b"--XX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\n\r\n".to_vec();
    body.extend_from_slice(image);
    body.extend_from_slice(b"\r\n--XX--\r\n");
    let mut request = Request::post(format!("/title/{title}/cover"))
        .header("content-type", "multipart/form-data; boundary=XX")
        .header("cookie", format!("session={}; lang=de", browser.cookie))
        .header("X-CSRF-Token", &browser.csrf);
    if htmx {
        request = request.header("HX-Request", "true");
    }
    router.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn an_upload_is_refused_in_the_readers_language_or_leads_back_to_the_title(pool: DbPool) {
    seed_librarian(&pool, "cover_librarian").await;
    let title = sqlx::query(
        "INSERT INTO titles (title, media_type, genre_id) \
         VALUES ('Cover', 'book', (SELECT MIN(id) FROM genres WHERE deleted_at IS NULL))",
    )
    .execute(&pool)
    .await
    .unwrap()
    .last_insert_id();
    let covers = std::env::temp_dir().join(format!("mybibli_title_cover_upload_{}", std::process::id()));
    std::fs::create_dir_all(&covers).unwrap();
    let mut state = state_with_pool(pool);
    state.covers_dir = covers.clone();
    let router = mybibli::routes::build_router(state);
    let browser = Browser::login(&router, "cover_librarian").await;

    // Over the image's limit, then over the body's.
    for mib in [10, 12] {
        let big = vec![0u8; mib * 1024 * 1024 + 1];
        let res = upload(&router, &browser, title, &big, true).await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let html = body_string(res).await;
        assert!(html.contains("Dieses Bild ist zu groß"), "{mib} MiB: {html}");
    }
    let html = body_string(upload(&router, &browser, title, b"not an image", true).await).await;
    assert!(html.contains("kein gültiges Bild. Wählen Sie"), "{html}");

    // Over axum's default of 2 MiB: accepted.
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::new(20, 30))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png.resize(3 * 1024 * 1024, 0);
    let res = upload(&router, &browser, title, &png, true).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["hx-redirect"], format!("/title/{title}").as_str());
    let res = upload(&router, &browser, title, &png, false).await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert!(covers.join(format!("{title}.jpg")).is_file());
    std::fs::remove_dir_all(&covers).unwrap();
}

/// Story 23-14 — a reader who leaves the page right after confirming (the
/// request is dropped) does not lose the image.
#[sqlx::test(migrations = "./migrations")]
async fn an_upload_goes_to_its_end_when_the_reader_leaves(pool: DbPool) {
    seed_librarian(&pool, "leaving_librarian").await;
    let title = sqlx::query("INSERT INTO titles (title, media_type, genre_id) VALUES ('Left', 'book', (SELECT MIN(id) FROM genres))")
        .execute(&pool)
        .await
        .unwrap()
        .last_insert_id();
    let covers = tempfile::tempdir().unwrap();
    let mut state = state_with_pool(pool.clone());
    state.covers_dir = covers.path().to_path_buf();
    let router = mybibli::routes::build_router(state);
    let browser = Browser::login(&router, "leaving_librarian").await;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::new(20, 30))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();

    // The write waits for this lock while the reader leaves.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM titles WHERE id = ? FOR UPDATE").bind(title).fetch_one(&mut *held).await.unwrap();
    let left = tokio::time::timeout(std::time::Duration::from_secs(2), upload(&router, &browser, title, &png, true)).await;
    assert!(left.is_err(), "the upload waits for the title's lock");
    held.rollback().await.unwrap();

    let mut address: Option<String> = None;
    for _ in 0..100 {
        address = sqlx::query_scalar("SELECT cover_image_url FROM titles WHERE id = ?").bind(title).fetch_one(&pool).await.unwrap();
        if address.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(address.is_some_and(|a| a.starts_with(&format!("/covers/{title}.jpg?v="))));
    assert!(covers.path().join(format!("{title}.jpg")).is_file());
}
