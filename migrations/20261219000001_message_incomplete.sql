-- Marks an assistant message whose reply was interrupted (connection lost,
-- stream ended without a completion signal, idle timeout). Such a message
-- keeps the partial text for the user, is shown with a warning, and is left
-- out of the context rebuilt from the database, so it is never replayed to
-- the model as a clean turn. 0 for every row written before this column.

ALTER TABLE messages ADD COLUMN incomplete INTEGER NOT NULL DEFAULT 0;
