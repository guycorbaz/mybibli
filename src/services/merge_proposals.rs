//! Story 23-11 (#591) — merge proposals: the agent names two records that
//! describe the same title, or the same contributor, and which one to keep.
//!
//! The agent proposes the pair only (D6). An administrator (D7) sees the
//! comparison of stories 23-4 / 23-5 on the proposal's page, chooses each
//! value there, and accepts by merging: `title_merge::merge` and
//! `contributor_merge::merge` record the decision in the merge's own
//! transaction ([`lock_in`], then [`accept_in`]).
//!
//! ## Item shape
//!
//! Two items, the kept record first, each targeting its record:
//!
//! ```json
//! {"line": "merge_kept", "name": "Astérix le Gaulois", "note": "…" | null}
//! {"line": "merge_duplicate", "name": "Asterix le Gaulois"}
//! ```
//!
//! `name` is the record's name at filing. A record edited or deleted since
//! the filing outdates the proposal (`proposals::version_counts`): seen when its
//! page is opened ([`outdate_if_moved`]), and again under the merge's locks.
//!
//! Equivalence: `merge:<table>/<lowest id>+<highest id>`, so a rejection
//! blocks the pair in both directions.
//!
//! **Locks (Rule #22), each by primary key:** the proposal, then those of
//! the merge. A deadlock re-runs the whole merge.

use std::fmt;

use serde_json::{Value, json};
use sqlx::{MySql, MySqlConnection, Transaction};

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::contributor::ContributorModel;
use crate::models::proposal::{ProposalItemRow, ProposalKind, ProposalModel, ProposalTarget, ProposalTargetTable};
use crate::models::title::TitleModel;
use crate::services::acceptance::{AcceptError, is_deadlock, lock_pending_in};
use crate::services::label_proposals::{MAX_NOTE_CHARS, normalize_note};
use crate::services::proposals::{
    Decision, FiledProposal, NewProposal, NewProposalItem, ProposalError, ProposalService, Refusal, RefusalClass,
    Transition, log_filed, validate_sources,
};
use crate::services::title_merge;

/// What is merged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeTable {
    Titles,
    Contributors,
}

impl MergeTable {
    pub fn target(self) -> ProposalTargetTable {
        match self {
            MergeTable::Titles => ProposalTargetTable::Titles,
            MergeTable::Contributors => ProposalTargetTable::Contributors,
        }
    }

    fn of(table: ProposalTargetTable) -> Option<Self> {
        [MergeTable::Titles, MergeTable::Contributors].into_iter().find(|t| t.target() == table)
    }

    fn finder(self) -> &'static str {
        match self {
            MergeTable::Titles => "search_titles",
            MergeTable::Contributors => "search_contributors",
        }
    }
}

/// The two records of a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub table: MergeTable,
    pub kept: u64,
    pub duplicate: u64,
}

impl Pair {
    /// The pair two targets name, the kept record first.
    pub fn of(kept: Option<ProposalTarget>, duplicate: Option<ProposalTarget>) -> Option<Self> {
        let (kept, duplicate) = (kept?, duplicate?);
        (kept.table == duplicate.table && kept.id != duplicate.id).then_some(())?;
        Some(Pair { table: MergeTable::of(kept.table)?, kept: kept.id, duplicate: duplicate.id })
    }
}

/// A merge proposal as the agent sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeProposalRequest {
    pub api_key_id: u64,
    pub pair: Pair,
    pub note: Option<String>,
    pub sources: Vec<String>,
}

#[derive(Debug)]
pub enum MergeProposalError {
    SameRecord,
    NoteTooLong,
    NotFound { table: MergeTable, id: u64 },
    /// The web refuses this pair too (D5, D12).
    NeverMerged(title_merge::Refusal),
    PendingDuplicate { proposal_id: u64 },
    Proposal(ProposalError),
}

