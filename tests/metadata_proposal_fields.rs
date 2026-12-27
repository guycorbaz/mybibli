//! Story 23-7 (#589) — the agent proposes the media type, genre, language,
//! ISBN and page count: filing, review, line edit and acceptance.

use axum::http::StatusCode;
use mybibli::db::DbPool;
use mybibli::models::genre::{GenreDeleteOutcome, GenreModel};
use serde_json::{Value, json};
use std::time::Duration;

use crate::common::mcp::*;
use crate::proposal_accept_metadata_cover::*;

const ISBN: &str = "9782070360246";

async fn genre(pool: &DbPool, name: &str) -> u64 {
    sqlx::query("INSERT INTO genres (name) VALUES (?)").bind(name).execute(pool).await.unwrap().last_insert_id()
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
struct Row {
    media_type: String,
    genre_id: u64,
    language: String,
    isbn: Option<String>,
    page_count: Option<i32>,
}

async fn row(pool: &DbPool, id: u64) -> Row {
    sqlx::query_as("SELECT CAST(media_type AS CHAR) AS media_type, genre_id, language, isbn, page_count FROM titles WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn items(pool: &DbPool, proposal: u64) -> Vec<(u64, Value)> {
    let rows: Vec<(u64, String)> = sqlx::query_as(
        "SELECT id, CAST(proposed_values AS CHAR) FROM proposal_items WHERE proposal_id = ? ORDER BY id",
    )
    .bind(proposal)
    .fetch_all(pool)
    .await
    .unwrap();
    rows.into_iter().map(|(id, v)| (id, serde_json::from_str(&v).unwrap())).collect()
}

async fn refusal(f: &Fx, title: u64, fields: Value) -> String {
    f.agent
        .err(
            "propose_title_metadata",
            json!({"title_id": title, "fields": fields, "sources": ["https://example.org/n"]}),
        )
        .await
}

async fn exec(pool: &DbPool, sql: &str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn the_five_fields_are_reviewed_and_written(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "Le Lotus bleu").await;
    let polar = genre(&pool, "Polar <i>").await;
    let id = file_metadata(
        &f,
        title,
        json!({"media_type": "bd", "genre": "Polar <i>", "language": "dut",
               "isbn": "2-07-036024-5", "page_count": 62}),
    )
    .await;
    // Two other proposals on the title, filed before the decision.
    let other = file_metadata(&f, title, json!({"publisher": "Casterman"})).await;
    let cover = file_cover(&f, title, 90).await;

    let (_, page) = f.lib.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert!(page.contains("Polar &#60;i&#62;"), "{page}");
    assert!(!page.contains("Polar <i>"));
    assert!(page.contains("data-language-code>nl</div>"), "{page}");
    assert!(page.contains(&format!("<option value=\"{polar}\" selected>")), "{page}");
    assert!(page.contains("<option value=\"bd\" selected>"), "{page}");

    exec(&pool, &format!("UPDATE genres SET name = 'Thriller' WHERE id = {polar}")).await;
    let (_, page) = f.lib.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert!(page.contains("whitespace-pre-line\">Thriller</div>"), "{page}");

    let (status, body) = accept(&f, &pool, id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        row(&pool, title).await,
        Row {
            media_type: "bd".into(),
            genre_id: polar,
            language: "nl".into(),
            isbn: Some(ISBN.into()),
            page_count: Some(62),
        }
    );
    // Marked: what a download writes. The others would only force its
    // confirmation screen (#232).
    let marks: Option<String> =
        sqlx::query_scalar("SELECT CAST(manually_edited_fields AS CHAR) FROM titles WHERE id = ?")
            .bind(title)
            .fetch_one(&pool)
            .await
            .unwrap();
    let marks: Vec<String> = serde_json::from_str(&marks.unwrap()).unwrap();
    assert_eq!(marks, ["language", "page_count"]);

    let audits: Vec<(String, String)> = sqlx::query_as(
        "SELECT action, CAST(details AS CHAR) FROM admin_audit WHERE entity_id = ? ORDER BY id",
    )
    .bind(title)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(audits.len(), 2, "{audits:?}");
    assert!(audits[0].0 == "title_media_type_edit" && audits[0].1.contains("bd"), "{audits:?}");
    assert!(audits[1].0 == "title_identifiers_edit" && audits[1].1.contains(ISBN), "{audits:?}");

    // The new identity reached the other proposals: both still apply.
    for p in [other, cover] {
        let identity = &items(&pool, p).await[0].1["identity"];
        assert_eq!((&identity["isbn"], &identity["media_type"]), (&json!(ISBN), &json!("bd")));
        let (status, body) = accept(&f, &pool, p).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(decision(&pool, p).await.0, "accepted", "{body}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn an_accepted_isbn_settles_an_expected_tome(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "Tome").await;
    let series = sqlx::query("INSERT INTO series (name) VALUES ('S')").execute(&pool).await.unwrap().last_insert_id();
    exec(&pool, &format!("INSERT INTO title_series (title_id, series_id, position_number) VALUES ({title}, {series}, 2)")).await;
    exec(&pool, &format!("INSERT INTO series_expected_tomes (series_id, position, title, isbn, origin) VALUES ({series}, 2, 'T', '{ISBN}', 'manual')")).await;
    let id = file_metadata(&f, title, json!({"isbn": ISBN})).await;
    let (_, body) = accept(&f, &pool, id).await;
    assert_eq!(decision(&pool, id).await.0, "accepted", "{body}");
    let settled: Option<i64> =
        sqlx::query_scalar("SELECT CAST(settled_title_id AS SIGNED) FROM series_expected_tomes").fetch_one(&pool).await.unwrap();
    assert_eq!(settled, Some(title as i64));
}

#[sqlx::test(migrations = "./migrations")]
async fn filing_refuses_a_held_isbn_and_an_unknown_genre(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "A").await;
    let holder = seed_title(&pool, "Holder").await;
    exec(&pool, &format!("UPDATE titles SET isbn = '{ISBN}' WHERE id = {holder}")).await;
    genre(&pool, "Polar").await;
    let msg = refusal(&f, title, json!({"isbn": "2070360246"})).await;
    assert!(msg.contains("wrong check digit"), "{msg}");
    let msg = refusal(&f, title, json!({"isbn": ISBN})).await;
    assert!(msg.contains(&format!("already the ISBN of title {holder}")), "{msg}");
    let msg = refusal(&f, title, json!({"genre": "polar", "media_type": "vinyl"})).await;
    assert!(msg.contains("2 fields were refused") && msg.contains("Polar"), "{msg}");
    // The title's own ISBN is no conflict: it is unchanged.
    let msg = refusal(&f, holder, json!({"isbn": ISBN})).await;
    assert!(msg.contains("Nothing would change"), "{msg}");
    // Nor when another title already shares it: the rest is still filed.
    exec(&pool, &format!("INSERT INTO titles (title, media_type, genre_id, isbn) SELECT 'Twin', 'book', genre_id, isbn FROM titles WHERE id = {holder}")).await;
    let id = file_metadata(&f, holder, json!({"isbn": ISBN, "page_count": 48})).await;
    assert_eq!(items(&pool, id).await.len(), 1);
    exec(&pool, "DELETE FROM titles WHERE title = 'Twin'").await;
    // A holder in the Trash holds nothing.
    exec(&pool, &format!("UPDATE titles SET deleted_at = NOW() WHERE id = {holder}")).await;
    file_metadata(&f, title, json!({"isbn": ISBN})).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn a_change_since_the_filing_outdates_the_proposal(pool: DbPool) {
    let f = fx(&pool).await;
    let polar = genre(&pool, "Polar").await;
    let autre = genre(&pool, "Autre").await;
    let cases = [
        (json!({"genre": "Polar"}), format!("UPDATE genres SET deleted_at = NOW() WHERE id = {polar}"), "Polar"),
        (json!({"genre": "Polar"}), format!("UPDATE titles SET genre_id = {autre}"), "Genre"),
        (json!({"page_count": 10}), "UPDATE titles SET page_count = 9".to_string(), "Nombre de pages"),
        (json!({"language": "it"}), "UPDATE titles SET language = 'de'".to_string(), "Langue"),
        (json!({"isbn": ISBN}), format!("INSERT INTO titles (title, media_type, genre_id, isbn) VALUES ('Autre exemplaire', 'book', {autre}, '{ISBN}')"), "Autre exemplaire"),
    ];
    for (fields, change, named) in cases {
        let title = seed_title(&pool, "T").await;
        let id = file_metadata(&f, title, fields.clone()).await;
        let before = row(&pool, title).await;
        exec(&pool, &change).await;
        let (status, body) = accept(&f, &pool, id).await;
        assert_eq!(status, StatusCode::OK, "{fields}: {body}");
        assert_eq!(decision(&pool, id).await.0, "stale", "{fields}: {body}");
        assert!(body.contains(named), "{fields}: {body}");
        let after = row(&pool, title).await;
        assert_ne!(after.isbn.as_deref(), Some(ISBN));
        assert_ne!(after.page_count, Some(10));
        assert_ne!(after.language, "it");
        if !change.contains("genre_id =") {
            assert_eq!(after.genre_id, before.genre_id);
        }
        exec(&pool, "UPDATE genres SET deleted_at = NULL").await;
    }
}

/// Rule #22 — a genre being deleted while the proposal is accepted: the
/// acceptance waits for the delete, then answers "outdated".
#[sqlx::test(migrations = "./migrations")]
async fn an_acceptance_waits_for_the_delete_of_its_genre(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let polar = genre(&pool, "Polar").await;
    let id = file_metadata(&f, title, json!({"genre": "Polar"})).await;
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM genres WHERE id = ? FOR UPDATE").bind(polar).fetch_one(&mut *tx).await.unwrap();
    let accepting = accept(&f, &pool, id);
    tokio::pin!(accepting);
    assert!(tokio::time::timeout(Duration::from_millis(400), &mut accepting).await.is_err(), "waits");
    sqlx::query("UPDATE genres SET deleted_at = NOW() WHERE id = ?").bind(polar).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let (status, body) = accepting.await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(decision(&pool, id).await.0, "stale");
    assert!(GenreModel::find_by_id(&pool, polar).await.unwrap().is_none());
}

/// The reverse order: the acceptance holds the genre, the delete waits, then
/// finds it in use.
#[sqlx::test(migrations = "./migrations")]
async fn a_genre_delete_waits_for_the_acceptance(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let person = add_contributor(&pool, "Hergé").await;
    let credited = credit(&pool, title, person, "Auteur").await;
    let polar = genre(&pool, "Polar").await;
    let id = file_metadata(
        &f,
        title,
        json!({"genre": "Polar", "contributors": [{"name": "Jacobs", "role": "Auteur"}]}),
    )
    .await;
    // The acceptance locks the genre, then waits for the title's credits.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM title_contributors WHERE id = ? FOR UPDATE").bind(credited).fetch_one(&mut *held).await.unwrap();
    let accepting = accept(&f, &pool, id);
    tokio::pin!(accepting);
    assert!(tokio::time::timeout(Duration::from_millis(400), &mut accepting).await.is_err(), "waits");
    let version = GenreModel::find_by_id(&pool, polar).await.unwrap().unwrap().version;
    let deleting = GenreModel::delete_if_unused(&pool, polar, version);
    tokio::pin!(deleting);
    assert!(tokio::time::timeout(Duration::from_millis(400), &mut deleting).await.is_err(), "waits");
    held.commit().await.unwrap();
    let ((_, body), deleted) = tokio::join!(accepting, deleting);
    assert_eq!(decision(&pool, id).await.0, "accepted", "{body}");
    assert_eq!(deleted.unwrap(), GenreDeleteOutcome::InUse(1));
}

#[sqlx::test(migrations = "./migrations")]
async fn the_lines_are_edited_on_the_filing_rules(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let holder = seed_title(&pool, "Holder").await;
    exec(&pool, &format!("UPDATE titles SET isbn = '9782723442282' WHERE id = {holder}")).await;
    genre(&pool, "Polar").await;
    let autre = genre(&pool, "Autre").await;
    let id = file_metadata(
        &f,
        title,
        json!({"media_type": "bd", "genre": "Polar", "language": "nl", "isbn": ISBN, "page_count": 62}),
    )
    .await;
    let lines = items(&pool, id).await;
    let line = |field: &str| lines.iter().find(|(_, v)| v["field"] == field).unwrap().0;
    for (field, value, status, copy) in [
        ("genre", "999999", 400, "choisissez un genre dans la liste"),
        ("media_type", "vinyl", 400, "Type de média"),
        ("language", "xy", 400, "un code de langue à deux lettres"),
        ("isbn", "9782070360247", 400, "ISBN"),
        ("isbn", "9782723442282", 400, "Holder"),
        ("page_count", "beaucoup", 400, "un nombre entier entre 1 et 99999"),
        ("genre", &autre.to_string(), 200, "Autre"),
        ("page_count", "64", 200, "64"),
        ("language", "ita", 200, "data-language-code>it</div>"),
    ] {
        let v = version_of(&pool, id).await;
        let (got, body) = f
            .lib
            .post_form(
                &f.agent.app,
                &format!("/proposals/{id}/items/{}", line(field)),
                &format!("version={v}&value={value}"),
            )
            .await;
        assert_eq!(got.as_u16(), status, "{field}={value}: {body}");
        assert!(body.contains(copy), "{field}={value}: {body}");
    }
    let (_, body) = accept(&f, &pool, id).await;
    assert_eq!(decision(&pool, id).await.0, "accepted", "{body}");
    let after = row(&pool, title).await;
    assert_eq!((after.genre_id, after.page_count, after.language.as_str()), (autre, Some(64), "it"));
}

// ─── Story 23-8 — emptying a field ──────────────────────

async fn file_clear(f: &Fx, title: u64, fields: Value, clear: Value) -> u64 {
    file(f, "propose_title_metadata", json!({"title_id": title, "fields": fields, "clear": clear, "sources": ["https://example.org/n"]})).await
}

#[sqlx::test(migrations = "./migrations")]
async fn emptied_fields_are_shown_written_and_stay_empty(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    exec(&pool, &format!("UPDATE titles SET subtitle = 'Faux', description = 'D', publisher = 'P', publication_date = '1987-05-04', dewey_code = '843', page_count = 9 WHERE id = {title}")).await;
    let id = file_clear(
        &f,
        title,
        json!({"publisher": "Casterman"}),
        json!(["page_count", "subtitle", "description", "publication_year", "dewey_code"]),
    )
    .await;
    let lines = items(&pool, id).await;
    let order: Vec<&str> = lines.iter().map(|(_, v)| v["field"].as_str().unwrap()).collect();
    assert_eq!(order, ["subtitle", "description", "publisher", "publication_year", "dewey_code", "page_count"]);

    // The page shows what goes, offers no edit of these lines, but a removal.
    let (_, page) = f.lib.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert_eq!(page.matches("data-clears>sera vidé</div>").count(), 5, "{page}");
    assert!(page.contains("Faux"), "{page}");
    assert_eq!(page.matches("data-edit-slot class").count(), 1, "{page}");
    let v = version_of(&pool, id).await;
    let subtitle = lines[0].0;
    let (status, _) = f.lib.post_form(&f.agent.app, &format!("/proposals/{id}/items/{subtitle}"), &format!("version={v}&value=X")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let dewey = lines[4].0;
    let (status, page) = f.lib.post_form(&f.agent.app, &format!("/proposals/{id}/items/{dewey}/remove"), &format!("version={v}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page.matches("data-clears>").count(), 4, "{page}");
    assert!(page.contains("Dewey : sera vidé") || page.contains("Dewey : « sera vidé »"), "{page}");

    let path = format!("/proposals/{id}/accept-modal?version={}", version_of(&pool, id).await);
    let modal = crate::common::web::body_string(f.lib.send(&f.agent.app, "GET", &path, "", true).await).await;
    assert!(modal.contains("Sous-titre (sera vidé)") && !modal.contains("Éditeur (sera"), "{modal}");
    let (status, body) = accept(&f, &pool, id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let after = stored(&pool, title).await;
    assert_eq!((&after.subtitle, &after.description, after.publication_date, after.page_count), (&None, &None, None, None));
    assert_eq!((after.publisher.as_deref(), after.dewey_code.as_deref()), (Some("Casterman"), Some("843")));
    assert_eq!(
        after.parsed_manually_edited_fields(),
        ["description", "page_count", "publication_date", "publisher", "subtitle"]
    );

    // No source fills them again.
    let metadata = mybibli::metadata::provider::MetadataResult {
        title: Some("T".into()),
        subtitle: Some("Faux".into()),
        description: Some("D".into()),
        publication_date: Some("1987".into()),
        page_count: Some(9),
        ..Default::default()
    };
    mybibli::tasks::metadata_fetch::update_title_from_metadata(&pool, title, &metadata).await.unwrap();
    let refetched = stored(&pool, title).await;
    assert_eq!((refetched.subtitle, refetched.description, refetched.publication_date, refetched.page_count), (None, None, None, None));
}

async fn stored(pool: &DbPool, id: u64) -> mybibli::models::title::TitleModel {
    mybibli::models::title::TitleModel::find_by_id(pool, id).await.unwrap().unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn a_wrong_clear_is_refused_and_a_changed_value_is_kept(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    exec(&pool, &format!("UPDATE titles SET subtitle = 'Faux' WHERE id = {title}")).await;
    for (fields, clear, expected) in [
        (json!({}), json!(["title"]), "`title` cannot be emptied"),
        (json!({}), json!(["isbn"]), "`isbn` cannot be emptied"),
        (json!({}), json!(["publisher"]), "`publisher` is already empty"),
        (json!({"subtitle": "S"}), json!(["subtitle"]), "both in `fields` and in `clear`"),
        (json!({"subtitle": null}), json!([]), "`subtitle` must be a string"),
        (json!({"page_count": 0}), json!(["genre"]), "2 fields were refused"),
        (json!({}), json!([]), "`fields` is empty and `clear` names nothing"),
    ] {
        let msg = f
            .agent
            .err("propose_title_metadata", json!({"title_id": title, "fields": fields, "clear": clear, "sources": ["https://example.org/n"]}))
            .await;
        assert!(msg.contains(expected), "{expected}: {msg}");
    }
    // `fields` may be left out.
    let id = file(&f, "propose_title_metadata", json!({"title_id": title, "clear": ["subtitle"], "sources": ["https://example.org/n"]})).await;
    exec(&pool, &format!("UPDATE titles SET subtitle = 'Juste' WHERE id = {title}")).await;
    let (_, body) = accept(&f, &pool, id).await;
    assert_eq!(decision(&pool, id).await.0, "stale", "{body}");
    assert_eq!(stored(&pool, title).await.subtitle.as_deref(), Some("Juste"));
}
