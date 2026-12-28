-- Who sent a weekend's post to everyone by hand; empty for the weekly mail.
-- The id only: account rows are never removed (ADR 0016)
ALTER TABLE post_sending ADD COLUMN sent_by bigint REFERENCES skali.users (id);
