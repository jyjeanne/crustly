-- Checkpoints, the changes recorded with them, and the operations that act on
-- the user's files or history (docs/git-checkpoints.md §5.6). Contents are in
-- the repository, under refs/crustly/.

CREATE TABLE git_checkpoints (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    plan_id TEXT,
    worktree TEXT NOT NULL,
    head_ref TEXT,               -- NULL when detached
    head_commit TEXT,            -- NULL before the first commit
    label TEXT NOT NULL,
    missing TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL CHECK (status IN ('open', 'closed', 'undone')),
    created_at INTEGER NOT NULL
);

CREATE TABLE git_changes (
    checkpoint_id TEXT NOT NULL REFERENCES git_checkpoints(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    before_state TEXT NOT NULL,  -- JSON of Content
    after_state TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('tool', 'shell')),
    broken INTEGER NOT NULL DEFAULT 0,
    outside_scope INTEGER NOT NULL DEFAULT 0, -- not in the approved proposal
    plan_task_id TEXT,
    committed_in TEXT,           -- commit id
    PRIMARY KEY (checkpoint_id, path)
);

CREATE TABLE git_operations (
    id TEXT PRIMARY KEY NOT NULL,
    checkpoint_id TEXT REFERENCES git_checkpoints(id) ON DELETE SET NULL,
    worktree TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('undo', 'commit', 'revert')),
    status TEXT NOT NULL CHECK (status IN ('started', 'done', 'failed')),
    detail TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL
);

CREATE INDEX idx_git_checkpoints_session ON git_checkpoints(session_id, created_at DESC);
CREATE INDEX idx_git_checkpoints_worktree ON git_checkpoints(worktree, created_at DESC);
