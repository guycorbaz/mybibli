//! Story 23-4 (#591) — merge a duplicate contributor (administrators, D3).
//!
//! - `GET /contributor/{id}/merge` — the page of the merge: a search field
//!   for the duplicate, then (`?duplicate=<id>`) both records side by side
//!   with a choice for each field that differs (D2, D20).
//! - `GET /contributor/{id}/merge/search` — the search field's answers,
//!   without the kept contributor itself.
//! - `GET /contributor/{id}/merge/modal` — the confirmation (UX-DR8), which
//!   carries the choices and the versions shown.
//! - `POST /contributor/{id}/merge` — the merge; the answer replaces
//!   `#merge-panel` and closes the dialog, a refusal (409) lands in it.
//! - `POST /contributor/{id}/remembered-names/forget` — forget one name (D14).

use askama::Template;
use axum::extract::{Form, OriginalUri, Path, Query, State};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::{Extension, Json};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::{HtmxResponse, HxRequest};
use crate::middleware::locale::Locale;
use crate::models::contributor::ContributorModel;
use crate::models::contributor_merge::RememberedNameModel;
use crate::routes::merge_view::{FieldView, MergeSearch};
use crate::services::cover_consistency::Actor;
use crate::services::merge_proposals::{Answered, Pair};
use crate::services::contributor_merge::{self, Comparison, MergeOutcome, MergeRequest, Side};
use crate::utils::html_escape;

/// Contributors listed under the search field.
const SEARCH_LIMIT: u32 = 10;

fn t(key: &str, loc: &str) -> String {
    rust_i18n::t!(key, locale = loc).to_string()
}

pub struct CompareView {
    /// The kept contributor's page, whose merge routes the form calls.
    pub base_url: String,
    /// `None` on a proposal's page: rejecting it is the way out.
    pub cancel_label: Option<String>,
    /// The proposal this comparison answers (story 23-11).
    pub proposal: Option<Answered>,
    /// `false` for a librarian (D7): both records, no choice, no button.
    pub can_merge: bool,
    pub duplicate_id: u64,
    pub kept_version: i32,
    pub duplicate_version: i32,
    pub kept_heading: String,
    pub duplicate_heading: String,
    pub titles_label: String,
    pub kept_titles: i64,
    pub duplicate_titles: i64,
    pub fields: Vec<FieldView>,
    pub choose_values: String,
    pub empty_value: String,
    /// The remember box when the kept record's name is chosen, and when the
    /// duplicate's is; `None` when there is nothing to remember.
    pub remember_kept: Option<String>,
    pub remember_duplicate: Option<String>,
    pub remember_help: String,
    pub submit_label: String,
}

#[derive(Template)]
#[template(path = "pages/contributor_merge.html")]
pub struct ContributorMergeTemplate {
    pub base: crate::utils::BaseContextFields,
    pub contributor: ContributorModel,
    pub heading: String,
    /// The kept contributor's page.
    pub base_url: String,
    pub search: MergeSearch,
    pub cancel_label: String,
    pub compare: Option<CompareView>,
}

fn remember_label(name: &str, kept: &str, loc: &str) -> String {
    rust_i18n::t!("merge.remember_name", locale = loc, name = name, kept = kept).to_string()
}

fn compare_view(c: &Comparison, loc: &str) -> CompareView {
    let (kept, duplicate) = (&c.kept, &c.duplicate);
    CompareView {
        base_url: format!("/contributor/{}", kept.id),
        cancel_label: Some(t("common.cancel", loc)),
        proposal: None,
        can_merge: true,
        duplicate_id: duplicate.id,
        kept_version: kept.version,
        duplicate_version: duplicate.version,
        kept_heading: t("merge.kept", loc),
        duplicate_heading: t("merge.absorbed", loc),
        titles_label: t("contributor_detail.titles", loc),
        kept_titles: c.kept_titles,
        duplicate_titles: c.duplicate_titles,
        fields: vec![
            FieldView::text("name", t("contributor.form.name", loc), &kept.name, &duplicate.name),
            FieldView::text(
                "biography",
                t("contributor.form.biography", loc),
                kept.biography.as_deref().unwrap_or_default(),
                duplicate.biography.as_deref().unwrap_or_default(),
            ),
        ],
        choose_values: t("merge.choose_values", loc),
        empty_value: t("merge.empty_value", loc),
        remember_kept: c.remembered.0.as_deref().map(|n| remember_label(n, &kept.name, loc)),
        remember_duplicate: c.remembered.1.as_deref().map(|n| remember_label(n, &duplicate.name, loc)),
        remember_help: t("merge.remember_help", loc),
        submit_label: t("merge.confirm", loc),
    }
}

