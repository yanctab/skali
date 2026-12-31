-- The settings of requests for new times, one row at most: who the requests
-- are mailed to, and the margin under which two games are tight
CREATE TABLE game_changes (
    id           integer PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    -- The id only (ADR 0016)
    responsible  bigint REFERENCES skali.users (id),
    margin       integer NOT NULL DEFAULT 30 CHECK (margin BETWEEN 0 AND 240)
);
