use crate::db::DbPool;
use crate::error::AppError;
use crate::metadata::provider::MetadataResult;

pub struct MetadataCacheModel;

impl MetadataCacheModel {
    /// Find cached metadata by ISBN, returns None if cache miss or expired (>24h).
    pub async fn find_by_isbn(
        pool: &DbPool,
        isbn: &str,
    ) -> Result<Option<MetadataResult>, AppError> {
        let row: Option<(serde_json::Value,)> = sqlx::query_as(
            "SELECT CAST(response AS CHAR) FROM metadata_cache \
             WHERE code = ? AND deleted_at IS NULL \
             AND fetched_at > NOW() - INTERVAL 24 HOUR",
        )
        .bind(isbn)
        .fetch_optional(pool)
        .await?;

        match row {
            Some((json,)) => {
                tracing::debug!(isbn = %isbn, "Metadata cache hit");
                Ok(Self::parse_cached_response(&json))
            }
            None => {
                tracing::debug!(isbn = %isbn, "Metadata cache miss");
                Ok(None)
            }
        }
    }

    /// Story 13-4 (#578) — soft-delete the live cache rows whose description
    /// holds a `<` or an `&…;`: entries cached before Google Books and Comic
    /// Vine answers were converted to plain text. A row does not say which
    /// provider answered, so every such row goes (the next lookup asks the
    /// providers again). Run once, under the `data_repairs` marker. Returns
    /// the number of rows purged.
    pub async fn purge_markup_descriptions(pool: &DbPool) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE metadata_cache SET deleted_at = NOW() \
             WHERE deleted_at IS NULL \
               AND (JSON_UNQUOTE(JSON_EXTRACT(response, '$.description')) LIKE '%<%' \
                 OR JSON_UNQUOTE(JSON_EXTRACT(response, '$.description')) LIKE '%&%;%')",
        )
        .execute(pool)
        .await?;
        Ok(result.rows_affected())
    }

    /// Insert or update cached metadata response for an ISBN.
    pub async fn upsert(
        pool: &DbPool,
        isbn: &str,
        response_json: &serde_json::Value,
    ) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO metadata_cache (code, response, fetched_at) \
             VALUES (?, ?, NOW()) \
             ON DUPLICATE KEY UPDATE response = VALUES(response), \
             fetched_at = NOW(), updated_at = NOW(), deleted_at = NULL",
        )
        .bind(isbn)
        .bind(response_json)
        .execute(pool)
        .await?;

        tracing::debug!(isbn = %isbn, "Cached metadata response");
        Ok(())
    }

    /// Convert a cached JSON response back into MetadataResult.
    fn parse_cached_response(json: &serde_json::Value) -> Option<MetadataResult> {
        let obj = json.as_object()?;

        let title = obj.get("title").and_then(|v| v.as_str()).map(String::from);
        title.as_ref()?;

        Some(MetadataResult {
            title,
            subtitle: obj
                .get("subtitle")
                .and_then(|v| v.as_str())
                .map(String::from),
            description: obj
                .get("description")
                .and_then(|v| v.as_str())
                .map(String::from),
            authors: obj
                .get("authors")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            publisher: obj
                .get("publisher")
                .and_then(|v| v.as_str())
                .map(String::from),
            publication_date: obj
                .get("publication_date")
                .and_then(|v| v.as_str())
                .map(String::from),
            cover_url: obj
                .get("cover_url")
                .and_then(|v| v.as_str())
                .map(String::from),
            // #812: a record cached before v1.31.2 holds the source's own code.
            language: obj
                .get("language")
                .and_then(|v| v.as_str())
                .and_then(crate::metadata::language::language_code),
            page_count: obj
                .get("page_count")
                .and_then(|v| v.as_i64())
                .map(|n| n as i32),
            track_count: obj
                .get("track_count")
                .and_then(|v| v.as_i64())
                .map(|n| n as i32),
            total_duration: obj
                .get("total_duration")
                .and_then(|v| v.as_str())
                .map(String::from),
            age_rating: obj
                .get("age_rating")
                .and_then(|v| v.as_str())
                .map(String::from),
            issue_number: obj
                .get("issue_number")
                .and_then(|v| v.as_str())
                .map(String::from),
            dewey_code: obj
                .get("dewey_code")
                .and_then(|v| v.as_str())
                .map(String::from),
            // #389 Palier 1 — UNIMARC pragmatic-subset zones.
            statement_of_responsibility: obj
                .get("statement_of_responsibility")
                .and_then(|v| v.as_str())
                .map(String::from),
            edition_statement: obj
                .get("edition_statement")
                .and_then(|v| v.as_str())
                .map(String::from),
            collection_title: obj
                .get("collection_title")
                .and_then(|v| v.as_str())
                .map(String::from),
            collection_number: obj
                .get("collection_number")
                .and_then(|v| v.as_str())
                .map(String::from),
            general_note: obj
                .get("general_note")
                .and_then(|v| v.as_str())
                .map(String::from),
            original_title: obj
                .get("original_title")
                .and_then(|v| v.as_str())
                .map(String::from),
        })
    }

    /// Serialize a MetadataResult into JSON for caching.
    pub fn to_cache_json(result: &MetadataResult) -> serde_json::Value {
        serde_json::json!({
            "title": result.title,
            "subtitle": result.subtitle,
            "description": result.description,
            "authors": result.authors,
            "publisher": result.publisher,
            "publication_date": result.publication_date,
            "cover_url": result.cover_url,
            "language": result.language,
            "page_count": result.page_count,
            "track_count": result.track_count,
            "total_duration": result.total_duration,
            "age_rating": result.age_rating,
            "issue_number": result.issue_number,
            "dewey_code": result.dewey_code,
            // #389 Palier 1 — UNIMARC pragmatic-subset zones.
            "statement_of_responsibility": result.statement_of_responsibility,
            "edition_statement": result.edition_statement,
            "collection_title": result.collection_title,
            "collection_number": result.collection_number,
            "general_note": result.general_note,
            "original_title": result.original_title,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_cached_response_full() {
        let json = serde_json::json!({
            "title": "L'Ecume des jours",
            "subtitle": "roman",
            "description": "A novel",
            "authors": ["Boris Vian"],
            "publisher": "Gallimard",
            "publication_date": "1947",
            "cover_url": null,
            "language": "fr"
        });
        let result = MetadataCacheModel::parse_cached_response(&json);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert_eq!(meta.title.as_deref(), Some("L'Ecume des jours"));
        assert_eq!(meta.authors, vec!["Boris Vian"]);
        assert_eq!(meta.publisher.as_deref(), Some("Gallimard"));
    }

    /// #812 — a record cached with the BnF's own code gives the stored one.
    #[test]
    fn a_cached_language_code_is_mapped() {
        let json = serde_json::json!({ "title": "T", "language": "fre" });
        let cached = MetadataCacheModel::parse_cached_response(&json).unwrap();
        assert_eq!(cached.language.as_deref(), Some("fr"));
    }

    #[test]
    fn test_parse_cached_response_no_title() {
        let json = serde_json::json!({
            "subtitle": "roman",
            "authors": []
        });
        let result = MetadataCacheModel::parse_cached_response(&json);
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_cached_response_minimal() {
        let json = serde_json::json!({
            "title": "Minimal Book"
        });
        let result = MetadataCacheModel::parse_cached_response(&json);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert_eq!(meta.title.as_deref(), Some("Minimal Book"));
        assert!(meta.authors.is_empty());
    }

    #[test]
    fn test_to_cache_json_roundtrip() {
        let original = MetadataResult {
            title: Some("Test".to_string()),
            subtitle: Some("Sub".to_string()),
            description: None,
            authors: vec!["Author A".to_string(), "Author B".to_string()],
            publisher: Some("Publisher".to_string()),
            publication_date: Some("2024".to_string()),
            cover_url: None,
            language: Some("en".to_string()),
            page_count: Some(300),
            ..MetadataResult::default()
        };
        let json = MetadataCacheModel::to_cache_json(&original);
        let parsed = MetadataCacheModel::parse_cached_response(&json).unwrap();
        assert_eq!(parsed.title, original.title);
        assert_eq!(parsed.subtitle, original.subtitle);
        assert_eq!(parsed.authors, original.authors);
        assert_eq!(parsed.publisher, original.publisher);
        assert_eq!(parsed.language, original.language);
    }

    #[test]
    fn test_parse_cached_response_empty_object() {
        let json = serde_json::json!({});
        let result = MetadataCacheModel::parse_cached_response(&json);
        assert!(result.is_none());
    }
}
