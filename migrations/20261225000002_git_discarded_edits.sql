-- What the user had written at a path when a command of the same task changed
-- it: JSON of Content, NULL when that did not happen. `/git undo` offers it.
ALTER TABLE git_changes ADD COLUMN discarded_state TEXT;
