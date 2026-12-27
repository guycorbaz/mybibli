use async_trait::async_trait;
use reqwest::Client;
use std::sync::{Arc, RwLock};

use crate::config::AppSettings;
use crate::models::media_type::MediaType;

use super::provider::{MetadataError, MetadataProvider, MetadataResult};

/// OMDb metadata provider for DVD media type (primary).
/// Searches by UPC as query text, then fetches details by imdbID.
///
/// Story 8-5: holds an `Arc<RwLock<AppSettings>>` and reads the API key
/// per fetch from `omdb_api_key`. Empty key → returns `Ok(None)` without
/// making an HTTP call (the provider is registered unconditionally now,
/// so the "no key" check moved from registration time to fetch time).
pub struct OmdbProvider {
    client: Client,
    settings: Arc<RwLock<AppSettings>>,
    base_url: String,
}

impl OmdbProvider {
    pub fn new(client: Client, settings: Arc<RwLock<AppSettings>>) -> Self {
        let base_url = std::env::var("OMDB_API_BASE_URL")
            .unwrap_or_else(|_| "https://www.omdbapi.com".to_string());
        Self {
            client,
            settings,
            base_url,
        }
    }

    /// Read the OMDb API key from the settings cache. `None` for empty
    /// (not configured). Caller short-circuits the lookup on `None`.
    fn current_api_key(&self) -> Option<String> {
        self.settings.read().ok().and_then(|s| {
            if s.omdb_api_key.is_empty() {
                None
            } else {
                Some(s.omdb_api_key.clone())
            }
        })
    }
}

#[async_trait]
impl MetadataProvider for OmdbProvider {
    fn is_active(&self) -> bool {
        self.current_api_key().is_some()
    }

    fn name(&self) -> &str {
        "omdb"
    }

    fn supports_media_type(&self, media_type: &MediaType) -> bool {
        matches!(media_type, MediaType::Dvd)
    }

    async fn lookup_by_isbn(&self, _isbn: &str) -> Result<Option<MetadataResult>, MetadataError> {
        Ok(None) // OMDb doesn't support ISBN lookup
    }

    async fn lookup_by_upc(&self, upc: &str) -> Result<Option<MetadataResult>, MetadataError> {
        // Story 8-5: read API key per fetch. Empty key → no HTTP call.
        let api_key = match self.current_api_key() {
            Some(k) => k,
            // #202 tier 2 — was `Ok(None)`, indistinguishable from "searched
            // and found nothing". The diagnosis surface needs the difference.
            None => return Err(MetadataError::NotConfigured),
        };

        // Search by UPC as query text
        let response = self
            .client
            .get(format!("{}/", self.base_url))
            .query(&[("s", upc), ("type", "movie"), ("apikey", &api_key)])
            .send()
            .await
            .map_err(super::http::request_failed)?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            return Err(MetadataError::Network(format!("{status}")));
        }

        let json: serde_json::Value = super::http::read_json(response).await?;

        // OMDb returns {"Response":"False"} on no results
        if json.get("Response").and_then(|v| v.as_str()) == Some("False") {
            return Ok(None);
        }

        // Get first search result's imdbID
        let imdb_id = json
            .get("Search")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("imdbID"))
            .and_then(|v| v.as_str());

        let imdb_id = match imdb_id {
            Some(id) => id.to_string(),
            None => return Ok(None),
        };

        // Fetch detailed info by imdbID
        let detail_response = self
            .client
            .get(format!("{}/", self.base_url))
            .query(&[("i", imdb_id.as_str()), ("apikey", &api_key)])
            .send()
            .await
            .map_err(super::http::request_failed)?;

        let detail_json: serde_json::Value = super::http::read_json(detail_response).await?;

        parse_omdb_detail(&detail_json)
    }

    fn health_check_url(&self) -> Option<&str> {
        Some("https://www.omdbapi.com/")
    }
}

