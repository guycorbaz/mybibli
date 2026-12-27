-- Story 23-11 (#591) — an agent proposes merging two duplicate titles or
-- two duplicate contributors.
--
-- * `proposals.kind` gains `merge` (existing values first, in their order).
-- * `proposal_items.target_table` gains `contributors`.
--
-- Item shapes: module doc of `services::merge_proposals`.

ALTER TABLE proposals
    MODIFY kind ENUM('series_create', 'series_attach', 'metadata', 'cover', 'label_attach', 'series_update', 'volume_value', 'merge') NOT NULL;

ALTER TABLE proposal_items
    MODIFY target_table ENUM('titles', 'series', 'volumes', 'contributors') NULL DEFAULT NULL;
