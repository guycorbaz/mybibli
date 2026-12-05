use crate::db::DbPool;
use crate::error::AppError;
use crate::models::location::LocationModel;

pub struct LocationService;

/// Story 20-4 (#716) — longest description a location may carry, in
/// characters as the user sees them (see [`LocationService::normalize_description`]).
pub const DESCRIPTION_MAX_CHARS: usize = 500;

/// Story 20-4 — a description longer than [`DESCRIPTION_MAX_CHARS`]. The
/// route turns it into `location.description_too_long` next to the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptionTooLong;

/// Story 21-3 (D5, #732) — the edit-form field a location refusal belongs
/// to, so the form shows the message under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationField {
    Name,
    NodeType,
    Parent,
    Organizational,
}

/// Story 21-3 (#732) — why [`LocationService::update_location`] did not
/// save. The refusals are worded by the route in the request locale
/// ([`Self::localized`]); `App` is any other error (not found, version
/// conflict, database), propagated as itself.
#[derive(Debug)]
pub enum LocationEditError {
    NameRequired,
    InvalidNodeType,
    /// The chosen parent is the location itself or one of its descendants.
    Cycle,
    /// Organisational asked while volumes are shelved here.
    OrganizationalHasVolumes { count: u64 },
    App(AppError),
}

impl From<AppError> for LocationEditError {
    fn from(e: AppError) -> Self {
        Self::App(e)
    }
}

impl From<sqlx::Error> for LocationEditError {
    fn from(e: sqlx::Error) -> Self {
        Self::App(AppError::from(e))
    }
}

impl LocationEditError {
    /// The field this refusal is about (pure); `None` for `App`.
    pub fn field(&self) -> Option<LocationField> {
        match self {
            Self::NameRequired => Some(LocationField::Name),
            Self::InvalidNodeType => Some(LocationField::NodeType),
            Self::Cycle => Some(LocationField::Parent),
            Self::OrganizationalHasVolumes { .. } => Some(LocationField::Organizational),
            Self::App(_) => None,
        }
    }

    /// The message a librarian reads, in `loc` (copy unchanged since
    /// before story 21-3); `None` for `App`, which answers as itself.
    pub fn localized(&self, loc: &str) -> Option<String> {
        use rust_i18n::t;
        let message = match self {
            Self::NameRequired => t!("validation.required", locale = loc),
            Self::InvalidNodeType => t!("location.invalid_node_type", locale = loc),
            Self::Cycle => t!("location.cycle_detected", locale = loc),
            Self::OrganizationalHasVolumes { count } => t!(
                "location.organizational_blocked_has_volumes",
                locale = loc,
                count = count
            ),
            Self::App(_) => return None,
        };
        Some(message.to_string())
    }
}

