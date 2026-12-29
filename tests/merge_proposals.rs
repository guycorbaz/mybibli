//! Story 23-11 (#591) — the agent proposes a merge, an administrator decides:
//! filing, the review page, who may decide, and the interleavings of the
//! story file (I1 … I8, Rule #22).

use std::time::Duration;

use axum::http::StatusCode;
use mybibli::db::DbPool;
use serde_json::{Value, json};

use crate::common::mcp::{add_contributor, credit, seed_key, seed_title, soft_delete};
use crate::common::web::Browser;
use crate::proposal_accept_metadata_cover::{Fx, decision, file, file_metadata, fx, version_of};
use crate::title_merge::{pair, title};

const SRC: &str = "https://example.org/notice";
const TITLE_TOOL: &str = "propose_title_merge";
const CONTRIBUTOR_TOOL: &str = "propose_contributor_merge";

async fn exec(pool: &DbPool, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

fn args(kept: u64, duplicate: u64) -> Value {
    json!({"kept_id": kept, "duplicate_id": duplicate, "note": "Same <b>book</b>", "sources": [SRC]})
}

/// The administrator of `fx`, reading English.
async fn admin(f: &Fx, pool: &DbPool) -> Browser {
    exec(pool, "UPDATE users SET preferred_language = 'en'").await;
    Browser::login(&f.agent.app, "am-admin").await
}

/// The value of a hidden field of the page.
fn hidden(html: &str, name: &str) -> String {
    let needle = format!(r#"name="{name}" value=""#);
    let start = html.find(&needle).unwrap_or_else(|| panic!("no {name}")) + needle.len();
    html[start..start + html[start..].find('"').unwrap()].to_string()
}

/// The form of a proposal's page, as its button posts it.
async fn form(f: &Fx, admin: &Browser, id: u64) -> String {
    let (status, html) = admin.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains(r#"id="merge-submit""#), "an administrator has the button");
    let mut fields = vec!["duplicate", "kept_version", "duplicate_version", "proposal", "proposal_version"];
    if html.contains(r#"name="shown""#) {
        fields.push("shown");
    }
    fields.iter().map(|n| format!("{n}={}", hidden(&html, n))).collect::<Vec<_>>().join("&")
}

async fn deleted(pool: &DbPool, table: &str, id: u64) -> bool {
    sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!("SELECT CAST(deleted_at IS NOT NULL AS SIGNED) FROM {table} WHERE id = ?")))
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
        == 1
}

#[sqlx::test(migrations = "./migrations")]
async fn filing_refuses_what_the_merge_pages_refuse(pool: DbPool) {
    let f = fx(&pool).await;
    let kept = title(&pool, "A", "book", Some("9782070360246"), None).await;
    let other_isbn = title(&pool, "A", "book", Some("9780134685991"), None).await;
    let film = title(&pool, "A", "dvd", None, None).await;
    let gone = title(&pool, "A", "book", None, None).await;
    soft_delete(&pool, "titles", gone).await;
    for (duplicate, why) in [(other_isbn, "different ISBN"), (film, "media types"), (gone, "deleted"), (kept, "same record")] {
        let refusal = f.agent.err(TITLE_TOOL, args(kept, duplicate)).await;
        assert!(refusal.contains(why), "{why}: {refusal}");
    }
    let person = add_contributor(&pool, "Seron").await;
    let refusal = f.agent.err(CONTRIBUTOR_TOOL, args(person, 99_999)).await;
    assert!(refusal.contains("search_contributors"), "{refusal}");
    let mut unsourced = args(kept, other_isbn);
    unsourced["sources"] = json!([]);
    f.agent.err(TITLE_TOOL, unsourced).await;
    let filed: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposals").fetch_one(&pool).await.unwrap();
    assert_eq!(filed, 0);
}

/// One pending proposal per pair, whichever is kept; a rejection blocks both
/// directions; two titles and two contributors with the same ids do not meet.
#[sqlx::test(migrations = "./migrations")]
async fn a_pair_is_the_same_in_both_directions(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let (a, b, c) = (seed_title(&pool, "A").await, seed_title(&pool, "B").await, seed_title(&pool, "C").await);
    let id = file(&f, TITLE_TOOL, args(a, b)).await;
    for (kept, duplicate) in [(a, b), (b, a)] {
        let refusal = f.agent.err(TITLE_TOOL, args(kept, duplicate)).await;
        assert!(refusal.contains(&format!("Proposal {id}")), "{refusal}");
    }
    file(&f, TITLE_TOOL, args(a, c)).await;
    let (x, y) = (add_contributor(&pool, "X").await, add_contributor(&pool, "Y").await);
    file(&f, CONTRIBUTOR_TOOL, args(x, y)).await;

    let body = format!("version={}&reason=two+editions", version_of(&pool, id).await);
    let (status, html) = boss.post_form(&f.agent.app, &format!("/proposals/{id}/reject"), &body).await;
    assert_eq!(status, StatusCode::OK, "{html}");
    for (kept, duplicate) in [(a, b), (b, a)] {
        let refusal = f.agent.err(TITLE_TOOL, args(kept, duplicate)).await;
        assert!(refusal.contains("rejected"), "{refusal}");
    }
    let history = f.agent.ok("list_my_proposals", json!({"kind": "merge", "status": "rejected"})).await;
    assert_eq!(history["items"][0]["subject"], json!({"kept_title_id": a, "duplicate_title_id": b}), "{history}");
}

/// D7 — a librarian reads both records and the reason, without a choice or a
/// button, and the server refuses every decision; an administrator has both.
#[sqlx::test(migrations = "./migrations")]
async fn a_librarian_reads_and_decides_nothing(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let (kept, duplicate) = pair(&pool).await;
    let id = file(&f, TITLE_TOOL, args(kept, duplicate)).await;
    let (version, page) = (version_of(&pool, id).await, format!("/proposals/{id}"));
    let item: u64 = sqlx::query_scalar("SELECT MIN(id) FROM proposal_items").fetch_one(&pool).await.unwrap();

    let (status, html) = f.lib.get(&f.agent.app, &page).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("only an administrator can accept or reject this proposal"), "{html}");
    assert!(html.contains("9782070360246") && html.contains("Other Author"), "both records are shown");
    assert!(html.contains("Same &#60;b&#62;book&#60;/b&#62;"), "the note, escaped");
    for absent in ["merge-submit", r#"type="radio""#, "proposal-reject-button", "proposal-accept-button", "data-remove-line"] {
        assert!(!html.contains(absent), "{absent}");
    }
    let shown = form(&f, &boss, id).await;
    for (path, body) in [
        (format!("{page}/accept"), format!("version={version}")),
        (format!("{page}/reject"), format!("version={version}")),
        (format!("{page}/items/{item}"), format!("version={version}")),
        (format!("{page}/items/{item}/remove"), format!("version={version}")),
        (format!("/title/{kept}/merge"), shown),
    ] {
        let (status, body) = f.lib.post_form(&f.agent.app, &path, &body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
    }
    for modal in ["accept-modal", "reject-modal", &format!("items/{item}/remove-modal")] {
        let answer = f.lib.send(&f.agent.app, "GET", &format!("{page}/{modal}?version={version}"), "", true).await;
        assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{modal}");
    }
    assert_eq!(decision(&pool, id).await.0, "pending");

    let (_, html) = boss.get(&f.agent.app, &page).await;
    assert!(html.contains("proposal-reject-button") && !html.contains("only an administrator"));
    assert!(!html.contains("proposal-accept-button") && !html.contains("data-remove-line"));
    // The list names both, for a librarian too.
    let (_, list) = f.lib.get(&f.agent.app, "/proposals").await;
    assert!(list.contains(&format!("(#{duplicate}) → ")) && list.contains("Duplicate to merge"), "{list}");
    // Never accepted without its comparison, even by an administrator.
    let (status, _) = boss.post_form(&f.agent.app, &format!("{page}/accept"), &format!("version={version}")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(decision(&pool, id).await.0, "pending");
}

/// The merge of 23-6 with the choices of the page, and the decision with it.
#[sqlx::test(migrations = "./migrations")]
async fn accepting_merges_two_titles_with_the_choices(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let (kept, duplicate) = pair(&pool).await;
    let id = file(&f, TITLE_TOOL, args(kept, duplicate)).await;
    let other = file_metadata(&f, duplicate, json!({"subtitle": "S"})).await;
    let form = format!("{}&title=duplicate&publisher=kept", form(&f, &boss, id).await);

    let path = format!("/title/{kept}/merge");
    let answer = boss.send(&f.agent.app, "GET", &format!("{path}/modal?{form}"), "", true).await;
    let modal = crate::common::web::body_string(answer).await;
    assert_eq!(hidden(&modal, "proposal"), id.to_string(), "{modal}");

    let bad = form.replace(&format!("&proposal={id}"), "&proposal=x");
    assert_eq!(boss.post_form(&f.agent.app, &path, &bad).await.0, StatusCode::BAD_REQUEST);

    let (status, html) = boss.post_form(&f.agent.app, &path, &form).await;
    assert_eq!(status, StatusCode::OK, "{html}");
    let boss_id: i64 = sqlx::query_scalar("SELECT CAST(id AS SIGNED) FROM users WHERE username = 'am-admin'").fetch_one(&pool).await.unwrap();
    assert_eq!(decision(&pool, id).await, ("accepted".to_string(), Some(boss_id)));
    assert_eq!(decision(&pool, other).await.0, "stale", "the absorbed title's other proposal");
    assert!(deleted(&pool, "titles", duplicate).await);
    let name: String = sqlx::query_scalar("SELECT title FROM titles WHERE id = ?").bind(kept).fetch_one(&pool).await.unwrap();
    assert_eq!(name, "Le phare");
    // The decided proposal still names both.
    let (_, html) = boss.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert!(html.contains("no longer in the catalog") && !html.contains("merge-submit"), "{html}");
    // Once more: already decided.
    assert_eq!(boss.post_form(&f.agent.app, &path, &form).await.0, StatusCode::CONFLICT);
}

/// Contributors: the merge of 23-4; the absorbed one's other pending merges
/// are outdated (D13), those of others are not.
#[sqlx::test(migrations = "./migrations")]
async fn accepting_merges_two_contributors(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let kept = add_contributor(&pool, "Seron").await;
    let duplicate = add_contributor(&pool, "Pierre Seron").await;
    let third = add_contributor(&pool, "Third").await;
    let fourth = add_contributor(&pool, "Fourth").await;
    let t = seed_title(&pool, "Les petits hommes").await;
    credit(&pool, t, duplicate, "Auteur").await;
    let id = file(&f, CONTRIBUTOR_TOOL, args(kept, duplicate)).await;
    let outdated = file(&f, CONTRIBUTOR_TOOL, args(third, duplicate)).await;
    let untouched = file(&f, CONTRIBUTOR_TOOL, args(third, fourth)).await;

    let (_, html) = f.lib.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert!(html.contains("Pierre Seron") && !html.contains("merge-submit") && !html.contains("merge-remember"), "{html}");
    let form = format!("{}&name=duplicate&remember=1", form(&f, &boss, id).await);
    let path = format!("/contributor/{kept}/merge");
    let answer = boss.send(&f.agent.app, "GET", &format!("{path}/modal?{form}"), "", true).await;
    assert_eq!(hidden(&crate::common::web::body_string(answer).await, "proposal"), id.to_string());
    let (status, html) = boss.post_form(&f.agent.app, &path, &form).await;
    assert_eq!(status, StatusCode::OK, "{html}");
    let name: String = sqlx::query_scalar("SELECT name FROM contributors WHERE id = ?").bind(kept).fetch_one(&pool).await.unwrap();
    assert_eq!(name, "Pierre Seron");
    let credited: u64 = sqlx::query_scalar("SELECT contributor_id FROM title_contributors WHERE title_id = ? AND deleted_at IS NULL").bind(t).fetch_one(&pool).await.unwrap();
    assert_eq!(credited, kept);
    assert_eq!(decision(&pool, id).await.0, "accepted");
    assert_eq!(decision(&pool, outdated).await.0, "stale");
    assert_eq!(decision(&pool, untouched).await.0, "pending");
}

async fn status_and_button(f: &Fx, who: &Browser, id: u64) -> (String, bool) {
    let (status, html) = who.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    let start = html.find("data-proposal-status=\"").unwrap() + 22;
    (html[start..start + html[start..].find('"').unwrap()].to_string(), html.contains("merge-submit"))
}

/// I1 — a record changed or gone after the page was shown: nothing is merged
/// and the proposal is outdated at once; changed or gone before, its page
/// already says so, whoever opens it.
#[sqlx::test(migrations = "./migrations")]
async fn a_record_changed_since_the_filing_outdates_the_proposal(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    for (tool, table, page) in [(TITLE_TOOL, "titles", "title"), (CONTRIBUTOR_TOOL, "contributors", "contributor")] {
        for (round, change) in ["version = version + 1", "deleted_at = NOW()"].into_iter().enumerate() {
            for before_the_page in [false, true] {
                let mut ids = Vec::new();
                for name in ["Kept", "Duplicate"] {
                    let name = format!("{name} {round} {before_the_page}");
                    ids.push(if table == "titles" { seed_title(&pool, &name).await } else { add_contributor(&pool, &name).await });
                }
                let case = format!("{table} {change} {before_the_page}");
                let id = file(&f, tool, args(ids[0], ids[1])).await;
                let change = format!("UPDATE {table} SET {change} WHERE id = {}", ids[1]);
                if before_the_page {
                    exec(&pool, &change).await;
                    assert_eq!(status_and_button(&f, &f.lib, id).await, ("stale".to_string(), false), "{case}");
                } else {
                    let shown = form(&f, &boss, id).await;
                    exec(&pool, &change).await;
                    let (status, body) = boss.post_form(&f.agent.app, &format!("/{page}/{}/merge", ids[0]), &shown).await;
                    assert_eq!(status, StatusCode::CONFLICT, "{case}: {body}");
                }
                assert_eq!(decision(&pool, id).await, ("stale".to_string(), None), "{case}");
                assert_eq!(status_and_button(&f, &boss, id).await, ("stale".to_string(), false), "{case}");
                let merged: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_audit").fetch_one(&pool).await.unwrap();
                assert_eq!(merged, 0, "{case}");
            }
        }
    }
}

/// I2 — a refusal at the end of the merge (the name belongs to a third
/// contributor) leaves the proposal pending; I3 — a proposal about another
/// pair is not accepted by this merge.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_that_does_not_happen_decides_nothing(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let (a, b, c) = (seed_title(&pool, "A").await, seed_title(&pool, "B").await, seed_title(&pool, "C").await);
    let id = file(&f, TITLE_TOOL, args(a, b)).await;
    let shown = form(&f, &boss, id).await;
    let other = shown.replace(&format!("duplicate={b}&"), &format!("duplicate={c}&"));
    assert_eq!(boss.post_form(&f.agent.app, &format!("/title/{a}/merge"), &other).await.0, StatusCode::CONFLICT);
    // The other way round is not the pair the page showed either.
    let reversed = shown.replace(&format!("duplicate={b}&"), &format!("duplicate={a}&"));
    assert_eq!(boss.post_form(&f.agent.app, &format!("/title/{b}/merge"), &reversed).await.0, StatusCode::CONFLICT);
    assert_eq!(decision(&pool, id).await.0, "pending");
    assert!(!deleted(&pool, "titles", c).await && !deleted(&pool, "titles", b).await);

    // Two live homonyms from before the unique names: the duplicate's name
    // is also the third's.
    let (x, y) = (add_contributor(&pool, "X").await, add_contributor(&pool, "Y").await);
    let z = add_contributor(&pool, "Z").await;
    exec(&pool, &format!("UPDATE contributors SET name = 'Y', legacy_duplicate_slot = id WHERE id = {z}")).await;
    exec(&pool, &format!("UPDATE contributors SET legacy_duplicate_slot = {y} WHERE id = {y}")).await;
    exec(&pool, &format!("UPDATE contributors SET legacy_duplicate_slot = 0 WHERE id = {z}")).await;
    let id = file(&f, CONTRIBUTOR_TOOL, args(x, y)).await;
    let shown = format!("{}&name=duplicate", form(&f, &boss, id).await);
    let (status, body) = boss.post_form(&f.agent.app, &format!("/contributor/{x}/merge"), &shown).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(decision(&pool, id).await.0, "pending");
    assert!(!deleted(&pool, "contributors", y).await);
}

/// I4 — merged by hand from the title's page while a proposal is pending.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_by_hand_outdates_the_proposal(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let (kept, duplicate) = pair(&pool).await;
    let id = file(&f, TITLE_TOOL, args(kept, duplicate)).await;
    let by_hand: String =
        form(&f, &boss, id).await.split('&').filter(|p| !p.starts_with("proposal")).collect::<Vec<_>>().join("&");
    let (status, html) = boss.post_form(&f.agent.app, &format!("/title/{kept}/merge"), &by_hand).await;
    assert_eq!(status, StatusCode::OK, "{html}");
    assert_eq!(decision(&pool, id).await.0, "stale");
    let (status, html) = boss.get(&f.agent.app, &format!("/proposals/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!html.contains("merge-submit"), "{html}");
}

/// I5 — two administrators accept at once: one merge, one refusal.
/// I6 — one accepts, one rejects: either a merge or a rejection, never both.
#[sqlx::test(migrations = "./migrations")]
async fn two_decisions_at_once_give_one(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    for round in 0..6 {
        let (kept, duplicate) = (seed_title(&pool, "K").await, seed_title(&pool, "D").await);
        let id = file(&f, TITLE_TOOL, args(kept, duplicate)).await;
        let (shown, path) = (form(&f, &boss, id).await, format!("/title/{kept}/merge"));
        if round % 2 == 0 {
            let (a, b) = tokio::join!(boss.post_form(&f.agent.app, &path, &shown), boss.post_form(&f.agent.app, &path, &shown));
            let mut statuses = [a.0, b.0];
            statuses.sort();
            assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT], "round {round}");
            assert_eq!(decision(&pool, id).await.0, "accepted");
        } else {
            let (reject, body) = (format!("/proposals/{id}/reject"), format!("version={}", version_of(&pool, id).await));
            let (merged, rejected) =
                tokio::join!(boss.post_form(&f.agent.app, &path, &shown), boss.post_form(&f.agent.app, &reject, &body));
            assert_ne!(merged.0 == StatusCode::OK, rejected.0 == StatusCode::OK, "round {round}: {} {}", merged.0, rejected.0);
            let expected = if merged.0 == StatusCode::OK { "accepted" } else { "rejected" };
            assert_eq!(decision(&pool, id).await.0, expected);
            assert_eq!(deleted(&pool, "titles", duplicate).await, merged.0 == StatusCode::OK);
        }
    }
}

