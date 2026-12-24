//! Story 22-7 (#789 part 2, D8) — create a series from the title page.
//!
//! The series combobox (story 22-6) offers "Create series “…”" when the
//! typed name lists no series; choosing it opens a UX-DR8 modal
//! (`GET /title/{id}/series/create?name=`) with the Series page form's
//! fields, whose Confirm posts to `POST /title/{id}/series/create`. The
//! series is created by `SeriesService::create_series`, as on the Series
//! page (`POST /series`, which keeps its redirect). A refusal re-renders
//! the modal with the message under its field and the typed values; a
//! success closes it (`modal-close`), hands the new series to the
//! combobox (`series-created`, after the swap) and appends
//! `series.created_on_title` to the page's feedback list.

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::response::{Html, IntoResponse, Response};
use axum::{Extension, Form};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::{HtmxResponse, HxRequest, OobUpdate};
use crate::middleware::locale::Locale;
use crate::models::series::SeriesType;
use crate::routes::series::{
    CreateSeriesForm, SeriesFieldsFragment, SeriesFormState, series_fields,
};
use crate::services::series::{SeriesFormError, SeriesService};

#[derive(Template)]
#[template(path = "fragments/title_series_create_modal.html")]
pub struct TitleSeriesCreateModalTemplate {
    pub title: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub csrf_token: String,
    pub action_url: String,
    pub inner_form_html: String,
}

#[derive(Deserialize)]
pub struct CreateModalQuery {
    #[serde(default)]
    pub name: String,
}

/// The modal for `form` (pre-filled or refused), in `loc`. The focus
/// opens on the name field, or on the refused one (D-22-7-2).
fn render_modal(
    session: &Session,
    loc: &str,
    title_id: u64,
    form: SeriesFormState,
) -> Result<String, AppError> {
    let fields = SeriesFieldsFragment {
        fields: series_fields(loc, form, "data-modal-default-focus", true),
    }
    .render()
    .map_err(|_| AppError::TemplateRenderFailed { template: "series fields" })?;
    // Review pass 1: Cancel, Escape and the backdrop stay inert while
    // Confirm runs, so a late answer never reopens a cancelled modal nor
    // closes another one (modal.js `data-modal-lock-while-busy`).
    let fields = format!(r#"<span data-modal-lock-while-busy hidden></span>{fields}"#);
    TitleSeriesCreateModalTemplate {
        title: rust_i18n::t!("series.create_modal_title", locale = loc).to_string(),
        confirm_label: rust_i18n::t!("series.create_modal_confirm", locale = loc).to_string(),
        cancel_label: rust_i18n::t!("series.cancel", locale = loc).to_string(),
        csrf_token: session.csrf_token.clone(),
        action_url: format!("/title/{title_id}/series/create"),
        inner_form_html: fields,
    }
    .render()
    .map_err(|_| AppError::TemplateRenderFailed { template: "title series create modal" })
}

/// The title page this route belongs to: a live title, or not found.
async fn require_live_title(state: &AppState, title_id: u64, loc: &str) -> Result<(), AppError> {
    match crate::models::title::TitleModel::find_by_id(&state.pool, title_id).await? {
        Some(_) => Ok(()),
        None => Err(AppError::NotFound(rust_i18n::t!("error.not_found", locale = loc).to_string())),
    }
}

/// `GET /title/{id}/series/create?name=` — the "New series" modal, the
/// name pre-filled with what was typed (trimmed). Librarian+. A direct
/// visit (no HTMX) goes to the title page: the modal is a fragment.
pub async fn create_series_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    HxRequest(is_htmx): HxRequest,
    Path(title_id): Path<u64>,
    Query(query): Query<CreateModalQuery>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Librarian, &format!("/title/{title_id}"), locale.0)?;
    if !is_htmx {
        return Ok(axum::response::Redirect::to(&format!("/title/{title_id}")).into_response());
    }
    require_live_title(&state, title_id, locale.0).await?;
    let form = SeriesFormState {
        name: query.name.trim().to_string(),
        ..SeriesFormState::default()
    };
    Ok(Html(render_modal(&session, locale.0, title_id, form)?).into_response())
}

/// `POST /title/{id}/series/create` — create the series (D8). Librarian+.
pub async fn create_series_from_title(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(title_id): Path<u64>,
    Form(form): Form<CreateSeriesForm>,
) -> Result<Response, AppError> {
    session.require_role(Role::Librarian, locale.0)?;
    let loc = locale.0;
    require_live_title(&state, title_id, loc).await?;
    let series_type = form.series_type.parse::<SeriesType>().unwrap_or(SeriesType::Open);
    let desc = form.description.as_deref().filter(|s| !s.trim().is_empty());

    match SeriesService::create_series(
        &state.pool,
        &form.name,
        desc,
        series_type,
        form.total_volume_count,
    )
    .await
    {
        Ok(series) => {
            tracing::info!(series_id = series.id, title_id, name = %series.name, "Series created from a title page");
            let message =
                rust_i18n::t!("series.created_on_title", locale = loc, name = series.name.as_str());
            let entry = crate::utils::feedback_html("success", &message, "");
            // `series-created` first: the combobox takes the new series
            // while the Confirm form is still in the page (htmx fires the
            // events on it), then `modal-close` closes the modal and
            // gives the focus back to the field, which hands it on to the
            // position field (D-22-7-2). `HX-Reswap: none` keeps the form
            // in place until then; the feedback entry is out of band.
            let events = [
                (
                    "series-created",
                    serde_json::json!({"id": series.id, "name": series.name}),
                ),
                ("modal-close", serde_json::Value::Null),
            ];
            let mut response = HtmxResponse {
                main: String::new(),
                oob: vec![OobUpdate {
                    target: "feedback-list".to_string(),
                    content: entry,
                    swap_mode: crate::middleware::htmx::OobSwapMode::Append,
                }],
            }
            .into_response_with_hx_trigger_after_swap_events(&events);
            response.headers_mut().insert(
                axum::http::HeaderName::from_static("hx-reswap"),
                axum::http::HeaderValue::from_static("none"),
            );
            Ok(response)
        }
        Err(err) => {
            let mut typed = SeriesFormState {
                name: form.name,
                description: form.description.unwrap_or_default(),
                series_type: Some(series_type),
                total: form.total_volume_count,
                ..SeriesFormState::default()
            };
            if !typed.place(&err, loc) {
                return Err(match err {
                    SeriesFormError::App(e) => e,
                    _ => AppError::Internal("series refusal without a field".to_string()),
                });
            }
            // 200: htmx 2 swaps no 4xx body, and the refused modal must
            // replace the open one.
            Ok(Html(render_modal(&session, loc, title_id, typed)?).into_response())
        }
    }
}
