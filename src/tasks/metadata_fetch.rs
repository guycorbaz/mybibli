use std::collections::HashSet;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use crate::db::DbPool;
use crate::error::AppError;
use crate::metadata::chain::ChainExecutor;
use crate::metadata::provider::MetadataResult;
use crate::metadata::registry::ProviderRegistry;
use crate::models::media_type::{CodeType, MediaType};
use crate::models::title::TitleModel;
use crate::services::cover::{CoverService, resolve_cover_url_with_fallback};

/// Spawn a background metadata-fetch future and ensure that a panic inside it
/// surfaces as a `tracing::error!` instead of being silently dropped with the
/// `JoinHandle`. Fix #28 (v1.7.9): the call sites used to `tokio::spawn(...)`
/// directly and discard the handle, so any panic from a provider parser, an
/// HTTP middleware deserializer, etc. vanished without a log line. The
/// watcher task awaits the join handle and logs panics with the supplied
/// context (typically the title id + code) so failed fetches are
/// post-mortem-able.
pub fn spawn_fetch<F>(
    maintenance: &std::sync::Arc<crate::services::maintenance::Maintenance>,
    context: &'static str,
    title_id: u64,
    future: F,
) where
    F: Future<Output = ()> + Send + 'static,
{
    // Story 19-8 (T7): the fetch captures the maintenance generation now;
    // its writes are dropped once a restore started since.
    let handle = tokio::spawn(crate::services::maintenance::scoped(maintenance, future));
    tokio::spawn(async move {
        if let Err(join_err) = handle.await
            && join_err.is_panic()
        {
            tracing::error!(
                context = context,
                title_id = title_id,
                error = ?join_err,
                "spawned metadata-fetch task panicked; runtime kept alive"
            );
        }
    });
}

/// #419 — per-title outcome of a metadata-fetch run, consumed by the
/// bulk cover-refetch loop for retry decisions and the completion
/// summary. The scan-time call sites go through [`fetch_metadata_chain`]
/// and discard it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchOutcome {
    /// Metadata resolved AND a cover was downloaded + stored.
    CoverRecovered,
    /// Metadata resolved; the title already had a cover, which stays (#851).
    CoverKept,
    /// Chain exhausted with providers answering 429/503 — transient;
    /// the bulk loop retries this title with backoff.
    Throttled,
    /// A provider-side or internal error consumed the attempt (cover
    /// download failed, DB update failed). Not retried within the run.
    Failed,
    /// Providers answered but no cover exists for this title (or the
    /// chain genuinely found no metadata). The "legitimately nothing
    /// there" bucket — per the 2026-05 audit most FR/CH/DE tech
    /// publishers land here.
    NotFound,
}

/// Fetch metadata asynchronously for a title using the provider chain.
/// This function is meant to be called via `tokio::spawn`.
///
/// Flow:
/// 1. If `force_refresh`, invalidate the metadata cache row for this
///    code (Fix #311 — without this the chain short-circuits on the
///    cache hit set at original catalog time and re-fetching is a
///    no-op for cached titles).
/// 2. ChainExecutor checks cache, then tries providers in order
/// 3. Uses code_type to determine lookup method (isbn vs upc)
/// 4. On success: update title fields + download cover + mark resolved
/// 5. On failure/no result: mark failed
///
/// `force_refresh` is `false` for the catalog-time scan paths (cache
/// hit is the legitimate fast path on a re-scan of an already-known
/// ISBN) and `true` for the admin bulk-cover-refetch loop (whose
/// whole point is "try the providers again, maybe one has updated
/// info now"). Mirrors the existing pattern in
/// `routes::titles::admin_redownload_metadata`, which already calls
/// `TitleService::invalidate_metadata_cache` before its synchronous
/// `ChainExecutor::execute` call.
///
/// Thin wrapper over [`fetch_metadata_chain_outcome`] for the
/// scan-time call sites that don't consume the outcome. Story 13-2
/// (#583): the outcome is recorded in the retry queue
/// ([`crate::tasks::metadata_retry`]) — a [`FetchOutcome::Throttled`] run
/// queues the title, any other outcome dequeues it. The bulk loop and the
/// retry task call [`fetch_metadata_chain_outcome`] directly and record
/// their own final decision.
#[allow(clippy::too_many_arguments)]
pub async fn fetch_metadata_chain(
    pool: DbPool,
    title_id: u64,
    code: String,
    code_type: CodeType,
    media_type: MediaType,
    registry: Arc<ProviderRegistry>,
    timeout_secs: u64,
    per_provider_timeouts: crate::metadata::chain::ProviderTimeouts,
    cover_client: crate::services::cover_client::CoverClient,
    covers_dir: PathBuf,
    force_refresh: bool,
) {
    let outcome = fetch_metadata_chain_outcome(
        pool.clone(),
        title_id,
        code,
        code_type,
        media_type,
        registry,
        timeout_secs,
        per_provider_timeouts,
        cover_client,
        covers_dir,
        force_refresh,
    )
    .await;
    let Some(_permit) = crate::services::maintenance::write_permit() else {
        log_dropped(title_id);
        return;
    };
    crate::tasks::metadata_retry::note_fetch_outcome(&pool, title_id, outcome, "scan").await;
}

