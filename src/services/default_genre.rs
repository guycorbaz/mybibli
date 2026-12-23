//! Story 22-2 (#788) — the default genre, found by its id.
//!
//! The genre given to titles created without one (scan, manual title, an
//! edit with no genre) is the one whose id the K/V setting
//! [`DEFAULT_GENRE_SETTING`] holds. Its name is any text an admin chooses,
//! like every other genre: it is never looked up by name, except once in
//! the recovery path below.
//!
//! Recovery (setting absent, unparsable, or naming a missing or trashed
//! genre): the genre named `genre.default_name` in the instance's default
//! language is created — a trashed namesake reactivated, a live namesake
//! adopted (the UNIQUE index would refuse a second one) — and its id is
//! recorded, guarded by the setting row's version read before: a "Make
//! default" committed meanwhile wins. Reference data is never translated
//! (NFR41): the localized name is only the name mybibli gives a genre it
//! has to create; once created it is ordinary text an admin may change.

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::CreateOutcome;
use crate::models::genre::GenreModel;
use crate::models::genre::DEFAULT_GENRE_SETTING;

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
        let Some((value, setting_version, true)) = Self::setting_row(pool).await? else {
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

    /// The setting row as stored (value, version, live), live or not: a
    /// soft-deleted row still holds the key, so recovery must update it
    /// rather than insert next to it.
    async fn setting_row(pool: &DbPool) -> Result<Option<(String, i32, bool)>, AppError> {
        Ok(sqlx::query_as(
            "SELECT setting_value, version, deleted_at IS NULL FROM settings \
             WHERE setting_key = ?",
        )
        .bind(DEFAULT_GENRE_SETTING)
        .fetch_optional(pool)
        .await?)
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
        // The row as it stands now: the write below is guarded by it.
        let before = Self::setting_row(pool).await?;
        // The instance's default language, validated as everywhere else.
        let language = crate::config::AppSettings::load_from_db(pool)
            .await?
            .default_language;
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
        if Self::record(pool, id, before.map(|(_, version, _)| version)).await? {
            tracing::warn!(genre_id = id, name = %name, "Default genre was missing — recorded again");
            return Ok(id);
        }
        // Someone recorded a default meanwhile ("Make default", another
        // recovery): theirs wins.
        match Self::recorded(pool).await? {
            Some(recorded) => Ok(recorded.id),
            None => Err(AppError::Internal(
                "default genre changed during recovery and names no live genre".to_string(),
            )),
        }
    }

    /// Record `id` as the default genre: insert the row when there was
    /// none, else update it only if its version is still `version`.
    /// Returns whether this call wrote it.
    async fn record(pool: &DbPool, id: u64, version: Option<i32>) -> Result<bool, AppError> {
        let written = match version {
            None => sqlx::query(
                "INSERT IGNORE INTO settings (setting_key, setting_value, version) VALUES (?, ?, 1)",
            )
            .bind(DEFAULT_GENRE_SETTING)
            .bind(id.to_string())
            .execute(pool)
            .await?
            .rows_affected(),
            Some(version) => sqlx::query(
                "UPDATE settings SET setting_value = ?, version = version + 1, deleted_at = NULL \
                 WHERE setting_key = ? AND version = ?",
            )
            .bind(id.to_string())
            .bind(DEFAULT_GENRE_SETTING)
            .bind(version)
            .execute(pool)
            .await?
            .rows_affected(),
        };
        Ok(written == 1)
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
