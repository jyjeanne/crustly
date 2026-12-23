-- Images attached to messages (ADR 0011). The `attachments` table dates from
-- the first schema, but nothing used it. `path` is relative to the
-- attachments directory, next to the database file.
ALTER TABLE attachments ADD COLUMN original_name TEXT;
ALTER TABLE attachments ADD COLUMN width INTEGER;
ALTER TABLE attachments ADD COLUMN height INTEGER;
-- Number within the session, shown as "#1", "#2"...
ALTER TABLE attachments ADD COLUMN number INTEGER;
