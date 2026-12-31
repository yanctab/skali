-- A link that was taken away by hand, which no sync makes again
ALTER TABLE coach ADD COLUMN unlinked boolean NOT NULL DEFAULT false;

-- The coaches a run could not link: no active user had the name, or several had
CREATE TABLE run_unlinked (
    run_id   bigint NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    team_id  bigint NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    position integer NOT NULL,
    name     text NOT NULL,
    several  boolean NOT NULL,
    PRIMARY KEY (run_id, team_id, position)
);
