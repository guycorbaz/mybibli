//! Story 23-5 (#591) — the comparison of two titles: who sees it, what it
//! shows, what it refuses, and that it writes nothing.

use axum::http::StatusCode;
use mybibli::db::DbPool;
use mybibli::services::title_merge::{Refusal, compare};

use crate::common::state::state_with_pool;
use crate::common::web::{Browser, seed_admin, seed_librarian};

pub(crate) async fn insert(pool: &DbPool, sql: &str) -> u64 {
    sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await.unwrap_or_else(|e| panic!("{sql}: {e}")).last_insert_id()
}

pub(crate) async fn title(pool: &DbPool, name: &str, media_type: &str, isbn: Option<&str>, publisher: Option<&str>) -> u64 {
    sqlx::query(
        "INSERT INTO titles (title, media_type, isbn, publisher, genre_id) \
         VALUES (?, ?, ?, ?, (SELECT MIN(id) FROM genres WHERE deleted_at IS NULL))",
    )
    .bind(name)
    .bind(media_type)
    .bind(isbn)
    .bind(publisher)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

async fn credit(pool: &DbPool, title: u64, name: &str) {
    sqlx::query("INSERT IGNORE INTO contributors (name) VALUES (?)").bind(name).execute(pool).await.unwrap();
    sqlx::query(
        "INSERT INTO title_contributors (title_id, contributor_id, role_id) \
         SELECT ?, c.id, (SELECT MIN(id) FROM contributor_roles) FROM contributors c WHERE c.name = ?",
    )
    .bind(title)
    .bind(name)
    .execute(pool)
    .await
    .unwrap();
}

/// A kept title and its duplicate, which holds a loaned volume, a removed
/// one, two series places (one in a series of the kept title) and two labels
/// (one the kept title has).
pub(crate) async fn pair(pool: &DbPool) -> (u64, u64) {
    let kept = title(pool, "Le <Phare>", "book", None, Some("Dupuis")).await;
    let duplicate = title(pool, "Le phare", "bd", Some("9782070360246"), None).await;
    credit(pool, kept, "Kept Author").await;
    credit(pool, duplicate, "Other Author").await;
    let volume = insert(pool, &format!("INSERT INTO volumes (title_id, label) VALUES ({duplicate}, 'V7001')")).await;
    insert(pool, &format!("INSERT INTO volumes (title_id, label, deleted_at) VALUES ({duplicate}, 'V7002', NOW())")).await;
    let borrower = insert(pool, "INSERT INTO borrowers (name) VALUES ('Alice')").await;
    insert(pool, &format!("INSERT INTO loans (volume_id, borrower_id) VALUES ({volume}, {borrower})")).await;
    for (series, titles) in [("Shared series", vec![kept, duplicate]), ("Moving series", vec![duplicate])] {
        let id = insert(pool, &format!("INSERT INTO series (name) VALUES ('{series}')")).await;
        for (i, t) in titles.iter().enumerate() {
            insert(
                pool,
                &format!("INSERT INTO title_series (title_id, series_id, position_number) VALUES ({t}, {id}, {})", i + 3),
            )
            .await;
        }
    }
    for (label, titles) in [("Shared label", vec![kept, duplicate]), ("Moving label", vec![duplicate])] {
        let id = insert(pool, &format!("INSERT INTO labels (name) VALUES ('{label}')")).await;
        for t in titles {
            insert(pool, &format!("INSERT INTO title_labels (title_id, label_id) VALUES ({t}, {id})")).await;
        }
    }
    (kept, duplicate)
}

#[sqlx::test(migrations = "./migrations")]
async fn the_comparison_lists_what_moves(pool: DbPool) {
    let (kept, duplicate) = pair(&pool).await;
    let c = compare(&pool, kept, duplicate).await.unwrap().unwrap();
    assert_eq!(c.refusal, None);
    assert_eq!(c.volumes.len(), 1, "a volume in the Trash is not listed");
    assert_eq!((c.volumes[0].label.as_str(), c.volumes[0].borrower.as_deref()), ("V7001", Some("Alice")));
    assert_eq!(c.series.iter().map(|s| s.series_name.as_str()).collect::<Vec<_>>(), ["Moving series"]);
    assert_eq!(c.labels, ["Moving label"]);
    assert!(!c.same_contributors() && c.both_contributors());

    credit(&pool, duplicate, "Kept Author").await;
    let c = compare(&pool, kept, duplicate).await.unwrap().unwrap();
    assert!(!c.same_contributors() && !c.both_contributors(), "the duplicate's list holds the other");
    credit(&pool, kept, "Other Author").await;
    assert!(compare(&pool, kept, duplicate).await.unwrap().unwrap().same_contributors(), "whatever the order");

    let film = title(&pool, "Le phare", "dvd", None, None).await;
    assert_eq!(compare(&pool, kept, film).await.unwrap().unwrap().refusal, Some(Refusal::Media));
    assert!(compare(&pool, kept, kept).await.unwrap().is_none());
    sqlx::query("UPDATE titles SET deleted_at = NOW() WHERE id = ?").bind(film).execute(&pool).await.unwrap();
    assert!(compare(&pool, kept, film).await.unwrap().is_none(), "a title in the Trash is not compared");
}

/// The attribute text of the radio button with this id.
fn radio<'a>(html: &'a str, id: &str) -> &'a str {
    let start = html.find(&format!(r#"id="{id}""#)).unwrap_or_else(|| panic!("no {id}"));
    &html[start..start + html[start..].find('>').unwrap()]
}

#[sqlx::test(migrations = "./migrations")]
async fn an_administrator_compares_and_nothing_is_written(pool: DbPool) {
    seed_admin(&pool, "tm_admin").await;
    seed_librarian(&pool, "tm_librarian").await;
    sqlx::query("UPDATE users SET preferred_language = 'en'").execute(&pool).await.unwrap();
    let (kept, duplicate) = pair(&pool).await;
    let other = title(&pool, "Le phare", "book", Some("9780134685991"), None).await;
    let film = title(&pool, "Le phare", "dvd", None, None).await;
    let router = mybibli::routes::build_router(state_with_pool(pool.clone()));
    let page = format!("/title/{kept}");
    let snapshot = || async {
        sqlx::query_as::<_, (u64, i32, bool)>("SELECT id, version, deleted_at IS NULL FROM titles ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap()
    };
    let before = snapshot().await;

    let librarian = Browser::login(&router, "tm_librarian").await;
    assert!(!librarian.get(&router, &page).await.1.contains("title-merge"));
    for path in [format!("{page}/merge"), format!("{page}/merge?duplicate={duplicate}"), format!("{page}/merge/search?q=phare")] {
        assert_eq!(librarian.get(&router, &path).await.0, StatusCode::FORBIDDEN, "{path}");
    }

    let admin = Browser::login(&router, "tm_admin").await;
    assert!(admin.get(&router, &page).await.1.contains(r#"id="title-merge""#));

    // By name, ISBN (any form) and number; never the kept title.
    for (q, expected) in [
        ("phare", vec![duplicate, other, film]),
        ("2-07-036024-5", vec![duplicate]),
        (&format!("%23{film}"), vec![film]),
        (&format!("%23{kept}"), vec![]),
        ("p", vec![]),
    ] {
        let (_, body) = admin.get(&router, &format!("{page}/merge/search?q={q}")).await;
        let found: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();
        let ids: Vec<u64> = found.iter().map(|f| f["id"].as_u64().unwrap()).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(sorted, expected, "{q}: {body}");
        assert!(found.iter().zip(&ids).all(|(f, id)| f["name"].as_str().unwrap().ends_with(&format!("#{id}"))));
    }

    for wrong in [kept.to_string(), "999999".into(), String::new(), "x".into()] {
        let (status, html) = admin.get(&router, &format!("{page}/merge?duplicate={wrong}")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("Choose a title from the list.") && html.contains("aria-invalid"), "{wrong}");
    }

    let (_, html) = admin.get(&router, &format!("{page}/merge?duplicate={duplicate}")).await;
    // D2: the kept value, or the duplicate's when the kept one is empty.
    for (id, checked) in [
        ("merge-title-kept", true),
        ("merge-title-duplicate", false),
        ("merge-media_type-kept", true),
        ("merge-isbn-kept", false),
        ("merge-isbn-duplicate", true),
        ("merge-publisher-kept", true),
        ("merge-contributors-kept", true),
        ("merge-contributors-both", false),
    ] {
        assert_eq!(radio(&html, id).contains("checked"), checked, "{id}");
    }
    assert!(!html.contains(r#"id="merge-genre-kept""#), "equal on both sides: no choice");
    assert!(!html.contains(r#"id="merge-row-subtitle""#), "empty on both sides: no line");
    assert!(!html.contains(r#"id="merge-series-kept""#) && html.contains(r#"id="merge-row-series""#));
    assert!(html.contains("Le &#60;Phare&#62;") || html.contains("Le &lt;Phare&gt;"));
    let moving = &html[html.find(r#"id="merge-moving""#).unwrap()..];
    assert!(moving.contains("V7001 — On loan to Alice"));
    assert!(moving.contains("Moving series") && moving.contains("Moving label"));
    assert!(!moving.contains("Shared") && !moving.contains("V7002"));
    assert!(html.contains(r#"id="merge-submit""#));

    // Refused pairs: the reason, and nothing to choose.
    sqlx::query("UPDATE titles SET isbn = '9782070612758' WHERE id = ?").bind(kept).execute(&pool).await.unwrap();
    for (id, reason) in [
        (other, "their ISBN differ, so they are different editions"),
        (film, "one is “Book”, the other “DVD”"),
    ] {
        let (_, html) = admin.get(&router, &format!("{page}/merge?duplicate={id}")).await;
        assert!(html.contains(reason), "{reason}");
        assert!(!html.contains(r#"type="radio""#) && !html.contains("merge-choose") && !html.contains("merge-moving"));
    }
    assert_eq!(snapshot().await, before);
}
