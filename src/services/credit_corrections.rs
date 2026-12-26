//! Story 23-9 (#589) — an agent proposes to remove a contributor from a
//! title, or to correct their role on it.
//!
//! A correction names the credit by its id (`credit_id` of `get_title`) and
//! gives one item of the metadata proposal, next to the fields and the
//! contributors to add:
//! `{"line": "credit", "field": "contributors", "action": "remove" | "role",
//! "credit_id", "contributor_id", "name", "role_id", "role",
//! ["new_role_id", "new_role"]}`. `field` puts it under the rules of the
//! contributors (history, rejection). Such a line is removable, not
//! editable. The contributor's own record is never touched (D16).

use std::collections::HashSet;

use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::error::AppError;
use crate::models::contributor::TitleContributorModel;
use crate::models::credit_correction::CreditCorrectionModel;
use crate::services::metadata_proposals::{
    FieldError, FieldProblem, MAX_CONTRIBUTORS, echo_key, same_name,
};

/// One correction as the agent asks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditRequest {
    pub credit_id: u64,
    pub remove: bool,
    /// The right role, by name.
    pub role: Option<String>,
}

/// One stored correction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCredit {
    pub credit_id: u64,
    pub contributor_id: u64,
    pub name: String,
    pub role_id: u64,
    pub role: String,
    /// The new role; `None` removes the credit.
    pub new_role: Option<(u64, String)>,
}

/// The items of the asked corrections (pure); every problem reported.
pub fn credit_items(
    asked: &[CreditRequest],
    credits: &[TitleContributorModel],
    roles: &[(u64, String)],
) -> Result<Vec<Value>, Vec<FieldError>> {
    if asked.len() > MAX_CONTRIBUTORS {
        return Err(vec![FieldError {
            field: "credits".into(),
            problem: FieldProblem::TooManyContributors { count: asked.len() },
        }]);
    }
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let mut errors = Vec::new();
    for (i, ask) in asked.iter().enumerate() {
        match credit_item(ask, credits, roles, &mut seen) {
            Ok(item) => items.push(item),
            Err(problem) => errors.push(FieldError { field: format!("credits[{}]", i + 1), problem }),
        }
    }
    if errors.is_empty() { Ok(items) } else { Err(errors) }
}

fn credit_item(
    ask: &CreditRequest,
    credits: &[TitleContributorModel],
    roles: &[(u64, String)],
    seen: &mut HashSet<u64>,
) -> Result<Value, FieldProblem> {
    let credit = credits
        .iter()
        .find(|c| c.id == ask.credit_id)
        .ok_or(FieldProblem::UnknownCredit { credit_id: ask.credit_id })?;
    if !seen.insert(credit.id) {
        return Err(FieldProblem::CreditTwice);
    }
    let mut item = json!({
        "line": "credit", "field": "contributors", "action": "remove",
        "credit_id": credit.id, "contributor_id": credit.contributor_id,
        "name": credit.contributor_name, "role_id": credit.role_id, "role": credit.role_name,
    });
    match (&ask.role, ask.remove) {
        (None, true) => {}
        (Some(role), false) => {
            let (id, name) = roles
                .iter()
                .find(|(_, known)| same_name(known, role))
                .ok_or_else(|| FieldProblem::UnknownRole { role: echo_key(role) })?;
            if *id == credit.role_id {
                return Err(FieldProblem::SameRole);
            }
            item["action"] = json!("role");
            item["new_role_id"] = json!(id);
            item["new_role"] = json!(name);
        }
        _ => return Err(FieldProblem::RemoveOrRole),
    }
    Ok(item)
}

/// Parse a stored correction (pure); `None` for any other shape.
pub fn parse_credit(v: &Value) -> Option<StoredCredit> {
    if v.get("line")? != "credit" || v.get("field")? != "contributors" {
        return None;
    }
    let id = |k: &str| v.get(k).and_then(Value::as_u64);
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let new_role = match v.get("action")?.as_str()? {
        "remove" => None,
        "role" => Some((id("new_role_id")?, text("new_role")?)),
        _ => return None,
    };
    Some(StoredCredit {
        credit_id: id("credit_id")?,
        contributor_id: id("contributor_id")?,
        name: text("name")?,
        role_id: id("role_id")?,
        role: text("role")?,
        new_role,
    })
}

/// What a correction does, in the reader's language.
pub fn describe(c: &StoredCredit, loc: &str) -> String {
    match &c.new_role {
        None => rust_i18n::t!(
            "proposals.contributor_remove",
            locale = loc,
            name = c.name.as_str(),
            role = c.role.as_str()
        ),
        Some((_, new)) => rust_i18n::t!(
            "proposals.contributor_role",
            locale = loc,
            name = c.name.as_str(),
            old = c.role.as_str(),
            new = new.as_str()
        ),
    }
    .to_string()
}

