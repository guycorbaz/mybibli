//! Story 11-9 (AR29) — agent proposals and their items.
//!
//! Row access only: validation, transition rules and staleness live in
//! `services::proposals`. Functions that a later story must run inside a
//! larger transaction (filing, staleness, accept-and-apply in 11-17)
//! take `&mut MySqlConnection`; a `PoolConnection` or a `Transaction`
//! derefs to it.
//!
//! MariaDB gotchas (CLAUDE.md): JSON columns are read with
//! `CAST(col AS CHAR)`, TIMESTAMP columns with `CAST(col AS DATETIME)`
//! (dynamic queries).

use std::collections::HashMap;

use chrono::NaiveDateTime;
use sqlx::{MySqlConnection, Row};

use crate::db::DbPool;
use crate::error::AppError;
use crate::models::DEFAULT_PAGE_SIZE;

/// What a proposal suggests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProposalKind {
    SeriesCreate,
    SeriesAttach,
    Metadata,
    Cover,
    /// Story 13-9 (#581) — attach one of the library's labels to a title
    /// or a volume.
    LabelAttach,
    /// Story 15-4 (#590) — modify an existing series (name, type, total,
    /// expected-tome removals).
    SeriesUpdate,
    /// Story 15-5 (#564) — a volume's current value and, when it has no
    /// purchase price, its list price at publication.
    VolumeValue,
    /// Story 23-11 (#591) — two titles or two contributors are the same;
    /// decided by an administrator only.
    Merge,
}

impl ProposalKind {
    pub const ALL: [ProposalKind; 8] = [
        ProposalKind::SeriesCreate,
        ProposalKind::SeriesAttach,
        ProposalKind::Metadata,
        ProposalKind::Cover,
        ProposalKind::LabelAttach,
        ProposalKind::SeriesUpdate,
        ProposalKind::VolumeValue,
        ProposalKind::Merge,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ProposalKind::SeriesCreate => "series_create",
            ProposalKind::SeriesAttach => "series_attach",
            ProposalKind::Metadata => "metadata",
            ProposalKind::Cover => "cover",
            ProposalKind::LabelAttach => "label_attach",
            ProposalKind::SeriesUpdate => "series_update",
            ProposalKind::VolumeValue => "volume_value",
            ProposalKind::Merge => "merge",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// Lifecycle state of a proposal. `Pending` is the only non-final state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProposalStatus {
    Pending,
    Accepted,
    Rejected,
    Stale,
}

impl ProposalStatus {
    pub const ALL: [ProposalStatus; 4] = [
        ProposalStatus::Pending,
        ProposalStatus::Accepted,
        ProposalStatus::Rejected,
        ProposalStatus::Stale,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ProposalStatus::Pending => "pending",
            ProposalStatus::Accepted => "accepted",
            ProposalStatus::Rejected => "rejected",
            ProposalStatus::Stale => "stale",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// `true` for `accepted`, `rejected` and `stale`: nothing leaves them.
    pub fn is_final(&self) -> bool {
        !matches!(self, ProposalStatus::Pending)
    }

    /// The transition table: only `pending` → one of the three final
    /// states. Every other pair — including `pending` → `pending` — is
    /// refused.
    pub fn can_transition_to(&self, to: ProposalStatus) -> bool {
        matches!(self, ProposalStatus::Pending) && to.is_final()
    }
}

/// Table an item may target. The SQL identifier comes only from this
/// enum, never from input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProposalTargetTable {
    Titles,
    Series,
    /// Story 13-9 (#581) — a label proposal on a volume.
    Volumes,
    /// Story 23-11 (#591) — a merge of two contributors.
    Contributors,
}

impl ProposalTargetTable {
    pub const ALL: [ProposalTargetTable; 4] = [
        ProposalTargetTable::Titles,
        ProposalTargetTable::Series,
        ProposalTargetTable::Volumes,
        ProposalTargetTable::Contributors,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ProposalTargetTable::Titles => "titles",
            ProposalTargetTable::Series => "series",
            ProposalTargetTable::Volumes => "volumes",
            ProposalTargetTable::Contributors => "contributors",
        }
    }

    /// The English noun agent-facing messages use for a row of the table.
    pub fn noun(&self) -> &'static str {
        match self {
            ProposalTargetTable::Titles => "title",
            ProposalTargetTable::Series => "series",
            ProposalTargetTable::Volumes => "volume",
            ProposalTargetTable::Contributors => "contributor",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// An existing entity an item acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProposalTarget {
    pub table: ProposalTargetTable,
    pub id: u64,
}

/// State of a target row as read now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetRowState {
    pub version: i32,
    pub deleted: bool,
}

/// One proposal row.
#[derive(Debug, Clone)]
pub struct ProposalRow {
    pub id: u64,
    pub kind: ProposalKind,
    pub status: ProposalStatus,
    pub api_key_id: u64,
    pub api_key_label: Option<String>,
    /// Raw JSON text of the `sources` column.
    pub sources_json: String,
    pub decided_by: Option<u64>,
    pub decided_by_username: Option<String>,
    pub decided_at: Option<NaiveDateTime>,
    pub rejection_reason: Option<String>,
    /// Story 11-17 — the series an accepted `series_create` created.
    pub applied_series_id: Option<u64>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub version: i32,
}

/// One item row.
#[derive(Debug, Clone)]
pub struct ProposalItemRow {
    pub id: u64,
    pub proposal_id: u64,
    pub target: Option<ProposalTarget>,
    pub target_version: Option<i32>,
    /// Raw JSON text of the `proposed_values` column.
    pub proposed_values_json: String,
    pub version: i32,
}

/// One line of the proposals list.
#[derive(Debug, Clone)]
pub struct ProposalSummaryRow {
    pub id: u64,
    pub kind: ProposalKind,
    pub status: ProposalStatus,
    pub api_key_id: u64,
    pub api_key_label: Option<String>,
    pub item_count: i64,
    pub created_at: NaiveDateTime,
    pub decided_at: Option<NaiveDateTime>,
    /// Story 11-15 — the librarian's reason, for a rejected proposal.
    pub rejection_reason: Option<String>,
    /// Story 11-15 — the key stored at filing (`None`: never blocks).
    pub equivalence_key: Option<String>,
}

/// Story 11-15 — the subject parts of one live item (see
/// `services::proposal_history::SubjectLine`).
#[derive(Debug, Clone)]
pub struct SubjectLineRow {
    pub proposal_id: u64,
    pub target: Option<ProposalTarget>,
    pub line: Option<String>,
    pub field: Option<String>,
    /// `proposed_values.name` (a series line), or `label_name` (a label
    /// line, story 13-9).
    pub name: Option<String>,
    /// `proposed_values.fingerprint` (cover items, story 12-2).
    pub fingerprint: Option<String>,
    /// `proposed_values.label_id` (label items, story 13-9).
    pub label_id: Option<u64>,
}

/// Story 11-15 — the newest live rejection of an equivalence key, with
/// the database clock read in the same statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatestRejection {
    pub proposal_id: u64,
    pub api_key_id: u64,
    pub decided_at: NaiveDateTime,
    pub rejection_reason: Option<String>,
    pub now: NaiveDateTime,
}

/// List filters; every `None` means "any".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProposalFilter {
    pub status: Option<ProposalStatus>,
    pub kind: Option<ProposalKind>,
    pub api_key_id: Option<u64>,
}

/// An item to insert (target version already read by the service).
#[derive(Debug, Clone)]
pub struct NewItemRow<'a> {
    pub target: Option<(ProposalTarget, i32)>,
    pub proposed_values_json: &'a str,
}

/// What a guarded status update sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusUpdate {
    pub to: ProposalStatus,
    pub decided_by: Option<u64>,
    pub rejection_reason: Option<String>,
}

fn parse_enum<T>(raw: &str, column: &str, parse: fn(&str) -> Option<T>) -> Result<T, AppError> {
    parse(raw).ok_or_else(|| AppError::Internal(format!("unexpected {column} value: {raw}")))
}

