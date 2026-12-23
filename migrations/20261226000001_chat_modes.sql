-- Ask and Code modes (docs/ask-code-modes.md §8.1).
-- 'ask' | 'code'; NULL = follow the configured default.
ALTER TABLE sessions ADD COLUMN chat_mode TEXT;
-- The mode the message ran in; NULL = stored before this feature.
ALTER TABLE messages ADD COLUMN chat_mode TEXT;
