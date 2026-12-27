-- The events of the feed that a sync could not read, each with its title,
-- date and reason
ALTER TABLE calendar.run ADD COLUMN skipped jsonb NOT NULL DEFAULT '[]';
