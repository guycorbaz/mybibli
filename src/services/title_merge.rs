//! Story 23-5 (#591) — compare two titles before a merge: which pairs are
//! refused, what each record holds, and what follows the kept title.
//!
//! Nothing is written here; the merge itself is story 23-6.

use std::collections::BTreeSet;

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::contributor::TitleContributorModel;
use crate::models::genre::GenreModel;
use crate::models::label::{LabelModel, LabelTarget};
use crate::models::loan::LoanModel;
use crate::models::media_type::MediaType;
use crate::models::series::{TitleSeriesAssignment, TitleSeriesModel};
use crate::models::title::TitleModel;
use crate::models::title_tome::TitleTomeModel;
use crate::models::volume::VolumeModel;

/// Why two titles are never merged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Two different codes: two editions (D5, D12). The code's name.
    Code(&'static str),
    /// Two media types that are not both printed (D12).
    Media,
}

/// A code as it is compared: without separators, an ISBN-10 as its ISBN-13,
/// a 12-digit UPC as the EAN-13 it is. `None` when there is none.
fn comparable(name: &str, code: Option<&str>) -> Option<String> {
    let code = code?.trim();
    let form = match name {
        "ISBN" => crate::utils::isbn_lookup_form(code),
        _ => crate::utils::identifier_without_separators(code)?.to_uppercase(),
    };
    match form.len() {
        0 => None,
        12 if name == "UPC" => Some(format!("0{form}")),
        _ => Some(form),
    }
}

/// The rules of a merge (D5, D12). Equal codes, or one missing, are accepted.
pub fn refusal(kept: &TitleModel, duplicate: &TitleModel) -> Option<Refusal> {
    for (name, a, b) in [
        ("ISBN", &kept.isbn, &duplicate.isbn),
        ("ISSN", &kept.issn, &duplicate.issn),
        ("UPC", &kept.upc, &duplicate.upc),
    ] {
        if let (Some(a), Some(b)) = (comparable(name, a.as_deref()), comparable(name, b.as_deref()))
            && a != b
        {
            return Some(Refusal::Code(name));
        }
    }
    let print = |t: &TitleModel| t.media_type.parse::<MediaType>().is_ok_and(MediaType::is_print);
    (kept.media_type != duplicate.media_type && !(print(kept) && print(duplicate))).then_some(Refusal::Media)
}

/// One title with what the comparison shows of it.
#[derive(Debug, Clone)]
pub struct Record {
    pub title: TitleModel,
    pub genre_name: String,
    pub contributors: Vec<TitleContributorModel>,
    pub series: Vec<TitleSeriesAssignment>,
    /// The tome number found in a source's title, while in no series: a hint.
    pub detected_tome: Option<i32>,
}

impl Record {
    async fn load(pool: &DbPool, id: u64) -> Result<Option<Record>, AppError> {
        let Some(title) = TitleModel::find_by_id(pool, id).await? else {
            return Ok(None);
        };
        let series = TitleSeriesModel::find_by_title(pool, id).await?;
        let detected_tome =
            if series.is_empty() { TitleTomeModel::detected_tome(pool, id).await? } else { None };
        Ok(Some(Record {
            genre_name: GenreModel::find_name_by_id(pool, title.genre_id).await?,
            contributors: TitleContributorModel::find_by_title(pool, id).await?,
            series,
            detected_tome,
            title,
        }))
    }

    /// Who is credited, in which role.
    fn credits(&self) -> BTreeSet<(u64, u64)> {
        self.contributors.iter().map(|c| (c.contributor_id, c.role_id)).collect()
    }
}

/// A volume that follows the kept title, with its loan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovingVolume {
    pub label: String,
    pub location: Option<String>,
    pub borrower: Option<String>,
}

/// Both titles side by side.
#[derive(Debug, Clone)]
pub struct Comparison {
    pub kept: Record,
    pub duplicate: Record,
    pub refusal: Option<Refusal>,
    /// What moves to the kept title (D11): the duplicate's volumes, its
    /// places in series the kept title is not in, the labels it adds.
    pub volumes: Vec<MovingVolume>,
    pub series: Vec<TitleSeriesAssignment>,
    pub labels: Vec<String>,
}

impl Comparison {
    /// The same people in the same roles, whatever the order.
    pub fn same_contributors(&self) -> bool {
        self.kept.credits() == self.duplicate.credits()
    }

