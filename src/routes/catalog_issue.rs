//! Scanning a magazine's barcode (977…, #828).
//!
//! Every issue of a magazine carries the same ISSN, and the barcode does not
//! say reliably which issue it is. The first issue creates its title at once;
//! once the ISSN is in the catalogue, the scan asks: one of these issues, or
//! another one? Nothing is created or opened until the librarian answers.

use axum::Extension;
use axum::extract::State;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::{HtmxResponse, OobUpdate};
use crate::middleware::locale::Locale;
use crate::models::media_type::{CodeType, MediaType};
use crate::models::session::SessionModel;
use crate::models::title::{IssueRow, TitleModel};
use crate::routes::catalog::{
    activate_scanned_title, guide_strip_html, push_guide_oob, scan_error_feedback_html, skeleton_feedback_html,
};
use crate::routes::catalog_code::issn_from_barcode;
use crate::services::title::TitleService;
use crate::utils::{feedback_html, html_escape};

/// Issues offered by the question, most recently added first.
const LISTED_ISSUES: u32 = 20;

/// The `"issn"` arm of the scan: `code` is a magazine's barcode.
pub(super) async fn scan_magazine(
    state: &AppState,
    session: &Session,
    code: &str,
    loc: &str,
) -> Result<Response, AppError> {
    let Some(issn) = issn_from_barcode(code) else {
        return Err(bad_request(loc));
    };
    let (issues, total) = TitleModel::issues_by_issn(&state.pool, &issn, LISTED_ISSUES).await?;
    if issues.is_empty() {
        return create_issue(state, session, code, &issn, loc).await;
    }
    // Until the answer, no title is active: a V-code scanned now must not
    // attach its volume to the title scanned before this magazine.
    if let Some(token) = session.token.as_deref() {
        SessionModel::clear_current_title(&state.pool, token).await?;
    }
    let question = rust_i18n::t!("scan.issue_question", locale = loc).to_string();
    let mut oob = vec![OobUpdate {
        swap_mode: Default::default(),
        target: "context-banner".to_string(),
        content: String::new(),
    }];
    oob.push(OobUpdate {
        swap_mode: Default::default(),
        target: "guide-strip".to_string(),
        content: guide_strip_html(&question),
    });
    Ok(HtmxResponse {
        main: issue_question_html(code, &issues, total, loc),
        oob,
    }
    .into_response())
}

/// The answer to the question.
#[derive(Deserialize)]
pub struct ScanIssueForm {
    /// The barcode as scanned.
    pub code: String,
    /// The issue chosen; absent for "another issue".
    #[serde(default)]
    pub title_id: Option<u64>,
}

/// `POST /catalog/scan-issue` — open the chosen issue, or create another one.
pub async fn handle_scan_issue(
    session: Session,
    Extension(locale): Extension<Locale>,
    State(state): State<AppState>,
    axum::Form(form): axum::Form<ScanIssueForm>,
) -> Result<Response, AppError> {
    session.require_role(Role::Librarian, locale.0)?;
    let loc = locale.0;
    let code = form.code.trim();
    let Some(issn) = issn_from_barcode(code) else {
        return Err(bad_request(loc));
    };
    let Some(title_id) = form.title_id else {
        return create_issue(&state, &session, code, &issn, loc).await;
    };
    // Deleted, or given another ISSN, since the question was asked.
    let title = TitleModel::find_by_id(&state.pool, title_id)
        .await?
        // An `x` typed in lower case before 1.33.0 is stored as typed; the
        // database matches it, so must this.
        .filter(|t| t.issn.as_deref().is_some_and(|i| i.eq_ignore_ascii_case(&issn)));
    let Some(title) = title else {
        let message = rust_i18n::t!("scan.issue_gone", locale = loc).to_string();
        return Ok(Html(feedback_html("warning", &message, "")).into_response());
    };
    let mut oob =
        activate_scanned_title(&state.pool, session.token.as_deref(), &title, false, loc).await;
    push_guide_oob(&mut oob, &title_active(&title.title, loc));
    let message = rust_i18n::t!("feedback.title_exists", locale = loc).to_string();
    let suggestion = rust_i18n::t!("feedback.title_exists_suggestion", locale = loc).to_string();
    Ok(HtmxResponse {
        main: feedback_html("info", &message, &suggestion),
        oob,
    }
    .into_response())
}

