//! Story 23-3 (#819) — the starting data in the language of the instance.
//!
//! The migrations seed genres, conditions, contributor roles and location
//! types in one language (French, English for the location types). When the
//! setup wizard completes on a database that never held a title nor a
//! location, each seeded row still carrying its original name takes its name
//! in the chosen language. A row an administrator renamed or deleted, or whose
//! new name is already taken (Trash included), is left alone.
//!
//! With no title and no location, nothing uses a seeded row: a volume and a
//! credit both belong to a title. Everything that reads these rows does so by
//! id or by flag (`default_genre_id`, `is_primary`), never by name.

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::contributor_role::ContributorRoleModel;
use crate::models::genre::GenreModel;
use crate::models::location_node_type::LocationNodeTypeModel;
use crate::models::volume_state::VolumeStateModel;

/// The name the migrations give, then its name in each of [`LANGUAGES`].
type SeededName = (&'static str, [&'static str; 4]);

const LANGUAGES: [&str; 4] = ["en", "fr", "de", "it"];

const GENRES: &[SeededName] = &[
    ("Roman", ["Novel", "Roman", "Roman", "Romanzo"]),
    ("BD", ["Comics", "BD", "Comic", "Fumetti"]),
    ("Science-Fiction", ["Science fiction", "Science-Fiction", "Science-Fiction", "Fantascienza"]),
    ("Policier", ["Crime", "Policier", "Krimi", "Giallo"]),
    ("Jeunesse", ["Children’s", "Jeunesse", "Kinder und Jugend", "Ragazzi"]),
    ("Musique", ["Music", "Musique", "Musik", "Musica"]),
    ("Film", ["Film", "Film", "Film", "Film"]),
    ("Documentaire", ["Non-fiction", "Documentaire", "Sachbuch", "Saggistica"]),
    ("Revue", ["Magazine", "Revue", "Zeitschrift", "Rivista"]),
    ("Rapport", ["Report", "Rapport", "Bericht", "Rapporto"]),
    ("Non classé", ["Uncategorized", "Non classé", "Nicht zugeordnet", "Non classificato"]),
];

const CONDITIONS: &[SeededName] = &[
    ("Neuf", ["New", "Neuf", "Neu", "Nuovo"]),
    ("Bon", ["Good", "Bon", "Gut", "Buono"]),
    ("Usé", ["Worn", "Usé", "Abgenutzt", "Usurato"]),
    ("Endommagé", ["Damaged", "Endommagé", "Beschädigt", "Danneggiato"]),
];

const ROLES: &[SeededName] = &[
    ("Auteur", ["Author", "Auteur", "Autor", "Autore"]),
    ("Illustrateur", ["Illustrator", "Illustrateur", "Illustrator", "Illustratore"]),
    ("Traducteur", ["Translator", "Traducteur", "Übersetzer", "Traduttore"]),
    ("Réalisateur", ["Director", "Réalisateur", "Regisseur", "Regista"]),
    ("Compositeur", ["Composer", "Compositeur", "Komponist", "Compositore"]),
    ("Interprète", ["Performer", "Interprète", "Interpret", "Interprete"]),
    ("Scénariste", ["Scriptwriter", "Scénariste", "Szenarist", "Sceneggiatore"]),
    ("Coloriste", ["Colorist", "Coloriste", "Kolorist", "Colorista"]),
];

const LOCATION_TYPES: &[SeededName] = &[
    ("Room", ["Room", "Pièce", "Raum", "Stanza"]),
    ("Furniture", ["Furniture", "Meuble", "Möbel", "Mobile"]),
    ("Shelf", ["Shelf", "Étagère", "Regalboden", "Ripiano"]),
    ("Box", ["Box", "Boîte", "Kiste", "Scatola"]),
];

/// The new name of a row called `current`, or `None` when it is not a seeded
/// name (compared exactly) or does not change in `language`.
fn new_name(names: &[SeededName], current: &str, language: &str) -> Option<&'static str> {
    let column = LANGUAGES.iter().position(|l| *l == language)?;
    let (_, translations) = names.iter().find(|(seeded, _)| *seeded == current)?;
    Some(translations[column]).filter(|name| *name != current)
}

