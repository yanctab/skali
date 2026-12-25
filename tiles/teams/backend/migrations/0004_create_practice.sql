-- The weekly practices of the teams
CREATE TABLE practice (
    id        bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    team_id   bigint NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    -- 1 is Monday, 7 is Sunday
    weekday   smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    starts_at time NOT NULL,
    ends_at   time NOT NULL,
    -- The hall; empty when the page names none
    venue     text NOT NULL,
    note      text NOT NULL,
    origin    text NOT NULL CHECK (origin IN ('svenskalag', 'manual')),
    position  integer NOT NULL
);