/// The comparison on the page of a merge proposal (story 23-11); `None` when
/// a record is gone.
pub(crate) async fn proposal_view(
    pool: &crate::db::DbPool,
    pair: Pair,
    answered: Answered,
    can_merge: bool,
    loc: &str,
) -> Result<Option<CompareView>, AppError> {
    let Some(c) = contributor_merge::compare(pool, pair.kept, pair.duplicate).await? else {
        return Ok(None);
    };
    let mut view = compare_view(&c, loc);
    view.cancel_label = None;
    view.proposal = Some(answered);
    view.can_merge = can_merge;
    if !can_merge {
        crate::routes::merge_view::without_choices(&mut view.fields);
    }
    Ok(Some(view))
}

async fn live_contributor(state: &AppState, id: u64, loc: &str) -> Result<ContributorModel, AppError> {
    ContributorModel::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(t("error.not_found", loc)))
}

#[derive(Debug, Deserialize)]
pub struct MergePageQuery {
    /// Text: the search field posts it empty when nothing was chosen.
    pub duplicate: Option<String>,
}

pub async fn merge_page(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    Path(id): Path<u64>,
    Query(query): Query<MergePageQuery>,
) -> Result<Html<String>, AppError> {
    let loc = locale.0;
    session.require_role_with_return(Role::Admin, &format!("/contributor/{id}/merge"), loc)?;
    let contributor = live_contributor(&state, id, loc).await?;
    let compare = match query.duplicate.as_deref().and_then(|d| d.trim().parse().ok()) {
        Some(duplicate) => contributor_merge::compare(&state.pool, id, duplicate).await?,
        None => None,
    };
    let template = ContributorMergeTemplate {
        base: crate::utils::base_context(&session, loc, "contributor", &uri, state.page_settings()),
        contributor,
        heading: t("merge.action", loc),
        base_url: format!("/contributor/{id}"),
        search: MergeSearch {
            label: t("merge.contributor_search", loc),
            choose: t("merge.contributor_choose", loc),
            refused: query.duplicate.is_some() && compare.is_none(),
            continue_label: t("pagination.next", loc),
        },
        cancel_label: t("common.cancel", loc),
        compare: compare.as_ref().map(|c| compare_view(c, loc)),
    };
    template
        .render()
        .map(Html)
        .map_err(|_| AppError::TemplateRenderFailed { template: "contributor_merge" })
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub q: String,
}

pub async fn merge_search(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    session.require_role_with_return(Role::Admin, &format!("/contributor/{id}/merge"), locale.0)?;
    let q = query.q.trim();
    if !(2..=255).contains(&q.chars().count()) {
        return Ok(Json(serde_json::json!([])));
    }
    // One more, since the kept contributor is left out.
    let found = ContributorModel::search_by_name(&state.pool, q, SEARCH_LIMIT + 1).await?;
    Ok(Json(
        found
            .iter()
            .filter(|c| c.id != id)
            .take(SEARCH_LIMIT as usize)
            .map(|c| serde_json::json!({"id": c.id, "name": c.name}))
            .collect(),
    ))
}

/// The choices of the page, then of the confirmation.
#[derive(Debug, Deserialize)]
pub struct MergeForm {
    pub duplicate: u64,
    pub kept_version: i32,
    pub duplicate_version: i32,
    /// Absent when both records have the same value.
    pub name: Option<Side>,
    pub biography: Option<Side>,
    /// A ticked box.
    pub remember: Option<String>,
    /// The merge proposal this accepts (story 23-11).
    pub proposal: Option<u64>,
    pub proposal_version: Option<i32>,
}

