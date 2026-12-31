-- The game of a held weekend is named when it is read, in the language then in
-- force: `held_game` holds its teams, and this when it starts, local time
ALTER TABLE calendar.post_sending ADD COLUMN held_game_at timestamp;
