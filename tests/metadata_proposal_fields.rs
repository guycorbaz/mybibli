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
    sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await.unwrap();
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

/// Returns once a transaction of this test's database waits for a row lock in a
/// statement on `table` (a fixed delay is too short on a busy machine).
async fn waits_for_a_lock_on(pool: &DbPool, table: &str) {
    for _ in 0..100 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.INNODB_TRX t \
             JOIN information_schema.PROCESSLIST p ON p.ID = t.trx_mysql_thread_id \
             WHERE p.DB = DATABASE() AND t.trx_state = 'LOCK WAIT' AND t.trx_query LIKE CONCAT('%', ?, '%')",
        )
        .bind(table)
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting > 0 {
            return;
        }
        // InnoDB refreshes this table only when nobody read it for 100 ms.
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!("no transaction waits for a lock on {table}");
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
    tokio::select! {
        _ = &mut accepting => panic!("the acceptance waits for the credit"),
        () = waits_for_a_lock_on(&pool, "title_contributors") => {}
    }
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
        (json!({}), json!([]), "`fields`, `clear` and `credits` are all empty"),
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

// ─── Story 23-9 — correcting the credits ────────────────

/// The live credits of a title: `name/role`, by id.
async fn credits(pool: &DbPool, title: u64) -> Vec<String> {
    // Two columns, joined here: the collations of the two names may differ, and SQL would then give bytes.
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.name, r.name FROM title_contributors tc \
         JOIN contributors c ON c.id = tc.contributor_id JOIN contributor_roles r ON r.id = tc.role_id \
         WHERE tc.title_id = ? AND tc.deleted_at IS NULL ORDER BY c.name, r.name",
    )
    .bind(title)
    .fetch_all(pool)
    .await
    .unwrap();
    rows.into_iter().map(|(name, role)| format!("{name}/{role}")).collect()
}

async fn file_credits(f: &Fx, title: u64, fields: Value, corrections: Value) -> u64 {
    file(f, "propose_title_metadata", json!({"title_id": title, "fields": fields, "credits": corrections, "sources": ["https://example.org/n"]})).await
}