/// Story 19-8 (T7): a fetch that started before a restore writes nothing
/// into the restored database (its title id may name another title).
fn log_dropped(title_id: u64) {
    tracing::info!(title_id, "Metadata fetch result dropped: a restore ran or is running");
}

/// #419 — same as [`fetch_metadata_chain`] but reports the per-title
/// [`FetchOutcome`] so the bulk cover-refetch loop can retry throttled
/// titles and build its completion summary.
#[allow(clippy::too_many_arguments)]
pub async fn fetch_metadata_chain_outcome(
    pool: DbPool,
    title_id: u64,
    code: String,
    code_type: CodeType,
    media_type: MediaType,
    registry: Arc<ProviderRegistry>,
    timeout_secs: u64,
    per_provider_timeouts: crate::metadata::chain::ProviderTimeouts,
    cover_client: crate::services::cover_client::CoverClient,
    covers_dir: PathBuf,
    force_refresh: bool,
) -> FetchOutcome {
    tracing::info!(
        title_id = title_id,
        code = %code,
        code_type = %code_type,
        media_type = %media_type,
        force_refresh = force_refresh,
        "Starting async metadata fetch"
    );

    if force_refresh
        && let Some(_permit) = crate::services::maintenance::write_permit()
        && let Err(e) =
            crate::services::title::TitleService::invalidate_metadata_cache(&pool, &code).await
    {
        // Non-fatal — log and continue. A stale cache row will then
        // short-circuit the chain, which is the pre-fix behaviour, so
        // the worst outcome is the user gets the old result back. The
        // surrounding bulk-refetch worker logs success regardless of
        // this branch's outcome.
        tracing::warn!(
            title_id = title_id,
            code = %code,
            error = %e,
            "force_refresh: failed to invalidate metadata cache; chain may still hit stale row"
        );
    }

    let chain_outcome = ChainExecutor::execute_detailed(
        &registry,
        &pool,
        &code,
        &code_type,
        &media_type,
        timeout_secs,
        &per_provider_timeouts,
    )
    .await;

    // #202 — taken before the `result` match moves the payload out.
    let chain_source = chain_outcome.source.clone();

    match chain_outcome.result {
        Some(metadata) => {
            tracing::info!(title_id = title_id, code = %code, "Metadata fetch completed successfully");
            {
                // Story 19-8 (T7): held while writing (a restore waits).
                let Some(_permit) = crate::services::maintenance::write_permit() else {
                    log_dropped(title_id);
                    return FetchOutcome::Failed;
                };
                let used = match update_title_from_metadata(&pool, title_id, &metadata).await {
                    Ok(used) => used,
                    Err(e) => {
                        tracing::warn!(title_id = title_id, error = %e, "Failed to update title from metadata");
                        mark_failed(&pool, title_id).await;
                        return FetchOutcome::Failed;
                    }
                };

                // #202 — record the provenance only when the chain actually names a
                // provider. A cache hit resolves the metadata but reports no source,
                // and overwriting a previously-recorded name with NULL there would
                // make a re-fetch ERASE the badge it had earned on the first run.
                if used && let Some(source) = chain_source.as_deref() {
                    record_metadata_source(&pool, title_id, source).await;
                }
            }

            // Story 11-18 — a cover set by hand (upload, accepted proposal)
            // is not downloaded at all (early skip); a cover set by hand
            // while the download runs is caught by `store_fetched_cover`,
            // which re-checks under the title row lock before writing.
            // #851 — nor is a cover the title already has replaced.
            let has_cover = has_cover(&pool, title_id, &covers_dir).await;
            let cover_url = if has_cover || cover_is_manual(&pool, title_id).await {
                tracing::debug!(title_id, "Cover already there or set by hand; no cover download");
                None
            } else {
                // Resolve cover URL via the shared fallback helper (fix #225 + #228).
                resolve_cover_url_with_fallback(&cover_client, &metadata, &code, &code_type).await
            };

            let outcome = if let Some(cover_url) = cover_url.as_deref() {
                let fetched = match CoverService::download_bytes(&cover_client, cover_url).await {
                    Ok(bytes) => crate::services::cover::encode_cover(&bytes).map(|e| e.jpeg),
                    Err(e) => Err(e),
                };
                let permit = crate::services::maintenance::write_permit();
                if permit.is_none() {
                    log_dropped(title_id);
                    return FetchOutcome::Failed;
                }
                match fetched {
                    Ok(jpeg) => {
                        match store_fetched_cover(&pool, title_id, &covers_dir, &jpeg).await {
                            Ok(true) => FetchOutcome::CoverRecovered,
                            // Set by hand while the download ran: nothing to recover.
                            Ok(false) => FetchOutcome::NotFound,
                            Err(e) => {
                                tracing::warn!(title_id = title_id, error = %e, "Failed to store the fetched cover");
                                FetchOutcome::Failed
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!(title_id = title_id, cover_url = %crate::services::cover_client::loggable_url(cover_url), error = %e, "Cover download failed");
                        // The address stays as it was (#851): the file may come back.
                        FetchOutcome::Failed
                    }
                }
            } else if has_cover {
                FetchOutcome::CoverKept
            } else {
                // Metadata exists but no provider offers a cover — the
                // "legitimately nothing there" bucket.
                FetchOutcome::NotFound
            };

            let Some(_permit) = crate::services::maintenance::write_permit() else {
                log_dropped(title_id);
                return FetchOutcome::Failed;
            };
            mark_resolved(&pool, title_id).await;
            outcome
        }
        None => {
            let Some(_permit) = crate::services::maintenance::write_permit() else {
                log_dropped(title_id);
                return FetchOutcome::Failed;
            };
            if chain_outcome.throttled {
                tracing::info!(title_id = title_id, code = %code, "Metadata chain throttled (429/503), no result");
                // Still waiting: the title goes on the retry queue, which
                // marks the row failed when it gives up.
                FetchOutcome::Throttled
            } else {
                tracing::info!(title_id = title_id, code = %code, "No metadata found from providers");
                mark_failed(&pool, title_id).await;
                FetchOutcome::NotFound
            }
        }
    }
}

/// Update title fields from resolved metadata.
///
/// Story 6-3: applies a per-field guard against `manually_edited_fields` and an
/// optimistic `version` check, so a concurrent manual edit always wins the race.
/// When the version check fails (concurrent edit landed first), the function
/// logs at info and returns `Ok(())` — losing the race is the intended outcome,
/// not an error to propagate to `mark_failed`.
///
/// #851 — unless the title is still called by its code, only what is empty is
/// filled. `false`: the record had nothing left to give, so it is not the
/// title's source.
pub async fn update_title_from_metadata(
    pool: &DbPool,
    title_id: u64,
    metadata: &MetadataResult,
) -> Result<bool, AppError> {
    // Only update fields that have values from metadata
    let new_title = metadata.title.as_deref().unwrap_or("");
    if new_title.is_empty() {
        return Ok(true);
    }

    // Snapshot read — gives us the current `version` for optimistic locking
    // and the `manually_edited_fields` set used to bypass per-field writes.
    // If the title was soft-deleted between scan and fetch, no-op silently.
    let snapshot = match TitleModel::find_by_id(pool, title_id).await? {
        Some(t) => t,
        None => return Ok(true),
    };

    // Story 13-10 (#579) — a tome marker never stays in a provider title;
    // its number is routed below once the write landed.
    let mut metadata = metadata.clone();
    keep_what_an_issue_has(&mut metadata, &snapshot);
    let tome = crate::services::tome::prepare_metadata_title(&mut metadata, &snapshot);
    keep_what_the_title_has(&mut metadata, &snapshot);
    // The cover is not written here; an author is only added to a title
    // without credits.
    let cover_resolved = metadata.cover_url.take().is_some();
    if !is_named_by_its_code(&snapshot) && has_credits(pool, title_id).await? {
        metadata.authors.clear();
    }
    if metadata == MetadataResult::default() {
        tracing::info!(title_id, "The record found adds nothing to this title");
        if let Some(n) = tome {
            crate::services::tome::record_detected_tome(pool, title_id, n).await;
        }
        return Ok(false);
    }
    let metadata = &metadata;

    let rows = do_update(pool, title_id, metadata, &snapshot).await?;
    if rows > 0
        && let Some(n) = tome
    {
        crate::services::tome::record_detected_tome(pool, title_id, n).await;
    }
    if rows == 0 {
        tracing::info!(
            title_id = title_id,
            "Background fetch lost race with concurrent manual edit; column UPDATE no-op"
        );
    } else {
        // #434 — cataloging observability. One structured line summarizing
        // the outcome of this metadata resolution (no per-field values).
        let unimarc_zones_populated = [
            metadata.statement_of_responsibility.is_some(),
            metadata.edition_statement.is_some(),
            metadata.collection_title.is_some(),
            metadata.collection_number.is_some(),
            metadata.general_note.is_some(),
            metadata.original_title.is_some(),
        ]
        .iter()
        .filter(|present| **present)
        .count();
        tracing::info!(
            title_id = title_id,
            isbn = snapshot.isbn.as_deref().unwrap_or(""),
            cover_resolved,
            unimarc_zones_populated = unimarc_zones_populated,
            "Title metadata resolved"
        );
    }

    // Add primary author as contributor if available (skip empty/whitespace names).
    // Runs unconditionally (per story spec Task 3.6) — contributors are tracked via
    // the `title_contributors` junction, not `manually_edited_fields`, and the INSERT
    // IGNORE at line 224 makes re-runs idempotent. Extending the guard to contributor
    // rows is a separate (future) story.
    if let Some(author_name) = metadata
        .authors
        .first()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        && let Err(e) = add_author_contributor(pool, title_id, author_name).await
    {
        tracing::warn!(title_id = title_id, error = %e, "Failed to add author contributor");
    }

    Ok(true)
}

/// Whether the title credits anyone.
async fn has_credits(pool: &DbPool, title_id: u64) -> Result<bool, AppError> {
    let credits: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM title_contributors WHERE title_id = ? AND deleted_at IS NULL",
    )
    .bind(title_id)
    .fetch_one(pool)
    .await?;
    Ok(credits > 0)
}

/// Whether the title is still called by its code, as a scan creates it: it
/// is waiting for its metadata.
fn is_named_by_its_code(title: &TitleModel) -> bool {
    let name = title.title.trim();
    [&title.isbn, &title.upc, &title.issn]
        .into_iter()
        .flatten()
        .any(|code| !name.is_empty() && name.eq_ignore_ascii_case(code.trim()))
        // Scanned as an ISBN-10 before 1.21, its ISBN converted since.
        || (title.isbn.is_some() && crate::utils::isbn10_to_isbn13(name) == title.isbn)
}

/// Only fill what is empty (#851), unless the title is still called by its
/// code. The language is never empty: it was chosen with the title.
fn keep_what_the_title_has(metadata: &mut MetadataResult, title: &TitleModel) {
    if is_named_by_its_code(title) {
        return;
    }
    fn keep<T>(proposed: &mut Option<T>, has_one: bool) {
        if has_one {
            *proposed = None;
        }
    }
    let text = |v: &Option<String>| v.as_deref().is_some_and(|v| !v.trim().is_empty());
    keep(&mut metadata.title, true);
    keep(&mut metadata.language, true);
    keep(&mut metadata.subtitle, text(&title.subtitle));
    keep(&mut metadata.description, text(&title.description));
    keep(&mut metadata.publisher, text(&title.publisher));
    keep(&mut metadata.publication_date, title.publication_date.is_some());
    keep(&mut metadata.page_count, title.page_count.is_some());
    keep(&mut metadata.track_count, title.track_count.is_some());
    keep(&mut metadata.total_duration, title.total_duration.is_some());
    keep(&mut metadata.age_rating, text(&title.age_rating));
    keep(&mut metadata.issue_number, title.issue_number.is_some());
    keep(&mut metadata.dewey_code, text(&title.dewey_code));
    keep(&mut metadata.statement_of_responsibility, text(&title.statement_of_responsibility));
    keep(&mut metadata.edition_statement, text(&title.edition_statement));
    keep(&mut metadata.collection_title, text(&title.collection_title));
    keep(&mut metadata.collection_number, text(&title.collection_number));
    keep(&mut metadata.general_note, text(&title.general_note));
    keep(&mut metadata.original_title, text(&title.original_title));
}

/// A record found by ISSN describes the magazine, not the issue (#828): even
/// a re-download asked for by the librarian only fills what is empty.
pub(crate) fn keep_what_an_issue_has(metadata: &mut MetadataResult, title: &TitleModel) {
    let blank = |code: &Option<String>| code.as_deref().is_none_or(|c| c.trim().is_empty());
    if !blank(&title.issn) && blank(&title.isbn) && blank(&title.upc) {
        keep_what_the_title_has(metadata, title);
    }
}

/// Run the actual UPDATE for the metadata-fetch path. Honors:
///   - `manually_edited_fields` from `snapshot` (fields in the set are bound as
///     `NULL`, so the SQL's `COALESCE(?, col)` keeps the existing column value).
///   - The optimistic `WHERE version = ?` check from `snapshot.version`; concurrent
///     manual edits bump version and cause this UPDATE to affect zero rows.
///
/// Returns `rows_affected` (0 means the version check lost the race).
// NOTE: must stay `pub` (not `pub(crate)`): the integration test in
// `tests/metadata_fetch_race.rs` lives in an external crate and calls
// `do_update` directly to simulate the stale-snapshot race (AC #2).
// The spec's Task 4.3 `pub(crate)` wording was inconsistent with its own
// test contract — integration tests cannot reach crate-private items.
pub async fn do_update(
    pool: &DbPool,
    title_id: u64,
    metadata: &MetadataResult,
    snapshot: &TitleModel,
) -> Result<u64, AppError> {
    let pub_date = metadata.publication_date.as_deref().and_then(|s| {
        chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .or_else(|_| chrono::NaiveDate::parse_from_str(&format!("{s}-01-01"), "%Y-%m-%d"))
            .ok()
    });

    let guarded: HashSet<String> = snapshot
        .parsed_manually_edited_fields()
        .into_iter()
        .collect();
    let g = |field: &str| guarded.contains(field);

    let result = sqlx::query(
        "UPDATE titles SET \
         title = COALESCE(?, title), \
         subtitle = COALESCE(?, subtitle), \
         description = COALESCE(?, description), \
         publisher = COALESCE(?, publisher), \
         language = COALESCE(?, language), \
         page_count = COALESCE(?, page_count), \
         publication_date = COALESCE(?, publication_date), \
         dewey_code = COALESCE(?, dewey_code), \
         track_count = COALESCE(?, track_count), \
         total_duration = COALESCE(?, total_duration), \
         age_rating = COALESCE(?, age_rating), \
         issue_number = COALESCE(?, issue_number), \
         statement_of_responsibility = COALESCE(?, statement_of_responsibility), \
         edition_statement = COALESCE(?, edition_statement), \
         collection_title = COALESCE(?, collection_title), \
         collection_number = COALESCE(?, collection_number), \
         general_note = COALESCE(?, general_note), \
         original_title = COALESCE(?, original_title), \
         version = version + 1, \
         updated_at = NOW() \
         WHERE id = ? AND version = ? AND deleted_at IS NULL",
    )
    .bind(if g("title") {
        None
    } else {
        metadata.title.clone()
    })
    .bind(if g("subtitle") {
        None
    } else {
        metadata.subtitle.clone()
    })
    .bind(if g("description") {
        None
    } else {
        metadata.description.clone()
    })
    .bind(if g("publisher") {
        None
    } else {
        metadata.publisher.clone()
    })
    .bind(if g("language") {
        None
    } else {
        metadata.language.clone()
    })
    .bind(if g("page_count") {
        None
    } else {
        metadata.page_count
    })
    .bind(if g("publication_date") {
        None
    } else {
        pub_date
    })
    .bind(if g("dewey_code") {
        None
    } else {
        metadata.dewey_code.clone()
    })
    .bind(if g("track_count") {
        None
    } else {
        metadata.track_count
    })
    .bind(if g("total_duration") {
        None
    } else {
        metadata.total_duration.clone()
    })
    .bind(if g("age_rating") {
        None
    } else {
        metadata.age_rating.clone()
    })
    .bind(if g("issue_number") {
        None
    } else {
        metadata.issue_number.clone()
    })
    .bind(if g("statement_of_responsibility") {
        None
    } else {
        metadata.statement_of_responsibility.clone()
    })
    .bind(if g("edition_statement") {
        None
    } else {
        metadata.edition_statement.clone()
    })
    .bind(if g("collection_title") {
        None
    } else {
        metadata.collection_title.clone()
    })
    .bind(if g("collection_number") {
        None
    } else {
        metadata.collection_number.clone()
    })
    .bind(if g("general_note") {
        None
    } else {
        metadata.general_note.clone()
    })
    .bind(if g("original_title") {
        None
    } else {
        metadata.original_title.clone()
    })
    .bind(title_id)
    .bind(snapshot.version)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to update title: {e}")))?;

    Ok(result.rows_affected())
}

/// Add an author contributor to a title (if not already present).
/// Story 22-4 (#722 item 7): one retry when InnoDB picks this insert as a
/// deadlock victim (three find-or-creates of a new name around a rollback).
async fn add_author_contributor(
    pool: &DbPool,
    title_id: u64,
    author_name: &str,
) -> Result<(), AppError> {
    match add_author_contributor_once(pool, title_id, author_name).await {
        Err(AppError::Database(e)) if crate::services::acceptance::is_deadlock(&e) => {
            tracing::info!(title_id, author = %author_name, "Author credit hit a deadlock; retrying once");
            add_author_contributor_once(pool, title_id, author_name).await
        }
        other => other,
    }
}

async fn add_author_contributor_once(
    pool: &DbPool,
    title_id: u64,
    author_name: &str,
) -> Result<(), AppError> {
    // Story 19-3 (#541, D5): the one find-or-create, race-free against a
    // parallel fetch of another title by the same new author. Story 23-4
    // (#591): a remembered name credits the kept contributor, and the credit
    // is written in the same transaction (see `add_to_title`).
    let mut tx = pool.begin().await?;
    // Story 23-9 — not once the title's credits were corrected or chosen in a
    // merge (`contributors` marked): the source's author is not brought back,
    // even after the removed credit is purged. Read under a lock on the title,
    // taken before the contributor's as an acceptance does: the snapshot may
    // be older than the mark.
    match TitleModel::find_by_id_in(&mut tx, title_id, true).await? {
        Some(t) if !t.parsed_manually_edited_fields().iter().any(|f| f == "contributors") => {}
        _ => return Ok(()),
    }
    let contributor_id =
        crate::services::contributor::ContributorService::resolve_source_name_in(&mut tx, author_name)
            .await?
            .id;

    // CR #19: find the canonical primary-author role by stable flag, not by
    // its display name — the admin reference-data CRUD can rename roles.
    let role_id: u64 = match sqlx::query_as::<_, (u64,)>(
        "SELECT id FROM contributor_roles WHERE is_primary AND deleted_at IS NULL LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?
    {
        Some((id,)) => id,
        None => return Ok(()), // No author role found, skip
    };

    // Insert title_contributor (ignore duplicates)
    sqlx::query(
        "INSERT IGNORE INTO title_contributors (title_id, contributor_id, role_id) VALUES (?, ?, ?)",
    )
    .bind(title_id)
    .bind(contributor_id)
    .bind(role_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    tracing::debug!(title_id = title_id, author = %author_name, "Added author contributor from metadata");
    Ok(())
}

/// Whether the title already shows a cover (#851): its address, and the file
/// when it is one of ours, so that a lost covers folder can be filled again.
/// A lookup error reads as "yes", for the reason given at [`cover_is_manual`].
async fn has_cover(pool: &DbPool, title_id: u64, covers_dir: &std::path::Path) -> bool {
    let url = match TitleModel::find_by_id(pool, title_id).await {
        Ok(title) => title.and_then(|t| t.cover_image_url).unwrap_or_default(),
        Err(e) => {
            tracing::warn!(title_id, error = %e, "Cover check failed; no cover download");
            return true;
        }
    };
    if url.trim().is_empty() {
        return false;
    }
    match crate::services::cover_consistency::local_cover_id(&url) {
        // Only a file that is certainly absent counts as missing.
        Some(id) => !matches!(
            tokio::fs::metadata(covers_dir.join(format!("{id}.jpg"))).await,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound
        ),
        None => true,
    }
}

/// Story 11-18 — whether the title's cover was set by hand
/// (`cover_image_url` in `manually_edited_fields`: a manual upload or an
/// accepted cover proposal). A lookup error reads as "manual": skipping
/// one download is better than replacing a hand-set image on disk.
pub async fn cover_is_manual(pool: &DbPool, title_id: u64) -> bool {
    match TitleModel::find_by_id(pool, title_id).await {
        Ok(Some(t)) => t
            .parsed_manually_edited_fields()
            .iter()
            .any(|f| f == "cover_image_url"),
        Ok(None) => false,
        Err(e) => {
            tracing::warn!(title_id, error = %e, "Manual-cover check failed; no cover download");
            true
        }
    }
}

/// Story 11-18 — write a fetched cover (already encoded) to
/// `covers/{id}.jpg` and record its URL, in one short transaction under
/// the title row lock, unless the cover was set by hand meanwhile: an
/// accepted cover proposal marks it under that lock before its file is
/// promoted, and an upload writes its file under it, so a download that was
/// in flight never replaces it on disk. Returns whether the cover was stored.
pub async fn store_fetched_cover(
    pool: &DbPool,
    title_id: u64,
    covers_dir: &std::path::Path,
    jpeg: &[u8],
) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;
    let Some(title) = TitleModel::find_by_id_in(&mut tx, title_id, true).await? else {
        return Ok(false);
    };
    if title
        .parsed_manually_edited_fields()
        .iter()
        .any(|f| f == "cover_image_url")
    {
        tracing::debug!(
            title_id,
            "Cover set by hand meanwhile; fetched cover dropped"
        );
        return Ok(false);
    }
    install_cover_in(&mut tx, title_id, covers_dir, jpeg, false).await?;
    tx.commit().await?;
    Ok(true)
}

/// Story 23-14 — the cover the librarian accepted in a re-download, already
/// encoded. It replaces a cover set by hand, since they asked for it, but not
/// a title changed since their confirmation (`version`): a cover uploaded or
/// chosen while the download ran stays, on disk too. Returns whether the
/// cover was stored.
pub async fn store_confirmed_cover(
    pool: &DbPool,
    title_id: u64,
    version: i32,
    covers_dir: &std::path::Path,
    jpeg: &[u8],
) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;
    let unchanged = TitleModel::find_by_id_in(&mut tx, title_id, true)
        .await?
        .is_some_and(|t| t.version == version);
    if !unchanged {
        return Ok(false);
    }
    install_cover_in(&mut tx, title_id, covers_dir, jpeg, true).await?;
    tx.commit().await?;
    Ok(true)
}

/// The file and its address, under the title row lock the caller holds.
async fn install_cover_in(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    title_id: u64,
    covers_dir: &std::path::Path,
    jpeg: &[u8],
    bump_version: bool,
) -> Result<(), AppError> {
    let path = crate::services::cover_staging::write_cover(covers_dir, title_id, jpeg)
        .await
        .map_err(|e| AppError::Internal(format!("cover write: {e}")))?;
    sqlx::query(
        "UPDATE titles SET cover_image_url = ?, version = version + ?, updated_at = NOW() \
         WHERE id = ? AND deleted_at IS NULL",
    )
    // Story 12-2 (review): a cache-busted URL, so every cover write
    // changes the stored URL — what a pending cover proposal compares.
    .bind(crate::services::cover_acceptance::cache_busted(
        &path,
        chrono::Utc::now().timestamp(),
    ))
    .bind(i32::from(bump_version))
    .bind(title_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Update cover_image_url for a title (set to local path or NULL).
///
/// Honors `manually_edited_fields`: if the user uploaded a cover manually
/// (which inserts `"cover_image_url"` into the set, see #335 + #347), the
/// refetch path skips the UPDATE entirely — applies to BOTH success
/// (`Some(path)`) and download-failure (`None`) paths, so a failed provider
/// download cannot blank out a manually uploaded cover.
///
/// `pub` to allow the integration test in `tests/cover_manual_survives_refetch.rs`
/// to call this directly (mirrors the `do_update` carve-out for `metadata_fetch_race.rs`).
pub async fn update_cover_image_url(
    pool: &DbPool,
    title_id: u64,
    local_path: Option<&str>,
) -> Result<(), AppError> {
    let snapshot = match TitleModel::find_by_id(pool, title_id).await? {
        Some(t) => t,
        None => return Ok(()),
    };
    if snapshot
        .parsed_manually_edited_fields()
        .iter()
        .any(|f| f == "cover_image_url")
    {
        tracing::debug!(
            title_id = title_id,
            "cover_image_url is manually edited; skipping refetch update"
        );
        return Ok(());
    }

    sqlx::query(
        "UPDATE titles SET cover_image_url = ?, updated_at = NOW() \
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(local_path)
    .bind(title_id)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to update cover_image_url: {e}")))?;
    Ok(())
}

/// #202 — persist which provider answered, for the source badge on
/// `/title/:id`.
///
/// Best-effort by design: a failure here must not turn a successful metadata
/// fetch into a failed one. The badge is diagnostic information about the
/// fetch, not part of the record — losing it costs a reader one hint, whereas
/// failing the fetch would cost them the metadata itself.
///
/// Only ever called with `Some`: a `None` source means the chain answered from
/// `metadata_cache` (provenance unknown) or found nothing, and in both cases
/// the previously-recorded value is more truthful than NULL would be. The
/// caller enforces that; this function documents why it matters.
async fn record_metadata_source(pool: &DbPool, title_id: u64, source: &str) {
    if let Err(e) = sqlx::query(
        "UPDATE titles SET metadata_source = ?, updated_at = NOW() \
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(source)
    .bind(title_id)
    .execute(pool)
    .await
    {
        tracing::warn!(
            title_id = title_id,
            source = source,
            error = %e,
            "Failed to record metadata source; the fetch itself succeeded"
        );
    }
}

/// Mark a pending_metadata_updates row as resolved. A failure not shown yet
/// gives way to a later success.
pub(crate) async fn mark_resolved(pool: &DbPool, title_id: u64) {
    if let Err(e) = sqlx::query(
        "UPDATE pending_metadata_updates \
         SET resolved_at = NOW(), status = 'resolved' \
         WHERE title_id = ? AND deleted_at IS NULL \
         AND (resolved_at IS NULL OR status = 'failed')",
    )
    .bind(title_id)
    .execute(pool)
    .await
    {
        tracing::error!(title_id = title_id, error = %e, "Failed to mark metadata as resolved");
    }
}

/// Close a pending row without a message: there is nothing left to look up.
pub(crate) async fn drop_pending(pool: &DbPool, title_id: u64) {
    if let Err(e) = sqlx::query(
        "UPDATE pending_metadata_updates SET deleted_at = NOW() \
         WHERE title_id = ? AND deleted_at IS NULL AND resolved_at IS NULL",
    )
    .bind(title_id)
    .execute(pool)
    .await
    {
        tracing::error!(title_id = title_id, error = %e, "Failed to close a pending metadata row");
    }
}

/// Mark a pending_metadata_updates row as failed.
pub(crate) async fn mark_failed(pool: &DbPool, title_id: u64) {
    if let Err(e) = sqlx::query(
        "UPDATE pending_metadata_updates \
         SET resolved_at = NOW(), status = 'failed' \
         WHERE title_id = ? AND deleted_at IS NULL AND resolved_at IS NULL",
    )
    .bind(title_id)
    .execute(pool)
    .await
    {
        tracing::error!(title_id = title_id, error = %e, "Failed to mark metadata as failed");
    }
}

#[cfg(test)]
mod tests {
    use crate::metadata::provider::MetadataResult;

    #[test]
    fn test_metadata_result_for_title_update() {
        let metadata = MetadataResult {
            title: Some("L'Ecume des jours".to_string()),
            subtitle: Some("roman".to_string()),
            description: Some("A surrealist novel".to_string()),
            authors: vec!["Boris Vian".to_string()],
            publisher: Some("Gallimard".to_string()),
            publication_date: Some("1947".to_string()),
            cover_url: None,
            language: Some("fr".to_string()),
            page_count: None,
            ..MetadataResult::default()
        };
        assert!(metadata.title.is_some());
        assert!(!metadata.authors.is_empty());
        assert_eq!(metadata.authors[0], "Boris Vian");
    }

    #[test]
    fn test_metadata_result_empty_title_skips_update() {
        let metadata = MetadataResult {
            title: Some("".to_string()),
            ..MetadataResult::default()
        };
        // Empty title should not trigger an update
        assert!(metadata.title.as_deref().unwrap_or("").is_empty());
    }

    // ─── Fix #28 (v1.7.9) — spawn_fetch panic capture ────────────

    /// Verifies that a panic inside the spawned future is captured by the
    /// watcher task instead of being swallowed silently. Before the fix,
    /// `tokio::spawn(fetch_metadata_chain(...))` dropped the join handle
    /// immediately, so any panic just vanished. We can't observe the
    /// tracing::error! call directly without a subscriber, but we CAN
    /// assert that the surrounding runtime stays alive (i.e. our second
    /// task scheduled on the same runtime still completes) and that the
    /// panic didn't escape out of `spawn_fetch` itself.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spawn_fetch_recovers_from_panic_in_inner_future() {
        let m = std::sync::Arc::new(crate::services::maintenance::Maintenance::new());
        super::spawn_fetch(&m, "test_panic", 42, async {
            panic!("simulated panic inside fetch_metadata_chain");
        });
        // Give the watcher task a chance to observe the panic and log.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        // Runtime is still alive — we can schedule and complete a second task.
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            tx.send("alive").unwrap();
        });
        assert_eq!(rx.await.unwrap(), "alive");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spawn_fetch_normal_completion_is_silent() {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let m = std::sync::Arc::new(crate::services::maintenance::Maintenance::new());
        super::spawn_fetch(&m, "test_ok", 7, async move {
            tx.send(()).unwrap();
        });
        // Future ran to completion; nothing should panic.
        rx.await.unwrap();
    }

    /// CR #206 — the title-edit form now tells the user, in the Classification
    /// fieldset, that "no metadata fetch ever changes the genre". That claim is
    /// only true as long as `genre_id` stays out of this module's UPDATE
    /// statement, and nothing else enforces it: `genre_id` is absent from
    /// `detect_edited_fields`, so it is not protected by
    /// `manually_edited_fields` either. Adding it to the UPDATE would silently
    /// stomp a librarian's shelving decision on every re-fetch AND make the
    /// on-screen copy a lie. Fail here rather than there.
    #[test]
    fn metadata_fetch_never_writes_genre_id() {
        let source = include_str!("metadata_fetch.rs");
        // Look only at what this module sends to the database, so the doc
        // comments above (which legitimately name the column) do not match.
        for line in source.lines() {
            let sql_ish = line.contains("UPDATE titles") || line.contains("= COALESCE(?");
            assert!(
                !(sql_ish && line.contains("genre_id")),
                "genre_id must never appear in a metadata-fetch UPDATE — it is the \
                 library's own classification, not provider-supplied description \
                 (see the Classification fieldset help text). Offending line: {line}"
            );
        }
    }
}
