//! Story 23-5 (#591) — compare two titles before a merge: which pairs are
//! refused, what each record holds, and what follows the kept title. Then
//! (story 23-6) merge them: see [`merge`].
//!
//! **Locks (Rule #22), each by primary key:** the duplicate's series, then
//! both titles, lowest id first (the order of the series proposals), then
//! what belongs to the duplicate. A volume, a credit, a place or a label
//! cannot be added to a locked title: its foreign key waits. A deadlock
//! re-runs the whole merge.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::admin_audit::AdminAuditModel;
use crate::models::contributor::TitleContributorModel;
use crate::models::contributor_merge::ContributorMergeModel;
use crate::models::expected_tome::ExpectedTomeModel;
use crate::models::genre::GenreModel;
use crate::models::label::{LabelModel, LabelTarget};
use crate::models::loan::LoanModel;
use crate::models::media_type::MediaType;
use crate::models::series::{TitleSeriesAssignment, TitleSeriesModel};
use crate::models::title::TitleModel;
use crate::models::title_merge::{TitleCreditRow, TitleMergeModel};
use crate::models::title_tome::TitleTomeModel;
use crate::models::volume::VolumeModel;
use crate::services::cover_consistency::{Actor, local_cover_id};
use crate::services::cover_staging;
use crate::services::proposals::ProposalService;
use crate::services::soft_delete::SoftDeleteService;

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
    fn credits(&self) -> Credits {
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

/// Who is credited, in which role: `(contributor, role)`.
pub type Credits = BTreeSet<(u64, u64)>;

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
    /// What the page posts back, see [`shown_state`].
    pub fn shown_state(&self) -> String {
        shown_state((&self.kept.title, &self.kept.credits()), (&self.duplicate.title, &self.duplicate.credits()))
    }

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

/// Attempts of a merge on a deadlock.
const MERGE_MAX_ATTEMPTS: usize = 3;

/// The fields of the page with the columns each one stands for. The
/// contributors and the cover are not plain columns: see [`merge_in`].
const FIELDS: [(&str, &[&str]); 24] = [
    ("title", &["title"]),
    ("subtitle", &["subtitle"]),
    ("original_title", &["original_title"]),
    ("statement_of_responsibility", &["statement_of_responsibility"]),
    ("media_type", &["media_type"]),
    ("genre", &["genre_id"]),
    ("language", &["language"]),
    ("isbn", &["isbn"]),
    ("issn", &["issn"]),
    ("upc", &["upc"]),
    ("publisher", &["publisher"]),
    ("publication_date", &["publication_date"]),
    ("edition_statement", &["edition_statement"]),
    ("collection", &["collection_title", "collection_number"]),
    ("dewey_code", &["dewey_code"]),
    ("page_count", &["page_count"]),
    ("track_count", &["track_count"]),
    ("total_duration", &["total_duration"]),
    ("age_rating", &["age_rating"]),
    ("issue_number", &["issue_number"]),
    ("description", &["description"]),
    ("general_note", &["general_note"]),
    ("cover", &["cover_image_url"]),
    ("contributors", &[]),
];

/// Whose value stays for a field; both lists for the contributors only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Kept,
    Duplicate,
    Both,
}

impl Choice {
    pub fn as_str(self) -> &'static str {
        match self {
            Choice::Kept => "kept",
            Choice::Duplicate => "duplicate",
            Choice::Both => "both",
        }
    }
}

/// The choices of the page, by field. A field absent keeps the kept title's.
pub type Choices = BTreeMap<&'static str, Choice>;

/// Read the posted choices; `None` for an unknown field or side.
pub fn parse_choices<'a>(posted: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<Choices> {
    posted
        .into_iter()
        .map(|(field, side)| {
            let (field, _) = FIELDS.iter().find(|(name, _)| *name == field)?;
            let choice = match side {
                "kept" => Choice::Kept,
                "duplicate" => Choice::Duplicate,
                "both" if *field == "contributors" => Choice::Both,
                _ => return None,
            };
            Some((*field, choice))
        })
        .collect()
}

