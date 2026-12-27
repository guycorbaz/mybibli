use async_trait::async_trait;
use reqwest::Client;
use std::sync::{Arc, RwLock};

use crate::config::AppSettings;
use crate::models::media_type::MediaType;

use super::provider::{MetadataError, MetadataProvider, MetadataResult};

/// The language TMDb answers in when none is asked for.
const TMDB_OWN_LANGUAGE: &str = "en";

/// How long the English texts are waited for once the film is known. Short,
/// as the wait counts in the lookup's own time limit (5 s by default).
const ENGLISH_GRACE: std::time::Duration = std::time::Duration::from_millis(500);

/// A film of a TMDb answer, its texts in the language asked for.
struct Film {
    id: Option<u64>,
    metadata: MetadataResult,
}

impl Film {
    /// No translated title: TMDb then gives the original one, whatever its script.
    fn title_is_unreadable(&self) -> bool {
        let title = self.metadata.title.as_deref().unwrap_or_default();
        title.contains(char::is_alphabetic) && !title.contains(|c: char| c.is_ascii_alphabetic())
    }

    fn lacks_a_text(&self) -> bool {
        self.metadata.description.is_none() || self.title_is_unreadable()
    }

    fn complete_from(&mut self, english: MetadataResult) {
        if self.title_is_unreadable() && english.title.is_some() {
            self.metadata.title = english.title;
        }
        if self.metadata.description.is_none() {
            self.metadata.description = english.description;
        }
    }
}

/// TMDb metadata provider for DVD media type (fallback after OMDb).
/// Searches by UPC as query text.
///
/// Story 8-5: holds an `Arc<RwLock<AppSettings>>` and reads the API key
/// per fetch from `tmdb_api_key`. Empty key → returns `Ok(None)` without
/// making an HTTP call.
pub struct TmdbProvider {
    client: Client,
    settings: Arc<RwLock<AppSettings>>,
    base_url: String,
}

impl TmdbProvider {
    pub fn new(client: Client, settings: Arc<RwLock<AppSettings>>) -> Self {
        let base_url = std::env::var("TMDB_API_BASE_URL")
            .unwrap_or_else(|_| "https://api.themoviedb.org".to_string());
        Self {
            client,
            settings,
            base_url,
        }
    }

    /// Read the TMDb API key from the settings cache. `None` for empty.
    fn current_api_key(&self) -> Option<String> {
        self.settings.read().ok().and_then(|s| {
            if s.tmdb_api_key.is_empty() {
                None
            } else {
                Some(s.tmdb_api_key.clone())
            }
        })
    }

    fn default_language(&self) -> String {
        self.settings
            .read()
            .map(|s| s.default_language.clone())
            .unwrap_or_else(|_| TMDB_OWN_LANGUAGE.to_string())
    }

    /// The first film TMDb finds, its texts in `language`.
    async fn search(
        &self,
        upc: &str,
        api_key: &str,
        language: &str,
    ) -> Result<Option<Film>, MetadataError> {
        let response = self
            .client
            .get(format!("{}/3/search/movie", self.base_url))
            .query(&[("query", upc), ("api_key", api_key), ("language", language)])
            .send()
            .await
            .map_err(super::http::request_failed)?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            return Err(MetadataError::Network(format!("{status}")));
        }

        let json: serde_json::Value = super::http::read_json(response).await?;

        parse_tmdb_response(&json)
    }
}

#[async_trait]
impl MetadataProvider for TmdbProvider {
    fn is_active(&self) -> bool {
        self.current_api_key().is_some()
    }

    fn name(&self) -> &str {
        "tmdb"
    }

    fn supports_media_type(&self, media_type: &MediaType) -> bool {
        matches!(media_type, MediaType::Dvd)
    }

    async fn lookup_by_isbn(&self, _isbn: &str) -> Result<Option<MetadataResult>, MetadataError> {
        Ok(None) // TMDb doesn't support ISBN lookup
    }

