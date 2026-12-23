-- Story 22-2 (#788, D2) — the default genre, identified by its id.
--
-- The genre given to titles created without one (a scan, a manual title,
-- an edit with no genre). It used to be found by its seeded French name,
-- so renaming it made the next scan create a new "Non classé". The id is
-- recorded only when one live genre carries exactly the seeded name
-- (positive shape, Rule #20); otherwise no row is written, and the first
-- need creates the genre and records its id (services::default_genre).
-- Exact comparison, whatever the column's character set (converted to
-- utf8mb4 first): exactly the seeded name.
-- An admin changes it with "Make default" in Admin -> Reference data.

INSERT INTO settings (setting_key, setting_value, version)
SELECT 'default_genre_id', CAST(id AS CHAR), 1
FROM genres
WHERE CONVERT(name USING utf8mb4) COLLATE utf8mb4_bin = 'Non classé' AND deleted_at IS NULL
ORDER BY id
LIMIT 1
ON DUPLICATE KEY UPDATE setting_key = setting_key;