/// Create the title of an issue, make it the active one and look its
/// metadata up in the background.
async fn create_issue(
    state: &AppState,
    session: &Session,
    code: &str,
    issn: &str,
    loc: &str,
) -> Result<Response, AppError> {
    let pool = &state.pool;
    let token = session.token.as_deref();
    let title = match TitleService::create_new_from_code(
        pool,
        issn,
        MediaType::Magazine,
        CodeType::Issn,
        token,
        loc,
    )
    .await
    {
        Ok(title) => title,
        Err(e) => {
            tracing::error!(error = %e, code = %code, "ISSN scan failed");
            let message = rust_i18n::t!("error.title.creation_failed", locale = loc).to_string();
            return Ok(Html(scan_error_feedback_html(&message, code, loc)).into_response());
        }
    };
    let mut oob = activate_scanned_title(pool, token, &title, true, loc).await;

    let timeout_secs = state
        .settings
        .read()
        .map(|s| s.metadata_fetch_timeout_secs)
        .unwrap_or(30);
    crate::tasks::metadata_fetch::spawn_fetch(
        &state.backup.maintenance,
        "catalog_issn_scan",
        title.id,
        crate::tasks::metadata_fetch::fetch_metadata_chain(
            pool.clone(),
            title.id,
            issn.to_string(),
            CodeType::Issn,
            MediaType::Magazine,
            state.registry.clone(),
            timeout_secs,
            state.metadata_chain_provider_timeouts(),
            state.cover_client.clone(),
            state.covers_dir.clone(),
            false,
        ),
    );

    push_guide_oob(&mut oob, &title_active(&title.title, loc));
    Ok(HtmxResponse {
        main: skeleton_feedback_html(title.id, CodeType::Issn, issn, loc),
        oob,
    }
    .into_response())
}

fn title_active(title: &str, loc: &str) -> String {
    rust_i18n::t!("guide.title_active", locale = loc, title = title).to_string()
}

fn bad_request(loc: &str) -> AppError {
    AppError::BadRequest(rust_i18n::t!("error.bad_request", locale = loc).to_string())
}

/// "Title — no. 12", or "Title — #345" (its number in mybibli) for an issue
/// without a number, so that two issues never read the same.
fn issue_label(issue: &IssueRow, loc: &str) -> String {
    let which = match issue.issue_number {
        Some(n) => rust_i18n::t!("scan.issue_number", locale = loc, number = n).to_string(),
        None => format!("#{}", issue.id),
    };
    format!("{} — {which}", issue.title)
}

/// One answer button. The answer takes the question's place, and a second
/// click meanwhile is dropped: "another issue" must create one title only.
fn answer_button(label: &str, values: &serde_json::Value, style: &str) -> String {
    format!(
        r#"<button type="button" class="px-3 py-2 rounded-md text-sm font-medium text-left {style} focus:outline-none focus:ring-2 focus:ring-indigo-500 min-h-[44px] cursor-pointer" hx-post="/catalog/scan-issue" hx-target="closest [data-issue-question]" hx-swap="outerHTML" hx-sync="closest [data-issue-question]:drop" hx-vals="{}">{}</button>"#,
        html_escape(&values.to_string()),
        html_escape(label)
    )
}

fn issue_question_html(code: &str, issues: &[IssueRow], total: i64, loc: &str) -> String {
    let question = html_escape(rust_i18n::t!("scan.issue_question", locale = loc).as_ref());
    let known: String = issues
        .iter()
        .map(|issue| {
            answer_button(
                &issue_label(issue, loc),
                &serde_json::json!({"code": code, "title_id": issue.id}),
                "bg-white dark:bg-gray-800 text-indigo-600 dark:text-indigo-300 border border-indigo-300 dark:border-indigo-600 hover:bg-indigo-100 dark:hover:bg-indigo-900",
            )
        })
        .collect();
    let other = answer_button(
        rust_i18n::t!("scan.issue_other", locale = loc).as_ref(),
        &serde_json::json!({"code": code}),
        "bg-indigo-600 text-white hover:bg-indigo-700",
    );
    let only_latest = if total > issues.len() as i64 {
        format!(
            r#"<p class="mt-1 text-sm text-gray-700 dark:text-gray-300">{}</p>"#,
            html_escape(
                rust_i18n::t!("scan.issue_only_latest", locale = loc, count = issues.len()).as_ref()
            )
        )
    } else {
        String::new()
    };
    format!(
        r#"<div data-issue-question class="p-3 rounded-lg border-l-4 border-blue-500 bg-blue-50 dark:bg-blue-950" role="status" aria-live="polite"><p class="text-sm font-medium text-gray-800 dark:text-gray-200">{question}</p>{only_latest}<div class="mt-2 flex flex-wrap gap-2" role="group" aria-label="{question}">{known}{other}</div></div>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue(id: u64, title: &str, issue_number: Option<i32>) -> IssueRow {
        IssueRow { id, title: title.to_string(), issue_number }
    }

    #[test]
    fn an_issue_is_named_by_its_number_or_its_id() {
        assert_eq!(issue_label(&issue(7, "Géo", Some(512)), "fr"), "Géo — n° 512");
        assert_eq!(issue_label(&issue(7, "Géo", None), "en"), "Géo — #7");
    }

    #[test]
    fn the_question_offers_each_issue_and_another_one() {
        let issues = [issue(9, "A <b>", Some(2)), issue(8, "A \"x\"", None)];
        let html = issue_question_html("9770378595002", &issues, 2, "en");
        assert_eq!(html.matches("<button").count(), 3, "{html}");
        assert!(html.contains("Another issue"), "{html}");
        assert!(!html.contains("<b>") && !html.contains("most recently"), "{html}");
        assert!(html.contains("&quot;title_id&quot;:9"), "{html}");
        // More issues than listed: it says so.
        let html = issue_question_html("9770378595002", &issues, 30, "en");
        assert!(html.contains("Only the 2 most recently"), "{html}");
    }
}