/// What the administrator confirmed.
#[derive(Debug, Clone)]
pub struct MergeRequest {
    pub kept_id: u64,
    pub kept_version: i32,
    pub duplicate_id: u64,
    pub duplicate_version: i32,
    /// [`shown_state`] of the page: what has a choice and moves no version.
    pub shown: String,
    pub choices: Choices,
}

/// The credits and the covers of both titles, as the page shows them (pure).
/// A credit added or removed, a cover stored by the background fetch: none
/// of them moves the title's version, yet each one changes the choices.
pub fn shown_state(kept: (&TitleModel, &Credits), duplicate: (&TitleModel, &Credits)) -> String {
    use sha2::{Digest, Sha256};
    let side = |(title, credits): (&TitleModel, &Credits)| {
        serde_json::json!([title.cover_image_url.as_deref().unwrap_or_default(), credits]).to_string()
    };
    format!("{:x}", Sha256::digest(format!("{}{}", side(kept), side(duplicate))))
}

/// What a merge did, for the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// The kept title's name after the merge.
    pub kept_name: String,
    pub duplicate_name: String,
    /// The duplicate's cover was chosen and could not be copied.
    pub cover_failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    Merged(Merged),
    /// A record is gone or changed since the page was shown: nothing written.
    Changed,
    /// The pair is never merged: nothing written.
    Refused(Refusal),
}

/// The committed part of a merge, with what is left to do.
struct Committed {
    merged: Merged,
    /// Set when the duplicate's cover file is to be copied.
    copy_cover: Option<CoverBefore>,
}

/// The kept title's cover before the merge.
struct CoverBefore {
    address: Option<String>,
    /// Already marked as set by hand.
    hand_set: bool,
}

enum Attempt {
    Done(Committed),
    Stopped(MergeOutcome),
}

/// Merge the duplicate into the kept title (D1, D2, D11, D20). Runs in its
/// own task, in the request's maintenance scope: a closed tab never leaves a
/// merge without its cover.
pub async fn merge(
    pool: &DbPool,
    covers_dir: &Path,
    request: MergeRequest,
    actor: Actor,
) -> Result<MergeOutcome, AppError> {
    let (pool, covers_dir): (DbPool, PathBuf) = (pool.clone(), covers_dir.to_path_buf());
    let scope = crate::services::maintenance::current_scope();
    tokio::spawn(crate::services::maintenance::rescoped(scope, async move {
        merge_and_finish(&pool, &covers_dir, &request, &actor).await
    }))
    .await
    .map_err(|e| AppError::Internal(format!("title merge task: {e}")))?
}

async fn merge_and_finish(
    pool: &DbPool,
    covers_dir: &Path,
    request: &MergeRequest,
    actor: &Actor,
) -> Result<MergeOutcome, AppError> {
    // Held to the end, the cover and the proposals included: a restore waits
    // for the merge, even once the request is gone, or the merge never starts.
    let Some(_permit) = crate::services::maintenance::write_permit() else {
        return Err(AppError::Internal("title merge refused: a restore started".to_string()));
    };
    let mut attempt = 0;
    let committed = loop {
        attempt += 1;
        match merge_once(pool, request, actor).await {
            Err(AppError::Database(e))
                if attempt < MERGE_MAX_ATTEMPTS && crate::services::acceptance::is_deadlock(&e) =>
            {
                tracing::warn!(kept = request.kept_id, duplicate = request.duplicate_id, attempt, "Title merge deadlocked; retrying");
            }
            Err(e) => return Err(e),
            Ok(Attempt::Stopped(outcome)) => return Ok(outcome),
            Ok(Attempt::Done(committed)) => break committed,
        }
    };
    let mut merged = committed.merged;
    if let Some(before) = &committed.copy_cover {
        merged.cover_failed = !install_cover(pool, covers_dir, request, before).await;
    }
    outdate_proposals(pool, request.duplicate_id).await;
    Ok(MergeOutcome::Merged(merged))
}

