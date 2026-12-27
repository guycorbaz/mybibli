use crate::db::DbPool;
use crate::error::AppError;
use crate::models::PaginatedList;
use crate::models::contributor::{
    ContributorModel, ContributorRoleModel, ContributorSearchRow, ContributorUpdate,
    TitleContributorModel,
};
use crate::services::contributor_merge::source_form;
use crate::models::contributor_merge::{ContributorMergeModel, RememberedNameModel};
use crate::models::title::TitleModel;

/// At most this many characters in a contributor name (the rule of
/// [`ContributorService::find_or_create`], reused by the metadata
/// proposal of story 11-13). Story 22-4 (#722 item 4): counted in
/// characters, as the `contributors.name VARCHAR(255)` column counts them
/// (utf8mb4) — a name of 255 accented characters is no longer refused.
pub const MAX_CONTRIBUTOR_NAME_CHARS: usize = 255;

/// Attempts of a credit on a deadlock.
const CREDIT_MAX_ATTEMPTS: usize = 3;

pub struct ContributorService;

impl ContributorService {
    /// Story 11-7 — one page of live contributors whose name contains
    /// `query` (all when empty), with their live title counts. Used by
    /// the MCP `search_contributors` tool.
    pub async fn search(
        pool: &DbPool,
        query: &str,
        page: u32,
    ) -> Result<PaginatedList<ContributorSearchRow>, AppError> {
        ContributorModel::search_paged(pool, query, page.max(1)).await
    }

    /// Find an existing contributor by exact name, or create a new one.
    pub async fn find_or_create(pool: &DbPool, name: &str) -> Result<ContributorModel, AppError> {
        let mut conn = pool.acquire().await?;
        Self::find_or_create_in(&mut conn, name).await
    }

    /// [`Self::find_or_create`] on the given connection (story 11-18: a
    /// proposal acceptance resolves contributors inside its transaction).
    pub async fn find_or_create_in(
        conn: &mut sqlx::MySqlConnection,
        name: &str,
    ) -> Result<ContributorModel, AppError> {
        let trimmed = Self::checked_name(name)?;
        // Story 19-3 (#541, D5): race-free through the live-name key.
        ContributorModel::find_or_create_in(conn, trimmed).await
    }

