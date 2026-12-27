//! Manual cover upload (issue #335) and its modal.
//!
//! Split out of `routes/titles.rs` by story 16-1 (#597, Foundation Rule #12).

use askama::Template;
use axum::extract::{Path, State};
use axum::response::{Html, IntoResponse};
use axum::Extension;


use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::Session;
use crate::middleware::locale::Locale;
use crate::models::title::TitleModel;


// Issue #335 — Manual cover upload
//
// The provider-chain cover-fetch fallback (Open Library Covers API) misses
// most French BDs / mangas / technical books — see #333 for the prod
// diagnostic. The manual-upload route is the safety net: a librarian can
// pick a JPG/PNG/WebP from disk and attach it to the title. The image goes
// through the EXACT same decode/resize/JPEG-encode pipeline as
// provider-downloaded covers (`services::cover::encode_cover`), so
// the on-disk artifact (`/covers/{title_id}.jpg`) is byte-compatible with
// the rest of the catalog and re-uploads atomically replace the prior file.
//
// The cover URL is marked manually-edited in `manually_edited_fields` so
// the bulk-refetch admin action (#214 / #311) does NOT clobber a librarian-
// curated cover with a provider-downloaded one on a subsequent run.
// ────────────────────────────────────────────────────────────────────────

#[derive(Template)]
#[template(path = "fragments/cover_upload_modal.html")]
struct CoverUploadModalTemplate {
    title_id: u64,
    title: String,
    csrf_token: String,
    label_heading: String,
    label_intro: String,
    label_file_picker: String,
    label_accepted_formats: String,
    label_max_size: String,
    label_submit: String,
    label_cancel: String,
}

/// GET `/title/:id/cover/upload-modal` — Librarian+. Returns the modal
/// HTML, intended to be HX-swapped into the global `#modal-slot` declared
/// in `layouts/base.html` by the trigger button on `/title/:id`.
pub async fn cover_upload_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
) -> Result<impl IntoResponse, AppError> {
    session.require_role(crate::middleware::auth::Role::Librarian, locale.0)?;
    let pool = &state.pool;
    let loc = locale.0;

    let title = TitleModel::find_by_id(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(rust_i18n::t!("error.not_found", locale = loc).to_string()))?;

    let template = CoverUploadModalTemplate {
        title_id: id,
        title: title.title.clone(),
        csrf_token: session.csrf_token.clone(),
        label_heading: rust_i18n::t!("cover_upload.heading", locale = loc).to_string(),
        label_intro: rust_i18n::t!("cover_upload.intro", locale = loc).to_string(),
        label_file_picker: rust_i18n::t!("cover_upload.file_picker", locale = loc).to_string(),
        label_accepted_formats: rust_i18n::t!("cover_upload.accepted_formats", locale = loc)
            .to_string(),
        label_max_size: rust_i18n::t!("cover_upload.max_size", locale = loc).to_string(),
        label_submit: rust_i18n::t!("cover_upload.submit", locale = loc).to_string(),
        label_cancel: rust_i18n::t!("cover_upload.cancel", locale = loc).to_string(),
    };
    Ok(Html(template.render().map_err(|e| AppError::Internal(e.to_string()))?))
}

/// Largest body of a cover upload: the image and the multipart framing.
/// Without it axum stops a multipart body at 2 MiB, whatever the page says.
pub const MAX_UPLOAD_BODY_BYTES: usize = crate::services::cover::MAX_COVER_SIZE + 64 * 1024;

fn too_large(loc: &str) -> String {
    rust_i18n::t!(
        "cover_upload.error.too_large",
        locale = loc,
        megapixels = crate::services::cover::MAX_DECODE_MEGAPIXELS,
        side = crate::services::cover::MAX_DECODE_DIMENSION
    )
    .to_string()
}

/// A multipart body that cannot be read (story 23-2): over the limit, or
/// broken on the way. The parser's own words go to the log.
fn unreadable_upload(e: &axum::extract::multipart::MultipartError, loc: &str) -> AppError {
    tracing::info!(error = %e.body_text(), "Cover upload could not be read");
    AppError::BadRequest(if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
        too_large(loc)
    } else {
        rust_i18n::t!("error.bad_request", locale = loc).to_string()
    })
}

