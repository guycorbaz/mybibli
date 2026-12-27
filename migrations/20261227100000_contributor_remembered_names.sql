-- Story 23-4 (#591, D4 / D14) — the names a merged contributor had.
--
-- When a source or the agent gives one of these names and no live
-- contributor has it, the credit goes to `contributor_id`. A name typed by
-- hand never reads this table.
--
-- Technical rows (no soft-delete columns): forgetting a name deletes its
-- row, and a purged contributor takes its names with it. `name` has no
-- COLLATE clause on purpose, like `contributors.name`: both compare names
-- the same way (case, accents and trailing spaces ignored).
CREATE TABLE contributor_remembered_names (
    name VARCHAR(255) NOT NULL PRIMARY KEY,
    contributor_id BIGINT UNSIGNED NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    INDEX idx_contributor_remembered_names_contributor (contributor_id),
    CONSTRAINT fk_contributor_remembered_names_contributor
        FOREIGN KEY (contributor_id) REFERENCES contributors(id) ON DELETE CASCADE
);