/// Whether the database never held a title nor a location, Trash included
/// (deliberate exception to `deleted_at IS NULL`: a deleted title still uses
/// its genre and can be restored).
async fn is_new_library(pool: &DbPool) -> Result<bool, AppError> {
    let used: (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM titles) OR EXISTS (SELECT 1 FROM storage_locations)",
    )
    .fetch_one(pool)
    .await?;
    Ok(!used.0)
}

/// 1 when the rename was done. A name already taken, or a row changed or
/// deleted meanwhile, leaves the row as it is; so does any other error, which
/// must not cost the other rows their name (nothing runs again afterwards).
fn renamed<T>(seeded: &str, result: Result<T, AppError>) -> usize {
    match result {
        Ok(_) => 1,
        Err(e) => {
            tracing::warn!(name = %seeded, error = %e, "Starting data: name left as it is");
            0
        }
    }
}

/// Name the seeded rows in `language`; returns how many were renamed. Does
/// nothing on a library already in use. Safe to run again.
pub async fn name_in(pool: &DbPool, language: &str) -> Result<usize, AppError> {
    if !is_new_library(pool).await? {
        return Ok(0);
    }
    let mut count = 0;
    for row in GenreModel::list_all(pool).await? {
        if let Some(name) = new_name(GENRES, &row.name, language) {
            count += renamed(&row.name, GenreModel::rename(pool, row.id, row.version, name).await);
        }
    }
    for row in VolumeStateModel::list_all(pool).await? {
        if let Some(name) = new_name(CONDITIONS, &row.name, language) {
            count += renamed(&row.name, VolumeStateModel::rename(pool, row.id, row.version, name).await);
        }
    }
    for row in ContributorRoleModel::list_all(pool).await? {
        if let Some(name) = new_name(ROLES, &row.name, language) {
            count += renamed(&row.name, ContributorRoleModel::rename(pool, row.id, row.version, name).await);
        }
    }
    for row in LocationNodeTypeModel::list_all(pool).await? {
        if let Some(name) = new_name(LOCATION_TYPES, &row.name, language) {
            count += renamed(&row.name, LocationNodeTypeModel::rename(pool, row.id, row.version, name).await);
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seeded_name_is_translated_and_nothing_else() {
        assert_eq!(new_name(GENRES, "Policier", "de"), Some("Krimi"));
        assert_eq!(new_name(LOCATION_TYPES, "Shelf", "fr"), Some("Étagère"));
        // Already right, renamed by hand, unknown language.
        assert_eq!(new_name(GENRES, "Policier", "fr"), None);
        assert_eq!(new_name(GENRES, "policier", "de"), None);
        assert_eq!(new_name(GENRES, "Polar", "de"), None);
        assert_eq!(new_name(GENRES, "Policier", "es"), None);
    }

    #[test]
    fn every_interface_language_has_its_names() {
        for locale in crate::i18n::SUPPORTED_LOCALES {
            assert!(LANGUAGES.contains(&locale), "{locale} has no starting data");
        }
    }

    /// The recovery of a missing default genre creates `genre.default_name`:
    /// it must meet the seeded row under its new name.
    #[test]
    fn the_default_genre_is_named_as_its_recovery_names_it() {
        let (_, names) = GENRES.iter().find(|(seeded, _)| *seeded == "Non classé").unwrap();
        for (language, name) in LANGUAGES.iter().zip(names) {
            assert_eq!(rust_i18n::t!("genre.default_name", locale = language), *name);
        }
    }

    #[test]
    fn no_two_rows_of_a_kind_take_the_same_name() {
        for names in [GENRES, CONDITIONS, ROLES, LOCATION_TYPES] {
            for column in 0..LANGUAGES.len() {
                let mut seen: Vec<_> = names.iter().map(|(_, t)| t[column].to_lowercase()).collect();
                seen.sort();
                seen.dedup();
                assert_eq!(seen.len(), names.len());
            }
        }
    }
}