// The `api_keys` and `users` joins deliberately carry no
// `deleted_at IS NULL`: a proposal keeps showing the label of the key
// that filed it after the key is revoked or deleted, and the name of the
// user who decided it after that user is deactivated (AC4, AC5). The row
// itself only disappears when purged (`decided_by` is then SET NULL).
// The COALESCE is CAST to CHAR: on a server whose default charset is not
// utf8mb4 (CI's MariaDB), `users.username` and `proposals.decided_by_name`
// carry different collations and the bare COALESCE decodes as VARBINARY.
const PROPOSAL_SELECT: &str = "SELECT p.id, p.kind, p.status, p.api_key_id, k.label AS api_key_label, \
     CAST(p.sources AS CHAR) AS sources, CAST(p.decided_by AS SIGNED) AS decided_by, \
     CAST(COALESCE(u.username, p.decided_by_name) AS CHAR) AS decided_by_username, \
     CAST(p.decided_at AS DATETIME) AS decided_at, p.rejection_reason, \
     CAST(p.applied_series_id AS SIGNED) AS applied_series_id, \
     CAST(p.created_at AS DATETIME) AS created_at, CAST(p.updated_at AS DATETIME) AS updated_at, \
     p.version \
     FROM proposals p \
     LEFT JOIN api_keys k ON k.id = p.api_key_id \
     LEFT JOIN users u ON u.id = p.decided_by";

const ITEM_SELECT: &str = "SELECT id, proposal_id, target_table, CAST(target_id AS SIGNED) AS target_id, target_version, \
     CAST(proposed_values AS CHAR) AS proposed_values, version \
     FROM proposal_items";

pub struct ProposalModel;

/// A field of the `identity` snapshot of metadata and cover items that a
/// non-hand write carries into pending items (whitelisted JSON paths).
#[derive(Debug, Clone, Copy)]
enum IdentityField {
    Title,
    Isbn,
    MediaType,
}

impl IdentityField {
    fn json_path(self) -> &'static str {
        match self {
            Self::Title => "$.identity.title",
            Self::Isbn => "$.identity.isbn",
            Self::MediaType => "$.identity.media_type",
        }
    }
}

impl ProposalModel {
    fn proposal_from_row(r: &sqlx::mysql::MySqlRow) -> Result<ProposalRow, AppError> {
        let kind: String = r.try_get("kind")?;
        let status: String = r.try_get("status")?;
        Ok(ProposalRow {
            id: r.try_get("id")?,
            kind: parse_enum(&kind, "proposals.kind", ProposalKind::parse)?,
            status: parse_enum(&status, "proposals.status", ProposalStatus::parse)?,
            api_key_id: r.try_get("api_key_id")?,
            api_key_label: r.try_get("api_key_label")?,
            sources_json: r.try_get("sources")?,
            decided_by: r.try_get::<Option<i64>, _>("decided_by")?.map(|v| v as u64),
            decided_by_username: r.try_get("decided_by_username")?,
            decided_at: r.try_get("decided_at")?,
            rejection_reason: r.try_get("rejection_reason")?,
            applied_series_id: r
                .try_get::<Option<i64>, _>("applied_series_id")?
                .map(|v| v as u64),
            created_at: r.try_get("created_at")?,
            updated_at: r.try_get("updated_at")?,
            version: r.try_get("version")?,
        })
    }

    fn target_from_row(r: &sqlx::mysql::MySqlRow) -> Result<Option<ProposalTarget>, AppError> {
        let table: Option<String> = r.try_get("target_table")?;
        let target_id: Option<u64> = r.try_get::<Option<i64>, _>("target_id")?.map(|v| v as u64);
        Ok(match (table, target_id) {
            (Some(t), Some(id)) => Some(ProposalTarget {
                table: parse_enum(
                    &t,
                    "proposal_items.target_table",
                    ProposalTargetTable::parse,
                )?,
                id,
            }),
            _ => None,
        })
    }

    fn item_from_row(r: &sqlx::mysql::MySqlRow) -> Result<ProposalItemRow, AppError> {
        let target = Self::target_from_row(r)?;
        Ok(ProposalItemRow {
            id: r.try_get("id")?,
            proposal_id: r.try_get("proposal_id")?,
            target,
            target_version: r.try_get("target_version")?,
            proposed_values_json: r.try_get("proposed_values")?,
            version: r.try_get("version")?,
        })
    }

    /// Insert a pending proposal; returns its id. `equivalence_key` is
    /// story 11-15's subject key (`None`: matches no subject shape).
    pub async fn insert_proposal(
        conn: &mut MySqlConnection,
        kind: ProposalKind,
        api_key_id: u64,
        sources_json: &str,
        equivalence_key: Option<&str>,
    ) -> Result<u64, AppError> {
        let res = sqlx::query(
            "INSERT INTO proposals (kind, status, api_key_id, sources, equivalence_key) \
             VALUES (?, 'pending', ?, ?, ?)",
        )
        .bind(kind.as_str())
        .bind(api_key_id)
        .bind(sources_json)
        .bind(equivalence_key)
        .execute(&mut *conn)
        .await?;
        Ok(res.last_insert_id())
    }

