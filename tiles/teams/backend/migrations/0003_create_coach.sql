-- The coaches of the teams
CREATE TABLE coach (
    id       bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    team_id  bigint NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    name     text NOT NULL,
    -- The heading they stand under
    role     text NOT NULL,
    origin   text NOT NULL CHECK (origin IN ('svenskalag', 'manual')),
    position integer NOT NULL
);

-- When the page of a team was last read
ALTER TABLE team ADD COLUMN last_read timestamptz;