/// Lock the corrected credits of title `title_id`; whether each is still
/// the one the agent saw (live, same title, contributor and role). The
/// contributors first, then the credits, each by primary key in ascending
/// order. A contributor merge (story 23-4) may still deadlock with the title
/// held here: both start again.
pub async fn unchanged_in(
    conn: &mut MySqlConnection,
    title_id: u64,
    credits: &[StoredCredit],
) -> Result<bool, AppError> {
    let mut contributors: Vec<u64> = credits.iter().map(|c| c.contributor_id).collect();
    contributors.sort_unstable();
    contributors.dedup();
    for id in contributors {
        if !CreditCorrectionModel::share_contributor_in(conn, id).await? {
            return Ok(false);
        }
    }
    let mut sorted: Vec<&StoredCredit> = credits.iter().collect();
    sorted.sort_unstable_by_key(|c| c.credit_id);
    for c in sorted {
        let live = CreditCorrectionModel::lock_live_credit_in(conn, c.credit_id).await?;
        if live != Some((title_id, c.contributor_id, c.role_id)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Write the corrections (credits locked by [`unchanged_in`]). The old
/// credit is removed; a new role is a credit of its own, or the one the
/// contributor already has in that role.
pub async fn apply_in(
    conn: &mut MySqlConnection,
    title_id: u64,
    credits: &[StoredCredit],
) -> Result<(), AppError> {
    // Every removal first: two credits of one contributor may swap roles.
    for c in credits {
        CreditCorrectionModel::remove_in(conn, c.credit_id).await?;
    }
    for c in credits {
        let Some((role_id, _)) = c.new_role else { continue };
        match TitleContributorModel::add_to_title_in(conn, title_id, c.contributor_id, role_id).await {
            Ok(()) => {}
            Err(AppError::BadRequest(code)) if code == "DUPLICATE_CONTRIBUTOR_ROLE" => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credit(id: u64, contributor_id: u64, name: &str, role_id: u64, role: &str) -> TitleContributorModel {
        TitleContributorModel {
            id,
            title_id: 1,
            contributor_id,
            role_id,
            contributor_name: name.into(),
            role_name: role.into(),
        }
    }

    fn ask(credit_id: u64, remove: bool, role: Option<&str>) -> CreditRequest {
        CreditRequest { credit_id, remove, role: role.map(Into::into) }
    }

    #[test]
    fn a_correction_is_stored_and_read_back() {
        let credits = [credit(5, 50, "Uderzo", 1, "Auteur"), credit(6, 60, "X", 1, "Auteur")];
        let roles = [(1, "Auteur".to_string()), (2, "Illustrateur".to_string())];
        let items =
            credit_items(&[ask(5, false, Some("illustrateur")), ask(6, true, None)], &credits, &roles).unwrap();
        let role = parse_credit(&items[0]).unwrap();
        assert_eq!(role.new_role, Some((2, "Illustrateur".to_string())));
        assert_eq!(describe(&role, "en"), "Uderzo: Auteur → Illustrateur");
        assert_eq!(describe(&role, "fr"), "Uderzo : Auteur → Illustrateur");
        let gone = parse_credit(&items[1]).unwrap();
        assert_eq!((gone.credit_id, gone.new_role.clone()), (6, None));
        assert_eq!(describe(&gone, "de"), "X (Auteur) entfernen");
        assert_eq!(describe(&gone, "it"), "Rimuovi X (Auteur)");
    }

    #[test]
    fn every_wrong_correction_is_named() {
        let credits = [credit(5, 50, "Uderzo", 1, "Auteur")];
        let roles = [(1, "Auteur".to_string())];
        let errors = credit_items(
            &[
                ask(9, true, None),
                ask(5, false, None),
                ask(5, true, None),
            ],
            &credits,
            &roles,
        )
        .unwrap_err();
        assert_eq!(errors[0].problem, FieldProblem::UnknownCredit { credit_id: 9 });
        assert_eq!(errors[1].problem, FieldProblem::RemoveOrRole);
        assert_eq!(errors[2].problem, FieldProblem::CreditTwice);
        for (request, problem) in [
            (ask(5, true, Some("Auteur")), FieldProblem::RemoveOrRole),
            (ask(5, false, Some("AUTEUR")), FieldProblem::SameRole),
            (ask(5, false, Some("Nope")), FieldProblem::UnknownRole { role: "Nope".into() }),
        ] {
            assert_eq!(credit_items(&[request], &credits, &roles).unwrap_err()[0].problem, problem);
        }
    }

    #[test]
    fn only_the_exact_shape_is_read() {
        let good = json!({"line": "credit", "field": "contributors", "action": "remove", "credit_id": 5,
            "contributor_id": 50, "name": "U", "role_id": 1, "role": "A"});
        assert!(parse_credit(&good).is_some());
        for (key, value) in [
            ("line", json!("field")),
            ("field", json!("title")),
            ("action", json!("delete")),
            ("action", json!("role")),
            ("credit_id", json!("5")),
            ("contributor_id", json!(null)),
        ] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(parse_credit(&bad).is_none(), "{bad}");
        }
    }
}