    async fn lookup_by_upc(&self, upc: &str) -> Result<Option<MetadataResult>, MetadataError> {
        // Story 8-5: read API key per fetch. Empty key → no HTTP call.
        let api_key = match self.current_api_key() {
            Some(k) => k,
            // #202 tier 2 — was `Ok(None)`, indistinguishable from "searched
            // and found nothing". The diagnosis surface needs the difference.
            None => return Err(MetadataError::NotConfigured),
        };

        // #820: titles and summaries in the instance's default language, read
        // per fetch like the key.
        let language = self.default_language();
        let wanted = self.search(upc, &api_key, &language);
        if language == TMDB_OWN_LANGUAGE {
            return Ok(wanted.await?.map(|film| film.metadata));
        }
        // The English texts are asked for at the same time: the whole lookup has
        // one time limit, so a second request sent after the first could cost
        // the film already found.
        let english = self.search(upc, &api_key, TMDB_OWN_LANGUAGE);
        tokio::pin!(wanted, english);
        let mut early = None;
        let found = loop {
            tokio::select! {
                answer = &mut wanted => break answer?,
                answer = &mut english, if early.is_none() => early = Some(answer),
            }
        };
        let Some(mut film) = found else {
            return Ok(None);
        };
        if film.lacks_a_text() {
            let answer = match early {
                Some(answer) => Some(answer),
                None => tokio::time::timeout(ENGLISH_GRACE, english).await.ok(),
            };
            match answer {
                Some(Ok(Some(other))) if film.id.is_some() && other.id == film.id => {
                    film.complete_from(other.metadata);
                }
                Some(Ok(_)) => {}
                Some(Err(e)) => tracing::debug!(error = ?e, "TMDb: no English texts"),
                None => tracing::debug!("TMDb: no English texts in time"),
            }
        }
        Ok(Some(film.metadata))
    }

    fn health_check_url(&self) -> Option<&str> {
        Some("https://www.themoviedb.org/")
    }
}

