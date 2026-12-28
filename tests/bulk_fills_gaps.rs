//! #851 — a background lookup (bulk actions, retry queue) names a title
//! still called by its code; on any other title it only fills what is empty.

use crate::common;

use std::sync::Arc;

use async_trait::async_trait;
use mybibli::db::DbPool;
use mybibli::metadata::provider::{MetadataError, MetadataProvider, MetadataResult};
use mybibli::metadata::registry::ProviderRegistry;
use mybibli::models::media_type::{CodeType, MediaType};
use mybibli::models::title::TitleModel;
use mybibli::tasks::metadata_fetch::{FetchOutcome, fetch_metadata_chain_outcome};

const ISBN: &str = "9799999985101";

struct Library;

#[async_trait]
impl MetadataProvider for Library {
    fn name(&self) -> &str {
        "bnf"
    }
    fn supports_media_type(&self, _media_type: &MediaType) -> bool {
        true
    }
    async fn lookup_by_isbn(&self, _isbn: &str) -> Result<Option<MetadataResult>, MetadataError> {
        Ok(Some(MetadataResult {
            title: Some("Library title".to_string()),
            subtitle: Some("Library subtitle".to_string()),
            publisher: Some("Library publisher".to_string()),
            language: Some("de".to_string()),
            page_count: Some(100),
            collection_title: Some("Library collection".to_string()),
            authors: vec!["Library Author".to_string()],
            // Unreachable on purpose: the download fails fast.
            cover_url: Some("http://127.0.0.1:1/cover.jpg".to_string()),
            ..MetadataResult::default()
        }))
    }
}

/// What both bulk actions run for each title.
async fn look_up(pool: &DbPool, id: u64) -> FetchOutcome {
    let mut registry = ProviderRegistry::new();
    registry.register(Box::new(Library));
    let state = common::mcp::state_with_pool(pool.clone());
    fetch_metadata_chain_outcome(
        pool.clone(),
        id,
        ISBN.to_string(),
        CodeType::Isbn,
        MediaType::Book,
        Arc::new(registry),
        5,
        state.metadata_chain_provider_timeouts(),
        state.cover_client.clone(),
        // No such folder: no cover file is ever found.
        std::env::temp_dir().join("mybibli-test-no-covers"),
        true,
    )
    .await
}

async fn add(pool: &DbPool, title: &str, publisher: Option<&str>, cover: Option<&str>) -> u64 {
    sqlx::query(
        "INSERT INTO titles (title, language, media_type, genre_id, isbn, publisher, cover_image_url) \
         VALUES (?, 'fr', 'book', 1, ?, ?, ?)",
    )
    .bind(title)
    .bind(ISBN)
    .bind(publisher)
    .bind(cover)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id()
}

async fn read(pool: &DbPool, id: u64) -> TitleModel {
    TitleModel::find_by_id(pool, id).await.unwrap().unwrap()
}

async fn credits(pool: &DbPool, id: u64) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT c.name FROM title_contributors tc JOIN contributors c ON c.id = tc.contributor_id \
         WHERE tc.title_id = ? AND tc.deleted_at IS NULL ORDER BY c.name",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn a_title_typed_by_hand_keeps_its_values(pool: DbPool) {
    // As "New title" writes it: no field is marked as edited.
    let id = add(&pool, "Mon titre", Some("Mon éditeur"), Some("https://example.org/mine.jpg")).await;
    let author = sqlx::query("INSERT INTO contributors (name) VALUES ('Mon Auteur')")
        .execute(&pool)
        .await
        .unwrap()
        .last_insert_id();
    sqlx::query(
        "INSERT INTO title_contributors (title_id, contributor_id, role_id) \
         SELECT ?, ?, id FROM contributor_roles WHERE is_primary LIMIT 1",
    )
    .bind(id)
    .bind(author)
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(look_up(&pool, id).await, FetchOutcome::CoverKept);

    let title = read(&pool, id).await;
    assert_eq!(title.title, "Mon titre");
    assert_eq!(title.language, "fr");
    assert_eq!(title.publisher.as_deref(), Some("Mon éditeur"));
    assert_eq!(title.cover_image_url.as_deref(), Some("https://example.org/mine.jpg"), "the cover stays");
    assert_eq!(credits(&pool, id).await, ["Mon Auteur"]);
    // The empty fields are filled.
    assert_eq!(title.subtitle.as_deref(), Some("Library subtitle"));
    assert_eq!(title.page_count, Some(100));
    assert_eq!(title.collection_title.as_deref(), Some("Library collection"));

    // A second run has nothing to add and writes nothing.
    look_up(&pool, id).await;
    assert_eq!(read(&pool, id).await.version, title.version);
}

/// The covers folder was lost: the address remains, the file is gone. The run
/// tries the download again, and a failure leaves the address.
#[sqlx::test(migrations = "./migrations")]
async fn a_cover_without_its_file_is_downloaded_again(pool: DbPool) {
    let id = add(&pool, "Mon titre", None, None).await;
    let url = format!("/covers/{id}.jpg");
    sqlx::query("UPDATE titles SET cover_image_url = ? WHERE id = ?")
        .bind(&url)
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(look_up(&pool, id).await, FetchOutcome::Failed, "the download was tried");
    assert_eq!(read(&pool, id).await.cover_image_url, Some(url));
}

#[sqlx::test(migrations = "./migrations")]
async fn a_title_still_called_by_its_code_is_named(pool: DbPool) {
    let id = add(&pool, ISBN, None, None).await;
    look_up(&pool, id).await;
    let title = read(&pool, id).await;
    assert_eq!((title.title.as_str(), title.language.as_str()), ("Library title", "de"));
    assert_eq!(title.publisher.as_deref(), Some("Library publisher"));
    assert_eq!(credits(&pool, id).await, ["Library Author"]);
}
