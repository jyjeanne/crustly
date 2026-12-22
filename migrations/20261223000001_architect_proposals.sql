-- Architect / Editor (docs/architect-editor.md §5.4): the proposal's own data,
-- the hash the user approved, the files each task may change, and an audit
-- trail. Architect proposals are stored here only, never in a plan file.

ALTER TABLE plans ADD COLUMN architect TEXT;            -- JSON ArchitectMeta; NULL for plans of the `plan` tool
ALTER TABLE plans ADD COLUMN approved_sha256 TEXT;      -- set only by a user approval
ALTER TABLE plan_tasks ADD COLUMN files TEXT NOT NULL DEFAULT '[]'; -- JSON array of PlannedFile

CREATE TABLE plan_events (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    plan_id        TEXT NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    at             INTEGER NOT NULL,
    event          TEXT NOT NULL,  -- proposed, approved, rejected, revision_requested, replaced, step_done, ...
    content_sha256 TEXT,
    detail         TEXT            -- JSON: model, provider, tokens, cost, paths and file hashes; never file contents
);

CREATE INDEX idx_plan_events_plan ON plan_events(plan_id, id);