impl Refusal for MergeProposalError {
    fn class(&self) -> RefusalClass {
        use MergeProposalError::*;
        match self {
            SameRecord | NoteTooLong => RefusalClass::InvalidInput,
            NotFound { .. } => RefusalClass::NotFound,
            NeverMerged(_) | PendingDuplicate { .. } => RefusalClass::Conflict,
            Proposal(e) if e.is_invalid_input() => RefusalClass::InvalidInput,
            Proposal(e) if e.is_conflict() => RefusalClass::Conflict,
            Proposal(_) => RefusalClass::Internal,
        }
    }
}

impl fmt::Display for MergeProposalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use MergeProposalError::*;
        match self {
            SameRecord => write!(f, "`kept_id` and `duplicate_id` are the same record. Nothing was filed."),
            NoteTooLong => write!(f, "`note` is longer than {MAX_NOTE_CHARS} characters. Nothing was filed."),
            NotFound { table, id } => write!(
                f,
                "No {} with id {id} exists in the catalog (or it was deleted). Find ids with {}.",
                table.target().noun(),
                table.finder()
            ),
            NeverMerged(title_merge::Refusal::Code(code)) => write!(
                f,
                "These titles have different {code} codes: they are different editions and are never merged. \
                 Nothing was filed."
            ),
            NeverMerged(title_merge::Refusal::Media) => write!(
                f,
                "These titles have different media types (only printed ones may be mixed) and are never merged. \
                 Nothing was filed. If one media type is wrong, propose its correction first."
            ),
            PendingDuplicate { proposal_id } => write!(
                f,
                "Proposal {proposal_id} already proposes merging these two records and is waiting for an \
                 administrator. Nothing was filed; follow it with list_my_proposals."
            ),
            Proposal(e) => write!(f, "{e}"),
        }
    }
}

impl From<AppError> for MergeProposalError {
    fn from(e: AppError) -> Self {
        MergeProposalError::Proposal(ProposalError::Database(e))
    }
}

impl From<sqlx::Error> for MergeProposalError {
    fn from(e: sqlx::Error) -> Self {
        MergeProposalError::Proposal(ProposalError::from(e))
    }
}

impl From<ProposalError> for MergeProposalError {
    fn from(e: ProposalError) -> Self {
        MergeProposalError::Proposal(e)
    }
}

/// The names of both live records, after the rules the web applies.
async fn checked_names(conn: &mut MySqlConnection, pair: Pair) -> Result<(String, String), MergeProposalError> {
    let gone = |id| MergeProposalError::NotFound { table: pair.table, id };
    match pair.table {
        MergeTable::Titles => {
            let kept = TitleModel::find_by_id_in(conn, pair.kept, false).await?.ok_or_else(|| gone(pair.kept))?;
            let duplicate =
                TitleModel::find_by_id_in(conn, pair.duplicate, false).await?.ok_or_else(|| gone(pair.duplicate))?;
            match title_merge::refusal(&kept, &duplicate) {
                Some(refusal) => Err(MergeProposalError::NeverMerged(refusal)),
                None => Ok((kept.title, duplicate.title)),
            }
        }
        MergeTable::Contributors => {
            let mut names = ContributorModel::live_names_in(conn, &[pair.kept, pair.duplicate]).await?;
            let kept = names.remove(&pair.kept).ok_or_else(|| gone(pair.kept))?;
            let duplicate = names.remove(&pair.duplicate).ok_or_else(|| gone(pair.duplicate))?;
            Ok((kept, duplicate))
        }
    }
}

