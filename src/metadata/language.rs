//! Language codes answered by the metadata providers.

/// Map a provider's language value (a MARC / ISO 639-2 code or an English
/// name) onto the 2-letter ISO 639-1 code that the rest of mybibli stores.
/// Any other value is returned as it is, so that it stays visible; the title
/// edit form lets the librarian change it.
pub(crate) fn normalize_language(value: &str) -> String {
    match value {
        "english" | "eng" | "en" => "en".to_string(),
        "french" | "fre" | "fra" | "fr" => "fr".to_string(),
        "spanish" | "spa" | "esp" | "es" => "es".to_string(),
        "german" | "ger" | "deu" | "de" => "de".to_string(),
        "italian" | "ita" | "it" => "it".to_string(),
        other => other.to_string(),
    }
}