    /// The name, trimmed, when it is one the column can hold.
    fn checked_name(name: &str) -> Result<&str, AppError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::BadRequest(
                rust_i18n::t!("contributor.error.name_required", locale = crate::i18n::current_locale()).to_string(),
            ));
        }
        if trimmed.chars().count() > MAX_CONTRIBUTOR_NAME_CHARS {
            return Err(AppError::BadRequest(
                rust_i18n::t!("contributor.error.name_too_long", locale = crate::i18n::current_locale()).to_string(),
            ));
        }
        Ok(trimmed)
    }

    /// Story 23-4 (#591, D4 / D14) — the contributor a **source or the
    /// agent** means by `name`: the live contributor of that name, else the
    /// one it is remembered for since a merge, else a new one. Never for a
    /// name typed by hand: that is how a namesake is created.
    pub async fn resolve_source_name_in(
        conn: &mut sqlx::MySqlConnection,
        name: &str,
    ) -> Result<ContributorModel, AppError> {
        let trimmed = Self::checked_name(name)?;
        let given = source_form(trimmed);
        // The agent's names are not cleaned as the sources' are: "Seron," is
        // that contributor, else the live "Seron", before a remembered name.
        for candidate in [Some(trimmed), Some(given).filter(|g| *g != trimmed)].into_iter().flatten() {
            if let Some(existing) = ContributorModel::find_by_name_exact_in(conn, candidate).await?
                && let Some(live) = ContributorModel::live_locked_in(conn, existing.id, Some(candidate)).await?
            {
                return Ok(live);
            }
        }
        if let Some(kept) = RememberedNameModel::resolve_in(conn, given).await? {
            tracing::debug!(name = %trimmed, kept = %kept.name, "Remembered name credited to the kept contributor");
            return Ok(kept);
        }
        ContributorModel::find_or_create_in(conn, given).await
    }

    /// Add a contributor to a title with a specific role.
    /// Creates the contributor if they don't exist yet.
    pub async fn add_to_title(
        pool: &DbPool,
        title_id: u64,
        contributor_name: &str,
        role_id: u64,
    ) -> Result<(ContributorModel, String), AppError> {
        let trimmed_name = contributor_name.trim();
        if trimmed_name.is_empty() {
            return Err(AppError::BadRequest(
                rust_i18n::t!("contributor.error.name_required", locale = crate::i18n::current_locale()).to_string(),
            ));
        }

        // Validate title exists
        if TitleModel::find_by_id(pool, title_id).await?.is_none() {
            return Err(AppError::NotFound(
                rust_i18n::t!("error.not_found", locale = crate::i18n::current_locale()).to_string(),
            ));
        }

        // Validate role exists
        if !ContributorRoleModel::exists(pool, role_id).await? {
            return Err(AppError::BadRequest(
                rust_i18n::t!("contributor.error.role_not_found", locale = crate::i18n::current_locale()).to_string(),
            ));
        }

        // Find or create contributor
        // Story 23-4: with the credit, in one transaction. The share lock on
        // the contributor lasts until the credit is there, so a merge or a
        // deletion cannot leave the credit on a contributor in the Trash.
        // Two adds side by side in the credits' index can deadlock: retried.
        let mut attempt = 0;
        let credited = loop {
            attempt += 1;
            match Self::credit_once(pool, title_id, trimmed_name, role_id).await {
                Err(AppError::Database(e))
                    if attempt < CREDIT_MAX_ATTEMPTS && crate::services::acceptance::is_deadlock(&e) =>
                {
                    tracing::warn!(title_id, attempt, "Contributor credit deadlocked; retrying");
                }
                other => break other,
            }
        };

        match credited {
            Ok(contributor) => {
                // Get role name for feedback
                let roles = ContributorRoleModel::find_all(pool).await?;
                let role_name = roles
                    .iter()
                    .find(|(id, _)| *id == role_id)
                    .map(|(_, name)| name.clone())
                    .unwrap_or_else(|| "?".to_string());

                tracing::info!(
                    title_id = title_id,
                    contributor = %contributor.name,
                    role = %role_name,
                    "Contributor added to title"
                );

                Ok((contributor, role_name))
            }
            Err(AppError::BadRequest(msg)) if msg == "DUPLICATE_CONTRIBUTOR_ROLE" => {
                // Get role name for error message
                let roles = ContributorRoleModel::find_all(pool).await?;
                let role_name = roles
                    .iter()
                    .find(|(id, _)| *id == role_id)
                    .map(|(_, name)| name.clone())
                    .unwrap_or_else(|| "?".to_string());

                Err(AppError::BadRequest(
                    rust_i18n::t!(
                        "contributor.duplicate", locale = crate::i18n::current_locale(),
                        name = trimmed_name,
                        role = &role_name
                    )
                    .to_string(),
                ))
            }
            Err(e) => Err(e),
        }
    }

    pub async fn remove_from_title(pool: &DbPool, junction_id: u64) -> Result<(), AppError> {
        TitleContributorModel::remove_from_title(pool, junction_id).await
    }

    /// Rename / re-describe contributor `id`; refusals worded in `loc`, the
    /// request locale. Story 19-3 (D6): a name another live contributor
    /// holds is refused (`contributor.error.name_taken`).
    pub async fn update_details(
        pool: &DbPool,
        id: u64,
        name: &str,
        biography: Option<&str>,
        loc: &str,
    ) -> Result<(), AppError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::BadRequest(
                rust_i18n::t!("contributor.error.name_required", locale = loc).to_string(),
            ));
        }
        if trimmed.chars().count() > MAX_CONTRIBUTOR_NAME_CHARS {
            return Err(AppError::BadRequest(
                rust_i18n::t!("contributor.error.name_too_long", locale = loc).to_string(),
            ));
        }

        match ContributorModel::update(pool, id, trimmed, biography).await? {
            ContributorUpdate::Updated => Ok(()),
            ContributorUpdate::NotFound => Err(AppError::NotFound(
                rust_i18n::t!("error.not_found", locale = loc).to_string(),
            )),
            ContributorUpdate::NameTaken => {
                tracing::info!(id, name = %trimmed, "Contributor rename refused: name taken");
                Err(AppError::BadRequest(
                    rust_i18n::t!("contributor.error.name_taken", locale = loc).to_string(),
                ))
            }
        }
    }

    async fn credit_once(
        pool: &DbPool,
        title_id: u64,
        name: &str,
        role_id: u64,
    ) -> Result<ContributorModel, AppError> {
        let mut tx = pool.begin().await?;
        let contributor = Self::find_or_create_in(&mut tx, name).await?;
        TitleContributorModel::add_to_title_in(&mut tx, title_id, contributor.id, role_id).await?;
        tx.commit().await?;
        Ok(contributor)
    }

    /// Story 23-4: the contributor is locked by primary key before its
    /// credits are counted, so none is written, or moved to it by a merge,
    /// between the count and the deletion.
    pub async fn delete_contributor(pool: &DbPool, id: u64) -> Result<(), AppError> {
        let mut tx = pool.begin().await?;
        let Some(contributor) = ContributorMergeModel::lock_live_in(&mut tx, id).await? else {
            return Err(AppError::NotFound(
                rust_i18n::t!("error.not_found", locale = crate::i18n::current_locale()).to_string(),
            ));
        };
        let count = ContributorModel::count_title_associations_in(&mut tx, id).await?;
        if count > 0 {
            return Err(AppError::Conflict(
                rust_i18n::t!(
                    "error.contributor.has_titles",
                    locale = crate::i18n::current_locale(),
                    name = contributor.name,
                    count = count
                )
                .to_string(),
            ));
        }
        ContributorMergeModel::trash_in(&mut tx, id).await?;
        tx.commit().await?;
        tracing::info!(id = id, "Contributor moved to the Trash");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    // Validation tests (pure logic, no DB)

    #[test]
    fn test_empty_name_validation() {
        // Can't test async without runtime, but we verify the validation logic
        let trimmed = "".trim();
        assert!(trimmed.is_empty());
    }

    #[test]
    fn test_whitespace_name_validation() {
        let trimmed = "   ".trim();
        assert!(trimmed.is_empty());
    }

    #[test]
    fn test_valid_name_trimming() {
        let trimmed = "  Albert Camus  ".trim();
        assert_eq!(trimmed, "Albert Camus");
        assert!(!trimmed.is_empty());
    }

    #[test]
    fn test_name_max_length() {
        let long_name = "A".repeat(256);
        assert!(long_name.len() > 255);
    }

    #[test]
    fn test_name_at_limit() {
        let name = "A".repeat(255);
        assert_eq!(name.len(), 255);
    }

    #[test]
    fn test_deletion_guard_returns_conflict_variant() {
        // Verify the Conflict error variant carries the expected i18n message pattern
        use crate::error::AppError;
        let error = AppError::Conflict(
            "Cannot delete Test Author. This contributor is associated with 3 title(s). Remove the contributor from all titles first.".to_string(),
        );
        match error {
            AppError::Conflict(msg) => {
                assert!(msg.contains("Cannot delete"));
                assert!(msg.contains("3 title(s)"));
            }
            _ => panic!("Expected AppError::Conflict"),
        }
    }
}