/// POST `/title/:id/cover` — Librarian+. Accepts a multipart upload with
/// a single `file` part (JPG / PNG / WebP / GIF, ≤ 10 MiB). The image is
/// decoded, validated (magic bytes via the `image` crate — Content-Type
/// header is NOT trusted), resized to ≤ 400 px width Lanczos3, re-encoded
/// as JPEG 80, and saved at `/covers/{title_id}.jpg`. Atomically replaces
/// any prior cover (provider-downloaded or manual). The `cover_image_url`
/// is added to `manually_edited_fields` so a subsequent metadata re-fetch
/// or bulk-refetch will NOT clobber it.
pub async fn upload_cover(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    crate::middleware::htmx::HxRequest(is_htmx): crate::middleware::htmx::HxRequest,
    Path(id): Path<u64>,
    mut multipart: axum::extract::Multipart,
) -> Result<axum::response::Response, AppError> {
    session.require_role(crate::middleware::auth::Role::Librarian, locale.0)?;
    let pool = &state.pool;
    let loc = locale.0;

    let title = TitleModel::find_by_id(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(rust_i18n::t!("error.not_found", locale = loc).to_string()))?;

    // Pull the `file` field out of the multipart stream. Other fields (like
    // the CSRF token already validated by the middleware) are ignored.
    let mut file_bytes: Option<axum::body::Bytes> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| unreadable_upload(&e, loc))?
    {
        if field.name() == Some("file") {
            file_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| unreadable_upload(&e, loc))?,
            );
            break;
        }
    }
    let bytes = file_bytes.ok_or_else(|| {
        AppError::BadRequest(
            rust_i18n::t!("cover_upload.error.no_file", locale = loc).to_string(),
        )
    })?;

    // The pipeline of every cover: magic-byte detection, resize, JPEG.
    let encoded = crate::services::cover::encode_cover(&bytes).map_err(|e| match e {
        crate::services::cover::CoverError::InvalidImage(msg) => {
            tracing::info!(title_id = id, reason = %msg, "Cover upload refused");
            AppError::BadRequest(
                rust_i18n::t!("cover_upload.error.invalid_image", locale = loc).to_string(),
            )
        }
        crate::services::cover::CoverError::TooLarge(msg) => {
            tracing::info!(title_id = id, reason = %msg, "Cover upload refused");
            AppError::BadRequest(too_large(loc))
        }
        crate::services::cover::CoverError::Network(msg) => AppError::Internal(msg),
    })?;

    // Story 23-14: a reader who leaves the page right after confirming does
    // not lose the image.
    let (pool, covers_dir) = (pool.clone(), state.covers_dir.clone());
    let (user, name, size) = (session.user_id.unwrap_or(0), title.title, bytes.len());
    let stored = crate::services::maintenance::run_to_end(async move {
        let Some(cover_url) = store_uploaded_cover(&pool, &covers_dir, id, &encoded.jpeg).await? else {
            return Ok(false);
        };
        if let Err(e) = crate::models::admin_audit::AdminAuditModel::create(
            &pool,
            user,
            "title_cover_upload",
            Some("title"),
            Some(id),
            Some(serde_json::json!({ "title": name, "size_bytes": size, "cover_url": cover_url })),
        )
        .await
        {
            tracing::warn!(error = %e, title_id = id, "Failed to log title_cover_upload audit");
        }
        Ok(true)
    })
    .await?;
    if !stored {
        return Err(AppError::NotFound(rust_i18n::t!("error.not_found", locale = loc).to_string()));
    }

    // HTMX path (modal submit): 200 + HX-Redirect, so the browser loads the
    // title page with its new cover. Never a 303 there: the browser follows
    // it by itself, HTMX does not see the header and the old cover stays
    // (story 23-2). Direct form (no HTMX): a plain redirect.
    let title_page = format!("/title/{id}");
    if is_htmx {
        Ok(([(axum::http::HeaderName::from_static("hx-redirect"), title_page)], "").into_response())
    } else {
        Ok(axum::response::Redirect::to(&title_page).into_response())
    }
}

/// Writes an uploaded cover and records it; its address, or `None` when the
/// title is gone. Story 23-6: the marks are read again, and the file written,
/// under the title's lock: a change made meanwhile (a merge, an edit, a
/// download) keeps its marks, and never leaves its image under this address.
async fn store_uploaded_cover(
    pool: &crate::db::DbPool,
    covers_dir: &std::path::Path,
    id: u64,
    jpeg: &[u8],
) -> Result<Option<String>, AppError> {
    let mut tx = pool.begin().await?;
    let Some(title) = TitleModel::find_by_id_in(&mut tx, id, true).await? else {
        return Ok(None);
    };
    // The cover is marked as set by hand: no later fetch overwrites it.
    let edited_json = title.manually_edited_with(&["cover_image_url"]);
    let path = crate::services::cover_staging::write_cover(covers_dir, id, jpeg)
        .await
        .map_err(|e| AppError::Internal(format!("cover write: {e}")))?;
    // Story 12-2 (review): cache-busted like an accepted cover, so every
    // cover write changes the stored URL (a pending cover proposal
    // compares it) and browsers drop the previous image.
    let cover_url =
        crate::services::cover_acceptance::cache_busted(&path, chrono::Utc::now().timestamp());
    sqlx::query(
        "UPDATE titles SET cover_image_url = ?, manually_edited_fields = ?, \
         version = version + 1, updated_at = NOW() \
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&cover_url)
    .bind(&edited_json)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(cover_url))
}
