-- Story 22-6 (#789): pin `series.name` to `utf8mb4_unicode_ci`, as
-- `labels.name` and the reference-data names already are.
--
-- The title page's series field searches by part of the name; with the
-- collation pinned, "asterix" finds "Astérix" whatever the server's
-- default. There is no unique index on the column, so no constraint
-- changes.

ALTER TABLE series
    MODIFY COLUMN name VARCHAR(255) COLLATE utf8mb4_unicode_ci NOT NULL;
