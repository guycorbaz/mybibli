//! Story 19-9 (#658, D1–D12, T5–T6) — Admin → Backups → Cover check.
//!
//! - `POST /admin/covers/check`: the check (read only, D2) rendered into
//!   `#admin-covers-result`. When something can be repaired and the folder
//!   does not look unmounted (D12), the answer carries a small form holding
//!   the listed items (T5) and its "Repair…" button.
//! - `POST /admin/covers/repair/confirm`: the UX-DR8 modal in `#modal-slot`
//!   (D8). Its form carries the listed items that a fresh check still
//!   holds; when none is left, or the repair is now refused (D12, the
//!   wrong-database guard), the refreshed check replaces the result instead
//!   (`HX-Retarget`), and `modal.js` moves the focus from the removed
//!   "Repair…" button to its `data-modal-focus-fallback`, "Check covers"
//!   (Rule #21, review pass 2). A POST,
//!   not the GET of T6: the listed items can be many more than a URL holds.
//! - `POST /admin/covers/repair`: the repair
//!   (`services::cover_consistency::repair`). A refusal (D11 busy, D12 on
//!   the fresh plan, the wrong-database guard on the fresh plan — an
//!   orphan id never handed out —, unreadable folder) answers 409, which
//!   lands in the modal's error
//!   region; the success replaces `#admin-covers-result` with the line and
//!   the refreshed check, and `modal.js` closes the dialog.
//!
//! Admin only (`require_role_with_return`); every POST is CSRF-checked by
//! the 8-2 middleware. Every posted value is re-validated (positive
//! shapes) and never trusted beyond the repair's own checks.

use askama::Template;
use axum::extract::{Form, State};
use axum::http::{HeaderValue, header};
use axum::response::{Html, IntoResponse, Response};
use axum::Extension;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;

use crate::AppState;
use crate::error::AppError;
use crate::middleware::auth::{Role, Session};
use crate::middleware::locale::Locale;
use crate::services::admin_health::format_bytes;
use crate::services::cover_consistency::{
    self as cc, Actor, CoverCheckError, CoverFile, CoverPlan, MissingAction, MissingItem, OrphanItem,
    RepairDone, RepairError, RepairItems, LIST_LIMIT,
};
use crate::utils::{feedback_html, html_escape};

const RETURN_TO: &str = "/admin?tab=backups";
/// Id of the result region.
pub const RESULT_ID: &str = "admin-covers-result";
/// Id of the short status line announced to screen readers (review pass 1,
/// L6: `aria-live` on this line only, refreshed out of band).
pub const STATUS_ID: &str = "admin-covers-status";

fn t(key: &str, loc: &str) -> String {
    rust_i18n::t!(key, locale = loc).to_string()
}

/// One title of the "missing" list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingRow {
    pub href: String,
    pub title: String,
    pub note: String,
}

/// The "Repair…" form (T5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairOpen {
    pub label: String,
    pub orphans: Vec<String>,
    pub missing: Vec<String>,
}

#[derive(Template)]
#[template(path = "fragments/admin_covers_check.html")]
pub struct CheckView {
    pub match_line: String,
    pub orphans_heading: String,
    pub orphan_rows: Vec<String>,
    pub orphans_more: String,
    pub missing_heading: String,
    pub missing_rows: Vec<MissingRow>,
    pub missing_more: String,
    pub left_alone: String,
    pub unmounted: String,
    /// Review pass 1 (approved): the mirror of D12.
    pub another_database: String,
    pub repair: Option<RepairOpen>,
    pub csrf_token: String,
}

fn note(action: MissingAction, loc: &str) -> String {
    match action {
        MissingAction::ClearAndQueue => String::new(),
        MissingAction::ClearInTrash => t("admin.covers.note_trash", loc),
        MissingAction::ClearHandSet => t("admin.covers.note_hand", loc),
        MissingAction::ClearNoCode => t("admin.covers.note_no_code", loc),
        MissingAction::LeavePending => t("admin.covers.note_pending", loc),
    }
}

fn modified_at(f: &CoverFile) -> Option<DateTime<Utc>> {
    let secs = i64::try_from(f.modified_ns.div_euclid(1_000_000_000)).ok()?;
    let nanos = u32::try_from(f.modified_ns.rem_euclid(1_000_000_000)).ok()?;
    DateTime::from_timestamp(secs, nanos)
}

