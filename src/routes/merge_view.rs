//! Stories 23-4 and 23-5 (#591) — what the two merge pages (contributors,
//! titles) show alike: the search field and one line of the comparison.

use crate::services::contributor_merge::{Side, preselected};

/// The search field of the duplicate (`components/merge_search.html`).
pub struct MergeSearch {
    pub label: String,
    pub choose: String,
    /// The page was asked for without a usable duplicate.
    pub refused: bool,
    pub continue_label: String,
}

/// The alternative text of each side's image.
pub struct ImageAlts {
    pub kept: String,
    pub duplicate: String,
}

/// One line of the comparison (`components/merge_field_row.html`).
pub struct FieldView {
    /// The form's field, `name` for instance.
    pub field: &'static str,
    pub label: String,
    pub kept: String,
    pub duplicate: String,
    /// The values differ: a choice is offered (D20).
    pub choice: bool,
    pub duplicate_preselected: bool,
    /// The values are addresses of images: their alternative texts.
    pub image_alts: Option<ImageAlts>,
    /// The label of a third choice, both values.
    pub both: Option<String>,
}

impl FieldView {
    pub fn text(field: &'static str, label: String, kept: &str, duplicate: &str) -> Self {
        FieldView {
            field,
            label,
            kept: kept.to_string(),
            duplicate: duplicate.to_string(),
            choice: kept != duplicate,
            duplicate_preselected: preselected(kept, duplicate) == Side::Duplicate,
            image_alts: None,
            both: None,
        }
    }
}

/// Both records shown, nothing to choose.
pub fn without_choices(fields: &mut [FieldView]) {
    for f in fields {
        f.choice = false;
        f.both = None;
    }
}
