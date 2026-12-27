//! Story 23-4 (#591) — merge two contributors.
//!
//! The administrator opens the page of the contributor to keep, picks its
//! duplicate, and chooses which name and which biography stay (D2, D20). In
//! one transaction the duplicate's credits go to the kept contributor, the
//! chosen values are written, the duplicate goes to the Trash without any
//! credit, and the name not chosen is remembered (D4): the next time a source
//! or the agent gives it, the kept contributor is credited
//! (`ContributorService::resolve_source_name_in`).
//!
//! **Locks (Rule #22):** the proposal the merge accepts, if any (story
//! 23-11), then the two contributors by primary key, lowest id
//! first, before anything is read. A credit naming either of them cannot be
//! inserted meanwhile: its foreign key needs a share lock on the
//! contributor. Then each credit, by primary key: the duplicate's, and the
//! kept contributor's own one. A deadlock re-runs the whole merge.

use serde_json::json;

use crate::db::DbPool;
use crate::error::AppError;
use crate::metadata::person_name::without_trailing_separator;
use crate::models::admin_audit::AdminAuditModel;
use crate::models::contributor::{ContributorModel, ContributorUpdate};
use crate::models::contributor_merge::{ContributorMergeModel, MergeRow, RememberedNameModel};
use crate::services::cover_consistency::Actor;
use crate::services::merge_proposals::{self, Answered, MergeTable, Pair};

/// Attempts of a merge on a deadlock.
const MERGE_MAX_ATTEMPTS: usize = 3;

/// Whose value is kept for a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Kept,
    Duplicate,
}

/// What the administrator confirmed.
#[derive(Debug, Clone, Copy)]
pub struct MergeRequest {
    pub kept_id: u64,
    pub kept_version: i32,
    pub duplicate_id: u64,
    pub duplicate_version: i32,
    pub name: Side,
    pub biography: Side,
    pub remember: bool,
    /// Story 23-11 — the proposal this merge accepts, in its transaction.
    pub proposal: Option<Answered>,
}

/// What a merge did, for the message and the audit row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// The kept contributor's name after the merge.
    pub kept_name: String,
    /// The name that goes: the one not chosen.
    pub gone_name: String,
    pub credits_moved: usize,
    /// Credits the kept contributor already had in the same role.
    pub credits_doubled: usize,
    /// The name now remembered, if any.
    pub remembered: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    Merged(Merged),
    /// A record is gone or changed since the page was shown: nothing written.
    Changed,
    /// The chosen name belongs to a third live contributor.
    NameTaken,
}

/// Both records side by side.
#[derive(Debug, Clone)]
pub struct Comparison {
    pub kept: ContributorModel,
    pub duplicate: ContributorModel,
    pub kept_titles: i64,
    pub duplicate_titles: i64,
    /// The name to remember when the kept record's name stays, then when the
    /// duplicate's does; `None` when it is the name that stays.
    pub remembered: (Option<String>, Option<String>),
}

/// A name as the sources give it: they drop a trailing separator (story
/// 23-1), so "Seron," is remembered, and looked up, as "Seron".
pub fn source_form(name: &str) -> &str {
    match without_trailing_separator(name.trim()) {
        "" => name.trim(),
        cleaned => cleaned,
    }
}

/// The value preselected for a field (D2): the kept record's, or the
/// duplicate's when the kept one is empty.
pub fn preselected(kept: &str, duplicate: &str) -> Side {
    if kept.trim().is_empty() && !duplicate.trim().is_empty() {
        Side::Duplicate
    } else {
        Side::Kept
    }
}

/// The two live contributors, or `None` when one is missing or both are the
/// same.
pub async fn compare(pool: &DbPool, kept: u64, duplicate: u64) -> Result<Option<Comparison>, AppError> {
    if kept == duplicate {
        return Ok(None);
    }
    let (Some(k), Some(d)) = (
        ContributorModel::find_by_id(pool, kept).await?,
        ContributorModel::find_by_id(pool, duplicate).await?,
    ) else {
        return Ok(None);
    };
    let (from_duplicate, from_kept) = (source_form(&d.name).to_string(), source_form(&k.name).to_string());
    let remembered = (
        (!ContributorMergeModel::is_named(pool, kept, &from_duplicate).await?).then_some(from_duplicate),
        (!ContributorMergeModel::is_named(pool, duplicate, &from_kept).await?).then_some(from_kept),
    );
    Ok(Some(Comparison {
        kept_titles: ContributorMergeModel::title_count(pool, kept).await?,
        duplicate_titles: ContributorMergeModel::title_count(pool, duplicate).await?,
        remembered,
        kept: k,
        duplicate: d,
    }))
}

/// Merge, retrying on a deadlock.
pub async fn merge(pool: &DbPool, request: MergeRequest, actor: &Actor) -> Result<MergeOutcome, AppError> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match merge_once(pool, request, actor).await {
            Err(AppError::Database(e))
                if attempt < MERGE_MAX_ATTEMPTS && crate::services::acceptance::is_deadlock(&e) =>
            {
                tracing::warn!(kept = request.kept_id, duplicate = request.duplicate_id, attempt, "Contributor merge deadlocked; retrying");
            }
            other => {
                if let Ok(MergeOutcome::Merged(_)) = &other {
                    merge_proposals::outdate_proposals_on(pool, MergeTable::Contributors, request.duplicate_id).await;
                }
                return other;
            }
        }
    }
}