fn orphan_row(f: &CoverFile, tz: Tz, loc: &str) -> String {
    let when = modified_at(f)
        .map(|at| crate::utils::local_time::format_utc_date_time(at, tz))
        .unwrap_or_else(|| "—".to_string());
    format!("{} · {} · {}", f.name(), format_bytes(f.size, loc), when)
}

fn more(total: usize, loc: &str) -> String {
    if total > LIST_LIMIT {
        rust_i18n::t!("admin.covers.more", locale = loc, count = total - LIST_LIMIT).to_string()
    } else {
        String::new()
    }
}

/// D2 / D12 — the check's view (pure).
pub fn build_view(plan: &CoverPlan, path: &str, tz: Tz, csrf_token: &str, loc: &str) -> CheckView {
    let match_line = if plan.is_match() {
        rust_i18n::t!("admin.covers.match", locale = loc, files = plan.files_checked).to_string()
    } else {
        String::new()
    };
    let left_alone = if plan.others > 0 || plan.remote > 0 {
        rust_i18n::t!("admin.covers.left_alone", locale = loc, others = plan.others, remote = plan.remote)
            .to_string()
    } else {
        String::new()
    };
    let unmounted = if plan.looks_unmounted() {
        rust_i18n::t!(
            "admin.covers.unmounted",
            locale = loc,
            missing = plan.local_missing,
            total = plan.local_total,
            path = path
        )
        .to_string()
    } else {
        String::new()
    };
    let another_database = if plan.looks_like_another_database() {
        another_database_line(plan, loc)
    } else {
        String::new()
    };
    let repair = (plan.has_repair() && !plan.repair_refused()).then(|| {
        let items = RepairItems::of_plan(plan);
        RepairOpen {
            label: t("admin.covers.repair_open", loc),
            orphans: items.orphans.iter().map(OrphanItem::encode).collect(),
            missing: items.missing.iter().map(MissingItem::encode).collect(),
        }
    });
    CheckView {
        match_line,
        orphans_heading: rust_i18n::t!("admin.covers.orphans_heading", locale = loc, count = plan.orphans.len())
            .to_string(),
        orphan_rows: plan.orphans.iter().take(LIST_LIMIT).map(|f| orphan_row(f, tz, loc)).collect(),
        orphans_more: more(plan.orphans.len(), loc),
        missing_heading: rust_i18n::t!("admin.covers.missing_heading", locale = loc, count = plan.missing.len())
            .to_string(),
        missing_rows: plan
            .missing
            .iter()
            .take(LIST_LIMIT)
            .map(|m| MissingRow {
                href: format!("/title/{}", m.id),
                title: m.title.clone(),
                note: note(m.action, loc),
            })
            .collect(),
        missing_more: more(plan.missing.len(), loc),
        left_alone,
        unmounted,
        another_database,
        repair,
        csrf_token: csrf_token.to_string(),
    }
}

/// The mirror of D12's line (review pass 1, approved copy). Story 21-2
/// (D4, #752): when the next title id could not be read, the guard is on
/// for that reason, and the line says so.
pub fn another_database_line(plan: &CoverPlan, loc: &str) -> String {
    let key = if plan.next_title_id.is_none() {
        "admin.covers.next_id_unreadable"
    } else {
        "admin.covers.another_database"
    };
    rust_i18n::t!(key, locale = loc, count = plan.never_given_count()).to_string()
}

fn unreadable(path: &str, loc: &str) -> String {
    rust_i18n::t!("admin.covers.unreadable", locale = loc, path = path).to_string()
}

fn covers_path(state: &AppState) -> String {
    state.backup.covers_dir.display().to_string()
}

/// Review pass 1 (L6) — the status line of a check (pure): the match
/// line, or the headings of the lists shown and the D12 sentence.
pub fn summary(plan: &CoverPlan, path: &str, tz: Tz, loc: &str) -> String {
    let view = build_view(plan, path, tz, "", loc);
    if !view.match_line.is_empty() {
        return view.match_line;
    }
    let mut parts = Vec::new();
    if !plan.orphans.is_empty() {
        parts.push(view.orphans_heading);
    }
    if !plan.missing.is_empty() {
        parts.push(view.missing_heading);
    }
    if !view.unmounted.is_empty() {
        parts.push(view.unmounted);
    }
    if !view.another_database.is_empty() {
        parts.push(view.another_database);
    }
    parts.join(" ")
}

