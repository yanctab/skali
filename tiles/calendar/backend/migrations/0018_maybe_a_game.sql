-- Of an imported event whose title may name a game: 'maybe' while it is tagged,
-- and then what a user marked it as. Empty for every other event.
ALTER TABLE calendar.event
    ADD COLUMN game_mark text CHECK (game_mark IN ('maybe', 'game', 'not_game'));