    /// Whether keeping both lists differs from keeping one of them.
    pub fn both_contributors(&self) -> bool {
        let (kept, duplicate) = (self.kept.credits(), self.duplicate.credits());
        !kept.is_subset(&duplicate) && !duplicate.is_subset(&kept)
    }
}

/// The two live titles, or `None` when one is missing or both are the same.
pub async fn compare(pool: &DbPool, kept: u64, duplicate: u64) -> Result<Option<Comparison>, AppError> {
    if kept == duplicate {
        return Ok(None);
    }
    let (Some(k), Some(d)) = (Record::load(pool, kept).await?, Record::load(pool, duplicate).await?) else {
        return Ok(None);
    };
    let mut volumes = Vec::new();
    for v in VolumeModel::find_by_title(pool, duplicate).await? {
        let loan = LoanModel::active_loan_with_borrower_for_volume(pool, v.id).await?;
        volumes.push(MovingVolume {
            label: v.label,
            location: v.location_path.or(v.location_name),
            borrower: loan.map(|l| l.borrower_name),
        });
    }
    let own_labels: BTreeSet<u64> =
        LabelModel::list_for(pool, LabelTarget::Title(kept)).await?.into_iter().map(|l| l.id).collect();
    let labels = LabelModel::list_for(pool, LabelTarget::Title(duplicate))
        .await?
        .into_iter()
        .filter(|l| !own_labels.contains(&l.id))
        .map(|l| l.name)
        .collect();
    let series = d
        .series
        .iter()
        .filter(|s| k.series.iter().all(|own| own.series_id != s.series_id))
        .cloned()
        .collect();
    Ok(Some(Comparison { refusal: refusal(&k.title, &d.title), kept: k, duplicate: d, volumes, series, labels }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(media_type: &str, codes: serde_json::Value) -> TitleModel {
        let mut row = serde_json::json!({
            "id": 1, "title": "T", "language": "fr", "media_type": media_type, "genre_id": 1, "version": 1
        });
        row.as_object_mut().unwrap().extend(codes.as_object().unwrap().clone());
        serde_json::from_value(row).unwrap()
    }

    #[test]
    fn different_codes_are_different_editions() {
        let none = serde_json::json!({});
        for (a, b, expected) in [
            (serde_json::json!({"isbn": "9782070360246"}), serde_json::json!({"isbn": "9780134685991"}), Some("ISBN")),
            // The same book: an ISBN-10, separators, or no code at all.
            (serde_json::json!({"isbn": "9782070360246"}), serde_json::json!({"isbn": "2-07-036024-5"}), None),
            (serde_json::json!({"isbn": "9782070360246"}), serde_json::json!({"isbn": "978-2-07-036024-6"}), None),
            (serde_json::json!({"isbn": "9782070360246"}), none.clone(), None),
            (serde_json::json!({"isbn": "9782070360246"}), serde_json::json!({"isbn": " "}), None),
            (none.clone(), none.clone(), None),
            (serde_json::json!({"issn": "0378-5955"}), serde_json::json!({"issn": "2434-561X"}), Some("ISSN")),
            (serde_json::json!({"issn": "2434-561x"}), serde_json::json!({"issn": "2434561X"}), None),
            (serde_json::json!({"upc": "036000291452"}), serde_json::json!({"upc": "0036000291452"}), None),
            (serde_json::json!({"upc": "036000291452"}), serde_json::json!({"upc": "012345678905"}), Some("UPC")),
        ] {
            let (kept, duplicate) = (title("book", a.clone()), title("book", b.clone()));
            assert_eq!(refusal(&kept, &duplicate), expected.map(Refusal::Code), "{a} / {b}");
            assert_eq!(refusal(&duplicate, &kept), expected.map(Refusal::Code), "{b} / {a}");
        }
    }

    #[test]
    fn only_printed_media_types_mix() {
        for (a, b, refused) in [
            ("book", "bd", false),
            ("magazine", "report", false),
            ("dvd", "dvd", false),
            ("book", "dvd", true),
            ("cd", "dvd", true),
        ] {
            let none = || serde_json::json!({});
            assert_eq!(refusal(&title(a, none()), &title(b, none())).is_some(), refused, "{a} / {b}");
        }
    }
}