/// Check the request and file one `merge` proposal.
pub async fn propose(pool: &DbPool, req: &MergeProposalRequest) -> Result<FiledProposal, MergeProposalError> {
    let pair = req.pair;
    if pair.kept == pair.duplicate {
        return Err(MergeProposalError::SameRecord);
    }
    let note = normalize_note(req.note.as_deref()).map_err(|_| MergeProposalError::NoteTooLong)?;
    validate_sources(&req.sources)?;

    let mut tx = pool.begin().await?;
    // Key row first: filings of one key are serialised (series order).
    if !ProposalModel::lock_filing_key_exclusive(&mut tx, req.api_key_id).await? {
        return Err(ProposalError::KeyNotAllowed { api_key_id: req.api_key_id }.into());
    }
    let (kept_name, duplicate_name) = checked_names(&mut tx, pair).await?;
    let table = pair.table.target();
    if let Some(proposal_id) = ProposalModel::pending_merge(&mut tx, table, pair.kept, pair.duplicate).await? {
        return Err(MergeProposalError::PendingDuplicate { proposal_id });
    }
    let item = |id: u64, values: Value| NewProposalItem {
        target: Some(ProposalTarget { table, id }),
        expected_version: None,
        proposed_values: values,
    };
    let proposal = NewProposal {
        kind: ProposalKind::Merge,
        api_key_id: req.api_key_id,
        sources: req.sources.clone(),
        items: vec![
            item(pair.kept, json!({"line": "merge_kept", "name": kept_name, "note": note})),
            item(pair.duplicate, json!({"line": "merge_duplicate", "name": duplicate_name})),
        ],
    };
    let proposal_id = ProposalService::file_in(&mut tx, &proposal).await?;
    tx.commit().await?;
    log_filed(proposal_id, &proposal);
    Ok(FiledProposal { proposal_id, kind: ProposalKind::Merge, item_count: 2 })
}

/// The pair of stored items; `None` for any other shape.
pub fn pair_of(items: &[ProposalItemRow]) -> Option<Pair> {
    let [kept, duplicate] = items else { return None };
    let line = |i: &ProposalItemRow| -> Option<String> {
        let v: Value = serde_json::from_str(&i.proposed_values_json).ok()?;
        v.get("line")?.as_str().map(str::to_string)
    };
    (line(kept)? == "merge_kept" && line(duplicate)? == "merge_duplicate").then_some(())?;
    Pair::of(kept.target, duplicate.target)
}

/// The proposal a merge answers, at the version its page showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
pub struct Answered {
    pub id: u64,
    pub version: i32,
}

/// Lock the proposal, before the records: it must be pending, as shown, and
/// about this very pair. `false`: it changed, or was decided meanwhile.
pub(crate) async fn lock_in(conn: &mut MySqlConnection, answered: Answered, pair: Pair) -> Result<bool, AppError> {
    match lock_pending_in(conn, answered.id, answered.version, &[ProposalKind::Merge]).await {
        Ok((_, items)) => Ok(pair_of(&items) == Some(pair)),
        Err(AcceptError::Apply(e)) => Err(e),
        Err(e) => {
            tracing::info!(proposal_id = answered.id, reason = %e, "Merge proposal not accepted");
            Ok(false)
        }
    }
}

/// A record is gone, or not at the version the page showed: when that also
/// outdates the proposal, commit it, so the reloaded page says so.
pub(crate) async fn commit_if_outdated(mut tx: Transaction<'_, MySql>, answered: Option<Answered>) -> Result<(), AppError> {
    let Some(answered) = answered else { return Ok(()) };
    match ProposalService::check_staleness_in(&mut tx, answered.id).await {
        Ok(_) => Ok(tx.commit().await?),
        Err(ProposalError::Database(e)) => Err(e),
        Err(e) => Err(AppError::Internal(e.to_string())),
    }
}

/// Record the acceptance, once both records are locked. `false`: a record
/// changed since the filing, the proposal is now outdated — commit that and
/// merge nothing.
pub(crate) async fn accept_in(
    conn: &mut MySqlConnection,
    answered: Answered,
    user_id: u64,
) -> Result<bool, AppError> {
    match ProposalService::transition_in(conn, answered.id, &Decision::Accept { by: user_id }).await {
        Ok(Transition::Decided(_)) => Ok(true),
        Ok(Transition::WentStale(targets)) => {
            tracing::info!(proposal_id = answered.id, ?targets, "Merge proposal outdated");
            Ok(false)
        }
        Err(ProposalError::Database(e)) => Err(e),
        Err(e) => Err(AppError::Internal(e.to_string())),
    }
}