impl MergeForm {
    fn request(&self, kept_id: u64) -> MergeRequest {
        MergeRequest {
            kept_id,
            kept_version: self.kept_version,
            duplicate_id: self.duplicate,
            duplicate_version: self.duplicate_version,
            name: self.name.unwrap_or(Side::Kept),
            biography: self.biography.unwrap_or(Side::Kept),
            remember: self.remember.is_some(),
            // No proposal has version 0: a missing one reads as a change.
            proposal: self
                .proposal
                .map(|id| Answered { id, version: self.proposal_version.unwrap_or_default() }),
        }
    }

    /// The same choices as hidden fields of the confirmation.
    fn hidden_fields(&self) -> String {
        let side = |s: Side| match s {
            Side::Kept => "kept",
            Side::Duplicate => "duplicate",
        };
        let r = self.request(0);
        let mut fields = vec![
            ("duplicate", r.duplicate_id.to_string()),
            ("kept_version", r.kept_version.to_string()),
            ("duplicate_version", r.duplicate_version.to_string()),
            ("name", side(r.name).to_string()),
            ("biography", side(r.biography).to_string()),
        ];
        if let Some(p) = r.proposal {
            fields.extend([("proposal", p.id.to_string()), ("proposal_version", p.version.to_string())]);
        }
        let mut html = hidden_inputs(&fields);
        if r.remember {
            html.push_str(r#"<input type="hidden" name="remember" value="1">"#);
        }
        html
    }
}

/// The choices a confirmation posts again. `modal.js` keeps the dialog open
/// until the answer: a running merge cannot be cancelled.
pub(crate) fn hidden_inputs(fields: &[(&str, String)]) -> String {
    let mut html = String::from(r#"<span data-modal-lock-while-busy hidden></span>"#);
    for (name, value) in fields {
        html.push_str(&format!(r#"<input type="hidden" name="{name}" value="{}">"#, html_escape(value)));
    }
    html
}

#[derive(Template)]
#[template(path = "fragments/merge_modal.html")]
pub struct MergeModalTemplate {
    pub title: String,
    pub body_html: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub action_url: String,
    pub csrf_token: String,
    pub inner_form_html: String,
}

pub(crate) fn changed(loc: &str) -> AppError {
    AppError::Conflict(t("merge.changed", loc))
}

pub async fn merge_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<u64>,
    Query(form): Query<MergeForm>,
) -> Result<Response, AppError> {
    let loc = locale.0;
    session.require_role_with_return(Role::Admin, &format!("/contributor/{id}/merge"), loc)?;
    if !is_htmx {
        return Ok(axum::http::StatusCode::METHOD_NOT_ALLOWED.into_response());
    }
    let Some(c) = contributor_merge::compare(&state.pool, id, form.duplicate).await? else {
        return Err(changed(loc));
    };
    // "Merge <the name that goes> into <the name that stays>".
    let (gone_name, kept_name) = match form.name.unwrap_or(Side::Kept) {
        Side::Kept => (&c.duplicate.name, &c.kept.name),
        Side::Duplicate => (&c.kept.name, &c.duplicate.name),
    };
    let template = MergeModalTemplate {
        title: rust_i18n::t!("merge.modal_title", locale = loc, name = gone_name, kept = kept_name)
            .to_string(),
        body_html: format!("<p>{}</p>", html_escape(&t("merge.modal_body", loc))),
        confirm_label: t("merge.confirm", loc),
        cancel_label: t("common.cancel", loc),
        action_url: format!("/contributor/{id}/merge"),
        csrf_token: session.csrf_token.clone(),
        inner_form_html: form.hidden_fields(),
    };
    template
        .render()
        .map(|html| Html(html).into_response())
        .map_err(|_| AppError::TemplateRenderFailed { template: "merge_modal" })
}

/// The panel after a merge: the message and the way to the kept record.
pub(crate) fn done_panel(variant: &str, href: &str, kept_name: &str, message: &str) -> String {
    format!(
        r#"{}<p class="mt-4"><a id="merge-done-link" href="{}" class="text-indigo-600 dark:text-indigo-400 hover:underline">{}</a></p>"#,
        crate::utils::feedback_html(variant, message, ""),
        html_escape(href),
        html_escape(kept_name),
    )
}

pub async fn merge_submit(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<MergeForm>,
) -> Result<Response, AppError> {
    let loc = locale.0;
    session.require_role_with_return(Role::Admin, &format!("/contributor/{id}/merge"), loc)?;
    let user_id = session
        .user_id
        .ok_or_else(|| AppError::Internal("contributor merge without a user".to_string()))?;
    let username = crate::models::user::UserModel::actor_username(&state.pool, user_id).await?;
    let actor = Actor { user_id, username, role: session.role.to_string() };
    match contributor_merge::merge(&state.pool, form.request(id), &actor).await? {
        MergeOutcome::Merged(m) => {
            let message =
                rust_i18n::t!("merge.done", locale = loc, name = m.gone_name, kept = m.kept_name).to_string();
            Ok(HtmxResponse {
                main: done_panel("success", &format!("/contributor/{id}"), &m.kept_name, &message),
                oob: vec![],
            }
            .into_response_with_hx_trigger_after_swap("modal-close"))
        }
        MergeOutcome::Changed => Err(changed(loc)),
        MergeOutcome::NameTaken => Err(AppError::Conflict(t("contributor.error.name_taken", loc))),
    }
}

#[derive(Debug, Deserialize)]
pub struct ForgetForm {
    pub name: String,
}

/// A plain form: the page is shown again without the name. Forgetting a name
/// already forgotten is the same result.
pub async fn forget_name(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Path(id): Path<u64>,
    Form(form): Form<ForgetForm>,
) -> Result<Redirect, AppError> {
    session.require_role_with_return(Role::Admin, &format!("/contributor/{id}"), locale.0)?;
    let mut conn = state.pool.acquire().await?;
    let forgotten = RememberedNameModel::forget_in(&mut conn, id, &form.name).await?;
    tracing::info!(contributor_id = id, name = %form.name, forgotten, "Remembered name forgotten");
    Ok(Redirect::to(&format!("/contributor/{id}#remembered-names")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contributor(id: u64, name: &str, biography: Option<&str>) -> ContributorModel {
        ContributorModel { id, name: name.into(), biography: biography.map(Into::into), version: 3 }
    }

    fn comparison(same_name: bool) -> Comparison {
        Comparison {
            kept: contributor(1, "Pierre <Seron>", None),
            duplicate: contributor(2, "Seron,", Some("Belgian author")),
            kept_titles: 4,
            duplicate_titles: 1,
            remembered: if same_name { (None, None) } else { (Some("Seron".into()), Some("Pierre <Seron>".into())) },
        }
    }

    #[test]
    fn the_empty_biography_yields_to_the_duplicates_and_the_name_does_not() {
        let view = compare_view(&comparison(false), "en");
        assert!(view.fields.iter().all(|f| f.choice));
        assert!(!view.fields[0].duplicate_preselected);
        assert!(view.fields[1].duplicate_preselected);
        let (kept_chosen, duplicate_chosen) = (view.remember_kept.unwrap(), view.remember_duplicate.unwrap());
        assert!(kept_chosen.starts_with("Remember “Seron”") && kept_chosen.ends_with("credit “Pierre <Seron>”"));
        assert!(duplicate_chosen.starts_with("Remember “Pierre <Seron>”"));
        let one_name = compare_view(&comparison(true), "en");
        assert!(one_name.remember_kept.is_none() && one_name.remember_duplicate.is_none());
    }

    #[test]
    fn the_confirmation_carries_the_choices() {
        let form = MergeForm {
            duplicate: 2,
            kept_version: 3,
            duplicate_version: 5,
            name: None,
            biography: Some(Side::Duplicate),
            remember: Some("1".into()),
            proposal: Some(9),
            proposal_version: Some(4),
        };
        let html = form.hidden_fields();
        for expected in [
            r#"name="duplicate" value="2""#,
            r#"name="duplicate_version" value="5""#,
            r#"name="name" value="kept""#,
            r#"name="biography" value="duplicate""#,
            r#"name="proposal" value="9""#,
            r#"name="proposal_version" value="4""#,
            "data-modal-lock-while-busy",
            r#"name="remember" value="1""#,
        ] {
            assert!(html.contains(expected), "{expected} in {html}");
        }
    }

    #[test]
    fn the_result_escapes_the_names() {
        let html = done_panel("success", "/contributor/1", "Pierre <Seron>", "“a<b” was merged");
        assert!(html.contains("Pierre &lt;Seron&gt;") && html.contains("a&lt;b"));
        assert!(html.contains(r#"id="merge-done-link" href="/contributor/1""#));
    }
}
