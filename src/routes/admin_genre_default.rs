//! Story 22-2 (#788, D3) — Admin → Reference data → Genres: "Make default".
//!
//! Records another live genre as the default genre (the K/V setting
//! `default_genre_id`, version-guarded). No title changes genre: titles
//! filed under the previous default keep it.

use axum::extract::{Extension, Form, Path, State};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::{HtmxResponse, OobUpdate};
use crate::middleware::locale::Locale;
use crate::models::genre::GenreModel;
use crate::routes::admin_reference_data::{
    build_genre_rows, current_default_genre, render_genres_list, require_valid_version,
    success_feedback,
};
use crate::services::admin_system::save_setting;
use crate::services::default_genre::KEY_DEFAULT_GENRE_ID;

#[derive(Deserialize)]
pub struct MakeDefaultForm {
    pub setting_version: i32,
}

pub async fn genres_make_default(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<MakeDefaultForm>,
) -> Result<HtmxResponse, AppError> {
    session.require_role_with_return(Role::Admin, "/admin?tab=reference_data", locale.0)?;
    let loc = locale.0;
    require_valid_version(form.setting_version, loc)?;
    let pool = &state.pool;
    let genre = GenreModel::find_by_id(pool, id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(
                rust_i18n::t!("error.reference_data.not_found", locale = loc).to_string(),
            )
        })?;
    // Make sure the setting row exists (recovered if it named no live
    // genre), so the version-guarded write below has a row to update.
    current_default_genre(pool).await?;
    // Share-lock the genre row (primary key, Rule #22) before writing the
    // setting: a delete of this genre (`GenreModel::delete_if_unused`
    // locks the same row FOR UPDATE, then reads the setting) waits for
    // this commit and then refuses; a delete that went first leaves no
    // live row here.
    let mut tx = pool.begin().await?;
    let live: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM genres WHERE id = ? AND deleted_at IS NULL LOCK IN SHARE MODE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if live.is_none() {
        tx.rollback().await?;
        return Err(AppError::NotFound(
            rust_i18n::t!("error.reference_data.not_found", locale = loc).to_string(),
        ));
    }
    save_setting(&mut *tx, KEY_DEFAULT_GENRE_ID, &id.to_string(), form.setting_version)
        .await
        .map_err(|e| match e {
            AppError::VersionMismatch { .. } => AppError::Conflict(
                rust_i18n::t!("error.reference_data.version_mismatch", locale = loc).to_string(),
            ),
            other => other,
        })?;
    tx.commit().await?;
    tracing::info!(genre_id = id, "Default genre changed");
    let entries = build_genre_rows(pool, loc).await?;
    let list_html = render_genres_list(entries, loc)?;
    let feedback = success_feedback(loc, "admin.reference_data.genre_made_default", &genre.name);
    Ok(HtmxResponse {
        main: list_html,
        oob: vec![OobUpdate {
            swap_mode: Default::default(),
            target: "feedback-list".to_string(),
            content: feedback,
        }],
    })
}
