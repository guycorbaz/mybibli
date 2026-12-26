//! Story 23-8 (#589) — an agent proposes to empty a wrong field of a title.
//!
//! The fields to empty come in their own list (`clear`), never as an
//! implicit `null`. Each gives one item of the metadata proposal, next to
//! those of [`crate::services::metadata_proposals`]:
//! `{"line": "field", "field", "current", ["current_date"], "proposed": null,
//! "clear": true}`. Staleness, rejection and the hand-edited mark follow the
//! rules of the field; such a line is removable, not editable.

use serde_json::{Map, Value, json};

use crate::services::metadata_proposals::{
    CurrentValues, FieldError, FieldProblem, PROPOSABLE_FIELDS, echo_key,
};
use chrono::Datelike;

/// The fields an agent may propose to empty (D15 of epic 23): never the
/// title, media type, genre, language or ISBN.
pub const CLEARABLE_FIELDS: [&str; 6] =
    ["subtitle", "description", "publisher", "publication_year", "dewey_code", "page_count"];

/// The clearable field called `name`.
pub fn clearable(name: &str) -> Option<&'static str> {
    CLEARABLE_FIELDS.into_iter().find(|f| *f == name)
}

/// Whether a stored item empties its field.
pub fn is_clear(item: &Value) -> bool {
    item.get("clear") == Some(&Value::Bool(true))
}

/// Validate `clear` next to the proposed `fields` (pure): each field once,
/// in the order given, every problem reported.
pub fn validate_clear(
    clear: &[String],
    fields: &Map<String, Value>,
) -> Result<Vec<&'static str>, Vec<FieldError>> {
    let mut out: Vec<&'static str> = Vec::new();
    let mut errors = Vec::new();
    for name in clear {
        let problem = match clearable(name) {
            None => FieldProblem::NotClearable,
            Some(_) if fields.contains_key(name) => FieldProblem::SetAndCleared,
            Some(field) => {
                if !out.contains(&field) {
                    out.push(field);
                }
                continue;
            }
        };
        errors.push(FieldError { field: echo_key(name), problem });
    }
    if errors.is_empty() { Ok(out) } else { Err(errors) }
}

/// The items emptying `clear` (pure); a field already empty is refused.
pub fn clear_items(
    clear: &[&'static str],
    current: &CurrentValues,
) -> Result<Vec<(&'static str, Value)>, Vec<FieldError>> {
    let mut items = Vec::new();
    let mut errors = Vec::new();
    let text = |v: &Option<String>| v.as_ref().filter(|s| !s.trim().is_empty()).map(|s| json!(s));
    for &field in clear {
        let value = match field {
            "subtitle" => text(&current.subtitle),
            "description" => text(&current.description),
            "publisher" => text(&current.publisher),
            "publication_year" => current.publication_date.map(|d| json!(d.year())),
            "dewey_code" => text(&current.dewey_code),
            "page_count" => current.page_count.map(|n| json!(n)),
            _ => None,
        };
        let Some(value) = value else {
            errors.push(FieldError { field: field.to_string(), problem: FieldProblem::AlreadyEmpty });
            continue;
        };
        let mut item = json!({
            "line": "field", "field": field, "current": value, "proposed": null, "clear": true,
        });
        if let Some(d) = current.publication_date.filter(|_| field == "publication_year") {
            item["current_date"] = json!(d.format("%Y-%m-%d").to_string());
        }
        items.push((field, item));
    }
    if errors.is_empty() { Ok(items) } else { Err(errors) }
}

/// Put the items in the order of [`PROPOSABLE_FIELDS`].
pub fn in_field_order(items: &mut [(&'static str, Value)]) {
    items.sort_by_key(|(f, _)| PROPOSABLE_FIELDS.iter().position(|p| p == f));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_the_clearable_fields_are_accepted_once() {
        let none = Map::new();
        assert_eq!(
            validate_clear(&names(&["publisher", "subtitle", "publisher"]), &none).unwrap(),
            ["publisher", "subtitle"]
        );
        for never in ["title", "media_type", "genre", "language", "isbn", "contributors", "issn", ""] {
            let errors = validate_clear(&names(&[never]), &none).unwrap_err();
            assert_eq!(errors[0].problem, FieldProblem::NotClearable, "{never}");
        }
        let mut set = Map::new();
        set.insert("subtitle".into(), json!("S"));
        let errors = validate_clear(&names(&["subtitle", "title"]), &set).unwrap_err();
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].problem, FieldProblem::SetAndCleared);
    }

    #[test]
    fn an_empty_field_is_refused_and_the_value_is_recorded() {
        let current = CurrentValues {
            subtitle: Some("Faux".into()),
            publisher: Some("  ".into()),
            publication_date: chrono::NaiveDate::from_ymd_opt(1987, 5, 4),
            ..CurrentValues::default()
        };
        let items = clear_items(&["subtitle", "publication_year"], &current).unwrap();
        assert_eq!(
            items[1].1,
            json!({"line": "field", "field": "publication_year", "current": 1987,
                   "current_date": "1987-05-04", "proposed": null, "clear": true})
        );
        assert!(is_clear(&items[0].1));
        let errors = clear_items(&["publisher", "page_count", "subtitle"], &current).unwrap_err();
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].problem, FieldProblem::AlreadyEmpty);
    }
}
