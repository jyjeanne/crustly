-- The verification engine (docs/verification-engine.md, ADR 0011).

-- Checks the user trusts, by a hash of the exact commands and of the scripts
-- they point to. Only a user's answer writes here.
CREATE TABLE verification_trust (
    project_id   TEXT NOT NULL,     -- as in memory_projects: hash of the repository's root
    command_hash TEXT NOT NULL,
    label        TEXT NOT NULL,     -- the command, for display only
    created_at   INTEGER NOT NULL,
    PRIMARY KEY (project_id, command_hash)
);

-- The last report of each worktree, for `verify status`.
CREATE TABLE verification_reports (
    root       TEXT PRIMARY KEY,    -- hash of the worktree's root
    report     TEXT NOT NULL,       -- JSON, secrets already removed
    created_at INTEGER NOT NULL
);
