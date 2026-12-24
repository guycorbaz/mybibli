//! Story 21-3 (D5, #732) — every refusal of the location edit form lands on
//! the form: empty name, invalid type, a parent creating a cycle and
//! organisational with volumes re-render the form (422) with the message
//! under its field in the request locale, the typed values kept and the
//! heading / tab title on the stored name; a stale version re-renders the
//! stored values and the new version with the conflict above the form
//! (409); a location deleted meanwhile answers the not-found page.
//!
//! The instance language is French (seeded `fr`): an English user proves
//! the messages follow the request locale.
//!
//! Run locally:
//!     SQLX_OFFLINE=true DATABASE_URL='mysql://root:root_test@localhost:3307/mybibli_rust_test' \
//!         cargo test --test integration location_edit_refusals::

use crate::common;
use crate::location_description::{node_type, seed_location, signed_in, stored};

use axum::Router;
use axum::http::StatusCode;
use common::mcp::{add_volume, seed_title, soft_delete};
use common::web::{Browser, body_string};
use mybibli::db::DbPool;
use mybibli::utils::url_encode;

struct Edit<'a> {
    name: &'a str,
    node_type: &'a str,
    parent: Option<u64>,
    organizational: bool,
}

async fn post(app: &Router, b: &Browser, id: u64, version: i32, e: &Edit<'_>) -> (StatusCode, String) {
    let mut body = format!(
        "version={version}&name={}&node_type={}&parent_id={}&description=Top+shelf",
        url_encode(e.name),
        url_encode(e.node_type),
        e.parent.map(|p| p.to_string()).unwrap_or_default()
    );
    if e.organizational {
        body.push_str("&is_organizational=true");
    }
    let res = b.send(app, "POST", &format!("/locations/{id}"), &body, false).await;
    let status = res.status();
    (status, body_string(res).await)
}

/// The text of `<p id="<id>" …>…</p>`.
fn error_text<'a>(html: &'a str, id: &str) -> &'a str {
    let at = html.find(&format!("<p id=\"{id}\"")).unwrap_or_else(|| panic!("no #{id}: {html}"));
    let start = at + html[at..].find('>').unwrap() + 1;
    let end = start + html[start..].find("</p>").unwrap();
    &html[start..end]
}

/// The opening tag of the element carrying `id="<id>"`.
fn tag_of<'a>(html: &'a str, id: &str) -> &'a str {
    let at = html.find(&format!("id=\"{id}\"")).unwrap_or_else(|| panic!("no #{id}"));
    let open = html[..at].rfind('<').unwrap();
    let close = at + html[at..].find('>').unwrap();
    &html[open..=close]
}

