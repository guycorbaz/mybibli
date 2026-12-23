//! Story 22-2 (#788) — the default genre, found by its id.
//!
//! The genre given to titles created without one (scan, manual title, an
//! edit with no genre) is the one whose id the K/V setting
//! [`KEY_DEFAULT_GENRE_ID`] holds. Its name is any text an admin chooses,
//! like every other genre: it is never looked up by name, except once in
//! the recovery path below.
//!
//! Recovery (setting absent, unparsable, or naming a missing or trashed
//! genre): the genre named `genre.default_name` in the instance's default
//! language is created — a trashed namesake reactivated, a live namesake
//! adopted (the UNIQUE index would refuse a second one) — and its id is
//! recorded at once.

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::CreateOutcome;
use crate::models::genre::GenreModel;
use crate::services::admin_system::KEY_DEFAULT_LANGUAGE;

/// The settings key holding the default genre's id (decimal text).
pub const KEY_DEFAULT_GENRE_ID: &str = "default_genre_id";

/// The locales mybibli ships; any other stored language reads as `fr`,
/// as `AppSettings::load_from_db` does.
const KNOWN_LANGUAGES: [&str; 4] = ["fr", "en", "de", "it"];

/// The recorded default genre and its setting row's version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultGenre {
    pub id: u64,
    /// `settings.version` of the row, for the version-guarded "Make default".
    pub setting_version: i32,
}

/// Read a setting value as a genre id: decimal digits only (positive
/// shape), anything else reads as absent.
pub fn parse_genre_id(value: &str) -> Option<u64> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok().filter(|id| *id > 0)
}

pub struct DefaultGenreService;

impl DefaultGenreService {
    /// The recorded default genre when the setting names a live genre.
    pub async fn recorded(pool: &DbPool) -> Result<Option<DefaultGenre>, AppError> {
        let row: Option<(String, i32)> = sqlx::query_as(
            "SELECT setting_value, version FROM settings \
             WHERE setting_key = ? AND deleted_at IS NULL",
        )
        .bind(KEY_DEFAULT_GENRE_ID)
        .fetch_optional(pool)
        .await?;
        let Some((value, setting_version)) = row else {
            return Ok(None);
        };
        let Some(id) = parse_genre_id(&value) else {
            return Ok(None);
        };
        let live: Option<(u64,)> =
            sqlx::query_as("SELECT id FROM genres WHERE id = ? AND deleted_at IS NULL")
                .bind(id)
                .fetch_optional(pool)
                .await?;
        Ok(live.map(|_| DefaultGenre {
            id,
            setting_version,
        }))
    }

    /// The default genre's id, recovering it (see the module docs) when the
    /// setting names no live genre.
    pub async fn id(pool: &DbPool) -> Result<u64, AppError> {
        if let Some(recorded) = Self::recorded(pool).await? {
            return Ok(recorded.id);
        }
        Self::recover(pool).await
    }

    async fn recover(pool: &DbPool) -> Result<u64, AppError> {
        let language = Self::default_language(pool).await?;
        let name = rust_i18n::t!("genre.default_name", locale = language.as_str()).to_string();
        let id = match GenreModel::create(pool, &name).await {
            Ok(CreateOutcome::Created(id)) | Ok(CreateOutcome::Reactivated(id)) => id,
            // A live genre already holds that name: adopt it.
            Err(AppError::Conflict(_)) => GenreModel::find_active_id_by_name(pool, &name)
                .await?
                .ok_or_else(|| {
                    AppError::Internal(format!(
                        "default genre {name:?} neither created nor found"
                    ))
                })?,
            Err(e) => return Err(e),
        };
        Self::record(pool, id).await?;
        tracing::warn!(genre_id = id, name = %name, "Default genre was missing — recorded again");
        Ok(id)
    }

    /// Record `id` as the default genre, creating the setting row if needed.
    async fn record(pool: &DbPool, id: u64) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO settings (setting_key, setting_value, version) VALUES (?, ?, 1) \
             ON DUPLICATE KEY UPDATE setting_value = VALUES(setting_value), \
             version = version + 1, deleted_at = NULL",
        )
        .bind(KEY_DEFAULT_GENRE_ID)
        .bind(id.to_string())
        .execute(pool)
        .await?;
        Ok(())
    }

    async fn default_language(pool: &DbPool) -> Result<String, AppError> {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT setting_value FROM settings WHERE setting_key = ? AND deleted_at IS NULL",
        )
        .bind(KEY_DEFAULT_LANGUAGE)
        .fetch_optional(pool)
        .await?;
        let language = row.map(|(v,)| v.to_lowercase()).unwrap_or_default();
        Ok(KNOWN_LANGUAGES
            .iter()
            .find(|l| **l == language)
            .unwrap_or(&"fr")
            .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_genre_id_is_decimal_digits_only() {
        assert_eq!(parse_genre_id("42"), Some(42));
        assert_eq!(parse_genre_id("0"), None);
        assert_eq!(parse_genre_id(""), None);
        assert_eq!(parse_genre_id(" 42"), None);
        assert_eq!(parse_genre_id("+42"), None);
        assert_eq!(parse_genre_id("42a"), None);
        assert_eq!(parse_genre_id("99999999999999999999999"), None);
    }

    /// WCAG 2.5.3 (#734): the accessible name starts with the visible label.
    #[test]
    fn the_make_default_name_starts_with_its_label() {
        for locale in ["en", "fr", "de", "it"] {
            let label = rust_i18n::t!("admin.reference_data.genre_make_default", locale = locale);
            let aria = rust_i18n::t!(
                "admin.reference_data.genre_make_default_aria",
                locale = locale,
                name = "Romans"
            );
            assert!(aria.starts_with(label.as_ref()), "{locale}: {aria}");
            assert!(aria.contains("Romans"), "{locale}: {aria}");
        }
    }

    #[test]
    fn the_default_name_exists_in_every_locale() {
        for (locale, name) in [
            ("en", "Uncategorized"),
            ("fr", "Non classé"),
            ("de", "Nicht zugeordnet"),
            ("it", "Non classificato"),
        ] {
            assert_eq!(rust_i18n::t!("genre.default_name", locale = locale), name);
        }
    }
}