/// I7 — the merge of a proposal and the acceptance of another one on the same
/// title both end, whatever the order.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_and_another_acceptance_on_the_title_both_end(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    for round in 0..6 {
        let (kept, duplicate) = (seed_title(&pool, "K").await, seed_title(&pool, "D").await);
        let id = file(&f, TITLE_TOOL, args(kept, duplicate)).await;
        let other = file_metadata(&f, duplicate, json!({"subtitle": "S"})).await;
        let (shown, path) = (form(&f, &boss, id).await, format!("/title/{kept}/merge"));
        let (accept, body) = (format!("/proposals/{other}/accept"), format!("version={}", version_of(&pool, other).await));
        let (merged, _) =
            tokio::join!(boss.post_form(&f.agent.app, &path, &shown), boss.post_form(&f.agent.app, &accept, &body));
        let (merge, metadata) = (decision(&pool, id).await.0, decision(&pool, other).await.0);
        // Accepted first, the correction changes the duplicate: the merge is outdated.
        let expected = if merged.0 == StatusCode::OK { ("accepted", "stale") } else { ("stale", "accepted") };
        assert_eq!((merge.as_str(), metadata.as_str()), expected, "round {round}: {}", merged.1);
    }
}

/// I8 (Rule #22) — neither the acceptance of a merge nor the filing of one
/// waits for a proposal on other records.
#[sqlx::test(migrations = "./migrations")]
async fn a_merge_does_not_lock_proposals_of_another_pair(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let mut ids = Vec::new();
    for name in ["A", "B", "C", "D", "E", "F", "G", "H"] {
        ids.push(seed_title(&pool, name).await);
    }
    // The held one lies between the two others.
    let id = file(&f, TITLE_TOOL, args(ids[0], ids[5])).await;
    let held = file(&f, TITLE_TOOL, args(ids[2], ids[3])).await;
    // Not the newest: reading the newest one's items also locks the gap a new
    // proposal is written in, and a filing waits for that short transaction.
    file(&f, TITLE_TOOL, args(ids[6], ids[7])).await;
    let mut other = pool.begin().await.unwrap();
    for sql in [
        format!("SELECT id FROM proposals WHERE id = {held} FOR UPDATE"),
        format!("SELECT id FROM proposal_items WHERE proposal_id = {held} FOR UPDATE"),
        format!("SELECT id FROM titles WHERE id = {} FOR UPDATE", ids[2]),
        format!("SELECT id FROM titles WHERE id = {} FOR UPDATE", ids[3]),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).fetch_all(&mut *other).await.unwrap();
    }
    let wait = Duration::from_secs(5);
    tokio::time::timeout(wait, file(&f, TITLE_TOOL, args(ids[1], ids[4]))).await.expect("the filing waits for another pair");
    let shown = form(&f, &boss, id).await;
    let (status, html) = tokio::time::timeout(wait, boss.post_form(&f.agent.app, &format!("/title/{}/merge", ids[0]), &shown))
        .await
        .expect("the merge waits for another pair");
    assert_eq!(status, StatusCode::OK, "{html}");
    other.rollback().await.unwrap();
}