/// The out-of-band update of the status line (its content only, so the
/// line keeps its `aria-live`).
pub fn status_oob(text: &str) -> String {
    format!(r#"<p id="{STATUS_ID}" hx-swap-oob="innerHTML">{}</p>"#, html_escape(text))
}

/// The check rendered (or the D2 "cannot read" entry), with its status
/// line out of band.
async fn render_check(state: &AppState, session: &Session, loc: &str) -> Result<String, AppError> {
    let path = covers_path(state);
    match cc::check(&state.pool, &state.backup.covers_dir).await {
        Ok(plan) => {
            let mut html = render_plan(&plan, &path, state.time_zone(), &session.csrf_token, loc)?;
            html.push_str(&status_oob(&summary(&plan, &path, state.time_zone(), loc)));
            Ok(html)
        }
        Err(CoverCheckError::Unreadable) => Ok(unreadable_html(&path, loc)),
        Err(CoverCheckError::Failed(e)) => Err(e),
    }
}

fn unreadable_html(path: &str, loc: &str) -> String {
    let text = unreadable(path, loc);
    let mut html = feedback_html("error", &text, "");
    html.push_str(&status_oob(&text));
    html
}

fn render_plan(plan: &CoverPlan, path: &str, tz: Tz, csrf: &str, loc: &str) -> Result<String, AppError> {
    build_view(plan, path, tz, csrf, loc)
        .render()
        .map_err(|_| AppError::TemplateRenderFailed { template: "admin_covers_check" })
}

/// `POST /admin/covers/check` — the check (changes nothing).
pub async fn check_covers(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, RETURN_TO, locale.0)?;
    Ok(Html(render_check(&state, &session, locale.0).await?).into_response())
}

/// The listed items of a posted form (positive shapes; others dropped).
pub fn parse_items(fields: &[(String, String)]) -> RepairItems {
    let mut items = RepairItems::default();
    for (name, value) in fields {
        match name.as_str() {
            "orphan" => items.orphans.extend(OrphanItem::parse(value)),
            "missing" => items.missing.extend(MissingItem::parse(value)),
            _ => {}
        }
    }
    items
}

#[derive(Template)]
#[template(path = "fragments/admin_covers_repair_modal.html")]
struct RepairModal {
    title: String,
    body_html: String,
    confirm_label: String,
    cancel_label: String,
    action_url: String,
    csrf_token: String,
    inner_form_html: String,
}