fn parse_tmdb_response(json: &serde_json::Value) -> Result<Option<Film>, MetadataError> {
    let results = json.get("results").and_then(|v| v.as_array());
    let movie = match results.and_then(|arr| arr.first()) {
        Some(m) => m,
        None => return Ok(None),
    };

    let title = movie
        .get("title")
        .and_then(|v| v.as_str())
        .map(String::from);
    if title.is_none() {
        return Ok(None);
    }

    let description = movie
        .get("overview")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);

    let publication_date = movie
        .get("release_date")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);

    // Poster path → full URL (ensure HTTPS)
    let cover_url = movie
        .get("poster_path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|path| format!("https://image.tmdb.org/t/p/w500{path}"));

    let language = movie
        .get("original_language")
        .and_then(|v| v.as_str())
        .and_then(super::language::language_code);

    Ok(Some(Film {
        id: movie.get("id").and_then(|v| v.as_u64()),
        metadata: MetadataResult {
            title,
            description,
            publication_date,
            cover_url,
            language,
            ..MetadataResult::default()
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supports_media_types() {
        let provider = TmdbProvider::new(
            Client::new(),
            Arc::new(RwLock::new(AppSettings {
                tmdb_api_key: "test".to_string(),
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
            TmdbProvider::new(
                Client::new(),
                Arc::new(RwLock::new(AppSettings {
                    tmdb_api_key: key.to_string(),
                    ..AppSettings::default()
                })),
            )
        };
        assert!(with("k").is_active());
        assert!(!with("").is_active());
    }

    /// #820 — asked in the instance's default language; a text TMDb does not
    /// have in it comes from the English answer, which never delays the film.
    #[tokio::test]
    async fn texts_come_in_the_default_language() {
        use axum::extract::Query;
        use std::collections::HashMap;
        let answer = |Query(q): Query<HashMap<String, String>>| async move {
            let (id, title, overview) = match (q["query"].as_str(), q["language"].as_str()) {
                ("translated", "de") => (1, "Der Pate", "Eine Familie."),
                ("no summary", "de") => (1, "Der Pate", ""),
                ("not translated", "de") => (1, "千と千尋の神隠し", ""),
                ("other film", "de") => (2, "Der Pate", ""),
                ("slow", "de") => (1, "Der Pate", ""),
                ("slow", "en") => std::future::pending().await,
                ("failing", "de") => (1, "Der Pate", ""),
                ("failing", "en") => return Err(axum::http::StatusCode::INTERNAL_SERVER_ERROR),
                (_, "en") => (1, "The English Title", "A family."),
                other => panic!("unexpected request {other:?}"),
            };
            Ok(axum::Json(serde_json::json!({ "results": [{
                "id": id, "title": title, "overview": overview,
                "release_date": "1972-03-14", "original_language": "en"
            }] })))
        };
        let app = axum::Router::new().route("/3/search/movie", axum::routing::get(answer));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let provider = TmdbProvider {
            client: Client::new(),
            settings: Arc::new(RwLock::new(AppSettings {
                tmdb_api_key: "k".to_string(),
                default_language: "de".to_string(),
                ..AppSettings::default()
            })),
            base_url,
        };
        for (upc, title, summary) in [
            ("translated", "Der Pate", Some("Eine Familie.")),
            ("no summary", "Der Pate", Some("A family.")),
            ("not translated", "The English Title", Some("A family.")),
            ("other film", "Der Pate", None),
            ("slow", "Der Pate", None),
            ("failing", "Der Pate", None),
        ] {
            let film = provider.lookup_by_upc(upc).await.unwrap().unwrap();
            assert_eq!(film.title.as_deref(), Some(title), "{upc}");
            assert_eq!(film.description.as_deref(), summary, "{upc}");
            assert_eq!(film.language.as_deref(), Some("en"), "the film's own language");
        }
    }

    #[test]
    fn test_provider_name() {
        let provider = TmdbProvider::new(
            Client::new(),
            Arc::new(RwLock::new(AppSettings {
                tmdb_api_key: "test".to_string(),
                ..AppSettings::default()
            })),
        );
        assert_eq!(provider.name(), "tmdb");
    }

    #[test]
    fn test_parse_valid_response() {
        let json = serde_json::json!({
            "results": [{
                "title": "Inception",
                "overview": "A mind-bending thriller",
                "release_date": "2010-07-16",
                "poster_path": "/qmDpIHrmpJINaRKAfWQfftjCdyi.jpg",
                "original_language": "en"
            }]
        });

        let result = parse_tmdb_response(&json).unwrap().unwrap().metadata;
        assert_eq!(result.title.as_deref(), Some("Inception"));
        assert_eq!(
            result.description.as_deref(),
            Some("A mind-bending thriller")
        );
        assert_eq!(result.publication_date.as_deref(), Some("2010-07-16"));
        assert!(
            result
                .cover_url
                .as_deref()
                .unwrap()
                .starts_with("https://image.tmdb.org")
        );
        assert_eq!(result.language.as_deref(), Some("en"));
    }

    #[test]
    fn test_parse_empty_results() {
        let json = serde_json::json!({"results": []});
        let result = parse_tmdb_response(&json).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_no_results_key() {
        let json = serde_json::json!({"total_results": 0});
        let result = parse_tmdb_response(&json).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_missing_poster() {
        let json = serde_json::json!({
            "results": [{
                "title": "No Poster Movie",
                "overview": "A movie without a poster"
            }]
        });

        let result = parse_tmdb_response(&json).unwrap().unwrap().metadata;
        assert_eq!(result.title.as_deref(), Some("No Poster Movie"));
        assert!(result.cover_url.is_none());
    }

    /// Story 23-14 — a failed request says nothing of the key it carried.
    #[tokio::test]
    async fn a_failed_request_does_not_show_the_key() {
        let provider = TmdbProvider {
            client: Client::new(),
            settings: Arc::new(RwLock::new(AppSettings {
                tmdb_api_key: "SECRETKEY".to_string(),
                ..AppSettings::default()
            })),
            base_url: "http://127.0.0.1:1".to_string(),
        };
        let e = provider.lookup_by_upc("5051889004578").await.unwrap_err();
        assert!(matches!(e, MetadataError::Network(_)), "{e}");
        assert!(!format!("{e} {e:?}").contains("SECRETKEY"), "{e}");
    }
}