async fn merge_once(pool: &DbPool, request: &MergeRequest, actor: &Actor) -> Result<Attempt, AppError> {
    let (kept_id, duplicate_id) = (request.kept_id, request.duplicate_id);
    let changed = Ok(Attempt::Stopped(MergeOutcome::Changed));
    if kept_id == duplicate_id {
        return changed;
    }
    // Before the transaction: a plain read inside it would fix what the later
    // ones see, before the locks are held.
    let series_ids = TitleMergeModel::series_ids(pool, duplicate_id).await?;
    let credit_ids = TitleMergeModel::credit_ids(pool, kept_id, duplicate_id).await?;

    let mut tx = pool.begin().await?;
    let live_series: BTreeSet<u64> =
        ExpectedTomeModel::lock_series_ids_in(&mut tx, &series_ids).await?.into_iter().map(|s| s.id).collect();
    let first = TitleModel::find_by_id_in(&mut tx, kept_id.min(duplicate_id), true).await?;
    let second = TitleModel::find_by_id_in(&mut tx, kept_id.max(duplicate_id), true).await?;
    // A dropped transaction is rolled back: nothing was written.
    let (Some(first), Some(second)) = (first, second) else {
        return changed;
    };
    let (kept, duplicate) = if first.id == kept_id { (first, second) } else { (second, first) };
    if kept.version != request.kept_version || duplicate.version != request.duplicate_version {
        return changed;
    }
    if let Some(refusal) = refusal(&kept, &duplicate) {
        return Ok(Attempt::Stopped(MergeOutcome::Refused(refusal)));
    }
    // The credits, before the first plain read: neither a removal by hand nor
    // a merge of contributors changes them from here on.
    for id in credit_ids {
        ContributorMergeModel::lock_credit_in(&mut tx, id).await?;
    }
    let own_credits = TitleMergeModel::credits_in(&mut tx, kept_id).await?;
    let their_credits = TitleMergeModel::credits_in(&mut tx, duplicate_id).await?;
    let people = |rows: &[TitleCreditRow]| -> Credits { rows.iter().map(|c| (c.contributor_id, c.role_id)).collect() };
    if shown_state((&kept, &people(&own_credits)), (&duplicate, &people(&their_credits))) != request.shown {
        return changed;
    }
    let places = TitleMergeModel::places_in(&mut tx, duplicate_id).await?;
    if places.iter().any(|p| !series_ids.contains(&p.series_id)) {
        return changed;
    }

    let (mut volumes, mut series_moved) = (0, BTreeSet::new());
    for (id, live) in TitleMergeModel::volumes_in(&mut tx, duplicate_id).await? {
        if TitleMergeModel::move_volume_in(&mut tx, id, duplicate_id, kept_id).await? && live {
            volumes += 1;
        }
    }

    // Only in series the kept title is not in (D11).
    let own = TitleMergeModel::places_in(&mut tx, kept_id).await?;
    let mut held: BTreeSet<(u64, i32)> = own.iter().map(|p| (p.series_id, p.position_number)).collect();
    for p in &places {
        if !live_series.contains(&p.series_id) || own.iter().any(|o| o.series_id == p.series_id) {
            continue;
        }
        let n = p.position_number;
        if p.is_omnibus {
            TitleSeriesModel::assign_omnibus_in(&mut tx, kept_id, p.series_id, n, n).await?;
        } else {
            TitleSeriesModel::assign_in(&mut tx, kept_id, p.series_id, n).await?;
        }
        held.insert((p.series_id, n));
        series_moved.insert(p.series_id);
    }
    // A tome is settled by a title that holds its position; the others read
    // as gaps again, as for any title in the Trash.
    for tome in TitleMergeModel::settled_tomes_in(&mut tx, duplicate_id).await? {
        if live_series.contains(&tome.series_id) && held.contains(&(tome.series_id, tome.position)) {
            ExpectedTomeModel::mark_settled_in(&mut tx, tome.id, kept_id).await?;
        }
    }

    let own_labels = TitleMergeModel::label_ids_in(&mut tx, kept_id).await?;
    let mut labels = 0;
    for label in TitleMergeModel::label_ids_in(&mut tx, duplicate_id).await? {
        if !own_labels.contains(&label) {
            LabelModel::attach_in(&mut tx, LabelTarget::Title(kept_id), label).await?;
            labels += 1;
        }
    }

    merge_credits(&mut tx, request, &own_credits, &their_credits).await?;

    let differing = differing_fields(&kept, &duplicate)?;
    let chosen = |field: &str| request.choices.get(field).copied();
    let takes_cover = differing.contains("cover") && chosen("cover") == Some(Choice::Duplicate);
    let copy_cover =
        takes_cover && duplicate.cover_image_url.as_deref().and_then(local_cover_id).is_some();
    let (mut columns, mut by_hand): (Vec<&'static str>, Vec<&str>) = (Vec::new(), Vec::new());
    for (field, field_columns) in FIELDS {
        if !differing.contains(field) {
            continue;
        }
        // A choice between two values is a decision by hand (D20).
        if chosen(field).is_some() {
            by_hand.extend(field_columns);
        }
        // A local cover is a file: copied after the commit, under its own name.
        if chosen(field) == Some(Choice::Duplicate) && !(field == "cover" && copy_cover) {
            columns.extend(field_columns);
        }
    }
    // Not a plain column, hence not in `differing`: the page offers it only
    // when the lists differ. Marked, no download adds a credit back (23-9);
    // the duplicate's own mark follows for the same reason.
    if chosen("contributors").is_some()
        || duplicate.parsed_manually_edited_fields().iter().any(|f| f == "contributors")
    {
        by_hand.push("contributors");
    }
    let marks = if by_hand.is_empty() {
        kept.manually_edited_fields.clone()
    } else {
        Some(kept.manually_edited_with(&by_hand))
    };
    TitleMergeModel::copy_columns_in(&mut tx, kept_id, duplicate_id, &columns, marks.as_deref()).await?;

    TitleMergeModel::close_retry_in(&mut tx, duplicate_id).await?;
    SoftDeleteService::soft_delete_in(&mut tx, "titles", duplicate_id).await?;

    let kept_name = if columns.contains(&"title") { &duplicate.title } else { &kept.title }.clone();
    AdminAuditModel::insert_in(
        &mut tx,
        actor.user_id,
        "title_merge",
        Some("titles"),
        Some(kept_id),
        Some(serde_json::json!({
            "kept_id": kept_id,
            "kept_title_before": kept.title,
            "kept_title": kept_name,
            "absorbed_id": duplicate_id,
            "absorbed_title": duplicate.title,
            "choices": request.choices,
            "volumes_moved": volumes,
            "series_moved": series_moved,
            "labels_added": labels,
            "user_username": actor.username,
            "user_role": actor.role,
        })),
    )
    .await?;
    tx.commit().await?;
    tracing::info!(kept_id, duplicate_id, volumes, labels, "Titles merged");
    Ok(Attempt::Done(Committed {
        merged: Merged { kept_name, duplicate_name: duplicate.title, cover_failed: false },
        copy_cover: copy_cover.then(|| CoverBefore {
            hand_set: kept.parsed_manually_edited_fields().iter().any(|f| f == "cover_image_url"),
            address: kept.cover_image_url,
        }),
    }))
}

/// The contributors, chosen as a whole list (D11).
async fn merge_credits(
    conn: &mut sqlx::MySqlConnection,
    request: &MergeRequest,
    own: &[TitleCreditRow],
    theirs: &[TitleCreditRow],
) -> Result<(), AppError> {
    let choice = request.choices.get("contributors").copied().unwrap_or(Choice::Kept);
    if choice == Choice::Kept {
        return Ok(());
    }
    if choice == Choice::Duplicate {
        for c in own {
            if !theirs.iter().any(|t| (t.contributor_id, t.role_id) == (c.contributor_id, c.role_id)) {
                ContributorMergeModel::set_credit_live_in(conn, c.id, false).await?;
            }
        }
    }
    for t in theirs {
        TitleMergeModel::add_credit_in(conn, request.kept_id, t.contributor_id, t.role_id).await?;
    }
    Ok(())
}

/// The fields whose stored values differ; an empty text is no value.
fn differing_fields(kept: &TitleModel, duplicate: &TitleModel) -> Result<BTreeSet<&'static str>, AppError> {
    let values = |t: &TitleModel| {
        serde_json::to_value(t).map_err(|e| AppError::Internal(format!("title {}: {e}", t.id)))
    };
    let (a, b) = (values(kept)?, values(duplicate)?);
    let value = |v: &serde_json::Value, column: &str| match &v[column] {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    Ok(FIELDS
        .iter()
        .filter(|(_, columns)| columns.iter().any(|c| value(&a, c) != value(&b, c)))
        .map(|(field, _)| *field)
        .collect())
}

/// Give the kept title the duplicate's cover; `false` (logged) when it
/// fails: the kept title then keeps the cover it had.
async fn install_cover(pool: &DbPool, covers_dir: &Path, request: &MergeRequest, before: &CoverBefore) -> bool {
    let kept_id = request.kept_id;
    match replace_cover(pool, covers_dir, request, before).await {
        Ok(()) => return true,
        Err(e) => tracing::error!(kept_id, error = %e, "Merged cover not copied"),
    }
    // Without the mark, a download may still bring a cover.
    if !before.hand_set
        && let Err(e) = TitleModel::unmark_manually_edited(pool, kept_id, "cover_image_url").await
    {
        tracing::warn!(kept_id, error = %e, "Hand-set cover mark not removed");
    }
    false
}

/// The file and its address, under the title's lock like every cover write.
/// A cover set by hand since the commit is the later decision: it stays.
async fn replace_cover(
    pool: &DbPool,
    covers_dir: &Path,
    request: &MergeRequest,
    before: &CoverBefore,
) -> Result<(), AppError> {
    let kept_id = request.kept_id;
    let mut tx = pool.begin().await?;
    let kept = TitleModel::find_by_id_in(&mut tx, kept_id, true)
        .await?
        .ok_or_else(|| AppError::Internal("the merged title is gone".to_string()))?;
    if kept.cover_image_url != before.address {
        return Ok(());
    }
    let address = crate::services::cover_acceptance::cache_busted(
        &format!("/covers/{kept_id}.jpg"),
        chrono::Utc::now().timestamp(),
    );
    TitleModel::set_cover_url_in(&mut tx, kept_id, &address).await?;
    cover_staging::copy_cover(covers_dir, request.duplicate_id, kept_id)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    tx.commit().await?;
    Ok(())
}

/// Mark the proposals pending on the absorbed title outdated (D13), one
/// transaction each: a decision locks the proposal before the title, the
/// reverse of the merge. One that fails is found outdated when it is decided.
async fn outdate_proposals(pool: &DbPool, duplicate_id: u64) {
    let ids = match TitleMergeModel::pending_proposals(pool, duplicate_id).await {
        Ok(ids) => ids,
        Err(e) => {
            tracing::warn!(duplicate_id, error = %e, "Proposals of a merged title not read");
            return;
        }
    };
    for id in ids {
        if let Err(e) = outdate_proposal(pool, id).await {
            tracing::warn!(proposal_id = id, error = %e, "Proposal of a merged title not marked outdated");
        }
    }
}

async fn outdate_proposal(pool: &DbPool, id: u64) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    ProposalService::check_staleness_in(&mut tx, id).await.map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_names_a_known_field_and_side() {
        let ok = parse_choices([("title", "duplicate"), ("contributors", "both"), ("isbn", "kept")]).unwrap();
        assert_eq!(ok["title"], Choice::Duplicate);
        assert_eq!(ok["contributors"], Choice::Both);
        for bad in [("deleted_at", "kept"), ("title", "both"), ("title", "x"), ("genre_id", "kept"), ("", "")] {
            assert_eq!(parse_choices([bad]), None, "{bad:?}");
        }
    }

    /// Every column of a title is a field of the merge, or named here.
    #[test]
    fn every_column_is_a_field() {
        let row = serde_json::to_value(title("book", serde_json::json!({}))).unwrap();
        let fields: BTreeSet<&str> = FIELDS.iter().flat_map(|(_, c)| c.iter().copied()).collect();
        for column in row.as_object().unwrap().keys() {
            let expected = !["id", "version", "manually_edited_fields"].contains(&column.as_str());
            assert_eq!(fields.contains(column.as_str()), expected, "{column}");
        }
    }

    #[test]
    fn an_empty_text_equals_no_value() {
        let a = title("book", serde_json::json!({"subtitle": "", "page_count": 12}));
        let b = title("book", serde_json::json!({"page_count": 13, "collection_number": "4"}));
        assert_eq!(differing_fields(&a, &b).unwrap(), BTreeSet::from(["collection", "page_count"]));
    }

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