/// Mark the proposals pending on an absorbed record outdated (D13), one
/// transaction each: a decision locks the proposal before the record, the
/// reverse of a merge made by hand. One that fails is found outdated when it
/// is decided.
pub(crate) async fn outdate_proposals_on(pool: &DbPool, table: MergeTable, absorbed_id: u64) {
    let ids = match ProposalModel::pending_on(pool, table.target(), absorbed_id).await {
        Ok(ids) => ids,
        Err(e) => {
            tracing::warn!(absorbed_id, error = %e, "Proposals of a merged record not read");
            return;
        }
    };
    for id in ids {
        if let Err(e) = outdate(pool, id).await {
            tracing::warn!(proposal_id = id, error = %e, "Proposal of a merged record not marked outdated");
        }
    }
}

/// Before the page of a pending merge is shown: a record changed or gone since
/// the filing makes it outdated now, not once the administrator has chosen
/// every value. On an error the merge itself still finds out.
pub async fn outdate_if_moved(pool: &DbPool, id: u64) {
    if let Err(e) = outdate(pool, id).await {
        tracing::warn!(proposal_id = id, error = %e, "Merge proposal not checked before its page");
    }
}

/// Tried again once after a deadlock: a decision on the same record may be
/// updating this proposal's items while holding the record.
async fn outdate(pool: &DbPool, id: u64) -> Result<(), ProposalError> {
    match outdate_once(pool, id).await {
        Err(ProposalError::Database(AppError::Database(e))) if is_deadlock(&e) => outdate_once(pool, id).await,
        done => done,
    }
}

async fn outdate_once(pool: &DbPool, id: u64) -> Result<(), ProposalError> {
    let mut tx = pool.begin().await?;
    ProposalService::check_staleness_in(&mut tx, id).await?;
    Ok(tx.commit().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(table: ProposalTargetTable, id: u64) -> Option<ProposalTarget> {
        Some(ProposalTarget { table, id })
    }

    fn row(line: &str, target: Option<ProposalTarget>) -> ProposalItemRow {
        ProposalItemRow {
            id: 1,
            proposal_id: 1,
            target,
            target_version: Some(1),
            proposed_values_json: json!({"line": line, "name": "N"}).to_string(),
            version: 1,
        }
    }

    #[test]
    fn a_pair_is_two_records_of_one_table() {
        use ProposalTargetTable::*;
        let of = |a, b| pair_of(&[row("merge_kept", a), row("merge_duplicate", b)]);
        let pair = |table, kept, duplicate| Some(Pair { table, kept, duplicate });
        assert_eq!(of(target(Titles, 3), target(Titles, 8)), pair(MergeTable::Titles, 3, 8));
        assert_eq!(of(target(Contributors, 8), target(Contributors, 3)), pair(MergeTable::Contributors, 8, 3));
        for (a, b) in [
            (target(Titles, 3), target(Contributors, 8)),
            (target(Titles, 3), target(Titles, 3)),
            (target(Volumes, 3), target(Volumes, 8)),
            (None, target(Titles, 8)),
        ] {
            assert_eq!(of(a, b), None, "{a:?} {b:?}");
        }
        let swapped = [row("merge_duplicate", target(Titles, 3)), row("merge_kept", target(Titles, 8))];
        assert_eq!(pair_of(&swapped), None);
        assert_eq!(pair_of(&swapped[..1]), None);
    }

    #[test]
    fn refusals_are_classed_and_actionable() {
        use MergeProposalError::*;
        for (e, class, text) in [
            (SameRecord, RefusalClass::InvalidInput, "same record"),
            (NoteTooLong, RefusalClass::InvalidInput, "500"),
            (NotFound { table: MergeTable::Contributors, id: 9 }, RefusalClass::NotFound, "search_contributors"),
            (NeverMerged(title_merge::Refusal::Code("ISBN")), RefusalClass::Conflict, "different ISBN"),
            (NeverMerged(title_merge::Refusal::Media), RefusalClass::Conflict, "media types"),
            (PendingDuplicate { proposal_id: 4 }, RefusalClass::Conflict, "Proposal 4"),
        ] {
            assert_eq!(e.class(), class, "{e}");
            assert!(e.to_string().contains(text), "{e}");
        }
    }
}
