-- How far a run that is going has come, written before each page it asks for
ALTER TABLE run
    -- The pages asked for so far
    ADD COLUMN fetched      bigint NOT NULL DEFAULT 0,
    -- The pages still to be looked at, due or not
    ADD COLUMN queue_left   bigint NOT NULL DEFAULT 0,
    -- The path being asked for; none before the first page
    ADD COLUMN current_page text;