    /// Insert one item of a proposal; returns its id.
    pub async fn insert_item(
        conn: &mut MySqlConnection,
        proposal_id: u64,
        item: &NewItemRow<'_>,
    ) -> Result<u64, AppError> {
        let (table, id, version) = match item.target {
            Some((t, v)) => (Some(t.table.as_str()), Some(t.id), Some(v)),
            None => (None, None, None),
        };
        let res = sqlx::query(
            "INSERT INTO proposal_items (proposal_id, target_table, target_id, target_version, proposed_values) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(proposal_id)
        .bind(table)
        .bind(id)
        .bind(version)
        .bind(item.proposed_values_json)
        .execute(&mut *conn)
        .await?;
        Ok(res.last_insert_id())
    }

    /// Current state of the given rows of one target table, by id. Rows
    /// that no longer exist (hard-purged) are absent from the map. With
    /// `live_only`, soft-deleted rows are absent too. With `lock`, the
    /// read is a locking read (`FOR UPDATE`): it sees the latest committed
    /// rows rather than the transaction's snapshot, and holds them until
    /// the transaction ends, so a staleness check followed by an apply in
    /// the same transaction (story 11-17) cannot miss a concurrent edit.
    pub async fn target_states(
        conn: &mut MySqlConnection,
        table: ProposalTargetTable,
        ids: &[u64],
        live_only: bool,
        lock: bool,
    ) -> Result<HashMap<u64, TargetRowState>, AppError> {
        let mut out = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let live = if live_only {
            " AND deleted_at IS NULL"
        } else {
            ""
        };
        let lock = if lock { " FOR UPDATE" } else { "" };
        // `table` comes from the enum, never from input.
        let sql = format!(
            "SELECT id, version, CAST(deleted_at IS NOT NULL AS SIGNED) AS is_deleted FROM {} WHERE id IN ({placeholders}){live}{lock}",
            table.as_str()
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for id in ids {
            q = q.bind(id);
        }
        for r in q.fetch_all(&mut *conn).await? {
            let deleted: i64 = r.try_get("is_deleted")?;
            out.insert(
                r.try_get("id")?,
                TargetRowState {
                    version: r.try_get("version")?,
                    deleted: deleted != 0,
                },
            );
        }
        Ok(out)
    }

    /// A live proposal by id.
    pub async fn find(
        conn: &mut MySqlConnection,
        id: u64,
    ) -> Result<Option<ProposalRow>, AppError> {
        let sql = format!("{PROPOSAL_SELECT} WHERE p.id = ? AND p.deleted_at IS NULL");
        let row = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?;
        row.as_ref().map(Self::proposal_from_row).transpose()
    }

    /// Live items of a proposal, in filing order.
    ///
    /// With `lock` (a decision is being made), the read is a locking
    /// read (`LOCK IN SHARE MODE`): it sees items removed or added after
    /// the caller's snapshot and keeps them from changing until the
    /// transaction ends.
    pub async fn items(
        conn: &mut MySqlConnection,
        proposal_id: u64,
        lock: bool,
    ) -> Result<Vec<ProposalItemRow>, AppError> {
        let lock = if lock { " LOCK IN SHARE MODE" } else { "" };
        let sql =
            format!("{ITEM_SELECT} WHERE proposal_id = ? AND deleted_at IS NULL ORDER BY id{lock}");
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(proposal_id)
            .fetch_all(&mut *conn)
            .await?;
        rows.iter().map(Self::item_from_row).collect()
    }

    /// Lock a live proposal row (`FOR UPDATE`) and return its status.
    pub async fn lock_status(
        conn: &mut MySqlConnection,
        id: u64,
    ) -> Result<Option<ProposalStatus>, AppError> {
        let status: Option<String> = sqlx::query_scalar(
            "SELECT status FROM proposals WHERE id = ? AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        status
            .map(|s| parse_enum(&s, "proposals.status", ProposalStatus::parse))
            .transpose()
    }

    /// Move a live `pending` proposal to a final state. The status guard
    /// is part of the `WHERE`, so of two concurrent deciders only one
    /// updates a row. Returns the number of rows updated (0 or 1).
    pub async fn update_status_from_pending(
        conn: &mut MySqlConnection,
        id: u64,
        update: &StatusUpdate,
    ) -> Result<u64, AppError> {
        let res = sqlx::query(
            "UPDATE proposals SET status = ?, decided_by = ?, \
             decided_by_name = (SELECT username FROM users WHERE id = ?), decided_at = NOW(), \
             rejection_reason = ?, version = version + 1 \
             WHERE id = ? AND status = 'pending' AND deleted_at IS NULL",
        )
        .bind(update.to.as_str())
        .bind(update.decided_by)
        .bind(update.decided_by)
        .bind(update.rejection_reason.as_deref())
        .bind(id)
        .execute(&mut *conn)
        .await?;
        Ok(res.rows_affected())
    }

    /// Whether the key may file proposals: it exists, is neither revoked
    /// nor deleted, and has the `propose` scope. The row is share-locked
    /// until the filing transaction ends.
    ///
    /// **Lock order for story 11-14 (revocation):** lock the `api_keys`
    /// row first (`UPDATE api_keys … ` or `SELECT … FOR UPDATE`), then
    /// mark the key's pending proposals stale. A revocation that touched
    /// `proposals` first could deadlock with an in-flight filing (which
    /// holds this share lock and then inserts into `proposals`); in the
    /// prescribed order it simply waits for the filing to commit and
    /// then sees the new proposal.
    pub async fn lock_filing_key(
        conn: &mut MySqlConnection,
        api_key_id: u64,
    ) -> Result<bool, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT id FROM api_keys WHERE id = ? AND scope = 'propose' \
             AND revoked_at IS NULL AND deleted_at IS NULL LOCK IN SHARE MODE",
        )
        .bind(api_key_id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found.is_some())
    }

    /// Whether `user_id` is an active user (the login predicate:
    /// `active = TRUE AND deleted_at IS NULL`, story 8-3). A locking read:
    /// a deactivation committed after the caller's snapshot is seen, and
    /// one still in flight waits for the decision.
    pub async fn is_active_user(
        conn: &mut MySqlConnection,
        user_id: u64,
    ) -> Result<bool, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT id FROM users WHERE id = ? AND active = TRUE AND deleted_at IS NULL \
             LOCK IN SHARE MODE",
        )
        .bind(user_id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found.is_some())
    }

    /// Story 11-12 — [`Self::lock_filing_key`] with an exclusive lock:
    /// series proposals filed with the same key are serialised, so their
    /// duplicate checks (below) and their insert cannot interleave. Same
    /// lock order as the share lock (key row first).
    pub async fn lock_filing_key_exclusive(
        conn: &mut MySqlConnection,
        api_key_id: u64,
    ) -> Result<bool, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT id FROM api_keys WHERE id = ? AND scope = 'propose' \
             AND revoked_at IS NULL AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(api_key_id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found.is_some())
    }

    /// Story 11-12 — the oldest live pending proposal with a live item
    /// targeting `table`/`id`, if any. A plain read: called right after
    /// [`Self::lock_filing_key_exclusive`] (a locking read, which opens no
    /// snapshot), it sees every filing committed before that lock was
    /// granted — without the range locks a locking read would take on
    /// this unindexed predicate (review round 2, D-11-12-13).
    pub async fn pending_targeting(
        conn: &mut MySqlConnection,
        table: ProposalTargetTable,
        id: u64,
    ) -> Result<Option<u64>, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT p.id FROM proposals p \
             JOIN proposal_items i ON i.proposal_id = p.id AND i.deleted_at IS NULL \
             WHERE p.deleted_at IS NULL AND p.status = 'pending' \
               AND i.target_table = ? AND i.target_id = ? \
             ORDER BY p.id ASC LIMIT 1",
        )
        .bind(table.as_str())
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// Story 12-5 (#563) — after a title correction accepted through
    /// proposal `except_id`, rewrite `identity.title` from `old` to `new`
    /// in the live items of the other pending proposals on the title.
    /// Runs in the decision transaction, after the title row lock: it
    /// takes row locks on other proposals' items in the reverse order of
    /// proposal → items → title (same as 12-2's cover read) — a
    /// simultaneous decision on the title may deadlock and is retried; a
    /// simultaneous *edit* of another proposal on the title (11-19, not
    /// retried) may lose the deadlock and report an error to its
    /// librarian (two librarians on one title — accepted).
    pub async fn carry_identity_title(
        conn: &mut MySqlConnection,
        title_id: u64,
        except_id: u64,
        old: &str,
        new: &str,
    ) -> Result<u64, AppError> {
        Self::carry_identity(conn, title_id, except_id, IdentityField::Title, old, new).await
    }

    /// Story 17-3 (#565) — after the boot repair rewrote a title's stored
    /// ISBN to its ISBN-13 (same identifier, re-encoded), rewrite
    /// `identity.isbn` from `old` to `new` in the live items of the pending
    /// proposals on the title, so the repair does not outdate them
    /// (`proposals::title_moved`). Same two-step lock scope as
    /// [`Self::carry_identity_title`].
    pub async fn carry_identity_isbn(
        conn: &mut MySqlConnection,
        title_id: u64,
        old: &str,
        new: &str,
    ) -> Result<u64, AppError> {
        Self::carry_identity(conn, title_id, 0, IdentityField::Isbn, old, new).await
    }

    /// Story 23-7 — a correction of the media type or of the ISBN accepted
    /// through proposal `except_id` is no re-identification: the other
    /// pending items on the title carry the new value, as
    /// [`Self::carry_identity_title`] does for the name. `None`: the title
    /// had no ISBN.
    pub async fn carry_identity_codes(
        conn: &mut MySqlConnection,
        title_id: u64,
        except_id: u64,
        media_type: Option<(&str, &str)>,
        isbn: Option<(Option<&str>, &str)>,
    ) -> Result<(), AppError> {
        if let Some((old, new)) = media_type {
            Self::carry_identity(conn, title_id, except_id, IdentityField::MediaType, old, new).await?;
        }
        if let Some((old, new)) = isbn {
            // A JSON null reads as the text `null`, which is no ISBN.
            let old = old.unwrap_or("null");
            Self::carry_identity(conn, title_id, except_id, IdentityField::Isbn, old, new).await?;
        }
        Ok(())
    }

    async fn carry_identity(
        conn: &mut MySqlConnection,
        title_id: u64,
        except_id: u64,
        field: IdentityField,
        old: &str,
        new: &str,
    ) -> Result<u64, AppError> {
        let path = field.json_path();
        // Two steps (CI deadlock, story 12-6): a multi-table UPDATE …
        // JOIN proposals filtered on `status = 'pending'` share-locked
        // every pending proposal of the library through
        // `idx_proposals_status`, and deadlocked with a rejection on
        // another title. The ids come from a plain read starting on the
        // title's items; the UPDATE then locks those item rows only.
        let ids: Vec<u64> = sqlx::query_scalar(
            "SELECT i.id FROM proposal_items i FORCE INDEX (idx_proposal_items_target) \
             STRAIGHT_JOIN proposals p ON p.id = i.proposal_id \
             WHERE i.target_table = 'titles' AND i.target_id = ? AND i.deleted_at IS NULL \
               AND p.status = 'pending' AND p.deleted_at IS NULL AND p.id <> ?",
        )
        .bind(title_id)
        .bind(except_id)
        .fetch_all(&mut *conn)
        .await?;
        if ids.is_empty() {
            return Ok(0);
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "UPDATE proposal_items \
             SET proposed_values = JSON_SET(proposed_values, '{path}', ?) \
             WHERE id IN ({placeholders}) AND deleted_at IS NULL \
               AND JSON_UNQUOTE(JSON_EXTRACT(proposed_values, '{path}')) = ?"
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(new);
        for id in &ids {
            q = q.bind(id);
        }
        let done = q.bind(old).execute(&mut *conn).await?;
        Ok(done.rows_affected())
    }

    /// Story 13-4 (#578, review round 2) — the live `description` items of
    /// pending metadata proposals: `(item id, target title id, values,
    /// edited by a librarian)`. A plain, non-locking read (consistent
    /// snapshot): the repair then writes each item by primary key, so no
    /// lock is taken on a status range (lock-scope rule, epic 12 retro A1).
    pub async fn pending_description_items_in(
        conn: &mut MySqlConnection,
    ) -> Result<Vec<(u64, Option<u64>, String, bool)>, AppError> {
        let rows: Vec<(u64, Option<u64>, String, Option<NaiveDateTime>)> = sqlx::query_as(
            "SELECT i.id, i.target_id, CAST(i.proposed_values AS CHAR), \
                    CAST(i.edited_at AS DATETIME) \
             FROM proposals p STRAIGHT_JOIN proposal_items i ON i.proposal_id = p.id \
             WHERE p.status = 'pending' AND p.kind = 'metadata' AND p.deleted_at IS NULL \
               AND i.deleted_at IS NULL \
               AND JSON_UNQUOTE(JSON_EXTRACT(i.proposed_values, '$.field')) = 'description' \
             ORDER BY i.id ASC",
        )
        .fetch_all(&mut *conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, target, values, edited_at)| (id, target, values, edited_at.is_some()))
            .collect())
    }

    /// Story 13-4 (#578, review round 2) — overwrite one item's values (by
    /// primary key). A data repair, not an edit: `original_values` /
    /// `edited_*` and `version` stay as they are.
    pub async fn set_item_values_in(
        conn: &mut MySqlConnection,
        item_id: u64,
        values: &serde_json::Value,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE proposal_items SET proposed_values = ? WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(values)
        .bind(item_id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Story 12-2 (review) — overwrite a proposal's equivalence key (a
    /// rejection records the key of its live lines).
    pub async fn set_equivalence_key(
        conn: &mut MySqlConnection,
        id: u64,
        key: &str,
    ) -> Result<(), AppError> {
        sqlx::query("UPDATE proposals SET equivalence_key = ? WHERE id = ?")
            .bind(key)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        Ok(())
    }

    /// Story 12-2 (review) — whether another live cover proposal on the
    /// title was accepted at or after `since` (this proposal's filing).
    /// Its image is installed after its commit, so until then the URL
    /// alone does not show that the cover changed. A locking read (share
    /// mode): under REPEATABLE READ a plain read would use the snapshot
    /// taken before this transaction waited for the title lock, and miss
    /// an acceptance committed meanwhile (review round 2).
    pub async fn cover_accepted_since(
        conn: &mut MySqlConnection,
        title_id: u64,
        since: NaiveDateTime,
        except_id: u64,
    ) -> Result<bool, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            // Starts on the title's items (CI deadlock, story 12-6): the
            // share locks stay on this title's items and their proposals,
            // never on a status range of the whole library.
            "SELECT p.id FROM proposal_items i FORCE INDEX (idx_proposal_items_target) \
             STRAIGHT_JOIN proposals p ON p.id = i.proposal_id \
             WHERE i.target_table = 'titles' AND i.target_id = ? AND i.deleted_at IS NULL \
               AND p.deleted_at IS NULL AND p.kind = 'cover' AND p.status = 'accepted' \
               AND p.id <> ? AND p.decided_at >= ? \
             LIMIT 1 LOCK IN SHARE MODE",
        )
        .bind(title_id)
        .bind(except_id)
        .bind(since)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found.is_some())
    }

    /// Story 11-12 — the oldest live pending `series_create` proposal
    /// whose series line (`"line": "series"`, no target) proposes `name`,
    /// compared case- and accent-insensitively. Both sides are converted
    /// to utf8mb4 explicitly so the server's default charset (CI) cannot
    /// change the comparison. A plain read (see [`Self::pending_targeting`]).
    pub async fn pending_series_create_named(
        conn: &mut MySqlConnection,
        name: &str,
    ) -> Result<Option<u64>, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT p.id FROM proposals p \
             JOIN proposal_items i ON i.proposal_id = p.id AND i.deleted_at IS NULL \
             WHERE p.deleted_at IS NULL AND p.status = 'pending' AND p.kind = 'series_create' \
               AND i.target_table IS NULL \
               AND JSON_UNQUOTE(JSON_EXTRACT(i.proposed_values, '$.line')) = 'series' \
               AND CONVERT(JSON_UNQUOTE(JSON_EXTRACT(i.proposed_values, '$.name')) USING utf8mb4) \
                   COLLATE utf8mb4_unicode_ci = CONVERT(? USING utf8mb4) COLLATE utf8mb4_unicode_ci \
             ORDER BY p.id ASC LIMIT 1",
        )
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// #628 — the oldest live pending `series_update` proposal that renames
    /// a series to `name`, under the same comparison as
    /// [`Self::pending_series_create_named`]. A plain read.
    pub async fn pending_series_rename_to(
        conn: &mut MySqlConnection,
        name: &str,
    ) -> Result<Option<u64>, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT p.id FROM proposals p \
             JOIN proposal_items i ON i.proposal_id = p.id AND i.deleted_at IS NULL \
             WHERE p.deleted_at IS NULL AND p.status = 'pending' AND p.kind = 'series_update' \
               AND JSON_UNQUOTE(JSON_EXTRACT(i.proposed_values, '$.line')) = 'series_update' \
               AND CONVERT(JSON_UNQUOTE(JSON_EXTRACT(i.proposed_values, '$.name')) USING utf8mb4) \
                   COLLATE utf8mb4_unicode_ci = CONVERT(? USING utf8mb4) COLLATE utf8mb4_unicode_ci \
             ORDER BY p.id ASC LIMIT 1",
        )
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// Story 11-12 — the oldest live series named `name` under the same
    /// comparison as [`Self::pending_series_create_named`] (case- and
    /// accent-insensitive, independent of the server charset), with its
    /// stored name. A plain read: filing takes no series lock — a share
    /// lock here would lock every series row (no index serves the
    /// predicate) and could deadlock with an acceptance locking a series
    /// (11-12 review round 2). Accepting a creation uses the locking
    /// variant [`Self::lock_series_named`], taken before any title lock.
    pub async fn active_series_named(
        conn: &mut MySqlConnection,
        name: &str,
    ) -> Result<Option<(u64, String)>, AppError> {
        let found: Option<(u64, String)> = sqlx::query_as(
            "SELECT id, CAST(name AS CHAR) FROM series \
             WHERE deleted_at IS NULL \
               AND CONVERT(name USING utf8mb4) COLLATE utf8mb4_unicode_ci \
                   = CONVERT(? USING utf8mb4) COLLATE utf8mb4_unicode_ci \
             ORDER BY id ASC LIMIT 1",
        )
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// Story 15-4 — a live series other than `except_id` with this name
    /// (case and accents ignored, like [`Self::active_series_named`]) —
    /// so a case-only rename still sees another series of that name. A
    /// plain read: a locking read through the collation function would
    /// scan, and lock, every series.
    pub async fn other_series_named(
        conn: &mut MySqlConnection,
        name: &str,
        except_id: u64,
    ) -> Result<Option<(u64, String)>, AppError> {
        let found: Option<(u64, String)> = sqlx::query_as(
            "SELECT id, CAST(name AS CHAR) FROM series \
             WHERE deleted_at IS NULL AND id <> ? \
               AND CONVERT(name USING utf8mb4) COLLATE utf8mb4_unicode_ci \
                   = CONVERT(? USING utf8mb4) COLLATE utf8mb4_unicode_ci \
             ORDER BY id ASC LIMIT 1",
        )
        .bind(except_id)
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// Story 11-17 — [`Self::active_series_named`] as a locking read
    /// (`FOR UPDATE`), for accepting a `series_create`: no index serves
    /// the comparison, so the scan locks the `series` rows and gaps it
    /// reads, and a concurrent creation of the same name waits for this
    /// transaction (then sees its series). Called before any title row is
    /// locked (series before titles, like an attach). Returns the stored
    /// name of the oldest match.
    pub async fn lock_series_named(
        conn: &mut MySqlConnection,
        name: &str,
    ) -> Result<Option<String>, AppError> {
        let found: Option<String> = sqlx::query_scalar(
            "SELECT CAST(name AS CHAR) FROM series \
             WHERE deleted_at IS NULL \
               AND CONVERT(name USING utf8mb4) COLLATE utf8mb4_unicode_ci \
                   = CONVERT(? USING utf8mb4) COLLATE utf8mb4_unicode_ci \
             ORDER BY id ASC LIMIT 1 FOR UPDATE",
        )
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// One page of live proposals, newest first.
    pub async fn list(
        pool: &DbPool,
        filter: &ProposalFilter,
        page: u32,
    ) -> Result<(Vec<ProposalSummaryRow>, u64), AppError> {
        let mut where_sql = String::from("p.deleted_at IS NULL");
        if filter.status.is_some() {
            where_sql.push_str(" AND p.status = ?");
        }
        if filter.kind.is_some() {
            where_sql.push_str(" AND p.kind = ?");
        }
        if filter.api_key_id.is_some() {
            where_sql.push_str(" AND p.api_key_id = ?");
        }

        let count_sql = format!("SELECT COUNT(*) FROM proposals p WHERE {where_sql}");
        let list_sql = format!(
            "SELECT p.id, p.kind, p.status, p.api_key_id, k.label AS api_key_label, \
             (SELECT COUNT(*) FROM proposal_items i WHERE i.proposal_id = p.id AND i.deleted_at IS NULL) AS item_count, \
             CAST(p.created_at AS DATETIME) AS created_at, CAST(p.decided_at AS DATETIME) AS decided_at, \
             p.rejection_reason, CAST(p.equivalence_key AS CHAR) AS equivalence_key \
             FROM proposals p LEFT JOIN api_keys k ON k.id = p.api_key_id \
             WHERE {where_sql} ORDER BY p.created_at DESC, p.id DESC LIMIT ? OFFSET ?"
        );

        let mut count_q = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(count_sql));
        let mut list_q = sqlx::query(sqlx::AssertSqlSafe(list_sql));
        if let Some(s) = filter.status {
            count_q = count_q.bind(s.as_str());
            list_q = list_q.bind(s.as_str());
        }
        if let Some(k) = filter.kind {
            count_q = count_q.bind(k.as_str());
            list_q = list_q.bind(k.as_str());
        }
        if let Some(key) = filter.api_key_id {
            count_q = count_q.bind(key);
            list_q = list_q.bind(key);
        }
        // One transaction, one snapshot: the total matches the page.
        let mut tx = pool.begin().await?;
        let total = count_q.fetch_one(&mut *tx).await?;
        let offset = u64::from(page.max(1) - 1) * u64::from(DEFAULT_PAGE_SIZE);
        let rows = list_q
            .bind(DEFAULT_PAGE_SIZE)
            .bind(offset)
            .fetch_all(&mut *tx)
            .await?;
        tx.commit().await?;

        let items = rows
            .iter()
            .map(|r| {
                let kind: String = r.try_get("kind")?;
                let status: String = r.try_get("status")?;
                Ok(ProposalSummaryRow {
                    id: r.try_get("id")?,
                    kind: parse_enum(&kind, "proposals.kind", ProposalKind::parse)?,
                    status: parse_enum(&status, "proposals.status", ProposalStatus::parse)?,
                    api_key_id: r.try_get("api_key_id")?,
                    api_key_label: r.try_get("api_key_label")?,
                    item_count: r.try_get("item_count")?,
                    created_at: r.try_get("created_at")?,
                    decided_at: r.try_get("decided_at")?,
                    rejection_reason: r.try_get("rejection_reason")?,
                    equivalence_key: r.try_get("equivalence_key")?,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        Ok((items, total.max(0) as u64))
    }

    // ── Story 11-14: cover staging ─────────────────────────────────

    /// The staged-cover file names a cover proposal still needs: items
    /// (live) of live cover proposals that are `pending`, or `accepted`
    /// less than `grace_secs` ago (promotion runs after the accept
    /// commit). Plain read.
    pub async fn staged_cover_files_to_keep(
        pool: &DbPool,
        grace_secs: u64,
    ) -> Result<Vec<String>, AppError> {
        let names: Vec<Option<String>> = sqlx::query_scalar(
            "SELECT CAST(JSON_UNQUOTE(JSON_EXTRACT(pi.proposed_values, '$.staged_file')) AS CHAR) \
             FROM proposal_items pi JOIN proposals p ON p.id = pi.proposal_id \
             WHERE p.kind = 'cover' AND p.deleted_at IS NULL AND pi.deleted_at IS NULL \
               AND (p.status = 'pending' \
                    OR (p.status = 'accepted' AND p.decided_at > NOW() - INTERVAL ? SECOND))",
        )
        .bind(grace_secs)
        .fetch_all(pool)
        .await?;
        Ok(names.into_iter().flatten().collect())
    }

    /// Every staged-cover file name any cover proposal item names,
    /// whatever its status or soft-delete state. Plain read.
    pub async fn staged_cover_files_referenced(pool: &DbPool) -> Result<Vec<String>, AppError> {
        let names: Vec<Option<String>> = sqlx::query_scalar(
            "SELECT CAST(JSON_UNQUOTE(JSON_EXTRACT(pi.proposed_values, '$.staged_file')) AS CHAR) \
             FROM proposal_items pi JOIN proposals p ON p.id = pi.proposal_id \
             WHERE p.kind = 'cover'",
        )
        .fetch_all(pool)
        .await?;
        Ok(names.into_iter().flatten().collect())
    }

    /// The staged-cover file names of the given proposals' items.
    pub async fn staged_cover_files_of(
        conn: &mut MySqlConnection,
        proposal_ids: &[u64],
    ) -> Result<Vec<String>, AppError> {
        if proposal_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; proposal_ids.len()].join(", ");
        let sql = format!(
            "SELECT CAST(JSON_UNQUOTE(JSON_EXTRACT(pi.proposed_values, '$.staged_file')) AS CHAR) \
             FROM proposal_items pi JOIN proposals p ON p.id = pi.proposal_id \
             WHERE p.kind = 'cover' AND p.id IN ({placeholders})"
        );
        let mut q = sqlx::query_scalar::<_, Option<String>>(sqlx::AssertSqlSafe(sql));
        for id in proposal_ids {
            q = q.bind(id);
        }
        Ok(q.fetch_all(&mut *conn)
            .await?
            .into_iter()
            .flatten()
            .collect())
    }

    /// Story 11-14 — how many live pending proposals of `kind` the key
    /// has filed. Plain read (after `lock_filing_key_exclusive` when it
    /// must bind).
    pub async fn count_pending_of_kind_for_key(
        conn: &mut MySqlConnection,
        api_key_id: u64,
        kind: ProposalKind,
    ) -> Result<u64, AppError> {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM proposals WHERE api_key_id = ? AND kind = ? \
             AND status = 'pending' AND deleted_at IS NULL",
        )
        .bind(api_key_id)
        .bind(kind.as_str())
        .fetch_one(&mut *conn)
        .await?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    /// Story 11-21 (FR143) — how many live proposals await a decision:
    /// the nav badge and the dashboard indicator. Every `pending` row
    /// counts, including one with no line left to apply (D-11-21-2).
    /// Index-only on `idx_proposals_status (status, deleted_at)` — it
    /// runs on every Librarian+ page render.
    pub async fn count_pending(pool: &DbPool) -> Result<u64, AppError> {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM proposals WHERE status = 'pending' AND deleted_at IS NULL",
        )
        .fetch_one(pool)
        .await?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    // ── Story 11-15: history and resubmission delay ────────────────

    /// The value of a live `settings` row, if any. Plain read.
    pub async fn setting_value(
        conn: &mut MySqlConnection,
        key: &str,
    ) -> Result<Option<String>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT CAST(setting_value AS CHAR) FROM settings \
             WHERE setting_key = ? AND deleted_at IS NULL",
        )
        .bind(key)
        .fetch_optional(&mut *conn)
        .await?)
    }

    /// The newest live `rejected` proposal with this equivalence key, and
    /// the database's `NOW()`. A plain read on the indexed key: called
    /// after the filing key is locked, on the filing transaction's
    /// snapshot: a rejection committing while the filing runs may be
    /// missed (accepted, single librarian — D-11-15-8, #535).
    pub async fn latest_rejection(
        conn: &mut MySqlConnection,
        equivalence_key: &str,
    ) -> Result<Option<LatestRejection>, AppError> {
        let row = sqlx::query(
            "SELECT id, api_key_id, CAST(decided_at AS DATETIME) AS decided_at, \
             rejection_reason, CAST(NOW() AS DATETIME) AS now_at FROM proposals \
             WHERE equivalence_key = ? AND status = 'rejected' AND deleted_at IS NULL \
               AND decided_at IS NOT NULL \
             ORDER BY decided_at DESC, id DESC LIMIT 1",
        )
        .bind(equivalence_key)
        .fetch_optional(&mut *conn)
        .await?;
        row.map(|r| {
            Ok(LatestRejection {
                proposal_id: r.try_get("id")?,
                api_key_id: r.try_get("api_key_id")?,
                decided_at: r.try_get("decided_at")?,
                rejection_reason: r.try_get("rejection_reason")?,
                now: r.try_get("now_at")?,
            })
        })
        .transpose()
    }

    /// The newest live rejection date of each given equivalence key
    /// (keys without one are absent). Plain read.
    pub async fn latest_rejection_dates(
        conn: &mut MySqlConnection,
        keys: &[&str],
    ) -> Result<HashMap<String, NaiveDateTime>, AppError> {
        if keys.is_empty() {
            return Ok(HashMap::new());
        }
        let placeholders = vec!["?"; keys.len()].join(", ");
        let sql = format!(
            "SELECT CAST(equivalence_key AS CHAR) AS k, CAST(MAX(decided_at) AS DATETIME) AS at \
             FROM proposals \
             WHERE equivalence_key IN ({placeholders}) AND status = 'rejected' \
               AND deleted_at IS NULL AND decided_at IS NOT NULL \
             GROUP BY equivalence_key"
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for k in keys {
            q = q.bind(*k);
        }
        let mut out = HashMap::new();
        for r in q.fetch_all(&mut *conn).await? {
            out.insert(r.try_get("k")?, r.try_get("at")?);
        }
        Ok(out)
    }

    /// Story 12-2 (#535) — the live rejections whose equivalence key
    /// starts with `prefix` (e.g. `metadata:titles/7:`), newest first,
    /// each with its key; `now` is the database clock. Plain read. The
    /// prefix is built by the caller from a numeric id: it holds no `%`,
    /// `_` or `\`, so it needs no `LIKE` escaping.
    pub async fn rejections_with_key_prefix(
        conn: &mut MySqlConnection,
        prefix: &str,
    ) -> Result<Vec<(String, LatestRejection)>, AppError> {
        debug_assert!(!prefix.contains(['%', '_', '\\']));
        let rows = sqlx::query(
            "SELECT id, api_key_id, CAST(equivalence_key AS CHAR) AS k, \
             CAST(decided_at AS DATETIME) AS decided_at, rejection_reason, \
             CAST(NOW() AS DATETIME) AS now_at FROM proposals \
             WHERE equivalence_key LIKE CONCAT(?, '%') AND status = 'rejected' \
               AND deleted_at IS NULL AND decided_at IS NOT NULL \
             ORDER BY decided_at DESC, id DESC",
        )
        .bind(prefix)
        .fetch_all(&mut *conn)
        .await?;
        rows.iter()
            .map(|r| {
                Ok((
                    r.try_get("k")?,
                    LatestRejection {
                        proposal_id: r.try_get("id")?,
                        api_key_id: r.try_get("api_key_id")?,
                        decided_at: r.try_get("decided_at")?,
                        rejection_reason: r.try_get("rejection_reason")?,
                        now: r.try_get("now_at")?,
                    },
                ))
            })
            .collect()
    }

    /// The subject parts (target, `line`, `field`, `name`) of the live
    /// series / field / cover / label / series-update / current-value lines of the given proposals, in filing
    /// order. Title and expected-tome lines are skipped (a series
    /// proposal may carry up to 999 of them).
    pub async fn subject_lines(
        conn: &mut MySqlConnection,
        proposal_ids: &[u64],
    ) -> Result<Vec<SubjectLineRow>, AppError> {
        if proposal_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; proposal_ids.len()].join(", ");
        let sql = format!(
            "SELECT proposal_id, target_table, CAST(target_id AS SIGNED) AS target_id, line, \
                    CAST(JSON_UNQUOTE(JSON_EXTRACT(proposed_values, '$.field')) AS CHAR) AS field, \
                    CAST(JSON_UNQUOTE(COALESCE(JSON_EXTRACT(proposed_values, '$.name'), \
                         JSON_EXTRACT(proposed_values, '$.label_name'))) AS CHAR) AS name, \
                    CAST(JSON_UNQUOTE(JSON_EXTRACT(proposed_values, '$.fingerprint')) AS CHAR) AS fingerprint, \
                    CAST(JSON_UNQUOTE(JSON_EXTRACT(proposed_values, '$.label_id')) AS SIGNED) AS label_id \
             FROM (SELECT id, proposal_id, target_table, target_id, proposed_values, \
                          CAST(JSON_UNQUOTE(JSON_EXTRACT(proposed_values, '$.line')) AS CHAR) AS line \
                   FROM proposal_items \
                   WHERE proposal_id IN ({placeholders}) AND deleted_at IS NULL) i \
             WHERE line IN ('series', 'field', 'credit', 'cover', 'label', 'series_update', 'current_value', \
                            'list_price', 'merge_kept', 'merge_duplicate') \
             ORDER BY proposal_id, id"
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for id in proposal_ids {
            q = q.bind(id);
        }
        q.fetch_all(&mut *conn)
            .await?
            .iter()
            .map(|r| {
                Ok(SubjectLineRow {
                    proposal_id: r.try_get("proposal_id")?,
                    target: Self::target_from_row(r)?,
                    line: r.try_get("line")?,
                    field: r.try_get("field")?,
                    name: r.try_get("name")?,
                    fingerprint: r.try_get("fingerprint")?,
                    label_id: r
                        .try_get::<Option<i64>, _>("label_id")?
                        .and_then(|v| u64::try_from(v).ok()),
                })
            })
            .collect()
    }

    /// Lock and return the ids of a key's live pending proposals (story
    /// 11-14, revocation). Call after locking the key row (see
    /// [`Self::lock_filing_key`] for the lock order).
    pub async fn lock_pending_of_key(
        conn: &mut MySqlConnection,
        api_key_id: u64,
    ) -> Result<Vec<u64>, AppError> {
        Ok(sqlx::query_scalar(
            // Story 13-14 (#554): start from the key index, never from the
            // status range — two concurrent revocations deadlocked when the
            // optimizer could lock the library-wide pending range
            // (lock-scope rule, epic 12 retro A1).
            "SELECT id FROM proposals FORCE INDEX (idx_proposals_api_key) \
             WHERE api_key_id = ? AND status = 'pending' \
             AND deleted_at IS NULL ORDER BY id FOR UPDATE",
        )
        .bind(api_key_id)
        .fetch_all(&mut *conn)
        .await?)
    }

    // ── Story 11-16: the proposals page ────────────────────────────

    /// Lock a live proposal row (`FOR UPDATE`) and return its status and
    /// `version` (optimistic lock of the reject form).
    pub async fn lock_status_version(
        conn: &mut MySqlConnection,
        id: u64,
    ) -> Result<Option<(ProposalStatus, i32)>, AppError> {
        let row = sqlx::query(
            "SELECT status, version FROM proposals WHERE id = ? AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        row.map(|r| {
            let status: String = r.try_get("status")?;
            Ok((
                parse_enum(&status, "proposals.status", ProposalStatus::parse)?,
                r.try_get("version")?,
            ))
        })
        .transpose()
    }

    /// Story 11-17 — lock a live proposal row (`FOR UPDATE`) and return
    /// its kind, status and `version` (optimistic lock of the accept form).
    pub async fn lock_for_decision(
        conn: &mut MySqlConnection,
        id: u64,
    ) -> Result<Option<(ProposalKind, ProposalStatus, i32)>, AppError> {
        let row = sqlx::query(
            "SELECT kind, status, version FROM proposals \
             WHERE id = ? AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        row.map(|r| {
            let kind: String = r.try_get("kind")?;
            let status: String = r.try_get("status")?;
            Ok((
                parse_enum(&kind, "proposals.kind", ProposalKind::parse)?,
                parse_enum(&status, "proposals.status", ProposalStatus::parse)?,
                r.try_get("version")?,
            ))
        })
        .transpose()
    }

    /// Story 11-17 — record the series an accepted `series_create`
    /// created (same transaction as the decision).
    pub async fn set_applied_series_in(
        conn: &mut MySqlConnection,
        id: u64,
        series_id: u64,
    ) -> Result<(), AppError> {
        sqlx::query("UPDATE proposals SET applied_series_id = ? WHERE id = ?")
            .bind(series_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        Ok(())
    }

    /// Live titles among `ids`: title, cover URL and media type (for the
    /// proposals page labels). Deleted titles are absent.
    pub async fn live_title_briefs(
        pool: &DbPool,
        ids: &[u64],
    ) -> Result<HashMap<u64, TitleBrief>, AppError> {
        let mut out = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "SELECT id, CAST(title AS CHAR) AS title, CAST(cover_image_url AS CHAR) AS cover_image_url, \
             CAST(media_type AS CHAR) AS media_type \
             FROM titles WHERE id IN ({placeholders}) AND deleted_at IS NULL"
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for id in ids {
            q = q.bind(id);
        }
        for r in q.fetch_all(pool).await? {
            out.insert(
                r.try_get("id")?,
                TitleBrief {
                    title: r.try_get("title")?,
                    cover_image_url: r.try_get("cover_image_url")?,
                    media_type: r.try_get("media_type")?,
                },
            );
        }
        Ok(out)
    }

    /// Story 13-9 — live volumes among `ids` with their live title (for
    /// the proposals page labels). A deleted volume, or one whose title is
    /// deleted, is absent.
    pub async fn live_volume_briefs(
        pool: &DbPool,
        ids: &[u64],
    ) -> Result<HashMap<u64, VolumeBrief>, AppError> {
        let mut conn = pool.acquire().await?;
        Self::live_volume_briefs_in(&mut conn, ids).await
    }

    /// [`Self::live_volume_briefs`] on the given connection (plain read).
    pub async fn live_volume_briefs_in(
        conn: &mut MySqlConnection,
        ids: &[u64],
    ) -> Result<HashMap<u64, VolumeBrief>, AppError> {
        let mut out = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "SELECT v.id, CAST(v.label AS CHAR) AS code, v.title_id, CAST(t.title AS CHAR) AS title \
             FROM volumes v JOIN titles t ON t.id = v.title_id AND t.deleted_at IS NULL \
             WHERE v.id IN ({placeholders}) AND v.deleted_at IS NULL"
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for id in ids {
            q = q.bind(id);
        }
        for r in q.fetch_all(&mut *conn).await? {
            out.insert(
                r.try_get("id")?,
                VolumeBrief {
                    code: r.try_get("code")?,
                    title_id: r.try_get("title_id")?,
                    title: r.try_get("title")?,
                },
            );
        }
        Ok(out)
    }

    /// Story 13-9 — the oldest live pending `label_attach` proposal whose
    /// live item puts `label_id` on `table`/`id`. A plain read that starts
    /// from the target index (lock-scope rule, epic 12 retro A1); called
    /// after [`Self::lock_filing_key_exclusive`], it sees every filing
    /// committed before that lock was granted (D-11-12-13).
    pub async fn pending_label_attach(
        conn: &mut MySqlConnection,
        table: ProposalTargetTable,
        id: u64,
        label_id: u64,
    ) -> Result<Option<u64>, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT p.id FROM proposal_items i FORCE INDEX (idx_proposal_items_target) \
             STRAIGHT_JOIN proposals p ON p.id = i.proposal_id \
             WHERE i.target_table = ? AND i.target_id = ? AND i.deleted_at IS NULL \
               AND p.kind = 'label_attach' AND p.status = 'pending' AND p.deleted_at IS NULL \
               AND CAST(JSON_UNQUOTE(JSON_EXTRACT(i.proposed_values, '$.label_id')) AS SIGNED) = ? \
             ORDER BY p.id ASC LIMIT 1",
        )
        .bind(table.as_str())
        .bind(id)
        .bind(label_id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// Story 23-11 — the oldest live pending `merge` proposal naming both
    /// records, whichever is kept. Starts from the target index; plain read.
    pub async fn pending_merge(
        conn: &mut MySqlConnection,
        table: ProposalTargetTable,
        a: u64,
        b: u64,
    ) -> Result<Option<u64>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT p.id FROM proposal_items i FORCE INDEX (idx_proposal_items_target) \
             STRAIGHT_JOIN proposals p ON p.id = i.proposal_id \
             STRAIGHT_JOIN proposal_items other ON other.proposal_id = p.id \
             WHERE i.target_table = ? AND i.target_id = ? AND i.deleted_at IS NULL \
               AND other.target_table = i.target_table AND other.target_id = ? AND other.deleted_at IS NULL \
               AND p.kind = 'merge' AND p.status = 'pending' AND p.deleted_at IS NULL \
             ORDER BY p.id ASC LIMIT 1",
        )
        .bind(table.as_str())
        .bind(a)
        .bind(b)
        .fetch_optional(&mut *conn)
        .await?)
    }

    /// Every live pending proposal on a record (story 23-6, D13). Starts from
    /// the target index; plain read.
    pub async fn pending_on(pool: &DbPool, table: ProposalTargetTable, id: u64) -> Result<Vec<u64>, AppError> {
        Ok(sqlx::query_scalar(
            "SELECT DISTINCT p.id FROM proposal_items i FORCE INDEX (idx_proposal_items_target) \
             STRAIGHT_JOIN proposals p ON p.id = i.proposal_id \
             WHERE i.target_table = ? AND i.target_id = ? AND i.deleted_at IS NULL \
               AND p.status = 'pending' AND p.deleted_at IS NULL ORDER BY p.id",
        )
        .bind(table.as_str())
        .bind(id)
        .fetch_all(pool)
        .await?)
    }

    /// Story 15-5 — the oldest live pending `volume_value` proposal on a
    /// volume (D4: one at a time). Starts from the target index (lock
    /// scope, epic 12 retro A1); plain read.
    pub async fn pending_volume_value(
        conn: &mut MySqlConnection,
        volume_id: u64,
    ) -> Result<Option<u64>, AppError> {
        let found: Option<u64> = sqlx::query_scalar(
            "SELECT p.id FROM proposal_items i FORCE INDEX (idx_proposal_items_target) \
             STRAIGHT_JOIN proposals p ON p.id = i.proposal_id \
             WHERE i.target_table = 'volumes' AND i.target_id = ? AND i.deleted_at IS NULL \
               AND p.kind = 'volume_value' AND p.status = 'pending' AND p.deleted_at IS NULL \
             ORDER BY p.id ASC LIMIT 1",
        )
        .bind(volume_id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(found)
    }

    /// Names of the live series among `ids`. Deleted series are absent.
    pub async fn live_series_names(
        pool: &DbPool,
        ids: &[u64],
    ) -> Result<HashMap<u64, String>, AppError> {
        let mut out = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "SELECT id, CAST(name AS CHAR) AS name FROM series \
             WHERE id IN ({placeholders}) AND deleted_at IS NULL"
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for id in ids {
            q = q.bind(id);
        }
        for r in q.fetch_all(pool).await? {
            out.insert(r.try_get("id")?, r.try_get("name")?);
        }
        Ok(out)
    }

    // ── Story 11-19: editing a proposal before deciding it ─────────

    /// The edit trail of a proposal: every item a librarian edited or
    /// removed (`edited_at` set), live **and removed** — this read
    /// deliberately includes soft-deleted items (a removed line is part
    /// of the decision trail, FR146). Filing order.
    pub async fn item_trail(
        conn: &mut MySqlConnection,
        proposal_id: u64,
    ) -> Result<Vec<ItemTrailRow>, AppError> {
        let rows = sqlx::query(
            "SELECT id, target_table, CAST(target_id AS SIGNED) AS target_id, \
                    CAST(proposed_values AS CHAR) AS proposed_values, \
                    CAST(original_values AS CHAR) AS original_values, \
                    CAST(edited_by_name AS CHAR) AS edited_by_name, \
                    CAST(edited_at AS DATETIME) AS edited_at, \
                    CAST(deleted_at IS NOT NULL AS SIGNED) AS removed \
             FROM proposal_items \
             WHERE proposal_id = ? AND edited_at IS NOT NULL \
             ORDER BY id",
        )
        .bind(proposal_id)
        .fetch_all(&mut *conn)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(ItemTrailRow {
                    id: r.try_get("id")?,
                    target: Self::target_from_row(r)?,
                    proposed_values_json: r.try_get("proposed_values")?,
                    original_values_json: r.try_get("original_values")?,
                    edited_by_name: r.try_get("edited_by_name")?,
                    edited_at: r.try_get("edited_at")?,
                    removed: r.try_get::<i64, _>("removed")? != 0,
                })
            })
            .collect()
    }

    /// Replace a live item's `proposed_values`, keeping the agent's
    /// values in `original_values` (first edit only) and recording who
    /// and when. `original_values` is assigned **first**: MariaDB
    /// evaluates a single-table `SET` left to right, so it still reads
    /// the old `proposed_values`. Returns the rows updated (0 or 1).
    pub async fn edit_item_in(
        conn: &mut MySqlConnection,
        proposal_id: u64,
        item_id: u64,
        values_json: &str,
        user_id: u64,
    ) -> Result<u64, AppError> {
        let res = sqlx::query(
            "UPDATE proposal_items SET \
                 original_values = COALESCE(original_values, proposed_values), \
                 proposed_values = ?, \
                 edited_by_name = (SELECT username FROM users WHERE id = ?), \
                 edited_at = NOW(), version = version + 1 \
             WHERE id = ? AND proposal_id = ? AND deleted_at IS NULL",
        )
        .bind(values_json)
        .bind(user_id)
        .bind(item_id)
        .bind(proposal_id)
        .execute(&mut *conn)
        .await?;
        Ok(res.rows_affected())
    }

    /// Remove a live item (soft delete), keeping the agent's values in
    /// `original_values` and recording who and when. Returns the rows
    /// updated (0 or 1).
    pub async fn remove_item_in(
        conn: &mut MySqlConnection,
        proposal_id: u64,
        item_id: u64,
        user_id: u64,
    ) -> Result<u64, AppError> {
        let res = sqlx::query(
            "UPDATE proposal_items SET \
                 original_values = COALESCE(original_values, proposed_values), \
                 edited_by_name = (SELECT username FROM users WHERE id = ?), \
                 edited_at = NOW(), deleted_at = NOW(), version = version + 1 \
             WHERE id = ? AND proposal_id = ? AND deleted_at IS NULL",
        )
        .bind(user_id)
        .bind(item_id)
        .bind(proposal_id)
        .execute(&mut *conn)
        .await?;
        Ok(res.rows_affected())
    }

    /// Bump a pending proposal's `version` if it is still `version`
    /// (optimistic lock of an edit). Returns the rows updated (0 or 1).
    pub async fn bump_pending_version_in(
        conn: &mut MySqlConnection,
        id: u64,
        version: i32,
    ) -> Result<u64, AppError> {
        let res = sqlx::query(
            "UPDATE proposals SET version = version + 1 \
             WHERE id = ? AND version = ? AND status = 'pending' AND deleted_at IS NULL",
        )
        .bind(id)
        .bind(version)
        .execute(&mut *conn)
        .await?;
        Ok(res.rows_affected())
    }
}