async fn refetch(pool: &DbPool, title: u64, author: &str) {
    let metadata = mybibli::metadata::provider::MetadataResult {
        title: Some("T".into()),
        authors: vec![author.into()],
        ..Default::default()
    };
    mybibli::tasks::metadata_fetch::update_title_from_metadata(pool, title, &metadata).await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn credits_are_corrected_and_stay_so(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let uderzo = add_contributor(&pool, "Uderzo").await;
    let wrong = add_contributor(&pool, "Wrong").await;
    let c1 = credit(&pool, title, uderzo, "Auteur").await;
    let c2 = credit(&pool, title, wrong, "Auteur").await;

    // `get_title` gives the ids the agent names.
    let read = f.agent.ok("get_title", json!({"id": title})).await;
    assert_eq!(read["contributors"][0]["credit_id"], json!(c1), "{read}");

    let id = file_credits(
        &f,
        title,
        json!({"contributors": [{"name": "Goscinny", "role": "Auteur"}, {"name": "Uderzo", "role": "Illustrateur"}]}),
        json!([{"credit_id": c1, "role": "illustrateur"}, {"credit_id": c2, "remove": true}]),
    )
    .await;
    let lines = items(&pool, id).await;
    assert_eq!(lines.len(), 3);

    // Each correction is a line of its own: removable, not editable.
    let (_, page) = f.lib.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert!(page.contains("Uderzo : Auteur → Illustrateur"), "{page}");
    assert!(page.contains("Retirer Wrong (Auteur)"), "{page}");
    let v = version_of(&pool, id).await;
    let (status, _) =
        f.lib.post_form(&f.agent.app, &format!("/proposals/{id}/items/{}", lines[1].0), &format!("version={v}&value=X")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let path = format!("/proposals/{id}/accept-modal?version={v}");
    let modal = crate::common::web::body_string(f.lib.send(&f.agent.app, "GET", &path, "", true).await).await;
    assert!(modal.contains("Contributeurs (Retirer Wrong (Auteur))"), "{modal}");

    let (status, body) = accept(&f, &pool, id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(credits(&pool, title).await, ["Goscinny/Auteur", "Uderzo/Illustrateur"]);
    // The person's own record stays (D16).
    let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contributors WHERE id IN (?, ?) AND deleted_at IS NULL")
        .bind(uderzo).bind(wrong).fetch_one(&pool).await.unwrap();
    assert_eq!(kept, 2);

    // A download brings no removed credit back, even once it is purged.
    refetch(&pool, title, "Wrong").await;
    exec(&pool, "DELETE FROM title_contributors WHERE deleted_at IS NOT NULL").await;
    refetch(&pool, title, "Uderzo").await;
    refetch(&pool, title, "Wrong").await;
    assert_eq!(credits(&pool, title).await, ["Goscinny/Auteur", "Uderzo/Illustrateur"]);
    // Elsewhere the source's author is still added.
    let other = seed_title(&pool, "O").await;
    refetch(&pool, other, "Wrong").await;
    assert_eq!(credits(&pool, other).await, ["Wrong/Auteur"]);
}

/// A role the contributor already has merges the two credits; two credits
/// of one person may swap; a line may be removed.
#[sqlx::test(migrations = "./migrations")]
async fn a_role_already_held_merges_the_credits(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let uderzo = add_contributor(&pool, "Uderzo").await;
    let author = credit(&pool, title, uderzo, "Auteur").await;
    let artist = credit(&pool, title, uderzo, "Illustrateur").await;
    let id = file_credits(&f, title, json!({}), json!([{"credit_id": author, "role": "Illustrateur"}])).await;
    let (status, body) = accept(&f, &pool, id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(credits(&pool, title).await, ["Uderzo/Illustrateur"]);

    exec(&pool, &format!("UPDATE title_contributors SET deleted_at = NULL WHERE id = {author}")).await;
    let id = file_credits(
        &f,
        title,
        json!({}),
        json!([{"credit_id": author, "role": "Illustrateur"}, {"credit_id": artist, "role": "Auteur"}]),
    )
    .await;
    let (status, body) = accept(&f, &pool, id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(credits(&pool, title).await, ["Uderzo/Auteur", "Uderzo/Illustrateur"]);

    // Two people swap their roles.
    let duo = seed_title(&pool, "Duo").await;
    let goscinny = add_contributor(&pool, "Goscinny").await;
    let drawn = credit(&pool, duo, goscinny, "Illustrateur").await;
    let written = credit(&pool, duo, uderzo, "Auteur").await;
    let swap = json!([{"credit_id": drawn, "role": "Auteur"}, {"credit_id": written, "role": "Illustrateur"}]);
    let id = file_credits(&f, duo, json!({"publisher": "Dargaud"}), swap).await;
    let (status, body) = accept(&f, &pool, id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(credits(&pool, duo).await, ["Goscinny/Auteur", "Uderzo/Illustrateur"]);

    // Removing one line keeps the other; the last one stays.
    let id = file_credits(
        &f,
        title,
        json!({}),
        json!([{"credit_id": author, "remove": true}, {"credit_id": artist, "remove": true}]),
    )
    .await;
    let lines = items(&pool, id).await;
    for (line, expected) in [(lines[0].0, StatusCode::OK), (lines[1].0, StatusCode::CONFLICT)] {
        let v = version_of(&pool, id).await;
        let (status, _) =
            f.lib.post_form(&f.agent.app, &format!("/proposals/{id}/items/{line}/remove"), &format!("version={v}")).await;
        assert_eq!(status, expected);
    }
    accept(&f, &pool, id).await;
    assert_eq!(credits(&pool, title).await.len(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_credit_changed_since_the_filing_outdates_the_proposal(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let elsewhere = seed_title(&pool, "Elsewhere").await;
    let person = add_contributor(&pool, "Hergé").await;
    let twin = add_contributor(&pool, "Herge twin").await;
    let foreign = credit(&pool, elsewhere, person, "Auteur").await;
    let c = credit(&pool, title, person, "Auteur").await;
    for (corrections, expected) in [
        (json!([{"credit_id": foreign, "remove": true}]), "which this title does not have"),
        (json!([{"credit_id": c}]), "either `remove`: true or a new `role`"),
        (json!([{"credit_id": c, "role": "Auteur"}]), "already has this role"),
        (json!([{"credit_id": c, "role": "Nope"}]), "is not a contributor role"),
        (json!([{"credit_id": c, "remove": true}, {"credit_id": c, "role": "Illustrateur"}]), "already named above"),
    ] {
        let msg = f
            .agent
            .err("propose_title_metadata", json!({"title_id": title, "credits": corrections, "sources": ["https://example.org/n"]}))
            .await;
        assert!(msg.contains(expected), "{expected}: {msg}");
    }
    for (change, undo) in [
        (format!("UPDATE title_contributors SET deleted_at = NOW() WHERE id = {c}"), format!("UPDATE title_contributors SET deleted_at = NULL WHERE id = {c}")),
        (format!("UPDATE title_contributors SET contributor_id = {twin} WHERE id = {c}"), format!("UPDATE title_contributors SET contributor_id = {person} WHERE id = {c}")),
        (format!("UPDATE contributors SET deleted_at = NOW() WHERE id = {person}"), format!("UPDATE contributors SET deleted_at = NULL WHERE id = {person}")),
    ] {
        let id = file_credits(&f, title, json!({}), json!([{"credit_id": c, "remove": true}])).await;
        exec(&pool, &change).await;
        let (_, body) = accept(&f, &pool, id).await;
        assert_eq!(decision(&pool, id).await.0, "stale", "{change}: {body}");
        exec(&pool, &undo).await;
        assert_eq!(credits(&pool, title).await, ["Hergé/Auteur"]);
    }
}

/// The new role deleted since the filing; a stored line of another shape is
/// refused (400) and stays pending; a rejection blocks the same correction.
#[sqlx::test(migrations = "./migrations")]
async fn a_correction_goes_through_the_whole_lifecycle(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let person = add_contributor(&pool, "Hergé").await;
    let c = credit(&pool, title, person, "Auteur").await;
    let role_to = |role: &str| json!([{"credit_id": c, "role": role}]);

    exec(&pool, "INSERT INTO contributor_roles (name) VALUES ('Lettreur')").await;
    let id = file_credits(&f, title, json!({}), role_to("Lettreur")).await;
    exec(&pool, "UPDATE contributor_roles SET deleted_at = NOW() WHERE name = 'Lettreur'").await;
    let (_, body) = accept(&f, &pool, id).await;
    assert_eq!(decision(&pool, id).await.0, "stale");
    assert!(body.contains("Lettreur"), "{body}");

    let id = file_credits(&f, title, json!({}), role_to("Illustrateur")).await;
    exec(&pool, &format!("UPDATE proposal_items SET proposed_values = JSON_REMOVE(proposed_values, '$.new_role_id') WHERE proposal_id = {id}")).await;
    let (status, _) = accept(&f, &pool, id).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(decision(&pool, id).await.0, "pending");
    assert_eq!(credits(&pool, title).await, ["Hergé/Auteur"]);

    let v = version_of(&pool, id).await;
    let (status, _) = f.lib.post_form(&f.agent.app, &format!("/proposals/{id}/reject"), &format!("version={v}")).await;
    assert_eq!(status, StatusCode::OK);
    let again = f
        .agent
        .err("propose_title_metadata", json!({"title_id": title, "credits": role_to("Illustrateur"), "sources": ["https://example.org/n"]}))
        .await;
    assert!(again.contains("rejected"), "{again}");
    let history = f.agent.ok("list_my_proposals", json!({"status": "rejected"})).await;
    assert_eq!(history["items"][0]["subject"], json!({"title_id": title, "fields": ["contributors"]}), "{history}");
    assert!(history["items"][0]["resubmittable_from"].is_string(), "{history}");
}

/// Rule #22: correcting one title's credits locks no other title's.
#[sqlx::test(migrations = "./migrations")]
async fn a_correction_does_not_lock_the_credits_of_another_title(pool: DbPool) {
    let f = fx(&pool).await;
    let title = seed_title(&pool, "T").await;
    let neighbour = seed_title(&pool, "N").await;
    let person = add_contributor(&pool, "Hergé").await;
    let c = credit(&pool, title, person, "Auteur").await;
    let next = credit(&pool, neighbour, person, "Auteur").await;
    let id = file_credits(&f, title, json!({}), json!([{"credit_id": c, "role": "Illustrateur"}])).await;
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM title_contributors WHERE id = ? FOR UPDATE").bind(next).fetch_one(&mut *held).await.unwrap();
    let (status, body) =
        tokio::time::timeout(Duration::from_secs(5), accept(&f, &pool, id)).await.expect("no wait");
    assert_eq!(status, StatusCode::OK, "{body}");
    held.rollback().await.unwrap();
    assert_eq!(credits(&pool, title).await, ["Hergé/Illustrateur"]);
}

/// A merge of the corrected contributor (story 23-4) at the same moment:
/// the two may deadlock, each then starts again. Whichever comes first, both
/// answer and nothing is half done.
#[sqlx::test(migrations = "./migrations")]
async fn a_correction_and_a_merge_of_its_contributor_both_finish(pool: DbPool) {
    use mybibli::services::contributor_merge::{MergeOutcome, MergeRequest, Side, merge};
    let f = fx(&pool).await;
    let actor = mybibli::services::cover_consistency::Actor { user_id: f.lib_id, username: "lib".into(), role: "librarian".into() };
    for round in 0..10 {
        let title = seed_title(&pool, "T").await;
        let person = add_contributor(&pool, &format!("Person {round}")).await;
        let kept = add_contributor(&pool, &format!("Kept {round}")).await;
        let c = credit(&pool, title, person, "Auteur").await;
        let id = file_credits(&f, title, json!({}), json!([{"credit_id": c, "role": "Illustrateur"}])).await;
        let request = MergeRequest {
            kept_id: kept,
            kept_version: 1,
            duplicate_id: person,
            duplicate_version: 1,
            name: Side::Kept,
            biography: Side::Kept,
            remember: true,
            proposal: None,
        };
        let ((_, body), merged) = tokio::join!(accept(&f, &pool, id), merge(&pool, request, &actor));
        assert!(matches!(merged.unwrap(), MergeOutcome::Merged(_)), "round {round}");
        let decided = decision(&pool, id).await.0;
        let role = if decided == "accepted" { "Illustrateur" } else { "Auteur" };
        assert!(decided == "accepted" || decided == "stale", "round {round}: {decided} {body}");
        assert_eq!(credits(&pool, title).await, [format!("Kept {round}/{role}")], "round {round}: {decided}");
    }
}