impl LocationService {
    /// Story 20-4 (#716) — the description typed in the edit form, ready to
    /// store: trimmed; blank (empty or whitespace only) is `None`; anything
    /// else is kept exactly as trimmed (no line-ending or space rewrite,
    /// Rule #20).
    ///
    /// The length is counted as the user sees it (T-a): Unicode scalar
    /// values, with each `\r\n` — what a browser submits for a textarea
    /// line break — counted as one character.
    pub fn normalize_description(raw: &str) -> Result<Option<String>, DescriptionTooLong> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let seen_chars = trimmed.chars().count() - trimmed.matches("\r\n").count();
        if seen_chars > DESCRIPTION_MAX_CHARS {
            return Err(DescriptionTooLong);
        }
        Ok(Some(trimmed.to_string()))
    }

    /// Story 21-8 (#661 item 1, D12, Rule #20) — the canonical L-code of
    /// `code` when it is `l` or `L` followed by exactly 4 ASCII digits
    /// (`l0042` → `L0042`); `None` for anything else, which is never
    /// rewritten. The L-code counterpart of `VolumeService::normalize_vcode`,
    /// read wherever a V-code is read case-blind (catalog and home scans,
    /// search).
    pub fn normalize_lcode(code: &str) -> Option<String> {
        let digits = code.strip_prefix(['l', 'L'])?;
        (digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| format!("L{digits}"))
    }

    /// Validate L-code format: uppercase L + exactly 4 digits, L0000 rejected.
    pub fn validate_lcode(label: &str) -> bool {
        if label.len() != 5 {
            return false;
        }
        if !label.starts_with('L') {
            return false;
        }
        if label == "L0000" {
            return false;
        }
        label[1..].chars().all(|c| c.is_ascii_digit())
    }

    /// Highest L-code number the format allows: `L` + 4 digits, `L0000` rejected.
    const MAX_LCODE: i64 = 9999;

    /// Propose the **lowest unused** L-code, counting every row — soft-deleted
    /// included (#457).
    ///
    /// Two separate defects are fixed here, and it is worth keeping them apart.
    ///
    /// **The collision.** `storage_locations.label` carries a global `UNIQUE`
    /// index that soft-deletion does not release, while the proposal used to be
    /// computed over live rows only. Deleting a location therefore handed the
    /// next creation a code the deleted row still held, and the insert died on
    /// the index with a raw database error. The fix is to consider every row.
    ///
    /// That removes an asymmetry with [`LocationModel::highest_label_any`] which
    /// the code described as intentional. Re-reading it, only half was:
    /// `highest_label_any` ignores `deleted_at` because a printed sticker on a
    /// shelf outlives the row's trash state — sound. Nothing in that reasoning
    /// justified the *proposal* ignoring deleted rows.
    ///
    /// **The cliff.** The obvious repair — `MAX(all rows) + 1` — is wrong for a
    /// second reason, found by running the E2E suite against it: the space is
    /// only 9 999 codes, so once anything reaches the top the proposal returns
    /// "exhausted" forever, even with thousands of codes free lower down. A
    /// single high code, live or deleted, would brick location creation.
    /// Scanning for the lowest free number instead packs the space densely and
    /// has no cliff.
    ///
    /// A deleted location keeps its code reserved — that is deliberate, and it
    /// is what the "restore it, or purge it to free the code" message promises:
    /// purging the row from the Trash genuinely returns the code to the pool,
    /// because this scan then sees the gap.
    pub async fn get_next_available_lcode(pool: &DbPool) -> Result<String, AppError> {
        // Well-formed codes only. A row whose label somehow escaped
        // `validate_lcode` must not shift the numbering.
        let used: Vec<i64> = sqlx::query_scalar(
            "SELECT CAST(CAST(SUBSTRING(label, 2) AS UNSIGNED) AS SIGNED) \
             FROM storage_locations \
             WHERE label REGEXP '^L[0-9]{4}$' \
             ORDER BY 1",
        )
        .fetch_all(pool)
        .await?;

        // The list is sorted ascending; walk it looking for the first gap.
        // Duplicates cannot occur (UNIQUE index) but skipping them costs
        // nothing and keeps the walk correct if that ever changes.
        let mut candidate: i64 = 1;
        for n in used {
            if n < candidate {
                continue;
            }
            if n > candidate {
                break; // found a gap
            }
            candidate += 1;
        }

        if candidate > Self::MAX_LCODE {
            return Err(AppError::BadRequest(
                rust_i18n::t!("location.lcode_exhausted").to_string(),
            ));
        }
        Ok(format!("L{candidate:04}"))
    }

    /// Create a new location in the hierarchy.
    pub async fn create_location(
        pool: &DbPool,
        name: &str,
        node_type: &str,
        parent_id: Option<u64>,
        label: &str,
        is_organizational: bool,
    ) -> Result<LocationModel, AppError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::BadRequest(
                rust_i18n::t!("validation.required").to_string(),
            ));
        }

        if !Self::validate_lcode(label) {
            return Err(AppError::BadRequest(
                rust_i18n::t!("location.lcode_invalid").to_string(),
            ));
        }

        // Check L-code uniqueness. #457 — the lookup MUST include soft-deleted
        // rows: the UNIQUE index does not release on soft delete, so the
        // live-only `find_by_label` returned `None` for exactly the collision it
        // was meant to explain, and the insert then failed with a raw database
        // error. The two cases need different advice, so they get different
        // messages rather than one vague "already in use".
        if let Some((_, is_deleted)) = LocationModel::find_by_label_any_state(pool, label).await? {
            let key = if is_deleted {
                // Recoverable: the operator can restore the location from the
                // Trash panel, or purge it there to free the code for good.
                "location.lcode_in_trash"
            } else {
                "location.lcode_duplicate"
            };
            return Err(AppError::BadRequest(rust_i18n::t!(key).to_string()));
        }

        // Validate parent exists if provided
        if let Some(pid) = parent_id
            && LocationModel::find_by_id(pool, pid).await?.is_none()
        {
            return Err(AppError::NotFound(
                rust_i18n::t!("error.not_found").to_string(),
            ));
        }

        // Validate node_type exists in reference table
        let node_types = LocationModel::find_node_types(pool).await?;
        if !node_types.iter().any(|(_, nt)| nt == node_type) {
            return Err(AppError::BadRequest(
                rust_i18n::t!("location.invalid_node_type").to_string(),
            ));
        }

        let location =
            LocationModel::create(pool, name, node_type, parent_id, label, is_organizational)
                .await?;
        tracing::info!(id = location.id, name = %name, label = %label, "Location created");
        Ok(location)
    }

    /// Update a location with optimistic locking and cycle detection.
    ///
    /// CR #280 — if the form flips `is_organizational` from FALSE to
    /// TRUE on a row that still has volumes attached, refuse with the
    /// volume count (story 21-3: a typed refusal the route shows under the
    /// checkbox). Silent re-parenting of the volumes is
    /// explicitly rejected (the user must re-shelve them first; that
    /// also gives them a chance to think about WHERE the volumes
    /// should land instead of getting auto-orphaned).
    #[allow(clippy::too_many_arguments)]
    pub async fn update_location(
        pool: &DbPool,
        id: u64,
        version: i32,
        name: &str,
        node_type: &str,
        parent_id: Option<u64>,
        is_organizational: bool,
        description: Option<&str>,
    ) -> Result<LocationModel, LocationEditError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(LocationEditError::NameRequired);
        }

        // Validate node_type exists in reference table
        let node_types = LocationModel::find_node_types(pool).await?;
        if !node_types.iter().any(|(_, nt)| nt == node_type) {
            return Err(LocationEditError::InvalidNodeType);
        }

        // Validate parent exists and detect cycles
        if let Some(pid) = parent_id {
            if LocationModel::find_by_id(pool, pid).await?.is_none() {
                // The route answers it as the not-found page, in the
                // request locale.
                return Err(LocationEditError::App(AppError::NotFound(
                    rust_i18n::t!("error.not_found").to_string(),
                )));
            }
            Self::validate_parent_chain(pool, id, pid).await?;
        }

        // CR #280 — block the flip-to-organizational on a row that
        // still holds volumes. Reads the live count; a transient race
        // (volume just got assigned between this check and the UPDATE)
        // is acceptable because the worst case is the form re-render
        // showing the new count.
        if is_organizational {
            let attached = LocationModel::count_assigned_volumes(pool, id).await?;
            if attached > 0 {
                return Err(LocationEditError::OrganizationalHasVolumes { count: attached });
            }
        }

        let location = LocationModel::update_with_locking(
            pool,
            id,
            version,
            name,
            node_type,
            parent_id,
            is_organizational,
            description,
        )
        .await?;
        tracing::info!(id = id, name = %name, "Location updated");
        Ok(location)
    }

    /// Delete a location (soft-delete) with guards for children and volumes.
    /// The refusals are built in `loc`, the request locale (#698: they used
    /// to come out in the instance language).
    pub async fn delete_location(pool: &DbPool, id: u64, loc: &str) -> Result<(), AppError> {
        // Check for child locations
        let children_count: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM storage_locations WHERE parent_id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;

        if children_count.0 > 0 {
            return Err(AppError::BadRequest(
                rust_i18n::t!("location.has_children", locale = loc).to_string(),
            ));
        }

        // Check for volumes at this location
        let volume_count: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM volumes WHERE location_id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;

        if volume_count.0 > 0 {
            return Err(AppError::BadRequest(
                rust_i18n::t!("location.has_volumes", locale = loc, count = volume_count.0)
                    .to_string(),
            ));
        }

        crate::services::soft_delete::SoftDeleteService::soft_delete(pool, "storage_locations", id)
            .await?;

        tracing::info!(id = id, "Location deleted");
        Ok(())
    }

    /// Validate that setting parent_id won't create a cycle.
    /// Walks from new_parent_id upward; if target_id is found, it's a cycle.
    pub async fn validate_parent_chain(
        pool: &DbPool,
        target_id: u64,
        new_parent_id: u64,
    ) -> Result<(), LocationEditError> {
        if target_id == new_parent_id {
            return Err(LocationEditError::Cycle);
        }

        const MAX_DEPTH: usize = 20;
        let mut current_id = Some(new_parent_id);
        let mut depth = 0;

        while let Some(cid) = current_id {
            if depth >= MAX_DEPTH || cid == target_id {
                return Err(LocationEditError::Cycle);
            }
            let row: Option<(Option<i64>,)> = sqlx::query_as(
                "SELECT CAST(parent_id AS SIGNED) as parent_id FROM storage_locations WHERE id = ? AND deleted_at IS NULL",
            )
            .bind(cid)
            .fetch_optional(pool)
            .await?;

            current_id = row.and_then(|r| r.0.map(|v| v as u64));
            depth += 1;
        }

        Ok(())
    }

    /// Get recursive volume count for a location and all its descendants.
    pub async fn get_recursive_volume_count(pool: &DbPool, id: u64) -> Result<u64, AppError> {
        let row: (i64,) = sqlx::query_as(
            "WITH RECURSIVE descendants AS ( \
                 SELECT id FROM storage_locations WHERE id = ? AND deleted_at IS NULL \
                 UNION ALL \
                 SELECT sl.id FROM storage_locations sl \
                 JOIN descendants d ON sl.parent_id = d.id \
                 WHERE sl.deleted_at IS NULL \
             ) \
             SELECT COUNT(*) FROM volumes v \
             JOIN descendants d ON v.location_id = d.id \
             WHERE v.deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;

        Ok(row.0 as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─── Story 21-8 (#661 item 1, D12) — L-code in either case ─────

    #[test]
    fn normalize_lcode_accepts_either_case_of_l_and_four_ascii_digits() {
        for (input, expected) in [("l0042", "L0042"), ("L0042", "L0042"), ("l9999", "L9999")] {
            assert_eq!(LocationService::normalize_lcode(input).as_deref(), Some(expected), "{input}");
        }
    }

    #[test]
    fn normalize_lcode_leaves_every_other_shape_alone() {
        for input in ["", "l", "l042", "l00042", "l00a2", "L 0042", " l0042", "l٠٠٤٢", "V0042", "lieu1"] {
            assert_eq!(LocationService::normalize_lcode(input), None, "{input:?}");
        }
    }

    // ─── Story 21-3 — typed edit refusals ──────────────────────────

    #[test]
    fn each_edit_refusal_names_its_field() {
        use LocationField::*;
        assert_eq!(LocationEditError::NameRequired.field(), Some(Name));
        assert_eq!(LocationEditError::InvalidNodeType.field(), Some(NodeType));
        assert_eq!(LocationEditError::Cycle.field(), Some(Parent));
        assert_eq!(LocationEditError::OrganizationalHasVolumes { count: 1 }.field(), Some(Organizational));
        let app = LocationEditError::App(AppError::Internal("x".into()));
        assert_eq!(app.field(), None);
        assert_eq!(app.localized("en"), None);
    }

    /// AC4 — the refusal is worded in the locale asked for, not the
    /// instance language; copy unchanged.
    #[test]
    fn edit_refusals_follow_the_requested_locale() {
        let refusals = [
            LocationEditError::NameRequired,
            LocationEditError::InvalidNodeType,
            LocationEditError::Cycle,
            LocationEditError::OrganizationalHasVolumes { count: 3 },
        ];
        for err in &refusals {
            let en = err.localized("en").unwrap();
            let fr = err.localized("fr").unwrap();
            assert_ne!(en, fr, "{err:?}");
            for loc in ["en", "fr", "de", "it"] {
                let text = err.localized(loc).unwrap();
                assert!(!text.starts_with("location.") && !text.starts_with("validation."), "{loc}: {text}");
            }
        }
        assert_eq!(LocationEditError::Cycle.localized("en").unwrap(), "Cannot move: would create a circular hierarchy.");
        assert!(LocationEditError::OrganizationalHasVolumes { count: 3 }.localized("fr").unwrap().contains('3'));
    }

    // ─── Story 20-4 — description check ────────────────────────────

    #[test]
    fn description_of_exactly_the_limit_is_accepted() {
        let text = "é".repeat(DESCRIPTION_MAX_CHARS);
        assert_eq!(LocationService::normalize_description(&text), Ok(Some(text.clone())));
    }

    #[test]
    fn description_one_over_the_limit_is_refused() {
        let text = "x".repeat(DESCRIPTION_MAX_CHARS + 1);
        assert_eq!(LocationService::normalize_description(&text), Err(DescriptionTooLong));
    }

    #[test]
    fn blank_description_is_none() {
        assert_eq!(LocationService::normalize_description(""), Ok(None));
        assert_eq!(LocationService::normalize_description("  \r\n\t "), Ok(None));
    }

    #[test]
    fn description_is_trimmed_and_inner_text_kept() {
        assert_eq!(
            LocationService::normalize_description("  Left  bookcase,\r\n top shelf \n"),
            Ok(Some("Left  bookcase,\r\n top shelf".to_string()))
        );
    }

    #[test]
    fn a_textarea_line_break_counts_as_one_character() {
        // 499 characters + one CRLF = 500 as seen in the textarea: accepted,
        // and stored as received.
        let text = format!("{}\r\n{}", "a".repeat(250), "b".repeat(249));
        assert_eq!(LocationService::normalize_description(&text), Ok(Some(text.clone())));
        // One more character goes over.
        let over = format!("{}\r\n{}", "a".repeat(250), "b".repeat(250));
        assert_eq!(LocationService::normalize_description(&over), Err(DescriptionTooLong));
    }

    #[test]
    fn test_validate_lcode_valid() {
        assert!(LocationService::validate_lcode("L0001"));
        assert!(LocationService::validate_lcode("L9999"));
        assert!(LocationService::validate_lcode("L0042"));
    }

    #[test]
    fn test_validate_lcode_l0000_rejected() {
        assert!(!LocationService::validate_lcode("L0000"));
    }

    #[test]
    fn test_validate_lcode_invalid_prefix() {
        assert!(!LocationService::validate_lcode("V0001"));
        assert!(!LocationService::validate_lcode("X0001"));
    }

    #[test]
    fn test_validate_lcode_wrong_length() {
        assert!(!LocationService::validate_lcode("L001"));
        assert!(!LocationService::validate_lcode("L00001"));
        assert!(!LocationService::validate_lcode(""));
    }

    #[test]
    fn test_validate_lcode_non_numeric() {
        assert!(!LocationService::validate_lcode("LABCD"));
        assert!(!LocationService::validate_lcode("L00A1"));
    }

    #[test]
    fn test_validate_lcode_lowercase() {
        assert!(!LocationService::validate_lcode("l0001"));
    }

    // ─── #457 — L-code collision after soft-delete ─────────────────

    /// Helper: insert a location directly, optionally soft-deleted.
    #[cfg(test)]
    async fn seed_location(pool: &DbPool, name: &str, label: &str, deleted: bool) -> u64 {
        let nt: String = sqlx::query_scalar(
            "SELECT name FROM location_node_types WHERE deleted_at IS NULL ORDER BY id LIMIT 1",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        let r = sqlx::query(
            "INSERT INTO storage_locations (name, node_type, label) VALUES (?, ?, ?)",
        )
        .bind(name)
        .bind(&nt)
        .bind(label)
        .execute(pool)
        .await
        .unwrap();
        let id = r.last_insert_id();
        if deleted {
            sqlx::query("UPDATE storage_locations SET deleted_at = NOW() WHERE id = ?")
                .bind(id)
                .execute(pool)
                .await
                .unwrap();
        }
        id
    }

    /// The heart of #457: the proposal must not hand back a code that a
    /// soft-deleted row still holds, because the UNIQUE index does not release
    /// on soft delete and the insert would then die.
    #[sqlx::test(migrations = "./migrations")]
    async fn next_lcode_skips_codes_held_by_soft_deleted_rows(pool: sqlx::MySqlPool) {
        seed_location(&pool, "Shelf A", "L0001", true).await;

        let next = LocationService::get_next_available_lcode(&pool).await.unwrap();
        assert_ne!(
            next, "L0001",
            "the proposal must not return a code a deleted row still holds"
        );
        assert_eq!(next, "L0002");
    }

    /// The pre-#457 behaviour, stated as a test so the regression is explicit:
    /// with a live-rows-only MAX, deleting the highest code walks the proposal
    /// backwards onto it.
    #[sqlx::test(migrations = "./migrations")]
    async fn next_lcode_does_not_walk_backwards_after_a_delete(pool: sqlx::MySqlPool) {
        seed_location(&pool, "Shelf A", "L0001", false).await;
        seed_location(&pool, "Shelf B", "L0002", false).await;
        assert_eq!(
            LocationService::get_next_available_lcode(&pool).await.unwrap(),
            "L0003"
        );

        // Delete the highest one. The proposal must stay at L0003.
        sqlx::query("UPDATE storage_locations SET deleted_at = NOW() WHERE label = 'L0002'")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            LocationService::get_next_available_lcode(&pool).await.unwrap(),
            "L0003",
            "a delete must not make the proposal reuse the freed code"
        );
    }

    /// #457 — the cliff that `MAX + 1` would have introduced, and which the E2E
    /// suite actually hit: one code near the top must not brick creation while
    /// thousands are free below it.
    #[sqlx::test(migrations = "./migrations")]
    async fn a_high_code_does_not_exhaust_the_space(pool: sqlx::MySqlPool) {
        seed_location(&pool, "Top", "L9998", false).await;

        let next = LocationService::get_next_available_lcode(&pool).await.unwrap();
        assert_eq!(
            next, "L0001",
            "the proposal must fill from the bottom, not stall at the top"
        );
    }

    /// Gaps are filled densely, and a soft-deleted row keeps its code reserved
    /// — which is precisely what the "purge it to free the code" advice means.
    #[sqlx::test(migrations = "./migrations")]
    async fn next_lcode_fills_the_lowest_gap_and_respects_reserved_codes(
        pool: sqlx::MySqlPool,
    ) {
        seed_location(&pool, "One", "L0001", false).await;
        seed_location(&pool, "Two", "L0002", true).await; // in the Trash
        seed_location(&pool, "Four", "L0004", false).await;

        // L0003 is the lowest genuinely free code: L0002 is still held by the
        // trashed row and must not be proposed.
        assert_eq!(
            LocationService::get_next_available_lcode(&pool).await.unwrap(),
            "L0003"
        );

        // Purging the trashed row returns its code to the pool.
        sqlx::query("DELETE FROM storage_locations WHERE label = 'L0002'")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            LocationService::get_next_available_lcode(&pool).await.unwrap(),
            "L0002",
            "a purge must genuinely free the code, as the error message promises"
        );
    }

    /// Typing a code held by a soft-deleted row must explain the situation
    /// rather than fail on the database index.
    #[sqlx::test(migrations = "./migrations")]
    async fn create_with_a_trashed_lcode_explains_instead_of_failing_on_the_index(
        pool: sqlx::MySqlPool,
    ) {
        seed_location(&pool, "Old shelf", "L0007", true).await;
        let nt: String = sqlx::query_scalar(
            "SELECT name FROM location_node_types WHERE deleted_at IS NULL ORDER BY id LIMIT 1",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let err = LocationService::create_location(&pool, "New shelf", &nt, None, "L0007", false)
            .await
            .expect_err("creating with a trashed L-code must fail");

        match err {
            AppError::BadRequest(msg) => {
                assert!(
                    msg.to_lowercase().contains("trash")
                        || msg.to_lowercase().contains("corbeille"),
                    "the message must name the Trash so the operator knows the way out, got: {msg}"
                );
            }
            other => panic!("expected BadRequest, got {other:?}"),
        }
    }

    /// A live collision keeps its own, different message — the two situations
    /// need different advice.
    #[sqlx::test(migrations = "./migrations")]
    async fn create_with_a_live_lcode_keeps_the_plain_duplicate_message(pool: sqlx::MySqlPool) {
        seed_location(&pool, "Live shelf", "L0008", false).await;
        let nt: String = sqlx::query_scalar(
            "SELECT name FROM location_node_types WHERE deleted_at IS NULL ORDER BY id LIMIT 1",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let err = LocationService::create_location(&pool, "Another", &nt, None, "L0008", false)
            .await
            .expect_err("creating with a live L-code must fail");

        match err {
            AppError::BadRequest(msg) => assert!(
                !msg.to_lowercase().contains("trash")
                    && !msg.to_lowercase().contains("corbeille"),
                "a live collision must NOT mention the Trash, got: {msg}"
            ),
            other => panic!("expected BadRequest, got {other:?}"),
        }
    }

    /// The lookup must see both states and report which one it found.
    #[sqlx::test(migrations = "./migrations")]
    async fn find_by_label_any_state_reports_the_deleted_flag(pool: sqlx::MySqlPool) {
        seed_location(&pool, "Live", "L0011", false).await;
        seed_location(&pool, "Trashed", "L0012", true).await;

        let (live, live_deleted) = LocationModel::find_by_label_any_state(&pool, "L0011")
            .await
            .unwrap()
            .expect("live row must be found");
        assert_eq!(live.name, "Live");
        assert!(!live_deleted);

        let (dead, dead_deleted) = LocationModel::find_by_label_any_state(&pool, "L0012")
            .await
            .unwrap()
            .expect("soft-deleted row must be found too");
        assert_eq!(dead.name, "Trashed");
        assert!(dead_deleted);

        assert!(
            LocationModel::find_by_label_any_state(&pool, "L9998")
                .await
                .unwrap()
                .is_none()
        );
        // The live-only lookup must still NOT see the deleted row — the two
        // helpers have different contracts and both are relied upon.
        assert!(LocationModel::find_by_label(&pool, "L0012").await.unwrap().is_none());
    }
}