/// I9 — the page is opened while a decision on the same record updates this
/// proposal's items: the page tries again after the deadlock and shows the
/// proposal outdated.
#[sqlx::test(migrations = "./migrations")]
async fn a_page_opened_during_a_decision_on_the_record_shows_it_outdated(pool: DbPool) {
    let f = fx(&pool).await;
    let boss = admin(&f, &pool).await;
    let (kept, duplicate) = (seed_title(&pool, "A").await, seed_title(&pool, "B").await);
    let id = file(&f, TITLE_TOOL, args(kept, duplicate)).await;
    let mut decision_tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE titles SET version = version + 1 WHERE id = ?").bind(duplicate).execute(&mut *decision_tx).await.unwrap();
    // More rows written than the page: the page is the one MariaDB stops.
    for n in 0..30 {
        sqlx::query("INSERT INTO contributors (name) VALUES (?)").bind(format!("Weight {n}")).execute(&mut *decision_tx).await.unwrap();
    }
    let (seen, ()) = tokio::join!(status_and_button(&f, &boss, id), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        sqlx::query("UPDATE proposal_items SET updated_at = updated_at + INTERVAL 1 SECOND WHERE proposal_id = ?")
            .bind(id)
            .execute(&mut *decision_tx)
            .await
            .unwrap();
        decision_tx.commit().await.unwrap();
    });
    assert_eq!(seen, ("stale".to_string(), false));
}

/// A read key files nothing.
#[sqlx::test(migrations = "./migrations")]
async fn a_read_key_proposes_no_merge(pool: DbPool) {
    let f = fx(&pool).await;
    let (a, b) = (seed_title(&pool, "A").await, seed_title(&pool, "B").await);
    let key = seed_key(&pool, mybibli::models::api_key::ApiKeyScope::Read).await;
    let call = crate::common::mcp::Call::new(&key, crate::common::mcp::legacy_call(TITLE_TOOL, args(a, b)))
        .version(crate::common::mcp::V_LEGACY);
    assert_eq!(crate::common::mcp::send(&f.agent.app, call).await.0, StatusCode::FORBIDDEN);
    let filed: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposals").fetch_one(&pool).await.unwrap();
    assert_eq!(filed, 0);
}