async fn merge_once(pool: &DbPool, request: MergeRequest, actor: &Actor) -> Result<MergeOutcome, AppError> {
    let MergeRequest { kept_id, duplicate_id, .. } = request;
    if kept_id == duplicate_id {
        return Ok(MergeOutcome::Changed);
    }
    let mut tx = pool.begin().await?;
    if let Some(answered) = request.proposal {
        let pair = Pair { table: MergeTable::Contributors, kept: kept_id, duplicate: duplicate_id };
        if !merge_proposals::lock_in(&mut tx, answered, pair).await? {
            return Ok(MergeOutcome::Changed);
        }
    }
    let first = ContributorMergeModel::lock_live_in(&mut tx, kept_id.min(duplicate_id)).await?;
    let second = ContributorMergeModel::lock_live_in(&mut tx, kept_id.max(duplicate_id)).await?;
    // A dropped transaction is rolled back: nothing was written.
    let (Some(first), Some(second)) = (first, second) else {
        merge_proposals::commit_if_outdated(tx, request.proposal).await?;
        return Ok(MergeOutcome::Changed);
    };
    let (kept, duplicate): (MergeRow, MergeRow) =
        if first.id == kept_id { (first, second) } else { (second, first) };
    if kept.version != request.kept_version || duplicate.version != request.duplicate_version {
        merge_proposals::commit_if_outdated(tx, request.proposal).await?;
        return Ok(MergeOutcome::Changed);
    }
    // Nothing is written yet: an outdated proposal is all this commits.
    if let Some(answered) = request.proposal
        && !merge_proposals::accept_in(&mut tx, answered, actor.user_id).await?
    {
        tx.commit().await?;
        return Ok(MergeOutcome::Changed);
    }

    let (mut credits_moved, mut credits_doubled) = (0, 0);
    for credit in ContributorMergeModel::live_credits_in(&mut tx, duplicate_id).await? {
        // The purge and a removal by hand take no lock on the contributors:
        // each credit is read again under its own lock.
        if ContributorMergeModel::lock_credit_in(&mut tx, credit.id).await? != Some(true) {
            continue;
        }
        let own = match ContributorMergeModel::credit_in(&mut tx, credit.title_id, kept_id, credit.role_id).await? {
            Some(own) => ContributorMergeModel::lock_credit_in(&mut tx, own).await?.map(|_| own),
            None => None,
        };
        match own {
            None => {
                ContributorMergeModel::move_credit_in(&mut tx, credit.id, kept_id).await?;
                credits_moved += 1;
            }
            // The kept contributor has this credit, live or removed: it is
            // made live, and the duplicate's own one is removed.
            Some(own) => {
                ContributorMergeModel::set_credit_live_in(&mut tx, own, true).await?;
                ContributorMergeModel::set_credit_live_in(&mut tx, credit.id, false).await?;
                credits_doubled += 1;
            }
        }
    }

    // The duplicate leaves its live name first: the kept one may take it.
    ContributorMergeModel::trash_in(&mut tx, duplicate_id).await?;
    let (name, other_name) = match request.name {
        Side::Kept => (&kept.name, &duplicate.name),
        Side::Duplicate => (&duplicate.name, &kept.name),
    };
    let biography = match request.biography {
        Side::Kept => &kept.biography,
        Side::Duplicate => &duplicate.biography,
    };
    if *name != kept.name || *biography != kept.biography {
        match ContributorModel::update_in(&mut tx, kept_id, name, biography.as_deref()).await? {
            ContributorUpdate::Updated => {}
            ContributorUpdate::NotFound => return Ok(MergeOutcome::Changed),
            ContributorUpdate::NameTaken => return Ok(MergeOutcome::NameTaken),
        }
    }

    RememberedNameModel::move_all_in(&mut tx, duplicate_id, kept_id).await?;
    // Its own name needs no remembering.
    RememberedNameModel::forget_in(&mut tx, kept_id, name).await?;
    let mut remembered = None;
    if request.remember {
        let given = source_form(other_name);
        RememberedNameModel::remember_in(&mut tx, given, kept_id).await?;
        if !RememberedNameModel::forget_in(&mut tx, kept_id, name).await? {
            remembered = Some(given.to_string());
        }
    }

    AdminAuditModel::insert_in(
        &mut tx,
        actor.user_id,
        "contributor_merge",
        Some("contributors"),
        Some(kept_id),
        Some(json!({
            "kept_id": kept_id,
            "kept_name_before": kept.name,
            "kept_name": name,
            "absorbed_id": duplicate_id,
            "absorbed_name": duplicate.name,
            "biography_from": request.biography,
            "credits_moved": credits_moved,
            "credits_doubled": credits_doubled,
            "remembered_name": remembered,
            "user_username": actor.username,
            "user_role": actor.role,
        })),
    )
    .await?;
    let merged = Merged {
        kept_name: name.clone(),
        gone_name: other_name.clone(),
        credits_moved,
        credits_doubled,
        remembered,
    };
    tx.commit().await?;
    tracing::info!(kept_id, duplicate_id, credits_moved, credits_doubled, "Contributors merged");
    Ok(MergeOutcome::Merged(merged))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_remembered_as_the_sources_give_it() {
        assert_eq!(source_form(" Seron, "), "Seron");
        assert_eq!(source_form("Pierre Seron"), "Pierre Seron");
        assert_eq!(source_form(","), ",");
    }

    #[test]
    fn an_empty_kept_value_yields_to_the_duplicates() {
        assert_eq!(preselected("", "Belgian author"), Side::Duplicate);
        assert_eq!(preselected("  ", "Belgian author"), Side::Duplicate);
        assert_eq!(preselected("Author", "Belgian author"), Side::Kept);
        assert_eq!(preselected("", ""), Side::Kept);
    }
}