/// Story 11-19 — an item a librarian edited or removed.
#[derive(Debug, Clone)]
pub struct ItemTrailRow {
    pub id: u64,
    pub target: Option<ProposalTarget>,
    /// Raw JSON text of `proposed_values` (the values at removal for a
    /// removed line).
    pub proposed_values_json: String,
    /// Raw JSON text of the agent's values (`None`: never copied — not
    /// produced by 11-19, which copies on every edit and removal).
    pub original_values_json: Option<String>,
    pub edited_by_name: Option<String>,
    pub edited_at: Option<NaiveDateTime>,
    pub removed: bool,
}

/// Story 13-9 — a live volume as the proposals page names it: its code
/// and its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeBrief {
    pub code: String,
    pub title_id: u64,
    pub title: String,
}

/// A live title as the proposals page names it (story 11-16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleBrief {
    pub title: String,
    pub cover_image_url: Option<String>,
    /// Story 11-20 — the media type (the cover placeholder's icon).
    pub media_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_round_trips() {
        for k in ProposalKind::ALL {
            assert_eq!(ProposalKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(ProposalKind::parse("Metadata"), None);
        assert_eq!(ProposalKind::parse(""), None);
    }

    #[test]
    fn status_round_trips() {
        for s in ProposalStatus::ALL {
            assert_eq!(ProposalStatus::parse(s.as_str()), Some(s));
        }
        assert_eq!(ProposalStatus::parse("PENDING"), None);
    }

    #[test]
    fn target_table_round_trips() {
        for t in ProposalTargetTable::ALL {
            assert_eq!(ProposalTargetTable::parse(t.as_str()), Some(t));
        }
        assert_eq!(ProposalTargetTable::parse("users"), None);
    }

    #[test]
    fn transition_table_only_allows_pending_to_final() {
        use ProposalStatus::*;
        for from in ProposalStatus::ALL {
            for to in ProposalStatus::ALL {
                let expected = from == Pending && to != Pending;
                assert_eq!(
                    from.can_transition_to(to),
                    expected,
                    "{} -> {}",
                    from.as_str(),
                    to.as_str()
                );
            }
        }
    }

    #[test]
    fn only_pending_is_not_final() {
        assert!(!ProposalStatus::Pending.is_final());
        assert!(ProposalStatus::Accepted.is_final());
        assert!(ProposalStatus::Rejected.is_final());
        assert!(ProposalStatus::Stale.is_final());
    }
}
