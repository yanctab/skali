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

-- The lines of a team's page that a run could not read
CREATE TABLE unread_line (
    run_id   bigint NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    team_id  bigint NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    position integer NOT NULL,
    line     text NOT NULL,
    PRIMARY KEY (run_id, team_id, position)
);