fn parse_omdb_detail(json: &serde_json::Value) -> Result<Option<MetadataResult>, MetadataError> {
    if json.get("Response").and_then(|v| v.as_str()) == Some("False") {
        return Ok(None);
    }

    let title = json.get("Title").and_then(|v| v.as_str()).map(String::from);
    if title.is_none() {
        return Ok(None);
    }

    let publication_date = json.get("Year").and_then(|v| v.as_str()).map(String::from);
    let description = json
        .get("Plot")
        .and_then(|v| v.as_str())
        .filter(|s| s != &"N/A")
        .map(String::from);

    // Poster URL — ensure HTTPS, filter "N/A"
    let cover_url = json
        .get("Poster")
        .and_then(|v| v.as_str())
        .filter(|s| s != &"N/A")
        .map(|s| s.replace("http://", "https://"));

    // Parse Runtime "123 min" → page_count (reuse field for runtime minutes)
    let page_count = json
        .get("Runtime")
        .and_then(|v| v.as_str())
        .and_then(|s| s.split_whitespace().next())
        .and_then(|n| n.parse::<i32>().ok());

    // Director as author
    let authors = json
        .get("Director")
        .and_then(|v| v.as_str())
        .filter(|s| s != &"N/A")
        .map(|s| vec![s.to_string()])
        .unwrap_or_default();

    // "English, French": the first one is the film's main language (#817).
    let language = json
        .get("Language")
        .and_then(|v| v.as_str())
        .and_then(|names| names.split(',').next())
        .and_then(super::language::language_code_of_name);

    Ok(Some(MetadataResult {
        title,
        description,
        authors,
        publication_date,
        cover_url,
        page_count,
        language,
        ..MetadataResult::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supports_media_types() {
        let provider = OmdbProvider::new(
            Client::new(),
            Arc::new(RwLock::new(AppSettings {
                omdb_api_key: "test".to_string(),
                ..AppSettings::default()
            })),
        );
        assert!(provider.supports_media_type(&MediaType::Dvd));
        assert!(!provider.supports_media_type(&MediaType::Book));
        assert!(!provider.supports_media_type(&MediaType::Cd));
    }

    // Story 12-3 (#560): named to the MCP agent only with its key.
    #[test]
    fn is_active_only_with_a_key() {
        let with = |key: &str| {
            OmdbProvider::new(
                Client::new(),
                Arc::new(RwLock::new(AppSettings {
                    omdb_api_key: key.to_string(),
                    ..AppSettings::default()
                })),
            )
        };
        assert!(with("k").is_active());
        assert!(!with("").is_active());
    }

    #[test]
    fn test_provider_name() {
        let provider = OmdbProvider::new(
            Client::new(),
            Arc::new(RwLock::new(AppSettings {
                omdb_api_key: "test".to_string(),
                ..AppSettings::default()
            })),
        );
        assert_eq!(provider.name(), "omdb");
    }

    #[test]
    fn test_parse_valid_detail() {
        let json = serde_json::json!({
            "Title": "Inception",
            "Year": "2010",
            "Director": "Christopher Nolan",
            "Plot": "A thief who steals corporate secrets...",
            "Poster": "https://example.com/poster.jpg",
            "Runtime": "148 min",
            "Response": "True"
        });

        let result = parse_omdb_detail(&json).unwrap().unwrap();
        assert_eq!(result.title.as_deref(), Some("Inception"));
        assert_eq!(result.publication_date.as_deref(), Some("2010"));
        assert_eq!(result.authors, vec!["Christopher Nolan"]);
        assert_eq!(result.page_count, Some(148)); // Runtime in minutes
        assert!(result.cover_url.is_some());
    }

    /// #817 — OMDb names the film's languages; none was read.
    #[test]
    fn the_first_language_is_read() {
        let language = |value: serde_json::Value| {
            parse_omdb_detail(&serde_json::json!({ "Title": "T", "Language": value }))
                .unwrap()
                .unwrap()
                .language
        };
        assert_eq!(language("French".into()).as_deref(), Some("fr"));
        assert_eq!(language("German, English".into()).as_deref(), Some("de"));
        for none in ["N/A", "None", "", "Klingon, English"] {
            assert_eq!(language(none.into()), None, "{none}");
        }
        assert_eq!(language(serde_json::Value::Null), None);
    }

    #[test]
    fn test_parse_response_false() {
        let json = serde_json::json!({"Response": "False", "Error": "Movie not found!"});
        let result = parse_omdb_detail(&json).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_na_fields_filtered() {
        let json = serde_json::json!({
            "Title": "Unknown",
            "Year": "2020",
            "Director": "N/A",
            "Plot": "N/A",
            "Poster": "N/A",
            "Runtime": "N/A",
            "Response": "True"
        });

        let result = parse_omdb_detail(&json).unwrap().unwrap();
        assert_eq!(result.title.as_deref(), Some("Unknown"));
        assert!(result.authors.is_empty()); // "N/A" filtered
        assert!(result.description.is_none()); // "N/A" filtered
        assert!(result.cover_url.is_none()); // "N/A" filtered
        assert!(result.page_count.is_none()); // "N/A" can't parse
    }

    #[test]
    fn test_parse_http_poster_rewritten_to_https() {
        let json = serde_json::json!({
            "Title": "Test",
            "Poster": "http://example.com/poster.jpg",
            "Response": "True"
        });

        let result = parse_omdb_detail(&json).unwrap().unwrap();
        assert!(result.cover_url.as_deref().unwrap().starts_with("https://"));
    }

    /// Story 23-14 — a failed request says nothing of the key it carried.
    #[tokio::test]
    async fn a_failed_request_does_not_show_the_key() {
        let provider = OmdbProvider {
            client: Client::new(),
            settings: Arc::new(RwLock::new(AppSettings {
                omdb_api_key: "SECRETKEY".to_string(),
                ..AppSettings::default()
            })),
            base_url: "http://127.0.0.1:1".to_string(),
        };
        let e = provider.lookup_by_upc("5051889004578").await.unwrap_err();
        assert!(matches!(e, MetadataError::Network(_)), "{e}");
        assert!(!format!("{e} {e:?}").contains("SECRETKEY"), "{e}");
    }
}