fn assert_on_stored_name(html: &str, stored_name: &str) {
    assert!(html.contains(&format!("<title>Edit location: {stored_name} — mybibli</title>")), "{html}");
    assert!(html.contains(&format!("Edit location: {stored_name}</h1>")), "{html}");
    assert!(html.contains(r#"action="/locations/"#), "the edit form");
    assert!(!html.contains("edit-location-error"), "no form-level message: {html}");
}

#[sqlx::test(migrations = "./migrations")]
async fn each_refusal_sits_under_its_field_in_the_request_locale(pool: DbPool) {
    let (app, b) = signed_in(&pool, "en").await;
    let nt = node_type(&pool).await;
    let id = seed_location(&pool, "Salon", "L0411").await;
    let child = seed_location(&pool, "Shelf", "L0412").await;
    sqlx::query("UPDATE storage_locations SET parent_id = ? WHERE id = ?")
        .bind(id)
        .bind(child)
        .execute(&pool)
        .await
        .unwrap();
    let title = seed_title(&pool, "Shelved here").await;
    add_volume(&pool, title, "V0411", Some(id)).await;
    let before = stored(&pool, id).await;
    let v = before.2;

    // Empty name.
    let (status, html) =
        post(&app, &b, id, v, &Edit { name: "   ", node_type: &nt, parent: None, organizational: false }).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{html}");
    assert_eq!(error_text(&html, "edit-name-error"), "This field is required.");
    let input = tag_of(&html, "edit-name");
    assert!(input.contains(r#"aria-invalid="true""#) && input.contains(r#"aria-describedby="edit-name-error""#), "{input}");
    assert_on_stored_name(&html, "Salon");
    assert!(html.contains(">Top shelf</textarea>"), "typed description kept");

    // Invalid type.
    let (status, html) = post(
        &app,
        &b,
        id,
        v,
        &Edit { name: "Typed <name>", node_type: "No such type", parent: None, organizational: false },
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{html}");
    assert_eq!(error_text(&html, "edit-type-error"), "Invalid location type.");
    assert!(tag_of(&html, "edit-type").contains(r#"aria-describedby="edit-type-error""#));
    assert!(html.contains(r#"value="Typed &#60;name&#62;""#), "typed name kept: {html}");
    assert_on_stored_name(&html, "Salon");

    // A parent that is a child of the location: a cycle.
    let (status, html) = post(
        &app,
        &b,
        id,
        v,
        &Edit { name: "Typed name", node_type: &nt, parent: Some(child), organizational: false },
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{html}");
    assert_eq!(error_text(&html, "edit-parent-error"), "This parent cannot be chosen: it is inside this location. Choose a parent outside it.");
    assert!(tag_of(&html, "edit-parent").contains(r#"aria-describedby="edit-parent-error""#));
    assert!(html.contains(&format!(r#"<option value="{child}" selected>"#)), "typed parent kept: {html}");
    assert!(html.contains(r#"value="Typed name""#));
    assert_on_stored_name(&html, "Salon");

    // Organisational while a volume is shelved here.
    let (status, html) =
        post(&app, &b, id, v, &Edit { name: "Typed name", node_type: &nt, parent: None, organizational: true })
            .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{html}");
    assert_eq!(
        error_text(&html, "edit-organizational-error"),
        "This location cannot become organizational: 1 volume is shelved here. Move it to another location first."
    );
    let checkbox = tag_of(&html, "edit-organizational");
    assert!(checkbox.contains("checked") && checkbox.contains(r#"aria-describedby="edit-organizational-error""#), "{checkbox}");
    assert_on_stored_name(&html, "Salon");

    assert_eq!(stored(&pool, id).await, before, "nothing written");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_french_user_reads_the_refusal_in_french(pool: DbPool) {
    let (app, b) = signed_in(&pool, "fr").await;
    let nt = node_type(&pool).await;
    let id = seed_location(&pool, "Salon", "L0413").await;
    let v = stored(&pool, id).await.2;
    let (status, html) =
        post(&app, &b, id, v, &Edit { name: "Salon", node_type: &nt, parent: Some(id), organizational: false }).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{html}");
    assert_eq!(
        error_text(&html, "edit-parent-error"),
        "Ce parent ne peut pas être choisi : il se trouve à l’intérieur de cet emplacement. Choisissez un parent situé en dehors."
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn a_stale_version_shows_the_stored_values_and_a_second_submit_saves(pool: DbPool) {
    let (app, b) = signed_in(&pool, "en").await;
    let nt = node_type(&pool).await;
    let id = seed_location(&pool, "Salon", "L0414").await;
    let seen = stored(&pool, id).await.2;
    // Meanwhile, someone renames it.
    sqlx::query("UPDATE storage_locations SET name = 'Living room', version = version + 1 WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let current = stored(&pool, id).await;

    let (status, html) =
        post(&app, &b, id, seen, &Edit { name: "Mine", node_type: &nt, parent: None, organizational: false }).await;
    assert_eq!(status, StatusCode::CONFLICT, "{html}");
    let alert = html.find(r#"<div id="edit-location-error" role="alert""#).expect("alert above the form");
    assert!(alert < html.find("<form method=\"POST\" action=\"/locations/").unwrap());
    assert!(
        html.contains(
            "Your changes were not saved: someone changed this location after you opened the form. \
             The form now shows the latest version; make your change again."
        ),
        "{html}"
    );
    assert!(html.contains(&format!(r#"name="version" value="{}""#, current.2)), "the new version");
    assert!(html.contains(r#"value="Living room""#) && !html.contains(r#"value="Mine""#), "stored values");
    assert!(html.contains("Edit location: Living room</h1>"));
    assert!(html.contains(&format!(r#"name="next" value="/locations/{id}/edit""#)), "GET address: {html}");
    assert_eq!(stored(&pool, id).await, current, "nothing written");

    // From that form, a second submit saves.
    let (status, _) =
        post(&app, &b, id, current.2, &Edit { name: "Mine", node_type: &nt, parent: None, organizational: false })
            .await;
    assert!(status.is_redirection(), "{status}");
    assert_eq!(stored(&pool, id).await.0, "Mine");

    // A location deleted meanwhile keeps the not-found page.
    let v = stored(&pool, id).await.2;
    soft_delete(&pool, "storage_locations", id).await;
    let (status, _) =
        post(&app, &b, id, v, &Edit { name: "Again", node_type: &nt, parent: None, organizational: false }).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) =
        post(&app, &b, id, v, &Edit { name: "", node_type: &nt, parent: None, organizational: false }).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "a refusal on a deleted location too");
}
