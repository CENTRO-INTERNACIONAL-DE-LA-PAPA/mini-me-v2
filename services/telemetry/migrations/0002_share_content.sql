-- Text sharing decided per conversation, usage metrics always shared (design.md §6).

-- Whether a conversation shares its title and its messages' text, as the client decided once
-- when it created the conversation. Written the first time the conversation is ingested and
-- never updated by a later upsert; ingest stores `title`/`content` only where this is true,
-- whatever a request carries.
ALTER TABLE conversations ADD COLUMN share_content BOOLEAN NOT NULL DEFAULT false;

-- Nothing about sharing is held per installation any more: usage metrics have no consent tier,
-- and text sharing is the conversation's own flag above. `POST /v1/consent` is gone with them.
ALTER TABLE installations DROP COLUMN share_metrics;
ALTER TABLE installations DROP COLUMN share_history;
ALTER TABLE installations DROP COLUMN consent_rev;

INSERT INTO schema_migrations (version) VALUES ('0002_share_content');
