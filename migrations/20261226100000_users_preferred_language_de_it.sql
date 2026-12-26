-- #816 — German and Italian can be stored as a user's language. The column
-- kept the two languages of story 7-3 when DE and IT were added (v1.7.0), so
-- the UPDATE failed and the choice lived only in the browser's cookie.
-- The codes are those of `i18n::SUPPORTED_LOCALES`; stored rows are unchanged.
ALTER TABLE users
    MODIFY COLUMN preferred_language ENUM('fr', 'en', 'de', 'it') NULL DEFAULT NULL;