/// D8's body (pure, escaped).
pub fn modal_body_html(orphans: usize, cleared: usize, queued: usize, loc: &str) -> String {
    let text = rust_i18n::t!(
        "admin.covers.repair.body",
        locale = loc,
        orphans = orphans,
        cleared = cleared,
        queued = queued
    )
    .to_string();
    format!(r#"<p class="mb-2">{}</p>"#, html_escape(&text))
}

/// The modal form's hidden items (escaped) and its busy lock.
pub fn inner_form_html(items: &RepairItems) -> String {
    let mut html = String::from(r#"<span data-modal-lock-while-busy hidden></span>"#);
    for o in &items.orphans {
        html.push_str(&format!(r#"<input type="hidden" name="orphan" value="{}">"#, html_escape(&o.encode())));
    }
    for m in &items.missing {
        html.push_str(&format!(r#"<input type="hidden" name="missing" value="{}">"#, html_escape(&m.encode())));
    }
    html
}

/// A refreshed check in place of the modal (`HX-Retarget` the result).
fn refreshed_in_result(html: String) -> Response {
    let mut response = Html(html).into_response();
    let headers = response.headers_mut();
    if let Ok(target) = HeaderValue::from_str(&format!("#{RESULT_ID}")) {
        headers.insert(header::HeaderName::from_static("hx-retarget"), target);
    }
    headers.insert(header::HeaderName::from_static("hx-reswap"), HeaderValue::from_static("innerHTML"));
    response
}

/// `POST /admin/covers/repair/confirm` — the confirmation modal (D8).
pub async fn repair_modal(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Form(fields): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, RETURN_TO, locale.0)?;
    let loc = locale.0;
    let path = covers_path(&state);
    let plan = match cc::check(&state.pool, &state.backup.covers_dir).await {
        Ok(plan) => plan,
        Err(CoverCheckError::Unreadable) => {
            return Ok(refreshed_in_result(unreadable_html(&path, loc)));
        }
        Err(CoverCheckError::Failed(e)) => return Err(e),
    };
    let confirmed = cc::confirm(&plan, &parse_items(&fields));
    if plan.repair_refused() || confirmed.items().is_empty() {
        let mut html = render_plan(&plan, &path, state.time_zone(), &session.csrf_token, loc)?;
        html.push_str(&status_oob(&summary(&plan, &path, state.time_zone(), loc)));
        return Ok(refreshed_in_result(html));
    }
    let items = confirmed.items();
    let html = RepairModal {
        title: t("admin.covers.repair.title", loc),
        body_html: modal_body_html(confirmed.orphans.len(), confirmed.missing.len(), confirmed.queued(), loc),
        confirm_label: t("admin.covers.repair.confirm", loc),
        cancel_label: t("admin.covers.repair.cancel", loc),
        action_url: "/admin/covers/repair".to_string(),
        csrf_token: session.csrf_token.clone(),
        inner_form_html: inner_form_html(&items),
    }
    .render()
    .map_err(|_| AppError::TemplateRenderFailed { template: "admin_covers_repair_modal" })?;
    Ok(Html(html).into_response())
}

/// D8's success line, with the lines of what was left (pure). Review
/// pass 1 (approved copy): failed deletions and a repair stopped by a
/// restore have their own lines, never "changed since the check".
pub fn done_text(done: &RepairDone, path: &str, loc: &str) -> String {
    let text = rust_i18n::t!(
        "admin.covers.repair.done",
        locale = loc,
        deleted = done.deleted,
        cleared = done.cleared,
        queued = done.queued
    )
    .to_string();
    with_more_lines(text, done, path, loc)
}

/// The lines after the first one (skipped, failed, stopped), shared by a
/// finished and an interrupted repair.
fn with_more_lines(mut text: String, done: &RepairDone, path: &str, loc: &str) -> String {
    let mut more = |line: String| {
        text.push(' ');
        text.push_str(&line);
    };
    if done.skipped > 0 {
        more(rust_i18n::t!("admin.covers.repair.skipped", locale = loc, skipped = done.skipped).to_string());
    }
    if done.failed > 0 {
        more(rust_i18n::t!("admin.covers.repair.failed", locale = loc, failed = done.failed, path = path).to_string());
    }
    if done.not_handled > 0 {
        more(rust_i18n::t!("admin.covers.repair.stopped", locale = loc, left = done.not_handled).to_string());
    }
    text
}

/// Story 21-2 (D4, #752) — a repair stopped by an error: what stopped it,
/// the counts it reached, what to do (copy approved 2026-12-05), then the
/// same further lines as a finished repair (pure).
pub fn interrupted_text(done: &RepairDone, path: &str, loc: &str) -> String {
    let text = rust_i18n::t!(
        "admin.covers.repair.interrupted",
        locale = loc,
        deleted = done.deleted,
        cleared = done.cleared,
        queued = done.queued
    )
    .to_string();
    with_more_lines(text, done, path, loc)
}

/// The feedback variant of a repair's answer: a warning when something
/// was left undone.
pub fn done_variant(done: &RepairDone) -> &'static str {
    if done.failed > 0 || done.not_handled > 0 { "warning" } else { "success" }
}

/// `POST /admin/covers/repair` — the repair (D8, D10–D12).
pub async fn repair_covers(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    Form(fields): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    session.require_role_with_return(Role::Admin, RETURN_TO, locale.0)?;
    let loc = locale.0;
    let user_id = session.user_id.unwrap_or(0);
    let username = crate::models::user::UserModel::actor_username(&state.pool, user_id).await?;
    let actor = Actor { user_id, username, role: session.role.to_string() };
    let path = covers_path(&state);
    let done = match cc::repair(&state.pool, &state.backup, parse_items(&fields), actor).await {
        Ok(done) => done,
        // Inside the UX-DR8 modal: a 409 lands in its error region.
        Err(RepairError::Busy) => return Err(AppError::Conflict(t("error.restore.busy", loc))),
        Err(RepairError::Unmounted(plan)) => {
            return Err(AppError::Conflict(
                rust_i18n::t!(
                    "admin.covers.unmounted",
                    locale = loc,
                    missing = plan.local_missing,
                    total = plan.local_total,
                    path = path.as_str()
                )
                .to_string(),
            ));
        }
        Err(RepairError::AnotherDatabase(plan)) => {
            return Err(AppError::Conflict(another_database_line(&plan, loc)));
        }
        Err(RepairError::Check(CoverCheckError::Unreadable)) => {
            return Err(AppError::Conflict(unreadable(&path, loc)));
        }
        Err(RepairError::Check(CoverCheckError::Failed(e))) => return Err(e),
        // Story 21-2 (D4, #752): the result shows the counts reached and
        // the refreshed check, never the pre-repair list.
        Err(RepairError::Interrupted(done, e)) => {
            tracing::error!(error = %e, "Cover repair stopped on an error");
            let text = interrupted_text(&done, &path, loc);
            let mut html = feedback_html("error", &text, "");
            match render_check(&state, &session, loc).await {
                Ok(check) => html.push_str(&check),
                Err(e) => tracing::warn!(error = %e, "Cover repair: the check after an error could not be shown"),
            }
            html.push_str(&status_oob(&text));
            return Ok(Html(html).into_response());
        }
    };
    let text = done_text(&done, &path, loc);
    let mut html = feedback_html(done_variant(&done), &text, "");
    html.push_str(&render_check(&state, &session, loc).await?);
    // The repair's own line is what the status line says (last OOB wins).
    html.push_str(&status_oob(&text));
    Ok(Html(html).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::cover_consistency::{FolderListing, TitleCover, plan};
    use chrono_tz::Europe::Zurich;
    use std::collections::HashSet;

    fn title(id: u64, url: Option<&str>) -> TitleCover {
        TitleCover {
            id,
            title: format!("Title <{id}>"),
            cover_image_url: url.map(str::to_string),
            in_trash: false,
            hand_set: false,
            has_code: true,
        }
    }

    fn files(ids: impl IntoIterator<Item = u64>) -> FolderListing {
        let files: Vec<CoverFile> = ids
            .into_iter()
            .map(|id| CoverFile { id, size: 2048, modified_ns: 1_764_144_000_000_000_000 })
            .collect();
        FolderListing { present_ids: files.iter().map(|f| f.id).collect(), files, others: 0 }
    }

    fn render(p: &CoverPlan, loc: &str) -> String {
        render_plan(p, "/app/covers", Zurich, "tok", loc).unwrap()
    }

    #[test]
    fn a_match_says_so_and_offers_no_repair() {
        let p = plan(&files([1, 2]), &[title(1, Some("/covers/1.jpg")), title(2, Some("/covers/2.jpg"))], &HashSet::new());
        let html = render(&p, "en");
        assert!(html.contains("Covers and library match: 2 cover files checked, nothing to repair."), "{html}");
        assert!(!html.contains("admin-covers-repair"), "{html}");
        assert!(!html.contains("Left alone"));
        let html = render(&p, "fr");
        assert!(html.contains("Les couvertures et la bibliothèque concordent : 2 fichiers"), "{html}");
    }

    #[test]
    fn both_lists_with_notes_links_and_the_repair_form() {
        let mut pending = title(3, Some("/covers/3.jpg"));
        pending.title = "Pending".into();
        let mut listing = files([50, 1, 5, 6]);
        listing.others = 2;
        let p = plan(
            &listing,
            &[
                title(1, Some("/covers/1.jpg")),
                title(2, Some("/covers/2.jpg?v=5")),
                pending,
                title(4, Some("https://x/y.jpg")),
                title(5, Some("/covers/5.jpg")),
                title(6, Some("/covers/6.jpg")),
            ],
            &HashSet::from([3]),
        );
        let html = render(&p, "en");
        assert!(html.contains("Cover files that no title owns (1)"), "{html}");
        assert!(html.contains("50.jpg · 2.0 KiB · 2025-11-26 09:00"), "{html}");
        assert!(html.contains("Titles whose cover file is missing (2)"), "{html}");
        assert!(html.contains(r#"href="/title/2""#), "{html}");
        assert!(html.contains("Title &#60;2&#62;") && !html.contains("Title <2>"), "the title is escaped: {html}");
        assert!(html.contains("a cover proposal is pending: accept it to install a cover"), "{html}");
        assert!(
            html.contains("Left alone: 2 other entries in the covers folder, 1 titles whose cover address has another form."),
            "{html}"
        );
        assert!(html.contains(r#"id="admin-covers-repair""#), "{html}");
        assert!(html.contains(r#"name="orphan" value="50:2048:1764144000000000000""#), "{html}");
        assert!(html.contains(r#"name="missing" value="2:/covers/2.jpg?v=5""#), "{html}");
        assert!(!html.contains(r#"value="3:/covers/3.jpg""#), "a pending one is never posted: {html}");
        assert!(html.contains(r#"name="_csrf_token" value="tok""#), "{html}");
    }

    #[test]
    fn long_lists_stop_at_fifty_with_a_more_line() {
        let p = plan(&files(100..=160), &[], &HashSet::new());
        let html = render(&p, "en");
        assert_eq!(html.matches(".jpg · ").count(), 50);
        assert!(html.contains("… and 11 more."), "{html}");
        assert_eq!(html.matches(r#"name="orphan""#).count(), 61, "every listed item is posted");
        assert!(render(&p, "fr").contains("… et 11 de plus."));
    }

    #[test]
    fn an_unmounted_looking_folder_shows_the_lists_without_a_repair() {
        let titles: Vec<TitleCover> = (1..=3).map(|i| title(i, Some(&format!("/covers/{i}.jpg")))).collect();
        let p = plan(&files([1, 99]), &titles, &HashSet::new());
        let html = render(&p, "en");
        assert!(html.contains("2 of the 3 covers the library uses are missing from /app/covers."), "{html}");
        assert!(html.contains("Titles whose cover file is missing (2)"));
        assert!(!html.contains("admin-covers-repair"), "{html}");
    }

    #[test]
    fn the_status_line_is_short_and_escaped() {
        let p = plan(&files([1]), &[title(1, Some("/covers/1.jpg"))], &HashSet::new());
        assert_eq!(summary(&p, "/app/covers", Zurich, "en"), "Covers and library match: 1 cover files checked, nothing to repair.");
        let p = plan(&files([1, 50]), &[title(1, Some("/covers/1.jpg"))], &HashSet::new());
        assert_eq!(summary(&p, "/app/covers", Zurich, "en"), "Cover files that no title owns (1)");
        assert_eq!(
            status_oob("a <b>"),
            r#"<p id="admin-covers-status" hx-swap-oob="innerHTML">a &lt;b&gt;</p>"#
        );
    }

    #[test]
    fn the_unreadable_line_names_the_folder() {
        assert_eq!(
            unreadable("/app/covers", "en"),
            "mybibli cannot read the covers folder /app/covers, so nothing was checked. Give the container's user access to that folder, then try again."
        );
    }

    #[test]
    fn the_modal_body_and_success_line_carry_the_counts() {
        let body = modal_body_html(3, 2, 1, "en");
        assert!(body.starts_with("<p"));
        assert!(body.contains("3 cover files that no title owns will be deleted. 2 titles lose the address of their missing cover; 1 of them are queued"), "{body}");
        let done = RepairDone { deleted: 3, cleared: 2, queued: 1, ..RepairDone::default() };
        assert_eq!(done_text(&done, "/app/covers", "en"), "Covers repaired: 3 files deleted, 2 cover addresses cleared, 1 downloads queued.");
        assert_eq!(done_variant(&done), "success");
        let done = RepairDone { skipped: 4, ..done };
        assert!(done_text(&done, "/app/covers", "fr").ends_with("4 éléments avaient changé depuis le contrôle et ont été laissés tels quels."));
    }

    #[test]
    fn failed_and_stopped_repairs_have_their_own_lines() {
        let done = RepairDone { deleted: 1, failed: 2, not_handled: 5, ..RepairDone::default() };
        let en = done_text(&done, "/app/covers", "en");
        assert!(
            en.contains("2 files could not be deleted: mybibli cannot write in the covers folder /app/covers. Give the container's user write access to that folder (see the manual), then check again."),
            "{en}"
        );
        assert!(
            en.ends_with("The repair stopped because a restore started; 5 items were not handled. Check again once the restore is over."),
            "{en}"
        );
        assert!(!en.contains("changed since the check"), "{en}");
        assert_eq!(done_variant(&done), "warning");
        let fr = done_text(&done, "/app/covers", "fr");
        assert!(fr.contains("2 fichiers n'ont pas pu être supprimés : mybibli ne peut pas écrire dans le dossier des couvertures /app/covers."), "{fr}");
        assert!(fr.contains("La réparation s'est arrêtée parce qu'une restauration a commencé ; 5 éléments n'ont pas été traités."), "{fr}");
    }

    #[test]
    fn an_orphan_never_handed_out_offers_no_repair() {
        use crate::services::cover_consistency::plan_with;
        let titles = [title(1, Some("/covers/1.jpg"))];
        let p = plan_with(&files([1, 50, 51]), &titles, &HashSet::new(), Some(51));
        assert!(p.looks_like_another_database());
        let html = render(&p, "en");
        assert!(
            html.contains("1 cover files carry a number this database never gave to a title. This looks like a database that is not this folder"),
            "{html}"
        );
        assert!(!html.contains("admin-covers-repair"), "{html}");
        assert!(summary(&p, "/app/covers", Zurich, "en").contains("never gave to a title"));
        assert!(another_database_line(&p, "fr").starts_with("1 fichiers de couverture portent un numéro que cette base de données"));
        // More orphans than used covers, all below the next id: repaired.
        let p = plan_with(&files([1, 50, 51]), &titles, &HashSet::new(), Some(52));
        assert!(!p.looks_like_another_database());
        assert!(render(&p, "en").contains("admin-covers-repair"));
    }

    #[test]
    fn an_unreadable_next_id_says_so_instead_of_another_database() {
        use crate::services::cover_consistency::plan_with;
        let titles = [title(1, Some("/covers/1.jpg"))];
        let p = plan_with(&files([1, 50, 51]), &titles, &HashSet::new(), None);
        assert!(p.looks_like_another_database(), "the block stays (fail safe)");
        let html = render(&p, "en");
        assert!(
            html.contains("mybibli could not read the database’s next title number, so it cannot tell whether these 2 files belong to this library. No repair is offered. Run the check again; if this persists, look at the application log."),
            "{html}"
        );
        assert!(!html.contains("never gave to a title"), "{html}");
        assert!(!html.contains("admin-covers-repair"), "{html}");
        assert!(summary(&p, "/app/covers", Zurich, "en").contains("could not read the database’s next title number"));
        assert!(another_database_line(&p, "fr").starts_with("mybibli n’a pas pu lire le prochain numéro de titre de la base : il ne peut donc pas savoir si ces 2 fichiers"));
        for loc in ["de", "it"] {
            let line = another_database_line(&p, loc);
            assert!(line.contains('2') && !line.contains("next_id_unreadable"), "{loc}: {line}");
        }
    }

    #[test]
    fn an_interrupted_repair_shows_the_counts_reached() {
        let done = RepairDone { deleted: 2, cleared: 1, ..RepairDone::default() };
        let en = interrupted_text(&done, "/app/covers", "en");
        assert_eq!(
            en,
            "The repair stopped on an error, written to the application log. Before it stopped: 2 files deleted, 1 cover addresses cleared, 0 downloads queued. Run the check again to see what is left to repair."
        );
        let fr = interrupted_text(&done, "/app/covers", "fr");
        assert!(fr.starts_with("La réparation s’est arrêtée sur une erreur"), "{fr}");
        let stopped = RepairDone { not_handled: 3, ..done };
        let more = interrupted_text(&stopped, "/app/covers", "en");
        assert!(more.starts_with("The repair stopped on an error") && more.len() > en.len(), "{more}");
    }

    #[test]
    fn posted_items_keep_positive_shapes_only() {
        let fields = vec![
            ("orphan".to_string(), "5:10:20".to_string()),
            ("orphan".to_string(), "05:10:20".to_string()),
            ("missing".to_string(), "7:/covers/7.jpg".to_string()),
            ("missing".to_string(), "7:/covers/8.jpg".to_string()),
            ("_csrf_token".to_string(), "x".to_string()),
        ];
        let items = parse_items(&fields);
        assert_eq!(items.orphans, vec![OrphanItem { id: 5, size: 10, modified_ns: 20 }]);
        assert_eq!(items.missing, vec![MissingItem { id: 7, url: "/covers/7.jpg".into() }]);
        let html = inner_form_html(&items);
        assert!(html.contains(r#"<input type="hidden" name="missing" value="7:/covers/7.jpg">"#), "{html}");
        assert!(html.contains("data-modal-lock-while-busy"));
    }
}
